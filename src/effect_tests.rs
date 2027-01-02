//! Tests of the sound of single effects and instruments, made as the engine makes them
//! (`fx::create`): what Freeze holds, what a waveform's mix keeps, what comes after a silence, what
//! a controller lets go.

use crate::dsp_common::test_util::{largest, part_at, rms};
use crate::model::Song;
use soundcraft_dsp::{Plugin, SampleBuffer, SampleSource, Transport};
use std::f32::consts::TAU;
use std::sync::Arc;

const SR: f32 = 48_000.0;

/// `kind` with `set`, ready to play at `sr`.
fn device(kind: &str, sr: f32, set: &[(&str, f32)]) -> Box<dyn Plugin> {
    let mut p = crate::fx::create(kind).unwrap_or_else(|| panic!("{kind}"));
    for (id, v) in set {
        assert!(p.set_param(id, *v), "{kind} has no {id}");
    }
    p.prepare(sr, 512, 2);
    p
}

/// `x`, on both sides, through `p` in blocks of 64: both sides.
fn through(p: &mut dyn Plugin, x: &[f32]) -> [Vec<f32>; 2] {
    let mut out = [vec![], vec![]];
    for part in x.chunks(64) {
        let mut io = vec![part.to_vec(), part.to_vec()];
        p.process(&mut io, part.len());
        out[0].extend_from_slice(&io[0]);
        out[1].extend_from_slice(&io[1]);
    }
    out
}

/// A tone of `hz` at half scale.
fn tone(hz: f32, n: usize) -> Vec<f32> {
    crate::dsp_common::test_util::sine(hz, SR, n)
}

fn sample(ch: Vec<f32>) -> Option<Arc<dyn SampleSource>> {
    Some(Arc::new(SampleBuffer { sample_rate: SR, channels: vec![ch] }))
}

/// A warped zone starts with its sample's first sound, as an unwarped one does, on any key: the
/// place 30 ms in was heard first, at full level, with the attack fading in under it (#1343).
#[test]
fn a_warped_zone_starts_with_its_attack() {
    // (a hit: loud for 5 ms, then a quiet hum the other way up from 25 ms on)
    let hit: Vec<f32> = (0..48_000).map(|i| if i < 240 { 0.8 } else if i > 1_200 { -0.3 } else { 0.0 }).collect();
    for note in [48, 60, 67] {
        let play = |warp: f32| {
            let mut m = device("multi_sampler", SR, &[("attack", 0.0), ("sustain", 100.0), ("target_zone", 0.0)]);
            m.set_sample(sample(hit.clone()));
            for (id, v) in [("z_root", 60.0), ("z_warp", warp), ("z_beats", 2.0)] {
                m.set_param(id, v);
            }
            m.set_transport(&Transport { playing: true, tempo: 120.0, ..Default::default() });
            m.note_on(0, note, 127);
            through(m.as_mut(), &[0.0; 1_024])[0].clone()
        };
        let (plain, warped) = (play(0.0), play(1.0));
        assert!(plain.iter().fold(0f32, |m, v| m.max(*v)) > 0.2, "key {note}: the hit is heard");
        // (its first 21 ms: one grain from the start, and its pitch is the key's)
        for (i, (a, b)) in plain.iter().zip(&warped).enumerate() {
            assert!((a - b).abs() < 0.02, "key {note}, sample {i}: {b} warped, {a} plain");
        }
    }
}

/// The Pedal's Overdrive keeps a loud sound's note, however high its Gain: its curve turned back up
/// for loud lows, which came out as highs, and the note went up an octave (#1360).
#[test]
fn overdrive_keeps_a_loud_sounds_note() {
    for gain in [10.0, 50.0, 100.0] {
        let mut p = device("pedal", SR, &[("type", 0.0), ("gain", gain), ("mix", 100.0)]);
        let y = &through(p.as_mut(), &tone(200.0, 24_000))[0][14_400..];
        let (note, octave) = (part_at(y, 200.0, SR), part_at(y, 400.0, SR));
        assert!(note > 0.4 && note > 5.0 * octave, "Gain {gain}: {note} of the note, {octave} of its octave");
        // louder in is never lower out
        let mut p = device("pedal", SR, &[("type", 0.0), ("gain", gain), ("mix", 100.0)]);
        let lows: Vec<f32> = [-0.1f32, -0.3, -0.5, -1.0].iter().map(|v| through(p.as_mut(), &[vec![0.0; 9_600], vec![*v; 4]].concat())[0][9_603]).collect();
        assert!(lows.iter().all(|v| *v < 0.0) && lows.windows(2).all(|w| w[1] <= w[0] + 0.02), "Gain {gain}: {lows:?}");
    }
}

/// Shape turned from sine to square keeps the note all the way: a third of the way from saw to
/// square its fundamental was gone, and it sounded an octave up (#1361). On both engines.
#[test]
fn shape_keeps_the_note_from_sine_to_square() {
    for (on, off, id) in [("a_level", "b_level", "a_shape"), ("b_level", "a_level", "b_shape")] {
        let note = |shape: f32| {
            let set = [(on, 100.0), (off, 0.0), (id, shape), ("cutoff", 18_000.0), ("res", 0.0), ("f_env", 0.0), ("b_detune", 0.0), ("m1_amt", 0.0), ("m2_amt", 0.0), ("m3_amt", 0.0), ("sustain", 100.0)];
            let mut p = device("duo_synth", SR, &set);
            p.note_on(0, 48, 127);
            part_at(&through(p.as_mut(), &[0.0; 9_600])[0][2_400..], 440.0 * 2f32.powf(-21.0 / 12.0), SR)
        };
        let ends: Vec<f32> = [0.0, 33.333, 66.667, 100.0].map(note).to_vec();
        let least = ends.iter().copied().fold(f32::MAX, f32::min);
        assert!(least > 0.01, "{ends:?}");
        for shape in (0..=100).step_by(6) {
            let v = note(shape as f32);
            assert!(v > least * 0.95, "{id} at {shape}: {v} of the note, {ends:?} in its four shapes");
        }
    }
}

/// The Tempo Echo frozen plays the same sound round and round, sample for sample, whatever its time,
/// Wobble and Transition - its highs were lost pass by pass (#1362) - and a time changed meanwhile is
/// a new round. Let go, it wobbles again.
#[test]
fn a_frozen_echo_plays_the_same_every_time() {
    for transition in [0.0, 1.0, 2.0] {
        // (480.4 samples: not a whole number)
        let mut p = device("tempo_echo", SR, &[("sync", 0.0), ("link", 1.0), ("time_l", 10.0083), ("mod", 100.0), ("feedback", 80.0), ("mix", 100.0), ("lp", 20_000.0), ("hp", 20.0), ("transition", transition)]);
        through(p.as_mut(), &tone(5_000.0, 9_600));
        let before = part_at(&through(p.as_mut(), &tone(5_000.0, 4_800))[0], 5_000.0, SR);
        p.set_param("freeze", 1.0);
        // (frozen over within the first 60 ms)
        through(p.as_mut(), &[0.0; 4_800]);
        let first = through(p.as_mut(), &[0.0; 480]);
        through(p.as_mut(), &vec![0.0; 480 * 200]);
        let last = through(p.as_mut(), &[0.0; 480]);
        for c in 0..2 {
            let (a, b) = (rms(&first[c]), rms(&last[c]));
            assert!(a > 0.1 && (a - b).abs() < a * 0.01, "transition {transition}, side {c}: {a}, 200 passes on {b} ({before} before)");
        }
        // a new time, frozen still
        p.set_param("time_l", 15.0083);
        through(p.as_mut(), &vec![0.0; 48_000]);
        let x = through(p.as_mut(), &vec![0.0; 720 * 60]);
        for c in 0..2 {
            let (a, b) = (rms(&x[c][..720]), rms(&x[c][720 * 59..]));
            assert!(a > 0.01 && (a - b).abs() < a * 0.01, "transition {transition}, a new time, side {c}: {a}, then {b}");
        }
        // let go: Wobble is back, and nothing jumped on the way
        p.set_param("freeze", 0.0);
        let y = &through(p.as_mut(), &[0.0; 4_800])[0];
        let most = largest(y.windows(2).map(|w| w[1] - w[0]));
        assert!(most < 0.8, "transition {transition}: a step of {most}");
        assert!(rms(&through(p.as_mut(), &vec![0.0; 48_000])[0][47_000..]) < 0.01, "transition {transition}: it dies away again");
    }
}

/// The Dual Reverb frozen holds its tail as it is, highs and all, in every algorithm: it went dark
/// within seconds (#1362).
#[test]
fn a_frozen_reverb_keeps_its_highs() {
    for algorithm in 0..4 {
        let mut p = device("dual_reverb", SR, &[("algorithm", algorithm as f32), ("damping", 20_000.0), ("modulation", 100.0), ("early", 0.0), ("size", 37.0), ("mix", 100.0)]);
        let mut r = crate::dsp_common::Rng(0x2468_ace1);
        let noise: Vec<f32> = (0..9_600).map(|_| r.bi() * 0.5).collect();
        through(p.as_mut(), &noise);
        p.set_param("freeze", 1.0);
        through(p.as_mut(), &[0.0; 4_800]);
        // (the step from sample to sample: mostly highs)
        let highs = |p: &mut dyn Plugin| rms(&through(p, &[0.0; 9_600])[0].windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>());
        let first = highs(p.as_mut());
        through(p.as_mut(), &vec![0.0; 48_000 * 3]);
        let last = highs(p.as_mut());
        assert!(first > 1e-3 && (last / first - 1.0).abs() < 0.1, "algorithm {algorithm}: {first}, 3 s on {last}");
    }
}

/// The Dual Reverb's early sound stays in the middle however long Predelay is: the right side's came
/// 17 ms late at 250 ms (#1363).
#[test]
fn a_long_predelay_stays_in_the_middle() {
    let lag = |predelay: f32| {
        let mut p = device("dual_reverb", SR, &[("predelay", predelay), ("early", 100.0), ("mix", 100.0), ("modulation", 0.0)]);
        let mut click = vec![0.0; 24_000];
        click[0] = 1.0;
        let y = through(p.as_mut(), &click);
        let at = y.map(|s| s.iter().position(|v| v.abs() > 0.05).expect("an early reflection") as i64);
        assert!(at[0] as f32 >= predelay * 48.0, "{predelay} ms: {at:?}");
        at[1] - at[0]
    };
    let short = lag(0.0);
    for ms in [20.0, 100.0, 250.0] {
        assert!((lag(ms) - short).abs() <= 2, "at {ms} ms the right side is {} samples later, {short} without Predelay", lag(ms));
    }
}

/// Stutter Repeat repeats for as long as Gate says, after the slice it caught: a Gate no longer than
/// Grid gave no repeat, and a longer one a repeat too few (#1364).
#[test]
fn a_stutter_repeats_for_its_whole_gate() {
    // (Grid: 1/16, 1/8, 1/4 at 120 BPM; Gate in sixteenths)
    for (grid, slice, gate) in [(3.0, 24_000, 4.0), (2.0, 12_000, 1.0), (2.0, 12_000, 2.0), (1.0, 6_000, 1.0), (1.0, 6_000, 3.0), (2.0, 12_000, 8.0)] {
        let mut p = device("beat_repeat", SR, &[("interval", 5.0), ("grid", grid), ("gate", gate), ("mode", 1.0)]);
        let ramp: Vec<f32> = (0..96_000).map(|i| 0.1 + i as f32 / 200_000.0).collect();
        let mut out = vec![];
        for (k, part) in ramp.chunks(64).enumerate() {
            p.set_transport(&Transport { playing: true, tempo: 120.0, quarters: (k * 64) as f64 / 24_000.0, ..Default::default() });
            let mut io = vec![part.to_vec(), part.to_vec()];
            p.process(&mut io, part.len());
            out.extend_from_slice(&io[0]);
        }
        let len = gate as usize * 6_000;
        for i in (0..96_000).step_by(500) {
            let want = if (slice..slice + len).contains(&i) { ramp[i % slice] } else { ramp[i] };
            assert!((out[i] - want).abs() < 1e-3, "Grid {grid}, Gate {gate}: {} at sample {i}, not {want}", out[i]);
        }
    }
}

/// Reset All Controllers lifts the sustain pedal on every instrument, as the pedal itself coming up
/// does: the notes it held rang on (#1365).
#[test]
fn reset_all_controllers_lifts_the_pedal() {
    let mut held = 0;
    for info in crate::fx::instruments() {
        let play = |last: Option<[u8; 3]>| {
            let Some(mut p) = crate::fx::create(info.id) else { return vec![] };
            p.prepare(SR, 512, 2);
            p.set_param("sustain", 100.0);
            p.set_param("target_zone", 0.0);
            p.set_param("z_loop", 1.0);
            p.set_param("loop", 1.0);
            p.set_sample(sample(tone(220.0, 48_000)));
            p.midi(0, [0xB0, 64, 127]);
            p.note_on(0, 60, 100);
            through(p.as_mut(), &[0.0; 1_280]);
            p.note_off(0, 60);
            through(p.as_mut(), &[0.0; 1_280]);
            if let Some(m) = last {
                p.midi(0, m);
            }
            through(p.as_mut(), &[0.0; 6_400])[0].clone()
        };
        let (down, up, reset) = (play(None), play(Some([0xB0, 64, 0])), play(Some([0xB0, 121, 0])));
        if down != up {
            held += 1;
            assert_eq!(up, reset, "{}: not as with the pedal up", info.id);
        }
    }
    assert!(held >= 8, "only {held} instruments held the note");
}

/// Cycle Blend plays whichever sample has cycles, whichever is asked for: a silent or very short one
/// loaded as A silenced a good B (#1366).
#[test]
fn cycle_blend_plays_the_sample_that_has_cycles() {
    let good: Vec<f32> = (0..14_400).map(|i| (TAU * 220.0 * i as f32 / SR).sin() * 0.5).collect();
    for (what, bad) in [("silent", vec![0.0; 14_400]), ("short", good[..60].to_vec())] {
        for good_at in [0, 1] {
            for cycles in [0.0, 1.0, 2.0] {
                let play = |both: bool| {
                    let mut p = device("cycle_blend", SR, &[("cycles", cycles)]);
                    for k in 0..2 {
                        p.set_param("target_zone", k as f32);
                        if k == good_at {
                            p.set_sample(sample(good.clone()));
                        } else if both {
                            p.set_sample(sample(bad.clone()));
                        }
                    }
                    p.note_on(0, 57, 100);
                    rms(&through(p.as_mut(), &[0.0; 4_800])[0][2_400..])
                };
                let (alone, beside) = (play(false), play(true));
                assert!(beside > 0.01 && (alone - beside).abs() < alone * 0.05, "a {what} sample beside the good one ({good_at}), Cycles {cycles}: {beside}, {alone} without it");
            }
        }
    }
}

/// The Convolution Reverb goes over to a changed response smoothly, live and in a render, whether it
/// is as long as the last one or not: the wet sound jumped, a click at each change (#1367). It ends up
/// sounding as one set so from the start.
#[test]
fn a_changed_response_makes_no_click() {
    use crate::convo::BLOCK;
    // (480 samples a wave)
    let hum = |at: usize| (0..BLOCK).map(|i| (TAU * 100.0 * ((at + i) % 480) as f32 / SR).sin() * 0.5).collect::<Vec<f32>>();
    // (every case that jumps is named, not only the first)
    let mut wrong = vec![];
    for offline in [false, true] {
        for (id, from, to) in [("predelay", 30.0, 146.0), ("predelay", 146.0, 30.0), ("decay", 0.3, 0.6), ("decay", 0.6, 0.3), ("lowcut", 20.0, 200.0), ("highcut", 9_000.0, 1_000.0)] {
            let set = |v: f32| {
                let mut all = vec![("mix", 100.0), ("decay", 0.3), ("lowcut", 20.0)];
                all.retain(|p| p.0 != id);
                all.push((id, v));
                all
            };
            let mut p = device("convolution", SR, &set(from));
            p.set_offline(offline);
            let mut unchanged = device("convolution", SR, &set(from));
            unchanged.set_offline(true);
            let mut fresh = device("convolution", SR, &set(to));
            fresh.set_offline(true);
            let (mut steady, mut after, mut same) = (0f32, 0f32, 0f32);
            let mut last = [0.0f32; 2];
            // (a response is built on a thread of its own, slower on a busy computer: played on until
            // it is heard, and 55 blocks more)
            let mut came = None;
            for k in 0..4_000 {
                if came.is_some_and(|c| k >= c + 55) {
                    break;
                }
                if k == 35 {
                    p.set_param(id, to);
                }
                if k > 35 && came.is_none() {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                let x = hum(k * BLOCK);
                let y = through(p.as_mut(), &x)[0].clone();
                let u = through(unchanged.as_mut(), &x)[0].clone();
                if k >= 35 && came.is_none() && y.iter().zip(&u).any(|(a, b)| (a - b).abs() > 1e-4) {
                    came = Some(k);
                }
                let z = through(fresh.as_mut(), &x)[0].clone();
                let b = bend(&[&last[..], &y[..]].concat());
                last = [y[BLOCK - 2], y[BLOCK - 1]];
                match k {
                    0..30 => {}
                    30..35 => steady = steady.max(b),
                    _ if came.is_none_or(|c| k < c + 50) => after = after.max(b),
                    _ => same = same.max(largest(y.iter().zip(&z).map(|(a, b)| a - b))),
                }
            }
            let what = format!("{id} {from} to {to}, in a render: {offline}");
            // (Predelay moves the hum by 11.6 of its waves, not by whole ones, which would hide it;
            // the hum is about as loud as full scale: a jump in it bends by up to that. A longer
            // response has nothing yet of the sound from before its reach; that part comes in as
            // sound comes in to any reverb)
            if came.is_none() || steady == 0.0 || after > 0.02 {
                wrong.push(format!("{what}: a bend of {after}, {steady} before"));
            }
            if same > 1e-3 {
                wrong.push(format!("{what}: {same} from one set so from the start"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// How sharply `x` bends at most, from sample to sample: tiny for a hum, large at a jump.
fn bend(x: &[f32]) -> f32 {
    largest(x.windows(3).map(|w| w[2] - 2.0 * w[1] + w[0]))
}

/// The loudest sound `p` makes of a click of `level` at `sr` after the engine would have put it to rest
/// (it was silent for as long as the engine waits; 0: all of its sound came out).
fn lost(p: &mut dyn Plugin, sr: f32, level: f32) -> f32 {
    let (mut quiet, mut most) = (0, 0f32);
    let waits = crate::engine::rest_wait(p, 64);
    // (running for a while: a read head that moves isn't where it began)
    through(p, &[0.0; 1_600]);
    for k in 0..(sr * 0.15) as usize / 64 {
        let mut io = vec![vec![0.0f32; 64]; 2];
        if k == 0 {
            io.iter_mut().for_each(|c| c[0] = level);
        }
        p.process(&mut io, 64);
        if k == 0 {
            continue;
        }
        let peak = largest(io.iter().flatten());
        // (broken sound is not a silence)
        if quiet >= waits || !peak.is_finite() {
            most = most.max(peak);
        } else if peak < 1e-6 {
            quiet += 64;
        } else {
            quiet = 0;
        }
    }
    most
}

/// No effect is put to rest while it still has something to play, whatever its controls: the Auto
/// Filter's Comb lost its ringing and Pitch Correct its last sound, and played it under the next one
/// (#1368); the Speaker Cabinet's Far microphone at 96 kHz the bounce of a very quiet one - a loud
/// one's filters ring until it has come (#1418). Every effect, with each choice and each control at both
/// ends of its range, a loud click and a very quiet one.
#[test]
fn no_effect_rests_before_its_sound_is_out() {
    // (a device, a rate, the controls set)
    type Case = (&'static str, f32, Vec<(&'static str, f32)>);
    let mut cases: Vec<Case> = vec![];
    for info in crate::fx::effects() {
        if crate::fx::is_midi_fx(info.id) || crate::fx::is_modulator(info.id) || !crate::engine::may_rest(info.id) {
            continue;
        }
        cases.push((info.id, 48_000.0, vec![]));
        for p in info.params.iter().filter(|p| p.id != "freeze") {
            // (at 96 kHz, twice the wait in samples, the choices)
            if p.choices.is_empty() {
                cases.extend([p.min, p.max].map(|v| (info.id, 48_000.0, vec![(p.id, v)])));
            } else {
                cases.extend((0..p.choices.len()).flat_map(|k| [48_000.0, 96_000.0].map(|sr| (info.id, sr, vec![(p.id, k as f32)]))));
            }
        }
    }
    for sr in [48_000.0, 96_000.0] {
        for res in [0.0, 50.0, 90.0, 100.0] {
            for f in [20.0, 50.0, 400.0] {
                cases.push(("auto_filter", sr, vec![("type", 6.0), ("freq", f), ("res", res), ("env", 0.0)]));
            }
        }
        // (Pitch Correct down a little: its two read heads meet the click some 830 samples apart)
        for semis in [-12.0, -5.0, -4.0, -3.0, 7.0, 12.0] {
            cases.push(("pitch_correct", sr, vec![("shift", semis)]));
        }
    }
    let wrong: Vec<String> = crate::par::map(&cases, |(kind, sr, set)| {
        let mut p = crate::fx::create(kind).unwrap();
        for (id, v) in set {
            p.set_param(id, *v);
        }
        p.prepare(*sr, 64, 2);
        [1.0, 1e-4].into_iter().find_map(|level| {
            p.reset();
            let lost = lost(p.as_mut(), *sr, level);
            (lost > (level * 1e-4).max(5e-6)).then(|| format!("{kind} at {sr} {set:?}: {lost} of a click of {level} never came out"))
        })
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(cases.len() > 500 && wrong.is_empty(), "{} of {}:\n{}", wrong.len(), cases.len(), wrong.join("\n"));
}

/// `x` at 120 BPM on a track with `kind`, as the engine plays it, in a Set changed by `edit`.
fn on_a_track(kind: &str, sr: f32, set: &[(&str, f32)], x: &[f32], edit: impl FnOnce(&mut Song)) -> Vec<f32> {
    let mut s = Song::empty();
    s.tempo = 120.0;
    let t = s.add_track(crate::model::TrackKind::Audio, 0);
    let beats = x.len() as f64 * 2.0 / sr as f64;
    let mut c = crate::model::Clip::midi("x", [0, 0, 0], beats);
    c.audio = Some(crate::model::AudioRef { path: "x.wav".into(), data: Some(Arc::new(crate::model::AudioData::new(sr, vec![x.to_vec()]))) });
    c.gain_db = 0.0;
    s.tracks[t].arrangement.push(crate::model::ArrClip::new(0.0, beats, c));
    let mut d = s.device(kind).unwrap();
    for (id, v) in set {
        d.set(id, *v);
    }
    s.tracks[t].devices = vec![d];
    edit(&mut s);
    let mut rt = crate::engine::Rt::new_offline(&s, sr);
    rt.back_to_arrangement();
    rt.sync(&s);
    rt.beat = 0.0;
    rt.playing = true;
    let mut out = vec![];
    for _ in 0..x.len() / 64 {
        rt.render(64);
        out.extend(rt.out.chunks(2).map(|f| f[0]));
    }
    out
}

/// The three of #1368 on a track, played by the engine: a click's later sound comes out - for the Far
/// microphone a very quiet click's (#1418) - and none of it under the next click a second later.
#[test]
fn a_late_repeat_is_heard_on_a_track() {
    for (kind, sr, level, set) in [("auto_filter", 48_000.0, 1.0, &[("type", 6.0), ("freq", 50.0), ("res", 90.0)][..]), ("pitch_correct", 48_000.0, 1.0, &[("shift", 7.0)][..]), ("speaker_cab", 96_000.0, 1e-4, &[("mic", 2.0), ("mix", 100.0)][..])] {
        let mut x = vec![0.0; sr as usize * 2];
        for k in [0, sr as usize] {
            x[k + 64] = level;
        }
        let out = on_a_track(kind, sr, set, &x, |_| {});
        // the same clicks through the device alone, never rested
        let alone = &through(device(kind, sr, set).as_mut(), &x)[0];
        let half = sr as usize - 256;
        let energy = |v: &[f32]| v.iter().map(|x| (x * x) as f64).sum::<f64>();
        let of = |a: usize, b: usize| energy(&out[a..b]) / energy(&alone[a..b]);
        assert!((of(0, half) - 1.0).abs() < 0.05, "{kind}: {} of the first click's sound", of(0, half));
        // (Pitch Correct's read heads stand still while it rests, so the second click meets them
        // elsewhere: only its first is the same)
        assert!(kind == "pitch_correct" || (of(half, out.len()) - 1.0).abs() < 0.05, "{kind}: {} of the second's", of(half, out.len()));
        // (what comes after the first silence is there: as large a part of it as of the whole)
        let late = |v: &[f32]| energy(&v[2_000..half]) / energy(&v[..half]);
        assert!((late(&out) - late(alone)).abs() < 0.05 * late(alone).max(1e-3), "{kind}: {} of its sound comes late, {} alone", late(&out), late(alone));
    }
}

/// A hit just after the bar line, with silence before it, is caught and repeated by Stutter Repeat:
/// the engine rests the effect in a silence, and its waking was taken for a jump of the song (#1444).
/// One between two lines isn't, the effect rested or not.
#[test]
fn a_stutter_catches_a_hit_after_a_silence() {
    let hit = 720;
    for (at, repeated) in [(4 * 24_000 + 600, true), (3 * 24_000 + 600, false), (600, true), (8 * 24_000 + 600, true)] {
        let mut x = vec![0.0; 12 * 24_000];
        x[at..at + hit].fill(0.5);
        let y = on_a_track("beat_repeat", SR, &[], &x, |_| {});
        let loud = |from: usize| rms(&y[from + 100..from + hit - 100]);
        assert!(loud(at) > 0.1, "the hit at {at} itself");
        // (Interval 1 Bar, Grid 1/16, Gate 8: the bar's first sixteenth eight times more)
        for k in 1..=8 {
            assert_eq!(loud(at + k * 6_000) > 0.1, repeated, "a hit at {at}, repeat {k}: {}", loud(at + k * 6_000));
        }
        assert!(loud(at + 9 * 6_000) < 1e-3, "and no more");
    }
    // the song jumped to between two lines while it rested: the next line is the first
    let mut p = device("beat_repeat", SR, &[]);
    let mut play = |from: f64, blocks: usize, x: f32| -> Vec<f32> {
        (0..blocks).flat_map(|k| {
            p.set_transport(&Transport { playing: true, tempo: 120.0, quarters: from + (k * 512) as f64 / 24_000.0, ..Default::default() });
            // (resting: told where the song is, not played)
            if x == 0.0 {
                return vec![0.0; 512];
            }
            let mut io = vec![(0..512).map(|i| x + (k * 512 + i) as f32 * 1e-5).collect::<Vec<f32>>(); 2];
            p.process(&mut io, 512);
            io.swap_remove(0)
        }).collect()
    };
    play(0.0, 1, 0.1);
    play(512.0 / 24_000.0, 4, 0.0);
    play(5.0, 4, 0.0);
    let y = play(5.0 + 4.0 * 512.0 / 24_000.0, 40, 0.1);
    assert!(y.windows(2).all(|w| w[1] > w[0]), "as it came in, not repeated");
}

/// "1 Bar" and "2 Bars" are the Set's own bars: in 3/4, and after a change to 4/4, what a synced
/// effect or modulator does stays on the bar lines (#1448).
#[test]
fn synced_bars_are_the_sets_bars() {
    // 3/4 for three bars (lines at 0, 3, 6), then 4/4 (9, 13, 17, 21)
    let signature = |s: &mut Song| {
        (s.sig_num, s.sig_den) = (3, 4);
        s.sig_changes = vec![crate::model::SigChange { beat: 9.0, num: 4, den: 4 }];
        s.fix();
    };
    let steady = vec![0.5; 21 * 24_000];
    let near = |y: &[f32], beat: f64| rms(&y[(beat * 24_000.0) as usize..][..1_200]);
    let bars = [3.0, 6.0, 9.0, 13.0, 17.0];
    // Pump ducks on each line, and is back up before the next
    let y = on_a_track("pump", SR, &[("rate", 11.0)], &steady, signature);
    for b in bars {
        assert!(near(&y, b + 0.02) < 0.5 * near(&y, b - 0.1), "Pump at {b}: {} then {}", near(&y, b - 0.1), near(&y, b + 0.02));
    }
    // 2 Bars: every second line, across the change (0, 6, 13, 21)
    let y = on_a_track("pump", SR, &[("rate", 12.0)], &steady, signature);
    for (b, ducks) in [(3.0, false), (6.0, true), (9.0, false), (13.0, true), (17.0, false)] {
        assert_eq!(near(&y, b + 0.02) < 0.5 * near(&y, b - 0.1), ducks, "Pump on 2 Bars at {b}");
    }
    // Auto Filter's square LFO: open for the first half of the bar
    let hiss: Vec<f32> = (0..steady.len()).map(|i| if i % 4 < 2 { 0.4 } else { -0.4 }).collect();
    let set = [("freq", 1_000.0), ("lfo_amount", 100.0), ("lfo_shape", 4.0), ("lfo_sync", 1.0), ("lfo_sync_rate", 11.0)];
    let shapes = crate::fx::info("auto_filter").unwrap().params.iter().find(|p| p.id == "lfo_shape").unwrap().choices;
    let square = shapes.iter().position(|s| *s == "Square").expect("a square LFO") as f32;
    let set: Vec<(&str, f32)> = set.iter().map(|&(k, v)| (k, if k == "lfo_shape" { square } else { v })).collect();
    let y = on_a_track("auto_filter", SR, &set, &hiss, signature);
    for b in bars {
        let (before, after) = (near(&y, b - 0.1), near(&y, b + 0.02));
        assert!(before.max(after) > 3.0 * before.min(after), "Auto Filter turns at {b}: {before}, {after}");
    }
    // Stutter Repeat catches the bar's first sixteenth, at the default Interval of 1 Bar
    let ramp: Vec<f32> = (0..steady.len()).map(|i| 0.1 + i as f32 / 800_000.0).collect();
    let y = on_a_track("beat_repeat", SR, &[], &ramp, signature);
    let dry = on_a_track("beat_repeat", SR, &[("chance", 0.0)], &ramp, signature);
    for b in bars {
        let i = (b * 24_000.0) as usize;
        assert!((y[i + 3_000] - dry[i + 3_000]).abs() < 1e-3 && (y[i + 9_000] - dry[i + 3_000]).abs() < 2e-3, "Stutter Repeat at {b}");
    }
    // the delays: one bar of 3/4 is 1.5 seconds
    let mut click = vec![0.0; 9 * 24_000];
    click[0] = 1.0;
    for (kind, set) in [("tempo_echo", &[("sync", 1.0), ("sync_l", 11.0), ("sync_r", 11.0), ("mix", 100.0), ("mod", 0.0)][..]), ("grain_delay", &[("sync", 1.0), ("sync_rate", 11.0), ("mix", 100.0), ("spray", 0.0)][..])] {
        let has = crate::fx::info(kind).unwrap().params;
        let set: Vec<(&str, f32)> = set.iter().copied().filter(|(id, _)| has.iter().any(|p| p.id == *id)).collect();
        let mut x = click.clone();
        x[..2_400].fill(0.5);
        let y = on_a_track(kind, SR, &set, &x, signature);
        let first = y.iter().position(|v| v.abs() > 0.02).expect("an echo");
        assert!((70_000..74_500).contains(&first), "{kind}: the first echo at {first}");
    }
}

/// Multi Drive with nothing coming in gives nothing, whichever stage is on Rectify: its resting
/// level went out as a thump whenever the effect started (#1453). A sound is rectified as before.
#[test]
fn a_rectifier_starts_without_a_thump() {
    for routing in 0..4 {
        for (one, two) in [(4.0, 0.0), (0.0, 4.0), (4.0, 4.0), (4.0, 3.0)] {
            let set = [("routing", routing as f32), ("shape1", one), ("shape2", two), ("feedback", 40.0)];
            let mut p = device("multi_drive", SR, &set);
            let y = through(p.as_mut(), &[0.0; 9_600]);
            assert!(y.iter().flatten().all(|v| v.abs() < 1e-5), "routing {routing}, shapes {one} and {two}");
        }
    }
    let mut p = device("multi_drive", SR, &[("routing", 0.0), ("shape1", 4.0), ("drive1", 0.0)]);
    let y = &through(p.as_mut(), &tone(200.0, 48_000))[0][24_000..];
    assert!(part_at(y, 400.0, SR) > 10.0 * part_at(y, 200.0, SR), "folded up: an octave higher");
}

/// Pitch Correct holds a low voice steady at every sample rate: its window was 1,400 samples at each
/// of them, at 96 kHz half a period of this one, and its two heads cancelled each other (#1447).
#[test]
fn a_low_voice_is_corrected_steadily_at_every_rate() {
    for sr in [44_100.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
        // (in C major, 70 Hz goes up to D)
        let mut p = device("pitch_correct", sr, &[("speed", 1.0), ("scale", 0.0), ("mix", 100.0)]);
        let y = &through(p.as_mut(), &crate::dsp_common::test_util::sine(70.0, sr, sr as usize * 3))[0][sr as usize..];
        // (each piece two periods long)
        let pieces: Vec<f32> = y.chunks_exact((sr / 35.0) as usize).map(rms).collect();
        let (lo, hi) = pieces.iter().fold((f32::MAX, 0f32), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        assert!(lo > 0.7 * hi, "at {sr} Hz: from {lo} to {hi}");
    }
}

/// All Sound Off and All Notes Off (a controller's panic button) end a kit's and the One-Shot
/// Sampler's hits, which play on whatever the keys do; other controllers don't (#1451).
#[test]
fn a_panic_ends_the_samplers_hits() {
    for (kind, pad) in [("drum_kit", true), ("drum_sampler", false)] {
        for (cc, ends) in [(120, true), (123, true), (1, false)] {
            let mut p = device(kind, SR, &[]);
            if pad {
                p.set_param("target_pad", (60 - crate::fx::KIT_BASE_NOTE) as f32);
            }
            p.set_sample(sample(vec![0.5; 96_000]));
            p.note_on(0, 60, 127);
            assert!(rms(&through(p.as_mut(), &[0.0; 4_800])[0][2_400..]) > 0.05, "{kind} plays");
            p.midi(0, [0xB0, cc, 0]);
            let y = &through(p.as_mut(), &[0.0; 4_800])[0][3_600..];
            assert_eq!(rms(y) < 1e-3, ends, "{kind}, CC {cc}: {}", rms(y));
        }
    }
}

/// With all its voices sounding, a kit's new hit takes the one started longest ago - not one struck
/// a moment before - and that one fades out (#1450).
#[test]
fn a_full_kit_lets_the_oldest_hit_go() {
    let pad = |p: &mut dyn Plugin, note: u8, x: Vec<f32>| {
        p.set_param("target_pad", (note - crate::fx::KIT_BASE_NOTE) as f32);
        p.set_sample(sample(x));
    };
    // each hit's own tone, so each can be told apart
    let hz = |k: usize| 300.0 + 100.0 * k as f32;
    let mut p = device("drum_kit", SR, &[]);
    for k in 0..34 {
        pad(p.as_mut(), 40 + k as u8, tone(hz(k), 96_000).iter().map(|v| v * 0.1).collect());
    }
    // 31 ringing, one of them over: then a kick takes the free voice and a snare the oldest
    for k in 0..31 {
        p.note_on(0, 40 + k as u8, 127);
        through(p.as_mut(), &[0.0; 64]);
    }
    p.note_on(0, 71, 127);
    p.note_on(0, 72, 127);
    p.note_on(0, 73, 127);
    let y = &through(p.as_mut(), &[0.0; 24_000])[0];
    let part = |k: usize| part_at(&y[4_800..], hz(k), SR);
    let usual = part(10);
    let gone: Vec<usize> = (0..34).filter(|&k| part(k) < 0.1 * usual).collect();
    assert_eq!(gone, [0, 1], "the two that began first made room");
    // and they didn't end with a click: a steady sound let go of falls over some milliseconds
    let mut p = device("drum_kit", SR, &[]);
    pad(p.as_mut(), 40, vec![0.5; 96_000]);
    pad(p.as_mut(), 41, vec![0.0; 96_000]);
    for _ in 0..32 {
        p.note_on(0, 40, 127);
    }
    let before = through(p.as_mut(), &[0.0; 64])[0][63];
    p.note_on(0, 41, 127);
    let y = &through(p.as_mut(), &[0.0; 960])[0];
    let step = y.iter().fold((before, 0f32), |(was, most), v| (*v, most.max((v - was).abs()))).1;
    let fell = before - y[959];
    assert!(fell > 0.0 && step < 0.05 * fell, "a step of {step} of the {fell} it fell");
}

/// A note begun while Cycle Blend's sample is still being analysed, and held until it is, sounds from
/// then; one let go before doesn't (#1452).
#[test]
fn a_held_note_waits_for_cycle_blends_sample() {
    for held in [true, false] {
        let mut p = device("cycle_blend", SR, &[]);
        // (as while playing: the analysis on a thread of its own, some of it left when the note comes)
        p.set_offline(false);
        let s = sample(tone(if held { 220.0 } else { 221.0 }, 960_000)).unwrap();
        p.set_sample(Some(s.clone()));
        p.note_on(0, 57, 100);
        if !held {
            p.note_off(64, 57);
        }
        assert_eq!(rms(&through(p.as_mut(), &[0.0; 128])[0]), 0.0);
        while crate::cycleblend::analysis_ready(&s).is_none() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let loud = rms(&through(p.as_mut(), &[0.0; 4_800])[0]);
        assert_eq!(loud > 0.01, held, "held: {held}, {loud}");
    }
}

/// The Auto Filter's cutoff thrown over many octaves at once, by its LFO or by hand, never bursts: the
/// Clean circuit put out up to a hundred thousand million times full scale (#1537).
#[test]
fn a_filter_thrown_over_octaves_never_bursts() {
    let types = crate::fx::info("auto_filter").unwrap().params[0].choices.len();
    assert_eq!(types, 10, "every type is here");
    let mut runs = vec![];
    for sr in [44_100.0, 48_000.0, 96_000.0, 192_000.0f32] {
        for ty in 0..types {
            // (the circuits are the first four types')
            for circuit in 0..if ty < 4 { crate::fx::FILTER_CIRCUITS.len() } else { 1 } {
                for (slope, base, amount) in [(0.0, 1_200.0, 100.0), (1.0, 5_000.0, 50.0f32)] {
                    // (every LFO shape; then none, Frequency turned fast instead, at two paces)
                    for shape in 0..crate::fx::info("auto_filter").unwrap().params[6].choices.len() + 2 {
                        for res in [0.0, 25.0, 70.0, 100.0f32] {
                            runs.push((sr, ty, circuit, (slope, base, amount), shape, res));
                        }
                    }
                }
            }
        }
    }
    let shapes = crate::fx::info("auto_filter").unwrap().params[6].choices.len();
    let bad: Vec<String> = crate::par::map(&runs, |&(sr, ty, circuit, (slope, base, amount), shape, res)| {
        let x = crate::dsp_common::test_util::sine(220.0, sr, sr as usize / 2);
        let thrown = shape >= shapes;
        let mut p = device("auto_filter", sr, &[("type", ty as f32), ("circuit", circuit as f32), ("slope", slope), ("freq", base), ("res", res), ("lfo_amount", if thrown { 0.0 } else { amount }), ("lfo_shape", if thrown { 0.0 } else { shape as f32 }), ("lfo_rate", 7.0)]);
        let mut most = 0f32;
        for (k, part) in x.chunks(if shape == shapes { 64 } else { 960 }).enumerate() {
            if thrown {
                p.set_param("freq", if k % 2 == 0 { 26.0 } else { 19_900.0 });
            }
            most = most.max(largest(through(p.as_mut(), part).iter().flatten()));
        }
        // (a filter resting on the tone gives half of its Q, twice through half of Q times Q)
        let q = crate::fx::res_to_q(res).max(1.0);
        let still = if ty >= 5 || matches!(ty, 2 | 3) { 1.0 } else if slope > 0.5 { q * q } else { q };
        (!most.is_finite() || most > 0.5 * still + 2.5).then(|| format!("type {ty}, circuit {circuit}, slope {slope}, LFO shape {shape}, Resonance {res} at {sr}: {most}"))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(bad.is_empty(), "{} of {}: {:#?}", bad.len(), runs.len(), &bad[..bad.len().min(40)]);
}

/// At rest, and turned slowly, the DJ, Notch + Low-pass and Vowel types are the filters they were:
/// second-order sections, there designed anew every 16 samples (#1537).
#[test]
fn the_filter_types_sound_as_they_did() {
    use soundcraft_dsp::biquad::{Biquad, FilterType::*};
    let x: Vec<f32> = tone(330.0, 48_000).iter().zip(tone(2_900.0, 48_000)).map(|(a, b)| (a + b) * 0.5).collect();
    for ty in [5usize, 8, 9] {
        for steep in [false, true] {
            // (Frequency from, and to by the end; the DJ filter below its middle, then above it)
            for (from, to) in [(300.0, 300.0), (6_000.0, 6_000.0), (200.0, 600.0), (3_000.0, 9_000.0f32)] {
                let mut p = device("auto_filter", SR, &[("type", ty as f32), ("slope", steep as u8 as f32), ("freq", from), ("res", 60.0), ("morph", 30.0), ("lfo_amount", 0.0)]);
                let mut f = [Biquad::design(LowPass, 1_000.0, 0.707, 0.0, SR); 3];
                let (mut worst, mut loud) = (0f32, 0f32);
                for (k, part) in x.chunks(64).enumerate() {
                    let hz = from * (to / from).powf(k as f32 * 64.0 / x.len() as f32);
                    p.set_param("freq", hz);
                    let q = crate::fx::res_to_q(60.0);
                    match ty {
                        5 => {
                            let (kind, cut) = crate::fx::dj_filter(hz).unwrap();
                            f[..2].iter_mut().for_each(|f| f.set(kind, cut, 0.707, 0.0, SR));
                        }
                        8 => {
                            f[0].set(Notch, hz, q, 0.0, SR);
                            f[1..].iter_mut().for_each(|f| f.set(LowPass, (hz * 2.0).min(SR * 0.45), 0.707, 0.0, SR));
                        }
                        _ => {
                            let (a, b) = crate::fx::vowel_formants(0.3, hz);
                            f[0].set(BandPass, a.min(SR * 0.45), 4.0 + 0.6 * 12.0, 0.0, SR);
                            f[1].set(BandPass, b.min(SR * 0.45), 4.0 + 0.6 * 12.0, 0.0, SR);
                        }
                    }
                    let got = through(p.as_mut(), part);
                    for (x, y) in part.iter().zip(&got[0]) {
                        let want = match ty {
                            5 => {
                                let y = f[0].process_sample(*x);
                                if steep { f[1].process_sample(y) } else { y }
                            }
                            8 => {
                                let y = f[0].process_sample(*x);
                                let y = f[1].process_sample(y);
                                if steep { f[2].process_sample(y) } else { y }
                            }
                            _ => f[0].process_sample(*x) + 0.7 * f[1].process_sample(*x),
                        };
                        (worst, loud) = (worst.max(largest([want - y])), loud.max(want.abs()));
                    }
                }
                assert!(loud > 0.01, "something passes");
                // (moving, it glides where it went in steps of 64 here: a hair apart)
                let most = if from == to { 1e-4 } else { 0.02 };
                assert!(worst < most, "type {ty}, steep {steep}, {from} to {to} Hz: {worst} apart");
            }
        }
    }
}

/// The Saturating Limiter's gain comes down over its Lookahead, and is down when the hit comes out: it
/// dropped in one step 3 ms before, a click ahead of every loud hit (#1539).
#[test]
fn a_look_ahead_limiter_comes_down_without_a_click() {
    for sr in [44_100.0, 48_000.0, 96_000.0] {
        let x: Vec<f32> = (0..sr as usize).map(|i| {
            let hit = if (24_000..24_300).contains(&i) { 1.6 } else { 0.0 };
            0.8 * (TAU * 60.0 * i as f32 / sr).sin() + hit
        }).collect();
        let mut p = device("color_limiter", sr, &[("saturation", 0.0)]);
        let y = through(p.as_mut(), &x)[0].clone();
        let late = p.latency();
        assert!(late > 100);
        let ceiling = 10f32.powf(-0.3 / 20.0);
        // (sin's own largest step here is 0.007)
        let step = largest((20_000..24_000 + late - 1).map(|i| y[i + 1] - y[i]));
        assert!(step < 0.02, "before the hit at {sr}: a step of {step}");
        // the whole hit by its gain, not cut off at the ceiling
        let gain = |i: usize| y[i + late] / x[i];
        let peak = (24_000..24_300).map(|i| x[i]).fold(0.0, f32::max);
        for i in 24_000..24_300 {
            assert!(y[i + late] <= ceiling + 1e-5 && gain(i) <= ceiling / x[i] + 1e-4, "sample {i} at {sr}");
        }
        let jump = largest((24_000..24_299).map(|i| gain(i + 1) - gain(i)));
        assert!(jump < 0.01 && gain(24_000) < ceiling / x[24_000] + 1e-4 && peak > 1.6, "the gain is steady through the hit: {jump}");
    }
    // Lookahead off: as before, at once
    let mut p = device("color_limiter", SR, &[("saturation", 0.0), ("lookahead", 0.0)]);
    let y = through(p.as_mut(), &[vec![0.1; 640], vec![2.0; 64]].concat())[0].clone();
    assert!((y[639] - 0.1).abs() < 1e-3 && (y[640] - 0.966).abs() < 1e-2, "{} {}", y[639], y[640]);
}

/// A chord of long, dense grains sounds steady: each note used its share of the grains up in a
/// burst, then began none until they ended, and the level swung once every Grain Size (#1538).
#[test]
fn a_dense_chord_of_grains_is_steady() {
    for (kind, set) in [
        ("grain_player", &[("density", 200.0), ("size", 1_000.0), ("spread", 0.0)][..]),
        ("grain_cloud", &[("density", 200.0), ("size", 1_000.0), ("spread", 0.0)][..]),
        ("grain_studio", &[("size", 1_000.0), ("shape", 50.0)][..]),
        ("grain_studio", &[("size", 1_000.0), ("mode", 1.0)][..]),
    ] {
        for notes in [2, 4, 8] {
            let mut p = device(kind, SR, set);
            for id in ["sustain", "s1"] {
                p.set_param(id, 100.0);
            }
            // (a sample that is 0.5 all through: what is heard is how many grains sound, and how loud)
            p.set_sample(sample(vec![0.5; 192_000]));
            for k in 0..notes {
                p.note_on(0, 48 + 3 * k, 100);
            }
            let y = through(p.as_mut(), &vec![0.0; 240_000])[0].clone();
            let level: Vec<f32> = y[96_000..].chunks(2_400).map(rms).collect();
            let (low, high) = level.iter().fold((f32::MAX, 0f32), |(a, b), v| (a.min(*v), b.max(*v)));
            assert!(high > 0.01 && high < low * 1.6, "{kind} {set:?}, {notes} notes: from {low} to {high}");
        }
    }
}

/// A delay time turned while sound plays moves over without a crackle (#1541): the Stereo Widener's,
/// and its siblings'.
#[test]
fn a_delay_turned_while_it_sounds_doesnt_crackle() {
    type Way = (&'static str, &'static [(&'static str, f32)], &'static str, f32, f32);
    let ways: [Way; 12] = [
        ("stereo_widener", &[("width", 100.0), ("mono_below", 20.0)], "haas", 0.0, 20.0),
        ("time_align", &[], "left", 0.0, 60.0),
        ("time_align", &[("link", 0.0)], "right", 10.0, 0.0),
        ("filter_delay", &[("dry", -36.0), ("m_sync", 0.0), ("m_freq", 200.0), ("m_fb", 0.0), ("l_on", 0.0), ("r_on", 0.0)], "m_time", 20.0, 80.0),
        ("multi_drive", &[("drive1", 0.0), ("drive2", 0.0), ("feedback", 60.0)], "fb_time", 5.0, 40.0),
        ("dual_reverb", &[("mix", 100.0), ("modulation", 0.0)], "predelay", 10.0, 60.0),
        ("dual_reverb", &[("mix", 100.0), ("modulation", 0.0)], "size", 20.0, 90.0),
        ("dual_reverb", &[("mix", 100.0), ("early", 0.0)], "size", 90.0, 20.0),
        ("chorus", &[("mix", 100.0), ("warmth", 0.0)], "delay", 5.0, 25.0),
        ("chorus", &[("mix", 100.0), ("warmth", 0.0), ("mode", 1.0)], "delay", 25.0, 5.0),
        ("chorus", &[("mix", 100.0), ("warmth", 0.0), ("mode", 2.0)], "depth", 20.0, 100.0),
        ("resonators", &[("mix", 100.0), ("filter", 200.0)], "note", 40.0, 60.0),
    ];
    let x = tone(200.0, 96_000);
    // how sharply a sound bends, for how loud it is: a click is a jump, a tone's bends are small
    let sharp = |y: &[f32]| {
        // (one side that isn't a number was lost beside the other - #1829)
        assert!(largest(y).is_finite(), "it isn't all numbers");
        bend(y) / largest(y)
    };
    for (kind, set, id, from, to) in ways {
        let play = |moves: bool| {
            let mut p = device(kind, SR, set);
            p.set_transport(&Transport { playing: true, tempo: 120.0, ..Default::default() });
            for (k, _) in set {
                assert!(p.param(k).is_some(), "{kind} has no {k}");
            }
            assert!(p.set_param(id, from), "{kind} has no {id}");
            let mut out = [vec![], vec![]];
            for (k, part) in x.chunks(512).enumerate() {
                // (a new value every 512 samples, from half a second on)
                if moves && k > 50 {
                    p.set_param(id, from + (to - from) * ((k - 50) as f32 / 60.0).min(1.0));
                }
                let y = through(p.as_mut(), part);
                for c in 0..2 {
                    out[c].extend_from_slice(&y[c]);
                }
            }
            sharp(&out[0][24_000..]).max(sharp(&out[1][24_000..]))
        };
        let (still, turned) = (play(false), play(true));
        assert!(turned < still + 0.012, "{kind} {id}: bends by {turned}, {still} left alone");
    }
}

/// Stutter Repeat repeats too when its lines come no further apart than the slice is long: each line
/// threw away the slice being caught, and nothing was ever repeated (#1542).
#[test]
fn a_stutter_repeats_with_lines_as_close_as_its_grid() {
    let x: Vec<f32> = (0..96_000).map(|i| 0.1 + i as f32 / 200_000.0).collect();
    // (Interval, Grid: 1/16 and 1/16, 1/32 and 1/16, 1/8 and 1/8, 1/16 and 1/8; Gate 2 sixteenths)
    for (interval, grid, slice) in [(1.0, 1.0, 6_000), (0.0, 1.0, 6_000), (2.0, 2.0, 12_000), (1.0, 2.0, 12_000)] {
        let y = on_a_track("beat_repeat", SR, &[("interval", interval), ("grid", grid), ("gate", 2.0), ("mode", 1.0)], &x, |_| {});
        // a slice as it came in, Gate of it again, and the next slice
        let round = slice + 12_000;
        for i in (100..90_000).step_by(700) {
            let (r, k) = (i / round, i % round);
            // (a line may fall a sample beside its place)
            if (k + 4) % slice < 8 {
                continue;
            }
            let want = x[r * round + if k < slice { k } else { (k - slice) % slice }];
            assert!((y[i] - want).abs() < 2e-3, "Interval {interval}, Grid {grid}: {} at {i}, not {want}", y[i]);
        }
    }
    // lines further apart still cut the repeats short: a long Gate begins again on each
    let y = on_a_track("beat_repeat", SR, &[("interval", 3.0), ("grid", 1.0), ("gate", 16.0), ("mode", 1.0)], &x, |_| {});
    assert!((y[24_100] - x[24_100]).abs() < 2e-3 && (y[30_100] - x[24_100]).abs() < 2e-3, "{} {}", y[24_100], y[30_100]);
}

/// The Auto Filter's Morph is drawn as doing nothing just in the types it does nothing in: Vowel
/// uses it too, and was said not to (#1560).
#[test]
fn morph_is_idle_only_where_it_does_nothing() {
    let x: Vec<f32> = tone(110.0, 9_600).iter().map(|v| v.signum() * 0.3).collect();
    let types = crate::fx::info("auto_filter").unwrap().params[0].choices.len();
    let mut used = 0;
    for ty in 0..types {
        let play = |morph: f32| through(device("auto_filter", SR, &[("type", ty as f32), ("morph", morph)]).as_mut(), &x)[0].clone();
        let does = play(0.0) != play(60.0);
        used += does as usize;
        let mut d = Song::empty().device("auto_filter").unwrap();
        d.set("type", ty as f32);
        assert_eq!(crate::device_modes::idle(&d, "morph").is_none(), does, "type {ty}");
    }
    assert_eq!(used, 2, "Morph and Vowel");
}

/// A filter designed anew holds what it held: thrown between 20 Hz and 20 kHz it never bursts, of
/// any kind, at any rate (#1537). (The filter all devices share, in vendor/soundcraft-dsp.)
#[test]
fn a_filter_thrown_about_never_bursts() {
    use soundcraft_dsp::biquad::{Biquad, FilterType::*};
    for sr in [44_100.0f32, 48_000.0, 192_000.0] {
        for kind in [LowPass, HighPass, BandPass, Notch, Peak, LowShelf, HighShelf, AllPass, LowPass1, HighPass1] {
            for q in [0.5, 0.707, 14.0f32] {
                for every in [1usize, 16, 64, 333, 5_000] {
                    let mut f = Biquad::design(kind, 1_000.0, q, 6.0, sr);
                    let mut most = 0f32;
                    for i in 0..sr as usize {
                        if i % every == 0 {
                            f.set(kind, if i / every % 2 == 0 { 20.0 } else { 20_000.0 }, q, 6.0, sr);
                        }
                        most = most.max(f.process_sample((std::f32::consts::TAU * 220.0 * i as f32 / sr).sin() * 0.5).abs());
                    }
                    assert!(most < 2.5 + 2.0 * q, "{kind:?}, Q {q}, every {every} at {sr}: {most}");
                }
            }
        }
    }
}

/// Designed anew a hair away, time and again, the filter plays on as the one left alone.
#[test]
fn a_filter_moved_a_hair_plays_on() {
    use soundcraft_dsp::biquad::{Biquad, FilterType::*};
    for kind in [LowPass, HighPass, BandPass, Notch, Peak, LowShelf, HighShelf, AllPass] {
        for hz in [40.0f32, 900.0, 15_000.0] {
            let mut still = Biquad::design(kind, hz, 2.0, 6.0, 48_000.0);
            let mut moved = still;
            for i in 0..48_000 {
                if i % 32 == 0 {
                    moved.set(kind, if i % 64 == 0 { hz } else { hz * 1.000_01 }, 2.0, 6.0, 48_000.0);
                }
                let x = (std::f32::consts::TAU * 330.0 * i as f32 / 48_000.0).sin() * 0.5;
                let (a, b) = (still.process_sample(x), moved.process_sample(x));
                assert!((a - b).abs() < 2e-3, "{kind:?} at {hz}: {a} and {b} at {i}");
            }
        }
    }
}

/// How loud what comes after a pause is for how loud it is with nothing before the pause, `kind` on a
/// track set to `set`: a loud second, `pause` seconds of silence, a quiet tenth of one.
fn after_a_pause(kind: &str, set: &[(&str, f32)], pause: f32) -> f32 {
    let sr = SR as usize;
    let from = sr + (pause * SR) as usize;
    let play = |loud: f32| {
        let mut x: Vec<f32> = tone(330.0, from + sr / 5);
        for (i, v) in x.iter_mut().enumerate() {
            *v *= if i < sr { loud } else if i < from { 0.0 } else { 0.03 };
        }
        let y = on_a_track(kind, SR, set, &x, |_| {});
        let wait = device(kind, SR, set).latency();
        rms(&y[(from + wait).min(y.len() - 4_800)..][..4_800])
    };
    play(1.9) / play(0.0).max(1e-9)
}

/// What an effect heard before a long pause has no say in what comes after it: the engine rested it
/// while its follower still stood where the sound had put it, so a quiet part after a loud one and five
/// seconds of nothing began held down, or with the filter open (#1604).
#[test]
fn a_pause_lets_go_of_what_came_before() {
    type Case = (&'static str, &'static [(&'static str, f32)]);
    let cases: [Case; 17] = [
        ("bus_comp", &[("threshold", -30.0), ("ratio", 2.0), ("release", 6.0)]),
        ("bus_comp", &[("threshold", -30.0), ("ratio", 2.0), ("release", 5.0)]),
        ("bus_comp", &[("threshold", -30.0), ("ratio", 2.0), ("release", 0.0)]),
        ("multiband_dyn", &[("mid_thr", -50.0), ("mid_ratio", 20.0), ("low_thr", -50.0), ("low_ratio", 20.0)]),
        ("transient", &[("attack", 100.0), ("sustain", 100.0)]),
        ("transient", &[("attack", -100.0), ("sustain", -100.0)]),
        ("band_shaper", &[("mid_attack", 100.0), ("mid_sustain", 100.0)]),
        ("auto_wah", &[("release", 600.0), ("freq", 100.0)]),
        ("auto_filter", &[("freq", 60.0), ("env", 100.0), ("env_release", 600.0)]),
        ("tube_drive", &[("envelope", 100.0), ("release", 600.0)]),
        ("drum_bus", &[("comp", 1.0), ("transients", 100.0)]),
        ("compressor", &[]),
        ("compressor", &[("threshold", -50.0), ("release", 600.0)]),
        ("expander_gate", &[("threshold", -3.0), ("release", 600.0)]),
        ("maximizer", &[("threshold", -30.0)]),
        ("color_limiter", &[("gain", 24.0)]),
        ("color_limiter", &[("gain", 24.0), ("lookahead", 0.0), ("release", 500.0)]),
    ];
    for (kind, set) in cases {
        let r = after_a_pause(kind, set, 5.0);
        assert!((r - 1.0).abs() < 0.05, "{kind} {set:?}: {r} of its level after the pause");
    }
}

/// A drum hit rings out as Decay says from where it is when that is turned: a loud one was cut dead
/// with a click, as it was older than the new Decay lets a hit last (#1601). Turned up, it rings on.
#[test]
fn a_ringing_hit_is_not_cut_by_a_turned_decay() {
    for id in ["kick_synth", "snare_synth", "hat_synth", "clap_synth", "tom_synth", "cymbal_synth"] {
        let decay = crate::fx::info(id).unwrap().params.iter().find(|p| p.id == "decay").unwrap();
        let mut p = device(id, SR, &[("decay", decay.max)]);
        p.note_on(0, 60, 127);
        // (older than the short Decay lets a hit last)
        through(p.as_mut(), &vec![0.0; 48_000]);
        let was = rms(&through(p.as_mut(), &[0.0; 960])[0]);
        assert!(was > 0.001, "{id}: silent");
        let short = 100f32.clamp(decay.min, decay.max);
        p.set_param("decay", short);
        let y = &through(p.as_mut(), &vec![0.0; 96_000])[0];
        let (soon, later) = (rms(&y[..960]), rms(&y[(short * 48.0) as usize..][..960]));
        assert!(soon > 0.5 * was && later < 0.6 * soon && later > 0.05 * was, "{id}: {was}, then {soon} and {later}");
        assert!(rms(&y[90_000..]) < 1e-6, "{id}: and it ends");
    }
}

/// The Auto Filter's Comb moves without a crackle, swept by its LFO or turned far in one go: its read
/// jumped every 16 samples (#1602).
#[test]
fn a_moving_comb_does_not_crackle() {
    let x = tone(200.0, 96_000);
    let peak = |y: &[f32]| {
        let peak = largest(&y[24_000..]);
        assert!(peak.is_finite(), "broken sound");
        peak
    };
    let set = [("type", 6.0), ("res", 80.0), ("freq", 400.0), ("env", 0.0), ("lfo_rate", 2.0)];
    // turned an octave or two, either way: how sharply it bends just then
    for (from, to) in [(100.0, 400.0), (400.0, 150.0)] {
        let mut p = device("auto_filter", SR, &set);
        p.set_param("lfo_amount", 0.0);
        p.set_param("freq", from);
        let mut y = through(p.as_mut(), &x[..48_030])[0].clone();
        p.set_param("freq", to);
        y.extend(&through(p.as_mut(), &x[48_030..])[0]);
        let sharp = bend(&y[48_000..48_200]) / peak(&y);
        assert!(sharp < 0.08, "{from} to {to} Hz: a bend of {sharp}");
    }
    // swept: what is above 2.5 kHz, where the tone and the slow sweep have next to nothing
    let mut p = device("auto_filter", SR, &set);
    p.set_param("lfo_amount", 50.0);
    let y = &through(p.as_mut(), &x)[0];
    let high = || soundcraft_dsp::biquad::Biquad::design(soundcraft_dsp::biquad::FilterType::HighPass, 2_500.0, 0.707, 0.0, SR);
    let (mut f, mut g) = (high(), high());
    let grit = peak(&y.iter().map(|v| g.process_sample(f.process_sample(*v))).collect::<Vec<_>>()) / peak(y);
    assert!(grit < 0.002, "swept: {grit} of it is crackle");
}

/// A fast sweep of the Auto Filter's Morph type and of the Auto Wah is smooth: their tuning stood still
/// for 16 samples at a time (#1700).
#[test]
fn a_swept_morph_and_wah_are_not_stepped() {
    let sets: [(&str, &[(&str, f32)]); 2] = [
        ("auto_filter", &[("type", 4.0), ("res", 90.0), ("freq", 400.0), ("env", 0.0), ("lfo_amount", 50.0), ("lfo_rate", 20.0)]),
        ("auto_wah", &[("freq", 100.0), ("range", 5.0), ("sens", 60.0), ("attack", 20.0), ("release", 20.0), ("mix", 100.0), ("mode", 1.0), ("res", 90.0)]),
    ];
    for (kind, set) in sets {
        // (a low tone, coming and going 10 times a second)
        let x: Vec<f32> = tone(110.0, 96_000).iter().enumerate().map(|(i, v)| v * (0.5 - 0.5 * (i as f32 * TAU * 10.0 / SR).cos())).collect();
        let y = &through(device(kind, SR, set).as_mut(), &x)[0][24_000..];
        // (the steps came 3,000 times a second)
        let steps = part_at(y, 3_000.0 + 110.0, SR).max(part_at(y, 3_000.0 - 110.0, SR)) / rms(y);
        assert!(steps < 2.5e-5, "{kind}: {steps}");
    }
}

/// Tempo Echo's Repitch reaches a long time, so Freeze stands still on it: it stopped some samples
/// short, and each pass of the frozen sound lost highs (#1605). At twice the sample rate it glides there
/// in the same time (#1706).
#[test]
fn a_repitched_echo_reaches_a_long_time() {
    let mut p = device("tempo_echo", SR, &[("sync", 0.0), ("link", 1.0), ("time_l", 500.0), ("mod", 100.0), ("feedback", 50.0), ("mix", 100.0), ("lp", 20_000.0), ("hp", 20.0), ("transition", 0.0)]);
    through(p.as_mut(), &tone(5_000.0, 48_000));
    p.set_param("time_l", 2_000.0);
    through(p.as_mut(), &tone(5_000.0, 192_000));
    p.set_param("freeze", 1.0);
    through(p.as_mut(), &vec![0.0; 9_600]);
    let first = rms(&through(p.as_mut(), &vec![0.0; 96_000])[0]);
    through(p.as_mut(), &vec![0.0; 96_000 * 30]);
    let last = rms(&through(p.as_mut(), &vec![0.0; 96_000])[0]);
    assert!(first > 0.05 && (last / first - 1.0).abs() < 0.01, "{first}, 30 passes on {last}");
    // the pitch while it glides, a tenth of a second in
    let glide = |sr: f32| {
        let n = |secs: f32| (secs * sr) as usize;
        let x = crate::dsp_common::test_util::sine(1_000.0, sr, n(1.3));
        let mut p = device("tempo_echo", sr, &[("sync", 0.0), ("link", 1.0), ("time_l", 200.0), ("feedback", 0.0), ("mix", 100.0), ("transition", 0.0)]);
        through(p.as_mut(), &x[..n(1.0)]);
        p.set_param("time_l", 240.0);
        let y = &through(p.as_mut(), &x[n(1.0)..])[0][n(0.05)..n(0.1)];
        y.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
    };
    let (a, b) = (glide(48_000.0), glide(96_000.0));
    assert!(a < 48 && a.abs_diff(b) <= 1, "{a} cycles in 50 ms, and {b} at 96 kHz");
}

/// Vinyl's clicks and Spectral Blur's wash last as long at every sample rate (#1706).
#[test]
fn clicks_and_blur_last_as_long_at_every_rate() {
    // (on a steady level, of which the wear makes nothing: what is added is a click)
    let rise = |sr: f32| {
        let mut p = device("vinyl", sr, &[("tracing", 0.0), ("pinch", 0.0), ("crackle", 10.0), ("crackle_vol", 0.0), ("mix", 100.0)]);
        let y = through(p.as_mut(), &vec![0.5; sr as usize * 4])[0][sr as usize..].iter().map(|v| (v - 0.5).abs()).collect::<Vec<_>>();
        let on = (64..y.len() - 2_000).find(|&i| y[i] > 0.02 && y[i - 64..i].iter().all(|v| *v < 1e-4)).expect("a click alone");
        let top = (on..on + 200).max_by(|&a, &b| y[a].total_cmp(&y[b])).unwrap();
        (top - on) as f32 / sr
    };
    let (a, b) = (rise(48_000.0), rise(96_000.0));
    assert!((a - b).abs() < 1.1 / 48_000.0, "a click comes up in {a} s, at 96 kHz in {b} s");
    let left = |sr: f32| {
        let mut x = crate::dsp_common::test_util::sine(1_000.0, sr, sr as usize * 2);
        x[sr as usize..].fill(0.0);
        let y = through(device("spectral_blur", sr, &[("amount", 50.0), ("low", 20.0), ("high", 20_000.0), ("mix", 100.0)]).as_mut(), &x);
        let at = |s: f32| (s * sr) as usize;
        rms(&y[0][at(1.3)..at(1.4)]) / rms(&y[0][at(0.8)..at(0.95)])
    };
    let (a, b) = (left(48_000.0), left(96_000.0));
    assert!((0.6..1.7).contains(&(a / b)), "{a} of it is left, at 96 kHz {b}");
}

/// Spectral Blur's range opened again plays what comes in now, not what was there when it closed
/// (#1696).
#[test]
fn a_reopened_blur_has_forgotten_the_old_sound() {
    let play = |loud: f32| {
        let mut p = device("spectral_blur", SR, &[("amount", 100.0), ("low", 20.0), ("high", 20_000.0), ("residual", 0.0), ("mix", 100.0)]);
        through(p.as_mut(), &tone(100.0, 96_000).iter().map(|v| v * loud).collect::<Vec<_>>());
        p.set_param("low", 500.0);
        through(p.as_mut(), &vec![0.0; 480_000]);
        p.set_param("low", 20.0);
        rms(&through(p.as_mut(), &vec![0.0; 24_000])[0])
    };
    let (none, loud) = (play(0.0), play(1.0));
    assert!(loud < none + 0.002, "{loud} of the old sound");
}

/// Pump comes down at each step without a tick, and is as low as Depth says 2 ms later (#1697).
#[test]
fn pump_comes_down_without_a_tick() {
    let mut p = device("pump", SR, &[("rate", 8.0), ("depth", 80.0)]);
    let mut y = vec![];
    for k in 0..1_500 {
        p.set_transport(&Transport { playing: true, tempo: 120.0, numerator: 4, denominator: 4, quarters: k as f64 * 64.0 / 24_000.0, ..Default::default() });
        y.extend_from_slice(&through(p.as_mut(), &[1.0; 64])[0]);
    }
    let (low, high) = y.iter().fold((9f32, 0f32), |(l, h), v| (l.min(*v), h.max(*v)));
    assert!(low < 0.25 && high > 0.99, "from {high} to {low}");
    let most = largest(y.windows(2).map(|w| w[1] - w[0]));
    assert!(most < 0.02, "a step of {most}");
    // (down within 2.5 ms of where it turns)
    let top = y.windows(2).position(|w| w[1] < w[0] - 1e-3).unwrap();
    assert!(y[top + 120] < 0.3, "{} after 2.5 ms", y[top + 120]);
}

/// Stutter Repeat pitched down reads between the samples of its slice: each played twice or more, which
/// added harsh highs (#1698). Unpitched it is the slice itself.
#[test]
fn a_stutter_pitched_down_is_clean() {
    let play = |pitch: f32| {
        let mut p = device("beat_repeat", SR, &[("interval", 5.0), ("grid", 3.0), ("gate", 8.0), ("chance", 100.0), ("pitch", pitch), ("mode", 1.0)]);
        let x = tone(1_000.0, 72_000);
        let mut y = vec![];
        for (k, part) in x.chunks(64).enumerate() {
            p.set_transport(&Transport { playing: true, tempo: 120.0, numerator: 4, denominator: 4, quarters: k as f64 * 64.0 / 24_000.0, ..Default::default() });
            y.extend_from_slice(&through(p.as_mut(), part)[0]);
        }
        y[30_000..46_000].to_vec()
    };
    // (an octave down 500 Hz; doubled samples mirror it at 24 kHz - 500, two octaves' at 12 kHz - 250)
    for (pitch, hz, mirror) in [(-12.0, 500.0, 23_500.0), (-24.0, 250.0, 11_750.0)] {
        let y = play(pitch);
        let (tone, harsh) = (part_at(&y, hz, SR), part_at(&y, mirror, SR));
        assert!(tone > 0.45 && harsh < 0.002, "{pitch}: {harsh} beside {tone}");
    }
    let y = play(0.0);
    assert!(y.iter().zip(&tone(1_000.0, 72_000)[30_000..]).all(|(a, b)| (a - b).abs() < 1e-3), "unpitched, the slice as it was");
}

/// A partial goes out little by little as the pitch takes it to the top of the band, on Mallet Physics
/// (#1701) and the Duo Synth's Harmonic engine (#1707): it went at once, a tick each time.
#[test]
fn a_partial_fades_at_the_top_of_the_band() {
    // (`semis` up on key `note` with the wheel, which goes two)
    let play = |kind: &str, set: &[(&str, f32)], note: u8, semis: f32| {
        let mut p = device(kind, SR, set);
        let w = ((semis / 2.0 * 8_192.0) as i32 + 8_192).clamp(0, 16_383);
        p.midi(0, [0xE0, (w & 127) as u8, (w >> 7) as u8]);
        through(p.as_mut(), &[0.0; 64]);
        p.note_on(0, note, 127);
        through(p.as_mut(), &[0.0; 9_600])[0][1_200..].to_vec()
    };
    let hz = |note: u8, semis: f32| 440.0 * 2f32.powf((note as f32 + semis - 69.0) / 12.0);
    // the mallet's fourth partial, 17.6 times the note, of wood
    let mallet = |at: f32| {
        let semis = 12.0 * (at * SR / 17.6 / hz(86, 0.0)).log2();
        part_at(&play("mallet_synth", &[("material", 0.0), ("brightness", 100.0), ("hardness", 0.0), ("decay", 8_000.0)], 86, semis), 17.6 * hz(86, semis), SR)
    };
    let (full, near, over) = (mallet(0.39), mallet(0.448), mallet(0.452));
    assert!(full > 0.01 && near < 0.1 * full && over < 0.01 * full, "{full}, then {near} and {over}");
    // the Duo's eighth: the others get louder as it goes
    let duo = |at: f32| {
        let semis = 12.0 * (at * SR / 8.0 / hz(100, 0.0)).log2();
        part_at(&play("duo_synth", &[("a_type", 3.0), ("a_shape", 100.0), ("b_level", 0.0), ("cutoff", 18_000.0), ("res", 0.0), ("f_env", 0.0), ("m1_amt", 0.0), ("m2_amt", 0.0)], 100, semis), hz(100, semis), SR)
    };
    let (under, over) = (duo(0.4495), duo(0.4505));
    assert!(under > 0.01 && (under / over - 1.0).abs() < 0.02, "its first partial {under}, then {over}");
}

/// A reset lets the sustain pedal up and forgets what it held and what waits, on every instrument
/// (#1704).
#[test]
fn a_reset_lets_the_pedal_up() {
    // (External Instrument sends its notes out of the computer, and has no sound of its own)
    for info in crate::fx::instruments().into_iter().filter(|i| i.id != "ext_inst") {
        // (keys that sound: a drum machine plays nothing on the middle ones, and near-silence was compared
        // with near-silence - #1830)
        let keys = crate::bench::profile_notes(info.id);
        let play = |pedal: bool, waiting: bool| {
            let mut p = crate::fx::create(info.id).unwrap_or_else(|| panic!("no {}", info.id));
            p.prepare(SR, 512, 2);
            p.set_param("sustain", 100.0);
            p.set_param("release", 20.0);
            p.set_param("target_zone", 0.0);
            p.set_param("loop", 1.0);
            for key in &keys[..if info.id == "drum_kit" { 3 } else { 1 }] {
                p.set_param("target_pad", *key as f32);
                p.set_sample(sample(tone(220.0, 48_000)));
            }
            let sounds = |y: &[f32]| assert!(rms(y) > 1e-3, "{} plays: {}", info.id, rms(y));
            if pedal {
                p.midi(0, [0xB0, 64, 127]);
                p.note_on(0, keys[0], 100);
                sounds(&through(p.as_mut(), &[0.0; 4_800])[0]);
                p.note_off(0, keys[0]);
                through(p.as_mut(), &[0.0; 64]);
            }
            if waiting {
                p.note_on(0, keys[2], 100);
            }
            p.reset();
            let after = through(p.as_mut(), &[0.0; 2_560])[0].clone();
            p.note_on(0, keys[1], 100);
            sounds(&through(p.as_mut(), &[0.0; 4_800])[0]);
            p.note_off(0, keys[1]);
            through(p.as_mut(), &vec![0.0; 24_000]);
            vec![rms(&after), rms(&through(p.as_mut(), &vec![0.0; 24_000])[0])]
        };
        let (fresh, pedalled, waiting) = (play(false, false), play(true, false), play(false, true));
        for (f, what, got) in [(&fresh, "the pedal down", &pedalled), (&fresh, "a note waiting", &waiting)] {
            assert!(f.iter().zip(got).all(|(a, b)| *b < *a * 1.2 + 1e-4), "{}, reset with {what}: {got:?}, not {f:?}", info.id);
        }
    }
}

/// Grains at Position 100 % play the end of the sample: they played its start (#1705).
#[test]
fn grains_at_the_end_play_the_end() {
    // (the first half 220 Hz, the second 880)
    let x: Vec<f32> = tone(220.0, 48_000).iter().zip(tone(880.0, 48_000)).enumerate().map(|(i, (a, b))| if i < 24_000 { *a } else { b }).collect();
    for kind in ["grain_player", "grain_cloud", "grain_stream", "grain_studio"] {
        for (position, end) in [(0.0, false), (80.0, true), (100.0, true)] {
            let mut p = device(kind, SR, &[("position", position), ("scan", 0.0), ("spray", 0.0), ("size", 60.0)].iter().copied().filter(|(id, _)| crate::fx::info(kind).unwrap().params.iter().any(|p| p.id == *id)).collect::<Vec<_>>());
            for (id, v) in [("reverse", 0.0), ("octaves", 0.0), ("pitch_spray", 0.0), ("variation", 0.0), ("release", 2_000.0)] {
                p.set_param(id, v);
            }
            p.set_sample(sample(x.clone()));
            p.note_on(0, 60, 100);
            let y = &through(p.as_mut(), &[0.0; 24_000])[0][4_800..];
            let (low, high) = (part_at(y, 220.0, SR), part_at(y, 880.0, SR));
            assert!(if end { high > 4.0 * low } else { low > 4.0 * high }, "{kind} at {position} %: {low} of the start, {high} of the end");
        }
    }
}

/// Stopped and begun again, the Saturating Limiter begins afresh: its Color filters kept what was in them,
/// heard as a thump at the start (#1801).
#[test]
fn the_limiters_color_begins_afresh() {
    for color in [-100.0, 100.0] {
        let mut p = device("color_limiter", SR, &[("color", color), ("gain", 12.0)]);
        // (low and high, and stopped where neither is at nothing)
        let mut io = vec![(0..4_801).map(|i| 0.5 + 0.3 * (i as f32 * 0.01).sin() + 0.2 * (i as f32 * 1.9).sin()).collect::<Vec<f32>>(); 2];
        p.process(&mut io, 4_801);
        assert!(largest(&io[0]) > 0.3);
        p.reset();
        let mut io = vec![vec![0.0f32; 4_800]; 2];
        p.process(&mut io, 4_800);
        assert_eq!((largest(&io[0]), largest(&io[1])), (0.0, 0.0), "Color {color}");
    }
}
