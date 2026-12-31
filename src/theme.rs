//! Themes. AbleCraft's own look stays the first theme; the others are the Craft suite's
//! colour schemes (AudioCraft, PhotoCraft, VectorCraft — the person's own apps, MIT licence;
//! the colour values come from AudioCraft's `theme.rs`).
//!
//! AbleCraft draws its surfaces in greys (24 for button wells, 36/42 for fields and panels, 54
//! for the window, 72 for raised parts, 150/176/212 for dim text, icons and text). Every grey
//! goes through [`g`], which maps it onto the chosen theme's tones, so the whole interface
//! follows the theme without each drawing knowing about it. The default theme maps every grey
//! to itself.

use egui::{Color32, CornerRadius, FontId, Rect, Sense, Stroke, pos2, vec2};
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};

/// A Craft-suite colour scheme: the surfaces and text it is drawn with.
#[derive(Clone, Copy)]
struct Craft {
    dark: bool,
    chrome: (u8, u8, u8),
    canvas: (u8, u8, u8),
    card: (u8, u8, u8),
    border: (u8, u8, u8),
    field: (u8, u8, u8),
    field_border: (u8, u8, u8),
    hover: (u8, u8, u8),
    pressed: (u8, u8, u8),
    text: (u8, u8, u8),
    text_dim: (u8, u8, u8),
    accent: (u8, u8, u8),
    tab_strip: (u8, u8, u8),
}

const fn hex(v: u32) -> (u8, u8, u8) {
    ((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// (name, the app it comes from, colours). Index 0 is AbleCraft's own look (no Craft colours).
const THEMES: [(&str, &str, Option<Craft>); 25] = [
    ("AbleCraft", "AbleCraft", None),
    (
        "AudioCraft",
        "AudioCraft",
        Some(Craft {
            dark: true,
            chrome: (29, 29, 29),
            canvas: (26, 26, 26),
            card: (35, 35, 35),
            border: (66, 66, 66),
            field: (48, 48, 48),
            field_border: (72, 72, 72),
            hover: (62, 62, 62),
            pressed: (54, 54, 54),
            text: (240, 240, 240),
            text_dim: (170, 170, 170),
            accent: (45, 140, 235),
            tab_strip: (27, 27, 27),
        }),
    ),
    (
        "AudioCraft Charcoal",
        "AudioCraft",
        Some(Craft {
            dark: true,
            chrome: (22, 22, 22),
            canvas: (20, 20, 20),
            card: (28, 28, 28),
            border: (58, 58, 58),
            field: (40, 40, 40),
            field_border: (64, 64, 64),
            hover: (52, 52, 52),
            pressed: (46, 46, 46),
            text: (232, 232, 232),
            text_dim: (145, 145, 145),
            accent: (45, 135, 220),
            tab_strip: (20, 20, 20),
        }),
    ),
    ("Pro (Dark)", "PhotoCraft", Some(Craft { dark: true, chrome: (50, 50, 50), canvas: (40, 40, 40), card: (50, 50, 50), border: (30, 30, 30), field: (36, 36, 36), field_border: (74, 74, 74), hover: (66, 66, 66), pressed: (78, 78, 78), text: (222, 222, 222), text_dim: (178, 178, 178), accent: (55, 142, 240), tab_strip: (38, 38, 38) })),
    ("Pro (Medium Gray)", "PhotoCraft", Some(Craft { dark: true, chrome: (83, 83, 83), canvas: (40, 40, 40), card: (83, 83, 83), border: (66, 66, 66), field: (69, 69, 69), field_border: (104, 104, 104), hover: (98, 98, 98), pressed: (112, 112, 112), text: (238, 238, 238), text_dim: (212, 212, 212), accent: (55, 142, 240), tab_strip: (74, 74, 74) })),
    ("Pro (Light Gray)", "PhotoCraft", Some(Craft { dark: false, chrome: (184, 184, 184), canvas: (160, 160, 160), card: (184, 184, 184), border: (160, 160, 160), field: (214, 214, 214), field_border: (140, 140, 140), hover: (198, 198, 198), pressed: (170, 170, 170), text: (20, 20, 20), text_dim: (52, 52, 52), accent: (55, 142, 240), tab_strip: (170, 170, 170) })),
    ("Pro (Light)", "PhotoCraft", Some(Craft { dark: false, chrome: (240, 240, 240), canvas: (214, 214, 214), card: (240, 240, 240), border: (214, 214, 214), field: (255, 255, 255), field_border: (186, 186, 186), hover: (226, 226, 226), pressed: (206, 206, 206), text: (20, 20, 20), text_dim: (64, 64, 64), accent: (55, 142, 240), tab_strip: (226, 226, 226) })),
    ("Studio (Dark)", "PhotoCraft", Some(Craft { dark: true, chrome: (20, 20, 21), canvas: (14, 14, 15), card: (26, 26, 28), border: (40, 40, 44), field: (35, 35, 38), field_border: (52, 52, 57), hover: (44, 44, 48), pressed: (56, 56, 62), text: (236, 236, 240), text_dim: (150, 150, 158), accent: (139, 124, 246), tab_strip: (17, 17, 18) })),
    ("Studio (Light)", "PhotoCraft", Some(Craft { dark: false, chrome: (246, 246, 248), canvas: (226, 226, 230), card: (252, 252, 253), border: (222, 222, 228), field: (242, 242, 245), field_border: (214, 214, 220), hover: (232, 232, 237), pressed: (220, 220, 226), text: (24, 24, 28), text_dim: (96, 96, 106), accent: (108, 92, 231), tab_strip: (240, 240, 243) })),
    ("Classic", "PhotoCraft", Some(Craft { dark: false, chrome: (212, 208, 200), canvas: (128, 128, 128), card: (212, 208, 200), border: (128, 128, 128), field: (255, 255, 255), field_border: (128, 128, 128), hover: (226, 222, 214), pressed: (190, 186, 178), text: (0, 0, 0), text_dim: (64, 64, 64), accent: (10, 36, 106), tab_strip: (212, 208, 200) })),
    ("Solarized Dark", "PhotoCraft", Some(Craft { dark: true, chrome: (7, 54, 66), canvas: (0, 43, 54), card: (7, 54, 66), border: (0, 37, 47), field: (0, 37, 47), field_border: (21, 80, 95), hover: (14, 74, 90), pressed: (18, 89, 107), text: (147, 161, 161), text_dim: (110, 130, 136), accent: (38, 139, 210), tab_strip: (0, 37, 47) })),
    ("Adwaita (Light)", "PhotoCraft", Some(Craft { dark: false, chrome: (255, 255, 255), canvas: (222, 222, 223), card: (255, 255, 255), border: (218, 218, 221), field: (235, 235, 237), field_border: (218, 218, 221), hover: (226, 226, 229), pressed: (212, 212, 216), text: (50, 50, 54), text_dim: (100, 100, 104), accent: (53, 132, 228), tab_strip: (235, 235, 237) })),
    ("Adwaita (Dark)", "PhotoCraft", Some(Craft { dark: true, chrome: (46, 46, 50), canvas: (29, 29, 32), card: (54, 54, 58), border: (64, 64, 68), field: (64, 64, 68), field_border: (76, 76, 80), hover: (72, 72, 76), pressed: (86, 86, 90), text: (255, 255, 255), text_dim: (192, 192, 194), accent: (53, 132, 228), tab_strip: (34, 34, 38) })),
    ("Breeze Light", "PhotoCraft", Some(Craft { dark: false, chrome: (219, 222, 226), canvas: (219, 222, 226), card: (236, 238, 241), border: (203, 208, 213), field: (249, 250, 252), field_border: (184, 191, 198), hover: (226, 230, 235), pressed: (208, 214, 221), text: (33, 37, 42), text_dim: (54, 63, 72), accent: (58, 172, 232), tab_strip: (224, 227, 231) })),
    ("Breeze Dark", "PhotoCraft", Some(Craft { dark: true, chrome: (38, 42, 48), canvas: (17, 20, 24), card: (29, 33, 38), border: (52, 56, 61), field: (38, 42, 48), field_border: (68, 73, 79), hover: (50, 54, 59), pressed: (58, 63, 69), text: (250, 251, 253), text_dim: (200, 206, 213), accent: (58, 172, 232), tab_strip: (26, 29, 34) })),
    ("Soft Dark", "PhotoCraft", Some(Craft { dark: true, chrome: (58, 58, 68), canvas: (40, 40, 48), card: (54, 54, 64), border: (70, 70, 82), field: (64, 64, 75), field_border: (84, 84, 98), hover: (68, 68, 80), pressed: (74, 74, 88), text: (238, 238, 246), text_dim: (212, 212, 224), accent: (138, 154, 232), tab_strip: (47, 47, 56) })),
    ("Soft Light", "PhotoCraft", Some(Craft { dark: false, chrome: (232, 230, 236), canvas: (218, 216, 224), card: (240, 238, 243), border: (208, 205, 215), field: (250, 249, 252), field_border: (190, 187, 201), hover: (228, 226, 234), pressed: (212, 209, 221), text: (44, 42, 56), text_dim: (62, 60, 76), accent: (110, 128, 216), tab_strip: (226, 224, 231) })),
    ("Dark", "VectorCraft", Some(Craft { dark: true, chrome: hex(0x0b0d12), canvas: hex(0x101217), card: hex(0x181b22), border: hex(0x06070a), field: hex(0x0f1116), field_border: hex(0x2c323e), hover: hex(0x262b35), pressed: hex(0x2f3541), text: hex(0xdfe4ec), text_dim: hex(0x969faf), accent: hex(0xf06a52), tab_strip: hex(0x0f1116) })),
    ("Charcoal", "VectorCraft", Some(Craft { dark: true, chrome: hex(0x1b1f27), canvas: hex(0x1e222a), card: hex(0x272c36), border: hex(0x11141a), field: hex(0x1a1e26), field_border: hex(0x3a414e), hover: hex(0x353c49), pressed: hex(0x3d4553), text: hex(0xe4e9f1), text_dim: hex(0x99a2b2), accent: hex(0xf06a52), tab_strip: hex(0x1e222a) })),
    ("Medium Light", "VectorCraft", Some(Craft { dark: false, chrome: hex(0xc4cad4), canvas: hex(0xb9c0cb), card: hex(0xd3d8e0), border: hex(0xa9b0bc), field: hex(0xe9ecf1), field_border: hex(0x9aa2b0), hover: hex(0xc5ccd6), pressed: hex(0xb6bec9), text: hex(0x1b1f27), text_dim: hex(0x4a5160), accent: hex(0xd9472f), tab_strip: hex(0xc4cad4) })),
    ("Light", "VectorCraft", Some(Craft { dark: false, chrome: hex(0xe6e9ee), canvas: hex(0xdfe3e9), card: hex(0xf3f5f8), border: hex(0xd0d5dd), field: hex(0xffffff), field_border: hex(0xc3c9d3), hover: hex(0xe3e7ed), pressed: hex(0xd5dbe3), text: hex(0x1b1f27), text_dim: hex(0x58606e), accent: hex(0xd9472f), tab_strip: hex(0xe6e9ee) })),
    ("Classic (Dark)", "VectorCraft", Some(Craft { dark: true, chrome: hex(0x262626), canvas: hex(0x1e1e1e), card: hex(0x323232), border: hex(0x1b1b1b), field: hex(0x1f1f1f), field_border: hex(0x464646), hover: hex(0x444444), pressed: hex(0x1d1d1d), text: hex(0xd8d8d8), text_dim: hex(0xa8a8a8), accent: hex(0x378ef0), tab_strip: hex(0x282828) })),
    ("Classic (Medium Dark)", "VectorCraft", Some(Craft { dark: true, chrome: hex(0x464646), canvas: hex(0x333333), card: hex(0x535353), border: hex(0x383838), field: hex(0x454545), field_border: hex(0x5f5f5f), hover: hex(0x606060), pressed: hex(0x303030), text: hex(0xd1d1d1), text_dim: hex(0xb0b0b0), accent: hex(0x378ef0), tab_strip: hex(0x424242) })),
    ("Classic (Medium Light)", "VectorCraft", Some(Craft { dark: false, chrome: hex(0xa9a9a9), canvas: hex(0xa0a0a0), card: hex(0xb8b8b8), border: hex(0x969696), field: hex(0xd6d6d6), field_border: hex(0x8c8c8c), hover: hex(0xc8c8c8), pressed: hex(0x969696), text: hex(0x1f1f1f), text_dim: hex(0x3c3c3c), accent: hex(0x1473e6), tab_strip: hex(0xa6a6a6) })),
    ("Classic (Light)", "VectorCraft", Some(Craft { dark: false, chrome: hex(0xe4e4e4), canvas: hex(0xdcdcdc), card: hex(0xf0f0f0), border: hex(0xcfcfcf), field: hex(0xffffff), field_border: hex(0xb4b4b4), hover: hex(0xdddddd), pressed: hex(0xcdcdcd), text: hex(0x1f1f1f), text_dim: hex(0x4b4b4b), accent: hex(0x1473e6), tab_strip: hex(0xdddddd) })),
];

/// AbleCraft's own accent (the orange of its activators and lit buttons).
const ABLE_ACCENT: Color32 = Color32::from_rgb(255, 173, 86);

fn c3(c: (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Relative luminance (WCAG 2).
fn luminance(c: Color32) -> f32 {
    let f = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}

/// WCAG contrast ratio of two colours (1 to 21).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// `fg` moved toward white (dark themes) or black (light ones) until it reaches `min`
/// contrast on every surface in `bgs`.
fn lift(fg: Color32, bgs: &[Color32], min: f32, dark: bool) -> Color32 {
    let target = if dark { Color32::WHITE } else { Color32::BLACK };
    let ok = |c: Color32| bgs.iter().all(|b| contrast(c, *b) >= min);
    (0..=20).map(|k| lerp(fg, target, k as f32 / 20.0)).find(|c| ok(*c)).unwrap_or(target)
}

/// The 256-step tone map of a theme: AbleCraft grey level -> the theme's colour.
fn ramp(c: &Craft) -> [Color32; 256] {
    let black = Color32::BLACK;
    let strong = if c.dark { Color32::WHITE } else { Color32::from_rgb(10, 10, 12) };
    let (card, canvas, field) = (c3(c.card), c3(c.canvas), c3(c.field));
    let surfaces = [card, canvas, c3(c.chrome), c3(c.tab_strip), field];
    let text = lift(c3(c.text), &surfaces, 4.5, c.dark);
    let dim = lift(c3(c.text_dim), &surfaces, 3.0, c.dark);
    // anchors: (AbleCraft grey, theme colour), interpolated in between
    let anchors: [(u8, Color32); 13] = [
        (0, if c.dark { lerp(c3(c.border), black, 0.5) } else { lerp(c3(c.field_border), black, 0.35) }),
        // button wells, slot squares and input fields: in light themes a soft grey so they
        // still show on the white cards
        (24, if c.dark { lerp(c3(c.border), field, 0.3) } else { lerp(c3(c.field_border), field, 0.45) }),
        (36, if c.dark { field } else { c3(c.tab_strip) }),
        (42, canvas),
        (54, card),
        (64, lerp(card, c3(c.hover), 0.5)),
        (72, c3(c.hover)),
        (96, c3(c.pressed)),
        (120, c3(c.field_border)),
        (150, dim),
        (176, lerp(dim, text, 0.45)),
        (212, text),
        (255, strong),
    ];
    let mut out = [Color32::BLACK; 256];
    for (lvl, o) in out.iter_mut().enumerate() {
        let i = anchors.iter().rposition(|(a, _)| *a as usize <= lvl).unwrap_or(0);
        let (a0, c0) = anchors[i];
        *o = match anchors.get(i + 1) {
            Some(&(a1, c1)) => lerp(c0, c1, (lvl as f32 - a0 as f32) / (a1 as f32 - a0 as f32).max(1.0)),
            None => c0,
        };
    }
    out
}

/// The most separation from the panels a grey is pushed to: lines, wells and squares up to 3:1;
/// fills above the panels (hovered, pressed, selected) only to 1.3:1, so a light theme's
/// selected column stays light.
fn floor_cap(l: u8) -> f32 {
    if l > 58 { 1.3 } else { 3.0 }
}

/// The contrast AbleCraft's own greys `a` and `b` have with each other.
fn own_contrast(a: u8, b: u8) -> f32 {
    contrast(Color32::from_rgb(a, a, a), Color32::from_rgb(b, b, b))
}

/// What isn't text - clip slot squares, wells, fields, dividers, meter and knob tracks, hovered
/// and pressed fills - keeps at least the separation from the panels (levels 42 and 54) it has in
/// AbleCraft's own look. A Craft theme's colours can put them on the panel colour itself (a light
/// theme's slot squares were 1.03:1 on its panels, against 1.24:1 in AbleCraft's look), and then
/// they vanish. A grey that falls short moves away from the panels (toward black in light
/// themes, toward white in dark ones, or the way it already leans) until it reaches that
/// separation, at most 3:1.
fn separate_from_panels(r: &mut [Color32; 256], dark: bool) {
    let panels = [(42u8, r[42]), (54u8, r[54])];
    for l in (0u8..=140).filter(|l| !(38..=58).contains(l)) {
        let want = |p: u8| own_contrast(l, p).min(floor_cap(l));
        // raised fills (hovered, pressed, a selected column) sit on the card panel (54); wells,
        // lines and squares on both
        let on = |p: u8| l < 58 || p == 54;
        let ok = |c: Color32| panels.iter().filter(|(p, _)| on(*p)).all(|&(p, bg)| contrast(c, bg) >= want(p) - 0.005);
        let c = r[l as usize];
        if ok(c) {
            continue;
        }
        // away from the panels: the way the grey already leans from the nearer panel, else the
        // theme's own direction for deeper (darker in light themes) or raised greys
        let near = if l < 48 { r[42] } else { r[54] };
        let (lc, ln) = (luminance(c), luminance(near));
        let darker = if (lc - ln).abs() > 0.01 { lc < ln } else { !dark || l < 42 };
        let target = if darker { Color32::BLACK } else { Color32::WHITE };
        r[l as usize] = (1..=40).map(|k| lerp(c, target, k as f32 / 40.0)).find(|c| ok(*c)).unwrap_or(target);
    }
}

struct Built {
    ramp: [Color32; 256],
    accent: Color32,
    dark: bool,
}

fn built() -> &'static [Built] {
    static ALL: std::sync::LazyLock<Vec<Built>> = std::sync::LazyLock::new(|| {
        THEMES
            .iter()
            .map(|(_, _, c)| match c {
                None => {
                    let mut r = [Color32::BLACK; 256];
                    for (i, o) in r.iter_mut().enumerate() {
                        *o = Color32::from_rgb(i as u8, i as u8, i as u8);
                    }
                    Built { ramp: r, accent: ABLE_ACCENT, dark: true }
                }
                Some(c) => {
                    let mut r = ramp(c);
                    // (first the controls stand apart from the panels, then the labels on them
                    // are made to read)
                    separate_from_panels(&mut r, c.dark);
                    // labels (the text tones) always read on the theme's buttons, fields and
                    // hovered buttons: lifted toward white or black where a theme falls short
                    let surfaces = [r[24], r[30], r[36], r[44], r[54], r[64], r[72]];
                    for l in 185..=255usize {
                        for bg in surfaces {
                            r[l] = readable(r[l], bg, 4.5);
                        }
                    }
                    // dim text and icons (the tones below the labels) at 3:1 on the same surfaces
                    for l in 145..185usize {
                        for bg in surfaces {
                            r[l] = readable(r[l], bg, 3.0);
                        }
                    }
                    // the accent stays visible on the theme's panels
                    let accent = lift(c3(c.accent), &[c3(c.card), c3(c.canvas)], 2.5, c.dark);
                    Built { ramp: r, accent, dark: c.dark }
                }
            })
            .collect()
    });
    &ALL
}

/// The theme in use, and Appearance > Brightness (-1..1) and Saturation (0..1.5) as f32 bits.
struct InUse {
    theme: AtomicU8,
    brightness: AtomicU32,
    saturation: AtomicU32,
}

impl InUse {
    const fn new() -> Self {
        Self { theme: AtomicU8::new(0), brightness: AtomicU32::new(0), saturation: AtomicU32::new(0x3f80_0000) }
    }
}

#[cfg(not(test))]
static IN_USE: InUse = InUse::new();

#[cfg(not(test))]
fn in_use<R>(f: impl FnOnce(&InUse) -> R) -> R {
    f(&IN_USE)
}

/// Each test has its own: making an App sets them, and took a test through the themes back to the
/// first one halfway (#1479).
#[cfg(test)]
fn in_use<R>(f: impl FnOnce(&InUse) -> R) -> R {
    thread_local!(static IN_USE: InUse = const { InUse::new() });
    IN_USE.with(f)
}

pub fn count() -> usize {
    THEMES.len()
}

pub fn name(i: usize) -> &'static str {
    THEMES.get(i).map(|t| t.0).unwrap_or("AbleCraft")
}

/// The app a theme comes from (AbleCraft, AudioCraft, PhotoCraft, VectorCraft).
pub fn maker(i: usize) -> &'static str {
    THEMES.get(i).map(|t| t.1).unwrap_or("AbleCraft")
}

/// Whether theme `i` is a dark one.
pub fn dark_at(i: usize) -> bool {
    built().get(i).map(|b| b.dark).unwrap_or(true)
}

/// The full name shown in lists: "PhotoCraft Pro (Dark)".
pub fn full_name(i: usize) -> String {
    let (n, m) = (name(i), maker(i));
    if n.starts_with(m) { n.to_string() } else { format!("{m} {n}") }
}

/// Finds a theme by its full name (as saved in the preferences); unknown names give 0.
pub fn index_of(full: &str) -> usize {
    (0..count()).find(|&i| full_name(i) == full).unwrap_or(0)
}

pub fn set(i: usize) {
    in_use(|u| u.theme.store(if i < count() { i as u8 } else { 0 }, Ordering::Relaxed));
}

pub fn current() -> usize {
    in_use(|u| u.theme.load(Ordering::Relaxed)) as usize
}

/// AbleCraft's own look (greys exactly as drawn, light drop-down menus).
pub fn is_own() -> bool {
    current() == 0
}

pub fn is_dark() -> bool {
    built()[current()].dark
}

/// Sets the Appearance trims that apply over every theme.
pub fn set_adjust(brightness: f32, saturation: f32) {
    let b = if brightness.is_finite() { brightness.clamp(-1.0, 1.0) } else { 0.0 };
    let s = if saturation.is_finite() { saturation.clamp(0.0, 1.5) } else { 1.0 };
    in_use(|u| {
        u.brightness.store(b.to_bits(), Ordering::Relaxed);
        u.saturation.store(s.to_bits(), Ordering::Relaxed);
    });
}

pub(crate) fn adjust_now() -> (f32, f32) {
    in_use(|u| (f32::from_bits(u.brightness.load(Ordering::Relaxed)), f32::from_bits(u.saturation.load(Ordering::Relaxed))))
}

/// `c` with its colourfulness scaled by `s` (0 = grey, 1 = as is).
fn saturate(c: Color32, s: f32) -> Color32 {
    let l = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    let f = |v: u8| (l + (v as f32 - l) * s).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

/// Brightness on a surface colour: a trim, not a theme change (at full it moves surfaces about a
/// fifth of the way toward white, or a quarter toward black).
fn brighten(c: Color32, b: f32) -> Color32 {
    if b > 0.0 { lerp(c, Color32::WHITE, b * 0.18) } else { lerp(c, Color32::BLACK, -b * 0.25) }
}

/// An AbleCraft grey in the current theme (with the Appearance trims).
pub fn g(level: u8) -> Color32 {
    let c = built()[current()].ramp[level as usize];
    let (b, s) = adjust_now();
    if b.abs() < 0.001 && (s - 1.0).abs() < 0.001 {
        return c;
    }
    // surfaces (the darker greys of the dark looks, every grey below the text tones) take the
    // brightness; everything takes the saturation
    let c = if level < 120 { brighten(c, b) } else { c };
    saturate(c, s)
}

/// A corner radius: every theme, AbleCraft's own colours included, rounds controls, clips and
/// panels the way the Craft apps do (the drawings ask for the small radius they were drawn with).
pub fn rr(r: f32) -> f32 {
    if r <= 0.0 {
        0.0
    } else if r <= 1.0 {
        3.0
    } else if r <= 2.0 {
        4.0
    } else if r <= 3.0 {
        5.0
    } else if r <= 4.0 {
        8.0
    } else {
        r * 1.6
    }
}

/// The heading font. (Always the proportional family: egui loads a font change on the next
/// frame, and a style naming a family that isn't loaded yet would stop the program.)
pub fn heading(size: f32) -> FontId {
    FontId::proportional(size)
}

/// The same, with alpha (for see-through overlays drawn in grey).
pub fn ga(level: u8, alpha: u8) -> Color32 {
    let c = g(level);
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// The theme's accent: AbleCraft's orange, or the Craft theme's blue/violet/coral.
pub fn accent() -> Color32 {
    let (_, s) = adjust_now();
    let a = built()[current()].accent;
    if (s - 1.0).abs() < 0.001 { a } else { saturate(a, s) }
}

/// Text on a coloured surface (a clip, a lit button): the theme's own text colour when it reads
/// well there (light text in dark themes, dark text in light ones), otherwise its opposite;
/// and if neither reaches 4.5:1, pure black or white, whichever reads better (one always does).
pub fn on_fill(fill: Color32) -> Color32 {
    const MIN: f32 = 4.5;
    let own = g(212);
    if contrast(own, fill) >= MIN {
        return own;
    }
    // the opposite of the theme's text: dark text in dark themes, light text in light ones
    let opposite = if is_dark() { Color32::from_rgb(20, 20, 22) } else { Color32::from_rgb(240, 240, 240) };
    if contrast(opposite, fill) >= MIN {
        return opposite;
    }
    if contrast(Color32::BLACK, fill) >= contrast(Color32::WHITE, fill) { Color32::BLACK } else { Color32::WHITE }
}

/// A lit or coloured button's label. Light themes use light (white) labels on their buttons
/// whenever white still reads there (3:1, the large-text level); otherwise, and in dark themes,
/// the usual readable label (`on_fill`).
pub fn btn_text(fill: Color32) -> Color32 {
    if !is_dark() && contrast(Color32::WHITE, fill) >= 3.0 {
        return Color32::WHITE;
    }
    on_fill(fill)
}

/// A button's label on its fill, always readable: `fg` kept when it reads at 4.5:1, otherwise
/// moved toward black or white until it does.
pub fn ink(fg: Color32, bg: Color32) -> Color32 {
    readable(fg, bg, 4.5)
}

/// A greyed-out (disabled) label: it may look quieter, but still reads at 3:1.
pub fn ink_dim(fg: Color32, bg: Color32) -> Color32 {
    readable(fg, bg, 3.0)
}

/// `fg` moved toward black or white (whichever gives more contrast on `bg`) until it reaches
/// `min` contrast on `bg`.
pub fn readable(fg: Color32, bg: Color32, min: f32) -> Color32 {
    if contrast(fg, bg) >= min {
        return fg;
    }
    let target = if contrast(Color32::BLACK, bg) >= contrast(Color32::WHITE, bg) { Color32::BLACK } else { Color32::WHITE };
    (1..=20).map(|k| lerp(fg, target, k as f32 / 20.0)).find(|c| contrast(*c, bg) >= min).unwrap_or(target)
}

/// An arrangement clip's body behind its notes or waveform: a dark tint of the clip's colour in
/// dark themes, a light tint in light ones, so the clip still reads as part of the theme.
pub fn clip_body(col: Color32) -> Color32 {
    if is_dark() {
        lerp(lerp(col, Color32::BLACK, 0.58), g(30), 0.35)
    } else {
        lerp(col, g(54), 0.62)
    }
}

/// The notes and waveform on a clip body: a light shade of the clip's colour on the dark body,
/// a deep shade on the light one, kept at 3:1 or more against the body.
pub fn clip_ink(col: Color32, body: Color32) -> Color32 {
    let ink = if is_dark() { lerp(col, Color32::WHITE, 0.3) } else { lerp(col, Color32::BLACK, 0.45) };
    readable(ink, body, 3.0)
}

/// The light selection colour (selected track headers, chosen cells).
pub fn sel() -> Color32 {
    if is_own() {
        Color32::from_rgb(144, 224, 232)
    } else if is_dark() {
        lerp(accent(), Color32::WHITE, 0.45)
    } else {
        lerp(accent(), Color32::WHITE, 0.55)
    }
}

/// A selected list row.
pub fn sel_row() -> Color32 {
    if is_own() { Color32::from_rgb(96, 120, 128) } else { lerp(g(54), accent(), 0.4) }
}

/// A lit toggle's colour (Post sends, the browser's tag filter...): AbleCraft's warm orange
/// in its own look, the theme's accent otherwise.
pub fn hot() -> Color32 {
    if is_own() { Color32::from_rgb(255, 173, 86) } else { accent() }
}

/// A soloed track's button: never the accent itself (the person's note: solo has to stand
/// apart from the lit buttons) but its complement - the opposite hue on the colour wheel,
/// drawn toward yellow in dark themes and kept a deeper shade in light ones, so a blue accent
/// gives a golden yellow solo in the dark looks and an amber one in the light. AbleCraft's own
/// look (orange accent) keeps its light blue, which is that complement already.
pub fn solo() -> Color32 {
    if is_own() {
        return Color32::from_rgb(110, 170, 255);
    }
    let (h, s, _) = to_hsl(accent());
    let mut ch = (h + 180.0).rem_euclid(360.0);
    let sat = s.max(0.7);
    if is_dark() {
        // toward yellow (about 50 degrees), by the shorter way round
        ch = hue_toward(ch, 50.0, 0.35);
        from_hsl(ch, sat, 0.62)
    } else {
        from_hsl(ch, sat, 0.44)
    }
}

/// Hue `h` moved a fraction `t` of the way toward `to`, the shorter way round the wheel.
fn hue_toward(h: f32, to: f32, t: f32) -> f32 {
    let d = (to - h + 540.0).rem_euclid(360.0) - 180.0;
    (h + d * t).rem_euclid(360.0)
}

/// A colour's hue (degrees), saturation and lightness (0..1).
fn to_hsl(c: Color32) -> (f32, f32, f32) {
    let (r, g, b) = (c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let l = (mx + mn) / 2.0;
    let d = mx - mn;
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-6);
    let h = if mx == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s.min(1.0), l)
}

fn from_hsl(h: f32, s: f32, l: f32) -> Color32 {
    let [r, g, b] = hsl_rgb(h, s, l);
    Color32::from_rgb(r, g, b)
}

/// A colour from hue (degrees), saturation and lightness (0..1), as RGB bytes.
pub fn hsl_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    hue_rgb(h, c, l - c / 2.0)
}

/// A colour from hue (degrees), saturation and value (0..1), as RGB bytes.
pub fn hsv_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let c = v * s;
    hue_rgb(h, c, v - c)
}

/// The shared step of both: chroma `c` placed on the hue's sector, raised by `m`.
fn hue_rgb(h: f32, c: f32, m: f32) -> [u8; 3] {
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [to(r), to(g), to(b)]
}

/// `own` in AbleCraft's own look, the theme's lit colour otherwise.
pub fn hot_or(own: Color32) -> Color32 {
    if is_own() { own } else { hot() }
}

/// The browser's gold (an open tag group, the Results strip): AbleCraft's gold, or the
/// theme's lit colour.
pub fn gold() -> Color32 {
    if is_own() { Color32::from_rgb(236, 196, 98) } else { hot() }
}

/// The arrangement's level bars: AbleCraft's deep teal, or a shade of its counterpart in the theme.
pub fn level_bar() -> Color32 {
    if is_own() { Color32::from_rgb(0, 128, 140) } else { lerp(counterpart(Color32::from_rgb(28, 186, 204)), g(30), 0.35) }
}

/// The colour that stands to this theme's accent as `own` stands to AbleCraft's orange: the
/// marks the original draws in a colour of their own on purpose (Scale Mode's purple, the Pre
/// sends' and level bars' teal). Their hue is turned from the theme's accent by the same angle
/// as `own` from the orange, kept at least 40 degrees from the accent and from the solo colour
/// (so it never reads as either), with `own`'s colourfulness, a lightness for a dark or light
/// theme, and 2.2:1 or more on the panels. In AbleCraft's own look it is `own` itself.
pub fn counterpart(own: Color32) -> Color32 {
    if is_own() {
        return own;
    }
    let (orange, _, _) = to_hsl(ABLE_ACCENT);
    let (oh, os, ol) = to_hsl(own);
    let (ah, _, _) = to_hsl(accent());
    let (soloh, _, _) = to_hsl(solo());
    let dist = |a: f32, b: f32| {
        let d = (a - b).rem_euclid(360.0);
        d.min(360.0 - d)
    };
    let turn = oh - orange;
    let mut h = (ah + turn).rem_euclid(360.0);
    // apart from the accent and from solo, turning further the way it already turns
    let step = if turn.rem_euclid(360.0) < 180.0 { 10.0 } else { -10.0 };
    for _ in 0..36 {
        if dist(h, ah) >= 40.0 && dist(h, soloh) >= 40.0 {
            break;
        }
        h = (h + step).rem_euclid(360.0);
    }
    let l = if is_dark() { ol.clamp(0.3, 0.78) } else { ol.clamp(0.3, 0.5) };
    let c = from_hsl(h, os.max(0.55), l);
    lift(c, &[g(42), g(54)], 2.2, is_dark())
}

/// Pre sends: AbleCraft's teal, or its counterpart in the theme.
pub fn pre() -> Color32 {
    counterpart(Color32::from_rgb(28, 186, 204))
}

/// A piano-roll row in the Set's scale (Highlight Scale): AbleCraft's muted purple, or the
/// row's own grey tinted toward the scale colour (Scale Mode's counterpart; light themes stay light).
pub fn scale_row(row: Color32) -> Color32 {
    if is_own() { Color32::from_rgb(87, 79, 103) } else { lerp(row, scale_key(), if is_dark() { 0.22 } else { 0.16 }) }
}

/// The piano key beside a row in the scale, and the lit Scale Mode toggle: AbleCraft's purple, or
/// its counterpart in the theme.
pub fn scale_key() -> Color32 {
    counterpart(Color32::from_rgb(181, 149, 252))
}

/// The knobs' value arc.
pub fn knob() -> Color32 {
    if is_own() { Color32::from_rgb(175, 210, 222) } else { lerp(accent(), Color32::WHITE, 0.35) }
}

/// `own` in AbleCraft's own look, the theme's light selection colour otherwise.
pub fn sel_or(own: Color32) -> Color32 {
    if is_own() { own } else { sel() }
}
/// `own` in AbleCraft's own look, the theme's selected-row colour otherwise.
pub fn sel_row_or(own: Color32) -> Color32 {
    if is_own() { own } else { sel_row() }
}
/// `own` in AbleCraft's own look, the theme's knob colour otherwise.
pub fn knob_or(own: Color32) -> Color32 {
    if is_own() { own } else { knob() }
}

/// Corner rounding of controls, popups and windows, as in the Craft apps (every theme).
pub fn round() -> u8 {
    5
}
/// Menus and drop-down lists (the Craft apps use 8).
pub fn popup_round() -> u8 {
    8
}
/// Floating windows and dialogs (the Craft apps use 10).
pub fn window_round() -> u8 {
    10
}

/// egui's own widgets (buttons, fields, windows, menus, scroll bars) in the theme.
pub fn apply(ctx: &egui::Context) {
    let dark = is_dark();
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let text = g(212);
    v.override_text_color = None;
    v.panel_fill = g(42);
    v.window_fill = g(42);
    v.extreme_bg_color = g(36);
    v.faint_bg_color = g(54);
    v.code_bg_color = g(36);
    v.selection.bg_fill = if is_own() { crate::widgets::shade(sel(), 0.55) } else { lerp(g(54), accent(), 0.55) };
    v.selection.stroke = Stroke::new(1.0, if is_own() { sel() } else { btn_text(v.selection.bg_fill) });
    v.hyperlink_color = if is_own() { sel() } else { accent() };
    v.text_cursor.stroke = Stroke::new(2.0, g(255));
    v.widgets.noninteractive.bg_fill = g(42);
    v.widgets.noninteractive.weak_bg_fill = g(42);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, text);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, g(38));
    v.widgets.inactive.bg_fill = g(54);
    v.widgets.inactive.weak_bg_fill = g(54);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, text);
    v.widgets.inactive.bg_stroke = if is_own() { Stroke::NONE } else { Stroke::new(1.0, g(64)) };
    v.widgets.hovered.bg_fill = g(72);
    v.widgets.hovered.weak_bg_fill = g(72);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, g(255));
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.active.bg_fill = if is_own() { crate::widgets::shade(accent(), 0.7) } else { g(96) };
    v.widgets.active.weak_bg_fill = v.widgets.active.bg_fill;
    v.widgets.active.fg_stroke = Stroke::new(1.5, g(255));
    v.widgets.open.bg_fill = g(72);
    v.widgets.open.weak_bg_fill = g(72);
    v.widgets.open.fg_stroke = Stroke::new(1.0, g(255));
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(round());
        w.expansion = 0.0;
    }
    v.window_corner_radius = CornerRadius::same(window_round());
    v.menu_corner_radius = CornerRadius::same(popup_round());
    v.window_stroke = Stroke::new(1.0, g(64));
    // the Craft apps' soft, wide shadows under menus and windows
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(if dark { 120 } else { 55 }) };
    v.window_shadow = egui::epaint::Shadow { offset: [0, 10], blur: 32, spread: 0, color: Color32::from_black_alpha(if dark { 140 } else { 65 }) };
    // their fields and buttons have a hairline edge that lights up under the pointer, and the
    // pressed one takes the accent
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, g(if is_own() { 72 } else { 96 }));
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, g(120));
    v.widgets.active.bg_stroke = Stroke::new(1.0, accent());
    v.widgets.open.bg_stroke = Stroke::new(1.0, g(120));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, g(if is_own() { 200 } else { 150 }));
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.striped = false;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        // the Craft apps' roomier controls: 24 px rows, wider button padding, 6 px menu and
        // 14 px window margins, thin scroll bars that stay visible on hover
        s.spacing.item_spacing = vec2(6.0, 5.0);
        s.spacing.button_padding = vec2(8.0, 3.0);
        s.spacing.interact_size = vec2(24.0, 24.0);
        s.spacing.menu_margin = egui::Margin::same(6);
        s.spacing.window_margin = egui::Margin::same(14);
        s.spacing.slider_width = 140.0;
        s.spacing.combo_width = 120.0;
        s.spacing.icon_width = 14.0;
        let mut sc = egui::style::ScrollStyle::thin();
        sc.interact_handle_opacity = 1.0;
        sc.interact_background_opacity = 0.4;
        sc.floating_width = 4.0;
        s.spacing.scroll = sc;
        s.animation_time = 0.08;
        s.interaction.selectable_labels = false;
        use egui::TextStyle::*;
        s.text_styles.insert(Body, FontId::proportional(12.0));
        s.text_styles.insert(Button, FontId::proportional(12.0));
        s.text_styles.insert(Small, FontId::proportional(10.0));
        s.text_styles.insert(Monospace, FontId::monospace(12.0));
        s.text_styles.insert(Heading, heading(15.0));
    });
}

/// A clickable preview card of theme `i` (as in the Craft apps' Appearance settings): a tiny
/// window in the theme's colours — title strip, browser, clip lanes with the accent — and the
/// theme's name under it; the chosen one has an accent outline.
pub fn card(ui: &mut egui::Ui, i: usize, chosen: bool) -> egui::Response {
    let b = &built()[i.min(count() - 1)];
    let t = |lvl: u8| b.ramp[lvl as usize];
    let (r, resp) = ui.allocate_exact_size(vec2(124.0, 98.0), Sense::click());
    let p = ui.painter();
    let pic = Rect::from_min_size(r.min, vec2(r.width(), 70.0));
    let outline = if chosen {
        Stroke::new(2.0, accent())
    } else if resp.hovered() {
        Stroke::new(1.0, g(150))
    } else {
        Stroke::new(1.0, g(64))
    };
    p.rect_filled(pic, 6.0, t(54));
    let inner = pic.shrink(4.0);
    // title strip with three dots
    let bar = Rect::from_min_size(inner.min, vec2(inner.width(), 8.0));
    p.rect_filled(bar, 2.0, t(36));
    for k in 0..3 {
        p.circle_filled(pos2(bar.left() + 5.0 + k as f32 * 6.0, bar.center().y), 1.6, t(150));
    }
    // a browser column with one chosen row
    let side = Rect::from_min_max(pos2(inner.left(), bar.bottom() + 3.0), pos2(inner.left() + 34.0, inner.bottom()));
    p.rect_filled(side, 2.0, t(42));
    for k in 0..4 {
        let y = side.top() + 6.0 + k as f32 * 9.0;
        let row = Rect::from_min_size(pos2(side.left() + 3.0, y - 3.0), vec2(side.width() - 6.0, 6.0));
        if k == 1 {
            p.rect_filled(row, 1.0, lerp(t(54), b.accent, 0.45));
        }
        p.line_segment([pos2(row.left() + 2.0, y), pos2(row.right() - 6.0 - k as f32 * 3.0, y)], Stroke::new(1.5, if k == 1 { t(212) } else { t(150) }));
    }
    // clip lanes with a few clips and the accent play position
    let ed = Rect::from_min_max(pos2(side.right() + 3.0, side.top()), inner.max);
    p.rect_filled(ed, 2.0, t(42));
    let clips = [(0.05, 0.35, 0, [255u8, 173, 86]), (0.45, 0.9, 0, [128, 200, 120]), (0.15, 0.6, 1, [110, 170, 255]), (0.62, 0.95, 2, [216, 120, 200])];
    let lh = ed.height() / 3.0;
    for (a, z, row, c) in clips {
        let cr = Rect::from_min_max(pos2(ed.left() + ed.width() * a, ed.top() + lh * row as f32 + 2.0), pos2(ed.left() + ed.width() * z, ed.top() + lh * (row + 1) as f32 - 2.0));
        p.rect_filled(cr, 1.5, Color32::from_rgb(c[0], c[1], c[2]));
    }
    let px = ed.left() + ed.width() * 0.62;
    p.line_segment([pos2(px, ed.top()), pos2(px, ed.bottom())], Stroke::new(1.5, b.accent));
    p.rect_stroke(pic, 6.0, outline, egui::StrokeKind::Outside);
    p.text(pos2(r.center().x, pic.bottom() + 5.0), egui::Align2::CENTER_TOP, name(i), FontId::proportional(11.5), if chosen { g(255) } else { g(212) });
    p.text(pos2(r.center().x, pic.bottom() + 18.0), egui::Align2::CENTER_TOP, maker(i), FontId::proportional(9.5), g(150));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(full_name(i))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The tests that switch the app-wide theme take turns (they run side by side otherwise).
    static THEME_TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    pub(crate) fn turn() -> std::sync::MutexGuard<'static, ()> {
        THEME_TURN.lock().unwrap_or_else(|p| p.into_inner())
    }

    #[test]
    fn the_own_theme_keeps_every_grey() {
        let _t = turn();
        set(0);
        for l in [0u8, 24, 54, 150, 212, 255] {
            assert_eq!(g(l), Color32::from_rgb(l, l, l));
        }
        assert_eq!(accent(), ABLE_ACCENT);
    }

    /// Slot squares, wells, dividers and hovered fills stay apart from the panels in every theme,
    /// at least as far as in AbleCraft's own look (or 3:1).
    #[test]
    fn every_theme_keeps_controls_apart_from_its_panels() {
        for (i, b) in built().iter().enumerate().skip(1) {
            for l in [0u8, 24, 30, 36, 64, 72, 96, 120] {
                for p in [42u8, 54].into_iter().filter(|&p| l < 58 || p == 54) {
                    let want = own_contrast(l, p).min(floor_cap(l)) - 0.01;
                    let got = contrast(b.ramp[l as usize], b.ramp[p as usize]);
                    // (a panel too dark or too light for that much leaves the grey at black or white)
                    let extreme = [Color32::BLACK, Color32::WHITE].contains(&b.ramp[l as usize]);
                    assert!(got >= want || extreme, "{}: grey {l} on panel {p}: {got:.2} (AbleCraft's look: {want:.2})", full_name(i));
                }
            }
        }
    }

    /// The colours drawn apart on purpose (Scale Mode's purple, the Pre sends' teal) stay apart
    /// in every theme: AbleCraft's own colour in its own look; elsewhere at least 40 degrees from
    /// the accent and the solo colour, and 2.2:1 or more on the panels.
    #[test]
    fn marks_keep_their_own_colour_in_every_theme() {
        let _t = turn();
        set(0);
        assert_eq!(scale_key(), Color32::from_rgb(181, 149, 252));
        assert_eq!(pre(), Color32::from_rgb(28, 186, 204));
        let dist = |a: Color32, b: Color32| {
            let d = (to_hsl(a).0 - to_hsl(b).0).rem_euclid(360.0);
            d.min(360.0 - d)
        };
        for i in 1..count() {
            set(i);
            for (name, c) in [("scale", scale_key()), ("pre", pre())] {
                assert!(dist(c, accent()) >= 39.0, "{}: {name} {c:?} too close to the accent {:?}", full_name(i), accent());
                assert!(dist(c, solo()) >= 39.0, "{}: {name} {c:?} too close to solo {:?}", full_name(i), solo());
                for p in [g(42), g(54)] {
                    assert!(contrast(c, p) >= 2.15, "{}: {name} {c:?} on a panel {p:?}", full_name(i));
                }
            }
        }
        set(0);
    }

    #[test]
    fn every_theme_keeps_text_readable_on_its_panels() {
        for (i, b) in built().iter().enumerate().skip(1) {
            for bg in [b.ramp[42], b.ramp[54], b.ramp[36]] {
                assert!(contrast(b.ramp[212], bg) >= 4.5, "{}: text on panels", full_name(i));
                assert!(contrast(b.ramp[150], bg) >= 2.9, "{}: dim text on panels", full_name(i));
            }
        }
    }

    #[test]
    fn clip_names_and_notes_stay_readable_on_every_clip_colour_in_every_theme() {
        let _t = turn();
        let mut colours: Vec<Color32> = vec![];
        for row in 0..5 {
            for col in 0..14 {
                let c = crate::session::menu_palette(row, col);
                let c = Color32::from_rgb(c[0], c[1], c[2]);
                colours.push(c);
                // the selected look
                colours.push(lerp(c, Color32::WHITE, 0.3));
            }
        }
        for i in 0..count() {
            set(i);
            for &c in &colours {
                let t = on_fill(c);
                assert!(contrast(t, c) >= 4.5, "{}: clip text {t:?} on {c:?}", full_name(i));
                let body = clip_body(c);
                assert!(contrast(clip_ink(c, body), body) >= 3.0, "{}: notes on the body of {c:?}", full_name(i));
                assert!(contrast(on_fill(body), body) >= 4.5, "{}: text on the body of {c:?}", full_name(i));
            }
        }
        set(0);
    }

    #[test]
    fn every_button_label_reads_in_every_theme() {
        let _t = turn();
        // (label grey, button / field grey, needed contrast, what): the pairs the buttons,
        // fields, chips and choosers draw (labels 4.5:1; small symbols and dim labels 3:1)
        let pairs: &[(u8, u8, f32, &str)] = &[
            (212, 24, 4.5, "text on a dark button"),
            (212, 36, 4.5, "text in a field"),
            (212, 54, 4.5, "text on a panel"),
            (212, 64, 4.5, "text on a hovered button"),
            (205, 36, 4.5, "clip panel field text"),
            (205, 44, 4.5, "clip panel hovered field"),
            (190, 54, 4.5, "clip panel labels"),
            (200, 30, 4.5, "In/Out labels and fields"),
            (208, 36, 4.5, "browser chips"),
            (181, 54, 3.0, "control bar symbols"),
            (176, 24, 3.0, "icons on dark buttons"),
            (150, 54, 3.0, "dim text on panels"),
            (200, 30, 3.0, "mixer button symbols"),
        ];
        let mut bad = vec![];
        for i in 0..count() {
            set(i);
            for &(fg, bg, need, what) in pairs {
                let c = contrast(g(fg), g(bg));
                if c < need {
                    bad.push(format!("{}: {what} {c:.2}", full_name(i)));
                }
            }
            // a lit button's label is picked to read on the accent, and ink() always reads
            assert!(contrast(on_fill(accent()), accent()) >= 4.5, "{}: label on the accent", full_name(i));
            // a lit button's label: white in light themes where it reads, always readable
            let bt = btn_text(accent());
            assert!(contrast(bt, accent()) >= 3.0, "{}: button label on the accent", full_name(i));
            for bg in [g(24), g(52), g(70), g(90), accent(), Color32::from_rgb(255, 173, 86)] {
                assert!(contrast(ink(g(212), bg), bg) >= 4.5);
                assert!(contrast(ink_dim(g(110), bg), bg) >= 3.0);
            }
        }
        set(0);
        assert!(bad.is_empty(), "labels that don't read:\n{}", bad.join("\n"));
    }

    #[test]
    fn names_round_trip() {
        for i in 0..count() {
            assert_eq!(index_of(&full_name(i)), i);
        }
        assert_eq!(index_of("no such theme"), 0);
    }
}

#[cfg(test)]
mod per_theme_tests {
    use super::*;

    /// In every theme the toggles' fills (solo, Post, Pre, scale) stand apart from the panel
    /// and their labels read on them; a light theme's scale rows stay light.
    #[test]
    fn solo_is_golden_for_a_blue_accent_in_the_dark() {
        // a blue accent (hue about 210): yellow-orange solo in dark themes
        let (h, _, _) = to_hsl(Color32::from_rgb(45, 140, 235));
        let comp = hue_toward((h + 180.0).rem_euclid(360.0), 50.0, 0.35);
        assert!((30.0..60.0).contains(&comp), "{comp}");
        let back = from_hsl(200.0, 0.5, 0.5);
        let (h2, s2, l2) = to_hsl(back);
        assert!((h2 - 200.0).abs() < 1.5 && (s2 - 0.5).abs() < 0.02 && (l2 - 0.5).abs() < 0.02);
    }

    #[test]
    fn toggles_and_scale_rows_follow_every_theme() {
        // (takes its turn with the other tests that switch the app-wide theme)
        let _t = super::tests::turn();
        let was = current();
        for i in 0..count() {
            set(i);
            for (name, fill) in [("solo", solo()), ("hot", hot()), ("pre", pre()), ("scale key", scale_key()), ("gold", gold()), ("level bar", level_bar())] {
                assert!(contrast(btn_text(fill), fill) >= 3.0, "{}: {name} label", full_name(i));
                assert!(fill != g(42), "{}: {name} same as the panel", full_name(i));
            }
            let row = scale_row(g(60));
            if !is_dark() {
                let l = 0.299 * row.r() as f32 + 0.587 * row.g() as f32 + 0.114 * row.b() as f32;
                assert!(l > 120.0, "{}: scale rows too dark in a light theme", full_name(i));
            }
            // solo is the accent's complement: well away from it round the colour wheel
            if !is_own() {
                let (ha, sa, _) = to_hsl(accent());
                let (hs, _, _) = to_hsl(solo());
                let apart = ((hs - ha + 540.0).rem_euclid(360.0) - 180.0).abs();
                assert!(sa < 0.1 || apart >= 90.0, "{}: solo too close to the accent ({apart:.0} degrees)", full_name(i));
            }
            // hover ink (the strongest text) reads on the panel
            assert!(contrast(g(255), g(42)) >= 4.5, "{}: hover text", full_name(i));
        }
        set(was);
    }
}
