//! The Pitch Shifter's parameters. Its sound runs on craft-libs' voice pitch (AbleCraft's
//! src/craftfx.rs, #992); the old two-tap granular shifter was taken out (#983).

use crate::params::lin;
use crate::{Category, ParamInfo, PluginInfo, Unit};

static PITCH_PARAMS: [ParamInfo; 3] = [
    lin("semitones", "Semitones", -24.0, 24.0, 0.0, Unit::Semitones),
    lin("cents", "Fine", -100.0, 100.0, 0.0, Unit::Cents),
    lin("mix", "Mix", 0.0, 100.0, 100.0, Unit::Percent),
];

pub static PITCH_INFO: PluginInfo = PluginInfo {
    id: "pitch_shifter",
    name: "Pitch Shifter",
    short_name: "Pitch",
    category: Category::PitchShift,
    params: &PITCH_PARAMS,
    is_instrument: false,
    audiosuite: true,
};
