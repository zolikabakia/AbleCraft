//! AbleCraft's menus as craft-libs' `craft-menu` model: every catalogued command (`commands.rs`)
//! in its menu, with its shortcut, and About, Settings and Quit tagged for the places macOS puts
//! them. On macOS the model becomes the system menu bar (craft-menu lays it out the Mac way:
//! the app menu with About, Settings… and Quit, a Window menu), and a chosen item runs through
//! `App::run_command`. On Windows and Linux craft-menu installs nothing and the window keeps
//! AbleCraft's own in-window menu bar, drawn to match the reference pictures (`menus.rs`).
//!
//! The native bar carries the catalogued commands (those with shortcuts) and About; the in-window
//! menus' other entries (recent Sets, lessons, the Create menu's converters, ...) are still only
//! in the in-window bar.

use craft_menu::{CommandRef, ItemRole, LayoutOptions, MenuBar, MenuRole, Row};

/// The menus, in the in-window bar's order.
pub const MENUS: [&str; 8] = ["File", "Edit", "Create", "Playback", "View", "Navigate", "Options", "Help"];

/// The menu bar model of the catalog.
pub fn model() -> MenuBar {
    let keymap = crate::commands::keymap();
    let mut rows: Vec<Row> = crate::commands::COMMANDS
        .iter()
        // (the right-click menus' own commands have no menu-bar menu)
        .filter(|c| MENUS.contains(&c.menu))
        .map(|c| {
            let command = CommandRef::new(c.id);
            let row = Row::new(&[c.menu], command.clone(), c.label);
            // (a menu row shows one key press; craft-keymap triggers can also be clicks, double presses or holds)
            match keymap.bindings(&command).first().and_then(|b| b.trigger.single_chord()) {
                Some(chord) => row.shortcut(chord),
                None => row,
            }
        })
        .collect();
    rows.push(Row::new(&["Help"], CommandRef::new("help.about"), "About AbleCraft"));
    let mut bar = craft_menu::from_items(&MENUS, &rows);
    bar.tag_menu("File", MenuRole::File);
    bar.tag_menu("Edit", MenuRole::Edit);
    bar.tag_menu("View", MenuRole::View);
    bar.tag_menu("Help", MenuRole::Help);
    bar.tag_item(&CommandRef::new("help.about"), ItemRole::About);
    bar.tag_item(&CommandRef::new("options.settings"), ItemRole::Settings);
    bar.tag_item(&CommandRef::new("file.quit"), ItemRole::Quit);
    bar
}

fn options() -> LayoutOptions<'static> {
    LayoutOptions::new("AbleCraft")
}

/// Installs the system menu bar on macOS (once, at start); `None` elsewhere, or when AppKit
/// refuses (the in-window bar then stays the only one).
pub fn install(ctx: &egui::Context) -> Option<craft_menu::NativeMenu> {
    if !craft_host::target::Os::current().is_mac() {
        return None;
    }
    craft_menu::mac::install(ctx, &craft_menu::mac_layout(&model(), &options()).bar)
}

/// Each frame on macOS: the native menu's events, what may run now, and the commands chosen.
pub fn commands_chosen(menu: &mut craft_menu::NativeMenu, ctx: &egui::Context, modal: bool) -> Vec<String> {
    menu.poll(ctx);
    menu.set_gate(craft_menu::Gate::default().modal(modal).text_editing(ctx.text_edit_focused()));
    menu.take_clicks(ctx).into_iter().map(|c| c.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_menu::{Node, Target};

    fn commands(nodes: &[Node], out: &mut Vec<String>) {
        for n in nodes {
            match n {
                Node::Item(it) => out.push(it.command.id.clone()),
                Node::Submenu { children, .. } => commands(children, out),
                _ => {}
            }
        }
    }

    fn all(bar: &MenuBar) -> Vec<String> {
        let mut out = vec![];
        for m in &bar.menus {
            commands(&m.children, &mut out);
        }
        out
    }

    /// Every catalogued command is in the model and in the Windows, Linux and Mac layouts, and
    /// every command the bar can send runs (`run_command` has a case for it).
    #[test]
    fn every_command_is_in_every_layout_and_runs() {
        let runs = include_str!("command_run.rs");
        for target in [Target::Windows, Target::Linux, Target::Mac] {
            let ids = all(&craft_menu::layout(&model(), target, &options()).bar);
            for c in crate::commands::COMMANDS.iter().filter(|c| MENUS.contains(&c.menu)) {
                assert!(ids.iter().any(|i| i == c.id), "{target:?}: {} is missing", c.id);
            }
            for id in ids.iter().filter(|i| !i.is_empty() && i.contains('.') && !i.starts_with("craft.")) {
                if id != "file.close_window" && crate::commands::COMMANDS.iter().any(|c| c.id == id) || id == "help.about" {
                    assert!(runs.contains(&format!("\"{id}\"")), "{target:?}: {id} has no case in run_command");
                }
            }
        }
    }

    /// On macOS, About, Settings and Quit go to the app menu (found by role, not title).
    #[test]
    fn the_mac_layout_has_the_app_menu() {
        let mac = craft_menu::mac_layout(&model(), &options()).bar;
        let mut first = vec![];
        commands(&mac.menus[0].children, &mut first);
        for id in ["help.about", "options.settings", "file.quit"] {
            assert!(first.iter().any(|i| i == id), "{id} is not in the app menu: {first:?}");
        }
    }
}
