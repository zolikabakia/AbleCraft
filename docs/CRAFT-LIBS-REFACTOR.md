# Moving AbleCraft onto craft-libs: the plan and the list

Written 2026-11-29. A developer document (not a manual chapter: `src/docs.rs` does not build it in).

## 0. Where things stand

| | |
|---|---|
| Library | **craft-libs** (storytold/craft-libs, "Rust libraries for the Craft Apps", © the ArtCraft Team and the craft-libs contributors, MIT OR Apache-2.0) |
| Copy | `vendor/craft-libs`: the whole workspace (its `Cargo.toml`, licences, `crates/`, `vendor/`, `docs/`), shallow-cloned from GitHub `main` without its `.git` folder |
| Commit | `1de28a0848355c4c7a7ba0b669bb9d325e2f234a` (2026-12-31 20:22 UTC, "Merge pull request #13342 from dotCooCoo/fix/free-wheel-still-pointer"), 316 crates. Repinned 2026-12-31 from `511f4e87a8496798bc666d0bc806b09ba6c2ec20` (2026-12-23 04:31 UTC, 279 crates), itself repinned 2026-12-23 from `0f80623815ed309a4d5931ba722940bbf64dcf93` (2026-12-22 04:52 UTC, "Merge pull request #10449 from dotCooCoo/windows4/aep-guide-document-links", 278 crates), itself repinned 2026-12-22 from `d3625865919f5d5737c812bca7faf667d1168bc5` (2026-12-13, 261 crates), itself repinned 2026-12-13 from `6c7484457b6a65b8f7103bc3415ff5b43f4c415b` (2026-11-29, 248 crates) |
| Rust | craft-libs needs 1.95 or newer; this machine has 1.99.1 |
| egui | craft-libs pins **storytold's egui fork at `1934b169…`** and its winit fork at `b760984a…` in its own `[patch.crates-io]`; AbleCraft's `Cargo.toml` pins the same two (before 2026-12-31: `3825167f…` and `60d49bec…`; before 2026-12-22: egui `dab3e05b…`; before 2026-12-13: `14c39fed…` and `a517b384…`) |
| The repin of 2026-12-31 | The whole workspace replaced (no `.git`), from exactly the commit above, 6,939 commits further. 37 crates more: `artcraft-account`, `artcraft-ui`, `barcode`, `ci-root`, `cpio`, `cutout`, `font-instructions`, `guard`, `haptics`, `http-log`, `http-server`, `iso9660`, `libvirt-xml`, `material-document`, `material-nodes`, `memory`, `model-list`, `model-store`, `native-crash`, `osinfo`, `ovf`, `owner-only`, `plugin-ui`, `problem-report`, `qcow2`, `qmp`, `rfb`, `runner`, `scanner`, `ui-contract-tests`, `unix-connect`, `vbox`, `vdi`, `vhd`, `vmdk`, `vmx`, `vt100` (what they mean for AbleCraft: the end of the task list). The egui and winit pins moved (`1934b169`, `b760984a`): fixes for Korean and Persian typing, textures of floating windows, window levels on X11 and the focus cache. New: craft-libs now builds on five third-party crates it changed itself (`linesweeper`, `skrifa`, `simplecss`, `usvg`, `kurbo` in its `vendor/`); Cargo takes a `[patch]` only from the workspace being built, so AbleCraft's `Cargo.toml` names the same five (`craft-pathops` does not compile without its `linesweeper`), and they left `vendor/crates`. The lock file gained craft-libs' `craft-font-instructions`, `craft-http-log`, `craft-owner-only`, `craft-png` and `craft-skrifa`, and `exacl` (access lists on macOS); `zbus` and `zvariant` moved by a patch version; 627 crates in `vendor/crates` now. No API change reached AbleCraft: `src/` is unchanged, the golden sound and theme tests pass, and the screenshots of every view and dialog are the same. The Rust needed stays 1.95. What behaves otherwise on purpose: a settings file cut off by a crash is restored from its backup instead of starting on the defaults; AltGr counts as Ctrl+Alt outside text fields on Windows; Cmd, Ctrl or Alt pressed while a trackpad scroll coasts no longer turns it into a zoom; a day's crash log is held to two files of 512 KiB, without the paths; menus and dialogs in windows of their own have no black corners on Windows. Upstream's FFT is still `pub(crate)`, so `vendor/craft-audio-dsp` stays |
| The repin of 2026-12-23 | The whole workspace replaced (no `.git`), the egui (`3825167f`) and winit (`60d49bec`) pins unchanged, `cargo vendor` run. One crate more in craft-libs (`font-marks`); the lock file gained 11 packages - craft-libs' own `craft-font-cmap` and, in `vendor/crates` (626 crates there now), `jiff` (with `jiff-core`, `jiff-static`), `time` (with `time-core`, `deranged`, `num-conv`, `powerfmt`, `num_threads`) and `winx`, which craft-i18n and craft-libs' file crates use now. No API change reached AbleCraft: the build, clippy and all 1,060 tests pass, the golden sound and theme tests included. `crates/audio-dsp` is the same as at `0f80623` (only `vendor/craft-audio-dsp`'s two FFT lines differ), and its `fft` is still `pub(crate)` |
| The repin of 2026-12-22 | Done the same way as the one below: the whole workspace replaced (no `.git`), the egui pin moved to `3825167f` (37 commits: right-to-left menus, screenshot fixes, owned and modal windows on Windows; the winit pin did not move), `cargo vendor` run. The lock file gained 4 packages: craft-libs' own `craft-theme-store` (in `vendor/craft-libs`) and `core_detect`, `encoding_rs` and `multiversion_no_op` (in `vendor/crates`, 616 crates there now). craft-libs now also patches crates of its own in its `vendor/` (`krilla`, `hayro*`, `vello_*`, `skrifa`, `kurbo`); AbleCraft uses none of them, so its `[patch]` does not repeat them. Two API changes reached AbleCraft: craft-keymap's `Trigger` is now keys or a click (`src/menubar.rs` takes `single_chord()`: a menu row shows one key press), and craft-theme split `accent.solid` into `accent.indicator` and `accent.fill`, and `text.on_accent` into `text.on_accent_indicator` and `text.on_accent_fill` (`src/craftui.rs` gives both halves the old colour; without that the theme file would not parse and the craft widgets would fall back to craft-ui's own colours - `craftui::tests::every_theme_makes_a_craft_theme` caught it). Nothing changes on purpose: the build, clippy and all 976 tests pass, the golden sound and theme tests included. Upstream's FFT is still private (`pub(crate) mod fft`), so `vendor/craft-audio-dsp` stays |
| The repin of 2026-12-13 | The whole workspace replaced (no `.git`); the egui and winit pins moved with it; the lock file gained 21 packages - craft-libs' own `craft-geom`, `craft-pathops`, `craft-texture` and `craft-jsonrpc` (in `vendor/craft-libs`) and 17 that `cargo vendor` put in `vendor/crates` (file watching `notify`, `sysinfo`, `brotli` and their dependencies; 613 crates there now) - and dropped 5 (`vectorcraft-geom`, `vectorcraft-pathops`, `block`, `core-graphics2`, `wayland-protocols-plasma`), so the vectorcraft git source left `.cargo/config.toml`. One API change reached AbleCraft: craft-settings' `LegacyFile` takes a list of paths and parses one slot per path (`src/prefs.rs`). Nothing changes on purpose: the build, clippy and all 794 tests pass, the golden sound and theme tests included. `vendor/craft-audio-dsp` (the copy with its FFT made public) stays at `6c74844`: upstream's FFT is still private |
| The worked example | `F:\Claude_Stuff\AudioCraft-CraftLibs\app` (the person's AudioCraft, already moved onto craft-libs at `1f5cb949`): its `docs/CRAFT-LIBS.md` (steps 1-9), `docs/CRAFT-UI-AUDIT.md` and `docs/CRAFT-UI-TODO.md`. AbleCraft borrows its approach and, where the code fits, its code (it is the person's own MIT project) |
| AbleCraft today | 57,800 lines in 57 modules, 290 tests, eframe/egui 0.37 from crates.io (glow, wgpu available), offline build from `vendor/crates` (512 crates). It does **not** use craft-libs yet |

**The person's decision (asked 2026-11-29):** keep AbleCraft's look and sound; craft-libs goes in
mostly under the hood, as in AudioCraft. So:

- Nothing that changes how a Set *sounds* is switched without a golden test proving it is the same,
  or a note in this file saying what changed and why (AudioCraft's `COMPARISON.md` pattern).
- Craft widgets may replace AbleCraft's hand-drawn ones only when they are drawn in AbleCraft's
  colours (a craft theme file made from `theme.rs`, AudioCraft step 9) and the screenshot still
  matches the reference pictures. The control bar, session grid, arrangement lanes, device
  panels, knobs, faders and meters stay AbleCraft's own drawing.
- Saved Sets (`.ablecraft`), presets, the library and `Preferences.json` keep opening. Any change
  of file format comes with a reader for the old one and a test.

### What builds today (the phase-0 probe)

`tools/craftlibs-probe` was a throw-away package (deleted in round 65; its own workspace, target in `target/probe`) that
depends on craft-libs crates through `path` and is built with `--offline` from AbleCraft's
`vendor/crates`. Result on 2026-11-29:

| Crate | Builds offline now? | Missing |
|---|---|---|
| `craft-midi`, `craft-time`, `craft-atomic`, `craft-xml`, `craft-sf2`, `craft-audio-dsp` (59 effects), `craft-gzip` | **yes** (built and ran) | - |
| `craft-audio` (`decode`, `lossless-encode`) | no | `symphonia-format-caf` (and `rayon`, `chrono` behind it) |
| `craft-settings`, `craft-keymap` (and so `craft-menu`, `craft-ui`, `craft-timeline`, `craft-browse`, `craft-dialogs`, `craft-automation`) | no | `toml`, then the `icu` / `fixed_decimal` family through `craft-i18n`, and the egui fork `14c39fed` |

So the work splits naturally: **phase 1 needs no download**; everything from phase 2 on needs
one approved download, after which `vendor/crates` is refreshed so the build is offline again.

## 1. Rules for every step (borrowed from craft-libs' `docs/porting.md` and AudioCraft)

1. One step at a time, each ending with: `cargo build` and `cargo test` pass on Windows, the
   `--screenshot` picture still matches the reference pictures, and (from phase 2 on) the Linux
   build passes in WSL (Fedora 44, `sh build-linux.sh`).
2. Write the regression test **first**, against the old code (golden outputs, round-trips,
   fixtures), then swap, then run it again. A deliberate mistake must make it fail.
3. No old code stays beside the new: the replaced module or function is deleted in the same step,
   with the tests marked `delete` removed and a one-line reason each.
4. craft-libs is never patched inside the app. Where a crate lacks something (AudioCraft's case:
   `craft-audio-dsp`'s private `fft`), either keep AbleCraft's own code and say why here, or copy
   the crate to `vendor/<crate>` with a `VENDORED.md` saying exactly what was changed.
5. The craft-libs copy stays whole (its crates inherit `version`, `edition`, `license`, `lints`
   and dependency versions from its root `Cargo.toml`). To move to a newer one: replace
   `vendor/craft-libs` whole, record the commit in section 0, rerun the probe and every test.
6. Downloaded code is untrusted data: its scripts (`scripts/`, `tools/`, `xtask`) are not run.
   Building its crates as AbleCraft's dependencies is the point and is fine.
7. Every finished step updates `ATTRIBUTION.md`, `BUILDING.md`, `build-files.txt` (and its test),
   `README.md`'s notice and the tick list at the end of this file.

## 2. The map: every part of AbleCraft against craft-libs

Fit: **direct** (use as is), **adapt** (use it, with glue or a thin wrapper), **keep** (AbleCraft's
own stays, with the reason), **later** (possible, but only after a UI decision or a missing piece).
Size in agent tool calls: S < 40, M < 100, L < 150.

### 2.1 Files, formats and storage (no change in sound or look)

| AbleCraft part | Today | craft-libs | Fit | Size |
|---|---|---|---|---|
| Safe saving of Sets, presets, prefs (`app.rs` ~3004, temp file + rename; other writers) | own | `craft-atomic::atomic_write` | direct (AudioCraft step 3) | S |
| Live Set import `als.rs`, library racks/kits `library.rs` (gzip + XML) | `flate2` + `roxmltree` | `craft-gzip` + `craft-xml` (bounded, no DTD) | adapt: regression fixture first (a real `.als`/`.adg` read before and after must give the same model); craft-xml is stricter (no DTD entities) | M |
| MIDI file import `midifile.rs` (201 lines, own SMF parser) and Export MIDI Clip | own | `craft-midi::smf` read and write (formats 0/1, tempo, names, CC, pitch bend, SysEx) | direct: AbleCraft's own parser is deleted; ticks converted to beats at the boundary. Gains CC/pitch-bend import and a writer | S-M |
| MIDI input message decoding (`midi_in.rs`) | own byte matching over `midir` | `craft-midi::live` (decoding) | adapt: `midir` stays for the ports (craft-libs has no port access) | S |
| MIDI clock out/in, Song Position (`netsync.rs`, `midi_out.rs` sync) | own | `craft-midi::sync` (Clock/Start/Continue/Stop/SPP wire messages) | adapt: wire format only; scheduling stays AbleCraft's | S |
| SoundFont support (none today; SFZ only in `sfz.rs`) | - | `craft-sf2` | new feature: `.sf2` dropped on the Multi Sampler becomes zones, like `sfz.rs` does | M |
| Audio file reading (WAV via `hound`, MP3/FLAC/OGG/AIFF/M4A via `symphonia`) in `engine.rs`, `model.rs`, `dialogs.rs`, `library.rs`, `sfz.rs` | `hound`, `symphonia` | `craft-audio` `decode` | adapt (AudioCraft step 1): one `audio_io` module wraps it; `hound` stays a dev-dependency for independent test files. Gains CAF, Opus, exact AAC length (priming trimmed) | M |
| Audio export WAV / AIFF / FLAC (`engine.rs`, `flacenc`) | `hound`, `flacenc` | `craft-audio` `lossless-encode` | adapt: bit-exact round-trip tests first; FLAC no longer pads the last block; WAV header becomes plain PCM (AudioCraft notes both) | M |
| MP3 export `mp3enc.rs` (572 lines, own encoder) | own | `craft-audio` MP3 encoder | adapt, optional: an exported file, not a device's sound; compare loudness and length; delete `mp3enc.rs` only if the craft encoder is at least as good | S-M |
| Preferences `prefs.rs` (`Preferences.json`) | `serde_json` | `craft-settings` (`config.toml`, backup, damaged-file recovery, migrations, portable mode) | adapt: a migration reads the old `Preferences.json` once; needs the phase-2 download | M |
| Plug-in list cache `plugins.rs` (`plugin-list.json`) | own JSON | `craft-settings` section, or keep | keep for now (a cache, not a setting) | - |
| Sets (`.ablecraft`, `serde_json`) | own | none (craft-libs has no DAW document) | keep: the document stays AbleCraft's; only its writing goes through `craft-atomic` | - |

### 2.2 Sound engine (sound must stay the same)

| AbleCraft part | Today | craft-libs | Fit | Size |
|---|---|---|---|---|
| Built-in effects `fx.rs`..`fx5.rs`, `oversample.rs`, `devview.rs` curves | own + `soundcraft-dsp` | `craft-audio-dsp` (59 effects, other designs and ids) | **moved** where craft-audio-dsp has a matching effect (the person, 2026-12-23: `src/craftfx.rs`, the device keeping its own controls and saved keys); the rest kept, each with its reason in `docs/AUDIO-MATHS.md`, "What did not move" | M |
| Biquad design inside `vendor/soundcraft-dsp` | own RBJ | `craft_audio_dsp::biquad::Coeffs::design` | adapt (AudioCraft step 2: same formulas, golden outputs unchanged); golden test of every device first | M |
| Unused parts of `vendor/soundcraft-dsp` (`offline`, `meter`, `spectrum`, `pitch_detect`, `pan`) | vendored | - | remove what AbleCraft never calls, as AudioCraft did (check each with a grep) | S |
| FFT (`rustfft` in `convert.rs`, `convo.rs`, `devview.rs`, `fx4.rs`, `stems.rs`) | `rustfft` | `craft-audio-dsp`'s `fft` is `pub(crate)` | keep `rustfft`, **or** borrow AudioCraft's `vendor/craft-audio-dsp` (fft made public, `VENDORED.md`) + its `src/fft.rs` wrapper, with a test that the transforms match. Decide in phase 3 | M |
| Instruments `inst.rs`, `inst/duo.rs`, `grain.rs`, `multisamp.rs`, `drumsamp.rs`, `cycleblend.rs`, `convo.rs` | own | none comparable | keep | - |
| Tempo, beats, launch quantization (`model.rs` `f64` beats, `controlbar.rs`) | own | `craft-time` (`Tick`, exact rationals; `soundcraft::TempoMap`, grids) | adapt at the edges only: MIDI import/export, SMPTE/time displays, export lengths. The model keeps `f64` beats (changing it would touch every saved Set) | S-M |
| Hosted plug-ins `plugins.rs`, `glkeep.rs` | `soundcraft-clap-host`, `soundcraft-vst3-host` | none in craft-libs | keep | - |
| Analysis `convert.rs`, `stems.rs`, `follow.rs` | own | none | keep | - |

### 2.3 Interface plumbing (look stays AbleCraft's)

| AbleCraft part | Today | craft-libs | Fit | Size |
|---|---|---|---|---|
| egui itself | crates.io 0.37 | storytold egui fork `14c39fed` + winit fork (craft-ui needs them) | adapt: `[patch.crates-io]` in `Cargo.toml` with craft-libs' exact revisions; vendor them into `vendor/crates` (AudioCraft's `.cargo/config.toml` shows the `[source."git+…"]` entries). Every AbleCraft panel must compile and look the same against the fork | M |
| Runtime | none | `craft_ui::install`, root env fed from `raw_input_hook`, `focus::host_canvas` for the session grid / arrangement / clip editor so Escape, Enter, arrows and Space still reach AbleCraft | adapt (AudioCraft steps 7-8, including its two fixes: Escape via `runtime::keys::escape_mods`, and the harness calling `raw_input_hook`) | M |
| Theme | `theme.rs` (AbleCraft look first, plus the Craft schemes) | `craft-theme` tokens | adapt: `theme::craft_theme_json()` writes a craft theme from AbleCraft's current colours (borrow AudioCraft's `theme.rs` code); every AbleCraft theme parses in a test | M |
| Fonts | Inter (OFL) | craft-ui `UiFonts` + `I18nScripts` | adapt: same faces for craft and own widgets; glyph test borrowed from AudioCraft (`every_symbol_in_the_ui_strings_has_a_glyph`) | S |
| Keyboard shortcuts (`app.rs` key handling, `actions.rs`, `dialogs.rs` shortcut list) | own | `craft-keymap` (command catalog, chords, conflicts, user overrides) | adapt: one command catalog (id, label, menu path, default chord) that menus, shortcuts and the Keyboard Shortcuts window read; same default keys | L (split: catalog, key routing, the shortcuts window) |
| Menu bar and menus (`menus.rs`, drawn to match the reference File/Edit/Create/View/Options/Navigate/Playback/Help pictures) | own drawing | `craft-menu` (layout per platform, native macOS bar, shortcuts from the keymap) | adapt **only** the model and macOS native bar; the in-window bar keeps AbleCraft's drawing (AudioCraft's `cmenu` approach: craft rows drawn in AbleCraft colours, checked against the reference menu pictures) | M |
| Right-click menus (clip, track, device, main) | own | craft context menus via the same `cmenu`-style wrapper | adapt, picture-checked against the reference right-click pictures | M |
| File dialogs (`rfd` in 7 modules) | blocking `rfd` 0.18 | `craft-dialogs` (queued, answered a frame later; `SaveFlow`) | adapt: one `files` module; every caller becomes "ask, then act when answered"; check that craft-dialogs and AbleCraft agree on one `rfd` version | M |
| Unsaved-changes on quit, macOS Quit | own save prompt | `craft-quit` | adapt | S |
| Dialogs (`dialogs.rs`: preferences, export, rename, about, notices) | own windows | craft-ui `DialogFrame`, `FieldGroup`, fields | adapt dialog by dialog in AbleCraft colours (AudioCraft CRAFT-UI-TODO section 1-2 order: simple forms first, Preferences last) | L (split) |
| Browser (left panel) `browser.rs`, `library.rs` places | own | `craft-browse` (places, lazy folder cache, file watch, link monitor) | adapt the data side (places, folder listings, missing-sample links); the panel's drawing stays AbleCraft's | M |
| Missing samples / relink | own | `craft-browse::ui::relink` `RelinkDialog`, `craft-docpath` | later: after the dialogs move | M |
| Undo history `actions.rs` window | own | `craft-shared-vec` (cheap undo snapshots), craft-ui list | measured in round 15 (about 42 KB a step): not needed | M |
| Help / manual `help.rs`, `docs.rs` | own Markdown | craft `markdown` crate | later, optional | S |
| Screenshot and test driving (`--screenshot` in `main.rs`) | own | `craft-automation` (control channel, `ui.screenshot`, synthetic input) | adapt: keep `--screenshot`, add `--control <PORT>` for scripted before/after pictures (porting.md 6.4) | M |
| Translations | none (English) | `craft-i18n` | later (comes with craft-ui anyway) | - |
| Arrangement timeline `arrange.rs`, clip editor `detail.rs`, `clippanel.rs` | own drawing | `craft-timeline` core (`TimeView` zoom/scroll map, `PlaybackClock`, `Follow`, snapping rules, markers) | checked in round 15: seconds-based, AbleCraft is beat-based, so kept own | L |
| Session grid `session.rs`, control bar `controlbar.rs`, widgets `widgets.rs`, icons `icons.rs`, device views `devview.rs`, `kitview.rs`, `rackview.rs`, `zoneview.rs`, `mpe.rs` | own drawing | none comparable | keep (they are what the reference pictures show) | - |
| Control surfaces `surface.rs` (Mackie Control), `netsync.rs` network tempo | own | `craft-control-protocol`? (not checked yet) | keep: checked in round 15, already under craft-automation; neither file speaks it | S |

## 3. The phases, in order

Each phase lists its steps; each step's **done when** is checked before the next starts.

### Phase 0 - groundwork (done 2026-11-29, this turn)
- [x] Download the newest craft-libs into `vendor/craft-libs`, commit recorded (section 0).
- [x] Probe: which crates build offline today (section 0 table).
- [x] This plan, with the person's look-and-sound decision.
- [x] Baseline on both systems before any change: Windows `cargo test` 290 passed; WSL Fedora 44
  (Rust 1.100) `build-linux.sh` built in 2 min 24 s and `cargo test --release` 291 passed. The
  first Linux try found `vendor/crates/cc/src/target/` missing (4 files; Windows only built from
  its cache). Restored from Cargo's cache (checksums match), and the new test
  `every_vendored_crate_is_whole` now catches any vendored crate missing a file.
- [ ] Phase-0 follow-up: decide with the person whether to approve the one download that phase 2
  needs (the egui/winit forks at craft-libs' revisions, `toml`, the `icu` family, `rayon`,
  `chrono`, `symphonia-format-caf`), and refresh `vendor/crates` with it.

### Phase 1 - safe, offline, no visible change (needs nothing downloaded)
1. **craft-atomic** for every file AbleCraft writes. Done when: a test proves a replaced Set holds
   the new bytes, no staging file is left, a missing folder is a clear error (AudioCraft's
   `saving_replaces_a_file_whole_or_not_at_all`, borrowed). S
2. **craft-midi** replaces `midifile.rs`; Export MIDI Clip writes through it. Done when: the old
   tests (`a_written_clip_reads_back`, `running_status_channels_and_names_are_read`) pass on the
   new code, a fixture `.mid` gives the same notes as before, `midifile.rs` is deleted. S-M
3. **craft-midi::live / sync** decode MIDI input and clock messages. Done when: a table test of
   raw bytes to AbleCraft events matches the old decoding. S
4. **craft-gzip + craft-xml** replace `flate2` + `roxmltree` in `als.rs` and `library.rs`. Done
   when: a golden JSON of what the old reader made of fixture `.als`/`.adg` files matches the new
   one, damaged files are refused with a message, `roxmltree` and direct `flate2` leave
   `Cargo.toml`. M
5. **craft-time** at the edges (MIDI tick conversion, time readouts, export lengths). Done when:
   round-trip tests at 44.1/48/96 kHz show no drift over a 10-minute Set. S
6. **craft-sf2**: SoundFont files open in the Multi Sampler. Done when: a fixture `.sf2` (built
   with craft-sf2's own `fixture` feature in a test) becomes zones with the right keys, loops and
   tuning. M
7. **craft-audio-dsp biquad design** inside `vendor/soundcraft-dsp`, and removal of its unused
   modules. Done when: a golden-output test of every built-in device (recorded before the change)
   passes within 2e-4. M

### Phase 2 - the shared foundation (needs the approved download)
1. Refresh `vendor/crates` with craft-libs' forks and crates; `.cargo/config.toml` gets the git
   source entries; offline build on Windows **and** WSL Linux. Done when: `cargo build --offline
   --locked` works on a copy of `app/` with an empty Cargo home, on both. M
2. Move AbleCraft onto the egui fork (`[patch.crates-io]`). Done when: every screen looks the same
   (`--screenshot` before/after compared), all tests pass. M
3. **craft-audio** for reading and writing audio files (one `audio_io` module). Done when:
   AudioCraft's codec tests, borrowed and adapted, pass (exact WAV/AIFF/FLAC round-trips, AAC
   length, damaged files); `hound` is dev-only, `flacenc` and direct `symphonia` are gone. M
4. **craft-settings** for Preferences with a one-time migration from `Preferences.json`. Done
   when: an old `Preferences.json` fixture loads into the same settings; a damaged file is moved
   aside, not lost. M

### Phase 3 - the craft-ui runtime, invisible
1. `craft_ui::install`, root env in `raw_input_hook`, canvas focus for session / arrangement /
   clip editor. Done when: harness tests (with `raw_input_hook`) show Escape, Enter, arrows, Space,
   Tab and the computer-keyboard piano reach AbleCraft as before. M
2. AbleCraft colours as a craft theme (`craft_theme_json`), fonts and glyph test. Done when: every
   theme parses; the glyph test passes. S-M
3. FFT decision (keep `rustfft`, or borrow AudioCraft's public-fft copy). Done when: written here
   with the reason. S

### Phase 4 - commands, shortcuts and menus
1. One command catalog on **craft-keymap** (every menu entry and shortcut). Done when: a test
   lists every default chord and finds no conflict; the Keyboard Shortcuts window reads it. L
2. Menus built from the catalog through **craft-menu**; in-window bar drawn in AbleCraft's style;
   native menu bar on macOS. Done when: each menu matches its reference picture (File, Edit,
   Create, View, Options, Navigate, Playback, Help). M
3. Right-click menus through the same wrapper. Done when: they match the reference right-click
   pictures (main, clips, device). M

### Phase 5 - dialogs and files
1. **craft-dialogs** for every file dialog (queued). Done when: open, save, save-as, export, add
   sample, collect files all work with the frame-later answer; one `rfd` version in the lock. M
2. **craft-quit** for unsaved changes on close. S
3. Dialogs onto craft `DialogFrame` in AbleCraft colours, simplest first (rename, notices, about,
   export, then Preferences). Done when: each dialog's before/after picture is written to
   `compare/` and judged. L (split into 3)

### Phase 6 - browser, automation and the rest
1. **craft-browse** data side under the browser (places, lazy folders, file watch, missing
   samples). M
2. **craft-automation** control channel (`--control`), scripted before/after pictures for every
   state used in these checks. M
3. Look at `craft-control-protocol`, `craft-shared-vec`, `craft-timeline`'s core and
   `craft-markdown` once each; adopt only what deletes AbleCraft code without changing behaviour.
   S each

### Phase 7 - clean-up and release
1. Delete every replaced module and dependency; `cargo tree` shows no duplicate egui, rfd or
   symphonia. S
2. Full test run, Windows and WSL Linux, a Set rendered to WAV and compared to the one rendered
   before phase 1 (same samples, or the differences listed here). M
3. README notice, ATTRIBUTION, BUILDING, `build-files.txt`, the manual's credits. S

## 4. Risks

| Risk | What we do |
|---|---|
| The egui fork changes how AbleCraft draws or handles input | Before/after screenshots of every view; harness tests with `raw_input_hook` (AudioCraft's two step-8 faults are known in advance) |
| craft-ui's runtime takes keys (Escape, Space) before AbleCraft | Canvas focus declared each pass; key tests |
| A craft crate is stricter (XML DTDs, bounded sizes) and refuses old files | Fixtures of real files first; the limits are raised only through the crate's own options |
| Sound changes sneak in | Golden-output tests of every device before any DSP step |
| The offline build breaks on another machine | The empty-Cargo-home copy test from `BUILDING.md`, every phase |
| craft-libs moves fast (pushed many times a day) | Pin one commit; repin on purpose only (rule 5) |
| Size: `vendor/craft-libs` is ~120 MB (its own `vendor/` and `docs/` included) | Keep it whole for now (inheritance); once the used crates are known, `build-files.txt` may pack only those crates plus the root `Cargo.toml` and licences, checked by the packing test |

## 5. The tick list

Progress: **100 %** (round 65, 2026-12-02): 36 steps done, 0 to go. The unused files listed under "old code and dependencies removed" were deleted in round 65, when the person asked to remove what isn't needed (a done step
counts 1, a half-done one 1/2; recounted every round).

Phase 0 - groundwork
- [x] craft-libs downloaded (6c74844) and recorded
- [x] offline probe
- [x] plan written, look-and-sound decision recorded
- [x] baseline: Windows and WSL Linux build and pass every test (cc's lost files restored)
- [x] download for phase 2 (allowed by the person "if truly needed", 2026-11-29): done in round 3 for craft-settings (37 crates: the ICU family, toml, chrono, dirs and their helpers) and the egui/winit forks (11 packages from git); vendored, so the build is offline again

Phase 1 - offline, no visible change
- [x] safe saving (craft-atomic): every Set, preset, kit, setting and export (`src/files.rs`, test)
- [x] MIDI files (craft-midi): import and Export MIDI Clip; `midifile.rs` is now only the mapping onto AbleCraft's notes (old tests pass, one new)
- [x] MIDI input and clock decoding, and the clock AbleCraft sends (craft-midi live/sync)
- [x] Live Set and rack import (craft-xml): decided in round 20 to keep `als.rs` on roxmltree and flate2. Both are already in the build through craft-libs itself: craft-svg, under the interface runtime, uses roxmltree 0.21 (AbleCraft moved to the same version in round 16) and flate2. So moving would remove no library. It would only rewrite the 2,000-line importer onto craft-xml's owned tree, which has no parent links (`als.rs` walks up the tree), and craft-gzip only writes. Reconsider if craft-svg ever drops roxmltree
- [x] exact time at the edges (craft-time), round 20:
  - The three bar.beat.sixteenth displays (the control bar's position and length fields, typed positions and the status line through `controlbar::bbs_text`, and `widgets::fmt_pos`) each floored floating-point beats themselves. Now they share `widgets::bbs_parts`, which counts whole MIDI ticks at craft-midi's 960 a beat, after rounding to the nearest one.
  - A position that lands a hair under a line after tempo maths (3.9999999 beats) now reads "2.1.1", not "1.4.4". Odd bars (7/8) still count their short last beat. Test: `positions_read_exactly_at_the_edges`
  - craft-time itself is not linked in. Its `Tick` is media time in seconds, and its `soundcraft` module (tempo map, grid, timecode) works in absolute sample positions, a Pro Tools-style timeline. AbleCraft's Set is in beats under a tempo that can change, so mapping it through samples would move where clips, the grid and snapping land (the same reason as craft-timeline in round 15)
- [x] SoundFonts (craft-sf2): .sf2 files open as a Multi Sampler (browser, drops, Places); zones gained a loop start for sustain loops (`src/sf2.rs`, test)
- [x] filter designs from craft-audio-dsp (bit-identical), unused soundcraft-dsp modules unhooked; FFT moved too (see docs/AUDIO-MATHS.md, golden test of all 113 devices)

Phase 2 - foundation
- [x] vendor refreshed (549 crates; the egui/winit fork sources replace the plain egui 0.37 ones, `.cargo/config.toml` maps the two git sources to `vendor/crates`), offline locked build on Windows and WSL Linux
- [x] egui fork (storytold egui 14c39fed, winit a517b384, the revisions craft-libs pins): AbleCraft compiled unchanged, all tests pass, the screenshot is the same
- [x] audio files (craft-audio, native codecs only, no download): hound, symphonia and flacenc gone from the program; MP3 export on craft-audio too (docs/AUDIO-MATHS.md, `src/codec_tests.rs`)
- [x] preferences (craft-settings): `config.toml` (+ `.bak`, damaged files set aside) in the same AbleCraft folder; the old `Preferences.json` is imported once and left in place; tests in `src/prefs.rs`

Phase 3 - runtime
- [x] craft-ui runtime installed (round 4): `craft-ui-contract` only, not the umbrella `craft-ui` (78 more vendored crates; its screen-capture and PipeWire parts are browser-only and never compiled natively). AbleCraft's focus sink is the runtime's document canvas (keeps Tab and the arrows); its zoom is handed to the runtime every frame (the runtime reset it to 1 at first: every panel drew a quarter larger); test `with_the_craft_runtime_the_keys_still_reach_ablecraft` (Space, Escape, Tab, arrows, Delete, Enter, F9, zoom kept)
- [x] AbleCraft colours as a craft theme (round 5, `craftui::craft_theme_json`: AbleCraft's greys, accent and selection on craft-ui's colour roles, given to the runtime every frame; test: every theme at the Look trims' extremes parses). Fonts: AbleCraft keeps Inter (the person chose to keep its look), so no glyph test is needed
- [x] FFT decision: craft-audio-dsp's FFT through a vendored copy with `fft` public (AudioCraft's way); rustfft is test-only

Phase 4 - commands and menus
- [x] command catalog (craft-keymap), finished in round 6: Ctrl / Alt presses are looked up in the keymap (in the Arrangement or Session panel) and run through one `App::run_command` (`src/command_run.rs`); the old key branches for them are gone. Five shortcuts the menus showed but the key handler never reached now work: Ctrl+G Group, Ctrl+Shift+G Ungroup, Ctrl+Alt+F Create Fade, Ctrl+Shift+Alt+F Freeze/Unfreeze, Shift+Alt+T Insert Take Lane. Plain and Shift keys stay with AbleCraft's own handler (the computer MIDI keyboard, the Play / Record / Metronome / Draw keys chosen in Settings, mapped keys, arrows, Enter). The Keyboard Shortcuts window (Help View) lists the catalog by menu, then the other keys. Tests: `keys_reach_their_commands`, `every_ctrl_or_alt_command_runs`. Round 5: `src/commands.rs` lists the 89 menu commands that have shortcuts (id, menu path, panel, keys); all 90 menu entries with a shortcut take its text from it (AbleCraft's own text; the ⌘ form on macOS); tests: every shortcut reads as keys, no clashes on Windows, Linux or macOS (Ctrl+I in the Arrangement and in the Session only shadows). Still to do: AbleCraft's key handler dispatching through `Keymap::lookup`, and the Keyboard Shortcuts window reading the catalog
- [x] menu bar (craft-menu), round 7: `src/menubar.rs` builds craft-menu's model of the menus from the catalog (About, Settings and Quit tagged by role) and installs it as the system menu bar on macOS, where a chosen item runs through `App::run_command` (which now has a case for every catalogued command, plain keys too). On Windows and Linux craft-menu installs nothing and the in-window bar keeps AbleCraft's own drawing, which matches the reference menu pictures (the person chose to keep the look). One more crate vendored (`zeroize`); craft-menu brings the craft-ui umbrella crates, all already in `vendor/craft-libs`. Tests: every command in the Windows, Linux and Mac layouts, every command runs, the Mac app menu has About, Settings and Quit. Not verified: the native bar on a real Mac (no Mac here); it carries the catalogued commands and About, not the in-window menus' other entries (recent Sets, lessons, converters)
- [x] right-click menus, round 7: every right-click and light-menu entry that shows a shortcut (54 of them, in the Arrangement, Session and device menus) takes it from the catalog; seven keys only those menus showed joined the catalog (Bounce, Paste Bounced Audio, Triplet Grid, Zoom Back, Show Take Lanes, Crop Clip, Create Follow Action Chain) and their old key branches went. Ctrl+Shift+J (Crop Clip) and Ctrl+Shift+Enter (Create Follow Action Chain) worked from no key before and now act on the selected Session clip. Test: no menu entry writes a shortcut itself

Phase 5 - dialogs and files
- [x] file dialogs (craft-dialogs), round 8: all 22 file dialogs (open, save, save a copy, export, stems, MIDI clip, import audio and MIDI, kits, samples, impulse responses, zones, Scala tunings, the browser's and Settings' folders) are queued and answered a frame later (`src/filedlg.rs`: `ask_file` / `ask_files` with a closure of what to do); the window never waits inside a dialog. Device and track requests find their device or track again by id (`edit_device`). Save: with a file it saves at once; with none it asks, then saves and runs what waited on "Save changes?" (quit, new Set, another Set); a cancelled name drops that action, a failed write keeps the question open. AbleCraft's own `rfd` 0.18 is gone (one rfd, 0.17.2, inside craft-dialogs; `pollster` vendored). Tests: a device is found at any depth; no source file calls a blocking dialog. Not checked by hand: each dialog opening on screen (the checks run without a person)
- [x] quit with unsaved changes (craft-quit), round 8: closing moved to eframe's `logic` (it runs while the window is minimized too): `craft_quit::intercept_close` holds the close while the Set is unsaved and AbleCraft's own Save / Don't Save / Cancel question shows; Quit ends the app with `craft_quit::quit()` (the system's quit on macOS, where closing the window itself can crash), else the window closes as before. The one-document `CloseGuard` walk is not needed (AbleCraft has one Set open)
- [x] simple dialogs, finished in round 10: the Save changes? question (Don't Save, Cancel, Save as the main action; Enter saves, Escape cancels; picture `ABLECRAFT_SHOT_DIALOG=save`) and the recovery question (Discard, Recover) are craft questions (`craftdlg::question`) over the dimmed window. The corner notices stay AbleCraft's own drawn toasts (they are not dialogs, like AudioCraft's drawn meters). Round 9: `src/craftdlg.rs` (borrowed from AudioCraft's `craft_form`): a bare carrier window with craft-ui's `DialogFrame` (title row, fields in one label column, Cancel and the primary action in the footer) in AbleCraft's colours through the runtime's theme. Moved: Rename / Edit Info Text (Enter accepts, Escape cancels; picture `ABLECRAFT_SHOT_DIALOG=rename`) and About (Close or Escape; `ABLECRAFT_SHOT_DIALOG=about`). Still classic: the Save changes? and recovery questions (three buttons) and the corner notices
- [x] export dialogs, round 10: Export Audio is a craft form (`craftdlg` rows: segmented Render, Format, Bit depth or Bit rate and Tracks; a Sample rate picker; a Tail number field; a Normalize check box with its text beside it, since a craft check box draws only its box; Length and the MP3 rate as quiet notes) with Cancel and Export... in the footer; Escape cancels. Picture `ABLECRAFT_SHOT_DIALOG=export`. "1 bars" now reads "1 bar"
- [x] Preferences, finished in round 12: every control on the seven pages is now craft-ui: sliders with their number field (zoom in 10 % steps, brightness, colour saturation, metronome volume; `craftdlg::slider`, each with its own id so two never share a value; a Reset button stands in for the old double-click), number fields (new clip length, driver error compensation, autosave interval greyed while Autosave is off, undo steps, keyboard octave and velocity; `craftdlg::num`), segmented choices (graphics, count-in, record quantization, which keeps a value the list doesn't offer such as 1/32; `craftdlg::segments`) and buttons (`craftdlg::button` / `button_hint`). The theme preview cards stay drawn (like AudioCraft's). Pictures `ABLECRAFT_SHOT_DIALOG=settings`, `settings-audio`, `-file`, `-record`, `-theme`, `-plugins`, `-midi`. Round 11: the Settings window is a craft panel (`craftdlg::panel`: title row, Close in the footer; Escape closes) in AbleCraft's colours; its page list keeps AbleCraft's own drawing (icons, accent bar). Converted on the pages: all 14 check boxes (`craftdlg::toggle` / `toggle_hint`, hover help kept) and the four drop-down pickers (output and input device, processing threads, the Play / Record / Metronome / Draw keys; `craftdlg::pick`). Still classic on the pages: the zoom slider, the number fields and the radio buttons. File dialogs asked twice in one frame (a craft body laid out twice) are dropped. The Graphics help now names config.toml, not Preferences.json. Pictures `ABLECRAFT_SHOT_DIALOG=settings` / `settings-audio`

Phase 6 - browser and automation
- [x] browser data (craft-browse), round 14: every folder AbleCraft walks (the browser's Places sample lists, the sound library's scan, the search for missing samples) is read through `craft_browse::places::SystemDirectories` (`src/places.rs`): hidden files and folders are left out, names sort naturally ("Kick 2" before "Kick 10"), a listing stops at 20,000 entries, and each entry says whether it is a folder (one disk look fewer per file). The sidebar stays AbleCraft's own (it matches the reference left-panel picture), so craft-browse's places tree, media bin and relink dialog are not used. No new outside crates. Test: `folders_list_like_people_count`
- [x] control channel (craft-automation), round 13: `ablecraft --control <PORT>` (or `ABLECRAFT_CONTROL_PORT`; 0 picks a free port; the token from `ABLECRAFT_CONTROL_TOKEN` / `_TOKEN_FILE`, else made and printed) opens a local, token-protected server (`src/control.rs`): craft-automation's input methods (`ui.click`, `ui.key`, `ui.drag`, ...), `ui.screenshot` (written only inside AbleCraft's Automation folder, or returned in the reply), `app.commands` (the catalog), `app.command {id}` (runs any catalogued command through `App::run_command`, so menus and keys can be driven without the window) and `app.state`. Requests run in eframe's `logic`, pictures and input settling at the end of each pass. Checked live: a script authenticated, listed 96 commands, ran View > Mixer (the mixer hid), read the state and saved a 2558 x 1378 picture. Vendored: base64, hmac, sha2, subtle, png 0.17, cpufeatures 0.2. Tests: pictures stay in the Automation folder; the command list is the catalog
- [x] the four "look once" crates checked, round 15. None of them is taken in, because none would remove AbleCraft code without changing what it does:
  - `craft-control-protocol` (token-checked JSON lines over TCP) is already built in, under craft-automation's control channel (round 13). `surface.rs` speaks Mackie Control over MIDI and `netsync.rs` shares tempo over UDP, and neither is that protocol, so both stay.
  - `craft-shared-vec` (lists whose copies share storage, for cheap undo) was measured first. An undo step copies the Set, but recorded sound is shared between the copies (an `Arc`), so a step of the demo Set is about 42 KB: some 8 MB for the default 200 steps. Moving `Song.tracks` onto it would change about 500 places that index the tracks, to save memory that isn't a problem. Test: `an_undo_step_stays_small` (200 steps under 64 MB; copies share their sound)
  - `craft-timeline`'s core (`TimeView`, `PlaybackClock`, snapping) works in seconds of media time, with a video editor's limits: zoom 0.05 to 24,000 points a second, ten minutes past the end. AbleCraft's arrangement works in beats under a tempo that can change, so mapping it through seconds would change where clips, the grid and snapping land. The arrangement keeps its own beat map.
  - `craft-markdown` parses into the word processor's model (`craft-flow` / `craft-wordmodel`, which pull in `image`, `base64` and others). AbleCraft's manual would then need a new egui renderer for that model, which is more code than its present 120-line reader of headings, lists, tables, code and pictures. The manual keeps its own reader.

Phase 7 - finish
- [x] old code and dependencies removed, round 16; the files that waited were deleted in round 65
  - Every dependency in `Cargo.toml` is used. The dev-only `rustfft` and `hound` stay as independent references, for the FFT and WAV tests.
  - AbleCraft's own MP3 encoder (about 450 lines of `mp3enc.rs`) and the tables `build.rs` made for it from symphonia's copy are gone. `mp3enc.rs` keeps only the export settings. Its tests and `codec_tests::mp3_export_keeps_length_and_level` now check craft-audio's MP3 files against the input sound.
  - The unused `Fft::len` is gone.
  - `roxmltree` went from 0.20 to 0.21, so the Live Set reader and craft-svg share one copy.
  - Other duplicate versions (bitflags, hashbrown, png, read-fonts, syn, windows-sys and more) come from inside the egui fork and craft-libs, and are not AbleCraft's to change.
  - Still to delete, which needs the person's approval (deleting is not allowed for the agent here): 38 folders in `vendor/crates` that nothing builds any more (about 9 MB). They are `built`, `byteorder`, `crc`, `crc-catalog`, `extended`, `flacenc`, `hash32`, `heapless`, `icu_collections`, `icu_locale_core`, `icu_normalizer`, `icu_normalizer_data`, `icu_properties`, `icu_properties_data` and `icu_provider` (the unsuffixed 2.4.0 folders; the `-2.3.x` ones are used), `lazy_static`, `md-5`, `objc2-uniform-type-identifiers`, `regex-lite`, `rfd` (0.18.0; the 0.17.2 copy is used, through craft-dialogs), `roxmltree-0.20.0`, `seq-macro`, `symphonia` and its 15 `symphonia-*` folders, and `toml_parser` (the unsuffixed 1.1.5 folder).
  - Also still to delete: soundcraft-dsp's unhooked `meter.rs`, `offline.rs`, `pan.rs`, `pitch_detect.rs` and `spectrum.rs`.
  - Building never reads any of these files.
  - Round 21: deleting was refused again, so `tools/remove-unused-files.cmd` does it for the person (double-click). It runs `tools/remove-unused-files.ps1 -Apply`:
    - It works the list out itself: every `vendor/crates` folder whose name and version Cargo.lock doesn't build, plus the five soundcraft-dsp modules, but only while `lib.rs` declares no `mod` for them. It stops if Cargo.lock looks wrong.
    - It shows the list and deletes only after "yes" is typed. Without `-Apply` it only lists.
    - Its listing was checked: exactly the 38 folders and 5 files above.
    - Afterwards: `cargo build --release --offline --locked` and `cargo test --offline --locked` (`every_vendored_crate_is_whole`), then `build-linux.sh` in WSL.
- [x] every popup in the same frame, round 17 (the person asked: "some popup windows aren't like the others"). The last nine plain egui windows were File Manager, Undo History, Sound Libraries, the Key/MIDI Mappings list, Groove Pool, Keyboard Shortcuts, Built-In Lessons, the Manual and a drum pad's effect window. They now use `craftdlg::tool_window`: the same craft frame as Settings and the dialogs (title row, Close in the footer, AbleCraft's colours), but movable and not dimming the Set behind. A window is placed again when the screen area changes (one opened at start was placed before the interface zoom applied, and landed in a corner). Undo History's buttons are handled once after the window. Closing the Mappings list leaves the mapping mode. No plain `egui::Window` is left outside `craftdlg.rs`
- [x] more export formats, round 17 (asked for: "mp3 is a very old one. aac m4a or something"). Export Audio's Format is now a list: WAV, AIFF, FLAC, Apple Lossless (M4A), AAC (M4A), Ogg Vorbis and MP3, all from craft-audio's own encoders (its `aac-encode`, `alac-encode` and `vorbis-encode` features; no new crates). AAC and Ogg Vorbis take 128-320 kbps. AIFF can be 32-bit float like WAV. 5.1 Sets export six channels in every format but MP3. The format is kept in Settings (`export_format`; older settings still read). `ABLECRAFT_EXPORT=aac` (or any format's name) opens the dialog in that format for pictures. Test: `every_export_format_round_trips` (each file opens again at its rate and length, with the sound in it)
- [x] new Set colours, round 17 (asked for: "opening the program generates a new palette always"). A new Set's scheme came from the clock's nanoseconds counted in twelves. Windows' clock moves in 100 ns steps, so only schemes 0, 4 and 8 ever came up. Now the reading is mixed (splitmix64), and the scheme is one of the other eleven than the last new Set's, kept in Settings (`last_color_scheme`) so the next launch differs too. Test: `every_scheme_comes_up_and_none_twice_running`
- [x] full tests, render compared, both systems, round 19. A new test, `golden::the_demo_set_renders_as_recorded`, renders the whole demo Set the way Export Audio does: 29.5 s at 48 kHz, as a 32-bit float WAV, then opens it again. It compares the render, per 4096 frames, with `tests/golden/demo-set.json`, which was recorded on Windows. The length must match to the frame, and the level and mean must be within 1e-3 of the loudest.
  - Windows: exactly as recorded (0), the same on repeated runs.
  - Linux (WSL Fedora 44): 4.3e-5 of the level, the same length. That is floating-point rounding in the two systems' maths libraries; nobody could hear it.
  - Full runs: 322 tests pass on Windows (`cargo test --offline --locked`) and on Linux (`cargo test --release --offline --locked`, after `build-linux.sh` built the program). Both include the 113-device golden test, the seven export formats and the codec tests.
  - `ABLECRAFT_GOLDEN_REPORT=1 cargo test golden -- --nocapture` prints the difference.
- [x] documents and credits, round 18:
  - README: what is on craft-libs now (sound, files, interface, scripting), a "Starting it" part (a Set, `--screenshot`, `--control`), the export formats, and craft-libs' licence.
  - BUILDING: craft-libs is linked in (about 20 crates, by group), `vendor/craft-audio-dsp`, rfd gone.
  - ATTRIBUTION: every linked craft-libs crate and what it does. flacenc, symphonia, rfd, hound and the old MP3 encoder are gone from the program (hound and rustfft stay as test references).
  - The manual (Getting Started, Mixing, Files) lists the seven export formats.
  - `--export OUT` now takes its format from the extension (`.m4a` is AAC; `.aiff`, `.flac`, `.ogg`, `.mp3`, else WAV), and the unused `export_wav` is gone.
  - A test's scratch folder is now unique: Windows reused a process number, and an older run's leftovers failed `saving_replaces_a_file_whole_or_not_at_all` once.

## 6. After the plan: optimize, de-duplicate, stress test, 3-minute demo (round 22)

The person asked: "optimize, remove redundant and duplicate code, stress test and make a 3 min demo".

- **Duplicate code.** A scanner for repeated blocks of source lines found 6 places where 10 lines or more repeat, and 46 for 6 lines or more. Now there are 0 and 37; the rest are short `Plugin` method bodies and test set-ups.
  - One colour conversion core, `theme::hsl_rgb` / `theme::hsv_rgb`, replaces three copies (`als.rs`, `session.rs`, `theme.rs`).
  - `src/dsp_common.rs` holds the random number source, the fractional delay line `Ring` and the `plugin_basics!` macro. They had been copied into `fx3.rs`, `fx4.rs` and the sound library's generator.
  - The Session mixer's In/Out lists now come from `io_lists`, like the Arrangement's. Before, they differed: only the Session list offered group tracks as an output.
  - The engine's "which clip is playing" (`clip_env_at`) and the rack/kit chain set-up (`chain_rt`) are now one function each, not two copies. So is the benchmark's noise input.
  - Every device still sounds the same: the 113-device golden test and the whole-Set render test pass unchanged.
- **Stress test** (`ablecraft --stress [report.md]`, `src/stress.rs`, with two quick versions in `cargo test`):
  - Engine: the 3-minute song copied up to 64 times (448 tracks, 644 devices) still renders 2.3x faster than real time on 32 cores.
  - Editing: 5,000 random edits, with undo and redo, cover tracks, groups, clips, notes, devices, controls, returns, scenes, time edits, faders and tempo. After every one, the Set is checked and the engine renders only real numbers. Every 50 edits, a save is opened again.
  - Files: a giant Set of 8,192 clips and 524,288 notes is saved, opened and copied for undo.
- **Found and fixed by the stress test.** A number read back from a saved Set could be one step off in its last digit, because serde_json's fast reader is not exact. Values drifted a hair with every save and open. serde_json's `float_roundtrip` feature is now on, with no new crates.
- **Optimization.** Sets (saves and autosaves) are now written as compact JSON instead of indented JSON. The giant Set shrinks from 106.9 MB to 39.6 MB and writes in 68 ms instead of 129 ms; it reads in 98 ms instead of 126 ms. Older Sets open the same. The audio engine was already measured and tuned (`--bench`: 31x real time on the heavy Set). Its heaviest device, the Duo Synth, was left alone: speeding it up would change its sound.
- **3-minute demo song** (`src/demo_song3.rs`): Help > Load 3-Minute Demo Song, `--make-demo3 DIR`, `--demo3 --export FILE`, `ABLECRAFT_DEMO=3`.
  - The song: A minor, 128 BPM, 96 bars = 3:00.0, on seven tracks of AbleCraft's own instruments. Each of the eight sections is also a scene.
  - The render is `demo/AbleCraft 3-Minute Demo.m4a`: AAC at 256 kbps, peak −0.3 dB.
  - Loudness by section: Intro −23.5, Build −16.4, Verse −15.2, Chorus −14.8, Breakdown −21.1, Build 2 −16.3, Drop −14.8 and Outro −15.4 dB RMS, then a fade.
  - Tests check the length, sound in every section, the fade, and the mix. In the mix test, each track is soloed in the chorus and must be within 20 dB of the loudest. The first mix failed it: pad, lead and arp were 22-25 dB under the bass, so they were rebalanced.
  - Sounds are picked by preset name. The old demo Set picks them by list position, and since presets were added, its "2 Bass" plays the Nylon Guitar and "3 Keys" the Steel Guitar. It was left as it is, because the whole-Set render test was recorded from it.

### Round 23: "why the 10 or up?", and caching

- **Why 10 lines.** The duplicate scanner compares windows of lines; 10 was a cut-off chosen to find copied logic rather than shared shape. At 6 lines it also lists:
  - the same few `Plugin` methods every device writes (`info`, `set_param`, `prepare`);
  - match arms that end alike (`Some(s) => s`, `None => return`);
  - test set-ups.

  Merging those would add indirection without removing logic. The 6-line list was still gone through by hand, and the real copies among it were merged:
  - `insert_track_items`: the Insert Audio/MIDI/Return Track entries of the Create menu and a track's right-click menu;
  - `choke_menu`: the drum pad's choke group list in the kit's mixer row and pad panel;
  - `add_auto_point`: an automation point from a double-click and from Add Point Here;
  - `send_midi_out`: MIDI To a port and the External Instrument;
  - `render_until`: Export and Render Track's play-until-the-end loop;
  - `hold_keys`: the held keys of Note Repeat and the Arpeggiator.

  There are now 31 6-line regions, down from 37. Every test still passes, including both sound golden tests.
- **Caching (asked: "if a part isn't being edited it could lift heavy tasks?").** Already cached:
  - Devices are kept, not rebuilt, when the Set changes, and only the controls that moved are passed to them.
  - Effects with silent input rest.
  - Audio files are loaded once and shared (also by undo steps), and waveform outlines are computed once.
  - Folder listings and sound analysis are kept.
  - Freeze Track (Ctrl+Shift+Alt+F) renders a finished track to audio so its devices stop working.
- **Found while checking that: an edit held the audio thread for the whole copy of the Set.** On every edit, which is every frame of a knob drag, the engine made its own copy of the Set (with the Groove Pool applied) and freed the old one while the audio thread waited.
  - Now `sync_song` makes the copy before taking the engine's lock and frees the old one after (`Rt::sync_with`).
  - `ablecraft --stress` measures the wait. The 3-minute song x 64 (448 tracks) went from 3.19 ms to 0.13 ms, and the giant Set from 9.04 ms to 0.02 ms. A 256-sample buffer at 48 kHz has 5.3 ms, so the old wait could make big Sets drop out while a control moved.
- **Not done: freezing untouched tracks automatically.** A frozen track only sounds the same as the live one when nothing on it is random (chance on notes, random LFOs, humanize) and it takes no live input or sidechain. So it stays a manual choice: Freeze Track.

## 7. The remainder (round 24)

The person asked for "the list for the remainder and start working on it". These are the places where AbleCraft still does with its own code what a craft-libs crate already does, and that can move without changing how AbleCraft looks or sounds. They were found by searching the code for system calls, logging, file handling and key handling, and comparing them with craft-libs' `craft-platform`, `craft-mcp-server` and the crates already in use.

| # | What | AbleCraft's own code | craft-libs | Status |
|---|---|---|---|---|
| R1 | Open a web link; Show in Folder | its own command per system; on Windows `cmd /C start`, where an `&` in a link would run what follows | `craft_platform::open::{open_external, reveal}` (no shell; Linux over D-Bus with a fallback) | **done** (round 24): `library::open_url` and `plugins::show_in_folder`; reveal runs on its own thread (it can wait up to 2 s on Linux) |
| R2 | A log file and crash log | `eprintln!`, lost when AbleCraft starts from a desktop menu | `craft_platform::logs` (rotating `logs/ablecraft.log`, `.1`, `.2`; panics to a crash log) | **done** (round 24): `start_logging` in `main.rs`; the new code logs with `log::` |
| R3 | MCP, asked for in round 24 ("Add MCP 2.0") | - | `craft-mcp-server` (JSON-RPC 2.0 over stdio; MCP 2025-06-18, and 2025-03-26 and 2024-11-05) | **done** (round 24): `ablecraft --mcp [FOLDER]` (`src/mcp.rs`), with 14 tools (below). Test: `an_assistant_builds_and_exports_a_song` |
| R4 | Autosave and crash recovery | its own lock file per run: a file held open on Windows, `/proc` on Linux, nothing on macOS; a recovered copy deleted at once | `craft_platform::autosave::RecoveryStore` (a real file lock per run, the same on every system; a note beside each copy) | **done** (round 25), described below. Test: `unsaved_work_is_offered_only_when_its_run_is_gone` |
| R5 | Files the system asks AbleCraft to open (a second launch handing its file to the running copy) | a second launch opens a second AbleCraft | `craft_platform::open::FileIntake`, with `interprocess` 2.4.4 (the version craft-ipc pins) as the socket | **done** (round 26), described below. Test: `a_second_launch_hands_its_sets_over` |
| R6 | Keys handled outside the command list | about 63 direct key checks in `app.rs` (and a few in the editors) | `craft-keymap` (the command catalog) | **done** (round 26), described below. Tests: `no_shortcut_clashes` on all three systems, and the key lookups in `command_run` |
| R7 | The other runtime messages | 22 `eprintln!` | `log::` into R2's file | **done** (round 25): every runtime message (audio device errors, the control channel's address, settings and theme problems, missing audio) goes to the log; `main.rs`'s command-line replies stay on the terminal |
| R8 | The system clipboard (notes or clips to other apps) | AbleCraft's clipboard is internal | `craft_platform::clipboard` (`clipboard-system`) | **decided** (round 26): the crates are vendored already (egui-winit uses arboard), and text fields already copy and paste through the system. But no clipboard format for notes or clips is read by other music apps, so AbleCraft's clipboard stays internal |
| R9 | The old demo Set's sounds | picked by list position, so its "Bass" plays the Nylon Guitar | by name, like the 3-minute song | **done** (round 26): `preset_named`, for the demo Set and the Beat Starter and Band Recording templates. The whole-Set render was recorded again (the device recording is unchanged). Test: `the_demo_and_templates_use_their_own_sounds` |
| R10 | Unused vendored files | 38 folders and 5 files | - | **done** (round 65): deleted, with the phase-0 probe and three lock files Cargo never read |

Kept as AbleCraft's own, by the person's choice of look or because nothing would be removed (see sections 5 and 6): the Session and Arrangement views, the mixer, device panels and browser sidebar, the right-click menus, hover hints and corner notices, the sound engine and its devices, the beat-based timeline, the Live Set importer, the manual's reader and the undo store.

Progress of the remainder: 10 of 10 settled (R1-R10; R8 decided rather than built).

### Round 26: the rest of the list, audio notices, and packages

The person asked to "continue through the list, you may get this interprocess, generate .exe .dmg and .appimage, fix the demo sound, make sure audio errors or missing audio devices get a notification".
- **Audio notices.** Every frame (`App::audio_watch`), problems the engine collected (`Engine::take_problems`) become notices in the corner:
  - A chosen output or input that isn't connected: "The audio output chosen in Settings, X, isn't connected: playing through Y instead."
  - A stream error, and a device unplugged during playback ("The audio output X was disconnected."). The output is then opened again on the chosen device or the default, and when it opens: "Sound is back: playing through Y."
  - No output device at all: "No sound: no audio output device is connected. Connect speakers or headphones, or pick an output in Settings > Audio (AbleCraft keeps trying)." It is said once, and retried every 3 s.
  - Each problem also goes to the log. Test: `missing_audio_devices_are_reported`, which passes on Windows and on Linux (WSL).
- **R6, shortcuts.**
  - Seven keyboard-only shortcuts that lived only in the key handler are catalogued, under "Keys" in Keyboard Shortcuts and in the control channel's `app.commands`:
    - Ctrl+Shift+Z, as Redo's second keys;
    - Ctrl+Alt+I/S/R for In/Out, Sends and Returns;
    - Ctrl+Shift+= and Ctrl+Shift+- for time zoom;
    - Ctrl+0 and Ctrl+6-9 for launch quantization;
    - Shift+Alt+1-3 for the clip editor tab;
    - Shift+Alt+F for Follow;
    - Home and Enter.
  - Plain keys that play no notes (Space, Enter, Home, Delete, F9-F11) now go through the keymap too. Their copies in the key handler were removed.
  - Letter keys stay with the handler, because they are the computer MIDI keyboard's notes and editor keys.
  - Shift+Space still stops while playing.
- **R5, one AbleCraft at a time** (`src/single.rs`).
  - At start, AbleCraft tries to reach a running copy over a local socket only this user reaches: a named pipe on Windows, or `ablecraft.sock` in AbleCraft's own folder on Linux and macOS (never the shared abstract namespace).
  - If a copy answers, this launch hands over its Set (or just asks for the window) and ends. The running copy opens it through File > Open's "save changes?" question and comes to the front.
  - Otherwise this launch listens, feeding `craft_platform::open::FileIntake`.
  - A socket left by a crash is taken over. Pictures and `ABLECRAFT_MULTI=1` always start a copy of their own.
  - New vendored crates: `interprocess` 2.4.4, `recvmsg` and `doctest-file` (`widestring` was there already).
  - Round 27 checked it end to end with the real program (`tools/single-instance-check.py`, using its own AbleCraft home), and it passed on Windows and on Linux:
    - a first copy runs with its control channel;
    - a second launch given a Set ends at once (0.1 s, exit code 0);
    - the first copy, asked over the control channel, has that Set open (the 3-minute song: 128 BPM, 7 tracks);
    - File > Quit then closes it with code 0.
  - The check also showed how a control-channel client logs in: the first line on a connection is `auth {token}`, then the requests.

### Round 28: popups unified, contrast in every theme, and an instrument drop that didn't replace

- **Popups.** Real menus were pictured through the control channel (`tools/capture-popups.py`), and they showed the problems:
  - three different indents in one right-click menu (the track header's);
  - no indent in the browser's menu;
  - a teal picked row in drop-down lists in every theme.

  Now every right-click menu and drop-down list takes its indent from the style (`POPUP_INDENT`), and a menu-bar entry shown in a right-click menu takes that menu's look (`in_popup`). The picked row (`picked_rows`) stays AbleCraft's teal in its own look, as asked, and in other themes is the theme's accent tint with text that reads on it. Tool windows (Undo History, Lessons...) use the same highlight. The menu bar's own menus are unchanged; they match their reference pictures.
- **Contrast in the Craft themes** (`separate_from_panels`). Text was already held at 4.5:1. Now what isn't text keeps the separation from the panels it has in AbleCraft's own look:
  - slot squares, wells, fields, dividers and meter and knob tracks, at most 3:1;
  - hovered, pressed and selected fills, measured against the card panel and at most 1.3:1, so a light theme's selected column stays light.

  In "PhotoCraft Pro (Light)" the slot squares had been 1.03:1 on the panel. Labels, dim text and icons are lifted again on the surfaces that moved. Tests: `every_theme_keeps_controls_apart_from_its_panels`, plus the existing text and label tests, across all 25 themes.
- **An instrument dropped on a track that already had one didn't replace it** (reported on Linux). The old instrument was only removed when the Set knew it was an instrument. A hosted plug-in whose description isn't known in this session (not scanned yet, or hosting off) failed that check, so it stayed first in the chain and kept sounding. Now the engine also names the devices it plays as instruments on that track (`Rt::instrument_uids`), and those are replaced too.
  - Checked by dragging a browser instrument onto a clip on Windows: the Bass synth was replaced.
  - It couldn't be re-checked on Linux this round, because WSL failed to start (`E_FAIL`).
- **Packages.** `tools/package-windows.sh` and `tools/package-appimage.sh` made `dist/AbleCraft-0.3.0-windows-x64.exe` (48 MB) and `dist/AbleCraft-0.3.0-x86_64.AppImage` (19.6 MB). Both were run: each answered `--version` and opened and drew its window. The AppImage was packed with the official appimagetool, fetched once into `~/.cache/ablecraft-tools`. `tools/package-macos.sh` makes the `.app` and `.dmg` on a Mac; it has not been run, because there is no Mac here (BUILDING.md, "Packages to hand out").

### Round 25: autosave on craft-libs, and the features checked on Linux

- **Autosave and recovery (R4).**
  - The autosave folder chosen in Settings is now a `RecoveryStore`.
  - This run's copy (`write_autosave`) carries a note: the Set's name, its file and a revision.
  - Saving or quitting removes the copy.
  - On start, the newest copy of a run that is gone is offered.
  - Recover adopts the copy, so this run's autosaves replace it, and it is not deleted (a second crash loses nothing). Discard deletes it.
  - Copies older versions left (`Autosave-<number>.ablecraft`) have no note and are offered too.
  - File > Open Set Backups opens this run's copy.
- **Every new feature run on Linux.** The script `tools/linux-feature-check.sh` runs after `build-linux.sh` and uses its own AbleCraft home. It was run in WSL Fedora 44 and passed:
  - an MCP session over a pipe (a new Set, a track, a clip, Ogg export, save), with only protocol lines on standard output;
  - the log file created;
  - the 3-minute demo rendered (3:00.0, peak −0.3 dB);
  - all six export formats from the command line;
  - the stress test, whose 5,000 random edits found no problems;
  - the window opened, and its picture is the same as on Windows.
- **Found on Linux and fixed: threads made rendering slower there.** `--bench` on Linux measured 179 ms per second of audio with 8 threads, against 116 ms with one. The workers slept between audio blocks, and waking a sleeping thread is slow on Linux (especially in a virtual machine).
  - Workers now keep checking for the next job for 0.25 ms before sleeping; the audio thread checks for its workers for up to 2 ms (`spin_recv`).
  - Linux: 8 threads now take 29 ms (35x real time, 6 times faster), and grouped and sidechained Sets 41 ms.
  - Windows gained too: 26 ms instead of 33, and grouped Sets 37 ms instead of 51.
  - The cost: a worker that has no job keeps one processor busy for 0.25 ms per block.

### The MCP server (R3)

`ablecraft --mcp [FOLDER]` serves the Model Context Protocol on standard input and output, for an AI assistant that starts it as a local tool. There is no MCP version called "2.0": the protocol runs on JSON-RPC 2.0, and its newest version here is 2025-06-18.
- The assistant works on one Set in memory; nothing is drawn.
- Tools:
  - looking: `set_info`, `list_sounds`;
  - replacing the Set: `new_set`, `load_demo`, `open_set` (`.ablecraft` or a Live Set);
  - editing: `set_tempo_key`, `add_track` (an instrument preset and effects by name), `add_device`, `set_device_control`, `add_clip` (notes into a scene, or into the Arrangement at a bar), `set_mix` (volume, pan, mute, sends), `undo`;
  - files: `save_set` and `export_audio` (WAV, AIFF, FLAC, AAC, Ogg Vorbis, MP3).
- A failed edit leaves the Set as it was, and the message says what to do, such as which control ids exist or "see list_sounds".
- Files are written only inside FOLDER (default: AbleCraft's folder, `MCP/`), under plain names; `..`, drives and absolute paths are refused.
- Standard output carries only the protocol. The log goes to standard error and the log file.
- Checked with the release build over a real pipe: `initialize` answered 2025-06-18, and `set_info` described the 3-minute song.
- A client such as Claude Desktop starts it with `"command": "<path>/ablecraft.exe", "args": ["--mcp"]`.

### Round 34: MCP in the running app, popups that stay put, more free libraries

- **Settings > MCP (AI assistants)** (also Options > AI Assistants (MCP)..., Ctrl+Shift+Alt+M), modelled on AudioCraft's page: on/off, port (127.0.0.1 only), access token (Copy, New token), what assistants may do (Read only, Play & navigate, Edit, Full), "Ask me before each change" (Allow / Deny / Allow all until AbleCraft closes, declined after a minute), most requests a minute, status, Copy assistant setup, Copy address, Open MCP Folder, and recent activity (`src/mcp_live.rs`).
- The running app serves MCP over HTTP at `http://127.0.0.1:PORT/mcp` with a Bearer token, Host/Origin checks and sessions; `ablecraft --mcp-stdio` bridges stdin/stdout to it for assistants that start a program. The tools are the `--mcp` ones (src/mcp.rs) working on the open Set, plus `transport`; undo is the app's own, so every assistant change is one Ctrl+Z.
- Checked with `tools/mcp-check.py` against the release build in a separate home: full access edited, played, stopped, undid and saved inside the MCP folder (`../escape` refused); read-only refused every edit, play and save, naming the permission needed.
- Settings keeps one size on every page (long pages scroll inside); dialogs hang from a fixed top edge instead of their middle, so a dialog whose content changes grows downwards rather than jumping; tool windows keep their size whatever the content.
- 20 more free sound libraries (36 in all), each address checked to answer: Kenney, PDSounds, Karoryfer, Virtual Playing Orchestra, DrumGizmo kits, Polyphone soundfonts, Wikimedia Commons, Internet Archive, SoundBible, NASA audio, Bedroom Producers Blog, Voxengo and EchoThief impulse responses, Looperman, Sample Focus, Mixkit, Zapsplat, Free Wave Samples, Goldbaby, GeneralUser GS. The Sound Libraries window scrolls.
- Tests: 338 pass on Windows. Linux not re-run: WSL still fails to start (error 5, step 2).

### Round 35: Auto Pan's display, Alt-drag copies, empty-area menu and drop space, middle-drag panning, device descriptions

- Auto Pan (and Flanger, Phaser, Ring Mod): the moving cursor in the display ran on the clock, so it kept sweeping after playback stopped; it now moves only while sound passes through and stays where it stopped.
- Arrangement clips: Alt or Ctrl as a drag begins copies the clip (the copy stays, the dragged one moves; automation stays with the copy); let go where it began and no second clip is left. Session clips already copied with Ctrl or Alt.
- The empty space beside the Session tracks and under the Arrangement tracks right-clicks for Insert Audio / MIDI / Return Track, Insert Scene, Capture and Insert Scene (the person's picture of the original).
- Arrangement: a 64-point empty band always follows the last track, so a full Set (the 3-minute demo) still shows "Drop Files and Devices Here" when scrolled down and takes drops for a new track there; a sample dropped there lands at the bar under the pointer (`DropTarget::NewTrackAt`).
- Middle button: did nothing as a pan, but egui's drags answer any button, so a middle drag moved the clip, knob or divider under it. It is now taken out of the input in an egui plugin after craft-ui's own (so injected test input too) and only pans: the Arrangement (time and tracks), the Session (tracks; scenes from the slots), the MIDI editor (time and pitch), the device chain and the browser list. Checked in all four directions with control-channel middle drags.
- `src/device_about.rs`: a plain description of every built-in device (instruments, MIDI effects, modulators, audio effects), shown in the Info View for browser devices and presets and for device titles, and in the manual's Device Reference; a test keeps every device described. The status line now ends over-long help with an ellipsis.
- Tests: 340 pass on Windows.

### Round 36: device controls that don't overlap, and assistants working live

- Device panels: controls sat in fixed 60-point columns, so long names ("Closed Hat Decay", "Invert Feedback") and wide drop-downs ("Left to Right", "Pressure") ran into the next column. Each column is now as wide as its widest name, value or drop-down (60 to 120 points). All 99 devices were pictured before and after. The Compressor's gain-reduction reading stays inside its display.
- MCP, live: requests are answered in the app's logic step, which eframe runs even while the window is minimized, and edits reach the engine and the undo history at once. New tools: live_state (what plays now, position, tempo, loop, levels, selection, unsaved changes), wait_for_change (answers at the person's next edit, playback change or clip launch: to follow along in real time), launch (clip, scene, stop a track, stop all; Play & navigate), set_clip_notes (rewrite or add to an existing clip's notes; also headless), save_project (the open Set to its own file; Full). A minimized window flashes in the taskbar when a change waits for Allow.
- `ablecraft --mcp` with no folder joins the running AbleCraft live when MCP is on there (otherwise it works on its own Set as before).
- Checked with tools/mcp-check.py: a second assistant waiting with wait_for_change was told of a tempo edit 3 s later; a scene launched and live_state showed it playing with levels; notes were added to the playing clip. Tests: 340 pass.

### Round 37: level meters

- The mixer meters' two halves were 2.5 points each, so on screen one showed 3 pixels and the other 2; both are now the same whole-pixel width at any screen scale (`widgets::stereo_columns`), in the mixer and in the Arrangement track headers.
- The meters were plain green until -6 dB, so a normal mix never showed yellow. They are now coloured by height: green, turning yellow from -24 to -12 dB, orange towards 0 dB, red above (`widgets::meter_fill`, a vertex-coloured gradient). A test keeps the halves equal and the loud levels yellow. Tests: 341 pass.
- Note: Craft Anything had the previous build running; its program file was renamed aside in target/release so the new one could be built without closing it.

### Round 38: played keys on the piano roll, and MIDI input that reacts at once

- MIDI input never woke the window: a key pressed while nothing else moved waited for the next repaint (often the key's release) before it lit the MIDI In light, showed or even played. The input callback now wakes the window for every channel message (`midi_in::set_waker`; clock ticks don't).
- The MIDI In light stays lit while keys are held (MIDI keyboards and the computer keyboard), not only for a moment per message.
- The piano roll lights the keys being played (`App::played_pitches`: MIDI notes held, `App::midi_held`, plus the computer keyboard's held keys) in the accent colour, with a faint band along the row. ABLECRAFT_HELD=60,64,67 shows held notes in pictures.
- Testing note: the control channel's held keys are released ~10 ms later in a window without keyboard focus, so held keys were checked with ABLECRAFT_HELD pictures instead. Tests: 341 pass.

### Round 39: the granular devices, every control checked, idle controls dimmed, pressed keys

- Grain Player and Grain Cloud: Sample Start and Sample End (new controls, added last so older Sets load unchanged) pick the part of the sample the grains come from; drag the S and E flags on the waveform (double-click puts one back). Position is a point within that part; grains wrap inside it. Both knobs sit beside Position. The engine no longer copies the whole sample in every audio block (it reads it in place). The One-Shot Sampler's E flag drags Length.
- `src/fx_sweep.rs`: a test plays every built-in effect and instrument and moves each control on its own, from the defaults and with every knob moved, each with one switch or choice changed at a time; a control that changes nothing anywhere fails it. Every control passes except those listed with a reason (Surround Panner works in surround Sets; Looper needs a recording; Cycle Blend's own sample slots; Echo Transition only acts when the time changes while playing; the gate's Ratio and the samplers' Decay act in ranges the test signal skips - the samplers' Decay has its own test).
- `src/device_modes.rs`: controls that do nothing in a device's current mode (free times while synced, a filter-delay line switched off, Chorus Offset/Shape outside Vibrato, SC HPF Freq with the filter off, Morph outside the Morph type, LFO controls with no LFO amount, Auto Pan's envelope controls without an envelope, Convolution Decay with a file loaded, Sampler loop points with Loop off) are drawn dimmed, and the Info View says why.
- Piano roll: a pressed key now lights its whole key column, the key in the accent colour with a contrasting edge and a pushed-in mark, and a stronger band along its row - visible in light and dark themes.
- The person's running debug copy held target/debug/ablecraft.exe; it was renamed aside (ablecraft-in-use-*.exe) so the check could build. Tests: 344 pass.

### Round 40-41: two new granular instruments, the granular engine reworked, a crash on older Sets

- Crash: a Grain Player saved before Sample Start/End existed had 17 values; the panel read the 18th (F:\METU\S3\Untitled.ablecraft, double-clicking its clip). `Device::fill_params` now gives missing controls their defaults whenever a Set is tidied (`Song::fix`) and in the panel; a test covers it. A copy of that Set was opened and its clip double-clicked: no crash.
- `src/grain.rs` rewritten as one engine for four devices (our own designs and names, modelled on the person's pictures of two granular instruments): Grain Player and Grain Cloud (same controls, Sets load unchanged), Grain Stream (grain rate with key tracking and random swing, File Pos with key and LFO, Spray with direction and slope, an LFO, Scan with curve, key, velocity and distance, a window with shape, tilt and spike, AM with Flux and Residual, voices, Hold) and Grain Studio (Classic / Loop / Cloud modes, Position, Scan, Grain Size, Shape, Variation, Transpose, Spread, LFO, filter LP12/LP24/HP12/BP12, two envelopes, voices, Mono with Glide, Hold, and per-control modulation from Key, Velocity, the note's own bend / slide / pressure, Envelope 2, the LFO and a random value). Per-block settings, per-voice filters and LFOs, no allocation in the audio path.
- A display hook (`Plugin::display_points`, `Probe::points`) reports where grains play; the shared sample view (`src/grainview.rs`) shows them live, with times, the file's name, length and channels, zoom (+ / - / All, Ctrl + wheel), the S/E region and Position's grain band. Grain Stream and Grain Studio have their own panel layouts (Studio: Sample / Mod views, the modulation row for the picked control).
- Tests: every granular device plays and reports grains; Hold; every one of Grain Studio's 88 modulation pairs moves its control (it found LFO Freq/Amt unmodulated - fixed with per-voice LFOs); the every-control sweep covers the new devices (modulation amounts have their own test). Idle rules dim Envelope 2 and LFO controls until something uses them, Glide outside Mono, and Grain Stream's Spray/Scan/AM details while those are at 0. Tests: 348 pass.
- Left out for now: a live-input buffer (recording into the instrument) and the LFO's stereo phase.

### Round 42: the LFO, and every action over MCP

- The LFO (and the other modulators) are listed in the browser's Audio Effects and MIDI Effects sections too (filter tag "Modulators"); they also keep their own section.
- The LFO holds still while the song is stopped (it swung on and kept moving its control); the new "Run When Stopped" switch (added last, older Sets load) lets it swing on. Test: holds stopped, swings with the switch or while playing.
- The modulation ran on the audio thread, but its display (and nothing on the moved knob) only redrew when the mouse moved. A modulator's display now asks for a redraw every frame while its output moves (now and then while it rests), and a control a modulator moves shows a white dot on its ring where it is now, and its value now in the accent colour.
- MCP: `list_commands` (the 113 catalogued actions; 98 offered, each with the permission it needs), `run_command` (by id; dialogs, file pickers, typing, quitting and setup changes are never offered; File > Save only to the Set's own file), `select` (track, Session clip, Arrangement clip, scene, view) and `map_modulator` (Map, without the catalog). Tests: levels for every action; live check ran Duplicate and a view switch, and was refused Quit and Settings. Tests: 350 pass.

### Round 43: stuck notes, the LFO everywhere and richer, drum-roll zoom

- Stuck notes: computer-keyboard notes are let go when the window loses focus (their key-up goes to the other window), and a piano-roll key pressed when its editor went away or the mouse came up outside is let go too (`App::release_stuck_notes`, each frame).
- The modulators are also in the browser's All list and in Packs > Core Library > Devices > Modulators (besides Audio Effects, MIDI Effects and their own section).
- LFO: new shapes Smooth Random and Noise; new controls Width (where the wave turns: pulse width, a lopsided sine or triangle), Jitter (wandering noise), Smooth, Offset, Steps (added last, older Sets load). `fx4::lfo_wave` is shared by the engine and the display; dragging the wave sideways sets Width, up and down Depth (below the Map bar). Width is dimmed for Random and Noise. Test: Width moves the sine's peak and the square's duty, Jitter adds noise, Steps quantizes, Offset lifts.
- Clip editor: the bar ruler zooms the time like the Arrangement's (drag down to zoom in, up to zoom out, sideways to scroll), in the drum roll and the piano roll; the wheel zooms already worked (Ctrl + wheel rows, Ctrl + Shift + wheel or a sideways wheel columns). Tests: 351 pass.

### Round 44: Reset to Defaults

- Every device (effects, instruments, modulators, racks, plug-ins) has Reset to Defaults: a round reset button in its title bar (a circular arrow, our own icon) and an item in its menu. It puts every control back where a new copy starts - the person's "Save as Default Preset" settings when there are some, otherwise the device's own defaults - and keeps its sample, pads, zones, chains and mappings; Ctrl+Z undoes it (`library::reset_device`). Assistants have it too (`reset_device` over MCP).
- The title's name keeps clear of the extra button, and a device panel is at least as wide as its name and buttons ("Saturating Limiter" was cut off). Single controls still reset with a double-click. Tests: 352 pass.

### Round 45: fixes from review, and the History panel

- Piano-roll keys play only with the main mouse button while the window has the focus (a right or middle press, or one held while the window was left, restarted the note every frame once the stuck-note check let it go). The held key remembers its track (`pr_key: (track uid, pitch)`), so its note-off reaches that track whatever is selected by then.
- Reset to Defaults tells three cases apart (`library::Reset`: Done, Already, Nothing): nothing changes and no undo step is added when the controls are there already or the device has none (a plug-in that isn't installed); the title button shows only on devices that can be reset; MCP `reset_device` answers an error for a device with nothing to reset and "nothing changed" when it is at its defaults (no edit, no undo step).
- History panel (like AudioCraft's): in the bottom area beside the Info View - "Set opened", then every step, the current one marked and the ones that can be redone greyed; a click goes back or forward to just after a step; Undo and Redo below. View > History Panel, Ctrl+Alt+H, or the clock button beside the Info View's "i"; it stays open between runs (`prefs.show_history`); assistants can toggle it (`run_command view.history_panel`). Tests: 352 pass.

### Round 46: review fixes

- Reset says "your saved default" only when one was read (`apply_default_preset` reports it; a damaged file, or one for another device, is skipped and the device's own defaults are used).
- The bottom panel closes and reopens with the History panel too (`close_bottom` / `open_bottom` remember it; checked: a double-click on the divider with History open shuts it).
- With the oldest undo steps let go (the undo limit), the first row of History and of the Undo History window reads "Earliest kept (N older let go)" instead of "Set opened" (`App::undo_dropped`, reset with a new Set).
- A jump of many steps (History panel, Undo History window) moves the Sets between the undo and redo lists in one go and copies and hands to the engine only the one arrived at (`App::step_history`); before, every step copied the whole Set and resynced the engine.
- The device title's buttons close up when Reset is hidden (a plug-in that isn't installed): no 18-point gap, and the name and SC button use the room.
- On a narrow window the History panel, then the Info View, give way so the Clip and Device views keep at least 420 points. Tests: 352 pass (no App test harness: the panel and history checks were run on the app through the control channel).

### Round 47: second review

- What the bottom area really shows is kept per frame (`App::info_shown`, `history_shown`): hover help goes to the status line whenever the Info View isn't on screen (a narrow window hid it with its switch on, and help showed nowhere), and the two buttons light for what shows - a ring when a panel is switched on but has no room. Clicking such a button makes room (the other side panel steps aside) or, with no room even alone, switches it off with a status message (`toggle_info_view`, `toggle_history_panel`, used by the buttons, View menu, ? / I keys and commands).
- Side panels must fit whole even with the Clip and Device views shut (no History cut at the window's edge).
- Closing the bottom panel hides History without switching it off (`history_hidden`): it comes back with the panel and after a restart.
- Redo, and a jump of many steps, keep an unfinished edit (a drag settling) as its own step first; the History panel and the Undo History window keep it before counting their rows (not while a button is held), so a click lands on the step shown.
- The History panel's Undo and Redo are greyed and don't answer with nothing to undo or redo.
- Reset says "your saved default" only when the saved preset set at least one control the device still has. Tests: 352 pass.

### Round 48: third review

- The "i" and History buttons judge by room, not switches (`info_fits`, `history_fits`, from `side_room`): the Info View comes first, so switched on but not showing means it doesn't fit even alone - a click switches it off and says so (it no longer switches History off for nothing). History, switched on but not showing, takes the Info View's place only when it would fit there (the Info View on screen and History fitting alone); otherwise it switches off, saying so. Switching either on without room says it is on but can't show.
- Both side panels are only hidden with the bottom panel (`info_hidden` beside `history_hidden`; their switches stay on, so they are back after a restart) and come back however the panel opens again (the divider, a double-clicked clip, the View menu...).
- Redo (and a forward jump) waits while a change is still going (a drag): it split the drag into two steps and lost the redo list; once kept, the change clears the redo list anyway.
- MCP undo answers from what happened (an unfinished edit is kept and undone: "Undone.", not an error).
- Opening a Set drops an edit not yet kept, so the new Set gets no undo step it never had.
- The Info View's switch is saved at once from the ? and I keys and the menus. Tests: 352 pass.

### Round 49: one door for the history, one layout for the side panels

- Every move through the undo history (Undo, Redo, the keys and menus, the History panel, the Undo History window, assistants) goes through `App::history_go(back, k) -> HistoryMove { Moved(n), Nothing, Busy }`, which first calls `App::settle_pending()`: while a drag is still going (a button down with an edit not yet kept) nothing moves (Busy); otherwise the unfinished edit is handed to the engine and kept as a step (`settle_edits` then `commit_now`) before moving. This fixes undo throwing away an unkept edit (an assistant's set_tempo then undo in one batch undid the step before), undo or redo mid-drag splitting the drag and losing the redo list, and the MCP undo answer (it reports what happened). The mouse state is read once per frame (`App::pointer_down`). Checked live: tools/mcp-batch-undo-check.py sends tempo 100, then a batch [tempo 140, undo] - tempo ends at 100 and the answer is "Undone.".
- Opening a Set while a button is down stops the drag and counts what that press still changes as part of the opened Set until the button comes up (`fresh_set_hold`): no undo step the Set never had.
- The side panels are decided in one place, `App::side_layout(area_w, views_min, info, history)`, which draws them and judges the buttons; switching one on (`set_info_view`, `set_history_panel`) leaves a request the bottom area answers when it draws, with that frame's room - no message from an old measurement taken with the views open, and a message when History has no room beside the Info View. Test: the layout's cases.
- The Settings checkbox for the Info View shows and sets what is on (`info_on`), so it matches the screen after the bottom panel was shut and brings the Info View back when ticked. Tests: 353 pass.

## Round 50 - history and drags

- Undo/Redo decide "busy" from the app's own edit drags (`self.drag`, a carried session clip), not
  from a mouse button: the person's Ctrl+Z mid-drag stops the drag first (it no longer points into
  the old Set); an assistant's undo waits only for a real edit drag (`history_go_assistant`).
- The history views no longer keep pending edits while drawing: an unkept change shows as a
  "(change in progress)" row, click counts include it, redo rows are disabled meanwhile.
- Plug-in windows open only on a frame after the engine got the Set (`engine_synced_frame`).
- Redo after a same-frame edit says why nothing could be redone; the Edit menu's labels count an
  unkept change; undoing back to the saved state clears the modified mark (`saved_pos`).
- History shown in the Info View's place uses a runtime order (`history_first`): the Info View's
  switch stays on and it returns when there is room.

## Round 51 - every drag, saved mark outside history

- `edit_drag_active` is the broad rule again (button down while a change waits, plus the app's clip
  drag and a carried clip); the person's undo stops every drag (egui's at once via
  `apply_stop_drag` after keys/MIDI, the clip payload cleared) and puts back what widgets changed
  later that frame (`drag_cut_frame`).
- Assistants' changes become their own step at once (mcp_one), so their undo is Busy only for a
  person's real change in progress.
- `changed_outside_history()` clears `saved_pos`: recovery, Tempo Follower, network tempo, a press
  held while a Set opens. Ctrl+S mid-drag saves the last kept step and keeps the drag whole.
- "i" brings the Info View back in History's place; Settings' tick clears `history_first`.
- History rows: at the undo limit with a change in progress the earliest row is greyed (let go).

## Round 52 - nothing mid-drag

- One rule: during an edit drag (button down while a change waits, the app's clip drag, a
  carried clip) Undo, Redo and Save don't run. Undo/Redo answer Busy with a status line; Ctrl+S
  is remembered (`save_waiting`) and saves once the mouse is released; MCP undo and save_project
  answer Busy. The drag cutting/reverting of round 51 is gone (`drag_cut_frame` removed).
- A tempo from the network goes straight to the engine (no empty undo step).
- Settings' Info tick is unticked while History has taken its place.

## Round 53 - no stuck drags

- `edit_drag_active` needs a button down (a change waiting, or a carried clip), so nothing stays
  blocked; `self.drag` is let go after two button-up frames. A held drag that changed nothing (a
  locator, a time selection) doesn't block: the person's undo lets it go; an assistant waits.
- A deferred save keeps the action that waited on "Save changes?" (`save_to_then`) and runs it
  after saving; the question closes meanwhile.
- `tempo_outside_history` writes network / Tempo Follower tempos into every history step (no
  undo brings an old tempo back); network tempos bump `edit_gen` for assistants.
- Column-width drags are edits as they move; Settings' Info tick unticked only while History is
  actually shown in its place; History off ends `history_first`.

## Round 54 - one gate for assistants, a save queue

- `person_busy()` (= `idle_drag_held() || edit_drag_active()`) gates every MCP call of level 2+
  (tools and run_command: edits, undo, saves) with a Busy answer.
- `save_waiting` holds a queue of actions; `SaveOutcome {Saved, Waiting, NotSaved}` tells
  "Save changes?" what this save did; a failed deferred save brings the question back.
- `tempo_outside_history` only rewrites steps that had the replaced tempo (a person's own tempo
  step still undoes), bumps `edit_gen`; the follower's tempo is clamped like the engine's; a
  network tempo settles a pending edit instead of syncing it raw.
- Column-width drags mark `layout_dirty` (counts as a change, synced once on the release).

## Round 55 - gate by effect, a save per request

- MCP while `person_busy()`: history/save/export/replace calls (and run_command `file.*`,
  `edit.undo/redo`) answer Busy by name; any other call runs against a snapshot and, if it
  changed the Set (dirty, layout_dirty or edit_gen moved), the change is taken back and the
  answer is Busy. Rated levels no longer decide it.
- `save_waiting: Vec<(Option<PathBuf>, Option<Pending2>)>`, one entry per request (`None` = the
  Set's file when it runs); failed saves and entries after a Set-replacing action go to
  `pending_queue`, which asks "Save changes?" again one at a time (also for an untitled Set whose
  save fails).
- `replace_song` clears `layout_dirty`; `sync_engine_now()` hands a Tempo Follower / network
  tempo to the engine (an edit being made settled first; a column width left alone).

## Round 56 - refuse before running

- MCP while `person_busy()`: only read-only calls (level 0) run; every other call (edits,
  transport, launch, record, selection, view, undo, save) is refused before it runs - nothing
  done, nothing settled, no rollback.
- Saves waiting for a release: all saved first (each to its own file), then their actions go
  through `pending_queue` (re-asked if the save failed).
- The Tempo Follower re-syncs the engine only when the engine's tempo disagrees (no full copy
  per followed beat). Doc comments of `sync_engine_now` / `tempo_outside_history` restored.

## Round 57 - follower resync by hand-over count

- `Engine::syncs()` counts Sets handed over; the Tempo Follower resends the Set when a hand-over
  happened since the last glance (`glance_syncs`) or the engine reports another tempo.
- `tempo_outside_history` returns early for the tempo the Set already has.
- Saves waiting for a release: an action runs right after its save worked; failed ones go to
  `pending_queue`, which isn't drained while the person presses or holds a drag. `replace_song`
  moves waiting saves' actions into the queue instead of dropping them.
- Control channel `app.command` refuses while `person_busy()`; MCP calls with no level go on to
  their usual refusal instead of Busy.

## Round 58 - actions one at a time, exact follower check

- `pending_queue: VecDeque<(Pending2, ask)>`: after saves that waited for a release, actions join
  the front in order and leave one at a time (no dialog open, no press); `ask` = always show
  "Save changes?" (failed save, or carried over from a replaced Set), else the action just runs.
- The engine keeps the hand-over count with its Set (`sync_song_counted`, `Rt::song_syncs`) and
  publishes the one the follower moved (`Glance::followed_syncs`); the screen resends only when a
  later Set went over. `tempo_outside_history` returns whether it changed anything; a repeated
  network tempo doesn't resync.
- Control channel: `app.command` busy refusal is `{"ok": false, "busy": true, ...}` and not given
  while the script itself holds a button (`ui.click` hold until `ui.release`).

## Round 59 - one rule for queued actions

- `pending_queue: VecDeque<Pending2>`: every queued action (after saves made on a release, a
  failed save, one carried over from a replaced Set) leaves one at a time through `request`, which
  asks "Save changes?" whenever the Set is unsaved and respects the question's setting and
  pictures. No more flags.
- Tempo Follower: resend on a hand-over after it moved, or whenever the engine plays another
  tempo; a rebuilt engine (sample-rate change) keeps its hand-over count.
- Control channel: `script_holds` is set only from accepted input (`ui.click` hold, `ui.drag`),
  cleared by an accepted button release and whenever no button is down.

## Round 60 - must_ask

- `pending_queue: VecDeque<(Pending2, must_ask)>` and one function, `run_queued`: must_ask (its
  save failed, or the Set was replaced before its save ran) always shows "Save changes?" whatever
  the setting (in picture runs: a notice, not done); otherwise `request`'s usual rule.
- Tempo Follower: no comparison with the glance's tempo (read at another moment); a Set handed
  over without a count sets the engine's count to unknown (`u64::MAX`), so it never matches.
- Control channel: `script_hold` records the button and waits until its press is seen down
  before a no-button frame ends it (gives up after 600 frames unseen); a release of another
  button doesn't end it.

## Round 61 - held buttons from the script's own requests

- control.rs: `held: BTreeSet<button>` changes only on accepted `ui.click` (hold adds, a plain
  click removes, `count: 0` does nothing) and `ui.release` (one button, or all); `dragging` covers
  a `ui.drag` until the injected queue is idle. Emptied when queued input is withdrawn
  (`take_injected_withdrawn`, waiters told as `poll_input` would) or a connection ends (the server
  is started with `serve_with` and an `ended` signal). No frame-based guessing, no timeout.
- `Queued {Saved, SaveFailed, SetReplaced}` for `pending_queue`: a failed save always asks (in a
  picture run the action runs, with a notice); a replaced Set says its changes are gone, then the
  usual rule for the Set open now.

## Round 62 - whose drag, delivered presses, queue gate

- control.rs: `held: BTreeMap<button, delivered>`; delivered once the injected queue is idle; a
  withdrawal drops only undelivered presses; a connection's end checks, once the host's releases
  have run, which held buttons are no longer down (another connection's holds stay).
- `person_change` / `drag_by_script` (noted at the end of each pass from
  `WindowHost::injected_pass`): a script holding its own button is exempt from Busy only when
  the change/drag in progress is its own (`script_owns_drag`).
- `queue_blocked()`: questions, recovery, renaming, export, Settings and file pickers block the
  queue; tool windows don't. `replace_song` relabels queued SaveFailed entries as SetReplaced and
  says when a save asked for during the drag was lost.

## Round 63 - owner at the press

- `press_by_script`: set in `logic()` on the pass that carries a press (`injected_pass()`), cleared
  when every button is up. Every drag (app drag, carried clip, knob) belongs to its press; a change
  counts as the person's unless it happened under a script's press (`person_change`).
  `drag_by_script` / `had_drag` removed.
- control.rs: `held` values count presses still to land (a held double-click is two); a press is
  marked delivered in the injected pass that carries it; an injected release of a held button
  (the script's, or the host's after the last connection ended) ends the hold - no reading of the
  real mouse. Connections still share one `held` (requests carry no connection id).
- `queue_blocked` includes the assistant Allow/Deny window; one notice when a Set replaced waiting
  saves.

## Round 64

- Control channel: `app.command` is refused (`busy: true`, nothing done) whenever any mouse button is down, whoever holds it. The script-ownership guessing is gone: `press_by_script`, `person_change`, `script_owns_drag`, the per-button hold map, the drag owner, `ended`/`ended_check` and `ServeOptions` (back to `server::listen` and plain `poll_input`).
- Save requests made during an edit drag are `Deferred` entries in `save_waiting` (`Save(file, action)` or `Act(action)`). Each is handled whole after the release, one per frame, and only when `queue_blocked()` is false (questions, modal steps, Allow/Deny, file pickers open or about to open). A save that worked runs its action; one that failed brings "Save changes?" back. `pending_queue`, `Queued` and `run_queued` are removed.
- `replace_song` turns saves still waiting into their actions and says the earlier Set's changes are gone only when that Set was still modified.
- Checks: 354 tests pass; the batch undo check passes; capture-popups `keep` + `drag` + `cmd` passes; rebuild_check is at 88%.

## Round 65 - bugs, leftovers and unused files

The person asked: "find bugs, duplicate or redundant code and remove what's not needed".

- **How it was searched.** Clippy over every target (default lints, then a bug-focused set: identical match arms, shared branch code, redundant clones, locks held through a `match`, needless `Option`s), a scan for values computed and then thrown away (`let _ = x;`), a scan for `len() - 1` on lists that could be empty and `unwrap`/`expect` outside tests, and the duplicate-block scanner again (6 and 10 lines).
- **Bugs fixed.**
  - Live Set import: an unwarped audio clip's fades are stored in seconds, but were read as beats (the reader was given the tempo and ignored it), so they came in at 60 / tempo of their length - half at 120 BPM. They now go through the same seconds-to-beats rule as the clip's own times. Test: `unwarped_fades_turn_from_seconds_into_beats`.
  - The clip panel's title strip took a double-click and did nothing with it; it now renames the clip (like Ctrl+R), and its hover text says so.
- **Redundant code removed.** 21 "computed, then thrown away" leftovers: an inverse FFT plan the stem splitter built and never used; a never-used repaint handle passed through `start_output`, `open` and `build`; unused parameters (`draw_spectrum`'s `_prev`, `fader`'s colour, `stop_square_ui`'s playing flag, the control bar's `arrow_btn`'s app); unused locals in the session header, the new-track namer, the kit view (an outline that was never drawn; the comment now says the shown pads are a lighter grey), the device panel, the arrangement ruler and the plug-in lookup. Clippy's machine-safe fixes: 48 (mostly needless `.clone()`s, plus a late initialisation, a `.last()` on a double-ended iterator, `is_multiple_of`, auto-derefs). The rack's always-true test is now a check when building.
- **Duplicate code merged.** 20 more effects (in `fx.rs`, `fx2.rs`, `fx5.rs`, `drumsamp.rs`) use the shared `plugin_basics!` instead of writing `info` / `set_param` / `param` out; the MCP `add_clip` and `set_clip_notes` read notes through one `parse_notes`.
- **Checked and left alone.** The identical match arms clippy lists (19) are deliberate readable lists (quantization tables, browser icons, MCP levels), not copy mistakes. The 224 collapsible `if`s and the indexed loops in the sound code are style (the loops are written for speed). Every `len() - 1` and `unwrap` outside tests is guarded.
- **Files deleted** (nothing builds them; `tools/remove-unused-files.ps1` now finds nothing): the 38 unused `vendor/crates` folders and soundcraft-dsp's five unhooked modules (R10), the phase-0 probe `tools/craftlibs-probe`, the empty `docs/out`, and the `Cargo.lock` files inside the three soundcraft path crates (Cargo only reads the root one; `build-files.txt` no longer names one).
- Checks: `cargo build --release --offline --locked` builds; `cargo test --offline --locked`: 354 pass with no warnings, including both sound golden tests (unchanged) and `every_vendored_crate_is_whole`.
## Round 66 - MCP review fixes

- "New token" (or any port/token change) no longer leaves MCP stopped: dropping `McpServer` now joins its thread, so the port is free before the new server binds; and a start that fails is retried every 2 s (`McpState::retry_at`, status "... (trying again)") instead of being recorded as running. Test: `a_restarted_server_gets_its_port_back`.
- "Allow all" holds only for the permission level and "Ask me" setting it was given under (`allow_all_under`); changing either ends it (logged). It also lets through every change already waiting, in order.
- add_clip in the Arrangement clears only the time the new clip takes: clips reaching past it are split at its edges (`model::split_clips_at`, as comping does), and the reply says how many were replaced or cut.
- select checks every argument before changing the view or selection; a clip number without a track, or a scene and a clip together, is refused.
- wait_for_change compares playing clips by track id, not position, so adding or deleting a track can't report a launch on the wrong track.
- The live instructions lost their runs of spaces (missing `\` continuations).
- `ablecraft --mcp`: new_set, load_demo and open_set keep the 100-step undo limit (`keep_for_undo`).
- save_set makes a folder named in the file (mixes/song), and refuses an empty name instead of writing a hidden ".ablecraft".
- A connection thread that fails to start gives its connection slot back.
- Tests: 356 pass (new: `edits_take_only_what_they_need`, `a_restarted_server_gets_its_port_back`).
## Round 67 - MCP review fixes (second pass)

- An assistant's new_set, load_demo or open_set now opens the Set the way File > New / Open do (`App::replace_song`, the file path cleared, or the opened .ablecraft's own), so Ctrl+S and save_project can't write it over the person's file (`Studio::replaced`).
- open_set opens only from the MCP folder (`inside`), like save_set and export_audio; the module header says so.
- add_clip refuses a bar past 9998 or a value that isn't a number, holds a clip's end to bar 9999, and refuses audio and group tracks (MIDI clips only, as set_clip_notes expects).
- `model::split_clips_at` leaves no fades at a cut: the left piece loses its fade-out, the right its fade-in (comping, cut time and add_clip all use it; the sound golden tests are unchanged).
- export_audio in the running app is checked on the spot (`mcp::export_job`) and rendered on a worker thread with a copy of the Set; the answer is sent when it finishes (`McpState::exports`), and the HTTP wait for an export is 30 minutes longer. Checked live: live_state answered in 0.02 s while a 7 s export ran.
- After an assistant's change the selection is found again by identity (track id; scene, or start and length), not list position; a clip that was cut or removed is deselected, and the editor's picked notes are cleared when the notes were rewritten.
- The HTTP server reads a request's body before any refusal (Windows reset the connection otherwise); checked live: a wrong token with a 200 KB body gets its 401 message.
- Changes the person allowed (Allow, Allow all, or asking switched off while they waited) aren't refused by the per-minute limit; switching "Ask me" off lets the waiting changes run.
- wait_for_change and export_audio in a batch answer that they must come on their own.
- Tests: 356 pass (`edits_take_only_what_they_need` covers open_set, add_clip limits, audio tracks and fades at cuts).
## Round 68 - MCP review fixes (third pass)

- An assistant's new_set, load_demo or open_set no longer wipes the person's Set: it becomes an undo step again (Ctrl+Z brings it back), and the new Set is unsaved with no file (`changed_outside_history`, path cleared, playback stopped, selection reset), so Ctrl+S asks where to save and closing asks to save. A notice says so when the person's Set had a file. `Studio::replaced` is a plain flag; `App::replace_song` is private again. Checked live: after load_demo the Set is unsaved with no file; undo gives the 4-track Set back.
- Clips have a run-time id (`Clip::id`, not saved; a new clip gets a new one, edits and copies keep it). The selection and the note editor's clip are found again by track id, place and clip id, so a clip an assistant puts in the same place is not selected in its stead.
- The note editor's picked notes are cleared when the notes of the clip open in the editor changed at all (not only their count).
- Fades and cuts: `ArrClip::split` (used by `split_clips_at` and Split at the insert marker) keeps a fade that ends before the cut with its piece and carries one the cut runs through into the other piece from the level it had reached (`fade_in_from`, `fade_out_to`, saved only when not 0, so older Sets are unchanged). `engine::fade_gain` plays those levels and the Arrangement draws them; dragging a fade by hand makes it a plain fade again. Test: `a_cut_through_a_fade_changes_nothing` (cuts inside, past and twice through fades give the same level at every moment). Split at the insert marker no longer copies both fades to both pieces. `ArrClip::new` replaces 30 literal clip placements.
- Assistants' exports are held to 20 minutes of Arrangement (a 5.1 Set a third of that; the whole render is held in memory), and add_clip to bar 998. One live export at a time: another is refused while one renders (checked live). Every export already goes through the crash-safe writer (a temporary file renamed when done), so a half-written file never appears.
- The Allow window says what Ctrl+Z can do: files written can't be taken back; a replaced Set comes back unsaved and no longer tied to its file; the rest undoes (`undo_note`, tested).
- Tests: 358 pass.
## Round 69 - MCP review fixes (fourth pass)

- Fades on cut pieces stay editable: a fade longer than its piece is drawn and its handle placed inside the clip (the line runs to the level it reaches at the far end), and dragging one fade makes an over-long other fade give way (it keeps its start or end level) instead of blocking it at 0. Ordinary clips behave as before.
- The Allow window lists every change in a message ("wants to make these N changes together"), at most 8 (`MAX_ASKED`; a message with more is refused whole, checked live). Only the listed changes skip the per-minute limit; reads in the same message, and changes let through by switching "Ask me" off (which the person never saw), count toward it.
- The clips picked with the selected one (`multi_clips`) are kept by identity across an assistant's change too, or let go.
- `App::fresh_set_view` is the one reset for another Set on screen - playback stopped, nothing selected (clip, picked clips, time selection, scene, locator, device, header), note editor let go, insert marker at the start - used by `replace_song` (File > New / Open) and by an assistant's new_set, load_demo and open_set.
- Clip ids are unique: duplicates and pastes get new ones where they are made, a cut's right piece is a new clip, and `Song::fix` gives any other copy that still shares one (a pasted track, a Ctrl-drag, stems) a new id - the one met later keeps the clip's place in line. Test: `every_clip_has_an_id_of_its_own`.
- Tests: 359 pass.
## Round 70 - MCP review fixes (fifth pass)

- The Allow window remembers the calls it listed (`McpPending::asked`); Allow runs those without counting toward the per-minute limit, and any other change in the message that would need asking (one the permission level allowed only after the window opened, say) is refused, unless "Allow all" is on. "Allow all" lets the other waiting messages through counted toward the limit, as switching "Ask me" off does.
- Create Fades makes plain fades from and to silence (`fade_in_from` / `fade_out_to` set to 0), also on a piece cut out of a longer fade.
- Grabbing a fade handle changes nothing until the pointer moves 2 points (`Drag::Fade::press`), so a cut piece keeps its carried level and its over-long fade when only clicked.
- Paste Time and Duplicate Time give the pasted clips new ids; pasting or duplicating a track gives its clips new ids (`Track::fresh_clip_ids`), so the originals keep theirs wherever the copies land. Test extended.
- Live Set import: fades are capped to the clip together (both shortened in proportion when they'd overlap), not at 64 beats. Still unverified against a real Set: that unwarped clips keep fades in seconds; the Set's first tempo is used, as for those clips' times.
- HTTP: Host, Origin, path, method and token are checked before the body; a refused request has at most 64 KB of its body read before the answer (an honest one gets its 401 rather than a reset; checked live with 40 KB), and a request has 10 s in all to arrive (`Deadline`), so a stalled client frees its thread (checked live: 9.4 s). A connection over the 8 gets a 503 with Retry-After instead of being dropped (checked live).
- Tests: 359 pass.
## Round 71 - review fixes (sixth pass)

- Create Fade lengthens only fades shorter than its short one (a longer fade the person drew stays as drawn); a fade that carries a level from a cut is made to start or end at silence, within the clip.
- The Allow window shows every change with all its arguments (`describe_call_full`) in a box that scrolls past 240 points (`craftdlg::question_detail`); the log keeps the 90-character form (`describe_call`, `short_list`). Pictured live with a 120-note clip: the whole list is there, with a scroll bar.
- Pasting an Arrangement clip pastes it whole - its offset into the clip and its fades - as a new clip; a Session clip is still placed from its start.
- HTTP: every header line is read through a bound (what is left of `MAX_HEAD`), so a line with no end is refused with 431 at once (checked live with 200 KB) instead of being held for 10 s; a first line over the limit gets 414.
- A selected Session clip is found again by its id on the track when an assistant adds or removes scenes above it.
- The per-minute limit counts only calls that pass the permission check and that the person wasn't asked about; refused calls and allowed changes don't use it up.
- The 503 for a connection over the limit is sent after reading the request through its Content-Length (up to `MAX_HEAD` + `REFUSED_BODY`, within 200 ms); checked live with a 30 KB body.
- `Song::fix` and `Track::new_take_lane` have their own doc comments back.
- Tests: 359 pass.
## Round 72 - one rule for the selection

The person noted that each fix kept exposing selections pointing at the wrong clip or track, and asked for one pass instead. `src/selkeep.rs` is that pass: `App::keep_selection` runs at the start of every frame (after last frame's edits and this pass's assistant calls, before any key or click acts) with the rules in `selkeep::keep`, a plain function over the Set and the selection, so it is tested directly:
- a selection the code set since the last frame is taken as chosen;
- one left as it was while the Set changed follows its track (by id), device (by id, on the same track) and clip, the note editor's clip and the clips picked with it (by clip id, at its old place first): Paste Time, scenes added above, tracks deleted before it, re-sorting;
- a selected track that is gone leaves Main and no device; a selected clip that is gone is let go, unless a clip made since sits in its very place (pasted or recorded into the selected slot, consolidated - told by its id, ids only grow), never an older clip that slid there;
- when the selected clip becomes another clip, the picked notes are let go unless picked with it, and the picked clips unless the new one is among them (an assistant's select, a fade-handle grab, Create Fade's menu, an Arrangement paste...).
Delete Track marks its choice (`selection_chosen`: the track that moved into the deleted one's place stays selected, as before) and clears the device. The assistant's strict check (`restore_selection`) now also leaves Main and no device when the selected track is gone. Tests: `the_selected_clip_follows_its_clip`, `the_selected_track_follows_its_track`, `picks_go_with_the_clip_they_were_made_in`.

Also:
- Create Fade fits each new short fade into the room the other leaves (as the handle drag does), shortens fades made silent-ended from a cut so the two fit, and marks the Set changed only when something changed.
- Arrangement paste takes its time on the lane (`Track::replace_range`: clips there are cut at its edges, the part under it goes, the lane stays sorted) and selects the pasted clip by id.
- Copies get their own clip id where they are made: a Session Ctrl-drag copy, the copy an Alt-drag leaves behind, Clip to Arrangement.
- MCP connections: a slot is given back by a guard (`ConnSlot`), also when its thread panics or can't start; "busy" answers are written by one thread of their own fed through a 16-deep queue, so accepting never waits on them.
- Tests: 362 pass.
## Round 73 - the selection rule, loosened where it was too strict

- A Session selection is a place as well as a clip: when its clip is gone (Cut, Delete) the slot stays selected while its cell exists, so Ctrl+X then Ctrl+V puts the clip back in its slot (checked live through the assistant channel: the slot kept its selection and got the clip back; the Arrangement was untouched). The cell is found by its track's id and its scene's id - scenes now have a run-time id like clips (`Scene::id`, `Scene::new`, not saved; duplicates made unique in `Song::fix`) - so a selected slot, empty or not, keeps its row when scenes are added or removed above.
- The selection is taken as set afresh (`selection_chosen`) whenever the Set is opened or replaced (`fresh_set_view`, also for an assistant's new_set, load_demo, open_set: the new Set's track ids may repeat the old Set's) and after every Undo and Redo (`after_history`: the clip put back in its place stays selected).
- A picked or selected Arrangement clip moved to another track is found there before it is let go.
- Returns are followed by id too (a return deleted before the selected one); a device number left from another track's chain, when the track changed without the person choosing it, is let go.
- Picked notes carry a quick check of the clip's other notes (`notes_check`, by place in the list): when those were reordered or replaced under unchanged picks (a sort, Quantize, Undo, notes cropped), the picks go; moving the picked notes themselves keeps them (the note editor never re-sorts during a drag).
- Tests: 365 pass (`a_selected_slot_stays_a_place_to_paste_into`, `picks_and_returns_are_found_where_they_went`, `picked_notes_go_when_the_notes_are_reordered`, besides round 72's).
## Round 74 - one setter for the selection

The person traced why each selection fix exposed the next: the keeper guessed "set on purpose" from "changed since last frame", so code that deliberately set the same number (Group, a hot-swap, Delete Track, a Set replaced) was second-guessed, and each round added one more `selection_chosen()`. As asked, every selection change now goes through one setter:
- `selkeep::Selection` holds the selected track, device, clip, the note editor's clip, the picked clips and the picked notes with private fields: getters to read, setters (`set_track`, `set_device`, `set_clip`, `set_editor`, `set_multi`, `set_notes`, `multi_mut`, `notes_mut`) to change, and every setter records the change as chosen. `App::sel` replaces the six fields `sel_track`, `sel_device`, `sel_clip`, `pr_for`, `multi_clips`, `pr_sel`; about 420 lines were converted mechanically, so a new path can't set the selection without being recorded - the compiler refuses a direct write.
- `Selection::keep` takes what a setter set as it is, whatever its value, and follows by identity only what nothing set while the Set changed. `selection_chosen` and the "changed since last frame" guess are gone.
- Undo and Redo follow by id like any other change (`after_history` runs the keeper at once; the undo steps keep the clip and scene ids): after Paste Time then Ctrl+Z the clip that was selected is, not its neighbour at the old number.
- An Arrangement clip that is gone gives way only to a clip on its track that starts where it did (put back by an Undo, a consolidation, a recording) - not to a leftover of another clip cut there (the "made since" id mark is gone).
- The note check builds the picks as a mask once a frame (one pass over the notes; Ctrl+A in a 20,000-note clip no longer compares every note with every pick).
- The assistant's strict check remembers a selected empty slot by its track's and scene's ids, and keeps a slot whose clip it cut while the slot stays empty (checked live: Cut then Paste through the assistant puts the clip back in its slot); a slot it filled is let go. Its `select` lets go of the device when the track changes.
- `validate_selection` keeps an empty slot that still exists, drops picked notes past the end of the clip (it used to do nothing), and uses the setters only when it changes something.
- Tests: 367 pass (`undo_keeps_the_clip_not_the_number`, `a_selection_set_on_purpose_is_kept`, the others on the new API).
## Round 75 - MPE fixes

- Live MPE expression is taken from the engine's queue every block for every track, whatever its instrument, and the queue is emptied after the tracks (entries for tracks that are gone too): it no longer grows on tracks whose instrument doesn't take per-note expression.
- Live expression is kept by channel and note (`TrackRt::live_expr`), with the order the notes were pressed in: two notes of one pitch on two channels each keep their own; a channel's note-off sends a "note ended" entry (lane 3) that lets only its own go; held keys are counted per press (one release no longer forgets the other). Of two live notes of one pitch, the one pressed last speaks for the per-note instrument.
- MPE input (Settings > Link, Tempo & MIDI): Auto (default; on once the controller sends the MPE Configuration Message - RPN 6 on channel 1 or 16 - or plays notes on two of channels 2-16 at once), On, Off. Only then do channels 2-16 carry per-note expression (48-semitone bends) and are their bend, slide and pressure kept from reaching a per-note instrument whole (`Rt::live_mpe`); a plain keyboard on channel 2 bends normally. Rescan clears the detection.
- Splitting a note cuts its expression (`Expr::split`): each half keeps its part of every curve, stretched over its length, meeting at the value at the cut (a 0 -> +12 rise is heard once). Test: `a_split_note_cuts_its_expression`.
- Expression lanes are held to their 8 points: every edit uses the clamped count, and `load_set` brings a file's larger counts back (`Expr::tidy`). Test: `an_overfull_expression_lane_is_held_to_its_size`.
- Grain (all four): the bend range follows RPN 0 like the other instruments (the engine's 12-semitone note expression now bends 12, not 2); a note's own expression is kept by note for the block and given to its voice when it starts (`nexpr`, as the Duo Synth does), and only to held voices - not to one of the same pitch fading out. Tests: `the_bend_range_follows_rpn_0`, `a_new_voice_takes_its_notes_expression`.
- The engine closes the bend-range setting with the null RPN (CC 101/100 = 127) each time it sets it, so a later CC 6 changes nothing.
- Engine test: `live_note_expression_never_piles_up_and_keeps_each_channel`. Tests: 372 pass, both sound golden tests unchanged.
## Round 76 - live MPE input by the specification

The reviewer noted the remaining bugs had moved to live controller input, which follows the MPE specification closely, and suggested testing it against a recorded MIDI log. The live input is now one unit, `midi_in::MpeIn`, fed raw messages and tested with an MPE performance written out message by message (`an_mpe_controller_is_read_by_the_spec`, `a_mapped_note_is_no_mpe_note`):
- Expression sent just before a note-on (slide, pressure, bend) is kept per channel and the note starts with it.
- The member channels' bend range is the controller's: RPN 0 on a member channel sets it (a LinnStrument at 24 bends 24), the MPE Configuration Message puts it back to 48.
- Auto switches on only when the controller sends its MPE Configuration Message (RPN 6 on channel 1), and off again when it sends one with no member channels; the guess from notes on two channels is gone (a keyboard on 2 with pads on 10, a split keyboard, a stuck note no longer trip it). Rescan starts the unit afresh; All Notes Off / All Sound Off ends the notes it covers (on channel 1, every channel); MIDI-mapped notes are controls, not MPE notes.
- A note's expression, and its end, go to the tracks its note-on went to, wherever live input points by then.
- Live notes (keyboards and the computer keyboard): each note-on remembers its tracks (`App::live_routes`), and its note-off goes to the same ones - switching tracks before letting go no longer leaves the note, its expression or an External Instrument's note hanging.
- The engine's live expression queue merges a newer value for the same track, channel, note and lane, and holds at most 4,096 entries (`Rt::queue_note_expr`), so it stays small while nothing renders.
- Grain Studio mono legato: the next note takes its own expression (or none), not the last note's bend (`mono_legato_takes_the_new_notes_expression`).
- Splitting a full expression lane drops the points next to the cut, so each half keeps the curve's far end (test extended).
- Not verified: a real MPE controller (none here); the log-based test follows the specification's message order.
- Tests: 375 pass.
## Round 77 - one identity per note, from MIDI input to the voice

The reviewer traced the remaining MPE bugs to one cause: expression tracked notes by channel and pitch while note-ons, note-offs and voices used pitch alone. As suggested, every note now has one identity end to end:
- Live notes: `App::live_key((port, channel, pitch), ...)` gives each note-on an id (`LiveNote`), and its note-off goes to the same tracks with the same id - two same-pitch notes from two channels or two keyboards are two notes. The note-on and the expression it starts with reach the engine under one lock, so they always land in the same block. The computer keyboard uses `KEYS_PORT`.
- The engine's events carry the id (`Ev::id`, `LiveEv::id`): clip notes get `CLIP_NOTE_ID` plus their place in the clip, live notes theirs; MIDI effects that move a note keep it (MIDI Pitch transposes in place, Chord's added notes share it), so a note's expression - live or the clip's - reaches it behind a transpose. Live expression is kept by id (`TrackRt::live_expr`, `live_held` holds (pitch, id)); the queue merges by track, id and lane, so a retriggered note (a new id) never has its start values merged into the last note's.
- Instruments: `Plugin::note_ids`, `note_on_id`, `note_off_id`, `note_expression_id` (vendor/soundcraft-dsp, defaulting to the plain calls). The Duo Synth (`run_block_id`) and the four Grain instruments keep each voice's id: a note-off lets go of its own voice, expression finds its voice by id. For instruments that know pitches only, the engine holds a note-off back while another live note of that pitch is still down (`deliver_notes`), so one release no longer stops both. The oversampling wrapper passes ids and expression through.
- MPE state per port (`App::mpe_ports`, `midi_in::MpeIn::new`): a second keyboard on channel 2 no longer ends the controller's channel-2 note, and RPN messages from two devices don't mix. Announcements are remembered by port name in Settings (`prefs.mpe_ports`), so Auto stays on across a rescan or restart until the controller withdraws it.
- A channel's stored bend, slide and pressure go when its note ends, on All Notes Off and on a new Configuration Message; the bend is stored as sent and scaled by the range when used (a range change rescales a bend in progress at once).
- Rescan lets go of the notes MIDI ports had down (`midi_rescanned`). The `mpe_input` doc comment says what Auto does now.
- Tests: 376 pass (`notes_are_told_apart_by_id`, `a_same_pitch_note_off_waits_for_the_last_on_a_pitch_only_instrument`, `live_note_expression_never_piles_up_and_keeps_each_note` with a retrigger, `an_mpe_controller_is_read_by_the_spec` with range changes and the next note at rest); both sound golden tests unchanged.
- Still not verified with a real MPE controller (none here).
## Round 78 - no hanging notes

The reviewer's main risk: Duo and Grain release a voice only by its id, and several note sources sent note-offs whose id didn't match. Every round so far was built and its tests run (`cargo test` and the release build, recorded above); this round adds the play-test asked for.
- Safety net: in the Duo Synth and the Grain instruments a note-off whose id no sounding voice holds lets go of every voice of its pitch, so a note never hangs, whatever the note source.
- MIDI Latch remembers the id of each note it latched (`MidiFxState::latched`) and lets it go with that id (Toggle's second press, a new chord).
- MIDI Echo: each copy has its own id (`derived_id`), the same on its note-on and note-off, so the original's note-off doesn't cut its echoes.
- Clip notes' ids come from their source: the clip's run-time id and the note's place (`clip_note_id(clip.id, index)`), so a legato launch's old clip or notes routed in from another track never release this clip's voices.
- The hold-back for pitch-only instruments works on the pitch the instrument received, after the MIDI effects (`DevRt::sounding`, kept by `deliver_notes`), and holds a note-off back only while another note at that pitch comes from a live key still down - never for a clip note or for a note whose key-up went missing. A fast repeat of a key no longer holds its own note-off.
- Live notes: a note-off reaches the note it ends even when the track's input changed while the key was down; the input set away from the keys ends the notes held; Stop clears the held live notes and their expression (the instruments let every note go); clip notes past the 1,024-note limit don't start (they could never be stopped); past 256 live notes down, the oldest is sent its note-off rather than forgotten.
- MPE per port, per message: each live MIDI message carries whether its own port speaks MPE now (`live_midi` entries), replacing the engine-wide switch - a plain keyboard on channel 2 keeps its pitch bend on the Duo while an MPE controller plays on another port, and a change of the MPE input setting counts from the next message.
- Play-test (`play_test_no_note_hangs`): MIDI Latch (Toggle), MIDI Echo, and a +12 transpose with two fingers on one pitch, rendered through the engine into the Duo Synth and the Subtractive Synth: one finger up, the note still sounds; everything up (and unlatched), every track falls silent. Checked that it fails when the hold-back is switched off.
- Selection: the single setter the reviewer suggested is in since round 74 (`selkeep::Selection`, private fields, every change through a setter).
- Tests: 377 pass; both sound golden tests unchanged.
## Round 79 - racks, the pedal, and Duo's Plucked engine

- Instrument Racks: the track's held live notes and each note's own expression go into the rack and on to every chain's instrument (`NoteCtx`, also into racks inside racks), so a synth in a rack keeps one of two same-pitch fingers sounding when the other lets go, and a per-note instrument in a rack gets its notes' expression (`takes_note_expr`: a rack counts when an instrument in it takes expression). The rack no longer builds its macros' names as text, nor copies its macro map list, every block.
- Sustain pedal: the notes it holds over keep their ids (`Events.3` is (pitch, id)); pedal-up lets each go by its own id, so a key pressed again while the pedal is down keeps sounding on the Duo.
- Duo's note-off without a matching voice (the voice taken by another note, or a source that lost the id) lets go only voices of that pitch that have no id - never another finger's note; one already letting go just goes on. Grain the same.
- Duo: the modulation slots' control names are fixed strings (no `format!` on the audio thread); a reused voice starts with its filter at rest (no click); the Plucked engine is a delay line read a fractional length back, its length following the pitch as it plays - the pitch bend, a note's own bend and the Pitch slot move it, so a Plucked and a Shaped engine stay together - and holds a 20 Hz string at 192 kHz (`KS_MAX` 9,728).
- Hi-Quality (oversampled) effects get their working buffers' room in `prepare` (none on the audio thread's first block), and a sidechain key shorter than the block is held at its last value, so the inner effect always gets the key length it is told.
- Two lines run together by earlier edits (a closing brace and the next statement on one line, engine.rs and app.rs) are split again; the brace near the end of the render loop was already balanced.
- Play-test extended: the Duo and the Subtractive Synth inside an Instrument Rack too (two fingers on one pitch behind a transpose); checked that it fails when the rack gets no held notes. New tests: `the_pedal_and_lost_note_offs_spare_other_notes`, `a_plucked_string_bends` (bent while ringing: the period follows). 379 tests pass; both sound golden tests unchanged.
- Selection: the single setter has been in place since round 74 (`selkeep::Selection`).
## Round 80 - short samples, Hi-Quality, and odd latencies

- Grain: a sample too short or unreadable no longer drops the block's queued notes - they come and go as with no sample, so a key let go meanwhile isn't left sounding once a good sample is back (`a_short_sample_loses_no_note_off`).
- Hi-Quality switched on or off: the new instance (oversampled or not) is made outside the engine's lock with the new devices (`prepare_devices` compares each device's kind and Hi-Quality with the running one's, `device_ids` gives both), so the audio doesn't wait for it; tested in `new_devices_are_made_outside_the_lock`. The old instance's reverb or delay tail still stops at the switch: the new instance starts empty.
- Delay Compensation with Hi-Quality: an inner latency that is odd at the doubled rate gets one more doubled-rate sample of wait (`Oversampled::pad`), so the reported latency is exact - no half-sample comb against a parallel chain (`an_odd_inner_latency_is_still_whole_samples`; without the pad it measures 23.5 against 24).
- Duo's Plucked engine starts unplucked (`ks_len` 0), so its silence guard does what it says: chosen while a voice sounds, it stays silent until that voice's next note.
- The Hi-Quality wrapper passes `display_points` on.
- A list of findings sent by mistake mid-round (Clear Missing, `.sesx` sessions, `layout.rs`) belongs to another project: nothing in AbleCraft has them, and nothing was changed for it.
- Earlier items the review lists as open are in place: the single selection setter (round 74, `selkeep::Selection`), and from round 78 MIDI Latch's latched ids, MIDI Echo's own ids (`derived_id`), clip ids from the clip (`clip_note_id(clip.id, ..)`) and MPE per port per message (`live_midi` entries).
- Tests: 381 pass; both sound golden tests unchanged.
## Round 81 - Hi-Quality keeps its tail, and the no-sample paths

- Switching Hi-Quality makes a new instance (oversampled or not); the one it replaces now rings its tail out on silence beside it (`DevRt::retiring`, `ring_out`, up to 10 s) instead of stopping dead, and is let go at a later sync on the thread that syncs, not the audio thread. The Looper is left out of Hi-Quality (`can_oversample`): a recorded loop can't move to a new instance. Test `switching_hi_quality_keeps_a_tail`: a ringing reverb switched keeps 118 % of its unswitched tail (old plus new); without the ring-out it falls to 29 %.
- Cycle Blend with no usable source applies the block's note-offs and ends let-go voices (`a_note_off_with_no_source_is_kept`), like Grain.
- Grain with no sample (or one too short) ends a released voice at once (`end_released`): a sample arriving later no longer fades every released note together (`notes_with_no_sample_end_when_let_go`). Its event queue is bounded (1,024 notes, note-offs up to 2,048).
- Duo: an engine that isn't Plucked at a note-on has no string (`ks_len` 0), so choosing Plucked mid-note never wakes an old one (`switching_to_plucked_mid_note_wakes_no_old_string`); a pluck is sized for the pitch the note starts at, its own bend included (no late attack on a note starting bent down).
- No synth allocates per block any more: the event queue's stand-in during a block is `Events::empty()` (no memory asked for), in the Duo and the five instruments in inst.rs.
- Hi-Quality wrapper: the inner effect gets its sample position at the doubled rate; its buffers are made in `prepare` for blocks of the prepared size and up to six channels (a 5.1 bus), and a larger block is worked in prepared-size pieces - nothing is resized on the audio thread.
- Play-tested in code as suggested: Hi-Quality on a ringing reverb, the Looper refused, Duo's engine switched mid-note, Grain and Cycle Blend played with no sample. 385 tests pass; both sound golden tests unchanged.
## Round 82 - kit tails, the pedal, and the Hi-Quality key

- Hi-Quality switched on an effect in a drum kit pad's own chain or a kit return: its old instance rings out there too (`ring_out` after the pad and return effects in `kit_with_pad_fx`); every device's transport, the ringing-out instance's included, goes through `transport_to`, so its tempo and position follow.
- A device switched off lets its ringing-out instance go at the next sync: a frozen tail can't come back when it is switched on again.
- The ringing-out tail lines up with the new instance: its output waits the latency difference (`Retiring::line`). One that is later than the new one (Hi-Quality switched off) can't be brought forward and still lands 23 samples late.
- Duo: a Plucked string is sized for the note's start pitch including the Pitch mod slots (the LFO where the block starts, velocity, key, slide, pressure, mod envelope) - a slot lowering the pitch no longer starts it late (`a_pitch_slot_lowering_a_pluck_doesnt_make_it_late`: 176 samples late without). Shared helpers `lfo_value`, `slot_source`, `pitch_mod` replace the copies.
- Sustain pedal: the held-notes list has room made up front and is emptied in place (no memory asked for per pedal); a note-off is never dropped, however busy the block (`a_busy_block_never_drops_the_pedals_note_offs`). Grain's and Cycle Blend's event queues are made with room for 2,048.
- Hi-Quality sidechain: the key is kept as it came, within room made in `prepare`, and each piece of a large block gets its own piece of it, in step; and it now waits as long as the sound does in the up-sampling filter (12 samples), so it reaches the effect in step with what it steers - before, it was 12 samples early (`the_sidechain_key_stays_in_step_on_a_large_block`).
- Each new test was checked to fail with its fix taken out (kit pad chain, kit return, bypass, pluck). 389 tests pass; both sound golden tests unchanged.
## Round 83 - ring-out ends, the whole string, the pedal's place

- Hi-Quality ring-out kept (round 81 asked for tails to survive the switch), its three faults fixed rather than the feature dropped: an effect that doesn't say how long its tail is (Filter Delay, Granular Delay, Resonators...) rings out for a default 4 s (`RING_OUT_DEFAULT_S`) instead of one block; the last 2,048 samples of every ring-out fade (`RING_OUT_FADE`) - no click; and an old instance later than the new one (Hi-Quality switched off) is run that far ahead on silence when it is let go, so its tail lands in step (Delay Compensation skips the same samples on the rest of the Set as the latency drops). `switching_hi_quality_keeps_a_tail` now covers the Filter Delay too (fails with no default).
- Duo's Plucked engine plucks the whole string (all of `KS_MAX` filled with noise): however far the pitch goes down - bend, mod envelope, LFO, any slot - there is a pluck to read, so the start-pitch sizing (and its helper code) is gone. `a_pitch_slot_lowering_a_pluck_doesnt_make_it_late` covers the mod envelope lowering it after the note-on (silent stretch with the old fill).
- Panic and Stop let the sustain pedal go on the built-in synths and the Duo (`Events::let_go`: pedal up, nothing held, nothing waiting), so notes played after them end.
- A keyboard's controller messages keep their place among its live notes: each live note's offset is its place in the queue, each message carries the number queued before it (`live_midi`'s fourth field), and `deliver` hands an instrument (on a track or in a rack) the notes and messages in that order. A key let go just before the pedal goes down ends; one let go just after is held (`the_pedal_keeps_its_place_among_live_notes`, also Stop with the pedal down; fails with the old order).
- Note queues (the synths', Grain's, Cycle Blend's) share `queue_note`: made with room for `ons` note-ons, as many note-offs and one per pitch; full, a note-off whose note-on waits takes it out, a repeat is dropped, any other lets go of its pitch once - never lost, never growing (`a_full_note_queue_neither_grows_nor_loses_note_offs`). Queues are put in order by an in-place insertion sort (`sort_by_offset`) instead of a stable library sort that may ask for memory.
- No memory asked for per block: a sidechain key waiting for Delay Compensation is copied into the device's own working buffer (`DevRt::work`, made at sync), and a drum kit's pads playing apart use that buffer and gather their sends straight into the returns' own buffers (no clone of the pad list).
- Hi-Quality on a bus wider than prepared for gets room for its other channels once (`Oversampled::widen`), keeping the prepared ones' state, instead of passing them dry and early. (The engine's widest bus is six channels.)
- A line run together by an earlier edit (fx3.rs, the Filter Delay's parameter list and its info) is split.
- 391 tests pass; both sound golden tests unchanged.
## Round 84 - REVIEW.md: the High findings and the crash and NaN ones

Worked from REVIEW.md (each fix ticked there, with its Fixed date, and Verified where a test shows it):
- Crashes from files: bad loop values (#34), a grouped return (#113), NaN/inf anywhere in a Live Set (`fin`, #35, #114, #115), huge positions (#123, #124), track and scene counts (#37), gzip bombs (#3), SFZ define bombs, huge SFZ files and NaN values (#38, #119, #116), Scala NaN pitches (#117).
- Network paths named by Sets, kits, presets and SFZ files are never touched outside folders the person chose (#36).
- Audio engine: a panicking device no longer freezes the audio thread (#1, and #5's allocation); the arrangement loop plays its first beat every pass (#17); an input at another rate is opened at the output's or converted (#204); Network Sync refuses forged numbers (#26); saving takes the audio lock per plug-in (#68); the Convolution Reverb builds responses off the audio thread while playing (#44).
- Editing: Cut with notes selected cuts only the notes (#157); dropping a Set asks to save first (#158); Locate Missing Samples is an undo step (#166); the loop brace can't panic (#156); time edits move tempo, Main, return and take lanes and signature changes, and paste automation by target (#54, #57); samples in takes, racks and frozen tracks load on reopen (#55, #146); `Song::fix` repairs ids, tempo, signatures and devices at any depth (#58, #152); typed tempo and positions refuse NaN (#73); MPE points kept in order (#150); Insert MIDI Clip with no tracks (#61); stale tool selections (#53).
- A failed DirectX/Vulkan/Metal start sets Graphics back to OpenGL (#86; restarting automatically was refused by the session's approvals).
- Not done: the CI items (#98, #103) - editing the workflow was refused by the session's approvals; #16/#103 need signing certificates.
- 399 tests pass; both sound golden tests unchanged.
## Round 85 - REVIEW.md third pass: the High findings and their follow-ups

Worked from REVIEW.md and review/ (each fix ticked there with its Fixed date; Verified where a test shows it):
- No device panic stops the audio on any path, and a device that panics is switched off and reported (#227, #225).
- Menus that change the Set's structure while the views draw no longer crash them: track and scene menus wait until the frame is drawn (`App::after_frame`), the clip, locator and signature loops stop when an item is gone, and point drags use `max`/`min` with lanes tidied in `Song::fix` (#259, #260, #277-#280). Edit > Delete with notes selected deletes the notes (#261).
- Network paths: `\??\` and other prefixes refused, same-computer shares allowed, the person told what was refused, Locate Missing never trusts a network folder a Set names (#219, #226, #262); hosted plug-ins keep their saved state when not running here (#258).
- Convolution Reverb: builder started on the interface side, old partitions never freed on the audio thread, stale builds thrown away (#222-#224); SFZ defines checked before replacing (#218); the input reopens when the output's rate changes (#220); the loop-start catch-up only for `loop_cut`'s hair (#221).
- Time edits keep automation edges, the signature after a cut, and a cut range's signatures and locators; signature changes sorted (#264, #267-#269); ids past 2^52 refused (#270).
- Copies get new device ids at any depth with lanes and modulators following (#64, #293); Capture Scene, Extract Chain, hot-swap, Duplicate Loop, Save as Default Set, MIDI import part limit, return deletion, scene edits while playing (#69, #74, #163, #172, #148, #151, #56, #65); huge clip and note lengths limited and the editors' loops bounded (#28, #67).
- macOS entitlements allow third-party plug-ins (#305). Not done: the workflow items (#98, #103, #97...), which this session's approvals don't allow editing, and signing (#16, #103).
- 402 tests pass; both sound golden tests unchanged.
## Round 86 - the review of round 85's fixes (#316-#328)

- Devices inside rack chains: a panic is caught per device, the device switched off, the chain's buffer put back (#316) - which completes #1 and #225.
- Session clips: `PlayState` holds the playing clip's id, and the engine follows it to its row whenever it gets a new Set - scene insert and delete, duplicate, Undo and Redo - under one lock; a clip whose row is gone stops with its notes let go (#317, #322, #324, completing #65). The hand-made slot shifting is gone; key and MIDI mappings to slots and scenes move with their rows (`remap_scene_rows`, #325).
- The loop wrap trusts `loop_cut`'s own record of the cut (#319); Edit > Delete deletes notes only when the note editor had the focus before the menu opened (#318); queued menu actions are dropped when another Set opens (#328).
- Paste and Duplicate Time bring the signature in force at the range start and restore the one in force after the piece (#320); copied tracks' clip envelopes follow the new device ids (`remap_track`, #323); `fix` counts frozen originals' ids (#228).
- `Song::sanitize` holds the every-note, every-point cleanup, run when a Set comes in, for assistant edits and after edits with the pointer up - not on every frame of a drag (#327). The Convolution Reverb keeps up to four waiting partition sets in fixed slots (#321); refused network paths are listed once each (#326).
- 403 tests pass; both sound golden tests unchanged.
## Round 87 - the review of round 86's fixes and the targeted engine/als review (#330-#351)

- The loop-end flag is taken by the wrapping block (#330; the new tempo-drop test fails without it), completing #319.
- Crashed devices: notes, expression, transport and modulator updates are inside the per-device guard (#343, completing #225 and #227); retrying one can't crash the interface (#344); its latency stops counting (#345).
- Session clips: library drops get new ids and a renumbered playing clip keeps its row (#332); a queued stop follows its scene (#333); Play skips a deactivated clip (#350); the old-track lookup in sync is by place first (#338).
- The grooved copy drops its pool, so a rate change can't groove twice (#346).
- Edit > Delete: the note editor keeps its focus through menu clicks (#331, completing #261 and #318).
- `sanitize` runs once per committed edit (`commit_now`) and on what comes from outside; `settle_edits` only `fix`es (#335, #337, completing #327); the fuzz uses `sanitize` (#340).
- Convolution Reverb: no swap while every waiting slot is taken, so partitions are never freed on the audio thread (#334, completing #223 and #321).
- Copies: `renew_copy_ids` covers a frozen track's kept original (#336).
- Live Sets: warp markers bounded (#347), notes before a clip's beat 0 kept (#348), the Main track's automation imported (#349). Refused network samples past 64 say "64 or more" (#341). Two doc comments put back on their functions (#339, #351).
- Not done: #342 (installers and in-app updates on three platforms - a new feature), the workflow items, signing.
- 406 tests pass; both sound golden tests unchanged.
## Round 88 - the automated fix list (clippy)

- The fix list for this branch: the clippy error (a hand-typed ln 2 in `fexp`, now `std::f32::consts::LN_2`: the same f32, the golden sound unchanged), the negated float comparison in `loop_cut`, 229 collapsible `if`s and the needless borrows (`cargo clippy --fix`), 14 complex types given names (`CellState`, `Ext`, `ChunkTrack`, `RackPreset`, `KitDef`, `LoopDef`, `Later` and local ones), 6 long argument lists allowed as the code already does, two `Default` field assignments, a redundant rebinding and a doc list item.
- The index-style loops in the sound code (99) are allowed crate-wide in `main.rs`, with the reason: they step several buffers in lockstep, and rewriting them would risk the sound for no gain.
- `cargo clippy --all-targets` is clean on Windows; Linux-only code is checked by CI.
- Not done: the dependency advisories (url 2.5.9 and the yanked pin-project-lite need new crates downloaded into vendor/; the unmaintained ones come through egui and the Linux system libraries).
- 406 tests pass; both sound golden tests unchanged.
## Round 89 - the fix list's dependencies, and clippy on Linux

- `cargo clippy --all-targets` for the Linux target (run here with a stand-in `pkg-config`, check only) is clean too: the four lint kinds only Linux showed are gone with round 88's fixes.
- Dependencies: `url` 2.5.9 (RUSTSEC-2026-0592), the `form_urlencoded` 1.2.3 it needs, and `pin-project-lite` 0.2.19 (the earlier ones are yanked) replace their vendored copies: each download checked against the crates.io index's SHA-256, `.cargo-checksum.json` written as cargo does, `Cargo.lock` updated; `vendor/crates/** -text` keeps their bytes. The build stays `--offline --locked`.
- Left: the "unmaintained" notices (chrono through AbleCraft and craft-libs; ttf-parser and the zbus/zvariant crates through winit's and egui's Linux code).
- 406 tests pass; both sound golden tests unchanged.
## Round 90 - the partly fixed findings, then fix groups 3, 19 and 39

- Partly fixed findings finished: the loop-cut flag is tied to the exact playhead it left (#353, #330); a failed rack passes its sound through (#358, #345); a queued stop whose scene is deleted stays a stop (#352, #333); with the pointer up the full check runs before the engine gets an edit (#354); the Main track's tempo automation is imported (#356, #349); clip envelopes on sends follow a deleted return (#380, #56); a device whose retry fails is retried once and counted (#357); the look-alike fallback also needs the same pitches (#355). #335 stays in part: #354 brings back the full check per edit made without the mouse.
- Group 3 (bad values from files): `sanitize` holds note pitches to 127, device settings to their ranges (NaN to the default) and zone gain, tune and pan (#437, #372); a non-number from any device is silenced and the device reset (#47); NaN samples become silence in `load_audio` and the reverb's response (#244); groove files checked (#122); the MPE tab's bar step bounded (#197); SFZ octaves -1..9 (#238); Live Set automation times held (#240); typed bar.beat.sixteenth parts bounded (#297).
- Group 19 (hanging notes): a note found by its id ends at the pitch it started at (#206); a timed MIDI effect switched off lets its notes go and forgets its keys and step, and a step behind the block plays once (#22); MIDI Echo echoes a note-off only as often as its note-on was echoed (#211). Not done: #213, #438, #174, #214.
- Group 39 (crashed devices) is covered by #357 and #358.
- Following CLAUDE.md, the findings a test now verifies were removed from REVIEW.md and review/ (#22, #47, #56, #206, #211, #238, #333, #349, #352, #356, #372, #380, #437) and the totals, category counts and fix groups worked out again.
- New tests: `a_nan_from_a_device_is_stopped_and_cleared`, `midi_effects_changed_mid_note_leave_nothing_hanging` (each part fails without its fix), `bad_values_from_a_file_are_repaired`, `deleting_a_return_keeps_every_send_on_its_own_return`; extended `a_playing_clip_is_followed_by_its_id` and `early_notes_main_automation_and_warp_markers`. 410 tests pass; both sound golden tests unchanged; clippy clean.
## Round 91 - the last partly fixed finding, then fix groups 19 and 20

- #335 finished: the full check (`Song::sanitize`) runs before the engine gets an edit that can bring outside values - an assistant's call, an import, a paste, a dropped file, an item from the browser (`App::outside_edit`) - and once when a drag is committed; knob, key and typed edits get the quick repairs only. No finding is left partly fixed.
- Group 19 (hanging notes) finished: a muted MIDI rack chain still passes note-offs and its effects' waiting ones (#213); a note-off to an external synth goes to the port and channel its note went to (#214); Stop, turning the engine off and quitting release every note sent out and send All Notes Off (`Rt::release_midi_out`, #438); a drum synth pad's note ends on any release (#174).
- Group 20 (playback): a ruler click while playing chases (#283); a scene launch skips deactivated clips (#215); a loop-range export chases (#217); an Arpeggiator Gate over 100 % no longer cuts the next note (#210); a rate change keeps MIDI out, Chase and hosted plug-ins' state (#205).
- Removed as verified by tests: #210 (`a_long_arpeggiator_gate_never_cuts_the_next_note`), #213 (`midi_effects_changed_mid_note_leave_nothing_hanging`), #214 (`notes_sent_out_always_end`), #215 (`a_scene_launch_skips_deactivated_clips`); each new test was checked to fail without its fix. Totals, category counts and fix groups worked out again.
- 413 tests pass; both sound golden tests unchanged; clippy clean.
## Round 92 - fix groups 21 (MCP tools) and 22 (Network Sync)

- No finding was left partly fixed.
- Group 21: live `save_set` takes hosted plug-ins' current state first (`App::take_hosted_states`, shared with File > Save, #195); an assistant's export is refused while the Set holds hosted plug-ins (#196); `map_modulator` and the modulator and lane menus stop at the 256th control (#364); every MCP bar count starts at 0 (#365); an assistant's export stops once nobody waits for it (`export_by`, #366); `set_tempo_key` takes only major or minor (#367); `app.command` tells "can't run here" from "unknown" (#446).
- Group 22: packets with stamps past 2^48 or more than 16 gossiped addresses are refused, stamps saturate (#27, #2); only local-network gossip is kept, 32 copies and addresses at most, `targets` by set (#2); at most 64 messages read a round (#29); a copy that has played alone 1.5 s isn't a newcomer (#192); copies with other bar lengths are compared by the beat (#193); a failed thread start is reported (#368). #8 (Info) stays.
- Removed as verified by tests: #27, #193 (`packets_are_bounded_and_bars_of_other_lengths_agree`), #367 (`edits_take_only_what_they_need`).
- 414 tests pass; both sound golden tests unchanged; clippy clean.
## Round 93 - fix group 24 (frozen tracks and Unfreeze)

- Unfreeze puts back only what freezing replaced - the kind, devices, clips and the devices' automation - so the name, colour, group, routing, mixer and its automation changed while frozen stay (#401).
- Scene inserts, deletes and duplicates shift a frozen track's kept original too, so its clips come back in their rows (#160).
- Each Freeze or Bounce in Place render gets a file of its own (#400).
- A frozen track takes no new devices (dropped, loaded, or added by an assistant: `place_device`, `Studio::not_frozen`), and a frozen or group track takes no clips (moves, lane drags, Paste), each with a note saying why (#282, #362, #162).
- Removed as verified: #362 (`edits_take_only_what_they_need`).
- 414 tests pass; both sound golden tests unchanged; clippy clean.
## Round 94 - fix groups 26 (undo steps) and 23 (keys and selection)

- Group 26: a rack's Auto Select is view state, set in the Set and the last kept step alike - no undo step (#79); MIDI clock tempo goes outside the history, and MIDI-mapped controls and control surfaces make one undo step once still for 0.6 s (#281); the arm shortcut, Consolidate Time to New Scene and Snap to Scale add a step only when something changed (#276, #386, #413).
- Group 23: the next/previous-track keys drop the old device number (#383) and go to the first or last track from a return or Main (#388); the solo shortcut clears returns' solo and skips Main (#275); the menu's Edit MIDI Map and Edit Key Map toggle like Ctrl+M/Ctrl+K, one mode at a time, with no Settings jump (#179, #420); Enter launches a slot only in the Session View (#440); Space and F9 are free when other Play/Record keys are chosen (#441).
- All fixed, not yet verified (interface behaviour: no test yet). 414 tests pass; both sound golden tests unchanged; clippy clean.
## Round 95 - fix groups 29 (time edits) and 28 (group tracks)

- Group 29: Cut/Copy Time carries the take lanes' clips and comped ranges (`TimeChunk::takes`, `ChunkTake`), and Paste Time puts them back (#381); Duplicate Time moves the time selection when it gave the range (#409); Copy to Arrangement never lands before bar 0 (#411); Insert Silence and Paste Time run only in the Arrangement (#445).
- Group 28: a group is cut, copied, pasted and duplicated with every track inside it (`Song::track_block`, `insert_track_block`, `Clipboard::Tracks`, #159, #288); grouping picks from different groups puts the new group after the whole of the first pick's outermost group, not into it (#63). #71 (dragging a header in Session View) is still open.
- Removed as verified by tests: #381 (`time_edits_keep_edges_signatures_and_locators`), #63 (`grouping_across_groups_keeps_each_group_whole`, fails without the fix).
- 416 tests pass; both sound golden tests unchanged; clippy clean.
## Round 96 - fix groups 27 (tuning and pitch), 36 ('1 Bar') and 38 (comments)

- Group 27: a bent note blends the tuning offsets of the keys either side, so a bend glides (#395); Granular and Cycle Blend play in the Set's tuning (#138); the hat/cymbal partials follow the key once (#141); the string instrument's longest string is 16,384 samples, its pluck noise in a buffer of its own (#142).
- Group 36: the metronome's '1 Bar' is kept as -1 and clicks on the bar lines of the signature in force; an older saved bar length is read back as '1 Bar' (#418). Launch quantization '1 Bar' and 'N Bars' wait for the signature's bar lines (`Rt::next_bars`), Ctrl+9 picks the control bar's '1 Bar', Ctrl+1/Ctrl+2 step from the nearest choice (#442).
- Group 38: the unread `TUNE` table is gone (#145); misplaced doc comments moved to their items (#243, #359, #399, #450); the command catalog comments brought up to date (#449). #329 (process) stays.
- Removed as verified: #395 (`a_bend_glides_between_tuned_keys`), #418 (`a_one_bar_click_follows_the_time_signature`, `an_older_one_bar_click_is_read_as_one_bar`), each checked to fail without its fix; #145, #243, #359, #399, #449, #450 (comment-only, checked in the diff and by a clean clippy build).
- 420 tests pass; both sound golden tests unchanged; clippy clean.
## Round 97 - fix groups 34 (demo Sets) and 33 (plug-in hosting)

- Group 34: the 3-minute demo's Fill is a one-bar clip holding the snare roll and toms, so its bars play them, not four kicks (#263); the small demo Set and every Set that comes in get unique clip ids (`fix` in `demo_song` and `replace_song`, #149); the Showcase's drum text says the Fill goes back to the clip above it, as its follow action does (#155).
- Group 33: a plug-in folder change made before the hosts were configured is no longer replaced by the saved folders (#363); every command-line mode ends through `plugins::finish` (#439); a window error is logged, output flushed, and the exit code is 1 (#183).
- Removed as verified: #263 (`the_fill_bars_play_the_roll`), #149 (`the_demo_clips_have_ids_of_their_own`), each checked to fail without its fix; #155 (text only, checked in the diff).
- 422 tests pass; both sound golden tests unchanged; clippy clean.
## Round 98 - fix group 30 (browser)

- Expand All Folders opens every level of a nested folder (`folder_levels`, #417); opening a section from the sidebar reads its folders and file sizes afresh, so files copied in from outside appear (#419); Show Similar Files works on a thread of its own and compares at most 5,000 samples (#76); the File Manager lists every sample the Set uses - take lanes, samplers, kit pads and zones in racks, frozen originals (`Song::audio_refs`, #274).
- Removed as verified: #417 (`expand_all_opens_every_level`), #274 (`every_sample_the_set_uses_is_listed`), each checked to fail without its fix.
- 424 tests pass; both sound golden tests unchanged; clippy clean.
## Round 99 - fix groups 31 (MIDI devices) and 37 (MCP permissions and paths)

- Group 31: Start, Continue, Stop and Song Position wake the window at once (`midi_in::wakes`, #360); Rescan MIDI Inputs closes the old inputs first and honours `ABLECRAFT_NO_MIDI` (`MidiIn::reopen`, #416); input ports are listed once and connected from that list (#369); slow MIDI outputs no longer leave AbleCraft with none - their names arrive later (`MidiOut::later`, #444).
- Group 37: tokens from the system's random source (`getrandom` 0.4, already vendored, now a direct dependency; Cargo.lock gains one line, #6); one helper refuses links inside the MCP and Automation folders (`files::inside_without_links`, #7, #32); `Origin: null` and a missing Host are refused (#31); the token preview counts characters (#33); hand-overs are read on short threads with a size cap (#125); arming, recording and `navigate.browser` are held back from assistants (#199, #201); File > New reads as replacing the Set (#200). #126 (the Windows pipe's access list) stays open.
- Removed as verified: #360 (`transport_messages_wake_the_window`), #7 and #32 (`a_link_inside_the_folder_is_refused`), #31 (`null_origins_and_missing_hosts_are_refused`), #200 (`new_set_by_command_is_described_as_replacing`), #199 and #201 (`every_action_has_a_level_or_is_held_back`); each checked to fail without its fix.
- 429 tests pass; both sound golden tests unchanged; clippy clean.
## Round 100 - fix group 25 (return tracks and Main)

- A return's devices run as a track's (`run_devices`): drawn automation first, then modulators, racks and effects with their sidechains (#209). Main's devices do the same on Main's sum - automation before them, modulators running, and a Main device's sidechain source is kept (`sc_wanted` covers Main, #212). A return's sends reach the returns after it; sends to itself or an earlier return are held out so nothing feeds back (`ret_hold`, swapped without allocating, #216).
- Removed as verified: #209 (`a_returns_devices_follow_automation_and_modulators`), #212 (`mains_devices_get_modulators_and_their_sidechain`), #216 (`a_return_sends_on_to_later_returns_only`); each checked to fail without its fix.
- 432 tests pass; both sound golden tests unchanged; clippy clean.
## Round 101 - the review of rounds 90-100 (#457-478): partly fixed findings and new ones

- Partly fixed, now whole: #125 with #458 (a hand-over reader stalled past 3 s gives up its place - blocking reads, since a Windows pipe read without waiting can't tell "nothing yet" from "closed"; a read time limit where the system has one; at most 64 reader threads); #205 with #460 and #470 (the output rebuild at another rate ends the notes out first and keeps MIDI clock out); #354 with #457 (every edit not checked in full when it came in gets the full check when it is finished).
- MIDI out: Stop ends only the notes sent out, with Sustain Off and All Notes Off on the ports and channels they used; turning the engine off and quitting still clear every port (#459). An assistant's read-only call no longer makes the next edit run the full check (#466).
- '1 Bar': launches follow the bars at the playhead (the arrangement loop's end counts as a bar line, #471); a Repeat clip retriggers on the bar lines (#473); a Set saved with '1 Bar' as the bar's beats is read back as '1 Bar' (`old_bar_quant`, #465).
- Groups: a copied group's sidechains key from the copies (#464); grouping from two sub-groups keeps the new group in their shared group (#478). Zones: the Set check keeps a SoundFont zone's wide tune and very low gain, and the zone editor shows them without clamping (#461, #476). Four doc comments back on their items (#467).
- Removed as verified: #458 and #125 (`idle_connections_dont_stop_the_hand_overs`), #459 (`notes_sent_out_always_end`), #465 (`an_old_one_bar_launch_quantization_is_read_as_one_bar`), #471 (`bar_quantization_follows_the_playhead_in_a_loop`), #473 (`a_repeat_clip_retriggers_on_the_bars`), #464 (`a_copied_group_keys_from_its_own_tracks`), #478 (`grouping_from_two_sub_groups_stays_in_their_group`), #461 and #476 (`the_set_check_keeps_imported_zone_tune_and_gain`), each checked to fail without its fix; #467 (comments only, checked in the diff). #457, #354, #460, #470, #205 and #466 are fixed, not yet verified.
- 456 tests pass; both sound golden tests unchanged; clippy clean.
## Round 102 - more of the review's new findings (audio engine, Network Sync, undo)

- Audio engine: a whole rack switched off lets go of what the timed MIDI effects inside it hold (`let_go_rack`, #472); those note-offs go before the block's later events (#474); MIDI Echo's memory is made with the device (#462); a drum pad's or kit return's effect is guarded as any effect (`run_effect`), so a NaN resets that effect, not the kit (#469).
- Network Sync: a copy's own stamps stop at `MAX_STAMP`, and a stamp more than 2^32 ahead of the one held is taken only when joining (#468); gossip keeps the 100.64.0.0/10 VPN range and the sender's own /24 (#463).
- Undo: a controller's step is kept apart from the person's edits on both sides, and only controller actions that changed the Set hold the step back (#477).
- Removed as verified: #472 (`a_rack_switched_off_lets_go_of_its_latched_notes`), #474 (`let_go_note_offs_come_first`), #462 (`midi_echo_remembers_without_allocating`), #468 (`a_forged_stamp_neither_freezes_nor_cuts_off`), #463 (`gossip_keeps_vpn_and_same_subnet_addresses`), each checked to fail without its fix. #469 and #477 are fixed, not yet verified; #475 (old freeze renders) is left open: deleting files needs a rule for what undo steps and other Sets still use.
- 461 tests pass; both sound golden tests unchanged; clippy clean.
## Round 103 - the test and build scripts (#451-456)

- The capacity test, the edit fuzz and the benchmark start as Play does (`locate`, `play`), chasing the notes already sounding (#452); the fuzz's check refuses notes of no length or before their clip and NaN offsets or fades (#453); the giant-Set report compares the reopened Set's whole text (#454); a device the benchmark can't make is "not measured", not free (#455); the golden comparisons also hold every bin's RMS to its own level (within 1 dB for devices, 3 dB for the demo Set, above -100 dB of the loudest), so a quiet channel or tail that changes is caught (#456); `build.rs` warns about a Windows build without its icon and stops re-running for a missing file (#451).
- Removed as verified: #453 (`the_check_catches_bad_notes_and_offsets`), #456 (`a_changed_sound_is_caught`, extended), each checked to fail without its fix. The recorded golden data is unchanged and every device stays at 0.00 dB.
- 462 tests pass; clippy clean.
## Round 104 - fix group 15 (devices placed where the interface would refuse them)

- One rule for every way a device gets into a chain: `Track::put_device` (an instrument only on a MIDI track, taking the old one's place after the MIDI effects; MIDI effects only on MIDI tracks, before the instrument; effects never in front of the instrument; a frozen track takes nothing) and `Device::role`. An assistant's `add_track` and `add_device` use it, refusing with an error it reads (#194); so do Convert and Slice to New MIDI Track (#236, #265) and Paste Device (#284). Hot-swap takes only a device of the same kind (#70). Ungroup is refused when it would break the rules and says when chain mixes and macros are lost (#404). Extract Chain makes a MIDI track for MIDI effects and keeps a two-instrument chain in the rack (#422). A rack or kit can't be dropped into a rack's chain (#423).
- Removed as verified: #194 (`devices_go_where_the_interface_puts_them`, with the rule in `devices_are_put_by_the_chain_rules`), checked to fail without its fix. The others are fixed, not yet verified (interface paths).
- 464 tests pass; both sound golden tests unchanged; clippy clean.
## Round 105 - fix group 18 (sustain pedal, All Notes Off and controller messages)

- One pedal rule for every built-in instrument: `inst::pedal_hold` (a held note held once; the list never grows past its 128 places - when full, one entry a pitch, put in order in place). A key struck again under the pedal is no longer let go at pedal-up (#131); the Duo Synth's list stays bounded (#50).
- The granular instruments and Cycle Blend take the sustain pedal (#132), and All Notes Off, All Sound Off and Reset All Controllers (#251); Cycle Blend takes the pitch bend with its RPN 0 range (#249). On the synths, All Sound Off is silent at once and Reset All Controllers puts the bend, mod wheel, pressure and slide back (#396); a String Physics note already sounding follows the bend and vibrato (#248).
- Removed as verified: #131, #396, #50, #248 (`controller_messages_act_on_the_built_in_synths`), #132 and #251 (`granular_takes_the_pedal_and_the_panic_messages`, `cycle_blend_takes_bend_pedal_and_panic`), #249 (`cycle_blend_takes_bend_pedal_and_panic`); each part checked to fail without its fix (nine checks).
- 467 tests pass; both sound golden tests unchanged; clippy clean.
## Round 106 - part of fix group 11 (stale ids and places)

- A device in a drum kit's return chain is found by id, so its lanes get a name and a start value, and the engine plays their automation (#384). Deleting a device takes its lanes, envelopes and modulator targets with it (#72). Macro mappings stay on their chain and device when a chain or device goes in before them (#170). Deleting a chain or zone keeps the right one picked (#296). #285 was already handled by `renew_device_ids`.
- Removed as verified: #384 (`device_ids_and_macro_places_stay_right`, checked to fail without its fix). #72, #170, #296 and #285 are fixed, not yet verified through the interface. Still open in the group: #147 (routing by name), #81, #287, #406.
- 468 tests pass; both sound golden tests unchanged; clippy clean.
## Round 107 - the rest of fix group 11 (stale places)

- Routing kept as track tags ("3-Keys", "A-Reverb") follows its track through inserts, deletes, moves and renames: each edit rewrites the tags by id before the engine has it, and routing that named a deleted track goes back to the default (#147). The Rename dialog closes when the Set changes under it (#81). The picked locator is found again after locators are added or removed (#287). A clip drag follows its clip by id and ends if it is gone (#406).
- All four are fixed, not yet verified (the rule of #147 is tested in `routing_follows_its_track`; the app's wiring of it, and the other three, are interface paths).
- 469 tests pass; both sound golden tests unchanged; clippy clean.

## Round 108 - a test App, and the interface fixes it verifies

- `App::for_tests()` (tests only): the whole app with no window and no sound card - eframe's test `CreationContext`, the default settings and no autosave or recovery (as for pictures), its MIDI ports never opened (`cfg!(test)` in `App::new`), the engine never started. `finish_edit` hands edits on and keeps the step, as a frame's end does.
- Its tests (`app::app_tests`): every finished edit gets the full check, and a frame only the quick repairs; a read-only assistant call leaves the check flag alone; routing follows its track through the app's edit path; the picked locator stays picked; the track keys, solo and arm from returns and Main; the map modes; Enter, Space and Insert Silence only where they belong; hot-swap, Paste Device and device delete keep the chain whole, and hot-swap ends with another Set; Insert MIDI Clip and Consolidate on empty cases.
- Removed as verified: #457, #354, #337, #335, #466, #147, #287, #383, #388, #275, #276, #179, #440, #441, #445, #70, #72, #284, #163, #386, #61 - each checked to fail with its fix taken out (twenty checks; the Enter and Insert Silence tests were tightened until they did).
- 479 tests pass; both sound golden tests unchanged; clippy clean.
## Round 109 - more interface fixes verified with the test App

- New `app::app_tests`: Duplicate Time and Copy to Arrangement land where they should; Cut with notes selected cuts the notes, and Snap to Scale that moves nothing makes no step; scene mappings follow their scene, and a clip pasted onto a frozen track is refused; a frozen track refuses a dropped effect, keeps its clips' rows through a scene insert and keeps its name and routing at Unfreeze; Capture Scene's copies get ids of their own.
- Removed as verified: #409, #411, #157, #413, #325, #282, #160, #401, #69 - each checked to fail with its fix taken out. #162 noted: its paste path is verified, its drop path still to be tried.
- 484 tests pass; both sound golden tests unchanged; clippy clean.

## Round 110 - fix group 16 (opening, importing, exporting), and more fixes verified

- Load IR finds a device on a return or the Main track (#40); Import Audio with several files puts each in a place of its own - the following empty slots, or one after another on the timeline (`import_audio_files`, #164); File > Collect All and Save copies the samples from outside the Set's folder into its Samples/Collected folder, points the Set at the copies and saves - nothing is moved or deleted (`collect_all_and_save`, #173); a rack preset's loose samples go on the pads from C1 upward (#371); a capital M in a file name is major (#241); Import MIDI File in the Session View adds a scene first when the Set has none (#387).
- Verified with the test App: Locate Missing Samples is an undo step (#166); a default track's modulators point at its own devices (#285); a mapped control's move doesn't join the person's waiting edit (#477).
- Removed as verified: #166, #285, #477, #40, #241, #371, #164, #173 - each checked to fail with its fix taken out. #387 is fixed, not yet verified.
- 490 tests pass; both sound golden tests unchanged; clippy clean.

## Round 111 - fix group 12 (command line and startup)

- One parser reads every argument before anything runs (`parse_args`, `Cli`, `Mode`): a Set named after `--export` is the one exported, and one that won't open is an error, not the demo (#88); typos and missing values are errors with the usage, exit code 2 (#92); an option never takes another option as its value (#185); every Set named is kept and handed to a running AbleCraft (#187); `--export` writes the whole arrangement unless `--loop` (#300) and refuses an unknown file ending (#301); failures exit with 1. A launch with `--control` or `--arrangement` starts its own copy (#87); report write errors and a stress problem exit with 1 (#186); ABLECRAFT_GRAPHICS takes its names in any case and says an unknown one (#188); the Graphics setting goes back to OpenGL only for the renderer's start-up error, and only when the setting chose it (#229). The file log starts only for the window and the long runs.
- Removed as verified: #88, #92, #185, #187, #300, #301 (`cli_tests`, and tried with the release build: a typo exits 2 with the usage, `mix.flc` and a broken Set exit 1, `--export --demo3` writes the whole 182 s). #87, #186, #188 and #229 are fixed, not yet verified.
- 492 tests pass; both sound golden tests unchanged; clippy clean.

## Round 112 - most of fix group 10 (size and count limits)

- One size-checked text read, `files::read_text_limited`: kits, presets, grooves and tunings at most 64 MB, a plain (not gzip) preset or Set of the original's 512 MB, an AbleCraft Set 1 GB - refused before they are read (#378, #408). Gzip text is checked by its bytes before it becomes text (#230); an SFZ header stops at 1,024 settings (#231).
- The Generate tools and Connect stop at 100,000 notes in the clip and a million grid steps (`MAX_GEN_NOTES`, `gen_end`, #134, #250); Arpeggiate skips a length that isn't a number, stops at the same limit (#169), and groups and marks its notes in one pass (#291). An assistant's call takes at most 32 effects on a new track, 64 devices on a track, and 100,000 notes in a call or a clip (#361).
- Removed as verified: #134, #250 (`generators_stop_at_their_limits`), #169, #291 (`arpeggiate_is_bounded`), #361 (`one_call_cant_flood_the_set`), #378 (`text_past_the_limit_is_refused`), #230 (`a_cut_inside_a_character_is_still_too_big`) - each checked to fail with its fix taken out. #408 and #231 are fixed, not yet verified; #42, #43 and #120 stay open.
- 497 tests pass; both sound golden tests unchanged; clippy clean.

## Round 113 - the rest of fix group 10, and fix group 14 (Multi Sampler, SoundFont, SFZ)

- Group 10: a SoundFont writes at most four times its sample pool as WAV files (#42), each named with its rate (#239); Separate Stems takes recordings up to 10 minutes (#43); Convert to MIDI analyses up to 5 minutes at once (#120).
- Group 14: the Multi Sampler keeps a key struck again under the pedal (#233), queues the pedal and All Notes Off with the notes in their order (#376), plays on when its zones are sent again - a voice stops only when its zone is gone or holds another sample (#234) - and loops a looped zone through its release (#370). SFZ comments are read in order, any number a line (#374); its offsets and loop points reach the zones (#375); a root pushed past the keys keeps the rest in the tuning (#377). A SoundFont sample keeps its own rate (#121). The One-Shot Sampler fades its hits out over about 10 ms at Stop (#242).
- Removed as verified: #233, #376, #234, #370 (`notes_live_through_pedals_zone_changes_and_loops`), #374, #375 (`comments_and_loop_points_are_read`), #242 (`stop_fades_a_hit_out`) - each checked to fail with its fix taken out. #42, #239, #43, #120, #377 and #121 are fixed, not yet verified.
- 500 tests pass; both sound golden tests unchanged; clippy clean.

## Round 114 - fix group 13 (check and tool scripts)

- The check scripts can fail: each counts its failures and ends with 1 - linux-feature-check (every MCP reply, the exported and saved files, every export format, the stress report, the picture), mcp-batch-undo-check (the tempo after the batch), single-instance-check (PASS or FAIL), mcp-check (any tool error that isn't an expected refusal) (#102). They wait for AbleCraft properly and say when it doesn't start (#104, #310), report an error answer or a closed bridge instead of a traceback (#110, #311), and linux-feature-check runs from anywhere (#313). capture-popups' wheel step takes only its key names (#315); remove-unused-files.ps1 drops the stale soundcraft-dsp part and shows paths right at a drive root (#111, #436).
- The hand-over pipe of a separate AbleCraft home (ABLECRAFT_HOME) is its own, so a check never hands its Set to the person's AbleCraft (#307). A launch with `--control` or `--arrangement` runs beside a running copy (asking with a probe line that does nothing) and is still the listener when none runs (#87, `claim_or_run_beside`) - the first version of #87 left such a copy not listening, which single-instance-check caught.
- Removed as verified: #102, #104, #110, #307, #311 (single-instance-check, mcp-batch-undo-check and mcp-check run against the release build: PASS, exit 0; mcp-check's failure path seen with exit 1), #87 (`a_second_launch_hands_its_sets_over`, extended with the probe). #111, #436, #310, #315 and #313 are fixed, not yet verified.
- 500 tests pass; both sound golden tests unchanged; clippy clean.

## Round 115 - most of fix group 8 (clip positions, loops and offsets)

- One helper stretches a clip's own timeline, `model::scale_clip_time` (length, loop start, markers, envelopes): a warped clip's tempo change moves its warp markers' beats and envelopes with it, and takes a tempo below the lowest as the lowest (#59, #273); Stretch x2 and /2 on the whole clip use it (#171).
- Arpeggiate keeps each note's probability, velocity range and expression (#292). Consolidate takes only what is heard - not a deactivated clip (#382), not notes past a non-looping clip's End marker, notes cut at the loop's turn, at most 100,000 passes (#62) - and keeps the clips' groove and linked envelopes where they were heard (#154). Export MIDI Clip writes from the start marker to the clip's end (#379). A note recorded into a split clip's right half lands where that half plays from (#403). A clip let go after a drag cuts what it landed on, as Paste does (`land_arr_clip`, #405).
- Removed as verified: #59, #273, #292, #382, #62, #154, #379, #403, #405 - each checked to fail with its fix taken out. #171 is fixed, not yet verified; #118, #153, #208, #266 and #272 stay open.
- 505 tests pass; both sound golden tests unchanged; clippy clean.

## Round 116 - part of fix group 7 (effect and instrument edge cases)

- Delay lines sized for the longest synced times at the slowest tempo (20 BPM): Tempo Echo 24.5 s with its read kept inside the line (#52), Granular Delay 26 s with grains never starting past it (#133, #252), Triple Filter Delay 12.2 s (#133); Spectral Delay's history from the sample rate (#139); Dual Reverb's predelay room for full Predelay and Size (#144); the Frequency Shifter's benchmark branch no longer shifts twice (#257). The recorded device sounds (golden) are unchanged: these only act at the edges.
- Grain Stream keeps a per-voice LFO phase whenever LFO Key is up, so the key scales the rate (#393); the granular Random LFO holds a level for each cycle instead of a new one each block (#130); Cycle Blend's Blend mode plays sample B alone (#143). The every-control sweep lists Grain Stream's LFO Restart as not shown by its notes, which start where the shared LFO does; `the_lfo_follows_key_and_rate` covers it.
- Removed as verified: #393, #130 (`the_lfo_follows_key_and_rate`), #143 (`blend_with_only_sample_b_plays`), each checked to fail with its fix taken out. #52, #133, #252, #139, #144 and #257 are fixed, not yet verified. The rest of group 7 changes default sounds and stays open for now.
- 540 tests pass; both sound golden tests unchanged; clippy clean.

## Round 117 - the reopened findings, a group drag, and part of fix group 9 (work every frame)

- Network Sync: a copy still joining sends its tempo with stamp 0, so its first message can't switch the session, whatever its id (#480, completing #192). `stems::separate`'s doc comment back on it (#481).
- Session View: a track header dragged moves a group with all its tracks, counts the columns shown, and the moved track joins the group it lands in (`Song::move_track_block`, #71).
- Work no longer done every frame: the note editor's scale fold copies only the key and scale (`KeyScale`, #66); the browser's Current Project list, the files' dates and the User Library's folders are read once until a section is opened (#75, #78); the plug-in list stays in memory after its first read (#198, #289); the clip overview draws the clip in place, a few notes a pixel (#178); the Groove chooser's library grooves are read once (#77).
- Removed as verified: #480 (`a_joining_copy_cant_switch_the_session`), #71 (`a_dragged_group_moves_whole`), #75 and #78 (`folder_lists_and_dates_are_read_once`) - each checked to fail with its fix taken out. #481, #192, #66, #198, #289, #178 and #77 are fixed, not yet verified.
- 544 tests pass; both sound golden tests unchanged; clippy clean.

## Round 118 - the rest of fix group 9 (work every frame)

- The engine publishes the recording latency and the browser preview's sound and position with its other readouts (`Glance::rec_latency`, `Glance::preview`, `RtView`): the control bar's sample rate, the browser's preview playhead, Settings' sample rate and latency, and an assistant's live state no longer lock the engine every frame (#82, #290, #202). Settings > Audio lists the inputs once and on rescan (#167) and hands clock ports on only when a Sync toggle changes (#290). The selection check reuses last frame's note check when nothing was edited or picked - no allocation on an idle frame (#385). The MPE tab draws only the curves in view (#448). The browser orders its list in one pass per row (#168, in part: the tag chips still scan per chip).
- `live_state_counts_bars_from_zero` sets the frame's view (`rv.beat`) rather than the engine's, as `live_state` now reads it.
- Removed as verified: #385 (`an_idle_frame_checks_nothing_again`, with the counting allocator), #202 (`live_state_counts_bars_from_zero`), each checked to fail with its fix taken out. #82, #290, #167 and #448 are fixed, not yet verified; #168 is partly fixed.
- 546 tests pass; both sound golden tests unchanged; clippy clean.

## Round 119 - part of fix group 6 (interface details)

- Stacks' Chord Every reads as it writes ("1 Bar" for a chord a bar, #254); Euclidean says the hits it used (#255) and Chop the notes it cut (#256). Narrow Grid from a one-bar grid goes to the grid just finer than the bar in any signature (`grid_below_bar`, #286). Cut with a block of slots picked takes the one clip it copied (#402); copied notes are refused for an audio clip (#412). The signature denominator drags reach 32 and 64 (#295); Settings' metronome volume goes to 200 % like the popup (#426); loading Cycle Blend's B first leaves A empty (#176); the Clip panel's positions show whole sixteenths (#421).
- Removed as verified: #254, #255, #256 (`the_tools_say_what_they_did`), #286 (`narrowing_a_bar_grid_goes_finer`), #402, #412 (`cut_and_paste_take_only_what_they_hold`) - each checked to fail with its fix taken out. #295, #426, #176 and #421 are fixed, not yet verified.
- 549 tests pass; both sound golden tests unchanged; clippy clean.

## Round 120 - most of the rest of fix group 6 (interface details)

- A clip drag carries only the automation under it when the drag began (#161); a playing session clip dragged to the empty area keeps playing on the new track - its play state read before the engine is synced for the new track (#407). The View menu's zoom steps from the setting (#415); a squeezed fader ignores presses (#80); automation points follow Snap to Grid (#165); a Ctrl+drag on notes let go where it began leaves no copies (#410); tap to start needs two taps (#414); a new drum pad effect's chain is named after the pad's note (#424); the pad Volume knob has the chain list's range and the pad's own value (#425); a quick MPE point drag grabs the pressed point (#443).
- Removed as verified: #407 (`a_playing_clip_moved_to_a_new_track_keeps_playing`, checked to fail without its fix). The rest are fixed, not yet verified (#161's rule is tested in `a_dragged_clip_carries_only_its_own_automation`; the drag that calls it is an interface path). #175 stays open.
- 551 tests pass; both sound golden tests unchanged; clippy clean.

## Round 121 - most of fix group 17 (samples decoded more than once)

- `load_audio` hands out a file already decoded and still in use, by path, size and time, instead of decoding it again: a loop in 60 clips, a sample in many zones and a SoundFont stretch in many regions are one copy (#232, #373). A SoundFont's samples go into a folder named after the font and a hash of its contents, and a stretch already written there isn't written again (#41). Only .adg and .adv presets are read to tell an audio-effect preset - not a SoundFont, SFZ or kit (#237). Missing samples are looked up by name in each folder walked once per load (kept half a minute, 50,000 entries at most) instead of a walk per sample (#39).
- Removed as verified: #232, #373 (`a_file_in_use_is_decoded_once`), #41 (`fonts_of_one_name_keep_their_own_samples`), #237 (`only_presets_are_read_for_their_kind`), #39 (`missing_samples_are_found_from_one_walk`) - each checked to fail with its fix taken out. #271 (samples held twice in memory) stays open.
- 555 tests pass; both sound golden tests unchanged; clippy clean.

## Round 122 - samples held once, and fix group 5 (memory asked for on the audio thread)

- A loaded sample's channels are held once, in the buffer the instruments play, and read through `AudioData::ch()` (#271).
- Resonators keep their delay lengths in an array; Three-Band Dynamics splits each frame as it plays instead of into a buffer made each block; the Vocoder sets its filters in place when a band moves (#48). A drum kit macro is read by index, not by a name built each time (#51). The Multi Sampler and One-Shot Sampler reserve room for 256 events a block and drop any past it, and the pedal's held notes keep their room (#235). Pitch Correct's pitch detection works in space sized in `prepare` (#245). The Auto Filter's sidechain key is copied into two channels sized in `prepare` (#392).
- Removed as verified: #271 (`a_sample_is_held_once`), #48, #245, #392 (`effects_play_without_asking_for_memory`, `the_auto_filter_hears_its_key`), #51 (`a_kit_macro_moves_without_asking_for_memory`), #235 (`samplers_queue_notes_without_asking_for_memory`) - each checked to fail with its fix taken out.
- 560 tests pass; both sound golden tests unchanged; clippy clean.

## Round 123 - unused renders deleted, and the first of fix group 7 (sound bugs)

- The person allowed deleting old Freeze/Bounce renders and re-recording the reference sounds (2026-12-07). No old renders were found on this computer.
- Each Freeze and Bounce render made in a run is kept track of; at exit those that the Set, no undo or redo step and no Set file written in the run uses are deleted. Renders from earlier runs are never touched: another Set sharing the Samples folder may use them (#475).
- A DC blocker (`dsp_common::DcBlock`, a one-pole high-pass near 10 Hz) after Multi Drive's stages (#129), Pedal's curve, Tube Drive's biased curve and on what Vinyl's tracing and pinch add (#137). The Snare Synth's second partial has a phase of its own (#135).
- Golden sounds re-recorded for multi_drive, pedal, tube_drive, vinyl and snare_synth only (the report showed no other device changed); the demo Set's recording followed.
- Removed as verified: #475 (`unused_renders_are_deleted`, `each_freeze_writes_its_own_render`), #129, #137 (`drives_leave_no_offset`), #135 (`the_snare_tone_has_no_click_each_cycle`) - each checked to fail with its fix taken out.
- 563 tests pass; clippy clean.

## Round 124 - the rest of fix group 7's open sound bugs

- Pitch Correct analyses at about 24 kHz at any rate, so it works at 96 kHz and above (#46); its dry sound is delayed by its latency to meet the wet (#127); with nothing to correct it fades over 20 ms to one still read head at the latency instead of two heads 700 samples apart (#136).
- The Saturating Limiter holds its lowest gain through the lookahead before releasing, so a peak seen ahead is still held down when it comes out (#128).
- An effect rests only after its input and output have been silent for its tail and latency (three blocks at least), and never with Freeze on; Tempo Echo, Triple Filter Delay and Granular Delay report their longest time as their tail (#203).
- Spectral Delay, Blur and Resonator read their dry sound at the latency, not a sample early (#246).
- Looper Overdub puts the input once into every loop sample the head leaves, so Half and Double speed neither double nor skip samples (#247).
- Golden sounds re-recorded: only pitch_correct and the three spectral effects changed (the limiter's and looper's golden runs were unchanged).
- Removed as verified: #46 (`pitch_correct_works_at_96_khz`), #127 (`pitch_correct_dry_meets_wet`), #136 (`pitch_correct_settles_to_one_head`), #128 (`a_peak_seen_ahead_is_held_down`), #203 (`an_echo_waits_for_its_first_repeat`), #246 (`spectral_dry_sound_is_in_time`), #247 (`overdub_writes_each_sample_once`) - each checked to fail with its fix taken out.
- 570 tests pass; clippy clean.

## Round 125 - fix group 7 closed

- The Frequency Shifter's shift is in `FreqShifter::run(io, frames, every_sample)`, so its benchmark way can be tested without the shared control rate.
- Removed as verified: #52 (`a_long_synced_echo_comes_on_time`: 2 bars at 90 BPM arrive at 5.33 s), #133 and #252 (`long_delays_fit_their_lines`), #139 and #144 (`lines_hold_their_longest_times`, at 48, 96 and 192 kHz), #257 (`the_benchmark_way_shifts_the_same`) - each checked to fail with its fix taken out. Fix group 7 has no findings left.
- 574 tests pass; golden sounds unchanged; clippy clean.

## Round 126 - the open test and startup findings (ISSUES.md)

- Marked fixed, not yet verified, as the person asked: #83, #84, #85, #89, #91, #93, #94, #96, #177, #180, #181, #182, #189, #190, #191, #299, #302, #303, #304, #398, #447, #482. #95 re-checked: not a bug (the numbers are sample offsets, not channels). #90, #184 and #298 stay open.
- Golden device data re-recorded: only the sample and drum instruments (now given a sample and note 36), Stutter Repeat and Expander/Gate changed; the demo Set's recording is unchanged.
- 574 tests pass; clippy clean.

## Round 127 - instruments and effects (ISSUES.md)

- Marked fixed, not yet verified: #45, #140 (`held_chords_play_without_asking_for_memory`), #394 (`controls_are_found_by_id`), #391 (`many_mappings_apply_once_and_are_capped`), #253 (golden unchanged), #389 (`partitions_wait_when_the_builder_is_gone`), #397 (`a_pluck_fills_only_the_string_it_plays`) - the tests each checked to fail with their fix taken out.
- 579 tests pass; golden sounds unchanged; clippy clean.

## Round 128 - audio engine and MIDI out (ISSUES.md)

- Marked fixed, not yet verified: #25 (`a_small_scratch_is_caught`, `a_short_buffer_is_caught`), #19 (`worker_threads_are_started_off_the_audio_thread`), #30 (`a_stuck_port_drops_messages_without_waiting`), #23 (`a_scene_tempo_is_handed_over_before_the_launch`), #24 (`the_widest_bus_plays_without_asking_for_memory`) - each checked to fail with its fix taken out.
- 585 tests pass; clippy clean.

## Round 129 - samples, test tone, tempo follower (ISSUES.md)

- Marked fixed, not yet verified: #479 and #121 (`a_low_rate_file_keeps_its_rate`), #294 (`the_test_tone_is_not_freed_by_the_engine`), #60 (`listening_asks_for_no_memory_at_any_rate`) - each checked to fail with its fix taken out (the `lag_lo` floor is a guard the hop scaling already keeps from being needed).
- 588 tests pass; clippy clean.

## Round 130 - files and editing (ISSUES.md)

- Marked fixed, not yet verified: #326 (`only_the_sets_own_refusals_are_counted`), #272 (`slicing_takes_only_the_audio_played`), #266 (`audio_quantize_keeps_hand_placed_markers`), #153 (`consolidated_warped_audio_stays_warped`) - each checked to fail with its fix taken out.
- 592 tests pass; clippy clean.

## Round 131 - tempo lane renders, browser filters (ISSUES.md)

- Marked fixed, not yet verified: #208 (`renders_follow_the_tempo_lane`), #168 (`filter_checks_pick_the_right_rows_quickly`, with `a_long_list_is_ordered_quickly` from before) - each checked to fail with its fix taken out.
- 594 tests pass; clippy clean.

## Round 132 - Convert to MIDI, Cycle Blend (ISSUES.md)

- Marked fixed, not yet verified: #118 (`converted_hits_follow_the_clips_warping`), #49 (`an_analysis_is_made_once_and_lives_with_its_sample`) - each checked to fail with its fix taken out. #175 got a note: the view shares the engine's analysis, kept with its sample; the analysis of a new sample still runs once on the interface thread.
- 596 tests pass; clippy clean.

## Round 133 - recording and the audio thread's memory (ISSUES.md)

- Marked fixed, not yet verified: #18 (`a_long_take_fills_chunks_made_ahead`, `room_is_made_for_each_armed_track`), #20 (`playing_asks_for_no_memory`: the demo Sets, a busy Set with MIDI effects, a rack, an LFO and sends, and a track recording its input, 400 blocks each with no allocation) - each checked to fail with its fix taken out.
- 599 tests pass; golden sounds unchanged; clippy clean.

## Round 134 - the input ring and rack chains (ISSUES.md)

- Marked fixed, not yet verified: #21 (`frames_pass_between_threads_in_order`, and the input tests now through the ring), #207 (`deleting_a_chain_keeps_the_others_devices`) - each checked to fail with its fix taken out.
- 601 tests pass; clippy clean.

## Round 135 - the edit fuzz (ISSUES.md)

- Marked fixed, not yet verified: #184 (`the_check_catches_damage_the_fuzz_used_to_miss`), #298 (`random_edits_keep_the_set_whole` now asks for notes played; fails with the launches and jumps taken out), #90 (the four tests named, all passing).
- 602 tests pass; clippy clean.

## Round 136 - Network Sync note, hand-over pipe, convolution limit (ISSUES.md)

- Marked fixed, not yet verified: #8 (the note in Settings), #126 (`the_secret_is_random_and_kept`, which checks the pipe is named with it), #390 (`a_long_decay_is_bounded_at_high_rates`) - the tests checked to fail with their fixes taken out.
- The codec tests now give each file a folder of its own: sharing one, a test could take it away while another was about to write into it (a failure seen once, from the round 126 clean-up).
- 604 tests pass (twice); clippy clean.

## Round 137 - Cycle Blend analysis in the background (ISSUES.md)

- Checked: the folder is the same as GitHub (`d57bb02`, nothing changed beside it).
- Marked fixed, not yet verified: #175 (`a_live_source_is_analysed_off_the_engine`, checked to fail with its fix taken out).
- 605 tests pass; golden sounds unchanged; clippy clean.

## Round 138 - packaging and check scripts (ISSUES.md)

- Marked fixed, not yet verified: #112, #312, #432, #435, #314 (scripts checked with sh -n and py_compile; the version pattern tried on `version = "0.4.0" # beta`, `version="0.4.0-beta.1"` and an empty one). #107 noted: the scripts are done, build.yml is not.
- The scripts were not run end to end here (they need Linux, macOS or the release build): a try-out on those systems will verify them.

## Round 139 - the GitHub workflows (ISSUES.md)

- Edits to `.github/` were allowed this time. Marked fixed, not yet verified (a CI run will verify them): #98, #97, #105, #430, #434, #429, #99, #106, #308, #101, #14, #108, #109, #15, #107.
- Checked here: both workflows parse as YAML with the jobs, needs, conditions and groups intended; review-report.py tried on a fake clippy output of 3,000 findings (cut to 60,045 characters with no empty headings, the whole list written to its own file), on a failed clippy (says it did not run) and on a clean one (0 findings).
- Left: #309 (pinning actions to commit SHAs needs their current SHAs) and #431 (pinning the Rust version, which also changes local builds), plus signing and packaging choices.

## Round 140 - Windows runtime, Linux file type, older Linux (ISSUES.md)

- Marked fixed, not yet verified: #427 (static C runtime; the release exe's import table lists no C runtime DLL), #433 (Linux file type), #306 (Linux release built on Ubuntu 22.04). The scripts and the workflow parse; the next CI run and a try-out on Linux and a clean Windows verify them.
- 605 tests pass with the new runtime setting; clippy clean.

## Round 141 - pinned actions, Rust version and appimagetool (ISSUES.md)

- Marked fixed, not yet verified: #309 (actions pinned to commits, with Dependabot), #431 (Rust 1.99.1 named in every job), #100 (appimagetool 1.9.1 checked by SHA-256; the x86_64 download matched). The workflows parse; the next CI run verifies them.

## Round 142 - macOS file opening, a Windows installer, #95 closed (ISSUES.md)

- Asked the person which of the remaining issues to do: all three of the ones not needing accounts.
- #428 marked fixed, not yet verified: the macOS Apple-event handler (craft-platform's `apple_events`, with `fmv-macos-events` 0.1.0 added to `vendor/crates` by hand from crates.io, its SHA-256 checked against crates.io's and Cargo.lock's). `cargo check --target aarch64-apple-darwin` passes with no warnings.
- #342 fixed in part: a Windows installer (Inno Setup, `tools/ablecraft-setup.iss`), built by `package-windows.sh` and the Windows release job; not compiled here (no Inno Setup on this computer), the next CI run makes it. Still open: an in-app update check, macOS and Linux installers.
- #95 closed at the person's request as not a bug, moved to FIXED.md with the reason.

## Round 143 - downloads that update in place (ISSUES.md)

- The person declined an update check inside AbleCraft: one download per platform that installs or updates the earlier version, with the install folder chosen in the Windows setup.
- #342 marked fixed, not yet verified: the Windows setup's folder page always shown; a Linux .tar.gz with an install.sh that remembers its folder and version and updates in place (tried here in a scratch home: install, update, remove); release notes per platform.

## Round 145 - the new review's findings, first batch (ISSUES.md)

- Marked fixed, not yet verified: #529 (High: empty waveforms), #483, #484, #485, #486, #487 (and the rest of #18), #488, #489, #490, #492, #493, #494, #495, #498 - each with a test checked to fail with its fix taken out where one applies.
- 616 tests pass; clippy clean.

## Round 146 - interface findings of the new review (ISSUES.md)

- Marked fixed, not yet verified: #538, #540, #541, #543, #544, #526 - each with a test checked to fail with its fix taken out, but #526 and #540 (a field and a drag: a try-out verifies them).
- 620 tests pass; clippy clean.

## Round 147 - files, hand-over, instruments (ISSUES.md)

- Marked fixed, not yet verified: #501, #504, #505, #507, #511, #512 - each with a test, checked to fail with its fix taken out (but #504, whose undone fix would hang the test).
- 626 tests pass; clippy clean.

## Round 148 - editing, SFZ layers, fuzz and panic counts (ISSUES.md)

- Marked fixed, not yet verified: #503, #518, #519, #520, #550, #551 - each with a test checked to fail with its fix taken out.
- 630 tests pass; clippy clean.

## Round 149 - installers, CI, MCP check and small fixes (ISSUES.md)

- Marked fixed, not yet verified: #502, #517, #521, #528, #549, #552, #556, #557, #558, #559, #560, #561. The tests for #502, #517 and #521 fail with the fix taken out; the installer and CI changes wait for a CI run.
- 633 tests pass; clippy clean.
## Round 150 - MIDI out, commands, MCP waits, dialogs and samplers (ISSUES.md)

- Marked fixed, not yet verified: #491, #496, #497, #499, #500, #506, #508, #509, #510. The tests for #496, #497 and #508 fail with the fix taken out.
- 636 tests pass; clippy clean.
## Round 151 - instruments, slicing, tempo following and zones (ISSUES.md)

- Marked fixed, not yet verified: #513, #514, #515, #516, #522, #523, #524, #525, #527. The tests for #513, #523 and #524 fail with the fix taken out.
- 638 tests pass; clippy clean.
## Round 152 - interface details (ISSUES.md)

- Marked fixed, not yet verified: #530, #531, #532, #533, #534, #535, #536, #537, #539, #542, #545, #546, #547, #548. The tests for #542, #545 and #546 fail with the fix taken out.
- 641 tests pass; clippy clean.
## Round 153 - startup, tests, installers and CI (ISSUES.md)

- Marked fixed, not yet verified: #553, #554, #555, #562, #563, #564, #565, #566, #567. The test for #555 fails with the fix taken out; install.sh's version order and review-report.py were tried by hand.
- Also #568 (single-instance-check.py), run against the release build: PASS.
- 643 tests pass; clippy clean.

## Round 154 - 40 findings verified (ISSUES.md, FIXED.md)

- Moved to FIXED.md: #484-487, #489, #490, #492-495, #498, #501-503, #505, #507, #508, #511-513, #517-521, #523, #524, #529, #538, #541-546, #550, #551, #555 - each by a test checked to fail with its fix taken out (#489 and #490 are comment changes, shown by the diff). The test names are in each row.
- Left in ISSUES.md as fixed, not yet verified: the fixes without such a test (UI details, installers and CI, which need a try-out or a CI run), and #483, #488, #504.

## Round 155 - the person's reports: a note heard twice, a plug-in that froze AbleCraft

- Piano roll: a note pressed sounds from the press until the mouse is let go, and the release no longer plays it a second time (it used to sound only when the click ended, and a long press not at all). Test `a_pressed_note_sounds_until_let_go_and_only_once`, checked to fail with the fix taken out.
- A hosted plug-in's window is opened with the engine let go: only its editor handle is taken with the engine held. Before, the engine stayed locked while the plug-in built its window, so a plug-in that waited for its own audio then froze AbleCraft (the sound card waiting on the engine). No plug-in is installed here to try it; a new test draws every built-in device's panel on a track with no sound, and none hangs.
- 654 tests pass; clippy clean; the release build is made. The debug build couldn't be replaced while the person's AbleCraft is open.

## Round 156 - the plug-in freeze found and fixed

- Reproduced with the person's steps in a separate copy (its own settings folder): a clip made by a double-click, then Plug-Ins in the browser - AbleCraft stopped answering, idle, before any plug-in was loaded.
- Cause: `plugins::configure` set the plug-in folders inside `CONFIGURED.get_or_init`, and `set_folders` there called `CONFIGURED.set` - a OnceLock set from inside its own initialisation waits for itself. The first plug-in scan, plug-in added or plug-in window in a session froze AbleCraft for good; the tests never took that path (they use their own empty plug-in folder).
- Fix: the flag is set outside any `get_or_init` (`configure_in` / `set_folders_in`). Test `setting_up_the_folders_never_waits_on_itself`, checked to fail (hang) with the old code. The scan now logs each step with its time.
- Tried again with the same steps: the Plug-Ins list shows (CLAP 0.1 s; Kontakt 8 0.6 s, the slowest VST3), Surge XT (VST3) loads onto the MIDI track and its window opens, and AbleCraft answers throughout.
- 655 tests pass (one diagnostic test ignored: `plugin_bundle_probe`, run by hand); clippy clean.

## Round 163 - the audio engine's new findings (#569-576)

- Fixed: #569 (muted rack chains let go of notes), #570 (a mono key stays mono through Hi-Quality), #571 (routing between tracks asks for no memory), #572 (Track Delay lines keep their room), #573 (sidechains inside rack chains), #574 (the controller list survives a worker panic), #575 (a switch-off panic is counted), #576 (a zero seed still gives noise).
- The tests for #569, #570, #571, #572, #573 and #576 fail with the fix taken out (for #571, a memory request put back on either routing path is caught); those six move to FIXED.md. #574 and #575 are left as fixed, not yet verified.
- 664 tests pass; clippy clean.

## Round 164 - the review of the engine fixes (#577-581), and #20 and #153 finished

- Fixed: #577 (a Chord in a muted chain lets go of all its tones), #578 (a pedal lifted while a chain is muted), #579 (a chain effect's key waits for Delay Compensation), #580 (every delay line gets its room at sync), #581 (a line gaining a channel can't panic).
- Moved to FIXED.md: #577, #580, #581 (tests checked to fail with the fix taken out), and #20 and #153, whose missing parts (#571, #572/#580; #518) are now fixed and verified. #578 and #579 stay fixed, not yet verified (#579's test covers the lag, not the key's hand-over).
- The Build run on main 48716619406 failed only because Ubuntu's package mirror (packages.microsoft.com) answered 403 before the tests ran; the Linux, Windows and macOS builds passed, the Windows job building the installer with REQUIRE_INSTALLER set.
- 684 tests pass; clippy clean.

## Round 165 - try-outs and checks already done move to FIXED.md

- Moved: #557 and #564 (tried by hand when fixed: install.sh in a scratch home, review-report.py with 2,000 made-up findings), #314 (a comment change, read in the diff), #331 (tried today: Edit > Delete from the menu bar deletes the selected note, not the clip).
- FIXED.md gained a Build and release section; every section's count and the totals are worked out from the rows.
- 414 verified; 161 fixed, not yet verified; 3 partly fixed; 3 open.

## Round 166 - drags tested through the real views

- New tests drive the Arrangement view and the piano roll with pointer events (headless): `a_clip_dragged_to_another_track_leaves_its_automation_alone` (#540), `a_drag_ends_when_its_clip_is_gone` (#406), `a_copy_drag_back_to_its_start_leaves_no_copies` (#410); each fails with its fix taken out. #161's own test was checked the same way.
- Moved to FIXED.md: #161, #406, #410, #540 (418 verified; 158 fixed, not yet verified; 2 partly fixed; 3 open). target/mv.py moves findings safely (makes a missing section, recounts from the rows).
- 687 tests pass; clippy clean.

## Round 167 - MPE point drags tested through the real editor

- New tests drive the MPE editor with pointer events (headless): `a_quick_flick_moves_the_point_it_began_on` (#443) and `a_drag_stops_when_another_note_is_picked` (#499); each fails with its fix taken out. Both moved to FIXED.md (420 verified; 156 fixed, not yet verified; 2 partly fixed; 3 open).
- Left for a try-out: #283 (ruler click while playing) and #295 (denominator drag), whose strips' places the tests would have to work out.
- 689 tests pass; clippy clean.

### Round 168 (2026-12-11 11:45 UTC): four more verified

- #295 by a try-out: the time signature denominator steps through 32 and 64 in the control bar and the Clip panel.
- #283 by `arrange::ruler_click_tests` (a ruler click while playing chases a long note; caught when `locate` is swapped for a plain beat set).
- #526 and #527 by `zoneview::zone_field_tests`, which drag a zone's Start and End fields through the real editor; both caught with the old handlers.
- FIXED.md 424; 152 fixed but not yet verified, 2 partly fixed, 3 open.

### Round 169 (2026-12-11 13:15 UTC): the crash findings, verified

- New test helper `src/testui.rs` (tests only): draws a view with no window, feeds it clicks and drags, and finds buttons by their label through egui's accessibility tree (menu entries read "Label Shortcut") or widgets by id.
- #156, #277, #280 by `arrange::menu_delete_tests` (loop start handle under a coarse grid; Delete from a clip's, a locator's and a time signature tag's menu).
- #278, #279 by `session::menu_delete_tests` (Delete, Group Tracks and Ungroup Tracks from a name plate; Delete from a scene's menu).
- #259 by `detail::envelope_drag_tests`; #260 by `app_tests::automation_out_of_order_is_put_in_order_on_opening`.
- Each caught with its fix undone. FIXED.md 431; 145 fixed but not yet verified, 2 partly fixed, 3 open.

### Round 170 (2026-12-11 14:25 UTC): Edit > Delete through the whole window

- `app_tests::edit_delete_from_the_menu_bar_deletes_what_was_picked_last` draws the whole window (`eframe::App::ui` with a test Frame) and uses the real menu bar; verifies #261 and #318. Picking another clip already drops the old notes in three places (Session click, selection keeper, Clip view), so the test sets a left-over pick by hand to reach Edit > Delete's own check.
- `testui::Harness::find` trims labels (the menu bar indents them) and prefers an exact label.
- The findings list is now `ISSUES(N).md`; `target/issues_name.py` renames it after each move (now `ISSUES(148).md`). FIXED.md 433; 143 fixed but not yet verified, 2 partly fixed, 3 open.

## Phase 8 - the CraftLibs look (asked 2026-12-13: "go 100 percent craftlib")

After seeing the Settings, Export and About windows (already CraftLibs' dialog frame and widgets),
the person asked for AbleCraft to go all the way onto CraftLibs. This replaces the 2026-11-29
decision to keep AbleCraft's own drawing. Asked how far (everything CraftLibs has; the shell and
panels first; or a restyle only), with no answer in 30 minutes, so the assumption is: **move every
part CraftLibs has a component for, one step per job, in AbleCraft's colours; the parts CraftLibs
has nothing for stay AbleCraft's drawing.** The sound does not change (golden tests).

What CraftLibs has and does not have (checked at `d362586`, again at `0f80623` on 2026-12-22):

| AbleCraft part | CraftLibs component | Step |
|---|---|---|
| Dialogs and tool windows | craft-ui `DialogFrame`, fields, choices, pickers | done before this phase (`craftdlg.rs`) |
| Mixer and Arrangement header level meters | craft-audio `ui::meter::LevelMeter` (at `0f80623` also a clip light at the bar's end, `MeterBridge` for several bars in one well, and an app-wide `MeterLook`: `Standard` flat zone tones, or `Video` with the good zone shading up from the floor; still no held peak that falls - the app passes the peak each frame - and no average bar over a dimmer peak bar) | tried 2026-12-13, taken back: AbleCraft's own, redone (see "Revision") |
| Mixer volume fader | craft-audio `ui::controls::Fader` | tried 2026-12-13, taken back: stays AbleCraft's (the person) |
| Mixer pan knob | craft-audio `ui::controls::PanKnob` | tried 2026-12-13, taken back: stays AbleCraft's (the person) |
| Mixer channel strip and row | craft-audio `ui::mixer::ChannelStrip`, `StripRow`, `MeterBridge` | stays AbleCraft's (the person) |
| Surround Panner | craft-audio `ui::panner::SurroundPanner` | after the strip |
| Window shell and title bar | craft-ui-shell | later (the macOS menu bar is already craft-menu) |
| Side panels, docking, rails | craft-ui-panels | later |
| Browser list, tags, search field | craft-ui-widgets lists, tables, fields, tabs | later |
| Control bar buttons and number fields | craft-ui-widgets buttons, `value_drag` | later |
| Device knobs (other than pan) | none (CraftLibs has a slider and the pan knob only) | stays AbleCraft's drawing |
| Session clip grid, piano roll, step lanes, drum pads | craft-audio `ui::launcher`, `ui::piano_roll`, `ui::step_lane`, `ui::pads` (this row said "none" until 2026-12-31) | on the task list |
| Arrangement lanes, clip and envelope editors | craft-timeline's, for a video timeline | stays AbleCraft's drawing |
| Instruments, effects, plug-in hosting | none (the SoundCraft crates) | stays |

### Step 1 (2026-12-13): level meters

- The mixer's meters (`widgets::fader_levels`) and the Arrangement track headers' meters are
  craft-audio's `LevelMeter` (`widgets::craft_meter`): CraftLibs' well and edge, its good,
  warning and bad tones (warning from -12 dB, bad from 0 dB) and its peak line. Where the RMS is
  known the bar shows the RMS and the peak is the peak line (before: a dimmed peak bar behind a
  solid RMS bar). AbleCraft's own height gradient (`meter_fill` and its colour table) is gone.
- CraftLibs' bar is straight in dB and AbleCraft's meter scale is bent (more room near 0 dB,
  shared with the fader and its marks), so each level goes in as its place on AbleCraft's scale
  over -70..+6 dB (`widgets::craft_meter_value`): the bar, the fader and the marks still line up.
  Side effect: a screen reader speaks that stretched value, not the level in dB.
- The Arrangement header meter now uses the mixer's scale (it was straight -60..0 dB).
- No peak line in silence (CraftLibs would draw one at the floor).
- craft-audio's `ui` feature is on (its parts are all in `vendor/craft-libs`; the lock file gained
  four lines, no download). Test `widgets::meter_tests::meter_halves_match_and_the_craft_bars_follow_the_fader_scale`.
- Changes on purpose: the meters' look (above). Screenshots retaken. Build, clippy and 794 tests pass.

### Revision (2026-12-13): the mixer back to AbleCraft's own, with new meters

The person, after steps 2 and 3 (CraftLibs' fader and pan knob, commits `c38f71f7` and
`81609a9f`): "the mixer got changed too much, please revise that", "monitor peak output isn't
same width on both sides", and "make the sound visualizations more pristine, more fleshed out".
So:

- Steps 2 and 3 are undone (`git revert`): the mixer's fader and pan knobs are AbleCraft's own
  again, as before them, **for now**: the CraftLibs versions changed the mixer too much. This is
  not a decision to keep the mixer off CraftLibs (corrected 2026-12-13: the person had ticked the
  meters item only because the work seemed stuck); the mixer items of the task list stay open.
- The meters are AbleCraft's own drawing again (`widgets::stereo_meter`), redone to be cleaner
  and fuller: the two bars always exactly the same whole-pixel width, centred as a pair (CraftLibs'
  meter drew an edge round each bar, so one side looked wider); a smooth level gradient (green,
  yellow from -18 dB, orange near 0, red above); the average level (RMS) as the solid bar over a
  dimmer peak bar; a peak-hold line per side that holds 1.5 s and then falls; a clip light per
  side that turns red at 0 dB and stays lit for 3 s; faint ticks every 6 dB inside the well. Used
  by the mixer (tracks, returns, Main, rack chains) and the Arrangement track headers.
- Designed from common mixer conventions; no other program's code was read or copied.
- craft-audio's `ui` feature is off again (nothing uses its meter, fader or pan knob); the lock
  file lost the four lines it had gained.
- For pictures, `ABLECRAFT_METER_PICTURE=1` feeds every meter moving test levels (the meters are
  silent in a screenshot otherwise); checked that way on a zoomed screenshot.
- Tests `widgets::meter_tests`: the halves the same width and centred at any screen scale and
  width, the gradient green to red without jumps, the peak-hold line's wait and fall. Build,
  clippy and 796 tests pass; the Session and Arrangement screenshots retaken.
- Same day, after a picture from the person ("the lines are still different width; idle the
  bottom is rounded and merged, playing it's squared and separated"): the devices' output meters
  had a meter of their own (`App::device_meter`: one rounded box behind both bars when idle,
  square bars of a fractional width when playing). They now draw with the same `stereo_meter`
  as the mixer and the Arrangement headers (keeping their falling level and the held peaks their
  hint reports; a click still puts the clip lights out, `stereo_meter_clear_clips`), so every
  meter has two bars of exactly the same width. Every bar now has its own rounded well, and its
  fill is rounded at the bottom like the well (a cap two corner radii tall under the gradient),
  idle or playing; the clip lights are rounded too. The Drum Bus's Bass meter fill is rounded
  like its well. Checked on zoomed screenshots, idle and with test levels.
- Then ("continue to look for inconsistencies"), found on zoomed screenshots and fixed: the
  browser's CraftLibs search field sized itself to its text and stopped half way along its slot
  (now `Sizing::FillWidth`, up to the filter button as before); an Arrangement header at 0 dB
  read "0" where the mixer and every other header read "0.0" (`arrange::header_db`); the
  headers' send row stopped at the Solo column, short of the volume and pan row above it (now
  the same width); the control bar's key chooser was bare text, boxed only on hover, beside the
  boxed scale chooser (now the same field box).
- Then (the person: "the top part's numbers aren't draggable anymore", "some boxes aren't drawn
  correctly, the channel ones in output"): the control bar's number drag (`widgets::endless_drag_dy`)
  latched onto raw mouse movement for the whole drag once any arrived; when it stopped coming
  (the window layer updated with the craft-libs repin delivers it differently), every later
  frame counted nothing while the pointer was still put back. It now decides each frame: raw
  movement when there is some, else the pointer's own. Test
  `app::app_tests::the_control_bar_tempo_drags` (whole window; raw movement only for the first
  moves, then none: the tempo keeps rising; checked to fail with the old code, 141 -> 141). Not
  yet tried with a real mouse. The output-channel chooser is left out when there is nothing to
  choose (Main, No Output, Sends Only) in the mixer and the Arrangement headers, instead of an
  empty grey box.
- Then ("continue"): the note editor, made tall and scrolled down, showed an empty black band
  under its lowest note (C-2): its lowest scroll limit was a fixed pitch 10 at the top edge. The
  top pitch now goes no lower than the rows that fit, checked every frame (a resize or zoom
  can't leave the band either), the same rule the drum pads already had. Test
  `app::app_tests::a_tall_note_editor_has_no_empty_band_under_its_lowest_note` (fails with the
  old code: top pitch 8 with 57 rows showing).
- Then: a rack's chain rows drew their off "On" and Solo boxes in the rows' own grey, so they
  vanished on every row but the selected one; they now use the volume and pan fields' grey.
  Settings > Audio: the Output and Input device choosers each had their own label width (the
  input's padded with spaces) and didn't start in line; they now share a grid. Each still takes
  the width its entries need: CraftLibs' picker measures itself by them and ignored a fixed
  width or a fill (tried, and taken back). Checked on zoomed screenshots.
- Then: the dynamics devices' display (Compressor and the others sharing it) drew an "Out" meter
  of its own when it had room, a second output meter beside the strip every device has at its
  right edge (very likely the person's "the effects top part shows output too now, remove
  that"); it is gone. Its gain-reduction reading wrote "-0.0 dB" with no reduction; it now reads
  "0.0 dB". The Drum Bus keeps its Out meter (it is its only output meter). Settings' "Turn
  audio on" and "Test tone" buttons are CraftLibs buttons in the normal style beside the
  highlighted Close: kept, on purpose.

## Task list: completely onto craft-libs (the person's decision, 2026-12-13)

This replaces "keep AbleCraft's own drawing" in section 2: everything craft-libs can do now comes
from craft-libs. Work top down; tick each item and add a dated note under it. The sound must not
change (golden tests prove it, or a note says what changed and why; for the effects and the FFT
the person decided on 2026-12-23 that a moved effect may sound different, each change measured in
`docs/AUDIO-MATHS.md`); the look may become craft-libs'.

- [x] Level meters. Not done: tried with craft-audio's LevelMeter on 2026-12-13 and taken back
  the same day (the person had ticked this only because the work seemed stuck, not as accepted).
  CraftLibs' meter can't yet draw what the person asked for (both sides the same width, peak-hold
  lines, clip lights, a gradient), so the meters are AbleCraft's own for now (see "Revision").
  To finish: add those to craft-audio's meter upstream, or draw them on CraftLibs' primitives,
  and match today's look.
  - 2026-12-22 (craft-libs `0f80623`): the bars' gradient is drawn by craft-ui's `ramp` primitive
    (`craft_ui::primitives::ramp`: one colour strip that keeps inside its rounded outline) instead
    of AbleCraft's own mesh over a solid rounded cap (`widgets::meter_span`, `meter_ramp_stops`).
    Same look: before and after screenshots of the mixer with moving levels differ only inside the
    meters, 2,702 pixels by a shade or two (32 by more than 8 of 255, at the rounded floor of the
    bars). Test `widgets::meter_tests::the_craft_ramp_gradient_follows_the_meter_scale` (the
    colour at the bar's top, at -18 dB and at the floor sit where the meter scale puts them;
    checked to fail with the stops placed straight in dB). New direct dependency `craft-behavior`
    (the `Axis` the primitive takes; already built for craft-ui). Still AbleCraft's: the two
    equal halves (`stereo_columns`), the wells, the 6 dB segment lines, the peak-hold lines and
    the clip lights (plain rects), and the hold and clip timing.
    What craft-audio's `LevelMeter` still lacks at `0f80623` for this look: two bars of the same
    whole-pixel width without an edge round each (its `MeterBridge` draws one well with an edge);
    a gradient through the zone colours (it has flat zone tones, or `MeterLook::Video`'s shading
    of the good zone only); the average level as a solid bar over a dimmer peak bar; a bent dB
    scale (its range is straight in dB); a held peak that waits and falls (by design: the app
    passes the peak; it carries nothing between frames). It has a clip light now, at the bar's end.
  - 2026-12-22, the rest: every stereo meter (mixer strips, returns and Main, rack chains, the
    Arrangement track headers, the devices' output meters) is a CraftLibs component,
    `src/craftmeter.rs` `StereoMeter`: a meter in the accessibility tree (named "Level" or
    "Output Meter", its value the louder side in dB), shown through craft-ui's pipeline and
    painted through its content painter (`widgets::paint_stereo_meter`, the drawing that was
    `stereo_meter`'s, moved unchanged: the two equal halves, wells, gradient by `ramp`, 6 dB
    lines, peak-hold lines, clip lights). The hold and clip timing stays in
    `widgets::stereo_meter`, which hands the component each frame's `MeterFrame`. It senses
    nothing, so the fader's drag and the device meter's click still reach what lies under it.
    Same look: an empty Set's screenshots before and after differ in the meters by 17 pixels, each
    by 1 of 255 (antialiasing at the clip lights' corners); with the Feature Showcase playing only
    the bar heights differ (the levels move with time). Test
    `craftmeter::tests::the_craft_meter_is_named_and_lets_clicks_through` (checked to fail with
    the meter sensing presses). Ticked: the meters are on CraftLibs (component, content painter,
    `ramp`) in today's look; craft-audio's own `LevelMeter` still lacks the list above.
- [x] Mixer: fader, pan knob, channel strip. Not done: CraftLibs' fader and pan knob were tried
  on 2026-12-13 and undone because they changed the mixer too much ("please revise that"). To
  finish: bring them back only in a form that keeps the mixer's look (AbleCraft's cap, knob and
  layout), and show it to the person before going further.
  - 2026-12-22 (craft-libs `0f80623`), **waiting for the person to look**
    (`docs/images/mixer-on-craftlibs.png`): the mixer's volume faders and every rotary knob (pan,
    sends, Preview Volume, the rack chains' pan, and the device, rack, kit and granular panels'
    knobs) are CraftLibs components now: `src/craftdrag.rs` (`DragValue`, on craft-ui's component
    contract) - craft-ui runs the press and the edit gesture, craft-behavior's `ValueDrag` the drag
    maths (Shift pressed partway slows only the travel after it), and each control is a slider in
    the accessibility tree with its name ("Track Pan", "Send A", "Volume", the parameter's name).
    The look is AbleCraft's, unchanged: the triangle cap, the arc-and-needle knob and the strip
    layout are still painted by `widgets::fader_levels` and `knob_at` (CraftLibs' `Fader` and
    `PanKnob` paint a slider cap and a dial of their own, and their style hook changes colours
    and sizes, not shapes - so they would change the mixer again). Same feel: 150 points for a
    knob's whole travel, the fader's track height for its own, Shift a quarter (knob) or a fifth
    (fader) as far, double-click resets. Two small differences, CraftLibs': the drag is measured
    from where the press began, so a drag past the end has to come back that far before the
    value moves again; and the drag starts after a few points of movement. The controls take
    no key focus, so AbleCraft's own keys stay where they were. Tried in the running app (the
    pan knob and the fader of track 1 dragged with the mouse: the knob turned, the triangle
    followed the pointer one to one). Tests `craftdrag::tests::a_craft_knob_drags_as_before_is_named_and_takes_no_key_focus`
    (checked to fail with Shift not slowing the drag) and
    `craftdrag::tests::shift_pressed_mid_drag_does_not_jump` (checked to fail with
    `ValueDrag::value` in place of `value_segmented`); the test harness (`src/testui.rs`) now
    installs the craft-ui runtime as the app does. The channel strip (its layout, buttons and
    fields) stays AbleCraft's drawing: CraftLibs' `ChannelStrip` lays a strip out its own way.
    Not ticked until the person has looked.
  - 2026-12-22: the person looked at `docs/images/mixer-on-craftlibs.png`: "looks fine, continue
    with the rest of craftlibs". Ticked. The channel strip's layout stays AbleCraft's (CraftLibs'
    `ChannelStrip` would lay it out its own way).
- [x] Window frame, side panels, browser, control bar.
  - 2026-12-13: the browser's search field is craft-ui's `TextField::search` (a search glyph, a
    clear button while there is text, Escape clears it), same place and size, in AbleCraft's
    colours through the craft theme. Ctrl+F moves focus with CraftLibs' `focus::request` (egui's
    own request reached the field's frame, not its text: the first try failed the new test). Test
    `app::app_tests::the_craft_search_field_takes_typing_not_shortcuts` (whole window: Ctrl+F's
    action, then "mi" typed fills the search and switches neither the computer keyboard nor the
    Info View; checked to fail on the first try). Small steps on purpose after the mixer was
    found changed too much. Next: the browser's tag chips and list rows.
  - 2026-12-22: every press target in the browser is a CraftLibs component,
    `src/craftpress.rs` `PressTarget` (craft-ui runs the press: click, double-click, right-click,
    drag; the target is in the accessibility tree as a button, list item or tree item with its
    name and whether it is picked; no key focus). The tag chips and their finer tags (buttons,
    picked when their filter is on), the groups' titles, the list rows (list items named after the
    entry, picked when selected, dragging onto tracks as before), the side panel's places and
    Add Folder, your own tag chips and Add Tag, Back/Forward, Filter View, the options and column
    menus, Clear, the Name header and the preview's buttons. The look is AbleCraft's, unchanged:
    the browser area of an empty Set's screenshot is pixel-identical before and after. craft-ui's
    own list (`list::ListView`, `ListRow`) and buttons were not used: they lay out and paint rows
    and chips their own way, and the browser keeps its own layout. Craft-ui takes the right press
    itself (`Sense::CONTEXT_CLICK`), so `craftpress::context_into` marks the response
    right-clicked when craft-ui reports a context request - also for the Menu key and a screen
    reader's Show Context Menu, which now open AbleCraft's menus. (This also fixed the knobs:
    since 723bfeef the rack and kit knobs' right-click "map to macro" menus did not open.) Tests
    `craftpress::tests::a_press_target_clicks_double_clicks_right_clicks_and_drags_as_before`,
    `browser::tag_and_key_tests::the_browsers_chips_and_rows_are_named_and_answer_clicks`
    (checked to fail with the rows unnamed) and the knob test's right-click check (both checked
    to fail without the context report).
  - 2026-12-22: the control bar and the status bar: every button, toggle and drag field
    (`drag_steps`: the tempo, the time signature, the position fields; the nudge buttons; the
    crossfader) is a `PressTarget` named by `controlbar::cb_name` ("Play", "Metronome", "Tempo",
    "Signature Numerator"...), toggles picked when on. So are the shared `widgets::toggle_box`
    (named by its visible label, used across the mixer, the Arrangement headers and the device
    panels) and `preview_toggle`. The four hover-only indicators (MIDI and remote activity,
    overload, CPU) take no press and stay `ui.interact`. Same look: the control bar, status bar,
    browser and mixer areas of an empty Set's screenshot are pixel-identical before and after.
    Test `controlbar::craft_target_tests::the_control_bars_targets_are_named_and_answer_clicks_and_drags`
    (checked to fail with the Metronome unnamed).
  - 2026-12-22: the window frame and the side panels. The title bar's Minimize, Maximize/Restore
    and Close buttons and its drag area (move the window; double-click maximizes) are
    `PressTarget`s; so is every divider between panels (`App::splitter_resp`: the browser's
    width, its places column, the Arrangement's mixer height, the bottom panel's height, the clip
    panel's width, and the border between the Clip and Device views), as splitters
    (`craftpress::Kind::Splitter`, the accessibility tree's splitter role) named for what they
    size. The panels themselves stay egui's `Panel`s in AbleCraft's layout, and the title bar its
    own drawing. What CraftLibs has that would change the look (so not used, per the rule that
    the look stays AbleCraft's unless the person says otherwise): craft-ui-shell's
    `DocumentWindow`, `CaptionButton` and `CaptionPlan` (its own caption buttons, laid out per
    platform: on the left on macOS), and craft-ui-panels' docking and rails (panels that dock,
    float and fold into rails). Test `app::splitter_tests::a_splitter_is_named_and_drags`
    (checked to fail with the splitter unnamed). Ticked: the window frame, side panels, browser
    and control bar all take their presses through CraftLibs and are in the accessibility tree,
    in AbleCraft's look.
- [x] Session grid, Arrangement lanes, device panels, knobs, piano roll: craft-ui widgets where
  craft-libs has them; list what it lacks.
  - 2026-12-22: the knobs are done with the mixer item above (every `knob_at` is a CraftLibs
    `DragValue` in AbleCraft's look). For the rest, at `0f80623`: `craft-timeline`'s `ui` has
    clips, a ruler, markers, waveforms, keyframes, slip and trim, a transport and an overview -
    the next thing to read for the Arrangement lanes; craft-libs has no clip-launch grid, piano
    roll or device rack.
  - 2026-12-22: the knobs approved by the person with the mixer ("looks fine, continue with the
    rest of craftlibs").
  - 2026-12-22, the rest: every click target of the Session view (strip buttons Solo, Arm and the
    crossfade A/B, the In/Out choosers, scene and track title clicks...), the Arrangement (its
    buttons, header toggles), the device panels (device title buttons - Device Options, Save
    Preset, Hot-Swap, Reset, Plug-In Window - rack chains, kit pads and returns, EQ and
    dynamics editors, zones), the clip panel and the piano roll's buttons is a `PressTarget`
    (`craftpress::press_sense`), named from the hint it already shows ("Clip Stop", "Track
    Activator"...) or, without one, from a table of its id. Drag surfaces stay egui's own
    press: clips and their edges and fades, notes, piano keys, the note and velocity lanes,
    automation lanes and points, track header drags, locators, sample and grain markers, the
    MPE lanes. Converted, eight tests of those failed (a note that sounds from the press, a
    drag measured from where it began, a quick flick): their editing depends on egui's exact
    press timing, which craft-ui's press machine reports otherwise - and craft-libs has no
    component for them to move onto. Same look: the Session view of an empty Set is
    pixel-identical before and after, the Arrangement differs only where the new tracks' random
    colours differ. Test `session::craft_target_tests::the_strips_solo_and_arm_are_named_and_answer_clicks`
    (checked to fail with the strip buttons back on `ui.interact`). What craft-libs lacks for
    these views (at `0f80623`): a clip-launch grid, Arrangement lanes with clips, fades and
    automation (craft-timeline has clips, a ruler, markers, waveforms and keyframes for a video
    timeline, with another look and editing model), a piano roll, a device rack. craft-ui's
    `tile_grid` and `table` lay out and paint cells their own way. Ticked: what can move without
    changing the look or the editing has moved.
- [x] Use `vendor/craft-libs/crates/audio-dsp` itself, not the modified copy in
  `vendor/craft-audio-dsp` (needs the FFT public upstream; until then keep the copy and say so).
  - 2026-12-22: still blocked: at `0f80623` upstream's `fft` is `pub(crate)` and its
    `Fft::size` test-only, and AbleCraft needs the FFT itself (`src/fft.rs`: spectrum, convolution
    reverb, spectral effects, stems, audio-to-MIDI). AbleCraft takes only `biquad` and `fft` from
    the crate. The copy is now upstream's `0f80623` source with exactly those two lines changed
    (`VENDORED.md` says how to redo it at the next pin; before, it was `6c74844`'s). What would
    unblock it: craft-libs making `fft` public (a pull request to storytold/craft-libs - outward,
    so only with the person's OK), then depend on `vendor/craft-libs/crates/audio-dsp` and delete
    the copy.
  - 2026-12-23 (craft-libs `511f4e8`): everything but the FFT is on the upstream crate.
    AbleCraft's `Cargo.toml` and `vendor/soundcraft-dsp`'s take `craft-audio-dsp` from
    `vendor/craft-libs/crates/audio-dsp` (the filters, and the effects and helpers as devices move
    onto them); the copy is renamed `craft-audio-dsp-fft` (two path packages of one name can't
    sit in one build) and only `src/fft.rs` uses it. AbleCraft now keeps the transform size
    itself, so the copy differs from upstream by one line. **The upstream change that would end
    the copy, exactly:** in `crates/audio-dsp/src/lib.rs`, line 41, `pub(crate) mod fft;` becomes
    `pub mod fft;` (nothing else: `Fft::new`, `forward`, `inverse` and `MAX_SIZE` are already
    `pub` inside it). Not asked upstream: a pull request to storytold/craft-libs needs the person's
    OK, asked separately. Build, clippy and all tests pass, the golden sounds unchanged (the
    filter code is the same). Stays open until the FFT is public upstream.
  - 2026-12-23, **done by the person's decision:** the FFT stays AbleCraft's local copy
    (`vendor/craft-audio-dsp`, package `craft-audio-dsp-fft`); no change to craft-libs is asked.
    Everything else is on the upstream crate (above), so nothing is left of this item.
- [x] The filter designs and DSP in `vendor/soundcraft-dsp` onto `craft-audio-dsp`.
  - 2026-12-22: the filters' running state too: `soundcraft_dsp::biquad::Biquad` now runs on
    `craft_audio_dsp::biquad::Biquad` (TDF-II, f64 state), its f32 coefficients widened once when
    they change (the designs were already craft-libs', 2026-11-29). Golden test: largest
    difference 1.2e-4 of the peak (Pedal), 0.00 dB level change, inside the limit; details and
    numbers in `docs/AUDIO-MATHS.md`. Test
    `fx3::craft_biquad_tests::coefficients_written_directly_take_effect_and_nan_resets` (checked
    to fail when the widened coefficients go stale). What cannot move without changing the sound
    (also in `docs/AUDIO-MATHS.md`, "What did not move"): the first-order sections (craft-libs has
    none), the oscillators (craft-libs' triangle is band-limited and its noise another source;
    the synth also reaches into the phase, which craft-libs keeps private), the plug-ins'
    dynamics, reverbs, delays and modulation (craft-libs' effects are other designs), and
    soundcraft-dsp's crate-internal helpers (smoothing, delay lines, noise). So this item stays
    open: what is left would change how Sets sound, which needs the person's decision.
  - 2026-12-23: **the person's decision:** move the effects, the FFT and everything else
    craft-libs covers; a moved effect may sound different where craft-libs' design differs; where
    craft-libs has no equivalent, keep AbleCraft's own and say why here. Done so far (one device
    per commit; numbers and character in `docs/AUDIO-MATHS.md`, "Devices on craft-libs'
    effects"): the shared adapter `src/craftfx.rs` (a device keeps its own parameters and saved
    keys, a mapping sets the craft effect) and the golden test's move report (taken out with the old implementations, #983) and
    `ABLECRAFT_WRITE_GOLDEN_ONLY`; **Phaser** on craft-libs' `phaser`; **Flanger**; **Expander / Gate**; **Maximizer**; **Ring Mod**; **Signal Generator**; **Gain**; **Dither**; **Invert**; the helper **mixer pan** (craft-libs' `pan::gains`, `PanLaw::Zero`, the same gains); the **first-order filter sections** (craft-libs' `design` module, a Butterworth of order 1: the same coefficients; the 2026-12-22 note that craft-libs has none was wrong); **EQ 1-Band**; **Trim**; **Pitch Shifter**; **Channel EQ** (#992).
  - 2026-12-23, **done:** every device and helper craft-libs covers runs on it (above). Checked
    against all 59 effects of craft-libs `511f4e8` and its public modules; AbleCraft keeps its own
    where craft-libs has no equivalent (each reason in `docs/AUDIO-MATHS.md`, "What did not move"):
    the Compressor (no sidechain high-pass, look-ahead, Limit, Mix, Expand), De-Esser (no Listen),
    Lo-Fi (no Noise, no rate in Hz), Saturator (other curves), Room
    and Plate Reverb (no Diffusion, Width, Low Cut), Mod Delay (no modulation, filter, negative
    feedback), 7-band EQ (6-24 dB/oct cuts; its filters already are craft-libs'), DC Offset
    Removal, Time Shift, Rectifier, Subharmonic, Auto Pan, Channel Strip (no match), AbleCraft's
    own effects and instruments (no craft-libs effect has their controls; no instruments), the
    synth's oscillators (craft-libs keeps the phase private, needed for the second oscillator's
    0.37 start), smoothing, delay lines and noise (`pub(crate)` in craft-libs), Filter Delay's
    per-sample pan, oversampling (private). (Trim, Pitch Shifter and Channel EQ, once on this
    list, moved later the same day, each keeping a small part of its own: a second effect, the
    dry/wet Mix, the Low Cut - #992.) The FFT is the item above. No open finding in
    `ISSUES(31).md` concerned the moved code.
- **Stays (craft-libs has no equivalent):** CLAP and VST3 hosting (`vendor/soundcraft-clap-host`,
  `vendor/soundcraft-vst3-host`).
- **Stays for now (craft-libs has no equivalent), 2026-12-29:** the Script window's engine (#1045).
  CraftLibs at `1de28a0` has no scripting crate, so the Luau engine is AbleCraft's own, on
  `mlua` with `luau0-src` (vendored in `vendor/crates`). It is written to move: `src/script.rs`
  holds nothing of AbleCraft (the sandbox, the limits, the shared text with who wrote each line,
  the colours) and takes the action names it offers from its caller, so AudioCraft's #883 can
  use the same file, and it can become a craft-libs crate when both apps use it. The window
  (`src/scripteditor.rs`) is drawn like the Console, with egui's text editor; the actions a
  script runs are AbleCraft's MCP tools and commands (`src/scriptview.rs`).

### Added with the repin of 2026-12-31 (`1de28a0`)

The 37 new crates and the crates in use were compared with what AbleCraft still does itself.

- [ ] **Session clip grid: `craft_audio::ui::launcher::ClipLauncher`** (craft-audio's `ui` feature)
  for `src/session.rs`' grid. Large, and needs the person's decision: another look, and the drags,
  follow actions and scene columns would have to be fitted. (This document and the README said
  CraftLibs has no clip grid, piano roll or drum pads. That was wrong: craft-audio has had all of
  them behind its `ui` feature.)
- [ ] **Piano roll: `craft_audio::ui::piano_roll::PianoRoll` and `piano_keys::PianoKeys`** for the
  note editor in `src/detail.rs`. Large: AbleCraft's note chance, velocity ranges, MPE lanes, fold
  and scale highlight have to be kept.
- [ ] **Step and velocity lanes: `craft_audio::ui::step_lane::StepLane`; drum pads:
  `ui::pads::PadGrid`; EQ and filter curves: `ui::response::ResponsePlot`** for the hand-drawn ones
  in the device panels. Medium each; one per job, starting with the EQ curve.
- [ ] **The local assistant server: `craft-http-server`'s `read_head`, `read_body` and
  `write_response`** for the request loop in `src/mcp_live.rs` (`serve`, `Deadline`, `respond`).
  Medium: today's answers (411, 414, 202, 504 and the bounded read of a refused request) have no
  match there, so they need a decision or stay ours.
- [x] 2026-12-31: the same server's token and address checks are `craft-http-server`'s
  (`bearer_token`, `token_matches`, `host_matches_loopback`), with what AbleCraft relies on held in
  `mcp_live`'s test `only_this_computer_names_pass`. `httparse` came into `vendor/crates` with it
  (628 crates).
- [ ] **Crashes that are no Rust panic: `craft-native-crash`** beside the panic log that
  `start_logging` (`src/main.rs`) already takes from craft-platform. New for AbleCraft: a plug-in
  or graphics driver that ends the program would leave a line in the crash log. Small to add, but
  it installs signal handlers and an exception filter in a program that hosts other makers'
  plug-ins, so it wants a try-out with real plug-ins on each system first.
- [ ] **A problem report: `craft-problem-report`** (with `craft_platform::diagnostics`) as Help >
  Report a Problem: the version, system, sound card and log with private names masked, to copy or
  save. New for AbleCraft; a feature for the person to ask for.
- [ ] **Waveform overviews kept on disk: `craft_audio::peak_file`** (feature `peaks`) for the peaks
  AbleCraft works out again at each load (`src/model.rs`). Medium: where the files live and when
  they are cleared needs a decision.
- **No use in AbleCraft:** the accounts, model and runner crates (`artcraft-*`, `model-*`,
  `runner`), the disk image and virtual machine crates (`cpio`, `iso9660`, `libvirt-xml`, `osinfo`,
  `ovf`, `qcow2`, `qmp`, `rfb`, `vbox`, `vdi`, `vhd`, `vmdk`, `vmx`, `vt100`), pictures and
  materials (`barcode`, `cutout`, `material-*`, `scanner`), `haptics`, `guard`, `memory`,
  `plugin-ui`, `unix-connect`, and the ones craft-libs uses inside (`ci-root`, `font-instructions`,
  `http-log`, `owner-only`, `ui-contract-tests`). There is still no scripting crate and no plug-in
  host.
