//! Small native helpers GPUI doesn't expose on macOS.
#![allow(unexpected_cfgs)] // emitted by objc 0.2's msg_send! macro

use gpui::Window;

/// Starts a native window drag from the current mouse-down event, so the
/// custom header behaves like a real title bar.
pub fn start_window_drag(window: &Window) {
    #[cfg(target_os = "macos")]
    unsafe {
        use objc::runtime::Object;
        use objc::{class, msg_send, sel, sel_impl};
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};

        let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
        let RawWindowHandle::AppKit(h) = handle.as_raw() else { return };
        let view = h.ns_view.as_ptr() as *mut Object;
        let ns_window: *mut Object = msg_send![view, window];
        if ns_window.is_null() {
            return;
        }
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let event: *mut Object = msg_send![app, currentEvent];
        if event.is_null() {
            return;
        }
        let _: () = msg_send![ns_window, performWindowDragWithEvent: event];
    }
    #[cfg(not(target_os = "macos"))]
    window.start_window_move();
}

/// Gives the window a unified (taller) native title bar so the traffic
/// lights sit inside it, vertically centered with our 57pt header.
pub fn configure_titlebar(window: &Window) {
    #[cfg(target_os = "macos")]
    unsafe {
        use objc::runtime::{Object, NO};
        use objc::{class, msg_send, sel, sel_impl};
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};

        let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
        let RawWindowHandle::AppKit(h) = handle.as_raw() else { return };
        let view = h.ns_view.as_ptr() as *mut Object;
        let ns_window: *mut Object = msg_send![view, window];
        if ns_window.is_null() {
            return;
        }
        let ident: *mut Object = msg_send![class!(NSString), alloc];
        let ident: *mut Object = msg_send![ident, initWithUTF8String: b"main\0".as_ptr()];
        let toolbar: *mut Object = msg_send![class!(NSToolbar), alloc];
        let toolbar: *mut Object = msg_send![toolbar, initWithIdentifier: ident];
        let _: () = msg_send![toolbar, setShowsBaselineSeparator: NO];
        let _: () = msg_send![ns_window, setToolbar: toolbar];
        // NSWindowToolbarStyleUnified = 1
        let _: () = msg_send![ns_window, setToolbarStyle: 1isize];
    }
}

/// Nudges the window frame so GPUI re-applies the traffic light position
/// against the taller title bar.
pub fn refresh_traffic_lights(window: &Window) {
    #[cfg(target_os = "macos")]
    unsafe {
        use objc::runtime::{Object, YES};
        use objc::{msg_send, sel, sel_impl};
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct R { x: f64, y: f64, w: f64, h: f64 }

        let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
        let RawWindowHandle::AppKit(h) = handle.as_raw() else { return };
        let view = h.ns_view.as_ptr() as *mut Object;
        let ns_window: *mut Object = msg_send![view, window];
        if ns_window.is_null() {
            return;
        }
        let f: R = msg_send![ns_window, frame];
        let bigger = R { w: f.w + 1.0, ..f };
        let _: () = msg_send![ns_window, setFrame: bigger display: YES];
        let _: () = msg_send![ns_window, setFrame: f display: YES];
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

// ---- Cross-platform helpers -------------------------------------------------

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Where preferences and app data live.
pub fn data_dir() -> PathBuf {
    if cfg!(target_os = "macos") {
        home_dir().join("Library/Application Support/Dockyard")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(home_dir)
            .join("Dockyard")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".config"))
            .join("dockyard")
    }
}

pub fn downloads_dir() -> PathBuf {
    let d = home_dir().join("Downloads");
    if d.exists() {
        d
    } else {
        std::env::temp_dir()
    }
}

/// PATH from the user's login shell. Apps launched from Finder/Dock get a
/// minimal PATH that misses Homebrew, npm and ~/.local/bin.
pub fn user_path() -> &'static str {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| {
        let current = std::env::var("PATH").unwrap_or_default();
        #[cfg(unix)]
        {
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
            if let Ok(out) = Command::new(&shell)
                .args(["-lc", "printf '%s' \"$PATH\""])
                .output()
            {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return format!("{p}:{current}");
                }
            }
        }
        current
    })
}

/// Finds an executable on the user's PATH (plus common install locations).
pub fn find_executable(name: &str) -> Option<PathBuf> {
    let sep = if cfg!(windows) { ';' } else { ':' };
    let mut dirs: Vec<PathBuf> = user_path().split(sep).filter(|d| !d.is_empty()).map(PathBuf::from).collect();
    let home = home_dir();
    dirs.extend([
        home.join(".local/bin"),
        home.join(".npm-global/bin"),
        home.join(".claude/local"),
        home.join(".bun/bin"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/usr/bin"),
    ]);
    if let Some(appdata) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(appdata).join("npm"));
    }
    let exts: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat", ""] } else { &[""] };
    for d in dirs {
        for ext in exts {
            let p = d.join(format!("{name}{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// A Command for `program` that also works for Windows .cmd shims.
pub fn command(program: &Path) -> Command {
    let mut c = if cfg!(windows)
        && program.extension().map(|e| e == "cmd" || e == "bat").unwrap_or(false)
    {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(program);
        c
    } else {
        Command::new(program)
    };
    c.env("PATH", user_path());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// Opens a file or folder with the system's default handler.
pub fn open_path(path: &Path) {
    let _ = if cfg!(target_os = "macos") {
        Command::new("open").arg(path).spawn()
    } else if cfg!(windows) {
        Command::new("explorer").arg(path).spawn()
    } else {
        Command::new("xdg-open").arg(path).spawn()
    };
}

/// Shows a file in Finder / Explorer / the file manager.
pub fn reveal(path: &Path) {
    let _ = if cfg!(target_os = "macos") {
        Command::new("open").arg("-R").arg(path).spawn()
    } else if cfg!(windows) {
        Command::new("explorer").arg(format!("/select,{}", path.display())).spawn()
    } else {
        Command::new("xdg-open").arg(path.parent().unwrap_or(path)).spawn()
    };
}

/// Runs a command in a new terminal window (or opens a plain terminal).
pub fn open_terminal(cmd: Option<&str>) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        match cmd {
            Some(cmd) => {
                let script = format!(
                    "tell application \"Terminal\"\n activate\n do script \"{}\"\nend tell",
                    cmd.replace('\\', "\\\\").replace('"', "\\\"")
                );
                Command::new("osascript").arg("-e").arg(script).spawn()?;
            }
            None => {
                Command::new("open").args(["-a", "Terminal"]).spawn()?;
            }
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", "", "cmd"]);
        if let Some(cmd) = cmd {
            c.args(["/K", cmd]);
        }
        c.spawn()?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let terminals: [(&str, &[&str]); 5] = [
            ("x-terminal-emulator", &["-e"]),
            ("gnome-terminal", &["--"]),
            ("konsole", &["-e"]),
            ("xfce4-terminal", &["-x"]),
            ("xterm", &["-e"]),
        ];
        for (term, flag) in terminals {
            if find_executable(term).is_some() {
                let mut c = Command::new(term);
                if let Some(cmd) = cmd {
                    c.args(flag).args(["sh", "-c", cmd]);
                }
                c.spawn()?;
                return Ok(());
            }
        }
        Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no terminal emulator found"))
    }
}

/// Shows a desktop notification (best effort).
pub fn notify(title: &str, message: &str) {
    #[cfg(target_os = "macos")]
    {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!("display notification \"{}\" with title \"{}\"", esc(message), esc(title));
        let _ = Command::new("osascript").arg("-e").arg(script).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("notify-send").args(["-a", "Dockyard", title, message]).spawn();
    }
    #[cfg(windows)]
    {
        let _ = (title, message);
    }
}

/// Adds or removes a login item that starts Dockyard in the menu bar.
pub fn set_launch_at_login(on: bool) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let plist = home_dir().join("Library/LaunchAgents/dev.dockyard.app.plist");
        if !on {
            let _ = std::fs::remove_file(&plist);
            return Ok(());
        }
        let exe = std::env::current_exe()?;
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>dev.dockyard.app</string>
  <key>ProgramArguments</key>
  <array><string>{}</string><string>--background</string></array>
  <key>RunAtLoad</key><true/>
  <key>ProcessType</key><string>Interactive</string>
</dict>
</plist>
"#,
            exe.display()
        );
        if let Some(dir) = plist.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(plist, xml)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = on;
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "only available on macOS for now"))
    }
}
