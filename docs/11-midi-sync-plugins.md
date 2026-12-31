# MIDI, Sync and Plug-ins

## MIDI inputs and outputs

**Settings > Link, Tempo & MIDI** lists every MIDI port. A ticked input plays the monitored
tracks; **Sync** on an input makes AbleCraft follow its clock (the **EXT** button in the control
bar turns following on: Start plays from the beginning, Continue goes on where it stopped or where a
Song Position put it); **Sync** on an output sends clock, start, stop and song position.

- Pitch bend, mod wheel, pressure and the sustain pedal reach the instruments; AbleCraft's own
  instruments add vibrato from the mod wheel and pressure.
- **MPE**: each note can carry its own pitch bend, slide and pressure (drawn in the MPE tab) and
  plays them back; **MPE Control** reshapes them.

## Control surfaces (Mackie Control)

Most DAW controllers with motor faders and transport buttons speak the **Mackie Control**
protocol (often a mode to pick on the controller itself). In **Settings > Link, Tempo & MIDI**
tick **Mackie Control** beside its input port:

- Its **eight channel strips** work eight tracks: the faders their volume, the knobs their pan
  (push a knob to centre it), and Rec / Solo / Mute / Select their arm, solo, mute and
  selection. **Bank** buttons move eight tracks along, **Channel** buttons one.
- The **master fader** sets Main's volume.
- **Play**, **Stop**, **Record**, **Rewind** / **Fast Forward** (a bar at a time), **Cycle**
  (the loop), **Click** (the metronome), **Undo** and **Save** do what they say; the **jog wheel**
  moves the play position a quarter beat a step.
- Its **lights and motor faders follow** AbleCraft through the output port of the same name
  (or the one named alike: "MIDIIN2 (X)" goes with "MIDIOUT2 (X)").

A port set to Mackie Control works the mixer and transport only: its messages don't play notes
or go through MIDI Map.

## Pad grids

A grid of 8 x 8 pads (put it in its note or programmer layout, where a pad is 10 x its row +
its column, row 1 at the bottom) launches the Session View's clips: tick **Pad Grid** beside
its input port. A red frame in the Session View shows the 8 tracks and 8 scenes it covers.

- A pad launches its clip; a pad over an empty slot stops that track.
- The buttons on the right launch the scenes; the arrow buttons (up, down, left, right) move
  the frame over the tracks and scenes.
- The pads light by what their clips do: dim where there is a clip, green while it plays,
  blinking green while it waits to start, red while it records; the scene buttons light where
  a scene row has clips.

## Mapping

- **MIDI Map** (Ctrl+M, or Options > Edit MIDI Map): every mappable control is tinted; click one,
  then move a knob, fader or key on your controller. Mapped controls show their mapping.
- **Key Map** (Ctrl+K): the same with computer keys - clip slots, scene buttons, stop buttons,
  mixer switches, transport, and every device control (a key toggles a knob between its lowest
  and highest).
- Esc leaves the mode; Backspace or Del clears a mapping.

## External synths

A MIDI track without an instrument can send its notes to a port (**MIDI To**) on a channel.
The **External Audio Effect** sends a track's sound out of a sound card output pair and brings it
back from an input.

## Tempo Follower

Right-click **Tap** in the control bar and tick **Tempo Follower**: the Set's tempo follows the
beat heard on the audio input (Settings > Audio picks the input) - a drummer, a record, a
band. While it listens the Tap button reads **Follow** (lit); click it to stop, and the tempo
stays where it was. It needs a few seconds of a clear beat; it prefers tempos near 120 so a
beat isn't taken for its half or double, glides with small changes and jumps only when two
estimates in a row agree. A tempo lane playing takes over from it. Its changes aren't undo
steps.

## Network Sync

**Settings > Link, Tempo & MIDI > Network Sync** joins other copies of AbleCraft on the same
network (or on the same computer) into one session:

- **One tempo**: changing the tempo in any of them changes it in all; a copy that joins takes
  the session's tempo.
- **Beats in step**: while playing, each copy keeps its place in the bar (the Set's bar length)
  in step with the others, playing a touch faster or slower for a moment when it drifts. A copy
  that starts while others play waits for the right moment in the bar (or skips ahead a little
  when it is only just behind), so it comes in in step.
- **Start/Stop Sync** (tick it too): starting or stopping one copy starts or stops every copy
  that has it ticked.

The settings page says how many other copies are connected. It works with copies of AbleCraft
only (it speaks its own protocol, on UDP port 20809). The first time it is switched on, the
computer's firewall may ask whether AbleCraft may use the network: allow it for your home or
studio network.

## Plug-ins (VST3 and CLAP)

- AbleCraft scans the standard plug-in folders at the first start (and the folders added in
  **Settings > Plug-Ins**); **Options > Rescan Plug-Ins** looks again.
- Plug-ins appear in the browser under **Plug-Ins**, in a folder per maker. Two with the same
  name (a VST3 and a CLAP copy, or copies in two folders) show what tells them apart; hovering one
  shows the file it loads from, and right-click > Show in Folder opens it.
- A plug-in's own window opens from the button in its title bar. Its state is saved in the Set;
  a Live Set's plug-ins load when the same plug-in is installed here.
- Plug-ins hear the Set's tuning (VST3's per-note tuning, CLAP's tuning events).

## Tuning

Browser > Tunings sets the Set's tuning (equal temperament, just intonation and other tunings, and
Scala files from your Places).
AbleCraft's instruments, the Sampler and plug-ins that support it play in that tuning.

**Track Tuning** (a track name's right-click menu) gives one track a tuning of its own: any of
the built-in tunings, or **Load Scala File...** for a `.scl` / `.ascl` scale (one step per key
from the Set's key). Its instruments, Samplers and plug-ins play in it while the other tracks
keep the Set's tuning; **The Set's Tuning** puts it back. It is saved with the Set.
