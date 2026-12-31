# Audio Tools

## Warping

An audio clip with **Warp** on plays at the Set's tempo whatever its own tempo (set in the clip
panel; AbleCraft reads it from names like "Loop 120bpm"). **Warp markers** pin moments of the
audio to beats: double-click the waveform to add one, drag it to move that moment. Warp modes
trade quality for different material: **Rhythmic** (drums), **Tonal** (melodies), **Texture**
(pads, noise), **Smooth**, and **Repitch** (speed and pitch change together, like tape).

## Audio quantize

**Ctrl+U** on an audio clip finds its hits and pins a warp marker at each, moved onto the note
editor's grid. A clip that wasn't warped is warped first, keeping its timing.

## Slice to New MIDI Track

**Create > Slice to New MIDI Track** (with an audio clip selected) cuts the clip at its hits, or
every 1/16, 1/8, 1/4 or bar. Each slice goes on its own pad of a **Drum Kit** on a new MIDI track
(from C1 up), with a MIDI clip that plays them back in order in the same place - rearrange the
notes to rearrange the loop. The slices are saved in `Samples/Sliced` beside the Set.

## Convert to New MIDI Track

With an audio clip selected (Create menu):

- **Convert Drums**: each hit sorted into kick (36), snare (38) or hi-hat (42) by where its energy
  lies, played by a Drum Synth.
- **Convert Melody**: the pitch followed every 10 ms; held pitches become notes, played by a
  Subtractive Synth.
- **Convert Harmony**: a major or minor chord a beat, from the strength of the 12 pitch classes;
  repeated chords join; played by an Electric Piano.

These are simple analyses: they work best on clear, single-instrument material.

## Separate Stems to New Audio Tracks

**Create > Separate Stems to New Audio Tracks** splits the selected audio clip into four stems,
each on a new audio track right after it, in the same place and with the same warping:

- **Drums** - the short hits (what changes quickly over time),
- **Bass** - the steady tones' low end,
- **Vocals** - the steady tones in the middle of the stereo picture, in the voice's range,
- **Other** - the rest.

It works in the background: the status line shows how far it is, you can go on working on the Set
meanwhile, and **Create > Stop Separating Stems** ends it. The stems come in beside the clip when
they are ready; opening another Set drops them.

The original clip is switched off, so the four together sound as it did; mute, solo or
balance them anew, or put effects on one. The stem files go to Samples/Separated beside the
Set.

AbleCraft separates by signal processing, not a trained model: it works best on stereo mixes
with the voice in the centre, and it is a rough split - fine for re-balancing, a remix sketch
or practising along, not a clean a-cappella.

## Consolidate and render

- **Consolidate** (Ctrl+J): selected clips become one; audio clips are rendered (gain and fades
  included, before the track's devices) into `Samples/Consolidated`.
- **Consolidate Time to New Scene**: every track's material in the selected time becomes clips
  in a new scene.
- **Freeze Track** renders a track (with its devices) so it costs nothing while playing;
  **Bounce Track in Place** replaces the track's content with that render; **Bounce to New
  Track** (Ctrl+B) renders it onto a new audio track.

## Sampling tools

- **Sampler**: drop a sample on it; drag across its waveform to pick the part that plays; Loop
  with yellow brackets.
- **Drum Kit**: drop samples on pads; each pad has its own effects and sends.
- **Grain Player / Grain Cloud**: play a sample as streams of tiny grains.
- **Looper**: record and overdub loops live.
