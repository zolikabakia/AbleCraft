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

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Re-checked:** 2026-12-03 13:38 UTC, confirmed in part 6a, the returns' own sends included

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

### - [ ] 58. A Set can hand out duplicate ids, and a 0 time signature or tempo is not repaired (Medium)

- **Status:** Fixed in part, see #228
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `Song::fix` raises `next_uid` past every track and device id (racks included) and repairs a tempo that is not finite or out of range and time signatures of 0 or not a power of two.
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

`src/editops.rs:27` (`arr_clip_notes`) reads a non-looping clip up to `c.length` instead of its End
marker (`clip_end(c)`), and does not cut notes at the loop end, so the consolidated clip has notes
playback never reaches (End at 4, notes at 5–7: they come back) and notes that overlap the next pass.
A huge length from a file makes the loop at `:32` produce a huge number of notes.

**Fix:** use `clip_end(c)` for the first pass, cut note lengths at the loop end, and cap the length.

### - [ ] 63. Grouping tracks from different groups splits another group (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`

`src/model.rs:2245`: when the picked tracks have different parents, the new group gets no parent but
is inserted where the first pick was. With G = [A, B, C] and D ungrouped, grouping B and D gives
[G, A, New(B, D), C]: C is still in G but sits after a top-level group, so folding G and later moves
(`set_group`, `:2296`) put tracks in the wrong places.

**Fix:** when the parents differ, insert after the last track of the first pick's outermost group,
or use the common parent.

### - [ ] 64. A pasted or duplicated track's automation and modulators still point at the original's devices (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca` (in `src/app.rs`, seen in passing during part 5)
- **Re-checked:** 2026-12-03 13:38 UTC, confirmed in part 6a, and in six places, not one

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

`src/model.rs:3836`: routing is stored as a name tag such as "3-Audio", and `add_track` (`:2495`)
renames the numbered tracks after the insert point, giving the new track the old number. A track
resampling "3-Audio" then records the new empty track. Return tags use the letter, so deleting
Return A breaks a "B-Delay" input.

**Fix:** store routing by track and return id, or rewrite every input and output tag when tracks
are renamed, inserted or deleted.

### - [ ] 148. Save as Default Set drops hosted plug-ins' settings (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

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

### - [ ] 151. A small hostile MIDI file can hang Import MIDI File (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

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

`src/editops.rs:520` (`render_audio_range`) makes the new clip with `Clip::midi`, so warping is off,
though the clips it replaced usually followed the tempo; it also sizes the result by the fixed tempo
and ignores a tempo lane. Consolidate two warped loops, change 120 to 100 BPM: the consolidated clip
runs more than a bar ahead by bar 8. Consolidate Time to New Scene uses the same path.

**Fix:** set `warp = true` and `warp_bpm = s.tempo` on the new clip, and size it by the tempo lane.

### - [ ] 154. Consolidating MIDI clips drops their groove and envelopes (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/editops.rs:58` (`midi_range_clip`) copies only name, colour, time signature and notes, so swing
from the Groove Pool and clip envelopes disappear and the clip sounds different.

**Fix:** carry the groove (or commit it into the notes) and copy the envelopes, shifted.

### - [ ] 155. The Showcase's Info text gets the Fill's follow action backwards (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/demo.rs:86` says the Fill is followed by the next clip, but the code sets
`FollowAction::Previous` (`:292`).

**Fix:** change the text, or use `FollowAction::Next`.

### - [ ] 228. `Song::fix` still misses the device ids inside a frozen track's original (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/model.rs:2449`: `devices()` walks only the live tracks, never `t.frozen`, so the `next_uid` repair (the fix for #58) can still hand out an id a frozen original uses. In a hand-edited Set with a low `next_uid`, a new device takes such an id and Unfreeze brings back a second device with it, so automation and modulators hit the wrong one.

**Fix:** also walk `t.frozen` (its uid, devices and chains) when working out the highest id.
