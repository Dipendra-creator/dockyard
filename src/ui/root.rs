//! Window chrome: header bar, sidebar, status footer and page routing.

use super::components::*;
use crate::app::*;
use crate::assets::Icon;
use crate::format;
use crate::theme::*;
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, rgb, rgba, AnyElement, ClickEvent,
    Context, Focusable, FontWeight, Render, Window,
};

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Honor `--container <name>` once the container list has loaded.
        if self.loaded.containers {
            if let Some(name) = self.startup.container.take() {
                if let Some(id) = self.containers.iter().find(|c| c.name() == name || c.id.starts_with(&name)).map(|c| c.id.clone()) {
                    let tab = self.startup.detail_tab;
                    cx.defer_in(window, move |this, window, cx| {
                        this.open_container(id, window, cx);
                        if let Some(t) = tab {
                            this.select_detail_tab(t, window, cx);
                        }
                    });
                }
            }
        }
        let content = self.render_content(window, cx);
        let overlays = self.render_overlays(window, cx);
        div()
            .id("root")
            .key_context("App")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                let h = this.header_search.read(cx).focus_handle(cx);
                window.focus(&h);
                this.header_dropdown = true;
                this.palette_index = 0;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &GoNetworks, _, cx| this.navigate(Page::Networks, cx)))
            .on_action(cx.listener(|this, _: &GoActivity, _, cx| this.navigate(Page::Activity, cx)))
            .on_action(cx.listener(|this, _: &GoDisk, _, cx| this.navigate(Page::Disk, cx)))
            .on_action(cx.listener(|this, _: &FocusPageSearch, window, cx| {
                let input = match this.page {
                    Page::Containers if this.detail.is_none() => Some(this.containers_ui.search.clone()),
                    Page::Containers => this.detail.as_ref().map(|d| d.logs_search.clone()),
                    Page::Images => Some(this.images_ui.search.clone()),
                    Page::Volumes => Some(this.volumes_ui.search.clone()),
                    Page::Hub => Some(this.hub_ui.search.clone()),
                    Page::Networks => Some(this.networks_ui.search.clone()),
                    Page::Activity => Some(this.activity_ui.search.clone()),
                    _ => None,
                };
                if let Some(i) = input {
                    let h = i.read(cx).focus_handle(cx);
                    window.focus(&h);
                }
            }))
            .on_action(cx.listener(|this, _: &Refresh, _, cx| this.refresh_all(cx)))
            .on_action(cx.listener(|this, _: &CloseOverlay, window, cx| {
                this.global_action_close(window, cx)
            }))
            .on_action(cx.listener(|this, _: &GoContainers, _, cx| this.navigate(Page::Containers, cx)))
            .on_action(cx.listener(|this, _: &GoImages, _, cx| this.navigate(Page::Images, cx)))
            .on_action(cx.listener(|this, _: &GoVolumes, _, cx| this.navigate(Page::Volumes, cx)))
            .on_action(cx.listener(|this, _: &GoBuilds, _, cx| this.navigate(Page::Builds, cx)))
            .on_action(cx.listener(|this, _: &GoHub, _, cx| this.navigate(Page::Hub, cx)))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| this.navigate(Page::Settings, cx)))
            .on_action(cx.listener(|this, _: &CloseWindow, window, _| {
                if this.prefs.keep_in_menu_bar && crate::tray::available() {
                    crate::tray::hide_to_menu_bar();
                } else {
                    window.remove_window();
                }
            }))
            .on_action(cx.listener(|this, _: &Quit, _, cx| this.quit_app(cx)))
            .on_action(|_: &Minimize, window, _| window.minimize_window())
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(CONTENT_BG()))
            .text_color(rgb(TEXT()))
            .text_size(px(14.))
            .font_family(ui_font())
            .child(self.render_header(window, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .bg(rgb(CONTENT_BG()))
                            .child(content),
                    ),
            )
            .child(self.render_footer(cx))
            .children(overlays)
    }
}

/// A header region that drags the window (double-click zooms), like a native
/// title bar.
fn drag_zone() -> gpui::Stateful<gpui::Div> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    div()
        .id(("drag-zone", N.fetch_add(1, Ordering::Relaxed) % 8))
        .window_control_area(gpui::WindowControlArea::Drag)
        .h_full()
        .on_mouse_down(gpui::MouseButton::Left, |e, window, _| {
            if e.click_count >= 2 {
                window.titlebar_double_click();
            } else {
                crate::platform::start_window_drag(window);
            }
        })
}

/// Minimize / maximize / close buttons for Windows, and for Linux when the
/// compositor asks the app to draw its own decorations. macOS uses the native
/// traffic lights instead.
fn caption_buttons(window: &Window) -> Option<gpui::Div> {
    if cfg!(target_os = "macos") {
        return None;
    }
    let client_side = cfg!(windows) || matches!(window.window_decorations(), gpui::Decorations::Client { .. });
    if !client_side {
        return None;
    }
    let btn = |id: &'static str, i: Icon, area: gpui::WindowControlArea, danger: bool| {
        div()
            .id(id)
            .w(px(46.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .window_control_area(area)
            .cursor_pointer()
            .hover(move |s| if danger { s.bg(rgb(0xc42b1c)) } else { s.bg(rgba(HOVER_OVERLAY())) })
            .child(icon(i, 14., HEADER_FG()))
    };
    Some(
        div()
            .flex()
            .h_full()
            .ml(px(10.))
            .mr(px(-8.))
            .child(btn("cap-min", Icon::Minus, gpui::WindowControlArea::Min, false).on_click(|_, w, _| w.minimize_window()))
            .child(btn("cap-max", Icon::Maximize, gpui::WindowControlArea::Max, false).on_click(|_, w, _| w.zoom_window()))
            .child(btn("cap-close", Icon::Close, gpui::WindowControlArea::Close, true).on_click(|_, w, _| w.remove_window())),
    )
}

impl AppView {
    fn render_content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let needs_engine = matches!(
            self.page,
            Page::Containers
                | Page::Images
                | Page::Volumes
                | Page::Builds
                | Page::Hub
                | Page::Networks
                | Page::Activity
                | Page::Disk
        );
        if needs_engine && self.engine != Engine::Running && !self.loaded.containers {
            return self.render_engine_state(cx).into_any_element();
        }
        match self.page {
            Page::Containers if self.detail.is_some() => self.render_container_detail(window, cx),
            Page::Containers => self.render_containers(window, cx),
            Page::Images if self.image_detail.is_some() => self.render_image_detail(window, cx),
            Page::Images => self.render_images(window, cx),
            Page::Volumes if self.volume_detail.is_some() => self.render_volume_detail(window, cx),
            Page::Volumes => self.render_volumes(window, cx),
            Page::Builds => self.render_builds(window, cx),
            Page::Hub => self.render_hub(window, cx),
            Page::Settings => self.render_settings(window, cx),
            Page::Networks => self.render_networks(window, cx),
            Page::Activity => self.render_activity(window, cx),
            Page::Disk => self.render_disk(window, cx),
            Page::Gordon => self.render_gordon(window, cx),
            other => self.render_placeholder(other, cx),
        }
    }

    fn render_engine_state(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let name = crate::engines::name_of(self.docker.endpoint());
        let task = self.engine_task.as_ref().map(|t| (t.running, t.lines.last().cloned().unwrap_or_default(), t.result.clone()));
        let starting = task.as_ref().is_some_and(|t| t.0) || self.engine_wait.is_some();
        let failed = task.as_ref().and_then(|t| t.2.clone()).and_then(|r| r.err());
        let can_start = matches!(self.engine, Engine::Stopped(_));
        let (title, body, color) = match &self.engine {
            Engine::Connecting => (
                "Connecting to Docker Engine…".to_string(),
                format!("Looking for the engine at {}", self.docker.socket_path()),
                ORANGE(),
            ),
            Engine::Stopped(_) if starting => (
                format!("Starting {name}…"),
                task.as_ref().map(|t| t.1.clone()).filter(|l| !l.starts_with('$')).unwrap_or_else(|| "This usually takes a few seconds. Dockyard connects as soon as it's ready.".into()),
                ORANGE(),
            ),
            Engine::Stopped(err) => (
                format!("{name} is not running"),
                failed.map(|e| format!("Couldn't start it: {e}")).unwrap_or_else(|| format!(
                    "Couldn't reach {} ({err}). Start it here — Dockyard reconnects automatically.",
                    self.docker.socket_path()
                )),
                RED(),
            ),
            Engine::Running => ("Loading…".to_string(), String::new(), GREEN()),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .child(icon(Icon::Engine, 56., color))
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .max_w(px(520.))
                    .text_center()
                    .text_size(px(13.5))
                    .text_color(rgb(TEXT_MUTED()))
                    .child(body),
            )
            .when(can_start && !starting, |d| {
                d.child(
                    div()
                        .mt(px(6.))
                        .flex()
                        .gap(px(10.))
                        .child(primary_button("engine-start", format!("Start {name}")).on_click(cx.listener(|this, _, _, cx| this.start_current_engine(cx))))
                        .child(secondary_button("engine-choose", "Choose another engine").on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(Page::Settings, cx);
                            this.settings_tab = SettingsTab::General;
                        }))),
                )
            })
    }

    fn render_header(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let search_focused = self.header_search.read(cx).is_focused(window);
        let unread = self.unread;
        let dropdown = if self.header_dropdown {
            Some(self.render_palette(cx))
        } else {
            None
        };
        let notif_panel = if self.notif_panel {
            Some(self.render_notif_panel(cx))
        } else {
            None
        };
        div()
            .id("header")
            .h(px(HEADER_H))
            .flex_none()
            .flex()
            .items_center()
            .pr(px(8.))
            .bg(linear_gradient(
                90.,
                linear_color_stop(rgb(HEADER_FROM()), 0.),
                linear_color_stop(rgb(HEADER_TO()), 1.),
            ))
            .when(header_is_plain(), |d| d.border_b_1().border_color(rgb(DIVIDER())))
            // Space behind the traffic lights acts as title bar.
            .child(drag_zone().w(px(TITLEBAR_INSET)).flex_none())
            // Brand
            .child(
                drag_zone()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(icon(Icon::Logo, 27., HEADER_FG()))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .text_size(px(20.5))
                            .text_color(rgb(HEADER_FG()))
                            .child(div().font_weight(FontWeight::BOLD).child("dock"))
                            .child(div().font_weight(FontWeight::LIGHT).child("yard")),
                    )
                    .child(
                        div()
                            .ml(px(8.))
                            .px(px(6.))
                            .h(px(15.))
                            .flex()
                            .items_center()
                            .rounded(px(3.))
                            .bg(rgb(BADGE_BG()))
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(HEADER_FG()))
                            .child("PERSONAL"),
                    ),
            )
            .child(drag_zone().flex_1())
            // Global search
            .child(
                div()
                    .id("header-search")
                    .relative()
                    .w(px(381.))
                    .h(px(36.5))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .rounded(px(4.))
                    .bg(rgb(HEADER_SEARCH()))
                    .border_1()
                    .border_color(if search_focused {
                        rgb(BLUE()).into()
                    } else {
                        gpui::Hsla::transparent_black()
                    })
                    .hover(|s| s.bg(rgb(HEADER_SEARCH_HOVER())))
                    .text_size(px(14.5))
                    .text_color(rgb(HEADER_FG()))
                    .child(icon(Icon::Search, 17., HEADER_FG()))
                    .child(self.header_search.clone())
                    .child(
                        div()
                            .flex_none()
                            .px(px(6.))
                            .h(px(20.))
                            .flex()
                            .items_center()
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rgba(0xffffffcc))
                            .bg(rgb(KBD_BG()))
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("⌘K"),
                    )
                    .children(dropdown),
            )
            .child(div().w(px(7.)))
            .child(
                icon_button("hdr-help", Icon::Help, 18., HEADER_FG())
                    .size(px(34.))
                    .on_click(cx.listener(|_, _, _, cx| cx.open_url("https://docs.docker.com/desktop/"))),
            )
            .child(div().w(px(6.)))
            .child(
                div()
                    .relative()
                    .child(
                        icon_button("hdr-bell", Icon::Bell, 18., HEADER_FG())
                            .size(px(34.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.notif_panel = !this.notif_panel;
                                this.unread = 0;
                                this.menu = None;
                                cx.notify();
                            })),
                    )
                    .children(notif_panel)
                    .when(unread > 0, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(1.))
                                .right(px(1.))
                                .min_w(px(15.))
                                .h(px(15.))
                                .px(px(3.))
                                .rounded_full()
                                .bg(rgb(BADGE_RED()))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(9.5))
                                .font_weight(FontWeight::BOLD)
                                .child(if unread > 9 { "9+".to_string() } else { unread.to_string() }),
                        )
                    }),
            )
            .child(div().w(px(6.)))
            .child(
                icon_button("hdr-learn", Icon::Learn, 18., HEADER_FG())
                    .size(px(34.))
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.open_url("https://docs.docker.com/get-started/")
                    })),
            )
            .child(div().w(px(6.)))
            .child(
                icon_button("hdr-settings", Icon::Settings, 18., HEADER_FG())
                    .size(px(34.))
                    .on_click(cx.listener(|this, _, _, cx| this.navigate(Page::Settings, cx))),
            )
            .child(div().w(px(6.)))
            .child(
                icon_button("hdr-apps", Icon::Apps, 16., HEADER_FG())
                    .size(px(34.))
                    .on_click(cx.listener(|this, e: &ClickEvent, _, cx| {
                        this.menu = Some(MenuState {
                            kind: MenuKind::Apps,
                            pos: e.position(),
                        });
                        cx.notify();
                    })),
            )
            .child(div().w(px(4.)))
            .children(caption_buttons(window))
    }

    fn nav_item(
        &self,
        page: Page,
        i: Icon,
        label: &'static str,
        beta: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.page == page;
        div()
            .id(label)
            .mx(px(13.5))
            .h(px(29.))
            .flex()
            .items_center()
            .gap(px(16.))
            .pl(px(14.))
            .rounded(px(4.))
            .cursor_pointer()
            .when(active, |d| d.bg(rgb(SIDEBAR_SEL())))
            .when(!active, |d| d.hover(|s| s.bg(rgb(SIDEBAR_HOVER()))))
            .child(icon(i, 17., ICON_MUTED()))
            .child(div().text_size(px(14.5)).text_color(rgb(TEXT())).child(label))
            .when(beta, |d| d.child(beta_badge()))
            .on_click(cx.listener(move |this, _, _, cx| this.navigate(page, cx)))
    }

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let divider = || div().mx(px(13.5)).my(px(7.)).h(px(1.)).bg(rgb(DIVIDER()));
        div()
            .w(px(SIDEBAR_W))
            .flex_none()
            .h_full()
            .bg(rgb(SIDEBAR_BG()))
            .flex()
            .flex_col()
            .pt(px(11.))
            .child(self.nav_item(Page::Gordon, Icon::Sparkles, "Ask Gordon", true, cx))
            .child(self.nav_item(Page::Containers, Icon::Containers, "Containers", false, cx))
            .child(self.nav_item(Page::Images, Icon::Images, "Images", false, cx))
            .child(self.nav_item(Page::Volumes, Icon::Volumes, "Volumes", false, cx))
            .child(self.nav_item(Page::Networks, Icon::Network, "Networks", false, cx))
            .child(self.nav_item(Page::Kubernetes, Icon::Kubernetes, "Kubernetes", false, cx))
            .child(self.nav_item(Page::Builds, Icon::Builds, "Builds", false, cx))
            .child(divider())
            .child(self.nav_item(Page::Activity, Icon::Activity, "Activity", false, cx))
            .child(self.nav_item(Page::Disk, Icon::Pie, "Disk usage", false, cx))
            .child(divider())
            .child(self.nav_item(Page::Models, Icon::Models, "Models", false, cx))
            .child(self.nav_item(Page::Toolkit, Icon::Toolkit, "MCP Toolkit", true, cx))
            .child(divider())
            .child(self.nav_item(Page::Hub, Icon::Hub, "Docker Hub", false, cx))
            .child(self.nav_item(Page::Scout, Icon::Scout, "Docker Scout", false, cx))
            .child(divider())
            .child(self.nav_item(Page::Extensions, Icon::Extensions, "Extensions", false, cx))
    }

    fn render_footer(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (label, color) = match &self.engine {
            Engine::Running => ("Engine running", GREEN()),
            Engine::Connecting => ("Engine starting", ORANGE()),
            Engine::Stopped(_) => ("Engine stopped", RED()),
        };
        let (cpu, mem) = self.totals();
        let ncpu = self.info.as_ref().map(|i| i.ncpu).unwrap_or(0);
        let cpu_norm = if ncpu > 0 { cpu / ncpu as f64 } else { cpu };
        let disk = self
            .df
            .as_ref()
            .map(|d| format!("Disk: {} used", format::size(d.total())))
            .unwrap_or_else(|| "Disk: —".into());
        let version = self
            .version
            .as_ref()
            .map(|v| format!("Engine v{}", v.version))
            .unwrap_or_default();
        div()
            .h(px(FOOTER_H))
            .flex_none()
            .flex()
            .items_center()
            .bg(rgb(SIDEBAR_BG()))
            .border_t_1()
            .border_color(rgb(DIVIDER()))
            .text_size(px(12.5))
            .child(
                div()
                    .id("engine-status")
                    .w(px(SIDEBAR_W))
                    .flex_none()
                    .flex()
                    .items_center()
                    .pl(px(12.))
                    .pr(px(8.))
                    .gap(px(8.))
                    .child(icon(Icon::Engine, 17., color))
                    .child(div().text_color(rgb(color)).child(label))
                    .when(crate::engines::kind_of(self.docker.endpoint()) != crate::engines::Kind::DockerDesktop, |d| {
                        d.child(
                            div()
                                .text_color(rgb(STATUS_TEXT()))
                                .truncate()
                                .child(format!("· {}", crate::engines::name_of(self.docker.endpoint()))),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("engine-pause")
                            .px(px(4.))
                            .text_color(rgb(STATUS_TEXT()))
                            .cursor_pointer()
                            .child(icon(Icon::Refresh, 12., STATUS_TEXT()))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_all(cx);
                                this.push_notification(NotifyKind::Info, "Refreshing…".into(), cx);
                            })),
                    )
                    .child(
                        div()
                            .id("engine-more")
                            .px(px(4.))
                            .cursor_pointer()
                            .child(icon(Icon::More, 14., STATUS_TEXT()))
                            .on_click(cx.listener(|this, e: &ClickEvent, _, cx| {
                                this.menu = Some(MenuState {
                                    kind: MenuKind::Engine,
                                    pos: e.position(),
                                });
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .pl(px(15.))
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .text_color(rgb(STATUS_TEXT()))
                    .child(format!("RAM {}", format::size(mem as i64)))
                    .child(format!("CPU {:.2}%", cpu_norm))
                    .child(
                        div()
                            .id("footer-disk")
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgb(BLUE_HOVER())).underline())
                            .child(disk)
                            .on_click(cx.listener(|this, _, _, cx| this.navigate(Page::Disk, cx))),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("footer-terminal")
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .px(px(10.))
                    .cursor_pointer()
                    .text_color(rgb(TEXT()))
                    .hover(|s| s.text_color(rgb(BLUE_HOVER())))
                    .child(icon(Icon::Terminal, 13., TEXT()))
                    .child("Terminal")
                    .on_click(cx.listener(|this, _, _, cx| this.open_host_terminal(cx))),
            )
            .when(self.updater.update_available(), |d| {
                d.child(
                    div()
                        .id("footer-update")
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .px(px(10.))
                        .cursor_pointer()
                        .text_color(rgb(ORANGE()))
                        .hover(|s| s.underline())
                        .child(icon(Icon::Alert, 13., ORANGE()))
                        .child("Update available")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(Page::Settings, cx);
                            this.settings_tab = SettingsTab::Updates;
                        })),
                )
            })
            .child(
                div()
                    .px(px(12.))
                    .text_color(rgb(TEXT_MUTED()))
                    .child(version),
            )
    }

    pub fn render_placeholder(&mut self, page: Page, cx: &mut Context<Self>) -> AnyElement {
        let (title, i, body, url) = match page {
            Page::Gordon => (
                "Ask Gordon",
                Icon::Sparkles,
                "Gordon is Docker's AI assistant and runs as a Docker Desktop cloud service, so it isn't available in this lightweight client.",
                "https://docs.docker.com/ai/gordon/",
            ),
            Page::Kubernetes => (
                "Kubernetes",
                Icon::Kubernetes,
                "The single-node Kubernetes cluster is managed by Docker Desktop itself. Use kubectl against your current context to manage it.",
                "https://docs.docker.com/desktop/features/kubernetes/",
            ),
            Page::Models => (
                "Models",
                Icon::Models,
                "Docker Model Runner is part of Docker Desktop. Use `docker model` in a terminal to pull and run models.",
                "https://docs.docker.com/ai/model-runner/",
            ),
            Page::Toolkit => (
                "MCP Toolkit",
                Icon::Toolkit,
                "The MCP Toolkit is a Docker Desktop extension. Use `docker mcp` in a terminal to manage MCP servers.",
                "https://docs.docker.com/ai/mcp-catalog-and-toolkit/",
            ),
            Page::Scout => (
                "Docker Scout",
                Icon::Scout,
                "Image analysis runs on Docker's servers. Use `docker scout quickview <image>` in a terminal.",
                "https://docs.docker.com/scout/",
            ),
            _ => (
                "Extensions",
                Icon::Extensions,
                "Docker Desktop extensions run inside the Electron dashboard and aren't supported by this native client.",
                "https://docs.docker.com/extensions/",
            ),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(24.))
            .child(page_header(title))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(empty_state(i, &format!("{title} isn't available in Dockyard"), body))
                    .child(
                        secondary_button("ph-docs", "Learn more")
                            .on_click(cx.listener(move |_, _, _, cx| cx.open_url(url))),
                    ),
            )
            .into_any_element()
    }
}
