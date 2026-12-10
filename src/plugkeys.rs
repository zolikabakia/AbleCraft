//! The computer MIDI keyboard while a hosted plug-in's own window is in front.
//!
//! (The person's report: editing a sound in a plug-in's window, the keys didn't play it - they
//! had to click back into AbleCraft first.) A plug-in's window takes the keyboard, so AbleCraft's
//! window gets no key events then. While such a window of AbleCraft's own is in front, the note
//! keys are read from the system instead, each frame (see `App::plugin_window_keys`).

/// Whether the window in front belongs to this process but isn't AbleCraft's own window (whose
/// keys come through egui): a plug-in's editor, when one is open.
pub fn own_other_window_in_front() -> bool {
    #[cfg(windows)]
    {
        // SAFETY: plain queries: the foreground window (may be null) and its process id, written
        // into a local
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_null() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, &mut pid);
            pid == GetCurrentProcessId()
        }
    }
    #[cfg(not(windows))]
    false
}

/// Whether `key` (a note key of the computer MIDI keyboard) is held down now.
pub fn key_down(key: egui::Key) -> bool {
    #[cfg(windows)]
    {
        let Some(vk) = virtual_key(key) else { return false };
        // SAFETY: a plain query of one key's state
        (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
    }
    #[cfg(not(windows))]
    {
        let _ = key;
        false
    }
}

/// The Windows virtual-key code of a note key (letters are their capital's code).
#[cfg(windows)]
fn virtual_key(key: egui::Key) -> Option<i32> {
    use egui::Key;
    Some(match key {
        Key::Semicolon => 0xBA,
        Key::Quote => 0xDE,
        k => {
            let name = k.name();
            let c = name.chars().next().filter(|c| name.len() == 1 && c.is_ascii_uppercase())?;
            c as i32
        }
    })
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn GetForegroundWindow() -> *mut std::ffi::c_void;
    fn GetWindowThreadProcessId(hwnd: *mut std::ffi::c_void, pid: *mut u32) -> u32;
    fn GetAsyncKeyState(vk: i32) -> i16;
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcessId() -> u32;
}
