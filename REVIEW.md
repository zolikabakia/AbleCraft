# AbleCraft code review

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`).
The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Two lists are kept:

- **This file:** findings from reading the code, with a fix for each, grouped by category.
- **The issues "Automated review: fix list (&lt;branch&gt;)":** one per branch, rewritten on every push
  to that branch by the Review workflow (`.github/workflows/review.yml`): clippy lints in the
  project's own code, known security holes in its dependencies (cargo audit) and the test run.
  The same report is on each run's summary page. A deleted branch's issue is closed.

Overall the code is careful: the MCP server bounds every read and checks Host, Origin and a token,
MCP file access is confined to its folder, Network Sync packets are length-checked and their
numbers validated, and the screen reads meters without taking the audio lock. The findings below
are about failure paths, limits and the build pipeline.

## Instructions for code reviews

Every code review of this project (`/code-review`, a full read of a part, or a review by hand)
ends with **all of its findings written into this file**, so they can be worked on later. A
finding that is only in a chat, a pull request comment or a log does not count as recorded.

1. **Scope.** AbleCraft's own code: `src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`.
   Not `vendor/`. Read the files in full when asked for a full review, not only the latest changes.
2. **Report everything.** Run `/code-review` with `--max-findings all`, so no finding is cut by
   the default limit of 10.
3. **Known findings.** Before adding one, look for it in the Work list. If it is already there,
   don't add it again: update its **Re-checked** line (date, and "still present" or what changed).
   If it is gone from the code, set its status to "Fixed, not yet verified" with the date seen.
4. **New findings.** Each one gets:
   - the next free number (numbers are never reused or changed);
   - a row in the **Work list** below, under its category, with the higher priorities first;
   - a section under its category heading, in this form:

     ```
     ### - [ ] N. What goes wrong, in a few words (Priority)

     - **Status:** Open
     - **Found:** YYYY-MM-DD HH:MM UTC, commit `abc1234` (which review)

     `src/file.rs:123`: what goes wrong, why, and a concrete example of it happening.

     **Fix:** what to change.
     ```
   A category that does not exist yet gets a new heading.
5. **Priority.** **High:** a crash, lost or damaged work, a security hole, or audio failing in
   normal use. **Medium:** a wrong result, dropouts or a freeze in a plausible case. **Low:** an
   edge case, a slow path or tidying. **Info:** by design, worth knowing.
6. **A review only reads.** It changes no code. A fix is its own change, asked for separately;
   when it goes in, tick the box, set **Fixed** with the date, and later **Verified** (see below).
7. **Update the progress table** when a part of the full review is done (date, commit, numbers).
8. **Commit REVIEW.md on a branch and open a pull request**; never push straight to `main`.
   Reviews read this file from `main`, so merge it before the next review.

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
| 1 | Audio engine | `engine`, `par`, `oversample`, `dsp_common`, `fft` | ~8,600 | 2026-12-03 13:10 UTC, `98281ca` | #17–25; #1, #5 still present |
| 2 | Network, MCP, MIDI | `netsync`, `mcp`, `mcp_live`, `midi_in`, `midi_out`, `midifile`, `mpe`, `surface`, `control`, `plugins`, `command_run`, `commands` | ~5,700 | 2026-12-03 13:18 UTC, `98281ca` | #26–33; #2, #6, #7, #8 still present |
| 3 | Files: open, import, export | `als`, `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `convert`, `stems`, `mp3enc`, `files`, `filedlg`, `places`, `prefs`, `single` | ~7,100 | 2026-12-03 13:23 UTC, `98281ca` | #34–43; #3 still present |
| 4 | Instruments and effects | `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`, `transform` | ~11,200 | 2026-12-03 13:28 UTC, `98281ca` | #44–53 |
| 5 | Song model and editing | `model`, `editops`, `selkeep`, `actions`, `follow`, `demo`, `demo_song3` | ~7,400 | 2026-12-03 13:32 UTC, `98281ca` | #54–64 (#64 is in `app.rs`, seen in passing) |
| 6a | Interface: main views | `app`, `arrange`, `session`, `detail` | ~15,500 | 2026-12-03 13:38 UTC, `98281ca` | #65–72; #56 and #64 confirmed |
| 6b | Interface: panels and dialogs | `browser`, `clippanel`, `controlbar`, `craftdlg`, `craftui`, `device_about`, `device_modes`, `devview`, `dialogs`, `docs`, `glkeep`, `grainview`, `help`, `icons`, `kitview`, `menubar`, `menus`, `rackview`, `theme`, `widgets`, `zoneview` | ~13,500 | 2026-12-03 13:43 UTC, `98281ca` | #73–82 |
| 7 | Tests and the rest | the test modules in `engine.rs` (from line 5399, skipped in part 1), `golden`, `stress`, `codec_tests`, `bench`, `main`, `build.rs` and the golden data in `tests/` (every other file in `src/` is in a part above) | ~5,000 | 2026-12-03 13:47 UTC, `98281ca` | #83–96 |
| 8 | Tools, build scripts and workflows | `tools/`, `build-linux.sh`, `.github/` | ~1,500 | 2026-12-03 14:03 UTC, `cf199d9` | #97–112; #14–16 still present, #11–13 fixed in the code |

The full read of `src/` was finished on 2026-12-03 at 13:47 UTC, at commit `98281ca`: 80 new
findings (#17–96), and every earlier open finding re-checked and still present.

Each part is one careful read, not a proof: findings come from reading the code, not running it,
until a test shows them.

## Work list

Every finding, by category and then priority. Work from the top of a category, or pick all the
**High** ones first; open the finding's section below for where it is and how to fix it. When a
fix goes in, fill in **Fixed** here and in its section, and tick its box; fill in **Verified** once
it is checked. On 2026-12-03 the list holds 13 High, 51 Medium and 47 Low findings and one Info,
one of them verified.

| # | Category | Priority | Finding | Status | Found | Fixed | Verified |
|---|---|---|---|---|---|---|---|
| 1 | Audio engine | High | A panic in a worker thread freezes the audio thread for good | Open | 2026-12-03 02:32 | | |
| 5 | Audio engine | Low | The worker pool allocates on the audio thread every block | Open | 2026-12-03 02:32 | | |
| 17 | Audio engine | High | The arrangement loop drops notes on its first beat | Open | 2026-12-03 13:10 | | |
| 18 | Audio engine | Medium | Long recordings reallocate the take on the audio thread | Open | 2026-12-03 13:10 | | |
| 20 | Audio engine | Medium | Many more allocations on the audio thread every block | Open | 2026-12-03 13:10 | | |
| 21 | Audio engine | Medium | The output waits on a lock shared with the input callback | Open | 2026-12-03 13:10 | | |
| 22 | Audio engine | Medium | An Arpeggiator switched off and on keeps released keys and bursts notes | Open | 2026-12-03 13:10 | | |
| 19 | Audio engine | Low | The worker threads are started on the audio thread | Open | 2026-12-03 13:10 | | |
| 23 | Audio engine | Low | Launching a scene with a tempo clones the whole Set under the lock | Open | 2026-12-03 13:10 | | |
| 24 | Audio engine | Low | A Hi-Quality effect on a wider bus allocates on the audio thread | Open | 2026-12-03 13:10 | | |
| 25 | Audio engine | Low | The FFT quietly takes a lock, or skips the transform, on bad input | Open | 2026-12-03 13:10 | | |
| 2 | Security and network | Medium | Network Sync takes gossiped addresses without limit or check | Open | 2026-12-03 02:32 | | |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Open | 2026-12-03 02:32 | | |
| 7 | Security and network | Low | A symbolic link in the MCP folder leads outside it | Open | 2026-12-03 02:32 | | |
| 8 | Security and network | Info | Anyone on the network can change tempo and start/stop | Open | 2026-12-03 02:32 | | |
| 26 | Security and network | High | One forged Network Sync packet stops playback | Open | 2026-12-03 13:18 | | |
| 27 | Security and network | Medium | One packet freezes the session's tempo for good | Open | 2026-12-03 13:18 | | |
| 29 | Security and network | Medium | A stream of UDP packets stops Network Sync from sending | Open | 2026-12-03 13:18 | | |
| 31 | Security and network | Low | The MCP server accepts `Origin: null` and a missing Host | Open | 2026-12-03 13:18 | | |
| 32 | Security and network | Low | A link in the Automation folder lets screenshots be written outside it | Open | 2026-12-03 13:18 | | |
| 30 | MIDI | Medium | Sending MIDI out can stall the audio thread, and its queue has no limit | Open | 2026-12-03 13:18 | | |
| 28 | Interface | Medium | A clip with a huge length freezes the window | Open | 2026-12-03 13:18 | | |
| 33 | Interface | Low | Settings > MCP can crash on a hand-edited token | Open | 2026-12-03 13:18 | | |
| 68 | Interface | High | Every save and autosave holds the audio lock while plug-ins give their state | Open | 2026-12-03 13:38 | | |
| 65 | Interface | Medium | Deleting or inserting a scene while clips play switches tracks to other clips | Open | 2026-12-03 13:38 | | |
| 66 | Interface | Medium | The note editor copies the whole Set every frame when folded to the scale | Open | 2026-12-03 13:38 | | |
| 67 | Interface | Medium | A very long note or clip freezes the editors | Open | 2026-12-03 13:38 | | |
| 69 | Interface | Medium | Capture Scene's copies share ids with the originals, so edits hit the wrong clip | Open | 2026-12-03 13:38 | | |
| 70 | Interface | Low | Hot-swap can put an instrument on an audio track, or a second one on a MIDI track | Open | 2026-12-03 13:38 | | |
| 71 | Interface | Low | Dragging a track header in Session View ignores groups | Open | 2026-12-03 13:38 | | |
| 72 | Interface | Low | Deleting a device leaves its automation lanes and modulator targets behind | Open | 2026-12-03 13:38 | | |
| 73 | Interface | Medium | Typing "nan" as the tempo sets a NaN tempo | Open | 2026-12-03 13:43 | | |
| 74 | Interface | Medium | Extract Chain on a return or main track deletes the chain | Open | 2026-12-03 13:43 | | |
| 75 | Interface | Medium | The browser reads folders from disk every frame in Current Project and User Library | Open | 2026-12-03 13:43 | | |
| 79 | Interface | Medium | A rack's Auto Select fills the undo history while you play | Open | 2026-12-03 13:43 | | |
| 76 | Interface | Low | Show Similar Files freezes the window while it analyses every sample | Open | 2026-12-03 13:43 | | |
| 77 | Interface | Low | The Groove chooser reads every groove file every frame while open | Open | 2026-12-03 13:43 | | |
| 78 | Interface | Low | The Date Modified column asks the disk for every file's date every frame | Open | 2026-12-03 13:43 | | |
| 80 | Interface | Low | A very short fader jumps to +6 dB when pressed | Open | 2026-12-03 13:43 | | |
| 81 | Interface | Low | The Rename dialog can rename the wrong clip or track if the Set changes | Open | 2026-12-03 13:43 | | |
| 82 | Interface | Low | The interface takes the engine lock every frame to read the sample rate | Open | 2026-12-03 13:43 | | |
| 86 | Tests and startup | High | If the DirectX/Vulkan/Metal renderer can't start, AbleCraft never opens again | Open | 2026-12-03 13:47 | | |
| 83 | Tests and startup | Medium | The "sounds the same with threads" tests can pass without testing anything | Open | 2026-12-03 13:47 | | |
| 88 | Tests and startup | Medium | `--export` can export the demo song instead and still report success | Open | 2026-12-03 13:47 | | |
| 89 | Tests and startup | Medium | The device golden test checks nothing for 19 of its runs | Open | 2026-12-03 13:47 | | |
| 90 | Tests and startup | Medium | The worst findings (#1, #17, #34, #55) have no test | Open | 2026-12-03 13:47 | | |
| 84 | Tests and startup | Low | `new_devices_are_made_outside_the_lock` fails at random | Open | 2026-12-03 13:47 | | |
| 85 | Tests and startup | Low | The Network Sync test depends on timing | Open | 2026-12-03 13:47 | | |
| 87 | Tests and startup | Low | A second launch drops `--control` and `--arrangement` | Open | 2026-12-03 13:47 | | |
| 91 | Tests and startup | Low | Any value of ABLECRAFT_WRITE_GOLDEN rewrites the golden data | Open | 2026-12-03 13:47 | | |
| 92 | Tests and startup | Low | Command-line typos are read as Set names | Open | 2026-12-03 13:47 | | |
| 93 | Tests and startup | Low | The codec and export tests only check the left channel | Open | 2026-12-03 13:47 | | |
| 94 | Tests and startup | Low | A test opens the machine's real audio devices | Open | 2026-12-03 13:47 | | |
| 95 | Tests and startup | Low | The benchmark sends note-offs on the wrong channel | Open | 2026-12-03 13:47 | | |
| 96 | Tests and startup | Low | A missing icon file builds the Windows exe without its icon, silently | Open | 2026-12-03 13:47 | | |
| 3 | Files | Medium | A compressed Set or preset can unpack to any size (gzip bomb) | Open | 2026-12-03 02:32 | | |
| 34 | Files | High | Opening a Set or preset with bad loop values crashes AbleCraft | Open | 2026-12-03 13:23 | | |
| 36 | Files | High | On Windows, a Set or SFZ can make AbleCraft send your sign-in to another computer | Open | 2026-12-03 13:23 | | |
| 35 | Files | Medium | A Set can load with a NaN tempo, volume or setting | Open | 2026-12-03 13:23 | | |
| 37 | Files | Medium | A small Set can use up all memory through its track and scene counts | Open | 2026-12-03 13:23 | | |
| 38 | Files | Medium | A small SFZ can hang AbleCraft or use up its memory | Open | 2026-12-03 13:23 | | |
| 39 | Files | Medium | A Set with many missing samples can freeze AbleCraft while it opens | Open | 2026-12-03 13:23 | | |
| 40 | Files | Medium | Load IR on a return or main track always fails | Open | 2026-12-03 13:23 | | |
| 41 | Files | Medium | Loading a second SoundFont can replace the samples a saved Set uses | Open | 2026-12-03 13:23 | | |
| 42 | Files | Low | A hostile SoundFont can fill the disk | Open | 2026-12-03 13:23 | | |
| 43 | Files | Low | Separate Stems on a long file can run out of memory | Open | 2026-12-03 13:23 | | |
| 44 | Instruments and effects | High | Automating the Convolution Reverb rebuilds it on the audio thread every block | Open | 2026-12-03 13:28 | | |
| 47 | Instruments and effects | Medium | One NaN sample stays in the effects' feedback loops for good | Open | 2026-12-03 13:28 | | |
| 45 | Instruments and effects | Medium | Grain Studio allocates hundreds of strings on the audio thread every block | Open | 2026-12-03 13:28 | | |
| 46 | Instruments and effects | Medium | Pitch Correct does nothing at 96 kHz and above | Open | 2026-12-03 13:28 | | |
| 48 | Instruments and effects | Medium | Resonators, Three-Band Dynamics and the Vocoder allocate on the audio thread | Open | 2026-12-03 13:28 | | |
| 49 | Instruments and effects | Medium | Loading a sample into Cycle Blend stalls the audio | Open | 2026-12-03 13:28 | | |
| 52 | Instruments and effects | Medium | A synced Tempo Echo longer than 4.5 s is cut short, and Wobble reads past it | Open | 2026-12-03 13:28 | | |
| 53 | Instruments and effects | Medium | Clip transforms crash on a selection that points past the last note | Open | 2026-12-03 13:28 | | |
| 50 | Instruments and effects | Low | With the sustain pedal down, the Duo Synth's held-note list grows without limit | Open | 2026-12-03 13:28 | | |
| 51 | Instruments and effects | Low | Automating a drum kit macro allocates a string per mapping | Open | 2026-12-03 13:28 | | |
| 54 | Song model and editing | High | Cut, Delete, Insert and Paste Time leave tempo, Main, return and take lanes behind | Open | 2026-12-03 13:32 | | |
| 55 | Song model and editing | High | Take lanes and samples inside racks are silent after a Set is reopened | Open | 2026-12-03 13:32 | | |
| 56 | Song model and editing | Medium | Deleting a return leaves sends, send automation and mappings on the wrong return | Open | 2026-12-03 13:32 | | |
| 57 | Song model and editing | Medium | Paste Time puts automation on whichever lane is in the same position | Open | 2026-12-03 13:32 | | |
| 58 | Song model and editing | Medium | A Set can hand out duplicate ids, and a 0 time signature or tempo is not repaired | Open | 2026-12-03 13:32 | | |
| 59 | Song model and editing | Medium | Changing a warped clip's BPM leaves its warp markers behind | Open | 2026-12-03 13:32 | | |
| 60 | Song model and editing | Medium | The tempo follower does heavy work on the audio thread once a second | Open | 2026-12-03 13:32 | | |
| 61 | Song model and editing | Medium | Insert MIDI Clip crashes when the Set has no tracks | Open | 2026-12-03 13:32 | | |
| 64 | Song model and editing | Medium | A pasted or duplicated track's automation and modulators still point at the original's devices | Open | 2026-12-03 13:32 | | |
| 62 | Song model and editing | Low | Consolidate keeps notes that are never heard | Open | 2026-12-03 13:32 | | |
| 63 | Song model and editing | Low | Grouping tracks from different groups splits another group | Open | 2026-12-03 13:32 | | |
| 12 | Build and release | High | Recording is silent in the macOS builds | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 13 | Build and release | Medium | A release mixes builds from different commits | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 11 | Build and release | Medium | A second macOS workflow builds every push twice | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 16 | Build and release | Medium | The Windows program is not signed, so SmartScreen warns about it | Open | 2026-12-03 12:13 | | |
| 98 | Build and release | High | A commit whose tests fail is still published as the Latest release | Open | 2026-12-03 14:03 | | |
| 103 | Build and release | High | The macOS builds are not notarized, so macOS blocks them | Open | 2026-12-03 14:03 | | |
| 97 | Build and release | Medium | Running Build by hand on any branch publishes that branch as the Latest release | Open | 2026-12-03 14:03 | | |
| 100 | Build and release | Medium | The Linux release is packed by an unpinned, unchecked download | Open | 2026-12-03 14:03 | | |
| 105 | Build and release | Low | One Build run can cancel another branch's, and Build has no token limits | Open | 2026-12-03 14:03 | | |
| 107 | Build and release | Low | The release job and the packaging scripts read the version differently | Open | 2026-12-03 14:03 | | |
| 4 | CI | Medium | CI never ran the tests | Verified | 2026-12-03 02:32 | 2026-12-03 02:32 | 2026-12-03 02:51 |
| 14 | CI | Low | The review report points to a full list that does not exist | Open | 2026-12-03 11:50 | | |
| 15 | CI | Low | A failure before the build shows "No such file" instead of the real error | Open | 2026-12-03 11:50 | | |
| 99 | CI | Medium | A branch name with a quote can overwrite or close another branch's fix list | Open | 2026-12-03 14:03 | | |
| 101 | CI | Medium | If clippy cannot run, the fix list says "0 findings" | Open | 2026-12-03 14:03 | | |
| 106 | CI | Low | Two quick pushes to a new branch can make two fix-list issues | Open | 2026-12-03 14:03 | | |
| 108 | CI | Low | A cut-off report keeps empty lint headings | Open | 2026-12-03 14:03 | | |
| 109 | CI | Low | The fix-list issue never says whether the tests passed | Open | 2026-12-03 14:03 | | |
| 102 | Tools and check scripts | Medium | The check scripts cannot fail | Open | 2026-12-03 14:03 | | |
| 104 | Tools and check scripts | Low | `single-instance-check.py` crashes with NameError when AbleCraft doesn't start | Open | 2026-12-03 14:03 | | |
| 110 | Tools and check scripts | Low | `mcp-batch-undo-check.py` crashes on an error answer | Open | 2026-12-03 14:03 | | |
| 111 | Tools and check scripts | Low | `remove-unused-files.ps1`: the soundcraft-dsp part is stale and its module test can misfire | Open | 2026-12-03 14:03 | | |
| 112 | Tools and check scripts | Low | The packaging and check scripts leave temporary folders behind | Open | 2026-12-03 14:03 | | |
| 9 | Code quality | Low | About 290 clippy findings, all style | Open | 2026-12-03 02:32 | | |
| 10 | Dependencies | Low | `url` 2.5.8 has a known hole; one crate is yanked | Open | 2026-12-03 02:51 | | |

## Audio engine

### - [ ] 1. A panic in a worker thread freezes the audio thread (High)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 13:10 UTC, still present (part 1 of the full review)

`src/engine.rs:298` (`Pool::new`) and `Pool::run`: each worker runs `job.run()` and then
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

### - [ ] 5. The worker pool allocates on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 13:10 UTC, still present (part 1 of the full review)

`src/engine.rs:317`: `let mut mine = vec![];` is filled every block. An allocation on the audio
thread can wait on the memory allocator's lock.

**Fix:** keep a `Vec<DevJob>` in the pool (or in `Rt`) and `clear()` it each block, or run the
local jobs straight from the `jobs` slice by index (`k % (w + 1) == 0`) plus a small fixed array
for the ones a full queue sent back.

### - [ ] 17. The arrangement loop drops notes on its first beat (High)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca` (part 1 of the full `src/` review)

`src/engine.rs:2583` (`render_chunk`): the block that crosses the loop end only emits notes up to
the end (`a_lim`), but the playhead still moves forward by the whole block (`self.beat += span`),
and the wrap at `:2563` only subtracts `loop_len`. So the next block starts at
`loop_start + overshoot`, and a note exactly on the loop start fails `g < lo` in `emit_notes`.
Audio clips also play a short piece from past the loop end.

Example: loop 0–16 beats, a note at beat 0, 44.1 kHz. The block covering 15.999–16.002 stops at
16.0, the next starts at about 0.0015, and the downbeat note is never played on any repeat.

**Fix:** split the block at the loop end, so the next block starts exactly at `loop_start`; or,
when wrapping, also emit notes and mix audio for the rest of the block from `loop_start`. Add a
test with a note on the loop start that must sound on every pass.

### - [ ] 18. Long recordings reallocate the take on the audio thread (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`

`src/engine.rs:2886`: each take is a `Vec<f32>` grown with `push` in the audio callback, under the
engine lock. Every time it doubles, the whole take is copied there: on a 10-minute stereo take at
48 kHz (about 230 MB) one copy moves about 128 MB in a single callback, tens of milliseconds
against a 1–5 ms buffer, so both the output and the recording glitch.

**Fix:** pass the input to a writer thread through a lock-free ring, or record into fixed chunks
that another thread reserves ahead of time.

### - [ ] 19. The worker threads are started on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`

`src/engine.rs:2644`: `Pool::new(threads - 1)` is called from `render_chunk`, so the operating
system threads are created (and their names formatted) in the audio callback, under the engine
lock: the first time multithreading starts, and whenever the thread setting changes during
playback. That can take milliseconds and drop a buffer.

**Fix:** build or resize the pool on the interface side (in `sync_with`, or when `perf::THREADS`
changes) and only hand it over under the lock.

### - [ ] 20. Many more allocations on the audio thread every block (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`

Beyond #5, the audio thread allocates on every block in: `process_rack` (`src/engine.rs:4432`,
two `vec![0.0; n]` per rack), `mix_out` (`:3367`, `send_vals`), `render_chunk` (`:2587`,
`send_pre`; `:2665`/`:2671`, `taps`/`audio_in`), `modulate` (`:1819`, a clone of `mod_targets`;
`:1701`, `notes`), `input_channels` (`:1660`, a `to_vec` per monitored or Ext track, used at
`:2870`/`:4146`/`:4187`), `expression_msgs` (`:3637`), the Arpeggiator's `keys`/`seq`
(`:1562`–`:1566`), Chord's `shifts` (`:1176`), and `lag_block`/`sline` when a delay length
changes (`:788`/`:3389`). About 750 blocks a second, several allocations each: any wait on the
allocator's lock (the interface freeing a big Set, say) becomes a dropout.

**Fix:** fixed `[f32; CHUNK]` arrays, or scratch buffers kept in `DevRt`/`TrackRt`/`Rt` and cleared
each block. Fix together with #5.

### - [ ] 21. The output waits on a lock shared with the input callback (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`

`src/engine.rs:2548`: every chunk takes a blocking `lock()` on the sound-card input FIFO, which the
input callback also holds while it pushes a whole buffer and trims it (`:4756`–`:4764`). The input
callback can run on a lower-priority thread, so with an armed or monitored audio track the output
can miss its deadline (priority inversion).

**Fix:** a lock-free single-producer, single-consumer ring for the input; at least `try_lock`, and
count a busy lock as an input underrun.

### - [ ] 22. An Arpeggiator switched off and on keeps released keys and bursts notes (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`

`src/engine.rs:1558`: while a timed MIDI effect (Arpeggiator, Note Repeat) is off,
`midi_fx_timed_apply` is skipped (`:2915`), so its held keys miss their note-offs and
`st.next_step` keeps an old frame. When it is switched on again it plays keys no longer held, and
the `while let Some(at) = st.next_step` loop fires one step per missed interval, all at offset 0:
after 10 s off at 1/16 notes, about 80 note-ons in one block.

**Fix:** when the device is switched off or skipped, clear `held`, `next_step` and `sounding`, and
send note-offs for what it was playing; clamp `next_step` to at least `frame0` before the loop.

### - [ ] 23. Launching a scene with a tempo clones the whole Set under the lock (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`

`src/engine.rs:2203` (`launch_scene`): `(*song).clone()` of the whole Set, and freeing the old
`Arc<Song>`, both happen under the engine lock. The comment on `sync_with` measures this as 27 ms
on the stress-test Set, so the audio callback waits on `rt.lock()` and drops out.

**Fix:** keep the tempo in a field outside `Song`, or use `Arc::make_mut` when the count is 1, or
prepare the new Song before taking the lock, as `sync_song_counted` does.

### - [ ] 24. A Hi-Quality effect on a wider bus allocates on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`

`src/oversample.rs:234`: `widen()` pushes new `Lane`s, `big` buffers and key vectors in `process`
when an effect gets more channels than it was prepared for (more than 6), and an effect that was
never prepared runs `prepare_room` there (`:230`).

**Fix:** prepare for the widest bus the engine can send, or have the engine call `prepare` with the
real channel count when it syncs.

### - [ ] 25. The FFT quietly takes a lock, or skips the transform, on bad input (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`

`src/fft.rs:222`: `process_with_scratch` falls back to `process()`, which locks `self.scratch`,
when the caller's scratch is too small (a `Scratch::default()`, say), so a spectral effect can
take a mutex on every block without anyone noticing. And `run` returns without transforming when
the buffer is shorter than the plan, so the caller reads its input back as if it were a spectrum.

**Fix:** `debug_assert!` the scratch size instead of falling back to the lock, and make a short
buffer an assertion or an error, not a silent no-op.

## Security and network

### - [ ] 2. Network Sync takes gossiped addresses without limit or check (Medium)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 13:18 UTC, still present (part 2 of the full review)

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

### - [ ] 6. Access tokens do not come from the system's random source (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 13:18 UTC, still present (part 2); the Network Sync id at `src/netsync.rs:247` is made the same way

`src/mcp_live.rs:478` (`new_token`, also used for session ids) builds tokens from `RandomState`
hashes of the time and the process id. `RandomState`'s keys are random, so this is hard to guess in
practice, but it is not a cryptographic generator.

**Fix:** `getrandom::fill(&mut [0u8; 32])` and hex-encode it.

### - [ ] 7. A symbolic link in the MCP folder leads outside it (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 13:18 UTC, still present (part 2); the same gap is in `src/control.rs:75`, see #32

`src/mcp.rs:90` (`inside`) refuses `..`, absolute paths and drive letters, but a link inside the MCP
folder (`mixes -> /home/me`) still lets `open_set`, `save_set` and `export_audio` reach other
folders. Only someone who can already write to that folder can make such a link.

**Fix:** after joining, `canonicalize` the parent folder and check it `starts_with` the
canonicalized MCP folder; for a new file, check its parent, and refuse when the file itself is a
link (`symlink_metadata`).

### - [ ] 8. Anyone on the network can change tempo and start/stop (Info)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 13:18 UTC, still present (part 2); a forged "bye" packet (`src/netsync.rs:339`) also removes any peer from the list

By design (as with Ableton Link) Network Sync has no pairing or password: with it on, any device on
the same network can set the tempo and, when Start/Stop Sync is on, start and stop the transport.

**Fix:** say so next to the Network Sync setting. If it matters later, add an optional shared
session name or key that packets must carry (an HMAC over the packet with the key).

### - [ ] 26. One forged Network Sync packet stops playback (High)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca` (part 2 of the full `src/` review)

`src/netsync.rs:116` (`Packet::decode`) only checks that `phase` and `bps` are finite. With
`phase = bps = f64::MAX`, `session_now` (`:427`) overflows to infinity, `rem_euclid` makes it NaN,
and `trim_for` (`:375`) passes the NaN through (`NaN.abs() < 0.002` is false, and `clamp` keeps
NaN). `readout.set_trim(NaN)` reaches the audio thread (`src/engine.rs:2540`,
`bpf = tempo * (1 + trim)`), the playhead becomes NaN and stays NaN: clips and automation stop
until the transport is reset.

**Fix:** in `decode`, refuse a `bps` outside about 0–20 and a `phase` outside 0–quantum; have
`set_trim` store 0 for any value that is not finite.

### - [ ] 27. One packet freezes the session's tempo for good (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`

`src/netsync.rs:188`: `take` copies any larger tempo stamp, so one packet with
`tempo_st.0 = u64::MAX` sets it everywhere (every copy passes it on). `set_tempo` then computes
`self.tempo_st.0 + 1`: in release builds that wraps to 0, so every later tempo change has the
lowest stamp and is undone by the next packet; in debug builds it panics while holding the state
lock. `set_run` (`:197`) has the same `+ 1`, so start/stop locks the same way. It lasts until every
copy on the network restarts.

**Fix:** in `decode`, refuse stamp counters above a sane limit (say 2^48); use `saturating_add` in
`set_tempo` and `set_run`.

### - [ ] 29. A stream of UDP packets stops Network Sync from sending (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`

`src/netsync.rs:319`: the receive loop only ends when `recv_from` returns an error. While packets
keep arriving (even ones that fail `decode`), the sending, peer expiry and trim update below it
never run. Junk sent to port 20809 faster than it is read makes the other copies drop this one,
and its own peer list and trim go stale.

**Fix:** handle at most a fixed number of datagrams per round (say 64) or a time budget, then go on
to sending and expiry.

### - [ ] 31. The MCP server accepts `Origin: null` and a missing Host (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`

`src/mcp_live.rs:357`: `Origin: null` is what sandboxed iframes, `data:` and `file://` pages send,
so the Origin check does not keep that web content out, and a request without a Host header is
accepted too. The access token still blocks such requests, so only one layer is weakened. The rest
of the MCP server held up: size and time limits, Host and token checks, connection slots and the
permission checks are sound.

**Fix:** refuse `Origin: null`, and refuse requests without a Host header (HTTP/1.1 requires it).

### - [ ] 32. A link in the Automation folder lets screenshots be written outside it (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`

`src/control.rs:75` (`write_shot`) refuses `..`, absolute paths and drive letters, but joins the name
to `Automation/` without checking for links, the same gap as #7. With `Automation/out -> ~/.config`,
`ui.screenshot {path: "out/autostart.png"}` writes outside the folder.

**Fix:** as for #7: canonicalize the parent folder, check it is still under `Automation/`, and
refuse when the target is itself a link. One shared helper for both.

## MIDI

### - [ ] 30. Sending MIDI out can stall the audio thread, and its queue has no limit (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`

`src/midi_out.rs:21`: the engine's `send_midi_out` (`src/engine.rs:3754`) calls `tx.send` on an
unbounded `std::sync::mpsc::channel` for every note and controller message. That channel allocates
a new block every few dozen messages, on the audio thread, and `ext_on.push` there can allocate too.
If the port's send blocks (a stuck driver or virtual port), messages pile up until memory runs out.
MIDI input, MIDI files, control-surface and pad decoding showed no panics on bad data.

**Fix:** a fixed-size lock-free ring that drops on overflow, and give `ext_on` its capacity up
front.

## Interface

### - [ ] 28. A clip with a huge length freezes the window (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`

`src/mpe.rs:34`: the MPE tab draws bar lines with `while b <= len { b += bar }`, where `len` is the
clip's length or its last note's end, and nothing limits either: `parse_notes` (`src/mcp.rs:149`)
takes any finite `start` and `length`, `set_clip_notes` (`src/mcp.rs:516`) any `bars >= 0.25`, and
imported MIDI files can place notes far out. Near 1e16 beats `b += bar` stops changing `b`, so the
loop never ends; well below that it still draws billions of lines a frame. An assistant at Edit
level sending `start: 1e300` is enough.

**Fix:** limit note start, note length and clip length in `parse_notes`, `set_clip_notes` and the
MIDI import (for example to `MAX_BAR` bars), and draw only the visible bar lines (or cap the count).

### - [ ] 33. Settings > MCP can crash on a hand-edited token (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`

`src/mcp_live.rs:1652`: `&self.prefs.mcp_token[..8]` slices bytes, so a non-ASCII token in the
preferences file panics when byte 8 falls inside a character, as Settings > MCP draws.

**Fix:** `self.prefs.mcp_token.chars().take(8).collect::<String>()`.

### - [ ] 65. Deleting or inserting a scene while clips play switches tracks to other clips (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca` (part 6a of the full `src/` review)

`src/app.rs:2401`: `delete_scene`, `insert_scene` and the scene insert in `duplicate_selected`
(`:2692`) shift every track's slots, but the engine's playing slot (`PlayState.slot`) and queued
launches keep their old numbers, and `sync_song` only checks whether that slot is now empty. A clip
plays in scene 3 and scene 4 has a clip on that track: delete scene 1, and the scene 4 clip plays
instead. Insert a scene above a playing clip: it stops, or the clip from the row above plays.

**Fix:** after changing the slot lists, take the engine lock and shift each track's playing and
queued slot numbers the same way, as `move_session_clip` already does (`:2540`).

### - [ ] 66. The note editor copies the whole Set every frame when folded to the scale (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`

`src/detail.rs:1475`: with Fold set to the scale, the note editor calls `self.song.clone()` every
frame to ask `in_scale`, which needs only the key and scale. On a big Set that copies everything 60
times a second: stutter, CPU and memory taken from the audio. The same clone is at `:899` and in
`snap_notes_to_scale` (`src/app.rs:2205`).

**Fix:** borrow `self.song`, or copy just the key and scale.

### - [ ] 67. A very long note or clip freezes the editors (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`

The same kind of loop as #28, in three more places: E+click to split a note scans every grid step of
the note's length (`src/detail.rs:2172`); the clip envelope editor draws one grid line per beat over
the clip length (`:1119`, `while b <= len`); and arrangement loop seams draw one line per loop pass
(`src/arrange.rs:520`). A note of 1e9 beats (imported, or made by an assistant) hangs E+click; near
1e16 the envelope loop never ends, because `b += 1.0` stops changing `b`.

**Fix:** search for the split only near the click, draw only visible grid lines with a cap, and
start the seam loop at the first visible pass with a cap (as `draw_clip_body_at` does with 256).
With #28's limits on note and clip lengths, these become safe too.

### - [ ] 68. Every save and autosave holds the audio lock while plug-ins give their state (High)

- **Status:** Open
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`

`src/app.rs:3690` (`set_json_of`) holds the engine lock while it asks every hosted plug-in for its
whole state, then copies the Set, turns it into JSON and writes it on the interface thread.
Autosave does this every `autosave_secs`. With a few sample-based plug-ins whose state is several
MB, every autosave makes the audio click, and on a big Set the window freezes for the write.

**Fix:** take each plug-in's state with a short lock (or `try_lock`) and let go between plug-ins;
serialize and write a copy on a worker thread.

### - [ ] 69. Capture Scene's copies share ids with the originals, so edits hit the wrong clip (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`

`src/app.rs:2244`: Capture Scene puts copies of the playing clips into the new scene without new
ids, though every other copy calls `new_clip_id`. `selkeep` finds a selected clip by the first clip
on the track with its id (`src/selkeep.rs:265`), so after an edit on a captured clip the selection
and Clip View jump to the original, and the next note edit changes the original.

**Fix:** `c.id = crate::model::new_clip_id()` on each captured clip.

### - [ ] 70. Hot-swap can put an instrument on an audio track, or a second one on a MIDI track (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`

`src/app.rs:2849` (`hot_swap_with`) replaces a device with anything from the browser, without the
checks `place_device` and Paste Device make (instruments only on MIDI tracks, one instrument, MIDI
effects before it). Hot-swap an EQ on an audio track for a synth, or an Arpeggiator on a MIDI track
for a second synth.

**Fix:** refuse those swaps in `hot_swap_with`, or send the swap through `place_device`'s rules.

### - [ ] 71. Dragging a track header in Session View ignores groups (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`

`src/app.rs:2423` (`move_track`) moves one row: a group header moves without its tracks, a grouped
track can leave its group's range with its group still set, and the drop place counts raw track
numbers while the drag (`src/session.rs:921`) measures shown columns, which leave out folded tracks.
Dragging a folded group one column moves it in between its own children (as in #63).

**Fix:** move a group together with its tracks, update `t.group` (or forbid leaving the group), and
turn shown-column steps into track numbers.

### - [ ] 72. Deleting a device leaves its automation lanes and modulator targets behind (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`

`src/app.rs:2652` (Del in `delete_selected`) and the device menu's Delete (`src/detail.rs:141`) only
remove the device; `Song::fix` does not clean up. Its automation lanes and Clip View envelopes stay
as orphans, and modulators keep a dead target that, after an id collision (#64), can land on
another device.

**Fix:** when a device is removed, drop lanes and envelopes on its id (racked devices included) and
remove it from every `mod_target` and `mod_more`.

### - [ ] 73. Typing "nan" as the tempo sets a NaN tempo (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca` (part 6b of the full `src/` review)

`src/controlbar.rs:422`: `parse::<f64>()` accepts "nan", and `NaN.clamp(20.0, 999.0)` stays NaN,
so the 20–999 limit does not apply. `Song::fix` does not check the tempo (#58), so the NaN reaches
the engine and is saved in the Set: every beat and time calculation becomes NaN.

**Fix:** accept a typed value only when `v.is_finite()`, here and in every other typed number
field; the same helper as #35.

### - [ ] 74. Extract Chain on a return or main track deletes the chain (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`

`src/rackview.rs:281`: only a rack on a regular track makes the new track, but
`drop_chain = Some(ci)` runs either way, so on a return or the main track the chain and its devices
are removed and nothing says why. Only Undo brings them back.

**Fix:** set `drop_chain` only when the new track was made; otherwise grey out the menu item or
show a note.

### - [ ] 75. The browser reads folders from disk every frame in Current Project and User Library (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`

`src/browser.rs:889`: with Places > Current Project open, `rows_for` lists up to three folder levels
of the Set's folder (`wav_files_in(dir, 400)`) on every frame, with no cache; Places > User Library
runs `create_dir_all` for every user folder every frame (`:664`). A Set in a big folder or on a
network drive makes the interface stutter.

**Fix:** cache the lists as `folder_items` does, and refresh them in `refresh_folders()`.

### - [ ] 76. Show Similar Files freezes the window while it analyses every sample (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`

`src/browser.rs:1705`: Show Similar Files scans every Places folder and opens and analyses every
candidate before it returns, on the interface thread and with no cap. With a library of thousands
of samples the window stops responding until it is done.

**Fix:** run it on a worker thread with a progress note, and cap the candidates (or reuse cached
features).

### - [ ] 77. The Groove chooser reads every groove file every frame while open (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`

`src/clippanel.rs:520`: the menu calls `scan_dir` and `load_groove` on every file in
`User Library/Grooves` on each frame it is open, so with many grooves the menu lags.

**Fix:** build the list once when the menu opens, or cache it and refresh in `refresh_folders`.

### - [ ] 78. The Date Modified column asks the disk for every file's date every frame (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`

`src/browser.rs:1639`: every row is drawn each frame and calls `std::fs::metadata`, so a folder with
thousands of files makes thousands of file-system calls a frame; slow on network drives.

**Fix:** cache the dates per path, as `file_size` already does for sizes.

### - [ ] 79. A rack's Auto Select fills the undo history while you play (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`

`src/rackview.rs:50`: each time the playing chain changes, the code sets `nd.sel_chain` and
`*changed = true`, which becomes an undo step. Playing across key-split chains fills the history
with chain selections, pushing real edits out past the undo limit, and marks an untouched Set as
needing a save.

**Fix:** keep the auto-selected chain as view state, not as an edit.

### - [ ] 80. A very short fader jumps to +6 dB when pressed (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`

`src/widgets.rs:453`: when the fader is 8 points tall or less, its track height is 0 or negative;
with no pointer movement `0/0` is NaN, `clamp` keeps it, and `meter_db(NaN)` falls through to 6.0.
Squeeze the mixer and press a fader without moving: +6 dB.

**Fix:** skip the drag maths unless the height is above 1, and keep the old value when the result
is not finite.

### - [ ] 81. The Rename dialog can rename the wrong clip or track if the Set changes (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`

`src/dialogs.rs:1090`: the dialog remembers its target by position (`ClipSel::Slot(t, s)`,
`TrackRef`). If tracks, scenes or clips move while it is open (an assistant's edit over MCP, or an
undo), OK names whatever is now at that position.

**Fix:** store the clip's, track's or scene's id and look it up again on OK, or close the dialog
when the Set changes.

### - [ ] 82. The interface takes the engine lock every frame to read the sample rate (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`

`src/controlbar.rs:899` reads `self.engine.lock().sr` on every frame, and `src/browser.rs:1779`
locks the engine every frame while a preview waveform shows. The interface then waits on audio
blocks, and the audio thread can wait on the interface.

**Fix:** read `self.rv.sr`, as `:866` already does, and report the preview position through `rv`.

The browser has no rename, delete or move actions on files (it only adds and removes Places
folders), so it cannot lose files.

## Files

### - [ ] 3. A compressed Set or preset can unpack to any size (Medium)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 13:23 UTC, still present (part 3 of the full review)

`src/library.rs:115` (`read_maybe_gz`, used for `.als` Sets and `.adg`/`.adv` presets): the gzip
stream is unpacked with `read_to_string` and no limit. A small file (a few MB) built to unpack to
tens of GB makes AbleCraft use up the memory and be killed, which breaks the never-crash rule for
files downloaded from anywhere.

**Fix:** `GzDecoder::new(&raw[..]).take(LIMIT + 1).read_to_string(...)` with a limit such as
512 MB, and return "too big to open" when more than `LIMIT` bytes come out.

### - [ ] 34. Opening a Set or preset with bad loop values crashes AbleCraft (High)

- **Status:** Open
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca` (part 3 of the full `src/` review)

`src/als.rs:1071` (`read_clip`): `c.start_marker = (...).clamp(0.0, c.length - 0.0625)` panics when
the upper bound is below 0 or NaN, and the loop values come from the file unchecked. A MidiClip with
`<LoopStart Value="-1e308"/>` and no LoopEnd gives a length of 0 and `clamp(0.0, -0.0625)` panics
("min > max"); `Value="-inf"` gives a NaN length and panics too. A downloaded `.als` takes
AbleCraft down, against the never-crash rule.

**Fix:** drop loop and marker values that are not finite or out of range (say beyond ±1e6 beats)
before the arithmetic, and use `.max(0.0).min(hi.max(0.0))` instead of `clamp`, which can never
panic. Add a test that opens such a clip.

### - [ ] 35. A Set can load with a NaN tempo, volume or setting (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`

`src/als.rs:487`: Rust's number parser accepts "NaN" and "inf", and `clamp` passes NaN straight
through. The tempo (`:487`), track volume, pan and sends (`:580`–`:589`), chain volume and pan
(`:729`–`:731`), device settings in `apply_settings` (`:912`) and automation values
(`AutoConv::norm`) are only clamped, and `Song::fix` does not repair them. A NaN tempo makes every
beat-to-sample conversion NaN (and leads into #34's panic); a NaN volume carries through the mix to
the main output.

**Fix:** parse numbers through one helper that refuses values that are not finite
(`.filter(|v| v.is_finite())`) before clamping.

### - [ ] 36. On Windows, a Set or SFZ can make AbleCraft send your sign-in to another computer (High)

- **Status:** Open
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`

`src/library.rs:163` (`locate_sample`) calls `is_file()` on whatever absolute `FileRef/Path` a Set
or preset names, and `src/sfz.rs:240` does the same with `dir.join(sample)`. A network path such as
`\\attacker.example\s\kick.wav` makes Windows connect to that computer and send the user's NTLM
sign-in hash, and the window also stalls until the network times out.

**Fix:** before touching the file system, refuse network (UNC) paths, `\\?\` and `\\.\` device
paths, and absolute paths on a network drive; for relative paths, refuse `..` steps that lead out of
the Set's folder.

### - [ ] 37. A small Set can use up all memory through its track and scene counts (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`

`src/als.rs:531`: nothing limits the number of scenes or tracks, and every track's slots are
resized to the largest count (`t.slots.resize(rows, None)` at `:673`, and again in `Song::fix`), so
memory grows as tracks × scenes. A few MB of gzip that unpacks to 200,000 scenes and 2,000 tracks is
400 million clip slots, hundreds of GB.

**Fix:** cap scenes and tracks while parsing (for example 1,000 each) and refuse the Set past that.
Do it together with #3.

### - [ ] 38. A small SFZ can hang AbleCraft or use up its memory (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`

`src/sfz.rs:143`: `#define` replacements run one after another over the whole text, with no limit on
how many there are or how far the text grows, and a define's value can name another define. 26
defines that each double the next, plus 10,000 uses, grow the text to about 2^26 × 10 KB; 100,000
defines over a 10 MB file is about 10^12 byte operations, a frozen window.

**Fix:** read at most 256 defines, replace in one pass, and stop with an error once the text grows
past a fixed size (a multiple of the original, or a fixed number of MB).

### - [ ] 39. A Set with many missing samples can freeze AbleCraft while it opens (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`

`src/library.rs:167` (`locate_sample`): for each sample not found where the file says, it walks the
Set's folder and every Places folder four levels deep (up to 20,000 entries each), with nothing
cached between samples. 5,000 missing samples and a 100,000-file library is about 500 million
directory entries. `rack_pads` also calls `Prefs::load()` every time it runs (`:191`).

**Fix:** walk the folders once per load into a lowercase name → path map and look each sample up in
it, with an overall limit on entries or time; load the preferences once.

### - [ ] 40. Load IR on a return or main track always fails (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`

`src/filedlg.rs:63`: `edit_device` only searches `self.song.tracks`, not the returns or the main
track. Load IR... on a Convolution Reverb on Return A (the usual place for one) never sets the IR,
and the status line wrongly says "The device was removed before its file was chosen".

**Fix:** search `self.song.all_tracks_mut()`, or chain the returns and main track onto the loop.

### - [ ] 41. Loading a second SoundFont can replace the samples a saved Set uses (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`

`src/sf2.rs:28`: extracted samples go to `SoundFonts/<cleaned file name>/<preset> <start>-<end>.wav`.
Two different `.sf2` files with the same name (or names that clean to the same thing, "Piano?" and
"Piano_") write over each other's samples, and so do two regions with the same span at different
sample rates (the rate is in the key but not the file name). Reopening the first Set then plays the
other font's audio, with nothing to say so.

**Fix:** name the folder after a hash of the `.sf2`'s contents (or its path) plus its name, put the
rate in the file name, and skip the write when an identical file is already there.

### - [ ] 42. A hostile SoundFont can fill the disk (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`

`src/sf2.rs:50`: each of up to 512 regions writes its stretch of the sample pool as its own 32-bit
float WAV (twice the size of the 16-bit pool), and nothing limits the total. A 100 MB `.sf2` whose
512 regions each cover nearly the whole pool writes about 100 GB.

**Fix:** limit the bytes written per font (a small multiple of the pool) and stop with a note past
it; better, write each sample's whole stretch once and give zones offsets into it.

### - [ ] 43. Separate Stems on a long file can run out of memory (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`

`src/stems.rs:82` (`separate`) keeps two complex spectrograms, three magnitude grids and eight
complex stem spectra for the whole file at once. A 60-minute stereo 48 kHz recording needs about
32 GB, so AbleCraft is killed and unsaved work is lost.

**Fix:** refuse clips past a set length, or process in overlapping chunks: the medians only look
±8 frames ahead, so masks and inverse transforms can run block by block.

## Instruments and effects

The engine calls a device's `set_param` on the audio thread for automation and modulators, so
anything `set_param` does counts as audio-thread work.

### - [ ] 44. Automating the Convolution Reverb rebuilds it on the audio thread every block (High)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca` (part 4 of the full `src/` review)

`src/convo.rs:293`: `set_param` calls `rebuild()` whenever Decay, Predelay, Low Cut or High Cut
changes. That builds the impulse response again (up to 10 s of samples, allocated and filtered),
runs an FFT of every partition on other threads (`crate::par::map`) and reallocates all lanes. With
an LFO or automation on one of them, that happens every 64-frame block: continuous dropouts, and the
reverb's tail resets each block.

**Fix:** have `set_param` only record the new settings; build the partitions on a thread that is
not the audio thread and swap the finished lanes in.

### - [ ] 45. Grain Studio allocates hundreds of strings on the audio thread every block (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`

`src/grain.rs:643`: `studio_value` calls `self.g(&mod_id(t, s))`, and `mod_id` is a `format!`, once
for each of 8 sources; `settle()` calls `studio_value` about 13 times per sounding voice per
sub-block. 16 held voices make about 1,700 allocations every 64 frames.

**Fix:** work out the 88 modulation-amount indices once in `of()` (a `[[usize; 8]; 11]` table) and
read `self.p.g(idx)` directly.

### - [ ] 46. Pitch Correct does nothing at 96 kHz and above (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`

`src/fx4.rs:1612` (`analyse`): 1,024 half-rate samples go to `detect_pitch(&self.work, sr * 0.5)`.
At 96 kHz the longest period is 800 samples, leaving a 224-sample window (under the 256 needed); at
192 kHz none. Pitch detection always fails, so the voice passes through unchanged at any setting.
Each analysis also allocates two `Vec`s (`d`, `cm` at `:516`/`:526`) on the audio thread.

**Fix:** size the window and the decimation from the sample rate (decimate to about 24 kHz), and
keep the pitch-detection buffers in `PitchCorrect`.

### - [ ] 47. One NaN sample stays in the effects' feedback loops for good (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`

`src/fx.rs:785`: AbleCraft's own delay lines and filter states never clear values that are not
finite, and the engine does not clean device output. One NaN in (from a hosted plug-in, or a NaN
setting as in #35) is written into the Tempo Echo's buffer and comes back every delay period until
the device is reset. The same in FilterDelay (`src/fx3.rs:339`), Resonators (`src/fx2.rs:557`),
GrainDelay (`src/fx3.rs:448`), MultiDrive (`src/fx4.rs:872`), Chorus (`src/fx4.rs:229`), DualReverb
(`src/fx4.rs:998`), the AutoFilter filter and comb (`src/fx.rs:444`, `:513`) and the Duo Synth's
filter (`src/inst/duo.rs:450`).

**Fix:** write `if x.is_finite() { x } else { 0.0 }` (or a flush helper, as the vendored DSP has)
into every feedback write and recursive state. A guard on each device's output in the engine
would also stop one device from spreading NaN to the rest of the mix.

### - [ ] 48. Resonators, Three-Band Dynamics and the Vocoder allocate on the audio thread (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`

Resonators collects `lens` into a `Vec<usize>` every block (`src/fx2.rs:541`); Three-Band Dynamics
builds `vec![[[0.0; 3]; 2]; n]` every block (`src/fx3.rs:622`); the Vocoder's `design()` builds 32
new filters in new `Vec`s whenever Low Band, High Band or Formant moves, so every block while one is
automated (`src/fx4.rs:700`).

**Fix:** a `[usize; RES_N]` array, a split buffer sized in `prepare`, and `set()` on the existing
filters in place.

### - [ ] 49. Loading a sample into Cycle Blend stalls the audio (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`

`src/cycleblend.rs:369`: `set_sample` runs the whole analysis (a mono copy, pitch tracking over up
to 8 s, up to 20,000 cycle extractions), and `sync_with` calls it while holding the engine lock,
which the audio thread needs. Dropping an 8 s sample onto a zone during playback makes the audio
wait tens to hundreds of milliseconds.

**Fix:** analyse in `prepare_devices` or on the interface side, and hand `set_sample` a ready
`Arc<Analysis>`.

### - [ ] 50. With the sustain pedal down, the Duo Synth's held-note list grows without limit (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`

`src/inst/duo.rs:306`: `note_off_id` adds every `(note, id)` pair not already listed, and each new
note id is new, so a long pedalled passage passes the 128 entries reserved and reallocates on the
audio thread, growing for as long as the pedal is down. The other instruments go by pitch only,
which caps them at 128.

**Fix:** keep one `(note, 0)` entry per pitch when one exists or the list is full (`queue_note`
already releases the whole pitch).

### - [ ] 51. Automating a drum kit macro allocates a string per mapping (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`

`src/fx.rs:1166` (`apply_macros`) builds `format!("macro{}", mac + 1)` for each mapping on every
`set_param` of a macro: a kit with 16 mappings and an LFO on Macro 1 makes 16 allocations a block.

**Fix:** read the macro by index, `self.p.g(4 + mac as usize)` (macro1–8 are settings 4–11).

### - [ ] 52. A synced Tempo Echo longer than 4.5 s is cut short, and Wobble reads past it (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`

`src/fx.rs:727`: the delay buffer holds 4.5 s, but sync allows up to 2 bars, which is longer below
about 107 BPM; the time is clamped to the buffer, so at 90 BPM a 2-bar echo comes at 4.5 s instead
of 5.33 s. Wobble then adds up to 0.004 × sample rate on top, past the end, and `read()` gets a
negative position and reads near the write head: clicks.

**Fix:** size the buffer for the longest synced time at the lowest tempo (or clamp and show it),
and clamp `cur + wob` to `len - 2` in `read`.

### - [ ] 53. Clip transforms crash on a selection that points past the last note (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`

`src/transform.rs:222`: Ornament, Strum (through `chord_groups`, `:75`), Span, Recombine, Velocity
Shaper, Time Warp and Connect index `c.notes[i]` directly, while Chop, Quantize and Glue check. If
notes are deleted (by another edit or undo) while a selection with higher indices is kept, running
one of them crashes AbleCraft.

**Fix:** drop selection indices `>= c.notes.len()` once, at the start of each tool or in the caller.

## Song model and editing

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

### - [ ] 54. Cut, Delete, Insert and Paste Time leave tempo, Main, return and take lanes behind (High)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca` (part 5 of the full `src/` review)

`src/model.rs:2750` (`delete_time`, `insert_time`, `paste_time`) moves only the regular tracks'
clips and automation, and the locators. The Main track's tempo and volume lanes, the returns'
automation, the time signature changes and the take lanes (their clips and comped ranges) stay
where they were. Delete bars 8–16 of a Set with a tempo ramp at bar 32: the music moves 8 bars
earlier, the ramp does not, and the drop plays at the wrong tempo; a 3/4 change lands in the wrong
bar; take lanes no longer line up, so comping copies the wrong audio.

**Fix:** shift `master.auto`, `returns[*].auto`, `sig_changes` and `takes[*].clips` / `comped` in
all three, the same way as the track lanes.

### - [ ] 55. Take lanes and samples inside racks are silent after a Set is reopened (High)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`

`src/model.rs:2569` (`reload_audio`), and `relink_missing` (`:2523`): the audio data is not saved
in the Set (`#[serde(skip)]`) and is loaded again on open, but only for slots, arrangement clips and
top-level devices. Take-lane clips (`t.takes[*].clips`) and devices inside racks
(`d.chains[*].devices`) are skipped. Record three takes, save and reopen: the takes are silent, and
comping puts a clip with no sound into the main lane. A Simpler or drum kit inside an Instrument
Rack is silent too, and File > Relink never finds it. The files are still on disk; only loading
them is missing.

**Fix:** walk the take-lane clips, and the chains recursively, in both functions. Add a test that
saves and reopens a Set with a take and a racked Simpler.

### - [ ] 56. Deleting a return leaves sends, send automation and mappings on the wrong return (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Re-checked:** 2026-12-03 13:38 UTC, confirmed in part 6a, the returns' own sends included

`src/model.rs:2444`: sends are tied to returns by position. Deleting return *i* (`src/app.rs:2338`)
removes `sends[i]` from the regular tracks only; the returns' own sends are cut by `Song::fix`'s
`resize`, which drops the last value instead of the deleted one. `AutoTarget::Send(k)` lanes and
`MapTarget::Send(_, k)` mappings are not shifted for k > i, nor removed for k = i. Delete return A of
A, B, C: a lane on Send C now points at a send that no longer exists, a lane on Send B drives what
was C, and return B keeps the wrong send values.

**Fix:** when return *i* is deleted, remove `sends[i]` from the returns too, drop or shift Send
lanes and mappings, and have `fix` remove Send lanes past the last return.

### - [ ] 57. Paste Time puts automation on whichever lane is in the same position (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`

`src/model.rs:2815`: automation is matched to lanes by position in `t.auto`, not by what the lane
controls. Copy time on a track with lanes [Volume, Filter Freq], delete the Volume lane, paste: the
volume points go into Filter Freq and push the cutoff near its maximum. A lane missing on the paste
side is dropped without a word.

**Fix:** keep the `AutoTarget` with each lane in `TimeChunk`, and on paste find or create the lane
by target (`ensure_auto`).

### - [ ] 58. A Set can hand out duplicate ids, and a 0 time signature or tempo is not repaired (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`

`src/model.rs:2179` (`Song::fix`) never raises `next_uid` above the ids already in the Set. A
hand-edited Set (or one from another tool) with `next_uid: 2` and tracks 3–6 gives the next
inserted track id 3, the same as an existing one, and selection, groups, automation and modulator
targets then mix the two up. `fix` also leaves `sig_num`/`sig_den` of 0 and a tempo of 0 or NaN, so
`bar_len()` can be 0 and Import MIDI makes 0-length clips (`src/editops.rs:556`).

**Fix:** in `fix`, set `next_uid` to more than the largest track, return, Main and device id
(devices inside racks included), and clamp the time signature and tempo.

### - [ ] 59. Changing a warped clip's BPM leaves its warp markers behind (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`

`src/model.rs:1763` (`set_warp_bpm`) scales the length, loop start and markers, but not the warp
markers or the clip envelopes, though its comment says the markers scale with it. A clip at 120 BPM
with a marker pinning a hit at beat 2, set to 60 BPM: the length doubles, the marker stays at beat 2,
so the hit plays in the wrong place and the loop drifts.

**Fix:** multiply each warp marker's beat (and the envelope points) by the same factor.

### - [ ] 60. The tempo follower does heavy work on the audio thread once a second (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`

`src/follow.rs:82`: `TempoFollower::estimate` runs inside `feed` from `render_chunk`
(`src/engine.rs:2527`) once a second, allocates two `Vec`s and computes a whole autocorrelation in
one block (at 192 kHz about 3 million multiply-adds); `TempoFollower::new` allocates its ring on
that thread too. A dropout once a second on a small buffer. Separately, `lag_lo - 1` underflows when
`lag_lo` is 0 (a sample rate below about 853 Hz).

**Fix:** keep the buffers allocated up front, spread the correlation over several blocks or move it
to a worker thread, and use `lag_lo.max(1)`.

### - [ ] 61. Insert MIDI Clip crashes when the Set has no tracks (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`

`src/actions.rs:189` (`insert_empty_midi_clip`) uses `self.song.tracks[t]`, and `:183` `x.slots[s]`,
directly, while the lines around them use `.get()`. In a Set or template with no tracks, the
Insert MIDI Clip shortcut in Session View panics ("index out of bounds: the len is 0").

**Fix:** `self.song.tracks.get(t)` and `x.slots.get(s)`.

### - [ ] 62. Consolidate keeps notes that are never heard (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`

`src/editops.rs:27` (`arr_clip_notes`) reads a non-looping clip up to `c.length` instead of its End
marker (`clip_end(c)`), and does not cut notes at the loop end, so the consolidated clip has notes
playback never reaches (End at 4, notes at 5–7: they come back) and notes that overlap the next pass.
A huge length from a file makes the loop at `:32` produce a huge number of notes.

**Fix:** use `clip_end(c)` for the first pass, cut note lengths at the loop end, and cap the length.

### - [ ] 63. Grouping tracks from different groups splits another group (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`

`src/model.rs:2245`: when the picked tracks have different parents, the new group gets no parent but
is inserted where the first pick was. With G = [A, B, C] and D ungrouped, grouping B and D gives
[G, A, New(B, D), C]: C is still in G but sits after a top-level group, so folding G and later moves
(`set_group`, `:2296`) put tracks in the wrong places.

**Fix:** when the parents differ, insert after the last track of the first pick's outermost group,
or use the common parent.

### - [ ] 64. A pasted or duplicated track's automation and modulators still point at the original's devices (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca` (in `src/app.rs`, seen in passing during part 5)
- **Re-checked:** 2026-12-03 13:38 UTC, confirmed in part 6a, and in six places, not one

Pasting a track gives its top-level devices new ids, but its device automation lanes
(`AutoTarget::Device`), `mod_target` and `mod_more` keep the old ids, so they control the original
track's devices (or nothing), and devices inside racks keep their old ids, so two devices in the
Set share one. Duplicate Track A, change the copy's Reverb lane: A's Reverb moves, and the copy's
LFO still drives A's filter. The same gap is in: Paste Track (`src/app.rs:4116`), Duplicate Track
(`:2359`), Duplicate Return (`src/session.rs:1881`), a new track from a saved default track
(`src/app.rs:2297`, rack ids), Paste Device (`:4142`, modulator targets) and adding a track from a
template (`:3005`, rack ids).

**Fix:** one helper that gives every device a new id, recursing into chains, and rewrites lanes,
`mod_target` and `mod_more` through the old-to-new map; use it on all six paths.

## Tests and startup

### - [ ] 83. The "sounds the same with threads" tests can pass without testing anything (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca` (part 7 of the full `src/` review)

`src/engine.rs:7753` (`sharing_tracks_out_sounds_the_same`) and `:7816`
(`groups_sidechains_and_routing_share_out_and_sound_the_same`) write the global `perf::THREADS` and
read the global `perf::PARALLEL_BLOCKS` while cargo runs tests in parallel; `perf::threads()` is
read on every render (`:2616`), and `Prefs::load()` (reached from `als.rs` and `library.rs` code)
also writes THREADS, REST and FLUSH_DENORMALS from the machine's real settings, because no test
sets ABLECRAFT_HOME. One test's "1 thread" render can run with 8 threads, so a parallel render is
compared with another parallel render and a threading bug goes unseen; or it fails for no reason.

**Fix:** pass the thread count into the `Rt` (or hold a test-wide lock around these globals), count
parallel blocks on the `Rt`, and set ABLECRAFT_HOME to a temporary folder for the test run.

### - [ ] 84. `new_devices_are_made_outside_the_lock` fails at random (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/engine.rs:7160`: it compares the process-wide `PREPARED_USED` counter before and after its own
`sync_song` calls, but any other test syncing a Set with new devices at the same time adds to it
(`:3795`), and `assert_eq!` fails although nothing is wrong.

**Fix:** count on the `Rt`, or have `sync_song` return how many ready-made devices it used.

### - [ ] 85. The Network Sync test depends on timing (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/engine.rs:7066` (`network_sync_starts_in_step_and_trims_the_speed`) stamps the session with
`now_ns()` and checks within 0.05 beats at 2 beats a second, about 25 ms. A busy CI runner that
pauses the test thread longer than that fails it.

**Fix:** pass the clock in (`now` into `set_session`, `play` and `local_clock`), or widen the
tolerance.

### - [ ] 86. If the DirectX/Vulkan/Metal renderer can't start, AbleCraft never opens again (High)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/main.rs:279`: when wgpu is chosen in Settings and the graphics driver can't start it,
`run_native` returns an error, `main` returns it, and there is no fallback to OpenGL. The choice is
saved, so every later start fails the same way, with no window and no visible message (only
standard error), unless the person knows to set ABLECRAFT_GRAPHICS. Likely on a virtual machine,
over Remote Desktop, or with an old graphics card.

**Fix:** when `run_native` fails with wgpu, log the error, reset the setting and run again with
OpenGL (`Renderer::Glow`); log any `run_native` error to the log file.

### - [ ] 87. A second launch drops `--control` and `--arrangement` (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/main.rs:262`: when AbleCraft is already running, a new launch hands over only the Set paths
and quits with exit code 0. `ablecraft --control 0 song.ablecraft` from a script then never opens
a control port, and the script waits or fails to connect.

**Fix:** skip the single-instance hand-off when `--control` is given (as for `--screenshot`), or
pass those options along with the paths.

### - [ ] 88. `--export` can export the demo song instead and still report success (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/main.rs:128`: the Set path is used only if it comes before `--export`, and a Set that fails to
open quietly becomes the demo song (`load_set(p).unwrap_or_else(|_| model::demo_song())`). Every
command-line mode also returns success on failure. `ablecraft --export out.wav mysong.ablecraft`
writes the demo song; `ablecraft broken.ablecraft --export out.wav` prints "exported 12.3 s" of the
demo song; both exit with 0.

**Fix:** read all the arguments before acting, report a load error, and exit with a non-zero code
whenever export, docs, make-demo or make-demo3 fails.

### - [ ] 89. The device golden test checks nothing for 19 of its runs (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/golden.rs:151` (`every_device_sounds_as_recorded`): in `tests/golden/devices.json` the runs for
sampler, multi_sampler, drum_kit, drum_sampler, drum_synth, grain_cloud, grain_player, cycle_blend
and ext_inst (default and moved), and tuner@moved, are all exactly zero: the sample instruments get
no sample, and drum_synth gets C3, which it doesn't play. A change to how they sound still passes.

**Fix:** load a fixed generated sample into the sample-based instruments, play a note the drum
instruments use (such as 36), and make recording fail when an instrument's run is all silent.

### - [ ] 90. The worst findings (#1, #17, #34, #55) have no test (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

No test runs a device that panics on a worker (#1); no engine test turns the arrangement loop on
and checks a note on the loop start on every pass (#17); the `.als` tests open only valid loop
values, not -1e308 or -inf (#34); and the `relink_missing` test (`src/model.rs:4243`) and the
`reload_audio` path have no take-lane clip or racked Simpler (#55). The whole suite is green with
all four bugs in the code, and a fix could break again unnoticed.

**Fix:** add each finding's test together with its fix, failing before the fix and passing after.

### - [ ] 91. Any value of ABLECRAFT_WRITE_GOLDEN rewrites the golden data (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/golden.rs:140`: the golden tests check `var_os(..).is_some()`, so `ABLECRAFT_WRITE_GOLDEN=0`
or an empty value also rewrites `tests/golden/*.json` from the current code and passes. A changed
sound is then recorded as correct and committed.

**Fix:** re-record only when the value is exactly `1`, and warn (or fail on CI) when recording.

### - [ ] 92. Command-line typos are read as Set names (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/main.rs:242`: any unknown argument becomes a Set to open, including a typo such as
`--screenshoot` or the `-psn_0_…` argument older macOS adds on a Finder launch; `--screenshot` with
no value is ignored. Logging also starts before the arguments are read, so every `--version`,
`--help`, `--mcp-stdio` or `--export` run rotates the logs and can push a crashed GUI run's log out.

**Fix:** reject unknown arguments that start with `-` (exit 2 with the usage), require a value for
`--screenshot`, and start the file log only for the GUI and long-running modes.

### - [ ] 93. The codec and export tests only check the left channel (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/codec_tests.rs:73` and `:97`, and `src/engine.rs:6414`, never look at channel 1, so a writer
that swaps or duplicates channels passes.

**Fix:** put a different signal in each channel and check both.

### - [ ] 94. A test opens the machine's real audio devices (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/engine.rs:5407` (`missing_audio_devices_are_reported`) opens the real output and input, so
what it does depends on the machine it runs on.

**Fix:** test the reporting with a stand-in device list, not the real hardware.

### - [ ] 95. The benchmark sends note-offs on the wrong channel (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/bench.rs:266` sends the note-off on channel 0 and the note-on on channel 1, so voices can pile
up and the profile measures more voices than intended.

**Fix:** send both on the same channel.

### - [ ] 96. A missing icon file builds the Windows exe without its icon, silently (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`build.rs`: if `assets/icon/ablecraft.res` is missing, the exe is built without its icon and no
warning is printed. The rest of `build.rs` (paths, platform checks) is fine.

**Fix:** print `cargo:warning=` when the file is missing, or fail the release build.

## Build and release

### - [x] 12. Recording is silent in the macOS builds (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3`
- **Re-checked:** 2026-12-03 14:03 UTC, the entitlement is in the code (part 8); waiting for a try-out on a Mac
- **Fixed:** 2026-12-03 11:55 UTC
- **Verified:** waiting for a CI macOS build, then recording on a Mac

`tools/package-macos.sh` signed the app with the hardened runtime (`--options runtime`) but without
an entitlements file. Under the hardened runtime macOS blocks microphone input unless the app has
`com.apple.security.device.audio-input`. The CI builds sign this way (`SIGN_IDENTITY: "-"`), so an
armed track recorded silence and macOS never showed the permission prompt that
`NSMicrophoneUsageDescription` is there for.

**Fix:** the script now writes an entitlements file with `com.apple.security.device.audio-input`
and passes it to `codesign --entitlements`. **To verify:** install the `.dmg` from the next CI run,
arm a track and record: macOS should ask for the microphone, and the clip should have sound.
`codesign -d --entitlements - /Applications/AbleCraft.app` should list the entitlement.

### - [x] 13. A release mixes builds from different commits (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3`
- **Re-checked:** 2026-12-03 14:03 UTC, the new release logic is in the code (part 8); waiting for a push to `main`
- **Fixed:** 2026-12-03 11:55 UTC
- **Verified:** waiting for the next push to `main`

`.github/workflows/build.yml` (`release` job) made the release and tag `v<version>` once, at the
first commit with that version, and every later push uploaded over its files with `--clobber`. The
job also ran when a platform failed (`if: !cancelled()`), so only the platforms that built were
replaced. After five pushes at 0.3.0 with a failed macOS build on the fifth, `v0.3.0` held Windows
and Linux files from push 5, macOS files from push 4, and a tag pointing at push 1's source.

**Fix:** the release job now runs only when every build succeeded, and each commit gets its own
release and tag, `v<version>-<commit>` (for example `v0.3.0-3f195e3`), marked Latest. Building the
same commit again by hand replaces that release's files. Nothing is deleted: older releases stay,
and can be removed by hand on the Releases page. **To verify:** after the next push to `main`, the
Releases page shows `v<version>-<commit>` as Latest, with all four files and the tag on that commit.

### - [x] 11. A second macOS workflow builds every push twice (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3` (untracked file in the working tree)
- **Re-checked:** 2026-12-03 14:03 UTC, the file is gone from the code (part 8); waiting for a CI run to verify
- **Fixed:** 2026-12-03 11:55 UTC
- **Verified:** waiting for the next push to `main`

`.github/workflows/build-macos.yml` was an old copy of the `macos` job in `build.yml` (same matrix,
script and artifact names), left over from before commit `c67a9cc` merged the builds into one
workflow. Once committed, every push would run four Mac builds instead of two, without a
concurrency group to cancel older runs and with the default token permissions, and its `.dmg`
files would never reach the Releases page.

**Fix:** the file is deleted. **To verify:** the next push to `main` starts one Build run with two
macOS jobs.

### - [ ] 16. The Windows program is not signed, so SmartScreen warns about it (Medium)

- **Status:** Open
- **Found:** 2026-12-03 12:13 UTC, commit `3f195e3`
- **Re-checked:** 2026-12-03 14:03 UTC, still present (part 8); see also #103 for macOS

`tools/package-windows.sh` copies `ablecraft.exe` to `dist/` unsigned, and the `windows` job in
`.github/workflows/build.yml` uploads it as it is. Windows SmartScreen shows "Windows protected
your PC" (unknown publisher) for every download, and some antivirus programs flag it.

**Fix:** sign the `.exe` in the `windows` job, after `package-windows.sh` and before the upload,
with a timestamp, and keep the certificate's login in the repository's secrets. Use the same
certificate for every release: SmartScreen builds trust per certificate as people install it, so
the warning fades over the first weeks or months, not on the first signed release (an EV
certificate no longer skips this). Options, as of December 2026 (check prices and rules first):

- **SignPath Foundation:** free for open-source projects. Everything shipped, `vendor/` included,
  must be open source, builds must come from the repository, and everyone on the team needs
  two-factor sign-in. The publisher shows as "SignPath Foundation". It has a GitHub Action.
- **Certum Open Source Code Signing** (the cloud version, SimplySign): about €69 for the first year,
  publisher "Open Source Developer, &lt;name&gt;". Signed with `signtool`.
- **Azure Artifact Signing** (Trusted Signing): $9.99 a month, with an official GitHub Action, but
  individual developers must be in the US or Canada; elsewhere only registered organizations.

Apply to SignPath first; Certum if it is not accepted. **To verify:** the downloaded `.exe` shows
the publisher under Properties → Digital Signatures, and `signtool verify /pa` passes on it.

### - [ ] 97. Running Build by hand on any branch publishes that branch as the Latest release (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9` (part 8: `tools/`, `build-linux.sh`, `.github/`)

`.github/workflows/build.yml:6`: `workflow_dispatch` can start on any branch, and the `release` job
does not check which one. Dispatching Build on `feature/x` to try a build makes
`v<version>-<commit>` from that unreviewed branch the Latest download.

**Fix:** `if: github.ref == 'refs/heads/main'` on the `release` job.

### - [ ] 98. A commit whose tests fail is still published as the Latest release (High)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/workflows/build.yml:101`: the `release` job waits only for the three package builds. The
tests run in the separate Review workflow, which Build does not wait for, so a push to `main` that
breaks a test still becomes the Latest release.

**Fix:** add a `tests` job (`cargo test --release --offline --locked`) to `build.yml` and put it in
the `release` job's `needs`.

### - [ ] 100. The Linux release is packed by an unpinned, unchecked download (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/package-appimage.sh:39` downloads appimagetool from the moving `continuous` tag on every CI
build, with no version or checksum. If it changes, breaks or is tampered with upstream, the next
AppImage ships packed by it, or the Linux build fails for reasons outside the repository.

**Fix:** download a tagged release and check its sha256 before running it, or cache a known-good
copy.

### - [ ] 103. The macOS builds are not notarized, so macOS blocks them (High)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/package-macos.sh:80`: CI signs ad hoc (`SIGN_IDENTITY: "-"`), and even with a Developer ID
the app is never sent to Apple's notary service or stapled. On macOS 15 a downloaded build shows
"Apple could not verify AbleCraft", and the right-click > Open way round, which the script's header
recommends, no longer works. The macOS counterpart of #16.

**Fix:** with a Developer ID (Apple Developer Program), notarize the `.dmg`
(`xcrun notarytool submit --wait`, then `xcrun stapler staple`). Until then, tell users in the
header and the release notes to use System Settings > Privacy & Security > Open Anyway.

### - [ ] 105. One Build run can cancel another branch's, and Build has no token limits (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/workflows/build.yml:8`: one concurrency group, `build`, with cancel-in-progress, so a run on
any branch cancels `main`'s, release included. `build.yml` has no top-level `permissions:`, so its
build jobs get the repository's default token, which `actions/checkout` leaves in `.git/config`
where `build.rs` and tests can read it; in `review.yml` the `tests` job gets `issues: write` it
does not need.

**Fix:** `group: build-${{ github.ref }}`; top-level `permissions: contents: read` in `build.yml`;
`issues: write` only on the jobs that write issues.

### - [ ] 107. The release job and the packaging scripts read the version differently (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/workflows/build.yml:119` accepts `version="x"` and a comment after it; the `package-*.sh`
scripts and `build.yml:33` need exactly `version = "x"`, and keep any text after the closing quote.
With `version = "0.4.0" # beta`, the files are named `0.4.0 # beta` and the tag `0.4.0`.

**Fix:** one strict pattern everywhere (`[^"]*`), and stop with an error when the version is empty.

## CI

### - [x] 4. CI never ran the tests (Medium)

- **Status:** Verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Fixed:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Verified:** 2026-12-03 02:51 UTC, first Review run: all tests pass (commit `044252c`)

The workflows built the packages but never ran `cargo test`, so the 322 tests (golden devices,
export formats, codecs, the stress tests) only ran when someone remembered to.

**Fix:** the Review workflow has a `tests` job running `cargo test --release --offline --locked`,
as `docs/CRAFT-LIBS-REFACTOR.md` describes for Linux. It now runs on every branch.

### - [ ] 14. The review report points to a full list that does not exist (Low)

- **Status:** Open
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3`
- **Re-checked:** 2026-12-03 14:03 UTC, still present at `.github/review-report.py:117` (part 8)

`.github/review-report.py:116`: when the issue body limit is reached, the report says "... and N
more (full list in the run's `review-report` artifact)". But the artifact is the same cut-off
`review-report.md`: the extra items are dropped before anything is printed.

**Fix:** write the full list to a second file and upload that as the artifact as well, or change
the message to say the list was cut.

### - [ ] 15. A failure before the build shows "No such file" instead of the real error (Low)

- **Status:** Open
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3`
- **Re-checked:** 2026-12-03 14:03 UTC, still present in all three "Show the build errors" steps (part 8)

`.github/workflows/build.yml`, the "Show the build errors" steps (macOS, Linux and Windows): they
run on any `failure()`, but `build.log` only exists once the build step has started. If checkout,
the Rust install or the cache step fails, the annotation reads
`grep: build.log: No such file or directory` and hides the real error.

**Fix:** give the build steps an `id: build` and run the error step only with
`if: failure() && steps.build.outcome == 'failure'`, or start it with `[ -f build.log ] || exit 0`.

### - [ ] 99. A branch name with a quote can overwrite or close another branch's fix list (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/workflows/review.yml:62`: the issue title, which holds the branch name, is pasted into the
`--jq` filter and the search string. Git allows `"` in branch names: a branch named `a" or "b` makes
the filter always true, so the first issue found (main's, say) gets this branch's report as its
body; on delete (`:107`) it gets closed. No branch name reaches a shell command directly; it comes
in through `env:`, which is right.

**Fix:** compare against an environment variable in jq,
`--jq 'map(select(.title == env.TITLE))[0].number // empty'` with `TITLE` exported, and leave the
quotes out of the search.

### - [ ] 101. If clippy cannot run, the fix list says "0 findings" (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/workflows/review.yml:43`: `cargo clippy ... > clippy.json || true` hides the exit code, and
`review-report.py` reads a file with no compiler messages as a clean result. An out-of-date
`Cargo.lock` or a missing vendored crate makes clippy fail, and the branch's issue is rewritten to
say there is nothing to fix.

**Fix:** keep clippy's exit status, and fail the step (or write "clippy did not run") when it fails
and `clippy.json` has no compiler messages.

### - [ ] 106. Two quick pushes to a new branch can make two fix-list issues (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/workflows/review.yml:61`: the lookup uses GitHub's issue search, which can lag behind a
new issue and returns 30 results at most, so a second run soon after the first creates a second
issue with the same title.

**Fix:** label the issues and list them by label (`gh issue list --label ... --state all
--limit 1000`), then match the exact title.

### - [ ] 108. A cut-off report keeps empty lint headings (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/review-report.py:107`: a lint's heading is added before the length check, so when the
limit is reached the last kinds show as headings with nothing under them; the count also leaves
out one newline per line (about 400 characters). Related to #14.

**Fix:** add a heading only when its first item fits, and count `len(line) + 1`.

### - [ ] 109. The fix-list issue never says whether the tests passed (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/review-report.py:86`: this file says the issue covers "the test run", but the tests are a
separate job whose result never reaches the report. A branch with failing tests has an issue that
looks fine.

**Fix:** make the issue step wait for `tests` and pass its result into the report, or change this
file's description of the issue.

## Tools and check scripts

The cleanup script `tools/remove-unused-files.ps1` was checked closely: it reads each crate's
name and version from its own `Cargo.toml`, matches them against `Cargo.lock`, and stops if the
lock lists fewer than 300 packages, so it cannot delete the wrong vendored crate (see #111 for its
one weak spot).

### - [ ] 102. The check scripts cannot fail (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/linux-feature-check.sh:39` has no `set -e`, checks no result and ends with an `echo`;
`tools/mcp-batch-undo-check.py:45` prints "(expected 100)" but never compares;
`tools/single-instance-check.py:52` prints PASS or FAIL but exits 0 either way; `tools/mcp-check.py`
only prints the answers. A change that breaks batch undo prints `tempo after the batch: 140
(expected 100)` and still reports success.

**Fix:** count the failures and exit with 1 when there is one (wrong tempo, FAIL printed, a missing
reply, an empty screenshot).

### - [ ] 104. `single-instance-check.py` crashes with NameError when AbleCraft doesn't start (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/single-instance-check.py:37`: `state` is only set on success and the wait loop has no
`else`, so a failed start ends in `NameError: state`, hiding the cause. `tools/capture-popups.py:48`
spins 60 times without sleeping when `app.state` answers not-ok; both catch only `OSError`, not
the JSONDecodeError of a connection closed early.

**Fix:** set `state = None` first, add `else: sys.exit("AbleCraft did not start")`, sleep on every
pass, and catch `ValueError` too.

### - [ ] 110. `mcp-batch-undo-check.py` crashes on an error answer (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/mcp-batch-undo-check.py:41`: `for r in out: r["id"]` assumes a list of answers, and `:44`
assumes success. If the server answers the batch with one error object, the loop runs over the
dict's keys and raises TypeError, and the server's message is lost.

**Fix:** check `isinstance(out, list)`; otherwise print the answer and fail.

### - [ ] 111. `remove-unused-files.ps1`: the soundcraft-dsp part is stale and its module test can misfire (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/remove-unused-files.ps1:39`: the five module files it looks for are already gone, and its
pattern does not see `pub(crate) mod x;`, `pub(super) mod x;` or `#[cfg(..)] mod x;` as a
declaration, so a file brought back that way would be listed as unused and deleted by `-Apply`.
`:44`'s `Substring($app.Length + 1)` also throws on paths `Resolve-Path` returns for a network share.

**Fix:** drop the soundcraft-dsp part, or match
`^\s*(#\[[^\]]*\]\s*)*(pub(\([^)]*\))?\s+)?mod\s+$m\b`; use `Resolve-Path -Relative` or
`.ProviderPath` for display.

### - [ ] 112. The packaging and check scripts leave temporary folders behind (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/package-macos.sh:23` and `tools/package-appimage.sh:14` never remove their `mktemp -d`
folders (a full app copy each run), and the Python checks (`mcp-check`, `mcp-batch-undo-check`,
`single-instance-check`, `capture-popups`) leave their temporary AbleCraft homes.

**Fix:** `trap 'rm -rf "$WORK"' EXIT` in the shell scripts, `shutil.rmtree(home, ignore_errors=True)`
in each Python script's `finally`.

## Code quality

### - [ ] 9. Clippy findings (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3` (count updated 02:51 UTC, commit `044252c`)

The Review workflow's clippy run finds about 290 lints in the project's own code, all style:
`collapsible_if` 228, `needless_range_loop` 40, `type_complexity` 12, `too_many_arguments` 6 and a few single ones.
The one marked as a likely bug, `approx_constant` at `src/inst.rs:130`, is a false alarm: 0.6931472
is a coefficient of a `2^x` polynomial, not a mistyped `LN_2`; add `#[allow(clippy::approx_constant)]`
with a comment.

The full list with locations is in the issue "Automated review: fix list (main)".
`cargo clippy --fix --allow-dirty` applies the mechanical ones; run the tests after.

## Dependencies

### - [ ] 10. Dependencies: one advisory to fix, some to watch (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:51 UTC, commit `044252c`

From cargo audit (the issue "Automated review: fix list (main)" keeps this current):

- **`url` 2.5.8, RUSTSEC-2026-0592:** a stack overflow in `Url::origin()` on nested `blob:` URLs.
  It comes in through `eframe` -> `egui-winit` -> `webbrowser` (opening links), so AbleCraft
  only meets it with URLs it opens itself. **Fix:** `cargo update -p url --precise 2.5.9`, then
  re-vendor (`cargo vendor` into `vendor/crates`, as the vendoring notes describe) and build with
  `--offline --locked`.
- **`pin-project-lite` 0.2.17 is yanked:** `cargo update -p pin-project-lite` with the same re-vendor.
- **Unmaintained** (`chrono`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive`): all come
  in through other libraries. Nothing to do now; replace them if their parent crates do.
