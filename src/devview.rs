//! Graphic displays at the top of device panels: EQ and filter curves over a live spectrum,
//! dynamics transfer curves with gain-reduction meters, delay taps, reverb decay, saturation
//! curves, LFO shapes, envelopes and drum pads. Some displays can be dragged to edit.

use crate::model::Device;
use crate::widgets::*;
use egui::{Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, pos2, vec2};
use soundcraft_dsp::biquad::Coeffs;

const F_MIN: f32 = 20.0;
const F_MAX: f32 = 20000.0;

fn f2x(r: Rect, f: f32) -> f32 {
    r.left() + ((f.max(F_MIN) / F_MIN).ln() / (F_MAX / F_MIN).ln()) * r.width()
}
fn x2f(r: Rect, x: f32) -> f32 {
    F_MIN * (F_MAX / F_MIN).powf(((x - r.left()) / r.width()).clamp(0.0, 1.0))
}

pub fn has_display(kind: &str) -> bool {
    matches!(
        kind,
        "eq_7band" | "eq_1band" | "auto_filter" | "compressor" | "expander_gate" | "maximizer" | "de_esser" | "room_reverb" | "plate_reverb" | "mod_delay"
            | "tempo_echo" | "saturator" | "lofi" | "chorus" | "flanger" | "phaser" | "auto_pan" | "ring_mod" | "subtractive_synth" | "drum_synth" | "spectrum"
            | "stereo_utility" | "tuner" | "mod_lfo" | "mod_env" | "midi_monitor" | "mod_expr" | "mod_envmidi" | "mod_shaper"
    )
}

/// Width a display wants (the panel grows to fit it).
pub fn display_width(kind: &str) -> f32 {
    match kind {
        "spectrum" => 420.0,
        "eq_7band" => 360.0,
        "drum_synth" => 300.0,
        "midi_monitor" => 320.0,
        _ => 230.0,
    }
}

fn grid_freq(p: &egui::Painter, r: Rect) {
    for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
        let x = f2x(r, f);
        p.line_segment([pos2(x, r.top()), pos2(x, r.bottom())], Stroke::new(1.0, crate::theme::g(40)));
        if [100.0, 1000.0, 10000.0].contains(&f) {
            let lab = if f >= 1000.0 { format!("{}k", f / 1000.0) } else { format!("{f}") };
            p.text(pos2(x + 2.0, r.bottom() - 2.0).round(), Align2::LEFT_BOTTOM, lab, egui::FontId::proportional(10.0), crate::theme::g(130));
        }
    }
}

/// Draws a magnitude spectrum of `samples` (log frequency axis).
pub fn draw_spectrum(p: &egui::Painter, r: Rect, samples: &[f32], sr: f32, floor_db: f32, color: Color32) {
    grid_freq(p, r);
    let n = samples.len().next_power_of_two().min(4096);
    if samples.len() < 256 || n < 256 {
        return;
    }
    let n = if samples.len() >= n { n } else { n / 2 };
    use crate::fft::Complex32;
    let mut buf: Vec<Complex32> = samples[samples.len() - n..]
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos();
            Complex32::new(v * w, 0.0)
        })
        .collect();
    crate::fft::forward(n).process(&mut buf);
    let norm = 2.0 / (n as f32 * 0.5);
    let mut pts: Vec<Pos2> = Vec::with_capacity(r.width() as usize + 2);
    let cols = r.width() as usize;
    for cx in 0..cols {
        let f0 = x2f(r, r.left() + cx as f32);
        let f1 = x2f(r, r.left() + cx as f32 + 1.0);
        let b0 = ((f0 / sr * n as f32) as usize).max(1);
        let b1 = ((f1 / sr * n as f32) as usize).max(b0 + 1).min(n / 2);
        if b0 >= n / 2 {
            break;
        }
        let mut m = 0f32;
        for b in b0..b1 {
            m = m.max(buf[b].norm());
        }
        let db = soundcraft_dsp::gain_to_db(m * norm).max(floor_db);
        let y = r.bottom() - (db - floor_db) / (0.0 - floor_db) * r.height();
        pts.push(pos2(r.left() + cx as f32, y));
    }
    if pts.len() > 1 {
        let mut fill = pts.clone();
        fill.push(pos2(pts[pts.len() - 1].x, r.bottom()));
        fill.push(pos2(pts[0].x, r.bottom()));
        // fill as thin vertical lines (concave shape)
        for pt in &pts {
            p.line_segment([*pt, pos2(pt.x, r.bottom())], Stroke::new(1.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 40)));
        }
        p.add(Shape::line(pts, Stroke::new(1.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 170))));
    }
}

fn pval(d: &Device, id: &str) -> f32 {
    let info = d.info();
    info.and_then(|i| i.params.iter().position(|p| p.id == id).map(|k| d.params.get(k).copied().unwrap_or(i.params[k].default))).unwrap_or(0.0)
}

/// The level a dynamics device makes of a steady `i` dB, its makeup left out: with the Compressor's
/// Expand and Limit and the gate's Range as they are set (#1648).
pub(crate) fn dynamics_out(d: &Device, i: f32) -> f32 {
    let on = |id: &str| pval(d, id) >= 0.5;
    let (over, ratio) = (i - pval(d, "threshold"), pval(d, "ratio").max(1.0));
    let under = (-over).max(0.0) * (ratio - 1.0);
    match d.kind.as_str() {
        "expander_gate" => i - under.min(pval(d, "range")),
        "maximizer" => (if over > 0.0 { over / 100.0 } else { over }).min(pval(d, "ceiling")),
        // (the part above its Freq)
        "de_esser" => i - over.clamp(0.0, pval(d, "range").max(0.0)),
        _ if on("expand") && !on("limiter") => i - under.min(60.0),
        _ => {
            let (ratio, knee) = (if on("limiter") { 1000.0 } else { ratio }, pval(d, "knee"));
            if knee > 0.0 && over.abs() < knee * 0.5 {
                i + (1.0 / ratio - 1.0) * (over + knee * 0.5).powi(2) / (2.0 * knee)
            } else {
                i - over.max(0.0) * (1.0 - 1.0 / ratio)
            }
        }
    }
}

/// When the Tempo Echo or the delay repeats on the left and on the right, and how loud: each side by
/// its own time, or with Ping Pong the left's repeat through the right's line and back - L, L+R, 2L+R
/// ... (#1649: twice the left's time was counted, whatever the right's was). Up to `span`.
pub(crate) fn echo_taps(l: f32, r: f32, feedback: f32, ping_pong: bool, span: f32) -> [Vec<(f32, f32)>; 2] {
    let mut out = [vec![], vec![]];
    for first in 0..if ping_pong { 1 } else { 2usize } {
        let (mut side, mut at, mut amp) = (first, 0.0, 1.0);
        for _ in 0..40 {
            at += [l, r][side];
            if at > span || amp < 0.02 {
                break;
            }
            out[side].push((at, amp));
            amp *= feedback;
            side = if ping_pong { 1 - side } else { side };
        }
    }
    out
}

/// Where device `uid`'s LFO stands in its picture (0..1 of a cycle): `rate` cycles a second further since the
/// last frame while it is `moving`, and where it stopped otherwise.
fn lfo_phase(ui: &egui::Ui, uid: u64, rate: f32, moving: bool) -> f32 {
    let now = ui.input(|i| i.time);
    let key = egui::Id::new(("lfo_cursor", uid));
    let (mut phase, last) = ui.data(|m| m.get_temp::<(f32, f64)>(key)).unwrap_or((0.0, now));
    if moving {
        phase = (phase + ((now - last).clamp(0.0, 0.25) as f32) * rate).fract();
    }
    ui.data_mut(|m| m.insert_temp(key, (phase, now)));
    phase
}

fn pidx(d: &Device, id: &str) -> Option<usize> {
    d.info()?.params.iter().position(|p| p.id == id)
}

/// The controls `names` of device `d` back to their defaults (a double-click on a curve handle):
/// an edit each, for the ones it has.
fn push_defaults(d: &Device, names: &[&str], edits: &mut Vec<(usize, f32)>) {
    for name in names {
        if let Some(k) = pidx(d, name)
            && let Some(def) = d.info().map(|i| i.params[k].default) {
                edits.push((k, def));
            }
    }
}

fn curve(p: &egui::Painter, r: Rect, db: &[f32], range: f32, color: Color32) {
    let pts: Vec<Pos2> = db
        .iter()
        .enumerate()
        .map(|(i, v)| pos2(r.left() + i as f32, r.center().y - (v.clamp(-range, range) / range) * r.height() * 0.5))
        .collect();
    p.add(Shape::line(pts, Stroke::new(1.8, color)));
}

/// Draws the display for `d` in `r`; returns parameter edits from dragging on it.
pub fn device_display(ui: &mut egui::Ui, r: Rect, d: &Device, probe: Option<&crate::engine::Probe>, sr: f32, (tempo, bar): (f64, f64), live: &mut Vec<(u8, bool)>) -> Vec<(usize, f32)> {
    let mut edits = vec![];
    let p = ui.painter().with_clip_rect(r);
    p.rect_filled(r, crate::theme::rr(2.0), crate::theme::g(20));
    p.rect_stroke(r, crate::theme::rr(2.0), Stroke::new(1.0, crate::theme::g(56)), StrokeKind::Inside);
    let on = d.on;
    let col = if on { ACCENT() } else { DIM() };
    let inner = r.shrink(3.0);
    let scope = probe.map(|p| p.scope.as_slice()).unwrap_or(&[]);
    let freqs: Vec<f32> = (0..inner.width() as usize).map(|i| x2f(inner, inner.left() + i as f32)).collect();
    match d.kind.as_str() {
        "midi_monitor" => {
            // the notes held now on a five-octave keyboard (C1..C6), the latest events beside it
            const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
            let name = |p: u8| format!("{}{}", N[(p % 12) as usize], p as i32 / 12 - 2);
            let held: &[u8] = probe.map(|p| p.held.as_slice()).unwrap_or(&[]);
            let log: &[(u8, u8, bool)] = probe.map(|p| p.notes.as_slice()).unwrap_or(&[]);
            let kb = Rect::from_min_max(pos2(inner.left() + 2.0, inner.bottom() - 26.0), pos2(inner.left() + inner.width() * 0.62, inner.bottom() - 2.0));
            let whites: Vec<u8> = (36u8..=96).filter(|p| ![1, 3, 6, 8, 10].contains(&(p % 12))).collect();
            let ww = kb.width() / whites.len() as f32;
            for (k, &pw) in whites.iter().enumerate() {
                let r = Rect::from_min_size(pos2(kb.left() + k as f32 * ww, kb.top()), vec2(ww - 0.5, kb.height()));
                p.rect_filled(r, 0.0, if held.contains(&pw) { col } else { crate::theme::g(205) });
            }
            for (k, &pw) in whites.iter().enumerate() {
                let pb = pw + 1;
                if [1, 3, 6, 8, 10].contains(&(pb % 12)) && pb <= 96 {
                    let r = Rect::from_min_size(pos2(kb.left() + (k as f32 + 0.68) * ww, kb.top()), vec2(ww * 0.62, kb.height() * 0.6));
                    p.rect_filled(r, 0.0, if held.contains(&pb) { col } else { crate::theme::g(30) });
                }
            }
            // held notes as names above the keys
            let mut hs: Vec<u8> = held.to_vec();
            hs.sort_unstable();
            let txt = if hs.is_empty() { "No notes held".to_string() } else { hs.iter().map(|&x| name(x)).collect::<Vec<_>>().join("  ") };
            p.text(pos2(inner.left() + 4.0, inner.top() + 10.0), Align2::LEFT_CENTER, txt, egui::FontId::proportional(14.0), if hs.is_empty() { crate::theme::g(120) } else { TEXT() });
            // the latest events, newest at the top
            let lx = inner.left() + inner.width() * 0.66;
            for (k, (pitch, vel, on)) in log.iter().rev().take(8).enumerate() {
                let y = inner.top() + 8.0 + k as f32 * 11.0;
                let line = if *on { format!("{:<4} on   {vel}", name(*pitch)) } else { format!("{:<4} off", name(*pitch)) };
                p.text(pos2(lx, y), Align2::LEFT_CENTER, line, egui::FontId::monospace(10.0), if *on { crate::theme::g(220) } else { crate::theme::g(130) });
            }
        }
        "mod_lfo" | "mod_env" | "mod_expr" | "mod_envmidi" | "mod_shaper" => {
            // the modulator: its wave (two cycles) or a level, and a line at its output now
            let modv = probe.map(|p| p.modv).unwrap_or(0.0);
            // it moves on the audio thread whether or not the screen is redrawn: look again
            // often while it moves, now and then while it rests (it ran only on mouse moves)
            let last_id = Id::new(("mod_last", d.uid));
            let last: f32 = ui.ctx().data(|m| m.get_temp(last_id)).unwrap_or(f32::NAN);
            ui.ctx().data_mut(|m| m.insert_temp(last_id, modv));
            let moving = (modv - last).abs() > 1e-5 || last.is_nan();
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(if moving { 16 } else { 120 }));
            let mid = inner.center().y;
            let half = inner.height() * 0.36;
            p.line_segment([pos2(inner.left(), mid), pos2(inner.right(), mid)], Stroke::new(1.0, crate::theme::g(52)));
            if d.kind == "mod_lfo" {
                let shape = pval(d, "shape").round() as usize;
                let depth = pval(d, "depth") / 100.0;
                let phase0 = pval(d, "phase") as f64 / 360.0;
                let width = pval(d, "width");
                let (jitter, steps, offset) = (pval(d, "jitter"), pval(d, "steps"), pval(d, "offset"));
                let n = inner.width().max(40.0) as usize;
                let pts: Vec<Pos2> = (0..=n)
                    .map(|k| {
                        let ph = k as f64 / n as f64 * 2.0 + phase0;
                        let v = crate::fx4::lfo_wave(shape, ph, width, jitter, steps, offset);
                        pos2(inner.left() + inner.width() * k as f32 / n as f32, mid - v * depth.max(0.05) * half)
                    })
                    .collect();
                p.add(Shape::line(pts, Stroke::new(1.6, col)));
                // a drag on the wave: sideways changes Width, up and down Depth (double-click
                // puts both back)
                // (below the Map bar at the top, which keeps its own clicks)
                let drag_r = Rect::from_min_max(pos2(inner.left(), inner.top() + 24.0), inner.max);
                let resp = ui.interact(drag_r, Id::new(("lfo_drag", d.uid)), Sense::click_and_drag());
                if resp.hovered() || resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
                }
                if resp.dragged() {
                    let dl = resp.drag_delta();
                    let fine = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
                    if let (Some(kw), Some(kd)) = (pidx(d, "width"), pidx(d, "depth")) {
                        if dl.x != 0.0 {
                            edits.push((kw, (width + dl.x / inner.width() * 100.0 * fine).clamp(1.0, 99.0)));
                        }
                        if dl.y != 0.0 {
                            edits.push((kd, (depth * 100.0 - dl.y / half * 50.0 * fine).clamp(0.0, 100.0)));
                        }
                    }
                }
                if resp.double_clicked()
                    && let (Some(kw), Some(kd)) = (pidx(d, "width"), pidx(d, "depth")) {
                        edits.push((kw, 50.0));
                        edits.push((kd, 50.0));
                    }
                resp.on_hover_text("Drag sideways to change Width (where the wave turns), up and down to change Depth. Shift for fine steps; double-click puts both back.");
            } else if d.kind == "mod_shaper" {
                // two cycles of the shape, at its depth
                let shape = pval(d, "shape").round() as usize;
                let depth = pval(d, "depth") / 100.0;
                let pts: Vec<Pos2> = (0..=160).map(|k| pos2(inner.left() + inner.width() * k as f32 / 160.0, mid - crate::fx4::shaper_shape(shape, k as f32 / 80.0) * depth * half)).collect();
                p.add(Shape::line(pts, Stroke::new(1.6, col)));
            } else if d.kind == "mod_envmidi" {
                // the envelope's outline: attack, decay to sustain, hold, release
                let (a, dc, s, r) = (pval(d, "attack"), pval(d, "decay"), pval(d, "sustain") / 100.0, pval(d, "release"));
                let depth = pval(d, "depth") / 100.0;
                let total = (a + dc + r).max(1.0) * 1.4;
                let x = |ms: f32| inner.left() + inner.width() * (ms / total).min(1.0);
                let y = |v: f32| mid - v * depth * half;
                let hold = total - a - dc - r;
                let pts = vec![pos2(x(0.0), y(0.0)), pos2(x(a), y(1.0)), pos2(x(a + dc), y(s)), pos2(x(a + dc + hold), y(s)), pos2(x(total), y(0.0))];
                p.add(Shape::line(pts, Stroke::new(1.6, col)));
            } else {
                // the follower's (or the expression's) level as a bar from the middle line
                let bar = Rect::from_min_max(pos2(inner.left() + 20.0, (mid - modv * half).min(mid)), pos2(inner.right() - 20.0, (mid - modv * half).max(mid)));
                p.rect_filled(bar, 0.0, shade(col, 0.55));
            }
            let y = mid - modv * half;
            p.line_segment([pos2(inner.left(), y), pos2(inner.right(), y)], Stroke::new(1.2, crate::theme::g(255)));
            p.text(pos2(inner.left() + 4.0, inner.bottom() - 3.0), Align2::LEFT_BOTTOM, format!("{:+.0} %", modv * 100.0), egui::FontId::proportional(10.0), crate::theme::g(170));
        }
        "eq_7band" | "eq_1band" => {
            draw_spectrum(&p, inner, scope, sr, -90.0, Color32::from_rgb(110, 150, 190));
            p.line_segment([inner.left_center(), inner.right_center()], Stroke::new(1.0, crate::theme::g(60)));
            let info = d.info();
            let pairs: Vec<(&str, f32)> = info.map(|i| i.params.iter().zip(d.params.iter()).map(|(pi, v)| (pi.id, *v)).collect()).unwrap_or_default();
            let resp = if d.kind == "eq_7band" { soundcraft_dsp::eq7_response(&pairs, &freqs, sr) } else { soundcraft_dsp::eq1_response(&pairs, &freqs, sr) };
            curve(&p, inner, &resp, 24.0, col);
            // draggable band handles
            let bands: &[(&str, &str, &str)] = if d.kind == "eq_7band" {
                &[("low_shelf_freq", "low_shelf_gain", "1"), ("low_mid_freq", "low_mid_gain", "2"), ("mid_freq", "mid_gain", "3"), ("high_mid_freq", "high_mid_gain", "4"), ("high_shelf_freq", "high_shelf_gain", "5")]
            } else {
                &[("freq", "gain", "1")]
            };
            for (fi, gi, lab) in bands {
                let f = pval(d, fi);
                let g = pval(d, gi);
                let c = pos2(f2x(inner, f), inner.center().y - (g / 24.0) * inner.height() * 0.5);
                let hr = Rect::from_center_size(c, vec2(14.0, 14.0));
                let resp = ui.interact(hr, Id::new(("eqh", d.uid, *fi)), Sense::click_and_drag());
                let hot = resp.hovered() || resp.dragged();
                p.circle_filled(c, if hot { 7.0 } else { 6.0 }, if hot { crate::theme::g(255) } else { shade(col, 0.85) });
                p.text(c, Align2::CENTER_CENTER, *lab, egui::FontId::proportional(9.0), crate::theme::on_fill(if hot { crate::theme::g(255) } else { shade(col, 0.85) }));
                if resp.double_clicked() {
                    push_defaults(d, &[*fi, *gi], &mut edits);
                } else if let Some(pp) = crate::widgets::handle_drag(ui, &resp, c) {
                        if let Some(k) = pidx(d, fi) {
                            edits.push((k, x2f(inner, pp.x)));
                        }
                        if let Some(k) = pidx(d, gi) {
                            edits.push((k, ((inner.center().y - pp.y) / (inner.height() * 0.5) * 24.0).clamp(-24.0, 24.0)));
                        }
                    }
                if hot {
                    resp.on_hover_text(format!("{} Hz, {:+.1} dB. Drag to move.", f.round(), g));
                }
            }
        }
        "auto_filter" => {
            draw_spectrum(&p, inner, scope, sr, -90.0, Color32::from_rgb(110, 150, 190));
            let ty = pval(d, "type") as usize;
            let kind = crate::fx::filter_kind(ty);
            let f = pval(d, "freq");
            let q = crate::fx::res_to_q(pval(d, "res"));
            let steep = pval(d, "slope") >= 0.5;
            let (res_v, morph_v) = (pval(d, "res"), (pval(d, "morph") / 100.0).clamp(0.0, 1.0));
            let resp: Vec<f32> = if ty >= 5 {
                // the newer types (DJ, Comb, Resampling, Notch + Low-pass, Vowel)
                freqs.iter().map(|fr| crate::fx::af_extra_db(ty, f, q, res_v, morph_v, steep, sr, *fr).unwrap_or(0.0)).collect()
            } else if ty == 4 {
                // Morph: the low, band and high responses blended as the filter blends them
                let m = (pval(d, "morph") / 100.0).clamp(0.0, 1.0);
                let lp = Coeffs::design(soundcraft_dsp::biquad::FilterType::LowPass, f, q, 0.0, sr);
                let bp = Coeffs::design(soundcraft_dsp::biquad::FilterType::BandPass, f, q, 0.0, sr);
                let hp = Coeffs::design(soundcraft_dsp::biquad::FilterType::HighPass, f, q, 0.0, sr);
                freqs
                    .iter()
                    .map(|fr| {
                        let lin = |c: &Coeffs| 10f32.powf(c.magnitude_db(*fr, sr) / 20.0);
                        let v = crate::fx::morph_mix(m, lin(&lp), lin(&bp), lin(&hp)).max(1e-6);
                        let db = 20.0 * v.log10();
                        if steep { db * 2.0 } else { db }
                    })
                    .collect()
            } else {
                let c = Coeffs::design(kind, f, q, 0.0, sr);
                // (a 24 dB slope is two stages: the response doubled in dB)
                freqs.iter().map(|fr| c.magnitude_db(*fr, sr) * if steep { 2.0 } else { 1.0 }).collect()
            };
            let pts: Vec<Pos2> = resp.iter().enumerate().map(|(i, v)| pos2(inner.left() + i as f32, inner.top() + 10.0 - v.clamp(-48.0, 24.0) / 48.0 * (inner.height() - 14.0))).collect();
            p.add(Shape::line(pts, Stroke::new(1.8, col)));
            let hc = pos2(f2x(inner, f), inner.top() + 10.0 - (pval(d, "res") / 100.0 * 18.0) / 48.0 * (inner.height() - 14.0));
            let hr = Rect::from_center_size(hc, vec2(16.0, 16.0));
            let rsp = ui.interact(hr, Id::new(("afh", d.uid)), Sense::click_and_drag());
            if rsp.double_clicked() {
                push_defaults(d, &["freq", "res"], &mut edits);
            }
            p.circle_filled(hc, 6.0, if rsp.hovered() || rsp.dragged() { crate::theme::g(255) } else { col });
            if let Some(pp) = crate::widgets::handle_drag(ui, &rsp, hc) {
                    if let Some(k) = pidx(d, "freq") {
                        edits.push((k, x2f(inner, pp.x).clamp(26.0, 19900.0)));
                    }
                    if let Some(k) = pidx(d, "res") {
                        let cur = pval(d, "res");
                        edits.push((k, (cur - rsp.drag_delta().y * 0.6).clamp(0.0, 100.0)));
                    }
                }
            rsp.on_hover_text("Drag sideways for frequency, up/down for resonance; double-click resets both");
        }
        "tuner" => {
            let reference = pval(d, "reference").max(1.0);
            let found = crate::fx4::detect_pitch(scope, sr).filter(|(_, c)| *c > 0.6);
            // a cents scale from -50 to +50 with the centre marked
            let bar = Rect::from_min_max(pos2(inner.left() + 10.0, inner.bottom() - 26.0), pos2(inner.right() - 10.0, inner.bottom() - 12.0));
            for k in -5..=5 {
                let x = bar.center().x + k as f32 / 5.0 * bar.width() * 0.5;
                let h = if k == 0 { bar.height() } else if k % 5 == 0 { bar.height() * 0.8 } else { bar.height() * 0.45 };
                p.line_segment([pos2(x, bar.bottom() - h), pos2(x, bar.bottom())], Stroke::new(1.0, crate::theme::g(if k == 0 { 170 } else { 90 })));
            }
            match found {
                Some((f, _)) => {
                    let midi = 69.0 + 12.0 * (f / reference).log2();
                    let note = midi.round();
                    let cents = ((midi - note) * 100.0).clamp(-50.0, 50.0);
                    // (named as everywhere else in AbleCraft: MIDI 60 is C3)
                    let name = crate::widgets::note_name(note.clamp(0.0, 127.0) as u8);
                    let in_tune = cents.abs() < 5.0;
                    let ncol = if in_tune { GREEN } else { col };
                    p.text(pos2(inner.center().x, inner.top() + inner.height() * 0.36), Align2::CENTER_CENTER, name, egui::FontId::proportional(30.0), ncol);
                    p.text(pos2(inner.center().x, inner.top() + inner.height() * 0.62), Align2::CENTER_CENTER, format!("{f:.1} Hz   {cents:+.0} ct"), egui::FontId::proportional(11.0), crate::theme::g(170));
                    let x = bar.center().x + cents / 50.0 * bar.width() * 0.5;
                    p.add(Shape::convex_polygon(vec![pos2(x, bar.top() - 1.0), pos2(x - 5.0, bar.top() - 9.0), pos2(x + 5.0, bar.top() - 9.0)], ncol, Stroke::NONE));
                }
                None => {
                    p.text(pos2(inner.center().x, inner.top() + inner.height() * 0.4), Align2::CENTER_CENTER, "\u{2014}", egui::FontId::proportional(30.0), crate::theme::g(110));
                    p.text(pos2(inner.center().x, inner.top() + inner.height() * 0.62), Align2::CENTER_CENTER, "Play a single note", egui::FontId::proportional(11.0), crate::theme::g(130));
                }
            }
        }
        "spectrum" => {
            draw_spectrum(&p, inner, scope, sr, pval(d, "floor"), col);
            for db in [-12.0, -24.0, -48.0, -72.0] {
                let fl = pval(d, "floor");
                if db > fl {
                    let y = inner.bottom() - (db - fl) / (0.0 - fl) * inner.height();
                    p.text(pos2(inner.right() - 2.0, y).round(), Align2::RIGHT_CENTER, format!("{db}"), egui::FontId::proportional(10.0), crate::theme::g(130));
                }
            }
        }
        "compressor" | "expander_gate" | "maximizer" | "de_esser" => {
            let gr = probe.map(|p| p.gr).unwrap_or(0.0);
            let sq = inner.height();
            let tr = Rect::from_min_size(inner.min, vec2(sq, sq));
            p.rect_stroke(tr, 0.0, Stroke::new(1.0, crate::theme::g(50)), StrokeKind::Inside);
            let lo = -60.0f32;
            let to_pt = |i: f32, o: f32| pos2(tr.left() + (i - lo) / -lo * tr.width(), tr.bottom() - (o - lo) / -lo * tr.height());
            p.line_segment([to_pt(lo, lo), to_pt(0.0, 0.0)], Stroke::new(1.0, crate::theme::g(55)));
            let th = pval(d, "threshold");
            let pts: Vec<Pos2> = (0..=60)
                .map(|k| {
                    let i = lo + k as f32;
                    let o = dynamics_out(d, i);
                    to_pt(i, o.max(lo))
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(1.8, col)));
            let tx = to_pt(th, lo).x;
            p.line_segment([pos2(tx, tr.top()), pos2(tx, tr.bottom())], Stroke::new(1.0, shade(col, 0.5)));
            let rsp = ui.interact(tr, Id::new(("dynh", d.uid)), Sense::click_and_drag());
            if rsp.double_clicked() {
                push_defaults(d, &["threshold"], &mut edits);
            }
            if rsp.dragged()
                && let Some(k) = pidx(d, "threshold") {
                    let info = d.info().map(|i| &i.params[k]);
                    let (mn, mx) = info.map(|p| (p.min, p.max)).unwrap_or((-60.0, 0.0));
                    edits.push((k, (th + rsp.drag_delta().x * 0.25 - rsp.drag_delta().y * 0.25).clamp(mn, mx)));
                }
            rsp.on_hover_text(format!("Threshold {th:.1} dB. Drag to change it; double-click resets it."));
            // gain reduction meter
            let gm = Rect::from_min_max(pos2(tr.right() + 10.0, inner.top()), pos2(tr.right() + 22.0, inner.bottom()));
            p.rect_filled(gm, 0.0, crate::theme::g(30));
            let h = (gr / 24.0).clamp(0.0, 1.0) * gm.height();
            p.rect_filled(Rect::from_min_size(gm.min, vec2(gm.width(), h)), 0.0, Color32::from_rgb(240, 160, 40));
            p.text(pos2(gm.center().x, gm.bottom() + 0.0), Align2::CENTER_BOTTOM, "GR", egui::FontId::proportional(8.0), DIM());
            // the reading beside the meter, inside the display (to its right it ran past the edge)
            let room_right = inner.right() - gm.right() > 40.0;
            let (at, align) = if room_right { (pos2(gm.right() + 6.0, inner.top() + 6.0), Align2::LEFT_CENTER) } else { (pos2(gm.left() - 4.0, inner.top() + 6.0), Align2::RIGHT_CENTER) };
            // (no reduction reads "0.0 dB", not "-0.0 dB")
            let gr_txt = if gr < 0.05 { "0.0 dB".to_string() } else { format!("-{gr:.1} dB") };
            p.text(at, align, gr_txt, tiny(), TEXT());
            // (no Out meter of its own in the display any more: every device shows its output in
            // the meter strip at its right edge, so the display showed it twice)
        }
        "room_reverb" | "plate_reverb" => {
            let pre = pval(d, "pre_delay");
            let decay = pval(d, "decay").max(0.1);
            let size = pval(d, "size") / 100.0;
            let damp = pval(d, "damping");
            let span = (decay * 1.2 + pre / 1000.0).max(0.5);
            let t2x = |t: f32| inner.left() + t / span * inner.width();
            let x0 = t2x(pre / 1000.0);
            p.line_segment([pos2(inner.left() + 2.0, inner.bottom()), pos2(inner.left() + 2.0, inner.top() + 4.0)], Stroke::new(2.0, TEXT()));
            // early reflections
            for k in 0..8 {
                let t = pre / 1000.0 + (k as f32 + 1.0) * 0.012 * (0.4 + size);
                let x = t2x(t);
                let h = (1.0 - k as f32 / 9.0) * inner.height() * 0.6;
                p.line_segment([pos2(x, inner.bottom()), pos2(x, inner.bottom() - h)], Stroke::new(1.0, shade(col, 0.8)));
            }
            let bright = (damp / 20000.0).clamp(0.1, 1.0);
            let pts: Vec<Pos2> = (0..=60)
                .map(|k| {
                    let t = k as f32 / 60.0 * decay;
                    let v = (-6.9 * t / decay).exp();
                    pos2(x0 + t / span * inner.width(), inner.bottom() - v * inner.height() * 0.85)
                })
                .collect();
            let mut fill = pts.clone();
            fill.push(pos2(pts[pts.len() - 1].x, inner.bottom()));
            for pt in &pts {
                p.line_segment([*pt, pos2(pt.x, inner.bottom())], Stroke::new(3.0, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), (30.0 + 40.0 * bright) as u8)));
            }
            p.add(Shape::line(pts, Stroke::new(1.6, col)));
            p.text(inner.right_top() + vec2(-4.0, 6.0), Align2::RIGHT_CENTER, format!("{decay:.2} s"), tiny(), TEXT());
        }
        "mod_delay" | "tempo_echo" => {
            let (tl, trr, fb, pp) = if d.kind == "tempo_echo" {
                let (a, b) = crate::fx::echo_times(&d.params, tempo, crate::fx::Bars::of_len(bar));
                (a, b, pval(d, "feedback") / 100.0, pval(d, "ping_pong") >= 0.5)
            } else {
                let t = pval(d, "time");
                (t, t, (pval(d, "feedback").abs()) / 100.0, false)
            };
            let span = (tl.max(trr) * 6.0).max(200.0);
            let half = inner.height() * 0.5;
            for (row, taps) in echo_taps(tl, trr, fb, pp, span).iter().enumerate() {
                let base = inner.top() + half * (row as f32 + 1.0) - 3.0;
                p.text(pos2(inner.left() + 2.0, base - half * 0.5), Align2::LEFT_CENTER, if row == 0 { "L" } else { "R" }, tiny(), DIM());
                for (at, amp) in taps {
                    let x = inner.left() + 12.0 + at / span * (inner.width() - 14.0);
                    p.line_segment([pos2(x, base), pos2(x, base - amp * (half - 8.0))], Stroke::new(2.0, col));
                }
                p.line_segment([pos2(inner.left() + 12.0, base), pos2(inner.right(), base)], Stroke::new(1.0, crate::theme::g(60)));
            }
            p.text(inner.right_top() + vec2(-4.0, 6.0), Align2::RIGHT_CENTER, format!("{tl:.0} / {trr:.0} ms"), tiny(), TEXT());
        }
        "saturator" | "lofi" => {
            let mid = inner.center();
            let s = inner.height() * 0.45;
            p.line_segment([pos2(mid.x - s, mid.y), pos2(mid.x + s, mid.y)], Stroke::new(1.0, crate::theme::g(50)));
            p.line_segment([pos2(mid.x, mid.y - s), pos2(mid.x, mid.y + s)], Stroke::new(1.0, crate::theme::g(50)));
            if d.kind == "saturator" {
                let drive = soundcraft_dsp::db_to_gain(pval(d, "drive"));
                let bias = pval(d, "bias") / 100.0;
                // the chosen curve, scaled as the device scales it
                let curve = pval(d, "curve").round().max(0.0) as usize;
                let sc = |x: f32| soundcraft_dsp::plugins::harmonic::sat_curve(curve, x);
                let b = bias * 0.5;
                let norm = if curve == 4 { 1.0 } else { 1.0 / (sc(drive + b) - sc(b)).max(0.3) };
                let pts: Vec<Pos2> = (0..=160)
                    .map(|k| {
                        let x = k as f32 / 80.0 - 1.0;
                        let y = (sc(x * drive + b) - sc(b)) * norm;
                        pos2(mid.x + x * s, mid.y - y.clamp(-1.2, 1.2) * s)
                    })
                    .collect();
                p.add(Shape::line(pts, Stroke::new(1.8, col)));
            } else {
                let bits = pval(d, "bits").max(1.0);
                let steps = 2f32.powf(bits.min(8.0)) * 0.5;
                let hold = (48000.0 / pval(d, "sample_rate").max(500.0)).clamp(1.0, 40.0);
                let w = inner.width();
                let mut pts = vec![];
                let n = (w / 2.0) as usize;
                let mut held = 0.0;
                for k in 0..n {
                    let ph = k as f32 / n as f32 * 2.0;
                    if (k as f32 % (hold / 2.0).max(1.0)) < 1.0 {
                        held = ((ph * std::f32::consts::PI).sin() * steps).round() / steps;
                    }
                    pts.push(pos2(inner.left() + k as f32 * 2.0, mid.y - held * s));
                }
                p.add(Shape::line(pts, Stroke::new(1.5, col)));
            }
        }
        "chorus" => {
            // like the original's layout: the sweeps (orange, cyan and - Ensemble - pink), the
            // mode buttons under them, then the high-pass switch and Width (or Offset and Shape)
            let mode = pval(d, "mode").round() as usize;
            let width = pval(d, "spread") / 100.0;
            let shape = pval(d, "shape") / 100.0;
            let offset = pval(d, "offset") / 360.0;
            let rate = pval(d, "rate").max(0.01);
            // the sweeps move only while sound passes through (still otherwise)
            let live = probe.map(|pr| pr.peak > 1e-4).unwrap_or(false);
            // (added up as it goes: by the time AbleCraft had run, a small turn of Rate moved it by many cycles,
            // and it snapped back as the sound stopped - #1848)
            let t = lfo_phase(ui, d.uid, rate, live);
            let wave_r = Rect::from_min_max(inner.min, pos2(inner.right(), inner.bottom() - 36.0));
            let cols = [Color32::from_rgb(255, 180, 80), Color32::from_rgb(70, 200, 215), Color32::from_rgb(240, 110, 150)];
            let voices: Vec<(f32, usize)> = match mode {
                1 => vec![(0.0, 0), (1.0 / 3.0, 1), (2.0 / 3.0, 2)],
                2 => vec![(0.0, 0)],
                _ => vec![(0.0, 0), (0.25 * width, 1)],
            };
            for (ph0, ci) in voices {
                let pts: Vec<Pos2> = (0..=wave_r.width() as usize)
                    .map(|k| {
                        let ph = k as f32 / wave_r.width() * 2.0 + ph0 - t;
                        let v = if mode == 2 { crate::fx4::chorus_wave(ph, shape) } else { (ph * std::f32::consts::TAU).sin() };
                        pos2(wave_r.left() + k as f32, wave_r.center().y - v * wave_r.height() * 0.38)
                    })
                    .collect();
                p.add(Shape::line(pts, Stroke::new(2.0, cols[ci])));
                if mode == 2 && offset > 0.001 {
                    // the other side, Offset later
                    let pts: Vec<Pos2> = (0..=wave_r.width() as usize).map(|k| {
                        let ph = k as f32 / wave_r.width() * 2.0 + offset - t;
                        pos2(wave_r.left() + k as f32, wave_r.center().y - crate::fx4::chorus_wave(ph, shape) * wave_r.height() * 0.38)
                    }).collect();
                    p.add(Shape::line(pts, Stroke::new(1.2, shade(cols[0], 0.6))));
                }
            }
            // the mode buttons
            let bw = (inner.width() - 8.0) / 3.0;
            let by = wave_r.bottom() + 4.0;
            for (k, name) in crate::fx4::CHORUS_MODES.iter().enumerate() {
                let br = Rect::from_min_size(pos2(inner.left() + 2.0 + k as f32 * (bw + 2.0), by), vec2(bw, 15.0));
                let on = mode == k;
                // (each named by its mode, and picked when it is the one on - all three wore the
                // high-pass switch's name: #819)
                let resp = crate::craftpress::press(ui, Id::new(("chmode", d.uid, k)), br, name, crate::craftpress::Kind::Button, Some(on), false);
                p.rect_filled(br, crate::theme::rr(1.0), if on { col } else { crate::theme::g(24) });
                p.rect_stroke(br, crate::theme::rr(1.0), Stroke::new(1.0, col), StrokeKind::Inside);
                p.text(br.center(), Align2::CENTER_CENTER, *name, egui::FontId::proportional(11.0), if on { crate::theme::btn_text(col) } else { col });
                if resp.clicked()
                    && let Some(i) = pidx(d, "mode") {
                        edits.push((i, k as f32));
                    }
            }
            // one line under the buttons: the high-pass switch and its frequency, then Width
            // (Offset and Shape in Vibrato)
            let ry = by + 17.0;
            let hp_on = pval(d, "hp_on") >= 0.5;
            let sw = Rect::from_min_size(pos2(inner.left() + 3.0, ry + 2.0), vec2(9.0, 9.0));
            let sresp = crate::craftpress::press_sense(ui, Id::new(("chhp", d.uid)), sw.expand(3.0), "High-pass on what goes into the chorus (keeps the low end clean)", Sense::click());
            p.rect_filled(sw, 0.0, if hp_on { col } else { crate::theme::g(60) });
            if sresp.clicked()
                && let Some(i) = pidx(d, "hp_on") {
                    edits.push((i, if hp_on { 0.0 } else { 1.0 }));
                }
            sresp.on_hover_text("High-pass on what goes into the chorus (keeps the low end clean)");
            p.text(pos2(inner.left() + 16.0, ry + 6.5), Align2::LEFT_CENTER, format!("{:.1} Hz", pval(d, "hp_freq")), tiny(), if hp_on { col } else { DIM() });
            let lx = inner.left() + inner.width() * 0.4;
            let pair = |x: f32, name: &str, val: String| {
                p.text(pos2(x, ry + 6.5), Align2::LEFT_CENTER, name, tiny(), DIM());
                p.text(pos2(x + 42.0, ry + 6.5), Align2::LEFT_CENTER, val, tiny(), col);
            };
            if mode == 2 {
                pair(lx, "Offset", format!("{:.1}°", pval(d, "offset")));
                pair(lx + 100.0, "Shape", format!("{:.1} %", pval(d, "shape")));
            } else {
                pair(lx, "Width", format!("{:.0} %", pval(d, "spread")));
            }
            if live {
                ui.ctx().request_repaint();
            }
        }
        "flanger" | "phaser" | "auto_pan" | "ring_mod" => {
            let rate = match d.kind.as_str() {
                "auto_pan" => soundcraft_dsp::plugins::auto_pan::lfo_hz(pval(d, "rate"), (pval(d, "link_tempo") >= 0.5).then_some(tempo), pval(d, "duration") as usize, bar) as f32,
                "ring_mod" => pval(d, "mod_rate"),
                _ => pval(d, "rate"),
            }
            .max(0.01);
            let depth = match d.kind.as_str() {
                "auto_pan" => pval(d, "width") / 100.0,
                "ring_mod" => pval(d, "mod_depth") / 100.0,
                _ => pval(d, "depth") / 100.0,
            };
            // (the Auto Pan's waveforms are numbered its own way - #1627)
            let wave = |ph: f32| if d.kind == "auto_pan" { crate::fx::auto_pan_wave(pval(d, "waveform") as usize, ph) } else { crate::fx::lfo_value(0, ph, 0.0) };
            let cycles = 2.0;
            // the cursor moves only while sound passes through, and stays where it stopped
            // (it ran on the clock before, so the pan kept sweeping after playback stopped)
            let moving = probe.is_some_and(|pr| pr.peak > 1e-4);
            let phase = lfo_phase(ui, d.uid, rate / cycles, moving);
            let pts: Vec<Pos2> = (0..inner.width() as usize)
                .map(|k| {
                    let ph = k as f32 / inner.width() * cycles;
                    let v = wave(ph);
                    pos2(inner.left() + k as f32, inner.center().y - v * depth * inner.height() * 0.42)
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(1.6, col)));
            let x = inner.left() + phase * inner.width();
            p.line_segment([pos2(x, inner.top()), pos2(x, inner.bottom())], Stroke::new(1.0, crate::theme::ga(255, 60)));
            p.text(inner.right_top() + vec2(-4.0, 6.0), Align2::RIGHT_CENTER, format!("{rate:.2} Hz"), tiny(), TEXT());
            if moving {
                ui.ctx().request_repaint();
            }
        }
        "stereo_utility" => {
            let width = pval(d, "width") / 100.0 * if pval(d, "mono") >= 0.5 { 0.0 } else { 1.0 };
            let bal = pval(d, "balance") / 50.0;
            let c = inner.center() + vec2(bal * inner.width() * 0.3, 0.0);
            let rx = (inner.width() * 0.12 * width.min(4.0)).max(2.0).min(inner.width() * 0.48);
            let ry = inner.height() * 0.4;
            let pts: Vec<Pos2> = (0..=48).map(|k| {
                let a = k as f32 / 48.0 * std::f32::consts::TAU;
                pos2(c.x + a.cos() * rx, c.y + a.sin() * ry)
            }).collect();
            p.add(Shape::line(pts, Stroke::new(1.6, col)));
            p.text(inner.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, "L", tiny(), DIM());
            p.text(inner.right_center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER, "R", tiny(), DIM());
            p.text(inner.center_bottom() - vec2(0.0, 6.0), Align2::CENTER_CENTER, format!("Width {:.0}%", width * 100.0), tiny(), TEXT());
        }
        "subtractive_synth" => {
            // amp envelope on the left, filter curve on the right
            let half = Rect::from_min_max(inner.min, pos2(inner.center().x - 4.0, inner.bottom()));
            let a = pval(d, "amp_attack");
            let dcy = pval(d, "amp_decay");
            let s = pval(d, "amp_sustain") / 100.0;
            let rel = pval(d, "amp_release");
            let total = a + dcy + rel + 300.0;
            let x = |ms: f32| half.left() + ms / total * half.width();
            let y = |v: f32| half.bottom() - v * (half.height() - 6.0);
            let pts = [pos2(x(0.0), y(0.0)), pos2(x(a), y(1.0)), pos2(x(a + dcy), y(s)), pos2(x(a + dcy + 300.0), y(s)), pos2(x(total), y(0.0))];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], Stroke::new(1.8, col));
            }
            for pt in &pts[1..4] {
                p.circle_filled(*pt, 3.0, crate::theme::g(255));
            }
            p.text((half.left_top() + vec2(4.0, 8.0)).round(), Align2::LEFT_CENTER, "Amp", small(), crate::theme::g(170));
            let fr = Rect::from_min_max(pos2(inner.center().x + 4.0, inner.top()), inner.max);
            grid_freq(&p, fr);
            let c = Coeffs::design(soundcraft_dsp::biquad::FilterType::LowPass, pval(d, "cutoff"), 0.5 + pval(d, "resonance") / 100.0 * 8.0, 0.0, sr);
            let pts: Vec<Pos2> = (0..fr.width() as usize)
                .map(|k| {
                    let f = x2f(fr, fr.left() + k as f32);
                    let v = c.magnitude_db(f, sr).clamp(-48.0, 18.0);
                    pos2(fr.left() + k as f32, fr.top() + 12.0 - v / 48.0 * (fr.height() - 14.0))
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(1.8, col)));
            p.text((fr.left_top() + vec2(4.0, 8.0)).round(), Align2::LEFT_CENTER, "Filter", small(), crate::theme::g(170));
        }
        "drum_synth" => {
            const PADS: [(&str, u8); 12] = [
                ("Kick", 36), ("Snare", 38), ("Clap", 39), ("Rim", 37),
                ("Closed Hat", 42), ("Open Hat", 46), ("Crash", 49), ("Ride", 51),
                ("Low Tom", 45), ("Mid Tom", 47), ("High Tom", 50), ("Floor Tom", 41),
            ];
            let cols = 4;
            let rows = 3;
            let pw = inner.width() / cols as f32;
            let ph = inner.height() / rows as f32;
            for (i, (name, note)) in PADS.iter().enumerate() {
                let rr = (rows - 1 - i / cols) as f32;
                let pr = Rect::from_min_size(pos2(inner.left() + (i % cols) as f32 * pw, inner.top() + rr * ph), vec2(pw, ph)).shrink(1.5);
                let resp = crate::craftpress::press_sense(ui, Id::new(("pad", d.uid, i)), pr, name, Sense::CLICK);
                let down = resp.is_pointer_button_down_on();
                p.rect_filled(pr, crate::theme::rr(2.0), if down { ACCENT() } else if resp.hovered() { PANEL3() } else { PANEL2() });
                p.text(pr.center() - vec2(0.0, 4.0), Align2::CENTER_CENTER, *name, tiny(), if down { crate::theme::btn_text(ACCENT()) } else { TEXT() });
                p.text(pr.center() + vec2(0.0, 7.0), Align2::CENTER_CENTER, note_name(*note), egui::FontId::proportional(9.0), if down { crate::theme::btn_text(ACCENT()) } else { DIM() });
                if resp.drag_started() || resp.clicked() && !resp.drag_stopped() {
                    // handled through press/release below
                }
                if ui.input(|i| i.pointer.primary_pressed()) && resp.hovered() {
                    live.push((*note, true));
                    ui.data_mut(|m| m.insert_temp(Id::new(("pad_down", d.uid)), *note));
                }
            }
            // the pressed pad's note ends wherever the button comes up - dragged off the pad, or
            // off the device (a release only over the pad left it held)
            if ui.input(|i| i.pointer.primary_released()) {
                let key = Id::new(("pad_down", d.uid));
                if let Some(note) = ui.data_mut(|m| m.remove_temp::<u8>(key)) {
                    live.push((note, false));
                }
            }
        }
        _ => {}
    }
    edits
}

/// The Tuner names the note it hears as the rest of AbleCraft does: 440 Hz is A3, as MIDI 69 is
/// on the keyboards and in the MIDI Monitor (it said A4) (#528).
#[cfg(test)]
mod tuner_name_tests {
    use super::*;

    #[test]
    fn the_tuner_names_440_hz_a3() {
        let d = crate::model::Device::new(1, "tuner").unwrap();
        let sr = 48_000.0f32;
        let probe = crate::engine::Probe { scope: (0..4096).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / sr).sin() * 0.5).collect(), ..Default::default() };
        let mut h = crate::testui::Harness::new(400.0, 300.0);
        let area = h.area;
        let mut view = |ui: &mut egui::Ui| {
            let _ = device_display(ui, area, &d, Some(&probe), sr, (120.0, 4.0), &mut Vec::new());
        };
        h.frame(vec![], &mut view);
        assert!(h.shows(&crate::widgets::note_name(69)), "{}: {:?}", crate::widgets::note_name(69), h.painted);
        assert!(h.shows("A3"), "{:?}", h.painted);
    }
}

/// The Auto Pan's display runs at the device's own speed: by Rate and Duration, and with Link to
/// Tempo by the song's tempo and time signature (#1301).
#[cfg(test)]
mod auto_pan_rate_tests {
    use crate::app::App;
    use crate::model::TrackKind;

    #[test]
    fn the_auto_pans_display_says_the_speed_heard() {
        for (sets, tempo, sig, says) in [
            (&[][..], 100.0, (4, 4), "0.50 Hz"),
            (&[("duration", 2.0)][..], 100.0, (4, 4), "2.00 Hz"),
            (&[("link_tempo", 1.0)][..], 60.0, (4, 4), "0.25 Hz"),
            (&[("link_tempo", 1.0), ("rate", 200.0)][..], 90.0, (3, 4), "0.50 Hz"),
        ] {
            let mut app = App::for_tests();
            app.song.tempo = tempo;
            (app.song.sig_num, app.song.sig_den) = sig;
            let t = app.song.add_track(TrackKind::Audio, 0);
            let mut d = app.song.device("auto_pan").unwrap();
            for (id, v) in sets {
                d.set(id, *v);
            }
            let h = crate::testui::shown_devices(&mut app, t, vec![d], 300.0);
            assert!(h.shows(says), "{sets:?} at {tempo} in {sig:?} is {says}: {:?}", h.painted);
        }
    }
}

/// A Drum Synth pad pressed, then dragged off the device and let go there: its note still ends
/// (a release only over the pad left the note held) (#174).
#[cfg(test)]
mod drum_pad_release_tests {
    use super::*;

    #[test]
    fn a_pad_let_go_off_the_device_ends_its_note() {
        let d = crate::model::Device::new(1, "drum_synth").unwrap();
        let mut h = crate::testui::Harness::new(600.0, 400.0);
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
        let mut live: Vec<(u8, bool)> = Vec::new();
        let mut view = |ui: &mut egui::Ui| {
            let _ = device_display(ui, area, &d, None, 48_000.0, (120.0, 4.0), &mut live);
        };
        h.frame(vec![], &mut view);
        let pad = h.rect_of(egui::Id::new(("pad", d.uid, 0usize))).expect("the first pad");
        let off = pos2(550.0, 350.0);
        let button = crate::testui::button;
        h.frame(vec![egui::Event::PointerMoved(pad.center())], &mut view);
        h.frame(vec![button(pad.center(), true)], &mut view);
        h.frame(vec![egui::Event::PointerMoved(off)], &mut view);
        h.frame(vec![button(off, false)], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        let on: Vec<u8> = live.iter().filter(|e| e.1).map(|e| e.0).collect();
        let off: Vec<u8> = live.iter().filter(|e| !e.1).map(|e| e.0).collect();
        assert_eq!(on.len(), 1, "the pad played: {live:?}");
        assert_eq!(off, on, "and its note ended: {live:?}");
    }
}

/// The Chorus's mode buttons are named by their modes for screen readers, the mode on picked
/// (#819: all three wore the high-pass switch's name).
#[cfg(test)]
mod chorus_mode_names_tests {
    use crate::app::App;
    use crate::model::TrackKind;

    #[test]
    fn each_chorus_mode_button_has_its_own_name() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Audio, 0);
        let mut ch = app.song.device("chorus").unwrap();
        ch.set("mode", 1.0);
        let h = crate::testui::shown_devices(&mut app, t, vec![ch], 420.0);
        for m in crate::fx4::CHORUS_MODES {
            assert!(h.find(m).is_some(), "{m} is named: {:?}", h.labels());
        }
        assert!(h.picked.iter().any(|p| p == "Ensemble"), "the mode on is picked: {:?}", h.picked);
        assert!(!h.picked.iter().any(|p| p == "Classic" || p == "Vibrato"), "the others aren't: {:?}", h.picked);
    }
}
