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
        const SCAN_TO_VK: u32 = 1;
        // SAFETY: a plain look-up in the keyboard layout's table
        let Some(vk) = virtual_key(key, |scan| unsafe { MapVirtualKeyW(scan, SCAN_TO_VK) }) else { return false };
        // SAFETY: a plain query of one key's state
        (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
    }
    #[cfg(not(windows))]
    {
        let _ = key;
        false
    }
}

/// Whether Ctrl, Alt or the Windows key is held: a key pressed now is a shortcut in the
/// plug-in's window, not a note (#1085).
pub fn shortcut_held() -> bool {
    #[cfg(windows)]
    {
        // (VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN)
        // SAFETY: plain queries of one key's state each
        [0x11, 0x12, 0x5B, 0x5C].iter().any(|&vk| (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0)
    }
    #[cfg(not(windows))]
    false
}

/// What a note key does now: start its note (`Some(true)`), end it (`Some(false)`), or nothing.
/// `down`: the key is down; `held`: its note sounds; `shortcut`: a modifier is held. A key
/// pressed as part of a shortcut (kept in `in_shortcut`) starts nothing until it has been let go,
/// also when the modifier goes up first; one whose note sounds always ends it.
pub fn note_key(in_shortcut: &mut Vec<egui::Key>, key: egui::Key, down: bool, held: bool, shortcut: bool) -> Option<bool> {
    let at = in_shortcut.iter().position(|k| *k == key);
    if !down {
        if let Some(k) = at {
            in_shortcut.swap_remove(k);
        }
        return held.then_some(false);
    }
    if held || at.is_some() {
        return None;
    }
    if shortcut {
        in_shortcut.push(key);
        return None;
    }
    Some(true)
}

#[cfg(test)]
mod shortcut_tests {
    use super::*;

    /// A shortcut's key plays no note, whichever key goes up first; a plain one plays and ends,
    /// also when a modifier went down meanwhile (#1085).
    #[test]
    fn a_shortcut_in_a_plug_ins_window_plays_no_note() {
        let mut s = vec![];
        let k = egui::Key::S;
        assert_eq!(note_key(&mut s, k, true, false, true), None);
        assert_eq!(note_key(&mut s, k, true, false, false), None, "Ctrl up first");
        assert_eq!(note_key(&mut s, k, false, false, false), None);
        assert_eq!(note_key(&mut s, k, true, false, false), Some(true));
        assert_eq!(note_key(&mut s, k, true, true, true), None);
        assert_eq!(note_key(&mut s, k, false, true, true), Some(false));
    }
}

/// The Windows virtual-key code of a note key: whatever the keyboard's layout has where `key` sits on
/// a QWERTY one, as AbleCraft's own window goes by. Asked for by its letter, the notes lay elsewhere
/// on an AZERTY keyboard while a plug-in's window was in front (#1523). `layout` gives the
/// virtual-key code of a scan code, 0 for none.
#[cfg_attr(not(windows), allow(dead_code))]
fn virtual_key(key: egui::Key, layout: impl Fn(u32) -> u32) -> Option<i32> {
    Some(layout(scan_code(key)?)).filter(|vk| *vk != 0).map(|vk| vk as i32)
}

/// Where a note key sits, as the scan code every PC keyboard sends from there.
#[cfg_attr(not(windows), allow(dead_code))]
fn scan_code(key: egui::Key) -> Option<u32> {
    use egui::Key::*;
    // (each row's keys in order, the first one's code before them)
    const ROWS: [(u32, &[egui::Key]); 2] = [(0x10, &[Q, W, E, R, T, Y, U, I, O, P]), (0x1E, &[A, S, D, F, G, H, J, K, L, Semicolon, Quote])];
    ROWS.iter().find_map(|(first, keys)| keys.iter().position(|k| *k == key).map(|n| first + n as u32))
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn GetForegroundWindow() -> *mut std::ffi::c_void;
    fn GetWindowThreadProcessId(hwnd: *mut std::ffi::c_void, pid: *mut u32) -> u32;
    fn GetAsyncKeyState(vk: i32) -> i16;
    fn MapVirtualKeyW(code: u32, how: u32) -> u32;
    fn GetWindowTextW(hwnd: *mut std::ffi::c_void, text: *mut u16, max: i32) -> i32;
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcessId() -> u32;
}

#[cfg(test)]
mod tests {
    /// The note keys lie where they sit on the keyboard, whatever its layout types there: on an
    /// AZERTY one the key left of S types Q (#1523).
    #[test]
    fn note_keys_go_by_where_they_sit() {
        use egui::Key;
        let rows = |top: &'static [u8], home: &'static [u8]| move |scan: u32| -> u32 {
            let row = if scan >= 0x1E { home.get(scan as usize - 0x1E) } else { top.get(scan as usize - 0x10) };
            row.map_or(0, |k| *k as u32)
        };
        let azerty = rows(b"AZERTYUIOP", b"QSDFGHJKLM");
        let qwertz = rows(b"QWERTZUIOP", b"ASDFGHJKL");
        let qwerty = rows(b"QWERTYUIOP", b"ASDFGHJKL\xBA\xDE");
        let vk = super::virtual_key;
        assert_eq!([Key::A, Key::W, Key::S, Key::Semicolon].map(|k| vk(k, &azerty)), b"QZSM".map(|c| Some(c as i32)));
        assert_eq!([Key::Y, Key::T, Key::Semicolon].map(|k| vk(k, &qwertz)), [Some(b'Z' as i32), Some(b'T' as i32), None]);
        for (key, _) in crate::app::NOTE_KEYS {
            let own = match key {
                Key::Semicolon => 0xBA,
                Key::Quote => 0xDE,
                k => k.name().as_bytes()[0] as i32,
            };
            assert_eq!(vk(key, &qwerty), Some(own), "{key:?}");
        }
    }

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
