//! User preferences persisted to ~/Library/Application Support/Dockyard.

use crate::app::{Col, SortKey};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Prefs {
    pub visible_cols: Vec<Col>,
    pub containers_sort: (SortKey, bool),
    pub images_sort: (SortKey, bool),
    pub show_charts: bool,
    pub only_running: bool,
    pub crash_alerts: bool,
    pub system_notifications: bool,
    pub logs_timestamps: bool,
    // Appearance
    pub theme: String,
    pub accent: String,
    pub header_style: String,
    pub compact: bool,
    pub ui_font: String,
    pub mono_font: String,
    pub code_size: f32,
    // Updates
    pub auto_check_updates: bool,
    pub skipped_version: String,
    // Ask Gordon (Claude)
    pub claude_allow_actions: bool,
    pub claude_model: String,
    /// Version that last ran, to announce updates.
    pub last_version: String,
    /// Engine endpoint chosen in Settings (DOCKER_HOST form); empty = auto.
    pub engine: String,
    /// Also run `docker context use` when switching engines.
    pub switch_cli_context: bool,
    /// Start the selected engine when Dockyard opens and it isn't running.
    pub auto_start_engine: bool,
    /// Start Docker Desktop's engine without its dashboard window.
    pub dd_headless: bool,
    /// Closing the window keeps Dockyard running in the menu bar.
    pub keep_in_menu_bar: bool,
    pub launch_at_login: bool,
    pub stop_engine_on_quit: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            visible_cols: vec![Col::Id, Col::Image, Col::Ports, Col::Cpu, Col::Memory, Col::MemPct],
            containers_sort: (SortKey::Image, true),
            images_sort: (SortKey::Created, false),
            show_charts: false,
            only_running: false,
            crash_alerts: true,
            system_notifications: true,
            logs_timestamps: false,
            theme: "docker-dark".into(),
            accent: "blue".into(),
            header_style: "gradient".into(),
            compact: false,
            ui_font: String::new(),
            mono_font: String::new(),
            code_size: 12.5,
            auto_check_updates: true,
            skipped_version: String::new(),
            claude_allow_actions: false,
            claude_model: String::new(),
            last_version: String::new(),
            engine: String::new(),
            switch_cli_context: true,
            auto_start_engine: true,
            dd_headless: true,
            keep_in_menu_bar: true,
            launch_at_login: false,
            stop_engine_on_quit: false,
        }
    }
}

fn path() -> Option<PathBuf> {
    Some(crate::platform::data_dir().join("prefs.json"))
}

impl Prefs {
    /// Pushes appearance settings into the theme engine.
    pub fn apply_appearance(&self) {
        crate::theme::apply(
            &self.theme,
            &self.accent,
            &self.header_style,
            self.compact,
            &self.ui_font,
            &self.mono_font,
            self.code_size,
        );
    }

    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            let _ = std::fs::write(p, json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_and_tolerates_missing_fields() {
        let mut p = Prefs::default();
        p.show_charts = true;
        p.containers_sort = (SortKey::Cpu, false);
        let json = serde_json::to_vec(&p).unwrap();
        assert_eq!(serde_json::from_slice::<Prefs>(&json).unwrap(), p);
        // Older/partial files fall back to defaults for missing keys.
        let partial: Prefs = serde_json::from_str(r#"{"show_charts":true}"#).unwrap();
        assert!(partial.show_charts && partial.crash_alerts);
    }
}
