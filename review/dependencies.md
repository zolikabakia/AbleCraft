# Code review findings: Dependencies

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

### - [ ] 10. Dependencies: one advisory to fix, some to watch (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:51 UTC, commit `044252c`

From cargo audit (the issue "Automated review: fix list (main)" keeps this current):

- **`url` 2.5.8, RUSTSEC-2026-0592:** a stack overflow in `Url::origin()` on nested `blob:` URLs.
  It comes in through `eframe` -> `egui-winit` -> `webbrowser` (opening links), so AbleCraft
  only meets it with URLs it opens itself. **Fix:** `cargo update -p url --precise 2.5.9`, then
  re-vendor (`cargo vendor` into `vendor/crates`, as the vendoring notes describe) and build with
  `--offline --locked`.
- **`pin-project-lite` 0.2.17 is yanked:** `cargo update -p pin-project-lite` with the same re-vendor.
- **Unmaintained** (`chrono`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive`): all come
  in through other libraries. Nothing to do now; replace them if their parent crates do.
