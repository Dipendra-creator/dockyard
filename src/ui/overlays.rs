//! Floating UI: context menus, modals, toasts, notifications and the global
//! search dropdown.

use super::components::*;
use crate::app::*;
use crate::assets::Icon;
use crate::docker::ContainerAction;
use crate::format;
use crate::theme::*;
use gpui::{
    anchored, deferred, div, point, prelude::*, px, rgb, rgba, AnyElement, Context, Corner,
    FontWeight, Window,
};

impl AppView {
    pub fn render_overlays(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        if let Some(t) = self.render_toasts(cx) {
            out.push(t);
        }
        if let Some(m) = self.render_menu(cx) {
            out.push(m);
        }
        if let Some(m) = self.render_modal(window, cx) {
            out.push(m);
        }
        out
    }

    fn render_menu(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let pos = menu.pos;
        let kind = menu.kind.clone();
        let mut panel = menu_panel().occlude().on_mouse_down_out(cx.listener(|this, _, _, cx| {
            this.menu = None;
            cx.notify();
        }));
        let mut corner = Corner::TopRight;

        match kind {
            MenuKind::Container(id) => {
                let c = self.container(&id)?.clone();
                let running = c.is_running();
                let paused = c.is_paused();
                let ports = c.port_mappings();
                let (i1, i2, i3, i4, i5, i6, i7) =
                    (id.clone(), id.clone(), id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
                let name = c.name();
                panel = panel.child(menu_item("m-view", Some(Icon::Info), "View details", false).on_click(
                    cx.listener(move |this, _, window, cx| this.open_container(i1.clone(), window, cx)),
                ));
                if let Some(&(p, _)) = ports.first() {
                    panel = panel.child(menu_item("m-browser", Some(Icon::External), "Open with browser", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            cx.open_url(&format!("http://localhost:{p}"));
                        }),
                    ));
                }
                if running {
                    panel = panel.child(menu_item("m-term", Some(Icon::Terminal), "Open in terminal", false).on_click(
                        cx.listener(move |this, _, _, cx| this.open_in_terminal(&i2, cx)),
                    ));
                }
                panel = panel.child(menu_separator());
                if running || paused {
                    panel = panel.child(
                        menu_item("m-pause", Some(if paused { Icon::Play } else { Icon::Pause }), if paused { "Resume" } else { "Pause" }, false)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.menu = None;
                                let a = if paused { ContainerAction::Unpause } else { ContainerAction::Pause };
                                this.container_action(vec![i3.clone()], a, cx);
                            })),
                    );
                }
                panel = panel.child(menu_item("m-restart", Some(Icon::Restart), "Restart", false).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.menu = None;
                        this.container_action(vec![i4.clone()], ContainerAction::Restart, cx);
                    }),
                ));
                if running {
                    panel = panel.child(menu_item("m-kill", Some(Icon::Close), "Kill", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            this.container_action(vec![i5.clone()], ContainerAction::Kill, cx);
                        }),
                    ));
                }
                let i8 = id.clone();
                panel = panel
                    .child(menu_separator())
                    .child(menu_item("m-rename", Some(Icon::Edit), "Rename", false).on_click(
                        cx.listener(move |this, _, window, cx| this.open_rename(i8.clone(), window, cx)),
                    ))
                    .child(menu_item("m-copy", Some(Icon::Copy), "Copy container ID", false).on_click(
                        cx.listener(move |this, _, _, cx| this.copy_to_clipboard(i6.clone(), "Container ID", cx)),
                    ))
                    .child(menu_item("m-del", Some(Icon::Trash), "Delete", true).on_click(cx.listener(
                        move |this, _, _, cx| this.confirm(DeleteAction::Containers(vec![(i7.clone(), name.clone())]), cx),
                    )));
            }
            MenuKind::Group(project) => {
                let ids: Vec<String> = self
                    .containers
                    .iter()
                    .filter(|c| c.compose_project() == Some(project.as_str()))
                    .map(|c| c.id.clone())
                    .collect();
                let stopped: Vec<String> = ids
                    .iter()
                    .filter(|id| self.container(id).map(|c| !c.is_running()).unwrap_or(false))
                    .cloned()
                    .collect();
                let running: Vec<String> = ids
                    .iter()
                    .filter(|id| self.container(id).map(|c| c.is_running()).unwrap_or(false))
                    .cloned()
                    .collect();
                let expanded = self.containers_ui.expanded.contains(&project);
                let (p1, all_r, all_d) = (project.clone(), ids.clone(), ids.clone());
                if !stopped.is_empty() {
                    panel = panel.child(menu_item("g-start", Some(Icon::Play), "Start all", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            this.container_action(stopped.clone(), ContainerAction::Start, cx);
                        }),
                    ));
                }
                if !running.is_empty() {
                    panel = panel.child(menu_item("g-stop", Some(Icon::Stop), "Stop all", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            this.container_action(running.clone(), ContainerAction::Stop, cx);
                        }),
                    ));
                }
                panel = panel
                    .child(menu_item("g-restart", Some(Icon::Restart), "Restart all", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            this.container_action(all_r.clone(), ContainerAction::Restart, cx);
                        }),
                    ))
                    .child(menu_item("g-expand", Some(if expanded { Icon::ChevronRight } else { Icon::ChevronDown }), if expanded { "Collapse" } else { "Expand" }, false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            if !this.containers_ui.expanded.remove(&p1) {
                                this.containers_ui.expanded.insert(p1.clone());
                            }
                            cx.notify();
                        }),
                    ))
                    .child(menu_separator())
                    .child(menu_item("g-del", Some(Icon::Trash), "Delete all containers", true).on_click(
                        cx.listener(move |this, _, _, cx| {
                            let list = all_d.iter().map(|id| (id.clone(), this.container_name(id))).collect();
                            this.confirm(DeleteAction::Containers(list), cx);
                        }),
                    ));
            }
            MenuKind::Image(id, reference) => {
                let (r1, r2, r3, id1, id2) =
                    (reference.clone(), reference.clone(), reference.clone(), id.clone(), id.clone());
                let (name, tag) = crate::docker::split_image_ref(&reference);
                panel = panel
                    .child(menu_item("im-run", Some(Icon::Play), "Run", false).on_click(cx.listener(
                        move |this, _, window, cx| this.open_run_modal(r1.clone(), window, cx),
                    )))
                    .child(menu_item("im-view", Some(Icon::Info), "View details", false).on_click(cx.listener(
                        move |this, _, _, cx| this.open_image(id1.clone(), name.clone(), tag.clone(), cx),
                    )))
                    .child(menu_item("im-pull", Some(Icon::Download), "Pull", false).on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.open_pull_modal(Some(r2.clone()), window, cx);
                            this.submit_pull(cx);
                        },
                    )))
                    .child(menu_item("im-copy", Some(Icon::Copy), "Copy image ID", false).on_click(cx.listener(
                        move |this, _, _, cx| this.copy_to_clipboard(id2.clone(), "Image ID", cx),
                    )))
                    .child(menu_separator())
                    .child(menu_item("im-del", Some(Icon::Trash), "Delete", true).on_click(cx.listener(
                        move |this, _, _, cx| this.confirm(DeleteAction::Images(vec![(id.clone(), r3.clone())]), cx),
                    )));
            }
            MenuKind::Volume(name) => {
                let (n1, n2, n3) = (name.clone(), name.clone(), name.clone());
                panel = panel
                    .child(menu_item("v-view", Some(Icon::Info), "View details", false).on_click(cx.listener(
                        move |this, _, _, cx| this.open_volume(n1.clone(), cx),
                    )))
                    .child(menu_item("v-copy", Some(Icon::Copy), "Copy name", false).on_click(cx.listener(
                        move |this, _, _, cx| this.copy_to_clipboard(n2.clone(), "Volume name", cx),
                    )))
                    .child(menu_separator())
                    .child(menu_item("v-del", Some(Icon::Trash), "Delete", true).on_click(cx.listener(
                        move |this, _, _, cx| this.confirm(DeleteAction::Volumes(vec![n3.clone()]), cx),
                    )));
            }
            MenuKind::Network(id) => {
                let n = self.networks.iter().find(|n| n.id == id)?.clone();
                let (i1, i2, i3, name) = (id.clone(), id.clone(), id.clone(), n.name.clone());
                panel = panel
                    .child(menu_item("n-view", Some(Icon::Info), "View details", false).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.menu = None;
                            this.networks_ui.detail = Some(i1.clone());
                            cx.notify();
                        },
                    )))
                    .child(menu_item("n-copy", Some(Icon::Copy), "Copy network ID", false).on_click(cx.listener(
                        move |this, _, _, cx| this.copy_to_clipboard(i2.clone(), "Network ID", cx),
                    )));
                if !n.is_builtin() {
                    panel = panel.child(menu_separator()).child(
                        menu_item("n-del", Some(Icon::Trash), "Delete", true).on_click(cx.listener(move |this, _, _, cx| {
                            this.confirm(DeleteAction::Networks(vec![(i3.clone(), name.clone())]), cx)
                        })),
                    );
                }
            }
            MenuKind::Columns => {
                corner = Corner::TopLeft;
                panel = panel.child(
                    div()
                        .px(px(14.))
                        .py(px(6.))
                        .text_size(px(12.))
                        .text_color(rgb(TEXT_MUTED()))
                        .child("Columns"),
                );
                for (ix, col) in Col::ALL.iter().enumerate() {
                    let col = *col;
                    let on = self.containers_ui.visible.contains(&col);
                    panel = panel.child(
                        div()
                            .id(("col", ix))
                            .h(px(32.))
                            .px(px(14.))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(MENU_HOVER())))
                            .child(checkbox(("colc", ix), on, false))
                            .child(col.label())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.containers_ui.visible.remove(&col) {
                                    this.containers_ui.visible.insert(col);
                                }
                                cx.notify();
                            })),
                    );
                }
            }
            MenuKind::Engine => {
                corner = Corner::BottomLeft;
                panel = panel
                    .child(menu_item("e-refresh", Some(Icon::Refresh), "Refresh all data", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.menu = None;
                            this.refresh_all(cx);
                        }),
                    ))
                    .child(menu_item("e-switch", Some(Icon::Engine), "Switch engine…", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.navigate(Page::Settings, cx);
                            this.settings_tab = SettingsTab::General;
                        }),
                    ))
                    .child(menu_item("e-settings", Some(Icon::Settings), "Settings", false).on_click(
                        cx.listener(|this, _, _, cx| this.navigate(Page::Settings, cx)),
                    ))
                    .child(menu_item("e-terminal", Some(Icon::Terminal), "Open terminal", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.menu = None;
                            this.open_host_terminal(cx);
                        }),
                    ))
                    .child(menu_separator())
                    .child(menu_item("e-quit", Some(Icon::Close), "Quit Dockyard", false).on_click(
                        cx.listener(|_, _, _, cx| cx.quit()),
                    ));
            }
            MenuKind::Apps => {
                let links = [
                    ("a-hub", "Docker Hub", "https://hub.docker.com/"),
                    ("a-docs", "Docker Docs", "https://docs.docker.com/"),
                    ("a-scout", "Docker Scout", "https://scout.docker.com/"),
                    ("a-build", "Docker Build Cloud", "https://app.docker.com/build"),
                ];
                for (id, label, url) in links {
                    panel = panel.child(menu_item(id, Some(Icon::External), label, false).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.menu = None;
                            cx.open_url(url);
                            cx.notify();
                        },
                    )));
                }
            }
        }

        let offset = match corner {
            Corner::TopLeft => point(px(-6.), px(14.)),
            Corner::BottomLeft => point(px(-6.), px(-10.)),
            _ => point(px(10.), px(14.)),
        };
        Some(
            deferred(
                anchored()
                    .position(pos)
                    .anchor(corner)
                    .offset(offset)
                    .snap_to_window_with_margin(px(8.))
                    .child(panel),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }

    fn render_toasts(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.toasts.is_empty() {
            return None;
        }
        let mut col = div()
            .absolute()
            .bottom(px(FOOTER_H + 16.))
            .left(px(SIDEBAR_W + 24.))
            .flex()
            .flex_col()
            .gap(px(8.));
        for id in self.toasts.clone() {
            let Some(n) = self.notifications.iter().find(|n| n.id == id) else { continue };
            let (i, color) = match n.kind {
                NotifyKind::Success => (Icon::Check, GREEN()),
                NotifyKind::Error => (Icon::Alert, RED()),
                NotifyKind::Info => (Icon::Info, BLUE()),
            };
            col = col.child(
                div()
                    .id(("toast", id as usize))
                    .occlude()
                    .w(px(380.))
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .px(px(14.))
                    .py(px(11.))
                    .rounded(px(6.))
                    .bg(rgb(TOAST_BG()))
                    .border_l_4()
                    .border_color(rgb(color))
                    .shadow_lg()
                    .text_size(px(13.5))
                    .child(icon(i, 16., color))
                    .child(div().flex_1().min_w_0().child(n.text.clone()))
                    .child(
                        div()
                            .id(("toast-x", id as usize))
                            .cursor_pointer()
                            .child(icon(Icon::Close, 14., ICON_MUTED()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toasts.retain(|t| *t != id);
                                cx.notify();
                            })),
                    ),
            );
        }
        Some(deferred(col).with_priority(1).into_any_element())
    }

    pub fn render_notif_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div()
            .id("notif-list")
            .max_h(px(420.))
            .overflow_y_scroll()
            .flex()
            .flex_col();
        if self.notifications.is_empty() {
            list = list.child(
                div()
                    .p(px(24.))
                    .text_center()
                    .text_size(px(13.5))
                    .text_color(rgb(TEXT_MUTED()))
                    .child("No notifications"),
            );
        }
        for n in self.notifications.iter().take(50) {
            let (i, color) = match n.kind {
                NotifyKind::Success => (Icon::Check, GREEN()),
                NotifyKind::Error => (Icon::Alert, RED()),
                NotifyKind::Info => (Icon::Info, BLUE()),
            };
            list = list.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .px(px(14.))
                    .py(px(10.))
                    .border_b_1()
                    .border_color(rgb(MENU_BORDER()))
                    .child(icon(i, 15., color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_size(px(13.)).child(n.text.clone()))
                            .child(div().text_size(px(11.5)).text_color(rgb(TEXT_MUTED())).child(format::ago(n.at))),
                    ),
            );
        }
        deferred(
            div()
                .absolute()
                .top(px(42.))
                .right(px(-150.))
                .w(px(360.))
                .occlude()
                .rounded(px(6.))
                .bg(rgb(MENU_BG()))
                .border_1()
                .border_color(rgb(MENU_BORDER()))
                .shadow_lg()
                .text_color(rgb(TEXT()))
                .flex()
                .flex_col()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.notif_panel = false;
                    cx.notify();
                }))
                .child(
                    div()
                        .h(px(42.))
                        .px(px(14.))
                        .flex()
                        .items_center()
                        .border_b_1()
                        .border_color(rgb(MENU_BORDER()))
                        .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child("Notifications"))
                        .child(div().flex_1())
                        .child(
                            div()
                                .id("notif-clear")
                                .text_size(px(12.5))
                                .text_color(rgb(BLUE()))
                                .cursor_pointer()
                                .child("Clear all")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.notifications.clear();
                                    this.toasts.clear();
                                    cx.notify();
                                })),
                        ),
                )
                .child(list),
        )
        .with_priority(2)
        .into_any_element()
    }

    fn render_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let modal = self.modal.as_ref()?;
        let dialog = div()
            .id("dialog")
            .occlude()
            .w(px(520.))
            .max_h(px(620.))
            .flex()
            .flex_col()
            .rounded(px(8.))
            .bg(rgb(DIALOG_BG()))
            .border_1()
            .border_color(rgb(MENU_BORDER()))
            .shadow_lg()
            .p(px(24.))
            .gap(px(16.))
            .text_color(rgb(TEXT()));
        let title = |t: String| {
            div()
                .flex()
                .items_center()
                .child(div().flex_1().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(t))
        };
        let cancel = |cx: &mut Context<Self>| {
            secondary_button("dlg-cancel", "Cancel").on_click(cx.listener(|this, _, _, cx| {
                this.modal = None;
                cx.notify();
            }))
        };
        let error_box = |e: &Option<String>| {
            e.clone().map(|e| {
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(4.))
                    .bg(rgba(0xd55c6726))
                    .text_size(px(13.))
                    .text_color(rgb(RED_FG()))
                    .child(e)
            })
        };

        if let Modal::Migrate = modal {
            let running = self.migration.as_ref().is_some_and(|m| m.phase == MigPhase::Running);
            let dialog = self.render_migration(cx);
            return Some(
                deferred(
                    div()
                        .id("modal-backdrop")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .bg(rgba(OVERLAY()))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !running {
                                this.modal = None;
                                this.migration = None;
                                cx.notify();
                            }
                        }))
                        .child(dialog.on_click(|_, _, cx| cx.stop_propagation())),
                )
                .with_priority(3)
                .into_any_element(),
            );
        }
        let content = match modal {
            Modal::Confirm { title: t, body, confirm, action } => {
                let action = action.clone();
                dialog
                    .child(title(t.clone()))
                    .child(div().text_size(px(14.)).text_color(rgb(TEXT_SECONDARY())).child(body.clone()))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.))
                            .child(cancel(cx))
                            .child(danger_button("dlg-confirm", confirm.clone()).on_click(cx.listener(
                                move |this, _, _, cx| this.execute_delete(action.clone(), cx),
                            ))),
                    )
            }
            Modal::Run { image, name, ports, env, volumes, busy, error } => {
                let busy = *busy;
                dialog
                    .child(title("Run a new container".into()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(13.5))
                            .child(icon(Icon::Images, 15., ICON_MUTED()))
                            .child(div().font_weight(FontWeight::MEDIUM).child(image.clone())),
                    )
                    .child(div().text_size(px(12.5)).text_color(rgb(TEXT_MUTED())).child("Optional settings"))
                    .child(form_field("Container name", name, name.read(cx).is_focused(window), None))
                    .child(form_field("Ports", ports, ports.read(cx).is_focused(window), Some("host:container, comma separated")))
                    .child(form_field("Volumes", volumes, volumes.read(cx).is_focused(window), Some("host path or volume name : container path")))
                    .child(form_field("Environment variables", env, env.read(cx).is_focused(window), Some("KEY=value, comma separated")))
                    .children(error_box(error))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.))
                            .child(cancel(cx))
                            .child(
                                primary_button("dlg-run", if busy { "Starting…" } else { "Run" })
                                    .when(busy, |d| d.opacity(0.6))
                                    .on_click(cx.listener(|this, _, _, cx| this.submit_run(cx))),
                            ),
                    )
            }
            Modal::Pull { input, lines, busy, error } => {
                let busy = *busy;
                let mut log = div()
                    .id("pull-log")
                    .h(px(200.))
                    .overflow_y_scroll()
                    .p(px(10.))
                    .rounded(px(4.))
                    .bg(rgb(CODE_BG()))
                    .font_family(MONO())
                    .text_size(px(11.5))
                    .text_color(rgb(CODE_TEXT()))
                    .flex()
                    .flex_col();
                for l in lines.iter().rev().take(60).collect::<Vec<_>>().into_iter().rev() {
                    log = log.child(div().whitespace_nowrap().child(l.clone()));
                }
                dialog
                    .child(title("Pull an image".into()))
                    .child(form_field("Image", input, input.read(cx).is_focused(window), Some("e.g. nginx, postgres:17, ghcr.io/org/app:tag")))
                    .when(busy || !lines.is_empty(), |d| d.child(log))
                    .children(error_box(error))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.))
                            .child(secondary_button("dlg-cancel", if busy { "Run in background" } else { "Cancel" }).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                }),
                            ))
                            .child(
                                primary_button("dlg-pull", if busy { "Pulling…" } else { "Pull" })
                                    .when(busy, |d| d.opacity(0.6))
                                    .on_click(cx.listener(|this, _, _, cx| this.submit_pull(cx))),
                            ),
                    )
            }
            Modal::Rename { input, busy, error, .. } => {
                let busy = *busy;
                dialog
                    .child(title("Rename container".into()))
                    .child(form_field("New name", input, input.read(cx).is_focused(window), Some("Letters, digits, '_', '.' and '-' only")))
                    .children(error_box(error))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.))
                            .child(cancel(cx))
                            .child(
                                primary_button("dlg-rename", if busy { "Renaming…" } else { "Rename" })
                                    .when(busy, |d| d.opacity(0.6))
                                    .on_click(cx.listener(|this, _, _, cx| this.submit_rename(cx))),
                            ),
                    )
            }
            Modal::CreateNetwork { input, busy, error } => {
                let busy = *busy;
                dialog
                    .child(title("New network".into()))
                    .child(form_field("Network name", input, input.read(cx).is_focused(window), Some("Creates a user-defined bridge network (containers can reach each other by name)")))
                    .children(error_box(error))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.))
                            .child(cancel(cx))
                            .child(
                                primary_button("dlg-create-net", if busy { "Creating…" } else { "Create" })
                                    .when(busy, |d| d.opacity(0.6))
                                    .on_click(cx.listener(|this, _, _, cx| this.submit_create_network(cx))),
                            ),
                    )
            }
            Modal::Migrate => unreachable!(),
            Modal::CreateVolume { input, busy, error } => {
                let busy = *busy;
                dialog
                    .child(title("New volume".into()))
                    .child(form_field("Volume name", input, input.read(cx).is_focused(window), None))
                    .children(error_box(error))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.))
                            .child(cancel(cx))
                            .child(
                                primary_button("dlg-create", if busy { "Creating…" } else { "Create" })
                                    .when(busy, |d| d.opacity(0.6))
                                    .on_click(cx.listener(|this, _, _, cx| this.submit_create_volume(cx))),
                            ),
                    )
            }
        };

        Some(
            deferred(
                div()
                    .id("modal-backdrop")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(rgba(OVERLAY()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !matches!(this.modal, Some(Modal::Pull { busy: true, .. }) | Some(Modal::Run { busy: true, .. })) {
                            this.modal = None;
                            cx.notify();
                        }
                    }))
                    .child(content.on_click(|_, _, cx| cx.stop_propagation())),
            )
            .with_priority(3)
            .into_any_element(),
        )
    }
}
