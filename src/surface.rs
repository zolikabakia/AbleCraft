//! Control surfaces: the Mackie Control protocol (MCU), which most DAW controllers speak - eight
//! channel strips (motor fader, rotary knob, Rec / Solo / Mute / Select buttons), a master
//! fader, bank and channel buttons, the transport and a jog wheel. Messages from an input port
//! set to Mackie Control become actions here; the lights and the faders' positions go back out
//! of the output port of the same name (only what changed). Written from the protocol's public
//! description; AbleCraft's own code.

/// What a surface asks for. Strips count 0..8 from the bank's first track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Volume { strip: usize, db: f32 },
    MasterVolume(f32),
    /// the knob turned: steps clockwise (positive) or anticlockwise
    Pan { strip: usize, steps: i32 },
    PanCentre(usize),
    Arm(usize),
    Solo(usize),
    Mute(usize),
    Select(usize),
    BankLeft,
    BankRight,
    ChannelLeft,
    ChannelRight,
    Play,
    Stop,
    Record,
    Rewind,
    Forward,
    Cycle,
    Click,
    Undo,
    Save,
    /// the jog wheel: steps clockwise (positive) or anticlockwise
    Jog(i32),
}

/// Button notes of the protocol (pressed: velocity 127; let go: 0).
pub mod note {
    pub const ARM: u8 = 0;
    pub const SOLO: u8 = 8;
    pub const MUTE: u8 = 16;
    pub const SELECT: u8 = 24;
    pub const BANK_LEFT: u8 = 46;
    pub const BANK_RIGHT: u8 = 47;
    pub const CHANNEL_LEFT: u8 = 48;
    pub const CHANNEL_RIGHT: u8 = 49;
    pub const SAVE: u8 = 80;
    pub const UNDO: u8 = 81;
    pub const CYCLE: u8 = 86;
    pub const CLICK: u8 = 89;
    pub const REWIND: u8 = 91;
    pub const FORWARD: u8 = 92;
    pub const STOP: u8 = 93;
    pub const PLAY: u8 = 94;
    pub const RECORD: u8 = 95;
}

/// A knob's or the jog wheel's relative turn: bit 6 set is anticlockwise, the low six bits the
/// number of steps.
fn relative(v: u8) -> i32 {
    let n = (v & 0x3F) as i32;
    if v & 0x40 != 0 { -n } else { n }
}

/// The action a message from the surface asks for, if any (button releases, fader touches and
/// unknown messages ask for nothing).
pub fn decode(m: [u8; 3]) -> Option<Act> {
    let ch = (m[0] & 0x0F) as usize;
    match m[0] & 0xF0 {
        // the faders: 14-bit pitch bend, one channel each, the master on channel 9
        0xE0 => {
            let v = ((m[2] as u32 & 0x7F) << 7 | (m[1] as u32 & 0x7F)) as f32 / 16383.0;
            let db = crate::widgets::meter_db(v);
            match ch {
                0..=7 => Some(Act::Volume { strip: ch, db }),
                8 => Some(Act::MasterVolume(db)),
                _ => None,
            }
        }
        // the knobs (CC 16-23) and the jog wheel (CC 60), turning
        0xB0 => match m[1] {
            16..=23 => Some(Act::Pan { strip: (m[1] - 16) as usize, steps: relative(m[2]) }),
            60 => Some(Act::Jog(relative(m[2]))),
            _ => None,
        },
        // the buttons, when pressed
        0x90 if m[2] > 0 => {
            let n = m[1];
            let strip = (n % 8) as usize;
            Some(match n {
                0..=7 => Act::Arm(strip),
                8..=15 => Act::Solo(strip),
                16..=23 => Act::Mute(strip),
                24..=31 => Act::Select(strip),
                32..=39 => Act::PanCentre(strip),
                note::BANK_LEFT => Act::BankLeft,
                note::BANK_RIGHT => Act::BankRight,
                note::CHANNEL_LEFT => Act::ChannelLeft,
                note::CHANNEL_RIGHT => Act::ChannelRight,
                note::SAVE => Act::Save,
                note::UNDO => Act::Undo,
                note::CYCLE => Act::Cycle,
                note::CLICK => Act::Click,
                note::REWIND => Act::Rewind,
                note::FORWARD => Act::Forward,
                note::STOP => Act::Stop,
                note::PLAY => Act::Play,
                note::RECORD => Act::Record,
                _ => return None,
            })
        }
        _ => None,
    }
}

/// One strip as the surface should show it.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Strip {
    pub db: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    pub arm: bool,
    pub selected: bool,
}

/// What the whole surface should show.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct View {
    pub strips: [Option<Strip>; 8],
    pub master_db: f32,
    pub playing: bool,
    pub recording: bool,
    pub cycle: bool,
    pub click: bool,
}

/// What was last sent, so only changes go out.
#[derive(Default)]
pub struct Feedback {
    sent: std::collections::HashMap<(u8, u8), u8>,
    faders: [Option<u16>; 9],
    /// the faders a finger is on (touch notes 104-112): no position goes to a touched fader -
    /// its motor pulled against the person's hand (#1036)
    touched: [bool; 9],
}

impl Feedback {
    /// A message from the surface: a fader's touch note (104-112) - pressed, it is held; let go,
    /// it gets its value once on the next update. Whether it was a touch note.
    pub fn touch(&mut self, m: [u8; 3]) -> bool {
        let (status, n) = (m[0] & 0xF0, m[1]);
        if !(104..=112).contains(&n) || !matches!(status, 0x90 | 0x80) {
            return false;
        }
        let ch = (n - 104) as usize;
        let on = status == 0x90 && m[2] > 0;
        if self.touched[ch] && !on {
            // (the value it ends on goes out once, as Mackie hosts do on release)
            self.faders[ch] = None;
        }
        self.touched[ch] = on;
        true
    }

    /// Forgets what was sent (a surface newly connected gets everything).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The messages that bring the surface to `v`: lights as notes (127 on, 0 off), faders as
    /// pitch bend, knob rings as CC 48-55 (a dot at the pan position).
    pub fn update(&mut self, v: &View) -> Vec<[u8; 3]> {
        let mut out = vec![];
        let mut light = |sent: &mut std::collections::HashMap<(u8, u8), u8>, n: u8, on: bool| {
            let val = if on { 127 } else { 0 };
            if sent.get(&(0x90, n)) != Some(&val) {
                sent.insert((0x90, n), val);
                out.push([0x90, n, val]);
            }
        };
        for (k, s) in v.strips.iter().enumerate() {
            let s = s.unwrap_or_default();
            let k8 = k as u8;
            light(&mut self.sent, note::ARM + k8, s.arm);
            light(&mut self.sent, note::SOLO + k8, s.solo);
            light(&mut self.sent, note::MUTE + k8, s.mute);
            light(&mut self.sent, note::SELECT + k8, s.selected);
        }
        light(&mut self.sent, note::PLAY, v.playing);
        light(&mut self.sent, note::STOP, !v.playing);
        light(&mut self.sent, note::RECORD, v.recording);
        light(&mut self.sent, note::CYCLE, v.cycle);
        light(&mut self.sent, note::CLICK, v.click);
        // the knob rings: a dot from 1 (left) to 11 (right); nothing on an empty strip
        for (k, s) in v.strips.iter().enumerate() {
            let val = s.map_or(0, |s| 1 + ((s.pan.clamp(-1.0, 1.0) + 1.0) * 5.0).round() as u8);
            let cc = 48 + k as u8;
            if self.sent.get(&(0xB0, cc)) != Some(&val) {
                self.sent.insert((0xB0, cc), val);
                out.push([0xB0, cc, val]);
            }
        }
        // the motor faders
        let fader = |db: f32| (crate::widgets::meter_t(db).clamp(0.0, 1.0) * 16383.0).round() as u16;
        let mut values: [u16; 9] = [0; 9];
        for (k, s) in v.strips.iter().enumerate() {
            values[k] = s.map_or(0, |s| fader(s.db));
        }
        values[8] = fader(v.master_db);
        for (ch, &val) in values.iter().enumerate() {
            if self.touched[ch] {
                continue;
            }
            if self.faders[ch] != Some(val) {
                self.faders[ch] = Some(val);
                out.push([0xE0 | ch as u8, (val & 0x7F) as u8, (val >> 7) as u8]);
            }
        }
        out
    }
}

/// The output port that goes with input port `name`: the same name, else the one whose name is
/// the same once "in" / "out" words are left out ("MIDIIN2 (X-Touch)" and "MIDIOUT2 (X-Touch)").
pub fn matching_output(name: &str, outputs: &[String]) -> Option<usize> {
    if let Some(i) = outputs.iter().position(|o| o == name) {
        return Some(i);
    }
    let base = |s: &str| -> String {
        let low = s.to_lowercase();
        low.replace("midiin", "midi").replace("midiout", "midi").split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && *w != "in" && *w != "out" && *w != "input" && *w != "output").collect::<Vec<_>>().join(" ")
    };
    let b = base(name);
    outputs.iter().position(|o| base(o) == b)
}

/// Pad grids: an 8 x 8 grid of pads that launches the Session View's clips, with a column of
/// scene buttons and arrows that move the grid over the tracks and scenes - in the layout most
/// pad grids use in their note / programmer mode: pad = 10 x row + column (row 1 at the bottom,
/// column 1 at the left), scene buttons at column 9, arrows CC 91 - 94 (up, down, left, right).
/// The pads light by colour number: empty off, a clip dim, playing green, queued green blinking
/// (sent on channel 2), recording red.
pub mod grid {
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum Act {
        /// a pad: `col` from the left, `row` from the top (both 0..8)
        Pad { col: usize, row: usize },
        Scene(usize),
        Up,
        Down,
        Left,
        Right,
    }

    pub fn decode(m: [u8; 3]) -> Option<Act> {
        let pressed = m[2] > 0;
        let n = m[1];
        match m[0] & 0xF0 {
            0x90 | 0xB0 if pressed && (11..=89).contains(&n) => {
                let (row, col) = ((n / 10) as usize, (n % 10) as usize);
                match col {
                    1..=8 if (1..=8).contains(&row) => Some(Act::Pad { col: col - 1, row: 8 - row }),
                    9 if (1..=8).contains(&row) => Some(Act::Scene(8 - row)),
                    _ => None,
                }
            }
            0xB0 if pressed => match n {
                91 => Some(Act::Up),
                92 => Some(Act::Down),
                93 => Some(Act::Left),
                94 => Some(Act::Right),
                _ => None,
            },
            _ => None,
        }
    }

    /// One pad's state.
    #[derive(Clone, Copy, Debug, PartialEq, Default)]
    pub enum Cell {
        #[default]
        Empty,
        Clip,
        Playing,
        Queued,
        Recording,
    }

    /// The colour number (and whether it blinks) for a pad.
    fn colour(c: Cell) -> (u8, bool) {
        match c {
            Cell::Empty => (0, false),
            Cell::Clip => (1, false),
            Cell::Playing => (21, false),
            Cell::Queued => (21, true),
            Cell::Recording => (5, false),
        }
    }

    /// The grid as it should show: cells by row from the top; whether each scene row has clips.
    #[derive(Clone, Debug, PartialEq, Default)]
    pub struct View {
        pub cells: [[Cell; 8]; 8],
        pub scenes: [bool; 8],
    }

    /// What was last sent to the grid.
    #[derive(Default)]
    pub struct Feedback {
        sent: std::collections::HashMap<u8, (u8, bool)>,
    }

    impl Feedback {
        pub fn reset(&mut self) {
            self.sent.clear();
        }
        /// The messages that bring the grid to `v`, only for what changed.
        pub fn update(&mut self, v: &View) -> Vec<[u8; 3]> {
            let mut out = vec![];
            for (row, cells) in v.cells.iter().enumerate() {
                for (col, c) in cells.iter().enumerate() {
                    let note = (8 - row as u8) * 10 + col as u8 + 1;
                    let (val, blink) = colour(*c);
                    if self.sent.get(&note) != Some(&(val, blink)) {
                        self.sent.insert(note, (val, blink));
                        // (a blinking colour goes on channel 2, over the steady one)
                        if blink {
                            out.push([0x90, note, 0]);
                            out.push([0x91, note, val]);
                        } else {
                            out.push([0x90, note, val]);
                        }
                    }
                }
                let sc = (8 - row as u8) * 10 + 9;
                let val = if v.scenes[row] { 1 } else { 0 };
                if self.sent.get(&sc) != Some(&(val, false)) {
                    self.sent.insert(sc, (val, false));
                    out.push([0xB0, sc, val]);
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pad_grid_launches_and_lights() {
        use grid::{Act, Cell, Feedback, View, decode};
        // the top-left pad (row 8, column 1 = note 81), the bottom-right (11 + 7 = 18)
        assert_eq!(decode([0x90, 81, 127]), Some(Act::Pad { col: 0, row: 0 }));
        assert_eq!(decode([0x90, 18, 100]), Some(Act::Pad { col: 7, row: 7 }));
        assert_eq!(decode([0x90, 18, 0]), None, "let go");
        // the scene button of the top row, the arrows
        assert_eq!(decode([0xB0, 89, 127]), Some(Act::Scene(0)));
        assert_eq!(decode([0xB0, 92, 127]), Some(Act::Down));
        // lights: a playing clip green, a queued one blinking, then only changes
        let mut fb = Feedback::default();
        let mut v = View::default();
        v.cells[0][0] = Cell::Playing;
        v.cells[0][1] = Cell::Queued;
        v.scenes[0] = true;
        let first = fb.update(&v);
        assert!(first.contains(&[0x90, 81, 21]));
        assert!(first.contains(&[0x91, 82, 21]));
        assert!(first.contains(&[0xB0, 89, 1]));
        assert_eq!(first.iter().filter(|m| m[0] == 0x90 || m[0] == 0x91).count(), 64 + 1, "every pad once, the blinking one twice");
        assert!(fb.update(&v).is_empty());
        v.cells[0][1] = Cell::Playing;
        assert_eq!(fb.update(&v), vec![[0x90, 82, 21]]);
    }

    #[test]
    fn surface_messages_become_actions() {
        // fader 3 at the top: +6 dB; the master at the bottom: silence
        assert_eq!(decode([0xE2, 0x7F, 0x7F]), Some(Act::Volume { strip: 2, db: 6.0 }));
        assert!(matches!(decode([0xE8, 0, 0]), Some(Act::MasterVolume(db)) if db <= -69.9));
        // knob 1 two steps clockwise, knob 8 three anticlockwise; the jog wheel
        assert_eq!(decode([0xB0, 16, 2]), Some(Act::Pan { strip: 0, steps: 2 }));
        assert_eq!(decode([0xB0, 23, 0x43]), Some(Act::Pan { strip: 7, steps: -3 }));
        assert_eq!(decode([0xB0, 60, 0x41]), Some(Act::Jog(-1)));
        // buttons when pressed, nothing when let go
        assert_eq!(decode([0x90, 17, 127]), Some(Act::Mute(1)));
        assert_eq!(decode([0x90, 10, 127]), Some(Act::Solo(2)));
        assert_eq!(decode([0x90, 3, 127]), Some(Act::Arm(3)));
        assert_eq!(decode([0x90, 29, 127]), Some(Act::Select(5)));
        assert_eq!(decode([0x90, note::PLAY, 127]), Some(Act::Play));
        assert_eq!(decode([0x90, note::BANK_RIGHT, 127]), Some(Act::BankRight));
        assert_eq!(decode([0x90, note::PLAY, 0]), None);
        assert_eq!(decode([0x90, 104, 127]), None, "a fader touch asks for nothing");
    }

    /// A fader the person is touching gets no position back while it moves; let go, it gets
    /// exactly one, its value then (#1036: its own position, a frame late, drove the motor
    /// against the finger).
    #[test]
    fn a_touched_fader_gets_no_position_until_let_go() {
        let mut fb = Feedback::default();
        let mut v = View::default();
        v.strips[0] = Some(Strip { db: 0.0, ..Default::default() });
        let _ = fb.update(&v);
        let faders = |out: &[[u8; 3]]| out.iter().filter(|m| m[0] == 0xE0).copied().collect::<Vec<_>>();
        assert!(fb.touch([0x90, 104, 127]), "fader 1 touched");
        v.strips[0] = Some(Strip { db: -12.0, ..Default::default() });
        assert!(faders(&fb.update(&v)).is_empty(), "nothing to the fader while it is touched");
        v.strips[0] = Some(Strip { db: -18.0, ..Default::default() });
        assert!(faders(&fb.update(&v)).is_empty());
        assert!(fb.touch([0x90, 104, 0]), "let go");
        let t = (crate::widgets::meter_t(-18.0) * 16383.0).round() as u16;
        assert_eq!(faders(&fb.update(&v)), vec![[0xE0, (t & 0x7F) as u8, (t >> 7) as u8]], "one position, its value now");
        assert!(faders(&fb.update(&v)).is_empty(), "and no more");
        assert!(!fb.touch([0x90, 60, 127]), "not a touch note");
    }

    #[test]
    fn feedback_sends_only_what_changed() {
        let mut fb = Feedback::default();
        let mut v = View { master_db: 0.0, ..Default::default() };
        v.strips[0] = Some(Strip { db: 0.0, pan: 0.0, mute: true, ..Default::default() });
        let first = fb.update(&v);
        // the mute light, the centred knob ring, the faders
        assert!(first.contains(&[0x90, note::MUTE, 127]));
        assert!(first.contains(&[0xB0, 48, 6]));
        let t = (crate::widgets::meter_t(0.0) * 16383.0).round() as u16;
        assert!(first.contains(&[0xE0, (t & 0x7F) as u8, (t >> 7) as u8]));
        assert!(first.contains(&[0x90, note::STOP, 127]));
        // nothing changed: nothing goes out; then only the play / stop lights
        assert!(fb.update(&v).is_empty());
        v.playing = true;
        let next = fb.update(&v);
        assert_eq!(next.len(), 2);
        assert!(next.contains(&[0x90, note::PLAY, 127]) && next.contains(&[0x90, note::STOP, 0]));
    }

    #[test]
    fn the_output_port_that_goes_with_an_input() {
        let outs = vec!["Microsoft GS Wavetable Synth".to_string(), "MIDIOUT2 (X-Touch)".to_string(), "Surface Out".to_string()];
        assert_eq!(matching_output("MIDIIN2 (X-Touch)", &outs), Some(1));
        assert_eq!(matching_output("Surface In", &outs), Some(2));
        assert_eq!(matching_output("Something else", &outs), None);
    }
}
