//! The computer MIDI keyboard while a hosted plug-in's own window is in front.
//!
//! (The person's report: editing a sound in a plug-in's window, the keys didn't play it - they
//! had to click back into AbleCraft first.) A plug-in's window takes the keyboard, so AbleCraft's
//! window gets no key events then. While such a window of AbleCraft's own is in front, the note
//! keys are read from the system instead, each frame (see `App::plugin_window_keys`).

/// Whether the window in front belongs to this process but isn't one of AbleCraft's own windows
/// (whose keys come through egui): a plug-in's editor, when one is open.
pub fn own_other_window_in_front() -> bool {
    #[cfg(windows)]
    {
        // SAFETY: plain queries: the foreground window (may be null), its process id and its
        // title, written into locals
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_null() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, &mut pid);
            if pid != GetCurrentProcessId() {
                return false;
            }
            let mut buf = [0u16; 256];
            let n = GetWindowTextW(fg, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
            !is_ablecraft_window(&String::from_utf16_lossy(&buf[..n.min(buf.len())]))
        }
    }
    #[cfg(not(windows))]
    false
}

/// Whether a window title is one of AbleCraft's own windows - the main one, the popped-out
/// Console, the second window ("AbleCraft - ..."), whose typing reaches egui - and not a
/// plug-in's editor: typing in the Console's Find box played notes (#603).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn is_ablecraft_window(title: &str) -> bool {
    title.starts_with("AbleCraft")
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
    fn GetWindowTextW(hwnd: *mut std::ffi::c_void, text: *mut u16, max: i32) -> i32;
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcessId() -> u32;
}

#[cfg(test)]
mod tests {
    /// AbleCraft's own windows (the main one, the popped-out Console, the second window) are told
    /// apart from a plug-in's editor, so typing in them doesn't also play notes (#603).
    #[test]
    fn own_windows_are_not_taken_for_plugin_editors() {
        for own in ["AbleCraft", "AbleCraft - Untitled*", "AbleCraft - Console", "AbleCraft - Mixer"] {
            assert!(super::is_ablecraft_window(own), "{own}");
        }
        for plug in ["Surge XT", "Vital", "Serum 2 - Instance 1"] {
            assert!(!super::is_ablecraft_window(plug), "{plug}");
        }
    }
}
