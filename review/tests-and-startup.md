# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(44).md`](../ISSUES(44).md).

### - [x] 183. After a plug-in was loaded, a window error is lost and the exit code is 0 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. A window error is logged before the exit, the log and printed output are flushed in `finish_without_teardown`, and the exit code is 1 on error.

`src/main.rs:304`: `finish_without_teardown()` ends the process with code 0 before `run_native`'s
result is returned or logged, and buffered log lines can be lost.

**Fix:** log the error and flush the logger first, and use a non-zero code on error.

### - [x] 439. The command-line modes can hang on exit after loading a hosted plug-in (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. `--export`, `--mcp`, `--make-demo`, `--make-demo3`, `--stress`, `--profile` and `--bench` end through `plugins::finish`, which releases the hosts and ends without the DLL detach when a plug-in was loaded.

`src/main.rs:150`: `--export`, `--mcp`, `--stress`, `--profile` and `--bench` return (or `exit`) before `plugins::shutdown_hosting()` / `finish_without_teardown()`, which the comment at :305 says are needed because some plug-ins deadlock in their DLL detach code. `ablecraft song.ablecraft --export out.wav` on a Set with such a VST3 renders the file and then never exits.

**Fix:** run the same shutdown, and `finish_without_teardown` when `hosted_loaded()`, before every early return.

### - [ ] 638. The stress report's "Wait before" no longer times freeing the old Set (#299's test) (Low)

- **Status:** Open
- **Found:** 2026-12-16 19:31 UTC, commit `1b8de96` (medium review asked for of all parts)

`src/stress.rs:418`: `sync_wait_seen` takes `let prev = rt.song.clone()` before each timed sync, which keeps a second `Arc` to the engine's Set. The `drop(old)` inside `rt.sync` then only lowers a reference count and the real free happens outside the timing, even when `sync_wait` passes its do-nothing observer. Example: on the giant Set the "before" sync took about 27 ms because it copied and freed the Set inside the engine lock; now the free leaves the timed region, so "before" reads much lower and the before/now comparison understates the gain.

**Fix:** take the snapshot only when an observer needs it, or copy just the value being checked (such as `rt.song.tracks[0].volume_db`) instead of cloning the `Arc`.
