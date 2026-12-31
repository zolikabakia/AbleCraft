# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

### - [x] 1356. On Windows, opening a Set from Explorer while the program runs may leave its window behind the others (Low)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), unproven:** By reading, the launch lets the process serving the pipe come to the front before it hands the Set over, and `single::tests::the_running_copy_may_come_to_the_front` fails without that call. It shows only that the right is asked for, for the right process: whether the window really comes forward needs the try-out (Explorer over a running AbleCraft, double-click a Set).
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. The launch that hands a Set over first lets the process serving the pipe come to the front; not when it only asks, nor for another user's
- **To verify:** `single::tests::the_running_copy_may_come_to_the_front` (that it is asked for, for the right process); whether the window comes forward: `docs/TRY-OUTS.md`

`src/single.rs:465`: The second launch hands the path over without giving the running copy the right to come to the front; `AllowSetForegroundWindow` is called nowhere in `src` or craft-libs. Example: The program is open behind Explorer and the user double-clicks a Set. The Set loads, but Windows refuses the background process's focus request, so only the taskbar button flashes and it looks as if nothing happened.

**Fix:** Call it with the pipe server's process id before handing over (check by trying it).

### - [x] 1432. A warped clip from a Live Set drifts out of time after its last user-placed warp marker (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:03 UTC. A clip goes on after its last marker at the tempo of the last two, and before its first at that of the first two; the average is used only when all of them, the closing one too, lie on it
- **To verify:** `import_tests::a_warped_clip_goes_on_at_its_last_tempo`

`src/als.rs:1346`: `clip_bpm` averages the tempo from the first marker to the last. `audio_secs` then plays everything past the last pin at that average, but Live goes on at the tempo of the last segment, which its hidden closing marker 1/32 beat later gives. Example: Markers (0 s, beat 0), (2.2 s, beat 4) and Live's closing (2.2146 s, beat 4.03125) on a 16-beat loop. Live plays beats 4-16 at about 128 BPM. AbleCraft plays them at about 109 BPM, so the loop is further off with every beat.

**Fix:** Use the slope of the last two markers for the stretch after the last pin (as `warp_bpm`, or as one more pin far out on that line), and the first segment's slope before the first one.

### - [x] 1433. A clip envelope drawn as one flat line in a Live Set is lost, so the clip plays at full level (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:03 UTC. A clip's envelope is kept with one point; a track's flat automation is left out, as its control says the same
- **To verify:** `import_tests::a_flat_clip_envelope_is_heard` (rendered)

`src/als.rs:113`: `envelope_lanes` keeps a lane only when it has two points or its first point is past beat 0. Live stores a flat envelope as one event far before the start (clamped to beat 0), or as two equal ones that the dedup merges into one. Example: A session clip whose Volume envelope is pulled down to a flat 0.5 has the single event Time=-63072000, Value=0.5. It becomes one point at beat 0, the lane is dropped, and the clip opens twice as loud as in Live.

**Fix:** For clip envelopes keep a lane with a single point at beat 0; drop such a lane only for track automation, where the control's own setting says the same.

### - [x] 1434. A Simpler (or a Sampler with one sample) from a Live Set plays the whole sample at the wrong pitch when it was cropped, looped or transposed (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:03 UTC. `sampler_part` sets start, end, loop, keys, velocities, tuning and level from the part, and the device's Transpose is mapped (with its automation; on a Multi Sampler it goes to the zones). A drum pad gets its tuning; its crop, which a pad has no control for, is named in the notice, as is what a Sampler here can't do (a part's own pan, partial key tracking)
- **To verify:** `import_tests::a_simpler_keeps_its_crop_loop_and_pitch`; a real file: `docs/TRY-OUTS.md`

`src/als.rs:1043`: The one-part `sampler` case reads only the sample and its root key. The part's SampleStart/SampleEnd, SustainLoop, Detune and key and velocity ranges are dropped, and so is the device's Transpose, for which `PARAM_MAP` has no row (this also affects `multi_sampler`). Nothing is added to the notes. AbleCraft's sampler has `start`, `end`, `loop_*`, `transpose`, `fine_tune`, `key_*` and `vel_*` for all of these. Example: A Simpler set to -12 semitones, playing frames 40,000-60,000 of a long recording, opens an octave too high and plays the recording from its beginning.

**Fix:** Set them from the part (frames as a percentage of the sample's length) and map the device's transpose and detune. Drum pads lose the same settings through `rack_pads`.

### - [x] 1435. A sample from a library that moved can be replaced by another file of the same name (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:08 UTC. Every ending of the old path is tried, the longest first (the last 64 folders of a deeper one)
- **To verify:** `import_tests::a_moved_librarys_own_sample_is_found`

`src/library.rs:352`: `locate_sample` tries the end of the old path under each Places folder, but `(1..parts.len()).take(6)` takes only the six longest endings. For a deep path the short endings that would match are never tried. The search then falls back to the first file with that name anywhere in the folder. Example: The old path is C:/Users/me/Documents/Music/Ableton/User Library/Samples/Drums/A/Kick.wav and the Place is D:/User Library. The matching ending `Samples/Drums/A/Kick.wav` is the seventh, so it is not tried. `name_index` returns whichever Kick.wav it met first, for example Drums/B/Kick.wav, and nothing is said.

**Fix:** Try every ending, or the last several, longest first.

### - [x] 1436. Layered pads of a Live drum rack put their second sample on an unrelated pad (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:03 UTC. A second layer stays off every pad and is named in the notice; the pad's level and effects are those of the layer it plays
- **To verify:** `import_tests::a_pads_second_layer_goes_to_no_other_pad` (a Set and a preset)

`src/library.rs:418`: In `rack_pads`, when two branches listen to the same note, the second goes to `later` and fills the first empty pad from C1 up. That note then plays a sound it never had in Live, and the layer is missing from its own pad. Example: A drum rack has two chains on D1 (snare body and snare noise) and nothing on C1. After opening, D1 plays only the body, and C1 plays the snare noise.

**Fix:** Don't move a branch whose note is taken to another note; layer it on its pad, or name it in the notes as left out. Only samples with no note of their own should fill empty pads.

### - [x] 1437. Scenes from a Live Set lose their own tempo and time signature without a word (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:03 UTC. `read_scene` reads Tempo and TimeSignatureId when their switches are on (the element names are believed: a real file is in `docs/TRY-OUTS.md`)
- **To verify:** `import_tests::a_live_sets_scenes_and_bars_come_in`

`src/als.rs:654`: `parse_als_with` reads only each scene's `Name`, although AbleCraft's `Scene` has `tempo` and `sig` fields for this. Launching such a scene no longer changes the Set's tempo or signature. Example: A live set has scene 2 at 90 BPM and scene 3 at 140 BPM. Opened in AbleCraft, launching either leaves the tempo at the Set's 120.

**Fix:** Read the scene's Tempo and TimeSignatureId when their enabled switches are on (`clamp_tempo` and `decode_sig` do the conversion); check the element names on a real Set.

### - [x] 1438. Time signature changes along a Live Set's arrangement are dropped, so every bar after the first change is drawn and counted wrongly (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:03 UTC. `read_sigs` turns the main track's time signature envelope into the Set's signature and its changes
- **To verify:** `import_tests::a_live_sets_scenes_and_bars_come_in`

`src/als.rs:611`: Only the main track's fixed TimeSignature value is read. Its automation envelope, where the changes are kept, isn't turned into `song.sig_changes`, and the notes don't mention it. Example: A song in 4/4 with a 3/4 bridge at beat 64 opens as 4/4 throughout. Bar numbers, the metronome's accents and bar snapping are off from beat 64 on.

**Fix:** Read that envelope's events through `decode_sig` into `sig_changes`.

### - [x] 1439. A tempo-synced Delay from a Live Set opens with AbleCraft's default note lengths instead of its own (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:03 UTC. The synced times are mapped by a table; 5/16, which AbleCraft doesn't have, becomes the same time in ms, and the notice says so
- **To verify:** `import_tests::a_synced_delay_keeps_its_times`

`src/als.rs:247`: `PARAM_MAP` carries the Delay's Sync switch and its millisecond times, but not its synced note values. `sync_l` and `sync_r` stay at their defaults (choices 5 and 7), and nothing is noted. Example: A Delay with Sync on and both sides set to 1/16 opens with Sync on but two different default times, left and right, so the echoes fall in another rhythm.

**Fix:** Map the file's synced sixteenth choices onto `sync_l` and `sync_r` with a table; check the setting's name and numbering on a real Set.

### - [x] 1440. On Linux, an SFZ made on Windows can load silent or be refused when the letter case of its sample paths differs from the files (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:08 UTC. `files::AnyCase` finds a path a folder at a time in any letter case; used for an SFZ's samples and `#include`s. Looked at the other loaders: a Live Set's samples and Locate Missing Samples already search by name without regard to case
- **To verify:** `import_tests::an_sfz_in_another_letter_case_loads` (it can fail only on Linux: Windows and macOS open either case)

`src/sfz.rs:607`: `load` opens `dir.join(&r.sample)` exactly as written, and nothing looks for the same name in another case. Example: `sample=Samples\\Piano_C4.WAV` with the file saved as samples/piano_c4.wav. It works on Windows; on Linux every region is missing and the load ends with "none of its N samples were found".

**Fix:** When a sample isn't found, look for each part of its path without regard to case inside the instrument's folder (`#include` paths too).

### - [x] 1441. Convert Drums to MIDI makes notes of one drum that overlap when hits come quickly (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:08 UTC. `drum_notes` ends each note at the next hit of its pitch
- **To verify:** `convert::tests::quick_hits_dont_run_into_each_other` (Convert Drums on a clip)

`src/convert.rs:241`: Every hit gets a fixed length of 0.25 beat, while `drum_hits` can report hits 60 ms apart. The first note's note-off then falls inside the second note of the same pitch. #1094 fixed this for melodies only. Example: Hi-hat 1/32 notes at 60 BPM are 0.125 beat apart. Each 0.25-beat note runs over the next, and on an instrument that follows note-offs the earlier note cuts the later one.

**Fix:** End each note at the next hit of the same pitch when that comes sooner.

### - [x] 1442. Loading an ordinary SoundFont that has more than one preset says its samples weren't found, although every one loaded (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:08 UTC. `sfz::load` gives missing samples and notes apart (`LoadNotes`), and `LoadNotes::said` words each as what it is; `#include` notes too
- **To verify:** `import_tests::a_soundfonts_note_is_no_missing_sample`

`src/sfz.rs:581`: `sf2::load` returns general notes ("has 128 presets; its first was loaded", "only its first 512 zones"). `sfz::load` passes them on as its list of missing samples, and `device_from_item` in `src/app.rs:3898` words them as such. Example: Dropping a General MIDI .sf2 on a track loads its piano correctly, but the notice reads "Piano: 1 of its samples weren't found (C:/.../GM.sf2 has 128 presets; its first, Piano, was loaded...)". The person looks for a file that isn't missing.

**Fix:** Return notes and missing samples separately, or have the caller show a SoundFont's notes as they are. `#include` notes from SFZ files go the same way.

### - [x] 1443. Separate Stems freezes the window while it works on a long recording (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:08 UTC. `src/stemrun.rs`: the separation and the writing of its files run on a thread of their own; the status line shows how far it is and Create > Stop Separating Stems ends it. When done the stems go beside the clip where it is by then, as one undo step; with another Set in place, the clip gone or its track frozen, nothing is put in and no file stays
- **To verify:** `stemrun::tests::stems_come_while_the_set_is_worked_on` and `stemrun::tests::a_stopped_separation_leaves_nothing` (both through the Create menu)

`src/stems.rs:75`: `MAX_SECS` allows 10 minutes, and `App::separate_stems` calls `stems::separate` directly from the menu on the window's thread. The two 17-point medians for every time-frequency bin run on one core. Convert to MIDI was limited to 5 minutes for this reason (#120), but this limit was set only for memory. Example: Separate Stems on a 10-minute 48 kHz stereo mix works through about 57 million bins with two medians each before the window draws again. It stops responding meanwhile, and the system may offer to close AbleCraft with unsaved work in it.

**Fix:** Run the separation on a thread of its own and put the stems in when it is done, as opening a Set does (#799); how long it takes was not measured.
