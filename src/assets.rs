//! Embedded SVG icon set (stroke icons on a 24x24 grid). Served to GPUI
//! through an in-memory `AssetSource`, so there's no disk I/O at startup.

use anyhow::Result;
use gpui::{AssetSource, SharedString};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Logo,
    Search,
    Help,
    Bell,
    Learn,
    Settings,
    Apps,
    Sparkles,
    Containers,
    Images,
    Volumes,
    Kubernetes,
    Builds,
    Models,
    Toolkit,
    Hub,
    Scout,
    Extensions,
    Play,
    Stop,
    Trash,
    More,
    ChevronRight,
    ChevronDown,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    Info,
    Columns,
    External,
    Copy,
    Refresh,
    Pause,
    Restart,
    Terminal,
    Alert,
    Check,
    Close,
    Download,
    Star,
    Folder,
    File,
    Link,
    Engine,
    Minus,
    Network,
    Activity,
    Pie,
    Edit,
    Heart,
    Save,
    Maximize,
    Plus,
    Palette,
    Send,
    Bot,
}

impl Icon {
    pub fn path(self) -> &'static str {
        match self {
            Icon::Logo => "icons/logo.svg",
            Icon::Search => "icons/search.svg",
            Icon::Help => "icons/help.svg",
            Icon::Bell => "icons/bell.svg",
            Icon::Learn => "icons/learn.svg",
            Icon::Settings => "icons/settings.svg",
            Icon::Apps => "icons/apps.svg",
            Icon::Sparkles => "icons/sparkles.svg",
            Icon::Containers => "icons/containers.svg",
            Icon::Images => "icons/images.svg",
            Icon::Volumes => "icons/volumes.svg",
            Icon::Kubernetes => "icons/kubernetes.svg",
            Icon::Builds => "icons/builds.svg",
            Icon::Models => "icons/models.svg",
            Icon::Toolkit => "icons/toolkit.svg",
            Icon::Hub => "icons/hub.svg",
            Icon::Scout => "icons/scout.svg",
            Icon::Extensions => "icons/extensions.svg",
            Icon::Play => "icons/play.svg",
            Icon::Stop => "icons/stop.svg",
            Icon::Trash => "icons/trash.svg",
            Icon::More => "icons/more.svg",
            Icon::ChevronRight => "icons/chevron-right.svg",
            Icon::ChevronDown => "icons/chevron-down.svg",
            Icon::ArrowUp => "icons/arrow-up.svg",
            Icon::ArrowDown => "icons/arrow-down.svg",
            Icon::ArrowLeft => "icons/arrow-left.svg",
            Icon::Info => "icons/info.svg",
            Icon::Columns => "icons/columns.svg",
            Icon::External => "icons/external.svg",
            Icon::Copy => "icons/copy.svg",
            Icon::Refresh => "icons/refresh.svg",
            Icon::Pause => "icons/pause.svg",
            Icon::Restart => "icons/restart.svg",
            Icon::Terminal => "icons/terminal.svg",
            Icon::Alert => "icons/alert.svg",
            Icon::Check => "icons/check.svg",
            Icon::Close => "icons/close.svg",
            Icon::Download => "icons/download.svg",
            Icon::Star => "icons/star.svg",
            Icon::Folder => "icons/folder.svg",
            Icon::File => "icons/file.svg",
            Icon::Link => "icons/link.svg",
            Icon::Engine => "icons/engine.svg",
            Icon::Minus => "icons/minus.svg",
            Icon::Network => "icons/network.svg",
            Icon::Activity => "icons/activity.svg",
            Icon::Pie => "icons/pie.svg",
            Icon::Edit => "icons/edit.svg",
            Icon::Heart => "icons/heart.svg",
            Icon::Save => "icons/save.svg",
            Icon::Maximize => "icons/maximize.svg",
            Icon::Plus => "icons/plus.svg",
            Icon::Palette => "icons/palette.svg",
            Icon::Send => "icons/send.svg",
            Icon::Bot => "icons/bot.svg",
        }
    }
}

const STROKE_OPEN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#;
const THIN_OPEN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#;
const FILL_OPEN: &str =
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="black" stroke="none">"#;

/// (name, opening tag, body)
fn icon_source(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "logo" => (FILL_OPEN, concat!(
            // A cargo ship carrying containers, riding a wave.
            r#"<rect x="4.6" y="7.4" width="3.4" height="3.4" rx=".5"/>"#,
            r#"<rect x="8.6" y="7.4" width="3.4" height="3.4" rx=".5"/>"#,
            r#"<rect x="12.6" y="7.4" width="3.4" height="3.4" rx=".5"/>"#,
            r#"<rect x="16.6" y="7.4" width="3.4" height="3.4" rx=".5"/>"#,
            r#"<rect x="8.6" y="3.4" width="3.4" height="3.4" rx=".5"/>"#,
            r#"<rect x="12.6" y="3.4" width="3.4" height="3.4" rx=".5"/>"#,
            r#"<path d="M1.6 11.8h20.8l-3 5.6a1.6 1.6 0 0 1-1.4.8H6a1.6 1.6 0 0 1-1.4-.8z"/>"#,
            r#"<path d="M2 21.2c1.6 0 1.6-1.1 3.3-1.1s1.6 1.1 3.3 1.1 1.6-1.1 3.3-1.1 1.6 1.1 3.3 1.1 1.6-1.1 3.3-1.1 1.6 1.1 3.3 1.1" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round"/>"#
        )),
        "search" => (STROKE_OPEN, r#"<circle cx="11" cy="11" r="7"/><path d="m21 21-4.6-4.6"/>"#),
        "help" => (STROKE_OPEN, r#"<circle cx="12" cy="12" r="10"/><path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3"/><path d="M12 17h.01"/>"#),
        "bell" => (STROKE_OPEN, r#"<path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/>"#),
        "learn" => (STROKE_OPEN, r#"<path d="M22 10 12 5 2 10l10 5 10-5z"/><path d="M6 12v5c3 3 9 3 12 0v-5"/><path d="M22 10v6"/>"#),
        "settings" => (STROKE_OPEN, r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>"#),
        "apps" => (FILL_OPEN, r#"<circle cx="5" cy="5" r="2"/><circle cx="12" cy="5" r="2"/><circle cx="19" cy="5" r="2"/><circle cx="5" cy="12" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="19" cy="12" r="2"/><circle cx="5" cy="19" r="2"/><circle cx="12" cy="19" r="2"/><circle cx="19" cy="19" r="2"/>"#),
        "sparkles" => (THIN_OPEN, r#"<path d="M9.94 15.5A2 2 0 0 0 8.5 14.06l-6.14-1.58a.5.5 0 0 1 0-.96L8.5 9.94A2 2 0 0 0 9.94 8.5l1.58-6.14a.5.5 0 0 1 .96 0l1.58 6.14a2 2 0 0 0 1.44 1.44l6.14 1.58a.5.5 0 0 1 0 .96l-6.14 1.58a2 2 0 0 0-1.44 1.44l-1.58 6.14a.5.5 0 0 1-.96 0z"/><path d="M20 3v4"/><path d="M22 5h-4"/>"#),
        "containers" => (THIN_OPEN, r#"<path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/><path d="m3.3 7 8.7 5 8.7-5"/><path d="M12 22V12"/>"#),
        "images" => (THIN_OPEN, r#"<path d="M12 2 3 7v10l9 5 9-5V7z"/><path d="M12 22V12"/><path d="m21 7-9 5-9-5"/><path d="m7.5 4.5 9 5"/>"#),
        "volumes" => (THIN_OPEN, r#"<path d="M22 12H2"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/><path d="M6 16h.01"/><path d="M10 16h.01"/>"#),
        "kubernetes" => (THIN_OPEN, r#"<circle cx="12" cy="12" r="8"/><path d="M12 2v7.5"/><path d="m19 5-5.23 5.23"/><path d="M22 12h-7.5"/><path d="m19 19-5.23-5.23"/><path d="M12 14.5V22"/><path d="M10.23 13.77 5 19"/><path d="M9.5 12H2"/><path d="M10.23 10.23 5 5"/><circle cx="12" cy="12" r="2.5"/>"#),
        "builds" => (THIN_OPEN, r#"<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/>"#),
        "models" => (THIN_OPEN, r#"<path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/><path d="M12 8.5 13 11l2.5 1-2.5 1-1 2.5-1-2.5-2.5-1 2.5-1z"/>"#),
        "toolkit" => (THIN_OPEN, r#"<path d="m15 12-8.37 8.37a1 1 0 1 1-3-3L12 9"/><path d="m18 15 4-4"/><path d="m21.5 11.5-1.91-1.91A2 2 0 0 1 19 8.17V7l-2.26-2.26a6 6 0 0 0-4.2-1.76L9 2.96l.92.82A6.18 6.18 0 0 1 12 8.4V10l2 2h1.17a2 2 0 0 1 1.42.59L18.5 14.5"/>"#),
        "hub" => (THIN_OPEN, r#"<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>"#),
        "scout" => (THIN_OPEN, r#"<path d="M3 7V5a2 2 0 0 1 2-2h2"/><path d="M17 3h2a2 2 0 0 1 2 2v2"/><path d="M21 17v2a2 2 0 0 1-2 2h-2"/><path d="M7 21H5a2 2 0 0 1-2-2v-2"/><circle cx="12" cy="12" r="3"/><path d="m16 16-1.9-1.9"/>"#),
        "extensions" => (THIN_OPEN, r#"<path d="M15.39 4.39a1 1 0 0 0 1.68-.47 2.5 2.5 0 1 1 3.01 3.01 1 1 0 0 0-.47 1.68l1.68 1.68a2.41 2.41 0 0 1 0 3.41l-1.68 1.69a1 1 0 0 1-1.68-.47 2.5 2.5 0 1 0-3.01 3.01 1 1 0 0 1 .47 1.68l-1.68 1.68a2.41 2.41 0 0 1-3.41 0l-1.69-1.68a1 1 0 0 0-1.68.47 2.5 2.5 0 1 1-3.01-3.01 1 1 0 0 0 .47-1.68l-1.68-1.68a2.41 2.41 0 0 1 0-3.41L4.39 8.61a1 1 0 0 1 1.68.47 2.5 2.5 0 1 0 3.01-3.01 1 1 0 0 1-.47-1.68l1.68-1.68a2.41 2.41 0 0 1 3.41 0z"/>"#),
        "play" => (STROKE_OPEN, r#"<path d="M7 4.5v15a.6.6 0 0 0 .9.5l12-7.5a.6.6 0 0 0 0-1l-12-7.5a.6.6 0 0 0-.9.5z"/>"#),
        "stop" => (FILL_OPEN, r#"<rect x="3" y="3" width="18" height="18" rx="3"/>"#),
        "trash" => (STROKE_OPEN, r#"<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><path d="M10 11v6"/><path d="M14 11v6"/>"#),
        "more" => (FILL_OPEN, r#"<circle cx="12" cy="5" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="12" cy="19" r="2"/>"#),
        "chevron-right" => (STROKE_OPEN, r#"<path d="m9 18 6-6-6-6"/>"#),
        "chevron-down" => (STROKE_OPEN, r#"<path d="m6 9 6 6 6-6"/>"#),
        "arrow-up" => (STROKE_OPEN, r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#),
        "arrow-down" => (STROKE_OPEN, r#"<path d="M12 5v14"/><path d="m19 12-7 7-7-7"/>"#),
        "arrow-left" => (STROKE_OPEN, r#"<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>"#),
        "info" => (STROKE_OPEN, r#"<circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/>"#),
        "columns" => (STROKE_OPEN, r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/><path d="M15 3v18"/>"#),
        "external" => (STROKE_OPEN, r#"<path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>"#),
        "copy" => (STROKE_OPEN, r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>"#),
        "refresh" => (STROKE_OPEN, r#"<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>"#),
        "pause" => (FILL_OPEN, r#"<rect x="6" y="4" width="4" height="16" rx="1"/><rect x="14" y="4" width="4" height="16" rx="1"/>"#),
        "restart" => (STROKE_OPEN, r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>"#),
        "terminal" => (STROKE_OPEN, r#"<path d="m4 17 6-6-6-6"/><path d="M12 19h8"/>"#),
        "alert" => (STROKE_OPEN, r#"<circle cx="12" cy="12" r="10"/><path d="M12 8v4"/><path d="M12 16h.01"/>"#),
        "check" => (STROKE_OPEN, r#"<path d="M20 6 9 17l-5-5"/>"#),
        "close" => (STROKE_OPEN, r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#),
        "plus" => (STROKE_OPEN, r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#),
        "minus" => (STROKE_OPEN, r#"<path d="M5 12h14"/>"#),
        "download" => (STROKE_OPEN, r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/><path d="M12 15V3"/>"#),
        "filter" => (STROKE_OPEN, r#"<path d="M22 3H2l8 9.46V19l4 2v-8.54z"/>"#),
        "star" => (FILL_OPEN, r#"<path d="M12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26z"/>"#),
        "folder" => (STROKE_OPEN, r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#),
        "file" => (STROKE_OPEN, r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/>"#),
        "link" => (STROKE_OPEN, r#"<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>"#),
        "engine" => (FILL_OPEN, concat!(
            r#"<rect x="6" y="6.5" width="3.6" height="3.6" rx=".5"/><rect x="10.2" y="6.5" width="3.6" height="3.6" rx=".5"/>"#,
            r#"<rect x="14.4" y="6.5" width="3.6" height="3.6" rx=".5"/><rect x="10.2" y="2.4" width="3.6" height="3.6" rx=".5"/>"#,
            r#"<path d="M2 11.2h20l-3.1 6.4a1.6 1.6 0 0 1-1.4.9H6.5a1.6 1.6 0 0 1-1.4-.9z"/>"#
        )),
        "network" => (THIN_OPEN, r#"<rect x="16" y="16" width="6" height="6" rx="1"/><rect x="2" y="16" width="6" height="6" rx="1"/><rect x="9" y="2" width="6" height="6" rx="1"/><path d="M5 16v-3a1 1 0 0 1 1-1h12a1 1 0 0 1 1 1v3"/><path d="M12 12V8"/>"#),
        "activity" => (THIN_OPEN, r#"<path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2"/>"#),
        "pie" => (THIN_OPEN, r#"<path d="M21 12c.55 0 1-.45.95-.99a10 10 0 0 0-8.96-8.96c-.55-.05-.99.4-.99.95v8a1 1 0 0 0 1 1z"/><path d="M21.21 15.89A10 10 0 1 1 8 2.83"/>"#),
        "edit" => (STROKE_OPEN, r#"<path d="M21.17 6.81a1 1 0 0 0-3.99-3.99L3.84 16.17a2 2 0 0 0-.5.83l-1.32 4.35a.5.5 0 0 0 .62.62l4.35-1.32a2 2 0 0 0 .83-.5z"/>"#),
        "heart" => (FILL_OPEN, r#"<path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"/>"#),
        "save" => (STROKE_OPEN, r#"<path d="M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7"/><path d="M7 3v4a1 1 0 0 0 1 1h7"/>"#),
        "maximize" => (STROKE_OPEN, r#"<rect x="5" y="5" width="14" height="14" rx="1.5"/>"#),
        "palette" => (STROKE_OPEN, r#"<circle cx="13.5" cy="6.5" r=".5" fill="black"/><circle cx="17.5" cy="10.5" r=".5" fill="black"/><circle cx="8.5" cy="7.5" r=".5" fill="black"/><circle cx="6.5" cy="12.5" r=".5" fill="black"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.93 0 1.65-.75 1.65-1.69 0-.44-.18-.84-.44-1.13-.29-.29-.44-.65-.44-1.13a1.64 1.64 0 0 1 1.67-1.67h2c3.05 0 5.56-2.5 5.56-5.55C21.97 6.01 17.46 2 12 2z"/>"#),
        "send" => (STROKE_OPEN, r#"<path d="M14.54 21.69a.5.5 0 0 0 .94-.02l6.5-19a.5.5 0 0 0-.64-.64l-19 6.5a.5.5 0 0 0-.02.94l7.93 3.18a2 2 0 0 1 1.11 1.11z"/><path d="m21.85 2.15-10.94 10.94"/>"#),
        "bot" => (STROKE_OPEN, r#"<path d="M12 8V4H8"/><rect width="16" height="12" x="4" y="8" rx="2"/><path d="M2 14h2"/><path d="M20 14h2"/><path d="M15 13v2"/><path d="M9 13v2"/>"#),
        "user" => (STROKE_OPEN, r#"<circle cx="12" cy="8" r="5"/><path d="M20 21a8 8 0 0 0-16 0"/>"#),
        _ => return None,
    })
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let Some(name) = path
            .strip_prefix("icons/")
            .and_then(|p| p.strip_suffix(".svg"))
        else {
            return Ok(None);
        };
        Ok(icon_source(name)
            .map(|(open, body)| Cow::Owned(format!("{open}{body}</svg>").into_bytes())))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
