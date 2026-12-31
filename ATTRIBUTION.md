# Attribution

Assets AbleCraft ships that are not its own work.

| Path | Author | Source | Licence | Notes |
|------|--------|--------|---------|-------|
| `assets/fonts/Inter-Regular.ttf` | Rasmus Andersson / The Inter Project Authors | https://github.com/rsms/inter | OFL-1.1 (`assets/fonts/OFL-Inter.txt`) | Interface font of the Craft themes (as in the Craft apps) |
| `assets/fonts/Inter-SemiBold.ttf` | Rasmus Andersson / The Inter Project Authors | https://github.com/rsms/inter | OFL-1.1 (`assets/fonts/OFL-Inter.txt`) | Headings in the Craft themes |
| `assets/fonts/OFL-Inter.txt` | (licence text) | upstream project | — | |
| `vendor/soundcraft-dsp/` | The SoundCraft / AudioCraft project | vendored (same workspace) | MIT OR Apache-2.0 (`vendor/SOUNDCRAFT-LICENSE-*`) | Borrowed instruments and effects. Changed for AbleCraft: a host tuning (`set_tuning`, `set_tuning_table` - a 128-note table, any scale - and `tune_cents` in `src/util.rs`) that the Poly Synth's note pitches and the sampler's key tracking follow; a Sample End control on the sampler (`end`, after its other controls); a sidechain input (`Plugin::sidechain`, a default no-op) that the Compressor and Expander/Gate listen to when given; a Curve choice on the Saturator (`curve`, after its other controls; `sat_curve`); Peak / RMS detection and an Expand mode on the Compressor (`detect`, `expand`, after its other controls) |
| `vendor/soundcraft-clap-host/` | The SoundCraft / AudioCraft project | vendored (same workspace) | MIT OR Apache-2.0 (`vendor/SOUNDCRAFT-LICENSE-*`) | Hosts third-party CLAP plug-ins as ordinary devices (CLAP plug-ins stay third-party works). Changed for AbleCraft: each note-on is followed by a tuning note expression when the host's tuning moves that note (`Event::Tuning`) |
| `vendor/soundcraft-vst3-host/` | The SoundCraft / AudioCraft project | vendored (same workspace) | MIT OR Apache-2.0 (`vendor/SOUNDCRAFT-LICENSE-*`) | Hosts third-party VST3 plug-ins as ordinary devices (VST3 plug-ins stay third-party works). Changed for AbleCraft: each note-on and note-off carries the host's tuning for its note (VST3's own per-note `tuning` field) |
| `vendor/craft-libs/` | The ArtCraft Team and the craft-libs contributors | https://github.com/storytold/craft-libs, commit `1de28a0848355c4c7a7ba0b669bb9d325e2f234a` (2026-12-31) | MIT OR Apache-2.0 (`vendor/craft-libs/LICENSE-*`, `NOTICE`, `licenses/`) | Unchanged copy without its `.git` folder. Linked in (as `path` dependencies): `craft-atomic` (saving), `craft-audio-dsp` (filters, effects, the pan law), `craft-midi` (MIDI files, input, clock), `craft-audio` with `craft-media` and `craft-xml` (reading audio files; writing WAV, AIFF, FLAC, Apple Lossless, AAC, Ogg Vorbis and MP3), `craft-sf2` (SoundFonts), `craft-settings` with `craft-host` and `craft-i18n` (preferences), `craft-browse` (folder listings), `craft-ui-contract` with `craft-window` and `craft-theme` (the interface runtime, `src/craftui.rs`), `craft-keymap` (the command list and shortcuts), `craft-menu` (the macOS menu bar), `craft-dialogs` (file dialogs), `craft-quit` (quitting with unsaved work), `craft-ui` and `craft-ui-panels` (dialogs and tool windows, `src/craftdlg.rs`), `craft-automation` with `craft-control-protocol` (the `--control` channel), `craft-platform` (logs, autosaves, opening files), `craft-mcp-server` and `craft-http-server` (the assistant server). The plan: `docs/CRAFT-LIBS-REFACTOR.md` |
| `vendor/craft-libs/vendor/linesweeper`, `skrifa`, `simplecss`, `usvg`, `kurbo` | Joe Neeman (linesweeper), Google (skrifa), the Linebender and resvg authors (kurbo, simplecss, usvg) | https://github.com/jneem/linesweeper, https://github.com/googlefonts/fontations, https://github.com/linebender (`simplecss`, `resvg`, `kurbo`) | MIT OR Apache-2.0 (their `LICENSE-*`) | craft-libs' own changed copies of these crates (each has a `README.craft.md` that says what changed), built instead of the crates.io ones (`[patch.crates-io]` in `Cargo.toml`), as craft-libs needs. Not changed for AbleCraft |
| `vendor/craft-audio-dsp/` | The ArtCraft Team and the craft-libs contributors (with code from FilmCraft and SoundCraft, see its `NOTICE`) | craft-libs `crates/audio-dsp` at the same commit | MIT OR Apache-2.0 (its `LICENSE-*`) | Changed for AbleCraft (`VENDORED.md`): renamed `craft-audio-dsp-fft`, its `fft` module made public and the workspace fields written out. Gives AbleCraft its FFT (`src/fft.rs`) only; the filters, effects and helpers come from the upstream crate in `vendor/craft-libs` |
| `src/fft.rs`, `src/files.rs` (parts) | The person's AudioCraft (MIT) | AudioCraft-CraftLibs `src/fft.rs`, `audio::write_atomic` | MIT | Borrowed and adapted |
| `vendor/crates/luau0-src/` | Roblox Corporation (Luau), Lua.org, PUC-Rio (Lua), Aleksandr Orlenko (the crate) | https://github.com/luau-lang/luau through crates.io `luau0-src` 0.24.1+luau748 | MIT (its `LICENSE`) | Luau, the language of the Script window (`src/script.rs`, #1045): its C++ source, built into AbleCraft with each system's C++ compiler. Unchanged |
| `vendor/crates/mlua/`, `vendor/crates/mlua-sys/` | Aleksandr Orlenko and the mlua contributors | https://github.com/mlua-rs/mlua through crates.io (0.12.3, 0.14.0) | MIT (their `LICENSE`) | Runs Luau from Rust: the sandbox, the interrupt that stops an endless loop, the memory limit. Unchanged; with them came `maybe-dangling` 0.1.2 (Zlib OR MIT OR Apache-2.0) and `bstr` 1.14.0 (MIT OR Apache-2.0) |
| `tests/golden/demo-set.json` | AbleCraft (generated) | `ABLECRAFT_WRITE_GOLDEN=1 cargo test golden` | MIT | A summary of the whole demo Set rendered on Windows; Linux renders are compared with it |
| `tests/golden/devices.json` | AbleCraft (generated) | `ABLECRAFT_WRITE_GOLDEN=1 cargo test golden` | MIT | What AbleCraft's own devices made of a fixed test signal before the audio maths moved |

Icons: `src/icons.rs` borrows AudioCraft's `lucide.rs` path reader and drawing code (MIT, the
person's own app), and its metronome, follow and folder shapes; the other icons are AbleCraft's
own line drawings on the same 24-unit grid.

Theme colours: the AudioCraft, PhotoCraft and VectorCraft colour schemes come from those apps
(MIT OR Apache-2.0), as do the Craft look's corner radii, spacing and shadows. Audio files are
read and written by craft-libs' `craft-audio` (above), and file dialogs come from
`craft-dialogs`. flacenc, symphonia, rfd, hound and AbleCraft's own earlier MP3 encoder are no
longer part of the program; hound and rustfft remain, for tests only, as independent references.

The window and drawing library is storytold's fork of egui (egui 0.37 with additions, MIT OR
Apache-2.0, https://github.com/storytold/egui at `1934b169`) and of winit (Apache-2.0,
https://github.com/storytold/winit at `b760984a`): the revisions craft-libs pins, so AbleCraft and
the craft-libs interface crates share one egui. Their sources are in `vendor/crates` with the other
third-party crates.
