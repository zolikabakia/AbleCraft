# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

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
