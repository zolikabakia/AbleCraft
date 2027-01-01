//! Every control of every built-in effect and instrument does something: each one is moved on
//! its own, from the default settings and from settings with every other control moved too
//! (so a control that only matters in some mode - a synced rate, a filter's second stage - gets
//! its chance), and the sound must change in at least one of the two. A control that changes
//! nothing either way is a control the person turns in vain.

use soundcraft_dsp::{SampleSource, Transport};
use std::sync::Arc;

const SR: f32 = 48000.0;
const FRAMES: usize = 144_000;
const BLOCK: usize = 256;

/// A click, a tone with a slow sweep and some noise, different on each side: loud for a second,
/// silent for half a second (gates close, echoes and tails are heard alone), loud again, then
/// fading (so dynamics and envelope followers have something to follow).
fn input() -> [Vec<f32>; 2] {
    let mut rng = crate::dsp_common::Rng(0x2468_ace1);
    let mut out = [vec![0.0f32; FRAMES], vec![0.0f32; FRAMES]];
    for i in 0..FRAMES {
        let noise = (rng.next() - 0.5) * 0.15;
        let t = i as f32 / SR;
        let env = match t {
            t if t < 1.0 => 0.9,
            t if t < 1.5 => 0.0,
            t if t < 2.5 => 0.6 * (1.0 + (std::f32::consts::TAU * 2.0 * t).sin()) * 0.5 + 0.2,
            t => (3.0 - t).max(0.0) * 0.4,
        };
        let tone = (std::f32::consts::TAU * 220.0 * t).sin() * 0.35 + (std::f32::consts::TAU * (110.0 + 3000.0 * t) * t).sin() * 0.2;
        let click = if i % 6000 == 0 && env > 0.0 { 0.8 } else { 0.0 };
        out[0][i] = (tone + noise) * env + click;
        out[1][i] = (tone * 0.6 - noise) * env + click;
    }
    out
}

/// A one-second sample for the devices that play one (sampler, granular, one-shot).
fn sample() -> Arc<dyn SampleSource> {
    let ch: Vec<f32> = (0..48_000).map(|i| {
        let t = i as f32 / 48_000.0;
        ((std::f32::consts::TAU * 220.0 * t).sin() * 0.5 + (std::f32::consts::TAU * 3.0 * t).sin() * 0.3) * (1.0 - t * 0.5)
    }).collect();
    Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![ch.clone(), ch] })
}

/// Plays `kind` with `set` applied: effects get the input, instruments a chord held for half.
fn render(kind: &str, set: &[(usize, f32)]) -> Option<Vec<f32>> {
    let mut p = crate::fx::create(kind)?;
    let info = p.info();
    p.prepare(SR, BLOCK, 2);
    p.set_sample(Some(sample()));
    for &(k, v) in set {
        p.set_param(info.params[k].id, v);
    }
    let inp = input();
    let mut out = Vec::with_capacity(FRAMES * 2);
    let mut pos = 0;
    let mut released = false;
    // a chord and the drum keys (36 kick, 38 snare, 42/46 hats, 45 tom, 49 crash)
    let notes = [36, 38, 42, 45, 46, 48, 49, 55, 60, 64];
    while pos < FRAMES {
        let n = BLOCK.min(FRAMES - pos);
        let t = Transport { playing: true, tempo: 120.0, numerator: 4, denominator: 4, samples: pos as i64, seconds: pos as f64 / SR as f64, quarters: pos as f64 / SR as f64 * 2.0, ..Default::default() };
        p.set_transport(&t);
        if info.is_instrument {
            if pos == 0 {
                for n in notes {
                    p.note_on(0, n, 100);
                }
            }
            if pos >= FRAMES / 2 && !released {
                released = true;
                for n in notes {
                    p.note_off(0, n);
                }
            }
        }
        let mut io: Vec<Vec<f32>> = (0..2).map(|c| if info.is_instrument { vec![0.0; n] } else { inp[c][pos..pos + n].to_vec() }).collect();
        p.process(&mut io, n);
        for i in 0..n {
            out.push(io[0][i]);
            out.push(io[1][i]);
        }
        pos += n;
    }
    Some(out)
}

/// A value for control `k` far from `from`: the other end of its range, or another choice.
fn moved_value(pi: &soundcraft_dsp::ParamInfo, from: f32) -> f32 {
    if !pi.choices.is_empty() {
        let n = pi.choices.len() as f32;
        return if from.round() + 1.0 < n { from.round() + 1.0 } else { 0.0 };
    }
    let mid = (pi.min + pi.max) * 0.5;
    if from > mid { pi.min + (pi.max - pi.min) * 0.1 } else { pi.max - (pi.max - pi.min) * 0.1 }
}

fn differs(a: &[f32], b: &[f32]) -> bool {
    let peak = a.iter().chain(b).fold(0f32, |m, x| m.max(x.abs())).max(1e-9);
    a.iter().zip(b).any(|(x, y)| (x - y).abs() > peak * 1e-4)
}

/// Controls that change nothing in sound by design, or that this test can't reach: they act on
/// things it doesn't feed (hardware, the screen, a surround Set, a recording in progress, a
/// change made while playing), or only in a situation a fixed test signal doesn't make.
fn not_for_sound(kind: &str, id: &str) -> bool {
    matches!(
        (kind, id),
        // the Surround Panner places a track in a surround Set (the engine reads it there)
        ("surround_panner", _)
        // the Looper acts on what it recorded: a pass that records first is its own test
        | ("looper", _)
        // Cycle Blend's sources are its own sample slots, not a dropped sample
        | ("cycle_blend", "cycles" | "blend")
        // how the echo moves to a new time: only when the time changes while it plays
        | ("tempo_echo", "transition")
        // with a file loaded, Decay shapes only the made room (the panel dims it then)
        | ("convolution", "decay")
        // the expander's ratio only acts a few dB under the threshold, which the test's
        // jumps between loud and silent pass in an instant
        | ("expander_gate", "ratio")
        // Decay acts between the attack and Sustain: the test's held chord is at 100 %
        // Sustain or still in a long attack in each of its starting points
        | ("sampler" | "multi_sampler", "decay")
        // Grain Studio: Decay is moot at 100 % Sustain (and in long attacks); Envelope 2 and the
        // LFO's restart act only once a control takes them in the modulation row (the panel dims
        // them till then; the modulation test in src/grain.rs plays them)
        | ("grain_studio", "d1" | "d2" | "s2" | "lfo_restart")
        // Grain Stream's Restart starts each voice's LFO from zero; the test's notes start at
        // zero, where the shared LFO is too (the test in src/grain.rs starts a note later)
        | ("grain_stream", "lfo_restart")
        // analysers and helpers show, they don't change the sound
        | ("spectrum", _) | ("tuner", "reference")
        // hardware routing and latency
        | ("ext_fx" | "ext_inst", _)
        // the macros of an empty rack or kit move nothing until mapped
        | ("rack", _) | ("drum_kit", _)
        // the sampler's key and velocity zone limits: the test plays inside every zone
        | ("sampler", "lo_key" | "hi_key" | "lo_vel" | "hi_vel")
    )
}

/// Every control of every effect and instrument (none set aside without a reason in
/// `not_for_sound`) changes the sound from the defaults or from moved settings.
#[test]
fn every_control_changes_the_sound() {
    let mut inert = Vec::new();
    let mut skipped = Vec::new();
    for info in crate::fx::all_devices() {
        let kind = info.id;
        if crate::fx::is_midi_fx(kind) || crate::fx::is_modulator(kind) {
            continue;
        }
        // devices that use chance sound different every time: compare against themselves first
        // (one that doesn't render, or not the same twice, is set aside by name only: one that
        // turned unrepeatable dropped out with all its controls unchecked - #398)
        let (Some(base), Some(again)) = (render(kind, &[]), render(kind, &[])) else {
            skipped.push(format!("{kind}: doesn't render"));
            continue;
        };
        if differs(&base, &again) {
            if !UNREPEATABLE.contains(&kind) {
                skipped.push(format!("{kind}: sounds different each time"));
            }
            continue;
        }
        // starting points: the defaults, every knob moved, and each of those with one switch or
        // choice changed (a control that only matters with a switch on, in one mode, or with
        // another knob turned up, gets its chance)
        let switch = |pi: &soundcraft_dsp::ParamInfo| !pi.choices.is_empty() || pi.unit == soundcraft_dsp::Unit::Toggle;
        let defaults: Vec<(usize, f32)> = info.params.iter().enumerate().map(|(k, pi)| (k, pi.default)).collect();
        let knobs: Vec<(usize, f32)> = info.params.iter().enumerate().map(|(k, pi)| {
            let frac = [0.3f32, 0.7, 0.55, 0.15, 0.85][k % 5];
            (k, if switch(pi) { pi.default } else { pi.min + (pi.max - pi.min) * frac })
        }).collect();
        // each switch the other way, and each choice's other values (up to six of them), one at
        // a time - flipping them all at once would also switch Freeze on and silence the rest
        let mut alternatives: Vec<(usize, f32)> = vec![];
        for (k, pi) in info.params.iter().enumerate() {
            if !pi.choices.is_empty() {
                let n = pi.choices.len();
                let step = n.div_ceil(6).max(1);
                alternatives.extend((0..n).step_by(step).map(|c| c as f32).filter(|c| (c - pi.default).abs() > 0.5).map(|c| (k, c)));
            } else if pi.unit == soundcraft_dsp::Unit::Toggle {
                alternatives.push((k, if pi.default >= 0.5 { 0.0 } else { 1.0 }));
            }
        }
        let mut sets = vec![defaults.clone(), knobs.clone()];
        for &(k, v) in &alternatives {
            for base in [&defaults, &knobs] {
                let mut set = base.clone();
                set[k].1 = v;
                sets.push(set);
            }
        }
        // (each setting set, and what it renders)
        type Start = (Vec<(usize, f32)>, Vec<f32>);
        let starts: Vec<Start> = sets.into_iter().filter_map(|set| render(kind, &set).map(|out| (set, out))).collect();
        for (k, pi) in info.params.iter().enumerate() {
            // (Grain Studio's modulation amounts have their own test, in src/grain.rs)
            if not_for_sound(kind, pi.id) || (kind == "grain_studio" && pi.id.starts_with("m_")) {
                continue;
            }
            let works = starts.iter().any(|(set, out)| {
                let mut set = set.clone();
                set[k].1 = moved_value(pi, set[k].1);
                render(kind, &set).is_some_and(|o| differs(out, &o))
            });
            if !works {
                inert.push(format!("{} ({kind}): {} ({})", info.name, pi.name, pi.id));
            }
        }
    }
    assert!(inert.is_empty(), "controls that change nothing:\n{}", inert.join("\n"));
    assert!(skipped.is_empty(), "devices not checked (name one that uses chance in UNREPEATABLE):\n{}", skipped.join("\n"));
}

/// Devices that use chance, so sound different each time they play: their controls can't be
/// checked by comparing renders.
const UNREPEATABLE: &[&str] = &[];


/// Decay shapes the samplers' sound between the attack and Sustain (the sweep can't reach it).
#[test]
fn the_samplers_decay_shapes_the_sound() {
    for kind in ["sampler", "multi_sampler"] {
        let info = crate::fx::create(kind).unwrap().info();
        let at = |id: &str| info.params.iter().position(|p| p.id == id).unwrap();
        let set = |decay: f32| vec![(at("attack"), 1.0), (at("sustain"), 30.0), (at("decay"), decay)];
        let short = render(kind, &set(50.0)).unwrap();
        let long = render(kind, &set(3000.0)).unwrap();
        assert!(differs(&short, &long), "{kind}: Decay changes nothing");
    }
}

/// No filter of any effect or instrument bursts out when its frequency is thrown from one end to the
/// other and back, fast or slowly, with everything that resonates turned up, in whatever mode: at most a
/// few times as loud as it is resting at either end (#1537).
#[test]
fn no_filter_bursts_when_it_is_thrown() {
    let mut runs = vec![];
    for info in crate::fx::all_devices() {
        if crate::fx::is_midi_fx(info.id) || crate::fx::is_modulator(info.id) || info.id == "ext_fx" || info.id == "ext_inst" {
            continue;
        }
        // (a filter's frequency, not a rate)
        let hz: Vec<usize> = info.params.iter().enumerate().filter(|(_, p)| matches!(p.unit, soundcraft_dsp::Unit::Hz) && p.max >= 1_000.0).map(|(k, _)| k).collect();
        if hz.is_empty() {
            continue;
        }
        let modes: Vec<(usize, usize)> = std::iter::once((usize::MAX, 0)).chain(info.params.iter().enumerate().flat_map(|(k, p)| (0..p.choices.len().min(12)).map(move |c| (k, c)))).collect();
        for &k in &hz {
            for &mode in &modes {
                for res in [false, true] {
                    runs.push((info.id, k, mode, res));
                }
            }
        }
    }
    assert!(runs.len() > 200, "{}", runs.len());
    let bad: Vec<String> = crate::par::map(&runs, |&(kind, k, (mk, mc), res)| {
        let info = crate::fx::info(kind).unwrap();
        let pi = &info.params[k];
        let peak = |throw: Option<usize>, rest: f32| -> f32 {
            let Some(mut p) = crate::fx::create(kind) else { return 0.0 };
            p.prepare(SR, 64, 2);
            p.set_sample(Some(sample()));
            if mk < info.params.len() {
                p.set_param(info.params[mk].id, mc as f32);
            }
            if res {
                for r in info.params.iter().filter(|r| r.id.contains("res") && !r.id.contains("preset") || r.id == "q" || r.id.ends_with("_q")) {
                    p.set_param(r.id, r.max);
                }
            }
            p.set_param(pi.id, rest);
            let mut most = 0f32;
            for b in 0..300usize {
                if let Some(every) = throw {
                    p.set_param(pi.id, if (b / every) % 2 == 0 { pi.min } else { pi.max });
                }
                let pos = b * 64;
                p.set_transport(&Transport { playing: true, tempo: 120.0, numerator: 4, denominator: 4, samples: pos as i64, seconds: pos as f64 / SR as f64, quarters: pos as f64 / SR as f64 * 2.0, ..Default::default() });
                if info.is_instrument && b == 0 {
                    for n in [36, 48, 60, 64] {
                        p.note_on(0, n, 100);
                    }
                }
                let mut io: Vec<Vec<f32>> = vec![(0..64).map(|i| if info.is_instrument { 0.0 } else { (std::f32::consts::TAU * 220.0 * (pos + i) as f32 / SR).sin() * 0.5 }).collect(); 2];
                p.process(&mut io, 64);
                most = most.max(crate::dsp_common::test_util::largest(io.iter().flatten()));
            }
            most
        };
        let still = [pi.min, pi.max, (pi.min.max(1.0) * pi.max).sqrt(), 220.0f32.clamp(pi.min, pi.max)].map(|f| peak(None, f)).into_iter().fold(0f32, f32::max);
        [1usize, 5, 19]
            .into_iter()
            .filter_map(|every| {
                let most = peak(Some(every), pi.min);
                // (a filter broken at rest has no level to go by, and passed whatever it gave - #1709)
                (!still.is_finite() || most > still * 4.0 + 1.0).then(|| format!("{kind} {} ({} {mc}, resonance {res}), thrown every {every}: {most:.1}, resting {still:.2}", pi.id, info.params.get(mk).map_or("-", |p| p.id)))
            })
            .collect::<Vec<_>>()
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(bad.is_empty(), "{} of {}: {:#?}", bad.len(), runs.len() * 3, &bad[..bad.len().min(60)]);
}
