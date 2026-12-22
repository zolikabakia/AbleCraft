//! AbleCraft's drag controls (the mixer's volume fader and every rotary knob) as CraftLibs
//! components: craft-ui runs the press, the drag (craft-behavior's `ValueDrag`, its drag maths
//! written once for every Craft app), the edit gesture and the control's AccessKit node (a slider
//! with its name and value); AbleCraft keeps its own look - the fader's triangle cap and the knob's
//! arc and needle are painted by the callers in `widgets.rs` from the value and the response.
//!
//! The control takes no key focus (`STOPS` is off): AbleCraft's own keys (arrows, Space, the
//! shortcuts) stay where they were. A double-click resets the value, as before, through the
//! returned response.

use craft_behavior::value_drag::DragSegments;
use craft_behavior::{Axis, Metrics, PartKey, PressPhase, Sense, ValueDrag};
use craft_ui::contract::{
    Access, Bind, BindMut, Common, Component, Cx, Edit as _, EditResponse, Focus as _, MeasureCx, Numeric, PartsCx, Pointer as _, Props as _, Remember as _, Role, Show as _,
};
use craft_ui::runtime::env::Label;
use craft_ui::style::{ComponentStyle, StyleCx};
use egui::{Rect, Vec2};

/// The control's one part: a press anywhere on it grabs the value.
const FACE: PartKey = PartKey::new("face");

/// The look of a drag control: nothing of craft-ui's own (AbleCraft paints it).
#[derive(Clone, Debug, PartialEq, ComponentStyle)]
#[non_exhaustive]
pub struct DragValueStyle {
    #[style(metrics)]
    metrics: Metrics,
}

/// A value on 0..1 that a vertical drag moves: up raises it, `travel` points of travel cover the
/// whole range, and Shift (AbleCraft's fine modifier) moves it `fine` times as far.
#[derive(craft_ui::contract::Component, craft_ui::contract::Props)]
pub struct DragValue<'a> {
    #[common]
    common: Common,
    value: Bind<'a, f64>,
    /// The control's place (AbleCraft lays its mixer and devices out itself).
    area: Rect,
    /// Points of travel for the whole range.
    travel: f32,
    /// The factor Shift applies to the travel.
    fine: f64,
}

impl<'a> DragValue<'a> {
    /// A control named `label` over `area`, editing `value` (0..1).
    pub fn new(label: impl Into<Label>, value: Bind<'a, f64>, area: Rect, travel: f32, fine: f64) -> Self {
        DragValue { common: Common::new(), value, area, travel, fine }.label(label)
    }

    /// The drag: relative, vertical, the whole range over `travel` points, Shift for fine steps
    /// (CraftLibs' default would be Alt fine and Shift coarse; AbleCraft's controls always took Shift).
    fn drag(&self) -> ValueDrag {
        let modifiers = craft_behavior::value_drag::DragModifiers::new(Some(craft_behavior::value_drag::DragModifier::Shift), None);
        ValueDrag::relative(1.0 / f64::from(self.travel.max(1.0)), 0.0..=1.0).axis(Axis::Y).fine(self.fine).modifiers(modifiers)
    }
}

impl Component for DragValue<'_> {
    const ROLE: Role = Role::SLIDER;
    const SINGLE_VALUE: bool = true;
    const OVERLAYS: bool = false;
    // (no key focus: AbleCraft's own keys stay with AbleCraft)
    const STOPS: bool = false;
    type Style = DragValueStyle;
    type Output = EditResponse<f64>;

    fn style(_: &StyleCx<'_>, _: DragValueStyleKey) -> DragValueStyle {
        DragValueStyle { metrics: Metrics::new() }
    }

    fn measure(&mut self, _: &MeasureCx<'_, Self>) -> Vec2 {
        self.area.size()
    }

    fn sense(&self) -> Sense {
        // (CONTEXT_CLICK: a right-click reaches it - the rack and kit knobs map to a macro from it)
        Sense::PRESS.union(Sense::CONTEXT_CLICK)
    }

    fn parts(&mut self, rect: Rect, cx: &mut PartsCx<'_, Self>) {
        cx.part(FACE, rect).sense(Sense::PRESS.union(Sense::CONTEXT_CLICK)).value_part().pointer_only("AbleCraft's controls are set by keys through MIDI Map, Key Map and the automation channel");
    }

    fn bind(&mut self) -> Option<BindMut<'_, f64>> {
        Some(self.value.reborrow())
    }

    fn same_value(&self, proposed: &f64, host: &f64) -> bool {
        craft_behavior::same_in_f32(*proposed, *host)
    }

    fn update(&mut self, cx: &mut Cx<'_, Self>) {
        let press = cx.part(FACE).press;
        // (the value the drag began from, and its stretches under and without Shift: Shift pressed
        // or let go partway scales only the travel after it, so the value never jumps)
        if let PressPhase::DragStart { .. } = press.phase {
            *cx.memory::<(f64, DragSegments)>() = (cx.value().copied().unwrap_or(0.0), DragSegments::default());
            cx.begin();
        }
        if matches!(press.phase, PressPhase::DragStart { .. } | PressPhase::Drag { .. } | PressPhase::Release { .. }) && cx.gesture().is_some() {
            let drag = self.drag();
            let (start, mut segments) = *cx.memory::<(f64, DragSegments)>();
            let next = drag.value_segmented(start, &press, false, &mut segments);
            cx.memory::<(f64, DragSegments)>().1 = segments;
            if let Some(next) = next {
                cx.propose(next);
            }
            if matches!(press.phase, PressPhase::Release { .. }) {
                cx.commit();
            }
        }
        // (a screen reader's set-value request)
        if let Some(value) = cx.intents().take_set_value().filter(|v| v.is_finite() && cx.gesture().is_none()) {
            cx.set(value.clamp(0.0, 1.0));
        }
    }

    fn access(&self, access: &mut Access, cx: &Cx<'_, Self>) {
        access.numeric(match cx.value() {
            Some(v) => Numeric::new(*v, 0.0..=1.0),
            None => Numeric::empty(0.0..=1.0),
        });
    }

    fn finish(self, cx: Cx<'_, Self>) -> EditResponse<f64> {
        let requested = cx.context_requested();
        let mut out = cx.edit_response();
        crate::craftpress::context_into(&mut out.response, requested);
        out
    }
}

/// Shows a `DragValue` named `label` over `area` (id `id`) on `value` (0..1) and returns the
/// response: `changed()` when the value moved this frame, `double_clicked()` for the caller's reset.
pub fn drag_value(ui: &mut egui::Ui, id: egui::Id, area: Rect, label: &str, value: &mut f32, travel: f32, fine: f64) -> egui::Response {
    let mut v = f64::from(*value);
    let before = v;
    // (a child ui on the control's place that takes no room in the parent's layout: AbleCraft lays
    // its panels out by hand, and a scope that took room moved what came after it)
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt(id).layout(egui::Layout::top_down(egui::Align::Min)));
    let mut resp = DragValue::new(label.to_owned(), Bind::bound(&mut v), area, travel, fine).id(id).show(&mut child).response;
    if v != before && v.is_finite() {
        *value = v.clamp(0.0, 1.0) as f32;
        resp.mark_changed();
    }
    resp
}

/// The knobs and faders on CraftLibs keep AbleCraft's feel: a drag up raises a knob by its
/// travel (150 points for the whole range), Shift a quarter as far, and a double-click resets
/// it; each is a slider a screen reader finds by its name; and a click on one leaves key focus
/// where it was, so AbleCraft's own keys (Space, the arrows) keep working.
#[cfg(test)]
mod tests {
    use egui::{Event, PointerButton, pos2, vec2};

    /// Drags the knob at `at` up by `dy` points (with `shift` held) and lets go.
    fn drag(h: &mut crate::testui::Harness, view: &mut impl FnMut(&mut egui::Ui), at: egui::Pos2, dy: f32, shift: bool) {
        let mods = egui::Modifiers { shift, ..Default::default() };
        h.mods = mods;
        let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: mods };
        h.frame(vec![Event::PointerMoved(at)], view);
        h.frame(vec![button(at, true)], view);
        for k in 1..=6 {
            h.frame(vec![Event::PointerMoved(at - vec2(0.0, dy * k as f32 / 6.0))], view);
        }
        h.frame(vec![button(at - vec2(0.0, dy), false)], view);
        h.frame(vec![], view);
        h.mods = egui::Modifiers::default();
    }

    #[test]
    fn a_craft_knob_drags_as_before_is_named_and_takes_no_key_focus() {
        let mut h = crate::testui::Harness::new(300.0, 300.0);
        let id = egui::Id::new("test knob");
        let rect = egui::Rect::from_center_size(pos2(150.0, 150.0), vec2(30.0, 30.0));
        let mut norm = 0.5f32;
        let mut view = |ui: &mut egui::Ui| {
            let _ = crate::widgets::knob_at(ui, id, "Track Pan", rect, &mut norm, 0.5, egui::Color32::WHITE, true);
        };
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.find("Track Pan").is_some(), "the knob is in the accessibility tree by its name: {:?}", h.labels());
        drag(&mut h, &mut view, rect.center(), 30.0, false);
        drop(view);
        let up = norm - 0.5;
        assert!((up - 30.0 / 150.0).abs() < 0.02, "30 points up raise it a fifth of the way: {up}");
        let focused = h.ctx.memory(|m| m.focused());
        assert!(focused != Some(id), "the knob took no key focus");
        let before = norm;
        let mut view = |ui: &mut egui::Ui| {
            let _ = crate::widgets::knob_at(ui, id, "Track Pan", rect, &mut norm, 0.5, egui::Color32::WHITE, true);
        };
        drag(&mut h, &mut view, rect.center(), 30.0, true);
        drop(view);
        let fine = norm - before;
        assert!(fine > 0.0 && (fine - up / 4.0).abs() < 0.01, "with Shift a quarter as far: {fine} (plain: {up})");
        let mut view = |ui: &mut egui::Ui| {
            let _ = crate::widgets::knob_at(ui, id, "Track Pan", rect, &mut norm, 0.5, egui::Color32::WHITE, true);
        };
        let button = |pressed| Event::PointerButton { pos: rect.center(), button: PointerButton::Primary, pressed, modifiers: Default::default() };
        h.frame(vec![Event::PointerMoved(rect.center())], &mut view);
        for _ in 0..2 {
            h.frame(vec![button(true)], &mut view);
            h.frame(vec![button(false)], &mut view);
        }
        h.frame(vec![], &mut view);
        drop(view);
        assert_eq!(norm, 0.5, "a double-click resets it");
        // a right-click reaches the knob: the rack's and the kit's knobs map to a macro from it
        let mut right = 0;
        let mut view = |ui: &mut egui::Ui| {
            let resp = crate::widgets::knob_at(ui, id, "Track Pan", rect, &mut norm, 0.5, egui::Color32::WHITE, true);
            right += u32::from(resp.secondary_clicked());
        };
        let rb = |pressed| Event::PointerButton { pos: rect.center(), button: PointerButton::Secondary, pressed, modifiers: Default::default() };
        h.frame(vec![rb(true)], &mut view);
        h.frame(vec![rb(false)], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        assert_eq!(right, 1, "the knob's right-click came through");
    }

    /// Shift pressed partway through a drag slows only the travel after it: the value goes on
    /// from where the plain travel took it instead of jumping back (as AbleCraft's own drag did).
    #[test]
    fn shift_pressed_mid_drag_does_not_jump() {
        let mut h = crate::testui::Harness::new(300.0, 300.0);
        let id = egui::Id::new("test knob");
        let rect = egui::Rect::from_center_size(pos2(150.0, 150.0), vec2(30.0, 30.0));
        let mut norm = 0.5f32;
        let at = rect.center();
        {
            let mut view = |ui: &mut egui::Ui| {
                let _ = crate::widgets::knob_at(ui, id, "Track Pan", rect, &mut norm, 0.5, egui::Color32::WHITE, true);
            };
            let button = |pos, pressed, shift| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers { shift, ..Default::default() } };
            h.frame(vec![Event::PointerMoved(at)], &mut view);
            h.frame(vec![button(at, true, false)], &mut view);
            for k in 1..=5 {
                h.frame(vec![Event::PointerMoved(at - vec2(0.0, 3.0 * k as f32))], &mut view);
            }
            h.mods = egui::Modifiers { shift: true, ..Default::default() };
            for k in 6..=10 {
                h.frame(vec![Event::PointerMoved(at - vec2(0.0, 3.0 * k as f32))], &mut view);
            }
            h.frame(vec![button(at - vec2(0.0, 30.0), false, true)], &mut view);
        }
        h.mods = egui::Modifiers::default();
        let plain = 15.0 / 150.0;
        let fine = 15.0 / 150.0 * 0.25;
        assert!((norm - 0.5 - (plain + fine)).abs() < 0.01, "15 points plain, then 15 with Shift: {} (want {})", norm - 0.5, plain + fine);
    }
}
