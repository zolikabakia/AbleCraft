# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(151).md`](../ISSUES(151).md).

### - [x] 6. Access tokens do not come from the system's random source (Low)
- **Note:** Validation 2026-12-23 (separate reviewer): no test can tell the sources apart: the fallback (four SipHash outputs with random keys) is also 64 hex digits and different every call; `new_token` (src/mcp_live.rs:514) does use `getrandom::fill` at `f7375684`. Confirmable by reading only, unless the random source is made injectable.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code); the Network Sync id at `src/netsync.rs:247` is made the same way
- **Fixed:** 2026-12-05 22:43 UTC, on top of commit `20a6dd8`. `new_token` takes 32 bytes from the system's random source (`getrandom::fill`, already in the build through other crates; now a direct dependency) and keeps the hashed time only as a fallback.
- **Note:** 2026-12-09 18:03 UTC. No test can tell the fix apart: tokens from the old hasher were also 64 hex digits and different each time. Which source the bytes come from can only be read.
- **Re-checked:** 2026-12-20 UTC, `new_token` still takes 32 bytes from `getrandom::fill` (`src/mcp_live.rs:498`); the fix is in place at `156ab2cb`, but no test can fail without it, so it stays here (separate validation)

`src/mcp_live.rs:478` (`new_token`, also used for session ids) builds tokens from `RandomState`
hashes of the time and the process id. `RandomState`'s keys are random, so this is hard to guess in
practice, but it is not a cryptographic generator.

**Fix:** `getrandom::fill(&mut [0u8; 32])` and hex-encode it.

### - [x] 1228. An assistant's script_write can replace what the person typed, even though the version check is meant to stop that (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:52 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:35 UTC. A script document counts its versions from the time it was made, so one read before a restart (or before New) is never one of its own, and a version past the document's is a conflict too. A draft that can't be read stays on disk as before.
- **To verify:** `scriptview::tests::a_version_from_before_a_restart_is_a_conflict` goes through script_read and script_write.

`src/script.rs:588`: `assistant_write` only tests `person_version > v`, so a version number higher than the document has ever had counts as up to date. Versions start again at 0 on each start, so a version read before a restart can be too high. Example: An assistant reads the script at version 400 and AbleCraft is restarted. The --mcp-stdio bridge drops the old session on the 404 and carries on, so the assistant isn't told. The person types a new script (version and person_version about 60). The assistant then sends script_write with version 400: 60 > 400 is false, so the write lands and the person's text is replaced. script_write is also never asked about in the Allow window.

**Fix:** Treat `v > self.version` as a conflict too, or start the version at a random or time-based number on each run.

### - [x] 1229. Network Sync pulls copies out of step when one Set's bar isn't a whole number of beats (7/8, 5/8) and another's bar is different (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:52 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:35 UTC. `session_now` compares within the longest part of a beat that goes into every playing copy's bar (half a beat for 7/8 against 4/4, one beat for 3/4 against 4/4 as before).
- **To verify:** `netsync::tests::copies_in_step_stay_so_whatever_their_bars` brings messages through `handle` for eight pairs of bars.

`src/netsync.rs:548`: `session_now` then compares places within one beat, but each copy sends its phase within its own bar. A 3.5-beat bar starts on a half beat every second bar, so that remainder is half a beat off. Example: Copy A is in 4/4 and copy B in 7/8 (`quantum` = `bar_len()` = 3.5), both exactly in step at beat 3.5. B sends phase 0.0, and A's own clock modulo 1 is 0.5. A sees a gap of half a beat and `trim_for` plays at the full 5 % faster or slower for that whole bar. This repeats every second bar of B, so the copies keep drifting and wobbling instead of holding their beats.

**Fix:** Compare over a length that divides both bars (half a beat for 7/8 against 4/4), or send the running beat within one beat as well.

### - [x] 1231. A script can run far past its 10 s limit and keep the window sluggish (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:52 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:35 UTC. The time `from_lua` takes to read a call's settings is added to the script's, refused or not.
- **To verify:** `script::tests::reading_a_calls_settings_counts_as_the_scripts_time`.

`src/script.rs:315`: `resume_once` adds to `used` right after the coroutine resumes, but the call's settings are converted by `from_lua` after that. Neither `resume` nor the caller's `charge` (which covers only `script_call`) counts that time. Example: A script builds one table of about 1 million numbers (within the 64 MB heap) and loops `pcall(app.set_mix, {a = t, b = t})`. Each call converts up to 2,000,000 values on the interface thread before it is refused, and none of that time is counted. With up to 20,000 calls allowed, the script holds the window for a large part of every frame for many minutes, and the time limit doesn't end it.

**Fix:** Measure `used` until after `from_lua`, on both the accepted and the refused path.

### - [x] 1232. Wrongly typed values inside a note are silently replaced by defaults, so an assistant or script can write a clip with every note in the wrong place (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:52 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:35 UTC. `parse_notes` refuses a pitch, start, length or velocity that is there but no number, naming it; `add_track` refuses an effect that isn't a name.
- **To verify:** `mcp::tests::wrongly_typed_values_in_a_list_are_refused` (set_clip_notes, add_clip, add_track).

`src/mcp.rs:237`: `parse_notes` reads start, length and velocity with `as_f64` and falls back to 0, 1 and 100 when the value isn't a number. `check_arguments` checks only the top level, so nothing else catches it. add_track at line 422 likewise drops `effects` entries that aren't text. Example: set_clip_notes is called with notes [{"pitch": 60, "start": "0"}, {"pitch": 64, "start": "4", "length": "2"}]. The clip's old notes are cleared, both new notes land at beat 0 with length 1, and the answer is "Wrote 2 notes".

**Fix:** Return an error when a key is present but has the wrong type, in both places.
