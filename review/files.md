# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(151).md`](../ISSUES(151).md).

### - [x] 1208. Extract Groove misses a hit exactly at the start of the clip (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 16:37 UTC, commit `6a67209f` (Validation of cycle 14)
- **Fixed:** 2026-12-30 21:40 UTC. The first peak is compared with the silence before the clip, so a hit right at its start counts.
- **To verify:** `library::...::a_hit_at_the_clips_start_counts` (a clip from beat 0 and from inside the loop; a quiet start is no hit).

`src/library.rs:723`: Extract Groove misses a hit that begins exactly where the clip starts: `notes_from_audio` compares from the second peak on, so step 0 gets no timing or loudness. Older than #1099's fix. Example: Shown with a temporary test: a 120 BPM loop with hits on beats 0, 1, 2 and 3 gives hits at 0.99, 1.99 and 3.00 only; from beat 1 on, the hit on beat 1 is missing.

**Fix:** Compare the first peak with silence (or with the peaks before `first`).

### - [x] 1210. A rack preset saved between the first #1090 fix and 2ba86ae7 still loads with its old Set's sidechain and modulator ids (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 17:36 UTC, commit `2ba86ae7` (Validation of cycle 14)
- **Fixed:** 2026-12-30 20:13 UTC. `load_device_preset` drops what ties a preset's devices to their old Set (`leave_set`) on loading too, so presets saved before #1090's last fix, which only looked at saving, come in without it.
- **To verify:** `library::tests::an_older_preset_leaves_its_old_set_behind`

`src/library.rs:630`: A version 2 preset saved before 2ba86ae7 still loads with the sidechains and modulator targets of its old Set in its rack chains: they are cleared only on saving (`leave_set` in `save_device_preset_in`). Seen in a temporary test. Example: A rack with a sidechained compressor was saved as a preset with the build of earlier on 2026-12-30. Loaded into another Set, the compressor still has the old track id 7000 and listens to whatever track has that id there; an LFO in it likewise keeps its old target.

**Fix:** Call `leave_set` on the device in `load_device_preset` too, after the patches are put back.

### - [x] 1234. A drum pad in a Live Set that plays a synth, or a sampler inside an Instrument Rack, loses devices without a word (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:13 UTC. What a drum pad can't keep (a synth, a MIDI effect, a rack's other chains) is named in the import's list with its pad; the effects beside a sampler inside an instrument rack stay on the pad.
- **To verify:** `als::tests::what_a_drum_pad_drops_is_named`

`src/als.rs:925`: In the `drum_kit` branch, `holder.devices.retain(...)` drops every instrument, including any rack with an instrument in it, and nothing goes into `notes.skipped_devices`. Example: A Live drum rack has a pad with Operator on it, and another pad with an Instrument Rack holding Simpler, EQ Eight and Saturator. The Operator pad opens empty and silent. The other pad plays its raw sample without the EQ and Saturator. The opening message lists nothing as skipped, though the module promises that devices without a counterpart are listed.

**Fix:** Name what is dropped in `skipped_devices`, and keep the audio effects that sit beside the sampler inside such a rack.

### - [x] 1235. An unwarped audio clip that is transposed or detuned in a Live Set opens with the wrong start and length (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:40 UTC. An unwarped clip's times in the file are turned into beats at the Set's tempo and at the clip's own speed (Transpose and Detune), its fades' too.
- **To verify:** `als::...::an_unwarped_transposed_clip_plays_its_own_part` (a Live Set opened, its clip launched and heard: an octave up and down, a quarter tone, none).

`src/als.rs:1129`: `read_clip` turns the file's seconds into beats at the Set's tempo only, but the engine plays an unwarped clip faster or slower by its pitch (`warped_sample`: `out_secs * pitch`), so the same beat is another place in the audio. Example: At 120 BPM, an unwarped, unlooped clip with LoopStart 10 s, LoopEnd 14 s and PitchCoarse 12 is read as start marker 20 beats and length 28 beats. The engine plays beat 20 at 20 * 0.5 s * 2 = 20 s into the file, not 10 s, so other audio is heard. In a Session slot it also lasts twice as long as in Live.

**Fix:** For unwarped clips, also divide the clip's times by the speed from `PitchCoarse` and `PitchFine`.

### - [x] 1236. SFZ regions meant only for legato playing sound on every note, on top of the normal ones (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:48 UTC. `trigger=legato` regions are left out, as release triggers are.
- **To verify:** `sfz::tests::legato_transitions_are_left_out`.

`src/sfz.rs:258`: `parse` leaves out `trigger=release` and `release_key`, but not `trigger=legato`, which a plain key press doesn't play. Example: An SFZ has `<group> trigger=first` sustain regions and `<group> trigger=legato` transition regions over the same keys. Both groups become zones, and the Multi Sampler starts a voice for every matching zone. A single key press then plays the attack sample and the legato transition together.

**Fix:** Treat `legato` as another region to leave out, as #503 does for release triggers.

### - [x] 1237. An SFZ zone whose sample isn't found is dropped for good (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:13 UTC. A zone whose sample isn't found is kept, with its keys, levels and the sample's path; Locate Missing Samples fills it in. One on another computer that may not be opened is still left out, and an SFZ with none of its samples is still refused.
- **To verify:** `sfz::tests::a_zone_with_a_missing_sample_can_be_found_again`, `sfz::tests::an_instrument_becomes_one_multi_sampler`

`src/sfz.rs:591`: `load` does `continue` when the data is missing, so the zone's path, keys and velocities never reach the device, and Locate Missing Samples has nothing to find. Kits and drum racks keep the path since #654 and #1091. Example: A piano SFZ is loaded while part of its Samples folder hasn't been copied yet, and the message says 12 samples weren't found. The person copies them and runs Locate Missing Samples. It has no record of them, so those keys stay silent, and the saved Set has lost the zones. The instrument has to be loaded again and its edits redone.

**Fix:** Push the zone with `AudioRef { path, data: None }` and still name the sample as missing.

### - [x] 1238. An older device preset (version 1) whose sample can't be opened loses the sample's path (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:13 UTC. A version 1 preset whose sample can't be opened keeps the sample's path (no sound), so Locate Missing Samples finds it.
- **To verify:** `library::tests::an_older_presets_missing_sample_can_be_found_again`

`src/library.rs:678`: In `device_of_preset` the error arm only records the name and leaves `d.sample` as None. Example: A Sampler preset saved before version 2 is loaded while its sample drive is unplugged. The device comes in empty. After the drive is back, Locate Missing Samples doesn't find it, and saving the Set stores a Sampler with no sample.

**Fix:** Keep `AudioRef { path, data: None }` there, as the version 2 path and the kits do.

### - [x] 1239. SFZ files that write `loopmode` instead of `loop_mode` don't loop as asked (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:48 UTC. `loopmode` is read as `loop_mode` everywhere; so are `loopstart` and `loopend`, and of the two ways of writing one the setting nearest the region wins (a `<global> loop_start` beat a region's `loopstart`).
- **To verify:** `sfz::tests::a_wavs_own_loop_is_played`.

`src/sfz.rs:303`: `parse` accepts the aliases `loopstart` and `loopend` but reads only `loop_mode` for the mode (lines 303, 305 and 321). Example: `<region> sample=pad.wav loopmode=loop_continuous loopstart=1000 loopend=40000` loads as a zone that doesn't loop, so a held note stops at the sample's end. With `loopmode=one_shot`, drum hits are cut at note-off again (#715's symptom). With `loopmode=no_loop`, a loop stored in the WAV is played anyway.

**Fix:** Look up `loop_mode`, then `loopmode`, in all three places.

### - [x] 1240. SFZ instruments that shift their keys with `note_offset` or `octave_offset` in `<control>` load on the wrong keys (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:48 UTC. `note_offset` and `octave_offset` move every key the instrument names: lokey, hikey, key, pitch_keycenter and the keyswitches; a region moved off the keyboard is left out.
- **To verify:** `sfz::tests::an_instruments_key_offsets_move_all_its_keys`.

`src/sfz.rs:295`: `parse` reads only `default_path`, `sw_default` and the `set_cc` settings from the control header. Example: A file starts with `<control> octave_offset=1` and has `<region> sample=c4.wav key=48`. The sample should answer at key 60, but it is placed on key 48. The whole instrument plays an octave away from where it was mapped.

**Fix:** Add `note_offset + 12 * octave_offset` to every key it reads (`key`, `lokey`, `hikey`, `pitch_keycenter`, `sw_*`).

### - [x] 1241. SFZ regions with `pitch_keycenter=sample` or `pitch_keytrack=0` play at the wrong pitch (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:48 UTC. `pitch_keycenter=sample` takes the root (and its part of a semitone) from the WAV's `smpl` chunk, also in a file with no loop. `pitch_keytrack` is a new setting of a Multi Sampler zone (`Zone::track`, 100 cents a key in every Set saved before).
- **To verify:** `sfz::tests::a_samples_own_root_and_the_key_tracking_are_heard` measures the pitch through the engine.

`src/sfz.rs:301`: `note_value("sample")` is None, so the root falls back to 60, and `pitch_keytrack` is never read. Example: A region with `sample=a2.wav lokey=43 hikey=47 pitch_keycenter=sample`, whose WAV gives unity note 45, is loaded with root 60, so every key plays about 15 semitones low. A noise layer with `lokey=0 hikey=127 pitch_keytrack=0`, meant to sound the same on every key, is pitched up and down the keyboard.

**Fix:** Take the root from the WAV's `smpl` chunk (`wav_loop` already reads that chunk) for `sample`. For `pitch_keytrack=0`, make one zone per key with its own root, or add key tracking to the zone, or at least say it isn't supported.

### - [x] 1242. Dropping in a rack or device preset (.adg/.adv) with missing samples says nothing about them (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:13 UTC. The notice after a rack preset is dropped in also names the samples that couldn't be opened, and points to Locate Missing Samples.
- **To verify:** `app::picked_things_tests::a_dropped_rack_preset_names_its_missing_samples`

`src/app.rs:3699`: The caller of `als::load_preset_device` reports only `notes.skipped_devices` and ignores `notes.missing_samples`. The kit path just below does report them. Example: An Instrument Rack preset whose Simpler sample is on another drive is dragged onto a MIDI track. The rack appears and is silent, with no message that a sample is missing or that Locate Missing Samples could find it.

**Fix:** Name the missing samples in the same notice, as `kit_missing_text` does.

### - [x] 1243. On Linux and macOS, an empty `XDG_CONFIG_HOME` makes AbleCraft keep its settings, autosaves and libraries in whatever folder it was started from (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:13 UTC. One helper (`prefs::env_dir`) reads every folder variable, and one set to nothing counts as not set, for the settings folder, the single-instance lock and the Linux menu entry.
- **To verify:** `prefs::tests::an_empty_variable_names_no_folder`

`src/prefs.rs:354`: `app_dir` takes the empty value as a path, so the result is the relative path `AbleCraft`. An empty `ABLECRAFT_HOME` does the same. Example: A shell profile or launcher exports `XDG_CONFIG_HOME=` with no value, which the XDG standard says to treat as unset. Started from ~/Music, AbleCraft writes ~/Music/AbleCraft with a fresh config. Started from another folder, it seems to have lost its settings, User Library and crash-recovery copies. The single-instance socket moves too, so a second launch opens a second window.

**Fix:** Ignore empty values with `.filter(|v| !v.is_empty())`, as `desktop.rs` does for `XDG_DATA_HOME`.

### - [x] 1244. Extract Groove counts notes that are switched off (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:40 UTC. Extract Groove and the browser's Key tag leave out notes that are switched off.
- **To verify:** `app::app_tests::a_groove_is_taken_from_the_notes_that_sound` (and a clip with every note off), `library::...::a_clip_in_a_minor_reads_as_a_minor`.

`src/library.rs:714`: `groove_from_notes` averages every note's timing and loudness, and `extract_groove` hands it the clip's notes unfiltered, though the engine doesn't play notes with `off` set. `key_of_notes` (line 1215) counts them for the browser's Key tag too. Example: A person switches off a few badly timed notes with the 0 key and then extracts the clip's groove. A silent note 0.1 beats late on a step whose audible note is on time gives that step a 0.05 beat delay. Clips the groove is applied to then swing in a way the source clip never sounded. A clip with every note switched off still gives a groove instead of the "no notes" message.

**Fix:** Skip notes with `off` in both.

### - [x] 1245. Convert Drums to MIDI can put a drum note at the start of a clip where nothing is hit (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:40 UTC. The first frame of the part counts as a hit only when it is a fair share of the loudest one, or dies away as a hit does.
- **To verify:** `convert::...::a_drum_loops_quiet_start_is_no_hit` (Convert Drums on room noise, a ringing tail, a soft hi-hat and a hit).

`src/convert.rs:32`: `drum_hits` takes its hits from `onset_frames`, whose list always begins with the start frame (right for slicing), and keeps that one if the first 50 ms peak at only 0.01 (-40 dB). Example: A recorded loop begins with a beat of room noise or a ringing cymbal tail peaking at 0.02, and its first real hit is on beat 2. The new MIDI track gets an extra snare or hi-hat note at beat 0 with velocity 42.

**Fix:** Keep the first frame only when the sound really rises there, for example when its level is a fair share of the clip's loudest hit.
