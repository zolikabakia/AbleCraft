//! AbleCraft's command catalog on craft-libs' `craft-keymap`: every menu command that has a
//! shortcut, once, with its id, its menu path, the panel it belongs to and its default keys. The
//! menus take their shortcut text from here (`keys`), and the keymap built from it can tell
//! conflicts apart from intended overlaps (Ctrl+I inserts silence in the Arrangement and a scene
//! in the Session: two panels, so one shadows the other only where it applies).
//!
//! The text each command shows is AbleCraft's own, as its menus have always shown it (matching
//! the reference pictures); on macOS it is craft-keymap's ⌘ form of the same keys. The keys are
//! dispatched through this keymap in `command_run.rs` (`docs/CRAFT-LIBS-REFACTOR.md` phase 4).

use craft_keymap::{Binding, CommandDef, CommandRef, Keymap, Platform, Scope, Scopes};
use std::sync::LazyLock;

/// One command: id, menu, label, keys as AbleCraft writes them, and the panel it belongs to
/// ("" = the whole app). A second set of keys for the same command follows `|`.
pub struct Cmd {
    pub id: &'static str,
    pub menu: &'static str,
    pub label: &'static str,
    pub keys: &'static str,
    pub panel: &'static str,
}

const fn c(id: &'static str, menu: &'static str, label: &'static str, keys: &'static str) -> Cmd {
    Cmd { id, menu, label, keys, panel: "" }
}

const fn p(id: &'static str, menu: &'static str, label: &'static str, keys: &'static str, panel: &'static str) -> Cmd {
    Cmd { id, menu, label, keys, panel }
}

/// The group of the commands only the right-click menus show (no menu-bar menu of their own).
pub const RIGHT_CLICK: &str = "Right-click";

/// The group of the commands only keys run (no menu of their own; listed in Keyboard Shortcuts).
pub const KEYS_ONLY: &str = "Keys";

/// The panels a command can belong to.
pub const PANELS: [&str; 2] = ["Arrangement", "Session"];

pub const COMMANDS: &[Cmd] = &[
    // File
    c("file.new", "File", "New Set", "Ctrl+N"),
    c("file.open", "File", "Open Set...", "Ctrl+O"),
    c("file.close_window", "File", "Close Window", "Ctrl+W"),
    c("file.save", "File", "Save Set", "Ctrl+S"),
    c("file.save_as", "File", "Save Set As...", "Ctrl+Shift+S"),
    c("file.export_audio", "File", "Export Audio/Video...", "Ctrl+Shift+R"),
    c("file.quit", "File", "Quit", "Ctrl+Q"),
    // Edit
    c("edit.undo", "Edit", "Undo", "Ctrl+Z"),
    c("edit.redo", "Edit", "Redo", "Ctrl+Y|Ctrl+Shift+Z"),
    c("edit.cut", "Edit", "Cut", "Ctrl+X"),
    c("edit.copy", "Edit", "Copy", "Ctrl+C"),
    c("edit.paste", "Edit", "Paste", "Ctrl+V"),
    c("edit.duplicate", "Edit", "Duplicate", "Ctrl+D"),
    c("edit.delete", "Edit", "Delete", "Del"),
    c("edit.select_all", "Edit", "Select All", "Ctrl+A"),
    c("edit.invert_selection", "Edit", "Invert Selection", "Ctrl+Shift+A"),
    c("edit.loop_selection", "Edit", "Loop Selection", "Ctrl+L"),
    c("edit.group", "Edit", "Group", "Ctrl+G"),
    c("edit.ungroup", "Edit", "Ungroup", "Ctrl+Shift+G"),
    c("edit.split", "Edit", "Split", "Ctrl+E"),
    c("edit.consolidate", "Edit", "Consolidate", "Ctrl+J"),
    c("edit.rename", "Edit", "Rename", "Ctrl+R"),
    c("edit.solo_track", "Edit", "Solo Track", "S"),
    c("edit.arm_track", "Edit", "Arm Track", "C"),
    // (Freeze and Unfreeze are one entry that changes its name)
    c("edit.freeze_track", "Edit", "Freeze Track", "Ctrl+Shift+Alt+F"),
    c("edit.cut_time", "Edit", "Cut Time", "Ctrl+Shift+X"),
    c("edit.paste_time", "Edit", "Paste Time", "Ctrl+Shift+V"),
    c("edit.duplicate_time", "Edit", "Duplicate Time", "Ctrl+Shift+D"),
    c("edit.delete_time", "Edit", "Delete Time", "Ctrl+Shift+Del"),
    p("edit.insert_silence", "Edit", "Insert Silence", "Ctrl+I", "Arrangement"),
    c("edit.quantize", "Edit", "Quantize", "Ctrl+U"),
    // Create
    c("create.audio_track", "Create", "Insert Audio Track", "Ctrl+T"),
    c("create.midi_track", "Create", "Insert MIDI Track", "Ctrl+Shift+T"),
    c("create.return_track", "Create", "Insert Return Track", "Ctrl+Alt+T"),
    c("create.take_lane", "Create", "Insert Take Lane", "Shift+Alt+T"),
    p("create.scene", "Create", "Insert Scene", "Ctrl+I", "Session"),
    c("create.capture_scene", "Create", "Capture and Insert Scene", "Ctrl+Shift+I"),
    c("create.midi_clip", "Create", "Insert Empty MIDI Clip", "Ctrl+Shift+M"),
    c("create.capture_midi", "Create", "Capture MIDI", "Ctrl+Shift+C"),
    c("create.fade", "Create", "Create Fade", "Ctrl+Alt+F"),
    // Playback
    c("playback.play", "Playback", "Play", "Space"),
    c("playback.continue", "Playback", "Continue Playback", "Shift+Space"),
    c("playback.play_from_insert", "Playback", "Play From Insert Marker", "Ctrl+Space"),
    c("playback.insert_to_playhead", "Playback", "Move Insert Marker To Playhead", "Ctrl+Shift+Space"),
    c("playback.record_arrangement", "Playback", "Record to Arrangement", "F9"),
    c("playback.record_session", "Playback", "Record to Session", "Ctrl+Shift+F9"),
    c("playback.metronome", "Playback", "Metronome", "O"),
    c("playback.back_to_arrangement", "Playback", "Back to Arrangement", "F10"),
    // View
    c("view.full_screen", "View", "Full Screen", "F11"),
    c("view.second_window", "View", "Second Window", "Ctrl+Shift+W"),
    c("view.zoom_in", "View", "Zoom In", "Ctrl++|Ctrl+="),
    c("view.zoom_out", "View", "Zoom Out", "Ctrl+-"),
    c("view.info", "View", "Info", "?"),
    c("view.help_view", "View", "Help View", "Ctrl+Alt+7"),
    c("view.undo_history", "View", "Undo History", "Ctrl+Alt+Z"),
    c("view.history_panel", "View", "History Panel", "Ctrl+Alt+H"),
    c("view.toggle_main_view", "View", "Toggle Arrangement/Session View", "Tab"),
    c("view.clip_view", "View", "Clip View", "Ctrl+Alt+3"),
    c("view.device_view", "View", "Device View", "Ctrl+Alt+4"),
    c("view.toggle_detail", "View", "Toggle Clip/Device View", "Shift+Tab"),
    c("view.expand_clip_view", "View", "Expand Clip View", "Ctrl+Alt+E"),
    c("view.show_clip_view", "View", "Show Clip View", "Ctrl+Alt+L"),
    c("view.browser", "View", "Browser", "Ctrl+Alt+5"),
    c("view.console", "View", "Console", "Ctrl+Alt+K"),
    c("view.script", "View", "Script", "Ctrl+Alt+P"),
    c("view.headers_left", "View", "Track Headers on the Left", "Ctrl+Alt+J"),
    c("view.groove_pool", "View", "Groove Pool", "Ctrl+Alt+6"),
    c("view.search_browser", "View", "Search in Browser", "Ctrl+F"),
    c("view.filter_view", "View", "Show Filter View", "Ctrl+Alt+G"),
    c("view.mixer", "View", "Mixer", "Ctrl+Alt+M"),
    c("view.overview", "View", "Overview", "Ctrl+Alt+O"),
    c("view.automation_mode", "View", "Automation Mode", "A"),
    c("view.fold_notes", "View", "Fold to Notes", "F"),
    c("view.fold_scale", "View", "Fold to Scale", "G"),
    // Navigate
    c("navigate.session", "Navigate", "Session View", "Alt+1"),
    c("navigate.arrangement", "Navigate", "Arrangement View", "Alt+2"),
    c("navigate.clip", "Navigate", "Clip View", "Alt+3"),
    c("navigate.device", "Navigate", "Device View", "Alt+4"),
    c("navigate.browser", "Navigate", "Browser", "Alt+5"),
    c("navigate.groove_pool", "Navigate", "Groove Pool", "Alt+6"),
    c("navigate.help_view", "Navigate", "Help View", "Alt+7"),
    c("navigate.browser_back", "Navigate", "Browser History Back", "Ctrl+["),
    c("navigate.browser_forward", "Navigate", "Browser History Forward", "Ctrl+]"),
    // Options
    c("options.midi_map", "Options", "Edit MIDI Map", "Ctrl+M"),
    c("options.key_map", "Options", "Edit Key Map", "Ctrl+K"),
    c("options.computer_keyboard", "Options", "Computer MIDI Keyboard", "M"),
    c("options.smaller_quantization", "Options", "Smaller Launch Quantization", "Ctrl+1"),
    c("options.larger_quantization", "Options", "Larger Launch Quantization", "Ctrl+2"),
    c("options.quantization_on", "Options", "Launch Quantization Enabled", "Ctrl+4"),
    c("options.draw_mode", "Options", "Draw Mode", "B"),
    c("options.highlight_scales", "Options", "Highlight Scales", "K"),
    c("options.audio_engine", "Options", "Audio Engine On", "Ctrl+Shift+Alt+E"),
    c("options.mcp", "Options", "AI Assistants (MCP)...", "Ctrl+Shift+Alt+M"),
    c("options.settings", "Options", "Settings...", "Ctrl+,"),
    // Right-click menus only (not in the menu bar)
    c("edit.bounce", RIGHT_CLICK, "Bounce to New Track", "Ctrl+B"),
    c("edit.paste_bounced", RIGHT_CLICK, "Paste Bounced Audio", "Ctrl+Alt+V"),
    p("arrange.triplet_grid", RIGHT_CLICK, "Triplet Grid", "Ctrl+3", "Arrangement"),
    p("arrange.zoom_back", RIGHT_CLICK, "Zoom Back from Time Selection", "X", "Arrangement"),
    c("view.take_lanes", RIGHT_CLICK, "Show Take Lanes", "Ctrl+Alt+U"),
    p("clip.crop", RIGHT_CLICK, "Crop Clip", "Ctrl+Shift+J", "Session"),
    c("notes.toggle_active", RIGHT_CLICK, "Deactivate Note(s)", "0"),
    p("clip.follow_chain", RIGHT_CLICK, "Create Follow Action Chain", "Ctrl+Shift+Enter", "Session"),
    // Keys only (they used to be handled outside the catalog: round 26, R6)
    c("playback.go_home", KEYS_ONLY, "Insert Marker to the Start", "Home"),
    c("session.launch_selected", KEYS_ONLY, "Launch the Selected Clip (Session: the Picked Scene)", "Enter"),
    c("view.show_io", KEYS_ONLY, "Show In/Out", "Ctrl+Alt+I"),
    c("view.show_sends", KEYS_ONLY, "Show Sends", "Ctrl+Alt+S"),
    c("view.show_returns", KEYS_ONLY, "Show Returns", "Ctrl+Alt+R"),
    c("arrange.zoom_in_time", KEYS_ONLY, "Arrangement: Zoom In in Time", "Ctrl+Shift++|Ctrl+Shift+="),
    c("arrange.zoom_out_time", KEYS_ONLY, "Arrangement: Zoom Out in Time", "Ctrl+Shift+-"),
    c("options.quantization_none", KEYS_ONLY, "Launch Quantization: None", "Ctrl+0"),
    c("options.quantization_16th", KEYS_ONLY, "Launch Quantization: 1/16", "Ctrl+6"),
    c("options.quantization_8th", KEYS_ONLY, "Launch Quantization: 1/8", "Ctrl+7"),
    c("options.quantization_quarter", KEYS_ONLY, "Launch Quantization: 1/4", "Ctrl+8"),
    c("options.quantization_bar", KEYS_ONLY, "Launch Quantization: 1 Bar", "Ctrl+9"),
    c("view.clip_notes", KEYS_ONLY, "Clip Editor: Notes", "Shift+Alt+1"),
    c("view.clip_envelopes", KEYS_ONLY, "Clip Editor: Envelopes", "Shift+Alt+2"),
    c("view.clip_expression", KEYS_ONLY, "Clip Editor: Expression", "Shift+Alt+3"),
    c("options.follow", KEYS_ONLY, "Follow", "Shift+Alt+F"),
];

/// AbleCraft's key text as craft-keymap reads it: "Del" is its Delete, "Ctrl" its command
/// modifier (Ctrl off macOS, ⌘ on macOS), "Ctrl++" its Plus.
fn binding(keys: &str) -> Option<Binding> {
    let text = keys.replace("Ctrl+", "Cmd+").replace("Del", "Delete");
    Binding::parse(&text).ok()
}

fn def(cmd: &Cmd) -> CommandDef {
    let scope = if cmd.panel.is_empty() { Scope::app() } else { Scope::new(cmd.panel).unwrap_or_else(Scope::app) };
    let mut d = CommandDef::new(cmd.id, cmd.label, scope).with_path(vec![cmd.menu.into(), cmd.label.into()]);
    for k in cmd.keys.split('|') {
        if let Some(b) = binding(k) {
            d = d.with_default(b);
        }
    }
    d
}

/// The keymap of the catalog, for this computer's system.
pub fn keymap() -> &'static Keymap {
    static KEYMAP: LazyLock<Keymap> = LazyLock::new(|| keymap_for(Platform::current()));
    &KEYMAP
}

fn keymap_for(platform: Platform) -> Keymap {
    let scopes = PANELS.iter().fold(Scopes::new(), |s, p| s.with_panel(p));
    Keymap::new(COMMANDS.iter().map(def).collect(), scopes, platform)
}

#[cfg(test)]
thread_local!(static PLATFORM_HERE: std::cell::Cell<Option<Platform>> = const { std::cell::Cell::new(None) });

/// For tests: what `f` gives with every key text written as on a Mac (#1911).
#[cfg(test)]
pub(crate) fn as_on_a_mac<T>(f: impl FnOnce() -> T) -> T {
    PLATFORM_HERE.with(|p| p.set(Some(Platform::Mac)));
    let t = f();
    PLATFORM_HERE.with(|p| p.set(None));
    t
}

/// The platform whose keys the texts name.
fn platform() -> Platform {
    #[cfg(test)]
    if let Some(p) = PLATFORM_HERE.with(|p| p.get()) {
        return p;
    }
    Platform::current()
}

/// The shortcut text a menu shows for command `id`: AbleCraft's own text, or on macOS the ⌘ form
/// of the same keys. Empty for an unknown id.
pub fn keys(id: &str) -> String {
    let Some(cmd) = COMMANDS.iter().find(|c| c.id == id) else { return String::new() };
    let first = cmd.keys.split('|').next().unwrap_or("");
    if platform().is_mac()
        && let Some(b) = keymap().bindings(&CommandRef::new(id)).first() {
            return b.trigger.display(Platform::Mac);
        }
    first.to_string()
}

/// `text` with the keys it names as this computer's menus show them: a Ctrl+M is the Mac's ⌘M there
/// (#1854), and a Ctrl+click its ⌘click.
pub fn in_text(text: &str) -> String {
    in_text_on(text, platform())
}

fn in_text_on(text: &str, platform: Platform) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = ["Ctrl+", "Shift+", "Alt+"].iter().filter_map(|m| rest.find(m)).min().filter(|_| platform.is_mac()) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        // (the modifiers, and a key of one sign or a word)
        let mut end = 0;
        while let Some(m) = ["Ctrl+", "Shift+", "Alt+"].iter().find(|m| rest[end..].starts_with(**m)) {
            end += m.len();
        }
        let word = rest[end..].find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len() - end);
        end += word.max(rest[end..].chars().next().map_or(0, char::len_utf8));
        match binding(&rest[..end]) {
            Some(b) => out.push_str(&b.trigger.display(platform)),
            // (a click, the wheel or the arrows with the modifiers held: their signs alone - #1904)
            None => {
                let held = &rest[..end - word];
                let signs = binding(&format!("{held}A")).filter(|_| word > 1).map(|b| b.trigger.display(platform));
                out.push_str(signs.as_deref().and_then(|s| s.strip_suffix('A')).unwrap_or(held));
                out.push_str(&rest[end - word..end]);
            }
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys in a help text read as a Mac's on a Mac, every one the control bar's texts name, and the
    /// keys held for a click (#1904); elsewhere the whole text stays (#1854).
    #[test]
    fn keys_in_a_text_are_the_computers_own() {
        for (text, mac) in [
            ("Switches it on or off (Ctrl+M): click", "Switches it on or off (\u{2318}M): click"),
            ("Ctrl+0 None, Ctrl+9 1 Bar.", "\u{2318}0 None, \u{2318}9 1 Bar."),
            ("(Ctrl+Shift+F9).", "(\u{21e7}\u{2318}F9)."),
            ("(Ctrl+Alt+5).", "(\u{2325}\u{2318}5)."),
            ("Ctrl+click picks, Alt+drag copies", "\u{2318}click picks, \u{2325}drag copies"),
            ("Ctrl+Wheel or Alt+Wheel, Ctrl+arrows", "\u{2318}Wheel or \u{2325}Wheel, \u{2318}arrows"),
            ("nothing \u{2318} here", "nothing \u{2318} here"),
            ("ends in Ctrl+", "ends in Ctrl+"),
        ] {
            assert_eq!(in_text_on(text, Platform::Mac), mac);
            assert_eq!(in_text_on(text, Platform::Windows), text);
        }
        for c in COMMANDS.iter().filter(|c| c.keys.contains("Ctrl+")) {
            let k = c.keys.split('|').next().unwrap();
            let shown = in_text_on(&format!("({k})"), Platform::Mac);
            assert!(!shown.contains("Ctrl") && shown.contains('\u{2318}'), "{k}: {shown}");
        }
    }

    /// Every command's keys read as a binding, and the ids are unique.
    #[test]
    fn every_shortcut_reads_as_a_binding() {
        let mut ids = std::collections::HashSet::new();
        for c in COMMANDS {
            assert!(ids.insert(c.id), "{} is listed twice", c.id);
            for k in c.keys.split('|') {
                assert!(binding(k).is_some(), "{}: \"{k}\" does not read as keys", c.id);
            }
        }
    }

    /// No two commands fight over the same keys where both apply, on any system; an overlap the
    /// catalog means (Ctrl+I in the Arrangement and in the Session) only shadows.
    #[test]
    fn no_shortcut_clashes() {
        for platform in [Platform::Windows, Platform::Linux, Platform::Mac] {
            let clashes: Vec<String> = keymap_for(platform)
                .conflicts()
                .into_iter()
                .filter(|c| c.kind == craft_keymap::ConflictKind::Clash)
                .map(|c| format!("{:?}: {} and {}", c.chord, c.a.0.id, c.b.0.id))
                .collect();
            assert!(clashes.is_empty(), "{platform:?}: {}", clashes.join("; "));
        }
    }

    /// Every menu entry with a shortcut takes its text from the catalog: the menus' source has no
    /// shortcut written into it any more, and every id it asks for exists.
    #[test]
    fn the_menus_take_their_shortcuts_from_the_catalog() {
        let src = include_str!("menus.rs");
        for part in src.split("crate::commands::keys(\"").skip(1) {
            let id = part.split('"').next().unwrap_or("");
            assert!(COMMANDS.iter().any(|c| c.id == id), "the menus ask for an unknown command {id}");
        }
        // (each menu-bar command one by one: a count let one go missing behind another asked
        // twice - #447)
        let asked: std::collections::HashSet<&str> = src.split("crate::commands::keys(\"").skip(1).filter_map(|p| p.split('"').next()).collect();
        let missing: Vec<&str> = COMMANDS.iter().filter(|c| c.menu != RIGHT_CLICK && c.menu != KEYS_ONLY && !asked.contains(c.id)).map(|c| c.id).collect();
        assert!(missing.is_empty(), "menu-bar commands the menus don't take from the catalog: {missing:?}");
    }
}

#[cfg(test)]
mod right_click_tests {
    /// The right-click menus show no shortcut written into them: every entry with keys asks the
    /// catalog, and every id it asks for exists.
    #[test]
    fn the_right_click_menus_take_their_shortcuts_from_the_catalog() {
        for (name, src) in [("arrange.rs", include_str!("arrange.rs")), ("session.rs", include_str!("session.rs")), ("detail.rs", include_str!("detail.rs"))] {
            for call in ["item(ui, ", "check(ui, "] {
                for part in src.split(call).skip(1) {
                    let args = part.split(')').next().unwrap_or("");
                    let written = args.split(", \"").nth(1).is_some_and(|k| k.split('"').next().is_some_and(|k| k.contains("Ctrl+") || k.contains("Alt+")));
                    assert!(!written, "{name}: a right-click entry writes its shortcut itself: {args}");
                }
            }
            for part in src.split("crate::commands::keys(\"").skip(1) {
                let id = part.split('"').next().unwrap_or("");
                assert!(super::COMMANDS.iter().any(|c| c.id == id), "{name} asks for an unknown command {id}");
            }
        }
    }
}
