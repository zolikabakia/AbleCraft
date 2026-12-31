# Files, Import and Export

## Sets

A **Set** (`.ablecraft`) is one song: tracks, clips, devices, mixer, arrangement, scenes and
settings. **File > Save** (Ctrl+S) / **Save As** (Ctrl+Shift+S). Audio stays in its own files;
recordings, renders, slices and consolidations go into `Samples/...` beside the Set.

- **Autosave** keeps unsaved work (Settings > File & Folder) and offers it back after a crash.
- **File > Manage Files** lists every file the Set uses and finds missing ones by name in the
  Set's folder and your Places; **Collect All and Save** copies everything beside the Set.
- **File > Export Portable Set** saves a copy that plays on a computer without your plug-ins:
  every track with a plug-in is frozen to audio and every sample is copied beside it. Plug-ins
  on return tracks, groups, Main and tracks without clips (live input, another track's sound)
  can't be frozen; when there are any, AbleCraft asks first and names them - they stay in the copy
  and are missing where they aren't installed.
- **Templates** (browser > Templates) start a new Set from a layout; any track can be saved as
  the default for new tracks.

## Opening other programs' files

- **Live Sets** (`.als`): tracks, clips (notes, loops, warp markers), devices with their settings
  where AbleCraft has the same kind of device, racks with their chains (levels, key and velocity
  zones) and macro mappings, drum racks' pads with their levels, choke groups and effects,
  Samplers with a zone for each of their samples (as a Multi Sampler), automation, scenes, groups
  and returns. Max devices come in as
  AbleCraft's own Envelope Follower, Expression Control or LFO where it has one. What can't come
  in is listed after opening.
- **Rack presets** (`.adg`, `.adv`) from a Places folder (or dropped in from the desktop): a
  drum rack becomes a Drum Kit with its pads' samples, levels and effects; an instrument, audio or MIDI effect rack becomes a
  Rack with each of its chains and the devices AbleCraft has a version of (the others are
  named in a message); a single device's preset becomes AbleCraft's version of it. An audio
  effect or a rack of them can go on audio tracks and groups too.
- **Sampled instruments** (`.sfz`, the format most free multi-sampled libraries use) load as one
  Multi Sampler, a zone per sample, each playing its own keys and velocities from its own root
  key (the sample file's own where the instrument says so), level, pan and tuning (they are
  listed inside the Multi Sampler in the browser). What only a release, a legato transition or a
  controller would play is left out.
- **MIDI files** (`.mid`): **File > Import MIDI File** or drop one on the window; each part
  becomes a new MIDI track.
- **Audio**: WAV, AIFF, FLAC, MP3, OGG and M4A / ALAC can be dropped anywhere.
- **Tunings**: Scala `.scl` files in a Places folder appear under Tunings.

## Export

**File > Export Audio** (Ctrl+Shift+R):

- **Render**: the whole song or the loop region; a tail for echoes and reverbs.
- **Format**, at 44.1-96 kHz, with optional normalize:
  - Lossless: **WAV** or **AIFF** (16 / 24 / 32-bit float), **FLAC** or **Apple Lossless**
    (M4A) (16 / 24).
  - Smaller files with a bit rate: **AAC** (M4A, the usual choice for phones and streaming) or
    **Ogg Vorbis**, at 128-320 kbps, or **MP3**, at 192-320 kbps. MP3 is made at 44.1 or 48 kHz:
    88.2 and 96 kHz give those, and like every MP3 the file starts with a few hundredths of a
    second of silence.
  - The format you used last is picked next time.
- When a device or plug-in crashes, gives broken sound or doesn't load while the file is made, the
  message names it and its track: the file is there, without that part. (`ablecraft --export` ends with an error code
  then.) Freeze, Bounce and Consolidate leave the track as it was.
- **Tracks**: the Main mix alone, or **Main mix and each track** - a folder gets Main plus one
  file per track, all the same length so they line up (a track plays with the groups it goes
  through; returns and Main's devices are left out). A track that is muted has its sound in its own
  file; a group's file leaves out the tracks muted inside it, as you hear the group.

**Export MIDI Clip** (a clip's right-click menu) writes a `.mid` file.
