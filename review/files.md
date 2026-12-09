# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

### - [x] 118. Convert to MIDI puts notes at the wrong times on looped or warped clips (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)
- **Fixed:** 2026-12-08 14:07 UTC, on top of commit `394002a`. Convert to MIDI maps each frame back to its beat through the clip's warping (`beat_of_secs`), and converts one pass of what the clip plays: a slot clip to its End, an arrangement clip from where its play begins through its loop.

`src/convert.rs:185`: `per_frame = (b1-b0)/(f1-f0)` assumes beats map to audio frames in a straight
line, but `frame_at` stops at the end of the audio and warping is not linear. A 1-bar loop
stretched to 8 bars puts every hit 8 times later than in the audio.

**Fix:** map each frame back to beats through the clip's warp mapping; for looped clips convert
one pass and repeat it, or refuse them.

### - [x] 121. A SoundFont sample below 8 kHz plays too high and too fast (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)
- **Fixed:** 2026-12-06 20:55 UTC, on top of commit `d1496dd`. A SoundFont stretch is written at its own sample rate (only 0 is refused), so a sample below 8 kHz plays at its pitch and speed.
- **Note:** 2026-12-07 01:31 UTC. The SoundFont writer keeps the stretch's own rate, but `load_audio` reads any file below 8 kHz back as 8 kHz, so the sample still plays too high: see #479.
- **Fixed:** 2026-12-08 01:46 UTC, on top of commit `394002a`. The rest of it, with #479: a SoundFont's low-rate stretch, written at its own rate, is now read back at that rate too.

`src/sf2.rs:60`: `sample_rate: r.sample_rate.max(8000)` labels the original frames with a higher
rate, so a 4 kHz sample plays an octave high at double speed.

**Fix:** write the real rate (refuse only 0), or resample when raising it.

### - [x] 262. Locate Missing Samples still reaches network computers a Set names (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Locate Missing Samples looks in the sample's own folder only when it is on this computer.

`src/model.rs:2589`: `relink_missing` passes the sample's own parent folder as `dir` to `locate_sample`, which trusts `dir`, so `may_open` accepts a UNC path and the name search walks that share four folders deep. A Set naming `\\attacker\share\kick.wav` is refused on open, but File > Locate Missing Samples then opens the share and Windows sends the person's NTLM sign-in. Gets round the fix for #36 (see also #219).

**Fix:** pass the Set's own folder (or nothing) as `dir`, and skip any path where `library::is_network_path` is true unless it is inside one of the Places.

### - [x] 326. The count of samples on another computer can be wrong (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). Each refused path is listed once.
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Completed by #341.
- **Reopened:** 2026-12-04 12:39 UTC: the review of the fixes in `56a9cb3` found the fix incomplete, see #341
- **Note:** 2026-12-07 01:31 UTC. Each refused path is now counted once (`samples_on_another_computer_are_counted_right`, fails without it), but refusals from other threads in the same moment (SFZ loads, browser previews) still land in the same list.
- **Fixed:** 2026-12-08 02:33 UTC, on top of commit `394002a`. The rest of it: only the refused paths the opened Set names count for it (`refused_by_set`, by path or file name), so a refusal from another thread at the same moment isn't counted.

`src/library.rs:931`: `REFUSED` gets one entry per refusing `may_open` call, so a sample used by 10 clips counts 10 (up to the cap of 64), and refusals from other threads in the same window (SFZ loads through `par::map`, browser previews) count for this Set too. Example: a Set with one refused network loop used in 12 clips reports "12 sample(s) on another computer weren't opened".

**Fix:** keep the entries unique (a set) and count only refusals made by this load, e.g. by returning them from `reload_audio`.

### - [x] 479. Every sample file below 8 kHz is still read as 8 kHz, so it plays too high and too fast (#121 again) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-07 01:31 UTC, commit `d1496dd` (verifying the fixes, on the uncommitted tree)
- **Fixed:** 2026-12-08 01:46 UTC, on top of commit `394002a`. `load_audio` keeps a file's own rate however low (only 0 becomes 1), so a sample below 8 kHz plays at its pitch and speed.

`src/model.rs:453`: `load_audio` labels any decoded file with `sr.max(8000)`. The fix for #121 now writes a SoundFont's low-rate stretch at its own rate, but reading it back raises a 4 kHz WAV to 8 kHz, so it still plays an octave high at double speed; the same happens to any WAV, AIFF or FLAC below 8 kHz dropped in from the browser. Found by `two_rates_of_one_stretch_are_two_files`'s first version: a 4,000 Hz SoundFont sample came back at 8,000 Hz.

**Fix:** keep the file's own rate (refuse only 0, or floor at 1 Hz), as the SoundFont writer now does; then add a 4 kHz case to `sf2::tests`.

### - [x] 231. The SFZ cap of 1,024 settings per header lets about 2,047 through (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-07 01:41 UTC, in commit `b0988b6`.
- **Note:** 2026-12-07 UTC. Put back from the verified list: the fix was checked only by reading, which is not a test, CI run or try-out.

`src/sfz.rs:204`: while `cur.len() < 1024`, up to 1,024 more are added at once, so a header with 1,023 settings followed by 1,024 more ends with 2,047.

**Fix:** `take(1024 - cur.len())`.

### - [x] 236. Convert to New MIDI Track can put two instruments on one track (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Fixed:** 2026-12-07 01:41 UTC, in commit `b0988b6`.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.

`src/convert.rs:231`: `insert_track` has already applied the saved Default MIDI Track's devices, then `t.devices.push(dev)` adds the converter's instrument after them. With a default MIDI track holding an instrument and effects, Convert Drums gives that instrument and its effects followed by a Drum Synth, so two instruments play and the effects don't reach the new one.

**Fix:** replace any instrument on the new track, or put the converter's instrument first and remove the default's.

### - [x] 408. Opening a huge `.ablecraft` file can use up all memory (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)
- **Fixed:** 2026-12-07 01:41 UTC, in commit `b0988b6`.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.

`src/app.rs:6485`: `load_set` reads the whole file with `std::fs::read_to_string` and parses it with no size limit, while presets have a 512 MB limit (`src/library.rs:122`). A multi-GB file named .ablecraft, opened or dropped on the window, is read into a String and then into serde values.

**Fix:** check the file's size first, or read through `take(limit)`, and refuse anything past a sane limit with a clear message.

### - [x] 504. Convert Melody to MIDI hangs and fills memory on audio below 100 Hz sample rate (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:16 UTC, commit `0aa8013` (medium review of part 3, files)
- **Fixed:** 2026-12-09 11:14 UTC, on top of commit `289c039`. melody_notes steps at least a frame and windows at least two (rates under 100 Hz no longer loop for ever). Test a_very_low_rate_ends.

`src/convert.rs:63`: `hop = (sr * 0.01) as usize` is 0 when the rate is below 100 Hz, which `load_audio` now keeps (only 0 becomes 1); with hop 0, `(0..).map(|k| k * hop).take_while(|i| i + win <= x.len())` never ends and `collect` grows without limit. A WAV whose header says 50 Hz, put in a clip and converted, freezes the window until memory runs out.

**Fix:** `let hop = ((sr * 0.01) as usize).max(1)` and `win.max(2)`, or refuse rates below a few kHz in `convert_to_midi`.

### - [x] 506. A launch whose hand-over write fails takes the single-instance socket from the copy still running (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:16 UTC, commit `0aa8013` (medium review of part 3, files)
- **Fixed:** 2026-12-09 14:20 UTC, on top of commit `289c039`. A launch that reached the running AbleCraft but couldn't finish the hand-over runs beside it and opens its Sets itself; it never takes over the running copy's socket.

`src/single.rs:155`: in `claim_at`, when `Stream::connect` succeeds but `write_all`/`flush` fails, the code falls through to `ListenerOptions::try_overwrite(true)`, which on Linux and macOS unlinks the running copy's socket and binds a new one. If the running copy closes early (busy, or at its reader limit), the second launch gets EPIPE, replaces `ablecraft.sock` and runs as 'First': two windows, later Sets go to the newer one, and the first copy, which may hold unsaved work, can no longer be handed anything.

**Fix:** Take over only when the connect itself failed; when the write fails, retry once or return `Start::Beside` / `First(None)` without overwriting.

