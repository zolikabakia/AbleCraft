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

const WGL: u8 = 1;
const EGL: u8 = 2;
const GLX: u8 = 3;
const CGL: u8 = 4;

/// Whether this system has a way to keep the context (every system AbleCraft ships for).
pub const KEEPS_CONTEXT: bool = sys::KEEPS;

/// The state of the thread's other OpenGL API, beside the one AbleCraft draws through: on Linux
/// the GLX state while AbleCraft draws through EGL. Each API keeps its own current context, and
/// GL calls go to the one made current last, so a plug-in making a GLX context current left
/// EGL's unchanged - nothing seemed to have changed, nothing was put back, and the window went
/// black (#727). Zero where there is no other API.
type Other = [usize; 4];

/// Remembers the thread's current OpenGL context; dropping it makes that context current again
/// if something changed it - it, or the other API's state.
pub struct GlKeep {
    saved: Option<Saved>,
    other: Other,
}

#[cfg(test)]
thread_local! {
    /// For tests: a stand-in for the system's current context and other API on this thread.
    static FAKE: std::cell::Cell<Option<(Option<Saved>, Other)>> = const { std::cell::Cell::new(None) };
    /// For tests: how often a context was made current again.
    static MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The context current on this thread now, if any, and the other API's state.
fn current() -> (Option<Saved>, Other) {
    #[cfg(test)]
    if let Some(f) = FAKE.with(|f| f.get()) {
        return f;
    }
    (sys::current(), sys::other())
}

/// Makes `s` current on this thread again (and so the API GL calls go to).
fn make_current(s: Saved) {
    #[cfg(test)]
    if let Some((_, other)) = FAKE.with(|f| f.get()) {
        FAKE.with(|f| f.set(Some((Some(s), other))));
        MADE.with(|m| m.set(m.get() + 1));
        return;
    }
    sys::make_current(s);
}

impl GlKeep {
    pub fn new() -> Self {
        let (saved, other) = current();
        GlKeep { saved, other }
    }

    /// Whether a context was current when this was made (only then is there one to restore).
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
        if let Some(s) = self.saved
            && current() != (Some(s), self.other) {
                make_current(s);
            }
    }
}

#[cfg(windows)]
mod sys {
    use super::{Saved, WGL};

    pub const KEEPS: bool = true;

    #[link(name = "opengl32")]
    unsafe extern "system" {
        fn wglGetCurrentContext() -> *mut std::ffi::c_void;
        fn wglGetCurrentDC() -> *mut std::ffi::c_void;
        fn wglMakeCurrent(hdc: *mut std::ffi::c_void, hglrc: *mut std::ffi::c_void) -> i32;
    }

    pub fn current() -> Option<Saved> {
        // SAFETY: plain queries of this thread's current OpenGL context and device context
        let (dc, ctx) = unsafe { (wglGetCurrentDC(), wglGetCurrentContext()) };
        (!ctx.is_null()).then_some((WGL, [dc as usize, ctx as usize, 0, 0]))
    }

    pub fn other() -> super::Other {
        [0; 4]
    }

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
    use super::{EGL, GLX, Saved};
    use std::ffi::{CStr, c_char, c_int, c_ulong, c_void};
    use std::sync::OnceLock;

    pub const KEEPS: bool = true;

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
        static E: OnceLock<Option<Egl>> = OnceLock::new();
        E.get_or_init(|| {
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
        .as_ref()
    }

    fn glx() -> Option<&'static Glx> {
        static G: OnceLock<Option<Glx>> = OnceLock::new();
        G.get_or_init(|| {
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
        .as_ref()
    }

    pub fn current() -> Option<Saved> {
        // SAFETY: plain queries of this thread's current EGL / GLX state
        unsafe {
            if let Some(e) = egl() {
                let ctx = (e.context)();
                if !ctx.is_null() {
                    return Some((EGL, [(e.display)() as usize, (e.surface)(EGL_DRAW) as usize, (e.surface)(EGL_READ) as usize, ctx as usize]));
                }
            }
            if let Some(g) = glx() {
                let ctx = (g.context)();
                if !ctx.is_null() {
                    return Some((GLX, [(g.display)() as usize, (g.draw)() as usize, (g.read)() as usize, ctx as usize]));
                }
            }
        }
        None
    }

    /// The GLX state, whatever `current` found: EGL comes first there, and a plug-in making a
    /// GLX context current leaves EGL's as it was (#727).
    pub fn other() -> super::Other {
        // SAFETY: plain queries of this thread's current GLX state
        unsafe {
            match glx() {
                Some(g) => [(g.display)() as usize, (g.draw)() as usize, (g.read)() as usize, (g.context)() as usize],
                None => [0; 4],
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
    use super::{CGL, Saved};
    use std::ffi::c_void;

    pub const KEEPS: bool = true;

    #[link(name = "OpenGL", kind = "framework")]
    unsafe extern "C" {
        fn CGLGetCurrentContext() -> *mut c_void;
        fn CGLSetCurrentContext(ctx: *mut c_void) -> i32;
    }

    pub fn current() -> Option<Saved> {
        // SAFETY: a plain query of this thread's current CGL context
        let ctx = unsafe { CGLGetCurrentContext() };
        (!ctx.is_null()).then_some((CGL, [ctx as usize, 0, 0, 0]))
    }

    pub fn other() -> super::Other {
        [0; 4]
    }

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
    use super::Saved;

    pub const KEEPS: bool = false;

    pub fn current() -> Option<Saved> {
        None
    }

    pub fn other() -> super::Other {
        [0; 4]
    }

    pub fn make_current(_: Saved) {}
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let ours = (EGL, [1, 2, 2, 3]);
        for theirs in [Some((EGL, [1, 9, 9, 8])), None] {
            FAKE.with(|f| f.set(Some((Some(ours), [0; 4]))));
            {
                let keep = GlKeep::new();
                assert!(keep.had_context());
                // the plug-in's editor makes its own context current, or none
                FAKE.with(|f| f.set(Some((theirs, [0; 4]))));
            }
            assert_eq!(FAKE.with(|f| f.get()).and_then(|f| f.0), Some(ours), "ours is current again after {theirs:?}");
        }
        FAKE.with(|f| f.set(None));
    }

    /// AbleCraft drawing through EGL, a plug-in's editor making a GLX context current: EGL's
    /// own current context is unchanged, but GL calls now go to GLX - AbleCraft's context is
    /// made current again (#727, on Linux).
    #[test]
    fn a_glx_plug_in_beside_egl_gives_the_context_back() {
        let ours = (EGL, [1, 2, 2, 3]);
        FAKE.with(|f| f.set(Some((Some(ours), [0; 4]))));
        MADE.with(|m| m.set(0));
        {
            let _keep = GlKeep::new();
            // the editor's glXMakeContextCurrent: EGL as it was, GLX now has its context
            FAKE.with(|f| f.set(Some((Some(ours), [7, 70, 70, 77]))));
        }
        assert_eq!(MADE.with(|m| m.get()), 1, "AbleCraft's EGL context made current again");
        // nothing changed at all: nothing to do
        MADE.with(|m| m.set(0));
        FAKE.with(|f| f.set(Some((Some(ours), [0; 4]))));
        drop(GlKeep::new());
        assert_eq!(MADE.with(|m| m.get()), 0, "left alone when nothing changed");
        FAKE.with(|f| f.set(None));
    }

    /// Every system AbleCraft ships for keeps the context: Linux and both Macs kept nothing, and
    /// the window went black there after a plug-in editor (#727).
    #[test]
    fn every_shipped_system_keeps_the_context() {
        assert!(std::hint::black_box(KEEPS_CONTEXT), "this system has no way to keep the OpenGL context");
    }
}
