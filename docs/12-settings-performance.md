# Settings and Performance

**Options > Settings** (Ctrl+,) has these tabs:

| Tab | What is there |
|---|---|
| Display & Input | Zoom (interface size), the Info View, following the playhead, the length of new MIDI clips, and **Graphics** (see below). |
| Audio | Output and input devices, sample rate, latency, Driver Error Compensation, a test tone, and **Performance** (see below). |
| Link, Tempo & MIDI | MIDI inputs and outputs, clock sync, Network Sync with other copies of AbleCraft. |
| File & Folder | Where autosaves, the Core Library and the User Library live; undo steps. |
| Theme & Colors | 25 themes, brightness, colour intensity. |
| Plug-Ins | Plug-in folders, the standard folders on / off, Rescan. |
| Record, Warp & Launch | Defaults for recording, warping and launching clips. |

## Graphics (hardware acceleration)

AbleCraft draws its window on the graphics card. **Display & Input > Graphics** chooses how:

- **OpenGL** - works almost everywhere (the default).
- **DirectX / Vulkan / Metal** - through wgpu, the system's newest graphics interface (DirectX 12
  or Vulkan on Windows, Metal on a Mac, Vulkan on Linux). It can be smoother on some cards.

The choice takes effect at the next start. To try one for a single run, start AbleCraft with
the environment variable `ABLECRAFT_GRAPHICS=wgpu` (or `=opengl`).

## Performance

**Audio > Performance**:

- **Processing threads** (Automatic, or 1 up to the computer's cores): tracks' instruments and
  effects run on several processor cores at once. Automatic uses one less than the computer's
  cores, at most 8 - more rarely help, since one track's chain always runs on one core and a Set
  has only so many busy tracks (the benchmark's thread table shows where it stops helping on
  your computer). Tracks are shared out in **waves**: each wave holds tracks that don't wait on
  one another, so a group waits for its members, a sidechained track for its key and a track for
  the one it takes audio from - and everything else runs side by side. The result is exactly the
  same as on one thread.
- **Silent effects rest**: an effect that has had silence in and out for a few moments (its
  reverb or echo tail has died away) is skipped until sound comes again. The Looper, signal
  generators, Vinyl, the External Audio Effect, sidechained effects and plug-ins always run.
- **Treat tiny numbers as zero**: very small values left by fading tails are flushed to zero;
  processors handle them many times slower than ordinary numbers.

The newer effects (Transient Shaper, Auto Wah, Pump, Frequency Shifter) also work out their
slowest maths every 16 samples instead of every sample.

### How much they help

`ablecraft --bench` renders a heavy Set with the optimizations off and then on one by one, and
measures the newer effects alone, the speed by number of threads, and a Set full of groups and
sidechains. The latest results are in **Measured Performance** (`performance.md`); on the
development computer the heavy Set went from 300.7 to 61.1 ms of work per second of audio (4.9
times faster), the grouped and sidechained Set ran 2.1 times faster shared out in waves than on
one thread, and the Pump alone was 9.6 times faster.

### What each device costs

`ablecraft --profile` measures every device alone and lists them heaviest first (**Device
Costs**, `device-profile.md`). To measure only a few, name their kinds (the Device Reference
lists each device's kind):
`ABLECRAFT_PROFILE_ONLY=epiano,fm_synth ablecraft --profile`. Two rounds of optimization
guided by it made, for example, the Mallet Physics 21 times cheaper, the Convolution Reverb
and the Electric Piano about twice as cheap, and the Kick Synth 2.8 times cheaper.

### Edits don't make the sound wait

When you add a device, load a plug-in or drop samples on an instrument, the new devices are
built (the plug-in loaded, a Cycle Blend's sources analysed, a rack's chains made) before the
audio engine is touched; the engine then only swaps them in, a moment's work. So adding a heavy
device while the song plays doesn't make the sound stutter.

The meters, the position, the playing clips and the CPU load go the other way without a lock:
the audio engine writes them after each block where the screen can read them at any time, so
the screen never holds the sound up to draw them, and the sound never holds the screen up.

### Other work spread over the cores

Besides playback, these use several cores at once: exporting **each track as its own file**
(the files are rendered side by side), **Freeze Track** (its session clips render side by
side), loading **sampled instruments** (SFZ samples are read side by side), **Convert Melody to
MIDI** (the pitch analysis), **Show Similar Files** (each candidate file is measured side by
side) and building a **Convolution Reverb**'s response.

### Tips for big Sets

- **Freeze** tracks you are not editing (track menu > Freeze Track).
- Long chains of dependencies (a group inside a group inside a group, sidechains keyed from
  tracks that are themselves sidechained) make more waves, each waiting for the one before.
- A larger audio buffer (in your sound card's settings) gives the engine more room.
