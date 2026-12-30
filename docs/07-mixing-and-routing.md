# Mixing and Routing

## The mixer strip

From top to bottom: **In/Out** (where the track's sound or notes come from and go to; View >
In/Out shows them), **sends** to the return tracks, the **peak** readout, **volume** (fader,
or type a value), **pan** (right-click: Split Stereo Pan, one knob per side), the **Track
Activator** (the numbered button: on / off), **Solo** and **Arm**.

- **Solo** lets only the soloed tracks be heard. In Cue mode (the Main track's Solo / Cue switch) solo
  sends tracks to the cue output instead.
- The **crossfader** (View > Mixer Controls > Crossfader) blends tracks assigned to A and B. Its
  position is saved with the Set.
- **Track Delay** (View > Mixer Controls > Track Delay) shifts a track earlier or later by
  milliseconds.

## Delay compensation

Some devices hold the sound back while they work: the spectral effects (Spectral Delay, Blur
and Resonator, about 21 ms), Pitch Correct, a Gate with Lookahead, the External Audio Effect
(the trip through the sound card, which AbleCraft measures, plus its **Hardware Latency**
control) and many hosted plug-ins (they report it themselves). With **Options > Delay
Compensation** on (the default; it is saved with the Set) everything is lined up so it plays
at once:

- **Tracks** wait for the slowest track, counting the devices of the groups they play through.
- **Groups and Audio To**: a track that others feed waits until their sound arrives, so its
  own clips and what comes in stay together; the feeding tracks wait for the slowest of them.
- **Audio From another track**: the sound taken waits until the receiving track is ready.
- **Sends**: a track inside a group sends before the group's devices, so its sends wait for
  them; every return hears its tracks together.
- **Returns** line up with the slowest return, and the tracks' sum in Main waits for them.
- **Racks**: the chains of an instrument or effect rack line up with its slowest chain.
- **Drum kits**: pads with effects of their own line up with the slowest pad, and the kit's
  own returns with each other.
- **The cue output**: tracks cued to headphones wait as long as Main, so both stay together.
- **Sidechains**: the key waits until the sound it shapes reaches the device.
- **The metronome** waits as long as the music, so it stays on the beat you hear.
- **Exports, Freeze and rendering** leave the wait out: a file starts with what plays at its
  first beat.

Switched-off devices count nothing. The CPU meter's menu shows the whole wait in
milliseconds. Turn compensation off to play live through a slow effect without the wait.

## Returns and Main

**Return tracks** (Ctrl+Alt+T adds one) get the tracks' sends; each return's Pre / Post switch
decides whether sends are taken before or after the faders. **Main** has the output pair, its
volume, the **cue volume** (previews and cued tracks) and Main's own devices.

## Surround (5.1)

Set Main's **Main Out** to **5.1 (1-6)** to mix for six speakers (left, right, centre, LFE,
left surround, right surround). Put a **Surround Panner** (Audio Effects > Utilities) on a track
to place it around the room:

- **Left / Right** and **Back / Front** move the sound; towards the middle of the room it comes
  from every speaker. **Spread** puts the track's left and right channels apart (at 50 % they
  sit on the front left and right speakers, as in stereo).
- **LFE** sends the track's low end (below about 120 Hz) to the subwoofer channel.
- With a Surround Panner the track's pan knob gives way to it; tracks without one play from the
  front left and right. Main's volume works on everything; Main's own devices on the stereo
  part only. Put the panner on a group to place the whole group (inside a group a track's
  sound goes to the group).

A sound card with six outputs or more plays the mix on outputs 1-6; one with two plays it
folded down to stereo (centre and surrounds mixed into left and right). **Export Audio** then
writes a six-channel file in every format but MP3 (an MP3 gets the stereo fold-down).

## Groups

**Ctrl+G** groups the selected tracks; the group's devices and fader act on their sum; its
triangle folds the members away; **Ctrl+Shift+G** ungroups.

## Routing between tracks

- **Audio From / To**: a track can take its sound from another track (or a return, or Main for
  resampling), or send its sound to another track instead of Main.
- **MIDI From / To**: a MIDI track can play another track's instrument, or send its notes out
  to an external MIDI port on a channel.
- **Sidechain**: a Compressor, Gate or Auto Filter can listen to another track (the SC button
  in its title bar).

## Automation and modulation

See chapter 4 for automation lanes; modulators (chapter 6) move controls continuously.

## Metering and CPU

Each strip's meter shows the level; the peak readout holds the highest. The CPU meter in the
control bar shows how much of the audio time the engine uses; its menu shows each track's share.
When the meter stays above 75 % for several seconds while playing, the status bar suggests
freezing the unfrozen track with the most devices (at most once every two minutes).
