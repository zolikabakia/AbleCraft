//! Controls that do nothing in a device's current mode: a free delay time while the device is
//! synced to the tempo, a filter line that is switched off, the Chorus's Vibrato controls in
//! another mode. Their device panels draw them dimmed, and the Info View says why, so no knob
//! is turned in vain without a word.

use crate::model::Device;

/// Why control `id` of `d` changes nothing right now (`None` when it does).
pub fn idle(d: &Device, id: &str) -> Option<&'static str> {
    let v = |k: &str| d.get(k).unwrap_or(0.0);
    let on = |k: &str| v(k) >= 0.5;
    let is = |k: &str, c: f32| (v(k) - c).abs() < 0.5;
    match d.kind.as_str() {
        "tempo_echo" => match id {
            "time_r" | "sync_r" if on("link") => Some("Link is on: the right side follows the left."),
            "time_l" | "time_r" if on("sync") => Some("Sync is on: the times come from Time L and Time R, in beats."),
            "sync_l" | "sync_r" if !on("sync") => Some("Sync is off: the times come from Time L ms and Time R ms."),
            _ => None,
        },
        "grain_delay" => match id {
            "time" if on("sync") => Some("Sync is on: the delay comes from Sync Rate."),
            "sync_rate" if !on("sync") => Some("Sync is off: the delay comes from Delay Time."),
            _ => None,
        },
        "filter_delay" => {
            let (line, rest) = id.split_at(2.min(id.len()));
            if !matches!(line, "l_" | "m_" | "r_") || rest == "on" {
                return None;
            }
            let k = |s: &str| format!("{line}{s}");
            if !on(&k("on")) {
                Some("This line is switched off.")
            } else if rest == "time" && on(&k("sync")) {
                Some("Sync is on: this line's time comes from its Sixteenths.")
            } else if rest == "steps" && !on(&k("sync")) {
                Some("Sync is off: this line's time comes from its Time.")
            } else {
                None
            }
        }
        // Offset and Shape belong to the Vibrato mode
        "chorus" if matches!(id, "offset" | "shape") && !is("mode", 2.0) => Some("Only in the Vibrato mode."),
        "compressor" => match id {
            "sc_hpf_freq" if !on("sc_hpf_on") => Some("SC HPF is off."),
            "ratio" if on("limiter") => Some("Limit is on: nothing gets past the threshold."),
            "expand" if on("limiter") => Some("Limit is on: loud parts are held, quiet ones left alone."),
            "knee" if on("expand") && !on("limiter") => Some("Expand has no knee."),
            _ => None,
        },
        "stereo_utility" if id == "bass_freq" && !on("bass_mono") => Some("Bass Mono is off."),
        // ---- MIDI effects
        "midi_echo" => match id {
            "rate" if !on("sync") => Some("Sync is off: the time comes from Time (ms)."),
            "time_ms" if on("sync") => Some("Sync is on: the time comes from Time, in beats."),
            _ => None,
        },
        "midi_length" => match id {
            "rate" if !on("sync") => Some("Sync is off: the length comes from Length."),
            "length" if on("sync") => Some("Sync is on: the length comes from Sync Length."),
            _ => None,
        },
        "midi_scale" if matches!(id, "root" | "scale") && !on("own") => Some("Own Scale is off: the Set's scale is used."),
        // (modes: 2 is Gate, 3 Fixed)
        "midi_velocity" => match id {
            "fixed" if !is("mode", 3.0) => Some("Only in the Fixed mode."),
            "lo" | "hi" | "in_lo" | "in_hi" | "drive" if is("mode", 3.0) => Some("The Fixed mode plays every note at one velocity."),
            _ => None,
        },
        "auto_filter" => match id {
            // (the filter types: 4 is Morph, 9 Vowel, where it picks the vowel - #1560)
            "morph" if !is("type", 4.0) && !is("type", 9.0) => Some("Only with the Morph and Vowel filter types."),
            "lfo_rate" if on("lfo_sync") => Some("LFO Sync is on: the rate comes from Sync Rate."),
            "lfo_sync_rate" if !on("lfo_sync") => Some("LFO Sync is off: the rate comes from LFO Rate."),
            "env_release" if v("env").abs() < 0.01 => Some("Env Amount is 0: the envelope moves nothing."),
            "lfo_shape" | "lfo_rate" | "lfo_sync" | "lfo_sync_rate" | "phase" if v("lfo_amount") < 0.01 => Some("LFO Amount is 0: the LFO moves nothing."),
            _ => None,
        },
        "mod_lfo" => match id {
            // (shapes: 5 Random and 7 Noise jump between values Width can't bend)
            "width" if is("shape", 5.0) || is("shape", 7.0) => Some("Random and Noise have no turn for Width to move."),
            "rate" if on("sync") => Some("Sync is on: the rate comes from Sync Rate."),
            "sync_rate" if !on("sync") => Some("Sync is off: the rate comes from Rate."),
            _ => None,
        },
        "auto_pan" => {
            // (sources: 1 is Envelope; triggers: 3 is Envelope, 4 is Manual)
            let envelope = is("source", 1.0) || is("trigger", 3.0);
            match id {
                "threshold" | "attack" | "release" if !envelope => Some("Only with the Envelope source or the Envelope trigger."),
                "retrigger" if !is("trigger", 4.0) => Some("Only with the Manual trigger."),
                "rate" | "waveform" | "link_tempo" if is("source", 1.0) => Some("The Envelope source moves the pan, not the LFO."),
                _ => None,
            }
        }
        "grain_studio" => {
            // Envelope 2 and the LFO move only what takes them in the modulation row
            let used = |src: &str| crate::grain::STUDIO_TARGETS.iter().any(|(t, _)| v(&crate::grain::mod_id(t, src)).abs() > 0.01);
            match id {
                "a2" | "d2" | "s2" | "r2" if !used("env2") => Some("Envelope 2 moves nothing until a control takes some of it (pick a control, then set Env2 in the row above the knobs)."),
                "lfo_freq" | "lfo_amt" | "lfo_shape" | "lfo_sync" | "lfo_rate" | "lfo_restart" if !used("lfo") => Some("The LFO moves nothing until a control takes some of it (pick a control, then set LFO in the row above the knobs)."),
                "lfo_freq" if on("lfo_sync") => Some("LFO Sync is on: the rate comes from the synced rate."),
                "lfo_rate" if !on("lfo_sync") => Some("LFO Sync is off: the rate comes from LFO Freq."),
                "d1" if v("s1") >= 99.9 => Some("Sustain is at 100 %: the level never falls, so Decay has nothing to do."),
                "flt_type" | "res" if !on("filter") => Some("The filter is off."),
                "glide" if !on("mono") => Some("Glide works in Mono."),
                _ => None,
            }
        }
        "grain_stream" => {
            let lfo_used = v("pos_lfo") > 0.01 || v("rate_lfo") > 0.01 || (v("am") > 0.01 && !on("flux"));
            match id {
                "lfo_cycle" | "lfo_shape" | "lfo_restart" | "lfo_key" if !lfo_used => Some("The LFO moves nothing: turn up Pos LFO, Grain LFO, or AM without Flux."),
                "spray_way" | "slope" if v("spray") < 0.01 => Some("Spray is 0."),
                "scan_curve" | "scan_key" | "scan_vel" | "scan_dist" if v("scan").abs() < 0.01 => Some("Scan is 0: the file position stays put."),
                "flux" | "residual" if v("am") < 0.01 => Some("AM Amount is 0."),
                _ => None,
            }
        }
        "convolution" if id == "decay" && d.sample.is_some() => Some("A file is loaded: Decay shapes only the made room (Made Room brings it back)."),
        "sampler" if matches!(id, "loop_start" | "loop_end") && !on("loop_mode") => Some("Loop is off."),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ids the rules name are real controls of their devices (a renamed control would
    /// otherwise quietly stop being dimmed).
    #[test]
    fn the_rules_name_real_controls() {
        let rules: &[(&str, &[&str])] = &[
            ("tempo_echo", &["time_l", "time_r", "sync_l", "sync_r", "link", "sync"]),
            ("grain_delay", &["time", "sync_rate", "sync"]),
            ("filter_delay", &["l_on", "l_time", "l_steps", "l_sync", "m_time", "r_time"]),
            ("chorus", &["offset", "shape", "mode"]),
            ("compressor", &["sc_hpf_freq", "sc_hpf_on", "ratio", "limiter", "expand", "knee"]),
            ("stereo_utility", &["bass_freq", "bass_mono"]),
            ("midi_echo", &["rate", "time_ms", "sync"]),
            ("midi_length", &["rate", "length", "sync"]),
            ("midi_scale", &["root", "scale", "own"]),
            ("midi_velocity", &["fixed", "lo", "hi", "in_lo", "in_hi", "drive", "mode"]),
            ("auto_filter", &["morph", "type", "lfo_rate", "lfo_sync", "lfo_sync_rate", "env_release", "env", "lfo_amount", "lfo_shape", "phase"]),
            ("mod_lfo", &["rate", "sync", "sync_rate"]),
            ("auto_pan", &["threshold", "attack", "release", "retrigger", "trigger", "source", "rate", "waveform", "link_tempo"]),
            ("convolution", &["decay"]),
            ("sampler", &["loop_start", "loop_end", "loop_mode"]),
        ];
        for (kind, ids) in rules {
            let info = crate::fx::create(kind).map(|p| p.info()).unwrap_or_else(|| panic!("{kind} is missing"));
            for id in *ids {
                assert!(info.params.iter().any(|p| p.id == *id), "{kind} has no control {id}");
            }
        }
        // and a synced echo's free times are idle, its synced ones not
        let mut s = crate::model::Song::empty();
        let d = s.device("tempo_echo").unwrap();
        assert!(idle(&d, "time_l").is_some() && idle(&d, "sync_l").is_none());
        // which controls do nothing as the others are set, and that they do with them set otherwise (#1647)
        type Set = &'static [(&'static str, f32)];
        let cases: &[(&str, Set, &[&str], &[&str])] = &[
            ("compressor", &[], &["sc_hpf_freq"], &["ratio", "expand", "knee"]),
            ("compressor", &[("limiter", 1.0), ("expand", 1.0)], &["ratio", "expand"], &["knee"]),
            ("compressor", &[("expand", 1.0), ("sc_hpf_on", 1.0)], &["knee"], &["ratio", "expand", "sc_hpf_freq"]),
            ("stereo_utility", &[("bass_mono", 0.0)], &["bass_freq"], &["bass_mono"]),
            ("stereo_utility", &[("bass_mono", 1.0)], &[], &["bass_freq"]),
            ("midi_echo", &[("sync", 0.0)], &["rate"], &["time_ms"]),
            ("midi_echo", &[("sync", 1.0)], &["time_ms"], &["rate"]),
            ("midi_length", &[("sync", 0.0)], &["rate"], &["length"]),
            ("midi_length", &[("sync", 1.0)], &["length"], &["rate"]),
            ("midi_scale", &[("own", 0.0)], &["root", "scale"], &["own"]),
            ("midi_scale", &[("own", 1.0)], &[], &["root", "scale"]),
            ("midi_velocity", &[("mode", 0.0)], &["fixed"], &["lo", "hi", "in_lo", "in_hi", "drive"]),
            ("midi_velocity", &[("mode", 2.0)], &["fixed"], &["lo", "hi", "in_lo", "in_hi", "drive"]),
            ("midi_velocity", &[("mode", 3.0)], &["lo", "hi", "in_lo", "in_hi", "drive"], &["fixed"]),
        ];
        for (kind, set, off, on) in cases {
            let mut d = s.device(kind).unwrap();
            for (id, v) in *set {
                d.set(id, *v);
            }
            for id in *off {
                assert!(idle(&d, id).is_some(), "{kind} {set:?}: {id} does nothing");
            }
            for id in *on {
                assert!(idle(&d, id).is_none(), "{kind} {set:?}: {id} works: {:?}", idle(&d, id));
            }
        }
    }
}
