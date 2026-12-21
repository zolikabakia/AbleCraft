# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(82).md`](../ISSUES(82).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [ ] 751. Duplicate Loop on a clip that doesn't loop, with its End marker before its length, plays the never-heard part between the halves (#663's fix brought it) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#663's fix brought it), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/model.rs:2042`: The span copied is the whole length and the End marker moves by it, so the part between the old End and the length now plays between the two halves (the End-marker move came with #663's fix, commit `dcece105`). Example: a non-looping 8-beat clip with End at 4; after Duplicate Loop, length 16 and End 12: playback runs 0-4, the never-heard 4-8, then the copy of 0-4, instead of 0-4 twice.

**Fix:** For a clip that doesn't loop, use start to End as the span: copy only the notes inside it, place them right after the End marker, and move the End marker by that span; a test.

### - [ ] 752. Consolidating warped audio under a tempo lane can freeze the window: each warp pin measures from the range start (#718's fix brought it) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#718's fix brought it), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/editops.rs:793`: Each pin calls `secs_between(&self.song, at, at + b)` from the range start (added with #718's fix, commit `bbbea975`), which steps 1/16 beat at a time and looks up the lane each step; with up to 4096 pins that is quadratic, on the UI thread. Example: a 2000-beat warped range under a tempo lane: about 2000 pins x up to 32,000 steps x a linear `tempo_at`: Ctrl+J hangs the window for seconds or more.

**Fix:** Build the pins in one running pass (add seconds from the previous pin to the next) or measure only between neighbouring pins; a test that counts the lane lookups.
- **Re-checked:** 2026-12-21 04:35 UTC, cycle 3 review: found again, still present (`src/editops.rs:850`: `secs_between` from the range start for every pin; a 4,096-beat range is about 134 M `tempo_at` calls on the interface thread). Still held back.

### - [x] 777. Consolidating audio that starts right on a tempo step renders the whole range at the tempo from before the step (#719's fix doesn't cover it) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:35 UTC, commit `b485b7b8` (Cycle 3 medium review, part 5)
- **Fixed:** 2026-12-21 05:29 UTC, render_audio_range starts the moved tempo lane at value_after(at), the value from the range's start on, so a step sitting right on it counts (as piece_of does since #719)
- **To verify:** editops::tests::consolidate_on_a_tempo_step_renders_at_the_tempo_after_it (consolidates 64..72 through render_audio_range with a two-point step at 64: fails without the fix, the last second silent)

`src/editops.rs:807`: `render_audio_range` takes the lane's starting value with `l.value_at(at)`, which gives the value before a step sitting on `at`, then drops the points at `at`. A tempo lane at 120 BPM up to beat 64 with a step to 60 made of two points at 64.0: Consolidate 64..72 renders at 120 (about 4 s), while `secs` comes from the real song (8 s), so the new clip plays at the wrong speed followed by 4 s of silence. `consolidate_follows_the_tempo_lane` puts its step at 64.001 and misses this.

**Fix:** Use `l.value_after(at)`, as `piece_of` already does for #719. Test: consolidate starting exactly on a two-point tempo step renders at the tempo after it.

### - [ ] 778. Consolidating a long dense looping clip still drops whole notes for the full length: the first notes use up the note limit (#750 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-21 04:35 UTC, commit `b485b7b8` (Cycle 3 medium review, part 5)

`src/editops.rs:101`: `arr_clip_notes` loops over notes on the outside and their passes on the inside with one shared `passes` counter capped at `MAX_GEN_NOTES` (100,000); #750's fix (`first_heard_pass`) skips unheard passes but keeps that order. A 1-beat loop of 64 sixteenths placed for 2,000 beats needs 128,000 notes: the first ~50 notes get all 2,000 passes and the last ~14 get none, so those hits are missing all the way through, with no message.
- **Held back:** 2026-12-21 UTC. It came back after a fix (#750 again: the same notes lost on Consolidate), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

**Fix:** Loop over passes on the outside and notes on the inside, or cap by time, so the limit cuts off the end of the range and not some pitches. Test: a loop needing more than the cap keeps every pitch up to where the cap ends it.

### - [x] 779. Separate Stems puts the person's default audio track's effects, level and routing on every stem, so the stems no longer add up to the original (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:35 UTC, commit `b485b7b8` (Cycle 3 medium review, part 5)
- **Fixed:** 2026-12-21 05:36 UTC, Separate Stems makes each stem's track with insert_plain_track: placed and grouped as before but without the saved default audio track's devices, level, pan and routing, so the stems add up to the original. Slice to New MIDI Track is left as it is: keeping the default MIDI track's effects after the kit was #265's verified fix (slicing_puts_one_instrument_on_a_default_track), so changing it is the person's call
- **To verify:** app::app_tests::stems_ignore_the_default_audio_track (runs separate_stems with a default audio track holding a reverb at -6 dB: fails without the fix, each stem track gets the reverb)

`src/editops.rs:673`: Each stem track is made by `insert_track`, which applies the saved default audio track: devices, volume, pan and routing. With a default holding a reverb at -6 dB, the four stems each get the reverb and -6 dB while the original is switched off, so the result is quieter and reverberant instead of identical. Slice to New MIDI Track (line 585) likewise keeps the default MIDI track's non-instrument devices after the kit.

**Fix:** Make these tracks with a plain `song.add_track`, or clear the devices, mixer and routing after `insert_track`. Test: with a default audio track saved, the stems' tracks have no devices and unity level.

### - [x] 780. Insert MIDI Clip (Ctrl+Shift+M) still puts a clip on a frozen MIDI track and cuts a hole in its render (#669's fix doesn't cover it) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:35 UTC, commit `b485b7b8` (Cycle 3 medium review, part 5)
- **Fixed:** 2026-12-21 05:50 UTC, Insert MIDI Clip refuses a frozen track (the selected track in the Arrangement, the selected empty slot's or the selected track in the Session View) and says to unfreeze it first. Note: Freeze itself turns the track into an audio track, which Insert MIDI Clip already refused; the hole happened on a frozen track still marked MIDI (a Set file's)
- **To verify:** actions::frozen_insert_tests::insert_midi_clip_leaves_a_frozen_track_alone (runs insert_empty_midi_clip on a track frozen through freeze_track and on a frozen MIDI-kind track, in both views: fails without the fix, the render cut into three pieces)

`src/actions.rs:180`: Neither `insert_empty_midi_clip` nor `arr_new_midi_clip`/`new_midi_clip` checks `frozen`; in the Arrangement `replace_range` also cuts the frozen render out of that bar. Freeze a MIDI track, select it, press Ctrl+Shift+M: a silent hole and an empty clip; Unfreeze brings back the old clips and the new one is lost. The Session View path puts it in a slot of the frozen track with the same loss.

**Fix:** Skip tracks with `frozen.is_some()` (and say why) in the Arrangement, selected-slot and first-empty-slot paths. Test: Insert MIDI Clip on a frozen track adds nothing and leaves the render whole.

### - [x] 781. Separate Stems (and Slice to New MIDI Track) on a frozen track's clip switches off the render, and Unfreeze then doubles the part (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:35 UTC, commit `b485b7b8` (Cycle 3 medium review, part 5)
- **Fixed:** 2026-12-21 05:41 UTC, Separate Stems and Slice to New MIDI Track refuse a clip on a frozen track and say to unfreeze it first, so the render is never switched off and Unfreeze can't double the part
- **To verify:** app::app_tests::stems_and_slices_leave_a_frozen_track_alone (runs separate_stems and slice_to_new_midi_track on a frozen track's clip: fails without the fix, four stem tracks made and the render switched off)

`src/editops.rs:707`: Consolidate, Copy to Arrangement and drops all leave frozen tracks alone (#669), but `separate_stems` and `slice_to_new_midi_track` don't check. Freeze an audio track, Separate Stems on its clip: four stem tracks are added and the frozen clip is switched off; Unfreeze brings the original back on, so the original and the four stems play together.

**Fix:** Refuse (or unfreeze first) when the selected clip's track has `frozen.is_some()`, in `separate_stems` and `slice_to_new_midi_track`. Test: Separate Stems on a frozen track's clip changes nothing.
