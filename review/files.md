# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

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

### - [x] 36. On Windows, a Set or SFZ can make AbleCraft send your sign-in to another computer (High)

- **Status:** Verified
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`
- **Re-checked:** 2026-12-03 14:25 UTC, still present; also in drum kits (`load_kit`, `src/library.rs:85`, any absolute pad path) and `.acpreset` samples (second pass of part 3)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Network and device paths a Set, kit, preset or SFZ names are never touched unless they are inside the file's own folder or a Places folder (`library::may_open`, used by `locate_sample`, `reload_audio`, kits, SFZ and `.acpreset`). A mapped network drive letter is not detected.
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). Completed by #219, #226 and #262.
- **Verified:** 2026-12-04 12:23 UTC, by the test `network_paths_from_files_are_refused`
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

### - [x] 38. A small SFZ can hang AbleCraft or use up its memory (Medium)

- **Status:** Verified
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. At most 256 defines; the file is refused once the text grows past four times its size plus 4 MB.
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). Completed by #218.
- **Verified:** 2026-12-04 12:23 UTC, by the test `a_hostile_sfz_is_bounded`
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
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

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
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/sf2.rs:50`: each of up to 512 regions writes its stretch of the sample pool as its own 32-bit
float WAV (twice the size of the 16-bit pool), and nothing limits the total. A 100 MB `.sf2` whose
512 regions each cover nearly the whole pool writes about 100 GB.

**Fix:** limit the bytes written per font (a small multiple of the pool) and stop with a note past
it; better, write each sample's whole stretch once and give zones offsets into it.

### - [ ] 43. Separate Stems on a long file can run out of memory (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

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
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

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
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/convert.rs:190` runs on the interface thread (`src/menus.rs:592`): Convert Melody detects
pitch on a 64 ms window every 10 ms, and Convert Drums copies the whole clip. A 10-minute clip
keeps the window frozen for minutes.

**Fix:** run the analysis on a worker thread with a progress note, or cap the length analysed.

### - [ ] 121. A SoundFont sample below 8 kHz plays too high and too fast (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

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

### - [x] 218. A single SFZ define can still use up all memory before the size check runs (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). The new length is worked out before replacing, and a define's value is limited to 4 KB.
- **Verified:** 2026-12-04 07:33 UTC, by the test `a_hostile_sfz_is_bounded`

`src/sfz.rs:151`: the size limit added for #38 is checked only after `clean.replace(k, v)` has built the whole new string. A 10 MB file with `#define $A` set to a 1 MB value and about 4.5 million `$A` uses makes one `replace` try to build about 4.5 TB, so AbleCraft runs out of memory and is killed before the check. #38's test does not cover a large define value.

**Fix:** before replacing, work out the new length (`clean.matches(k).count() * (v.len() - k.len())`, saturating) and refuse the file if it would pass the limit; also cap a define value's length.

### - [x] 219. On Windows, `\??\` paths still let a Set reach another computer (High)

- **Status:** Verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `\??\` (either slash) and every Windows prefix but a drive letter count as network or device paths.
- **Verified:** 2026-12-04 07:33 UTC, by the test `network_paths_from_files_are_refused`

`src/library.rs:149`: `is_network_path` (the fix for #36) only spots paths that start with two slashes, but Windows also accepts NT paths starting with `\??\`, which Rust passes on unchanged. A downloaded .als naming `\??\UNC\attacker.example\s\kick.wav` gets through `may_open`, and `is_file()` opens an SMB connection that sends the user's NTLM hash.

**Fix:** allow only paths whose first component is a plain drive letter (`Prefix::Disk`) or relative, or at least also treat `\??\` and `\\?\` (either slash) as network or device paths.

### - [x] 226. A Set whose samples are on another network share reopens silent, and saving keeps it that way (High)

- **Status:** Verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Paths on the same computer as the Set's folder (or a Places folder) are allowed; after opening, the person is told how many were refused, with the first path and what to do (`library::REFUSED`).
- **Verified:** 2026-12-04 07:33 UTC, by the test `network_paths_from_files_are_refused`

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
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/sfz.rs:204`: while `cur.len() < 1024`, up to 1,024 more are added at once, so a header with 1,023 settings followed by 1,024 more ends with 2,047.

**Fix:** `take(1024 - cur.len())`.

### - [ ] 232. Opening a Set decodes the same sample again for every clip that uses it (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/als.rs:405`: `Ctx::sample` calls `load_audio` for each clip and sampler with no cache by path; `library::rack_pads` (`src/library.rs:227`) and `Song::reload_audio` do the same. A Set with a 3-minute stereo 48 kHz loop (about 70 MB decoded) in 60 clips decodes it 60 times, about 4 GB plus 60 sets of peaks, and can run out of memory.

**Fix:** keep a `HashMap<PathBuf, Arc<AudioData>>` for the whole load and hand out clones of the `Arc`.

### - [ ] 236. Convert to New MIDI Track can put two instruments on one track (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/convert.rs:231`: `insert_track` has already applied the saved Default MIDI Track's devices, then `t.devices.push(dev)` adds the converter's instrument after them. With a default MIDI track holding an instrument and effects, Convert Drums gives that instrument and its effects followed by a Drum Synth, so two instruments play and the effects don't reach the new one.

**Fix:** replace any instrument on the new track, or put the converter's instrument first and remove the default's.

### - [ ] 237. Dragging a SoundFont or SFZ over an audio track reads the whole file on the UI thread (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/als.rs:361`: `preset_is_audio_effect` runs for every `BrowserItem::Kit`, which includes .sf2, .sfz and .ackit, not only .adg/.adv. It reads the full file (up to 512 MB unpacked) into a lossy string on the UI thread, so dragging a 400 MB .sf2 over an audio track freezes the window for seconds and briefly doubles memory.

**Fix:** return false at once unless the extension is adg or adv.

### - [ ] 238. A huge octave in an SFZ note name overflows (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/sfz.rs:64`: `note_value` parses the octave as an `i32`, so `(oct + 1) * 12` overflows: `lokey=c2000000000` panics a debug build while loading and gives an arbitrary key in release.

**Fix:** refuse octaves outside -1..=9 before the arithmetic, or use `checked_mul`/`checked_add`.

### - [ ] 239. Two SoundFont samples differing only in rate are written to the same file (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/sf2.rs:59`: the cache key is `(s, e, rate)` but the extracted file name leaves out the rate, so the second region overwrites the first's WAV. The zone sounds right after loading (the audio is in memory) but plays at the wrong pitch and speed once the Set is saved and reopened.

**Fix:** put the rate in the file name (`{s}-{e}-{rate}.wav`), or leave it out of the key.

### - [ ] 240. Automation point times from a Live Set are not limited (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (targeted review of `als.rs`)

`src/als.rs:97`: only `.max(0.0)` is applied, unlike every other song position (#123's fix), so `<FloatEvent Time="1e300" .../>` loads a lane ending at 1e300 beats; `clip_envelopes` is the same. Scaling or moving points then works near overflow.

**Fix:** `(t + shift).clamp(0.0, 1e6)`.

### - [ ] 241. A key written with a capital M for major is read as minor (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/library.rs:812`: the mode is lowercased before matching, so the `"M"` arm never matches and `Pad CM 90bpm.wav` is tagged C Minor.

**Fix:** test for `"M"` against the mode text before lowercasing.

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

`src/library.rs:931`: `REFUSED` gets one entry per refusing `may_open` call, so a sample used by 10 clips counts 10 (up to the cap of 64), and refusals from other threads in the same window (SFZ loads through `par::map`, browser previews) count for this Set too. Example: a Set with one refused network loop used in 12 clips reports "12 sample(s) on another computer weren't opened".

**Fix:** keep the entries unique (a set) and count only refusals made by this load, e.g. by returning them from `reload_audio`.

### - [x] 341. The count of samples on another computer stops at 64 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Past 64 the count says "64 or more".

`src/library.rs:506`: `REFUSED` holds at most 64 distinct paths and `src/app.rs:3715` shows `refused.len()` as the count. Example: a Set with 200 samples on a network share opens with "64 sample(s) on another computer weren't opened". This is the part of #326 that the fix missed.

**Fix:** keep a separate count of distinct refused paths and show the real total, or "64 or more".

### - [x] 347. Huge warp marker times in a Live Set can put NaN into the mix (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Warp markers past a million seconds or beats are left out on import; `sanitize` keeps warp markers finite, within reach and in order.
- **Verified:** 2026-12-04 15:43 UTC, by the test `early_notes_main_automation_and_warp_markers`

`src/als.rs:1128`: warp markers can carry any finite time, up to about 1e308: `fin` accepts them, `warp_pins` stores them, and `Song::sanitize` never checks `warp_markers`. The difference between two such markers overflows to infinity, so the stretch maths divides infinity by infinity. Example: `SecTime="-1e308" BeatTime="0"` and `SecTime="1e308" BeatTime="1e308"` give a slope of NaN, and the audio clip sends NaN into the mix.

**Fix:** drop markers outside ±MAX_BEATS beats and ±1e6 seconds in `read_clip`, and check `warp_markers` (finite, in order) in `Song::sanitize`.

### - [x] 348. Notes before a MIDI clip's beat 0 are lost when a Live Set is opened (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). `read_notes` keeps notes that the clip's shift brings to 0 or later.
- **Verified:** 2026-12-04 15:43 UTC, by the test `early_notes_main_automation_and_warp_markers`

`src/als.rs:1274`: `read_notes` drops every note with `start < 0`, but `read_clip` then moves the whole clip later by `shift`, which would have put those notes at 0 or later. Example: a clip with LoopStart=-4 and notes at -4..0 opens with `shift = 4`; the notes should play at 0..4 but are missing, so the clip's first bar is silent.

**Fix:** pass `shift` into `read_notes` and test `start + shift < 0`, or drop negative notes only after the shift.

### - [ ] 349. The Main track's automation is not imported from a Live Set (Medium)

- **Status:** Fixed in part, see #356
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). The Main track's mixer volume and pan and its devices' automation are imported.
- **Reopened:** 2026-12-04 18:59 UTC: the review of the fixes in `d4ce62c` found the fix incomplete, see #356

`src/als.rs:688`: for the Main track `parse_als_with` reads only the devices and never calls `read_automation`, so Main's volume and pan automation and its devices' automation are dropped, and the device lanes `apply_settings` sets up for Main devices are thrown away. Example: a Set with a Main volume fade-out, or a filter sweep on a Main-track device, opens without it, and nothing says it was dropped.

**Fix:** clear `notes.auto_map`, add Main's mixer volume and pan as is done for tracks, and set `mt.auto = read_automation(m, &notes.auto_map)`.

### - [ ] 356. Tempo automation from a Live Set is still dropped (Medium)

- **Status:** Open
- **Found:** 2026-12-04 18:59 UTC, commit `d4ce62c` (review of the fixes in commit `d4ce62c`)

`src/als.rs:691`: the new Main-track `auto_map` (#349) maps only the mixer's Volume and Pan, not the Tempo control's automation target, though AbleCraft has `AutoTarget::Tempo`. Example: a Live Set with a tempo ramp from 120 to 140 BPM opens at a fixed 120 BPM with no tempo lane, and nothing says so.

**Fix:** add `auto_id(mixer, "Tempo")` with a conversion from Live's BPM values to `tempo_to_norm`.

### - [ ] 371. Samples from a rack preset without usable drum branches land on MIDI notes 0, 1, 2… (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:55 UTC, commit `db0b913` (targeted review of the file loaders: `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `midifile`, `convert`, `stems`)

`src/library.rs:293`: kits now have a pad for every note (`KIT_PADS = 128`, `KIT_BASE_NOTE = 0`), but `rack_pads` still fills "the first pads" from index 0, for an .adg/.adv with no drum branches or with missing or duplicate branch notes. An Instrument Rack preset with 4 samples puts them on notes 0–3, below the visible pads (from C1) and out of reach of most keyboards, so the kit seems silent. The doc comments of `load_kit` and `load_rack_preset` still say "16 pads".

**Fix:** fill empty pads from `KIT_FIRST_SHOWN` (36) upward, and update the comments.

### - [ ] 372. A Multi Sampler zone in a Set or preset can play at infinite gain (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:55 UTC, commit `db0b913` (targeted review of the file loaders: `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `midifile`, `convert`, `stems`)

`src/multisamp.rs:179`: zone `gain_db` and `tune` from the JSON file reach `set_param` unchecked: `Song::sanitize`/`fix` never look at zones, and `src/engine.rs:4101` sends `z.gain_db`/`z.tune` as they are. serde_json reads `"gain_db": 1e300` into an f32 as inf, and `db_to_gain(inf)` is inf, so playing that zone sends inf into the track and NaN to the main output. #35 and #115 fixed this only for Live Sets.

**Fix:** in `sanitize` (or `set_param`), keep zone gain to −70…+24 dB, tune to ±100 cents and pan to −1…1, and drop values that are not finite.

### - [ ] 373. Loading a SoundFont decodes the same sample again for every region that uses it (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:55 UTC, commit `db0b913` (targeted review of the file loaders: `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `midifile`, `convert`, `stems`)

`src/sf2.rs:68`: the `written` cache stops a WAV being written twice, but `load_audio(&file)` runs for every region and gives each zone its own `Arc`; the same kind of problem as #232. A General MIDI piano with 352 regions over 30 samples decodes about 352 times and holds about 12 times the memory it needs, with the window frozen while it loads.

**Fix:** cache the `Arc<AudioData>` next to the path in `written`, as `sfz::load` does with `cache`.

### - [ ] 374. A `//` comment containing `/*` swallows the rest of an SFZ file (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:55 UTC, commit `db0b913` (targeted review of the file loaders: `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `midifile`, `convert`, `stems`)

`src/sfz.rs:115`: the block-comment search runs before the `//` cut, so `<region> sample=a.wav // was /* b.wav` sets `in_block = true` and every following line is skipped until some `*/`; the instrument loads with only its first regions, without a word. Only one `/* */` per line is handled, too.

**Fix:** cut at `//` first unless it lies inside an open block comment, and handle block comments in a loop over the line.

### - [ ] 375. SFZ loop points and sample offsets are ignored (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:55 UTC, commit `db0b913` (targeted review of the file loaders: `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `midifile`, `convert`, `stems`)

`src/sfz.rs:185`: `parse` reads only `loop_mode`, and `load` builds every zone with `start: 0, end: 0, loop_start: 0`, though the Multi Sampler supports all three. A sustained-strings SFZ with `loop_mode=loop_continuous loop_start=48000 loop_end=96000` replays the bow attack every 2+ seconds instead of the steady loop.

**Fix:** read `offset`, `end`, `loop_start` and `loop_end` (frames) into `Region` and pass them to the zone's `start`, `end` and `loop_start`.

### - [ ] 377. An SFZ root key pushed outside 0–127 by `transpose` plays at the wrong pitch (Low)

- **Status:** Open
- **Found:** 2026-12-05 12:55 UTC, commit `db0b913` (targeted review of the file loaders: `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `midifile`, `convert`, `stems`)

`src/sfz.rs:282`: `pitch_keycenter - transpose` is clamped to 0–127 as a u8 and the leftover semitones are dropped. `pitch_keycenter=10 transpose=24` should sound two octaves up; the root becomes 0 instead of −14, so every key plays 14 semitones low.

**Fix:** put the out-of-range remainder into `tune` (cents), or keep the root as a float, which `z_root` already accepts.

### - [ ] 378. Presets, kits, grooves and tunings that are not gzip-compressed are read with no size limit (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:55 UTC, commit `db0b913` (targeted review of the file loaders: `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `midifile`, `convert`, `stems`)

`src/library.rs:130`: #3's 512 MB limit covers only gzip `.als`/`.adg`/`.adv`; plain XML takes the `else` branch, which reads everything and copies it again in `from_utf8_lossy`. `load_kit` (:79), `load_device_preset` (:443), `load_groove` (:555) and the Scala loaders (:691, :696) also `read_to_string` any size. A multi-GB `.adg` or `.ackit` (or renamed junk) in a downloaded pack can exhaust memory when opened.

**Fix:** check the file's size first, or read through `take(LIMIT + 1)`, and refuse larger files, as the gzip path does.

### - [ ] 379. Export MIDI Clip ignores the clip's start marker and loop (Low)

- **Status:** Open
- **Found:** 2026-12-05 12:55 UTC, commit `db0b913` (targeted review of the file loaders: `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `midifile`, `convert`, `stems`)

`src/midifile.rs:74`: `write` goes through `clip.notes` with no offset or range. A clip with start marker 4.0 and notes from 0 to 8 exports a file that starts with a bar of notes the clip skips, a bar late against what you hear.

**Fix:** export only the notes in the played region (start marker to end, or the loop), shifted so the region starts at tick 0.

### - [ ] 400. Freezing a track again overwrites the render that undo steps and duplicates still point to (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)

`src/app.rs:4364`: Freeze Track and Bounce Track in Place write to a fixed name made from the track's name and uid (`{name} Freeze {uid}.wav`, and `... Slot {n}.wav` at line 4381), so each new freeze overwrites the file older undo steps and Duplicate Track copies use. Freeze, Unfreeze, change the synth, Freeze again, Undo twice: it sounds right from memory, but after Save and reopen the clip loads the second render and the first is lost.

**Fix:** give each render a unique file name (a timestamp, as `bounce_clip` does at line 4423), or never overwrite a file a clip may still use.

### - [ ] 408. Opening a huge `.ablecraft` file can use up all memory (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)

`src/app.rs:6485`: `load_set` reads the whole file with `std::fs::read_to_string` and parses it with no size limit, while presets have a 512 MB limit (`src/library.rs:122`). A multi-GB file named .ablecraft, opened or dropped on the window, is read into a String and then into serde values.

**Fix:** check the file's size first, or read through `take(limit)`, and refuse anything past a sane limit with a clear message.

### - [ ] 437. A Set file can give a note a pitch above 127, which can crash the audio thread (High)

- **Status:** Open
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)

`src/app.rs:6493`: `load_set`/`Song::sanitize` check a note's start and length but not its `pitch: u8`. The Random MIDI effect then reads `st.map[e.pitch as usize]` from a 128-entry table (`src/engine.rs:1577`), a likely panic on the audio thread; MIDI out sends `pitch & 0x7F`, a different note (`src/midi_out.rs:70`); and the MPE tab's `hi - lo + 1` (`src/mpe.rs:27`–28) underflows, a panic in debug builds. A hand-edited or damaged .ablecraft with `"pitch": 200` is enough.

**Fix:** in `sanitize`, clamp `n.pitch` to 0..=127 (or drop such notes).
