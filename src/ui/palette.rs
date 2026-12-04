//! ⌘K command palette: search everything and run actions by typing
//! ("restart redis", "logs mongo", "stop all", "prune images", …).

use super::components::*;
use crate::app::*;
use crate::assets::Icon;
use crate::docker::ContainerAction;
use crate::theme::*;
use gpui::{deferred, div, prelude::*, px, rgb, AnyElement, Context, FontWeight, Window};

#[derive(Clone, Debug)]
pub enum PaletteAction {
    OpenContainer(String),
    Container(String, ContainerAction),
    Logs(String),
    Exec(String),
    Delete(String, String),
    OpenImage(String, String, String),
    RunImage(String),
    OpenVolume(String),
    OpenNetwork(String),
    Navigate(Page),
    StopAll,
    Prune(&'static str),
    Pull(Option<String>),
    CreateVolume,
    CreateNetwork,
    CheckUpdates,
    Refresh,
    SearchHub(String),
    Engines,
}

#[derive(Clone)]
pub struct PaletteItem {
    pub icon: Icon,
    pub color: u32,
    pub label: String,
    pub detail: String,
    pub action: PaletteAction,
}

fn item(icon: Icon, color: u32, label: impl Into<String>, detail: impl Into<String>, action: PaletteAction) -> PaletteItem {
    PaletteItem {
        icon,
        color,
        label: label.into(),
        detail: detail.into(),
        action,
    }
}

fn commands() -> Vec<PaletteItem> {
    vec![
        item(Icon::Containers, ICON_MUTED(), "Go to Containers", "⌘1", PaletteAction::Navigate(Page::Containers)),
        item(Icon::Images, ICON_MUTED(), "Go to Images", "⌘2", PaletteAction::Navigate(Page::Images)),
        item(Icon::Volumes, ICON_MUTED(), "Go to Volumes", "⌘3", PaletteAction::Navigate(Page::Volumes)),
        item(Icon::Builds, ICON_MUTED(), "Go to Builds", "⌘4", PaletteAction::Navigate(Page::Builds)),
        item(Icon::Hub, ICON_MUTED(), "Go to Docker Hub", "⌘5", PaletteAction::Navigate(Page::Hub)),
        item(Icon::Network, ICON_MUTED(), "Go to Networks", "⌘6", PaletteAction::Navigate(Page::Networks)),
        item(Icon::Activity, ICON_MUTED(), "Go to Activity", "⌘7", PaletteAction::Navigate(Page::Activity)),
        item(Icon::Pie, ICON_MUTED(), "Go to Disk usage", "⌘8", PaletteAction::Navigate(Page::Disk)),
        item(Icon::Settings, ICON_MUTED(), "Open Settings", "⌘,", PaletteAction::Navigate(Page::Settings)),
        item(Icon::Engine, BLUE(), "Switch Docker engine…", "Colima, OrbStack…", PaletteAction::Engines),
        item(Icon::Stop, BLUE(), "Stop all running containers", "", PaletteAction::StopAll),
        item(Icon::Download, BLUE(), "Pull an image…", "", PaletteAction::Pull(None)),
        item(Icon::Refresh, BLUE(), "Check for image updates", "", PaletteAction::CheckUpdates),
        item(Icon::Volumes, BLUE(), "Create a volume…", "", PaletteAction::CreateVolume),
        item(Icon::Network, BLUE(), "Create a network…", "", PaletteAction::CreateNetwork),
        item(Icon::Trash, RED(), "Clean up stopped containers", "prune", PaletteAction::Prune("containers")),
        item(Icon::Trash, RED(), "Clean up dangling images", "prune", PaletteAction::Prune("images")),
        item(Icon::Trash, RED(), "Clean up unused images", "prune", PaletteAction::Prune("images-unused")),
        item(Icon::Trash, RED(), "Clean up unused volumes", "prune", PaletteAction::Prune("volumes")),
        item(Icon::Trash, RED(), "Clear build cache", "prune", PaletteAction::Prune("build")),
        item(Icon::Trash, RED(), "Clean up unused networks", "prune", PaletteAction::Prune("networks")),
        item(Icon::Refresh, ICON_MUTED(), "Refresh everything", "⌘R", PaletteAction::Refresh),
    ]
}

impl AppView {
    pub fn palette_items(&self, cx: &Context<Self>) -> Vec<PaletteItem> {
        let raw = self.header_search.read(cx).text().to_string();
        let q = raw.trim().to_lowercase();
        let mut out = Vec::new();
        if q.is_empty() {
            return commands();
        }
        let (verb, rest) = match q.split_once(' ') {
            Some((v, r)) => (v.to_string(), r.trim().to_string()),
            None => (q.clone(), String::new()),
        };
        let matches_name = |name: &str| rest.is_empty() || name.to_lowercase().contains(&rest);

        // Verb commands: "restart redis", "logs api", "exec web", "rm old".
        let verb_kind = match verb.as_str() {
            "start" | "run" => Some("start"),
            "stop" => Some("stop"),
            "restart" | "reboot" => Some("restart"),
            "pause" => Some("pause"),
            "resume" | "unpause" => Some("resume"),
            "kill" => Some("kill"),
            "logs" | "log" | "tail" => Some("logs"),
            "exec" | "shell" | "sh" | "bash" | "terminal" | "ssh" => Some("exec"),
            "rm" | "delete" | "remove" => Some("delete"),
            "open" | "inspect" | "show" => Some("open"),
            _ => None,
        };
        if verb == "stop" && rest == "all" {
            out.push(item(Icon::Stop, BLUE(), "Stop all running containers", "", PaletteAction::StopAll));
        }
        if let Some(kind) = verb_kind {
            let mut list: Vec<_> = self.containers.iter().filter(|c| matches_name(&c.name())).collect();
            list.sort_by_key(|c| (!c.is_running(), c.name()));
            for c in list {
                let name = c.name();
                let id = c.id.clone();
                let running = c.is_running();
                let entry = match kind {
                    "start" if !running && !c.is_paused() => Some(item(Icon::Play, BLUE(), format!("Start {name}"), &c.image, PaletteAction::Container(id, ContainerAction::Start))),
                    "stop" if running || c.is_paused() => Some(item(Icon::Stop, BLUE(), format!("Stop {name}"), &c.image, PaletteAction::Container(id, ContainerAction::Stop))),
                    "restart" => Some(item(Icon::Restart, BLUE(), format!("Restart {name}"), &c.image, PaletteAction::Container(id, ContainerAction::Restart))),
                    "pause" if running => Some(item(Icon::Pause, BLUE(), format!("Pause {name}"), &c.image, PaletteAction::Container(id, ContainerAction::Pause))),
                    "resume" if c.is_paused() => Some(item(Icon::Play, BLUE(), format!("Resume {name}"), &c.image, PaletteAction::Container(id, ContainerAction::Unpause))),
                    "kill" if running => Some(item(Icon::Close, RED(), format!("Kill {name}"), &c.image, PaletteAction::Container(id, ContainerAction::Kill))),
                    "logs" => Some(item(Icon::File, ICON_MUTED(), format!("View logs of {name}"), &c.image, PaletteAction::Logs(id))),
                    "exec" if running => Some(item(Icon::Terminal, GREEN(), format!("Open shell in {name}"), &c.image, PaletteAction::Exec(id))),
                    "delete" => Some(item(Icon::Trash, RED(), format!("Delete {name}"), &c.image, PaletteAction::Delete(id, name.clone()))),
                    "open" => Some(item(Icon::Containers, ICON_MUTED(), format!("Open {name}"), &c.image, PaletteAction::OpenContainer(id))),
                    _ => None,
                };
                if let Some(e) = entry {
                    out.push(e);
                }
                if out.len() >= 10 {
                    break;
                }
            }
            if verb == "prune" || verb == "clean" {
                // handled below via commands
            } else if !out.is_empty() {
                return out;
            }
        }

        // Plain search: containers, images, volumes, networks and commands.
        for c in self.containers.iter().filter(|c| c.name().to_lowercase().contains(&q) || c.image.to_lowercase().contains(&q)).take(6) {
            let state = if c.is_running() { "running" } else { c.state.as_str() };
            out.push(item(
                Icon::Containers,
                if c.is_running() { GREEN() } else { ICON_MUTED() },
                c.name(),
                format!("container · {state}"),
                PaletteAction::OpenContainer(c.id.clone()),
            ));
        }
        let mut images = 0;
        for img in &self.images {
            for (repo, tag) in img.repo_tag_pairs() {
                if images < 4 && format!("{repo}:{tag}").to_lowercase().contains(&q) {
                    images += 1;
                    out.push(item(Icon::Images, ICON_MUTED(), format!("{repo}:{tag}"), "image", PaletteAction::OpenImage(img.id.clone(), repo, tag)));
                }
            }
        }
        for v in self.volumes.iter().filter(|v| v.name.to_lowercase().contains(&q)).take(3) {
            out.push(item(Icon::Volumes, ICON_MUTED(), v.name.clone(), "volume", PaletteAction::OpenVolume(v.name.clone())));
        }
        for n in self.networks.iter().filter(|n| n.name.to_lowercase().contains(&q)).take(3) {
            out.push(item(Icon::Network, ICON_MUTED(), n.name.clone(), format!("network · {}", n.driver), PaletteAction::OpenNetwork(n.id.clone())));
        }
        for c in commands() {
            let label = c.label.to_lowercase();
            if q.split_whitespace().all(|w| label.contains(w)) || c.detail.to_lowercase() == q {
                out.push(c);
            }
        }
        let looks_like_image = !q.contains(' ') && q.len() > 1;
        if looks_like_image {
            out.push(item(Icon::Download, BLUE(), format!("Pull {}", raw.trim()), "from registry", PaletteAction::Pull(Some(raw.trim().to_string()))));
            out.push(item(Icon::Play, BLUE(), format!("Run {}", raw.trim()), "new container", PaletteAction::RunImage(raw.trim().to_string())));
        }
        out.push(item(Icon::Hub, BLUE(), format!("Search Docker Hub for \"{}\"", raw.trim()), "", PaletteAction::SearchHub(raw.trim().to_string())));
        out
    }

    pub fn palette_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.palette_items(cx);
        if items.is_empty() {
            return;
        }
        let ix = self.palette_index.min(items.len() - 1);
        let action = items[ix].action.clone();
        self.run_palette_action(action, window, cx);
    }

    pub fn run_palette_action(&mut self, action: PaletteAction, window: &mut Window, cx: &mut Context<Self>) {
        self.header_dropdown = false;
        self.palette_index = 0;
        self.header_search.update(cx, |i, cx| i.clear(cx));
        window.focus(&self.focus);
        match action {
            PaletteAction::OpenContainer(id) | PaletteAction::Logs(id) => self.open_container(id, window, cx),
            PaletteAction::Exec(id) => {
                self.open_container(id, window, cx);
                self.select_detail_tab(DetailTab::Exec, window, cx);
            }
            PaletteAction::Container(id, a) => self.container_action(vec![id], a, cx),
            PaletteAction::Delete(id, name) => self.confirm(DeleteAction::Containers(vec![(id, name)]), cx),
            PaletteAction::OpenImage(id, repo, tag) => self.open_image(id, repo, tag, cx),
            PaletteAction::RunImage(r) => self.open_run_modal(r, window, cx),
            PaletteAction::OpenVolume(n) => self.open_volume(n, cx),
            PaletteAction::OpenNetwork(id) => {
                self.navigate(Page::Networks, cx);
                self.networks_ui.detail = Some(id);
            }
            PaletteAction::Navigate(p) => self.navigate(p, cx),
            PaletteAction::StopAll => {
                let ids: Vec<String> = self.containers.iter().filter(|c| c.is_running()).map(|c| c.id.clone()).collect();
                let n = ids.len();
                self.container_action(ids, ContainerAction::Stop, cx);
                self.push_notification(NotifyKind::Info, format!("Stopping {n} containers…"), cx);
            }
            PaletteAction::Prune(what) => self.confirm(DeleteAction::Prune(what), cx),
            PaletteAction::Pull(r) => {
                let start = r.is_some();
                self.open_pull_modal(r, window, cx);
                if start {
                    self.submit_pull(cx);
                }
            }
            PaletteAction::CreateVolume => self.open_create_volume(window, cx),
            PaletteAction::CreateNetwork => self.open_create_network(window, cx),
            PaletteAction::CheckUpdates => {
                self.navigate(Page::Images, cx);
                self.check_image_updates(cx);
            }
            PaletteAction::Refresh => self.refresh_all(cx),
            PaletteAction::Engines => {
                self.navigate(Page::Settings, cx);
                self.settings_tab = SettingsTab::General;
            }
            PaletteAction::SearchHub(q) => {
                self.navigate(Page::Hub, cx);
                self.hub_ui.search.update(cx, |i, cx| i.set_text(q.clone(), cx));
                self.search_hub(q, cx);
            }
        }
        cx.notify();
    }

    pub fn render_palette(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let items = self.palette_items(cx);
        if !items.is_empty() && self.palette_index >= items.len() {
            self.palette_index = items.len() - 1;
        }
        let sel = self.palette_index;
        let empty_query = self.header_search.read(cx).text().trim().is_empty();
        let mut list = div().id("palette-list").max_h(px(420.)).overflow_y_scroll().flex().flex_col();
        for (ix, it) in items.into_iter().take(40).enumerate() {
            let action = it.action.clone();
            list = list.child(
                div()
                    .id(("pal", ix))
                    .h(px(34.))
                    .flex_none()
                    .px(px(12.))
                    .mx(px(6.))
                    .rounded(px(5.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .text_size(px(13.5))
                    .cursor_pointer()
                    .when(ix == sel, |d| d.bg(rgb(SELECTED_BG())))
                    .when(ix != sel, |d| d.hover(|s| s.bg(rgb(MENU_HOVER()))))
                    .child(icon(it.icon, 15., it.color))
                    .child(div().flex_1().min_w_0().truncate().child(it.label))
                    .child(div().flex_none().text_size(px(12.)).text_color(rgb(TEXT_MUTED())).child(it.detail))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.run_palette_action(action.clone(), window, cx)
                    })),
            );
        }
        deferred(
            div()
                .absolute()
                .top(px(42.))
                .left_0()
                .w(px(500.))
                .occlude()
                .py(px(6.))
                .rounded(px(8.))
                .bg(rgb(MENU_BG()))
                .border_1()
                .border_color(rgb(MENU_BORDER()))
                .shadow_lg()
                .text_color(rgb(TEXT()))
                .flex()
                .flex_col()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.header_dropdown = false;
                    cx.notify();
                }))
                .when(empty_query, |d| {
                    d.child(
                        div()
                            .px(px(18.))
                            .pt(px(6.))
                            .pb(px(6.))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_MUTED()))
                            .child("COMMANDS — or type a container, image, volume… Try \"restart redis\" or \"logs mongo\""),
                    )
                })
                .child(list)
                .child(menu_separator())
                .child(
                    div()
                        .px(px(18.))
                        .pt(px(2.))
                        .flex()
                        .gap(px(16.))
                        .text_size(px(11.5))
                        .text_color(rgb(TEXT_MUTED()))
                        .child("↑↓ navigate")
                        .child("↵ run")
                        .child("esc close")
                        .child(div().flex_1())
                        .child("verbs: start · stop · restart · logs · exec · rm"),
                ),
        )
        .with_priority(2)
        .into_any_element()
    }
}
