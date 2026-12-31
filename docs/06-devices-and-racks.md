# Devices and Racks

A track's **device chain** (the Device View) runs from left to right: **MIDI effects** change
notes, the **instrument** turns notes into sound, **audio effects** change the sound.
**Modulators** move other devices' controls over time. The full list of devices with every
control is in the **Device Reference** (`devices.md`, or the last chapter of the in-app
manual).

## Working with devices

![A device chain: the Drum Synth's pads and controls, then a Compressor with its curve](images/device-chain.png)

- Drag from the browser into the chain, or double-click in the browser; drag a device's title
  to reorder; Del removes the selected one; right-click the empty part of the chain for a list.
- The round switch at a device's top left turns it off; the title bar's buttons save a preset,
  hot-swap it from the browser, and (for plug-ins) open its own window.
- Every knob: drag up / down (Shift for fine steps), double-click for its default; right-click
  for automation and mapping.
- **Hi-Quality** (an audio effect's title menu): the effect runs at twice the sample rate.
  Distortion makes new high partials; at the normal rate the ones past the top of the range
  fold back as harsh, unrelated tones, at twice the rate they are made out of hearing and
  filtered away. Worth it on drives, saturators, clippers and bit crushers; it costs a little
  CPU and 23 samples of delay, which Delay Compensation lines up.

## Instruments (AbleCraft's own)

Subtractive Synth, FM Synth, **Duo Synth** (two engines - shaped, noise, plucked or harmonic -
with a modulation matrix that note expression plays), Wavetable Synth, Electric Piano, Mallet Physics, String Physics,
Sampler (one sample across the keyboard, with start / end / loop), Grain Player and Grain Cloud
(granular), Drum Synth and the single-drum synths (Kick, Snare, Hat, Clap, Tom, Cymbal), and the
**Drum Kit** (128 pads, one sample each, with per-pad volume, pan, tuning, choke groups, its own
pad effects and two return chains). **Cycle Blend**: a hybrid of two sounds - one's cycles, either's pitch curve, amp curve and
attack (see Instruments and Sound Design). **Multi Sampler**: many samples in one instrument, each a
zone over its own keys and velocities (see Instruments and Sound Design); **sampled
instruments** (SFZ) load into one.

**One-Shot Sampler**: one sample played as a drum hit - every note plays it to its end, whatever
the key does. Start and Length pick the part (drag Start along the waveform), Root Key and
Transpose the pitch, **Pitch Env** with Pitch Decay drops or zaps it, and one playback
**Effect** colours it: FM (the read position wobbled), Ring Mod, Noise, Sub Tone (a sine under
the hit) or Crush (fewer bits), each with Effect Amount and Effect Freq; then Attack, Decay, a
low-pass Filter and Vel > Vol. Drop a sample on it or use Load WAV...

**External Instrument**: plays a hardware synth. The track's notes go out of a MIDI port
(**MIDI To**: Port 1 is the first output in Settings > Link, Tempo & MIDI) on a **Channel**, and
the synth's sound comes back through the sound card's inputs (**Audio From**) at **Gain**. Its
**Hardware Latency** (plus the sound card's round trip, which AbleCraft measures) is lined up by
Delay Compensation.

## Audio effects

EQ and filters (EQ 7-Band and 1-Band, Three-Band EQ, Tone EQ, **Auto Filter** with Morph, DJ,
Comb, Vowel types, 12 / 24 dB slopes and five **circuits** with Drive), dynamics (Compressor,
Bus Compressor, Expander / Gate, Limiter, Maximizer, Three-Band Dynamics, De-Esser,
**Transient Shaper**, **Pump**), delay (Tempo Echo with Repitch / Fade / Jump and Freeze, Mod
Delay, Triple Filter Delay, Granular Delay, Spectral Delay, Time Align), reverb (Room, Plate,
Dual Reverb, **Convolution Reverb** from any impulse-response file or a made room), modulation
(Chorus with three modes, Flanger, Phaser, Auto Pan, **Auto Wah**, **Frequency Shifter**, Ring
Modulator), character (Saturator with six curves, Overdrive, Pedal, Amp Sim, Speaker Cabinet,
Tube Drive, Multi Drive, Erode, Bit Crusher, Vinyl, Drum Bus, Resonators, Resonant Body,
Spectral Resonator, Spectral Blur, Vocoder), and utilities (Utility, **Stereo Widener**, **Surround Panner**,
Spectrum, Tuner, Looper, Pitch Correct, Pitch Shifter, Stutter Repeat, External Audio Effect).

## MIDI effects

Arpeggiator (11 styles), Chord, Scale, Pitch, Velocity, Note Duration, MIDI Echo, Pitch
Randomizer, CC Control, MPE Control, MIDI Monitor, **Strum**, **Note Repeat**, **Humanize**,
**Note Chance**, **Latch** and **Bounce** (repeats that come quicker and softer, like a bouncing
ball).

## Modulators

LFO, Envelope Follower, Expression Control, Envelope MIDI and Shaper MIDI. Each is mapped to the
control it should move from its own panel; that control then moves with it while playing.

## Racks

A **Rack** holds parallel **chains**, each its own little device chain with volume, pan, on/off
and Solo. Instrument racks layer or split sounds; effect racks run effects in parallel.

- **Zones**: each chain listens to a key range, a velocity range and a part of the **Chain
  Selector**; edges can fade (crossfade between chains).
- **Macros**: eight knobs; **Map** mode links a macro to any control inside the rack, each with
  its own Min / Max. **Auto** picks a chain as it takes a note; one you click stays picked until
  the next.
- **Add Device** (or a drop from the browser) puts an instrument in the place of the one the chain
  has, before its audio effects, and an effect at the end.
- A rack's devices can be mapped to keys and controllers like a track's own, and a mapping stays on
  its device when you group it.
- The **Chain Mixer** (the round button in a rack track's title) shows the chains as mixer
  columns beside the track.
- Right-click a device > **Group** makes a rack of it; **Ungroup** takes the devices back out;
  right-click a chain > **Extract Chain** moves it to a track of its own, with its volume, pan,
  On and Solo (a track has no key, velocity or chain zones: the notice says when it had one).

## Plug-ins

VST3 and CLAP plug-ins found in the standard folders (and those added in Settings > Plug-Ins)
appear under **Plug-Ins**, in folders named after their makers. Hover one to see its format,
version and the file it loads from; right-click > **Show in Folder**. Their state is saved with
the Set.
