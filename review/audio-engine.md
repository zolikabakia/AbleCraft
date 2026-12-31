# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

### - [x] 21. The output waits on a lock shared with the input callback (Medium)
- **Note:** Validation 2026-12-23 (separate reviewer): no failing-without-fix test is possible: the fix replaced the `Mutex<VecDeque>` with `InputRing` (atomics only), and the input push and output pull take no lock, so no small revert brings the old wait back. Needs a try-out under load, or acceptance from reading.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)
- **Fixed:** 2026-12-08 15:20 UTC, on top of commit `394002a`. The input goes to the engine through a lock-free ring with one writer and one reader (`InputRing`, room made up front): the output never waits on the input callback, and the input callback asks for no memory. A frame that doesn't fit is dropped; the engine keeps the queue to `keep` frames as it reads.
- **Note:** 2026-12-09 06:57 UTC. The lock-free input ring that replaced the lock drops the newest frames when full, so input can come back seconds old: see #484.
- **Note:** 2026-12-09 17:49 UTC. Not verified by a test that fails without the fix: the lock was replaced by a new lock-free ring, and `frames_pass_between_threads_in_order` shows the ring's properties (in order, no memory asked for by the reader), but there is no old path left to take back. Needs a try-out (input and output running together without the output waiting).

`src/engine.rs:2548`: every chunk takes a blocking `lock()` on the sound-card input FIFO, which the
input callback also holds while it pushes a whole buffer and trims it (`:4756`–`:4764`). The input
callback can run on a lower-priority thread, so with an armed or monitored audio track the output
can miss its deadline (priority inversion).

**Fix:** a lock-free single-producer, single-consumer ring for the input; at least `try_lock`, and
count a busy lock as an input underrun.

### - [x] 220. After the output device changes rate, recording runs at the wrong speed again (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `open()` opens the input again when the output's rate changes.
- **Note:** 2026-12-09 17:49 UTC. Needs a try-out on a sound card whose rate changes while recording.

`src/engine.rs:4845`: `start_input` reads the output rate once and builds the input format and the `Resample` step from it (the fix for #204). `open()` rebuilds `Rt` at a new rate but keeps the running input stream and its queue. Input at 48 kHz, output switched from 48 to 44.1 kHz: takes play about 8.8 % slow and low, and the input queue overflows.

**Fix:** when `open()` changes `rt.sr` while an input stream runs, stop and restart the input, or update the resampler's step.

### - [x] 1052. Sound card input never comes back after its device is unplugged (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), unproven:** Test `engine::audio_problem_tests::missing_audio_devices_are_reported` fails without the closing of a lost input, but nothing shows it opening again: the try every 3 seconds (src/app.rs:7181) can be taken out with the whole suite passing. It needs the try-out with a USB microphone unplugged and plugged in again, or a test of the retry rule.
- **Validation 2026-12-30 (separate reviewer), unproven:** The closing of a lost input (`engine::audio_problem_tests::missing_audio_devices_are_reported`) and the try every 3 seconds (`app::app_tests::a_lost_input_is_tried_again`) are each checked to fail with their part taken out, but both use stand-ins: that the system reports an unplugged microphone as an error `stream_gone` knows, and that the real input opens again, was only read. Needs the 1052 try-out in docs/TRY-OUTS.md: unplug a USB microphone, plug it in again and record.
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. An input stream that ends is flagged and closed in `take_problems`, as an output is, so the app opens the input again; one that can't be opened is tried again every 3 seconds, said once. 2026-12-30 16:56 UTC: A test of the try every 3 seconds, with a stand-in for the input.
- **To verify:** `engine::audio_problem_tests::missing_audio_devices_are_reported`, `app::app_tests::a_lost_input_is_tried_again`; the try-out with a USB microphone in docs/TRY-OUTS.md

`src/engine.rs:6847`: The input stream's error handler only adds a message, so `input_stream` stays set and `input_open()` keeps saying true. `audio_input_tick` therefore never opens it again; the output has `output_lost` for this. Example: An armed audio track records from a USB microphone, which is unplugged and plugged in again. The input stays dead, and every later take is silent or empty until the track is disarmed so that the input closes, or the input is chosen again in Settings.

**Fix:** Flag a lost input in the handler, drop `input_stream` in `take_problems` and let the app reopen it.

### - [x] 1334. On Linux, a stereo input can be recorded as mono when the input's default rate differs from the output's (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), unproven:** Test `engine::playback_tests::a_sound_card_is_opened_as_it_can_be` shows that the default channel count and a playable format are chosen (checked to fail with that rule taken out), and by reading both `open` and `start_input` use it. The test calls `stream_config` itself: no card was opened. Needs a try-out with such a card on Linux (row in docs/TRY-OUTS.md).
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. `stream_config` picks the setup: as many channels as the default has, else the default itself, converted
- **To verify:** `playback_tests::a_sound_card_is_opened_as_it_can_be`; docs/TRY-OUTS.md has a row for a real card on Linux

`src/engine.rs:7266`: `at_rate` takes the first supported format that matches, and cpal's ALSA list runs from the fewest channels up, so it picks a one-channel setup and `push` copies it to both sides. Its last resort (`at_rate(None)`) can likewise pick an 8-bit format that the `match` below refuses, though the default format with conversion would work. Example: The output card runs at 44.1 kHz only, and the input's default is stereo at 48 kHz but it also offers 1 to 2 channels at 44.1 kHz. The input opens with one channel, so a stereo recording has the same sound left and right.

**Fix:** Among the matching formats, ask for the default's channel count and a sample format the `match` handles, and otherwise keep the default.

### - [x] 1335. On Linux, a sound card whose best format is 24-bit gives no sound at all, and can't be recorded from. cpal's ALSA default ranks I24 above I16, but `open` and `start_input` (line 7312) have no arm for it and return an error without trying another format (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), unproven:** Test `engine::playback_tests::a_sound_card_is_opened_as_it_can_be` shows that 24-bit, 32-bit unsigned, 8-bit and 64-bit formats are chosen and converted there and back (checked to fail with that rule taken out), and by reading both `open` and `start_input` use it. The test calls `stream_config` itself: no card was opened. Needs a try-out with such a card on Linux (row in docs/TRY-OUTS.md).
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. 24-bit, 32-bit unsigned and 8-bit formats are played and recorded, input and output from one list (`FORMATS`, `with_format`); a default outside it gives way to the best format the card has
- **To verify:** `playback_tests::a_sound_card_is_opened_as_it_can_be` (each format there and back too); docs/TRY-OUTS.md has a row for a real card on Linux

`src/engine.rs:7590`: The input also refuses F64, which the output takes. Example: Pick an ALSA hardware output that offers S16 and S24_LE but not S32 or float. The default comes back as I24, `open` fails with 'unsupported sample format', and AbleCraft says to connect speakers and retries every 3 seconds, although 16-bit would have played.

**Fix:** Handle `cpal::I24` (and F64 on the input), or choose the best supported format among those handled.

### - [x] 1416. In a 5.1 Set, Bounce to New Track and Paste Bounced Audio put the clip on a track without the Surround Panner, so it comes from the front pair (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 03:53 UTC, commit `79b99495` (Cycle 16 validation)
- **Fixed:** 2026-12-31 04:49 UTC. Bounce to New Track copies the Surround Panner with its automation and the clip's envelopes for it, under new ids. Paste Bounced Audio goes to a track that has its own place, so it says the panner stayed behind
- **To verify:** `picks_tests::a_bounce_keeps_its_place_in_the_room`

`src/app.rs:6264`: Since #1337 the render is rightly the plain sound, but only Freeze, Bounce Track in Place and Flatten keep the panner. The new track doesn't take the volume, pan or sends either, so this may be as wanted. Example: Main Out is 5.1 and a track is panned to the back; Bounce to New Track on one of its clips: the bounced clip plays from the front speakers. Found by reading, not tried.

**Fix:** Copy the track's Surround Panner (with a new id) to the new track in bounce_to_new_track, or say in the notice that it was left behind.

### - [x] 1420. The follow action "Any" is not random: with 2, 4, 5, 8 or 10 clips on a track it picks the clip that is already playing, every time (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:05 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. The seed of Any and Other is mixed (`mix32` of the beat's bits and the slot). Looked for other picks made of a beat in the engine: none
- **To verify:** `playback_tests::any_and_other_go_to_every_clip` (every pair of clips comes, played through the engine)

`src/engine.rs:4535`: "Other" steps through a fixed cycle. The seed passed to `follow_slot` is `started_at * 1000 + slot` and is used as `seed % n`; clips start on whole beats, so the first part is a multiple of 1000 and drops out. Example: A track has four 1-bar clips in slots 0 to 3, each with follow action Any. Clip 2 starts at beat 8, so the seed is 8002 and 8002 % 4 = 2: clip 2 is launched again, at every bar for good. With three clips and Other, the track always plays 0, 1, 2, 0, 1, 2.

**Fix:** Mix the seed first, e.g. `mix32(ps.started_at.to_bits() ^ ps.slot as u64)`, and test that Any reaches every clip.

### - [x] 1421. A note still hangs when the key zone of a MIDI effect rack's chain is edited while the key is held, so the fix for #1065 does not work in the app (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:05 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. `chains_rt` gives each chain of a rack (and each of a kit's returns) what it had in hand - the held notes and the Delay Compensation line - found by its devices, not by its place
- **To verify:** `note_tests::an_edited_rack_chain_still_lets_its_notes_end` (through `rt.sync`: the zone, a chain put before it, two swapped)

`src/engine.rs:6135`: `chain_rt` makes a new `ChainRt` with `let_in: 0` at every sync, and only `lag` and `lag_pos` are carried over (line 6387). The zone edit itself is a sync, so the record of held pitches is gone when the note-off comes. The #1065 test changes `zone.key_lo` on the running chain directly and never syncs. Example: A chain with keys 48 to 72 holds a Pitch effect, followed by a synth. Hold key 50 and drag the zone's low end to 60: the sync resets `let_in` to 0. On release, `zone` is false and `let_in & bit` is 0, so the note-off is dropped and the synth's note sounds until Stop.

**Fix:** Carry `let_in` over from the old chain, matched by the chain and not by its place, and test through `rt.sync`.

### - [x] 1422. On a card opened as 24-bit (the formats added for #1335), a sample at +1.0 is sent out as full negative scale, a loud crack (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:05 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. Every sample to the card goes through `card_sample`, held to -1 up to just under 1
- **To verify:** `playback_tests::full_scale_stays_on_its_side_in_every_format`; on a 24-bit card: `docs/TRY-OUTS.md`

`src/engine.rs:7901`: `T::from_sample(v)` uses dasp's f32 to I24 conversion, `I24::new_unchecked((s * 8388608.0) as i32)`, which gives 8388608 for 1.0, one past the largest 24-bit value. The mix is clamped to exactly 1.0, and Main, cue and Ext. Out are then added together with no clamp at all; U24 goes through the same conversion. Example: On Linux with an S24_LE output, the Main goes over 0 dB. Each clipped positive peak is written as 0x00800000, which the card reads as -8388608, so every positive clip jumps from full positive to full negative. The existing test only tries 0.5.

**Fix:** Clamp `v` just before the conversion to -1.0 up to just under 1.0 (8388607/8388608), and test every format at 1.0 and above.

### - [x] 1423. Freeze or Bounce Track in Place turns a deactivated session clip into silence, and Bounce then replaces the original with it (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:05 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. `render_session_clip` renders the clip switched on; the finished clip keeps its switch. The same was wrong for an Arrangement clip bounced to a new track or pasted as bounced audio (`bounce_piece`). Consolidate leaves a deactivated clip silent on purpose: it renders what is heard
- **To verify:** `picks_tests::a_render_has_the_whole_clip_on_or_off`

`src/engine.rs:8294`: `render_session_clip` puts the clip into an arrangement as it is, and `play_part` skips arrangement clips whose `active` is false (line 5535). `freeze_track` renders every filled slot, deactivated ones too, and the new clip stays marked as deactivated, so nothing shows that its sound is gone. Example: A MIDI track has two session clips, one deactivated for later. Bounce Track in Place writes a silent WAV for that one and drops its notes. Activated and launched later, it plays nothing. On a frozen track the same happens until it is unfrozen.

**Fix:** Set `clip.active = true` on the copy that is rendered; the finished clip keeps its own switch from `rendered_clip`.

### - [x] 1424. Freezing or bouncing a session clip that doesn't loop cuts it off when its End marker lies past its loop end (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:05 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. `render_session_clip` renders `once_len`: from the Start marker to the End marker
- **To verify:** `picks_tests::a_render_has_the_whole_clip_on_or_off` (End past the loop's end and before it, with and without a Start marker)

`src/engine.rs:8290`: `render_session_clip` takes `clip.length`, the loop end, as the clip's length. Launched in the Session, the same clip plays from its Start marker to `clip_end`, which is the End marker (`clip_stops_at`, line 3027). Example: A clip has Loop off, a loop end at beat 4 and its End marker at beat 8. Launched, it plays 8 beats. Freeze renders an `ArrClip` of 4 beats, so the frozen clip stops after beat 4 with only the effects' tail. Bounce in Place makes that permanent.

**Fix:** For a clip that doesn't loop, use `clip_end(&clip)` less the start marker, and test with an End marker past the length.

### - [x] 1425. A hosted instrument inside a rack keeps its note sounding for good when the rack is switched off while the note is held (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:05 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. `silence_stopped` lets a hosted device go of its notes when it stops running: the rack or the device off, its chain muted or left out by Solo
- **To verify:** `note_tests::a_hosted_instrument_in_a_rack_lets_go_when_it_stops`

`src/engine.rs:6261`: On the switch, `all_notes_off` goes to the rack's own placeholder plug-in, not to the instruments in its chains. `silence_stopped` resets the built-in ones but skips hosted plug-ins, and a switched-off rack is not processed, so the note-off never gets there. Example: An Instrument Rack holds a VST3 synth. Hold a key, switch the rack off, let the key go, then switch the rack on again: the synth goes on with the held note, and only Stop ends it.

**Fix:** When a rack goes off, call `DevRt::notes_off` on it (it walks the chains), or do so in `silence_stopped` for hosted instruments that stop running.

### - [x] 1426. In a 5.1 Set, a track that takes its sound from Main or Resampling gets nothing from tracks with a Surround Panner (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:05 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. What Main plays is kept for monitoring after the panned tracks have their delay and volume, folded down as the stereo output has them (`fold_down`)
- **To verify:** `playback_tests::resampling_hears_the_surround_tracks` (Resampling and Main; behind, and in front)

`src/engine.rs:5066`: `prev_master` is copied from `master_buf` before the six channels are folded down (line 5204), and panned tracks are only in `sur_buf` at that point. Example: Main Out is 5.1 and the drums have a Surround Panner. An armed audio track with its input on Resampling, or one monitoring Main, records the Set without the drums, although they are heard on the speakers and in the stereo fold-down.

**Fix:** With `song.surround` on, fill `prev_master` with the stereo fold-down of `sur_buf` and `master_buf`, before the click and the preview are added.

### - [x] 1427. A group's exported stem plays the tracks inside it that are muted in the Set (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:05 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. A track muted inside an exported group stays muted, a muted group in it too. A muted track's own stem has its sound (said in `docs/10-files.md`)
- **To verify:** `playback_tests::a_groups_stem_keeps_its_mutes`

`src/engine.rs:8158`: `stem_song` sets `o.mute = !keep` on every track, and for a group `keep` is true for all tracks inside it, so their own mute is taken off. A muted track's own stem is sounded the same way. Example: A Drums group holds a muted alternative snare. Export with "Main mix and each track": the snare is not in Main.wav, but it plays in the Drums group's file, so that stem differs from what the group sounds like in the Set.

**Fix:** For the tracks inside an exported group keep their mute (`o.mute = !keep || (k != ti && song.tracks[k].mute)` for descendants), and decide and document what a muted track's own stem holds.
