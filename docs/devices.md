# Device Reference

Every device in AbleCraft with its controls: their range and their default. Written from the devices themselves, so it always matches the program. Hosted VST3 and CLAP plug-ins bring their own controls and are not listed.

22 instruments, 55 audio effects, 17 MIDI effects, 5 modulators.

## Instruments

### Clap Synth

Kind: `clap_synth`

| Control | Range | Default |
|---|---|---|
| Tune | 600 to 3000 Hz | 1200 Hz |
| Decay | 10 to 4000 ms | 300 ms |
| Spread | 0 to 100 % | 50 % |
| Drive | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### Cycle Blend

Kind: `cycle_blend`

| Control | Range | Default |
|---|---|---|
| Cycles From | A, B, Blend | A |
| Blend | 0 to 100 % | 50 % |
| Pitch From | Note Only, A, B | A |
| Pitch Depth | 0 to 200 % | 100 % |
| Amp From | Flat, A, B | A |
| Attack From | None, A, B | A |
| Attack Fade | 5 to 500 ms | 60 ms |
| Speed | 10 to 400 % | 100 % |
| Start | 0 to 100 % | 0 % |
| At the End | Hold, Loop | Hold |
| Release | 5 to 5000 ms | 300 ms |
| Velocity Sens | 0 to 100 % | 60 % |
| Level | -36 to 6 dB | -6 dB |

### Cymbal Synth

Kind: `cymbal_synth`

| Control | Range | Default |
|---|---|---|
| Tune | 2000 to 12000 Hz | 5000 Hz |
| Decay | 10 to 4000 ms | 1800 ms |
| Tone | 0 to 100 % | 50 % |
| Drive | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### Drum Sampler Kit

Kind: `drum_kit`

| Control | Range | Default |
|---|---|---|
| Volume | -36 to 6 dB | -3 dB |
| Transpose | -24 to 24 st | 0 st |
| Vel Sens | 0 to 100 % | 60 % |
| Hat Choke | Off / On | On |
| Macro 1 | 0 to 127 | 0 |
| Macro 2 | 0 to 127 | 0 |
| Macro 3 | 0 to 127 | 0 |
| Macro 4 | 0 to 127 | 0 |
| Macro 5 | 0 to 127 | 0 |
| Macro 6 | 0 to 127 | 0 |
| Macro 7 | 0 to 127 | 0 |
| Macro 8 | 0 to 127 | 0 |

### Drum Synth

Kind: `drum_synth`

| Control | Range | Default |
|---|---|---|
| Level | -48 to 6 dB | -6 dB |
| Kick Tune | -12 to 12 st | 0 st |
| Kick Decay | 50 to 2000 ms | 450 ms |
| Snare Tune | -12 to 12 st | 0 st |
| Snare Snappy | 0 to 100 % | 60 % |
| Snare Decay | 50 to 1000 ms | 220 ms |
| Closed Hat Decay | 20 to 500 ms | 80 ms |
| Open Hat Decay | 100 to 3000 ms | 600 ms |
| Tom Tune | -12 to 12 st | 0 st |
| Tom Decay | 50 to 2000 ms | 500 ms |
| Cymbal Decay | 200 to 6000 ms | 2000 ms |

### Duo Synth

Kind: `duo_synth`

| Control | Range | Default |
|---|---|---|
| Engine A | Shaped, Noise, Plucked, Harmonic | Shaped |
| Shape A | 0 to 100 % | 66 % |
| Octave A | -2, -1, 0, +1, +2 | 0 |
| Level A | 0 to 100 % | 80 % |
| Engine B | Shaped, Noise, Plucked, Harmonic | Shaped |
| Shape B | 0 to 100 % | 100 % |
| Pitch B | -24 to 24 st | 0 st |
| Detune B | -50 to 50 ct | 7 ct |
| Level B | 0 to 100 % | 50 % |
| Cutoff | 30 to 18000 Hz | 2500 Hz |
| Resonance | 0 to 100 % | 20 % |
| Filter Env | -100 to 100 % | 40 % |
| Attack | 1 to 5000 ms | 5 ms |
| Decay | 5 to 8000 ms | 600 ms |
| Sustain | 0 to 100 % | 70 % |
| Release | 5 to 8000 ms | 400 ms |
| Mod Attack | 1 to 5000 ms | 2 ms |
| Mod Decay | 5 to 8000 ms | 400 ms |
| LFO Rate | 0.05 to 30 Hz | 5 Hz |
| LFO Shape | Sine, Triangle, Square, Random | Sine |
| Mod 1 From | Off, LFO, Mod Env, Velocity, Slide, Pressure, Key | Slide |
| Mod 1 To | Pitch, Cutoff, Shape A, Shape B, Engine B, Amp | Cutoff |
| Mod 1 Amt | -100 to 100 % | 50 % |
| Mod 2 From | Off, LFO, Mod Env, Velocity, Slide, Pressure, Key | Pressure |
| Mod 2 To | Pitch, Cutoff, Shape A, Shape B, Engine B, Amp | Shape A |
| Mod 2 Amt | -100 to 100 % | 40 % |
| Mod 3 From | Off, LFO, Mod Env, Velocity, Slide, Pressure, Key | LFO |
| Mod 3 To | Pitch, Cutoff, Shape A, Shape B, Engine B, Amp | Pitch |
| Mod 3 Amt | -100 to 100 % | 0 % |
| Level | -36 to 6 dB | -8 dB |

### Electric Piano

Kind: `epiano`

| Control | Range | Default |
|---|---|---|
| Tine | 0 to 100 % | 40 % |
| Hardness | 0 to 100 % | 50 % |
| Decay | 200 to 10000 ms | 3000 ms |
| Release | 10 to 3000 ms | 250 ms |
| Tremolo Rate | 0.1 to 12 Hz | 4.5 Hz |
| Tremolo | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### External Instrument

Kind: `ext_inst`

| Control | Range | Default |
|---|---|---|
| MIDI To | Port 1, Port 2, Port 3, Port 4, Port 5, Port 6, Port 7, Port 8 | Port 1 |
| Channel | 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 | 1 |
| Audio From | 1/2, 1, 2 | 1/2 |
| Gain | -24 to 24 dB | 0 dB |
| Hardware Latency | 0 to 100 ms | 0 ms |

### FM Synth

Kind: `fm_synth`

| Control | Range | Default |
|---|---|---|
| Mod Ratio | 0.5 to 16 | 2 |
| Mod Amount | 0 to 10 | 3 |
| Feedback | 0 to 100 % | 0 % |
| Mod Decay | 5 to 5000 ms | 400 ms |
| Attack | 1 to 5000 ms | 2 ms |
| Decay | 5 to 8000 ms | 600 ms |
| Sustain | 0 to 100 % | 60 % |
| Release | 5 to 8000 ms | 300 ms |
| Vel > Mod | 0 to 100 % | 50 % |
| Level | -36 to 6 dB | -8 dB |

### Grain Cloud

Kind: `grain_cloud`

| Control | Range | Default |
|---|---|---|
| Position | 0 to 100 % | 30 % |
| Spray | 0 to 2000 ms | 300 ms |
| Grain Size | 5 to 1000 ms | 150 ms |
| Density | 1 to 200 Hz | 40 Hz |
| Shape | Smooth, Triangle, Flat, Percussive | Smooth |
| Scan | -200 to 200 % | 10 % |
| Transpose | -48 to 48 st | 0 st |
| Pitch Spray | 0 to 100 ct | 12 ct |
| Spread | 0 to 100 % | 80 % |
| Attack | 1 to 5000 ms | 300 ms |
| Decay | 1 to 10000 ms | 1500 ms |
| Sustain | 0 to 100 % | 80 % |
| Release | 1 to 10000 ms | 2500 ms |
| Filter | 40 to 20000 Hz | 12000 Hz |
| Resonance | 0 to 100 % | 10 % |
| Root Key | 0 to 127 | 60 |
| Level | -36 to 6 dB | -6 dB |
| Freeze | Off / On | Off |
| Reverse | 0 to 100 % | 20 % |
| Octave Jumps | 0 to 100 % | 15 % |

### Grain Player

Kind: `grain_player`

| Control | Range | Default |
|---|---|---|
| Position | 0 to 100 % | 30 % |
| Spray | 0 to 2000 ms | 40 ms |
| Grain Size | 5 to 1000 ms | 80 ms |
| Density | 1 to 200 Hz | 25 Hz |
| Shape | Smooth, Triangle, Flat, Percussive | Smooth |
| Scan | -200 to 200 % | 0 % |
| Transpose | -48 to 48 st | 0 st |
| Pitch Spray | 0 to 100 ct | 0 ct |
| Spread | 0 to 100 % | 50 % |
| Attack | 1 to 5000 ms | 20 ms |
| Decay | 1 to 10000 ms | 500 ms |
| Sustain | 0 to 100 % | 80 % |
| Release | 1 to 10000 ms | 600 ms |
| Filter | 40 to 20000 Hz | 20000 Hz |
| Resonance | 0 to 100 % | 10 % |
| Root Key | 0 to 127 | 60 |
| Level | -36 to 6 dB | -3 dB |

### Hi-Hat Synth

Kind: `hat_synth`

| Control | Range | Default |
|---|---|---|
| Tune | 3000 to 14000 Hz | 8000 Hz |
| Decay | 10 to 4000 ms | 90 ms |
| Tone | 0 to 100 % | 50 % |
| Drive | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### Kick Synth

Kind: `kick_synth`

| Control | Range | Default |
|---|---|---|
| Tune | 30 to 150 Hz | 52 Hz |
| Decay | 10 to 4000 ms | 450 ms |
| Pitch Env | 0 to 100 % | 60 % |
| Drive | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### Mallet Physics

Kind: `mallet_synth`

| Control | Range | Default |
|---|---|---|
| Material | 0 to 100 % | 30 % |
| Decay | 50 to 8000 ms | 1500 ms |
| Brightness | 0 to 100 % | 50 % |
| Mallet Hardness | 0 to 100 % | 40 % |
| Release | 10 to 4000 ms | 600 ms |
| Level | -36 to 6 dB | -6 dB |

### Multi Sampler

Kind: `multi_sampler`

| Control | Range | Default |
|---|---|---|
| Transpose | -48 to 48 st | 0 st |
| Attack | 0.1 to 5000 ms | 1 ms |
| Decay | 1 to 20000 ms | 20000 ms |
| Sustain | 0 to 100 % | 100 % |
| Release | 1 to 10000 ms | 300 ms |
| Velocity Sens | 0 to 100 % | 70 % |
| Level | -36 to 6 dB | 0 dB |

### One-Shot Sampler

Kind: `drum_sampler`

| Control | Range | Default |
|---|---|---|
| Start | 0 to 100 % | 0 % |
| Length | 1 to 100 % | 100 % |
| Transpose | -48 to 48 st | 0 st |
| Root Key | 0 to 127 | 60 |
| Pitch Env | -48 to 48 st | 0 st |
| Pitch Decay | 1 to 2000 ms | 60 ms |
| Effect | None, FM, Ring Mod, Noise, Sub Tone, Crush | None |
| Effect Amount | 0 to 100 % | 0 % |
| Effect Freq | 20 to 8000 Hz | 440 Hz |
| Attack | 0.1 to 200 ms | 0.5 ms |
| Decay | 10 to 10000 ms | 10000 ms |
| Filter | 40 to 20000 Hz | 20000 Hz |
| Resonance | 0 to 100 % | 10 % |
| Vel > Vol | 0 to 100 % | 60 % |
| Level | -36 to 6 dB | -3 dB |

### Sampler

Kind: `sampler`

| Control | Range | Default |
|---|---|---|
| Root Note | 0 to 127 | 60 |
| Transpose | -48 to 48 st | 0 st |
| Fine Tune | -100 to 100 ct | 0 ct |
| Key Tracking | Off / On | On |
| Lowest Key | 0 to 127 | 0 |
| Highest Key | 0 to 127 | 127 |
| Lowest Velocity | 1 to 127 | 1 |
| Highest Velocity | 1 to 127 | 127 |
| Velocity Sens | 0 to 100 % | 70 % |
| Attack | 0.1 to 5000 ms | 1 ms |
| Decay | 1 to 10000 ms | 300 ms |
| Sustain | 0 to 100 % | 100 % |
| Release | 1 to 10000 ms | 150 ms |
| Play Mode | Gate, One Shot | Gate |
| Sample Start | 0 to 100 % | 0 % |
| Loop | Off, Forward, Ping-Pong | Off |
| Loop Start | 0 to 100 % | 0 % |
| Loop End | 0 to 100 % | 100 % |
| Level | -48 to 12 dB | 0 dB |
| Sample End | 0 to 100 % | 100 % |

### Snare Synth

Kind: `snare_synth`

| Control | Range | Default |
|---|---|---|
| Tune | 100 to 500 Hz | 190 Hz |
| Decay | 10 to 4000 ms | 220 ms |
| Snap | 0 to 100 % | 60 % |
| Drive | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### String Physics

Kind: `string_synth`

| Control | Range | Default |
|---|---|---|
| Decay | 0 to 100 % | 70 % |
| Brightness | 0 to 100 % | 50 % |
| Pluck Position | 5 to 50 % | 20 % |
| Body | 0 to 100 % | 40 % |
| Damping | 10 to 2000 ms | 120 ms |
| Level | -36 to 6 dB | -4 dB |

### Subtractive Synth

Kind: `subtractive_synth`

| Control | Range | Default |
|---|---|---|
| Osc 1 | Saw, Square, Sine, Triangle | Saw |
| Osc 2 | Saw, Square, Sine, Triangle | Saw |
| Osc 2 Pitch | -24 to 24 st | 0 st |
| Osc 2 Detune | -100 to 100 ct | 7 ct |
| Osc Mix | 0 to 100 % | 50 % |
| Cutoff | 20 to 20000 Hz | 2000 Hz |
| Resonance | 0 to 100 % | 20 % |
| Filter Env | -100 to 100 % | 30 % |
| Amp Attack | 0.5 to 5000 ms | 5 ms |
| Amp Decay | 1 to 5000 ms | 200 ms |
| Amp Sustain | 0 to 100 % | 70 % |
| Amp Release | 1 to 10000 ms | 300 ms |
| Filter Attack | 0.5 to 5000 ms | 5 ms |
| Filter Decay | 1 to 5000 ms | 300 ms |
| Filter Sustain | 0 to 100 % | 30 % |
| Filter Release | 1 to 10000 ms | 300 ms |
| Glide | 0 to 1000 ms | 0 ms |
| Velocity Sens | 0 to 100 % | 70 % |
| Level | -48 to 6 dB | -6 dB |

### Tom Synth

Kind: `tom_synth`

| Control | Range | Default |
|---|---|---|
| Tune | 60 to 400 Hz | 130 Hz |
| Decay | 10 to 4000 ms | 400 ms |
| Pitch Env | 0 to 100 % | 40 % |
| Drive | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### Wavetable Synth

Kind: `wavetable_synth`

| Control | Range | Default |
|---|---|---|
| Position | 0 to 100 % | 30 % |
| Unison Detune | 0 to 50 ct | 10 ct |
| Cutoff | 30 to 18000 Hz | 6000 Hz |
| Resonance | 0 to 100 % | 15 % |
| Env > Position | -100 to 100 % | 0 % |
| Attack | 1 to 5000 ms | 5 ms |
| Decay | 5 to 8000 ms | 800 ms |
| Sustain | 0 to 100 % | 70 % |
| Release | 5 to 8000 ms | 400 ms |
| Level | -36 to 6 dB | -10 dB |

## MIDI Effects

### Arpeggiator

Kind: `midi_arp`

| Control | Range | Default |
|---|---|---|
| Style | Up, Down, Up & Down, Random, As Played, Down & Up, Converge, Diverge, Chord, Pinky Up, Thumb Up | Up |
| Rate | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/16 |
| Gate | 10 to 200 % | 60 % |
| Steps | 1 to 8 | 1 |
| Played Velocity | Off / On | On |
| Distance | -24 to 24 st | 12 st |
| Velocity Decay | 0 to 100 % | 0 % |
| Retrigger | Off, Note, Beat | Off |
| Swing | 0 to 75 % | 0 % |

### Bounce

Kind: `midi_bounce`

| Control | Range | Default |
|---|---|---|
| First Gap | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/4 |
| Bounces | 1 to 24 | 8 |
| Shrink | 50 to 95 % | 75 % |
| Velocity Decay | 0 to 50 % | 12 % |
| Pitch Step | -12 to 12 st | 0 st |

### CC Control

Kind: `midi_cc`

| Control | Range | Default |
|---|---|---|
| Mod Wheel | 0 to 127 | 0 |
| Pitch Bend | -100 to 100 % | 0 % |
| Pressure | 0 to 127 | 0 |
| CC A | 0 to 127 | 74 |
| Value A | 0 to 127 | 64 |
| CC B | 0 to 127 | 71 |
| Value B | 0 to 127 | 64 |

### Chord

Kind: `midi_chord`

| Control | Range | Default |
|---|---|---|
| Shift 1 | -36 to 36 st | 4 st |
| Shift 2 | -36 to 36 st | 7 st |
| Shift 3 | -36 to 36 st | 0 st |
| Velocity | 1 to 200 % | 100 % |
| Shift 4 | -36 to 36 st | 0 st |
| Shift 5 | -36 to 36 st | 0 st |
| Shift 6 | -36 to 36 st | 0 st |
| Chord Type | Manual, Major, Minor, Seventh, Major 7, Minor 7, Sus 2, Sus 4, Power, Diminished, Augmented, Add 9, Octaves | Manual |

### Humanize

Kind: `midi_humanize`

| Control | Range | Default |
|---|---|---|
| Timing | 0 to 60 ms | 12 ms |
| Velocity | 0 to 40 | 10 |

### Latch

Kind: `midi_latch`

| Control | Range | Default |
|---|---|---|
| Mode | Until Next Chord, Toggle | Until Next Chord |

### MIDI Echo

Kind: `midi_echo`

| Control | Range | Default |
|---|---|---|
| Time | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/8 |
| Feedback | 0 to 100 % | 60 % |
| Repeats | 1 to 8 | 3 |
| Pitch Step | -12 to 12 st | 0 st |
| Sync | Off / On | On |
| Time (ms) | 10 to 2000 ms | 250 ms |

### MIDI Monitor

Kind: `midi_monitor`

| Control | Range | Default |
|---|---|---|
| Hold | Off / On | Off |

### MPE Control

Kind: `midi_mpe`

| Control | Range | Default |
|---|---|---|
| Bend | 0 to 200 % | 100 % |
| Slide | 0 to 200 % | 100 % |
| Slide Curve | -100 to 100 % | 0 % |
| Pressure | 0 to 200 % | 100 % |
| Pressure Curve | -100 to 100 % | 0 % |

### Note Chance

Kind: `midi_chance`

| Control | Range | Default |
|---|---|---|
| Chance | 0 to 100 % | 75 % |
| Always Above | 1 to 128 | 128 |

### Note Duration

Kind: `midi_length`

| Control | Range | Default |
|---|---|---|
| Sync | Off / On | Off |
| Sync Length | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/8 |
| Length | 10 to 4000 ms | 250 ms |
| Trigger | Key Down, Key Up | Key Down |

### Note Repeat

Kind: `midi_repeat`

| Control | Range | Default |
|---|---|---|
| Rate | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/16 |
| Gate | 5 to 100 % | 50 % |
| Velocity Decay | 0 to 50 % | 0 % |

### Pitch

Kind: `midi_pitch`

| Control | Range | Default |
|---|---|---|
| Pitch | -48 to 48 st | 0 st |
| Lowest | 0 to 127 | 0 |
| Highest | 0 to 127 | 127 |
| Out of Range | Let Through, Drop, Fold In | Let Through |

### Pitch Randomizer

Kind: `midi_random`

| Control | Range | Default |
|---|---|---|
| Chance | 0 to 100 % | 50 % |
| Choices | 1 to 24 | 4 |
| Step | 1 to 12 st | 1 st |
| Mode | Random, Alternate | Random |
| Direction | Up, Down, Both | Up |

### Scale

Kind: `midi_scale`

| Control | Range | Default |
|---|---|---|
| Transpose | -24 to 24 st | 0 st |
| Own Scale | Off / On | Off |
| Root | C, C#, D, D#, E, F, F#, G, G#, A, A#, B | C |
| Scale | Major, Minor, Dorian, Phrygian, Lydian, Mixolydian, Harmonic Minor, Minor Blues, Major Pentatonic, Minor Pentatonic, Locrian, Whole Tone, Half-whole Dim., Whole-half Dim., Harmonic Major, Dorian #4, Phrygian Dominant, Melodic Minor, Lydian Augmented, Lydian Dominant, Super Locrian, 8-Tone Spanish, Bhairav, Hungarian Minor, Hirajoshi, In-Sen, Iwato, Kumoi, Pelog Selisir, Pelog Tembung, Chromatic | Major |
| Snap | Nearest, Up, Down | Nearest |

### Strum

Kind: `midi_strum`

| Control | Range | Default |
|---|---|---|
| Spread | 0 to 250 ms | 40 ms |
| Direction | Up, Down, Alternate | Up |
| Velocity Tilt | -50 to 50 % | 0 % |

### Velocity

Kind: `midi_velocity`

| Control | Range | Default |
|---|---|---|
| Out Low | 1 to 127 | 1 |
| Out High | 1 to 127 | 127 |
| Random | 0 to 64 | 0 |
| Mode | Scale, Clip, Gate, Fixed | Scale |
| In Low | 1 to 127 | 1 |
| In High | 1 to 127 | 127 |
| Curve | -100 to 100 % | 0 % |
| Fixed | 1 to 127 | 100 |

## Modulators

### Envelope Follower

Kind: `mod_env`

| Control | Range | Default |
|---|---|---|
| Gain | 0 to 24 dB | 6 dB |
| Rise | 1 to 1000 ms | 20 ms |
| Fall | 5 to 3000 ms | 200 ms |
| Depth | -100 to 100 % | 50 % |

### Envelope MIDI

Kind: `mod_envmidi`

| Control | Range | Default |
|---|---|---|
| Attack | 1 to 5000 ms | 10 ms |
| Decay | 1 to 5000 ms | 300 ms |
| Sustain | 0 to 100 % | 50 % |
| Release | 1 to 10000 ms | 400 ms |
| Velocity | 0 to 100 % | 50 % |
| Depth | -100 to 100 % | 50 % |

### Expression Control

Kind: `mod_expr`

| Control | Range | Default |
|---|---|---|
| Input | Velocity, Mod Wheel, Pitch Bend, Pressure, Key, Random | Velocity |
| Min | 0 to 100 % | 0 % |
| Max | 0 to 100 % | 100 % |
| Smooth | 1 to 2000 ms | 20 ms |
| Depth | -100 to 100 % | 50 % |

### LFO

Kind: `mod_lfo`

| Control | Range | Default |
|---|---|---|
| Rate | 0.02 to 20 Hz | 1 Hz |
| Sync | Off / On | On |
| Sync Rate | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/4 |
| Shape | Sine, Triangle, Saw Up, Saw Down, Square, Random | Sine |
| Depth | 0 to 100 % | 50 % |
| Phase | 0 to 360 | 0 |

### Shaper MIDI

Kind: `mod_shaper`

| Control | Range | Default |
|---|---|---|
| Shape | Rise, Fall, Hump, Steps, Bounce, Pulse | Hump |
| Rate | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/4 |
| Trigger | Free, Note | Free |
| Depth | -100 to 100 % | 50 % |

## Audio Effects

## Audio Effects: Delay

### Granular Delay

Kind: `grain_delay`

| Control | Range | Default |
|---|---|---|
| Sync | Off / On | Off |
| Sync Rate | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/16 |
| Delay Time | 1 to 1000 ms | 100 ms |
| Spray | 0 to 500 ms | 0 ms |
| Frequency | 1 to 150 Hz | 60 Hz |
| Pitch | -36 to 12 st | 0 st |
| Random Pitch | 0 to 100 % | 0 % |
| Feedback | 0 to 95 % | 0 % |
| Dry/Wet | 0 to 100 % | 50 % |

### Looper

Kind: `looper`

| Control | Range | Default |
|---|---|---|
| State | Stop, Record, Play, Overdub | Stop |
| Feedback | 0 to 100 % | 100 % |
| Speed | Half, Normal, Double | Normal |
| Reverse | Off / On | Off |
| Loop Level | -36 to 6 dB | 0 dB |
| Monitor | 0 to 100 % | 100 % |

### Mod Delay

Kind: `mod_delay`

| Control | Range | Default |
|---|---|---|
| Time | 1 to 2000 ms | 250 ms |
| Feedback | -99 to 99 % | 30 % |
| Mix | 0 to 100 % | 30 % |
| Mod Rate | 0.01 to 10 Hz | 0.5 Hz |
| Mod Depth | 0 to 100 % | 0 % |
| LPF | 500 to 20000 Hz | 12000 Hz |

### Spectral Delay

Kind: `spectral_time`

| Control | Range | Default |
|---|---|---|
| Freeze | Off / On | Off |
| Delay Time | 10 to 2000 ms | 250 ms |
| Feedback | 0 to 95 % | 40 % |
| Tilt | -100 to 100 % | 0 % |
| Spray | 0 to 100 % | 0 % |
| Dry/Wet | 0 to 100 % | 50 % |

### Stutter Repeat

Kind: `beat_repeat`

| Control | Range | Default |
|---|---|---|
| Interval | 1/32, 1/16, 1/8, 1/4, 1/2, 1 Bar, 2 Bars, 4 Bars | 1 Bar |
| Offset | 0 to 15 | 0 |
| Grid | 1/32, 1/16, 1/8, 1/4, 1/2, 1 Bar | 1/16 |
| Chance | 0 to 100 % | 100 % |
| Gate | 1 to 16 | 8 |
| Pitch | -48 to 0 st | 0 st |
| Decay | 0 to 100 % | 0 % |
| Mode | Mix, Insert, Gate | Insert |
| Volume | -36 to 0 dB | 0 dB |
| Filter | Off / On | Off |
| Filter Freq | 50 to 18000 Hz | 1000 Hz |
| Filter Width | 0.5 to 9 | 4 |

### Tempo Echo

Kind: `tempo_echo`

| Control | Range | Default |
|---|---|---|
| Sync | Off / On | On |
| Time L | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/8 |
| Time R | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/8D |
| Time L ms | 1 to 2000 ms | 250 ms |
| Time R ms | 1 to 2000 ms | 375 ms |
| Link | Off / On | Off |
| Feedback | 0 to 95 % | 45 % |
| Ping Pong | Off / On | Off |
| Filter Low | 20 to 2000 Hz | 150 Hz |
| Filter High | 500 to 20000 Hz | 7000 Hz |
| Wobble | 0 to 100 % | 0 % |
| Stereo | 0 to 100 % | 100 % |
| Dry/Wet | 0 to 100 % | 35 % |
| Transition | Repitch, Fade, Jump | Repitch |
| Freeze | Off / On | Off |

### Time Align

Kind: `time_align`

| Control | Range | Default |
|---|---|---|
| Left Delay | 0 to 100 ms | 0 ms |
| Right Delay | 0 to 100 ms | 0 ms |
| Link | Off / On | On |

### Triple Filter Delay

Kind: `filter_delay`

| Control | Range | Default |
|---|---|---|
| L On | Off / On | On |
| L Freq | 50 to 18000 Hz | 800 Hz |
| L Width | 0.5 to 9 | 4 |
| L Sync | Off / On | On |
| L Sixteenths | 1, 2, 3, 4, 5, 6, 8, 16 | 3 |
| L Time | 1 to 5000 ms | 250 ms |
| L Feedback | 0 to 100 % | 30 % |
| L Pan | -50 to 50 | -50 |
| L Volume | -36 to 12 dB | 0 dB |
| L+R On | Off / On | On |
| L+R Freq | 50 to 18000 Hz | 800 Hz |
| L+R Width | 0.5 to 9 | 4 |
| L+R Sync | Off / On | On |
| L+R Sixteenths | 1, 2, 3, 4, 5, 6, 8, 16 | 1 |
| L+R Time | 1 to 5000 ms | 250 ms |
| L+R Feedback | 0 to 100 % | 30 % |
| L+R Pan | -50 to 50 | 0 |
| L+R Volume | -36 to 12 dB | -4 dB |
| R On | Off / On | On |
| R Freq | 50 to 18000 Hz | 800 Hz |
| R Width | 0.5 to 9 | 4 |
| R Sync | Off / On | On |
| R Sixteenths | 1, 2, 3, 4, 5, 6, 8, 16 | 5 |
| R Time | 1 to 5000 ms | 250 ms |
| R Feedback | 0 to 100 % | 30 % |
| R Pan | -50 to 50 | 50 |
| R Volume | -36 to 12 dB | 0 dB |
| Dry | -36 to 12 dB | 0 dB |

## Audio Effects: Distortion and Character

### Amp Sim

Kind: `amp_sim`

| Control | Range | Default |
|---|---|---|
| Amp Type | Clean, Boost, Blues, Rock, Lead, Heavy, Bass | Blues |
| Gain | 0 to 10 | 5 |
| Bass | 0 to 10 | 5 |
| Middle | 0 to 10 | 5 |
| Treble | 0 to 10 | 5 |
| Presence | 0 to 10 | 5 |
| Volume | 0 to 10 | 5 |
| Dry/Wet | 0 to 100 % | 100 % |

### Bit Crusher

Kind: `lofi`

| Control | Range | Default |
|---|---|---|
| Bit Depth | 1 to 24 | 8 |
| Sample Rate | 500 to 48000 Hz | 11025 Hz |
| Noise | 0 to 100 % | 0 % |
| Mix | 0 to 100 % | 100 % |

### Erode

Kind: `erode`

| Control | Range | Default |
|---|---|---|
| Mode | Noise, Wide Noise, Sine | Sine |
| Frequency | 100 to 18000 Hz | 1000 Hz |
| Width | 0.1 to 10 | 0.3 |
| Amount | 0 to 100 % | 0 % |

### Multi Drive

Kind: `multi_drive`

| Control | Range | Default |
|---|---|---|
| Routing | Single, Serial, Parallel, Mid/Side | Serial |
| Shape 1 | Soft, Hard, Fold, Tube, Rectify, Crush | Soft |
| Drive 1 | 0 to 36 dB | 12 dB |
| Filter 1 | 60 to 18000 Hz | 18000 Hz |
| Shape 2 | Soft, Hard, Fold, Tube, Rectify, Crush | Tube |
| Drive 2 | 0 to 36 dB | 6 dB |
| Filter 2 | 60 to 18000 Hz | 9000 Hz |
| Feedback | 0 to 95 % | 0 % |
| Feedback Time | 1 to 1000 ms | 30 ms |
| Tone | -100 to 100 % | 0 % |
| Output | -24 to 12 dB | -6 dB |
| Dry/Wet | 0 to 100 % | 100 % |

### Overdrive

Kind: `overdrive`

| Control | Range | Default |
|---|---|---|
| Filter Freq | 50 to 20000 Hz | 1250 Hz |
| Bandwidth | 0.5 to 9 | 6.5 |
| Drive | 0 to 100 % | 50 % |
| Tone | 0 to 100 % | 50 % |
| Dynamics | 0 to 100 % | 50 % |
| Dry/Wet | 0 to 100 % | 100 % |

### Pedal

Kind: `pedal`

| Control | Range | Default |
|---|---|---|
| Gain | 0 to 100 % | 0 % |
| Output | -20 to 20 dB | 0 dB |
| Type | Overdrive, Distortion, Fuzz | Overdrive |
| Bass | -100 to 100 % | 0 % |
| Mid | -100 to 100 % | 0 % |
| Treble | -100 to 100 % | 0 % |
| Sub | Off / On | Off |
| Dry/Wet | 0 to 100 % | 100 % |

### Saturator

Kind: `saturator`

| Control | Range | Default |
|---|---|---|
| Drive | 0 to 36 dB | 6 dB |
| Asymmetry | 0 to 100 % | 0 % |
| Tone | 1000 to 20000 Hz | 20000 Hz |
| Mix | 0 to 100 % | 100 % |
| Output | -24 to 12 dB | 0 dB |
| Curve | Soft, Analog Clip, Medium, Hard, Sine Fold, Digital Clip | Soft |

### Speaker Cabinet

Kind: `speaker_cab`

| Control | Range | Default |
|---|---|---|
| Speaker | 1x12, 2x12, 4x12, 4x10, 4x10 Bass | 1x12 |
| Microphone | Near On-Axis, Near Off-Axis, Far | Near On-Axis |
| Mic Type | Dynamic, Condenser | Condenser |
| Mono Output | Off / On | On |
| Dry/Wet | 0 to 100 % | 100 % |

### Tube Drive

Kind: `tube_drive`

| Control | Range | Default |
|---|---|---|
| Drive | 0 to 36 dB | 6 dB |
| Bias | 0 to 100 % | 0 % |
| Tone | 0 to 100 % | 50 % |
| Envelope | -100 to 100 % | 0 % |
| Attack | 1 to 200 ms | 5 ms |
| Release | 10 to 2000 ms | 35 ms |
| Output | -24 to 12 dB | 0 dB |
| Dry/Wet | 0 to 100 % | 100 % |

### Vinyl

Kind: `vinyl`

| Control | Range | Default |
|---|---|---|
| Tracing Drive | 0 to 100 % | 20 % |
| Tracing Freq | 50 to 18000 Hz | 2500 Hz |
| Pinch Drive | 0 to 100 % | 0 % |
| Crackle Density | 0 to 100 % | 20 % |
| Crackle Volume | -40 to 0 dB | -18 dB |
| Dry/Wet | 0 to 100 % | 100 % |

## Audio Effects: Dynamics

### Band Shaper

Kind: `band_shaper`

| Control | Range | Default |
|---|---|---|
| Low Crossover | 60 to 1000 Hz | 200 Hz |
| High Crossover | 1000 to 12000 Hz | 3000 Hz |
| Low Attack | -100 to 100 % | 0 % |
| Low Sustain | -100 to 100 % | 0 % |
| Mid Attack | -100 to 100 % | 0 % |
| Mid Sustain | -100 to 100 % | 0 % |
| High Attack | -100 to 100 % | 0 % |
| High Sustain | -100 to 100 % | 0 % |
| Output | -24 to 12 dB | 0 dB |
| Dry/Wet | 0 to 100 % | 100 % |

### Bus Compressor

Kind: `bus_comp`

| Control | Range | Default |
|---|---|---|
| Threshold | -40 to 0 dB | 0 dB |
| Ratio | 2, 4, 10 | 2 |
| Attack (ms) | 0.01, 0.1, 0.3, 1, 3, 10, 30 | 1 |
| Release (s) | 0.1, 0.2, 0.4, 0.6, 0.8, 1.2, Auto | Auto |
| Makeup | 0 to 20 dB | 0 dB |
| Soft Clip | Off / On | Off |
| Dry/Wet | 0 to 100 % | 100 % |

### Compressor/Limiter

Kind: `compressor`

| Control | Range | Default |
|---|---|---|
| Threshold | -60 to 0 dB | -20 dB |
| Ratio | 1 to 100:1 | 4:1 |
| Attack | 0.01 to 300 ms | 10 ms |
| Release | 5 to 3000 ms | 100 ms |
| Knee | 0 to 24 dB | 6 dB |
| Makeup | 0 to 40 dB | 0 dB |
| SC HPF | Off / On | Off |
| SC HPF Freq | 20 to 500 Hz | 100 Hz |
| Limit | Off / On | Off |
| Lookahead | 0 to 10 ms | 0 ms |
| Mix | 0 to 100 % | 100 % |
| Detect | Peak, RMS | Peak |
| Expand | Off / On | Off |

### Drum Bus

Kind: `drum_bus`

| Control | Range | Default |
|---|---|---|
| Trim | -24 to 0 dB | 0 dB |
| Comp | Off / On | Off |
| Drive | 0 to 100 % | 20 % |
| Crunch | 0 to 100 % | 0 % |
| Damp | 500 to 20000 Hz | 9200 Hz |
| Transients | -100 to 100 % | 0 % |
| Boom | 0 to 100 % | 0 % |
| Boom Freq | 30 to 90 Hz | 50 Hz |
| Boom Decay | 0 to 100 % | 50 % |
| Output | -24 to 12 dB | 0 dB |
| Dry/Wet | 0 to 100 % | 100 % |

### Expander/Gate

Kind: `expander_gate`

| Control | Range | Default |
|---|---|---|
| Threshold | -80 to 0 dB | -40 dB |
| Ratio | 1 to 100:1 | 100:1 |
| Range | 0 to 80 dB | 80 dB |
| Attack | 0.01 to 100 ms | 0.5 ms |
| Hold | 0 to 2000 ms | 50 ms |
| Release | 1 to 4000 ms | 100 ms |

### Maximizer

Kind: `maximizer`

| Control | Range | Default |
|---|---|---|
| Threshold | -30 to 0 dB | 0 dB |
| Ceiling | -30 to 0 dB | -0.3 dB |
| Release | 1 to 1000 ms | 50 ms |

### Pump

Kind: `pump`

| Control | Range | Default |
|---|---|---|
| Rate | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/4 |
| Depth | 0 to 100 % | 80 % |
| Release | 5 to 100 % | 60 % |
| Curve | -100 to 100 % | 30 % |

### Saturating Limiter

Kind: `color_limiter`

| Control | Range | Default |
|---|---|---|
| Gain | 0 to 24 dB | 0 dB |
| Ceiling | -12 to 0 dB | -0.3 dB |
| Saturation | 0 to 100 % | 30 % |
| Color | -100 to 100 % | 0 % |
| Release | 5 to 500 ms | 60 ms |
| Lookahead | Off / On | On |

### Three-Band Dynamics

Kind: `multiband_dyn`

| Control | Range | Default |
|---|---|---|
| Low Crossover | 50 to 1000 Hz | 120 Hz |
| High Crossover | 1000 to 15000 Hz | 2500 Hz |
| Low Threshold | -60 to 0 dB | -20 dB |
| Low Ratio | 1 to 20:1 | 2:1 |
| Low Gain | -24 to 24 dB | 0 dB |
| Mid Threshold | -60 to 0 dB | -20 dB |
| Mid Ratio | 1 to 20:1 | 2:1 |
| Mid Gain | -24 to 24 dB | 0 dB |
| High Threshold | -60 to 0 dB | -20 dB |
| High Ratio | 1 to 20:1 | 2:1 |
| High Gain | -24 to 24 dB | 0 dB |
| Amount | 0 to 100 % | 100 % |
| Output | -24 to 24 dB | 0 dB |

### Transient Shaper

Kind: `transient`

| Control | Range | Default |
|---|---|---|
| Attack | -100 to 100 % | 0 % |
| Sustain | -100 to 100 % | 0 % |
| Output | -24 to 12 dB | 0 dB |
| Dry/Wet | 0 to 100 % | 100 % |

## Audio Effects: EQ and Filters

### Auto Filter

Kind: `auto_filter`

| Control | Range | Default |
|---|---|---|
| Filter Type | Low-pass, High-pass, Band-pass, Notch, Morph, DJ, Comb, Resampling, Notch + Low-pass, Vowel | Low-pass |
| Frequency | 26 to 19900 Hz | 1200 Hz |
| Resonance | 0 to 100 % | 25 % |
| Env Amount | -100 to 100 % | 0 % |
| Env Release | 5 to 2000 ms | 200 ms |
| LFO Amount | 0 to 100 % | 0 % |
| LFO Shape | Sine, Triangle, Saw Down, Square, Random | Sine |
| LFO Rate | 0.02 to 30 Hz | 1 Hz |
| LFO Sync | Off / On | Off |
| Sync Rate | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/4 |
| Stereo Phase | 0 to 180 | 0 |
| Dry/Wet | 0 to 100 % | 100 % |
| Morph | 0 to 100 % | 0 % |
| Slope | 12 dB, 24 dB | 12 dB |
| Circuit | Clean, Warm, Edge, Smooth, Bite | Clean |
| Drive | 0 to 24 dB | 0 dB |

### EQ 7-Band

Kind: `eq_7band`

| Control | Range | Default |
|---|---|---|
| Input | -24 to 24 dB | 0 dB |
| HPF | Off / On | Off |
| HPF Freq | 10 to 2000 Hz | 80 Hz |
| HPF Slope | 6 dB/oct, 12 dB/oct, 18 dB/oct, 24 dB/oct | 12 dB/oct |
| LF Freq | 20 to 1000 Hz | 100 Hz |
| LF Gain | -24 to 24 dB | 0 dB |
| LF Q | 0.3 to 2 | 0.71 |
| LMF Freq | 20 to 2000 Hz | 250 Hz |
| LMF Gain | -24 to 24 dB | 0 dB |
| LMF Q | 0.1 to 10 | 1 |
| MF Freq | 100 to 8000 Hz | 1000 Hz |
| MF Gain | -24 to 24 dB | 0 dB |
| MF Q | 0.1 to 10 | 1 |
| HMF Freq | 500 to 20000 Hz | 4000 Hz |
| HMF Gain | -24 to 24 dB | 0 dB |
| HMF Q | 0.1 to 10 | 1 |
| HF Freq | 1000 to 20000 Hz | 8000 Hz |
| HF Gain | -24 to 24 dB | 0 dB |
| HF Q | 0.3 to 2 | 0.71 |
| LPF | Off / On | Off |
| LPF Freq | 1000 to 20000 Hz | 18000 Hz |
| LPF Slope | 6 dB/oct, 12 dB/oct, 18 dB/oct, 24 dB/oct | 12 dB/oct |
| Output | -24 to 24 dB | 0 dB |

### Three-Band EQ

Kind: `eq_three`

| Control | Range | Default |
|---|---|---|
| Gain Low | -70 to 6 dB | 0 dB |
| Gain Mid | -70 to 6 dB | 0 dB |
| Gain High | -70 to 6 dB | 0 dB |
| Low On | Off / On | On |
| Mid On | Off / On | On |
| High On | Off / On | On |
| Freq Low | 50 to 5000 Hz | 250 Hz |
| Freq High | 200 to 18000 Hz | 2500 Hz |

### Tone EQ

Kind: `channel_eq`

| Control | Range | Default |
|---|---|---|
| Low Cut | Off / On | Off |
| Low | -15 to 15 dB | 0 dB |
| Mid | -12 to 12 dB | 0 dB |
| Mid Freq | 120 to 7500 Hz | 1500 Hz |
| High | -15 to 15 dB | 0 dB |
| Output | -12 to 12 dB | 0 dB |

## Audio Effects: Modulation

### Auto Pan

Kind: `auto_pan`

| Control | Range | Default |
|---|---|---|
| Output | -24 to 12 dB | 0 dB |
| Width | 0 to 100 % | 100 % |
| Manual | -100 to 100 % | 0 % |
| Source | LFO, Envelope | LFO |
| Path | Left to Right, Right to Left | Left to Right |
| Rate (BPM) | 1 to 960 | 120 |
| Waveform | Sine, Triangle, Square, Saw Up, Saw Down, Half Sine, 4 Step Triangle | Sine |
| Trigger | Free, Single, Beat Clock, Envelope, Manual | Free |
| Manual Trigger | Off / On | Off |
| Link to Tempo | Off / On | Off |
| Duration | 16th Note, 8th Note, 1 Beat, 2 Beats, 1 Bar, 2 Bars, 4 Bars | 1 Bar |
| Threshold | -60 to -1 dB | -30 dB |
| Attack | 0.1 to 100 ms | 5 ms |
| Release | 5 to 2000 ms | 150 ms |

### Auto Wah

Kind: `auto_wah`

| Control | Range | Default |
|---|---|---|
| Frequency | 80 to 4000 Hz | 350 Hz |
| Range | 0 to 5 | 3 |
| Sensitivity | 0 to 100 % | 60 % |
| Resonance | 0 to 100 % | 60 % |
| Attack | 0.5 to 200 ms | 8 ms |
| Release | 10 to 2000 ms | 160 ms |
| Mode | Band-pass, Low-pass | Band-pass |
| Dry/Wet | 0 to 100 % | 100 % |

### Chorus

Kind: `chorus`

| Control | Range | Default |
|---|---|---|
| Rate | 0.01 to 20 Hz | 0.66 Hz |
| Amount | 0 to 100 % | 75 % |
| Delay | 1 to 30 ms | 12 ms |
| Feedback | 0 to 95 % | 0 % |
| Dry/Wet | 0 to 100 % | 80 % |
| Width | 0 to 200 % | 100 % |
| Mode | Classic, Ensemble, Vibrato | Classic |
| High-Pass | Off / On | On |
| HP Freq | 20 to 2000 Hz | 20 Hz |
| Invert Feedback | Off / On | Off |
| Warmth | 0 to 100 % | 10 % |
| Output | -24 to 12 dB | 0 dB |
| Offset | 0 to 180 | 0 |
| Shape | 0 to 100 % | 0 % |

### Flanger

Kind: `flanger`

| Control | Range | Default |
|---|---|---|
| Rate | 0.02 to 5 Hz | 0.25 Hz |
| Depth | 0 to 100 % | 70 % |
| Delay | 0.1 to 10 ms | 2 ms |
| Feedback | -95 to 95 % | 50 % |
| Mix | 0 to 100 % | 50 % |

### Frequency Shifter

Kind: `freq_shifter`

| Control | Range | Default |
|---|---|---|
| Shift | -1000 to 1000 Hz | 100 Hz |
| Fine | -10 to 10 Hz | 0 Hz |
| Wide | Off / On | Off |
| Dry/Wet | 0 to 100 % | 100 % |

### Phaser

Kind: `phaser`

| Control | Range | Default |
|---|---|---|
| Rate | 0.02 to 5 Hz | 0.5 Hz |
| Depth | 0 to 100 % | 70 % |
| Stages | 2, 4, 6, 8, 12 | 6 |
| Feedback | -95 to 95 % | 40 % |
| Center | 100 to 4000 Hz | 800 Hz |
| Mix | 0 to 100 % | 50 % |

### Resonant Body

Kind: `resonant_body`

| Control | Range | Default |
|---|---|---|
| Type | Beam, Marimba, String, Membrane, Plate, Pipe, Tube | Beam |
| Tune | 40 to 2000 Hz | 220 Hz |
| Decay | 0 to 100 % | 55 % |
| Material | 0 to 100 % | 50 % |
| Inharmonics | -100 to 100 % | 0 % |
| Width | 0 to 100 % | 60 % |
| Gain | -24 to 12 dB | 0 dB |
| Dry/Wet | 0 to 100 % | 50 % |

### Spectral Resonator

Kind: `spectral_resonator`

| Control | Range | Default |
|---|---|---|
| Pitch | 24 to 96 st | 48 st |
| Harmonics | 1 to 64 | 16 |
| Decay | 50 to 8000 ms | 800 ms |
| Stretch | -100 to 100 % | 0 % |
| Brightness | 0 to 100 % | 60 % |
| Dry/Wet | 0 to 100 % | 60 % |

### Vocoder

Kind: `vocoder`

| Control | Range | Default |
|---|---|---|
| Carrier | Noise, Saw, Pulse | Saw |
| Carrier Pitch | 40 to 1000 Hz | 110 Hz |
| Low Band | 60 to 1000 Hz | 100 Hz |
| High Band | 1500 to 16000 Hz | 7000 Hz |
| Formant | -12 to 12 st | 0 st |
| Release | 2 to 500 ms | 40 ms |
| Depth | 0 to 100 % | 100 % |
| Gain | -12 to 24 dB | 6 dB |
| Dry/Wet | 0 to 100 % | 100 % |

## Audio Effects: Pitch

### Pitch Correct

Kind: `pitch_correct`

| Control | Range | Default |
|---|---|---|
| Key | C, C#, D, D#, E, F, F#, G, G#, A, A#, B | C |
| Scale | Chromatic, Major, Minor, Major Pentatonic, Minor Pentatonic, Blues | Major |
| Retune Speed | 1 to 400 ms | 40 ms |
| Amount | 0 to 100 % | 100 % |
| Shift | -12 to 12 st | 0 st |
| Dry/Wet | 0 to 100 % | 100 % |

### Pitch Shifter

Kind: `pitch_shifter`

| Control | Range | Default |
|---|---|---|
| Semitones | -24 to 24 st | 0 st |
| Fine | -100 to 100 ct | 0 ct |
| Mix | 0 to 100 % | 100 % |

## Audio Effects: Reverb

### Convolution Reverb

Kind: `convolution`

| Control | Range | Default |
|---|---|---|
| Decay | 0.2 to 8 s | 2 s |
| Predelay | 0 to 200 ms | 10 ms |
| Low Cut | 20 to 1000 Hz | 80 Hz |
| High Cut | 1000 to 20000 Hz | 9000 Hz |
| Dry/Wet | 0 to 100 % | 30 % |

### Dual Reverb

Kind: `dual_reverb`

| Control | Range | Default |
|---|---|---|
| Algorithm | Dark Hall, Bright Room, Shimmer, Quartz | Dark Hall |
| Predelay | 0 to 250 ms | 20 ms |
| Size | 0 to 100 % | 60 % |
| Decay | 0.2 to 30 s | 3 s |
| Damping | 1000 to 20000 Hz | 7000 Hz |
| Early | 0 to 100 % | 40 % |
| Shimmer | 0 to 100 % | 0 % |
| Modulation | 0 to 100 % | 25 % |
| Width | 0 to 100 % | 100 % |
| Dry/Wet | 0 to 100 % | 30 % |
| Freeze | Off / On | Off |

### Room Reverb

Kind: `room_reverb`

| Control | Range | Default |
|---|---|---|
| Mix | 0 to 100 % | 25 % |
| Pre-Delay | 0 to 250 ms | 10 ms |
| Decay | 0.1 to 20 s | 1.2 s |
| Size | 0 to 100 % | 50 % |
| HF Damping | 1000 to 20000 Hz | 6000 Hz |
| Diffusion | 0 to 100 % | 70 % |
| Width | 0 to 100 % | 100 % |
| Low Cut | 20 to 1000 Hz | 20 Hz |

### Spectral Blur

Kind: `spectral_blur`

| Control | Range | Default |
|---|---|---|
| Blur | 0 to 100 % | 60 % |
| Low Freq | 20 to 20000 Hz | 200 Hz |
| High Freq | 20 to 20000 Hz | 12000 Hz |
| Halo | 0 to 100 % | 30 % |
| Residual | 0 to 100 % | 0 % |
| Dry/Wet | 0 to 100 % | 70 % |

## Audio Effects: Utilities and Others

### External Audio Effect

Kind: `ext_fx`

| Control | Range | Default |
|---|---|---|
| Audio To | 1/2, 3/4, 5/6, 7/8 | 3/4 |
| Audio From | 1/2, 1, 2 | 1/2 |
| Gain | -24 to 24 dB | 0 dB |
| Dry/Wet | 0 to 100 % | 100 % |
| Hardware Latency | 0 to 100 ms | 0 ms |

### Rack

Kind: `rack`

| Control | Range | Default |
|---|---|---|
| Macro 1 | 0 to 127 | 0 |
| Macro 2 | 0 to 127 | 0 |
| Macro 3 | 0 to 127 | 0 |
| Macro 4 | 0 to 127 | 0 |
| Macro 5 | 0 to 127 | 0 |
| Macro 6 | 0 to 127 | 0 |
| Macro 7 | 0 to 127 | 0 |
| Macro 8 | 0 to 127 | 0 |
| Chain Selector | 0 to 127 | 0 |

### Resonators

Kind: `resonators`

| Control | Range | Default |
|---|---|---|
| Frequency | 50 to 15000 Hz | 500 Hz |
| Note I | 24 to 96 | 48 |
| Decay | 0 to 100 % | 60 % |
| Color | 0 to 100 % | 50 % |
| Pitch II | -24 to 24 st | 7 st |
| Pitch III | -24 to 24 st | 12 st |
| Pitch IV | -24 to 24 st | 16 st |
| Pitch V | -24 to 24 st | 19 st |
| Gain I | 0 to 100 % | 100 % |
| Gain II | 0 to 100 % | 70 % |
| Gain III | 0 to 100 % | 50 % |
| Gain IV | 0 to 100 % | 0 % |
| Gain V | 0 to 100 % | 0 % |
| Width | 0 to 100 % | 100 % |
| Gain | -24 to 12 dB | 0 dB |
| Dry/Wet | 0 to 100 % | 50 % |

### Spectrum Analyzer

Kind: `spectrum`

| Control | Range | Default |
|---|---|---|
| Range | -120 to -30 dB | -84 dB |
| Average | 0 to 95 % | 60 % |

### Stereo Utility

Kind: `stereo_utility`

| Control | Range | Default |
|---|---|---|
| Gain | -35 to 35 dB | 0 dB |
| Width | 0 to 400 % | 100 % |
| Balance | -50 to 50 | 0 |
| Mono | Off / On | Off |
| Bass Mono | Off / On | Off |
| Bass Freq | 50 to 500 Hz | 120 Hz |
| Invert L | Off / On | Off |
| Invert R | Off / On | Off |

### Stereo Widener

Kind: `stereo_widener`

| Control | Range | Default |
|---|---|---|
| Width | 0 to 200 % | 140 % |
| Delay | 0 to 30 ms | 0 ms |
| Bass Mono | 20 to 500 Hz | 120 Hz |
| Output | -24 to 12 dB | 0 dB |

### Surround Panner

Kind: `surround_panner`

| Control | Range | Default |
|---|---|---|
| Left / Right | -100 to 100 % | 0 % |
| Back / Front | -100 to 100 % | 100 % |
| Spread | 0 to 100 % | 50 % |
| LFE | -70 to 0 dB | -70 dB |

### Tuner

Kind: `tuner`

| Control | Range | Default |
|---|---|---|
| Reference | 415 to 466 Hz | 440 Hz |
| Mute Output | Off / On | Off |

