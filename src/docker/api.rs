//! Typed Docker Engine API calls. Everything here is blocking and meant to be
//! run on background threads.

use super::conn::Endpoint;
use super::http::{url_encode, CancelToken, Demuxer, Http, LineSplitter};
use super::models::*;
use anyhow::{anyhow, bail, Result};
use serde::de::DeserializeOwned;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Docker {
    http: Http,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerAction {
    Start,
    Stop,
    Restart,
    Pause,
    Unpause,
    Kill,
}

impl ContainerAction {
    fn path(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Restart => "restart",
            Self::Pause => "pause",
            Self::Unpause => "unpause",
            Self::Kill => "kill",
        }
    }

}

/// Options for running a new container from an image.
#[derive(Clone, Debug, Default)]
pub struct RunOptions {
    pub image: String,
    pub name: String,
    /// "host:container[/proto]" entries.
    pub ports: Vec<String>,
    /// "KEY=VALUE" entries.
    pub env: Vec<String>,
    /// "host_path_or_volume:container_path" entries.
    pub volumes: Vec<String>,
}

const SHORT: Option<Duration> = Some(Duration::from_secs(30));
const LONG: Option<Duration> = Some(Duration::from_secs(300));

impl Docker {
    /// Locates the engine: $DOCKER_HOST, then the platform's usual places
    /// (Docker Desktop, Colima, OrbStack, Rancher Desktop, Podman, rootless).
    pub fn detect() -> Self {
        let candidates = Self::candidates();
        let endpoint = candidates
            .iter()
            .find(|e| e.exists())
            .cloned()
            .unwrap_or_else(|| candidates[0].clone());
        Self {
            http: Http::new(endpoint),
        }
    }

    fn candidates() -> Vec<Endpoint> {
        let mut out = Vec::new();
        if let Ok(host) = std::env::var("DOCKER_HOST") {
            if let Some(e) = Endpoint::from_docker_host(&host) {
                out.push(e);
            }
        }
        #[cfg(windows)]
        {
            out.push(Endpoint::Pipe(r"\\.\pipe\docker_engine".into()));
            out.push(Endpoint::Pipe(r"\\.\pipe\dockerDesktopLinuxEngine".into()));
            out.push(Endpoint::Pipe(r"\\.\pipe\podman-machine-default".into()));
        }
        #[cfg(not(windows))]
        {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            if let Some(home) = &home {
                out.push(Endpoint::Unix(home.join(".docker/run/docker.sock")));
                out.push(Endpoint::Unix(home.join(".docker/desktop/docker.sock")));
            }
            out.push(Endpoint::Unix(PathBuf::from("/var/run/docker.sock")));
            if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) {
                out.push(Endpoint::Unix(dir.join("docker.sock")));
                out.push(Endpoint::Unix(dir.join("podman/podman.sock")));
            }
            if let Some(home) = &home {
                out.push(Endpoint::Unix(home.join(".colima/default/docker.sock")));
                out.push(Endpoint::Unix(home.join(".colima/docker.sock")));
                out.push(Endpoint::Unix(home.join(".orbstack/run/docker.sock")));
                out.push(Endpoint::Unix(home.join(".rd/docker.sock")));
                out.push(Endpoint::Unix(home.join(".local/share/containers/podman/machine/podman.sock")));
            }
        }
        if out.is_empty() {
            out.push(Endpoint::Tcp("127.0.0.1:2375".into()));
        }
        out
    }

    pub fn with_endpoint(endpoint: Endpoint) -> Self {
        Self {
            http: Http::new(endpoint),
        }
    }

    pub fn endpoint(&self) -> &Endpoint {
        &self.http.endpoint
    }

    pub fn http(&self) -> &Http {
        &self.http
    }

    /// GET returning raw JSON.
    pub fn get_json(&self, path: &str) -> Result<serde_json::Value> {
        self.get(path)
    }

    /// Any request with a JSON body; returns the response body.
    pub fn send_json(&self, method: &str, path: &str, body: Option<&serde_json::Value>) -> Result<Vec<u8>> {
        let bytes = body.map(|b| b.to_string().into_bytes());
        self.call(method, path, bytes.as_deref())
    }

    pub fn socket_path(&self) -> String {
        self.http.endpoint.display()
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let resp = self.http.request("GET", path, None, SHORT)?;
        if !resp.ok() {
            bail!(resp.error_message());
        }
        Ok(serde_json::from_slice(&resp.body)?)
    }

    fn call(&self, method: &str, path: &str, body: Option<&[u8]>) -> Result<Vec<u8>> {
        let resp = self.http.request(method, path, body, LONG)?;
        // 304 = "already started/stopped": treat as success.
        if !resp.ok() && resp.status != 304 {
            bail!(resp.error_message());
        }
        Ok(resp.body)
    }

    pub fn ping(&self) -> Result<()> {
        let resp = self
            .http
            .request("GET", "/_ping", None, Some(Duration::from_secs(3)))?;
        if resp.ok() {
            Ok(())
        } else {
            Err(anyhow!(resp.error_message()))
        }
    }

    pub fn version(&self) -> Result<Version> {
        self.get("/version")
    }

    pub fn info(&self) -> Result<Info> {
        self.get("/info")
    }

    pub fn containers(&self) -> Result<Vec<ContainerSummary>> {
        self.get("/containers/json?all=1")
    }

    pub fn images(&self) -> Result<Vec<ImageSummary>> {
        self.get("/images/json")
    }

    pub fn volumes(&self) -> Result<Vec<Volume>> {
        let list: VolumeList = self.get("/volumes")?;
        Ok(list.volumes.unwrap_or_default())
    }

    pub fn disk_usage(&self) -> Result<DiskUsage> {
        let resp = self.http.request("GET", "/system/df", None, LONG)?;
        if !resp.ok() {
            bail!(resp.error_message());
        }
        Ok(serde_json::from_slice(&resp.body)?)
    }

    pub fn container_action(&self, id: &str, action: ContainerAction) -> Result<()> {
        self.call("POST", &format!("/containers/{id}/{}", action.path()), None)?;
        Ok(())
    }

    pub fn remove_container(&self, id: &str) -> Result<()> {
        self.call("DELETE", &format!("/containers/{id}?force=1&v=0"), None)?;
        Ok(())
    }

    pub fn remove_image(&self, id: &str, force: bool) -> Result<()> {
        let id = url_encode(id);
        self.call(
            "DELETE",
            &format!("/images/{id}?force={}", if force { 1 } else { 0 }),
            None,
        )?;
        Ok(())
    }

    pub fn remove_volume(&self, name: &str) -> Result<()> {
        self.call("DELETE", &format!("/volumes/{}", url_encode(name)), None)?;
        Ok(())
    }

    pub fn create_volume(&self, name: &str) -> Result<()> {
        let body = serde_json::json!({ "Name": name }).to_string();
        self.call("POST", "/volumes/create", Some(body.as_bytes()))?;
        Ok(())
    }

    pub fn inspect_container(&self, id: &str) -> Result<serde_json::Value> {
        self.get(&format!("/containers/{id}/json"))
    }

    pub fn inspect_image(&self, id: &str) -> Result<serde_json::Value> {
        self.get(&format!("/images/{}/json", url_encode(id)))
    }

    pub fn image_history(&self, id: &str) -> Result<Vec<HistoryItem>> {
        self.get(&format!("/images/{}/history", url_encode(id)))
    }

    pub fn search_hub(&self, term: &str) -> Result<Vec<HubSearchResult>> {
        self.get(&format!("/images/search?term={}&limit=50", url_encode(term)))
    }

    pub fn networks(&self) -> Result<Vec<Network>> {
        self.get("/networks")
    }

    pub fn remove_network(&self, id: &str) -> Result<()> {
        self.call("DELETE", &format!("/networks/{}", url_encode(id)), None)?;
        Ok(())
    }

    pub fn create_network(&self, name: &str, driver: &str) -> Result<()> {
        let body = serde_json::json!({ "Name": name, "Driver": driver, "Attachable": true }).to_string();
        self.call("POST", "/networks/create", Some(body.as_bytes()))?;
        Ok(())
    }

    pub fn container_top(&self, id: &str) -> Result<TopResult> {
        // `ps aux` columns where available; fall back to the default format.
        self.get(&format!("/containers/{id}/top?ps_args=aux"))
            .or_else(|_| self.get(&format!("/containers/{id}/top")))
    }

    pub fn rename_container(&self, id: &str, name: &str) -> Result<()> {
        self.call("POST", &format!("/containers/{id}/rename?name={}", url_encode(name)), None)?;
        Ok(())
    }

    /// Asks the registry (through the engine) for the current digest of a tag.
    pub fn registry_digest(&self, reference: &str) -> Result<String> {
        let v: serde_json::Value = self.get(&format!("/distribution/{}/json", url_encode(reference)))?;
        v["Descriptor"]["digest"]
            .as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| anyhow!("no digest in registry response"))
    }

    /// Starts an interactive TTY exec session. Returns (exec id, raw stream).
    pub fn exec_tty(&self, id: &str) -> Result<(String, super::conn::Conn)> {
        #[derive(serde::Deserialize)]
        struct Created {
            #[serde(rename = "Id")]
            id: String,
        }
        let shell = "if command -v bash >/dev/null 2>&1; then exec bash; elif command -v ash >/dev/null 2>&1; then exec ash; else exec sh; fi";
        let body = serde_json::json!({
            "AttachStdin": true,
            "AttachStdout": true,
            "AttachStderr": true,
            "Tty": true,
            // Don't set COLUMNS/LINES: BusyBox lets them override the real
            // window size, which breaks resizing.
            "Env": ["TERM=xterm-256color"],
            "Cmd": ["sh", "-c", shell],
        })
        .to_string();
        let created: Created = serde_json::from_slice(&self.call(
            "POST",
            &format!("/containers/{id}/exec"),
            Some(body.as_bytes()),
        )?)?;
        let start = serde_json::json!({ "Detach": false, "Tty": true }).to_string();
        let stream = self
            .http
            .upgrade(&format!("/exec/{}/start", created.id), start.as_bytes())?;
        Ok((created.id, stream))
    }

    pub fn resize_exec(&self, exec_id: &str, cols: u16, rows: u16) -> Result<()> {
        self.call("POST", &format!("/exec/{exec_id}/resize?h={rows}&w={cols}"), None)?;
        Ok(())
    }

    pub fn prune(&self, what: &str) -> Result<u64> {
        #[derive(serde::Deserialize, Default)]
        #[serde(default)]
        struct Pruned {
            #[serde(rename = "SpaceReclaimed")]
            space_reclaimed: u64,
        }
        let path = match what {
            "images" => "/images/prune?filters=%7B%22dangling%22%3A%5B%22true%22%5D%7D",
            "images-unused" => "/images/prune?filters=%7B%22dangling%22%3A%5B%22false%22%5D%7D",
            "volumes-all" => "/volumes/prune?filters=%7B%22all%22%3A%5B%22true%22%5D%7D",
            "containers" => "/containers/prune",
            "volumes" => "/volumes/prune",
            "build" => "/build/prune",
            "networks" => "/networks/prune",
            other => bail!("unknown prune target {other}"),
        };
        let body = self.call("POST", path, None)?;
        Ok(serde_json::from_slice::<Pruned>(&body)
            .unwrap_or_default()
            .space_reclaimed)
    }

    /// Pulls an image, reporting human readable progress lines.
    pub fn pull_image(&self, image: &str, mut progress: impl FnMut(String)) -> Result<()> {
        let (from, tag) = split_image_ref(image);
        let path = format!(
            "/images/create?fromImage={}&tag={}",
            url_encode(&from),
            url_encode(&tag)
        );
        let mut splitter = LineSplitter::default();
        let mut error: Option<String> = None;
        let cancel = CancelToken::new();
        self.http.stream("POST", &path, None, &cancel, |chunk| {
            splitter.push(chunk, |line| {
                if let Ok(v) = serde_json::from_slice::<serde_json::Value>(line) {
                    if let Some(e) = v.get("error").and_then(|e| e.as_str()) {
                        error = Some(e.to_string());
                    }
                    let status = v.get("status").and_then(|s| s.as_str()).unwrap_or("");
                    let id = v.get("id").and_then(|s| s.as_str()).unwrap_or("");
                    let prog = v.get("progress").and_then(|s| s.as_str()).unwrap_or("");
                    let line = [id, status, prog]
                        .iter()
                        .filter(|s| !s.is_empty())
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("  ");
                    if !line.is_empty() {
                        progress(line);
                    }
                }
            });
            true
        })?;
        match error {
            Some(e) => Err(anyhow!(e)),
            None => Ok(()),
        }
    }

    pub fn run_container(&self, opts: &RunOptions) -> Result<String> {
        let mut exposed = serde_json::Map::new();
        let mut bindings = serde_json::Map::new();
        for p in &opts.ports {
            let p = p.trim();
            if p.is_empty() {
                continue;
            }
            let (host, container) = match p.split_once(':') {
                Some((h, c)) => (h.trim().to_string(), c.trim().to_string()),
                None => (p.to_string(), p.to_string()),
            };
            let key = if container.contains('/') {
                container
            } else {
                format!("{container}/tcp")
            };
            exposed.insert(key.clone(), serde_json::json!({}));
            bindings.insert(key, serde_json::json!([{ "HostPort": host }]));
        }
        let env: Vec<&str> = opts
            .env
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let binds: Vec<&str> = opts
            .volumes
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let body = serde_json::json!({
            "Image": opts.image,
            "Env": env,
            "ExposedPorts": exposed,
            "HostConfig": { "PortBindings": bindings, "Binds": binds },
        })
        .to_string();
        let mut path = "/containers/create".to_string();
        if !opts.name.trim().is_empty() {
            path.push_str(&format!("?name={}", url_encode(opts.name.trim())));
        }
        let resp = self.http.request("POST", &path, Some(body.as_bytes()), LONG)?;
        if resp.status == 404 {
            // Image not present locally: pull it, then retry once.
            self.pull_image(&opts.image, |_| {})?;
            return self.run_container_created(&path, &body);
        }
        if !resp.ok() {
            bail!(resp.error_message());
        }
        self.start_created(&resp.body)
    }

    fn run_container_created(&self, path: &str, body: &str) -> Result<String> {
        let resp = self.http.request("POST", path, Some(body.as_bytes()), LONG)?;
        if !resp.ok() {
            bail!(resp.error_message());
        }
        self.start_created(&resp.body)
    }

    fn start_created(&self, body: &[u8]) -> Result<String> {
        #[derive(serde::Deserialize)]
        struct Created {
            #[serde(rename = "Id")]
            id: String,
        }
        let created: Created = serde_json::from_slice(body)?;
        self.container_action(&created.id, ContainerAction::Start)?;
        Ok(created.id)
    }

    /// Runs a non-interactive command in a container and returns its combined
    /// output and exit code.
    pub fn exec(&self, id: &str, cmd: &[&str]) -> Result<(String, i64)> {
        #[derive(serde::Deserialize)]
        struct Created {
            #[serde(rename = "Id")]
            id: String,
        }
        #[derive(serde::Deserialize, Default)]
        #[serde(default)]
        struct ExecInfo {
            #[serde(rename = "ExitCode")]
            exit_code: Option<i64>,
        }
        let body = serde_json::json!({
            "AttachStdout": true,
            "AttachStderr": true,
            "Tty": false,
            "Cmd": cmd,
        })
        .to_string();
        let created: Created = serde_json::from_slice(&self.call(
            "POST",
            &format!("/containers/{id}/exec"),
            Some(body.as_bytes()),
        )?)?;
        let start = serde_json::json!({ "Detach": false, "Tty": false }).to_string();
        let raw = self.call(
            "POST",
            &format!("/exec/{}/start", created.id),
            Some(start.as_bytes()),
        )?;
        let mut out = Vec::new();
        Demuxer::default().push(&raw, |_, payload| out.extend_from_slice(payload));
        let info: ExecInfo = self
            .get(&format!("/exec/{}/json", created.id))
            .unwrap_or_default();
        Ok((
            String::from_utf8_lossy(&out).to_string(),
            info.exit_code.unwrap_or(0),
        ))
    }

    /// Streams engine events until the connection drops or is cancelled.
    /// Streams engine events (replaying the last `history_secs` first) until
    /// the connection drops or is cancelled.
    pub fn stream_events(
        &self,
        cancel: &CancelToken,
        history_secs: i64,
        mut on_event: impl FnMut(Event),
    ) -> Result<()> {
        let filters = r#"{"type":["container","image","volume","network"]}"#;
        let since = chrono::Utc::now().timestamp() - history_secs;
        let path = format!("/events?since={since}&filters={}", url_encode(filters));
        let mut splitter = LineSplitter::default();
        self.http.stream("GET", &path, None, cancel, |chunk| {
            splitter.push(chunk, |line| {
                if let Ok(ev) = serde_json::from_slice::<Event>(line) {
                    on_event(ev);
                }
            });
            true
        })
    }

    /// Streams live stats (about one sample per second).
    pub fn stream_stats(
        &self,
        id: &str,
        cancel: &CancelToken,
        mut on_sample: impl FnMut(StatSample),
    ) -> Result<()> {
        let path = format!("/containers/{id}/stats?stream=1");
        let mut splitter = LineSplitter::default();
        self.http.stream("GET", &path, None, cancel, |chunk| {
            splitter.push(chunk, |line| {
                if let Ok(raw) = serde_json::from_slice::<RawStats>(line) {
                    if let Some(s) = raw.sample() {
                        on_sample(s);
                    }
                }
            });
            true
        })
    }

    /// Streams container logs as lines. `tty` controls framing.
    pub fn stream_logs(
        &self,
        id: &str,
        tty: bool,
        tail: usize,
        cancel: &CancelToken,
        mut on_lines: impl FnMut(Vec<String>),
    ) -> Result<()> {
        let path =
            format!("/containers/{id}/logs?follow=1&stdout=1&stderr=1&tail={tail}&timestamps=1");
        let mut demux = Demuxer::default();
        let mut partial = String::new();
        self.http.stream("GET", &path, None, cancel, |chunk| {
            let mut text = String::new();
            if tty {
                text.push_str(&String::from_utf8_lossy(chunk));
            } else {
                demux.push(chunk, |_, payload| {
                    text.push_str(&String::from_utf8_lossy(payload))
                });
            }
            if text.is_empty() {
                return true;
            }
            partial.push_str(&text);
            let mut lines = Vec::new();
            while let Some(pos) = partial.find('\n') {
                let line: String = partial.drain(..=pos).collect();
                lines.push(line.trim_end_matches(['\n', '\r']).to_string());
            }
            if !lines.is_empty() {
                on_lines(lines);
            }
            true
        })?;
        if !partial.is_empty() {
            on_lines(vec![partial.trim_end_matches(['\n', '\r']).to_string()]);
        }
        Ok(())
    }
}

/// Splits "repo:tag" handling registry ports ("localhost:5000/img").
pub fn split_image_ref(image: &str) -> (String, String) {
    let image = image.trim();
    if let Some((repo, digest)) = image.split_once('@') {
        return (format!("{repo}@{digest}"), String::new());
    }
    match image.rsplit_once(':') {
        Some((repo, tag)) if !tag.contains('/') => (repo.to_string(), tag.to_string()),
        _ => (image.to_string(), "latest".to_string()),
    }
}

/// Removes trailing newline / carriage returns and ANSI escape sequences.
pub fn clean_log_line(line: &str) -> String {
    let line = line.trim_end_matches(['\n', '\r']);
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                // CSI: parameters then a final byte in @..~
                for c2 in chars.by_ref() {
                    if ('@'..='~').contains(&c2) {
                        break;
                    }
                }
            } else if chars.peek() == Some(&']') {
                // OSC: until BEL or ST
                chars.next();
                while let Some(c2) = chars.next() {
                    if c2 == '\u{7}' {
                        break;
                    }
                    if c2 == '\u{1b}' {
                        chars.next();
                        break;
                    }
                }
            } else {
                chars.next();
            }
        } else if c == '\t' {
            out.push_str("    ");
        } else if c == '\r' || (c.is_control() && c != ' ') {
            continue;
        } else {
            out.push(c);
        }
    }
    out
}
