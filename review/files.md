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

### - [ ] 1498. Stems are thrown away when Collect All and Save is used while they are being separated: the clip is matched by its sample's path too, which Collect All changes (Low)

- **Status:** Open
- **Found:** 2026-12-31 08:13 UTC, commit `fd6bda36` (Cycle 17 validation)

`src/stemrun.rs:198`: Example: Separate Stems on a clip whose sample lies outside the Set's folder, then Collect All and Save while it works. At the end it says 'the clip is no longer there', though it is, and the finished stems are deleted. Seen in a throwaway check.

**Fix:** Match the clip by its id and the sample's data (or file name), not its path.

### - [ ] 1499. When the track was frozen while its stems were separated, the message says the clip is no longer there instead of that the track was frozen: a frozen track holds its render, so the clip isn't found first (Low)

- **Status:** Open
- **Found:** 2026-12-31 08:13 UTC, commit `fd6bda36` (Cycle 17 validation)

`src/stemrun.rs:204`: Example: Separate Stems, then Freeze the track before it is done: 'The stems of mix weren't put in: the clip is no longer there'. Seen in a throwaway check.

**Fix:** Look for the clip in the tracks' frozen originals too, and give the frozen message then.

### - [x] 1500. The Feature Showcase demo's drum kit points at samples in the author's own user folder, so on every other computer its drums are missing (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:13 UTC, commit `fd6bda36` (Cycle 17 validation)
- **Fixed:** 2026-12-31 09:25 UTC. `--make-demo` collects its samples into Samples beside the Set (the code Collect All and Save uses) and names them from there; a Set's samples are looked for beside the Set when it opens. The committed demo was made again with its 15 drum hits. Load Demo builds its Set in the running program from the installed library and saves no path
- **To verify:** `song_edit_tests::the_demo_sets_bring_their_samples`, `song_edit_tests::no_file_names_a_persons_folder`, `song_edit_tests::the_written_showcase_finds_its_loop`

`demo/AbleCraft Feature Showcase.ablecraft:1`: The paths start with the Core Library in the author's own AppData folder, which also shows a user name in a public file. Example: Someone downloads AbleCraft and opens the Feature Showcase: the 808 kit is silent and its samples are named as missing.

**Fix:** Have the maker of the demo collect the kit's samples beside the Set (demo/Samples) or name Core Library sounds without the user's folder, make the committed demo again, and test that no file of the project holds a path in a user folder and that the demo opens with every sample from another folder. Look at the demo that --make-demo and Load Demo give too.

### - [ ] 1527. A warped Live clip whose steady tempo is outside 20 to 999 BPM plays at the wrong speed (Low)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/als.rs:1562`: `clip_bpm` clamps the tempo, but `warp_pins` finds the markers steady and returns no pins, so nothing keeps the real rate. The stretch after the last marker is wrong in the same way. Example: A long texture is warped in Live at a segment tempo of 10 BPM, with markers at (0 s, beat 0) and (24 s, beat 4). It imports with `warp_bpm` 20 and no pins, so 4 beats play only 12 s of the file: the audio is stretched differently and the clip ends at the wrong place.

**Fix:** When the unclamped tempo is outside the range, keep the markers as pins in `warp_pins` instead of returning an empty list.

### - [ ] 1528. A Live Delay with one side synced and the other in milliseconds imports with both sides in one mode, and nothing is said (Medium)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/als.rs:254`: `PARAM_MAP` reads only `DelayLine_SyncL` for AbleCraft's single `sync` switch. `DelayLine_SyncR` is never looked at, here or in `synced_delay`. Example: A Delay has left synced to 1/8 and right unsynced at 23 ms. After import `sync` is on for both, so the right side plays the leftover synced note length instead of 23 ms, with no notice.

**Fix:** When the two differ and Link is off, set `sync` to 0, work the synced side out in ms at the Set's tempo as `synced_delay` does for 5/16, and add a note.

### - [ ] 1529. Macros 9 to 16 of a Live 11 or 12 rack are dropped without a word (Low)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/als.rs:1024`: `read_device` reads only `MacroControls.0` to `.7`, and `macro_maps_of` skips any mapping whose macro number is 8 or more. Their mappings and automation go too. Example: A rack's Macro 12 is mapped to a filter cutoff and automated in the Arrangement. After import the cutoff stands still, and the opening notice doesn't mention it.

**Fix:** AbleCraft's rack has eight macros, so add an entry to `notes.skipped_devices` when a macro past the eighth is mapped or automated.

### - [ ] 1530. The clip envelopes of an unwarped audio clip may run at the wrong speed (Medium)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/als.rs:1536`: `read_clip` turns every other time of an unwarped clip from seconds into beats with `to_beats`, and so does `fades`. `clip_envelopes` gets only `shift` and takes the event times as beats. Example: If Live stores these times in seconds like the clip's other times: an unwarped clip in a 120 BPM Set has a volume fade from 0 s to 4 s. It imports as a fade over 4 beats (2 s), so the clip goes quiet twice as early as in Live.

**Fix:** Check a real Set with an unwarped clip that has a drawn envelope; if its times are in seconds, multiply them by `unwarped_beats(cn, tempo)` before adding `shift`.

### - [ ] 1531. Samples in older Live files may be looked for in the wrong place, with a false 'network path' refusal on Windows (Low)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/library.rs:243`: For the old `RelativePathElement` form, `sample_paths` joins the `Dir` values with '/'. An empty `Dir`, which I believe is how older files write 'one folder up', then gives a path starting with '/' or '//'. Example: An old Set refers to a sample by two empty `Dir` elements, then 'Samples', then 'Kick.wav'. The relative path becomes '//Samples/Kick.wav', which `dir.join` takes as a whole path and `is_network_path` calls a network share. The file two folders up is never tried, and the person is told a network path was refused.

**Fix:** Turn an empty `Dir` into '..', after checking an old .als or .adg file.

### - [ ] 1532. An SFZ region tuned by more than a semitone plays out of tune (Medium)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/sfz.rs:334`: `tune` is clamped to -100..100 cents, but instruments written for ARIA or sfizz use larger values. Its other name in those players, `pitch`, isn't read at all. Example: A region has `tune=-150` to correct a sample recorded sharp. It is held to -100, so that key plays 50 cents sharp next to its neighbours. A region with `pitch=30` gets no correction.

**Fix:** Read `pitch` as a second name for `tune` and widen the clamp (e.g. -9600..9600). `load` can already carry whole semitones into the zone's root or tuning; check that `Song::sanitize` leaves a larger zone tune alone.

### - [ ] 1533. A SoundFont with more than 512 MB of samples loses zones without a word (Medium)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/sf2.rs:55`: `SF2_LIMIT` lets files up to 2 GB in and names 1 GB orchestral fonts as normal, but `craft_sf2::read` keeps only the first `MAX_POOL_FRAMES` (2^28) 16-bit frames. Regions past that are dropped, and one across the end is cut short. `load_into` adds no note. Example: Load a 1 GB piano font whose upper keys' samples lie in the second half of the file. The Multi Sampler opens with no error, and the upper keys are silent.

**Fix:** When `font.pool.len()` reaches `craft_sf2::MAX_POOL_FRAMES`, add a note that the font is too big to load whole, or refuse it; or raise the reader's limit.

### - [ ] 1534. A looped Live Sampler with several samples loops one frame short, so short loops play sharp (Medium)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/als.rs:611`: In the file the loop's End is the last frame played: `sampler_part` adds 1 to it for a single sample. `sample_zone` puts it into `Zone::end` as it is, and that is the frame past the last one. The same goes for `SampleEnd` on line 606. Example: A Sampler has two parts, each looping a single cycle from frame 1000 to 1099 (100 frames). The import loops 99 frames, so held notes are about 17 cents sharp, while the same part alone in a Simpler is in tune.

**Fix:** Use `to + 1` for a looped zone's end and `SampleEnd + 1` for a zone that doesn't loop, keep 0 as 'to the end', and adjust `is_cropped`, which reads `z.end`.

### - [ ] 1535. Using the other format of a missing plug-in leaves the old one's automation behind in the Set (Medium)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/missing.rs:200`: The 'Use ... instead' button writes the new device over the slot with `*slot = nd` and never calls `forget_devices`. The old id's lanes, clip envelopes and modulator targets stay, aimed at no device. Deleting or replacing a device elsewhere clears them, because an id used again later would be moved by them (#747). Example: Swap an automated missing VST3 for its CLAP version, delete that later, then save and reopen the Set. `Song::fix` counts new ids from the devices left, not from the lanes, so a device added next can get the old id and is moved by the old plug-in's automation.

**Fix:** Call `crate::model::forget_devices` on the track with `device_uids_deep` of the old device after the swap.

### - [ ] 1536. Converting a warped audio clip that has a Groove Pool groove gives MIDI without the feel that is heard (Medium)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/convert.rs:289`: `grooved` shifts the audio only in the engine's copy of the Set. `clip_source` and `as_heard` work on the clip without it, and the new MIDI clip never gets the clip's `groove`. Example: A straight drum loop is warped and plays with a swing groove from the pool. Convert Drums to New MIDI Track gives straight notes, so played together with the loop every off-beat hit flams.

**Fix:** Set `midi.groove = src.clip.groove` when the original clip was warped (`as_heard` switches warp on for unwarped ones, whose audio no groove moves).
