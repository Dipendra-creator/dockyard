//! Log line model: timestamp splitting, ANSI color parsing and log-level
//! detection. Parsing runs on background threads; rendering on the UI thread.

use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, rgba, HighlightStyle, SharedString, StyledText};
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Normal,
    Warn,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelFilter {
    All,
    Warnings,
    Errors,
}

pub struct LogLine {
    pub time: Option<SharedString>,
    pub date: Option<SharedString>,
    pub text: SharedString,
    /// Foreground color runs from ANSI escape codes.
    pub spans: Vec<(Range<usize>, u32)>,
    pub level: Level,
}

/// xterm-style palette tuned for the dark theme (shared with the terminal).
pub const ANSI: [u32; 16] = [
    0x4d5560, 0xef6b73, 0x5fcf97, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xdcdfe4, 0x7f8a99,
    0xff7b84, 0x7ee2a8, 0xf0d08a, 0x7cc0ff, 0xd98ee8, 0x6fd0dc, 0xffffff,
];

pub fn ansi_256(n: u8) -> u32 {
    match n {
        0..=15 => ANSI[n as usize],
        16..=231 => {
            let n = n - 16;
            let c = |v: u8| if v == 0 { 0 } else { 55 + v as u32 * 40 };
            (c(n / 36) << 16) | (c((n / 6) % 6) << 8) | c(n % 6)
        }
        _ => {
            let v = 8 + (n as u32 - 232) * 10;
            (v << 16) | (v << 8) | v
        }
    }
}

pub fn parse_line(raw: &str) -> Arc<LogLine> {
    // Docker prefixes each line with an RFC3339Nano timestamp when asked.
    let (time, date, body) = match raw.split_once(' ') {
        Some((ts, rest)) if ts.len() >= 20 && ts.as_bytes().get(4) == Some(&b'-') => {
            match chrono::DateTime::parse_from_rfc3339(ts) {
                Ok(t) => {
                    let local = t.with_timezone(&chrono::Local);
                    (
                        Some(SharedString::from(local.format("%H:%M:%S%.3f").to_string())),
                        Some(SharedString::from(local.format("%Y-%m-%d").to_string())),
                        rest,
                    )
                }
                Err(_) => (None, None, raw),
            }
        }
        _ => (None, None, raw),
    };
    let (text, spans) = parse_ansi(body);
    let level = detect_level(&text);
    Arc::new(LogLine {
        time,
        date,
        text: text.into(),
        spans,
        level,
    })
}

/// Strips ANSI sequences, returning clean text and color runs.
pub fn parse_ansi(input: &str) -> (String, Vec<(Range<usize>, u32)>) {
    let mut out = String::with_capacity(input.len());
    let mut spans: Vec<(Range<usize>, u32)> = Vec::new();
    let mut fg: Option<u32> = None;
    let mut bold = false;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            match chars.peek() {
                Some('[') => {
                    chars.next();
                    let mut params = String::new();
                    let mut fin = ' ';
                    for c2 in chars.by_ref() {
                        if ('@'..='~').contains(&c2) {
                            fin = c2;
                            break;
                        }
                        params.push(c2);
                    }
                    if fin == 'm' {
                        apply_sgr(&params, &mut fg, &mut bold);
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(c2) = chars.next() {
                        if c2 == '\u{7}' {
                            break;
                        }
                        if c2 == '\u{1b}' {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {
                    chars.next();
                }
            }
            continue;
        }
        let start = out.len();
        if c == '\t' {
            out.push_str("    ");
        } else if c.is_control() {
            continue;
        } else {
            out.push(c);
        }
        if let Some(color) = fg {
            let end = out.len();
            match spans.last_mut() {
                Some((r, col)) if *col == color && r.end == start => r.end = end,
                _ => spans.push((start..end, color)),
            }
        }
    }
    (out, spans)
}

fn apply_sgr(params: &str, fg: &mut Option<u32>, bold: &mut bool) {
    let nums: Vec<u32> = if params.is_empty() {
        vec![0]
    } else {
        params
            .split([';', ':'])
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    };
    let mut i = 0;
    while i < nums.len() {
        match nums[i] {
            0 => {
                *fg = None;
                *bold = false;
            }
            1 => *bold = true,
            22 => *bold = false,
            n @ 30..=37 => *fg = Some(ANSI[(n - 30) as usize + if *bold { 8 } else { 0 }]),
            n @ 90..=97 => *fg = Some(ANSI[(n - 90) as usize + 8]),
            39 => *fg = None,
            38 => {
                if nums.get(i + 1) == Some(&5) {
                    if let Some(&n) = nums.get(i + 2) {
                        *fg = Some(ansi_256(n.min(255) as u8));
                    }
                    i += 2;
                } else if nums.get(i + 1) == Some(&2) {
                    if let (Some(&r), Some(&g), Some(&b)) = (nums.get(i + 2), nums.get(i + 3), nums.get(i + 4)) {
                        *fg = Some(((r.min(255)) << 16) | ((g.min(255)) << 8) | b.min(255));
                    }
                    i += 4;
                }
            }
            48 => {
                // Skip background color parameters.
                if nums.get(i + 1) == Some(&5) {
                    i += 2;
                } else if nums.get(i + 1) == Some(&2) {
                    i += 4;
                }
            }
            _ => {}
        }
        i += 1;
    }
}

/// Heuristic log level detection covering common formats: plain words
/// (ERROR/WARN), key=value (level=error), JSON ("level":"warn"), bracketed
/// tags ([error]) and stack traces.
pub fn detect_level(text: &str) -> Level {
    let head: String = text.chars().take(240).collect();
    let lower = head.to_ascii_lowercase();
    let has_word = |w: &str| {
        head.match_indices(w).any(|(i, m)| {
            let before = head[..i].chars().next_back();
            let after = head[i + m.len()..].chars().next();
            let boundary = |c: Option<char>| c.map(|c| !c.is_ascii_alphanumeric()).unwrap_or(true);
            boundary(before) && boundary(after)
        })
    };
    let error_markers = [
        "level=error", "level=fatal", "level=panic", "\"level\":\"error\"", "\"level\":\"fatal\"",
        "lvl=eror", "lvl=crit", "[error]", "[fatal]", "[crit]", "severity=error", "\"severity\":\"error\"",
        "traceback (most recent call last)", "uncaught exception", "unhandled exception",
    ];
    if has_word("ERROR") || has_word("FATAL") || has_word("PANIC") || has_word("CRITICAL")
        || has_word("ERR") || has_word("EMERG") || has_word("ALERT")
        || error_markers.iter().any(|m| lower.contains(m))
        || lower.starts_with("error:") || lower.starts_with("fatal:") || lower.starts_with("panic:")
        || head.contains("Exception") && (head.contains("at ") || head.contains(':'))
    {
        return Level::Error;
    }
    let warn_markers = [
        "level=warn", "\"level\":\"warn", "lvl=warn", "[warn]", "[warning]", "severity=warn",
        "\"severity\":\"warn", "warning:", "deprecat",
    ];
    if has_word("WARN") || has_word("WARNING") || has_word("Warning") || has_word("Warn")
        || warn_markers.iter().any(|m| lower.contains(m))
    {
        return Level::Warn;
    }
    Level::Normal
}

/// Combines ANSI colors and search-match highlighting into sorted,
/// non-overlapping highlight segments.
fn highlights(line: &LogLine, query: &str) -> Vec<(Range<usize>, HighlightStyle)> {
    let text = line.text.as_ref();
    let mut matches: Vec<Range<usize>> = Vec::new();
    if !query.is_empty() {
        let lower = text.to_lowercase();
        // Only highlight when lowercasing kept byte offsets aligned.
        if lower.len() == text.len() {
            let mut from = 0;
            while let Some(pos) = lower[from..].find(query) {
                let s = from + pos;
                matches.push(s..s + query.len());
                from = s + query.len().max(1);
                if from >= lower.len() {
                    break;
                }
            }
        }
    }
    if line.spans.is_empty() && matches.is_empty() {
        return Vec::new();
    }
    let mut cuts: Vec<usize> = vec![0, text.len()];
    for (r, _) in &line.spans {
        cuts.push(r.start);
        cuts.push(r.end);
    }
    for r in &matches {
        cuts.push(r.start);
        cuts.push(r.end);
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut out = Vec::new();
    for w in cuts.windows(2) {
        let (s, e) = (w[0], w[1]);
        if s >= e || !text.is_char_boundary(s) || !text.is_char_boundary(e) {
            continue;
        }
        let color = line
            .spans
            .iter()
            .find(|(r, _)| r.start <= s && e <= r.end)
            .map(|(_, c)| *c);
        let hit = matches.iter().any(|r| r.start <= s && e <= r.end);
        if color.is_none() && !hit {
            continue;
        }
        let mut style = HighlightStyle::default();
        if let Some(c) = color {
            style.color = Some(rgb(c).into());
        }
        if hit {
            style.background_color = Some(rgba(0xe5c07b55).into());
            style.color = Some(rgb(0xffffff).into());
        }
        out.push((s..e, style));
    }
    out
}

pub fn render_line(line: &LogLine, query: &str, show_time: bool) -> gpui::Div {
    let hl = highlights(line, query);
    let text = StyledText::new(line.text.clone()).with_highlights(hl);
    div()
        .h(px(19.))
        .pl(px(12.))
        .pr(px(14.))
        .flex()
        .items_center()
        .whitespace_nowrap()
        .border_l_2()
        .border_color(match line.level {
            Level::Error => rgb(RED()).into(),
            Level::Warn => rgb(ORANGE()).into(),
            Level::Normal => gpui::Hsla::transparent_black(),
        })
        .when(line.level == Level::Error, |d| d.bg(rgba(0xd55c6716)))
        .when(line.level == Level::Warn, |d| d.bg(rgba(0xce7a3112)))
        .when(show_time, |d| {
            d.child(
                div()
                    .flex_none()
                    .w(px(100.))
                    .text_color(rgb(TEXT_MUTED()))
                    .child(line.time.clone().unwrap_or_default()),
            )
        })
        .child(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timestamp_and_colors() {
        let l = parse_line("2026-11-28T07:04:04.149937798Z \u{1b}[31mERROR\u{1b}[0m boom");
        assert!(l.time.is_some());
        assert_eq!(l.text.as_ref(), "ERROR boom");
        assert_eq!(l.spans.len(), 1);
        assert_eq!(l.level, Level::Error);
    }

    #[test]
    fn detects_levels() {
        assert_eq!(detect_level("level=warn msg=\"slow\""), Level::Warn);
        assert_eq!(detect_level("{\"level\":\"error\",\"msg\":\"x\"}"), Level::Error);
        assert_eq!(detect_level("1:M * Ready to accept connections"), Level::Normal);
        assert_eq!(detect_level("0 errors found"), Level::Normal);
    }
}
