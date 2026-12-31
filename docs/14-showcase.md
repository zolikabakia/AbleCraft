# The Feature Showcase

**Help > Open Feature Showcase** opens a Set made to show off most of AbleCraft. (The same Set
is in `demo/AbleCraft Feature Showcase.ablecraft`; `ablecraft --make-demo DIR` writes a fresh
copy, with its samples beside it.) Everything in it is made from AbleCraft's own sounds. **Hover any track's name**: the
Info View says what that track demonstrates.

## Listening

- **Arrangement View** (Tab): press Space for a three-minute song in eight sections (the
  locators): **Intro** (the layered pad, chords and Rhodes), **Groove** (drums and bass come in,
  then the pluck), **Build** (the sampled kit, the pumping pad, stabs and bells; a drum fill),
  **Drop** (everything, with the synthesized loop), **Breakdown** (pad, Rhodes, bells and
  chords alone), **Build 2**, **Drop 2** and an **Outro** that fades out. Watch the tempo in the
  control bar: the Main track's **Song Tempo** lane rises from 120 to 124 through each build and
  eases to 116 at the end; the bass filter and the keys' volume are drawn as automation too.
- **Session View**: launch the scenes Intro, Build, Main and Peak in any order. **Peak** has its
  own tempo (124). The drum Fill clip has a **follow action**: after one play it goes back to the
  previous clip.

## Track by track

| Track | What it shows |
|---|---|
| 1 Drums | The Drum Synth (a drum per note) and a Compressor; a follow action on the Fill. |
| 2 Bass | Subtractive Synth, Saturator, Auto Filter with a synced LFO; automation opens the filter. |
| 3 Keys | Pad chords with Chorus; a volume swell drawn as automation. |
| 4 Pluck | A lead through a ping-pong Tempo Echo, sent to both returns. |
| 5 Loop | An audio loop AbleCraft synthesized, warped to the tempo, through a Frequency Shifter and an Auto Wah. Try **Slice to New MIDI Track** and **Convert Drums** on it. |
| Keys Group | A group track holding the next two. |
| 6 Rhodes | Electric Piano chords strummed by the **Strum** MIDI effect, with Chorus. |
| 7 FM Bells | Held chords turned into an **Arpeggiator** line, loosened by **Humanize**, on the FM Synth, in a **Convolution Reverb** room. |
| 8 Layers | An **instrument rack** of three chains (Electric Piano, String Physics, Wavetable) with its **Chain Mixer** open: the chains stand beside the track as columns. |
| 9 Kit | A **Drum Kit** of sampled hits from the Core Library; hats thinned by **Note Chance**; a **Transient Shaper** adds snap. |
| 10 Pump Pad | A Wavetable pad that breathes with **Pump**, through an Auto Filter running its Warm **circuit** with Drive. |
| A Reverb, B Delay | Return tracks fed by the sends. |
| Main | EQ, Maximizer and Spectrum on the whole mix; the Song Tempo lane. |

## Things to try

1. Open **8 Layers**' Chain Mixer columns and solo one chain.
2. Drop any audio file on **7 FM Bells**' Convolution Reverb (the Impulse Response box) to put
   the bells in that space.
3. Select **5 Loop**'s clip and press **Ctrl+U**: its hits snap to the grid.
4. Turn on **Options > Settings > Audio > Performance > Processing threads: 1** and watch the CPU
   meter, then back to Automatic.
5. **File > Export Audio > Main mix and each track** to get every track as its own file.
