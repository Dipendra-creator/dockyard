//! Volumes list and volume details.

use super::components::*;
use crate::app::*;
use crate::assets::Icon;
use crate::format;
use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, AnyElement, ClickEvent, Context, Div, FontWeight, Window};

const W_CHECK: f32 = 44.;
const W_DOT: f32 = 30.;
const W_ACTIONS: f32 = 110.;

impl AppView {
    /// Containers that mount the given volume: (id, name).
    pub fn volume_users(&self, name: &str) -> Vec<(String, String)> {
        self.containers
            .iter()
            .filter(|c| {
                c.mounts
                    .iter()
                    .any(|m| m.kind == "volume" && m.name.as_deref() == Some(name))
            })
            .map(|c| (c.id.clone(), c.name()))
            .collect()
    }

    fn volume_header_cell(&self, id: &'static str, label: &'static str, key: SortKey, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let (k, asc) = self.volumes_ui.sort;
        div()
            .id(id)
            .h_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .child(label)
            .when(k == key, |d| d.child(icon(if asc { Icon::ArrowUp } else { Icon::ArrowDown }, 15., BLUE())))
            .on_click(cx.listener(move |this, _, _, cx| {
                let (k, asc) = this.volumes_ui.sort;
                this.volumes_ui.sort = if k == key { (key, !asc) } else { (key, true) };
                cx.notify();
            }))
    }

    pub fn render_volumes(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let q = self.volumes_ui.search.read(cx).text().to_lowercase();
        let focused = self.volumes_ui.search.read(cx).is_focused(window);
        let mut vols: Vec<(String, i64, Option<i64>, bool)> = self
            .volumes
            .iter()
            .filter(|v| q.is_empty() || v.name.to_lowercase().contains(&q))
            .map(|v| {
                let created = v.created_at.as_deref().and_then(format::parse_rfc3339).unwrap_or(0);
                let size = self.df.as_ref().and_then(|d| d.volume_size(&v.name));
                (v.name.clone(), created, size, !self.volume_users(&v.name).is_empty())
            })
            .collect();
        let (key, asc) = self.volumes_ui.sort;
        vols.sort_by(|a, b| {
            let o = match key {
                SortKey::Created => a.1.cmp(&b.1),
                SortKey::Size => a.2.unwrap_or(-1).cmp(&b.2.unwrap_or(-1)),
                _ => a.0.to_lowercase().cmp(&b.0.to_lowercase()),
            };
            if asc {
                o
            } else {
                o.reverse()
            }
        });
        let names: Vec<String> = vols.iter().map(|v| v.0.clone()).collect();
        let all_selected = !names.is_empty() && names.iter().all(|n| self.volumes_ui.selected.contains(n));
        let some_selected = !self.volumes_ui.selected.is_empty();
        let selected: Vec<String> = self.volumes_ui.selected.iter().cloned().collect();
        let count = vols.len();

        let header = div()
            .h(px(36.))
            .flex_none()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(rgb(TABLE_HEAD_LINE()))
            .text_size(px(14.5))
            .font_weight(FontWeight::MEDIUM)
            .child(fixed(W_CHECK).flex().items_center().pl(px(15.)).child(
                checkbox("v-all", all_selected, some_selected && !all_selected).on_click(cx.listener(
                    move |this, _, _, cx| {
                        if all_selected || some_selected {
                            this.volumes_ui.selected.clear();
                        } else {
                            this.volumes_ui.selected.extend(names.iter().cloned());
                        }
                        cx.notify();
                    },
                )),
            ))
            .child(fixed(W_DOT))
            .child(grow(div(), 3.0).h_full().child(self.volume_header_cell("vh-name", "Name", SortKey::Name, cx)))
            .child(grow(div(), 1.2).h_full().child(self.volume_header_cell("vh-created", "Created", SortKey::Created, cx)))
            .child(grow(div(), 1.0).h_full().child(self.volume_header_cell("vh-size", "Size", SortKey::Size, cx)))
            .child(
                fixed(W_ACTIONS)
                    .h_full()
                    .flex()
                    .items_center()
                    .pl(px(10.))
                    .border_l_1()
                    .border_color(rgb(TABLE_HEAD_LINE()))
                    .child("Actions"),
            );

        let mut body = div()
            .id("volumes-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.volumes_ui.scroll)
            .flex()
            .flex_col();
        if vols.is_empty() {
            body = body.child(if self.volumes.is_empty() {
                empty_state(Icon::Volumes, "No volumes", "Volumes store data that outlives containers. Create one to get started.")
            } else {
                empty_state(Icon::Search, "No volumes found", "Try a different search.")
            });
        }
        for (ix, (name, created, size, in_use)) in vols.into_iter().enumerate() {
            let sel = self.volumes_ui.selected.contains(&name);
            let (n1, n2, n3, n4) = (name.clone(), name.clone(), name.clone(), name.clone());
            body = body.child(
                div()
                    .id(("vrow", ix))
                    .h(px(ROW_H()))
                    .flex_none()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(TABLE_LINE()))
                    .text_size(px(14.5))
                    .cursor_pointer()
                    .when(sel, |d| d.bg(rgb(ROW_SELECTED())))
                    .when(!sel, |d| d.hover(|s| s.bg(rgb(ROW_HOVER()))))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_volume(n1.clone(), cx)))
                    .child(fixed(W_CHECK).flex().items_center().pl(px(15.)).child(
                        checkbox(("vsel", ix), sel, false).on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if !this.volumes_ui.selected.remove(&n2) {
                                this.volumes_ui.selected.insert(n2.clone());
                            }
                            cx.notify();
                        })),
                    ))
                    .child(fixed(W_DOT).flex().items_center().child(if in_use {
                        status_dot(Dot::Running)
                    } else {
                        div().size(px(10.))
                    }))
                    .child(grow(div(), 3.0).pr(px(10.)).flex().child(link(("vname", ix), name.clone())))
                    .child(grow(div(), 1.2).pr(px(10.)).child(div().truncate().child(format::ago(created))))
                    .child(grow(div(), 1.0).pr(px(10.)).child(div().truncate().child(
                        size.map(format::size).unwrap_or_else(|| "-".into()),
                    )))
                    .child(
                        fixed(W_ACTIONS)
                            .h_full()
                            .flex()
                            .items_center()
                            .pl(px(10.))
                            .border_l_1()
                            .border_color(rgb(TABLE_HEAD_LINE()))
                            .child(icon_button(("vmore", ix), Icon::More, 17., BLUE()).on_click(cx.listener(
                                move |this, e: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.menu = Some(MenuState { kind: MenuKind::Volume(n3.clone()), pos: e.position() });
                                    cx.notify();
                                },
                            )))
                            .child(div().ml(px(10.)).mr(px(9.)).w(px(1.)).h(px(20.)).bg(rgb(TABLE_LINE())))
                            .child(icon_button(("vdel", ix), Icon::Trash, 18., RED()).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.confirm(DeleteAction::Volumes(vec![n4.clone()]), cx)
                                },
                            ))),
                    ),
            );
        }

        let total = self.df.as_ref().map(|d| d.volumes_size()).unwrap_or(0);
        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(24.))
            .child(
                page_header("Volumes")
                    .child(
                        give_feedback("v-feedback")
                            .on_click(cx.listener(|_, _, _, cx| cx.open_url("https://github.com/docker/desktop-feedback"))),
                    )
                    .child(div().flex_1())
                    .child(primary_button("vol-create", "Create").on_click(cx.listener(|this, _, window, cx| {
                        this.open_create_volume(window, cx)
                    }))),
            )
            .child(
                div()
                    .mt(px(18.))
                    .flex()
                    .items_baseline()
                    .gap(px(16.))
                    .text_size(px(14.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_color(rgb(GREEN())).child(format::size(total)))
                    .child(div().text_color(rgb(TEXT_MUTED())).child(format!("used by {} volumes", self.volumes.len()))),
            )
            .child(
                div()
                    .mt(px(16.))
                    .mb(px(12.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(14.))
                    .child(search_field(&self.volumes_ui.search, focused, 242.))
                    .child(div().flex_1())
                    .when(some_selected, |d| {
                        d.child(div().text_size(px(13.5)).text_color(rgb(TEXT_MUTED())).child(format!("{} selected", selected.len())))
                            .child(danger_button("vol-bulk-delete", "Delete").on_click(cx.listener(move |this, _, _, cx| {
                                this.confirm(DeleteAction::Volumes(selected.clone()), cx)
                            })))
                    })
                    .child(secondary_button("vol-prune", "Clean up").on_click(cx.listener(|this, _, _, cx| {
                        this.confirm(DeleteAction::Prune("volumes"), cx)
                    }))),
            )
            .child(header)
            .child(body)
            .child(
                div()
                    .h(px(46.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(format!("Showing {count} item{}", if count == 1 { "" } else { "s" })),
            )
            .into_any_element()
    }

    pub fn render_volume_detail(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(name) = self.volume_detail.clone() else {
            return div().into_any_element();
        };
        let Some(v) = self.volumes.iter().find(|v| v.name == name).cloned() else {
            return div().into_any_element();
        };
        let users = self.volume_users(&name);
        let size = self.df.as_ref().and_then(|d| d.volume_size(&name));
        let labels = v
            .labels
            .as_ref()
            .map(|l| {
                let mut items: Vec<String> = l.iter().map(|(k, v)| format!("{k}={v}")).collect();
                items.sort();
                items.join("\n")
            })
            .unwrap_or_default();
        let (n_copy, n_del) = (name.clone(), name.clone());
        div()
            .id("volume-detail")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(20.))
            .pb(px(20.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(icon_button("vol-back", Icon::ArrowLeft, 20., TEXT()).on_click(cx.listener(|this, _, _, cx| {
                        this.volume_detail = None;
                        cx.notify();
                    })))
                    .child(div().text_size(px(19.)).font_weight(FontWeight::SEMIBOLD).truncate().child(name.clone()))
                    .when(!users.is_empty(), |d| {
                        d.child(
                            div()
                                .px(px(7.))
                                .py(px(1.))
                                .rounded(px(10.))
                                .bg(rgb(GREEN_BG()))
                                .text_color(rgb(GREEN()))
                                .text_size(px(11.5))
                                .child("In use"),
                        )
                    })
                    .child(div().flex_1())
                    .child(secondary_button("vol-copy", "Copy name").on_click(cx.listener(move |this, _, _, cx| {
                        this.copy_to_clipboard(n_copy.clone(), "Volume name", cx)
                    })))
                    .child(danger_button("vol-del", "Delete").on_click(cx.listener(move |this, _, _, cx| {
                        this.confirm(DeleteAction::Volumes(vec![n_del.clone()]), cx)
                    }))),
            )
            .child(
                div()
                    .mt(px(20.))
                    .flex()
                    .flex_col()
                    .child(kv_row("Driver", v.driver.clone()))
                    .child(kv_row("Scope", v.scope.clone()))
                    .child(kv_row("Mountpoint", v.mountpoint.clone()))
                    .child(kv_row(
                        "Created",
                        v.created_at.as_deref().map(format::ago_rfc3339).unwrap_or_else(|| "-".into()),
                    ))
                    .child(kv_row("Size", size.map(format::size).unwrap_or_else(|| "-".into())))
                    .when(!labels.is_empty(), |d| d.child(kv_row("Labels", labels.clone()))),
            )
            .child(
                div()
                    .mt(px(26.))
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Containers using this volume"),
            )
            .child(if users.is_empty() {
                div()
                    .mt(px(8.))
                    .text_size(px(13.5))
                    .text_color(rgb(TEXT_MUTED()))
                    .child("No containers are using this volume.")
            } else {
                div().mt(px(8.)).flex().flex_col().children(users.into_iter().enumerate().map(|(ix, (id, cname))| {
                    div()
                        .h(px(34.))
                        .flex()
                        .items_center()
                        .border_b_1()
                        .border_color(rgb(TABLE_LINE()))
                        .child(link(("vol-user", ix), cname).on_click(cx.listener(move |this, _, window, cx| {
                            this.open_container(id.clone(), window, cx)
                        })))
                }))
            })
            .into_any_element()
    }
}
