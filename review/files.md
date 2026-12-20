# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(118).md`](../ISSUES(118).md).

### - [x] 506. A launch whose hand-over write fails takes the single-instance socket from the copy still running (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:16 UTC, commit `0aa8013` (medium review of part 3, files)
- **Fixed:** 2026-12-09 14:20 UTC, on top of commit `289c039`. A launch that reached the running AbleCraft but couldn't finish the hand-over runs beside it and opens its Sets itself; it never takes over the running copy's socket.
- **Note:** 2026-12-09 18:15 UTC. Needs a try-out on Linux or macOS (where the socket file could be taken over), with a running copy that breaks off a hand-over: on Windows there is no file to take, and whether the write fails is a matter of timing.

`src/single.rs:155`: in `claim_at`, when `Stream::connect` succeeds but `write_all`/`flush` fails, the code falls through to `ListenerOptions::try_overwrite(true)`, which on Linux and macOS unlinks the running copy's socket and binds a new one. If the running copy closes early (busy, or at its reader limit), the second launch gets EPIPE, replaces `ablecraft.sock` and runs as 'First': two windows, later Sets go to the newer one, and the first copy, which may hold unsaved work, can no longer be handed anything.

**Fix:** Take over only when the connect itself failed; when the write fails, retry once or return `Start::Beside` / `First(None)` without overwriting.


### - [x] 609. The shared mimeinfo.cache and the other Linux registration files are rewritten in place, so a crash can leave them half-written (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-12 13:10 UTC, commit `a57370d` (medium review of part 3)
- **Fixed:** 2026-12-13 01:30 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.

`src/desktop.rs:87`: the user's `mimeinfo.cache` (which holds every application's file associations, not only AbleCraft's) and the other registration files are written with a plain `std::fs::write`, against the project rule that saved files go through `write_atomic`. Example: AbleCraft is killed, or the disk fills, while it rewrites `~/.local/share/applications/mimeinfo.cache` at startup; the file is left truncated and the desktop loses its default apps for other file types.

**Fix:** write these files with `crate::files::write_atomic`.

### - [x] 653. Live Set arrangement clips with a start marker play from the wrong place (the marker is counted twice) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 3, files)
- **Fixed:** 2026-12-20 15:39 UTC, on top of commit `d3ce4171`. The Live Set importer places arrangement clips with `offset` 0: the start marker already holds the position read from the file, and the engine's `clip_pos` adds it, so it was counted twice.
- **To verify:** `als::tests::an_arrangement_clip_starts_at_its_start_marker`: a looping arrangement clip with its start marker at 4 plays from 4 where it begins. The builder saw it fail before the fix (it played from 0: 4 + 4 wrapped past the loop end).

`src/als.rs:668`: The importer sets `offset: clip.start_marker`, but `ArrClip::offset` means beats played past the start marker: the engine plays `clip_pos(clip, t - (start - offset))` and `clip_pos` already adds `start_marker` (and splitting does `right.offset += at - s`, model.rs:731). Example: a Live audio clip with LoopStart 8, LoopEnd 16, loop on, at beat 0 imports with start_marker 8 and offset 8, plays from 16 (wrapping to the loop start) and is out of time; a non-looping clip with its start marker at 4 starts at 8 and runs past its end marker.

**Fix:** Import arrangement clips with `offset: 0.0`; the start marker already holds the position read from the file.

### - [x] 711. Notes switched off in a Live Set are dropped when it opens, and lost for good at Save (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:42 UTC, commit `156ab2cb` (medium review of part 3, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 15:49 UTC, on top of commit `1e1b9167`. `read_notes` keeps a note with `IsEnabled="false"` as a note with `off: true` (kept in the clip, drawn grey, not played) instead of leaving it out.
- **To verify:** `als::tests::a_set_file_opens_with_its_tracks_clips_and_tempo` (changed): the clip's four notes come in, the one switched off in the file switched off. The builder saw it fail with the note dropped (three notes).

`src/als.rs:1304`: `read_notes` skips every `MidiNoteEvent` with `IsEnabled="false"`, though AbleCraft has `Note::off` (kept in the clip, drawn grey, not played; see #651). Example: a Live clip of 8 notes, 2 switched off, opens with 6; after Save the 2 can't be switched back on as in the original.

**Fix:** Keep them with `off: true` instead of `continue`, and change the test at als.rs:1522 that expects them dropped.

### - [x] 712. Clip volume envelopes from a Live Set come in nearly flat (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:42 UTC, commit `156ab2cb` (medium review of part 3, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 15:53 UTC, on top of commit `e9b3782d`. `clip_envelopes` reads a clip's Volume envelope as a linear share of the track's volume (`AutoConv::Linear`), as the engine plays a clip's Volume lane, not as fader travel (`VolGain`) like the track's own lane.
- **To verify:** `als::tests::clip_envelopes_and_drift_settings_carry_over` (changed): a clip envelope from 1 to 0.25 comes in as 1 and 0.25. The builder saw it fail with the old conversion (0.92 and 0.76).

`src/als.rs:1181`: `clip_envelopes` reuses the track's `auto_map`, which turns Volume into fader travel with `AutoConv::VolGain` ((dB+70)/76), while the engine reads a clip's Volume lane as a linear share of the track volume (engine.rs:4552, 'Clip Volume ... a share of the track's volume'). Example: a clip envelope fading 1.0 to 0.1 (0 to -20 dB) comes in as 0.92 to 0.66 and plays about -0.7 to -3.6 dB: a fade-out becomes a slight dip.

**Fix:** In `clip_envelopes`, convert the Volume target as a linear 0..1 share (gain to share), not with VolGain.

### - [x] 713. Export Portable Set leaves plug-ins on return tracks, Main and group tracks unfrozen, though it promises a Set that plays without them (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:42 UTC, commit `156ab2cb` (medium review of part 3, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 16:03 UTC, on top of commit `c086031f`. Returns, Main and group tracks play what reaches them and have nothing of their own to render, so the export can't freeze them; a new `missing::chains_not_portable` finds the ones whose chains use plug-ins, and Export Portable Set names them in its closing message (their plug-in effects are missing on a computer without them) instead of calling the Set portable without a word. (Rendering them to audio is not done.)
- **To verify:** `missing::portable_tests::a_portable_export_names_the_plug_ins_it_cant_freeze`: a plug-in on Return A and on Main: the export's message names both. The builder saw it fail without the message.

`src/missing.rs:308`: `tracks_to_freeze` walks only `song.tracks` and drops `is_group`, and `freeze_track` takes only a track index. Example: a reverb plug-in on Return A and a limiter plug-in on Main: the export says it's done, but on another computer both are missing-plug-in placeholders and the reverb and limiting are silently gone.

**Fix:** Also render or flag returns, Main and groups whose chains use plug-ins, and name in the closing notice what couldn't be made portable.

### - [x] 715. SFZ loop_mode=one_shot is ignored, so drum SFZ instruments are cut off at note-off (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:42 UTC, commit `156ab2cb` (medium review of part 3, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 15:59 UTC, on top of commit `269750eb`. The SFZ reader reads `loop_mode=one_shot` (on a region or inherited from its group, master or global) into a new `Zone::one_shot` (kept in the Set, handed to the Multi Sampler as `z_one_shot`); the Multi Sampler doesn't release a one-shot zone's voice at its note-off, so it plays its part to the end (All Notes Off and Stop still end it).
- **To verify:** `sfz::tests::one_shot_regions_are_read` (one-shot from a group, overridden by a region, gone in the next group) and `multisamp::tests::a_one_shot_zone_plays_on_after_its_note_off` (a quarter second after a short note a one-shot zone still sounds, an ordinary one has ended). The builder saw both fail without the fix.

`src/sfz.rs:220`: Only the loop modes are read; a one_shot region becomes an ordinary zone that the Multi Sampler releases at note-off with the device's release (ampeg_release, else 300 ms). Example: an SFZ kit's crash marked `loop_mode=one_shot`, hit with a 1/16 note at 120 BPM: the 4-second crash dies within about 300 ms of the note-off.

**Fix:** Read one_shot (on the region or inherited from group, master or global) and carry it into the zone so a note-off doesn't release it.

### - [x] 716. A drum rack with a drum rack inside a pad puts the wrong samples on the wrong pads (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:42 UTC, commit `156ab2cb` (medium review of part 3, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 18:34 UTC, on top of commit d6baa799. library::rack_pads and the .als drum kit import (pad effects) take only the rack's own pad branches (own_drum_branches) and each branch's own ReceivingNote (own_in_branch), not those of a drum rack inside a pad; the pad holding the inner rack plays its first sample
- **To verify:** library::rack_pad_tests::a_drum_rack_inside_a_pad_stays_on_its_pad (fails without the fix: the inner rack's second kick lands on the next pad)

`src/library.rs:398`: `rack_pads` collects every `DrumBranch` among all descendants, nested ones included: an outer branch's `sample_paths(b)` takes its first `FileRef`, which can be the inner rack's sample, and the inner branches' notes fill or claim other pads; als.rs:883 does the same when it builds pad effect chains. Example: pad C1 holds a nested rack layering kicks at its own notes 36 and 37: C1 gets the inner rack's first sample and the note-37 sample lands on C#1.

**Fix:** Take only the branches of this rack's own `Branches` list (direct children), not those under a nested DrumGroupDevice, in both places.
