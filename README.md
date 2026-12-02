# AbleCraft

A clip and timeline based music workstation written in pure Rust (eframe/egui, no web views).
It has Session and Arrangement views, built-in instruments and audio effects, MIDI input and
MIDI mapping, CLAP and VST3 plug-in hosting, and audio import and export (WAV, AIFF, FLAC,
Apple Lossless and AAC in M4A, Ogg Vorbis, MP3).

> **Status:** work in progress.

> **Notice:** AbleCraft is built on the CraftLibs library (storytold/craft-libs, commit `6c74844`,
> in `vendor/craft-libs`), as planned in [docs/CRAFT-LIBS-REFACTOR.md](docs/CRAFT-LIBS-REFACTOR.md).
> Moved onto it so far:
>
> - **Sound:** the FFT and filter designs, audio files (read and written), MIDI files, MIDI input and clock, SoundFonts.
> - **Files:** crash-safe saving, settings (`config.toml`), folder listings.
> - **Interface:** the command list behind the menus and shortcuts, file dialogs, every dialog and tool window, quitting, and the macOS menu bar.
> - **Scripting:** a control channel for scripts and tests (`--control`).
>
> AbleCraft keeps its own look and sound; what changed in the audio maths, and why, is in
> [docs/AUDIO-MATHS.md](docs/AUDIO-MATHS.md). AbleCraft borrows the SoundCraft crates
> (`vendor/soundcraft-dsp`, `vendor/soundcraft-clap-host`, `vendor/soundcraft-vst3-host`) from
> [AudioCraft](https://github.com/zolikabakia/AudioCraft). See [ATTRIBUTION.md](ATTRIBUTION.md).

## Starting it

- `ablecraft [Set.ablecraft]` opens AbleCraft, with a Set if one is given.
- `--screenshot picture.png` draws about 120 frames behind your other windows, saves a picture and quits.
- **Help > Load 3-Minute Demo Song**: an original 3:00 track (A minor, 128 BPM, eight sections, also playable scene by scene) made only from AbleCraft's own instruments. A ready-made render is `demo/AbleCraft 3-Minute Demo.m4a`; `--make-demo3 DIR` writes the Set and a fresh render, and `--demo3 --export song.wav` renders it to any format.
- `--stress [report.md]` pushes AbleCraft hard: how big a Set plays in real time, thousands of random edits checked one by one, and a giant Set saved and opened.
- `--mcp [FOLDER]` makes AbleCraft an MCP server (Model Context Protocol, JSON-RPC 2.0 over standard input and output, MCP 2025-06-18) for AI assistants. They can build a Set with AbleCraft's own sounds (tracks, clips and notes, mixing, tempo and key, undo) and save or export it; files are written only inside FOLDER (default: AbleCraft's folder, `MCP`). For Claude Desktop, add to its config: `"ablecraft": {"command": "C:/path/to/ablecraft.exe", "args": ["--mcp"]}`.
- A log is kept in AbleCraft's folder, `logs/ablecraft.log` (the two runs before as `.1` and `.2`), with a crash log beside it.
- `--control PORT` (or `ABLECRAFT_CONTROL_PORT`; 0 picks a free port) opens a local, token-protected control channel. Scripts and tests can send it clicks, keys and any menu command (`app.command`), read the state, and take pictures. It prints its address, and how to get the token, at start.

## Build

Needs a recent stable Rust toolchain (edition 2024).

```sh
cargo run --release
```

## Licence

MIT (see [LICENSE](LICENSE)). The vendored SoundCraft crates and craft-libs are MIT OR
Apache-2.0 (`vendor/SOUNDCRAFT-LICENSE-*`, `vendor/craft-libs/LICENSE-*`), and the Inter font is
OFL-1.1 (`assets/fonts/OFL-Inter.txt`).