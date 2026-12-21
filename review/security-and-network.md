# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(85).md`](../ISSUES(85).md).

### - [x] 6. Access tokens do not come from the system's random source (Low)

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

### - [ ] 737. Rescan Plug-Ins loads every plug-in on the interface thread, the known hanging one too, so it can freeze AbleCraft for good (#652 again) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:05 UTC, commit `d97d47b1` (medium review of part 2, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (it is #652's bug again (plug-in binaries loaded on the interface thread), through Rescan), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/plugins.rs:341`: `scan_hosted(true)` runs inside the Settings frame (dialogs.rs:806 and :820): it clears the skip list of bundles that hung a scan (`scan_guard::forget`, `set_skipped(vec![])`), then loads every bundle on the UI thread, the hanging one included. It also ignores `LIST.scanning`, so a rescan during the first background scan fights it for the hosts' registry lock (the #708 wait). Example: a plug-in hung the first scan and was skipped; the person clicks Rescan; the hanging bundle loads on the UI thread and the window never answers again.

**Fix:** Run the rescan on a background thread through the same `LIST.scanning` flag as `list_in`, and make `create`/`info` wait while it runs.
- **Re-checked:** 2026-12-21 03:50 UTC, cycle 3 review: still present, and one more effect: if the first-start scan thread from `list_in` (#652's fix) is still running, Rescan waits on the hosts' registry lock, and when that thread ends it overwrites `LIST.list` with its older result. Still held back.

### - [ ] 739. Quitting during the first plug-in scan leaves the bundle being loaded on the skip list for good (#652's fix brought it) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:05 UTC, commit `d97d47b1` (medium review of part 2, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#652's fix brought it), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/plugins.rs:191`: `scan_guard::note` writes the bundle being loaded to `plugin-scan-*.loading`, and only `note(None)` at the end of the scan removes it. If AbleCraft quits during the first scan (in the background, can take minutes; `finish_without_teardown` ends the process at once), the marker stays and the next start's `take_hung` treats the bundle as one that hung, leaving it out of every scan until Rescan. Example: quit while the first scan loads 'Vital.vst3'; next start, Vital is logged as 'never finished loading' and is missing from the browser.

**Fix:** Remove the markers on an orderly exit (in `finish`/`shutdown_hosting`), or record the run that wrote the marker and skip only bundles whose scan wasn't ended by a normal quit.

### - [ ] 741. Commands that did nothing are still reported as done to assistants and the control channel (#496 again) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:05 UTC, commit `d97d47b1` (medium review of part 2, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (it is #496's bug again), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/command_run.rs:50`: In `run_command_at`, `did` starts true and only a few branches (ungroup, freeze, fade, launch_selected, file.save) set it false, so `edit.undo` with nothing to undo, `edit.copy`/`cut`/`duplicate`/`delete` with nothing selected, `edit.consolidate` and others answer 'Ran ...' and `ok`, against the function's own contract (#496: Some(false) when there was nothing to act on). Example: `edit.duplicate` with nothing selected: 'Ran Duplicate (edit.duplicate).'

**Fix:** Have these helpers return whether they acted and pass that into `did`; a test per command family with nothing to act on.

### - [x] 766. Network Sync can be used to amplify UDP traffic at a third party: a forged sender and its gossiped /24 are sent to without any check (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 03:50 UTC, commit `a1fb79ae` (Cycle 3 medium review, part 2)
- **Fixed:** 2026-12-21 04:25 UTC, Network Sync takes a message only from a sender on a local network (private, link-local, loopback or the CGNAT/VPN range) and keeps only passed-on addresses on one; the sender's-own-/24 rule is gone, so a packet with a forged internet source adds no peer and no address to send to
- **To verify:** netsync::tests::a_public_sender_adds_no_peer_and_no_gossip (feeds learn, the receive loop's step, a packet from 203.0.113.5 naming 16 addresses in its /24: fails without the fix, the public sender becomes a peer)

`src/netsync.rs:155`: `learn` stores any sender's source address as a peer, and `gossip_ok`'s `same_net` rule keeps every gossiped address in that sender's /24; neither is ever verified. One 79-byte ACNS packet with its source forged to 203.0.113.5 and 16 peers in 203.0.113.0/24 makes a copy bound to 0.0.0.0:20809 send about 7 packets to the victim over 1.5 s (PEER_TIMEOUT) and about 22 to each of the 16 gossiped addresses over 4.5 s: roughly 360 packets for one forged packet, kept going by repeating with new ids.

**Fix:** Accept peers and gossip only from local sources (private, link-local, loopback, CGNAT), and drop or tighten `same_net`; better, send to a gossiped address only after it has answered. Test: a packet from a public source or gossip of public addresses adds no peer.

### - [x] 767. An assistant's map_modulator can map a modulator onto itself, onto another modulator, or onto controls the Map menu leaves out (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 03:50 UTC, commit `a1fb79ae` (Cycle 3 medium review, part 2)
- **Fixed:** 2026-12-21 04:14 UTC, on top of commit ee2a01e4. The map_modulator tool refuses the modulator itself and any other modulator as a target, as the device panel's Map menu does, and finds the control through the panel's mappable_controls (its first 256)
- **To verify:** mcp::tests::map_modulator_refuses_itself_and_other_modulators (runs the tool through Studio::run: fails without the fix, an LFO mapped onto its own Rate)

`src/mcp.rs:542`: The device panel offers only `x.uid != me && !is_modulator(&x.kind)` targets filtered by `mappable_controls`; the tool takes any device index and control id. `map_modulator {track:0, modulator:2, device:2, control:"rate"}` maps an LFO onto its own rate, and LFO A to B plus B to A builds a cycle; neither can be made in the interface, and both reach the engine.

**Fix:** Refuse `di == mi` and modulator targets, and look the control up through `mappable_controls` as detail.rs does. Test: map_modulator onto itself, onto a modulator and onto an unmappable control are refused.

### - [x] 768. After an assistant's edit the person's selected device can silently become another device, so their next Delete removes the wrong one (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 03:50 UTC, commit `a1fb79ae` (Cycle 3 medium review, part 2)
- **Fixed:** 2026-12-21 04:20 UTC, on top of commit 44d7c884. The selection saved around an assistant's call keeps the selected device's id (SelKeys::device), and restore_selection selects that device again at its new place in the chain, or none when it is gone
- **To verify:** mcp_live::wait_tests::the_selected_device_stays_through_an_assistants_edit (an add_device call through App::mcp_handle puts an arpeggiator in front: fails without the fix, the synth now selected)

`src/mcp_live.rs:1330`: `restore_selection` re-finds the track, clips and editor clip by identity, but `sel.device` stays a bare chain index. add_device puts a MIDI effect in front of the instrument (put_device), shifting every later device: with track 0 [Synth, Reverb] and Reverb selected, add_device midi_arp gives [Arp, Synth, Reverb], the selection still says device 1, the panel shows the Synth, and Delete removes it.

**Fix:** Save the selected device's uid in `SelKeys` and restore its new index, or clear the selection when that uid is gone. Test: a device selected, an assistant adds a MIDI effect in front; the same device stays selected.

### - [x] 769. An assistant can grow the Set without limit while undo keeps 100 full copies of it (#361's caps are per call) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 03:50 UTC, commit `a1fb79ae` (Cycle 3 medium review, part 2)
- **Fixed:** 2026-12-21 06:39 UTC, An assistant's edit that brings the Set past 1,000,000 notes, 20,000 clips or 512 tracks (returns counted) is refused and taken back (one that shrinks a Set already past them is fine), and the undo steps together keep at most 2,000,000 notes besides the 100-step cap, the oldest going first
- **To verify:** mcp::tests::many_calls_cant_flood_the_set_or_the_undo (set_clip_notes through Studio::run on a Set 10 notes under the total, then ten set_tempo_key calls on a 300,000-note Set: fails without the fix, the notes are added and the undo holds 3,000,000 notes)

`src/mcp.rs:202`: `edit` clones the whole Song for each change and keeps up to 100 copies; notes are capped only per call and per clip (100,000), and add_track and add_clip have no total limit. 100 add_clip calls of 100,000 notes each make about 10 M notes, and 100 snapshots of a growing Set take tens of GB, so the `--mcp` server runs out of memory.

**Fix:** Cap the Set's total notes and clips (or tracks), or bound the undo by size instead of count. Test: an edit past the total cap is refused; undo memory stays bounded.
