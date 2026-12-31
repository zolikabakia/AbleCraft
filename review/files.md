# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(200).md`](../ISSUES(200).md).

### - [x] 1356. On Windows, opening a Set from Explorer while the program runs may leave its window behind the others (Low)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), unproven:** By reading, the launch lets the process serving the pipe come to the front before it hands the Set over, and `single::tests::the_running_copy_may_come_to_the_front` fails without that call. It shows only that the right is asked for, for the right process: whether the window really comes forward needs the try-out (Explorer over a running AbleCraft, double-click a Set).
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. The launch that hands a Set over first lets the process serving the pipe come to the front; not when it only asks, nor for another user's
- **To verify:** `single::tests::the_running_copy_may_come_to_the_front` (that it is asked for, for the right process); whether the window comes forward: `docs/TRY-OUTS.md`

`src/single.rs:465`: The second launch hands the path over without giving the running copy the right to come to the front; `AllowSetForegroundWindow` is called nowhere in `src` or craft-libs. Example: The program is open behind Explorer and the user double-clicks a Set. The Set loads, but Windows refuses the background process's focus request, so only the taskbar button flashes and it looks as if nothing happened.

**Fix:** Call it with the pipe server's process id before handing over (check by trying it).

### - [ ] 1530. The clip envelopes of an unwarped audio clip may run at the wrong speed (Medium)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/als.rs:1536`: `read_clip` turns every other time of an unwarped clip from seconds into beats with `to_beats`, and so does `fades`. `clip_envelopes` gets only `shift` and takes the event times as beats. Example: If Live stores these times in seconds like the clip's other times: an unwarped clip in a 120 BPM Set has a volume fade from 0 s to 4 s. It imports as a fade over 4 beats (2 s), so the clip goes quiet twice as early as in Live.

**Fix:** Check a real Set with an unwarped clip that has a drawn envelope; if its times are in seconds, multiply them by `unwarped_beats(cn, tempo)` before adding `shift`.

**Left as it is (2026-12-31):** nothing here can settle it. A real Live Set with one unwarped audio clip and an envelope drawn on it from 0 to 4 seconds would: `Time` values up to 4 are seconds (then multiply by `unwarped_beats` before adding `shift`), up to 8 at 120 BPM are beats. Asked for in docs/TRY-OUTS.md.

### - [ ] 1531. Samples in older Live files may be looked for in the wrong place, with a false 'network path' refusal on Windows (Low)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/library.rs:243`: For the old `RelativePathElement` form, `sample_paths` joins the `Dir` values with '/'. An empty `Dir`, which I believe is how older files write 'one folder up', then gives a path starting with '/' or '//'. Example: An old Set refers to a sample by two empty `Dir` elements, then 'Samples', then 'Kick.wav'. The relative path becomes '//Samples/Kick.wav', which `dir.join` takes as a whole path and `is_network_path` calls a network share. The file two folders up is never tried, and the person is told a network path was refused.

**Fix:** Turn an empty `Dir` into '..', after checking an old .als or .adg file.

**Left as it is (2026-12-31):** nothing here can settle it. A Set or preset saved by Live 9 or 10 whose sample lies outside its own folder would: its `RelativePathElement` lines show whether an empty `Dir` means one folder up. Asked for in docs/TRY-OUTS.md.

### - [ ] 1590. A Live Sampler whose zones are split by its sample selector plays every one of those layers at once on each note (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/als.rs:609`: `sample_zone` reads a part's `KeyRange` and `VelocityRange` but not its `SelectorRange`, and nothing in the import notes says so. Example: A Sampler has 8 round-robin or articulation samples on the same keys, with selector ranges 0-15, 16-31 and so on, and the selector at 0. Live plays one of them. After import, the Multi Sampler starts 8 voices per key: about 8 times as loud, all articulations stacked, and 48 voices used up by 6 notes.

**Fix:** Read the Sampler's selector value and each part's `SelectorRange`, leave out (or note) the parts the selector isn't on. The element names should be checked against a real Set.

### - [ ] 1592. Save Kit loses each pad's level, pan, mute, solo, tuning and choke group, and the pads' own effects, without saying so (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/library.rs:487`: `save_kit` is given only the pads' samples, and a `KitPad` holds just a note and a path, while the Drum Kit keeps the rest in `pad_mix` and `chains`. Example: Someone balances a kit: hats at -9 dB in choke group 1, the snare tuned up 3 semitones, a Saturator on the kick pad. They use Save Kit and see 'Saved kit ...'. Loaded on another track, every pad plays at full level and original pitch, the open hat no longer stops, and the Saturator is gone.

**Fix:** Add these as optional fields to the kit file and read them back in `load_kit`, or at least say on saving that only the samples are kept and point to a device preset, which holds the whole device.

### - [ ] 1594. A Live Simpler in Slice mode comes in as a plain Sampler that plays the whole sample from every key, with nothing said about it (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/als.rs:1188`: The `sampler` branch reads only the sample, its zone and its loop, and no playback mode or slice points are read anywhere in `src/`. Example: A drum break in a Simpler set to Slice is played by a MIDI clip with notes C1, C#1, D1 and so on, one per slice. After opening the .als, each note starts the whole break again, pitched by the key's distance from the root. The 'Opened ...' line reports nothing left out.

**Fix:** At least add a note in `skipped_devices` when the device is in Slice mode, and ideally build a Multi Sampler with one zone per slice. Check the element names against a real Set.

### - [ ] 1595. A back-and-forth sustain loop in a Live Sampler with several samples turns into a plain forward loop without a word (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/als.rs:628`: `sample_zone` treats loop Mode 1 and Mode 2 alike because a `Zone` only has `looped`, while the one-sample path (`sampler_part`) keeps Mode 2 as its own loop mode. Example: A multi-sampled string patch uses back-and-forth loops because its loop points don't match end to start. After import, every held note jumps from loop end to loop start, clicking or pulsing on each pass, and the import notes don't mention it.

**Fix:** Add a note to `skipped_devices` when a zone's loop is Mode 2 on a `multi_sampler`, or give zones a back-and-forth loop.

### - [ ] 1596. A Live Drum Rack's macros are lost without being named, along with their mappings and automation (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/als.rs:1119`: `DrumGroupDevice` goes through the `drum_kit` branch, which never reads `MacroControls`, never calls `macro_maps_of` or `far_macros`, and adds no auto-map entries for them. Only the three rack types in `RACKS` do that. Example: A Drum Rack has Macro 1 mapped to a filter's cutoff on the snare pad, and the arrangement automates Macro 1 for a sweep. After import the filter stays still through the whole song, and 'Opened ...' lists nothing left out.

**Fix:** When a drum rack has mapped macros, add a note to `skipped_devices`, as #1529 does for macros 9 and up.

### - [ ] 1597. SFZ regions with a `volume` above 6 dB play too quietly (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/sfz.rs:332`: `parse` clamps `volume` to at most 6 dB, the first SFZ version's limit, though newer players accept much more and a `Zone` can hold up to 24 dB. #1532 widened `tune` and `transpose` for the same reason. Example: An instrument has quietly recorded soft layers with `volume=14` and loud layers with `volume=0`. The soft layers load at +6 dB, 8 dB below what the file asks for, so the level drops sharply where the velocity layers change.

**Fix:** Clamp to -144..24 here, matching `Song::fix`.

### - [ ] 1598. On Linux, new MIDI tracks made from a saved default track can stay silent on the external synth they are routed to (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/prefs.rs:506`: `Prefs::opened` takes the system's port numbers off the six port lists (#1522), and `Song::opened` does it for a Set's tracks. The track kept as JSON in `default_midi_track` is missed, and `insert_track_as` copies its `output` as it is. Example: Before #1522, someone saved a MIDI track going to 'Synth:Synth MIDI 1 24:0' as the default MIDI track. The engine now lists that port as 'Synth:Synth MIDI 1' and compares names exactly. Every new MIDI track is given the old name, matches no port and sends nothing, until the Set is saved and opened again.

**Fix:** Put its `output` through `midi_in::port_name` too, in `opened` or where `insert_track_as` copies it.

### - [ ] 1599. Convert Melody or Harmony can write wrong pitches for a Repitch clip when the song's tempo changes along the Arrangement (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/convert.rs:252`: The tempo is looked up at `s + a`, where `a` counts from `region.from`. For a looping clip that starts part way into its loop, playing begins `region.play_at` beats after `region.from`, so the lookup is that far off. Example: A looping 8-beat Repitch clip is placed at beat 16 with its start 4 beats into the loop, for 16 beats, and the tempo jumps from 100 to 150 BPM at beat 20. The audio at clip beat 4 is heard at beat 16 at 100 BPM, but the code asks for the tempo at beat 20 and gets 150. The first notes come out 7 semitones too high.

**Fix:** Look up the tempo at the Arrangement beat where that part is first heard, `s + (a - region.play_at).max(0.0)`, as `as_heard` does with `begins`.

### - [ ] 1600. Saving a device preset or an extracted groove fails when the device or clip has a very long name (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/library.rs:544`: `free_path` strips forbidden characters but never limits the length, while names may be 256 characters and a file name holds 255. #1543 fixed this for recordings through `safe_file_name`. `sample_dir` in `src/sf2.rs:34` has the same gap: it adds 17 characters to the font's file name for a folder. Example: An imported clip has a 256-character name, or about 90 Japanese characters on Linux. Extract Groove ends with 'Couldn't save the groove: could not replace ...' and no groove is made or added to the Groove Pool. A SoundFont whose file name is 245 characters long can't be loaded at all, because its sample folder can't be created.

**Fix:** Cut the base at a character boundary (120 bytes, as `safe_file_name` does) in both places. Windows' reserved names such as `CON` and `AUX` could be handled there too.

### - [ ] 1659. Table headings in the PDF manual wrap onto a second line although the page has room (Low)

- **Status:** Open
- **Found:** 2026-12-31 20:56 UTC, commit `5d937348` (Cycle 19 medium review)

`src/manual_pdf.rs:421`: `table` measures every cell in the regular font, but draws the first row in the wider SemiBold, so a column whose heading is its longest text comes out about 1 to 2 points too narrow. Example: The Measured Performance chapter (docs/performance.md): "Times realtime" is 60.7 points wide in SemiBold but its column leaves 59.0, so it breaks into two lines. "ms per second of audio", "Speed-up vs before" and "Share of a core" in Device Costs do the same (worked out from the fonts' own widths).

**Fix:** Measure row 0 with `BOLD`, the font it is drawn in.

### - [ ] 1694. On Linux, a relative `XDG_DATA_HOME` or an empty `HOME` makes AbleCraft write its file-type files into whatever folder it was started from (Low)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/desktop.rs:198`: `register_in_background` only checks that `XDG_DATA_HOME` isn't empty and doesn't check `HOME` at all. `prefs::app_dir_by` already passes over relative XDG folders and empty variables (#1243). Example: AbleCraft is started from ~/Music with `XDG_DATA_HOME=share` set. It creates ~/Music/share/mime, share/applications and share/icons there. The desktop never sees them, so .ablecraft files stay unassociated, and another copy is left in each folder it is started from.

**Fix:** Use `prefs::env_dir` for both and require `is_absolute()`.

### - [ ] 1715. Save a Copy says it worked although the copy names recordings that have no file (Low)

- **Status:** Open
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)

`src/app.rs:5416`: `save_copy` neither tries to write the waiting takes nor mentions them, as `save_to` does. Example: A take could not be written to the recordings folder. Choose Save a Copy. The status reads "Saved a copy", and opening that copy later shows the recording as a missing file.

**Fix:** Call `write_unsaved_takes` first and report what still has no file.

### - [ ] 1716. Export settings chosen for a stems export can be forgotten at the next start (Low)

- **Status:** Open
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)

`src/app.rs:5626`: The stems path returns before the sample rate, bit depth, normalize and FLAC choices are stored and `prefs.save()` runs; only the mix path at 5631 does that. Example: Open Export, pick 96 kHz, 24 bit and FLAC, turn stems on and export. Restart the app and open Export again: the earlier settings are back. After a plain mix export they are kept.

**Fix:** Store and save them before the two paths split.
