//! Keeps AbleCraft's OpenGL drawing context through calls into hosted plug-ins' own windows.
//!
//! (The person's report: closing a plug-in's window turned AbleCraft's window black.) Many
//! plug-in editors draw with OpenGL on the same thread as AbleCraft; opening, servicing or
//! closing them switches the thread's current OpenGL context to theirs - or to none - and
//! AbleCraft, which only sets its context when it starts, would then draw into nothing. A
//! [`GlKeep`] remembers the context before such a call and puts it back afterwards: WGL on
//! Windows, EGL or GLX on Linux, CGL on macOS (only Windows was covered before - #727).

/// What was current: which API (`WGL`, `EGL`, `GLX`, `CGL`) and its handles - the context and
/// whatever goes with it (display, draw and read surfaces, device context).
type Saved = (u8, [usize; 4]);

/// One API's current state on this thread: its handles, or None when it has no context current.
type State = Option<[usize; 4]>;

#[cfg_attr(not(windows), allow(dead_code))]
const WGL: u8 = 1;
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
const EGL: u8 = 2;
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
const GLX: u8 = 3;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const CGL: u8 = 4;

/// Whether this system has a way to keep the context (every system AbleCraft ships for).
#[cfg(test)]
pub const KEEPS_CONTEXT: bool = sys::KEEPS;

thread_local! {
    /// The API AbleCraft draws through on this thread: the one that had a context current when
    /// the first keep was made here, before any plug-in call. Found anew for every keep - EGL
    /// first on Linux - a plug-in's context in the other API was taken for AbleCraft's, saved
    /// and made current again (#727, #788). 0 until known.
    static OURS: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Remembers AbleCraft's current OpenGL context and the thread's other API's state; dropping it
/// makes AbleCraft's context current again if a call changed either, first letting go of a
/// context the call left current in the other API (GL calls go to the API made current last).
pub struct GlKeep {
    saved: Option<Saved>,
    /// The other APIs on this system (at most one: GLX beside EGL on Linux) and their state.
    others: [(u8, State); 1],
}

/// What `look` finds, kept in `cell` once found; while nothing is found, the next call looks
/// again. (A failed lookup was kept for good: the first one runs before any plug-in has loaded
/// libGL, so GLX was never seen for the rest of the run - #837.)
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn found_once<T>(cell: &'static std::sync::OnceLock<T>, look: impl FnOnce() -> Option<T>) -> Option<&'static T> {
    if let Some(t) = cell.get() {
        return Some(t);
    }
    let t = look()?;
    Some(cell.get_or_init(|| t))
}

#[cfg(test)]
thread_local! {
    /// For tests: a stand-in for each API's state on this thread (by its number), the system
    /// then having EGL and GLX, as Linux has.
    static FAKE: std::cell::Cell<Option<[State; 5]>> = const { std::cell::Cell::new(None) };
    /// For tests: how often a context was made current again, and let go of.
    static MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static RELEASED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The APIs this system has, in the order a first keep looks for AbleCraft's.
fn apis() -> &'static [u8] {
    #[cfg(test)]
    if FAKE.with(|f| f.get()).is_some() {
        return &[EGL, GLX];
    }
    sys::APIS
}

/// API `api`'s current state on this thread.
fn state(api: u8) -> State {
    #[cfg(test)]
    if let Some(f) = FAKE.with(|f| f.get()) {
        return f[api as usize];
    }
    sys::state(api)
}

/// Makes `s` current on this thread again (and so the API GL calls go to).
fn make_current(s: Saved) {
    #[cfg(test)]
    if let Some(mut f) = FAKE.with(|f| f.get()) {
        f[s.0 as usize] = Some(s.1);
        FAKE.with(|x| x.set(Some(f)));
        MADE.with(|m| m.set(m.get() + 1));
        return;
    }
    sys::make_current(s);
}

/// Lets go of API `api`'s current context (`st`): none current in it.
fn release(api: u8, st: [usize; 4]) {
    #[cfg(test)]
    if let Some(mut f) = FAKE.with(|f| f.get()) {
        f[api as usize] = None;
        FAKE.with(|x| x.set(Some(f)));
        RELEASED.with(|m| m.set(m.get() + 1));
        return;
    }
    sys::release(api, st);
}

/// For other modules' tests: glkeep's stand-in EGL and GLX (as the tests below use), so an engine
/// test can play a plug-in that switches the context and check it comes back (#997).
#[cfg(test)]
pub(crate) mod fake {
    use super::*;

    /// The stand-ins' state on this thread: `egl` and `glx` current.
    pub fn set(egl: State, glx: State) {
        let mut f = [None; 5];
        f[EGL as usize] = egl;
        f[GLX as usize] = glx;
        FAKE.with(|x| x.set(Some(f)));
    }

    /// API `api`'s current context in the stand-ins now.
    pub fn now(api: u8) -> State {
        FAKE.with(|f| f.get()).and_then(|f| f[api as usize])
    }

    /// AbleCraft's EGL context `ours` current on this thread (EGL and GLX stand-ins, AbleCraft's
    /// API not yet known).
    pub fn start(ours: [usize; 4]) {
        OURS.with(|o| o.set(0));
        set(Some(ours), None);
    }

    /// What a plug-in's teardown leaves current in EGL: its own context, or none.
    pub fn switch_egl(to: State) {
        set(to, now(GLX));
    }

    /// EGL's current context on this thread now.
    pub fn egl() -> State {
        now(EGL)
    }

    /// Back to the real APIs.
    pub fn end() {
        FAKE.with(|x| x.set(None));
        OURS.with(|o| o.set(0));
    }
}

impl GlKeep {
    pub fn new() -> Self {
        let mut ours = OURS.with(|o| o.get());
        if ours == 0
            && let Some(a) = apis().iter().copied().find(|&a| state(a).is_some()) {
                OURS.with(|o| o.set(a));
                ours = a;
            }
        let saved = if ours == 0 { None } else { state(ours).map(|st| (ours, st)) };
        let mut others = [(0u8, None); 1];
        for (slot, &a) in others.iter_mut().zip(apis().iter().filter(|&&a| a != ours)) {
            *slot = (a, state(a));
        }
        // (with libglvnd one thread can't have an EGL and a GLX context current at once: while
        // AbleCraft's is current, a plug-in's own make-current in the other API fails - BadAccess
        // from GLX, which Xlib's default handler ends the program on, EGL_BAD_ACCESS from EGL.
        // So where both exist AbleCraft's is let go of for the call, and `drop` makes it current
        // again - found by the real EGL/GLX tests, #727)
        if let Some(s) = saved
            && apis().len() > 1 {
                release(s.0, s.1);
            }
        GlKeep { saved, others }
    }

    /// Whether a context was current when this was made (only then is there one to restore).
    #[cfg(test)]
    pub fn had_context(&self) -> bool {
        self.saved.is_some()
    }
}

impl Default for GlKeep {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for GlKeep {
    fn drop(&mut self) {
        let Some(s) = self.saved else { return };
        let mut changed = state(s.0) != Some(s.1);
        for &(a, before) in &self.others {
            if a == 0 {
                continue;
            }
            let now = state(a);
            if now != before {
                changed = true;
                // (a context the call made current in the other API: let go of, so it isn't
                // left current - nor taken for AbleCraft's later - #788)
                if let Some(st) = now {
                    release(a, st);
                }
            }
        }
        if changed {
            make_current(s);
        }
    }
}

#[cfg(windows)]
mod sys {
    use super::{Saved, State, WGL};

    #[cfg(test)]
    pub const KEEPS: bool = true;
    pub const APIS: &[u8] = &[WGL];

    #[link(name = "opengl32")]
    unsafe extern "system" {
        fn wglGetCurrentContext() -> *mut std::ffi::c_void;
        fn wglGetCurrentDC() -> *mut std::ffi::c_void;
        fn wglMakeCurrent(hdc: *mut std::ffi::c_void, hglrc: *mut std::ffi::c_void) -> i32;
    }

    pub fn state(_: u8) -> State {
        // SAFETY: plain queries of this thread's current OpenGL context and device context
        let (dc, ctx) = unsafe { (wglGetCurrentDC(), wglGetCurrentContext()) };
        (!ctx.is_null()).then_some([dc as usize, ctx as usize, 0, 0])
    }

    /// (one API only: nothing else to let go of)
    pub fn release(_: u8, _: [usize; 4]) {}

    pub fn make_current(s: Saved) {
        // SAFETY: making current again the very context (and device context) that was current on
        // this thread a moment ago; both are still alive (AbleCraft's window owns them)
        unsafe {
            wglMakeCurrent(s.1[0] as *mut _, s.1[1] as *mut _);
        }
    }
}

#[cfg(target_os = "linux")]
mod sys {
    //! EGL (Wayland, and X11 through EGL) and GLX (X11), each looked up only in a library the
    //! program has already loaded - nothing is loaded here - so a system without one is fine.
    use super::{EGL, GLX, Saved, State};
    use std::ffi::{CStr, c_char, c_int, c_ulong, c_void};
    use std::sync::OnceLock;

    #[cfg(test)]
    pub const KEEPS: bool = true;
    pub const APIS: &[u8] = &[EGL, GLX];

    // (in the C library - libdl on older systems - which every Rust program on Linux links)
    unsafe extern "C" {
        pub(super) fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
        pub(super) fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    const RTLD_LAZY: c_int = 1;
    const RTLD_NOLOAD: c_int = 4;
    const EGL_DRAW: i32 = 0x3059;
    const EGL_READ: i32 = 0x305A;

    type GetPtr = unsafe extern "C" fn() -> *mut c_void;
    type GetSurface = unsafe extern "C" fn(i32) -> *mut c_void;
    type EglMake = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> u32;
    type GetDrawable = unsafe extern "C" fn() -> c_ulong;
    type GlxMake = unsafe extern "C" fn(*mut c_void, c_ulong, c_ulong, *mut c_void) -> c_int;

    struct Egl {
        display: GetPtr,
        surface: GetSurface,
        context: GetPtr,
        make: EglMake,
    }

    struct Glx {
        display: GetPtr,
        draw: GetDrawable,
        read: GetDrawable,
        context: GetPtr,
        make: GlxMake,
    }

    /// A symbol of the first of `libs` already loaded that has it.
    fn sym(libs: &[&CStr], name: &CStr) -> Option<*mut c_void> {
        libs.iter().find_map(|lib| {
            // SAFETY: dlopen with RTLD_NOLOAD only hands back a library already in the process
            // (loading nothing), and dlsym looks a name up in it
            let h = unsafe { dlopen(lib.as_ptr(), RTLD_LAZY | RTLD_NOLOAD) };
            if h.is_null() {
                return None;
            }
            let p = unsafe { dlsym(h, name.as_ptr()) };
            (!p.is_null()).then_some(p)
        })
    }

    fn egl() -> Option<&'static Egl> {
        // (a library not loaded yet is looked for again next time - #837)
        static E: OnceLock<Egl> = OnceLock::new();
        super::found_once(&E, || {
            let libs = [c"libEGL.so.1", c"libEGL.so"];
            // SAFETY: each pointer is the named EGL entry point, whose signature is the one given
            unsafe {
                Some(Egl {
                    display: std::mem::transmute::<*mut c_void, GetPtr>(sym(&libs, c"eglGetCurrentDisplay")?),
                    surface: std::mem::transmute::<*mut c_void, GetSurface>(sym(&libs, c"eglGetCurrentSurface")?),
                    context: std::mem::transmute::<*mut c_void, GetPtr>(sym(&libs, c"eglGetCurrentContext")?),
                    make: std::mem::transmute::<*mut c_void, EglMake>(sym(&libs, c"eglMakeCurrent")?),
                })
            }
        })
    }

    fn glx() -> Option<&'static Glx> {
        // (a library not loaded yet is looked for again next time: a plug-in loads libGL later
        // - #837)
        static G: OnceLock<Glx> = OnceLock::new();
        super::found_once(&G, || {
            let libs = [c"libGLX.so.0", c"libGL.so.1", c"libGL.so"];
            // SAFETY: each pointer is the named GLX entry point, whose signature is the one given
            unsafe {
                Some(Glx {
                    display: std::mem::transmute::<*mut c_void, GetPtr>(sym(&libs, c"glXGetCurrentDisplay")?),
                    draw: std::mem::transmute::<*mut c_void, GetDrawable>(sym(&libs, c"glXGetCurrentDrawable")?),
                    read: std::mem::transmute::<*mut c_void, GetDrawable>(sym(&libs, c"glXGetCurrentReadDrawable")?),
                    context: std::mem::transmute::<*mut c_void, GetPtr>(sym(&libs, c"glXGetCurrentContext")?),
                    make: std::mem::transmute::<*mut c_void, GlxMake>(sym(&libs, c"glXMakeContextCurrent")?),
                })
            }
        })
    }

    /// EGL's or GLX's current state on this thread (each keeps its own).
    pub fn state(api: u8) -> State {
        // SAFETY: plain queries of this thread's current EGL / GLX state
        unsafe {
            match api {
                EGL => {
                    let e = egl()?;
                    let ctx = (e.context)();
                    (!ctx.is_null()).then(|| [(e.display)() as usize, (e.surface)(EGL_DRAW) as usize, (e.surface)(EGL_READ) as usize, ctx as usize])
                }
                GLX => {
                    let g = glx()?;
                    let ctx = (g.context)();
                    (!ctx.is_null()).then(|| [(g.display)() as usize, (g.draw)() as usize, (g.read)() as usize, ctx as usize])
                }
                _ => None,
            }
        }
    }

    /// Lets go of EGL's or GLX's current context on this thread (no surface, no context), on
    /// the display it was current on.
    pub fn release(api: u8, st: [usize; 4]) {
        let dpy = st[0];
        // SAFETY: making no context current on the display the context was current on; nothing
        // is destroyed, and the plug-in makes its context current again when it next draws
        unsafe {
            match api {
                EGL => {
                    if let Some(e) = egl() {
                        (e.make)(dpy as *mut _, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
                    }
                }
                GLX => {
                    if let Some(g) = glx() {
                        (g.make)(dpy as *mut _, 0, 0, std::ptr::null_mut());
                    }
                }
                _ => {}
            }
        }
    }

    pub fn make_current(s: Saved) {
        let [dpy, draw, read, ctx] = s.1;
        // SAFETY: making current again the very context, display and surfaces that were current
        // on this thread a moment ago; AbleCraft's window still owns them
        unsafe {
            match s.0 {
                EGL => {
                    if let Some(e) = egl() {
                        (e.make)(dpy as *mut _, draw as *mut _, read as *mut _, ctx as *mut _);
                    }
                }
                GLX => {
                    if let Some(g) = glx() {
                        (g.make)(dpy as *mut _, draw as c_ulong, read as c_ulong, ctx as *mut _);
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod sys {
    use super::{CGL, Saved, State};
    use std::ffi::c_void;

    #[cfg(test)]
    pub const KEEPS: bool = true;
    pub const APIS: &[u8] = &[CGL];

    #[link(name = "OpenGL", kind = "framework")]
    unsafe extern "C" {
        fn CGLGetCurrentContext() -> *mut c_void;
        fn CGLSetCurrentContext(ctx: *mut c_void) -> i32;
    }

    pub fn state(_: u8) -> State {
        // SAFETY: a plain query of this thread's current CGL context
        let ctx = unsafe { CGLGetCurrentContext() };
        (!ctx.is_null()).then_some([ctx as usize, 0, 0, 0])
    }

    /// (one API only: nothing else to let go of)
    pub fn release(_: u8, _: [usize; 4]) {}

    pub fn make_current(s: Saved) {
        // SAFETY: making current again the context that was current on this thread a moment ago
        // (AbleCraft's window's, still alive)
        unsafe {
            CGLSetCurrentContext(s.1[0] as *mut _);
        }
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod sys {
    use super::{Saved, State};

    #[cfg(test)]
    pub const KEEPS: bool = false;
    pub const APIS: &[u8] = &[];

    pub fn state(_: u8) -> State {
        None
    }

    pub fn release(_: u8, _: [usize; 4]) {}

    pub fn make_current(_: Saved) {}
}

#[cfg(test)]
mod found_once_tests {
    /// A lookup that fails first (the library not loaded yet) is made again on the next call,
    /// and what it then finds is kept (#837: the first failure was kept for good, so on Linux
    /// GLX loaded later by a plug-in was never seen).
    #[test]
    fn a_failed_lookup_is_tried_again_and_a_found_one_kept() {
        static CELL: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        let tries = std::cell::Cell::new(0);
        let look = |found: bool| {
            tries.set(tries.get() + 1);
            found.then_some(7u32)
        };
        assert_eq!(super::found_once(&CELL, || look(false)), None, "not loaded yet");
        assert_eq!(super::found_once(&CELL, || look(true)), Some(&7), "looked for again, and found");
        assert_eq!(super::found_once(&CELL, || look(false)), Some(&7), "kept once found");
        assert_eq!(tries.get(), 2, "not looked for again once found");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AbleCraft's API forgotten on this thread and the make-current / let-go counters zeroed.
    fn fresh() {
        OURS.with(|o| o.set(0));
        MADE.with(|m| m.set(0));
        RELEASED.with(|m| m.set(0));
    }

    #[test]
    fn keeping_with_no_context_is_harmless() {
        // a test thread has no OpenGL context: nothing to keep, nothing restored
        let k = super::GlKeep::new();
        assert!(!k.had_context());
        drop(k);
    }

    /// A plug-in call that switches the current context to its own - or to none - leaves
    /// AbleCraft's current again when it returns.
    #[test]
    fn the_context_comes_back_after_a_switch() {
        let ours = [1, 2, 2, 3];
        for theirs in [Some([1, 9, 9, 8]), None] {
            fresh();
            fake::set(Some(ours), None);
            {
                let keep = GlKeep::new();
                assert!(keep.had_context());
                // the plug-in's editor makes its own context current, or none
                fake::set(theirs, None);
            }
            assert_eq!(fake::now(EGL), Some(ours), "ours is current again after {theirs:?}");
        }
        fake::end();
    }

    /// AbleCraft drawing through EGL, a plug-in's editor making a GLX context current: EGL's
    /// own current context is unchanged, but GL calls now go to GLX - the plug-in's GLX context
    /// is let go of and AbleCraft's made current again (#727, on Linux).
    #[test]
    fn a_glx_plug_in_beside_egl_gives_the_context_back() {
        let ours = [1, 2, 2, 3];
        fresh();
        fake::set(Some(ours), None);
        {
            let _keep = GlKeep::new();
            // the editor's glXMakeContextCurrent: EGL as it was, GLX now has its context
            fake::set(Some(ours), Some([7, 70, 70, 77]));
        }
        assert_eq!(MADE.with(|m| m.get()), 1, "AbleCraft's EGL context made current again");
        assert_eq!(fake::now(GLX), None, "the plug-in's GLX context let go of");
        // a call that did nothing: AbleCraft's, let go of for it, is current again after it
        MADE.with(|m| m.set(0));
        drop(GlKeep::new());
        assert_eq!(MADE.with(|m| m.get()), 1, "made current again after a call that did nothing");
        assert_eq!(fake::now(EGL), Some(ours));
        fake::end();
    }

    /// Where EGL and GLX both exist (Linux), AbleCraft's context is let go of for the plug-in
    /// call - with libglvnd a plug-in can't make a context of the other API current while it is
    /// (BadAccess, and Xlib's default handler ends the program) - and current again after it
    /// (#727: found by the real EGL/GLX tests).
    #[test]
    fn where_both_apis_exist_ours_is_let_go_of_for_the_call() {
        let ours = [1, 2, 2, 3];
        fresh();
        fake::set(Some(ours), None);
        {
            let _keep = GlKeep::new();
            assert_eq!(fake::now(EGL), None, "nothing current while the plug-in runs");
            assert_eq!(RELEASED.with(|m| m.get()), 1);
        }
        assert_eq!(fake::now(EGL), Some(ours), "AbleCraft's current again after it");
        fake::end();
    }

    /// AbleCraft drawing through GLX, a plug-in's editor making an EGL context current: on the
    /// way back the plug-in's EGL context is let go of and AbleCraft's GLX one made current; and
    /// a later keep - even with the plug-in's EGL context current again - saves GLX, AbleCraft's,
    /// never the plug-in's EGL context: looked for EGL first, it was saved as AbleCraft's and
    /// made current again, perhaps after the plug-in destroyed it (#788).
    #[test]
    fn a_plug_ins_egl_context_is_never_taken_for_ablecrafts_glx() {
        let (ours, theirs) = ([5, 50, 50, 55], [8, 80, 80, 88]);
        fresh();
        fake::set(None, Some(ours));
        {
            let keep = GlKeep::new();
            assert_eq!(keep.saved, Some((GLX, ours)));
            // the editor makes its EGL context current
            fake::set(Some(theirs), Some(ours));
        }
        assert_eq!(fake::now(EGL), None, "the plug-in's EGL context let go of");
        assert_eq!(fake::now(GLX), Some(ours), "AbleCraft's GLX context current");
        // the plug-in's EGL context current again before the next keep
        fake::set(Some(theirs), Some(ours));
        let keep = GlKeep::new();
        assert_eq!(keep.saved, Some((GLX, ours)), "AbleCraft's own context is the one kept");
        drop(keep);
        fake::end();
    }

    /// Every system AbleCraft ships for keeps the context: Linux and both Macs kept nothing, and
    /// the window went black there after a plug-in editor (#727).
    #[test]
    fn every_shipped_system_keeps_the_context() {
        assert!(std::hint::black_box(KEEPS_CONTEXT), "this system has no way to keep the OpenGL context");
    }
}

/// The keep with real EGL and GLX contexts (Mesa's software renderer under Xvfb on the Linux CI
/// runners, with libglvnd's real dispatch): the calls the stand-in tests above never make (#727,
/// #788). Ignored in a plain `cargo test`; CI runs them with
/// `ABLECRAFT_REAL_GL=1 xvfb-run -a -s "-screen 0 640x480x24 -noreset" cargo test glkeep::real_gl_tests -- --ignored`,
/// and then a setup that fails is a failure, not a skip.
#[cfg(all(test, target_os = "linux"))]
mod real_gl_tests {
    use super::GlKeep;
    use super::sys::{dlopen, dlsym};
    use std::ffi::{CStr, c_char, c_int, c_uint, c_ulong, c_void};

    const RTLD_NOW: c_int = 2;
    const RTLD_GLOBAL: c_int = 0x100;
    const EGL_NONE: i32 = 0x3038;
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    type P = *mut c_void;

    /// The EGL, GLX, X11 and GL calls the tests make, from the system's libraries (loaded here,
    /// as a plug-in loads libGL: that is what lets the keep's own look-up find them).
    struct Gl {
        egl_get_display: unsafe extern "C" fn(P) -> P,
        egl_initialize: unsafe extern "C" fn(P, *mut i32, *mut i32) -> u32,
        egl_get_error: unsafe extern "C" fn() -> i32,
        egl_bind_api: unsafe extern "C" fn(u32) -> u32,
        egl_choose_config: unsafe extern "C" fn(P, *const i32, *mut P, i32, *mut i32) -> u32,
        egl_create_pbuffer: unsafe extern "C" fn(P, P, *const i32) -> P,
        egl_create_context: unsafe extern "C" fn(P, P, P, *const i32) -> P,
        egl_make_current: unsafe extern "C" fn(P, P, P, P) -> u32,
        egl_current_context: unsafe extern "C" fn() -> P,
        x_open_display: unsafe extern "C" fn(*const c_char) -> P,
        x_default_screen: unsafe extern "C" fn(P) -> c_int,
        glx_choose_fb_config: unsafe extern "C" fn(P, c_int, *const c_int, *mut c_int) -> *mut P,
        glx_create_pbuffer: unsafe extern "C" fn(P, P, *const c_int) -> c_ulong,
        glx_create_new_context: unsafe extern "C" fn(P, P, c_int, P, c_int) -> P,
        glx_make_context_current: unsafe extern "C" fn(P, c_ulong, c_ulong, P) -> c_int,
        glx_current_context: unsafe extern "C" fn() -> P,
        gl_clear_color: unsafe extern "C" fn(f32, f32, f32, f32),
        gl_clear: unsafe extern "C" fn(c_uint),
        gl_finish: unsafe extern "C" fn(),
        gl_read_pixels: unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_uint, c_uint, *mut c_void),
    }

    /// AbleCraft's side (EGL) and a plug-in's (GLX): each a 4 x 4 off-screen surface with its
    /// own context.
    struct Scene {
        gl: Gl,
        egl_dpy: P,
        egl_surf: P,
        egl_ctx: P,
        x_dpy: P,
        glx_pb: c_ulong,
        glx_ctx: P,
    }

    fn open(lib: &CStr) -> Result<P, String> {
        // SAFETY: loading a system library by name, as a plug-in does
        let h = unsafe { dlopen(lib.as_ptr(), RTLD_NOW | RTLD_GLOBAL) };
        if h.is_null() { Err(format!("{lib:?} isn't there")) } else { Ok(h) }
    }

    fn sym<T: Copy>(h: P, name: &CStr) -> Result<T, String> {
        // SAFETY: a look-up in a library this test loaded
        let p = unsafe { dlsym(h, name.as_ptr()) };
        if p.is_null() {
            return Err(format!("no {name:?}"));
        }
        assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<P>());
        // SAFETY: `T` is the function pointer type of the named entry point (the C signature)
        Ok(unsafe { std::mem::transmute_copy::<P, T>(&p) })
    }

    fn load() -> Result<Gl, String> {
        let (egl, gl, x) = (open(c"libEGL.so.1")?, open(c"libGL.so.1")?, open(c"libX11.so.6")?);
        Ok(Gl {
            egl_get_display: sym(egl, c"eglGetDisplay")?,
            egl_initialize: sym(egl, c"eglInitialize")?,
            egl_get_error: sym(egl, c"eglGetError")?,
            egl_bind_api: sym(egl, c"eglBindAPI")?,
            egl_choose_config: sym(egl, c"eglChooseConfig")?,
            egl_create_pbuffer: sym(egl, c"eglCreatePbufferSurface")?,
            egl_create_context: sym(egl, c"eglCreateContext")?,
            egl_make_current: sym(egl, c"eglMakeCurrent")?,
            egl_current_context: sym(egl, c"eglGetCurrentContext")?,
            x_open_display: sym(x, c"XOpenDisplay")?,
            x_default_screen: sym(x, c"XDefaultScreen")?,
            glx_choose_fb_config: sym(gl, c"glXChooseFBConfig")?,
            glx_create_pbuffer: sym(gl, c"glXCreatePbuffer")?,
            glx_create_new_context: sym(gl, c"glXCreateNewContext")?,
            glx_make_context_current: sym(gl, c"glXMakeContextCurrent")?,
            glx_current_context: sym(gl, c"glXGetCurrentContext")?,
            gl_clear_color: sym(gl, c"glClearColor")?,
            gl_clear: sym(gl, c"glClear")?,
            gl_finish: sym(gl, c"glFinish")?,
            gl_read_pixels: sym(gl, c"glReadPixels")?,
        })
    }

    /// What `ask` gives once it gives something: asked every 50 ms, for 10 seconds at the most.
    fn soon<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
        (0..200).find_map(|k| {
            if k > 0 {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            ask()
        })
    }

    #[test]
    fn a_display_that_is_late_is_waited_for() {
        let mut asked = 0;
        assert_eq!(soon(|| { asked += 1; (asked == 4).then_some(asked) }), Some(4));
    }

    fn scene() -> Result<Scene, String> {
        let gl = load()?;
        // SAFETY: the documented EGL / GLX / Xlib set-up calls, each checked before the next uses
        // what it made; every attribute list ends with its terminator
        unsafe {
            // (the X server first, and it is waited for: Xvfb has only just started, and starts afresh when
            // its last client leaves. The first test found no EGL display once, and the second, a moment
            // later, did. With none here at all - outside CI - nothing is waited for)
            let there = std::env::var_os("ABLECRAFT_REAL_GL").is_some();
            let x_dpy = if there { soon(|| Some((gl.x_open_display)(std::ptr::null())).filter(|d| !d.is_null())) } else { Some((gl.x_open_display)(std::ptr::null())) };
            let Some(x_dpy) = x_dpy.filter(|d| !d.is_null()) else {
                return Err("no X display (run under xvfb-run)".into());
            };
            let mut why = 0;
            let mut egl = || {
                let dpy = (gl.egl_get_display)(std::ptr::null_mut());
                let (mut major, mut minor) = (0, 0);
                let ready = !dpy.is_null() && (gl.egl_initialize)(dpy, &mut major, &mut minor) != 0;
                if !ready {
                    why = (gl.egl_get_error)();
                }
                ready.then_some(dpy)
            };
            let egl_dpy = if there { soon(egl) } else { egl() };
            let Some(egl_dpy) = egl_dpy else {
                return Err(format!("no EGL display (error {why:#x})"));
            };
            if (gl.egl_bind_api)(0x30A2) == 0 {
                return Err("EGL has no desktop OpenGL".into());
            }
            // pbuffer, desktop OpenGL, 8-bit colour
            let attrs = [0x3033, 1, 0x3040, 8, 0x3024, 8, 0x3023, 8, 0x3022, 8, EGL_NONE];
            let (mut cfg, mut n) = (std::ptr::null_mut(), 0);
            if (gl.egl_choose_config)(egl_dpy, attrs.as_ptr(), &mut cfg, 1, &mut n) == 0 || n < 1 {
                return Err("no EGL pbuffer config".into());
            }
            let egl_surf = (gl.egl_create_pbuffer)(egl_dpy, cfg, [0x3057, 4, 0x3056, 4, EGL_NONE].as_ptr());
            let egl_ctx = (gl.egl_create_context)(egl_dpy, cfg, std::ptr::null_mut(), [EGL_NONE].as_ptr());
            if egl_surf.is_null() || egl_ctx.is_null() {
                return Err("no EGL surface or context".into());
            }
            let fb_attrs = [0x8010, 4, 0x8011, 1, 8, 8, 9, 8, 10, 8, 0];
            let mut n = 0;
            let cfgs = (gl.glx_choose_fb_config)(x_dpy, (gl.x_default_screen)(x_dpy), fb_attrs.as_ptr(), &mut n);
            if cfgs.is_null() || n < 1 {
                return Err("no GLX pbuffer config".into());
            }
            let fb = *cfgs;
            let glx_pb = (gl.glx_create_pbuffer)(x_dpy, fb, [0x8041, 4, 0x8040, 4, 0].as_ptr());
            let glx_ctx = (gl.glx_create_new_context)(x_dpy, fb, 0x8014, std::ptr::null_mut(), 1);
            if glx_pb == 0 || glx_ctx.is_null() {
                return Err("no GLX pbuffer or context".into());
            }
            Ok(Scene { gl, egl_dpy, egl_surf, egl_ctx, x_dpy, glx_pb, glx_ctx })
        }
    }

    /// The scene, or - outside CI - None with the reason printed (CI sets ABLECRAFT_REAL_GL=1:
    /// there a set-up that fails fails the test).
    fn scene_or_skip() -> Option<Scene> {
        match scene() {
            Ok(s) => Some(s),
            Err(why) if std::env::var_os("ABLECRAFT_REAL_GL").is_some() => panic!("real GL set-up failed: {why}"),
            Err(why) => {
                eprintln!("skipped, no real GL here: {why}");
                None
            }
        }
    }

    impl Scene {
        fn egl_current(&self) {
            // SAFETY: this scene's own display, surface and context
            assert!(unsafe { (self.gl.egl_make_current)(self.egl_dpy, self.egl_surf, self.egl_surf, self.egl_ctx) } != 0, "EGL made current");
        }
        fn glx_current(&self) {
            // SAFETY: this scene's own display, pbuffer and context
            assert!(unsafe { (self.gl.glx_make_context_current)(self.x_dpy, self.glx_pb, self.glx_pb, self.glx_ctx) } != 0, "GLX made current");
        }
        /// Clears whatever surface GL calls go to now to (r, g, b).
        fn clear(&self, r: f32, g: f32, b: f32) {
            // SAFETY: plain GL calls on the current context
            unsafe {
                (self.gl.gl_clear_color)(r, g, b, 1.0);
                (self.gl.gl_clear)(0x4000);
                (self.gl.gl_finish)();
            }
        }
        /// The first pixel of the surface GL calls go to now.
        fn pixel(&self) -> [u8; 4] {
            let mut px = [0u8; 4];
            // SAFETY: one RGBA byte pixel read into a buffer of four bytes
            unsafe { (self.gl.gl_read_pixels)(0, 0, 1, 1, 0x1908, 0x1401, px.as_mut_ptr() as P) };
            px
        }
        fn egl_now(&self) -> P {
            // SAFETY: a plain query
            unsafe { (self.gl.egl_current_context)() }
        }
        fn glx_now(&self) -> P {
            // SAFETY: a plain query
            unsafe { (self.gl.glx_current_context)() }
        }
    }

    /// `f` on a thread of its own: the keep finds AbleCraft's API anew on each thread, as the
    /// window's thread does on its first keep.
    fn on_a_fresh_thread(f: impl FnOnce() + Send + 'static) {
        if let Err(e) = std::thread::spawn(f).join() {
            std::panic::resume_unwind(e);
        }
    }

    /// AbleCraft drawing through EGL, a plug-in's editor making its GLX context current and
    /// drawing (green): once the keep is dropped AbleCraft's EGL context is current, the
    /// plug-in's GLX one is let go of, and GL calls reach AbleCraft's own surface again (blue:
    /// green would be the black window of #727).
    #[test]
    #[ignore = "real EGL and GLX: run under xvfb-run with ABLECRAFT_REAL_GL=1 (CI)"]
    fn a_real_glx_editor_beside_egl_gives_the_window_its_context_back() {
        on_a_fresh_thread(|| {
            let Some(s) = scene_or_skip() else { return };
            s.egl_current();
            s.clear(0.0, 0.0, 1.0);
            let k = GlKeep::new();
            assert!(k.saved.is_some(), "the keep found AbleCraft's EGL context");
            s.glx_current();
            s.clear(0.0, 1.0, 0.0);
            drop(k);
            assert_eq!(s.egl_now(), s.egl_ctx, "AbleCraft's EGL context current again");
            assert!(s.glx_now().is_null(), "the plug-in's GLX context let go of");
            assert_eq!(s.pixel(), BLUE, "GL calls reach AbleCraft's own surface");
        });
    }

    /// The mirror (#788): AbleCraft drawing through GLX, a plug-in's editor making an EGL context
    /// current: once the keep is dropped AbleCraft's GLX context is current, the EGL one let go
    /// of, and GL calls reach AbleCraft's surface.
    #[test]
    #[ignore = "real EGL and GLX: run under xvfb-run with ABLECRAFT_REAL_GL=1 (CI)"]
    fn a_real_egl_editor_beside_glx_gives_the_window_its_context_back() {
        on_a_fresh_thread(|| {
            let Some(s) = scene_or_skip() else { return };
            s.glx_current();
            s.clear(0.0, 0.0, 1.0);
            let k = GlKeep::new();
            assert!(k.saved.is_some(), "the keep found AbleCraft's GLX context");
            s.egl_current();
            s.clear(0.0, 1.0, 0.0);
            drop(k);
            assert_eq!(s.glx_now(), s.glx_ctx, "AbleCraft's GLX context current again");
            assert!(s.egl_now().is_null(), "the plug-in's EGL context let go of");
            assert_eq!(s.pixel(), BLUE, "GL calls reach AbleCraft's own surface");
        });
    }
}

/// The keep with real CGL contexts (they work headless on the macOS runners): a plug-in's
/// editor making its own context current, or none, and AbleCraft's comes back (#727).
#[cfg(all(test, target_os = "macos"))]
mod real_cgl_tests {
    use super::GlKeep;
    use std::ffi::c_void;

    #[link(name = "OpenGL", kind = "framework")]
    unsafe extern "C" {
        fn CGLChoosePixelFormat(attribs: *const i32, pix: *mut *mut c_void, npix: *mut i32) -> i32;
        fn CGLCreateContext(pix: *mut c_void, share: *mut c_void, ctx: *mut *mut c_void) -> i32;
        fn CGLDestroyContext(ctx: *mut c_void) -> i32;
        fn CGLDestroyPixelFormat(pix: *mut c_void) -> i32;
        fn CGLGetCurrentContext() -> *mut c_void;
        fn CGLSetCurrentContext(ctx: *mut c_void) -> i32;
    }

    /// A new CGL context (offline renderers allowed; else Apple's software renderer).
    fn context() -> *mut c_void {
        // kCGLPFAAllowOfflineRenderers; then kCGLPFARendererID = kCGLRendererGenericFloatID
        for attrs in [[96, 0, 0], [70, 0x0002_0400, 0]] {
            let (mut pix, mut n) = (std::ptr::null_mut(), 0);
            // SAFETY: a zero-ended attribute list; the pixel format is freed once the context
            // holds what it needs
            unsafe {
                if CGLChoosePixelFormat(attrs.as_ptr(), &mut pix, &mut n) != 0 || pix.is_null() {
                    continue;
                }
                let mut ctx = std::ptr::null_mut();
                let err = CGLCreateContext(pix, std::ptr::null_mut(), &mut ctx);
                CGLDestroyPixelFormat(pix);
                if err == 0 && !ctx.is_null() {
                    return ctx;
                }
            }
        }
        panic!("no CGL context could be made");
    }

    #[test]
    fn a_real_cgl_editor_gives_the_window_its_context_back() {
        let run = std::thread::spawn(|| {
            let (ours, theirs) = (context(), context());
            // SAFETY: contexts this test made, made current on this thread and destroyed after
            unsafe {
                CGLSetCurrentContext(ours);
                let k = GlKeep::new();
                CGLSetCurrentContext(theirs);
                drop(k);
                assert_eq!(CGLGetCurrentContext(), ours, "AbleCraft's context back after the editor's own");
                let k = GlKeep::new();
                CGLSetCurrentContext(std::ptr::null_mut());
                drop(k);
                assert_eq!(CGLGetCurrentContext(), ours, "and after the editor left none current");
                CGLSetCurrentContext(std::ptr::null_mut());
                CGLDestroyContext(theirs);
                CGLDestroyContext(ours);
            }
        });
        if let Err(e) = run.join() {
            std::panic::resume_unwind(e);
        }
    }
}
