# Device Reference

Every device in AbleCraft with its controls: their range and their default. Written from the devices themselves, so it always matches the program. Hosted VST3 and CLAP plug-ins bring their own controls and are not listed.

24 instruments, 55 audio effects, 17 MIDI effects, 5 modulators.

## Instruments

### Clap Synth

Kind: `clap_synth`

A synthesized hand clap: Spread sets how far apart the claps of the burst are, Tune and Decay its colour and length, Drive adds grit.

| Control | Range | Default |
|---|---|---|
| Tune | 600 to 3000 Hz | 1200 Hz |
| Decay | 10 to 4000 ms | 300 ms |
| Spread | 0 to 100 % | 50 % |
| Drive | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### Cycle Blend

Kind: `cycle_blend`

Builds a sound from single-cycle waves taken from a sample: Cycles From picks the source, Blend moves between the cycles, and the pitch, amp and attack controls shape how each note plays.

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

A synthesized cymbal: Tune and Tone set how bright and metallic it is, Decay how long it washes on, Drive adds grit.

| Control | Range | Default |
|---|---|---|
| Tune | 2000 to 12000 Hz | 5000 Hz |
| Decay | 10 to 4000 ms | 1800 ms |
| Tone | 0 to 100 % | 50 % |
| Drive | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### Drum Sampler Kit

Kind: `drum_kit`

A drum kit of sampled hits, one per pad. Volume, Transpose and Vel Sens set the whole kit; Hat Choke lets a closed hat cut an open one off; the eight Macros turn several settings at once.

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

A whole drum kit made from synthesis, no samples: kick, snare, hats, toms and cymbal each have their own tune and decay. Play it from the drum pads (36 kick, 38 snare, 42 closed hat, 46 open hat).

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

A two-engine synth: each engine (A and B) picks its own sound source and shape, then both share a filter, an amp envelope, a modulation envelope and an LFO. Three Mod slots route any source to any target for movement.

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

An electric piano: Tine and Hardness set how bell-like and percussive the tone is, Decay and Release how long notes ring, and Tremolo moves the volume up and down at Tremolo Rate.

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

Plays a hardware or other external instrument: sends this track's MIDI out on MIDI To and Channel, and brings its sound back in from Audio From. Hardware Latency lines the returning audio up in time.

| Control | Range | Default |
|---|---|---|
| MIDI To | Port 1, Port 2, Port 3, Port 4, Port 5, Port 6, Port 7, Port 8 | Port 1 |
| Channel | 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 | 1 |
| Audio From | 1/2, 1, 2 | 1/2 |
| Gain | -24 to 24 dB | 0 dB |
| Hardware Latency | 0 to 100 ms | 0 ms |

### FM Synth

Kind: `fm_synth`

Frequency modulation: one oscillator changes the pitch of another very fast, which makes bells, electric pianos, metallic and glassy tones. Mod Ratio sets the colour, Mod Amount and Mod Decay how bright and how long; Vel > Mod brightens harder notes.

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

Granular synthesis from a sample: it plays many tiny overlapping grains. Position picks where in the sample, Spray scatters it, Grain Size and Density shape the cloud, Scan moves through the sample over time. Freeze holds one spot; good for pads and textures.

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
| Sample Start | 0 to 100 % | 0 % |
| Sample End | 0 to 100 % | 100 % |

### Grain Player

Kind: `grain_player`

Plays a sample as a stream of small grains, so pitch and time come apart: Position and Scan move through the sample, Grain Size, Density and Spray change the texture, and the filter and envelope shape each note.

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
| Sample Start | 0 to 100 % | 0 % |
| Sample End | 0 to 100 % | 100 % |

### Grain Stream

Kind: `grain_stream`

Grains at a steady rate (Grain, in Hz) that can follow the key, so higher notes make faster grains. File Pos picks where in the sample, moved by the key and the LFO; Scan travels on from there (Time, Curve, Distance, with key and velocity); Spray scatters grains ahead, behind or both ways. The window can be tilted, flattened and sharpened, and AM roughens each grain (Flux makes it random). Hold keeps a chord sounding.

| Control | Range | Default |
|---|---|---|
| Grain | 1 to 200 Hz | 20 Hz |
| Grain Key | 0 to 100 % | 100 % |
| Grain Random | 0 to 100 % | 0 % |
| Grain LFO | 0 to 100 % | 0 % |
| Spread | 0 to 100 % | 0 % |
| File Pos | 0 to 100 % | 0 % |
| Pos Key | -100 to 100 % | 0 % |
| Pos LFO | 0 to 100 % | 0 % |
| Spray | 0 to 2000 ms | 0 ms |
| Spray Way | Both Ways, Ahead, Behind | Both Ways |
| Slope | 0.25 to 4 | 1 |
| LFO Cycle | 0.05 to 60 s | 10 s |
| LFO Shape | Sine, Triangle, Saw Up, Saw Down, Square, Random | Sine |
| LFO Restart | Off / On | Off |
| LFO Key | 0 to 100 % | 0 % |
| Scan | -200 to 200 % | 0 % |
| Scan Curve | 0.25 to 4 | 1 |
| Scan Key | 0 to 100 % | 0 % |
| Scan Vel | -100 to 100 % | 0 % |
| Scan Distance | 1 to 100 % | 100 % |
| Window | Standard, Smooth, Pulse, Triangle | Standard |
| Window Shape | 0 to 100 % | 0 % |
| Tilt | -100 to 100 % | 0 % |
| Spike | 0 to 100 % | 0 % |
| AM Amount | 0 to 100 % | 0 % |
| Flux | Off / On | Off |
| Residual | 0 to 100 % | 0 % |
| Transpose | -48 to 48 st | 0 st |
| Root Key | 0 to 127 | 60 |
| Attack | 1 to 5000 ms | 10 ms |
| Release | 1 to 10000 ms | 400 ms |
| Vel > Vol | 0 to 100 % | 0 % |
| Voices | 1, 2, 4, 8, 16 | 8 |
| Hold | Off / On | Off |
| Volume | -36 to 6 dB | -6 dB |
| Sample Start | 0 to 100 % | 0 % |
| Sample End | 0 to 100 % | 100 % |
| Grain Length | 25 to 400 % | 200 % |

### Grain Studio

Kind: `grain_studio`

A granular instrument with three ways to play: Classic (steady overlapping grains), Loop (grains read on through a loop Grain Size long) and Cloud (grains of varying size, scattered). Position, Scan, Grain Size, Shape and Variation shape the grains; Transpose and Spread their pitch; two envelopes, an LFO and a filter shape the sound. Click a control's name to pick it, then set how much the key, velocity, the note's own bend, slide and pressure, Envelope 2, the LFO or a random value move it, in the row above the knobs.

| Control | Range | Default |
|---|---|---|
| Mode | Classic, Loop, Cloud | Classic |
| Position | 0 to 100 % | 50 % |
| Scan | -4 to 4 | 0 |
| Grain Size | 5 to 1000 ms | 250 ms |
| Shape | 0 to 100 | 50 |
| Variation | 0 to 100 % | 0 % |
| Transpose | -48 to 48 st | 0 st |
| Spread | 0 to 24 st | 0 st |
| LFO Freq | 0.01 to 40 Hz | 0.5 Hz |
| LFO Amt | 0 to 100 % | 100 % |
| Flt Freq | 20 to 20000 Hz | 20000 Hz |
| Volume | -36 to 6 dB | -12 dB |
| Voices | 1, 2, 4, 8, 16 | 8 |
| Mono | Off / On | Off |
| Glide | 0.1 to 2000 ms | 1 ms |
| Hold | Off / On | Off |
| Attack | 1 to 10000 ms | 10 ms |
| Decay | 1 to 20000 ms | 1000 ms |
| Sustain | 0 to 100 % | 100 % |
| Release | 1 to 20000 ms | 600 ms |
| Env2 Attack | 1 to 10000 ms | 2500 ms |
| Env2 Decay | 1 to 20000 ms | 1000 ms |
| Env2 Sustain | 0 to 100 % | 100 % |
| Env2 Release | 1 to 20000 ms | 4500 ms |
| LFO Shape | Sine, Triangle, Saw Up, Saw Down, Square, Random | Sine |
| LFO Sync | Off / On | Off |
| LFO Rate | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/4 |
| LFO Restart | Off / On | Off |
| Filter | Off / On | On |
| Filter Type | LP 12, LP 24, HP 12, BP 12 | LP 12 |
| Res | 0 to 100 % | 10 % |
| Root Key | 0 to 127 | 60 |
| Sample Start | 0 to 100 % | 0 % |
| Sample End | 0 to 100 % | 100 % |
| Position < Key | -100 to 100 % | 0 % |
| Position < Vel | -100 to 100 % | 0 % |
| Position < Note PB | -100 to 100 % | 0 % |
| Position < Slide | -100 to 100 % | 0 % |
| Position < Press | -100 to 100 % | 0 % |
| Position < Env2 | -100 to 100 % | 0 % |
| Position < LFO | -100 to 100 % | 0 % |
| Position < Rand | -100 to 100 % | 0 % |
| Scan < Key | -100 to 100 % | 0 % |
| Scan < Vel | -100 to 100 % | 0 % |
| Scan < Note PB | -100 to 100 % | 0 % |
| Scan < Slide | -100 to 100 % | 0 % |
| Scan < Press | -100 to 100 % | 0 % |
| Scan < Env2 | -100 to 100 % | 0 % |
| Scan < LFO | -100 to 100 % | 0 % |
| Scan < Rand | -100 to 100 % | 0 % |
| Grain Size < Key | -100 to 100 % | 0 % |
| Grain Size < Vel | -100 to 100 % | 0 % |
| Grain Size < Note PB | -100 to 100 % | 0 % |
| Grain Size < Slide | -100 to 100 % | 0 % |
| Grain Size < Press | -100 to 100 % | 0 % |
| Grain Size < Env2 | -100 to 100 % | 0 % |
| Grain Size < LFO | -100 to 100 % | 0 % |
| Grain Size < Rand | -100 to 100 % | 0 % |
| Shape < Key | -100 to 100 % | 0 % |
| Shape < Vel | -100 to 100 % | 0 % |
| Shape < Note PB | -100 to 100 % | 0 % |
| Shape < Slide | -100 to 100 % | 0 % |
| Shape < Press | -100 to 100 % | 0 % |
| Shape < Env2 | -100 to 100 % | 0 % |
| Shape < LFO | -100 to 100 % | 0 % |
| Shape < Rand | -100 to 100 % | 0 % |
| Variation < Key | -100 to 100 % | 0 % |
| Variation < Vel | -100 to 100 % | 0 % |
| Variation < Note PB | -100 to 100 % | 0 % |
| Variation < Slide | -100 to 100 % | 0 % |
| Variation < Press | -100 to 100 % | 0 % |
| Variation < Env2 | -100 to 100 % | 0 % |
| Variation < LFO | -100 to 100 % | 0 % |
| Variation < Rand | -100 to 100 % | 0 % |
| Transpose < Key | -100 to 100 % | 0 % |
| Transpose < Vel | -100 to 100 % | 0 % |
| Transpose < Note PB | -100 to 100 % | 0 % |
| Transpose < Slide | -100 to 100 % | 0 % |
| Transpose < Press | -100 to 100 % | 0 % |
| Transpose < Env2 | -100 to 100 % | 0 % |
| Transpose < LFO | -100 to 100 % | 0 % |
| Transpose < Rand | -100 to 100 % | 0 % |
| Spread < Key | -100 to 100 % | 0 % |
| Spread < Vel | -100 to 100 % | 0 % |
| Spread < Note PB | -100 to 100 % | 0 % |
| Spread < Slide | -100 to 100 % | 0 % |
| Spread < Press | -100 to 100 % | 0 % |
| Spread < Env2 | -100 to 100 % | 0 % |
| Spread < LFO | -100 to 100 % | 0 % |
| Spread < Rand | -100 to 100 % | 0 % |
| LFO Freq < Key | -100 to 100 % | 0 % |
| LFO Freq < Vel | -100 to 100 % | 0 % |
| LFO Freq < Note PB | -100 to 100 % | 0 % |
| LFO Freq < Slide | -100 to 100 % | 0 % |
| LFO Freq < Press | -100 to 100 % | 0 % |
| LFO Freq < Env2 | -100 to 100 % | 0 % |
| LFO Freq < LFO | -100 to 100 % | 0 % |
| LFO Freq < Rand | -100 to 100 % | 0 % |
| LFO Amt < Key | -100 to 100 % | 0 % |
| LFO Amt < Vel | -100 to 100 % | 0 % |
| LFO Amt < Note PB | -100 to 100 % | 0 % |
| LFO Amt < Slide | -100 to 100 % | 0 % |
| LFO Amt < Press | -100 to 100 % | 0 % |
| LFO Amt < Env2 | -100 to 100 % | 0 % |
| LFO Amt < LFO | -100 to 100 % | 0 % |
| LFO Amt < Rand | -100 to 100 % | 0 % |
| Flt Freq < Key | -100 to 100 % | 0 % |
| Flt Freq < Vel | -100 to 100 % | 0 % |
| Flt Freq < Note PB | -100 to 100 % | 0 % |
| Flt Freq < Slide | -100 to 100 % | 0 % |
| Flt Freq < Press | -100 to 100 % | 0 % |
| Flt Freq < Env2 | -100 to 100 % | 0 % |
| Flt Freq < LFO | -100 to 100 % | 0 % |
| Flt Freq < Rand | -100 to 100 % | 0 % |
| Volume < Key | -100 to 100 % | 0 % |
| Volume < Vel | -100 to 100 % | 0 % |
| Volume < Note PB | -100 to 100 % | 0 % |
| Volume < Slide | -100 to 100 % | 0 % |
| Volume < Press | -100 to 100 % | 0 % |
| Volume < Env2 | -100 to 100 % | 0 % |
| Volume < LFO | -100 to 100 % | 0 % |
| Volume < Rand | -100 to 100 % | 0 % |

### Hi-Hat Synth

Kind: `hat_synth`

A synthesized hi-hat: Tune and Tone set how bright and metallic it is, Decay makes it closed (short) or open (long), Drive adds grit.

| Control | Range | Default |
|---|---|---|
| Tune | 3000 to 14000 Hz | 8000 Hz |
| Decay | 10 to 4000 ms | 90 ms |
| Tone | 0 to 100 % | 50 % |
| Drive | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### Kick Synth

Kind: `kick_synth`

A synthesized kick drum: Tune sets the pitch, Pitch Env the drop at the start that gives the punch, Decay its length, and Drive adds grit.

| Control | Range | Default |
|---|---|---|
| Tune | 30 to 150 Hz | 52 Hz |
| Decay | 10 to 4000 ms | 450 ms |
| Pitch Env | 0 to 100 % | 60 % |
| Drive | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### Mallet Physics

Kind: `mallet_synth`

A physical model of struck bars: Material moves between wood, glass and metal, Mallet Hardness sets how sharp the hit is, Brightness and Decay how it rings. For marimbas, vibes, bells and plucks.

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

Plays a set of samples mapped across the keys and velocities (such as an SFZ or SF2 instrument), so each note uses the recording closest to it. Transpose and the envelope shape the whole instrument.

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

Plays one drum hit: trim it with Start and Length, tune it with Transpose and Pitch Env, give it an Effect (such as a filter sweep or noise), shape it with Attack and Decay, and set how much velocity changes the volume.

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

Plays one sample across the keyboard, re-pitched from its Root Note. Set the key and velocity range it answers to, the start, end and loop points, and an envelope (Attack, Decay, Sustain, Release). Play Mode chooses one-shot or held notes.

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

A synthesized snare: Tune sets the drum's body, Snap the rattle of the wires, Decay its length, and Drive adds grit.

| Control | Range | Default |
|---|---|---|
| Tune | 100 to 500 Hz | 190 Hz |
| Decay | 10 to 4000 ms | 220 ms |
| Snap | 0 to 100 % | 60 % |
| Drive | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### String Physics

Kind: `string_synth`

A physical model of a plucked string: Pluck Position and Brightness shape the attack, Body adds the resonance of an instrument body, Damping and Decay set how quickly it dies away. For guitars, harps and plucks.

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

A classic analog-style synth: two oscillators (with Osc Mix, pitch and detune for the second) run through a resonant low-pass filter. The filter and the volume each have their own envelope; Glide slides between notes. Good for basses, leads and pads.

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

A synthesized tom: Tune sets the pitch, Pitch Env the drop at the start, Decay its length, and Drive adds grit.

| Control | Range | Default |
|---|---|---|
| Tune | 60 to 400 Hz | 130 Hz |
| Decay | 10 to 4000 ms | 400 ms |
| Pitch Env | 0 to 100 % | 40 % |
| Drive | 0 to 100 % | 0 % |
| Level | -36 to 6 dB | -6 dB |

### Wavetable Synth

Kind: `wavetable_synth`

Plays through a table of waveforms: Position picks where in the table it reads, and Env > Position sweeps it with each note for evolving tones. Unison Detune thickens it; the filter and envelope shape the result.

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

Turns held chords into patterns of single notes: Style sets the order (up, down, up and down, random...), Rate the speed, Gate the note length, Steps and Distance repeat the pattern higher up, and Swing makes it lilt.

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

Repeats each note like a bouncing ball: the gaps get shorter (Shrink) and the notes quieter (Velocity Decay); Bounces sets how many, Pitch Step moves each bounce up or down.

| Control | Range | Default |
|---|---|---|
| First Gap | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/4 |
| Bounces | 1 to 24 | 8 |
| Shrink | 50 to 95 % | 75 % |
| Velocity Decay | 0 to 50 % | 12 % |
| Pitch Step | -12 to 12 st | 0 st |

### CC Control

Kind: `midi_cc`

Sends fixed controller values to the instrument: Mod Wheel, Pitch Bend, Pressure and two controllers of your choice (CC A and B). Map them or automate them to move the instrument's sound.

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

Adds up to six notes to each played note, at set intervals (Shift 1 to 6), so one key plays a whole chord. Chord Type picks a ready-made chord; Velocity sets how loud the added notes are.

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

Makes programmed notes feel played: moves each note slightly in time (Timing) and loudness (Velocity), at random.

| Control | Range | Default |
|---|---|---|
| Timing | 0 to 60 ms | 12 ms |
| Velocity | 0 to 40 | 10 |

### Latch

Kind: `midi_latch`

Keeps notes playing after you let go of the keys, until you play new ones (or the same key again, depending on Mode).

| Control | Range | Default |
|---|---|---|
| Mode | Until Next Chord, Toggle | Until Next Chord |

### MIDI Echo

Kind: `midi_echo`

Repeats each note after a delay, getting quieter each time: Time (synced or in ms), Feedback and Repeats set the echoes, Pitch Step moves each echo up or down.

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

Shows the MIDI notes and controllers passing through, to check what reaches the instrument. Hold keeps the last ones on screen. It changes nothing.

| Control | Range | Default |
|---|---|---|
| Hold | Off / On | Off |

### MPE Control

Kind: `midi_mpe`

Shapes per-note expression (MPE): how much each note's pitch bend, slide and pressure reach the instrument, with curves for slide and pressure.

| Control | Range | Default |
|---|---|---|
| Bend | 0 to 200 % | 100 % |
| Slide | 0 to 200 % | 100 % |
| Slide Curve | -100 to 100 % | 0 % |
| Pressure | 0 to 200 % | 100 % |
| Pressure Curve | -100 to 100 % | 0 % |

### Note Chance

Kind: `midi_chance`

Lets each note play only some of the time (Chance), for patterns that change on every pass. Notes louder than Always Above always play.

| Control | Range | Default |
|---|---|---|
| Chance | 0 to 100 % | 75 % |
| Always Above | 1 to 128 | 128 |

### Note Duration

Kind: `midi_length`

Changes how long notes are: a fixed Length, or synced to the beat (Sync Length). Trigger can start the note when the key is let go instead.

| Control | Range | Default |
|---|---|---|
| Sync | Off / On | Off |
| Sync Length | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/8 |
| Length | 10 to 4000 ms | 250 ms |
| Trigger | Key Down, Key Up | Key Down |

### Note Repeat

Kind: `midi_repeat`

Repeats held notes at a steady Rate (like a drum machine's roll), with Gate setting the note length and Velocity Decay making the repeats fade.

| Control | Range | Default |
|---|---|---|
| Rate | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/16 |
| Gate | 5 to 100 % | 50 % |
| Velocity Decay | 0 to 50 % | 0 % |

### Pitch

Kind: `midi_pitch`

Moves every note up or down by Pitch semitones. Lowest and Highest set a range; Out of Range chooses what happens to notes outside it.

| Control | Range | Default |
|---|---|---|
| Pitch | -48 to 48 st | 0 st |
| Lowest | 0 to 127 | 0 |
| Highest | 0 to 127 | 127 |
| Out of Range | Let Through, Drop, Fold In | Let Through |

### Pitch Randomizer

Kind: `midi_random`

Moves some notes to random pitches: Chance sets how often, Choices and Step how far, Mode and Direction which way.

| Control | Range | Default |
|---|---|---|
| Chance | 0 to 100 % | 50 % |
| Choices | 1 to 24 | 4 |
| Step | 1 to 12 st | 1 st |
| Mode | Random, Alternate | Random |
| Direction | Up, Down, Both | Up |

### Scale

Kind: `midi_scale`

Pulls every note onto a scale, so nothing is out of key: the Set's key or its own (Root and Scale), with Transpose and a choice of snapping up or down.

| Control | Range | Default |
|---|---|---|
| Transpose | -24 to 24 st | 0 st |
| Own Scale | Off / On | Off |
| Root | C, C#, D, D#, E, F, F#, G, G#, A, A#, B | C |
| Scale | Major, Minor, Dorian, Phrygian, Lydian, Mixolydian, Harmonic Minor, Minor Blues, Major Pentatonic, Minor Pentatonic, Locrian, Whole Tone, Half-whole Dim., Whole-half Dim., Harmonic Major, Dorian #4, Phrygian Dominant, Melodic Minor, Lydian Augmented, Lydian Dominant, Super Locrian, 8-Tone Spanish, Bhairav, Hungarian Minor, Hirajoshi, In-Sen, Iwato, Kumoi, Pelog Selisir, Pelog Tembung, Chromatic | Major |
| Snap | Nearest, Up, Down | Nearest |

### Strum

Kind: `midi_strum`

Plays the notes of a chord one after another instead of all at once, like strumming a guitar: Spread sets the time between them, Direction up or down, Velocity Tilt makes one end louder.

| Control | Range | Default |
|---|---|---|
| Spread | 0 to 250 ms | 40 ms |
| Direction | Up, Down, Alternate | Up |
| Velocity Tilt | -50 to 50 % | 0 % |

### Velocity

Kind: `midi_velocity`

Changes how loud notes are: squeezes the incoming range (In Low/High) into a new one (Out Low/High) with a Curve, adds Random variation, or sets one Fixed loudness.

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

Follows the loudness of the track's sound and turns it into movement for another control (map it with Map): Rise and Fall set how quickly it reacts, Gain and Depth how much it moves.

| Control | Range | Default |
|---|---|---|
| Gain | 0 to 24 dB | 6 dB |
| Rise | 1 to 1000 ms | 20 ms |
| Fall | 5 to 3000 ms | 200 ms |
| Depth | -100 to 100 % | 50 % |

### Envelope MIDI

Kind: `mod_envmidi`

An envelope started by each played note (Attack, Decay, Sustain, Release) that moves another control you map it to; Velocity makes harder notes move it more.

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

Moves another control from an expression source (mod wheel, pressure, velocity, slide...): Input picks the source, Min and Max the range, Smooth softens jumps.

| Control | Range | Default |
|---|---|---|
| Input | Velocity, Mod Wheel, Pitch Bend, Pressure, Key, Random | Velocity |
| Min | 0 to 100 % | 0 % |
| Max | 0 to 100 % | 100 % |
| Smooth | 1 to 2000 ms | 20 ms |
| Depth | -100 to 100 % | 50 % |

### LFO

Kind: `mod_lfo`

A slow wave that moves another control up and down over and over (map it with Map): Rate or Sync Rate sets the speed, Shape the wave (sine, triangle, saws, square, random, smooth random, noise), Depth how far, Phase where it starts; Width bends where in the cycle the wave turns (drag the wave sideways, or up and down for Depth), Jitter adds wandering noise, Smooth glides it, Offset moves it up or down and Steps cuts it into levels. It holds still while the song is stopped, unless Run When Stopped is on. The control it moves shows the movement on its knob.

| Control | Range | Default |
|---|---|---|
| Rate | 0.02 to 20 Hz | 1 Hz |
| Sync | Off / On | On |
| Sync Rate | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/4 |
| Shape | Sine, Triangle, Saw Up, Saw Down, Square, Random, Smooth Random, Noise | Sine |
| Depth | 0 to 100 % | 50 % |
| Phase | 0 to 360 | 0 |
| Run When Stopped | Off / On | Off |
| Width | 1 to 99 % | 50 % |
| Jitter | 0 to 100 % | 0 % |
| Smooth | 0 to 100 % | 0 % |
| Offset | -100 to 100 % | 0 % |
| Steps | 0 to 16 | 0 |

### Shaper MIDI

Kind: `mod_shaper`

Draws its own movement shape and plays it on each note or in a loop, moving another control you map it to: Shape, Rate, Trigger and Depth.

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

Chops the delayed sound into small grains and can re-pitch and scatter them: Delay Time, Spray, Pitch and Random Pitch, with Feedback for shimmering, glitchy or ghostly echoes.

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

Records what plays through it and loops it, then lets you add layers on top (overdub): State records, plays, overdubs or stops; Speed and Reverse change playback; Feedback lets old layers fade.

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

A short delay with a moving delay time, for chorus, flanging, vibrato and slap-back: Time and Feedback set the delay, Mod Rate and Mod Depth the movement, LPF darkens it.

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

Delays different frequencies by different amounts and can freeze the sound: Delay Time, Feedback, Tilt (highs or lows later) and Spray for smeared, otherworldly echoes.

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

Grabs a slice of the sound and repeats it in rhythm, for stutters and fills: Interval and Offset set when it grabs, Grid the slice length, Chance how often, Pitch and Decay how the repeats change.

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

A stereo echo in time with the song: Time L and R set the repeats (in beats, or in ms with Sync off), Feedback how many, Ping Pong bounces them left and right, the filters darken or thin them, Wobble adds tape movement, Freeze holds the echoes.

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

Delays the left and right side by a few milliseconds, to line up tracks recorded with several microphones or to widen a sound.

| Control | Range | Default |
|---|---|---|
| Left Delay | 0 to 100 ms | 0 ms |
| Right Delay | 0 to 100 ms | 0 ms |
| Link | Off / On | On |

### Triple Filter Delay

Kind: `filter_delay`

Three delays side by side - left, both, right - each with its own band-pass filter, time (synced or free), feedback, pan and volume. For rhythmic, filtered echoes that move across the stereo field.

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

A guitar amplifier: Amp Type picks the amp's character, Gain how hard it is driven, then Bass, Middle, Treble and Presence shape the tone. Follow it with Speaker Cabinet.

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

Lo-fi grit: lowers the Bit Depth and Sample Rate for crunchy, aliased digital sounds, with optional Noise.

| Control | Range | Default |
|---|---|---|
| Bit Depth | 1 to 24 | 8 |
| Sample Rate | 500 to 48000 Hz | 11025 Hz |
| Noise | 0 to 100 % | 0 % |
| Mix | 0 to 100 % | 100 % |

### Erode

Kind: `erode`

Roughens the sound with noise or a sine wave at a chosen Frequency (Width sets how narrow): from subtle air to harsh digital decay.

| Control | Range | Default |
|---|---|---|
| Mode | Noise, Wide Noise, Sine | Sine |
| Frequency | 100 to 18000 Hz | 1000 Hz |
| Width | 0.1 to 10 | 0.3 |
| Amount | 0 to 100 % | 0 % |

### Multi Drive

Kind: `multi_drive`

Two distortion stages, each with its own shape, drive and filter, in series or parallel (Routing), with an optional feedback loop for aggressive, evolving drive.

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

A guitar-pedal style overdrive: a band-pass filter (Filter Freq, Bandwidth) picks what gets driven, Drive sets how much, Tone and Dynamics shape the result.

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

A guitar pedal: Type picks overdrive, distortion or fuzz, Gain how much; a three-band tone section (Bass, Mid, Treble) and Sub for extra low end.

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

Warms up or distorts the sound by rounding off its peaks: Drive sets how hard, Curve the character (soft to hard), Asymmetry adds even harmonics, Tone brightens or darkens.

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

The sound of a guitar speaker cabinet and microphone: pick the Speaker, where the Microphone sits and its type. Put it after Amp Sim or a distortion.

| Control | Range | Default |
|---|---|---|
| Speaker | 1x12, 2x12, 4x12, 4x10, 4x10 Bass | 1x12 |
| Microphone | Near On-Axis, Near Off-Axis, Far | Near On-Axis |
| Mic Type | Dynamic, Condenser | Condenser |
| Mono Output | Off / On | On |
| Dry/Wet | 0 to 100 % | 100 % |

### Tube Drive

Kind: `tube_drive`

Valve-style warmth and distortion: Drive and Bias set the character, Envelope lets the distortion follow the playing (Attack, Release), Tone shapes the top end.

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

The sound of a record: tracing and pinch distortion like a worn groove, plus crackle (Density and Volume).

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

Shapes the attack and sustain of the lows, mids and highs separately: make the kick punchier without the cymbals, or the room tail shorter only in the highs.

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

A mix-bus compressor that glues a group of tracks or the whole mix together: Threshold, Ratio, Attack and Release, Makeup, and Soft Clip to round off peaks.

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

Evens out loudness: when the sound goes over Threshold it is turned down by Ratio, quickly (Attack) and back up (Release). Makeup brings the level back. Limit stops peaks; the sidechain filter (SC HPF) keeps the bass from pumping it.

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

Everything drums often need in one place: compression (Comp), drive and Crunch, Damp for harsh highs, Transients for punch, and Boom - a tuned low resonance under the kick.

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
| Drive Type | Soft, Medium, Hard | Soft |

### Expander/Gate

Kind: `expander_gate`

Turns quiet sound down further, or off: below Threshold it lowers the sound by Ratio (as far as Range), to remove hiss, bleed or ringing between hits. Hold keeps it open briefly.

| Control | Range | Default |
|---|---|---|
| Threshold | -80 to 0 dB | -40 dB |
| Ratio | 1 to 100:1 | 100:1 |
| Range | 0 to 80 dB | 80 dB |
| Attack | 0.01 to 100 ms | 0.5 ms |
| Hold | 0 to 2000 ms | 50 ms |
| Release | 1 to 3000 ms | 100 ms |

### Maximizer

Kind: `maximizer`

Makes the track or mix louder without going over Ceiling: Threshold pushes the level up, Release sets how quickly it recovers.

| Control | Range | Default |
|---|---|---|
| Threshold | -30 to 0 dB | 0 dB |
| Ceiling | -30 to 0 dB | -0.3 dB |
| Release | 1 to 1000 ms | 50 ms |

### Pump

Kind: `pump`

Makes the sound duck and swell in time with the song, like sidechain compression from a kick: Rate sets how often, Depth how deep, Curve and Release the shape.

| Control | Range | Default |
|---|---|---|
| Rate | 1/32, 1/16T, 1/16, 1/8T, 1/16D, 1/8, 1/4T, 1/8D, 1/4, 1/4D, 1/2, 1 Bar, 2 Bars | 1/4 |
| Depth | 0 to 100 % | 80 % |
| Release | 5 to 100 % | 60 % |
| Curve | -100 to 100 % | 30 % |

### Saturating Limiter

Kind: `color_limiter`

A limiter that saturates instead of just turning down, for loud, warm masters: Gain into it, Ceiling for the top, Saturation and Color for the character.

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

Compresses or expands the lows, mids and highs separately (split at the two Crossovers), each with its own threshold, ratio and gain - to tame one part of the sound without the rest.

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

Shapes how sounds start and ring: Attack makes the start of each hit stronger or softer, Sustain the ringing after it. No threshold to set.

| Control | Range | Default |
|---|---|---|
| Attack | -100 to 100 % | 0 % |
| Sustain | -100 to 100 % | 0 % |
| Output | -24 to 12 dB | 0 dB |
| Dry/Wet | 0 to 100 % | 100 % |

## Audio Effects: EQ and Filters

### Auto Filter

Kind: `auto_filter`

A filter that can move by itself: pick the Filter Type and set Frequency and Resonance, then let an envelope (following the loudness) or an LFO (Rate, Shape, synced or free) sweep it. Drive and Circuit add colour.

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

A seven-band studio EQ: high-pass and low-pass filters (with their slopes) at the ends, and five bands (LF, LMF, MF, HMF, HF) between, each with its frequency, gain and Q (how narrow). Input and Output set the level.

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

A DJ-style three-band EQ: Gain Low, Mid and High turn each band up or down (all the way down removes it), with the split points at Freq Low and Freq High.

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

A simple tone control: Low Cut removes rumble, Low, Mid (at Mid Freq) and High lift or cut those parts of the sound.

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

Moves the sound between left and right speakers over and over (or turns it up and down, for tremolo): Rate sets the speed (in BPM, or linked to the tempo), Width how far, Waveform the shape. It moves only while sound plays through it.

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

A wah filter that opens as you play louder: Frequency and Range set where it sweeps, Sensitivity how much the playing moves it, Resonance how vocal it sounds.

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

Thickens and widens the sound with slightly delayed, moving copies of it: Rate and Amount set the movement, Delay and Feedback the character, Mode picks chorus, ensemble or vibrato, Width the stereo spread.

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

A sweeping, jet-plane whoosh from a very short moving delay mixed with the dry sound: Rate and Depth set the sweep, Feedback makes it more metallic.

| Control | Range | Default |
|---|---|---|
| Rate | 0.02 to 5 Hz | 0.25 Hz |
| Depth | 0 to 100 % | 70 % |
| Delay | 0.1 to 10 ms | 2 ms |
| Feedback | -95 to 95 % | 50 % |
| Mix | 0 to 100 % | 50 % |

### Frequency Shifter

Kind: `freq_shifter`

Shifts every frequency by the same number of Hz (not a musical interval), for metallic, bell-like or detuned sounds; small amounts give a slow phasing.

| Control | Range | Default |
|---|---|---|
| Shift | -1000 to 1000 Hz | 100 Hz |
| Fine | -10 to 10 Hz | 0 Hz |
| Wide | Off / On | Off |
| Dry/Wet | 0 to 100 % | 100 % |

### Phaser

Kind: `phaser`

A swirling sweep through moving notches in the sound: Rate and Depth set the movement, Stages how many notches, Feedback and Center the character.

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

Plays the sound through the body of an instrument (Type: a guitar, a violin, a box...), tuned with Tune, ringing for Decay, for woody or hollow colour.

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

Makes the sound ring at a Pitch and its Harmonics, turning drums and noise into tuned, singing tones. Stretch and Brightness shape the overtones.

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

Makes one sound talk with the shape of another: the track's sound (usually a voice) shapes the Carrier (a synth noise or tone). Low and High Band set the range, Formant shifts the voice.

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

Pulls sung or played notes onto a key and scale: Retune Speed sets how fast (slow is natural, instant is the robotic effect), Amount how strongly, Shift moves everything.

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

Moves the sound up or down by Semitones (and Fine cents) without changing its speed. Mix blends it with the original for harmonies.

| Control | Range | Default |
|---|---|---|
| Semitones | -24 to 24 st | 0 st |
| Fine | -100 to 100 ct | 0 ct |
| Mix | 0 to 100 % | 100 % |

## Audio Effects: Reverb

### Convolution Reverb

Kind: `convolution`

Reverb from a recording of a real space (an impulse response): drop or load one, or use the room it makes from Decay. Predelay sets the gap, Low Cut and High Cut shape the tail.

| Control | Range | Default |
|---|---|---|
| Decay | 0.2 to 8 s | 2 s |
| Predelay | 0 to 200 ms | 10 ms |
| Low Cut | 20 to 1000 Hz | 80 Hz |
| High Cut | 1000 to 20000 Hz | 9000 Hz |
| Dry/Wet | 0 to 100 % | 30 % |

### Dual Reverb

Kind: `dual_reverb`

A lush reverb with several algorithms: Size and Decay, Damping for a darker tail, Shimmer adds a rising octave, Modulation a gentle movement, Freeze holds the tail forever.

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

Puts the sound in a room: Size and Decay set how big and how long, Pre-Delay the gap before the reverb, HF Damping darkens the tail, Width spreads it, Low Cut keeps the lows clear.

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

Smears the sound across time in a chosen frequency range (Low Freq to High Freq), for washes and halos; Residual keeps the rest of the sound.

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

Sends the track's sound out to a hardware effect (Audio To) and brings it back in (Audio From), with Gain, Dry/Wet and Hardware Latency to line it up in time.

| Control | Range | Default |
|---|---|---|
| Audio To | 1/2, 3/4, 5/6, 7/8 | 3/4 |
| Audio From | 1/2, 1, 2 | 1/2 |
| Gain | -24 to 24 dB | 0 dB |
| Dry/Wet | 0 to 100 % | 100 % |
| Hardware Latency | 0 to 100 ms | 0 ms |

### Rack

Kind: `rack`

Holds several chains of devices side by side and mixes them; eight Macros each turn several controls at once, and Chain Selector switches between chains.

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

Five tuned resonators that ring at a note and the pitches above it, turning any sound into a chord-like drone: Note I sets the root, Pitch II to V the others, Decay how long.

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

Shows the frequencies in the sound as it plays, from low on the left to high on the right. It changes nothing.

| Control | Range | Default |
|---|---|---|
| Range | -120 to -30 dB | -84 dB |
| Average | 0 to 95 % | 60 % |

### Stereo Utility

Kind: `stereo_utility`

The basic tools for a track: Gain, stereo Width, Balance, Mono, Bass Mono (below Bass Freq) and flipping either side's polarity.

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

Widens the stereo image (Width, with a short Delay for more), while Bass Mono keeps the low end in the middle so it stays solid.

| Control | Range | Default |
|---|---|---|
| Width | 0 to 200 % | 140 % |
| Delay | 0 to 30 ms | 0 ms |
| Bass Mono | 20 to 500 Hz | 120 Hz |
| Output | -24 to 12 dB | 0 dB |

### Surround Panner

Kind: `surround_panner`

Places the sound around a surround speaker setup: Left / Right, Back / Front, how much it spreads, and how much goes to the subwoofer (LFE).

| Control | Range | Default |
|---|---|---|
| Left / Right | -100 to 100 % | 0 % |
| Back / Front | -100 to 100 % | 100 % |
| Spread | 0 to 100 % | 50 % |
| LFE | -70 to 0 dB | -70 dB |

### Tuner

Kind: `tuner`

Shows the pitch of what plays through it, to tune an instrument. Reference sets A4 (440 Hz); Mute Output silences the track while tuning.

| Control | Range | Default |
|---|---|---|
| Reference | 415 to 466 Hz | 440 Hz |
| Mute Output | Off / On | Off |

