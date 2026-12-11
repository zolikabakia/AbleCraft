# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

The engine calls a device's `set_param` on the audio thread for automation and modulators, so
anything `set_param` does counts as audio-thread work.

### - [x] 45. Grain Studio allocates hundreds of strings on the audio thread every block (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)
- **Fixed:** 2026-12-08 00:13 UTC, on top of commit `394002a`. Grain Studio works out each control's modulation-amount places once (`Granular::mods`) and reads them by index: no `format!` per source per value.

`src/grain.rs:643`: `studio_value` calls `self.g(&mod_id(t, s))`, and `mod_id` is a `format!`, once
for each of 8 sources; `settle()` calls `studio_value` about 13 times per sounding voice per
sub-block. 16 held voices make about 1,700 allocations every 64 frames.

**Fix:** work out the 88 modulation-amount indices once in `of()` (a `[[usize; 8]; 11]` table) and
read `self.p.g(idx)` directly.

### - [x] 49. Loading a sample into Cycle Blend stalls the audio (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)
- **Fixed:** 2026-12-08 14:07 UTC, on top of commit `394002a`. A Cycle Blend sample's analysis is made on the screen's side before the Set goes to the engine (`cycleblend::warm_analyses` in `sync_song_counted`) and kept while the sample lives (`analysis_of`); `set_sample`, under the lock, only finds it.

`src/cycleblend.rs:369`: `set_sample` runs the whole analysis (a mono copy, pitch tracking over up
to 8 s, up to 20,000 cycle extractions), and `sync_with` calls it while holding the engine lock,
which the audio thread needs. Dropping an 8 s sample onto a zone during playback makes the audio
wait tens to hundreds of milliseconds.

**Fix:** analyse in `prepare_devices` or on the interface side, and hand `set_sample` a ready
`Arc<Analysis>`.

### - [x] 140. Grain Stream and Studio can allocate on the audio thread while a key is held (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)
- **Fixed:** 2026-12-08 00:13 UTC, on top of commit `394002a`. The unused `latched` list is gone; `nexpr` is made with room for the 128 a block may give (Grain Stream/Studio and the Duo Synth).

`src/grain.rs:565`: with Hold on, every note is pushed onto `latched`, which is cleared only when no
voice is held and is never read. `nexpr` here and in the Duo Synth (`src/inst/duo.rs:145`) is made
with room for 16 but filled to 128, so busy MPE blocks reallocate it.

**Fix:** remove `latched` (or bound it); make `nexpr` with room for 128.

### - [x] 253. The spectral effects move their whole input window every sample (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)
- **Fixed:** 2026-12-08 00:13 UTC, on top of commit `394002a`. The spectral effects keep their input window as a ring and unroll it only when a frame is due; the golden sounds are unchanged.

`src/fx4.rs:1049`: `Stft::tick` runs `self.inp.copy_within(1.., 0)` on 1,024 samples per sample, about 49 million floats a second per channel, and each spectral effect runs two. A few on a 48–96 kHz Set take a real share of the audio thread.

**Fix:** keep `inp` as a ring with a write index and unroll it into `buf` only when a frame is due (every HOP samples).

### - [x] 389. If the Convolution Reverb's builder thread dies, the reverb stops updating and frees partitions on the audio thread (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)
- **Fixed:** 2026-12-08 00:13 UTC, on top of commit `394002a`. The convolution builder catches a panicking build and logs a thread that couldn't start; with the builder gone, old partitions wait in a slot as when its queue is full, never freed on the audio thread.

`src/convo.rs:196`: `let_go` handles only `TrySendError::Full`; on `Disconnected` it drops the `Vec<Lane>` in the audio callback, and `ask_build` fails every block, so a moved Decay, Low Cut or High Cut is not heard until playback stops. The builder is spawned with `let _ = spawn(..)` and a panic in `response_of`/`par::map` kills it for the whole process (`BUILDER` is a `OnceLock`); from then on every swap frees megabytes of partitions on the audio thread.

**Fix:** handle `Disconnected` like `Full` (park the lanes in `trash`); in `builder()` check the spawn result and wrap each job in `catch_unwind` so the thread never dies.

### - [x] 390. The Convolution Reverb with a long Decay is likely to overload the audio thread at high sample rates (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)
- **Fixed:** 2026-12-08 16:38 UTC, on top of commit `394002a`. A response is cut at `MAX_PARTS` partitions (ten seconds at 96 kHz), with a short fade, so a block's work is bounded at any rate: at 192 kHz an 8-second Decay is 938 partitions a side, not 1,500. At 48 kHz nothing changes. Non-uniform partitions would cut the work further.

`src/convo.rs:298`: partitions are uniform 1,024-sample blocks and the cap is 10 seconds (`MAX_SECS`), so the work grows with the square of the rate. A 96 kHz Set with Hi-Quality on (192 kHz inside) and Decay 8 s has about 1,500 partitions per side: roughly 3 million complex multiply-adds per block, 4–5 GFLOP/s on one core.

**Fix:** use non-uniform partitions (short first, long later), or cap the response in partitions rather than seconds; check by timing `process` at 192 kHz with Decay 8 s.

### - [x] 391. A drum kit with many macro mappings does quadratic work on every engine sync (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)
- **Fixed:** 2026-12-08 00:13 UTC, on top of commit `394002a`. A kit's mappings are applied once at the next `process` after they are handed over, not after each push, and at most `KIT_MAPS_MAX` (8 x 128 x 3) are kept.

`src/fx.rs:1206`: each `map_push` calls `apply_macros`, which walks every mapping so far and builds `format!("macro{}")` for each, and the engine re-sends every mapping on every sync (`src/engine.rs:4072`–4079); `maps` also grows without limit from a Set's `macro_maps`. A kit (or a hostile Set) with 3,000 mappings runs about 4.5 million `format!` allocations per Set edit, freezing the interface, and audio too while the sync holds the engine lock (#207).

**Fix:** apply the macros once after the last push (or on the first `process`), look up macro indices without `format!` (which also fixes #51), and cap the mapping count when loading.

### - [x] 394. The granular instruments look up controls by name inside per-sample and per-grain loops (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)
- **Fixed:** 2026-12-08 00:13 UTC, on top of commit `394002a`. The granular instruments find a control by id through a hash map, not a scan with string compares; Grain Studio's filter type is read once per stretch, not every sample.

`src/grain.rs:1170`: every sample calls `self.g("flt_type")` (a linear scan with string compares over 122 controls in Grain Studio), and every new grain calls `region()` (three lookups) plus `g("slope")`, `g("spray_way")`, `g("mode")`, `g("am")`, `g("window")` and others. 16 voices at 400 grains/s is about 50,000 lookups a second for `flt_type` alone, per instance.

**Fix:** read these once per block (as `settle` and `win` already do for some) and pass the values in.

### - [x] 397. A burst of notes on a Plucked Duo Synth can overload one audio block (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)
- **Fixed:** 2026-12-08 00:13 UTC, on top of commit `394002a`. A pluck no longer fills the whole string: its noise goes in as the read head first reaches it (`Eng::ks_lo`).

`src/inst/duo.rs:262`: `pluck` fills the whole 9,728-sample string with noise on every note-on, per Plucked engine, inside `run_block_id`, and the queue lets 512 note-ons into one block: with both engines on Plucked, about 10 million random writes on the audio thread.

**Fix:** fill only as much string as the lowest reachable pitch needs at the current rate, or fill it as the read head reaches it.

### - [x] 244. One NaN sample in an impulse response makes the Convolution Reverb output NaN for good (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)
- **Fixed:** 2026-12-05 15:30 UTC, on top of commit `07a31e6`. `load_audio` turns non-finite samples into silence; `response_of` does too for any other source.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.
- **Note:** 2026-12-11 04:59 UTC. Still can't fail without the fix: `a_nan_in_the_response_is_silence` and the new `model::nan_audio_tests::a_float_wav_with_nan_loads_as_numbers` both pass with their fix taken out, because the vendored `Biquad::process_sample` already drops a non-finite output and craft-audio's decoder already reads NaN as 0. Both tests show no NaN gets through; the fixes are backstops behind vendored code.

`src/convo.rs:330`: `response_of` sums the energy (NaN), `g` becomes 0, and NaN × 0 is still NaN, so every partition and every block after it is NaN: the track, the mix and an export. Cycle Blend's `analyse` and the granular instruments play the same file as NaN too, because `load_audio`/`AudioData::new` never clean samples.

**Fix:** replace non-finite samples with 0 once in `load_audio`, and make sure `g` is finite.

### - [x] 510. A Multi Sampler voice can keep playing a replaced sample at the old position and pitch (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:16 UTC, commit `0aa8013` (medium review of part 3, files)
- **Fixed:** 2026-12-09 14:20 UTC, on top of commit `289c039`. The Multi Sampler keeps the zones from before a re-send (with their samples) until the next one, and a voice whose zone gets another sample stops when that sample is set, so a new sample can't reuse a freed one's address.

`src/multisamp.rs:317`: a voice remembers its sample only by the `Arc`'s address (`Arc::as_ptr(src) as usize`) and stops only when the address differs. When the zones are sent again, the old sample may be freed and the new one allocated at the same address, so the check passes: a note held while its zone's sample is replaced continues on the new sample from the old frame position instead of stopping, a glitch or wrong pitch until it is released.

**Fix:** Give each zone's sample a generation number, or keep a clone of the `Arc` (or a `Weak`) in the voice and compare with `Arc::ptr_eq`.

### - [x] 514. Cycle Blend and the granular instruments start notes queued before a Stop, which then hang (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:29 UTC, commit `be90d6c` (medium review of part 4, instruments and effects)
- **Fixed:** 2026-12-09 15:30 UTC, on top of commit `289c039`. Cycle Blend's and the granular instruments' all_notes_off clear the notes queued for the block, as the other synths do.

`src/cycleblend.rs:509` and `src/grain.rs:1063`: their `all_notes_off` releases voices and clears the pedal but leaves note-ons already in `self.events`, which the other synths clear in `Events::let_go`. A note-on queued for this block (offset 300) when Stop calls `all_notes_off` before `process` is started by `process` with held = true, and with the transport stopped no note-off follows: it hangs until another panic.

**Fix:** `self.events.clear()` in both `all_notes_off` methods.

### - [x] 515. A stolen granular voice's grains keep playing at the old pitch with the new note's envelope (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:29 UTC, commit `be90d6c` (medium review of part 4, instruments and effects)
- **Fixed:** 2026-12-09 15:30 UTC, on top of commit `289c039`. A granular voice that is reused turns off the grains of the note it played before starting the new one.

`src/grain.rs:879`: `Grain.voice` is only an index, and `start` overwrites `self.voices[k]` without turning off the grains that point at `k`. With all 8 voices of Grain Player busy, a new note that steals one sounds for up to a grain length (seconds at a large Size) with the stolen note's grains at its pitch and the new note's level.

**Fix:** In `start`, turn off (or fade quickly) the grains with `g.voice == k` when a sounding voice is reused.

### - [x] 516. Stutter Repeat with Grid 1 Bar cuts its slice short below about 28 BPM (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:29 UTC, commit `be90d6c` (medium review of part 4, instruments and effects)
- **Fixed:** 2026-12-09 15:30 UTC, on top of commit `289c039`. Stutter Repeat's buffer holds 12.2 s, one 4/4 bar at 20 BPM, as the delays do.

`src/fx3.rs:733`: the buffer holds 8.5 s ('one bar at 30 BPM') while the delays nearby are sized for 20 BPM, and `slice` is clamped to `cap`. At 20 BPM with Grid 1 Bar the slice wants 12 s and gets 8.5 s, so each repeat falls out of time with the song.

**Fix:** Size the buffer for 20 BPM (`sr * 12.2`), as FilterDelay does.

