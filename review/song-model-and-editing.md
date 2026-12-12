# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(82).md`](../ISSUES(82).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

### - [x] 148. Save as Default Set drops hosted plug-ins' settings (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Save as Default Set writes `set_json`, with hosted plug-ins' state.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.

`src/actions.rs:278` writes `serde_json::to_string(&self.song)` directly instead of `set_json_of`
(`src/app.rs:3687`), which first asks each running plug-in for its state. File > New then opens
those plug-ins at their initial patch.

**Fix:** use `self.set_json()` (or `write_set`), as `save_template` does.


### - [ ] 613. Consolidating MIDI clips loses or changes their clip envelopes where no breakpoint falls in the part heard (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:25 UTC, commit `13218f8` (medium review of part 5)

`src/editops.rs:137`: `midi_range_clip` copies only the points that land inside each clip's played region (via `arr_point_times`) and never adds the envelope's value at the start and end of each piece. Example: a clip's Volume envelope runs from 0.0 at beat 0 to 1.0 at beat 8 and the clip plays with offset 4 for 4 beats (a ramp from 0.5 to 1.0); no point is inside, so the lane is skipped and the consolidated clip plays flat. Likewise, when clip A has a lane and clip B doesn't, B's time keeps A's last value instead of the neutral level.

**Fix:** for each clip and lane, add points at each piece's start and end (and at each loop wrap) holding `value_in_clip` there, as `copy_time` does for track automation, and the neutral value over clips without the lane.

### - [ ] 614. Slice to New MIDI Track 'At Hits' cuts warped audio clips away from their hits (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:25 UTC, commit `13218f8` (medium review of part 5)

`src/editops.rs:408`: onset frames become beats with a straight line (`per_frame`), but the slice edges go back to frames with `frame_at`, which follows the warp markers. Example: after Audio Quantize (which adds warp markers), slicing a loop at its hits gives `sb = (f - f0) * per_frame`, not the beat where frame f plays, so `frame_at(b0 + sb)` lands before or after each onset; slices start or end mid-hit and the MIDI notes are off the hits.

**Fix:** convert each onset frame with `beat_of_secs(&clip, f / sr, tempo) - b0`, the inverse of `audio_secs`.

### - [ ] 615. Ungrouping a rack puts its parallel chains in series without a word (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:25 UTC, commit `13218f8` (medium review of part 5)

`src/model.rs:2220`: the 'mix lost' note only checks `vol_db`, pan, mute and macros, so two chains at default levels become one series chain silently, and solo, key, velocity and Chain Selector zones are dropped silently too. Example: an Audio Effect Rack with chain 1 = Saturator and chain 2 = Reverb, both at 0 dB in parallel; `ungroup_rack` gives [Saturator, Reverb] in series and returns `Ok(None)`, so the sound changes with no message.

**Fix:** warn (or refuse) when the rack has more than one non-empty chain, or a chain with solo or non-default key, velocity or selector ranges.

### - [ ] 616. The Arm shortcut can arm a group track, and doesn't disarm the others (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:25 UTC, commit `13218f8` (medium review of part 5)

`src/actions.rs:161`: group tracks are `TrackKind::Audio`, so `arm_selected`'s `matches!(t.kind, Midi | Audio)` lets them through, while the Arrangement and Session arm buttons are hidden for groups (`!t.is_group`); unlike the arm buttons, the shortcut also leaves other tracks armed. Example: select a group track and press the Arm shortcut; the group is armed (which the interface never allows) and recording can target it.

**Fix:** require `!t.is_group` (and probably `t.frozen.is_none()`), and follow the exclusive-arm rule as the buttons do.
