//! Ask Gordon, powered by the local Claude Code CLI (`claude -p`), streamed
//! into a Docker-aware chat UI.

use super::components::*;
use super::text_input::TextInput;
use crate::app::*;
use crate::assets::Icon;
use crate::theme::*;
use crate::worker::{self, send};
use gpui::{
    div, prelude::*, px, rgb, rgba, AnyElement, Context, Entity, FontWeight, HighlightStyle,
    ScrollHandle, SharedString, StyledText, Window,
};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};

pub enum Segment {
    Text(String),
    Tool {
        id: String,
        #[allow(dead_code)]
        name: String,
        summary: String,
        output: Option<String>,
        is_error: bool,
        expanded: bool,
    },
}

pub enum Role {
    User,
    Assistant,
}

pub struct ChatMsg {
    pub role: Role,
    pub segments: Vec<Segment>,
    pub streaming_text: bool,
    pub done: bool,
    pub error: Option<String>,
    pub cost: Option<f64>,
    pub duration_ms: Option<u64>,
}

pub enum GordonEvent {
    Session(String),
    TextStart,
    TextDelta(String),
    Text(String),
    ToolUse { id: String, name: String, summary: String },
    ToolResult { id: String, output: String, is_error: bool },
    Done { cost: Option<f64>, duration_ms: Option<u64>, error: Option<String> },
    Failed(String),
}

pub struct Gordon {
    pub input: Entity<TextInput>,
    pub messages: Vec<ChatMsg>,
    pub session_id: Option<String>,
    pub running: bool,
    pub gen: u64,
    pub claude: Option<Result<PathBuf, String>>,
    pub scroll: ScrollHandle,
    child: Arc<Mutex<Option<Child>>>,
}

impl Gordon {
    pub fn new(input: Entity<TextInput>) -> Self {
        Self {
            input,
            messages: Vec::new(),
            session_id: None,
            running: false,
            gen: 0,
            claude: None,
            scroll: ScrollHandle::new(),
            child: Arc::new(Mutex::new(None)),
        }
    }
}

const READ_ONLY_TOOLS: [&str; 22] = [
    "Bash(docker ps:*)", "Bash(docker container ls:*)", "Bash(docker inspect:*)", "Bash(docker container inspect:*)",
    "Bash(docker logs:*)", "Bash(docker stats:*)", "Bash(docker top:*)", "Bash(docker port:*)",
    "Bash(docker images:*)", "Bash(docker image ls:*)", "Bash(docker image inspect:*)", "Bash(docker image history:*)",
    "Bash(docker volume ls:*)", "Bash(docker volume inspect:*)", "Bash(docker network ls:*)", "Bash(docker network inspect:*)",
    "Bash(docker compose ps:*)", "Bash(docker compose logs:*)", "Bash(docker version:*)", "Bash(docker info:*)",
    "Bash(docker system df:*)", "Read",
];

pub const SUGGESTIONS: [(&str, &str); 6] = [
    ("Why did my last container stop?", "Check exit codes and logs of stopped containers"),
    ("Which containers use the most resources?", "Compare CPU and memory usage"),
    ("How can I free up disk space?", "Find unused images, volumes and build cache"),
    ("Write a Dockerfile for a Node.js app", "Multi-stage, small and secure"),
    ("Explain my compose projects", "What each service does and how they connect"),
    ("Is anything misconfigured?", "Ports, restart policies, health checks"),
];

fn tool_summary(name: &str, input: &serde_json::Value) -> String {
    match name {
        "Bash" => input["command"].as_str().unwrap_or("").to_string(),
        "Read" => format!("Read {}", input["file_path"].as_str().unwrap_or("")),
        _ => {
            let s = input.to_string();
            format!("{name} {}", crate::format::truncate(&s, 80))
        }
    }
}

fn tool_output_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(items) => items
            .iter()
            .filter_map(|i| i["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        other => other.to_string(),
    }
}

/// Runs one Claude turn, streaming events back to the UI.
fn run_claude(
    claude: PathBuf,
    prompt: String,
    session: Option<String>,
    system: String,
    allow_actions: bool,
    model: String,
    docker_host: String,
    child_slot: Arc<Mutex<Option<Child>>>,
    gen: u64,
    tx: worker::Tx,
) {
    let emit = |ev: GordonEvent| send(&tx, Msg::Gordon { gen, ev });
    let mut cmd = crate::platform::command(&claude);
    cmd.arg("-p")
        .arg(&prompt)
        .args(["--output-format", "stream-json", "--verbose", "--include-partial-messages"])
        .arg("--append-system-prompt")
        .arg(&system)
        .current_dir(crate::platform::home_dir())
        .env("DOCKER_HOST", &docker_host)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(s) = &session {
        cmd.args(["--resume", s]);
    }
    if !model.is_empty() {
        cmd.args(["--model", &model]);
    }
    cmd.arg("--allowedTools");
    if allow_actions {
        cmd.arg("Bash(docker:*)").arg("Read");
    } else {
        cmd.args(READ_ONLY_TOOLS);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            emit(GordonEvent::Failed(format!("Couldn't start Claude: {e}")));
            return;
        }
    };
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    *child_slot.lock().unwrap() = Some(child);
    let err_text = Arc::new(Mutex::new(String::new()));
    if let Some(stderr) = stderr {
        let err_text = err_text.clone();
        worker::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let mut e = err_text.lock().unwrap();
                if e.len() < 4000 {
                    e.push_str(&line);
                    e.push('\n');
                }
            }
        });
    }
    let mut finished = false;
    if let Some(stdout) = stdout {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
            match v["type"].as_str().unwrap_or("") {
                "system" if v["subtype"] == "init" => {
                    if let Some(s) = v["session_id"].as_str() {
                        emit(GordonEvent::Session(s.to_string()));
                    }
                }
                "stream_event" => {
                    let ev = &v["event"];
                    match ev["type"].as_str().unwrap_or("") {
                        "content_block_start" if ev["content_block"]["type"] == "text" => emit(GordonEvent::TextStart),
                        "content_block_delta" if ev["delta"]["type"] == "text_delta" => {
                            if let Some(t) = ev["delta"]["text"].as_str() {
                                emit(GordonEvent::TextDelta(t.to_string()));
                            }
                        }
                        _ => {}
                    }
                }
                "assistant" => {
                    for c in v["message"]["content"].as_array().into_iter().flatten() {
                        match c["type"].as_str().unwrap_or("") {
                            "text" => emit(GordonEvent::Text(c["text"].as_str().unwrap_or("").to_string())),
                            "tool_use" => {
                                let name = c["name"].as_str().unwrap_or("tool").to_string();
                                emit(GordonEvent::ToolUse {
                                    id: c["id"].as_str().unwrap_or("").to_string(),
                                    summary: tool_summary(&name, &c["input"]),
                                    name,
                                })
                            }
                            _ => {}
                        }
                    }
                }
                "user" => {
                    for c in v["message"]["content"].as_array().into_iter().flatten() {
                        if c["type"] == "tool_result" {
                            emit(GordonEvent::ToolResult {
                                id: c["tool_use_id"].as_str().unwrap_or("").to_string(),
                                output: tool_output_text(&c["content"]),
                                is_error: c["is_error"].as_bool().unwrap_or(false),
                            });
                        }
                    }
                }
                "result" => {
                    finished = true;
                    let is_error = v["is_error"].as_bool().unwrap_or(false);
                    emit(GordonEvent::Done {
                        cost: v["total_cost_usd"].as_f64(),
                        duration_ms: v["duration_ms"].as_u64(),
                        error: is_error.then(|| v["result"].as_str().unwrap_or("Claude reported an error").to_string()),
                    });
                }
                _ => {}
            }
        }
    }
    let status = child_slot.lock().unwrap().take().map(|mut c| c.wait());
    if !finished {
        let stderr = err_text.lock().unwrap().trim().to_string();
        let killed = matches!(&status, Some(Ok(s)) if !s.success()) && stderr.is_empty();
        emit(GordonEvent::Failed(if killed {
            "Stopped.".into()
        } else if stderr.is_empty() {
            "Claude exited without a response.".into()
        } else {
            stderr
        }));
    }
}

impl AppView {
    pub fn detect_claude(&mut self) {
        let tx = self.app_tx.clone();
        worker::spawn(move || {
            let res = crate::platform::find_executable("claude").ok_or_else(|| {
                "Claude Code CLI wasn't found on your PATH.".to_string()
            });
            send(&tx, Msg::ClaudeDetected(res));
        });
    }

    /// Summarizes the engine state for Claude's system prompt.
    fn gordon_context(&self) -> String {
        let mut s = String::from(
            "You are Gordon, the AI assistant built into Dockyard, a desktop dashboard for Docker. \
             Help with Docker, containers, images, volumes, networks, Compose, Dockerfiles and troubleshooting. \
             Be concise and practical. Use Markdown, with fenced code blocks for commands and files. \
             You can run docker CLI commands to investigate; prefer that over guessing.\n\n",
        );
        if !self.prefs.claude_allow_actions {
            s.push_str(
                "You may only run read-only docker commands. If a change is needed, show the exact command for the user to run.\n\n",
            );
        }
        if let Some(v) = &self.version {
            s.push_str(&format!("Docker engine {} (API {}).\n", v.version, v.api_version));
        }
        s.push_str(&format!("Containers ({}):\n", self.containers.len()));
        for c in self.containers.iter().take(60) {
            let ports: Vec<String> = c.port_mappings().iter().map(|(a, b)| format!("{a}->{b}")).collect();
            s.push_str(&format!(
                "- {} | image {} | {} | {}{}\n",
                c.name(),
                c.image,
                c.state,
                c.status,
                if ports.is_empty() { String::new() } else { format!(" | ports {}", ports.join(",")) }
            ));
        }
        s.push_str(&format!("Images: {}. Volumes: {}. Networks: {}.\n", self.images.len(), self.volumes.len(), self.networks.len()));
        if let Some(d) = &self.detail {
            s.push_str(&format!("The user currently has the container '{}' open.\n", self.container_name(&d.id)));
        }
        s
    }

    pub fn gordon_send(&mut self, prompt: String, cx: &mut Context<Self>) {
        let prompt = prompt.trim().to_string();
        if prompt.is_empty() || self.gordon.running {
            return;
        }
        let Some(Ok(claude)) = self.gordon.claude.clone() else {
            self.detect_claude();
            return;
        };
        self.gordon.input.update(cx, |i, cx| i.clear(cx));
        self.gordon.messages.push(ChatMsg {
            role: Role::User,
            segments: vec![Segment::Text(prompt.clone())],
            streaming_text: false,
            done: true,
            error: None,
            cost: None,
            duration_ms: None,
        });
        self.gordon.messages.push(ChatMsg {
            role: Role::Assistant,
            segments: Vec::new(),
            streaming_text: false,
            done: false,
            error: None,
            cost: None,
            duration_ms: None,
        });
        self.gordon.running = true;
        self.gordon.gen += 1;
        let gen = self.gordon.gen;
        let (session, system) = (self.gordon.session_id.clone(), self.gordon_context());
        let (allow, model) = (self.prefs.claude_allow_actions, self.prefs.claude_model.clone());
        let (slot, tx) = (self.gordon.child.clone(), self.app_tx.clone());
        let host = self.docker.endpoint().to_docker_host();
        worker::spawn(move || run_claude(claude, prompt, session, system, allow, model, host, slot, gen, tx));
        self.gordon.scroll.scroll_to_bottom();
        cx.notify();
    }

    pub fn gordon_stop(&mut self) {
        if let Some(c) = self.gordon.child.lock().unwrap().as_mut() {
            let _ = c.kill();
        }
    }

    pub fn gordon_new_chat(&mut self, cx: &mut Context<Self>) {
        self.gordon_stop();
        self.gordon.messages.clear();
        self.gordon.session_id = None;
        self.gordon.running = false;
        self.gordon.gen += 1;
        cx.notify();
    }

    pub fn apply_gordon_event(&mut self, gen: u64, ev: GordonEvent) {
        if gen != self.gordon.gen {
            return;
        }
        let g = &mut self.gordon;
        if let GordonEvent::Session(s) = &ev {
            g.session_id = Some(s.clone());
            return;
        }
        let Some(msg) = g.messages.last_mut() else { return };
        match ev {
            GordonEvent::Session(_) => {}
            GordonEvent::TextStart => {
                msg.segments.push(Segment::Text(String::new()));
                msg.streaming_text = true;
            }
            GordonEvent::TextDelta(t) => match msg.segments.last_mut() {
                Some(Segment::Text(s)) => s.push_str(&t),
                _ => msg.segments.push(Segment::Text(t)),
            },
            GordonEvent::Text(full) => {
                if msg.streaming_text {
                    if let Some(Segment::Text(s)) = msg.segments.last_mut() {
                        *s = full;
                    }
                    msg.streaming_text = false;
                } else if !full.is_empty() {
                    msg.segments.push(Segment::Text(full));
                }
            }
            GordonEvent::ToolUse { id, name, summary } => {
                msg.streaming_text = false;
                msg.segments.push(Segment::Tool { id, name, summary, output: None, is_error: false, expanded: false });
            }
            GordonEvent::ToolResult { id, output, is_error } => {
                for seg in msg.segments.iter_mut() {
                    if let Segment::Tool { id: tid, output: o, is_error: e, .. } = seg {
                        if *tid == id {
                            *o = Some(output.clone());
                            *e = is_error;
                        }
                    }
                }
            }
            GordonEvent::Done { cost, duration_ms, error } => {
                msg.done = true;
                msg.cost = cost;
                msg.duration_ms = duration_ms;
                msg.error = error;
                g.running = false;
            }
            GordonEvent::Failed(e) => {
                msg.done = true;
                msg.error = Some(e);
                g.running = false;
            }
        }
        g.scroll.scroll_to_bottom();
    }

    // ---- Rendering -----------------------------------------------------------------

    pub fn render_gordon(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.gordon.claude.is_none() {
            self.gordon.claude = Some(Err(String::new()));
            self.detect_claude();
        }
        let focused = self.gordon.input.read(cx).is_focused(window);
        let running = self.gordon.running;
        let missing = matches!(&self.gordon.claude, Some(Err(e)) if !e.is_empty());

        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .px(px(CONTENT_PAD_X))
            .pt(px(24.))
            .pb(px(12.))
            .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child("Ask Gordon"))
            .child(beta_badge())
            .child(pill("Claude", BETA_TEXT(), BETA_BG()))
            .child(div().flex_1())
            .when(!self.gordon.messages.is_empty(), |d| {
                d.child(secondary_button("gordon-new", "New chat").on_click(cx.listener(|this, _, _, cx| this.gordon_new_chat(cx))))
            });

        let body: AnyElement = if missing {
            let err = match &self.gordon.claude {
                Some(Err(e)) => e.clone(),
                _ => String::new(),
            };
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .child(empty_state(
                    Icon::Bot,
                    "Connect Claude Code to use Ask Gordon",
                    &format!("{err} Install it, sign in once in a terminal by running `claude`, then retry."),
                ))
                .child(
                    div()
                        .px(px(14.))
                        .py(px(8.))
                        .rounded(px(6.))
                        .bg(rgb(CODE_BG()))
                        .font_family(MONO())
                        .text_size(px(13.))
                        .text_color(rgb(CODE_TEXT()))
                        .child("npm install -g @anthropic-ai/claude-code"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(10.))
                        .child(primary_button("gordon-retry", "Retry").on_click(cx.listener(|this, _, _, cx| {
                            this.detect_claude();
                            cx.notify();
                        })))
                        .child(secondary_button("gordon-docs", "Claude Code docs").on_click(cx.listener(|_, _, _, cx| {
                            cx.open_url("https://docs.anthropic.com/en/docs/claude-code/overview")
                        }))),
                )
                .into_any_element()
        } else if self.gordon.messages.is_empty() {
            let mut grid = div().flex().flex_wrap().gap(px(12.)).justify_center().max_w(px(780.));
            for (ix, (q, sub)) in SUGGESTIONS.iter().enumerate() {
                let q = q.to_string();
                grid = grid.child(
                    div()
                        .id(("sugg", ix))
                        .w(px(250.))
                        .p(px(14.))
                        .rounded(px(8.))
                        .bg(rgb(SURFACE()))
                        .border_1()
                        .border_color(rgb(CARD_BORDER()))
                        .cursor_pointer()
                        .hover(|s| s.border_color(rgb(BLUE())))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(div().text_size(px(13.5)).font_weight(FontWeight::MEDIUM).child(q.clone()))
                        .child(div().text_size(px(12.)).text_color(rgb(TEXT_MUTED())).child(*sub))
                        .on_click(cx.listener(move |this, _, _, cx| this.gordon_send(q.clone(), cx))),
                );
            }
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(14.))
                .px(px(CONTENT_PAD_X))
                .child(icon(Icon::Sparkles, 44., BLUE()))
                .child(div().text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child("How can I help with Docker today?"))
                .child(
                    div()
                        .text_size(px(13.5))
                        .text_color(rgb(TEXT_MUTED()))
                        .child("Gordon runs Claude Code on your machine and can look at your containers, logs and images."),
                )
                .child(div().h(px(10.)))
                .child(grid)
                .into_any_element()
        } else {
            let mut list = div()
                .id("gordon-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.gordon.scroll)
                .flex()
                .flex_col()
                .items_center()
                .pb(px(20.));
            for ix in 0..self.gordon.messages.len() {
                list = list.child(self.render_chat_msg(ix, cx));
            }
            list.into_any_element()
        };

        let input = self.gordon.input.clone();
        let composer = div()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .px(px(CONTENT_PAD_X))
            .pb(px(16.))
            .pt(px(8.))
            .child(
                div()
                    .w_full()
                    .max_w(px(780.))
                    .min_h(px(48.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .pl(px(16.))
                    .pr(px(8.))
                    .rounded(px(10.))
                    .bg(rgb(SURFACE()))
                    .border_1()
                    .border_color(rgb(if focused { BLUE() } else { INPUT_BORDER() }))
                    .text_size(px(14.))
                    .child(input)
                    .child(if running {
                        icon_button("gordon-stop", Icon::Stop, 14., RED())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.gordon_stop();
                                cx.notify();
                            }))
                            .into_any_element()
                    } else {
                        div()
                            .id("gordon-send")
                            .size(px(34.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(8.))
                            .bg(rgb(BLUE()))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(BLUE_HOVER())))
                            .child(icon(Icon::Send, 15., 0xffffff))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let t = this.gordon.input.read(cx).text().to_string();
                                this.gordon_send(t, cx);
                            }))
                            .into_any_element()
                    }),
            )
            .child(
                div()
                    .mt(px(6.))
                    .max_w(px(780.))
                    .flex()
                    .gap(px(6.))
                    .text_size(px(11.5))
                    .text_color(rgb(TEXT_MUTED()))
                    .child(if self.prefs.claude_allow_actions {
                        "Claude can run any docker command (Settings → Ask Gordon)."
                    } else {
                        "Claude can run read-only docker commands. Answers may be inaccurate — check before running commands."
                    }),
            );

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .child(body)
            .when(!missing, |d| d.child(composer))
            .into_any_element()
    }

    fn render_chat_msg(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let msg = &self.gordon.messages[ix];
        if let Role::User = msg.role {
            let text = match msg.segments.first() {
                Some(Segment::Text(t)) => t.clone(),
                _ => String::new(),
            };
            return div()
                .w_full()
                .max_w(px(780.))
                .mt(px(18.))
                .flex()
                .justify_end()
                .child(
                    div()
                        .max_w(px(600.))
                        .px(px(14.))
                        .py(px(9.))
                        .rounded(px(12.))
                        .bg(rgb(SELECTED_BG()))
                        .text_size(px(14.))
                        .child(text),
                )
                .into_any_element();
        }
        let mut col = div().flex_1().min_w_0().flex().flex_col().gap(px(8.)).text_size(px(14.));
        for (si, seg) in msg.segments.iter().enumerate() {
            match seg {
                Segment::Text(t) => {
                    if !t.trim().is_empty() {
                        col = col.child(self.render_markdown(t, ix * 1000 + si, cx));
                    }
                }
                Segment::Tool { summary, output, is_error, expanded, .. } => {
                    let (expanded, done) = (*expanded, output.is_some());
                    let out = output.clone().unwrap_or_default();
                    col = col.child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id(("tool", ix * 1000 + si))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .px(px(10.))
                                    .py(px(6.))
                                    .rounded(px(6.))
                                    .bg(rgb(SURFACE()))
                                    .border_1()
                                    .border_color(rgb(CARD_BORDER()))
                                    .cursor_pointer()
                                    .text_size(px(12.5))
                                    .child(icon(Icon::Terminal, 13., if *is_error { RED() } else if done { GREEN() } else { ORANGE() }))
                                    .child(div().text_color(rgb(TEXT_MUTED())).child(if done { "Ran" } else { "Running" }))
                                    .child(div().flex_1().min_w_0().truncate().font_family(MONO()).child(summary.clone()))
                                    .child(icon(if expanded { Icon::ChevronDown } else { Icon::ChevronRight }, 13., ICON_MUTED()))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(Segment::Tool { expanded, .. }) =
                                            this.gordon.messages.get_mut(ix).and_then(|m| m.segments.get_mut(si))
                                        {
                                            *expanded = !*expanded;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .when(expanded && done, |d| {
                                d.child(
                                    div()
                                        .mt(px(4.))
                                        .p(px(10.))
                                        .max_h(px(260.))
                                        .overflow_hidden()
                                        .rounded(px(6.))
                                        .bg(rgb(CODE_BG()))
                                        .font_family(MONO())
                                        .text_size(px(12.))
                                        .text_color(rgb(CODE_TEXT()))
                                        .child(crate::format::truncate(&out, 4000)),
                                )
                            }),
                    );
                }
            }
        }
        if !msg.done && msg.segments.iter().all(|s| matches!(s, Segment::Text(t) if t.is_empty())) {
            col = col.child(div().text_color(rgb(TEXT_MUTED())).child("Thinking…"));
        }
        if let Some(e) = &msg.error {
            col = col.child(
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(6.))
                    .bg(rgb(RED_BG()))
                    .text_color(rgb(RED_FG()))
                    .text_size(px(13.))
                    .child(e.clone()),
            );
        }
        if msg.done && msg.error.is_none() {
            let text: String = msg
                .segments
                .iter()
                .filter_map(|s| if let Segment::Text(t) = s { Some(t.as_str()) } else { None })
                .collect::<Vec<_>>()
                .join("\n\n");
            let meta = match (msg.duration_ms, msg.cost) {
                (Some(ms), Some(c)) => format!("{:.1}s · ${:.3}", ms as f64 / 1000.0, c),
                (Some(ms), None) => format!("{:.1}s", ms as f64 / 1000.0),
                _ => String::new(),
            };
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(11.5))
                    .text_color(rgb(TEXT_MUTED()))
                    .child(
                        icon_button(("copy-answer", ix), Icon::Copy, 13., ICON_MUTED())
                            .on_click(cx.listener(move |this, _, _, cx| this.copy_to_clipboard(text.clone(), "Answer", cx))),
                    )
                    .child(meta),
            );
        }
        div()
            .w_full()
            .max_w(px(780.))
            .mt(px(18.))
            .flex()
            .items_start()
            .gap(px(12.))
            .child(
                div()
                    .size(px(28.))
                    .flex_none()
                    .rounded_full()
                    .bg(rgb(BETA_BG()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(Icon::Sparkles, 15., BLUE())),
            )
            .child(col)
            .into_any_element()
    }

    /// A small Markdown renderer: headings, lists, quotes, fenced code blocks
    /// (with copy buttons), tables and inline `code`, **bold**, *italic*.
    pub fn render_markdown(&self, text: &str, id_base: usize, cx: &mut Context<Self>) -> AnyElement {
        let mut col = div().flex().flex_col().gap(px(6.));
        let lines: Vec<&str> = text.lines().collect();
        let mut i = 0;
        let mut block = 0;
        while i < lines.len() {
            let line = lines[i];
            let trimmed = line.trim_start();
            if let Some(lang) = trimmed.strip_prefix("```") {
                let lang = lang.trim().to_string();
                let mut code = Vec::new();
                i += 1;
                while i < lines.len() && !lines[i].trim_start().starts_with("```") {
                    code.push(lines[i]);
                    i += 1;
                }
                i += 1;
                let code = code.join("\n");
                let copy = code.clone();
                block += 1;
                col = col.child(
                    div()
                        .flex()
                        .flex_col()
                        .rounded(px(6.))
                        .bg(rgb(CODE_BG()))
                        .border_1()
                        .border_color(rgb(CARD_BORDER()))
                        .overflow_hidden()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .px(px(10.))
                                .py(px(4.))
                                .border_b_1()
                                .border_color(rgba(0xffffff10))
                                .text_size(px(11.5))
                                .text_color(rgb(0x8a96a6))
                                .child(if lang.is_empty() { "code".to_string() } else { lang })
                                .child(div().flex_1())
                                .child(
                                    div()
                                        .id(("md-copy", id_base * 100 + block))
                                        .flex()
                                        .items_center()
                                        .gap(px(4.))
                                        .cursor_pointer()
                                        .hover(|s| s.text_color(rgb(0xffffff)))
                                        .child(icon(Icon::Copy, 12., 0x8a96a6))
                                        .child("Copy")
                                        .on_click(cx.listener(move |this, _, _, cx| this.copy_to_clipboard(copy.clone(), "Code", cx))),
                                ),
                        )
                        .child(
                            div()
                                .p(px(10.))
                                .font_family(MONO())
                                .text_size(px(12.5))
                                .text_color(rgb(CODE_TEXT()))
                                .children(code.lines().map(|l| {
                                    div().min_h(px(17.)).whitespace_nowrap().child(SharedString::from(l.replace('\t', "    ")))
                                })),
                        ),
                );
                continue;
            }
            if trimmed.is_empty() {
                i += 1;
                continue;
            }
            if trimmed.starts_with('|') {
                let mut rows = Vec::new();
                while i < lines.len() && lines[i].trim_start().starts_with('|') {
                    let row = lines[i].trim();
                    if !row.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
                        rows.push(row.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect::<Vec<_>>());
                    }
                    i += 1;
                }
                let mut table = div().flex().flex_col().rounded(px(6.)).border_1().border_color(rgb(TABLE_LINE())).overflow_hidden();
                for (ri, r) in rows.iter().enumerate() {
                    let mut row = div().flex().border_b_1().border_color(rgb(TABLE_LINE())).when(ri == 0, |d| d.bg(rgb(SURFACE())));
                    for cell in r {
                        row = row.child(
                            grow(div(), 1.0)
                                .px(px(10.))
                                .py(px(5.))
                                .text_size(px(13.))
                                .when(ri == 0, |d| d.font_weight(FontWeight::SEMIBOLD))
                                .child(inline(cell)),
                        );
                    }
                    table = table.child(row);
                }
                col = col.child(table);
                continue;
            }
            let heading = trimmed.chars().take_while(|c| *c == '#').count();
            if heading > 0 && heading <= 6 && trimmed[heading..].starts_with(' ') {
                let size = match heading {
                    1 => 19.,
                    2 => 17.,
                    _ => 15.,
                };
                col = col.child(
                    div()
                        .mt(px(6.))
                        .text_size(px(size))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(inline(trimmed[heading..].trim())),
                );
                i += 1;
                continue;
            }
            if trimmed == "---" || trimmed == "***" {
                col = col.child(div().h(px(1.)).my(px(4.)).bg(rgb(TABLE_LINE())));
                i += 1;
                continue;
            }
            if let Some(q) = trimmed.strip_prefix("> ") {
                col = col.child(div().pl(px(10.)).border_l_2().border_color(rgb(TABLE_HEAD_LINE())).text_color(rgb(TEXT_SECONDARY())).child(inline(q)));
                i += 1;
                continue;
            }
            let indent = (line.len() - trimmed.len()) as f32;
            let bullet = if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
                Some(("•".to_string(), &trimmed[2..]))
            } else {
                let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
                if digits > 0 && trimmed[digits..].starts_with(". ") {
                    Some((trimmed[..digits + 1].to_string(), &trimmed[digits + 2..]))
                } else {
                    None
                }
            };
            if let Some((mark, rest)) = bullet {
                col = col.child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .pl(px(4. + indent * 6.))
                        .child(div().flex_none().min_w(px(14.)).text_color(rgb(TEXT_MUTED())).child(mark))
                        .child(div().flex_1().min_w_0().child(inline(rest))),
                );
                i += 1;
                continue;
            }
            // Paragraph: gather consecutive plain lines.
            let mut para = vec![trimmed];
            i += 1;
            while i < lines.len() {
                let t = lines[i].trim_start();
                if t.is_empty() || t.starts_with('#') || t.starts_with("```") || t.starts_with("- ") || t.starts_with("* ")
                    || t.starts_with('|') || t.starts_with("> ")
                    || t.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) && t.contains(". ")
                {
                    break;
                }
                para.push(t);
                i += 1;
            }
            col = col.child(div().line_height(px(21.)).child(inline(&para.join(" "))));
        }
        col.into_any_element()
    }
}

/// Inline Markdown: `code`, **bold**, *italic* and [links](url).
fn inline(text: &str) -> StyledText {
    let mut out = String::new();
    let mut runs: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            if let Some(end) = chars[i + 1..].iter().position(|&x| x == '`') {
                let s: String = chars[i + 1..i + 1 + end].iter().collect();
                let start = out.len();
                out.push_str(&s);
                runs.push((start..out.len(), HighlightStyle {
                    color: Some(rgb(if is_light() { 0xb02a6b } else { 0xf0b3d0 }).into()),
                    background_color: Some(rgb(SURFACE_HI()).into()),
                    ..Default::default()
                }));
                i += end + 2;
                continue;
            }
        }
        if c == '*' && chars.get(i + 1) == Some(&'*') {
            if let Some(end) = (i + 2..chars.len().saturating_sub(1)).find(|&j| chars[j] == '*' && chars[j + 1] == '*') {
                let s: String = chars[i + 2..end].iter().collect();
                let start = out.len();
                out.push_str(&s);
                runs.push((start..out.len(), HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), ..Default::default() }));
                i = end + 2;
                continue;
            }
        }
        if (c == '*' || c == '_') && chars.get(i + 1).map(|n| !n.is_whitespace()).unwrap_or(false) {
            if let Some(end) = chars[i + 1..].iter().position(|&x| x == c) {
                if end > 0 {
                    let s: String = chars[i + 1..i + 1 + end].iter().collect();
                    let start = out.len();
                    out.push_str(&s);
                    runs.push((start..out.len(), HighlightStyle { font_style: Some(gpui::FontStyle::Italic), ..Default::default() }));
                    i += end + 2;
                    continue;
                }
            }
        }
        if c == '[' {
            if let Some(close) = chars[i..].iter().position(|&x| x == ']') {
                let close = i + close;
                if chars.get(close + 1) == Some(&'(') {
                    if let Some(paren) = chars[close..].iter().position(|&x| x == ')') {
                        let label: String = chars[i + 1..close].iter().collect();
                        let start = out.len();
                        out.push_str(&label);
                        runs.push((start..out.len(), HighlightStyle {
                            color: Some(rgb(BLUE()).into()),
                            underline: Some(gpui::UnderlineStyle { thickness: px(1.), color: None, wavy: false }),
                            ..Default::default()
                        }));
                        i = close + paren + 1;
                        continue;
                    }
                }
            }
        }
        out.push(c);
        i += 1;
    }
    StyledText::new(out).with_highlights(runs)
}
