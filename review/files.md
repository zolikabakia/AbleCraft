# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(135).md`](../ISSUES(135).md).

### - [x] 1344. Key splits and velocity layers of a Live instrument rack are lost: every chain plays on every key (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. The chain's key and velocity ranges are read from its `ZoneSettings`, or from the chain itself; without them it plays everywhere, as before. The same reader serves Sets and presets. Looked at the other things a chain has: its selector zone, level, pan, on/off and solo are read. Whether a real file calls them this is a try-out
- **To verify:** `import_tests::a_racks_key_and_velocity_zones_come_in` (a Set opened and a preset dropped); a real file: `docs/TRY-OUTS.md`

`src/als.rs:816`: The import reads a chain's chain-select zone but never its key and velocity ranges, though `Chain` has `key_lo`/`key_hi` and `vel_lo`/`vel_hi` for them. Example: Open a Set whose rack has a bass on the keys below C3 and a piano above. After import one key plays both together over the whole keyboard, and the import message doesn't mention it.

**Fix:** Read the ranges from the branch's `ZoneSettings` (`KeyRange`, `VelocityRange`) into those fields; check the element names in a real Set.

### - [x] 1345. A Live rack preset (.adg) may load as an empty rack without a word (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. Chains are read from inside the rack or, when there are none, from the `BranchPresets` beside it, their devices from `DevicePresets` and their mixer from `MixerPreset`; racks inside racks and drum racks too
- **To verify:** `import_tests::a_rack_preset_with_its_chains_beside_it_comes_in_whole` (a file dropped, with a rack inside a chain); a real file: `docs/TRY-OUTS.md`

`src/als.rs:790`: The import reads chains only from `Branches` inside the rack element, while .adg files, as far as known, keep them beside it in `BranchPresets`, with devices under `DevicePresets`. The kit test at `src/library.rs:2149` uses that layout, but the rack test uses the Set's. Example: Drag an audio effect rack .adg with a reverb and a delay chain onto a track. `Branches` is empty in the file, so a rack with no chains and no effect is added, and nothing is reported as left out.

**Fix:** For a preset, read the `BranchPresets` chains too, and check with a real .adg.

### - [x] 1346. A pad of an imported Live drum rack can get the wrong file as its sample (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. A pad's file is looked for in its `SampleRef`; a pad without one stays empty. The other places that read a sample already start from a `SampleRef`
- **To verify:** `import_tests::a_drum_pads_sample_is_its_own` (a Set and a preset); a real file: `docs/TRY-OUTS.md`

`src/library.rs:411`: `sample_of(b)` ends in `sample_paths` (line 237), which takes the first `FileRef` anywhere in the pad's branch, not the one inside its `SampleRef`; Live devices can hold a preset's `FileRef` too. Example: A pad's Simpler was loaded from a preset, so its XML has a `LastPresetRef` with a `FileRef` ahead of the sample. The pad gets the .adv path, plays nothing and is named as a missing sample. A pad that holds only a synth gets a missing sample it never had.

**Fix:** Take the branch's `SampleRef` first and skip a pad without one (check with a real .adg that has a `LastPresetRef`).

### - [x] 1347. A Sampler with many samples opens from a Live Set as one sample stretched over the whole keyboard, and nothing says so (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. More than one part makes a Multi Sampler with a zone for each: keys, velocities, root, tuning, key tracking, level, pan, start, end and sustain loop, with the Sampler's envelope, level and velocity; a missing sample keeps its zone and path. A drum pad plays one sample: how many more it had is said
- **To verify:** `import_tests::a_samplers_samples_each_get_their_zone`; a real file: `docs/TRY-OUTS.md`

`src/als.rs:934`: The import takes only the part that covers middle C. Example: Open a Set with a sampled piano of 30 parts, or a bass and lead split across the keys. Every key plays the middle C sample repitched, the low and high parts are gone, and the import message doesn't mention it.

**Fix:** Build a `multi_sampler` with one zone per `MultiSamplePart` (keys, velocities, root), or at least name the dropped parts in the import notes.

### - [x] 1348. A Live drum rack's pad levels are lost: a pad's own chain volume, pan, mute and solo aren't read (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. Each pad's level, pan, on/off, solo and choke group go into the pad's own mix. A dropped drum rack preset comes in by the same way, so it keeps them, and its pads' effects, which were lost
- **To verify:** `import_tests::a_drum_racks_pad_levels_come_in` (a Set and a preset); a real file: `docs/TRY-OUTS.md`

`src/als.rs:899`: Ordinary racks read theirs at lines 803-814; drum pads get default chains. Example: A kit has its hi-hat chain at -12 dB, panned left, and one pad muted. After import the hi-hat plays at full level in the centre and the muted pad sounds.

**Fix:** Read each drum branch's mixer into the pad's mix or chain, or name what is lost in the notes.

### - [x] 1349. Autosave can be off for a whole run without the user knowing (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. When the chosen folder can't be opened, this run's copies go to AbleCraft's own and a notice at the start says so; with neither, a notice says autosave is off, and saving a copy reports that it failed. Settings shows the folder in use
- **To verify:** `picks_tests::autosave_says_when_its_folder_is_gone`

`src/prefs.rs:383`: When the autosave folder can't be opened, `open_recovery` only writes a log line and returns None, and the autosave code in `src/app.rs:5256` then reports success with nothing written. Example: The autosave folder chosen in Settings is on an external drive that isn't plugged in. The program starts normally with autosave shown as on, then crashes after two hours of work, and there is no recovery copy.

**Fix:** Fall back to the default autosave folder and show a notice.

### - [x] 1350. Stem separation puts half of a wide, steady sound into Drums (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. The level of a bin is the mean of the two sides' levels, not the level of their sum
- **To verify:** `stems::tests::a_sound_with_opposite_sides_keeps_its_stem` (a tone and clicks, half of each in the wrong stem before)

`src/stems.rs:132`: The harmonic/percussive split measures only the mid signal `(l + r) * 0.5`, which is near zero where left and right are out of phase, so the mask falls back to one half. Example: Separate a song with a stereo-widened pad where L is about -R. The mid magnitude is near 0 in those bins, the harmonic mask becomes 0.5, and the held pad is heard at half level in the Drums stem and is missing from its own.

**Fix:** Measure the two channels' magnitudes, for example `(|l| + |r|) / 2`.

### - [x] 1351. Convert Melody or Harmony writes the wrong pitches for a clip in Repitch warp mode (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. With Repitch the shift is worked out from the speed each note or beat plays at - the clip's tempo and warp markers against the Set's, or the tempo lane's where the clip lies - and Transpose, which Repitch doesn't use, is left out. Slice and Extract Groove take no pitch from the clip
- **To verify:** `convert::tests::a_repitched_clip_converts_at_the_pitch_heard` (melody, chords, a marker; Tonal unchanged)

`src/convert.rs:226`: The shift counts only Transpose and Detune, but in that mode the engine (`warped_sample`) ignores both and plays the file at the Set's tempo over the clip's, which moves the pitch. Example: A 60 BPM melody loop in Repitch mode plays in a 120 BPM Set, so it sounds an octave up. Convert Melody to New MIDI Track writes the notes an octave below what is heard.

**Fix:** For `warp_mode` 3 use `12 * log2(tempo / warp_bpm)` as the shift, or the local speed where there are warp markers.

### - [x] 1352. Many Scala tuning files are refused as not being text (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. Text that isn't UTF-8 is read as Latin-1, by the reader SFZ files had (`files::read_old_text_limited`). The other text files read are AbleCraft's own, or XML that says its encoding
- **To verify:** `import_tests::an_old_tuning_with_an_accent_loads`

`src/library.rs:1072`: `load_scala_scale` reads with `read_text_limited`, which accepts only UTF-8, while older .scl files are often Latin-1. Example: Load a .scl file whose description has an "é" stored as the single byte 0xE9. The tuning isn't loaded and the message says it is not a text file, though its pitches are plain ASCII.

**Fix:** Fall back to Latin-1 as `sfz::read_sfz_text` does.

### - [x] 1353. "Save as Default Preset" on a hosted plug-in can't work on Windows (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. The file is named after the kind with what a file name can't hold written as `%` and a number; one saved under the plain name is still read. A plug-in's default keeps its patch as well as its controls, and a plug-in added from the browser starts with it
- **To verify:** `import_tests::a_plug_ins_default_preset_is_kept_and_used` (the menu's row, then a plug-in added from the browser)

`src/library.rs:552`: The menu offers it for plug-ins, but the file name is the raw device kind, whose id prefix holds a colon (such as `vst3:...`), which Windows doesn't allow in a file name. Example: On Windows, right-click a VST3 plug-in and choose Save as Default Preset. The write fails with a file error or goes into an alternate stream, and the next copy of the plug-in starts with its factory settings.

**Fix:** Encode the kind for the file name, and check that a plug-in added from the browser applies its default too: only the Effect item calls `apply_default_preset`.

### - [x] 1354. An older device preset whose sample is on a network path loses that path for good (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. The path stays on the Sampler, unopened, and is named as missing
- **To verify:** `import_tests::an_older_presets_network_sample_keeps_its_path`

`src/library.rs:641`: The branch that refuses to open the path sets the sample to None, where a sample that merely can't be opened keeps its path (#1238). Example: Load a version 1 Sampler preset that points at `\\\\nas\\samples\\pluck.wav`. The Sampler opens empty, Locate Missing Samples has nothing to look for, and saving the Set drops the reference.

**Fix:** Keep the path with no data, still without opening it, and name it as missing.

### - [x] 1355. Some SFZ instruments sound a pedal noise on every key (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. `on_` and `start_`, each with `locc`, `hicc`, `lohdcc` and `hihdcc`, all mark a region a controller starts
- **To verify:** `sfz::controller_region_tests::controller_only_regions_are_left_out` (extended with each spelling)

`src/sfz.rs:278`: Only `on_locc`/`on_hicc` mark a region as started by a controller; the spellings `start_locc`/`start_hicc` and `on_lohdcc`/`on_hihdcc` are missed. Example: An SFZ piano has a pedal-down region written with `start_locc64=64 start_hicc64=127` and no key range. It loads as a normal zone over all keys, so each note also plays the pedal thump.

**Fix:** Test for those prefixes as well.

### - [x] 1356. On Windows, opening a Set from Explorer while the program runs may leave its window behind the others (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. The launch that hands a Set over first lets the process serving the pipe come to the front; not when it only asks, nor for another user's
- **To verify:** `single::tests::the_running_copy_may_come_to_the_front` (that it is asked for, for the right process); whether the window comes forward: `docs/TRY-OUTS.md`

`src/single.rs:465`: The second launch hands the path over without giving the running copy the right to come to the front; `AllowSetForegroundWindow` is called nowhere in `src` or craft-libs. Example: The program is open behind Explorer and the user double-clicks a Set. The Set loads, but Windows refuses the background process's focus request, so only the taskbar button flashes and it looks as if nothing happened.

**Fix:** Call it with the pipe server's process id before handing over (check by trying it).

### - [x] 1358. A Live single-device preset (.adv) may never load (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. A device right under the root is taken first; an effect's preset can be dropped on audio tracks and groups too, and one AbleCraft has no version of is named
- **To verify:** `import_tests::a_single_devices_preset_loads`; a real file: `docs/TRY-OUTS.md`

`src/als.rs:395`: The import looks for the device only inside a `<Device>` element, while .adv files, as far as known, hold it directly under `<Ableton>`. Example: Drag a Reverb .adv onto a track. No `<Device>` element is found, so no device comes back; the file is then tried as a kit and fails, though the effect is one the import knows.

**Fix:** Also try the root's child elements that are named in `DEVICE_MAP`; check with a real .adv, as the project has none to test with.

### - [x] 1359. A sample chosen in a Load dialog can land in another Set's device (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. Ids do repeat between Sets. Every file dialog now remembers the Set it was asked in, and its answer does nothing in another: a device's sample or kit, zones, a tuning, Save As, exports and imports. Only choices that aren't for the Set (a Set to open, a folder in Settings or Places, the manual, the Console's text, a kit already in hand) go ahead
- **To verify:** `import_tests::a_file_chosen_for_another_set_is_left_alone` (Sampler and Multi Sampler, the same Set and another)

`src/filedlg.rs:101`: The answer finds its device by uid alone (`edit_device`, line 75), and a Set handed over by a second launch is requested without checking for an open dialog. Example: Click Load on a Sampler, leave the dialog open and double-click another saved Set in Explorer. That Set opens; if one of its devices has the same uid, the chosen file replaces that device's sample and marks the Set changed.

**Fix:** Remember which Set asked and drop the answer if it changed (check whether uids can repeat between Sets).
