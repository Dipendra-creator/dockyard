//! Dockyard — a fast, native Docker dashboard built with Rust and GPUI.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod assets;
mod docker;
mod engines;
mod format;
mod migrate;
mod platform;
mod prefs;
mod updater;
mod theme;
mod tray;
mod ui;
mod worker;

use app::*;
use gpui::{
    point, px, size, App, AppContext, Application, Bounds, KeyBinding, Menu, MenuItem,
    TitlebarOptions, WindowBounds, WindowOptions,
};

fn main() {
    Application::new()
        .with_assets(assets::Assets)
        .run(|cx: &mut App| {
            ui::text_input::bind_keys(cx);
            ui::terminal::bind_keys(cx);
            let ctx = Some("App");
            cx.bind_keys([
                KeyBinding::new("secondary-q", Quit, None),
                KeyBinding::new("secondary-w", CloseWindow, None),
                KeyBinding::new("secondary-m", Minimize, None),
                KeyBinding::new("secondary-k", FocusSearch, ctx),
                KeyBinding::new("secondary-f", FocusPageSearch, ctx),
                KeyBinding::new("secondary-r", Refresh, ctx),
                KeyBinding::new("escape", CloseOverlay, ctx),
                KeyBinding::new("secondary-1", GoContainers, ctx),
                KeyBinding::new("secondary-2", GoImages, ctx),
                KeyBinding::new("secondary-3", GoVolumes, ctx),
                KeyBinding::new("secondary-4", GoBuilds, ctx),
                KeyBinding::new("secondary-5", GoHub, ctx),
                KeyBinding::new("secondary-6", GoNetworks, ctx),
                KeyBinding::new("secondary-7", GoActivity, ctx),
                KeyBinding::new("secondary-8", GoDisk, ctx),
                KeyBinding::new("secondary-,", OpenSettings, ctx),
            ]);
            cx.on_action(app::quit);
            cx.set_menus(vec![Menu {
                name: "Dockyard".into(),
                items: vec![MenuItem::action("Quit Dockyard", Quit)],
            }]);
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(1269.), px(780.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Dockyard".into()),
                        appears_transparent: true,
                        traffic_light_position: Some(point(px(9.), px(21.5))),
                    }),
                    window_min_size: Some(size(px(960.), px(560.))),
                    app_id: Some("dev.dockyard.app".into()),
                    ..Default::default()
                },
                |window, cx| cx.new(|cx| AppView::new(window, cx)),
            )
            .expect("failed to open window");
            if !std::env::args().any(|a| a == "--background") {
                cx.activate(true);
            }
        });
}
