//! Linux: the host window for plugin views, an X11 top-level window whose id is the view's
//! parent (`kPlatformTypeX11EmbedWindowID`). Added by AbleCraft: VST3 editors were not hosted on
//! Linux. Xlib is loaded at run time (`x11-dl`), so the program still starts where X11 is
//! missing (the editor then says so). One display connection serves every editor window; all
//! calls are on the main thread (VST3 views live on the UI thread). Closing a window only hides
//! it; the editor link notices in `idle` (`is_visible`), detaches the view, then destroys it.

use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::{CString, c_char, c_ulong, c_void};
use x11_dl::xlib;

pub const PLATFORM_TYPE: Option<*const c_char> = Some(vst3::Steinberg::kPlatformTypeX11EmbedWindowID);

/// Rust names the process's first thread "main"; the app runs its UI there.
pub fn on_main_thread() -> bool {
    std::thread::current().name() == Some("main")
}

struct Conn {
    x: xlib::Xlib,
    dpy: *mut xlib::Display,
    wm_protocols: xlib::Atom,
    wm_delete: xlib::Atom,
}

thread_local! {
    /// The display connection, opened with the first editor window (main thread only).
    static CONN: RefCell<Option<Conn>> = const { RefCell::new(None) };
    /// Windows the user closed (hidden, waiting for the link to free their editor).
    static CLOSED: RefCell<HashSet<c_ulong>> = RefCell::new(HashSet::new());
}

/// Runs `f` with the connection, opening it the first time.
fn with_conn<R>(f: impl FnOnce(&Conn) -> R) -> Result<R, String> {
    CONN.with(|c| {
        let mut c = c.borrow_mut();
        if c.is_none() {
            let x = xlib::Xlib::open().map_err(|e| format!("X11 (libX11) is not available: {e}"))?;
            // SAFETY: null asks Xlib for the display named by $DISPLAY.
            let dpy = unsafe { (x.XOpenDisplay)(std::ptr::null()) };
            if dpy.is_null() {
                return Err("no X11 display to show plugin editors on ($DISPLAY)".to_string());
            }
            // SAFETY: a live display; the names are NUL-terminated literals.
            let wm_protocols = unsafe { (x.XInternAtom)(dpy, c"WM_PROTOCOLS".as_ptr(), xlib::False) };
            // SAFETY: as above.
            let wm_delete = unsafe { (x.XInternAtom)(dpy, c"WM_DELETE_WINDOW".as_ptr(), xlib::False) };
            *c = Some(Conn { x, dpy, wm_protocols, wm_delete });
        }
        match c.as_ref() {
            Some(conn) => Ok(f(conn)),
            None => Err("no X11 display".to_string()),
        }
    })
}

/// Handles the window events waiting on the connection: a close asked for by the window manager
/// hides the window and marks it closed.
fn pump(conn: &Conn) {
    // SAFETY: a live display; `ev` is a zeroed event Xlib fills before it is read.
    unsafe {
        while (conn.x.XPending)(conn.dpy) > 0 {
            let mut ev: xlib::XEvent = std::mem::zeroed();
            (conn.x.XNextEvent)(conn.dpy, &mut ev);
            if ev.get_type() == xlib::ClientMessage {
                let cm = ev.client_message;
                if cm.message_type == conn.wm_protocols && cm.data.get_long(0) as xlib::Atom == conn.wm_delete {
                    (conn.x.XUnmapWindow)(conn.dpy, cm.window);
                    CLOSED.with(|s| s.borrow_mut().insert(cm.window));
                }
            }
        }
    }
}

pub struct HostWindow {
    win: c_ulong,
}

impl HostWindow {
    pub fn new(title: &str, w: f64, h: f64) -> Result<HostWindow, String> {
        let (w, h) = (w.clamp(16.0, 16_384.0) as u32, h.clamp(16.0, 16_384.0) as u32);
        let title = CString::new(title.replace('\0', "")).unwrap_or_default();
        let win = with_conn(|c| {
            // SAFETY: a live display; the window is a plain child of the root, owned by us until
            // `close`; the protocol atom array and the title outlive their calls.
            unsafe {
                let screen = (c.x.XDefaultScreen)(c.dpy);
                let root = (c.x.XRootWindow)(c.dpy, screen);
                let black = (c.x.XBlackPixel)(c.dpy, screen);
                let win = (c.x.XCreateSimpleWindow)(c.dpy, root, 0, 0, w, h, 0, black, black);
                if win == 0 {
                    return 0;
                }
                let mut protocols = [c.wm_delete];
                (c.x.XSetWMProtocols)(c.dpy, win, protocols.as_mut_ptr(), 1);
                (c.x.XStoreName)(c.dpy, win, title.as_ptr());
                (c.x.XSelectInput)(c.dpy, win, xlib::StructureNotifyMask);
                (c.x.XMapRaised)(c.dpy, win);
                (c.x.XFlush)(c.dpy);
                win
            }
        })?;
        if win == 0 {
            return Err("X11 could not create the editor window".to_string());
        }
        Ok(HostWindow { win })
    }

    /// The window's id as a pointer (for `resize`).
    pub fn raw(&self) -> *mut c_void {
        self.win as *mut c_void
    }

    /// The view's parent: the X11 window id, passed as a pointer-sized value (VST3's rule for
    /// `kPlatformTypeX11EmbedWindowID`).
    pub fn parent(&self) -> *mut c_void {
        self.win as *mut c_void
    }

    pub fn raise(&self) {
        CLOSED.with(|s| s.borrow_mut().remove(&self.win));
        let _ = with_conn(|c| {
            // SAFETY: a live display and our own window.
            unsafe {
                (c.x.XMapRaised)(c.dpy, self.win);
                (c.x.XFlush)(c.dpy);
            }
        });
    }

    pub fn is_visible(&self) -> bool {
        let _ = with_conn(pump);
        !CLOSED.with(|s| s.borrow().contains(&self.win))
    }

    pub fn close(self) {
        CLOSED.with(|s| s.borrow_mut().remove(&self.win));
        let _ = with_conn(|c| {
            // SAFETY: a live display and our own window, destroyed once (`self` is consumed).
            unsafe {
                (c.x.XDestroyWindow)(c.dpy, self.win);
                (c.x.XFlush)(c.dpy);
            }
        });
    }
}

pub fn resize(window: *mut c_void, w: f64, h: f64) {
    let (w, h) = (w.clamp(16.0, 16_384.0) as u32, h.clamp(16.0, 16_384.0) as u32);
    let _ = with_conn(|c| {
        // SAFETY: a live display; `window` is one of our editor windows (see `raw`).
        unsafe {
            (c.x.XResizeWindow)(c.dpy, window as c_ulong, w, h);
            (c.x.XFlush)(c.dpy);
        }
    });
}
