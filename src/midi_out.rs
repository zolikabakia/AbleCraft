//! MIDI output to external synths and drum machines: every MIDI output port found at start is
//! opened on a thread of its own; the audio engine hands it (port, message) pairs through a
//! channel, so sending never waits on the sound card. A MIDI track without an instrument whose
//! MIDI To is one of these ports plays it.

use std::sync::mpsc::{SyncSender, channel, sync_channel};

/// A message to send: the port's index and three MIDI bytes. A port of `usize::MAX` means
/// "all notes off on every port and channel".
pub type OutMsg = (usize, [u8; 3]);

pub struct MidiOut {
    pub tx: SyncSender<OutMsg>,
    /// The lights' own queue (pad grids, control surfaces) to the same thread, which sends
    /// them only after every note, note-off and clock message waiting: sharing the notes'
    /// queue, lights on a slow port kept it full and the notes were dropped (#720).
    pub lights_tx: SyncSender<OutMsg>,
    /// The names of the ports that opened (in the order of their indexes).
    pub ports: Vec<String>,
    /// When the ports took longer than a moment to open: their names come here later (the app
    /// looks each frame), so a slow driver still gets its ports - and the window isn't held up.
    pub later: Option<std::sync::mpsc::Receiver<Vec<String>>>,
}

impl MidiOut {
    /// Opens every MIDI output port there is (none is fine: the list is just empty).
    pub fn open() -> Self {
        // (a queue of fixed size, made here: the audio thread's `try_send` never waits or asks
        // for memory, and a stuck port drops messages instead of filling memory - #30)
        let (tx, rx) = sync_channel::<OutMsg>(QUEUE);
        let (name_tx, name_rx) = channel::<Vec<String>>();
        let (lights_tx, lights_rx) = sync_channel::<OutMsg>(LIGHT_QUEUE);
        std::thread::Builder::new()
            .name("ablecraft-midi-out".into())
            .spawn(move || {
                let mut conns = vec![];
                let mut names = vec![];
                // (the ports listed once, each connected from that list, as the inputs are: a
                // port plugged in or out meanwhile can't shift the numbers - #491)
                let list: Vec<(midir::MidiOutputPort, String)> = match midir::MidiOutput::new("AbleCraft") {
                    Ok(m) => m.ports().into_iter().enumerate().map(|(k, p)| {
                        let name = m.port_name(&p).unwrap_or_else(|_| format!("MIDI Out {}", k + 1));
                        (p, name)
                    }).collect(),
                    Err(_) => vec![],
                };
                for (port, name) in list {
                    let Ok(out) = midir::MidiOutput::new("AbleCraft") else { continue };
                    if let Ok(c) = out.connect(&port, "ablecraft-out") {
                        conns.push(c);
                        names.push(name);
                    }
                }
                let _ = name_tx.send(names);
                let mut send = |port: usize, msg: [u8; 3]| {
                    if port == usize::MAX {
                        for c in conns.iter_mut() {
                            for m in panic_messages() {
                                let _ = c.send(&m);
                            }
                        }
                    } else if let Some(c) = conns.get_mut(port) {
                        let _ = c.send(&msg[..msg_len(msg[0])]);
                    }
                };
                // the notes' queue first, always; then a few lights, when no note waits (a
                // light queue checked every few milliseconds while nothing else comes)
                loop {
                    match rx.recv_timeout(std::time::Duration::from_millis(3)) {
                        Ok((port, msg)) => send(port, msg),
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                    while let Ok((port, msg)) = rx.try_recv() {
                        send(port, msg);
                    }
                    for _ in 0..LIGHTS_AT_ONCE {
                        match lights_rx.try_recv() {
                            Ok((port, msg)) => send(port, msg),
                            Err(_) => break,
                        }
                    }
                }
            })
            .ok();
        match name_rx.recv_timeout(std::time::Duration::from_millis(300)) {
            Ok(ports) => Self { tx, lights_tx, ports, later: None },
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Self { tx, lights_tx, ports: vec![], later: Some(name_rx) },
            Err(_) => Self { tx, lights_tx, ports: vec![], later: None },
        }
    }
}

/// How many messages can wait for the MIDI-out thread; more are dropped.
pub const QUEUE: usize = 4096;

/// How many light messages can wait in their own queue (the app keeps the rest for later).
pub const LIGHT_QUEUE: usize = 1024;

/// How many lights the thread sends between looks at the notes' queue.
const LIGHTS_AT_ONCE: usize = 32;

/// How many bytes a message with this status byte has.
pub fn msg_len(status: u8) -> usize {
    match status {
        0xF2 => 3,
        0xF1 | 0xF3 => 2,
        0xF0..=0xFF => 1,
        _ if matches!(status & 0xF0, 0xC0 | 0xD0) => 2,
        _ => 3,
    }
}

/// A note as MIDI bytes on channel `ch` (0..15): note on with its velocity, or note off.
pub fn note_msg(ch: u8, on: bool, pitch: u8, vel: u8) -> [u8; 3] {
    if on { [0x90 | (ch & 0x0F), pitch & 0x7F, vel.clamp(1, 127)] } else { [0x80 | (ch & 0x0F), pitch & 0x7F, 0] }
}

/// All Sound Off is too harsh; All Notes Off and the sustain pedal up on every channel.
fn panic_messages() -> Vec<[u8; 3]> {
    (0..16u8).flat_map(|ch| [[0xB0 | ch, 64, 0], [0xB0 | ch, 123, 0]]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_become_midi_bytes() {
        assert_eq!(note_msg(0, true, 60, 100), [0x90, 60, 100]);
        assert_eq!(note_msg(9, false, 36, 0), [0x89, 36, 0]);
        assert_eq!(note_msg(2, true, 60, 0), [0x92, 60, 1], "a note on never has velocity 0");
        assert_eq!(msg_len(0xC0), 2);
        assert_eq!(msg_len(0x90), 3);
        assert_eq!(msg_len(0xF8), 1, "a clock tick is one byte");
        assert_eq!(msg_len(0xF2), 3, "song position carries two bytes");
        assert_eq!(panic_messages().len(), 32);
    }
}
