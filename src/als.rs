//! Opens Live Sets (.als) made by the original program: a gzip-compressed XML file. What
//! carries over: tempo and time signature, the tracks (MIDI, audio, group, return) with their
//! names, colours, volume, pan, mute and sends, the scenes, every session and arrangement
//! clip (MIDI notes with velocity and chance; audio clips with their sample, warp tempo and
//! loop), drum racks (their pads' samples, levels and effects), racks with their chains' zones and
//! levels, Simpler/Sampler samples with their zones, and the devices AbleCraft has a counterpart for. Devices without one are listed in the returned notes, so the person
//! knows what to replace. The program itself is never read or run: only the Set file the
//! person opens.

use crate::model::*;
use std::path::{Path, PathBuf};

/// What the reader could not carry over (device names, missing samples), for the status line.
#[derive(Default)]
pub struct AlsNotes {
    pub skipped_devices: Vec<String>,
    pub missing_samples: Vec<String>,
    /// Tracks shown folded (one slim row) in the file's arrangement, by uid.
    pub folded: Vec<u64>,
    /// The track being read: which of the file's automatable controls (by their automation
    /// id) are which of AbleCraft's, and how their values read.
    auto_map: Vec<(String, AutoTarget, AutoConv)>,
    lost: Lost,
}

/// What of the file has no place here yet, counted as it is met and said once each (`AlsNotes::tidy`): it
/// went without a word (#1770 to #1775).
#[derive(Default)]
struct Lost {
    /// Clips with follow actions, with a launch velocity amount, with a groove.
    follow: usize,
    launch_velocity: usize,
    groove: usize,
    /// Tracks assigned to a side of the crossfader.
    crossfader: usize,
    /// The controls with automation that AbleCraft hasn't (their automation ids), and those it reads
    /// another way.
    automated: std::collections::BTreeSet<String>,
    read: Vec<String>,
    /// Automation lanes with curved lines.
    curved: usize,
    /// Drum pads that play Live 12's Drum Sampler.
    drum_samplers: usize,
    /// A Drum Rack's own return chains.
    kit_returns: usize,
}

impl AlsNotes {
    /// The end of the reading: what was counted is put in words, and each thing said once (#1784).
    fn tidy(&mut self) {
        let Lost { follow, launch_velocity, groove, crossfader, automated, read: _, curved, drum_samplers, kit_returns } = std::mem::take(&mut self.lost);
        let s = |n: usize| if n == 1 { "" } else { "s" };
        for (n, what) in [
            (follow, format!("the follow actions of {follow} clip{}", s(follow))),
            (launch_velocity, format!("the launch velocity amount of {launch_velocity} clip{}", s(launch_velocity))),
            (groove, format!("the groove of {groove} clip{}", s(groove))),
            (crossfader, format!("the crossfader side of {crossfader} track{}", s(crossfader))),
            (automated.len(), format!("the automation of {} control{} AbleCraft hasn't", automated.len(), s(automated.len()))),
            (curved, format!("the curves of {curved} automation lane{} (straight instead)", s(curved))),
            (drum_samplers, format!("the tuning, start, length, envelope and effect of Drum Sampler on {drum_samplers} drum pad{}", s(drum_samplers))),
            (kit_returns, format!("{kit_returns} return chain{} inside a Drum Rack, and the pads' sends to {}", s(kit_returns), if kit_returns == 1 { "it" } else { "them" })),
        ] {
            if n > 0 {
                self.skipped_devices.push(what);
            }
        }
        self.skipped_devices.sort();
        self.skipped_devices.dedup();
        // (in the order met: the first is the one named)
        let mut seen = std::collections::HashSet::new();
        self.missing_samples.retain(|m| seen.insert(m.clone()));
    }
    /// What of the file AbleCraft left out, for the line that says it was opened: empty when
    /// nothing was.
    pub fn left_out(&self) -> String {
        let mut s = String::new();
        if !self.skipped_devices.is_empty() {
            s += &format!(". No AbleCraft version of: {}", self.skipped_devices.join(", "));
        }
        if let Some(first) = self.missing_samples.first() {
            s += &format!(". {} sample(s) not found (first: {first}); add their folder under Places", self.missing_samples.len());
        }
        s
    }
}

/// How a control's automation values turn into AbleCraft's normalised envelope values.
#[derive(Clone, Copy)]
enum AutoConv {
    /// the mixer's volume (a linear gain) as the fader's travel
    VolGain,
    /// pan, -1..1
    Pan,
    /// a send, 0..1
    Linear,
    /// the Set's tempo, in BPM
    Tempo,
    /// a device control, through its setting's conversion and then its range
    Param(Conv, &'static soundcraft_dsp::ParamInfo),
}

/// A Live mixer gain (1.0: 0 dB) in dB, as AbleCraft's faders hold it: -70 (off) at and below
/// Live's bottom, up to +6.
fn live_gain_db(v: f32) -> f32 {
    if v <= 0.000_4 { -70.0 } else { (20.0 * v.log10()).clamp(-70.0, 6.0) }
}

impl AutoConv {
    fn norm(self, v: f32) -> f32 {
        match self {
            AutoConv::VolGain => volume_norm(live_gain_db(v)),
            AutoConv::Pan => pan_norm(v),
            AutoConv::Linear => v.clamp(0.0, 1.0),
            AutoConv::Tempo => crate::model::tempo_to_norm(v as f64),
            AutoConv::Param(c, pi) => pi.to_normalized(conv_value(c, v, pi.min).clamp(pi.min, pi.max)),
        }
    }
}

/// The automation id of a control element (`<Tag>...<AutomationTarget Id="..."/>`).
fn auto_id(n: roxmltree::Node, tag: &str) -> Option<String> {
    path_child(n, tag).and_then(|c| child(c, "AutomationTarget")).and_then(|a| a.attribute("Id")).map(str::to_string)
}

/// A child element by a path of tags (`"VolumeAndPan/Envelope/AttackTime"`), or by one tag.
fn path_child<'a, 'i>(n: roxmltree::Node<'a, 'i>, path: &str) -> Option<roxmltree::Node<'a, 'i>> {
    path.split('/').try_fold(n, |at, tag| child(at, tag))
}

/// The file's envelopes on this track that point at controls AbleCraft knows, as lanes.
fn read_automation(tn: roxmltree::Node, map: &[(String, AutoTarget, AutoConv)], lost: &mut Lost) -> Vec<AutoLane> {
    match child(tn, "AutomationEnvelopes").and_then(|e| child(e, "Envelopes")) {
        // (a flat one says what the control's own setting does)
        Some(envs) => envelope_lanes(envs, "AutomationEnvelope", map, 0.0, lost).into_iter().filter(|l| l.points.len() > 1 || l.points[0].beat > 0.0).collect(),
        None => vec![],
    }
}

/// A clip's own envelopes (on its timeline, moved `shift` beats like the clip itself).
fn clip_envelopes(cn: roxmltree::Node, map: &[(String, AutoTarget, AutoConv)], shift: f64, lost: &mut Lost) -> Vec<AutoLane> {
    // (a clip's Volume lane is a linear share of the track's volume - 1 as it is, 0.1 a tenth -
    // not the fader's travel the track's own lane is: turned into travel, a fade 1 to 0.1 came in
    // as 0.92 to 0.66, a slight dip - #712)
    let map: Vec<(String, AutoTarget, AutoConv)> = map.iter().map(|(id, t, c)| (id.clone(), *t, if *t == AutoTarget::Volume { AutoConv::Linear } else { *c })).collect();
    match child(cn, "Envelopes").and_then(|e| child(e, "Envelopes")) {
        Some(envs) => envelope_lanes(envs, "ClipEnvelope", &map, shift, lost),
        None => vec![],
    }
}

/// Envelopes (elements `tag` under `envs`) on known controls, as lanes; times moved by `shift`. A flat
/// one is one point: a clip's Volume drawn flat at half was dropped, and it played at full (#1433).
fn envelope_lanes(envs: roxmltree::Node, tag: &str, map: &[(String, AutoTarget, AutoConv)], shift: f64, lost: &mut Lost) -> Vec<AutoLane> {
    let mut out = vec![];
    for env in envs.children().filter(|c| c.has_tag_name(tag)) {
        let Some(pid) = child(env, "EnvelopeTarget").and_then(|t| val(t, "PointeeId")) else { continue };
        let Some(events) = child(env, "Automation").and_then(|a| child(a, "Events")) else { continue };
        let Some((_, target, conv)) = map.iter().find(|(id, _, _)| id == pid) else {
            // (with one event it says what the control's own setting does)
            if events.children().filter(|c| c.is_element()).count() > 1 && !lost.read.iter().any(|id| id == pid) {
                lost.automated.insert(pid.to_string());
            }
            continue;
        };
        if events.children().any(|e| e.attributes().any(|a| a.name().starts_with("CurveControl"))) {
            lost.curved += 1;
        }
        let mut points: Vec<AutoPoint> = vec![];
        for e in events.children().filter(|c| c.is_element()) {
            let Some(t) = e.attribute("Time").and_then(fin::<f64>) else { continue };
            let v = match e.attribute("Value") {
                Some("true") => 1.0,
                Some("false") => 0.0,
                Some(x) => match fin::<f32>(x) {
                    Some(v) => v,
                    None => continue,
                },
                None => continue,
            };
            // (the first event sits far before the start: it is the value at the start)
            // (held to a million beats, like every song position read)
            points.push(AutoPoint { beat: (t + shift).clamp(0.0, 1e6), value: conv.norm(v), curve: 0.0 });
        }
        points.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        // two points at one beat: the later wins (a step); identical neighbours are dropped
        points.dedup_by(|b, a| (a.beat - b.beat).abs() < 1e-9 && (a.value - b.value).abs() < 1e-6);
        if !points.is_empty() {
            out.push(AutoLane { target: *target, points, unlinked: 0.0 });
        }
    }
    out
}

/// The original's device element names and the AbleCraft device that stands in for each.
pub const DEVICE_MAP: &[(&str, &str)] = &[
    // instruments
    ("OriginalSimpler", "sampler"),
    ("MultiSampler", "sampler"),
    ("DrumGroupDevice", "drum_kit"),
    ("UltraAnalog", "subtractive_synth"),
    ("Drift", "subtractive_synth"),
    ("Operator", "fm_synth"),
    ("InstrumentVector", "wavetable_synth"),
    ("InstrumentMeld", "wavetable_synth"),
    ("Collision", "mallet_synth"),
    ("LoungeLizard", "epiano"),
    ("StringStudio", "string_synth"),
    ("Granulator3", "grain_cloud"),
    // audio effects
    ("Reverb", "room_reverb"),
    ("Hybrid", "dual_reverb"),
    ("Delay", "tempo_echo"),
    ("Echo", "tempo_echo"),
    ("FilterDelay", "filter_delay"),
    ("GrainDelay", "grain_delay"),
    ("Compressor2", "compressor"),
    ("GlueCompressor", "bus_comp"),
    ("MultibandDynamics", "multiband_dyn"),
    ("Gate", "expander_gate"),
    ("Limiter", "maximizer"),
    ("Eq8", "eq_7band"),
    ("FilterEQ3", "eq_three"),
    ("ChannelEq", "channel_eq"),
    ("AutoFilter", "auto_filter"),
    ("AutoFilter2", "auto_filter"),
    ("AutoPan", "auto_pan"),
    ("AutoPan2", "auto_pan"),
    ("Chorus", "chorus"),
    ("Chorus2", "chorus"),
    ("Flanger", "flanger"),
    ("Phaser", "phaser"),
    ("PhaserNew", "phaser"),
    ("Saturator", "saturator"),
    ("Overdrive", "overdrive"),
    ("Pedal", "pedal"),
    ("Amp", "amp_sim"),
    ("Cabinet", "speaker_cab"),
    ("Tube", "tube_drive"),
    ("Roar", "multi_drive"),
    ("Redux", "lofi"),
    ("Redux2", "lofi"),
    ("Vinyl", "vinyl"),
    ("Erosion", "erode"),
    ("DrumBuss", "drum_bus"),
    ("BeatRepeat", "beat_repeat"),
    ("Resonator", "resonators"),
    ("Corpus", "resonant_body"),
    ("FrequencyShifter", "ring_mod"),
    ("Shifter", "pitch_shifter"),
    ("Vocoder", "vocoder"),
    ("StereoGain", "stereo_utility"),
    ("Tuner", "tuner"),
    ("SpectrumAnalyzer", "spectrum"),
    ("Looper", "looper"),
    ("SpectralResonator", "spectral_resonator"),
    ("SpectralTime", "spectral_time"),
    // MIDI effects
    ("MidiArpeggiator", "midi_arp"),
    ("MidiChord", "midi_chord"),
    ("MidiNoteLength", "midi_length"),
    ("MidiPitcher", "midi_pitch"),
    ("MidiRandom", "midi_random"),
    ("MidiScale", "midi_scale"),
    ("MidiVelocity", "midi_velocity"),
    ("MidiNoteEcho", "midi_echo"),
];

/// Settings read from the file onto AbleCraft's devices: (the original's device, its setting,
/// AbleCraft's setting, how the value turns into AbleCraft's). Only settings whose meaning is
/// sure are listed; the rest keep AbleCraft's defaults.
#[derive(Clone, Copy)]
enum Conv {
    /// value x factor
    Scale(f32),
    /// a linear gain to decibels (silence to the setting's lowest)
    GainDb,
    /// on/off ("true" / "false")
    Switch,
    /// a pitch in semitones (MIDI note numbers) to Hz
    NoteHz,
    /// a choice by number, looked up in this list (the file's order to AbleCraft's)
    Table(&'static [f32]),
}

/// The original's Delay's synced times, in sixteenths, by their number in the file.
const DELAY_SIXTEENTHS: &[f64] = &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 16.0];
/// Each of them as AbleCraft's choice (`SYNC_BEATS`); 5 the nearest.
const DELAY_STEPS: &[f32] = &[2.0, 5.0, 7.0, 8.0, 8.0, 9.0, 10.0, 11.0];

/// (The setting names are the ones the person's own Set uses, read from it; the meanings and
/// units are those the original's manual gives for each control: dB, ms, Hz, %, ratios.)
const PARAM_MAP: &[(&str, &str, &str, Conv)] = &[
    ("Vinyl", "CracleVolume", "crackle_vol", Conv::GainDb),
    ("Vinyl", "CracleDensity", "crackle", Conv::Scale(2.0)),
    // Utility
    ("StereoGain", "Gain", "gain", Conv::GainDb),
    ("StereoGain", "StereoWidth", "width", Conv::Scale(100.0)),
    ("StereoGain", "Balance", "balance", Conv::Scale(50.0)),
    ("StereoGain", "Mono", "mono", Conv::Switch),
    ("StereoGain", "BassMono", "bass_mono", Conv::Switch),
    ("StereoGain", "BassMonoFrequency", "bass_freq", Conv::Scale(1.0)),
    ("StereoGain", "PhaseInvertL", "phase_l", Conv::Switch),
    ("StereoGain", "PhaseInvertR", "phase_r", Conv::Switch),
    // Compressor
    ("Compressor2", "Threshold", "threshold", Conv::GainDb),
    ("Compressor2", "Ratio", "ratio", Conv::Scale(1.0)),
    ("Compressor2", "Attack", "attack", Conv::Scale(1.0)),
    ("Compressor2", "Release", "release", Conv::Scale(1.0)),
    ("Compressor2", "Gain", "makeup", Conv::Scale(1.0)),
    ("Compressor2", "Knee", "knee", Conv::Scale(1.0)),
    // its detection: Peak, RMS (and Expand, which AbleCraft's compressor doesn't do: Peak)
    ("Compressor2", "Model", "detect", Conv::Table(&[0.0, 1.0, 0.0])),
    ("Compressor2", "Model", "expand", Conv::Table(&[0.0, 0.0, 1.0])),
    // Glue Compressor: its ratio, attack and release choices are the same lists as AbleCraft's
    ("GlueCompressor", "Threshold", "threshold", Conv::Scale(1.0)),
    ("GlueCompressor", "Ratio", "ratio", Conv::Scale(1.0)),
    ("GlueCompressor", "Attack", "attack", Conv::Scale(1.0)),
    ("GlueCompressor", "Release", "release", Conv::Scale(1.0)),
    ("GlueCompressor", "Makeup", "makeup", Conv::Scale(1.0)),
    ("GlueCompressor", "PeakClipIn", "soft_clip", Conv::Switch),
    // Reverb
    ("Reverb", "DecayTime", "decay", Conv::Scale(0.001)),
    ("Reverb", "PreDelay", "pre_delay", Conv::Scale(1.0)),
    // Delay / Echo
    ("Delay", "Feedback", "feedback", Conv::Scale(100.0)),
    ("Delay", "DelayLine_SyncL", "sync", Conv::Switch),
    // its synced times: 1, 2, 3, 4, 5, 6, 8 and 16 sixteenths onto AbleCraft's note lengths (5 has
    // none: see `synced_delay`)
    ("Delay", "DelayLine_SyncedSixteenthL", "sync_l", Conv::Table(DELAY_STEPS)),
    ("Delay", "DelayLine_SyncedSixteenthR", "sync_r", Conv::Table(DELAY_STEPS)),
    ("Delay", "DelayLine_TimeL", "time_l", Conv::Scale(1000.0)),
    ("Delay", "DelayLine_TimeR", "time_r", Conv::Scale(1000.0)),
    ("Delay", "DelayLine_Link", "link", Conv::Switch),
    ("Delay", "DelayLine_PingPong", "ping_pong", Conv::Switch),
    ("Delay", "Freeze", "freeze", Conv::Switch),
    // its time-change mode: Repitch, Fade, Jump (the original's manual's order, as AbleCraft's)
    ("Delay", "DelayLine_SmoothingMode", "transition", Conv::Scale(1.0)),
    // Auto Filter: the cutoff is kept as a pitch (26 Hz - 19.9 kHz)
    ("AutoFilter", "Cutoff", "freq", Conv::NoteHz),
    ("AutoFilter2", "Cutoff", "freq", Conv::NoteHz),
    ("AutoFilter", "Resonance", "res", Conv::Scale(100.0)),
    // the filter's type (the file numbers them in AbleCraft's order: Low-pass .. Morph, DJ,
    // Comb, Resampling, Notch + Low-pass, Vowel), its Morph and its 12 / 24 dB slope
    ("AutoFilter", "FilterType", "type", Conv::Scale(1.0)),
    ("AutoFilter2", "FilterType", "type", Conv::Scale(1.0)),
    ("AutoFilter", "Morph", "morph", Conv::Scale(100.0)),
    ("AutoFilter2", "Morph", "morph", Conv::Scale(100.0)),
    ("AutoFilter", "Slope", "slope", Conv::Switch),
    ("AutoFilter2", "Slope", "slope", Conv::Switch),
    ("AutoFilter2", "Resonance", "res", Conv::Scale(100.0)),
    // its circuit (the low/high-pass one; a band, notch or morph filter's is read below) and
    // its drive in dB
    ("AutoFilter2", "CircuitLpHp", "circuit", Conv::Scale(1.0)),
    ("AutoFilter2", "Drive", "drive", Conv::Scale(1.0)),
    ("AutoFilter", "LfoAmount", "lfo_amount", Conv::Scale(100.0)),
    // Chorus-Ensemble
    ("Chorus2", "Mode", "mode", Conv::Scale(1.0)),
    ("Chorus2", "Rate", "rate", Conv::Scale(1.0)),
    ("Chorus2", "Amount", "depth", Conv::Scale(100.0)),
    ("Chorus2", "Feedback", "feedback", Conv::Scale(100.0)),
    ("Chorus2", "InvertFeedback", "invert", Conv::Switch),
    ("Chorus2", "Width", "spread", Conv::Scale(100.0)),
    ("Chorus2", "Warmth", "warmth", Conv::Scale(100.0)),
    ("Chorus2", "OutputGain", "output", Conv::GainDb),
    ("Chorus2", "HighpassEnabled", "hp_on", Conv::Switch),
    ("Chorus2", "HighpassFrequency", "hp_freq", Conv::Scale(1.0)),
    // Drift (on AbleCraft's subtractive synth): filter, the two envelopes (seconds to ms),
    // glide and volume
    ("Drift", "Filter_Frequency", "cutoff", Conv::Scale(1.0)),
    ("Drift", "Filter_Resonance", "resonance", Conv::Scale(80.0)),
    ("Drift", "Filter_ModAmount1", "filter_env_amount", Conv::Scale(100.0)),
    ("Drift", "Envelope1_Attack", "amp_attack", Conv::Scale(1000.0)),
    ("Drift", "Envelope1_Decay", "amp_decay", Conv::Scale(1000.0)),
    ("Drift", "Envelope1_Sustain", "amp_sustain", Conv::Scale(100.0)),
    ("Drift", "Envelope1_Release", "amp_release", Conv::Scale(1000.0)),
    ("Drift", "Envelope2_Attack", "filter_attack", Conv::Scale(1000.0)),
    ("Drift", "Envelope2_Decay", "filter_decay", Conv::Scale(1000.0)),
    ("Drift", "Envelope2_Sustain", "filter_sustain", Conv::Scale(100.0)),
    ("Drift", "Envelope2_Release", "filter_release", Conv::Scale(1000.0)),
    ("Drift", "Global_Glide", "glide", Conv::Scale(1000.0)),
    ("Drift", "Global_Volume", "level", Conv::GainDb),
    ("Drift", "Global_VolVelMod", "velocity", Conv::Scale(100.0)),
    // Simpler and Sampler (on AbleCraft's sampler): volume (dB), the amp envelope (ms; its
    // sustain a level), velocity
    // and its transposition (semitones and cents; a Multi Sampler's goes to its zones)
    ("OriginalSimpler", "Pitch/TransposeKey", "transpose", Conv::Scale(1.0)),
    ("OriginalSimpler", "Pitch/TransposeFine", "fine_tune", Conv::Scale(1.0)),
    ("MultiSampler", "Pitch/TransposeKey", "transpose", Conv::Scale(1.0)),
    ("MultiSampler", "Pitch/TransposeFine", "fine_tune", Conv::Scale(1.0)),
    ("OriginalSimpler", "VolumeAndPan/Volume", "level", Conv::Scale(1.0)),
    ("OriginalSimpler", "VolumeAndPan/VolumeVelScale", "velocity", Conv::Scale(100.0)),
    ("OriginalSimpler", "VolumeAndPan/Envelope/AttackTime", "attack", Conv::Scale(1.0)),
    ("OriginalSimpler", "VolumeAndPan/Envelope/DecayTime", "decay", Conv::Scale(1.0)),
    ("OriginalSimpler", "VolumeAndPan/Envelope/SustainLevel", "sustain", Conv::Scale(100.0)),
    ("OriginalSimpler", "VolumeAndPan/Envelope/ReleaseTime", "release", Conv::Scale(1.0)),
    ("MultiSampler", "VolumeAndPan/Volume", "level", Conv::Scale(1.0)),
    ("MultiSampler", "VolumeAndPan/VolumeVelScale", "velocity", Conv::Scale(100.0)),
    ("MultiSampler", "VolumeAndPan/Envelope/AttackTime", "attack", Conv::Scale(1.0)),
    ("MultiSampler", "VolumeAndPan/Envelope/DecayTime", "decay", Conv::Scale(1.0)),
    ("MultiSampler", "VolumeAndPan/Envelope/SustainLevel", "sustain", Conv::Scale(100.0)),
    ("MultiSampler", "VolumeAndPan/Envelope/ReleaseTime", "release", Conv::Scale(1.0)),
    // Operator (on AbleCraft's FM synth): the carrier's envelope (ms; sustain a level) and the
    // modulator's decay
    ("Operator", "Operator.0/Envelope/AttackTime", "attack", Conv::Scale(1.0)),
    ("Operator", "Operator.0/Envelope/DecayTime", "decay", Conv::Scale(1.0)),
    ("Operator", "Operator.0/Envelope/SustainLevel", "sustain", Conv::Scale(100.0)),
    ("Operator", "Operator.0/Envelope/ReleaseTime", "release", Conv::Scale(1.0)),
    ("Operator", "Operator.1/Envelope/DecayTime", "mod_decay", Conv::Scale(1.0)),
    // Meld (on AbleCraft's wavetable synth): engine A's amp envelope (seconds to ms)
    ("InstrumentMeld", "MeldVoice_EngineA_AmpEnvelope_Times_Attack", "attack", Conv::Scale(1000.0)),
    ("InstrumentMeld", "MeldVoice_EngineA_AmpEnvelope_Times_Decay", "decay", Conv::Scale(1000.0)),
    ("InstrumentMeld", "MeldVoice_EngineA_AmpEnvelope_Sustain", "sustain", Conv::Scale(100.0)),
    ("InstrumentMeld", "MeldVoice_EngineA_AmpEnvelope_Times_Release", "release", Conv::Scale(1000.0)),
    // Saturator
    ("Saturator", "BaseDrive", "drive", Conv::Scale(1.0)),
    // its type: Analog Clip, Soft Sine, Medium, Hard, Sinoid Fold, Digital Clip (the original's
    // manual's order) onto AbleCraft's curves (Soft, Analog Clip, Medium, Hard, Sine Fold,
    // Digital Clip); its waveshaper types fall back to Soft
    ("Saturator", "Type", "curve", Conv::Table(&[1.0, 0.0, 2.0, 3.0, 4.0, 5.0, 0.0, 0.0])),
    ("Saturator", "PostDrive", "output", Conv::Scale(1.0)),
];

/// The height of a track the file shows folded in the arrangement (one slim row, as the
/// original draws it: about 24 points on the person's screen).
pub const FOLDED_LANE_H: f32 = 24.0;

/// Device elements that only hold other devices (their insides are read instead).
const RACKS: &[&str] = &["InstrumentGroupDevice", "AudioEffectGroupDevice", "MidiEffectGroupDevice"];

/// Elements that sit in a device list but aren't devices to report.
const NOT_DEVICES: &[&str] = &["LomId", "LomIdView", "Pointee"];

/// Reads a Set file into a Song, with notes on what didn't carry over.
pub fn load_als(path: &Path) -> Result<(Song, AlsNotes), String> {
    crate::library::look_again();
    let text = crate::library::read_maybe_gz(path).map_err(|e| format!("Could not open {e}"))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let places = crate::prefs::saved_places();
    parse_als(&text, dir, &places)
}

/// A rack or device preset saved by the original (.adg / .adv) as one of AbleCraft's devices:
/// a rack with each of its chains and their devices (those AbleCraft has a version of), or a
/// single device as AbleCraft's version of it. None when nothing in it has one.
pub fn load_preset_device(path: &Path, song: &mut Song) -> Result<(Option<Device>, AlsNotes), String> {
    crate::library::look_again();
    let text = crate::library::read_maybe_gz(path)?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let places = crate::prefs::saved_places();
    parse_preset_device(&text, dir, &places, true, song)
}

/// The element of the device a preset holds: right under the root, as a device's own preset
/// (`.adv`) is believed to keep it (#1358); its rack; else the first device of a `Device`. With none
/// of them, whatever the root holds, so its name can be said.
fn preset_node<'a, 'i>(root: roxmltree::Node<'a, 'i>) -> Option<roxmltree::Node<'a, 'i>> {
    let own = |n: &roxmltree::Node| {
        let tag = n.tag_name().name();
        RACKS.contains(&tag) || DEVICE_MAP.iter().any(|(k, _)| *k == tag) || matches!(tag, "PluginDevice" | "AuPluginDevice") || tag.starts_with("MxDevice")
    };
    root.children()
        .find(own)
        .or_else(|| root.descendants().find(|n| RACKS.contains(&n.tag_name().name()) || n.has_tag_name("DrumGroupDevice")))
        .or_else(|| root.descendants().find(|n| n.has_tag_name("Device")).and_then(|d| d.children().find(|c| c.is_element())))
        .or_else(|| root.children().find(|c| c.is_element() && !c.tag_name().name().ends_with("Preset")))
}

/// Whether a preset file holds an audio effect or a rack of them (it can go on audio tracks and
/// groups too).
/// Remembered per file: it is asked while something is dragged.
pub fn preset_is_audio_effect(path: &Path) -> bool {
    thread_local! {
        static SEEN: std::cell::RefCell<std::collections::HashMap<PathBuf, bool>> = std::cell::RefCell::new(std::collections::HashMap::new());
    }
    // (only a rack or device preset of the original's can be one: a SoundFont, SFZ or kit is
    // never read for it - a 400 MB SoundFont dragged over a track froze the window)
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("adg") || e.eq_ignore_ascii_case("adv")) {
        return false;
    }
    if let Some(v) = SEEN.with(|m| m.borrow().get(path).copied()) {
        return v;
    }
    let v = crate::library::read_maybe_gz(path).is_ok_and(|t| {
        let Ok(doc) = roxmltree::Document::parse(&t) else { return false };
        // (a single effect's preset too, not only a rack's - #1358)
        preset_node(doc.root_element()).is_some_and(|n| {
            let tag = n.tag_name().name();
            let kind = DEVICE_MAP.iter().find(|(k, _)| *k == tag).map(|(_, kind)| *kind);
            tag == "AudioEffectGroupDevice" || kind.is_some_and(|k| !crate::fx::is_midi_fx(k) && Device::new(0, k).is_some_and(|d| !d.is_instrument()))
        })
    });
    SEEN.with(|m| m.borrow_mut().insert(path.to_path_buf(), v));
    v
}

/// Reads a preset's text (see `load_preset_device`).
pub fn parse_preset_device(text: &str, dir: &Path, places: &[PathBuf], load: bool, song: &mut Song) -> Result<(Option<Device>, AlsNotes), String> {
    let cx = Ctx { dir, places, load };
    let doc = roxmltree::Document::parse(text).map_err(|e| format!("Not a preset file ({e})"))?;
    let mut notes = AlsNotes::default();
    let dn = preset_node(doc.root_element());
    let mut holder = Track::new(0, "", TrackKind::Midi, [0, 0, 0]);
    if let Some(dn) = dn {
        read_device(dn, &mut holder, song, &cx, &mut notes, 0);
    }
    notes.tidy();
    Ok((holder.devices.into_iter().next(), notes))
}

/// Where samples are looked for, and whether to load them (tests read Sets without touching
/// any sample on disk).
struct Ctx<'p> {
    dir: &'p Path,
    places: &'p [PathBuf],
    load: bool,
}

impl Ctx<'_> {
    /// The sample a file part refers to, loaded (or only located when not loading). None (and
    /// its name noted) when it can't be found or read.
    fn sample(&self, n: roxmltree::Node, notes: &mut AlsNotes) -> Option<AudioRef> {
        let (abs, rel) = crate::library::sample_paths(n)?;
        if !self.load {
            return Some(AudioRef { path: abs.or(rel).unwrap_or_default(), data: None });
        }
        let found = crate::library::locate_sample(&abs, &rel, self.dir, self.places).and_then(|f| {
            let fs = f.to_string_lossy().to_string();
            load_audio(&fs).ok().map(|data| AudioRef { path: fs, data: Some(data) })
        });
        if found.is_none() {
            notes.missing_samples.push(file_name(&abs, &rel));
        }
        found
    }

    /// `sample`, a missing one keeping its path, so Locate Missing Samples can find it later.
    fn sample_or_path(&self, n: roxmltree::Node, notes: &mut AlsNotes) -> Option<AudioRef> {
        self.sample(n, notes).or_else(|| crate::library::sample_paths(n).map(|(abs, rel)| AudioRef { path: abs.or(rel).unwrap_or_default(), data: None }))
    }
}

fn child<'a, 'i>(n: roxmltree::Node<'a, 'i>, tag: &str) -> Option<roxmltree::Node<'a, 'i>> {
    n.children().find(|c| c.has_tag_name(tag))
}

/// The `Value` of a direct child element.
fn val<'a>(n: roxmltree::Node<'a, '_>, tag: &str) -> Option<&'a str> {
    child(n, tag).and_then(|c| c.attribute("Value"))
}

/// The most tracks (returns and groups included) and scenes a Live Set may have: every track
/// has a slot per scene, so a small file saying 2,000 tracks and 200,000 scenes would ask for
/// hundreds of GB.
const MAX_TRACKS: usize = 1_000;
const MAX_SCENES: usize = 1_000;

fn num(n: roxmltree::Node, tag: &str) -> Option<f64> {
    val(n, tag).and_then(fin::<f64>)
}

/// A `<Tag><Min Value=".."/><Max Value=".."/></Tag>` range of keys, velocities or selector values,
/// held to MIDI's 0..127.
fn midi_range(n: roxmltree::Node, tag: &str) -> Option<(u8, u8)> {
    let r = child(n, tag)?;
    let at = |tag: &str| num(r, tag).map(|v| v.clamp(0.0, 127.0) as u8);
    Some((at("Min")?, at("Max")?))
}

/// The chains of rack `dn`: inside it, as a Set keeps them, or beside it, as a preset is believed
/// to (it came in as a rack with no chains, without a word - #1345).
fn rack_branches<'a, 'i>(dn: roxmltree::Node<'a, 'i>) -> Vec<roxmltree::Node<'a, 'i>> {
    let of = |n: Option<roxmltree::Node<'a, 'i>>| n.map(|b| b.children().filter(|c| c.is_element()).collect::<Vec<_>>()).filter(|v| !v.is_empty());
    of(child(dn, "Branches")).or_else(|| of(crate::library::branches_beside(dn))).unwrap_or_default()
}

/// The devices of chain `b`: its own device list in a Set (not one inside a device further down), a
/// `DevicePresets` with a preset for each in a preset.
fn branch_devices<'a, 'i>(b: roxmltree::Node<'a, 'i>) -> Vec<roxmltree::Node<'a, 'i>> {
    let list = child(b, "DeviceChain").and_then(|dc| dc.descendants().find(|d| d.has_tag_name("Devices")));
    let own: Vec<_> = list.map(|l| l.children().filter(|c| c.is_element()).collect()).unwrap_or_default();
    if !own.is_empty() {
        return own;
    }
    let presets = child(b, "DevicePresets").map(|p| p.children()).into_iter().flatten();
    presets.filter_map(|p| child(p, "Device")).filter_map(|d| d.children().find(|c| c.is_element())).collect()
}

/// Chain `b`'s mixer: its own in a Set, inside its `MixerPreset` in a preset.
fn branch_mixer<'a, 'i>(b: roxmltree::Node<'a, 'i>) -> Option<roxmltree::Node<'a, 'i>> {
    child(b, "MixerDevice").or_else(|| child(b, "MixerPreset")?.descendants().find(|d| d.is_element() && d.tag_name().name().ends_with("MixerDevice")))
}

/// Chain `b`'s name, or `other`.
fn branch_name(b: roxmltree::Node, other: &str) -> String {
    let name = child(b, "Name").and_then(|n| val(n, "EffectiveName").or_else(|| n.attribute("Value"))).filter(|v| !v.is_empty());
    short_name(name.unwrap_or(other))
}

/// The parts of a Sampler (or Simpler) at `dn` that have a sample.
fn sample_parts<'a, 'i>(dn: roxmltree::Node<'a, 'i>) -> Vec<roxmltree::Node<'a, 'i>> {
    dn.descendants().filter(|x| x.has_tag_name("MultiSamplePart") && x.descendants().any(|d| d.has_tag_name("SampleRef"))).collect()
}

/// The `parts` of the Sampler at `dn` its sample selector is on, and how many it isn't: all its layers -
/// one for each articulation, say - played at once on every note (#1590). All of them where the selector
/// is on none.
fn selected<'a, 'i>(dn: roxmltree::Node<'a, 'i>, parts: Vec<roxmltree::Node<'a, 'i>>) -> (Vec<roxmltree::Node<'a, 'i>>, usize) {
    let own = |n: &roxmltree::Node| matches!(n.tag_name().name(), "SampleSelector" | "Selector") && !has_ancestor(*n, "MultiSamplePart");
    let at = dn.descendants().find(own).and_then(|n| num(n, "Manual")).unwrap_or(0.0);
    let on: Vec<_> = parts.iter().copied().filter(|p| midi_range(*p, "SelectorRange").is_none_or(|(lo, hi)| (lo as f64..=hi as f64).contains(&at))).collect();
    if on.is_empty() {
        return (parts, 0);
    }
    let off = parts.len() - on.len();
    (on, off)
}

/// Whether the Simpler at `dn` is in Slice mode: a slice of its sample on each key, which AbleCraft's
/// Sampler hasn't got (#1594).
fn plays_slices(dn: roxmltree::Node) -> bool {
    dn.has_tag_name("OriginalSimpler") && dn.descendants().any(|n| n.has_tag_name("PlaybackMode") && n.attribute("Value").and_then(fin::<f64>) == Some(2.0))
}

/// What the notes say of a Simpler in Slice mode.
const SLICES: &str = "a Simpler's Slice mode (every key plays the whole sample)";

/// How far the Sampler (or Simpler) at `dn` is transposed, in semitones.
fn device_pitch(dn: roxmltree::Node) -> f32 {
    device_semitones(dn) + setting(dn, "Pitch/TransposeFine").unwrap_or(0.0).clamp(-100.0, 100.0) / 100.0
}

/// The whole semitones of it.
fn device_semitones(dn: roxmltree::Node) -> f32 {
    setting(dn, "Pitch/TransposeKey").unwrap_or(0.0).clamp(-48.0, 48.0)
}

/// What control `tag` of a device is set to, as a number.
fn setting(dn: roxmltree::Node, tag: &str) -> Option<f32> {
    manual(dn, tag).and_then(|v| fin::<f32>(&v))
}

/// Sampler `d` plays its one part `p` as the file does: its root, keys, velocities, tuning and level,
/// and the stretch of the sample it plays and loops - it played the whole sample on every key
/// (#1434). Gives what AbleCraft's Sampler has no control for.
fn sampler_part(d: &mut Device, p: roxmltree::Node) -> Vec<&'static str> {
    let sample = d.sample.clone().unwrap_or(AudioRef { path: String::new(), data: None });
    let frames = part_frames(p, &sample);
    let z = sample_zone(p, sample);
    let mut left = vec![];
    for (id, v) in [("root_note", z.root), ("key_low", z.key_lo), ("key_high", z.key_hi), ("vel_low", z.vel_lo), ("vel_high", z.vel_hi)] {
        d.set(id, v as f32);
    }
    // (the part's cents beside the device's: past what Fine Tune reaches, whole semitones of them)
    let cents = d.get("fine_tune").unwrap_or(0.0) + z.tune;
    let whole = if cents.abs() > 100.0 { (cents / 100.0).trunc() } else { 0.0 };
    d.set("transpose", (d.get("transpose").unwrap_or(0.0) + whole).clamp(-48.0, 48.0));
    d.set("fine_tune", cents - whole * 100.0);
    d.set("level", (d.get("level").unwrap_or(0.0) + z.gain_db).clamp(-48.0, 12.0));
    if z.track == 0.0 {
        d.set("key_track", 0.0);
    } else if (z.track - 100.0).abs() > 0.5 {
        left.push("a sample's key tracking in part");
    }
    if z.pan != 0.0 {
        left.push("a sample's own pan");
    }
    let of = |n: Option<roxmltree::Node>, tag: &str| n.and_then(|n| num(n, tag)).unwrap_or(0.0).max(0.0);
    let (start, end) = (of(Some(p), "SampleStart"), of(Some(p), "SampleEnd"));
    let sus = child(p, "SustainLoop");
    match frames {
        Some(n) => {
            let pct = |f: f64| (f / n * 100.0).clamp(0.0, 100.0) as f32;
            d.set("start", pct(start));
            // (its end is the last frame it plays)
            if end > start && end < n - 1.0 {
                d.set("end", pct(end));
            }
            if z.looped {
                d.set("loop_mode", if sus.and_then(|l| num(l, "Mode")) == Some(2.0) { 2.0 } else { 1.0 });
                d.set("loop_start", pct(of(sus, "Start")));
                d.set("loop_end", pct(of(sus, "End") + 1.0));
            }
        }
        // (in frames of a sample that isn't there, and whose length the file doesn't say)
        None if start > 0.0 || end > 0.0 || z.looped => left.push("a missing sample's start, end and loop"),
        None => {}
    }
    left
}

/// How many frames the sample of part `p` has: its own, else what the file says of it.
fn part_frames(p: roxmltree::Node, a: &AudioRef) -> Option<f64> {
    let said = || p.descendants().find(|x| x.has_tag_name("SampleRef")).and_then(|r| num(r, "DefaultDuration"));
    a.data.as_ref().map(|d| d.frames() as f64).or_else(said).filter(|n| *n >= 1.0)
}

/// Part `p` of a Sampler as a zone playing `sample`: its keys, velocities, root, tuning, level, pan
/// and the stretch of the sample it plays and loops.
fn sample_zone(p: roxmltree::Node, sample: AudioRef) -> Zone {
    let mut z = Zone::whole(sample, num(p, "RootKey").unwrap_or(60.0).clamp(0.0, 127.0) as u8);
    if let Some((lo, hi)) = midi_range(p, "KeyRange") {
        (z.key_lo, z.key_hi) = (lo, hi);
    }
    if let Some((lo, hi)) = midi_range(p, "VelocityRange") {
        (z.vel_lo, z.vel_hi) = (lo.max(1), hi.max(1));
    }
    let of = |tag: &str, or: f64| num(p, tag).unwrap_or(or) as f32;
    z.tune = of("Detune", 0.0).clamp(-100.0, 100.0);
    z.track = of("TuneScale", 100.0).clamp(-1200.0, 1200.0);
    z.gain_db = live_gain_db(of("Volume", 1.0));
    z.pan = of("Panorama", 0.0).clamp(-1.0, 1.0);
    let frames = |n: Option<roxmltree::Node>, tag: &str| n.and_then(|n| num(n, tag)).unwrap_or(0.0).clamp(0.0, 1e12) as usize;
    // (an end in the file is the last frame played, a zone's the one after it: a loop of 100
    // frames went round 99, and was sharp - #1534)
    let (start, last) = (frames(Some(p), "SampleStart"), frames(Some(p), "SampleEnd"));
    (z.start, z.end) = (start, if last > start { last + 1 } else { 0 });
    // (its sustain loop, forward or back and forth, in frames of the file)
    let sus = child(p, "SustainLoop");
    let (from, to) = (frames(sus, "Start"), frames(sus, "End"));
    if sus.and_then(|l| num(l, "Mode")).is_some_and(|m| m == 1.0 || m == 2.0) && to > from && to > start {
        (z.looped, z.loop_start, z.end) = (true, from.saturating_sub(start), to + 1);
    }
    z
}

/// A number from the file - only a finite one: Rust's parser takes "NaN" and "inf", and a NaN
/// slips through `clamp` into the tempo, the mix or a note (and from there into the engine).
fn fin<T: std::str::FromStr + Into<f64> + Copy>(s: &str) -> Option<T> {
    s.trim().parse::<T>().ok().filter(|x| (*x).into().is_finite())
}

/// A parameter's set value: `<Tag><Manual Value=".."/></Tag>`.
fn manual(n: roxmltree::Node, tag: &str) -> Option<String> {
    path_child(n, tag).and_then(|c| child(c, "Manual")).and_then(|m| m.attribute("Value")).map(str::to_string)
}

fn has_ancestor(n: roxmltree::Node, tag: &str) -> bool {
    n.ancestors().skip(1).any(|a| a.has_tag_name(tag))
}

/// The time signature as the file encodes it: (numerator - 1) + 99 x log2(denominator).
pub fn decode_sig(v: i64) -> (u32, u32) {
    let num = (v.rem_euclid(99) + 1) as u32;
    let den = 1u32 << (v / 99).clamp(0, 5);
    (num, den)
}

/// The file's colour numbers as colours. The original's colour picker is a grid of 14 hues
/// across and 5 shades down (number = shade x 14 + hue: bright, pale, muted, dusky, deep),
/// the last column greys; this makes AbleCraft's own colour for each place in that grid, so a
/// track keeps its hue family and brightness rather than landing on a random colour.
pub fn palette_color(i: usize) -> [u8; 3] {
    // the hues left to right (degrees), from warm red round to pink
    // (hues and shades measured from the person's running copy showing a Set)
    const HUES: [f32; 13] = [7.0, 25.0, 41.0, 58.0, 74.0, 88.0, 105.0, 139.0, 200.0, 228.0, 270.0, 288.0, 330.0];
    let col = i % 14;
    let row = (i / 14).min(4);
    if col == 13 {
        let g = [235u8, 200, 169, 123, 80][row];
        return [g, g, g];
    }
    let (s, l) = [(0.80, 0.60), (0.42, 0.62), (0.55, 0.76), (0.30, 0.64), (0.60, 0.42)][row];
    hsl(HUES[col], s, l)
}

use crate::theme::hsl_rgb as hsl;

fn color_of(n: roxmltree::Node) -> Option<[u8; 3]> {
    let i = val(n, "Color").or_else(|| val(n, "ColorIndex")).and_then(|v| v.parse::<usize>().ok())?;
    Some(palette_color(i))
}

/// Scene `i`: its name, and its own tempo and time signature when they are switched on - they were
/// left out, and launching it changed neither (#1437). (The element names are believed to be these:
/// `docs/TRY-OUTS.md`.)
fn read_scene(s: roxmltree::Node, i: usize) -> Scene {
    let name = short_name(val(s, "Name").unwrap_or(""));
    let mut sc = Scene::new(if name.is_empty() { format!("{}", i + 1) } else { name });
    let on = |tag: &str| val(s, tag) == Some("true");
    sc.tempo = num(s, "Tempo").filter(|_| on("IsTempoEnabled")).map(clamp_tempo);
    sc.sig = val(s, "TimeSignatureId").filter(|_| on("IsTimeSignatureEnabled")).and_then(|v| v.parse::<i64>().ok()).map(decode_sig);
    sc
}

/// The time signature changes along the arrangement: the main track's envelope on its time signature
/// (`id`), each event a signature from there on, the one before the start the Set's own. They were
/// dropped, and every bar after the first change counted wrongly (#1438).
fn read_sigs(main: roxmltree::Node, id: &str, song: &mut Song) {
    let envs = child(main, "AutomationEnvelopes").and_then(|e| child(e, "Envelopes"));
    let env = envs.and_then(|e| e.children().find(|c| child(*c, "EnvelopeTarget").and_then(|t| val(t, "PointeeId")) == Some(id)));
    let Some(events) = env.and_then(|e| child(e, "Automation")).and_then(|a| child(a, "Events")) else { return };
    let mut at: Vec<(f64, i64)> = events.children().filter_map(|e| Some((fin::<f64>(e.attribute("Time")?)?, fin::<f64>(e.attribute("Value")?)? as i64))).filter(|(t, _)| *t <= 1e6).collect();
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (t, v) in at {
        let (num, den) = decode_sig(v);
        if t <= 1e-9 {
            (song.sig_num, song.sig_den) = (num, den);
        } else if song.sig_at(t) != (num, den) {
            song.sig_changes.push(crate::model::SigChange { beat: t, num, den });
        }
    }
}

/// Parses the Set's XML. `dir` is the Set's folder (for samples given relative to it).
pub fn parse_als(text: &str, dir: &Path, places: &[PathBuf]) -> Result<(Song, AlsNotes), String> {
    parse_als_with(text, dir, places, true)
}

/// As [`parse_als`]; with `load` false no sample is read from disk (each keeps its path).
pub fn parse_als_with(text: &str, dir: &Path, places: &[PathBuf], load: bool) -> Result<(Song, AlsNotes), String> {
    let cx = Ctx { dir, places, load };
    let doc = roxmltree::Document::parse(text).map_err(|e| format!("Not a Live Set ({e})"))?;
    let root = doc.root_element();
    let live = if root.has_tag_name("LiveSet") { root } else { child(root, "LiveSet").ok_or("Not a Live Set (no LiveSet in it)")? };
    let mut notes = AlsNotes::default();
    let mut song = Song::empty();
    song.tracks.clear();
    // the main track: tempo, time signature and its devices
    let main = child(live, "MainTrack").or_else(|| child(live, "MasterTrack"));
    if let Some(m) = main
        && let Some(mixer) = m.descendants().find(|d| d.has_tag_name("Mixer")) {
            if let Some(t) = manual(mixer, "Tempo").and_then(|v| fin::<f64>(&v)) {
                song.tempo = clamp_tempo(t);
            }
            if let Some(v) = manual(mixer, "TimeSignature").and_then(|v| v.parse::<i64>().ok()) {
                (song.sig_num, song.sig_den) = decode_sig(v);
            }
            if let Some(id) = auto_id(mixer, "TimeSignature") {
                read_sigs(m, &id, &mut song);
                notes.lost.read.push(id);
            }
        }
    // the arrangement's markers (locators) and loop
    if let Some(list) = child(live, "Locators").and_then(|l| child(l, "Locators")) {
        for l in list.children().filter(|c| c.has_tag_name("Locator")) {
            if let Some(t) = num(l, "Time") {
                song.locators.push(Locator { beat: t.clamp(0.0, 1e6), name: short_name(val(l, "Name").unwrap_or("")) });
            }
        }
        song.locators.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    }
    if let Some(tr) = child(live, "Transport") {
        if let (Some(s), Some(l)) = (num(tr, "LoopStart"), num(tr, "LoopLength")) {
            // (held to a million beats, like every song position read)
            song.loop_start = s.clamp(0.0, 1e6);
            // (as short as AbleCraft's own loop goes: an eighth note opened as a whole beat -
            // #1096)
            song.loop_len = l.clamp(0.25, 1e6);
        }
        song.loop_on = val(tr, "LoopOn") == Some("true");
    }
    // the Set's launch quantization
    // (the Set's chooser is the clips' one without its first entry, Global: seen on the
    // person's Set, where 4 reads as 1 Bar in the original)
    if let Some(q) = val(live, "GlobalQuantisation").and_then(|v| v.parse::<i64>().ok()) {
        song.quant = quant_beats(q.saturating_add(1)).unwrap_or(4.0);
    }
    // the Set's key and scale, and whether scale awareness is on
    if let Some(si) = child(live, "ScaleInformation") {
        if let Some(root) = num(si, "Root").or_else(|| num(si, "RootNote")) {
            song.key = (root as i64).rem_euclid(12) as u8;
        }
        if let Some(n) = num(si, "Name") {
            let i = n as usize;
            song.scale = if i < SCALES.len() { i as u8 } else { 0 };
        }
    }
    if let Some(v) = val(live, "InKey") {
        song.scale_on = v == "true";
    }
    // scenes
    if let Some(sc) = child(live, "Scenes") {
        let list: Vec<roxmltree::Node> = sc.children().filter(|c| c.has_tag_name("Scene")).collect();
        // (memory grows as tracks times scenes: a file past the limits is refused)
        if list.len() > MAX_SCENES {
            return Err(format!("This Live Set has {} scenes; AbleCraft opens Sets with up to {MAX_SCENES}.", list.len()));
        }
        if !list.is_empty() {
            song.scenes = list.iter().enumerate().map(|(i, s)| read_scene(*s, i)).collect();
        }
    }
    let tracks = child(live, "Tracks").ok_or("Not a Live Set (no tracks in it)")?;
    // the file's track ids, to rebuild the groups
    let mut id_to_uid: Vec<(String, u64)> = vec![];
    let mut group_of: Vec<(usize, String)> = vec![];
    let mut returns: Vec<Track> = vec![];
    let count = tracks.children().filter(|c| c.is_element()).count();
    if count > MAX_TRACKS {
        return Err(format!("This Live Set has {count} tracks; AbleCraft opens Sets with up to {MAX_TRACKS}."));
    }
    for tn in tracks.children().filter(|c| c.is_element()) {
        let tag = tn.tag_name().name();
        let (kind, is_group, is_return) = match tag {
            "MidiTrack" => (TrackKind::Midi, false, false),
            "AudioTrack" => (TrackKind::Audio, false, false),
            "GroupTrack" => (TrackKind::Audio, true, false),
            "ReturnTrack" => (TrackKind::Return, false, true),
            _ => continue,
        };
        let uid = song.uid();
        let name = short_name(child(tn, "Name").and_then(|n| val(n, "UserName").filter(|v| !v.is_empty()).or_else(|| val(n, "EffectiveName"))).unwrap_or("Track"));
        let color = color_of(tn).unwrap_or(CLIP_COLORS[(uid as usize * 5) % CLIP_COLORS.len()]);
        let mut t = Track::new(uid, &name, kind, color);
        t.is_group = is_group;
        if val(tn, "TrackUnfolded") == Some("false") {
            notes.folded.push(uid);
        }
        if let Some(id) = tn.attribute("Id") {
            id_to_uid.push((id.to_string(), uid));
        }
        // the track's own chain (not the ones inside its devices)
        let chain = child(tn, "DeviceChain");
        notes.auto_map.clear();
        if let Some(mixer) = chain.and_then(|c| child(c, "Mixer")) {
            // the mixer's automatable controls
            if let Some(id) = auto_id(mixer, "Volume") {
                notes.auto_map.push((id, AutoTarget::Volume, AutoConv::VolGain));
            }
            if let Some(id) = auto_id(mixer, "Pan") {
                notes.auto_map.push((id, AutoTarget::Pan, AutoConv::Pan));
            }
            if let Some(sends) = child(mixer, "Sends") {
                for (k, h) in sends.children().filter(|c| c.has_tag_name("TrackSendHolder")).enumerate() {
                    if let Some(id) = auto_id(h, "Send") {
                        notes.auto_map.push((id, AutoTarget::Send(k), AutoConv::Linear));
                    }
                }
            }
            if let Some(v) = manual(mixer, "Volume").and_then(|v| fin::<f32>(&v)) {
                t.volume_db = live_gain_db(v);
            }
            if let Some(v) = manual(mixer, "Pan").and_then(|v| fin::<f32>(&v)) {
                t.pan = v.clamp(-1.0, 1.0);
            }
            if manual(mixer, "Speaker").as_deref() == Some("false") {
                t.mute = true;
            }
            // (1: on neither side)
            if num(mixer, "CrossFadeState").is_some_and(|x| x != 1.0) {
                notes.lost.crossfader += 1;
            }
            if let Some(sends) = child(mixer, "Sends") {
                t.sends = sends.children().filter(|c| c.has_tag_name("TrackSendHolder")).map(|h| manual(h, "Send").and_then(|v| fin::<f32>(&v)).map(|v| if v <= 0.000_4 { 0.0 } else { v.clamp(0.0, 1.0) }).unwrap_or(0.0)).collect();
            }
        }
        // armed for recording, and monitoring (In / Auto / Off: the same order as AbleCraft's)
        if let Some(ms) = chain.and_then(|c| child(c, "MainSequencer")) {
            t.arm = child(ms, "Recorder").and_then(|r| val(r, "IsArmed")) == Some("true");
            if let Some(m) = num(ms, "MonitoringEnum") {
                t.monitor = (m as i64).clamp(0, 2) as u8;
            }
        }
        if let Some(c) = chain {
            read_devices(c, &mut t, &mut song, &cx, &mut notes);
        }
        // the arrangement's automation of the controls read above
        t.auto = read_automation(tn, &notes.auto_map, &mut notes.lost);
        // clips: the session slots and the arrangement's own lane (the file also keeps frozen
        // copies and take lanes - earlier takes and comps - which aren't played, so they are
        // left out rather than stacked on top of the real clips)
        let mut slot_i = 0usize;
        for cn in tn.descendants().filter(|d| {
            (d.has_tag_name("MidiClip") || d.has_tag_name("AudioClip"))
                && !has_ancestor(*d, "FreezeSequencer")
                && !has_ancestor(*d, "TakeLanes")
                && (has_ancestor(*d, "ClipSlot") || has_ancestor(*d, "ArrangerAutomation"))
        }) {
            let Some(mut clip) = read_clip(cn, song.tempo, &cx, &mut notes) else { continue };
            if clip.color == [0, 0, 0] {
                clip.color = t.color;
            }
            if has_ancestor(cn, "ClipSlot") {
                // which slot: the ClipSlot element's place among its siblings
                let slot = cn.ancestors().find(|a| a.has_tag_name("ClipSlot") && a.parent().is_some_and(|p| p.has_tag_name("ClipSlotList")));
                let idx = slot.and_then(|s| s.parent().map(|p| p.children().filter(|c| c.has_tag_name("ClipSlot")).position(|c| c == s))).flatten().unwrap_or(slot_i);
                slot_i = idx + 1;
                if t.slots.len() <= idx {
                    if idx >= MAX_SCENES {
                        continue;
                    }
                    t.slots.resize(idx + 1, None);
                }
                t.slots[idx] = Some(clip);
            } else {
                // on the timeline: from CurrentStart to CurrentEnd (song beats), playing the
                // clip from its start marker
                let start = cn.attribute("Time").and_then(fin::<f64>).unwrap_or(0.0);
                let cs = num(cn, "CurrentStart").unwrap_or(start);
                let ce = num(cn, "CurrentEnd").unwrap_or(cs + clip.length);
                // (song positions held to a million beats: past that a clip would freeze the views)
                let cs = cs.clamp(0.0, 1e6);
                let len = (ce - cs).clamp(0.0625, 1e6);
                // (the offset is how far past its start marker the clip is where it begins: none
                // here - the start marker itself holds the place read from the file, and it was
                // counted twice - #653)
                let offset = 0.0f64;
                let (fi, fo) = if clip.is_audio() { fades(cn, song.tempo, len) } else { (0.0, 0.0) };
                t.arrangement.push(ArrClip { start: cs.max(0.0), len, clip, offset: offset.max(0.0), fade_in: fi, fade_out: fo, fade_in_from: 0.0, fade_out_to: 0.0, chase: false, chase_from: 0.0 });
            }
        }
        // (a return can't be in a group here: only a regular track's link is kept - one kept for
        // a return would point past the tracks, or at the next one)
        if let Some(g) = child(tn, "TrackGroupId").and_then(|g| g.attribute("Value")).filter(|v| *v != "-1" && !is_return) {
            group_of.push((song.tracks.len(), g.to_string()));
        }
        if is_return {
            returns.push(t);
        } else {
            song.tracks.push(t);
        }
    }
    for (ti, gid) in group_of {
        let g = id_to_uid.iter().find(|(id, _)| *id == gid).map(|(_, u)| *u);
        if let Some(t) = song.tracks.get_mut(ti) {
            t.group = g;
        }
    }
    if !returns.is_empty() {
        song.returns = returns;
    }
    if let Some(m) = main {
        let mut mt = song.master.clone();
        mt.devices.clear();
        // (its automation too, as for a track: the mixer's volume and pan, and the lanes its
        // devices' controls get while they are read)
        notes.auto_map.clear();
        let chain = child(m, "DeviceChain");
        if let Some(mixer) = chain.and_then(|c| child(c, "Mixer")) {
            if let Some(id) = auto_id(mixer, "Volume") {
                notes.auto_map.push((id, AutoTarget::Volume, AutoConv::VolGain));
            }
            if let Some(id) = auto_id(mixer, "Pan") {
                notes.auto_map.push((id, AutoTarget::Pan, AutoConv::Pan));
            }
            // (and its tempo: a ramp in the file becomes the tempo lane)
            if let Some(id) = auto_id(mixer, "Tempo") {
                notes.auto_map.push((id, AutoTarget::Tempo, AutoConv::Tempo));
            }
            // its level and pan, as a track's: Main always opened at 0 dB and centre, and the
            // whole mix played louder than in Live (#743)
            if let Some(v) = manual(mixer, "Volume").and_then(|v| fin::<f32>(&v)) {
                mt.volume_db = live_gain_db(v);
            }
            if let Some(v) = manual(mixer, "Pan").and_then(|v| fin::<f32>(&v)) {
                mt.pan = v.clamp(-1.0, 1.0);
            }
        }
        if let Some(c) = chain {
            read_devices(c, &mut mt, &mut song, &cx, &mut notes);
        }
        mt.auto = read_automation(m, &notes.auto_map, &mut notes.lost);
        song.master = mt;
    }
    if song.tracks.is_empty() {
        return Err("This Set has no tracks AbleCraft can read".into());
    }
    // every track has a slot for every scene, and the scenes reach the last clip
    let rows = song.tracks.iter().map(|t| t.slots.len()).max().unwrap_or(0).max(song.scenes.len());
    while song.scenes.len() < rows {
        let n = song.scenes.len() + 1;
        song.scenes.push(Scene::new(n.to_string()));
    }
    let n_ret = song.returns.len();
    for t in song.tracks.iter_mut() {
        t.slots.resize(rows, None);
        t.sends.resize(n_ret, 0.0);
        t.sort_lane();
    }
    song.sanitize();
    notes.tidy();
    Ok((song, notes))
}

/// The devices in a track's chain (racks opened up), as AbleCraft devices.
fn read_devices(chain: roxmltree::Node, t: &mut Track, song: &mut Song, cx: &Ctx, notes: &mut AlsNotes) {
    // the chain's own device list: DeviceChain > DeviceChain > Devices (newer) or
    // DeviceChain > Devices
    let list = child(chain, "DeviceChain").and_then(|c| child(c, "Devices")).or_else(|| child(chain, "Devices"));
    let Some(list) = list else { return };
    for dn in list.children().filter(|c| c.is_element()) {
        read_device(dn, t, song, cx, notes, 0);
    }
}

fn read_device(dn: roxmltree::Node, t: &mut Track, song: &mut Song, cx: &Ctx, notes: &mut AlsNotes, depth: usize) {
    let tag = dn.tag_name().name();
    if NOT_DEVICES.contains(&tag) || depth > 6 {
        return;
    }
    if RACKS.contains(&tag) {
        // a rack: one of AbleCraft's racks, each of the file's chains a chain of it (with its
        // own devices, level, pan, on/off, solo and chain-select zone) and its macros' settings
        let Some(mut rk) = song.device("rack") else { return };
        if child(dn, "On").and_then(|o| child(o, "Manual")).and_then(|m| m.attribute("Value")) == Some("false") {
            rk.on = false;
        }
        if let Some(n) = child(dn, "UserName").and_then(|n| n.attribute("Value")).filter(|v| !v.is_empty()) {
            rk.preset = short_name(n);
        }
        let mut chains = vec![];
        let mut maps = vec![];
        let mut far = std::collections::BTreeSet::new();
        for b in rack_branches(dn) {
            let mut holder = Track::new(0, "", TrackKind::Midi, [0, 0, 0]);
            for inner in branch_devices(b) {
                let before = holder.devices.len();
                // (past the eighth: AbleCraft's racks have eight - #1529)
                far.extend(macros_on(inner, 8));
                read_device(inner, &mut holder, song, cx, notes, depth + 1);
                // the controls of it the rack's macros move
                if holder.devices.len() == before + 1 {
                    maps.extend(macro_maps_of(inner, &holder.devices[before], chains.len(), before));
                }
            }
            let mix = branch_mix(b);
            let mut ch = Chain { name: branch_name(b, "Chain"), devices: holder.devices, vol_db: mix.vol, pan: mix.pan, mute: mix.mute, solo: mix.solo, ..Default::default() };
            // the chain-select zone (0..127)
            if let Some((lo, hi)) = midi_range(b, "BranchSelectorRange") {
                (ch.sel_lo, ch.sel_hi) = (lo, hi);
            }
            // the keys and velocities it answers to: a key split played all its chains on every
            // key (#1344)
            let zone = |tag: &str| child(b, "ZoneSettings").and_then(|z| midi_range(z, tag)).or_else(|| midi_range(b, tag));
            if let Some((lo, hi)) = zone("KeyRange") {
                (ch.key_lo, ch.key_hi) = (lo, hi);
            }
            if let Some((lo, hi)) = zone("VelocityRange") {
                (ch.vel_lo, ch.vel_hi) = (lo.max(1), hi.max(1));
            }
            chains.push(ch);
        }
        rk.chains = chains;
        rk.macro_maps = maps;
        if !far.is_empty() {
            let which: Vec<String> = far.iter().map(usize::to_string).collect();
            notes.skipped_devices.push(format!("a rack's Macro {} and what it moves (AbleCraft's racks have eight)", which.join(", ")));
        }
        // the first eight macros' settings (the same 0-127 travel as AbleCraft's)
        // and the chain selector; each of these follows its automation in the file too
        // (round 144: a macro's envelope moves the macro, and so whatever it is mapped to)
        let rk_params = crate::fx4::RACK_INFO.params;
        let mut keys: Vec<(String, String)> = (0..8).map(|k| (format!("MacroControls.{k}"), format!("macro{}", k + 1))).collect();
        keys.push(("ChainSelector".into(), "chain_sel".into()));
        for (key, id) in keys {
            if let Some(v) = manual(dn, &key).and_then(|v| fin::<f32>(&v)) {
                rk.set(&id, v.clamp(0.0, 127.0));
            }
            if let (Some(aid), Some((k, pi))) = (auto_id(dn, &key), rk_params.iter().enumerate().find(|(_, p)| p.id == id)) {
                notes.auto_map.push((aid, AutoTarget::Device { dev: rk.uid, param: k as u8 }, AutoConv::Param(Conv::Scale(1.0), pi)));
            }
        }
        t.devices.push(rk);
        return;
    }
    let Some(&(_, kind)) = DEVICE_MAP.iter().find(|(k, _)| *k == tag) else {
        if tag == "PluginDevice" || tag == "AuPluginDevice" {
            let (name, vst3) = plugin_name(dn);
            // the same plug-in, if a scan here found it (by name; the VST3 one first for a VST3)
            let found = if cx.load { crate::plugins::saved_list().and_then(|list| match_plugin(&name, vst3, &list)) } else { None };
            match found.and_then(|id| song.device(&id)) {
                Some(mut pd) => {
                    if child(dn, "On").and_then(|o| child(o, "Manual")).and_then(|m| m.attribute("Value")) == Some("false") {
                        pd.on = false;
                    }
                    t.devices.push(pd);
                }
                None => notes.skipped_devices.push(format!("{name} (plug-in)")),
            }
        } else if tag.starts_with("MxDevice") {
            // a Max device: AbleCraft's own one of the same name where it has one (the Set's
            // values where they mean the same thing; what it modulated is not kept)
            let name = max_device_name(dn);
            match max_equivalent(&name).and_then(|k| song.device(k)) {
                Some(mut md) => {
                    for (from, to) in max_params(&name) {
                        if let Some(v) = mxd_param(dn, from) {
                            md.set(to, v);
                        }
                    }
                    if child(dn, "On").and_then(|o| child(o, "Manual")).and_then(|m| m.attribute("Value")) == Some("false") {
                        md.on = false;
                    }
                    t.devices.push(md);
                }
                None => notes.skipped_devices.push(format!("{name} (Max device)")),
            }
        } else {
            notes.skipped_devices.push(tag.to_string());
        }
        return;
    };
    // (a Sampler with several samples - keys, velocities - is a Multi Sampler with a zone for each:
    // the one at middle C played over the whole keyboard - #1347)
    let (parts, off) = if kind == "sampler" { selected(dn, sample_parts(dn)) } else { (vec![], 0) };
    if off > 0 {
        notes.skipped_devices.push(format!("{off} sample layer{} of a Sampler its sample selector isn't on", if off > 1 { "s" } else { "" }));
    }
    let kind = if parts.len() > 1 { "multi_sampler" } else { kind };
    let Some(mut d) = song.device(kind) else {
        notes.skipped_devices.push(tag.to_string());
        return;
    };
    if child(dn, "On").and_then(|o| child(o, "Manual")).and_then(|m| m.attribute("Value")) == Some("false") {
        d.on = false;
    }
    if let Some(n) = child(dn, "UserName").and_then(|n| n.attribute("Value")).filter(|v| !v.is_empty()) {
        d.preset = short_name(n);
    }
    apply_settings(dn, tag, &mut d, notes);
    match kind {
        "auto_filter" => {
            // a band-pass, notch or morph filter keeps its circuit in a field of its own
            let ty = d.get("type").unwrap_or(0.0) as usize;
            if (2..=4).contains(&ty)
                && let Some(v) = child(dn, "CircuitBpNoMo").and_then(|c| child(c, "Manual")).and_then(|m| m.attribute("Value")).and_then(fin::<f32>) {
                    d.set("circuit", v);
                }
        }
        "drum_kit" => {
            if cx.load {
                let (pads, missing) = crate::library::rack_pads(dn, cx.dir, cx.places);
                d.pads = pads;
                notes.missing_samples.extend(missing);
            }
            // each pad's own effects: whatever its chain holds besides the sample player
            // (the rack's own pads, with their own notes: not a drum rack's inside a pad - #716)
            let branches = crate::library::own_drum_branches(dn);
            // (a Drum Kit has no macros: what those of the file's rack moved stays where it is, and is
            // said - #1596)
            let moved: std::collections::BTreeSet<usize> = branches.iter().flat_map(|b| branch_devices(*b)).flat_map(|n| macros_on(n, 0)).collect();
            if !moved.is_empty() {
                let which: Vec<String> = moved.iter().map(usize::to_string).collect();
                notes.skipped_devices.push(format!("a Drum Rack's Macro {} and what it moves", which.join(", ")));
            }
            notes.lost.kit_returns += child(dn, "ReturnBranches").map_or(0, |r| r.children().filter(|c| c.is_element()).count());
            let mut mixes = vec![PadMix::default(); crate::fx::KIT_PADS];
            let noted: Vec<(roxmltree::Node, i32)> = branches.into_iter().filter_map(|b| Some((b, crate::library::branch_note(b)?))).filter(|(_, n)| (0..128).contains(n)).collect();
            for &(b, note) in &noted {
                let name = branch_name(b, "Pad");
                // (a pad plays one sample: the first chain with one on its note, as `rack_pads` has it.
                // The others are said: their sample went to an unrelated pad, and their effects on
                // this one - #1436)
                let mut same = noted.iter().filter(|(_, n)| *n == note).map(|(b, _)| *b);
                let first = same.clone().next();
                let plays = same.find(|b| crate::library::branch_sample(*b).is_some()).or(first);
                if plays != Some(b) {
                    let on = plays.map(|p| branch_name(p, "Pad")).unwrap_or_default();
                    notes.skipped_devices.push(format!("{name} (another layer on the drum pad {on})"));
                    continue;
                }
                // (the pad's own level, pan, on/off, solo and choke group: a hi-hat turned down and a
                // muted pad played at full level - #1348)
                if let Some(i) = (note as usize).checked_sub(crate::fx::KIT_BASE_NOTE as usize).filter(|i| *i < mixes.len()) {
                    let choke = crate::library::own_in_branch(b, "ChokeGroup").and_then(|c| c.attribute("Value")).and_then(fin::<f64>).unwrap_or(0.0);
                    let mix = branch_mix(b);
                    // (and its sampler's own level and pan on top: every pad was as loud - #1770)
                    let (vol, pan) = pad_level(b);
                    let vol = if mix.vol <= -70.0 || vol <= -70.0 { -70.0 } else { (mix.vol + vol).clamp(-70.0, 12.0) };
                    mixes[i] = PadMix { choke: choke.clamp(0.0, 16.0) as u8, tune: pad_pitch(b).clamp(-48.0, 48.0), vol, pan: (mix.pan + pan).clamp(-1.0, 1.0), ..mix };
                }
                let mut dropped = vec![];
                if let Some(dn) = pad_sampler(b) {
                    dropped.extend(shaped(dn).into_iter().map(String::from));
                }
                let mut holder = Track::new(0, "", TrackKind::Midi, [0, 0, 0]);
                for inner in branch_devices(b) {
                    let t = inner.tag_name().name();
                    let more = sample_parts(inner).len().saturating_sub(1);
                    if more > 0 && matches!(t, "OriginalSimpler" | "MultiSampler") {
                        dropped.push(format!("{more} more sample{}", if more > 1 { "s" } else { "" }));
                    }
                    if matches!(t, "OriginalSimpler" | "MultiSampler" | "DrumCell" | "DrumSampler") || NOT_DEVICES.contains(&t) {
                        if matches!(t, "DrumCell" | "DrumSampler") {
                            notes.lost.drum_samplers += 1;
                        }
                        // (a pad plays the whole of its sample - #1434)
                        let on_pad = (note as usize).checked_sub(crate::fx::KIT_BASE_NOTE as usize).and_then(|i| d.pads.get(i)?.as_ref());
                        if plays_slices(inner) {
                            dropped.push(SLICES.into());
                        }
                        if sample_parts(inner).first().is_some_and(|p| is_cropped(*p, on_pad)) {
                            dropped.push("a cropped or looped sample's start, end and loop".into());
                        }
                        continue;
                    }
                    read_device(inner, &mut holder, song, cx, notes, depth + 1);
                }
                // (a pad plays one sample through audio effects: what else is on it is said)
                let devices = pad_effects(holder.devices, &mut dropped);
                notes.skipped_devices.extend(dropped.into_iter().map(|x| format!("{x} (on the drum pad {name})")));
                if !devices.is_empty() {
                    d.chains.push(Chain { name, devices, key_lo: note as u8, key_hi: note as u8, ..Default::default() });
                }
            }
            if mixes.iter().any(|m| *m != PadMix::default()) {
                d.pad_mix = mixes;
            }
        }
        "multi_sampler" => {
            // (a zone's loop goes forward only: one back and forth jumps at its end - #1595)
            let back = parts.iter().filter(|p| child(**p, "SustainLoop").and_then(|l| num(l, "Mode")) == Some(2.0)).count();
            if back > 0 {
                notes.skipped_devices.push(format!("the back-and-forth loop of {back} sample{} of a Sampler (forward instead)", if back > 1 { "s" } else { "" }));
            }
            for p in parts {
                if let Some(a) = p.descendants().find(|x| x.has_tag_name("SampleRef")).and_then(|sr| cx.sample_or_path(sr, notes)) {
                    let mut z = sample_zone(p, a);
                    // (the device's cents, which the Multi Sampler has no control for; its semitones are on its
                    // Transpose, which came twice - #1769)
                    z.tune += (device_pitch(dn) - device_semitones(dn)) * 100.0;
                    d.zones.push(z);
                }
            }
        }
        "sampler" => {
            // its one part's sample, played from its own root key
            let part = parts.first().copied();
            let src = part.and_then(|p| p.descendants().find(|x| x.has_tag_name("SampleRef"))).or_else(|| dn.descendants().find(|x| x.has_tag_name("SampleRef")));
            if let Some(sr) = src {
                d.sample = cx.sample_or_path(sr, notes);
            }
            if let Some(p) = part {
                notes.skipped_devices.extend(sampler_part(&mut d, p).into_iter().map(str::to_string));
            }
            if plays_slices(dn) {
                notes.skipped_devices.push(SLICES.into());
            }
        }
        "tempo_echo" if tag == "Delay" => {
            if let Some(why) = synced_delay(dn, &mut d, song.tempo) {
                notes.skipped_devices.push(why);
            }
        }
        _ => {}
    }
    t.devices.push(d);
}

/// The original's Delay at `dn` whose synced times AbleCraft's can't have: a side of 5 sixteenths,
/// which its list hasn't got (#1439), or one side synced and the other in ms, where it has one switch
/// for both (#1528). Each synced side is as long at the Set's `tempo`, in ms. Gives what the notes
/// say of it.
fn synced_delay(dn: roxmltree::Node, d: &mut Device, tempo: f64) -> Option<String> {
    const LONGEST_MS: f64 = 2_000.0;
    let steps = |side: &str| manual(dn, &format!("DelayLine_SyncedSixteenth{side}")).and_then(|v| fin::<f64>(&v)).and_then(|v| DELAY_SIXTEENTHS.get(v.max(0.0) as usize).copied());
    let on = |side: &str| manual(dn, &format!("DelayLine_Sync{side}")).map(|v| v == "true");
    let link = d.get("link") == Some(1.0);
    let l_on = d.get("sync") == Some(1.0);
    let r_on = if link { l_on } else { on("R").unwrap_or(l_on) };
    let l = steps("L").filter(|_| l_on);
    let r = if link { l } else { steps("R").or_else(|| steps("L")).filter(|_| r_on) };
    let mixed = l_on != r_on;
    if !mixed && l != Some(5.0) && r != Some(5.0) {
        return None;
    }
    let ms = |s: f64| s / 4.0 * 60_000.0 / tempo;
    let most = l.into_iter().chain(r).map(ms).fold(0.0, f64::max);
    // (past what the times reach, the nearest choice stays)
    if !mixed && most > LONGEST_MS {
        return Some("a Delay's 5/16 time (1/4 instead)".into());
    }
    d.set("sync", 0.0);
    for (id, side) in [("time_l", l), ("time_r", r)] {
        if let Some(s) = side {
            d.set(id, ms(s).min(LONGEST_MS) as f32);
        }
    }
    let held = if most > LONGEST_MS { ", 2 s at most" } else { "" };
    Some(if mixed { format!("a Delay with one side synced (in ms instead, at the Set's tempo{held})") } else { "a Delay's synced 5/16 time (in ms instead, at the Set's tempo)".into() })
}

/// The macros, from the one after the `first` ones on, that move a control of device `dn` itself (not of
/// one inside it).
fn macros_on(dn: roxmltree::Node, first: u8) -> Vec<usize> {
    let own = |n: &roxmltree::Node| n.ancestors().take_while(|a| *a != dn).all(|a| !a.has_tag_name("Branches"));
    let mapped = dn.descendants().filter(|n| n.has_tag_name("KeyMidi") && num(*n, "Channel") == Some(16.0)).filter(own);
    mapped.filter_map(|n| num(n, "NoteOrController")).filter(|m| (first as f64..128.0).contains(m)).map(|m| m as usize + 1).collect()
}

/// Chain `b`'s level, pan, on/off and solo, from its mixer.
fn branch_mix(b: roxmltree::Node) -> PadMix {
    let mixer = branch_mixer(b);
    let of = |tag: &str, or: f32| mixer.and_then(|m| manual(m, tag)).and_then(|v| fin::<f32>(&v)).unwrap_or(or);
    PadMix {
        vol: live_gain_db(of("Volume", 1.0)),
        pan: of("Panorama", 0.0).clamp(-1.0, 1.0),
        mute: mixer.and_then(|m| manual(m, "Speaker")).as_deref() == Some("false"),
        solo: val(b, "IsSoloed") == Some("true"),
        ..Default::default()
    }
}

/// The Simpler or Sampler on drum pad `b`.
fn pad_sampler<'a, 'i>(b: roxmltree::Node<'a, 'i>) -> Option<roxmltree::Node<'a, 'i>> {
    b.descendants().find(|d| matches!(d.tag_name().name(), "OriginalSimpler" | "MultiSampler"))
}

/// The level (dB) and pan of drum pad `b`'s sampler, its sample's own in them.
fn pad_level(b: roxmltree::Node) -> (f32, f32) {
    let Some(dn) = pad_sampler(b) else { return (0.0, 0.0) };
    let (vol, pan) = (setting(dn, "VolumeAndPan/Volume").unwrap_or(0.0), setting(dn, "VolumeAndPan/Panorama").unwrap_or(0.0).clamp(-1.0, 1.0));
    let Some(p) = sample_parts(dn).first().copied() else { return (vol, pan) };
    let z = sample_zone(p, AudioRef { path: String::new(), data: None });
    (if z.gain_db <= -70.0 { -70.0 } else { vol + z.gain_db }, pan + z.pan)
}

/// What a drum pad has no place for of its sampler `dn`: a volume envelope and a filter that do something.
fn shaped(dn: roxmltree::Node) -> Vec<&'static str> {
    let env = |tag: &str| setting(dn, &format!("VolumeAndPan/Envelope/{tag}"));
    let mut out = vec![];
    // (times in ms, the level 0..1)
    if env("AttackTime").is_some_and(|ms| ms > 2.0) || env("SustainLevel").is_some_and(|v| v < 0.99) {
        out.push("a sampler's volume envelope");
    }
    let filter = child(dn, "Filter").filter(|f| manual(*f, "IsOn").as_deref() == Some("true"));
    if filter.is_some_and(|f| f.descendants().any(|n| n.has_tag_name("Freq") && child(n, "Manual").and_then(|m| m.attribute("Value")).and_then(fin::<f32>).is_some_and(|hz| hz < 18_000.0))) {
        out.push("a sampler's filter");
    }
    out
}

/// How far drum pad `b`'s sampler moves its sample from its own pitch, in semitones: its Transpose, the
/// sample's Detune, and the note the pad sends it against the sample's root key.
fn pad_pitch(b: roxmltree::Node) -> f32 {
    let Some(dn) = pad_sampler(b) else { return 0.0 };
    let Some(p) = sample_parts(dn).first().copied() else { return device_pitch(dn) };
    let z = sample_zone(p, AudioRef { path: String::new(), data: None });
    // (with no note given, the one its sample is at its own pitch on)
    let sent = crate::library::own_in_branch(b, "SendingNote").and_then(|n| n.attribute("Value")).and_then(fin::<f32>).unwrap_or(z.root as f32);
    device_pitch(dn) + z.tune / 100.0 + (sent - z.root as f32) * z.track / 100.0
}

/// Whether part `p` plays less than its whole sample `a`, or loops.
fn is_cropped(p: roxmltree::Node, a: Option<&AudioRef>) -> bool {
    let a = a.cloned().unwrap_or(AudioRef { path: String::new(), data: None });
    let frames = part_frames(p, &a);
    let z = sample_zone(p, a);
    z.start > 0 || z.looped || (z.end > 0 && frames.is_some_and(|n| (z.end as f64) < n))
}

/// What a drum pad keeps of its devices: the audio effects, and of a rack around its sampler the
/// ones beside the sampler. A synth, a MIDI effect or a rack's other chains can't be on a pad: named
/// in `dropped`, as they went without a word (#1234).
fn pad_effects(devices: Vec<Device>, dropped: &mut Vec<String>) -> Vec<Device> {
    // (the sample itself is the pad's: `rack_pads`)
    let sampler = |d: &Device| matches!(d.kind.as_str(), "sampler" | "multi_sampler");
    fn plays(d: &Device, sampler: &dyn Fn(&Device) -> bool) -> bool {
        sampler(d) || d.chains.iter().any(|c| c.devices.iter().any(|d| plays(d, sampler)))
    }
    let mut out = vec![];
    for mut d in devices {
        if d.is_rack() && d.is_instrument() {
            let mine = d.chains.iter().position(|c| c.devices.iter().any(|d| plays(d, &sampler)));
            for (k, c) in std::mem::take(&mut d.chains).into_iter().enumerate() {
                if Some(k) == mine {
                    out.extend(pad_effects(c.devices, dropped));
                } else {
                    dropped.extend(c.devices.iter().map(Device::display_name));
                }
            }
        } else if d.is_instrument() || crate::fx::is_midi_fx(&d.kind) {
            if !sampler(&d) {
                dropped.push(d.display_name());
            }
        } else {
            out.push(d);
        }
    }
    out
}

/// The settings in [`PARAM_MAP`] for the file's device `tag`, by their names on AbleCraft's `kind`
/// (the Multi Sampler has the Sampler's, its velocity under a name of its own).
fn settings_of(tag: &str, kind: &str) -> Vec<(&'static str, &'static str, Conv)> {
    let multi = kind == "multi_sampler";
    PARAM_MAP.iter().filter(|m| m.0 == tag).map(|&(_, key, id, conv)| (key, if multi && id == "velocity" { "vel_sens" } else { id }, conv)).collect()
}

/// The device's settings the reader knows how to carry: Dry/Wet on every device that has a
/// 0-100 % mix, and the ones in [`PARAM_MAP`].
fn apply_settings(dn: roxmltree::Node, tag: &str, d: &mut Device, notes: &mut AlsNotes) {
    let info = crate::fx::info(&d.kind);
    let range = |id: &str| info.and_then(|i| i.params.iter().find(|p| p.id == id)).map(|p| (p.min, p.max));
    // a mapped control's automation, if the file has any
    let duid = d.uid;
    let mut follow = |key: &str, id: &str, conv: Conv| {
        if let (Some(aid), Some(info)) = (auto_id(dn, key), info)
            && let Some((k, pi)) = info.params.iter().enumerate().find(|(_, p)| p.id == id) {
                notes.auto_map.push((aid, AutoTarget::Device { dev: duid, param: k as u8 }, AutoConv::Param(conv, pi)));
            }
    };
    if let (Some(v), Some((lo, hi))) = (manual(dn, "DryWet").and_then(|v| fin::<f32>(&v)), range("mix"))
        && lo == 0.0 && hi == 100.0 {
            d.set("mix", (v * 100.0).clamp(0.0, 100.0));
            follow("DryWet", "mix", Conv::Scale(100.0));
        }
    for (key, id, conv) in settings_of(tag, &d.kind) {
        follow(key, id, conv);
        let (Some(raw), Some((lo, hi))) = (manual(dn, key), range(id)) else { continue };
        let v = match raw.as_str() {
            "true" => 1.0,
            "false" => 0.0,
            r => match fin::<f32>(r) {
                Some(v) => v,
                None => continue,
            },
        };
        let x = conv_value(conv, v, lo);
        d.set(id, x.clamp(lo, hi));
    }
    // a crackle turned all the way down is no crackle at all
    if tag == "Vinyl" && manual(dn, "CracleVolume").and_then(|v| fin::<f32>(&v)).is_some_and(|v| v <= 1e-4) {
        d.set("crackle", 0.0);
    }
}

/// A file value in AbleCraft's units (`lo`: the setting's lowest, for silence in dB).
fn conv_value(conv: Conv, v: f32, lo: f32) -> f32 {
    match conv {
        Conv::Scale(f) => v * f,
        Conv::Switch => v,
        Conv::NoteHz => 440.0 * 2f32.powf((v - 69.0) / 12.0),
        Conv::Table(t) => t.get(v.round().max(0.0) as usize).copied().unwrap_or(0.0),
        Conv::GainDb => {
            if v <= 1e-4 {
                lo
            } else {
                20.0 * v.log10()
            }
        }
    }
}

/// The macro mappings onto one device in a rack's chain (`chain`, `dev`), as the file keeps
/// them: a mapped control carries a `KeyMidi` on channel 16 whose number is the macro, and its
/// `MidiControllerRange` is the mapping's Min and Max in the control's own units (found in the
/// person's Set, round 144). Only the controls AbleCraft carries over are taken; a rack inside
/// the rack has its macros and chain selector mapped the same way.
fn macro_maps_of(node: roxmltree::Node, d: &Device, chain: usize, dev: usize) -> Vec<MacroMap> {
    let Some(info) = d.info() else { return vec![] };
    let tag = node.tag_name().name();
    // (file control, AbleCraft control, how its values convert)
    let mut keys: Vec<(String, &str, Conv)> = vec![];
    if d.is_rack() {
        for k in 0..8 {
            keys.push((format!("MacroControls.{k}"), ["macro1", "macro2", "macro3", "macro4", "macro5", "macro6", "macro7", "macro8"][k], Conv::Scale(1.0)));
        }
        keys.push(("ChainSelector".into(), "chain_sel", Conv::Scale(1.0)));
    } else {
        if info.params.iter().any(|p| p.id == "mix" && p.min == 0.0 && p.max == 100.0) {
            keys.push(("DryWet".into(), "mix", Conv::Scale(100.0)));
        }
        for (key, id, conv) in settings_of(tag, &d.kind) {
            keys.push((key.to_string(), id, conv));
        }
    }
    let mut out = vec![];
    for (key, id, conv) in keys {
        let Some(ctl) = path_child(node, &key) else { continue };
        let Some(km) = child(ctl, "KeyMidi") else { continue };
        if num(km, "Channel") != Some(16.0) {
            continue;
        }
        let Some(mac) = num(km, "NoteOrController").filter(|m| (0.0..8.0).contains(m)) else { continue };
        let Some((param, pi)) = info.params.iter().enumerate().find(|(_, p)| p.id == id) else { continue };
        let norm = |v: f64| AutoConv::Param(conv, pi).norm(v as f32);
        let (lo, hi) = match child(ctl, "MidiControllerRange") {
            Some(r) => (num(r, "Min").map(norm).unwrap_or(0.0), num(r, "Max").map(norm).unwrap_or(1.0)),
            None => (0.0, 1.0),
        };
        out.push(MacroMap { mac: mac as u8, chain, dev, param, lo, hi });
    }
    out
}

/// A Max device's name: the last folder (or file) of the patch it was made from.
fn max_device_name(dn: roxmltree::Node) -> String {
    dn.descendants()
        .filter(|d| d.has_tag_name("RelativePath") || d.has_tag_name("Path"))
        .filter_map(|d| d.attribute("Value"))
        .find(|v| v.contains('/') || v.contains('\\'))
        .and_then(|v| v.split(['/', '\\']).rev().find(|p| !p.is_empty() && *p != "Ableton Folder Info"))
        .map(|p| p.trim_end_matches(".amxd").to_string())
        .unwrap_or_else(|| "Max device".into())
}

/// AbleCraft's own device for a Max device of this name, if it has one.
fn max_equivalent(name: &str) -> Option<&'static str> {
    match name {
        "Envelope Follower" => Some("mod_env"),
        "Expression Control" => Some("mod_expr"),
        "LFO" => Some("mod_lfo"),
        _ => None,
    }
}

/// The Max device's values that mean the same as one of AbleCraft's controls (rise and fall
/// times in ms, the amount in percent), as (name in the file, AbleCraft's control).
fn max_params(name: &str) -> &'static [(&'static str, &'static str)] {
    match name {
        "Envelope Follower" => &[("Rise", "rise"), ("Fall", "fall")],
        "Expression Control" => &[("Smoothing Rise 1", "rise"), ("Modulation Amount 1", "depth")],
        _ => &[],
    }
}

/// A Max device's saved value by its name.
fn mxd_param(dn: roxmltree::Node, name: &str) -> Option<f32> {
    dn.descendants()
        .filter(|d| d.is_element() && d.tag_name().name().starts_with("MxD") && d.tag_name().name().ends_with("Parameter"))
        .find(|d| child(*d, "Name").and_then(|n| n.attribute("Value")) == Some(name))
        .and_then(|d| child(d, "Timeable").and_then(|t| child(t, "Manual")).or_else(|| d.descendants().find(|x| x.has_tag_name("Manual"))))
        .and_then(|m| m.attribute("Value"))
        .and_then(fin::<f32>)
}

/// A plug-in device's name in the file, and whether it is a VST3.
fn plugin_name(dn: roxmltree::Node) -> (String, bool) {
    let vst3 = dn.descendants().find(|d| d.has_tag_name("Vst3PluginInfo"));
    let from = |n: roxmltree::Node, tags: &[&str]| n.descendants().find(|d| tags.iter().any(|t| d.has_tag_name(*t))).and_then(|d| d.attribute("Value")).filter(|v| !v.is_empty()).map(str::to_string);
    let name = vst3
        .and_then(|v| from(v, &["Name"]))
        .or_else(|| from(dn, &["PlugName", "Name"]))
        .unwrap_or_else(|| "plug-in".into());
    (name, vst3.is_some())
}

/// The id of an installed plug-in with this name (letter case and spaces aside), the VST3
/// version first for a VST3, else whichever is found.
pub fn match_plugin(name: &str, vst3: bool, list: &[crate::plugins::PluginEntry]) -> Option<String> {
    let norm = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let want = norm(name);
    if want.is_empty() {
        return None;
    }
    let same: Vec<&crate::plugins::PluginEntry> = list.iter().filter(|e| norm(&e.name) == want).collect();
    same.iter().find(|e| (e.format == "VST3") == vst3).or(same.first()).map(|e| e.id.clone())
}

fn file_name(abs: &Option<String>, rel: &Option<String>) -> String {
    abs.as_deref().or(rel.as_deref()).unwrap_or("?").rsplit(['/', '\\']).next().unwrap_or("?").to_string()
}

/// An audio clip's Transpose and Detune, held to what its controls reach.
fn file_pitch(cn: roxmltree::Node) -> (f32, f32) {
    let v = |tag: &str, most: f32| num(cn, tag).map_or(0.0, |p| (p as f32).clamp(-most, most));
    (v("PitchCoarse", 48.0), v("PitchFine", 50.0))
}

/// The beats a second of an unwarped audio clip's file lasts at `tempo`: fewer the higher it is
/// transposed, which plays it faster (its times were counted as if it played at its own speed,
/// and it started elsewhere - #1235).
fn unwarped_beats(cn: roxmltree::Node, tempo: f64) -> f64 {
    let (coarse, fine) = file_pitch(cn);
    tempo / 60.0 / 2f64.powf((coarse as f64 + fine as f64 / 100.0) / 12.0)
}

/// Whether a clip's follow action `f` does something: switched on, or - in older files, which have no switch -
/// with an action that isn't none.
fn follows_on(f: roxmltree::Node) -> bool {
    match val(f, "FollowActionEnabled") {
        Some(on) => on == "true",
        None => ["A", "B"].iter().any(|k| num(f, &format!("FollowAction{k}")).is_some_and(|a| a > 0.0) && num(f, &format!("FollowChance{k}")).is_some_and(|c| c > 0.0)),
    }
}

/// One clip. Times are in beats; an audio clip that isn't warped keeps its times in seconds
/// in the file, so they are turned into beats at the Set's tempo and the clip's own speed.
fn read_clip(cn: roxmltree::Node, tempo: f64, cx: &Ctx, notes: &mut AlsNotes) -> Option<Clip> {
    let name = short_name(val(cn, "Name").unwrap_or(""));
    let color = color_of(cn).unwrap_or([0, 0, 0]);
    let audio = cn.has_tag_name("AudioClip");
    let warped = !audio || val(cn, "IsWarped") != Some("false");
    let per = unwarped_beats(cn, tempo);
    let to_beats = |v: f64| if warped { v } else { v * per };
    let lp = child(cn, "Loop");
    // (a value that isn't a number, or is past a million beats, is left out: the sums below
    // must stay finite)
    let lnum = |tag: &str| lp.and_then(|l| num(l, tag)).map(to_beats).filter(|v| v.is_finite() && v.abs() <= 1e6);
    let loop_on = lp.and_then(|l| val(l, "LoopOn")) != Some("false");
    // the file's clip region (checked on the person's own Set): LoopStart..LoopEnd is the
    // loop when looping, else the start and end markers; StartRelative moves the start marker
    // into the loop. Times can be negative (a clip starting before its audio's first beat), so
    // the whole clip is moved later by `shift` and the audio starts that much later inside it.
    let ls = lnum("LoopStart").unwrap_or(0.0);
    let le = lnum("LoopEnd").unwrap_or(ls + 4.0).max(ls + 0.0625);
    let start_rel = if loop_on { lnum("StartRelative").unwrap_or(0.0) } else { 0.0 };
    let first = ls.min(ls + start_rel);
    let shift = (-first).max(0.0);
    let mut c = Clip::midi(&name, color, 4.0);
    c.active = val(cn, "Disabled") != Some("true");
    c.looping = loop_on;
    c.length = le + shift;
    c.loop_start = if loop_on { ls + shift } else { 0.0 };
    // (`max`/`min`, not `clamp`: no bound order can make it panic)
    c.start_marker = (ls + start_rel + shift).min(c.length - 0.0625).max(0.0);
    // launching
    c.launch_mode = match val(cn, "LaunchMode") {
        Some("1") => LaunchMode::Gate,
        Some("2") => LaunchMode::Toggle,
        Some("3") => LaunchMode::Repeat,
        _ => LaunchMode::Trigger,
    };
    c.legato = val(cn, "Legato") == Some("true");
    c.launch_quant = val(cn, "LaunchQuantisation").and_then(|v| v.parse::<i64>().ok()).and_then(quant_beats);
    if audio {
        let sr = cn.descendants().find(|d| d.has_tag_name("SampleRef"))?;
        // a sample that can't be found keeps its clip, silent, with the file's own path (the
        // original shows such clips too); finding the file later brings it back
        let a = cx.sample_or_path(sr, notes)?;
        c.audio = Some(a);
        c.warp = warped;
        if warped {
            // the warp markers (beats against seconds) pin the audio to the clip's beats, the
            // clip's tempo the one it goes on at after the last of them
            let marks: Vec<(f64, f64)> = cn
                .descendants()
                .filter(|d| d.has_tag_name("WarpMarker"))
                .filter_map(|m| Some((fin::<f64>(m.attribute("SecTime")?)?, fin::<f64>(m.attribute("BeatTime")?)?)))
                // (within a million seconds and beats: two huge ones would make the stretch
                // divide infinity by infinity, and send NaN into the mix)
                .filter(|(s, b)| s.abs() <= 1e6 && b.abs() <= 1e6)
                .collect();
            c.warp_bpm = clip_bpm(&marks).unwrap_or(tempo);
            c.warp_markers = warp_pins(&marks, shift, c.warp_bpm);
            c.warp_mode = match val(cn, "WarpMode") {
                Some("0") => 0,
                Some("1") => 1,
                Some("2") => 2,
                Some("3") => 3,
                _ => 4,
            };
        }
        // (held to what a clip's controls reach: a huge gain or pitch would put inf into the mix)
        if let Some(g) = num(cn, "SampleVolume") {
            c.gain_db = if g <= 0.0 { -70.0 } else { ((20.0 * g.log10()) as f32).clamp(-70.0, 24.0) };
        }
        (c.transpose, c.detune) = file_pitch(cn);
    } else {
        c.notes = read_notes(cn, shift);
        for n in &mut c.notes {
            n.start += shift;
        }
    }
    // the clip's envelopes on the track's known controls (volume, pan, sends, effect settings)
    c.envelopes = clip_envelopes(cn, &notes.auto_map, shift, &mut notes.lost);
    // (what a clip has beside, which is said: a clip that went on to the next one played for ever - #1771)
    if child(cn, "FollowAction").is_some_and(follows_on) {
        notes.lost.follow += 1;
    }
    if num(cn, "VelocityAmount").is_some_and(|v| v != 0.0) {
        notes.lost.launch_velocity += 1;
    }
    if child(cn, "GrooveSettings").and_then(|g| num(g, "GrooveId")).is_some_and(|g| g >= 0.0) {
        notes.lost.groove += 1;
    }
    Some(c)
}

/// The beats per minute from one warp marker (seconds, beats) to a later one.
fn bpm_between(a: (f64, f64), b: (f64, f64)) -> Option<f64> {
    let (ds, db) = (b.0 - a.0, b.1 - a.1);
    (ds > 1e-6 && db > 1e-6).then(|| 60.0 * db / ds)
}

/// The one tempo a clip's warp markers restate, from the first to the last, when they do: each lies
/// on that line, and the last two - Live's closing marker comes 1/32 beat after the last pin - go on
/// along it (within 5 ms in 100 beats).
fn steady_bpm(marks: &[(f64, f64)]) -> Option<f64> {
    let (&first, &last) = (marks.first()?, marks.last()?);
    let bpm = bpm_between(first, last)?;
    let on = marks.iter().all(|&(s, b)| ((s - first.0) - (b - first.1) * 60.0 / bpm).abs() < 0.002);
    let tail = marks.len() < 3 || bpm_between(marks[marks.len() - 2], last).is_none_or(|t| (t / bpm - 1.0).abs() < 1e-4);
    (on && tail).then_some(bpm)
}

/// A warped clip's tempo from its warp markers (seconds, beats): the one it goes on at after the last,
/// which is that of the last two - from the first to the last, a clip drifted out of time after the
/// last marker the person had placed (#1432) - or the steady one they restate.
pub fn clip_bpm(marks: &[(f64, f64)]) -> Option<f64> {
    real_bpm(marks).map(clamp_tempo)
}

/// `clip_bpm` as the markers have it, which can lie outside the tempos a clip takes.
fn real_bpm(marks: &[(f64, f64)]) -> Option<f64> {
    let last_two = || marks.windows(2).rev().find_map(|w| bpm_between(w[0], w[1]));
    steady_bpm(marks).or_else(last_two)
}

/// The file's warp markers (seconds, beats) as AbleCraft's pins ([beat, second]) on a clip
/// moved `shift` beats later, with a pin at the clip's start so the time before the audio's
/// first beat stays silent (negative seconds play nothing). Empty when the markers only
/// restate a steady tempo from the audio's start. Where they go on at a tempo a clip can't
/// have (a texture at 10 BPM), a last pin far out keeps the audio at it (#1527).
pub fn warp_pins(marks: &[(f64, f64)], shift: f64, bpm: f64) -> Vec<[f64; 2]> {
    let Some(&(s0, b0)) = marks.first() else { return vec![] };
    let beyond = real_bpm(marks).filter(|b| clamp_tempo(*b) != *b);
    let spb = 60.0 / beyond.unwrap_or(bpm.max(1.0));
    let steady = marks.len() < 2 || steady_bpm(marks).is_some();
    if steady && beyond.is_none() && shift.abs() < 1e-9 && b0.abs() < 1e-9 && s0.abs() < 1e-6 {
        return vec![];
    }
    let all: Vec<[f64; 2]> = marks.iter().map(|&(s, b)| [b + shift, s]).collect();
    let mut pins: Vec<[f64; 2]> = all.iter().copied().filter(|p| p[0] >= 0.0).collect();
    if pins.first().is_none_or(|p| p[0] > 1e-9) {
        // the clip's start: between the markers either side of it when some fell before it
        // (the line through the file's first marker at the average tempo put the audio up to
        // the first kept marker out of time - #608), else on the line through the first two
        let before = all.iter().copied().filter(|p| p[0] < 0.0).max_by(|a, b| a[0].total_cmp(&b[0]));
        let at0 = match (before, pins.first()) {
            (Some(a), Some(b)) if b[0] - a[0] > 1e-9 => a[1] + (0.0 - a[0]) / (b[0] - a[0]) * (b[1] - a[1]),
            (Some(a), _) => a[1] - a[0] * spb,
            (None, _) => s0 - (b0 + shift) * marks.windows(2).find_map(|w| bpm_between(w[0], w[1])).map_or(spb, |b| 60.0 / b),
        };
        pins.insert(0, [0.0, at0]);
    }
    if steady && pins.len() > 2 {
        // a steady stretch needs only its start and its end
        let last = *pins.last().unwrap();
        pins.truncate(1);
        pins.push(last);
    }
    if let (Some(bpm), Some(&[beat, secs])) = (beyond, pins.last()) {
        // (an hour of audio on, and 64 beats at least)
        let on = (bpm * 60.0).clamp(64.0, crate::model::MAX_BEATS / 4.0);
        pins.push([beat + on, secs + on * spb]);
    }
    pins
}

/// The file's launch quantization choices (Global, None, 8 Bars ... 1/32) in beats: None for
/// Global (the clip follows the Set), Some(0) for None.
pub fn quant_beats(q: i64) -> Option<f64> {
    Some(match q {
        0 => return None,
        1 => 0.0,
        2 => 32.0,
        3 => 16.0,
        4 => 8.0,
        5 => 4.0,
        6 => 2.0,
        7 => 4.0 / 3.0,
        8 => 1.0,
        9 => 2.0 / 3.0,
        10 => 0.5,
        11 => 1.0 / 3.0,
        12 => 0.25,
        13 => 1.0 / 6.0,
        14 => 0.125,
        _ => return None,
    })
}

/// An arrangement audio clip's fade lengths, in beats, within the clip's `len` (beats) - the
/// two together no longer than the clip, as when they are dragged in AbleCraft.
/// (Not checked against a real Set yet: that unwarped clips keep their fades in seconds is the
/// importer's own reading, like their times; and the Set's first tempo is used, as for those.)
fn fades(cn: roxmltree::Node, tempo: f64, len: f64) -> (f64, f64) {
    let Some(f) = child(cn, "Fades") else { return (0.0, 0.0) };
    // the file keeps them in seconds for unwarped clips and beats for warped ones (like the
    // clip's own times, `read_clip`); they were read as beats either way, so an unwarped clip's
    // fades came in at 60 / tempo of their length (half at 120 BPM)
    let warped = val(cn, "IsWarped") != Some("false");
    let to_beats = |v: f64| if warped { v } else { v * unwarped_beats(cn, tempo) };
    let len = len.max(0.0);
    let fi = to_beats(num(f, "FadeInLength").unwrap_or(0.0)).max(0.0);
    let fo = to_beats(num(f, "FadeOutLength").unwrap_or(0.0)).max(0.0);
    // (longer than the clip together: both shortened in proportion, so they meet)
    if fi + fo > len && fi + fo > 0.0 {
        let k = len / (fi + fo);
        return (fi * k, fo * k);
    }
    (fi, fo)
}

/// A MIDI clip's notes: each key track holds one pitch and its note events.
/// The clip's notes; `shift` is how far the whole clip is moved later (a clip starting before
/// its beat 0), so a note before 0 is kept when the shift brings it to 0 or later.
fn read_notes(cn: roxmltree::Node, shift: f64) -> Vec<Note> {
    let mut out = vec![];
    // per-note expression, by note id: (lane, [(time from the note's start, value)])
    type Lanes = Vec<(usize, Vec<(f32, f32)>)>;
    let mut exprs: std::collections::HashMap<String, Lanes> = Default::default();
    for list in cn.descendants().filter(|d| d.has_tag_name("PerNoteEventList")) {
        let (Some(id), Some(cc)) = (list.attribute("NoteId"), list.attribute("CC")) else { continue };
        // (seen on the person's Set: -2 is the pitch bend, its values 170.67 a semitone; -1
        // pressure and 74 slide, both 0..127)
        let (lane, scale): (usize, f32) = match cc {
            "-2" => (0, 1.0 / 170.667),
            "74" => (1, 1.0 / 127.0),
            "-1" => (2, 1.0 / 127.0),
            _ => continue,
        };
        let pts: Vec<(f32, f32)> = list
            .descendants()
            .filter(|e| e.has_tag_name("PerNoteEvent"))
            .filter_map(|e| Some((fin::<f32>(e.attribute("TimeOffset")?)?, fin::<f32>(e.attribute("Value")?)? * scale)))
            .collect();
        if !pts.is_empty() {
            exprs.entry(id.to_string()).or_default().push((lane, pts));
        }
    }
    for kt in cn.descendants().filter(|d| d.has_tag_name("KeyTrack")) {
        let Some(pitch) = val(kt, "MidiKey").and_then(|v| v.parse::<i32>().ok()).filter(|p| (0..128).contains(p)) else { continue };
        for ev in kt.descendants().filter(|d| d.has_tag_name("MidiNoteEvent")) {
            // (a note switched off is kept, switched off - drawn grey, not played - as AbleCraft's
            // own are: dropped, it was lost for good at Save - #711)
            let off = ev.attribute("IsEnabled") == Some("false");
            let f = |k: &str| ev.attribute(k).and_then(fin::<f64>);
            let (Some(start), Some(len)) = (f("Time"), f("Duration")) else { continue };
            // (finite already; and within a sane span: a note a million beats long would freeze
            // the editors)
            if start + shift < 0.0 || len <= 0.0 || start > 1e6 || len > 1e6 {
                continue;
            }
            out.push(Note {
                pitch: pitch as u8,
                start,
                len,
                vel: f("Velocity").unwrap_or(100.0).round().clamp(1.0, 127.0) as u8,
                prob: f("Probability").unwrap_or(1.0).clamp(0.0, 1.0) as f32,
                vel_dev: f("VelocityDeviation").unwrap_or(0.0).round().clamp(-127.0, 127.0) as i8,
                expr: ev.attribute("NoteId").and_then(|id| exprs.get(id)).map(|lanes| note_expr(lanes, len as f32)).unwrap_or_default(),
                off,
            });
        }
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    out
}

/// A note's expression lanes from the file's events (times in beats from the note's start):
/// each lane thinned to the points AbleCraft keeps per note, evenly picked, first and last kept.
fn note_expr(lanes: &[(usize, Vec<(f32, f32)>)], len: f32) -> Expr {
    let mut e = Expr::default();
    for (lane, pts) in lanes {
        let (lo, hi) = (EXPR_LANES[*lane].1, EXPR_LANES[*lane].2);
        let n = pts.len();
        let keep = n.min(EXPR_PTS);
        for k in 0..keep {
            let i = if keep == 1 { 0 } else { k * (n - 1) / (keep - 1) };
            let (t, v) = pts[i];
            e.pts[*lane][k] = [(t / len.max(1e-3)).clamp(0.0, 1.0), v.clamp(lo, hi)];
        }
        e.n[*lane] = keep as u8;
    }
    e
}

#[cfg(test)]
pub(crate) mod tests {

    /// A warped clip starting before its audio's first beat: the pin at its start lies between
    /// the dropped marker before it and the kept one after, not on the average-tempo line (#608).
    #[test]
    fn the_start_pin_lies_between_the_markers_around_it() {
        let marks = [(-2.0, -4.0), (-1.5, -2.0), (0.0, 0.0), (3.0, 4.0)];
        let bpm = clip_bpm(&marks).unwrap();
        let pins = warp_pins(&marks, 3.0, bpm);
        assert_eq!(pins[0][0], 0.0);
        assert!((pins[0][1] - -1.75).abs() < 1e-9, "beat -3 of the file plays its -1.75 s: {pins:?}");
        assert_eq!(&pins[1..], &[[1.0, -1.5], [3.0, 0.0], [7.0, 3.0]]);
        // nothing dropped: the line through the first marker, as before
        let pins = warp_pins(&[(0.5, 0.0), (2.5, 4.0)], 1.0, 120.0);
        assert!((pins[0][1] - 0.0).abs() < 1e-9 && pins[0][0] == 0.0, "{pins:?}");
    }
    use super::*;

    /// Only a rack or device preset is read to tell an audio effect: a SoundFont, SFZ or kit is
    /// never read for it (#237).
    #[test]
    fn only_presets_are_read_for_their_kind() {
        let dir = crate::test_dir::TestDir::new("presetkind");
        let body = "<AudioEffectGroupDevice></AudioEffectGroupDevice>";
        let (sf, adg) = (dir.join("big.sf2"), dir.join("fx.adg"));
        std::fs::write(&sf, body).unwrap();
        std::fs::write(&adg, body).unwrap();
        let (a, b) = (preset_is_audio_effect(&sf), preset_is_audio_effect(&adg));
        assert!(!a, "a SoundFont isn't read as a preset");
        assert!(b, "a rack preset is");
    }

    /// A clip's notes before its beat 0 are kept, moved with the clip (#348); the Main track's
    /// volume automation comes in (#349); warp markers with huge times are left out (#347).
    #[test]
    fn early_notes_main_automation_and_warp_markers() {
        let set = r#"<?xml version="1.0" encoding="UTF-8"?>
<Ableton MajorVersion="5" MinorVersion="12.0_12049"><LiveSet><Tracks>
<MidiTrack Id="8"><Name><EffectiveName Value="1 Keys"/><UserName Value=""/></Name><TrackGroupId Value="-1"/><DeviceChain><MainSequencer><ClipSlotList>
<ClipSlot Id="0"><ClipSlot><Value><MidiClip Id="0" Time="0"><Name Value="early"/><Loop><LoopStart Value="-4"/><LoopEnd Value="4"/><StartRelative Value="0"/><LoopOn Value="true"/></Loop>
<Notes><KeyTracks><KeyTrack Id="0"><Notes><MidiNoteEvent Time="-4" Duration="1" Velocity="100"/><MidiNoteEvent Time="0" Duration="1" Velocity="100"/></Notes><MidiKey Value="60"/></KeyTrack></KeyTracks></Notes></MidiClip></Value></ClipSlot></ClipSlot>
<ClipSlot Id="1"><ClipSlot><Value><AudioClip Id="1" Time="0"><Name Value="a"/><IsWarped Value="true"/><Loop><LoopStart Value="0"/><LoopEnd Value="4"/><LoopOn Value="true"/></Loop>
<WarpMarkers><WarpMarker Id="0" SecTime="-1e308" BeatTime="0"/><WarpMarker Id="1" SecTime="1e308" BeatTime="1e308"/><WarpMarker Id="2" SecTime="0" BeatTime="0"/><WarpMarker Id="3" SecTime="2" BeatTime="4"/></WarpMarkers></AudioClip></Value></ClipSlot></ClipSlot>
</ClipSlotList></MainSequencer></DeviceChain></MidiTrack>
</Tracks><MainTrack><AutomationEnvelopes><Envelopes><AutomationEnvelope Id="0"><EnvelopeTarget><PointeeId Value="77"/></EnvelopeTarget><Automation><Events><FloatEvent Time="0" Value="1"/><FloatEvent Time="16" Value="0.1"/></Events></Automation></AutomationEnvelope><AutomationEnvelope Id="1"><EnvelopeTarget><PointeeId Value="78"/></EnvelopeTarget><Automation><Events><FloatEvent Time="0" Value="120"/><FloatEvent Time="32" Value="140"/></Events></Automation></AutomationEnvelope></Envelopes></AutomationEnvelopes>
<DeviceChain><Mixer><Volume><Manual Value="1"/><AutomationTarget Id="77"/></Volume><Tempo><Manual Value="120"/><AutomationTarget Id="78"/></Tempo></Mixer></DeviceChain></MainTrack></LiveSet></Ableton>"#;
        let (song, _) = parse_als_with(set, Path::new("."), &[], false).expect("opens");
        // the tempo ramp 120 -> 140 becomes the tempo lane (#356)
        let tempo = song.master.auto.iter().find(|l| l.target == AutoTarget::Tempo).expect("a tempo lane");
        let bpm = |b: f64| crate::model::norm_to_tempo(tempo.value_at(b));
        assert!((bpm(0.0) - 120.0).abs() < 0.5 && (bpm(32.0) - 140.0).abs() < 0.5, "{} {}", bpm(0.0), bpm(32.0));
        let c = song.tracks[0].slots[0].as_ref().expect("the clip");
        let mut starts: Vec<f64> = c.notes.iter().map(|n| n.start).collect();
        starts.sort_by(f64::total_cmp);
        assert_eq!(starts, vec![0.0, 4.0], "the note at -4 plays at 0, moved with the clip");
        assert!(song.master.auto.iter().any(|l| l.target == AutoTarget::Volume && l.points.len() >= 2), "{:?}", song.master.auto);
        if let Some(a) = song.tracks[0].slots.get(1).and_then(|s| s.as_ref()) {
            assert!(a.warp_markers.iter().all(|m| m.iter().all(|v| v.abs() <= 1e6)), "{:?}", a.warp_markers);
        }
    }

    /// An unwarped clip transposed or detuned in a Live Set plays the part of its audio it played
    /// there, for as long: seconds 10 to 14 of the file (#1235).
    #[test]
    fn an_unwarped_transposed_clip_plays_its_own_part() {
        for (coarse, fine, secs) in [(12, 0, 2.0f64), (-12, 0, 8.0), (0, 50, 4.0 / 2f64.powf(0.5 / 12.0)), (0, 0, 4.0)] {
            // (in the Arrangement too, two beats a second, with a second's fade in and half a one out)
            let end = secs * 2.0;
            let set = format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<Ableton MajorVersion="5" MinorVersion="12.0_12049"><LiveSet><Tracks>
<AudioTrack Id="8"><Name><EffectiveName Value="1 Audio"/><UserName Value=""/></Name><TrackGroupId Value="-1"/><DeviceChain><MainSequencer><ClipSlotList>
<ClipSlot Id="0"><ClipSlot><Value><AudioClip Id="0" Time="0"><Name Value="a"/><IsWarped Value="false"/><Loop><LoopStart Value="10"/><LoopEnd Value="14"/><StartRelative Value="0"/><LoopOn Value="false"/></Loop>
<PitchCoarse Value="{coarse}"/><PitchFine Value="{fine}"/><SampleRef><FileRef><Path Value="gone.wav"/></FileRef></SampleRef></AudioClip></Value></ClipSlot></ClipSlot>
</ClipSlotList><ClipTimeable><ArrangerAutomation><Events>
<AudioClip Id="1" Time="0"><CurrentStart Value="0"/><CurrentEnd Value="{end}"/><Name Value="b"/><IsWarped Value="false"/><Loop><LoopStart Value="10"/><LoopEnd Value="14"/><StartRelative Value="0"/><LoopOn Value="false"/></Loop>
<Fades><FadeInLength Value="1"/><FadeOutLength Value="0.5"/></Fades><PitchCoarse Value="{coarse}"/><PitchFine Value="{fine}"/><SampleRef><FileRef><Path Value="gone.wav"/></FileRef></SampleRef></AudioClip>
</Events></ArrangerAutomation></ClipTimeable></MainSequencer></DeviceChain></AudioTrack>
</Tracks><MainTrack><DeviceChain><Mixer><Volume><Manual Value="1"/></Volume><Tempo><Manual Value="120"/></Tempo></Mixer></DeviceChain></MainTrack></LiveSet></Ableton>"#);
            let (mut song, _) = parse_als_with(&set, Path::new("."), &[], false).expect("opens");
            assert_eq!(song.tempo, 120.0);
            // (the fades are lengths of the file: as much shorter or longer as the clip)
            let a = &song.tracks[0].arrangement[0];
            let (fi, fo) = (end / 4.0, end / 8.0);
            assert!((a.len - end).abs() < 1e-9 && (a.fade_in - fi).abs() < 1e-9 && (a.fade_out - fo).abs() < 1e-9, "transposed {coarse}, {fine}: fades of {} and {} beats for {fi} and {fo}", a.fade_in, a.fade_out);
            // the file: a tone only from second 10 to second 14
            let sr = 48_000.0f32;
            let x: Vec<f32> = (0..20 * 48_000).map(|i| if (480_000..672_000).contains(&i) { (i as f32 * 0.06).sin() * 0.5 } else { 0.0 }).collect();
            let c = song.tracks[0].slots[0].as_mut().expect("the clip");
            assert!(!c.warp && (c.transpose, c.detune) == (coarse as f32, fine as f32));
            c.audio = Some(AudioRef { path: "tone.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(sr, vec![x]))) });
            song.quant = 0.0;
            let mut rt = crate::engine::Rt::new_offline(&song, 48_000.0);
            rt.playing = true;
            let uid = rt.song.tracks[0].uid;
            rt.launch(uid, 0);
            // where the sound is, a twentieth of a second at a time
            let loud: Vec<bool> = (0..200).map(|_| {
                let mut peak = 0.0f32;
                for _ in 0..5 {
                    rt.render(480);
                    peak = rt.out.iter().take(960).fold(peak, |m, v| m.max(v.abs()));
                }
                peak > 0.05
            }).collect();
            assert!(loud[1], "transposed {coarse}, {fine}: heard from the start");
            let heard = loud.iter().filter(|l| **l).count() as f64 * 0.05;
            assert!((heard - secs).abs() < 0.15, "transposed {coarse}, detuned {fine}: {heard} s heard, {secs} s in Live");
        }
    }

    /// A hostile Set never takes AbleCraft down: loop values that are huge, infinite or make
    /// the clip empty (#34), and a return track in a group, before a regular track (#113).
    #[test]
    fn a_hostile_set_opens_without_a_crash() {
        let clip = |ls: &str, le: &str| {
            format!(
                r#"<ClipSlot Id="0"><ClipSlot><Value><MidiClip Id="0" Time="0"><Name Value="x"/><Loop><LoopStart Value="{ls}"/>{le}<StartRelative Value="0"/><LoopOn Value="true"/></Loop><Notes><KeyTracks/></Notes></MidiClip></Value></ClipSlot></ClipSlot>"#
            )
        };
        let slots: String = [clip("-1e308", ""), clip("-inf", ""), clip("nan", "<LoopEnd Value=\"nan\"/>"), clip("1e300", "<LoopEnd Value=\"-1e300\"/>")].concat();
        let set = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<Ableton MajorVersion="5" MinorVersion="12.0_12049"><LiveSet><Tracks>
<GroupTrack Id="20"><Name><EffectiveName Value="G"/><UserName Value=""/></Name><TrackGroupId Value="-1"/><DeviceChain/></GroupTrack>
<MidiTrack Id="8"><Name><EffectiveName Value="1 Keys"/><UserName Value=""/></Name><TrackGroupId Value="20"/><DeviceChain><MainSequencer><ClipSlotList>{slots}</ClipSlotList></MainSequencer></DeviceChain></MidiTrack>
<ReturnTrack Id="30"><Name><EffectiveName Value="A-Reverb"/><UserName Value=""/></Name><TrackGroupId Value="20"/><DeviceChain/></ReturnTrack>
<MidiTrack Id="9"><Name><EffectiveName Value="2 Bass"/><UserName Value=""/></Name><TrackGroupId Value="-1"/><DeviceChain/></MidiTrack>
</Tracks></LiveSet></Ableton>"#
        );
        let (song, _) = parse_als_with(&set, Path::new("."), &[], false).expect("opens");
        for c in song.tracks.iter().flat_map(|t| t.slots.iter().flatten()) {
            assert!(c.length.is_finite() && c.start_marker.is_finite() && c.loop_start.is_finite(), "{} {} {}", c.length, c.start_marker, c.loop_start);
        }
        // the track after the grouped return keeps its own (no) group
        let bass = song.tracks.iter().find(|t| t.name == "2 Bass").expect("bass");
        assert_eq!(bass.group, None);
    }

    /// Bad numbers in a Live Set never come in: a NaN tempo or volume (#35), notes with a NaN
    /// start or a huge length (#114), an audio clip at infinite gain or pitch (#115), song
    /// positions far out (#123), a huge launch quantization (#124) and automation times far out
    /// (#240); a Set with more than 1,000 tracks or scenes is refused (#37).
    #[test]
    fn bad_numbers_in_a_live_set_are_kept_out() {
        let set = r#"<?xml version="1.0" encoding="UTF-8"?>
<Ableton MajorVersion="5" MinorVersion="12.0_12049"><LiveSet>
<Locators><Locators><Locator Id="0"><Time Value="1e300"/><Name Value="far"/></Locator></Locators></Locators>
<Transport><LoopStart Value="1e300"/><LoopLength Value="1e300"/><LoopOn Value="true"/></Transport>
<GlobalQuantisation Value="9223372036854775807"/>
<Tracks>
<MidiTrack Id="8"><Name><EffectiveName Value="1 Keys"/><UserName Value=""/></Name><TrackGroupId Value="-1"/><DeviceChain><Mixer><Volume><Manual Value="nan"/></Volume></Mixer><MainSequencer><ClipSlotList>
<ClipSlot Id="0"><ClipSlot><Value><MidiClip Id="0" Time="0"><Name Value="n"/><Loop><LoopStart Value="0"/><LoopEnd Value="4"/><StartRelative Value="0"/><LoopOn Value="true"/></Loop>
<Notes><KeyTracks><KeyTrack Id="0"><Notes><MidiNoteEvent Time="nan" Duration="1" Velocity="100"/><MidiNoteEvent Time="0" Duration="1e9" Velocity="100"/><MidiNoteEvent Time="1" Duration="inf" Velocity="100"/><MidiNoteEvent Time="2" Duration="1" Velocity="100"/></Notes><MidiKey Value="60"/></KeyTrack></KeyTracks></Notes></MidiClip></Value></ClipSlot></ClipSlot>
</ClipSlotList></MainSequencer></DeviceChain></MidiTrack>
<AudioTrack Id="9"><Name><EffectiveName Value="2 Audio"/><UserName Value=""/></Name><TrackGroupId Value="-1"/><DeviceChain><MainSequencer><ClipSlotList>
<ClipSlot Id="0"><ClipSlot><Value><AudioClip Id="1" Time="0"><Name Value="a"/><Loop><LoopStart Value="0"/><LoopEnd Value="4"/><LoopOn Value="true"/></Loop><SampleRef><FileRef><RelativePath Value="Samples/x.wav"/></FileRef></SampleRef><SampleVolume Value="1e30"/><PitchCoarse Value="1e9"/><PitchFine Value="-1e9"/></AudioClip></Value></ClipSlot></ClipSlot>
</ClipSlotList></MainSequencer></DeviceChain></AudioTrack>
</Tracks><MainTrack><AutomationEnvelopes><Envelopes><AutomationEnvelope Id="0"><EnvelopeTarget><PointeeId Value="77"/></EnvelopeTarget><Automation><Events><FloatEvent Time="0" Value="1"/><FloatEvent Time="1e300" Value="0.1"/></Events></Automation></AutomationEnvelope></Envelopes></AutomationEnvelopes>
<DeviceChain><Mixer><Volume><Manual Value="1"/><AutomationTarget Id="77"/></Volume><Tempo><Manual Value="nan"/></Tempo></Mixer></DeviceChain></MainTrack></LiveSet></Ableton>"#;
        let (song, _) = parse_als_with(set, Path::new("."), &[], false).expect("opens");
        assert!(song.tempo.is_finite() && crate::model::TEMPO.contains(&song.tempo), "tempo {}", song.tempo);
        let t = &song.tracks[0];
        assert!(t.volume_db.is_finite(), "volume {}", t.volume_db);
        let c = t.slots[0].as_ref().expect("the MIDI clip");
        assert_eq!(c.notes.len(), 1, "only the good note: {:?}", c.notes.iter().map(|n| (n.start, n.len)).collect::<Vec<_>>());
        assert_eq!((c.notes[0].start, c.notes[0].len), (2.0, 1.0));
        let a = song.tracks[1].slots[0].as_ref().expect("the audio clip");
        assert!(a.gain_db == 24.0 && a.transpose == 48.0 && a.detune == -50.0, "{} {} {}", a.gain_db, a.transpose, a.detune);
        assert!(song.locators.iter().all(|l| l.beat <= 1e6));
        // (a loop as short as AbleCraft's own goes opens as it is - #1096)
        let (song, _) = parse_als_with(&set.replace("<LoopLength Value=\"1e300\"/>", "<LoopLength Value=\"0.5\"/>"), Path::new("."), &[], false).expect("opens");
        assert_eq!(song.loop_len, 0.5);
        assert!(song.loop_start <= 1e6 && song.loop_len <= 1e6, "{} {}", song.loop_start, song.loop_len);
        assert!(song.quant.is_finite());
        for l in song.tracks.iter().chain([&song.master]).flat_map(|t| t.auto.iter()) {
            assert!(l.points.iter().all(|p| (0.0..=1e6).contains(&p.beat)), "{:?}", l.points);
        }
        // too many tracks or scenes: refused, not built
        let many = |tracks: usize, scenes: usize| {
            let tr = r#"<MidiTrack Id="1"><Name><EffectiveName Value="t"/><UserName Value=""/></Name><TrackGroupId Value="-1"/><DeviceChain/></MidiTrack>"#.repeat(tracks);
            let sc = r#"<Scene Id="0"><Name Value=""/></Scene>"#.repeat(scenes);
            format!(r#"<?xml version="1.0" encoding="UTF-8"?><Ableton><LiveSet><Tracks>{tr}</Tracks><Scenes>{sc}</Scenes></LiveSet></Ableton>"#)
        };
        assert!(parse_als_with(&many(1_001, 1), Path::new("."), &[], false).is_err());
        assert!(parse_als_with(&many(1, 1_001), Path::new("."), &[], false).is_err());
        assert!(parse_als_with(&many(1_000, 8), Path::new("."), &[], false).is_ok());
    }

    /// A small Set in the file's layout: a MIDI track with a session clip and an arrangement
    /// clip, a drum rack and a reverb, an audio track whose sample is missing, a group, a
    /// return, two scenes, tempo 96 and 3/4.
    pub(crate) const SET: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Ableton MajorVersion="5" MinorVersion="12.0_12049">
 <LiveSet>
  <Tracks>
   <GroupTrack Id="20">
    <Name><EffectiveName Value="Drums Group"/><UserName Value="Beats"/></Name>
    <Color Value="3"/>
    <TrackGroupId Value="-1"/>
    <DeviceChain><Mixer><Volume><Manual Value="1"/></Volume></Mixer></DeviceChain>
   </GroupTrack>
   <MidiTrack Id="8">
    <Name><EffectiveName Value="1 Keys"/><UserName Value=""/></Name>
    <Color Value="5"/>
    <TrackGroupId Value="20"/>
    <DeviceChain>
     <Mixer>
      <Volume><Manual Value="0.5011872"/></Volume>
      <Pan><Manual Value="-0.5"/></Pan>
      <Speaker><Manual Value="false"/></Speaker>
      <Sends><TrackSendHolder Id="0"><Send><Manual Value="0.5"/></Send></TrackSendHolder></Sends>
     </Mixer>
     <MainSequencer>
      <ClipSlotList>
       <ClipSlot Id="0"><ClipSlot><Value/></ClipSlot></ClipSlot>
       <ClipSlot Id="1"><ClipSlot><Value>
        <MidiClip Id="0" Time="0">
         <Name Value="Chords"/>
         <Color Value="7"/>
         <Loop><LoopStart Value="0"/><LoopEnd Value="8"/><StartRelative Value="0"/><LoopOn Value="true"/></Loop>
         <Notes><KeyTracks>
          <KeyTrack Id="0"><Notes>
           <MidiNoteEvent Time="0" Duration="1" Velocity="100" Probability="1" IsEnabled="true"/>
           <MidiNoteEvent Time="2" Duration="0.5" Velocity="64" Probability="0.5" IsEnabled="true"/>
           <MidiNoteEvent Time="3" Duration="0.5" Velocity="64" IsEnabled="false"/>
          </Notes><MidiKey Value="60"/></KeyTrack>
          <KeyTrack Id="1"><Notes>
           <MidiNoteEvent Time="0" Duration="1" Velocity="90"/>
          </Notes><MidiKey Value="64"/></KeyTrack>
         </KeyTracks></Notes>
        </MidiClip>
       </Value></ClipSlot></ClipSlot>
      </ClipSlotList>
      <ClipTimeable><ArrangerAutomation><Events>
       <MidiClip Id="1" Time="16">
        <CurrentStart Value="16"/><CurrentEnd Value="24"/>
        <Name Value="Late"/>
        <Loop><LoopStart Value="0"/><LoopEnd Value="4"/><LoopOn Value="true"/></Loop>
        <Notes><KeyTracks><KeyTrack Id="0"><Notes><MidiNoteEvent Time="1" Duration="1" Velocity="80"/></Notes><MidiKey Value="36"/></KeyTrack></KeyTracks></Notes>
       </MidiClip>
      </Events></ArrangerAutomation></ClipTimeable>
     </MainSequencer>
     <DeviceChain><Devices>
      <DrumGroupDevice Id="0"><On><Manual Value="true"/></On></DrumGroupDevice>
      <Reverb Id="1"><On><Manual Value="false"/></On></Reverb>
      <SomeFutureDevice Id="2"/>
     </Devices></DeviceChain>
    </DeviceChain>
   </MidiTrack>
   <AudioTrack Id="9">
    <Name><EffectiveName Value="Vox"/><UserName Value=""/></Name>
    <TrackGroupId Value="-1"/>
    <DeviceChain>
     <MainSequencer><ClipSlotList>
      <ClipSlot Id="0"><ClipSlot><Value>
       <AudioClip Id="0" Time="0">
        <Name Value="Take"/>
        <SampleRef><FileRef><RelativePath Value="Samples/nowhere-at-all.wav"/><Path Value="Z:/no/such/nowhere-at-all.wav"/></FileRef></SampleRef>
       </AudioClip>
      </Value></ClipSlot></ClipSlot>
     </ClipSlotList></MainSequencer>
    </DeviceChain>
   </AudioTrack>
   <ReturnTrack Id="10">
    <Name><EffectiveName Value="A Space"/><UserName Value=""/></Name>
    <DeviceChain><DeviceChain><Devices><Reverb Id="0"/></Devices></DeviceChain></DeviceChain>
   </ReturnTrack>
  </Tracks>
  <MainTrack>
   <DeviceChain><Mixer>
    <Tempo><Manual Value="96"/></Tempo>
    <TimeSignature><Manual Value="200"/></TimeSignature>
   </Mixer></DeviceChain>
  </MainTrack>
  <Scenes><Scene Id="0"><Name Value="Intro"/></Scene><Scene Id="1"><Name Value=""/></Scene></Scenes>
 </LiveSet>
</Ableton>"#;

    #[test]
    fn a_set_file_opens_with_its_tracks_clips_and_tempo() {
        let (s, notes) = parse_als(SET, Path::new("."), &[]).expect("parses");
        assert!((s.tempo - 96.0).abs() < 1e-9);
        assert_eq!((s.sig_num, s.sig_den), (3, 4));
        assert_eq!(s.tracks.len(), 3);
        assert_eq!(s.tracks[0].name, "Beats");
        assert!(s.tracks[0].is_group);
        assert_eq!(s.tracks[1].name, "1 Keys");
        assert_eq!(s.tracks[1].group, Some(s.tracks[0].uid));
        assert_eq!(s.tracks[1].kind, TrackKind::Midi);
        assert!((s.tracks[1].volume_db + 6.0).abs() < 0.01);
        assert!((s.tracks[1].pan + 0.5).abs() < 1e-6);
        assert!(s.tracks[1].mute);
        assert_eq!(s.returns.len(), 1);
        assert_eq!(s.returns[0].name, "A Space");
        assert!((s.tracks[1].sends[0] - 0.5).abs() < 1e-6);
        // scenes: names kept, an empty one numbered
        assert_eq!(s.scenes[0].name, "Intro");
        assert_eq!(s.scenes[1].name, "2");
        // the session clip sits in the second slot, with its notes - the one switched off kept,
        // switched off (#711)
        assert!(s.tracks[1].slots[0].is_none());
        let c = s.tracks[1].slots[1].as_ref().expect("clip in slot 2");
        assert_eq!(c.name, "Chords");
        assert!((c.length - 8.0).abs() < 1e-9 && c.looping);
        assert_eq!(c.notes.len(), 4, "the switched-off note is kept");
        assert_eq!((c.notes[0].pitch, c.notes[1].pitch), (60, 64));
        assert!((c.notes[2].prob - 0.5).abs() < 1e-6);
        assert_eq!(c.notes.iter().map(|n| (n.start, n.off)).collect::<Vec<_>>(), [(0.0, false), (0.0, false), (2.0, false), (3.0, true)], "only the one switched off in the file is off");
        // the arrangement clip
        let a = &s.tracks[1].arrangement[0];
        assert!((a.start - 16.0).abs() < 1e-9 && (a.len - 8.0).abs() < 1e-9);
        assert_eq!(a.clip.notes[0].pitch, 36);
        // devices: the drum rack and the reverb (switched off); the unknown one is reported
        let kinds: Vec<&str> = s.tracks[1].devices.iter().map(|d| d.kind.as_str()).collect();
        assert_eq!(kinds, ["drum_kit", "room_reverb"]);
        assert!(!s.tracks[1].devices[1].on);
        assert!(notes.skipped_devices.contains(&"SomeFutureDevice".to_string()));
        assert_eq!(s.returns[0].devices[0].kind, "room_reverb");
        // the audio clip's sample is missing: it is named, not silently dropped
        assert!(notes.missing_samples.contains(&"nowhere-at-all.wav".to_string()));
        // every track has a slot for every scene
        assert!(s.tracks.iter().all(|t| t.slots.len() == s.scenes.len()));
    }

    #[test]
    fn a_compressed_set_file_opens_too() {
        use std::io::Write;
        let dir = crate::test_dir::TestDir::new("als");
        let p = dir.join("Song.als");
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(SET.as_bytes()).unwrap();
        std::fs::write(&p, gz.finish().unwrap()).unwrap();
        let (s, _) = load_als(&p).expect("opens");
        assert_eq!(s.tracks.len(), 3);
    }

    #[test]
    fn unwarped_fades_turn_from_seconds_into_beats() {
        let xml = |warped: &str| format!(r#"<AudioClip><IsWarped Value="{warped}"/><Fades><FadeInLength Value="0.5"/><FadeOutLength Value="0.25"/></Fades></AudioClip>"#);
        let (w, u) = (xml("true"), xml("false"));
        let (w, u) = (roxmltree::Document::parse(&w).unwrap(), roxmltree::Document::parse(&u).unwrap());
        // warped: beats as they are; unwarped at 120 BPM: two beats a second
        assert_eq!(fades(w.root_element(), 120.0, 8.0), (0.5, 0.25));
        assert_eq!(fades(u.root_element(), 120.0, 8.0), (1.0, 0.5));
        // within the clip: a 0.75-beat clip can't hold 1 + 0.5 beats of fades
        assert_eq!(fades(u.root_element(), 120.0, 0.75), (0.5, 0.25));
    }

    #[test]
    fn signatures_and_warp_tempo_decode() {
        assert_eq!(decode_sig(201), (4, 4));
        assert_eq!(decode_sig(200), (3, 4));
        assert_eq!(decode_sig(302), (6, 8));
        assert_eq!(decode_sig(1), (2, 1));
        assert_eq!(decode_sig(396), (1, 16));
        assert_eq!(decode_sig(399), (4, 16));
        // 4 beats in 2 seconds = 120 BPM
        assert!((clip_bpm(&[(0.0, 0.0), (2.0, 4.0)]).unwrap() - 120.0).abs() < 1e-9);
        assert!(clip_bpm(&[(0.0, 0.0)]).is_none());
    }

    #[test]
    fn take_lanes_and_negative_starts_read_right() {
        // a track whose file also keeps an older take (not played) and an audio clip that
        // starts 8 beats before its audio's first beat
        let set = r#"<Ableton><LiveSet><Tracks>
          <MidiTrack Id="1"><Name><EffectiveName Value="Keys"/><UserName Value=""/></Name>
           <DeviceChain><MainSequencer><ClipTimeable><ArrangerAutomation><Events>
            <MidiClip Time="0"><CurrentStart Value="0"/><CurrentEnd Value="4"/><Name Value="Real"/>
             <Loop><LoopStart Value="0"/><LoopEnd Value="4"/><StartRelative Value="0"/><LoopOn Value="true"/></Loop></MidiClip>
           </Events></ArrangerAutomation></ClipTimeable></MainSequencer></DeviceChain>
           <TakeLanes><TakeLanes><TakeLane><ClipAutomation><Events>
            <MidiClip Time="0"><CurrentStart Value="0"/><CurrentEnd Value="4"/><Name Value="Old take"/></MidiClip>
           </Events></ClipAutomation></TakeLane></TakeLanes></TakeLanes>
          </MidiTrack>
          <AudioTrack Id="2"><Name><EffectiveName Value="Vox"/><UserName Value=""/></Name>
           <DeviceChain><MainSequencer><ClipSlotList><ClipSlot><ClipSlot><Value>
            <AudioClip Time="0"><Name Value="Line"/>
             <Loop><LoopStart Value="-8"/><LoopEnd Value="28"/><StartRelative Value="0"/><LoopOn Value="false"/><OutMarker Value="124"/></Loop>
             <LaunchMode Value="1"/><LaunchQuantisation Value="5"/><Legato Value="true"/>
             <IsWarped Value="true"/><WarpMode Value="0"/>
             <SampleRef><FileRef><Path Value="Z:/nowhere/line.wav"/></FileRef></SampleRef>
             <WarpMarkers><WarpMarker SecTime="0" BeatTime="0"/><WarpMarker SecTime="12" BeatTime="24"/></WarpMarkers>
            </AudioClip></Value></ClipSlot></ClipSlot></ClipSlotList></MainSequencer></DeviceChain>
          </AudioTrack>
          </Tracks><MainTrack><DeviceChain><Mixer><Tempo><Manual Value="120"/></Tempo></Mixer></DeviceChain></MainTrack></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        // only the played clip, not the old take
        assert_eq!(s.tracks[0].arrangement.len(), 1);
        assert_eq!(s.tracks[0].arrangement[0].clip.name, "Real");
        // the audio clip: 36 beats long (start to end marker, not the far-off out marker), not
        // looping, and its audio begins 8 beats in (silence before: a pin at the start with
        // negative seconds), at the audio's own 120 BPM
        let c = s.tracks[1].slots[0].as_ref().unwrap();
        assert!((c.length - 36.0).abs() < 1e-9, "{}", c.length);
        assert!(!c.looping);
        assert!((c.start_marker - 0.0).abs() < 1e-9);
        assert!((c.warp_bpm - 120.0).abs() < 1e-9);
        assert_eq!(c.warp_mode, 0);
        assert!((crate::model::audio_secs(c, 8.0, 120.0) - 0.0).abs() < 1e-6);
        assert!(crate::model::audio_secs(c, 4.0, 120.0) < 0.0);
        assert_eq!(c.launch_mode, LaunchMode::Gate);
        assert_eq!(c.launch_quant, Some(4.0));
        assert!(c.legato);
    }

    /// Every name in a Live Set is cut to 256 characters as it is read: the views lay out each in
    /// full every frame (#1230).
    #[test]
    fn huge_names_are_cut() {
        let long = "é".repeat(5_000);
        let set = format!(
            r#"<Ableton><LiveSet><Tracks><MidiTrack Id="1"><Name><EffectiveName Value="{long}"/><UserName Value=""/></Name><DeviceChain><MainSequencer><ClipSlotList>
            <ClipSlot Id="0"><ClipSlot><Value><MidiClip Id="0" Time="0"><CurrentStart Value="0"/><CurrentEnd Value="4"/><Name Value="{long}"/></MidiClip></Value></ClipSlot></ClipSlot></ClipSlotList></MainSequencer>
            <DeviceChain><Devices><AudioEffectGroupDevice><UserName Value="{long}"/><Branches><AudioEffectBranch><Name><EffectiveName Value="{long}"/></Name></AudioEffectBranch></Branches></AudioEffectGroupDevice></Devices></DeviceChain></DeviceChain></MidiTrack></Tracks>
            <Scenes><Scene Id="0"><Name Value="{long}"/></Scene></Scenes>
            <Locators><Locators><Locator Id="0"><Time Value="4"/><Name Value="{long}"/></Locator></Locators></Locators></LiveSet></Ableton>"#
        );
        let (s, _) = parse_als_with(&set, Path::new("."), &[], false).expect("opens");
        let t = &s.tracks[0];
        let rack = t.devices.first().expect("the rack");
        let names = [&t.name, &t.slots[0].as_ref().expect("the clip").name, &rack.preset, &rack.chains[0].name, &s.scenes[0].name, &s.locators[0].name];
        assert_eq!(names.map(|n| n.chars().count()), [256; 6]);
    }

    /// An arrangement clip with its start marker past its loop start plays from the start marker
    /// where it begins: the marker was counted twice (as the start marker and as the offset), so
    /// it began that far later (#653).
    #[test]
    fn an_arrangement_clip_starts_at_its_start_marker() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <MidiTrack Id="1"><Name><EffectiveName Value="Keys"/><UserName Value=""/></Name>
           <DeviceChain><MainSequencer><ClipTimeable><ArrangerAutomation><Events>
            <MidiClip Time="0"><CurrentStart Value="0"/><CurrentEnd Value="8"/><Name Value="Riff"/>
             <Loop><LoopStart Value="0"/><LoopEnd Value="8"/><StartRelative Value="4"/><LoopOn Value="true"/></Loop></MidiClip>
           </Events></ArrangerAutomation></ClipTimeable></MainSequencer></DeviceChain>
          </MidiTrack>
          </Tracks><MainTrack><DeviceChain><Mixer><Tempo><Manual Value="120"/></Tempo></Mixer></DeviceChain></MainTrack></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let a = &s.tracks[0].arrangement[0];
        assert!((a.clip.start_marker - 4.0).abs() < 1e-9, "the start marker at 4: {}", a.clip.start_marker);
        // where the clip is in itself as the arrangement reaches it (as the engine works it out)
        let at_start = crate::model::clip_pos(&a.clip, a.offset);
        assert!((at_start - 4.0).abs() < 1e-9, "it plays from its start marker, 4, not {at_start}");
    }

    /// A Set's Main track opens at the level and pan it saved, not at 0 dB and centre (#743).
    #[test]
    fn the_main_track_keeps_its_level_and_pan() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <MidiTrack Id="1"><Name><EffectiveName Value="Keys"/><UserName Value=""/></Name></MidiTrack>
          </Tracks><MainTrack><DeviceChain><Mixer><Volume><Manual Value="0.5011872"/></Volume><Pan><Manual Value="0.3"/></Pan><Tempo><Manual Value="120"/></Tempo></Mixer></DeviceChain></MainTrack></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        assert!((s.master.volume_db + 6.0).abs() < 0.01, "Main at -6 dB: {}", s.master.volume_db);
        assert!((s.master.pan - 0.3).abs() < 1e-6, "Main panned 0.3: {}", s.master.pan);
    }

    #[test]
    fn markers_loop_key_and_folding_carry_over() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <MidiTrack Id="1"><Name><EffectiveName Value="Keys"/><UserName Value=""/></Name><TrackUnfolded Value="false"/>
           <DeviceChain><MainSequencer><Recorder><IsArmed Value="true"/></Recorder><MonitoringEnum Value="2"/></MainSequencer></DeviceChain></MidiTrack>
          <MidiTrack Id="2"><Name><EffectiveName Value="Pad"/><UserName Value=""/></Name><TrackUnfolded Value="true"/></MidiTrack>
          </Tracks>
          <Transport><LoopOn Value="true"/><LoopStart Value="8"/><LoopLength Value="432"/></Transport>
          <Locators><Locators><Locator Id="1"><Time Value="32"/><Name Value="Verse"/></Locator><Locator Id="0"><Time Value="0"/><Name Value="Intro"/></Locator></Locators></Locators>
          <GlobalQuantisation Value="4"/><InKey Value="true"/>
          <ScaleInformation><Root Value="1"/><Name Value="1"/></ScaleInformation>
          </LiveSet></Ableton>"#;
        let (s, notes) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        assert_eq!(s.locators.len(), 2);
        assert_eq!((s.locators[0].name.as_str(), s.locators[1].beat), ("Intro", 32.0));
        assert!(s.loop_on && (s.loop_start - 8.0).abs() < 1e-9 && (s.loop_len - 432.0).abs() < 1e-9);
        // 4 is 1 Bar on the Set's chooser; C# minor with scale awareness on
        assert!((s.quant - 4.0).abs() < 1e-9);
        assert_eq!((s.key, s.scale, s.scale_on), (1, 1, true));
        assert_eq!(notes.folded, vec![s.tracks[0].uid]);
        assert!(s.tracks[0].arm && !s.tracks[1].arm);
        assert_eq!(s.tracks[0].monitor, 2);
    }

    #[test]
    fn effect_settings_carry_over_in_their_own_units() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <AudioTrack Id="1"><Name><EffectiveName Value="Vox"/><UserName Value=""/></Name>
           <DeviceChain><DeviceChain><Devices>
            <Compressor2><Threshold><Manual Value="0.1"/></Threshold><Ratio><Manual Value="4"/></Ratio><Attack><Manual Value="1"/></Attack><Release><Manual Value="50"/></Release><Gain><Manual Value="3"/></Gain></Compressor2>
            <Reverb><DecayTime><Manual Value="1750"/></DecayTime><PreDelay><Manual Value="2.5"/></PreDelay></Reverb>
            <Delay><Feedback><Manual Value="0.5"/></Feedback><DelayLine_SyncL><Manual Value="false"/></DelayLine_SyncL><DelayLine_TimeL><Manual Value="0.25"/></DelayLine_TimeL><DryWet><Manual Value="0.2"/></DryWet></Delay>
            <AutoFilter><Cutoff><Manual Value="69"/></Cutoff><Resonance><Manual Value="0.5"/></Resonance></AutoFilter>
            <StereoGain><Gain><Manual Value="0.5011872"/></Gain><StereoWidth><Manual Value="0"/></StereoWidth><Mono><Manual Value="true"/></Mono></StereoGain>
            <GlueCompressor><Threshold><Manual Value="-12"/></Threshold><Ratio><Manual Value="2"/></Ratio></GlueCompressor>
           </Devices></DeviceChain></DeviceChain></AudioTrack>
          </Tracks></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let d = &s.tracks[0].devices;
        let g = |i: usize, id: &str| d[i].get(id).unwrap();
        assert_eq!(d[0].kind, "compressor");
        assert!((g(0, "threshold") + 20.0).abs() < 0.01);
        assert_eq!((g(0, "ratio"), g(0, "attack"), g(0, "release"), g(0, "makeup")), (4.0, 1.0, 50.0, 3.0));
        assert!((g(1, "decay") - 1.75).abs() < 1e-4 && (g(1, "pre_delay") - 2.5).abs() < 1e-4);
        assert_eq!((g(2, "feedback"), g(2, "sync"), g(2, "time_l"), g(2, "mix")), (50.0, 0.0, 250.0, 20.0));
        assert!((g(3, "freq") - 440.0).abs() < 0.01 && (g(3, "res") - 50.0).abs() < 1e-4);
        assert!((g(4, "gain") + 6.0).abs() < 0.01);
        assert_eq!((g(4, "width"), g(4, "mono")), (0.0, 1.0));
        assert_eq!((g(5, "threshold"), g(5, "ratio")), (-12.0, 2.0));
    }

    #[test]
    fn mixer_and_effect_automation_carry_over() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <AudioTrack Id="1"><Name><EffectiveName Value="Vox"/><UserName Value=""/></Name>
           <AutomationEnvelopes><Envelopes>
            <AutomationEnvelope><EnvelopeTarget><PointeeId Value="100"/></EnvelopeTarget>
             <Automation><Events><FloatEvent Time="-63072000" Value="1"/><FloatEvent Time="8" Value="1"/><FloatEvent Time="16" Value="0.5011872"/></Events></Automation></AutomationEnvelope>
            <AutomationEnvelope><EnvelopeTarget><PointeeId Value="101"/></EnvelopeTarget>
             <Automation><Events><FloatEvent Time="0" Value="-1"/><FloatEvent Time="4" Value="1"/></Events></Automation></AutomationEnvelope>
            <AutomationEnvelope><EnvelopeTarget><PointeeId Value="200"/></EnvelopeTarget>
             <Automation><Events><FloatEvent Time="0" Value="0"/><FloatEvent Time="4" Value="1"/></Events></Automation></AutomationEnvelope>
            <AutomationEnvelope><EnvelopeTarget><PointeeId Value="999"/></EnvelopeTarget>
             <Automation><Events><FloatEvent Time="0" Value="0"/><FloatEvent Time="4" Value="1"/></Events></Automation></AutomationEnvelope>
           </Envelopes></AutomationEnvelopes>
           <DeviceChain>
            <Mixer><Volume><Manual Value="1"/><AutomationTarget Id="100"/></Volume><Pan><Manual Value="0"/><AutomationTarget Id="101"/></Pan></Mixer>
            <DeviceChain><Devices><Delay><DryWet><Manual Value="0.2"/><AutomationTarget Id="200"/></DryWet></Delay></Devices></DeviceChain>
           </DeviceChain></AudioTrack>
          </Tracks></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let t = &s.tracks[0];
        // volume: held at 0 dB to beat 8, then down to -6 dB at 16 (on the fader's travel)
        let vol = t.auto_lane(AutoTarget::Volume).expect("volume lane");
        assert_eq!(vol.points.first().map(|p| p.beat), Some(0.0));
        let at16 = vol.points.iter().find(|p| (p.beat - 16.0).abs() < 1e-9).unwrap().value;
        assert!((AutoTarget::Volume.denorm(t, at16).unwrap() + 6.0).abs() < 0.05);
        // pan: hard left to hard right
        let pan = t.auto_lane(AutoTarget::Pan).expect("pan lane");
        assert_eq!((pan.points[0].value, pan.points[1].value), (0.0, 1.0));
        // the delay's Dry/Wet: its own control, 0 % to 100 %
        let dev = t.devices[0].uid;
        let mix_k = t.devices[0].info().unwrap().params.iter().position(|p| p.id == "mix").unwrap() as u8;
        let dl = t.auto_lane(AutoTarget::Device { dev, param: mix_k }).expect("delay mix lane");
        assert_eq!(dl.points.len(), 2);
        // an envelope on a control AbleCraft doesn't have is left out
        assert_eq!(t.auto.len(), 3);
    }

    #[test]
    fn auto_filter_keeps_its_type_morph_and_slope() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <AudioTrack Id="1"><Name><EffectiveName Value="Pad"/><UserName Value=""/></Name>
           <DeviceChain><DeviceChain><Devices>
            <AutoFilter><FilterType><Manual Value="4"/></FilterType><Morph><Manual Value="0.25"/></Morph><Slope><Manual Value="true"/></Slope></AutoFilter>
            <AutoFilter><FilterType><Manual Value="9"/></FilterType><Slope><Manual Value="false"/></Slope></AutoFilter>
           </Devices></DeviceChain></DeviceChain></AudioTrack>
          </Tracks></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let (a, b) = (&s.tracks[0].devices[0], &s.tracks[0].devices[1]);
        assert_eq!((a.get("type"), a.get("morph"), a.get("slope")), (Some(4.0), Some(25.0), Some(1.0)));
        // the file's tenth type is the Vowel filter here too
        assert_eq!((b.get("type"), b.get("slope")), (Some(9.0), Some(0.0)));
    }

    #[test]
    fn rack_macro_mappings_carry_over() {
        // (as in the person's Set: a mapped control has a KeyMidi on channel 16, the macro's
        // number, and the mapping's Min / Max as its controller range)
        let set = r#"<Ableton><LiveSet><Tracks>
          <AudioTrack Id="1"><Name><EffectiveName Value="Bus"/><UserName Value=""/></Name>
           <DeviceChain><DeviceChain><Devices>
            <AudioEffectGroupDevice><Branches>
             <AudioEffectBranch><Name><EffectiveName Value="A"/></Name>
              <DeviceChain><AudioToAudioDeviceChain><Devices>
               <Reverb/>
               <Delay><DryWet><KeyMidi><Channel Value="16"/><NoteOrController Value="1"/></KeyMidi>
                <Manual Value="0.2"/><MidiControllerRange><Min Value="0.1"/><Max Value="0.5"/></MidiControllerRange></DryWet></Delay>
               <AudioEffectGroupDevice><Branches/>
                <MacroControls.0><KeyMidi><Channel Value="16"/><NoteOrController Value="3"/></KeyMidi>
                 <Manual Value="0"/><MidiControllerRange><Min Value="127"/><Max Value="0"/></MidiControllerRange></MacroControls.0>
               </AudioEffectGroupDevice>
               <Saturator><DryWet><KeyMidi><Channel Value="3"/><NoteOrController Value="20"/></KeyMidi><Manual Value="1"/></DryWet></Saturator>
              </Devices></AudioToAudioDeviceChain></DeviceChain>
             </AudioEffectBranch>
            </Branches></AudioEffectGroupDevice>
           </Devices></DeviceChain></DeviceChain></AudioTrack>
          </Tracks></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let rk = &s.tracks[0].devices[0];
        let ch = &rk.chains[0];
        assert_eq!(ch.devices.iter().map(|d| d.kind.as_str()).collect::<Vec<_>>(), ["room_reverb", "tempo_echo", "rack", "saturator"]);
        let mix = ch.devices[1].info().unwrap().params.iter().position(|p| p.id == "mix").unwrap();
        // macro 2 moves the delay's Dry/Wet from 10 % to 50 %; macro 4 turns the inner rack's
        // macro 1 from its top to its bottom; an ordinary MIDI mapping (channel 3) isn't a macro
        assert_eq!(rk.macro_maps.len(), 2, "{:?}", rk.macro_maps);
        let m = rk.macro_maps[0];
        assert_eq!((m.mac, m.chain, m.dev, m.param), (1, 0, 1, mix));
        assert!((m.lo - 0.1).abs() < 1e-4 && (m.hi - 0.5).abs() < 1e-4, "{m:?}");
        let m = rk.macro_maps[1];
        assert_eq!((m.mac, m.chain, m.dev, m.param, m.lo, m.hi), (3, 0, 2, 0, 1.0, 0.0));
    }

    #[test]
    fn rack_macro_automation_carries_over() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <AudioTrack Id="1"><Name><EffectiveName Value="Bus"/><UserName Value=""/></Name>
           <AutomationEnvelopes><Envelopes>
            <AutomationEnvelope><EnvelopeTarget><PointeeId Value="301"/></EnvelopeTarget>
             <Automation><Events><FloatEvent Time="0" Value="0"/><FloatEvent Time="8" Value="127"/></Events></Automation></AutomationEnvelope>
            <AutomationEnvelope><EnvelopeTarget><PointeeId Value="309"/></EnvelopeTarget>
             <Automation><Events><FloatEvent Time="0" Value="32"/><FloatEvent Time="4" Value="96"/></Events></Automation></AutomationEnvelope>
           </Envelopes></AutomationEnvelopes>
           <DeviceChain><DeviceChain><Devices>
            <AudioEffectGroupDevice><Branches/>
             <MacroControls.1><Manual Value="64"/><AutomationTarget Id="301"/></MacroControls.1>
             <ChainSelector><Manual Value="10"/><AutomationTarget Id="309"/></ChainSelector>
            </AudioEffectGroupDevice>
           </Devices></DeviceChain></DeviceChain></AudioTrack>
          </Tracks></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let t = &s.tracks[0];
        let rk = &t.devices[0];
        assert_eq!(rk.kind, "rack");
        assert_eq!((rk.get("macro2"), rk.get("chain_sel")), (Some(64.0), Some(10.0)));
        let ps = rk.info().unwrap().params;
        let k2 = ps.iter().position(|p| p.id == "macro2").unwrap() as u8;
        let ks = ps.iter().position(|p| p.id == "chain_sel").unwrap() as u8;
        // Macro 2 sweeps from its lowest to its highest over two bars
        let m = t.auto_lane(AutoTarget::Device { dev: rk.uid, param: k2 }).expect("macro 2 lane");
        assert_eq!((m.points[0].value, m.points.last().unwrap().value), (0.0, 1.0));
        // the chain selector starts at 32 (of 127)
        let c = t.auto_lane(AutoTarget::Device { dev: rk.uid, param: ks }).expect("chain selector lane");
        assert!((c.points[0].value - 32.0 / 127.0).abs() < 1e-4);
    }

    #[test]
    fn clip_envelopes_and_drift_settings_carry_over() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <MidiTrack Id="1"><Name><EffectiveName Value="Lead"/><UserName Value=""/></Name>
           <DeviceChain>
            <Mixer><Volume><Manual Value="1"/><AutomationTarget Id="100"/></Volume></Mixer>
            <MainSequencer><ClipSlotList><ClipSlot><ClipSlot><Value>
             <MidiClip Time="0"><Name Value="A"/><Loop><LoopStart Value="0"/><LoopEnd Value="4"/><LoopOn Value="true"/></Loop>
              <Envelopes><Envelopes><ClipEnvelope><EnvelopeTarget><PointeeId Value="100"/></EnvelopeTarget>
               <Automation><Events><FloatEvent Time="0" Value="1"/><FloatEvent Time="2" Value="0.25"/></Events></Automation></ClipEnvelope></Envelopes></Envelopes>
             </MidiClip></Value></ClipSlot></ClipSlot></ClipSlotList></MainSequencer>
            <DeviceChain><Devices>
             <Drift><Filter_Frequency><Manual Value="756"/></Filter_Frequency><Envelope1_Attack><Manual Value="0.1"/></Envelope1_Attack><Envelope1_Sustain><Manual Value="0.8"/></Envelope1_Sustain><Global_Volume><Manual Value="0.0316228"/></Global_Volume></Drift>
            </Devices></DeviceChain>
           </DeviceChain></MidiTrack>
          </Tracks></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let t = &s.tracks[0];
        let d = &t.devices[0];
        assert_eq!(d.kind, "subtractive_synth");
        assert!((d.get("cutoff").unwrap() - 756.0).abs() < 0.5);
        assert!((d.get("amp_attack").unwrap() - 100.0).abs() < 0.01);
        assert!((d.get("amp_sustain").unwrap() - 80.0).abs() < 0.01);
        assert!((d.get("level").unwrap() + 30.0).abs() < 0.05);
        // the clip's volume envelope: on its own timeline
        let c = t.slots[0].as_ref().unwrap();
        let env = c.envelopes.iter().find(|l| l.target == AutoTarget::Volume).expect("clip volume envelope");
        assert_eq!(env.points.len(), 2);
        // (as a linear share of the track's volume: 1 and a quarter - not fader travel, which
        // made the fade a slight dip - #712)
        assert!((env.points[0].value - 1.0).abs() < 1e-6 && (env.points[1].value - 0.25).abs() < 1e-6, "{:?}", env.points.iter().map(|p| p.value).collect::<Vec<_>>());
    }

    #[test]
    fn sampler_and_operator_settings_read_through_nested_paths() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <MidiTrack Id="1"><Name><EffectiveName Value="Keys"/><UserName Value=""/></Name>
           <DeviceChain><DeviceChain><Devices>
            <OriginalSimpler><VolumeAndPan><Volume><Manual Value="-15"/></Volume>
             <Envelope><AttackTime><Manual Value="2"/></AttackTime><DecayTime><Manual Value="600"/></DecayTime><SustainLevel><Manual Value="0.5"/></SustainLevel><ReleaseTime><Manual Value="50"/></ReleaseTime></Envelope></VolumeAndPan></OriginalSimpler>
            <Operator><Operator.0><Envelope><DecayTime><Manual Value="900"/></DecayTime><ReleaseTime><Manual Value="687"/></ReleaseTime></Envelope></Operator.0>
             <Operator.1><Envelope><DecayTime><Manual Value="1200"/></DecayTime></Envelope></Operator.1></Operator>
           </Devices></DeviceChain></DeviceChain></MidiTrack>
          </Tracks></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let d = &s.tracks[0].devices;
        assert_eq!((d[0].kind.as_str(), d[1].kind.as_str()), ("sampler", "fm_synth"));
        let g = |i: usize, id: &str| d[i].get(id).unwrap();
        assert_eq!((g(0, "level"), g(0, "attack"), g(0, "decay"), g(0, "sustain"), g(0, "release")), (-15.0, 2.0, 600.0, 50.0, 50.0));
        assert_eq!((g(1, "decay"), g(1, "release"), g(1, "mod_decay")), (900.0, 687.0, 1200.0));
    }

    #[test]
    fn note_expression_carries_over() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <MidiTrack Id="1"><Name><EffectiveName Value="Lead"/><UserName Value=""/></Name>
           <DeviceChain><MainSequencer><ClipSlotList><ClipSlot><ClipSlot><Value>
            <MidiClip Time="0"><Name Value="A"/><Loop><LoopStart Value="0"/><LoopEnd Value="4"/><LoopOn Value="true"/></Loop>
             <Notes><KeyTracks><KeyTrack Id="0"><Notes><MidiNoteEvent Time="0" Duration="2" Velocity="100" NoteId="7"/></Notes><MidiKey Value="60"/></KeyTrack></KeyTracks>
              <PerNoteEventStore><EventLists>
               <PerNoteEventList NoteId="7" CC="-2"><Events><PerNoteEvent TimeOffset="0" Value="0"/><PerNoteEvent TimeOffset="1" Value="341.334"/></Events></PerNoteEventList>
               <PerNoteEventList NoteId="7" CC="-1"><Events><PerNoteEvent TimeOffset="0.5" Value="127"/></Events></PerNoteEventList>
              </EventLists></PerNoteEventStore></Notes>
            </MidiClip></Value></ClipSlot></ClipSlot></ClipSlotList></MainSequencer></DeviceChain></MidiTrack>
          </Tracks></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let n = s.tracks[0].slots[0].as_ref().unwrap().notes[0];
        // pitch bend: up two semitones by halfway through the note
        assert_eq!(n.expr.lane(0).len(), 2);
        assert!((n.expr.value(0, 0.5).unwrap() - 2.0).abs() < 0.01);
        // pressure full from a quarter of the way in
        assert!((n.expr.value(2, 0.25).unwrap() - 1.0).abs() < 1e-4);
        assert!(n.expr.lane(1).is_empty());
    }

    #[test]
    fn racks_keep_every_chain() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <AudioTrack Id="1"><Name><EffectiveName Value="Vox"/><UserName Value=""/></Name>
           <DeviceChain><DeviceChain><Devices>
            <AudioEffectGroupDevice><UserName Value="Space"/>
             <Branches>
              <AudioEffectBranch><Name><EffectiveName Value="Verb"/></Name>
               <DeviceChain><AudioToAudioDeviceChain><Devices><Reverb/></Devices></AudioToAudioDeviceChain></DeviceChain>
               <BranchSelectorRange><Min Value="0"/><Max Value="63"/></BranchSelectorRange>
               <MixerDevice><Volume><Manual Value="0.5011872"/></Volume><Panorama><Manual Value="-0.5"/></Panorama><Speaker><Manual Value="true"/></Speaker></MixerDevice>
              </AudioEffectBranch>
              <AudioEffectBranch><Name><EffectiveName Value="Echo"/></Name><IsSoloed Value="true"/>
               <DeviceChain><AudioToAudioDeviceChain><Devices><Delay/><Saturator/></Devices></AudioToAudioDeviceChain></DeviceChain>
               <MixerDevice><Speaker><Manual Value="false"/></Speaker></MixerDevice>
              </AudioEffectBranch>
             </Branches>
             <MacroControls.0><Manual Value="100"/></MacroControls.0>
            </AudioEffectGroupDevice>
           </Devices></DeviceChain></DeviceChain></AudioTrack>
          </Tracks></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let rk = &s.tracks[0].devices[0];
        assert_eq!(rk.kind, "rack");
        assert_eq!(rk.preset, "Space");
        assert_eq!(rk.chains.len(), 2);
        let (a, b) = (&rk.chains[0], &rk.chains[1]);
        assert_eq!((a.name.as_str(), b.name.as_str()), ("Verb", "Echo"));
        assert_eq!(a.devices[0].kind, "room_reverb");
        assert_eq!(b.devices.iter().map(|d| d.kind.as_str()).collect::<Vec<_>>(), ["tempo_echo", "saturator"]);
        assert!((a.vol_db + 6.0).abs() < 0.05 && (a.pan + 0.5).abs() < 1e-6 && !a.mute);
        assert!(b.mute && b.solo);
        assert_eq!((a.sel_lo, a.sel_hi), (0, 63));
        assert_eq!(rk.get("macro1"), Some(100.0));
    }

    #[test]
    fn a_rack_preset_becomes_a_rack_with_its_chains() {
        let preset = r#"<Ableton><GroupDevicePreset><Device>
            <AudioEffectGroupDevice><UserName Value="Wide Space"/>
             <Branches>
              <AudioEffectBranch><Name><EffectiveName Value="Verb"/></Name>
               <DeviceChain><AudioToAudioDeviceChain><Devices><Reverb/></Devices></AudioToAudioDeviceChain></DeviceChain>
              </AudioEffectBranch>
              <AudioEffectBranch><Name><EffectiveName Value="Grit"/></Name>
               <DeviceChain><AudioToAudioDeviceChain><Devices><Saturator/><SomethingUnknown/></Devices></AudioToAudioDeviceChain></DeviceChain>
              </AudioEffectBranch>
             </Branches>
            </AudioEffectGroupDevice>
          </Device></GroupDevicePreset></Ableton>"#;
        let mut s = Song::empty();
        let (d, notes) = parse_preset_device(preset, Path::new("."), &[], false, &mut s).unwrap();
        let rk = d.expect("a rack");
        assert_eq!(rk.kind, "rack");
        assert_eq!(rk.preset, "Wide Space");
        assert_eq!(rk.chains.len(), 2);
        assert_eq!(rk.chains[0].devices[0].kind, "room_reverb");
        assert_eq!(rk.chains[1].devices[0].kind, "saturator");
        assert_eq!(notes.skipped_devices.len(), 1, "the unknown device is named");
        // a single device's preset
        let single = r#"<Ableton><DevicePreset><Device><Saturator/></Device></DevicePreset></Ableton>"#;
        let (d, _) = parse_preset_device(single, Path::new("."), &[], false, &mut s).unwrap();
        assert_eq!(d.unwrap().kind, "saturator");
        // nothing AbleCraft has
        let none = r#"<Ableton><DevicePreset><Device><SomethingUnknown/></Device></DevicePreset></Ableton>"#;
        assert!(parse_preset_device(none, Path::new("."), &[], false, &mut s).unwrap().0.is_none());
    }

    #[test]
    fn drum_pads_keep_their_own_effects() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <MidiTrack Id="1"><Name><EffectiveName Value="Drums"/><UserName Value=""/></Name>
           <DeviceChain><DeviceChain><Devices>
            <DrumGroupDevice><Branches>
             <DrumBranch><Name><EffectiveName Value="Snare"/></Name>
              <DeviceChain><MidiToAudioDeviceChain><Devices><OriginalSimpler/><Reverb/><Saturator/></Devices></MidiToAudioDeviceChain></DeviceChain>
              <BranchInfo><ReceivingNote Value="90"/></BranchInfo></DrumBranch>
             <DrumBranch><Name><EffectiveName Value="Kick"/></Name>
              <DeviceChain><MidiToAudioDeviceChain><Devices><OriginalSimpler/></Devices></MidiToAudioDeviceChain></DeviceChain>
              <BranchInfo><ReceivingNote Value="92"/></BranchInfo></DrumBranch>
            </Branches></DrumGroupDevice>
           </Devices></DeviceChain></DeviceChain></MidiTrack>
          </Tracks></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let kit = &s.tracks[0].devices[0];
        assert_eq!(kit.kind, "drum_kit");
        // only the snare (note 38) has effects of its own: its reverb and saturator, in order
        assert_eq!(kit.chains.len(), 1);
        let c = &kit.chains[0];
        assert_eq!((c.key_lo, c.key_hi, c.name.as_str()), (38, 38, "Snare"));
        assert_eq!(c.devices.iter().map(|d| d.kind.as_str()).collect::<Vec<_>>(), ["room_reverb", "saturator"]);
    }

    /// What a drum pad can't keep is said, and of a rack around its sampler the effects stay (#1234).
    #[test]
    fn what_a_drum_pad_drops_is_named() {
        let branch = |name: &str, note: u8, devs: &str| format!(r#"<DrumBranch><Name><EffectiveName Value="{name}"/></Name><DeviceChain><MidiToAudioDeviceChain><Devices>{devs}</Devices></MidiToAudioDeviceChain></DeviceChain><BranchInfo><ReceivingNote Value="{note}"/></BranchInfo></DrumBranch>"#);
        let chain = |devs: &str| format!("<InstrumentBranch><DeviceChain><MidiToAudioDeviceChain><Devices>{devs}</Devices></MidiToAudioDeviceChain></DeviceChain></InstrumentBranch>");
        let racked = format!("<InstrumentGroupDevice><Branches>{}{}</Branches></InstrumentGroupDevice><Reverb/>", chain("<Operator/>"), chain("<OriginalSimpler/><Eq8/><Saturator/>"));
        let set = format!(
            r#"<Ableton><LiveSet><Tracks><MidiTrack Id="1"><Name><EffectiveName Value="Drums"/><UserName Value=""/></Name><DeviceChain><DeviceChain><Devices><DrumGroupDevice><Branches>{}{}{}</Branches></DrumGroupDevice></Devices></DeviceChain></DeviceChain></MidiTrack></Tracks></LiveSet></Ableton>"#,
            branch("Zap", 92, "<MidiPitcher/><Operator/><Saturator/>"),
            branch("Snare", 90, &racked),
            branch("Hat", 86, "<OriginalSimpler/><Reverb/>")
        );
        let (s, notes) = parse_als_with(&set, Path::new("."), &[], false).unwrap();
        let kit = &s.tracks[0].devices[0];
        let kinds = |k: usize| kit.chains[k].devices.iter().map(|d| d.kind.as_str()).collect::<Vec<_>>();
        assert_eq!(kit.chains.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Zap", "Snare", "Hat"]);
        assert_eq!((kinds(0), kinds(2)), (vec!["saturator"], vec!["room_reverb"]));
        assert_eq!(kinds(1), [DEVICE_MAP.iter().find(|m| m.0 == "Eq8").unwrap().1, "saturator", "room_reverb"], "the effects beside the sampler, then those after the rack");
        let synth = crate::model::Device::new(1, "fm_synth").unwrap().display_name();
        let pitch = crate::model::Device::new(1, DEVICE_MAP.iter().find(|m| m.0 == "MidiPitcher").unwrap().1).unwrap().display_name();
        assert_eq!(notes.skipped_devices, [format!("{synth} (on the drum pad Snare)"), format!("{synth} (on the drum pad Zap)"), format!("{pitch} (on the drum pad Zap)")]);
    }

    #[test]
    fn a_plug_in_is_matched_by_its_name() {
        let entry = |id: &str, name: &str, format: &'static str| crate::plugins::PluginEntry { id: id.into(), name: name.into(), vendor: String::new(), format, category: "Reverb", path: String::new(), version: String::new() };
        let list = vec![entry("clap:verb", "Big Verb", "CLAP"), entry("vst3:verb", "Big Verb", "VST3"), entry("vst3:comp", "Glue-Comp 2", "VST3")];
        // a VST3 in the Set: the VST3 one; spaces, dashes and case don't matter
        assert_eq!(match_plugin("big verb", true, &list).as_deref(), Some("vst3:verb"));
        assert_eq!(match_plugin("Big Verb", false, &list).as_deref(), Some("clap:verb"));
        assert_eq!(match_plugin("GLUE COMP 2", true, &list).as_deref(), Some("vst3:comp"));
        assert_eq!(match_plugin("Not Here", true, &list), None);
        // the name read from the file
        let doc = roxmltree::Document::parse(r#"<PluginDevice><PluginDesc><Vst3PluginInfo><Name Value="Big Verb"/></Vst3PluginInfo></PluginDesc></PluginDevice>"#).unwrap();
        assert_eq!(plugin_name(doc.root_element()), ("Big Verb".to_string(), true));
    }

    #[test]
    fn max_devices_come_in_as_ablecrafts_own() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <AudioTrack Id="1"><Name><EffectiveName Value="Bass"/><UserName Value=""/></Name>
           <DeviceChain><DeviceChain><Devices>
            <MxDeviceAudioEffect><On><Manual Value="true"/></On>
             <PatchSlot><Value><MxPatchRef><FileRef><RelativePath Value="Devices/Audio Effects/Envelope Follower"/></FileRef></MxPatchRef></Value></PatchSlot>
             <ParameterList><ParameterList>
              <MxDFloatParameter><Name Value="Rise"/><Timeable><Manual Value="25.2"/></Timeable></MxDFloatParameter>
              <MxDFloatParameter><Name Value="Fall"/><Timeable><Manual Value="38.6"/></Timeable></MxDFloatParameter>
             </ParameterList></ParameterList></MxDeviceAudioEffect>
            <MxDeviceAudioEffect><PatchSlot><Value><MxPatchRef><FileRef><RelativePath Value="User/Weird Thing.amxd"/></FileRef></MxPatchRef></Value></PatchSlot></MxDeviceAudioEffect>
           </Devices></DeviceChain></DeviceChain></AudioTrack>
          </Tracks></LiveSet></Ableton>"#;
        let (s, notes) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let t = &s.tracks[0];
        assert_eq!(t.devices.len(), 1);
        let d = &t.devices[0];
        assert_eq!(d.kind, "mod_env");
        assert!((d.get("rise").unwrap() - 25.2).abs() < 0.01 && (d.get("fall").unwrap() - 38.6).abs() < 0.01);
        // one AbleCraft has nothing like is listed as left out, by its name
        assert!(notes.skipped_devices.iter().any(|n| n == "Weird Thing (Max device)"), "{:?}", notes.skipped_devices);
    }

    #[test]
    fn palette_keeps_hue_families() {
        // the grey column is grey, a bright red is reddish, a deep blue bluish
        let g = palette_color(13);
        assert!(g[0] == g[1] && g[1] == g[2]);
        let r = palette_color(0);
        assert!(r[0] > r[1] && r[0] > r[2]);
        let b = palette_color(4 * 14 + 8);
        assert!(b[2] > b[0] && b[2] > b[1]);
        // the pale row is lighter than the deep one for the same hue
        let sum = |c: [u8; 3]| c.iter().map(|&v| v as u32).sum::<u32>();
        assert!(sum(palette_color(14 + 5)) > sum(palette_color(4 * 14 + 5)));
    }

    #[test]
    fn crackle_turned_down_in_the_file_stays_off() {
        let set = r#"<Ableton><LiveSet><Tracks>
          <MidiTrack Id="1"><Name><EffectiveName Value="Keys"/><UserName Value=""/></Name>
           <DeviceChain><DeviceChain><Devices>
            <Vinyl><DryWet><Manual Value="0.5"/></DryWet><CracleVolume><Manual Value="0"/></CracleVolume><CracleDensity><Manual Value="10"/></CracleDensity></Vinyl>
           </Devices></DeviceChain></DeviceChain></MidiTrack>
          </Tracks></LiveSet></Ableton>"#;
        let (s, _) = parse_als_with(set, Path::new("."), &[], false).unwrap();
        let d = &s.tracks[0].devices[0];
        assert_eq!(d.kind, "vinyl");
        assert_eq!(d.get("crackle"), Some(0.0));
        assert_eq!(d.get("mix"), Some(50.0));
    }

    #[test]
    fn not_a_set_is_refused_plainly() {
        assert!(parse_als("<Ableton><Nothing/></Ableton>", Path::new("."), &[]).is_err());
        assert!(parse_als("not xml at all", Path::new("."), &[]).is_err());
    }
}

/// A probe for a real Set on this machine (ABLECRAFT_ALS_PROBE = its unpacked XML): reads it
/// without loading samples, then renders with the transport stopped and reports which tracks
/// make sound on their own. Skipped when the variable isn't set.
#[cfg(test)]
mod probe {
    #[test]
    fn probe_a_real_set() {
        let Ok(p) = std::env::var("ABLECRAFT_ALS_PROBE") else { return };
        let text = std::fs::read_to_string(&p).unwrap();
        let (song, notes) = super::parse_als_with(&text, std::path::Path::new("."), &[], false).unwrap();
        println!("tempo {} sig {}/{} quant {} scenes {}", song.tempo, song.sig_num, song.sig_den, song.quant, song.scenes.len());
        for t in &song.tracks {
            let kinds: Vec<&str> = t.devices.iter().map(|d| d.kind.as_str()).collect();
            let sess = t.slots.iter().flatten().count();
            println!("{:<22} {:?} vol {:.1} slots {} arr {} auto {} devs {:?}", t.name, t.kind, t.volume_db, sess, t.arrangement.len(), t.auto.len(), kinds);
            if let Some(c) = t.slots.iter().flatten().next() {
                println!("    first clip '{}' len {} loop {} ls {} sm {} notes {} warp {} bpm {:.2} pins {}", c.name, c.length, c.looping, c.loop_start, c.start_marker, c.notes.len(), c.warp, c.warp_bpm, c.warp_markers.len());
            }
        }
        for r in &song.returns {
            println!("return {} {:?}", r.name, r.devices.iter().map(|d| d.kind.as_str()).collect::<Vec<_>>());
        }
        println!("skipped {:?}", notes.skipped_devices);
        // racks (at any depth) and how many macro mappings and macro envelopes each brought
        fn racks(ds: &[crate::model::Device], out: &mut Vec<(String, usize, u64)>) {
            for d in ds {
                if d.is_rack() {
                    out.push((d.preset.clone(), d.macro_maps.len(), d.uid));
                }
                for c in &d.chains {
                    racks(&c.devices, out);
                }
            }
        }
        for t in song.tracks.iter().chain(song.returns.iter()) {
            let mut v = vec![];
            racks(&t.devices, &mut v);
            for (name, n, uid) in v {
                let lanes = t.auto.iter().filter(|l| matches!(l.target, crate::model::AutoTarget::Device { dev, .. } if dev == uid)).count();
                println!("rack '{name}' on {}: {n} macro mappings, {lanes} automation lanes", t.name);
            }
        }
        // stopped transport: per-track output level over two seconds
        let mut rt = crate::engine::Rt::new(&song, 48_000.0);
        rt.render(96_000);
        let peak = rt.out.iter().fold(0f32, |m, v| m.max(v.abs()));
        println!("stopped transport, main peak {peak:.5}");
        for (ti, t) in song.tracks.iter().enumerate() {
            let mut s = song.clone();
            for (k, o) in s.tracks.iter_mut().enumerate() {
                o.mute = k != ti;
            }
            let mut rt = crate::engine::Rt::new(&s, 48_000.0);
            rt.render(96_000);
            let pk = rt.out.iter().fold(0f32, |m, v| m.max(v.abs()));
            if pk > 1e-4 {
                println!("  SOUNDS BY ITSELF: {} peak {pk:.4}", t.name);
            }
        }
        // played for four seconds, then stopped: what still sounds six to eight seconds later
        for (ti, t) in song.tracks.iter().enumerate() {
            let mut s = song.clone();
            for (k, o) in s.tracks.iter_mut().enumerate() {
                o.mute = k != ti;
            }
            let mut rt = crate::engine::Rt::new(&s, 48_000.0);
            rt.play();
            rt.render(4 * 48_000);
            let playing_pk = rt.out.iter().fold(0f32, |m, v| m.max(v.abs()));
            rt.stop();
            let pk_of = |rt: &crate::engine::Rt| rt.out.iter().fold(0f32, |m, v| m.max(v.abs()));
            rt.render(48_000);
            let at1 = pk_of(&rt);
            rt.render(48_000);
            let at2 = pk_of(&rt);
            rt.render(4 * 48_000);
            rt.render(2 * 48_000);
            let pk = pk_of(&rt);
            println!("  {:<22} playing {playing_pk:.4}  0-1 s {at1:.4}  1-2 s {at2:.4}  6-8 s {pk:.5}{}", t.name, if pk > 1e-3 { "  <-- LINGERS" } else { "" });
            if pk > 1e-3 {
                // which device keeps it going: take each away in turn
                for di in 0..s.tracks[ti].devices.len() {
                    let mut s2 = s.clone();
                    let kind = s2.tracks[ti].devices[di].kind.clone();
                    s2.tracks[ti].devices[di].on = false;
                    let mut rt = crate::engine::Rt::new(&s2, 48_000.0);
                    rt.play();
                    rt.render(4 * 48_000);
                    rt.stop();
                    rt.render(6 * 48_000);
                    rt.render(2 * 48_000);
                    println!("      without {di} {kind:<20} 6-8 s {:.5}", pk_of(&rt));
                }
                // and inside racks: each chain's devices in turn
                for di in 0..s.tracks[ti].devices.len() {
                    for ci in 0..s.tracks[ti].devices[di].chains.len() {
                        for k in 0..s.tracks[ti].devices[di].chains[ci].devices.len() {
                            let mut s2 = s.clone();
                            let kind = s2.tracks[ti].devices[di].chains[ci].devices[k].kind.clone();
                            s2.tracks[ti].devices[di].chains[ci].devices[k].on = false;
                            let mut rt = crate::engine::Rt::new(&s2, 48_000.0);
                            rt.play();
                            rt.render(4 * 48_000);
                            rt.stop();
                            rt.render(6 * 48_000);
                            rt.render(2 * 48_000);
                            println!("      without rack {di} chain {ci} #{k} {kind:<20} 6-8 s {:.5}", pk_of(&rt));
                        }
                    }
                }
            }
        }
    }
}
