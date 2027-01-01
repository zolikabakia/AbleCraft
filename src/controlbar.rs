//! The control bar (tempo, transport, loop, view switches) and the status bar.

use crate::app::{App, DetailMode, View};
use crate::menus::HOVER;
use crate::model::*;
use crate::widgets::*;
use egui::{Align2, Color32, FontId, Id, Rect, Sense, Shape, Stroke, StrokeKind, pos2, vec2};

/// Global launch quantization choices: name, length in beats, the command that sets it (its keys show in
/// the list).
pub const LAUNCH_QUANTS: [(&str, f64, &str); 14] = [
    ("None", 0.0, "options.quantization_none"),
    ("8 Bars", 32.0, ""),
    ("4 Bars", 16.0, ""),
    ("2 Bars", 8.0, ""),
    ("1 Bar", 4.0, "options.quantization_bar"),
    ("1/2", 2.0, ""),
    ("1/2T", 4.0 / 3.0, ""),
    ("1/4", 1.0, "options.quantization_quarter"),
    ("1/4T", 2.0 / 3.0, ""),
    ("1/8", 0.5, "options.quantization_8th"),
    ("1/8T", 1.0 / 3.0, ""),
    ("1/16", 0.25, "options.quantization_16th"),
    ("1/16T", 1.0 / 6.0, ""),
    ("1/32", 0.125, ""),
];

/// A tick box's words with its command's keys behind them.
fn with_keys(label: &str, id: &str) -> String {
    format!("{label}{}", crate::commands::keys(id))
}

/// Launch quantization `q` (beats) as the menus call it; one that isn't among them by its beats.
pub fn quant_name(q: f64) -> String {
    LAUNCH_QUANTS.iter().find(|(_, v, _)| (v - q).abs() < 1e-6).map_or_else(|| format!("{} beats", (q * 1000.0).round() / 1000.0), |(n, ..)| n.to_string())
}

#[allow(non_snake_case)]
fn FIELD_TXT() -> Color32 {
    crate::theme::g(205)
}
#[allow(non_snake_case)]
fn GLYPH() -> Color32 {
    crate::theme::g(181)
}

fn field(p: &egui::Painter, r: Rect, hovered: bool) {
    p.rect_filled(r, crate::theme::rr(2.0), if hovered { HOVER() } else { PANEL2() });
    p.rect_stroke(r, crate::theme::rr(2.0), Stroke::new(1.0, crate::theme::g(if hovered { 110 } else { 70 })), StrokeKind::Inside);
}

/// A Craft-style icon button's base: a rounded tile with a hairline edge; lit in the accent when
/// on, lighter under the pointer. Returns the icon colour to draw on it.
fn craft_tile(p: &egui::Painter, r: Rect, on: bool, hovered: bool) -> Color32 {
    let rad = crate::theme::rr(3.0);
    if on {
        p.rect_filled(r, rad, ACCENT());
        crate::theme::btn_text(ACCENT())
    } else {
        p.rect_filled(r, rad, crate::theme::g(if hovered { 66 } else { 48 }));
        p.rect_stroke(r, rad, Stroke::new(1.0, crate::theme::g(if hovered { 110 } else { 68 })), StrokeKind::Inside);
        if hovered { crate::theme::g(255) } else { GLYPH() }
    }
}

/// A drag-to-change control. Returns the response and how many steps it moved.
fn drag_steps(ui: &mut egui::Ui, id: Id, name: &str, r: Rect, px_per_step: f32) -> (egui::Response, i32) {
    let resp = crate::craftpress::press(ui, id, r, name, crate::craftpress::Kind::Button, None, true);
    // (as on the person's running copy of the original) a drag never runs out, and a quick
    // drag covers more ground than a slow one
    let dy = crate::widgets::endless_drag_dy(ui, &resp, id);
    let mut steps = crate::widgets::drag_step_count(ui, &resp, id.with("acc"), dy * crate::widgets::drag_speed(dy), px_per_step);
    if resp.hovered() {
        // (a step a notch: a light swipe on a touchpad is many events, and was a step each - #1842)
        steps += crate::widgets::wheel_notches(ui, id.with("wheel"), r);
    }
    (resp, steps)
}

/// Two small lights stacked in the middle of `r` (the MIDI and remote In / Out indicators):
/// low, wide pills (the person's ask), `top` and `bottom` their colours.
fn tiny_lights(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let (h, gap) = (5.0, 3.0);
    let y0 = r.center().y - h - gap / 2.0;
    let round = egui::CornerRadius::same((h / 2.0) as u8);
    p.rect_filled(Rect::from_min_size(pos2(r.left(), y0), vec2(r.width(), h)), round, top);
    p.rect_filled(Rect::from_min_size(pos2(r.left(), y0 + h + gap), vec2(r.width(), h)), round, bottom);
}

/// The Info View and History buttons' disc and glyph colours: on, a disc in the theme's colour
/// with a dark glyph; off, a dark disc (lighter under the pointer) with the glyph in the theme's
/// colour.
fn sb_toggle_colors(on: bool, hovered: bool) -> (Color32, Color32) {
    if on {
        (crate::theme::hot(), crate::theme::btn_text(crate::theme::hot()))
    } else {
        (crate::theme::g(if hovered { 60 } else { 40 }), crate::theme::hot())
    }
}

/// Like the original: a click selects a number field (it turns grey); typing a digit then starts
/// typing a new value, and Esc or a click elsewhere lets go. Returns (selected, first typed text).
fn field_focus(ui: &mut egui::Ui, id: Id, resp: &egui::Response) -> (bool, Option<String>) {
    let key = Id::new("cb_field_focus");
    let mut focused = ui.ctx().data(|d| d.get_temp::<Id>(key)) == Some(id);
    if resp.clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(key, id));
        focused = true;
    } else if focused && ((ui.input(|i| i.pointer.any_pressed()) && !resp.hovered()) || crate::craftui::escape_pressed(ui.ctx())) {
        // (Esc as egui's key or the runtime's Cancel: the field isn't a text field, so the focus
        // stays on the canvas, where the runtime takes Esc out of egui's input - #1032)
        ui.ctx().data_mut(|d| d.remove::<Id>(key));
        focused = false;
    }
    let mut start = None;
    if focused && !typing(ui, id) {
        ui.input_mut(|i| {
            i.events.retain(|e| {
                if let egui::Event::Text(t) = e
                    && start.is_none() && !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') {
                        start = Some(t.clone());
                        return false;
                    }
                true
            })
        });
        if start.is_some() {
            ui.ctx().data_mut(|d| d.remove::<Id>(key));
            focused = false;
        }
    }
    (focused, start)
}

/// The most bars a position or length field goes to (four digits fit its first part).
const MAX_BARS: f64 = 9999.0;

/// What a control-bar field counts in: a place in the Arrangement in its bars, as the ruler does past
/// time signature changes too (#1320), or a length in plain bars of the Set's first signature.
enum Bars<'a> {
    Place(&'a crate::model::Song),
    Length(f64),
}

impl Bars<'_> {
    /// The field's bar, beat and sixteenth for `beat` (counted from 1 for a place, from 0 for a
    /// length): from whole MIDI ticks, as every other display reads them. Its own floors read
    /// 3.9999999 beats as '1.4.4' where the rest read '2.1.1', and typed edits started there (#730).
    fn parts(&self, beat: f64) -> [i64; 3] {
        let ((bars, beats, six), off) = match self {
            Bars::Place(s) => (s.bbs(beat), 1),
            Bars::Length(bl) => (crate::widgets::bbs_parts(beat, *bl), 0),
        };
        [bars + off, beats + off, six + off]
    }

    /// The beat those parts stand for: `parts` the other way round.
    fn beat(&self, [bars, beats, six]: [f64; 3]) -> f64 {
        match self {
            Bars::Place(s) => s.bar_beat(bars - 1.0) + beats - 1.0 + (six - 1.0) * 0.25,
            Bars::Length(bl) => bars * bl + beats + six * 0.25,
        }
    }

    /// `beat` moved by `steps` whole bars, as far into its bar as it was (in a shorter bar, at most
    /// its last sixteenth).
    fn moved(&self, beat: f64, steps: f64) -> f64 {
        match self {
            Bars::Place(s) => {
                let (bar, start, _) = s.bar_info(beat);
                let to = s.bar_beat((bar as f64 + steps).max(0.0));
                to + (beat - start).min(s.bar_info(to).2 - 0.25).max(0.0)
            }
            Bars::Length(bl) => beat + steps * bl,
        }
    }

    /// A typed "bar.beat.sixteenth", or fewer parts of it, as a beat.
    fn parse(&self, s: &str) -> Option<f64> {
        let off = if matches!(self, Bars::Length(_)) { 0.0 } else { 1.0 };
        let b = self.beat(typed_parts(s, off)?);
        (b >= 0.0).then_some(b)
    }
}

/// A "bar . beat . sixteenth" field whose three numbers change separately, like the original:
/// drag a number up or down to step just that part, or click it and type a new number (Enter).
/// Returns the new value in beats when something changed, and the response under the pointer.
/// `reset` is what a double-click on any part sets (position and loop start: bar 1; loop
/// length: 4 bars).
#[allow(clippy::too_many_arguments)]
fn bbs_field(ui: &mut egui::Ui, p: &egui::Painter, id: Id, r: Rect, beat: f64, bars: &Bars, editable: bool, reset: f64) -> (Option<f64>, Option<egui::Response>) {
    let b = beat.max(0.0);
    let parts = bars.parts(b);
    let w = r.width() / 3.0;
    let mut out: Option<f64> = None;
    let mut hovered: Option<egui::Response> = None;
    field(p, r, false);
    for k in 0..3 {
        let pr = Rect::from_min_size(pos2(r.left() + w * k as f32, r.top()), vec2(w, r.height()));
        let pid = id.with(k);
        let (resp, steps) = drag_steps(ui, pid, ["Bars", "Beats", "Sixteenths"][k], pr, 4.0);
        if resp.hovered() {
            p.rect_filled(pr, crate::theme::rr(2.0), HOVER());
        }
        // (the part being dragged is picked, grey, like the original's)
        if editable && resp.drag_started() {
            ui.ctx().data_mut(|d| d.insert_temp(Id::new("cb_field_focus"), pid));
        }
        let (foc, start) = if editable { field_focus(ui, pid, &resp) } else { (false, None) };
        if foc {
            p.rect_filled(pr.shrink2(vec2(2.0, 1.0)), crate::theme::rr(2.0), FIELD_SEL());
        }
        if !typing(ui, pid) {
            let x = pr.right() - 8.0;
            // a long number (bar 1000) shrinks to fit its part instead of running out of it
            let text = format!("{}{}", parts[k], if k < 2 { "." } else { "" });
            let room = (pr.width() - 10.0).max(8.0);
            let wide = p.layout_no_wrap(text.clone(), FontId::proportional(12.5), FIELD_TXT()).size().x;
            let size = if wide > room { (12.5 * room / wide).max(8.0) } else { 12.5 };
            p.text(pos2(x, r.center().y), Align2::RIGHT_CENTER, text, FontId::proportional(size), FIELD_TXT());
        }
        let most = bars.moved(0.0, MAX_BARS);
        if editable && steps != 0 {
            let (from, steps) = (out.unwrap_or(b), steps as f64);
            out = Some(match k {
                0 => bars.moved(from, steps),
                1 => from + steps,
                _ => from + steps * 0.25,
            }.clamp(0.0, most));
        }
        // a double-click on any part resets the field (the person's wish; click one part and
        // type, or drag it, as before)
        if editable && resp.double_clicked() {
            out = Some(reset);
        }
        let open = start;
        if let Some(s) = type_in(ui, pid, pr, open) {
            // (a part within a million: an extreme number would overflow the sums)
            if let Some(n) = s.trim().parse::<i64>().ok().filter(|n| n.abs() <= 1_000_000) {
                let mut v = parts;
                v[k] = n;
                out = Some(bars.beat(v.map(|n| n as f64)).clamp(0.0, most));
            } else if let Some(nb) = bars.parse(&s) {
                // a whole position typed into one part still works
                out = Some(nb.clamp(0.0, most));
            }
        }
        if resp.hovered() {
            hovered = Some(resp);
        }
    }
    (out, hovered)
}

/// The grey of a selected number field.
#[allow(non_snake_case)]
fn FIELD_SEL() -> Color32 {
    crate::theme::g(112)
}

/// True while the type-in box `id` is open.
fn typing(ui: &egui::Ui, id: Id) -> bool {
    ui.ctx().data(|d| d.get_temp::<String>(id.with("typing")).is_some())
}

/// A box to type a value into a control-bar field. `open_with` opens it with that text;
/// Enter returns the text, Esc or clicking elsewhere closes it unchanged.
fn type_in(ui: &mut egui::Ui, id: Id, r: Rect, open_with: Option<String>) -> Option<String> {
    let key = id.with("typing");
    let te_id = id.with("typing_te");
    if let Some(s) = open_with {
        ui.ctx().data_mut(|d| d.insert_temp(key, s));
        ui.ctx().memory_mut(|m| m.request_focus(te_id));
    }
    let mut s: String = ui.ctx().data(|d| d.get_temp(key))?;
    ui.painter().rect_filled(r, crate::theme::rr(2.0), crate::theme::g(20));
    ui.painter().rect_stroke(r, crate::theme::rr(2.0), Stroke::new(1.0, ACCENT()), StrokeKind::Inside);
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(3.0, 2.0))));
    let te = egui::TextEdit::singleline(&mut s)
        .id(te_id)
        .frame(egui::Frame::NONE)
        .font(FontId::proportional(12.5))
        .text_color(crate::theme::on_fill(crate::theme::g(20)))
        .horizontal_align(egui::Align::Center)
        .desired_width(r.width() - 6.0)
        .event_filter(egui::EventFilter { tab: true, ..egui::EventFilter::default() });
    let resp = cui.add(te);
    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
    let esc = crate::craftui::escape_pressed(ui.ctx());
    if enter {
        ui.ctx().data_mut(|d| d.remove::<String>(key));
        return Some(s);
    }
    if esc || resp.lost_focus() || (!resp.has_focus() && ui.input(|i| i.pointer.any_pressed()) && !resp.hovered()) {
        ui.ctx().data_mut(|d| d.remove::<String>(key));
        return None;
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, s));
    None
}

/// A typed tempo (a comma for the decimal point too), held to 20..999 BPM; only a finite
/// number: "nan" parses, and passes through `clamp`.
pub fn parse_tempo(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite()).map(clamp_tempo)
}

/// Reads "bar.beat.sixteenth" (dots, commas, spaces or colons between); missing parts are `off`.
fn typed_parts(s: &str, off: f64) -> Option<[f64; 3]> {
    let parts: Vec<f64> = s.split(['.', ',', ' ', ':']).filter(|p| !p.is_empty()).map(|p| p.trim().parse::<f64>().ok().filter(|v| v.is_finite() && v.abs() <= 1e6)).collect::<Option<_>>()?;
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    Some([0, 1, 2].map(|i| parts.get(i).copied().unwrap_or(off)))
}

/// How many beats of clip `c` the Clip Overview shows: all it plays - a clip that plays once can end
/// past its loop's length, and was cut off there (#1628).
fn overview_len(c: &crate::model::Clip) -> f64 {
    c.length.max(crate::model::clip_end(c)).max(0.25)
}

impl App {
    /// Where the Clip Overview's playhead is through the selected session clip `c` while it
    /// plays (0..1 of its length): where the clip panel puts it (`clip_playhead`), its loop and
    /// Start marker counted - elapsed time over the whole clip swept the whole strip on a loop
    /// that doesn't start at 0 (#866).
    pub(crate) fn overview_playhead(&self, c: &crate::model::Clip) -> Option<f32> {
        let sel @ crate::app::ClipSel::Slot(..) = self.sel.clip()? else { return None };
        if !self.rv.playing {
            return None;
        }
        let len = overview_len(c);
        let at = self.clip_playhead(sel, len)?;
        Some((at / len).clamp(0.0, 1.0) as f32)
    }
    /// The right-click menu the control bar's buttons share, as in the original: the two
    /// mapping modes (assign the button to a MIDI control or a computer key).
    fn map_menu(&mut self, resp: &egui::Response) {
        egui::Popup::context_menu(resp).style(crate::menus::dark_menu).show(|ui| {
            // (the modes switched where the commands switch them: one place - #677)
            if ui.add(egui::Button::new("Edit MIDI Map").shortcut_text(crate::commands::keys("options.midi_map"))).clicked() {
                self.toggle_map_mode(false);
                ui.close();
            }
            if ui.add(egui::Button::new("Edit Key Map").shortcut_text(crate::commands::keys("options.key_map"))).clicked() {
                self.toggle_map_mode(true);
                ui.close();
            }
        });
    }
}

/// A toggle drawn as a small button: orange when on.
fn toggle_rect(ui: &mut egui::Ui, p: &egui::Painter, id: &str, r: Rect, on: bool) -> (egui::Response, Color32) {
    let resp = crate::craftpress::press(ui, Id::new(id), r, cb_name(id), crate::craftpress::Kind::Button, Some(on), false);
    let col = craft_tile(p, r, on, resp.hovered());
    (resp, col)
}

/// A Craft-style toggle with a line icon. Returns the response.
fn icon_toggle(ui: &mut egui::Ui, p: &egui::Painter, id: &str, r: Rect, on: bool, icon: &crate::icons::Def) -> egui::Response {
    let (resp, col) = toggle_rect(ui, p, id, r, on);
    crate::icons::draw(p, Rect::from_center_size(r.center(), vec2(14.0, 14.0)), icon, col);
    resp
}

/// What the CPU hint says: the unfrozen track with the most devices, as the one to freeze.
pub fn cpu_hint(song: &crate::model::Song) -> String {
    let busiest = song.tracks.iter().filter(|t| t.frozen.is_none() && !t.is_group && !t.devices.is_empty()).max_by_key(|t| t.devices.len());
    match busiest {
        Some(t) => format!("The CPU meter has stayed high. Freezing \"{}\" ({} devices) would lighten the load: its track menu > Freeze Track (Unfreeze to edit it again).", t.name, t.devices.len()),
        None => "The CPU meter has stayed high. A larger audio buffer (Settings > Audio) or fewer effects would lighten the load.".to_string(),
    }
}

impl App {
    pub fn control_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let bar = ui.max_rect();
        let p = ui.painter().clone();
        let cy = bar.center().y;
        // with an input set to Sync the EXT switch sits before Tap and moves the rest along
        // (pictures: ABLECRAFT_EXT=1 shows it without changing the saved settings)
        let ext_shown = !self.prefs.sync_in.is_empty() || std::env::var("ABLECRAFT_EXT").is_ok();
        let shift = if ext_shown { 36.0 } else { 0.0 };
        let at = |x: f32, w: f32| Rect::from_min_size(pos2(bar.left() + x + if x >= 58.0 { shift } else { 0.0 }, cy - 10.0), vec2(w, 20.0));
        let font = FontId::proportional(12.5);
        let bl = self.song.bar_len();

        // browser toggle: a wide and a thin orange block
        let br = at(4.0, 24.0);
        let bresp = crate::craftpress::press(ui, Id::new("cb_browser"), br, cb_name("cb_browser"), crate::craftpress::Kind::Button, None, false);
        let bcol = if self.show_browser { ACCENT() } else { crate::theme::g(110) };
        p.rect_filled(Rect::from_min_size(pos2(br.left() + 1.0, cy - 8.0), vec2(12.0, 16.0)), crate::theme::rr(1.0), bcol);
        p.rect_filled(Rect::from_min_size(pos2(br.left() + 15.0, cy - 8.0), vec2(6.0, 16.0)), crate::theme::rr(1.0), bcol);
        if bresp.clicked() {
            self.show_browser = !self.show_browser;
        }
        self.hint(&bresp, "Show/Hide Browser", "Shows or hides the browser on the left (Ctrl+Alt+5).");
        let ar = at(30.0, 12.0);
        let aresp = crate::craftpress::press(ui, Id::new("cb_browser_menu"), ar, cb_name("cb_browser_menu"), crate::craftpress::Kind::Button, None, false);
        crate::widgets::chevron(&p, ar.center(), crate::theme::g(110), 1.4);
        // like the original: the browser's companion panels and its full-height layout
        egui::Popup::menu(&aresp).style(crate::menus::themed_popup).show(|ui| {
            if ui.button("Tuning").clicked() {
                self.browser_go("Tunings");
                self.show_browser = true;
                ui.close();
            }
            if ui.add(egui::Button::new("Groove Pool").shortcut_text(crate::commands::keys("view.groove_pool"))).clicked() {
                self.browser_go("Grooves");
                self.show_groove_pool = true;
                self.show_browser = true;
                ui.close();
            }
            ui.separator();
            if ui.checkbox(&mut self.prefs.full_height_browser, "Full-Height Browser").changed() {
                self.prefs.save();
            }
        });
        self.hint(&aresp, "Browser Options", "Open the tunings or grooves, or let the browser reach all the way down beside the Clip/Device View.");

        // EXT: follow the MIDI clock of the inputs set to Sync (lit while it does)
        if ext_shown {
            let er = Rect::from_min_size(pos2(bar.left() + 58.0, cy - 10.0), vec2(32.0, 20.0));
            let eresp = crate::craftpress::press(ui, Id::new("cb_ext"), er, cb_name("cb_ext"), crate::craftpress::Kind::Button, None, false);
            let tc = craft_tile(&p, er, self.ext_sync, eresp.hovered());
            p.text(er.center(), Align2::CENTER_CENTER, "EXT", font.clone(), if self.ext_sync { crate::theme::btn_text(ACCENT()) } else { tc });
            if eresp.clicked() {
                self.ext_sync = !self.ext_sync;
                self.clock_follow.reset();
            }
            self.hint(&eresp, "External Sync", "When lit, AbleCraft follows the MIDI clock of the inputs set to Sync in Settings > Link, Tempo & MIDI: their tempo, Start, Continue, Stop and song position.");
        }

        // Tap and tempo
        let tr = at(58.0, 30.0);
        let tresp = crate::craftpress::press(ui, Id::new("cb_tap"), tr, cb_name("cb_tap"), crate::craftpress::Kind::Button, None, false);
        let flash = self.tap_flash(now);
        // (while the Tempo Follower listens, the button reads Follow, lit; a click stops it)
        let following = self.follow_tempo;
        let lit = flash || following;
        let tc = craft_tile(&p, tr, lit, tresp.hovered());
        p.text(tr.center(), Align2::CENTER_CENTER, if following { "Follow" } else { "Tap" }, font.clone(), if lit { crate::theme::btn_text(ACCENT()) } else { tc });
        if tresp.clicked() {
            if following {
                self.follow_tempo = false;
                self.status = "Tempo Follower off: the tempo stays where it is".into();
            } else {
                self.tap_tempo(now);
            }
        }
        if following {
            self.hint(&tresp, "Tempo Follower", "The tempo follows the beat heard on the audio input (Settings > Audio picks the input). It needs a few seconds of a clear beat; a tempo lane playing takes over. Click to stop following.");
        } else {
            self.hint(&tresp, "Tap Tempo", "Click along with the beat and the tempo follows your clicks. Right-click to let a full bar of taps start playback, or to follow the beat on the audio input (Tempo Follower).");
        }
        egui::Popup::context_menu(&tresp).style(crate::menus::dark_menu).show(|ui| {
            if ui.checkbox(&mut self.prefs.tap_starts, "Start Playback with Tap Tempo").changed() {
                self.prefs.save();
            }
            if ui.checkbox(&mut self.follow_tempo, "Tempo Follower (follow the beat on the audio input)").changed() {
                self.status = if self.follow_tempo { "Tempo Follower on: listening to the audio input for a beat".into() } else { "Tempo Follower off".into() };
            }
        });
        let tf = at(94.0, 50.0);
        let tid = Id::new("cb_tempo");
        // the whole number and the two decimals change separately, like the original's field
        let split = tf.left() + tf.width() * 0.62;
        let ir = Rect::from_min_max(tf.min, pos2(split, tf.bottom()));
        let dr = Rect::from_min_max(pos2(split, tf.top()), tf.max);
        let (iresp, isteps) = drag_steps(ui, tid.with("int"), "Tempo", ir, 3.0);
        let (dresp, dsteps) = drag_steps(ui, tid.with("dec"), "Tempo Decimals", dr, 3.0);
        field(&p, tf, iresp.hovered() || dresp.hovered());
        let (ifoc, istart) = field_focus(ui, tid.with("int"), &iresp);
        let (dfoc, dstart) = field_focus(ui, tid.with("dec"), &dresp);
        if ifoc {
            p.rect_filled(ir.shrink2(vec2(2.0, 1.0)), crate::theme::rr(2.0), FIELD_SEL());
        }
        if dfoc {
            p.rect_filled(dr.shrink2(vec2(1.0, 1.0)), crate::theme::rr(2.0), FIELD_SEL());
        }
        let start = istart.or(dstart);
        if !typing(ui, tid) {
            // (while a tempo lane moves it, the field shows the tempo playing now)
            let automated = self.rv.playing && self.song.master.auto_lane(crate::model::AutoTarget::Tempo).is_some();
            let t = format!("{:.2}", if automated { self.rv.tempo } else { self.song.tempo });
            let (whole, frac) = t.split_once('.').unwrap_or((t.as_str(), "00"));
            p.text(pos2(split, tf.center().y), Align2::RIGHT_CENTER, format!("{whole}."), font.clone(), FIELD_TXT());
            p.text(pos2(split, tf.center().y), Align2::LEFT_CENTER, frac, font.clone(), FIELD_TXT());
        }
        let steps_total = isteps as f64 + dsteps as f64 * 0.01;
        if steps_total != 0.0 {
            let fine = ui.input(|i| i.modifiers.shift) && isteps != 0;
            let delta = if fine { isteps as f64 * 0.01 } else { steps_total };
            self.song.tempo = (clamp_tempo(self.song.tempo + delta) * 100.0).round() / 100.0;
            self.changed();
        }
        // double-click resets to the default tempo, like the original
        if iresp.double_clicked() || dresp.double_clicked() {
            self.song.tempo = 120.0;
            self.changed();
        }
        let tresp = if dresp.hovered() { dresp.clone() } else { iresp.clone() };
        if let Some(s) = type_in(ui, tid, tf, start) {
            // (a finite number only: "nan" parses, and passes through `clamp`)
            if let Some(v) = parse_tempo(&s) {
                self.song.tempo = v;
                self.changed();
            }
        }
        self.hint(&tresp, "Tempo", "The Set's speed in beats per minute; every clip and the metronome follow it. Drag the whole number for steps of 1, the decimals for steps of 0.01 (or hold Shift), or click it and type a number, then Enter. Double-click resets it to 120.");

        // nudge down / up
        for (k, x) in [(-1.0f64, 150.0), (1.0, 172.0)] {
            let nr = at(x, 18.0);
            let nresp = crate::craftpress::press(ui, Id::new(("cb_nudge", k as i32)), nr, if k < 0.0 { "Nudge Down" } else { "Nudge Up" }, crate::craftpress::Kind::Button, None, true);
            let held = nresp.is_pointer_button_down_on();
            if held {
                p.rect_filled(nr, crate::theme::rr(2.0), crate::theme::g(70));
                // (without the engine's lock: it waited every frame the button was held - #758)
                self.engine.set_nudge(k as i32);
                self.nudging = true;
            }
            for i in 0..4 {
                let xx = nr.left() + 4.0 + i as f32 * 3.0;
                p.line_segment([pos2(xx, cy - 6.0), pos2(xx, cy + 6.0)], Stroke::new(1.0, if held { ACCENT() } else { GLYPH() }));
            }
            self.hint(&nresp, if k < 0.0 { "Nudge Down" } else { "Nudge Up" }, "Hold to slow down or speed up playback a little, to line it up with other music.");
        }
        if self.nudging && !ui.input(|i| i.pointer.any_down()) {
            self.engine.set_nudge(0);
            self.nudging = false;
        }

        // time signature
        let sf = at(198.0, 44.0);
        field(&p, sf, false);
        let nr = Rect::from_min_max(sf.min, pos2(sf.center().x - 3.0, sf.bottom()));
        let dr = Rect::from_min_max(pos2(sf.center().x + 3.0, sf.top()), sf.max);
        let (nresp, ns) = drag_steps(ui, Id::new("cb_signum"), "Signature Numerator", nr, 8.0);
        let (dresp, ds) = drag_steps(ui, Id::new("cb_sigden"), "Signature Denominator", dr, 12.0);
        p.text(nr.center(), Align2::CENTER_CENTER, self.song.sig_num.to_string(), font.clone(), FIELD_TXT());
        p.text(sf.center(), Align2::CENTER_CENTER, "/", font.clone(), crate::theme::g(140));
        p.text(dr.center(), Align2::CENTER_CENTER, self.song.sig_den.to_string(), font.clone(), FIELD_TXT());
        if ns != 0 {
            // the numerator goes up to 99, like the original's field
            self.song.sig_num = (self.song.sig_num as i32 + ns).clamp(1, 99) as u32;
            self.changed();
        }
        if ds != 0 {
            // (every denominator a signature may have: 32 and 64 included, not taken for 4)
            let dens = [1u32, 2, 4, 8, 16, 32, 64];
            let i = dens.iter().position(|d| *d == self.song.sig_den).unwrap_or(2) as i32;
            self.song.sig_den = dens[(i + ds).clamp(0, dens.len() as i32 - 1) as usize];
            self.changed();
        }
        self.hint(&nresp, "Time Signature", "Beats per bar. Drag up or down.");
        self.hint(&dresp, "Time Signature", "The note value of one beat. Drag up or down.");

        // metronome
        let mr = at(252.0, 28.0);
        let beat_flash = self.rv.playing && self.rv.beat.rem_euclid(1.0) < 0.15;
        let (mresp, mc) = toggle_rect(ui, &p, "cb_metro", mr, self.metronome);
        if self.metronome && beat_flash {
            p.rect_filled(mr, crate::theme::rr(3.0), crate::theme::lerp(ACCENT(), Color32::WHITE, 0.45));
        }
        crate::icons::draw(&p, Rect::from_center_size(mr.center(), vec2(14.0, 14.0)), &crate::icons::METRONOME, mc);
        if mresp.clicked() {
            self.metronome = !self.metronome;
        }
        self.map_menu(&mresp);
        self.hint(&mresp, "Metronome", "Plays a click on every beat while the transport runs (O when the computer keyboard is off).");
        let mar = at(282.0, 12.0);
        let maresp = crate::craftpress::press(ui, Id::new("cb_metro_menu"), mar, cb_name("cb_metro_menu"), crate::craftpress::Kind::Button, None, false);
        crate::widgets::chevron(&p, mar.center(), GLYPH(), 1.4);
        // metronome settings: count-in, click sound, click rhythm, record-only
        egui::Popup::menu(&maresp).style(crate::menus::themed_popup).show(|ui| {
            let mut ch = false;
            ui.label(egui::RichText::new("Count-In:").color(DIM()));
            ui.horizontal(|ui| {
                for (n, lab) in [(0, "None"), (1, "1 Bar"), (2, "2 Bars"), (4, "4 Bars")] {
                    if ui.selectable_label(self.prefs.count_in_bars == n, lab).clicked() {
                        self.prefs.count_in_bars = n;
                        ch = true;
                    }
                }
            });
            ui.separator();
            ui.label(egui::RichText::new("Sound:").color(DIM()));
            ui.horizontal(|ui| {
                for (n, lab) in [(0u8, "Classic"), (1, "Click"), (2, "Wood")] {
                    if ui.selectable_label(self.prefs.click_sound == n, lab).clicked() {
                        self.prefs.click_sound = n;
                        ch = true;
                    }
                }
            });
            ui.separator();
            ui.label(egui::RichText::new("Rhythm:").color(DIM()));
            let rhythms: [(&str, f64); 10] = [("Auto", 0.0), ("1 Bar", -1.0), ("1/2", 2.0), ("1/2T", 4.0 / 3.0), ("1/4", 1.0), ("1/4T", 2.0 / 3.0), ("1/8", 0.5), ("1/8T", 1.0 / 3.0), ("1/16", 0.25), ("1/16T", 1.0 / 6.0)];
            for row in rhythms.chunks(4) {
                ui.horizontal(|ui| {
                    for (lab, v) in row {
                        // ("1 Bar" is kept as -1: the engine clicks on each bar line of the
                        // signature in force, so it follows a change of signature)
                        let on = (self.prefs.click_div - *v).abs() < 1e-6;
                        if ui.selectable_label(on, *lab).clicked() {
                            self.prefs.click_div = *v;
                            ch = true;
                        }
                    }
                });
            }
            ui.separator();
            ui.checkbox(&mut self.click_only_rec, "Enable Only While Recording");
            let vr = ui.add(egui::Slider::new(&mut self.prefs.click_vol, 0.0..=2.0).text("Volume"));
            if vr.double_clicked() {
                self.prefs.click_vol = 1.0;
            }
            ch |= vr.changed() || vr.double_clicked();
            if ch {
                self.prefs.save();
            }
        });
        self.hint(&maresp, "Metronome Settings", "Count-in before recording, the click's sound (Classic, Click, Wood), how often it clicks (Rhythm), and whether it only clicks while recording.");

        // launch quantization chooser
        let quants = LAUNCH_QUANTS;
        let qf = at(302.0, 58.0);
        let qresp = crate::craftpress::press(ui, Id::new("cb_quant"), qf, cb_name("cb_quant"), crate::craftpress::Kind::Button, None, false);
        field(&p, qf, qresp.hovered());
        let cur_q = quant_name(self.song.quant);
        p.text(pos2(qf.left() + 6.0, cy), Align2::LEFT_CENTER, cur_q, font.clone(), FIELD_TXT());
        crate::widgets::chevron(&p, pos2(qf.right() - 8.0, cy), GLYPH(), 1.4);
        egui::Popup::menu(&qresp).style(crate::menus::themed_popup).show(|ui| {
            for (n, v, id) in quants {
                let b = egui::Button::selectable((v - self.song.quant).abs() < 1e-6, n).shortcut_text(crate::commands::keys(id)).min_size(vec2(130.0, 0.0));
                if ui.add(b).clicked() {
                    self.song.quant = v;
                    self.changed();
                    ui.close();
                }
            }
        });
        self.hint(&qresp, "Global Launch Quantization", "Clips and scenes start on the next step of this grid, so they stay in time. Ctrl+0 None, Ctrl+9 1 Bar, Ctrl+8 1/4, Ctrl+7 1/8, Ctrl+6 1/16.");

        // narrow bars (large interface zoom): first the loop/punch group goes, then the scale
        // controls, then the meters and mapping buttons on the right
        let bw = bar.width();
        let hide_loop = bw < 1640.0;
        let hide_scale = bw < 1340.0;
        let hide_meters = bw < 1150.0;
        // scale mode toggle, root note and scale name
        if !hide_scale {
        let sr = Rect::from_center_size(pos2(bar.left() + 394.0 + shift, cy), vec2(20.0, 20.0));
        let sresp = crate::craftpress::press(ui, Id::new("cb_scale"), sr, cb_name("cb_scale"), crate::craftpress::Kind::Button, None, false);
        let scale_on = self.song.scale_on;
        if scale_on {
            p.rect_filled(sr, crate::theme::rr(3.0), crate::theme::scale_key());
        } else {
            craft_tile(&p, sr, false, sresp.hovered());
        }
        let gc = if scale_on { crate::theme::btn_text(crate::theme::scale_key()) } else { DIM() };
        let (l, t) = (sr.left() + 1.5, sr.top() + 1.5);
        let gl = |v: Vec<egui::Pos2>| p.add(Shape::line(v, Stroke::new(1.2, gc)));
        gl(vec![pos2(l + 3.0, t + 5.0), pos2(l + 3.0, t + 14.0)]);
        gl(vec![pos2(l + 3.0, t + 9.0), pos2(l + 6.5, t + 11.5), pos2(l + 7.0, t + 13.0), pos2(l + 3.8, t + 14.0)]);
        gl(vec![pos2(l + 10.0, t + 3.0), pos2(l + 11.5, t + 8.0)]);
        gl(vec![pos2(l + 13.0, t + 2.0), pos2(l + 14.5, t + 7.0)]);
        gl(vec![pos2(l + 8.5, t + 5.0), pos2(l + 15.5, t + 3.0)]);
        gl(vec![pos2(l + 9.0, t + 8.0), pos2(l + 16.0, t + 6.0)]);
        if sresp.clicked() {
            self.song.scale_on = !self.song.scale_on;
            self.changed();
        }
        self.hint(&sresp, "Scale Mode", "When on (purple), clips are scale aware: the note editor highlights the Set's scale and pitches snap to it.");
        let kr = at(408.0, 54.0);
        let kresp = crate::craftpress::press(ui, Id::new("cb_root"), kr, cb_name("cb_root"), crate::craftpress::Kind::Button, None, false);
        // (in a field box like the scale chooser beside it: it was bare text, boxed only on hover)
        field(&p, kr, kresp.hovered());
        p.with_clip_rect(kr).text(pos2(kr.left() + 6.0, cy), Align2::LEFT_CENTER, self.song_key_label(), font.clone(), FIELD_TXT());
        crate::widgets::chevron(&p, pos2(kr.right() - 8.0, cy), GLYPH(), 1.4);
        egui::Popup::menu(&kresp).style(crate::menus::themed_popup).show(|ui| self.key_menu_items(ui, &NOTE_NAMES_DUAL));
        self.hint(&kresp, "Current Scale Root", "The root note of the Set's scale; new clips use it, and selected clips change to it.");
        let scr = at(468.0, 86.0);
        let scresp = crate::craftpress::press(ui, Id::new("cb_scalename"), scr, cb_name("cb_scalename"), crate::craftpress::Kind::Button, None, false);
        field(&p, scr, scresp.hovered());
        p.with_clip_rect(scr).text(pos2(scr.left() + 6.0, cy), Align2::LEFT_CENTER, self.song.scale_name(), font.clone(), FIELD_TXT());
        crate::widgets::chevron(&p, pos2(scr.right() - 8.0, cy), GLYPH(), 1.4);
        egui::Popup::menu(&scresp).style(crate::menus::themed_popup).show(|ui| {
            egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
                for si in SCALE_ORDER {
                    if ui.selectable_label(self.song.scale as usize == si, SCALES[si].0).clicked() {
                        self.song.scale = si as u8;
                        self.changed();
                        ui.close();
                    }
                }
            });
        });
        self.hint(&scresp, "Current Scale Name", "The Set's scale. Clips are scale aware while the purple toggle is on.");
        }

        // ---- transport group, centred
        let half = if hide_loop { 186.0 } else { 305.0 };
        let left_end = if hide_scale { 392.0 } else { 570.0 };
        let gx = (bar.center().x - half).max(bar.left() + left_end + shift) - bar.left();
        let at2 = |x: f32, w: f32| Rect::from_min_size(pos2(bar.left() + gx + x, cy - 10.0), vec2(w, 20.0));
        let fr = at2(0.0, 26.0);
        let fresp = icon_toggle(ui, &p, "cb_follow", fr, self.prefs.follow, &crate::icons::FOLLOW);
        if fresp.clicked() {
            self.prefs.follow = !self.prefs.follow;
        }
        self.map_menu(&fresp);
        self.hint(&fresp, "Follow", "When on, the timeline and clip editor scroll along so the play position stays in view (Shift+Alt+F).");
        let pf = at2(36.0, 94.0);
        let shown = if self.rv.playing { self.rv.beat } else { self.start_marker };
        let (pnew, presp) = bbs_field(ui, &p, Id::new("cb_pos"), pf, shown, &Bars::Place(&self.song), !self.rv.playing, 0.0);
        if let Some(b) = pnew {
            self.set_position(b);
        }
        if let Some(r) = &presp {
            self.hint(r, "Arrangement Position", "Where the song is: bar . beat . sixteenth. Each number changes on its own: while stopped, drag one up or down, or click it and type a number, then Enter.");
        }
        let pl = at2(154.0, 24.0);
        let plresp = crate::craftpress::press(ui, Id::new("cb_play"), pl, cb_name("cb_play"), crate::craftpress::Kind::Button, None, false);
        self.map_spot(pl, MapTarget::Play);
        play_triangle(&p, pl.center() + vec2(1.6, 0.0), 14.0, if self.rv.playing { GREEN } else if plresp.hovered() { crate::theme::g(255) } else { GLYPH() });
        if plresp.clicked() {
            self.play_from_marker();
        }
        self.map_menu(&plresp);
        self.hint(&plresp, "Play", "Starts the transport from the insert marker.\n\nSpace: play / stop\nShift+Space: carry on from where it stopped");
        let st = at2(182.0, 24.0);
        let stresp = crate::craftpress::press(ui, Id::new("cb_stop"), st, cb_name("cb_stop"), crate::craftpress::Kind::Button, None, false);
        self.map_spot(st, MapTarget::Stop);
        p.rect_filled(Rect::from_center_size(st.center(), vec2(13.0, 13.0)), crate::theme::rr(1.0), if stresp.hovered() { crate::theme::g(255) } else { GLYPH() });
        if stresp.clicked() {
            self.stop_pressed();
        }
        if stresp.double_clicked() {
            self.set_position(0.0);
        }
        self.map_menu(&stresp);
        self.hint(&stresp, "Stop", "Halts the transport (Space toggles play and stop). Double-click to also jump back to the very start, 1.1.1.");
        let rc = at2(210.0, 24.0);
        let rcresp = crate::craftpress::press(ui, Id::new("cb_rec"), rc, cb_name("cb_rec"), crate::craftpress::Kind::Button, None, false);
        let blink = (now * 2.0) as i64 % 2 == 0;
        let lit = self.record && (!self.rv.playing || blink);
        p.circle_filled(rc.center(), 7.0, if lit { RED } else if rcresp.hovered() { crate::theme::g(255) } else { GLYPH() });
        if rcresp.clicked() {
            self.toggle_record();
        }
        self.map_menu(&rcresp);
        self.hint(&rcresp, "Arrangement Record", "Records what you play on armed tracks into the timeline (F9).");
        let ov = at2(250.0, 22.0);
        // like the original, each of these five sits on its own dark square button
        let sq = |r: Rect| Rect::from_center_size(r.center(), vec2(22.0, 22.0));
        // when on, the whole tile lights in the accent with a dark plus
        let ovresp = icon_toggle(ui, &p, "cb_overdub", sq(ov), self.overdub, &crate::icons::PLUS);
        if ovresp.clicked() {
            self.overdub = !self.overdub;
        }
        self.map_menu(&ovresp);
        self.hint(&ovresp, "MIDI Arrangement Overdub", "When on (orange), recording adds to the notes already in a clip; when off, each new take clears the clip first.");
        let aa = at2(274.0, 22.0);
        let aaresp = icon_toggle(ui, &p, "cb_autoarm", sq(aa), self.auto_arm, &crate::icons::AUTOMATION);
        if aaresp.clicked() {
            self.auto_arm = !self.auto_arm;
        }
        self.map_menu(&aaresp);
        self.hint(&aaresp, "Automation Arm", "When on and the timeline is playing, moving a track's volume or pan writes points into its automation lane. Let go, and the lane goes on as it was.");
        let re = at2(298.0, 22.0);
        let reresp = crate::craftpress::press(ui, Id::new("cb_reenable"), re, cb_name("cb_reenable"), crate::craftpress::Kind::Button, None, false);
        craft_tile(&p, sq(re), false, reresp.hovered());
        let rcol = if self.rv.any_override { ACCENT() } else { crate::theme::g(95) };
        crate::icons::draw(&p, Rect::from_center_size(re.center(), vec2(14.0, 14.0)), &crate::icons::BACK, rcol);
        if reresp.clicked() && self.rv.any_override {
            self.engine.lock().back_to_arrangement();
        }
        self.map_menu(&reresp);
        self.hint(&reresp, "Back to Arrangement", "Lights up when session clips have taken over tracks; click to hand them back to the timeline (F10).");
        let cm = at2(322.0, 22.0);
        let cmresp = crate::craftpress::press(ui, Id::new("cb_capture"), cm, cb_name("cb_capture"), crate::craftpress::Kind::Button, None, false);
        let hc = craft_tile(&p, sq(cm), false, cmresp.hovered());
        let cc = if self.capture_buf.is_empty() { crate::theme::g(95) } else { hc };
        crate::icons::draw(&p, Rect::from_center_size(cm.center(), vec2(14.0, 14.0)), &crate::icons::CAPTURE, cc);
        if cmresp.clicked() {
            self.capture_midi();
        }
        self.map_menu(&cmresp);
        self.hint(&cmresp, "Capture MIDI", "Turns what you just played on the keyboard into a clip, even if you weren't recording (Ctrl+Shift+C).");
        let sx = at2(346.0, 22.0);
        let sxresp = crate::craftpress::press(ui, Id::new("cb_sessrec"), sx, cb_name("cb_sessrec"), crate::craftpress::Kind::Button, None, false);
        let sc = craft_tile(&p, sq(sx), false, sxresp.hovered());
        crate::icons::draw(&p, Rect::from_center_size(sx.center(), vec2(14.0, 14.0)), &crate::icons::RING, sc);
        if sxresp.clicked() {
            self.session_record();
        }
        self.map_menu(&sxresp);
        self.hint(&sxresp, "Session Record", "Records a new clip into the selected MIDI track's next empty slot (Ctrl+Shift+F9).");
        if !hide_loop {
        let ls = at2(396.0, 94.0);
        let (lsnew, lsresp) = bbs_field(ui, &p, Id::new("cb_loopstart"), ls, self.song.loop_start, &Bars::Place(&self.song), true, 0.0);
        if let Some(b) = lsnew {
            self.song.loop_start = b;
            self.changed();
        }
        if let Some(r) = &lsresp {
            self.hint(r, "Loop Start / Punch-In Point", "Where the loop (and the punch-in recording range) begins: bar . beat . sixteenth. Drag any of the three numbers up or down, or click one and type a number, then Enter.");
        }
        let pi = at2(496.0, 22.0);
        let piresp = icon_toggle(ui, &p, "cb_punchin", pi, self.punch_in, &crate::icons::PUNCH_IN);
        if piresp.clicked() {
            self.punch_in = !self.punch_in;
        }
        self.map_menu(&piresp);
        self.hint(&piresp, "Punch-In", "When on, notes played before the loop start are not recorded.");
        let lp = at2(520.0, 24.0);
        let lpresp = icon_toggle(ui, &p, "cb_loop", lp, self.song.loop_on, &crate::icons::LOOP);
        if lpresp.clicked() {
            self.song.loop_on = !self.song.loop_on;
            self.changed();
        }
        self.map_menu(&lpresp);
        self.hint(&lpresp, "Loop Switch", "Repeats the timeline between the loop start and end (Ctrl+L loops the selected clip).");
        let po = at2(546.0, 22.0);
        let poresp = icon_toggle(ui, &p, "cb_punchout", po, self.punch_out, &crate::icons::PUNCH_OUT);
        if poresp.clicked() {
            self.punch_out = !self.punch_out;
        }
        self.map_menu(&poresp);
        self.hint(&poresp, "Punch-Out", "When on, notes played after the loop end are not recorded.");
        let ll = at2(574.0, 94.0);
        let (llnew, llresp) = bbs_field(ui, &p, Id::new("cb_looplen"), ll, self.song.loop_len, &Bars::Length(bl), true, 4.0 * bl);
        if let Some(b) = llnew.filter(|b| *b >= 0.25) {
            self.song.loop_len = b;
            self.changed();
        }
        if let Some(r) = &llresp {
            self.hint(r, "Loop / Punch Length", "How long the loop and punch range are: bars . beats . sixteenths. Drag any of the three numbers up or down, or click one and type a number, then Enter.");
        }
        }

        // ---- right side
        let rx = |w: f32, from_right: f32| Rect::from_min_size(pos2(bar.right() - from_right - w, cy - 10.0), vec2(w, 20.0));
        let av = rx(24.0, 2.0);
        let sv = rx(24.0, 30.0);
        let avresp = crate::craftpress::press(ui, Id::new("cb_arrview"), av, cb_name("cb_arrview"), crate::craftpress::Kind::Button, None, false);
        let svresp = crate::craftpress::press(ui, Id::new("cb_sessview"), sv, cb_name("cb_sessview"), crate::craftpress::Kind::Button, None, false);
        let arr_on = self.view == View::Arrange;
        for k in 0..3 {
            let y = cy - 5.0 + k as f32 * 5.0;
            p.line_segment([pos2(av.left() + 5.0, y), pos2(av.right() - 5.0, y)], Stroke::new(2.0, if arr_on { ACCENT() } else { crate::theme::g(70) }));
            let x = sv.left() + 7.0 + k as f32 * 5.0;
            p.line_segment([pos2(x, cy - 7.0), pos2(x, cy + 7.0)], Stroke::new(2.5, if !arr_on { ACCENT() } else { crate::theme::g(70) }));
        }
        if avresp.clicked() {
            self.view = View::Arrange;
        }
        if svresp.clicked() {
            self.view = View::Session;
        }
        self.hint(&avresp, "Arrangement View", "Shows the timeline, where the song is laid out left to right.\n\nTab: switch between the two views");
        self.hint(&svresp, "Session View", "Shows the clip grid, for launching and jamming with clips and scenes.\n\nTab: switch between the two views");
        if !hide_meters {
        // right to left before the view switches, each its own tile with the same 4-point gap:
        // the overload field, the CPU meter, the sample rate, the MIDI Track In / Out lights (two
        // small stacked squares, beside the MIDI button - the person's note), MIDI Map Mode, the
        // remote In / Out lights, Key Map Mode, the computer keyboard and Draw Mode
        let load = self.rv.load.min(999.0);
        let ov_id = Id::new("cb_overload_at");
        if load >= 95.0 {
            ui.ctx().data_mut(|d| d.insert_temp(ov_id, now));
        }
        let last_ov: f64 = ui.ctx().data(|d| d.get_temp(ov_id)).unwrap_or(f64::NEG_INFINITY);
        let cpu_ov = self.prefs.cpu_warn && now - last_ov < 1.5;
        let dim_l = crate::theme::g(58);
        let lit = |at: f64| now - at < 0.12;
        let flash = Color32::from_rgb(255, 214, 92);
        // the MIDI Track In / Out lights: the top one flashes when MIDI comes in (a keyboard or
        // controller, the computer keyboard; lit while keys are held), the bottom one when the
        // tracks play notes
        let io = rx(16.0, 239.0);
        let held = !self.played_pitches().is_empty();
        let in_c = if lit(self.midi_in_at) || held { flash } else { dim_l };
        let out_c = if lit(self.midi_out_at) { flash } else { dim_l };
        tiny_lights(&p, io, in_c, out_c);
        let ioresp = ui.interact(io, Id::new("cb_midi_io"), Sense::HOVER);
        self.hint(&ioresp, "MIDI Track In / Out Indicators", "The top light flashes when MIDI comes in (from a keyboard or controller, or the computer keyboard); the bottom one when the tracks play notes.");
        // the overload field: empty while all is well; red, saying so, for a moment after the
        // computer couldn't keep up and the sound may have clicked
        let ovr = rx(36.0, 62.0);
        field(&p, ovr, false);
        if cpu_ov {
            p.rect_filled(ovr.shrink(2.0), crate::theme::rr(1.5), RED);
            p.text(ovr.center(), Align2::CENTER_CENTER, "CPU", FontId::proportional(10.0), crate::theme::btn_text(RED));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        let ovresp = ui.interact(ovr, Id::new("cb_overload"), Sense::HOVER);
        self.hint(&ovresp, "Overload Indicator", "Lights red when the computer couldn't keep up with the audio and the sound may have clicked or dropped out (turn it off in the CPU meter's menu). A larger audio buffer, freezing busy tracks or fewer effects help.");
        if lit(self.midi_in_at) || lit(self.midi_out_at) || lit(self.remote_in_at) || lit(self.remote_out_at) {
            ui.ctx().request_repaint();
        }
        let cpu = rx(70.0, 102.0);
        field(&p, cpu, false);
        // the average is a slow-moving copy of the current load
        let avg_id = Id::new("cb_cpu_avg");
        let avg: f32 = ui.ctx().data(|d| d.get_temp(avg_id)).unwrap_or(load);
        let avg = avg + (load - avg) * 0.05;
        ui.ctx().data_mut(|d| d.insert_temp(avg_id, avg));
        // the meter staying high for a while: a hint (at most every two minutes) naming the
        // busiest unfrozen track to freeze
        {
            let now = ui.input(|i| i.time);
            let (since_id, told_id) = (Id::new("cb_cpu_high_since"), Id::new("cb_cpu_told"));
            let since: Option<f64> = ui.ctx().data(|d| d.get_temp(since_id));
            let told: f64 = ui.ctx().data(|d| d.get_temp(told_id)).unwrap_or(f64::MIN);
            if avg > 75.0 && self.rv.playing {
                let since = since.unwrap_or(now);
                ui.ctx().data_mut(|d| d.insert_temp(since_id, since));
                if now - since > 8.0 && now - told > 120.0 {
                    ui.ctx().data_mut(|d| d.insert_temp(told_id, now));
                    let msg = cpu_hint(&self.song);
                    self.notify(&msg);
                }
            } else {
                ui.ctx().data_mut(|d| d.remove::<f64>(since_id));
            }
        }
        let shown = if self.prefs.cpu_current { load } else { avg };
        let meter_r = Rect::from_min_max(cpu.min, pos2(cpu.right() - 12.0, cpu.bottom()));
        let cresp = ui.interact(meter_r, Id::new("cb_cpu"), Sense::HOVER);
        if self.prefs.cpu_meter {
            p.rect_filled(Rect::from_min_size(pos2(cpu.left() + 3.0, cy - 7.0), vec2(3.0, 14.0)), crate::theme::rr(1.0), crate::theme::g(70));
            let fillh = (shown / 100.0).clamp(0.05, 1.0) * 14.0;
            p.rect_filled(Rect::from_min_size(pos2(cpu.left() + 3.0, cy + 7.0 - fillh), vec2(3.0, fillh)), crate::theme::rr(1.0), if shown > 80.0 { RED } else { ACCENT() });
            p.text(pos2(cpu.center().x - 4.0, cy), Align2::CENTER_CENTER, format!("{shown:.0} %"), font.clone(), FIELD_TXT());
        }
        self.hint(&cresp, "CPU Meter", "How much of the available audio time the engine uses; near or over 100% the sound can drop out. The arrow beside it has the meter's options.");
        let ca = Rect::from_center_size(pos2(cpu.right() - 6.0, cy), vec2(12.0, 18.0));
        let caresp = crate::craftpress::press(ui, Id::new("cb_cpu_menu"), ca, cb_name("cb_cpu_menu"), crate::craftpress::Kind::Button, None, false);
        crate::widgets::chevron(&p, ca.center(), if caresp.hovered() { crate::theme::g(255) } else { GLYPH() }, 1.4);
        egui::Popup::menu(&caresp).style(crate::menus::themed_popup).show(|ui| {
            let mut ch = false;
            ch |= ui.checkbox(&mut self.prefs.cpu_meter, "Enable CPU Meter").changed();
            ui.separator();
            ui.label(format!("Average   {avg:.0} %"));
            ui.label(format!("Current   {load:.0} %"));
            // what Delay Compensation holds everything back (Options > Delay Compensation)
            let pdc_ms = self.rv.pdc_total as f32 * 1000.0 / self.rv.sr.max(1.0);
            ui.label(if self.song.delay_comp { format!("Delay Compensation   {pdc_ms:.1} ms") } else { "Delay Compensation   off".to_string() });
            ui.label(egui::RichText::new("Meter Text Shows:").color(DIM()));
            ui.horizontal(|ui| {
                if ui.selectable_label(!self.prefs.cpu_current, "Average").clicked() {
                    self.prefs.cpu_current = false;
                    ch = true;
                }
                if ui.selectable_label(self.prefs.cpu_current, "Current").clicked() {
                    self.prefs.cpu_current = true;
                    ch = true;
                }
            });
            ui.separator();
            ch |= ui.checkbox(&mut self.prefs.cpu_warn, "Warn on Current CPU Overload").changed();
            ui.separator();
            let mut on = self.audio_on;
            if ui.checkbox(&mut on, "Audio Engine On").changed() {
                self.toggle_audio_engine();
                ui.close();
            }
            if ui.button("Configure Audio...").clicked() {
                self.show_prefs = true;
                self.prefs_tab = 1;
                ui.close();
            }
            if ch {
                self.prefs.save();
            }
        });
        self.hint(&caresp, "CPU Meter Options", "Show or hide the meter, choose average or current load, the overload warning, and the audio settings.");
        let srr = rx(59.0, 176.0);
        field(&p, srr, false);
        let srresp = crate::craftpress::press(ui, Id::new("cb_sr"), srr, cb_name("cb_sr"), crate::craftpress::Kind::Button, None, false);
        // (from the read-only view: no lock on the engine every frame)
        let sr_khz = self.rv.sr / 1000.0;
        p.text(srr.center(), Align2::CENTER_CENTER, format!("{sr_khz:.1} kHz"), font.clone(), FIELD_TXT());
        if srresp.clicked() {
            self.show_prefs = true;
            self.prefs_tab = 1;
        }
        self.hint(&srresp, "Sample Rate", "The audio output's sample rate. Click for the audio settings.");
        let mm = rx(35.0, 259.0);
        let mmresp = crate::craftpress::press(ui, Id::new("cb_midimap"), mm, cb_name("cb_midimap"), crate::craftpress::Kind::Button, None, false);
        if self.midi_map_mode {
            p.rect_filled(mm, crate::theme::rr(3.0), Color32::from_rgb(54, 73, 125));
        } else {
            craft_tile(&p, mm, false, mmresp.hovered());
        }
        p.text(mm.center(), Align2::CENTER_CENTER, "MIDI", font.clone(), FIELD_TXT());
        if mmresp.clicked() {
            self.toggle_map_mode(false);
        }
        self.hint(&mmresp, "MIDI Map Mode", "Switches MIDI Map mode on or off (Ctrl+M): click a control tinted blue, then move a knob or hit a pad on your MIDI controller to tie them together.");
        // the remote In / Out lights: a mapped key or MIDI control moving a control, and
        // feedback going out to a control surface
        let rio = rx(16.0, 298.0);
        tiny_lights(&p, rio, if lit(self.remote_in_at) { flash } else { dim_l }, if lit(self.remote_out_at) { flash } else { dim_l });
        let rioresp = ui.interact(rio, Id::new("cb_remote_io"), Sense::HOVER);
        self.hint(&rioresp, "Remote In / Out Indicators", "The top light flashes when a mapped key or MIDI control moves a control (Key and MIDI Map Mode tie them); the bottom one when AbleCraft sends lights and fader positions back to a control surface.");
        let km = rx(32.0, 318.0);
        let kmresp = crate::craftpress::press(ui, Id::new("cb_keymap"), km, cb_name("cb_keymap"), crate::craftpress::Kind::Button, None, false);
        if self.key_map_mode {
            p.rect_filled(km, crate::theme::rr(3.0), Color32::from_rgb(160, 100, 40));
        } else {
            craft_tile(&p, km, false, kmresp.hovered());
        }
        p.text(km.center(), Align2::CENTER_CENTER, "Key", font, FIELD_TXT());
        if kmresp.clicked() {
            self.toggle_map_mode(true);
        }
        self.hint(&kmresp, "Key Map Mode", "Switches Key Map mode on or off (Ctrl+K): click a control tinted orange, then press a computer key to tie them together.");
        }
        let kb = rx(22.0, if hide_meters { 66.0 } else { 354.0 });
        let kbresp = icon_toggle(ui, &p, "cb_keys", kb, self.keys_on, &crate::icons::PIANO);
        if kbresp.clicked() {
            self.keys_on = !self.keys_on;
            self.prefs.computer_keyboard = self.keys_on;
            self.prefs.save();
        }
        self.hint(&kbresp, "Computer MIDI Keyboard", "A W S E D F T G Y H U J K play notes on the selected or armed track. Z/X change octave, C/V velocity (M).");
        let dm = rx(22.0, if hide_meters { 94.0 } else { 380.0 });
        let dmresp = icon_toggle(ui, &p, "cb_draw", dm, self.draw_mode, &crate::icons::PENCIL);
        if dmresp.clicked() {
            self.draw_mode = !self.draw_mode;
        }
        self.hint(&dmresp, "Draw Mode", "When on, a single click in the note editor draws a note (B).");
    }

    pub fn status_bar(&mut self, ui: &mut egui::Ui) {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        let cy = full.center().y;
        let ic = pos2(full.left() + 12.0, cy);
        let iresp = crate::craftpress::press(ui, Id::new("sb_info"), Rect::from_center_size(ic, vec2(18.0, 18.0)), cb_name("sb_info"), crate::craftpress::Kind::Button, None, false);
        // filled with the theme's colour while the Info View is open; off, the "i" itself is in
        // the theme's colour on a dark disc, so the button is easy to find either way (the
        // person's ask: inverted on and off). Switched on but without room on a narrow window:
        // a ring.
        let (disc, glyph) = sb_toggle_colors(self.info_shown, iresp.hovered());
        p.circle_filled(ic, 8.5, disc);
        if self.info_on() && !self.info_shown {
            p.circle_stroke(ic, 8.5, Stroke::new(1.5, crate::theme::hot()));
        }
        p.text(ic, Align2::CENTER_CENTER, "i", FontId::proportional(12.0), glyph);
        if iresp.clicked() {
            self.toggle_info_view();
        }
        self.hint(&iresp, "Info View", if self.info_on() && !self.info_shown { "On, but the window is too narrow to show it beside the Clip and Device views: widen the window (a click switches it off)." } else { "Shows or hides help for whatever is under the pointer (?)." });
        // beside it, the History panel's button: every step of the Set's undo history
        let hc = pos2(full.left() + 33.0, cy);
        let hresp = crate::craftpress::press(ui, Id::new("sb_history"), Rect::from_center_size(hc, vec2(18.0, 18.0)), cb_name("sb_history"), crate::craftpress::Kind::Button, None, false);
        let (disc, glyph) = sb_toggle_colors(self.history_shown, hresp.hovered());
        p.circle_filled(hc, 8.5, disc);
        if self.history_on() && !self.history_shown {
            p.circle_stroke(hc, 8.5, Stroke::new(1.5, crate::theme::hot()));
        }
        crate::icons::draw(&p, Rect::from_center_size(hc, vec2(11.0, 11.0)), &crate::icons::HISTORY, glyph);
        if hresp.clicked() {
            self.toggle_history_panel();
        }
        self.hint(&hresp, "History Panel", &format!("Shows or hides the History panel: every step you took, newest at the bottom. Click a step to go back to it ({}).", crate::commands::keys("view.history_panel")));
        // right-hand side, like the original: ▶ + clip overview, detail toggle, track name,
        // a miniature of the device chain, then the mixer toggle and its menu
        let right_w = 630.0;
        let xf_w = if self.show_xfader { 220.0 } else { 0.0 };
        let sf = Rect::from_min_max(pos2(full.left() + 52.0, cy - 11.0), pos2(full.right() - right_w - xf_w, cy + 11.0));
        p.rect_filled(sf, crate::theme::rr(2.0), WIN());
        // with the Info View open the help goes there, so the status line keeps to status messages
        let text = match &self.info_last {
            // (the Info View on screen, not merely switched on: a narrow window can leave it no room)
            Some((t, d)) if !self.info_shown => format!("{t}: {d}"),
            // (stems being separated: how far, before what was said last)
            _ => self.stem_run.as_ref().map(|r| format!("{}    ", r.progress())).unwrap_or_default() + &self.status,
        };
        // one line: text longer than the field ends in an ellipsis (the Info View, the i at the
        // left, shows all of it)
        let mut job = egui::text::LayoutJob::single_section(text, egui::TextFormat::simple(FontId::proportional(12.0), crate::theme::g(200)));
        job.wrap = egui::text::TextWrapping::truncate_at_width(sf.width() - 16.0);
        let galley = ui.painter().layout_job(job);
        p.with_clip_rect(sf).galley(pos2(sf.left() + 8.0, cy - galley.size().y / 2.0), galley, crate::theme::g(200));
        // crossfader (when shown from the mixer menu), just right of the status line
        if self.show_xfader {
            let xr = Rect::from_min_max(pos2(full.right() - right_w - xf_w + 6.0, cy - 11.0), pos2(full.right() - right_w - 6.0, cy + 11.0));
            p.rect_filled(xr, crate::theme::rr(2.0), WIN());
            let slot = xr.shrink2(vec2(22.0, 6.0));
            let resp = crate::craftpress::press(ui, Id::new("xfader"), slot.expand2(vec2(2.0, 5.0)), "Crossfader", crate::craftpress::Kind::Button, None, true);
            p.text(pos2(xr.left() + 8.0, cy), Align2::LEFT_CENTER, "A", tiny(), DIM());
            p.text(pos2(xr.right() - 8.0, cy), Align2::RIGHT_CENTER, "B", tiny(), DIM());
            p.rect_filled(slot, crate::theme::rr(2.0), crate::theme::g(40));
            p.line_segment([pos2(slot.center().x, slot.top() - 2.0), pos2(slot.center().x, slot.bottom() + 2.0)], Stroke::new(1.0, crate::theme::g(96)));
            let hx = slot.left() + self.song.xfader * (slot.width() - 14.0);
            p.rect_filled(Rect::from_min_size(pos2(hx, slot.top() - 3.0), vec2(14.0, slot.height() + 6.0)), crate::theme::rr(2.0), ACCENT());
            let was = self.song.xfader;
            // (held where it was taken hold of, and by its middle for a press beside it: read as its
            // left edge, a press moved it towards B - #1482)
            let grab_id = Id::new("xfader_grab");
            if resp.drag_started() || resp.clicked() {
                let press = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos());
                let grab = press.map(|p| p.x - hx).filter(|g| (0.0..=14.0).contains(g)).unwrap_or(7.0);
                ui.ctx().data_mut(|m| m.insert_temp(grab_id, grab));
            }
            if (resp.dragged() || resp.clicked())
                && let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                    let grab = ui.ctx().data(|m| m.get_temp::<f32>(grab_id)).unwrap_or(7.0);
                    self.song.xfader = ((pos.x - grab - slot.left()) / (slot.width() - 14.0)).clamp(0.0, 1.0);
                }
            if resp.double_clicked() {
                self.song.xfader = 0.5;
            }
            if self.song.xfader != was {
                self.changed();
            }
            self.hint(&resp, "Crossfader", "Blends between tracks assigned to A and B. Double-click to centre. Hide it from the mixer menu (the arrow at the far right).");
        }

        // two selectors, like the original: [arrow | clip overview] and [arrow | track name |
        // device chain miniature]. The one showing in the bottom panel has a lit ▲; the other a ▶.
        let (clip_shown, dev_shown) = self.bottom_views();
        let arrow_btn = |ui: &mut egui::Ui, c: egui::Pos2, id: &str, lit: bool| -> egui::Response {
            let r = Rect::from_center_size(c, vec2(20.0, 20.0));
            let resp = crate::craftpress::press(ui, Id::new(id), r, cb_name(id), crate::craftpress::Kind::Button, None, false);
            let p = ui.painter();
            p.rect_filled(r, crate::theme::rr(2.0), if lit { ACCENT() } else if resp.hovered() { HOVER() } else { WIN() });
            let tri = if lit {
                vec![pos2(c.x - 5.0, c.y + 3.0), pos2(c.x + 5.0, c.y + 3.0), pos2(c.x, c.y - 4.0)]
            } else {
                vec![pos2(c.x - 3.0, c.y - 5.0), pos2(c.x + 4.0, c.y), pos2(c.x - 3.0, c.y + 5.0)]
            };
            p.add(Shape::convex_polygon(tri, if lit { crate::theme::btn_text(ACCENT()) } else { GLYPH() }, Stroke::NONE));
            resp
        };
        // clip selector
        let ca = pos2(full.right() - right_w + 16.0, cy);
        let caresp = arrow_btn(ui, ca, "sb_clipsel", clip_shown);
        if caresp.clicked() {
            if ui.input(|i| i.modifiers.alt) {
                self.toggle_detail_mode();
                self.show_second = false;
            } else {
                self.toggle_bottom_view(DetailMode::Clip);
            }
        }
        self.hint(&caresp, "Clip View Toggle", "Shows or hides the Clip View at the bottom. It can sit above the Device View when both are on.\n\nAlt+click: swap between the Clip View and the Device View.");
        let xr = Rect::from_min_max(pos2(ca.x + 14.0, cy - 11.0), pos2(full.right() - 346.0, cy + 11.0));
        p.rect_filled(xr, crate::theme::rr(2.0), WIN());
        {
            // the clip overview: a miniature of the selected clip's notes (or waveform)
            let resp = crate::craftpress::press(ui, Id::new("sb_clipview"), xr, cb_name("sb_clipview"), crate::craftpress::Kind::Button, None, false);
            let mp = p.with_clip_rect(xr.shrink(2.0));
            // (the clip itself, not a copy of it with all its notes every frame)
            if let Some(c) = self.sel.clip().and_then(|c| self.clip_ref(c)) {
                let inner = xr.shrink2(vec2(4.0, 4.0));
                let len = overview_len(c) as f32;
                if c.is_audio() {
                    // (from its start to its end, as the playhead goes: the whole file was drawn there,
                    // however little of it the clip plays - #1626)
                    if c.audio.as_ref().is_some_and(|a| a.data.is_some()) {
                        crate::arrange::draw_clip_body(&mp, inner, c, len as f64, self.song.tempo, crate::theme::g(120));
                    }
                } else if !c.notes.is_empty() {
                    let lo = c.notes.iter().map(|n| n.pitch).min().unwrap_or(60) as f32;
                    let hi = c.notes.iter().map(|n| n.pitch).max().unwrap_or(60) as f32;
                    let span = (hi - lo).max(1.0);
                    // (a few notes a pixel at most: 100,000 notes in a strip this wide would be
                    // drawn on top of each other)
                    let stride = (c.notes.len() / (inner.width().max(1.0) as usize * 4)).max(1);
                    for n in c.notes.iter().step_by(stride) {
                        let x0 = inner.left() + n.start as f32 / len * inner.width();
                        let x1 = inner.left() + ((n.start + n.len) as f32 / len * inner.width()).max(x0 + 1.5 - inner.left());
                        let y = inner.bottom() - (n.pitch as f32 - lo) / span * (inner.height() - 2.0) - 1.0;
                        mp.line_segment([pos2(x0, y), pos2(x1.min(inner.right()), y)], Stroke::new(2.0, crate::theme::g(120)));
                    }
                }
                // the play position through a playing session clip
                if let Some(prog) = self.overview_playhead(c) {
                    let px = inner.left() + prog * inner.width();
                    mp.line_segment([pos2(px, xr.top() + 2.0), pos2(px, xr.bottom() - 2.0)], Stroke::new(1.0, Color32::WHITE));
                }
            }
            if resp.clicked() {
                self.show_bottom(DetailMode::Clip);
            }
            self.hint(&resp, "Clip Overview", "A miniature of the selected clip's whole contents. Click it to open the clip in the panel at the bottom.");
        }
        // device selector: arrow, track name, then the chain miniature
        let da = pos2(full.right() - 324.0, cy);
        let daresp = arrow_btn(ui, da, "sb_detail", dev_shown);
        if daresp.clicked() {
            if ui.input(|i| i.modifiers.alt) {
                self.toggle_detail_mode();
                self.show_second = false;
            } else {
                self.toggle_bottom_view(DetailMode::Devices);
            }
        }
        self.hint(&daresp, "Device View Toggle", "Shows or hides the selected track's instruments and effects at the bottom. The Device View has one height: shown or hidden.\n\nAlt+click: swap between the Clip View and the Device View.");
        let dr = Rect::from_center_size(da, vec2(20.0, 20.0));
        let what = self.song.track(self.sel.track()).map(|t| t.name.clone()).unwrap_or_default();
        let wr = Rect::from_min_max(pos2(dr.right() + 4.0, full.top() + 3.0), pos2(full.right() - 226.0, full.bottom() - 3.0));
        let wresp = crate::craftpress::press(ui, Id::new("sb_devsel"), wr, cb_name("sb_devsel"), crate::craftpress::Kind::Button, None, false);
        if wresp.hovered() {
            p.rect_filled(wr, crate::theme::rr(2.0), crate::theme::g(58));
        }
        p.with_clip_rect(wr).text(pos2(dr.right() + 8.0, cy), Align2::LEFT_CENTER, what, FontId::proportional(14.0), crate::theme::g(215));
        if wresp.clicked() {
            self.show_bottom(DetailMode::Devices);
        }
        self.hint(&wresp, "Device View Selector", "The selected track. Click to show its instruments and effects in the panel at the bottom.");
        // a miniature of the selected track's device chain; click it for the devices
        let mr = Rect::from_min_max(pos2(full.right() - 220.0, cy - 13.0), pos2(full.right() - 84.0, cy + 13.0));
        let mresp = crate::craftpress::press(ui, Id::new("sb_chainmini"), mr, cb_name("sb_chainmini"), crate::craftpress::Kind::Button, None, false);
        p.rect_filled(mr, crate::theme::rr(4.0), crate::theme::g(30));
        p.rect_stroke(mr, crate::theme::rr(4.0), Stroke::new(1.5, if mresp.hovered() || (self.show_detail && self.detail == DetailMode::Devices) { crate::theme::g(150) } else { crate::theme::g(90) }), StrokeKind::Inside);
        if let Some(t) = self.song.track(self.sel.track()) {
            let inner = mr.shrink2(vec2(4.0, 3.0));
            let devs = &t.devices;
            let total: f32 = devs.iter().map(|d| if d.folded { 1.0 } else { 4.0 + d.params.len() as f32 * 0.35 }).sum::<f32>().max(1.0);
            let mut x = inner.left();
            let mp = p.with_clip_rect(inner);
            for d in devs {
                let w = (if d.folded { 1.0 } else { 4.0 + d.params.len() as f32 * 0.35 }) / total * inner.width() - 1.0;
                let dr2 = Rect::from_min_size(pos2(x, inner.top()), vec2(w.max(2.0), inner.height()));
                mp.rect_filled(dr2, crate::theme::rr(1.0), crate::theme::g(58));
                mp.rect_filled(Rect::from_min_size(dr2.min, vec2(dr2.width(), 3.0)), 0.0, if d.on { crate::theme::g(110) } else { crate::theme::g(70) });
                // tiny knobs, coloured like the real ones
                let cols = ((dr2.width() - 2.0) / 5.0).floor().max(0.0) as usize;
                for k in 0..cols.min(d.params.len()) {
                    for row in 0..2 {
                        let c = pos2(dr2.left() + 3.0 + k as f32 * 5.0, dr2.top() + 8.0 + row as f32 * 7.0);
                        mp.circle_filled(c, 1.3, if d.on { ACCENT() } else { crate::theme::g(90) });
                    }
                }
                x += w + 1.0;
            }
            if devs.is_empty() {
                mp.text(inner.center(), Align2::CENTER_CENTER, "empty", tiny(), DIM());
            }
        }
        if mresp.clicked() {
            self.show_bottom(DetailMode::Devices);
        }
        self.map_menu(&mresp);
        self.hint(&mresp, "Device Chain Overview", "A miniature of the selected track's devices. Click it to show them in the panel at the bottom.");
        // mixer toggle and its menu (which parts of the mixer show)
        let cv = Rect::from_center_size(pos2(full.right() - 44.0, cy), vec2(22.0, 20.0));
        let cvresp = crate::craftpress::press(ui, Id::new("sb_mixer"), cv, cb_name("sb_mixer"), crate::craftpress::Kind::Button, None, false);
        let col = if self.show_mixer { ACCENT() } else { GLYPH() };
        for (k, h) in [6.0, 10.0, 7.0, 12.0].iter().enumerate() {
            let x = cv.left() + 5.0 + k as f32 * 3.5;
            p.line_segment([pos2(x, cy + 6.0 - h), pos2(x, cy + 6.0)], Stroke::new(2.0, col));
        }
        if cvresp.clicked() {
            self.show_mixer = !self.show_mixer;
        }
        self.hint(&cvresp, "Mixer", "Shows or hides the mixer (Ctrl+Alt+M). The small arrow beside it picks which mixer parts show.");
        let ma = Rect::from_center_size(pos2(full.right() - 22.0, cy), vec2(14.0, 18.0));
        let maresp = crate::craftpress::press(ui, Id::new("sb_mixer_menu"), ma, cb_name("sb_mixer_menu"), crate::craftpress::Kind::Button, None, false);
        p.add(Shape::convex_polygon(vec![pos2(ma.center().x - 4.0, cy - 2.0), pos2(ma.center().x + 4.0, cy - 2.0), pos2(ma.center().x, cy + 3.0)], if maresp.hovered() { crate::theme::g(255) } else { DIM() }, Stroke::NONE));
        egui::Popup::menu(&maresp).style(crate::menus::themed_popup).show(|ui| {
            ui.checkbox(&mut self.show_mixer, "Mixer");
            ui.separator();
            ui.checkbox(&mut self.show_io, with_keys("In/Out                 ", "view.show_io"));
            ui.checkbox(&mut self.show_sends, with_keys("Sends                  ", "view.show_sends"));
            ui.checkbox(&mut self.show_xfader, "Crossfader");
            ui.separator();
            ui.checkbox(&mut self.show_returns, with_keys("Return Tracks      ", "view.show_returns"));
        });
        self.hint(&maresp, "Mixer Options", "Choose which parts of the mixer show: In/Out, Sends, Crossfader.");
    }
}

/// A position or length as typed text, e.g. "9.1.1" (or "4.0.0" for a length).
pub(crate) fn bbs_text(beat: f64, bl: f64, length: bool) -> String {
    let (bar, bt, six) = crate::widgets::bbs_parts(beat, bl);
    let o = if length { 0 } else { 1 };
    format!("{}.{}.{}", bar + o, bt + o, six + o)
}


#[cfg(test)]
mod typing_tests {
    /// Esc as the runtime's Cancel (no Escape key in egui's input) lets go of a selected Control
    /// Bar number field, as egui's key does (#1032: it stayed selected, and the next digit typed a
    /// new tempo).
    #[test]
    fn esc_as_the_runtimes_cancel_lets_go_of_a_number_field() {
        let ctx = egui::Context::default();
        let key = egui::Id::new("cb_field_focus");
        let field = egui::Id::new("tempo_field_test");
        ctx.data_mut(|d| d.insert_temp(key, field));
        crate::craftui::cancel_for_test(true);
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let resp = ui.interact(egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(40.0, 16.0)), field, egui::Sense::click());
            let _ = super::field_focus(ui, field, &resp);
        })
        .drop_without_applying_deltas();
        crate::craftui::cancel_for_test(false);
        assert_eq!(ctx.data(|d| d.get_temp::<egui::Id>(key)), None, "the field let go of");
    }

    use super::*;

    #[test]
    fn typed_positions_and_lengths() {
        // 4/4: a bar is 4 beats
        let song = crate::model::Song::empty();
        let (place, length) = (Bars::Place(&song), Bars::Length(4.0));
        assert_eq!(place.parse("1.1.1"), Some(0.0));
        assert_eq!(place.parse("9.1.1"), Some(32.0));
        assert_eq!(place.parse("3,2,3"), Some(8.0 + 1.0 + 0.5));
        assert_eq!(place.parse("5"), Some(16.0));
        assert_eq!(length.parse("4.0.0"), Some(16.0));
        assert_eq!(length.parse("0.2.0"), Some(2.0));
        assert_eq!(place.parse("abc"), None);
        assert_eq!(bbs_text(32.0 + 1.5, 4.0, false), "9.2.3");
    }
}

#[cfg(test)]
mod typed_value_tests {
    use super::*;

    /// A typed tempo or position must be a finite number, and a position's parts at most a
    /// million (#73, #297).
    #[test]
    fn typed_values_must_be_finite_and_in_range() {
        assert_eq!(parse_tempo("128,5"), Some(128.5));
        assert_eq!(parse_tempo("5000"), Some(999.0));
        for bad in ["nan", "NaN", "inf", "-inf"] {
            assert_eq!(parse_tempo(bad), None, "{bad}");
        }
        let song = crate::model::Song::empty();
        assert_eq!(Bars::Place(&song).parse("2.1.1"), Some(4.0));
        for bad in ["nan", "inf.1.1", "1e300", "99999999999999999999.1.1", "1.1.1e9"] {
            assert_eq!(Bars::Place(&song).parse(bad), None, "{bad}");
        }
    }

    /// The position and loop fields read a beat a hair under a line as the line, as the other
    /// displays do: 3.9999999 beats in 4/4 is '2.1.1', not '1.4.4' (#730).
    #[test]
    fn the_fields_read_positions_as_the_other_displays_do() {
        let song = crate::model::Song::empty();
        let place = Bars::Place(&song);
        assert_eq!(place.parts(3.999_999_9), [2, 1, 1]);
        assert_eq!(Bars::Length(4.0).parts(3.999_999_9), [1, 0, 0], "a length");
        assert_eq!(place.parts(5.25), [2, 2, 2]);
        let shown = crate::widgets::fmt_pos(&song, 3.999_999_9);
        let [a, b, c] = place.parts(3.999_999_9);
        assert_eq!(format!("{a}. {b}. {c}"), shown, "the same as the other displays");
    }
}

/// The status bar's clip overview draws a huge clip in place: no copy of its notes each frame,
/// and only a few notes a pixel (#178).
#[cfg(test)]
mod status_overview_tests {
    use crate::app::{App, ClipSel};
    use crate::model::{Clip, Note, TrackKind};

    #[test]
    fn a_huge_clip_is_drawn_without_a_copy() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let mut c = Clip::midi("huge", [1, 2, 3], 4096.0);
        c.notes = (0..100_000).map(|i| Note { pitch: 36 + (i % 48) as u8, start: i as f64 * 0.04, len: 0.03, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }).collect();
        app.song.tracks[t].slots[0] = Some(c);
        app.finish_edit();
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        let ctx = egui::Context::default();
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 26.0));
        let frame = |app: &mut App| {
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ui| app.status_bar(ui));
            out.textures_delta.clear();
            out.shapes.len()
        };
        frame(&mut app);
        let (big, shapes) = crate::alloc_count::largest(|| frame(&mut app));
        let notes_bytes = 100_000 * std::mem::size_of::<Note>();
        assert!(big < notes_bytes / 4, "no copy of the clip's notes: largest allocation {big} bytes (the notes take {notes_bytes})");
        assert!(shapes < 20_000, "a few notes a pixel, not all 100,000: {shapes} shapes");
    }
}

/// The control bar's buttons and drag fields are CraftLibs press targets: a screen reader finds
/// them by name, a click on the Metronome turns it on, and a drag up on the tempo's whole number
/// raises the tempo.
#[cfg(test)]
mod craft_target_tests {
    use crate::app::App;
    use egui::{Event, vec2};

    #[test]
    fn the_control_bars_targets_are_named_and_answer_clicks_and_drags() {
        let mut app = App::for_tests();
        app.metronome = false;
        let tempo0 = app.song.tempo;
        let mut h = crate::testui::Harness::new(2200.0, 60.0);
        let mut view = |ui: &mut egui::Ui| {
            let ctx = ui.ctx().clone();
            app.control_bar(ui, &ctx)
        };
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        for name in ["Play", "Stop", "Record", "Metronome", "Tempo", "Loop"] {
            assert!(h.find(name).is_some(), "{name} is named: {:?}", h.labels());
        }
        let m = h.find("Metronome").unwrap();
        h.click(m.center(), false, &mut view);
        let t = h.find("Tempo").unwrap().center();
        let b = crate::testui::button;
        h.frame(vec![Event::PointerMoved(t)], &mut view);
        h.frame(vec![b(t, true)], &mut view);
        for k in 1..=6 {
            h.frame(vec![Event::PointerMoved(t - vec2(0.0, 5.0 * k as f32))], &mut view);
        }
        h.frame(vec![b(t - vec2(0.0, 30.0), false)], &mut view);
        drop(view);
        assert!(app.metronome, "the click turned the Metronome on");
        assert!(app.song.tempo > tempo0, "the drag raised the tempo: {} from {tempo0}", app.song.tempo);
    }
}

/// The name a screen reader speaks for the control bar's and status bar's target `id` (they are
/// CraftLibs press targets, `craftpress::press`).
fn cb_name(id: &str) -> &'static str {
    match id {
        "cb_browser" => "Browser",
        "cb_browser_menu" => "Browser Options",
        "cb_ext" => "External Sync",
        "cb_tap" => "Tap Tempo",
        "cb_metro" => "Metronome",
        "cb_metro_menu" => "Metronome Options",
        "cb_quant" => "Quantization",
        "cb_scale" => "Scale Mode",
        "cb_root" => "Scale Root",
        "cb_scalename" => "Scale Name",
        "cb_follow" => "Follow",
        "cb_play" => "Play",
        "cb_stop" => "Stop",
        "cb_rec" => "Record",
        "cb_overdub" => "Overdub",
        "cb_autoarm" => "Automation Arm",
        "cb_reenable" => "Re-Enable Automation",
        "cb_capture" => "Capture MIDI",
        "cb_sessrec" => "Session Record",
        "cb_punchin" => "Punch In",
        "cb_loop" => "Loop",
        "cb_punchout" => "Punch Out",
        "cb_arrview" => "Arrangement View",
        "cb_sessview" => "Session View",
        "cb_cpu_menu" => "CPU Options",
        "cb_sr" => "Sample Rate",
        "cb_midimap" => "MIDI Map Mode",
        "cb_keymap" => "Key Map Mode",
        "cb_keys" => "Computer MIDI Keyboard",
        "cb_draw" => "Draw Mode",
        "sb_info" => "Info View",
        "sb_history" => "History",
        "sb_clipsel" => "Clip View",
        "sb_detail" => "Device View",
        "sb_clipview" => "Clip Overview",
        "sb_devsel" => "Track Devices",
        "sb_chainmini" => "Device Chain",
        "sb_mixer" => "Mixer",
        "sb_mixer_menu" => "Mixer Options",
        _ => "",
    }
}
