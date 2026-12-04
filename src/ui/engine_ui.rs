//! Settings → Docker Engine (switch / install / start / stop engines) and the
//! "move my data" migration dialog.

use super::components::*;
use crate::app::*;
use crate::assets::Icon;
use crate::docker::conn::Endpoint;
use crate::engines::{self, Kind, Probe};
use crate::format;
use crate::migrate::State;
use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, Div, FontWeight, Stateful, Window};

fn small(b: Stateful<Div>) -> Stateful<Div> {
    b.h(px(28.)).px(px(11.)).text_size(px(12.5))
}

impl AppView {
    pub fn settings_engine(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.engine_probes.is_empty() && !self.probing {
            self.probe_engines();
        }
        let current_host = self.docker.endpoint().to_docker_host();
        let current_name = engines::name_of(self.docker.endpoint());
        let task_running = self.engine_task.as_ref().is_some_and(|t| t.running);
        let has_brew = crate::platform::find_executable("brew").is_some() || !cfg!(target_os = "macos");

        // ---- Current engine
        let (dot, status) = match &self.engine {
            Engine::Running => (GREEN(), "Running".to_string()),
            Engine::Connecting => (ORANGE(), "Connecting…".to_string()),
            Engine::Stopped(e) => (RED(), format!("Not reachable — {e}")),
        };
        let counts = self
            .info
            .as_ref()
            .map(|i| format!("{} containers · {} images · {} CPUs · {}", i.containers, i.images, i.ncpu, format::bytes(i.mem_total.max(0) as u64)))
            .unwrap_or_default();
        let current = card("CURRENT ENGINE").child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(icon(Icon::Engine, 26., dot))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(current_name.clone()))
                                .child(pill(status, dot, if dot == GREEN() { GREEN_BG() } else { ORANGE_BG() })),
                        )
                        .child(div().text_size(px(12.5)).text_color(rgb(TEXT_MUTED())).font_family(MONO()).child(current_host.clone()))
                        .when(!counts.is_empty(), |d| d.child(div().text_size(px(12.5)).text_color(rgb(TEXT_MUTED())).child(counts))),
                ),
        );

        // ---- Engine cards
        let mut list = div().flex().flex_col().gap(px(10.));
        for spec in engines::specs() {
            let probe: Probe = self
                .engine_probes
                .iter()
                .find(|(k, _)| *k == spec.kind)
                .map(|(_, p)| p.clone())
                .unwrap_or_default();
            let is_current = engines::same(&spec.endpoint, self.docker.endpoint());
            let waiting = self.engine_wait.is_some_and(|(k, _)| k == spec.kind);
            let (label, fg, bg) = if is_current {
                ("In use", BLUE(), BETA_BG())
            } else if probe.running {
                ("Running", GREEN(), GREEN_BG())
            } else if waiting {
                ("Starting…", ORANGE(), ORANGE_BG())
            } else if probe.installed {
                ("Stopped", TEXT_MUTED(), SURFACE_HI())
            } else if self.engine_probes.is_empty() {
                ("Checking…", TEXT_MUTED(), SURFACE_HI())
            } else {
                ("Not installed", TEXT_MUTED(), SURFACE_HI())
            };
            let kind = spec.kind;
            let name = spec.name;
            let mut actions = div().flex().items_center().gap(px(8.));
            if !is_current && probe.running {
                let ep = spec.endpoint.clone();
                let ep2 = spec.endpoint.clone();
                actions = actions
                    .child(small(primary_button(("eng-use", kind as usize), "Use")).on_click(cx.listener(move |this, _, _, cx| {
                        this.switch_engine(ep.clone(), cx)
                    })))
                    .child(small(secondary_button(("eng-move", kind as usize), "Move my data here…")).on_click(cx.listener(
                        move |this, _, _, cx| this.open_migration(ep2.clone(), cx),
                    )));
            }
            if probe.running {
                if let Some(stop) = spec.stop.clone() {
                    actions = actions.child(
                        small(secondary_button(("eng-stop", kind as usize), "Stop"))
                            .when(task_running, |d| d.opacity(0.5))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.run_engine_task(format!("Stopping {name}"), None, stop.clone(), cx)
                            })),
                    );
                }
            } else if probe.installed {
                let start = if kind == Kind::Colima {
                    let (c, m, d) = self.colima_cfg;
                    Some(engines::colima_start(c, m, d))
                } else {
                    spec.start.clone()
                };
                if let Some(start) = start {
                    actions = actions.child(
                        small(primary_button(("eng-start", kind as usize), if waiting { "Starting…" } else { "Start" }))
                            .when(task_running || waiting, |d| d.opacity(0.5))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.run_engine_task(format!("Starting {name}"), Some(kind), start.clone(), cx)
                            })),
                    );
                }
            } else if !self.engine_probes.is_empty() {
                if let Some(install) = spec.install.clone().filter(|_| has_brew) {
                    actions = actions.child(
                        small(primary_button(("eng-install", kind as usize), "Install"))
                            .when(task_running, |d| d.opacity(0.5))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.run_engine_task(format!("Installing {name}"), None, install.clone(), cx)
                            })),
                    );
                }
            }
            let website = spec.website;
            actions = actions.child(
                icon_button(("eng-web", kind as usize), Icon::External, 14., ICON_MUTED())
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_url(website))),
            );

            let mut card_el = div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(14.))
                .rounded(px(8.))
                .bg(rgb(SURFACE()))
                .border_1()
                .border_color(rgb(if is_current { BLUE() } else { CARD_BORDER() }))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(div().text_size(px(14.5)).font_weight(FontWeight::SEMIBOLD).child(name))
                                        .child(pill(label, fg, bg))
                                        .when(probe.running && !probe.version.is_empty(), |d| {
                                            d.child(div().text_size(px(12.)).text_color(rgb(TEXT_MUTED())).child(format!(
                                                "Engine {} · {} containers · {} images",
                                                probe.version, probe.containers, probe.images
                                            )))
                                        }),
                                )
                                .child(div().text_size(px(12.5)).text_color(rgb(TEXT_MUTED())).child(spec.blurb)),
                        )
                        .child(actions),
                );
            // Colima resources (used when starting it).
            if kind == Kind::Colima && probe.installed && !probe.running {
                let (c, m, d) = self.colima_cfg;
                let stepper = |id: &'static str, label: &'static str, value: String, dec: fn(&mut (u32, u32, u32)), inc: fn(&mut (u32, u32, u32)), cx: &mut Context<Self>| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(div().text_size(px(12.5)).text_color(rgb(TEXT_MUTED())).child(label))
                        .child(icon_button((id, 0usize), Icon::Minus, 12., BLUE()).on_click(cx.listener(move |this, _, _, cx| {
                            dec(&mut this.colima_cfg);
                            cx.notify();
                        })))
                        .child(div().min_w(px(44.)).text_center().text_size(px(13.)).child(value))
                        .child(icon_button((id, 1usize), Icon::Plus, 12., BLUE()).on_click(cx.listener(move |this, _, _, cx| {
                            inc(&mut this.colima_cfg);
                            cx.notify();
                        })))
                };
                card_el = card_el.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(20.))
                        .pt(px(4.))
                        .child(stepper("col-cpu", "CPUs", c.to_string(), |v| v.0 = (v.0 - 1).max(1), |v| v.0 = (v.0 + 1).min(32), cx))
                        .child(stepper("col-mem", "Memory", format!("{m} GB"), |v| v.1 = (v.1 - 1).max(1), |v| v.1 = (v.1 + 1).min(64), cx))
                        .child(stepper("col-disk", "Disk", format!("{d} GB"), |v| v.2 = (v.2 - 10).max(20), |v| v.2 = (v.2 + 10).min(500), cx)),
                );
            }
            list = list.child(card_el);
        }

        // ---- Custom endpoint
        let focused = self.custom_endpoint.read(cx).is_focused(window);
        let custom_result = self.custom_probe.clone();
        let custom = card("OTHER ENGINE (REMOTE OR CUSTOM SOCKET)")
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .h(px(32.))
                            .flex()
                            .items_center()
                            .px(px(10.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(if focused { BLUE() } else { INPUT_BORDER() }))
                            .font_family(MONO())
                            .text_size(px(12.5))
                            .child(self.custom_endpoint.clone()),
                    )
                    .child(small(secondary_button("custom-test", "Test")).on_click(cx.listener(|this, _, _, cx| this.probe_custom(cx))))
                    .child(small(primary_button("custom-use", "Use")).on_click(cx.listener(|this, _, _, cx| {
                        let text = this.custom_endpoint.read(cx).text().trim().to_string();
                        match Endpoint::from_docker_host(&text) {
                            Some(e) => this.switch_engine(e, cx),
                            None => this.custom_probe = Some(Err("Use unix://, tcp:// or npipe://".into())),
                        }
                        cx.notify();
                    }))),
            )
            .when_some(custom_result, |d, r| {
                d.child(div().mt(px(6.)).text_size(px(12.5)).text_color(rgb(match &r {
                    Ok(p) if p.running => GREEN(),
                    _ => RED(),
                })).child(match r {
                    Ok(p) if p.running => format!("Reachable — engine {} · {} containers", p.version, p.containers),
                    Ok(_) => "Not reachable".to_string(),
                    Err(e) => e,
                }))
            });

        // ---- Task console
        let console = self.engine_task.as_ref().map(|t| {
            let (fg, text) = match (&t.result, t.running) {
                (_, true) => (BLUE(), "Running…".to_string()),
                (Some(Ok(())), _) => (GREEN(), "Finished".to_string()),
                (Some(Err(e)), _) => (RED(), format!("Failed — {e}")),
                _ => (TEXT_MUTED(), String::new()),
            };
            let lines: Vec<String> = t.lines.iter().rev().take(14).rev().cloned().collect();
            card(t.title.to_uppercase())
                .child(div().flex().items_center().gap(px(8.)).child(div().size(px(8.)).rounded_full().bg(rgb(fg))).child(div().text_size(px(13.)).child(text)))
                .child(
                    div()
                        .mt(px(8.))
                        .p(px(10.))
                        .rounded(px(5.))
                        .bg(rgb(CODE_BG()))
                        .font_family(MONO())
                        .text_size(px(11.5))
                        .text_color(rgb(CODE_TEXT()))
                        .flex()
                        .flex_col()
                        .children(lines.into_iter().map(|l| div().whitespace_nowrap().overflow_hidden().child(l))),
                )
        });

        let info = self.info.clone().unwrap_or_default();
        let version = self.version.clone().unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(current)
            .child(
                div()
                    .mt(px(10.))
                    .flex()
                    .items_center()
                    .child(div().text_size(px(14.5)).font_weight(FontWeight::SEMIBOLD).child("Engines on this computer"))
                    .child(div().flex_1())
                    .child(icon_button("eng-refresh", Icon::Refresh, 14., BLUE()).on_click(cx.listener(|this, _, _, cx| {
                        this.probe_engines();
                        cx.notify();
                    }))),
            )
            .child(div().text_size(px(12.5)).text_color(rgb(TEXT_MUTED())).child(
                "Each engine runs its own VM with its own containers, images and volumes. Switching only changes what Dockyard (and the docker CLI) talks to. \
                 Use “Move my data here” to copy containers, images and volume data across — the old engine keeps its copy until you delete it.",
            ))
            .children(console)
            .child(list)
            .child(custom)
            .child(
                div().id("cli-ctx").flex().items_center().gap(px(12.)).py(px(6.)).cursor_pointer()
                    .child(toggle("cli-ctx-t", self.prefs.switch_cli_context))
                    .child(div().flex().flex_col().gap(px(2.))
                        .child(div().text_size(px(13.5)).child("Also switch the docker command-line tool"))
                        .child(div().text_size(px(12.)).text_color(rgb(TEXT_MUTED())).child("Runs `docker context use` so terminals, scripts and compose use the same engine.")))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.prefs.switch_cli_context = !this.prefs.switch_cli_context;
                        cx.notify();
                    })),
            )
            .child(div().mt(px(10.)).text_size(px(14.5)).font_weight(FontWeight::SEMIBOLD).child("Startup & menu bar"))
            .child(self.toggle_row(
                "auto-start",
                "Start the engine when Dockyard opens",
                "If the selected engine isn't running, Dockyard starts it for you (Docker Desktop's engine, Colima, OrbStack…).",
                self.prefs.auto_start_engine,
                |p| p.auto_start_engine = !p.auto_start_engine,
                cx,
            ))
            .when(cfg!(target_os = "macos"), |d| {
                d.child(self.toggle_row(
                    "dd-headless",
                    "Start Docker Desktop without its dashboard",
                    "Runs only Docker Desktop's engine — no dashboard window. Docker Desktop still keeps a small windowless helper and its own whale icon while its engine runs; Colima avoids Docker Desktop entirely.",
                    self.prefs.dd_headless,
                    |p| p.dd_headless = !p.dd_headless,
                    cx,
                ))
                .child(self.toggle_row(
                    "keep-menu-bar",
                    "Keep Dockyard in the menu bar when its window is closed",
                    "Like Docker Desktop: closing the window hides Dockyard; reopen it from the menu bar icon.",
                    self.prefs.keep_in_menu_bar,
                    |p| p.keep_in_menu_bar = !p.keep_in_menu_bar,
                    cx,
                ))
                .child({
                    let on = self.prefs.launch_at_login;
                    div()
                        .id("login-item")
                        .flex()
                        .items_center()
                        .gap(px(14.))
                        .py(px(11.))
                        .border_b_1()
                        .border_color(rgb(TABLE_LINE()))
                        .cursor_pointer()
                        .child(toggle(("login-item", 0usize), on))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(div().text_size(px(13.5)).child("Open Dockyard at login"))
                                .child(div().text_size(px(12.5)).text_color(rgb(TEXT_MUTED())).child(
                                    "Starts in the menu bar (and starts your engine) when you log in.",
                                )),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.set_launch_at_login(!on, cx)))
                })
            })
            .child(self.toggle_row(
                "stop-on-quit",
                "Stop the engine when you quit Dockyard",
                "Frees the engine's memory (the VM) when you're done, like quitting Docker Desktop.",
                self.prefs.stop_engine_on_quit,
                |p| p.stop_engine_on_quit = !p.stop_engine_on_quit,
                cx,
            ))
            .child(
                card("ENGINE DETAILS")
                    .child(field("Endpoint", self.docker.socket_path()))
                    .child(field(
                        "Engine",
                        format!(
                            "{} (API {}){}",
                            version.version,
                            version.api_version,
                            version.platform.map(|p| format!(" · {}", p.name)).unwrap_or_default()
                        ),
                    ))
                    .child(field("Operating system", format!("{} · {} · {}", info.operating_system, info.os_type, info.architecture)))
                    .child(field("Kernel", info.kernel_version.clone()))
                    .child(field("Storage", format!("{} · {}", info.driver, info.docker_root_dir))),
            )
            .into_any_element()
    }

    // ---- Migration dialog ----------------------------------------------------------

    pub fn render_migration(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let m = self.migration.as_ref().unwrap();
        let base = div()
            .id("dialog")
            .occlude()
            .w(px(720.))
            .max_h(px(680.))
            .flex()
            .flex_col()
            .rounded(px(8.))
            .bg(rgb(DIALOG_BG()))
            .border_1()
            .border_color(rgb(MENU_BORDER()))
            .shadow_lg()
            .text_color(rgb(TEXT()));
        let header = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(24.))
            .pt(px(22.))
            .pb(px(12.))
            .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(format!("Move your data to {}", m.target_name)))
            .child(div().text_size(px(13.)).text_color(rgb(TEXT_MUTED())).child(format!(
                "Copies from {} directly between the engines — nothing is re-downloaded and {} keeps its own copy.",
                m.source_name, m.source_name
            )));

        match m.phase {
            MigPhase::Plan => {
                let plan = &m.plan;
                let (imgs, vols, cts) = plan.resolve();
                let total = plan.total_bytes();
                let check_row = |id: (&'static str, usize), on: bool, locked: bool, title: String, detail: String, toggle_fn: Box<dyn Fn(&mut MigrationUi)>, cx: &mut Context<Self>| {
                    div()
                        .id(id)
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .py(px(5.))
                        .cursor_pointer()
                        .child(checkbox((id.0, id.1 + 50_000), on || locked, false).when(locked, |d| d.opacity(0.6)))
                        .child(div().flex_1().min_w_0().truncate().text_size(px(13.)).child(title))
                        .child(div().flex_none().text_size(px(12.)).text_color(rgb(TEXT_MUTED())).child(detail))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(m) = this.migration.as_mut() {
                                toggle_fn(m);
                            }
                            cx.notify();
                        }))
                };
                let need_imgs: std::collections::HashSet<String> = cts.iter().map(|c| c.image_id.clone()).collect();
                let need_vols: std::collections::HashSet<String> = cts.iter().flat_map(|c| c.volumes.clone()).collect();
                let section = |title: String, actions: Option<Div>| {
                    div()
                        .mt(px(12.))
                        .mb(px(2.))
                        .flex()
                        .items_center()
                        .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT_MUTED())).child(title))
                        .child(div().flex_1())
                        .children(actions)
                };
                let mut body = div().id("mig-plan").flex_1().min_h_0().overflow_y_scroll().track_scroll(&m.scroll).px(px(24.)).flex().flex_col();
                body = body.child(section(format!("CONTAINERS — {} selected", cts.len()), None));
                for (ix, c) in plan.containers.iter().enumerate() {
                    body = body.child(check_row(
                        ("mig-ct", ix),
                        c.selected,
                        false,
                        c.name.clone(),
                        format!(
                            "{}{}",
                            if c.image.starts_with("sha256:") { format!("image {}", &c.image[7..19]) } else { c.image.clone() },
                            if c.running { " · running" } else { "" }
                        ),
                        Box::new(move |m| m.plan.containers[ix].selected = !m.plan.containers[ix].selected),
                        cx,
                    ));
                }
                body = body.child(section(
                    format!("VOLUMES — {} · {}", vols.len(), format::size(vols.iter().map(|v| v.size).sum())),
                    None,
                ));
                for (ix, v) in plan.volumes.iter().enumerate() {
                    let locked = need_vols.contains(&v.name);
                    body = body.child(check_row(
                        ("mig-vol", ix),
                        v.selected,
                        locked,
                        v.name.clone(),
                        format!("{}{}", format::size(v.size), if v.users.is_empty() { String::new() } else { format!(" · used by {}", v.users.join(", ")) }),
                        Box::new(move |m| m.plan.volumes[ix].selected = !m.plan.volumes[ix].selected),
                        cx,
                    ));
                }
                let all_imgs = div()
                    .flex()
                    .gap(px(12.))
                    .child(link("mig-img-all", "Select all").text_size(px(12.)).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(m) = this.migration.as_mut() {
                            m.plan.images.iter_mut().for_each(|i| i.selected = true);
                        }
                        cx.notify();
                    })))
                    .child(link("mig-img-used", "Only images in use").text_size(px(12.)).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(m) = this.migration.as_mut() {
                            m.plan.images.iter_mut().for_each(|i| i.selected = i.used);
                        }
                        cx.notify();
                    })));
                body = body.child(section(
                    format!("IMAGES — {} · {}", imgs.len(), format::size(imgs.iter().map(|i| i.size).sum())),
                    Some(all_imgs),
                ));
                for (ix, i) in plan.images.iter().enumerate() {
                    let locked = need_imgs.contains(&i.id);
                    let title = if i.tags.is_empty() { i.id.chars().take(19).collect() } else { i.tags.join(", ") };
                    body = body.child(check_row(
                        ("mig-img", ix),
                        i.selected,
                        locked,
                        title,
                        format!("{}{}", format::size(i.size), if i.used { " · in use" } else { "" }),
                        Box::new(move |m| m.plan.images[ix].selected = !m.plan.images[ix].selected),
                        cx,
                    ));
                }
                let opt = |id: &'static str, on: bool, title: &'static str, detail: &'static str, f: fn(&mut MigrationUi), cx: &mut Context<Self>| {
                    div()
                        .id(id)
                        .flex()
                        .items_start()
                        .gap(px(10.))
                        .py(px(5.))
                        .cursor_pointer()
                        .child(toggle((id, 1usize), on))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(div().text_size(px(13.)).child(title))
                                .child(div().text_size(px(12.)).text_color(rgb(TEXT_MUTED())).child(detail)),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(m) = this.migration.as_mut() {
                                f(m);
                            }
                            cx.notify();
                        }))
                };
                let src = m.source_name.clone();
                let options = div()
                    .px(px(24.))
                    .pt(px(12.))
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_color(rgb(MENU_BORDER()))
                    .child(opt(
                        "mig-stop",
                        plan.stop_source,
                        "Stop running containers on the old engine before copying volumes",
                        "Recommended: databases are copied in a consistent state and their ports are freed for the new engine.",
                        |m| m.plan.stop_source = !m.plan.stop_source,
                        cx,
                    ))
                    .child(opt(
                        "mig-start",
                        plan.start_after,
                        "Start the containers that were running",
                        "",
                        |m| m.plan.start_after = !m.plan.start_after,
                        cx,
                    ))
                    .child(opt(
                        "mig-switch",
                        plan.switch_after,
                        "Switch Dockyard to the new engine when done",
                        "",
                        |m| m.plan.switch_after = !m.plan.switch_after,
                        cx,
                    ));
                let _ = src;
                base.child(header)
                    .child(body)
                    .child(options)
                    .child(
                        div()
                            .px(px(24.))
                            .py(px(16.))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(div().flex_1().text_size(px(12.5)).text_color(rgb(TEXT_MUTED())).child(format!(
                                "About {} of data will be copied.",
                                format::size(total)
                            )))
                            .child(secondary_button("mig-cancel", "Cancel").on_click(cx.listener(|this, _, _, cx| {
                                this.modal = None;
                                this.migration = None;
                                cx.notify();
                            })))
                            .child(primary_button("mig-go", "Start moving").on_click(cx.listener(|this, _, _, cx| this.start_migration(cx)))),
                    )
            }
            MigPhase::Running | MigPhase::Done => {
                let mut body = div().id("mig-rows").flex_1().min_h_0().overflow_y_scroll().track_scroll(&m.scroll).px(px(24.)).flex().flex_col();
                let mut group = "";
                for r in &m.rows {
                    if r.group != group {
                        group = r.group;
                        body = body.child(
                            div()
                                .mt(px(12.))
                                .mb(px(2.))
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT_MUTED()))
                                .child(group.to_uppercase()),
                        );
                    }
                    let (i, color, note) = match &r.state {
                        State::Pending => (Icon::Minus, TEXT_MUTED(), String::new()),
                        State::Working(s) => (Icon::Refresh, BLUE(), s.clone()),
                        State::Done(s) => (Icon::Check, GREEN(), s.clone()),
                        State::Skipped(s) => (Icon::ArrowDown, TEXT_MUTED(), s.clone()),
                        State::Failed(s) => (Icon::Alert, RED(), s.clone()),
                    };
                    body = body.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .py(px(4.))
                            .text_size(px(13.))
                            .child(icon(i, 14., color))
                            .child(div().flex_1().min_w_0().truncate().child(r.label.clone()))
                            .child(div().max_w(px(300.)).truncate().text_size(px(12.)).text_color(rgb(color)).child(note)),
                    );
                }
                let footer = match (m.phase, m.summary) {
                    (MigPhase::Done, Some((moved, skipped, failed))) => {
                        let quit_source = m.source_kind == Kind::DockerDesktop && cfg!(target_os = "macos");
                        div()
                            .px(px(24.))
                            .py(px(16.))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .border_t_1()
                            .border_color(rgb(MENU_BORDER()))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(13.))
                                    .text_color(rgb(if failed > 0 { ORANGE() } else { GREEN() }))
                                    .child(format!("Done — {moved} copied, {skipped} skipped, {failed} failed")),
                            )
                            .when(quit_source, |d| {
                                d.child(secondary_button("mig-quit-dd", "Quit Docker Desktop").on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = None;
                                    this.migration = None;
                                    this.run_engine_task(
                                        "Quitting Docker Desktop".into(),
                                        None,
                                        vec!["osascript".into(), "-e".into(), "quit app \"Docker\"".into()],
                                        cx,
                                    );
                                })))
                            })
                            .child(primary_button("mig-close", "Close").on_click(cx.listener(|this, _, _, cx| {
                                this.modal = None;
                                this.migration = None;
                                cx.notify();
                            })))
                    }
                    _ => div()
                        .px(px(24.))
                        .py(px(16.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .border_t_1()
                        .border_color(rgb(MENU_BORDER()))
                        .child(div().flex_1().text_size(px(13.)).text_color(rgb(BLUE())).child("Moving… keep Dockyard open."))
                        .child(secondary_button("mig-stop-run", "Stop after current item").on_click(cx.listener(|this, _, _, cx| {
                            if let Some(m) = this.migration.as_ref() {
                                m.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                            }
                            cx.notify();
                        }))),
                };
                base.child(header).child(body).child(footer)
            }
        }
    }
}
