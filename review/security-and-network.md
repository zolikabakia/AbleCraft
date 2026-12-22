# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(122).md`](../ISSUES(122).md).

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

### - [x] 803. A Network Sync packet from any internet address still changes the tempo and starts or stops the transport (#26 again; #766's fix covers only learn) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 10:10 UTC, commit `e8076dc4` (Cycle 4 medium review, part 2)
- **Fixed:** 2026-12-22 18:04 UTC. As review/solutions.md: the per-packet work of `run` is one function, `handle`, whose first rule is that the sender is on a local network (`local_ip`) - goodbye, tempo and transport (`take`) and gossip (`learn`) alike, so `learn`'s own check went; a goodbye drops a copy only when it comes from that copy's own address; `local_ip`'s doc corrected (`src/netsync.rs`).
- **To verify:** `netsync::tests::a_public_sender_changes_nothing` (from 203.0.113.5: no peer, no gossip, tempo, run and stamps unchanged; a forged goodbye keeps the copy; from 192.168.1.2 the packet is taken; fails with the local check off, and with the goodbye's address check off).

`src/netsync.rs:446`: In `run`, `learn()` returns early for a sender outside the local network, but `lock().take(&p)` still runs for that packet, and the `bye` branch removes a peer by id whatever the sender. One forged packet from the internet (tempo 33, a higher stamp, run=false) switches a listening copy to 33 BPM and, with Start/Stop Sync on, stops it; a copy still joining takes the forged stamp up to MAX_STAMP; a forged `bye` with a real peer's id drops that peer. `a_public_sender_adds_no_peer_and_no_gossip` covers only `learn`. Found again after #26's fix: held back from the next fix run.

**Fix:** Skip the whole packet (`take` and `bye` too) when `from` is not a local address, with the same `local_ip` check `learn` uses.

### - [x] 825. A second AbleCraft copy marks the plug-in another copy is scanning as hung and skips it until Rescan (came in with #652's scan marker) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 13:40 UTC, commit `48c78cde` (Cycle 5 medium review, part 2)
- **Fixed:** 2026-12-22 18:13 UTC. As review/solutions.md: each copy notes the bundle it loads in its own marker (`plugin-scan-{host}-{pid}.loading`) and holds `plugin-scan-{pid}.lock` locked (`File::try_lock`; the system lets go when the copy ends, a crash too); `take_hung` counts a marker only when its owner's lock is free or missing (an older unsuffixed marker counts as gone), then removes it and the lock file, and reads the skip list again right before writing it; `note` and `quitting` touch only this copy's marker (`src/plugins.rs`).
- **To verify:** `plugins::tests::another_copys_live_scan_is_left_alone` (this copy's live scan and another live copy's are left alone, also by a quit; a gone copy's is counted and tidied; fails with the ownership rule off); the two earlier scan tests now leave their notes as a copy that ended.

`src/plugins.rs:198`: `guard_scans` → `scan_guard::take_hung` reads the shared `plugin-scan-*.loading` marker in the app folder and cannot tell a scan in another live process from one that crashed, so it adds that bundle to `plugin-skip.json` and deletes the marker. Copy A scans Foo.vst3 on first start; copy B starts (the Network Sync setup) and loads or scans a plug-in: Foo is skipped from then on.

**Fix:** Write the owner's process id (or hold a lock file) in the marker and take it as hung only when that process is gone. Test: a marker owned by a live process is left alone; one owned by a gone process is taken.

### - [x] 842. A LAN computer can make Network Sync send packets to any port on this computer's loopback (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 17:20 UTC, commit `8b236911` (Cycle 6 medium review, part 2)
- **Fixed:** 2026-12-22 20:03 UTC. One rule, `passed_on_ok`: an address another copy passes on is kept only if it is on a local network, and a loopback one only when the sender is itself on this computer (`learn`, src/netsync.rs). `gossip_is_local_only_and_bounded` expected a LAN sender's 127.0.0.1 to be kept; it now expects it left out.
- **To verify:** `netsync::tests::another_computers_loopback_addresses_are_not_taken` (gossip from 192.168.1.2 naming 127.0.0.1:8080 and :5353 adds nothing and nothing is sent to them; the same from 127.0.0.1 is taken; fails with the loopback check off).

`src/netsync.rs:155`: `local_ip` accepts loopback addresses gossiped by another computer, but 127.0.0.1 in another computer's packet means that computer. A LAN host listing 127.0.0.1:5353, 127.0.0.1:8080 and so on gets each put in `known`, and `targets` sends a datagram five times a second to those local ports.

**Fix:** Keep gossiped loopback addresses only when `from` is itself loopback. Test: a gossip list from 192.168.1.2 naming 127.0.0.1:8080 adds nothing to `known`; the same from 127.0.0.1 does.
