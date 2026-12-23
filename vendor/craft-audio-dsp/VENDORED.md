# craft-audio-dsp (vendored, modified)

A copy of `crates/audio-dsp` from **craft-libs** (storytold/craft-libs) at commit
`511f4e87a8496798bc666d0bc806b09ba6c2ec20` (2026-12-23, the commit `vendor/craft-libs` is pinned
at; upstream's `crates/audio-dsp` is unchanged since `0f80623`, 2026-12-22; first copied at `6c7484457b6a65b8f7103bc3415ff5b43f4c415b`, 2026-11-29), © the ArtCraft Team
and the craft-libs contributors, with code from FilmCraft and SoundCraft (see `NOTICE`), licensed
MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`). The same change AudioCraft made to its copy
at `1f5cb949`. To bring it up to a new pin: copy `src/` and `NOTICE` from
`vendor/craft-libs/crates/audio-dsp`, then make the two source changes below again (`diff -r
--strip-trailing-cr` against upstream's `src` then shows exactly those two lines).

Changes made for AbleCraft (2026-11-29, made again at `0f80623` on 2026-12-22; checked at `511f4e8`
on 2026-12-23: the copy's `src` differs from upstream's in exactly these):

- `Cargo.toml`: the workspace-inherited fields are written out (this copy is outside the
  craft-libs workspace); the workspace lints and the `craft-testkit` dev-dependency are left out,
  so the crate's own tests do not build here (they run in craft-libs itself).
- `src/lib.rs`: `mod fft` is public (`pub mod fft`), so AbleCraft's FFT users (spectrum display,
  convolution reverb, spectral effects, stem separation, audio-to-MIDI) use this FFT instead of
  rustfft.
- `src/fft.rs`: `Fft::size` is available outside tests.

Nothing else is changed. If craft-libs makes `fft` public upstream, AbleCraft can depend on
`vendor/craft-libs/crates/audio-dsp` directly and drop this copy.
