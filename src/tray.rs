#![allow(unexpected_cfgs)] // emitted by objc 0.2 macros
//! Menu bar icon and menu (macOS), like Docker Desktop's whale menu.
//! Clicks are forwarded to the app as `TrayAction`s over a channel.

use futures::channel::mpsc::UnboundedSender;

#[derive(Clone, Debug, PartialEq)]
pub enum TrayAction {
    Open,
    Settings,
    EngineSettings,
    StartEngine,
    RestartEngine,
    StopEngine,
    SwitchEngine(usize),
    DiskUsage,
    About,
    Feedback,
    DockerHub,
    Docs,
    InstallUpdate,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct TrayState {
    /// e.g. "Docker Desktop engine is running".
    pub status: String,
    pub running: bool,
    pub busy: bool,
    pub can_start: bool,
    pub can_stop: bool,
    /// (name, current, available)
    pub engines: Vec<(String, bool, bool)>,
    pub update: Option<String>,
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use objc::declare::ClassDecl;
    use objc::runtime::{Class, Object, Sel, NO, YES};
    use objc::{class, msg_send, sel, sel_impl};
    use std::cell::{Cell, RefCell};
    use std::sync::{Mutex, Once, OnceLock};

    static TX: OnceLock<Mutex<UnboundedSender<TrayAction>>> = OnceLock::new();

    thread_local! {
        static ITEM: Cell<*mut Object> = const { Cell::new(std::ptr::null_mut()) };
        static TARGET: Cell<*mut Object> = const { Cell::new(std::ptr::null_mut()) };
        static ACTIONS: RefCell<Vec<TrayAction>> = const { RefCell::new(Vec::new()) };
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NSSize {
        w: f64,
        h: f64,
    }

    extern "C" fn on_item(_this: &Object, _sel: Sel, sender: *mut Object) {
        let tag: isize = unsafe { msg_send![sender, tag] };
        let action = ACTIONS.with(|a| a.borrow().get(tag as usize).cloned());
        if let (Some(action), Some(tx)) = (action, TX.get()) {
            let _ = tx.lock().unwrap().unbounded_send(action);
        }
    }

    fn target_class() -> &'static Class {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            let mut decl = ClassDecl::new("DockyardTrayTarget", class!(NSObject)).expect("class");
            unsafe {
                decl.add_method(sel!(onItem:), on_item as extern "C" fn(&Object, Sel, *mut Object));
            }
            decl.register();
        });
        Class::get("DockyardTrayTarget").expect("registered")
    }

    unsafe fn ns_string(s: &str) -> *mut Object {
        let obj: *mut Object = msg_send![class!(NSString), alloc];
        let obj: *mut Object = msg_send![obj, initWithBytes: s.as_ptr() length: s.len() encoding: 4usize];
        msg_send![obj, autorelease]
    }

    pub fn install(tx: UnboundedSender<TrayAction>) {
        let _ = TX.set(Mutex::new(tx));
        unsafe {
            let target: *mut Object = msg_send![target_class(), new];
            TARGET.with(|t| t.set(target));
            let bar: *mut Object = msg_send![class!(NSStatusBar), systemStatusBar];
            let item: *mut Object = msg_send![bar, statusItemWithLength: -1.0f64];
            let _: *mut Object = msg_send![item, retain];
            ITEM.with(|i| i.set(item));
            let button: *mut Object = msg_send![item, button];
            let png = include_bytes!("../assets/tray@2x.png");
            let data: *mut Object = msg_send![class!(NSData), dataWithBytes: png.as_ptr() length: png.len()];
            let image: *mut Object = msg_send![class!(NSImage), alloc];
            let image: *mut Object = msg_send![image, initWithData: data];
            let _: () = msg_send![image, setSize: NSSize { w: 18.0, h: 18.0 }];
            let _: () = msg_send![image, setTemplate: YES];
            let _: () = msg_send![button, setImage: image];
            let _: () = msg_send![button, setToolTip: ns_string("Dockyard")];
        }
        update(&TrayState { status: "Connecting to the engine…".into(), ..Default::default() });
    }

    unsafe fn add_item(
        menu: *mut Object,
        title: &str,
        action: Option<TrayAction>,
        key: &str,
        enabled: bool,
        checked: bool,
    ) -> *mut Object {
        let item: *mut Object = msg_send![class!(NSMenuItem), alloc];
        let item: *mut Object = if let Some(action) = action {
            let tag = ACTIONS.with(|a| {
                let mut a = a.borrow_mut();
                a.push(action);
                a.len() - 1
            });
            let item: *mut Object = msg_send![item, initWithTitle: ns_string(title) action: sel!(onItem:) keyEquivalent: ns_string(key)];
            let _: () = msg_send![item, setTarget: TARGET.with(|t| t.get())];
            let _: () = msg_send![item, setTag: tag as isize];
            item
        } else {
            msg_send![item, initWithTitle: ns_string(title) action: std::ptr::null::<Sel>() keyEquivalent: ns_string("")]
        };
        let _: () = msg_send![item, setEnabled: if enabled { YES } else { NO }];
        if checked {
            let _: () = msg_send![item, setState: 1isize];
        }
        let _: () = msg_send![menu, addItem: item];
        let _: () = msg_send![item, release];
        item
    }

    unsafe fn separator(menu: *mut Object) {
        let sep: *mut Object = msg_send![class!(NSMenuItem), separatorItem];
        let _: () = msg_send![menu, addItem: sep];
    }

    unsafe fn new_menu() -> *mut Object {
        let menu: *mut Object = msg_send![class!(NSMenu), new];
        let _: () = msg_send![menu, setAutoenablesItems: NO];
        menu
    }

    pub fn update(state: &TrayState) {
        let item = ITEM.with(|i| i.get());
        if item.is_null() {
            return;
        }
        ACTIONS.with(|a| a.borrow_mut().clear());
        unsafe {
            let menu = new_menu();
            let dot = if state.running {
                "🟢"
            } else if state.busy {
                "🟠"
            } else {
                "🔴"
            };
            add_item(menu, &format!("{dot}  {}", state.status), None, "", false, false);
            separator(menu);
            add_item(menu, "Open Dockyard", Some(TrayAction::Open), "", true, false);
            separator(menu);
            add_item(menu, "Settings…", Some(TrayAction::Settings), ",", true, false);
            add_item(menu, "Engine settings…", Some(TrayAction::EngineSettings), "", true, false);
            // Switch engine ▸
            let sub = new_menu();
            for (ix, (name, current, available)) in state.engines.iter().enumerate() {
                add_item(sub, name, Some(TrayAction::SwitchEngine(ix)), "", *available || *current, *current);
            }
            let parent = add_item(menu, "Switch engine", None, "", !state.engines.is_empty(), false);
            let _: () = msg_send![parent, setSubmenu: sub];
            let _: () = msg_send![sub, release];
            add_item(menu, "Disk usage & clean up", Some(TrayAction::DiskUsage), "", true, false);
            add_item(menu, "Give feedback", Some(TrayAction::Feedback), "", true, false);
            add_item(menu, "About Dockyard", Some(TrayAction::About), "", true, false);
            separator(menu);
            add_item(menu, "Docker Hub", Some(TrayAction::DockerHub), "", true, false);
            add_item(menu, "Documentation", Some(TrayAction::Docs), "", true, false);
            separator(menu);
            if let Some(v) = &state.update {
                add_item(menu, &format!("Download update ({v})"), Some(TrayAction::InstallUpdate), "", true, false);
            }
            if state.running {
                add_item(menu, "Restart engine", Some(TrayAction::RestartEngine), "", !state.busy, false);
                add_item(menu, "Stop engine", Some(TrayAction::StopEngine), "", state.can_stop && !state.busy, false);
            } else {
                add_item(
                    menu,
                    if state.busy { "Starting engine…" } else { "Start engine" },
                    Some(TrayAction::StartEngine),
                    "",
                    state.can_start && !state.busy,
                    false,
                );
            }
            add_item(menu, "Quit Dockyard", Some(TrayAction::Quit), "q", true, false);
            let _: () = msg_send![item, setMenu: menu];
            let _: () = msg_send![menu, release];
            let button: *mut Object = msg_send![item, button];
            let _: () = msg_send![button, setAppearsDisabled: if state.running { NO } else { YES }];
            let tip = format!("Dockyard — {}", state.status);
            let _: () = msg_send![button, setToolTip: ns_string(&tip)];
        }
    }

    /// Hides the window and the Dock icon, leaving only the menu bar item.
    unsafe fn for_each_window(f: impl Fn(*mut Object)) {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let windows: *mut Object = msg_send![app, windows];
        let n: usize = msg_send![windows, count];
        for i in 0..n {
            let w: *mut Object = msg_send![windows, objectAtIndex: i];
            // Only real app windows (status bar and menu windows can't become main).
            let can_main: objc::runtime::BOOL = msg_send![w, canBecomeMainWindow];
            if can_main == YES {
                f(w);
            }
        }
    }

    pub fn hide_to_menu_bar() {
        unsafe {
            for_each_window(|w| {
                let _: () = msg_send![w, orderOut: std::ptr::null::<Object>()];
            });
            let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
            // NSApplicationActivationPolicyAccessory: no Dock icon.
            let _: bool = msg_send![app, setActivationPolicy: 1isize];
        }
    }

    /// Brings the app (and its Dock icon) back.
    pub fn show_app() {
        unsafe {
            let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
            // NSApplicationActivationPolicyRegular
            let _: bool = msg_send![app, setActivationPolicy: 0isize];
            let _: () = msg_send![app, unhide: std::ptr::null::<Object>()];
            for_each_window(|w| {
                let _: () = msg_send![w, makeKeyAndOrderFront: std::ptr::null::<Object>()];
            });
            let _: () = msg_send![app, activateIgnoringOtherApps: YES];
        }
    }

    pub fn available() -> bool {
        true
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;
    pub fn install(_tx: UnboundedSender<TrayAction>) {}
    pub fn update(_state: &TrayState) {}
    pub fn hide_to_menu_bar() {}
    pub fn show_app() {}
    pub fn available() -> bool {
        false
    }
}

pub use imp::*;
