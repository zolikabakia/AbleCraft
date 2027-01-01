# Recording

## Getting ready

- **Arm** a track (the circle button). An armed MIDI track hears your MIDI keyboard or the
  computer keyboard; an armed audio track hears the sound card input chosen in its Audio From
  (Ext. In, channel 1/2, 1 or 2). Arming is exclusive; Ctrl+click arms more.
- **Monitor** (In / Auto / Off): In always hears the input, Auto while armed, Off never.
- The selected MIDI track with an instrument is armed automatically while nothing else is.
- The metronome menu sets a **count-in** before recording starts.

## In the Session View

Click the record circle in an empty slot of an armed track: recording starts at the next
launch-quantization step and the new clip plays back as soon as you stop it. **Session
Record** (Ctrl+Shift+F9) records into the next empty slot. **Record Quantization** (Edit menu)
moves recorded notes onto a grid.

## In the Arrangement View

Press **Record** (F9) and play: armed tracks record along the timeline. **MIDI Arrangement
Overdub** adds notes to existing MIDI clips instead of replacing them. **Punch-In / Punch-Out**
keep the recording inside the loop brace. **Automation Arm** writes the volume and pan moves you
make while the timeline plays into each track's automation lane, with or without Record.

What you hear can be a moment behind the song: by the longest wait Delay Compensation adds up, when
a plug-in reports one or a track has a Track Delay below 0. An audio take begun within that moment
after the loop comes round, or after the playhead is moved, starts at the new place: what you
played to the sound from before it isn't in the take. Press Record a little before the loop comes
round, or well after it.

## Takes and comping

Record a part several times and keep the best of each: **take lanes** sit under a track in
the Arrangement View. Turn them on with the track's right-click menu > **Show Take Lanes**
(Ctrl+Alt+U), or add an empty one with **Insert Take Lane** (Create menu, or the track menu).

- While take lanes show, each recording pass (from Play to Stop) becomes a new take - Take 1,
  Take 2... - and what it recorded also goes into the track's main lane.
- **Comping**: drag across part of a take, or click one of its clips, and that part goes into
  the main lane in place of what was there. Each take's lit parts are the ones the track plays
  from it. Right-click a take for **Comp This Whole Take** or **Delete Take Lane**.
- The main lane is what plays and exports; takes are kept with the Set, so you can change the
  comp later.

## Capture MIDI

**Capture MIDI** (Ctrl+Shift+C) turns what you just played into a clip even with Record off -
handy after a good improvisation. Played along with the song, the notes keep their place in its
beats, tempo changes and all.

## Latency

Recorded audio is moved earlier by the measured input and output latency (Settings > Audio
shows it). If recordings still land late or early, set **Driver Error Compensation** there.

## After recording

- **Consolidate** (Ctrl+J) joins pieces; **Quantize** (Ctrl+U) tidies timing (also for audio
  clips, through warp markers).
- **Bounce to New Track** (Ctrl+B) and **Freeze Track** turn a track's sound into audio.
