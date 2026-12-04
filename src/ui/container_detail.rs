//! Container details: Logs, Inspect, Bind mounts, Exec, Files, Stats.

use super::components::*;
use crate::app::*;
use crate::assets::Icon;
use crate::docker::{ContainerAction, ContainerSummary};
use crate::format;
use crate::theme::*;
use gpui::{
    div, prelude::*, px, rgb, uniform_list, AnyElement, Context, Div, FontWeight,
    ListHorizontalSizingBehavior, SharedString, UniformListScrollHandle, Window,
};
use super::logs::{render_line, Level, LevelFilter, LogLine};
use std::rc::Rc;
use std::sync::Arc;

/// A scrollable, monospace, virtualized text viewer.
pub fn code_view(
    id: &'static str,
    lines: Rc<Vec<SharedString>>,
    scroll: &UniformListScrollHandle,
    empty_text: &'static str,
) -> AnyElement {
    if lines.is_empty() {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(TEXT_MUTED()))
            .text_size(px(13.))
            .child(empty_text)
            .into_any_element();
    }
    let longest = lines
        .iter()
        .enumerate()
        .max_by_key(|(_, l)| l.len())
        .map(|(i, _)| i);
    let count = lines.len();
    uniform_list(id, count, move |range, _window, _cx| {
        range
            .map(|ix| {
                div()
                    .h(px(19.))
                    .px(px(14.))
                    .whitespace_nowrap()
                    .child(lines[ix].clone())
            })
            .collect()
    })
    .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
    .with_width_from_item(longest)
    .track_scroll(scroll.clone())
    .size_full()
    .font_family(MONO())
    .text_size(px(12.5))
    .line_height(px(19.))
    .text_color(rgb(CODE_TEXT()))
    .into_any_element()
}

fn panel() -> Div {
    div()
        .flex_1()
        .min_h_0()
        .rounded(px(4.))
        .bg(rgb(CODE_BG()))
        .border_1()
        .border_color(rgb(TABLE_LINE()))
        .overflow_hidden()
}

impl AppView {
    pub fn render_container_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(d) = self.detail.as_ref() else {
            return div().into_any_element();
        };
        let id = d.id.clone();
        let cur_tab = d.tab;
        let Some(c) = self.container(&id).cloned() else {
            return div().into_any_element();
        };

        let content = match cur_tab {
            DetailTab::Logs => self.render_logs_tab(window, cx),
            DetailTab::Overview => self.render_overview_tab(cx),
            DetailTab::Processes => self.render_processes_tab(c.is_running(), cx),
            DetailTab::Inspect => self.render_inspect_tab(cx),
            DetailTab::Mounts => self.render_mounts_tab(&c),
            DetailTab::Exec => self.render_exec_tab(&c, window, cx),
            DetailTab::Files => self.render_files_tab(&c, cx),
            DetailTab::Stats => self.render_stats_tab(&c),
        };

        let tabs = [
            (DetailTab::Logs, "Logs"),
            (DetailTab::Overview, "Overview"),
            (DetailTab::Inspect, "Inspect"),
            (DetailTab::Mounts, "Bind mounts"),
            (DetailTab::Exec, "Exec"),
            (DetailTab::Files, "Files"),
            (DetailTab::Stats, "Stats"),
            (DetailTab::Processes, "Processes"),
        ];
        let mut tab_bar = div()
            .flex()
            .flex_none()
            .items_end()
            .mt(px(16.))
            .border_b_1()
            .border_color(rgb(TABLE_LINE()));
        for (t, label) in tabs {
            tab_bar = tab_bar.child(tab(label, label, t == cur_tab).on_click(cx.listener(move |this, _, window, cx| {
                this.select_detail_tab(t, window, cx);
            })));
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(20.))
            .pb(px(16.))
            .child(self.render_detail_header(&c, cx))
            .child(tab_bar)
            .child(div().flex_1().min_h_0().pt(px(14.)).flex().flex_col().child(content))
            .into_any_element()
    }

    pub fn select_detail_tab(&mut self, t: DetailTab, window: &mut Window, cx: &mut Context<Self>) {
        let mut load_files = false;
        let running = self
            .detail
            .as_ref()
            .and_then(|d| self.container(&d.id))
            .map(|c| c.is_running())
            .unwrap_or(false);
        if let Some(d) = self.detail.as_mut() {
            d.tab = t;
            load_files = t == DetailTab::Files && d.files.is_none() && !d.files_loading;
        }
        match t {
            DetailTab::Inspect | DetailTab::Overview => self.reload_inspect(),
            DetailTab::Processes => self.load_top(),
            DetailTab::Exec if running => self.open_terminal(window, cx),
            _ => {}
        }
        if load_files {
            self.load_files("/".into(), cx);
        }
        cx.notify();
    }

    fn render_detail_header(&mut self, c: &ContainerSummary, cx: &mut Context<Self>) -> impl IntoElement {
        let running = c.is_running();
        let paused = c.is_paused();
        let busy = self.pending.contains(&c.id);
        let id = c.id.clone();
        let ports = c.port_mappings();
        let image = c.image.clone();
        let image_id = c.image_id.clone();
        let status_text = if running {
            format!("Running ({})", super::containers::last_started(c))
        } else if paused {
            "Paused".to_string()
        } else {
            format!("{} ({})", capitalize(&c.state), super::containers::last_started(c))
        };
        let dot = if running {
            Dot::Running
        } else if paused {
            Dot::Paused
        } else {
            Dot::Stopped
        };

        let btn = |id: &'static str, i: Icon, color: u32, label: &'static str| {
            div()
                .id(id)
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.))
                .child(icon_button((id, 0usize), i, 18., color).when(busy, |d| d.opacity(0.4)))
                .child(div().text_size(px(10.5)).text_color(rgb(TEXT_MUTED())).child(label))
        };

        let (i1, i2, i3) = (id.clone(), id.clone(), id.clone());
        let (i4, name) = (id.clone(), c.name());
        div()
            .flex()
            .flex_none()
            .items_start()
            .gap(px(12.))
            .child(
                icon_button("detail-back", Icon::ArrowLeft, 20., TEXT())
                    .mt(px(-2.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_detail();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(status_dot(dot))
                            .child(
                                div()
                                    .text_size(px(19.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(c.name()),
                            )
                            .child({
                                let rid = id.clone();
                                icon_button("detail-rename", Icon::Edit, 13., ICON_MUTED()).on_click(cx.listener(
                                    move |this, _, window, cx| this.open_rename(rid.clone(), window, cx),
                                ))
                            })
                            .when(c.health() == crate::docker::Health::Unhealthy, |d| d.child(pill("unhealthy", RED_FG(), RED_BG())))
                            .when(c.health() == crate::docker::Health::Healthy, |d| d.child(pill("healthy", GREEN(), GREEN_BG())))
                            .when(c.health() == crate::docker::Health::Starting, |d| d.child(pill("starting", ORANGE(), ORANGE_BG())))
                            .when(c.crashed(), |d| d.child(pill(format!("exit {}", c.exit_code().unwrap_or(0)), RED_FG(), RED_BG()))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .text_size(px(13.5))
                            .child(link("detail-image", image.clone()).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let (n, t) = crate::docker::split_image_ref(&image);
                                    this.open_image(image_id.clone(), n, t, cx);
                                },
                            )))
                            .children(ports.iter().take(4).enumerate().map(|(ix, &(pub_, priv_))| {
                                div()
                                    .id(("detail-port", ix))
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .text_color(rgb(BLUE()))
                                    .cursor_pointer()
                                    .child(div().underline().child(format!("{pub_}:{priv_}")))
                                    .child(icon(Icon::External, 12., BLUE()))
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.open_url(&format!("http://localhost:{pub_}"))
                                    }))
                            }))
                            .child(
                                div()
                                    .id("detail-id")
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .text_color(rgb(TEXT_MUTED()))
                                    .cursor_pointer()
                                    .child(c.short_id().to_string())
                                    .child(icon(Icon::Copy, 12., TEXT_MUTED()))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_to_clipboard(i4.clone(), "Container ID", cx)
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .mr(px(18.))
                    .child(div().text_size(px(10.5)).text_color(rgb(TEXT_MUTED())).child("STATUS"))
                    .child(div().text_size(px(13.5)).child(status_text)),
            )
            .child(if running || paused {
                btn("d-stop", Icon::Stop, BLUE(), "Stop")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.container_action(vec![i1.clone()], ContainerAction::Stop, cx)
                    }))
                    .into_any_element()
            } else {
                btn("d-start", Icon::Play, BLUE(), "Start")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.container_action(vec![i1.clone()], ContainerAction::Start, cx)
                    }))
                    .into_any_element()
            })
            .when(running || paused, |d| {
                let i = id.clone();
                d.child(
                    btn(
                        "d-pause",
                        if paused { Icon::Play } else { Icon::Pause },
                        BLUE(),
                        if paused { "Resume" } else { "Pause" },
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let a = if paused { ContainerAction::Unpause } else { ContainerAction::Pause };
                        this.container_action(vec![i.clone()], a, cx)
                    })),
                )
            })
            .child(btn("d-restart", Icon::Restart, BLUE(), "Restart").on_click(cx.listener(
                move |this, _, _, cx| this.container_action(vec![i2.clone()], ContainerAction::Restart, cx),
            )))
            .child(btn("d-delete", Icon::Trash, RED(), "Delete").on_click(cx.listener(
                move |this, _, _, cx| {
                    this.confirm(DeleteAction::Containers(vec![(i3.clone(), name.clone())]), cx)
                },
            )))
    }

    fn render_logs_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let show_time = self.prefs.logs_timestamps;
        let d = self.detail.as_ref().unwrap();
        let q = d.logs_search.read(cx).text().to_lowercase();
        let focused = d.logs_search.read(cx).is_focused(window);
        let filter = d.logs_filter;
        let errors = d.logs.iter().filter(|l| l.level == Level::Error).count();
        let warnings = d.logs.iter().filter(|l| l.level == Level::Warn).count();
        let lines: Vec<Arc<LogLine>> = d
            .logs
            .iter()
            .filter(|l| match filter {
                LevelFilter::All => true,
                LevelFilter::Warnings => l.level >= Level::Warn,
                LevelFilter::Errors => l.level == Level::Error,
            })
            .filter(|l| q.is_empty() || l.text.to_lowercase().contains(&q))
            .cloned()
            .collect();
        let total = d.logs.len();
        let shown = lines.len();
        let follow = d.logs_follow;
        let ended = d.logs_ended;
        let err = d.logs_error.clone();
        let scroll = d.logs_scroll.clone();
        let search = d.logs_search.clone();
        let name = self.container_name(&d.id);
        let export: Vec<Arc<LogLine>> = d.logs.clone();

        let list: AnyElement = if lines.is_empty() {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(TEXT_MUTED()))
                .text_size(px(13.))
                .child(if total == 0 { "No logs yet" } else { "No matching lines" })
                .into_any_element()
        } else {
            let longest = lines.iter().enumerate().max_by_key(|(_, l)| l.text.len()).map(|(i, _)| i);
            let lines = Rc::new(lines);
            let query = q.clone();
            uniform_list("logs-list", shown, move |range, _w, _cx| {
                range.map(|ix| render_line(&lines[ix], &query, show_time)).collect()
            })
            .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
            .with_width_from_item(longest)
            .track_scroll(scroll.clone())
            .size_full()
            .font_family(MONO())
            .text_size(px(12.5))
            .line_height(px(19.))
            .text_color(rgb(CODE_TEXT()))
            .into_any_element()
        };

        let seg = |id: &'static str, label: String, f: LevelFilter, cx: &mut Context<Self>| {
            segment(id, label, filter == f).on_click(cx.listener(move |this, _, _, cx| {
                if let Some(d) = this.detail.as_mut() {
                    d.logs_filter = f;
                }
                cx.notify();
            }))
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(12.))
                    .child(search_field(&search, focused, 260.))
                    .child(
                        segmented()
                            .child(seg("lf-all", "All".into(), LevelFilter::All, cx))
                            .child(seg("lf-warn", format!("Warnings {}", warnings + errors), LevelFilter::Warnings, cx))
                            .child(seg("lf-err", format!("Errors {errors}"), LevelFilter::Errors, cx)),
                    )
                    .child(
                        div()
                            .id("logs-ts")
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .cursor_pointer()
                            .child(toggle("logs-ts-t", show_time))
                            .child(div().text_size(px(13.)).text_color(rgb(ICON_MUTED())).child("Timestamps"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prefs.logs_timestamps = !this.prefs.logs_timestamps;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("logs-follow")
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .cursor_pointer()
                            .child(toggle("logs-follow-t", follow))
                            .child(div().text_size(px(13.)).text_color(rgb(ICON_MUTED())).child("Follow"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(d) = this.detail.as_mut() {
                                    d.logs_follow = !d.logs_follow;
                                    if d.logs_follow && !d.logs.is_empty() {
                                        d.logs_scroll.scroll_to_item(d.logs.len() - 1, gpui::ScrollStrategy::Bottom);
                                    }
                                }
                                cx.notify();
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(TEXT_MUTED()))
                            .child(if shown == total {
                                format!("{total} lines")
                            } else {
                                format!("{shown} of {total}")
                            }),
                    )
                    .child(icon_button("logs-save", Icon::Save, 16., BLUE()).on_click(cx.listener(
                        move |this, _, _, cx| this.save_logs(&name, &export, cx),
                    )))
                    .child(icon_button("logs-copy", Icon::Copy, 16., BLUE()).on_click(cx.listener(|this, _, _, cx| {
                        let text = this
                            .detail
                            .as_ref()
                            .map(|d| d.logs.iter().map(|l| l.text.to_string()).collect::<Vec<_>>().join("\n"))
                            .unwrap_or_default();
                        this.copy_to_clipboard(text, "Logs", cx)
                    })))
                    .child(icon_button("logs-clear", Icon::Trash, 16., BLUE()).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(d) = this.detail.as_mut() {
                            d.logs.clear();
                        }
                        cx.notify();
                    })))
                    .child(icon_button("logs-reload", Icon::Refresh, 16., BLUE()).on_click(cx.listener(|this, _, _, cx| this.start_logs(cx)))),
            )
            .child(panel().child(list))
            .when(ended || err.is_some(), |d| {
                d.child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(rgb(if err.is_some() { RED() } else { TEXT_MUTED() }))
                        .child(match err {
                            Some(e) => format!("Log stream error: {e}"),
                            None => "Log stream ended — the container is not running. It resumes automatically when the container starts.".into(),
                        }),
                )
            })
            .into_any_element()
    }

    /// Writes all log lines (with timestamps) to ~/Downloads.
    pub fn save_logs(&mut self, name: &str, lines: &[Arc<LogLine>], cx: &mut Context<Self>) {
        let dir = crate::platform::downloads_dir();
        let file = dir.join(format!(
            "{name}-logs-{}.log",
            chrono::Local::now().format("%Y%m%d-%H%M%S")
        ));
        let body: String = lines
            .iter()
            .map(|l| match (&l.date, &l.time) {
                (Some(d), Some(t)) => format!("{d} {t}  {}\n", l.text),
                _ => format!("{}\n", l.text),
            })
            .collect();
        match std::fs::write(&file, body) {
            Ok(()) => {
                crate::platform::reveal(&file);
                self.push_notification(NotifyKind::Success, format!("Saved logs to {}", file.display()), cx);
            }
            Err(e) => self.push_notification(NotifyKind::Error, format!("Couldn't save logs: {e}"), cx),
        }
    }

    fn render_inspect_tab(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let d = self.detail.as_ref().unwrap();
        let lines = Rc::new(d.inspect_lines.clone());
        let text = d.inspect_lines.iter().map(|s| s.as_ref()).collect::<Vec<&str>>().join("\n");
        let scroll = d.inspect_scroll.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .child(div().text_size(px(13.)).text_color(rgb(TEXT_MUTED())).child("Raw container configuration (docker inspect)"))
                    .child(div().flex_1())
                    .child(secondary_button("inspect-copy", "Copy").on_click(cx.listener(
                        move |this, _, _, cx| this.copy_to_clipboard(text.clone(), "Inspect output", cx),
                    )))
                    .child(
                        secondary_button("inspect-refresh", "Refresh")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.reload_inspect();
                                cx.notify();
                            })),
                    ),
            )
            .child(panel().child(code_view("inspect-list", lines, &scroll, "Loading…")))
            .into_any_element()
    }

    fn render_mounts_tab(&self, c: &ContainerSummary) -> AnyElement {
        if c.mounts.is_empty() {
            return empty_state(
                Icon::Folder,
                "No mounts",
                "This container has no bind mounts or volumes.",
            )
            .into_any_element();
        }
        let head = div()
            .h(px(36.))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(rgb(TABLE_HEAD_LINE()))
            .font_weight(FontWeight::MEDIUM)
            .child(grow(div(), 0.6).child("Type"))
            .child(grow(div(), 2.2).child("Source (host)"))
            .child(grow(div(), 1.8).child("Destination (container)"))
            .child(grow(div(), 0.6).child("Mode"));
        let mut list = div().flex().flex_col().text_size(px(13.5)).child(head);
        for m in &c.mounts {
            let source = match (&m.name, m.kind.as_str()) {
                (Some(n), "volume") => n.clone(),
                _ => m.source.clone(),
            };
            list = list.child(
                div()
                    .h(px(ROW_H()))
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(TABLE_LINE()))
                    .child(grow(div(), 0.6).child(m.kind.clone()))
                    .child(grow(div(), 2.2).pr(px(10.)).child(div().truncate().child(source)))
                    .child(grow(div(), 1.8).pr(px(10.)).child(div().truncate().child(m.destination.clone())))
                    .child(grow(div(), 0.6).child(if m.rw { "rw" } else { "ro" })),
            );
        }
        list.into_any_element()
    }

    fn render_exec_tab(&mut self, c: &ContainerSummary, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let id = c.id.clone();
        if !c.is_running() {
            return div()
                .flex()
                .flex_col()
                .items_center()
                .child(empty_state(
                    Icon::Terminal,
                    "Container is not running",
                    "Start the container to open an interactive shell inside it.",
                ))
                .child(primary_button("exec-start", "Start container").on_click(cx.listener(
                    move |this, _, _, cx| this.container_action(vec![id.clone()], ContainerAction::Start, cx),
                )))
                .into_any_element();
        }
        let d = self.detail.as_ref().unwrap();
        let Some(term) = d.terminal.clone() else {
            return div()
                .flex()
                .flex_col()
                .items_center()
                .child(empty_state(Icon::Terminal, "Interactive terminal", "Open a shell (bash, ash or sh) inside the container."))
                .child(primary_button("exec-open", "Open terminal").on_click(cx.listener(|this, _, window, cx| this.open_terminal(window, cx))))
                .into_any_element();
        };
        let title = term.read(cx).title.clone();
        let id2 = c.id.clone();
        let (t1, t2) = (term.clone(), term.clone());
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(10.))
                    .child(icon(Icon::Terminal, 15., GREEN()))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(TEXT_SECONDARY()))
                            .child(title.unwrap_or_else(|| format!("{} — interactive shell", c.name()))),
                    )
                    .child(div().text_size(px(12.)).text_color(rgb(TEXT_MUTED())).child("⌘V paste · ⌘K clear · ⌘⇧C copy output"))
                    .child(div().flex_1())
                    .child(secondary_button("term-copy", "Copy output").on_click(cx.listener(move |this, _, _, cx| {
                        let text = t1.read(cx).all_text();
                        this.copy_to_clipboard(text, "Terminal output", cx)
                    })))
                    .child(secondary_button("term-reconnect", "Reconnect").on_click(cx.listener(move |_, _, window, cx| {
                        t2.update(cx, |t, cx| {
                            t.connect();
                            cx.notify();
                        });
                        let h = t2.read(cx).focus_handle();
                        window.focus(&h);
                    })))
                    .child(secondary_button("exec-external", "Open in Terminal.app").on_click(
                        cx.listener(move |this, _, _, cx| this.open_in_terminal(&id2, cx)),
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(TABLE_LINE()))
                    .overflow_hidden()
                    .child(term),
            )
            .into_any_element()
    }

    fn render_files_tab(&mut self, c: &ContainerSummary, cx: &mut Context<Self>) -> AnyElement {
        let id = c.id.clone();
        if !c.is_running() {
            return div()
                .flex()
                .flex_col()
                .items_center()
                .child(empty_state(
                    Icon::Folder,
                    "Container is not running",
                    "Start the container to browse its filesystem.",
                ))
                .child(primary_button("files-start", "Start container").on_click(cx.listener(
                    move |this, _, _, cx| this.container_action(vec![id.clone()], ContainerAction::Start, cx),
                )))
                .into_any_element();
        }
        let d = self.detail.as_ref().unwrap();
        let path = d.files_path.clone();

        if let Some((fpath, content)) = &d.file_view {
            let lines: Vec<SharedString> = match content {
                Ok(l) => l.clone(),
                Err(e) => vec![SharedString::from(format!("Error: {e}"))],
            };
            let scroll = d.file_scroll.clone();
            return div()
                .size_full()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(10.))
                        .child(icon_button("file-back", Icon::ArrowLeft, 16., TEXT()).on_click(
                            cx.listener(|this, _, _, cx| {
                                if let Some(d) = this.detail.as_mut() {
                                    d.file_view = None;
                                }
                                cx.notify();
                            }),
                        ))
                        .child(div().font_family(MONO()).text_size(px(13.)).child(fpath.clone()))
                        .child(div().flex_1())
                        .child(div().text_size(px(12.)).text_color(rgb(TEXT_MUTED())).child("Showing up to 256 KB")),
                )
                .child(panel().child(code_view("file-content", Rc::new(lines), &scroll, "Empty file")))
                .into_any_element();
        }

        // Breadcrumbs
        let mut crumbs = div().flex().items_center().gap(px(4.)).text_size(px(13.5));
        crumbs = crumbs.child(link("crumb-root", "/").on_click(cx.listener(|this, _, _, cx| this.load_files("/".into(), cx))));
        let mut acc = String::new();
        for (ix, part) in path.split('/').filter(|p| !p.is_empty()).enumerate() {
            acc.push('/');
            acc.push_str(part);
            let target = acc.clone();
            crumbs = crumbs
                .child(div().text_color(rgb(TEXT_MUTED())).child(if ix == 0 { "" } else { "/" }))
                .child(link(("crumb", ix), part.to_string()).on_click(cx.listener(move |this, _, _, cx| {
                    this.load_files(target.clone(), cx)
                })));
        }
        let parent = {
            let trimmed = path.trim_end_matches('/');
            match trimmed.rfind('/') {
                Some(0) | None => "/".to_string(),
                Some(i) => trimmed[..i].to_string(),
            }
        };
        let path_r = path.clone();

        let mut list = div()
            .id("files-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&d.files_scroll)
            .flex()
            .flex_col()
            .text_size(px(13.5));
        match &d.files {
            None => list = list.child(div().p(px(14.)).text_color(rgb(TEXT_MUTED())).child("Loading…")),
            Some(Err(e)) => list = list.child(div().p(px(14.)).text_color(rgb(RED())).child(e.clone())),
            Some(Ok(entries)) if entries.is_empty() => {
                list = list.child(div().p(px(14.)).text_color(rgb(TEXT_MUTED())).child("Empty directory"))
            }
            Some(Ok(entries)) => {
                for (ix, e) in entries.iter().enumerate() {
                    let full = if path.ends_with('/') {
                        format!("{path}{}", e.name)
                    } else {
                        format!("{path}/{}", e.name)
                    };
                    let is_dir = e.is_dir || (e.is_link && !e.name.contains('.'));
                    list = list.child(
                        div()
                            .id(("file", ix))
                            .h(px(32.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .px(px(12.))
                            .border_b_1()
                            .border_color(rgb(TABLE_LINE()))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(ROW_HOVER())))
                            .child(
                                grow(div(), 3.0)
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(icon(
                                        if e.is_dir { Icon::Folder } else if e.is_link { Icon::Link } else { Icon::File },
                                        15.,
                                        if e.is_dir { BLUE() } else { ICON_MUTED() },
                                    ))
                                    .child(div().truncate().child(e.name.clone())),
                            )
                            .child(grow(div(), 1.0).text_color(rgb(TEXT_MUTED())).child(e.size.clone()))
                            .child(grow(div(), 1.4).text_color(rgb(TEXT_MUTED())).child(e.modified.clone()))
                            .child(grow(div(), 1.2).font_family(MONO()).text_size(px(12.)).text_color(rgb(TEXT_MUTED())).child(e.perms.clone()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if is_dir {
                                    this.load_files(full.clone(), cx)
                                } else {
                                    this.view_file(full.clone(), cx)
                                }
                            })),
                    );
                }
            }
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .child(icon_button("files-up", Icon::ArrowUp, 16., BLUE()).on_click(cx.listener(
                        move |this, _, _, cx| this.load_files(parent.clone(), cx),
                    )))
                    .child(crumbs)
                    .child(div().flex_1())
                    .child(icon_button("files-refresh", Icon::Refresh, 16., BLUE()).on_click(cx.listener(
                        move |this, _, _, cx| this.load_files(path_r.clone(), cx),
                    ))),
            )
            .child(
                div()
                    .h(px(30.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .px(px(12.))
                    .border_b_1()
                    .border_color(rgb(TABLE_HEAD_LINE()))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(grow(div(), 3.0).child("Name"))
                    .child(grow(div(), 1.0).child("Size"))
                    .child(grow(div(), 1.4).child("Modified"))
                    .child(grow(div(), 1.2).child("Mode")),
            )
            .child(list)
            .into_any_element()
    }

    fn render_stats_tab(&self, c: &ContainerSummary) -> AnyElement {
        if !c.is_running() {
            return empty_state(
                Icon::Engine,
                "No stats available",
                "Live resource usage appears here while the container is running.",
            )
            .into_any_element();
        }
        let Some(s) = self.stats.get(&c.id) else {
            return div().text_color(rgb(TEXT_MUTED())).child("Collecting stats…").into_any_element();
        };
        let hist: Vec<StatPoint> = s.history.iter().cloned().collect();
        let cpu: Vec<f32> = hist.iter().map(|p| p.cpu).collect();
        let mem: Vec<f32> = hist.iter().map(|p| p.mem).collect();
        let rx: Vec<f32> = hist.iter().map(|p| p.rx).collect();
        let tx: Vec<f32> = hist.iter().map(|p| p.tx).collect();
        let rd: Vec<f32> = hist.iter().map(|p| p.read).collect();
        let wr: Vec<f32> = hist.iter().map(|p| p.write).collect();
        let cpu_max = cpu.iter().cloned().fold(0.0f32, f32::max).max(5.0) * 1.25;
        let mem_max = (mem.iter().cloned().fold(0.0f32, f32::max) * 1.3)
            .min(s.latest.mem_limit as f32)
            .max(1024.0 * 1024.0);
        let net_max = rx.iter().chain(tx.iter()).cloned().fold(0.0f32, f32::max).max(1024.0) * 1.25;
        let io_max = rd.iter().chain(wr.iter()).cloned().fold(0.0f32, f32::max).max(1024.0) * 1.25;

        let card = |title: &'static str, value: String, legend: Option<(&'static str, &'static str)>, chart: AnyElement| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.))
                .p(px(14.))
                .rounded(px(6.))
                .bg(rgb(SURFACE()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(div().text_size(px(13.)).text_color(rgb(TEXT_MUTED())).child(title))
                        .child(div().flex_1())
                        .when_some(legend, |d, (a, b)| {
                            d.child(
                                div()
                                    .flex()
                                    .gap(px(12.))
                                    .text_size(px(11.5))
                                    .child(div().flex().items_center().gap(px(4.)).child(div().size(px(8.)).rounded_full().bg(rgb(BLUE()))).child(a))
                                    .child(div().flex().items_center().gap(px(4.)).child(div().size(px(8.)).rounded_full().bg(rgb(GREEN()))).child(b)),
                            )
                        }),
                )
                .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(value))
                .child(div().h(px(130.)).relative().child(chart))
        };
        let overlay = |a: AnyElement, b: AnyElement| {
            div()
                .size_full()
                .relative()
                .child(div().absolute().inset_0().child(a))
                .child(div().absolute().inset_0().child(b))
                .into_any_element()
        };
        div()
            .id("stats-scroll")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .child(card(
                        "CPU usage",
                        format!("{:.2}%", s.latest.cpu_percent),
                        None,
                        line_chart(cpu, HISTORY, cpu_max, BLUE()),
                    ))
                    .child(card(
                        "Memory usage",
                        format!(
                            "{} / {}",
                            format::bytes(s.latest.mem_used),
                            format::bytes(s.latest.mem_limit)
                        ),
                        None,
                        line_chart(mem, HISTORY, mem_max, GREEN()),
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .child(card(
                        "Network I/O",
                        format!("↓ {}  ↑ {}", format::rate(s.rx_rate), format::rate(s.tx_rate)),
                        Some(("Received", "Sent")),
                        overlay(
                            line_chart(rx, HISTORY, net_max, BLUE()),
                            line_chart(tx, HISTORY, net_max, GREEN()),
                        ),
                    ))
                    .child(card(
                        "Disk I/O",
                        format!("R {}  W {}", format::rate(s.read_rate), format::rate(s.write_rate)),
                        Some(("Read", "Write")),
                        overlay(
                            line_chart(rd, HISTORY, io_max, BLUE()),
                            line_chart(wr, HISTORY, io_max, GREEN()),
                        ),
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(30.))
                    .text_size(px(13.))
                    .text_color(rgb(TEXT_MUTED()))
                    .child(format!("PIDs: {}", s.latest.pids))
                    .child(format!(
                        "Total network: ↓ {}  ↑ {}",
                        format::bytes(s.latest.net_rx),
                        format::bytes(s.latest.net_tx)
                    ))
                    .child(format!(
                        "Total disk: R {}  W {}",
                        format::bytes(s.latest.blk_read),
                        format::bytes(s.latest.blk_write)
                    )),
            )
            .into_any_element()
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
