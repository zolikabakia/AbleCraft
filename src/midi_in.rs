//! MIDI input from keyboards and controllers: every MIDI input port found at start is opened
//! and its messages are handed to the app (notes play the monitored tracks; controller
//! messages work what MIDI Map mode tied them to).

use std::sync::mpsc::{Receiver, channel};

/// The window to wake when MIDI comes in: without it a key pressed while nothing else moved
/// waited for the next repaint (often the key's release) before it lit the MIDI In light,
/// showed on the piano roll, or played.
static WAKE: std::sync::OnceLock<egui::Context> = std::sync::OnceLock::new();

/// Wake this window for every incoming MIDI message.
pub fn set_waker(ctx: &egui::Context) {
    let _ = WAKE.set(ctx.clone());
}

/// One incoming MIDI message: the port it came from, the message, the port's own time stamp
/// (microseconds, counted from that port's connection) and when it arrived (`now_us`, a clock
/// every port shares).
pub type InMsg = (usize, [u8; 3], u64, u64);

static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Microseconds on a clock every port shares (since its first use): when a message arrived. Each
/// port's own stamps count from its own connection's start on Windows and Linux, so two ports'
/// stamps can't be compared (#999).
pub fn now_us() -> u64 {
    EPOCH.get_or_init(std::time::Instant::now).elapsed().as_micros() as u64
}

pub struct MidiIn {
    _conns: Vec<midir::MidiInputConnection<()>>,
    rx: Receiver<InMsg>,
    /// The names of the ports that opened.
    pub ports: Vec<String>,
}

/// Every port of a MIDI client (input or output; none when it couldn't be made), each with its
/// name - or `label` and its number when the system gives none. Listed once, so each port is
/// connected from the same list (a port plugged in or out meanwhile can't shift the numbers).
pub(crate) fn list_ports<T: midir::MidiIO>(io: Option<T>, label: &str) -> Vec<(T::Port, String)> {
    let Some(m) = io else { return vec![] };
    let ports: Vec<_> = m.ports().into_iter().enumerate().map(|(k, p)| {
        let name = m.port_name(&p).unwrap_or_else(|_| format!("{label} {}", k + 1));
        (p, name)
    }).collect();
    named_ports(ports)
}

/// The system's `ports` as AbleCraft shows and keeps them. Its own are left out: on Linux every port
/// it opens is one others can join, so after a rescan it heard what it sent (#1514). The numbers at
/// the end of a Linux name go too (`port_name`); ports left alike are told apart by a counter.
fn named_ports<P>(ports: Vec<(P, String)>) -> Vec<(P, String)> {
    let own = [IN_PORT, OUT_PORT].map(|port| format!("{CLIENT}:{port}"));
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut out = vec![];
    for (p, n) in ports.into_iter().filter(|(_, n)| !own.iter().any(|o| n.starts_with(o.as_str()))) {
        let name = port_name(&n).to_string();
        let k = seen.entry(name.clone()).or_insert(0);
        *k += 1;
        out.push((p, if *k == 1 { name } else { format!("{name} ({k})") }));
    }
    out
}

/// A MIDI port's name without the client and port numbers Linux puts at its end ("X-Touch:X-Touch
/// MIDI 1 28:0"): they are given out as devices are plugged in, so a name kept with them matched
/// nothing after the next start (#1522). Names kept before are read through this too.
pub fn port_name(name: &str) -> &str {
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match name.rsplit_once(' ') {
        Some((n, at)) if !n.is_empty() && at.split_once(':').is_some_and(|(c, p)| number(c) && number(p)) => n,
        _ => name,
    }
}

/// AbleCraft's name for the system's MIDI, and those of the ports it opens there.
pub(crate) const CLIENT: &str = "AbleCraft";
const IN_PORT: &str = "ablecraft-in";
pub(crate) const OUT_PORT: &str = "ablecraft-out";

impl MidiIn {
    /// Opens every MIDI input port there is (none is fine: the list is just empty).
    pub fn open() -> Self {
        let (tx, rx) = channel::<InMsg>();
        let mut conns = vec![];
        let mut ports = vec![];
        // (the ports listed once, each connected from that list: a port plugged in or out
        // meanwhile can't shift the numbers, so none is opened twice or skipped)
        let list = list_ports(midir::MidiInput::new(CLIENT).ok(), "MIDI In");
        for (port, name) in list {
            let Ok(mut inp) = midir::MidiInput::new(CLIENT) else { continue };
            // clock, start, stop and song position come through (for Sync); sysex and
            // active sensing do not
            inp.ignore(midir::Ignore::SysexAndActiveSense);
            let tx = tx.clone();
            let idx = ports.len();
            if let Ok(c) = inp.connect(
                &port,
                IN_PORT,
                move |stamp, msg, _| {
                    let at = now_us();
                    if !msg.is_empty() {
                        let _ = tx.send((idx, [msg[0], msg.get(1).copied().unwrap_or(0), msg.get(2).copied().unwrap_or(0)], stamp, at));
                        if wakes(msg[0])
                            && let Some(c) = WAKE.get() {
                                c.request_repaint();
                            }
                    }
                },
                (),
            ) {
                conns.push(c);
                ports.push(name);
            }
        }
        Self { _conns: conns, rx, ports }
    }

    /// Opens the inputs again (Rescan MIDI Inputs): the old connections are closed first - on
    /// Windows a port opens only once, so opening while they are held skipped every one - and
    /// `ABLECRAFT_NO_MIDI` keeps them shut, as at start (and a test leaves the person's alone).
    pub fn reopen(slot: &mut Option<Self>) {
        *slot = None;
        if std::env::var_os("ABLECRAFT_NO_MIDI").is_none() && !cfg!(test) {
            *slot = Some(Self::open());
        }
    }

    /// The messages that came in since the last look, with the port each came from, the port's
    /// own stamp (microseconds, counted per port) and when it arrived on a clock all ports share.
    pub fn poll(&self) -> Vec<InMsg> {
        self.rx.try_iter().take(1024).collect()
    }
}

/// Whether a message with this status byte wakes the window: everything but the clock's ticks
/// (24 a beat would keep it busy for nothing) and active sensing - Start, Continue, Stop and Song
/// Position must act at once, not at the next redraw.
pub fn wakes(status: u8) -> bool {
    !matches!(status, 0xF8 | 0xFE)
}

/// What a MIDI message is, as AbleCraft uses it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Msg {
    NoteOn { ch: u8, note: u8, vel: u8 },
    NoteOff { ch: u8, note: u8 },
    Cc { ch: u8, num: u8, val: u8 },
    Other,
}

/// One message from a port, decoded by craft-libs' `craft-midi` (`live::ChannelMessage`); what
/// AbleCraft acts on is kept: notes (a note-on of velocity 0 is a note-off) and controllers.
/// (A data byte above 127 is now refused as damaged instead of having its top bit dropped.)
pub fn parse(m: [u8; 3]) -> Msg {
    use craft_midi::live::ChannelMessage as C;
    match C::parse(&m) {
        Some(C::NoteOn { channel, key, velocity }) if velocity > 0 => Msg::NoteOn { ch: channel, note: key, vel: velocity },
        Some(C::NoteOn { channel, key, .. } | C::NoteOff { channel, key, .. }) => Msg::NoteOff { ch: channel, note: key },
        Some(C::ControlChange { channel, controller, value }) => Msg::Cc { ch: channel, num: controller, val: value },
        _ => Msg::Other,
    }
}

/// How long the followed clock port may go without a tick (microseconds on the shared clock:
/// two of the slowest ticks, 20 BPM) before another port's clock is followed instead.
const CLOCK_QUIET: u64 = 250_000;

/// The shortest a tick of a clock can be (microseconds: 1250 BPM).
const SHORTEST_TICK: u64 = 2_000;
/// The longest gap between two ticks of a running clock (microseconds): one at 20 BPM is 125,000, and a
/// program may send them once a sound buffer, up to another 46,000 later.
const LONGEST_TICK: u64 = 200_000;

/// Follows an external MIDI clock: the tempo from the time between ticks (24 a beat, smoothed
/// so a jittery clock does not make it wobble).
#[derive(Default)]
pub struct ClockFollow {
    port: Option<usize>,
    /// the times of the latest ticks (up to four beats of them), on the followed port's own clock
    stamps: std::collections::VecDeque<u64>,
    /// when the followed port's last tick arrived, on the clock every port shares
    last_at: Option<u64>,
}

impl ClockFollow {
    /// A tick from `port`, `stamp` on the port's own clock and arrived at `at` on the clock every
    /// port shares (microseconds); returns the tempo once a beat's worth has come in, measured
    /// over up to the last four beats (of `stamp`s) so jitter averages out.
    /// One port is followed, the first heard: another port's ticks are left out while it runs,
    /// and it takes over once the followed one has been quiet for `CLOCK_QUIET` - with two Sync
    /// inputs both sending clock, each tick from the other port started the count again and the
    /// tempo never followed (#972). Quiet or not is told by `at`: each port's own stamps count
    /// from its own connection's start, so they can't be compared across ports (#999).
    pub fn tick(&mut self, port: usize, stamp: u64, at: u64) -> Option<f64> {
        match self.port {
            Some(p) if p != port => {
                // (a tick that arrived before the followed port's last - two callbacks racing -
                // saturates to 0: not quiet, the safe side)
                if self.last_at.is_some_and(|l| at.saturating_sub(l) <= CLOCK_QUIET) {
                    return None;
                }
                self.reset();
                self.port = Some(port);
            }
            None => self.port = Some(port),
            _ => {}
        }
        self.last_at = Some(at);
        if let Some(&last) = self.stamps.back() {
            // (well more than 125 ms, a tick at 20 BPM, is a gap: the clock stopped and started again. At just
            // that, a tick a millisecond late started the count again, and 20 BPM was never followed - #1758.
            // Ticks closer
            // than any tempo's came in a bunch, as from a program that sends them once a buffer: they
            // started the count again each time, and the tempo never followed - #1589)
            if stamp < last || stamp - last > LONGEST_TICK {
                self.stamps.clear();
            }
        }
        self.stamps.push_back(stamp);
        while self.stamps.len() > 97 {
            self.stamps.pop_front();
        }
        // (ticks in bunches say less each: two beats of them before the first tempo)
        let bunched = self.stamps.iter().zip(self.stamps.iter().skip(1)).any(|(a, b)| b - a < SHORTEST_TICK);
        if self.stamps.len() < if bunched { 49 } else { 25 } {
            return None;
        }
        let tick = self.tick_length();
        (tick >= SHORTEST_TICK as f64).then(|| 60_000_000.0 / 24.0 / tick)
    }

    /// How long a tick is (microseconds): the line that fits all the stamps best, so where in a bunch
    /// the first and the last one lie hardly matters.
    fn tick_length(&self) -> f64 {
        let (n, first) = (self.stamps.len() as f64, self.stamps[0]);
        let (mid, mean) = ((n - 1.0) / 2.0, self.stamps.iter().map(|s| (s - first) as f64).sum::<f64>() / n);
        let (mut up, mut over) = (0.0, 0.0);
        for (k, s) in self.stamps.iter().enumerate() {
            let x = k as f64 - mid;
            up += x * ((s - first) as f64 - mean);
            over += x * x;
        }
        up / over
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether a transport message (Start, Continue, Stop, Song Position) from `port`, arrived at
    /// `at` on the shared clock, is from the input followed: none is followed yet, it is the
    /// followed one, or the followed one has been quiet for `CLOCK_QUIET` (#1018: another Sync
    /// input's Start or Stop worked the transport and took the tempo over).
    pub fn follows(&self, port: usize, at: u64) -> bool {
        match self.port {
            Some(p) if p != port => self.last_at.is_none_or(|l| at.saturating_sub(l) > CLOCK_QUIET),
            _ => true,
        }
    }

    /// A Start from `port` (one `follows` lets in): its clock is followed from here, the count
    /// begun again.
    pub fn start(&mut self, port: usize, at: u64) {
        *self = Self { port: Some(port), last_at: Some(at), ..Self::default() };
    }
}

/// One per-note expression entry for the engine (`Rt::live_note_expr`): the track, the note's
/// id, its pitch, the lane (0 bend in semitones, 1 slide 0..1, 2 pressure 0..1; 3 the note
/// ended) and the value.
pub type NoteExpr = (u64, u32, u8, usize, f32);

/// One MIDI input port's MPE state (MIDI Polyphonic Expression: the lower zone, channel 1 the
/// master and channels 2-16 one note each), read as the MPE specification has it. Each port
/// has its own (a second keyboard on channel 2 is not the controller's channel 2; RPN messages
/// from two devices don't mix):
/// - MPE is on when Settings says so, or on Auto once the port's controller has sent its MPE
///   Configuration Message (RPN 6 on channel 1; 0 member channels turns it off). The app
///   remembers which ports announced it, by name, across rescans and restarts (controllers
///   send it once, at power-up).
/// - Each channel's bend, slide and pressure are kept as they come, also before a note starts
///   (controllers send them just ahead of the note-on), and the note starts with them; they
///   go when the note ends (and on All Notes Off and a new Configuration Message), so the next
///   note doesn't start with the last one's pressure.
/// - The bend is kept as sent and scaled by the member channels' bend range when used: 48
///   semitones unless the controller sets another (RPN 0 on a member channel); a range set
///   while a note bends rescales that bend at once.
#[derive(Clone, Debug)]
pub struct MpeIn {
    /// The port's controller announced MPE.
    pub announced: bool,
    note: [Option<u8>; 16],
    /// Every note held on each channel (a bit per pitch), the master channel's too: All Notes
    /// Off lets each go, not only the last per channel (#492)
    held: [u128; 16],
    /// Each channel's bend (-1..1, as sent), slide and pressure.
    last: [[Option<f32>; 3]; 16],
    rpn: [(u8, u8); 16],
    range: f32,
}

/// What one control message changed: expression for the notes sounding on their channels
/// (channel, pitch, lane, value), and notes ended by All Notes Off (channel, pitch).
#[derive(Default, Debug, PartialEq)]
pub struct MpeOut {
    pub expr: Vec<(u8, u8, usize, f32)>,
    pub ended: Vec<(u8, u8)>,
}

impl Default for MpeIn {
    fn default() -> Self {
        Self::new(false)
    }
}

impl MpeIn {
    /// A port's state; `announced`: it announced MPE before (remembered by its name).
    pub fn new(announced: bool) -> Self {
        Self { announced, note: [None; 16], held: [0; 16], last: [[None; 3]; 16], rpn: [(127, 127); 16], range: 48.0 }
    }

    /// MPE input on: `mode` is Settings' (0 Auto, 1 On, 2 Off).
    pub fn active(&self, mode: u8) -> bool {
        match mode {
            1 => true,
            2 => false,
            _ => self.announced,
        }
    }

    /// A lane's value for use: the bend scaled by the range.
    fn value(&self, lane: usize, v: f32) -> f32 {
        if lane == 0 { v * self.range } else { v }
    }

    /// A note starts on channel `ch`: the expression it starts with (lane, value) - what the
    /// channel sent just before it; nothing on the master channel or with MPE off.
    pub fn note_on(&mut self, ch: u8, note: u8, mode: u8) -> Vec<(usize, f32)> {
        let c = (ch & 15) as usize;
        self.held[c] |= 1u128 << (note & 127);
        if c == 0 {
            return vec![];
        }
        self.note[c] = Some(note);
        if !self.active(mode) {
            return vec![];
        }
        self.last[c].iter().enumerate().filter_map(|(lane, v)| v.map(|v| (lane, self.value(lane, v)))).collect()
    }

    /// A note ends on channel `ch`: the channel's values go with it.
    pub fn note_off(&mut self, ch: u8, note: u8) {
        let c = (ch & 15) as usize;
        self.held[c] &= !(1u128 << (note & 127));
        if self.note[c] == Some(note) {
            self.note[c] = None;
            self.last[c] = [None; 3];
        }
    }

    /// Any other channel message (controllers, bend, pressure, RPN): see `MpeOut`.
    pub fn control(&mut self, raw: [u8; 3], mode: u8) -> MpeOut {
        let c = (raw[0] & 0x0F) as usize;
        let kind = raw[0] & 0xF0;
        let mut out = MpeOut::default();
        if kind == 0xB0 {
            let sel = &mut self.rpn[c];
            match raw[1] {
                101 => *sel = (raw[2], sel.1),
                100 => *sel = (sel.0, raw[2]),
                // an NRPN selected (CC 99 / 98): no RPN is any more, so its data entry isn't
                // taken for a bend range or the Configuration Message (#742)
                99 | 98 => *sel = (127, 127),
                // the Configuration Message on the master channel: MPE on (off with no member
                // channels), the member bend range back to 48, every channel's values gone
                6 if *sel == (0, 6) && c == 0 => {
                    self.announced = raw[2] > 0;
                    self.range = 48.0;
                    self.last = [[None; 3]; 16];
                    return out;
                }
                // RPN 0 on a member channel: the member channels' bend range; a note bending
                // now takes it at once
                6 if *sel == (0, 0) && c != 0 => {
                    self.range = (raw[2] & 0x7F).clamp(1, 96) as f32;
                    if self.active(mode) {
                        for ch in 1..16 {
                            if let (Some(n), Some(b)) = (self.note[ch], self.last[ch][0]) {
                                out.expr.push((ch as u8, n, 0, self.value(0, b)));
                            }
                        }
                    }
                    return out;
                }
                // All Notes Off / All Sound Off: on the master channel every note, else that one
                // (every note held on the channel, the master channel's own too; the member
                // channels only when MPE is on - a multi-timbral keyboard's other parts are left
                // playing - #492)
                120 | 123 => {
                    let all = c == 0 && self.active(mode);
                    for ch in 0..16 {
                        if ch != c && !all {
                            continue;
                        }
                        for n in 0..128u8 {
                            if self.held[ch] & (1u128 << n) != 0 {
                                out.ended.push((ch as u8, n));
                            }
                        }
                        self.held[ch] = 0;
                        self.note[ch] = None;
                        self.last[ch] = [None; 3];
                    }
                    return out;
                }
                _ => {}
            }
        }
        if c == 0 {
            return out;
        }
        let (lane, value) = match kind {
            0xE0 => (0, (((raw[2] as i32 & 0x7F) << 7 | (raw[1] as i32 & 0x7F)) - 8192) as f32 / 8192.0),
            0xB0 if raw[1] == 74 => (1, (raw[2] & 0x7F) as f32 / 127.0),
            0xD0 => (2, (raw[1] & 0x7F) as f32 / 127.0),
            _ => return out,
        };
        self.last[c][lane] = Some(value);
        if let (Some(n), true) = (self.note[c], self.active(mode)) {
            out.expr.push((c as u8, n, lane, self.value(lane, value)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AbleCraft's own ports, which Linux lists with everybody's, are left out both ways (#1514); a
    /// port keeps its name whatever numbers it gets, and two alike are told apart (#1522). Names of
    /// the other systems stay as they are.
    #[test]
    fn ports_are_named_the_same_each_time() {
        let names = |ports: &[&str]| named_ports(ports.iter().enumerate().map(|(k, n)| (k, n.to_string())).collect());
        let got = names(&["Midi Through:Midi Through Port-0 14:0", "AbleCraft:ablecraft-out 130:0", "X-Touch:X-Touch MIDI 1 28:0", "AbleCraft:ablecraft-in 129:0", "X-Touch:X-Touch MIDI 1 32:0"]);
        let want = [(0, "Midi Through:Midi Through Port-0"), (2, "X-Touch:X-Touch MIDI 1"), (4, "X-Touch:X-Touch MIDI 1 (2)")];
        assert_eq!(got.iter().map(|(k, n)| (*k, n.as_str())).collect::<Vec<_>>(), want, "each with its own port");
        assert_eq!(names(&["X-Touch:X-Touch MIDI 1 32:0"])[0].1, got[1].1, "plugged in after another one");
        for other in ["MIDIIN2 (X-Touch)", "Keys 2", "Launch Pad 4:x", "USB 1:", "12:0", "AbleCraft Synth"] {
            assert_eq!(names(&[other]), [(0, other.to_string())]);
        }
        // (these are the names the ports are opened under)
        for (file, call) in [("src/midi_in.rs", concat!("IN_", "PORT,\n")), ("src/midi_out.rs", concat!("&port, crate::midi_in::OUT_", "PORT)"))] {
            let text = crate::test_dir::repo_text(file).expect(file).replace("\r\n", "\n");
            assert!(text.contains(call) && text.contains(concat!("list_", "ports(midir::Midi")), "{file}");
        }
    }

    /// An external Start, Continue, Stop or Song Position wakes the window at once (EXT sync
    /// acts on them then); only the clock's ticks and active sensing don't.
    #[test]
    fn transport_messages_wake_the_window() {
        for s in [0xFAu8, 0xFB, 0xFC, 0xF2, 0x90, 0xB0] {
            assert!(wakes(s), "{s:#x} wakes it");
        }
        assert!(!wakes(0xF8) && !wakes(0xFE));
    }

    /// A recorded-style MPE performance, message by message: the controller announces its
    /// zone, sets the member bend range to 24, sends a note's slide, pressure and bend just
    /// ahead of it, bends it, changes the range while it bends, lets go; the next note on that
    /// channel starts at rest.
    #[test]
    fn an_mpe_controller_is_read_by_the_spec() {
        let mut m = MpeIn::default();
        // not announced: channel 2 is an ordinary channel
        assert!(m.note_on(1, 60, 0).is_empty());
        assert!(m.control([0xE1, 0x7F, 0x7F], 0).expr.is_empty());
        m.note_off(1, 60);
        assert!(!m.active(0));
        for raw in [[0xB0, 101, 0], [0xB0, 100, 6], [0xB0, 6, 15], [0xB1, 101, 0], [0xB1, 100, 0], [0xB1, 6, 24]] {
            m.control(raw, 0);
        }
        assert!(m.active(0));
        // slide, pressure and a full bend up just before the note: the note starts with them
        m.control([0xB1, 74, 127], 0);
        m.control([0xD1, 64, 0], 0);
        m.control([0xE1, 0x7F, 0x7F], 0);
        let start = m.note_on(1, 60, 0);
        assert!(start.contains(&(1, 1.0)));
        assert!(start.iter().any(|e| e.0 == 0 && (e.1 - 24.0).abs() < 0.01), "the 24-semitone range: {start:?}");
        assert!(start.iter().any(|e| e.0 == 2 && (e.1 - 64.0 / 127.0).abs() < 1e-6));
        // the range changes while it bends: the bend is rescaled at once
        let r = [[0xB1, 101, 0], [0xB1, 100, 0], [0xB1, 6, 12]].into_iter().map(|raw| m.control(raw, 0)).last().unwrap();
        assert!(r.expr.iter().any(|e| (e.0, e.1, e.2) == (1, 60, 0) && (e.3 - 12.0).abs() < 0.01), "{r:?}");
        m.note_off(1, 60);
        // the next note on that channel doesn't inherit the last one's pressure or bend
        assert!(m.note_on(1, 62, 0).is_empty());
        // All Notes Off on the master channel ends every sounding note
        assert_eq!(m.control([0xB0, 123, 0], 0).ended, vec![(1, 62)]);
        // the zone switched off: MPE off on Auto again
        for raw in [[0xB0, 101, 0], [0xB0, 100, 6], [0xB0, 6, 0]] {
            m.control(raw, 0);
        }
        assert!(!m.active(0) && m.active(1));
        // a port remembered as announced starts on
        assert!(MpeIn::new(true).active(0));
    }

    /// An NRPN's data entry after an RPN was selected changes neither the member bend range
    /// nor MPE itself (#742).
    #[test]
    fn an_nrpn_data_entry_is_no_bend_range() {
        let mut m = MpeIn::default();
        // the zone on, member bend range 48 (RPN 0 = 48)
        for raw in [[0xB0, 101, 0], [0xB0, 100, 6], [0xB0, 6, 15], [0xB1, 101, 0], [0xB1, 100, 0], [0xB1, 6, 48]] {
            m.control(raw, 0);
        }
        assert!(m.active(0));
        // an NRPN on the member channel and on the master channel, then their data entries
        for raw in [[0xB1, 99, 3], [0xB1, 98, 7], [0xB1, 6, 2], [0xB0, 99, 1], [0xB0, 98, 2], [0xB0, 6, 0]] {
            m.control(raw, 0);
        }
        // a note bent all the way up: still 48 semitones, and MPE still on
        m.control([0xE1, 0x7F, 0x7F], 0);
        let start = m.note_on(1, 60, 0);
        assert!(start.iter().any(|e| e.0 == 0 && (e.1 - 48.0).abs() < 0.01), "the 48-semitone range kept: {start:?}");
        assert!(m.active(0), "MPE stays on");
    }
    #[test]
    fn messages_are_read_like_midi() {
        assert_eq!(parse([0x91, 60, 100]), Msg::NoteOn { ch: 1, note: 60, vel: 100 });
        assert_eq!(parse([0x90, 60, 0]), Msg::NoteOff { ch: 0, note: 60 }, "velocity 0 is a note-off");
        assert_eq!(parse([0x80, 62, 40]), Msg::NoteOff { ch: 0, note: 62 });
        assert_eq!(parse([0xB2, 21, 127]), Msg::Cc { ch: 2, num: 21, val: 127 });
        assert_eq!(parse([0xE0, 0, 64]), Msg::Other);
    }

    #[test]
    fn an_external_clock_sets_the_tempo() {
        // 128 BPM: 60 s / 128 / 24 per tick, with a millisecond of jitter either way
        let mut c = ClockFollow::default();
        let step = 60_000_000.0 / 128.0 / 24.0;
        let mut bpm = None;
        for k in 0..96u64 {
            let jitter = if k % 2 == 0 { 1000.0 } else { -1000.0 };
            let t = (k as f64 * step + jitter) as u64 + 1_000_000;
            if let Some(b) = c.tick(0, t, t) {
                bpm = Some(b);
            }
        }
        let bpm = bpm.expect("a tempo after a beat");
        assert!((bpm - 128.0).abs() < 0.5, "{bpm}");
        // a long gap starts over instead of dragging the tempo down
        assert_eq!(c.tick(0, 99_000_000, 99_000_000), None);
    }

    /// The slowest tempos are followed: ticks at 20 BPM a millisecond early or late, and at 30 BPM from a
    /// program that sends them at the edges of its 46 ms buffers; a clock that stopped still starts over
    /// (#1758).
    #[test]
    fn a_slow_clock_is_followed() {
        for (bpm, edge) in [(20.0, 0.0), (30.0, 46_000.0), (20.0, 46_000.0)] {
            let mut c = ClockFollow::default();
            let step = 60_000_000.0 / bpm / 24.0;
            let mut got = None;
            for k in 0..200u64 {
                let at: f64 = k as f64 * step + if k % 2 == 0 { 1_000.0 } else { -1_000.0 };
                let at = if edge > 0.0 { (at / edge).ceil() * edge } else { at };
                let t = at as u64 + 1_000_000;
                got = c.tick(0, t, t).or(got);
            }
            let got = got.unwrap_or_else(|| panic!("{bpm} BPM, buffers of {edge}: none"));
            assert!((got - bpm).abs() < 0.03 * bpm, "{bpm} BPM, buffers of {edge}: {got}");
            assert_eq!(c.tick(0, 99_000_000, 99_000_000), None);
        }
    }

    /// A second clock input takes over by when the ticks arrive on the clock every port shares,
    /// not by its own stamps: one whose stamps count from long after (or before) the first's
    /// follows once the first stops, and doesn't while the first still runs (#999: on Windows and
    /// Linux each port counts from its own connection's start).
    #[test]
    fn a_second_clock_takes_over_by_the_shared_clock_not_its_own_stamps() {
        let (a, b) = (60_000_000.0 / 128.0 / 24.0, 60_000_000.0 / 100.0 / 24.0);
        // (1) port 0 at 128 BPM, its own stamps from 5,000 s, arriving from 10 s; then it stops
        let mut c = ClockFollow::default();
        let mut bpm = None;
        for k in 0..97u64 {
            let o = (k as f64 * a) as u64;
            bpm = c.tick(0, 5_000_000_000 + o, 10_000_000 + o).or(bpm);
        }
        assert!((bpm.expect("a tempo") - 128.0).abs() < 0.5);
        let last0 = 10_000_000 + (96.0 * a) as u64;
        // port 1 at 100 BPM, its own stamps from 1 s, arriving 300 ms after port 0's last tick
        let mut got = None;
        for k in 0..49u64 {
            let o = (k as f64 * b) as u64;
            got = c.tick(1, 1_000_000 + o, last0 + 300_000 + o).or(got);
        }
        assert!((got.expect("the second clock takes over") - 100.0).abs() < 0.5);
        // (2) the other way round: port 1's stamps far ahead while port 0 still runs
        let mut c = ClockFollow::default();
        let mut ticks: Vec<(u64, usize, u64)> = (0..96)
            .map(|k| {
                let o = (k as f64 * a) as u64;
                (1_000_000 + o, 0, 1_000_000 + o)
            })
            .chain((0..74).map(|k| {
                let o = (k as f64 * b) as u64;
                (1_003_000 + o, 1, 9_000_000_000 + o)
            }))
            .collect();
        ticks.sort();
        let mut last = None;
        for (at, p, st) in ticks {
            last = c.tick(p, st, at).or(last);
        }
        assert!((last.expect("a tempo") - 128.0).abs() < 0.5, "the first clock stays followed");
    }
}

/// All Notes Off lets go of every note held on its channel, channel 1's too, and of other
/// channels' notes only with MPE on (#492).
#[cfg(test)]
mod all_notes_off_tests {
    use super::*;

    #[test]
    fn all_notes_off_ends_every_note_of_its_channel() {
        // an ordinary keyboard on channel 1, MPE off: its chord ends
        let mut m = MpeIn::new(false);
        for n in [60, 64, 67] {
            m.note_on(0, n, 2);
        }
        let mut got = m.control([0xB0, 123, 0], 2).ended;
        got.sort();
        assert_eq!(got, vec![(0, 60), (0, 64), (0, 67)]);
        // channel 3's chord, all of it
        for n in [60, 64, 67] {
            m.note_on(2, n, 2);
        }
        assert_eq!(m.control([0xB2, 123, 0], 2).ended.len(), 3);
        // a multi-timbral keyboard: channel 1's All Notes Off leaves channel 5 playing
        m.note_on(4, 50, 2);
        m.note_on(0, 61, 2);
        assert_eq!(m.control([0xB0, 123, 0], 2).ended, vec![(0, 61)]);
        // with MPE on, the master channel's ends the member channels' notes too
        let mut mpe = MpeIn::new(true);
        mpe.note_on(1, 60, 1);
        mpe.note_on(2, 62, 1);
        let mut all = mpe.control([0xB0, 123, 0], 1).ended;
        all.sort();
        assert_eq!(all, vec![(1, 60), (2, 62)]);
        // a note let go isn't ended again
        mpe.note_on(3, 64, 1);
        mpe.note_off(3, 64);
        assert!(mpe.control([0xB3, 123, 0], 1).ended.is_empty());
    }
}
