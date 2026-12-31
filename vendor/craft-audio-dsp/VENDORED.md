# craft-audio-dsp-fft (vendored, modified): craft-libs' audio-dsp, kept only for its FFT

A copy of `crates/audio-dsp` from **craft-libs** (storytold/craft-libs) at commit
`1de28a0848355c4c7a7ba0b669bb9d325e2f234a` (2026-12-31, the commit `vendor/craft-libs` is pinned
at; since `0f80623`, 2026-12-22, upstream's `crates/audio-dsp` changed only in tests and lint lines; first copied at
`6c7484457b6a65b8f7103bc3415ff5b43f4c415b`, 2026-11-29), © the ArtCraft Team and the craft-libs
contributors, with code from FilmCraft and SoundCraft (see `NOTICE`), licensed MIT OR Apache-2.0
(`LICENSE-MIT`, `LICENSE-APACHE`).

**What it is for (since 2026-12-23):** only the FFT. Everything else AbleCraft takes from
craft-audio-dsp - the filters, the effects, the helpers - comes from the upstream crate itself,
`vendor/craft-libs/crates/audio-dsp` (in AbleCraft's `Cargo.toml` as `craft-audio-dsp`, and in
`vendor/soundcraft-dsp`'s). This copy is in AbleCraft's `Cargo.toml` as `craft-audio-dsp-fft`, and
only `src/fft.rs` uses it.

To bring it up to a new pin: copy `src/` and `NOTICE` from `vendor/craft-libs/crates/audio-dsp`,
then make the one source change below again (`diff -r --strip-trailing-cr` against upstream's
`src` then shows exactly that line).

Changes made for AbleCraft:

- `Cargo.toml`: the package is named `craft-audio-dsp-fft` (so it can sit beside the upstream
  `craft-audio-dsp` in one build: two path packages of one name and version can't); the
  workspace-inherited fields are written out (this copy is outside the craft-libs workspace); the
  workspace lints and the `craft-testkit` dev-dependency are left out, so the crate's own tests do
  not build here (they run in craft-libs itself).
- `src/lib.rs`: `pub(crate) mod fft;` is `pub mod fft;`, so AbleCraft's FFT users (spectrum display,
  convolution reverb, spectral effects, stem separation, audio-to-MIDI) use this FFT.

Nothing else is changed (until 2026-12-23 `Fft::size` was also made available outside tests;
AbleCraft now keeps the size itself). If craft-libs makes `fft` public upstream - that same one
line in `crates/audio-dsp/src/lib.rs` - AbleCraft can use the upstream crate for the FFT too and
drop this copy.
