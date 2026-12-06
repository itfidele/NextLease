//! NextLease's visual language: a bright, cool workspace (or a deep navy one
//! in dark mode), indigo from the mark as the one accent, mint for money
//! coming in, and tabular figures. Light or dark follows the system.
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};

#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Hsla,
    pub surface: Hsla,
    pub surface_alt: Hsla,
    pub sunken: Hsla,
    pub hover: Hsla,
    pub line: Hsla,
    pub line_strong: Hsla,
    pub ink: Hsla,
    pub ink2: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub chrome: Hsla,
    pub chrome_raised: Hsla,
    pub chrome_line: Hsla,
    pub chrome_ink: Hsla,
    pub chrome_muted: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_soft: Hsla,
    pub accent_ink: Hsla,
    pub good: Hsla,
    pub good_soft: Hsla,
    pub warn: Hsla,
    pub warn_soft: Hsla,
    pub bad: Hsla,
    pub bad_soft: Hsla,
    pub info: Hsla,
    pub info_soft: Hsla,
    pub scrim: Hsla,
    /// Inverse surface for toasts and monograms (dark on light, light on dark).
    pub contrast_bg: Hsla,
    pub contrast_ink: Hsla,
}

pub fn hex(v: u32) -> Hsla {
    rgb(v).into()
}

pub fn hexa(v: u32, a: f32) -> Hsla {
    let mut c: Hsla = rgb(v).into();
    c.a = a;
    c
}

static LIGHT: LazyLock<Palette> = LazyLock::new(|| Palette {
    canvas: hex(0xf4f6fa),
    surface: hex(0xffffff),
    surface_alt: hex(0xf8fafc),
    sunken: hex(0xeef1f6),
    hover: hex(0xf4f6ff),
    line: hex(0xe3e8ef),
    line_strong: hex(0xcfd6e2),
    ink: hex(0x0f172a),
    ink2: hex(0x334155),
    muted: hex(0x64748b),
    faint: hex(0x94a3b8),
    chrome: hex(0xffffff),
    chrome_raised: hex(0xf1f4f9),
    chrome_line: hex(0xe3e8ef),
    chrome_ink: hex(0x0f172a),
    chrome_muted: hex(0x64748b),
    accent: hex(0x3f4cf0),
    accent_hover: hex(0x3340d6),
    accent_soft: hex(0xeceefe),
    accent_ink: hex(0x2c36b8),
    good: hex(0x0e9f6e),
    good_soft: hex(0xe2f5ec),
    warn: hex(0xb7791f),
    warn_soft: hex(0xfcf2dc),
    bad: hex(0xdc2626),
    bad_soft: hex(0xfdecec),
    info: hex(0x0284c7),
    info_soft: hex(0xe0f2fe),
    scrim: hexa(0x0f172a, 0.45),
    contrast_bg: hex(0x0f172a),
    contrast_ink: hex(0xffffff),
});

static DARK: LazyLock<Palette> = LazyLock::new(|| Palette {
    canvas: hex(0x0b1020),
    surface: hex(0x121829),
    surface_alt: hex(0x161d31),
    sunken: hex(0x1b2338),
    hover: hex(0x1a2236),
    line: hex(0x252e45),
    line_strong: hex(0x33405c),
    ink: hex(0xe6eaf2),
    ink2: hex(0xc3cadb),
    muted: hex(0x8d97ad),
    faint: hex(0x5e6882),
    chrome: hex(0x0f1526),
    chrome_raised: hex(0x1a2236),
    chrome_line: hex(0x252e45),
    chrome_ink: hex(0xe6eaf2),
    chrome_muted: hex(0x8d97ad),
    accent: hex(0x6b78ff),
    accent_hover: hex(0x7f8bff),
    accent_soft: hexa(0x6b78ff, 0.16),
    accent_ink: hex(0xaab2ff),
    good: hex(0x34d399),
    good_soft: hexa(0x34d399, 0.14),
    warn: hex(0xfbbf24),
    warn_soft: hexa(0xfbbf24, 0.14),
    bad: hex(0xf87171),
    bad_soft: hexa(0xf87171, 0.14),
    info: hex(0x38bdf8),
    info_soft: hexa(0x38bdf8, 0.14),
    scrim: hexa(0x000000, 0.55),
    contrast_bg: hex(0xe6eaf2),
    contrast_ink: hex(0x0f172a),
});

static DARK_MODE: AtomicBool = AtomicBool::new(false);

pub fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

/// The brand gradient from the NextLease mark (indigo to cyan).
pub const BRAND_FROM: u32 = 0x3f4cf0;
pub const BRAND_TO: u32 = 0x18b9d6;

pub fn pal() -> &'static Palette {
    if is_dark() { &DARK } else { &LIGHT }
}

/// Dark when the system is dark. `NEXTLEASE_APPEARANCE=light|dark` overrides it.
pub fn wants_dark(appearance: WindowAppearance) -> bool {
    match std::env::var("NEXTLEASE_APPEARANCE").ok().as_deref() {
        Some("dark") => true,
        Some("light") => false,
        _ => matches!(appearance, WindowAppearance::Dark | WindowAppearance::VibrantDark),
    }
}

/// Tabular (fixed-width) digits so money columns line up.
pub fn tabular() -> FontFeatures {
    static TNUM: LazyLock<FontFeatures> = LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));
    TNUM.clone()
}

/// Switches the palette for the system appearance and tints the component
/// library (inputs, selects, buttons) to match.
pub fn apply(appearance: WindowAppearance, window: Option<&mut Window>, cx: &mut App) {
    let dark = wants_dark(appearance);
    DARK_MODE.store(dark, Ordering::Relaxed);
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, window, cx);
    let p = *pal();
    let t = Theme::global_mut(cx);
    t.primary = p.accent;
    t.primary_hover = p.accent_hover;
    t.primary_active = p.accent_ink;
    t.primary_foreground = hex(0xffffff);
    t.button_primary = p.accent;
    t.button_primary_hover = p.accent_hover;
    t.button_primary_active = p.accent_ink;
    t.button_primary_foreground = hex(0xffffff);
    t.tokens.primary = p.accent.into();
    t.tokens.primary_hover = p.accent_hover.into();
    t.tokens.primary_active = p.accent_ink.into();
    t.tokens.primary_foreground = hex(0xffffff).into();
    t.tokens.button_primary = p.accent.into();
    t.tokens.button_primary_hover = p.accent_hover.into();
    t.tokens.button_primary_active = p.accent_ink.into();
    t.tokens.button_primary_foreground = hex(0xffffff).into();
    t.tokens.ring = p.accent.into();
    t.ring = p.accent;
    t.background = p.surface;
    t.foreground = p.ink;
    t.popover = if dark { p.surface_alt } else { p.surface };
    t.border = p.line_strong;
    t.input = p.line_strong;
    t.muted_foreground = p.muted;
    t.radius = px(7.);
    t.radius_lg = px(12.);
    cx.refresh_windows();
}
