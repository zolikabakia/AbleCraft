//! AbleCraft's stereo level meter as a CraftLibs component: a meter in the accessibility tree
//! (its name and the louder side's level in dB), painted through craft-ui's content painter in
//! AbleCraft's own look (`widgets::paint_stereo_meter`: two bars of the same width, the gradient -
//! craft-ui's `ramp` - the average level over the dimmer peak, the peak-hold lines and the clip
//! lights). The hold and clip timing stays with the caller (`widgets::stereo_meter`), which hands
//! each frame's `MeterFrame` in: a craft component carries nothing between frames.

use craft_behavior::{Input, Metrics, Sense};
use craft_ui::contract::{Access, Common, Component, Cx, MeasureCx, Numeric, PaintUi, Props as _, Role, Show as _};
use craft_ui::runtime::env::Label;
use craft_ui::style::{ComponentStyle, StyleCx};
use egui::{Rect, Vec2};

use crate::widgets::MeterFrame;

/// The look of the meter: nothing of craft-ui's own (AbleCraft paints it).
#[derive(Clone, Debug, PartialEq, ComponentStyle)]
#[non_exhaustive]
pub struct StereoMeterStyle {
    #[style(metrics)]
    metrics: Metrics,
}

/// A stereo level meter showing `frame`.
#[derive(craft_ui::contract::Component, craft_ui::contract::Props)]
#[component(content_painter)]
pub struct StereoMeter {
    #[common]
    common: Common,
    frame: MeterFrame,
}

impl StereoMeter {
    /// A meter named `label` showing `frame`.
    pub fn new(label: impl Into<Label>, frame: MeterFrame) -> Self {
        StereoMeter { common: Common::new(), frame }.label(label)
    }
}

/// The meter's range in dB, as its accessibility node gives it.
const RANGE: std::ops::RangeInclusive<f64> = -70.0..=6.0;

impl Component for StereoMeter {
    const ROLE: Role = Role::METER;
    const INPUT: Input = Input::Display;
    const PARTS: bool = false;
    const STOPS: bool = false;
    const OVERLAYS: bool = false;
    const SHOWS_LABEL: bool = false;
    type Style = StereoMeterStyle;
    type Output = egui::Response;

    fn style(_: &StyleCx<'_>, _: StereoMeterStyleKey) -> StereoMeterStyle {
        StereoMeterStyle { metrics: Metrics::new() }
    }

    fn measure(&mut self, _: &MeasureCx<'_, Self>) -> Vec2 {
        self.frame.area().size()
    }

    fn sense(&self) -> Sense {
        Sense::empty()
    }

    fn access(&self, access: &mut Access, _: &Cx<'_, Self>) {
        let louder = self.frame.peak_db[0].max(self.frame.peak_db[1]);
        access.numeric(Numeric::new(f64::from(louder), RANGE));
    }

    fn paint(&mut self, ui: &mut PaintUi<'_>, cx: &Cx<'_, Self>) {
        let painter = ui.content_painter(cx).painter;
        let ppp = painter.pixels_per_point();
        crate::widgets::paint_stereo_meter(&painter, ppp, &self.frame);
    }

    fn finish(self, cx: Cx<'_, Self>) -> egui::Response {
        cx.response.clone()
    }
}

/// Shows a `StereoMeter` named `name` with id `id` on `frame`'s area, clipped to `clip` (the
/// caller's painter's clip), in a child of `ui` that takes no room in its layout.
pub fn show(ui: &mut egui::Ui, id: egui::Id, clip: Rect, name: &str, frame: MeterFrame) {
    let area = frame.area();
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt(id).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(clip.intersect(ui.clip_rect()));
    let _ = StereoMeter::new(name.to_owned(), frame).id(id.with("craft meter")).show(&mut child);
}

/// The meter is in the accessibility tree by its name, and it takes no press: a click on it
/// still reaches what lies under it (a device meter's click puts its clip lights out; the
/// mixer's fader is dragged across its meter).
#[cfg(test)]
mod tests {
    use egui::{Event, PointerButton, Rect, pos2, vec2};

    #[test]
    fn the_craft_meter_is_named_and_lets_clicks_through() {
        let mut h = crate::testui::Harness::new(200.0, 200.0);
        let r = Rect::from_min_size(pos2(50.0, 50.0), vec2(9.0, 100.0));
        let mut clicks = 0;
        let mut view = |ui: &mut egui::Ui| {
            let resp = ui.interact(r.expand(2.0), egui::Id::new("under"), egui::Sense::click());
            let clip = ui.clip_rect();
            crate::widgets::stereo_meter(ui, clip, "Output Meter", egui::Id::new("m"), r, [0.5, 1.2], None, true);
            if resp.clicked() {
                clicks += 1;
            }
        };
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.find("Output Meter").is_some(), "the meter is named in the tree: {:?}", h.labels());
        let at = r.center();
        let b = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        h.frame(vec![Event::PointerMoved(at)], &mut view);
        h.frame(vec![b(true)], &mut view);
        h.frame(vec![b(false)], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        assert_eq!(clicks, 1, "the click reached the control under the meter");
    }
}
