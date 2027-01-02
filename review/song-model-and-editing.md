# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(138).md`](../ISSUES(138).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1809. Paste Time can put a take's recording on the wrong take lane after a take lane was deleted (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2027-01-02 (separate reviewer), partial:** Test `app::song_edit_tests::pasted_time_finds_its_take_lanes` fails with lanes found by place, and with the ids out, and a deleted lane works, in a Set opened from its file too. But lanes of an opened Set have no id (`TakeLane::id` is not saved and nothing gives one on opening; `Song::unique_clip_ids`, src/model.rs:3976, does it for scenes and clips only), so they are found by name alone. Run on a Set saved and opened again: copy time, rename Take 1 to Best, Paste Time: the recording goes on a new lane Take 1, not on Best; found by place, as before this fix, it went on Best. With two lanes of one name, the first deleted, its recording lands on the other. Fix: give every take lane without an id a new one in `unique_clip_ids`, and run the test on an opened Set as well.
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 10:26 UTC. Copied time knows its take lanes by an id, else by name; for one deleted since, a new lane of that name is made
- **Fixed again:** 2027-01-02 09:18 UTC. Second round: `Song::unique_clip_ids`, which runs when a Set is opened, gives every take lane without an id, or with another's, a new one; and a lane found by its name alone is never one that belongs to another of the copied lanes. Scenes and clips had theirs already; nothing else copied with time is found by place
- **To verify:** `app::song_edit_tests::pasted_time_finds_its_take_lanes`; for the last fix: the same test, now on a Set saved and opened again too, with a renamed lane and with two lanes of one name, the first deleted

`src/model.rs:5254`: `TimeChunk::takes` holds the lanes by position only, and `paste_time` puts piece `k` on whatever lane is at `k` now. Example: A track has lanes 'Take 1' and 'Take 2'. Copy Time over both, delete the 'Take 1' lane, then Paste Time. The recording from Take 1 lands on the lane named 'Take 2', and the one from Take 2 goes to a new lane named 'Take 3'.

**Fix:** Keep each lane's name (or an id) with the copied piece, paste onto the lane that matches, and make a new lane with that name when none does.
