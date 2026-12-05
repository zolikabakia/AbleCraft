# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

### - [x] 54. Cut, Delete, Insert and Paste Time leave tempo, Main, return and take lanes behind (High)

- **Status:** Verified
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca` (part 5 of the full `src/` review)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Cut, Delete, Insert and Paste Time move the returns' and the Main track's lanes (tempo too), take lanes with their comped ranges, and time signature changes.
- **Verified:** 2026-12-04 05:42 UTC, by the test `time_edits_move_every_lane`

`src/model.rs:2750` (`delete_time`, `insert_time`, `paste_time`) moves only the regular tracks'
clips and automation, and the locators. The Main track's tempo and volume lanes, the returns'
automation, the time signature changes and the take lanes (their clips and comped ranges) stay
where they were. Delete bars 8–16 of a Set with a tempo ramp at bar 32: the music moves 8 bars
earlier, the ramp does not, and the drop plays at the wrong tempo; a 3/4 change lands in the wrong
bar; take lanes no longer line up, so comping copies the wrong audio.

**Fix:** shift `master.auto`, `returns[*].auto`, `sig_changes` and `takes[*].clips` / `comped` in
all three, the same way as the track lanes.

### - [x] 55. Take lanes and samples inside racks are silent after a Set is reopened (High)

- **Status:** Verified
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `Song::audio_refs_mut` walks take lanes, racks and kit returns at any depth and frozen originals; `reload_audio` and `relink_missing` use it.
- **Verified:** 2026-12-04 05:42 UTC, by the test `reopening_loads_takes_racks_and_frozen_tracks`

`src/model.rs:2569` (`reload_audio`), and `relink_missing` (`:2523`): the audio data is not saved
in the Set (`#[serde(skip)]`) and is loaded again on open, but only for slots, arrangement clips and
top-level devices. Take-lane clips (`t.takes[*].clips`) and devices inside racks
(`d.chains[*].devices`) are skipped. Record three takes, save and reopen: the takes are silent, and
comping puts a clip with no sound into the main lane. A Simpler or drum kit inside an Instrument
Rack is silent too, and File > Relink never finds it. The files are still on disk; only loading
them is missing.

**Fix:** walk the take-lane clips, and the chains recursively, in both functions. Add a test that
saves and reopens a Set with a take and a racked Simpler.

### - [ ] 56. Deleting a return leaves sends, send automation and mappings on the wrong return (Medium)

- **Status:** Fixed in part, see #380
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Re-checked:** 2026-12-03 13:38 UTC, confirmed in part 6a, the returns' own sends included
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `Song::remove_return` removes the send from every track (returns too), drops or shifts Send lanes and mappings; `fix` drops Send lanes past the last return.
- **Reopened:** 2026-12-05 13:01 UTC: the targeted review of the song model found that clip envelopes on a send are not moved when a return is deleted, see #380

`src/model.rs:2444`: sends are tied to returns by position. Deleting return *i* (`src/app.rs:2338`)
removes `sends[i]` from the regular tracks only; the returns' own sends are cut by `Song::fix`'s
`resize`, which drops the last value instead of the deleted one. `AutoTarget::Send(k)` lanes and
`MapTarget::Send(_, k)` mappings are not shifted for k > i, nor removed for k = i. Delete return A of
A, B, C: a lane on Send C now points at a send that no longer exists, a lane on Send B drives what
was C, and return B keeps the wrong send values.

**Fix:** when return *i* is deleted, remove `sends[i]` from the returns too, drop or shift Send
lanes and mappings, and have `fix` remove Send lanes past the last return.

### - [x] 57. Paste Time puts automation on whichever lane is in the same position (Medium)

- **Status:** Verified
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `TimeChunk` keeps each lane's target; Paste Time finds or makes the lane by target.
- **Verified:** 2026-12-04 05:42 UTC, by the test `time_edits_move_every_lane`

`src/model.rs:2815`: automation is matched to lanes by position in `t.auto`, not by what the lane
controls. Copy time on a track with lanes [Volume, Filter Freq], delete the Volume lane, paste: the
volume points go into Filter Freq and push the cutoff near its maximum. A lane missing on the paste
side is dropped without a word.

**Fix:** keep the `AutoTarget` with each lane in `TimeChunk`, and on paste find or create the lane
by target (`ensure_auto`).

### - [x] 58. A Set can hand out duplicate ids, and a 0 time signature or tempo is not repaired (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `Song::fix` raises `next_uid` past every track and device id (racks included) and repairs a tempo that is not finite or out of range and time signatures of 0 or not a power of two.
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). Completed by #228.
- **Reopened:** 2026-12-04 06:00 UTC: the review of the fixes found the fix incomplete, see #228

`src/model.rs:2179` (`Song::fix`) never raises `next_uid` above the ids already in the Set. A
hand-edited Set (or one from another tool) with `next_uid: 2` and tracks 3–6 gives the next
inserted track id 3, the same as an existing one, and selection, groups, automation and modulator
targets then mix the two up. `fix` also leaves `sig_num`/`sig_den` of 0 and a tempo of 0 or NaN, so
`bar_len()` can be 0 and Import MIDI makes 0-length clips (`src/editops.rs:556`).

**Fix:** in `fix`, set `next_uid` to more than the largest track, return, Main and device id
(devices inside racks included), and clamp the time signature and tempo.

### - [ ] 59. Changing a warped clip's BPM leaves its warp markers behind (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)

`src/model.rs:1763` (`set_warp_bpm`) scales the length, loop start and markers, but not the warp
markers or the clip envelopes, though its comment says the markers scale with it. A clip at 120 BPM
with a marker pinning a hit at beat 2, set to 60 BPM: the length doubles, the marker stays at beat 2,
so the hit plays in the wrong place and the loop drifts.

**Fix:** multiply each warp marker's beat (and the envelope points) by the same factor.

### - [ ] 60. The tempo follower does heavy work on the audio thread once a second (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`

`src/follow.rs:82`: `TempoFollower::estimate` runs inside `feed` from `render_chunk`
(`src/engine.rs:2527`) once a second, allocates two `Vec`s and computes a whole autocorrelation in
one block (at 192 kHz about 3 million multiply-adds); `TempoFollower::new` allocates its ring on
that thread too. A dropout once a second on a small buffer. Separately, `lag_lo - 1` underflows when
`lag_lo` is 0 (a sample rate below about 853 Hz).

**Fix:** keep the buffers allocated up front, spread the correlation over several blocks or move it
to a worker thread, and use `lag_lo.max(1)`.

### - [x] 61. Insert MIDI Clip crashes when the Set has no tracks (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `get` instead of indexing.

`src/actions.rs:189` (`insert_empty_midi_clip`) uses `self.song.tracks[t]`, and `:183` `x.slots[s]`,
directly, while the lines around them use `.get()`. In a Set or template with no tracks, the
Insert MIDI Clip shortcut in Session View panics ("index out of bounds: the len is 0").

**Fix:** `self.song.tracks.get(t)` and `x.slots.get(s)`.

### - [ ] 62. Consolidate keeps notes that are never heard (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)

`src/editops.rs:27` (`arr_clip_notes`) reads a non-looping clip up to `c.length` instead of its End
marker (`clip_end(c)`), and does not cut notes at the loop end, so the consolidated clip has notes
playback never reaches (End at 4, notes at 5–7: they come back) and notes that overlap the next pass.
A huge length from a file makes the loop at `:32` produce a huge number of notes.

**Fix:** use `clip_end(c)` for the first pass, cut note lengths at the loop end, and cap the length.

### - [ ] 63. Grouping tracks from different groups splits another group (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)

`src/model.rs:2245`: when the picked tracks have different parents, the new group gets no parent but
is inserted where the first pick was. With G = [A, B, C] and D ungrouped, grouping B and D gives
[G, A, New(B, D), C]: C is still in G but sits after a top-level group, so folding G and later moves
(`set_group`, `:2296`) put tracks in the wrong places.

**Fix:** when the parents differ, insert after the last track of the first pick's outermost group,
or use the common parent.

### - [x] 64. A pasted or duplicated track's automation and modulators still point at the original's devices (Medium)

- **Status:** Verified
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca` (in `src/app.rs`, seen in passing during part 5)
- **Re-checked:** 2026-12-03 13:38 UTC, confirmed in part 6a, and in six places, not one
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `Song::renew_device_ids` renews every device id at any depth and retargets modulators; `remap_lanes` follows for lanes. Used by Paste Track, Duplicate Track, Duplicate Return, Paste Device, template tracks and default tracks.
- **Verified:** 2026-12-04 07:33 UTC, by the test `a_copy_points_at_its_own_devices`

Pasting a track gives its top-level devices new ids, but its device automation lanes
(`AutoTarget::Device`), `mod_target` and `mod_more` keep the old ids, so they control the original
track's devices (or nothing), and devices inside racks keep their old ids, so two devices in the
Set share one. Duplicate Track A, change the copy's Reverb lane: A's Reverb moves, and the copy's
LFO still drives A's filter. The same gap is in: Paste Track (`src/app.rs:4116`), Duplicate Track
(`:2359`), Duplicate Return (`src/session.rs:1881`), a new track from a saved default track
(`src/app.rs:2297`, rack ids), Paste Device (`:4142`, modulator targets) and adding a track from a
template (`:3005`, rack ids).

**Fix:** one helper that gives every device a new id, recursing into chains, and rewrites lanes,
`mod_target` and `mod_more` through the old-to-new map; use it on all six paths.

### - [x] 146. A frozen track saved, reopened and unfrozen comes back silent (High)

- **Status:** Verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 5)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Fixed with #55: the frozen original's samples are loaded too.
- **Verified:** 2026-12-04 05:42 UTC, by the test `reopening_loads_takes_racks_and_frozen_tracks`

`src/model.rs:2579`: as #55, `reload_audio` and `relink_missing` never look inside `Track::frozen`
(the original track kept for Unfreeze), and audio is not saved in the Set, so after a reopen
Unfreeze (`src/app.rs:4771`) brings back clips and samplers with no sound. The files are still on
disk.

**Fix:** walk `t.frozen` (slots, arrangement, devices) in both functions, or reload audio in
`unfreeze_track`. Fix with #55.

### - [ ] 147. Inserting a track can move another track's routing onto the new track (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)

`src/model.rs:3836`: routing is stored as a name tag such as "3-Audio", and `add_track` (`:2495`)
renames the numbered tracks after the insert point, giving the new track the old number. A track
resampling "3-Audio" then records the new empty track. Return tags use the letter, so deleting
Return A breaks a "B-Delay" input.

**Fix:** store routing by track and return id, or rewrite every input and output tag when tracks
are renamed, inserted or deleted.

### - [x] 148. Save as Default Set drops hosted plug-ins' settings (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Save as Default Set writes `set_json`, with hosted plug-ins' state.

`src/actions.rs:278` writes `serde_json::to_string(&self.song)` directly instead of `set_json_of`
(`src/app.rs:3687`), which first asks each running plug-in for its state. File > New then opens
those plug-ins at their initial patch.

**Fix:** use `self.set_json()` (or `write_set`), as `save_template` does.

### - [ ] 149. In the small demo Set, editing a duplicated clip jumps to its twin (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/model.rs:3564` (`demo_song`) puts the same clip in several places and never calls `fix()`, and
`replace_song` doesn't either, so the copies share one id until the first edit; then the selection
follows the id to the other copy and the next note edit changes it (as #69).

**Fix:** call `s.fix()` at the end of `demo_song`, and make clip ids unique in `replace_song`.

### - [x] 150. Dragging an MPE point crashes on a Set with points out of order (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `Expr::tidy` puts points in order, within 0..1 and finite; `set` uses `max`/`min`.

`src/model.rs:297` (`Expr::set`) calls `t.clamp(lo, hi)` with the neighbours' positions, which
panics when they are out of order, and loading only runs `Expr::tidy`, which fixes counts, not
order. A Set with such a lane opens fine and crashes on the first drag.

**Fix:** sort and clamp each lane's points in `tidy`, and use `t.max(lo).min(hi.max(lo))` in `set`.

### - [x] 151. A small hostile MIDI file can hang Import MIDI File (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Import MIDI File refuses files with more than 64 parts, and says so.

`src/editops.rs:552`: nothing limits the parts `midifile::parse` returns (every track chunk × 16
channels), and each becomes a track through `insert_track`, which renames every later track and
runs `Song::fix`: work that grows with the square of the count. 50,000 one-note tracks in 1 MB
freezes the window for good.

**Fix:** refuse files with more than a fixed number of parts (say 64), and say so.

### - [x] 152. Devices two racks deep in an older Set can crash the device panel (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `Song::fix` walks racks and kit returns at any depth, on every track including Main.

`src/model.rs:2431`: `Song::fix` fills in missing controls (`fill_params`, whose comment says a
short list crashed the panel) and runs `migrate_kit_pads` only on top-level devices and one chain
level down, not on racks inside racks or a drum kit's return chains, and never on the Main track.

**Fix:** walk `chains` and `kit_returns` recursively in both passes.

### - [ ] 153. Consolidated audio drifts out of time when the tempo changes (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)

`src/editops.rs:520` (`render_audio_range`) makes the new clip with `Clip::midi`, so warping is off,
though the clips it replaced usually followed the tempo; it also sizes the result by the fixed tempo
and ignores a tempo lane. Consolidate two warped loops, change 120 to 100 BPM: the consolidated clip
runs more than a bar ahead by bar 8. Consolidate Time to New Scene uses the same path.

**Fix:** set `warp = true` and `warp_bpm = s.tempo` on the new clip, and size it by the tempo lane.

### - [ ] 154. Consolidating MIDI clips drops their groove and envelopes (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)

`src/editops.rs:58` (`midi_range_clip`) copies only name, colour, time signature and notes, so swing
from the Groove Pool and clip envelopes disappear and the clip sounds different.

**Fix:** carry the groove (or commit it into the notes) and copy the envelopes, shifted.

### - [ ] 155. The Showcase's Info text gets the Fill's follow action backwards (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/demo.rs:86` says the Fill is followed by the next clip, but the code sets
`FollowAction::Previous` (`:292`).

**Fix:** change the text, or use `FollowAction::Next`.

### - [x] 228. `Song::fix` still misses the device ids inside a frozen track's original (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). `fix` also counts the ids in a frozen track's kept original.

`src/model.rs:2449`: `devices()` walks only the live tracks, never `t.frozen`, so the `next_uid` repair (the fix for #58) can still hand out an id a frozen original uses. In a hand-edited Set with a low `next_uid`, a new device takes such an id and Unfreeze brings back a second device with it, so automation and modulators hit the wrong one.

**Fix:** also walk `t.frozen` (its uid, devices and chains) when working out the highest id.

### - [ ] 263. The 3-minute demo's drum fill bars play only four kicks (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)

`src/demo_song3.rs:85`: the `fill` clip is a 16-beat copy of `kick` with the snare roll and toms at beats 12–16, but it is placed for one bar with offset 0 (`:215`, `:220`, `:221`), so bars 16, 63 and 64 play only beats 0–4, the kicks.

**Fix:** make the fill a one-bar clip holding only the roll from beat 0, or place it with `offset: 12.0`.

### - [x] 264. Delete, Cut, Insert and Paste Time bend automation outside the edited range (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Delete and Insert Time hold the values at their edges; Copy Time takes the edge values with the range, and Paste Time replaces the held gap.
- **Verified:** 2026-12-04 07:33 UTC, by the test `time_edits_keep_edges_signatures_and_locators`

`src/model.rs:2775`: `delete_time_in` drops the points inside [a, b) and `insert_time_in` shifts later ones, but neither adds points at the edges, so the segment across the edit is re-interpolated; `copy_time` (`:2828`) copies only points strictly inside. Volume points (0, 0.0) and (100, 1.0), Delete Time 10–90: at beat 10 the volume is 0.5 where the audio now there played at 0.9.

**Fix:** before cutting or inserting, add points holding `value_at(a)` and `value_at(b)` (and at `at` and `at + len` for insert), and copy the edge values into the chunk.

### - [ ] 265. Slice to New MIDI Track can make a track with two instruments (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)

`src/editops.rs:318`: `insert_track` applies the saved default MIDI track's devices, then the slicer pushes a drum kit after them. With a Poly Synth as the default, the new track holds [Poly Synth, Drum Sampler Kit] and the slices are wrong or not heard. The same as #236 for Convert.

**Fix:** drop the instruments from the new track before adding the kit, or put the kit in the instrument's place.

### - [ ] 266. Audio Quantize throws away hand-placed warp markers (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)

`src/editops.rs:153`: `quantize_audio` starts `pins` from the beat-0 markers only and overwrites `c.warp_markers` with them plus the hit pins, so markers at beats 8 and 12 on a warped vocal disappear and the audio between is stretched differently. Only Undo brings them back.

**Fix:** keep the existing markers and add hit pins between them (skipping hits too close to a kept marker), or ask before replacing them.

### - [x] 267. Delete Time drops the time signature in force after the cut (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). The last change inside the cut moves to its start (a change at its end wins).
- **Verified:** 2026-12-04 07:33 UTC, by the test `time_edits_keep_edges_signatures_and_locators`

`src/model.rs:2842`: a change inside (a, b) is removed outright, so what follows b reverts to the earlier signature, and a change at b moves onto one kept at a. 4/4 with a 3/4 change at beat 32, Delete Time 30–34: everything after is counted in 4/4. Changes at 16 and 24, Delete Time 16–24: two changes at beat 16.

**Fix:** carry the last change inside the range to beat a (replacing any there), then dedup by beat.

### - [x] 268. Cut Time then Paste Time loses the range's time signatures and locators (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `TimeChunk` carries the range's signature changes and locators.
- **Verified:** 2026-12-04 07:33 UTC, by the test `time_edits_keep_edges_signatures_and_locators`

`src/model.rs:2823`: `copy_time`'s `TimeChunk` holds only clips and automation, while `delete_time` removes signature changes and locators in the range. A locator "Drop" and a 7/8 change at beat 40, Cut Time 32–48, Paste Time at 64: both are gone for good.

**Fix:** add the range's signature changes and locators to `TimeChunk` (relative to `a`) and insert them in `paste_time`.

### - [x] 269. A Set with time signature changes out of order gets wrong bars (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `Song::fix` sorts the changes and keeps one per beat (`tidy_sigs`).
- **Verified:** 2026-12-04 07:33 UTC, by the test `time_edits_keep_edges_signatures_and_locators`

`src/model.rs:2463`: `Song::fix` drops non-finite and negative beats but never sorts or dedups `sig_changes`, while `bar_info` stops at the first change past the beat and `sig_at` searches from the end. Changes [{64, 3/4}, {16, 6/8}]: the 6/8 at 16 is never applied, so bars, grid and metronome are wrong from beat 16.

**Fix:** in `fix`, sort `sig_changes` by beat (`total_cmp`) and dedup on the same beat, keeping the last.

### - [x] 270. A Set with an id near the maximum crashes debug builds or reuses ids (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Opening refuses a Set with an id past 2^52; `uid` saturates, the colour index can't overflow, `sel_pad` saturates.

`src/model.rs:2191`: `fix` raises `next_uid` to the largest id in the file with no cap, then `uid()` does `next_uid += 1` and `add_track` computes `uid as usize * 5` (`:2510`); `migrate_kit_pads` adds 36 to `sel_pad` unchecked (`:171`). With a device uid of 18446744073709551615, the first Add Track panics in debug and in release wraps to 0 and 1, the Main track's id.

**Fix:** refuse or remap ids above a sane limit on load, use `checked_add`/`wrapping_mul` for the colour index, and `saturating_add` for `sel_pad`.

### - [ ] 271. Every loaded sample is kept in memory twice (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)

`src/model.rs:412`: `AudioData::new` keeps the channels in `ch` and clones them into `sample.channels`, so 2 GB of decoded stems needs 4 GB and a large Set runs out of memory on an 8 GB machine where it would fit.

**Fix:** keep the samples once: have `ch` read through `sample.channels`, or move it into the `SampleBuffer` and drop the field.

### - [ ] 272. Slice to New MIDI Track slices audio the clip never plays (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)

`src/editops.rs:231`: a slot clip is sliced from the start marker to `c.length`, ignoring a non-looping clip's End (`clip_end`), and a looping arrangement clip longer than its loop reads straight through the audio instead of wrapping as `clip_pos` does. An 8-beat clip with End at 4 makes 8 pads, 4 of unheard audio.

**Fix:** map beats through `clip_pos`/`clip_end` before `audio_secs`.

### - [ ] 273. Changing a warped clip's BPM leaves its clip envelopes behind (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)

`src/model.rs:1774`: `set_warp_bpm` scales length, loop start and markers but not `c.envelopes`, so a Transposition jump at beat 4 stays at 4 when halving the BPM moves the hit to 8. With `warp_bpm` 0 it takes the unclamped request as the old tempo, so asking for 10 BPM doubles the length. Related to #59.

**Fix:** scale the envelope points (and linked lanes' `unlinked` lengths) by `k`, and use the clamped value for `old` when `warp_bpm` is 0.

### - [ ] 274. The File Manager leaves out most of the samples a Set uses (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)

`src/actions.rs:296`: it walks only slot and arrangement clips, not take lanes, Sampler, Drum Kit and Multi Sampler samples (in racks too) or frozen originals, so a kit with missing pads shows "This Set doesn't use any audio files."

**Fix:** list them through `Song::audio_refs_mut`, or a read-only twin of it.

### - [ ] 275. The solo shortcut does not unsolo return tracks (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)

`src/actions.rs:148`: `solo_selected` clears `solo` only on `song.tracks`, so a soloed return stays soloed alongside the newly soloed track.

**Fix:** clear `solo` on `song.returns` too, and do nothing for the Main track.

### - [ ] 276. The arm shortcut on a return or Main adds an empty undo step (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)

`src/actions.rs:163`: `arm_selected` calls `self.changed()` even when nothing was armed, adding a "Change" row to the history and marking the Set unsaved.

**Fix:** call `changed()` only when `t.arm` was flipped.

### - [x] 320. Paste Time and Duplicate Time can start or leave the pasted piece in the wrong time signature (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). Copy Time takes the signature in force at the range start; Paste Time puts the signature in force where it pastes back after the piece (edge changes that change nothing are left out).
- **Verified:** 2026-12-04 12:23 UTC, by the test `time_edits_keep_edges_signatures_and_locators`

`src/model.rs:3077`: Paste Time and Duplicate Time now bring the range's time signature changes (#268), but not the signature in force at the range start, and nothing restores the signature after the pasted piece; `copy_time` (`src/model.rs:3260`) takes only changes with `beat >= a`. Example: a 4/4 Set with 3/4 at beat 4 and 4/4 at 12. Copy Time [8,16) and paste at 32, where 4/4 is in force: beats 32-36, a copy of 3/4 music, play in 4/4. Or copy [4,10) and paste at 32: everything after beat 38 becomes 3/4.

**Fix:** in `copy_time`, add a change at beat 0 with `sig_at(a)`; in `paste_time`, add one at `at + len` with the signature in force at `at` before the insert, unless a change is already there.

### - [x] 323. A copied track's clip envelopes still name the original's devices (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). `remap_track` remaps the copied track's clip envelopes (slots, timeline, takes) as well as its lanes.
- **Verified:** 2026-12-04 12:23 UTC, by the test `a_copy_points_at_its_own_devices`

`src/app.rs:2370` (also :3051, :4184 and `src/session.rs:1891`): Duplicate Track, Paste Track, Duplicate Return and template tracks renew device ids and remap `t.auto`, but clip envelopes (`Clip::envelopes`, which can target `AutoTarget::Device { dev }`) keep the old ids, so in the copy they control nothing. Example: a MIDI clip with an envelope on its synth's cutoff; after Duplicate Track the copy plays with a fixed cutoff.

**Fix:** call `remap_lanes(&mut c.envelopes, &map)` for every clip in the copied track's slots, arrangement and takes.

### - [x] 336. A copied frozen track keeps the source track's device ids in its frozen original (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). `Song::renew_copy_ids` renews the frozen original's device ids and lanes too; used by every track copy path.

`src/app.rs:2381` (also :3046, :4183 and `src/session.rs:1890`): Duplicate Track and the paste and return-copy paths renew only `t.devices` and remap only the visible lanes and clips; `t.frozen`'s devices, lanes and clips keep the source's ids. Example: freeze track A, duplicate it, unfreeze the copy: its devices come back with track A's ids, so automation, modulators and the device panel aimed at one hit the other.

**Fix:** also run `renew_device_ids` and `remap_track` on `t.frozen`, or clear it as the path at :3046 does.

### - [ ] 380. Clip envelopes on a send drive the wrong return after a return is deleted (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:01 UTC, commit `db0b913` (targeted review of the song model and editing: `model`, `editops`, `selkeep`, `actions`)

`src/model.rs:2684`: `remove_return` drops and shifts `AutoTarget::Send` lanes only in `t.auto`, and `fix` (line 2503) removes past-the-end `Send` lanes only there, but clip envelopes can target `Send(i)` too (`src/detail.rs:1024`, played at `src/engine.rs:3515`) and are never moved. With returns A, B, C, an envelope on Send B drives what was C after A is deleted, and one on Send C points past the end and does nothing. A gap in the fix for #56.

**Fix:** in `remove_return`, and in `fix`'s past-the-end check, also remove `Send(i)` and shift `Send(k > i)` in every clip's `envelopes` (slots, arrangement, take lanes, frozen originals).

### - [ ] 381. Cut Time then Paste Time loses the take-lane recordings in the range (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:01 UTC, commit `db0b913` (targeted review of the song model and editing: `model`, `editops`, `selkeep`, `actions`)

`src/model.rs:3062`: `copy_time` stores only each track's arrangement clips and automation in the `TimeChunk`, while `delete_time_in` removes the take-lane clips and comp ranges in the range and `paste_time` opens an empty gap in the take lanes. Three comped takes over bars 5–8, cut and pasted at bar 13, come back with the main lane only: the take lanes are empty from bar 13 to 16 and the comp ranges are gone; only Undo brings them back.

**Fix:** add each track's take-lane clips and comp ranges (relative to the range start) to `ChunkTrack`, and put them back in `paste_time`.

### - [ ] 382. Consolidate brings back the notes of deactivated clips (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:01 UTC, commit `db0b913` (targeted review of the song model and editing: `model`, `editops`, `selkeep`, `actions`)

`src/editops.rs:56`: `midi_range_clip` and `arr_clip_notes` collect notes from every MIDI clip in the range without checking `clip.active`, and the new clip is active; Consolidate Time to New Scene (line 207) uses the same path. A deactivated variation clip overlapping an active drum clip is played on top of the drums after Consolidate.

**Fix:** skip clips with `!c.clip.active` in `midi_range_clip` (and treat deactivated audio clips the same way when rendering).

### - [ ] 383. Moving to another track keeps the old track's device number selected (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:01 UTC, commit `db0b913` (targeted review of the song model and editing: `model`, `editops`, `selkeep`, `actions`)

`src/selkeep.rs:127`: the rule that drops a device number left over from another track's chain (lines 145–153) runs only in the `m.edit_gen != edit_gen` branch, after a Set edit; `select_neighbor_track` (`src/actions.rs:199`) and other `set_track` callers do not call `set_device`. With device 2 (a compressor) selected on track 1, the next-track key shows track 2's device 2 (say a reverb) as selected, and Delete Device or Rename then acts on a device the person never picked.

**Fix:** run the device check whenever the track changed, not only after an edit, or call `set_device(None)` in `select_neighbor_track`.

### - [ ] 384. Automation on a device in a drum kit's return chain has no name, start value or effect (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:01 UTC, commit `db0b913` (targeted review of the song model and editing: `model`, `editops`, `selkeep`, `actions`)

`src/model.rs:827`: `find_device_deep` (used by `Track::device_deep`) searches `d.chains` but not `d.kit_returns`, while `renew_device_ids`, `fix` and `audio_refs_mut` all walk `kit_returns`. A lane on the reverb in kit return A shows as just "Device", a new lane starts at 0.5 (`current_norm` is None) and `denorm` gives None.

**Fix:** also search `d.kit_returns` in `find_device_deep`, and check that the engine's automation lookup does the same.

### - [ ] 385. The selection check hashes every note of the selected clip each frame (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:01 UTC, commit `db0b913` (targeted review of the song model and editing: `model`, `editops`, `selkeep`, `actions`)

`src/selkeep.rs:179`: `keep` runs once a frame and always calls `notes_check`, which allocates a mask the size of the note list and hashes every note, outside the edit-count check. With a 200,000-note clip selected, every idle frame allocates 200 KB and hashes 200,000 notes.

**Fix:** compute `notes_check` only when `edit_gen` changed or the picks or clip were set; otherwise reuse `m.notes_check`.

### - [ ] 386. Consolidate Time to New Scene adds an empty scene when there is nothing to consolidate (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:01 UTC, commit `db0b913` (targeted review of the song model and editing: `model`, `editops`, `selkeep`, `actions`)

`src/editops.rs:182`: the scene is pushed and every track resized before any clip is made; with `n == 0` (an empty range, or every render failed) the scene stays, an undo step is recorded and the message says "Scene 9 holds 0 clips".

**Fix:** build the clips first and add the scene only when `n > 0`; otherwise just say nothing was there.

### - [ ] 387. Import MIDI File in Session View loses the clips when the Set has no scenes (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:01 UTC, commit `db0b913` (targeted review of the song model and editing: `model`, `editops`, `selkeep`, `actions`)

`src/editops.rs:572`: with no scenes it sizes the slots to `scenes.len().max(1)` and puts the clip in slot 0, but `fix_set_wide` later resizes every track's slots to `scenes.len()`, which is 0, and drops it; the message still says the parts were imported. A Set opened from a file with zero scenes gets the new tracks with no clips.

**Fix:** add a scene first when `self.song.scenes` is empty (or import to the Arrangement instead).

### - [ ] 388. With a return or the Main track selected, the next- and previous-track keys jump to the wrong track (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:01 UTC, commit `db0b913` (targeted review of the song model and editing: `model`, `editops`, `selkeep`, `actions`)

`src/actions.rs:194`: `cur` falls back to 0 for anything but a regular track, so moving down selects track 2 (skipping track 1) and moving up selects the last track.

**Fix:** when the selection is not a regular track, select the first track (moving down) or the last (moving up).

### - [ ] 401. Unfreeze throws away the name, group, routing and automation changed while the track was frozen (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)

`src/app.rs:4796`: `unfreeze_track` replaces the whole track with its stored copy (`*tt = *orig`), keeping only volume, pan, mute, solo and sends, so the name, colour, group, input and output routing, arm state and mixer automation drawn while frozen go back to Freeze time without a message; `group` then points at the old group while the track sits among the new group's members.

**Fix:** copy back only what freezing replaced (kind, devices, arrangement, slots, device automation) and keep the track's current fields.

### - [ ] 403. Notes recorded into the right half of a split arrangement clip land in a part that never plays (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)

`src/app.rs:197`: `record_into` computes the clip-local start as `beat0 - a.start` and ignores `a.offset`; the non-looping length check (lines 200–202) ignores it too. After splitting a 4-bar clip at bar 3 (right piece offset 8 beats), a note recorded at the right piece's start is stored at clip beat 0, inside the skipped part: silent and invisible.

**Fix:** use `beat0 - a.start + a.offset` (wrapped for looping clips), and measure the length against offset + len.
