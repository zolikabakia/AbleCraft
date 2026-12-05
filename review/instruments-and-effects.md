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
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/grain.rs:643`: `studio_value` calls `self.g(&mod_id(t, s))`, and `mod_id` is a `format!`, once
for each of 8 sources; `settle()` calls `studio_value` about 13 times per sounding voice per
sub-block. 16 held voices make about 1,700 allocations every 64 frames.

**Fix:** work out the 88 modulation-amount indices once in `of()` (a `[[usize; 8]; 11]` table) and
read `self.p.g(idx)` directly.

### - [ ] 46. Pitch Correct does nothing at 96 kHz and above (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx4.rs:1612` (`analyse`): 1,024 half-rate samples go to `detect_pitch(&self.work, sr * 0.5)`.
At 96 kHz the longest period is 800 samples, leaving a 224-sample window (under the 256 needed); at
192 kHz none. Pitch detection always fails, so the voice passes through unchanged at any setting.
Each analysis also allocates two `Vec`s (`d`, `cm` at `:516`/`:526`) on the audio thread.

**Fix:** size the window and the decimation from the sample rate (decimate to about 24 kHz), and
keep the pitch-detection buffers in `PitchCorrect`.

### - [ ] 47. One NaN sample stays in the effects' feedback loops for good (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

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
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

Resonators collects `lens` into a `Vec<usize>` every block (`src/fx2.rs:541`); Three-Band Dynamics
builds `vec![[[0.0; 3]; 2]; n]` every block (`src/fx3.rs:622`); the Vocoder's `design()` builds 32
new filters in new `Vec`s whenever Low Band, High Band or Formant moves, so every block while one is
automated (`src/fx4.rs:700`).

**Fix:** a `[usize; RES_N]` array, a split buffer sized in `prepare`, and `set()` on the existing
filters in place.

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

### - [ ] 50. With the sustain pedal down, the Duo Synth's held-note list grows without limit (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/inst/duo.rs:306`: `note_off_id` adds every `(note, id)` pair not already listed, and each new
note id is new, so a long pedalled passage passes the 128 entries reserved and reallocates on the
audio thread, growing for as long as the pedal is down. The other instruments go by pitch only,
which caps them at 128.

**Fix:** keep one `(note, 0)` entry per pitch when one exists or the list is full (`queue_note`
already releases the whole pitch).

### - [ ] 51. Automating a drum kit macro allocates a string per mapping (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx.rs:1166` (`apply_macros`) builds `format!("macro{}", mac + 1)` for each mapping on every
`set_param` of a macro: a kit with 16 mappings and an LFO on Macro 1 makes 16 allocations a block.

**Fix:** read the macro by index, `self.p.g(4 + mac as usize)` (macro1–8 are settings 4–11).

### - [ ] 52. A synced Tempo Echo longer than 4.5 s is cut short, and Wobble reads past it (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:28 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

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
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx4.rs:1686`: `latency()` reports 700 samples, so the other tracks are delayed by that much,
but `blend(x, y, mix)` mixes the undelayed input with the delayed output. Below 100 % Dry/Wet the
two voices are 14.6 ms apart (a phasey double), and the dry voice runs ahead of the backing.

**Fix:** delay the dry signal by `latency()` samples before blending, as the spectral effects do.

### - [ ] 128. The Saturating Limiter's lookahead doesn't stop peaks (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx4.rs:1557`: the gain drops at once but starts to recover on the next sample, so when the
delayed peak comes out 3 ms later the gain has partly recovered: a 2× peak with 5 ms release comes
out about 1.45× the ceiling and is hard-clipped.

**Fix:** hold the lowest gain over the lookahead window (a running minimum), or delay the release
by the lookahead.

### - [ ] 129. Multi Drive's Rectify shape outputs DC on silence (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx4.rs:784`: `x.abs().min(1.5) - 0.5` is −0.5 for silence, and nothing after it removes DC;
it also feeds the feedback loop. A silent track outputs about −12 dBFS of DC, and bypassing the
device clicks.

**Fix:** make the shape zero at zero, or add a DC-blocking high-pass after the stages.

### - [ ] 130. The granular Random LFO ignores its rate (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/grain.rs:668`: `settle()` draws a new random value on every sub-block, and the Random shape
returns it directly, so LFO Freq, Cycle and Sync do nothing: at 0.2 Hz the position jumps about
750 times a second.

**Fix:** draw a new value only when the LFO's phase wraps (per voice in Studio), as Auto Filter does.

### - [ ] 131. With the pedal down, a key struck again is cut off at pedal-up (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/inst.rs:266` (`basics!`, used by FM, Wavetable, E-Piano, Mallet and String): `note_off` keeps
the pitch in the pedal list, and `note_on` never takes it out, so lifting the pedal releases the
same key played again and still held. The Duo Synth already does this right (its test
`the_pedal_and_lost_note_offs_spare_other_notes`).

**Fix:** remove the pitch from the pedal list in `note_on`, or track note ids as the Duo Synth does.

### - [ ] 132. The sustain pedal does nothing on the granular instruments and Cycle Blend (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/grain.rs:966` (`Granular::midi`) handles pitch bend, RPN 0, CC 74 and pressure but not CC 64;
Cycle Blend has no `midi` at all, so it also ignores pitch bend. The engine leaves the pedal to each
instrument, so held chords release at once.

**Fix:** hold note-offs while CC 64 is 64 or more and release them on pedal-up, in both.

### - [ ] 133. Long synced times in Granular Delay and Triple Filter Delay are cut short (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx3.rs:396`: as #52 for Tempo Echo. Granular Delay holds 4 s but 2 bars at 100 BPM is 4.8 s,
and pitched grains start up to 6 s back; Triple Filter Delay (`:299`, `:326`) clamps at 5 s, short
for 16 sixteenths below 48 BPM. The time is wrong and fast grains run into the write head.

**Fix:** size the buffers for the longest synced time at the lowest tempo plus spray and grain
overshoot, or clamp and show it.

### - [ ] 134. The Generate tools freeze or run out of memory on a very long clip (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/transform.rs:344`: Shape, Rhythm, Euclidean, Seed and Stacks write one note per step over the
whole clip length, and Connect (`:313`) across any gap. A clip of 1e9 beats with Rhythm at 1/32
pushes 8e9 notes: AbleCraft hangs, then crashes.

**Fix:** refuse or cap generation past a sane length (`MAX_BAR` bars or a note count). With #28's
length limits this becomes safe too.

### - [ ] 135. The Snare Synth's second partial clicks every cycle (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/inst.rs:1217`: `sin_t(x.ph * 1.77)` uses the fundamental's phase, which wraps from 1 to 0, so
the partial jumps from about −0.99 to 0 each period: a buzzy click train at the tune frequency.

**Fix:** give the partial its own phase (`ph2 = fr(ph2 + f * 1.77 * isr)`).

### - [ ] 136. After one correction, Pitch Correct comb-filters the sound (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx4.rs:1678`: when the pitch ratio settles back near 1, the two read heads stop wherever they
were, 700 samples apart, and both stay in the mix: the voice plus a copy 700 samples later (notches
every 68 Hz) until the next correction.

**Fix:** when the ratio is near 1, glide to a single head, or crossfade to one fixed-delay head.

### - [ ] 137. Vinyl, Tube Drive and Pedal add a DC offset (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx2.rs:716`: Vinyl's Pinch adds `pinch*1.5*b*b` (positive on L, negative on R); Tube Drive with
Bias (`:370`) is lopsided with only a low-pass after it; Pedal's Overdrive (`:226`, `v + 0.15v²`)
has only EQs after it. Headroom is lost and bypassing clicks.

**Fix:** a DC-blocking high-pass (about 10–20 Hz) after each lopsided stage.

### - [ ] 138. The granular instruments and Cycle Blend ignore the Set's tuning (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/grain.rs:828` and `src/cycleblend.rs:460` work out pitch in equal temperament and never call
`soundcraft_dsp::tune_cents`, which every other instrument uses. With a microtonal tuning they play
out of tune with the rest of the Set.

**Fix:** add `tune_cents(note) / 100` to the semitones in both.

### - [ ] 139. Spectral Delay's longest time shrinks at high sample rates (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx4.rs:1153`: the history holds 400 frames of 256 samples: 2.1 s at 48 kHz, 1.06 s at 96 kHz,
0.53 s at 192 kHz, though Delay Time goes to 2000 ms.

**Fix:** size the history from the sample rate in `prepare`.

### - [ ] 140. Grain Stream and Studio can allocate on the audio thread while a key is held (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/grain.rs:565`: with Hold on, every note is pushed onto `latched`, which is cleared only when no
voice is held and is never read. `nexpr` here and in the Duo Synth (`src/inst/duo.rs:145`) is made
with room for 16 but filled to 128, so busy MPE blocks reallocate it.

**Fix:** remove `latched` (or bound it); make `nexpr` with room for 128.

### - [ ] 141. The Hi-Hat and Cymbal Synths move two octaves per octave (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/inst.rs:1223`: `f = tune * x.pitch` already includes the key, and `fm = f * 0.1 * x.pitch * isr`
multiplies by it again, while the noise filters don't follow the key at all, so the tone falls apart
across the keys.

**Fix:** drop the second `x.pitch` (and scale the filters by it if they should follow).

### - [ ] 142. String Physics plays low notes sharp at high sample rates (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/inst.rs:983`: the string is at most 4094 samples, so at 192 kHz every note below about 47 Hz
(F#1) sounds at 47 Hz: E1 is more than two semitones sharp.

**Fix:** size the string buffer from the sample rate in `prepare`.

### - [ ] 143. Cycle Blend's Blend mode is silent with only sample B (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/cycleblend.rs:417`: in Blend mode the source is sample A with no fallback, while modes A and B
fall back to the other sample.

**Fix:** `src[0].clone().or(src[1].clone())` for Blend too.

### - [ ] 144. Dual Reverb's last reflections clamp at maximum Predelay and Size (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx4.rs:927`: the predelay buffer holds 0.32 s, but 250 ms predelay plus the last tap at full
Size is about 0.35 s, so those taps all read the oldest sample.

**Fix:** size the buffer for the longest predelay plus the last tap, with a margin.

### - [x] 222. The Convolution Reverb starts its builder thread on the audio thread (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). The builder thread is started when the reverb is made (interface side); each reverb keeps a clone of the queue.

`src/convo.rs:86`: the first control change while sound plays reaches `builder()` from `set_param`/`process` on the audio thread, and `get_or_init` creates the channel and spawns the `ablecraft-convolution` thread there, under the engine lock. With Decay automated, the first change can drop out the buffer. From the fix for #44.

**Fix:** create the builder thread when the plug-in is made or prepared (UI side); on the audio thread only `try_lock` and clone the sender.

### - [x] 223. Old reverb partitions can still be freed on the audio thread (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Partitions the queue can't take are kept and handed over on later blocks.
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Completed by #334.
- **Reopened:** 2026-12-04 12:39 UTC: the review of the fixes in `56a9cb3` found the fix incomplete, see #334

`src/convo.rs:208`: `tx.try_send(ToBuilder::Free(old))` drops the message, and the megabytes of lanes in it, right there when the 64-slot queue is full or `builder()` returns None because another convolver holds the `try_lock`. Several convolution reverbs with LFOs on Low Cut fill the queue with Build jobs, and a swap's Free then deallocates in the audio callback. From the fix for #44.

**Fix:** keep lanes that couldn't be sent in a slot on the Convolver and retry the hand-off on later blocks.

### - [x] 224. The reverb can keep the previous IR file's sound after a new file is loaded (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). A generation counter, bumped by every build done at once, makes older results be thrown away.

`src/convo.rs:178`: `rebuild()` sets `building = None` but neither clears `done` nor marks a build in flight as stale, and `Key` records only whether a file is loaded, not which. With file A playing, move Low Cut (a job with A starts), load file B, move Low Cut away and back before the job ends: `take_built` takes A's lanes, sees `key() == built`, and keeps A's response while B is shown. From the fix for #44.

**Fix:** add a generation counter (bumped in `rebuild`/`prepare`) to `Job` and its result, drop older generations, and clear `done` in `rebuild`.

### - [ ] 233. Multi Sampler: with the pedal down, a key struck again is cut off at pedal-up (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/multisamp.rs:142`: `release()` adds the note to `pedal_held`, but `start()` never takes it out, so pedal-up releases the new voice too. Pedal down, play C4, release, play C4 again and hold, lift the pedal: the held C4 fades out. The same bug as #131, here in the Multi Sampler (also used for SFZ and SoundFont instruments).

**Fix:** in `start()`, remove `note` from `pedal_held`, or release at pedal-up only the voices that were released while it was down.

### - [ ] 234. Any zone change stops every note the Multi Sampler is playing, with a click (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/multisamp.rs:170`: the engine (`src/engine.rs:4004`) sends `zone_clear` and all the zones again whenever the hash over the zones changes, and `zone_clear` resets all 48 voices. Holding a chord on an SFZ piano while dragging one zone's Tune or Gain stops every note dead, with a click on every step of the drag.

**Fix:** update the zones in place in `zone_clear` and keep the voices, or release them with a short fade; stop a voice only when its zone no longer exists.

### - [ ] 235. The Multi Sampler and One-Shot Sampler allocate on the audio thread (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/multisamp.rs:143`: `pedal_held` starts as `vec![]`, so its first push under the pedal allocates, and `events` reserves only 64 entries that `note_on`/`note_off` push past in a dense block. The One-Shot Sampler's `events` (`src/drumsamp.rs:64`, 32 entries) is the same. A fast arpeggio or a chord through MIDI Echo reallocates inside `process`.

**Fix:** reserve 128 entries for `pedal_held` in `new()`, and cap `events`, dropping events past the cap instead of growing.

### - [ ] 242. Stop cuts the One-Shot Sampler's hits with a click (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Re-checked:** 2026-12-05 12:55 UTC, still present (targeted review of the file loaders)

`src/drumsamp.rs:114`: `all_notes_off` only shortens `end`, so a long 808 drops from full level to zero in one sample about 10 ms after Stop; the comment says hits "ring out fast instead of cutting them".

**Fix:** fade `amp` over about 10 ms and end the voice when it is near zero.

### - [ ] 244. One NaN sample in an impulse response makes the Convolution Reverb output NaN for good (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/convo.rs:330`: `response_of` sums the energy (NaN), `g` becomes 0, and NaN × 0 is still NaN, so every partition and every block after it is NaN: the track, the mix and an export. Cycle Blend's `analyse` and the granular instruments play the same file as NaN too, because `load_audio`/`AudioData::new` never clean samples.

**Fix:** replace non-finite samples with 0 once in `load_audio`, and make sure `g` is finite.

### - [ ] 245. Pitch Correct allocates on the audio thread about 47 times a second (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx4.rs:516`: `process` calls `analyse` every 1,024 samples (`:1672`), which calls `detect_pitch` (`:1612`), which builds two new `vec![..; tmax + 1]` (`:516`, `:526`) each time.

**Fix:** give Pitch Correct its own scratch buffers sized in `prepare`, and pass them to a `detect_pitch` that doesn't allocate (the interface can keep the allocating wrapper).

### - [ ] 246. Spectral Delay, Blur and Resonator mix the dry sound one sample early (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx4.rs:1167` (and `:1262` Blur, `:1377` Resonator): `Ring::read(d)` returns the sample d−1 back (TimeAlign reads `d + 1.0` for this), so `dry[c].read(FFT_N)` is delayed 1,023 samples while the wet path and the reported `latency()` are 1,024. At Blur's default 70 % or any 50 % mix the passed-through part is about 0.5·(x[n] + x[n−1]): −3 dB at 12 kHz and a notch at Nyquist.

**Fix:** read `FFT_N as f32 + 1.0`.

### - [ ] 247. Looper Overdub at Half or Double speed damages the loop (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx4.rs:643`: each output sample writes the input only to `i0 = floor(pos)`. At Half speed each slot is written twice (input +6 dB, older layers scaled by Feedback twice); at Double speed every other slot gets no input, so the overdub is zero-stuffed and buzzes with an image near Nyquist.

**Fix:** when overdubbing, write the input into every loop sample the read head crosses this step, applying Feedback once per slot.

### - [ ] 248. String Physics ignores pitch bend and vibrato on notes already sounding (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/inst.rs:983`: the string length `len` is set once from `mtof(note + bend)` at note-on and never updated, while FM, Wavetable, E-Piano, Mallet and the Duo's Plucked engine follow the bend. Moving the pitch or mod wheel on a held note does nothing.

**Fix:** keep each voice's note and recompute `len` from `sr / mtof(note + bend)` once a block (clamped as now), as `mal_tune` does.

### - [ ] 249. Cycle Blend ignores pitch bend, the mod wheel and All Notes Off (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/cycleblend.rs:345`: it has no `midi` handler, so only note-on/off reach it; `f_note` (`:460`) is the plain note. Bending does nothing, and CC 123 from a controller leaves held voices sounding.

**Fix:** add a `midi` method keeping a bend (with an RPN 0 range) and handling CC 120/123, and apply the bend to `f_note`.

### - [ ] 250. The Connect transform can freeze the window on two notes far apart (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/transform.rs:313`: the loop adds a passing note every Rate step across the whole gap with no limit, and notes may start up to a million beats in (#114's fix). Notes at beats 0 and 900,000 with Connect at 1/32 push about 7 million notes on the UI thread. The same kind of problem as #134, in a Transform.

**Fix:** cap the notes added and the gap walked, and say so in the status line.

### - [ ] 251. The granular instruments ignore All Notes Off and All Sound Off (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/grain.rs:966`: `Granular::midi` handles only bend, RPN, CC 74 and pressure, so CC 120/123 never reaches `all_notes_off`; a Grain Stream with Hold on or stuck notes keeps sounding while an FM Synth on the same input stops.

**Fix:** handle `0xB0` with CC 120 or 123 by calling `all_notes_off`, clearing slide and pressure as `basics!` does.

### - [ ] 252. Granular Delay reads past its 4-second buffer at high pitch and low Frequency (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx3.rs:427`: `extra = (rate - 1) * glen` reaches 3 × 96,000 samples (Pitch +12, Random Pitch 100 %, Frequency 1 Hz); `Ring::read` clamps to `n - 2`, so grains replay 4-second-old audio at the wrong pitch for part of their length.

**Fix:** limit `glen` (or the rate used for `extra`) so the read stays inside the ring, or size the ring for the worst case in `prepare`.

### - [ ] 253. The spectral effects move their whole input window every sample (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx4.rs:1049`: `Stft::tick` runs `self.inp.copy_within(1.., 0)` on 1,024 samples per sample, about 49 million floats a second per channel, and each spectral effect runs two. A few on a 48–96 kHz Set take a real share of the audio thread.

**Fix:** keep `inp` as a ring with a write index and unroll it into `buf` only when a frame is due (every HOP samples).

### - [ ] 254. Stacks' Chord Every shows a quarter of the real value (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/transform.rs:472`: the chooser uses `Fmt::Step` ("1/32" to "1/2") but `stacks` multiplies the step by 4, so the default "1/4" writes one chord per bar.

**Fix:** give Stacks its own labels ("1/8" … "2 Bars"), or drop the `* 4.0` and change the default.

### - [ ] 255. Euclidean's status line reports Hits as set, not as used (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/transform.rs:441`: `euclid` clamps hits to steps, but the message prints the raw value: Steps 8, Hits 20 says "Generated a 20-in-8 pattern".

**Fix:** print `hits.min(steps)`.

### - [ ] 256. Chop's status line counts the notes it skipped (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/transform.rs:138`: it reports `tgt.len()`, but notes whose parts would be under 1/64 beat are skipped: "Chopped 10 notes" when two were cut.

**Fix:** count only the notes actually chopped.

### - [ ] 257. In benchmark mode the Frequency Shifter shifts by twice the amount (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 4, third pass)
- **Re-checked:** 2026-12-05 13:13 UTC, still present (targeted review of instruments and effects)

`src/fx5.rs:187`: with `ctrl() == 1` the angle is `self.phase + step * i`, but `self.phase` already advances by `step` every sample (`:201`), so a 100 Hz shift comes out as 200 Hz and the benchmark measures a different sound.

**Fix:** use `self.phase` alone in that branch.

### - [x] 321. The Convolution Reverb can allocate on the audio thread when its builder queue is full (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). Four fixed waiting slots; no `extend`.
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Completed by #334.
- **Reopened:** 2026-12-04 12:39 UTC: the review of the fixes in `56a9cb3` found the fix incomplete, see #334

`src/convo.rs:205`: when the builder queue is full twice in a row, `let_go` merges the old partitions into the waiting ones with `Vec::extend`, which can allocate; `process` and `set_param` run it on the audio thread. Example: several Convolution Reverbs automated at once fill the 64-entry queue, `trash.extend(o)` grows the Vec, and the block may drop out.

**Fix:** keep a fixed number of waiting slots (e.g. a small array of `Option<Vec<Lane>>`), or wait for the next block instead of merging.

### - [x] 334. Old reverb partitions can be freed on the audio thread again when the waiting slots are full (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). `take_built` swaps nothing while every waiting slot is taken, so old partitions always have somewhere to wait and are never freed on the audio thread.

`src/convo.rs:187`: in `let_go`, when the builder queue is full and all four `trash` slots are taken, `back` goes out of scope and its `Vec<Lane>` is freed on the audio thread, as the comment admits (#223 again; the fix for #321 traded the allocation for this). Example: automating the Convolution Reverb's size or impulse quickly while the builder thread is slow (big impulse, busy CPU) fills the four slots, and the fifth `let_go` frees a large partition set in the audio callback, causing a dropout.

**Fix:** never drop on the audio thread: keep a preallocated list with spare capacity, hold further rebuilds until a slot frees, or chain the lanes into a slot whose capacity was reserved ahead of time.

### - [ ] 370. A looped Multi Sampler or SoundFont note stops dead at the loop end on key-up instead of releasing (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:55 UTC, commit `db0b913` (targeted review of the file loaders: `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `midifile`, `convert`, `stems`)

`src/multisamp.rs:349`: `if z.looped && v.held` turns the voice off as soon as the key is up and the position reaches the end of the part; the warped branch at line 325 does the same. `src/sf2.rs:72` also sets every looped SoundFont zone's `end` to the loop end, so the tail after the loop never plays. A SoundFont flute with a 40 ms sustain loop and a 300 ms Release cuts off within 40 ms of key-up, with a click; an SFZ with `loop_mode=loop_continuous` does the same.

**Fix:** keep looping while the voice is in its release stage (stage 3) and let the envelope end it; for SoundFonts, keep the full sample and store the loop end separately (or play on to the end after release).

### - [ ] 376. The Multi Sampler applies the sustain pedal and All Notes Off ahead of earlier notes in the same block (Low)

- **Status:** Open
- **Found:** 2026-12-05 12:55 UTC, commit `db0b913` (targeted review of the file loaders: `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `midifile`, `convert`, `stems`)

`src/multisamp.rs:224`: `midi()` changes `self.pedal` (or calls `all_notes_off`) at once, while note-ons and note-offs are queued in `events` and run later in `process` by offset. A note-off at offset 10 and a pedal-down at offset 200 of one block leave the note ringing in `pedal_held`; notes queued in the same block as an All Notes Off still start after it.

**Fix:** queue CC64/120/123 into the same sorted event list with their offsets and apply them in order in `process`.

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

### - [ ] 392. The Auto Filter allocates on the audio thread the first time it gets a sidechain key (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)

`src/fx.rs:282`: `self.key` starts empty, and `resize(key.len(), Vec::new())` and `extend_from_slice` allocate inside `sidechain()`, which runs per block. Setting a sidechain source on an Auto Filter during playback allocates three times in the next audio callback.

**Fix:** size `self.key` (two channels of `max_block`) in `prepare`, and copy only within that capacity in `sidechain`.

### - [ ] 393. In Grain Stream, LFO Key does nothing unless LFO Restart is on (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)

`src/grain.rs:684`: with Restart off (the default), each block starts the voice's LFO from the shared `self.lfo_phase` and adds only that block's key-scaled step, while the shared phase moves on at the unscaled rate, so the key scaling never builds up. With LFO Key at 100 % and Pos LFO up, C2 and C6 move the position at the same rate. The fx_sweep test passes only because one of its starting points turns Restart on.

**Fix:** keep a per-voice phase (`v.lfo_phase`) in Stream whenever LFO Key is above 0, or say in the panel that LFO Key needs Restart.

### - [ ] 394. The granular instruments look up controls by name inside per-sample and per-grain loops (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)

`src/grain.rs:1170`: every sample calls `self.g("flt_type")` (a linear scan with string compares over 122 controls in Grain Studio), and every new grain calls `region()` (three lookups) plus `g("slope")`, `g("spray_way")`, `g("mode")`, `g("am")`, `g("window")` and others. 16 voices at 400 grains/s is about 50,000 lookups a second for `flt_type` alone, per instance.

**Fix:** read these once per block (as `settle` and `win` already do for some) and pass the values in.

### - [ ] 395. In a non-equal tuning, bending a note past half a semitone makes its pitch jump (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)

`src/inst.rs:168`: `mtof` takes the tuning offset from `(note + bend).round()`, so at a bend of 0.5 the note takes its neighbour's cents. With note 61 at +30 cents, bending key 60 from 60.49 to 60.51 jumps 30 cents. This affects every `pitch_table`/`mtof` instrument (FM, Wavetable, E-Piano, Mallet, String, Duo).

**Fix:** interpolate the cents between `floor` and `ceil` of the bent pitch, or apply the key's own offset and add the bend on top.

### - [ ] 396. All Sound Off only releases the built-in synths, and Reset All Controllers is ignored (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)

`src/inst.rs:303`: CC 120 is handled like CC 123 (`all_notes_off` → `gate_off`), so release tails of up to 8 s keep sounding after a controller's panic button; CC 121 never resets pitch bend (`ev.1`), mod wheel or pressure, so after a bend every later note stays detuned until the wheel moves.

**Fix:** for CC 120, stop the voices at once (as `reset` does); for CC 121, zero `ev.1`, `ev.4`, `ev.5` and `ev.9`.

### - [ ] 397. A burst of notes on a Plucked Duo Synth can overload one audio block (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)

`src/inst/duo.rs:262`: `pluck` fills the whole 9,728-sample string with noise on every note-on, per Plucked engine, inside `run_block_id`, and the queue lets 512 note-ons into one block: with both engines on Plucked, about 10 million random writes on the audio thread.

**Fix:** fill only as much string as the lowest reachable pitch needs at the current rate, or fill it as the read head reaches it.
