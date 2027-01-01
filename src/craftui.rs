//! craft-libs' interface runtime (`craft-ui-contract`, the part of craft-ui the ArtCraft
//! guidelines' widgets, dialogs and menus run on) installed on AbleCraft's window. Borrowed from
//! AudioCraft's way of doing it (the person's own MIT project, its docs/CRAFT-LIBS.md steps 7-8).
//!
//! Nothing AbleCraft draws changes: its own panels, controls and fonts (Inter) stay its own, as
//! the person chose. What the runtime adds is the shared plumbing the next steps of the move need
//! (craft dialogs, menus and shortcuts): its pass hooks, command registry and root values. The
//! window stays AbleCraft's (`NoWindows`: the runtime's window host has nothing to read).
//!
//! Keys: AbleCraft keeps keyboard focus on its invisible focus sink (app.rs) whenever no text
//! field has it. That sink is declared to the runtime as the window's document canvas every
//! pass (`canvas`), keeping Tab and the arrows, so Space, Enter, Escape, Tab and the arrows still
//! reach AbleCraft's own shortcuts; with nothing focused the runtime would take Escape as the
//! window's cancel.

use craft_ui_contract::runtime::focus::{KeepKeys, KeyUse};

/// Installs the runtime on the window's context, once, before the first pass.
pub fn install(ctx: &egui::Context) {
    let spec = craft_ui_contract::InstallSpec::new(craft_host::target::ShellInfo::current(), std::sync::Arc::new(craft_window::system::NoWindows))
        .system(craft_ui_contract::runtime::env::SystemReader::unwatched())
        .app_id("ablecraft");
    if let Err(e) = craft_ui_contract::install(ctx, spec) {
        log::warn!("warning: the craft-ui runtime was not installed: {e}");
    }
}

/// The runtime's root values before every pass: its look pinned to AbleCraft's own light or dark
/// theme (the system's setting says nothing about AbleCraft's theme), at the compact density
/// AbleCraft's panels keep.
pub fn root_input(ctx: &egui::Context) {
    let mode = if crate::theme::is_dark() { craft_theme::Mode::Dark } else { craft_theme::Mode::Light };
    // The runtime sets egui's zoom from its root scale before every pass; it gets the zoom
    // AbleCraft set (View > Zoom, Settings, the screen's scaling), so the interface stays the
    // size AbleCraft chose instead of being reset to 1.
    let scale = craft_ui_contract::runtime::env::Scale::new(ctx.zoom_factor());
    let mut root = craft_ui_contract::runtime::env::RootEnv::default().mode(mode).density(craft_theme::Size::Compact).scale(scale);
    // AbleCraft's own colours for every craft widget and dialog (below)
    if let Some(t) = craft_theme() {
        root = root.library_theme(t);
    }
    craft_ui_contract::runtime::frame::set_input(ctx, craft_ui_contract::runtime::frame::FrameInput::new(root));
}

/// Declares AbleCraft's focus sink `id` as the window's document canvas for this pass.
pub fn canvas(ctx: &egui::Context, id: egui::Id) {
    craft_ui_contract::runtime::focus::host_canvas(ctx, id, KeyUse::CANVAS.with_keep(KeepKeys::Tab));
}

/// Whether the runtime turned an Escape into a Cancel this pass (it takes Escape out of egui's
/// input when it does). An Escape handler reads `escape_pressed`, which is this or egui's key;
/// only one that reads egui's key events itself (the key loop) reads this for the Cancel.
pub(crate) fn escape(ctx: &egui::Context) -> bool {
    #[cfg(test)]
    if TEST_CANCEL.with(std::cell::Cell::get) {
        return true;
    }
    craft_ui_contract::runtime::keys::escape_mods(ctx).is_some()
}

#[cfg(test)]
thread_local! {
    /// For tests: the runtime taken to have turned this pass's Escape into a Cancel (it does so
    /// with one of its own components focused, which a test's window has not).
    static TEST_CANCEL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// For tests: whether `escape` says the runtime turned an Escape into a Cancel this pass.
#[cfg(test)]
pub(crate) fn cancel_for_test(on: bool) {
    TEST_CANCEL.with(|c| c.set(on));
}

/// Whether Escape was pressed this pass, either way it can arrive: egui's key, or the runtime's
/// Cancel (`escape`) - every Escape handler reads both, and one that read only egui's missed a
/// Cancel.
pub fn escape_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape)) || escape(ctx)
}

// ---- AbleCraft's colours as a craft theme --------------------------------------------------
//
// The craft-design-theme file (craft-libs' `craft-theme` format) of the AbleCraft theme shown now,
// with Settings > Look > Brightness and Saturation applied: AbleCraft's own greys and accent
// mapped onto craft-ui's colour roles, so the craft widgets, dialogs and menus the next steps
// bring in sit with AbleCraft's own controls (the way AudioCraft's `craft_theme_json` does).

fn hex(c: egui::Color32) -> String {
    if c.a() == 255 { format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()) } else { format!("#{:02x}{:02x}{:02x}{:02x}", c.r(), c.g(), c.b(), c.a()) }
}

/// The theme file of the AbleCraft theme shown now.
pub fn craft_theme_json() -> String {
    use crate::widgets::{ACCENT, BTN, DIM, FIELD, LINE, PANEL, PANEL3, SELROW, TEXT, WIN};
    let dark = crate::theme::is_dark();
    let (b, s) = crate::theme::adjust_now();
    let id = format!("ablecraft.live.{}.{:08x}.{:08x}", crate::theme::current(), b.to_bits(), s.to_bits());
    let mode = if dark { "dark" } else { "light" };
    let accent = ACCENT();
    let roles: [(&str, egui::Color32); 25] = [
        ("accent.border", egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 120)),
        ("accent.soft", crate::theme::lerp(accent, PANEL(), 0.55)),
        // (craft-theme split the old accent.solid: the marks of checkboxes and switches, and the primary
        // buttons' fill - both AbleCraft's accent; the text on them likewise)
        ("accent.indicator", accent),
        ("accent.fill", accent),
        ("accent.text", accent),
        ("line.border", LINE()),
        ("line.control_edge", LINE()),
        ("line.divider", LINE()),
        ("line.focus", accent),
        ("state.hover", PANEL3()),
        ("state.pressed", crate::theme::lerp(PANEL3(), TEXT(), 0.15)),
        ("state.selected", SELROW()),
        // (a small step from the picked colour: its text has to read on it too - #1620)
        ("state.selected_hover", crate::theme::lerp(SELROW(), PANEL3(), 0.3)),
        ("surface.background", WIN()),
        ("surface.panel", PANEL()),
        ("surface.raised", WIN()),
        ("surface.sunken", FIELD()),
        ("surface.control", BTN()),
        ("text.faint", crate::theme::lerp(DIM(), PANEL(), 0.4)),
        ("text.muted", DIM()),
        ("text.normal", TEXT()),
        ("text.on_accent_indicator", if dark { egui::Color32::BLACK } else { egui::Color32::WHITE }),
        ("text.on_accent_fill", if dark { egui::Color32::BLACK } else { egui::Color32::WHITE }),
        ("text.on_selected", TEXT()),
        ("surface.chrome", PANEL()),
    ];
    let body: Vec<String> = roles.iter().map(|(k, c)| format!("    \"{k}\": \"{}\"", hex(*c))).collect();
    format!(
        "{{\n  \"schema\": \"craft-design-theme\",\n  \"schema_version\": 1,\n  \"id\": \"{id}\",\n  \
         \"name\": \"AbleCraft\",\n  \"version\": 1,\n  \"variants\": \"{mode}\",\n  \
         \"contrast_intent\": \"standard\",\n  \"seeds\": {{\n    \"accent\": \"{seed}\",\n    \
         \"neutral\": \"{neutral}\",\n    \"status\": {{ \"bad\": \"#ff5559\", \"good\": \"#60de5c\", \
         \"info\": \"#4ea8ff\", \"warn\": \"#f0c846\" }}\n  }},\n  \"shape\": {{\n    \"edge\": \"flat\",\n    \
         \"radius\": {{ \"button\": 2.0, \"control\": 2.0, \"panel\": 0.0, \"surface\": 3.0, \"window\": 4.0 }},\n    \
         \"wells\": \"round\"\n  }},\n  \"{mode}\": {{\n{roles}\n  }}\n}}\n",
        seed = hex(accent),
        neutral = hex(PANEL()),
        roles = body.join(",\n"),
    )
}

/// The craft theme of the AbleCraft theme shown now, for the runtime's root values; built again
/// only when the theme or the Look trims change. `None` (craft-ui's own look) if it would not parse.
pub fn craft_theme() -> Option<std::sync::Arc<craft_theme::ThemeDef>> {
    static CACHE: std::sync::Mutex<ThemeCache> = std::sync::Mutex::new(None);
    // (keyed on what the colours come from - the theme and the Look trims, as the theme's id
    // is - so the JSON is only written when one of them changed, not before every frame - #537)
    let (b, s) = crate::theme::adjust_now();
    craft_theme_in(&CACHE, (crate::theme::current(), b.to_bits(), s.to_bits()))
}

/// The theme and Look trims a craft theme was built for: the theme's number and the trims' bits.
type ThemeKey = (usize, u32, u32);
/// The last craft theme built, with the key it was built for.
type ThemeCache = Option<(ThemeKey, Option<std::sync::Arc<craft_theme::ThemeDef>>)>;

/// The craft theme from `cache` while it was built for `now`; otherwise built (its JSON written
/// and parsed) and kept there.
fn craft_theme_in(cache: &std::sync::Mutex<ThemeCache>, now: ThemeKey) -> Option<std::sync::Arc<craft_theme::ThemeDef>> {
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((key, theme)) = cache.as_ref()
        && *key == now {
            return theme.clone();
        }
    let json = craft_theme_json();
    let theme = match craft_theme::format::parse(json.as_bytes()) {
        Ok(file) => Some(std::sync::Arc::new(file.theme)),
        Err(e) => {
            log::warn!("AbleCraft craft theme: {e:?}");
            None
        }
    };
    *cache = Some((now, theme.clone()));
    theme
}

#[cfg(test)]
mod tests {
    /// Every AbleCraft theme (its own look and the Craft suite's schemes), at the Look trims'
    /// extremes too, makes a craft theme file that craft-theme accepts - and the picked choice of a
    /// segmented control reads with the pointer on it about as well as without: it vanished (#1620).
    #[test]
    fn every_theme_makes_a_craft_theme() {
        let before = crate::theme::current();
        let (b0, s0) = crate::theme::adjust_now();
        let mut bad = vec![];
        for i in 0..crate::theme::count() {
            crate::theme::set(i);
            for (b, s) in [(0.0, 1.0), (-1.0, 0.0), (1.0, 1.5)] {
                crate::theme::set_adjust(b, s);
                if let Err(e) = craft_theme::format::parse(super::craft_theme_json().as_bytes()) {
                    bad.push(format!("{} ({b}, {s}): {e:?}", crate::theme::full_name(i)));
                }
                let json: serde_json::Value = serde_json::from_str(&super::craft_theme_json()).unwrap();
                let find = |k: &str| {
                    fn in_value<'a>(v: &'a serde_json::Value, k: &str) -> Option<&'a str> {
                        v.as_object()?.iter().find_map(|(n, x)| if n == k { x.as_str() } else { in_value(x, k) })
                    }
                    let c = in_value(&json, k).unwrap_or_else(|| panic!("no {k}"));
                    egui::Color32::from_hex(c).unwrap()
                };
                let read = |ground: &str| crate::theme::contrast(find("text.on_selected"), find(ground));
                let (still, over) = (read("state.selected"), read("state.selected_hover"));
                if over < still.min(4.5) * 0.85 {
                    bad.push(format!("{} ({b}, {s}): {over} with the pointer on it, {still} without", crate::theme::full_name(i)));
                }
            }
        }
        crate::theme::set(before);
        crate::theme::set_adjust(b0, s0);
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}

/// The craft theme is built once per theme and Look: asking for it again before the next frame
/// writes no JSON - it allocates nothing (#537).
#[cfg(test)]
mod theme_cache_tests {
    // (a cache and a key of the test's own: other tests switch the theme at the same time, and a
    // switch and back between the two calls rebuilt the shared one - #994)
    #[test]
    fn the_craft_theme_is_not_rebuilt_every_frame() {
        static MINE: std::sync::Mutex<super::ThemeCache> = std::sync::Mutex::new(None);
        let key = (0, 0f32.to_bits(), 1f32.to_bits());
        let built = super::craft_theme_in(&MINE, key);
        let (allocs, _, _) = crate::alloc_count::count(|| super::craft_theme_in(&MINE, key));
        assert_eq!(allocs, 0, "the cached theme is handed back without building its JSON again");
        assert!(built.is_some(), "a theme was built");
    }
}
