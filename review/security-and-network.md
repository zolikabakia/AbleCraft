# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(192).md`](../ISSUES(192).md).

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

### - [ ] 1732. The assistant server accepts more names for this computer than before (any 127.x.x.x, the long spelling of ::1), untested (Low)

- **Status:** Open
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)

`src/mcp_live.rs:329`: The assistant server now accepts Host and Origin names it refused before: any 127.x.x.x and the long spelling of ::1. The commit names the 127.x.x.x part, not the IPv6 one, and no test holds either. Every such request still needs the token, and the server still listens on 127.0.0.1 only, so I found no way in through it. Example: Raw requests with the right token, old program against one built from 24f7a6c8f: Host 127.0.0.2, 127.0.0.2:PORT, 127.255.255.254:PORT, [0:0:0:0:0:0:0:1]:PORT and Origin http://127.0.0.2:PORT, http://127.9.9.9, http://[0:0:0:0:0:0:0:1] gave 403 before and 200 now. The other 89 cases answered the same.

**Fix:** Check for the three old names before calling host_matches_loopback, or keep it and hold the wider set in only_this_computer_names_pass.

### - [x] 1759. An assistant or script that gives `add_clip` a negative bar overwrites what is at the start of the Arrangement (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. A `bar` below 0 is refused, and nothing is replaced. Looked at the other numbers of every call: all below 0 were refused already
- **To verify:** `mcp_live::tests::a_number_below_zero_is_refused`

`src/mcp.rs:568`: Only bars above MAX_BAR are refused; a bar below 0 is turned into 0 with `b.max(0.0)`, and `put_clip` then cuts or replaces the clips there. A negative scene, track or clip number is refused since #1517. Example: A script computes `bar = start - 4` and gets -2. `app.add_clip{track=0, bar=-2, bars=4, notes=...}` places the clip at bar 0 and replaces the intro clip there, where an error on the script's line was expected.

**Fix:** Refuse a `bar` below 0 with an error, as `from_zero` does.

### - [x] 1760. An assistant or script that selects an empty Session slot gets no slot selected, so its next action works on something else (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. `select` with a track and a scene picks that slot, filled or not, as a click does
- **To verify:** `mcp_live::tests::an_empty_slot_can_be_selected`

`src/mcp_live.rs:1513`: `select` with a track and a scene sets the clip to None when the slot is empty and still answers 'Selected: ...', while a click on an empty slot in the window does pick that slot. Paste and Insert MIDI Clip then use the track's first empty slot, and Duplicate copies the whole track. Example: In the Session View, track 0 has a clip in scene 0 and none in scenes 1 to 4. An assistant copies that clip, calls select {track: 0, scene: 3} and then run_command edit.paste: the clip lands in scene 1, not scene 3. With edit.duplicate after the same select, the whole track is duplicated.

**Fix:** Pick `ClipSel::Slot(t, sc)` for an empty slot too, as the click does.

### - [x] 1761. Notes written past a clip's end are counted as written but never play, and the answer doesn't say so (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. The answers of `add_clip` and `set_clip_notes` say how many of the notes written start after the clip's end, and that `bars` makes room
- **To verify:** `mcp_live::tests::notes_past_the_clips_end_are_named`

`src/mcp.rs:555`: `add_clip`, and `set_clip_notes` without `bars` (line 826), check notes only against the Arrangement's overall reach, not the clip's own length, and the engine skips notes that start at or after the clip's end. Example: An assistant calls add_clip with 8 bars of notes (starts 0 to 31) and leaves out `bars`, so the clip is 4 bars long in 4/4. The answer is 'Placed Clip (32 notes) on track 0 at bar 0.', but the notes from beat 16 on are silent and the first 4 bars are all that is heard.

**Fix:** Count the notes that start at or past the clip's end and say so in the answer, or refuse them.

### - [x] 1762. One line that isn't valid UTF-8 ends the `--mcp-stdio` bridge for good (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. The bridge reads bytes: a line that isn't UTF-8 is answered with -32700 and the next one is read
- **To verify:** `mcp_live::tests::the_bridge_answers_what_it_cannot_pass_on`

`src/mcp_live.rs:655`: `lines.lines()` gives an InvalidData error for such a line, and `let Ok(line) = line else { break }` treats it as the end of input. Example: A client on Windows writes one message in the system code page, such as a track name with a Latin-1 'é'. The bridge leaves its loop, the process ends with code 0, and every later call from that assistant fails until it is restarted.

**Fix:** Read raw bytes up to the newline, answer a line that isn't UTF-8 with a JSON-RPC parse error (-32700, null id) and go on; stop only at end of input or a real read error.

### - [x] 1763. A batch sent through the bridge gets no answer when AbleCraft can't be reached or MCP is off (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. When a batch can't be passed on, each of its calls is answered with its own id; notifications get none
- **To verify:** `mcp_live::tests::the_bridge_answers_what_it_cannot_pass_on`

`src/mcp_live.rs:713`: `pass_on` takes the id with `v.get("id")`, which is None for a JSON array, so each error branch returns None and nothing is written. Example: A client on MCP 2025-03-26 sends `[{id:1,...},{id:2,...}]` while AbleCraft is closed. `post_in` fails, `id.map(...)` is None, no line is printed, and the assistant waits until its own timeout.

**Fix:** For an array, build one error per request in it that has an id, as `refuse` does.

### - [x] 1764. Settings > MCP promises that assistants never open AbleCraft's dialogs, but at 'Play & navigate' they can (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. The Help View and the Undo History are off for assistants, as Settings > MCP says, which now names the one question they can bring up (saving before a new Set). Every other action was run to see that none opens a window
- **To verify:** `mcp_live::tests::assistants_open_no_windows`

`src/mcp_live.rs:2141`: `command_level` gives level 1 to `view.help_view`, `navigate.help_view` and `view.undo_history`, which set `show_shortcuts` and `show_undo_history`; `any_dialog_open` counts both as dialogs. `file.new` at Full can open the save question too. Example: With the level at 'Play & navigate', an assistant calls run_command {id: 'view.help_view'}. The Keyboard Shortcuts window opens over the person's work, and the answer says it 'opened a window in AbleCraft that waits for the person'.

**Fix:** Return None for the three view commands in `command_level`, or correct the sentence in Settings.

### - [x] 1765. The Allow window tells the person the wrong way to take back an assistant's undo (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. After an undo the note says Edit > Redo brings it back
- **To verify:** `mcp_live::tests::taking_an_undo_back_is_redo`

`src/mcp_live.rs:958`: `undo_note` falls through to 'It can be undone with Ctrl+Z.' for the `undo` tool and for run_command `edit.undo`, but Ctrl+Z then undoes one more step. Example: An assistant asks to undo the last change and the person clicks Allow. They regret it and press Ctrl+Z as the window said: a second edit of theirs is undone, and the first does not come back.

**Fix:** For these two say that Ctrl+Y (Redo) brings the change back; check the wording for `edit.redo` as well.

### - [x] 1766. `ablecraft --mcp` still refuses requests that the running app takes since #1691 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. `ablecraft --mcp` takes lines as long as the open AbleCraft does (16 MB)
- **To verify:** `mcp::tests::a_long_call_is_taken`

`src/mcp.rs:64`: Its `max_line` is 8 MiB, while `MAX_CALL_NOTES` is 100,000 notes at about 100 characters each, which is why the HTTP side was raised to 16 MiB. The refusal is only 'request too large' with a null id. Example: A client of `ablecraft --mcp` sends set_clip_notes with 95,000 notes written with full-precision starts and lengths, about 9 MB. The server answers with id null and 'request too large', so the client can't match the answer to its call, though the note count is within the stated limit.

**Fix:** Use the same 16 MiB here (share the constant with `MAX_BODY`).

### - [x] 1768. A script's error can be shown cut short and with the wrong line marked (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. The line an error names is read only from the message's start
- **To verify:** `script::tests::a_huge_error_is_only_an_error`

`src/script.rs:410`: `script_line` is meant to strip places at the start of the message, but `place` uses `text.find(tag)`, so 'script:N:' anywhere in the person's own error text counts, and everything before it is dropped. Example: Line 12 runs `error("could not use the result of script:3: no clips")`. The output shows only 'no clips' and the editor marks line 3, not line 12.

**Fix:** Take a place only where what is left begins with the tag (`strip_prefix`), and check that Luau's own messages always start with it.
