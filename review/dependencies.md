# Code review findings: Dependencies

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(148).md`](../ISSUES(148).md).

### - [x] 10. Dependencies: one advisory to fix, some to watch (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:51 UTC, commit `044252c`
- **Fixed:** 2026-12-04 18:45 UTC, on top of commit `f9c1368` (not yet committed). `url` 2.5.9 (RUSTSEC-2026-0592) with `form_urlencoded` 1.2.3, which it needs, and `pin-project-lite` 0.2.19 (0.2.17 and 0.2.18 are yanked) are in `vendor/crates/` with cargo's checksums, each download checked against the crates.io index's SHA-256, and in `Cargo.lock`; the build stays offline. Left: the "unmaintained" notices for `chrono` (used by AbleCraft and the vendored craft-libs) and `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive` (through winit's and egui's Linux code) - no direct replacement. To be verified by the next CI `cargo audit`.
- **Fixed:** 2026-12-04 21:10 UTC, on top of commit `070cadc` (not yet committed). The five "unmaintained" notices left on the fix list (chrono, ttf-parser, zbus_names, zvariant, zvariant_derive) are already at their newest versions and come in through craft-libs, winit and accesskit; they are recorded as accepted, each with its reason, in `.cargo/audit.toml` (by advisory id, so any new advisory still shows). Look again when those libraries are updated. To be verified by the next CI `cargo audit`.

From cargo audit (the issue "Automated review: fix list (main)" keeps this current):

- **`url` 2.5.8, RUSTSEC-2026-0592:** a stack overflow in `Url::origin()` on nested `blob:` URLs.
  It comes in through `eframe` -> `egui-winit` -> `webbrowser` (opening links), so AbleCraft
  only meets it with URLs it opens itself. **Fix:** `cargo update -p url --precise 2.5.9`, then
  re-vendor (`cargo vendor` into `vendor/crates`, as the vendoring notes describe) and build with
  `--offline --locked`.
- **`pin-project-lite` 0.2.17 is yanked:** `cargo update -p pin-project-lite` with the same re-vendor.
- **Unmaintained** (`chrono`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive`): all come
  in through other libraries. Nothing to do now; replace them if their parent crates do.
