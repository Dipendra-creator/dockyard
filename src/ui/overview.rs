//! Container Overview (a readable summary of `docker inspect`) and Processes.

use super::components::*;
use crate::app::*;
use crate::assets::Icon;
use crate::format;
use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, FontWeight, SharedString};
use serde_json::Value;

const SECRET_HINTS: [&str; 9] = [
    "PASSWORD", "PASSWD", "SECRET", "TOKEN", "KEY", "PASS", "PWD", "CREDENTIAL", "PRIVATE",
];

fn is_secret(key: &str) -> bool {
    let k = key.to_ascii_uppercase();
    SECRET_HINTS.iter().any(|h| k.contains(h))
}

fn s(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(s).collect::<Vec<_>>().join(" "),
        other => other.to_string(),
    }
}

fn str_list(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default()
}

fn time_field(v: &Value) -> String {
    let t = s(v);
    if t.is_empty() || t.starts_with("0001-") {
        return "-".into();
    }
    match chrono::DateTime::parse_from_rfc3339(&t) {
        Ok(dt) => format!(
            "{} ({})",
            dt.with_timezone(&chrono::Local).format("%b %e, %Y %H:%M:%S"),
            format::ago(dt.timestamp())
        ),
        Err(_) => t,
    }
}

fn shell_quote(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=@,+%".contains(c)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Rebuilds an equivalent `docker run` command from inspect data, leaving out
/// settings inherited from the image.
pub fn docker_run_command(v: &Value, image: Option<&Value>) -> String {
    let cfg = &v["Config"];
    let host = &v["HostConfig"];
    let img_cfg = image.map(|i| &i["Config"]);
    let mut args: Vec<String> = vec!["docker run -d".into()];
    let name = s(&v["Name"]).trim_start_matches('/').to_string();
    if !name.is_empty() {
        args.push(format!("--name {}", shell_quote(&name)));
    }
    let restart = s(&host["RestartPolicy"]["Name"]);
    if !restart.is_empty() && restart != "no" {
        let max = host["RestartPolicy"]["MaximumRetryCount"].as_i64().unwrap_or(0);
        if restart == "on-failure" && max > 0 {
            args.push(format!("--restart on-failure:{max}"));
        } else {
            args.push(format!("--restart {restart}"));
        }
    }
    if host["AutoRemove"].as_bool() == Some(true) {
        args.push("--rm".into());
    }
    if let Some(ports) = host["PortBindings"].as_object() {
        let mut keys: Vec<&String> = ports.keys().collect();
        keys.sort();
        for key in keys {
            let container = key.trim_end_matches("/tcp");
            for b in ports[key].as_array().into_iter().flatten() {
                let ip = s(&b["HostIp"]);
                let port = s(&b["HostPort"]);
                let spec = match (ip.as_str(), port.as_str()) {
                    ("" | "0.0.0.0", "") => container.to_string(),
                    ("" | "0.0.0.0", p) => format!("{p}:{container}"),
                    (ip, p) => format!("{ip}:{p}:{container}"),
                };
                args.push(format!("-p {spec}"));
            }
        }
    }
    let binds = str_list(&host["Binds"]);
    for b in &binds {
        args.push(format!("-v {}", shell_quote(b)));
    }
    for m in v["Mounts"].as_array().into_iter().flatten() {
        if s(&m["Type"]) == "volume" {
            let dest = s(&m["Destination"]);
            if binds.iter().any(|b| b.contains(&format!(":{dest}"))) {
                continue;
            }
            let name = s(&m["Name"]);
            // Anonymous volumes (64-hex names) come from the image's VOLUME.
            if name.len() == 64 && name.chars().all(|c| c.is_ascii_hexdigit()) {
                continue;
            }
            args.push(format!("-v {}", shell_quote(&format!("{name}:{dest}"))));
        }
    }
    let image_env: Vec<String> = img_cfg.map(|c| str_list(&c["Env"])).unwrap_or_default();
    for e in str_list(&cfg["Env"]) {
        if !image_env.contains(&e) {
            args.push(format!("-e {}", shell_quote(&e)));
        }
    }
    let net = s(&host["NetworkMode"]);
    if !net.is_empty() && net != "default" && net != "bridge" {
        args.push(format!("--network {}", shell_quote(&net)));
    }
    let wd = s(&cfg["WorkingDir"]);
    if !wd.is_empty() && img_cfg.map(|c| s(&c["WorkingDir"])) != Some(wd.clone()) {
        args.push(format!("-w {}", shell_quote(&wd)));
    }
    let user = s(&cfg["User"]);
    if !user.is_empty() && img_cfg.map(|c| s(&c["User"])) != Some(user.clone()) {
        args.push(format!("-u {}", shell_quote(&user)));
    }
    if let Some(mem) = host["Memory"].as_i64().filter(|m| *m > 0) {
        args.push(format!("--memory {}m", mem / (1024 * 1024)));
    }
    if let Some(nano) = host["NanoCpus"].as_i64().filter(|n| *n > 0) {
        args.push(format!("--cpus {}", nano as f64 / 1e9));
    }
    if host["Privileged"].as_bool() == Some(true) {
        args.push("--privileged".into());
    }
    let ep = str_list(&cfg["Entrypoint"]);
    if !ep.is_empty() && img_cfg.map(|c| str_list(&c["Entrypoint"])) != Some(ep.clone()) {
        args.push(format!("--entrypoint {}", shell_quote(&ep.join(" "))));
    }
    args.push(shell_quote(&s(&cfg["Image"])));
    let cmd = str_list(&cfg["Cmd"]);
    if !cmd.is_empty() && img_cfg.map(|c| str_list(&c["Cmd"])) != Some(cmd.clone()) {
        args.push(cmd.iter().map(|c| shell_quote(c)).collect::<Vec<_>>().join(" "));
    }
    args.join(" \\\n  ")
}

impl AppView {
    pub fn render_overview_tab(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let d = self.detail.as_ref().unwrap();
        let Some(Ok(v)) = d.inspect.clone() else {
            return div()
                .p(px(20.))
                .text_color(rgb(TEXT_MUTED()))
                .child(match &d.inspect {
                    Some(Err(e)) => format!("Couldn't inspect container: {e}"),
                    _ => "Loading…".into(),
                })
                .into_any_element();
        };
        let image = d.image_inspect.clone();
        let reveal = d.reveal_env;
        let id = d.id.clone();
        let st = &v["State"];
        let cfg = &v["Config"];
        let host = &v["HostConfig"];

        // ---- State
        let status = s(&st["Status"]);
        let exit = st["ExitCode"].as_i64().unwrap_or(0);
        let oom = st["OOMKilled"].as_bool().unwrap_or(false);
        let restarts = v["RestartCount"].as_i64().unwrap_or(0);
        let health = s(&st["Health"]["Status"]);
        let mut state_card = card("STATUS")
            .child(field("State", {
                let mut t = status.clone();
                if status == "exited" {
                    t = format!("exited with code {exit}{}", if oom { " (out of memory)" } else { "" });
                }
                t
            }))
            .child(field("Started", time_field(&st["StartedAt"])))
            .when(status != "running", |d| d.child(field("Finished", time_field(&st["FinishedAt"]))))
            .child(field("Restarts", restarts.to_string()))
            .child(field("Created", time_field(&v["Created"])))
            .when(st["Pid"].as_i64().unwrap_or(0) > 0, |d| d.child(field("PID", s(&st["Pid"]))))
            .when(!s(&st["Error"]).is_empty(), |d| d.child(field("Error", s(&st["Error"]))));
        if !health.is_empty() {
            let (fg, bg) = match health.as_str() {
                "healthy" => (GREEN(), GREEN_BG()),
                "unhealthy" => (RED_FG(), RED_BG()),
                _ => (ORANGE(), ORANGE_BG()),
            };
            state_card = state_card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .py(px(4.))
                    .text_size(px(13.))
                    .child(div().w(px(130.)).text_color(rgb(TEXT_MUTED())).child("Health"))
                    .child(pill(health.clone(), fg, bg))
                    .child(
                        div()
                            .text_color(rgb(TEXT_MUTED()))
                            .child(format!("failing streak {}", st["Health"]["FailingStreak"].as_i64().unwrap_or(0))),
                    ),
            );
            for log in st["Health"]["Log"].as_array().into_iter().flatten().rev().take(3) {
                let code = log["ExitCode"].as_i64().unwrap_or(0);
                state_card = state_card.child(
                    div()
                        .ml(px(142.))
                        .mt(px(2.))
                        .p(px(6.))
                        .rounded(px(4.))
                        .bg(rgb(CODE_BG()))
                        .font_family(MONO())
                        .text_size(px(11.5))
                        .text_color(rgb(if code == 0 { TEXT_SECONDARY() } else { RED_FG() }))
                        .child(format!(
                            "[exit {code}] {}",
                            format::truncate(s(&log["Output"]).trim(), 200)
                        )),
                );
            }
        }

        // ---- Configuration
        let restart = {
            let n = s(&host["RestartPolicy"]["Name"]);
            if n.is_empty() { "no".to_string() } else { n }
        };
        let mut config_card = card("CONFIGURATION")
            .child(field("Image", s(&cfg["Image"])))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .py(px(4.))
                    .text_size(px(13.))
                    .child(div().w(px(130.)).flex_none().text_color(rgb(TEXT_MUTED())).child("Command"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(MONO())
                            .text_size(px(12.))
                            .child(format!("{} {}", s(&v["Path"]), s(&v["Args"])).trim().to_string()),
                    ),
            )
            .child(field("Restart policy", restart))
            .child(field("Working dir", {
                let w = s(&cfg["WorkingDir"]);
                if w.is_empty() { "/".into() } else { w }
            }))
            .child(field("User", {
                let u = s(&cfg["User"]);
                if u.is_empty() { "root (default)".into() } else { u }
            }))
            .child(field("Hostname", s(&cfg["Hostname"])))
            .child(field("Platform", s(&v["Platform"])));
        let mem = host["Memory"].as_i64().unwrap_or(0);
        let cpus = host["NanoCpus"].as_i64().unwrap_or(0);
        config_card = config_card.child(field(
            "Limits",
            format!(
                "{} memory · {} CPUs",
                if mem > 0 { format::bytes(mem as u64) } else { "unlimited".into() },
                if cpus > 0 { format!("{:.2}", cpus as f64 / 1e9) } else { "unlimited".into() }
            ),
        ));

        // ---- Networking
        let mut net_card = card("NETWORKING");
        if let Some(ports) = v["NetworkSettings"]["Ports"].as_object() {
            let mut list: Vec<String> = Vec::new();
            for (k, bindings) in ports {
                match bindings.as_array() {
                    Some(b) if !b.is_empty() => {
                        for b in b {
                            list.push(format!("{}:{} → {k}", s(&b["HostIp"]), s(&b["HostPort"])));
                        }
                    }
                    _ => list.push(format!("{k} (not published)")),
                }
            }
            list.sort();
            list.dedup();
            if !list.is_empty() {
                net_card = net_card.child(field("Ports", list.join("\n")));
            }
        }
        if let Some(nets) = v["NetworkSettings"]["Networks"].as_object() {
            for (name, n) in nets {
                let aliases = str_list(&n["Aliases"]).join(", ");
                net_card = net_card.child(field(
                    name,
                    format!(
                        "IP {} · gateway {}{}",
                        if s(&n["IPAddress"]).is_empty() { "-".into() } else { format!("{}/{}", s(&n["IPAddress"]), s(&n["IPPrefixLen"])) },
                        if s(&n["Gateway"]).is_empty() { "-".into() } else { s(&n["Gateway"]) },
                        if aliases.is_empty() { String::new() } else { format!(" · aliases {aliases}") }
                    ),
                ));
            }
        }

        // ---- Environment
        let env = str_list(&cfg["Env"]);
        let image_env: Vec<String> = image.as_ref().map(|i| str_list(&i["Config"]["Env"])).unwrap_or_default();
        let env_text = env.join("\n");
        let mut env_card = card(format!("ENVIRONMENT ({})", env.len())).child(
            div()
                .flex()
                .gap(px(8.))
                .mb(px(6.))
                .child(
                    secondary_button("env-reveal", if reveal { "Hide secrets" } else { "Reveal secrets" })
                        .h(px(26.))
                        .text_size(px(12.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(d) = this.detail.as_mut() {
                                d.reveal_env = !d.reveal_env;
                            }
                            cx.notify();
                        })),
                )
                .child(
                    secondary_button("env-copy", "Copy all")
                        .h(px(26.))
                        .text_size(px(12.))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_to_clipboard(env_text.clone(), "Environment", cx)
                        })),
                ),
        );
        for e in &env {
            let (k, val) = e.split_once('=').unwrap_or((e.as_str(), ""));
            let shown = if is_secret(k) && !reveal && !val.is_empty() {
                "•".repeat(val.len().min(12))
            } else {
                val.to_string()
            };
            let from_image = image_env.contains(e);
            env_card = env_card.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .py(px(3.))
                    .font_family(MONO())
                    .text_size(px(12.))
                    .child(
                        div()
                            .w(px(200.))
                            .flex_none()
                            .truncate()
                            .text_color(rgb(if from_image { TEXT_MUTED() } else { BETA_TEXT() }))
                            .child(k.to_string()),
                    )
                    .child(div().flex_1().min_w_0().text_color(rgb(TEXT_SECONDARY())).child(shown)),
            );
        }

        // ---- Labels
        let mut labels: Vec<(String, String)> = cfg["Labels"]
            .as_object()
            .map(|m| m.iter().map(|(k, v)| (k.clone(), s(v))).collect())
            .unwrap_or_default();
        labels.sort();
        let mut label_card = card(format!("LABELS ({})", labels.len()));
        for (k, val) in labels.iter().take(40) {
            label_card = label_card.child(
                div()
                    .flex()
                    .gap(px(10.))
                    .py(px(2.))
                    .font_family(MONO())
                    .text_size(px(11.5))
                    .child(div().w(px(280.)).flex_none().truncate().text_color(rgb(TEXT_MUTED())).child(k.clone()))
                    .child(div().flex_1().min_w_0().truncate().text_color(rgb(TEXT_SECONDARY())).child(val.clone())),
            );
        }

        let run_cmd = docker_run_command(&v, image.as_ref());
        let run_copy = run_cmd.clone();
        let project_dir = cfg["Labels"]["com.docker.compose.project.working_dir"].as_str().map(|s| s.to_string());

        div()
            .id("overview")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&d.overview_scroll)
            .flex()
            .flex_col()
            .gap(px(14.))
            .pb(px(20.))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(primary_button("ov-copy-run", "Copy docker run").on_click(cx.listener(
                        move |this, _, _, cx| this.copy_to_clipboard(run_copy.clone(), "docker run command", cx),
                    )))
                    .child(secondary_button("ov-rename", "Rename").on_click(cx.listener(move |this, _, window, cx| {
                        this.open_rename(id.clone(), window, cx)
                    })))
                    .when_some(project_dir, |d, dir| {
                        let dir2 = dir.clone();
                        d.child(secondary_button("ov-project", "Open compose folder").on_click(cx.listener(
                            move |_, _, _, _| {
                                crate::platform::open_path(std::path::Path::new(&dir2));
                            },
                        )))
                        .child(div().text_size(px(12.)).text_color(rgb(TEXT_MUTED())).child(dir))
                    }),
            )
            .child(div().flex().gap(px(14.)).child(state_card.flex_1().min_w_0()).child(config_card.flex_1().min_w_0()))
            .child(net_card)
            .child(env_card)
            .when(!labels.is_empty(), |d| d.child(label_card))
            .child(
                card("EQUIVALENT DOCKER RUN").child(
                    div()
                        .p(px(10.))
                        .rounded(px(4.))
                        .bg(rgb(CODE_BG()))
                        .font_family(MONO())
                        .text_size(px(12.))
                        .text_color(rgb(CODE_TEXT()))
                        .child(run_cmd),
                ),
            )
            .into_any_element()
    }

    pub fn render_processes_tab(&mut self, running: bool, cx: &mut Context<Self>) -> AnyElement {
        if !running {
            return empty_state(Icon::Activity, "Container is not running", "Processes appear here while the container runs.")
                .into_any_element();
        }
        let d = self.detail.as_ref().unwrap();
        let Some(top) = d.top.clone() else {
            return div().p(px(20.)).text_color(rgb(TEXT_MUTED())).child("Loading processes…").into_any_element();
        };
        let top = match top {
            Ok(t) => t,
            Err(e) => {
                return div().p(px(20.)).text_color(rgb(RED())).child(e).into_any_element();
            }
        };
        let weight = |t: &str| match t {
            "COMMAND" | "CMD" => 6.0,
            "USER" | "UID" => 1.2,
            "START" | "STIME" | "TIME" => 1.0,
            _ => 0.8,
        };
        let mut head = div()
            .h(px(32.))
            .flex_none()
            .flex()
            .items_center()
            .px(px(10.))
            .border_b_1()
            .border_color(rgb(TABLE_HEAD_LINE()))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM);
        for t in &top.titles {
            head = head.child(grow(div(), weight(t)).pr(px(8.)).child(t.clone()));
        }
        let mut body = div()
            .id("procs")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&d.top_scroll)
            .flex()
            .flex_col()
            .font_family(MONO())
            .text_size(px(12.));
        for (ix, p) in top.processes.iter().enumerate() {
            let mut row = div()
                .id(("proc", ix))
                .h(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .px(px(10.))
                .border_b_1()
                .border_color(rgb(TABLE_LINE()))
                .hover(|s| s.bg(rgb(ROW_HOVER())));
            for (i, cell) in p.iter().enumerate() {
                let t = top.titles.get(i).map(|s| s.as_str()).unwrap_or("");
                row = row.child(grow(div(), weight(t)).pr(px(8.)).child(div().truncate().child(SharedString::from(cell.clone()))));
            }
            body = body.child(row);
        }
        let count = top.processes.len();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .text_color(rgb(TEXT_MUTED()))
                    .child(format!("{count} processes · refreshes every 2 seconds"))
                    .child(div().flex_1())
                    .child(icon_button("procs-refresh", Icon::Refresh, 15., BLUE()).on_click(cx.listener(|this, _, _, cx| {
                        this.load_top();
                        cx.notify();
                    }))),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(TABLE_LINE()))
                    .child(head)
                    .child(body),
            )
            .into_any_element()
    }
}
