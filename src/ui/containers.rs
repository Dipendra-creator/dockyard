//! The Containers list page.

use super::components::*;
use crate::app::*;
use crate::assets::Icon;
use crate::docker::{ContainerAction, ContainerSummary};
use crate::format;
use crate::theme::*;
use gpui::{
    div, prelude::*, px, rgb, AnyElement, ClickEvent, Context, Div, FontWeight, Window,
};
use std::cmp::Ordering;

const W_CHECK: f32 = 44.;
const W_CHEVRON: f32 = 30.;
const W_DOT: f32 = 34.;
const W_ACTIONS: f32 = 148.;

#[derive(Clone)]
enum RowModel {
    Group { project: String, ids: Vec<String> },
    Container { id: String, child: bool },
}

fn col_weight(c: Col) -> f32 {
    match c {
        Col::Id => 1.3,
        Col::Image => 1.0,
        Col::Ports => 1.55,
        Col::Cpu => 1.0,
        Col::Memory => 1.35,
        Col::MemPct => 0.95,
        Col::LastStarted => 1.15,
    }
}

fn col_sort_key(c: Col) -> SortKey {
    match c {
        Col::Id => SortKey::Id,
        Col::Image => SortKey::Image,
        Col::Ports => SortKey::Ports,
        Col::Cpu => SortKey::Cpu,
        Col::Memory => SortKey::Memory,
        Col::MemPct => SortKey::MemPct,
        Col::LastStarted => SortKey::LastStarted,
    }
}

/// "Up 5 days" -> "5 days ago"; "Exited (0) 7 weeks ago" -> "7 weeks ago".
pub fn last_started(c: &ContainerSummary) -> String {
    let s = c.status.as_str();
    if let Some(rest) = s.strip_prefix("Up ") {
        let rest = rest.split(" (").next().unwrap_or(rest);
        if rest.starts_with("Less than") {
            return "just now".into();
        }
        let rest = rest.replace("About an", "1").replace("About a", "1");
        return format!("{rest} ago");
    }
    if let Some(idx) = s.find(") ") {
        return s[idx + 2..].to_string();
    }
    if s.is_empty() {
        "-".into()
    } else {
        s.to_string()
    }
}

impl AppView {
    fn cstat(&self, id: &str) -> (f64, u64, u64) {
        self.stats
            .get(id)
            .map(|s| (s.latest.cpu_percent, s.latest.mem_used, s.latest.mem_limit))
            .unwrap_or((0.0, 0, 0))
    }

    fn container_rows(&self, cx: &Context<Self>) -> Vec<RowModel> {
        let q = self.containers_ui.search.read(cx).text().to_lowercase();
        let ui = &self.containers_ui;
        let matches = |c: &ContainerSummary| {
            (!ui.only_running || c.is_running() || c.is_paused())
                && (q.is_empty()
                    || c.name().to_lowercase().contains(&q)
                    || c.image.to_lowercase().contains(&q)
                    || c.id.starts_with(&q)
                    || c.compose_project().map(|p| p.to_lowercase().contains(&q)).unwrap_or(false))
        };

        // Group compose projects; keep standalone containers top-level.
        let mut groups: Vec<(String, Vec<&ContainerSummary>)> = Vec::new();
        let mut singles: Vec<&ContainerSummary> = Vec::new();
        for c in self.containers.iter().filter(|c| matches(c)) {
            match c.compose_project() {
                Some(p) => match groups.iter_mut().find(|(name, _)| name == p) {
                    Some((_, v)) => v.push(c),
                    None => groups.push((p.to_string(), vec![c])),
                },
                None => singles.push(c),
            }
        }

        let (key, asc) = ui.sort;
        let ckey = |c: &ContainerSummary| -> SortVal {
            let (cpu, mem, lim) = self.cstat(&c.id);
            match key {
                SortKey::Name => SortVal::S(c.name().to_lowercase()),
                SortKey::Id => SortVal::S(c.id.clone()),
                SortKey::Image => SortVal::S(c.display_image().to_lowercase()),
                SortKey::Ports => SortVal::N(c.port_mappings().first().map(|p| p.0 as f64).unwrap_or(f64::MAX)),
                SortKey::Cpu => SortVal::N(cpu),
                SortKey::Memory => SortVal::N(mem as f64),
                SortKey::MemPct => SortVal::N(if lim > 0 { mem as f64 / lim as f64 } else { 0.0 }),
                SortKey::LastStarted => SortVal::N(-(c.created as f64)),
                _ => SortVal::S(c.name().to_lowercase()),
            }
        };

        enum Top<'a> {
            G(String, Vec<&'a ContainerSummary>),
            C(&'a ContainerSummary),
        }
        let mut top: Vec<(SortVal, Top)> = Vec::new();
        for (p, mut members) in groups {
            members.sort_by_key(|c| c.name());
            let val = match key {
                SortKey::Name => SortVal::S(p.to_lowercase()),
                SortKey::Id | SortKey::Image | SortKey::Ports => SortVal::S(String::new()),
                SortKey::Cpu => SortVal::N(members.iter().map(|c| self.cstat(&c.id).0).sum()),
                SortKey::Memory | SortKey::MemPct => {
                    SortVal::N(members.iter().map(|c| self.cstat(&c.id).1 as f64).sum())
                }
                _ => SortVal::N(-(members.iter().map(|c| c.created).max().unwrap_or(0) as f64)),
            };
            top.push((val, Top::G(p, members)));
        }
        for c in singles {
            top.push((ckey(c), Top::C(c)));
        }
        top.sort_by(|a, b| {
            let o = a.0.cmp(&b.0);
            if asc {
                o
            } else {
                o.reverse()
            }
        });

        let mut rows = Vec::new();
        for (_, t) in top {
            match t {
                Top::G(p, members) => {
                    let expanded = ui.expanded.contains(&p) || !q.is_empty();
                    rows.push(RowModel::Group {
                        project: p.clone(),
                        ids: members.iter().map(|c| c.id.clone()).collect(),
                    });
                    if expanded {
                        for c in members {
                            rows.push(RowModel::Container {
                                id: c.id.clone(),
                                child: true,
                            });
                        }
                    }
                }
                Top::C(c) => rows.push(RowModel::Container {
                    id: c.id.clone(),
                    child: false,
                }),
            }
        }
        rows
    }

    pub fn render_containers(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.container_rows(cx);
        let top_level = rows
            .iter()
            .filter(|r| !matches!(r, RowModel::Container { child: true, .. }))
            .count();
        let visible_ids: Vec<String> = self
            .containers
            .iter()
            .filter(|c| {
                rows.iter().any(|r| match r {
                    RowModel::Container { id, .. } => *id == c.id,
                    RowModel::Group { ids, .. } => ids.contains(&c.id),
                })
            })
            .map(|c| c.id.clone())
            .collect();
        let search_focused = self.containers_ui.search.read(cx).is_focused(window);

        let mut body = div()
            .id("containers-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.containers_ui.scroll)
            .flex()
            .flex_col();
        if rows.is_empty() {
            body = body.child(if self.containers.is_empty() {
                empty_state(
                    Icon::Containers,
                    "Your running containers show up here",
                    "A container is an isolated environment for your code. Run an image from the Images view or with `docker run` to get started.",
                )
            } else {
                empty_state(Icon::Search, "No containers found", "Try a different search or filter.")
            });
        } else {
            for (ix, row) in rows.iter().enumerate() {
                body = body.child(self.render_container_row(ix, row, cx));
            }
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(24.))
            .child({
                let running = self.containers.iter().filter(|c| c.is_running()).count();
                let stopped = self.containers.len() - running;
                let unhealthy = self.containers.iter().filter(|c| c.health() == crate::docker::Health::Unhealthy).count();
                let crashed = self.containers.iter().filter(|c| c.crashed()).count();
                page_header("Containers")
                    .child(
                        give_feedback("c-feedback")
                            .on_click(cx.listener(|_, _, _, cx| cx.open_url("https://github.com/docker/desktop-feedback"))),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .text_size(px(13.))
                            .text_color(rgb(TEXT_MUTED()))
                            .child(div().flex().items_center().gap(px(6.)).child(status_dot(Dot::Running)).child(format!("{running} running")))
                            .child(div().flex().items_center().gap(px(6.)).child(status_dot(Dot::Stopped)).child(format!("{stopped} stopped")))
                            .when(unhealthy > 0, |d| d.child(pill(format!("{unhealthy} unhealthy"), RED_FG(), RED_BG())))
                            .when(crashed > 0, |d| d.child(pill(format!("{crashed} crashed"), RED_FG(), RED_BG()))),
                    )
            })
            .child(self.render_usage_bar(cx))
            .child(self.render_containers_toolbar(&visible_ids, search_focused, cx))
            .child(self.render_containers_header(&visible_ids, cx))
            .child(body)
            .child(
                div()
                    .h(px(46.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_end()
                    .text_size(px(14.))
                    .child(format!(
                        "Showing {top_level} item{}",
                        if top_level == 1 { "" } else { "s" }
                    )),
            )
            .into_any_element()
    }

    fn render_usage_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (cpu, mem) = self.totals();
        let ncpu = self.info.as_ref().map(|i| i.ncpu).unwrap_or(0);
        let mem_total = self.info.as_ref().map(|i| i.mem_total).unwrap_or(0).max(0) as u64;
        let show = self.containers_ui.show_charts;

        let stat = |label: &'static str, main: String, rest: String, note: Option<String>| {
            div()
                .flex()
                .flex_col()
                .gap(px(9.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .child(label)
                        .child(icon(Icon::Info, 15., ICON_MUTED())),
                )
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(17.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(GREEN()))
                                .child(main),
                        )
                        .child(
                            div()
                                .text_size(px(17.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT_MUTED()))
                                .child(rest),
                        )
                        .when_some(note, |d, n| {
                            d.child(div().text_size(px(12.)).text_color(rgb(TEXT_MUTED())).child(n))
                        }),
                )
        };

        let mut wrap = div().flex().flex_col().flex_none().mt(px(26.)).px(px(14.5));
        wrap = wrap.child(
            div()
                .flex()
                .items_start()
                .child(
                    div().w(px(478.)).flex_none().child(stat(
                        "Container CPU usage",
                        format!("{:.2}%", cpu),
                        format!("/ {}%", ncpu * 100),
                        Some(format!("({ncpu} CPUs available)")),
                    )),
                )
                .child(div().flex_1().child(stat(
                    "Container memory usage",
                    format::bytes(mem),
                    format!("/ {}", format::bytes(mem_total)),
                    None,
                )))
                .child(
                    div()
                        .id("show-charts")
                        .text_size(px(13.5))
                        .text_color(rgb(BLUE()))
                        .cursor_pointer()
                        .hover(|s| s.text_color(rgb(BLUE_HOVER())))
                        .child(if show { "Hide charts" } else { "Show charts" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.containers_ui.show_charts = !this.containers_ui.show_charts;
                            cx.notify();
                        })),
                ),
        );
        if show {
            let cpu_vals: Vec<f32> = self.cpu_history.iter().cloned().collect();
            let mem_vals: Vec<f32> = self.mem_history.iter().cloned().collect();
            let cpu_max = cpu_vals.iter().cloned().fold(0.0f32, f32::max).max(5.0) * 1.25;
            let mem_peak = mem_vals.iter().cloned().fold(0.0f32, f32::max);
            let mem_max = (mem_peak * 1.3).min(mem_total.max(1) as f32).max(64.0 * 1024.0 * 1024.0);
            let card = |title: String, chart: AnyElement| {
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .rounded(px(6.))
                    .bg(rgb(SURFACE()))
                    .child(div().text_size(px(12.5)).text_color(rgb(TEXT_MUTED())).child(title))
                    .child(div().h(px(110.)).child(chart))
            };
            wrap = wrap.child(
                div()
                    .mt(px(14.))
                    .flex()
                    .gap(px(16.))
                    .child(card(
                        format!("CPU usage · last {} seconds · peak {:.1}%", HISTORY, cpu_max / 1.25),
                        line_chart(cpu_vals, HISTORY, cpu_max, BLUE()),
                    ))
                    .child(card(
                        format!("Memory usage · peak {} of {}", format::bytes(mem_peak as u64), format::bytes(mem_total)),
                        line_chart(mem_vals, HISTORY, mem_max, GREEN()),
                    )),
            );
        }
        wrap
    }

    fn render_containers_toolbar(
        &mut self,
        visible_ids: &[String],
        search_focused: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected: Vec<String> = self.containers_ui.selected.iter().cloned().collect();
        let n = selected.len();
        let _ = visible_ids;
        div()
            .mt(px(36.))
            .mb(px(12.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(20.))
            .child(search_field(&self.containers_ui.search, search_focused, 242.))
            .child(
                icon_button("columns", Icon::Columns, 19., BLUE()).on_click(cx.listener(
                    |this, e: &ClickEvent, _, cx| {
                        this.menu = Some(MenuState {
                            kind: MenuKind::Columns,
                            pos: e.position(),
                        });
                        cx.notify();
                    },
                )),
            )
            .child(
                div()
                    .id("only-running")
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .cursor_pointer()
                    .child(toggle("only-running-toggle", self.containers_ui.only_running))
                    .child(
                        div()
                            .text_size(px(14.5))
                            .text_color(rgb(ICON_MUTED()))
                            .child("Only show running containers"),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.containers_ui.only_running = !this.containers_ui.only_running;
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .when(n > 0, |d| {
                let (s1, s2, s3) = (selected.clone(), selected.clone(), selected.clone());
                d.child(
                    div()
                        .text_size(px(13.5))
                        .text_color(rgb(TEXT_MUTED()))
                        .child(format!("{n} selected")),
                )
                .child(secondary_button("bulk-start", "Start").on_click(cx.listener(
                    move |this, _, _, cx| this.container_action(s1.clone(), ContainerAction::Start, cx),
                )))
                .child(secondary_button("bulk-stop", "Stop").on_click(cx.listener(
                    move |this, _, _, cx| this.container_action(s2.clone(), ContainerAction::Stop, cx),
                )))
                .child(danger_button("bulk-delete", "Delete").on_click(cx.listener(
                    move |this, _, _, cx| {
                        let list = s3
                            .iter()
                            .map(|id| (id.clone(), this.container_name(id)))
                            .collect();
                        this.confirm(DeleteAction::Containers(list), cx);
                    },
                )))
            })
    }

    fn header_cell(&self, id: &'static str, label: &'static str, key: SortKey, right: bool, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let (k, asc) = self.containers_ui.sort;
        let active = k == key;
        div()
            .id(id)
            .h_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .when(right, |d| d.justify_end())
            .pr(px(10.))
            .cursor_pointer()
            .child(div().truncate().child(label))
            .when(active, |d| {
                d.child(icon(if asc { Icon::ArrowUp } else { Icon::ArrowDown }, 15., BLUE()))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                let (k, asc) = this.containers_ui.sort;
                this.containers_ui.sort = if k == key { (key, !asc) } else { (key, true) };
                cx.notify();
            }))
    }

    fn render_containers_header(&mut self, visible_ids: &[String], cx: &mut Context<Self>) -> impl IntoElement {
        let all_selected = !visible_ids.is_empty()
            && visible_ids.iter().all(|id| self.containers_ui.selected.contains(id));
        let some_selected = !self.containers_ui.selected.is_empty();
        let ids: Vec<String> = visible_ids.to_vec();
        let mut row = div()
            .h(px(36.))
            .flex_none()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(rgb(TABLE_HEAD_LINE()))
            .text_size(px(14.5))
            .font_weight(FontWeight::MEDIUM)
            .child(
                fixed(W_CHECK).flex().items_center().pl(px(15.)).child(
                    checkbox("c-all", all_selected, some_selected && !all_selected).on_click(cx.listener(
                        move |this, _, _, cx| {
                            if all_selected || some_selected {
                                this.containers_ui.selected.clear();
                            } else {
                                this.containers_ui.selected.extend(ids.iter().cloned());
                            }
                            cx.notify();
                        },
                    )),
                ),
            )
            .child(fixed(W_CHEVRON))
            .child(fixed(W_DOT))
            .child(grow(div(), 1.35).h_full().child(self.header_cell("h-name", "Name", SortKey::Name, false, cx)));
        for c in Col::ALL {
            if !self.containers_ui.visible.contains(&c) {
                continue;
            }
            let label = match c {
                Col::Memory => "Memory usage",
                other => other.label(),
            };
            let id: &'static str = match c {
                Col::Id => "h-id",
                Col::Image => "h-image",
                Col::Ports => "h-ports",
                Col::Cpu => "h-cpu",
                Col::Memory => "h-mem",
                Col::MemPct => "h-mempct",
                Col::LastStarted => "h-last",
            };
            row = row.child(
                grow(div(), col_weight(c))
                    .h_full()
                    .child(self.header_cell(id, label, col_sort_key(c), c == Col::Cpu, cx)),
            );
        }
        row.child(
            fixed(W_ACTIONS)
                .h_full()
                .flex()
                .items_center()
                .pl(px(10.))
                .border_l_1()
                .border_color(rgb(TABLE_HEAD_LINE()))
                .child("Actions"),
        )
    }

    fn render_container_row(&self, ix: usize, row: &RowModel, cx: &mut Context<Self>) -> AnyElement {
        match row {
            RowModel::Group { project, ids } => self.render_group_row(ix, project, ids, cx),
            RowModel::Container { id, child } => match self.container(id) {
                Some(c) => self.render_single_row(ix, c, *child, cx),
                None => div().into_any_element(),
            },
        }
    }

    fn row_base(&self, ix: usize, selected: bool) -> gpui::Stateful<Div> {
        div()
            .id(("crow", ix))
            .group("crow")
            .h(px(ROW_H()))
            .flex_none()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(rgb(TABLE_LINE()))
            .text_size(px(14.5))
            .cursor_pointer()
            .when(selected, |d| d.bg(rgb(ROW_SELECTED())))
            .when(!selected, |d| d.hover(|s| s.bg(rgb(ROW_HOVER()))))
    }

    fn actions_cell(
        &self,
        ix: usize,
        running: bool,
        busy: bool,
        on_toggle: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        on_menu: impl Fn(&mut Self, &ClickEvent, &mut Context<Self>) + 'static,
        on_delete: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let toggle_btn = if running {
            icon_button(("act-stop", ix), Icon::Stop, 17., BLUE())
        } else {
            icon_button(("act-start", ix), Icon::Play, 19., BLUE())
        };
        fixed(W_ACTIONS)
            .h_full()
            .flex()
            .items_center()
            .pl(px(10.))
            .border_l_1()
            .border_color(rgb(TABLE_HEAD_LINE()))
            .child(
                toggle_btn
                    .when(busy, |d| d.opacity(0.35))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        if !busy {
                            on_toggle(this, window, cx);
                        }
                    })),
            )
            .child(div().w(px(9.)))
            .child(
                icon_button(("act-more", ix), Icon::More, 17., BLUE()).on_click(cx.listener(
                    move |this, e: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        on_menu(this, e, cx);
                    },
                )),
            )
            .child(div().ml(px(14.)).mr(px(13.)).w(px(1.)).h(px(20.)).bg(rgb(TABLE_LINE())))
            .child(
                icon_button(("act-del", ix), Icon::Trash, 18., RED()).on_click(cx.listener(
                    move |this, _, _, cx| {
                        cx.stop_propagation();
                        on_delete(this, cx);
                    },
                )),
            )
    }

    fn render_group_row(&self, ix: usize, project: &str, ids: &[String], cx: &mut Context<Self>) -> AnyElement {
        let members: Vec<&ContainerSummary> = ids.iter().filter_map(|id| self.container(id)).collect();
        let running = members.iter().filter(|c| c.is_running()).count();
        let dot = if running == 0 {
            Dot::Stopped
        } else if running == members.len() {
            Dot::Running
        } else {
            Dot::Partial
        };
        let expanded = self.containers_ui.expanded.contains(project)
            || !self.containers_ui.search.read(cx).text().is_empty();
        let cpu: f64 = ids.iter().map(|id| self.cstat(id).0).sum();
        let mem: u64 = ids.iter().map(|id| self.cstat(id).1).sum();
        let lim: u64 = ids.iter().map(|id| self.cstat(id).2).max().unwrap_or(0);
        let all_sel = ids.iter().all(|id| self.containers_ui.selected.contains(id));
        let some_sel = ids.iter().any(|id| self.containers_ui.selected.contains(id));
        let busy = ids.iter().any(|id| self.pending.contains(id));

        let p = project.to_string();
        let mut row = self
            .row_base(ix, all_sel)
            .on_click(cx.listener({
                let p = p.clone();
                move |this, _, _, cx| {
                    if !this.containers_ui.expanded.remove(&p) {
                        this.containers_ui.expanded.insert(p.clone());
                    }
                    cx.notify();
                }
            }))
            .child(fixed(W_CHECK).flex().items_center().pl(px(15.)).child(
                checkbox(("gsel", ix), all_sel, some_sel && !all_sel).on_click(cx.listener({
                    let ids = ids.to_vec();
                    move |this, _, _, cx| {
                        cx.stop_propagation();
                        if all_sel {
                            for id in &ids {
                                this.containers_ui.selected.remove(id);
                            }
                        } else {
                            this.containers_ui.selected.extend(ids.iter().cloned());
                        }
                        cx.notify();
                    }
                })),
            ))
            .child(
                fixed(W_CHEVRON)
                    .flex()
                    .items_center()
                    .child(icon(if expanded { Icon::ChevronDown } else { Icon::ChevronRight }, 16., BLUE())),
            )
            .child(fixed(W_DOT).flex().items_center().pl(px(8.)).child(status_dot(dot)))
            .child(
                grow(div(), 1.35).flex().items_center().pr(px(10.)).child(
                    div()
                        .min_w_0()
                        .truncate()
                        .border_b_1()
                        .border_dashed()
                        .border_color(rgb(DASH()))
                        .child(project.to_string()),
                ),
            );
        for c in Col::ALL {
            if !self.containers_ui.visible.contains(&c) {
                continue;
            }
            let text: String = match c {
                Col::Cpu => format!("{:.2}%", cpu).replace(".00%", "%"),
                Col::Memory => {
                    if running > 0 {
                        format!("{} / {}", format::bytes(mem), format::bytes(lim))
                    } else {
                        "0B / 0B".into()
                    }
                }
                Col::MemPct => {
                    if lim > 0 {
                        format!("{:.2}%", mem as f64 / lim as f64 * 100.0)
                    } else {
                        "0%".into()
                    }
                }
                Col::LastStarted => members
                    .iter()
                    .max_by_key(|c| c.created)
                    .map(|c| last_started(c))
                    .unwrap_or_default(),
                _ => "-".into(),
            };
            row = row.child(
                grow(div(), col_weight(c))
                    .pr(px(10.))
                    .flex()
                    .when(c == Col::Cpu, |d| d.justify_end())
                    .child(div().truncate().child(text)),
            );
        }
        let ids_toggle = ids.to_vec();
        let ids_delete: Vec<String> = ids.to_vec();
        let p_menu = p.clone();
        row.child(self.actions_cell(
            ix,
            running > 0,
            busy,
            move |this, _, cx| {
                let action = if running > 0 { ContainerAction::Stop } else { ContainerAction::Start };
                let targets: Vec<String> = ids_toggle
                    .iter()
                    .filter(|id| {
                        this.container(id)
                            .map(|c| if running > 0 { c.is_running() } else { !c.is_running() })
                            .unwrap_or(false)
                    })
                    .cloned()
                    .collect();
                this.container_action(targets, action, cx);
            },
            move |this, e, cx| {
                this.menu = Some(MenuState {
                    kind: MenuKind::Group(p_menu.clone()),
                    pos: e.position(),
                });
                cx.notify();
            },
            move |this, cx| {
                let list = ids_delete
                    .iter()
                    .map(|id| (id.clone(), this.container_name(id)))
                    .collect();
                this.confirm(DeleteAction::Containers(list), cx);
            },
            cx,
        ))
        .into_any_element()
    }

    fn render_single_row(&self, ix: usize, c: &ContainerSummary, child: bool, cx: &mut Context<Self>) -> AnyElement {
        let id = c.id.clone();
        let selected = self.containers_ui.selected.contains(&id);
        let busy = self.pending.contains(&id);
        let running = c.is_running();
        let paused = c.is_paused();
        let dot = if running {
            Dot::Running
        } else if paused {
            Dot::Paused
        } else if c.state == "dead" || c.state == "restarting" || c.crashed() {
            Dot::Error
        } else {
            Dot::Stopped
        };
        let (cpu, mem, lim) = self.cstat(&id);
        let name = c.name();
        let display_name = if child {
            // Compose containers: show the service-qualified name like Docker Desktop.
            name.clone()
        } else {
            name.clone()
        };

        let mut row = self
            .row_base(ix, selected)
            .on_click(cx.listener({
                let id = id.clone();
                move |this, _, window, cx| this.open_container(id.clone(), window, cx)
            }))
            .child(fixed(W_CHECK).flex().items_center().pl(px(15.)).child(
                checkbox(("csel", ix), selected, false).on_click(cx.listener({
                    let id = id.clone();
                    move |this, _, _, cx| {
                        cx.stop_propagation();
                        if !this.containers_ui.selected.remove(&id) {
                            this.containers_ui.selected.insert(id.clone());
                        }
                        cx.notify();
                    }
                })),
            ))
            .child(fixed(W_CHEVRON))
            .child(
                fixed(W_DOT)
                    .flex()
                    .items_center()
                    .pl(px(if child { 14. } else { 8. }))
                    .child(status_dot(dot)),
            )
            .child(
                grow(div(), 1.35)
                    .flex()
                    .items_center()
                    .pr(px(10.))
                    .when(child, |d| d.pl(px(12.)))
                    .gap(px(6.))
                    .child(div().min_w_0().truncate().child(display_name))
                    .when(c.health() == crate::docker::Health::Unhealthy, |d| d.child(pill("unhealthy", RED_FG(), RED_BG())))
                    .when(c.health() == crate::docker::Health::Starting, |d| d.child(pill("starting", ORANGE(), ORANGE_BG())))
                    .when(c.health() == crate::docker::Health::Healthy, |d| d.child(icon(Icon::Heart, 11., GREEN())))
                    .when(c.crashed(), |d| d.child(pill(format!("exit {}", c.exit_code().unwrap_or(0)), RED_FG(), RED_BG()))),
            );

        for col in Col::ALL {
            if !self.containers_ui.visible.contains(&col) {
                continue;
            }
            let cell = grow(div(), col_weight(col)).h_full().flex().items_center().pr(px(10.));
            let cell: Div = match col {
                Col::Id => {
                    let full = c.id.clone();
                    cell.relative()
                        .child(div().min_w_0().truncate().child(c.short_id().to_string()))
                        .child(
                            div()
                                .id(("copy-id", ix))
                                .absolute()
                                .right(px(8.))
                                .px(px(4.))
                                .bg(rgb(ROW_HOVER()))
                                .opacity(0.)
                                .group_hover("crow", |s| s.opacity(1.))
                                .child(icon(Icon::Copy, 14., ICON_MUTED()))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.copy_to_clipboard(full.clone(), "Container ID", cx);
                                })),
                        )
                }
                Col::Image => {
                    let image_id = c.image_id.clone();
                    let image = c.image.clone();
                    cell.child(link(("img-link", ix), c.display_image()).on_click(cx.listener(
                        move |this, _, _, cx| {
                            cx.stop_propagation();
                            let (name, tag) = crate::docker::split_image_ref(&image);
                            this.open_image(image_id.clone(), name, tag, cx);
                        },
                    )))
                }
                Col::Ports => {
                    let ports = c.port_mappings();
                    match ports.first() {
                        None => cell.child("-"),
                        Some(&(public, private)) => {
                            let more = ports.len().saturating_sub(1);
                            cell.gap(px(6.))
                                .child(
                                    div()
                                        .id(("port", ix))
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .text_color(rgb(BLUE()))
                                        .cursor_pointer()
                                        .child(div().underline().truncate().child(format!("{public}:{private}")))
                                        .child(icon(Icon::External, 13., BLUE()))
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            cx.stop_propagation();
                                            cx.open_url(&format!("http://localhost:{public}"));
                                        })),
                                )
                                .when(more > 0, |d| {
                                    d.child(
                                        div()
                                            .flex_none()
                                            .text_size(px(12.5))
                                            .text_color(rgb(TEXT_MUTED()))
                                            .child(format!("+{more}")),
                                    )
                                })
                        }
                    }
                }
                Col::Cpu => {
                    let hist: Vec<f32> = self
                        .stats
                        .get(&c.id)
                        .map(|s| s.history.iter().map(|p| p.cpu).collect())
                        .unwrap_or_default();
                    let peak = hist.iter().cloned().fold(0.0f32, f32::max).max(2.0);
                    cell.justify_end()
                        .gap(px(8.))
                        .when(running && hist.len() > 1, |d| {
                            d.child(div().w(px(38.)).h(px(16.)).flex_none().child(sparkline(hist, 30, peak * 1.2, BLUE())))
                        })
                        .child(if running {
                            format!("{:.2}%", cpu)
                        } else {
                            "0%".to_string()
                        })
                }
                Col::Memory => cell.child(div().truncate().child(if running && lim > 0 {
                    format!("{} / {}", format::bytes(mem), format::bytes(lim))
                } else {
                    "0B / 0B".into()
                })),
                Col::MemPct => cell.child(div().truncate().child(if running && lim > 0 {
                    format!("{:.2}%", mem as f64 / lim as f64 * 100.0)
                } else {
                    "0%".into()
                })),
                Col::LastStarted => cell.child(div().truncate().child(last_started(c))),
            };
            row = row.child(cell);
        }

        let id_t = id.clone();
        let id_m = id.clone();
        let id_d = id.clone();
        let name_d = name.clone();
        row.child(self.actions_cell(
            ix,
            running || paused,
            busy,
            move |this, _, cx| {
                let action = if paused {
                    ContainerAction::Unpause
                } else if running {
                    ContainerAction::Stop
                } else {
                    ContainerAction::Start
                };
                this.container_action(vec![id_t.clone()], action, cx);
            },
            move |this, e, cx| {
                this.menu = Some(MenuState {
                    kind: MenuKind::Container(id_m.clone()),
                    pos: e.position(),
                });
                cx.notify();
            },
            move |this, cx| {
                this.confirm(DeleteAction::Containers(vec![(id_d.clone(), name_d.clone())]), cx);
            },
            cx,
        ))
        .into_any_element()
    }
}

enum SortVal {
    S(String),
    N(f64),
}

// All comparisons go through `cmp`, so NaN sorts consistently.
impl PartialEq for SortVal {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for SortVal {}

impl PartialOrd for SortVal {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SortVal {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (SortVal::S(a), SortVal::S(b)) => a.cmp(b),
            (SortVal::N(a), SortVal::N(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
            (SortVal::S(_), SortVal::N(_)) => Ordering::Less,
            (SortVal::N(_), SortVal::S(_)) => Ordering::Greater,
        }
    }
}
