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
| 1 | Audio engine | `engine`, `par`, `oversample`, `dsp_common`, `fft` | ~8,600 | 2026-12-03 13:10 UTC, `98281ca` | #17–25; #1, #5 still present. Second pass 2026-12-04 05:05 UTC, `3c2e5d3`: #203–217; #1, #5, #17–25 still present |
| 2 | Network, MCP, MIDI | `netsync`, `mcp`, `mcp_live`, `midi_in`, `midi_out`, `midifile`, `mpe`, `surface`, `control`, `plugins`, `command_run`, `commands` | ~5,700 | 2026-12-03 13:18 UTC, `98281ca` | #26–33; #2, #6, #7, #8 still present. Second pass 2026-12-04 05:02 UTC, `3c2e5d3`: #192–202; #2, #6–8, #26–33 still present |
| 3 | Files: open, import, export | `als`, `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `convert`, `stems`, `mp3enc`, `files`, `filedlg`, `places`, `prefs`, `single` | ~7,100 | 2026-12-03 13:23 UTC, `98281ca` | #34–43; #3 still present. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #113–126; #36 wider |
| 4 | Instruments and effects | `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`, `transform` | ~11,200 | 2026-12-03 13:28 UTC, `98281ca` | #44–53. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #127–145 |
| 5 | Song model and editing | `model`, `editops`, `selkeep`, `actions`, `follow`, `demo`, `demo_song3` | ~7,400 | 2026-12-03 13:32 UTC, `98281ca` | #54–64 (#64 is in `app.rs`, seen in passing). Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #146–155 |
| 6a | Interface: main views | `app`, `arrange`, `session`, `detail` | ~15,500 | 2026-12-03 13:38 UTC, `98281ca` | #65–72; #56 and #64 confirmed. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #156–165; #67, #82 wider |
| 6b | Interface: panels and dialogs | `browser`, `clippanel`, `controlbar`, `craftdlg`, `craftui`, `device_about`, `device_modes`, `devview`, `dialogs`, `docs`, `glkeep`, `grainview`, `help`, `icons`, `kitview`, `menubar`, `menus`, `rackview`, `theme`, `widgets`, `zoneview` | ~13,500 | 2026-12-03 13:43 UTC, `98281ca` | #73–82. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #166–179 |
| 7 | Tests and the rest | the test modules in `engine.rs` (from line 5399, skipped in part 1), `golden`, `stress`, `codec_tests`, `bench`, `main`, `build.rs` and the golden data in `tests/` (every other file in `src/` is in a part above) | ~5,000 | 2026-12-03 13:47 UTC, `98281ca` | #83–96. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #180–191; #90 wider |
| 8 | Tools, build scripts and workflows | `tools/`, `build-linux.sh`, `.github/` | ~1,500 | 2026-12-03 14:03 UTC, `cf199d9` | #97–112; #14–16 still present, #11–13 fixed in the code |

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

Each part is one careful read, not a proof: findings come from reading the code, not running it,
until a test shows them.

## Work list

Every finding, by category and then priority. Work from the top of a category, or pick all the
**High** ones first; open the finding's section below for where it is and how to fix it. When a
fix goes in, fill in **Fixed** here and in its section, and tick its box; fill in **Verified** once
it is checked. On 2026-12-04 the list holds 23 High, 113 Medium and 94 Low findings
and 1 Info: 191 open, 5 fixed in part, 23 fixed and not yet verified, 12 verified.

| # | Category | Priority | Finding | Status | Found | Fixed | Verified |
|---|---|---|---|---|---|---|---|
| 1 | Audio engine | High | A panic in a worker thread freezes the audio thread for good | Fixed in part, see #227 | 2026-12-03 02:32 | 2026-12-04 05:42 | |
| 5 | Audio engine | Low | The worker pool allocates on the audio thread every block | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-04 05:42 |  |
| 17 | Audio engine | High | The arrangement loop drops notes on its first beat | Verified | 2026-12-03 13:10 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 204 | Audio engine | High | Recording plays at the wrong speed and pitch when input and output rates differ | Fixed in part, see #220 | 2026-12-04 05:05 | 2026-12-04 05:42 | |
| 227 | Audio engine | High | Device code outside the worker pool is still not guarded against panics | Open | 2026-12-04 06:00 | | |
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
| 220 | Audio engine | Medium | After the output device changes rate, recording runs at the wrong speed again | Open | 2026-12-04 06:00 | | |
| 221 | Audio engine | Medium | Starting just past the loop end fires up to a beat of notes at once | Open | 2026-12-04 06:00 | | |
| 225 | Audio engine | Medium | A device that panics every block panics hundreds of times a second, and nobody is told | Open | 2026-12-04 06:00 | | |
| 19 | Audio engine | Low | The worker threads are started on the audio thread | Open | 2026-12-03 13:10 | | |
| 23 | Audio engine | Low | Launching a scene with a tempo clones the whole Set under the lock | Open | 2026-12-03 13:10 | | |
| 24 | Audio engine | Low | A Hi-Quality effect on a wider bus allocates on the audio thread | Open | 2026-12-03 13:10 | | |
| 25 | Audio engine | Low | The FFT quietly takes a lock, or skips the transform, on bad input | Open | 2026-12-03 13:10 | | |
| 214 | Audio engine | Low | Changing a track's MIDI To port during a note leaves it stuck on the old synth | Open | 2026-12-04 05:05 | | |
| 215 | Audio engine | Low | Launching a scene also launches deactivated clips | Open | 2026-12-04 05:05 | | |
| 216 | Audio engine | Low | A return track's sends to other returns are silently dropped | Open | 2026-12-04 05:05 | | |
| 217 | Audio engine | Low | Exporting the loop range leaves out notes that began before the loop | Open | 2026-12-04 05:05 | | |
| 2 | Security and network | Medium | Network Sync takes gossiped addresses without limit or check | Open | 2026-12-03 02:32 | | |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Open | 2026-12-03 02:32 | | |
| 7 | Security and network | Low | A symbolic link in the MCP folder leads outside it | Open | 2026-12-03 02:32 | | |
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
| 28 | Interface | Medium | A clip with a huge length freezes the window | Open | 2026-12-03 13:18 | | |
| 33 | Interface | Low | Settings > MCP can crash on a hand-edited token | Open | 2026-12-03 13:18 | | |
| 68 | Interface | High | Every save and autosave holds the audio lock while plug-ins give their state | Fixed, not yet verified | 2026-12-03 13:38 | 2026-12-04 05:42 |  |
| 65 | Interface | Medium | Deleting or inserting a scene while clips play switches tracks to other clips | Open | 2026-12-03 13:38 | | |
| 66 | Interface | Medium | The note editor copies the whole Set every frame when folded to the scale | Open | 2026-12-03 13:38 | | |
| 67 | Interface | Medium | A very long note or clip freezes the editors | Open | 2026-12-03 13:38 | | |
| 69 | Interface | Medium | Capture Scene's copies share ids with the originals, so edits hit the wrong clip | Open | 2026-12-03 13:38 | | |
| 70 | Interface | Low | Hot-swap can put an instrument on an audio track, or a second one on a MIDI track | Open | 2026-12-03 13:38 | | |
| 71 | Interface | Low | Dragging a track header in Session View ignores groups | Open | 2026-12-03 13:38 | | |
| 72 | Interface | Low | Deleting a device leaves its automation lanes and modulator targets behind | Open | 2026-12-03 13:38 | | |
| 73 | Interface | Medium | Typing "nan" as the tempo sets a NaN tempo | Fixed, not yet verified | 2026-12-03 13:43 | 2026-12-04 05:42 |  |
| 74 | Interface | Medium | Extract Chain on a return or main track deletes the chain | Open | 2026-12-03 13:43 | | |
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
| 159 | Interface | Medium | Cut on a group track loses the tracks inside it | Open | 2026-12-03 14:25 | | |
| 160 | Interface | Medium | Unfreezing after scene edits puts clips in the wrong scenes | Open | 2026-12-03 14:25 | | |
| 161 | Interface | Medium | Moving an arrangement clip sweeps up automation it passes over | Open | 2026-12-03 14:25 | | |
| 162 | Interface | Medium | A clip dropped or pasted onto a group or frozen track disappears | Open | 2026-12-03 14:25 | | |
| 163 | Interface | Medium | Hot-swap stays on after another Set is opened | Open | 2026-12-03 14:25 | | |
| 164 | Interface | Medium | Import Audio with several files keeps only the last | Open | 2026-12-03 14:25 | | |
| 167 | Interface | Medium | Settings > Audio lists the system's inputs every frame | Open | 2026-12-03 14:25 | | |
| 168 | Interface | Medium | The browser does work that grows with the square of the list, every frame | Open | 2026-12-03 14:25 | | |
| 169 | Interface | Medium | Arpeggiate on a very long note hangs or runs out of memory | Open | 2026-12-03 14:25 | | |
| 170 | Interface | Medium | Rack macro mappings move to the wrong chain or device | Open | 2026-12-03 14:25 | | |
| 171 | Interface | Medium | Stretch ×2 or /2 leaves the loop and markers behind | Open | 2026-12-03 14:25 | | |
| 172 | Interface | Medium | Duplicate Loop ignores the loop start | Open | 2026-12-03 14:25 | | |
| 173 | Interface | Medium | Collect All and Save collects nothing | Open | 2026-12-03 14:25 | | |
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
| 86 | Tests and startup | High | If the DirectX/Vulkan/Metal renderer can't start, AbleCraft never opens again | Fixed, not yet verified | 2026-12-03 13:47 | 2026-12-04 05:42 |  |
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
| 180 | Tests and startup | Medium | The sound comparisons in tests miss NaN | Open | 2026-12-03 14:25 | | |
| 181 | Tests and startup | Medium | 68 device golden runs are just the input passed through | Open | 2026-12-03 14:25 | | |
| 182 | Tests and startup | Medium | The device golden test skips devices missing from the recording | Open | 2026-12-03 14:25 | | |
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
| 3 | Files | Medium | A compressed Set or preset can unpack to any size (gzip bomb) | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-04 05:42 |  |
| 34 | Files | High | Opening a Set or preset with bad loop values crashes AbleCraft | Verified | 2026-12-03 13:23 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 36 | Files | High | On Windows, a Set or SFZ can make AbleCraft send your sign-in to another computer | Fixed in part, see #219 | 2026-12-03 13:23 | 2026-12-04 05:42 | |
| 35 | Files | Medium | A Set can load with a NaN tempo, volume or setting | Fixed, not yet verified | 2026-12-03 13:23 | 2026-12-04 05:42 |  |
| 37 | Files | Medium | A small Set can use up all memory through its track and scene counts | Fixed, not yet verified | 2026-12-03 13:23 | 2026-12-04 05:42 |  |
| 38 | Files | Medium | A small SFZ can hang AbleCraft or use up its memory | Fixed in part, see #218 | 2026-12-03 13:23 | 2026-12-04 05:42 | |
| 39 | Files | Medium | A Set with many missing samples can freeze AbleCraft while it opens | Open | 2026-12-03 13:23 | | |
| 40 | Files | Medium | Load IR on a return or main track always fails | Open | 2026-12-03 13:23 | | |
| 41 | Files | Medium | Loading a second SoundFont can replace the samples a saved Set uses | Open | 2026-12-03 13:23 | | |
| 42 | Files | Low | A hostile SoundFont can fill the disk | Open | 2026-12-03 13:23 | | |
| 43 | Files | Low | Separate Stems on a long file can run out of memory | Open | 2026-12-03 13:23 | | |
| 113 | Files | High | A Live Set with a grouped return track crashes AbleCraft | Verified | 2026-12-03 14:25 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 219 | Files | High | On Windows, `\??\` paths still let a Set reach another computer | Open | 2026-12-04 06:00 | | |
| 226 | Files | High | A Set whose samples are on another network share reopens silent, and saving keeps it that way | Open | 2026-12-04 06:00 | | |
| 114 | Files | Medium | A Set can load notes with a NaN or huge start or length | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 115 | Files | Medium | A Set's audio clip can play at infinite or NaN gain or pitch | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 116 | Files | Medium | An SFZ with a "nan" value loads a zone that outputs NaN | Verified | 2026-12-03 14:25 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 117 | Files | Medium | A Scala tuning file can set NaN or infinite pitches | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 118 | Files | Medium | Convert to MIDI puts notes at the wrong times on looped or warped clips | Open | 2026-12-03 14:25 | | |
| 119 | Files | Medium | A large SFZ can freeze AbleCraft while it is read | Verified | 2026-12-03 14:25 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 218 | Files | Medium | A single SFZ define can still use up all memory before the size check runs | Open | 2026-12-04 06:00 | | |
| 120 | Files | Low | Convert to MIDI freezes the window on a long clip | Open | 2026-12-03 14:25 | | |
| 121 | Files | Low | A SoundFont sample below 8 kHz plays too high and too fast | Open | 2026-12-03 14:25 | | |
| 122 | Files | Low | A groove file's values are not checked | Open | 2026-12-03 14:25 | | |
| 123 | Files | Low | A Set's song positions are not limited | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 124 | Files | Low | A huge GlobalQuantisation crashes debug builds | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 230 | Files | Low | A Set past 512 MB unpacked can report bad text instead of "too big" | Open | 2026-12-04 06:00 | | |
| 231 | Files | Low | The SFZ cap of 1,024 settings per header lets about 2,047 through | Open | 2026-12-04 06:00 | | |
| 44 | Instruments and effects | High | Automating the Convolution Reverb rebuilds it on the audio thread every block | Verified | 2026-12-03 13:28 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 47 | Instruments and effects | Medium | One NaN sample stays in the effects' feedback loops for good | Open | 2026-12-03 13:28 | | |
| 45 | Instruments and effects | Medium | Grain Studio allocates hundreds of strings on the audio thread every block | Open | 2026-12-03 13:28 | | |
| 46 | Instruments and effects | Medium | Pitch Correct does nothing at 96 kHz and above | Open | 2026-12-03 13:28 | | |
| 48 | Instruments and effects | Medium | Resonators, Three-Band Dynamics and the Vocoder allocate on the audio thread | Open | 2026-12-03 13:28 | | |
| 49 | Instruments and effects | Medium | Loading a sample into Cycle Blend stalls the audio | Open | 2026-12-03 13:28 | | |
| 52 | Instruments and effects | Medium | A synced Tempo Echo longer than 4.5 s is cut short, and Wobble reads past it | Open | 2026-12-03 13:28 | | |
| 53 | Instruments and effects | Medium | Clip transforms crash on a selection that points past the last note | Fixed, not yet verified | 2026-12-03 13:28 | 2026-12-04 05:42 |  |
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
| 222 | Instruments and effects | Medium | The Convolution Reverb starts its builder thread on the audio thread | Open | 2026-12-04 06:00 | | |
| 223 | Instruments and effects | Medium | Old reverb partitions can still be freed on the audio thread | Open | 2026-12-04 06:00 | | |
| 224 | Instruments and effects | Medium | The reverb can keep the previous IR file's sound after a new file is loaded | Open | 2026-12-04 06:00 | | |
| 137 | Instruments and effects | Low | Vinyl, Tube Drive and Pedal add a DC offset | Open | 2026-12-03 14:25 | | |
| 139 | Instruments and effects | Low | Spectral Delay's longest time shrinks at high sample rates | Open | 2026-12-03 14:25 | | |
| 140 | Instruments and effects | Low | Grain Stream and Studio can allocate on the audio thread while a key is held | Open | 2026-12-03 14:25 | | |
| 142 | Instruments and effects | Low | String Physics plays low notes sharp at high sample rates | Open | 2026-12-03 14:25 | | |
| 143 | Instruments and effects | Low | Cycle Blend's Blend mode is silent with only sample B | Open | 2026-12-03 14:25 | | |
| 144 | Instruments and effects | Low | Dual Reverb's last reflections clamp at maximum Predelay and Size | Open | 2026-12-03 14:25 | | |
| 54 | Song model and editing | High | Cut, Delete, Insert and Paste Time leave tempo, Main, return and take lanes behind | Verified | 2026-12-03 13:32 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 55 | Song model and editing | High | Take lanes and samples inside racks are silent after a Set is reopened | Verified | 2026-12-03 13:32 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 56 | Song model and editing | Medium | Deleting a return leaves sends, send automation and mappings on the wrong return | Open | 2026-12-03 13:32 | | |
| 57 | Song model and editing | Medium | Paste Time puts automation on whichever lane is in the same position | Verified | 2026-12-03 13:32 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 58 | Song model and editing | Medium | A Set can hand out duplicate ids, and a 0 time signature or tempo is not repaired | Fixed in part, see #228 | 2026-12-03 13:32 | 2026-12-04 05:42 | |
| 59 | Song model and editing | Medium | Changing a warped clip's BPM leaves its warp markers behind | Open | 2026-12-03 13:32 | | |
| 60 | Song model and editing | Medium | The tempo follower does heavy work on the audio thread once a second | Open | 2026-12-03 13:32 | | |
| 61 | Song model and editing | Medium | Insert MIDI Clip crashes when the Set has no tracks | Fixed, not yet verified | 2026-12-03 13:32 | 2026-12-04 05:42 |  |
| 64 | Song model and editing | Medium | A pasted or duplicated track's automation and modulators still point at the original's devices | Open | 2026-12-03 13:32 | | |
| 62 | Song model and editing | Low | Consolidate keeps notes that are never heard | Open | 2026-12-03 13:32 | | |
| 63 | Song model and editing | Low | Grouping tracks from different groups splits another group | Open | 2026-12-03 13:32 | | |
| 146 | Song model and editing | High | A frozen track saved, reopened and unfrozen comes back silent | Verified | 2026-12-03 14:25 | 2026-12-04 05:42 | 2026-12-04 05:42 |
| 147 | Song model and editing | Medium | Inserting a track can move another track's routing onto the new track | Open | 2026-12-03 14:25 | | |
| 148 | Song model and editing | Medium | Save as Default Set drops hosted plug-ins' settings | Open | 2026-12-03 14:25 | | |
| 150 | Song model and editing | Medium | Dragging an MPE point crashes on a Set with points out of order | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 151 | Song model and editing | Medium | A small hostile MIDI file can hang Import MIDI File | Open | 2026-12-03 14:25 | | |
| 152 | Song model and editing | Medium | Devices two racks deep in an older Set can crash the device panel | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 153 | Song model and editing | Medium | Consolidated audio drifts out of time when the tempo changes | Open | 2026-12-03 14:25 | | |
| 149 | Song model and editing | Low | In the small demo Set, editing a duplicated clip jumps to its twin | Open | 2026-12-03 14:25 | | |
| 154 | Song model and editing | Low | Consolidating MIDI clips drops their groove and envelopes | Open | 2026-12-03 14:25 | | |
| 155 | Song model and editing | Low | The Showcase's Info text gets the Fill's follow action backwards | Open | 2026-12-03 14:25 | | |
| 228 | Song model and editing | Low | `Song::fix` still misses the device ids inside a frozen track's original | Open | 2026-12-04 06:00 | | |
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
| 145 | Code quality | Low | The `TUNE` table is written but never read | Open | 2026-12-03 14:25 | | |
| 10 | Dependencies | Low | `url` 2.5.8 has a known hole; one crate is yanked | Open | 2026-12-03 02:51 | | |

## Audio engine

### - [ ] 1. A panic in a worker thread freezes the audio thread (High)

- **Status:** Fixed in part, see #227
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Device code that panics is caught on the workers and the audio thread (the track is silent for the block, `DSP_PANICS` counts it); the audio thread no longer waits for good. No test yet: no device panics on purpose.
- **Reopened:** 2026-12-04 06:00 UTC: the review of the fixes found the fix incomplete, see #227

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

### - [x] 5. The worker pool allocates on the audio thread (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. The jobs a full queue sends back are kept in a fixed array; no allocation.

`src/engine.rs:317`: `let mut mine = vec![];` is filled every block. An allocation on the audio
thread can wait on the memory allocator's lock.

**Fix:** keep a `Vec<DevJob>` in the pool (or in `Rt`) and `clear()` it each block, or run the
local jobs straight from the `jobs` slice by index (`k % (w + 1) == 0`) plus a small fixed array
for the ones a full queue sent back.

### - [x] 17. The arrangement loop drops notes on its first beat (High)

- **Status:** Verified
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca` (part 1 of the full `src/` review)
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. A block that would cross the loop end stops there (`loop_cut`), and the block after the wrap plays notes from the loop start itself.
- **Verified:** 2026-12-04 05:42 UTC, by the test `the_arrangement_loop_plays_its_first_beat_every_time`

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
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:2886`: each take is a `Vec<f32>` grown with `push` in the audio callback, under the
engine lock. Every time it doubles, the whole take is copied there: on a 10-minute stereo take at
48 kHz (about 230 MB) one copy moves about 128 MB in a single callback, tens of milliseconds
against a 1–5 ms buffer, so both the output and the recording glitch.

**Fix:** pass the input to a writer thread through a lock-free ring, or record into fixed chunks
that another thread reserves ahead of time.

### - [ ] 19. The worker threads are started on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:2644`: `Pool::new(threads - 1)` is called from `render_chunk`, so the operating
system threads are created (and their names formatted) in the audio callback, under the engine
lock: the first time multithreading starts, and whenever the thread setting changes during
playback. That can take milliseconds and drop a buffer.

**Fix:** build or resize the pool on the interface side (in `sync_with`, or when `perf::THREADS`
changes) and only hand it over under the lock.

### - [ ] 20. Many more allocations on the audio thread every block (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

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
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:2548`: every chunk takes a blocking `lock()` on the sound-card input FIFO, which the
input callback also holds while it pushes a whole buffer and trims it (`:4756`–`:4764`). The input
callback can run on a lower-priority thread, so with an armed or monitored audio track the output
can miss its deadline (priority inversion).

**Fix:** a lock-free single-producer, single-consumer ring for the input; at least `try_lock`, and
count a busy lock as an input underrun.

### - [ ] 22. An Arpeggiator switched off and on keeps released keys and bursts notes (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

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
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:2203` (`launch_scene`): `(*song).clone()` of the whole Set, and freeing the old
`Arc<Song>`, both happen under the engine lock. The comment on `sync_with` measures this as 27 ms
on the stress-test Set, so the audio callback waits on `rt.lock()` and drops out.

**Fix:** keep the tempo in a field outside `Song`, or use `Arc::make_mut` when the count is 1, or
prepare the new Song before taking the lock, as `sync_song_counted` does.

### - [ ] 24. A Hi-Quality effect on a wider bus allocates on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/oversample.rs:234`: `widen()` pushes new `Lane`s, `big` buffers and key vectors in `process`
when an effect gets more channels than it was prepared for (more than 6), and an effect that was
never prepared runs `prepare_room` there (`:230`).

**Fix:** prepare for the widest bus the engine can send, or have the engine call `prepare` with the
real channel count when it syncs.

### - [ ] 25. The FFT quietly takes a lock, or skips the transform, on bad input (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/fft.rs:222`: `process_with_scratch` falls back to `process()`, which locks `self.scratch`,
when the caller's scratch is too small (a `Scratch::default()`, say), so a spectral effect can
take a mutex on every block without anyone noticing. And `run` returns without transforming when
the buffer is shorter than the plan, so the caller reads its input back as if it were a spectrum.

**Fix:** `debug_assert!` the scratch size instead of falling back to the lock, and make a short
buffer an assertion or an error, not a silent no-op.

### - [ ] 203. A delay or reverb can switch itself off before its echo comes out (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:4306` (`run_effect`) rests an effect after 3 blocks (192 samples) of silence in and out, but a Tempo Echo's first repeat, a reverb's predelay or a frozen echo loop can be silent much longer. A short drum hit into Tempo Echo at 500 ms leaves about 24,000 silent samples before the first repeat, so the effect rests and the echo is lost; its stale buffer then plays at the wrong time when new sound wakes it.

**Fix:** rest only after the output has been quiet for at least the effect's tail (`tail_samples()` plus latency, or the delay buffer's length), and never while Freeze is on.

### - [ ] 204. Recording plays at the wrong speed and pitch when input and output rates differ (High)

- **Status:** Fixed in part, see #220
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. The input is opened at the output's rate when the card can; otherwise it is converted as it comes in (`Resample`, tested by `an_input_at_another_rate_is_converted`). Not tried on hardware with two rates.
- **Reopened:** 2026-12-04 06:00 UTC: the review of the fixes found the fix incomplete, see #220

`src/engine.rs:4746`: `start_input` opens the input at its own default rate and `render_chunk` reads one input frame per output frame, with no resampling and no check. A USB microphone at 44.1 kHz with speakers at 48 kHz gives takes that play about 8.8 % fast and high, and the input queue keeps running dry, so monitoring crackles.

**Fix:** open the input at the output's rate (a supported config with `sample_rate == rt.sr`), resample, or refuse with a clear message.

### - [ ] 205. Reopening the output at another sample rate drops MIDI out, chase and plug-in state (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:4926`: `*rt = Rt::new(&song, sr)` keeps only the metronome, readout and input queue; `midi_out`, `out_ports`, `clock_ports` and `chase` are lost (the app sets the MIDI ones only at startup). `rt.song` is already the grooved copy, so the groove is applied twice, and hosted plug-ins go back to their last-saved state. Switching from a 44.1 kHz interface to 48 kHz headphones stops external synths and MIDI clock for the rest of the session.

**Fix:** rebuild from the UI's own Set (or `sync_song`) and carry over `midi_out`, `out_ports`, `clock_ports`, `chase` and the device instances, or have the UI apply them again after a reopen.

### - [ ] 206. Notes hang when a pitch-changing MIDI effect changes while a key is held (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:462` (`deliver_notes`) finds the sounding note by its id but sends the note-off at the new pitch `e.pitch`, not the one it started at. Hold C3 through Pitch +5 (F3 sounds), move Semi to +7 or switch Pitch off, let go: the note-off goes to G3 or C3 and the Subtractive Synth keeps F3 sounding until Stop.

**Fix:** when a note is matched by id, send `note_off_id` with the stored pitch `sounding[k].0`.

### - [ ] 207. Deleting or reordering a rack chain rebuilds the later chains' devices under the audio lock (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:3976`: old chains are matched to new ones by position, and `prepare_devices` (`:3678`) skips device ids the engine already has, so moved devices are created, prepared and analysed in `sync_devices` under the engine lock. The same applies to kit returns (`:3993`) and a device moved to another track or rack. Deleting chain A of [A, B] where B holds a Cycle Blend and a hosted reverb stalls the audio, cuts the reverb tail and loses the plug-in's unsaved state.

**Fix:** pool all of the rack's old chain devices by id before rebuilding, and have `prepare_devices` also prepare devices whose place (track, rack, chain) changed.

### - [ ] 208. Export, freeze and bounce are cut short or padded when the Set has a tempo lane (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:5161`: the length is worked out from the static `song.tempo`, but rendering follows the tempo lane (`render_chunk`, `:2511`); `render_track` (`:5280`) does the same for freeze and bounce. A 64-bar song at 120 BPM that drops to 90 BPM for its second half exports 128 s and misses about the last 32 s.

**Fix:** render until `rt.beat >= end`, then add the tail frames, instead of a fixed frame count.

### - [ ] 209. Automation and modulators on a return track's devices do nothing (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:3116`: the returns' loop only calls `run_keyed`; it never calls `apply_device_auto` with the return's `auto` lanes, nor `modulate` for its modulators. Automation drawn for Reverb Decay on Return A, or an LFO on a return's filter cutoff, is ignored in playback.

**Fix:** in the return loop, run the same modulator and automation steps as for tracks (`run_devices_tuned`), with `a0` while playing.

### - [ ] 210. An Arpeggiator Gate above 100 % makes repeated notes shorter (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:1620`: each step queues a note-off at `at + gate`, which lands after the next step has started the same pitch again, clears `st.sounding` and cuts the new note. With one key held at Gate 150 %, every note after the first is cut half a step in; Chord style (`:1615`) double-triggers and then cuts its voices.

**Fix:** don't queue a gate note-off past the next step for a note the step-boundary note-off already ends, or drop pending note-offs for a pitch when it starts again.

### - [ ] 211. MIDI Echo sends note-offs for echoes that never sounded, cutting later notes (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:1317`: the `vel < 1` break only applies to note-ons, so every original note-off still queues `repeats` echo note-offs; for an id not sounding, `deliver_notes` falls back to the oldest note of that pitch. With Feedback 0 % and Repeats 8, playing the same key again soon after releasing it ends the new note early.

**Fix:** remember how many copies each note-on actually made (by id) and queue only that many note-offs.

### - [ ] 212. Devices on the Main track get automation late, no modulators and no sidechain (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:3141`: Main's automation is applied after `run_effect`, so a block late; modulators on Main never run; and a sidechain on a Main device is passed `None` (`sc_wanted` leaves Main out). A compressor on Main keyed from the kick never ducks, and an LFO on a Main EQ does nothing.

**Fix:** on Main, apply automation and run modulators before the devices, and pass the sidechain through `run_keyed` with Main's uid in `sc_wanted`.

### - [ ] 213. Muting a chain in a MIDI Effect Rack while notes play leaves notes hanging (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:4369`: a muted chain is skipped completely, so note-offs for notes it changed never reach the instrument, and note-offs a timed effect in it was holding back (Note Length, Echo) never come out. With chain A (Pitch +12) and chain B, hold C3, mute A, release: C4 hangs until Stop.

**Fix:** keep feeding note-offs, and running the pending queue, through muted chains; drop only their note-ons.

### - [ ] 214. Changing a track's MIDI To port during a note leaves it stuck on the old synth (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:3762`: the note-off goes to the new port, `ext_on` has no matching entry, and the clean-up at `:2966` never runs while playing with an output set. Switching MIDI To from Synth A to Synth B mid-note leaves Synth A ringing until the transport stops.

**Fix:** when a track's port or channel changes, send note-offs for its `ext_on` entries on the old port, and match note-offs on port, channel and pitch.

### - [ ] 215. Launching a scene also launches deactivated clips (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:2212` (`launch_scene`) only checks `is_some()`, while `launch` refuses inactive clips and `launch_row` treats them as empty. A deactivated clip in the scene stops the track's playing clip and runs silently, and can still fire follow actions.

**Fix:** check `c.active` the same way as `launch_row`.

### - [ ] 216. A return track's sends to other returns are silently dropped (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:3130`: `mix_out` for returns gets an empty bus list, so `ret.get_mut(si)` is always `None`, though the model keeps send values for returns (see #56). Turning up Return A's send to Return B sends nothing.

**Fix:** mix return-to-return sends (guarding against feedback loops), or remove and hide those sends.

### - [ ] 217. Exporting the loop range leaves out notes that began before the loop (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:5159`: `export_with` sets `rt.playing = true` directly instead of calling `play()`, so `chase_pending` stays false even with Chase MIDI Notes on. A pad chord held from bar 1 through bar 9, exported with a loop of bars 5–9, has no pad until the next note-on.

**Fix:** set `rt.chase_pending = true` (or call `rt.play()`) after positioning.

### - [ ] 220. After the output device changes rate, recording runs at the wrong speed again (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/engine.rs:4845`: `start_input` reads the output rate once and builds the input format and the `Resample` step from it (the fix for #204). `open()` rebuilds `Rt` at a new rate but keeps the running input stream and its queue. Input at 48 kHz, output switched from 48 to 44.1 kHz: takes play about 8.8 % slow and low, and the input queue overflows.

**Fix:** when `open()` changes `rt.sr` while an input stream runs, stop and restart the input, or update the resampler's step.

### - [ ] 221. Starting just past the loop end fires up to a beat of notes at once (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/engine.rs:2646`: after any wrap (the fix for #17), `e0` is set to `loop_start`, so `emit_notes` plays every note from the loop start up to the wrapped position, all at offset 0. The wrap takes any playhead up to a beat past the end, not only `loop_cut`'s small overshoot. Loop 0–16 with 1/16 hi-hats and the playhead at 16.9 (or the loop end dragged left of the playhead): the hats at 0, 0.25, 0.5 and 0.75 sound together.

**Fix:** move `e0` back only by the overshoot `loop_cut` can leave (when `a0 - loop_start` is under a frame or two of beats); otherwise keep `e0 = a0`.

### - [ ] 225. A device that panics every block panics hundreds of times a second, and nobody is told (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/engine.rs:275`: `run_guarded` (the fix for #1) silences only that block. The device is not marked faulted, the default panic hook writes to stderr (a lock and allocation) on the audio and worker threads each time, and `DSP_PANICS` is never read. #1's fix asked for the track to be marked faulted and reported through `problems`; the comment saying the message "went to the log" is wrong, as no hook is installed. A routine that indexes out of range every block gives a silent track, piling dropouts and no explanation.

**Fix:** after a panic, mark the track or device faulted and skip it from then on; have the interface read `DSP_PANICS` and report it.

### - [ ] 227. Device code outside the worker pool is still not guarded against panics (High)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/engine.rs:3123`: #1 is marked fixed ("caught on the workers and the audio thread"), but the single-thread path (`run_devices` when not parallel), External Audio Effect tracks (`here`), the returns and the Main track run device code without `catch_unwind`. With threads set to 1, or a panicking device on a return, the panic unwinds through the audio callback and the audio stops.

**Fix:** wrap those `run_devices`/`run_effect` calls the same way as `Pool::run`.

## Security and network

### - [ ] 2. Network Sync takes gossiped addresses without limit or check (Medium)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass)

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
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass); the Network Sync id at `src/netsync.rs:247` is made the same way

`src/mcp_live.rs:478` (`new_token`, also used for session ids) builds tokens from `RandomState`
hashes of the time and the process id. `RandomState`'s keys are random, so this is hard to guess in
practice, but it is not a cryptographic generator.

**Fix:** `getrandom::fill(&mut [0u8; 32])` and hex-encode it.

### - [ ] 7. A symbolic link in the MCP folder leads outside it (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass); the same gap is in `src/control.rs:75`, see #32

`src/mcp.rs:90` (`inside`) refuses `..`, absolute paths and drive letters, but a link inside the MCP
folder (`mixes -> /home/me`) still lets `open_set`, `save_set` and `export_audio` reach other
folders. Only someone who can already write to that folder can make such a link.

**Fix:** after joining, `canonicalize` the parent folder and check it `starts_with` the
canonicalized MCP folder; for a new file, check its parent, and refuse when the file itself is a
link (`symlink_metadata`).

### - [ ] 8. Anyone on the network can change tempo and start/stop (Info)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass); a forged "bye" packet (`src/netsync.rs:339`) also removes any peer from the list

By design (as with Ableton Link) Network Sync has no pairing or password: with it on, any device on
the same network can set the tempo and, when Start/Stop Sync is on, start and stop the transport.

**Fix:** say so next to the Network Sync setting. If it matters later, add an optional shared
session name or key that packets must carry (an HMAC over the packet with the key).

### - [x] 26. One forged Network Sync packet stops playback (High)

- **Status:** Verified
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca` (part 2 of the full `src/` review)
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `decode` refuses bps outside 0-20, quantum outside 0-1024 and a phase outside 0..quantum; `set_trim` stores 0 for a value that is not finite.
- **Verified:** 2026-12-04 05:42 UTC, by the test `messages_go_there_and_back`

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
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass)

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
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass)

`src/netsync.rs:319`: the receive loop only ends when `recv_from` returns an error. While packets
keep arriving (even ones that fail `decode`), the sending, peer expiry and trim update below it
never run. Junk sent to port 20809 faster than it is read makes the other copies drop this one,
and its own peer list and trim go stale.

**Fix:** handle at most a fixed number of datagrams per round (say 64) or a time budget, then go on
to sending and expiry.

### - [ ] 31. The MCP server accepts `Origin: null` and a missing Host (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass)

`src/mcp_live.rs:357`: `Origin: null` is what sandboxed iframes, `data:` and `file://` pages send,
so the Origin check does not keep that web content out, and a request without a Host header is
accepted too. The access token still blocks such requests, so only one layer is weakened. The rest
of the MCP server held up: size and time limits, Host and token checks, connection slots and the
permission checks are sound.

**Fix:** refuse `Origin: null`, and refuse requests without a Host header (HTTP/1.1 requires it).

### - [ ] 32. A link in the Automation folder lets screenshots be written outside it (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass)

`src/control.rs:75` (`write_shot`) refuses `..`, absolute paths and drive letters, but joins the name
to `Automation/` without checking for links, the same gap as #7. With `Automation/out -> ~/.config`,
`ui.screenshot {path: "out/autostart.png"}` writes outside the folder.

**Fix:** as for #7: canonicalize the parent folder, check it is still under `Automation/`, and
refuse when the target is itself a link. One shared helper for both.

### - [ ] 125. The single-instance listener can be stalled or made to use up memory (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 3)

`src/single.rs:119`: `BufReader::lines()` reads a whole line before the 4096-byte check, so a local
client sending bytes without a newline grows the buffer without limit; and one that connects and
never closes blocks the single-threaded loop, so later launches' Sets never open.

**Fix:** read with a size cap, set a read timeout, or handle each connection on its own short
thread.

### - [ ] 126. On Windows, another user can take over AbleCraft's hand-over pipe (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/single.rs:63`: the pipe is the predictable, global `\\.\pipe\ablecraft-<USERNAME>`, and any
server answering on it counts as a running AbleCraft (the module comment says only this user can
reach it, which is not true of named pipes). Another account on a shared PC that creates it first
receives every launch's Set paths, and AbleCraft never opens.

**Fix:** name the pipe after the user's SID or session, create it with an access list for the
current user only and `FILE_FLAG_FIRST_PIPE_INSTANCE`, and check the server's user before handing
paths over.

### - [ ] 192. A copy joining Network Sync can switch the session to its own tempo (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/netsync.rs:207` (`State::take`): `fresh` is cleared only when a packet is heard, so a copy that has played alone is still fresh when a second copy appears. Both then take each other's tempo and stamp, and the higher id decides. Copy A plays alone at 128 BPM; copy B starts at 100 BPM. If A's id is lower, A keeps 100 and B moves to 100: the running session jumps to the newcomer's tempo, about half the time. Even when it settles back, A's tempo flickers for about 200 ms during playback.

**Fix:** clear `fresh` once a copy has sent for a while without hearing anyone, or carry a "joined" flag or start time in the packet so only the newer copy takes the other's tempo.

### - [ ] 193. Copies with different time signatures never get in step and keep nudging each other's speed (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/netsync.rs:427`: each packet carries the sender's `quantum`, but the receiver wraps the peer's phase with its own (`session_now` `rem_euclid(q)`, then `trim_for(wrap(s - c, q))`). With A in 3/4 and B in 4/4, both at 120 BPM, B sees A's phase run 0→3 and jump to 0 while its own runs 0→4. The error swings by up to a beat each bar, so the trim switches between +5 % and −5 % and both copies audibly speed up and slow down.

**Fix:** use `p.quantum` per peer and compare beats modulo a common quantum (the beat phase modulo 1 when the quanta differ), or send an absolute beat count.

### - [ ] 194. An assistant can put instruments and MIDI effects where the interface would not (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/mcp.rs:313`: `add_device` and `add_track` push whatever `make_device` returns onto the end of the chain, skipping the rules `place_device` and Paste Device enforce (an instrument only on a MIDI track and replacing the old one, MIDI effects before the instrument). `add_track {kind:'audio', sound:'Sub Bass'}` gives an audio track with a synth; `add_device` of a second synth on a MIDI track puts it behind the effects, where it is never heard; an arpeggiator added this way lands after the instrument and does nothing. The same class as #70.

**Fix:** apply `place_device`'s rules in `add_device` and `add_track`, or refuse those cases with an error the assistant can read.

### - [ ] 195. In live mode, an assistant's `save_set` saves hosted plug-ins at their last-saved patch (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/mcp.rs:450` writes `serde_json::to_string(&self.song)`, skipping `App::set_json_of`, which asks the engine for each CLAP/VST3 plug-in's state first. The person tweaks a VST3 synth without saving, an assistant calls `save_set {file:'mix'}`, and MCP/mix.ablecraft reopens with the old patch (or the defaults if the Set was never saved). The same gap as #148.

**Fix:** in live mode, save through `set_json_of`, for example by handling `save_set` in `mcp_live.rs` the way `export_audio` is handled.

### - [ ] 196. An assistant's `export_audio` starts hosted plug-ins off the UI thread, with stale state (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/mcp_live.rs:1496`: `export_with` runs `Rt::new_offline` and `sync` on the `mcp-export` worker thread, which call `plugins::create` there, though `src/plugins.rs` says instances must be created on the UI thread (VST3 and CLAP expect activation there). The cloned Set's `d.state` is also not refreshed from the engine. With a VST3 instrument in the Set, some plug-ins crash or deadlock, taking AbleCraft and unsaved work with them; those that survive render the patch from the last save, not the one playing.

**Fix:** before handing the copy to the worker, fill each hosted device's `state` the way `set_json_of` does; create the hosted instances on the UI thread, or refuse an MCP export while the Set has hosted plug-ins.

### - [ ] 199. At the Edit level an assistant can record from the microphone, which the permission text does not say (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/mcp_live.rs:70`: `edit.arm_track`, `playback.record_arrangement` and `playback.record_session` are offered at level 2, but the Edit text in `LEVELS` lists only tracks, devices, clips, notes, mixing, tempo and key. With Edit and "Ask me" off, an assistant can select an audio track, arm it and record the room into the Set; at Full, `export_audio` can then write it to a file.

**Fix:** hold back arm and record from assistants (`command_level` → None), or give them their own level, and say so in the Allow window and Settings > MCP.

### - [ ] 200. The Allow window describes `file.new` as writing a file, but it replaces the open Set (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/mcp_live.rs:751`: `undo_note` treats every `file.*` command as a file write, so `run_command {id:'file.new'}` is shown as "It writes a file, which Ctrl+Z can't take back". It goes through `request_new` and, unlike the `new_set` tool, does not keep the old Set as an undo step. The person allows what reads as a save and their Set is closed and replaced by an empty one.

**Fix:** give `file.new` the same "It replaces your Set…" note as `new_set` (with the correct undo wording), and keep "writes a file" for `file.save`.

### - [ ] 201. An assistant can still focus the browser search box through `navigate.browser` (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/command_run.rs:128`: `command_level` holds back `view.search_browser` because it types for the person, but `navigate.browser` (level 1) runs the same `focus_search(ctx)`. At "Play & navigate", an assistant running it while the person plays the computer MIDI keyboard sends their next keystrokes into the search box instead of playing notes.

**Fix:** make `navigate.browser` show the browser without focusing the search field, or hold it back in `command_level` too.

## MIDI

### - [ ] 30. Sending MIDI out can stall the audio thread, and its queue has no limit (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass)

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
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass)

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
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass)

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
- **Re-checked:** 2026-12-03 14:25 UTC, still present; a fourth place: the note editor's beat lines (`src/detail.rs:1726`) draw every bar of a zoomed-out long clip (second pass of part 6a)

The same kind of loop as #28, in three more places: E+click to split a note scans every grid step of
the note's length (`src/detail.rs:2172`); the clip envelope editor draws one grid line per beat over
the clip length (`:1119`, `while b <= len`); and arrangement loop seams draw one line per loop pass
(`src/arrange.rs:520`). A note of 1e9 beats (imported, or made by an assistant) hangs E+click; near
1e16 the envelope loop never ends, because `b += 1.0` stops changing `b`.

**Fix:** search for the split only near the click, draw only visible grid lines with a cap, and
start the seam loop at the first visible pass with a cap (as `draw_clip_body_at` does with 256).
With #28's limits on note and clip lengths, these become safe too.

### - [x] 68. Every save and autosave holds the audio lock while plug-ins give their state (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. The engine lock is taken for one plug-in at a time and let go between them (none at all without hosted plug-ins); plug-ins inside racks are found too. The JSON is still written on the interface thread.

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

### - [x] 73. Typing "nan" as the tempo sets a NaN tempo (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca` (part 6b of the full `src/` review)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. The typed tempo and typed bar.beat.sixteenth positions accept finite numbers only.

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
- **Re-checked:** 2026-12-03 14:25 UTC, still present, and in more places: every device display reads `engine.lock().sr` (`src/detail.rs:578`), Session View locks once per visible empty slot of armed audio tracks (`src/session.rs:318`), and `audio_input_tick`, `grid_feedback` and the repaint check lock every frame (`src/app.rs:5559`, `:5590`, `:5342`, `:6994`) (second pass of part 6a)

`src/controlbar.rs:899` reads `self.engine.lock().sr` on every frame, and `src/browser.rs:1779`
locks the engine every frame while a preview waveform shows. The interface then waits on audio
blocks, and the audio thread can wait on the interface.

**Fix:** read `self.rv.sr`, as `:866` already does, and report the preview position through `rv`.

The browser has no rename, delete or move actions on files (it only adds and removes Places
folders), so it cannot lose files.

### - [x] 156. Dragging the loop brace's start handle can crash AbleCraft (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 6a)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `min`/`max` instead of `clamp`, which cannot panic.

`src/arrange.rs:837`: `snap(beat).clamp(0.0, end - grid)` panics when the loop is shorter than one
grid step (a 1-bar loop with a 2-bar fixed grid, or zoomed far out), and unsaved work is lost.

**Fix:** `.max(0.0).min((end - grid.min(end)).max(0.0))`, or limit the step to the loop's length.

### - [x] 157. Cut with notes selected can delete the whole clip (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Cut deletes the copied notes themselves (`delete_selected_notes`), whatever has the focus.

`src/app.rs:4042`: Cut copies the selected notes, then calls `delete_selected()`, which deletes
notes only while the note editor has focus. Choosing Edit > Cut from the menu bar takes the focus
away, so the whole clip is deleted while only the notes go to the clipboard.

**Fix:** in Cut's notes branch, remove the selected notes from the clip directly.

### - [x] 158. Dropping a Set file on the window throws away unsaved changes (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Dropped Sets go through `Pending2::OpenPath`, which asks "Save changes?" first.

`src/app.rs:6432` (`handle_drop`) calls `open_path` directly, while File > Open and the browser ask
"Save changes?" first; `replace_song` also clears Undo. An hour of unsaved work is gone (only an
older autosave may remain).

**Fix:** `self.request(Pending2::OpenPath(p))` for dropped Set files.

### - [ ] 159. Cut on a group track loses the tracks inside it (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/session.rs:1681`: the track menu's Cut copies only the group header, then deletes the group
with all its tracks; Paste brings back an empty group. Copy has the same gap.

**Fix:** copy the group with its tracks and paste them together, or disable Cut and Copy for groups.

### - [ ] 160. Unfreezing after scene edits puts clips in the wrong scenes (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/app.rs:4773`: Unfreeze restores the frozen copy, but deleting, inserting or duplicating scenes
(`:2405`, `:2379`) shifts only `t.slots`, never `t.frozen.slots`, so the clips come back one row off.

**Fix:** apply every scene insert or delete to the frozen copy too.

### - [ ] 161. Moving an arrangement clip sweeps up automation it passes over (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/arrange.rs:753`: with Lock Envelopes off, each drag frame moves the points under the clip's
current position, so points the clip slides over are carried along: a volume dip at beats 8–9 ends
up at 20–21 after dragging a clip from 0 to 16.

**Fix:** record which points were under the clip when the drag starts, and move only those.

### - [ ] 162. A clip dropped or pasted onto a group or frozen track disappears (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/arrange.rs:729`: moving a clip between lanes only compares the track kind, and group tracks
are Audio; `move_session_clip` (`src/app.rs:2516`) and Paste (`:4188`, `:4197`) don't check groups
or frozen tracks either. A group lane draws only its members' clips, so the clip can't be seen; a
clip on a frozen track is dropped by Unfreeze.

**Fix:** skip group and frozen tracks as drop or paste destinations in all three places.

### - [ ] 163. Hot-swap stays on after another Set is opened (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/app.rs:3592`: `hot_swap` is never cleared by opening a Set, Undo or Delete Track. Device ids
are small per-Set counters, so the next browser double-click can replace a device in the new Set
the person never chose.

**Fix:** clear `hot_swap`, `macro_map` and `kit_fx_edit` in `fresh_set_view`, `after_history` and
`delete_track`.

### - [ ] 164. Import Audio with several files keeps only the last (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/app.rs:4018`: every file goes to the same selected slot, each replacing the one before; in the
Arrangement they stack at the same position. Importing kick, snare and hat keeps only hat.

**Fix:** put the rest in the next empty slots, or one after another on the timeline.

### - [ ] 165. Automation points snap to the grid with Snap off (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/arrange.rs:1808`: `auto_lane_ui` has its own snap that ignores Snap to Grid, so new points land
on grid lines (while dragging them is free).

**Fix:** pass the view's snap setting into `auto_lane_ui`.

### - [x] 166. Locate Missing Samples skips Undo and the save prompt (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 6b)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Locate Missing Samples marks the Set changed: an undo step and the save prompt.

`src/browser.rs:1978` (`relink_from`) changes sample paths and loads the audio without marking the
Set as changed, and the undo copy still holds the old paths with no audio. The next edit and Undo
makes every relinked sample silent again, and closing right after asks nothing, so the new paths
are lost.

**Fix:** mark the Set changed and update the committed copy (and undo snapshots), or reload missing
audio after every history move.

### - [ ] 167. Settings > Audio lists the system's inputs every frame (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/dialogs.rs:347` calls `list_inputs()`, which makes an audio host and lists every input device,
on each frame; the page also locks the engine twice a frame (`:361`, `:377`), and the MIDI page
calls `apply_clock_ports()` every frame (`:515`). The window stutters while the page is open.

**Fix:** list the inputs when the page opens (and on rescan), and read the sample rate and latency
from `self.rv`.

### - [ ] 168. The browser does work that grows with the square of the list, every frame (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/browser.rs:197` (`display_order`) scans every row for each top-level row, and with filters
shown `would_show` (`:1248`) and `pass` (`:1383`) scan every row per tag chip, building strings. A
folder of 20,000 WAVs is about 4e8 steps a frame: the window freezes.

**Fix:** group children by parent in one pass, and work out the tag sets once per list.

### - [ ] 169. Arpeggiate on a very long note hangs or runs out of memory (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/clippanel.rs:1395`: Arpeggiate makes `len / rate` notes per chord with no cap, so a 1e9-beat
note at 1/32 makes 8e9 notes. The same kind as #134.

**Fix:** cap the count (by the clip length, and at an absolute limit), and skip lengths that are
not finite.

### - [ ] 170. Rack macro mappings move to the wrong chain or device (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/rackview.rs:259`: Duplicate Chain inserts the copy after the original without shifting the
macro mappings on later chains (Delete Chain does shift them), and Add Device (`:446`) and a browser
drop (`:461`) put MIDI effects at the front without shifting the device numbers. A macro on chain
B's filter ends up moving the copy's device; a macro on a Reverb ends up on the Synth.

**Fix:** when a chain or device is inserted, raise the chain and device numbers of every mapping at
or after the insert point.

### - [ ] 171. Stretch ×2 or /2 leaves the loop and markers behind (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/clippanel.rs:889`: stretching the whole clip scales its length and notes but not the loop
start, start and end markers or envelopes. A clip looping 4–8 stretched /2 loops a sliver; ×2 loops
4–16 with the notes at 8–16.

**Fix:** scale the loop start, markers and envelope points by the same factor.

### - [ ] 172. Duplicate Loop ignores the loop start (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/clippanel.rs:404` copies the notes from 0 to the length and doubles it, ignoring the loop
start, so a clip with an intro at 0–4 and loop 4–8 gets the intro again at 8–12 inside the loop.

**Fix:** copy only the loop's notes, shifted by the loop's span, and grow the length by that span.

### - [ ] 173. Collect All and Save collects nothing (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/menus.rs:367`: File > Collect All and Save only saves; no sample is copied into the project
folder. Moving the folder to another computer leaves every outside sample missing, though the
person believed it was collected.

**Fix:** copy outside samples into the Set's Samples folder and rewrite their paths before saving,
or rename or grey out the entry until that exists.

### - [ ] 174. The Drum Synth's pads can leave a note held (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/devview.rs:746`: a pad sends its note-off only when released over the same pad; press, drag
off and release, and the note stays held.

**Fix:** remember the pressed pad and send its note-off on any release.

### - [ ] 175. Cycle Blend's view caches analyses by memory address (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/zoneview.rs:271` keys the analysis by the sample's pointer address: entries are never removed,
the analysis runs on the interface thread (a freeze per new sample), and a new sample at a freed
address shows the old sample's analysis.

**Fix:** keep the analysis with the audio data, drop it with the sample, and analyse off the
interface thread (with #49).

### - [ ] 176. Loading Cycle Blend's source B also fills an empty A (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/zoneview.rs:321`: Load... on B with no A also puts the sample in A, though the comment says A
stays as it is, so blending is a no-op until A is replaced.

**Fix:** leave A empty, or say so in the comment and the hint.

### - [ ] 177. A theme test races the other theme tests (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/craftui.rs:153` (`every_theme_makes_a_craft_theme`) changes the global theme and Look trims
without taking `theme::tests::turn()`, which the other theme tests take, so they fail at random.

**Fix:** take `crate::theme::tests::turn()` (made `pub(crate)`) at the start of the test.

### - [ ] 178. The status bar's clip overview copies the whole clip every frame (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/controlbar.rs:1055` clones the selected clip with all its notes each frame and draws every
note; with 100,000 notes that is stutter and memory churn.

**Fix:** borrow the clip, and draw only as many notes as the overview's width can show.

### - [ ] 179. Edit MIDI Map from the menu leaves Key Map on (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/menus.rs:835` turns MIDI Map mode on without turning Key Map off, unlike the control bar, so
both modes take the same click.

**Fix:** set `key_map_mode = false` and `map_sel = None` there, as the control bar does.

### - [ ] 197. The MPE tab freezes the window on a Set with a time signature of 0 (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/mpe.rs:34`: `clip_bar_len` returns `bar_len()`, which is 0 when `sig_num` is 0, so `b += bar` never moves and `while b <= len` never ends. `Song::fix` does not repair a 0 signature (#58). Open a hand-edited or foreign Set with `sig_num: 0`, select a MIDI clip and open Clip View > MPE: the window stops answering and unsaved work is lost. A different trigger from #28's huge length.

**Fix:** `let bar = self.song.clip_bar_len(nc).max(1.0/16.0)`, cap the number of lines, and clamp the signature in `Song::fix` (#58).

### - [ ] 198. The Plug-Ins browser reads and parses the plug-in list from disk every frame (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/plugins.rs:274`: `rows_for` runs every frame (`src/browser.rs:1128`) and calls `plugins::list()` (a file read and JSON parse) and `plugin_labels`, which lower-cases every name against every other name: about 4 million string allocations a frame with 2,000 plug-ins, so the interface stutters. If the list file can't be read or written, `scan_hosted` and `save_list` (an atomic write and sync) run every frame instead. The same pattern as #75.

**Fix:** cache the list and labels in the App, and refresh them only after a scan or rescan.

### - [ ] 202. While an assistant waits for a change, the interface takes the engine lock ten times a second (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/mcp_live.rs:1001`: `live_snapshot` reads `self.engine.lock().playing` and `live_state` reads `rt.playing` and `rt.beat`; `mcp_logic` repaints every 100 ms during `wait_for_change`, so the interface and the audio callback wait on each other, which risks dropouts with small buffers. The same pattern as #82.

**Fix:** read `self.rv.playing` and `self.rv.beat`, as the rest of the snapshot already does with `self.rv.tracks`.

## Files

### - [x] 3. A compressed Set or preset can unpack to any size (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 13:23 UTC, still present (part 3 of the full review)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Unpacking stops at 512 MB with "too big to open".

`src/library.rs:115` (`read_maybe_gz`, used for `.als` Sets and `.adg`/`.adv` presets): the gzip
stream is unpacked with `read_to_string` and no limit. A small file (a few MB) built to unpack to
tens of GB makes AbleCraft use up the memory and be killed, which breaks the never-crash rule for
files downloaded from anywhere.

**Fix:** `GzDecoder::new(&raw[..]).take(LIMIT + 1).read_to_string(...)` with a limit such as
512 MB, and return "too big to open" when more than `LIMIT` bytes come out.

### - [x] 34. Opening a Set or preset with bad loop values crashes AbleCraft (High)

- **Status:** Verified
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca` (part 3 of the full `src/` review)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Loop values that are not finite or past a million beats are left out, and `min`/`max` replaces `clamp`.
- **Verified:** 2026-12-04 05:42 UTC, by the test `a_hostile_set_opens_without_a_crash`

`src/als.rs:1071` (`read_clip`): `c.start_marker = (...).clamp(0.0, c.length - 0.0625)` panics when
the upper bound is below 0 or NaN, and the loop values come from the file unchecked. A MidiClip with
`<LoopStart Value="-1e308"/>` and no LoopEnd gives a length of 0 and `clamp(0.0, -0.0625)` panics
("min > max"); `Value="-inf"` gives a NaN length and panics too. A downloaded `.als` takes
AbleCraft down, against the never-crash rule.

**Fix:** drop loop and marker values that are not finite or out of range (say beyond ±1e6 beats)
before the arithmetic, and use `.max(0.0).min(hi.max(0.0))` instead of `clamp`, which can never
panic. Add a test that opens such a clip.

### - [x] 35. A Set can load with a NaN tempo, volume or setting (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Every number read from a Live Set goes through `fin`, which refuses values that are not finite.

`src/als.rs:487`: Rust's number parser accepts "NaN" and "inf", and `clamp` passes NaN straight
through. The tempo (`:487`), track volume, pan and sends (`:580`–`:589`), chain volume and pan
(`:729`–`:731`), device settings in `apply_settings` (`:912`) and automation values
(`AutoConv::norm`) are only clamped, and `Song::fix` does not repair them. A NaN tempo makes every
beat-to-sample conversion NaN (and leads into #34's panic); a NaN volume carries through the mix to
the main output.

**Fix:** parse numbers through one helper that refuses values that are not finite
(`.filter(|v| v.is_finite())`) before clamping.

### - [ ] 36. On Windows, a Set or SFZ can make AbleCraft send your sign-in to another computer (High)

- **Status:** Fixed in part, see #219
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`
- **Re-checked:** 2026-12-03 14:25 UTC, still present; also in drum kits (`load_kit`, `src/library.rs:85`, any absolute pad path) and `.acpreset` samples (second pass of part 3)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Network and device paths a Set, kit, preset or SFZ names are never touched unless they are inside the file's own folder or a Places folder (`library::may_open`, used by `locate_sample`, `reload_audio`, kits, SFZ and `.acpreset`). A mapped network drive letter is not detected.
- **Verified (withdrawn):** 2026-12-04 05:42 UTC, by the test `network_paths_from_files_are_refused`
- **Reopened:** 2026-12-04 06:00 UTC: the review of the fixes found the fix incomplete, see #219

`src/library.rs:163` (`locate_sample`) calls `is_file()` on whatever absolute `FileRef/Path` a Set
or preset names, and `src/sfz.rs:240` does the same with `dir.join(sample)`. A network path such as
`\\attacker.example\s\kick.wav` makes Windows connect to that computer and send the user's NTLM
sign-in hash, and the window also stalls until the network times out.

**Fix:** before touching the file system, refuse network (UNC) paths, `\\?\` and `\\.\` device
paths, and absolute paths on a network drive; for relative paths, refuse `..` steps that lead out of
the Set's folder.

### - [x] 37. A small Set can use up all memory through its track and scene counts (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Live Sets with more than 1,000 tracks or scenes are refused, and slots past 1,000 are not made.

`src/als.rs:531`: nothing limits the number of scenes or tracks, and every track's slots are
resized to the largest count (`t.slots.resize(rows, None)` at `:673`, and again in `Song::fix`), so
memory grows as tracks × scenes. A few MB of gzip that unpacks to 200,000 scenes and 2,000 tracks is
400 million clip slots, hundreds of GB.

**Fix:** cap scenes and tracks while parsing (for example 1,000 each) and refuse the Set past that.
Do it together with #3.

### - [ ] 38. A small SFZ can hang AbleCraft or use up its memory (Medium)

- **Status:** Fixed in part, see #218
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. At most 256 defines; the file is refused once the text grows past four times its size plus 4 MB.
- **Verified (withdrawn):** 2026-12-04 05:42 UTC, by the test `a_hostile_sfz_is_bounded`
- **Reopened:** 2026-12-04 06:00 UTC: the review of the fixes found the fix incomplete, see #218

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

### - [x] 113. A Live Set with a grouped return track crashes AbleCraft (High)

- **Status:** Verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 3)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Only regular tracks keep a group link, and it is set with `get_mut`.
- **Verified:** 2026-12-04 05:42 UTC, by the test `a_hostile_set_opens_without_a_crash`

`src/als.rs:649`: the group link is stored with the index `song.tracks.len()` (`:639`) before the
track is moved to the returns (`:642`), so for a return with a TrackGroupId other than -1 it points
one past the last regular track, and `song.tracks[ti]` panics. If a regular track follows, that
track takes the return's group instead. A downloaded `.als` takes AbleCraft down.

**Fix:** record the group link only for regular tracks, and use `song.tracks.get_mut(ti)`.

### - [x] 114. A Set can load notes with a NaN or huge start or length (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Notes keep only finite starts and lengths up to a million beats.

`src/als.rs:1237` (`read_notes`) only refuses `start < 0.0 || len <= 0.0`, which is false for NaN,
and keeps "1e300" and "inf". A NaN length makes a note that never ends; a huge one freezes the
editors (#28, #67). #35 covers tempo, mixer, device and automation values, not notes.

**Fix:** keep a note only when its start and length are finite and within a sane bound (`MAX_BAR`
bars); clamp velocity and probability after the finite check.

### - [x] 115. A Set's audio clip can play at infinite or NaN gain or pitch (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Clip gain is held to -70..+24 dB, transpose to +-48 and detune to +-50, after the finite check.

`src/als.rs:1107`: SampleVolume, PitchCoarse and PitchFine go into `gain_db`, `transpose` and
`detune` unchecked. SampleVolume "1e300" gives about 6000 dB, so the clip is mixed at infinite
gain and the main output turns into inf/NaN; PitchCoarse "1e30" gives an infinite playback rate.

**Fix:** drop values that are not finite; clamp gain to −70…+24 dB, transpose to ±48 and detune
to ±50.

### - [x] 116. An SFZ with a "nan" value loads a zone that outputs NaN (Medium)

- **Status:** Verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `num` keeps only finite values.
- **Verified:** 2026-12-04 05:42 UTC, by the test `a_hostile_sfz_is_bounded`

`src/sfz.rs:161` (`num`) parses with `parse::<f32>()`, which accepts "nan" and "inf", and `clamp`
keeps NaN. `volume=nan`, `pan=nan`, `tune=nan` or `transpose=nan` makes the Multi Sampler's zone
gain or step NaN, so every key in the zone feeds NaN into the mix and the voice never ends.

**Fix:** keep only finite values in `num` before clamping (the same helper as #35).

### - [x] 117. A Scala tuning file can set NaN or infinite pitches (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. A pitch that is not finite or beyond +-12,000 cents is refused.

`src/library.rs:571`: ratios and cents are parsed with `f64::parse`, which accepts "nan", "inf" and
`1.e999`, and the later checks are false for NaN, so a line `nan/1` loads and notes on that degree
get a NaN frequency.

**Fix:** refuse any pitch that is not finite, and limit cents to a sane range (say ±10,000).

### - [ ] 118. Convert to MIDI puts notes at the wrong times on looped or warped clips (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/convert.rs:185`: `per_frame = (b1-b0)/(f1-f0)` assumes beats map to audio frames in a straight
line, but `frame_at` stops at the end of the audio and warping is not linear. A 1-bar loop
stretched to 8 bars puts every hit 8 times later than in the audio.

**Fix:** map each frame back to beats through the clip's warp mapping; for looped clips convert
one pass and repeat it, or refuse them.

### - [x] 119. A large SFZ can freeze AbleCraft while it is read (Medium)

- **Status:** Verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Regions stop at `MAX_REGIONS`, settings per header at 1,024, and inherited settings are looked up, not copied.
- **Verified:** 2026-12-04 05:42 UTC, by the test `a_hostile_sfz_is_bounded`

`src/sfz.rs:155`: `finish` copies the global, master and group settings for every region, and
`parse` does not limit regions (`MAX_REGIONS` only applies later, in `load`). A 10 MB file with a
50,000-setting `<global>` and 1,000,000 regions is about 5e10 copies on the interface thread. #38
covers only `#define`.

**Fix:** stop after `MAX_REGIONS` regions, cap settings per header, and look inherited values up
instead of copying the maps.

### - [ ] 120. Convert to MIDI freezes the window on a long clip (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/convert.rs:190` runs on the interface thread (`src/menus.rs:592`): Convert Melody detects
pitch on a 64 ms window every 10 ms, and Convert Drums copies the whole clip. A 10-minute clip
keeps the window frozen for minutes.

**Fix:** run the analysis on a worker thread with a progress note, or cap the length analysed.

### - [ ] 121. A SoundFont sample below 8 kHz plays too high and too fast (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/sf2.rs:60`: `sample_rate: r.sample_rate.max(8000)` labels the original frames with a higher
rate, so a 4 kHz sample plays an octave high at double speed.

**Fix:** write the real rate (refuse only 0), or resample when raising it.

### - [ ] 122. A groove file's values are not checked (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/library.rs:458` (`apply_groove`) only refuses a grid of 0 or less: a grid of 1e-300 moves
every note to beat 0, and a timing value of 1e300 moves notes far past the end (the #28/#67
freeze). `load_groove` takes the file as it is.

**Fix:** in `load_groove`, refuse a grid outside 1/64–4 beats, timing beyond ±grid, and velocities
outside −1…1.

### - [x] 123. A Set's song positions are not limited (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Locators, the loop and arrangement clip positions are held to a million beats (and finite, through `fin`).

`src/als.rs:498`: locator times, the transport loop (`:505`–`:506`) and arrangement clip start and
end (`:631`–`:636`) only go through `.max(0.0)`, which keeps infinity and 1e300. A clip starting
at 1e300 makes the arrangement's length 1e300 and the bar-by-bar loops run near forever; a loop
length of 1e300 never wraps.

**Fix:** drop values that are not finite and clamp positions to `MAX_BAR` bars.

### - [x] 124. A huge GlobalQuantisation crashes debug builds (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `saturating_add`.

`src/als.rs:514`: `quant_beats(q + 1)` overflows for `i64::MAX`, which panics in debug and test
builds (release builds wrap and fall back to 4 beats).

**Fix:** `q.saturating_add(1)`.

### - [ ] 218. A single SFZ define can still use up all memory before the size check runs (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/sfz.rs:151`: the size limit added for #38 is checked only after `clean.replace(k, v)` has built the whole new string. A 10 MB file with `#define $A` set to a 1 MB value and about 4.5 million `$A` uses makes one `replace` try to build about 4.5 TB, so AbleCraft runs out of memory and is killed before the check. #38's test does not cover a large define value.

**Fix:** before replacing, work out the new length (`clean.matches(k).count() * (v.len() - k.len())`, saturating) and refuse the file if it would pass the limit; also cap a define value's length.

### - [ ] 219. On Windows, `\??\` paths still let a Set reach another computer (High)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/library.rs:149`: `is_network_path` (the fix for #36) only spots paths that start with two slashes, but Windows also accepts NT paths starting with `\??\`, which Rust passes on unchanged. A downloaded .als naming `\??\UNC\attacker.example\s\kick.wav` gets through `may_open`, and `is_file()` opens an SMB connection that sends the user's NTLM hash.

**Fix:** allow only paths whose first component is a plain drive letter (`Prefix::Disk`) or relative, or at least also treat `\??\` and `\\?\` (either slash) as network or device paths.

### - [ ] 226. A Set whose samples are on another network share reopens silent, and saving keeps it that way (High)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/model.rs:2614`: `reload_audio` now refuses any network path outside the Set's folder and the Places folders (from the fix for #36), and `load_set` only logs the first error. A Set at `\\nas\projects\song.ablecraft` with samples in `\\nas\samples\` reopens with every clip silent; the only sign is a `log::warn`, and saving keeps clips with no audio.

**Fix:** tell the person which paths were refused (for example in the missing-samples note, with a way to allow the share or add it to Places), or allow paths on the same server as the Set's folder.

### - [ ] 230. A Set past 512 MB unpacked can report bad text instead of "too big" (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/library.rs:119` (the fix for #3): `take(LIMIT + 1)` can stop inside a multi-byte UTF-8 character, and `read_to_string` then fails before the size check, so a gzip bomb with non-ASCII text near the limit says "stream did not contain valid UTF-8".

**Fix:** read into a `Vec<u8>` with `take(LIMIT + 1)`, check the length, then convert to text.

### - [ ] 231. The SFZ cap of 1,024 settings per header lets about 2,047 through (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/sfz.rs:204`: while `cur.len() < 1024`, up to 1,024 more are added at once, so a header with 1,023 settings followed by 1,024 more ends with 2,047.

**Fix:** `take(1024 - cur.len())`.

## Instruments and effects

The engine calls a device's `set_param` on the audio thread for automation and modulators, so
anything `set_param` does counts as audio-thread work.

### - [x] 44. Automating the Convolution Reverb rebuilds it on the audio thread every block (High)

- **Status:** Verified
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca` (part 4 of the full `src/` review)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. While sound plays, a changed control has the response built on a builder thread and swapped in by `process` (the delay line kept, so the tail goes on; old partitions freed on that thread). Before any sound and offline it is still built at once, so renders and the golden data are unchanged.
- **Verified:** 2026-12-04 05:42 UTC, by the test `a_control_moved_while_playing_builds_off_the_audio_thread`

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

### - [x] 53. Clip transforms crash on a selection that points past the last note (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. The selection handed to the tools keeps only notes the clip has, each once (`target_notes`).

`src/transform.rs:222`: Ornament, Strum (through `chord_groups`, `:75`), Span, Recombine, Velocity
Shaper, Time Warp and Connect index `c.notes[i]` directly, while Chop, Quantize and Glue check. If
notes are deleted (by another edit or undo) while a selection with higher indices is kept, running
one of them crashes AbleCraft.

**Fix:** drop selection indices `>= c.notes.len()` once, at the start of each tool or in the caller.

### - [ ] 127. Pitch Correct's dry and wet sound arrive 15 ms apart (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 4)

`src/fx4.rs:1686`: `latency()` reports 700 samples, so the other tracks are delayed by that much,
but `blend(x, y, mix)` mixes the undelayed input with the delayed output. Below 100 % Dry/Wet the
two voices are 14.6 ms apart (a phasey double), and the dry voice runs ahead of the backing.

**Fix:** delay the dry signal by `latency()` samples before blending, as the spectral effects do.

### - [ ] 128. The Saturating Limiter's lookahead doesn't stop peaks (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/fx4.rs:1557`: the gain drops at once but starts to recover on the next sample, so when the
delayed peak comes out 3 ms later the gain has partly recovered: a 2× peak with 5 ms release comes
out about 1.45× the ceiling and is hard-clipped.

**Fix:** hold the lowest gain over the lookahead window (a running minimum), or delay the release
by the lookahead.

### - [ ] 129. Multi Drive's Rectify shape outputs DC on silence (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/fx4.rs:784`: `x.abs().min(1.5) - 0.5` is −0.5 for silence, and nothing after it removes DC;
it also feeds the feedback loop. A silent track outputs about −12 dBFS of DC, and bypassing the
device clicks.

**Fix:** make the shape zero at zero, or add a DC-blocking high-pass after the stages.

### - [ ] 130. The granular Random LFO ignores its rate (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/grain.rs:668`: `settle()` draws a new random value on every sub-block, and the Random shape
returns it directly, so LFO Freq, Cycle and Sync do nothing: at 0.2 Hz the position jumps about
750 times a second.

**Fix:** draw a new value only when the LFO's phase wraps (per voice in Studio), as Auto Filter does.

### - [ ] 131. With the pedal down, a key struck again is cut off at pedal-up (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/inst.rs:266` (`basics!`, used by FM, Wavetable, E-Piano, Mallet and String): `note_off` keeps
the pitch in the pedal list, and `note_on` never takes it out, so lifting the pedal releases the
same key played again and still held. The Duo Synth already does this right (its test
`the_pedal_and_lost_note_offs_spare_other_notes`).

**Fix:** remove the pitch from the pedal list in `note_on`, or track note ids as the Duo Synth does.

### - [ ] 132. The sustain pedal does nothing on the granular instruments and Cycle Blend (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/grain.rs:966` (`Granular::midi`) handles pitch bend, RPN 0, CC 74 and pressure but not CC 64;
Cycle Blend has no `midi` at all, so it also ignores pitch bend. The engine leaves the pedal to each
instrument, so held chords release at once.

**Fix:** hold note-offs while CC 64 is 64 or more and release them on pedal-up, in both.

### - [ ] 133. Long synced times in Granular Delay and Triple Filter Delay are cut short (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/fx3.rs:396`: as #52 for Tempo Echo. Granular Delay holds 4 s but 2 bars at 100 BPM is 4.8 s,
and pitched grains start up to 6 s back; Triple Filter Delay (`:299`, `:326`) clamps at 5 s, short
for 16 sixteenths below 48 BPM. The time is wrong and fast grains run into the write head.

**Fix:** size the buffers for the longest synced time at the lowest tempo plus spray and grain
overshoot, or clamp and show it.

### - [ ] 134. The Generate tools freeze or run out of memory on a very long clip (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/transform.rs:344`: Shape, Rhythm, Euclidean, Seed and Stacks write one note per step over the
whole clip length, and Connect (`:313`) across any gap. A clip of 1e9 beats with Rhythm at 1/32
pushes 8e9 notes: AbleCraft hangs, then crashes.

**Fix:** refuse or cap generation past a sane length (`MAX_BAR` bars or a note count). With #28's
length limits this becomes safe too.

### - [ ] 135. The Snare Synth's second partial clicks every cycle (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/inst.rs:1217`: `sin_t(x.ph * 1.77)` uses the fundamental's phase, which wraps from 1 to 0, so
the partial jumps from about −0.99 to 0 each period: a buzzy click train at the tune frequency.

**Fix:** give the partial its own phase (`ph2 = fr(ph2 + f * 1.77 * isr)`).

### - [ ] 136. After one correction, Pitch Correct comb-filters the sound (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/fx4.rs:1678`: when the pitch ratio settles back near 1, the two read heads stop wherever they
were, 700 samples apart, and both stay in the mix: the voice plus a copy 700 samples later (notches
every 68 Hz) until the next correction.

**Fix:** when the ratio is near 1, glide to a single head, or crossfade to one fixed-delay head.

### - [ ] 137. Vinyl, Tube Drive and Pedal add a DC offset (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/fx2.rs:716`: Vinyl's Pinch adds `pinch*1.5*b*b` (positive on L, negative on R); Tube Drive with
Bias (`:370`) is lopsided with only a low-pass after it; Pedal's Overdrive (`:226`, `v + 0.15v²`)
has only EQs after it. Headroom is lost and bypassing clicks.

**Fix:** a DC-blocking high-pass (about 10–20 Hz) after each lopsided stage.

### - [ ] 138. The granular instruments and Cycle Blend ignore the Set's tuning (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/grain.rs:828` and `src/cycleblend.rs:460` work out pitch in equal temperament and never call
`soundcraft_dsp::tune_cents`, which every other instrument uses. With a microtonal tuning they play
out of tune with the rest of the Set.

**Fix:** add `tune_cents(note) / 100` to the semitones in both.

### - [ ] 139. Spectral Delay's longest time shrinks at high sample rates (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/fx4.rs:1153`: the history holds 400 frames of 256 samples: 2.1 s at 48 kHz, 1.06 s at 96 kHz,
0.53 s at 192 kHz, though Delay Time goes to 2000 ms.

**Fix:** size the history from the sample rate in `prepare`.

### - [ ] 140. Grain Stream and Studio can allocate on the audio thread while a key is held (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/grain.rs:565`: with Hold on, every note is pushed onto `latched`, which is cleared only when no
voice is held and is never read. `nexpr` here and in the Duo Synth (`src/inst/duo.rs:145`) is made
with room for 16 but filled to 128, so busy MPE blocks reallocate it.

**Fix:** remove `latched` (or bound it); make `nexpr` with room for 128.

### - [ ] 141. The Hi-Hat and Cymbal Synths move two octaves per octave (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/inst.rs:1223`: `f = tune * x.pitch` already includes the key, and `fm = f * 0.1 * x.pitch * isr`
multiplies by it again, while the noise filters don't follow the key at all, so the tone falls apart
across the keys.

**Fix:** drop the second `x.pitch` (and scale the filters by it if they should follow).

### - [ ] 142. String Physics plays low notes sharp at high sample rates (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/inst.rs:983`: the string is at most 4094 samples, so at 192 kHz every note below about 47 Hz
(F#1) sounds at 47 Hz: E1 is more than two semitones sharp.

**Fix:** size the string buffer from the sample rate in `prepare`.

### - [ ] 143. Cycle Blend's Blend mode is silent with only sample B (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/cycleblend.rs:417`: in Blend mode the source is sample A with no fallback, while modes A and B
fall back to the other sample.

**Fix:** `src[0].clone().or(src[1].clone())` for Blend too.

### - [ ] 144. Dual Reverb's last reflections clamp at maximum Predelay and Size (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/fx4.rs:927`: the predelay buffer holds 0.32 s, but 250 ms predelay plus the last tap at full
Size is about 0.35 s, so those taps all read the oldest sample.

**Fix:** size the buffer for the longest predelay plus the last tap, with a margin.

### - [ ] 222. The Convolution Reverb starts its builder thread on the audio thread (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/convo.rs:86`: the first control change while sound plays reaches `builder()` from `set_param`/`process` on the audio thread, and `get_or_init` creates the channel and spawns the `ablecraft-convolution` thread there, under the engine lock. With Decay automated, the first change can drop out the buffer. From the fix for #44.

**Fix:** create the builder thread when the plug-in is made or prepared (UI side); on the audio thread only `try_lock` and clone the sender.

### - [ ] 223. Old reverb partitions can still be freed on the audio thread (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/convo.rs:208`: `tx.try_send(ToBuilder::Free(old))` drops the message, and the megabytes of lanes in it, right there when the 64-slot queue is full or `builder()` returns None because another convolver holds the `try_lock`. Several convolution reverbs with LFOs on Low Cut fill the queue with Build jobs, and a swap's Free then deallocates in the audio callback. From the fix for #44.

**Fix:** keep lanes that couldn't be sent in a slot on the Convolver and retry the hand-off on later blocks.

### - [ ] 224. The reverb can keep the previous IR file's sound after a new file is loaded (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/convo.rs:178`: `rebuild()` sets `building = None` but neither clears `done` nor marks a build in flight as stale, and `Key` records only whether a file is loaded, not which. With file A playing, move Low Cut (a job with A starts), load file B, move Low Cut away and back before the job ends: `take_built` takes A's lanes, sees `key() == built`, and keeps A's response while B is shown. From the fix for #44.

**Fix:** add a generation counter (bumped in `rebuild`/`prepare`) to `Job` and its result, drop older generations, and clear `done` in `rebuild`.

## Song model and editing

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

### - [x] 54. Cut, Delete, Insert and Paste Time leave tempo, Main, return and take lanes behind (High)

- **Status:** Verified
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca` (part 5 of the full `src/` review)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Cut, Delete, Insert and Paste Time move the returns' and the Main track's lanes (tempo too), take lanes with their comped ranges, and time signature changes.
- **Verified:** 2026-12-04 05:42 UTC, by the test `time_edits_move_every_lane`

`src/model.rs:2750` (`delete_time`, `insert_time`, `paste_time`) moves only the regular tracks'
clips and automation, and the locators. The Main track's tempo and volume lanes, the returns'
automation, the time signature changes and the take lanes (their clips and comped ranges) stay
where they were. Delete bars 8–16 of a Set with a tempo ramp at bar 32: the music moves 8 bars
earlier, the ramp does not, and the drop plays at the wrong tempo; a 3/4 change lands in the wrong
bar; take lanes no longer line up, so comping copies the wrong audio.

**Fix:** shift `master.auto`, `returns[*].auto`, `sig_changes` and `takes[*].clips` / `comped` in
all three, the same way as the track lanes.

### - [x] 55. Take lanes and samples inside racks are silent after a Set is reopened (High)

- **Status:** Verified
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `Song::audio_refs_mut` walks take lanes, racks and kit returns at any depth and frozen originals; `reload_audio` and `relink_missing` use it.
- **Verified:** 2026-12-04 05:42 UTC, by the test `reopening_loads_takes_racks_and_frozen_tracks`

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

### - [x] 57. Paste Time puts automation on whichever lane is in the same position (Medium)

- **Status:** Verified
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `TimeChunk` keeps each lane's target; Paste Time finds or makes the lane by target.
- **Verified:** 2026-12-04 05:42 UTC, by the test `time_edits_move_every_lane`

`src/model.rs:2815`: automation is matched to lanes by position in `t.auto`, not by what the lane
controls. Copy time on a track with lanes [Volume, Filter Freq], delete the Volume lane, paste: the
volume points go into Filter Freq and push the cutoff near its maximum. A lane missing on the paste
side is dropped without a word.

**Fix:** keep the `AutoTarget` with each lane in `TimeChunk`, and on paste find or create the lane
by target (`ensure_auto`).

### - [ ] 58. A Set can hand out duplicate ids, and a 0 time signature or tempo is not repaired (Medium)

- **Status:** Fixed in part, see #228
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `Song::fix` raises `next_uid` past every track and device id (racks included) and repairs a tempo that is not finite or out of range and time signatures of 0 or not a power of two.
- **Reopened:** 2026-12-04 06:00 UTC: the review of the fixes found the fix incomplete, see #228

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

### - [x] 61. Insert MIDI Clip crashes when the Set has no tracks (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `get` instead of indexing.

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

### - [x] 146. A frozen track saved, reopened and unfrozen comes back silent (High)

- **Status:** Verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 5)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Fixed with #55: the frozen original's samples are loaded too.
- **Verified:** 2026-12-04 05:42 UTC, by the test `reopening_loads_takes_racks_and_frozen_tracks`

`src/model.rs:2579`: as #55, `reload_audio` and `relink_missing` never look inside `Track::frozen`
(the original track kept for Unfreeze), and audio is not saved in the Set, so after a reopen
Unfreeze (`src/app.rs:4771`) brings back clips and samplers with no sound. The files are still on
disk.

**Fix:** walk `t.frozen` (slots, arrangement, devices) in both functions, or reload audio in
`unfreeze_track`. Fix with #55.

### - [ ] 147. Inserting a track can move another track's routing onto the new track (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/model.rs:3836`: routing is stored as a name tag such as "3-Audio", and `add_track` (`:2495`)
renames the numbered tracks after the insert point, giving the new track the old number. A track
resampling "3-Audio" then records the new empty track. Return tags use the letter, so deleting
Return A breaks a "B-Delay" input.

**Fix:** store routing by track and return id, or rewrite every input and output tag when tracks
are renamed, inserted or deleted.

### - [ ] 148. Save as Default Set drops hosted plug-ins' settings (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/actions.rs:278` writes `serde_json::to_string(&self.song)` directly instead of `set_json_of`
(`src/app.rs:3687`), which first asks each running plug-in for its state. File > New then opens
those plug-ins at their initial patch.

**Fix:** use `self.set_json()` (or `write_set`), as `save_template` does.

### - [ ] 149. In the small demo Set, editing a duplicated clip jumps to its twin (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/model.rs:3564` (`demo_song`) puts the same clip in several places and never calls `fix()`, and
`replace_song` doesn't either, so the copies share one id until the first edit; then the selection
follows the id to the other copy and the next note edit changes it (as #69).

**Fix:** call `s.fix()` at the end of `demo_song`, and make clip ids unique in `replace_song`.

### - [x] 150. Dragging an MPE point crashes on a Set with points out of order (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `Expr::tidy` puts points in order, within 0..1 and finite; `set` uses `max`/`min`.

`src/model.rs:297` (`Expr::set`) calls `t.clamp(lo, hi)` with the neighbours' positions, which
panics when they are out of order, and loading only runs `Expr::tidy`, which fixes counts, not
order. A Set with such a lane opens fine and crashes on the first drag.

**Fix:** sort and clamp each lane's points in `tidy`, and use `t.max(lo).min(hi.max(lo))` in `set`.

### - [ ] 151. A small hostile MIDI file can hang Import MIDI File (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/editops.rs:552`: nothing limits the parts `midifile::parse` returns (every track chunk × 16
channels), and each becomes a track through `insert_track`, which renames every later track and
runs `Song::fix`: work that grows with the square of the count. 50,000 one-note tracks in 1 MB
freezes the window for good.

**Fix:** refuse files with more than a fixed number of parts (say 64), and say so.

### - [x] 152. Devices two racks deep in an older Set can crash the device panel (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `Song::fix` walks racks and kit returns at any depth, on every track including Main.

`src/model.rs:2431`: `Song::fix` fills in missing controls (`fill_params`, whose comment says a
short list crashed the panel) and runs `migrate_kit_pads` only on top-level devices and one chain
level down, not on racks inside racks or a drum kit's return chains, and never on the Main track.

**Fix:** walk `chains` and `kit_returns` recursively in both passes.

### - [ ] 153. Consolidated audio drifts out of time when the tempo changes (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/editops.rs:520` (`render_audio_range`) makes the new clip with `Clip::midi`, so warping is off,
though the clips it replaced usually followed the tempo; it also sizes the result by the fixed tempo
and ignores a tempo lane. Consolidate two warped loops, change 120 to 100 BPM: the consolidated clip
runs more than a bar ahead by bar 8. Consolidate Time to New Scene uses the same path.

**Fix:** set `warp = true` and `warp_bpm = s.tempo` on the new clip, and size it by the tempo lane.

### - [ ] 154. Consolidating MIDI clips drops their groove and envelopes (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/editops.rs:58` (`midi_range_clip`) copies only name, colour, time signature and notes, so swing
from the Groove Pool and clip envelopes disappear and the clip sounds different.

**Fix:** carry the groove (or commit it into the notes) and copy the envelopes, shifted.

### - [ ] 155. The Showcase's Info text gets the Fill's follow action backwards (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/demo.rs:86` says the Fill is followed by the next clip, but the code sets
`FollowAction::Previous` (`:292`).

**Fix:** change the text, or use `FollowAction::Next`.

### - [ ] 228. `Song::fix` still misses the device ids inside a frozen track's original (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/model.rs:2449`: `devices()` walks only the live tracks, never `t.frozen`, so the `next_uid` repair (the fix for #58) can still hand out an id a frozen original uses. In a hand-edited Set with a low `next_uid`, a new device takes such an id and Unfreeze brings back a second device with it, so automation and modulators hit the wrong one.

**Fix:** also walk `t.frozen` (its uid, devices and chains) when working out the highest id.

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

### - [x] 86. If the DirectX/Vulkan/Metal renderer can't start, AbleCraft never opens again (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. When DirectX/Vulkan/Metal can't start, the Graphics setting goes back to OpenGL and the error is printed, so the next start opens. An automatic restart in the same launch was not done (a change to restart the program was refused by this session's approvals).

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
- **Re-checked:** 2026-12-03 14:25 UTC, still present, and more High findings have no test: #26 and #27 (extreme packet values), #36 (network paths), #44 (Convolution rebuild), #54 (Main and return lanes in time edits) and #86 (renderer start failure) (second pass of part 7)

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

### - [ ] 180. The sound comparisons in tests miss NaN (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 7)

`src/golden.rs:134` (`difference`), the codec tests' `worst` (`src/codec_tests.rs:53`, `:73`) and the
two "sounds the same with threads" tests (`src/engine.rs:7769`, `:7834`) fold with `f32::max`,
which drops NaN, so an export or render that turns NaN still passes.

**Fix:** fail first if any value is not finite, or count NaN as an infinite difference.

### - [ ] 181. 68 device golden runs are just the input passed through (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/golden.rs:74`: effects get only audio, so every MIDI effect and modulator, plus rack and
`ext_fx`, only pass the input along; the moved runs of Beat Repeat, Expander/Gate, Surround Panner
and Spectrum equal the input too. A change that breaks Beat Repeat still passes. Separate from #89
(all-zero runs).

**Fix:** list the devices with no sound of their own and leave them out of the count; fail
recording when a sound device's run equals the input; give Beat Repeat and the gate settings that
make them act.

### - [ ] 182. The device golden test skips devices missing from the recording (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/golden.rs:151`: recording drops devices that weren't repeatable or gave NaN, and the check
only loops over the recorded ones, so Grain Stream and Grain Studio (`src/fx.rs:1467`–`:1468`) and
any device added later are never tested.

**Fix:** fail on devices present now but not recorded; keep the ones left out on purpose in a named
list.

### - [ ] 183. After a plug-in was loaded, a window error is lost and the exit code is 0 (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/main.rs:304`: `finish_without_teardown()` ends the process with code 0 before `run_native`'s
result is returned or logged, and buffered log lines can be lost.

**Fix:** log the error and flush the logger first, and use a non-zero code on error.

### - [ ] 184. The edit fuzz copies #56's bug and cannot see that kind of damage (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/stress.rs:217` removes a return's send with `truncate` (dropping the last, not the removed one)
and edits the model directly, not through the app's paths; `check()` only compares counts, so
`--stress` reports "No problems" with #54 and #56 in the code.

**Fix:** delete returns with the app's routine, and extend `check()` to unique device ids (racks
included), finite tempo and volumes, and Send lanes that point at a return that exists.

### - [ ] 185. Command-line options take the next option as their value (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/main.rs:127`: `--export`, `--docs`, `--mcp`, `--make-demo`, `--make-demo3` and the report files
of `--stress`, `--profile` and `--bench` take the next argument even when it is an option:
`ablecraft --export --demo3` writes the demo song to a file named "--demo3".

**Fix:** treat a next argument starting with `-` as no value, or exit 2 with the usage (with #92).

### - [ ] 186. `--stress` and `--profile` hide write errors and problems (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/main.rs:208`: they ignore a report that can't be written (`let _ = fs::write`), and `--stress`
exits 0 even when its fuzz found a problem.

**Fix:** report write errors as `--bench` does, and exit non-zero on a problem.

### - [ ] 187. With several Sets on the command line, only the last opens (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/main.rs:242`: each Set argument overwrites the one before, so opening two files from a file
manager opens one, without a word.

**Fix:** collect the paths and hand them all over, or open the first and warn about the rest.

### - [ ] 188. An unknown ABLECRAFT_GRAPHICS value quietly means OpenGL (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/main.rs:281`: anything but exactly `wgpu` (`WGPU`, `vulkan`, a typo) picks OpenGL, so the
setting seems to do nothing.

**Fix:** match without case, accept the documented names, and warn about unknown values.

### - [ ] 189. The benchmark report says "best of three" but runs five (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/bench.rs:217` writes "best of three" while the rounds run `0..5` (`:154`).

**Fix:** build the text from the round count.

### - [ ] 190. The codec tests leave their files in the temp folder (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/codec_tests.rs:8`: every test run leaves a new `ablecraft-codec-<pid>` folder of audio files.

**Fix:** remove the files and folder after reading them back, or use a self-cleaning temp folder.

### - [ ] 191. A test helper returns a constant that looks like a measurement (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/engine.rs:5839`: `quiet_after` in `play_test_no_note_hangs` returns `(peak, 0.0)`; the second
value is always 0.0 and every caller ignores it.

**Fix:** return only the peak.

### - [ ] 229. Any window error switches the Graphics setting back to OpenGL (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)

`src/main.rs:307` (the fix for #86) resets the setting on any `Err` from eframe, and also when wgpu was chosen by `ABLECRAFT_GRAPHICS` rather than the setting. An event-loop error unrelated to wgpu changes the person's DirectX choice without asking. The block also sits between the comment about releasing VST3 factories and the code it describes.

**Fix:** reset only for renderer start-up errors, and only when the setting chose wgpu; move the block above that comment.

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

### - [ ] 145. The `TUNE` table is written but never read (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 4)

`src/inst.rs:104`: `set_tuning_table` fills `TUNE` every time the Set changes, but `mtof` reads
`soundcraft_dsp::tune_cents`; and `mtof`'s doc comment sits above `fexp`. No audible fault, but
misleading.

**Fix:** remove `TUNE` and `set_tuning_table` (and its call at `src/engine.rs:2084`), and move the
comment to `mtof`.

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
