//! Moves containers, images, volumes and networks from one engine to another
//! (e.g. Docker Desktop → Colima). Data is copied engine-to-engine through the
//! API — `docker save` streamed into `docker load`, and volume contents as tar
//! archives — so nothing is re-downloaded and the source is left untouched.

use crate::app::Msg;
use crate::docker::http::url_encode as enc;
use crate::docker::Docker;
use crate::worker::{send, Tx};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct ImgItem {
    pub id: String,
    pub tags: Vec<String>,
    pub size: i64,
    pub used: bool,
    pub selected: bool,
}

#[derive(Clone, Debug)]
pub struct VolItem {
    pub name: String,
    pub size: i64,
    pub users: Vec<String>,
    pub selected: bool,
}

#[derive(Clone, Debug)]
pub struct CtItem {
    pub id: String,
    pub name: String,
    pub image: String,
    pub image_id: String,
    pub running: bool,
    pub volumes: Vec<String>,
    pub selected: bool,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub images: Vec<ImgItem>,
    pub volumes: Vec<VolItem>,
    pub containers: Vec<CtItem>,
    pub stop_source: bool,
    pub start_after: bool,
    pub switch_after: bool,
}

impl Plan {
    /// Effective selection: selected items plus whatever selected containers need.
    pub fn resolve(&self) -> (Vec<ImgItem>, Vec<VolItem>, Vec<CtItem>) {
        let cts: Vec<CtItem> = self.containers.iter().filter(|c| c.selected).cloned().collect();
        let need_imgs: HashSet<&str> = cts.iter().map(|c| c.image_id.as_str()).collect();
        let need_vols: HashSet<&str> = cts.iter().flat_map(|c| c.volumes.iter().map(|v| v.as_str())).collect();
        let imgs = self
            .images
            .iter()
            .filter(|i| i.selected || need_imgs.contains(i.id.as_str()))
            .cloned()
            .collect();
        let vols = self
            .volumes
            .iter()
            .filter(|v| v.selected || need_vols.contains(v.name.as_str()))
            .cloned()
            .collect();
        (imgs, vols, cts)
    }

    pub fn total_bytes(&self) -> i64 {
        let (i, v, _) = self.resolve();
        i.iter().map(|x| x.size.max(0)).sum::<i64>() + v.iter().map(|x| x.size.max(0)).sum::<i64>()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Pending,
    Working(String),
    Done(String),
    Skipped(String),
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct Row {
    pub group: &'static str,
    pub label: String,
    pub state: State,
}

pub enum MigEvent {
    Rows(Vec<Row>),
    Update(usize, State),
    Finished { moved: usize, skipped: usize, failed: usize },
}

fn emit(tx: &Tx, ev: MigEvent) {
    send(tx, Msg::Migrate(ev));
}

fn mb(bytes: u64) -> String {
    crate::format::size(bytes as i64)
}

fn names_of(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default()
}

/// Turns a source container's inspect data into a create request for the
/// target, plus any additional networks to connect afterwards.
pub fn create_request(inspect: &Value) -> (Value, Vec<(String, Value)>) {
    let mut body = inspect["Config"].clone();
    let id = inspect["Id"].as_str().unwrap_or("");
    let short = &id[..id.len().min(12)];
    if let Some(obj) = body.as_object_mut() {
        if obj.get("Hostname").and_then(|h| h.as_str()) == Some(short) {
            obj.remove("Hostname");
        }
        obj.remove("MacAddress");
    }
    body["HostConfig"] = inspect["HostConfig"].clone();

    // Volumes the image declares (anonymous volumes) aren't part of
    // HostConfig. Mount the copied volumes explicitly at their original
    // paths, otherwise the new container would get fresh, empty ones.
    let mut covered: HashSet<String> = names_of(&inspect["HostConfig"]["Binds"])
        .iter()
        .filter_map(|b| b.split(':').nth(1).map(|d| d.to_string()))
        .collect();
    if let Some(ms) = inspect["HostConfig"]["Mounts"].as_array() {
        covered.extend(ms.iter().filter_map(|m| m["Target"].as_str().map(|t| t.to_string())));
    }
    let extra_mounts: Vec<Value> = inspect["Mounts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["Type"] == "volume")
        .filter(|m| m["Destination"].as_str().is_some_and(|d| !covered.contains(d)))
        .filter_map(|m| {
            Some(json!({
                "Type": "volume",
                "Source": m["Name"].as_str()?,
                "Target": m["Destination"].as_str()?,
                "ReadOnly": !m["RW"].as_bool().unwrap_or(true),
            }))
        })
        .collect();
    if !extra_mounts.is_empty() {
        let mut mounts = body["HostConfig"]["Mounts"].as_array().cloned().unwrap_or_default();
        mounts.extend(extra_mounts);
        body["HostConfig"]["Mounts"] = json!(mounts);
    }

    let mode = inspect["HostConfig"]["NetworkMode"].as_str().unwrap_or("default").to_string();
    let builtin = |n: &str| matches!(n, "default" | "bridge" | "host" | "none") || n.starts_with("container:");
    let endpoint = |ep: &Value| -> Value {
        let aliases: Vec<String> = names_of(&ep["Aliases"])
            .into_iter()
            .filter(|a| a != short && a != id)
            .collect();
        let mut cfg = json!({});
        if !aliases.is_empty() {
            cfg["Aliases"] = json!(aliases);
        }
        if ep["IPAMConfig"].is_object() {
            cfg["IPAMConfig"] = ep["IPAMConfig"].clone();
        }
        cfg
    };
    let mut extra = Vec::new();
    if let Some(nets) = inspect["NetworkSettings"]["Networks"].as_object() {
        for (name, ep) in nets {
            if name == &mode {
                if !builtin(name) {
                    body["NetworkingConfig"] = json!({ "EndpointsConfig": { name.clone(): endpoint(ep) } });
                }
            } else if !builtin(name) {
                extra.push((name.clone(), endpoint(ep)));
            }
        }
    }
    (body, extra)
}

/// Picks an image that exists on the engine to back the helper containers
/// used for volume copies (never started), pulling busybox if there's none.
fn helper_image(docker: &Docker) -> Result<String> {
    let images = docker.images()?;
    if let Some(i) = images
        .iter()
        .filter(|i| i.repo_tags.as_ref().map(|t| !t.is_empty()).unwrap_or(false))
        .min_by_key(|i| i.size)
    {
        return Ok(i.repo_tags.as_ref().unwrap()[0].clone());
    }
    docker.pull_image("busybox:latest", |_| {})?;
    Ok("busybox:latest".into())
}

fn create_helper(docker: &Docker, image: &str, volume: &str, read_only: bool) -> Result<String> {
    let body = json!({
        "Image": image,
        "Entrypoint": ["true"],
        "Cmd": [],
        "Labels": { "dev.dockyard.migration-helper": "1" },
        "HostConfig": {
            "Mounts": [{ "Type": "volume", "Source": volume, "Target": "/dockyard-data", "ReadOnly": read_only }]
        }
    });
    let resp = docker.send_json("POST", "/containers/create", Some(&body))?;
    let v: Value = serde_json::from_slice(&resp)?;
    v["Id"].as_str().map(|s| s.to_string()).ok_or_else(|| anyhow!("no container id"))
}

fn remove_helper(docker: &Docker, id: &str) {
    // v=1 also drops anonymous volumes the helper image may have declared.
    let _ = docker.send_json("DELETE", &format!("/containers/{id}?force=1&v=1"), None);
}

fn copy_volume(
    source: &Docker,
    target: &Docker,
    name: &str,
    dst_name: &str,
    src_img: &str,
    dst_img: &str,
    progress: &mut dyn FnMut(u64),
) -> Result<u64> {
    let info = source.get_json(&format!("/volumes/{}", enc(name)))?;
    let mut create = json!({ "Name": dst_name, "Driver": "local" });
    if info["Labels"].is_object() {
        create["Labels"] = info["Labels"].clone();
    }
    if info["Driver"].as_str() == Some("local") && info["Options"].is_object() {
        create["DriverOpts"] = info["Options"].clone();
    }
    target.send_json("POST", "/volumes/create", Some(&create))?;
    let src_helper = create_helper(source, src_img, name, true)?;
    let dst_helper = match create_helper(target, dst_img, dst_name, false) {
        Ok(h) => h,
        Err(e) => {
            remove_helper(source, &src_helper);
            return Err(e);
        }
    };
    let mut copied = 0u64;
    let res = source.http().pipe_to(
        &format!("/containers/{src_helper}/archive?path=/dockyard-data"),
        target.http(),
        "PUT",
        &format!("/containers/{dst_helper}/archive?path=/"),
        "application/x-tar",
        |n| {
            copied = n;
            progress(n)
        },
    );
    remove_helper(source, &src_helper);
    remove_helper(target, &dst_helper);
    res.map(|_| copied)
}

fn copy_image(source: &Docker, target: &Docker, img: &ImgItem, platform: Option<&str>, progress: &mut dyn FnMut(u64)) -> Result<u64> {
    let names: Vec<String> = if img.tags.is_empty() { vec![img.id.clone()] } else { img.tags.clone() };
    let mut path = String::from("/images/get?");
    path.push_str(&names.iter().map(|n| format!("names={}", enc(n))).collect::<Vec<_>>().join("&"));
    if let Some(p) = platform {
        path.push_str(&format!("&platform={}", enc(&format!("{{\"os\":\"linux\",\"architecture\":\"{p}\"}}"))));
    }
    let mut copied = 0u64;
    let body = source.http().pipe_to(&path, target.http(), "POST", "/images/load?quiet=1", "application/x-tar", |n| {
        copied = n;
        progress(n)
    })?;
    for line in String::from_utf8_lossy(&body).lines() {
        if let Ok(v) = serde_json::from_str::<Value>(line) {
            if let Some(e) = v["error"].as_str() {
                bail!("{e}");
            }
        }
    }
    Ok(copied)
}

pub fn run(source: Docker, target: Docker, plan: Plan, cancel: Arc<AtomicBool>, tx: Tx) {
    let (imgs, vols, cts) = plan.resolve();

    // Networks used by the selected containers (user-defined only).
    let mut inspects: HashMap<String, Value> = HashMap::new();
    let mut nets: Vec<String> = Vec::new();
    for c in &cts {
        if let Ok(v) = source.get_json(&format!("/containers/{}/json", c.id)) {
            if let Some(n) = v["NetworkSettings"]["Networks"].as_object() {
                for name in n.keys() {
                    if !matches!(name.as_str(), "bridge" | "host" | "none") && !nets.contains(name) {
                        nets.push(name.clone());
                    }
                }
            }
            inspects.insert(c.id.clone(), v);
        }
    }

    let mut rows: Vec<Row> = Vec::new();
    let push = |rows: &mut Vec<Row>, group, label: String| {
        rows.push(Row { group, label, state: State::Pending });
        rows.len() - 1
    };
    let net_rows: Vec<usize> = nets.iter().map(|n| push(&mut rows, "Networks", n.clone())).collect();
    let img_rows: Vec<usize> = imgs
        .iter()
        .map(|i| push(&mut rows, "Images", if i.tags.is_empty() { i.id.chars().take(19).collect() } else { i.tags.join(", ") }))
        .collect();
    let running: Vec<&CtItem> = cts.iter().filter(|c| c.running).collect();
    let stop_row = (plan.stop_source && !running.is_empty())
        .then(|| push(&mut rows, "Prepare", format!("Stop {} running container(s) on the old engine", running.len())));
    let vol_rows: Vec<usize> = vols.iter().map(|v| push(&mut rows, "Volumes", v.name.clone())).collect();
    let ct_rows: Vec<usize> = cts.iter().map(|c| push(&mut rows, "Containers", c.name.clone())).collect();
    let start_row = (plan.start_after && !running.is_empty())
        .then(|| push(&mut rows, "Finish", format!("Start {} container(s) on the new engine", running.len())));
    emit(&tx, MigEvent::Rows(rows.clone()));

    let mut moved = 0;
    let mut skipped = 0;
    let mut failed = 0;
    let mut set = |ix: usize, st: State| {
        match &st {
            State::Done(_) => moved += 1,
            State::Skipped(_) => skipped += 1,
            State::Failed(_) => failed += 1,
            _ => {}
        }
        emit(&tx, MigEvent::Update(ix, st));
    };
    let cancelled = || cancel.load(Ordering::SeqCst);

    // What already exists on the target.
    let t_nets: HashSet<String> = target
        .networks()
        .map(|n| n.into_iter().map(|n| n.name).collect())
        .unwrap_or_default();
    let t_imgs: Vec<crate::docker::ImageSummary> = target.images().unwrap_or_default();
    let t_tags: HashSet<String> = t_imgs.iter().flat_map(|i| i.repo_tags.clone().unwrap_or_default()).collect();
    let t_vols: HashSet<String> = target
        .volumes()
        .map(|v| v.into_iter().map(|v| v.name).collect())
        .unwrap_or_default();
    let t_cts: HashSet<String> = target
        .containers()
        .map(|c| c.into_iter().map(|c| c.name()).collect())
        .unwrap_or_default();

    // 1. Networks
    for (i, name) in nets.iter().enumerate() {
        if cancelled() {
            break;
        }
        let ix = net_rows[i];
        if t_nets.contains(name) {
            set(ix, State::Skipped("already exists".into()));
            continue;
        }
        set(ix, State::Working("creating".into()));
        let res = source.get_json(&format!("/networks/{}", enc(name))).and_then(|n| {
            let mut body = json!({
                "Name": name,
                "Driver": if n["Driver"].as_str() == Some("bridge") { "bridge" } else { n["Driver"].as_str().unwrap_or("bridge") },
                "Internal": n["Internal"].as_bool().unwrap_or(false),
                "Attachable": n["Attachable"].as_bool().unwrap_or(false),
            });
            if n["Labels"].is_object() {
                body["Labels"] = n["Labels"].clone();
            }
            target.send_json("POST", "/networks/create", Some(&body))
        });
        set(ix, match res {
            Ok(_) => State::Done("created".into()),
            Err(e) => State::Failed(e.to_string()),
        });
    }

    // 2. Images (streamed save → load, no re-download)
    let platform = source.info().ok().map(|i| match i.architecture.as_str() {
        "aarch64" | "arm64" => "arm64".to_string(),
        "x86_64" | "amd64" => "amd64".to_string(),
        other => other.to_string(),
    });
    let api_ok = source
        .version()
        .map(|v| crate::updater::parse_version(&v.api_version) >= (1, 48, 0))
        .unwrap_or(false);
    for (i, img) in imgs.iter().enumerate() {
        if cancelled() {
            break;
        }
        let ix = img_rows[i];
        if !img.tags.is_empty() && img.tags.iter().all(|t| t_tags.contains(t)) {
            set(ix, State::Skipped("already on the new engine".into()));
            continue;
        }
        set(ix, State::Working("starting…".into()));
        let txp = tx.clone();
        let total = img.size.max(0) as u64;
        let mut last = 0u64;
        let mut progress = move |n: u64| {
            if n - last > 4 * 1024 * 1024 {
                last = n;
                let pct = if total > 0 { format!(" ({:.0}%)", (n as f64 / total as f64 * 100.0).min(99.0)) } else { String::new() };
                emit(&txp, MigEvent::Update(ix, State::Working(format!("{} copied{pct}", mb(n)))));
            }
        };
        let res = copy_image(&source, &target, img, if api_ok { platform.as_deref() } else { None }, &mut progress)
            .or_else(|e| {
                // Older engines (or odd stores) may reject the platform filter.
                if api_ok && platform.is_some() {
                    copy_image(&source, &target, img, None, &mut |_| {})
                } else {
                    Err(e)
                }
            });
        set(ix, match res {
            Ok(n) => State::Done(mb(n)),
            Err(e) => State::Failed(e.to_string()),
        });
    }

    // 3. Stop running containers on the source for a consistent copy.
    if let Some(ix) = stop_row {
        if !cancelled() {
            set(ix, State::Working("stopping".into()));
            let mut errs = Vec::new();
            for c in &running {
                if let Err(e) = source.container_action(&c.id, crate::docker::ContainerAction::Stop) {
                    errs.push(format!("{}: {e}", c.name));
                }
            }
            set(ix, if errs.is_empty() { State::Done("stopped".into()) } else { State::Failed(errs.join("; ")) });
        }
    }

    // 4. Volumes (tar archive streamed between helper containers)
    if !vols.is_empty() && !cancelled() {
        let helpers = helper_image(&source).and_then(|s| helper_image(&target).map(|t| (s, t)));
        for (i, vol) in vols.iter().enumerate() {
            if cancelled() {
                break;
            }
            let ix = vol_rows[i];
            if t_vols.contains(&vol.name) {
                set(ix, State::Skipped("a volume with this name exists — left untouched".into()));
                continue;
            }
            let (src_img, dst_img) = match &helpers {
                Ok(h) => h.clone(),
                Err(e) => {
                    set(ix, State::Failed(format!("no helper image: {e}")));
                    continue;
                }
            };
            set(ix, State::Working("copying…".into()));
            let txp = tx.clone();
            let mut last = 0u64;
            let mut progress = move |n: u64| {
                if n - last > 4 * 1024 * 1024 {
                    last = n;
                    emit(&txp, MigEvent::Update(ix, State::Working(format!("{} copied", mb(n)))));
                }
            };
            set(ix, match copy_volume(&source, &target, &vol.name, &vol.name, &src_img, &dst_img, &mut progress) {
                Ok(n) => State::Done(mb(n)),
                Err(e) => State::Failed(e.to_string()),
            });
        }
    }

    // 5. Containers (recreated with the same name, config and labels)
    let mut created: Vec<(String, String)> = Vec::new();
    for (i, c) in cts.iter().enumerate() {
        if cancelled() {
            break;
        }
        let ix = ct_rows[i];
        if t_cts.contains(&c.name) {
            set(ix, State::Skipped("a container with this name exists".into()));
            continue;
        }
        let Some(inspect) = inspects.get(&c.id) else {
            set(ix, State::Failed("couldn't read its configuration".into()));
            continue;
        };
        set(ix, State::Working("creating".into()));
        let (body, extra) = create_request(inspect);
        let res = target
            .send_json("POST", &format!("/containers/create?name={}", enc(&c.name)), Some(&body))
            .and_then(|r| {
                let v: Value = serde_json::from_slice(&r)?;
                let id = v["Id"].as_str().unwrap_or("").to_string();
                for (net, ep) in &extra {
                    target.send_json(
                        "POST",
                        &format!("/networks/{}/connect", enc(net)),
                        Some(&json!({ "Container": id, "EndpointConfig": ep })),
                    )?;
                }
                Ok(id)
            });
        match res {
            Ok(id) => {
                if c.running {
                    created.push((id, c.name.clone()));
                }
                set(ix, State::Done("created".into()));
            }
            Err(e) => set(ix, State::Failed(e.to_string())),
        }
    }

    // 6. Start what was running before.
    if let Some(ix) = start_row {
        if !cancelled() {
            set(ix, State::Working("starting".into()));
            let mut errs = Vec::new();
            for (id, name) in &created {
                if let Err(e) = target.container_action(id, crate::docker::ContainerAction::Start) {
                    errs.push(format!("{name}: {e}"));
                }
            }
            set(ix, if errs.is_empty() { State::Done(format!("{} started", created.len())) } else { State::Failed(errs.join("; ")) });
        }
    }
    emit(&tx, MigEvent::Finished { moved, skipped, failed });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exercises the real copy paths against the local engine (source and
    /// target are the same engine). Run with: cargo test -- --ignored live
    #[test]
    #[ignore]
    fn live_copy_on_local_engine() {
        let docker = Docker::detect();
        docker.ping().expect("engine reachable");
        let helper = helper_image(&docker).expect("helper image");

        // Volume: src (prepared by the test script) -> dst
        let n = copy_volume(&docker, &docker, "dockyard-mt-src", "dockyard-mt-dst", &helper, &helper, &mut |_| {})
            .expect("volume copy");
        assert!(n > 0, "copied bytes");

        // Image: save streamed straight into load.
        let img = docker.images().unwrap().into_iter().filter(|i| i.repo_tags.as_ref().is_some_and(|t| !t.is_empty())).min_by_key(|i| i.size).unwrap();
        let item = ImgItem { id: img.id.clone(), tags: img.repo_tags.clone().unwrap(), size: img.size, used: false, selected: true };
        let platform = match docker.info().unwrap().architecture.as_str() {
            "aarch64" => "arm64",
            _ => "amd64",
        };
        let bytes = copy_image(&docker, &docker, &item, Some(platform), &mut |_| {}).expect("image copy");
        assert!(bytes > 1_000_000, "image bytes {bytes}");

        // Container: recreate (not start) from a real container's inspect.
        let c = docker.containers().unwrap().into_iter().find(|c| c.is_running()).expect("a running container");
        let inspect = docker.get_json(&format!("/containers/{}/json", c.id)).unwrap();
        let (body, _) = create_request(&inspect);
        let resp = docker.send_json("POST", "/containers/create?name=dockyard-mt-ct", Some(&body)).expect("create");
        let v: Value = serde_json::from_slice(&resp).unwrap();
        let id = v["Id"].as_str().unwrap().to_string();
        let created = docker.get_json(&format!("/containers/{id}/json")).unwrap();
        assert_eq!(created["Config"]["Image"], inspect["Config"]["Image"]);
        assert_eq!(created["HostConfig"]["PortBindings"], inspect["HostConfig"]["PortBindings"]);
        assert_eq!(created["Config"]["Env"], inspect["Config"]["Env"]);
        docker.send_json("DELETE", &format!("/containers/{id}?force=1&v=1"), None).unwrap();
        eprintln!("LIVE OK: volume {n} bytes, image {} ({bytes} bytes), container {}", item.tags[0], c.name());
    }

    #[test]
    fn builds_create_request_from_inspect() {
        let inspect = json!({
            "Id": "abcdef1234567890",
            "Config": { "Image": "redis:7", "Hostname": "abcdef123456", "Env": ["A=1"], "MacAddress": "02:42" },
            "HostConfig": { "NetworkMode": "app_default", "PortBindings": { "6379/tcp": [{ "HostPort": "6379" }] }, "Binds": ["/host/conf:/etc/redis:ro"] },
            "Mounts": [
                { "Type": "volume", "Name": "0123abcd", "Destination": "/data", "RW": true },
                { "Type": "bind", "Source": "/host/conf", "Destination": "/etc/redis", "RW": false }
            ],
            "NetworkSettings": { "Networks": {
                "app_default": { "Aliases": ["redis", "abcdef123456"], "IPAMConfig": null },
                "other": { "Aliases": ["cache"] },
                "bridge": {}
            } }
        });
        let (body, extra) = create_request(&inspect);
        assert!(body.get("Hostname").is_none());
        assert!(body.get("MacAddress").is_none());
        assert_eq!(body["HostConfig"]["PortBindings"]["6379/tcp"][0]["HostPort"], "6379");
        assert_eq!(body["NetworkingConfig"]["EndpointsConfig"]["app_default"]["Aliases"], json!(["redis"]));
        assert_eq!(body["HostConfig"]["Mounts"], json!([{ "Type": "volume", "Source": "0123abcd", "Target": "/data", "ReadOnly": false }]));
        assert_eq!(extra.len(), 1);
        assert_eq!(extra[0].0, "other");
    }
}
