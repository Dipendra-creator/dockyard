//! In-app updates from GitHub Releases. Uses the system `curl` and
//! `tar`/`ditto` so the app doesn't need its own TLS stack.

use anyhow::{anyhow, bail, Context as _, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const REPO: &str = match option_env!("DOCKYARD_REPO") {
    Some(r) => r,
    None => "Dipendra-creator/dockyard",
};
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub page: String,
    pub asset: Option<Asset>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    Installing,
    Error(String),
}

pub struct Updater {
    pub status: Status,
    pub latest: Option<Release>,
    pub last_checked: i64,
    pub download_path: Option<PathBuf>,
    pub notified: bool,
}

impl Updater {
    pub fn new() -> Self {
        Self {
            status: Status::Idle,
            latest: None,
            last_checked: 0,
            download_path: None,
            notified: false,
        }
    }

    pub fn update_available(&self) -> bool {
        matches!(self.status, Status::Available | Status::Downloading | Status::Installing)
    }

    /// Download progress 0..1, from the partially written file.
    pub fn progress(&self) -> Option<f32> {
        let path = self.download_path.as_ref()?;
        let total = self.latest.as_ref()?.asset.as_ref()?.size;
        let done = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        (total > 0).then(|| (done as f32 / total as f32).min(1.0))
    }
}

fn curl() -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

/// Parses "v1.2.3" / "1.2.3-beta" into comparable numbers.
pub fn parse_version(v: &str) -> (u64, u64, u64) {
    let v = v.trim().trim_start_matches('v');
    let core = v.split(['-', '+']).next().unwrap_or(v);
    let mut it = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

pub fn is_newer(remote: &str, local: &str) -> bool {
    parse_version(remote) > parse_version(local)
}

/// The release asset name for this OS/CPU.
fn asset_matches(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        other => other,
    };
    let os_ok = match std::env::consts::OS {
        "macos" => n.contains("macos") && n.ends_with(".zip"),
        "windows" => n.contains("windows") && n.ends_with(".zip"),
        _ => n.contains("linux") && n.ends_with(".tar.gz"),
    };
    os_ok && n.contains(arch)
}

pub fn fetch_latest() -> Result<Release> {
    let out = curl()
        .args(["-fsSL", "--max-time", "20", "-H", "Accept: application/vnd.github+json"])
        .args(["-H", &format!("User-Agent: dockyard/{VERSION}")])
        .arg(format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .output()
        .context("couldn't run curl")?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("404") {
            bail!("No releases published yet");
        }
        bail!("GitHub request failed: {}", err.trim());
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    let tag = v["tag_name"].as_str().ok_or_else(|| anyhow!("release has no tag"))?;
    let asset = v["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| asset_matches(a["name"].as_str().unwrap_or("")))
        .map(|a| Asset {
            name: a["name"].as_str().unwrap_or("").to_string(),
            url: a["browser_download_url"].as_str().unwrap_or("").to_string(),
            size: a["size"].as_u64().unwrap_or(0),
        });
    Ok(Release {
        version: tag.trim_start_matches('v').to_string(),
        notes: v["body"].as_str().unwrap_or("").to_string(),
        page: v["html_url"].as_str().unwrap_or("").to_string(),
        asset,
    })
}

pub fn download(asset: &Asset, dest: &Path) -> Result<()> {
    let _ = std::fs::remove_file(dest);
    let out = curl()
        .args(["-fL", "--retry", "2", "-o"])
        .arg(dest)
        .args(["-H", &format!("User-Agent: dockyard/{VERSION}")])
        .arg(&asset.url)
        .output()
        .context("couldn't run curl")?;
    if !out.status.success() {
        bail!("Download failed: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    if asset.size > 0 && std::fs::metadata(dest)?.len() != asset.size {
        bail!("Download was incomplete");
    }
    Ok(())
}

fn run(cmd: &mut Command) -> Result<()> {
    let out = cmd.output()?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

fn find(dir: &Path, pred: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        if pred(&p) {
            return Some(p);
        }
        if p.is_dir() && p.extension().map(|e| e != "app").unwrap_or(true) {
            if let Some(found) = find(&p, pred) {
                return Some(found);
            }
        }
    }
    None
}

/// Where this copy of the app is installed: the .app bundle on macOS, the
/// executable elsewhere.
pub fn install_target() -> Result<PathBuf> {
    let exe = std::env::current_exe()?.canonicalize()?;
    if cfg!(target_os = "macos") {
        let bundle = exe
            .ancestors()
            .find(|p| p.extension().map(|e| e == "app").unwrap_or(false))
            .ok_or_else(|| anyhow!("Updates work for the installed app (Dockyard.app), not for development builds"))?;
        Ok(bundle.to_path_buf())
    } else {
        Ok(exe)
    }
}

/// Replaces the installed app with the downloaded archive and returns the
/// path to launch afterwards.
pub fn install(archive: &Path) -> Result<PathBuf> {
    let target = install_target()?;
    let parent = target.parent().ok_or_else(|| anyhow!("bad install path"))?;
    // Extract next to the target so the final rename stays on one volume.
    let stage = parent.join(".dockyard-update");
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).with_context(|| format!("no write access to {}", parent.display()))?;

    if cfg!(target_os = "macos") {
        run(Command::new("ditto").args(["-x", "-k"]).arg(archive).arg(&stage))?;
        let new_app = find(&stage, &|p| p.extension().map(|e| e == "app").unwrap_or(false))
            .ok_or_else(|| anyhow!("archive doesn't contain an .app"))?;
        let old = parent.join(".dockyard-old.app");
        let _ = std::fs::remove_dir_all(&old);
        std::fs::rename(&target, &old)?;
        if let Err(e) = std::fs::rename(&new_app, &target) {
            let _ = std::fs::rename(&old, &target);
            return Err(e.into());
        }
        let _ = Command::new("xattr").args(["-dr", "com.apple.quarantine"]).arg(&target).output();
        let _ = std::fs::remove_dir_all(&old);
    } else if cfg!(windows) {
        run(Command::new("tar").arg("-xf").arg(archive).arg("-C").arg(&stage))?;
        let new_exe = find(&stage, &|p| p.file_name().map(|n| n == "dockyard.exe").unwrap_or(false))
            .ok_or_else(|| anyhow!("archive doesn't contain dockyard.exe"))?;
        // A running .exe can be renamed but not overwritten.
        let old = target.with_extension("old.exe");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(&target, &old)?;
        if let Err(e) = std::fs::rename(&new_exe, &target) {
            let _ = std::fs::rename(&old, &target);
            return Err(e.into());
        }
    } else {
        run(Command::new("tar").arg("-xzf").arg(archive).arg("-C").arg(&stage))?;
        let new_bin = find(&stage, &|p| p.file_name().map(|n| n == "dockyard").unwrap_or(false) && p.is_file())
            .ok_or_else(|| anyhow!("archive doesn't contain the dockyard binary"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&new_bin, std::fs::Permissions::from_mode(0o755))?;
        }
        std::fs::rename(&new_bin, &target)?;
    }
    let _ = std::fs::remove_dir_all(&stage);
    Ok(target)
}

/// Starts the freshly installed app after this process exits.
pub fn relaunch(target: &Path) {
    let pid = std::process::id();
    if cfg!(target_os = "macos") {
        let script = format!(
            "while kill -0 {pid} 2>/dev/null; do sleep 0.2; done; open \"{}\"",
            target.display()
        );
        let _ = Command::new("sh").args(["-c", &script]).spawn();
    } else if cfg!(windows) {
        let _ = Command::new(target).spawn();
    } else {
        let script = format!("while kill -0 {pid} 2>/dev/null; do sleep 0.2; done; \"{}\" &", target.display());
        let _ = Command::new("sh").args(["-c", &script]).spawn();
    }
}

/// Removes leftovers from a previous update.
pub fn cleanup() {
    if let Ok(target) = install_target() {
        if cfg!(windows) {
            let _ = std::fs::remove_file(target.with_extension("old.exe"));
        }
        if let Some(parent) = target.parent() {
            let _ = std::fs::remove_dir_all(parent.join(".dockyard-update"));
            let _ = std::fs::remove_dir_all(parent.join(".dockyard-old.app"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.1.0-beta", "0.1.0"));
        assert_eq!(parse_version("v1.12.3+build"), (1, 12, 3));
    }
}
