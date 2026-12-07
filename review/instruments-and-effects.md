# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

The engine calls a device's `set_param` on the audio thread for automation and modulators, so
anything `set_param` does counts as audio-thread work.

### - [ ] 45. Grain Studio allocates hundreds of strings on the audio thread every block (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/grain.rs:643`: `studio_value` calls `self.g(&mod_id(t, s))`, and `mod_id` is a `format!`, once
for each of 8 sources; `settle()` calls `studio_value` about 13 times per sounding voice per
sub-block. 16 held voices make about 1,700 allocations every 64 frames.

**Fix:** work out the 88 modulation-amount indices once in `of()` (a `[[usize; 8]; 11]` table) and
read `self.p.g(idx)` directly.

### - [ ] 49. Loading a sample into Cycle Blend stalls the audio (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/cycleblend.rs:369`: `set_sample` runs the whole analysis (a mono copy, pitch tracking over up
to 8 s, up to 20,000 cycle extractions), and `sync_with` calls it while holding the engine lock,
which the audio thread needs. Dropping an 8 s sample onto a zone during playback makes the audio
wait tens to hundreds of milliseconds.

**Fix:** analyse in `prepare_devices` or on the interface side, and hand `set_sample` a ready
`Arc<Analysis>`.

### - [ ] 140. Grain Stream and Studio can allocate on the audio thread while a key is held (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/grain.rs:565`: with Hold on, every note is pushed onto `latched`, which is cleared only when no
voice is held and is never read. `nexpr` here and in the Duo Synth (`src/inst/duo.rs:145`) is made
with room for 16 but filled to 128, so busy MPE blocks reallocate it.

**Fix:** remove `latched` (or bound it); make `nexpr` with room for 128.

### - [ ] 253. The spectral effects move their whole input window every sample (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx4.rs:1049`: `Stft::tick` runs `self.inp.copy_within(1.., 0)` on 1,024 samples per sample, about 49 million floats a second per channel, and each spectral effect runs two. A few on a 48–96 kHz Set take a real share of the audio thread.

**Fix:** keep `inp` as a ring with a write index and unroll it into `buf` only when a frame is due (every HOP samples).

### - [ ] 389. If the Convolution Reverb's builder thread dies, the reverb stops updating and frees partitions on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)

`src/convo.rs:196`: `let_go` handles only `TrySendError::Full`; on `Disconnected` it drops the `Vec<Lane>` in the audio callback, and `ask_build` fails every block, so a moved Decay, Low Cut or High Cut is not heard until playback stops. The builder is spawned with `let _ = spawn(..)` and a panic in `response_of`/`par::map` kills it for the whole process (`BUILDER` is a `OnceLock`); from then on every swap frees megabytes of partitions on the audio thread.

**Fix:** handle `Disconnected` like `Full` (park the lanes in `trash`); in `builder()` check the spawn result and wrap each job in `catch_unwind` so the thread never dies.

### - [ ] 390. The Convolution Reverb with a long Decay is likely to overload the audio thread at high sample rates (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)

`src/convo.rs:298`: partitions are uniform 1,024-sample blocks and the cap is 10 seconds (`MAX_SECS`), so the work grows with the square of the rate. A 96 kHz Set with Hi-Quality on (192 kHz inside) and Decay 8 s has about 1,500 partitions per side: roughly 3 million complex multiply-adds per block, 4–5 GFLOP/s on one core.

**Fix:** use non-uniform partitions (short first, long later), or cap the response in partitions rather than seconds; check by timing `process` at 192 kHz with Decay 8 s.

### - [ ] 391. A drum kit with many macro mappings does quadratic work on every engine sync (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)

`src/fx.rs:1206`: each `map_push` calls `apply_macros`, which walks every mapping so far and builds `format!("macro{}")` for each, and the engine re-sends every mapping on every sync (`src/engine.rs:4072`–4079); `maps` also grows without limit from a Set's `macro_maps`. A kit (or a hostile Set) with 3,000 mappings runs about 4.5 million `format!` allocations per Set edit, freezing the interface, and audio too while the sync holds the engine lock (#207).

**Fix:** apply the macros once after the last push (or on the first `process`), look up macro indices without `format!` (which also fixes #51), and cap the mapping count when loading.

### - [ ] 394. The granular instruments look up controls by name inside per-sample and per-grain loops (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)

`src/grain.rs:1170`: every sample calls `self.g("flt_type")` (a linear scan with string compares over 122 controls in Grain Studio), and every new grain calls `region()` (three lookups) plus `g("slope")`, `g("spray_way")`, `g("mode")`, `g("am")`, `g("window")` and others. 16 voices at 400 grains/s is about 50,000 lookups a second for `flt_type` alone, per instance.

**Fix:** read these once per block (as `settle` and `win` already do for some) and pass the values in.

### - [ ] 397. A burst of notes on a Plucked Duo Synth can overload one audio block (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)

`src/inst/duo.rs:262`: `pluck` fills the whole 9,728-sample string with noise on every note-on, per Plucked engine, inside `run_block_id`, and the queue lets 512 note-ons into one block: with both engines on Plucked, about 10 million random writes on the audio thread.

**Fix:** fill only as much string as the lowest reachable pitch needs at the current rate, or fill it as the read head reaches it.

### - [x] 244. One NaN sample in an impulse response makes the Convolution Reverb output NaN for good (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)
- **Fixed:** 2026-12-05 15:30 UTC, on top of commit `07a31e6`. `load_audio` turns non-finite samples into silence; `response_of` does too for any other source.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.

`src/convo.rs:330`: `response_of` sums the energy (NaN), `g` becomes 0, and NaN × 0 is still NaN, so every partition and every block after it is NaN: the track, the mix and an export. Cycle Blend's `analyse` and the granular instruments play the same file as NaN too, because `load_audio`/`AudioData::new` never clean samples.

**Fix:** replace non-finite samples with 0 once in `load_audio`, and make sure `g` is finite.
