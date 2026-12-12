# Plan: a modular, customizable AbleCraft layout

The person asked (2026-12-12) for modularity and customization, with moving the Arrangement view's
mixer area from the right to the left as the first example. This is the plan, in the order it can
be built. Each step is usable on its own.

## Principles

- **One layout model.** Every placement choice lives in one `Layout` part of the preferences
  (`src/prefs.rs`), not in scattered flags: which side each column sits on, what each window
  shows, which parts of a strip are shown. The views read it; nothing else decides placement.
- **Every choice is a command.** Each switch has a command id in the catalog (`src/commands.rs`),
  so it can go on a key, in a menu, in the second window's menu and through the automation
  interface (MCP). A Settings page lists them all.
- **Defaults stay the reference layout.** A fresh install looks as it does now; "Reset Layout"
  brings that back.
- **Layouts are files.** A layout can be saved under a name and loaded later ("Mixing", "Live",
  "Laptop"), and goes with the person's settings, not with the Set.

## Step 1 - sides of the main columns (started)

| Switch | Status |
|---|---|
| Arrangement: track headers and their mixer controls on the left or the right | **Done**: View > Track Headers on the Left (Ctrl+Alt+J), saved in the settings |
| Arrangement: the mixer section under the timeline at the top or the bottom | To do |
| Session: the scene / Main column on the right or the left | To do |
| Session: the returns and Main strips at the right end or the left end of the mixer | To do |
| Browser: on the left or the right of the window | To do |
| Clip / Device view: at the bottom or the top | To do |

The Arrangement switch shows the way: the view works out its column edges once
(`head_l`, `head_r`, `lanes_left`, `lanes_right`) and everything else is drawn from them, so a
side is one choice in one place. The others are the same kind of change in `src/session.rs`,
`src/browser.rs` and the panel order in `App::ui` (`src/app.rs`).

## Step 2 - what each part shows

- **Mixer strips**: show or hide each section (input / output, sends, returns, volume, meters,
  crossfader assign, track delay), as the mixer's own menu already does for some; one list of
  sections with a check each, in the mixer menu and in Settings.
- **Track headers (Arrangement)**: the same for the header's rows (input / output, sends, the
  automation "A" switch - AbleCraft's own, which the reference has no counterpart for in that place).
- **Control bar**: the groups of the top bar (tap / tempo / signature, transport, punch / loop,
  the right-hand tiles) can each be hidden; later, reordered by dragging.
- **Status bar**: its parts (clip overview, device chain overview, crossfader) likewise.

## Step 3 - windows and docking

- **Second window**: today it shows the mixer. It should be able to show either main view
  (Session or Arrangement - the one the main window doesn't show), the mixer, the Clip / Device
  view or the browser, picked from its own small menu, with its own Tab to switch. Two screens
  then work as one desk.
- **Pop-out panels**: the Console already docks or pops out (View > Console, its Pop Out button).
  The same "pop out / dock" button goes on the browser, the Clip / Device view and the mixer, each
  remembering where it was.
- **Sizes**: every divider already drags; the sizes are kept per layout.

## Step 4 - named layouts

- View > Layouts: Save Layout As..., the saved ones, Reset Layout.
- Saved as small JSON files beside the settings (`app_dir()/layouts/NAME.json`), only the
  `Layout` part, so a layout from a newer AbleCraft opens in an older one with defaults for the
  rest.

## Step 5 - code modularity behind it

- **Panels as a list, not code order.** `App::ui` adds its panels in a fixed order today. A small
  table of panels (id, side, size, shown, popped out) drawn in a loop makes moving one a data
  change, and the second window and pop-outs reuse the same panel bodies.
- **Views drawn into any rectangle.** The Arrangement, Session, mixer and Clip / Device views
  already draw into a rectangle they are given (they are tested that way, headless); the rest
  follow, so any of them can go in any window or panel.
- **Tests**: each switch gets a headless test that draws the view both ways and checks the parts
  moved and still take clicks (the harness in `src/testui.rs`).

## What needs the person

- Which switches matter most after the Arrangement one (the plan's order is a guess).
- Whether layouts should also be stored in a Set (to open a project with its own layout), or only
  in the settings.
