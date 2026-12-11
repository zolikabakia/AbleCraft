# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(106).md`](../ISSUES(106).md).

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

