//! Serde models for the subset of the Docker Engine API used by the app.

use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Port {
    #[serde(rename = "IP")]
    pub ip: Option<String>,
    pub private_port: u16,
    pub public_port: Option<u16>,
    #[serde(rename = "Type")]
    pub kind: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct MountPoint {
    #[serde(rename = "Type")]
    pub kind: String,
    pub name: Option<String>,
    pub source: String,
    pub destination: String,
    pub mode: String,
    #[serde(rename = "RW")]
    pub rw: bool,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct ContainerSummary {
    pub id: String,
    pub names: Vec<String>,
    pub image: String,
    #[serde(rename = "ImageID")]
    pub image_id: String,
    pub command: String,
    pub created: i64,
    pub ports: Vec<Port>,
    pub labels: Option<HashMap<String, String>>,
    pub state: String,
    pub status: String,
    pub mounts: Vec<MountPoint>,
    pub network_settings: Option<SummaryNetworkSettings>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct SummaryEndpoint {
    #[serde(rename = "NetworkID")]
    pub network_id: String,
    #[serde(rename = "IPAddress")]
    pub ip_address: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct SummaryNetworkSettings {
    pub networks: Option<HashMap<String, SummaryEndpoint>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    None,
    Healthy,
    Unhealthy,
    Starting,
}

impl ContainerSummary {
    pub fn name(&self) -> String {
        self.names
            .first()
            .map(|n| n.trim_start_matches('/').to_string())
            .unwrap_or_else(|| self.short_id().to_string())
    }

    pub fn short_id(&self) -> &str {
        &self.id[..self.id.len().min(12)]
    }

    pub fn label(&self, key: &str) -> Option<&str> {
        self.labels.as_ref()?.get(key).map(|s| s.as_str())
    }

    pub fn compose_project(&self) -> Option<&str> {
        self.label("com.docker.compose.project")
    }

    /// Image reference without the registry host, as Docker Desktop shows it
    /// ("mcr.microsoft.com/mssql/server:2022" -> "mssql/server:2022").
    pub fn display_image(&self) -> String {
        match self.image.split_once('/') {
            Some((host, rest))
                if host.contains('.') || host.contains(':') || host == "localhost" =>
            {
                rest.to_string()
            }
            _ => self.image.clone(),
        }
    }

    pub fn health(&self) -> Health {
        let s = self.status.as_str();
        if s.contains("(unhealthy)") {
            Health::Unhealthy
        } else if s.contains("(healthy)") {
            Health::Healthy
        } else if s.contains("health: starting") {
            Health::Starting
        } else {
            Health::None
        }
    }

    /// Exit code parsed from "Exited (137) 2 hours ago".
    pub fn exit_code(&self) -> Option<i64> {
        let rest = self.status.strip_prefix("Exited (")?;
        rest.split(')').next()?.parse().ok()
    }

    /// Exited with an error (ignoring normal stop signals SIGTERM/SIGKILL).
    pub fn crashed(&self) -> bool {
        matches!(self.exit_code(), Some(code) if code != 0 && code != 137 && code != 143)
    }

    pub fn networks(&self) -> Vec<(String, SummaryEndpoint)> {
        let mut v: Vec<(String, SummaryEndpoint)> = self
            .network_settings
            .as_ref()
            .and_then(|n| n.networks.clone())
            .unwrap_or_default()
            .into_iter()
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }

    pub fn is_running(&self) -> bool {
        self.state == "running"
    }

    pub fn is_paused(&self) -> bool {
        self.state == "paused"
    }

    /// Public port mappings, de-duplicated across IPv4/IPv6 bindings.
    pub fn port_mappings(&self) -> Vec<(u16, u16)> {
        let mut out: Vec<(u16, u16)> = self
            .ports
            .iter()
            .filter_map(|p| p.public_port.map(|pp| (pp, p.private_port)))
            .collect();
        out.sort();
        out.dedup();
        out
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct ImageSummary {
    pub id: String,
    pub repo_tags: Option<Vec<String>>,
    pub repo_digests: Option<Vec<String>>,
    pub created: i64,
    pub size: i64,
    pub containers: i64,
    pub labels: Option<HashMap<String, String>>,
}

impl ImageSummary {
    pub fn short_id(&self) -> String {
        let id = self.id.trim_start_matches("sha256:");
        id[..id.len().min(12)].to_string()
    }

    /// (repository, tag) pairs; dangling images yield ("<none>", "<none>").
    pub fn repo_tag_pairs(&self) -> Vec<(String, String)> {
        let tags: Vec<&String> = self
            .repo_tags
            .iter()
            .flatten()
            .filter(|t| t.as_str() != "<none>:<none>")
            .collect();
        if tags.is_empty() {
            let repo = self
                .repo_digests
                .iter()
                .flatten()
                .next()
                .and_then(|d| d.split('@').next())
                .unwrap_or("<none>")
                .to_string();
            return vec![(repo, "<none>".into())];
        }
        tags.into_iter()
            .map(|t| match t.rsplit_once(':') {
                Some((r, tag)) if !tag.contains('/') => (r.to_string(), tag.to_string()),
                _ => (t.clone(), "latest".to_string()),
            })
            .collect()
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct VolumeUsage {
    pub size: i64,
    pub ref_count: i64,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Volume {
    pub name: String,
    pub driver: String,
    pub mountpoint: String,
    pub created_at: Option<String>,
    pub labels: Option<HashMap<String, String>>,
    pub scope: String,
    pub usage_data: Option<VolumeUsage>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct VolumeList {
    pub volumes: Option<Vec<Volume>>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct BuildCacheRecord {
    #[serde(rename = "ID")]
    pub id: String,
    #[serde(rename = "Type")]
    pub kind: String,
    pub description: String,
    pub in_use: bool,
    pub shared: bool,
    pub size: i64,
    pub created_at: Option<String>,
    pub last_used_at: Option<String>,
    pub usage_count: i64,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct DfContainer {
    pub id: String,
    pub size_rw: Option<i64>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct DiskUsage {
    pub layers_size: i64,
    pub images: Option<Vec<ImageSummary>>,
    pub containers: Option<Vec<DfContainer>>,
    pub volumes: Option<Vec<Volume>>,
    pub build_cache: Option<Vec<BuildCacheRecord>>,
}

impl DiskUsage {
    pub fn volumes_size(&self) -> i64 {
        self.volumes
            .iter()
            .flatten()
            .filter_map(|v| v.usage_data.as_ref())
            .map(|u| u.size.max(0))
            .sum()
    }

    pub fn build_cache_size(&self) -> i64 {
        self.build_cache
            .iter()
            .flatten()
            .filter(|b| !b.shared)
            .map(|b| b.size.max(0))
            .sum()
    }

    pub fn containers_size(&self) -> i64 {
        self.containers
            .iter()
            .flatten()
            .filter_map(|c| c.size_rw)
            .map(|s| s.max(0))
            .sum()
    }

    pub fn total(&self) -> i64 {
        self.layers_size + self.volumes_size() + self.build_cache_size() + self.containers_size()
    }

    pub fn volume_size(&self, name: &str) -> Option<i64> {
        self.volumes
            .iter()
            .flatten()
            .find(|v| v.name == name)
            .and_then(|v| v.usage_data.as_ref())
            .map(|u| u.size)
            .filter(|s| *s >= 0)
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Info {
    #[serde(rename = "NCPU")]
    pub ncpu: u32,
    pub mem_total: i64,
    pub containers: i64,
    pub containers_running: i64,
    pub containers_paused: i64,
    pub containers_stopped: i64,
    pub images: i64,
    pub server_version: String,
    pub operating_system: String,
    #[serde(rename = "OSType")]
    pub os_type: String,
    pub architecture: String,
    pub kernel_version: String,
    pub name: String,
    pub docker_root_dir: String,
    pub driver: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Platform {
    pub name: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Version {
    pub version: String,
    pub api_version: String,
    pub platform: Option<Platform>,
    pub os: String,
    pub arch: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct HubSearchResult {
    pub name: String,
    pub description: String,
    pub star_count: i64,
    pub is_official: bool,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct HistoryItem {
    pub id: String,
    pub created: i64,
    pub created_by: String,
    pub size: i64,
    pub tags: Option<Vec<String>>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct EventActor {
    #[serde(rename = "ID")]
    pub id: String,
    #[serde(rename = "Attributes")]
    pub attributes: HashMap<String, String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Event {
    #[serde(rename = "Type")]
    pub kind: String,
    #[serde(rename = "Action")]
    pub action: String,
    #[serde(rename = "Actor")]
    pub actor: EventActor,
    pub time: i64,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct IpamConfig {
    pub subnet: Option<String>,
    pub gateway: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Ipam {
    pub driver: Option<String>,
    pub config: Option<Vec<IpamConfig>>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Network {
    pub name: String,
    pub id: String,
    pub created: Option<String>,
    pub scope: String,
    pub driver: String,
    #[serde(rename = "EnableIPv6")]
    pub enable_ipv6: bool,
    #[serde(rename = "IPAM")]
    pub ipam: Option<Ipam>,
    pub internal: bool,
    pub attachable: bool,
    pub labels: Option<HashMap<String, String>>,
}

impl Network {
    pub fn subnet(&self) -> String {
        self.ipam
            .as_ref()
            .and_then(|i| i.config.as_ref())
            .map(|c| {
                c.iter()
                    .filter_map(|c| c.subnet.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "-".into())
    }

    pub fn gateway(&self) -> String {
        self.ipam
            .as_ref()
            .and_then(|i| i.config.as_ref())
            .and_then(|c| c.iter().find_map(|c| c.gateway.clone()))
            .unwrap_or_else(|| "-".into())
    }

    /// Built-in networks that can't be removed.
    pub fn is_builtin(&self) -> bool {
        matches!(self.name.as_str(), "bridge" | "host" | "none")
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct TopResult {
    pub titles: Vec<String>,
    pub processes: Vec<Vec<String>>,
}

// ---- Stats -----------------------------------------------------------------

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct CpuUsage {
    pub total_usage: u64,
    pub percpu_usage: Option<Vec<u64>>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct CpuStats {
    pub cpu_usage: CpuUsage,
    pub system_cpu_usage: Option<u64>,
    pub online_cpus: Option<u32>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct MemoryStats {
    pub usage: Option<u64>,
    pub limit: Option<u64>,
    pub stats: Option<HashMap<String, u64>>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct NetStats {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct BlkioEntry {
    pub op: String,
    pub value: u64,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct BlkioStats {
    pub io_service_bytes_recursive: Option<Vec<BlkioEntry>>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct PidsStats {
    pub current: Option<u64>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct RawStats {
    pub cpu_stats: CpuStats,
    pub precpu_stats: CpuStats,
    pub memory_stats: MemoryStats,
    pub networks: Option<HashMap<String, NetStats>>,
    pub blkio_stats: BlkioStats,
    pub pids_stats: PidsStats,
}

/// A processed stats sample, computed the same way as `docker stats`.
#[derive(Clone, Debug, Default)]
pub struct StatSample {
    pub cpu_percent: f64,
    pub mem_used: u64,
    pub mem_limit: u64,
    pub net_rx: u64,
    pub net_tx: u64,
    pub blk_read: u64,
    pub blk_write: u64,
    pub pids: u64,
}

impl RawStats {
    pub fn sample(&self) -> Option<StatSample> {
        let pre_sys = self.precpu_stats.system_cpu_usage.unwrap_or(0);
        let sys = self.cpu_stats.system_cpu_usage.unwrap_or(0);
        let mut cpu_percent = 0.0;
        if pre_sys > 0 && sys > pre_sys {
            let cpu_delta = self
                .cpu_stats
                .cpu_usage
                .total_usage
                .saturating_sub(self.precpu_stats.cpu_usage.total_usage)
                as f64;
            let sys_delta = (sys - pre_sys) as f64;
            let cpus = self
                .cpu_stats
                .online_cpus
                .map(|c| c as f64)
                .or_else(|| {
                    self.cpu_stats
                        .cpu_usage
                        .percpu_usage
                        .as_ref()
                        .map(|p| p.len() as f64)
                })
                .unwrap_or(1.0);
            cpu_percent = cpu_delta / sys_delta * cpus * 100.0;
        }
        let usage = self.memory_stats.usage?;
        let cache = self
            .memory_stats
            .stats
            .as_ref()
            .and_then(|s| {
                s.get("inactive_file")
                    .or_else(|| s.get("total_inactive_file"))
                    .copied()
            })
            .unwrap_or(0);
        let mem_used = if cache < usage { usage - cache } else { usage };
        let (net_rx, net_tx) = self
            .networks
            .iter()
            .flatten()
            .fold((0, 0), |(r, t), (_, n)| (r + n.rx_bytes, t + n.tx_bytes));
        let (blk_read, blk_write) = self
            .blkio_stats
            .io_service_bytes_recursive
            .iter()
            .flatten()
            .fold((0, 0), |(r, w), e| match e.op.to_ascii_lowercase().as_str() {
                "read" => (r + e.value, w),
                "write" => (r, w + e.value),
                _ => (r, w),
            });
        Some(StatSample {
            cpu_percent,
            mem_used,
            mem_limit: self.memory_stats.limit.unwrap_or(0),
            net_rx,
            net_tx,
            blk_read,
            blk_write,
            pids: self.pids_stats.current.unwrap_or(0),
        })
    }
}
