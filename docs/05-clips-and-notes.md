# Clips and Notes

Select a clip and the **Clip View** opens at the bottom: the clip panel on the left, the note
editor (MIDI) or the waveform (audio) on the right.

## The clip panel

- **Clip**: name, colour, Start / End markers, **Loop** with Position and Length (the Set
  buttons put a marker where the playing clip is now), time signature, groove, the clip's own
  scale.
- **Launch**: launch mode, quantization, legato, velocity sensitivity, follow action (what,
  and after how many plays).
- **Pitch & Time** (audio): warp on/off and warp mode (Rhythmic, Tonal, Texture, Repitch,
  Smooth), transposition and detune, gain, reverse, the tempo the audio was recorded at.
- **Transform** (MIDI): reshape the selected notes (or all): **Arpeggiate**, **Strum**,
  **Span** (lengths), **Ornament** (grace notes and flams), **Recombine** (rotate or shuffle
  pitches, lengths or velocities), **Velocity Shaper**, **Connect** (passing notes), **Time
  Warp**, **Chop** (cut each note into parts), **Quantize** (toward a grid, by an amount) and
  **Glue** (join touching notes of one pitch).
- **Generate** (MIDI): write new notes: **Rhythm**, **Euclidean**, **Seed** (random notes from
  the scale), **Shape** (a melody following a line), **Stacks** (chord progressions).
- Each clip remembers its tools' settings.

## The note editor

- Double-click to add a note, drag to move, drag its end to resize, Alt+drag to copy;
  **B** (Draw Mode) paints notes; Del deletes.
- **Arrow keys**: Up/Down a semitone (Shift: an octave), Left/Right a grid step (Shift: shorter
  or longer). **Alt+Up/Down** change the selected notes' velocity by one; **Ctrl+Up/Down** pick
  the next or previous note in time; **Ctrl+Left/Right** the next or previous note of the same
  pitch.
- **Fold** shows only rows with notes; **Scale** only the notes of the scale; **Highlight Scale**
  tints them. Click a piano key to select every note of that pitch (with the listen button in,
  it plays).
- **Lanes** under the notes: **Velocity**, **Chance** (the probability each note plays) and
  velocity range. **Ctrl+U** quantizes to the grid (on an audio clip it pins its hits onto the
  grid with warp markers).
- **MPE**: the MPE tab draws each note's pitch bend, slide and pressure curves.
- The grid follows the zoom (or a fixed value from the right-click menu); **Ctrl+1/2/3/4**
  change it.

## Several clips at once (multi-clip editing)

In the Arrangement View, **Ctrl+click** more MIDI clips (on the same track or others) to pick
them together. The note editor then shows the other picked clips' notes too, greyed in their
own colour, where they fall against the clip in focus - a bass line against the kick, chords
against the melody. **Click a greyed note** and its clip comes into focus to edit; the others
stay picked. A plain click on a clip picks it alone again.

## Audio clips

The waveform shows the clip's audio with its start, end, loop and warp markers. **Warp**
stretches the audio to the Set's tempo; double-click on the waveform to add a warp marker and
drag it to move that moment in time. **Gain** and **fades** are per clip.

## Clip envelopes

The Envelopes tab draws a control's movement inside the clip (volume, pan, sends, device
controls; for audio also transposition and sample offset). It loops with the clip, or runs on
its own length when unlinked.
