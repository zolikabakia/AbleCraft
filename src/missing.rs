//! What a Set refers to but this computer hasn't got: hosted plug-ins that aren't installed (or
//! don't load) and samples whose files aren't found. Each keeps its place and what it was - a
//! missing plug-in stays in its chain as a placeholder with its name, format and saved sound, a
//! clip with no file says so - so the Set can be seen as it was made and saved without loss.

use crate::app::App;
use crate::model::*;
use crate::plugins::Missing;
use crate::widgets::*;
use egui::{Align2, Color32, Id, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

/// The colour of "missing" marks: an amber warning.
pub const MISSING_COL: Color32 = Color32::from_rgb(232, 168, 56);

/// The colour of "missing" words on `ground`: the amber, darker on a light one until it reads
/// (#1480).
pub fn missing_ink(ground: Color32) -> Color32 {
    crate::theme::ink(MISSING_COL, ground)
}

/// The placeholder's width in the device chain.
pub const PLACEHOLDER_W: f32 = 250.0;

/// How a missing plug-in is named: its saved name and format, or its id when the Set is older
/// than saved names.
pub fn plugin_label(d: &Device) -> String {
    match d.plugin.as_ref().filter(|t| !t.name.is_empty()) {
        Some(t) if !t.format.is_empty() => format!("{} ({})", t.name, t.format),
        Some(t) => t.name.clone(),
        None => d.kind.clone(),
    }
}

/// Every hosted plug-in in the Set that isn't in this computer's plug-in list (by its label,
/// each once), at any depth of racks and kit returns. Uses the list only: no plug-in is loaded.
pub fn plugins_not_installed(song: &Song) -> Vec<String> {
    // (nor while the first plug-in scan runs: its list isn't there yet - #652)
    if crate::plugins::hosting_disabled() || crate::plugins::first_scan_running() {
        return vec![];
    }
    let known: Vec<String> = crate::plugins::list().into_iter().map(|e| e.id).collect();
    not_installed_in(song, &known)
}

/// As `plugins_not_installed`, against the plug-in ids `known` here.
fn not_installed_in(song: &Song, known: &[String]) -> Vec<String> {
    let mut out = vec![];
    for d in song.all_tracks().flat_map(|t| &t.devices) {
        d.each_inside(&mut |d| {
            if crate::plugins::is_hosted(&d.kind) && !known.iter().any(|k| crate::plugins::same_plugin(&d.kind, k)) {
                let l = plugin_label(d);
                if !out.contains(&l) {
                    out.push(l);
                }
            }
        });
    }
    out
}

/// The samples the Set refers to whose files weren't found (each path once).
pub fn samples_missing(song: &Song) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (_, a) in song.audio_refs() {
        if a.data.is_none() && !a.path.is_empty() && !out.contains(&a.path) {
            out.push(a.path.clone());
        }
    }
    out
}

/// `song` with only what plays in a file made of its arrangement (of the beats `part` of it, or the
/// whole), to ask what of that isn't here: an old take, a Session clip, a clip or a device switched off
/// with all that is inside it, and a frozen track's kept original aren't in it (#1567), nor what is on
/// a muted track, rack chain or drum pad, or outside `part` (#1591).
pub fn in_mix(song: &Song, part: Option<(f64, f64)>) -> Song {
    fn heard(ds: &mut Vec<Device>) {
        ds.retain(|d| d.on);
        for d in ds {
            // (with one soloed, those that aren't are as silent as the muted ones - #1782)
            if d.kind == "drum_kit" {
                let solo = d.pad_mix.iter().any(|m| m.solo);
                let muted: Vec<usize> = (0..d.pads.len().max(d.pad_mix.len())).filter(|&i| d.pad_mix.get(i).map_or(solo, |m| m.mute || solo && !m.solo)).collect();
                for &i in &muted {
                    if let Some(p) = d.pads.get_mut(i) {
                        *p = None;
                    }
                }
                d.chains.retain(|c| !muted.iter().any(|i| c.key_lo as usize == i + crate::fx::KIT_BASE_NOTE as usize));
            }
            let solo = d.kind == "rack" && d.chains.iter().any(|c| c.solo);
            d.chains.retain(|c| !c.mute && (c.solo || !solo));
            d.kit_returns.retain(|c| !c.mute);
            for c in d.chains.iter_mut().chain(d.kit_returns.iter_mut()) {
                heard(&mut c.devices);
            }
        }
    }
    let silent = silent_tracks(song);
    let mut mix = song.clone();
    for t in mix.all_tracks_mut() {
        t.slots.clear();
        t.takes.clear();
        t.frozen = None;
        if silent.contains(&t.uid) {
            t.arrangement.clear();
            t.devices.clear();
        }
        t.arrangement.retain(|a| a.clip.active && part.is_none_or(|(from, to)| a.start < to && a.start + a.len > from));
        heard(&mut t.devices);
    }
    mix
}

/// The tracks and returns of `song` whose sound goes nowhere: muted, and no other track takes it in as a
/// sidechain or an input; those inside a muted group, with no sends of their own; and those another
/// one's Solo turns off, that send to no soloed return (#1747).
fn silent_tracks(song: &Song) -> Vec<u64> {
    use crate::model::{AudioSrc, AutoTarget};
    let plan = crate::model::routing_plan(song);
    let mut used: Vec<u64> = vec![];
    for t in song.all_tracks() {
        for d in &t.devices {
            d.each_inside(&mut |d| used.extend(d.sidechain));
        }
    }
    for i in 0..song.tracks.len() {
        used.extend(plan.midi_from[i].map(|s| song.tracks[s].uid));
        used.extend(plan.midi_to[i].map(|_| song.tracks[i].uid));
        used.extend(match plan.audio_from[i] {
            Some(AudioSrc::Track(s)) => Some(song.tracks[s].uid),
            Some(AudioSrc::Return(k)) => song.returns.get(k).map(|r| r.uid),
            _ => None,
        });
    }
    let sends = |t: &Track, to: &dyn Fn(usize) -> bool| {
        let on = |lanes: &[crate::model::AutoLane]| lanes.iter().any(|l| matches!(l.target, AutoTarget::Send(k) if to(k)));
        t.sends.iter().enumerate().any(|(k, s)| *s > 0.0 && to(k)) || on(&t.auto) || t.arrangement.iter().any(|a| on(&a.clip.envelopes))
    };
    let mut out: Vec<u64> = song.tracks.iter().chain(&song.returns).filter(|t| t.mute && !used.contains(&t.uid)).map(|t| t.uid).collect();
    // (a soloed return hears the sends of the tracks turned off too)
    let (heard, rets) = song.solo_heard();
    let picked = song.returns.iter().any(|r| r.solo);
    let to_soloed = |k: usize| picked && rets.get(k) == Some(&true);
    let off = song.tracks.iter().zip(&heard).chain(song.returns.iter().zip(&rets)).filter(|(t, heard)| !**heard && !out.contains(&t.uid) && !used.contains(&t.uid) && !sends(t, &to_soloed));
    let off: Vec<u64> = off.map(|(t, _)| t.uid).collect();
    out.extend(off);
    // (groups inside groups: until no more are found)
    loop {
        let more: Vec<u64> = song.tracks.iter().enumerate().filter(|(i, t)| t.group.is_some() && !out.contains(&t.uid) && !used.contains(&t.uid) && !sends(t, &|_| true) && plan.audio_to[*i].is_some_and(|g| out.contains(&song.tracks[g].uid))).map(|(_, t)| t.uid).collect();
        if more.is_empty() {
            return out;
        }
        out.extend(more);
    }
}

/// A file's name from a path saved on any system (a Windows path read on Linux too).
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// What opening a Set adds to its "Opened ..." note: the plug-ins and samples it uses that
/// this computer hasn't got (empty when it has them all).
pub fn opening_note(song: &Song) -> String {
    let mut s = String::new();
    let plugs = plugins_not_installed(song);
    if !plugs.is_empty() {
        s += &format!(". Not installed here: {} (kept in the Set as placeholders)", plugs.join(", "));
    }
    let samples = samples_missing(song);
    if let Some(first) = samples.first() {
        s += &format!(". {} sample(s) not found (first: {}): File > Locate Missing Samples", samples.len(), file_name(first));
    }
    s
}

/// Draws "missing" over a clip body whose audio file wasn't found (the clip keeps its place
/// and length; it plays nothing until the file is found).
pub fn draw_missing_audio(p: &egui::Painter, body: Rect, path: &str) {
    if body.width() < 12.0 || body.height() < 6.0 {
        return;
    }
    // light diagonal hatching, then the file's name
    let clip = p.with_clip_rect(body.intersect(p.clip_rect()));
    // (only the lines on screen, counted: a clip can be a hundred million pixels wide, where a
    // step of ten pixels is too small to move an f32 on at all, and the loop never ended - #1233)
    let (step, vis) = (10.0f64, clip.clip_rect());
    let from = (body.left() - body.height()) as f64;
    let nth = |x: f32| ((x as f64 - from) / step).floor().max(0.0) as i64;
    let col = Color32::from_rgba_unmultiplied(MISSING_COL.r(), MISSING_COL.g(), MISSING_COL.b(), 60);
    if vis.is_positive() {
        for k in nth(vis.left() - body.height())..=nth(vis.right()) {
            let x = (from + k as f64 * step) as f32;
            clip.line_segment([pos2(x, body.bottom()), pos2(x + body.height(), body.top())], Stroke::new(1.0, col));
        }
    }
    // (on a ground of its own: the clip's colour is any colour - #1494)
    let ground = crate::theme::g(30);
    let text = clip.layout_no_wrap(format!("Missing: {}", file_name(path)), tiny(), missing_ink(ground));
    let r = Align2::LEFT_CENTER.anchor_size(pos2(body.left() + 4.0, body.center().y), text.size());
    clip.rect_filled(r.expand2(vec2(3.0, 1.0)), crate::theme::rr(2.0), ground);
    clip.galley(r.min, text, missing_ink(ground));
}

impl App {
    /// A hosted plug-in that isn't here, in its place in the chain: its name, format and maker,
    /// why it isn't playing, and - when the same plug-in is installed in another format - a
    /// button to use that one instead. Its saved sound (state) and controls stay in the Set, so
    /// saving here loses nothing. Returns 0 to delete it, as `device_panel` does.
    pub(crate) fn missing_plugin_panel(&mut self, ui: &mut egui::Ui, tr: TrackRef, di: usize, h: f32, d: &Device) -> Option<i32> {
        let why = crate::plugins::missing_without_loading(&d.kind);
        let tag = d.plugin.clone().unwrap_or_default();
        let (r, resp) = ui.allocate_exact_size(vec2(PLACEHOLDER_W, h), Sense::CLICK);
        let p = ui.painter().clone();
        let selected = self.sel.device() == Some(di);
        self.dev_rects.push((di, r));
        p.rect_filled(r, crate::theme::rr(3.0), PANEL2());
        p.rect_stroke(r, crate::theme::rr(3.0), Stroke::new(1.0, if selected { SEL() } else { MISSING_COL }), StrokeKind::Inside);
        if resp.clicked() {
            self.pick_device(di);
        }
        // the title: its name, and a button to remove it
        let title = Rect::from_min_size(r.min, vec2(r.width(), 20.0));
        p.rect_filled(title, crate::theme::rr(3.0), crate::theme::g(if selected { 78 } else { 56 }));
        let name = if tag.name.is_empty() { "Unknown plug-in".to_string() } else { tag.name.clone() };
        // (up to the button: cut on both sides, it lost its first letters - #1525)
        let name_r = Rect::from_min_max(title.min, pos2(title.right() - 22.0, title.bottom()));
        p.with_clip_rect(name_r).text(pos2(title.left() + 8.0, title.center().y), Align2::LEFT_CENTER, &name, small(), TEXT());
        let tresp = ui.interact(name_r, Id::new(("dtitle", d.uid)), Sense::CLICK | Sense::DRAG);
        if tresp.clicked() {
            self.pick_device(di);
        }
        if tresp.drag_started() {
            self.dev_drag = Some((tr, di));
            self.pick_device(di);
        }
        let xr = Rect::from_center_size(pos2(title.right() - 11.0, title.center().y), vec2(16.0, 16.0));
        let xresp = ui.interact(xr, Id::new(("dmissing_x", d.uid)), Sense::CLICK);
        p.text(xr.center(), Align2::CENTER_CENTER, "\u{00D7}", small(), if xresp.hovered() { TEXT() } else { DIM() });
        if xresp.on_hover_text("Remove this plug-in from the chain").clicked() {
            return Some(0);
        }
        // what it was and why it is silent
        let body = Rect::from_min_max(pos2(r.left() + 8.0, title.bottom() + 6.0), pos2(r.right() - 8.0, r.bottom() - 6.0));
        let mut y = body.top();
        let mut line = |text: String, col: Color32, font: egui::FontId| {
            let g = ui.painter().layout(text, font, col, body.width());
            let hgt = g.size().y;
            if y + hgt <= body.bottom() {
                p.galley(pos2(body.left(), y), g, col);
            }
            y += hgt + 4.0;
        };
        let head = match why {
            Missing::NotInstalled => "Plug-in missing",
            Missing::WontLoad => "Plug-in didn't load",
            Missing::HostingOff => "Plug-ins are off",
        };
        line(head.to_string(), missing_ink(PANEL2()), egui::FontId::proportional(12.5));
        let mut what = String::new();
        if !tag.format.is_empty() {
            what += &format!("{} plug-in", tag.format);
        }
        if !tag.vendor.is_empty() {
            what += &format!("{}by {}", if what.is_empty() { "" } else { " " }, tag.vendor);
        }
        if tag.name.is_empty() {
            what += &format!("{}id {}", if what.is_empty() { "" } else { ", " }, d.kind);
        }
        if !what.is_empty() {
            line(what, TEXT(), tiny());
        }
        let reason = match why {
            Missing::NotInstalled => "Not installed on this computer (or not found by the last plug-in scan). Install it, then Settings > Plug-Ins > Rescan and open the Set again.",
            Missing::WontLoad => "It is installed here but didn't load - the log says why. A newer version of it, or its other format, may load.",
            Missing::HostingOff => "This run of AbleCraft hosts no plug-ins.",
        };
        line(reason.to_string(), DIM(), tiny());
        line("Its sound and settings are kept in the Set: saving here loses nothing.".to_string(), DIM(), tiny());
        // the same plug-in in another format, offered in its place
        let alt = crate::plugins::same_elsewhere(&d.kind, &tag.name, &tag.vendor);
        if let Some(alt) = alt.filter(|_| why != Missing::HostingOff) {
            let br = Rect::from_min_size(pos2(body.left(), y.min(body.bottom() - 22.0)), vec2(body.width(), 22.0));
            let label = format!("Use {} ({}) instead", alt.name, alt.format);
            let b = ui.put(br, egui::Button::new(egui::RichText::new(label).size(11.0)));
            let b = b.on_hover_text("Puts the copy of this plug-in installed here in its place. Its saved sound can't move between formats: the plug-in starts from its own default sound, and automation of its controls is left behind.");
            if b.clicked()
                && let Some(mut nd) = self.song.device(&alt.id)
            {
                nd.on = d.on;
                if let Some(t) = self.song.track_mut(tr)
                    && let Some(slot) = t.devices.get_mut(di).filter(|s| s.uid == d.uid)
                {
                    *slot = nd;
                    // (the old one's automation, clip envelopes and modulator targets with it:
                    // its id is given to another device one day - #1535)
                    crate::model::forget_devices(t, &crate::model::device_uids_deep(d));
                    self.changed();
                    self.notify(&format!("{} replaced by {} ({})", plugin_label(d), alt.name, alt.format));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::DetailMode;
    use crate::plugins::PluginEntry;

    const SURGE: &str = "vst3:0123456789ABCDEF0123456789ABCDEF";

    /// A hosted plug-in device as a Set saved elsewhere has it (tests host no plug-ins, so it
    /// is "missing" here like one not installed).
    fn surge(app: &mut App) -> Device {
        let mut d = app.song.device("auto_filter").unwrap();
        d.kind = SURGE.into();
        d.params = vec![];
        d.state = Some(vec![7, 7, 7]);
        d.plugin = Some(PluginTag { name: "Surge XT".into(), vendor: "Surge Synth Team".into(), format: "VST3".into() });
        d
    }

    /// A plug-in that isn't here keeps its place in the chain, drawn as a placeholder (it used
    /// to vanish from the chain), and the Set saved here keeps its sound, name and format.
    #[test]
    fn a_missing_plugin_keeps_its_place_its_sound_and_its_name() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let d = surge(&mut app);
        let uid = d.uid;
        app.song.tracks[t].devices = vec![d];
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        app.show_detail = true;
        app.detail = DetailMode::Devices;
        let mut h = crate::testui::Harness::new(1400.0, 320.0);
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        drop(view);
        let placed: Vec<(usize, f32)> = app.dev_rects.iter().map(|(i, r)| (*i, r.width())).collect();
        assert_eq!(placed, vec![(0, PLACEHOLDER_W)], "the plug-in is in the chain, as a placeholder");
        assert_eq!(app.song.tracks[t].devices[0].display_name(), "Surge XT");
        let saved: Song = serde_json::from_str(&app.set_json().unwrap()).unwrap();
        let back = &saved.tracks[t].devices[0];
        assert_eq!((back.uid, back.kind.as_str(), back.state.as_deref()), (uid, SURGE, Some(&[7u8, 7, 7][..])));
        assert_eq!(back.plugin.as_ref().map(|p| (p.name.as_str(), p.format.as_str())), Some(("Surge XT", "VST3")));
    }

    /// "Use ... instead" takes the old plug-in's automation, clip envelope and modulator target with
    /// it: left aimed at no device, they moved whatever got its id next (#1535).
    #[test]
    fn the_other_format_takes_the_old_ones_automation_away() {
        use crate::model::{AutoLane, AutoPoint, AutoTarget};
        crate::plugins::stand_in::register();
        let entry = PluginEntry { id: crate::plugins::stand_in::ID.into(), name: "Surge XT".into(), vendor: String::new(), format: "CLAP", category: "Special", path: String::new(), version: String::new() };
        crate::plugins::LIST_HERE.with(|l| *l.borrow_mut() = Some(vec![entry]));
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let old = surge(&mut app);
        let mut lfo = app.song.device("lfo").or_else(|| app.song.device("auto_filter")).unwrap();
        lfo.mod_target = Some((old.uid, 0));
        let lane = |dev: u64| AutoLane { target: AutoTarget::Device { dev, param: 0 }, points: vec![AutoPoint { beat: 0.0, value: 0.5, curve: 0.0 }], unlinked: 0.0 };
        let mut c = crate::model::Clip::midi("c", [0, 0, 0], 4.0);
        c.envelopes = vec![lane(old.uid), lane(lfo.uid)];
        let track = &mut app.song.tracks[t];
        track.auto = vec![lane(old.uid), lane(lfo.uid)];
        track.slots[0] = Some(c);
        let (gone, kept) = (old.uid, lfo.uid);
        track.devices = vec![old, lfo];
        app.changed();
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        (app.show_detail, app.detail) = (true, DetailMode::Devices);
        let mut h = crate::testui::Harness::new(1400.0, 320.0);
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        h.frame(vec![], &mut view);
        h.frame(vec![], &mut view);
        assert!(h.click_label("Use Surge XT (CLAP) instead", &mut view), "{:?}", h.labels());
        drop(view);
        crate::plugins::LIST_HERE.with(|l| *l.borrow_mut() = None);
        let t = &app.song.tracks[t];
        assert!(t.devices[0].kind == crate::plugins::stand_in::ID && t.devices[0].uid != gone, "{}", app.status);
        let devs = |lanes: &[AutoLane]| lanes.iter().filter_map(|l| match l.target { AutoTarget::Device { dev, .. } => Some(dev), _ => None }).collect::<Vec<_>>();
        assert_eq!((devs(&t.auto), devs(&t.slots[0].as_ref().unwrap().envelopes)), (vec![kept], vec![kept]));
        assert_eq!(t.devices[1].mod_target, None);
    }

    /// Opening a Set names the plug-ins this computer hasn't got (inside racks too, each once)
    /// and the samples whose files weren't found - a Windows path read anywhere by its name.
    #[test]
    fn what_is_missing_is_named() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let d = surge(&mut app);
        let mut rack = app.song.device("rack").unwrap();
        rack.chains = vec![Chain { devices: vec![d.clone()], ..Chain::default() }];
        app.song.tracks[t].devices = vec![d, rack];
        assert_eq!(not_installed_in(&app.song, &[]), vec!["Surge XT (VST3)".to_string()]);
        // (nothing an export needs once it is off, on its own or in a rack that is - #1567)
        for racked in [false, true] {
            let mut s = app.song.clone();
            let t = s.tracks.iter_mut().find(|t| t.devices.iter().any(|d| d.kind == SURGE)).unwrap();
            let k = t.devices.iter().position(|d| d.kind == SURGE).unwrap();
            if racked {
                let mut rack = Song::empty().device("rack").unwrap();
                rack.chains = vec![Chain { devices: vec![t.devices[k].clone()], ..Default::default() }];
                t.devices[k] = rack;
            }
            assert_eq!(not_installed_in(&in_mix(&s, None), &[]).len(), 1, "racked {racked}: on, it plays");
            s.tracks.iter_mut().for_each(|t| t.devices.iter_mut().for_each(|d| d.on = false));
            assert!(not_installed_in(&in_mix(&s, None), &[]).is_empty(), "racked {racked}: off");
            assert_eq!(not_installed_in(&s, &[]).len(), 1, "opening the Set says it all the same");
        }
        assert!(not_installed_in(&app.song, &[SURGE.to_string()]).is_empty(), "installed: nothing to say");
        let a = app.song.add_track(TrackKind::Audio, 1);
        let mut c = crate::model::Clip::midi("loop", [1, 2, 3], 4.0);
        c.audio = Some(AudioRef { path: "C:\\Music\\Loops\\loop.wav".into(), data: None });
        app.song.tracks[a].arrangement.push(ArrClip::new(0.0, 4.0, c));
        assert_eq!(samples_missing(&app.song), vec!["C:\\Music\\Loops\\loop.wav".to_string()]);
        assert_eq!(file_name("C:\\Music\\Loops\\loop.wav"), "loop.wav");
        assert_eq!(file_name("/home/me/loop.wav"), "loop.wav");
        // an older Set with no saved name is named by its id
        let mut old = surge(&mut app);
        old.plugin = None;
        assert_eq!(plugin_label(&old), SURGE);
    }

    /// The same plug-in installed in another format is found by its saved name and maker.
    #[test]
    fn the_same_plugin_in_another_format_is_offered() {
        let entry = |id: &str, name: &str, vendor: &str, format: &'static str| PluginEntry { id: id.into(), name: name.into(), vendor: vendor.into(), format, category: "Instrument", path: String::new(), version: String::new() };
        let list = vec![
            entry("clap:org.surge-synth-team.surge-xt", "Surge XT", "Surge Synth Team", "CLAP"),
            entry("clap:com.other.synth", "Other Synth", "Other", "CLAP"),
        ];
        let found = crate::plugins::same_in(&list, SURGE, "surge xt ", "Surge Synth Team");
        assert_eq!(found.map(|e| e.id), Some("clap:org.surge-synth-team.surge-xt".to_string()));
        assert!(crate::plugins::same_in(&list, SURGE, "Surge XT", "Someone Else").is_none(), "another maker's plug-in of that name isn't it");
        assert!(crate::plugins::same_in(&list, SURGE, "", "").is_none(), "no saved name: nothing to match");
        assert!(crate::plugins::same_in(&list, "clap:org.surge-synth-team.surge-xt", "Surge XT", "").is_none(), "not itself");
    }
}

/// Whether any device in `ds` (inside racks and kit returns too) is a hosted plug-in.
pub fn uses_plugins(ds: &[Device]) -> bool {
    ds.iter().any(|d| crate::plugins::is_hosted(&d.kind) || d.chains.iter().chain(d.kit_returns.iter()).any(|c| uses_plugins(&c.devices)))
}

/// The tracks a portable export freezes: those with a plug-in (and clips to render) that aren't
/// frozen yet.
#[cfg(test)]
pub fn tracks_to_freeze(song: &Song) -> Vec<usize> {
    tracks_to_freeze_in(song, &known_plugin_ids()).0
}

#[cfg(test)]
thread_local! {
    /// For tests: the plug-in ids taken as installed here (there is no plug-in list in a test).
    static KNOWN_FOR_TESTS: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
}

/// The plug-in ids in this computer's list.
fn known_plugin_ids() -> Vec<String> {
    #[cfg(test)]
    if let Some(k) = KNOWN_FOR_TESTS.with(|k| k.borrow().clone()) {
        return k;
    }
    crate::plugins::list().into_iter().map(|e| e.id).collect()
}

/// As `tracks_to_freeze`, against the plug-in ids `known` here; and, by name, the tracks left
/// out because a plug-in on them isn't installed here: rendered through its stand-in, the
/// freeze was silence (an instrument) or the sound without the effect, and the export said it
/// froze them (#744).
pub fn tracks_to_freeze_in(song: &Song, known: &[String]) -> (Vec<usize>, Vec<String>) {
    fn missing(ds: &[Device], known: &[String]) -> bool {
        ds.iter().any(|d| (crate::plugins::is_hosted(&d.kind) && !known.iter().any(|k| crate::plugins::same_plugin(&d.kind, k))) || d.chains.iter().chain(d.kit_returns.iter()).any(|c| missing(&c.devices, known)))
    }
    let (mut freeze, mut left) = (vec![], vec![]);
    for (i, t) in song.tracks.iter().enumerate() {
        if t.frozen.is_some() || t.is_group || !uses_plugins(&t.devices) || !t.has_clips() {
            continue;
        }
        if missing(&t.devices, known) {
            left.push(t.name.clone());
        } else {
            freeze.push(i);
        }
    }
    (freeze, left)
}

/// The chains a portable export can't freeze: group tracks, tracks with no clips that aren't
/// frozen (they play live input or another track's sound - #1001), return tracks and the Main
/// track - they play what reaches them, so there is nothing of their own to render.
fn unfreezable(song: &Song) -> impl Iterator<Item = &Track> {
    let tracks = song.tracks.iter().filter(|t| t.is_group || (t.frozen.is_none() && !t.has_clips()));
    tracks.chain(song.returns.iter()).chain(std::iter::once(&song.master))
}

/// The chains a portable export can't freeze but that use plug-ins (`unfreezable`), by name. The
/// export names them: it promised a Set that plays without its plug-ins, and their effects were
/// silently missing elsewhere (#713).
pub fn chains_not_portable(song: &Song) -> Vec<String> {
    unfreezable(song).filter(|t| uses_plugins(&t.devices)).map(|t| t.name.clone()).collect()
}

/// The plug-ins a portable export leaves live, one line a chain: "Return A: Valhalla Room (VST3),
/// ..." for each chain it can't freeze (`unfreezable`) that uses any (racks included), so the
/// export asks before it goes on, naming them (#713, the person's decision; tracks with no clips
/// too - #1001).
pub fn plugins_left_live(song: &Song) -> Vec<String> {
    unfreezable(song)
        .filter_map(|t| {
            let mut n = vec![];
            for d in &t.devices {
                d.each_inside(&mut |d| {
                    if crate::plugins::is_hosted(&d.kind) {
                        n.push(plugin_label(d));
                    }
                });
            }
            (!n.is_empty()).then(|| format!("{}: {}", t.name, n.join(", ")))
        })
        .collect()
}

impl App {
    /// File > Export Portable Set...: a copy of the Set that plays on a computer without its
    /// plug-ins. It is saved under the chosen name, every track with a plug-in is frozen (its
    /// sound rendered to audio in the Set's folder; the plug-ins stay in the frozen track, shown
    /// in its device view, and Unfreeze brings them back where they are installed), and every
    /// sample is copied into the folder. The open Set becomes the copy. Plug-ins on return
    /// tracks, groups and Main can't be frozen: when there are any, it first asks, naming them
    /// (`plugins_left_live`) - the person goes on or cancels (#713).
    pub fn export_portable(&mut self) {
        let live = plugins_left_live(&self.song);
        if !live.is_empty() {
            self.portable_ask = Some(live);
            return;
        }
        self.export_portable_now();
    }

    /// Export Portable Set's file dialog, then the export (`export_portable_to`).
    pub(crate) fn export_portable_now(&mut self) {
        let stem = self.path.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Untitled".into());
        let dialog = craft_dialogs::FileDialog::save().filter("AbleCraft Set", &["ablecraft"]).file_name(format!("{stem} (portable).ablecraft"));
        self.ask_file(dialog, |app, _, p| app.export_portable_to(p));
    }

    /// The export itself, to the Set file `p`.
    pub fn export_portable_to(&mut self, p: std::path::PathBuf) {
        // (saved there first: the renders and the collected samples go beside it)
        if !self.save_to(p.clone()) {
            return;
        }
        let (todo, absent) = tracks_to_freeze_in(&self.song, &known_plugin_ids());
        let (mut frozen, mut failed) = (vec![], vec![]);
        for ti in todo {
            let name = self.song.tracks[ti].name.clone();
            self.freeze_track(ti, true);
            if self.song.tracks.get(ti).is_some_and(|t| t.frozen.is_some()) {
                frozen.push(name);
            } else {
                failed.push(name);
            }
        }
        let got = self.collect_all_and_save().unwrap_or_default();
        let left = chains_not_portable(&self.song);
        // (plug-ins only on chains that can't be frozen: none was frozen, but it isn't that no
        // track uses one - said so, then named in `still` - #1020)
        let what = if !frozen.is_empty() {
            format!("froze {} (their plug-ins stay in them: Unfreeze to edit)", frozen.join(", "))
        } else if !absent.is_empty() || !failed.is_empty() {
            "froze no track".to_string()
        } else if !left.is_empty() {
            "froze no track (the plug-ins are on chains that can't be frozen)".to_string()
        } else {
            "no track uses a plug-in".to_string()
        };
        let mut still = if left.is_empty() {
            String::new()
        } else {
            format!(" Still needs its plug-ins: {} - returns, Main, groups and tracks without clips can't be frozen, so their plug-in effects are missing on a computer without them.", left.join(", "))
        };
        // (a track whose plug-in isn't installed here isn't frozen: its render would be silence
        // or miss the effect - #744)
        if !absent.is_empty() {
            still.push_str(&format!(" Not frozen, as a plug-in on them isn't installed here: {} - freeze them where it is.", absent.join(", ")));
        }
        // (a freeze that failed: the track still needs its plug-ins - the export called the Set
        // portable, saying no track used one, and it was silent elsewhere - #865)
        if !failed.is_empty() {
            still.push_str(&format!(" Couldn't be frozen, so they still need their plug-ins: {}.", failed.join(", ")));
        }
        // (said of the samples only when it is so - #1092)
        still.insert_str(0, &got.left_out());
        if !got.saved {
            still.push_str(" The Set itself couldn't be saved after that: see the message before, and save it again.");
        }
        let samples = if got.missing.is_empty() && got.failed.is_empty() { "every sample is in its folder" } else { "not every sample is in its folder" };
        self.notify(&format!("Exported a portable Set to {}: {what}; {samples}.{still}", p.display()));
    }

    /// A frozen track's device view: the devices it had, each named, with plug-ins marked
    /// installed here or not - read-only; the track plays its rendered sound.
    pub(crate) fn frozen_chain_view(&mut self, ui: &mut egui::Ui, tr: TrackRef, h: f32) {
        // (read where they are: a copy of them each frame held every plug-in's patch - #1357)
        let Some(orig) = self.song.track(tr).and_then(|t| t.frozen.as_deref()) else { return };
        let (r, _) = ui.allocate_exact_size(vec2(260.0, h), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(r, crate::theme::rr(3.0), PANEL2());
        p.rect_stroke(r, crate::theme::rr(3.0), Stroke::new(1.0, crate::theme::g(90)), StrokeKind::Inside);
        let title = Rect::from_min_size(r.min, vec2(r.width(), 20.0));
        p.rect_filled(title, crate::theme::rr(3.0), crate::theme::g(56));
        p.text(pos2(title.left() + 8.0, title.center().y), Align2::LEFT_CENTER, "Frozen", small(), TEXT());
        let mut y = title.bottom() + 6.0;
        let x = r.left() + 8.0;
        let width = r.width() - 16.0;
        let mut line = |text: String, col: Color32| {
            let g = ui.painter().layout(text, tiny(), col, width);
            let hgt = g.size().y;
            if y + hgt <= r.bottom() - 4.0 {
                p.galley(pos2(x, y), g, col);
            }
            y += hgt + 3.0;
        };
        line("This track plays its rendered sound: its devices can't be changed until it is unfrozen (track menu > Unfreeze Track).".into(), DIM());
        line("Its devices:".into(), TEXT());
        fn list(ds: &[Device], depth: usize, out: &mut Vec<(String, bool)>) {
            for d in ds {
                let hosted = crate::plugins::is_hosted(&d.kind);
                let name = if hosted { plugin_label(d) } else { d.display_name() };
                let here = !hosted || crate::plugins::listed(&d.kind);
                out.push((format!("{}{name}{}", "    ".repeat(depth), if hosted { if here { "  - plug-in, installed here" } else { "  - plug-in, not installed here" } } else { "" }), here));
                for c in d.chains.iter().chain(d.kit_returns.iter()) {
                    list(&c.devices, depth + 1, out);
                }
            }
        }
        let mut rows = vec![];
        list(&orig.devices, 0, &mut rows);
        if rows.is_empty() {
            line("(none)".into(), DIM());
        }
        for (text, here) in rows {
            line(format!("\u{2022} {text}"), if here { TEXT() } else { missing_ink(PANEL2()) });
        }
    }
}

/// Export Portable Set: saved under the new name, every track with a plug-in frozen to audio in
/// the Set's folder (its plug-in kept inside the frozen track, which the device view lists), the
/// others left as they are.
#[cfg(test)]
mod portable_tests {
    use super::*;
    use crate::model::{Clip, Note};

    #[test]
    fn a_portable_export_freezes_the_tracks_with_plugins() {
        let mut app = App::for_tests();
        let tdir = crate::test_dir::TestDir::new("portable");
        let with_plugin = app.song.add_track(TrackKind::Midi, 0);
        let plain = app.song.add_track(TrackKind::Midi, 1);
        let mut surge = app.song.device("auto_filter").unwrap();
        surge.kind = "vst3:01EFCDAB8291EBFA566D624153675854".into();
        surge.params = vec![];
        surge.plugin = Some(PluginTag { name: "Surge XT".into(), vendor: "Surge Synth Team".into(), format: "VST3".into() });
        let synth = app.song.device("subtractive_synth").unwrap();
        app.song.tracks[with_plugin].devices = vec![synth.clone(), surge];
        app.song.tracks[plain].devices = vec![synth];
        for t in [with_plugin, plain] {
            let mut c = Clip::midi("c", [1, 2, 3], 4.0);
            c.notes.push(Note { pitch: 60, start: 0.0, len: 2.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            app.song.tracks[t].arrangement.push(ArrClip::new(0.0, 4.0, c));
        }
        app.finish_edit();
        // (its plug-in taken as installed here)
        KNOWN_FOR_TESTS.with(|k| *k.borrow_mut() = Some(vec!["vst3:01EFCDAB8291EBFA566D624153675854".into()]));
        assert_eq!(tracks_to_freeze(&app.song), vec![with_plugin]);
        let set = tdir.join("Song (portable).ablecraft");
        app.export_portable_to(set.clone());
        assert!(set.is_file(), "saved under the new name");
        assert_eq!(app.path.as_deref(), Some(set.as_path()));
        let t = &app.song.tracks[with_plugin];
        let kept = t.frozen.as_deref().expect("the track with the plug-in is frozen");
        assert!(kept.devices.iter().any(|d| d.plugin.as_ref().is_some_and(|p| p.name == "Surge XT")), "its plug-in stays in it");
        let audio = t.arrangement[0].clip.audio.as_ref().expect("it plays audio");
        assert!(std::path::Path::new(&audio.path).starts_with(tdir.path()), "rendered into the Set's folder: {}", audio.path);
        assert!(app.song.tracks[plain].frozen.is_none(), "a track without plug-ins is left as it is");
        assert!(tracks_to_freeze(&app.song).is_empty());
        KNOWN_FOR_TESTS.with(|k| *k.borrow_mut() = None);
    }

    /// A frozen track's device view reads its devices where they are: no frame copies a plug-in's
    /// patch (#1357).
    #[test]
    fn a_frozen_tracks_view_copies_no_patch() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Midi, 0);
        let mut surge = app.song.device("auto_filter").unwrap();
        (surge.kind, surge.params) = ("vst3:01EFCDAB8291EBFA566D624153675854".into(), vec![]);
        surge.plugin = Some(PluginTag { name: "Surge XT".into(), vendor: "Surge Synth Team".into(), format: "VST3".into() });
        surge.state = Some(vec![7; 4 << 20]);
        let mut rack = app.song.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "A".into(), devices: vec![surge], ..Default::default() }];
        let mut was = app.song.tracks[t].clone();
        was.devices = vec![rack];
        app.song.tracks[t].frozen = Some(Box::new(was));
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        (app.show_detail, app.detail) = (true, crate::app::DetailMode::Devices);
        let mut h = crate::testui::Harness::new(1400.0, 320.0);
        let mut view = |ui: &mut egui::Ui| app.detail_view(ui);
        h.frame(vec![], &mut view);
        let (most, _) = crate::alloc_count::largest(|| h.frame(vec![], &mut view));
        assert!(h.painted.iter().any(|t| t.contains("Surge XT")), "the plug-in is listed");
        assert!(most < 1 << 20, "{most} bytes asked for at once: the patch is copied");
    }

    /// A track whose plug-in isn't installed here isn't frozen (its render would be silence, or
    /// miss the effect): the export leaves it as it is and names it (#744).
    #[test]
    fn a_portable_export_leaves_out_a_plug_in_not_installed_here() {
        let mut app = App::for_tests();
        let tdir = crate::test_dir::TestDir::new("portable-744");
        let t = app.song.add_track(TrackKind::Midi, 0);
        let mut surge = app.song.device("auto_filter").unwrap();
        surge.kind = "vst3:01EFCDAB8291EBFA566D624153675854".into();
        surge.params = vec![];
        surge.plugin = Some(PluginTag { name: "Surge XT".into(), vendor: "Surge Synth Team".into(), format: "VST3".into() });
        app.song.tracks[t].devices = vec![surge];
        app.song.tracks[t].name = "Surge Lead".into();
        let mut c = Clip::midi("c", [1, 2, 3], 4.0);
        c.notes.push(Note { pitch: 60, start: 0.0, len: 2.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        app.song.tracks[t].arrangement.push(ArrClip::new(0.0, 4.0, c));
        app.finish_edit();
        // nothing installed here
        KNOWN_FOR_TESTS.with(|k| *k.borrow_mut() = Some(vec![]));
        assert_eq!(tracks_to_freeze_in(&app.song, &[]), (vec![], vec!["Surge Lead".to_string()]));
        app.export_portable_to(tdir.join("Song (portable).ablecraft"));
        KNOWN_FOR_TESTS.with(|k| *k.borrow_mut() = None);
        assert!(app.song.tracks[t].frozen.is_none(), "not frozen into silence");
        assert!(app.status.contains("Not frozen") && app.status.contains("Surge Lead") && !app.status.contains("froze Surge Lead"), "{}", app.status);
    }

    /// A track with a plug-in whose freeze fails is named as still needing its plug-ins - the
    /// export said no track used a plug-in (#865).
    #[test]
    fn a_portable_export_names_a_track_that_failed_to_freeze() {
        let mut app = App::for_tests();
        let tdir = crate::test_dir::TestDir::new("portable-865");
        let t = app.song.add_track(TrackKind::Midi, 0);
        let mut surge = app.song.device("auto_filter").unwrap();
        surge.kind = "vst3:01EFCDAB8291EBFA566D624153675854".into();
        surge.params = vec![];
        surge.plugin = Some(PluginTag { name: "Surge XT".into(), vendor: "Surge Synth Team".into(), format: "VST3".into() });
        app.song.tracks[t].devices = vec![app.song.device("subtractive_synth").unwrap(), surge];
        app.song.tracks[t].name = "Surge Lead".into();
        let mut c = Clip::midi("c", [1, 2, 3], 4.0);
        c.notes.push(Note { pitch: 60, start: 0.0, len: 2.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        app.song.tracks[t].arrangement.push(ArrClip::new(0.0, 4.0, c));
        app.finish_edit();
        KNOWN_FOR_TESTS.with(|k| *k.borrow_mut() = Some(vec!["vst3:01EFCDAB8291EBFA566D624153675854".into()]));
        // (its render can't be written)
        crate::engine::FAIL_RENDER_WRITE.with(|f| *f.borrow_mut() = vec![".wav".into()]);
        app.export_portable_to(tdir.join("Song (portable).ablecraft"));
        crate::engine::FAIL_RENDER_WRITE.with(|f| f.borrow_mut().clear());
        KNOWN_FOR_TESTS.with(|k| *k.borrow_mut() = None);
        assert!(app.song.tracks[t].frozen.is_none(), "the freeze failed");
        assert!(!app.status.contains("no track uses a plug-in"), "{}", app.status);
        assert!(app.status.contains("Couldn't be frozen") && app.status.contains("Surge Lead"), "{}", app.status);
    }

    /// A plug-in on a return track or on Main can't be frozen: the export names them in what it
    /// says, rather than calling the Set portable while their effects go missing (#713).
    #[test]
    fn a_portable_export_names_the_plug_ins_it_cant_freeze() {
        let mut app = App::for_tests();
        let tdir = crate::test_dir::TestDir::new("portable-713");
        let plug = |app: &mut App| {
            let mut d = app.song.device("auto_filter").unwrap();
            d.kind = "vst3:01EFCDAB8291EBFA566D624153675854".into();
            d.params = vec![];
            d
        };
        let d = plug(&mut app);
        app.song.returns[0].devices.push(d);
        let d = plug(&mut app);
        app.song.master.devices.push(d);
        let (ret, main) = (app.song.returns[0].name.clone(), app.song.master.name.clone());
        app.finish_edit();
        assert_eq!(chains_not_portable(&app.song), vec![ret.clone(), main.clone()]);
        app.export_portable_to(tdir.join("Song (portable).ablecraft"));
        assert!(app.status.contains("Still needs its plug-ins") && app.status.contains(&ret) && app.status.contains(&main), "{}", app.status);
    }

    /// A stand-in hosted plug-in named `name` (for the question's text).
    fn plug_named(app: &mut App, name: &str) -> Device {
        let mut d = app.song.device("auto_filter").unwrap();
        d.kind = "vst3:01EFCDAB8291EBFA566D624153675854".into();
        d.params = vec![];
        d.plugin = Some(crate::model::PluginTag { name: name.into(), format: "VST3".into(), ..Default::default() });
        d
    }

    /// A track with a plug-in but no clips - here an audio track playing another track's sound -
    /// can't be frozen: the export asks first and names it, and its closing message says it still
    /// needs its plug-in (#1001: it was neither frozen nor named).
    #[test]
    fn a_portable_export_asks_about_a_track_with_a_plug_in_and_no_clips() {
        let mut app = App::for_tests();
        let src = app.song.add_track(TrackKind::Audio, 0);
        let fed = app.song.add_track(TrackKind::Audio, 1);
        let src_name = app.song.tracks[src].name.clone();
        app.song.tracks[fed].input = src_name;
        let d = plug_named(&mut app, "Amp Sim");
        app.song.tracks[fed].devices.push(d);
        app.finish_edit();
        let name = app.song.tracks[fed].name.clone();
        assert_eq!(plugins_left_live(&app.song), vec![format!("{name}: Amp Sim (VST3)")]);
        let queued = app.dialogs.queued();
        app.export_portable();
        assert_eq!(app.portable_ask.as_ref().map(|v| v.len()), Some(1), "asked first, naming it");
        assert_eq!(app.dialogs.queued(), queued, "no file dialog yet");
        assert!(chains_not_portable(&app.song).contains(&name), "the closing message names it too");
        // the export itself: it doesn't say no track uses a plug-in, then name this one (#1020)
        let tdir = crate::test_dir::TestDir::new("portable-1020");
        app.portable_ask = None;
        app.export_portable_to(tdir.join("Song (portable).ablecraft"));
        assert!(!app.status.contains("no track uses a plug-in"), "{}", app.status);
        assert!(app.status.contains("froze no track (the plug-ins are on chains that can't be frozen)") && app.status.contains(&name), "{}", app.status);
    }

    /// A portable export with a sample that couldn't be copied names it, and only one with every
    /// sample says so (#1092).
    #[test]
    fn a_portable_export_says_which_samples_are_not_there() {
        use crate::model::{ArrClip, AudioRef, Clip, Song, TrackKind};
        let dir = crate::test_dir::TestDir::new("portable-1092");
        let mut app = crate::app::App::for_tests();
        app.song = Song::empty();
        let t = app.song.add_track(TrackKind::Audio, 0);
        let mut c = Clip::midi("a", [0, 0, 0], 4.0);
        c.audio = Some(AudioRef { path: "Z:/unplugged/loop.wav".into(), data: None });
        app.song.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
        app.song.fix();
        app.export_portable_to(dir.join("Out.ablecraft"));
        assert!(app.status.contains("not every sample") && app.status.contains("loop.wav"), "{}", app.status);
        app.song.tracks[t].arrangement.clear();
        app.export_portable_to(dir.join("Out2.ablecraft"));
        assert!(app.status.contains("every sample is in its folder") && !app.status.contains("not every"), "{}", app.status);
    }

    /// A Set whose plug-ins are all on tracks with clips (frozen by the export): nothing to ask,
    /// straight to the file dialog (#713).
    #[test]
    fn a_portable_export_with_plug_ins_on_tracks_only_asks_nothing() {
        let mut app = App::for_tests();
        let t = app.song.add_track(TrackKind::Audio, 0);
        let d = plug_named(&mut app, "Track Verb");
        app.song.tracks[t].devices.push(d);
        // (with a clip: a track the export freezes)
        app.song.tracks[t].slots = vec![Some(crate::model::Clip::midi("c", [0, 0, 0], 4.0))];
        app.finish_edit();
        assert!(plugins_left_live(&app.song).is_empty());
        let queued = app.dialogs.queued();
        app.export_portable();
        assert!(app.portable_ask.is_none(), "nothing to ask");
        assert_eq!(app.dialogs.queued(), queued + 1, "straight to the file dialog");
    }

    /// Export Portable Set asks before it goes on when a return, a group (here inside a rack's
    /// chain) or Main uses a plug-in, naming each: no file dialog until the person says so;
    /// Cancel ends it, Export Anyway goes on to the file dialog (#713, the person's decision).
    #[test]
    fn a_portable_export_asks_first_naming_the_plug_ins_that_stay_live() {
        // on a group (inside a rack), Return A and Main: asked first, each named
        let mut app = App::for_tests();
        let g = app.song.add_track(TrackKind::Audio, 0);
        app.song.tracks[g].is_group = true;
        let mut rack = app.song.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { devices: vec![plug_named(&mut app, "Glue")], ..Default::default() }];
        app.song.tracks[g].devices.push(rack);
        let d = plug_named(&mut app, "Hall");
        app.song.returns[0].devices.push(d);
        let d = plug_named(&mut app, "Limiter");
        app.song.master.devices.push(d);
        app.finish_edit();
        let (gn, rn, mn) = (app.song.tracks[g].name.clone(), app.song.returns[0].name.clone(), app.song.master.name.clone());
        let want = vec![format!("{gn}: Glue (VST3)"), format!("{rn}: Hall (VST3)"), format!("{mn}: Limiter (VST3)")];
        assert_eq!(plugins_left_live(&app.song), want);
        let queued = app.dialogs.queued();
        app.export_portable();
        assert_eq!(app.portable_ask.as_ref(), Some(&want), "the question names them");
        assert_eq!(app.dialogs.queued(), queued, "no file dialog before the person says so");
        // the question itself: Cancel ends it with nothing asked; Export Anyway goes on to the
        // file dialog
        let mut h = crate::testui::Harness::new(1200.0, 800.0);
        {
            let mut view = |ui: &mut egui::Ui| app.windows(&ui.ctx().clone());
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            assert!(h.shows(&want[1]), "the plug-ins are named in it: {:?}", h.painted);
            assert!(h.click_label("Cancel", &mut view), "a Cancel button: {:?}", h.labels());
        }
        assert!(app.portable_ask.is_none(), "Cancel ends it");
        assert_eq!(app.dialogs.queued(), queued, "and asks for no file");
        app.export_portable();
        {
            let mut view = |ui: &mut egui::Ui| app.windows(&ui.ctx().clone());
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            assert!(h.click_label("Export Anyway", &mut view), "an Export Anyway button: {:?}", h.labels());
        }
        assert!(app.portable_ask.is_none());
        assert_eq!(app.dialogs.queued(), queued + 1, "Export Anyway goes on to the file dialog");
    }
}
