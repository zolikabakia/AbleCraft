# AbleCraft code review

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`).
The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Two lists are kept:

- **This file and `review/`:** findings from reading the code, with a fix for each. This file has
  the rules and the Work list, one row per finding; each finding's full write-up is in its
  category's file under `review/`.
- **The issues "Automated review: fix list (&lt;branch&gt;)":** one per branch, rewritten on every push
  to that branch by the Review workflow (`.github/workflows/review.yml`): clippy lints in the
  project's own code, known security holes in its dependencies (cargo audit) and the test run.
  The same report is on each run's summary page. A deleted branch's issue is closed.

Overall the code is careful: the MCP server bounds every read and checks Host, Origin and a token,
MCP file access is confined to its folder, Network Sync packets are length-checked and their
numbers validated, and the screen reads meters without taking the audio lock. The findings in
the Work list are about failure paths, limits and the build pipeline.

## Instructions for code reviews

Every code review of this project (`/code-review`, a full read of a part, or a review by hand)
ends with **all of its findings written into this file and `review/`**, so they can be worked
on later. A
finding that is only in a chat, a pull request comment or a log does not count as recorded.

1. **Scope.** AbleCraft's own code: `src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`.
   Not `vendor/`. Read the files in full when asked for a full review, not only the latest changes.
2. **Report everything.** Run `/code-review` with `--max-findings all`, so no finding is cut by
   the default limit of 10.
3. **Known findings.** Before adding one, look for it in the Work list, and search `review/` for
   its file and line. If it is already there,
   don't add it again: update its **Re-checked** line (date, and "still present" or what changed).
   If it is gone from the code, set its status to "Fixed, not yet verified" with the date seen.
4. **New findings.** Each one gets:
   - the next free number (numbers are never reused or changed);
   - a row in the **Work list** below, under its category, with the higher priorities first;
   - a section in its category's file under `review/` (listed under the Work list), in this form:

     ```
     ### - [ ] N. What goes wrong, in a few words (Priority)

     - **Status:** Open
     - **Found:** YYYY-MM-DD HH:MM UTC, commit `abc1234` (which review)

     `src/file.rs:123`: what goes wrong, why, and a concrete example of it happening.

     **Fix:** what to change.
     ```
   A category that does not exist yet gets a new file in `review/` and a line in that list.
5. **Priority.** **High:** a crash, lost or damaged work, a security hole, or audio failing in
   normal use. **Medium:** a wrong result, dropouts or a freeze in a plausible case. **Low:** an
   edge case, a slow path or tidying. **Info:** by design, worth knowing.
6. **A review only reads.** It changes no code. A fix is its own change, asked for separately;
   when it goes in, tick the box, set **Fixed** with the date, and later **Verified** (see below).
7. **Update the progress table** when a part of the full review is done (date, commit, numbers).
8. **Commit REVIEW.md and `review/` on a branch and open a pull request**; never push straight
   to `main`. Reviews read this file from `main`, so merge it before the next review.
9. **Keep this file short.** Reviews read only its first 150 KB, so full write-ups go in
   `review/`, never here; this file holds the rules, the progress and one Work list row per finding.

Project rules every review checks:

- A file from anywhere (a Set, preset, sample, SoundFont, SFZ, MIDI file) must never crash
  AbleCraft, hang it, or make it use up memory or disk.
- The audio thread never allocates, locks for long, waits, does file or network work, or panics.
- NaN and infinite values never reach the engine, the mix or a saved Set.
- Every change to the Set goes through Undo; ids stay unique and references follow inserts and
  deletes.
- Input from the network, MCP, MIDI or the command line is untrusted: limit sizes, counts and
  ranges.

What to look for in each area:

| Area | Look for |
|---|---|
| Audio engine | Allocation, locks, waiting or panics on the audio thread; data races; NaN, overflow, denormals, division by zero; unsafe code that isn't sound; loop and timing edges |
| Network, MCP, MIDI | Untrusted packets and requests: sign-in, Host/Origin, size and count limits, paths and links; damaged or huge MIDI data; plug-in loading; running commands |
| Files | Damaged, truncated or hostile files; huge sizes and counts; overflow and indexing; paths, network paths and links; half-written files losing a Set (write to a temporary file, then rename); export correctness |
| Instruments and effects | Work in `process` and `set_param` (both run on the audio thread); zero lengths and sample rates; NaN in feedback and filters; sample-rate changes; notes that never end; out-of-range settings |
| Song model and editing | Undo restoring exactly; stale ids and indices after inserting, deleting or moving; what `Song::fix` repairs; clip and note maths at zero, negative, NaN and huge values |
| Interface | Crashes from stale selections and non-ASCII text; NaN in drawing; loops sized by user data; disk, big copies or the engine lock every frame; edits that skip Undo |
| Tests and startup | Tests that cannot fail or fail at random; missing tests for known findings; command-line and startup errors |
| Build and CI | Workflows building twice or publishing mixed builds; permissions; signing; error reporting |

## How findings are tracked

Every finding keeps its number for good (new ones get the next number) and has these dates,
all in UTC:

- **Found:** when the finding was made, and at which commit.
- **Fixed:** when the fix went in. Tick the box (`- [x]`) at the same time.
- **Verified:** when the fix was checked and works (a passing CI run, a test, or a try-out on the
  platform it is about). Until then the status is "Fixed, not yet verified".
- **Re-checked:** for open findings, the last time a review saw the problem still in the code.

Status is one of **Open**, **Fixed, not yet verified** and **Verified**.

## Full review of `src/`: order and progress

`src/` (about 69,800 lines in 80 files) is read in full, one part at a time, in this order. The
order is by how much harm a bug can do: the audio engine first (dropouts, freezes, lost notes),
then everything that takes input from outside (the network, files from anywhere), and the
interface last (its bugs mostly look wrong rather than lose work).

Each part is done as the instructions above say: every line read as it is on `main`, findings
written into this file, and the part's row below filled in. To review a part again, use the same
files and the checklist for its area.

| Part | Area | Files | Lines | Done | Findings |
|---|---|---|---|---|---|
| 1 | Audio engine | `engine`, `par`, `oversample`, `dsp_common`, `fft` | ~8,600 | 2026-12-03 13:10 UTC, `98281ca` | #17–25; #1, #5 still present. Second pass 2026-12-04 05:05 UTC, `3c2e5d3`: #203–217; #1, #5, #17–25 still present |
| 2 | Network, MCP, MIDI | `netsync`, `mcp`, `mcp_live`, `midi_in`, `midi_out`, `midifile`, `mpe`, `surface`, `control`, `plugins`, `command_run`, `commands` | ~5,700 | 2026-12-03 13:18 UTC, `98281ca` | #26–33; #2, #6, #7, #8 still present. Second pass 2026-12-04 05:02 UTC, `3c2e5d3`: #192–202; #2, #6–8, #26–33 still present |
| 3 | Files: open, import, export | `als`, `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `convert`, `stems`, `mp3enc`, `files`, `filedlg`, `places`, `prefs`, `single` | ~7,100 | 2026-12-03 13:23 UTC, `98281ca` | #34–43; #3 still present. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #113–126; #36 wider. Third pass 2026-12-04 06:23 UTC, `53c9200`: #232–243 |
| 4 | Instruments and effects | `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`, `transform` | ~11,200 | 2026-12-03 13:28 UTC, `98281ca` | #44–53. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #127–145. Third pass 2026-12-04 06:23 UTC, `53c9200`: #244–257 |
| 5 | Song model and editing | `model`, `editops`, `selkeep`, `actions`, `follow`, `demo`, `demo_song3` | ~7,400 | 2026-12-03 13:32 UTC, `98281ca` | #54–64 (#64 is in `app.rs`, seen in passing). Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #146–155. Third pass 2026-12-04 06:30 UTC, `53c9200`: #262–276 |
| 6a | Interface: main views | `app`, `arrange`, `session`, `detail` | ~15,500 | 2026-12-03 13:38 UTC, `98281ca` | #65–72; #56 and #64 confirmed. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #156–165; #67, #82 wider. Third pass 2026-12-04 06:27 UTC, `53c9200`: #258–261 (read by risk rather than every line); full re-read 2026-12-04 06:42 UTC, `53c9200`: #277–288 |
| 6b | Interface: panels and dialogs | `browser`, `clippanel`, `controlbar`, `craftdlg`, `craftui`, `device_about`, `device_modes`, `devview`, `dialogs`, `docs`, `glkeep`, `grainview`, `help`, `icons`, `kitview`, `menubar`, `menus`, `rackview`, `theme`, `widgets`, `zoneview` | ~13,500 | 2026-12-03 13:43 UTC, `98281ca` | #73–82. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #166–179. Third pass 2026-12-04 06:42 UTC, `53c9200`: #289–297 |
| 7 | Tests and the rest | the test modules in `engine.rs` (from line 5399, skipped in part 1), `golden`, `stress`, `codec_tests`, `bench`, `main`, `build.rs` and the golden data in `tests/` (every other file in `src/` is in a part above) | ~5,000 | 2026-12-03 13:47 UTC, `98281ca` | #83–96. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #180–191; #90 wider. Third pass 2026-12-04 06:42 UTC, `53c9200`: #298–304 |
| 8 | Tools, build scripts and workflows | `tools/`, `build-linux.sh`, `.github/` | ~1,500 | 2026-12-03 14:03 UTC, `cf199d9` | #97–112; #14–16 still present, #11–13 fixed in the code. Third pass 2026-12-04 06:42 UTC, `53c9200`: #305–315; #14–16 and #97–112 still present |

The full read of `src/` was finished on 2026-12-03 at 13:47 UTC, at commit `98281ca`: 80 new
findings (#17–96), and every earlier open finding re-checked and still present.

The first pass reported at most 10 findings per part, and parts 3–7 reached that limit, so they
were read again in full with `--max-findings all` on 2026-12-03 at 14:25 UTC, at commit `bfb3e93`:
79 more findings (#113–191), with #36, #67, #82 and #90 found to reach further. Parts 1 and 2
returned fewer than 10, but were read again with no limit as well, since the instructions now
ask for it, on 2026-12-04 at commit `3c2e5d3`: part 2 at 05:02 UTC, 11 more findings (#192–202),
and part 1 at 05:05 UTC, 15 more (#203–217). Part 8 was read with no limit from the start.

The fixes for 36 findings (commit `686a37a`, merged in pull request #7) were reviewed on
2026-12-04 at 06:00 UTC, at commit `f42c86a`: 14 new findings (#218–231), five of them gaps in
those fixes, so #1, #36, #38, #58 and #204 are marked "Fixed in part".

A third round, parts 3 to 8, ran on 2026-12-04 from 06:23 to 06:42 UTC at commit `53c9200`
(parts 1 and 2 had their no-limit pass that morning): 84 new findings, #232–315. Its first read of
part 6a went by risk, so 6a was read again in full.

The fixes for 16 findings from the third round (commit `7cc2736`, on `main`) were reviewed on
2026-12-04 at 11:50 UTC with `--max-findings all`: 14 new findings (#316–329), two of them gaps in
those fixes, so #65 and #225 are marked "Fixed in part".

The fixes in commit `56a9cb3` (on `main`) were reviewed on 2026-12-04 at 12:39 UTC with
`--max-findings all`: 12 new findings (#330–341). Five fixes did not work or brought a problem back, so
#223, #261, #318, #319, #321, #326 and #327 are marked "Fixed in part".

From here on, reviews are targeted, not full passes. On 2026-12-04 at 14:34 UTC, at commit `9fdf8f8`,
`engine.rs` (by risk: device sync, clip following, the loop, panic guards, the render pass, reopening
the output) and `als.rs` (in full, without its tests) were reviewed with `--max-findings all`: 9 new
findings (#343–351); #227 and #225 are marked "Fixed in part"; #205, #240, #330, #332, #333 and
#338 still present; #221's fix checked and in place (`src/engine.rs:2699`).

The fixes in commit `d4ce62c` (on `main`) were reviewed on 2026-12-04 at 18:59 UTC with
`--max-findings all` (`src/` only; most of the change is clippy rewriting): 8 new findings (#352–359);
#330, #333, #335, #345 and #349 are marked "Fixed in part"; the totals were recounted and #204
brought in line with #220.

On 2026-12-05 at 12:33 UTC, at commit `db0b913`, the code that takes outside input (`mcp.rs`, `mcp_live.rs`,
`netsync.rs`, `midi_in.rs`, `plugins.rs`) was reviewed in full with `--max-findings all`: 10 new
findings (#360–369); #2, #6–8, #27, #29, #31, #33 and #192–196 still present.

On 2026-12-05 at 12:55 UTC, at commit `db0b913`, the file loaders (`library.rs`, `sf2.rs`, `sfz.rs`,
`multisamp.rs`, `drumsamp.rs`, `midifile.rs`, `convert.rs`, `stems.rs`) were reviewed in full with
`--max-findings all`: 10 new findings (#370–379); #41–43, #118, #120, #121, #231–239, #241 and #242
still present.

On 2026-12-05 at 13:01 UTC, at commit `db0b913`, the song model and editing code (`selkeep.rs`, `actions.rs`,
`editops.rs` in full, `model.rs` by risk) was reviewed with `--max-findings all`: 9 new findings
(#380–388); #56 is marked "Fixed in part"; #59, #62, #63, #147, #153, #154, #265, #272, #275, #276
and #283 still present.

On 2026-12-05 at 13:13 UTC, at commit `db0b913`, instruments and effects (`inst.rs`, `inst/duo.rs`, `grain.rs`,
`fx.rs`–`fx5.rs`, `fx_sweep.rs`, `cycleblend.rs`, `convo.rs`) were reviewed in full with `--max-findings all`:
11 new findings (#389–399); the open findings among #44–53, #127–145 and #244–257 still present.

On 2026-12-05 at 13:19 UTC, at commit `db0b913`, the main interface views (`app.rs`, `arrange.rs`, `session.rs`,
`detail.rs`) were reviewed by risk with `--max-findings all`: 15 new findings (#400–414); the open
findings among #70, #72, #159–162, #187 and #284 still present.

On 2026-12-05 at 13:27 UTC, at commit `db0b913`, the interface panels and dialogs (`browser`, `clippanel`,
`controlbar`, `dialogs`, `devview`, `rackview`, `kitview`, `grainview`, `zoneview`, `menus`, `widgets`)
were reviewed in full with `--max-findings all`: 12 new findings (#415–426); the open findings among
#75, #77–79, #167, #168, #170, #174, #179, #289, #290 and #295–297 still present.

On 2026-12-05 at 14:19 UTC, at commit `db0b913`, part 8 (`.github/workflows/`, `build-linux.sh` and
the packaging and clean-up scripts in `tools/`) was reviewed in full with `--max-findings all`:
10 new findings (#427–436).

On 2026-12-05 at 14:21 UTC, at commit `db0b913`, the rest of part 2 (`command_run`, `commands`, `control`,
`surface`, `midi_out`, `mpe`) with `main.rs` and `build.rs` was reviewed in full with `--max-findings all`:
15 new findings (#437–451); the open findings among #30, #32, #87, #88, #92, #183, #185, #186, #188, #197,
#201, #229, #281, #300 and #301 still present.

On 2026-12-05 at 14:26 UTC, at commit `db0b913`, part 7's test and benchmark files (`golden`, `stress`,
`codec_tests`, `bench`) were reviewed in full with `--max-findings all`: 5 new findings (#452–456); the
open findings among #91, #93, #95, #180, #182, #184, #189, #190, #298, #299 and #302–304 still present.
With this, every part of the order has had a targeted review on 2026-12-05 (part 7's engine tests excepted).

Each part is one careful read, not a proof: findings come from reading the code, not running it,
until a test shows them.

## Work list

Every finding, by category and then priority. Work from the top of a category, or pick all the
**High** ones first; open the finding's section in its category's file (listed at the end) for where it is and how
to fix it. When a
fix goes in, fill in **Fixed** here and in its section, and tick its box; fill in **Verified** once
it is checked. On 2026-12-05 the list holds 33 High, 205 Medium and 216 Low findings
and 2 Info: 342 open, 6 fixed in part, 70 fixed and not yet verified, 38 verified.

| # | Category | Priority | Finding | Status | Found | Fixed | Verified |
|---|---|---|---|---|---|---|---|
| 1 | Audio engine | High | A panic in a worker thread freezes the audio thread for good | Verified | 2026-12-03 02:32 | 2026-12-04 12:23 | 2026-12-04 12:23 |
| 5 | Audio engine | Low | The worker pool allocates on the audio thread every block | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-04 05:42 |  |
| 17 | Audio engine | High | The arrangement loop drops notes on its first beat | Verified | 2026-12-03 13:10 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 204 | Audio engine | High | Recording plays at the wrong speed and pitch when input and output rates differ | Fixed, not yet verified | 2026-12-04 05:05 | 2026-12-04 07:33 |  |
| 227 | Audio engine | High | Device code outside the worker pool is still not guarded against panics | Verified | 2026-12-04 06:00 | 2026-12-04 15:43 | 2026-12-04 15:43 |
| 18 | Audio engine | Medium | Long recordings reallocate the take on the audio thread | Open | 2026-12-03 13:10 | | |
| 20 | Audio engine | Medium | Many more allocations on the audio thread every block | Open | 2026-12-03 13:10 | | |
| 21 | Audio engine | Medium | The output waits on a lock shared with the input callback | Open | 2026-12-03 13:10 | | |
| 22 | Audio engine | Medium | An Arpeggiator switched off and on keeps released keys and bursts notes | Open | 2026-12-03 13:10 | | |
| 203 | Audio engine | Medium | A delay or reverb can switch itself off before its echo comes out | Open | 2026-12-04 05:05 | | |
| 205 | Audio engine | Medium | Reopening the output at another sample rate drops MIDI out, chase and plug-in state | Open | 2026-12-04 05:05 | | |
| 206 | Audio engine | Medium | Notes hang when a pitch-changing MIDI effect changes while a key is held | Open | 2026-12-04 05:05 | | |
| 207 | Audio engine | Medium | Deleting or reordering a rack chain rebuilds the later chains' devices under the audio lock | Open | 2026-12-04 05:05 | | |
| 208 | Audio engine | Medium | Export, freeze and bounce are cut short or padded when the Set has a tempo lane | Open | 2026-12-04 05:05 | | |
| 209 | Audio engine | Medium | Automation and modulators on a return track's devices do nothing | Open | 2026-12-04 05:05 | | |
| 210 | Audio engine | Medium | An Arpeggiator Gate above 100 % makes repeated notes shorter | Open | 2026-12-04 05:05 | | |
| 211 | Audio engine | Medium | MIDI Echo sends note-offs for echoes that never sounded, cutting later notes | Open | 2026-12-04 05:05 | | |
| 212 | Audio engine | Medium | Devices on the Main track get automation late, no modulators and no sidechain | Open | 2026-12-04 05:05 | | |
| 213 | Audio engine | Medium | Muting a chain in a MIDI Effect Rack while notes play leaves notes hanging | Open | 2026-12-04 05:05 | | |
| 220 | Audio engine | Medium | After the output device changes rate, recording runs at the wrong speed again | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 07:33 |  |
| 221 | Audio engine | Medium | Starting just past the loop end fires up to a beat of notes at once | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 07:33 |  |
| 225 | Audio engine | Medium | A device that panics every block panics hundreds of times a second, and nobody is told | Verified | 2026-12-04 06:00 | 2026-12-04 15:43 | 2026-12-04 15:43 |
| 316 | Audio engine | Medium | A device inside a rack chain that panics is never switched off | Verified | 2026-12-04 11:50 | 2026-12-04 12:23 | 2026-12-04 12:23 |
| 319 | Audio engine | Medium | A slower tempo just past the loop end can still skip the loop's first note | Verified | 2026-12-04 11:50 | 2026-12-04 15:43 | 2026-12-04 15:43 |
| 330 | Audio engine | Medium | The fix for #319 never takes effect: the loop-end flag is cleared before the wrap | Fixed in part, see #353 | 2026-12-04 12:39 | 2026-12-04 15:43 | |
| 332 | Audio engine | Medium | A playing clip stops when a copy with the same id is added before it | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 343 | Audio engine | Medium | An instrument that panics on a note or a modulator update is never switched off | Verified | 2026-12-04 14:34 | 2026-12-04 15:43 | 2026-12-04 15:43 |
| 344 | Audio engine | Medium | Switching off a crashed device can crash the interface | Fixed, not yet verified | 2026-12-04 14:34 | 2026-12-04 15:43 |  |
| 346 | Audio engine | Medium | After the output device changes rate, the Groove Pool is applied twice | Fixed, not yet verified | 2026-12-04 14:34 | 2026-12-04 15:43 |  |
| 353 | Audio engine | Medium | The loop-end flag can outlive its block and fire a burst of notes on a later wrap | Open | 2026-12-04 18:59 | | |
| 19 | Audio engine | Low | The worker threads are started on the audio thread | Open | 2026-12-03 13:10 | | |
| 23 | Audio engine | Low | Launching a scene with a tempo clones the whole Set under the lock | Open | 2026-12-03 13:10 | | |
| 24 | Audio engine | Low | A Hi-Quality effect on a wider bus allocates on the audio thread | Open | 2026-12-03 13:10 | | |
| 25 | Audio engine | Low | The FFT quietly takes a lock, or skips the transform, on bad input | Open | 2026-12-03 13:10 | | |
| 214 | Audio engine | Low | Changing a track's MIDI To port during a note leaves it stuck on the old synth | Open | 2026-12-04 05:05 | | |
| 215 | Audio engine | Low | Launching a scene also launches deactivated clips | Open | 2026-12-04 05:05 | | |
| 216 | Audio engine | Low | A return track's sends to other returns are silently dropped | Open | 2026-12-04 05:05 | | |
| 217 | Audio engine | Low | Exporting the loop range leaves out notes that began before the loop | Open | 2026-12-04 05:05 | | |
| 338 | Audio engine | Low | Syncing the engine searches the old track list once per track, under the lock | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 345 | Audio engine | Low | A crashed device still counts its latency, so its track is out of time | Fixed in part, see #358 | 2026-12-04 14:34 | 2026-12-04 15:43 | |
| 350 | Audio engine | Low | Play can start a clip that was deactivated while the transport was stopped | Fixed, not yet verified | 2026-12-04 14:34 | 2026-12-04 15:43 |  |
| 355 | Audio engine | Low | A different clip with the same name, length and note count takes over the playing one mid-clip | Open | 2026-12-04 18:59 | | |
| 357 | Audio engine | Low | A device whose `reset()` keeps panicking is retried on every edit, uncounted | Open | 2026-12-04 18:59 | | |
| 358 | Audio engine | Low | A crashed rack keeps running while Delay Compensation counts it as 0 | Open | 2026-12-04 18:59 | | |
| 2 | Security and network | Medium | Network Sync takes gossiped addresses without limit or check | Open | 2026-12-03 02:32 | | |
| 361 | Security and network | Medium | Nothing limits how many devices or notes an assistant adds in one call | Open | 2026-12-05 12:33 | | |
| 362 | Security and network | Medium | A device an assistant adds to a frozen track is lost at Unfreeze | Open | 2026-12-05 12:33 | | |
| 364 | Security and network | Medium | `map_modulator` maps to the wrong control on a plug-in with more than 256 parameters | Open | 2026-12-05 12:33 | | |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Open | 2026-12-03 02:32 | | |
| 7 | Security and network | Low | A symbolic link in the MCP folder leads outside it | Open | 2026-12-03 02:32 | | |
| 365 | Security and network | Low | MCP tools count bars from 1 in `live_state` and from 0 everywhere else | Open | 2026-12-05 12:33 | | |
| 366 | Security and network | Low | An MCP export that outlasts the HTTP wait keeps rendering and blocks every later export | Open | 2026-12-05 12:33 | | |
| 367 | Security and network | Low | `set_tempo_key` turns any scale word other than 'minor' into major | Open | 2026-12-05 12:33 | | |
| 368 | Security and network | Low | Network Sync shows as on with no error when its thread cannot start | Open | 2026-12-05 12:33 | | |
| 446 | Security and network | Low | `app.command` answers 'unknown command' for commands that exist but can't run here | Open | 2026-12-05 14:21 | | |
| 8 | Security and network | Info | Anyone on the network can change tempo and start/stop | Open | 2026-12-03 02:32 | | |
| 26 | Security and network | High | One forged Network Sync packet stops playback | Verified | 2026-12-03 13:18 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 27 | Security and network | Medium | One packet freezes the session's tempo for good | Open | 2026-12-03 13:18 | | |
| 29 | Security and network | Medium | A stream of UDP packets stops Network Sync from sending | Open | 2026-12-03 13:18 | | |
| 192 | Security and network | Medium | A copy joining Network Sync can switch the session to its own tempo | Open | 2026-12-04 05:02 | | |
| 193 | Security and network | Medium | Copies with different time signatures never get in step and keep nudging each other's speed | Open | 2026-12-04 05:02 | | |
| 194 | Security and network | Medium | An assistant can put instruments and MIDI effects where the interface would not | Open | 2026-12-04 05:02 | | |
| 195 | Security and network | Medium | In live mode, an assistant's `save_set` saves hosted plug-ins at their last-saved patch | Open | 2026-12-04 05:02 | | |
| 196 | Security and network | Medium | An assistant's `export_audio` starts hosted plug-ins off the UI thread, with stale state | Open | 2026-12-04 05:02 | | |
| 31 | Security and network | Low | The MCP server accepts `Origin: null` and a missing Host | Open | 2026-12-03 13:18 | | |
| 32 | Security and network | Low | A link in the Automation folder lets screenshots be written outside it | Open | 2026-12-03 13:18 | | |
| 125 | Security and network | Low | The single-instance listener can be stalled or made to use up memory | Open | 2026-12-03 14:25 | | |
| 126 | Security and network | Low | On Windows, another user can take over AbleCraft's hand-over pipe | Open | 2026-12-03 14:25 | | |
| 199 | Security and network | Low | At the Edit level an assistant can record from the microphone, which the permission text does not say | Open | 2026-12-04 05:02 | | |
| 200 | Security and network | Low | The Allow window describes `file.new` as writing a file, but it replaces the open Set | Open | 2026-12-04 05:02 | | |
| 201 | Security and network | Low | An assistant can still focus the browser search box through `navigate.browser` | Open | 2026-12-04 05:02 | | |
| 30 | MIDI | Medium | Sending MIDI out can stall the audio thread, and its queue has no limit | Open | 2026-12-03 13:18 | | |
| 360 | MIDI | Medium | With EXT sync on, an external MIDI Start, Stop or Continue waits for the next redraw | Open | 2026-12-05 12:33 | | |
| 416 | MIDI | Medium | On Windows, Rescan MIDI Inputs drops every keyboard that was already connected | Open | 2026-12-05 13:27 | | |
| 438 | MIDI | Medium | Quitting or turning the audio engine off leaves notes sounding on an external synth | Open | 2026-12-05 14:21 | | |
| 369 | MIDI | Low | A MIDI port plugged in while the inputs open can be opened twice or skipped | Open | 2026-12-05 12:33 | | |
| 444 | MIDI | Low | If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none | Open | 2026-12-05 14:21 | | |
| 28 | Interface | Medium | A clip with a huge length freezes the window | Fixed, not yet verified | 2026-12-03 13:18 | 2026-12-04 07:33 |  |
| 363 | Interface | Medium | The first plug-in folder change of a session rescans the old folders | Open | 2026-12-05 12:33 | | |
| 402 | Interface | Medium | Cut on a Shift-selected block of clip slots copies one clip but deletes them all | Open | 2026-12-05 13:19 | | |
| 404 | Interface | Medium | Ungroup on a rack can stack several instruments on one track and drops the chain mix and macros | Open | 2026-12-05 13:19 | | |
| 415 | Interface | Medium | View > Zoom In makes the interface smaller on a display scaled above 100 % | Open | 2026-12-05 13:27 | | |
| 417 | Interface | Medium | Expand All Folders leaves nested folders closed | Open | 2026-12-05 13:27 | | |
| 418 | Interface | Medium | The metronome's '1 Bar' rhythm keeps the bar length from when it was picked | Open | 2026-12-05 13:27 | | |
| 419 | Interface | Medium | Files added to a Places folder never appear until AbleCraft restarts | Open | 2026-12-05 13:27 | | |
| 33 | Interface | Low | Settings > MCP can crash on a hand-edited token | Open | 2026-12-03 13:18 | | |
| 68 | Interface | High | Every save and autosave holds the audio lock while plug-ins give their state | Fixed, not yet verified | 2026-12-03 13:38 | 2026-12-04 05:42 |  |
| 65 | Interface | Medium | Deleting or inserting a scene while clips play switches tracks to other clips | Verified | 2026-12-03 13:38 | 2026-12-04 12:23 | 2026-12-04 12:23 |
| 66 | Interface | Medium | The note editor copies the whole Set every frame when folded to the scale | Open | 2026-12-03 13:38 | | |
| 67 | Interface | Medium | A very long note or clip freezes the editors | Fixed, not yet verified | 2026-12-03 13:38 | 2026-12-04 07:33 |  |
| 69 | Interface | Medium | Capture Scene's copies share ids with the originals, so edits hit the wrong clip | Fixed, not yet verified | 2026-12-03 13:38 | 2026-12-04 07:33 |  |
| 70 | Interface | Low | Hot-swap can put an instrument on an audio track, or a second one on a MIDI track | Open | 2026-12-03 13:38 | | |
| 71 | Interface | Low | Dragging a track header in Session View ignores groups | Open | 2026-12-03 13:38 | | |
| 72 | Interface | Low | Deleting a device leaves its automation lanes and modulator targets behind | Open | 2026-12-03 13:38 | | |
| 73 | Interface | Medium | Typing "nan" as the tempo sets a NaN tempo | Fixed, not yet verified | 2026-12-03 13:43 | 2026-12-04 05:42 |  |
| 74 | Interface | Medium | Extract Chain on a return or main track deletes the chain | Fixed, not yet verified | 2026-12-03 13:43 | 2026-12-04 07:33 |  |
| 75 | Interface | Medium | The browser reads folders from disk every frame in Current Project and User Library | Open | 2026-12-03 13:43 | | |
| 79 | Interface | Medium | A rack's Auto Select fills the undo history while you play | Open | 2026-12-03 13:43 | | |
| 76 | Interface | Low | Show Similar Files freezes the window while it analyses every sample | Open | 2026-12-03 13:43 | | |
| 77 | Interface | Low | The Groove chooser reads every groove file every frame while open | Open | 2026-12-03 13:43 | | |
| 78 | Interface | Low | The Date Modified column asks the disk for every file's date every frame | Open | 2026-12-03 13:43 | | |
| 80 | Interface | Low | A very short fader jumps to +6 dB when pressed | Open | 2026-12-03 13:43 | | |
| 81 | Interface | Low | The Rename dialog can rename the wrong clip or track if the Set changes | Open | 2026-12-03 13:43 | | |
| 82 | Interface | Low | The interface takes the engine lock every frame to read the sample rate | Open | 2026-12-03 13:43 | | |
| 156 | Interface | High | Dragging the loop brace's start handle can crash AbleCraft | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 157 | Interface | High | Cut with notes selected can delete the whole clip | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 158 | Interface | High | Dropping a Set file on the window throws away unsaved changes | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 166 | Interface | High | Locate Missing Samples skips Undo and the save prompt | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 258 | Interface | High | Saving erases the stored state of a hosted plug-in that isn't running here | Fixed, not yet verified | 2026-12-04 06:27 | 2026-12-04 07:33 |  |
| 259 | Interface | High | Dragging a clip envelope's last point can crash AbleCraft | Fixed, not yet verified | 2026-12-04 06:27 | 2026-12-04 07:33 |  |
| 260 | Interface | High | Dragging an automation point crashes on a Set with points out of order or NaN | Fixed, not yet verified | 2026-12-04 06:27 | 2026-12-04 07:33 |  |
| 277 | Interface | High | Delete or Cut from an arrangement clip's menu crashes AbleCraft | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 278 | Interface | High | Deleting or ungrouping a track from Session View's name plate crashes AbleCraft | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 279 | Interface | High | Deleting a scene from its menu crashes AbleCraft when a row below is visible | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 280 | Interface | High | Deleting a locator or time signature change from its menu crashes AbleCraft | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 159 | Interface | Medium | Cut on a group track loses the tracks inside it | Open | 2026-12-03 14:25 | | |
| 160 | Interface | Medium | Unfreezing after scene edits puts clips in the wrong scenes | Open | 2026-12-03 14:25 | | |
| 161 | Interface | Medium | Moving an arrangement clip sweeps up automation it passes over | Open | 2026-12-03 14:25 | | |
| 162 | Interface | Medium | A clip dropped or pasted onto a group or frozen track disappears | Open | 2026-12-03 14:25 | | |
| 163 | Interface | Medium | Hot-swap stays on after another Set is opened | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 07:33 |  |
| 164 | Interface | Medium | Import Audio with several files keeps only the last | Open | 2026-12-03 14:25 | | |
| 167 | Interface | Medium | Settings > Audio lists the system's inputs every frame | Open | 2026-12-03 14:25 | | |
| 168 | Interface | Medium | The browser does work that grows with the square of the list, every frame | Open | 2026-12-03 14:25 | | |
| 169 | Interface | Medium | Arpeggiate on a very long note hangs or runs out of memory | Open | 2026-12-03 14:25 | | |
| 170 | Interface | Medium | Rack macro mappings move to the wrong chain or device | Open | 2026-12-03 14:25 | | |
| 171 | Interface | Medium | Stretch ×2 or /2 leaves the loop and markers behind | Open | 2026-12-03 14:25 | | |
| 172 | Interface | Medium | Duplicate Loop ignores the loop start | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 07:33 |  |
| 173 | Interface | Medium | Collect All and Save collects nothing | Open | 2026-12-03 14:25 | | |
| 261 | Interface | Medium | Edit > Delete from the menu deletes the whole clip while notes are selected | Fixed, not yet verified | 2026-12-04 06:27 | 2026-12-04 15:43 |  |
| 281 | Interface | Medium | MIDI clock, mapped knobs and control surfaces flood the undo history | Open | 2026-12-04 06:42 | | |
| 282 | Interface | Medium | An effect dropped onto a frozen track is lost at Unfreeze | Open | 2026-12-04 06:42 | | |
| 283 | Interface | Medium | Clicking the beat ruler while playing skips note chasing | Open | 2026-12-04 06:42 | | |
| 291 | Interface | Medium | Arpeggiate on a clip with many notes freezes the window | Open | 2026-12-04 06:42 | | |
| 292 | Interface | Medium | Arpeggiate throws away probability, velocity range and MPE | Open | 2026-12-04 06:42 | | |
| 293 | Interface | Medium | Duplicate Chain leaves nested devices sharing ids with the original | Verified | 2026-12-04 06:42 | 2026-12-04 07:33 | 2026-12-04 07:33 |
| 317 | Interface | Medium | After a scene insert or delete, the engine plays shifted slots against the old Set until the frame ends | Verified | 2026-12-04 11:50 | 2026-12-04 12:23 | 2026-12-04 12:23 |
| 318 | Interface | Medium | Edit > Delete deletes leftover selected notes instead of the track or clip just picked | Fixed, not yet verified | 2026-12-04 11:50 | 2026-12-04 15:43 |  |
| 322 | Interface | Medium | Deleting the scene whose clip is playing leaves its notes sounding | Verified | 2026-12-04 11:50 | 2026-12-04 12:23 | 2026-12-04 12:23 |
| 324 | Interface | Medium | Undo and Redo of a scene insert or delete still switch playing tracks to other clips | Verified | 2026-12-04 11:50 | 2026-12-04 12:23 | 2026-12-04 12:23 |
| 325 | Interface | Medium | MIDI and key mappings to a clip slot or scene stay on the old row after a scene insert or delete | Fixed, not yet verified | 2026-12-04 11:50 | 2026-12-04 12:23 |  |
| 331 | Interface | Medium | Edit > Delete with notes selected deletes the whole clip again | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 333 | Interface | Medium | A queued stop on an empty slot is not moved when scenes are inserted or deleted | Fixed in part, see #352 | 2026-12-04 12:39 | 2026-12-04 15:43 | |
| 352 | Interface | Medium | A stop queued on an empty slot becomes a clip launch when that scene is deleted | Open | 2026-12-04 18:59 | | |
| 354 | Interface | Medium | Edits made without the mouse reach the engine before they are checked | Open | 2026-12-04 18:59 | | |
| 165 | Interface | Low | Automation points snap to the grid with Snap off | Open | 2026-12-03 14:25 | | |
| 174 | Interface | Low | The Drum Synth's pads can leave a note held | Open | 2026-12-03 14:25 | | |
| 175 | Interface | Low | Cycle Blend's view caches analyses by memory address | Open | 2026-12-03 14:25 | | |
| 176 | Interface | Low | Loading Cycle Blend's source B also fills an empty A | Open | 2026-12-03 14:25 | | |
| 177 | Interface | Low | A theme test races the other theme tests | Open | 2026-12-03 14:25 | | |
| 178 | Interface | Low | The status bar's clip overview copies the whole clip every frame | Open | 2026-12-03 14:25 | | |
| 179 | Interface | Low | Edit MIDI Map from the menu leaves Key Map on | Open | 2026-12-03 14:25 | | |
| 197 | Interface | Low | The MPE tab freezes the window on a Set with a time signature of 0 | Open | 2026-12-04 05:02 | | |
| 198 | Interface | Low | The Plug-Ins browser reads and parses the plug-in list from disk every frame | Open | 2026-12-04 05:02 | | |
| 202 | Interface | Low | While an assistant waits for a change, the interface takes the engine lock ten times a second | Open | 2026-12-04 05:02 | | |
| 284 | Interface | Low | Paste Device puts MIDI effects on audio tracks and anything on frozen tracks | Open | 2026-12-04 06:42 | | |
| 285 | Interface | Low | Tracks made from a saved default track keep the original's modulator targets | Open | 2026-12-04 06:42 | | |
| 286 | Interface | Low | Narrow Grid from a 1-bar grid always jumps to 2 beats | Open | 2026-12-04 06:42 | | |
| 287 | Interface | Low | The selected locator index goes stale when locators are added or removed | Open | 2026-12-04 06:42 | | |
| 288 | Interface | Low | Duplicate on a group track copies only the empty group | Open | 2026-12-04 06:42 | | |
| 289 | Interface | Low | Settings > Plug-Ins reads the plug-in list from disk every frame | Open | 2026-12-04 06:42 | | |
| 290 | Interface | Low | With Settings open, the interface takes the engine lock several times a frame | Open | 2026-12-04 06:42 | | |
| 294 | Interface | Low | The test tone's audio is freed on the audio thread | Open | 2026-12-04 06:42 | | |
| 295 | Interface | Low | Dragging the time signature denominator from 32 or 64 jumps elsewhere | Open | 2026-12-04 06:42 | | |
| 296 | Interface | Low | Deleting a chain above the selected one selects a different chain | Open | 2026-12-04 06:42 | | |
| 297 | Interface | Low | An extreme number in a bar.beat.sixteenth field overflows | Open | 2026-12-04 06:42 | | |
| 327 | Interface | Low | `Song::fix` now checks every note and lane on every frame with a pending edit | Fixed, not yet verified | 2026-12-04 11:50 | 2026-12-04 15:43 |  |
| 328 | Interface | Low | A menu action queued in the same frame as a dropped Set hits the new Set | Fixed, not yet verified | 2026-12-04 11:50 | 2026-12-04 12:23 |  |
| 335 | Interface | Low | Edits made without a mouse button held still run the full check every frame | Fixed in part, see #354 | 2026-12-04 12:39 | 2026-12-04 15:43 | |
| 337 | Interface | Low | The end of a drag can reach the undo history without the full check | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 405 | Interface | Low | Dragging an arrangement clip can leave two clips playing over each other on one lane | Open | 2026-12-05 13:19 | | |
| 406 | Interface | Low | A clip drag moves whichever clip now sits at the dragged clip's old index | Open | 2026-12-05 13:19 | | |
| 407 | Interface | Low | Dragging a playing session clip to the empty area makes a new track and stops the clip | Open | 2026-12-05 13:19 | | |
| 409 | Interface | Low | Duplicate Time with a time selection moves the loop brace | Open | 2026-12-05 13:19 | | |
| 410 | Interface | Low | A Ctrl+drag on notes that ends where it started leaves a duplicate on top of each note | Open | 2026-12-05 13:19 | | |
| 411 | Interface | Low | Copy to Arrangement during a count-in places the clip before the song start | Open | 2026-12-05 13:19 | | |
| 412 | Interface | Low | Copied notes can be pasted into an audio clip, where they stay hidden but are saved | Open | 2026-12-05 13:19 | | |
| 413 | Interface | Low | Snap to Scale adds an undo step and marks the Set unsaved when no note moved | Open | 2026-12-05 13:19 | | |
| 414 | Interface | Low | With tap-to-start on and a 1/x time signature, the first tap starts playback at the old tempo | Open | 2026-12-05 13:19 | | |
| 420 | Interface | Low | Options > Edit Key Map opens Settings every time, even when turning Key Map off | Open | 2026-12-05 13:27 | | |
| 421 | Interface | Low | The Clip panel's Start, End, Position and Length can show an impossible sixteenth | Open | 2026-12-05 13:27 | | |
| 422 | Interface | Low | Extract Chain can make an audio track with MIDI effects, or a track with two instruments | Open | 2026-12-05 13:27 | | |
| 423 | Interface | Low | Dragging a rack from the browser into a chain nests a rack inside a rack | Open | 2026-12-05 13:27 | | |
| 424 | Interface | Low | An effect added to an empty drum pad names its chain after the wrong note | Open | 2026-12-05 13:27 | | |
| 425 | Interface | Low | The drum pad panel's Volume knob jumps a quiet pad up and can store a macro's value | Open | 2026-12-05 13:27 | | |
| 426 | Interface | Low | The metronome popup's Volume goes to 200 %, Settings' slider only to 150 % | Open | 2026-12-05 13:27 | | |
| 440 | Interface | Low | Enter in the Arrangement can launch a Session clip | Open | 2026-12-05 14:21 | | |
| 441 | Interface | Low | Choosing another Play or Record key in Settings does not free Space or F9 | Open | 2026-12-05 14:21 | | |
| 442 | Interface | Low | Launch Quantization '1 Bar' (Ctrl+9) keeps the bar length from when it was pressed | Open | 2026-12-05 14:21 | | |
| 443 | Interface | Low | A quick drag on an MPE point can add a new point instead of moving it | Open | 2026-12-05 14:21 | | |
| 445 | Interface | Low | Insert Silence and Paste Time run outside the Arrangement from the menu bar or `app.command` | Open | 2026-12-05 14:21 | | |
| 448 | Interface | Low | The MPE tab builds a curve for every note with expression each frame, visible or not | Open | 2026-12-05 14:21 | | |
| 86 | Tests and startup | High | If the DirectX/Vulkan/Metal renderer can't start, AbleCraft never opens again | Fixed, not yet verified | 2026-12-03 13:47 | 2026-12-04 05:42 |  |
| 83 | Tests and startup | Medium | The "sounds the same with threads" tests can pass without testing anything | Open | 2026-12-03 13:47 | | |
| 88 | Tests and startup | Medium | `--export` can export the demo song instead and still report success | Open | 2026-12-03 13:47 | | |
| 89 | Tests and startup | Medium | The device golden test checks nothing for 19 of its runs | Open | 2026-12-03 13:47 | | |
| 90 | Tests and startup | Medium | The worst findings (#1, #17, #34, #55) have no test | Open | 2026-12-03 13:47 | | |
| 439 | Tests and startup | Medium | The command-line modes can hang on exit after loading a hosted plug-in | Open | 2026-12-05 14:21 | | |
| 84 | Tests and startup | Low | `new_devices_are_made_outside_the_lock` fails at random | Open | 2026-12-03 13:47 | | |
| 85 | Tests and startup | Low | The Network Sync test depends on timing | Open | 2026-12-03 13:47 | | |
| 87 | Tests and startup | Low | A second launch drops `--control` and `--arrangement` | Open | 2026-12-03 13:47 | | |
| 91 | Tests and startup | Low | Any value of ABLECRAFT_WRITE_GOLDEN rewrites the golden data | Open | 2026-12-03 13:47 | | |
| 92 | Tests and startup | Low | Command-line typos are read as Set names | Open | 2026-12-03 13:47 | | |
| 93 | Tests and startup | Low | The codec and export tests only check the left channel | Open | 2026-12-03 13:47 | | |
| 94 | Tests and startup | Low | A test opens the machine's real audio devices | Open | 2026-12-03 13:47 | | |
| 95 | Tests and startup | Low | The benchmark sends note-offs on the wrong channel | Open | 2026-12-03 13:47 | | |
| 96 | Tests and startup | Low | A missing icon file builds the Windows exe without its icon, silently | Open | 2026-12-03 13:47 | | |
| 180 | Tests and startup | Medium | The sound comparisons in tests miss NaN | Open | 2026-12-03 14:25 | | |
| 181 | Tests and startup | Medium | 68 device golden runs are just the input passed through | Open | 2026-12-03 14:25 | | |
| 182 | Tests and startup | Medium | The device golden test skips devices missing from the recording | Open | 2026-12-03 14:25 | | |
| 298 | Tests and startup | Medium | The edit fuzz never plays most of the Sets it makes | Open | 2026-12-04 06:42 | | |
| 300 | Tests and startup | Medium | `--export` writes only the loop when the Set was saved with the loop on | Open | 2026-12-04 06:42 | | |
| 183 | Tests and startup | Low | After a plug-in was loaded, a window error is lost and the exit code is 0 | Open | 2026-12-03 14:25 | | |
| 184 | Tests and startup | Low | The edit fuzz copies #56's bug and cannot see that kind of damage | Open | 2026-12-03 14:25 | | |
| 185 | Tests and startup | Low | Command-line options take the next option as their value | Open | 2026-12-03 14:25 | | |
| 186 | Tests and startup | Low | `--stress` and `--profile` hide write errors and problems | Open | 2026-12-03 14:25 | | |
| 187 | Tests and startup | Low | With several Sets on the command line, only the last opens | Open | 2026-12-03 14:25 | | |
| 188 | Tests and startup | Low | An unknown ABLECRAFT_GRAPHICS value quietly means OpenGL | Open | 2026-12-03 14:25 | | |
| 189 | Tests and startup | Low | The benchmark report says "best of three" but runs five | Open | 2026-12-03 14:25 | | |
| 190 | Tests and startup | Low | The codec tests leave their files in the temp folder | Open | 2026-12-03 14:25 | | |
| 191 | Tests and startup | Low | A test helper returns a constant that looks like a measurement | Open | 2026-12-03 14:25 | | |
| 229 | Tests and startup | Low | Any window error switches the Graphics setting back to OpenGL | Open | 2026-12-04 06:00 | | |
| 299 | Tests and startup | Low | The stress report's "Wait now" column times a sync with nothing to do | Open | 2026-12-04 06:42 | | |
| 301 | Tests and startup | Low | `--export` writes WAV data under any unknown extension | Open | 2026-12-04 06:42 | | |
| 302 | Tests and startup | Low | The stacked stress Set is not mixed as its comment says | Open | 2026-12-04 06:42 | | |
| 303 | Tests and startup | Low | `--profile` lists the External Instrument stand-in as a real device | Open | 2026-12-04 06:42 | | |
| 304 | Tests and startup | Low | Re-recording the demo Set golden file fails without `tests/golden/` | Open | 2026-12-04 06:42 | | |
| 340 | Tests and startup | Low | The edit fuzz still uses `fix()` where the app now uses `sanitize()` | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 398 | Tests and startup | Low | The every-control test silently skips any device whose two renders differ | Open | 2026-12-05 13:13 | | |
| 447 | Tests and startup | Low | The command tests pass for ids that have no handler | Open | 2026-12-05 14:21 | | |
| 452 | Tests and startup | Low | The capacity test and benchmark start mid-song without chasing the notes already sounding | Open | 2026-12-05 14:26 | | |
| 453 | Tests and startup | Low | The edit fuzz's check passes notes with zero or negative lengths and clips with a NaN offset | Open | 2026-12-05 14:26 | | |
| 454 | Tests and startup | Low | The giant-Set report says it reopened whole after comparing only the track count | Open | 2026-12-05 14:26 | | |
| 455 | Tests and startup | Low | The benchmark reports a device it could not create as costing nothing | Open | 2026-12-05 14:26 | | |
| 456 | Tests and startup | Low | The golden comparison measures every difference against the loudest value of both channels | Open | 2026-12-05 14:26 | | |
| 437 | Files | High | A Set file can give a note a pitch above 127, which can crash the audio thread | Open | 2026-12-05 14:21 | | |
| 3 | Files | Medium | A compressed Set or preset can unpack to any size (gzip bomb) | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-04 05:42 |  |
| 34 | Files | High | Opening a Set or preset with bad loop values crashes AbleCraft | Verified | 2026-12-03 13:23 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 36 | Files | High | On Windows, a Set or SFZ can make AbleCraft send your sign-in to another computer | Verified | 2026-12-03 13:23 | 2026-12-04 12:23 | 2026-12-04 12:23 |
| 35 | Files | Medium | A Set can load with a NaN tempo, volume or setting | Fixed, not yet verified | 2026-12-03 13:23 | 2026-12-04 05:42 |  |
| 37 | Files | Medium | A small Set can use up all memory through its track and scene counts | Fixed, not yet verified | 2026-12-03 13:23 | 2026-12-04 05:42 |  |
| 38 | Files | Medium | A small SFZ can hang AbleCraft or use up its memory | Verified | 2026-12-03 13:23 | 2026-12-04 12:23 | 2026-12-04 12:23 |
| 39 | Files | Medium | A Set with many missing samples can freeze AbleCraft while it opens | Open | 2026-12-03 13:23 | | |
| 40 | Files | Medium | Load IR on a return or main track always fails | Open | 2026-12-03 13:23 | | |
| 41 | Files | Medium | Loading a second SoundFont can replace the samples a saved Set uses | Open | 2026-12-03 13:23 | | |
| 371 | Files | Medium | Samples from a rack preset without usable drum branches land on MIDI notes 0, 1, 2… | Open | 2026-12-05 12:55 | | |
| 372 | Files | Medium | A Multi Sampler zone in a Set or preset can play at infinite gain | Open | 2026-12-05 12:55 | | |
| 373 | Files | Medium | Loading a SoundFont decodes the same sample again for every region that uses it | Open | 2026-12-05 12:55 | | |
| 374 | Files | Medium | A `//` comment containing `/*` swallows the rest of an SFZ file | Open | 2026-12-05 12:55 | | |
| 375 | Files | Medium | SFZ loop points and sample offsets are ignored | Open | 2026-12-05 12:55 | | |
| 378 | Files | Medium | Presets, kits, grooves and tunings that are not gzip-compressed are read with no size limit | Open | 2026-12-05 12:55 | | |
| 400 | Files | Medium | Freezing a track again overwrites the render that undo steps and duplicates still point to | Open | 2026-12-05 13:19 | | |
| 42 | Files | Low | A hostile SoundFont can fill the disk | Open | 2026-12-03 13:23 | | |
| 43 | Files | Low | Separate Stems on a long file can run out of memory | Open | 2026-12-03 13:23 | | |
| 113 | Files | High | A Live Set with a grouped return track crashes AbleCraft | Verified | 2026-12-03 14:25 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 219 | Files | High | On Windows, `\??\` paths still let a Set reach another computer | Verified | 2026-12-04 06:00 | 2026-12-04 07:33 | 2026-12-04 07:33 |
| 226 | Files | High | A Set whose samples are on another network share reopens silent, and saving keeps it that way | Verified | 2026-12-04 06:00 | 2026-12-04 07:33 | 2026-12-04 07:33 |
| 262 | Files | High | Locate Missing Samples still reaches network computers a Set names | Fixed, not yet verified | 2026-12-04 06:30 | 2026-12-04 07:33 |  |
| 114 | Files | Medium | A Set can load notes with a NaN or huge start or length | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 115 | Files | Medium | A Set's audio clip can play at infinite or NaN gain or pitch | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 116 | Files | Medium | An SFZ with a "nan" value loads a zone that outputs NaN | Verified | 2026-12-03 14:25 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 117 | Files | Medium | A Scala tuning file can set NaN or infinite pitches | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 118 | Files | Medium | Convert to MIDI puts notes at the wrong times on looped or warped clips | Open | 2026-12-03 14:25 | | |
| 119 | Files | Medium | A large SFZ can freeze AbleCraft while it is read | Verified | 2026-12-03 14:25 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 218 | Files | Medium | A single SFZ define can still use up all memory before the size check runs | Verified | 2026-12-04 06:00 | 2026-12-04 07:33 | 2026-12-04 07:33 |
| 232 | Files | Medium | Opening a Set decodes the same sample again for every clip that uses it | Open | 2026-12-04 06:23 | | |
| 236 | Files | Medium | Convert to New MIDI Track can put two instruments on one track | Open | 2026-12-04 06:23 | | |
| 237 | Files | Medium | Dragging a SoundFont or SFZ over an audio track reads the whole file on the UI thread | Open | 2026-12-04 06:23 | | |
| 347 | Files | Medium | Huge warp marker times in a Live Set can put NaN into the mix | Verified | 2026-12-04 14:34 | 2026-12-04 15:43 | 2026-12-04 15:43 |
| 348 | Files | Medium | Notes before a MIDI clip's beat 0 are lost when a Live Set is opened | Verified | 2026-12-04 14:34 | 2026-12-04 15:43 | 2026-12-04 15:43 |
| 349 | Files | Medium | The Main track's automation is not imported from a Live Set | Fixed in part, see #356 | 2026-12-04 14:34 | 2026-12-04 15:43 | |
| 356 | Files | Medium | Tempo automation from a Live Set is still dropped | Open | 2026-12-04 18:59 | | |
| 120 | Files | Low | Convert to MIDI freezes the window on a long clip | Open | 2026-12-03 14:25 | | |
| 121 | Files | Low | A SoundFont sample below 8 kHz plays too high and too fast | Open | 2026-12-03 14:25 | | |
| 122 | Files | Low | A groove file's values are not checked | Open | 2026-12-03 14:25 | | |
| 123 | Files | Low | A Set's song positions are not limited | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 124 | Files | Low | A huge GlobalQuantisation crashes debug builds | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 230 | Files | Low | A Set past 512 MB unpacked can report bad text instead of "too big" | Open | 2026-12-04 06:00 | | |
| 231 | Files | Low | The SFZ cap of 1,024 settings per header lets about 2,047 through | Open | 2026-12-04 06:00 | | |
| 238 | Files | Low | A huge octave in an SFZ note name overflows | Open | 2026-12-04 06:23 | | |
| 239 | Files | Low | Two SoundFont samples differing only in rate are written to the same file | Open | 2026-12-04 06:23 | | |
| 240 | Files | Low | Automation point times from a Live Set are not limited | Open | 2026-12-04 06:23 | | |
| 241 | Files | Low | A key written with a capital M for major is read as minor | Open | 2026-12-04 06:23 | | |
| 326 | Files | Low | The count of samples on another computer can be wrong | Fixed, not yet verified | 2026-12-04 11:50 | 2026-12-04 15:43 |  |
| 341 | Files | Low | The count of samples on another computer stops at 64 | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 377 | Files | Low | An SFZ root key pushed outside 0–127 by `transpose` plays at the wrong pitch | Open | 2026-12-05 12:55 | | |
| 379 | Files | Low | Export MIDI Clip ignores the clip's start marker and loop | Open | 2026-12-05 12:55 | | |
| 408 | Files | Low | Opening a huge `.ablecraft` file can use up all memory | Open | 2026-12-05 13:19 | | |
| 44 | Instruments and effects | High | Automating the Convolution Reverb rebuilds it on the audio thread every block | Verified | 2026-12-03 13:28 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 47 | Instruments and effects | Medium | One NaN sample stays in the effects' feedback loops for good | Open | 2026-12-03 13:28 | | |
| 45 | Instruments and effects | Medium | Grain Studio allocates hundreds of strings on the audio thread every block | Open | 2026-12-03 13:28 | | |
| 46 | Instruments and effects | Medium | Pitch Correct does nothing at 96 kHz and above | Open | 2026-12-03 13:28 | | |
| 48 | Instruments and effects | Medium | Resonators, Three-Band Dynamics and the Vocoder allocate on the audio thread | Open | 2026-12-03 13:28 | | |
| 49 | Instruments and effects | Medium | Loading a sample into Cycle Blend stalls the audio | Open | 2026-12-03 13:28 | | |
| 52 | Instruments and effects | Medium | A synced Tempo Echo longer than 4.5 s is cut short, and Wobble reads past it | Open | 2026-12-03 13:28 | | |
| 53 | Instruments and effects | Medium | Clip transforms crash on a selection that points past the last note | Fixed, not yet verified | 2026-12-03 13:28 | 2026-12-04 05:42 |  |
| 370 | Instruments and effects | Medium | A looped Multi Sampler or SoundFont note stops dead at the loop end on key-up instead of releasing | Open | 2026-12-05 12:55 | | |
| 390 | Instruments and effects | Medium | The Convolution Reverb with a long Decay is likely to overload the audio thread at high sample rates | Open | 2026-12-05 13:13 | | |
| 391 | Instruments and effects | Medium | A drum kit with many macro mappings does quadratic work on every engine sync | Open | 2026-12-05 13:13 | | |
| 393 | Instruments and effects | Medium | In Grain Stream, LFO Key does nothing unless LFO Restart is on | Open | 2026-12-05 13:13 | | |
| 394 | Instruments and effects | Medium | The granular instruments look up controls by name inside per-sample and per-grain loops | Open | 2026-12-05 13:13 | | |
| 396 | Instruments and effects | Medium | All Sound Off only releases the built-in synths, and Reset All Controllers is ignored | Open | 2026-12-05 13:13 | | |
| 50 | Instruments and effects | Low | With the sustain pedal down, the Duo Synth's held-note list grows without limit | Open | 2026-12-03 13:28 | | |
| 51 | Instruments and effects | Low | Automating a drum kit macro allocates a string per mapping | Open | 2026-12-03 13:28 | | |
| 127 | Instruments and effects | Medium | Pitch Correct's dry and wet sound arrive 15 ms apart | Open | 2026-12-03 14:25 | | |
| 128 | Instruments and effects | Medium | The Saturating Limiter's lookahead doesn't stop peaks | Open | 2026-12-03 14:25 | | |
| 129 | Instruments and effects | Medium | Multi Drive's Rectify shape outputs DC on silence | Open | 2026-12-03 14:25 | | |
| 130 | Instruments and effects | Medium | The granular Random LFO ignores its rate | Open | 2026-12-03 14:25 | | |
| 131 | Instruments and effects | Medium | With the pedal down, a key struck again is cut off at pedal-up | Open | 2026-12-03 14:25 | | |
| 132 | Instruments and effects | Medium | The sustain pedal does nothing on the granular instruments and Cycle Blend | Open | 2026-12-03 14:25 | | |
| 133 | Instruments and effects | Medium | Long synced times in Granular Delay and Triple Filter Delay are cut short | Open | 2026-12-03 14:25 | | |
| 134 | Instruments and effects | Medium | The Generate tools freeze or run out of memory on a very long clip | Open | 2026-12-03 14:25 | | |
| 135 | Instruments and effects | Medium | The Snare Synth's second partial clicks every cycle | Open | 2026-12-03 14:25 | | |
| 136 | Instruments and effects | Medium | After one correction, Pitch Correct comb-filters the sound | Open | 2026-12-03 14:25 | | |
| 138 | Instruments and effects | Medium | The granular instruments and Cycle Blend ignore the Set's tuning | Open | 2026-12-03 14:25 | | |
| 141 | Instruments and effects | Medium | The Hi-Hat and Cymbal Synths move two octaves per octave | Open | 2026-12-03 14:25 | | |
| 222 | Instruments and effects | Medium | The Convolution Reverb starts its builder thread on the audio thread | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 07:33 |  |
| 223 | Instruments and effects | Medium | Old reverb partitions can still be freed on the audio thread | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 15:43 |  |
| 224 | Instruments and effects | Medium | The reverb can keep the previous IR file's sound after a new file is loaded | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 07:33 |  |
| 233 | Instruments and effects | Medium | Multi Sampler: with the pedal down, a key struck again is cut off at pedal-up | Open | 2026-12-04 06:23 | | |
| 234 | Instruments and effects | Medium | Any zone change stops every note the Multi Sampler is playing, with a click | Open | 2026-12-04 06:23 | | |
| 235 | Instruments and effects | Medium | The Multi Sampler and One-Shot Sampler allocate on the audio thread | Open | 2026-12-04 06:23 | | |
| 244 | Instruments and effects | Medium | One NaN sample in an impulse response makes the Convolution Reverb output NaN for good | Open | 2026-12-04 06:23 | | |
| 245 | Instruments and effects | Medium | Pitch Correct allocates on the audio thread about 47 times a second | Open | 2026-12-04 06:23 | | |
| 246 | Instruments and effects | Medium | Spectral Delay, Blur and Resonator mix the dry sound one sample early | Open | 2026-12-04 06:23 | | |
| 247 | Instruments and effects | Medium | Looper Overdub at Half or Double speed damages the loop | Open | 2026-12-04 06:23 | | |
| 334 | Instruments and effects | Medium | Old reverb partitions can be freed on the audio thread again when the waiting slots are full | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 137 | Instruments and effects | Low | Vinyl, Tube Drive and Pedal add a DC offset | Open | 2026-12-03 14:25 | | |
| 139 | Instruments and effects | Low | Spectral Delay's longest time shrinks at high sample rates | Open | 2026-12-03 14:25 | | |
| 140 | Instruments and effects | Low | Grain Stream and Studio can allocate on the audio thread while a key is held | Open | 2026-12-03 14:25 | | |
| 142 | Instruments and effects | Low | String Physics plays low notes sharp at high sample rates | Open | 2026-12-03 14:25 | | |
| 143 | Instruments and effects | Low | Cycle Blend's Blend mode is silent with only sample B | Open | 2026-12-03 14:25 | | |
| 144 | Instruments and effects | Low | Dual Reverb's last reflections clamp at maximum Predelay and Size | Open | 2026-12-03 14:25 | | |
| 242 | Instruments and effects | Low | Stop cuts the One-Shot Sampler's hits with a click | Open | 2026-12-04 06:23 | | |
| 248 | Instruments and effects | Low | String Physics ignores pitch bend and vibrato on notes already sounding | Open | 2026-12-04 06:23 | | |
| 249 | Instruments and effects | Low | Cycle Blend ignores pitch bend, the mod wheel and All Notes Off | Open | 2026-12-04 06:23 | | |
| 250 | Instruments and effects | Low | The Connect transform can freeze the window on two notes far apart | Open | 2026-12-04 06:23 | | |
| 251 | Instruments and effects | Low | The granular instruments ignore All Notes Off and All Sound Off | Open | 2026-12-04 06:23 | | |
| 252 | Instruments and effects | Low | Granular Delay reads past its 4-second buffer at high pitch and low Frequency | Open | 2026-12-04 06:23 | | |
| 253 | Instruments and effects | Low | The spectral effects move their whole input window every sample | Open | 2026-12-04 06:23 | | |
| 254 | Instruments and effects | Low | Stacks' Chord Every shows a quarter of the real value | Open | 2026-12-04 06:23 | | |
| 255 | Instruments and effects | Low | Euclidean's status line reports Hits as set, not as used | Open | 2026-12-04 06:23 | | |
| 256 | Instruments and effects | Low | Chop's status line counts the notes it skipped | Open | 2026-12-04 06:23 | | |
| 257 | Instruments and effects | Low | In benchmark mode the Frequency Shifter shifts by twice the amount | Open | 2026-12-04 06:23 | | |
| 321 | Instruments and effects | Low | The Convolution Reverb can allocate on the audio thread when its builder queue is full | Fixed, not yet verified | 2026-12-04 11:50 | 2026-12-04 15:43 |  |
| 376 | Instruments and effects | Low | The Multi Sampler applies the sustain pedal and All Notes Off ahead of earlier notes in the same block | Open | 2026-12-05 12:55 | | |
| 389 | Instruments and effects | Low | If the Convolution Reverb's builder thread dies, the reverb stops updating and frees partitions on the audio thread | Open | 2026-12-05 13:13 | | |
| 392 | Instruments and effects | Low | The Auto Filter allocates on the audio thread the first time it gets a sidechain key | Open | 2026-12-05 13:13 | | |
| 395 | Instruments and effects | Low | In a non-equal tuning, bending a note past half a semitone makes its pitch jump | Open | 2026-12-05 13:13 | | |
| 397 | Instruments and effects | Low | A burst of notes on a Plucked Duo Synth can overload one audio block | Open | 2026-12-05 13:13 | | |
| 54 | Song model and editing | High | Cut, Delete, Insert and Paste Time leave tempo, Main, return and take lanes behind | Verified | 2026-12-03 13:32 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 55 | Song model and editing | High | Take lanes and samples inside racks are silent after a Set is reopened | Verified | 2026-12-03 13:32 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 56 | Song model and editing | Medium | Deleting a return leaves sends, send automation and mappings on the wrong return | Fixed in part, see #380 | 2026-12-03 13:32 | 2026-12-04 07:33 |  |
| 57 | Song model and editing | Medium | Paste Time puts automation on whichever lane is in the same position | Verified | 2026-12-03 13:32 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 58 | Song model and editing | Medium | A Set can hand out duplicate ids, and a 0 time signature or tempo is not repaired | Fixed, not yet verified | 2026-12-03 13:32 | 2026-12-04 12:23 |  |
| 59 | Song model and editing | Medium | Changing a warped clip's BPM leaves its warp markers behind | Open | 2026-12-03 13:32 | | |
| 60 | Song model and editing | Medium | The tempo follower does heavy work on the audio thread once a second | Open | 2026-12-03 13:32 | | |
| 61 | Song model and editing | Medium | Insert MIDI Clip crashes when the Set has no tracks | Fixed, not yet verified | 2026-12-03 13:32 | 2026-12-04 05:42 |  |
| 64 | Song model and editing | Medium | A pasted or duplicated track's automation and modulators still point at the original's devices | Verified | 2026-12-03 13:32 | 2026-12-04 07:33 | 2026-12-04 07:33 |
| 380 | Song model and editing | Medium | Clip envelopes on a send drive the wrong return after a return is deleted | Open | 2026-12-05 13:01 | | |
| 381 | Song model and editing | Medium | Cut Time then Paste Time loses the take-lane recordings in the range | Open | 2026-12-05 13:01 | | |
| 382 | Song model and editing | Medium | Consolidate brings back the notes of deactivated clips | Open | 2026-12-05 13:01 | | |
| 383 | Song model and editing | Medium | Moving to another track keeps the old track's device number selected | Open | 2026-12-05 13:01 | | |
| 401 | Song model and editing | Medium | Unfreeze throws away the name, group, routing and automation changed while the track was frozen | Open | 2026-12-05 13:19 | | |
| 403 | Song model and editing | Medium | Notes recorded into the right half of a split arrangement clip land in a part that never plays | Open | 2026-12-05 13:19 | | |
| 62 | Song model and editing | Low | Consolidate keeps notes that are never heard | Open | 2026-12-03 13:32 | | |
| 63 | Song model and editing | Low | Grouping tracks from different groups splits another group | Open | 2026-12-03 13:32 | | |
| 146 | Song model and editing | High | A frozen track saved, reopened and unfrozen comes back silent | Verified | 2026-12-03 14:25 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 147 | Song model and editing | Medium | Inserting a track can move another track's routing onto the new track | Open | 2026-12-03 14:25 | | |
| 148 | Song model and editing | Medium | Save as Default Set drops hosted plug-ins' settings | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 07:33 |  |
| 150 | Song model and editing | Medium | Dragging an MPE point crashes on a Set with points out of order | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 151 | Song model and editing | Medium | A small hostile MIDI file can hang Import MIDI File | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 07:33 |  |
| 152 | Song model and editing | Medium | Devices two racks deep in an older Set can crash the device panel | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 153 | Song model and editing | Medium | Consolidated audio drifts out of time when the tempo changes | Open | 2026-12-03 14:25 | | |
| 263 | Song model and editing | Medium | The 3-minute demo's drum fill bars play only four kicks | Open | 2026-12-04 06:30 | | |
| 264 | Song model and editing | Medium | Delete, Cut, Insert and Paste Time bend automation outside the edited range | Verified | 2026-12-04 06:30 | 2026-12-04 07:33 | 2026-12-04 07:33 |
| 265 | Song model and editing | Medium | Slice to New MIDI Track can make a track with two instruments | Open | 2026-12-04 06:30 | | |
| 266 | Song model and editing | Medium | Audio Quantize throws away hand-placed warp markers | Open | 2026-12-04 06:30 | | |
| 267 | Song model and editing | Medium | Delete Time drops the time signature in force after the cut | Verified | 2026-12-04 06:30 | 2026-12-04 07:33 | 2026-12-04 07:33 |
| 268 | Song model and editing | Medium | Cut Time then Paste Time loses the range's time signatures and locators | Verified | 2026-12-04 06:30 | 2026-12-04 07:33 | 2026-12-04 07:33 |
| 269 | Song model and editing | Medium | A Set with time signature changes out of order gets wrong bars | Verified | 2026-12-04 06:30 | 2026-12-04 07:33 | 2026-12-04 07:33 |
| 270 | Song model and editing | Medium | A Set with an id near the maximum crashes debug builds or reuses ids | Fixed, not yet verified | 2026-12-04 06:30 | 2026-12-04 07:33 |  |
| 271 | Song model and editing | Medium | Every loaded sample is kept in memory twice | Open | 2026-12-04 06:30 | | |
| 320 | Song model and editing | Medium | Paste Time and Duplicate Time can start or leave the pasted piece in the wrong time signature | Verified | 2026-12-04 11:50 | 2026-12-04 12:23 | 2026-12-04 12:23 |
| 323 | Song model and editing | Medium | A copied track's clip envelopes still name the original's devices | Verified | 2026-12-04 11:50 | 2026-12-04 12:23 | 2026-12-04 12:23 |
| 336 | Song model and editing | Medium | A copied frozen track keeps the source track's device ids in its frozen original | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 149 | Song model and editing | Low | In the small demo Set, editing a duplicated clip jumps to its twin | Open | 2026-12-03 14:25 | | |
| 154 | Song model and editing | Low | Consolidating MIDI clips drops their groove and envelopes | Open | 2026-12-03 14:25 | | |
| 155 | Song model and editing | Low | The Showcase's Info text gets the Fill's follow action backwards | Open | 2026-12-03 14:25 | | |
| 228 | Song model and editing | Low | `Song::fix` still misses the device ids inside a frozen track's original | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 12:23 |  |
| 272 | Song model and editing | Low | Slice to New MIDI Track slices audio the clip never plays | Open | 2026-12-04 06:30 | | |
| 273 | Song model and editing | Low | Changing a warped clip's BPM leaves its clip envelopes behind | Open | 2026-12-04 06:30 | | |
| 274 | Song model and editing | Low | The File Manager leaves out most of the samples a Set uses | Open | 2026-12-04 06:30 | | |
| 275 | Song model and editing | Low | The solo shortcut does not unsolo return tracks | Open | 2026-12-04 06:30 | | |
| 276 | Song model and editing | Low | The arm shortcut on a return or Main adds an empty undo step | Open | 2026-12-04 06:30 | | |
| 384 | Song model and editing | Low | Automation on a device in a drum kit's return chain has no name, start value or effect | Open | 2026-12-05 13:01 | | |
| 385 | Song model and editing | Low | The selection check hashes every note of the selected clip each frame | Open | 2026-12-05 13:01 | | |
| 386 | Song model and editing | Low | Consolidate Time to New Scene adds an empty scene when there is nothing to consolidate | Open | 2026-12-05 13:01 | | |
| 387 | Song model and editing | Low | Import MIDI File in Session View loses the clips when the Set has no scenes | Open | 2026-12-05 13:01 | | |
| 388 | Song model and editing | Low | With a return or the Main track selected, the next- and previous-track keys jump to the wrong track | Open | 2026-12-05 13:01 | | |
| 12 | Build and release | High | Recording is silent in the macOS builds | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 13 | Build and release | Medium | A release mixes builds from different commits | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 11 | Build and release | Medium | A second macOS workflow builds every push twice | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 16 | Build and release | Medium | The Windows program is not signed, so SmartScreen warns about it | Open | 2026-12-03 12:13 | | |
| 98 | Build and release | High | A commit whose tests fail is still published as the Latest release | Open | 2026-12-03 14:03 | | |
| 103 | Build and release | High | The macOS builds are not notarized, so macOS blocks them | Open | 2026-12-03 14:03 | | |
| 305 | Build and release | High | The macOS build is likely to refuse third-party plug-ins | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 97 | Build and release | Medium | Running Build by hand on any branch publishes that branch as the Latest release | Open | 2026-12-03 14:03 | | |
| 100 | Build and release | Medium | The Linux release is packed by an unpinned, unchecked download | Open | 2026-12-03 14:03 | | |
| 306 | Build and release | Medium | The Linux AppImage needs glibc 2.38 or newer | Open | 2026-12-04 06:42 | | |
| 342 | Build and release | Medium | Installing a newer version gives no update prompt, and the install location is not remembered | Open | 2026-12-04 12:58 | | |
| 427 | Build and release | Medium | The Windows release may not start on a PC without the Visual C++ runtime | Open | 2026-12-05 14:19 | | |
| 428 | Build and release | Medium | On macOS, double-clicking a .ablecraft or .als file does not open it | Open | 2026-12-05 14:19 | | |
| 105 | Build and release | Low | One Build run can cancel another branch's, and Build has no token limits | Open | 2026-12-03 14:03 | | |
| 107 | Build and release | Low | The release job and the packaging scripts read the version differently | Open | 2026-12-03 14:03 | | |
| 312 | Build and release | Low | The AppImage script assumes x86_64 | Open | 2026-12-04 06:42 | | |
| 314 | Build and release | Low | The advice for opening the unsigned macOS app no longer works | Open | 2026-12-04 06:42 | | |
| 432 | Build and release | Low | The macOS release fails at random when hdiutil reports "Resource busy" | Open | 2026-12-05 14:19 | | |
| 433 | Build and release | Low | On Linux, .ablecraft files are not associated with AbleCraft | Open | 2026-12-05 14:19 | | |
| 435 | Build and release | Low | A pre-release version gives the macOS app an invalid bundle version | Open | 2026-12-05 14:19 | | |
| 451 | Build and release | Low | Windows GNU builds get no icon, with no warning | Open | 2026-12-05 14:21 | | |
| 4 | CI | Medium | CI never ran the tests | Verified | 2026-12-03 02:32 | 2026-12-03 02:32 | 2026-12-03 02:51 |
| 429 | CI | Medium | Build scripts of vendored crates can read a token that can write issues | Open | 2026-12-05 14:19 | | |
| 14 | CI | Low | The review report points to a full list that does not exist | Open | 2026-12-03 11:50 | | |
| 15 | CI | Low | A failure before the build shows "No such file" instead of the real error | Open | 2026-12-03 11:50 | | |
| 99 | CI | Medium | A branch name with a quote can overwrite or close another branch's fix list | Open | 2026-12-03 14:03 | | |
| 101 | CI | Medium | If clippy cannot run, the fix list says "0 findings" | Open | 2026-12-03 14:03 | | |
| 309 | CI | Medium | Third-party actions are pinned to movable tags | Open | 2026-12-04 06:42 | | |
| 106 | CI | Low | Two quick pushes to a new branch can make two fix-list issues | Open | 2026-12-03 14:03 | | |
| 108 | CI | Low | A cut-off report keeps empty lint headings | Open | 2026-12-03 14:03 | | |
| 109 | CI | Low | The fix-list issue never says whether the tests passed | Open | 2026-12-03 14:03 | | |
| 308 | CI | Low | The review workflow can miss its fix-list issue and open a duplicate | Open | 2026-12-04 06:42 | | |
| 430 | CI | Low | A push to main can cancel main's own release halfway through its upload | Open | 2026-12-05 14:19 | | |
| 431 | CI | Low | Builds and the clippy report change with every new Rust release | Open | 2026-12-05 14:19 | | |
| 434 | CI | Low | Deleting a tag can cancel the review run of a branch with the same name | Open | 2026-12-05 14:19 | | |
| 102 | Tools and check scripts | Medium | The check scripts cannot fail | Open | 2026-12-03 14:03 | | |
| 104 | Tools and check scripts | Low | `single-instance-check.py` crashes with NameError when AbleCraft doesn't start | Open | 2026-12-03 14:03 | | |
| 110 | Tools and check scripts | Low | `mcp-batch-undo-check.py` crashes on an error answer | Open | 2026-12-03 14:03 | | |
| 111 | Tools and check scripts | Low | `remove-unused-files.ps1`: the soundcraft-dsp part is stale and its module test can misfire | Open | 2026-12-03 14:03 | | |
| 112 | Tools and check scripts | Low | The packaging and check scripts leave temporary folders behind | Open | 2026-12-03 14:03 | | |
| 307 | Tools and check scripts | Low | On Windows the single-instance check hands over to the person's own AbleCraft | Open | 2026-12-04 06:42 | | |
| 310 | Tools and check scripts | Low | capture-popups' startup wait can crash or not wait at all | Open | 2026-12-04 06:42 | | |
| 311 | Tools and check scripts | Low | mcp-check crashes with a traceback instead of saying what failed | Open | 2026-12-04 06:42 | | |
| 313 | Tools and check scripts | Low | linux-feature-check finds nothing when run outside the repository root | Open | 2026-12-04 06:42 | | |
| 315 | Tools and check scripts | Low | capture-popups passes any extra word in a wheel step as a key flag | Open | 2026-12-04 06:42 | | |
| 436 | Tools and check scripts | Low | remove-unused-files.ps1 cuts the first letter off every path when the repository is at a drive root | Open | 2026-12-05 14:19 | | |
| 9 | Code quality | Low | About 290 clippy findings, all style | Verified | 2026-12-03 02:32 | 2026-12-04 16:20 | 2026-12-04 16:20 |
| 145 | Code quality | Low | The `TUNE` table is written but never read | Open | 2026-12-03 14:25 | | |
| 243 | Code quality | Low | A settings doc comment sits on the wrong field | Open | 2026-12-04 06:23 | | |
| 339 | Code quality | Low | `remap_track`'s doc comment starts with another function's text | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 351 | Code quality | Low | `run_effect`'s doc comment sits on `fault` | Fixed, not yet verified | 2026-12-04 14:34 | 2026-12-04 15:43 |  |
| 359 | Code quality | Low | `run_devices`' doc comment starts with a stray line about rack chains | Open | 2026-12-04 18:59 | | |
| 399 | Code quality | Low | Four doc comments sit on the wrong item | Open | 2026-12-05 13:13 | | |
| 449 | Code quality | Low | Three doc comments about the command catalog are out of date | Open | 2026-12-05 14:21 | | |
| 450 | Code quality | Low | The plug-in shutdown comment in `main.rs` sits above the graphics fallback | Open | 2026-12-05 14:21 | | |
| 329 | Code quality | Info | The fix commits reached `main` without a pull request | Open | 2026-12-04 11:50 | | |
| 10 | Dependencies | Low | `url` 2.5.8 has a known hole; one crate is yanked | Fixed, not yet verified | 2026-12-03 02:51 | 2026-12-04 21:10 |  |

## Findings in full, by category

- [Audio engine](review/audio-engine.md) (44)
- [Security and network](review/security-and-network.md) (28)
- [MIDI](review/midi.md) (6)
- [Interface](review/interface.md) (114)
- [Files](review/files.md) (53)
- [Instruments and effects](review/instruments-and-effects.md) (62)
- [Song model and editing](review/song-model-and-editing.md) (50)
- [Tests and startup](review/tests-and-startup.md) (43)
- [Build and release](review/build-and-release.md) (21)
- [CI](review/ci.md) (14)
- [Tools and check scripts](review/tools-and-check-scripts.md) (11)
- [Code quality](review/code-quality.md) (10)
- [Dependencies](review/dependencies.md) (1)
