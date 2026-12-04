//! Settings: General, Appearance (themes), Ask Gordon, Notifications,
//! Software updates, Clean up and Shortcuts.

use super::components::*;
use crate::app::*;
use crate::assets::Icon;
use crate::format;
use crate::prefs::Prefs;
use crate::theme::*;
use crate::updater::{self, Status};
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, rgb, AnyElement, Context, Div,
    FontWeight, Window,
};

fn section_title(t: &str) -> Div {
    div()
        .mt(px(26.))
        .mb(px(10.))
        .text_size(px(14.5))
        .font_weight(FontWeight::SEMIBOLD)
        .child(t.to_string())
}

fn hint(t: impl Into<gpui::SharedString>) -> Div {
    div().text_size(px(12.5)).text_color(rgb(TEXT_MUTED())).child(t.into())
}

impl AppView {
    /// Mutates preferences and re-applies the theme immediately.
    fn set_pref(&mut self, f: impl FnOnce(&mut Prefs), cx: &mut Context<Self>) {
        f(&mut self.prefs);
        self.prefs.apply_appearance();
        cx.notify();
    }

    fn toggle_row(
        &self,
        id: &'static str,
        label: &'static str,
        detail: &'static str,
        on: bool,
        flip: fn(&mut Prefs),
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(14.))
            .py(px(11.))
            .border_b_1()
            .border_color(rgb(TABLE_LINE()))
            .cursor_pointer()
            .child(toggle((id, 0usize), on))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().text_size(px(13.5)).child(label))
                    .when(!detail.is_empty(), |d| d.child(hint(detail))),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.set_pref(flip, cx)))
    }

    pub fn render_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let tabs = [
            (SettingsTab::General, Icon::Settings, "General"),
            (SettingsTab::Appearance, Icon::Palette, "Appearance"),
            (SettingsTab::Gordon, Icon::Sparkles, "Ask Gordon"),
            (SettingsTab::Notifications, Icon::Bell, "Notifications"),
            (SettingsTab::Updates, Icon::Download, "Software updates"),
            (SettingsTab::CleanUp, Icon::Trash, "Clean up"),
            (SettingsTab::Shortcuts, Icon::Terminal, "Keyboard shortcuts"),
        ];
        let mut nav = div().w(px(210.)).flex_none().flex().flex_col().gap(px(2.)).pt(px(4.));
        for (t, i, label) in tabs {
            let active = self.settings_tab == t;
            nav = nav.child(
                div()
                    .id(label)
                    .h(px(32.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(5.))
                    .cursor_pointer()
                    .text_size(px(13.5))
                    .when(active, |d| d.bg(rgb(SIDEBAR_SEL())))
                    .when(!active, |d| d.hover(|s| s.bg(rgb(SIDEBAR_HOVER()))))
                    .child(icon(i, 15., if active { BLUE() } else { ICON_MUTED() }))
                    .child(label)
                    .when(t == SettingsTab::Updates && self.updater.update_available(), |d| {
                        d.child(div().size(px(7.)).rounded_full().bg(rgb(ORANGE())))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings_tab = t;
                        cx.notify();
                    })),
            );
        }
        let content = match self.settings_tab {
            SettingsTab::General => self.settings_general(),
            SettingsTab::Appearance => self.settings_appearance(cx),
            SettingsTab::Gordon => self.settings_gordon(cx),
            SettingsTab::Notifications => self.settings_notifications(cx),
            SettingsTab::Updates => self.settings_updates(cx),
            SettingsTab::CleanUp => self.settings_cleanup(cx),
            SettingsTab::Shortcuts => self.settings_shortcuts(),
        };
        let _ = window;
        div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(CONTENT_PAD_X))
            .pt(px(24.))
            .child(page_header("Settings"))
            .child(
                div()
                    .mt(px(18.))
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(28.))
                    .child(nav)
                    .child(
                        div()
                            .id("settings-content")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.page_scroll)
                            .pb(px(30.))
                            .pr(px(6.))
                            .child(content),
                    ),
            )
            .into_any_element()
    }

    fn settings_general(&self) -> AnyElement {
        let info = self.info.clone().unwrap_or_default();
        let version = self.version.clone().unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .child(section_title("Docker Engine").mt(px(0.)))
            .child(kv_row("Status", match &self.engine {
                Engine::Running => "Running".to_string(),
                Engine::Connecting => "Connecting…".to_string(),
                Engine::Stopped(e) => format!("Stopped — {e}"),
            }))
            .child(kv_row("Endpoint", self.docker.socket_path()))
            .child(kv_row(
                "Engine",
                format!(
                    "{} (API {}){}",
                    version.version,
                    version.api_version,
                    version.platform.map(|p| format!(" · {}", p.name)).unwrap_or_default()
                ),
            ))
            .child(kv_row("Operating system", format!("{} · {} · {}", info.operating_system, info.os_type, info.architecture)))
            .child(kv_row("Kernel", info.kernel_version.clone()))
            .child(kv_row("Resources", format!("{} CPUs · {} memory", info.ncpu, format::bytes(info.mem_total.max(0) as u64))))
            .child(kv_row("Storage driver", format!("{} · {}", info.driver, info.docker_root_dir)))
            .child(kv_row(
                "Objects",
                format!(
                    "{} containers ({} running, {} paused, {} stopped) · {} images",
                    info.containers, info.containers_running, info.containers_paused, info.containers_stopped, info.images
                ),
            ))
            .child(section_title("About Dockyard"))
            .child(kv_row("Version", updater::VERSION))
            .child(kv_row("Source", format!("github.com/{}", updater::REPO)))
            .child(
                div()
                    .mt(px(10.))
                    .text_size(px(13.))
                    .text_color(rgb(TEXT_MUTED()))
                    .child("Dockyard is a native Rust + GPUI dashboard for the Docker Engine. It talks to the engine socket directly, starts instantly and uses a fraction of the memory of Electron dashboards. Not affiliated with Docker, Inc."),
            )
            .into_any_element()
    }

    fn settings_appearance(&mut self, cx: &mut Context<Self>) -> AnyElement {
        // Theme cards with a miniature preview of each palette.
        let mut themes = div().flex().flex_wrap().gap(px(14.));
        for (key, label, p) in THEMES {
            let active = self.prefs.theme == key;
            let preview = div()
                .w(px(150.))
                .h(px(92.))
                .rounded(px(6.))
                .overflow_hidden()
                .flex()
                .flex_col()
                .bg(rgb(p.content_bg))
                .child(div().h(px(16.)).bg(linear_gradient(
                    90.,
                    linear_color_stop(rgb(p.header_from), 0.),
                    linear_color_stop(rgb(p.header_to), 1.),
                )))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .child(
                            div()
                                .w(px(38.))
                                .h_full()
                                .bg(rgb(p.sidebar_bg))
                                .p(px(5.))
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .child(div().h(px(5.)).rounded(px(2.)).bg(rgb(p.sidebar_sel)))
                                .child(div().h(px(4.)).w(px(20.)).rounded(px(2.)).bg(rgb(p.text_muted)))
                                .child(div().h(px(4.)).w(px(24.)).rounded(px(2.)).bg(rgb(p.text_muted))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .p(px(7.))
                                .flex()
                                .flex_col()
                                .gap(px(5.))
                                .child(div().h(px(5.)).w(px(46.)).rounded(px(2.)).bg(rgb(p.text)))
                                .children((0..3).map(move |i| {
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.))
                                        .child(div().size(px(5.)).rounded_full().bg(rgb(if i == 2 { p.text_muted } else { p.green })))
                                        .child(div().h(px(3.)).flex_1().rounded(px(2.)).bg(rgb(p.table_line)))
                                })),
                        ),
                );
            themes = themes.child(
                div()
                    .id(key)
                    .flex()
                    .flex_col()
                    .gap(px(7.))
                    .p(px(5.))
                    .rounded(px(9.))
                    .border_2()
                    .border_color(rgb(if active { BLUE() } else { CARD_BORDER() }))
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgb(BLUE())))
                    .child(preview)
                    .child(
                        div()
                            .px(px(3.))
                            .pb(px(2.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(13.))
                            .when(active, |d| d.child(icon(Icon::Check, 13., BLUE())))
                            .child(label),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.set_pref(|p| p.theme = key.to_string(), cx))),
            );
        }

        let mut accents = div().flex().gap(px(12.));
        for (key, label, color) in ACCENTS {
            let active = self.prefs.accent == key;
            accents = accents.child(
                div()
                    .id(key)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(5.))
                    .cursor_pointer()
                    .child(
                        div()
                            .size(px(30.))
                            .rounded_full()
                            .bg(rgb(color))
                            .border_2()
                            .border_color(rgb(if active { TEXT() } else { color }))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(active, |d| d.child(icon(Icon::Check, 15., 0xffffff))),
                    )
                    .child(div().text_size(px(11.5)).text_color(rgb(TEXT_MUTED())).child(label))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_pref(|p| p.accent = key.to_string(), cx))),
            );
        }

        let seg_row = |id_base: &'static str, options: Vec<(String, String)>, current: String, set: fn(&mut Prefs, String), cx: &mut Context<Self>| {
            let mut s = segmented();
            for (ix, (value, label)) in options.into_iter().enumerate() {
                let active = current == value;
                s = s.child(segment((id_base, ix), label, active).on_click(cx.listener(move |this, _, _, cx| {
                    let v = value.clone();
                    this.set_pref(|p| set(p, v), cx)
                })));
            }
            div().flex().child(s)
        };

        let header = seg_row(
            "hdr-style",
            vec![("gradient".into(), "Gradient".into()), ("solid".into(), "Solid".into()), ("plain".into(), "Match sidebar".into())],
            self.prefs.header_style.clone(),
            |p, v| p.header_style = v,
            cx,
        );
        let density = seg_row(
            "density",
            vec![("comfortable".into(), "Comfortable".into()), ("compact".into(), "Compact".into())],
            if self.prefs.compact { "compact".into() } else { "comfortable".into() },
            |p, v| p.compact = v == "compact",
            cx,
        );
        let ui_fonts = seg_row(
            "ui-font",
            UI_FONTS.iter().map(|(v, l)| (if *v == ".SystemUIFont" { String::new() } else { v.to_string() }, l.to_string())).collect(),
            self.prefs.ui_font.clone(),
            |p, v| p.ui_font = v,
            cx,
        );
        let mut mono_opts: Vec<(String, String)> = vec![(String::new(), "Default".into())];
        mono_opts.extend(MONO_FONTS.iter().map(|f| (f.to_string(), f.to_string())));
        let mono_fonts = seg_row("mono-font", mono_opts, self.prefs.mono_font.clone(), |p, v| p.mono_font = v, cx);

        let size = self.prefs.code_size;
        let stepper = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(icon_button("code-size-dec", Icon::Minus, 14., BLUE()).on_click(cx.listener(|this, _, _, cx| {
                this.set_pref(|p| p.code_size = (p.code_size - 0.5).max(10.0), cx)
            })))
            .child(div().w(px(48.)).text_center().text_size(px(13.5)).child(format!("{size:.1} pt")))
            .child(icon_button("code-size-inc", Icon::Plus, 14., BLUE()).on_click(cx.listener(|this, _, _, cx| {
                this.set_pref(|p| p.code_size = (p.code_size + 0.5).min(18.0), cx)
            })))
            .child(
                div()
                    .ml(px(10.))
                    .px(px(10.))
                    .py(px(4.))
                    .rounded(px(4.))
                    .bg(rgb(CODE_BG()))
                    .font_family(MONO())
                    .text_size(px(size))
                    .text_color(rgb(CODE_TEXT()))
                    .child("$ docker compose up -d"),
            );

        div()
            .flex()
            .flex_col()
            .child(section_title("Theme").mt(px(0.)))
            .child(themes)
            .child(section_title("Accent color"))
            .child(accents)
            .child(section_title("Header"))
            .child(header)
            .child(section_title("Table density"))
            .child(density)
            .child(section_title("Interface font"))
            .child(ui_fonts)
            .child(hint("Fonts that aren't installed fall back to the system font.").mt(px(6.)))
            .child(section_title("Code font (logs, terminal, inspect)"))
            .child(mono_fonts)
            .child(div().mt(px(12.)).child(stepper))
            .child(
                div().mt(px(28.)).child(secondary_button("appearance-reset", "Reset to defaults").on_click(cx.listener(|this, _, _, cx| {
                    let d = Prefs::default();
                    this.set_pref(
                        move |p| {
                            p.theme = d.theme;
                            p.accent = d.accent;
                            p.header_style = d.header_style;
                            p.compact = d.compact;
                            p.ui_font = d.ui_font;
                            p.mono_font = d.mono_font;
                            p.code_size = d.code_size;
                        },
                        cx,
                    )
                }))),
            )
            .into_any_element()
    }

    fn settings_gordon(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let status = match &self.gordon.claude {
            Some(Ok(p)) => (GREEN(), format!("Connected — {}", p.display())),
            Some(Err(e)) if !e.is_empty() => (RED(), e.clone()),
            _ => (TEXT_MUTED(), "Not checked yet".to_string()),
        };
        let model = self.prefs.claude_model.clone();
        let mut models = segmented();
        let wrap_models = |m: Div| div().flex().child(m);
        for (ix, (value, label)) in [("", "Default"), ("sonnet", "Sonnet"), ("opus", "Opus"), ("haiku", "Haiku")].into_iter().enumerate() {
            models = models.child(segment(("claude-model", ix), label, model == value).on_click(cx.listener(move |this, _, _, cx| {
                this.prefs.claude_model = value.to_string();
                cx.notify();
            })));
        }
        div()
            .flex()
            .flex_col()
            .child(section_title("Claude Code").mt(px(0.)))
            .child(hint("Ask Gordon uses the Claude Code CLI installed on this computer, with your own Claude account."))
            .child(
                div()
                    .mt(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(div().size(px(9.)).rounded_full().bg(rgb(status.0)))
                    .child(div().text_size(px(13.5)).child(status.1))
                    .child(div().flex_1())
                    .child(secondary_button("claude-detect", "Detect again").on_click(cx.listener(|this, _, _, cx| {
                        this.detect_claude();
                        cx.notify();
                    }))),
            )
            .child(section_title("Model"))
            .child(wrap_models(models))
            .child(section_title("Permissions"))
            .child(self.toggle_row(
                "claude-actions",
                "Let Claude run docker commands that change things",
                "Off: only read-only commands (ps, logs, inspect, stats…). On: any docker command, e.g. restarting or removing containers.",
                self.prefs.claude_allow_actions,
                |p| p.claude_allow_actions = !p.claude_allow_actions,
                cx,
            ))
            .child(div().mt(px(20.)).child(secondary_button("claude-clear", "Clear conversation").on_click(cx.listener(|this, _, _, cx| this.gordon_new_chat(cx)))))
            .into_any_element()
    }

    fn settings_notifications(&mut self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .child(section_title("Alerts").mt(px(0.)))
            .child(self.toggle_row(
                "set-crash",
                "Alert when a container crashes, runs out of memory or turns unhealthy",
                "Your own stops and restarts never trigger alerts.",
                self.prefs.crash_alerts,
                |p| p.crash_alerts = !p.crash_alerts,
                cx,
            ))
            .child(self.toggle_row(
                "set-sys",
                "Also show alerts as desktop notifications",
                "",
                self.prefs.system_notifications,
                |p| p.system_notifications = !p.system_notifications,
                cx,
            ))
            .into_any_element()
    }

    fn settings_updates(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let u = &self.updater;
        let latest = u.latest.clone();
        let (headline, color) = match &u.status {
            Status::Idle => ("Updates haven't been checked yet".to_string(), TEXT_MUTED()),
            Status::Checking => ("Checking for updates…".to_string(), TEXT_MUTED()),
            Status::UpToDate => (format!("Dockyard {} is up to date", updater::VERSION), GREEN()),
            Status::Available => (
                format!("Dockyard {} is available", latest.as_ref().map(|r| r.version.as_str()).unwrap_or("?")),
                ORANGE(),
            ),
            Status::Downloading => (
                format!("Downloading… {}", u.progress().map(|p| format!("{:.0}%", p * 100.0)).unwrap_or_default()),
                BLUE(),
            ),
            Status::Installing => ("Installing — Dockyard will restart".to_string(), BLUE()),
            Status::Error(e) => (format!("Update failed: {e}"), RED()),
        };
        let progress = u.progress().filter(|_| u.status == Status::Downloading);
        let available = u.status == Status::Available;
        let busy = matches!(u.status, Status::Checking | Status::Downloading | Status::Installing);
        let last = if u.last_checked > 0 { format!("Last checked {}", format::ago(u.last_checked)) } else { String::new() };
        let notes = latest.as_ref().map(|r| r.notes.clone()).unwrap_or_default();
        let page = latest.as_ref().map(|r| r.page.clone()).unwrap_or_default();
        let version = latest.as_ref().map(|r| r.version.clone()).unwrap_or_default();

        let mut col = div()
            .flex()
            .flex_col()
            .child(section_title("Software updates").mt(px(0.)))
            .child(kv_row("Installed version", updater::VERSION))
            .child(
                card("STATUS")
                    .mt(px(14.))
                    .child(div().flex().items_center().gap(px(10.)).child(div().size(px(9.)).rounded_full().bg(rgb(color))).child(div().text_size(px(15.)).font_weight(FontWeight::MEDIUM).child(headline)))
                    .when_some(progress, |d, p| {
                        d.child(
                            div()
                                .mt(px(10.))
                                .h(px(6.))
                                .w_full()
                                .rounded(px(3.))
                                .bg(rgb(SURFACE_HI()))
                                .child(div().h_full().w(gpui::relative(p.max(0.02))).rounded(px(3.)).bg(rgb(BLUE()))),
                        )
                    })
                    .when(!last.is_empty(), |d| d.child(hint(last.clone()).mt(px(6.))))
                    .child(
                        div()
                            .mt(px(14.))
                            .flex()
                            .gap(px(10.))
                            .when(available, |d| {
                                d.child(primary_button("upd-install", "Download and install").on_click(cx.listener(|this, _, _, cx| this.install_update(cx))))
                            })
                            .child(
                                secondary_button("upd-check", "Check now")
                                    .when(busy, |d| d.opacity(0.5))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !busy {
                                            this.check_for_updates(true, cx)
                                        }
                                    })),
                            )
                            .when(available, |d| {
                                let v = version.clone();
                                d.child(secondary_button("upd-skip", "Skip this version").on_click(cx.listener(move |this, _, _, cx| {
                                    this.prefs.skipped_version = v.clone();
                                    this.updater.status = Status::UpToDate;
                                    cx.notify();
                                })))
                            })
                            .when(!page.is_empty(), |d| {
                                let page = page.clone();
                                d.child(secondary_button("upd-notes", "Release page").on_click(cx.listener(move |_, _, _, cx| cx.open_url(&page))))
                            }),
                    ),
            )
            .child(
                div().mt(px(10.)).child(self.toggle_row(
                    "upd-auto",
                    "Check for updates automatically",
                    "On launch and every 6 hours, from GitHub Releases.",
                    self.prefs.auto_check_updates,
                    |p| p.auto_check_updates = !p.auto_check_updates,
                    cx,
                )),
            );
        if available && !notes.trim().is_empty() {
            let notes_el = self.render_markdown(&notes, 990_000, cx);
            col = col.child(section_title(&format!("What's new in {version}"))).child(card("RELEASE NOTES").child(notes_el));
        }
        col.into_any_element()
    }

    fn settings_cleanup(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let df = self.df.clone().unwrap_or_default();
        let prune_btn = |id: &'static str, label: &'static str, what: &'static str, cx: &mut Context<Self>| {
            secondary_button(id, label).on_click(cx.listener(move |this, _, _, cx| this.confirm(DeleteAction::Prune(what), cx)))
        };
        div()
            .flex()
            .flex_col()
            .child(section_title("Disk usage").mt(px(0.)))
            .child(kv_row("Images (layers)", format::size(df.layers_size)))
            .child(kv_row("Containers (writable layers)", format::size(df.containers_size())))
            .child(kv_row("Volumes", format::size(df.volumes_size())))
            .child(kv_row("Build cache", format::size(df.build_cache_size())))
            .child(kv_row("Total", format::size(df.total())))
            .child(
                div().mt(px(12.)).child(link("open-disk", "Open the Disk usage page").on_click(cx.listener(|this, _, _, cx| this.navigate(Page::Disk, cx)))),
            )
            .child(section_title("Clean up"))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(10.))
                    .child(prune_btn("p-containers", "Remove stopped containers", "containers", cx))
                    .child(prune_btn("p-images", "Remove dangling images", "images", cx))
                    .child(prune_btn("p-images-unused", "Remove unused images", "images-unused", cx))
                    .child(prune_btn("p-volumes", "Remove unused volumes", "volumes", cx))
                    .child(prune_btn("p-build", "Clear build cache", "build", cx))
                    .child(prune_btn("p-networks", "Remove unused networks", "networks", cx)),
            )
            .into_any_element()
    }

    fn settings_shortcuts(&self) -> AnyElement {
        let m = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
        let rows = [
            (format!("{m}K"), "Command palette — try \"restart redis\", \"logs api\", \"stop all\""),
            (format!("{m}F"), "Focus the search box on the current page"),
            (format!("{m}R"), "Refresh everything"),
            (format!("{m}1 – {m}8"), "Containers, Images, Volumes, Builds, Hub, Networks, Activity, Disk usage"),
            (format!("{m},"), "Settings"),
            ("↑ ↓ ↵".into(), "Navigate and run palette results"),
            ("Esc".into(), "Close dialogs, menus and detail views"),
            (
                if cfg!(target_os = "macos") { "⌘V · ⌘K · ⌘⇧C".into() } else { "Ctrl+Shift+V · K · C".into() },
                "Terminal: paste · clear · copy all output",
            ),
        ];
        div()
            .flex()
            .flex_col()
            .child(section_title("Keyboard shortcuts").mt(px(0.)))
            .children(rows.into_iter().map(|(k, v)| kv_row(&k, v.to_string())))
            .into_any_element()
    }
}
