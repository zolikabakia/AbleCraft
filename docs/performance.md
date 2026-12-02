# AbleCraft performance

Measured with `ablecraft --bench`. The audio is rendered offline (as fast as the computer can), so a
higher "times realtime" means more headroom for bigger Sets and smaller audio buffers.

Set: the demo song plus eight synth layers, 13 tracks and 83 devices in all, each layer through eight effects (Auto Filter with a circuit, Transient Shaper, Auto Wah, Frequency Shifter, Chorus, Pump, Convolution Reverb, Room Reverb); the layers play for eight bars, then rest. 30 s of audio at 48 kHz, best of three. Computer: 32 logical cores.

## Whole Set, one optimization at a time

| Setting | Threads | ms per second of audio | Times realtime | Speed-up vs before |
|---|---|---|---|---|
| Before: every optimization off | 1 | 215.0 | 5x | 1.00x |
| + effects' slow maths every 16 samples | 1 | 194.2 | 5x | 1.11x |
| + tiny numbers flushed to zero | 1 | 156.4 | 6x | 1.37x |
| + silent effects rest | 1 | 108.5 | 9x | 1.98x |
| + tracks shared over threads (after) | 8 | 43.7 | 23x | 4.92x |

## Newer effects alone: slow maths every sample (before) vs every 16 samples (after)

| Effect | ns per sample before | ns per sample after | Speed-up |
|---|---|---|---|
| Transient Shaper | 11.3 | 3.8 | 2.99x |
| Auto Wah | 19.2 | 7.4 | 2.60x |
| Pump | 27.6 | 2.9 | 9.40x |
| Frequency Shifter | 16.7 | 11.6 | 1.44x |

## Threads

The same Set with every optimization on, by the number of threads that process tracks.

| Threads | ms per second of audio | Times realtime | Speed-up vs 1 thread |
|---|---|---|---|
| 1 | 111.2 | 9x | 1.00x |
| 2 | 73.9 | 14x | 1.50x |
| 4 | 50.8 | 20x | 2.19x |
| 8 | 43.1 | 23x | 2.58x |
| 12 | 46.1 | 22x | 2.41x |
| 16 | 49.7 | 20x | 2.23x |
| 24 | 54.8 | 18x | 2.03x |
| 32 | 61.1 | 16x | 1.82x |

## A Set with groups, sidechains and track-to-track audio

The same Set with its layers in two groups, four of them sidechained from the drums, and a track taking its audio from another (16 tracks). Such Sets are now shared out in waves (each track waits only for the tracks it needs).

| Setting | Threads | ms per second of audio | Speed-up |
|---|---|---|---|
| 1 thread (before: such Sets were always processed one track at a time) | 1 | 125.0 | 1.00x |
| shared out in waves (after) | 8 | 83.9 | 1.49x |

Notes: "silent effects rest" helps most in Sets where many tracks are quiet at any moment. Tracks are shared over threads in waves: each wave holds tracks that don't wait on one another (a group waits for its members, a sidechained track for its key), so the gain grows with the number of busy tracks and shrinks with long chains of dependencies; one track's chain always runs on one thread, so threads beyond the number of busy tracks don't help (Automatic therefore stops at 8). Denormal flushing matters most while reverb and filter tails fade out. Results vary from run to run when other programs are busy.
