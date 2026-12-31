# Session View

![The Session View: each column a track, each row a scene with its name on the right; the clips' play buttons launch them](images/session-view.png)

The Session View is a grid: each **column** is a track, each **row** a scene. Every cell is a
**clip slot**.

## Clips

- **Launch**: click a clip's play triangle (or select it and press **Enter**). It starts at the
  next launch-quantization step (the control bar's setting, or the clip's own in its Launch
  section) and blinks while it waits. One clip plays per track.
- **Stop**: the small square in an empty slot (or the track's stop button under the grid)
  stops the track; the square at the bottom of the scene column stops everything.
- **Track status** (beside each track's stop button): a playing loop shows how often it has come
  round, a pie and its length; a one-shot clip counts down. Otherwise it shows the track's
  arrangement around the playback position - a thin line that moves in and stops about ten
  beats in, with the track's arrangement clips scrolling past under it in their colours.
- **Launch modes** (clip panel > Launch): Trigger, Gate (plays while held), Toggle, Repeat.
  **Legato** keeps the playing position when switching between clips.
- **Follow actions**: after a number of plays, a clip can start the Next, Previous, First,
  Last, Any or Other clip, stop, or play again. The button with a triangle and three dots at the
  bottom of the scene column turns them off for the whole Set.
- **Make, copy, move**: double-click an empty MIDI slot for a new clip; drag a clip to move it,
  Ctrl+drag to copy; **Ctrl+D** duplicates; **Del** deletes. Shift+click or Shift+arrows pick a
  block of slots.
- **Record**: on an armed track, empty slots show a record circle; click it to record a clip
  there (chapter 8).

## Scenes

The column on the right of the Main track launches whole rows. A scene can carry its own
**tempo** and **time signature** (in its right-click menu), which the Set switches to when it
launches. **Ctrl+I** inserts a scene; **Capture and Insert Scene** (Ctrl+Shift+I) copies what
plays now into a new scene.

## Tracks

- Drag a track title sideways to move the track; **drag its right edge** to make its column
  wider or narrower (double-click the edge for the usual width).
- Double-click a title to show the track's devices; right-click for its menu (rename, colour,
  group, freeze, delete, save as default...).
- A track whose instrument is a **rack** or a **drum kit** has a round **Chain Mixer** button in
  its title: it opens each chain (or each pad that holds a sample) as a narrow column of its own
  with volume, pan, on/off and Solo.
- **Group tracks** (Ctrl+G) put the selected tracks under a group track whose triangle folds
  them away.

## The mixer under the grid

Each track's strip: In/Out routing (View > In/Out), sends, volume fader and meter, pan, the
**Track Activator** (its number: on/off), **Solo** and **Arm**. Chapter 7.

## The track status row

Under the grid, each track shows what it is doing: a playing loop shows how many times it has
come round, a pie that fills as it plays and its length in beats; a one-shot clip counts down.

## Keyboard

Arrow keys move the selected slot; Up from the top row picks the track title; Enter launches;
Del deletes. Clicking a scene picks it: Up/Down step through scenes, Enter launches it, Ctrl+D
puts a copy of it with its clips below, Del deletes it.
