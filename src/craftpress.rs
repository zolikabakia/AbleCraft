//! AbleCraft's hand-drawn press targets (the browser's tag chips and list rows, side panel
//! entries, control bar buttons...) as a CraftLibs component: craft-ui runs the press (click,
//! double-click, right-click and, where asked, drag) and puts the target in the accessibility
//! tree as what it is - a button, a list item, a tab - with its name and whether it is picked.
//! AbleCraft keeps its own look: the caller paints from the returned response, as it did from
//! `ui.interact`.
//!
//! The target takes no key focus (`STOPS` is off): AbleCraft's own keys stay where they were.

use craft_behavior::{Metrics, Sense};
use craft_ui::contract::{Access, Common, Component, Cx, MeasureCx, Props as _, Role, Show as _};
use craft_ui::runtime::env::Label;
use craft_ui::style::{ComponentStyle, StyleCx};
use egui::{Rect, Vec2};

/// What a press target is, for the accessibility tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A button (a chip that turns a filter on is a button that is picked or not).
    Button,
    /// A row of a list.
    ListItem,
    /// A tab.
    Tab,
    /// A row of a tree (a folder or a section that folds).
    TreeItem,
    /// A divider dragged to resize the panels beside it.
    Splitter,
}

impl Kind {
    fn role(self) -> Role {
        match self {
            Kind::Button => Role::BUTTON,
            Kind::ListItem => Role::LIST_ITEM,
            Kind::Tab => Role::TAB,
            Kind::TreeItem => Role::TREE_ITEM,
            Kind::Splitter => Role::SPLITTER,
        }
    }
}

/// The look of a press target: nothing of craft-ui's own (AbleCraft paints it).
#[derive(Clone, Debug, PartialEq, ComponentStyle)]
#[non_exhaustive]
pub struct PressTargetStyle {
    #[style(metrics)]
    metrics: Metrics,
}

/// A target over `area` that a press acts on.
#[derive(craft_ui::contract::Component, craft_ui::contract::Props)]
pub struct PressTarget {
    #[common]
    common: Common,
    area: Rect,
    kind: Kind,
    drag: bool,
    /// False for a target its caller greys out (asked to sense hover only): it takes no press
    /// and is disabled in the accessibility tree (#818).
    active: bool,
}

impl Component for PressTarget {
    const ROLE: Role = Role::BUTTON;
    const ALT_ROLES: &'static [Role] = &[Role::LIST_ITEM, Role::TAB, Role::TREE_ITEM, Role::SPLITTER];
    const PARTS: bool = false;
    const OVERLAYS: bool = false;
    // (no key focus: AbleCraft's own keys stay with AbleCraft)
    const STOPS: bool = false;
    const SHOWS_LABEL: bool = false;
    type Style = PressTargetStyle;
    type Output = egui::Response;

    fn style(_: &StyleCx<'_>, _: PressTargetStyleKey) -> PressTargetStyle {
        PressTargetStyle { metrics: Metrics::new() }
    }

    fn measure(&mut self, _: &MeasureCx<'_, Self>) -> Vec2 {
        self.area.size()
    }

    fn sense(&self) -> Sense {
        if !self.active {
            return Sense::HOVER;
        }
        // (CONTEXT_CLICK: a right-click reaches it, for the context menus hung on it)
        if self.drag { Sense::PRESS.union(Sense::CONTEXT_CLICK) } else { Sense::CLICK.union(Sense::CONTEXT_CLICK) }
    }

    fn access(&self, access: &mut Access, _: &Cx<'_, Self>) {
        // (Button is the component's own role; the others are its ALT_ROLES, which only `access`
        // may pick - a debug check of craft-ui's)
        if self.kind != Kind::Button {
            access.role(self.kind.role());
        }
    }

    fn finish(self, cx: Cx<'_, Self>) -> egui::Response {
        let mut resp = cx.response.clone();
        context_into(&mut resp, cx.context_requested());
        resp
    }
}

/// Marks `resp` right-clicked when craft-ui says the component was asked for its context menu
/// this frame (a right-click on it, the Menu key or Shift+F10, a screen reader's Show Context
/// Menu): craft-ui takes the right press, so egui's response would not show it, and AbleCraft's
/// context menus open on `secondary_clicked()`. With no right button this frame (a key or a
/// screen reader asked), the long-touch flag stands for it, as a touch screen's long press does.
pub fn context_into(resp: &mut egui::Response, requested: bool) {
    if !requested {
        return;
    }
    resp.flags.insert(egui::response::Flags::CLICKED);
    if !resp.secondary_clicked() {
        resp.flags.insert(egui::response::Flags::LONG_TOUCHED);
    }
}

/// Shows a press target named `name` of `kind` over `area` with id `id` (picked or not when
/// `picked` says, as a chip or a selected row is), sensing clicks - and drags with `drag` - and
/// returns its response, as `ui.interact` did: `clicked()`, `double_clicked()`,
/// `secondary_clicked()`, `hovered()`, `dragged()`.
#[allow(clippy::too_many_arguments)]
pub fn press(ui: &mut egui::Ui, id: egui::Id, area: Rect, name: &str, kind: Kind, picked: Option<bool>, drag: bool) -> egui::Response {
    show_target(ui, id, area, name, kind, picked, drag, true)
}

/// `press`, or with `active` false a greyed-out target: hover only, disabled in the tree.
#[allow(clippy::too_many_arguments)]
fn show_target(ui: &mut egui::Ui, id: egui::Id, area: Rect, name: &str, kind: Kind, picked: Option<bool>, drag: bool, active: bool) -> egui::Response {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt(id).layout(egui::Layout::top_down(egui::Align::Min)));
    let mut target = PressTarget { common: Common::new(), area, kind, drag, active }.label(Label::from(name.to_owned())).id(id).enabled(active);
    if let Some(on) = picked {
        target = target.selected(on);
    }
    target.show(&mut child)
}
/// `press` for a call that had `ui.interact(area, id, sense)`: a button named `name`, sensing
/// drags when `sense` did.
pub fn press_sense(ui: &mut egui::Ui, id: egui::Id, area: Rect, name: &str, sense: egui::Sense) -> egui::Response {
    // (a sense that neither clicks nor drags is how a caller greys a button out: no press, and
    // disabled for screen readers - it became a click target - #818)
    let active = sense.senses_click() || sense.senses_drag();
    show_target(ui, id, area, name, Kind::Button, None, sense.senses_drag(), active)
}


/// A press target answers as `ui.interact` did - a click, a double-click, a right-click (the
/// context menus hang on it), a drag where asked, the hover the caller paints from - is named
/// in the accessibility tree, and takes no key focus.
#[cfg(test)]
mod tests {
    use super::{Kind, press};
    use egui::{Event, PointerButton, Rect, pos2, vec2};

    #[derive(Default, Debug)]
    struct Seen {
        clicks: u32,
        doubles: u32,
        secondary: u32,
        dragged: u32,
        hovered: bool,
    }

    #[test]
    fn a_press_target_clicks_double_clicks_right_clicks_and_drags_as_before() {
        let mut h = crate::testui::Harness::new(300.0, 200.0);
        let r = Rect::from_min_size(pos2(40.0, 40.0), vec2(80.0, 18.0));
        let id = egui::Id::new("chip");
        let mut seen = Seen::default();
        let mut view = |ui: &mut egui::Ui| {
            let resp = press(ui, id, r, "Bass", Kind::Button, Some(true), true);
            seen.clicks += u32::from(resp.clicked());
            seen.doubles += u32::from(resp.double_clicked());
            seen.secondary += u32::from(resp.secondary_clicked());
            seen.dragged += u32::from(resp.dragged());
            seen.hovered |= resp.hovered();
        };
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.find("Bass").is_some(), "named in the tree: {:?}", h.labels());
        let at = r.center();
        let b = |button, pressed| Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
        h.frame(vec![Event::PointerMoved(at)], &mut view);
        for _ in 0..2 {
            h.frame(vec![b(PointerButton::Primary, true)], &mut view);
            h.frame(vec![b(PointerButton::Primary, false)], &mut view);
        }
        h.frame(vec![b(PointerButton::Secondary, true)], &mut view);
        h.frame(vec![b(PointerButton::Secondary, false)], &mut view);
        h.frame(vec![], &mut view);
        // (a drag, well after the double-click)
        for _ in 0..10 {
            h.frame(vec![], &mut view);
        }
        h.frame(vec![b(PointerButton::Primary, true)], &mut view);
        for k in 1..=5 {
            h.frame(vec![Event::PointerMoved(at + vec2(6.0 * k as f32, 0.0))], &mut view);
        }
        h.frame(vec![Event::PointerButton { pos: at + vec2(30.0, 0.0), button: PointerButton::Primary, pressed: false, modifiers: Default::default() }], &mut view);
        drop(view);
        assert!(seen.hovered, "{seen:?}");
        assert!(seen.clicks >= 2 && seen.doubles == 1, "two clicks, one double-click: {seen:?}");
        assert_eq!(seen.secondary, 1, "{seen:?}");
        assert!(seen.dragged > 0, "{seen:?}");
        assert!(h.ctx.memory(|m| m.focused()) != Some(id), "no key focus");
    }
}
