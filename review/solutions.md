# Researched solutions for findings that came back

Findings that came back after a fix (or came in with one) sit out one fix run, then go to the
builder with a solution worked out here: the root cause (why the earlier fix missed the case),
the change, the sibling paths it must also cover so the bug can't come back a third time, and the
test that must fail without the fix. Written by a separate reviewer (read-only research, 2026-12-22);
the builder may choose a better way if it finds one, and says why in the finding's Fixed line.
A section is deleted when its finding moves to `FIXED.md`.


## #981 Duplicate Loop changes how a clip envelope sounds when a bent segment runs past the loop end (#665 again)
- **Why the earlier fix missed it:** #665 gave `AutoLane::piece_curve` (model.rs:929) to the *time* edits only: `delete_time_in` (model.rs:3909-3912), `insert_time_in` (3967-3971), `piece_of` (4008-4010), and the tempo lane in `render_audio_range` (editops.rs:941). `duplicate_loop` (model.rs:2116) cuts a clip envelope in its own code and was never moved onto the helper.
- **Root cause:** model.rs:2146-2161. For each linked lane it keeps the points `< e`, pushes `(e, to, 0)`, `(e, from, 0)` (when no point sits on `a`), the copied points `[a, e)` moved by `span`, `(e+span, to, 0)`, then the tail. Every segment that now ends or starts at a new point gets the wrong bend:
  1. the last kept point (any point `< e`, also one before `a`) keeps its full-segment `curve`, but its segment now ends at `e`;
  2. the copied run's first segment (from the `(e, from)` point) gets curve 0, though the original `a..next` was part of a bent segment;
  3. the last copied point keeps its curve, but its segment now ends at `e+span`;
  4. `(e+span, to)` gets curve 0 before the tail (past the clip end, so not heard, but wrong if the clip is later made longer).
  For a positive curve, (1) is exact by accident (`u^k` looks the same from its start), so only a negative bend shows it in the first half; the copied half is wrong for both signs.
- **The change:** one rule. Each new point list is built in order from runs of the original lane, so keep a parallel `orig: Vec<f64>` (the original beat each new point stands for) and, once the list is built, set every point's curve from the original lane:
  ```rust
  /// Bends for a point list cut from `self`: each point's curve, the bend of the original
  /// between the beats the point and the next stand for (0 where a seam runs backwards).
  pub fn rebend(&self, pts: &mut [AutoPoint], orig: &[f64]) {
      for k in 0..pts.len().saturating_sub(1) {
          pts[k].curve = self.piece_curve(orig[k], orig[k + 1]);
      }
  }
  ```
  (`piece_curve(from, to)` gives 0 when `to - from < 1e-9`, so the seams `(e,to)->(e,from)` [orig e->a] and `(e,to)->again[0]` [orig e->a] stay straight steps on their own; unchanged whole segments get their own curve back exactly - `u0=0,u1=1` returns `p.curve`.) In `duplicate_loop`: take `let orig_lane = env.clone()` (or compute before mutating), build `new`/`orig` as: kept points `< e-1e-9` (orig = beat), `(e,to)` (orig e), `(e,from)` if `!at_start` (orig a), `again` (orig = beat), `(e+span,to)` (orig e), tail (orig = beat), then `orig_lane.rebend(&mut new, &orig)` and `env.points = new`. Use `rebend` in `piece_of` too (its loop at 4009-4011 is the same thing with `orig = beat + a`), so there is one helper.
- **Siblings to cover:** `piece_of` onto `rebend` (behaviour unchanged). `delete_time_in` / `insert_time_in` set the same curves by hand and are right: leave them (or move them onto `rebend` only if their tests stay green). Not part of this finding but the same family, worth a note in the Fixed line: `consolidate_midi` (editops.rs:225-325) samples clip envelopes at points with `curve: 0.0`, so a bent clip envelope comes out straightened between its points after Consolidate; and `frame_piece` (model.rs:4029) pushes `(at-1e-6, v_in, 0)` without re-bending the point before it. Grep `curve: 0.0` in model.rs/editops.rs for any other cut.
- **Test:** `model::tests::duplicate_loop_keeps_a_bend_that_runs_past_the_loop_end` (beside `duplicate_loop_plays_the_new_half_with_its_envelope`, model.rs:5714), through `duplicate_loop`: an 8-beat looping MIDI clip, `loop_start = 4`, Volume lane `(2.0, 0.0, curve -0.8)`, `(10.0, 1.0, 0)`. Keep a clone of the lane before. After: for `t` in 4.00..7.99 step 0.01, `|new.value_at(t) - old.value_at(t)| < 0.03` (first half), and for `t` in 4.01..7.99 `|new.value_at(t + 4) - old.value_at(t)| < 0.03` (the new half replays the loop; skip the step exactly at 8). Simulated with the code above: old code max error 0.114 (first half) and 0.099 (copy); with `rebend` 0.015 and 0.008. Add a second case with a point inside the loop, `(0,0,0)`, `(5, 0.2, -0.8)`, `(11, 1, 0)`: old 0.19 / 0.19, fixed 0.019 / 0.019. Deterministic, no engine needed.

## #982 A single click on an existing clip-envelope point marks the Set changed and adds an empty undo step (#541 again)
- **Why the earlier fix missed it:** #541's fix (device Move Left/Right) guarded that one command; the rule "only report a change when something changed" was never applied to the clip envelope editor, which sets `changed` on the *gesture*, not on the *effect*.
- **Root cause:** detail.rs `clip_envelopes` (from 1110). In the `resp.drag_started() || resp.clicked()` branch (~1395-1418), `changed = true` is set even when `near(pos)` finds an existing point and nothing is added; the caller (detail.rs:1083-1102) then copies `nc` back and calls `self.changed()`, and `commit_now` pushes an undo step identical to the one before. The same pattern sits elsewhere in the function: an Alt-drag frame with no movement or with the curve already at +/-1 (~1355-1362), Alt+double-click on a segment already straight (~1364-1369), and every `resp.dragged()` frame (~1421-1437) even when the point lands where it was.
- **The change:** decide by effect, once, for the whole editor. Add `PartialEq` to `AutoLane`'s derive (model.rs:881; its fields - `AutoTarget`, `Vec<AutoPoint>`, `f64` - already are). Rename the body to `fn clip_envelopes_edit(..) -> bool` (unchanged), and make `clip_envelopes` a wrapper:
  ```rust
  fn clip_envelopes(&mut self, ui: &mut egui::Ui, r: Rect, nc: &mut Clip, sel: ClipSel) -> bool {
      let before = nc.envelopes.clone();
      let _ = self.clip_envelopes_edit(ui, r, nc, sel);
      // (a click on a point, a bend that didn't move, a drag back to where it was: no change, no
      // undo step - #982, as #541)
      nc.envelopes != before
  }
  ```
  Everything `clip_envelopes_edit` touches on `nc` is `nc.envelopes` (Clear Envelope, Linked/Unlinked, the unlinked length, points, curves, the context menu), so this covers every path, including the early `return changed` at ~1258. Keep the `insert_temp(drag_id, k)` on click so a drag still picks the point up. Optionally also drop the `changed = true` in the click branch when `near(pos)` is `Some` - the wrapper makes it harmless either way.
- **Siblings to cover:** inside `clip_envelopes`: all of the above, by the wrapper. Outside it, the same gesture-not-effect pattern is worth a grep (`changed = true` after `clicked()` / `drag_started()` in detail.rs, clippanel.rs, the MPE editor `mpe_editor`): give each editor the same before/after guard on the data it edits where it is cheap (`Vec<Note>` compare for the piano roll if `Note: PartialEq`). Not required for #982.
- **Test:** `detail::envelope_drag_tests::a_click_on_a_point_adds_no_undo_step` beside `the_last_point_past_a_shortened_end_drags_safely` (detail.rs ~3622), same harness: a 2-beat Arrangement clip with Volume `(0, 0.5)`, `(1.0, 0.75)`, `(2.0, 0.5)`; `finish_edit()`; detail = Clip, `clip_tab = 1`, target Volume; two empty frames; `area = h.rect_of(Id::new("cenv_area"))`; the point is at `pos2(area.left() + area.width() * 0.5, area.bottom() - 0.75 * area.height())`. Note `(app.undo.len(), app.changes)`; frame PointerMoved(at), press(at, true), press(at, false), one empty frame; `app.finish_edit()`; assert both unchanged and the points equal what they were. Control in the same test (so it can't pass vacuously): a click on empty space at `x = 25% , y = 20%` adds a point and exactly one undo step. Old code: `changes` +1 and `undo.len()` +1 on the first click.

## #915 The Looper stops in Play when its input and output are silent for three blocks
- **Verdict: not a bug - close it (not fixable because there is nothing to fix).** The path the finding names does not exist, and did not exist at the commit it was found on.
- **Why:** the only place the engine skips an effect is `run_effect` (engine.rs:6226), and it rests only when `may_rest(&d.kind)`; `may_rest` (engine.rs:6127) excludes `"looper"` (with the signal generator, Vinyl, ext_fx, modulators, MIDI effects and hosted plug-ins). `git log -S` shows that line came in with `0d02913e` (0.3.0, 2026-12-03); at the finding's commit `7bd598e7` it reads the same (`git show 7bd598e7:src/engine.rs`, line 5990). So `tail_samples() == 0` never comes into it - `rest_after` is reached only through `rest_ok`. Every other path that could leave the Looper unprocessed was checked and runs `plugin.process` unconditionally: rack chains (`process_rack`, engine.rs:6387 - no rest), drum kit pad chains (`kit_with_pad_fx`), the worker pool (`DevJob::run` -> `run_devices`), the single-thread path (engine.rs:4620), returns/Main (4708, 4748); offline renders (`render_until`, engine.rs:7365) have no silence cut-off; `is_quiet` is used only in `run_effect`. The Looper itself (fx4.rs:569-680) has no silence logic: Stop->Play keeps `pos` and plays while `len > 0`. There is no CraftLibs adapter for it (fx.rs:1514 -> `fx4::Looper`).
- **What to do:** no code change. The validator closes it on proof:
  1. `engine::routing_engine_tests::a_looper_plays_on_through_a_rest_in_its_loop` (engine.rs:8770): mutate `may_rest` to drop `"looper"` -> it must fail (4,000-sample rest > `3*512`, so the device rests and `pos` freezes; the burst never comes back). That shows the guard is what keeps it playing, through the production engine path.
  2. Add one guard case for the finding's second claim ("Play on a stopped Looper with no input never starts"): the same test body with the transport stopped (`rt.playing = false` / no `rt.play()`), State set Stop after recording, 30 silent blocks, then State Play: the burst is heard in the next 4,100 samples. And a third with the Looper inside an effect rack chain (rack devices bypass `run_effect`) - both pass today and fail only if someone adds a rest path later.
  3. Make sure `perf::REST` is true in the test (store `true` at its start; prefs/bench can store it process-wide), so the guard can't pass vacuously.

## #772 On Windows another account can still take over the hand-over pipe after AbleCraft exits (#126 again)
- **Status of the fix:** the right fix is already in (single.rs:186-286: the client asks `GetNamedPipeServerProcessId`, opens the process, compares its token user SID with its own via `EqualSid`, and sends nothing - not even the probe - to another account's pipe). What failed validation (2026-12-22) is only the proof: the test's "other user" (pid 4, System) is refused because `OpenProcess` fails in an ordinary run, before any SID is compared, so replacing `EqualSid(..) != 0` with `true` still passes. A pipe security descriptor would not help this case: the attack happens while AbleCraft is closed, on a pipe the other account creates with its own DACL; rotating the secret doesn't either (the key file keeps the last value B already listed). The owner check is the fix; it needs a test where the SID comparison decides.
- **Root cause (of the unprovable test):** the test seam (`SERVER_PID`, single.rs:259) substitutes a *pid*, so the only "other user" a test can name is one it can't open; the comparison itself is unreachable from tests.
- **The change (refactor `owner` into a decision fed by SID bytes, then seam the SID):**
  1. `fn sid_of(process) -> Option<Vec<u8>>`: as `user_of`, then copy the SID out of the TOKEN_USER buffer: `let p = buf[0] as *mut c_void; if IsValidSid(p) == 0 { return None }; let n = GetLengthSid(p); slice::from_raw_parts(p as *const u8, n).to_vec()` (add `IsValidSid`, `GetLengthSid` to the advapi32 extern block).
  2. `pub fn own_sid() -> Option<Vec<u8>>` = `sid_of(GetCurrentProcess())`.
  3. `pub fn sids_match(a: &[u8], b: &[u8]) -> bool`: both `IsValidSid`, then `EqualSid(a.as_ptr() as _, b.as_ptr() as _) != 0` (take `a.to_vec()`/`b.to_vec()` into mutable buffers if the signature wants `*mut`).
  4. `pub fn same_user(pid)`: open the process (null -> false), `sid_of`, close, then `own_sid().zip(theirs).is_some_and(|(o, t)| sids_match(&t, &o))`.
  5. Test seam in `server_is_ours`: beside `SERVER_PID`, a `#[cfg(all(test, windows))] thread_local! { static SERVER_SID: RefCell<Option<Vec<u8>>> }`; when set, `return owner::own_sid().is_some_and(|o| owner::sids_match(&stand_in, &o))`. Production keeps `server_pid -> same_user`.
- **Siblings to cover:** none outside single.rs (Linux/macOS use a socket file in the user's own folder). Keep `a_second_launch_hands_its_sets_over` (the real pipe -> real pid -> same user path).
- **Test:** `single::tests::a_pipe_of_another_users_sid_gets_nothing` (Windows), through `claim_at` like `a_pipe_of_another_user_gets_nothing` (single.rs:798): (a) stand-in SID = this user's own SID with its last sub-authority (the RID) + 1 - another account of the same machine/domain, which is the real attack - and nothing is handed over (`Start::Beside`, intake empty after 300 ms); (b) a hand-built LocalSystem SID `[1, 1, 0,0,0,0,0,5, 18,0,0,0]` (S-1-5-18): `Beside`; (c) stand-in = `own_sid()`: `Start::Handed`. Plus a unit test `owner_tests::sids_compare_by_value`: `sids_match(own, own)`, `!sids_match(own, rid_plus_one)`, `!sids_match(own, system)`. Mutations that must fail it: `sids_match` -> `true` (cases a/b handed over), `sids_match` -> `false` (case c), taking the `server_is_ours` call out (as today). The old pid-4 case stays as the "can't look into it" branch. (Using RID+1 rather than System as the main case keeps it right even on a runner that runs as SYSTEM.)

## #713 Export Portable Set leaves plug-ins on return tracks, Main and group tracks unfrozen
- **Needs a decision by the person - not fixable as a pure bug fix.** The builder's analysis (its section, 2026-12-20 21:10) holds after re-reading: `engine::render_track` (engine.rs:7461) renders a track's *own clips* through its chain with every other track muted; a return, group or Main has no clips, so it renders silence, and there is no render pass that taps a bus's output. Printing a bus bakes in every send level, member clip and automation feeding it (the exported Set then behaves unlike the original as soon as anything is edited), a group print doubles with its members unless they're muted (which also kills their sends), and printing Main turns the Set into a bounce. What is done and proven: the plug-ins are named in the closing message (`missing::chains_not_portable`, missing.rs:350).
- **Options, with the work each costs** (for the person; recommended: (c) for Main + (b) for returns/groups only if wanted, otherwise (a')):
  - **(a') Keep as now and stop promising:** the File menu hint, the doc comment on `export_portable` (missing.rs:356-360), the manual's Export Portable Set entry and the closing message say up front that returns, groups and Main keep their plug-ins. Then #713 can be closed as "the promise corrected". Test: the existing `a_portable_export_names_the_plug_ins_it_cant_freeze` plus a string check on the hint/manual line. Small.
  - **(b) Print returns and groups:** a new `engine::render_bus(song, bus_uid, sr)` that plays the whole Set offline and taps the bus's post-chain, pre-fader output (a hook in the routing pass where the bus's buffer is final, Delay Compensation and tails matching the live mix); export then adds an audio track per bus with the print, routed where the bus went, switches the bus's hosted plug-ins off (`on = false`, kept for Unfreeze-like restore) and mutes nothing else for returns (the sends still reach a now plug-in-free return: so the bus chain must be bypassed entirely, i.e. return muted, print added at its fader level); for groups the members' direct output must be cut from the group while their sends stay. Large; changes what the Set is. Test: a Set with a plug-in stand-in on Return A fed by one track's send: the exported Set rendered on a machine "without the plug-in" (KNOWN_FOR_TESTS empty, plug-in as placeholder) matches the original render within -60 dB.
  - **(c) Refuse while Main (or any bus) uses a plug-in:** `export_portable_to` checks `chains_not_portable` first and asks: "Main/Return A use plug-ins that can't be frozen: export anyway (they'll be missing elsewhere) / cancel". Small. Test: with a plug-in on Main, `export_portable_to` without confirming writes no file and says which.
- **Siblings:** whichever is chosen, `tracks_to_freeze_in` (missing.rs:328) skips groups by `is_group` on purpose; the MCP/assistant export path (if it calls `export_portable_to`) must say the same thing.

## #810 Slice to New MIDI Track puts the default MIDI track's effects, level and routing on the slices (#779's case)
- **Needs a decision by the person (asked 2026-12-21, no answer found in the repo).** The fix itself is one line; it conflicts with #265's verified test, which asserts the default track's effect stays after the kit, so the builder may not choose alone.
- **Root cause:** editops.rs:678 `let nt = self.insert_track(TrackKind::Midi);` -> `insert_track_as(kind, true)` (app.rs:2677) copies the saved default MIDI track's devices, colour, volume, pan, input and output; `put_device(kit, ..)` (editops.rs:683) only swaps the instrument. Stems (#779, editops.rs:776) already use `insert_plain_track`.
- **The change (if the person agrees that slices stand in for the audio, as stems do):** editops.rs:678 -> `self.insert_plain_track(TrackKind::Midi)`; the `put_device` comment "in the place of the default MIDI track's instrument" becomes "the kit is the track's instrument"; `put_device` still works (a plain MIDI track's devices come from `Song::add_track`: check whether it adds a default instrument and that the kit replaces it, so there is still one instrument - #265's real concern).
- **Siblings (same question, ask together):** Convert Drums/Melody/Harmony to New MIDI Track (convert.rs:245) uses `insert_track` + `put_device` the same way; the MIDI file import (editops.rs:1025) uses `insert_track` per part. Recommendation: slices plain (they replace sound already made, like stems); Convert and MIDI import keep the default track (they make new parts to be played by a chosen instrument).
- **Test:** rewrite `app::tests::slicing_puts_one_instrument_on_a_default_track` (app.rs:9594) as `slicing_makes_a_plain_track_with_one_instrument`: default MIDI track saved with subtractive_synth + Room Reverb, `volume_db = -6`, `pan = -0.3`, an output to another track; slice (by=3); the new track's devices are exactly `["drum_kit"]`, `volume_db` and `pan` are `Track::new`'s defaults, output is the default (Main). Old code: `[drum_kit, room_reverb]`, -6 dB, 30 % L. Exactly one instrument stays asserted (#265 kept).

## #727 The window-going-black fix works only on Windows (fixed in part; EGL side)
- **What remains:** the logic is proven with stand-ins (`glkeep::tests::*`, FAKE state), but the real Linux calls - `eglGetCurrent*`, `eglMakeCurrent`, `glXGetCurrent*`, `glXMakeContextCurrent` through `dlopen(RTLD_NOLOAD)` (glkeep.rs:197-353) - and the macOS CGL calls (356-386) have never run in a test. Every validation stopped there and sent it to try-out 727. The open technical question is the 2026-12-21 05:05 one: with libglvnd, after `glXMakeContextCurrent(dpy,0,0,NULL)` + `eglMakeCurrent(ours)`, do GL calls really go to EGL again?
- **Fixable/testable without hardware: yes, mostly.** Mesa's software renderer (llvmpipe) gives real EGL and GLX contexts on a GitHub Linux runner under Xvfb, with the real libglvnd dispatch, deterministically and with no GPU. That answers the glvnd question and exercises every Linux call. What still needs a person: a real plug-in editor (Surge XT, JUCE/VSTGUI) on a real Wayland compositor - the try-out stays, but as a final look, not as the only proof.
- **The change (tests + CI only; no change to glkeep's logic unless the test fails):**
  1. `tools/install-linux-deps.sh` (and review.yml's two Linux install steps): add `libegl1 libegl-mesa0 libgl1-mesa-dri libglx-mesa0 xvfb` (libgl1-mesa-dev is already there; it does not pull the EGL vendor or Xvfb).
  2. A Linux-only test module `glkeep::real_gl_tests` (`#[cfg(all(test, target_os = "linux"))]`, each test `#[ignore]` so plain `cargo test` is unaffected), with hand-written FFI through `dlopen(RTLD_NOW | RTLD_GLOBAL)` of `libEGL.so.1`, `libGL.so.1` (or `libGLX.so.0` + `libOpenGL.so.0`) and `libX11.so.6` - no new crate (builds are `--offline --locked`). Loading them in the test is what makes glkeep's `RTLD_NOLOAD` lookups find them, as a plug-in loading libGL does.
     - EGL "AbleCraft": `eglGetDisplay(0)`, `eglInitialize`, `eglBindAPI(EGL_OPENGL_API 0x30A2)`, `eglChooseConfig([EGL_SURFACE_TYPE 0x3033, EGL_PBUFFER_BIT 1, EGL_RENDERABLE_TYPE 0x3040, EGL_OPENGL_BIT 8, EGL_NONE 0x3038])`, `eglCreatePbufferSurface(.., [EGL_WIDTH 0x3057, 4, EGL_HEIGHT 0x3056, 4, EGL_NONE])`, `eglCreateContext`, `eglMakeCurrent`; clear it to blue (`glClearColor(0,0,1,1)`, `glClear(0x4000)`).
     - GLX "plug-in": `XOpenDisplay(NULL)`, `glXChooseFBConfig(dpy, XDefaultScreen(dpy), [GLX_DRAWABLE_TYPE 0x8010, GLX_PBUFFER_BIT 4, GLX_RENDER_TYPE 0x8011, GLX_RGBA_BIT 1, 0])`, `glXCreatePbuffer(.., [GLX_PBUFFER_WIDTH 0x8041, 4, GLX_PBUFFER_HEIGHT 0x8040, 4, 0])`, `glXCreateNewContext(.., GLX_RGBA_TYPE 0x8014, NULL, 1)`.
     - **`a_real_glx_editor_beside_egl_gives_the_window_its_context_back`** (on a fresh `std::thread` so `OURS` starts at 0): EGL current; `let k = GlKeep::new();` `glXMakeContextCurrent(dpy, pb, pb, glx_ctx)`; clear green (the plug-in draws); `drop(k)`. Assert `eglGetCurrentContext() == egl_ctx`, `glXGetCurrentContext().is_null()`, and `glReadPixels(0,0,1,1, GL_RGBA 0x1908, GL_UNSIGNED_BYTE 0x1401)` reads **blue** (GL dispatch went back to AbleCraft's EGL surface - green would be the #727 black window).
     - **`a_real_egl_editor_beside_glx_gives_the_window_its_context_back`** (#788, the mirror): GLX current (blue), keep, EGL made current (green), drop: `glXGetCurrentContext() == glx_ctx`, `eglGetCurrentContext().is_null()`, pixel blue.
     - Setup failing must not pass silently: if `ABLECRAFT_REAL_GL=1` is set (CI), any setup failure panics; without it the ignored test returns early with a printed reason.
  3. CI: in build.yml's test job (Linux matrix entries) and review.yml's test job, a step after "Run the tests": `ABLECRAFT_REAL_GL=1 xvfb-run -a cargo test --release --offline --locked glkeep::real_gl_tests -- --ignored --test-threads=1`.
  4. macOS, same idea, no X needed: `glkeep::real_cgl_tests` (`cfg(all(test, target_os = "macos"))`, not ignored - CGL works headless on the runners): two contexts from `CGLChoosePixelFormat([kCGLPFAAllowOfflineRenderers 96, 0])` + `CGLCreateContext`; ours current, keep, `CGLSetCurrentContext(other)`, drop: `CGLGetCurrentContext() == ours`; and `CGLSetCurrentContext(NULL)` inside: ours back. Link `OpenGL.framework` (already linked by glkeep's extern block).
- **Siblings:** every `GlKeep::new()` caller (plug-in editor open/idle/close in the hosts) is covered by the type; nothing else to change. If the Linux test reads green, the fix in the 2026-12-21 05:05 re-check is needed for real: release the other API, then make AbleCraft's *not* current and current again (`eglMakeCurrent(dpy, NO_SURFACE, NO_SURFACE, NO_CONTEXT)` before the restore) so glvnd can't short-circuit; the same test then proves it.
- **Test (what must fail without the fix):** with `release()` made a no-op, or `Drop` comparing only AbleCraft's own API (the pre-#727-rest code), `a_real_glx_editor_beside_egl_gives_the_window_its_context_back` must fail on the `glXGetCurrentContext().is_null()` assertion and - if glvnd dispatches to the API made current last, as the review suspected - on the blue pixel. If the pixel stays blue even with `release` off, record that: the glvnd concern is then disproved on Mesa, and the state assertions are the proof. The try-out with a real plug-in editor on Wayland stays as the final check the person does; the finding can move to FIXED.md on CI proof if the person accepts that (their call).

## #997 Removed hosted plug-ins are dropped in `let_go_now` with no GlKeep since #970 (#727 again)
- **Why the earlier fix missed it:** #727 put the keep in `Rt::sync_with` (engine.rs:3046) because removed devices used to be dropped *inside* it. #970 then moved those drops out (`put_aside`, engine.rs:5371) to `let_go_now()` (engine.rs:5376), which runs after `sync_with` has returned and its `_keep` has already put the context back: in `sync_song_counted` (engine.rs:5494) and in `Rt::sync` (engine.rs:3031-3036). #970's test (`removed_devices_are_let_go_after_the_lock`, engine.rs:8808) checks only that `LET_GO` empties, never the drawing context. So the keep and the drops it guarded drifted apart.
- **Root cause:** the plug-in instance (`DevRt::plugin`, a `Box<dyn Plugin>`) does its last teardown where it is dropped. A deleted track/device with a hosted OpenGL plug-in, its editor open or freshly closed (the editor handle in `App::plug_editors` and the `DevRt` share the instance; whichever goes last tears down the GUI), switches the thread's current context in `drop(gone)`, with no keep around it.
- **Other places devices are dropped or made outside a keep (checked):**
  1. `let_go_now` (engine.rs:5376): every caller - `sync_song_counted`, `Rt::sync`, `stress.rs:903`, tests. **Needs a keep.**
  2. `sync_song_counted` (engine.rs:5465-5495): `prepare_devices` (engine.rs:5392) *creates* hosted plug-ins outside the lock and outside any keep (instantiation can make hidden windows/contexts on this thread); and `drop(left)` (engine.rs:5492-5493) drops prepared devices the sync didn't use (hosted plug-ins too) with no keep. **Needs a keep** (both predate #970 but are the same family).
  3. `Rt::rebuild_at` (engine.rs:3567, the `*self = Rt::new(&song, sr)` at 3607): when the output's sample rate changes (`Engine::open`, engine.rs:7088, UI thread via Settings/restart; also library.rs:1756 and tests) the whole old `Rt` - every hosted plug-in - is dropped here, under the engine lock and with no keep. `Rt::new` makes the new ones inside `sync_with`'s keep, but the old ones go after it. **Needs a keep.** (Dropping under the lock is fine here: the stream is already stopped, `self.stream = None` in `restart`.)
  4. `put_aside` paths inside `sync_with` (deleted track, engine.rs:3129; leftovers in `sync_devices`, 5553; rack chain pools in `sync_devices_from`, 5771/5804; kind / Hi-Quality changes land in the leftovers): all go to `LET_GO`, so all covered by (1).
  5. Set close/open, undo, MCP track/device delete: all go through `App` edits -> `engine.sync_song` -> `sync_song_counted` (mcp_live.rs only reads the engine: 1109, 1782), so covered by (1)+(2). No path removes `rt.tracks`/`devs` directly outside tests (grep `devs.remove|devs.clear|tracks.retain|.plugin =` in engine.rs/app.rs/mcp_live.rs: tests only).
  6. Engine shutdown: the `Rt` (and `plug_editors`) are dropped when the App is dropped, after `on_exit` and after eframe has destroyed its painter - a blank window can't be seen then. **No change.** Offline engines (export/freeze `Rt::new_offline`) run on threads with no context and never open editors; a keep there is harmless (`keeping_with_no_context_is_harmless`) anyway.
- **Is a keep over the whole of `sync_song_counted` safer?** Yes, as an addition, not instead: it is the only way to cover (2), and it costs nothing extra. On Linux `GlKeep::new` lets go of AbleCraft's context and `drop` makes it current again (glkeep.rs:126-131, 150-170) - today `sync_with` already does that once per sync. With an outer keep, the inner ones (`sync_with`'s, `let_go_now`'s) find no context of ours current, so `saved` is None and they only query state (glkeep.rs:120-121, 151): still one release/make-current per sync. Nothing in `sync_song_counted` draws, and it is never called inside a paint callback. But keep the guard in `let_go_now` itself too, because `Rt::sync`, `stress.rs` and any future caller reach it without `sync_song_counted`.
- **The change:**
  1. engine.rs `let_go_now`:
     ```rust
     pub(crate) fn let_go_now() {
         let gone = LET_GO.with(|v| std::mem::take(&mut *v.borrow_mut()));
         if gone.is_empty() {
             return;
         }
         // (a hosted plug-in shuts down its window and drawing context when dropped, which can
         // switch the thread's context away from AbleCraft's window: it is put back - #997, as #727)
         let _keep = crate::glkeep::GlKeep::new();
         drop(gone);
     }
     ```
     (The `is_empty` guard keeps the Linux release/make-current off syncs that remove nothing: a knob drag syncs every frame.)
  2. engine.rs `sync_song_counted`: first line `let _keep = crate::glkeep::GlKeep::new();` with a comment that it covers making plug-ins (`prepare_devices`), dropping unused prepared ones (`left`) and letting go of removed ones (#997). Leave `sync_with`'s keep as it is (it is what covers `Rt::sync` / `Rt::new`; nested it is a no-op).
  3. engine.rs `Rt::rebuild_at`: `let _keep = crate::glkeep::GlKeep::new();` at its top (covers dropping the old `Rt` at `*self = Rt::new(..)`).
- **Test seams needed:** `FAKE`/`OURS` in glkeep.rs are private. Add, under `#[cfg(test)]` in glkeep.rs:
  ```rust
  #[cfg(test)]
  pub(crate) mod fake {
      use super::*;
      /// AbleCraft's EGL context `ours` current on this thread (EGL and GLX stand-ins, API not yet known).
      pub fn start(ours: [usize; 4]) { OURS.with(|o| o.set(0)); let mut f = [None; 5]; f[EGL as usize] = Some(ours); FAKE.with(|x| x.set(Some(f))); }
      /// What a plug-in's teardown leaves current in EGL (its own context, or none).
      pub fn switch_egl(to: Option<[usize; 4]>) { FAKE.with(|x| { let mut f = x.get().expect("fake started"); f[EGL as usize] = to; x.set(Some(f)) }); }
      pub fn egl() -> Option<[usize; 4]> { FAKE.with(|f| f.get()).and_then(|f| f[EGL as usize]) }
      pub fn end() { FAKE.with(|x| x.set(None)); OURS.with(|o| o.set(0)); }
  }
  ```
- **Test:** `engine::routing_engine_tests::a_removed_plug_in_closing_its_window_leaves_ablecrafts_context_current` beside `removed_devices_are_let_go_after_the_lock` (engine.rs:8808), using `stub_basics!` (engine.rs:8121) and the `devs[0].plugin = Box::new(..)` pattern (as engine.rs:12127):
  ```rust
  thread_local!(static CLOSED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
  struct ClosesItsWindow;
  impl Plugin for ClosesItsWindow {
      stub_basics!(crate::fx::info("gain").unwrap());
      fn reset(&mut self) {}
      fn process(&mut self, _: &mut [Vec<f32>], _: usize) {}
  }
  impl Drop for ClosesItsWindow {
      fn drop(&mut self) {
          // the editor's teardown makes its own context current
          crate::glkeep::fake::switch_egl(Some([7, 70, 70, 77]));
          CLOSED.with(|c| c.set(c.get() + 1));
      }
  }
  ```
  Body: Song with track A `[gain, gain]`, track B `[gain]`; `s.fix()`; `engine = Mutex::new(Rt::new(&s, 48_000.0))`; `sync_song(&engine, &s)`; put `ClosesItsWindow` into B's `devs[0]` and A's `devs[1]`. `let ours = [1, 2, 2, 3]; fake::start(ours);`
  (a) `s2` = A truncated to 1 device, B removed; `sync_song(&engine, &s2)`; assert `CLOSED == 2` (so it can't pass vacuously) and `fake::egl() == Some(ours)`.
  (b) the same through `Rt::sync` on a plain `Rt` (put a `ClosesItsWindow` in, sync a Set without that device): restored.
  (c) `rebuild_at`: an `Rt` with a `ClosesItsWindow` device, `fake::start(ours)`, `rt.rebuild_at(44_100.0)`: `CLOSED` +1 and `fake::egl() == Some(ours)`.
  End with `fake::end()`. Without the fix each case leaves `Some([7,70,70,77])` current (the `sync_with` keep is gone before `let_go_now`; `rebuild_at` has none) - deterministic, no GL, runs on every OS (the stand-ins take over `apis()`).
- **Not part of this finding, worth a note in the Fixed line:** after `rebuild_at` the editors in `App::plug_editors` still hold the *old* instances (pre-existing; the person would see a window that no longer drives the sound).

## #999 #972's clock handover compares time stamps from two different MIDI ports
- **Why the earlier fix missed it:** #972 needed "has the followed port gone quiet?" and used the only time on hand, midir's per-message stamp. midir documents it as relative to an unspecified point, and on WinMM (`midiInStart` of that connection) and ALSA (a queue started per connection) each `MidiInput` connection - AbleCraft opens one per port (midi_in.rs:44-56) - counts from its own start; `MidiIn::poll`'s own doc says "counted per port" (midi_in.rs:82-83). The test `two_clock_inputs_still_set_the_tempo` (app.rs:9510) feeds both ports from one timeline, the one case where it works (CoreMIDI and JACK happen to share one).
- **Root cause:** `ClockFollow::tick` (midi_in.rs:138-145): `stamp.saturating_sub(last) <= CLOCK_QUIET` with `stamp` from the new port, `last` from the followed one. Port B opened later (or by Rescan) has smaller stamps -> saturates to 0 -> ignored for good; epochs the other way -> takes over at once while A still runs, and A, now "other", is then ignored the same way.
- **The change:** decide the handover on a clock both ports share; keep per-port stamps for tempo within a port only.
  1. midi_in.rs: a process-wide monotonic clock and the arrival time in each message:
     ```rust
     static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
     /// Microseconds on a clock every port shares (since the first call): when a message arrived.
     pub fn now_us() -> u64 { EPOCH.get_or_init(std::time::Instant::now).elapsed().as_micros() as u64 }
     ```
     Channel type `(usize, [u8; 3], u64, u64)` - port, message, the port's own stamp, the arrival time (a `pub type InMsg = ...` alias for the three places: `rx` field :19, `channel` :38, `poll` :84). In the callback (:53) take `let at = now_us();` first and send it with the stamp. Fix `poll`'s doc ("the port's own stamp, counted per port, and when it arrived on a clock all ports share").
  2. `ClockFollow`: add `last_at: Option<u64>` (arrival of the followed port's last tick); `tick(&mut self, port: usize, stamp: u64, at: u64)`:
     ```rust
     Some(p) if p != port => {
         // (quiet or not is told by when the ticks arrived, on a clock both ports share: each
         // port's own stamps count from its own connection's start on Windows and Linux - #999)
         if self.last_at.is_some_and(|l| at.saturating_sub(l) <= CLOCK_QUIET) {
             return None;
         }
         self.reset();
         self.port = Some(port);
     }
     ```
     and `self.last_at = Some(at);` right after the match (every tick of the followed port). The rest (dt gap check, tempo over `stamps`) stays on `stamp`. `reset()` clears `last_at` (it resets to Default). Update the doc of `tick` and of `CLOCK_QUIET` (now "on the shared clock").
     (Out-of-order arrival across the two callbacks makes `at < last` possible; `saturating_sub` -> 0 -> "not quiet", the safe side.)
  3. app.rs `follow_clock(port, m, stamp, at)` (6312) passing `at` to `tick`; `handle_midi` (6691, 6706) destructures four fields (`|(i, _, _, _)|`).
- **Every user of the stamps (checked):** only `follow_clock` -> `ClockFollow::tick`. `handle_midi` drops the stamp for notes, CCs, surfaces and grids; `live_key`/`live_midi` take none - MIDI recording and live play are timed by the engine at the block the event reaches it, not by midir's stamp, so nothing else changes. `follow_clock`'s Start (app.rs:6329) and the EXT button (controlbar.rs:378) reset the follower: unchanged. Callers to update: app.rs:9518 (`two_clock_inputs_still_set_the_tempo`: pass `stamp` as `at` too - one shared timeline, still valid), 11233 (Stop: `0, 0`), 11413 (`t, t`).
- **Sibling:** `App::midi_rescanned` (app.rs:4050) doesn't reset `clock_follow`. After Rescan the port numbers can point at other devices and every connection's stamps start again near 0, so the follower kept "port 0" (maybe now another device) and its stamp history. Add `self.clock_follow.reset();` there.
- **Test:** `midi_in::tests::a_second_clock_takes_over_by_the_shared_clock_not_its_own_stamps` beside `an_external_clock_sets_the_tempo` (midi_in.rs ~427), `at` given explicitly (no timing):
  ```rust
  let (a, b) = (60_000_000.0 / 128.0 / 24.0, 60_000_000.0 / 100.0 / 24.0);
  // (1) port 0 at 128 BPM, its own stamps from 5_000 s, arriving from 10 s; then it stops
  let mut c = ClockFollow::default();
  let mut bpm = None;
  for k in 0..97u64 { let o = (k as f64 * a) as u64; bpm = c.tick(0, 5_000_000_000 + o, 10_000_000 + o).or(bpm); }
  assert!((bpm.unwrap() - 128.0).abs() < 0.5);
  let last0 = 10_000_000 + (96.0 * a) as u64;
  // port 1 at 100 BPM, its own stamps from 1 s, arriving 300 ms after port 0's last tick: followed
  let mut got = None;
  for k in 0..49u64 { let o = (k as f64 * b) as u64; got = c.tick(1, 1_000_000 + o, last0 + 300_000 + o).or(got); }
  assert!((got.expect("the second clock takes over") - 100.0).abs() < 0.5);
  // (2) the other way round: port 1's stamps far ahead while port 0 still runs: no takeover
  let mut c = ClockFollow::default();
  let mut ticks: Vec<(u64, usize, u64)> = (0..96).map(|k| { let o = (k as f64 * a) as u64; (1_000_000 + o, 0, 1_000_000 + o) })
      .chain((0..74).map(|k| { let o = (k as f64 * b) as u64; (1_003_000 + o, 1, 9_000_000_000 + o) })).collect();
  ticks.sort();
  let mut last = None;
  for (at, p, st) in ticks { last = c.tick(p, st, at).or(last); }
  assert!((last.unwrap() - 128.0).abs() < 0.5, "the first clock stays followed");
  ```
  The old rule (compare `stamp` with the followed port's last stamp; a mutant of the new code that ignores `at`) fails both: (1) `1_000_000 - 5e9` saturates to 0 -> port 1 ignored, `expect` panics; (2) `9e9 - 1e6 > CLOCK_QUIET` -> port 1 takes over at once and port 0 is then ignored -> 100, not 128. Also an app-level twin `app::tests::a_second_clock_input_takes_over_when_the_first_stops` beside app.rs:9510 through `follow_clock` (`ext_sync = true`, tempo 90 -> 128 after phase 1, 100 after phase 2), and in `midi_rescanned`'s test (or a new one) assert `clock_follow` is reset after `midi_rescanned()` (follow port 0, rescan, port 1's first ticks with `at` 1 ms later are followed).
