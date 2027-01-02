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
#[derive(Clone, Default)]
struct Middle {
    down: bool,
    origin: Pos2,
    last: Option<Pos2>,
    /// How far the pointer moved with the button down in this frame's input.
    delta: Vec2,
}

/// One state per window (viewport): the Console and the Second Window are drawn in the same
/// frame as the main window, and with one state for all, their pass zeroed the main window's
/// pan and their pointer overwrote its own - the view barely moved or jumped (#685). Kept in the
/// interface's own memory: in one for the whole program, a pan in one test's window moved the
/// notes under the pointer in another's (#1321).
fn middle_of<R>(ctx: &egui::Context, viewport: egui::ViewportId, f: impl FnOnce(&mut Middle) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default(egui::Id::new(("middle button", viewport)))))
}

/// Takes the middle button's presses and releases out of this frame's input (called from the
/// input hook, before egui reads it), keeping where the drag began and how far it moved - for
/// the window this input is for.
fn take_middle_button(ctx: &egui::Context, raw: &mut egui::RawInput) {
    let viewport = raw.viewport_id;
    middle_of(ctx, viewport, |m| take_middle_events(m, raw));
}

fn take_middle_events(m: &mut Middle, raw: &mut egui::RawInput) {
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
    let d = middle_of(ui.ctx(), ui.ctx().viewport_id(), |m| (m.down && r.contains(m.origin)).then_some(m.delta))?;
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    if d != Vec2::ZERO {
        ui.ctx().request_repaint();
    }
    Some(d)
}

/// How far a row of columns in `area` is to move left on this frame: the wheel sideways, or up and
/// down with Shift, over it, and a middle-button drag begun in it. (A wheel turned with Shift comes as a
/// sideways one, by the keys its scroll began with. The Shift held now, asked beside that, turned a
/// trackpad's scroll sideways while it coasted - #1731.)
pub fn sideways(ui: &Ui, area: Rect) -> f32 {
    let over = ui.rect_contains_pointer(area);
    let wheel = if over { ui.input(|i| i.smooth_scroll_delta.x) } else { 0.0 };
    wheel + middle_drag(ui, area).map_or(0.0, |d| d.x)
}

/// The egui plugin that runs `take_middle_button` on every pass's input.
pub struct MiddlePan;

impl egui::Plugin for MiddlePan {
    fn debug_name(&self) -> &'static str {
        "ablecraft middle-button pan"
    }
    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        take_middle_button(ctx, input);
    }
}

/// Where the middle-button drag under way in the window `ctx` is drawing began.
pub fn middle_origin(ctx: &egui::Context) -> Option<Pos2> {
    middle_of(ctx, ctx.viewport_id(), |m| m.down.then_some(m.origin))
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

/// Where a handle drawn at `at` goes while `resp` drags it: as far from the pointer as where it was
/// grabbed was from its middle. Put under the pointer, it jumped as the drag began (#1846).
pub fn handle_drag(ui: &Ui, resp: &egui::Response, at: Pos2) -> Option<Pos2> {
    let id = resp.id.with("grabbed");
    if resp.drag_started()
        && let Some(p) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos())
    {
        ui.ctx().data_mut(|m| m.insert_temp(id, p - at));
    }
    let off = ui.ctx().data(|m| m.get_temp::<egui::Vec2>(id)).unwrap_or_default();
    resp.interact_pointer_pos().filter(|_| resp.dragged()).map(|p| p - off)
}

/// The whole notches the wheel has turned over `area` this frame, up counted above 0: from the wheel's
/// own events (a line is a notch, 40 points of a touchpad one, a page four), the rest carried to the
/// next frame under `id`. The smoothed scroll spreads a notch over several frames, under the threshold
/// it was held to in each (#929); counted as a notch an event, a short swipe raced to the end (#1645).
pub fn wheel_notches(ui: &Ui, id: egui::Id, area: Rect) -> i32 {
    // (a menu or a window lying over it takes the wheel itself - #1297)
    if !ui.rect_contains_pointer(area) {
        return 0;
    }
    let turned: f32 = ui.input(|i| {
        i.events.iter().map(|e| match e {
            egui::Event::MouseWheel { unit, delta, .. } => match unit {
                egui::MouseWheelUnit::Point => delta.y / 40.0,
                egui::MouseWheelUnit::Line => delta.y,
                egui::MouseWheelUnit::Page => delta.y * 4.0,
            },
            _ => 0.0,
        }).sum()
    });
    let sum = ui.ctx().data(|m| m.get_temp::<f32>(id)).unwrap_or(0.0) + turned;
    // (20 steps of 6 points are three notches, not a hair under)
    let whole = (sum + sum.signum() * 1e-3).trunc();
    ui.ctx().data_mut(|m| m.insert_temp(id, sum - whole));
    whole as i32
}

/// A list longer than its space (a rack's chains, a sampler's zones): the item it starts at,
/// kept under `id`. The wheel over `area` scrolls it a row a notch, a newly selected item
/// (`sel`) is brought into view, and it never scrolls past its end (#790).
pub fn list_first(ui: &Ui, id: egui::Id, area: Rect, total: usize, shown: usize, sel: Option<usize>) -> usize {
    let (mut first, last_sel): (usize, Option<usize>) = ui.ctx().data(|d| d.get_temp(id)).unwrap_or((0, None));
    let shown = shown.max(1);
    if total > shown {
        first = first.saturating_add_signed(-wheel_notches(ui, id.with("wheel"), area) as isize).min(total - shown);
        if let Some(s) = sel.filter(|s| last_sel != Some(*s)) {
            if s < first {
                first = s;
            } else if s >= first + shown {
                first = s + 1 - shown;
            }
        }
    }
    first = first.min(total.saturating_sub(shown));
    ui.ctx().data_mut(|d| d.insert_temp(id, (first, sel)));
    first
}

/// A row of items `widths` wide, 3 points apart, along `r`: which are shown, and where. When they
/// don't all fit, arrows at the row's end scroll it, and `sel` (the picked item) is brought into
/// view when it changes: items past the edge were left out with no way to reach them (#790,
/// #1288, #1290). The arrows are `id.with("left")` and `id.with("right")`.
pub fn list_row(ui: &Ui, id: egui::Id, r: Rect, widths: &[f32], sel: Option<usize>) -> Vec<(usize, Rect)> {
    let n = widths.len();
    let all_fit = widths.iter().map(|w| w + 3.0).sum::<f32>() - 3.0 <= r.width();
    let end = if all_fit { r.right() } else { r.right() - 38.0 };
    // (the items shown starting with `f`: one at least)
    let from = |f: usize| {
        let mut x = r.left();
        let mut out: Vec<(usize, Rect)> = vec![];
        for (k, &w) in widths.iter().enumerate().skip(f) {
            if x + w > end && k > f {
                break;
            }
            out.push((k, Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height()))));
            x += w + 3.0;
        }
        out
    };
    let (mut first, last_sel): (usize, Option<usize>) = ui.ctx().data(|d| d.get_temp(id)).unwrap_or((0, None));
    first = if all_fit { 0 } else { first.min(n - 1) };
    if let Some(s) = sel.filter(|s| !all_fit && *s < n && last_sel != Some(*s)) {
        first = first.min(s);
        while s >= first + from(first).len() {
            first += 1;
        }
    }
    // (never scrolled further than the last items filling the row)
    while first > 0 && first - 1 + from(first - 1).len() >= n {
        first -= 1;
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, (first, sel)));
    let shown = from(first);
    if !all_fit {
        let right = Rect::from_min_size(pos2(r.right() - 17.0, r.center().y - 8.0), vec2(17.0, 16.0));
        let left = right.translate(vec2(-19.0, 0.0));
        if list_arrow(ui, left, id.with("left"), 2, first > 0) {
            list_scroll(ui, id, -1);
        }
        if list_arrow(ui, right, id.with("right"), 3, first + shown.len() < n) {
            list_scroll(ui, id, 1);
        }
    }
    shown
}

/// Moves list `id` (see `list_first`) by `by` items; it is kept in range when next drawn.
pub fn list_scroll(ui: &Ui, id: egui::Id, by: i64) {
    ui.ctx().data_mut(|d| {
        let (first, sel): (usize, Option<usize>) = d.get_temp(id).unwrap_or((0, None));
        d.insert_temp(id, ((first as i64 + by).max(0) as usize, sel));
    });
}

/// A small arrow button for a list that doesn't fit (up, down, left or right as `dir`: 0..4),
/// drawn dim when there is nothing more that way; true when clicked while there is.
pub fn list_arrow(ui: &Ui, r: Rect, id: egui::Id, dir: u8, more: bool) -> bool {
    let resp = ui.interact(r, id, if more { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(r, crate::theme::rr(2.0), if more && resp.hovered() { crate::theme::g(70) } else { crate::theme::g(44) });
    let c = r.center();
    let (a, b) = (r.width().min(r.height()) * 0.28, r.width().min(r.height()) * 0.22);
    let pts = match dir {
        0 => vec![pos2(c.x - a, c.y + b), pos2(c.x + a, c.y + b), pos2(c.x, c.y - b)],
        1 => vec![pos2(c.x - a, c.y - b), pos2(c.x + a, c.y - b), pos2(c.x, c.y + b)],
        2 => vec![pos2(c.x + b, c.y - a), pos2(c.x + b, c.y + a), pos2(c.x - b, c.y)],
        _ => vec![pos2(c.x - b, c.y - a), pos2(c.x - b, c.y + a), pos2(c.x + b, c.y)],
    };
    p.add(Shape::convex_polygon(pts, if more { TEXT() } else { crate::theme::g(80) }, Stroke::NONE));
    more && resp.clicked()
}

pub fn small() -> FontId {
    FontId::proportional(11.0)
}
pub fn tiny() -> FontId {
    FontId::proportional(9.5)
}

/// A preview (listen) switch: lit in the theme's accent with a dark headphones icon when on;
/// a dark outlined tile with the headphones crossed out when off, so the two states can't be
/// mistaken for each other.
pub fn preview_toggle(ui: &mut Ui, id: egui::Id, r: Rect, on: bool) -> Response {
    let resp = crate::craftpress::press(ui, id, r, "Preview", crate::craftpress::Kind::Button, Some(on), false);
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

/// A rotary knob at `rect` on a 0..1 travel: drag up or down, double-click to reset to
/// `default`; named `name` (the slider's name a screen reader speaks).
#[allow(clippy::too_many_arguments)]
pub fn knob_at(ui: &mut Ui, id: egui::Id, name: &str, rect: Rect, norm: &mut f32, default: f32, color: Color32, bipolar: bool) -> Response {
    // (the drag is CraftLibs': craft-ui's press and gesture, craft-behavior's ValueDrag - 150 points
    // up for the whole travel, Shift a quarter as far - and a slider's AccessKit node)
    let mut resp = crate::craftdrag::drag_value(ui, id, rect, name, norm, 150.0, 0.25);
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

/// The meter scale: (dB, height 0..1). Spread like the original's mixer scale, where 0, 12, 24,
/// 36, 48 and 60 sit almost evenly apart (measured from the person's picture of its mixer),
/// with +6 dB at the top and silence (-70) at the bottom.
const METER_SCALE: [(f32, f32); 8] = [(-70.0, 0.0), (-60.0, 0.03), (-48.0, 0.152), (-36.0, 0.305), (-24.0, 0.509), (-12.0, 0.711), (0.0, 0.93), (6.0, 1.0)];

/// Height (0..1) of a level in dB on the mixer's meter and fader.
pub fn meter_t(db: f32) -> f32 {
    if db <= -70.0 {
        return 0.0;
    }
    for w in METER_SCALE.windows(2) {
        let ((d0, t0), (d1, t1)) = (w[0], w[1]);
        if db <= d1 {
            return t0 + (db - d0) / (d1 - d0) * (t1 - t0);
        }
    }
    1.0
}

/// The level in dB at height `t` (0..1) on the meter and fader.
pub fn meter_db(t: f32) -> f32 {
    if t <= 0.0005 {
        return -70.0;
    }
    for w in METER_SCALE.windows(2) {
        let ((d0, t0), (d1, t1)) = (w[0], w[1]);
        if t <= t1 {
            return d0 + (t - t0) / (t1 - t0) * (d1 - d0);
        }
    }
    6.0
}

/// Where a fader's meter starts, from the fader's left edge (points).
pub const METER_LEFT: f32 = 13.0;

/// Two meter columns of exactly the same whole-pixel width with a one-pixel gap, the pair
/// centred in `r` (a pixel left over is shared out on both sides, not left on one).
pub fn stereo_columns(ppp: f32, r: Rect) -> [Rect; 2] {
    let snap = |x: f32| (x * ppp).round() / ppp;
    let total = (r.width() * ppp).round().max(3.0);
    let bar_px = ((total - 1.0) / 2.0).floor().max(1.0);
    // (the pair centred on the area's middle, then put on whole pixels once)
    let pair = (2.0 * bar_px + 1.0) / ppp;
    let left = snap(r.center().x - pair / 2.0);
    let (bar, gap) = (bar_px / ppp, 1.0 / ppp);
    [Rect::from_min_max(pos2(left, r.top()), pos2(left + bar, r.bottom())), Rect::from_min_max(pos2(left + bar + gap, r.top()), pos2(left + bar * 2.0 + gap, r.bottom()))]
}

/// The meter's colours by level, bottom up: a deep green in the quiet part, bright green to
/// -18 dB, yellow around -9 dB, orange near 0 dB, red above - so a healthy level shows a yellow
/// top and anything at full scale reads red at a glance.
const METER_COLOURS: [(f32, [u8; 3]); 7] = [(-70.0, [36, 150, 78]), (-30.0, [64, 200, 96]), (-18.0, [118, 226, 92]), (-9.0, [236, 222, 66]), (-3.0, [248, 170, 50]), (0.0, [242, 72, 56]), (6.0, [255, 48, 44])];

/// The meter's colour at `db` (between the stops of `METER_COLOURS`).
pub fn meter_colour(db: f32) -> Color32 {
    let mut prev = METER_COLOURS[0];
    for &(d, c) in &METER_COLOURS {
        if db <= d {
            let k = if d > prev.0 { ((db - prev.0) / (d - prev.0)).clamp(0.0, 1.0) } else { 1.0 };
            let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k).round() as u8;
            return Color32::from_rgb(mix(prev.1[0], c[0]), mix(prev.1[1], c[1]), mix(prev.1[2], c[2]));
        }
        prev = (d, c);
    }
    let c = METER_COLOURS[METER_COLOURS.len() - 1].1;
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The corner radius of a meter bar `w` points wide: round at the ends, as far as the bar allows.
pub fn meter_round(w: f32) -> f32 {
    (w * 0.5).clamp(0.0, 2.0)
}

/// The stops of the meter's gradient for a bar from the floor up to `hi` dB, as craft-ui's `ramp`
/// takes them along a top-to-bottom strip: each colour stop of `METER_COLOURS` below `hi` at its
/// place on the meter scale (0 at the bar's top, at `hi`; 1 at the floor), at `alpha` (255: solid).
pub fn meter_ramp_stops(hi: f32, alpha: u8) -> Vec<(f32, craft_ui::style::DataColor)> {
    let t1 = meter_t(hi).clamp(0.0, 1.0);
    let tint = |db: f32| craft_ui::style::DataColor::new(meter_colour(db).gamma_multiply(alpha as f32 / 255.0));
    // (the place of a level along the strip: its height on the meter scale, top down)
    let at = |db: f32| if t1 > 0.0 { 1.0 - meter_t(db) / t1 } else { 1.0 };
    let mut stops = vec![(0.0, tint(hi))];
    stops.extend(METER_COLOURS.iter().rev().map(|s| s.0).filter(|&d| d < hi && d > -70.0).map(|d| (at(d), tint(d))));
    stops.push((1.0, tint(-70.0)));
    stops
}

/// Fills `col` from the floor up to level `hi` (dB, on the meter scale), each height in its own
/// colour (a gradient through `METER_COLOURS`), at `alpha` (255: solid), with the bottom corners
/// rounded by `round` points as the bar's well is. Drawn by CraftLibs: craft-ui's `ramp`, one
/// gradient strip that keeps inside its rounded outline (before 2026-12-22: AbleCraft's own mesh
/// over a solid rounded cap at the floor).
fn meter_span(p: &egui::Painter, col: Rect, hi: f32, alpha: u8, round: f32) {
    let t1 = meter_t(hi).clamp(0.0, 1.0);
    if t1 <= 0.0 {
        return;
    }
    let top = col.bottom() - t1 * col.height();
    let r = round.round().clamp(0.0, 255.0) as u8;
    let corners = egui::CornerRadius { nw: 0, ne: 0, sw: r, se: r };
    let bar = Rect::from_min_max(pos2(col.left(), top), col.max);
    p.extend(craft_ui::primitives::ramp(bar, corners, &meter_ramp_stops(hi, alpha), craft_behavior::Axis::Y));
}

/// How long a peak-hold line stays before it falls (seconds), how fast it then falls (dB a
/// second), and how long a clip light stays lit (seconds).
pub const PEAK_HOLD_SECS: f64 = 1.5;
pub const PEAK_FALL_DB_PER_SEC: f32 = 24.0;
pub const CLIP_LIGHT_SECS: f64 = 3.0;

/// One side's peak-hold line, one frame on: a louder peak takes it (and restarts the wait); after
/// `PEAK_HOLD_SECS` it falls at `PEAK_FALL_DB_PER_SEC`, never below the current peak.
/// `(hold, since)` is the line's level (dB) and when it was set; `dt` is the time since the last
/// frame.
pub fn peak_hold_step(hold: f32, since: f64, peak: f32, now: f64, dt: f32) -> (f32, f64) {
    if !hold.is_finite() || peak >= hold {
        return (peak, now);
    }
    if now - since < PEAK_HOLD_SECS {
        return (hold, since);
    }
    ((hold - PEAK_FALL_DB_PER_SEC * dt.max(0.0)).max(peak), since)
}

/// What a stereo meter keeps from frame to frame (in egui's memory, by the meter's id).
#[derive(Clone, Copy)]
struct MeterHold {
    hold: [f32; 2],
    since: [f64; 2],
    clip_until: [f64; 2],
    last: f64,
}

/// A stereo level meter in `r`, drawn with `p`: two bars of exactly the same whole-pixel width
/// (`stereo_columns`), each a dark well with faint segment lines every 6 dB; the average level
/// (`rms`, when known) as the solid bar over a dimmer bar up to the peak, each in the meter's
/// gradient (`meter_colour`); a peak-hold line per side (`peak_hold_step`); and, with
/// `clip_lights`, a light above each bar that turns red when that side reaches 0 dB and stays lit
/// for `CLIP_LIGHT_SECS` (it sits in the 4 points above `r`). `peak` and `rms` are gains (1.0 is
/// full scale). On the mixer's meter scale (`meter_t`), so it lines up with the fader and its marks.
///
/// The meter is a CraftLibs component (`craftmeter::StereoMeter`, a meter in the accessibility
/// tree named `name`, painted through craft-ui's content painter), shown in `ui` within `clip`
/// (the caller's painter's clip). Its hold lines and clip lights are timed here, frame to frame,
/// and handed to it as this frame's `MeterFrame`: craft components carry nothing between frames.
#[allow(clippy::too_many_arguments)]
pub fn stereo_meter(ui: &mut Ui, clip: Rect, name: &str, id: egui::Id, r: Rect, peak: [f32; 2], rms: Option<[f32; 2]>, clip_lights: bool) {
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let db = |g: f32| soundcraft_dsp::gain_to_db(g).max(-70.0);
    // (for pictures of the meters: ABLECRAFT_METER_PICTURE=1 feeds every meter moving levels, each
    // its own, so a screenshot shows the bars, the hold lines and a clip light)
    static PICTURE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let (peak, rms) = if *PICTURE.get_or_init(|| std::env::var_os("ABLECRAFT_METER_PICTURE").is_some()) {
        let seed = (id.value() % 997) as f32;
        let level = |k: f32| {
            let d = -16.0 + 13.0 * (seed * 0.37 + k).sin() + 5.0 * (now as f32 * 2.3 + seed + k).sin();
            soundcraft_dsp::db_to_gain(d.min(1.0))
        };
        let pk = [level(0.0), level(0.6)];
        (pk, Some([pk[0] * 0.4, pk[1] * 0.4]))
    } else {
        (peak, rms)
    };
    let mut st = ctx.data(|d| d.get_temp::<MeterHold>(id)).unwrap_or(MeterHold { hold: [-70.0; 2], since: [now; 2], clip_until: [0.0; 2], last: now });
    let dt = (now - st.last).clamp(0.0, 0.5) as f32;
    st.last = now;
    let mut busy = false;
    let mut frame = MeterFrame { r, peak_db: [-70.0; 2], body_db: None, hold_db: [-70.0; 2], lights: clip_lights.then_some([false; 2]) };
    let mut body = [-70.0f32; 2];
    for k in 0..2 {
        let pk = db(peak[k]);
        frame.peak_db[k] = pk;
        if let Some(rm) = rms {
            body[k] = db(rm[k].min(peak[k]));
        }
        // the peak-hold line
        let (h, s) = peak_hold_step(st.hold[k], st.since[k], pk, now, dt);
        (st.hold[k], st.since[k]) = (h, s);
        frame.hold_db[k] = h;
        busy |= h > -60.0;
        // the clip light
        if pk >= 0.0 {
            st.clip_until[k] = now + CLIP_LIGHT_SECS;
        }
        if let Some(lights) = frame.lights.as_mut() {
            lights[k] = st.clip_until[k] > now;
            busy |= lights[k];
        }
    }
    if rms.is_some() {
        frame.body_db = Some(body);
    }
    ctx.data_mut(|d| d.insert_temp(id, st));
    crate::craftmeter::show(ui, id, clip, name, frame);
    // (a hold line falling or a clip light waiting to go out needs the next frames drawn)
    if busy {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

/// What a stereo meter shows this frame (levels in dB on the meter scale, -70 for silence): the
/// meter's place `r`, each side's peak, its average level when known (`body_db`, the solid bar
/// over the dimmer peak bar), its peak-hold line, and its clip light when the meter has them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeterFrame {
    pub r: Rect,
    pub peak_db: [f32; 2],
    pub body_db: Option<[f32; 2]>,
    pub hold_db: [f32; 2],
    pub lights: Option<[bool; 2]>,
}

impl MeterFrame {
    /// Where the meter draws: `r`, and the 4 points above it where the clip lights sit.
    pub fn area(&self) -> Rect {
        if self.lights.is_some() { Rect::from_min_max(pos2(self.r.left(), self.r.top() - 4.0), self.r.max) } else { self.r }
    }
}

/// Paints `f` with `p` at `ppp` pixels per point: two bars of exactly the same whole-pixel width
/// (`stereo_columns`), each a dark rounded well; the level in the meter's gradient (`meter_span`;
/// the average level solid over a dimmer peak bar when known); segment lines every 6 dB; the
/// peak-hold lines; and the clip lights above the bars (red while lit).
pub fn paint_stereo_meter(p: &egui::Painter, ppp: f32, f: &MeterFrame) {
    for (k, col) in stereo_columns(ppp, f.r).into_iter().enumerate() {
        let pk = f.peak_db[k];
        // the well (each side its own, rounded, with the gap between them - idle or playing),
        // and the level, rounded at the bottom like the well
        let round = meter_round(col.width());
        p.rect_filled(col, egui::CornerRadius::same(round.round() as u8), crate::theme::g(14));
        match f.body_db {
            Some(body) => {
                meter_span(p, col, pk, 110, round);
                meter_span(p, col, body[k], 255, round);
            }
            None => meter_span(p, col, pk, 255, round),
        }
        // segment lines every 6 dB (whole pixels), over the bar: the meter reads as steps
        let line = Color32::from_rgba_unmultiplied(0, 0, 0, 90);
        for d in (-60..=0).step_by(6) {
            let y = ((col.bottom() - meter_t(d as f32) * col.height()) * ppp).round() / ppp;
            p.line_segment([pos2(col.left(), y), pos2(col.right(), y)], Stroke::new(1.0 / ppp, line));
        }
        // the peak-hold line
        let h = f.hold_db[k];
        if h > -60.0 {
            let y = ((col.bottom() - meter_t(h) * col.height()) * ppp).round() / ppp;
            p.rect_filled(Rect::from_min_max(pos2(col.left(), y - 1.0), pos2(col.right(), y + 1.0 / ppp)), 0.0, meter_colour(h));
        }
        // the clip light
        if let Some(lights) = f.lights {
            let cell = Rect::from_min_max(pos2(col.left(), f.r.top() - 4.0), pos2(col.right(), f.r.top() - 1.0));
            p.rect_filled(cell, egui::CornerRadius::same(meter_round(col.width().min(cell.height())).round() as u8), if lights[k] { Color32::from_rgb(255, 56, 48) } else { crate::theme::g(30) });
        }
    }
}

/// Puts out the clip lights of the `stereo_meter` with this id (a click on a device's meter).
pub fn stereo_meter_clear_clips(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|d| {
        if let Some(mut st) = d.get_temp::<MeterHold>(id) {
            st.clip_until = [0.0; 2];
            d.insert_temp(id, st);
        }
    });
}

/// Vertical volume fader in dB (-70..+6) with a stereo meter beside it: the peak (the loudest
/// sample), and with `rms` the RMS (the average loudness) as the solid bar under a dimmer peak
/// bar, with peak-hold lines and clip lights (`stereo_meter`). A screen reader calls it `name`.
pub fn fader(ui: &mut Ui, id: egui::Id, name: &str, rect: Rect, db: &mut f32, meter: [f32; 2], rms: Option<[f32; 2]>) -> Response {
    let track = Rect::from_min_max(pos2(rect.left() + 2.0, rect.top() + 4.0), pos2(rect.left() + 10.0, rect.bottom() - 4.0));
    // the drag is CraftLibs' (craft-ui's press and gesture, craft-behavior's ValueDrag, a slider's
    // AccessKit node), on the fader's place along its track: the track's height for the whole
    // travel, Shift a fifth as far
    // (a fader squeezed to nothing has no travel: pressing it moves nothing - it divided by zero
    // and jumped to +6 dB)
    let mut resp = if track.height() > 1.0 {
        let mut t = meter_t(*db);
        let resp = crate::craftdrag::drag_value(ui, id, rect, name, &mut t, track.height(), 0.2);
        let nv = meter_db(t).min(6.0);
        if resp.changed() && nv.is_finite() {
            *db = nv;
        }
        resp
    } else {
        ui.interact(rect, id, Sense::CLICK)
    };
    if resp.double_clicked() {
        *db = 0.0;
        resp.mark_changed();
    }
    // meter: two bars of exactly the same whole-pixel width (2.5 points each landed as 3 and 2
    // pixels), with peak-hold lines and clip lights above them
    let mrect = Rect::from_min_max(pos2(rect.left() + METER_LEFT, track.top()), pos2(rect.right() - 2.0, track.bottom()));
    let clip = ui.clip_rect();
    stereo_meter(ui, clip, &name.replacen("Volume", "Level", 1), id.with("meter"), mrect, meter, rms, true);
    let p = ui.painter();
    // 0 dB mark
    let y0 = track.bottom() - meter_t(0.0) * track.height();
    p.line_segment([pos2(mrect.left(), y0), pos2(mrect.right(), y0)], Stroke::new(1.0, crate::theme::g(90)));
    // fader track + cap
    p.rect_filled(track.shrink2(vec2(2.5, 0.0)), crate::theme::rr(1.0), crate::theme::g(18));
    // (no coloured fill under the cap: the original shows only the triangle beside the meter)
    let y = track.bottom() - meter_t(*db) * track.height();
    if resp.hovered() || resp.dragged() {
        focus_brackets(p, Rect::from_min_max(pos2(rect.left() - 2.0, rect.top()), pos2(rect.right() + 2.0, rect.bottom())));
    }
    let cap = Rect::from_center_size(pos2(track.center().x, y), vec2(12.0, 7.0));
    let tri = vec![pos2(cap.left(), cap.top()), pos2(cap.right(), y), pos2(cap.left(), cap.bottom())];
    p.add(Shape::convex_polygon(tri, if resp.hovered() || resp.dragged() { crate::theme::g(255) } else { TEXT() }, Stroke::NONE));
    resp
}

/// Where a handle dragged along a time axis is taken: `at` is where it was as it was pressed, `x2b`
/// the beat under an x. None until the pointer has moved 2 px from the press - a press alone moves
/// nothing - and from then on the handle stays as far from the pointer as it was grabbed (#1552).
pub fn grabbed(ui: &Ui, id: egui::Id, at: f64, x2b: impl Fn(f32) -> f64) -> Option<f64> {
    let (now, from, pressed) = ui.input(|i| Some((i.pointer.latest_pos()?.x, i.pointer.press_origin()?.x, i.pointer.press_start_time()?)))?;
    let key = id.with("grabbed");
    let known = ui.ctx().data(|d| d.get_temp::<(f64, f64, bool)>(key)).filter(|g| g.0 == pressed);
    let (_, off, moved) = known.unwrap_or_else(|| (pressed, x2b(from) - at, false));
    let moved = moved || (now - from).abs() >= 2.0;
    ui.ctx().data_mut(|d| d.insert_temp(key, (pressed, off, moved)));
    moved.then(|| x2b(now) - off)
}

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

/// Small square toggle with a label, as on the mixer strips.
pub fn toggle_box(ui: &mut Ui, id: egui::Id, rect: Rect, on: bool, label: &str, on_color: Color32) -> Response {
    toggle_named(ui, id, rect, on, label, label, on_color)
}

/// `toggle_box` that a screen reader calls `name`: one each track has says whose it is (#1907).
pub fn toggle_named(ui: &mut Ui, id: egui::Id, rect: Rect, on: bool, label: &str, name: &str, on_color: Color32) -> Response {
    let resp = crate::craftpress::press(ui, id, rect, name, crate::craftpress::Kind::Button, Some(on), false);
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
        // decided every frame, not once per drag: this frame's raw movement when there is some
        // (then the pointer is held where the drag began), else the pointer's own movement. A
        // drag that had raw movement once and then got none counted nothing more and kept
        // putting the pointer back - the control bar's numbers stopped moving.
        if !raw.is_empty() {
            dy = raw.iter().sum();
            if let Some(g) = ui.ctx().data(|d| d.get_temp::<egui::Pos2>(grab_key)) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::CursorPosition(g));
            }
        } else {
            dy = resp.drag_delta().y;
        }
        // (the pointer stays hidden through a drag that has had raw movement, so it doesn't
        // flicker between frames with and without)
        let raw_seen: bool = ui.ctx().data(|d| d.get_temp(raw_key).unwrap_or(false));
        ui.ctx().set_cursor_icon(if raw_seen { egui::CursorIcon::None } else { egui::CursorIcon::ResizeVertical });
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

/// "bar. beat. sixteenth" of a place in the Arrangement, as its ruler counts.
pub fn fmt_pos(song: &crate::model::Song, beat: f64) -> String {
    let (bar, bt, six) = song.bbs(beat);
    format!("{}. {}. {}", bar + 1, bt + 1, six + 1)
}

/// A value field's drag and double-click (#895): a drag moves `v` to `drag(v, the pointer's move
/// this frame)`, kept in `range`; a double-click puts it at `reset`. The new value, or None when
/// neither happened. (Each field keeps its own look, id and hint.)
pub fn drag_or_reset(resp: &Response, v: f32, drag: impl FnOnce(f32, Vec2) -> f32, range: std::ops::RangeInclusive<f32>, reset: f32) -> Option<f32> {
    let mut out = None;
    if resp.dragged() {
        out = Some(drag(v, resp.drag_delta()).clamp(*range.start(), *range.end()));
    }
    if resp.double_clicked() {
        out = Some(reset);
    }
    out
}

/// A drag that moves a value in whole steps (#896): the pointer's move this frame, `dy` (down is
/// positive), is added up under `key` and handed back as the whole steps of `px` it makes (up is
/// more); the rest waits for the next frame, and is let go when the drag stops, so a new drag
/// starts from nothing.
pub fn drag_step_count(ui: &Ui, resp: &Response, key: egui::Id, dy: f32, px: f32) -> i32 {
    let mut steps = 0;
    if resp.dragged() {
        let acc: f32 = ui.ctx().data(|d| d.get_temp(key).unwrap_or(0.0)) - dy;
        steps = (acc / px).trunc() as i32;
        ui.ctx().data_mut(|d| d.insert_temp(key, acc - steps as f32 * px));
    }
    if resp.drag_stopped() {
        ui.ctx().data_mut(|d| d.remove::<f32>(key));
    }
    steps
}

/// A chooser's down chevron, 7 points wide, centred on `c`, in `col` at stroke `width`.
pub fn chevron(p: &egui::Painter, c: egui::Pos2, col: egui::Color32, width: f32) {
    p.add(egui::Shape::line(vec![egui::pos2(c.x - 3.5, c.y - 1.8), egui::pos2(c.x, c.y + 1.8), egui::pos2(c.x + 3.5, c.y - 1.8)], egui::Stroke::new(width, col)));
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
        assert_eq!(fmt_pos(&crate::model::Song::empty(), 3.999_999_9), "2. 1. 1");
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

    fn ev(viewport: egui::ViewportId, e: egui::Event) -> egui::RawInput {
        egui::RawInput { viewport_id: viewport, events: vec![e], ..Default::default() }
    }

    fn button(pressed: bool, x: f32) -> egui::Event {
        egui::Event::PointerButton { pos: pos2(x, 10.0), button: egui::PointerButton::Middle, pressed, modifiers: Default::default() }
    }

    /// A middle-button drag never reaches the widgets (no clip, knob or divider moves with it),
    /// and the pan sees how far the pointer went while it was down.
    #[test]
    fn a_middle_drag_pans_and_stays_away_from_widgets() {
        let (ctx, w) = (egui::Context::default(), egui::ViewportId::ROOT);
        let mut press = ev(w, button(true, 100.0));
        take_middle_button(&ctx, &mut press);
        assert!(press.events.is_empty(), "the press is taken out");
        assert_eq!(middle_of(&ctx, w, |m| m.down.then_some(m.origin)), Some(pos2(100.0, 10.0)));
        let mut moved = ev(w, egui::Event::PointerMoved(pos2(60.0, 30.0)));
        take_middle_button(&ctx, &mut moved);
        assert_eq!(moved.events.len(), 1, "moves still reach egui");
        let d = middle_of(&ctx, w, |m| m.delta);
        assert!(d.x < 0.0 && d.y > 0.0, "{d:?}");
        let mut release = ev(w, button(false, 60.0));
        take_middle_button(&ctx, &mut release);
        assert!(release.events.is_empty() && !middle_of(&ctx, w, |m| m.down));
    }

    /// Another window's pass (the Console, the Second Window) between the main window's input
    /// and its views leaves the main window's pan as it was: one state for all zeroed it, and
    /// the other window's pointer moved its origin (#685).
    #[test]
    fn another_windows_pass_leaves_the_pan_alone() {
        let (ctx, main) = (egui::Context::default(), egui::ViewportId::ROOT);
        let console = egui::ViewportId::from_hash_of("middle test console");
        take_middle_button(&ctx, &mut ev(main, button(true, 100.0)));
        take_middle_button(&ctx, &mut ev(main, egui::Event::PointerMoved(pos2(60.0, 30.0))));
        // the console's own pass, with its own pointer
        take_middle_button(&ctx, &mut ev(console, egui::Event::PointerMoved(pos2(5.0, 5.0))));
        let (d, origin) = middle_of(&ctx, main, |m| (m.delta, m.origin));
        assert_eq!(d, egui::vec2(-40.0, 20.0), "the main window's pan this frame");
        assert_eq!(origin, pos2(100.0, 10.0), "where its drag began");
    }
}

#[cfg(test)]
mod meter_tests {
    use super::*;

    /// The two halves of a meter are the same whole-pixel width at any screen scale and any
    /// width (2.5-point halves showed as 3 and 2 pixels), on whole pixels, with a gap, and the
    /// pair centred: the room left over on its two sides differs by at most a pixel.
    #[test]
    fn meter_halves_match_and_sit_centred() {
        for ppp in [1.0f32, 1.25, 1.5, 2.0] {
            for left in [100.0f32, 100.3, 100.5, 100.8] {
                for w in [7.0f32, 8.0, 9.0, 12.0] {
                    let r = Rect::from_min_max(pos2(left, 0.0), pos2(left + w, 50.0));
                    let [a, b] = stereo_columns(ppp, r);
                    assert!((a.width() * ppp - b.width() * ppp).abs() < 1e-3, "{ppp} {left} {w}: same width");
                    assert!(b.left() > a.right(), "a gap between them");
                    assert!(((a.left() * ppp).fract()).abs() < 1e-3 || ((a.left() * ppp).fract() - 1.0).abs() < 1e-3, "on whole pixels");
                    let (room_l, room_r) = ((a.left() - r.left()) * ppp, (r.right() - b.right()) * ppp);
                    assert!((room_l - room_r).abs() <= 1.5, "{ppp} {left} {w}: centred ({room_l} and {room_r} pixels each side)");
                }
            }
        }
    }

    /// The meter's colours run green when quiet, yellow at a healthy level and red at full
    /// scale, without a jump between the stops.
    #[test]
    fn the_meter_gradient_runs_green_to_red() {
        let greenish = |c: Color32| c.g() > c.r() + 40;
        let yellowish = |c: Color32| c.r() > 200 && c.g() > 180 && c.b() < 100;
        assert!(greenish(meter_colour(-40.0)) && greenish(meter_colour(-24.0)), "quiet is green");
        assert!(yellowish(meter_colour(-9.0)), "a healthy level is yellow");
        assert!(meter_colour(0.5).r() > 230 && meter_colour(0.5).g() < 90, "over 0 dB is red");
        for k in 0..760 {
            let d = -70.0 + k as f32 * 0.1;
            let (a, b) = (meter_colour(d), meter_colour(d + 0.1));
            let step = [a.r().abs_diff(b.r()), a.g().abs_diff(b.g()), a.b().abs_diff(b.b())].into_iter().max().unwrap_or(0);
            assert!(step <= 6, "no jump at {d} dB");
        }
    }

    /// The bar's gradient, drawn by craft-ui's `ramp`, puts each colour at the height the meter
    /// scale gives its level - the level's own colour at the bar's top, the floor's at the
    /// bottom, -18 dB's where -18 dB sits - so it lines up with the fader and its marks as
    /// AbleCraft's own mesh did; a see-through bar is see-through all the way.
    #[test]
    fn the_craft_ramp_gradient_follows_the_meter_scale() {
        let col = Rect::from_min_max(pos2(10.0, 0.0), pos2(13.0, 200.0));
        let y_of = |db: f32| col.bottom() - meter_t(db) * col.height();
        // (the colour the ramp's mesh gives a height, read on its left edge)
        let colour_at = |shapes: &[egui::Shape], y: f32| -> Option<Color32> {
            let mut v: Vec<(f32, Color32)> = shapes.iter().flat_map(|s| match s { egui::Shape::Mesh(m) => m.vertices.iter().filter(|v| (v.pos.x - col.left()).abs() < 1e-3).map(|v| (v.pos.y, v.color)).collect::<Vec<_>>(), _ => vec![] }).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v.iter().find(|(vy, _)| (vy - y).abs() < 0.01).map(|p| p.1)
        };
        for hi in [-6.0f32, 0.0, 3.0] {
            let bar = Rect::from_min_max(pos2(col.left(), y_of(hi)), col.max);
            let shapes = craft_ui::primitives::ramp(bar, egui::CornerRadius::ZERO, &meter_ramp_stops(hi, 255), craft_behavior::Axis::Y);
            assert_eq!(colour_at(&shapes, y_of(hi)), Some(meter_colour(hi)), "{hi}: the top in its own colour");
            assert_eq!(colour_at(&shapes, col.bottom()), Some(meter_colour(-70.0)), "{hi}: the floor's colour at the bottom");
            assert_eq!(colour_at(&shapes, y_of(-18.0)), Some(meter_colour(-18.0)), "{hi}: -18 dB's colour where -18 dB sits");
        }
        let dim = meter_ramp_stops(-6.0, 110);
        assert!(dim.iter().all(|(_, c)| c.0.a() < 255), "a see-through bar has no solid stop");
        assert!(meter_ramp_stops(-80.0, 255).iter().all(|(at, _)| (0.0..=1.0).contains(at)), "silence keeps its stops on the strip");
    }

    /// A peak-hold line takes a louder peak at once, waits `PEAK_HOLD_SECS`, then falls at
    /// `PEAK_FALL_DB_PER_SEC`, never below the current peak.
    #[test]
    fn a_peak_hold_line_waits_then_falls() {
        let (h, s) = peak_hold_step(-70.0, 0.0, -6.0, 1.0, 0.016);
        assert_eq!((h, s), (-6.0, 1.0), "a louder peak is taken at once");
        let (h2, _) = peak_hold_step(h, s, -30.0, 1.0 + PEAK_HOLD_SECS - 0.1, 0.1);
        assert_eq!(h2, -6.0, "held while it waits");
        let (h3, _) = peak_hold_step(h, s, -30.0, 1.0 + PEAK_HOLD_SECS + 0.5, 0.5);
        assert!((h3 - (-6.0 - PEAK_FALL_DB_PER_SEC * 0.5)).abs() < 1e-4, "then falls: {h3}");
        let (h4, _) = peak_hold_step(h, s, -10.0, 1.0 + PEAK_HOLD_SECS + 1.0, 1.0);
        assert_eq!(h4, -10.0, "never below the current peak");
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
        let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(30.0, 8.0));
        let mut db = -10.0f32;
        let mut view = |ui: &mut egui::Ui| {
            let _ = fader(ui, egui::Id::new("short"), "Volume", rect, &mut db, [0.0, 0.0], None);
        };
        let at = rect.center();
        let button = crate::testui::button;
        h.frame(vec![egui::Event::PointerMoved(at)], &mut view);
        h.frame(vec![button(at, true)], &mut view);
        for k in 1..=6 {
            h.frame(vec![egui::Event::PointerMoved(at - vec2(0.0, k as f32 * 3.0))], &mut view);
        }
        h.frame(vec![button(at - vec2(0.0, 18.0), false)], &mut view);
        drop(view);
        assert_eq!(db, -10.0, "the level stays");
    }
}

#[cfg(test)]
mod drag_or_reset_tests {
    use super::*;
    use egui::{Event, Id, Sense, pos2};

    /// A field drawn with `drag_or_reset` (as the arrangement's volume field is): a drag moves it
    /// and stops at the end of its range, a double-click puts it back, a drag down lowers it.
    #[test]
    fn a_field_drags_within_its_range_and_a_double_click_resets_it() {
        let v = std::cell::Cell::new(-10.0f32);
        let mut h = crate::testui::Harness::new(400.0, 200.0);
        let r = Rect::from_min_size(pos2(100.0, 80.0), vec2(60.0, 16.0));
        let mut view = |ui: &mut egui::Ui| {
            let resp = ui.interact(r, Id::new("dor_field"), Sense::CLICK | Sense::DRAG);
            if let Some(x) = drag_or_reset(&resp, v.get(), |v, d| v + d.x * 0.4 - d.y * 0.4, -70.0..=6.0, 0.0) {
                v.set(x);
            }
        };
        let at = r.center();
        let button = crate::testui::button;
        h.frame(vec![], &mut view);
        h.frame(vec![Event::PointerMoved(at)], &mut view);
        h.frame(vec![button(at, true)], &mut view);
        for k in 1..=10 {
            h.frame(vec![Event::PointerMoved(at + vec2(k as f32 * 20.0, 0.0))], &mut view);
        }
        h.frame(vec![button(at + vec2(200.0, 0.0), false)], &mut view);
        assert_eq!(v.get(), 6.0, "dragged right past the top, it stops at +6 dB");
        h.click(at, false, &mut view);
        h.click(at, false, &mut view);
        assert_eq!(v.get(), 0.0, "a double-click puts it at 0 dB");
        h.frame(vec![Event::PointerMoved(at)], &mut view);
        h.frame(vec![button(at, true)], &mut view);
        for k in 1..=4 {
            h.frame(vec![Event::PointerMoved(at + vec2(0.0, k as f32 * 10.0))], &mut view);
        }
        h.frame(vec![button(at + vec2(0.0, 40.0), false)], &mut view);
        let v = v.get();
        assert!((-16.0..-4.0).contains(&v), "dragged down 40 points it is lower by up to 16 dB, not {v}");
    }
}

#[cfg(test)]
mod drag_step_tests {
    use super::*;
    use egui::{Event, Id, Sense, pos2};
    use std::cell::Cell;

    /// A whole-step drag (the control bar's, the clip panel's fields, the envelope length): 2.5
    /// steps up make 2; let go, a new drag of 0.6 steps makes none - the half step left over
    /// from the first drag doesn't carry into it (#896).
    #[test]
    fn a_new_drag_starts_from_no_leftover() {
        let dy = Cell::new(0.0f32);
        let steps = Cell::new(0i32);
        let mut h = crate::testui::Harness::new(400.0, 400.0);
        let r = Rect::from_min_size(pos2(100.0, 100.0), vec2(60.0, 20.0));
        let mut view = |ui: &mut egui::Ui| {
            let resp = ui.interact(r, Id::new("step_field"), Sense::CLICK | Sense::DRAG);
            steps.set(steps.get() + drag_step_count(ui, &resp, Id::new("step_field_acc"), dy.get(), 6.0));
        };
        let at = r.center();
        let button = crate::testui::button;
        // one drag: the pointer goes well past egui's drag threshold first (no move counted),
        // then the frames count `moves` pixels up between them
        let mut drag = |moves: &[f32], h: &mut crate::testui::Harness| {
            h.frame(vec![Event::PointerMoved(at)], &mut view);
            h.frame(vec![button(at, true)], &mut view);
            dy.set(0.0);
            for k in 1..=3 {
                h.frame(vec![Event::PointerMoved(at + vec2(0.0, k as f32 * 10.0))], &mut view);
            }
            let start = steps.get();
            for (k, m) in moves.iter().enumerate() {
                dy.set(-*m);
                h.frame(vec![Event::PointerMoved(at + vec2(0.0, 30.0 + k as f32 * 10.0))], &mut view);
            }
            dy.set(0.0);
            h.frame(vec![button(at + vec2(0.0, 90.0), false)], &mut view);
            h.frame(vec![], &mut view);
            steps.get() - start
        };
        assert_eq!(drag(&[5.0, 5.0, 5.0], &mut h), 2, "2.5 steps up: 2");
        assert_eq!(drag(&[3.6], &mut h), 0, "then 0.6 of a step: none");
    }
}

/// The wheel over a window or a menu lying on a panel is not the panel's (#1297).
#[cfg(test)]
mod wheel_under_a_window_tests {
    use super::*;
    use crate::app::{App, DetailMode, View};
    use crate::model::{Chain, Clip, TrackKind, TrackRef};
    use egui::{Event, Id};

    type View_ = fn(&mut App, &mut Ui);
    type State = fn(&App, &egui::Context) -> String;

    fn clip_panel(app: &mut App, ui: &mut Ui) {
        let mut clip = Clip::midi("a", [0, 0, 0], 4.0);
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 300.0));
        app.clip_panel(ui, r, &mut clip, &mut false);
    }

    #[test]
    fn the_wheel_over_a_window_leaves_the_panel_beneath() {
        // each panel: drawn how, the pointer where, the wheel how, and what must not move
        let panels: Vec<(&str, View_, Pos2, Vec2, State)> = vec![
            ("the kit's pads", |a, ui| a.detail_view(ui), pos2(150.0, 150.0), vec2(0.0, 1.0), |a, _| a.song.tracks[0].devices[0].pad_view.to_string()),
            ("the rack's chains", |a, ui| a.detail_view(ui), Pos2::ZERO, vec2(0.0, -1.0), |a, c| format!("{:?}", c.data(|d| d.get_temp::<(usize, Option<usize>)>(Id::new(("rk_chain_scroll", a.song.tracks[1].devices[0].uid)))))),
            ("the clip panel", clip_panel, pos2(100.0, 100.0), vec2(0.0, -3.0), |_, c| format!("{:?}", c.data(|d| d.get_temp::<f32>(Id::new("clippanel_scroll"))))),
            ("the scenes", |a, ui| a.session_view(ui), pos2(120.0, 150.0), vec2(0.0, -3.0), |a, _| a.session_scroll_y.to_string()),
            ("the session's tracks", |a, ui| a.session_view(ui), pos2(120.0, 150.0), vec2(-3.0, 0.0), |a, _| a.session_scroll_x.to_string()),
            ("the timeline", |a, ui| a.arrange_view(ui), pos2(400.0, 150.0), vec2(-3.0, 0.0), |a, _| a.arr_scroll.to_string()),
        ];
        for (what, draw, at, wheel, state) in panels {
            let moved = |covered: bool| {
                let mut app = App::for_tests();
                app.song = crate::model::Song::empty();
                for _ in 0..30 {
                    app.song.add_track(TrackKind::Midi, 0);
                }
                app.song.scenes = (0..60).map(|k| crate::model::Scene::new(k.to_string())).collect();
                app.song.fix();
                app.song.tracks[0].devices = vec![app.song.device("drum_kit").unwrap()];
                let mut rack = app.song.device("rack").unwrap();
                rack.chains = (0..12).map(|k| Chain { name: format!("Chain {k}"), ..Default::default() }).collect();
                let ru = rack.uid;
                app.song.tracks[1].devices = vec![rack];
                app.finish_edit();
                let racks = what == "the rack's chains";
                app.sel.set_track(TrackRef::Track(usize::from(racks)));
                app.view = if what == "the timeline" { View::Arrange } else { View::Session };
                app.arr_scroll = 20.0;
                app.show_mixer = false;
                app.detail = DetailMode::Devices;
                app.show_detail = true;
                let mut h = crate::testui::Harness::new(1200.0, if what.starts_with("the s") { 700.0 } else { 300.0 });
                for _ in 0..3 {
                    h.frame(vec![], &mut |ui: &mut Ui| draw(&mut app, ui));
                }
                let kit = app.song.tracks[0].devices[0].clone();
                let at = if racks {
                    h.rect_of(Id::new(("rk_ch", ru, 0usize))).expect("a chain").center()
                } else if what.contains("pads") {
                    h.rect_of(Id::new(("kitpad", kit.uid, kit.pad_view as usize))).expect("a pad").center()
                } else {
                    at
                };
                let mut view = |ui: &mut Ui| {
                    draw(&mut app, ui);
                    if covered {
                        egui::Area::new(Id::new("a window on top")).order(egui::Order::Foreground).fixed_pos(at - vec2(40.0, 40.0)).show(ui.ctx(), |ui| {
                            ui.allocate_exact_size(vec2(80.0, 80.0), Sense::click());
                        });
                    }
                };
                h.frame(vec![Event::PointerMoved(at)], &mut view);
                h.frame(vec![Event::PointerMoved(at)], &mut view);
                let ctx = h.ctx.clone();
                let turn = Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: wheel, modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel };
                h.frame(vec![turn], &mut view);
                for _ in 0..4 {
                    h.frame(vec![], &mut view);
                }
                state(&app, &ctx)
            };
            let still = {
                // (the same with no wheel: what the state is to begin with)
                let mut app = App::for_tests();
                app.arr_scroll = 20.0;
                match what {
                    "the kit's pads" => app.song.device("drum_kit").unwrap().pad_view.to_string(),
                    "the rack's chains" => format!("{:?}", Some((0usize, Some(0usize)))),
                    "the clip panel" => format!("{:?}", Some(0.0f32)),
                    "the timeline" => "20".to_string(),
                    _ => "0".to_string(),
                }
            };
            assert_ne!(moved(false), still, "{what} takes the wheel");
            assert_eq!(moved(true), still, "{what} under a window");
        }
    }
}
