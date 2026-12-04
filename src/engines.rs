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

pub fn specs() -> Vec<Spec> {
    let home = home_dir();
    let mut out = Vec::new();
    if cfg!(target_os = "macos") {
        out.push(Spec {
            kind: Kind::DockerDesktop,
            name: "Docker Desktop",
            blurb: "Docker's own app. Runs the engine in its VM; its dashboard is heavy, but Dockyard can use just the engine.",
            endpoint: Endpoint::Unix(home.join(".docker/run/docker.sock")),
            cli_context: Some("desktop-linux"),
            install: args(&["brew", "install", "--cask", "docker"]),
            start: args(&["open", "-a", "Docker"]),
            stop: args(&["osascript", "-e", "quit app \"Docker\""]),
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
        website: "",
    })
}

/// Whether two endpoints reach the same engine (following socket symlinks,
/// e.g. /var/run/docker.sock → Docker Desktop's socket).
pub fn same(a: &Endpoint, b: &Endpoint) -> bool {
    match (a, b) {
        (Endpoint::Unix(x), Endpoint::Unix(y)) => {
            x == y || matches!((x.canonicalize(), y.canonicalize()), (Ok(cx), Ok(cy)) if cx == cy)
        }
        _ => a.to_docker_host() == b.to_docker_host(),
    }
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
