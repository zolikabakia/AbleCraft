# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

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

### - [x] 1493. A script's app.reset_device compares the saved default with the plug-in patch the Set last knew, not the one running (the gap left by #1419: the menu, the title bar and the assistants' tool take the running patch first) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:13 UTC, commit `fd6bda36` (Cycle 17 validation)
- **Fixed:** 2026-12-31 10:00 UTC. A script or assistant asks the plug-ins for their state before it starts, so a patch picked in a plug-in's own window is the one compared
- **To verify:** `patch_tests::reset_brings_back_the_saved_patch`

`src/scriptview.rs:288`: Example: Save a plug-in's default, pick another patch in its own window, run app.reset_device{track=0, device=0}: '0 changes', and the other patch keeps playing. Shown by a test run.

**Fix:** Call keep_hosted_states in script_start before the Set is cloned.

### - [x] 1515. A copy that joins Network Sync can still switch a running session to its own tempo when the session's copies started at about the same time (#601 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. Copies that have been together past the joining time are the session, whoever started when; one that joins takes their tempo
- **To verify:** `netsync::tests::a_copy_joining_copies_started_together_takes_their_tempo`

`src/netsync.rs:494`: `now_the_session` raises the tempo stamp to 1 only while `fresh` is set and no peer is known. Two copies that hear each other within the join window clear `fresh` in `take` and keep stamp 0 for good. Example: Copies A and B start within 1.5 s of each other and agree on 128 BPM with stamp (0, x); nobody touches the tempo. Later C starts at 100 BPM and its first message carries (0, idC). When idC > x, about half the time, A and B take 100 BPM in the middle of the session.

**Fix:** Once the join window has passed, raise a stamp still at 0 to `Stamp(1, self.tempo_st.1)`, also when peers are known.

### - [x] 1516. A click meant for one assistant request can allow the next one, which the person never read (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. A click in the Allow window counts only once its question has stood there for half a second
- **To verify:** `mcp_live::tests::a_double_click_allows_one_request_only` (answered, denied, and out of time)

`src/mcp_live.rs:1626`: When a request is answered, or times out at line 1091, the next waiting one appears in the same dialog with its buttons in the same place, and `mcp_decide` acts on whatever is at the front of the queue. Example: With "Ask me before each change" on, an assistant sends a harmless set_mix and then new_set or save_set. The person double-clicks Allow on the first. The second click lands on Allow for the second request, which runs. The same happens when the first request reaches its 60 s limit just before the click.

**Fix:** Tie the click to the request that was drawn, and ignore the buttons for about half a second after the question changes.

### - [x] 1517. A negative number from an assistant or script is taken as "not given", so the wrong thing is changed without an error (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. A number that counts from 0 and is below it is refused, in every tool that takes one (`mcp::from_zero`)
- **To verify:** `mcp_live::tests::a_number_below_zero_is_refused`

`src/mcp.rs:471`: The schema check accepts any integer, then `as_u64` turns -1 into None: `set_device_control` falls back to device 0, `map_modulator` (line 706) unmaps the modulator, and `add_clip` with scene -1 and a bar places the clip in the Arrangement. Example: `set_device_control {track: 0, device: -1, control: ..., value: ...}`, with -1 meant as the last device, changes the first device and reports success. `map_modulator {track: 0, modulator: 1, device: -1, control: ...}` clears all the modulator's targets and answers "moves nothing now".

**Fix:** Read indexes through one helper that refuses a value that is present but negative.

### - [x] 1518. When an assistant gives both a scene and an Arrangement clip number, the Session clip is changed and the clip number is ignored without a word (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. A scene and an Arrangement clip (or bar) in one call are refused in every tool that takes both (`mcp::scene_or_clip`)
- **To verify:** `mcp_live::tests::a_scene_and_an_arrangement_clip_at_once_are_refused`

`src/mcp.rs:763`: This happens in `set_clip_notes` and `set_clip` (line 570); `add_clip` (line 518) ignores `bar` the same way. The `select` tool refuses the same combination. Example: An assistant that fills in every optional field calls `set_clip_notes {track: 0, scene: 0, clip: 3, notes: [...]}` to rewrite Arrangement clip 3. The notes of the Session clip in scene 0 are replaced instead, and the reply reads as a success.

**Fix:** Return the error `select` gives when both are present.

### - [x] 1520. Misspelt or wrongly typed settings are still ignored for two tools, so #1076's fix is incomplete (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. `undo` and `wait_for_change` have their settings checked as every other tool's are
- **To verify:** `mcp_live::tests::undo_and_waiting_check_their_settings`

`src/mcp_live.rs:1135`: `mcp_wait_request` answers `wait_for_change` before `checked_args` runs, and the `undo` branch (line 1746) returns before it too. Example: `wait_for_change {"second": 30}` or `{"seconds": "30"}` waits 10 s with no error. `undo {"steps": 5}` undoes one step and answers "Undone.", so the assistant believes five steps were taken back.

**Fix:** Run `checked_args` in `mcp_wait_request`, and move the check above the `undo` branch.

### - [x] 1521. Launching a deactivated clip tells the assistant to do something it can't (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. `set_clip` takes `active`, and the refused launch names it
- **To verify:** `mcp_live::tests::a_deactivated_clip_can_be_activated`

`src/mcp_live.rs:1314`: The error says "activate it first (set_clip)", but `set_clip` has only name, gain_db, pan, fade_in and fade_out, and refuses any other setting. Example: `launch {action: "clip", track: 0, scene: 2}` on a deactivated clip returns the advice. The assistant calls `set_clip {track: 0, scene: 2, active: true}` and gets "unknown argument `active`", with no other tool that does it.

**Fix:** Add an `active` setting to `set_clip`, or say that the person has to activate the clip.

### - [x] 1524. The control server's access token is written to the log (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. The log says that a token was made, never which: it is printed for whoever started AbleCraft
- **To verify:** `control::tests::the_token_made_here_is_not_logged`

`src/control.rs:53`: When AbleCraft makes the token itself, `token_notice` returns "control token: <token>", and `log::info!` puts that in the Console and, with log files on, in a file on disk. Example: Someone starts `ablecraft --control 0` with "Keep log files" on, then attaches the log or the Console's saved text to a bug report. It holds the token that lets any local program drive AbleCraft while that run lasts, and the log file keeps it afterwards.

**Fix:** Print the generated token to standard error only, and log just that one was generated.
