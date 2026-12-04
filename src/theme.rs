//! Themes. Colors are looked up at render time from the active palette, so
//! switching theme, accent or density re-renders the whole UI instantly.
//! The default palette is sampled from Docker Desktop's dark theme.

use gpui::SharedString;
use std::cell::RefCell;

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct Palette {
    pub header_from: u32,
    pub header_to: u32,
    pub header_search: u32,
    pub header_search_hover: u32,
    pub badge_bg: u32,
    pub kbd_bg: u32,
    pub sidebar_bg: u32,
    pub sidebar_sel: u32,
    pub sidebar_hover: u32,
    pub divider: u32,
    pub content_bg: u32,
    pub surface: u32,
    pub surface_hi: u32,
    pub table_line: u32,
    pub table_head_line: u32,
    pub row_hover: u32,
    pub row_selected: u32,
    pub input_border: u32,
    pub text: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub icon_muted: u32,
    pub placeholder: u32,
    pub status_text: u32,
    pub dash: u32,
    pub green: u32,
    pub red: u32,
    pub orange: u32,
    pub badge_red: u32,
    pub checkbox_border: u32,
    pub toggle_knob: u32,
    pub menu_bg: u32,
    pub menu_border: u32,
    pub menu_hover: u32,
    pub overlay: u32,
    pub code_bg: u32,
    pub code_text: u32,
    pub green_bg: u32,
    pub red_bg: u32,
    pub red_fg: u32,
    pub orange_bg: u32,
    pub card_border: u32,
    pub toast_bg: u32,
    pub dialog_bg: u32,
    pub hover_overlay: u32,
    pub active_overlay: u32,
    pub grid: u32,
    pub light: bool,
}

pub const DOCKER_DARK: Palette = Palette {
    header_from: 0x0a1c53,
    header_to: 0x0d2985,
    header_search: 0x25397e,
    header_search_hover: 0x2c4189,
    badge_bg: 0x324275,
    kbd_bg: 0x253b86,
    sidebar_bg: 0x090b0e,
    sidebar_sel: 0x313235,
    sidebar_hover: 0x1e2023,
    divider: 0x1c1e21,
    content_bg: 0x11151a,
    surface: 0x1a1f26,
    surface_hi: 0x2a313b,
    table_line: 0x313f4d,
    table_head_line: 0x515151,
    row_hover: 0x18202a,
    row_selected: 0x1a2a44,
    input_border: 0x484b4f,
    text: 0xffffff,
    text_secondary: 0xc3c4c6,
    text_muted: 0x7d93a9,
    icon_muted: 0x98aaba,
    placeholder: 0x888a8c,
    status_text: 0xb0bdca,
    dash: 0xacadaf,
    green: 0x49a38d,
    red: 0xd55c67,
    orange: 0xce7a31,
    badge_red: 0xc1414f,
    checkbox_border: 0x54697f,
    toggle_knob: 0x98aaba,
    menu_bg: 0x1f242b,
    menu_border: 0x343b45,
    menu_hover: 0x2b323c,
    overlay: 0x000000a0,
    code_bg: 0x0b0e12,
    code_text: 0xd6dde6,
    green_bg: 0x1f3d37,
    red_bg: 0x4a2228,
    red_fg: 0xf0a0a8,
    orange_bg: 0x4a3420,
    card_border: 0x262d37,
    toast_bg: 0x262c35,
    dialog_bg: 0x1b2028,
    hover_overlay: 0xffffff14,
    active_overlay: 0xffffff24,
    grid: 0x313f4d80,
    light: false,
};

pub const DOCKER_LIGHT: Palette = Palette {
    header_from: 0x0a1c53,
    header_to: 0x1d4fc4,
    header_search: 0x2c4495,
    header_search_hover: 0x344fa6,
    badge_bg: 0x3a4f8f,
    kbd_bg: 0x2c4495,
    sidebar_bg: 0xf3f4f6,
    sidebar_sel: 0xdfe3e9,
    sidebar_hover: 0xe8ebef,
    divider: 0xdde1e6,
    content_bg: 0xffffff,
    surface: 0xf6f8fa,
    surface_hi: 0xe6eaef,
    table_line: 0xe3e7ec,
    table_head_line: 0xc3c9d1,
    row_hover: 0xf2f5f9,
    row_selected: 0xe3edff,
    input_border: 0xc3c9d1,
    text: 0x17191e,
    text_secondary: 0x3b4250,
    text_muted: 0x5d6b7c,
    icon_muted: 0x5d6b7c,
    placeholder: 0x8a929c,
    status_text: 0x4a5563,
    dash: 0x8a929c,
    green: 0x1f8a6d,
    red: 0xc63c4a,
    orange: 0xb4600f,
    badge_red: 0xd03b4b,
    checkbox_border: 0x98a3b0,
    toggle_knob: 0xffffff,
    menu_bg: 0xffffff,
    menu_border: 0xdce1e7,
    menu_hover: 0xeef2f7,
    overlay: 0x0c142166,
    code_bg: 0x161b22,
    code_text: 0xd6dde6,
    green_bg: 0xdcf3ea,
    red_bg: 0xfbe2e5,
    red_fg: 0xb02a38,
    orange_bg: 0xfcecd8,
    card_border: 0xe1e5ea,
    toast_bg: 0xffffff,
    dialog_bg: 0xffffff,
    hover_overlay: 0x0b1f4d12,
    active_overlay: 0x0b1f4d22,
    grid: 0xc3c9d180,
    light: true,
};

pub const MIDNIGHT: Palette = Palette {
    header_from: 0x111114,
    header_to: 0x1d1d24,
    header_search: 0x26262e,
    header_search_hover: 0x2e2e38,
    badge_bg: 0x34343f,
    kbd_bg: 0x2e2e38,
    sidebar_bg: 0x000000,
    sidebar_sel: 0x26262c,
    sidebar_hover: 0x18181c,
    divider: 0x1c1c20,
    content_bg: 0x0b0b0d,
    surface: 0x141418,
    surface_hi: 0x24242b,
    table_line: 0x24242b,
    table_head_line: 0x3a3a44,
    row_hover: 0x15151a,
    row_selected: 0x1b2333,
    input_border: 0x34343c,
    code_bg: 0x050506,
    menu_bg: 0x17171b,
    menu_border: 0x2c2c33,
    menu_hover: 0x232329,
    toast_bg: 0x1d1d22,
    dialog_bg: 0x141418,
    card_border: 0x222228,
    text_muted: 0x8a8f98,
    icon_muted: 0x9da2ab,
    ..DOCKER_DARK
};

pub const NORD: Palette = Palette {
    header_from: 0x3b4252,
    header_to: 0x434c5e,
    header_search: 0x4c566a,
    header_search_hover: 0x55617a,
    badge_bg: 0x4c566a,
    kbd_bg: 0x4c566a,
    sidebar_bg: 0x272c36,
    sidebar_sel: 0x3b4252,
    sidebar_hover: 0x323844,
    divider: 0x3b4252,
    content_bg: 0x2e3440,
    surface: 0x353c4a,
    surface_hi: 0x434c5e,
    table_line: 0x3b4252,
    table_head_line: 0x4c566a,
    row_hover: 0x343a47,
    row_selected: 0x3b4a60,
    input_border: 0x4c566a,
    text: 0xeceff4,
    text_secondary: 0xd8dee9,
    text_muted: 0x9aa5b8,
    icon_muted: 0xaab4c6,
    status_text: 0xc2cad8,
    green: 0xa3be8c,
    red: 0xbf616a,
    orange: 0xd08770,
    code_bg: 0x242933,
    menu_bg: 0x3b4252,
    menu_border: 0x4c566a,
    menu_hover: 0x434c5e,
    toast_bg: 0x3b4252,
    dialog_bg: 0x353c4a,
    card_border: 0x3f4757,
    green_bg: 0x3b4a3f,
    red_bg: 0x4f3a41,
    orange_bg: 0x4f4038,
    ..DOCKER_DARK
};

pub const SOLARIZED: Palette = Palette {
    header_from: 0x00212b,
    header_to: 0x073642,
    header_search: 0x0e4452,
    header_search_hover: 0x135060,
    badge_bg: 0x135060,
    kbd_bg: 0x0e4452,
    sidebar_bg: 0x001e26,
    sidebar_sel: 0x0e3a46,
    sidebar_hover: 0x062c36,
    divider: 0x0a3440,
    content_bg: 0x002b36,
    surface: 0x073642,
    surface_hi: 0x0e4452,
    table_line: 0x0e4452,
    table_head_line: 0x2a5a66,
    row_hover: 0x04313d,
    row_selected: 0x0b4256,
    input_border: 0x2a5a66,
    text: 0xfdf6e3,
    text_secondary: 0xeee8d5,
    text_muted: 0x93a1a1,
    icon_muted: 0x93a1a1,
    status_text: 0xb3c0c0,
    green: 0x859900,
    red: 0xdc322f,
    orange: 0xcb4b16,
    code_bg: 0x00212b,
    menu_bg: 0x073642,
    menu_border: 0x0e4452,
    menu_hover: 0x0e4452,
    toast_bg: 0x073642,
    dialog_bg: 0x073642,
    card_border: 0x0e4452,
    ..DOCKER_DARK
};

pub const THEMES: [(&str, &str, Palette); 5] = [
    ("docker-dark", "Docker Dark", DOCKER_DARK),
    ("docker-light", "Docker Light", DOCKER_LIGHT),
    ("midnight", "Midnight", MIDNIGHT),
    ("nord", "Nord", NORD),
    ("solarized", "Solarized", SOLARIZED),
];

pub const ACCENTS: [(&str, &str, u32); 6] = [
    ("blue", "Blue", 0x4684f7),
    ("purple", "Purple", 0x9b6cff),
    ("teal", "Teal", 0x22b5a7),
    ("green", "Green", 0x3fb950),
    ("orange", "Orange", 0xf0883e),
    ("pink", "Pink", 0xe85aad),
];

pub const UI_FONTS: [(&str, &str); 5] = [
    (".SystemUIFont", "System"),
    ("Helvetica Neue", "Helvetica Neue"),
    ("Avenir Next", "Avenir Next"),
    ("Inter", "Inter"),
    ("Georgia", "Georgia"),
];

pub const MONO_FONTS: [&str; 6] = ["Menlo", "SF Mono", "Monaco", "JetBrains Mono", "Fira Code", "Courier New"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderStyle {
    Gradient,
    Solid,
    Plain,
}

struct Active {
    p: Palette,
    accent: u32,
    header: HeaderStyle,
    compact: bool,
    ui_font: SharedString,
    mono: SharedString,
    code_size: f32,
}

thread_local! {
    static ACTIVE: RefCell<Active> = RefCell::new(Active {
        p: DOCKER_DARK,
        accent: 0x4684f7,
        header: HeaderStyle::Gradient,
        compact: false,
        ui_font: ".SystemUIFont".into(),
        mono: default_mono().into(),
        code_size: 12.5,
    });
}

fn default_mono() -> &'static str {
    if cfg!(target_os = "macos") {
        "Menlo"
    } else if cfg!(windows) {
        "Consolas"
    } else {
        "DejaVu Sans Mono"
    }
}

/// Applies appearance settings (called at startup and when they change).
pub fn apply(theme: &str, accent: &str, header: &str, compact: bool, ui_font: &str, mono: &str, code_size: f32) {
    let p = THEMES.iter().find(|t| t.0 == theme).map(|t| t.2).unwrap_or(DOCKER_DARK);
    let accent = ACCENTS.iter().find(|a| a.0 == accent).map(|a| a.2).unwrap_or(0x4684f7);
    let header = match header {
        "solid" => HeaderStyle::Solid,
        "plain" => HeaderStyle::Plain,
        _ => HeaderStyle::Gradient,
    };
    let mono = if mono.is_empty() { default_mono() } else { mono };
    ACTIVE.with(|a| {
        *a.borrow_mut() = Active {
            p,
            accent,
            header,
            compact,
            ui_font: if ui_font.is_empty() { ".SystemUIFont".into() } else { ui_font.to_string().into() },
            mono: mono.to_string().into(),
            code_size: code_size.clamp(10.0, 18.0),
        }
    });
}

fn with<R>(f: impl FnOnce(&Active) -> R) -> R {
    ACTIVE.with(|a| f(&a.borrow()))
}

/// Mixes two RGB colors; `t` = 0 gives `a`, 1 gives `b`.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |c: u32, s: u32| ((c >> s) & 0xff) as f32;
    let m = |s: u32| ((ch(a, s) * (1.0 - t) + ch(b, s) * t).round() as u32) << s;
    m(16) | m(8) | m(0)
}

macro_rules! palette_colors {
    ($($name:ident => $field:ident),* $(,)?) => {
        $(
            #[allow(non_snake_case)]
            #[inline]
            pub fn $name() -> u32 {
                with(|a| a.p.$field)
            }
        )*
    };
}

palette_colors! {
    BADGE_BG => badge_bg,
    KBD_BG => kbd_bg,
    SIDEBAR_BG => sidebar_bg,
    SIDEBAR_SEL => sidebar_sel,
    SIDEBAR_HOVER => sidebar_hover,
    DIVIDER => divider,
    CONTENT_BG => content_bg,
    SURFACE => surface,
    SURFACE_HI => surface_hi,
    TABLE_LINE => table_line,
    TABLE_HEAD_LINE => table_head_line,
    ROW_HOVER => row_hover,
    INPUT_BORDER => input_border,
    TEXT => text,
    TEXT_SECONDARY => text_secondary,
    TEXT_MUTED => text_muted,
    ICON_MUTED => icon_muted,
    PLACEHOLDER => placeholder,
    STATUS_TEXT => status_text,
    DASH => dash,
    GREEN => green,
    RED => red,
    ORANGE => orange,
    BADGE_RED => badge_red,
    CHECKBOX_BORDER => checkbox_border,
    TOGGLE_KNOB => toggle_knob,
    MENU_BG => menu_bg,
    MENU_BORDER => menu_border,
    MENU_HOVER => menu_hover,
    OVERLAY => overlay,
    CODE_BG => code_bg,
    CODE_TEXT => code_text,
    GREEN_BG => green_bg,
    RED_BG => red_bg,
    RED_FG => red_fg,
    ORANGE_BG => orange_bg,
    CARD_BORDER => card_border,
    TOAST_BG => toast_bg,
    DIALOG_BG => dialog_bg,
    HOVER_OVERLAY => hover_overlay,
    ACTIVE_OVERLAY => active_overlay,
    GRID => grid,
}

// ---- Accent-derived colors -----------------------------------------------------

#[allow(non_snake_case)]
pub fn BLUE() -> u32 {
    with(|a| a.accent)
}
#[allow(non_snake_case)]
pub fn INPUT_FOCUS() -> u32 {
    BLUE()
}
#[allow(non_snake_case)]
pub fn BLUE_HOVER() -> u32 {
    with(|a| if a.p.light { mix(a.accent, 0x000000, 0.12) } else { mix(a.accent, 0xffffff, 0.22) })
}
#[allow(non_snake_case)]
pub fn BETA_TEXT() -> u32 {
    with(|a| if a.p.light { a.accent } else { mix(a.accent, 0xffffff, 0.25) })
}
#[allow(non_snake_case)]
pub fn BETA_BG() -> u32 {
    with(|a| mix(a.p.content_bg, a.accent, if a.p.light { 0.12 } else { 0.22 }))
}
#[allow(non_snake_case)]
pub fn ROW_SELECTED() -> u32 {
    with(|a| mix(a.p.content_bg, a.accent, if a.p.light { 0.1 } else { 0.16 }))
}
#[allow(non_snake_case)]
pub fn SELECTED_BG() -> u32 {
    with(|a| mix(a.p.surface, a.accent, if a.p.light { 0.16 } else { 0.28 }))
}
#[allow(non_snake_case)]
pub fn TOGGLE_ON() -> u32 {
    with(|a| mix(a.p.content_bg, a.accent, 0.55))
}
/// Accent color with the given alpha, as 0xRRGGBBAA.
pub fn accent_alpha(alpha: u32) -> u32 {
    (BLUE() << 8) | (alpha & 0xff)
}
#[allow(non_snake_case)]
pub fn RED_HOVER() -> u32 {
    mix(RED(), 0xffffff, 0.15)
}

// ---- Header (follows the header style setting) -------------------------------

#[allow(non_snake_case)]
pub fn HEADER_FROM() -> u32 {
    with(|a| match a.header {
        HeaderStyle::Plain => a.p.sidebar_bg,
        _ => a.p.header_from,
    })
}
#[allow(non_snake_case)]
pub fn HEADER_TO() -> u32 {
    with(|a| match a.header {
        HeaderStyle::Gradient => a.p.header_to,
        HeaderStyle::Solid => a.p.header_from,
        HeaderStyle::Plain => a.p.sidebar_bg,
    })
}
#[allow(non_snake_case)]
pub fn HEADER_SEARCH() -> u32 {
    with(|a| if a.header == HeaderStyle::Plain { a.p.surface_hi } else { a.p.header_search })
}
#[allow(non_snake_case)]
pub fn HEADER_SEARCH_HOVER() -> u32 {
    with(|a| if a.header == HeaderStyle::Plain { a.p.menu_hover } else { a.p.header_search_hover })
}
/// Text/icon color on the header.
#[allow(non_snake_case)]
pub fn HEADER_FG() -> u32 {
    with(|a| if a.header == HeaderStyle::Plain { a.p.text } else { 0xffffff })
}
pub fn header_is_plain() -> bool {
    with(|a| a.header == HeaderStyle::Plain)
}
pub fn is_light() -> bool {
    with(|a| a.p.light)
}

// ---- Typography and density -------------------------------------------------------

#[allow(non_snake_case)]
pub fn MONO() -> SharedString {
    with(|a| a.mono.clone())
}
pub fn ui_font() -> SharedString {
    with(|a| a.ui_font.clone())
}
pub fn code_size() -> f32 {
    with(|a| a.code_size)
}
#[allow(non_snake_case)]
pub fn ROW_H() -> f32 {
    with(|a| if a.compact { 30.0 } else { 36.5 })
}

pub const HEADER_H: f32 = 57.0;
/// Space reserved for the macOS traffic lights at the left of the header.
pub const TITLEBAR_INSET: f32 = if cfg!(target_os = "macos") { 80.0 } else { 16.0 };
pub const SIDEBAR_W: f32 = 232.0;
pub const FOOTER_H: f32 = 23.0;
pub const CONTENT_PAD_X: f32 = 30.0;
