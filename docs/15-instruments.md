# Instruments and Sound Design

Each of AbleCraft's instruments: what it is, how it makes its sound, which controls matter most,
and recipes to start from. Every control with its range is in the **Device Reference**; every
instrument also has presets in the browser (Instruments, inside each instrument).

General tips, true for every instrument:

- **Start from a preset** that is close, then change one control at a time and listen.
- **Velocity** brings a part to life: most instruments have a velocity control (Vel > Mod,
  Velocity Sens, Vel > Vol); play softer and harder notes rather than all at 127.
- **Leave room**: a bright pad and a bright lead fight each other; darken one (Cutoff, Filter,
  Brightness) and the mix opens up.
- **Effects finish the sound**: a little Chorus widens, Saturator adds weight, a reverb on a
  return places everything in one room.

## Subtractive Synth

Two oscillators (Osc 1, Osc 2, mixed with Osc Mix) through a resonant low-pass filter, with an
envelope for the filter and one for the volume.

- **Osc 2 Pitch** and **Osc 2 Detune** thicken: a few cents of detune for a wide lead, +12 or
  +7 semitones for organ-like or fifth stacks.
- **Cutoff** with **Filter Env** is the classic sweep: a low Cutoff, a high Filter Env and a short
  Filter Decay give a plucky "pew"; a long Filter Attack makes a pad bloom.
- **Resonance** adds a whistle at the cutoff; high Resonance with a moving cutoff is acid.
- **Glide** slides between notes - play legato for 303-style bass lines.

Recipes: *Bass* - saw + square an octave down, Cutoff low, Filter Env 40 %, Filter Decay
200 ms, Amp Sustain full. *Pad* - two saws detuned 10 cents, Amp Attack 600 ms, Release 2 s,
Cutoff halfway. *Pluck* - Amp Sustain 0, Amp Decay 300 ms, Filter Env high, Filter Decay 150 ms.

## FM Synth

Two operators: a modulator that bends the carrier's sine, giving bright, glassy and metallic
tones from very little.

- **Mod Ratio** sets the character: whole numbers (1, 2, 3) are harmonic and musical; 3.5 or
  7.1 ring like bells and metal.
- **Mod Amount** is brightness; **Mod Decay** lets the brightness fade while the note rings - the
  essence of electric pianos and bells.
- **Feedback** roughens the modulator toward a saw - for growls and brass.
- **Vel > Mod** makes harder notes brighter, like a real instrument.

Recipes: *Bell* - Mod Ratio 3.5, Mod Amount 6, Mod Decay 1.5 s, Sustain 0, Decay 3 s. *Bass* -
Mod Ratio 1, Mod Amount 3, Mod Decay 150 ms, Feedback 30 %. *Keys* - Mod Ratio 1, Mod Amount 2,
Mod Decay 600 ms, Vel > Mod 70 %.

## Duo Synth

Two sound engines side by side, each one of four kinds, through a resonant low-pass filter:

- **Shaped**: one wave that morphs with **Shape** from sine to triangle, saw and square.
- **Noise**: hiss, coloured from dark to bright by Shape - breath, wind, snare body.
- **Plucked**: a plucked string (it rings and fades by itself; Shape sets how bright).
- **Harmonic**: eight partials, from dark and flute-like to bright and reedy with Shape.

Engine A has an **Octave**; engine B a **Pitch** (semitones) and **Detune**, and each its
**Level**. **Cutoff**, **Resonance** and **Filter Env** (driven by the Mod Env) shape the tone;
**Attack** to **Release** the volume.

**Expression and the modulation slots**: three slots each route a source - **LFO**, **Mod Env**,
**Velocity**, **Slide**, **Pressure** or **Key** - to a target - **Pitch**, **Cutoff**, **Shape A**,
**Shape B**, **Engine B** or **Amp** - by an amount (negative turns it round). Out of the box Slide
opens the filter and Pressure changes engine A's shape, so a controller with slide and pressure
(or a clip's note expression: bend, slide and pressure drawn per note) plays the sound, not just
the notes. Bend moves the pitch as on every instrument.

The Duo Synth takes **per-note expression** (MPE): each note's own bend, slide and pressure -
drawn per note in a clip's MPE tab, or played on an MPE controller (each note on a channel of
its own; bend reaches 48 semitones either way) - so one held note can bend or swell while the
others stay.

Recipes: *Pluck keys* - A Plucked, B Harmonic at 35 %, Sustain 0, long Decay. *Breath pad* - A
Shaped 40 %, B Noise 25 %, slow Attack, the LFO gently on Cutoff. *Organ* - two Harmonic
engines an octave apart, Sustain full. *Expressive lead* - Shaped and square detuned, a low
Cutoff that Slide opens wide, Pressure adding a touch of vibrato through Pitch.

## Wavetable Synth

Three detuned oscillators reading a set of waves that morph from a pure sine to buzzy and vocal
shapes, through a resonant low-pass.

- **Position** picks the wave; **Env > Position** moves through them with the envelope, so the
  tone changes while the note plays.
- **Unison Detune** spreads the three oscillators - a little for warmth, a lot for supersaw
  width (the outer two lean left and right).
- **Cutoff** and **Resonance** tame or sharpen the result.

Recipes: *Evolving pad* - Position 20 %, Env > Position 60 %, Attack 1.5 s, Unison Detune 15
cents. *Wide lead* - Position 70 %, Unison Detune 30 cents, Cutoff high.

## Electric Piano

A struck tine: a sine with a short bright attack that dies away, a high bell partial, a long
decay and stereo tremolo.

- **Tine** brings up the bell partial; **Hardness** the bright attack (more with harder
  notes).
- **Tremolo** and **Tremolo Rate** pan it gently from side to side - a classic stage piano.

Recipes: *Mellow* - Tine 20 %, Hardness 30 %, no tremolo. *Bark* - Hardness 90 % and play hard,
through a Saturator or Amp Sim.

## Mallet Physics and String Physics

Physical models: the sound comes from a struck bar (Mallet) or a plucked string (String), so it
behaves like the real thing as you play.

- **Mallet**: **Material** morphs from wood (marimba, tuned partials) to metal (bell-like);
  **Mallet Hardness** and **Brightness** set the strike; **Decay** how long the bar rings.
- **String**: **Pluck Position** near the end is thin and bright, near the middle round;
  **Damping** shortens the high partials (palm mute); **Body** adds the resonance of a guitar
  body.

Recipes: *Marimba* - Material 10 %, Decay 800 ms. *Vibes* - Material 70 %, Decay 3 s, a little
Chorus. *Muted guitar* - String Damping high, Decay short. *Harp* - Pluck Position low, Body
high, long Decay.

## The drum synths

Kick, Snare, Hi-Hat, Clap, Tom and Cymbal Synth (and the Drum Synth that holds them all, one per
note). Each is a few controls on one drum.

- **Kick**: **Tune** the fundamental (tune it to the song's key), **Pitch Env** the drop that
  gives the punch, **Decay** the length (short for tight, long for 808 booms), **Drive** grit.
- **Snare**: **Snap** the noise against the tone; **Tune** the body.
- **Hi-Hat / Cymbal**: **Tone** dark to bright; **Decay** closed to open.
- **Clap**: **Spread** the gap between its bursts.
- **Tom**: **Tune** each tom a few semitones apart; a little **Pitch Env** for a "dooom".

Recipes: *808 kick* - Tune low, Decay 1.5 s, Pitch Env 30 %, Drive a little. *Tight house kick*
- Decay 300 ms, Pitch Env 60 %. *Trap hats* - Hi-Hat Decay short, Tone bright, rolls with Note
Repeat.

## Multi Sampler

Many samples in one instrument - a whole sampled piano, or a set of drum hits across the keys.
Each sample is a **zone**: the keys it plays, the velocities it answers, its root key (where it
sounds at its own pitch), tuning, level, pan and whether it loops. A note plays every zone it
falls in, so zones can overlap (layers) or split by velocity (soft and hard samples). Zones that
aren't sounding cost nothing, however many there are.

The zone editor beside the knobs shows a keyboard with each zone as a bar over its keys (its
root key ticked, softer layers dimmer). Click a bar to edit that zone below it. Drop samples on
the device, or **Add Sample...**: a sample whose name gives a note ("Piano C4.wav") covers that
key, others every key. The knobs (Transpose, Attack, Decay, Sustain, Release, Velocity Sens,
Level) act on all zones. Sampled instruments (`.sfz`) open into a Multi Sampler.

Tips: give neighbouring samples a few keys each, rooted in the middle of their range, so no
sample is stretched far; put soft and loud recordings of the same keys at Vel 1-80 and 81-127.

**Start** and **End** choose the part of the sample a zone plays. **Slice mode**: with a zone
picked, **Slice at Hits** cuts it where its hits are (or **1/16**, **1/8**, **1/4** cuts it into
equal steps, at the tempo its file name gives or the Set's): each slice becomes a zone of its
own, one key each from C1 up, played once - drop a drum loop in, slice it, and play its hits
from the keyboard or a drum clip.

**Warp**: a warped zone lasts its **Beats** at the Set's tempo whatever note plays it - the note
changes only the pitch. Drop in a loop, tick Warp (its beats come from the tempo in its name, or
the Set's) and play it in any key, in time with the Set; change the Set's tempo and it follows.

## Cycle Blend

A hybrid of two sounds, made from their cycles. Each source (**A** and **B** - drop samples
on the device, or **Load...**) is analysed and cut up into its single cycles: one period of
its wave each, found from its pitch and where it crosses zero. From those come a **pitch
curve** (how each cycle's length moves - a singer's vibrato, a slide), an **amp curve** (how
loud each cycle is - a swell, a decay, a rhythm) and an **attack** (its start, before the
pitch settles - a pluck, a breath, a hammer). The panel shows each source with its pitch curve
(cyan) and amp curve (orange) over the waveform, the attack shaded.

A note then plays a new sound that takes each aspect from either source:

- **Cycles From**: A's cycles, B's, or a **Blend** of both (mixed cycle by cycle in time, by
  Blend) - the sound's colour, played at the note's pitch.
- **Pitch From** (with **Pitch Depth**): the pitch curve of A or B around the note - or
  **Note Only** for a steady pitch.
- **Amp From**: the loudness of A or B over time - or **Flat**.
- **Attack From** (with **Attack Fade**): the start of A or B, in tune with the note, fading
  into the cycles - or **None**.
- **Speed** moves through the curves faster or slower, **Start** begins later in them, and
  **At the End** holds the last cycle or loops.

It is not a vocoder, a spectral morph or additive re-synthesis: what you hear are the
sources' own cycles, replayed along the chosen curves. Try a voice's cycles with a guitar's
attack and a drum loop's amp curve; or a synth pad's cycles with a singer's vibrato.

## Sampler and Drum Sampler Kit

The **Sampler** plays one sample across the keyboard, pitched from **Root Note**, within a key and
velocity range; **Play Mode**, **Loop** with **Loop Start** / **Loop End** sustain it. The **Drum
Sampler Kit** holds a sample per pad with each pad's own level, pan, tuning, choke group and
effects.

- Set **Loop Start** after the attack and **Loop End** where the sound is steady for long notes.
- A short **Attack** (a few ms) removes clicks from samples cut mid-wave.
- In the kit, put the open and closed hats in one choke group so one cuts the other.

## One-Shot Sampler

One sample played as a drum hit - each note plays it to its end. **Start** and **Length** pick
the part, **Pitch Env** drops or zaps it, and one **Effect** colours it.

Recipes: *Sampled 808* - a long sine hit, Pitch Env -12 with Pitch Decay 150 ms. *Metallic
perc* - Effect Ring Mod, Effect Freq 600 Hz, Amount 70 %. *Lo-fi drums* - Effect Crush 60 %,
Filter 8 kHz.

## Grain Player and Grain Cloud

Granular instruments: the sample is played as a stream of short grains from around
**Position**, scattered by **Spray**, each **Grain Size** long, **Density** per second.

- Small grains (20-60 ms) with high Density make smooth textures; large grains (200 ms+)
  recognisable fragments.
- **Scan** moves Position through the sample as the note holds - a sample slowly read through.
- **Pitch Spray** and **Spread** blur it into a chorus; the Cloud's **Freeze**, **Reverse** and
  **Octave Jumps** make shimmering beds.

Recipes: *Frozen moment* - Spray 15 ms, Grain Size 120 ms, Scan 0, long Release. *Stutter* -
Grain Size 30 ms, Density 12, Shape Percussive.

## External Instrument

Plays a hardware synth: the notes go out of a MIDI port on a channel and its sound comes back in
through the sound card. Set **Hardware Latency** to the synth's own delay (or leave it at 0 and
listen), so Delay Compensation keeps it in time with the rest.
