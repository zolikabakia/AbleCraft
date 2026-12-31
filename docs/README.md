# The AbleCraft Manual

*For AbleCraft 0.3 (alpha) - a pre-release: much works, but it is young; keep copies of Sets
you care about. Help > About AbleCraft and `ablecraft --version` show the version.*

AbleCraft is a music workstation: you play and record parts, arrange them into songs, shape
them with instruments and effects, and mix and export them. This manual explains every part of
the program. It is also built into AbleCraft: **Help > Read the AbleCraft Manual** shows these
same chapters, with a search box.

## Chapters

1. **Getting Started** (`01-getting-started.md`) - install, first sound, first song in ten minutes.
2. **The Window** (`02-interface.md`) - the control bar, browser, the two views, the detail area.
3. **Session View** (`03-session-view.md`) - clips, scenes, launching, follow actions.
4. **Arrangement View** (`04-arrangement-view.md`) - the timeline, editing time, automation.
5. **Clips and Notes** (`05-clips-and-notes.md`) - the clip panel, the note editor, tools.
6. **Devices and Racks** (`06-devices-and-racks.md`) - instruments, effects, racks, modulators.
7. **Mixing and Routing** (`07-mixing-and-routing.md`) - the mixer, groups, returns, sidechains.
8. **Recording** (`08-recording.md`) - MIDI and audio, session and arrangement, punch, takes.
9. **Audio Tools** (`09-audio-tools.md`) - warping, slicing, converting audio to MIDI.
10. **Files, Import and Export** (`10-files.md`) - Sets, Live Sets, MIDI files, SFZ, export.
11. **MIDI, Sync and Plug-ins** (`11-midi-sync-plugins.md`) - controllers, clock, VST3 / CLAP.
12. **Settings and Performance** (`12-settings-performance.md`) - every setting, the engine's
    speed options, graphics.
13. **Keyboard Shortcuts** (`13-shortcuts.md`).
14. **The Feature Showcase** (`14-showcase.md`) - a guided tour of the demo Set.
15. **Instruments and Sound Design** (`15-instruments.md`) - each instrument, its main
    controls and recipes to start from.
16. **Measured Performance** (`performance.md`) - before and after numbers of the engine's
    optimizations, from `ablecraft --bench`.
17. **Device Reference** (`devices.md`) - every device and every control with its range and
    default; written from the program (`ablecraft --docs docs`) and also in the in-app manual.

## How to study it

- New to music software: read chapters 1 and 2, then open **Help > Open Feature Showcase** and
  follow chapter 14 with the Set in front of you.
- Coming from another workstation: skim chapter 2, then go straight to the chapter you need;
  chapter 13 lists the shortcuts.
- Looking for one control: the Device Reference lists them all; in the program, hovering over
  anything shows its explanation in the Info View (bottom left).

## Command line

| Command | What it does |
|---|---|
| `ablecraft SET.ablecraft` | Opens a Set (a Live Set `.als` opens too). |
| `ablecraft --arrangement` | Starts in the Arrangement View. |
| `ablecraft --export OUT.wav [SET]` | Renders a Set (a Live Set `.als` too, or the demo) to a WAV file without a window. A Set whose arrangement uses samples or plug-ins that aren't here is an error that names them; `--skip-missing` exports without them. Where no plug-in scan was made yet, it is made first. `--loop` renders the loop alone. |
| `ablecraft --bench [REPORT.md]` | Measures the audio engine (see `performance.md`). |
| `ablecraft --docs DIR` | Writes the Device Reference as `DIR/devices.md`. |
| `ablecraft --profile [REPORT.md]` | Measures every device alone, heaviest first (see `device-profile.md`). |
| `ablecraft --make-demo DIR` | Writes the Feature Showcase Set (and its samples) into DIR. |
| `ablecraft --screenshot OUT.png` | Opens, draws a few frames, saves a picture of the window and quits. |
