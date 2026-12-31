# The Window

![The window with the Feature Showcase open: the control bar at the top, the browser on the left, the Session View in the middle with the mixer under the clips, and the selected track's devices at the bottom](images/session-view.png)

## Control bar (top)

From left to right:

- **Tap** and **Tempo**: click Tap in time to set the tempo; drag the tempo's whole number or
  its decimals up and down, or click and type. All number fields drag endlessly (the pointer
  hides and the mouse keeps counting past the screen edge); a quick drag goes further.
- **Nudge** buttons, **time signature**, **metronome** (with its menu: count-in, sound,
  rhythm) and **launch quantization** (when launched clips start).
- **Key and scale** of the Set: used by Scale mode in the note editor, the Scale MIDI effect
  and the Generate tools; the colourful button turns Scale Mode on.
- **Follow** (the view follows the playhead), the **Arrangement position**
  (bar . beat . sixteenth: drag each part, or click and type; beats roll over into bars),
  **Play / Stop / Record**, **MIDI Arrangement Overdub**, **Automation Arm**, **Back to
  Arrangement**, **Capture MIDI**, **Session Record**.
- **Loop start**, **Punch-In**, **Loop on/off**, **Punch-Out**, **Loop length**.
- At the right: **Draw Mode** (pencil), **computer MIDI keyboard**, **Key** and **MIDI** map
  modes, the sample rate, the **CPU meter** and its menu, and the overview / view switches.

## Browser (left)

- **Collections**: Favorites (right-click anything > Add to Favorites).
- **Library**: Sounds, Drums, Instruments, Audio Effects, MIDI Effects, Modulators, Script
  Devices, Plug-Ins, Clips, Samples, Grooves, Tunings, Templates.

![The browser: the sidebar's places on the left, the chosen one's contents on the right (here the Instruments, each with its presets inside)](images/browser.png)
- **Places**: Packs, the Sample Store links, the User Library, the Current Project, and any
  folder you add with **Add Folder...**. Folders are scanned for samples, kits (`.ackit`,
  `.adg`), sampled instruments (`.sfz`), Sets and presets.
- The chips at the top filter the list (Devices, Function, Format, Creator; Sounds by type and
  character). Search with **Ctrl+F**. The headphone button previews samples and presets.
- Drag an item onto a track, or double-click it to put it on the selected track. Right-click
  for more (Show Similar Files for samples, Show in Folder for plug-ins).

## Session View and Arrangement View (middle)

**Tab** switches between them. The Session View is a grid of clips to launch in any order;
the Arrangement View is a timeline. Both share the same tracks and mixer. Chapters 3 and 4.

## Detail area (bottom)

**Shift+Tab** switches between the **Clip View** (the selected clip's panel and its notes or
audio) and the **Device View** (the selected track's chain of devices). Drag the divider to
make it taller. Chapter 5 and 6.

## Info View and status line

The **Info View** (bottom left) explains whatever is under the pointer. The **status line**
along the bottom reports what just happened; the track name and its CPU share sit at the right.

## Script window

**View > Script** (**Ctrl+Alt+P**) opens a window, docked at the right (**Pop Out** gives it a
window of its own), where you write short programs that edit the Set in one go: loops and
conditions instead of a hundred clicks. Scripts are in **Luau**, a small, easy-to-read version
of Lua. For example, this makes every track pan to the middle:

```lua
for _, t in ipairs(app.info().tracks) do
  app.set_mix{track = t.track, pan = 0}
end
```

- `app.info()` reads the Set (tracks numbered from 0, their devices and clips). `app.add_track{...}`,
  `app.add_clip{...}`, `app.set_clip{...}` (a clip's name, gain, pan and fades, and whether it is active), `app.set_mix{...}`
  and the rest change it; `app.command("edit.duplicate")` runs a menu action on what the script
  selected with `app.select{...}`. `print(...)` writes to the **Output** below the editor.
- **Run** applies the script as **one undo step**: Ctrl+Z takes all of it back. If the script
  stops with an error, or you click **Stop**, nothing changes. **Trial Run** lists what it would
  change and changes nothing. Playing and launching clips happen once it has finished.
- A script can only use AbleCraft's own actions: it can't open or save files, reach the
  network or start programs. It stops by itself after 10 seconds or when it uses too much
  memory, and the window stays usable while it runs. If you edit the Set while a script runs,
  your edit is kept and the script's result is not applied: run it again.
- The editor colours the code and numbers its lines; a line with an error is marked red, with
  the message in the output. **Saved** lists your saved scripts (name one and click **Save**;
  they go in AbleCraft's `Scripts` folder) and two examples, one of which fades every audio clip
  shorter than one bar and spreads them across the stereo field. The ▶ beside a saved script
  opens and runs it.
- AI assistants connected over MCP (Options > AI Assistants) write into the same window, and you
  see their code as they write it. The coloured bar beside each line shows who wrote it last (you,
  or the assistant). An assistant never writes over what you typed since it last read the script:
  it reads your version first, or puts its own beside yours for you to **Use** or **Dismiss**. With
  **Ask me before each change** on, a script an assistant wants to run waits for your Allow, and
  the question shows the whole script.

## Themes and size

**Options > Settings > Theme & Colors** picks one of 25 themes (the default is AbleCraft's own
look). **Display & Input > Zoom** scales the whole interface. **View > Second Window**
(**Ctrl+Shift+W**) opens the mixer in a window of its own, for a second screen.
