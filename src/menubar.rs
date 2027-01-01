//! AbleCraft's menus as craft-libs' `craft-menu` model: every catalogued command (`commands.rs`)
//! in its menu, with its shortcut, and About, Settings and Quit tagged for the places macOS puts
//! them. On macOS the model becomes the system menu bar (craft-menu lays it out the Mac way:
//! the app menu with About, Settings… and Quit, a Window menu), a chosen item runs through
//! `App::run_command`, and its items are greyed, ticked and worded as the in-window menus' when a
//! menu opens (`App::menus_say`). On Windows and Linux craft-menu installs nothing and the window keeps
//! AbleCraft's own in-window menu bar, drawn to match the reference pictures (`menus.rs`).
//!
//! The native bar carries the catalogued commands (those with shortcuts) and About; the in-window
//! menus' other entries (recent Sets, lessons, the Create menu's converters, ...) are still only
//! in the in-window bar.

use craft_menu::{CommandRef, ItemRole, ItemState, LayoutOptions, MenuBar, MenuRole, Row};
use craft_ui::contract::Tracked;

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

/// The system's menu bar and the model it shows.
pub struct SystemMenu {
    native: craft_menu::NativeMenu,
    model: Tracked<MenuBar>,
    /// Its items have been greyed and ticked once.
    told: bool,
}

impl SystemMenu {
    fn new(native: craft_menu::NativeMenu) -> Self {
        SystemMenu { native, model: Tracked::new(model()), told: false }
    }
}

/// Installs the system menu bar on macOS (once, at start); `None` elsewhere, or when AppKit
/// refuses (the in-window bar then stays the only one).
pub fn install(ctx: &egui::Context) -> Option<SystemMenu> {
    if !craft_host::target::Os::current().is_mac() {
        return None;
    }
    // (an open menu is brought up to date; with none open every shortcut reaches the window, whatever
    // was greyed when one last was)
    let open = craft_menu::mac::MacOptions::default().update_while_open(true);
    craft_menu::mac::install_with(ctx, &craft_menu::mac_layout(&model(), &options()).bar, open).map(SystemMenu::new)
}

/// How the item of command `id` shows: as its entry in the in-window menus (found by its menu and its
/// keys: some change their words, Undo to Nothing to Undo).
fn state_of(said: &[crate::menus::Said], id: &str) -> ItemState {
    let Some(cmd) = crate::commands::COMMANDS.iter().find(|c| c.id == id) else { return ItemState::default() };
    let keys = crate::commands::keys(id);
    let Some(s) = said.iter().find(|s| s.menu == cmd.menu && s.keys == keys) else { return ItemState::default() };
    ItemState::default().enabled(s.enabled).checked(s.ticked).title((s.label != cmd.label).then(|| s.label.clone()))
}

impl crate::app::App {
    /// Each frame on macOS: the native menu's events, what may run now, the commands chosen, and, as a
    /// menu opens, what its items show. They were all black and unticked, whatever was open or could be
    /// done (#1644).
    pub(crate) fn system_menu_frame(&mut self, ctx: &egui::Context) {
        let Some(mut menu) = self.native_menu.take() else { return };
        menu.native.poll(ctx);
        menu.native.set_gate(craft_menu::Gate::default().modal(self.any_dialog_open()).text_editing(ctx.text_edit_focused()));
        for c in menu.native.take_clicks(ctx) {
            self.run_command(ctx, &c.id);
        }
        if menu.native.take_opened() || !menu.told {
            menu.told = true;
            let said = self.menus_say(ctx);
            craft_menu::apply_state(&mut menu.model, |c| state_of(&said, &c.id));
        }
        for clash in menu.native.sync_with(&menu.model, || craft_menu::mac_layout(&menu.model, &options())) {
            log::warn!("two menu items have the same keys: {clash:?}");
        }
        self.native_menu = Some(menu);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_menu::{Node, Target};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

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

    /// A stand-in for the system's menu bar: what it was last shown, and what is chosen in it.
    struct Fake {
        shown: Rc<RefCell<Option<MenuBar>>>,
        events: Rc<RefCell<Vec<craft_menu::Event>>>,
        open: Rc<Cell<bool>>,
    }

    impl craft_menu::Backend for Fake {
        fn sync(&mut self, bar: &MenuBar) {
            *self.shown.borrow_mut() = Some(bar.clone());
        }
        fn drain(&mut self) -> Vec<craft_menu::Event> {
            std::mem::take(&mut self.events.borrow_mut())
        }
        fn tracking(&self) -> bool {
            self.open.get()
        }
        fn update_while_open(&self) -> bool {
            true
        }
        fn attach(&mut self, _: craft_menu::Dispatch) {}
    }

    /// The system menu bar's items are greyed, ticked and worded as the in-window menus' are, each time
    /// a menu opens; what is chosen runs, and with no menu open no shortcut is held back (#1644).
    #[test]
    fn the_system_bar_shows_what_the_window_menus_show() {
        use crate::app::{App, View};
        let mut app = App::for_tests();
        let (shown, events, open) = (Rc::new(RefCell::new(None)), Rc::new(RefCell::new(vec![])), Rc::new(Cell::new(false)));
        app.native_menu = Some(SystemMenu::new(craft_menu::NativeMenu::new(Box::new(Fake { shown: shown.clone(), events: events.clone(), open: open.clone() }))));
        app.view = View::Session;
        app.show_browser = true;
        let mut frame = eframe::Frame::_new_kittest();
        let mut h = crate::testui::Harness::new(1400.0, 900.0);
        let mut look = |app: &mut App, event: Option<craft_menu::Event>| {
            open.set(matches!(event, Some(craft_menu::Event::Opened)));
            events.borrow_mut().extend(event);
            h.frame(vec![], &mut |ui: &mut egui::Ui| eframe::App::ui(app, ui, &mut frame));
            let bar: MenuBar = shown.borrow().clone().expect("shown");
            move |id: &str| {
                let it = bar.find(&CommandRef::new(id)).unwrap_or_else(|| panic!("no item {id}"));
                (it.label.clone(), it.enabled, it.kind)
            }
        };
        use craft_menu::{Event::Opened, ItemKind::{Check, Plain}};
        let at = look(&mut app, Some(Opened));
        assert_eq!(at("file.close_window"), ("Close Window".into(), false, Plain));
        assert_eq!(at("edit.undo"), ("Nothing to Undo".into(), false, Plain));
        assert_eq!((at("edit.cut_time").1, at("file.save").1), (false, true));
        assert_eq!((at("view.browser").2, at("view.console").2), (Check(true), Check(false)));
        // an edit, the Arrangement, the browser closed from the system's own menu
        app.song.tracks[0].name = "Other".into();
        app.changed();
        app.finish_edit();
        app.view = View::Arrange;
        let _ = look(&mut app, Some(craft_menu::Event::Click(CommandRef::new("view.browser"))));
        assert!(!app.show_browser, "the command chosen runs");
        let at = look(&mut app, Some(Opened));
        assert_eq!(at("edit.undo"), ("Undo".into(), true, Plain));
        assert_eq!((at("edit.cut_time").1, at("view.browser").2), (true, Check(false)));
        // (closed, a shortcut of an item greyed when a menu last opened goes through)
        let at = look(&mut app, None);
        assert!(at("file.close_window").1);
    }

    /// Every command of the bar has its entry in the in-window menus, by the menu and the keys its
    /// state is found by, and no two share them.
    #[test]
    fn every_item_finds_its_entry() {
        let mut app = crate::app::App::for_tests();
        let mut said = vec![];
        crate::testui::Harness::new(400.0, 300.0).frame(vec![], &mut |ui: &mut egui::Ui| said = app.menus_say(ui.ctx()));
        for c in crate::commands::COMMANDS.iter().filter(|c| MENUS.contains(&c.menu)) {
            let keys = crate::commands::keys(c.id);
            let n: Vec<&str> = said.iter().filter(|s| s.menu == c.menu && s.keys == keys).map(|s| s.label.as_str()).collect();
            assert_eq!(n.len(), 1, "{}: {n:?}", c.id);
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
