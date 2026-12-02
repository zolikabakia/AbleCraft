//! What each of AbleCraft's own devices does, in plain words: shown in the Info View when the
//! pointer is over a device in the browser or over a device's title in the chain, and under each
//! device in the manual's Device Reference.

/// What device `id` (its kind, such as `auto_pan`) does and what its main controls change.
pub fn about(id: &str) -> Option<&'static str> {
    Some(match id {
        // ---- instruments
        "subtractive_synth" => "A classic analog-style synth: two oscillators (with Osc Mix, pitch and detune for the second) run through a resonant low-pass filter. The filter and the volume each have their own envelope; Glide slides between notes. Good for basses, leads and pads.",
        "duo_synth" => "A two-engine synth: each engine (A and B) picks its own sound source and shape, then both share a filter, an amp envelope, a modulation envelope and an LFO. Three Mod slots route any source to any target for movement.",
        "wavetable_synth" => "Plays through a table of waveforms: Position picks where in the table it reads, and Env > Position sweeps it with each note for evolving tones. Unison Detune thickens it; the filter and envelope shape the result.",
        "fm_synth" => "Frequency modulation: one oscillator changes the pitch of another very fast, which makes bells, electric pianos, metallic and glassy tones. Mod Ratio sets the colour, Mod Amount and Mod Decay how bright and how long; Vel > Mod brightens harder notes.",
        "epiano" => "An electric piano: Tine and Hardness set how bell-like and percussive the tone is, Decay and Release how long notes ring, and Tremolo moves the volume up and down at Tremolo Rate.",
        "mallet_synth" => "A physical model of struck bars: Material moves between wood, glass and metal, Mallet Hardness sets how sharp the hit is, Brightness and Decay how it rings. For marimbas, vibes, bells and plucks.",
        "string_synth" => "A physical model of a plucked string: Pluck Position and Brightness shape the attack, Body adds the resonance of an instrument body, Damping and Decay set how quickly it dies away. For guitars, harps and plucks.",
        "grain_cloud" => "Granular synthesis from a sample: it plays many tiny overlapping grains. Position picks where in the sample, Spray scatters it, Grain Size and Density shape the cloud, Scan moves through the sample over time. Freeze holds one spot; good for pads and textures.",
        "grain_stream" => "Grains at a steady rate (Grain, in Hz) that can follow the key, so higher notes make faster grains. File Pos picks where in the sample, moved by the key and the LFO; Scan travels on from there (Time, Curve, Distance, with key and velocity); Spray scatters grains ahead, behind or both ways. The window can be tilted, flattened and sharpened, and AM roughens each grain (Flux makes it random). Hold keeps a chord sounding.",
        "grain_studio" => "A granular instrument with three ways to play: Classic (steady overlapping grains), Loop (grains read on through a loop Grain Size long) and Cloud (grains of varying size, scattered). Position, Scan, Grain Size, Shape and Variation shape the grains; Transpose and Spread their pitch; two envelopes, an LFO and a filter shape the sound. Click a control's name to pick it, then set how much the key, velocity, the note's own bend, slide and pressure, Envelope 2, the LFO or a random value move it, in the row above the knobs.",
        "grain_player" => "Plays a sample as a stream of small grains, so pitch and time come apart: Position and Scan move through the sample, Grain Size, Density and Spray change the texture, and the filter and envelope shape each note.",
        "cycle_blend" => "Builds a sound from single-cycle waves taken from a sample: Cycles From picks the source, Blend moves between the cycles, and the pitch, amp and attack controls shape how each note plays.",
        "sampler" => "Plays one sample across the keyboard, re-pitched from its Root Note. Set the key and velocity range it answers to, the start, end and loop points, and an envelope (Attack, Decay, Sustain, Release). Play Mode chooses one-shot or held notes.",
        "multi_sampler" => "Plays a set of samples mapped across the keys and velocities (such as an SFZ or SF2 instrument), so each note uses the recording closest to it. Transpose and the envelope shape the whole instrument.",
        "drum_sampler" => "Plays one drum hit: trim it with Start and Length, tune it with Transpose and Pitch Env, give it an Effect (such as a filter sweep or noise), shape it with Attack and Decay, and set how much velocity changes the volume.",
        "drum_kit" => "A drum kit of sampled hits, one per pad. Volume, Transpose and Vel Sens set the whole kit; Hat Choke lets a closed hat cut an open one off; the eight Macros turn several settings at once.",
        "drum_synth" => "A whole drum kit made from synthesis, no samples: kick, snare, hats, toms and cymbal each have their own tune and decay. Play it from the drum pads (36 kick, 38 snare, 42 closed hat, 46 open hat).",
        "kick_synth" => "A synthesized kick drum: Tune sets the pitch, Pitch Env the drop at the start that gives the punch, Decay its length, and Drive adds grit.",
        "snare_synth" => "A synthesized snare: Tune sets the drum's body, Snap the rattle of the wires, Decay its length, and Drive adds grit.",
        "hat_synth" => "A synthesized hi-hat: Tune and Tone set how bright and metallic it is, Decay makes it closed (short) or open (long), Drive adds grit.",
        "tom_synth" => "A synthesized tom: Tune sets the pitch, Pitch Env the drop at the start, Decay its length, and Drive adds grit.",
        "clap_synth" => "A synthesized hand clap: Spread sets how far apart the claps of the burst are, Tune and Decay its colour and length, Drive adds grit.",
        "cymbal_synth" => "A synthesized cymbal: Tune and Tone set how bright and metallic it is, Decay how long it washes on, Drive adds grit.",
        "ext_inst" => "Plays a hardware or other external instrument: sends this track's MIDI out on MIDI To and Channel, and brings its sound back in from Audio From. Hardware Latency lines the returning audio up in time.",
        // ---- MIDI effects
        "midi_arp" => "Turns held chords into patterns of single notes: Style sets the order (up, down, up and down, random...), Rate the speed, Gate the note length, Steps and Distance repeat the pattern higher up, and Swing makes it lilt.",
        "midi_bounce" => "Repeats each note like a bouncing ball: the gaps get shorter (Shrink) and the notes quieter (Velocity Decay); Bounces sets how many, Pitch Step moves each bounce up or down.",
        "midi_cc" => "Sends fixed controller values to the instrument: Mod Wheel, Pitch Bend, Pressure and two controllers of your choice (CC A and B). Map them or automate them to move the instrument's sound.",
        "midi_chord" => "Adds up to six notes to each played note, at set intervals (Shift 1 to 6), so one key plays a whole chord. Chord Type picks a ready-made chord; Velocity sets how loud the added notes are.",
        "midi_humanize" => "Makes programmed notes feel played: moves each note slightly in time (Timing) and loudness (Velocity), at random.",
        "midi_latch" => "Keeps notes playing after you let go of the keys, until you play new ones (or the same key again, depending on Mode).",
        "midi_echo" => "Repeats each note after a delay, getting quieter each time: Time (synced or in ms), Feedback and Repeats set the echoes, Pitch Step moves each echo up or down.",
        "midi_monitor" => "Shows the MIDI notes and controllers passing through, to check what reaches the instrument. Hold keeps the last ones on screen. It changes nothing.",
        "midi_mpe" => "Shapes per-note expression (MPE): how much each note's pitch bend, slide and pressure reach the instrument, with curves for slide and pressure.",
        "midi_chance" => "Lets each note play only some of the time (Chance), for patterns that change on every pass. Notes louder than Always Above always play.",
        "midi_length" => "Changes how long notes are: a fixed Length, or synced to the beat (Sync Length). Trigger can start the note when the key is let go instead.",
        "midi_repeat" => "Repeats held notes at a steady Rate (like a drum machine's roll), with Gate setting the note length and Velocity Decay making the repeats fade.",
        "midi_pitch" => "Moves every note up or down by Pitch semitones. Lowest and Highest set a range; Out of Range chooses what happens to notes outside it.",
        "midi_random" => "Moves some notes to random pitches: Chance sets how often, Choices and Step how far, Mode and Direction which way.",
        "midi_scale" => "Pulls every note onto a scale, so nothing is out of key: the Set's key or its own (Root and Scale), with Transpose and a choice of snapping up or down.",
        "midi_strum" => "Plays the notes of a chord one after another instead of all at once, like strumming a guitar: Spread sets the time between them, Direction up or down, Velocity Tilt makes one end louder.",
        "midi_velocity" => "Changes how loud notes are: squeezes the incoming range (In Low/High) into a new one (Out Low/High) with a Curve, adds Random variation, or sets one Fixed loudness.",
        // ---- modulators
        "mod_env" => "Follows the loudness of the track's sound and turns it into movement for another control (map it with Map): Rise and Fall set how quickly it reacts, Gain and Depth how much it moves.",
        "mod_envmidi" => "An envelope started by each played note (Attack, Decay, Sustain, Release) that moves another control you map it to; Velocity makes harder notes move it more.",
        "mod_expr" => "Moves another control from an expression source (mod wheel, pressure, velocity, slide...): Input picks the source, Min and Max the range, Smooth softens jumps.",
        "mod_lfo" => "A slow wave that moves another control up and down over and over (map it with Map): Rate or Sync Rate sets the speed, Shape the wave (sine, triangle, saws, square, random, smooth random, noise), Depth how far, Phase where it starts; Width bends where in the cycle the wave turns (drag the wave sideways, or up and down for Depth), Jitter adds wandering noise, Smooth glides it, Offset moves it up or down and Steps cuts it into levels. It holds still while the song is stopped, unless Run When Stopped is on. The control it moves shows the movement on its knob.",
        "mod_shaper" => "Draws its own movement shape and plays it on each note or in a loop, moving another control you map it to: Shape, Rate, Trigger and Depth.",
        // ---- delays
        "tempo_echo" => "A stereo echo in time with the song: Time L and R set the repeats (in beats, or in ms with Sync off), Feedback how many, Ping Pong bounces them left and right, the filters darken or thin them, Wobble adds tape movement, Freeze holds the echoes.",
        "mod_delay" => "A short delay with a moving delay time, for chorus, flanging, vibrato and slap-back: Time and Feedback set the delay, Mod Rate and Mod Depth the movement, LPF darkens it.",
        "filter_delay" => "Three delays side by side - left, both, right - each with its own band-pass filter, time (synced or free), feedback, pan and volume. For rhythmic, filtered echoes that move across the stereo field.",
        "grain_delay" => "Chops the delayed sound into small grains and can re-pitch and scatter them: Delay Time, Spray, Pitch and Random Pitch, with Feedback for shimmering, glitchy or ghostly echoes.",
        "spectral_time" => "Delays different frequencies by different amounts and can freeze the sound: Delay Time, Feedback, Tilt (highs or lows later) and Spray for smeared, otherworldly echoes.",
        "beat_repeat" => "Grabs a slice of the sound and repeats it in rhythm, for stutters and fills: Interval and Offset set when it grabs, Grid the slice length, Chance how often, Pitch and Decay how the repeats change.",
        "looper" => "Records what plays through it and loops it, then lets you add layers on top (overdub): State records, plays, overdubs or stops; Speed and Reverse change playback; Feedback lets old layers fade.",
        "time_align" => "Delays the left and right side by a few milliseconds, to line up tracks recorded with several microphones or to widen a sound.",
        // ---- distortion and character
        "saturator" => "Warms up or distorts the sound by rounding off its peaks: Drive sets how hard, Curve the character (soft to hard), Asymmetry adds even harmonics, Tone brightens or darkens.",
        "overdrive" => "A guitar-pedal style overdrive: a band-pass filter (Filter Freq, Bandwidth) picks what gets driven, Drive sets how much, Tone and Dynamics shape the result.",
        "tube_drive" => "Valve-style warmth and distortion: Drive and Bias set the character, Envelope lets the distortion follow the playing (Attack, Release), Tone shapes the top end.",
        "multi_drive" => "Two distortion stages, each with its own shape, drive and filter, in series or parallel (Routing), with an optional feedback loop for aggressive, evolving drive.",
        "pedal" => "A guitar pedal: Type picks overdrive, distortion or fuzz, Gain how much; a three-band tone section (Bass, Mid, Treble) and Sub for extra low end.",
        "amp_sim" => "A guitar amplifier: Amp Type picks the amp's character, Gain how hard it is driven, then Bass, Middle, Treble and Presence shape the tone. Follow it with Speaker Cabinet.",
        "speaker_cab" => "The sound of a guitar speaker cabinet and microphone: pick the Speaker, where the Microphone sits and its type. Put it after Amp Sim or a distortion.",
        "lofi" => "Lo-fi grit: lowers the Bit Depth and Sample Rate for crunchy, aliased digital sounds, with optional Noise.",
        "erode" => "Roughens the sound with noise or a sine wave at a chosen Frequency (Width sets how narrow): from subtle air to harsh digital decay.",
        "vinyl" => "The sound of a record: tracing and pinch distortion like a worn groove, plus crackle (Density and Volume).",
        // ---- dynamics
        "compressor" => "Evens out loudness: when the sound goes over Threshold it is turned down by Ratio, quickly (Attack) and back up (Release). Makeup brings the level back. Limit stops peaks; the sidechain filter (SC HPF) keeps the bass from pumping it.",
        "bus_comp" => "A mix-bus compressor that glues a group of tracks or the whole mix together: Threshold, Ratio, Attack and Release, Makeup, and Soft Clip to round off peaks.",
        "expander_gate" => "Turns quiet sound down further, or off: below Threshold it lowers the sound by Ratio (as far as Range), to remove hiss, bleed or ringing between hits. Hold keeps it open briefly.",
        "maximizer" => "Makes the track or mix louder without going over Ceiling: Threshold pushes the level up, Release sets how quickly it recovers.",
        "color_limiter" => "A limiter that saturates instead of just turning down, for loud, warm masters: Gain into it, Ceiling for the top, Saturation and Color for the character.",
        "multiband_dyn" => "Compresses or expands the lows, mids and highs separately (split at the two Crossovers), each with its own threshold, ratio and gain - to tame one part of the sound without the rest.",
        "band_shaper" => "Shapes the attack and sustain of the lows, mids and highs separately: make the kick punchier without the cymbals, or the room tail shorter only in the highs.",
        "transient" => "Shapes how sounds start and ring: Attack makes the start of each hit stronger or softer, Sustain the ringing after it. No threshold to set.",
        "drum_bus" => "Everything drums often need in one place: compression (Comp), drive and Crunch, Damp for harsh highs, Transients for punch, and Boom - a tuned low resonance under the kick.",
        "pump" => "Makes the sound duck and swell in time with the song, like sidechain compression from a kick: Rate sets how often, Depth how deep, Curve and Release the shape.",
        // ---- EQ and filters
        "eq_7band" => "A seven-band studio EQ: high-pass and low-pass filters (with their slopes) at the ends, and five bands (LF, LMF, MF, HMF, HF) between, each with its frequency, gain and Q (how narrow). Input and Output set the level.",
        "eq_three" => "A DJ-style three-band EQ: Gain Low, Mid and High turn each band up or down (all the way down removes it), with the split points at Freq Low and Freq High.",
        "channel_eq" => "A simple tone control: Low Cut removes rumble, Low, Mid (at Mid Freq) and High lift or cut those parts of the sound.",
        "auto_filter" => "A filter that can move by itself: pick the Filter Type and set Frequency and Resonance, then let an envelope (following the loudness) or an LFO (Rate, Shape, synced or free) sweep it. Drive and Circuit add colour.",
        // ---- modulation
        "auto_pan" => "Moves the sound between left and right speakers over and over (or turns it up and down, for tremolo): Rate sets the speed (in BPM, or linked to the tempo), Width how far, Waveform the shape. It moves only while sound plays through it.",
        "auto_wah" => "A wah filter that opens as you play louder: Frequency and Range set where it sweeps, Sensitivity how much the playing moves it, Resonance how vocal it sounds.",
        "chorus" => "Thickens and widens the sound with slightly delayed, moving copies of it: Rate and Amount set the movement, Delay and Feedback the character, Mode picks chorus, ensemble or vibrato, Width the stereo spread.",
        "flanger" => "A sweeping, jet-plane whoosh from a very short moving delay mixed with the dry sound: Rate and Depth set the sweep, Feedback makes it more metallic.",
        "phaser" => "A swirling sweep through moving notches in the sound: Rate and Depth set the movement, Stages how many notches, Feedback and Center the character.",
        "freq_shifter" => "Shifts every frequency by the same number of Hz (not a musical interval), for metallic, bell-like or detuned sounds; small amounts give a slow phasing.",
        "resonant_body" => "Plays the sound through the body of an instrument (Type: a guitar, a violin, a box...), tuned with Tune, ringing for Decay, for woody or hollow colour.",
        "spectral_resonator" => "Makes the sound ring at a Pitch and its Harmonics, turning drums and noise into tuned, singing tones. Stretch and Brightness shape the overtones.",
        "vocoder" => "Makes one sound talk with the shape of another: the track's sound (usually a voice) shapes the Carrier (a synth noise or tone). Low and High Band set the range, Formant shifts the voice.",
        // ---- pitch
        "pitch_correct" => "Pulls sung or played notes onto a key and scale: Retune Speed sets how fast (slow is natural, instant is the robotic effect), Amount how strongly, Shift moves everything.",
        "pitch_shifter" => "Moves the sound up or down by Semitones (and Fine cents) without changing its speed. Mix blends it with the original for harmonies.",
        // ---- reverb
        "room_reverb" => "Puts the sound in a room: Size and Decay set how big and how long, Pre-Delay the gap before the reverb, HF Damping darkens the tail, Width spreads it, Low Cut keeps the lows clear.",
        "dual_reverb" => "A lush reverb with several algorithms: Size and Decay, Damping for a darker tail, Shimmer adds a rising octave, Modulation a gentle movement, Freeze holds the tail forever.",
        "convolution" => "Reverb from a recording of a real space (an impulse response): drop or load one, or use the room it makes from Decay. Predelay sets the gap, Low Cut and High Cut shape the tail.",
        "spectral_blur" => "Smears the sound across time in a chosen frequency range (Low Freq to High Freq), for washes and halos; Residual keeps the rest of the sound.",
        // ---- utilities and others
        "stereo_utility" => "The basic tools for a track: Gain, stereo Width, Balance, Mono, Bass Mono (below Bass Freq) and flipping either side's polarity.",
        "stereo_widener" => "Widens the stereo image (Width, with a short Delay for more), while Bass Mono keeps the low end in the middle so it stays solid.",
        "surround_panner" => "Places the sound around a surround speaker setup: Left / Right, Back / Front, how much it spreads, and how much goes to the subwoofer (LFE).",
        "resonators" => "Five tuned resonators that ring at a note and the pitches above it, turning any sound into a chord-like drone: Note I sets the root, Pitch II to V the others, Decay how long.",
        "tuner" => "Shows the pitch of what plays through it, to tune an instrument. Reference sets A4 (440 Hz); Mute Output silences the track while tuning.",
        "spectrum" => "Shows the frequencies in the sound as it plays, from low on the left to high on the right. It changes nothing.",
        "rack" => "Holds several chains of devices side by side and mixes them; eight Macros each turn several controls at once, and Chain Selector switches between chains.",
        "ext_fx" => "Sends the track's sound out to a hardware effect (Audio To) and brings it back in (Audio From), with Gain, Dry/Wet and Hardware Latency to line it up in time.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    /// Every device AbleCraft offers says what it does.
    #[test]
    fn every_device_is_described() {
        for i in crate::fx::all_devices() {
            let a = super::about(i.id).unwrap_or_default();
            assert!(a.len() > 60, "{} ({}) has no description", i.name, i.id);
        }
    }
}
