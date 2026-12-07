# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

### - [ ] 39. A Set with many missing samples can freeze AbleCraft while it opens (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:23 UTC, commit `98281ca`

`src/library.rs:167` (`locate_sample`): for each sample not found where the file says, it walks the
Set's folder and every Places folder four levels deep (up to 20,000 entries each), with nothing
cached between samples. 5,000 missing samples and a 100,000-file library is about 500 million
directory entries. `rack_pads` also calls `Prefs::load()` every time it runs (`:191`).

**Fix:** walk the folders once per load into a lowercase name → path map and look each sample up in
it, with an overall limit on entries or time; load the preferences once.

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

### - [ ] 118. Convert to MIDI puts notes at the wrong times on looped or warped clips (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/convert.rs:185`: `per_frame = (b1-b0)/(f1-f0)` assumes beats map to audio frames in a straight
line, but `frame_at` stops at the end of the audio and warping is not linear. A 1-bar loop
stretched to 8 bars puts every hit 8 times later than in the audio.

**Fix:** map each frame back to beats through the clip's warp mapping; for looped clips convert
one pass and repeat it, or refuse them.

### - [x] 121. A SoundFont sample below 8 kHz plays too high and too fast (Low)

- **Status:** Fixed in part, see #479
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)
- **Fixed:** 2026-12-06 20:55 UTC, on top of commit `d1496dd`. A SoundFont stretch is written at its own sample rate (only 0 is refused), so a sample below 8 kHz plays at its pitch and speed.
- **Note:** 2026-12-07 01:31 UTC. The SoundFont writer keeps the stretch's own rate, but `load_audio` reads any file below 8 kHz back as 8 kHz, so the sample still plays too high: see #479.

`src/sf2.rs:60`: `sample_rate: r.sample_rate.max(8000)` labels the original frames with a higher
rate, so a 4 kHz sample plays an octave high at double speed.

**Fix:** write the real rate (refuse only 0), or resample when raising it.

### - [ ] 232. Opening a Set decodes the same sample again for every clip that uses it (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/als.rs:405`: `Ctx::sample` calls `load_audio` for each clip and sampler with no cache by path; `library::rack_pads` (`src/library.rs:227`) and `Song::reload_audio` do the same. A Set with a 3-minute stereo 48 kHz loop (about 70 MB decoded) in 60 clips decodes it 60 times, about 4 GB plus 60 sets of peaks, and can run out of memory.

**Fix:** keep a `HashMap<PathBuf, Arc<AudioData>>` for the whole load and hand out clones of the `Arc`.

### - [ ] 237. Dragging a SoundFont or SFZ over an audio track reads the whole file on the UI thread (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/als.rs:361`: `preset_is_audio_effect` runs for every `BrowserItem::Kit`, which includes .sf2, .sfz and .ackit, not only .adg/.adv. It reads the full file (up to 512 MB unpacked) into a lossy string on the UI thread, so dragging a 400 MB .sf2 over an audio track freezes the window for seconds and briefly doubles memory.

**Fix:** return false at once unless the extension is adg or adv.

### - [x] 262. Locate Missing Samples still reaches network computers a Set names (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Locate Missing Samples looks in the sample's own folder only when it is on this computer.

`src/model.rs:2589`: `relink_missing` passes the sample's own parent folder as `dir` to `locate_sample`, which trusts `dir`, so `may_open` accepts a UNC path and the name search walks that share four folders deep. A Set naming `\\attacker\share\kick.wav` is refused on open, but File > Locate Missing Samples then opens the share and Windows sends the person's NTLM sign-in. Gets round the fix for #36 (see also #219).

**Fix:** pass the Set's own folder (or nothing) as `dir`, and skip any path where `library::is_network_path` is true unless it is inside one of the Places.

### - [x] 326. The count of samples on another computer can be wrong (Low)

- **Status:** Fixed in part
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). Each refused path is listed once.
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Completed by #341.
- **Reopened:** 2026-12-04 12:39 UTC: the review of the fixes in `56a9cb3` found the fix incomplete, see #341
- **Note:** 2026-12-07 01:31 UTC. Each refused path is now counted once (`samples_on_another_computer_are_counted_right`, fails without it), but refusals from other threads in the same moment (SFZ loads, browser previews) still land in the same list.

`src/library.rs:931`: `REFUSED` gets one entry per refusing `may_open` call, so a sample used by 10 clips counts 10 (up to the cap of 64), and refusals from other threads in the same window (SFZ loads through `par::map`, browser previews) count for this Set too. Example: a Set with one refused network loop used in 12 clips reports "12 sample(s) on another computer weren't opened".

**Fix:** keep the entries unique (a set) and count only refusals made by this load, e.g. by returning them from `reload_audio`.

### - [ ] 373. Loading a SoundFont decodes the same sample again for every region that uses it (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:55 UTC, commit `db0b913` (targeted review of the file loaders: `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `midifile`, `convert`, `stems`)

`src/sf2.rs:68`: the `written` cache stops a WAV being written twice, but `load_audio(&file)` runs for every region and gives each zone its own `Arc`; the same kind of problem as #232. A General MIDI piano with 352 regions over 30 samples decodes about 352 times and holds about 12 times the memory it needs, with the window frozen while it loads.

**Fix:** cache the `Arc<AudioData>` next to the path in `written`, as `sfz::load` does with `cache`.

### - [ ] 475. Every Freeze and Bounce writes new render files that are never deleted (Low)

- **Status:** Open
- **Found:** 2026-12-06 01:08 UTC, commit `2ad3cf7` (second, high-effort pass over the fix rounds 90-100 in `engine.rs`, `model.rs`, `app.rs`, `netsync.rs`)

`src/app.rs:4446`: since #400 each render gets a time-stamped file of its own, and nothing removes the old ones; freezing and unfreezing a long track with many clips again and again fills the Set's Samples folder with gigabytes of unused renders.

**Fix:** delete renders that no track or undo step refers to (on save, or when the undo history drops them).

### - [ ] 479. Every sample file below 8 kHz is still read as 8 kHz, so it plays too high and too fast (#121 again) (Low)

- **Status:** Open
- **Found:** 2026-12-07 01:31 UTC, commit `d1496dd` (verifying the fixes, on the uncommitted tree)

`src/model.rs:453`: `load_audio` labels any decoded file with `sr.max(8000)`. The fix for #121 now writes a SoundFont's low-rate stretch at its own rate, but reading it back raises a 4 kHz WAV to 8 kHz, so it still plays an octave high at double speed; the same happens to any WAV, AIFF or FLAC below 8 kHz dropped in from the browser. Found by `two_rates_of_one_stretch_are_two_files`'s first version: a 4,000 Hz SoundFont sample came back at 8,000 Hz.

**Fix:** keep the file's own rate (refuse only 0, or floor at 1 Hz), as the SoundFont writer now does; then add a 4 kHz case to `sf2::tests`.
