//! AbleCraft's granular instruments, all on one engine. A sample is played as a stream of short,
//! overlapping grains; each grain reads a little of the sample through a window, at the pitch of
//! the note that made it. Designed and named by AbleCraft:
//!
//! - Grain Player: the plain one - Position, Spray, Grain Size and Density, Scan, an envelope and
//!   a filter.
//! - Grain Cloud: the Player plus Freeze, reversed grains and octave jumps, for wide textures.
//! - Grain Stream: grains at a steady rate that can follow the key; the file position moves with
//!   the key, an LFO and Scan (with its own speed, curve and distance); Spray scatters grains
//!   ahead, behind or both ways; the window can be tilted and sharpened; amplitude modulation
//!   roughens each grain.
//! - Grain Studio: three ways to play the grains (Classic, Loop, Cloud), Position, Scan, Grain
//!   Size, Shape and Variation, pitch Spread, two envelopes, an LFO, a filter, voices with Mono,
//!   Glide and Hold - and for each main control a row of modulation amounts from the key,
//!   velocity, the note's own bend, slide and pressure, Envelope 2, the LFO and a random value.
//!
//! All four keep a Sample Start / Sample End region and report where their grains are playing
//! for the waveform display.

use crate::fx::{Params, choice, lin, log, toggle};
use soundcraft_dsp::biquad::{Biquad, FilterType};
use soundcraft_dsp::{Category, ParamInfo, Plugin, PluginInfo, SampleSource, Transport, Unit, db_to_gain};
use std::sync::Arc;

/// Grain window shapes of the Player and the Cloud.
pub const GRAIN_SHAPES: &[&str] = &["Smooth", "Triangle", "Flat", "Percussive"];
/// Grain Stream's windows.
pub const STREAM_WINDOWS: &[&str] = &["Standard", "Smooth", "Pulse", "Triangle"];
/// Which way Spray scatters the grains.
pub const SPRAY_WAYS: &[&str] = &["Both Ways", "Ahead", "Behind"];
/// LFO shapes.
pub const LFO_SHAPES: &[&str] = &["Sine", "Triangle", "Saw Up", "Saw Down", "Square", "Random"];
/// How many notes may sound at once.
pub const VOICE_COUNTS: &[&str] = &["1", "2", "4", "8", "16"];
const VOICE_N: [usize; 5] = [1, 2, 4, 8, 16];
/// Grain Studio's ways of playing grains.
pub const STUDIO_MODES: &[&str] = &["Classic", "Loop", "Cloud"];
/// Grain Studio's filter types.
pub const STUDIO_FILTERS: &[&str] = &["LP 12", "LP 24", "HP 12", "BP 12"];

static PLAYER_PARAMS: [ParamInfo; 19] = [
    lin("position", "Position", 0.0, 100.0, 30.0, Unit::Percent),
    log("spray", "Spray", 0.0, 2000.0, 40.0, Unit::Ms),
    log("size", "Grain Size", 5.0, 1000.0, 80.0, Unit::Ms),
    log("density", "Density", 1.0, 200.0, 25.0, Unit::Hz),
    choice("shape", "Shape", GRAIN_SHAPES, 0),
    lin("scan", "Scan", -200.0, 200.0, 0.0, Unit::Percent),
    lin("transpose", "Transpose", -48.0, 48.0, 0.0, Unit::Semitones),
    lin("pitch_spray", "Pitch Spray", 0.0, 100.0, 0.0, Unit::Cents),
    lin("spread", "Spread", 0.0, 100.0, 50.0, Unit::Percent),
    log("attack", "Attack", 1.0, 5000.0, 20.0, Unit::Ms),
    log("decay", "Decay", 1.0, 10000.0, 500.0, Unit::Ms),
    lin("sustain", "Sustain", 0.0, 100.0, 80.0, Unit::Percent),
    log("release", "Release", 1.0, 10000.0, 600.0, Unit::Ms),
    log("cutoff", "Filter", 40.0, 20000.0, 20000.0, Unit::Hz),
    lin("res", "Resonance", 0.0, 100.0, 10.0, Unit::Percent),
    lin("root", "Root Key", 0.0, 127.0, 60.0, Unit::None),
    lin("level", "Level", -36.0, 6.0, -3.0, Unit::Db),
    // the part of the sample grains come from (added last: older Sets keep their values)
    lin("region_start", "Sample Start", 0.0, 100.0, 0.0, Unit::Percent),
    lin("region_end", "Sample End", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static GRAIN_PLAYER_INFO: PluginInfo = PluginInfo { id: "grain_player", name: "Grain Player", short_name: "Grains", category: Category::Instrument, params: &PLAYER_PARAMS, is_instrument: true, audiosuite: false };

static CLOUD_PARAMS: [ParamInfo; 22] = [
    lin("position", "Position", 0.0, 100.0, 30.0, Unit::Percent),
    log("spray", "Spray", 0.0, 2000.0, 300.0, Unit::Ms),
    log("size", "Grain Size", 5.0, 1000.0, 150.0, Unit::Ms),
    log("density", "Density", 1.0, 200.0, 40.0, Unit::Hz),
    choice("shape", "Shape", GRAIN_SHAPES, 0),
    lin("scan", "Scan", -200.0, 200.0, 10.0, Unit::Percent),
    lin("transpose", "Transpose", -48.0, 48.0, 0.0, Unit::Semitones),
    lin("pitch_spray", "Pitch Spray", 0.0, 100.0, 12.0, Unit::Cents),
    lin("spread", "Spread", 0.0, 100.0, 80.0, Unit::Percent),
    log("attack", "Attack", 1.0, 5000.0, 300.0, Unit::Ms),
    log("decay", "Decay", 1.0, 10000.0, 1500.0, Unit::Ms),
    lin("sustain", "Sustain", 0.0, 100.0, 80.0, Unit::Percent),
    log("release", "Release", 1.0, 10000.0, 2500.0, Unit::Ms),
    log("cutoff", "Filter", 40.0, 20000.0, 12000.0, Unit::Hz),
    lin("res", "Resonance", 0.0, 100.0, 10.0, Unit::Percent),
    lin("root", "Root Key", 0.0, 127.0, 60.0, Unit::None),
    lin("level", "Level", -36.0, 6.0, -6.0, Unit::Db),
    toggle("freeze", "Freeze", false),
    lin("reverse", "Reverse", 0.0, 100.0, 20.0, Unit::Percent),
    lin("octaves", "Octave Jumps", 0.0, 100.0, 15.0, Unit::Percent),
    lin("region_start", "Sample Start", 0.0, 100.0, 0.0, Unit::Percent),
    lin("region_end", "Sample End", 0.0, 100.0, 100.0, Unit::Percent),
];
pub static GRAIN_CLOUD_INFO: PluginInfo = PluginInfo { id: "grain_cloud", name: "Grain Cloud", short_name: "Cloud", category: Category::Instrument, params: &CLOUD_PARAMS, is_instrument: true, audiosuite: false };

static STREAM_PARAMS: [ParamInfo; 38] = [
    // grains
    log("rate", "Grain", 1.0, 200.0, 20.0, Unit::Hz),
    lin("rate_key", "Grain Key", 0.0, 100.0, 100.0, Unit::Percent),
    lin("rate_random", "Grain Random", 0.0, 100.0, 0.0, Unit::Percent),
    lin("rate_lfo", "Grain LFO", 0.0, 100.0, 0.0, Unit::Percent),
    lin("spread", "Spread", 0.0, 100.0, 0.0, Unit::Percent),
    // file position
    lin("position", "File Pos", 0.0, 100.0, 0.0, Unit::Percent),
    lin("pos_key", "Pos Key", -100.0, 100.0, 0.0, Unit::Percent),
    lin("pos_lfo", "Pos LFO", 0.0, 100.0, 0.0, Unit::Percent),
    // spray
    lin("spray", "Spray", 0.0, 2000.0, 0.0, Unit::Ms),
    choice("spray_way", "Spray Way", SPRAY_WAYS, 0),
    lin("slope", "Slope", 0.25, 4.0, 1.0, Unit::None),
    // LFO
    log("lfo_cycle", "LFO Cycle", 0.05, 60.0, 10.0, Unit::Seconds),
    choice("lfo_shape", "LFO Shape", LFO_SHAPES, 0),
    toggle("lfo_restart", "LFO Restart", false),
    lin("lfo_key", "LFO Key", 0.0, 100.0, 0.0, Unit::Percent),
    // scan
    lin("scan", "Scan", -200.0, 200.0, 0.0, Unit::Percent),
    lin("scan_curve", "Scan Curve", 0.25, 4.0, 1.0, Unit::None),
    lin("scan_key", "Scan Key", 0.0, 100.0, 0.0, Unit::Percent),
    lin("scan_vel", "Scan Vel", -100.0, 100.0, 0.0, Unit::Percent),
    lin("scan_dist", "Scan Distance", 1.0, 100.0, 100.0, Unit::Percent),
    // the grain window
    choice("window", "Window", STREAM_WINDOWS, 0),
    lin("win_shape", "Window Shape", 0.0, 100.0, 0.0, Unit::Percent),
    lin("tilt", "Tilt", -100.0, 100.0, 0.0, Unit::Percent),
    lin("spike", "Spike", 0.0, 100.0, 0.0, Unit::Percent),
    // amplitude modulation
    lin("am", "AM Amount", 0.0, 100.0, 0.0, Unit::Percent),
    toggle("flux", "Flux", false),
    lin("residual", "Residual", 0.0, 100.0, 0.0, Unit::Percent),
    // pitch and output
    lin("transpose", "Transpose", -48.0, 48.0, 0.0, Unit::Semitones),
    lin("root", "Root Key", 0.0, 127.0, 60.0, Unit::None),
    log("attack", "Attack", 1.0, 5000.0, 10.0, Unit::Ms),
    log("release", "Release", 1.0, 10000.0, 400.0, Unit::Ms),
    lin("vel", "Vel > Vol", 0.0, 100.0, 0.0, Unit::Percent),
    choice("voices", "Voices", VOICE_COUNTS, 3),
    toggle("hold", "Hold", false),
    lin("level", "Volume", -36.0, 6.0, -6.0, Unit::Db),
    lin("region_start", "Sample Start", 0.0, 100.0, 0.0, Unit::Percent),
    lin("region_end", "Sample End", 0.0, 100.0, 100.0, Unit::Percent),
    lin("gap", "Grain Length", 25.0, 400.0, 200.0, Unit::Percent),
];
pub static GRAIN_STREAM_INFO: PluginInfo = PluginInfo { id: "grain_stream", name: "Grain Stream", short_name: "Stream", category: Category::Instrument, params: &STREAM_PARAMS, is_instrument: true, audiosuite: false };

/// Grain Studio's controls that take modulation (id, name), in its knob row's order.
pub const STUDIO_TARGETS: [(&str, &str); 11] = [
    ("position", "Position"),
    ("scan", "Scan"),
    ("size", "Grain Size"),
    ("shape", "Shape"),
    ("variation", "Variation"),
    ("transpose", "Transpose"),
    ("spread", "Spread"),
    ("lfo_freq", "LFO Freq"),
    ("lfo_amt", "LFO Amt"),
    ("cutoff", "Flt Freq"),
    ("level", "Volume"),
];
/// The modulation sources (id, name), in the modulation row's order.
pub const STUDIO_SOURCES: [(&str, &str); 8] = [("key", "Key"), ("vel", "Vel"), ("bend", "Note PB"), ("slide", "Slide"), ("press", "Press"), ("env2", "Env2"), ("lfo", "LFO"), ("rand", "Rand")];

static STUDIO_PARAMS: [ParamInfo; 122] = [
    choice("mode", "Mode", STUDIO_MODES, 0),
    lin("position", "Position", 0.0, 100.0, 50.0, Unit::Percent),
    lin("scan", "Scan", -4.0, 4.0, 0.0, Unit::None),
    log("size", "Grain Size", 5.0, 1000.0, 250.0, Unit::Ms),
    lin("shape", "Shape", 0.0, 100.0, 50.0, Unit::None),
    lin("variation", "Variation", 0.0, 100.0, 0.0, Unit::Percent),
    lin("transpose", "Transpose", -48.0, 48.0, 0.0, Unit::Semitones),
    lin("spread", "Spread", 0.0, 24.0, 0.0, Unit::Semitones),
    log("lfo_freq", "LFO Freq", 0.01, 40.0, 0.5, Unit::Hz),
    lin("lfo_amt", "LFO Amt", 0.0, 100.0, 100.0, Unit::Percent),
    log("cutoff", "Flt Freq", 20.0, 20000.0, 20000.0, Unit::Hz),
    lin("level", "Volume", -36.0, 6.0, -12.0, Unit::Db),
    choice("voices", "Voices", VOICE_COUNTS, 3),
    toggle("mono", "Mono", false),
    log("glide", "Glide", 0.1, 2000.0, 1.0, Unit::Ms),
    toggle("hold", "Hold", false),
    log("a1", "Attack", 1.0, 10000.0, 10.0, Unit::Ms),
    log("d1", "Decay", 1.0, 20000.0, 1000.0, Unit::Ms),
    lin("s1", "Sustain", 0.0, 100.0, 100.0, Unit::Percent),
    log("r1", "Release", 1.0, 20000.0, 600.0, Unit::Ms),
    log("a2", "Env2 Attack", 1.0, 10000.0, 2500.0, Unit::Ms),
    log("d2", "Env2 Decay", 1.0, 20000.0, 1000.0, Unit::Ms),
    lin("s2", "Env2 Sustain", 0.0, 100.0, 100.0, Unit::Percent),
    log("r2", "Env2 Release", 1.0, 20000.0, 4500.0, Unit::Ms),
    choice("lfo_shape", "LFO Shape", LFO_SHAPES, 0),
    toggle("lfo_sync", "LFO Sync", false),
    choice("lfo_rate", "LFO Rate", crate::fx::SYNC_NAMES, 8),
    toggle("lfo_restart", "LFO Restart", false),
    toggle("filter", "Filter", true),
    choice("flt_type", "Filter Type", STUDIO_FILTERS, 0),
    lin("res", "Res", 0.0, 100.0, 10.0, Unit::Percent),
    lin("root", "Root Key", 0.0, 127.0, 60.0, Unit::None),
    lin("region_start", "Sample Start", 0.0, 100.0, 0.0, Unit::Percent),
    lin("region_end", "Sample End", 0.0, 100.0, 100.0, Unit::Percent),
    lin("m_position_key", "Position < Key", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_position_vel", "Position < Vel", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_position_bend", "Position < Note PB", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_position_slide", "Position < Slide", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_position_press", "Position < Press", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_position_env2", "Position < Env2", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_position_lfo", "Position < LFO", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_position_rand", "Position < Rand", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_scan_key", "Scan < Key", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_scan_vel", "Scan < Vel", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_scan_bend", "Scan < Note PB", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_scan_slide", "Scan < Slide", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_scan_press", "Scan < Press", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_scan_env2", "Scan < Env2", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_scan_lfo", "Scan < LFO", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_scan_rand", "Scan < Rand", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_size_key", "Grain Size < Key", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_size_vel", "Grain Size < Vel", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_size_bend", "Grain Size < Note PB", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_size_slide", "Grain Size < Slide", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_size_press", "Grain Size < Press", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_size_env2", "Grain Size < Env2", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_size_lfo", "Grain Size < LFO", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_size_rand", "Grain Size < Rand", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_shape_key", "Shape < Key", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_shape_vel", "Shape < Vel", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_shape_bend", "Shape < Note PB", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_shape_slide", "Shape < Slide", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_shape_press", "Shape < Press", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_shape_env2", "Shape < Env2", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_shape_lfo", "Shape < LFO", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_shape_rand", "Shape < Rand", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_variation_key", "Variation < Key", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_variation_vel", "Variation < Vel", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_variation_bend", "Variation < Note PB", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_variation_slide", "Variation < Slide", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_variation_press", "Variation < Press", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_variation_env2", "Variation < Env2", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_variation_lfo", "Variation < LFO", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_variation_rand", "Variation < Rand", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_transpose_key", "Transpose < Key", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_transpose_vel", "Transpose < Vel", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_transpose_bend", "Transpose < Note PB", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_transpose_slide", "Transpose < Slide", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_transpose_press", "Transpose < Press", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_transpose_env2", "Transpose < Env2", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_transpose_lfo", "Transpose < LFO", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_transpose_rand", "Transpose < Rand", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_spread_key", "Spread < Key", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_spread_vel", "Spread < Vel", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_spread_bend", "Spread < Note PB", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_spread_slide", "Spread < Slide", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_spread_press", "Spread < Press", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_spread_env2", "Spread < Env2", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_spread_lfo", "Spread < LFO", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_spread_rand", "Spread < Rand", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_freq_key", "LFO Freq < Key", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_freq_vel", "LFO Freq < Vel", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_freq_bend", "LFO Freq < Note PB", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_freq_slide", "LFO Freq < Slide", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_freq_press", "LFO Freq < Press", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_freq_env2", "LFO Freq < Env2", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_freq_lfo", "LFO Freq < LFO", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_freq_rand", "LFO Freq < Rand", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_amt_key", "LFO Amt < Key", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_amt_vel", "LFO Amt < Vel", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_amt_bend", "LFO Amt < Note PB", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_amt_slide", "LFO Amt < Slide", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_amt_press", "LFO Amt < Press", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_amt_env2", "LFO Amt < Env2", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_amt_lfo", "LFO Amt < LFO", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_lfo_amt_rand", "LFO Amt < Rand", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_cutoff_key", "Flt Freq < Key", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_cutoff_vel", "Flt Freq < Vel", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_cutoff_bend", "Flt Freq < Note PB", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_cutoff_slide", "Flt Freq < Slide", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_cutoff_press", "Flt Freq < Press", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_cutoff_env2", "Flt Freq < Env2", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_cutoff_lfo", "Flt Freq < LFO", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_cutoff_rand", "Flt Freq < Rand", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_level_key", "Volume < Key", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_level_vel", "Volume < Vel", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_level_bend", "Volume < Note PB", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_level_slide", "Volume < Slide", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_level_press", "Volume < Press", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_level_env2", "Volume < Env2", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_level_lfo", "Volume < LFO", -100.0, 100.0, 0.0, Unit::Percent),
    lin("m_level_rand", "Volume < Rand", -100.0, 100.0, 0.0, Unit::Percent),
];
pub static GRAIN_STUDIO_INFO: PluginInfo = PluginInfo { id: "grain_studio", name: "Grain Studio", short_name: "Studio", category: Category::Instrument, params: &STUDIO_PARAMS, is_instrument: true, audiosuite: false };

/// The id of a Grain Studio modulation amount: target `t`, source `s`.
pub fn mod_id(t: &str, s: &str) -> String {
    format!("m_{t}_{s}")
}

/// No modulation amount for this control and source (see `Granular::mods`).
const NO_MOD: u16 = u16::MAX;

pub fn is_grain(kind: &str) -> bool {
    matches!(kind, "grain_player" | "grain_cloud" | "grain_stream" | "grain_studio")
}

/// The granular devices with a panel of their own (the others use the knob grid).
pub fn has_own_panel(kind: &str) -> bool {
    matches!(kind, "grain_stream" | "grain_studio" | "drum_bus")
}

/// Devices whose panel shows their sample's waveform (and take a sample dropped on them).
pub fn shows_sample(kind: &str) -> bool {
    is_grain(kind) || kind == "drum_sampler"
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Player,
    Cloud,
    Stream,
    Studio,
}

const MAX_VOICES: usize = 16;
/// Those notes play on, and those a new note took, which fade out (`crate::inst::Ages::take`).
const ALL_VOICES: usize = MAX_VOICES + crate::inst::TAKEN;
const MAX_GRAINS: usize = 256;
/// Notes that may wait for one block (past them, new notes are dropped).
const GRAIN_NOTES: usize = 1024;
/// Grain positions reported for the display, at most.
const VIEW_MAX: usize = 48;

/// An attack-decay-sustain-release envelope's state.
#[derive(Clone, Copy, Default)]
struct Env {
    stage: u8,
    v: f32,
}

impl Env {
    fn start(&mut self) {
        self.stage = 1;
    }
    fn release(&mut self) {
        if self.stage != 0 {
            self.stage = 3;
        }
    }
    /// One step: attack increment, decay and release multipliers, sustain level.
    fn tick(&mut self, ai: f32, dk: f32, s: f32, rk: f32) -> f32 {
        match self.stage {
            1 => {
                self.v += ai;
                if self.v >= 1.0 {
                    self.v = 1.0;
                    self.stage = 2;
                }
            }
            2 => self.v = s + (self.v - s) * dk,
            3 => {
                self.v *= rk;
                if self.v < 1e-4 {
                    self.v = 0.0;
                    self.stage = 0;
                }
            }
            _ => {}
        }
        self.v
    }
}

#[derive(Clone, Copy, Default)]
struct Voice {
    on: bool,
    held: bool,
    note: u8,
    /// its note's id (`Plugin::note_on_id`; 0: none)
    id: u32,
    vel: f32,
    env: Env,
    env2: Env,
    /// grains due (accumulates the grain rate)
    due: f32,
    /// how Grain Random moves the next grain (-1..1): drawn for each grain, as a draw for every
    /// sample evened out to nothing (#1446)
    gap: f32,
    /// how many of its grains overlap, as the level counts them (0: not known yet; `overlap_to`)
    overlap: f32,
    /// how far Scan has moved, in seconds of the sample
    scan: f64,
    /// Loop mode: where in the loop the next grain reads (seconds)
    loop_at: f64,
    /// the note's own random value (-1..1), bend (semitones), slide and pressure (0..1)
    rand: f32,
    bend: f32,
    slide: f32,
    press: f32,
    /// the pitch sounding now (glides to `note` in Mono)
    pitch: f32,
    lfo_phase: f64,
    /// the Random LFO's level now, drawn again only when the LFO's cycle comes round
    lfo_rnd: Option<f32>,
    /// what the block's settings came to for this voice
    set: Settings,
    /// see `crate::inst::Voiced`
    cut: f32,
}
impl crate::inst::Voiced for Voice {
    fn sounding(&self) -> bool {
        self.on && self.cut >= 0.0
    }
    fn cut(&mut self) -> &mut f32 {
        &mut self.cut
    }
}

impl Voice {
    /// `overlap` one sample nearer to `to`, as the grains themselves come and go: those above it
    /// play out, those missing are made over a grain's length. (At once, a note's level jumped as
    /// another note changed its share of the grains - #1449.)
    fn overlap_to(&mut self, to: f32, sr: f32) -> f32 {
        let per = 1.0 / (self.set.size * sr).max(1.0);
        self.overlap = if self.overlap <= 0.0 {
            to
        } else if self.overlap > to {
            (self.overlap - self.overlap * per).max(to)
        } else {
            self.overlap + (to - self.overlap) * per
        };
        self.overlap
    }
}

/// One voice's settings for a block, after key tracking and modulation.
#[derive(Clone, Copy, Default)]
struct Settings {
    pos: f64,
    spray: f64,
    size: f32,
    rate: f32,
    semis: f32,
    spread_st: f32,
    shape: f32,
    variation: f32,
    gain: f32,
    pan: f32,
    cutoff: f32,
    lfo: f32,
    /// Scan's speed (seconds of the sample per second) and the grain rate's random swing
    scan_speed: f64,
    rate_random: f32,
}

#[derive(Clone, Copy, Default)]
struct Grain {
    on: bool,
    voice: usize,
    pos: f64,
    step: f64,
    age: u32,
    len: u32,
    gl: f32,
    gr: f32,
    amp: f32,
    /// the window's shape for this grain (kind-specific)
    shape: f32,
}

/// The granular instruments.
pub struct Granular {
    kind: Kind,
    p: Params,
    sr: f32,
    tempo: f64,
    bars: crate::fx::Bars,
    sample: Option<Arc<dyn SampleSource>>,
    voices: [Voice; ALL_VOICES],
    grains: Vec<Grain>,
    rng: crate::dsp_common::Rng,
    filt: [Biquad; 2],
    fkey: (f32, f32),
    events: Vec<crate::inst::NoteEv>,
    lfo_phase: f64,
    /// shared expression from plain MIDI (pitch bend in semitones, CC 74 slide, channel pressure)
    bend: f32,
    slide: f32,
    press: f32,
    /// the pitch bend as last sent (-1..1), its range in semitones (RPN 0, like the other
    /// instruments: 2 until set) and which parts of RPN 0 are picked (CC 101 and 100 at 0)
    bend_norm: f32,
    bend_range: f32,
    rpn: u8,
    /// each note's own expression (bend, slide, pressure) as last given: a voice starting in a
    /// later part of the block takes it then, like the Duo Synth
    nexpr: Vec<(u32, u8, [f32; 3])>,
    /// the sustain pedal (CC 64): down, and the notes it holds (note, id)
    pedal: bool,
    pedal_held: Vec<(u8, u32)>,
    /// where grains play now, for the display: (position 0..1, level) pairs, flattened
    view: Vec<f32>,
    /// Each control's place, by id: a hash look-up, not a scan with string compares over up to
    /// 122 controls (one ran per sample per voice - #394).
    ix: std::collections::HashMap<&'static str, usize>,
    /// Grain Studio: for each control, the places of its modulation amounts from the eight
    /// sources (`NO_MOD`: none), worked out once - their ids were built with `format!` for each
    /// source every time a value was asked for, hundreds of strings a block (#45).
    mods: Vec<[u16; 8]>,
    /// each voice's own filter (Grain Studio) and what it was set for
    vfilt: Vec<[Biquad; 4]>,
    vfkey: [(f32, f32, u8); ALL_VOICES],
    /// Grain Stream's window controls for this block (tilt, flatness, spike), read once
    win: (f32, f32, f32),
    /// which voice a new note takes (#833)
    ages: crate::inst::Ages,
}

fn bq() -> Biquad {
    Biquad::new(soundcraft_dsp::biquad::Coeffs::design(FilterType::LowPass, 20000.0, 0.7, 0.0, 48000.0))
}

impl Granular {
    /// A block with nothing to play from (no sample, or one too short or unreadable): the
    /// queued notes still start and stop (so a sample that comes later plays the held ones), a
    /// released voice ends now, and the events' list goes back for the next block.
    fn pass_events_unplayed(&mut self, mut evs: Vec<crate::inst::NoteEv>) {
        for &(_, note, vel, id) in &evs {
            if vel > 0 { self.start(note, vel, id) } else { self.stop(note, id) }
        }
        self.end_released();
        evs.clear();
        self.events = evs;
        self.nexpr.clear();
        self.view.clear();
    }
    pub fn player() -> Self {
        Self::of(Kind::Player, &GRAIN_PLAYER_INFO)
    }
    pub fn cloud() -> Self {
        Self::of(Kind::Cloud, &GRAIN_CLOUD_INFO)
    }
    pub fn stream() -> Self {
        Self::of(Kind::Stream, &GRAIN_STREAM_INFO)
    }
    pub fn studio() -> Self {
        Self::of(Kind::Studio, &GRAIN_STUDIO_INFO)
    }
    fn of(kind: Kind, info: &'static PluginInfo) -> Self {
        let ix: std::collections::HashMap<&'static str, usize> = info.params.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        let mods = info.params.iter().map(|p| std::array::from_fn(|k| ix.get(mod_id(p.id, STUDIO_SOURCES[k].0).as_str()).map_or(NO_MOD, |&i| i as u16))).collect();
        Self {
            ages: Default::default(),
            kind,
            p: Params::new(info),
            sr: 48000.0,
            bars: Default::default(),
            tempo: 120.0,
            sample: None,
            voices: [Voice::default(); ALL_VOICES],
            grains: vec![Grain::default(); MAX_GRAINS],
            rng: crate::dsp_common::Rng(0x1234_5678),
            filt: [bq(), bq()],
            fkey: (-1.0, -1.0),
            // (room for all the queue takes: 1,024 notes and note-offs up to 2,048)
            events: Vec::with_capacity(crate::inst::queue_room(GRAIN_NOTES)),
            lfo_phase: 0.0,
            bend: 0.0,
            slide: 0.0,
            press: 0.0,
            bend_norm: 0.0,
            bend_range: 2.0,
            rpn: 0,
            // (room for all 128 a block may give: made with 16, a busy MPE block grew it - #140)
            nexpr: Vec::with_capacity(128),
            pedal: false,
            pedal_held: Vec::with_capacity(128),
            view: Vec::with_capacity(VIEW_MAX * 2),
            ix,
            mods,
            vfilt: (0..ALL_VOICES).map(|_| [bq(), bq(), bq(), bq()]).collect(),
            vfkey: [(-1.0, -1.0, 255); ALL_VOICES],
            win: (0.0, 0.0, 0.0),
        }
    }
    /// A control's value by id (its default's 0 when the device has no such control).
    fn g(&self, id: &str) -> f32 {
        #[cfg(test)]
        if id == "flt_type" {
            FLT_TYPE_READS.with(|c| c.set(c.get() + 1));
        }
        self.ix.get(id).map_or(0.0, |&i| self.p.g(i))
    }
    fn has(&self, id: &str) -> bool {
        self.ix.contains_key(id)
    }
    fn on(&self, id: &str) -> bool {
        self.g(id) >= 0.5
    }
    fn rand(&mut self) -> f32 {
        self.rng.next()
    }
    fn max_voices(&self) -> usize {
        match self.kind {
            Kind::Stream | Kind::Studio => {
                if self.kind == Kind::Studio && self.on("mono") {
                    1
                } else {
                    VOICE_N[(self.g("voices").round() as usize).min(VOICE_N.len() - 1)]
                }
            }
            _ => 8,
        }
    }
    /// The part of the sample in use, in frames.
    fn region(&self, frames: usize) -> (f64, f64) {
        let (a, b) = (self.g("region_start").clamp(0.0, 100.0), if self.has("region_end") { self.g("region_end").clamp(0.0, 100.0) } else { 100.0 });
        let (lo, hi) = (a.min(b) as f64 / 100.0 * frames as f64, a.max(b) as f64 / 100.0 * frames as f64);
        if hi - lo < 4.0 { (0.0, frames as f64) } else { (lo, hi) }
    }
    /// With no sample to play, voices whose notes were let go end at once (their release can't
    /// play); latched ones (Hold) and held ones stay.
    fn end_released(&mut self) {
        for v in self.voices.iter_mut().filter(|v| v.on && v.env.stage == 3) {
            v.on = false;
        }
    }
    /// The expression note `id` (or, without an id, pitch `note`) was given this block.
    fn expr_of(&self, id: u32, note: u8) -> Option<[f32; 3]> {
        self.nexpr.iter().find(|e| id != 0 && e.0 == id).or_else(|| self.nexpr.iter().find(|e| e.0 == 0 && e.1 == note)).map(|e| e.2)
    }
    fn start(&mut self, note: u8, vel: u8, id: u32) {
        let hold = (self.kind == Kind::Stream || self.kind == Kind::Studio) && self.on("hold");
        if hold {
            // Hold: a new chord lets the held one go
            if self.voices.iter().all(|v| !v.on || !v.held) {
                for v in self.voices.iter_mut().filter(|v| v.on) {
                    v.held = false;
                    v.env.release();
                    v.env2.release();
                }
            }
        }
        let max = self.max_voices();
        let mono = self.kind == Kind::Studio && self.on("mono");
        // the note's own expression as given for this block (none: at rest)
        let [bend, slide, press] = self.expr_of(id, note).unwrap_or([0.0; 3]);
        if mono {
            // one voice: a new note while one sounds glides there and keeps the envelopes going
            // - with the new note's expression, not the last note's bend
            if let Some(v) = self.voices.iter_mut().find(|v| v.on) {
                v.note = note;
                v.id = id;
                v.vel = vel as f32 / 127.0;
                v.held = true;
                (v.bend, v.slide, v.press) = (bend, slide, press);
                if v.env.stage == 3 {
                    v.env.start();
                    v.env2.start();
                }
                return;
            }
        }
        // (a free voice, else the one started longest ago: the quietest was a voice just started
        // in its attack, so a chord's notes took each other's voices - #833)
        let (k, gone) = self.ages.take(&mut self.voices, max);
        let r = self.rand() * 2.0 - 1.0;
        let restart = self.on("lfo_restart");
        // (the grains of the note it played go with it, to where it fades out: they would sound on at the
        // old pitch with the new note's level - #515)
        if let Some(to) = gone {
            for g in self.grains.iter_mut().filter(|g| g.on) {
                if g.voice == to {
                    g.on = false;
                } else if g.voice == k {
                    g.voice = to;
                }
            }
            self.vfilt.swap(k, to);
            self.vfkey.swap(k, to);
        }
        for g in self.grains.iter_mut().filter(|g| g.on && g.voice == k) {
            g.on = false;
        }
        let v = &mut self.voices[k];
        *v = Voice { on: true, held: true, note, id, vel: vel as f32 / 127.0, due: 1.0, rand: r, pitch: note as f32, bend, slide, press, ..Default::default() };
        v.env.start();
        v.env2.start();
        // (each Grain Studio voice runs its own LFO, so its rate and amount can be modulated
        // per note; free-running, it starts where the shared one is)
        v.lfo_phase = if restart { 0.0 } else { self.lfo_phase };
        self.vfkey[k] = (-1.0, -1.0, 255);
        for f in self.vfilt[k].iter_mut() {
            f.reset();
        }
    }
    /// A note-off: its own note's voice (by id; one already let go just goes on). With no voice of
    /// that id (taken by another note, or a source that lost it) only held voices of the pitch
    /// that have no id go - never another finger's note; without an id, every held voice of it.
    fn stop(&mut self, note: u8, id: u32) {
        let hold = (self.kind == Kind::Stream || self.kind == Kind::Studio) && self.on("hold");
        let mine = id != 0 && self.voices.iter().any(|v| v.on && v.id == id);
        for v in self.voices.iter_mut().filter(|v| v.on && v.held && if mine { v.id == id } else if id != 0 { v.note == note && v.id == 0 } else { v.note == note }) {
            if hold {
                // held: it sounds on until the next chord (marked as let go)
                v.held = false;
                continue;
            }
            v.held = false;
            v.env.release();
            v.env2.release();
        }
    }

    /// An LFO's value (-1..1) at `phase` (cycles).
    fn lfo_value(shape: usize, phase: f64, rnd: f32) -> f32 {
        let ph = phase.fract() as f32;
        match shape {
            1 => 1.0 - 4.0 * (ph - 0.5).abs(),
            2 => ph * 2.0 - 1.0,
            3 => 1.0 - ph * 2.0,
            4 => if ph < 0.5 { 1.0 } else { -1.0 },
            5 => rnd,
            _ => (ph * std::f32::consts::TAU).sin(),
        }
    }

    /// Grain Studio: control `t`'s value for a voice with its modulation added (the amounts move
    /// the control across its range: 100 % with a full source travels the whole way).
    fn studio_value(&self, t: &str, src: &[f32; 8]) -> f32 {
        let Some(&i) = self.ix.get(t) else { return 0.0 };
        let info = &self.p.info.params[i];
        let mut n = info.to_normalized(self.p.g(i));
        for (k, &m) in self.mods[i].iter().enumerate() {
            let a = if m == NO_MOD { 0.0 } else { self.p.g(m as usize) };
            if a != 0.0 {
                n += a / 100.0 * src[k];
            }
        }
        info.from_normalized(n.clamp(0.0, 1.0))
    }

    /// Works out every sounding voice's settings for this block.
    fn settle(&mut self, frames_src: usize, ssr: f64, n: usize) {
        let kind = self.kind;
        let (rs, re) = self.region(frames_src);
        let rl = re - rs;
        let bs = n as f64 / self.sr as f64;
        // the shared LFO
        let lfo_hz = match kind {
            Kind::Stream => 1.0 / self.g("lfo_cycle").max(0.01) as f64,
            Kind::Studio if self.on("lfo_sync") => {
                self.tempo / 60.0 / self.bars.sync(self.g("lfo_rate").round()).0
            }
            Kind::Studio => self.g("lfo_freq") as f64,
            _ => 0.0,
        };
        let lfo_shape = self.g("lfo_shape").round() as usize;
        let lfo_rnd = self.rand() * 2.0 - 1.0;
        let root = self.g("root").round();
        if kind == Kind::Stream {
            self.win = (self.g("tilt") / 100.0, self.g("win_shape") / 100.0, self.g("spike") / 100.0);
        }
        let freeze = kind == Kind::Cloud && self.on("freeze");
        let share = self.grain_share() as f32;
        let glide = if self.kind == Kind::Studio { (-(bs as f32) / (self.g("glide") * 0.001).max(1e-4)).exp() } else { 0.0 };
        for vi in 0..ALL_VOICES {
            if !self.voices[vi].on {
                continue;
            }
            let v = self.voices[vi];
            let mut st = Settings::default();
            // the pitch, gliding in Mono
            // (in the Set's tuning, as every instrument: its cents for this key)
            let tuned = soundcraft_dsp::tune_cents(v.note) / 100.0;
            let pitch = tuned + if kind == Kind::Studio { v.note as f32 + (v.pitch - v.note as f32) * glide } else { v.note as f32 };
            let note_semis = pitch - root + self.g("transpose") + v.bend + self.bend;
            // (Grain Stream keeps a phase of its own per voice when LFO Key scales its rate - else
            // the shared phase moved on unscaled and the key did nothing - or with Restart)
            let own = kind == Kind::Studio || kind == Kind::Stream && (self.on("lfo_restart") || self.g("lfo_key") != 0.0);
            let mut lfo_ph = if own { v.lfo_phase } else { self.lfo_phase };
            let ph_before = lfo_ph;
            // Grain Studio: the LFO's rate and amount take their modulation (from the sources
            // as they were last block, the LFO's own included)
            let prev = if kind == Kind::Studio {
                let key = ((v.note as f32 - 60.0) / 48.0).clamp(-1.0, 1.0);
                [key, v.vel, ((v.bend + self.bend) / 48.0).clamp(-1.0, 1.0), v.slide.max(self.slide), v.press.max(self.press), v.env2.v, v.set.lfo, v.rand]
            } else {
                [0.0; 8]
            };
            let key_rate = match kind {
                Kind::Stream => 2f64.powf((note_semis * self.g("lfo_key") / 100.0) as f64 / 12.0),
                Kind::Studio if !self.on("lfo_sync") => self.studio_value("lfo_freq", &prev) as f64 / (self.g("lfo_freq") as f64).max(1e-4),
                _ => 1.0,
            };
            lfo_ph += lfo_hz * key_rate * bs;
            let lfo_amt = if kind == Kind::Studio { self.studio_value("lfo_amt", &prev) / 100.0 } else { 1.0 };
            // (the Random shape holds one level a cycle, at the LFO's rate: a new one only when
            // the cycle comes round, not every block)
            let rnd = match v.lfo_rnd {
                Some(r) if lfo_ph.floor() == ph_before.floor() => r,
                _ => lfo_rnd,
            };
            let lfo = Self::lfo_value(lfo_shape, lfo_ph, rnd) * lfo_amt;
            st.lfo = lfo;
            match kind {
                Kind::Player | Kind::Cloud => {
                    st.pos = rs + self.g("position") as f64 / 100.0 * rl + v.scan * ssr;
                    st.spray = self.g("spray") as f64 * 0.001 * ssr;
                    st.size = self.g("size") * 0.001;
                    st.rate = self.g("density");
                    st.semis = note_semis;
                    st.shape = self.g("shape").round();
                    st.gain = v.vel;
                    st.pan = self.g("spread") / 100.0;
                    st.cutoff = 20000.0;
                }
                Kind::Stream => {
                    let rate = self.g("rate") * 2f32.powf(note_semis * self.g("rate_key") / 100.0 / 12.0) * (1.0 + self.g("rate_lfo") / 100.0 * lfo * 0.9);
                    st.rate = rate.clamp(0.2, 2000.0);
                    // each grain lasts Grain Length (% of the gap between grains)
                    st.size = (self.g("gap") / 100.0 / st.rate).clamp(0.002, 2.0);
                    let key_pos = self.g("pos_key") / 100.0 * (v.note as f32 - root) / 12.0 * 0.1;
                    let lfo_pos = self.g("pos_lfo") / 100.0 * lfo * 0.5;
                    // Scan moves within Scan Distance of the file position, bent by its curve
                    let dist = (self.g("scan_dist") / 100.0) as f64 * rl;
                    let moved = v.scan * ssr;
                    let within = if dist > 1.0 { moved.rem_euclid(dist) / dist } else { 0.0 };
                    let curved = within.powf(self.g("scan_curve") as f64) * dist;
                    // (exactly the end stays the end: `spawn`)
                    let p = (self.g("position") / 100.0 + key_pos + lfo_pos) as f64;
                    st.pos = rs + if p == 1.0 { p } else { p.rem_euclid(1.0) } * rl + curved;
                    st.spray = self.g("spray") as f64 * 0.001 * ssr;
                    st.semis = note_semis;
                    st.gain = 1.0 - self.g("vel") / 100.0 * (1.0 - v.vel);
                    st.pan = self.g("spread") / 100.0;
                    st.cutoff = 20000.0;
                }
                Kind::Studio => {
                    let env2 = v.env2.v;
                    let key = ((v.note as f32 - 60.0) / 48.0).clamp(-1.0, 1.0);
                    let src = [key, v.vel, ((v.bend + self.bend) / 48.0).clamp(-1.0, 1.0), v.slide.max(self.slide), v.press.max(self.press), env2, lfo, v.rand];
                    let val = |t: &str| self.studio_value(t, &src);
                    st.pos = rs + val("position") as f64 / 100.0 * rl + v.scan * ssr;
                    st.size = val("size") * 0.001;
                    st.shape = val("shape");
                    st.variation = val("variation") / 100.0;
                    st.semis = pitch - root + val("transpose") + v.bend + self.bend;
                    st.spread_st = val("spread");
                    st.gain = db_to_gain(val("level"));
                    st.cutoff = if self.on("filter") { val("cutoff") } else { 20000.0 };
                    st.pan = 0.3 + st.variation * 0.7;
                    // the grain rate: Classic and Loop overlap four grains, Cloud scatters them
                    st.rate = match self.g("mode").round() as usize {
                        2 => (6.0 / st.size.max(0.005)).min(400.0),
                        _ => (4.0 / st.size.max(0.005)).min(400.0),
                    };
                    st.spray = st.variation as f64 * rl * 0.25;
                }
            }
            st.scan_speed = match kind {
                Kind::Player | Kind::Cloud => if freeze { 0.0 } else { self.g("scan") as f64 / 100.0 },
                Kind::Stream => {
                    let key = 2f64.powf(((v.note as f32 - root) * self.g("scan_key") / 100.0) as f64 / 12.0);
                    let vel = 1.0 + (self.g("scan_vel") / 100.0 * (v.vel - 0.5) * 2.0) as f64;
                    self.g("scan") as f64 / 100.0 * key * vel.max(0.0)
                }
                Kind::Studio => {
                    let key = ((v.note as f32 - 60.0) / 48.0).clamp(-1.0, 1.0);
                    let src = [key, v.vel, ((v.bend + self.bend) / 48.0).clamp(-1.0, 1.0), v.slide.max(self.slide), v.press.max(self.press), v.env2.v, lfo, v.rand];
                    self.studio_value("scan", &src) as f64
                }
            };
            st.rate_random = if kind == Kind::Stream { self.g("rate_random") / 100.0 } else { 0.0 };
            // no more grains a second than its share lets sound one after the other: asked for more,
            // it used its share up in a burst, then none began until they ended, and the level
            // swung once every Grain Size (#1538)
            let long = st.size * match (kind, self.g("mode").round() as usize) {
                (Kind::Studio, 1) => 0.5,
                // (Cloud's sizes vary: how long one is on average)
                (Kind::Studio, 2) => 0.75 + st.variation * 0.5,
                _ => 1.0,
            };
            st.rate = st.rate.min(self.sr / ((long * self.sr).max(16.0) / share + 1.0));
            let vref = &mut self.voices[vi];
            vref.set = st;
            vref.lfo_phase = lfo_ph;
            vref.lfo_rnd = Some(rnd);
            // (kept without the key's tuning, which the next block adds again: kept with it,
            // the offset piled up block after block - #511)
            vref.pitch = pitch - tuned;
        }
        self.lfo_phase += lfo_hz * bs;
    }

    /// How many grains one voice may hold: an equal share of the pool among the voices
    /// sounding, so a chord's later notes get theirs (#849: the first note took the whole pool
    /// at a high Density and long Grain Size, and the third was silent).
    fn grain_share(&self) -> usize {
        let sounding = self.voices[..MAX_VOICES].iter().filter(|v| v.on).count().max(1);
        (MAX_GRAINS / sounding).max(1)
    }

    /// One new grain for voice `vi` (none while it holds its share, `grain_share`).
    fn spawn(&mut self, vi: usize, frames: usize, ssr: f64) {
        // (a voice another note took only fades: no new ones for it)
        if self.voices[vi].cut != 0.0 {
            return;
        }
        if self.grains.iter().filter(|g| g.on && g.voice == vi).count() >= self.grain_share() {
            return;
        }
        let kind = self.kind;
        let (rs, re) = self.region(frames);
        let rl = re - rs;
        let v = self.voices[vi];
        let st = v.set;
        let mut size = st.size;
        let at_end = st.pos == re;
        // where: Position (and Scan), scattered by Spray
        let r = self.rand();
        let offset = match kind {
            Kind::Stream => {
                // Spray's way and slope: how the scatter is spread
                let slope = self.g("slope").max(0.05);
                let mag = r.powf(slope) as f64 * st.spray;
                match self.g("spray_way").round() as usize {
                    1 => mag,
                    2 => -mag,
                    _ => if self.rand() < 0.5 { mag } else { -mag },
                }
            }
            _ => (r as f64 * 2.0 - 1.0) * st.spray,
        };
        let mut at = st.pos + offset;
        if kind == Kind::Studio {
            match self.g("mode").round() as usize {
                // Loop: grains read on through a loop Grain Size long, from Position
                1 => {
                    let loop_len = (st.size as f64 * ssr).max(16.0);
                    at = st.pos + (v.loop_at * ssr).rem_euclid(loop_len);
                    size = st.size * 0.5;
                }
                // Cloud: sizes vary, grains wander
                2 => {
                    size = st.size * (0.5 + self.rand() * (0.5 + st.variation));
                    at += (self.rand() as f64 * 2.0 - 1.0) * (st.size as f64 * ssr);
                }
                _ => {}
            }
        }
        // pitch: the note, a little Pitch Spray, Spread, the odd octave jump or reversed grain
        let mut semis = st.semis;
        match kind {
            Kind::Player | Kind::Cloud => semis += (self.rand() * 2.0 - 1.0) * self.g("pitch_spray") / 100.0,
            Kind::Studio => semis += (self.rand() * 2.0 - 1.0) * st.spread_st,
            Kind::Stream => {}
        }
        if kind == Kind::Cloud && self.rand() * 100.0 < self.g("octaves") {
            semis += if self.rand() < 0.5 { -12.0 } else { 12.0 };
        }
        let mut step = 2f64.powf(semis as f64 / 12.0) * ssr / self.sr as f64;
        if kind == Kind::Cloud && self.rand() * 100.0 < self.g("reverse") {
            step = -step;
        }
        // (Position at the very end, and nothing scanned: the last grain's worth of the sample. Its end
        // is where it comes round to its start, and that was played - #1705. One read backwards starts
        // there)
        if at_end && step > 0.0 {
            let last = st.size as f64 * ssr * 2f64.powf(st.semis as f64 / 12.0);
            at += (re - last.max(1.0)).max(rs) - re;
        } else if at_end {
            at -= 1.0;
        }
        let mut pos = rs + (at - rs).rem_euclid(rl);
        // (and with no room before it, a grain further in: it came round to the end, and a Position of
        // 0 % played how the sample ends - #1786)
        let long = size as f64 * self.sr as f64 * -step;
        if step < 0.0 && pos - rs < long {
            pos = (rs + long).min(re - 1.0).max(rs);
        }
        // where in the stereo field
        let pan = (self.rand() * 2.0 - 1.0) * st.pan;
        let a = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        // Grain Stream's amplitude modulation: each grain a little (or, with Flux, randomly)
        // quieter, never below Residual
        let mut amp = 1.0;
        if kind == Kind::Stream {
            let am = self.g("am") / 100.0;
            if am > 0.0 {
                let depth = if self.on("flux") { self.rand() } else { 0.5 + 0.5 * (st.lfo * 0.5 + 0.5) };
                amp = (1.0 - am * depth).max(self.g("residual") / 100.0);
            }
        }
        let len = ((size * self.sr) as u32).max(16);
        let shape = match kind {
            Kind::Player | Kind::Cloud => st.shape,
            Kind::Studio => st.shape,
            Kind::Stream => self.g("window").round(),
        };
        // (with none free, the quietest one of a voice that fades out: all of them in use, the new note's
        // first grains were dropped and it began late - #1792)
        let free = self.grains.iter().position(|g| !g.on).or_else(|| {
            let level = |g: &Grain| self.window(g.shape, g.age as f32 / g.len as f32) * g.amp * self.voices[g.voice].cut;
            let fades = self.grains.iter().enumerate().filter(|(_, g)| self.voices[g.voice].cut != 0.0);
            fades.min_by(|a, b| level(a.1).total_cmp(&level(b.1))).map(|f| f.0)
        });
        if let Some(gr) = free.and_then(|k| self.grains.get_mut(k)) {
            *gr = Grain { on: true, voice: vi, pos, step, age: 0, len, gl: a.cos(), gr: a.sin(), amp, shape };
        }
    }

    /// A grain's window at `t` (0..1 through it).
    fn window(&self, shape: f32, t: f32) -> f32 {
        match self.kind {
            Kind::Player | Kind::Cloud => match shape as usize {
                1 => 1.0 - (2.0 * t - 1.0).abs(),
                2 => (t.min(1.0 - t) * 8.0).min(1.0),
                3 => (-t * 6.0).exp() * (t * 60.0).min(1.0),
                _ => (std::f32::consts::PI * t).sin().powi(2),
            },
            Kind::Studio => {
                // Shape: 0 sharp attack and a falling tail, 50 smooth, 100 nearly flat
                let s = shape / 100.0;
                let smooth = (std::f32::consts::PI * t).sin().powi(2);
                if s < 0.5 {
                    let perc = (-t * 6.0).exp() * (t * 60.0).min(1.0);
                    perc + (smooth - perc) * s * 2.0
                } else {
                    let taper = (1.0 - (s - 0.5) * 2.0 * 0.92).max(0.04);
                    let e = t.min(1.0 - t) / (taper * 0.5);
                    if e >= 1.0 { 1.0 } else { (std::f32::consts::FRAC_PI_2 * e).sin().powi(2) }
                }
            }
            Kind::Stream => {
                // Tilt moves the peak earlier or later, Window Shape flattens the top, Spike
                // sharpens it
                let (tilt, flat, spike) = self.win;
                let tt = if tilt.abs() > 1e-3 { t.powf(2f32.powf(tilt * 1.5)) } else { t };
                let mut w = match shape as usize {
                    1 => {
                        let x = std::f32::consts::TAU * tt;
                        0.42 - 0.5 * x.cos() + 0.08 * (2.0 * x).cos()
                    }
                    2 => {
                        let e = tt.min(1.0 - tt) / 0.05;
                        if e >= 1.0 { 1.0 } else { e.max(0.0) }
                    }
                    3 => 1.0 - (2.0 * tt - 1.0).abs(),
                    _ => (std::f32::consts::PI * tt).sin().powi(2),
                };
                if flat > 0.0 {
                    w = (w * (1.0 + flat * 4.0)).min(1.0);
                }
                if spike > 0.0 {
                    w = w.max(0.0).powf(1.0 + spike * 6.0);
                }
                w.max(0.0)
            }
        }
    }

    /// The envelope's increment and multipliers for the device's controls.
    fn env_coefs(&self, which: u8) -> (f32, f32, f32, f32) {
        let sr = self.sr;
        let (a, d, s, r) = match (self.kind, which) {
            (Kind::Studio, 2) => (self.g("a2"), self.g("d2"), self.g("s2") / 100.0, self.g("r2")),
            (Kind::Studio, _) => (self.g("a1"), self.g("d1"), self.g("s1") / 100.0, self.g("r1")),
            (Kind::Stream, _) => (self.g("attack"), 1.0, 1.0, self.g("release")),
            _ => (self.g("attack"), self.g("decay"), self.g("sustain") / 100.0, self.g("release")),
        };
        (1.0 / ((a * 0.001).max(0.0005) * sr), (-1.0 / ((d * 0.001).max(0.0005) * sr)).exp(), s, (-1.0 / ((r * 0.001).max(0.0005) * sr)).exp())
    }
}

impl Plugin for Granular {
    fn info(&self) -> &'static PluginInfo {
        self.p.info
    }
    fn set_param(&mut self, id: &str, v: f32) -> bool {
        self.p.set(id, v)
    }
    fn param(&self, id: &str) -> Option<f32> {
        self.p.get(id)
    }
    fn prepare(&mut self, sr: f32, _m: usize, _c: usize) {
        self.sr = sr.max(1.0);
        self.fkey = (-1.0, -1.0);
        self.vfkey = [(-1.0, -1.0, 255); ALL_VOICES];
    }
    fn reset(&mut self) {
        self.all_notes_off();
        // (silent at once: the voices end too - left on in their release, they kept spawning
        // grains for as long as it lasted, up to 20 s - #655)
        for v in self.voices.iter_mut() {
            v.on = false;
            v.env = Env::default();
            v.env2 = Env::default();
        }
        self.grains.iter_mut().for_each(|g| g.on = false);
        self.filt.iter_mut().for_each(Biquad::reset);
    }
    fn set_transport(&mut self, t: &Transport) {
        self.tempo = t.tempo.max(1.0);
        self.bars = crate::fx::Bars::at(t);
    }
    fn set_sample(&mut self, sample: Option<Arc<dyn SampleSource>>) -> bool {
        self.sample = sample;
        self.grains.iter_mut().for_each(|g| g.on = false);
        true
    }
    fn note_on(&mut self, offset: usize, note: u8, velocity: u8) {
        self.note_on_id(offset, note, velocity, 0);
    }
    fn note_off(&mut self, offset: usize, note: u8) {
        self.note_off_id(offset, note, 0);
    }
    // notes told apart by id: two of one pitch are two voices, each let go by its own note-off
    // and given its own expression
    fn note_ids(&self) -> bool {
        true
    }
    // (the queue is bounded: past 1,024 waiting, new notes are dropped; a note-off is never
    // lost, and never grows it past its room - `queue_note`)
    fn note_on_id(&mut self, offset: usize, note: u8, velocity: u8, id: u32) {
        // (a key struck again under the pedal is a new note: pedal-up doesn't end it)
        if id == 0 {
            self.pedal_held.retain(|h| !(h.0 == note && h.1 == 0));
        }
        crate::inst::queue_note(&mut self.events, (offset, note, velocity.max(1), id), GRAIN_NOTES);
    }
    fn note_off_id(&mut self, offset: usize, note: u8, id: u32) {
        // the sustain pedal holds the note until it comes up
        if self.pedal {
            crate::inst::pedal_hold(&mut self.pedal_held, note, id);
            return;
        }
        crate::inst::queue_note(&mut self.events, (offset, note, 0, id), GRAIN_NOTES);
    }
    fn midi(&mut self, offset: usize, msg: [u8; 3]) {
        // shared expression: pitch bend (two semitones), slide (CC 74) and pressure
        match msg[0] & 0xF0 {
            0xE0 => {
                self.bend_norm = ((((msg[2] as i32 & 0x7F) << 7) | (msg[1] as i32 & 0x7F)) - 8192) as f32 / 8192.0;
                self.bend = self.bend_norm * self.bend_range;
            }
            // RPN 0 (pitch bend range), as the other instruments read it: CC 101 and 100 at 0
            // pick it, CC 6 sets the semitones; another RPN (the null one) ends it
            0xB0 if msg[1] == 101 => self.rpn = if msg[2] == 0 { self.rpn | 1 } else { self.rpn & !1 },
            0xB0 if msg[1] == 100 => self.rpn = if msg[2] == 0 { self.rpn | 2 } else { self.rpn & !2 },
            // (an NRPN picked instead: the data after it is not the bend range - #1120)
            0xB0 if matches!(msg[1], 98 | 99) => self.rpn = 0,
            0xB0 if msg[1] == 6 && self.rpn == 3 => {
                self.bend_range = (msg[2] & 0x7F).clamp(1, 48) as f32;
                self.bend = self.bend_norm * self.bend_range;
            }
            0xB0 if msg[1] == 74 => self.slide = msg[2] as f32 / 127.0,
            0xD0 => self.press = msg[1] as f32 / 127.0,
            // (and a key's own, for the notes it plays - #1793)
            0xA0 => {
                for v in self.voices.iter_mut().filter(|v| v.on && v.held && v.note == msg[1]) {
                    v.press = (msg[2] & 0x7F) as f32 / 127.0;
                }
            }
            // the sustain pedal: up lets go of what it held. Reset All Controllers lifts it, with
            // bend, slide and pressure back to rest (#1365)
            0xB0 if msg[1] == 64 || msg[1] == 121 => {
                self.pedal = msg[1] == 64 && msg[2] >= 64;
                if msg[1] == 121 {
                    self.bend_norm = 0.0;
                    self.bend = 0.0;
                    self.slide = 0.0;
                    self.press = 0.0;
                    self.voices.iter_mut().for_each(|v| v.press = 0.0);
                }
                if !self.pedal {
                    while let Some((n, id)) = self.pedal_held.pop() {
                        crate::inst::queue_note(&mut self.events, (offset, n, 0, id), GRAIN_NOTES);
                    }
                }
            }
            // All Notes Off (and All Sound Off, silent at once), as every instrument
            0xB0 if msg[1] == 123 || msg[1] == 120 => {
                self.slide = 0.0;
                self.press = 0.0;
                if msg[1] == 120 { self.reset() } else { self.all_notes_off() }
            }
            _ => {}
        }
    }
    fn per_note_expression(&self) -> bool {
        self.kind == Kind::Studio
    }
    fn note_expression(&mut self, note: u8, bend: f32, slide: f32, pressure: f32) {
        self.note_expression_id(note, 0, bend, slide, pressure);
    }
    fn note_expression_id(&mut self, note: u8, id: u32, bend: f32, slide: f32, pressure: f32) {
        // kept for the block, for a voice that starts later in it (its note-on still waits),
        // and given to the held voice playing the note now (by id, else by pitch) - not to one
        // of the same pitch that is fading out
        if self.nexpr.len() < 128 {
            self.nexpr.push((id, note, [bend, slide, pressure]));
        }
        for v in self.voices.iter_mut().filter(|v| v.on && v.held && if id != 0 { v.id == id } else { v.note == note }) {
            v.bend = bend;
            v.slide = slide;
            v.press = pressure;
        }
    }
    fn all_notes_off(&mut self) {
        // (notes queued for this block don't start after it: nothing would end them - #514)
        self.events.clear();
        // (the pedal is up and holds nothing: a note-off after this isn't held back)
        self.pedal = false;
        self.pedal_held.clear();
        for v in self.voices.iter_mut() {
            v.held = false;
            v.env.release();
            v.env2.release();
        }
    }
    fn tail_samples(&self) -> usize {
        (self.sr * 20.0) as usize
    }
    fn display_points(&self, out: &mut Vec<f32>) {
        out.extend_from_slice(&self.view);
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let n = io.iter().map(|c| c.len()).min().unwrap_or(0).min(frames);
        for c in io.iter_mut() {
            c[..n].fill(0.0);
        }
        let mut evs = std::mem::take(&mut self.events);
        crate::inst::sort_by_offset(&mut evs);
        // Hold off: the notes it latched (let go, still sounding) are let go now - they droned
        // on until Stop, as only a new chord with Hold on let them go (#830)
        if (self.kind == Kind::Stream || self.kind == Kind::Studio) && !self.on("hold") {
            for v in self.voices.iter_mut().filter(|v| v.on && !v.held && v.env.stage < 3) {
                v.env.release();
                v.env2.release();
            }
        }
        let Some(src) = self.sample.clone() else {
            // no sample: notes still come and go (so a sample dropped later plays held notes);
            // a released one ends now - nothing plays its release, so it mustn't wait for a
            // sample to fade with all the others at once
            self.pass_events_unplayed(evs);
            return;
        };
        let frames_src = src.frames();
        let nch = src.num_channels().max(1);
        // (read in place: copying the whole sample every block cost more the longer it was)
        let ch0: &[f32] = src.channel(0).unwrap_or(&[]);
        let ch1: &[f32] = if nch > 1 { src.channel(1).unwrap_or(ch0) } else { ch0 };
        if frames_src < 4 || ch0.len() < frames_src || ch1.len() < frames_src {
            // a sample too short or unreadable: like no sample, notes still come and go (a
            // note-off dropped here would leave its note sounding once a good sample is back)
            self.pass_events_unplayed(evs);
            return;
        }
        let ssr = src.sample_rate().max(1.0) as f64;
        let (rs, re) = self.region(frames_src);
        let (rs_i, re_i) = (rs as usize, (re as usize).min(frames_src).max(rs as usize + 1));
        // the Player's and Cloud's shared filter follows Filter and Resonance
        let shared_filter = matches!(self.kind, Kind::Player | Kind::Cloud);
        if shared_filter {
            let key = (self.g("cutoff"), self.g("res"));
            if key != self.fkey {
                self.fkey = key;
                for f in self.filt.iter_mut() {
                    f.set(FilterType::LowPass, key.0.min(self.sr * 0.45), 0.6 + key.1 / 100.0 * 8.0, 0.0, self.sr);
                }
            }
        }
        let e1 = self.env_coefs(1);
        let e2 = self.env_coefs(2);
        let level = match self.kind {
            Kind::Studio => 1.0,
            _ => db_to_gain(self.g("level")),
        };
        let gone = crate::inst::fading_step(self.sr);
        let mut ei = 0;
        let mut start = 0;
        // blocks of up to 64 frames: settings are worked out per block, grains per frame
        while start < n {
            let end = (start + 64).min(n);
            while ei < evs.len() && evs[ei].0 <= start {
                let (_, note, vel, id) = evs[ei];
                if vel > 0 { self.start(note, vel, id) } else { self.stop(note, id) }
                ei += 1;
            }
            let end = if ei < evs.len() { evs[ei].0.clamp(start + 1, end) } else { end };
            let len = end - start;
            self.settle(frames_src, ssr, len);
            // per-voice filters (Studio)
            if self.kind == Kind::Studio {
                // (switched off it is an open low-pass: a high- or band-pass at 20 kHz left next
                // to nothing - #1110)
                let ty = if self.on("filter") { self.g("flt_type").round() as u8 } else { 0 };
                let q = 0.6 + self.g("res") / 100.0 * 8.0;
                let sr = self.sr;
                for vi in 0..ALL_VOICES {
                    if !self.voices[vi].on {
                        continue;
                    }
                    let key = (self.voices[vi].set.cutoff, q, ty);
                    let old = self.vfkey[vi];
                    if (key.0 - old.0).abs() > 0.5 || key.1 != old.1 || key.2 != old.2 {
                        self.vfkey[vi] = key;
                        let t = match ty {
                            2 => FilterType::HighPass,
                            3 => FilterType::BandPass,
                            _ => FilterType::LowPass,
                        };
                        // (each side has two stages: LP 24 runs both, the others one)
                        for f in self.vfilt[vi].iter_mut() {
                            f.set(t, key.0.clamp(20.0, sr * 0.45), q, 0.0, sr);
                        }
                    }
                }
            }
            // (read once for the stretch, not every sample - #394)
            let studio_ty = if self.kind == Kind::Studio && self.on("filter") { self.g("flt_type").round() as u8 } else { 0 };
            for i in start..end {
                // voices: their envelopes, Scan, and grains coming due
                for vi in 0..ALL_VOICES {
                    if !self.voices[vi].on {
                        continue;
                    }
                    let v = &mut self.voices[vi];
                    let speed = v.set.scan_speed;
                    v.env.tick(e1.0, e1.1, e1.2, e1.3);
                    v.env2.tick(e2.0, e2.1, e2.2, e2.3);
                    if v.env.stage == 0 || v.cut < 0.0 {
                        v.on = false;
                        continue;
                    }
                    v.scan += speed / self.sr as f64;
                    v.loop_at += 1.0 / self.sr as f64;
                    v.due += v.set.rate / self.sr / (1.0 + v.gap * v.set.rate_random).max(0.05);
                    if v.due >= 1.0 {
                        v.due -= 1.0;
                        if v.set.rate_random > 0.0 {
                            self.voices[vi].gap = self.rand() * 2.0 - 1.0;
                        }
                        self.spawn(vi, frames_src, ssr);
                    }
                }
                // grains, summed per voice
                let mut acc = [[0.0f32; 2]; ALL_VOICES];
                for gi in 0..self.grains.len() {
                    let g = self.grains[gi];
                    if !g.on {
                        continue;
                    }
                    let v = &self.voices[g.voice];
                    let t = g.age as f32 / g.len as f32;
                    let w = self.window(g.shape, t) * v.env.v * v.set.gain * g.amp;
                    // (a grain running past Sample End carries on from Sample Start)
                    let p = rs + (g.pos - rs).rem_euclid(re - rs);
                    let k = (p.floor() as usize).clamp(rs_i, re_i - 1);
                    let fr = (p - k as f64) as f32;
                    let k1 = if k + 1 >= re_i { rs_i } else { k + 1 };
                    let sl = ch0[k] + (ch0[k1] - ch0[k]) * fr;
                    let sr_ = ch1[k] + (ch1[k1] - ch1[k]) * fr;
                    acc[g.voice][0] += sl * w * g.gl;
                    acc[g.voice][1] += sr_ * w * g.gr;
                    let g = &mut self.grains[gi];
                    g.pos += g.step;
                    g.age += 1;
                    if g.age >= g.len || !self.voices[g.voice].on {
                        g.on = false;
                    }
                }
                let (mut l, mut r) = (0.0f32, 0.0f32);
                let share = self.grain_share() as f32;
                for vi in 0..ALL_VOICES {
                    let v = &mut self.voices[vi];
                    if !v.on && acc[vi] == [0.0, 0.0] {
                        continue;
                    }
                    // overlapping grains add up: keep the level steady as rate and size change
                    // (as many as overlap, up to the voice's share of the pool - #849)
                    let overlap = v.overlap_to((v.set.rate * v.set.size).min(share).max(1.0), self.sr).sqrt();
                    let left = crate::inst::fading(&mut v.cut, gone);
                    let (mut a, mut b) = (acc[vi][0] / overlap * left, acc[vi][1] / overlap * left);
                    if self.kind == Kind::Studio {
                        let f = &mut self.vfilt[vi];
                        a = f[0].process_sample(a);
                        b = f[1].process_sample(b);
                        if studio_ty == 1 {
                            a = f[2].process_sample(a);
                            b = f[3].process_sample(b);
                        }
                    }
                    l += a;
                    r += b;
                }
                let (l, r) = (l * level, r * level);
                if shared_filter {
                    io[0][i] = self.filt[0].process_sample(l);
                    if io.len() > 1 {
                        io[1][i] = self.filt[1].process_sample(r);
                    }
                } else {
                    io[0][i] = l;
                    if io.len() > 1 {
                        io[1][i] = r;
                    }
                }
            }
            start = end;
        }
        while ei < evs.len() {
            let (_, note, vel, id) = evs[ei];
            if vel > 0 { self.start(note, vel, id) } else { self.stop(note, id) }
            ei += 1;
        }
        evs.clear();
        self.events = evs;
        // (a note's expression is given again every block while it has some: this block's is used)
        self.nexpr.clear();
        // where the grains are now, for the display
        self.view.clear();
        let total = frames_src as f32;
        // (round the region in use, as the sound goes: one past Sample End was shown playing on
        // through the rest of the file - #1702)
        let (rs, re) = self.region(frames_src);
        for g in self.grains.iter().filter(|g| g.on).take(VIEW_MAX) {
            let lvl = self.window(g.shape, g.age as f32 / g.len as f32) * self.voices[g.voice].env.v * g.amp;
            self.view.push((rs + (g.pos - rs).rem_euclid(re - rs)) as f32 / total);
            self.view.push(lvl.clamp(0.0, 1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reversed grain plays what a forward one does where it has no room before it: Grain Cloud at 0 %
    /// with Reverse at 100 % played the sample's end. At 100 % it starts at the very end (#1786).
    #[test]
    fn reversed_grains_stay_where_position_is() {
        // (backwards at 100 % only the last of it is loud: a grain begun a grain's length early, as one that
        // plays forwards is, would play none of it - #1884)
        for (position, forwards, back) in [(0.0, 0..9_600, 0..9_600), (100.0, 88_000..96_000, 93_000..96_000)] {
            for (reverse, loud) in [(0.0, forwards), (100.0, back)] {
                let ch: Vec<f32> = (0..96_000).map(|i| if loud.contains(&i) { (i as f32 * 0.1).sin() * 0.6 } else { 0.0 }).collect();
                let mut g = Granular::cloud();
                g.prepare(48_000.0, 512, 2);
                g.set_sample(Some(Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![ch] })));
                for (k, v) in [("position", position), ("reverse", reverse), ("spray", 0.0), ("octaves", 0.0), ("scan", 0.0), ("size", 100.0), ("pitch_spray", 0.0)] {
                    assert!(g.set_param(k, v), "{k}");
                }
                g.note_on(0, 60, 100);
                let mut out = vec![];
                for _ in 0..60 {
                    let mut io = vec![vec![0.0f32; 512]; 2];
                    g.process(&mut io, 512);
                    out.extend_from_slice(&io[0]);
                }
                let level = crate::dsp_common::test_util::rms(&out[15_000..]);
                assert!(level > 0.05, "position {position}, reverse {reverse}: {level}");
            }
        }
    }

    /// With every grain in use, a note that takes a voice begins at once, in the place of that voice's
    /// grains: it began tens of milliseconds late (#1792).
    #[test]
    fn a_note_begins_at_once_with_every_grain_in_use() {
        let mut g = Granular::player();
        g.prepare(48_000.0, 64, 2);
        g.set_sample(Some(Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![(0..96_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()] })));
        for (k, v) in [("size", 1_000.0), ("density", 40.0)] {
            assert!(g.set_param(k, v), "{k}");
        }
        let own = g.max_voices() as u8;
        (0..own).for_each(|n| g.note_on(0, 50 + n, 100));
        let play = |g: &mut Granular, blocks: usize| (0..blocks).for_each(|_| g.process(&mut [vec![0.0f32; 64], vec![0.0; 64]], 64));
        play(&mut g, 900);
        assert!(g.grains.iter().filter(|g| g.on).count() > MAX_GRAINS - 20, "{}", g.grains.iter().filter(|g| g.on).count());
        for n in 0..8u8 {
            g.note_on(0, 70 + n, 100);
            play(&mut g, 1);
            let k = g.voices[..MAX_VOICES].iter().position(|v| v.on && v.note == 70 + n).expect("it has a voice");
            assert!(g.grains.iter().any(|g| g.on && g.voice == k), "note {n} has a grain at once");
            play(&mut g, 1);
        }
        // (none is begun for a voice that fades: with shorter grains, so that it holds less than its share)
        g.set_param("size", 100.0);
        play(&mut g, 900);
        for round in 0..8usize {
            (0..own).for_each(|n| g.note_on(0, 50 + n + round as u8 % 2 * 20, 100));
            for _ in 0..4 {
                play(&mut g, 1);
                assert!(!g.grains.iter().any(|x| x.on && x.age <= 64 && g.voices[x.voice].cut > 0.0), "round {round}");
            }
            // (a pause of another length each round: their next grains fall in the 5 ms they fade - #1888)
            play(&mut g, 9 + round);
        }
    }

    /// A key pressed harder on a keyboard that says which one (polyphonic aftertouch) moves that note, as
    /// channel pressure moves them all: it was passed over (#1793).
    #[test]
    fn key_pressure_moves_its_own_note() {
        let pressed = |msgs: &[[u8; 3]]| {
            let mut g = Granular::studio();
            g.prepare(48_000.0, 512, 2);
            g.set_sample(Some(tone()));
            assert!(g.set_param(mod_id("cutoff", "press").as_str(), 100.0));
            g.set_param("filter", 1.0);
            g.set_param("cutoff", 300.0);
            g.note_on(0, 60, 100);
            g.note_on(0, 67, 100);
            let mut io = vec![vec![0.0f32; 512]; 2];
            g.process(&mut io, 512);
            for m in msgs {
                g.midi(0, *m);
            }
            g.process(&mut io, 512);
            let cut = |n: u8| g.voices.iter().find(|v| v.on && v.note == n).unwrap().set.cutoff;
            [cut(60), cut(67)]
        };
        let rest = pressed(&[]);
        let one = pressed(&[[0xA0, 60, 127]]);
        assert!(one[0] > rest[0] * 2.0 && one[1] == rest[1], "{rest:?}, {one:?}");
        let all = pressed(&[[0xD0, 127, 0]]);
        assert_eq!(all[0], one[0]);
        assert_eq!(pressed(&[[0xA0, 60, 127], [0xA0, 60, 0]]), rest);
        assert_eq!(pressed(&[[0xA0, 60, 127], [0xB0, 121, 0]]), rest);
    }

    fn tone() -> Arc<dyn SampleSource> {
        let ch: Vec<f32> = (0..48_000).map(|i| (i as f32 * 0.04).sin() * 0.6).collect();
        Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![ch.clone(), ch] })
    }

    /// A Stop's all-notes-off drops a note-on queued for the block: it doesn't start after it,
    /// held, with nothing to end it (#514).
    #[test]
    fn a_note_queued_before_a_stop_never_starts() {
        for mut g in [Granular::player(), Granular::stream(), Granular::studio()] {
            g.prepare(48_000.0, 512, 2);
            g.set_sample(Some(tone()));
            g.note_on(300, 60, 100);
            g.all_notes_off();
            let mut io = vec![vec![0.0f32; 512]; 2];
            g.process(&mut io, 512);
            assert!(g.voices.iter().all(|v| !v.held), "no note held after the Stop");
        }
    }

    /// The grains shown stay in the region played, going round it as the sound does: long ones in a
    /// narrow region were shown running on through the file (#1702).
    #[test]
    fn the_grains_shown_stay_in_the_region() {
        for (a, b) in [(10.0, 12.0), (70.0, 60.0)] {
            let mut g = Granular::player();
            g.prepare(48_000.0, 512, 2);
            g.set_sample(Some(tone()));
            for (id, v) in [("region_start", a), ("region_end", b), ("size", 500.0)] {
                assert!(g.set_param(id, v), "{id}");
            }
            g.note_on(0, 72, 100);
            let (lo, hi) = (a.min(b) / 100.0 - 1e-4, a.max(b) / 100.0 + 1e-4);
            let (mut io, mut seen) = (vec![vec![0.0f32; 512]; 2], vec![]);
            for _ in 0..100 {
                g.process(&mut io, 512);
                seen.extend(g.view.chunks(2).map(|v| v[0]));
            }
            let (min, max) = (seen.iter().copied().fold(1.0, f32::min), seen.iter().copied().fold(0.0, f32::max));
            assert!(min >= lo && max <= hi && max - min > (hi - lo) * 0.5, "{a} to {b}: shown from {min} to {max}");
        }
    }

    /// A chord played a note at a time at Density 200 Hz and Grain Size 1000 ms: every note gets
    /// its share of the grains - the first held about 200 of the 256, the second the rest and the
    /// third none, silent (#849).
    #[test]
    fn every_note_of_a_dense_chord_gets_grains() {
        let mut g = Granular::player();
        g.prepare(48_000.0, 512, 2);
        g.set_sample(Some(tone()));
        g.set_param("size", 1_000.0);
        g.set_param("density", 200.0);
        let mut io = vec![vec![0.0f32; 512]; 2];
        let mut play = |g: &mut Granular, secs: f32| {
            for _ in 0..(secs * 48_000.0 / 512.0) as usize {
                g.process(&mut io, 512);
            }
        };
        g.note_on(0, 60, 100);
        play(&mut g, 1.0);
        g.note_on(0, 64, 100);
        play(&mut g, 0.3);
        g.note_on(0, 67, 100);
        play(&mut g, 1.2);
        let per_voice: Vec<usize> = (0..MAX_VOICES).filter(|&vi| g.voices[vi].on).map(|vi| g.grains.iter().filter(|x| x.on && x.voice == vi).count()).collect();
        assert_eq!(per_voice.len(), 3, "three notes sound");
        let (lo, hi) = (per_voice.iter().min().copied().unwrap_or(0), per_voice.iter().max().copied().unwrap_or(0));
        assert!(lo >= 60 && hi <= 2 * lo, "each note has its share of grains: {per_voice:?}");
    }

    /// A voice taken for a new note while all are busy lets go of the grains of the note it
    /// played: none of them goes on at the old pitch with the new note's level (#515).
    #[test]
    fn a_stolen_voice_drops_its_old_grains() {
        let mut g = Granular::player();
        g.prepare(48_000.0, 512, 2);
        g.set_sample(Some(tone()));
        let n = g.max_voices() as u8;
        for k in 0..n {
            g.note_on(0, 40 + k, 100);
        }
        let mut io = vec![vec![0.0f32; 512]; 2];
        for _ in 0..4 {
            g.process(&mut io, 512);
        }
        assert!(g.voices[..n as usize].iter().all(|v| v.on), "every voice busy");
        assert!(g.grains.iter().any(|x| x.on && x.age > 64), "grains playing");
        g.note_on(0, 100, 100);
        g.process(&mut io, 64);
        let k = g.voices.iter().position(|v| v.on && v.note == 100).expect("the new note took a voice");
        assert!(g.grains.iter().filter(|x| x.on && x.voice == k).all(|x| x.age <= 64), "only the new note's grains on its voice");
    }

    /// Grain Random scatters Grain Stream's grains, as many to the second as without it: a new draw
    /// for every sample evened out to a steady beat (#1446).
    #[test]
    fn grain_random_scatters_the_grains() {
        let gaps = |random: f32| {
            let mut g = Granular::stream();
            g.prepare(48_000.0, 512, 2);
            g.set_sample(Some(tone()));
            for (id, v) in [("rate", 20.0), ("rate_random", random), ("rate_key", 0.0)] {
                assert!(g.set_param(id, v));
            }
            g.note_on(0, 60, 100);
            let mut io = vec![vec![0.0f32; 48]; 2];
            // (each block of a millisecond with a new grain in it)
            let starts: Vec<usize> = (0..20_000).filter(|_| { g.process(&mut io, 48); g.grains.iter().any(|x| x.on && x.age <= 48) }).collect();
            let gaps: Vec<f32> = starts.windows(2).map(|w| (w[1] - w[0]) as f32).collect();
            let mean = gaps.iter().sum::<f32>() / gaps.len() as f32;
            let off = (gaps.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / gaps.len() as f32).sqrt();
            (mean, off / mean)
        };
        let (mean, off) = gaps(0.0);
        assert!((mean - 50.0).abs() < 1.0 && off < 0.02, "steady: every {mean} ms, {off} off");
        let (half, full) = (gaps(50.0), gaps(100.0));
        assert!((half.0 - 50.0).abs() < 5.0 && (full.0 - 50.0).abs() < 5.0, "as many grains: {half:?} {full:?}");
        assert!((0.2..0.4).contains(&half.1) && (0.45..0.7).contains(&full.1), "scattered: {half:?} {full:?}");
    }

    /// A note's level doesn't step when another one, too soft to hear, starts or ends: its grains'
    /// number changes over their own length, and the level counted on it at once (#1449).
    #[test]
    fn dense_grains_keep_their_level_as_notes_come_and_go() {
        let steady: Arc<dyn SampleSource> = Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![vec![0.5; 96_000]] });
        for (make, set) in [(Granular::player as fn() -> Granular, [("density", 200.0), ("size", 1_000.0), ("release", 1.0), ("spray", 0.0)]), (Granular::cloud, [("density", 200.0), ("size", 500.0), ("release", 1.0), ("spray", 0.0)])] {
            let mut g = make();
            g.prepare(48_000.0, 512, 2);
            g.set_sample(Some(steady.clone()));
            for (id, v) in set.into_iter().chain([("attack", 1.0), ("sustain", 100.0), ("spread", 0.0)]) {
                g.set_param(id, v);
            }
            let play = |g: &mut Granular, blocks: usize| -> Vec<f32> {
                (0..blocks).flat_map(|_| {
                    let mut io = vec![vec![0.0f32; 512]; 2];
                    g.process(&mut io, 512);
                    io.swap_remove(0)
                }).collect()
            };
            g.note_on(0, 60, 127);
            let before = play(&mut g, 400)[400 * 512 - 1];
            let others: Vec<u8> = (70..75).collect();
            for n in &others {
                g.note_on(0, *n, 1);
            }
            let mut y = vec![before];
            y.extend(play(&mut g, 300));
            for n in &others {
                g.note_off(0, *n);
            }
            y.extend(play(&mut g, 300));
            let step = crate::dsp_common::test_util::largest(y.windows(2).map(|w| w[1] - w[0]));
            assert!(before > 0.1 && step < 0.02 * before, "a step of {step} at a level of {before}");
        }
    }

    /// Grain Studio's LFO on "1 Bar" turns once in the Set's bar (#1448).
    #[test]
    fn the_grain_lfo_follows_the_bar() {
        let mut g = Granular::studio();
        g.prepare(48_000.0, 512, 2);
        g.set_sample(Some(tone()));
        g.set_param("lfo_sync", 1.0);
        g.set_param("lfo_rate", 11.0);
        g.set_transport(&Transport { playing: true, tempo: 120.0, numerator: 3, denominator: 4, ..Default::default() });
        let mut io = vec![vec![0.0f32; 512]; 2];
        let from = g.lfo_phase;
        // 1.5 seconds, a bar of 3/4 at 120 BPM
        for _ in 0..72_000 / 480 {
            g.process(&mut io, 480);
        }
        let gone = g.lfo_phase - from;
        assert!((gone - gone.round()).abs() < 1e-3, "{gone} turns");
    }

    /// All Sound Off (CC 120) silences a granular instrument at once: in a long release its
    /// voices stayed on and kept spawning grains for seconds (#655).
    #[test]
    fn all_sound_off_silences_the_grains_at_once() {
        let mut g = Granular::cloud();
        g.prepare(48_000.0, 512, 2);
        g.set_sample(Some(tone()));
        g.set_param("release", 2_500.0);
        g.note_on(0, 60, 100);
        let mut io = vec![vec![0.0f32; 512]; 2];
        for _ in 0..20 {
            g.process(&mut io, 512);
        }
        g.midi(0, [0xB0, 120, 0]);
        let mut peak = 0.0f32;
        for _ in 0..4 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            g.process(&mut io, 512);
            peak = peak.max(crate::dsp_common::test_util::largest(io.iter().flatten()));
        }
        assert!(peak < 1e-4, "silent at once after All Sound Off: {peak}");
        assert!(g.voices.iter().all(|v| !v.on), "no voice left to spawn grains");
    }

    /// The sustain pedal holds a granular note until it comes up; All Notes Off and Reset All
    /// Controllers work as on every instrument (#132, #251).
    #[test]
    fn granular_takes_the_pedal_and_the_panic_messages() {
        let mut g = Granular::player();
        g.note_on(0, 60, 100);
        g.midi(0, [0xB0, 64, 127]);
        g.note_off(0, 60);
        assert!(g.events.iter().all(|e| !(e.1 == 60 && e.2 == 0)), "held by the pedal");
        g.midi(0, [0xB0, 64, 0]);
        assert!(g.events.iter().any(|e| e.1 == 60 && e.2 == 0), "let go at pedal-up");
        g.midi(0, [0xE0, 0x7F, 0x7F]);
        g.midi(0, [0xB0, 74, 100]);
        g.midi(0, [0xB0, 121, 0]);
        assert_eq!((g.bend, g.slide), (0.0, 0.0));
        g.midi(0, [0xB0, 64, 127]);
        g.midi(0, [0xB0, 123, 0]);
        assert!(!g.pedal, "All Notes Off lets go of everything");
    }

    /// Grain Stream: with LFO Key up, a high note's LFO runs faster than a low one's, Restart
    /// or not (#393); the Random shape holds each level for a cycle at the LFO's rate (#130).
    #[test]
    fn the_lfo_follows_key_and_rate() {
        let run = |restart: f32| {
            let mut g = Granular::stream();
            g.prepare(48_000.0, 512, 2);
            g.set_sample(Some(tone()));
            g.set_param("lfo_key", 100.0);
            g.set_param("lfo_restart", restart);
            g.set_param("lfo_cycle", 1.0);
            g.note_on(0, 36, 100);
            g.note_on(0, 84, 100);
            let mut io = vec![vec![0.0f32; 512]; 2];
            for _ in 0..40 {
                g.process(&mut io, 512);
            }
            let ph = |n: u8| g.voices.iter().find(|v| v.on && v.note == n).map(|v| v.lfo_phase).unwrap();
            (ph(36), ph(84))
        };
        for restart in [0.0, 1.0] {
            let (low, high) = run(restart);
            assert!(high > low * 4.0, "Restart {restart}: C6's LFO ahead of C2's ({low} / {high})");
        }
        // the Random shape at a slow rate: few levels, not one a block
        let mut g = Granular::stream();
        g.prepare(48_000.0, 512, 2);
        g.set_sample(Some(tone()));
        g.set_param("lfo_shape", 5.0);
        g.set_param("lfo_cycle", 5.0);
        g.note_on(0, 60, 100);
        let mut io = vec![vec![0.0f32; 512]; 2];
        let mut levels = vec![];
        for _ in 0..50 {
            g.process(&mut io, 512);
            let l = g.voices.iter().find(|v| v.on).map(|v| v.set.lfo).unwrap();
            if levels.last() != Some(&l) {
                levels.push(l);
            }
        }
        assert!(levels.len() <= 2, "a 5-second cycle holds its level over half a second: {}", levels.len());
    }

    /// The bend range follows RPN 0 like the other instruments (a 12-semitone range set before
    /// a full bend gives 12), and stops listening after the null RPN.
    #[test]
    fn the_bend_range_follows_rpn_0() {
        let mut g = Granular::player();
        let full_up = [0xE0, 0x7F, 0x7F];
        g.midi(0, full_up);
        assert!((g.bend - 2.0).abs() < 0.01, "{}", g.bend);
        for m in [[0xB0, 101, 0], [0xB0, 100, 0], [0xB0, 6, 12], [0xB0, 38, 0], [0xB0, 101, 127], [0xB0, 100, 127]] {
            g.midi(0, m);
        }
        assert!((g.bend - 12.0).abs() < 0.01, "{}", g.bend);
        g.midi(0, [0xB0, 6, 48]);
        g.midi(0, full_up);
        assert!((g.bend - 12.0).abs() < 0.01, "after the null RPN a CC 6 changes nothing: {}", g.bend);
        // nor an NRPN's data after RPN 0, with no null RPN between (#1120)
        for m in [[0xB0, 101, 0], [0xB0, 100, 0], [0xB0, 6, 12], [0xB0, 99, 1], [0xB0, 98, 8], [0xB0, 6, 40], full_up] {
            g.midi(0, m);
        }
        assert!((g.bend - 12.0).abs() < 0.01, "{}", g.bend);
    }

    /// A note's own expression given in the block its note starts reaches its new voice - not a
    /// voice of the same pitch that is fading out.
    #[test]
    fn a_new_voice_takes_its_notes_expression() {
        let mut g = Granular::studio();
        g.note_on(0, 60, 100);
        let mut io = vec![vec![0.0f32; 256]; 2];
        g.process(&mut io, 256);
        g.note_off(0, 60);
        g.process(&mut io, 256);
        g.note_on(10, 60, 100);
        g.note_expression(60, 7.0, 0.3, 0.4);
        g.process(&mut io, 256);
        let held: Vec<f32> = g.voices.iter().filter(|v| v.on && v.held && v.note == 60).map(|v| v.bend).collect();
        let fading: Vec<f32> = g.voices.iter().filter(|v| v.on && !v.held && v.note == 60).map(|v| v.bend).collect();
        assert_eq!(held, vec![7.0]);
        assert!(fading.iter().all(|b| *b == 0.0), "{fading:?}");
    }

    /// Mono legato: the next note takes its own expression, not the last note's bend.
    #[test]
    fn mono_legato_takes_the_new_notes_expression() {
        let mut g = Granular::studio();
        assert!(g.set_param("mono", 1.0));
        let mut io = vec![vec![0.0f32; 256]; 2];
        g.note_on(0, 60, 100);
        g.note_expression(60, 2.0, 0.5, 0.0);
        g.process(&mut io, 256);
        g.note_on(0, 62, 100);
        g.process(&mut io, 256);
        let v = g.voices.iter().find(|v| v.on).expect("the voice");
        assert_eq!((v.note, v.bend), (62, 0.0));
        g.note_on(0, 64, 100);
        g.note_expression(64, -3.0, 0.5, 0.0);
        g.process(&mut io, 256);
        let v = g.voices.iter().find(|v| v.on).expect("the voice");
        assert_eq!((v.note, v.bend), (64, -3.0));
    }

    #[test]
    fn every_granular_instrument_plays_grains_from_its_sample() {
        for mut g in [Granular::player(), Granular::cloud(), Granular::stream(), Granular::studio()] {
            g.prepare(48_000.0, 512, 2);
            // no sample: silence
            g.note_on(0, 60, 100);
            let mut io = vec![vec![0.0f32; 512]; 2];
            g.process(&mut io, 512);
            assert!(io.iter().flatten().all(|v| *v == 0.0));
            g.note_off(0, 60);
            g.process(&mut io, 512);
            g.set_sample(Some(tone()));
            g.note_on(0, 60, 100);
            let mut peak = 0.0f32;
            for _ in 0..80 {
                let mut io = vec![vec![0.0f32; 512]; 2];
                g.process(&mut io, 512);
                assert!(io.iter().flatten().all(|v| v.is_finite()));
                peak = peak.max(io[0].iter().fold(0.0f32, |m, v| m.max(v.abs())));
            }
            assert!(peak > 0.02, "{} plays ({peak})", g.info().name);
            // the display hears where the grains are
            let mut pts = vec![];
            g.display_points(&mut pts);
            assert!(!pts.is_empty() && pts.chunks(2).all(|c| (0.0..=1.0).contains(&c[0])), "{}", g.info().name);
            // released, it dies away
            g.note_off(0, 60);
            let mut last = 1.0f32;
            for _ in 0..2400 {
                let mut io = vec![vec![0.0f32; 512]; 2];
                g.process(&mut io, 512);
                last = crate::dsp_common::test_util::largest(&io[0]);
            }
            assert!(last < 1e-3, "{} stops after release ({last})", g.info().name);
        }
    }

    /// The granular instruments play in the Set's tuning: an octave up for the key, the grains
    /// play their sample twice as fast (#138).
    #[test]
    fn granular_follows_the_tuning() {
        let play = || {
            let mut g = Granular::player();
            g.prepare(48_000.0, 512, 2);
            g.set_sample(Some(tone()));
            g.note_on(0, 60, 100);
            let mut out = vec![];
            for _ in 0..60 {
                let mut io = vec![vec![0.0f32; 512]; 2];
                g.process(&mut io, 512);
                out.extend_from_slice(&io[0]);
            }
            out[9_600..].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32
        };
        let plain = play();
        let mut table = [0.0f32; 128];
        table[60] = 1200.0;
        let tuned = soundcraft_dsp::with_tuning(Some(&table), play);
        assert!(plain > 50.0 && (tuned / plain - 2.0).abs() < 0.25, "{plain} -> {tuned}");
    }

    /// Grain Studio in a non-equal tuning, with Glide: the key's offset is added once, not piled
    /// up block after block (#511).
    #[test]
    fn studio_glide_keeps_the_tuning() {
        let play = || {
            let mut g = Granular::studio();
            g.prepare(48_000.0, 512, 2);
            g.set_sample(Some(tone()));
            g.set_param("glide", 100.0);
            g.note_on(0, 60, 100);
            let mut out = vec![];
            for _ in 0..80 {
                let mut io = vec![vec![0.0f32; 512]; 2];
                g.process(&mut io, 512);
                out.extend_from_slice(&io[0]);
            }
            out[19_200..].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32
        };
        let plain = play();
        let mut table = [0.0f32; 128];
        table[60] = 100.0;
        let tuned = soundcraft_dsp::with_tuning(Some(&table), play);
        let semis = 12.0 * (tuned / plain).log2();
        assert!(plain > 50.0 && (semis - 1.0).abs() < 0.3, "{plain} -> {tuned}: {semis} semitones");
    }

    /// Grain Studio's modulation row moves its controls: velocity on Volume makes a soft note
    /// quieter than a hard one, and with no amount the two are the same loudness.
    #[test]
    fn studio_velocity_modulation_moves_the_volume() {
        let loud = |vel: u8, amount: f32| -> f32 {
            let mut g = Granular::studio();
            g.prepare(48_000.0, 512, 2);
            g.set_sample(Some(tone()));
            g.set_param(&mod_id("level", "vel"), amount);
            g.note_on(0, 60, vel);
            let mut e = 0.0f32;
            for _ in 0..60 {
                let mut io = vec![vec![0.0f32; 512]; 2];
                g.process(&mut io, 512);
                e += io[0].iter().map(|x| x * x).sum::<f32>();
            }
            e
        };
        assert!(loud(20, 60.0) < loud(120, 60.0) * 0.8);
        let (a, b) = (loud(20, 0.0), loud(120, 0.0));
        assert!((a - b).abs() < a.max(b) * 0.2, "{a} {b}");
    }

    /// Every modulation amount of Grain Studio moves its control: each source (with the note
    /// high, played softly, bent, slid and pressed, Envelope 2 rising, the LFO running) against
    /// each control changes the sound. The LFO's own controls are heard through the LFO moving
    /// Position.
    #[test]
    fn studio_every_modulation_moves_its_control() {
        let render = |amounts: &[(String, f32)]| -> Vec<f32> {
            let mut g = Granular::studio();
            g.prepare(48_000.0, 512, 2);
            g.set_sample(Some(tone()));
            g.set_param("a2", 50.0);
            g.set_param("lfo_freq", 3.0);
            for (id, v) in amounts {
                g.set_param(id, *v);
            }
            g.note_on(0, 84, 50);
            let mut out = vec![];
            for k in 0..60 {
                if k == 1 {
                    g.note_expression(84, 7.0, 0.8, 0.9);
                }
                let mut io = vec![vec![0.0f32; 512]; 2];
                g.process(&mut io, 512);
                out.extend_from_slice(&io[0]);
            }
            out
        };
        let mut still = vec![];
        for (t, _) in STUDIO_TARGETS {
            let base: Vec<(String, f32)> = if t.starts_with("lfo_") { vec![(mod_id("position", "lfo"), 60.0)] } else { vec![] };
            let quiet = render(&base);
            for (s, _) in STUDIO_SOURCES {
                let mut set = base.clone();
                // (the LFO's own controls through the LFO, the others through themselves)
                // (Volume, Flt Freq and LFO Amt start at the top of their range: they are moved down)
                set.push((mod_id(t, s), if matches!(t, "level" | "cutoff" | "lfo_amt") { -80.0 } else { 80.0 }));
                let moved = render(&set);
                let peak = quiet.iter().chain(&moved).fold(0f32, |m, x| m.max(x.abs())).max(1e-9);
                if !quiet.iter().zip(&moved).any(|(a, b)| (a - b).abs() > peak * 1e-4) {
                    still.push(format!("{t} < {s}"));
                }
            }
        }
        assert!(still.is_empty(), "modulation that moves nothing: {still:?}");
    }

    /// Played with no sample: a released note's voice ends at once (nothing can play its
    /// release), so a sample arriving later doesn't make every released note fade at once.
    #[test]
    fn notes_with_no_sample_end_when_let_go() {
        let mut g = Granular::player();
        g.prepare(48_000.0, 256, 2);
        let mut io = vec![vec![0.0f32; 256]; 2];
        for n in [60, 64, 67] {
            g.note_on(0, n, 100);
        }
        g.process(&mut io, 256);
        for n in [60, 64] {
            g.note_off(0, n);
        }
        g.process(&mut io, 256);
        let on: Vec<u8> = g.voices.iter().filter(|v| v.on).map(|v| v.note).collect();
        assert_eq!(on, vec![67], "only the key still down has a voice");
    }

    /// A sample too short to play: notes still come and go, so a key let go meanwhile isn't left
    /// sounding once a good sample is back.
    #[test]
    fn a_short_sample_loses_no_note_off() {
        let mut g = Granular::player();
        g.prepare(48_000.0, 256, 2);
        let short: Arc<dyn SampleSource> = Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![vec![0.0; 2]] });
        g.set_sample(Some(short));
        let mut io = vec![vec![0.0f32; 256]; 2];
        g.note_on(0, 60, 100);
        g.process(&mut io, 256);
        assert!(g.voices.iter().any(|v| v.on && v.held));
        g.note_off(0, 60);
        g.process(&mut io, 256);
        g.set_sample(Some(tone()));
        g.process(&mut io, 256);
        assert!(!g.voices.iter().any(|v| v.on && v.held), "the key let go during the short sample stays let go");
    }

    /// Hold keeps a chord sounding after the keys are let go, until the next chord.
    #[test]
    fn hold_keeps_the_chord_until_the_next() {
        let mut g = Granular::stream();
        g.prepare(48_000.0, 512, 2);
        g.set_sample(Some(tone()));
        g.set_param("hold", 1.0);
        g.note_on(0, 60, 100);
        g.note_off(256, 60);
        let mut peak = 0.0f32;
        for k in 0..400 {
            let mut io = vec![vec![0.0f32; 512]; 2];
            g.process(&mut io, 512);
            if k > 300 {
                peak = peak.max(io[0].iter().fold(0.0f32, |m, v| m.max(v.abs())));
            }
        }
        assert!(peak > 0.01, "still sounding after the key went up ({peak})");
    }

    /// A chord latched by Hold is let go when Hold is turned off, on Grain Stream and Grain
    /// Studio alike (#830: it droned on until Stop - only a new chord with Hold on let it go).
    #[test]
    fn turning_hold_off_lets_the_latched_chord_go() {
        for mut g in [Granular::stream(), Granular::studio()] {
            g.prepare(48_000.0, 512, 2);
            g.set_sample(Some(tone()));
            g.set_param("hold", 1.0);
            for n in [60, 64, 67] {
                g.note_on(0, n, 100);
                g.note_off(256, n);
            }
            let mut io = vec![vec![0.0f32; 512]; 2];
            for _ in 0..4 {
                g.process(&mut io, 512);
            }
            let latched = g.voices.iter().filter(|v| v.on && !v.held && v.env.stage < 3).count();
            assert_eq!(latched, 3, "the chord is latched");
            g.set_param("hold", 0.0);
            g.process(&mut io, 512);
            let ringing = g.voices.iter().filter(|v| v.on && v.env.stage < 3).count();
            assert_eq!(ringing, 0, "turning Hold off lets the chord go");
        }
    }
}

/// Grain Studio and Stream play held chords, with modulation and per-note expression, without
/// asking for memory on the audio thread (#45, #140, #394).
#[cfg(test)]
mod no_alloc_tests {
    use super::*;

    #[test]
    fn held_chords_play_without_asking_for_memory() {
        for mut g in [Granular::studio(), Granular::stream()] {
            g.prepare(48_000.0, 512, 2);
            let s: Vec<f32> = (0..48_000).map(|i| (i as f32 * 0.03).sin() * 0.5).collect();
            g.set_sample(Some(Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![s] })));
            // modulation in use (Grain Studio): amounts from every source on a few controls
            for t in ["size", "rate", "cutoff", "level"] {
                for (src, _) in STUDIO_SOURCES {
                    g.set_param(&mod_id(t, src), 40.0);
                }
            }
            g.set_param("hold", 1.0);
            let mut io = vec![vec![0.0f32; 512]; 2];
            for k in 0..16u8 {
                g.note_on(0, 48 + k, 100);
            }
            g.process(&mut io, 512);
            let (allocs, frees, ()) = crate::alloc_count::count(|| {
                for b in 0..20 {
                    for k in 0..128u8 {
                        g.note_expression_id(k, k as u32 + 1, (b as f32 * 0.01).sin(), 0.3, 0.5);
                    }
                    g.process(&mut io, 512);
                }
            });
            assert_eq!((allocs, frees), (0, 0), "{}", g.info().id);
            assert!(io[0].iter().any(|v| v.abs() > 1e-4), "{} plays", g.info().id);
        }
    }

    /// A control's value read by its id and by the modulation table matches its place.
    #[test]
    fn controls_are_found_by_id() {
        let mut g = Granular::studio();
        g.set_param("res", 37.0);
        assert_eq!(g.g("res"), 37.0);
        assert_eq!(g.g("no_such_control"), 0.0);
        let i = g.ix["size"];
        let k = STUDIO_SOURCES.iter().position(|(s, _)| *s == "lfo").unwrap();
        assert_eq!(g.mods[i][k] as usize, g.ix[mod_id("size", "lfo").as_str()]);
    }
}

/// With every voice held, a two-note chord sounds both its notes (#833: the quietest voice was
/// taken - the one the chord's first note had just started).
#[cfg(test)]
mod voice_steal_tests {
    use super::*;

    #[test]
    fn a_chord_on_full_polyphony_sounds_both_notes() {
        let mut g = Granular::stream();
        g.prepare(48_000.0, 512, 2);
        let s: Vec<f32> = (0..48_000).map(|i| (i as f32 * 0.03).sin() * 0.5).collect();
        g.set_sample(Some(Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![s] })));
        let max = g.max_voices();
        let mut io = vec![vec![0.0f32; 512]; 2];
        for n in 0..max as u8 {
            g.note_on(0, 40 + n, 100);
        }
        g.process(&mut io, 512);
        assert_eq!(g.voices[..max].iter().filter(|v| v.on).count(), max, "every voice held");
        g.note_on(0, 70, 100);
        g.note_on(0, 74, 100);
        g.process(&mut io, 512);
        let notes: Vec<u8> = g.voices[..max].iter().filter(|v| v.on).map(|v| v.note).collect();
        assert!(notes.contains(&70) && notes.contains(&74), "both chord notes sound: {notes:?}");
    }
}

#[cfg(test)]
thread_local! {
    /// For a test: how many times Grain Studio's filter type was read on this thread (#394).
    static FLT_TYPE_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Grain Studio reads its filter type once per stretch of up to 64 frames, not every sample, and
/// a control is found by id in the same time wherever it sits among the 122 (#394).
#[cfg(test)]
mod lookup_tests {
    use super::*;

    #[test]
    fn the_filter_type_is_read_per_stretch_not_per_sample() {
        let mut g = Granular::studio();
        g.prepare(48_000.0, 4096, 2);
        let s: Vec<f32> = (0..48_000).map(|i| (i as f32 * 0.03).sin() * 0.5).collect();
        g.set_sample(Some(Arc::new(soundcraft_dsp::SampleBuffer { sample_rate: 48_000.0, channels: vec![s] })));
        g.set_param("hold", 1.0);
        g.note_on(0, 60, 100);
        let mut io = vec![vec![0.0f32; 4096]; 2];
        g.process(&mut io, 4096);
        FLT_TYPE_READS.with(|c| c.set(0));
        g.process(&mut io, 4096);
        let reads = FLT_TYPE_READS.with(|c| c.get());
        assert!(io[0].iter().any(|v| v.abs() > 1e-4), "it plays");
        assert!(reads <= 4096 / 64 * 2, "the filter type was read {reads} times for 4096 frames");
    }

    #[test]
    // (a timing proof, run by hand with --ignored: on a loaded CI machine it could fail at random - #994)
    #[ignore]
    fn a_control_is_found_in_the_same_time_wherever_it_sits() {
        let g = Granular::studio();
        let ids: Vec<&'static str> = g.info().params.iter().map(|p| p.id).collect();
        assert!(ids.len() >= 100);
        let time = |id: &str| {
            let mut best = std::time::Duration::MAX;
            for _ in 0..5 {
                let t = std::time::Instant::now();
                let mut acc = 0.0f32;
                for _ in 0..20_000 {
                    acc += g.g(std::hint::black_box(id));
                }
                std::hint::black_box(acc);
                best = best.min(t.elapsed());
            }
            best
        };
        let times: Vec<std::time::Duration> = ids.iter().map(|id| time(id)).collect();
        let (lo, hi) = (times.iter().min().unwrap(), times.iter().max().unwrap());
        let worst = ids[times.iter().position(|t| t == hi).unwrap()];
        assert!(hi.as_secs_f64() < lo.as_secs_f64() * 8.0, "the slowest look-up ({worst}, {hi:?}) took over 8x the fastest ({lo:?}): a scan, not a hash");
    }
}
