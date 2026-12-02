# craft-audio-dsp (vendored, modified)

A copy of `crates/audio-dsp` from **craft-libs** (storytold/craft-libs) at commit
`6c7484457b6a65b8f7103bc3415ff5b43f4c415b` (2026-11-29), © the ArtCraft Team and the craft-libs
contributors, with code from FilmCraft and SoundCraft (see `NOTICE`), licensed MIT OR Apache-2.0
(`LICENSE-MIT`, `LICENSE-APACHE`). The same change AudioCraft made to its copy at `1f5cb949`.

Changes made for AbleCraft (2026-11-29):

- `Cargo.toml`: the workspace-inherited fields are written out (this copy is outside the
  craft-libs workspace); the workspace lints and the `craft-testkit` dev-dependency are left out,
  so the crate's own tests do not build here (they run in craft-libs itself).
- `src/lib.rs`: `mod fft` is public (`pub mod fft`), so AbleCraft's FFT users (spectrum display,
  convolution reverb, spectral effects, stem separation, audio-to-MIDI) use this FFT instead of
  rustfft.
- `src/fft.rs`: `Fft::size` is available outside tests.

Nothing else is changed. If craft-libs makes `fft` public upstream, AbleCraft can depend on
`vendor/craft-libs/crates/audio-dsp` directly and drop this copy.
