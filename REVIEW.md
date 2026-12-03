# AbleCraft code review

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`), 3 December 2026,
at commit `891d51e`. The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Two lists are kept:

- **This file:** findings from reading the code, with a fix for each. Tick a box when the fix is in.
- **The issue "Automated review: fix list":** rewritten on every push to `main` by the Review
  workflow (`.github/workflows/review.yml`): clippy lints in the project's own code and known
  security holes in its dependencies (cargo audit). The same report is on each run's summary page.

Overall the code is careful: the MCP server bounds every read and checks Host, Origin and a token,
MCP file access is confined to its folder, Network Sync packets are length-checked and their
numbers validated, and the screen reads meters without taking the audio lock. The findings below
are about failure paths and limits.

## Fix list

| # | Priority | Area | Finding |
|---|---|---|---|
| 1 | High | Audio engine | A panic in a worker thread freezes the audio thread for good |
| 2 | Medium | Network Sync | Gossiped addresses are taken without limit or check |
| 3 | Medium | Files | A compressed Set or preset can unpack to any size (gzip bomb) |
| 4 | Medium | Tests | CI never ran the tests (fixed: all pass) |
| 5 | Low | Audio engine | The worker pool allocates on the audio thread every block |
| 6 | Low | Security | Access tokens come from a hasher, not the system's random source |
| 7 | Low | MCP | A symbolic link in the MCP folder leads outside it |
| 8 | Info | Network Sync | Anyone on the network can change tempo and start/stop |
| 9 | Low | Lints | About 290 clippy findings, all style |
| 10 | Low | Dependencies | `url` 2.5.8 has a known hole; one crate is yanked |

### - [ ] 1. A panic in a worker thread freezes the audio thread (High)

`src/engine.rs:288` (`Pool::new`) and `:314` (`Pool::run`): each worker runs `job.run()` and then
sends "done". If a track's device code panics on a worker (an index out of range in a DSP routine,
say), that worker thread ends without sending "done". With two or more workers the other workers
still hold the "done" sender, so `spin_recv(&self.done, ...)` at `:332` falls through to a blocking
`recv()` that never returns. The audio thread stops for good while holding the engine lock: no
sound, and every part of the interface that takes the lock hangs too. Later jobs sent to the dead
worker fail and run on the audio thread, so only the first hang matters, but it is permanent.

**Fix:** in the worker loop, wrap the job:
`let ok = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe { job.run() })).is_ok();` and
always send "done" (with `ok`). On a failure, mark that track as faulted (silence it and report
"<device> stopped working" through `problems`) instead of running it again. Do the same around the
jobs the audio thread runs itself. Add a test with a device that panics and assert `run` returns.

### - [ ] 2. Network Sync takes gossiped addresses without limit or check (Medium)

`src/netsync.rs:345`: every address in a received packet's peer list goes into `known`, and
`targets()` (`:433`) sends each message to every known address, five times a second, for 4.5 s
after it was last heard of. A packet may list up to 255 addresses (`n` is a byte, while `MAX_GOSSIP`
only limits what AbleCraft sends), and nothing limits how many packets or ids arrive. So any device
on the network can make AbleCraft send a steady stream of UDP to any addresses it names, including
on the internet, and grow `known` and `peers` without bound (`targets` is also quadratic in their
size). Network Sync is off by default (`src/prefs.rs:260`), so this matters once it is turned on.

**Fix:** in `Packet::decode`, refuse `n > MAX_GOSSIP`. Only keep gossiped addresses that are
private, link-local or loopback (`Ipv4Addr::is_private`, `is_link_local`, `is_loopback`), or in the
sender's own subnet. Cap `known` and `peers` (for example 32 each, dropping the oldest), and use a
`HashSet` in `targets`.

### - [ ] 3. A compressed Set or preset can unpack to any size (Medium)

`src/library.rs:115` (`read_maybe_gz`, used for `.als` Sets and `.adg`/`.adv` presets): the gzip
stream is unpacked with `read_to_string` and no limit. A small file (a few MB) built to unpack to
tens of GB makes AbleCraft use up the memory and be killed, which breaks the never-crash rule for
files downloaded from anywhere.

**Fix:** `GzDecoder::new(&raw[..]).take(LIMIT + 1).read_to_string(...)` with a limit such as
512 MB, and return "too big to open" when more than `LIMIT` bytes come out.

### - [x] 4. CI never runs the tests (Medium)

The workflows build the packages but never run `cargo test`, so the 322 tests (golden devices,
export formats, codecs, the stress tests) only run when someone remembers to.

**Fix:** done in this change: the Review workflow has a `tests` job running
`cargo test --release --offline --locked`, as `docs/CRAFT-LIBS-REFACTOR.md` describes for Linux.
First run: all pass.

### - [ ] 5. The worker pool allocates on the audio thread (Low)

`src/engine.rs:317`: `let mut mine = vec![];` is filled every block. An allocation on the audio
thread can wait on the memory allocator's lock.

**Fix:** keep a `Vec<DevJob>` in the pool (or in `Rt`) and `clear()` it each block, or run the
local jobs straight from the `jobs` slice by index (`k % (w + 1) == 0`) plus a small fixed array
for the ones a full queue sent back.

### - [ ] 6. Access tokens do not come from the system's random source (Low)

`src/mcp_live.rs:478` (`new_token`, also used for session ids) builds tokens from `RandomState`
hashes of the time and the process id. `RandomState`'s keys are random, so this is hard to guess in
practice, but it is not a cryptographic generator.

**Fix:** `getrandom::fill(&mut [0u8; 32])` and hex-encode it.

### - [ ] 7. A symbolic link in the MCP folder leads outside it (Low)

`src/mcp.rs:90` (`inside`) refuses `..`, absolute paths and drive letters, but a link inside the MCP
folder (`mixes -> /home/me`) still lets `open_set`, `save_set` and `export_audio` reach other
folders. Only someone who can already write to that folder can make such a link.

**Fix:** after joining, `canonicalize` the parent folder and check it `starts_with` the
canonicalized MCP folder; for a new file, check its parent, and refuse when the file itself is a
link (`symlink_metadata`).

### - [ ] 8. Anyone on the network can change tempo and start/stop (Info)

By design (as with Ableton Link) Network Sync has no pairing or password: with it on, any device on
the same network can set the tempo and, when Start/Stop Sync is on, start and stop the transport.

**Fix:** say so next to the Network Sync setting. If it matters later, add an optional shared
session name or key that packets must carry (an HMAC over the packet with the key).

### - [ ] 9. Clippy findings (Low)

The Review workflow's clippy run finds about 290 lints in the project's own code, all style:
`collapsible_if` 228, `needless_range_loop` 40, `type_complexity` 12, `too_many_arguments` 6 and a few single ones.
The one marked as a likely bug, `approx_constant` at `src/inst.rs:130`, is a false alarm: 0.6931472
is a coefficient of a `2^x` polynomial, not a mistyped `LN_2`; add `#[allow(clippy::approx_constant)]`
with a comment.

The full list with locations is in the issue "Automated review: fix list".
`cargo clippy --fix --allow-dirty` applies the mechanical ones; run the tests after.

### - [ ] 10. Dependencies: one advisory to fix, some to watch (Low)

From cargo audit (the issue "Automated review: fix list" keeps this current):

- **`url` 2.5.8, RUSTSEC-2026-0592:** a stack overflow in `Url::origin()` on nested `blob:` URLs.
  It comes in through `eframe` -> `egui-winit` -> `webbrowser` (opening links), so AbleCraft
  only meets it with URLs it opens itself. **Fix:** `cargo update -p url --precise 2.5.9`, then
  re-vendor (`cargo vendor` into `vendor/crates`, as the vendoring notes describe) and build with
  `--offline --locked`.
- **`pin-project-lite` 0.2.17 is yanked:** `cargo update -p pin-project-lite` with the same re-vendor.
- **Unmaintained** (`chrono`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive`): all come
  in through other libraries. Nothing to do now; replace them if their parent crates do.
