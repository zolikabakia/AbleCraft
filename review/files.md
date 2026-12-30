# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(190).md`](../ISSUES(190).md).

### - [x] 1087. An SFZ instrument that defines the same #define name again plays every part with the first value (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. Defines are taken and put in line by line in file order (`Defines`), so a name defined again changes from there on, in the text and in include names.
- **To verify:** `sfz::tests::a_name_defined_again_changes_from_there_on`

`src/sfz.rs:185`: `parse` collects all defines first and then replaces each name through the whole text, so the first definition wins everywhere; `with_includes` (line 377) does the same for include names. Example: A drum SFZ has `#define $KEY 36`, `#include "kick.sfz"`, `#define $KEY 38`, `#include "snare.sfz"`, each file using `key=$KEY`. Both regions load on key 36: kick and snare sound together there and key 38 is silent.

**Fix:** Apply defines in file order, each redefinition taking effect from its own line on, and in both functions.

### - [x] 1088. SFZ instruments with keyswitches or controller-switched layers play all their articulations at once (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. Regions asleep at rest are left out: a `sw_last` other than the instrument's default switch, `sw_down`, and controller ranges without the controller's resting value.
- **To verify:** `sfz::tests::one_articulation_plays_at_a_time`

`src/sfz.rs:215`: The filter in `parse` leaves out release triggers, later round-robins and random layers, but never looks at `sw_last`/`sw_down`/`sw_default` or `loccN`/`hiccN`. Example: A violin SFZ has groups `sw_last=24` (sustain), `sw_last=25` (staccato) and `sw_last=26` (pizzicato) over the same keys. Each note plays all three samples stacked. A piano with `hicc64=63` and `locc64=64` groups likewise plays its pedal-up and pedal-down samples together.

**Fix:** Keep only regions whose `sw_last` matches `sw_default` (or the first switch) and whose controller range holds the controller's resting value, and count the rest as skipped.

### - [x] 1089. A region's own `key=` is ignored when its group, master or global sets `lokey`/`hikey` (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. Key range and root are looked up level by level, region first, `key` counting at the level where it stands (`keyed`).
- **To verify:** `sfz::tests::a_regions_own_key_wins_and_end_minus_one_is_silent`

`src/sfz.rs:231`: The lookup takes an inherited `lokey`, `hikey` or `pitch_keycenter` before the region's `key`, although `key` sets all three at its own level. Example: `<global> lokey=0 hikey=127` followed by `<region> sample=kick.wav key=36` and `<region> sample=snare.wav key=38`. Both zones cover keys 0-127, so every key plays kick and snare together.

**Fix:** Resolve level by level, so a `key` nearer the region beats an inherited `lokey`, `hikey` or `pitch_keycenter`; do the same for the `-1` check in `no_key`.

### - [x] 1090. Save Preset on a Multi Sampler, drum kit, rack or hosted plug-in says it saved, but the file lacks what makes the sound (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. A preset file now holds the whole device (zones, pads, chains, macros, plug-in state), and loading brings it back under new ids. Presets saved before still load as they did.
- **To verify:** `library::tests::a_preset_holds_the_whole_device`

`src/library.rs:514`: `save_device_preset` writes only the control values and one sample path; zones, pads, chains, macro maps and plug-in state are left out without a word. Example: The person loads an SFZ piano, adjusts it, clicks the title bar's Save Preset and sees 'Saved preset "Piano"'. Loading that preset later gives a Multi Sampler with no zones, which is silent. A saved rack comes back with no chains.

Also found by the review of part 6a (`src/detail.rs:627`): Save Preset on a rack, drum kit, Multi Sampler, Cycle Blend or mapped modulator reports success but leaves out most of the device. `save_device_preset` (src/library.rs:510) writes only the control values and one sample path, not the chains, macro mappings, pads, zones or modulator targets, and `device_from_item` can only load what is there. Fix: save the whole device in the preset, or refuse such devices and say so. Example: Build an instrument rack with three chains and macros, click Save Preset, then delete it. Loading the preset gives an empty, silent rack with only the macro positions.

**Fix:** Store the whole device in the preset (and restore it when loading), or refuse for these devices with a message.

### - [x] 1091. A `.ackit` kit whose samples are missing or unreadable loads with those pads empty and says nothing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. `load_kit` keeps the pad with its path and hands back the names it couldn't read, which every place that loads a kit says.
- **To verify:** `library::tests::a_kits_missing_sample_keeps_its_pad`

`src/library.rs:103`: `load_kit` drops a pad when `load_audio` fails, while rack presets keep the path and name the sample as missing (#654). Example: A user kit points at `E:/Samples/snare.wav` and the drive is unplugged. The kit loads with an empty snare pad and no message. Saving the Set or the kit then loses the path for good, and Locate Missing Samples can't offer it.

**Fix:** Keep the pad as an `AudioRef` with its path and no data, and report the missing names.

### - [x] 1092. Export Portable Set always ends with 'every sample is in its folder', even when samples were missing or couldn't be copied (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. `collect_all_and_save` returns what it copied, missed and failed on, and the export's notice is worded from that.
- **To verify:** `missing::portable_tests::a_portable_export_says_which_samples_are_not_there`

`src/missing.rs:454`: `collect_all_and_save` returns nothing, skips files that aren't there and counts failed copies, and this notice replaces whatever it reported. Example: The disk fills while samples are copied, or one clip's sample is on an unplugged drive. The export still says every sample is in its folder, and the Set is silent in places on the other computer.

**Fix:** Have `collect_all_and_save` return its copied, missing and failed counts plus the save result, and word the notice from them.

### - [x] 1093. Convert Melody / Harmony to MIDI gives notes at the file's pitch, not the pitch heard, when the audio clip is transposed (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. Convert to MIDI adds the clip's transposition to the notes, so they are at the pitch heard.
- **To verify:** `convert::tests::a_transposed_clip_converts_at_the_pitch_heard`

`src/convert.rs:199`: `convert_to_midi` analyses the raw samples and never uses `src.clip.transpose` or `detune`. Example: A vocal clip on C is transposed +5 to fit a Set in F. Convert Melody makes a MIDI track in C, five semitones below what the clip plays.

**Fix:** Add the clip's transpose and detune (rounded to semitones) to the melody notes and the chord roots.

### - [x] 1094. A melody's repeated notes can overlap each other after Convert Melody (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. A converted note ends where the next one of its pitch starts.
- **To verify:** `convert::tests::a_repeated_note_doesnt_overlap_the_one_before`

`src/convert.rs:98`: Every note ends half a window (32 ms) after its last frame, but the next note may start only 20-30 ms after that frame. Example: A singer repeats A4 with a 20 ms gap, two unvoiced frames that the smoothing doesn't fill. The first A4 ends about 12 ms after the second A4 starts, so its note-off can cut the second note short.

**Fix:** Cap each note's end at the start of the next note.

### - [x] 1095. A Set double-clicked while AbleCraft is closing can be lost (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. From the moment the window closes a hand-over gets no answer, so the new launch opens its Set itself.
- **To verify:** `single::tests::a_closing_copy_takes_no_hand_over`

`src/single.rs:582`: The hand-over thread sends its `ACK` without knowing whether the window still reads the intake, and `on_exit` never tells it to stop, so the new launch exits as handed over. Example: The person closes AbleCraft and double-clicks another Set while `on_exit` is still saving settings, sweeping renders and closing MIDI. The old process acknowledges the path and ends, the new launch has already returned, and nothing opens.

**Fix:** Set a closing flag when the window starts to close and send no `ACK` after that, so the launch opens the Set itself.

### - [x] 1096. A Live Set's arrangement loop shorter than one beat opens as a one-beat loop (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. The imported loop is held at 0.25 beat, the shortest AbleCraft plays.
- **To verify:** `als::tests::bad_numbers_in_a_live_set_are_kept_out` (extended)

`src/als.rs:537`: The import clamps `LoopLength` to at least 1.0 beat, while AbleCraft itself plays loops down to 0.25 beat (`app.rs:5152`). Example: A Live Set loops an eighth note (0.5 beat) with the loop on. After opening it in AbleCraft the loop is a full beat and plays twice as much material.

**Fix:** Clamp to the same 0.25 minimum.

### - [x] 1097. An SFZ region switched off with `end=-1` plays its whole sample (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. A region with `end=-1` is left out.
- **To verify:** `sfz::tests::a_regions_own_key_wins_and_end_minus_one_is_silent`

`src/sfz.rs:254`: The format says a region with `end=-1` doesn't play, but `parse` filters out values that aren't positive and treats them as 'no end given'. Example: An SFZ uses `<region> sample=choke.wav key=42 end=-1` only to choke another group. In AbleCraft key 42 plays `choke.wav` in full on top of the intended sound.

**Fix:** Skip a region whose `end` is -1, as the other unplayed regions are.

### - [x] 1098. A huge file named `.sf2` is read whole into memory before anything checks it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. `read_font` checks the file's header first and reads at most 2 GB.
- **To verify:** `sf2::tests::a_font_is_checked_first_and_its_decay_kept`

`src/sf2.rs:50`: `load` uses `std::fs::read` with no limit, unlike SFZ, kits and presets, which break off early; craft-sf2's own pool limit applies only after the read. This is against the ISSUES file's rule that a file from anywhere must never use up memory. Example: A 40 GB file with an `.sf2` extension in a downloaded pack is dropped on a track. AbleCraft tries to read all of it on the interface thread, freezes, and can be stopped for lack of memory with unsaved work open.

**Fix:** Read it through `read_bytes_limited` with a SoundFont-sized limit.

### - [x] 1099. Extract Groove takes the wrong feel from an audio clip that is warped or doesn't start at the file's beginning (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. Extract Groove takes a warped clip's hits where they play, through its warp markers and only over its played part.
- **To verify:** `library::groove_tests::a_warped_loops_hits_are_taken_where_they_play`

`src/library.rs:645`: `notes_from_audio` turns file seconds into beats with the Set's tempo only; its caller passes `song.tempo` and the length, never the clip's `warp_bpm`, warp markers or start marker. Example: A 96 BPM drum loop is warped into a 120 BPM Set. Its hit on clip beat 1 is 0.625 s into the file and is placed at beat 1.25, so hits land on the wrong 1/16 steps and the saved groove isn't the loop's feel.

**Fix:** Pass the clip and place each hit with `editops::beat_of_secs`, taken from the part that plays, as Convert to MIDI does.

### - [x] 1100. Groove Pool's Global Amount above 100 % does nothing to MIDI clips' timing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. `apply_groove` takes a timing amount up to 1.3, as warped audio clips do.
- **To verify:** `library::groove_tests::a_swung_clip_gives_its_swing_back`

`src/library.rs:672`: `groove_notes` passes a timing amount up to 1.3, but `apply_groove` clamps it to 1.0 again; warped audio clips do get the full 1.3 in `model::grooved`. Example: A MIDI drum clip and a warped audio loop share a groove with Timing at 100 %, and Global Amount is set to 130 %. The audio loop swings 30 % further while the MIDI clip stays at 100 %, so the two drift apart on the swung steps.

**Fix:** Clamp the timing amount to 1.3 in `apply_groove`.

### - [x] 1101. Sampled instruments that should die away while a key is held ring on at full level instead (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. Attack, decay, sustain and release all go to the sampler through one function for both formats (`set_envelope`).
- **To verify:** `sfz::tests::the_envelope_is_taken_over`, `sf2::tests::a_font_is_checked_first_and_its_decay_kept`

`src/sfz.rs:249`: `parse` reads only `ampeg_release` and ignores `ampeg_attack`, `ampeg_decay` and `ampeg_sustain`; `sf2.rs` likewise uses only a region's attack and release although craft-sf2 returns its decay and sustain. The Multi Sampler has all four controls. Example: A SoundFont piano has short looped samples with a 10 s decay to zero sustain. A held chord loops at full level until the keys come up, like an organ. An SFZ pad with `ampeg_attack=2` starts at once instead of fading in.

**Fix:** Carry decay and sustain over in both loaders, and the attack in SFZ, and note it when zones differ.

### - [x] 1102. SFZ instruments that rely on the loop stored in their WAV files don't loop properly (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. The WAV's own `smpl` loop is read and used where the file gives no loop mode, start or end (`wav_loop`).
- **To verify:** `sfz::tests::a_wavs_own_loop_is_played`

`src/sfz.rs:235`: With no `loop_mode`, the format loops a sample that has loop points of its own, but `parse` sets `looped` only from the opcode. With `loop_mode=loop_continuous` and no `loop_start`, the whole file loops, attack included. Example: An organ SFZ lists only `sample=` and `key=`, with sustain loops in the WAV files. A held note stops when its two-second sample runs out. With `loop_mode=loop_continuous` added, the attack is heard again every two seconds.

**Fix:** Read the WAV's `smpl` loop and use it as the default for the mode, start and end.
