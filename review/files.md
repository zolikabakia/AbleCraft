# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(188).md`](../ISSUES(188).md).

### - [x] 1356. On Windows, opening a Set from Explorer while the program runs may leave its window behind the others (Low)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), unproven:** By reading, the launch lets the process serving the pipe come to the front before it hands the Set over, and `single::tests::the_running_copy_may_come_to_the_front` fails without that call. It shows only that the right is asked for, for the right process: whether the window really comes forward needs the try-out (Explorer over a running AbleCraft, double-click a Set).
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. The launch that hands a Set over first lets the process serving the pipe come to the front; not when it only asks, nor for another user's
- **To verify:** `single::tests::the_running_copy_may_come_to_the_front` (that it is asked for, for the right process); whether the window comes forward: `docs/TRY-OUTS.md`

`src/single.rs:465`: The second launch hands the path over without giving the running copy the right to come to the front; `AllowSetForegroundWindow` is called nowhere in `src` or craft-libs. Example: The program is open behind Explorer and the user double-clicks a Set. The Set loads, but Windows refuses the background process's focus request, so only the taskbar button flashes and it looks as if nothing happened.

**Fix:** Call it with the pipe server's process id before handing over (check by trying it).

### - [ ] 1530. The clip envelopes of an unwarped audio clip may run at the wrong speed (Medium)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/als.rs:1536`: `read_clip` turns every other time of an unwarped clip from seconds into beats with `to_beats`, and so does `fades`. `clip_envelopes` gets only `shift` and takes the event times as beats. Example: If Live stores these times in seconds like the clip's other times: an unwarped clip in a 120 BPM Set has a volume fade from 0 s to 4 s. It imports as a fade over 4 beats (2 s), so the clip goes quiet twice as early as in Live.

**Fix:** Check a real Set with an unwarped clip that has a drawn envelope; if its times are in seconds, multiply them by `unwarped_beats(cn, tempo)` before adding `shift`.

**Left as it is (2026-12-31):** nothing here can settle it. A real Live Set with one unwarped audio clip and an envelope drawn on it from 0 to 4 seconds would: `Time` values up to 4 are seconds (then multiply by `unwarped_beats` before adding `shift`), up to 8 at 120 BPM are beats. Asked for in docs/TRY-OUTS.md.

### - [ ] 1531. Samples in older Live files may be looked for in the wrong place, with a false 'network path' refusal on Windows (Low)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/library.rs:243`: For the old `RelativePathElement` form, `sample_paths` joins the `Dir` values with '/'. An empty `Dir`, which I believe is how older files write 'one folder up', then gives a path starting with '/' or '//'. Example: An old Set refers to a sample by two empty `Dir` elements, then 'Samples', then 'Kick.wav'. The relative path becomes '//Samples/Kick.wav', which `dir.join` takes as a whole path and `is_network_path` calls a network share. The file two folders up is never tried, and the person is told a network path was refused.

**Fix:** Turn an empty `Dir` into '..', after checking an old .als or .adg file.

**Left as it is (2026-12-31):** nothing here can settle it. A Set or preset saved by Live 9 or 10 whose sample lies outside its own folder would: its `RelativePathElement` lines show whether an empty `Dir` means one folder up. Asked for in docs/TRY-OUTS.md.

### - [ ] 1747. --export still refuses a Set because of samples or plug-ins on a track that Solo on another track silences (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)

`src/missing.rs:113`: Example: Tried with the release build: the first track soloed, a missing sample on another one. --export --loop ends with 1, 'sample not found', though the file made with --skip-missing is byte for byte the one made without that clip.

**Fix:** In silent_tracks, also take tracks that solo turns off (solo_heard), unless they are a sidechain or input source or have sends that are heard.

### - [ ] 1769. A Sampler with several samples from a Live Set plays transposed twice as far as in Live (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/als.rs:1225`: `apply_settings` already puts Pitch/TransposeKey on the Multi Sampler's own `transpose` control (PARAM_MAP line 331; `MS_PARAMS` has that id), and then the "multi_sampler" arm adds the whole of `device_pitch(dn)`, TransposeKey included, to every zone's `tune`. Example: A MultiSampler with two MultiSampleParts and TransposeKey -12: the device gets transpose = -12 and each zone tune of about -1200 cents. `MultiSampler::start` adds both, so every note sounds two octaves down instead of one. The existing test checks only the zones' tune (-1185), so it passes.

**Fix:** Add only TransposeFine to the zones (the Multi Sampler has no fine_tune) and leave TransposeKey to the device control, which its automation and macros also move. Make `a_simpler_keeps_its_crop_loop_and_pitch` check the device's `transpose` as well as the zones' tune.

### - [ ] 1770. Drum Rack pads from a Live Set lose the volume, pan and envelope set in each pad's Simpler, and nothing says so (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/als.rs:1191`: The pad loop skips OriginalSimpler, MultiSampler, DrumCell and DrumSampler after noting only slices, extra samples and crops. `PadMix` takes its level only from the chain's mixer (`branch_mix`). Example: A kit whose kick Simpler is at 0 dB and whose hat Simpler is at -18 dB, both chain faders at 0 dB: both pads come in at 0 dB, so the hat is 18 dB too loud. A hat shortened with Simpler's decay rings for its whole sample. The opening message mentions neither.

**Fix:** Add the Simpler's VolumeAndPan/Volume and the part's own Volume (as `sampler_part` does) to the pad's `vol`, likewise pan, and name the envelope and filter in `dropped` when they aren't at rest.

### - [ ] 1771. Follow actions in a Live Set are dropped without a word, so Session clips that chained into each other just loop (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/als.rs:1574`: `read_clip` reads the launch mode, legato and quantization but never the clip's FollowAction, although `Clip` has `follow_action` and `follow_after`. Its velocity amount (`launch_velocity`) and groove are not read either. docs/10-files.md says what can't come in is listed after opening. Example: A Set with an intro clip set to Next after 4 bars: opened in AbleCraft and launched, the intro repeats for ever. The status line says nothing about follow actions.

**Fix:** Map the follow actions AbleCraft has, and add a note for the rest and for grooves.

### - [ ] 1772. Crossfader assignments in a Live Set are lost silently, so a track assigned to A or B is heard wherever the crossfader stands (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/als.rs:844`: The mixer reading takes volume, pan, sends and Speaker only, although `Track::xfade` and `Song::xfader` exist. Example: A Set with deck A and deck B tracks and the crossfader fully on A: in Live only A is heard. In AbleCraft both decks play together at full level.

**Fix:** Read the mixer's CrossFadeState and the main track's CrossFade value, after checking the element names and their order in a real Set. Otherwise say in the notes that they were left out.

### - [ ] 1773. A Live Drum Rack's return chains (a shared reverb or delay inside the rack) and the pads' sends to them vanish, with no note (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/als.rs:1154`: Only `own_drum_branches` is read, and the rack's return branches are never looked at. AbleCraft's Drum Kit has both `kit_returns` and `PadMix::sends`. Example: A Drum Rack with an internal reverb return fed by the snare pad: the kit opens completely dry and the opening message does not mention the reverb.

**Fix:** Read the rack's return branches into `kit_returns` and each pad's sends into `PadMix::sends` (AbleCraft has two), and name any past the second in the notes.

### - [ ] 1774. Tuning on a pad that uses Live 12's Drum Sampler (the DrumCell element) is ignored, so the pad plays at the sample's own pitch (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/als.rs:1311`: `pad_pitch` looks only for OriginalSimpler or MultiSampler and returns 0 for anything else, while the pad loop at line 1191 accepts DrumCell and DrumSampler as sample players and skips them without a note. Example: A Live 12 kit with a tom tuned down 7 semitones in Drum Sampler: in AbleCraft the tom sounds 7 semitones too high, and nothing is reported.

**Fix:** Read the DrumCell's transpose and detune (check the names in a real Live 12 Set), and say what of its start, length, envelope and effect is left out.

### - [ ] 1775. Automation that can't be carried over from a Live Set disappears without being listed (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/als.rs:109`: `envelope_lanes` does `continue` for any envelope whose target isn't in the map: track on/off, a device's on/off, any unmapped control. Line 125 also sets `curve: 0.0` for every point, so curved segments become straight lines. Example: A Set that automates a track's activator to silence it for 16 bars: in AbleCraft the track plays through the break. The 'Opened ...' line does not mention any lost automation.

**Fix:** Count the envelopes with more than one event whose target isn't known and add a note, and map Live's curve points onto `AutoPoint::curve` or say they were straightened.

### - [ ] 1776. A Drum Kit's macro mappings are lost by Save Kit and Load Kit, and loading another kit leaves the old kit's mappings moving the new pads (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/library.rs:81`: `Kit::put_in` takes only `pad_mix`, `chains` and `kit_returns` from the file and never touches `macro_maps`, which the pad panel's "Map to Macro" menu makes and the engine applies to pads by number; `save_kit` (line 544) doesn't count them in `more` either. Example: A kit with Macro 1 mapped to the snare pad's volume is saved and loaded into a fresh Drum Kit: the macro does nothing. Loaded over a kit whose Macro 1 moves the first pad's tuning, the new kick is retuned by the old mapping.

**Fix:** Clear `macro_maps` in `put_in`, take those of the file's device with its macros' values, and count them in `more`.

### - [ ] 1777. Locate Missing Samples can keep saying a sample is missing just after the person has copied it into the folder (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/library.rs:344`: `locate_sample` searches by name through `name_index`, which keeps each folder's listing for 30 seconds. `Song::relink_missing` uses the same kept listing for a search the person started by hand. Example: The person runs Locate Missing Samples on D:\Samples and is told 1 is still missing. They copy Kick.wav into D:\Samples\New and run it again 10 seconds later: the old listing is used and it still says 1 missing, although the file is there.

**Fix:** Drop the kept listings when `relink_from` runs, and keep them only within one load or one search.

### - [ ] 1778. A big sample folder added to Places is listed only in part, and nothing says so (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/library.rs:1269`: `scan_dir` stops after about 4,000 items, and `places::entries` drops the library's `truncated` flag when a single folder passes 20,000 entries. Example: A Places folder holds 30,000 samples in folders from A to Z: the listing ends after the first 4,000 or so, so the folders late in the alphabet are missing from the browser's lists built on `scan_dir`, with no sign that files were left out.

**Fix:** Have both report that they stopped, show a line such as "only the first 4,000 files are listed" in the browser, and raise the limit if the scan can run in the background.

### - [ ] 1779. SFZ instruments that put a #define or #include on a line with something else load with parts missing (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/sfz.rs:174`: `Defines::take` reads only the first `#define` at the start of a line and `parse` then drops the rest of that line. `with_includes` (line 538) sees `#include` only at the start of a line, so one after a header is never read and is not named in `skipped`. Example: `#define $LO 36 #define $HI 47` on one line: $HI is never defined, `hikey=$HI` doesn't parse, and the region spreads up to key 127. `<group> key=36 #include "kick.sfz"`: the file is never read, its regions are missing and nothing is said.

**Fix:** Look for both directives anywhere in the comment-free line, take just the directive out and keep the rest.

### - [ ] 1780. SFZ instruments that balance their layers with `amplitude`, `group_volume`, `master_volume` or `global_volume` play with the wrong levels (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/sfz.rs:334`: Only `volume` is read into `Region::volume`, and the others are ignored without a note. Example: A drum instrument with `<group> amplitude=25` on its room microphones: those zones come in at 0 dB instead of -12 dB, so the room drowns the close microphones.

**Fix:** Add the group, master and global volumes in dB and 20*log10(amplitude/100) to the region's volume before clamping, treating amplitude 0 as silent.

### - [ ] 1781. SoundFont zones that are meant to keep one pitch over several keys, or to cut each other off, load without either and without a note. craft-sf2 ignores scaleTuning and exclusiveClass, so its regions don't carry them; `load_up_to` can't tell, and this comment lists only the filter, LFOs and modulation envelope as left out (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/sf2.rs:8`: Example: A drum SoundFont has a sound effect over keys 60-72 with scaleTuning 0, and open and closed hats in one exclusive class: the effect rises by a semitone per key, and a closed hat doesn't stop the open one. The loading message mentions neither.

**Fix:** Have craft-sf2 hand over both values, then use them in the zones or name them in the load's notes.

### - [ ] 1782. --export can refuse a Set over a sample or plug-in that isn't heard because another rack chain or drum pad is soloed (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/missing.rs:89`: `in_mix` leaves out muted chains and pads only, while the engine also silences every chain that isn't soloed when one is (`silent(any_solo)`), and pads likewise. This is the rack and pad counterpart of #1747, whose fix covers only tracks. Example: An instrument rack with chain A soloed and chain B holding a plug-in that isn't installed: --export reports the plug-in as missing and fails, although the exported file would sound the same without it.

**Fix:** When any chain or pad in a device is soloed, also drop those that aren't.

### - [ ] 1783. If accepting a hand-over connection keeps failing, AbleCraft uses a whole processor core until it is closed (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/single.rs:679`: `listener.incoming()` never ends, and `.flatten()` throws each error away and asks again at once, with no pause and nothing logged. Example: On Linux or macOS the process reaches its open-file limit (a big Set with many plug-ins) while a launch is waiting: accept returns EMFILE at once, every time, and the ablecraft-single thread spins at 100 % while audio is playing.

**Fix:** Loop over the results, log the first error and sleep for a moment (say 100 ms) after each failed accept.

### - [ ] 1784. Opening a Live Set can overstate how many samples are missing (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/als.rs:33`: `missing_samples` gets an entry for every clip, zone or pad that uses a missing file, and `parse_als_with` dedups only `skipped_devices`. `load_preset_device` dedups neither list, so a preset can also name the same device several times. Example: One missing loop.wav used by 40 clips gives '40 sample(s) not found (first: loop.wav)', although one file is missing.

**Fix:** Keep each missing path once, and sort and dedup both lists in both functions.

### - [ ] 1807. The tempo in a sample's file name is missed when a dot comes right before the number (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/model.rs:2532`: `bpm_before` collects digits and dots together, so 'Loop.128bpm' reads as '.128', which parses as 0.128 and is rejected as out of range. Example: Drop 'Drum.Loop.128bpm.wav' into a Set at 120 BPM. `bpm_from_name` returns None, so the clip is warped as if it were 120 BPM and gets the wrong length and plays out of time. 'Kit 01.128bpm' fails the same way (1.128). Warped Multi Sampler zones use the same function.

**Fix:** Trim leading dots, and if the whole run is not a valid tempo, try the part after its last dot. Keep '120.5bpm' working.
