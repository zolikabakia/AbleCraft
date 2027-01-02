//! Hosted plug-ins started again, and given another patch, while the Set plays (#1736).
//!
//! A plug-in whose latency or ports change asks for it: both count only from its next activation.
//! Loading a patch and activating can take long, and the formats want them on the interface's
//! thread: the running instance is taken out under the engine's lock with a `Resting` one in its
//! place, worked on with the lock released, and handed back under it. Meanwhile its part is silent
//! and holds the sound up as long as before, so the rest of the mix stays in time; what the music
//! tells it is kept and passed on when it is back.

use super::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The least time between two restarts of one plug-in (seconds). One that asks with every move of
/// a control is started again for all of them together; one that is never content doesn't fall
/// silent for good.
const APART: f64 = 0.2;

/// The running hosted plug-ins' requests, by device id (`Readout::asks`).
pub(super) type AsksList = Vec<(u64, Arc<dyn crate::plugins::Asks>)>;

/// How many controllers' last messages a resting plug-in keeps.
const CONTROLLERS: usize = 64;

/// What a plug-in was told while it rested.
struct Told {
    /// Each control's new value; NaN: none.
    params: Vec<f32>,
    /// The notes begun and not ended since, by their velocity (0: none), and those ended.
    on: [u8; 128],
    off: [bool; 128],
    all_off: bool,
    reset: bool,
    midi: Vec<[u8; 3]>,
    transport: Option<Transport>,
}

/// The place of a plug-in that is being worked on.
struct Resting {
    info: &'static soundcraft_dsp::PluginInfo,
    latency: usize,
    tail: usize,
    told: Arc<Mutex<Told>>,
}

impl Resting {
    fn of(p: &dyn Plugin) -> Resting {
        let told = Told { params: vec![f32::NAN; p.info().params.len()], on: [0; 128], off: [false; 128], all_off: false, reset: false, midi: Vec::with_capacity(CONTROLLERS), transport: None };
        Resting { info: p.info(), latency: p.latency(), tail: p.tail_samples(), told: Arc::new(crate::par::ready(told)) }
    }

    /// Never waits: what it was told is looked at only once it plays no more.
    fn note(&self, f: impl FnOnce(&mut Told)) {
        if let Ok(mut t) = self.told.try_lock() {
            f(&mut t);
        }
    }

    fn at(&self, id: &str) -> Option<usize> {
        self.info.params.iter().position(|p| p.id == id)
    }
}

impl Plugin for Resting {
    fn info(&self) -> &'static soundcraft_dsp::PluginInfo {
        self.info
    }
    fn prepare(&mut self, _sample_rate: f32, _max_block: usize, _channels: usize) {}
    fn reset(&mut self) {
        self.note(|t| {
            t.reset = true;
            t.on = [0; 128];
            t.midi.clear();
        });
    }
    /// (NaN, what `param` gave: back to the value the plug-in itself has)
    fn set_param(&mut self, id: &str, value: f32) -> bool {
        let Some(i) = self.at(id) else { return false };
        self.note(|t| t.params[i] = value);
        true
    }
    /// The value it was given here, or NaN: only the plug-in itself knows it.
    fn param(&self, id: &str) -> Option<f32> {
        let i = self.at(id)?;
        Some(self.told.try_lock().map_or(f32::NAN, |t| t.params[i]))
    }
    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        for c in io {
            c.iter_mut().take(frames).for_each(|v| *v = 0.0);
        }
    }
    fn latency(&self) -> usize {
        self.latency
    }
    fn tail_samples(&self) -> usize {
        self.tail
    }
    fn set_transport(&mut self, transport: &Transport) {
        self.note(|t| t.transport = Some(*transport));
    }
    fn note_on(&mut self, _offset: usize, note: u8, velocity: u8) {
        self.note(|t| {
            if let Some(v) = t.on.get_mut(usize::from(note)) {
                *v = velocity;
            }
        });
    }
    fn note_off(&mut self, _offset: usize, note: u8) {
        self.note(|t| {
            let k = usize::from(note);
            if let (Some(v), Some(off)) = (t.on.get_mut(k), t.off.get_mut(k)) {
                (*v, *off) = (0, true);
            }
        });
    }
    fn midi(&mut self, _offset: usize, msg: [u8; 3]) {
        self.note(|t| {
            let same = |m: &[u8; 3]| m[0] == msg[0] && (!matches!(msg[0] & 0xF0, 0xA0 | 0xB0) || m[1] == msg[1]);
            // (the last one last: a pedal pressed again after Reset All Controllers stays down - #1894)
            if let Some(k) = t.midi.iter().position(same) {
                t.midi.remove(k);
            }
            if t.midi.len() < CONTROLLERS {
                t.midi.push(msg);
            }
        });
    }
    fn all_notes_off(&mut self) {
        self.note(|t| {
            t.all_off = true;
            t.on = [0; 128];
        });
    }
}

/// Tells `d`'s plug-in, back in its place, what came while it rested.
fn pass_on(d: &mut DevRt, t: &Told) {
    let p = &mut d.plugin;
    if let Some(x) = &t.transport {
        p.set_transport(x);
    }
    if t.all_off {
        p.all_notes_off();
    }
    if t.reset {
        p.reset();
    }
    for (i, pi) in p.info().params.iter().enumerate() {
        // (an envelope took the control meanwhile: it goes back to what the plug-in has)
        if let Some(r) = d.rest.get_mut(i).filter(|r| r.0.is_nan()) {
            r.0 = p.param(pi.id).unwrap_or(pi.default);
        }
        if let Some(v) = t.params.get(i).filter(|v| !v.is_nan()) {
            p.set_param(pi.id, *v);
        }
    }
    for m in &t.midi {
        p.midi(0, *m);
    }
    for k in 0..128u8 {
        if t.off[usize::from(k)] {
            p.note_off(0, k);
        }
        if t.on[usize::from(k)] > 0 {
            p.note_on(0, k, t.on[usize::from(k)]);
        }
    }
}

/// Gives plug-in `p` the patch `st`; one that has to be started again for it (it `asks`) is,
/// so its latency is the patch's. False when it refused the patch.
pub(super) fn load_patch(p: &mut dyn Plugin, asks: Option<&Arc<dyn crate::plugins::Asks>>, st: &[u8], sr: f32) -> bool {
    let ok = p.load_state(st);
    if ok && asks.is_some_and(|a| a.restart_wanted()) {
        p.prepare(sr, CHUNK, 2);
    }
    ok
}

/// Works on the running plug-in of device `uid` with the engine's lock released (see above): `f`'s
/// answer and the device, back in its place, are given to `after` under the lock. Nothing happens
/// when the device doesn't run.
fn work_on(engine: &Mutex<Rt>, uid: u64, f: impl FnOnce(&mut dyn Plugin) -> bool, after: impl FnOnce(&mut DevRt, bool)) {
    let lock = || engine.lock().unwrap_or_else(|p| p.into_inner());
    let (mut p, told) = {
        let mut rt = lock();
        let Some(d) = rt.device_mut(uid).filter(|d| !d.faulted) else { return };
        let rest = Resting::of(&*d.plugin);
        let told = rest.told.clone();
        (std::mem::replace(&mut d.plugin, Box::new(rest)), told)
    };
    let done = catch_unwind(AssertUnwindSafe(|| f(&mut *p)));
    let rested = {
        let mut rt = lock();
        // (in its track's own tuning, as while it plays: a note's is asked for as it is struck - #1895)
        let Some((d, tuning)) = rt.tracks.values_mut().find_map(|tr| find_dev_mut(&mut tr.devs, uid).map(|d| (d, tr.tuning.clone()))) else { return };
        let rested = std::mem::replace(&mut d.plugin, p);
        let t = told.lock().unwrap_or_else(|p| p.into_inner());
        if done.is_err() || catch_unwind(AssertUnwindSafe(|| soundcraft_dsp::with_tuning(tuning.as_deref(), || pass_on(d, &t)))).is_err() {
            d.faulted = true;
            count_panic();
        }
        after(d, done.unwrap_or(false));
        rt.take_latencies();
        rested
    };
    drop(rested);
}

/// Gives the running hosted plug-ins that `song` has with another patch (Reset to Defaults, an undo)
/// that patch, ahead of the sync that takes `song` (`DevRt::patched`).
pub(super) fn give_patches(engine: &Mutex<Rt>, song: &Song) {
    let mut hosted: Vec<&Device> = vec![];
    for d in song.all_tracks().flat_map(|t| &t.devices) {
        d.each_inside(&mut |d| {
            if d.state.is_some() && crate::plugins::is_hosted(&d.kind) {
                hosted.push(d);
            }
        });
    }
    if hosted.is_empty() {
        return;
    }
    let (sr, asks) = {
        let mut rt = engine.lock().unwrap_or_else(|p| p.into_inner());
        hosted.retain(|d| rt.device_mut(d.uid).is_some_and(|r| r.kind == d.kind && r.patch_no != d.patch_no));
        let asks: Vec<_> = hosted.iter().map(|d| rt.device_mut(d.uid).and_then(|r| r.asks.clone())).collect();
        (rt.sr, asks)
    };
    for (d, asks) in hosted.into_iter().zip(asks) {
        let Some(st) = d.state.as_deref() else { continue };
        work_on(engine, d.uid, |p| load_patch(p, asks.as_ref(), st, sr), |r, ok| r.patched = Some((d.patch_no, ok)));
    }
}

/// Starts the hosted plug-ins again that asked for it, and gives them the calls on this thread they
/// asked for: the interface's, every frame. `now` in seconds. Returns those that refused to start
/// since the last look (#1900).
pub(super) fn answer(engine: &Mutex<Rt>, readout: &Readout, now: f64) -> Vec<u64> {
    let asks = readout.asks.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let mut refusals = vec![];
    if asks.is_empty() {
        return refusals;
    }
    // (a plug-in's own code runs here: it can switch the drawing context - #997)
    let _keep = crate::glkeep::GlKeep::new();
    for (uid, a) in asks {
        a.service();
        let sr = a.restart_wanted().then(|| engine.lock().unwrap_or_else(|p| p.into_inner()));
        if let Some(sr) = sr.and_then(|mut rt| rt.device_mut(uid).is_some_and(|d| d.may_restart(now)).then_some(rt.sr)) {
            let start = |p: &mut dyn Plugin| {
                p.prepare(sr, CHUNK, 2);
                true
            };
            work_on(engine, uid, start, |_, _| ());
        }
        // (refused now, or as it was made for the Set or for a new rate)
        if a.take_refusal() {
            refusals.push(uid);
        }
    }
    refusals
}

impl DevRt {
    /// Whether it may be started again at `now` (seconds), which is noted then.
    fn may_restart(&mut self, now: f64) -> bool {
        let may = !self.faulted && self.restarted.is_none_or(|t| now - t >= APART);
        if may {
            self.restarted = Some(now);
        }
        may
    }
}

impl Rt {
    /// The list of what the hosted plug-ins ask for, for the plug-ins that run now.
    pub(super) fn list_asks(&mut self) {
        fn walk(ds: &[DevRt], out: &mut AsksList) {
            for d in ds {
                out.extend(d.asks.iter().map(|a| (d.uid, a.clone())));
                for c in d.chains.iter().chain(d.returns.iter()) {
                    walk(&c.devs, out);
                }
            }
        }
        let mut list = vec![];
        for tr in self.tracks.values() {
            walk(&tr.devs, &mut list);
        }
        *self.readout.asks.lock().unwrap_or_else(|p| p.into_inner()) = list;
    }

    /// Delay Compensation's waits for the latencies the devices have now, and the lines' room for
    /// them, here and not on the audio thread: the next block has them.
    fn take_latencies(&mut self) {
        self.readout.pdc_want.store(true, Relaxed);
        self.serve_pdc();
        let song = self.song.clone();
        let need = self.delay_room + self.longest_wait(&song);
        if need > 0 && need + CHUNK > self.lag_room {
            self.reserve_lag_room(need + CHUNK);
        }
    }

    /// For tests: as if the last restart of every device was long ago.
    #[cfg(test)]
    pub(crate) fn forget_restarts(&mut self) {
        let asks = self.readout.asks.lock().unwrap().clone();
        for (uid, _) in asks {
            self.device_mut(uid).unwrap().restarted = None;
        }
    }

    /// An offline render, before its next blocks: starts the plug-ins again that asked for it in the
    /// last ones. There is nobody to wait for it, so it is done in place.
    pub(super) fn restart_offline(&mut self) {
        let asks = self.readout.asks.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let (now, sr) = (self.frame as f64 / self.sr as f64, self.sr);
        for (uid, a) in asks {
            // (an export of each track renders on worker threads, where a call meant for the interface's
            // thread never came; nothing else uses these instances - #1893)
            a.service_here();
            if !a.restart_wanted() {
                continue;
            }
            let Some(d) = self.device_mut(uid) else { continue };
            if !d.may_restart(now) {
                continue;
            }
            let p = &mut d.plugin;
            if catch_unwind(AssertUnwindSafe(|| p.prepare(sr, CHUNK, 2))).is_err() {
                d.faulted = true;
                count_panic();
            }
        }
    }
}

#[cfg(test)]
#[path = "restart_tests.rs"]
mod tests;
