//! AbleCraft's colours and hand-drawn controls: knobs, faders, meters, small toggle buttons.

use egui::{Align2, Color32, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

// The interface colours follow the chosen theme (see theme.rs): each is AbleCraft's own grey or
// accent mapped onto the theme. (Upper-case names, as they were constants before themes.)
/// Paints `col` over the four corners of `r` outside a rounding of radius `rad`, so square
/// content drawn inside a rounded frame doesn't poke out past the curve.
pub fn mask_corners(p: &egui::Painter, r: Rect, rad: f32, col: Color32) {
    if rad <= 0.5 {
        return;
    }
    let corners = [
        (r.left_top(), pos2(r.left() + rad, r.top() + rad), std::f32::consts::PI),
        (r.right_top(), pos2(r.right() - rad, r.top() + rad), -std::f32::consts::FRAC_PI_2),
        (r.right_bottom(), pos2(r.right() - rad, r.bottom() - rad), 0.0),
        (r.left_bottom(), pos2(r.left() + rad, r.bottom() - rad), std::f32::consts::FRAC_PI_2),
    ];
    let mut mesh = egui::Mesh::default();
    for (corner, c, a0) in corners {
        // a fan from the square corner to the arc
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(corner, col);
        let steps = 8;
        for k in 0..=steps {
            let a = a0 + std::f32::consts::FRAC_PI_2 * k as f32 / steps as f32;
            mesh.colored_vertex(c + vec2(a.cos(), a.sin()) * rad, col);
        }
        for k in 0..steps {
            mesh.add_triangle(base, base + 1 + k, base + 2 + k);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// The middle button, kept apart from egui: its presses never reach the widgets (a middle drag
/// pans the view under it and never moves the clip, knob or divider it starts on).
#[derive(Default)]
struct Middle {
    down: bool,
    origin: Pos2,
    last: Option<Pos2>,
    /// How far the pointer moved with the button down in this frame's input.
    delta: Vec2,
}

static MIDDLE: std::sync::Mutex<Option<Middle>> = std::sync::Mutex::new(None);

/// Takes the middle button's presses and releases out of this frame's input (called from the
/// input hook, before egui reads it), keeping where the drag began and how far it moved.
pub fn take_middle_button(raw: &mut egui::RawInput) {
    let Ok(mut guard) = MIDDLE.lock() else { return };
    let m = guard.get_or_insert_with(Middle::default);
    m.delta = Vec2::ZERO;
    raw.events.retain(|e| match e {
        egui::Event::PointerMoved(p) => {
            if m.down
                && let Some(l) = m.last {
                    m.delta += *p - l;
                }
            m.last = Some(*p);
            true
        }
        egui::Event::PointerButton { button: egui::PointerButton::Middle, pressed, pos, .. } => {
            m.down = *pressed;
            if *pressed {
                m.origin = *pos;
            }
            m.last = Some(*pos);
            false
        }
        egui::Event::PointerGone => {
            m.down = false;
            m.last = None;
            true
        }
        _ => true,
    });
}

/// A middle-button drag that began inside `r`: how far the pointer moved this frame. Views pan
/// with it like a hand moving the page - the content follows the pointer, in every direction -
/// and the pointer shows a closed hand while it lasts.
pub fn middle_drag(ui: &Ui, r: Rect) -> Option<Vec2> {
    let d = {
        let guard = MIDDLE.lock().ok()?;
        let m = guard.as_ref()?;
        (m.down && r.contains(m.origin)).then_some(m.delta)?
    };
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    if d != Vec2::ZERO {
        ui.ctx().request_repaint();
    }
    Some(d)
}

/// The egui plugin that runs `take_middle_button` on every pass's input.
pub struct MiddlePan;

impl egui::Plugin for MiddlePan {
    fn debug_name(&self) -> &'static str {
        "ablecraft middle-button pan"
    }
    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        take_middle_button(input);
    }
}

/// Where the middle-button drag under way began.
pub fn middle_origin() -> Option<Pos2> {
    let guard = MIDDLE.lock().ok()?;
    guard.as_ref().filter(|m| m.down).map(|m| m.origin)
}

#[allow(non_snake_case)]
pub fn WIN() -> Color32 {
    crate::theme::g(54)
}
#[allow(non_snake_case)]
pub fn PANEL() -> Color32 {
    crate::theme::g(42)
}
#[allow(non_snake_case)]
pub fn PANEL2() -> Color32 {
    crate::theme::g(54)
}
#[allow(non_snake_case)]
pub fn PANEL3() -> Color32 {
    crate::theme::g(72)
}
#[allow(non_snake_case)]
pub fn SLOT() -> Color32 {
    crate::theme::g(54)
}
#[allow(non_snake_case)]
pub fn LINE() -> Color32 {
    crate::theme::g(38)
}
#[allow(non_snake_case)]
pub fn BTN() -> Color32 {
    crate::theme::g(24)
}
#[allow(non_snake_case)]
pub fn FIELD() -> Color32 {
    crate::theme::g(36)
}
#[allow(non_snake_case)]
pub fn ICON() -> Color32 {
    crate::theme::g(176)
}
#[allow(non_snake_case)]
pub fn TEXT() -> Color32 {
    crate::theme::g(212)
}
#[allow(non_snake_case)]
pub fn DIM() -> Color32 {
    crate::theme::g(150)
}
#[allow(non_snake_case)]
pub fn ACCENT() -> Color32 {
    crate::theme::accent()
}
#[allow(non_snake_case)]
pub fn SEL() -> Color32 {
    crate::theme::sel()
}
#[allow(non_snake_case)]
pub fn SELROW() -> Color32 {
    crate::theme::sel_row()
}
pub const GREEN: Color32 = Color32::from_rgb(96, 222, 92);
pub const RED: Color32 = Color32::from_rgb(255, 85, 89);
#[allow(non_snake_case)]
pub fn SOLO() -> Color32 {
    crate::theme::solo()
}
#[allow(non_snake_case)]
pub fn KNOB() -> Color32 {
    crate::theme::knob()
}
#[allow(non_snake_case)]
pub fn MAIN_ORANGE() -> Color32 {
    crate::theme::hot()
}
pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn shade(c: Color32, k: f32) -> Color32 {
    Color32::from_rgb(
        (c.r() as f32 * k).clamp(0.0, 255.0) as u8,
        (c.g() as f32 * k).clamp(0.0, 255.0) as u8,
        (c.b() as f32 * k).clamp(0.0, 255.0) as u8,
    )
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Text on a coloured surface: the theme's text colour, or its opposite when that reads better
/// (always at least 4.5:1; see theme::on_fill).
pub fn text_on(bg: Color32) -> Color32 {
    crate::theme::on_fill(bg)
}

pub fn small() -> FontId {
    FontId::proportional(11.0)
}
pub fn tiny() -> FontId {
    FontId::proportional(9.5)
}

pub fn setup_style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL();
    v.window_fill = PANEL();
    v.extreme_bg_color = FIELD();
    v.faint_bg_color = PANEL2();
    v.selection.bg_fill = shade(SEL(), 0.55);
    v.selection.stroke = Stroke::new(1.0, SEL());
    v.widgets.noninteractive.bg_fill = PANEL();
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT());
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE());
    v.widgets.inactive.bg_fill = PANEL2();
    v.widgets.inactive.weak_bg_fill = PANEL2();
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT());
    v.widgets.hovered.bg_fill = PANEL3();
    v.widgets.hovered.weak_bg_fill = PANEL3();
    v.widgets.active.bg_fill = shade(ACCENT(), 0.7);
    v.widgets.active.weak_bg_fill = shade(ACCENT(), 0.7);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = egui::CornerRadius::same(2);
    }
    v.window_corner_radius = egui::CornerRadius::same(3);
    v.menu_corner_radius = egui::CornerRadius::same(2);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = vec2(4.0, 3.0);
        s.spacing.button_padding = vec2(5.0, 1.0);
        s.spacing.interact_size.y = 18.0;
        use egui::TextStyle::*;
        s.text_styles.insert(Body, FontId::proportional(12.0));
        s.text_styles.insert(Button, FontId::proportional(12.0));
        s.text_styles.insert(Small, FontId::proportional(10.0));
        s.text_styles.insert(Monospace, FontId::monospace(12.0));
        s.text_styles.insert(Heading, FontId::proportional(15.0));
    });
}

/// A preview (listen) switch: lit in the theme's accent with a dark headphones icon when on;
/// a dark outlined tile with the headphones crossed out when off, so the two states can't be
/// mistaken for each other.
pub fn preview_toggle(ui: &mut Ui, id: egui::Id, r: Rect, on: bool) -> Response {
    let resp = ui.interact(r, id, Sense::CLICK);
    let p = ui.painter();
    let rad = crate::theme::rr(3.0);
    let icon_col = if on {
        let fill = if resp.hovered() { crate::theme::lerp(ACCENT(), Color32::WHITE, 0.15) } else { ACCENT() };
        p.rect_filled(r, rad, fill);
        crate::theme::on_fill(fill)
    } else {
        p.rect_filled(r, rad, crate::theme::g(if resp.hovered() { 44 } else { 28 }));
        p.rect_stroke(r, rad, Stroke::new(1.0, crate::theme::g(if resp.hovered() { 140 } else { 96 })), StrokeKind::Inside);
        crate::theme::g(if resp.hovered() { 200 } else { 160 })
    };
    let s = (r.height() - 4.0).min(r.width() - 4.0).max(8.0);
    let ir = Rect::from_center_size(r.center(), Vec2::splat(s));
    crate::icons::draw(p, ir, &crate::icons::HEADPHONES, icon_col);
    if !on {
        // crossed out
        p.line_segment([ir.left_top() + vec2(1.0, 1.0), ir.right_bottom() - vec2(1.0, 1.0)], Stroke::new(1.6, crate::theme::g(28)));
        p.line_segment([ir.left_top() + vec2(1.0, 0.0), ir.right_bottom() - vec2(1.0, 2.0)], Stroke::new(1.3, icon_col));
    }
    resp
}

/// The original's zoom pointer for rulers (beat ruler, note ruler): a plain magnifier drawn at
/// the pointer, over everything; the system pointer is hidden while it shows.
pub fn magnifier_cursor(ctx: &egui::Context, at: Pos2) {
    ctx.set_cursor_icon(egui::CursorIcon::None);
    let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("magnifier_cursor")));
    for (w, col) in [(3.2, Color32::BLACK), (1.5, Color32::WHITE)] {
        lp.circle_stroke(at, 5.0, Stroke::new(w, col));
        lp.line_segment([at + vec2(3.6, 3.6), at + vec2(8.5, 8.5)], Stroke::new(w + 0.6, col));
    }
}

/// Four small corner marks around the control under the pointer (or being turned).
pub fn focus_brackets(p: &egui::Painter, r: Rect) {
    let s = Stroke::new(1.0, crate::theme::g(200));
    let l = 5.0;
    for (c, dx, dy) in [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.left_bottom(), 1.0, -1.0), (r.right_bottom(), -1.0, -1.0)] {
        p.line_segment([c, c + vec2(l * dx, 0.0)], s);
        p.line_segment([c, c + vec2(0.0, l * dy)], s);
    }
}

/// A rotary knob on a 0..1 travel. Drag up/down; double-click resets to `default`.
pub fn knob(ui: &mut Ui, id: egui::Id, norm: &mut f32, default: f32, size: f32, color: Color32, bipolar: bool) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    knob_at(ui, id, rect, norm, default, color, bipolar)
}

pub fn knob_at(ui: &mut Ui, id: egui::Id, rect: Rect, norm: &mut f32, default: f32, color: Color32, bipolar: bool) -> Response {
    let mut resp = ui.interact(rect, id, Sense::CLICK | Sense::DRAG);
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let d = -resp.drag_delta().y / if fine { 600.0 } else { 150.0 };
        if d != 0.0 {
            *norm = (*norm + d).clamp(0.0, 1.0);
            resp.mark_changed();
        }
    }
    if resp.double_clicked() {
        *norm = default;
        resp.mark_changed();
    }
    let p = ui.painter();
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5 - 2.0;
    let a0 = std::f32::consts::PI * 0.75;
    let sweep = std::f32::consts::PI * 1.5;
    let pt = |a: f32, rr: f32| pos2(c.x + a.cos() * rr, c.y + a.sin() * rr);
    let arc = |from: f32, to: f32, rr: f32| -> Vec<Pos2> {
        let steps = 24;
        (0..=steps).map(|i| pt(from + (to - from) * i as f32 / steps as f32, rr)).collect()
    };
    p.add(Shape::line(arc(a0, a0 + sweep, r), Stroke::new(2.5, crate::theme::g(17))));
    let start = if bipolar { a0 + sweep * 0.5 } else { a0 };
    let end = a0 + sweep * *norm;
    if (end - start).abs() > 0.01 {
        p.add(Shape::line(arc(start.min(end), start.max(end), r), Stroke::new(2.5, color)));
    }
    p.line_segment([pt(end, r * 0.25), pt(end, r)], Stroke::new(1.6, if resp.hovered() { crate::theme::g(255) } else { TEXT() }));
    resp
}

/// A mixer pan control drawn by CraftLibs (craft-audio's `ui::controls::PanKnob`: its small dial,
/// relative drag, double-click back to the centre and screen-reader value) in
/// `rect`. `pan` is -1..1; the knob shows it on the 50L..50R scale `fmt_pan` writes. Returns the
/// dial's response, marked changed when `pan` moved; a value within 1 of the centre snaps to it.
pub fn craft_pan(ui: &mut Ui, id: egui::Id, rect: Rect, label: &str, pan: &mut f32) -> Response {
    use craft_audio::ui::controls::PanKnob;
    use craft_ui::contract::Bind;
    let before = *pan;
    let mut value = f64::from((before * 50.0).clamp(-50.0, 50.0));
    let mut resp = ui
        .scope_builder(egui::UiBuilder::new().max_rect(rect).id_salt(id), |ui| {
            ui.set_min_size(rect.size());
            // (CraftLibs' small dial - the one made for a mixer's pan knobs, 28 points at the compact
            // sizes - and its small control size for the captions: a mixer strip's column is
            // narrow, and the standard dial ran into the buttons under it)
            craft_ui_contract::runtime::env::with_env(
                ui,
                |o| {
                    o.size = Some(craft_theme::ControlSize::Sm);
                    o.values.set(craft_ui::value_drag::DialSize::Small);
                },
                // (no L and R captions: with them the row needs about 48 points and a strip's
                // column has 40 before the fader - the dial's arc, the centre mark and the hint tell
                // the side)
                |ui| PanKnob::new(label.to_owned(), Bind::bound(&mut value)).range(-50.0..=50.0).captions((String::new().into(), String::new().into())).value_field(false).show(ui).edit.response,
            )
        })
        .inner;
    let mut nv = (value as f32 / 50.0).clamp(-1.0, 1.0);
    if nv.is_finite() && (nv - before).abs() > 1e-6 {
        if (nv * 50.0).abs() < 1.0 {
            nv = 0.0;
        }
        *pan = nv;
        resp.mark_changed();
    }
    resp
}

/// The meter scale: (dB, height 0..1). Spread like the original's mixer scale, where 0, 12, 24,
/// 36, 48 and 60 sit almost evenly apart (measured from the person's picture of its mixer),
/// with +6 dB at the top and silence (-70) at the bottom. The one table for the meters, their
/// marks and the fader (CraftLibs' slider takes it as its `SliderScale::Table`).
static METER_SCALE: [(f64, f64); 8] = [(-70.0, 0.0), (-60.0, 0.03), (-48.0, 0.152), (-36.0, 0.305), (-24.0, 0.509), (-12.0, 0.711), (0.0, 0.93), (6.0, 1.0)];

/// Height (0..1) of a level in dB on the mixer's meter and fader.
pub fn meter_t(db: f32) -> f32 {
    let db = db as f64;
    if db.is_nan() || db <= -70.0 {
        return 0.0;
    }
    for w in METER_SCALE.windows(2) {
        let ((d0, t0), (d1, t1)) = (w[0], w[1]);
        if db <= d1 {
            return (t0 + (db - d0) / (d1 - d0) * (t1 - t0)) as f32;
        }
    }
    1.0
}

/// The level in dB at height `t` (0..1) on the meter and fader.
pub fn meter_db(t: f32) -> f32 {
    let t = t as f64;
    if t.is_nan() || t <= 0.0005 {
        return -70.0;
    }
    for w in METER_SCALE.windows(2) {
        let ((d0, t0), (d1, t1)) = (w[0], w[1]);
        if t <= t1 {
            return (d0 + (t - t0) / (t1 - t0) * (d1 - d0)) as f32;
        }
    }
    6.0
}

/// Where a fader's meter starts, from the fader's left edge (points).
pub const METER_LEFT: f32 = 13.0;

/// Two meter columns of the same whole-pixel width with a one-pixel gap, inside `r`.
pub fn stereo_columns(ppp: f32, r: Rect) -> [Rect; 2] {
    let snap = |x: f32| (x * ppp).round() / ppp;
    let left = snap(r.left());
    let total = ((r.right() - left) * ppp).round().max(3.0);
    let bar = ((total - 1.0) / 2.0).floor().max(1.0) / ppp;
    let gap = 1.0 / ppp;
    [Rect::from_min_max(pos2(left, r.top()), pos2(left + bar, r.bottom())), Rect::from_min_max(pos2(left + bar + gap, r.top()), pos2(left + bar * 2.0 + gap, r.bottom()))]
}

/// The range the CraftLibs meter bars are given (see `craft_meter_value`).
const CRAFT_METER_LO: f32 = -70.0;
const CRAFT_METER_HI: f32 = 6.0;

/// A level as the value a CraftLibs meter bar is given: its place on AbleCraft's bent meter
/// scale (`meter_t`), stretched straight over `CRAFT_METER_LO..=CRAFT_METER_HI`.
pub fn craft_meter_value(db: f32) -> f32 {
    CRAFT_METER_LO + meter_t(db) * (CRAFT_METER_HI - CRAFT_METER_LO)
}

/// One meter column drawn by CraftLibs (craft-audio's `LevelMeter`) in `col`: filled to
/// `level_db` in CraftLibs' good, warning and bad tones (warning from -12 dB, bad from 0 dB), with
/// CraftLibs' peak line at `peak_db`. CraftLibs' bar is straight in dB, AbleCraft's meter scale
/// is bent (`meter_t`, shared with the fader and the dB marks), so every level goes in as its
/// place on AbleCraft's scale, stretched over -70..+6: the bar, the fader and the marks still line
/// up.
pub fn craft_meter(ui: &mut Ui, id: egui::Id, col: Rect, label: &str, level_db: f32, peak_db: Option<f32>) {
    use craft_audio::ui::meter::{LevelMeter, MeterZones};
    use craft_ui::contract::Show as _;
    let on_scale = craft_meter_value;
    let mut m = LevelMeter::new(label.to_owned(), on_scale(level_db)).range(CRAFT_METER_LO..=CRAFT_METER_HI).zones(MeterZones::new(on_scale(-12.0), on_scale(0.0))).peak_danger(on_scale(-0.5));
    // (no peak line in silence: CraftLibs draws one at the floor, a stray mark under every meter)
    if let Some(p) = peak_db.filter(|p| *p > CRAFT_METER_LO) {
        m = m.peak(on_scale(p));
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(col).id_salt(id), |ui| {
        ui.set_min_size(col.size());
        m.show(ui);
    });
}

/// Vertical volume fader in dB (-70..+6) with a stereo meter beside it.
pub fn fader(ui: &mut Ui, id: egui::Id, rect: Rect, db: &mut f32, meter: [f32; 2]) -> Response {
    fader_levels(ui, id, rect, db, meter, None)
}

/// `fader` with the meter showing both levels: the RMS (the average loudness, `rms`) as the bar
/// and the peak (the loudest sample) as CraftLibs' peak line.
///
/// The fader is CraftLibs' (craft-audio's `ui::controls::Fader`: its track, cap, keyboard steps,
/// double-click back to 0 dB and screen-reader value) on AbleCraft's meter scale
/// (`METER_SCALE` as its `SliderScale::Table`), so the cap, the meter bars and the dB marks line up.
pub fn fader_levels(ui: &mut Ui, id: egui::Id, rect: Rect, db: &mut f32, meter: [f32; 2], rms: Option<[f32; 2]>) -> Response {
    use craft_audio::ui::controls::Fader;
    use craft_ui::contract::Bind;
    use craft_ui::value_drag::SliderScale;
    let to_t = meter_t;
    let track = Rect::from_min_max(pos2(rect.left() + 2.0, rect.top() + 4.0), pos2(rect.left() + 10.0, rect.bottom() - 4.0));
    // (CraftLibs' slider keeps its cap's centre half a cap from each end - the cap is a control's
    // height long - so the fader stands that much past the meter at both ends: its travel is then
    // exactly the meter's height, and the cap lines up with the bars and the dB marks)
    let half_cap = craft_ui_contract::style::StyleCx::with_root(ui.ctx(), |cx| cx.control().height) / 2.0;
    let frect = Rect::from_min_max(pos2(rect.left(), track.top() - half_cap), pos2(rect.left() + METER_LEFT - 1.0, track.bottom() + half_cap));
    let before = *db;
    let mut value = f64::from(before.clamp(-70.0, 6.0));
    let mut resp = ui
        .scope_builder(egui::UiBuilder::new().max_rect(frect).id_salt(id), |ui| {
            ui.set_min_size(frect.size());
            Fader::new("Volume", Bind::bound(&mut value), -70.0..=6.0).scale(SliderScale::Table(&METER_SCALE)).floor_text("-∞".into()).reset(0.0).show(ui).response
        })
        .inner;
    // (a fader squeezed to nothing has no travel: CraftLibs' slider moves nothing then - AbleCraft's
    // own divided by zero and jumped to +6 dB, #80; `a_fader_with_no_travel_stays_put`)
    let nv = value as f32;
    if nv.is_finite() && (nv - before.clamp(-70.0, 6.0)).abs() > 1e-6 {
        *db = nv.clamp(-70.0, 6.0);
        resp.mark_changed();
    }
    // meter: two CraftLibs meter bars of the same whole-pixel width (2.5 points each landed as 3
    // and 2 pixels); with the RMS known, the bar is the RMS and the peak is CraftLibs' peak line
    let mrect = Rect::from_min_max(pos2(rect.left() + METER_LEFT, track.top()), pos2(rect.right() - 2.0, track.bottom()));
    for (k, (col, m)) in stereo_columns(ui.ctx().pixels_per_point(), mrect).into_iter().zip(meter).enumerate() {
        let pk_db = soundcraft_dsp::gain_to_db(m).max(-70.0);
        let (mid, label) = (id.with(("meter", k)), if k == 0 { "Level, left" } else { "Level, right" });
        match rms {
            Some(r) => craft_meter(ui, mid, col, label, soundcraft_dsp::gain_to_db(r[k].min(m)).max(-70.0), Some(pk_db)),
            None => craft_meter(ui, mid, col, label, pk_db, None),
        }
    }
    // 0 dB mark across the meter
    let y0 = track.bottom() - to_t(0.0) * track.height();
    ui.painter().line_segment([pos2(mrect.left(), y0), pos2(mrect.right(), y0)], Stroke::new(1.0, crate::theme::g(90)));
    resp
}

/// Small square toggle with a label, as on the mixer strips.
/// Drag across toggles of one `kind` (fold buttons, track on/off...): a press flips the toggle
/// under it, and every toggle of the kind the held mouse then passes over is set the same way -
/// so a sweep folds (or opens, or switches off) a row of tracks. Returns the state this toggle
/// should take now, or None to leave it. Call it in place of `resp.clicked()`.
pub fn paint_toggle(ui: &Ui, resp: &Response, kind: &'static str, on: bool) -> Option<bool> {
    let key = egui::Id::new(("paint_toggle", kind));
    let (pressed, down, at) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.interact_pos()));
    if !down && !pressed {
        // (the sweep ends with the button)
        ui.ctx().data_mut(|d| d.remove::<bool>(key));
        return None;
    }
    if pressed && resp.is_pointer_button_down_on() {
        ui.ctx().data_mut(|d| d.insert_temp(key, !on));
        return Some(!on);
    }
    let want = ui.ctx().data(|d| d.get_temp::<bool>(key))?;
    (at.is_some_and(|p| resp.rect.contains(p)) && want != on).then_some(want)
}

pub fn toggle_box(ui: &mut Ui, id: egui::Id, rect: Rect, on: bool, label: &str, on_color: Color32) -> Response {
    let resp = ui.interact(rect, id, Sense::CLICK);
    let p = ui.painter();
    let fill = if on { on_color } else if resp.hovered() { PANEL3() } else { PANEL2() };
    p.rect_filled(rect, crate::theme::rr(2.0), fill);
    p.rect_stroke(rect, crate::theme::rr(2.0), Stroke::new(1.0, LINE()), StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, label, small(), if on { crate::theme::btn_text(on_color) } else { crate::theme::ink(TEXT(), fill) });
    resp
}

pub fn play_triangle(p: &egui::Painter, c: Pos2, s: f32, col: Color32) {
    p.add(Shape::convex_polygon(vec![pos2(c.x - s * 0.45, c.y - s * 0.55), pos2(c.x + s * 0.55, c.y), pos2(c.x - s * 0.45, c.y + s * 0.55)], col, Stroke::NONE));
}

/// A small right-pointing chooser arrow, like the original's drop-down arrows.
pub fn arrow_right(p: &egui::Painter, c: Pos2, col: Color32) {
    p.add(Shape::convex_polygon(vec![pos2(c.x - 3.0, c.y - 3.0), pos2(c.x + 3.0, c.y), pos2(c.x - 3.0, c.y + 3.0)], col, Stroke::NONE));
}

pub fn stop_square(p: &egui::Painter, c: Pos2, s: f32, col: Color32) {
    p.rect_filled(Rect::from_center_size(c, Vec2::splat(s)), 0.0, col);
}

pub fn note_name(p: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", N[(p % 12) as usize], p as i32 / 12 - 2)
}

pub fn is_black(p: u8) -> bool {
    matches!(p % 12, 1 | 3 | 6 | 8 | 10)
}

/// The vertical movement of a drag on a number field, made endless like the original's: while
/// dragging, the pointer is hidden and held where the drag began, and the mouse's own movement
/// keeps counting past the edge of the screen. (Where the system gives no raw mouse movement,
/// the pointer's movement is used and the pointer shows.)
pub fn endless_drag_dy(ui: &egui::Ui, resp: &Response, id: egui::Id) -> f32 {
    let grab_key = id.with("endless_grab");
    let raw_key = id.with("endless_raw");
    if resp.drag_started()
        && let Some(p) = resp.interact_pointer_pos() {
            ui.ctx().data_mut(|d| d.insert_temp(grab_key, p));
        }
    let mut dy = 0.0;
    if resp.dragged() {
        let raw: Vec<f32> = ui.input(|i| i.raw.events.iter().filter_map(|e| if let egui::Event::MouseMoved(d) = e { Some(d.y) } else { None }).collect());
        if !raw.is_empty() {
            ui.ctx().data_mut(|d| d.insert_temp(raw_key, true));
        }
        let raw_on: bool = ui.ctx().data(|d| d.get_temp(raw_key).unwrap_or(false));
        if raw_on {
            dy = raw.iter().sum();
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            if let Some(g) = ui.ctx().data(|d| d.get_temp::<egui::Pos2>(grab_key)) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::CursorPosition(g));
            }
        } else {
            dy = resp.drag_delta().y;
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
    }
    if resp.drag_stopped() {
        ui.ctx().data_mut(|d| {
            d.remove::<egui::Pos2>(grab_key);
            d.remove::<bool>(raw_key);
        });
    }
    dy
}

/// How much further a drag of `dy` reaches: 1 for slow movement, up to 9 for quick flicks.
pub fn drag_speed(dy: f32) -> f32 {
    1.0 + (dy.abs() * 0.4).min(8.0)
}

pub fn fmt_db(db: f32) -> String {
    if db <= -69.9 { "-inf".into() } else { format!("{db:.1}") }
}

pub fn fmt_pan(p: f32) -> String {
    let v = (p * 50.0).round() as i32;
    if v == 0 { "C".into() } else if v < 0 { format!("{}L", -v) } else { format!("{v}R") }
}

/// A beat position (or length) as whole (bars, beats, sixteenths), counted from 0, in a bar of
/// `bar_len` beats. Counted in whole MIDI ticks (craft-midi's 960 a beat), the position rounded
/// to the nearest one first: a position worked out in floating point that lands a hair under a
/// line (3.9999999 beats after tempo maths) reads as the line ("2.1.1"), not one step early
/// ("1.4.4"), as it did when the three displays floored the beats themselves.
pub fn bbs_parts(beat: f64, bar_len: f64) -> (i64, i64, i64) {
    const PPQ: i64 = craft_midi::PPQ as i64;
    let t = if beat.is_finite() { (beat.max(0.0) * PPQ as f64).round() as i64 } else { 0 };
    let bar_t = if bar_len.is_finite() { ((bar_len * PPQ as f64).round() as i64).max(1) } else { 4 * PPQ };
    let in_bar = t % bar_t;
    (t / bar_t, in_bar / PPQ, (in_bar % PPQ) / (PPQ / 4))
}

/// "bar. beat. sixteenth" from a beat position.
pub fn fmt_pos(beat: f64, bar_len: f64) -> String {
    let (bar, bt, six) = bbs_parts(beat, bar_len);
    format!("{}. {}. {}", bar + 1, bt + 1, six + 1)
}

#[cfg(test)]
mod bbs_tests {
    use super::*;

    /// Positions just under a line read as the line; ordinary ones as before; odd bar lengths
    /// (7/8: 3.5 beats) count the short last beat.
    #[test]
    fn positions_read_exactly_at_the_edges() {
        assert_eq!(bbs_parts(0.0, 4.0), (0, 0, 0));
        assert_eq!(bbs_parts(33.5, 4.0), (8, 1, 2));
        assert_eq!(bbs_parts(3.999_999_9, 4.0), (1, 0, 0), "a hair under bar 2");
        assert_eq!(bbs_parts(0.1 + 0.2 + 0.45, 4.0), (0, 0, 3), "0.75 by sums");
        assert_eq!(bbs_parts(3.4, 3.5), (0, 3, 1));
        assert_eq!(bbs_parts(3.5, 3.5), (1, 0, 0));
        assert_eq!(bbs_parts(-2.0, 4.0), (0, 0, 0));
        assert_eq!(bbs_parts(f64::NAN, 4.0), (0, 0, 0));
        assert_eq!(fmt_pos(3.999_999_9, 4.0), "2. 1. 1");
        assert_eq!(crate::controlbar::bbs_text(7.999_999_99, 4.0, true), "2.0.0");
    }
}

/// AbleCraft's logo in `r` (a square): an orange rounded tile with a dark start bar and a play
/// triangle - the same shapes as the app icon (drawn by `shots/make_icon.py`), crisp at any size.
pub fn draw_logo(p: &egui::Painter, r: Rect) {
    let side = r.width().min(r.height());
    let t = Rect::from_center_size(r.center(), egui::vec2(side, side));
    let u = |x: f32, y: f32| egui::pos2(t.left() + x * side, t.top() + y * side);
    let orange = Color32::from_rgb(255, 173, 86);
    let dark = Color32::from_rgb(34, 26, 16);
    p.rect_filled(t, egui::CornerRadius::same((0.22 * side).round() as u8), orange);
    p.rect_filled(Rect::from_min_max(u(0.25, 0.27), u(0.34, 0.73)), egui::CornerRadius::same((0.03 * side).round().max(1.0) as u8), dark);
    p.add(egui::Shape::convex_polygon(vec![u(0.42, 0.27), u(0.42, 0.73), u(0.78, 0.50)], dark, Stroke::NONE));
}

#[cfg(test)]
mod middle_tests {
    use super::*;

    /// A middle-button drag never reaches the widgets (no clip, knob or divider moves with it),
    /// and the pan sees how far the pointer went while it was down.
    #[test]
    fn a_middle_drag_pans_and_stays_away_from_widgets() {
        let ev = |e: egui::Event| egui::RawInput { events: vec![e], ..Default::default() };
        let button = |pressed, x: f32| egui::Event::PointerButton { pos: pos2(x, 10.0), button: egui::PointerButton::Middle, pressed, modifiers: Default::default() };
        let mut press = ev(button(true, 100.0));
        take_middle_button(&mut press);
        assert!(press.events.is_empty(), "the press is taken out");
        assert_eq!(middle_origin(), Some(pos2(100.0, 10.0)));
        let mut moved = ev(egui::Event::PointerMoved(pos2(60.0, 30.0)));
        take_middle_button(&mut moved);
        assert_eq!(moved.events.len(), 1, "moves still reach egui");
        let d = MIDDLE.lock().ok().and_then(|g| g.as_ref().map(|m| m.delta)).unwrap_or_default();
        assert!(d.x < 0.0 && d.y > 0.0, "{d:?}");
        let mut release = ev(button(false, 60.0));
        take_middle_button(&mut release);
        assert!(release.events.is_empty() && middle_origin().is_none());
    }
}

#[cfg(test)]
mod meter_tests {
    use super::*;

    /// The two halves of a meter are the same whole-pixel width at any screen scale (2.5-point
    /// halves showed as 3 and 2 pixels), and the CraftLibs bars fill to where AbleCraft's meter
    /// scale puts each level - so they line up with the fader and its dB marks - with the warning
    /// zone below the bad one and both inside the bar.
    #[test]
    fn meter_halves_match_and_the_craft_bars_follow_the_fader_scale() {
        for ppp in [1.0f32, 1.25, 1.5, 2.0] {
            for left in [100.0f32, 100.3, 100.5, 100.8] {
                let [a, b] = stereo_columns(ppp, Rect::from_min_max(pos2(left, 0.0), pos2(left + 7.0, 50.0)));
                assert!((a.width() * ppp - b.width() * ppp).abs() < 1e-3, "{ppp} {left}");
                assert!(b.left() > a.right(), "a gap between them");
                assert!(((a.left() * ppp).fract()).abs() < 1e-3 || ((a.left() * ppp).fract() - 1.0).abs() < 1e-3);
            }
        }
        let share = |db: f32| (craft_meter_value(db) - CRAFT_METER_LO) / (CRAFT_METER_HI - CRAFT_METER_LO);
        for db in [-70.0f32, -48.0, -24.0, -12.0, -6.0, -1.0, 0.0, 3.0, 6.0] {
            assert!((share(db) - meter_t(db)).abs() < 1e-4, "{db} dB lands where the fader scale puts it");
        }
        assert!(craft_meter_value(-12.0) < craft_meter_value(0.0), "warning below bad");
        assert!(craft_meter_value(-12.0) > CRAFT_METER_LO && craft_meter_value(0.0) < CRAFT_METER_HI, "both zones inside the bar");
    }
}

/// A fader squeezed so short it has no travel: pressing and dragging it moves nothing (it
/// divided by zero and jumped to +6 dB) (#80).
#[cfg(test)]
mod short_fader_tests {
    use super::*;

    #[test]
    fn a_fader_with_no_travel_stays_put() {
        let mut h = crate::testui::Harness::new(200.0, 200.0);
        // (the CraftLibs runtime the fader runs on, as the window has it)
        crate::craftui::install(&h.ctx);
        let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(30.0, 8.0));
        let mut db = -10.0f32;
        let mut view = |ui: &mut egui::Ui| {
            let _ = fader(ui, egui::Id::new("short"), rect, &mut db, [0.0, 0.0]);
        };
        let at = rect.center();
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let mut events = vec![vec![egui::Event::PointerMoved(at)], vec![button(at, true)]];
        events.extend((1..=6).map(|k| vec![egui::Event::PointerMoved(at - vec2(0.0, k as f32 * 3.0))]));
        events.push(vec![button(at - vec2(0.0, 18.0), false)]);
        for e in events {
            crate::craftui::root_input(&h.ctx);
            h.frame(e, &mut view);
        }
        drop(view);
        assert_eq!(db, -10.0, "the level stays");
    }

    /// The mixer's fader is CraftLibs' (craft-audio's `Fader`): grabbing its cap where the level
    /// sits on the meter scale and dragging up raises the level, dragging down lowers it, and it
    /// stays inside -70..+6 dB.
    #[test]
    fn the_craft_fader_follows_a_drag_on_the_meter_scale() {
        let mut h = crate::testui::Harness::new(200.0, 320.0);
        // (the CraftLibs runtime, as the window has it: installed once, its root values set
        // before every pass)
        crate::craftui::install(&h.ctx);
        let rect = Rect::from_min_size(pos2(20.0, 40.0), vec2(30.0, 220.0));
        let track = Rect::from_min_max(pos2(rect.left() + 2.0, rect.top() + 4.0), pos2(rect.left() + 10.0, rect.bottom() - 4.0));
        let mut db = -10.0f32;
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let mut drag = |db: &mut f32, dy: f32| {
            // (the cap, where the level sits on the meter scale)
            let at = pos2(rect.left() + (METER_LEFT - 1.0) / 2.0, track.bottom() - meter_t(*db) * track.height());
            let mut view = |ui: &mut egui::Ui| {
                let _ = fader(ui, egui::Id::new("full"), rect, db, [0.0, 0.0]);
            };
            let mut events = vec![vec![egui::Event::PointerMoved(at)], vec![button(at, true)]];
            events.extend((1..=8).map(|k| vec![egui::Event::PointerMoved(at + vec2(0.0, dy * k as f32 / 8.0))]));
            events.push(vec![button(at + vec2(0.0, dy), false)]);
            events.push(vec![]);
            for e in events {
                crate::craftui::root_input(&h.ctx);
                h.frame(e, &mut view);
            }
        };
        drag(&mut db, -40.0);
        let up = db;
        assert!(up > -10.0 && up <= 6.0, "dragged up: {up} dB");
        drag(&mut db, 80.0);
        assert!(db < up && db >= -70.0, "dragged down: {db} dB");
    }

    /// The mixer's pan knob is CraftLibs' (craft-audio's `PanKnob`): a drag on it moves the pan
    /// one way and back the other, and it stays inside -1..1.
    #[test]
    fn the_craft_pan_knob_follows_a_drag() {
        let mut h = crate::testui::Harness::new(200.0, 200.0);
        crate::craftui::install(&h.ctx);
        let rect = Rect::from_center_size(pos2(100.0, 100.0), vec2(30.0, 30.0));
        let mut pan = 0.0f32;
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let mut drag = |pan: &mut f32, dy: f32| {
            let at = rect.center();
            let mut view = |ui: &mut egui::Ui| {
                let _ = craft_pan(ui, egui::Id::new("pan"), rect, "Track Pan", pan);
            };
            let mut events = vec![vec![egui::Event::PointerMoved(at)], vec![button(at, true)]];
            events.extend((1..=8).map(|k| vec![egui::Event::PointerMoved(at + vec2(0.0, dy * k as f32 / 8.0))]));
            events.push(vec![button(at + vec2(0.0, dy), false)]);
            events.push(vec![]);
            for e in events {
                crate::craftui::root_input(&h.ctx);
                h.frame(e, &mut view);
            }
        };
        drag(&mut pan, -40.0);
        let first = pan;
        assert!(first != 0.0 && first.abs() <= 1.0, "dragged one way: {first}");
        drag(&mut pan, 80.0);
        assert!((pan - first).signum() == -first.signum() && pan.abs() <= 1.0, "dragged back the other way: {first} then {pan}");
    }
}
