# AbleCraft

**[☕ Support AbleCraft on Buy Me a Coffee](https://buymeacoffee.com/BKSN)**

**A clip-based music workstation for Windows, macOS and Linux, written in pure Rust.**

Sketch ideas as clips in the Session view, arrange them into a song on the timeline, play them
with built-in instruments, shape them with audio and MIDI effects, and mix and export the result.
AbleCraft is a native program (eframe/egui, no web views, no account, no internet needed): your
Sets and samples stay on your computer.

![AbleCraft's Session view with the Feature Showcase Set open](docs/images/session-view.png)

> **Status: 1.0.** The first full release. Keep copies of Sets you care about, and see the issues list for what is still open.

## Features

- **Two ways to work:** the **Session view**, a grid of clips you launch live, scene by scene, and
  the **Arrangement view**, a timeline for whole songs, with automation lanes.
- **Instruments:** a synthesizer, sampler, drum kits with racks of pads, SoundFont (SF2) playback,
  and MPE for expressive controllers.
- **Effects:** EQ, compressor and limiter, reverbs and delays, chorus, flanger, phaser, distortion,
  filters and more, chained into racks with macros.
- **MIDI:** a piano roll, MIDI input and clock, MIDI mapping of any control, and MIDI file import.
- **Plug-ins:** hosts CLAP and VST3 instruments and effects.
- **Audio files:** imports and exports WAV, AIFF, FLAC, Apple Lossless and AAC (M4A), Ogg Vorbis
  and MP3; records audio and MIDI; warps clips to the tempo.
- **Mixing:** sends and return tracks, group tracks, metering, and rendering to a file.
- **Built-in manual:** **Help > Read the AbleCraft Manual**, with search. Also in
  [docs/](docs/README.md) and as a PDF with each release.
- **Demo songs:** **Help > Load 3-Minute Demo Song** plays an original track made only from
  AbleCraft's own instruments (also in [demo/](demo/)).
- **Scripting and AI:** a Script window (View > Script) where you and AI assistants write and run
  the same Luau scripts: a whole edit in one go, one undo step, a trial run that changes nothing.
  Also a local control channel for tests, and an MCP server so AI assistants can build and export
  Sets.

### Screenshots

Taken from AbleCraft itself (`--screenshot`), as it opens (empty) and with the Feature Showcase
Set loaded (written by `ablecraft --make-demo`).

| | Empty | With the Feature Showcase |
|---|---|---|
| Session | ![Session view, empty](docs/images/session-view-empty.png) | ![Session view with the Feature Showcase](docs/images/session-view.png) |
| Arrangement | ![Arrangement view, empty](docs/images/arrangement-view-empty.png) | ![Arrangement view with the Feature Showcase](docs/images/arrangement-view.png) |
| Devices | ![Device area, empty](docs/images/device-chain-empty.png) | ![Device chain: a drum kit and a compressor](docs/images/device-chain.png) |

The browser lists the library, so it looks the same with or without a Set:

![Browser](docs/images/browser.png)

## Download

Get the latest build from [Releases](https://github.com/zolikabakia/AbleCraft/releases/latest):

| System | File | How to install |
|---|---|---|
| Windows 10/11 (64-bit) | `…-windows-x64-setup.exe` | Run it. It installs, or updates an earlier install in place. |
| Windows, no install | `…-windows-x64.exe` | Run it from any folder. |
| macOS (Apple silicon / Intel) | `…-macos-arm64.dmg` / `…-macos-x86_64.dmg` | Open it and drag AbleCraft onto Applications. |
| Linux (x86-64) | `…-x86_64.AppImage` or `…-linux-x86_64.tar.gz` | Make the AppImage executable and run it, or unpack the archive and run `sh install.sh`. |

### ⚠️ Windows and macOS will warn you the first time

The downloads are **not code-signed**. Signing needs a paid certificate (a Windows code-signing
certificate, and Apple's $99-a-year Developer Program for macOS), which this project does not
have yet. The program is the same either way: every release is built by GitHub Actions from the
code in this repository, and its notes name the commit it was built from. But without a
signature, Windows and macOS can't tell who made it, so they warn you:

- **Windows** shows a blue box: *"Windows protected your PC. Microsoft Defender SmartScreen
  prevented an unrecognized app from starting"*, with *Publisher: Unknown publisher*.
  Click **More info**, then **Run anyway**.
- **macOS** says *"AbleCraft" Not Opened: Apple could not verify "AbleCraft" is free of malware*
  (older macOS: *can't be opened because Apple cannot check it for malicious software*).
  Click **Done**, open **System Settings > Privacy & Security**, scroll down and click
  **Open Anyway** next to AbleCraft, then confirm. You only do this once.
  If macOS says the app *"is damaged and can't be opened"*, run this in Terminal, then open it again:
  `xattr -dr com.apple.quarantine /Applications/AbleCraft.app`
- **Linux** shows no warning.

## Starting it

- `ablecraft [Set.ablecraft]` opens AbleCraft, with a Set if one is given.
- On Windows, run the command-line modes below through `ablecraft-cli` (beside `ablecraft.exe`,
  or `AbleCraft-<version>-windows-x64-cli.exe` beside the download): `ablecraft.exe` is a window
  program, which cmd and PowerShell don't wait for, so its output and exit code would be lost.
- `--screenshot picture.png` draws about 120 frames behind your other windows, saves a picture and quits.
- `--stress [report.md]` pushes AbleCraft hard: how big a Set plays in real time, thousands of random edits checked one by one, and a giant Set saved and opened.
- `--mcp [FOLDER]` makes AbleCraft an MCP server (Model Context Protocol, JSON-RPC 2.0 over standard input and output, MCP 2025-06-18) for AI assistants. They can build a Set with AbleCraft's own sounds (tracks, clips and notes, mixing, tempo and key, undo) and save or export it; files are written only inside FOLDER (default: AbleCraft's folder, `MCP`). For Claude Desktop, add to its config: `"ablecraft": {"command": "C:/path/to/ablecraft.exe", "args": ["--mcp"]}`.
- `--control PORT` (or `ABLECRAFT_CONTROL_PORT`; 0 picks a free port) opens a local, token-protected control channel. Scripts and tests can send it clicks, keys and any menu command (`app.command`), read the state, and take pictures. It prints its address, and how to get the token, at start.
- A log is kept in AbleCraft's folder, `logs/ablecraft.log` (the two runs before as `.1` and `.2`), with a crash log beside it.

## Building from source

Needs a recent stable Rust toolchain (edition 2024). Every dependency is in `vendor/`, so it
builds without the internet:

```sh
cargo build --release --offline --locked
cargo run --release
```

More in [BUILDING.md](BUILDING.md), including the Linux and macOS packages.

## How it's built

AbleCraft is built on **[CraftLibs](https://github.com/storytold/craft-libs)** (vendored whole in
`vendor/craft-libs`, pinned at commit `1de28a0` of 31 December 2026, with the egui and winit
forks it pins; the plan is in [docs/CRAFT-LIBS-REFACTOR.md](docs/CRAFT-LIBS-REFACTOR.md)). CraftLibs gives it its audio maths
(FFT, filter designs and the filters' processing, the mixer's pan law, and the effects of
thirteen devices: Phaser, Flanger, Expander / Gate, Maximizer, Ring Mod, Signal Generator, Gain,
Dither, Invert, EQ 1-Band, Trim, Pitch Shifter, Channel EQ), audio, MIDI and SoundFont files, MIDI input
and clock, crash-safe saving, settings, file dialogs, dialogs and tool windows, the browser's
search field, the menu and shortcut commands and the macOS menu bar. Its controls are CraftLibs
components drawn in AbleCraft's own look: the volume faders and every knob (CraftLibs runs their
dragging), the level meters, and the buttons, chips, list rows, dividers and title bar of the
browser, control bar, mixer, device panels and editors (CraftLibs runs their clicks). So screen
readers find each by its name, with its value or whether it is on. The editing surfaces (clips,
notes, lanes, automation) keep their own handling for now: CraftLibs has a clip launcher, a piano
roll and a step lane, with another look and way of editing; moving onto them is on the plan's task list. The devices on CraftLibs' effects keep their controls and saved settings; some
sound a little different, and what changed in the audio maths, by how much and why (and which
devices keep their own design because CraftLibs has no match), is in
[docs/AUDIO-MATHS.md](docs/AUDIO-MATHS.md). The plug-in hosts and the other devices' DSP come from
the SoundCraft crates of [AudioCraft](https://github.com/zolikabakia/AudioCraft). The Script window's
language is Luau, run through `mlua` (CraftLibs has no scripting library yet; the engine,
`src/script.rs`, is kept free of AbleCraft so AudioCraft and later CraftLibs can share it). About 1,650 automated tests
check the engine, files and interface. Credits are in [ATTRIBUTION.md](ATTRIBUTION.md).

## Licence

MIT (see [LICENSE](LICENSE)). The vendored SoundCraft crates and craft-libs are MIT OR
Apache-2.0 (`vendor/SOUNDCRAFT-LICENSE-*`, `vendor/craft-libs/LICENSE-*`), and the Inter font is
OFL-1.1 (`assets/fonts/OFL-Inter.txt`).
