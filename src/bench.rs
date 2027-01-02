//! `ablecraft --bench [report.md]`: measures the audio engine on a heavy Set with its speed
//! switches turned off and then on one by one, and each newer effect with its slower maths
//! worked out every sample and then every 16 - the before / after numbers of the optimizations.
//! Everything renders offline (as fast as the computer can), so the numbers are comparable.

use crate::engine::{flush_denormals, perf};
use crate::model::*;
use std::sync::atomic::Ordering;
use std::time::Instant;

/// How many times each whole-Set setting is measured, the best kept (the report says so from
/// this: it said "best of three" while five ran - #189).
const ROUNDS: usize = 5;

/// A Set heavy enough to measure: the demo song plus eight more synth tracks, each through a
/// long effect chain; they play for the first eight bars and then fall silent (as most tracks
/// in a real song do for long stretches).
pub fn heavy_song() -> Song {
    let mut s = demo_song();
    let fx = ["auto_filter", "transient", "auto_wah", "freq_shifter", "chorus", "pump", "convolution", "room_reverb"];
    for k in 0..8 {
        let ti = s.add_track(TrackKind::Midi, s.tracks.len());
        let synth = s.device("subtractive_synth");
        let mut devs: Vec<Device> = synth.into_iter().collect();
        for f in fx {
            if let Some(mut d) = s.device(f) {
                if f == "auto_filter" {
                    d.set("circuit", 1.0);
                    d.set("lfo_amount", 40.0);
                }
                devs.push(d);
            }
        }
        let mut c = Clip::midi(&format!("Layer {}", k + 1), CLIP_COLORS[(k * 3) % CLIP_COLORS.len()], 8.0);
        for (i, chord) in [[57u8, 60, 64], [53, 57, 60], [55, 59, 62], [52, 55, 59]].iter().enumerate() {
            for &p in chord {
                c.notes.push(Note { pitch: p + (k as u8 % 3) * 12 - 12, start: i as f64 * 2.0, len: 1.8, vel: 90, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            }
        }
        let t = &mut s.tracks[ti];
        t.name = format!("Layer {}", k + 1);
        t.devices = devs;
        t.volume_db = -12.0;
        t.arrangement.push(ArrClip::new(0.0, 32.0, c));
    }
    s
}

/// The heavy Set tangled up: its eight layers in two groups, the second group's layers each
/// sidechained (a Compressor keyed from the drums), and a track taking its audio from layer 1 -
/// a Set that used to be processed one track at a time.
pub fn tangled_song() -> Song {
    let mut s = heavy_song();
    let key = s.tracks[0].uid;
    let layers: Vec<usize> = (0..s.tracks.len()).filter(|&i| s.tracks[i].name.starts_with("Layer")).collect();
    for &i in layers.iter().skip(4) {
        if let Some(mut c) = s.device("compressor") {
            c.sidechain = Some(key);
            s.tracks[i].devices.push(c);
        }
    }
    let tap = s.add_track(TrackKind::Audio, s.tracks.len());
    let from = track_tag(layers[0], &s.tracks[layers[0]]);
    s.tracks[tap].name = "Tap".into();
    s.tracks[tap].input = from;
    s.tracks[tap].monitor = 0;
    let verb = s.device("room_reverb");
    s.tracks[tap].devices.extend(verb);
    // the groups (the second first, so the first's indexes still hold)
    let second: Vec<usize> = layers[4..].to_vec();
    s.group_tracks(&second);
    let first: Vec<usize> = (0..s.tracks.len()).filter(|&i| ["Layer 1", "Layer 2", "Layer 3", "Layer 4"].contains(&s.tracks[i].name.as_str())).collect();
    s.group_tracks(&first);
    s
}

struct Setting {
    name: &'static str,
    rest: bool,
    flush: bool,
    threads: usize,
    ctrl: usize,
}

/// Renders `secs` of the Set offline; returns the wall-clock seconds it took.
fn render_secs(song: &Song, secs: f64) -> f64 {
    flush_denormals();
    let sr = 48_000.0;
    let mut rt = crate::stress::playing_from(song, sr, 0.0);
    let total = (secs * sr as f64) as usize;
    let t0 = Instant::now();
    let mut done = 0;
    while done < total {
        let n = (total - done).min(512);
        rt.render(n);
        done += n;
    }
    t0.elapsed().as_secs_f64()
}

fn apply(s: &Setting) {
    perf::REST.store(s.rest, Ordering::SeqCst);
    perf::FLUSH_DENORMALS.store(s.flush, Ordering::SeqCst);
    perf::THREADS.store(s.threads, Ordering::SeqCst);
    perf::CTRL_RATE.store(s.ctrl, Ordering::SeqCst);
}

/// The fixed input the device measurements play: 512 frames of noise (-0.5..0.5) per channel.
fn noise_input() -> Vec<Vec<f32>> {
    let mut r = crate::dsp_common::Rng(7);
    (0..2).map(|_| (0..512).map(|_| r.next() - 0.5).collect()).collect()
}

/// One effect alone on 10 s of noise: nanoseconds per stereo sample frame.
/// `None` when the effect can't be made (a renamed or removed id): not measured, not free.
fn effect_ns(kind: &str, ctrl: usize) -> Option<f64> {
    perf::CTRL_RATE.store(ctrl, Ordering::SeqCst);
    let mut p = crate::fx::create(kind)?;
    let sr = 48_000.0;
    p.prepare(sr, 512, 2);
    let blocks = (10.0 * sr / 512.0) as usize;
    let input = noise_input();
    let mut io = input.clone();
    let t0 = Instant::now();
    for _ in 0..blocks {
        for c in 0..2 {
            io[c].copy_from_slice(&input[c]);
        }
        p.process(&mut io, 512);
    }
    Some(t0.elapsed().as_secs_f64() * 1e9 / (blocks * 512) as f64)
}

/// Runs the whole benchmark; returns the report (Markdown).
pub fn run() -> String {
    let song = heavy_song();
    let tracks = song.tracks.len();
    let devices: usize = song.tracks.iter().map(|t| t.devices.len()).sum::<usize>() + song.returns.iter().map(|t| t.devices.len()).sum::<usize>();
    let secs = 30.0;
    let cores = crate::engine::perf::cores();
    let threads = perf::auto_threads().max(2);
    let settings = [
        Setting { name: "Before: every optimization off", rest: false, flush: false, threads: 1, ctrl: 1 },
        Setting { name: "+ effects' slow maths every 16 samples", rest: false, flush: false, threads: 1, ctrl: 16 },
        Setting { name: "+ tiny numbers flushed to zero", rest: false, flush: true, threads: 1, ctrl: 16 },
        Setting { name: "+ silent effects rest", rest: true, flush: true, threads: 1, ctrl: 16 },
        Setting { name: "+ tracks shared over threads (after)", rest: true, flush: true, threads, ctrl: 16 },
    ];
    // a short warm-up so the first measurement isn't paying for cold caches
    apply(&settings[0]);
    render_secs(&song, 2.0);
    // the settings measured in turn, round after round, each keeping its best: background
    // work then weighs on all of them alike
    let mut best = vec![f64::MAX; settings.len()];
    let mut used = vec![false; settings.len()];
    for _round in 0..ROUNDS {
        for (k, st) in settings.iter().enumerate() {
            apply(st);
            perf::PARALLEL_BLOCKS.store(0, Ordering::SeqCst);
            best[k] = best[k].min(render_secs(&song, secs));
            used[k] |= perf::PARALLEL_BLOCKS.load(Ordering::SeqCst) > 0;
        }
    }
    let base = best[0];
    let mut rows = vec![];
    for (k, st) in settings.iter().enumerate() {
        let wall = best[k];
        rows.push(format!(
            "| {} | {} | {:.1} | {:.0}x | {:.2}x |",
            st.name,
            if st.threads > 1 { format!("{}{}", st.threads, if used[k] { "" } else { " (not used)" }) } else { "1".into() },
            wall * 1000.0 / secs,
            secs / wall,
            base / wall
        ));
    }
    let mut fx_rows = vec![];
    for (kind, name) in [("transient", "Transient Shaper"), ("auto_wah", "Auto Wah"), ("pump", "Pump"), ("freq_shifter", "Frequency Shifter")] {
        let best = |ctrl: usize| (0..3).filter_map(|_| effect_ns(kind, ctrl)).reduce(f64::min);
        match (best(1), best(16)) {
            (Some(before), Some(after)) => fx_rows.push(format!("| {name} | {before:.1} | {after:.1} | {:.2}x |", before / after.max(1e-9))),
            _ => fx_rows.push(format!("| {name} | not measured | not measured | - |")),
        }
    }
    // how the speed grows with threads (everything else on)
    let mut scale_rows = vec![];
    let mut one = 0.0;
    for t in [1usize, 2, 4, 8, 12, 16, 24, 32] {
        if t > cores {
            break;
        }
        apply(&Setting { name: "", rest: true, flush: true, threads: t, ctrl: 16 });
        let wall = (0..ROUNDS).map(|_| render_secs(&song, secs)).fold(f64::MAX, f64::min);
        if t == 1 {
            one = wall;
        }
        scale_rows.push(format!("| {t} | {:.1} | {:.0}x | {:.2}x |", wall * 1000.0 / secs, secs / wall, one / wall));
    }
    // a Set with groups, sidechains and track-to-track audio: one thread vs shared out in waves
    let tangled = tangled_song();
    let mut tangled_rows = vec![];
    let mut t_one = 0.0;
    for (label, t) in [("1 thread (before: such Sets were always processed one track at a time)", 1usize), ("shared out in waves (after)", threads)] {
        apply(&Setting { name: "", rest: true, flush: true, threads: t, ctrl: 16 });
        perf::PARALLEL_BLOCKS.store(0, Ordering::SeqCst);
        let wall = (0..ROUNDS).map(|_| render_secs(&tangled, secs)).fold(f64::MAX, f64::min);
        if t == 1 {
            t_one = wall;
        }
        let used = perf::PARALLEL_BLOCKS.load(Ordering::SeqCst) > 0;
        tangled_rows.push(format!("| {label} | {}{} | {:.1} | {:.2}x |", t, if t > 1 && !used { " (not used)" } else { "" }, wall * 1000.0 / secs, t_one / wall));
    }
    apply(&Setting { name: "", rest: true, flush: true, threads: 0, ctrl: 16 });
    let mut r = String::new();
    r.push_str("# AbleCraft performance\n\n");
    r.push_str("Measured with `ablecraft --bench`. The audio is rendered offline (as fast as the computer can), so a\n");
    r.push_str("higher \"times realtime\" means more headroom for bigger Sets and smaller audio buffers.\n\n");
    r.push_str(&format!(
        "Set: the demo song plus eight synth layers, {tracks} tracks and {devices} devices in all, each layer through eight effects \
         (Auto Filter with a circuit, Transient Shaper, Auto Wah, Frequency Shifter, Chorus, Pump, Convolution Reverb, Room Reverb); \
         the layers play for eight bars, then rest. {secs:.0} s of audio at 48 kHz, best of {ROUNDS} runs. Computer: {cores} logical cores.\n\n"
    ));
    r.push_str("## Whole Set, one optimization at a time\n\n");
    r.push_str("| Setting | Threads | ms per second of audio | Times realtime | Speed-up vs before |\n|---|---|---|---|---|\n");
    for row in &rows {
        r.push_str(row);
        r.push('\n');
    }
    r.push_str("\n## Newer effects alone: slow maths every sample (before) vs every 16 samples (after)\n\n");
    r.push_str("| Effect | ns per sample before | ns per sample after | Speed-up |\n|---|---|---|---|\n");
    for row in &fx_rows {
        r.push_str(row);
        r.push('\n');
    }
    r.push_str("\n## Threads\n\nThe same Set with every optimization on, by the number of threads that process tracks.\n\n| Threads | ms per second of audio | Times realtime | Speed-up vs 1 thread |\n|---|---|---|---|\n");
    for row in &scale_rows {
        r.push_str(row);
        r.push('\n');
    }
    r.push_str(&format!("\n## A Set with groups, sidechains and track-to-track audio\n\nThe same Set with its layers in two groups, four of them sidechained from the drums, and a track taking its audio from another ({} tracks). Such Sets are now shared out in waves (each track waits only for the tracks it needs).\n\n| Setting | Threads | ms per second of audio | Speed-up |\n|---|---|---|---|\n", tangled.tracks.len()));
    for row in &tangled_rows {
        r.push_str(row);
        r.push('\n');
    }
    r.push_str("\nNotes: \"silent effects rest\" helps most in Sets where many tracks are quiet at any moment. Tracks are shared over threads in waves: \
                each wave holds tracks that don't wait on one another (a group waits for its members, a sidechained track for its key), so the gain \
                grows with the number of busy tracks and shrinks with long chains of dependencies; one track's chain always runs on one thread, so \
                threads beyond the number of busy tracks don't help (Automatic therefore stops at 8). Denormal flushing matters most while reverb \
                and filter tails fade out. Results vary from run to run when other programs are busy.\n");
    r
}

/// The interface: how long drawing one frame takes with the demo song, the whole window and
/// each main view alone, in both views (headless: the drawing work without the graphics card).
pub fn ui_frames() -> String {
    use crate::app::{App, DetailMode, View};
    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let shot = std::env::temp_dir().join(format!("ablecraft-bench-{}.png", std::process::id()));
    let mut app = App::new(&cc, Some(shot), None, false);
    app.load_demo();
    app.show_detail = true;
    let mut frame = eframe::Frame::_new_kittest();
    let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1800.0, 1100.0));
    let mut k = 0usize;
    // the median of `n` frames of `draw`, in ms (after a few to warm up)
    let mut time = |app: &mut App, draw: &mut dyn FnMut(&mut App, &mut egui::Ui, &mut eframe::Frame)| -> f64 {
        let mut v = vec![];
        for i in 0..60 {
            k += 1;
            // (the pointer moves a little each frame, as a person's would)
            let at = egui::pos2(600.0 + (k % 40) as f32 * 7.0, 400.0 + (k % 13) as f32 * 9.0);
            let input = egui::RawInput { time: Some(k as f64 / 60.0), screen_rect: Some(area), events: vec![egui::Event::PointerMoved(at)], focused: true, ..Default::default() };
            let t0 = std::time::Instant::now();
            let mut out = ctx.run_ui(input, |ui| draw(app, ui, &mut frame));
            let _ = ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
            out.textures_delta.clear();
            if i >= 10 {
                v.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
        }
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let mut rows = vec![];
    for (name, view) in [("Session View", View::Session), ("Arrangement View", View::Arrange)] {
        app.view = view;
        app.detail = DetailMode::Clip;
        let whole = time(&mut app, &mut |a, ui, f| eframe::App::ui(a, ui, f));
        app.detail = DetailMode::Devices;
        let whole_dev = time(&mut app, &mut |a, ui, f| eframe::App::ui(a, ui, f));
        let main = time(&mut app, &mut |a, ui, _| if a.view == View::Session { a.session_view(ui) } else { a.arrange_view(ui) });
        app.detail = DetailMode::Clip;
        let clip = time(&mut app, &mut |a, ui, _| a.detail_view(ui));
        app.detail = DetailMode::Devices;
        let devs = time(&mut app, &mut |a, ui, _| a.detail_view(ui));
        rows.push(format!("| {name} | {whole:.2} | {whole_dev:.2} | {main:.2} | {clip:.2} | {devs:.2} |"));
    }
    let mut r = String::from(
        "\n## Interface: ms to draw one frame\n\nThe demo song in a 1800 x 1100 window, the pointer moving; the median of 50 frames, drawing and \
         tessellation without the graphics card. Under 16.7 ms keeps 60 frames a second.\n\n\
         | View | Whole window, Clip View | Whole window, Device View | The view alone | Clip View alone | Device View alone |\n|---|---|---|---|---|---|\n",
    );
    for row in rows {
        r.push_str(&row);
        r.push('\n');
    }
    r
}

/// A sample for the instruments that play one: `secs` of a decaying 220 Hz tone with a little of
/// its octave, different on each side - on every pad of `notes` for a drum kit. For the profiler
/// (without one the sample instruments were measured playing nothing - #1181) and the golden
/// sound test.
pub(crate) fn give_sample(p: &mut dyn soundcraft_dsp::Plugin, notes: &[u8], sr: f32, secs: f32) {
    let ch = |k: f32| (0..(sr * secs) as usize).map(|i| {
        let t = i as f32 / sr;
        ((std::f32::consts::TAU * 220.0 * t).sin() + k * (std::f32::consts::TAU * 440.0 * t).sin()) * 0.4 * (-t * 4.0).exp()
    }).collect::<Vec<f32>>();
    let data: std::sync::Arc<dyn soundcraft_dsp::SampleSource> = std::sync::Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: sr, channels: vec![ch(0.3), ch(0.5)] });
    let pads = if p.info().id == "drum_kit" { notes } else { &notes[..1] };
    for pad in pads {
        if p.info().id == "drum_kit" {
            p.set_param("target_pad", *pad as f32);
        }
        p.set_sample(Some(data.clone()));
    }
}

/// The three notes the profiler plays on an instrument: a chord, or a drum kit's kick, snare and
/// closed hat (the drum instruments play nothing on a chord's keys).
pub(crate) fn profile_notes(kind: &str) -> [u8; 3] {
    if matches!(kind, "drum_kit" | "drum_synth") { [36, 38, 42] } else { [48, 55, 64] }
}

/// A device ready to be measured, an instrument with a sample to play (longer than the second
/// between two chords).
fn profiled(info: &soundcraft_dsp::PluginInfo) -> Option<Box<dyn soundcraft_dsp::Plugin>> {
    let mut p = crate::fx::create(info.id)?;
    p.prepare(48_000.0, 512, 2);
    if info.is_instrument {
        give_sample(p.as_mut(), &profile_notes(info.id), 48_000.0, 1.5);
    }
    Some(p)
}

/// One device alone for 10 s at 48 kHz: an effect on noise, an instrument playing a held
/// three-note chord (retriggered every second); nanoseconds per stereo sample frame.
/// `None` when the device can't be made: left out of the profile, not ranked as free.
pub fn device_ns(info: &soundcraft_dsp::PluginInfo) -> Option<f64> {
    // (measured the way the engine runs: tiny numbers flushed to zero)
    flush_denormals();
    let mut p = profiled(info)?;
    let sr = 48_000.0;
    let blocks = (10.0 * sr / 512.0) as usize;
    let input = noise_input();
    let mut io = input.clone();
    let per_second = (sr / 512.0) as usize;
    let t0 = Instant::now();
    for b in 0..blocks {
        if info.is_instrument {
            if b % per_second == 0 {
                for k in profile_notes(info.id) {
                    p.note_off(0, k);
                    p.note_on(1, k, 100);
                }
            }
            for c in io.iter_mut() {
                c.fill(0.0);
            }
        } else {
            for c in 0..2 {
                io[c].copy_from_slice(&input[c]);
            }
        }
        p.process(&mut io, 512);
    }
    Some(t0.elapsed().as_secs_f64() * 1e9 / (blocks * 512) as f64)
}

/// `ablecraft --profile [report.md]`: every device's own cost, heaviest first, as a share of
/// one core in real time. `only`: just these device ids, comma-separated (the
/// ABLECRAFT_PROFILE_ONLY setting, read by `main` - a test setting the variable raced other
/// tests reading the environment - #628).
pub fn device_profile(only: Option<&str>) -> String {
    let mut list: Vec<(&'static soundcraft_dsp::PluginInfo, f64)> = crate::fx::all_devices()
        .into_iter()
        // (no `ext_` stand-in: they pass sound to other gear and cost nothing here - #303)
        .filter(|i| !crate::fx::is_midi_fx(i.id) && !crate::fx::is_modulator(i.id) && i.id != "rack" && !i.id.starts_with("ext_"))
        // ABLECRAFT_PROFILE_ONLY=id,id measures just those (for comparing one change quickly)
        .filter(|i| only.is_none_or(|o| o.split(',').any(|w| w.trim() == i.id)))
        .filter_map(|i| (0..3).filter_map(|_| device_ns(i)).reduce(f64::min).map(|ns| (i, ns)))
        .collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    let frame_ns = 1e9 / 48_000.0;
    let mut r = String::from("# Device profile\n\nEach device alone, 10 s at 48 kHz, best of three: effects on stereo noise, instruments playing a three-note chord (the drum kits a kick, a snare and a hat; the sample instruments a test tone). \"Share of a core\" is how much of one processor core the device takes in real time.\n\n| Device | Kind | ns per sample | Share of a core |\n|---|---|---|---|\n");
    for (i, ns) in &list {
        r.push_str(&format!("| {} | {} | {:.1} | {:.2} % |\n", i.name, if i.is_instrument { "instrument" } else { "effect" }, ns, ns / frame_ns * 100.0));
    }
    r
}

#[cfg(test)]
mod tests {
    /// `--profile` leaves out the External Instrument and Audio Effect stand-ins: they pass
    /// sound to other gear and cost nothing here (#303).
    #[test]
    fn the_profile_leaves_out_the_external_stand_ins() {
        let report = super::device_profile(Some("ext_fx,ext_inst,chorus"));
        assert_eq!(report.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| Device")).count(), 1, "the Chorus measured, nothing else: {report}");
        assert!(!report.contains("External"), "no stand-in listed: {report}");
    }

    /// Every instrument is measured making sound: the ones that play samples had none, and were
    /// reported as costing almost nothing (#1181).
    #[test]
    fn the_profile_measures_instruments_playing() {
        let mut n = 0;
        for info in crate::fx::all_devices().into_iter().filter(|i| i.is_instrument && i.id != "rack" && !i.id.starts_with("ext_")) {
            let mut p = super::profiled(info).unwrap();
            for k in super::profile_notes(info.id) {
                p.note_on(1, k, 100);
            }
            let mut loud = 0f32;
            for _ in 0..90 {
                let mut io = vec![vec![0.0f32; 512]; 2];
                p.process(&mut io, 512);
                loud = io.iter().flatten().fold(loud, |m, x| m.max(x.abs()));
            }
            assert!(loud > 1e-3, "{} plays: {loud}", info.id);
            n += 1;
        }
        assert!(n > 15, "{n} instruments");
    }

    /// A device that can't be made is not measured, rather than reported as free (#455).
    #[test]
    fn a_missing_device_is_not_measured() {
        // (at the control rate already set: the rate is shared, and other tests render with it)
        let ctrl = crate::engine::perf::CTRL_RATE.load(std::sync::atomic::Ordering::SeqCst);
        assert!(super::effect_ns("no_such_effect", ctrl).is_none());
    }
}
