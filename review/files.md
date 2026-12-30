# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(43).md`](../ISSUES(43).md).

### - [ ] 1208. Extract Groove misses a hit exactly at the start of the clip (Low)

- **Status:** Open
- **Found:** 2026-12-30 16:37 UTC, commit `6a67209f` (Validation of cycle 14)

`src/library.rs:723`: Extract Groove misses a hit that begins exactly where the clip starts: `notes_from_audio` compares from the second peak on, so step 0 gets no timing or loudness. Older than #1099's fix. Example: Shown with a temporary test: a 120 BPM loop with hits on beats 0, 1, 2 and 3 gives hits at 0.99, 1.99 and 3.00 only; from beat 1 on, the hit on beat 1 is missing.

**Fix:** Compare the first peak with silence (or with the peaks before `first`).

### - [ ] 1210. A rack preset saved between the first #1090 fix and 2ba86ae7 still loads with its old Set's sidechain and modulator ids (Low)

- **Status:** Open
- **Found:** 2026-12-30 17:36 UTC, commit `2ba86ae7` (Validation of cycle 14)

`src/library.rs:630`: A version 2 preset saved before 2ba86ae7 still loads with the sidechains and modulator targets of its old Set in its rack chains: they are cleared only on saving (`leave_set` in `save_device_preset_in`). Seen in a temporary test. Example: A rack with a sidechained compressor was saved as a preset with the build of earlier on 2026-12-30. Loaded into another Set, the compressor still has the old track id 7000 and listens to whatever track has that id there; an LFO in it likewise keeps its old target.

**Fix:** Call `leave_set` on the device in `load_device_preset` too, after the patches are put back.
