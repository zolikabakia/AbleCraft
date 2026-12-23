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
        fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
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

    /// The stand-in: EGL's and GLX's state on this thread, AbleCraft's API not yet known.
    fn fake(egl: State, glx: State) {
        let mut f = [None; 5];
        f[EGL as usize] = egl;
        f[GLX as usize] = glx;
        FAKE.with(|x| x.set(Some(f)));
    }

    fn now(api: u8) -> State {
        FAKE.with(|f| f.get()).and_then(|f| f[api as usize])
    }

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
            fake(Some(ours), None);
            {
                let keep = GlKeep::new();
                assert!(keep.had_context());
                // the plug-in's editor makes its own context current, or none
                fake(theirs, None);
            }
            assert_eq!(now(EGL), Some(ours), "ours is current again after {theirs:?}");
        }
        FAKE.with(|f| f.set(None));
    }

    /// AbleCraft drawing through EGL, a plug-in's editor making a GLX context current: EGL's
    /// own current context is unchanged, but GL calls now go to GLX - the plug-in's GLX context
    /// is let go of and AbleCraft's made current again (#727, on Linux).
    #[test]
    fn a_glx_plug_in_beside_egl_gives_the_context_back() {
        let ours = [1, 2, 2, 3];
        fresh();
        fake(Some(ours), None);
        {
            let _keep = GlKeep::new();
            // the editor's glXMakeContextCurrent: EGL as it was, GLX now has its context
            fake(Some(ours), Some([7, 70, 70, 77]));
        }
        assert_eq!(MADE.with(|m| m.get()), 1, "AbleCraft's EGL context made current again");
        assert_eq!(now(GLX), None, "the plug-in's GLX context let go of");
        // nothing changed at all: nothing to do
        MADE.with(|m| m.set(0));
        drop(GlKeep::new());
        assert_eq!(MADE.with(|m| m.get()), 0, "left alone when nothing changed");
        FAKE.with(|f| f.set(None));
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
        fake(None, Some(ours));
        {
            let keep = GlKeep::new();
            assert_eq!(keep.saved, Some((GLX, ours)));
            // the editor makes its EGL context current
            fake(Some(theirs), Some(ours));
        }
        assert_eq!(now(EGL), None, "the plug-in's EGL context let go of");
        assert_eq!(now(GLX), Some(ours), "AbleCraft's GLX context current");
        // the plug-in's EGL context current again before the next keep
        fake(Some(theirs), Some(ours));
        let keep = GlKeep::new();
        assert_eq!(keep.saved, Some((GLX, ours)), "AbleCraft's own context is the one kept");
        drop(keep);
        FAKE.with(|f| f.set(None));
    }

    /// Every system AbleCraft ships for keeps the context: Linux and both Macs kept nothing, and
    /// the window went black there after a plug-in editor (#727).
    #[test]
    fn every_shipped_system_keeps_the_context() {
        assert!(std::hint::black_box(KEEPS_CONTEXT), "this system has no way to keep the OpenGL context");
    }
}
