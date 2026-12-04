//! Container engines Dockyard can connect to, and how to install, start and
//! stop each one on this platform.

use crate::docker::conn::Endpoint;
use crate::docker::Docker;
use crate::platform::{find_executable, home_dir};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    DockerDesktop,
    Colima,
    OrbStack,
    Rancher,
    Podman,
    Native,
    Custom,
}

#[derive(Clone, Debug)]
pub struct Spec {
    pub kind: Kind,
    pub name: &'static str,
    pub blurb: &'static str,
    pub endpoint: Endpoint,
    /// Name of the docker CLI context this engine registers, if any.
    pub cli_context: Option<&'static str>,
    pub install: Option<Vec<String>>,
    pub start: Option<Vec<String>>,
    pub stop: Option<Vec<String>>,
    pub restart: Option<Vec<String>>,
    pub website: &'static str,
}

#[derive(Clone, Debug, Default)]
pub struct Probe {
    pub installed: bool,
    pub running: bool,
    pub version: String,
    pub containers: i64,
    pub images: i64,
    pub memory: i64,
    pub cpus: u32,
}

fn args(v: &[&str]) -> Option<Vec<String>> {
    Some(v.iter().map(|s| s.to_string()).collect())
}

fn colima_home() -> PathBuf {
    std::env::var_os("COLIMA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".colima"))
}

/// Colima start command with the chosen resources.
pub fn colima_start(cpus: u32, memory_gb: u32, disk_gb: u32) -> Vec<String> {
    let mut v: Vec<String> = ["colima", "start", "--cpu", &cpus.to_string(), "--memory", &memory_gb.to_string(), "--disk", &disk_gb.to_string()]
        .iter()
        .map(|s| s.to_string())
        .collect();
    if cfg!(target_os = "macos") {
        v.extend(["--vm-type", "vz", "--mount-type", "virtiofs"].iter().map(|s| s.to_string()));
    }
    v
}

/// Whether Docker Desktop's `docker desktop` CLI plugin is available.
fn dd_cli() -> bool {
    home_dir().join(".docker/cli-plugins/docker-desktop").exists()
        || PathBuf::from("/Applications/Docker.app/Contents/Resources/cli-plugins/docker-desktop").exists()
}

/// Docker Desktop's settings file (macOS).
fn dd_settings_path() -> PathBuf {
    home_dir().join("Library/Group Containers/group.com.docker/settings-store.json")
}

/// Turns Docker Desktop's "open the dashboard on startup" behaviour on or
/// off, so its engine can be started without the dashboard window.
pub fn dd_set_dashboard_on_startup(open: bool) -> std::io::Result<()> {
    let path = dd_settings_path();
    let mut v: serde_json::Value = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if v["OpenUIOnStartupDisabled"].as_bool() == Some(!open) {
        return Ok(());
    }
    v["OpenUIOnStartupDisabled"] = serde_json::Value::Bool(!open);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, serde_json::to_vec_pretty(&v)?)
}

/// Command that starts the given engine using its saved configuration.
pub fn start_command(spec: &Spec, colima_cfg: (u32, u32, u32)) -> Option<Vec<String>> {
    match spec.kind {
        // Colima remembers its VM settings after the first start.
        Kind::Colima if colima_home().join("default").exists() => args(&["colima", "start"]),
        Kind::Colima => Some(colima_start(colima_cfg.0, colima_cfg.1, colima_cfg.2)),
        _ => spec.start.clone(),
    }
}

pub fn specs() -> Vec<Spec> {
    let home = home_dir();
    let mut out = Vec::new();
    if cfg!(target_os = "macos") {
        let cli = dd_cli();
        out.push(Spec {
            kind: Kind::DockerDesktop,
            name: "Docker Desktop",
            blurb: "Docker's own engine. Dockyard starts it without the Docker Desktop dashboard window.",
            endpoint: Endpoint::Unix(home.join(".docker/run/docker.sock")),
            cli_context: Some("desktop-linux"),
            install: args(&["brew", "install", "--cask", "docker"]),
            start: if cli { args(&["docker", "desktop", "start", "--detach"]) } else { args(&["open", "-g", "-j", "-a", "Docker"]) },
            stop: if cli { args(&["docker", "desktop", "stop"]) } else { args(&["osascript", "-e", "quit app \"Docker\""]) },
            restart: if cli { args(&["docker", "desktop", "restart", "--detach"]) } else { None },
            website: "https://docs.docker.com/desktop/",
        });
        out.push(Spec {
            kind: Kind::Colima,
            name: "Colima",
            blurb: "Free, open-source and lightweight (Lima VM). No GUI, starts in seconds once set up. Recommended replacement.",
            endpoint: Endpoint::Unix(colima_home().join("default/docker.sock")),
            cli_context: Some("colima"),
            install: args(&["brew", "install", "colima"]),
            start: Some(colima_start(2, 4, 60)),
            stop: args(&["colima", "stop"]),
            restart: args(&["colima", "restart"]),
            website: "https://github.com/abiosoft/colima",
        });
        out.push(Spec {
            kind: Kind::OrbStack,
            name: "OrbStack",
            blurb: "Very fast and light, with a polished Mac app. Free for personal use, paid for business.",
            endpoint: Endpoint::Unix(home.join(".orbstack/run/docker.sock")),
            cli_context: Some("orbstack"),
            install: args(&["brew", "install", "--cask", "orbstack"]),
            start: args(&["open", "-a", "OrbStack"]),
            stop: args(&["orb", "stop"]),
            restart: args(&["orb", "restart"]),
            website: "https://orbstack.dev",
        });
        out.push(Spec {
            kind: Kind::Rancher,
            name: "Rancher Desktop",
            blurb: "Open-source desktop app by SUSE with dockerd (moby) or containerd.",
            endpoint: Endpoint::Unix(home.join(".rd/docker.sock")),
            cli_context: Some("rancher-desktop"),
            install: args(&["brew", "install", "--cask", "rancher"]),
            start: args(&["open", "-a", "Rancher Desktop"]),
            stop: args(&["osascript", "-e", "quit app \"Rancher Desktop\""]),
            restart: None,
            website: "https://rancherdesktop.io",
        });
    } else if cfg!(windows) {
        out.push(Spec {
            kind: Kind::DockerDesktop,
            name: "Docker Desktop",
            blurb: "Docker's own app (WSL 2 backend).",
            endpoint: Endpoint::Pipe(r"\\.\pipe\docker_engine".into()),
            cli_context: Some("desktop-linux"),
            install: args(&["winget", "install", "-e", "--id", "Docker.DockerDesktop"]),
            start: args(&["cmd", "/C", "start", "", "C:\\Program Files\\Docker\\Docker\\Docker Desktop.exe"]),
            stop: None,
            restart: None,
            website: "https://docs.docker.com/desktop/",
        });
        out.push(Spec {
            kind: Kind::Rancher,
            name: "Rancher Desktop",
            blurb: "Open-source desktop app by SUSE with dockerd (moby).",
            endpoint: Endpoint::Pipe(r"\\.\pipe\docker_engine".into()),
            cli_context: None,
            install: args(&["winget", "install", "-e", "--id", "SUSE.RancherDesktop"]),
            start: None,
            stop: None,
            restart: None,
            website: "https://rancherdesktop.io",
        });
        out.push(Spec {
            kind: Kind::Podman,
            name: "Podman",
            blurb: "Daemonless, open-source engine with a Docker-compatible API.",
            endpoint: Endpoint::Pipe(r"\\.\pipe\podman-machine-default".into()),
            cli_context: None,
            install: args(&["winget", "install", "-e", "--id", "RedHat.Podman"]),
            start: args(&["podman", "machine", "start"]),
            stop: args(&["podman", "machine", "stop"]),
            restart: None,
            website: "https://podman.io",
        });
    } else {
        out.push(Spec {
            kind: Kind::Native,
            name: "Docker Engine",
            blurb: "The native Linux engine (dockerd). Fastest option on Linux — no VM.",
            endpoint: Endpoint::Unix(PathBuf::from("/var/run/docker.sock")),
            cli_context: Some("default"),
            install: None,
            start: args(&["systemctl", "start", "docker"]),
            stop: None,
            restart: None,
            website: "https://docs.docker.com/engine/install/",
        });
        out.push(Spec {
            kind: Kind::DockerDesktop,
            name: "Docker Desktop",
            blurb: "Docker's own app for Linux (runs a VM).",
            endpoint: Endpoint::Unix(home.join(".docker/desktop/docker.sock")),
            cli_context: Some("desktop-linux"),
            install: None,
            start: args(&["systemctl", "--user", "start", "docker-desktop"]),
            stop: args(&["systemctl", "--user", "stop", "docker-desktop"]),
            restart: None,
            website: "https://docs.docker.com/desktop/setup/install/linux/",
        });
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/run/user/1000"));
        out.push(Spec {
            kind: Kind::Podman,
            name: "Podman",
            blurb: "Daemonless, rootless engine with a Docker-compatible API socket.",
            endpoint: Endpoint::Unix(runtime.join("podman/podman.sock")),
            cli_context: None,
            install: None,
            start: args(&["systemctl", "--user", "start", "podman.socket"]),
            stop: args(&["systemctl", "--user", "stop", "podman.socket"]),
            restart: None,
            website: "https://podman.io",
        });
    }
    out
}

fn app_installed(name: &str) -> bool {
    ["/Applications", "~/Applications"].iter().any(|dir| {
        let dir = if let Some(rest) = dir.strip_prefix("~/") { home_dir().join(rest) } else { PathBuf::from(dir) };
        dir.join(format!("{name}.app")).exists()
    })
}

/// Checks whether an engine is installed and reachable (blocking).
pub fn probe(spec: &Spec) -> Probe {
    let installed = match spec.kind {
        Kind::DockerDesktop if cfg!(target_os = "macos") => app_installed("Docker"),
        Kind::DockerDesktop if cfg!(windows) => PathBuf::from("C:\\Program Files\\Docker\\Docker\\Docker Desktop.exe").exists(),
        Kind::DockerDesktop => PathBuf::from("/opt/docker-desktop").exists(),
        Kind::Colima => find_executable("colima").is_some(),
        Kind::OrbStack => app_installed("OrbStack") || find_executable("orb").is_some(),
        Kind::Rancher => app_installed("Rancher Desktop") || find_executable("rdctl").is_some(),
        Kind::Podman => find_executable("podman").is_some(),
        Kind::Native => PathBuf::from("/usr/bin/dockerd").exists() || spec.endpoint.exists(),
        Kind::Custom => true,
    };
    let mut p = Probe {
        installed: installed || spec.endpoint.exists(),
        ..Default::default()
    };
    if !spec.endpoint.exists() {
        return p;
    }
    let docker = Docker::with_endpoint(spec.endpoint.clone());
    if docker.ping().is_ok() {
        p.running = true;
        if let Ok(v) = docker.version() {
            p.version = v.version;
        }
        if let Ok(i) = docker.info() {
            p.containers = i.containers;
            p.images = i.images;
            p.memory = i.mem_total;
            p.cpus = i.ncpu;
        }
    }
    p
}

/// Probes an arbitrary endpoint (for the custom entry).
pub fn probe_endpoint(endpoint: &Endpoint) -> Probe {
    probe(&Spec {
        kind: Kind::Custom,
        name: "Custom",
        blurb: "",
        endpoint: endpoint.clone(),
        cli_context: None,
        install: None,
        start: None,
        stop: None,
        restart: None,
        website: "",
    })
}

/// Whether two endpoints reach the same engine (following socket symlinks,
/// e.g. /var/run/docker.sock → Docker Desktop's socket).
pub fn same(a: &Endpoint, b: &Endpoint) -> bool {
    match (a, b) {
        (Endpoint::Unix(x), Endpoint::Unix(y)) => x == y || resolve(x) == resolve(y),
        _ => a.to_docker_host() == b.to_docker_host(),
    }
}

/// Follows socket symlinks, even when the target doesn't exist yet
/// (/var/run/docker.sock → Docker Desktop's socket while it's stopped).
fn resolve(p: &std::path::Path) -> PathBuf {
    if let Ok(c) = p.canonicalize() {
        return c;
    }
    match std::fs::read_link(p) {
        Ok(t) if t.is_absolute() => t,
        Ok(t) => p.parent().map(|d| d.join(&t)).unwrap_or(t),
        Err(_) => p.to_path_buf(),
    }
}

/// The engine Dockyard should start when nothing is reachable: the selected
/// one, or (when auto-detecting) the first installed engine.
pub fn start_target(current: &Endpoint, explicit: bool) -> Option<Spec> {
    let specs = specs();
    if let Some(s) = specs.iter().find(|s| same(&s.endpoint, current)) {
        return Some(s.clone());
    }
    if explicit {
        return None;
    }
    specs.into_iter().find(|s| probe(s).installed && s.start.is_some())
}

/// Which known engine an endpoint belongs to.
pub fn kind_of(endpoint: &Endpoint) -> Kind {
    specs().into_iter().find(|s| same(&s.endpoint, endpoint)).map(|s| s.kind).unwrap_or(Kind::Custom)
}

pub fn name_of(endpoint: &Endpoint) -> String {
    specs()
        .into_iter()
        .find(|s| same(&s.endpoint, endpoint))
        .map(|s| s.name.to_string())
        .unwrap_or_else(|| endpoint.display())
}
