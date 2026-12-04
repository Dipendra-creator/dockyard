//! A fully interactive terminal for `docker exec`, backed by alacritty's
//! terminal emulator (the same engine Zed uses) over a hijacked exec stream.

use super::logs::{ansi_256, ANSI};
use crate::docker::{CancelToken, Docker};
use crate::theme::*;
use alacritty_terminal::event::{Event as TermEvent, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor};
use futures::channel::mpsc::{unbounded, UnboundedSender};
use futures::StreamExt;
use gpui::{
    actions, canvas, div, font, prelude::*, px, rgb, App, ClipboardItem, Context, FocusHandle,
    Focusable, HighlightStyle, KeyBinding, KeyDownEvent, Keystroke, MouseButton, ScrollWheelEvent,
    SharedString, StyledText, Window,
};
use std::cell::Cell;
use std::io::{Read, Write};
use std::ops::Range;
use std::rc::Rc;

actions!(terminal, [TermEscape, TermPaste, TermCopyAll, TermClear]);

pub fn bind_keys(cx: &mut App) {
    let ctx = Some("Terminal");
    // On Linux/Windows plain Ctrl+letter belongs to the shell, so the
    // terminal's own shortcuts use Ctrl+Shift there.
    let (paste, copy, clear) = if cfg!(target_os = "macos") {
        ("cmd-v", "cmd-shift-c", "cmd-k")
    } else {
        ("ctrl-shift-v", "ctrl-shift-c", "ctrl-shift-k")
    };
    cx.bind_keys([
        KeyBinding::new("escape", TermEscape, ctx),
        KeyBinding::new(paste, TermPaste, ctx),
        KeyBinding::new(copy, TermCopyAll, ctx),
        KeyBinding::new(clear, TermClear, ctx),
    ]);
    if !cfg!(target_os = "macos") {
        // App shortcuts use Ctrl here, which the shell needs (Ctrl-R history
        // search, Ctrl-W delete word, …): unbind them inside the terminal.
        let keys = [
            "ctrl-k", "ctrl-f", "ctrl-r", "ctrl-w", "ctrl-q", "ctrl-m", "ctrl-,", "ctrl-1", "ctrl-2",
            "ctrl-3", "ctrl-4", "ctrl-5", "ctrl-6", "ctrl-7", "ctrl-8",
        ];
        cx.bind_keys(keys.map(|k| KeyBinding::new(k, gpui::NoAction {}, ctx)));
    }
}

const PAD: f32 = 10.0;
const TERM_FG: u32 = 0xdcdfe4;

fn term_bg() -> u32 {
    CODE_BG()
}
fn font_size() -> f32 {
    crate::theme::code_size() + 0.5
}
fn line_h() -> f32 {
    (font_size() * 1.4).round()
}

enum TermMsg {
    Connected(String, std::sync::mpsc::Sender<Vec<u8>>),
    Output(Vec<u8>),
    Write(Vec<u8>),
    Title(String),
    Closed(Option<String>),
}

struct Listener(UnboundedSender<TermMsg>);

impl EventListener for Listener {
    fn send_event(&self, event: TermEvent) {
        match event {
            TermEvent::PtyWrite(s) => {
                let _ = self.0.unbounded_send(TermMsg::Write(s.into_bytes()));
            }
            TermEvent::Title(t) => {
                let _ = self.0.unbounded_send(TermMsg::Title(t));
            }
            _ => {}
        }
    }
}

#[derive(Clone, PartialEq)]
pub enum TermStatus {
    Connecting,
    Connected,
    Closed(String),
}

pub struct TerminalView {
    focus: FocusHandle,
    term: Term<Listener>,
    parser: Processor,
    tx: UnboundedSender<TermMsg>,
    writer: Option<std::sync::mpsc::Sender<Vec<u8>>>,
    exec_id: Option<String>,
    docker: Docker,
    container: String,
    pub status: TermStatus,
    pub title: Option<String>,
    cols: u16,
    rows: u16,
    cell_w: f32,
    measured: Rc<Cell<(f32, f32)>>,
    scroll_acc: f32,
    cancel: CancelToken,
}

impl Drop for TerminalView {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl TerminalView {
    pub fn new(docker: Docker, container: String, cx: &mut Context<Self>) -> Self {
        let (tx, mut rx) = unbounded::<TermMsg>();
        let size = TermSize::new(100, 30);
        let config = Config {
            scrolling_history: 10_000,
            ..Config::default()
        };
        let term = Term::new(config, &size, Listener(tx.clone()));

        cx.spawn(async move |this, cx| {
            while let Some(first) = rx.next().await {
                let mut batch = vec![first];
                while let Ok(m) = rx.try_recv() {
                    batch.push(m);
                }
                if this
                    .update(cx, |t, cx| {
                        for m in batch {
                            t.handle(m);
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        let mut view = Self {
            focus: cx.focus_handle(),
            term,
            parser: Processor::new(),
            tx,
            writer: None,
            exec_id: None,
            docker,
            container,
            status: TermStatus::Connecting,
            title: None,
            cols: 100,
            rows: 30,
            cell_w: 7.8,
            measured: Rc::new(Cell::new((0.0, 0.0))),
            scroll_acc: 0.0,
            cancel: CancelToken::new(),
        };
        view.connect();
        view
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    pub fn connect(&mut self) {
        self.cancel.cancel();
        self.cancel = CancelToken::new();
        self.status = TermStatus::Connecting;
        self.writer = None;
        self.exec_id = None;
        let config = Config {
            scrolling_history: 10_000,
            ..Config::default()
        };
        self.term = Term::new(
            config,
            &TermSize::new(self.cols as usize, self.rows as usize),
            Listener(self.tx.clone()),
        );
        let (docker, id, tx, cancel) = (
            self.docker.clone(),
            self.container.clone(),
            self.tx.clone(),
            self.cancel.clone(),
        );
        crate::worker::spawn(move || {
            let (exec_id, stream) = match docker.exec_tty(&id) {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.unbounded_send(TermMsg::Closed(Some(e.to_string())));
                    return;
                }
            };
            if !cancel.attach(&stream) {
                return;
            }
            let (wtx, wrx) = std::sync::mpsc::channel::<Vec<u8>>();
            if let Ok(mut w) = stream.try_clone() {
                crate::worker::spawn(move || {
                    while let Ok(bytes) = wrx.recv() {
                        if w.write_all(&bytes).is_err() {
                            break;
                        }
                    }
                });
            }
            let _ = tx.unbounded_send(TermMsg::Connected(exec_id, wtx));
            let mut stream = stream;
            let mut buf = vec![0u8; 32 * 1024];
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let _ = tx.unbounded_send(TermMsg::Output(buf[..n].to_vec()));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            let _ = tx.unbounded_send(TermMsg::Closed(None));
        });
    }

    fn handle(&mut self, msg: TermMsg) {
        match msg {
            TermMsg::Connected(id, w) => {
                self.exec_id = Some(id);
                self.writer = Some(w);
                self.status = TermStatus::Connected;
                // The panel may have been measured before the session existed.
                if let Some(exec_id) = self.exec_id.clone() {
                    let (docker, cols, rows) = (self.docker.clone(), self.cols, self.rows);
                    crate::worker::spawn(move || {
                        let _ = docker.resize_exec(&exec_id, cols, rows);
                    });
                }
            }
            TermMsg::Output(bytes) => self.parser.advance(&mut self.term, &bytes),
            TermMsg::Write(bytes) => self.write(bytes),
            TermMsg::Title(t) => self.title = Some(t),
            TermMsg::Closed(err) => {
                self.writer = None;
                if !matches!(self.status, TermStatus::Closed(_)) {
                    self.status = TermStatus::Closed(err.unwrap_or_else(|| "Session ended".into()));
                }
            }
        }
    }

    fn write(&mut self, bytes: Vec<u8>) {
        if let Some(w) = &self.writer {
            let _ = w.send(bytes);
        }
    }

    pub fn all_text(&self) -> String {
        let grid = self.term.grid();
        let mut out = String::new();
        let top = -(grid.history_size() as i32);
        let bottom = grid.screen_lines() as i32;
        for line in top..bottom {
            let row = &grid[alacritty_terminal::index::Line(line)];
            let mut s = String::new();
            for col in 0..grid.columns() {
                let cell = &row[alacritty_terminal::index::Column(col)];
                if !cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                    s.push(cell.c);
                }
            }
            out.push_str(s.trim_end());
            out.push('\n');
        }
        out.trim_end().to_string()
    }

    fn resize_if_needed(&mut self, window: &mut Window) {
        let (w, h) = self.measured.get();
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let font_id = window.text_system().resolve_font(&font(MONO()));
        if let Ok(adv) = window.text_system().advance(font_id, px(font_size()), 'm') {
            self.cell_w = f32::from(adv.width).max(1.0);
        }
        let cols = (((w - PAD * 2.0) / self.cell_w).floor() as u16).clamp(20, 500);
        let rows = (((h - PAD * 2.0) / line_h()).floor() as u16).clamp(5, 300);
        if cols != self.cols || rows != self.rows {
            self.cols = cols;
            self.rows = rows;
            self.term.resize(TermSize::new(cols as usize, rows as usize));
            if let Some(exec_id) = self.exec_id.clone() {
                let docker = self.docker.clone();
                crate::worker::spawn(move || {
                    let _ = docker.resize_exec(&exec_id, cols, rows);
                });
            }
        }
    }

    fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        if let TermStatus::Closed(_) = self.status {
            if ev.keystroke.key == "enter" {
                self.connect();
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        if let Some(bytes) = keystroke_bytes(&ev.keystroke, *self.term.mode()) {
            self.term.scroll_display(Scroll::Bottom);
            self.write(bytes);
            cx.stop_propagation();
        }
    }

    fn color(&self, c: Color, fg: bool) -> Option<u32> {
        match c {
            Color::Spec(rgb) => Some(((rgb.r as u32) << 16) | ((rgb.g as u32) << 8) | rgb.b as u32),
            Color::Indexed(i) => Some(
                self.term.colors()[i as usize]
                    .map(|c| ((c.r as u32) << 16) | ((c.g as u32) << 8) | c.b as u32)
                    .unwrap_or_else(|| ansi_256(i)),
            ),
            Color::Named(n) => {
                let idx = n as usize;
                if idx < 16 {
                    Some(ANSI[idx])
                } else {
                    match n {
                        NamedColor::Background => None,
                        NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::Cursor => {
                            fg.then_some(TERM_FG)
                        }
                        NamedColor::DimForeground => Some(0x9aa3ad),
                        other => {
                            // Dim variants follow the base palette order.
                            let dim = other as usize - NamedColor::DimBlack as usize;
                            Some(dim_color(ANSI[dim.min(7)]))
                        }
                    }
                }
            }
        }
    }

    /// Converts the visible grid into styled text rows.
    fn rows(&self, focused: bool) -> Vec<(SharedString, Vec<(Range<usize>, HighlightStyle)>)> {
        let content = self.term.renderable_content();
        let offset = content.display_offset as i32;
        let show_cursor = focused
            && offset == 0
            && content.mode.contains(TermMode::SHOW_CURSOR)
            && self.status == TermStatus::Connected;
        let cursor = content.cursor.point;
        let screen = self.term.screen_lines();
        let mut rows: Vec<(String, Vec<(Range<usize>, HighlightStyle)>)> =
            (0..screen).map(|_| (String::new(), Vec::new())).collect();
        let mut last: Vec<Option<(Option<u32>, Option<u32>, bool, bool)>> = vec![None; screen];

        for cell in content.display_iter {
            let row_ix = (cell.point.line.0 + offset) as usize;
            if row_ix >= screen {
                continue;
            }
            let flags = cell.flags;
            if flags.contains(Flags::WIDE_CHAR_SPACER) || flags.contains(Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let mut fg = self.color(cell.fg, true);
            let mut bg = self.color(cell.bg, false);
            if flags.contains(Flags::INVERSE) {
                let f = fg.unwrap_or(TERM_FG);
                fg = Some(bg.unwrap_or(term_bg()));
                bg = Some(f);
            }
            if flags.contains(Flags::DIM) {
                fg = fg.map(dim_color);
            }
            let is_cursor = show_cursor && cell.point.line == cursor.line && cell.point.column == cursor.column;
            if is_cursor {
                bg = Some(TERM_FG);
                fg = Some(term_bg());
            }
            let bold = flags.contains(Flags::BOLD);
            let underline = flags.contains(Flags::UNDERLINE);
            let ch = if flags.contains(Flags::HIDDEN) || cell.c == '\0' { ' ' } else { cell.c };

            let (text, runs) = &mut rows[row_ix];
            let start = text.len();
            text.push(ch);
            let end = text.len();
            let key = (fg, bg, bold, underline);
            let plain = fg.map(|c| c == TERM_FG).unwrap_or(true) && bg.is_none() && !bold && !underline;
            if plain {
                last[row_ix] = None;
                continue;
            }
            if last[row_ix] == Some(key) {
                if let Some((r, _)) = runs.last_mut() {
                    if r.end == start {
                        r.end = end;
                        continue;
                    }
                }
            }
            let mut style = HighlightStyle::default();
            style.color = fg.map(|c| rgb(c).into());
            style.background_color = bg.map(|c| rgb(c).into());
            if bold {
                style.font_weight = Some(gpui::FontWeight::BOLD);
            }
            if underline {
                style.underline = Some(gpui::UnderlineStyle {
                    thickness: px(1.),
                    color: None,
                    wavy: false,
                });
            }
            runs.push((start..end, style));
            last[row_ix] = Some(key);
        }
        rows.into_iter().map(|(t, r)| (SharedString::from(t), r)).collect()
    }
}

fn dim_color(c: u32) -> u32 {
    let f = |v: u32| (v * 2 / 3) & 0xff;
    (f(c >> 16) << 16) | (f((c >> 8) & 0xff) << 8) | f(c & 0xff)
}

/// Maps a GPUI keystroke to the bytes a terminal expects.
fn keystroke_bytes(ks: &Keystroke, mode: TermMode) -> Option<Vec<u8>> {
    let m = &ks.modifiers;
    if m.platform {
        return None;
    }
    let app_cursor = mode.contains(TermMode::APP_CURSOR);
    let key = ks.key.as_str();
    let arrow = |c: u8| -> Vec<u8> {
        if m.alt || m.control || m.shift {
            let modifier = 1 + (m.shift as u8) + 2 * (m.alt as u8) + 4 * (m.control as u8);
            format!("\x1b[1;{}{}", modifier, c as char).into_bytes()
        } else if app_cursor {
            vec![0x1b, b'O', c]
        } else {
            vec![0x1b, b'[', c]
        }
    };
    let seq: Option<Vec<u8>> = match key {
        "enter" => Some(b"\r".to_vec()),
        "backspace" => Some(if m.alt { b"\x1b\x7f".to_vec() } else if m.control { vec![0x08] } else { vec![0x7f] }),
        "tab" => Some(if m.shift { b"\x1b[Z".to_vec() } else { b"\t".to_vec() }),
        "escape" => Some(vec![0x1b]),
        "up" => Some(arrow(b'A')),
        "down" => Some(arrow(b'B')),
        "right" => Some(arrow(b'C')),
        "left" => Some(arrow(b'D')),
        "home" => Some(b"\x1b[H".to_vec()),
        "end" => Some(b"\x1b[F".to_vec()),
        "pageup" => Some(b"\x1b[5~".to_vec()),
        "pagedown" => Some(b"\x1b[6~".to_vec()),
        "delete" => Some(b"\x1b[3~".to_vec()),
        "insert" => Some(b"\x1b[2~".to_vec()),
        "f1" => Some(b"\x1bOP".to_vec()),
        "f2" => Some(b"\x1bOQ".to_vec()),
        "f3" => Some(b"\x1bOR".to_vec()),
        "f4" => Some(b"\x1bOS".to_vec()),
        "f5" => Some(b"\x1b[15~".to_vec()),
        "f6" => Some(b"\x1b[17~".to_vec()),
        "f7" => Some(b"\x1b[18~".to_vec()),
        "f8" => Some(b"\x1b[19~".to_vec()),
        "f9" => Some(b"\x1b[20~".to_vec()),
        "f10" => Some(b"\x1b[21~".to_vec()),
        "f11" => Some(b"\x1b[23~".to_vec()),
        "f12" => Some(b"\x1b[24~".to_vec()),
        "space" if m.control => Some(vec![0]),
        "space" => Some(if m.alt { b"\x1b ".to_vec() } else { b" ".to_vec() }),
        _ => None,
    };
    if seq.is_some() {
        return seq;
    }
    if m.control && key.len() == 1 {
        let c = key.as_bytes()[0].to_ascii_lowercase();
        let b = match c {
            b'a'..=b'z' => Some(c - b'a' + 1),
            b'[' | b'3' => Some(0x1b),
            b'\\' | b'4' => Some(0x1c),
            b']' | b'5' => Some(0x1d),
            b'^' | b'6' => Some(0x1e),
            b'_' | b'-' | b'7' => Some(0x1f),
            b'@' | b'2' => Some(0),
            b'8' | b'?' => Some(0x7f),
            _ => None,
        };
        if let Some(b) = b {
            return Some(if m.alt { vec![0x1b, b] } else { vec![b] });
        }
    }
    if m.alt && key.len() == 1 && key.is_ascii() {
        let mut v = vec![0x1b];
        let k = if m.shift { key.to_ascii_uppercase() } else { key.to_string() };
        v.extend(k.as_bytes());
        return Some(v);
    }
    if let Some(ch) = &ks.key_char {
        if !ch.is_empty() {
            return Some(ch.as_bytes().to_vec());
        }
    }
    None
}

impl Focusable for TerminalView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.resize_if_needed(window);
        let focused = self.focus.is_focused(window);
        let rows = self.rows(focused);
        let measured = self.measured.clone();
        let status = self.status.clone();

        let mut grid = div()
            .absolute()
            .top(px(PAD))
            .left(px(PAD))
            .flex()
            .flex_col();
        for (text, runs) in rows {
            grid = grid.child(
                div()
                    .h(px(line_h()))
                    .whitespace_nowrap()
                    .child(StyledText::new(text).with_highlights(runs)),
            );
        }

        div()
            .id("terminal")
            .key_context("Terminal")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(rgb(term_bg()))
            .font_family(MONO())
            .text_size(px(font_size()))
            .line_height(px(line_h()))
            .text_color(rgb(TERM_FG))
            .cursor(gpui::CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    window.focus(&this.focus);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.on_key(ev, cx)))
            .on_action(cx.listener(|this, _: &TermEscape, _, _| this.write(vec![0x1b])))
            .on_action(cx.listener(|this, _: &TermPaste, _, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    let text = text.replace("\r\n", "\r").replace('\n', "\r");
                    let bytes = if this.term.mode().contains(TermMode::BRACKETED_PASTE) {
                        format!("\x1b[200~{text}\x1b[201~").into_bytes()
                    } else {
                        text.into_bytes()
                    };
                    this.term.scroll_display(Scroll::Bottom);
                    this.write(bytes);
                }
            }))
            .on_action(cx.listener(|this, _: &TermCopyAll, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(this.all_text()));
            }))
            .on_action(cx.listener(|this, _: &TermClear, _, cx| {
                this.term.grid_mut().clear_history();
                this.write(vec![0x0c]);
                cx.notify();
            }))
            .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, cx| {
                let dy = f32::from(ev.delta.pixel_delta(px(line_h())).y);
                this.scroll_acc += dy;
                let lines = (this.scroll_acc / line_h()) as i32;
                if lines == 0 {
                    return;
                }
                this.scroll_acc -= lines as f32 * line_h();
                if this.term.mode().contains(TermMode::ALT_SCREEN) {
                    // Full-screen apps (less, vim, top) get arrow keys instead.
                    let key = if lines > 0 { b'A' } else { b'B' };
                    for _ in 0..lines.abs().min(10) {
                        this.write(vec![0x1b, b'[', key]);
                    }
                } else {
                    this.term.scroll_display(Scroll::Delta(lines));
                }
                cx.notify();
            }))
            .child(
                canvas(
                    move |bounds, _, _| {
                        measured.set((f32::from(bounds.size.width), f32::from(bounds.size.height)));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(grid)
            .when(!focused && status == TermStatus::Connected, |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom(px(8.))
                        .right(px(12.))
                        .px(px(8.))
                        .py(px(3.))
                        .rounded(px(4.))
                        .bg(rgb(SURFACE()))
                        .text_size(px(11.5))
                        .font_family(".SystemUIFont")
                        .text_color(rgb(TEXT_MUTED()))
                        .child("Click to type"),
                )
            })
            .when(status != TermStatus::Connected, |d| {
                let (msg, color) = match &status {
                    TermStatus::Connecting => ("Connecting…".to_string(), TEXT_MUTED()),
                    TermStatus::Closed(m) => (format!("{m} — press Enter to reconnect"), ORANGE()),
                    TermStatus::Connected => (String::new(), TEXT_MUTED()),
                };
                d.child(
                    div()
                        .absolute()
                        .bottom(px(0.))
                        .left_0()
                        .right_0()
                        .px(px(PAD))
                        .py(px(6.))
                        .bg(rgb(SURFACE()))
                        .font_family(".SystemUIFont")
                        .text_size(px(12.5))
                        .text_color(rgb(color))
                        .child(msg),
                )
            })
    }
}
