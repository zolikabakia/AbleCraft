//! `ClapPlugin`: a loaded CLAP instance behind the safe `soundcraft_dsp::Plugin` trait.

use crate::ffi::{EVENT_CAP, Event, GuiLink, Instance, NotePort, PortBuffers, ProcessInput};
use clap_sys::ext::note_ports::{CLAP_NOTE_DIALECT_CLAP, CLAP_NOTE_DIALECT_MIDI};
use soundcraft_dsp::{Plugin, PluginEditor, PluginInfo, Transport};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// Largest block we activate a plugin for.
const MAX_BLOCK: usize = 1 << 16;
/// Most channels a host strip may ask for.
const MAX_CHANNELS: usize = 64;
/// Queue slots that only releases from `note_off` may take: one per key, so a queue that
/// parameter changes, note-ons or other MIDI filled still has room to release every held key on
/// a reset (#1464).
const RELEASE_RESERVE: usize = 128;
/// Most controllers (pedal, wheel, bend, pressure) remembered for a plugin activated again.
const CONTROLLERS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq)]
enum NoteMode {
    None,
    Clap,
    Midi,
}

/// A hosted CLAP plugin. Parameter ids are the CLAP param ids as decimal strings ("0", "17", …);
/// their human names are in `info().params`.
pub struct ClapPlugin {
    inst: Instance,
    info: &'static PluginInfo,
    /// CLAP id of each `info.params` entry (same order).
    ids: Vec<u32>,
    values: Vec<f32>,
    /// Pending events, kept sorted by time (stable for equal times). Never grows past `EVENT_CAP`.
    queue: Vec<Event>,
    inputs: PortBuffers,
    outputs: PortBuffers,
    in_main: Option<usize>,
    out_main: Option<usize>,
    notes: NoteMode,
    /// The note port takes raw MIDI (controllers, pitch bend, program changes).
    midi_in: bool,
    held: [bool; 128],
    /// The velocity of each held key's note-on.
    velocity: [u8; 128],
    /// Held keys to strike again with the next block: the plugin was activated again while they
    /// sounded, which ends its voices. Added by AbleCraft (AbleCraft #1736), as `controllers`.
    strike: [bool; 128],
    /// Where the controllers were last put (one message each), for the same case.
    controllers: Vec<[u8; 3]>,
    channels: usize,
    max_block: usize,
    latency: usize,
    steady: i64,
    transport: Option<Transport>,
}

impl ClapPlugin {
    pub(crate) fn new(inst: Instance, info: &'static PluginInfo) -> ClapPlugin {
        let ids: Vec<u32> = info.params.iter().map(|p| p.id.parse::<u32>().unwrap_or(u32::MAX)).collect();
        let values = info.params.iter().zip(&ids).map(|(p, id)| inst.param_value(*id).map_or(p.default, |v| p.clamp(v as f32))).collect();
        ClapPlugin {
            inst,
            info,
            ids,
            values,
            queue: Vec::with_capacity(EVENT_CAP),
            inputs: PortBuffers::new(&[], 0),
            outputs: PortBuffers::new(&[], 0),
            in_main: None,
            out_main: None,
            notes: NoteMode::None,
            midi_in: false,
            held: [false; 128],
            velocity: [0; 128],
            strike: [false; 128],
            controllers: Vec::with_capacity(CONTROLLERS),
            channels: 2,
            max_block: 0,
            latency: 0,
            steady: 0,
            transport: None,
        }
    }

    /// Re-reads every parameter value from the plugin (after a state load).
    fn refresh_values(&mut self) {
        for ((v, p), id) in self.values.iter_mut().zip(self.info.params).zip(&self.ids) {
            if let Some(x) = self.inst.param_value(*id) {
                *v = p.clamp(x as f32);
            }
        }
        // Pending changes from before the load would undo it.
        self.queue.retain(|e| !matches!(e, Event::Param { .. }));
    }

    /// What the plugin asks its host for while it runs; stays valid after the instance is dropped.
    /// Added by AbleCraft (AbleCraft #1736).
    pub fn requests(&self) -> HostRequests {
        HostRequests { link: self.inst.link() }
    }

    /// The plugin was activated (again): what it asked for before, or while it was, has been
    /// answered, and the keys still held are struck again with the next block, the controllers
    /// where they were.
    fn activated(&mut self) {
        let asked = self.inst.state();
        asked.restart.store(false, Ordering::Relaxed);
        asked.latency_changed.store(false, Ordering::Relaxed);
        if !self.inst.is_active() || !self.held.contains(&true) && self.controllers.is_empty() {
            return;
        }
        for (key, (s, h)) in (0u8..).zip(self.strike.iter_mut().zip(&self.held)) {
            // (a key whose note-on still waits in the queue is struck by that)
            *s = *h && !self.queue.iter().any(|e| strikes(e, key));
        }
        for at in 0..self.controllers.len() {
            let Some(&data) = self.controllers.get(at) else { break };
            if !self.queue.iter().any(|e| matches!(e, Event::Midi { data: d, .. } if same_controller(*d, data))) {
                self.push(Event::Midi { time: 0, data });
            }
        }
    }

    /// Notes whether the last activation was refused; a refusal after it ran is told once.
    fn refused(&self, now: bool) {
        let s = self.inst.state();
        let was = s.refused.swap(now, Ordering::Relaxed);
        s.refusal.store(now && (!was || s.refusal.load(Ordering::Relaxed)), Ordering::Relaxed);
    }

    /// What a plugin that refused to be activated is given may be what it needs: it is tried again
    /// (AbleCraft #1900).
    fn try_again(&self) {
        if self.inst.state().refused.load(Ordering::Relaxed) {
            self.inst.state().restart.store(true, Ordering::Relaxed);
        }
    }

    /// Queues the note-on of `key`, with its tuning.
    fn push_on(&mut self, time: u32, key: u8, velocity: u8) {
        match self.notes {
            NoteMode::Clap => {
                self.push(Event::NoteOn { time, key, velocity: f64::from(velocity) / 127.0 });
                // the host's tuning: the note's own distance from equal temperament, as a tuning
                // expression (plugins that don't take expressions simply ignore it)
                let cents = soundcraft_dsp::tune_cents(key);
                if cents.abs() > 0.01 {
                    self.push(Event::Tuning { time, key, semitones: f64::from(cents) / 100.0 });
                }
            }
            NoteMode::Midi => self.push(Event::Midi { time, data: [0x90, key, velocity] }),
            NoteMode::None => {}
        }
    }

    /// Queues the keys to strike again (see `strike`), each let go first: a plugin that kept its
    /// voice has one of them, not two.
    fn strike_again(&mut self) {
        if !self.strike.contains(&true) {
            return;
        }
        for key in 0..128u8 {
            let at = usize::from(key);
            if self.strike.get_mut(at).is_some_and(std::mem::take) {
                if let Some(e) = release_event(self.notes, 0, key) {
                    let _ = push_event(&mut self.queue, e, true);
                }
                self.push_on(0, key, self.velocity.get(at).copied().unwrap_or(100));
            }
        }
    }

    /// Queues an event other than a note release; see [`push_event`].
    fn push(&mut self, e: Event) {
        push_event(&mut self.queue, e, false);
    }
}

/// Whether `e` is a note-on of `key`.
fn strikes(e: &Event, key: u8) -> bool {
    match *e {
        Event::NoteOn { key: k, .. } => k == key,
        Event::Midi { data: [status, k, velocity], .. } => status == 0x90 && k == key && velocity > 0,
        _ => false,
    }
}

/// Whether two MIDI messages put the same controller somewhere (a control change of one number,
/// the pitch bend or the pressure of one channel).
fn same_controller(a: [u8; 3], b: [u8; 3]) -> bool {
    a[0] == b[0] && (a[0] & 0xF0 != 0xB0 || a[1] == b[1])
}

/// Whether Reset All Controllers (CC 121) puts back what message `m` did (MIDI's Recommended Practice 015):
/// not the bank, volume, pan, the sound and the effect controllers. Added by AbleCraft (AbleCraft #1894).
fn reset_by_121(m: [u8; 3]) -> bool {
    m[0] & 0xF0 != 0xB0 || !matches!(m[1], 0 | 7 | 10 | 32 | 70..=79 | 91..=95)
}

/// What a running CLAP plugin asked its host for. Added by AbleCraft (AbleCraft #1736): nothing
/// read the plugin's requests, so one whose latency or ports changed was never activated again.
#[derive(Clone)]
pub struct HostRequests {
    link: Arc<GuiLink>,
}

impl HostRequests {
    /// Gives the plugin the `on_main_thread` call it asked for. Main thread only (nothing happens
    /// on another one).
    pub fn service(&self) {
        self.link.service_callback();
    }

    /// `service` on this thread, whichever it is: only for an instance nothing else uses meanwhile, as an
    /// offline render on a worker thread has (AbleCraft #1893).
    pub fn service_here(&self) {
        self.link.service_callback_here();
    }

    /// The plugin wants to be activated again (`request_restart`, or `latency.changed`, which is
    /// only allowed while it is): with [`Plugin::prepare`], which answers every request made until
    /// then.
    pub fn restart_wanted(&self) -> bool {
        let h = self.link.host();
        h.restart.load(Ordering::Relaxed) || h.latency_changed.load(Ordering::Relaxed)
    }

    /// The plugin refused to be activated the last time: it is off until it is activated again, which
    /// it is the next time a control or its state changes (AbleCraft #1900).
    pub fn refused(&self) -> bool {
        self.link.host().refused.load(Ordering::Relaxed)
    }

    /// Whether it refused since this was last asked, having run before.
    pub fn take_refusal(&self) -> bool {
        self.link.host().refusal.swap(false, Ordering::Relaxed)
    }
}

/// Inserts keeping the queue time-sorted; drops the event when the queue is full (never
/// allocates on the audio thread). Only a `release` may take the last [`RELEASE_RESERVE`] slots.
/// Returns whether the event was queued.
fn push_event(queue: &mut Vec<Event>, e: Event, release: bool) -> bool {
    let room = if release { queue.capacity() } else { queue.capacity().saturating_sub(RELEASE_RESERVE) };
    if queue.len() >= room {
        return false;
    }
    let pos = queue.iter().rposition(|q| q.time() <= e.time()).map_or(0, |i| i + 1);
    queue.insert(pos, e);
    true
}

/// Queues the release of `key` at `time`. The key stays held when the queue has no room, so a
/// later reset still releases it (#1464).
fn queue_release(queue: &mut Vec<Event>, held: &mut [bool; 128], notes: NoteMode, time: u32, key: u8) {
    if let Some(e) = release_event(notes, time, key)
        && push_event(queue, e, true)
        && let Some(h) = held.get_mut(usize::from(key))
    {
        *h = false;
    }
}

/// The release of `key` in the note port's dialect (`None` without a note port).
fn release_event(notes: NoteMode, time: u32, key: u8) -> Option<Event> {
    match notes {
        NoteMode::Clap => Some(Event::NoteOff { time, key }),
        NoteMode::Midi => Some(Event::Midi { time, data: [0x80, key, 0] }),
        NoteMode::None => None,
    }
}

/// The queue after a reset: [`keep_releases`], then a release at the start of the next block for
/// every key still `held` that has none yet, so each key is released once. Clears `held`.
///
/// It never runs out of room: events other than `note_off` releases fill at most
/// `capacity - RELEASE_RESERVE` slots, and the releases left are one per key.
fn release_on_reset(queue: &mut Vec<Event>, held: &mut [bool; 128], notes: NoteMode) {
    keep_releases(queue);
    for e in queue.iter() {
        let key = match *e {
            Event::NoteOff { key, .. } => Some(key),
            // Channel 1, where `note_off` sends them.
            Event::Midi { data: [status, key, velocity], .. } if status & 0x0F == 0 && is_midi_note_off(status, velocity) => Some(key),
            _ => None,
        };
        if let Some(h) = key.and_then(|k| held.get_mut(usize::from(k))) {
            *h = false;
        }
    }
    for key in 0..128u8 {
        if held.get(usize::from(key)).copied().unwrap_or(false)
            && let Some(e) = release_event(notes, 0, key)
        {
            let _ = push_event(queue, e, true);
        }
    }
    *held = [false; 128];
}

/// What a reset keeps of the pending events: parameter changes, and the releases (CLAP note-offs
/// and MIDI note-offs, one per channel and key), all moved to the start of the next block. Note-ons
/// and other MIDI belong to the position being left. One release per key leaves room in the queue
/// for `all_notes_off`.
fn keep_releases(queue: &mut Vec<Event>) {
    let mut clap_off = [false; 128];
    let mut midi_off = [[false; 128]; 16];
    queue.retain(|e| match *e {
        Event::Param { .. } => true,
        Event::NoteOff { key, .. } => first_release(clap_off.get_mut(usize::from(key))),
        Event::Midi { data: [status, key, velocity], .. } if is_midi_note_off(status, velocity) => {
            first_release(midi_off.get_mut(usize::from(status & 0x0F)).and_then(|c| c.get_mut(usize::from(key))))
        }
        _ => false,
    });
    for e in queue.iter_mut() {
        e.set_time(0);
    }
}

/// Marks a key's release as seen; true only the first time (false for a key out of range).
fn first_release(seen: Option<&mut bool>) -> bool {
    seen.is_some_and(|s| !std::mem::replace(s, true))
}

/// A MIDI 1.0 note-off: status 0x8n, or a note-on (0x9n) with velocity 0.
fn is_midi_note_off(status: u8, velocity: u8) -> bool {
    match status & 0xF0 {
        0x80 => true,
        0x90 => velocity == 0,
        _ => false,
    }
}

fn pick_main(ports: &[crate::ffi::PortInfo]) -> Option<usize> {
    ports.iter().position(|p| p.main && p.channels > 0).or_else(|| ports.iter().position(|p| p.channels > 0))
}

fn note_mode(p: Option<NotePort>) -> NoteMode {
    match p {
        Some(p) if p.supported & CLAP_NOTE_DIALECT_CLAP != 0 => NoteMode::Clap,
        Some(p) if p.supported & CLAP_NOTE_DIALECT_MIDI != 0 => NoteMode::Midi,
        _ => NoteMode::None,
    }
}

/// Copy `n` frames from `start` of the host buffers into the plugin's input `port` (mono sources
/// fill every port channel).
fn feed_input(inputs: &mut PortBuffers, port: usize, io: &[Vec<f32>], ch: usize, (start, n): (usize, usize)) {
    for c in 0..inputs.channels(port) {
        let src = io.get(c.min(ch - 1)).and_then(|s| s.get(start..start + n));
        if let (Some(src), Some(dst)) = (src, inputs.channel_mut(port, c).and_then(|d| d.get_mut(..n))) {
            dst.copy_from_slice(src);
        }
    }
}

/// Copy `n` frames of the plugin's output `port` into the host buffers from `start`; a mono host
/// buffer takes the average of a stereo port.
fn read_output(outputs: &PortBuffers, port: usize, io: &mut [Vec<f32>], ch: usize, (start, n): (usize, usize)) {
    let oc = outputs.channels(port);
    for (c, dst) in io.iter_mut().take(ch).enumerate() {
        let Some(dst) = dst.get_mut(start..start + n) else { continue };
        if ch == 1 && oc >= 2 {
            if let (Some(l), Some(r)) = (outputs.channel(port, 0), outputs.channel(port, 1)) {
                for ((d, a), b) in dst.iter_mut().zip(l).zip(r) {
                    *d = 0.5 * (a + b);
                }
            }
        } else if let Some(src) = outputs.channel(port, c.min(oc.saturating_sub(1))).and_then(|s| s.get(..n)) {
            dst.copy_from_slice(src);
        }
    }
}

impl Plugin for ClapPlugin {
    fn info(&self) -> &'static PluginInfo {
        self.info
    }

    fn prepare(&mut self, sample_rate: f32, max_block: usize, channels: usize) {
        let sr = if sample_rate.is_finite() && sample_rate > 0.0 { f64::from(sample_rate) } else { 48_000.0 };
        let mb = max_block.clamp(1, MAX_BLOCK);
        self.channels = channels.clamp(1, MAX_CHANNELS);
        self.inst.deactivate();
        self.inst.service_callback();
        let ports = self.inst.audio_ports(true).and_then(|ins| Ok((ins, self.inst.audio_ports(false)?)));
        let (ins, outs) = match ports {
            Ok(p) => p,
            Err(e) => {
                // Unsupported layout: stay inactive (`process` passes audio through untouched).
                log::warn!("{}: {e}", self.info.id);
                self.inputs = PortBuffers::new(&[], 0);
                self.outputs = PortBuffers::new(&[], 0);
                self.in_main = None;
                self.out_main = None;
                self.max_block = 0;
                self.latency = 0;
                self.refused(true);
                self.activated();
                return;
            }
        };
        self.in_main = pick_main(&ins);
        self.out_main = pick_main(&outs);
        self.inputs = PortBuffers::new(&ins.iter().map(|p| p.channels).collect::<Vec<_>>(), mb);
        self.outputs = PortBuffers::new(&outs.iter().map(|p| p.channels).collect::<Vec<_>>(), mb);
        let port = self.inst.note_port();
        self.notes = note_mode(port);
        self.midi_in = port.is_some_and(|p| p.supported & CLAP_NOTE_DIALECT_MIDI != 0);
        self.max_block = mb;
        if self.inst.state().refused.load(Ordering::Relaxed) {
            // (the controls moved since wait for a `process` that doesn't come: it gets them now)
            let moved: Vec<Event> = self.queue.iter().filter(|e| matches!(e, Event::Param { .. })).copied().collect();
            if self.inst.flush(&moved) {
                self.queue.retain(|e| !matches!(e, Event::Param { .. }));
            }
        }
        match self.inst.activate(sr, 1, u32::try_from(mb).unwrap_or(u32::MAX)) {
            Ok(()) => {
                self.latency = self.inst.latency() as usize;
                self.refused(false);
            }
            Err(e) => {
                log::warn!("{}: {e}", self.info.id);
                self.latency = 0;
                self.refused(true);
            }
        }
        self.activated();
    }

    fn set_offline(&mut self, offline: bool) {
        // `clap.render`: plugins without it render the same way either way.
        self.inst.set_render_mode(offline);
    }

    fn reset(&mut self) {
        self.inst.reset();
        // Keep pending releases and release whatever is still held: CLAP asks `reset` to kill
        // voices, but some plugins' doesn't (Surge XT's), and they would sound on with nothing
        // left to release them (#1464).
        release_on_reset(&mut self.queue, &mut self.held, self.notes);
        self.strike = [false; 128];
    }

    fn set_param(&mut self, id: &str, value: f32) -> bool {
        let Some(i) = self.info.params.iter().position(|p| p.id == id) else { return false };
        let (Some(pi), Some(&cid)) = (self.info.params.get(i), self.ids.get(i)) else { return false };
        let v = pi.clamp(value);
        if let Some(slot) = self.values.get_mut(i) {
            *slot = v;
        }
        // Coalesce with a pending change of the same parameter.
        if let Some(Event::Param { value, .. }) = self.queue.iter_mut().find(|e| matches!(e, Event::Param { id, .. } if *id == cid)) {
            *value = f64::from(v);
        } else {
            self.push(Event::Param { time: 0, id: cid, value: f64::from(v) });
        }
        self.try_again();
        true
    }

    fn param(&self, id: &str) -> Option<f32> {
        let i = self.info.params.iter().position(|p| p.id == id)?;
        self.values.get(i).copied()
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        if !self.inst.is_active() || self.max_block == 0 {
            // (notes and controllers it can't hear now aren't played later: what is still held, and
            // where the controllers are, is kept apart - AbleCraft #1900)
            self.queue.retain(|e| matches!(e, Event::Param { .. }));
            return;
        }
        let ch = self.channels.min(io.len());
        let frames = io.iter().take(ch).map(Vec::len).fold(frames, usize::min);
        if frames == 0 || ch == 0 {
            return;
        }
        self.strike_again();
        let last = u32::try_from(frames - 1).unwrap_or(u32::MAX);
        for e in &mut self.queue {
            if e.time() > last {
                e.set_time(last);
            }
        }
        let mut start = 0usize;
        while start < frames {
            let n = (frames - start).min(self.max_block);
            let end = u32::try_from(start + n).unwrap_or(u32::MAX);
            // Feed the main input port (mono sources fill every port channel).
            if let Some(p) = self.in_main {
                feed_input(&mut self.inputs, p, io, ch, (start, n));
            }
            let k = self.queue.iter().position(|e| e.time() >= end).unwrap_or(self.queue.len());
            let offset = u32::try_from(start).unwrap_or(u32::MAX);
            let events = self.queue.get(..k).unwrap_or(&[]);
            let r = self.inst.process(ProcessInput {
                frames: n,
                steady_time: self.steady,
                inputs: &mut self.inputs,
                outputs: &mut self.outputs,
                events,
                offset,
                transport: self.transport.as_ref(),
            });
            self.queue.drain(..k);
            self.steady = self.steady.saturating_add(i64::try_from(n).unwrap_or(0));
            match (r, self.out_main) {
                (Ok(_), Some(p)) => {
                    read_output(&self.outputs, p, io, ch, (start, n));
                }
                (Err(e), _) => log::debug!("{}: {e}", self.info.id),
                _ => {}
            }
            start += n;
        }
    }

    fn latency(&self) -> usize {
        self.latency
    }

    fn set_transport(&mut self, transport: &Transport) {
        self.transport = Some(*transport);
    }

    fn note_on(&mut self, offset: usize, note: u8, velocity: u8) {
        if note > 127 {
            return;
        }
        let time = u32::try_from(offset).unwrap_or(u32::MAX);
        let vel = velocity.min(127);
        if self.notes == NoteMode::None {
            return;
        }
        self.push_on(time, note, vel);
        let at = usize::from(note);
        if let (Some(h), Some(v), Some(s)) = (self.held.get_mut(at), self.velocity.get_mut(at), self.strike.get_mut(at)) {
            (*h, *v, *s) = (true, vel, false);
        }
    }

    fn note_off(&mut self, offset: usize, note: u8) {
        if note > 127 {
            return;
        }
        let time = u32::try_from(offset).unwrap_or(u32::MAX);
        if let Some(s) = self.strike.get_mut(usize::from(note)) {
            *s = false;
        }
        queue_release(&mut self.queue, &mut self.held, self.notes, time, note);
    }

    fn midi(&mut self, offset: usize, msg: [u8; 3]) {
        if self.midi_in {
            self.push(Event::Midi { time: u32::try_from(offset).unwrap_or(u32::MAX), data: msg });
            // (channel mode messages - All Notes Off and the like - are no place a controller is in)
            if matches!(msg[0] & 0xF0, 0xB0 | 0xD0 | 0xE0) && (msg[0] & 0xF0 != 0xB0 || msg[1] < 120) {
                if let Some(c) = self.controllers.iter_mut().find(|c| same_controller(**c, msg)) {
                    *c = msg;
                } else if self.controllers.len() < CONTROLLERS {
                    self.controllers.push(msg);
                }
            } else if msg[0] & 0xF0 == 0xB0 && msg[1] == 121 {
                // (they are back where they were: sent again after a restart, the pedal held on for good)
                self.controllers.retain(|c| c[0] & 0x0F != msg[0] & 0x0F || !reset_by_121(*c));
            }
        }
    }

    fn all_notes_off(&mut self) {
        for k in 0..128u8 {
            if self.held.get(k as usize).copied().unwrap_or(false) {
                self.note_off(0, k);
            }
        }
    }

    fn load_state(&mut self, data: &[u8]) -> bool {
        let ok = self.inst.load_state(data);
        if ok {
            self.refresh_values();
            // (one that says another latency without asking for its restart: it takes effect when
            // it is activated again all the same)
            if self.inst.is_active() && self.inst.latency() as usize != self.latency {
                self.inst.state().restart.store(true, Ordering::Relaxed);
            }
            self.try_again();
        }
        ok
    }

    fn open_editor(&mut self) -> Result<(), String> {
        let link = self.inst.gui().ok_or_else(|| "this plugin has no editor".to_string())?;
        link.open(self.info.name)
    }

    fn close_editor(&mut self) {
        if let Some(link) = self.inst.gui() {
            link.close();
        }
    }

    fn editor(&mut self) -> Option<Box<dyn PluginEditor>> {
        let link = self.inst.gui()?;
        Some(Box::new(ClapEditor { link, info: self.info, ids: self.ids.clone() }))
    }

    fn state_reader(&mut self) -> Option<Box<dyn soundcraft_dsp::PluginStateReader>> {
        let link = self.inst.state_link()?;
        Some(Box::new(move || link.save_state()))
    }
}

/// A CLAP plugin's floating editor, driven from the main thread (see [`GuiLink`]).
struct ClapEditor {
    link: Arc<GuiLink>,
    info: &'static PluginInfo,
    ids: Vec<u32>,
}

impl PluginEditor for ClapEditor {
    fn open(&mut self) -> Result<(), String> {
        // Edits reported before the editor opened are stale.
        let _ = self.link.idle();
        self.link.open(self.info.name)
    }

    fn close(&mut self) {
        self.link.close();
    }

    fn is_open(&self) -> bool {
        self.link.is_open()
    }

    fn idle(&mut self) -> Vec<(String, f32)> {
        let raw = self.link.idle();
        let mut out: Vec<(String, f32)> = Vec::new();
        for (cid, v) in raw {
            let Some(i) = self.ids.iter().position(|&x| x == cid) else { continue };
            let Some(p) = self.info.params.get(i) else { continue };
            let v = p.clamp(v as f32);
            // Keep only the latest value per parameter.
            match out.iter_mut().find(|(id, _)| id == p.id) {
                Some(e) => e.1 = v,
                None => out.push((p.id.to_string(), v)),
            }
        }
        out
    }

    fn state_changed(&mut self) -> bool {
        let h = self.link.host();
        let changed = h.dirty.swap(false, Ordering::Relaxed);
        // (changed in its own window: one that refused to be activated is tried again - AbleCraft #1900)
        if changed && h.refused.load(Ordering::Relaxed) {
            h.restart.store(true, Ordering::Relaxed);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests' own plugin (`ffi::fake`) as the host makes one: activated once already.
    fn plugin(by_callback: bool) -> ClapPlugin {
        made(if by_callback { "by callback" } else { "at once" })
    }

    fn made(how: &str) -> ClapPlugin {
        static INFO: PluginInfo = PluginInfo {
            id: "clap:fake",
            name: "Fake",
            category: soundcraft_dsp::Category::Instrument,
            short_name: "Fake",
            params: &[soundcraft_dsp::ParamInfo {
                id: "7",
                name: "Look",
                unit: soundcraft_dsp::Unit::None,
                min: 0.0,
                max: 4_800.0,
                default: 0.0,
                taper: soundcraft_dsp::Taper::Linear,
                choices: &[],
            }],
            is_instrument: true,
            audiosuite: false,
        };
        let mut p = ClapPlugin::new(crate::ffi::fake(how), &INFO);
        p.prepare(48_000.0, 1024, 2);
        let _ = crate::ffi::heard(&p.inst);
        p
    }

    fn block(p: &mut ClapPlugin) -> Vec<String> {
        p.process(&mut vec![vec![0.0; 64]; 2], 64);
        crate::ffi::heard(&p.inst)
    }

    /// The latency is read after the state is there, and a state given later asks for another
    /// activation, which reads it again (AbleCraft #1736).
    #[test]
    fn a_latency_that_comes_with_the_state_is_read() {
        let mut p = plugin(false);
        let asks = p.requests();
        assert!(p.load_state(&480u32.to_le_bytes()));
        p.prepare(48_000.0, 64, 2);
        assert_eq!((p.latency(), asks.restart_wanted()), (480, false), "one activation is enough");
        assert!(p.load_state(&96u32.to_le_bytes()));
        assert_eq!((p.latency(), asks.restart_wanted()), (480, true), "a patch given while it runs asks for another");
        p.prepare(48_000.0, 64, 2);
        assert_eq!((p.latency(), asks.restart_wanted()), (96, false));
        // the same latency again: nothing to activate it for
        assert!(p.load_state(&96u32.to_le_bytes()));
        assert!(!asks.restart_wanted());
    }

    /// One that says another latency after its state was loaded, and asks for nothing, is activated again
    /// all the same: the host asks (AbleCraft #1903).
    #[test]
    fn a_quiet_plugins_new_latency_is_read_too() {
        let mut p = made("quiet");
        let asks = p.requests();
        assert!(p.load_state(&480u32.to_le_bytes()));
        assert_eq!((p.latency(), asks.restart_wanted()), (0, true));
        p.prepare(48_000.0, 64, 2);
        assert_eq!((p.latency(), asks.restart_wanted()), (480, false));
        assert!(p.load_state(&480u32.to_le_bytes()));
        assert!(!asks.restart_wanted(), "the same latency: nothing to activate it for");
    }

    /// A plugin that refuses to be activated again is off, which is told once, and is tried again as soon
    /// as a control or its state changes - with the control where it was put. The notes it missed aren't
    /// played late; a key still held sounds (AbleCraft #1900).
    #[test]
    fn a_plugin_that_refused_is_tried_again_with_the_next_change() {
        let mut p = plugin(false);
        let asks = p.requests();
        assert!(!asks.refused() && !asks.take_refusal());
        p.set_param("7", crate::ffi::REFUSES as f32);
        let _ = block(&mut p);
        assert!(asks.restart_wanted());
        p.prepare(48_000.0, 64, 2);
        assert!(asks.refused() && asks.take_refusal() && !asks.take_refusal(), "told once");
        assert_eq!((p.latency(), asks.restart_wanted()), (0, false), "and it asks for nothing by itself");
        for key in [60, 61] {
            p.note_on(0, key, 90);
        }
        p.note_off(0, 61);
        assert_eq!(block(&mut p), Vec::<String>::new(), "off");
        // moved, but not to where it starts: tried, and refused without another word
        p.set_param("7", crate::ffi::REFUSES as f32);
        assert!(asks.restart_wanted());
        p.prepare(48_000.0, 64, 2);
        assert!(asks.refused() && !asks.take_refusal() && !asks.restart_wanted());
        let _ = crate::ffi::heard(&p.inst);
        p.set_param("7", 480.0);
        assert!(asks.restart_wanted());
        p.prepare(48_000.0, 64, 2);
        assert_eq!((p.latency(), asks.refused(), asks.restart_wanted()), (480, false, false));
        assert_eq!(block(&mut p), ["flush 480", "activate", "off 60", "on 60 90"]);
        // by another state
        assert!(p.load_state(&crate::ffi::REFUSES.to_le_bytes()) && asks.restart_wanted());
        p.prepare(48_000.0, 64, 2);
        assert!(asks.refused() && asks.take_refusal());
        assert!(p.load_state(&96u32.to_le_bytes()) && asks.restart_wanted());
        p.prepare(48_000.0, 64, 2);
        assert_eq!((p.latency(), asks.refused()), (96, false));
    }

    /// A control that changes the latency: the plugin asks from inside `process`, several times,
    /// and one activation answers them all. What needs none doesn't ask (AbleCraft #1736).
    #[test]
    fn a_restart_asked_for_while_playing_is_seen_and_answered_once() {
        let mut p = plugin(false);
        let asks = p.requests();
        let _ = block(&mut p);
        assert!(!asks.restart_wanted(), "nothing asked for");
        for look in [100.0, 200.0, 480.0] {
            p.set_param("7", look);
            let _ = block(&mut p);
            assert!(asks.restart_wanted());
        }
        assert_eq!(p.latency(), 0, "until it is activated again it holds the sound up as before");
        p.prepare(48_000.0, 64, 2);
        assert_eq!((p.latency(), asks.restart_wanted()), (480, false));
        assert_eq!(block(&mut p), ["activate"], "once");
        assert!(!asks.restart_wanted());
        // `latency.changed` alone, without a request
        p.inst.state().latency_changed.store(true, Ordering::Relaxed);
        assert!(asks.restart_wanted());
        // (and a handle kept longer than the plugin does nothing)
        drop(p);
        asks.service();
    }

    /// A plugin that asks for a callback first gets it without an open editor, on the main thread
    /// only (AbleCraft #1736). (macOS knows its main thread by itself: no test runs there.)
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_restart_asked_for_on_the_main_thread_is_seen() {
        let mut p = plugin(true);
        let asks = p.requests();
        p.set_param("7", 480.0);
        let _ = block(&mut p);
        asks.service();
        assert!(!asks.restart_wanted(), "not on this thread");
        asks.service_here();
        assert!(asks.restart_wanted(), "but in a render of its own, on any");
        p.prepare(48_000.0, 64, 2);
        p.set_param("7", 960.0);
        let _ = block(&mut p);
        let there = asks.clone();
        std::thread::Builder::new().name("main".into()).spawn(move || there.service()).unwrap().join().unwrap();
        assert!(asks.restart_wanted());
        p.prepare(48_000.0, 64, 2);
        assert_eq!(p.latency(), 960);
    }

    /// Reset All Controllers leaves the pedal, the wheels and the pressure of its channel where they began
    /// after a restart too; volume and pan, and the other channels, stay as they were set (AbleCraft #1894).
    #[test]
    fn controllers_that_were_reset_stay_so_after_a_restart() {
        let mut p = plugin(false);
        for m in [[0xB0, 64, 127], [0xB0, 1, 90], [0xE0, 0, 96], [0xD0, 70, 0], [0xB0, 7, 100], [0xB0, 10, 20], [0xB1, 64, 127], [0xB0, 121, 0], [0xB0, 1, 33]] {
            p.midi(0, m);
        }
        let _ = block(&mut p);
        p.prepare(48_000.0, 64, 2);
        assert_eq!(block(&mut p), ["activate", "midi [176, 7, 100]", "midi [176, 10, 20]", "midi [177, 64, 127]", "midi [176, 1, 33]"]);
    }

    /// Activated again, the plugin has its voices back: the keys still held are struck as they
    /// were, and the pedal is where it was; a key let go of or struck anew meanwhile is not struck
    /// twice (AbleCraft #1736).
    #[test]
    fn held_keys_sound_again_after_a_restart() {
        let mut p = plugin(false);
        for (key, velocity) in [(60, 90), (64, 50), (67, 70), (72, 30)] {
            p.note_on(0, key, velocity);
        }
        p.midi(0, [0xB0, 64, 127]);
        p.midi(0, [0xB0, 64, 90]);
        p.midi(0, [0xB0, 123, 0]);
        let _ = block(&mut p);
        p.note_off(0, 72);
        let _ = block(&mut p);
        p.prepare(48_000.0, 64, 2);
        // one let go, one struck anew before the next block
        p.note_off(0, 64);
        p.note_on(0, 67, 110);
        assert_eq!(block(&mut p), ["activate", "midi [176, 64, 90]", "off 64", "on 67 110", "off 60", "on 60 90"]);
        assert_eq!(block(&mut p), Vec::<String>::new(), "once");
        p.note_off(0, 60);
        assert_eq!(block(&mut p), ["off 60"]);
        // a note-on that still waits is the only one
        p.note_on(0, 62, 80);
        p.prepare(48_000.0, 64, 2);
        assert_eq!(block(&mut p).iter().filter(|h| *h == "on 62 80").count(), 1);
        // and a reset leaves nothing to strike
        p.prepare(48_000.0, 64, 2);
        p.reset();
        assert!(!block(&mut p).iter().any(|h| h.starts_with("on")));
    }

    /// A reset keeps parameter changes and one release per key, at the start of the next block,
    /// and drops note-ons and other MIDI.
    #[test]
    fn reset_keeps_params_and_one_release_per_key() {
        let mut q = vec![
            Event::Param { time: 0, id: 4, value: 0.5 },
            Event::NoteOn { time: 3, key: 60, velocity: 1.0 },
            Event::NoteOff { time: 5, key: 60 },
            Event::NoteOff { time: 9, key: 60 },
            Event::NoteOff { time: 12, key: 64 },
            Event::Midi { time: 20, data: [0x90, 62, 90] },
            Event::Midi { time: 21, data: [0xB0, 64, 127] },
            Event::Midi { time: 22, data: [0x80, 62, 0] },
            Event::Midi { time: 23, data: [0x80, 62, 40] },
            Event::Midi { time: 24, data: [0x83, 62, 0] },
            Event::Midi { time: 25, data: [0x91, 67, 0] },
            Event::Midi { time: 26, data: [0x80, 200, 0] },
        ];
        keep_releases(&mut q);
        assert_eq!(
            q,
            vec![
                Event::Param { time: 0, id: 4, value: 0.5 },
                Event::NoteOff { time: 0, key: 60 },
                Event::NoteOff { time: 0, key: 64 },
                Event::Midi { time: 0, data: [0x80, 62, 0] },
                Event::Midi { time: 0, data: [0x83, 62, 0] },
                Event::Midi { time: 0, data: [0x91, 67, 0] },
            ]
        );
    }

    /// A queue that parameter changes filled still releases every held key on a reset, once
    /// each, and keeps the parameter changes.
    #[test]
    fn a_full_queue_still_releases_every_held_key_on_reset() {
        for notes in [NoteMode::Clap, NoteMode::Midi] {
            let mut q = Vec::with_capacity(EVENT_CAP);
            for id in 0..EVENT_CAP as u32 {
                let _ = push_event(&mut q, Event::Param { time: 0, id, value: 0.0 }, false);
            }
            assert_eq!(q.len(), EVENT_CAP - RELEASE_RESERVE, "parameter changes leave the reserve free");
            // Keys 0..4 already have a release queued, and are held again after it.
            for key in 0..4u8 {
                let _ = push_event(&mut q, release_event(notes, 7, key).unwrap(), true);
            }
            let mut held = [true; 128];
            release_on_reset(&mut q, &mut held, notes);
            assert_eq!(held, [false; 128]);
            assert_eq!(q.iter().filter(|e| matches!(e, Event::Param { .. })).count(), EVENT_CAP - RELEASE_RESERVE, "{notes:?}");
            for key in 0..128u8 {
                let want = release_event(notes, 0, key).unwrap();
                assert_eq!(q.iter().filter(|e| **e == want).count(), 1, "{notes:?}: key {key} is released once");
            }
            assert_eq!(q.len(), EVENT_CAP);
        }
    }

    /// A release that finds the queue full (parameter changes plus duplicate releases) leaves its
    /// key held, so the reset that follows still releases it, as the mix's `all_notes_off`
    /// then `reset` does on Stop.
    #[test]
    fn a_release_the_full_queue_drops_is_sent_by_the_next_reset() {
        for notes in [NoteMode::Clap, NoteMode::Midi] {
            let mut q = Vec::with_capacity(EVENT_CAP);
            let mut held = [false; 128];
            for id in 0..EVENT_CAP as u32 {
                let _ = push_event(&mut q, Event::Param { time: 0, id, value: 0.0 }, false);
            }
            // Key 0 pressed and released over and over fills the reserve with its releases.
            for t in 0..RELEASE_RESERVE as u32 {
                held[0] = true;
                queue_release(&mut q, &mut held, notes, t, 0);
            }
            assert_eq!(q.len(), EVENT_CAP, "{notes:?}: the queue is full");
            held[5] = true;
            queue_release(&mut q, &mut held, notes, 0, 5);
            assert!(held[5], "{notes:?}: a release that was not queued leaves its key held");
            release_on_reset(&mut q, &mut held, notes);
            for key in [0u8, 5] {
                let want = release_event(notes, 0, key).unwrap();
                assert_eq!(q.iter().filter(|e| **e == want).count(), 1, "{notes:?}: key {key} is released once");
            }
            assert_eq!(held, [false; 128]);
        }
    }

    /// A queue full of releases still has room to release every held key after a reset.
    #[test]
    fn reset_keeps_room_to_release_every_held_key() {
        let mut q = Vec::with_capacity(EVENT_CAP);
        for i in 0..EVENT_CAP {
            q.push(Event::NoteOff { time: i as u32, key: (i % 4) as u8 });
        }
        keep_releases(&mut q);
        let want: Vec<Event> = (0..4u8).map(|key| Event::NoteOff { time: 0, key }).collect();
        assert_eq!(q, want, "one release per key remains");
    }
}
