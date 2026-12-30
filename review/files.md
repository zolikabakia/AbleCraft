# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(53).md`](../ISSUES(53).md).

### - [x] 1090. Save Preset on a Multi Sampler, drum kit, rack or hosted plug-in says it saved, but the file lacks what makes the sound (High)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), partial:** The test fails with the fix out, and a whole device does come back. Two cases still go wrong, both shown with temporary tests. (1) src/library.rs:535 clears the sidechain and modulator targets of the top device only: a compressor in a rack's chain kept sidechain Some(7) and an LFO kept its target (7, 0), which in another Set is an unrelated track or device with that id. Fix: clear them at every depth, keeping only targets inside the saved device. (2) src/library.rs:538 writes the plug-in state as one indented number per byte: 8 MB of state made an 84 MB file, saved with success but refused on loading (more than 64 MB, PRESET_LIMIT). Fix: write the state compactly (base64) or refuse at saving when the file is over the limit.
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. A preset file now holds the whole device (zones, pads, chains, macros, plug-in state), and loading brings it back under new ids. Presets saved before still load as they did. 2026-12-30 16:56 UTC: A preset leaves behind the sidechains, and the modulator targets outside the saved device, at every depth (`Device::leave_set`); plug-in patches are written in base64 (`PresetFile::states`; presets with them as numbers still load); a file over the limit is refused as it is saved.
- **To verify:** `library::tests::a_preset_holds_the_whole_device`, `library::tests::a_preset_names_nothing_of_its_set`, `library::tests::a_preset_holds_a_plug_ins_big_patch`

`src/library.rs:514`: `save_device_preset` writes only the control values and one sample path; zones, pads, chains, macro maps and plug-in state are left out without a word. Example: The person loads an SFZ piano, adjusts it, clicks the title bar's Save Preset and sees 'Saved preset "Piano"'. Loading that preset later gives a Multi Sampler with no zones, which is silent. A saved rack comes back with no chains.

Also found by the review of part 6a (`src/detail.rs:627`): Save Preset on a rack, drum kit, Multi Sampler, Cycle Blend or mapped modulator reports success but leaves out most of the device. `save_device_preset` (src/library.rs:510) writes only the control values and one sample path, not the chains, macro mappings, pads, zones or modulator targets, and `device_from_item` can only load what is there. Fix: save the whole device in the preset, or refuse such devices and say so. Example: Build an instrument rack with three chains and macros, click Save Preset, then delete it. Loading the preset gives an empty, silent rack with only the macro positions.

**Fix:** Store the whole device in the preset (and restore it when loading), or refuse for these devices with a message.

### - [ ] 1208. Extract Groove misses a hit exactly at the start of the clip (Low)

- **Status:** Open
- **Found:** 2026-12-30 16:37 UTC, commit `6a67209f` (Validation of cycle 14)

`src/library.rs:723`: Extract Groove misses a hit that begins exactly where the clip starts: `notes_from_audio` compares from the second peak on, so step 0 gets no timing or loudness. Older than #1099's fix. Example: Shown with a temporary test: a 120 BPM loop with hits on beats 0, 1, 2 and 3 gives hits at 0.99, 1.99 and 3.00 only; from beat 1 on, the hit on beat 1 is missing.

**Fix:** Compare the first peak with silence (or with the peaks before `first`).
