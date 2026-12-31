# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(136).md`](../ISSUES(136).md).

### - [x] 6. Access tokens do not come from the system's random source (Low)
- **Note:** Validation 2026-12-23 (separate reviewer): no test can tell the sources apart: the fallback (four SipHash outputs with random keys) is also 64 hex digits and different every call; `new_token` (src/mcp_live.rs:514) does use `getrandom::fill` at `f7375684`. Confirmable by reading only, unless the random source is made injectable.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code); the Network Sync id at `src/netsync.rs:247` is made the same way
- **Fixed:** 2026-12-05 22:43 UTC, on top of commit `20a6dd8`. `new_token` takes 32 bytes from the system's random source (`getrandom::fill`, already in the build through other crates; now a direct dependency) and keeps the hashed time only as a fallback.
- **Note:** 2026-12-09 18:03 UTC. No test can tell the fix apart: tokens from the old hasher were also 64 hex digits and different each time. Which source the bytes come from can only be read.
- **Re-checked:** 2026-12-20 UTC, `new_token` still takes 32 bytes from `getrandom::fill` (`src/mcp_live.rs:498`); the fix is in place at `156ab2cb`, but no test can fail without it, so it stays here (separate validation)

`src/mcp_live.rs:478` (`new_token`, also used for session ids) builds tokens from `RandomState`
hashes of the time and the process id. `RandomState`'s keys are random, so this is hard to guess in
practice, but it is not a cryptographic generator.

**Fix:** `getrandom::fill(&mut [0u8; 32])` and hex-encode it.

### - [x] 1340. An assistant's open_set that fails still ends the recording the person is making. mcp_one_call calls finish_recording() as soon as the tool is named new_set, load_demo or open_set, before the server has checked that the file exists or can be read (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:04 UTC. The recording ends only once another Set has really taken the open one's place: the take goes into the Set from before the call, which Ctrl+Z brings back. The same for new_set and load_demo, which a wrong argument refuses
- **To verify:** `recording_tests::a_set_an_assistant_cannot_open_ends_no_recording`

`src/mcp_live.rs:1787`: Example: The person is recording a take, MCP is at Full, and an assistant calls open_set {"path": "typo.ablecraft"}. finish_recording() stops the transport and places the cut-off take. The tool then answers "there is no ...typo.ablecraft". No Set was replaced, but the performance was cut short.

**Fix:** For open_set, load and check the file first, and finish the recording only once the replacement Set is ready.

### - [x] 1341. After a time signature change, every MCP bar number is wrong: assistants place clips, move the playhead and read positions at other bars than the ruler shows. apply_transport and live_state (lines 1261-1265), and in src/mcp.rs info (335, 349-352), add_clip (510-528) and set_clip_notes (752), all use the first signature's bar_len() and ignore sig_changes (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:04 UTC. transport, live_state, set_info, add_clip and set_clip_notes count the ruler's bars (`Song::bar_of`, `Song::bar_beat`), scripts with them (the same tools); live_state gives the signature at the playhead and set_info lists where it changes
- **To verify:** `bars_tests::an_assistants_bars_are_the_rulers`

`src/mcp_live.rs:1855`: It is the same mistake as #1320, whose write-up names only the control bar. Example: A Set in 4/4 changes to 3/4 at beat 4. The ruler's bar index 2 starts at beat 7. transport {"bar": 2} moves to beat 8, and add_clip {"bar": 2} puts the clip at beat 8, one beat off the bar line. With the playhead at beat 7, live_state reports bar 1, beat 4.

**Fix:** Convert between bars and beats through Song::bar_info and an inverse of it, and work out lengths in bars from the signature in force there.

### - [x] 1342. set_info tells an assistant that a Set in any scale other than Minor is "major". info() writes minor for scale index 1 and major for everything else, but SCALES also has Dorian, Phrygian, Harmonic Minor, the pentatonics and more (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:04 UTC. set_info and set_tempo_key give the scale's own name, and set_tempo_key takes any scale by it
- **To verify:** `bars_tests::an_assistant_is_told_the_scale` (every scale, there and back)

`src/mcp.rs:361`: The set_tempo_key reply at line 422 does the same. Example: The person's Set is in D Phrygian. An assistant or script reads set_info, gets key D, scale major, and writes a part with F# and C#, which clashes with the song. set_tempo_key {"tempo": 100} on the same Set also answers "key D major".

**Fix:** Report Song::scale_name() in both places.

### - [x] 1388. A damaged or hostile Set file can send huge pitch bends to per-note instruments (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:46 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:56 UTC. `Expr::tidy` holds each value to its lane's range, and `sanitize` calls it for every note of every clip, those a frozen track keeps included (it was called for `load_set` only)
- **To verify:** `limits_tests::a_files_curves_and_mappings_are_held_to_their_ranges`

`src/model.rs:233`: `Expr::tidy` only replaces non-finite values and never holds them to the ranges in `EXPR_LANES` (pitch ±12, slide and pressure 0..1). The shared MIDI path clamps, but `expressions_at` passes the raw value to `note_expression_id`. `load_set_from` also tidies only `clips_mut`, so a frozen track's kept clips are never tidied. Example: A Set file has a note with a pitch point of 1e30 on a Duo Synth or Grain track. `tidy` keeps it because it is finite, and the voice is handed a bend of 1e30 semitones. If the voice doesn't limit it, 2^(bend/12) is infinite and its phase becomes NaN.

**Fix:** Clamp each value to its lane's range in `tidy`, and call it through `each_clip_mut`. Check whether each per-note instrument limits the bend itself.

### - [x] 1389. `sanitize` never checks the Min and Max of key and MIDI mappings, so a Set file can put NaN into a track's volume, pan or send (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:46 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:56 UTC. `sanitize` holds Min and Max of key, MIDI and rack macro mappings to 0..1, and macro variations to 0..127. The finding's own number can't come in: a Set file with 1e39 is refused ("number out of range"). But -3e38 to 3e38 is taken, and that span is infinite, with the same result
- **To verify:** `limits_tests::a_files_curves_and_mappings_are_held_to_their_ranges` (a Set file with -3e38 to 3e38; the key pressed twice, the knob at 0)

`src/model.rs:3631`: `lo` and `hi` are f32, and a JSON value such as 1e39 loads as infinity. The mapping code computes `lo + (hi - lo) * val`, and the `clamp(0.0, 1.0)` after it keeps NaN. Example: A Set file maps CC 7 to a track's Volume with "hi": 1e39. Turning the knob to 0 gives 0 + inf * 0 = NaN, so `volume_db` is NaN. The engine gets the Set before the full check at commit, so NaN reaches the mix.

**Fix:** Hold `lo` and `hi` of `key_maps` and `midi_maps` to 0..1 in `sanitize` (and the rack `macro_maps` ranges with them).

### - [x] 1390. Importing a huge file named .mid reads all of it into memory on the window's thread before anything checks it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:46 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:56 UTC. Read with `read_bytes_limited`, up to 64 MB
- **To verify:** `limits_tests::a_huge_midi_file_is_not_read`

`src/editops.rs:1060`: `import_midi_path` uses a plain `std::fs::read`; Sets, presets, SFZ and SF2 files all have a size limit. Example: Someone drops or picks a multi-gigabyte file that is named, or renamed, `song.mid`. The window freezes while the whole file is read, and AbleCraft can run out of memory and lose unsaved work. It should have been refused as too big.

**Fix:** Read it with `crate::files::read_bytes_limited` and a limit of its own, for example 64 MB.
