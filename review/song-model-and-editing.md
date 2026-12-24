# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(37).md`](../ISSUES(37).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1031. Paste Time of a range copied while a track was frozen, pasted after it was unfrozen, puts back the mixer automation from before the freeze and drops what was drawn while frozen (came with #1021) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 07:05 UTC, commit `7482c972` (Cycle 12 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 07:17 UTC. paste_time splits a track's lanes by target as unfreeze_track does (Device lanes go with the kept original, mixer lanes - Volume, Pan, Sends - stay with the track; clip envelopes travel inside their clips): unfrozen with a kept piece - the kept piece's clips and Device lanes plus the render piece's mixer lanes; frozen without one - the render lane gets only the piece's mixer lanes (no clips, no Device lanes), the kept original the whole piece. Checked every lane kind: Volume, Pan and Send are mixer lanes, Device lanes go with the devices, Transpose/SampleOffset are clip envelopes only and Tempo is the Main track's
- **To verify:** app::app_tests::paste_time_splits_lanes_as_unfreeze_does (copied frozen, unfreeze_track, paste: Volume, Pan and Send at beat 6 read the ramp drawn while frozen, the pasted clip is the original's with its envelope, the Device lane is the original's; copied unfrozen, frozen, paste: no Device lane on the render lane, the kept original has it, the render lane has the mixer lane); with #1021's paste it fails (Volume 1 at beat 6) - tried 2026-12-24; full suite 1141

`src/model.rs:4219`: Since #1021 an unfrozen track whose piece was copied frozen gets the whole `kept` piece, including the kept original's automation, but unfreeze_track (app.rs:5909) keeps the render lane's mixer lanes (volume, pan, sends) and takes back only Device lanes. Freeze, draw a volume ramp over bars 1-2, Copy Time, unfreeze (the ramp stays), Paste Time at bar 5: bars 5-6 get the pre-freeze volume, not the ramp. The other way, the frozen render lane gains Device lanes for devices it no longer has.

**Fix:** Split lanes by target: unfrozen with `kept` - clips and Device lanes from `kept`, the rest from `piece`; frozen without `kept` - the render lane gets only `piece`'s non-Device lanes. Test: a Volume ramp 0->1 over [0,4) on a frozen track's render lane, copy_time(0,4), unfreeze as unfreeze_track does, paste_time(4): the Volume at beat 6 reads about 0.5 (the old value today).
