# Arrangement View

![The Arrangement View of the Feature Showcase: the song's sections as locators along the top, each track's clips on its lane, the mixer below](images/arrangement-view.png)

The Arrangement View is a timeline: tracks run from top to bottom, time from left to right.

## Navigating

- The **ruler** shows bars; the strip under it shows seconds. Drag in the ruler to zoom and
  scroll; **Ctrl + / -** zoom; **X** zooms back. The **overview** at the top shows the whole song
  with the part in view outlined.
- **Locators** (Create > Add Locator, or the Set button in the header) mark places; click one
  to jump there.
- The **insert marker** is where you clicked; Left/Right move it by the grid.

## Clips on the timeline

- Drag to move, drag the edges to shorten or lengthen (a MIDI clip longer than its loop
  repeats), **Ctrl+D** duplicates, **Ctrl+E** splits at the insert marker, **Ctrl+J
  Consolidate** joins the selected clips (and the time between) into one clip - MIDI notes
  joined, audio rendered.
- Audio clips have **fades**: drag the small handles at their top corners.
- Select time with a drag in an empty part of a track; **Shift+arrows** extend it.

## Editing time (Edit menu)

They work on the time selection (or the loop brace) on every track at once:

| Command | Shortcut | What it does |
|---|---|---|
| Cut / Copy / Paste Time | Ctrl+Shift+X / - / Ctrl+Shift+V | Takes time out (later material moves left) or puts it back in. |
| Duplicate Time | Ctrl+Shift+D | Repeats the selected time right after it. |
| Delete Time | Ctrl+Shift+Del | Removes the time. |
| Insert Silence | Ctrl+I | Opens empty time as long as the selection at its start. |
| Consolidate Time to New Scene | (Create menu) | What every track plays there becomes clips in a new scene. |

## Loop and punch

The **loop brace** in the ruler repeats a section while playing (Ctrl+L loops the selection).
**Punch-In / Punch-Out** keep recordings inside it.

## Track headers

Each header has a **fold button** (a ring with a triangle: open tracks are tall and show their
In/Out and mixer controls, folded tracks one row), the name in the track's colour, the
activator, Solo and Arm, volume ("0", "-6.0"), pan ("C", "25L") and sends ("-inf" when off),
and a meter. Drag a header's lower edge to make the track taller.

## Automation

- Press **A** or use a track's **A** button to show its automation lane, pick the control in the
  lane's chooser (Volume, Pan, Sends, any device control - also inside racks), then click to add
  points and drag to move them.
- Or write it by hand: turn on **Automation Arm** in the control bar, play, and move a track's
  volume or pan (in the mixer, in a track header or with a mapped controller). The moves go into
  its lane while you hold the control; let go, and the lane goes on as it was (a lane that had no
  points yet keeps the last value). A jump - a double-click, a mapped key - holds until the lane's
  next point. Undo takes back a whole move. It is off when AbleCraft starts, so levels set while you listen aren't written.
- The **Main** track's lane offers **Song Tempo** (20-999 BPM): while playing, the tempo follows
  it and the control bar shows the tempo playing now.

## The mixer under the arrangement

View > Mixer shows the mixer strips under the timeline, with the same tracks; open Chain
Mixers show their chains there too.
