# Devices: what is missing, and what doesn't look like the original yet

Written 2026-12-10 at the person's request ("make a list of effects that are missing or aren't
recreated accordingly"). AbleCraft's devices are its own designs with their own names; the
original's device a counterpart stands in for is named here only so the list can be checked.
Nothing here was taken from the original's files: the "look" column is judged from what
AbleCraft draws (a device with a display of its own, or only a grid of knobs) and from the
person's pictures.

Every device now shows its output left and right in a strip at its right edge (red above
0 dB, with a clip light), and devices can be dragged along the chain by their title bar.

## Missing: no counterpart yet

| The original's device | What it does | Nearest in AbleCraft |
|---|---|---|
| Re-Enveloper | splits the sound into bands and reshapes each band's envelope | none (Transient Shaper is single-band) |
| Hybrid Reverb | a convolution reverb and an algorithmic one, blended and routed | Dual Reverb and Convolution Reverb, separately |
| Roar | a multi-stage saturator with its own filters, routing and feedback | Multi Drive (fewer stages, no routing) |
| Shifter (pitch mode) | pitch shifting with a window and delay | Frequency Shifter only shifts frequency |
| Meld | a two-engine MPE synth with a scale-aware oscillator set | none |
| Drift | a light subtractive synth with a "drift" amount | Subtractive Synth (no drift amount) |
| Variations / macro snapshots on racks | stored macro settings recalled per rack | Rack has macros, no snapshots |

## There, but still a plain grid of knobs (no display of its own)

These work, but their panels are generic: a knob for each setting and no picture of what the
device does - unlike the original's, which each draw their own curve, meter or object.

- **Instruments:** Duo Synth (oscillators, filter and envelope pictures), FM Synth (operators and
  their routing), Wavetable Synth (the wavetable and its position), Electric Piano, Mallet
  Physics, String Physics, Multi Sampler's zone view is there but not the original's.
- **Granular instruments:** Grain Player and Grain Cloud show the sample and the grains on it;
  Grain Stream and Grain Studio have panels of their own - none of them yet looks like the
  original's granular instrument (its large sample view with the grain cloud, position and
  spray drawn over it, its scale and voice sections). The person: "the granulators aren't
  looking like the originals at all". The person's own AudioCraft granulator could be brought
  in as it is once reading the AudioCraft folder is allowed.
- **Dynamics:** Bus Compressor (its gain-reduction needle), Three-Band Dynamics (the three bands
  with their thresholds and levels), Saturating Limiter, Transient Shaper, Pump.
- **Drive and colour:** Amp Sim, Speaker Cabinet, Overdrive, Pedal, Tube Drive (its tube
  curve), Multi Drive, Erode, Vinyl, Band Shaper.
- **Time and pitch:** Triple Filter Delay (its three lines), Granular Delay (its X-Y pad),
  Stutter Repeat, Looper (its big transport and loop picture), Frequency Shifter, Pitch Correct.
- **Spectral:** Spectral Blur, Spectral Resonator, Spectral Delay (their spectrum pictures).
- **Space and others:** Convolution Reverb (the impulse's picture), Dual Reverb, Resonators,
  Resonant Body (its object picture), Stereo Widener, Vocoder (its bands), Auto Wah, Tone EQ,
  Three-Band EQ.

## Done to match the person's picture

- **Drum Bus** (2026-12-10): laid out as in the picture - Drive with its Soft / Medium / Hard
  curve (new), Trim and Comp; Crunch, Damp and Transients; Boom, its pitch and decay; and a dark
  meter panel with the Boom's level (Bass), the output left and right (Out, red above 0 dB) with
  an arrow that sets the output gain, and Dry/Wet. Not yet there: tuning the Boom to a note
  (the picture's note button) and listening to the Boom alone (its headphones button).
