//! Line icons in the Craft apps' style: a 24-unit grid, round 2-unit strokes, drawn from SVG
//! path data so they stay crisp at every size and take any colour. The path reader and the
//! drawing code are borrowed from AudioCraft's `lucide.rs` (the person's own app, MIT); the
//! metronome, follow and folder shapes come from there too. The other drawings are AbleCraft's
//! own, made on the same grid in the same style.

use egui::{Color32, Pos2, Rect, Shape, Stroke, pos2};

/// One icon: SVG path strings and circles (cx, cy, r) on a 24×24 grid.
pub struct Def {
    pub paths: &'static [&'static str],
    pub circles: &'static [(f32, f32, f32)],
}

macro_rules! def {
    ($name:ident, [$($p:expr),* $(,)?]) => {
        pub const $name: Def = Def { paths: &[$($p),*], circles: &[] };
    };
    ($name:ident, [$($p:expr),* $(,)?], [$($c:expr),* $(,)?]) => {
        pub const $name: Def = Def { paths: &[$($p),*], circles: &[$($c),*] };
    };
}

// ---- browser sidebar and Settings tabs
// four books leaning on a shelf (All)
def!(LIBRARY, ["M4 4v16", "M8 4v16", "M12 4v16", "m16 4.5 4 15"]);
// two beamed notes (Sounds)
def!(MUSIC, ["M9 18V5l12-2v13"], [(6.0, 18.0, 3.0), (18.0, 16.0, 3.0)]);
// a wide drum seen from the side (Drums)
def!(DRUM, ["M2 9a10 3.5 0 1 0 20 0a10 3.5 0 1 0-20 0", "M2 9v6c0 1.9 4.5 3.5 10 3.5s10-1.6 10-3.5V9", "M12 12.5v6"]);
// a keyboard: a wide case with keys along its front (Instruments, Computer MIDI Keyboard)
def!(PIANO, ["M3 6h18a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1Z", "M2 11h20", "M6 11v4", "M10 11v4", "M14 11v4", "M18 11v4"]);
// level bars (Audio Effects)
def!(BARS, ["M2 11v2", "M6 8v8", "M10 4v16", "M14 7v10", "M18 9v6", "M22 11v2"]);
// three sliders (MIDI Effects)
def!(SLIDERS, ["M21 4h-7", "M10 4H3", "M21 12h-9", "M8 12H3", "M21 20h-5", "M12 20H3", "M14 2v4", "M8 10v4", "M16 18v4"]);
// two ramps rising and falling (Modulators)
def!(WAVE, ["M2 18V6l9 12V6l9 12V6"]);
// brackets (Script Devices)
def!(CODE, ["m16 18 6-6-6-6", "m8 6-6 6 6 6"]);
// a plug lying on its side: cable, body, two pins (Plug-Ins)
def!(PLUG, ["M2 12h4", "M6 7h8a3 3 0 0 1 3 3v4a3 3 0 0 1-3 3H6Z", "M17 9.5h5", "M17 14.5h5"]);
// a square with a play triangle (Clips)
def!(CLIP, ["M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z", "m10 8 6 4-6 4Z"]);
// a waveform in a wide frame (Samples)
def!(SAMPLE, ["M3 5h18a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1Z", "M6 11v2", "M9 8v8", "M12 10v4", "M15 7v10", "M18 10.5v3"]);
// two swinging lines (Grooves)
def!(GROOVE, ["M3 9c1.5-2 3-2 4.5 0s3 2 4.5 0 3-2 4.5 0 3 2 4.5 0", "M3 15c1.5-2 3-2 4.5 0s3 2 4.5 0 3-2 4.5 0 3 2 4.5 0"]);
// a tuning fork lying on its side (Tunings)
def!(TUNING, ["M22 7h-8a5 5 0 0 0 0 10h8", "M9 12H2"]);
// a page layout (Templates)
def!(TEMPLATE, ["M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z", "M3 9h18", "M9 9v12"]);
// a stack of two frames (Packs)
def!(PACKAGE, ["M3 8h14v13H3Z", "M7 8V4h14v13h-4"]);
// a person (User Library)
def!(USER, ["M4 21a8 8 0 0 1 16 0"], [(12.0, 8.0, 4.5)]);
// a cloud (Cloud)
def!(CLOUD, ["M17.5 19H7a5 5 0 1 1 1-9.9A6 6 0 0 1 19.4 11 4 4 0 0 1 17.5 19Z"]);
// a shopping bag (Sample Store)
def!(BAG, ["M5 7h14l1.2 14H3.8Z", "M8.5 10V6a3.5 3.5 0 0 1 7 0v4"]);
// a pad controller (Controller)
def!(CONTROLLER, ["M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1Z", "M7 9h2", "M7 13h2", "M13 9h4v6h-4Z"]);
// AudioCraft: folder / folder-open
def!(FOLDER, ["M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"]);
def!(FOLDER_PLUS, ["M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z", "M12 10v6", "M9 13h6"]);
// a screen (Display & Input)
def!(MONITOR, ["M5 4h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2Z", "M8 21h8", "M12 17v4"]);
// a palette (Theme & Colors)
def!(PALETTE, ["M12 3a9 9 0 0 0 0 18c1.1 0 2-.9 2-2 0-.5-.2-1-.5-1.3-.3-.4-.5-.8-.5-1.3 0-1.1.9-2 2-2h2.4A4.6 4.6 0 0 0 21 9.8C21 6 17 3 12 3Z"], [(7.5, 11.0, 1.2), (10.5, 7.0, 1.2), (15.0, 7.5, 1.2)]);
// a speaker (Audio)
def!(SPEAKER, ["M11 5 6 9H3v6h3l5 4Z", "M15.5 8.5a5 5 0 0 1 0 7", "M19 5a10 10 0 0 1 0 14"]);
// a record button (Record, Warp & Launch; Session Record)
def!(RECORD, [], [(12.0, 12.0, 9.0), (12.0, 12.0, 3.5)]);

// ---- list rows
// a page with lines (Presets)
def!(PRESET, ["M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8l6 6v12a2 2 0 0 1-2 2Z", "M14 2v6h6", "M8 13h8", "M8 17h5"]);
// a Set: a grid of tracks and scenes
def!(SET, ["M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z", "M3 9h18", "M3 15h18", "M9 3v18"]);
// a drum kit's pads
def!(KIT, ["M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z", "M12 3v18", "M3 12h18"]);

// ---- control bar
// AudioCraft: metronome
def!(METRONOME, ["M9.5 3h5L19 21H5Z", "M8 16h8", "m12 16 6-10"]);
// an arrow running ahead of a dashed trail (Follow)
def!(FOLLOW, ["M2 12h10", "m8 8 4 4-4 4", "M15.5 12h2", "M20.5 12h1.5"]);
// a rounded frame closing on an arrow at its foot (Loop)
def!(LOOP, ["M9 18H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-6", "m15.5 15-3 3 3 3"]);
// a plus (MIDI Arrangement Overdub)
def!(PLUS, ["M12 5v14", "M5 12h14"]);
// two automation points joined by a line (Automation Arm)
def!(AUTOMATION, ["M7.8 16.2 16.2 7.8"], [(6.0, 18.0, 2.5), (18.0, 6.0, 2.5)]);
// an arrow pointing back (Back to Arrangement)
def!(BACK, ["M20 12H5", "m10 7-5 5 5 5"]);
// a dashed frame (Capture MIDI)
def!(CAPTURE, ["M3 7V3h4", "M17 3h4v4", "M21 17v4h-4", "M7 21H3v-4", "M11 3h2", "M11 21h2", "M3 11v2", "M21 11v2"]);
// a pencil over a line (Draw Mode)
def!(PENCIL, ["M16 2.5a2.4 2.4 0 1 1 3.4 3.4L8.5 16.8 4 18l1.2-4.5Z", "m14.5 4 3.4 3.4", "M3 22h18"]);
// punch-in / punch-out: a step down into, or up out of, a range (as the original draws them)
def!(PUNCH_IN, ["M2 7h7l5 10h8"]);
def!(PUNCH_OUT, ["M2 17h8l5-10h7"]);
// a ring (Session Record)
def!(RING, [], [(12.0, 12.0, 8.0)]);
// a gear (Settings)
def!(SETTINGS, ["M12 2v3", "M12 19v3", "M2 12h3", "M19 12h3", "m4.9 4.9 2.1 2.1", "m17 17 2.1 2.1", "m4.9 19.1 2.1-2.1", "m17 7 2.1-2.1"], [(12.0, 12.0, 4.5)]);
// a floppy disk (Save Preset)
def!(SAVE, ["M5 3h11l5 5v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z", "M7 3v5h8", "M7 21v-7h10v7"]);
// two arrows swapping (Hot-Swap)
def!(SWAP, ["m16 3 4 4-4 4", "M20 7H4", "m8 21-4-4 4-4", "M4 17h16"]);
// three dots in a row (More)
def!(MORE, [], [(5.0, 12.0, 1.2), (12.0, 12.0, 1.2), (19.0, 12.0, 1.2)]);
// headphones: a band over two ear cups (Preview)
def!(HEADPHONES, ["M4 15v-3a8 8 0 0 1 16 0v3", "M4 14h3v7H5a1 1 0 0 1-1-1Z", "M20 14h-3v7h2a1 1 0 0 0 1-1Z"]);
// a padlock (Lock Envelopes)
def!(LOCK, ["M6 11h12a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1v-8a1 1 0 0 1 1-1Z", "M8 11V7a4 4 0 0 1 8 0v4"]);
// arrows left / right (Previous / Next Locator)
def!(ARROW_LEFT, ["M19 12H5", "m11 6-6 6 6 6"]);
def!(ARROW_RIGHT, ["M5 12h14", "m13 6 6 6-6 6"]);
// a window (open a plug-in's own window)
def!(WINDOW, ["M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z", "M3 8h18"]);
// a speech bubble with three dots (Settings > MCP: AI assistants)
def!(ASSISTANT, ["M4 4h16a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H10l-5 4v-4H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1Z"], [(8.0, 10.0, 1.1), (12.0, 10.0, 1.1), (16.0, 10.0, 1.1)]);
// a circular arrow turning back (Reset to Defaults)
def!(RESET, ["M4 12a8 8 0 1 0 2.4-5.7", "M4 4v4h4"]);
// a clock face with an arrow turning back (the History panel)
def!(HISTORY, ["M3 12a9 9 0 1 0 2.6-6.4", "M3 4v4h4", "M12 8v4l3 2"]);

/// Draws `d` centred in `r` (a square of the shorter side) in `col`.
pub fn draw(p: &egui::Painter, r: Rect, d: &Def, col: Color32) {
    let side = r.width().min(r.height());
    let s = side / 24.0;
    let o = r.center() - egui::vec2(12.0 * s, 12.0 * s);
    let map = |x: f32, y: f32| pos2(o.x + x * s, o.y + y * s);
    let stroke = Stroke::new((2.0 * s).max(1.2), col);
    for path in d.paths {
        for (pts, closed) in parse(path) {
            let pts: Vec<Pos2> = pts.into_iter().map(|q| map(q.x, q.y)).collect();
            if pts.len() < 2 {
                continue;
            }
            if closed {
                p.add(Shape::closed_line(pts, stroke));
            } else {
                p.add(Shape::line(pts, stroke));
            }
        }
    }
    for (cx, cy, cr) in d.circles {
        // tiny circles are dots: filled, so they still show at small sizes
        if *cr <= 1.5 {
            p.circle_filled(map(*cx, *cy), (cr * s).max(1.0), col);
        } else {
            p.circle_stroke(map(*cx, *cy), cr * s, stroke);
        }
    }
}

/// The icon for a browser sidebar entry (sections and places), if it has one.
pub fn for_place(name: &str) -> &'static Def {
    match name {
        "All" => &LIBRARY,
        "Sounds" => &MUSIC,
        "Drums" => &DRUM,
        "Instruments" => &PIANO,
        "Audio Effects" => &BARS,
        "MIDI Effects" => &SLIDERS,
        "Modulators" => &WAVE,
        "Script Devices" => &CODE,
        "Plug-Ins" => &PLUG,
        "Clips" => &CLIP,
        "Samples" => &SAMPLE,
        "Grooves" => &GROOVE,
        "Tunings" => &TUNING,
        "Templates" => &TEMPLATE,
        "Packs" => &PACKAGE,
        "Sample Store" => &BAG,
        "Cloud" => &CLOUD,
        "Controller" => &CONTROLLER,
        "User Library" => &USER,
        "Add Folder..." => &FOLDER_PLUS,
        _ => &FOLDER,
    }
}

/// Splits an SVG path into polylines (24-unit coordinates) with whether each is closed.
/// Supports M L H V Z C S Q T A in both cases, implicit repeats included. (AudioCraft)
pub fn parse(d: &str) -> Vec<(Vec<Pos2>, bool)> {
    let toks = tokens(d);
    let mut out: Vec<(Vec<Pos2>, bool)> = vec![];
    let mut cur: Vec<Pos2> = vec![];
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    // last control point for S/T
    let mut last_c: Option<(f32, f32)> = None;
    let mut i = 0;
    let mut cmd = 'M';
    let num = |i: &mut usize| -> Option<f32> {
        match toks.get(*i) {
            Some(Tok::Num(v)) => {
                *i += 1;
                Some(*v)
            }
            _ => None,
        }
    };
    let flush = |cur: &mut Vec<Pos2>, out: &mut Vec<(Vec<Pos2>, bool)>, closed: bool| {
        if cur.len() >= 2 {
            out.push((std::mem::take(cur), closed));
        } else {
            cur.clear();
        }
    };
    while i < toks.len() {
        if let Tok::Cmd(c) = toks[i] {
            cmd = c;
            i += 1;
            if c == 'Z' || c == 'z' {
                flush(&mut cur, &mut out, true);
                x = sx;
                y = sy;
                last_c = None;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        let (bx, by) = if rel { (x, y) } else { (0.0, 0.0) };
        match cmd.to_ascii_uppercase() {
            'M' => {
                let (Some(a), Some(b)) = (num(&mut i), num(&mut i)) else { break };
                flush(&mut cur, &mut out, false);
                x = bx + a;
                y = by + b;
                sx = x;
                sy = y;
                cur.push(pos2(x, y));
                // further pairs are line-tos
                cmd = if rel { 'l' } else { 'L' };
                last_c = None;
            }
            'L' => {
                let (Some(a), Some(b)) = (num(&mut i), num(&mut i)) else { break };
                x = bx + a;
                y = by + b;
                cur.push(pos2(x, y));
                last_c = None;
            }
            'H' => {
                let Some(a) = num(&mut i) else { break };
                x = bx + a;
                cur.push(pos2(x, y));
                last_c = None;
            }
            'V' => {
                let Some(b) = num(&mut i) else { break };
                y = (if rel { y } else { 0.0 }) + b;
                cur.push(pos2(x, y));
                last_c = None;
            }
            'C' | 'S' => {
                let smooth = cmd.eq_ignore_ascii_case(&'S');
                let (c1x, c1y) = if smooth {
                    match last_c {
                        Some((lx, ly)) => (2.0 * x - lx, 2.0 * y - ly),
                        None => (x, y),
                    }
                } else {
                    let (Some(a), Some(b)) = (num(&mut i), num(&mut i)) else { break };
                    (bx + a, by + b)
                };
                let (Some(c), Some(d2), Some(e), Some(f)) = (num(&mut i), num(&mut i), num(&mut i), num(&mut i)) else { break };
                let (c2x, c2y, ex, ey) = (bx + c, by + d2, bx + e, by + f);
                if cur.is_empty() {
                    cur.push(pos2(x, y));
                }
                for k in 1..=12 {
                    let t = k as f32 / 12.0;
                    let u = 1.0 - t;
                    let px = u * u * u * x + 3.0 * u * u * t * c1x + 3.0 * u * t * t * c2x + t * t * t * ex;
                    let py = u * u * u * y + 3.0 * u * u * t * c1y + 3.0 * u * t * t * c2y + t * t * t * ey;
                    cur.push(pos2(px, py));
                }
                last_c = Some((c2x, c2y));
                x = ex;
                y = ey;
            }
            'Q' | 'T' => {
                let smooth = cmd.eq_ignore_ascii_case(&'T');
                let (qx, qy) = if smooth {
                    match last_c {
                        Some((lx, ly)) => (2.0 * x - lx, 2.0 * y - ly),
                        None => (x, y),
                    }
                } else {
                    let (Some(a), Some(b)) = (num(&mut i), num(&mut i)) else { break };
                    (bx + a, by + b)
                };
                let (Some(e), Some(f)) = (num(&mut i), num(&mut i)) else { break };
                let (ex, ey) = (bx + e, by + f);
                if cur.is_empty() {
                    cur.push(pos2(x, y));
                }
                for k in 1..=10 {
                    let t = k as f32 / 10.0;
                    let u = 1.0 - t;
                    cur.push(pos2(u * u * x + 2.0 * u * t * qx + t * t * ex, u * u * y + 2.0 * u * t * qy + t * t * ey));
                }
                last_c = Some((qx, qy));
                x = ex;
                y = ey;
            }
            'A' => {
                let (Some(rx), Some(ry), Some(rot), Some(large), Some(sweep), Some(e), Some(f)) =
                    (num(&mut i), num(&mut i), num(&mut i), num(&mut i), num(&mut i), num(&mut i), num(&mut i))
                else {
                    break;
                };
                let (ex, ey) = (bx + e, by + f);
                if cur.is_empty() {
                    cur.push(pos2(x, y));
                }
                arc(&mut cur, (x, y), (ex, ey), rx, ry, rot, large != 0.0, sweep != 0.0);
                x = ex;
                y = ey;
                last_c = None;
            }
            _ => {
                i += 1;
            }
        }
    }
    flush(&mut cur, &mut out, false);
    out
}

/// An SVG elliptical arc as points (endpoint to centre parameterisation, SVG spec F.6.5).
#[allow(clippy::too_many_arguments)]
fn arc(out: &mut Vec<Pos2>, (x1, y1): (f32, f32), (x2, y2): (f32, f32), rx: f32, ry: f32, rot_deg: f32, large: bool, sweep: bool) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-6 || ry < 1e-6 || ((x1 - x2).abs() < 1e-6 && (y1 - y2).abs() < 1e-6) {
        out.push(pos2(x2, y2));
        return;
    }
    let phi = rot_deg.to_radians();
    let (cp, sp) = (phi.cos(), phi.sin());
    let dx = (x1 - x2) / 2.0;
    let dy = (y1 - y2) / 2.0;
    let x1p = cp * dx + sp * dy;
    let y1p = -sp * dx + cp * dy;
    let lam = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lam > 1.0 {
        rx *= lam.sqrt();
        ry *= lam.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let mut co = if den > 0.0 { (num / den).max(0.0).sqrt() } else { 0.0 };
    if large == sweep {
        co = -co;
    }
    let cxp = co * rx * y1p / ry;
    let cyp = -co * ry * x1p / rx;
    let cx = cp * cxp - sp * cyp + (x1 + x2) / 2.0;
    let cy = sp * cxp + cp * cyp + (y1 + y2) / 2.0;
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let t1 = ang(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dt = ang((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry);
    if !sweep && dt > 0.0 {
        dt -= std::f32::consts::TAU;
    } else if sweep && dt < 0.0 {
        dt += std::f32::consts::TAU;
    }
    let steps = ((dt.abs() / std::f32::consts::TAU) * 32.0).ceil().max(2.0) as usize;
    for k in 1..=steps {
        let t = t1 + dt * k as f32 / steps as f32;
        let (ct, st) = (t.cos(), t.sin());
        out.push(pos2(cx + rx * ct * cp - ry * st * sp, cy + rx * ct * sp + ry * st * cp));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok {
    Cmd(char),
    Num(f32),
}

fn tokens(d: &str) -> Vec<Tok> {
    let b = d.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_ascii_alphabetic() && c != 'e' && c != 'E' {
            out.push(Tok::Cmd(c));
            i += 1;
        } else if c == '-' || c == '.' || c.is_ascii_digit() {
            let start = i;
            i += 1;
            let mut dot = c == '.';
            while i < b.len() {
                let ch = b[i] as char;
                if ch.is_ascii_digit() {
                    i += 1;
                } else if ch == '.' && !dot {
                    dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            if let Ok(v) = d[start..i].parse::<f32>() {
                out.push(Tok::Num(v));
            }
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_parse_into_lines_arcs_and_curves() {
        let p = parse("M8 3 4 7l4 4");
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].0.len(), 3);
        assert_eq!(p[0].0[2], pos2(8.0, 11.0));
        let p = parse("m6 14 1.5-2.9l.81 1.2");
        assert!((p[0].0[1].x - 7.5).abs() < 1e-4 && (p[0].0[1].y - 11.1).abs() < 1e-4);
        let p = parse("M2 12a10 10 0 0 1 20 0");
        let last = *p[0].0.last().unwrap();
        assert!((last.x - 22.0).abs() < 1e-3 && (last.y - 12.0).abs() < 1e-3);
    }

    #[test]
    fn every_icon_parses_and_stays_on_the_grid() {
        let all: [&Def; 50] = [
            &HEADPHONES, &LOCK, &ARROW_LEFT, &ARROW_RIGHT,
            &LIBRARY, &MUSIC, &DRUM, &PIANO, &BARS, &SLIDERS, &WAVE, &CODE, &PLUG, &CLIP, &SAMPLE, &GROOVE, &TUNING, &TEMPLATE, &PACKAGE, &USER,
            &CLOUD, &BAG, &CONTROLLER, &FOLDER, &FOLDER_PLUS, &MONITOR, &PALETTE, &SPEAKER, &RECORD, &PRESET, &SET, &KIT, &METRONOME, &FOLLOW,
            &LOOP, &PLUS, &AUTOMATION, &BACK, &CAPTURE, &PENCIL, &PUNCH_IN, &PUNCH_OUT, &SETTINGS, &SAVE, &SWAP, &MORE, &WINDOW, &ASSISTANT, &RESET, &HISTORY,
        ];
        for d in all {
            assert!(!d.paths.is_empty() || !d.circles.is_empty());
            for path in d.paths {
                let lines = parse(path);
                assert!(!lines.is_empty(), "{path}");
                for (pts, _) in lines {
                    for q in pts {
                        assert!((-0.5..=24.5).contains(&q.x) && (-0.5..=24.5).contains(&q.y), "{path}: {q:?} leaves the grid");
                    }
                }
            }
        }
    }
}
