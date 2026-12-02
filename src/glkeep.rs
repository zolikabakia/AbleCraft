//! Keeps AbleCraft's OpenGL drawing context through calls into hosted plug-ins' own windows.
//!
//! (The person's report: closing a plug-in's window turned AbleCraft's window black.) Many
//! plug-in editors draw with OpenGL on the same thread as AbleCraft; opening, servicing or
//! closing them switches the thread's current OpenGL context to theirs - or to none - and
//! AbleCraft, which only sets its context when it starts, would then draw into nothing. A
//! [`GlKeep`] remembers the context before such a call and puts it back afterwards.

/// Remembers the thread's current OpenGL context; dropping it makes that context current again
/// if something changed it.
pub struct GlKeep {
    #[cfg(windows)]
    saved: (*mut std::ffi::c_void, *mut std::ffi::c_void),
}

#[cfg(windows)]
#[link(name = "opengl32")]
unsafe extern "system" {
    fn wglGetCurrentContext() -> *mut std::ffi::c_void;
    fn wglGetCurrentDC() -> *mut std::ffi::c_void;
    fn wglMakeCurrent(hdc: *mut std::ffi::c_void, hglrc: *mut std::ffi::c_void) -> i32;
}

impl GlKeep {
    pub fn new() -> Self {
        #[cfg(windows)]
        {
            // SAFETY: plain queries of this thread's current OpenGL context and device context
            let saved = unsafe { (wglGetCurrentDC(), wglGetCurrentContext()) };
            GlKeep { saved }
        }
        #[cfg(not(windows))]
        GlKeep {}
    }

    /// Whether a context was current when this was made (only then is there one to restore).
    pub fn had_context(&self) -> bool {
        #[cfg(windows)]
        {
            !self.saved.1.is_null()
        }
        #[cfg(not(windows))]
        false
    }
}

impl Default for GlKeep {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for GlKeep {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            let (dc, ctx) = self.saved;
            if ctx.is_null() {
                return;
            }
            // SAFETY: queries, then making current again the very context (and device context)
            // that was current on this thread a moment ago; both are still alive (AbleCraft's
            // window owns them)
            unsafe {
                if wglGetCurrentContext() != ctx || wglGetCurrentDC() != dc {
                    wglMakeCurrent(dc, ctx);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeping_with_no_context_is_harmless() {
        // a test thread has no OpenGL context: nothing to keep, nothing restored
        let k = super::GlKeep::new();
        assert!(!k.had_context());
        drop(k);
    }
}
