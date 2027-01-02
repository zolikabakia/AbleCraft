//! The realtime engine: plays session clips and the arrangement through the borrowed
//! SoundCraft instruments and effects, mixes tracks, sends, returns and the main bus.
//! The audio-device code follows the pattern of the borrowed AudioCraft engine.

mod restart;

use crate::model::*;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use soundcraft_dsp::{Plugin, SampleSource, Transport, db_to_gain};
use std::collections::HashMap;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize};
use std::sync::{Arc, Mutex, MutexGuard};

/// Frames per processing step. Events land on exact frames inside each step.
pub const CHUNK: usize = 64;
/// The largest callback block the output buffers are given room for ahead (frames).
const OUT_ROOM: usize = 8_192;
/// How many replaced Delay Compensation waits the audio thread keeps for the screen to let go
/// of (room made once; past it, rare, one is freed there) - #706.
const PDC_RETIRED_MAX: usize = 8;

struct DevRt {
    /// Blocks in a row this effect has had silence in and out (it rests after a few; see
    /// [`run_effect`])
    quiet: u32,
    /// Its Release control, if it has one in ms, and how many samples each ms of it takes to be over
    /// (`releases`)
    release: Option<(&'static str, f32)>,
    uid: u64,
    kind: String,
    /// a rack: the chain that last took a new note (Auto Select follows it), and how many times one
    /// did
    hit_chain: Option<usize>,
    hits: u32,
    /// a hosted plug-in: the number of the patch it runs with (`Device::patch_no`)
    patch_no: u32,
    /// another patch given to it ahead of the sync that says so: its number, and whether the
    /// plug-in took it (`restart::give_patches`)
    patched: Option<(u32, bool)>,
    /// what it asks for while it runs, and when it was last started again for that (seconds)
    asks: Option<Arc<dyn crate::plugins::Asks>>,
    restarted: Option<f64>,
    /// a drum kit: its own return chains, and the pads played apart (pad, its effects chain,
    /// its sends to the returns)
    returns: Vec<ChainRt>,
    kit_sep: Vec<(usize, Option<usize>, [f32; 2])>,
    /// Sidechain: the track whose sound this device listens to
    sc_src: Option<u64>,
    /// Delay Compensation for the sidechain: how long the key waits so it lines up with the
    /// sound reaching this device, and its line
    sc_lag: usize,
    sc_line: Vec<Vec<f32>>,
    sc_pos: usize,
    /// A working buffer: a sidechain key waiting (Delay Compensation), a drum kit's pad playing
    /// apart - made when the device syncs, so the audio thread asks for no memory
    work: Vec<Vec<f32>>,
    /// Its code panicked: switched off from then on (silent for an instrument, passed through
    /// for an effect) until it is made again - not run, and panicking, every block
    faulted: bool,
    /// It gave a sample that is no number: silenced, and the device reset (`not_a_number_out`)
    bad_out: bool,
    /// Its retry (switching it off) failed too: not tried again until it is switched on and off
    retry_failed: bool,
    /// Delay Compensation inside a drum kit whose pads have effects: lines for the plain pads,
    /// for the pads' sum before the kit's returns join, and one per pad played on its own
    kit_lag: Vec<(Vec<Vec<f32>>, usize)>,
    /// Hi-Quality: the effect runs inside the 2x oversampler (switching makes it afresh)
    hq: bool,
    plugin: Box<dyn Plugin>,
    instrument: bool,
    on: bool,
    /// Whether it runs: switched on, and in no silent chain (see `silence_stopped`).
    ran: bool,
    cache: Vec<f32>,
    sample_ptr: usize,
    /// Output of the device for its display (mono ring), when the device view draws a spectrum.
    scope: Vec<f32>,
    scope_pos: usize,
    gr: f32,
    peak: f32,
    /// the left and right peaks of its output since the last look (for its panel's meter)
    peak_lr: [f32; 2],
    /// what the device reports for its display (a granular instrument's grains)
    points: Vec<f32>,
    /// what the timed MIDI effects remember between chunks
    mfx: MidiFxState,
    /// The notes this instrument was given and hasn't let go: (pitch as it reached it, after
    /// the MIDI effects; note id) - for holding a pitch-only instrument's note-off back
    /// (`deliver_notes`)
    sounding: Vec<(u8, u32)>,
    /// The note-offs of a MIDI effect before it that left the chain (deleted, moved, put in
    /// another order): they come with its next block (`take_owed`)
    owed: Vec<Ev>,
    /// Hi-Quality switched: the instance it replaced, ringing its tail out on silence beside
    /// the new one (`ring_out`), so a reverb or delay doesn't stop dead
    retiring: Option<Retiring>,
    /// a modulator: the control it moves, its LFO phase (cycles), its follower level, and its
    /// last output (-1..1 times depth) for the device's display
    mod_targets: Vec<(u64, u8)>,
    mod_phase: f64,
    mod_env: f32,
    mod_out: f32,
    /// MIDI modulators: the latest input values (velocity, mod wheel, pitch bend, pressure,
    /// key, random; 0..1), Envelope MIDI's stage (0 rest, 1 attack, 2 decay / sustain,
    /// 3 release) and the keys held
    mod_src: [f32; 6],
    mod_stage: u8,
    mod_held: u16,
    /// The controls automation set this block (a bit each): a modulator moves around that value;
    /// and those it set the block before: one no envelope moves any more goes back (`drive`)
    automated: [u64; 4],
    driven: [u64; 4],
    /// A hosted plug-in: where each control stood when an envelope took it, and the Set's value
    /// then (a patch loaded with the plug-in isn't in the Set's values)
    rest: Vec<(f32, Option<f32>)>,
    /// A rack: its chains and its macros' mappings
    chains: Vec<ChainRt>,
    macro_maps: Vec<MacroMap>,
}

/// Memory for the MIDI effects that act over time: notes scheduled for later chunks (as
/// absolute frames), the keys held into an arpeggiator and its step, and the random pitch each
/// held key was given (so its note-off finds the same pitch).
#[derive(Default)]
struct MidiFxState {
    /// The bar where the song is, for what is timed in bars - a modulator too (`bars_to`)
    bars: crate::fx::Bars,
    /// Chord and Scale: what each held key's note-on became (key, id, how many, the pitches),
    /// so its note-off ends those notes, whatever the settings are by then (#824). Room kept
    /// when the device is made; a key past it is let go by the settings in force.
    became: Vec<(u8, u32, u8, [u8; 8])>,
    pending: Vec<(u64, Ev)>,
    held: Vec<(u8, u8)>,
    next_step: Option<u64>,
    step: usize,
    sounding: Option<(u8, u32)>,
    /// The notes an effect that keeps the played notes to itself took in and that are still down
    /// (`KEEPS_NOTES`; MIDI Chance: the ones it left out), pitch and id: the note-off of any other
    /// - down since before the effect came - goes on to the instrument (#1502)
    taken: Vec<(u8, u32)>,
    map: Vec<u8>,
    rng: crate::dsp_common::Rng,
    /// MIDI Monitor: the latest events (pitch, velocity, on) and the notes held now
    log: Vec<(u8, u8, bool)>,
    down: Vec<u8>,
    /// CC Control: what it last sent (mod wheel, bend, pressure, CC A, CC B; -1 = nothing yet)
    cc_sent: Vec<i32>,
    /// A spare event buffer (see `midi_fx_timed_apply`)
    scratch: Vec<Ev>,
    /// The Arpeggiator's keys and pattern, kept to be filled again each step: they were new
    /// lists every step on the audio thread (#20)
    arp_keys: Vec<(u8, u8)>,
    arp_seq: Vec<(u8, u8)>,
    /// MIDI Latch: the id of each note it holds (its note-off is sent with that id, whichever
    /// key press lets it go)
    latched: Vec<(u8, u32)>,
    /// MIDI Echo: how many copies each sounding note made (id, pitch, copies), so its note-off
    /// is echoed as many times; and how far apart they are
    echo_copies: Vec<(u32, u8, u8, i32)>,
    /// Strum: the notes that start together, kept to be filled again (a new list for each
    /// chord on the audio thread before - #645)
    chord: Vec<Ev>,
}

impl MidiFxState {
    /// The state of a device of `kind`, with the room its lists need: none asks the audio thread for
    /// memory the first times it plays (#1756).
    fn of(kind: &str) -> Self {
        let timed = midi_fx_timed(kind);
        fn room<T>(wanted: bool, n: usize) -> Vec<T> {
            Vec::with_capacity(if wanted { n } else { 0 })
        }
        MidiFxState {
            echo_copies: room(kind == "midi_echo", 256),
            // (a ball's or an echo's copies of thick chords, each a note-on and its note-off: the most)
            pending: room(timed, if matches!(kind, "midi_bounce" | "midi_echo") { 8192 } else { EVENTS_ROOM }),
            became: room(matches!(kind, "midi_chord" | "midi_scale"), 128),
            taken: room(KEEPS_NOTES.contains(&kind) || kind == "midi_chance", TAKEN_ROOM),
            held: room(timed, 128),
            latched: room(kind == "midi_latch", 128),
            down: room(matches!(kind, "midi_latch" | "midi_monitor"), 128),
            // (given to the track for its own list, and back: as much room as that has)
            scratch: room(timed || kind == "rack", EVENTS_ROOM),
            chord: room(kind == "midi_strum", EVENTS_ROOM),
            arp_keys: room(kind == "midi_arp", 128),
            // (eight octaves of them)
            arp_seq: room(kind == "midi_arp", 8 * 128),
            map: if kind == "midi_random" { (0..128).collect() } else { vec![] },
            log: room(kind == "midi_monitor", EVENTS_ROOM),
            cc_sent: room(kind == "midi_cc", 16),
            ..Default::default()
        }
    }
    /// Remembers a note taken in, in the room kept: the oldest makes way.
    fn take_in(&mut self, pitch: u8, id: u32) {
        if self.taken.len() >= TAKEN_ROOM {
            self.taken.remove(0);
        }
        self.taken.push((pitch, id));
    }
    /// The pitch the note of note-off `e` went down with, if it was taken in (`take_in`).
    fn give_back(&mut self, e: &Ev) -> Option<u8> {
        let k = self.taken.iter().position(|t| if e.id != 0 { t.1 == e.id } else { t.0 == e.pitch })?;
        Some(self.taken.remove(k).0)
    }
    /// Remembers what the note-on of `key` (with `id`) became: in place of a record of the same
    /// key and id, else in the room kept, the oldest record making way when it is full - it
    /// can't wear out and stop recording (#843). No memory asked for.
    fn keep_became(&mut self, key: u8, id: u32, out: &[u8]) {
        let mut a = [0u8; 8];
        let n = out.len().min(8);
        a[..n].copy_from_slice(&out[..n]);
        let rec = (key, id, n as u8, a);
        if let Some(b) = self.became.iter_mut().find(|b| b.0 == key && b.1 == id) {
            *b = rec;
            return;
        }
        if self.became.capacity() == 0 {
            return;
        }
        if self.became.len() == self.became.capacity() {
            self.became.remove(0);
        }
        self.became.push(rec);
    }
    /// What the note-on of `key` (by `id`, or by the key for a note without one) became, taken
    /// off the record.
    fn take_became(&mut self, key: u8, id: u32) -> Option<(u8, [u8; 8])> {
        let i = self.became.iter().position(|b| if id != 0 { b.1 == id && b.0 == key } else { b.1 == 0 && b.0 == key })?;
        // (in order: the oldest record is the first to make way)
        let b = self.became.remove(i);
        Some((b.2, b.3))
    }
    /// Everything a MIDI effect holds or waits to play, gone without sending anything (at Stop,
    /// where every instrument lets its notes go anyway): the one reset of this state, every
    /// field of notes held cleared here. Keeps the lists' memory.
    fn forget_notes(&mut self) {
        // (Chord's and Scale's record of held keys too: left after a Stop, an old record took
        // a later note-off, and the record filled up - #843)
        self.became.clear();
        self.pending.clear();
        self.held.clear();
        self.latched.clear();
        // (Latch's keys down too: a key's note-off lost at Stop left its pitch there, and Latch
        // never let go of a chord again - #702)
        self.down.clear();
        self.taken.clear();
        self.echo_copies.clear();
        self.sounding = None;
        self.next_step = None;
        self.step = 0;
    }
}

/// Very small numbers ("denormals") that a fading reverb or filter tail leaves behind are
/// treated as zero on this thread: the processor handles them many times slower than normal
/// numbers, which can make a quiet Set use a lot of CPU. Cheap; called at each render.
#[inline]
pub fn flush_denormals() {
    #[cfg(target_arch = "x86_64")]
    #[allow(deprecated)]
    // SAFETY: only sets (or, with the switch off, clears) the flush-to-zero and
    // denormals-are-zero bits of this thread's SSE control register; no memory is touched
    unsafe {
        use std::arch::x86_64::{_mm_getcsr, _mm_setcsr};
        if perf::FLUSH_DENORMALS.load(Relaxed) {
            _mm_setcsr(_mm_getcsr() | 0x8040);
        } else {
            _mm_setcsr(_mm_getcsr() & !0x8040);
        }
    }
}

/// The engine's speed switches (Settings > Audio > Performance; the benchmark turns them off
/// and on to measure them).
pub mod perf {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    /// Effects rest while silent (see `run_effect`).
    pub static REST: AtomicBool = AtomicBool::new(true);
    /// Tiny numbers are treated as zero on the audio threads.
    pub static FLUSH_DENORMALS: AtomicBool = AtomicBool::new(true);
    /// Threads that process tracks: 0 = as many as suit the computer, 1 = the audio thread
    /// alone.
    pub static THREADS: AtomicUsize = AtomicUsize::new(0);
    /// How often (in samples) the newer effects work out their slower maths; 1 = every sample.
    pub static CTRL_RATE: AtomicUsize = AtomicUsize::new(16);
    /// Blocks processed with tracks shared out (for the benchmark's report).
    pub static PARALLEL_BLOCKS: AtomicUsize = AtomicUsize::new(0);

    /// The threads in use: the setting, or for "automatic" one less than the computer's cores
    /// (leaving room for the screen), at most 8.
    pub fn threads() -> usize {
        // (work already spread over the cores - stems side by side - runs each engine alone)
        if crate::par::inside() {
            return 1;
        }
        match THREADS.load(Ordering::Relaxed) {
            0 => auto_threads(),
            n => n.clamp(1, 64),
        }
    }
    /// The computer's cores, looked up once, off the audio thread (`init`); 0 until then. The
    /// audio thread only reads it: asking the system every block cost file reads and memory on
    /// Linux, where the answer comes from the cgroup files (#822).
    static CORES: AtomicUsize = AtomicUsize::new(0);
    /// How often the system was asked (tests: never from `render`).
    #[cfg(test)]
    pub static LOOKUPS: AtomicUsize = AtomicUsize::new(0);

    /// Looks the computer's cores up once (on the screen's side: `main`, a new engine).
    pub fn init() {
        if CORES.load(Ordering::Relaxed) == 0 {
            #[cfg(test)]
            LOOKUPS.fetch_add(1, Ordering::Relaxed);
            let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
            CORES.store(n.max(1), Ordering::Relaxed);
        }
    }
    /// The computer's cores (for the screen, the benchmark and the checks: looked up if it
    /// wasn't yet - never call it on the audio thread).
    pub fn cores() -> usize {
        init();
        CORES.load(Ordering::Relaxed).max(1)
    }
    /// Automatic: one less than the computer's cores (the screen keeps one), at most 8 - the
    /// benchmark's thread table shows more stop helping (a track's chain runs on one thread, and
    /// a Set has only so many busy tracks at once); more can be picked by hand. A plain read on
    /// the audio thread; 2 before the cores are known.
    pub fn auto_threads() -> usize {
        match CORES.load(Ordering::Relaxed) {
            0 => 2,
            n => n.saturating_sub(1).clamp(1, 8),
        }
    }
    pub fn ctrl_rate() -> usize {
        CTRL_RATE.load(Ordering::Relaxed).clamp(1, 256)
    }
}

/// The tracks in waves for sharing out: a track goes in the wave after every track whose sound
/// it needs this block (its group's members, the track it takes audio from, its sidechain's
/// source), and never before a track that reads its sound from the block before; tracks that
/// pass notes on stay in a wave no earlier than their source (notes are passed before any
/// devices run). Within a wave the Set's order is kept.
pub fn track_waves(song: &Song, plan: &crate::model::RoutePlan, order: &[usize]) -> Vec<Vec<usize>> {
    let nt = song.tracks.len();
    let mut pos = vec![usize::MAX; nt];
    for (k, &ti) in order.iter().enumerate() {
        if ti < nt {
            pos[ti] = k;
        }
    }
    // sound dependencies (the source must be done first) and note dependencies (same wave is
    // enough)
    let mut sound: Vec<Vec<usize>> = vec![vec![]; nt];
    let mut notes: Vec<Vec<usize>> = vec![vec![]; nt];
    for (src, d) in plan.audio_to.iter().enumerate() {
        if let Some(d) = *d
            && d < nt {
                sound[d].push(src);
            }
    }
    for (c, src) in plan.audio_from.iter().enumerate() {
        if let Some(crate::model::AudioSrc::Track(s)) = *src
            && s < nt {
                sound[c].push(s);
            }
    }
    let uid_ix: HashMap<u64, usize> = song.tracks.iter().enumerate().map(|(i, t)| (t.uid, i)).collect();
    for (c, t) in song.tracks.iter().enumerate() {
        // (a sidechain source runs first, for a device in a rack chain as well - #573)
        for u in sidechains_deep(&t.devices) {
            if let Some(s) = uid_ix.get(&u) {
                sound[c].push(*s);
            }
        }
    }
    for (src, d) in plan.midi_to.iter().enumerate() {
        if let Some(d) = *d
            && d < nt {
                notes[d].push(src);
            }
    }
    for (c, src) in plan.midi_from.iter().enumerate() {
        if let Some(s) = *src
            && s < nt {
                notes[c].push(s);
            }
    }
    let mut level = vec![0usize; nt];
    for &ti in order {
        if ti >= nt {
            continue;
        }
        let mut l = 0;
        for &d in &sound[ti] {
            if pos[d] < pos[ti] {
                l = l.max(level[d] + 1);
            }
        }
        for &d in &notes[ti] {
            if pos[d] < pos[ti] {
                l = l.max(level[d]);
            }
        }
        // an earlier track that reads this one's sound from the block before: this one must
        // not be done before it (in the same wave its devices run first, its sound is kept after)
        for (c, dl) in sound.iter().enumerate() {
            if pos[c] < pos[ti] && dl.contains(&ti) {
                l = l.max(level[c]);
            }
        }
        level[ti] = l;
    }
    let top = order.iter().filter(|&&t| t < nt).map(|&t| level[t]).max().unwrap_or(0);
    (0..=top).map(|lv| order.iter().copied().filter(|&t| t < nt && level[t] == lv).collect::<Vec<usize>>()).filter(|w| !w.is_empty()).collect()
}

/// What a worker needs to run one track's devices for this block (pointers into the audio
/// thread's state, which waits until every job is done before touching any of it again).
struct DevCtx {
    song: *const Song,
    frame0: u64,
    sr: f32,
    n: usize,
    sc_bus: *const HashMap<u64, Vec<Vec<f32>>>,
}

#[derive(Clone, Copy)]
struct DevJob {
    tr: *mut TrackRt,
    t: *const Track,
    ctx: *const DevCtx,
    /// what its devices are told of the transport, and the session clock (`Back::transport`)
    place: (Transport, f64),
}
// SAFETY: each job points at a different track's state, and at shared state only read during
// the jobs; the audio thread sends the jobs and waits for all of them before it goes on
unsafe impl Send for DevJob {}

/// How many times a track's devices panicked while sound played (each time the track's block
/// is silenced and the audio goes on; the panic's message went to the log).
pub static DSP_PANICS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

thread_local! {
    /// The panics caught on this thread: a test reads its own, which tests running alongside
    /// can't add to (#551)
    static PANICS_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A device's panic caught: counted for the process and for this thread.
fn count_panic() {
    DSP_PANICS.fetch_add(1, Relaxed);
    let _ = PANICS_HERE.try_with(|c| c.set(c.get() + 1));
}

/// For a test: the address of the track state whose worker job panics before its devices run
/// (0: none). By address, so tests running alongside are never hit.
#[cfg(test)]
static PANIC_JOB_TR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The panics caught on this thread so far.
#[cfg(test)]
pub(crate) fn panics_here() -> usize {
    PANICS_HERE.with(|c| c.get())
}

impl DevJob {
    /// `run`, with a panic in a device's code caught: the track is silent for the block and
    /// the audio goes on (a panic on a worker would otherwise leave the audio thread waiting
    /// for good, holding the engine lock).
    fn run_guarded(self) {
        // (the track's controller list is taken out around the devices' run and put back after
        // it whether or not a device panicked: lost in a panic, the next block grew it again on
        // the audio thread - #574)
        // SAFETY: see `DevJob`
        let ctl = unsafe { std::mem::take(&mut (*self.tr).ctl) };
        // SAFETY: see `DevJob`
        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { self.run(&ctl) })).is_ok();
        // SAFETY: as `run` - this job's track is still this job's alone
        unsafe {
            (*self.tr).ctl = ctl;
        }
        if !ok {
            count_panic();
            // SAFETY: as `run` - this job's track is still this job's alone
            unsafe {
                (*self.tr).panics += 1;
                for c in (*self.tr).buf.iter_mut() {
                    c.fill(0.0);
                }
            }
        }
    }

    /// SAFETY: see `DevJob`: the pointers are alive and this track's state is used by this
    /// job alone until `Pool::run` returns.
    unsafe fn run(self, ctl: &[Ctl]) {
        // (a test makes this job panic outside the devices' own guard: the backstop that
        // `run_guarded` is for - #574)
        #[cfg(test)]
        if PANIC_JOB_TR.load(Relaxed) == self.tr as usize {
            panic!("a test's panic outside the devices' guard");
        }
        unsafe {
            let tr = &mut *self.tr;
            let c = &*self.ctx;
            run_devices(tr, &*self.t, ctl, &self.place.0, &*c.song, c.frame0, c.sr, c.n, self.place.0.playing, self.place.1, &*c.sc_bus, None);
        }
    }
}

/// Worker threads that run tracks' devices alongside the audio thread.
pub struct Pool {
    senders: Vec<std::sync::mpsc::SyncSender<DevJob>>,
    done: std::sync::mpsc::Receiver<()>,
}

impl Pool {
    fn new(workers: usize) -> Self {
        let (done_tx, done) = std::sync::mpsc::sync_channel::<()>(4096);
        let senders = (0..workers)
            .map(|k| {
                let (tx, rx) = std::sync::mpsc::sync_channel::<DevJob>(1024);
                let done_tx = done_tx.clone();
                let _ = std::thread::Builder::new().name(format!("ablecraft-dsp-{k}")).spawn(move || {
                    while let Some(job) = spin_recv(&rx, WORKER_SPIN) {
                        flush_denormals();
                        // (always answered, even when a device's code panics: else the audio
                        // thread would wait for this job for good)
                        job.run_guarded();
                        let _ = done_tx.send(());
                    }
                });
                tx
            })
            .collect();
        Self { senders, done }
    }

    fn workers(&self) -> usize {
        self.senders.len()
    }

    /// Runs every job - spread over the workers, the calling thread taking its share - and
    /// returns when all are done.
    fn run(&self, jobs: &[DevJob]) {
        // The first time a thread waits on a channel, the channel sets up that thread's wait
        // record (two allocations, kept for the thread's life). Done here on the thread's first
        // run (a short wait, once), not on whichever later block first waits past DONE_SPIN (a
        // slow machine: the Linux CI runner).
        thread_local! {
            static WAITED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        if !WAITED.with(|w| w.replace(true)) {
            let _ = self.done.recv_timeout(std::time::Duration::from_micros(200));
        }
        let w = self.senders.len();
        let mut sent = 0;
        // (the jobs a full queue sent back, kept here without asking for memory; past the room,
        // one is run at once)
        let mut back = [0usize; 64];
        let mut nb = 0;
        for (k, job) in jobs.iter().enumerate() {
            // (job 0, then every (w+1)th, stays here)
            let slot = k % (w + 1);
            if slot == 0 {
                continue;
            }
            if self.senders[slot - 1].try_send(*job).is_ok() {
                sent += 1;
            } else if nb < back.len() {
                back[nb] = k;
                nb += 1;
            } else {
                job.run_guarded();
            }
        }
        for job in jobs.iter().step_by(w + 1) {
            job.run_guarded();
        }
        for &k in &back[..nb] {
            jobs[k].run_guarded();
        }
        for _ in 0..sent {
            let _ = spin_recv(&self.done, DONE_SPIN);
        }
    }
}

/// How long a worker keeps checking for the next job before it sleeps, and how long the audio
/// thread checks for its workers before it sleeps. Waking a sleeping thread costs tens to
/// hundreds of microseconds on Linux (more in a virtual machine such as WSL): with the workers
/// asleep between blocks, 8 threads rendered slower than one there (`ablecraft --bench`:
/// 179 ms per second of audio against 116), while Windows gained 3x. A worker that is still
/// awake when the next block comes takes it at once.
const WORKER_SPIN: std::time::Duration = std::time::Duration::from_micros(250);
const DONE_SPIN: std::time::Duration = std::time::Duration::from_millis(2);

/// The next message: checked for `spin` (with the processor's spin hint), then waited for.
/// `None` once the sender is gone.
fn spin_recv<T>(rx: &std::sync::mpsc::Receiver<T>, spin: std::time::Duration) -> Option<T> {
    use std::sync::mpsc::TryRecvError;
    let t0 = std::time::Instant::now();
    let mut k = 0u32;
    loop {
        match rx.try_recv() {
            Ok(v) => return Some(v),
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty) => {
                k += 1;
                // (the clock is read every 64 tries: reading it costs more than a try)
                if k.is_multiple_of(64) && t0.elapsed() >= spin {
                    return rx.recv().ok();
                }
                std::hint::spin_loop();
            }
        }
    }
}

pub const SCOPE_LEN: usize = 4096;

/// What a device view reads from the engine.
#[derive(Default, Clone)]
pub struct Probe {
    pub scope: Vec<f32>,
    pub gr: f32,
    pub peak: f32,
    /// its output's left and right peaks
    pub peak_lr: [f32; 2],
    /// a modulator's output now (-1..1, depth included)
    pub modv: f32,
    /// MIDI Monitor: its latest events (pitch, velocity, on) and the notes held now
    pub notes: Vec<(u8, u8, bool)>,
    pub held: Vec<u8>,
    /// a rack: the chain that last took a new note, and how many times one did
    pub chain: Option<usize>,
    pub chain_hits: u32,
    /// a granular instrument: where its grains play now (position 0..1, level), flattened
    pub points: Vec<f32>,
}

/// A track's playing state as the interface reads it: the playing clip, the waiting launch,
/// the arrangement taken over, the clip kept ready.
pub type CellState = (Option<PlayState>, Option<(Pending, f64)>, bool, Option<usize>);

/// The External Audio Effect's outputs and the sound card's input, for the pass that may use
/// them (the audio thread's own).
type Ext<'a> = Option<(&'a mut Vec<Vec<f32>>, &'a Vec<Vec<f32>>)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayState {
    pub slot: usize,
    pub origin: f64,
    pub started_at: f64,
    /// The playing clip's id (`Clip::id`; 0: not known): followed to its row when the Set's
    /// rows change (scenes inserted or deleted, an undo step, a clip dragged)
    pub clip: u64,
}

/// When a launch or a stop comes (session clock), and the launch quantization it goes by - none for
/// one that doesn't wait for the bars (`TrackRt::queued_quant`).
type Step = (f64, Option<f64>);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pending {
    Launch(usize),
    Stop,
}

/// The notes a track's list has room for in a block, before it asks for memory (eighty keys held through
/// an arpeggiator's Chord over eight octaves end and begin 640 at once).
const EVENTS_ROOM: usize = 2048;
/// The most live notes a track holds at once.
const LIVE_HELD: usize = 256;

#[derive(Clone, Copy)]
struct Ev {
    offset: usize,
    on: bool,
    pitch: u8,
    vel: u8,
    /// The note's identity (0: none): the same on its note-on, note-off and expression, from
    /// MIDI input or the clip note to the instrument; MIDI effects keep it on a note they move
    /// (a transposed note keeps its expression). Live notes count up from 1, clip notes are
    /// `CLIP_NOTE_ID` plus their place in the clip.
    id: u32,
}

/// A controller message for the instruments, and where it goes among the block's notes: before
/// every note from that offset on (a keyboard's come where they came among its notes).
type Ctl = (usize, [u8; 3]);
/// A sounding note's own expression: its pitch and id, then bend (semitones), slide and pressure.
type NoteExpr = (u8, u32, f32, f32, f32);

/// Where the `k`-th live event of a block goes: its place, a sample apart (within the block).
fn live_offset(k: usize, n: usize) -> usize {
    k.min(n.saturating_sub(1))
}

/// The block's notes and controller messages to an instrument, in their order: each message
/// before the notes from its offset on (`deliver_notes` for the notes between).
fn deliver(plugin: &mut dyn Plugin, sounding: &mut Vec<(u8, u32)>, evs: &[Ev], ctl: &[Ctl], live_held: &[(u8, u32)], n: usize) {
    let mut from = 0;
    for &(at, m) in ctl {
        let to = from + evs[from..].iter().take_while(|e| e.offset < at).count();
        deliver_notes(plugin, sounding, &evs[from..to], live_held, n);
        from = to;
        plugin.midi(at.min(n.saturating_sub(1)), m);
    }
    deliver_notes(plugin, sounding, &evs[from..], live_held, n);
}

/// Note events to an instrument with each note's id (`Plugin::note_on_id` / `note_off_id`).
/// An instrument that knows notes only by pitch (`note_ids` false) would let both of two
/// same-pitch live notes go at the first release: its note-off is held back while another live
/// note of that pitch (`live_held`, the track's live notes still down) sounds, and the last
/// release lets it go.
fn deliver_notes(plugin: &mut dyn Plugin, sounding: &mut Vec<(u8, u32)>, evs: &[Ev], live_held: &[(u8, u32)], n: usize) {
    let by_id = plugin.note_ids();
    for e in evs {
        let at = e.offset.min(n.saturating_sub(1));
        if e.on {
            // (a note-off lost upstream can't make this grow: the oldest go, ended here - their
            // note-offs find no record)
            if sounding.len() >= 256 {
                let (pitch, id) = sounding.remove(0);
                plugin.note_off_id(at, pitch, id);
            }
            plugin.note_on_id(at, e.pitch, e.vel.max(1), e.id);
            sounding.push((e.pitch, e.id));
            continue;
        }
        // this note: by its id, else one of its pitch without an id (a note-off without one: the
        // oldest of its pitch); found by its id, it ends at the pitch it started at (a Pitch effect
        // changed meanwhile would send the note-off to another key, and the note would hang)
        let k = sounding.iter().position(|s| e.id != 0 && s.1 == e.id).or_else(|| sounding.iter().position(|s| s.0 == e.pitch && (e.id == 0 || s.1 == 0)));
        // (a note that never came here - a rack's other chain has it, Velocity's Gate left it out -
        // ends nothing: it took another held note of its pitch with it - #1510)
        if k.is_none() && e.id != 0 {
            continue;
        }
        let pitch = k.map_or(e.pitch, |k| sounding.remove(k).0);
        // held back only while another note that reached the instrument at this pitch (behind
        // a transpose too: the pitch as delivered) comes from a live key still down - not for a
        // clip's note, nor for one whose note-off went missing upstream
        let other_down = sounding.iter().any(|s| s.0 == pitch && s.1 != e.id && live_held.iter().any(|h| h.1 == s.1 && s.1 != 0));
        if by_id || !other_down {
            plugin.note_off_id(at, pitch, e.id);
        }
    }
}
/// Clip notes' ids start here (live notes count up from 1 below it).
const CLIP_NOTE_ID: u32 = 0x8000_0000;

/// A 32-bit mix of `x` (splitmix): ids made from other ids spread out, so two rarely meet.
fn mix32(x: u64) -> u32 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)) as u32
}

/// The id of note `index` of the clip with run-time id `clip` (`Clip::id`): from its source, so
/// a note of another clip - the one a legato launch replaced, one routed in from another track
/// - never has it; the same each time round the loop (one note sounds at a time per clip note).
fn clip_note_id(clip: u64, index: usize) -> u32 {
    CLIP_NOTE_ID | (mix32(clip.wrapping_mul(0x1_0000_0001) ^ index as u64) & 0x7FFF_FFFF)
}

/// The id of copy `k` of note `id` (an echo): a note of its own, with the same id on its
/// note-on and note-off. (0 stays 0: a note without an id makes copies without one.)
fn derived_id(id: u32, k: u32) -> u32 {
    if id == 0 {
        return 0;
    }
    (mix32(((id as u64) << 32) | k as u64) | 1) & !CLIP_NOTE_ID | (id & CLIP_NOTE_ID)
}

/// The id of a note a MIDI effect makes itself at frame `at` (an Arpeggiator's step, a repeat, a
/// bounce), on its note-on and note-off: known to the instrument whatever comes between them. They
/// had none, and one moved by a Pitch put in after them never ended (#1502).
fn made_id(at: u64, pitch: u8) -> u32 {
    (mix32((at << 7) ^ pitch as u64) | 1) & !CLIP_NOTE_ID
}

/// How many notes a MIDI effect remembers taking in (`MidiFxState::taken`).
const TAKEN_ROOM: usize = 256;

/// The MIDI effects that keep the played notes to themselves and play their own.
const KEEPS_NOTES: [&str; 4] = ["midi_arp", "midi_repeat", "midi_latch", "midi_length"];

/// One track's meters and playing state, for the screen to read without the engine's lock:
/// the engine writes them after each block (see `Rt::publish`).
#[derive(Default)]
pub struct TrackCell {
    /// the loudest sample (left, right) since the screen last looked (bits of a positive f32:
    /// they order like the numbers, so `fetch_max` keeps the loudest)
    peak: [AtomicU32; 2],
    /// the loudest block's RMS level (left, right) since the screen last looked: with the peak,
    /// the two levels a track's meter shows (bits of a positive f32, as `peak`)
    rms: [AtomicU32; 2],
    /// the playing session clip: its slot + 1 (0 = none), its origin and when it started
    slot: AtomicU64,
    origin: AtomicU64,
    started: AtomicU64,
    /// the waiting launch: 0 none, 1 stop, 2 + slot launch; and the beat it happens on
    queued: AtomicU64,
    queued_at: AtomicU64,
    arr_off: AtomicBool,
    /// the clip kept ready while stopped: slot + 1 (0 = none)
    resume: AtomicU64,
}

impl TrackCell {
    fn publish(&self, tr: &TrackRt) {
        for c in 0..2 {
            self.peak[c].fetch_max(tr.peak[c].max(0.0).to_bits(), Relaxed);
            if tr.sq_n > 0 {
                let rms = (tr.sq[c] / tr.sq_n as f32).max(0.0).sqrt();
                self.rms[c].fetch_max(rms.to_bits(), Relaxed);
            }
        }
        match tr.playing {
            Some(ps) => {
                self.origin.store(ps.origin.to_bits(), Relaxed);
                self.started.store(ps.started_at.to_bits(), Relaxed);
                self.slot.store(ps.slot as u64 + 1, Relaxed);
            }
            None => self.slot.store(0, Relaxed),
        }
        match tr.queued {
            Some((p, at)) => {
                self.queued_at.store(at.to_bits(), Relaxed);
                self.queued.store(
                    match p {
                        Pending::Stop => 1,
                        Pending::Launch(s) => s as u64 + 2,
                    },
                    Relaxed,
                );
            }
            None => self.queued.store(0, Relaxed),
        }
        self.arr_off.store(tr.arr_off, Relaxed);
        self.resume.store(tr.resume.map(|s| s as u64 + 1).unwrap_or(0), Relaxed);
    }

    /// The loudest block's RMS level since the last call (left, right), and starts again.
    pub fn take_rms(&self) -> [f32; 2] {
        [f32::from_bits(self.rms[0].swap(0, Relaxed)), f32::from_bits(self.rms[1].swap(0, Relaxed))]
    }

    /// The loudest sample since the last call (left, right), and starts again.
    pub fn take_peak(&self) -> [f32; 2] {
        [f32::from_bits(self.peak[0].swap(0, Relaxed)), f32::from_bits(self.peak[1].swap(0, Relaxed))]
    }

    /// (the playing clip, the waiting launch, the arrangement taken over, the clip kept ready)
    pub fn state(&self) -> CellState {
        let slot = self.slot.load(Relaxed);
        let playing = (slot > 0).then(|| PlayState {
            slot: slot as usize - 1,
            origin: f64::from_bits(self.origin.load(Relaxed)),
            started_at: f64::from_bits(self.started.load(Relaxed)),
            clip: 0,
        });
        let queued = match self.queued.load(Relaxed) {
            0 => None,
            1 => Some((Pending::Stop, f64::from_bits(self.queued_at.load(Relaxed)))),
            q => Some((Pending::Launch(q as usize - 2), f64::from_bits(self.queued_at.load(Relaxed)))),
        };
        let resume = match self.resume.load(Relaxed) {
            0 => None,
            r => Some(r as usize - 1),
        };
        (playing, queued, self.arr_off.load(Relaxed), resume)
    }
}

/// What the screen reads from the engine every frame, without its lock: the engine writes it
/// after each block (`Rt::publish`); the tracks' own values are in their `TrackCell`s.
#[derive(Default)]
pub struct Readout {
    /// how many worker threads the live engine wants and hasn't got (0: none wanted); the
    /// screen makes them and hands them over (`Engine::keep_pool`) - they were started inside the
    /// audio callback (#19)
    pool_want: std::sync::atomic::AtomicUsize,
    /// the live engine wants a routing plan for a new thread count; the screen works it out
    /// (`Engine::keep_pool`) - it was worked out, Delay Compensation with it, in the audio
    /// callback (#735)
    plan_want: AtomicBool,
    /// the delay-line room (samples) the live engine needs and hasn't got: a latency rose
    /// between syncs; the screen reserves it (`Engine::keep_lag_room`) and the new waits start
    /// then, so the audio thread never grows a line (#586)
    lag_want: std::sync::atomic::AtomicUsize,
    /// the live engine's Delay Compensation key changed between syncs (a plug-in's latency, the
    /// round trip): the screen works the new waits out (`Engine::keep_lag_room`), and lets go
    /// of the waits replaced - the audio thread neither works them out nor frees them (#706)
    pdc_want: AtomicBool,
    pdc_retired: AtomicBool,
    /// what the running hosted plug-ins ask for, by device id: listed by each sync, answered by
    /// the screen (`Engine::keep_hosted`); the audio thread never looks (#1736)
    asks: Mutex<restart::AsksList>,
    /// how many times it was written (the screen notices when the sound card stopped asking)
    renders: AtomicU64,
    /// changes whenever the engine's tracks come or go (the screen fetches the cells again)
    tracks_gen: AtomicU64,
    playing: AtomicBool,
    beat: AtomicU64,
    clock: AtomicU64,
    heard: [AtomicU64; 2],
    tempo: AtomicU64,
    load: AtomicU32,
    sr: AtomicU32,
    pdc_total: AtomicUsize,
    /// the measured recording latency (samples), and the browser preview playing: its sound's
    /// address (0: none) and where in it (frames) - for the screen, without the lock
    rec_latency: AtomicU32,
    preview_id: AtomicUsize,
    preview_pos: AtomicU64,
    notes_sent: AtomicU64,
    any_override: AtomicBool,
    /// a tempo the Tempo Follower moved to, waiting for the screen
    followed: AtomicU64,
    has_followed: AtomicBool,
    /// the Set hand-over the engine was playing when the follower moved the tempo
    followed_syncs: AtomicU64,
    master: [AtomicU32; 2],
    /// when it was written (`now_ns`) and how fast the session clock moves then (beats a
    /// second, 0 when stopped): Network Sync works out where the beat is now from them
    stamp_ns: AtomicU64,
    bps: AtomicU64,
    /// Network Sync's inputs: how much faster to play to stay in step (a fraction, 0 = none),
    /// and the session's place in the bar (beats) at a moment, its speed and the bar length -
    /// a transport starting while others play starts in step with them
    /// Tempo Nudge: -1 (down), 0 or 1 (up) while a nudge button is held (#758)
    nudge_dir: std::sync::atomic::AtomicI32,
    rate_trim: AtomicU64,
    net_on: AtomicBool,
    /// (tests: the time the session's phase is read at, in `now_ns`; 0 reads the clock - a test
    /// paused by a busy machine moved the session on under it - #85)
    #[cfg(test)]
    pub test_now: AtomicU64,
    net_phase: AtomicU64,
    net_t: AtomicU64,
    net_bps: AtomicU64,
    net_q: AtomicU64,
}

/// Nanoseconds since AbleCraft started (one clock for the engine and Network Sync).
pub fn now_ns() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64
}

impl Readout {
    /// The session clock now (beats) and its speed (beats a second), worked out from the last
    /// block's; None while stopped.
    pub fn local_clock(&self) -> Option<(f64, f64)> {
        use std::sync::atomic::Ordering::Acquire;
        let _ = self.renders.load(Acquire);
        if !self.playing.load(Relaxed) {
            return None;
        }
        let bps = f64::from_bits(self.bps.load(Relaxed));
        let at = self.stamp_ns.load(Relaxed);
        let dt = now_ns().saturating_sub(at) as f64 * 1e-9;
        Some((f64::from_bits(self.clock.load(Relaxed)) + dt.min(0.5) * bps, bps))
    }

    /// Tempo Nudge's factor while a nudge button is held (1.0 = none): set without the lock
    /// (`Engine::set_nudge`), the control bar waited on it every frame a button was held (#758).
    pub(crate) fn nudge(&self) -> f64 {
        1.0 + 0.04 * self.nudge_dir.load(Relaxed) as f64
    }

    /// Network Sync: play this much faster (a fraction; below zero slower).
    pub fn set_trim(&self, t: f64) {
        // (a value that isn't a number would stop the playhead for good: none)
        let t = if t.is_finite() { t } else { 0.0 };
        self.rate_trim.store(t.to_bits(), Relaxed);
    }

    pub(crate) fn trim(&self) -> f64 {
        f64::from_bits(self.rate_trim.load(Relaxed))
    }

    /// Network Sync: the other copies' place in the bar (phase at `t` in `now_ns`, beats a
    /// second, bar length), or None when none of them plays.
    pub fn set_session(&self, s: Option<(f64, u64, f64, f64)>) {
        use std::sync::atomic::Ordering::Release;
        match s {
            Some((p, t, bps, q)) => {
                self.net_phase.store(p.to_bits(), Relaxed);
                self.net_t.store(t, Relaxed);
                self.net_bps.store(bps.to_bits(), Relaxed);
                self.net_q.store(q.to_bits(), Relaxed);
                self.net_on.store(true, Release);
            }
            None => self.net_on.store(false, Release),
        }
    }

    /// The other copies' place in the bar now, and the bar length.
    fn session_phase(&self) -> Option<(f64, f64)> {
        use std::sync::atomic::Ordering::Acquire;
        if !self.net_on.load(Acquire) {
            return None;
        }
        let q = f64::from_bits(self.net_q.load(Relaxed));
        #[cfg(test)]
        let now = match self.test_now.load(Relaxed) {
            0 => now_ns(),
            t => t,
        };
        #[cfg(not(test))]
        let now = now_ns();
        let dt = now.saturating_sub(self.net_t.load(Relaxed)) as f64 * 1e-9;
        let p = f64::from_bits(self.net_phase.load(Relaxed)) + dt * f64::from_bits(self.net_bps.load(Relaxed));
        (q > 0.0 && p.is_finite()).then(|| (p.rem_euclid(q), q))
    }
}

/// One frame's look at the engine (see `Engine::glance`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Glance {
    pub renders: u64,
    pub playing: bool,
    pub beat: f64,
    pub clock: f64,
    /// the place that is heard (`Rt::heard`): the beat and the session clock there
    pub heard: (f64, f64),
    pub tempo: f64,
    pub load: f32,
    pub sr: f32,
    pub pdc_total: usize,
    /// the measured recording latency (samples)
    pub rec_latency: f32,
    /// the browser preview playing: its sound's address (0: none) and where in it (frames)
    pub preview: (usize, f64),
    pub notes_sent: u64,
    pub any_override: bool,
    pub followed: Option<f64>,
    /// The Set hand-over (`Engine::syncs`) the engine was playing when the follower moved it: a
    /// later hand-over brought the old tempo back.
    pub followed_syncs: u64,
    /// Main's loudest sample since the last glance
    pub master: [f32; 2],
}

pub struct TrackRt {
    /// what the screen reads of this track without the lock
    pub cell: Arc<TrackCell>,
    /// Blocks this track's devices panicked in, caught (counted here as well as in the
    /// process-wide `DSP_PANICS`, so a test can read its own engine's)
    pub(crate) panics: usize,
    /// This block's controller messages for the instrument, kept for the shared-out device pass
    ctl: Vec<Ctl>,
    /// CC Control's messages this block (a list kept from block to block - #645)
    cc_msgs: Vec<[u8; 3]>,
    devs: Vec<DevRt>,
    pub playing: Option<PlayState>,
    /// what it played lately, for the sound that is held back
    played: Played,
    pub queued: Option<(Pending, f64)>,
    pub repeat_held: bool,
    /// A session clip took over this track: the arrangement stays silent until "back to arrangement".
    pub arr_off: bool,
    /// The session clip this track was playing when the transport was stopped: it starts again
    /// from its beginning when the transport starts (the original keeps it ready the same way).
    pub resume: Option<usize>,
    /// The clip notes sounding: (pitch, beats left from the block's start, note id). In beats, so
    /// a tempo that changes meanwhile moves the note's end with it (#1062).
    held: Vec<(u8, f64, u32)>,
    /// The live notes held now: (pitch, note id).
    live_held: Vec<(u8, u32)>,
    /// The notes another track passed on that are down: (pitch, note id, that track).
    routed: Vec<(u8, u32, u64)>,
    /// how long its notes to an external port wait (`Out::to`)
    out_wait: usize,
    /// `cut_notes` let go of this track's notes: the tracks it passes notes to end theirs too.
    cut: bool,
    /// Handed back to the arrangement while playing: the notes under the playhead start now.
    chase: bool,
    /// The launch quantization (beats) the waiting launch or stop goes by, to place it again when
    /// the playhead is moved (`Rt::locate`); None: it doesn't wait for the bars
    queued_quant: Option<f64>,
    /// The note-offs of a MIDI effect that left the end of the chain (as `DevRt::owed`)
    owed: Vec<Ev>,
    /// How far into their sound the audio clips playing here are
    aud: Vec<AudPos>,
    /// Per-note expression this block (pitch, bend, slide, pressure): the clip's notes' and a
    /// live MPE controller's (kept per held note), for instruments that take it
    note_expr: Vec<NoteExpr>,
    /// (by note id: its bend, slide and pressure, and its pitch)
    live_expr: HashMap<u32, ([f32; 3], u8)>,
    pub peak: [f32; 2],
    /// the block's sum of squares (left, right) and how many samples it holds: its RMS level
    pub sq: [f32; 2],
    pub sq_n: u32,
    buf: Vec<Vec<f32>>,
    events: Vec<Ev>,
    /// the track's volume (dB) and pan as a modulator moves them this block
    mod_vol: Option<f32>,
    mod_pan: Option<f32>,
    /// The device controls modulated this block, normalized
    mods: Vec<Moved>,
    /// `mods` of the block before
    mods_before: Vec<Moved>,
    /// notes this track has sent to an external MIDI port that are still sounding there
    /// (port, channel, pitch, and how long they waited: `Out::to`)
    ext_on: Vec<(usize, u8, u8, usize)>,
    /// the outside synths whose sustain pedal it has down (port, channel, wait)
    ext_pedal: Vec<(usize, u8, usize)>,
    /// the bend, slide and pressure of a note's expression as last sent outside
    expr_sent: [[u8; 3]; 3],
    /// the outside synths that were told of the expression being played (port, channel, wait)
    expr_at: [Option<(usize, u8, usize)>; 2],
    /// a note's expression (MPE tab) is being played: the bend range is widened and the
    /// controls are let go again when it ends
    expr_on: bool,
    /// Track Delay's line (one ring per channel, as long as the delay) and where it is.
    dline: Vec<Vec<f32>>,
    dpos: usize,
    /// Delay Compensation's lines: the track's own sound before its devices, the sound it
    /// takes from another track, and its sends (pre-fader left, right, post-fader left, right)
    pline: Vec<Vec<f32>>,
    ppos: usize,
    tline: Vec<Vec<f32>>,
    tpos: usize,
    sline: Vec<[f32; 4]>,
    /// The cue output's wait, with the sends' (a track in a group is cued before the group's
    /// devices - #1071)
    cueline: Vec<Vec<f32>>,
    cuepos: usize,
    spos: usize,
    /// the Surround Panner's LFE low-pass (two one-pole stages)
    lfe_lp: [f32; 2],
    /// The tuning its devices play in (cents per note): the track's own (Track Tuning), else the
    /// Set's - this engine's, not one for the whole program, where an export or another Set's
    /// render put its own in force under the one playing (#1302)
    tuning: Option<Arc<[f32; 128]>>,
}

impl TrackRt {
    /// What waits on the track from now on, and until when.
    fn queue(&mut self, what: Option<Pending>, (at, quant): Step) {
        self.queued = what.map(|p| (p, at));
        self.queued_quant = quant;
    }

    /// The track's notes cut off now - its session clip stopped, deleted or handed back to the
    /// arrangement: what it holds is forgotten, its instruments let go, and every note it sent to
    /// an external synth (`out`) gets its note-off at once (#844: only the instruments were told,
    /// and a synth on a MIDI port, playing on, held its notes for good).
    fn cut_notes(&mut self, out: &mut Out) {
        self.held.clear();
        self.cut = true;
        for d in &mut self.devs {
            d.notes_off();
        }
        out.let_go(&mut self.ext_on);
    }
}

impl TrackRt {
    /// The track plays the arrangement again (`playing`: the transport runs): its session clip
    /// stops, and the arrangement's notes under the playhead start. One that plays the arrangement
    /// already plays on: its notes were cut and stayed silent until their next start (#1214).
    fn hand_back(&mut self, playing: bool, out: &mut Out) {
        // (nor its clip kept ready from the last Stop: Play started it again - #1056)
        self.resume = None;
        self.queued = None;
        self.repeat_held = false;
        if !std::mem::take(&mut self.arr_off) && self.playing.is_none() {
            return;
        }
        self.playing = None;
        self.cut_notes(out);
        self.chase = playing;
    }
}

/// A Set's routing for the engine, worked out once per Set (see `Rt::block_plan`).
struct BlockPlan {
    /// a number of its own (Delay Compensation notices a new plan by it)
    id: usize,
    threads: usize,
    tracks: usize,
    plan: crate::model::RoutePlan,
    plain: bool,
    order: Vec<usize>,
    waves: Vec<Vec<usize>>,
    sc_wanted: std::collections::HashSet<u64>,
}
impl BlockPlan {
    fn new(song: &Song, threads: usize) -> Self {
        let plan = crate::model::routing_plan(song);
        let plain = plan.is_plain();
        let order: Vec<usize> = if plain { (0..song.tracks.len()).collect() } else { plan.order.clone() };
        let waves = if threads > 1 { track_waves(song, &plan, &order) } else { vec![order.clone()] };
        // (inside racks too: an effect in a rack chain keyed by another track - #573)
        let sc_wanted = sidechain_keys(song).collect();
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
        let id = NEXT.fetch_add(1, Relaxed);
        Self { id, threads, tracks: song.tracks.len(), plan, plain, order, waves, sc_wanted }
    }

    /// The same routing as `o` (every field but the id): the plan in use can be kept.
    fn same_routing(&self, o: &Self) -> bool {
        self.threads == o.threads && self.tracks == o.tracks && self.plain == o.plain && self.order == o.order && self.waves == o.waves && self.sc_wanted == o.sc_wanted && self.plan == o.plan
    }
}

/// Room for a track's controller messages in one block, and how many of the live ones a block takes at
/// the most - beside CC Control's and the expression's: a flood of them (a slow frame while a wheel
/// moves) made the list grow on the audio thread (#1681).
const CTL_ROOM: usize = 512;
const LIVE_MIDI_MOST: usize = 384;

/// The longest Track Delay either way (ms).
pub const MAX_TRACK_DELAY_MS: f32 = 500.0;

/// Track `t`'s Track Delay in samples: how much later it plays, and how much sooner (one of them
/// 0). What plays sooner is lined up by Delay Compensation's waits, which count it as if the track
/// held its sound up that long (`pdc_compute`): everything that meets its sound waits for it once,
/// on whatever way it comes - a return, a group, Audio To (#1505) - and so do the click (#1506)
/// and the start of an export (#1507). The wait was added to every track and return, so what
/// passed through two of them waited twice.
pub(crate) fn delay_samples(t: &Track, sr: f32) -> (usize, usize) {
    let of = |ms: f32| (ms.clamp(0.0, MAX_TRACK_DELAY_MS) * sr / 1000.0).round() as usize;
    (of(t.delay_ms), of(-t.delay_ms))
}

/// Moves the first `n` frames of `buf` (its first two channels) `samples` later through the
/// ring `line`. A change of length starts the line afresh (a short gap, as when Track Delay is
/// moved in the original); 0 lets the line go.
fn lag_block(line: &mut Vec<Vec<f32>>, pos: &mut usize, samples: usize, buf: &mut [Vec<f32>], n: usize) {
    if samples == 0 {
        // (the line keeps its room for when a wait comes back: emptied, not let go)
        if line.first().is_some_and(|l| !l.is_empty()) {
            for l in line.iter_mut() {
                l.clear();
            }
            *pos = 0;
        }
        return;
    }
    let ch = buf.len().min(2);
    if line.len() != ch {
        line.resize_with(ch, Vec::new);
    }
    // a new length: the line starts silent again, within the room it has (kept from before or
    // reserved when the Set synced) - asking for memory only when it must grow (#572)
    // (every channel checked: a line gaining a channel had its first at the right length and
    // the new one empty, which panicked - #581)
    if line.iter().any(|l| l.len() != samples) {
        for l in line.iter_mut() {
            l.clear();
            l.resize(samples, 0.0);
        }
        *pos = 0;
    }
    let mut p = *pos;
    for i in 0..n {
        for c in 0..ch {
            std::mem::swap(&mut line[c][p], &mut buf[c][i]);
        }
        p += 1;
        if p == samples {
            p = 0;
        }
    }
    *pos = p;
}

/// Room in a wait's line for `room` samples, made off the audio thread.
fn reserve_line(line: &mut Vec<Vec<f32>>, room: usize) {
    line.resize_with(2, Vec::new);
    for l in line.iter_mut() {
        l.reserve(room.saturating_sub(l.len()));
    }
}

/// A wait's line and the place in it (`lag_block`).
type Lag = (Vec<Vec<f32>>, usize);

/// Moves the track's sound `samples` later (Track Delay and Delay Compensation's wait).
fn track_delay(tr: &mut TrackRt, samples: usize, n: usize) {
    lag_block(&mut tr.dline, &mut tr.dpos, samples, &mut tr.buf, n);
}

/// The samples a device holds the sound back (0 when switched off): what it reports itself
/// (look-ahead, spectral effects, hosted plug-ins); a rack, its slowest chain (the others are
/// made to wait inside it); the External Audio Effect, the trip out of the sound card and
/// back (measured) plus its Hardware Latency setting.
fn dev_latency(d: &DevRt, sr: f32, round_trip: usize) -> usize {
    // (one switched off by a failure passes its sound straight through, like one that is off)
    if !d.on || d.faulted {
        return 0;
    }
    if d.kind == "rack" {
        return d.chains.iter().map(|c| chain_inner_latency(&c.devs, sr)).max().unwrap_or(0);
    }
    if d.kind == "drum_kit" && !d.kit_sep.is_empty() {
        let (pads, rets) = kit_latency(d, sr);
        return pads + rets;
    }
    if d.kind == "ext_fx" || d.kind == "ext_inst" {
        let hw = d.plugin.param("latency").unwrap_or(0.0).max(0.0);
        return round_trip + (hw * 0.001 * sr).round() as usize;
    }
    d.plugin.latency()
}

/// A drum kit's hold-ups: its slowest pad's own effects, and its slowest return.
fn kit_latency(d: &DevRt, sr: f32) -> (usize, usize) {
    let fx = |ci: Option<usize>| ci.and_then(|c| d.chains.get(c)).map_or(0, |c| chain_effects_latency(&c.devs, sr));
    let pads = d.kit_sep.iter().map(|(_, ci, _)| fx(*ci)).max().unwrap_or(0);
    let rets = d.returns.iter().map(|c| chain_effects_latency(&c.devs, sr)).max().unwrap_or(0);
    (pads, rets)
}

/// The hold-up of a kit chain's effects (its instruments are not played there).
fn chain_effects_latency(devs: &[DevRt], sr: f32) -> usize {
    devs.iter().filter(|d| !d.instrument).map(|d| inner_latency(d, sr)).sum()
}

/// A device's hold-up inside a rack or kit chain: an External Audio Effect or External
/// Instrument there reaches no hardware (only a track's own devices do), so it holds nothing up
/// - counting its round trip made every other track wait for nothing (#596).
fn inner_latency(d: &DevRt, sr: f32) -> usize {
    if d.kind == "ext_fx" || d.kind == "ext_inst" { 0 } else { dev_latency(d, sr, 0) }
}

/// A rack or kit chain's hold-up: its devices' one after another (see `inner_latency`).
fn chain_inner_latency(devs: &[DevRt], sr: f32) -> usize {
    devs.iter().map(|d| inner_latency(d, sr)).sum()
}

/// A chain's hold-up: its devices' one after another.
fn chain_devs_latency(devs: &[DevRt], sr: f32, round_trip: usize) -> usize {
    devs.iter().map(|d| dev_latency(d, sr, round_trip)).sum()
}

/// Delay Compensation for the current Set: how long each part of the mix waits so that every
/// sound reaches the speakers at the same moment, whatever devices it went through. Worked out
/// again only when the routing or a device's hold-up changes.
#[derive(Default, Debug, PartialEq)]
pub(crate) struct Pdc {
    /// what it was worked out from: the routing's number, then each track's, each return's
    /// and Main's hold-up, then how much sooner each track and each return plays (samples)
    key: Vec<usize>,
    /// each track, after its devices (everything it sends on waits)
    pub wait: Vec<usize>,
    /// each track, its own sound before its devices, while the tracks feeding it catch up
    pub pre: Vec<usize>,
    /// each track, the sound it takes from another track (Audio From)
    pub tap: Vec<usize>,
    /// each track, its sends only (a track inside a group sends before the group's devices)
    pub send: Vec<usize>,
    /// each return, after its devices
    pub ret: Vec<usize>,
    /// the tracks' sum in Main, before the returns (which come through their devices) join it
    pub before_returns: usize,
    /// from the timeline to the speakers: the click waits this long too
    pub total: usize,
    /// each track: when its input is ready, and when its devices are done (for the
    /// sidechains); the moment the returns' input is ready
    pub ready: Vec<usize>,
    pub done: Vec<usize>,
    pub ret_ready: usize,
    /// each track and each return: how long after its place in the song its sound reaches its fader
    /// (its own Track Delay aside), for what the mixer reads there (#1583)
    pub fader: Vec<usize>,
    pub ret_fader: Vec<usize>,
    /// each return: how long after `ret_ready` the sends of the returns before it have reached it, which
    /// the tracks' sends wait for; and for each return that sends on to later ones, how long what it
    /// sends to each waits for the rest (empty: none waits) - #1740
    pub ret_in: Vec<usize>,
    pub ret_to: Vec<Vec<usize>>,
}

impl Pdc {
    /// How long ago the sound track `ti`'s devices work on was played: an instrument plays now, an effect
    /// gets what waited for the tracks feeding this one.
    fn sound_lag(&self, ti: usize, t: &Track) -> usize {
        if t.kind == TrackKind::Midi && !t.is_group { 0 } else { self.ready.get(ti).copied().unwrap_or(0) }
    }
}

/// The returns after return `r` that it sends on to, a bit each (by its send or what moves it). One
/// before it, or itself, would feed back, and gets nothing.
fn feeds(r: usize, t: &Track) -> usize {
    let on = |k: &usize| t.sends.get(*k).is_some_and(|s| *s > 0.0) || t.auto_lane(AutoTarget::Send(*k)).is_some_and(|l| !l.points.is_empty());
    (r + 1..t.sends.len().min(usize::BITS as usize)).filter(on).map(|k| 1 << k).sum()
}

/// The Delay Compensation a key from `Rt::pdc_key_into` stands for (the routing's number, then
/// each track's, return's and Main's hold-up, then the tracks' and returns' leads, then which returns
/// each return sends on to), worked out and
/// given the key - one place for how the key is laid out (#882).
fn pdc_for_key(song: &Song, bp: &BlockPlan, key: Vec<usize>) -> Pdc {
    let (n, m) = (song.tracks.len(), song.returns.len());
    let (lat, lead) = key[1..].split_at(n + m + 1);
    let (lead, to) = lead.split_at(n + m);
    let mut p = pdc_compute(song, &bp.plan, bp.plain, &lat[..n], &lat[n..n + m], lat[n + m], &lead[..n], &lead[n..], to);
    p.key = key;
    p
}

/// Works out the waits. `lat` holds each track's hold-up, `rlat` each return's, `mlat`
/// Main's; `lead` and `rlead` how much sooner each track and return plays (a negative Track
/// Delay): the rest lines up with where its sound would be, held up that much longer, and it
/// comes out that much before.
///
/// Tracks are taken sources first: a track's input is ready when the last of what
/// feeds it (the tracks inside a group or sent to it with Audio To, the track it takes audio
/// from) is; its own sound waits for that, and each feeding track waits for the slowest. The
/// tracks reaching Main line up with the slowest of them; their sends are lined up there too;
/// the returns with the slowest return, and the tracks' sum waits for the returns. `to`: the later
/// returns each return sends on to (`feeds`); such a one waits for it as a group does for its tracks.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pdc_compute(song: &Song, plan: &crate::model::RoutePlan, plain: bool, lat: &[usize], rlat: &[usize], mlat: usize, lead: &[usize], rlead: &[usize], to: &[usize]) -> Pdc {
    let n = song.tracks.len();
    let mut order: Vec<usize> = if plain { (0..n).collect() } else { plan.order.clone() };
    // (a track the order missed still counts, after the others)
    for i in 0..n {
        if !order.contains(&i) {
            order.push(i);
        }
    }
    let parent = |i: usize| if plain { None } else { plan.audio_to.get(i).copied().flatten().filter(|&p| p < n) };
    let tap_src = |i: usize| {
        if plain {
            return None;
        }
        match plan.audio_from.get(i).copied().flatten() {
            Some(crate::model::AudioSrc::Track(s)) if s < n => Some(s),
            _ => None,
        }
    };
    let lat_of = |i: usize| lat.get(i).copied().unwrap_or(0);
    // when each track's input is ready, when its devices are done, and when it is lined up for
    // what it goes into (its lead later: Audio From and the sidechains take its sound before
    // its Track Delay)
    let mut inp = vec![0usize; n];
    let mut done = vec![0usize; n];
    let mut out = vec![0usize; n];
    for &i in &order {
        if let Some(s) = tap_src(i) {
            inp[i] = inp[i].max(done[s]);
        }
        done[i] = inp[i] + lat_of(i);
        out[i] = done[i] + lead.get(i).copied().unwrap_or(0);
        if let Some(p) = parent(i) {
            inp[p] = inp[p].max(out[i]);
        }
    }
    let top = (0..n).filter(|&i| parent(i).is_none()).map(|i| out[i]).max().unwrap_or(0);
    // when each track's sound leaves it: into its parent when that is ready, else Main's line
    let leave: Vec<usize> = (0..n).map(|i| parent(i).map_or(top, |p| inp[p])).collect();
    let wait: Vec<usize> = (0..n).map(|i| leave[i].saturating_sub(out[i])).collect();
    let pre: Vec<usize> = (0..n).map(|i| if song.tracks[i].is_group { 0 } else { inp[i] }).collect();
    let tap: Vec<usize> = (0..n).map(|i| tap_src(i).map_or(0, |s| inp[i].saturating_sub(done[s]))).collect();
    let send: Vec<usize> = (0..n).map(|i| top.saturating_sub(leave[i])).collect();
    let held = |k: usize| rlat[k] + rlead.get(k).copied().unwrap_or(0);
    let m = rlat.len();
    let sends_to = |r: usize, k: usize| r < k && to.get(r).is_some_and(|b| b >> k & 1 == 1);
    let (mut ret_in, mut ret_out) = (vec![0usize; m], vec![0usize; m]);
    for k in 0..m {
        ret_in[k] = (0..k).filter(|&r| sends_to(r, k)).map(|r| ret_out[r]).max().unwrap_or(0);
        ret_out[k] = ret_in[k] + held(k);
    }
    let slowest_ret = ret_out.iter().copied().max().unwrap_or(0);
    let ret: Vec<usize> = ret_out.iter().map(|o| slowest_ret - o).collect();
    let ret_to = if slowest_ret == 0 || to.iter().all(|b| *b == 0) { vec![] } else { (0..m).map(|r| (0..m).map(|k| if sends_to(r, k) { ret_in[k] - ret_out[r] } else { 0 }).collect()).collect() };
    let fader = done.iter().zip(&wait).map(|(d, w)| d + w).collect();
    let ret_fader = (0..m).map(|k| top + ret_in[k] + rlat[k] + ret[k]).collect();
    Pdc { key: vec![], wait, pre, tap, send, ret, before_returns: slowest_ret, total: top + slowest_ret + mlat, ready: inp, done, ret_ready: top, fader, ret_fader, ret_in, ret_to }
}


impl TrackRt {
    fn new() -> Self {
        Self {
            cell: Arc::new(TrackCell::default()),
            ctl: Vec::with_capacity(CTL_ROOM),
            cc_msgs: Vec::with_capacity(16),
            devs: vec![],
            playing: None,
            played: Played::default(),
            queued: None,
            repeat_held: false,
            arr_off: false,
            resume: None,
            held: Vec::with_capacity(256),
            live_held: Vec::with_capacity(LIVE_HELD),
            routed: Vec::with_capacity(128),
            out_wait: 0,
            cut: false,
            chase: false,
            queued_quant: None,
            owed: vec![],
            aud: Vec::with_capacity(AUD_ROOM),
            // (room for what plays, asked for here and not in the audio callback - #1068)
            note_expr: Vec::with_capacity(256),
            live_expr: HashMap::with_capacity(128),
            peak: [0.0; 2],
            sq: [0.0; 2],
            sq_n: 0,
            buf: vec![vec![0.0; CHUNK]; 2],
            events: Vec::with_capacity(EVENTS_ROOM),
            mods: Vec::with_capacity(64),
            mods_before: Vec::with_capacity(64),
            mod_vol: None,
            panics: 0,
            mod_pan: None,
            ext_on: Vec::with_capacity(EXT_ON_MAX),
            ext_pedal: Vec::with_capacity(EXT_PEDALS),
            expr_sent: EXPR_NONE_SENT,
            expr_at: [None; 2],
            expr_on: false,
            dline: vec![],
            dpos: 0,
            pline: vec![],
            ppos: 0,
            tline: vec![],
            tpos: 0,
            sline: vec![],
            cueline: vec![],
            cuepos: 0,
            spos: 0,
            lfe_lp: [0.0; 2],
            tuning: None,
        }
    }
}

pub struct LiveEv {
    pub track: u64,
    pub on: bool,
    pub pitch: u8,
    pub vel: u8,
    /// The live note's identity (0: none - a pad clicked on screen): its note-on, note-off and
    /// expression share it (see `Ev::id`).
    pub id: u32,
}

/// Room in the input ring: four seconds at 96 kHz.
pub const INPUT_RING: usize = 384_000;

/// The sound card's input on its way to the engine: a ring of stereo frames with one writer (the
/// input callback) and one reader (the engine), no lock between them, its room made up front.
/// The output waited on a lock the input held while it pushed a whole buffer, and the input
/// could run at a lower priority (#21). A frame that doesn't fit is dropped; the reader keeps the
/// queue to `keep` frames, so a stopped output doesn't leave old sound waiting.
pub struct InputRing {
    buf: Box<[std::sync::atomic::AtomicU64]>,
    /// frames read and written so far (positions in the ring: these modulo its size)
    head: std::sync::atomic::AtomicUsize,
    tail: std::sync::atomic::AtomicUsize,
    keep: std::sync::atomic::AtomicUsize,
    /// set by the writer when a frame found the ring full (nobody read for a while): the reader
    /// then lets everything waiting go, so it carries on with fresh input, not seconds-old
    /// sound (#484)
    overflowed: std::sync::atomic::AtomicBool,
}

impl InputRing {
    pub fn new(room: usize) -> Self {
        let room = room.max(2);
        Self { buf: (0..room).map(|_| std::sync::atomic::AtomicU64::new(0)).collect(), head: Default::default(), tail: Default::default(), keep: std::sync::atomic::AtomicUsize::new(room), overflowed: Default::default() }
    }

    /// A ring holding `frames` (for tests).
    #[cfg(test)]
    pub fn from_frames(frames: &[[f32; 2]]) -> Self {
        let r = Self::new(frames.len().max(INPUT_RING));
        for f in frames {
            r.push(*f);
        }
        r
    }

    /// How many frames the reader keeps waiting at most.
    pub fn set_keep(&self, keep: usize) {
        self.keep.store(keep.clamp(1, self.buf.len()), Relaxed);
    }

    /// The writer: one frame on the end, or false when the ring is full.
    pub fn push(&self, [l, r]: [f32; 2]) -> bool {
        let t = self.tail.load(Relaxed);
        let h = self.head.load(std::sync::atomic::Ordering::Acquire);
        if t.wrapping_sub(h) >= self.buf.len() {
            self.overflowed.store(true, std::sync::atomic::Ordering::Release);
            return false;
        }
        self.buf[t % self.buf.len()].store((l.to_bits() as u64) | ((r.to_bits() as u64) << 32), Relaxed);
        self.tail.store(t.wrapping_add(1), std::sync::atomic::Ordering::Release);
        true
    }

    /// The reader: the oldest frame.
    pub fn pop(&self) -> Option<[f32; 2]> {
        let h = self.head.load(Relaxed);
        let t = self.tail.load(std::sync::atomic::Ordering::Acquire);
        if h == t {
            return None;
        }
        let v = self.buf[h % self.buf.len()].load(Relaxed);
        self.head.store(h.wrapping_add(1), std::sync::atomic::Ordering::Release);
        Some([f32::from_bits(v as u32), f32::from_bits((v >> 32) as u32)])
    }

    /// How many frames wait.
    pub fn len(&self) -> usize {
        self.tail.load(std::sync::atomic::Ordering::Acquire).wrapping_sub(self.head.load(std::sync::atomic::Ordering::Acquire))
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The reader: the oldest frames past `keep` let go.
    pub fn trim(&self) {
        if self.overflowed.swap(false, std::sync::atomic::Ordering::Acquire) {
            self.clear();
            return;
        }
        let keep = self.keep.load(Relaxed);
        let t = self.tail.load(std::sync::atomic::Ordering::Acquire);
        let h = self.head.load(Relaxed);
        if t.wrapping_sub(h) > keep {
            self.head.store(t.wrapping_sub(keep), std::sync::atomic::Ordering::Release);
        }
    }

    /// Everything waiting let go (by the reader, or with no reader and writer running).
    pub fn clear(&self) {
        self.head.store(self.tail.load(std::sync::atomic::Ordering::Acquire), std::sync::atomic::Ordering::Release);
    }
}

/// Samples (interleaved stereo) in each chunk of a take: a second at 48 kHz.
pub const TAKE_CHUNK: usize = 96_000;
/// The most empty chunks kept ready.
pub const TAKE_SPARES_MAX: usize = 512;
/// The chunk lists kept ready for takes about to start, and the room each starts with (512
/// chunks: 8 minutes at 48 kHz); a take with little room left gets a list twice as long, made on
/// the screen's thread (#822).
pub const TAKE_LISTS_MAX: usize = 64;
pub const TAKE_LIST_ROOM: usize = 512;
/// How many seconds of recording the spare chunks cover for each armed track: the screen may
/// draw only a few times a second (minimized, idle) - #487.
pub const TAKE_AHEAD_SECS: f32 = 4.0;

/// A take being recorded: its audio in chunks of `TAKE_CHUNK` samples. A full chunk is followed
/// by an empty one the screen made ahead, so a long take is never grown and copied in the audio
/// callback - doubling a 10-minute take moved about 128 MB there, and the sound broke up (#18).
#[derive(Default)]
pub struct Take {
    chunks: Vec<Vec<f32>>,
    /// how long what is heard waits for Delay Compensation (frames), and how many frames of the
    /// input are still to be left out for it
    lag: usize,
    skip: usize,
}

impl Take {
    /// What is heard comes `lag` frames after the Set's own place - and so does what is played to it:
    /// that much of the input is left out, and the take lies where it was played (#1506, #1572). A wait
    /// that changes while recording moves the rest: longer, that much more is left out; shorter, what
    /// was never heard is silence.
    fn heard_after(&mut self, lag: usize, spare: &mut Vec<Vec<f32>>) {
        let was = std::mem::replace(&mut self.lag, lag);
        if lag >= was {
            self.skip += lag - was;
            return;
        }
        let back = (was - lag).min(self.skip);
        self.skip -= back;
        for _ in 0..was - lag - back {
            self.push2(0.0, 0.0, spare);
        }
    }

    /// One frame of the input: on the end of the take, or left out (`heard_after`).
    fn hear(&mut self, l: f32, r: f32, spare: &mut Vec<Vec<f32>>) {
        if self.skip > 0 {
            self.skip -= 1;
        } else {
            self.push2(l, r, spare);
        }
    }

    /// One stereo frame on the end; a new chunk from `spare` when the last is full (one made
    /// here only when the screen fell behind).
    fn push2(&mut self, l: f32, r: f32, spare: &mut Vec<Vec<f32>>) {
        if self.chunks.last().is_none_or(|c| c.len() + 2 > c.capacity()) {
            let mut c = spare.pop().unwrap_or_else(|| Vec::with_capacity(TAKE_CHUNK));
            c.clear();
            self.chunks.push(c);
        }
        if let Some(c) = self.chunks.last_mut() {
            c.push(l);
            c.push(r);
        }
    }

    /// A take of these samples (tests: no input is open there).
    #[cfg(test)]
    pub(crate) fn of(samples: Vec<f32>) -> Take {
        Take { chunks: vec![samples], ..Default::default() }
    }

    /// How many samples (interleaved) it holds.
    pub fn len(&self) -> usize {
        self.chunks.iter().map(|c| c.len()).sum()
    }

    /// The whole take as one run of interleaved stereo frames (on the screen's side).
    pub fn into_vec(self) -> Vec<f32> {
        let mut v = Vec::with_capacity(self.len());
        for c in self.chunks {
            v.extend_from_slice(&c);
        }
        v
    }

    /// (tests: a take already recorded)
    #[cfg(test)]
    pub fn from_vec(v: Vec<f32>) -> Take {
        Take { chunks: vec![v], ..Default::default() }
    }
}

/// The takes recorded before the output came back at another rate: the engine is built again
/// at the new rate (and its transport stops), so the screen saves them as clips at the rate
/// they were recorded at, not lost with the old engine (#643).
pub struct OldRateTakes {
    pub sr: f32,
    pub rec_latency: f32,
    /// track id -> (start beat, take), as `Rt::takes`
    pub takes: HashMap<u64, (f64, Take)>,
    /// the ones recording into a session slot (track id -> slot), as `Rt::slot_rec`
    pub slots: HashMap<u64, usize>,
}

pub struct Rt {
    /// The transport's place as devices are told it, in samples and seconds from the Set's
    /// start, and the beat the next block is expected at: counted on block by block (a sample a
    /// sample, whatever the tempo, Tempo Nudge or Network Sync's trim), worked out afresh only
    /// when the playhead jumps (a start, a locate, the loop's wrap). It was the beat divided by
    /// today's rate, which jumped with every change of rate (#910).
    trans_samples: f64,
    trans_secs: f64,
    trans_beat: f64,
    /// (tests: the transport's samples and seconds as the last block told the devices)
    #[cfg(test)]
    pub last_transport: (i64, f64),
    /// ... and the signature, bar and bar start they were told (tests)
    #[cfg(test)]
    pub last_bar: (u32, u32, i64, f64),
    /// (tests: the next `render` panics, as a bug in the engine's own code would)
    #[cfg(test)]
    pub fail_next: bool,
    /// (tests: the next block panics partway, after taking its Solo state - #765)
    #[cfg(test)]
    pub fail_in_block: bool,
    /// What the screen reads without the lock (written by `publish`)
    pub readout: Arc<Readout>,
    /// Worker threads for the tracks' devices (made when first needed)
    pool: Option<Pool>,
    pub song: Arc<Song>,
    pub sr: f32,
    pub playing: bool,
    /// Arrangement position in beats (loops with the loop brace).
    pub beat: f64,
    /// Options > Chase MIDI Notes: when playback starts (or jumps) in the middle of a long note
    /// in the arrangement, that note sounds at once instead of waiting for the next one.
    pub chase: bool,
    /// Tempo Follower: on, its listener, and the tempo it last moved to (taken by the screen)
    pub follow: bool,
    follower: Option<crate::follow::TempoFollower>,
    pub followed: Option<f64>,
    /// The hand-over count of the Set playing now, and of the one the follower last moved.
    pub song_syncs: u64,
    /// How often this engine was built again for a new sample rate (`rebuild_at`): the screen's
    /// open plug-in windows are then moved onto the new instances (#1016).
    pub rebuilds: u64,
    followed_syncs: u64,
    /// Set when playback starts or the position jumps; the next block chases.
    pub chase_pending: bool,
    /// Monotonic session clock in beats (clip launches are quantized on it).
    pub clock: f64,
    frame: u64,
    pub metronome: bool,
    pub tracks: HashMap<u64, TrackRt>,
    pub live: Vec<LiveEv>,
    /// Other live MIDI (pitch bend, controllers, pressure) for a track's instrument: (track,
    /// message, and whether its port speaks MPE now - Settings > MPE input, per port).
    pub live_midi: Vec<(u64, [u8; 3], bool, usize)>,
    /// Tracks shared out over the worker threads (the live engine): on while it plays, takes
    /// live notes or works hard; off once it is idle and light again, so stopped and silent, the
    /// audio thread works alone and the workers sleep instead of keeping awake every block.
    share_tracks: bool,
    /// A live MPE controller's per-note expression (src/midi_in.rs `NoteExpr`: track, note id,
    /// pitch, lane, value); emptied every block
    pub live_note_expr: Vec<crate::midi_in::NoteExpr>,
    /// How many notes the tracks have played (it only grows; the MIDI Out light watches it).
    pub notes_sent: u64,
    /// Where the playhead stood after the last block, when `loop_cut` had stopped that block
    /// at the arrangement loop's end (the next block wraps from exactly there); anything else
    /// in between - a locate, another block - and it no longer counts
    cut_at_loop: Option<f64>,
    /// MIDI output to external synths (none while bouncing or freezing) and the names of its
    /// ports, matched against a track's MIDI To
    pub midi_out: Option<std::sync::mpsc::SyncSender<crate::midi_out::OutMsg>>,
    pub out_ports: Vec<String>,
    /// The output ports that send MIDI clock (Settings > Link, Tempo & MIDI > Sync), the
    /// part of a clock tick still to come, and whether the clock was running last block.
    pub clock_ports: Vec<usize>,
    clock_acc: f64,
    clock_running: bool,
    pub(crate) click_env: f32,
    click_phase: f32,
    pub(crate) click_freq: f32,
    /// Follow actions enabled for the whole Set.
    pub follow_actions: bool,
    /// Metronome sound: 0 Classic, 1 Click, 2 Wood.
    pub click_sound: u8,
    /// Metronome interval in beats (0 = every beat).
    pub click_div: f64,
    pub master_peak: [f32; 2],
    pub preview: Option<(Arc<AudioData>, f64)>,
    pub load: f32,
    ret_bus: Vec<Vec<Vec<f32>>>,
    /// Empty places a return's earlier buses are swapped into while it mixes (see the returns
    /// in `render`): sized with `ret_bus`, so the audio thread swaps without allocating.
    ret_hold: Vec<Vec<Vec<f32>>>,
    /// Delay Compensation between the returns (`Pdc::ret_in`, `Pdc::ret_to`): the tracks' sends to each
    /// return as they wait for a return before it, what one return sends on to each, and the line each
    /// of those waits in (by the return it is from, then the one it goes to).
    ret_line: Vec<Lag>,
    ret_tmp: Vec<Vec<Vec<f32>>>,
    ret_lines: Vec<Vec<Lag>>,
    master_buf: Vec<Vec<f32>>,
    /// The last block's main output (after the main fader) and each return's output: what a
    /// track taking its sound from Main / Resampling or a return hears (one block later).
    prev_master: Vec<Vec<f32>>,
    /// Sound card input: frames the input stream left (shared with it), this block's input,
    /// whether armed audio tracks record now, and their takes so far (start beat, interleaved
    /// stereo frames) by track id.
    pub input_fifo: Option<Arc<InputRing>>,
    in_buf: Vec<Vec<f32>>,
    pub rec_on: bool,
    pub takes: HashMap<u64, (f64, Take)>,
    /// Empty take chunks made ahead by the screen (`Engine::keep_take_room`), for a take that
    /// fills its last one.
    pub spare_chunks: Vec<Vec<f32>>,
    /// Empty lists for the chunks of takes about to start, made on the screen's thread
    /// (`keep_take_room`): a take's list was made, and grown past 256 chunks, in `render` (#822)
    pub spare_lists: Vec<Vec<Vec<f32>>>,
    /// How late recorded input arrives (frames): what waits in the input queue plus one
    /// output buffer (the performer plays along with what they hear). Smoothed.
    pub rec_latency: f32,
    out_frames: usize,
    /// Audio tracks recording into a session slot (track id -> slot), whatever Record says.
    pub slot_rec: HashMap<u64, usize>,
    /// When each slot take starts (session clock, beats): the next launch quantization step
    /// after the slot's record button was pressed.
    pub slot_rec_from: HashMap<u64, f64>,
    /// Takes left by a rebuild at another output rate, for the screen to save (#643).
    pub old_rate_takes: Vec<OldRateTakes>,
    prev_ret: Vec<Vec<Vec<f32>>>,
    /// Sidechain sources: each listened-to track's sound after its devices (this block's for
    /// tracks already done, the last block's for the rest - a few milliseconds)
    sc_bus: HashMap<u64, Vec<Vec<f32>>>,
    /// Routing between tracks, kept from block to block and sized when the Set syncs, so the
    /// audio thread asks for no memory for it (#571): each track's sound kept for Audio From
    /// (and whether it was kept this block), the sound each track gets by Audio To (and
    /// whether any came), a work copy and the incoming sum.
    route_taps: Vec<Vec<Vec<f32>>>,
    route_taps_on: Vec<bool>,
    route_in: Vec<Vec<Vec<f32>>>,
    route_in_on: Vec<bool>,
    /// the notes each track gets from another (its MIDI From, or the other's MIDI To), kept
    /// with their room so passing them on asks for no memory (#594)
    midi_route: Vec<Vec<(u64, Ev)>>,
    route_tmp: Vec<Vec<f32>>,
    route_inc: Vec<Vec<f32>>,
    /// The worker pool's jobs and the tracks kept on the audio thread, per wave (room kept).
    wave_jobs: Vec<DevJob>,
    wave_here: Vec<usize>,
    /// The routing worked out for the current Set (who feeds whom, the order, the waves shared
    /// over threads, the tracks listened to): kept from block to block and let go (on the
    /// calling thread) whenever the Set is replaced, instead of worked out 750 times a second
    block_plan: Option<Arc<BlockPlan>>,
    /// This engine's own thread count instead of the shared setting (0: the setting); a test
    /// sets it, so tests running side by side can't change each other's count (#83).
    pub(crate) threads_here: usize,
    /// While something is soloed, which tracks' own outputs and which returns play
    /// (`Song::solo_heard`, worked out at each sync, not in the callback; no returns listed: none is
    /// soloed); None with nothing soloed (#756, #757).
    solo: Arc<Option<(Vec<bool>, Vec<bool>)>>,
    /// Blocks this engine shared out over more than one thread.
    pub(crate) blocks_shared: usize,
    /// Delay Compensation's waits (see `Pdc`), the key being built each block, and the lines
    /// for the tracks' sum in Main and for the click
    pdc: Arc<Pdc>,
    pdc_key: Vec<usize>,
    /// the room every delay line has (samples, `reserve_lag_room`), Track Delay's share of it,
    /// and new waits worked out but waiting for more room (the live engine - #586)
    lag_room: usize,
    delay_room: usize,
    pdc_pending: Option<Arc<Pdc>>,
    /// waits replaced in the audio callback, kept (room reserved) until the screen lets go of
    /// them - dropped there, they were freed on the audio thread (#706)
    pdc_retired: Vec<Arc<Pdc>>,
    mline: Vec<Vec<f32>>,
    mpos: usize,
    cline: Vec<f32>,
    cpos: usize,
    /// the cued tracks on the cue output wait for the returns and Main's devices too
    qline: Vec<Vec<f32>>,
    qpos: usize,
    /// Delay Compensation's whole wait (samples), for the display
    pub pdc_total: usize,
    /// the sound card's round trip as Delay Compensation uses it (samples)
    round_trip: usize,
    /// Interleaved stereo output of the last render.
    pub out: Vec<f32>,
    /// The cue mix (interleaved stereo), for its own output pair when the Main track's Cue
    /// Out differs from its Main Out
    pub cue_out: Vec<f32>,
    /// Main Out 5.1: the six channels (L R C LFE Ls Rs) this block - the tracks with a
    /// Surround Panner, then everything - with their Delay Compensation lines (three pairs
    /// before the returns, three after Main's devices), and the last render interleaved
    sur_buf: Vec<Vec<f32>>,
    sur_lag: Vec<(Vec<Vec<f32>>, usize)>,
    pub out6: Vec<f32>,
    cue_buf: Vec<Vec<f32>>,
    /// External Audio Effects: what goes out of output pairs 1/2..7/8 (8 channels) this
    /// block, and interleaved for the sound card
    ext_send: Vec<Vec<f32>>,
    /// A track or return sent to Ext. Out, mixed here first, then added to its output pair
    /// (the Output Channel chooser's: `Track::out_ch`)
    ext_tmp: Vec<Vec<f32>>,
    pub ext_out: Vec<f32>,
    /// While the arrangement position is below this beat, the click plays (count-in).
    pub count_in_end: Option<f64>,
    /// how many frames of `in_buf` the last block filled
    in_n: usize,
    /// what goes out to hardware when Delay Compensation's wait is over: the frame it is due at,
    /// and the message (`Out`)
    out_later: std::collections::VecDeque<(u64, u64, crate::midi_out::OutMsg)>,
    /// where the transport was lately, for `heard`
    passed: std::collections::VecDeque<Passed>,
    /// The session clock where the transport last started, before Network Sync's wait was taken
    /// off it: what starts with the transport starts there.
    started_from: f64,
    /// Master crossfader position 0 = A .. 1 = B, applied to tracks assigned A/B.
    pub xfader: f32,
    /// While an offline render rings out its tail: the song place it ended at. The mixer keeps
    /// reading its automation there - a fade-out jumped back to the fader's level (#1047).
    ring_beat: Option<f64>,
    /// Metronome volume 0..=1.5 (1.0 = default click level).
    pub click_vol: f32,
    /// An offline render: where in the frames rendered last Delay Compensation's wait changed, and what
    /// it was until then (`take_rendered`)
    moves: Vec<(usize, usize)>,
    /// Offline rendering (a bounce): devices created while this is set render offline
    /// (VST3 processMode, CLAP render mode), which some plug-ins use for better algorithms.
    offline: bool,
}

impl Rt {
    /// Queues a live MPE expression entry (src/midi_in.rs `NoteExpr`). A newer value for the
    /// same track, note and lane replaces one still waiting, and the queue never holds
    /// more than 4,096 (the oldest go): it stays small even while nothing renders (no audio
    /// output), when the blocks that empty it don't run.
    pub fn queue_note_expr(&mut self, e: crate::midi_in::NoteExpr) {
        let q = &mut self.live_note_expr;
        if e.3 < 3 {
            // (ids are one per note: a retriggered note has its own, so its start values never
            // merge into the last note's)
            if let Some(w) = q.iter_mut().rev().find(|w| (w.0, w.1, w.3) == (e.0, e.1, e.3)) {
                w.4 = e.4;
                return;
            }
        }
        q.push(e);
        if q.len() > 4096 {
            q.drain(..q.len() - 4096);
        }
    }
}

/// One MIDI effect applied to a chunk's note events. Every transform maps a note-off
/// exactly like its note-on, so notes never hang.
fn midi_fx_apply(kind: &str, p: &dyn Plugin, song: &Song, frame0: u64, evs: &mut Vec<Ev>, st: &mut MidiFxState) {
    let g = |id: &str| p.param(id).unwrap_or(0.0);
    let clamp = |v: i32| v.clamp(0, 127) as u8;
    match kind {
        "midi_pitch" => {
            // transpose, then keep to the key range: let through, drop, or fold in by octaves
            let s = g("semi").round() as i32;
            let (lo, hi) = (g("lowest").round() as i32, g("highest").round() as i32);
            let (lo, hi) = (lo.min(hi), lo.max(hi));
            let mode = g("range_mode").round() as usize;
            evs.retain_mut(|e| {
                let mut p = e.pitch as i32 + s;
                if p < lo || p > hi {
                    match mode {
                        // (only note-ons: a note held while the range or transpose moved under
                        // it lost its note-off, and hung - #703)
                        1 if e.on => return false,
                        1 => {}
                        2 if hi - lo >= 11 => {
                            while p < lo {
                                p += 12;
                            }
                            while p > hi {
                                p -= 12;
                            }
                        }
                        _ => {}
                    }
                }
                e.pitch = clamp(p);
                true
            });
        }
        "midi_scale" => {
            // the Set's scale, or the device's own; out-of-scale notes move to the nearest
            // note of the scale, or the next one up or down
            let t = g("transpose").round() as i32;
            let dir = g("dir").round() as usize;
            let (root, steps): (i32, &[u8]) = if g("own") >= 0.5 {
                (g("root").round() as i32, crate::model::SCALES.get(g("scale").round() as usize).map(|s| s.1).unwrap_or(&[]))
            } else {
                (song.key as i32, crate::model::SCALES.get(song.scale as usize).map(|s| s.1).unwrap_or(&[]))
            };
            for e in evs.iter_mut() {
                // (a note-off goes where its note-on went: snapped by the settings now, a root,
                // scale or transpose changed while the key was held moved it to another key - #824)
                if !e.on
                    && let Some((n, out)) = st.take_became(e.pitch, e.id)
                    && n > 0 {
                        e.pitch = out[0];
                        continue;
                    }
                let key = e.pitch;
                e.pitch = snap_to_scale(e.pitch as i32 + t, root, steps, dir);
                if e.on {
                    st.keep_became(key, e.id, &[e.pitch]);
                }
            }
        }
        "midi_chord" => {
            // a chord type stacks its own intervals; Manual uses the six shifts
            let kind_i = g("type").round() as usize;
            // (the shifts in a fixed array and the added notes put straight on the list: two new
            // lists every block on the audio thread before - #20)
            let mut shifts = [0i32; 8];
            let mut ns = 0;
            if kind_i > 0 {
                for &s in crate::fx::CHORD_SHAPES.get(kind_i).map(|s| &s[..]).unwrap_or(&[]).iter().take(8) {
                    shifts[ns] = s;
                    ns += 1;
                }
            } else {
                for k in ["s1", "s2", "s3", "s4", "s5", "s6"] {
                    let s = g(k).round() as i32;
                    if s != 0 {
                        shifts[ns] = s;
                        ns += 1;
                    }
                }
            }
            let vk = g("vel") / 100.0;
            let played = evs.len();
            for k in 0..played {
                let e = evs[k];
                // (a note-off ends the tones its note-on made: by the chord in force now, a
                // switch to a chord of fewer tones left the others droning - #824)
                if !e.on
                    && let Some((n, out)) = st.take_became(e.pitch, e.id) {
                        for &p in &out[..n as usize] {
                            evs.push(Ev { offset: e.offset, on: false, pitch: p, vel: 0, id: e.id });
                        }
                        continue;
                    }
                if e.on {
                    let mut out = [0u8; 8];
                    for (o, s) in out.iter_mut().zip(&shifts[..ns]) {
                        *o = clamp(e.pitch as i32 + s);
                    }
                    st.keep_became(e.pitch, e.id, &out[..ns]);
                }
                for s in &shifts[..ns] {
                    let v = if e.on { ((e.vel as f32 * vk).round() as i32).clamp(1, 127) as u8 } else { 0 };
                    evs.push(Ev { offset: e.offset, on: e.on, pitch: clamp(e.pitch as i32 + s), vel: v, id: e.id });
                }
            }
            evs.sort_unstable_by_key(|e| (e.offset, e.on));
        }
        "midi_velocity" => {
            let (lo, hi, rnd) = (g("lo"), g("hi"), g("random"));
            let (in_lo, in_hi) = (g("in_lo").min(g("in_hi")), g("in_lo").max(g("in_hi")));
            let mode = g("mode").round() as usize;
            let curve = 2f32.powf(-g("drive") / 50.0);
            // Gate: notes outside the input range don't play (their note-offs pass harmlessly)
            if mode == 2 {
                evs.retain(|e| !e.on || (e.vel as f32 >= in_lo && e.vel as f32 <= in_hi));
            }
            for e in evs.iter_mut().filter(|e| e.on) {
                let x = ((e.vel as f32).clamp(in_lo, in_hi) - in_lo) / (in_hi - in_lo).max(1.0);
                let mut v = if mode == 3 { g("fixed") } else { lo + (hi - lo) * x.powf(curve) };
                if rnd > 0.0 {
                    // cheap deterministic noise from the frame and the pitch
                    let h = (frame0.wrapping_add(e.offset as u64).wrapping_mul(2654435761) ^ (e.pitch as u64 * 40503)) % 1000;
                    v += (h as f32 / 999.0 * 2.0 - 1.0) * rnd;
                }
                e.vel = v.round().clamp(1.0, 127.0) as u8;
            }
        }
        _ => {}
    }
}

/// `p` moved into the scale (`steps` above `root`): the nearest scale note (a tie goes down),
/// or the next one up (`dir` 1) or down (`dir` 2). An empty scale leaves it alone.
fn snap_to_scale(p: i32, root: i32, steps: &[u8], dir: usize) -> u8 {
    let p = p.clamp(0, 127);
    if steps.is_empty() {
        return p as u8;
    }
    let ok = |q: i32| (0..=127).contains(&q) && steps.contains(&((q - root).rem_euclid(12) as u8));
    if ok(p) {
        return p as u8;
    }
    for d in 1..12 {
        let (down, up) = (p - d, p + d);
        match dir {
            1 if ok(up) => return up as u8,
            2 if ok(down) => return down as u8,
            0 if ok(down) => return down as u8,
            0 if ok(up) => return up as u8,
            _ => {}
        }
    }
    p as u8
}

/// A timed MIDI effect switched off: the notes it was playing or holding end now (their waiting
/// note-offs come out, a latched or arpeggiated note is let go), and it forgets its keys and its
/// next step - switched on again, it starts fresh, not with keys long released or a burst of the
/// steps it missed (#22).
fn let_go_timed(st: &mut MidiFxState, evs: &mut Vec<Ev>) {
    // (at the front, in order: the block's events are sorted by time, so a note-off at offset 0
    // goes before a note-on of the same pitch later in the block - not after it, cutting it)
    let mut at = 0;
    let mut put = |e: Ev| {
        evs.insert(at, e);
        at += 1;
    };
    // (an Echo's copies of the keys still down: their note-offs come with the key's, which it
    // won't see any more - #1501)
    for (id, pitch, copies, shift) in st.echo_copies.drain(..) {
        for k in 1..=copies as i32 {
            let pitch = (pitch as i32 + shift * k).clamp(0, 127) as u8;
            put(Ev { offset: 0, on: false, pitch, vel: 0, id: derived_id(id, k as u32) });
        }
    }
    for (_, e) in st.pending.drain(..) {
        if !e.on {
            put(Ev { offset: 0, ..e });
        }
    }
    if let Some((pitch, id)) = st.sounding.take() {
        put(Ev { offset: 0, on: false, pitch, vel: 0, id });
    }
    for (pitch, id) in st.latched.drain(..) {
        put(Ev { offset: 0, on: false, pitch, vel: 0, id });
    }
    st.held.clear();
    // (and the keys Latch counts as down: switched on again, it starts with none - #702)
    st.down.clear();
    st.taken.clear();
    st.next_step = None;
    st.step = 0;
}

/// A rack chain that makes no sound this block (muted, or soloed out): its devices still get the
/// block's note-offs - its timed MIDI effects let go of the notes they hold, its instruments of
/// theirs, a rack inside it the same way - without running its audio.
#[allow(clippy::too_many_arguments)]
fn chain_note_offs(ch: &mut ChainRt, events: &[Ev], ctl: &[Ctl], notes: NoteCtx, n: usize, song: &Song, frame0: u64, sr: f32) {
    let mut evs = std::mem::take(&mut ch.evs);
    evs.clear();
    evs.extend(events.iter().copied().filter(|e| !e.on));
    for dv in ch.devs.iter_mut() {
        take_owed(&mut dv.owed, &mut evs);
        if dv.faulted {
            continue;
        }
        if midi_fx_timed(&dv.kind) {
            let_go_timed(&mut dv.mfx, &mut evs);
        } else if dv.on && midi_only_rack(dv) {
            // a MIDI effect rack in the chain reshapes the note-offs for what follows it, as it
            // reshaped the notes (#802)
            // (what a CC Control in it has to say waits until the chain plays again)
            apply_midi_rack(dv, &mut evs, &mut |_| {}, song, sr, frame0, n);
            forget_sent(std::slice::from_mut(dv));
        } else if !dv.chains.is_empty() {
            for c in dv.chains.iter_mut() {
                chain_note_offs(c, &evs, ctl, notes, n, song, frame0, sr);
            }
        } else if crate::fx::is_midi_fx(&dv.kind) {
            // a plain MIDI effect (Chord...) makes its note-offs as it made its notes: one per
            // chord tone, not one for the key alone (#577); switched off, it lets go of them
            if !dv.on {
                let_go(dv, &mut evs);
            } else if !evs.is_empty() {
                midi_fx_apply(&dv.kind, &*dv.plugin, song, frame0, &mut evs, &mut dv.mfx);
            }
        } else if dv.instrument && (!evs.is_empty() || !ctl.is_empty()) {
            // (the block's controllers too: a pedal lifted while the chain is muted - #578)
            // then the instrument plays the block into the chain's own buffer, which nobody
            // hears: what it was handed is taken off its queue - a queue never played filled up
            // with a streaming pedal, and a later note-off was dropped (#587)
            let buf = &mut ch.buf;
            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                deliver(&mut *dv.plugin, &mut dv.sounding, &evs, ctl, notes.held, n);
                let m = n.min(buf.first().map_or(0, Vec::len));
                if m > 0 {
                    for c in buf.iter_mut() {
                        c[..m].fill(0.0);
                    }
                    dv.plugin.process(buf, m);
                    for c in buf.iter_mut() {
                        c[..m].fill(0.0);
                    }
                }
            }))
            .is_ok();
            if !ok {
                count_panic();
                dv.faulted = true;
            }
        }
    }
    ch.evs = evs;
}

/// The tracks the devices in `devs` take their sidechain from, inside racks too.
fn sidechains_deep(devs: &[crate::model::Device]) -> Vec<u64> {
    let mut out = vec![];
    // (a kit's returns too: their keys were never kept or put first - #823)
    for d in devs {
        d.each_inside(&mut |d| out.extend(d.sidechain));
    }
    out
}

/// The tracks some device of the Set takes its sidechain from and that are there: a deleted one's
/// last block stayed as the key for good, and what listened to it was held down by it (#1503).
fn sidechain_keys(song: &Song) -> impl Iterator<Item = u64> + '_ {
    song.all_tracks().flat_map(|t| sidechains_deep(&t.devices)).filter(|u| song.tracks.iter().any(|t| t.uid == *u))
}

/// The note-offs left for a device by a MIDI effect that went (`let_go_of_gone`), in front of the
/// block's events.
fn take_owed(owed: &mut Vec<Ev>, evs: &mut Vec<Ev>) {
    for (k, e) in owed.drain(..).enumerate() {
        evs.insert(k, e);
    }
}

/// A switched-off MIDI device lets go of what it holds: a timed MIDI effect its notes
/// (`let_go_timed`), a rack every timed effect in its chains, at any depth (#888: written out
/// at each place a device is skipped).
fn let_go(dv: &mut DevRt, evs: &mut Vec<Ev>) {
    // (Chord and Scale: the notes each held key became - #843)
    let_go_became(&mut dv.mfx, evs);
    if midi_fx_timed(&dv.kind) {
        let_go_timed(&mut dv.mfx, evs);
    } else {
        for c in dv.chains.iter_mut() {
            for x in c.devs.iter_mut() {
                let_go(x, evs);
            }
        }
    }
}

/// A switched-off Chord or Scale lets go of what each held key became: note-offs at the
/// block's start, in front, as `let_go_timed` puts them, and the record emptied.
fn let_go_became(st: &mut MidiFxState, evs: &mut Vec<Ev>) {
    let mut at = 0;
    for &(_, id, n, out) in &st.became {
        for &pitch in &out[..n as usize] {
            evs.insert(at, Ev { offset: 0, on: false, pitch, vel: 0, id });
            at += 1;
        }
    }
    st.became.clear();
}

fn midi_fx_timed(kind: &str) -> bool {
    matches!(kind, "midi_arp" | "midi_length" | "midi_echo" | "midi_random" | "midi_strum" | "midi_repeat" | "midi_humanize" | "midi_chance" | "midi_latch" | "midi_bounce")
}

/// When a copy's note-off (an Echo's echo, a Strum's later note) waiting in `pending` may come:
/// at `at`, but never before that copy's own note-on still waiting there. A setting made shorter
/// while the key was held put the note-off first; it ended nothing, and the note hung (#704).
fn off_after_its_on(pending: &[(u64, Ev)], at: u64, off: &Ev) -> u64 {
    pending.iter().filter(|(_, e)| e.on && e.pitch == off.pitch && e.id == off.id).map(|(f, _)| *f).max().map_or(at, |on| at.max(on + 1))
}

/// When the note `on` may begin: at `at`, once the same note begun before it is over. That one's
/// note-off, still waiting in `pending`, comes now: a clip's note has the same id on every pass, and a
/// late note-off of the pass before ended the new note (#1582). One that hasn't even begun yet plays a
/// frame first.
fn again_after_its_off(pending: &mut [(u64, Ev)], at: u64, on: &Ev) -> u64 {
    let same = |e: &Ev| (e.pitch, e.id) == (on.pitch, on.id);
    let at = pending.iter().filter(|(_, e)| e.on && same(e)).map(|p| p.0 + 1).max().map_or(at, |t| t.max(at));
    for p in pending.iter_mut().filter(|(f, e)| !e.on && same(e) && *f > at) {
        p.0 = at;
    }
    at
}

/// Note Repeat's and the Arpeggiator's held keys: a key going down is added (and starts the
/// steps when none run; with `retrig` it starts the pattern over), a key coming up is let go.
fn hold_keys(st: &mut MidiFxState, incoming: &[Ev], frame0: u64, retrig: bool) {
    for e in incoming {
        if e.on {
            if !st.held.iter().any(|h| h.0 == e.pitch) {
                st.held.push((e.pitch, e.vel));
            }
            if st.next_step.is_none() {
                st.next_step = Some(frame0 + e.offset as u64);
                st.step = 0;
            } else if retrig {
                st.step = 0;
            }
        } else {
            st.held.retain(|h| h.0 != e.pitch);
        }
    }
}

/// The note-on or note-off `e` played `late` frames after it came: into `out`, or waiting in `pending`.
/// A note begins when the same one before it is over, and ends after it began.
fn put_note(st: &mut MidiFxState, out: &mut Vec<Ev>, frame0: u64, late: u64, e: Ev) {
    let now = frame0 + e.offset as u64;
    let at = if e.on { again_after_its_off(&mut st.pending, now + late, &e) } else { off_after_its_on(&st.pending, now + late, &e) };
    if at <= now {
        out.push(e);
    } else {
        st.pending.push((at, e));
    }
}

/// The MIDI effects that act over time. `frame0` is the chunk's first frame and `n` its
/// length; events for later chunks wait in `st.pending` (as absolute frames).
#[allow(clippy::too_many_arguments)]
fn midi_fx_timed_apply(kind: &str, p: &dyn Plugin, st: &mut MidiFxState, tempo: f64, sr: f32, frame0: u64, n: usize, evs: &mut Vec<Ev>) {
    let g = |id: &str| p.param(id).unwrap_or(0.0);
    let beats_to_frames = |b: f64| (b * 60.0 / tempo.max(1.0) * sr as f64).max(1.0) as u64;
    let bars = st.bars;
    let sync = |idx: f32| bars.sync(idx).0;
    let rnd = |st: &mut MidiFxState| st.rng.next();
    // (two buffers passed back and forth block after block, so the audio thread doesn't ask
    // for new memory each time)
    // (a next step behind this block - blocks it wasn't run for - plays now, once: not every
    // step it missed at once)
    if st.next_step.is_some_and(|at| at < frame0) {
        st.next_step = Some(frame0);
    }
    let mut incoming = std::mem::take(evs);
    let mut out: Vec<Ev> = std::mem::take(&mut st.scratch);
    out.clear();
    // (the note-off of a note down since before this effect came - put in, or switched on - goes
    // on to the instrument, which has the note: it was kept here and the note hung - #1502)
    if KEEPS_NOTES.contains(&kind) {
        incoming.retain_mut(|e| {
            if e.on {
                st.take_in(e.pitch, e.id);
                return true;
            }
            match st.give_back(e) {
                Some(pitch) => {
                    e.pitch = pitch;
                    true
                }
                None => {
                    out.push(*e);
                    false
                }
            }
        });
    }
    match kind {
        "midi_length" => {
            // every note lasts the set length; the played note-offs are ignored. Key Up plays
            // the note as the key comes up (at the velocity it went down with)
            let len = if g("sync") >= 0.5 { beats_to_frames(sync(g("rate"))) } else { (g("length") as f64 * 0.001 * sr as f64).max(1.0) as u64 };
            let on_release = g("trigger") >= 0.5;
            for e in incoming.iter() {
                if !on_release && e.on {
                    again_after_its_off(&mut st.pending, frame0 + e.offset as u64, e);
                    out.push(*e);
                    st.pending.push((frame0 + e.offset as u64 + len, Ev { on: false, vel: 0, ..*e }));
                } else if on_release && e.on {
                    st.held.retain(|h| h.0 != e.pitch);
                    st.held.push((e.pitch, e.vel));
                } else if on_release
                    && let Some(k) = st.held.iter().position(|h| h.0 == e.pitch) {
                        let (pitch, vel) = st.held.remove(k);
                        again_after_its_off(&mut st.pending, frame0 + e.offset as u64, e);
                        out.push(Ev { on: true, vel, pitch, ..*e });
                        st.pending.push((frame0 + e.offset as u64 + len, Ev { on: false, vel: 0, pitch, ..*e }));
                    }
            }
        }
        "midi_echo" => {
            // the notes as played, then quieter copies at each echo time
            let step = if g("sync") >= 0.5 || p.param("sync").is_none() { beats_to_frames(sync(g("rate"))) } else { (g("time_ms") as f64 * 0.001 * sr as f64).max(1.0) as u64 };
            let fb = g("feedback") / 100.0;
            let repeats = g("repeats").round().max(1.0) as u64;
            let shift = g("pitch").round() as i32;
            for e in incoming.iter() {
                out.push(*e);
                // (a note-off is echoed as often as its note-on was - remembered by its id, else
                // its pitch - not `repeats` times: a note-off for an echo that never sounded would
                // end a later note of that pitch)
                let copies = if e.on {
                    // (as many as there is room for, with their note-offs and those still to come)
                    let coming: usize = st.echo_copies.iter().map(|c| c.2 as usize).sum();
                    let room = st.pending.capacity().saturating_sub(st.pending.len() + coming) as u64 / 2;
                    (1..=repeats.min(room)).take_while(|&k| ((e.vel as f32) * fb.powi(k as i32)).round() >= 1.0).count() as u64
                } else {
                    st.echo_copies.iter().position(|c| if e.id != 0 { c.0 == e.id } else { c.1 == e.pitch }).map_or(0, |i| st.echo_copies.remove(i).2 as u64)
                };
                if e.on && copies > 0 {
                    if st.echo_copies.len() >= 256 {
                        st.echo_copies.remove(0);
                    }
                    st.echo_copies.push((e.id, e.pitch, copies as u8, shift));
                }
                for k in 1..=copies {
                    let vel = if e.on { ((e.vel as f32) * fb.powi(k as i32)).round() as i32 } else { 0 };
                    let pitch = (e.pitch as i32 + shift * k as i32).clamp(0, 127) as u8;
                    // (each echo is a note of its own: the original's note-off doesn't cut it)
                    let x = Ev { pitch, vel: vel.clamp(0, 127) as u8, id: derived_id(e.id, k as u32), ..*e };
                    let at = frame0 + e.offset as u64 + step * k;
                    let at = if x.on { again_after_its_off(&mut st.pending, at, &x) } else { off_after_its_on(&st.pending, at, &x) };
                    st.pending.push((at, x));
                }
            }
        }
        "midi_strum" => {
            // the notes of a chord one after another, Spread apart: low to high (Up), high to
            // low (Down) or each way in turn; each note-off waits as long as its note did
            let spread = (g("spread") as f64 * 0.001 * sr as f64) as u64;
            let dir = g("dir").round() as usize;
            let tilt = g("tilt") / 100.0;
            let mut i = 0;
            while i < incoming.len() {
                let e = incoming[i];
                if !e.on {
                    let k = st.held.iter().position(|h| h.0 == e.pitch).map(|k| st.held.remove(k).1).unwrap_or(0) as u64;
                    put_note(st, &mut out, frame0, k * spread, e);
                    i += 1;
                    continue;
                }
                // the notes that start together
                st.chord.clear();
                st.chord.extend(incoming[i..].iter().take_while(|x| x.on && x.offset == e.offset).copied());
                i += st.chord.len();
                st.chord.sort_by_key(|x| x.pitch);
                let down = dir == 1 || (dir == 2 && st.step % 2 == 1);
                if down {
                    st.chord.reverse();
                }
                st.step = st.step.wrapping_add(1);
                let last = (st.chord.len() - 1).max(1) as f32;
                for k in 0..st.chord.len() {
                    let mut x = st.chord[k];
                    x.vel = ((x.vel as f32) * (1.0 + tilt * k as f32 / last)).round().clamp(1.0, 127.0) as u8;
                    st.held.retain(|h| h.0 != x.pitch);
                    st.held.push((x.pitch, k.min(255) as u8));
                    put_note(st, &mut out, frame0, k as u64 * spread, x);
                }
            }
        }
        "midi_repeat" => {
            // every held key plays again and again at Rate, each Gate long, each repeat a
            // little softer by Velocity Decay; letting go stops it
            let step = beats_to_frames(sync(g("rate")));
            let gate = ((step as f64) * (g("gate") as f64 / 100.0)).max(1.0) as u64;
            let decay = (g("decay") / 100.0).clamp(0.0, 1.0);
            hold_keys(st, &incoming, frame0, false);
            if st.held.is_empty() {
                st.next_step = None;
            }
            while let Some(at) = st.next_step {
                if at >= frame0 + n as u64 || st.held.is_empty() {
                    break;
                }
                let off = at.saturating_sub(frame0) as usize;
                let k = (1.0 - decay).powi(st.step.min(64) as i32);
                for &(pitch, vel) in &st.held {
                    let v = ((vel as f32) * k).round().clamp(1.0, 127.0) as u8;
                    let id = made_id(at, pitch);
                    out.push(Ev { offset: off, on: true, pitch, vel: v, id });
                    st.pending.push((at + gate, Ev { offset: 0, on: false, pitch, vel: 0, id }));
                }
                st.step += 1;
                st.next_step = Some(at + step);
            }
        }
        "midi_bounce" => {
            // each played note, then copies of it coming quicker and quicker and softer, like
            // a bouncing ball coming to rest (each one shorter than the gap before it)
            let first = sync(g("rate"));
            let times = || crate::fx5::bounce_times(first, g("bounces").round().max(1.0) as usize, (g("shrink") / 100.0) as f64);
            let decay = (g("decay") / 100.0).clamp(0.0, 1.0);
            let step = g("pitch").round() as i32;
            for e in incoming.iter() {
                out.push(*e);
                if !e.on {
                    continue;
                }
                let at0 = frame0 + e.offset as u64;
                let mut prev = 0.0;
                for (k, tb) in times().enumerate() {
                    let v = ((e.vel as f32) * (1.0 - decay).powi(k as i32 + 1)).round();
                    // (no copy there is no room for)
                    if v < 1.0 || st.pending.len() + 2 > st.pending.capacity() {
                        break;
                    }
                    let pitch = (e.pitch as i32 + step * (k as i32 + 1)).clamp(0, 127) as u8;
                    let on_at = at0 + beats_to_frames(tb);
                    let len = beats_to_frames(((tb - prev) * 0.8).max(1.0 / 128.0));
                    let id = made_id(on_at, pitch);
                    st.pending.push((on_at, Ev { offset: 0, on: true, pitch, vel: v as u8, id }));
                    st.pending.push((on_at + len, Ev { offset: 0, on: false, pitch, vel: 0, id }));
                    prev = tb;
                }
            }
        }
        "midi_humanize" => {
            // each note a little late (up to Timing) and a little louder or softer (up to
            // Velocity); its note-off moves with it so the note keeps its length
            let timing = g("timing").clamp(0.0, 255.0);
            let vr = g("velocity");
            for e in incoming.iter() {
                let mut x = *e;
                let ms = if e.on {
                    let ms = (rnd(st) * timing).round() as u8;
                    st.held.retain(|h| h.0 != e.pitch);
                    st.held.push((e.pitch, ms));
                    x.vel = ((e.vel as f32) + (rnd(st) * 2.0 - 1.0) * vr).round().clamp(1.0, 127.0) as u8;
                    ms
                } else {
                    st.held.iter().position(|h| h.0 == e.pitch).map(|k| st.held.remove(k).1).unwrap_or(0)
                };
                put_note(st, &mut out, frame0, (ms as f64 * 0.001 * sr as f64) as u64, x);
            }
        }
        "midi_chance" => {
            // each note plays with Chance (notes at least Always Above loud always play); a
            // note left out takes its note-off with it (any other note-off goes on: that of a
            // note down since before this effect came was kept here - #1502)
            let chance = g("chance") / 100.0;
            let keep = g("keep");
            for e in incoming.iter() {
                if e.on {
                    if (e.vel as f32) >= keep || rnd(st) < chance {
                        out.push(*e);
                    } else {
                        st.take_in(e.pitch, e.id);
                    }
                } else if st.give_back(e).is_none() {
                    out.push(*e);
                }
            }
        }
        "midi_latch" => {
            // notes keep sounding after the keys come up: until the next chord starts (all
            // keys had been let go), or - Toggle - until the same key is pressed again
            let toggle = g("mode") >= 0.5;
            for e in incoming.iter() {
                if e.on {
                    // (each latched note is let go with the id it sounded with - not the id of the
                    // key press that lets it go - so an instrument telling notes apart by id
                    // finds it)
                    let latched_id = |st: &mut MidiFxState, p: u8| st.latched.iter().position(|l| l.0 == p).map(|k| st.latched.remove(k).1).unwrap_or(0);
                    if toggle {
                        if let Some(k) = st.held.iter().position(|h| h.0 == e.pitch) {
                            st.held.remove(k);
                            let id = latched_id(st, e.pitch);
                            out.push(Ev { on: false, vel: 0, id, ..*e });
                        } else {
                            st.held.push((e.pitch, e.vel));
                            st.latched.push((e.pitch, e.id));
                            out.push(*e);
                        }
                        continue;
                    }
                    if st.down.is_empty() {
                        // (emptied in place: taking the list gave its memory away each chord - #645)
                        for k in 0..st.held.len() {
                            let p = st.held[k].0;
                            let id = latched_id(st, p);
                            out.push(Ev { offset: e.offset, on: false, pitch: p, vel: 0, id });
                        }
                        st.held.clear();
                    }
                    if !st.down.contains(&e.pitch) {
                        st.down.push(e.pitch);
                    }
                    if !st.held.iter().any(|h| h.0 == e.pitch) {
                        st.held.push((e.pitch, e.vel));
                        st.latched.push((e.pitch, e.id));
                        out.push(*e);
                    }
                } else {
                    st.down.retain(|p| *p != e.pitch);
                }
            }
        }
        "midi_random" => {
            // with some chance a played note moves up by a random number of steps; its
            // note-off follows it
            if st.map.len() < 128 {
                st.map = (0..128u8).collect();
            }
            let chance = g("chance") / 100.0;
            let choices = g("choices").round().max(1.0) as i32;
            let step = g("step").round().max(1.0) as i32;
            let alternate = g("mode") >= 0.5;
            let sign_mode = g("sign").round() as usize;
            for e in incoming.iter() {
                let mut ev = *e;
                if e.on {
                    // Random picks how far; Alternate goes one step further each time round
                    let amount = if alternate {
                        st.step = st.step % choices as usize + 1;
                        st.step as i32
                    } else {
                        ((rnd(st) * choices as f32) as i32).min(choices - 1) + 1
                    };
                    let sign = match sign_mode {
                        1 => -1,
                        2 if rnd(st) < 0.5 => { -1 },
                        _ => 1,
                    };
                    let moved = if rnd(st) < chance { amount * sign } else { 0 };
                    let to = (e.pitch as i32 + moved * step).clamp(0, 127) as u8;
                    // (`get`: a pitch past the table - from a damaged Set - can't panic here)
                    if let Some(m) = st.map.get_mut(e.pitch as usize) {
                        *m = to;
                    }
                    ev.pitch = to;
                } else {
                    ev.pitch = st.map.get(e.pitch as usize).copied().unwrap_or(e.pitch & 0x7F);
                }
                out.push(ev);
            }
        }
        "midi_arp" => {
            // held keys are swallowed and played back one at a time on the beat grid
            let retrig = g("retrig").round() as usize;
            // (Retrigger on Note: a new key starts the pattern over)
            hold_keys(st, &incoming, frame0, retrig == 1);
            if st.held.is_empty() {
                st.next_step = None;
                if let Some((pitch, id)) = st.sounding.take() {
                    out.push(Ev { offset: 0, on: false, pitch, vel: 0, id });
                }
            }
            let rate_b = sync(g("rate"));
            let rate = beats_to_frames(rate_b);
            let gate = ((rate as f64) * (g("gate") as f64 / 100.0)).max(1.0) as u64;
            let octaves = g("octaves").round().clamp(1.0, 8.0) as usize;
            let style = g("style") as usize;
            let played_vel = g("hold_vel") >= 0.5;
            let distance = if p.param("distance").is_some() { g("distance").round() as i32 } else { 12 };
            let decay = (g("decay") / 100.0).clamp(0.0, 1.0);
            let swing = (g("swing") / 100.0).clamp(0.0, 0.75) as f64;
            // steps in a beat, for Retrigger on Beat
            let per_beat = ((1.0 / rate_b).round() as usize).max(1);
            while let Some(at) = st.next_step {
                if at >= frame0 + n as u64 || st.held.is_empty() {
                    break;
                }
                let mut keys = std::mem::take(&mut st.arp_keys);
                keys.clear();
                keys.extend_from_slice(&st.held);
                if style != 4 {
                    keys.sort_by_key(|k| k.0);
                }
                let mut seq = std::mem::take(&mut st.arp_seq);
                seq.clear();
                for o in 0..octaves {
                    for k in &keys {
                        seq.push(((k.0 as i32 + o as i32 * distance).clamp(0, 127) as u8, k.1));
                    }
                }
                let len = seq.len();
                // where in the pattern: Retrigger on Beat starts it over on each beat
                let pos = if retrig == 2 { st.step % per_beat } else { st.step };
                let updown = |s: usize| {
                    let cycle = (len * 2).saturating_sub(2).max(1);
                    let s = s % cycle;
                    if s < len { s } else { cycle - s }
                };
                // outside in (0, last, 1, last-1 ...)
                let converge = |s: usize| {
                    let k = s % len;
                    if k.is_multiple_of(2) { k / 2 } else { len - 1 - k / 2 }
                };
                let idx = match style {
                    1 => len - 1 - pos % len,
                    2 => updown(pos),
                    3 => ((rnd(st) * len as f32) as usize).min(len - 1),
                    5 => len - 1 - updown(pos),
                    6 => converge(pos),
                    7 => converge(len - 1 - pos % len),
                    9 => {
                        // each note, then the top one (Pinky Up)
                        if len < 2 { 0 } else if pos % 2 == 1 { len - 1 } else { (pos / 2) % (len - 1) }
                    }
                    10 => {
                        // the bottom note, then each one above it (Thumb Up)
                        if len < 2 || pos % 2 == 0 { 0 } else { 1 + (pos / 2) % (len - 1) }
                    }
                    _ => pos % len,
                };
                let level = |v: u8| {
                    let v = if played_vel { v } else { 100 };
                    // Velocity Decay: each step of the pattern a little quieter
                    ((v as f32) * (1.0 - decay).powi((pos % len.max(1)) as i32)).round().clamp(1.0, 127.0) as u8
                };
                let off = at.saturating_sub(frame0) as usize;
                if let Some((prev, id)) = st.sounding.take() {
                    out.push(Ev { offset: off, on: false, pitch: prev, vel: 0, id });
                }
                // (a Gate over 100 % leaves the last step's note-off still waiting: a pitch starting
                // again ends its earlier note here, so that late note-off can't cut the new one)
                let end_waiting = |st: &mut MidiFxState, out: &mut Vec<Ev>, p: u8| {
                    st.pending.retain(|(_, e)| {
                        if e.on || e.pitch != p {
                            return true;
                        }
                        out.push(Ev { offset: off, ..*e });
                        false
                    });
                };
                if style == 8 {
                    // Chord: every note of the pattern at once, on each step
                    for (pitch, _) in &seq {
                        end_waiting(st, &mut out, *pitch);
                    }
                    for (pitch, vel) in &seq {
                        let id = made_id(at, *pitch);
                        out.push(Ev { offset: off, on: true, pitch: *pitch, vel: level(*vel), id });
                        st.pending.push((at + gate, Ev { offset: 0, on: false, pitch: *pitch, vel: 0, id }));
                    }
                } else {
                    let (pitch, vel) = seq[idx];
                    end_waiting(st, &mut out, pitch);
                    let id = made_id(at, pitch);
                    out.push(Ev { offset: off, on: true, pitch, vel: level(vel), id });
                    st.pending.push((at + gate, Ev { offset: 0, on: false, pitch, vel: 0, id }));
                    st.sounding = Some((pitch, id));
                }
                st.step += 1;
                st.arp_keys = keys;
                st.arp_seq = seq;
                // Swing: every second step a little late
                let sw = (rate as f64 * swing * 0.5) as u64;
                let next = if st.step % 2 == 1 { at + rate + sw } else { (at + rate).saturating_sub(sw) };
                st.next_step = Some(next.max(at + 1));
            }
        }
        _ => out.extend_from_slice(&incoming),
    }
    // scheduled notes that fall inside this chunk come out now
    let end = frame0 + n as u64;
    let mut i = 0;
    while i < st.pending.len() {
        if st.pending[i].0 < end {
            let (at, mut e) = st.pending.swap_remove(i);
            e.offset = at.saturating_sub(frame0) as usize;
            if !e.on && st.sounding == Some((e.pitch, e.id)) {
                st.sounding = None;
            }
            out.push(e);
        } else {
            i += 1;
        }
    }
    out.sort_unstable_by_key(|e| (e.offset, e.on));
    *evs = out;
    st.scratch = incoming;
}
/// Whether an audio track takes the sound card's input (its In is Ext. In).
pub fn ext_input(t: &Track) -> bool {
    t.kind == TrackKind::Audio && !t.is_group && (t.input.is_empty() || t.input == "Ext. In")
}

/// The input a track hears: channels 1 and 2 as a stereo pair (`ch` 0), or one channel on both
/// sides (`ch` 1 or 2).
pub fn input_channels(inp: &[Vec<f32>], ch: u8, n: usize) -> [[f32; CHUNK]; 2] {
    // (a block's worth in fixed arrays, not two new lists for every monitored track every
    // block - #20; past `n`, silence)
    let n = n.min(inp[0].len()).min(CHUNK);
    let (a, b) = match ch {
        1 => (0, 0),
        2 => (1, 1),
        _ => (0, 1),
    };
    let mut out = [[0.0f32; CHUNK]; 2];
    out[0][..n].copy_from_slice(&inp[a.min(inp.len() - 1)][..n]);
    out[1][..n].copy_from_slice(&inp[b.min(inp.len() - 1)][..n]);
    out
}

/// The clip a track is playing for its clip envelopes, where it is in itself and how long it has
/// played (for unlinked lanes): the launched Session clip at clip time `c0`, else the
/// Arrangement clip under `auto_beat` when the Arrangement plays the track. Not a deactivated one:
/// it plays nothing, and its envelopes and notes' expression move nothing either (#1508).
fn clip_env_at(t: &Track, playing: Option<PlayState>, c0: f64, auto_beat: Option<f64>) -> Option<(&Clip, f64, f64)> {
    if let Some(ps) = playing {
        let el = (c0 - ps.origin).max(0.0);
        // (one it played a moment ago may have moved to another row since)
        let its = |c: &&Clip| ps.clip == 0 || c.id == ps.clip;
        let c = t.slots.get(ps.slot).and_then(|c| c.as_ref()).filter(its).or_else(|| t.slots.iter().flatten().find(|c| ps.clip != 0 && c.id == ps.clip));
        c.filter(|c| c.active).map(|c| (c, clip_local(c, el), el))
    } else {
        let ab = auto_beat?;
        t.arrangement.iter().find(|a| a.clip.active && ab >= a.start && ab < a.start + a.len).map(|a| {
            let el = ab - a.start + a.offset;
            (&a.clip, clip_local(&a.clip, el), el)
        })
    }
}

/// Where the track with id `uid`, now at place `k`, was in the old list `old`: at its own place
/// when it is still there, else from a map of the old ids (`index`, made the first time one is
/// needed, then reused). A search of the whole list for every track after an insert or a
/// delete grew with the square of the track count, under the engine's lock (#338).
fn old_place<K: Eq + std::hash::Hash + Copy>(old: &[K], k: usize, uid: K, index: &mut Option<HashMap<K, usize>>) -> Option<usize> {
    if old.get(k) == Some(&uid) {
        return Some(k);
    }
    // (the first place of an id, as the search found)
    index
        .get_or_insert_with(|| {
            let mut m = HashMap::with_capacity(old.len());
            for (i, u) in old.iter().enumerate() {
                m.entry(*u).or_insert(i);
            }
            m
        })
        .get(&uid)
        .copied()
}

/// The entries of `map` whose key is in `alive` kept, the rest dropped: `alive` sorted once and
/// searched - a scan of it per entry made tracks x tracks comparisons on every sync, under the
/// engine's lock (#699).
fn keep_only<K: Ord + std::hash::Hash, V>(map: &mut HashMap<K, V>, alive: &mut [K]) {
    alive.sort_unstable();
    map.retain(|k, _| alive.binary_search(k).is_ok());
}

#[cfg(test)]
mod keep_only_tests {
    use super::*;
    use std::cell::Cell;

    thread_local!(static COMPARED: Cell<usize> = const { Cell::new(0) });

    /// A key that counts how often it is compared.
    #[derive(Debug, Clone, Copy)]
    struct Counted(u64);
    impl std::hash::Hash for Counted {
        fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
            self.0.hash(h);
        }
    }
    impl PartialEq for Counted {
        fn eq(&self, o: &Self) -> bool {
            COMPARED.with(|c| c.set(c.get() + 1));
            self.0 == o.0
        }
    }
    impl Eq for Counted {}
    impl PartialOrd for Counted {
        fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(o))
        }
    }
    impl Ord for Counted {
        fn cmp(&self, o: &Self) -> std::cmp::Ordering {
            COMPARED.with(|c| c.set(c.get() + 1));
            self.0.cmp(&o.0)
        }
    }

    /// A track inserted at the top of a long Set: every track after it is found at its old place
    /// through one map of the old ids, with comparisons that grow with the track count, not with
    /// its square (#338); a track still in its place is found there, and a new one isn't found.
    #[test]
    fn old_tracks_are_found_after_an_insert() {
        let n = 2_000u64;
        let old: Vec<Counted> = (0..n).map(Counted).collect();
        // the new order: a new track first, then the old ones
        let now: Vec<u64> = std::iter::once(n + 1).chain(0..n).collect();
        let mut index = None;
        COMPARED.with(|c| c.set(0));
        let found: Vec<Option<usize>> = now.iter().enumerate().map(|(k, u)| old_place(&old, k, Counted(*u), &mut index)).collect();
        let compared = COMPARED.with(|c| c.get());
        assert_eq!(found[0], None, "the new track has no old place");
        assert!(found[1..].iter().enumerate().all(|(i, f)| *f == Some(i)), "every old track at its old place");
        assert!(compared < 20_000, "{compared} comparisons for {n} tracks");
        // nothing moved: each at its own place, no map made
        let mut index = None;
        assert!((0..n).all(|k| old_place(&old, k as usize, Counted(k), &mut index) == Some(k as usize)));
        assert!(index.is_none(), "no map needed");
    }

    /// Dropping removed tracks after a sync keeps the live ones and grows with n log n, not
    /// with the square of the track count (#699).
    #[test]
    fn dropping_removed_tracks_compares_little() {
        let n = 2_000u64;
        let mut map: HashMap<Counted, u64> = (0..n).map(|k| (Counted(k), k)).collect();
        // every other track still there, in the Set's order (not sorted)
        let mut alive: Vec<Counted> = (0..n).rev().filter(|k| k % 2 == 0).map(Counted).collect();
        COMPARED.with(|c| c.set(0));
        keep_only(&mut map, &mut alive);
        let compared = COMPARED.with(|c| c.get());
        assert_eq!(map.len(), n as usize / 2);
        assert!(map.keys().all(|k| k.0 % 2 == 0), "the live ones kept");
        assert!(compared < 100_000, "{compared} comparisons for {n} tracks");
    }
}

/// Where a clip is on its own timeline, `el` beats after it started (looping clips wrap).
pub fn clip_local(c: &Clip, el: f64) -> f64 {
    crate::model::clip_pos(c, el)
}

/// One modulator's step (device `di` of the track): its value now - an LFO's wave (free, or
/// locked to the song position when synced and playing) or the level of the sound reaching it,
/// smoothed by Rise and Fall - times Depth, added to the mapped control's own setting (0..1 of
/// its range) and sent to that device. `song` is the song's position, where the bar lines are, and
/// `clock` the session clock, which stands elsewhere once the playhead has moved or looped.
#[allow(clippy::too_many_arguments)]
fn modulate(tr: &mut TrackRt, di: usize, t: &Track, n: usize, sr: f32, tempo: f64, playing: bool, (song, clock): (f64, f64), live: &[Ctl]) {
    let uid = tr.devs[di].uid;
    let Some(md) = t.devices.iter().find(|d| d.uid == uid) else { return };
    let get = |id: &str| md.info().and_then(|i| i.params.iter().position(|p| p.id == id)).and_then(|k| md.params.get(k).copied()).unwrap_or(0.0);
    let secs = n as f64 / sr.max(1.0) as f64;
    // what the MIDI modulators hear this block: the track's notes (after its MIDI effects)
    // (read from the track's own list, not copied into a new one every block - #20)
    let m = if matches!(md.kind.as_str(), "mod_expr" | "mod_envmidi" | "mod_shaper") {
        let d = &mut tr.devs[di];
        for &Ev { on, pitch, vel, .. } in &tr.events {
            if on {
                d.mod_src[0] = vel as f32 / 127.0;
                d.mod_src[4] = pitch as f32 / 127.0;
                d.mod_src[5] = chance_roll(clock + d.mod_held as f64 * 0.37, pitch);
                d.mod_held = d.mod_held.saturating_add(1);
                d.mod_stage = 1;
                if md.kind == "mod_shaper" && get("trigger") >= 0.5 {
                    d.mod_phase = 0.0;
                }
            } else {
                d.mod_held = d.mod_held.saturating_sub(1);
            }
        }
        for (_, m) in live {
            match m[0] & 0xF0 {
                0xB0 if m[1] == 1 => d.mod_src[1] = (m[2] & 0x7F) as f32 / 127.0,
                0xE0 => d.mod_src[2] = (((m[2] as u32 & 0x7F) << 7) | (m[1] as u32 & 0x7F)) as f32 / 16383.0,
                0xD0 => d.mod_src[3] = (m[1] & 0x7F) as f32 / 127.0,
                0xA0 => d.mod_src[3] = (m[2] & 0x7F) as f32 / 127.0,
                _ => {}
            }
        }
        let ms = |v: f32| (secs as f32) * 1000.0 / v.max(0.5);
        match md.kind.as_str() {
            "mod_expr" => {
                // the chosen input, spread between Min and Max, smoothed
                let v = d.mod_src[(get("input").round() as usize).min(5)];
                let target = (get("min") + (get("max") - get("min")) * v) / 100.0;
                let a = 1.0 - (-ms(get("rise"))).exp();
                d.mod_env += (target - d.mod_env) * a;
                d.mod_env * get("depth") / 100.0
            }
            "mod_envmidi" => {
                // attack, decay to sustain while a key is held, release when the last goes
                if d.mod_held == 0 && d.mod_stage != 0 {
                    d.mod_stage = 3;
                }
                let sus = get("sustain") / 100.0;
                match d.mod_stage {
                    1 => {
                        d.mod_env += ms(get("attack"));
                        if d.mod_env >= 1.0 {
                            d.mod_env = 1.0;
                            d.mod_stage = 2;
                        }
                    }
                    2 => d.mod_env = sus + (d.mod_env - sus) * (-ms(get("decay")) * 3.0).exp(),
                    3 => {
                        d.mod_env *= (-ms(get("release")) * 3.0).exp();
                        if d.mod_env < 1e-3 {
                            d.mod_env = 0.0;
                            d.mod_stage = 0;
                        }
                    }
                    _ => d.mod_env = 0.0,
                }
                let velk = get("vel") / 100.0;
                d.mod_env * (1.0 - velk + velk * d.mod_src[0]) * get("depth") / 100.0
            }
            _ => {
                // Shaper MIDI: its shape once per Rate, from the start of a note (Note) or
                // along with the song (Free)
                let (beats, shift) = d.mfx.bars.sync(get("sync_rate").round());
                if get("trigger") < 0.5 && playing {
                    // (a count-in's position is negative: the shape's place is in 0..1)
                    d.mod_phase = ((song + shift) / beats).rem_euclid(1.0);
                } else {
                    d.mod_phase += tempo / 60.0 / beats * secs;
                }
                crate::fx4::shaper_shape(get("shape").round() as usize, d.mod_phase.fract() as f32) * get("depth") / 100.0
            }
        }
    } else if md.kind == "mod_lfo" {
        let synced = get("sync") >= 0.5;
        let free = get("free_run") >= 0.5;
        let d = &mut tr.devs[di];
        let (beats, shift) = d.mfx.bars.sync(get("sync_rate").round());
        if !playing && !free {
            // stopped: the LFO holds where it is (Run When Stopped lets it swing on)
        } else if synced && playing {
            d.mod_phase = (song + shift) / beats;
        } else {
            let hz = if synced { tempo / 60.0 / beats } else { get("rate") as f64 };
            d.mod_phase += hz * secs;
        }
        let ph = d.mod_phase + get("phase") as f64 / 360.0;
        let raw = crate::fx4::lfo_wave(get("shape").round() as usize, ph, if md.params.len() > 7 { get("width") } else { 50.0 }, get("jitter"), get("steps"), get("offset"));
        let target = raw * get("depth") / 100.0;
        // Smooth: the output glides toward the wave (up to a fifth of a second behind)
        let smooth = get("smooth") / 100.0;
        if smooth > 0.0 {
            let a = 1.0 - (-(secs as f32) / (smooth * 0.2).max(1e-4)).exp();
            d.mod_env += (target - d.mod_env) * a;
            d.mod_env
        } else {
            d.mod_env = target;
            target
        }
    } else {
        // the envelope follower: the loudest sample of the block, made louder by Gain, rising
        // and falling at their own speeds
        let mut pk = 0.0f32;
        for c in tr.buf.iter().take(2) {
            for v in &c[..n.min(c.len())] {
                pk = pk.max(v.abs());
            }
        }
        let target = (pk * soundcraft_dsp::db_to_gain(get("gain"))).min(1.0);
        let d = &mut tr.devs[di];
        let ms = if target > d.mod_env { get("rise") } else { get("fall") }.max(0.5);
        let a = 1.0 - (-(secs as f32) * 1000.0 / ms).exp();
        d.mod_env += (target - d.mod_env) * a;
        d.mod_env * get("depth") / 100.0
    };
    tr.devs[di].mod_out = m;
    // (read in place, not cloned into a new list every block - #20)
    for k in 0..tr.devs[di].mod_targets.len() {
        let (tuid, tp) = tr.devs[di].mod_targets[k];
        if tuid == t.uid {
            // the track's own mixer: volume or pan, around the setting or automation in force
            // (`modulated`, where they are known)
            let sum = if tp == 0 { &mut tr.mod_vol } else { &mut tr.mod_pan };
            *sum = Some(sum.unwrap_or(0.0) + m);
            continue;
        }
        // (inside the track's racks too: put in one, a device was no longer moved - #1615)
        let Some(td) = t.device_deep(tuid) else { continue };
        let Some(pi) = td.info().and_then(|i| i.params.get(tp as usize)) else { continue };
        let after = find_dev_mut(&mut tr.devs[..=di], tuid).is_some();
        if let Some(dr) = find_dev_mut(&mut tr.devs, tuid) {
            // around the control's value in force: its automation this block, else its setting;
            // modulators on one control add up (#1069: each started from the setting, so a drawn
            // sweep wasn't heard and only the last modulator counted)
            // (one after the device moves it for the next block: the first one before it left that out,
            // and only the ones before were heard - #1878)
            let k = tr.mods.iter().position(|x| x.0 == tuid && x.1 == tp);
            let (early, late) = if after { (0.0, m) } else { (m, 0.0) };
            let waiting = if after { 0.0 } else { moved_after(&tr.mods_before, tuid, tp as usize) };
            let (base, sum) = match k {
                Some(k) => {
                    let x = &mut tr.mods[k];
                    (x.3, x.4) = (x.3 + early, x.4 + late);
                    (x.2, x.3 + x.4 + waiting)
                }
                None => {
                    let drawn = dr.automated.get(tp as usize / 64).is_some_and(|w| w >> (tp % 64) & 1 == 1);
                    let now = if drawn { dr.cache.get(tp as usize).copied() } else { td.params.get(tp as usize).copied() };
                    let base = pi.to_normalized(now.unwrap_or(pi.default));
                    // (within the room made for it: no memory is asked for here)
                    if tr.mods.len() < tr.mods.capacity() {
                        tr.mods.push((tuid, tp, base, early, late));
                    }
                    (base, m + waiting)
                }
            };
            let v = pi.from_normalized((base + sum).clamp(0.0, 1.0));
            dr.plugin.set_param(pi.id, v);
            if let Some(c) = dr.cache.get_mut(tp as usize) {
                *c = v;
            }
        }
    }
}

/// The session clock at the next launch step of `quant` beats at or after the playhead (`beat`,
/// the arrangement position; `clock`, the session clock there). "1 Bar", "2 Bars"... (4, 8, 16
/// and 32 beats) are the bar lines of the signature in force (`next_bars_at`), so they stay on the
/// bar in 3/4 or after a signature change; the smaller steps are the arrangement's beats too, not
/// the clock's, which stands elsewhere once the playhead was moved or has looped (#1326).
fn next_step_at(song: &Song, beat: f64, clock: f64, quant: f64) -> f64 {
    if quant <= 0.0 {
        return clock;
    }
    let bars = quant / 4.0;
    if bars >= 1.0 && bars.fract() == 0.0 {
        return next_bars_at(song, beat, clock, bars as i64);
    }
    let q = (beat / quant).ceil() * quant;
    // (just past a step is on it)
    let q = if beat - (q - quant) < 1e-9 { beat } else { q };
    clock + (before_loop_end(song, beat, q) - beat)
}

/// `at`, a place the playhead (at `pos`) comes to, or with the arrangement loop on the loop's
/// end when that comes first: past it is never reached, as the playhead wraps there.
fn before_loop_end(song: &Song, pos: f64, at: f64) -> f64 {
    let end = song.loop_start + song.loop_len;
    if song.loop_on && song.loop_len > 0.0 && pos < end - 1e-9 && at > end + 1e-9 { end } else { at }
}

/// The session clock at the first bar line at or after the playhead (`beat`, the arrangement
/// position, where the bars and the metronome are) whose bar number is a multiple of `bars`,
/// or at the loop's end when that comes first.
fn next_bars_at(song: &Song, beat: f64, clock: f64, bars: i64) -> f64 {
    let bars = bars.max(1);
    let pos = beat;
    // (before the Set's start too: taken as the start itself, a clip launched there began at once,
    // off the bars for good - #1216)
    let (mut idx, mut start, mut len) = song.bar_info(pos);
    if (start - pos).abs() >= 1e-9 && start < pos {
        idx += 1;
        start += len;
    }
    // (at most `bars` steps: 8 Bars is the longest choice)
    for _ in 0..bars {
        if idx.rem_euclid(bars) == 0 {
            break;
        }
        len = song.bar_info(start + 1e-7).2;
        idx += 1;
        start += len;
    }
    clock + (before_loop_end(song, pos, start) - pos)
}

/// A mixer control's value (`now`, dB or pan) with what the modulators mapped to it add this
/// block: around the setting or the automation in force, all of them together (#1069).
fn modulated(target: AutoTarget, t: &Track, now: f32, add: Option<f32>) -> f32 {
    let Some(add) = add else { return now };
    let base = if target == AutoTarget::Volume { (now + 70.0) / 76.0 } else { (now + 1.0) * 0.5 };
    target.denorm(t, (base + add).clamp(0.0, 1.0)).unwrap_or(now)
}

/// Arrangement automation of device controls: each drawn envelope sets its control to the
/// envelope's value at `beat` (and keeps the shown value in step).
fn apply_device_auto(devs: &mut [DevRt], lanes: &[AutoLane], beat: f64, elapsed: f64) {
    if lanes.is_empty() {
        return;
    }
    for d in devs.iter_mut() {
        // (a rack's chains and a kit's returns: their devices follow their envelopes too)
        for c in &mut d.chains {
            apply_device_auto(&mut c.devs, lanes, beat, elapsed);
        }
        for c in &mut d.returns {
            apply_device_auto(&mut c.devs, lanes, beat, elapsed);
        }
        for l in lanes.iter().filter(|l| matches!(l.target, AutoTarget::Device { dev, .. } if dev == d.uid)) {
            let AutoTarget::Device { dev: _, param } = l.target else { continue };
            let info = d.plugin.info();
            if let Some(pi) = info.params.get(param as usize) {
                let v = pi.from_normalized(l.value_in_clip(beat, elapsed));
                let (w, bit) = (param as usize / 64, 1 << (param % 64));
                if (d.driven[w] | d.automated[w]) & bit == 0
                    && let Some(r) = d.rest.get_mut(param as usize) {
                        *r = (d.plugin.param(pi.id).unwrap_or(pi.default), None);
                    }
                d.plugin.set_param(pi.id, v);
                d.automated[w] |= bit;
                if let Some(c) = d.cache.get_mut(param as usize) {
                    *c = v;
                }
            }
        }
    }
}

/// The device controls of one block: each of `lanes` (envelopes, the beat they are at, how long
/// their clip has played) moves its own, and a control one moved in the last block and none moves
/// now - the clip stopped or gave way to another, or playback stopped - goes back to where it is
/// set in `set`: it stayed where the envelope left it until the next edit, and jumped then (#1329).
/// While an export rings out (`ringing`) every control stays where the last block had it.
fn drive(devs: &mut [DevRt], set: &[Device], ringing: bool, lanes: [Option<(&[AutoLane], f64, f64)>; 2]) {
    if ringing {
        return;
    }
    fn each(devs: &mut [DevRt], f: &mut dyn FnMut(&mut DevRt)) {
        for d in devs.iter_mut() {
            f(d);
            for c in d.chains.iter_mut().chain(d.returns.iter_mut()) {
                each(&mut c.devs, f);
            }
        }
    }
    each(devs, &mut |d| d.driven = std::mem::take(&mut d.automated));
    for (l, beat, elapsed) in lanes.into_iter().flatten() {
        apply_device_auto(devs, l, beat, elapsed);
    }
    each(devs, &mut |d| {
        let (was, now) = (d.driven, d.automated);
        if was == now {
            return;
        }
        let model = crate::model::find_device_deep(set, d.uid);
        let info = d.plugin.info();
        for (i, pi) in info.params.iter().enumerate().take(256) {
            let of = |w: [u64; 4]| w[i / 64] >> (i % 64) & 1 == 1;
            let here = model.and_then(|m| m.params.get(i).copied());
            if of(now) || !of(was) {
                if of(now) && !of(was) && let Some(r) = d.rest.get_mut(i) {
                    r.1 = here;
                }
                continue;
            }
            // (a plug-in's own value, unless its knob was turned in the Set meanwhile)
            let Some(v) = d.rest.get(i).filter(|r| r.1 == here).map(|r| r.0).or(here) else { continue };
            d.plugin.set_param(pi.id, v);
            if let Some(c) = d.cache.get_mut(i) {
                *c = v;
            }
        }
    });
}

/// What a track's modulators moved in a block: a device's control (its id, the control's number), the
/// value it is moved around, and how far those before the device and those after it moved it.
type Moved = (u64, u8, f32, f32, f32);

/// How far the modulators after device `uid` moved its control `param` in the block `before`.
fn moved_after(before: &[Moved], uid: u64, param: usize) -> f32 {
    before.iter().find(|x| x.0 == uid && x.1 as usize == param).map_or(0.0, |x| x.4)
}

/// The device `uid` among `ds`, or in their racks' chains and kits' returns at any depth.
fn find_dev_mut(ds: &mut [DevRt], uid: u64) -> Option<&mut DevRt> {
    for d in ds.iter_mut() {
        if d.uid == uid {
            return Some(d);
        }
        for c in d.chains.iter_mut().chain(d.returns.iter_mut()) {
            if let Some(x) = find_dev_mut(&mut c.devs, uid) {
                return Some(x);
            }
        }
    }
    None
}

fn probe_update(d: &mut DevRt, buf: &[Vec<f32>], n: usize) {
    let mut pk = 0.0f32;
    for (k, c) in buf.iter().take(2).enumerate() {
        let mut ch = 0.0f32;
        for v in &c[..n] {
            ch = ch.max(v.abs());
        }
        d.peak_lr[k] = d.peak_lr[k].max(ch);
        pk = pk.max(ch);
    }
    // (a mono device: its one channel on both sides)
    if buf.len() == 1 {
        d.peak_lr[1] = d.peak_lr[1].max(d.peak_lr[0]);
    }
    d.peak = d.peak.max(pk);
    d.gr = d.gr.max(d.plugin.gain_reduction_db());
    d.points.clear();
    d.plugin.display_points(&mut d.points);
    if !d.scope.is_empty() {
        for i in 0..n {
            let v = (buf[0][i] + buf.get(1).map(|c| c[i]).unwrap_or(buf[0][i])) * 0.5;
            d.scope[d.scope_pos] = v;
            d.scope_pos = (d.scope_pos + 1) % SCOPE_LEN;
        }
    }
}

fn sample_lerp(ch: &[f32], pos: f64) -> f32 {
    let i = pos.floor();
    if i < 0.0 {
        return 0.0;
    }
    let i = i as usize;
    if i + 1 >= ch.len() {
        return ch.get(i).copied().unwrap_or(0.0);
    }
    let f = (pos - i as f64) as f32;
    ch[i] * (1.0 - f) + ch[i + 1] * f
}

/// When a session clip launched at `started_at` (beats) stops by itself: never for a looping
/// clip; else once its part from the start marker to its end has played.
fn clip_stops_at(clip: &Clip, started_at: f64) -> f64 {
    if clip.looping {
        return f64::INFINITY;
    }
    started_at + crate::model::once_len(clip)
}

/// The slot a clip's follow action goes to. `seed` picks among the clips of Any and Other: a well
/// mixed number (`mix32`) - made of the beat, which is whole, it was the same clip every time
/// (#1420).
fn follow_slot(track: &Track, current: usize, action: FollowAction, seed: u64) -> Option<usize> {
    // the clips a follow action can go to: deactivated ones are skipped, as they'd play
    // silence (#600); counted in place, no lists made on the audio thread
    let slots = || track.slots.iter().enumerate().filter_map(|(i, c)| c.as_ref().filter(|c| c.active).map(|_| i));
    let pick = |n: usize, it: &mut dyn Iterator<Item = usize>| it.nth(seed as usize % n.max(1));
    match action {
        FollowAction::None | FollowAction::Stop => None,
        FollowAction::PlayAgain => Some(current),
        FollowAction::First => slots().next(),
        FollowAction::Last => slots().next_back(),
        FollowAction::Next => slots().find(|i| *i > current).or_else(|| slots().next()),
        FollowAction::Previous => slots().rev().find(|i| *i < current).or_else(|| slots().next_back()),
        FollowAction::Any => pick(slots().count(), &mut slots()),
        FollowAction::Other => pick(slots().filter(|i| *i != current).count(), &mut slots().filter(|i| *i != current)),
        // (that row's clip, when it is there and switched on)
        FollowAction::Jump(k) => track.slots.get(k).and_then(|c| c.as_ref()).filter(|c| c.active).map(|_| k),
    }
}

impl Rt {
    pub fn new(song: &Song, sr: f32) -> Self {
        Self::build(song, sr, false)
    }

    /// An offline (bounce) engine: devices render offline instead of realtime.
    pub fn new_offline(song: &Song, sr: f32) -> Self {
        Self::build(song, sr, true)
    }

    fn build(song: &Song, sr: f32, offline: bool) -> Self {
        // (the cores looked up here, on the caller's side: the audio thread only reads them)
        perf::init();
        let mut rt = Self {
            trans_samples: 0.0,
            trans_secs: 0.0,
            trans_beat: f64::NAN,
            #[cfg(test)]
            last_transport: (0, 0.0),
            #[cfg(test)]
            last_bar: (0, 0, 0, 0.0),
            #[cfg(test)]
            fail_next: false,
            #[cfg(test)]
            fail_in_block: false,
            readout: Arc::new(Readout::default()),
            song: Arc::new(crate::model::grooved(song)),
            sr,
            playing: false,
            beat: 0.0,
            chase: true,
            follow: false,
            follower: None,
            followed: None,
            song_syncs: 0,
            rebuilds: 0,
            followed_syncs: 0,
            chase_pending: false,
            clock: 0.0,
            frame: 0,
            metronome: false,
            tracks: HashMap::new(),
            pool: None,
            live: Vec::with_capacity(64),
            live_midi: Vec::with_capacity(64),
            share_tracks: false,
            live_note_expr: Vec::new(),
            notes_sent: 0,
            cut_at_loop: None,
            midi_out: None,
            out_ports: vec![],
            clock_ports: vec![],
            clock_acc: 0.0,
            clock_running: false,
            click_env: 0.0,
            click_phase: 0.0,
            click_freq: 1000.0,
            follow_actions: true,
            click_sound: 0,
            click_div: 0.0,
            master_peak: [0.0; 2],
            preview: None,
            load: 0.0,
            ret_bus: vec![],
            ret_hold: vec![],
            ret_line: vec![],
            ret_tmp: vec![],
            ret_lines: vec![],
            master_buf: vec![vec![0.0; CHUNK]; 2],
            prev_master: vec![vec![0.0; CHUNK]; 2],
            input_fifo: None,
            in_buf: vec![vec![0.0; CHUNK]; 2],
            rec_on: false,
            takes: HashMap::new(),
            spare_chunks: Vec::with_capacity(TAKE_SPARES_MAX),
            spare_lists: Vec::with_capacity(TAKE_LISTS_MAX),
            rec_latency: 0.0,
            out_frames: 0,
            slot_rec: HashMap::new(),
            slot_rec_from: HashMap::new(),
            old_rate_takes: Vec::new(),
            prev_ret: vec![],
            sc_bus: HashMap::new(),
            route_taps: vec![],
            route_taps_on: vec![],
            route_in: vec![],
            route_in_on: vec![],
            midi_route: vec![],
            route_tmp: vec![vec![0.0; CHUNK]; 2],
            route_inc: vec![vec![0.0; CHUNK]; 2],
            wave_jobs: vec![],
            wave_here: vec![],
            block_plan: None,
            threads_here: 0,
            solo: Arc::new(None),
            blocks_shared: 0,
            pdc: Arc::new(Pdc::default()),
            pdc_key: Vec::with_capacity(64),
            lag_room: 0,
            delay_room: 0,
            pdc_pending: None,
            pdc_retired: Vec::with_capacity(PDC_RETIRED_MAX),
            mline: vec![],
            mpos: 0,
            cline: vec![],
            cpos: 0,
            qline: vec![],
            qpos: 0,
            pdc_total: 0,
            round_trip: 0,
            out: Vec::new(),
            cue_out: Vec::new(),
            sur_buf: vec![vec![0.0; CHUNK]; 6],
            sur_lag: (0..6).map(|_| (vec![], 0)).collect(),
            out6: Vec::new(),
            cue_buf: vec![vec![0.0; CHUNK]; 2],
            ext_send: vec![vec![0.0; CHUNK]; EXT_CH],
            ext_tmp: vec![vec![0.0; CHUNK]; 2],
            ext_out: Vec::new(),
            count_in_end: None,
            in_n: 0,
            out_later: std::collections::VecDeque::with_capacity(LATER_ROOM),
            passed: std::collections::VecDeque::with_capacity(PASSED_ROOM),
            started_from: 0.0,
            xfader: 0.5,
            ring_beat: None,
            click_vol: 1.0,
            offline,
            moves: vec![],
        };
        rt.sync(song);
        rt
    }

    /// Opens a hosted plug-in's own editor window (main/UI thread only).
    #[cfg(test)]
    pub fn open_editor(&mut self, uid: u64) -> Result<(), String> {
        match self.device_mut(uid) {
            Some(d) => d.plugin.open_editor(),
            None => Err("that device is not running".into()),
        }
    }

    /// For tests: puts `p` in as the running instance of device `uid` (a stand-in hosted plug-in);
    /// false when no such device runs.
    #[cfg(test)]
    pub(crate) fn put_plugin(&mut self, uid: u64, p: Box<dyn Plugin>) -> bool {
        match self.device_mut(uid) {
            Some(d) => {
                d.plugin = p;
                true
            }
            None => false,
        }
    }

    /// Whether device `uid` runs.
    pub fn runs(&mut self, uid: u64) -> bool {
        self.device_mut(uid).is_some()
    }

    /// A hosted plug-in's editor handle for the UI thread: the UI calls `idle` on it every frame
    /// while the instance itself keeps processing on the audio thread.
    pub fn editor_handle(&mut self, uid: u64) -> Option<Box<dyn soundcraft_dsp::PluginEditor>> {
        self.device_mut(uid)?.plugin.editor()
    }

    /// A running device by id, on any track: its own, or one in a rack's chain or a kit's return
    /// at any depth. (The editor and the meters looked only at a track's own devices, so a
    /// plug-in in a rack opened no editor and nothing in a chain was metered - #705.)
    fn device_mut(&mut self, uid: u64) -> Option<&mut DevRt> {
        self.tracks.values_mut().find_map(|tr| find_dev_mut(&mut tr.devs, uid))
    }

    /// What a hosted plug-in's patch is now, whichever its number.
    #[cfg(test)]
    pub fn hosted_state(&mut self, uid: u64) -> Option<Vec<u8>> {
        self.device_mut(uid)?.plugin.save_state()
    }

    /// A hosted plug-in's complete internal state (an opaque blob), when it runs with its patch
    /// number `no` (`Device::patch_no`): taken just before the Set is saved so it can be restored when
    /// the Set reopens. May allocate: never called in realtime.
    pub fn hosted_patch(&mut self, uid: u64, no: u32) -> Option<Vec<u8>> {
        self.device_mut(uid).filter(|d| d.patch_no == no)?.plugin.save_state()
    }

    /// Takes the UI's latest song: reuses running instruments/effects by device id, creates new
    /// ones, drops removed ones (on the calling thread) and pushes changed parameters.
    pub fn sync(&mut self, song: &Song) {
        let old = self.sync_with(song, Arc::new(crate::model::grooved(song)));
        drop(old);
        let_go_now();
    }

    /// `sync` with the engine's copy of the Set (`grooved`: the Set with its Groove Pool applied)
    /// made by the caller. `sync_song` makes it before taking the engine's lock and drops the copy
    /// this returns (the one it replaces) after letting go: copying or freeing a big Set no
    /// longer holds up the audio thread on every edit (it took 27 ms for the stress test's
    /// giant Set, while a knob drag syncs every frame).
    pub fn sync_with(&mut self, song: &Song, grooved: Arc<Song>) -> Arc<Song> {
        // (a removed plug-in closes its window here, which can switch the drawing context away
        // from AbleCraft's window: it is put back)
        let _keep = crate::glkeep::GlKeep::new();
        let sr = self.sr;
        let offline = self.offline;
        let mut alive = Vec::new();
        let mut changed = false;
        // (the Set the engine played until now: a playing clip is followed to its row in the
        // new one by its id)
        let old_song = self.song.clone();
        // (each track looked for at its own place first: a search per track grew with the
        // square of the track count, under the lock)
        let olds: Vec<&Track> = old_song.all_tracks().collect();
        // (and, once a track isn't at its old place - one inserted, deleted or moved above it -
        // by a map of the old ids made once: each later track searched the whole list - #338)
        let old_uids: Vec<u64> = olds.iter().map(|o| o.uid).collect();
        let mut old_index = None;
        let moved = take_moved(&mut self.tracks, song);
        MOVED.with(|m| *m.borrow_mut() = moved);
        let set_tuning = Arc::new(crate::model::song_tuning_table(song));
        for (k, t) in song.all_tracks().enumerate() {
            alive.push(t.uid);
            let tr = self.tracks.entry(t.uid).or_insert_with(|| {
                changed = true;
                TrackRt::new()
            });
            let played = instruments_of(&tr.devs, 0);
            tr.devs = sync_devices(std::mem::take(&mut tr.devs), &t.devices, sr, offline);
            silence_stopped(&mut tr.devs, true);
            // (another instrument, or one switched on: CC Control tells it everything it holds -
            // it sent only what changed since, which the new one never heard: #1070)
            if instruments_of(&tr.devs, 0) != played {
                forget_sent(&mut tr.devs);
            }
            tr.tuning = Some(crate::model::track_tuning_table(song, t).map_or_else(|| set_tuning.clone(), Arc::new));
            // a playing, waiting or resuming clip is followed to its row in the new Set by its id
            // (scenes inserted or deleted, an undo step): it plays on there - not the clip now in
            // its old row; one that is gone stops, its notes let go
            let old_t = old_place(&old_uids, k, t.uid, &mut old_index).map(|i| olds[i]);
            let id_at = |s: usize| old_t.and_then(|o| o.slots.get(s)).and_then(|c| c.as_ref()).map(|c| c.id);
            let row_of = |s: usize| id_at(s).and_then(|id| t.slots.iter().position(|c| c.as_ref().is_some_and(|c| c.id == id)));
            // an empty row followed through a scene insert or delete: by the scene's id
            let empty_row = |s: usize| {
                let sid = old_song.scenes.get(s)?.id;
                song.scenes.iter().position(|sc| sc.id == sid)
            };
            if let Some(ps) = tr.playing.filter(|ps| ps.clip != 0) {
                {
                    // (not found by its id: a copy with that id landed earlier in the Set and took
                    // it, so this one was renumbered - when its row still holds the same clip, it
                    // plays on there under its new id)
                    let same_here = || {
                        let old = old_t.and_then(|o| o.slots.get(ps.slot)).and_then(|c| c.as_ref())?;
                        let new = t.slots.get(ps.slot).and_then(|c| c.as_ref())?;
                        // (the same notes - pitches in order; their timing may carry the groove in
                        // the engine's copy - not only the same name and size)
                        let same_notes = old.notes.len() == new.notes.len() && old.notes.iter().zip(&new.notes).all(|(a, b)| a.pitch == b.pitch);
                        (old.name == new.name && old.length == new.length && same_notes && old.audio.as_ref().map(|a| &a.path) == new.audio.as_ref().map(|a| &a.path)).then_some(new.id)
                    };
                    let found = t.slots.iter().position(|c| c.as_ref().is_some_and(|c| c.id == ps.clip)).map(|ns| (ns, ps.clip)).or_else(|| same_here().map(|id| (ps.slot, id)));
                    match found {
                        Some((ns, clip)) => tr.playing = Some(PlayState { slot: ns, clip, ..ps }),
                        None => {
                            tr.playing = None;
                            tr.cut_notes(&mut Out { tx: self.midi_out.as_ref(), later: &mut self.out_later, now: self.frame, track: t.uid });
                        }
                    }
                }
            }
            // (a launch on an empty slot - a stop - keeps its place among the rows, followed by its
            // scene's id; its scene deleted, it stays a stop rather than launching whatever moved
            // into that row)
            if let Some((Pending::Launch(s), at)) = tr.queued {
                if id_at(s).is_some() {
                    tr.queued = row_of(s).map(|ns| (Pending::Launch(ns), at));
                } else {
                    tr.queued = Some(empty_row(s).map_or((Pending::Stop, at), |ns| (Pending::Launch(ns), at)));
                }
            }
            if let Some(s) = tr.resume
                && id_at(s).is_some() {
                    tr.resume = row_of(s);
                }
            // the slot being recorded into stays the same scene's (its scene deleted: no row, and
            // the take finds a free slot when it ends) - #1141
            if let Some(s) = self.slot_rec.get_mut(&t.uid)
                && *s < old_song.scenes.len() {
                    *s = empty_row(*s).unwrap_or(usize::MAX);
                }
            // a session clip that was deleted stops
            if let Some(ps) = tr.playing
                && t.slots.get(ps.slot).map(|s| s.is_none()).unwrap_or(true) {
                    tr.playing = None;
                    tr.cut_notes(&mut Out { tx: self.midi_out.as_ref(), later: &mut self.out_later, now: self.frame, track: t.uid });
                }
        }
        put_aside(MOVED.with(|m| std::mem::take(&mut *m.borrow_mut())).into_values());
        let before = self.tracks.len();
        // (a deleted track's devices are let go after the lock too - #970)
        alive.sort_unstable();
        for (uid, tr) in self.tracks.iter_mut() {
            if alive.binary_search(uid).is_err() {
                // (and its notes, pedal and bends on outside synths, which nothing would end any more)
                let mut out = Out { tx: self.midi_out.as_ref(), later: &mut self.out_later, now: self.frame, track: *uid };
                out.let_go(&mut tr.ext_on);
                for p in tr.ext_pedal.drain(..) {
                    out.to(p.2, p.0, [0xB0 | p.1, 64, 0]);
                }
                for o in &tr.expr_at {
                    out.expression_over(o);
                }
                put_aside(std::mem::take(&mut tr.devs));
            }
        }
        keep_only(&mut self.tracks, &mut alive);
        self.list_asks();
        if changed || self.tracks.len() != before {
            self.readout.tracks_gen.fetch_add(1, std::sync::atomic::Ordering::Release);
        }
        self.ret_bus.resize_with(song.returns.len(), || vec![vec![0.0; CHUNK]; 2]);
        self.ret_hold.resize_with(song.returns.len(), Vec::new);
        self.ret_tmp.resize_with(song.returns.len(), || vec![vec![0.0; CHUNK]; 2]);
        self.ret_line.resize_with(song.returns.len(), Lag::default);
        self.ret_lines.resize_with(song.returns.len(), Vec::new);
        self.ret_lines.iter_mut().for_each(|l| l.resize_with(song.returns.len(), Lag::default));
        // the delay lines get their whole room now, so moving Track Delay or a device's
        // latency changing while playing asks the audio thread for no memory (#572, #580):
        // with any Track Delay in the Set (a negative one delays every other track) every
        // track's and return's line can reach the whole range, plus Delay Compensation's
        // longest wait - worked out over the real routing (a path through nested groups or Audio
        // From adds up every chain on it - #583), with the sound card's round trip for the
        // External Audio Effect and Instrument (#584); the lines for Audio From, the master, the
        // rack chains, drum kits (#585), the sidechain keys and the click likewise. A latency
        // rising later asks the screen for more room first (`pdc_for`, #586). A Set with neither
        // reserves nothing.
        // (twice the longest: one that plays later, and one sooner that the rest waits for)
        let any_delay = song.all_tracks().any(|t| t.delay_ms != 0.0);
        self.delay_room = if any_delay { ((2.0 * MAX_TRACK_DELAY_MS) * self.sr / 1000.0).ceil() as usize } else { 0 };
        let need = self.delay_room + self.longest_wait(song);
        // (the room every line has, from here on: a track, chain or device new with this Set has none of
        // what an earlier, longer wait had the others given, and grew on the audio thread when a latency
        // rose to less than that - #1736)
        self.lag_room = 0;
        if need > 0 {
            self.reserve_lag_room(need + CHUNK);
            self.reserve_between_returns(song, need + CHUNK);
        }
        // routing room for every track, and a key buffer for every track listened to (#571)
        let nt = song.tracks.len();
        self.route_taps.resize_with(nt, || vec![vec![0.0; CHUNK]; 2]);
        self.route_in.resize_with(nt, || vec![vec![0.0; CHUNK]; 2]);
        self.route_taps_on.resize(nt, false);
        self.route_in_on.resize(nt, false);
        self.midi_route.resize_with(nt, || Vec::with_capacity(512));
        self.wave_jobs.reserve(nt.saturating_sub(self.wave_jobs.len()));
        self.wave_here.reserve(nt.saturating_sub(self.wave_here.len()));
        for u in sidechain_keys(song) {
            self.sc_bus.entry(u).or_insert_with(|| vec![vec![0.0; CHUNK]; 2]);
        }
        // the output buffers given room for the largest callback block there is likely to be
        // (and 5.1's when Main Out is 5.1), here: grown or let go in `render` they asked for or
        // freed memory on the audio thread (#909)
        let frames = OUT_ROOM.max(self.out_frames);
        for (b, ch) in [(&mut self.out, 2), (&mut self.cue_out, 2), (&mut self.ext_out, EXT_CH)] {
            b.reserve((frames * ch).saturating_sub(b.len()));
        }
        if song.surround {
            self.out6.reserve((frames * 6).saturating_sub(self.out6.len()));
        }
        // clips with a Groove Pool groove play their grooved notes
        let old = std::mem::replace(&mut self.song, grooved);
        self.plan_for(song);
        // (a sidechain no device listens to any more lets its buffer go here, not in the audio
        // callback - #909)
        if let Some(bp) = self.block_plan.clone() {
            self.sc_bus.retain(|k, _| bp.sc_wanted.contains(k));
        }
        // who plays while something is soloed (#756, #757)
        // (no list of returns with none soloed: told by all of them being heard, a Set's only return soloed
        // counted as none, and was fed nothing)
        let (heard, mut rets) = song.solo_heard();
        if !song.returns.iter().any(|r| r.solo) {
            rets.clear();
        }
        self.solo = Arc::new((heard.iter().chain(rets.iter()).any(|h| !h)).then_some((heard, rets)));
        // (the sidechain keys' waits with the devices as they stand now: the same waits in
        // another order leave Delay Compensation's key as it was - #1057)
        let p = self.pdc.clone();
        self.key_lags(song, &p);
        old
    }

    /// Each sidechained device's key waits from when its key track is done until the sound
    /// reaches the device (its track's input plus the devices before it), by the waits `p`.
    /// (devices in rack chains too: a chain starts where its rack does - #579; and in a kit's
    /// return chains, which got no lag at all. Inside a chain a device holds the sound up as the
    /// chains count it - an External Audio Effect's round trip isn't in it - so a keyed effect
    /// after one got its key late - #763)
    fn key_lags(&mut self, song: &Song, p: &Pdc) {
        let on = song.delay_comp;
        let (sr, trip) = (self.sr, self.round_trip);
        // (`trip`: the round trip on the track itself; None inside a chain; the key track
        // found by walking the tracks - no map is made here - #706)
        fn lags(devs: &mut [DevRt], mut at: usize, on: bool, tracks: &[crate::model::Track], done: &[usize], sr: f32, trip: Option<usize>) {
            for d in devs.iter_mut() {
                d.sc_lag = match d.sc_src.and_then(|src| tracks.iter().position(|t| t.uid == src)) {
                    // (with Delay Compensation off too: the devices count for nothing then, the
                    // tracks that play sooner still do)
                    Some(s) => at.saturating_sub(done.get(s).copied().unwrap_or(0)),
                    None => 0,
                };
                for c in d.chains.iter_mut() {
                    lags(&mut c.devs, at, on, tracks, done, sr, None);
                }
                // (a kit's returns are fed once its slowest pad's effects are done - #1224)
                let fed = at + if on && !d.returns.is_empty() { kit_latency(d, sr).0 } else { 0 };
                for c in d.returns.iter_mut() {
                    lags(&mut c.devs, fed, on, tracks, done, sr, None);
                }
                at += match (on, trip) {
                    (false, _) => 0,
                    (true, None) => inner_latency(d, sr),
                    (true, Some(t)) => dev_latency(d, sr, t),
                };
            }
        }
        // (each track from when its input is ready, the returns and - from when its sum is
        // ready - Main: a keyed effect there kept no lag and ducked before its key - #762)
        for (i, t) in song.tracks.iter().enumerate() {
            if let Some(tr) = self.tracks.get_mut(&t.uid) {
                lags(&mut tr.devs, p.ready.get(i).copied().unwrap_or(0), on, &song.tracks, &p.done, sr, Some(trip));
            }
        }
        for r in &song.returns {
            if let Some(tr) = self.tracks.get_mut(&r.uid) {
                lags(&mut tr.devs, p.ret_ready, on, &song.tracks, &p.done, sr, Some(trip));
            }
        }
        if let Some(tr) = self.tracks.get_mut(&song.master.uid) {
            lags(&mut tr.devs, p.ret_ready + p.before_returns, on, &song.tracks, &p.done, sr, Some(trip));
        }
    }

    /// How many threads the routing plan is made for: the same answer for `plan_for` and the
    /// audio callback. `sync_with` left out the `par::inside` check `render_chunk` made, so
    /// inside a parallel render every sync's plan was thrown away and made again in the
    /// callback (#735).
    fn plan_threads(&self) -> usize {
        if self.threads_here > 0 && !crate::par::inside() { self.threads_here.min(64) } else { perf::threads() }
    }

    /// The routing plan for `song` and its Delay Compensation, worked out here, on the caller's
    /// thread, not in the audio callback; the one in use is kept when the routing is the same (a
    /// knob drag hands the Set over every frame), so Delay Compensation isn't worked out again
    /// either. A new routing has its Delay Compensation worked out here too, ready for `pdc_for`
    /// (#593).
    fn plan_for(&mut self, song: &Song) {
        let fresh = BlockPlan::new(song, self.plan_threads());
        let bp = match self.block_plan.take() {
            Some(b) if b.same_routing(&fresh) => b,
            _ => Arc::new(fresh),
        };
        self.block_plan = Some(bp.clone());
        let mut key = std::mem::take(&mut self.pdc_key);
        self.pdc_key_into(song, &bp, &mut key);
        if key != self.pdc.key && self.pdc_pending.as_ref().is_none_or(|p| p.key != key) {
            self.pdc_pending = Some(Arc::new(pdc_for_key(song, &bp, key.clone())));
        }
        self.pdc_key = key;
    }

    /// On the screen's thread, under the lock, when the audio thread asked (`pdc_want`,
    /// `pdc_retired`): Delay Compensation's waits for the key the devices give now, worked out
    /// and wrapped ready for the audio thread to take, and the waits it replaced let go of here
    /// (#706).
    pub(crate) fn serve_pdc(&mut self) {
        if self.readout.pdc_retired.swap(false, Relaxed) {
            self.pdc_retired.clear();
        }
        if !self.readout.pdc_want.swap(false, Relaxed) {
            return;
        }
        let Some(bp) = self.block_plan.clone() else { return };
        let mut key = Vec::new();
        self.pdc_key_into(&self.song, &bp, &mut key);
        if key != self.pdc.key && self.pdc_pending.as_ref().is_none_or(|p| p.key != key) {
            self.pdc_pending = Some(Arc::new(pdc_for_key(&self.song, &bp, key)));
        }
    }

    /// Delay Compensation's longest wait for `song` with the devices as they are now (samples):
    /// worked out over its routing (and the sound card's round trip); never less than twice the
    /// slowest chain, as before.
    fn longest_wait(&self, song: &Song) -> usize {
        let (sr, trip) = (self.sr, self.round_trip);
        let lat = |uid: u64| self.tracks.get(&uid).map_or(0, |tr| chain_devs_latency(&tr.devs, sr, trip));
        let lt: Vec<usize> = song.tracks.iter().map(|t| lat(t.uid)).collect();
        let lr: Vec<usize> = song.returns.iter().map(|t| lat(t.uid)).collect();
        let plan = crate::model::routing_plan(song);
        let lead = |ts: &[Track]| ts.iter().map(|t| delay_samples(t, sr).1).collect::<Vec<_>>();
        let p = pdc_compute(song, &plan, plan.is_plain(), &lt, &lr, lat(song.master.uid), &lead(&song.tracks), &lead(&song.returns), &song.returns.iter().enumerate().map(|(r, t)| feeds(r, t)).collect::<Vec<_>>());
        let slowest = self.tracks.values().map(|tr| chain_devs_latency(&tr.devs, sr, trip)).max().unwrap_or(0);
        p.total.max(2 * slowest)
    }

    /// Gives every delay line at least `room` samples (the tracks', the master's and the
    /// click's, rack chains', drum kits' and sidechain keys'), here - not on the audio thread.
    pub(crate) fn reserve_lag_room(&mut self, room: usize) {
        fn reserve_devs(devs: &mut [DevRt], room: usize) {
            for d in devs.iter_mut() {
                if d.sc_src.is_some() {
                    reserve_line(&mut d.sc_line, room);
                }
                for c in d.chains.iter_mut().chain(d.returns.iter_mut()) {
                    reserve_line(&mut c.lag, room);
                    reserve_devs(&mut c.devs, room);
                }
                // a drum kit with pad effects: its plain pads, its pads' sum and each pad played
                // on its own (#585)
                if d.kind == "drum_kit" {
                    d.kit_lag.resize_with(d.kit_sep.len() + 2, || (vec![], 0));
                    for (line, _) in d.kit_lag.iter_mut() {
                        reserve_line(line, room);
                    }
                }
            }
        }
        for tr in self.tracks.values_mut() {
            reserve_line(&mut tr.dline, room);
            reserve_line(&mut tr.pline, room);
            reserve_line(&mut tr.tline, room);
            reserve_line(&mut tr.cueline, room);
            reserve_devs(&mut tr.devs, room);
            // (the sends' wait, the cue's and Main Out 5.1's too - #592)
            tr.sline.reserve(room.saturating_sub(tr.sline.len()));
        }
        reserve_line(&mut self.mline, room);
        reserve_line(&mut self.qline, room);
        for (line, _) in self.sur_lag.iter_mut() {
            reserve_line(line, room);
        }
        self.cline.reserve(room.saturating_sub(self.cline.len()));
        let song = self.song.clone();
        self.reserve_between_returns(&song, room);
        self.lag_room = self.lag_room.max(room);
    }

    /// `reserve_lag_room` for the lines between the returns: only where one of `song`'s sends on to
    /// another.
    fn reserve_between_returns(&mut self, song: &Song, room: usize) {
        for (r, t) in song.returns.iter().enumerate() {
            let to = feeds(r, t);
            for k in (r + 1..song.returns.len().min(usize::BITS as usize)).filter(|k| to >> k & 1 == 1) {
                for (line, _) in self.ret_lines.get_mut(r).and_then(|l| l.get_mut(k)).into_iter().chain(self.ret_line.get_mut(k)) {
                    reserve_line(line, room);
                }
            }
        }
    }

    /// The devices on track `uid` that the engine plays as instruments (from the loaded device
    /// itself: a hosted plug-in counts even when its description isn't known to the Set).
    pub fn instrument_uids(&self, uid: u64) -> Vec<u64> {
        self.tracks.get(&uid).map(|t| t.devs.iter().filter(|d| d.instrument).map(|d| d.uid).collect()).unwrap_or_default()
    }

    /// Reads (and resets the peak/GR holds of) one device's analysis data.
    pub fn probe(&mut self, track: u64, dev: u64) -> Option<Probe> {
        let d = find_dev_mut(&mut self.tracks.get_mut(&track)?.devs, dev)?;
        let mut scope = Vec::with_capacity(d.scope.len());
        if !d.scope.is_empty() {
            scope.extend_from_slice(&d.scope[d.scope_pos..]);
            scope.extend_from_slice(&d.scope[..d.scope_pos]);
        }
        let p = Probe { scope, gr: d.gr, peak: d.peak, peak_lr: d.peak_lr, modv: d.mod_out, notes: d.mfx.log.clone(), held: d.mfx.down.clone(), chain: d.hit_chain, chain_hits: d.hits, points: d.points.clone() };
        d.gr = 0.0;
        d.peak = 0.0;
        d.peak_lr = [0.0; 2];
        Some(p)
    }

    fn quantized(&self, quant: f64) -> f64 {
        next_step_at(&self.song, self.beat, self.clock, quant)
    }

    /// Arms a session slot take on track `uid`: it records from the next launch quantization
    /// step (at once when the transport was stopped and starts now).
    pub fn begin_slot_rec(&mut self, uid: u64, slot: usize, just_started: bool) {
        let at = if just_started || self.start_if_stopped() { self.started_from } else { self.quantized(self.song.quant) };
        self.takes.remove(&uid);
        self.slot_rec.insert(uid, slot);
        self.slot_rec_from.insert(uid, at);
    }

    /// When what is launched now with quantization `quant` starts: at the next step, or with the
    /// transport, which it starts when it was stopped.
    fn launch_step(&mut self, quant: f64) -> Step {
        if self.start_if_stopped() { (self.started_from, None) } else { (self.quantized(quant), Some(quant)) }
    }

    /// When what is stopped now with quantization `quant` stops.
    fn stop_step(&self, quant: f64) -> Step {
        if self.playing { (self.quantized(quant), Some(quant)) } else { (self.clock, None) }
    }

    /// Starts the transport for a clip or scene launch. Returns true when it was stopped,
    /// in which case the launch happens at once instead of waiting for the next step.
    fn start_if_stopped(&mut self) -> bool {
        if self.playing {
            return false;
        }
        self.play();
        true
    }

    /// Whether launching the clip in `slot` of track `uid` stops it: one in Toggle mode that
    /// plays or waits to.
    pub fn toggles_off(&self, uid: u64, slot: usize) -> bool {
        let clip = self.song.tracks.iter().find(|t| t.uid == uid).and_then(|t| t.slots.get(slot)).and_then(Option::as_ref);
        clip.is_some_and(|c| c.launch_mode == LaunchMode::Toggle)
            && self.tracks.get(&uid).is_some_and(|t| {
                t.playing.is_some_and(|p| p.slot == slot) || matches!(t.queued, Some((Pending::Launch(s), _)) if s == slot)
            })
    }

    pub fn launch(&mut self, uid: u64, slot: usize) {
        self.launch_clip(uid, slot);
    }

    /// Launches the clip in `slot` of track `uid`, or stops the track from an empty slot. False when
    /// the clip is deactivated: nothing happens then.
    fn launch_clip(&mut self, uid: u64, slot: usize) -> bool {
        let clip = self.song.tracks.iter().find(|t| t.uid == uid).and_then(|t| t.slots.get(slot)).and_then(Option::as_ref);
        // a deactivated clip can't be launched
        if clip.is_some_and(|c| !c.active) {
            return false;
        }
        let quant = clip.and_then(|c| c.launch_quant).unwrap_or(self.song.quant);
        if self.toggles_off(uid, slot) {
            let when = self.stop_step(quant);
            if let Some(t) = self.tracks.get_mut(&uid) {
                t.repeat_held = false;
                t.queue(Some(Pending::Stop), when);
                t.arr_off = true;
            }
            return true;
        }
        let when = self.launch_step(quant);
        if let Some(t) = self.tracks.get_mut(&uid) {
            t.repeat_held = false;
            t.queue(Some(Pending::Launch(slot)), when);
        }
        true
    }

    /// `launch` by a button held down (`stop_held` as it is let go); false when nothing was launched,
    /// so there is nothing to let go of either: what plays on the track plays on (#1585).
    pub fn launch_held(&mut self, uid: u64, slot: usize) -> bool {
        if !self.launch_clip(uid, slot) {
            return false;
        }
        let repeats = self.song.tracks.iter().find(|t| t.uid == uid)
            .and_then(|t| t.slots.get(slot)).and_then(Option::as_ref)
            .is_some_and(|c| c.launch_mode == LaunchMode::Repeat);
        if let Some(t) = self.tracks.get_mut(&uid) {
            t.repeat_held = repeats;
        }
        true
    }

    pub fn stop_held(&mut self, uid: u64) {
        if let Some(t) = self.tracks.get_mut(&uid) {
            t.repeat_held = false;
        }
        self.stop_track(uid);
    }

    pub fn stop_track(&mut self, uid: u64) {
        let when = self.stop_step(self.song.quant);
        if let Some(t) = self.tracks.get_mut(&uid) {
            t.repeat_held = false;
            // stopping the track also forgets a clip kept ready from the last transport stop
            t.resume = None;
            if t.playing.is_some() || t.queued.is_some() {
                t.queue(Some(Pending::Stop), when);
            }
            t.arr_off = true;
        }
    }

    pub fn launch_scene(&mut self, scene: usize) {
        let song = self.song.clone();
        // (the screen hands the scene's tempo over first, outside the lock: the copy here - the
        // whole Set, under the lock - is only for a caller that didn't - #23)
        if let Some(Some(tempo)) = song.scenes.get(scene).map(|s| s.tempo)
            && song.tempo != tempo {
            let mut s = (*song).clone();
            s.tempo = tempo;
            // (the routing plan stays: a tempo doesn't change it)
            self.song = Arc::new(s);
        }
        let when = self.launch_step(song.quant);
        self.queue_row(song.tracks.iter(), scene, when);
    }

    /// Row `scene` queued for `when` on `tracks`: each one's clip there launches, and one playing
    /// with nothing there (a deactivated clip counts as empty, as in `launch`) stops, unless
    /// that slot has no Stop button.
    fn queue_row<'a>(&mut self, tracks: impl Iterator<Item = &'a Track>, scene: usize, when: Step) {
        for t in tracks {
            if let Some(tr) = self.tracks.get_mut(&t.uid) {
                tr.repeat_held = false;
                if t.slots.get(scene).is_some_and(|c| c.as_ref().is_some_and(|c| c.active)) {
                    tr.queue(Some(Pending::Launch(scene)), when);
                } else if !t.no_stop.get(scene).copied().unwrap_or(false) {
                    // (a clip only waiting to start doesn't: it came in with the new row - #1054)
                    tr.queue(tr.playing.map(|_| Pending::Stop), when);
                }
            }
        }
    }

    /// Launches row `scene` on the tracks `uids` only (a group's slot launch button): their
    /// clips in that row start, the ones playing with nothing there stop.
    pub fn launch_row(&mut self, scene: usize, uids: &[u64]) {
        let song = self.song.clone();
        let when = self.launch_step(song.quant);
        self.queue_row(song.tracks.iter().filter(|t| uids.contains(&t.uid)), scene, when);
    }

    pub fn stop_all_clips(&mut self) {
        let when = self.stop_step(self.song.quant);
        for tr in self.tracks.values_mut() {
            // (a clip waiting to start doesn't, and none is kept ready for the next Play -
            // #1055)
            tr.queue(tr.playing.map(|_| Pending::Stop), when);
            tr.resume = None;
            tr.repeat_held = false;
            tr.arr_off = true;
        }
    }

    pub fn back_to_arrangement(&mut self) {
        // (each in its own name, so its note-offs come after its notes still waiting - #1750)
        for (uid, tr) in self.tracks.iter_mut() {
            tr.hand_back(self.playing, &mut Out { tx: self.midi_out.as_ref(), later: &mut self.out_later, now: self.frame, track: *uid });
        }
    }

    /// One track goes back to playing the arrangement (its session clip stops).
    pub fn back_to_arrangement_track(&mut self, uid: u64) {
        if let Some(tr) = self.tracks.get_mut(&uid) {
            tr.hand_back(self.playing, &mut Out { tx: self.midi_out.as_ref(), later: &mut self.out_later, now: self.frame, track: uid });
        }
    }

    /// Starts the transport. The session clock restarts in step with the song position, so
    /// launch quantization lands on the same bar lines as the metronome and the bar counter.
    pub fn play(&mut self) {
        if !self.playing {
            self.passed.clear();
            self.clock = self.beat;
            // (clips started with the transport begin here, not with the wait below: they began
            // at once, out of step with the other copies - #1217)
            self.started_from = self.clock;
            // Network Sync: other copies play - start in step with them within the bar
            // (waiting up to a bar, or skipping a little when they are only just ahead)
            if let Some((sp, q)) = self.readout.session_phase() {
                let mut wait = (self.clock.rem_euclid(q) - sp).rem_euclid(q);
                if wait > q - 0.25 {
                    wait -= q;
                }
                self.beat -= wait;
                self.clock -= wait;
            }
            self.chase_pending = true;
            // the session clips kept ready at the last stop start again from their beginning
            let at = self.started_from;
            let song = self.song.clone();
            for (uid, tr) in self.tracks.iter_mut() {
                if let Some(s) = tr.resume.take() {
                    // (not one deactivated meanwhile: `launch` wouldn't start it either)
                    let c = song.all_tracks().find(|t| t.uid == *uid).and_then(|t| t.slots.get(s)).and_then(|c| c.as_ref());
                    if tr.playing.is_none() && tr.queued.is_none() && c.is_some_and(|c| c.active) {
                        let clip = c.map_or(0, |c| c.id);
                        tr.playing = Some(PlayState { slot: s, origin: at, started_at: at, clip });
                        tr.arr_off = true;
                    }
                }
            }
        }
        self.playing = true;
    }

    /// Moves the arrangement position; while playing, notes already sounding there are chased, and
    /// the launches, stops and slot takes still waiting for their step wait for the first one from
    /// there: they came after as many beats as before, off the bars from then on (#1511).
    pub fn locate(&mut self, beat: f64) {
        self.beat = beat;
        self.count_in_end = None;
        if self.playing {
            self.chase_pending = true;
            let (song, clock) = (self.song.clone(), self.clock);
            let step = |quant: f64| next_step_at(&song, beat, clock, quant);
            for tr in self.tracks.values_mut() {
                if let (Some((_, at)), Some(quant)) = (tr.queued.as_mut(), tr.queued_quant)
                    && *at > clock + 1e-9 {
                        *at = step(quant);
                    }
            }
            for at in self.slot_rec_from.values_mut().filter(|at| **at > clock + 1e-9) {
                *at = step(song.quant);
            }
            // (a session clip plays on from where it is: its notes stay)
            for tr in self.tracks.values_mut().filter(|tr| tr.playing.is_none()) {
                for h in tr.held.iter_mut() {
                    h.1 = 0.0;
                }
            }
        }
    }

    pub fn stop(&mut self) {
        self.playing = false;
        // (a count-in stopped halfway is over: the next Play from before its end clicked on)
        self.count_in_end = None;
        self.passed.clear();
        for tr in self.tracks.values_mut() {
            // (what plays on from here starts from its beat, at the tempo it has then - #1504)
            tr.aud.clear();
            tr.held.clear();
            tr.owed.clear();
            // (the instruments let every note go below: the live notes held and their expression
            // go too, so no stale entry holds a later note-off back)
            tr.live_held.clear();
            tr.live_expr.clear();
            tr.routed.clear();
            // a playing (or about to start) session clip stays ready for the next Play - but what
            // was already queued for it wins: a queued Stop (the track's Stop button, a scene
            // launch, a Stop follow action) keeps nothing ready, and a launch queued for another
            // slot is the one kept, not the clip it was about to replace (#801)
            tr.resume = match tr.queued {
                Some((Pending::Stop, _)) => None,
                Some((Pending::Launch(s), _)) => Some(s),
                None => tr.playing.map(|p| p.slot).or(tr.resume),
            };
            tr.queued = None;
            tr.playing = None;
            tr.repeat_held = false;
            for d in &mut tr.devs {
                d.notes_off();
            }
        }
        self.release_midi_out(false);
        self.stop_clock();
    }

    /// Tells the hardware following the MIDI clock to stop, now: with the output closed or the
    /// engine about to be replaced no block runs that would (#1333, #1336).
    fn stop_clock(&mut self) {
        // (what waited to go out is not sent any more, but for a Stop)
        for _ in 0..self.out_later.len() {
            let Some((due, track, m)) = self.out_later.pop_front() else { break };
            if m.1[0] < 0xF0 {
                self.out_later.push_back((due, track, m));
            } else if m.1[0] == craft_midi::sync::STOP && !self.clock_running
                && let Some(tx) = self.midi_out.as_ref() {
                    let _ = tx.try_send(m);
                }
        }
        if std::mem::take(&mut self.clock_running)
            && let Some(tx) = self.midi_out.as_ref() {
                for &p in &self.clock_ports {
                    let _ = tx.try_send((p, [craft_midi::sync::STOP, 0, 0]));
                }
            }
    }

    /// The output ports that send MIDI clock. While the clock runs, one that leaves is told to
    /// stop, and one that joins where the playhead is and to go on, as the others were (#1336).
    pub fn set_clock_ports(&mut self, ports: Vec<usize>) {
        let old = std::mem::replace(&mut self.clock_ports, ports);
        if !self.clock_running {
            return;
        }
        let (spp, passed) = self.clock_place();
        let mut out = Out { tx: self.midi_out.as_ref(), later: &mut self.out_later, now: self.frame, track: 0 };
        for &p in old.iter().filter(|p| !self.clock_ports.contains(p)) {
            out.later.retain(|(_, _, m)| m.0 != p || m.1[0] < 0xF0);
            out.to(0, p, [craft_midi::sync::STOP, 0, 0]);
        }
        // (the ticks since that sixteenth with it: the next one comes with the others')
        for &p in self.clock_ports.iter().filter(|p| !old.contains(p)) {
            let ticks = std::iter::repeat_n([craft_midi::sync::CLOCK, 0, 0], passed as usize);
            for m in [craft_midi::sync::song_position(spp), [craft_midi::sync::CONTINUE, 0, 0]].into_iter().chain(ticks) {
                out.to(self.pdc_total, p, m);
            }
        }
    }

    /// A new list of MIDI output ports: the ports sending clock are the same ones, by name,
    /// wherever they are in it now.
    pub fn set_out_ports(&mut self, ports: Vec<String>) {
        let old = std::mem::replace(&mut self.out_ports, ports);
        let now = |p: usize| old.get(p).and_then(|n| self.out_ports.iter().position(|x| x == n));
        self.clock_ports = self.clock_ports.iter().filter_map(|&p| now(p)).collect();
        // (and what still waits to go out goes to the same ports)
        self.out_later.retain_mut(|(_, _, m)| now(m.0).map(|p| m.0 = p).is_some());
    }

    /// Where hardware on the MIDI clock is told to go on from: the playhead's sixteenth, and the
    /// ticks since, sent at once, so it stands where the playhead does (#1060) - with the tick that
    /// marks the sixteenth itself: hardware plays its first step on the first clock after Start or
    /// Continue, and without it ran a tick - 21 ms at 120 BPM - late (#1222).
    fn clock_place(&self) -> (u16, f64) {
        use craft_midi::sync as wire;
        let at = self.beat.max(0.0) * 4.0;
        let spp = ((at + 1e-9).floor() as u32).min(wire::MAX_POSITION as u32) as u16;
        (spp, 1.0 + (at - spp as f64).clamp(0.0, 1.0) * wire::CLOCKS_PER_QUARTER as f64 / 4.0)
    }

    /// The engine built again at a new output rate, for the same Set: what the rebuild must not
    /// lose is kept - the readout, the metronome, the MIDI outputs and their names, Chase MIDI
    /// Notes, MIDI clock out and each hosted plug-in's state - and the notes out to hardware
    /// synths end first. The takes recorded so far wait in `old_rate_takes` for the screen to
    /// save at their own rate. The engine's copy of the Set keeps no Groove Pool, so building from
    /// it doesn't groove the notes twice.
    pub(crate) fn rebuild_at(&mut self, sr: f32) {
        // (the old engine - every hosted plug-in in it - is dropped here: a plug-in's teardown can
        // switch the drawing context away from AbleCraft's window - #997)
        let _keep = crate::glkeep::GlKeep::new();
        let mut song = (*self.song).clone();
        let metronome = self.metronome;
        let readout = self.readout.clone();
        let syncs = self.song_syncs;
        let rebuilds = self.rebuilds + 1;
        // (kept across the rebuild: the MIDI outputs and their names, Chase MIDI Notes,
        // and each hosted plug-in's own state - its patch, which its new instance at the
        // new rate is given back)
        // (the notes out to hardware synths end first, while the old tracks still know
        // them - the new ones start with none; the new engine stands still, and what follows its
        // clock is told so)
        self.release_midi_out(false);
        self.stop_clock();
        let (midi_out, out_ports, chase, clock_ports) = (self.midi_out.take(), std::mem::take(&mut self.out_ports), self.chase, std::mem::take(&mut self.clock_ports));
        let mut states: Vec<(u64, Vec<u8>)> = vec![];
        fn take_states(ds: &mut [DevRt], out: &mut Vec<(u64, Vec<u8>)>) {
            for d in ds.iter_mut() {
                if crate::plugins::is_hosted(&d.kind) {
                    let p = &mut d.plugin;
                    if let Ok(Some(s)) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.save_state())) {
                        out.push((d.uid, s));
                    }
                }
                for c in d.chains.iter_mut().chain(d.returns.iter_mut()) {
                    take_states(&mut c.devs, out);
                }
            }
        }
        for tr in self.tracks.values_mut() {
            take_states(&mut tr.devs, &mut states);
        }
        // (what was recorded goes to the screen with its own rate: the new engine records
        // nothing at the old one - #643)
        let mut old_rate_takes = std::mem::take(&mut self.old_rate_takes);
        if !self.takes.is_empty() {
            old_rate_takes.push(OldRateTakes {
                sr: self.sr,
                rec_latency: self.rec_latency,
                takes: std::mem::take(&mut self.takes),
                slots: std::mem::take(&mut self.slot_rec),
            });
        }
        // (each new instance is made with its patch, as when a Set is opened: given it afterwards,
        // its latency was that of its defaults - #1736)
        for (uid, s) in states {
            if let Some(d) = song.find_device_mut(uid) {
                d.state = Some(s);
            }
        }
        *self = Rt::new(&song, sr);
        self.old_rate_takes = old_rate_takes;
        self.keep_readout(readout);
        self.metronome = metronome;
        // (the same Set: its hand-over count stays)
        self.song_syncs = syncs;
        self.rebuilds = rebuilds;
        self.midi_out = midi_out;
        self.out_ports = out_ports;
        self.chase = chase;
        self.clock_ports = clock_ports;
    }

    /// Every note sent out to an external synth ends: each one's note-off to its own port and
    /// channel, then Sustain Off and All Notes Off - at Stop (and when the output changes rate)
    /// only on the ports and channels those notes used, so a synth played by hand or by other
    /// software keeps its notes; when the audio engine is turned off and when AbleCraft closes
    /// (`all_ports`) on every port and channel, so no hardware synth is left droning.
    pub fn release_midi_out(&mut self, all_ports: bool) {
        let Some(tx) = self.midi_out.as_ref() else { return };
        let mut used: Vec<(usize, u8)> = vec![];
        // (what still waited for the music: its notes don't begin any more, the rest goes now, before
        // the last note-offs)
        for _ in 0..self.out_later.len() {
            let Some((due, track, m)) = self.out_later.pop_front() else { break };
            if m.1[0] >= 0xF0 {
                self.out_later.push_back((due, track, m));
            } else if m.1[0] & 0xF0 != 0x90 {
                let _ = tx.try_send(m);
            }
        }
        for tr in self.tracks.values_mut() {
            for (port, ch, pitch, _) in tr.ext_on.drain(..) {
                let _ = tx.try_send((port, crate::midi_out::note_msg(ch, false, pitch, 0)));
                if !used.contains(&(port, ch)) {
                    used.push((port, ch));
                }
            }
            used.extend(tr.ext_pedal.drain(..).map(|p| (p.0, p.1)));
        }
        if all_ports {
            let _ = tx.try_send((usize::MAX, [0; 3]));
        } else {
            for (port, ch) in used {
                let _ = tx.try_send((port, [0xB0 | (ch & 0x0F), 64, 0]));
                let _ = tx.try_send((port, [0xB0 | (ch & 0x0F), 123, 0]));
            }
        }
    }

    /// `render` and `publish` for the output callback: a panic in the engine's own code costs
    /// that callback (silence), not the program - unwinding into the system's audio callback
    /// would abort it with unsaved work lost (#598). False when it panicked.
    pub fn render_safely(&mut self, frames: usize) -> bool {
        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.render(frames))).is_ok()
            && std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.publish())).is_ok();
        if !ok {
            // (silence, sized for this callback whatever state the panic left them in)
            for (b, ch) in [(&mut self.out, 2), (&mut self.cue_out, 2), (&mut self.ext_out, EXT_CH)] {
                b.clear();
                b.resize(frames * ch, 0.0);
            }
            self.out6.clear();
        }
        ok
    }

    /// Writes what the screen reads (meters, position, the tracks' playing state) into the
    /// readout, which the screen reads without the lock; the meters start again. The sound
    /// card's callback calls it after each block (no allocation: atomic stores only).
    pub fn publish(&mut self) {
        use std::sync::atomic::Ordering::Release;
        let r = &*self.readout;
        let mut any_override = false;
        for tr in self.tracks.values_mut() {
            tr.cell.publish(tr);
            tr.peak = [0.0; 2];
            tr.sq = [0.0; 2];
            tr.sq_n = 0;
            any_override |= tr.arr_off;
        }
        for c in 0..2 {
            r.master[c].fetch_max(self.master_peak[c].max(0.0).to_bits(), Relaxed);
        }
        self.master_peak = [0.0; 2];
        if let Some(t) = self.followed.take() {
            r.followed.store(t.to_bits(), Relaxed);
            r.followed_syncs.store(self.followed_syncs, Relaxed);
            r.has_followed.store(true, Release);
        }
        r.playing.store(self.playing, Relaxed);
        r.beat.store(self.beat.to_bits(), Relaxed);
        r.clock.store(self.clock.to_bits(), Relaxed);
        let heard = self.heard();
        r.heard[0].store(heard.beat.to_bits(), Relaxed);
        r.heard[1].store(heard.clock.to_bits(), Relaxed);
        r.tempo.store(self.song.tempo.to_bits(), Relaxed);
        r.load.store(self.load.to_bits(), Relaxed);
        r.sr.store(self.sr.to_bits(), Relaxed);
        r.pdc_total.store(self.pdc_total, Relaxed);
        r.rec_latency.store(self.rec_latency.to_bits(), Relaxed);
        let (pid, ppos) = self.preview.as_ref().map_or((0, 0.0), |(d, p)| (Arc::as_ptr(d) as usize, *p));
        r.preview_id.store(pid, Relaxed);
        r.preview_pos.store(ppos.to_bits(), Relaxed);
        r.notes_sent.store(self.notes_sent, Relaxed);
        r.any_override.store(any_override, Relaxed);
        let bps = if self.playing { self.song.tempo * self.readout.nudge() * (1.0 + r.trim()) / 60.0 } else { 0.0 };
        r.bps.store(bps.to_bits(), Relaxed);
        r.stamp_ns.store(now_ns(), Relaxed);
        r.renders.fetch_add(1, Release);
    }

    /// Puts a readout kept from an engine this one replaces back (the screen keeps reading
    /// the same one); its tracks are new, so the screen fetches their cells again.
    pub fn keep_readout(&mut self, r: Arc<Readout>) {
        self.readout = r;
        self.readout.tracks_gen.fetch_add(1, std::sync::atomic::Ordering::Release);
        self.list_asks();
    }

    /// Renders `frames` stereo frames into `self.out` (interleaved).
    pub fn render(&mut self, frames: usize) {
        #[cfg(test)]
        if std::mem::take(&mut self.fail_next) {
            panic!("a test's engine panic");
        }
        if self.offline {
            self.moves.clear();
            self.restart_offline();
        }
        self.out_frames = frames;
        self.out.resize(frames * 2, 0.0);
        self.cue_out.resize(frames * 2, 0.0);
        self.ext_out.resize(frames * EXT_CH, 0.0);
        if self.song.surround {
            self.out6.resize(frames * 6, 0.0);
        } else {
            // (only marked unused: its room is kept for the next time - #909)
            self.out6.clear();
        }
        let mut done = 0;
        while done < frames {
            let (n, cut) = self.loop_cut((frames - done).min(CHUNK));
            let waits = self.pdc_total;
            self.render_chunk(n);
            if self.offline && self.pdc_total != waits {
                self.moves.push((done, waits));
            }
            // (every block sets it: the one after a cut finds it, any other clears it)
            self.cut_at_loop = cut.then_some(self.beat);
            for i in 0..n {
                self.out[(done + i) * 2] = self.master_buf[0][i];
                self.out[(done + i) * 2 + 1] = self.master_buf[1][i];
                if self.song.surround {
                    for c in 0..6 {
                        self.out6[(done + i) * 6 + c] = self.sur_buf[c][i];
                    }
                }
                self.cue_out[(done + i) * 2] = self.cue_buf[0][i];
                self.cue_out[(done + i) * 2 + 1] = self.cue_buf[1][i];
                for c in 0..EXT_CH {
                    self.ext_out[(done + i) * EXT_CH + c] = self.ext_send[c][i];
                }
            }
            done += n;
        }
    }

    /// MIDI clock to the ports set to Sync: Start (or Song Position and Continue when playing
    /// starts later in the Set), 24 ticks a beat while the transport runs, Stop when it halts.
    /// `jumped`: the playhead jumped while playing (the loop wrapped, or it was moved): Stop,
    /// the new Song Position and Continue, so slaved hardware follows (#845: it played on into
    /// bar 5 while AbleCraft was back at bar 1).
    fn send_clock(&mut self, playing: bool, beats: f64, jumped: bool) {
        if self.midi_out.is_none() {
            return;
        }
        if self.clock_ports.is_empty() {
            self.clock_running = false;
            return;
        }
        // where to carry on
        let (spp, passed) = self.clock_place();
        // (with the music, after Delay Compensation's wait: it ran ahead of all that is heard -
        // #1584)
        let mut out = Out { tx: self.midi_out.as_ref(), later: &mut self.out_later, now: self.frame, track: 0 };
        let mut all = |m: [u8; 3]| {
            for &p in &self.clock_ports {
                out.to(self.pdc_total, p, m);
            }
        };
        // the wire messages are craft-libs' (craft-midi `sync`); when to send them stays here
        use craft_midi::sync as wire;
        // (a count-in, or the wait for other copies on the network, runs up to the Set's start:
        // hardware starts there, not with the count - #1059)
        let playing = playing && self.beat > -1e-9;
        if playing && !self.clock_running {
            if spp == 0 {
                all([wire::START, 0, 0]);
            } else {
                all(wire::song_position(spp));
                all([wire::CONTINUE, 0, 0]);
            }
            self.clock_acc = passed;
        } else if playing && jumped {
            all([wire::STOP, 0, 0]);
            all(wire::song_position(spp));
            all([wire::CONTINUE, 0, 0]);
            self.clock_acc = passed;
        } else if !playing && self.clock_running {
            all([wire::STOP, 0, 0]);
        }
        self.clock_running = playing;
        if playing {
            self.clock_acc += beats * wire::CLOCKS_PER_QUARTER as f64;
            let ticks = self.clock_acc.floor();
            self.clock_acc -= ticks;
            for _ in 0..(ticks as usize).min(96) {
                all([wire::CLOCK, 0, 0]);
            }
        }
    }

    /// Delay Compensation's key for `song` (into `key`, a list kept from block to block): the
    /// routing's number, then every track's, return's and Main's hold-up (0 with it off).
    fn pdc_key_into(&self, song: &Song, bp: &BlockPlan, key: &mut Vec<usize>) {
        let on = song.delay_comp;
        let (sr, trip) = (self.sr, self.round_trip);
        let lat = |uid: u64| if on { self.tracks.get(&uid).map_or(0, |tr| chain_devs_latency(&tr.devs, sr, trip)) } else { 0 };
        key.clear();
        key.push(bp.id);
        key.extend(song.tracks.iter().map(|t| lat(t.uid)));
        key.extend(song.returns.iter().map(|t| lat(t.uid)));
        key.push(lat(song.master.uid));
        key.extend(song.tracks.iter().chain(&song.returns).map(|t| delay_samples(t, sr).1));
        key.extend(song.returns.iter().enumerate().map(|(r, t)| feeds(r, t)));
    }

    /// Delay Compensation's waits for this block: the key (the routing's number, then every
    /// track's, return's and Main's hold-up, and how much sooner each plays) is built in a list
    /// kept from block to block, and the waits are worked out again only when it differs from
    /// last time.
    fn pdc_for(&mut self, song: &Song, bp: &BlockPlan) -> Arc<Pdc> {
        // the sound card's round trip (for the External Audio Effect), steadied: it is
        // measured all the time, and every change would restart the lines
        let measured = if self.input_fifo.is_some() { self.rec_latency.max(0.0) as usize } else { 0 };
        if measured.abs_diff(self.round_trip) > 256 {
            self.round_trip = measured;
        }
        let mut key = std::mem::take(&mut self.pdc_key);
        self.pdc_key_into(song, bp, &mut key);
        if key != self.pdc.key {
            // (the waits for this key, worked out ahead - at the sync, or by the screen when
            // asked; kept while they wait for room. Worked out here, as the earlier fixes left
            // it for a key changing between syncs, they asked for and freed memory on the audio
            // thread - #706; only an export works them out itself)
            let p = match self.pdc_pending.take() {
                Some(p) if p.key == key => p,
                _ if self.offline => {
                    Arc::new(pdc_for_key(song, bp, key.clone()))
                }
                other => {
                    self.pdc_pending = other;
                    self.readout.pdc_want.store(true, Relaxed);
                    self.pdc_key = key;
                    return self.pdc.clone();
                }
            };
            // more room than the lines have (a latency rose since the Set synced): the screen
            // is asked for it, and the old waits go on until it is there - the audio thread
            // grows no line (#586); an export or a test makes room itself
            // (no wait at all needs none)
            let longest = self.delay_room + p.total.max(p.wait.iter().chain(p.pre.iter()).chain(p.tap.iter()).chain(&p.ret_in).copied().max().unwrap_or(0));
            let need = longest + CHUNK;
            if longest > 0 && need > self.lag_room {
                if !self.offline {
                    self.readout.lag_want.store(need, Relaxed);
                    self.pdc_pending = Some(p);
                    self.pdc_key = key;
                    return self.pdc.clone();
                }
                self.lag_room = need;
            }
            self.pdc_total = p.total;
            self.key_lags(song, &p);
            // (the waits replaced are let go of by the screen, not freed here - #706)
            let old = std::mem::replace(&mut self.pdc, p);
            if self.offline || self.pdc_retired.len() >= PDC_RETIRED_MAX {
                drop(old);
            } else {
                self.pdc_retired.push(old);
                self.readout.pdc_retired.store(true, Relaxed);
            }
        }
        self.pdc_key = key;
        self.pdc.clone()
    }

    /// `n` frames, or fewer: a block that would cross the arrangement loop's end stops at it
    /// (to within a frame), so the next block starts back at the loop start - not a block's
    /// worth past it, where the note on the loop's first beat would be passed over.
    fn loop_cut(&self, n: usize) -> (usize, bool) {
        let song = &self.song;
        if !self.playing || !song.loop_on || song.loop_len <= 0.0 {
            return (n, false);
        }
        let end = song.loop_start + song.loop_len;
        let bpf = song.tempo * self.readout.nudge() * (1.0 + self.readout.trim()) / 60.0 / self.sr as f64;
        // (a tempo that isn't a positive number - NaN included - cuts nothing)
        if bpf.is_nan() || bpf <= 0.0 || self.beat >= end || self.beat + n as f64 * bpf <= end {
            return (n, false);
        }
        // (remembered - by `render` - where it ends: the next block wraps from this cut,
        // whatever the tempo then)
        ((((end - self.beat) / bpf).ceil() as usize).clamp(1, n), true)
    }

    /// Tempo Follower on or off: its follower made (for this rate) or let go here, on the
    /// caller's thread - the screen's - not in the audio callback (#60).
    pub fn set_follow(&mut self, on: bool) {
        self.follow = on;
        if on {
            if self.follower.as_ref().is_none_or(|f| f.sr != self.sr) {
                self.follower = Some(crate::follow::TempoFollower::new(self.sr));
            }
        } else {
            self.follower = None;
        }
    }

    fn render_chunk(&mut self, n: usize) {
        // the song's tempo lane: while playing, the tempo follows it block by block
        if self.playing
            && let Some(t) = crate::model::tempo_at(&self.song, self.beat)
                && (t - self.song.tempo).abs() > 1e-6 {
                    Arc::make_mut(&mut self.song).tempo = t;
                }
        // Tempo Follower: the beat heard on the input (the last block's) sets the tempo, unless a
        // tempo lane is playing it
        // (the follower is made and let go by `set_follow`, on the screen's side, not here - #60)
        if self.follow && self.input_fifo.is_some()
            && let Some(f) = self.follower.as_mut() {
            // (as many frames as the last block had: this one's length took part of a longer one, and
            // silence after a shorter one - #1679)
            let m = self.in_n.min(CHUNK).min(self.in_buf[0].len());
            let mut mono = [0.0f32; CHUNK];
            for (i, v) in mono[..m].iter_mut().enumerate() {
                *v = (self.in_buf[0][i] + self.in_buf.get(1).map_or(0.0, |c| c[i])) * 0.5;
            }
            if let Some(t) = f.feed(&mono[..m], self.song.tempo) {
                let lane = self.playing && crate::model::tempo_at(&self.song, self.beat).is_some();
                if !lane {
                    Arc::make_mut(&mut self.song).tempo = clamp_tempo(t);
                    self.followed = Some(t);
                    self.followed_syncs = self.song_syncs;
                }
            }
        }
        let song = self.song.clone();
        // (Network Sync plays a touch faster or slower to stay in step with the other copies)
        let bpf = song.tempo * self.readout.nudge() * (1.0 + self.readout.trim()) / 60.0 / self.sr as f64;
        let playing = self.playing;
        self.in_n = n;
        // this block's sound card input (silence when there is none or it runs short)
        for c in self.in_buf.iter_mut() {
            c.iter_mut().for_each(|v| *v = 0.0);
        }
        // (from a ring the input callback fills without a lock: the output waited on one the
        // input held while it pushed a whole buffer - #21)
        if let Some(q) = self.input_fifo.as_ref() {
            q.trim();
            for i in 0..n.min(CHUNK) {
                let Some([l, r]) = q.pop() else { break };
                self.in_buf[0][i] = l;
                self.in_buf[1][i] = r;
            }
            let now = (q.len() + self.out_frames) as f32;
            self.rec_latency = if self.rec_latency == 0.0 { now } else { self.rec_latency * 0.99 + now * 0.01 };
        }

        // arrangement loop
        let before_wrap = self.beat;
        let mut wrapped = false;
        if playing && song.loop_on && song.loop_len > 0.0 {
            let end = song.loop_start + song.loop_len;
            if self.beat >= end && self.beat < end + 1.0 {
                self.beat -= song.loop_len;
                wrapped = true;
                for t in &song.tracks {
                    if let Some(tr) = self.tracks.get_mut(&t.uid)
                        && tr.playing.is_none() {
                            for h in tr.held.iter_mut() {
                                h.1 = 0.0;
                            }
                        }
                }
            }
        }
        // the MIDI clock, once the loop's wrap is known: a wrap or a move of the playhead (a
        // chase pending) sends the new place (#845)
        let jumped = wrapped || self.chase_pending;
        let (a0, c0, count_in) = (self.beat, self.clock, self.count_in_end);
        // (the block just back at the loop start - a hair past it, `loop_cut` - also plays the
        // notes from the loop start itself)
        // (only the hair `loop_cut` leaves - two frames' worth at most: a playhead that wrapped
        // from further past the end, or a loop end dragged left of it, plays on from where it is
        // instead of firing every note it skipped at once)
        // (`loop_cut` stopped the last block at the loop end: the tempo now may differ from the
        // one it measured with, so the cut itself is what counts, not a guess from this block's)
        // (only the block right after the cut, still where the cut left the playhead: a locate
        // or any block between and it doesn't count)
        let from_cut = wrapped && self.cut_at_loop.take() == Some(before_wrap);
        let e0 = if wrapped && (from_cut || a0 - song.loop_start <= 2.0 * bpf) { song.loop_start.min(a0) } else { a0 };
        // (a loop's wrap too: every note ends there, and a long one from before the loop was heard
        // on the first pass only - #1331)
        let chase_now = playing && self.chase && (self.chase_pending || wrapped);
        if playing {
            self.chase_pending = false;
        }
        let span = if playing { n as f64 * bpf } else { 0.0 };
        let (a1, c1) = (a0 + span, c0 + span);
        let a_lim = if song.loop_on && a0 < song.loop_start + song.loop_len { a1.min(song.loop_start + song.loop_len) } else { a1 };
        // in Cue mode the Solo buttons cue instead: they no longer silence the other tracks
        // (who plays while something is soloed: worked out at the sync - #756, #757 - and read
        // through a second handle, not taken out for the block: taken out and put back on its
        // last line, a panic caught in between left no Solo until the next sync, every track
        // heard - #765. The handle is a count, nothing asked for or freed)
        let solo_state = self.solo.clone();
        #[cfg(test)]
        if std::mem::take(&mut self.fail_in_block) {
            panic!("a bug partway through the block");
        }
        // which returns take their sends before the faders (Pre)
        // (each return's Pre switch read from the Set, not gathered into a list every chunk -
        // #20)
        let send_pre = &song.returns[..];
        // (the transport's place counted on; worked out from the beat only after a jump)
        // (NaN - nothing counted yet - counts as a jump)
        if self.trans_beat.is_nan() || (a0 - self.trans_beat).abs() > 1e-6 {
            // (before the Set's start, in a count-in, as long before 0 as it still takes: from 0
            // there, plug-ins ran ahead of the song by the whole count - #1218)
            self.trans_secs = if a0 < 0.0 { a0 / bpf / self.sr as f64 } else { crate::model::secs_between(&song, 0.0, a0) };
            self.trans_samples = self.trans_secs * self.sr as f64;
        }
        // (the bar and the signature in force here, after any signature changes - #1061)
        let (bar, bar_start, _) = song.bar_info(a0);
        let (numerator, denominator) = song.sig_at(a0);
        let transport = Transport {
            playing,
            recording: false,
            tempo: song.tempo,
            numerator,
            denominator,
            samples: self.trans_samples.round() as i64,
            seconds: self.trans_secs,
            quarters: a0,
            bar_start,
            bar,
        };
        #[cfg(test)]
        {
            self.last_transport = (transport.samples, transport.seconds);
            self.last_bar = (transport.numerator, transport.denominator, transport.bar, transport.bar_start);
        }
        if playing {
            self.trans_samples += n as f64;
            self.trans_secs += n as f64 / self.sr as f64;
        }
        self.trans_beat = a1;

        for b in &mut self.ret_bus {
            for c in b.iter_mut() {
                c[..n].fill(0.0);
            }
        }
        for c in self.master_buf.iter_mut().chain(self.cue_buf.iter_mut()).chain(self.ext_send.iter_mut()).chain(self.sur_buf.iter_mut()) {
            c[..n].fill(0.0);
        }
        // the cue has its own output pair: previews, the click and cued tracks go there
        let cue_split = song.cue_out != song.main_out;
        let cue_gain0 = db_to_gain(song.cue_db.clamp(-70.0, 6.0));

        let frame0 = self.frame;
        // routing between tracks (In/Out choosers): sources are worked out before the tracks
        // they feed, which pick up what was passed on
        let threads = self.plan_threads();
        let bp = match &self.block_plan {
            Some(b) if b.threads == threads && b.tracks == song.tracks.len() => b.clone(),
            // (live, a new thread count: the plan in use plays on - the same sound - and the
            // screen is asked for one made for the new count; made here, with its Delay
            // Compensation, it held up the callback - #735)
            Some(b) if !self.offline && b.tracks == song.tracks.len() => {
                self.readout.plan_want.store(true, Relaxed);
                b.clone()
            }
            _ => {
                let b = Arc::new(BlockPlan::new(&song, threads));
                self.block_plan = Some(b.clone());
                b
            }
        };
        // (the pool follows the plan in use)
        let threads = bp.threads;
        let plan = &bp.plan;
        let plain = bp.plain;
        // (this block's routing starts empty: the kept buffers are only marked unused)
        self.route_taps_on.iter_mut().for_each(|b| *b = false);
        self.route_in_on.iter_mut().for_each(|b| *b = false);
        self.midi_route.iter_mut().for_each(Vec::clear);
        // the tracks some device listens to (Sidechain)
        let sc_wanted = &bp.sc_wanted;
        // Delay Compensation: the waits that line every sound up, worked out again only when
        // the routing or a device's hold-up has changed (off: nothing waits)
        let pdc = self.pdc_for(&song, &bp);
        // what waited for the music goes out to the hardware now, then this block's clock
        Out { tx: self.midi_out.as_ref(), later: &mut self.out_later, now: self.frame, track: 0 }.due(frame0 + n as u64);
        self.send_clock(playing, n as f64 * bpf, jumped);
        // tracks are shared out over worker threads in waves: each wave holds tracks whose sound
        // doesn't wait on one another's within the block (a group waits for its members, a
        // track for the one it takes audio from, a sidechained track for its key), so groups,
        // sidechains and routing between tracks are shared out too; the result is exactly the
        // same as working through the tracks one by one
        let waves = &bp.waves;
        let mut parallel = threads > 1 && waves.iter().any(|w| w.len() >= 2);
        if !self.offline {
            // (on at once when busy; off only once it has stayed light - a few blocks of a tail
            // ringing out don't switch it back and forth)
            if playing || !self.live_midi.is_empty() || self.load > 20.0 {
                self.share_tracks = true;
            } else if self.load < 5.0 {
                self.share_tracks = false;
            }
            parallel &= self.share_tracks;
        }
        if parallel && self.pool.as_ref().is_none_or(|p| p.workers() != threads - 1) {
            if self.offline {
                // (an export or a test: not the audio callback, so made here)
                self.pool = Some(Pool::new(threads - 1));
            } else {
                // (asked of the screen, which starts the threads outside the lock; until they
                // come, the block is worked through on this thread - the same sound)
                self.readout.pool_want.store(threads - 1, Relaxed);
                parallel = false;
            }
        }
        // where what is held back so many frames was played: the mixer's lanes are read there, not at
        // the transport's place, or they moved that much early (#1583)
        let from = Back { song: &song, sr: self.sr, passed: &self.passed, now: playing.then_some((a0, c0)), ring: self.ring_beat, frame: frame0 };
        // what follows a track's devices: its sound kept for sidechains and Audio From, its
        // track delay, and its mix into Main (or the track it goes to) and the cue
        macro_rules! post_stage {
            ($ti:expr, $t:expr, $tr:expr) => {{
                let ti: usize = $ti;
                let t: &Track = $t;
                let tr: &mut TrackRt = $tr;
                let fader = pdc.fader.get(ti).copied().unwrap_or(0);
                let lanes = [fader, fader + pdc.send.get(ti).copied().unwrap_or(0)].map(|lag| from.lanes(t, tr, lag));
                    // a track some device listens to: keep its sound for them
                    if sc_wanted.contains(&t.uid) {
                        // (made when the Set synced; `resize` within its room asks for nothing)
                        let e = self.sc_bus.entry(t.uid).or_insert_with(|| vec![vec![0.0; CHUNK]; 2]);
                        for c in 0..2 {
                            e[c].resize(n, 0.0);
                            e[c][..n].copy_from_slice(&tr.buf[c][..n]);
                        }
                    }
                    // a track another one takes its sound from: keep its sound after the devices
                    if !plain && plan.audio_from.iter().any(|s| *s == Some(crate::model::AudioSrc::Track(ti)))
                        && let Some(tap) = self.route_taps.get_mut(ti) {
                            for c in 0..2 {
                                tap[c][..n].copy_from_slice(&tr.buf[c][..n]);
                            }
                            self.route_taps_on[ti] = true;
                        }
                    track_delay(tr, delay_samples(t, self.sr).0 + pdc.wait.get(ti).copied().unwrap_or(0), n);
                    match plan.audio_to.get(ti).copied().flatten() {
                        // Audio To another track: after the fader, into that track instead of Main
                        Some(d) if d < self.route_in.len() => {
                            // (the first track into `d` this block starts its sum at silence)
                            if !self.route_in_on[d] {
                                for c in self.route_in[d].iter_mut() {
                                    c[..n].fill(0.0);
                                }
                                self.route_in_on[d] = true;
                            }
                            mix_out(t, tr, n, SoloOut::of(&solo_state, ti, false), self.xfader, &mut self.ret_bus, &mut self.route_in[d], lanes, send_pre, pdc.send.get(ti).copied().unwrap_or(0), None, self.sr);
                        }
                        Some(_) => {}
                        // Audio To Ext. Out: after the fader, out of the sound card pair its
                        // Output Channel names, not into Main
                        None if t.output == EXT_OUT => {
                            for c in self.ext_tmp.iter_mut() {
                                c[..n].fill(0.0);
                            }
                            mix_out(t, tr, n, SoloOut::of(&solo_state, ti, false), self.xfader, &mut self.ret_bus, &mut self.ext_tmp, lanes, send_pre, pdc.send.get(ti).copied().unwrap_or(0), None, self.sr);
                            add_to_ext_pair(&mut self.ext_send, t.out_ch as usize, &self.ext_tmp, n);
                        }
                        None => mix_out(t, tr, n, SoloOut::of(&solo_state, ti, false), self.xfader, &mut self.ret_bus, &mut self.master_buf, lanes, send_pre, pdc.send.get(ti).copied().unwrap_or(0), song.surround.then_some(&mut self.sur_buf[..]), self.sr),
                    }
                    // Cue mode with a cue output of its own: a cued track is heard there too (before
                    // its fader, at the cue volume)
                    // (after the wait its sends have: lined up with Main, not with its group's
                    // input - #1071)
                    if cue_split && song.cue_mode && t.solo {
                        for c in 0..2 {
                            self.ext_tmp[c][..n].copy_from_slice(&tr.buf[c][..n]);
                        }
                        lag_block(&mut tr.cueline, &mut tr.cuepos, pdc.send.get(ti).copied().unwrap_or(0), &mut self.ext_tmp, n);
                        for c in 0..2 {
                            for i in 0..n {
                                self.cue_buf[c][i] += self.ext_tmp[c][i] * cue_gain0;
                            }
                        }
                    } else {
                        lag_block(&mut tr.cueline, &mut tr.cuepos, 0, &mut [], n);
                    }

            }};
        }
        let along = Along { song: &song, frame: frame0, last: Default::default() };
        // the live controller messages this block takes, and the live notes: one a sample, and none
        // from after a message that has to wait for the next block (#1681)
        let midi_n = self.live_midi.iter().take(LIVE_MIDI_MOST).take_while(|e| e.3 < n).count();
        let live_n = self.live_midi.get(midi_n).map_or(n, |e| e.3.min(n));
        for wave in waves.iter() {
        for &ti in wave.iter() {
            let t = &song.tracks[ti];
            let Some(tr) = self.tracks.get_mut(&t.uid) else { continue };
            // a track hears its input when Monitor is In, or Auto and the track is armed
            let hears = t.monitor == 0 || (t.monitor == 1 && t.arm);
            let chase_here = std::mem::take(&mut tr.chase) && playing && self.chase;
            tr.events.clear();
            for c in tr.buf.iter_mut() {
                c[..n].fill(0.0);
            }
            if playing && tr.queued.is_none()
                && let Some(ps) = tr.playing
                    && let Some(Some(clip)) = t.slots.get(ps.slot) {
                        // (a clip that doesn't loop acts when it stops at the latest: it stopped
                        // first - after its start marker, or before Follow After's count - and
                        // the action never came - #644)
                        // (a clip that has played past it - the action given to it, or Follow
                        // Actions switched on, while it plays - acts at the end of the round it is
                        // in: the next clip started at the time long gone, was overdue as well, and
                        // the track raced through its clips - #1327)
                        let every = clip.length.max(0.0625) * clip.follow_after.max(1) as f64;
                        let rounds = ((c0 - 1e-9 - ps.started_at) / every).ceil().max(1.0);
                        let follow_at = (ps.started_at + every * rounds).min(clip_stops_at(clip, ps.started_at));
                        if self.follow_actions && clip.follow_action != FollowAction::None && follow_at < c1 + 1e-12 {
                            let pending = if clip.follow_action == FollowAction::Stop {
                                Pending::Stop
                            } else {
                                follow_slot(t, ps.slot, clip.follow_action, mix32(ps.started_at.to_bits() ^ ps.slot as u64) as u64)
                                    .map(Pending::Launch).unwrap_or(Pending::Stop)
                            };
                            tr.queue(Some(pending), (follow_at, None));
                        } else if clip.launch_mode == LaunchMode::Repeat && tr.repeat_held {
                            let q = clip.launch_quant.unwrap_or(song.quant);
                            // (the steps a launch waits for; the first one after the clip started.
                            // With None, a sixteenth after the last)
                            let next = if q > 0.0 {
                                let at = next_step_at(&song, a0, c0, q);
                                if at <= ps.started_at + 1e-9 { next_step_at(&song, a0 + (at - c0) + 1e-6, at + 1e-6, q) } else { at }
                            } else {
                                ps.started_at + (((c0 - ps.started_at) / 0.25).floor() + 1.0) * 0.25
                            };
                            if next < c1 + 1e-12 {
                                tr.queue(Some(Pending::Launch(ps.slot)), (next, None));
                            }
                        }
                    }
            let block = Place { c0, c1, a0, a1, e0, a_lim, bpf, n, chase: chase_now || chase_here };
            // pending launch/stop
            if let Some((p, at)) = tr.queued
                && playing && at < c1 + 1e-12 {
                    let off = (((at - c0) / bpf).max(0.0) as usize).min(n - 1);
                    // (what plays now goes on up to there: it stopped with the block before, and up
                    // to 63 samples of silence clicked at every change - #1220)
                    // (its frames are those before `at`, as the new clip's are those from it on)
                    let frames = off..n;
                    let frames = frames.into_iter().find(|&i| c0 + i as f64 * bpf >= at).unwrap_or(n);
                    if frames > 0 {
                        let here = a0 + (at - c0);
                        play_part(t, tr, &along, &Place { c1: at, a1: here, a_lim: a_lim.min(here), n: frames, ..block });
                    }
                    match p {
                        Pending::Launch(slot) => {
                            let clip = t.slots.get(slot).and_then(Option::as_ref);
                            let legato = clip.is_some_and(|c| c.legato);
                            if !legato {
                                end_held(&mut tr.held, &mut tr.events, off, bpf, |_| true);
                            }
                            let len = clip.map(|c| c.length.max(0.0625)).unwrap_or(1.0);
                            let origin = if legato { at - at.rem_euclid(len) } else { at };
                            tr.playing = Some(PlayState { slot, origin, started_at: at, clip: clip.map_or(0, |c| c.id) });
                            tr.arr_off = true;
                        }
                        Pending::Stop => {
                            end_held(&mut tr.held, &mut tr.events, off, bpf, |_| true);
                            tr.playing = None;
                            tr.repeat_held = false;
                        }
                    }
                    tr.queued = None;
                }
            if playing {
                play_part(t, tr, &along, &block);
            }
            // note offs that fall in this chunk (the others have its beats less to go)
            let span = n as f64 * bpf;
            let mut i = 0;
            while i < tr.held.len() {
                // (a hair over: a beat count that comes out just under a frame is that frame)
                let at = (tr.held[i].1 / bpf + 1e-6).max(0.0) as usize;
                if at < n {
                    let (p, _, id) = tr.held.swap_remove(i);
                    tr.events.push(Ev { offset: at, on: false, pitch: p, vel: 0, id });
                } else {
                    tr.held[i].1 -= span;
                    i += 1;
                }
            }
            // computer keyboard / live notes: they reach a track listening to All Ins or the
            // keyboard, on all channels or channel 1 (the keyboard plays on channel 1); not one
            // set to No Input or to another track
            let keys_in = (t.input.is_empty() || t.input == "All Ins" || t.input == "Computer Keyboard") && t.in_ch <= 1;
            // the input set away from the keys while some were down: those notes end now (their
            // note-offs would be filtered out and hang)
            if !keys_in && !tr.live_held.is_empty() {
                for (p, id) in tr.live_held.drain(..) {
                    tr.events.push(Ev { offset: 0, on: false, pitch: p, vel: 0, id });
                }
            }
            // (only the first `n`, one per sample: the rest wait for the next block - #646)
            for (k, ev) in self.live.iter().enumerate().take(live_n).filter(|(_, e)| e.track == t.uid) {
                // (a live note's offset is its place in the queue - a sample apart each - so the
                // keyboard's other messages keep their place among them, `deliver`)
                let offset = live_offset(k, n);
                if ev.on {
                    // (no note that couldn't be let go)
                    if keys_in && tr.live_held.len() < LIVE_HELD {
                        tr.events.push(Ev { offset, on: true, pitch: ev.pitch, vel: ev.vel, id: ev.id });
                        tr.live_held.push((ev.pitch, ev.id));
                    }
                } else if let Some(k) = tr.live_held.iter().position(|h| if ev.id != 0 { h.1 == ev.id } else { h.0 == ev.pitch }) {
                    // (a note-off reaches the note it ends whatever the input says now; another
                    // of the same pitch - two MPE fingers, two keyboards - stays held)
                    tr.live_held.swap_remove(k);
                    tr.events.push(Ev { offset, on: false, pitch: ev.pitch, vel: 0, id: ev.id });
                }
            }
            // notes passed on by another track (its MIDI To, or this track's MIDI From)
            if let Some(evs) = self.midi_route.get_mut(ti) {
                // (those down end here once this track stops hearing them - Monitor Off, disarmed,
                // another MIDI From or To - or their track let go of all it played: their note-offs
                // were thrown away, or never came, and they hung - #1219)
                let mut k = 0;
                while k < tr.routed.len() {
                    let (pitch, id, from) = tr.routed[k];
                    let fed = || song.tracks.iter().position(|s| s.uid == from).is_some_and(|s| plan.midi_to[s] == Some(ti) || plan.midi_from[ti] == Some(s));
                    if hears && !evs.iter().any(|(s, e)| *s == from && e.pitch == ALL_NOTES) && fed() {
                        k += 1;
                    } else {
                        tr.routed.swap_remove(k);
                        tr.events.push(Ev { offset: 0, on: false, pitch, vel: 0, id });
                    }
                }
                // (drained: the route keeps its room for the next block)
                for (from, e) in evs.drain(..).filter(|(_, e)| hears && e.pitch != ALL_NOTES) {
                    if !e.on {
                        if let Some(k) = tr.routed.iter().position(|r| r.2 == from && r.0 == e.pitch && r.1 == e.id).or_else(|| tr.routed.iter().position(|r| r.2 == from && r.0 == e.pitch)) {
                            tr.routed.swap_remove(k);
                        }
                    } else if tr.routed.len() < tr.routed.capacity() {
                        tr.routed.push((e.pitch, e.id, from));
                    }
                    tr.events.push(e);
                }
            }
            // sound passed on by another track (its Audio To, or this track's Audio From): kept
            // aside while the track's own sound waits for it (Delay Compensation), then added
            let mut incoming = false;
            if !plain && t.kind == TrackKind::Audio {
                let routed = self.route_in_on.get(ti).copied().unwrap_or(false);
                if hears {
                    // (the kept buffers, refilled in place: nothing asked for here - #571)
                    let inc = &mut self.route_inc;
                    for (c, ch) in inc.iter_mut().enumerate() {
                        if routed {
                            ch[..n].copy_from_slice(&self.route_in[ti][c][..n]);
                        } else {
                            ch[..n].fill(0.0);
                        }
                    }
                    let add = |inc: &mut Vec<Vec<f32>>, src: &[Vec<f32>]| {
                        for c in 0..2 {
                            for i in 0..n.min(src[c].len()).min(inc[c].len()) {
                                inc[c][i] += src[c][i];
                            }
                        }
                    };
                    match plan.audio_from[ti] {
                        Some(crate::model::AudioSrc::Track(s)) => {
                            if self.route_taps_on.get(s).copied().unwrap_or(false) {
                                // the source's sound waits until this track's input is ready
                                for c in 0..2 {
                                    self.route_tmp[c][..n].copy_from_slice(&self.route_taps[s][c][..n]);
                                }
                                lag_block(&mut tr.tline, &mut tr.tpos, pdc.tap.get(ti).copied().unwrap_or(0), &mut self.route_tmp, n);
                                add(&mut self.route_inc, &self.route_tmp);
                            }
                        }
                        Some(crate::model::AudioSrc::Main) => add(&mut self.route_inc, &self.prev_master),
                        Some(crate::model::AudioSrc::Return(k)) => {
                            if let Some(b) = self.prev_ret.get(k) {
                                add(&mut self.route_inc, b);
                            }
                        }
                        None => {}
                    }
                    incoming = true;
                }
            }
            // Ext. In: the sound card's input (channels 1/2, or 1 or 2 alone), heard while the
            // track is monitored and recorded while it is armed and Record is on
            if ext_input(t) && plan.audio_from.get(ti).copied().flatten().is_none() && self.input_fifo.is_some() {
                let inp = input_channels(&self.in_buf, t.in_ch, n);
                if hears {
                    for c in 0..2 {
                        for i in 0..n.min(inp[c].len()) {
                            tr.buf[c][i] += inp[c][i];
                        }
                    }
                }
                // (not during a count-in: the take starts where recording does)
                let counting_in = self.count_in_end.is_some_and(|e| a0 < e);
                // a slot take waits for its launch quantization step (from the frame it falls on)
                let from_frame = match self.slot_rec_from.get(&t.uid) {
                    Some(&f) if !self.rec_on && self.slot_rec.contains_key(&t.uid) => ((f - c0) / bpf).ceil().max(0.0) as usize,
                    _ => 0,
                };
                if (self.rec_on || self.slot_rec.contains_key(&t.uid)) && playing && t.arm && !counting_in && from_frame < n {
                    // (its chunk list one the screen made ahead - #822)
                    // (Record pressed while the song plays on: what comes in was played to what is
                    // heard, so the take starts there, with nothing left out of it but what lies
                    // before the transport's own start, a jump or a count-in's end - #1506. A slot's
                    // starts at its step)
                    let take = self.takes.entry(t.uid).or_insert_with(|| {
                        let (from, played) = if self.slot_rec.contains_key(&t.uid) { (a0, 0) } else { played_on(&self.passed, (frame0, a0), pdc.total) };
                        (from, Take { chunks: self.spare_lists.pop().unwrap_or_default(), lag: pdc.total, skip: pdc.total - played })
                    });
                    take.1.heard_after(pdc.total, &mut self.spare_chunks);
                    for i in from_frame..n.min(inp[0].len()) {
                        take.1.hear(inp[0][i], inp[1][i], &mut self.spare_chunks);
                    }
                }
            }
            // Delay Compensation: the track's own sound waits for the tracks feeding it
            lag_block(&mut tr.pline, &mut tr.ppos, pdc.pre.get(ti).copied().unwrap_or(0), &mut tr.buf, n);
            if incoming {
                for c in 0..2 {
                    for i in 0..n.min(self.route_inc[c].len()) {
                        tr.buf[c][i] += self.route_inc[c][i];
                    }
                }
            }
            tr.events.sort_unstable_by_key(|e| (e.offset, e.on));
            // notes the track plays this block (for the MIDI Out light)
            self.notes_sent += tr.events.iter().filter(|e| e.on).count() as u64;
            // MIDI effects reshape the notes before they reach the instrument; CC Control adds
            // controller messages
            // (the track's own list, filled again each block - #645)
            let mut cc_msgs = std::mem::take(&mut tr.cc_msgs);
            cc_msgs.clear();
            for d in tr.devs.iter_mut() {
                take_owed(&mut d.owed, &mut tr.events);
                bars_to(d, crate::fx::Bars::at(&transport));
                // a MIDI effect rack: each chain's MIDI effects reshape the notes, the chains'
                // results go on together
                if d.on && midi_only_rack(d) {
                    apply_midi_rack(d, &mut tr.events, &mut |m| cc_msgs.push(m), &song, self.sr, frame0, n);
                    continue;
                }
                // (every switched-off device lets go of what it holds: a no-op for most)
                if !d.on {
                    let_go(d, &mut tr.events);
                    continue;
                }
                if !d.on || !crate::fx::is_midi_fx(&d.kind) {
                    continue;
                }
                // (MPE Control works on the expression messages, below)
                run_midi_fx(d, &mut tr.events, &mut |m| cc_msgs.push(m), &song, self.sr, frame0, n);
            }
            take_owed(&mut tr.owed, &mut tr.events);
            // pass the notes on (after this track's MIDI effects) to the tracks fed by it
            let cut = std::mem::take(&mut tr.cut);
            if !plain && (cut || !tr.events.is_empty()) {
                for (j, _) in song.tracks.iter().enumerate() {
                    if (plan.midi_to[ti] == Some(j) || plan.midi_from[j] == Some(ti))
                        && let Some(to) = self.midi_route.get_mut(j) {
                            if cut {
                                to.push((t.uid, Ev { offset: 0, on: false, pitch: ALL_NOTES, vel: 0, id: 0 }));
                            }
                            to.extend(tr.events.iter().map(|e| (t.uid, *e)));
                        }
                }
            }

            // arrangement automation: the drawn envelopes replace the static controls
            // while this track plays the timeline (a launched session clip suspends it)
            let auto_beat = if playing && tr.playing.is_none() && !tr.arr_off { Some(a0) } else { None };
            // clip envelopes: the playing clip's own lines, on its own (looping) timeline
            // (the clip, where it is in itself, and how long it has played - for unlinked lanes)
            let playing_clip = clip_env_at(t, tr.playing, c0, auto_beat);
            // (an effect works on sound that may have waited for the tracks feeding this one: its
            // lanes are read where that is from; an instrument plays now)
            tr.played.note(frame0, (tr.playing, tr.arr_off));
            let ready = pdc.sound_lag(ti, t);
            let (dev_beat, dev_env) = from.lanes(t, tr, ready);
            drive(&mut tr.devs, &t.devices, self.ring_beat.is_some() && ready == 0, [dev_beat.map(|b| (&t.auto[..], b, b)), dev_env]);
            // note expression (the MPE tab): the sounding note's pitch bend, slide and pressure
            // go to the instrument as pitch bend (with a 12-semitone range), CC 74 and pressure
            // an instrument taking per-note expression gets each note's own (the clip's notes',
            // a live MPE controller's) instead of the shared messages
            // (an instrument in a rack's chain counts too)
            let per_note = tr.devs.iter().any(takes_note_expr);
            tr.note_expr.clear();
            // a live MPE controller's per-note expression for this track, by note id (each
            // live note has its own, also two notes of one pitch): taken from the queue every
            // block whatever the instrument (the queue is emptied after the tracks, so it never
            // grows); a note's ends with its note-off (`live_held`)
            let uid = t.uid;
            for e in self.live_note_expr.iter().filter(|e| e.0 == uid) {
                if e.3 >= 3 {
                    tr.live_expr.remove(&e.1);
                } else {
                    tr.live_expr.entry(e.1).or_insert(([0.0, 0.5, 0.0], e.2)).0[e.3] = e.4;
                }
            }
            let held = &tr.live_held;
            tr.live_expr.retain(|id, _| held.iter().any(|h| h.1 == *id));
            if per_note {
                if let Some((c, pos, _)) = playing_clip {
                    tr.note_expr.extend(crate::model::expressions_at(c, pos).map(|(i, p, b, s, pr)| (p, clip_note_id(c.id, i), b, s, pr)));
                }
                tr.note_expr.extend(tr.live_expr.iter().map(|(id, (v, p))| (*p, *id, v[0], v[1], v[2])));
            }
            // where the track's notes go outside: MIDI To an external port, on the track's channel,
            // and an External Instrument's port and channel
            let ports = self.out_ports.len();
            // (MIDI To's wait with the music, but for a track that is to play sooner - #1584; the
            // External Instrument's own trip is counted already: Delay Compensation lines up what
            // comes back)
            // (and after its own Track Delay, as a track's sound is: hardware set to play late stayed on
            // the beat - #1752)
            let own = delay_samples(t, self.sr);
            tr.out_wait = pdc.total.saturating_sub(own.1) + own.0;
            let outside = [
                if t.kind == TrackKind::Midi && !t.output.is_empty() { self.out_ports.iter().position(|p| *p == t.output).map(|p| (p, t.out_ch.min(15), tr.out_wait)) } else { None },
                tr.devs.iter().find(|d| d.on && d.kind == "ext_inst").map(|d| {
                    let of = |id: &str| d.plugin.param(id).unwrap_or(0.0).round().max(0.0);
                    (of("port") as usize, (of("channel") as u8).min(15), 0)
                }).filter(|(p, _, _)| *p < ports),
            ];
            let goes_out = self.midi_out.is_some() && outside.iter().any(Option::is_some);
            let shared = if per_note && !goes_out { None } else { playing_clip.and_then(|(c, pos, _)| crate::model::expression_at(c, pos)) };
            // (sent elsewhere while a note is bent: the synth left gets its own bend range back, and the new
            // one is told from the start - it bent six times too little, and the old one stayed bent - #1755)
            let there = if self.midi_out.is_some() { outside } else { [None; 2] };
            let same = |a: &Option<(usize, u8, usize)>, b: &Option<(usize, u8, usize)>| a.map(|o| (o.0, o.1)) == b.map(|o| (o.0, o.1));
            if tr.expr_on && tr.expr_at.iter().zip(&there).any(|(a, b)| !same(a, b)) {
                let mut out = Out { tx: self.midi_out.as_ref(), later: &mut self.out_later, now: self.frame, track: t.uid };
                for o in tr.expr_at.iter().filter(|a| !there.iter().any(|b| same(a, b))) {
                    out.expression_over(o);
                }
                (tr.expr_on, tr.expr_sent) = (false, EXPR_NONE_SENT);
            }
            let expr_msgs = if t.kind == TrackKind::Midi { expression_msgs(shared, &mut tr.expr_on) } else { ExprMsgs::default() };
            tr.expr_at = if tr.expr_on { there } else { [None; 2] };
            // the controller messages the instrument gets: a keyboard's (for a track hearing live
            // input), CC Control's and the notes' expression - shaped by any MPE Control
            // (an MPE port's member channels speak per note: they reach a per-note instrument
            // through `note_expression`, not as the whole instrument's bend, slide or pressure; a
            // plain keyboard's channel 2 - another port, or MPE off - bends it whole)
            let per_note_msg = |m: &[u8; 3]| m[0] & 0x0F != 0 && (matches!(m[0] & 0xF0, 0xE0 | 0xD0) || (m[0] & 0xF0 == 0xB0 && m[1] == 74));
            // (each in its place among the live notes: a keyboard's message keeps the place it
            // came in - a key let go just before the pedal goes down isn't held - the others
            // come first)
            // (the track's own list, filled again each block: a new one every block before - #20)
            let mut ctl = std::mem::take(&mut tr.ctl);
            let live_midi = &self.live_midi[..midi_n];
            let fill = |ctl: &mut Vec<Ctl>, per_note: bool, expr: &[[u8; 3]]| {
                ctl.clear();
                ctl.extend(cc_msgs.iter().chain(expr).map(|m| (0, *m)));
                if keys_in {
                    ctl.extend(live_midi.iter().filter(|(u, m, mpe, _)| *u == t.uid && !(per_note && *mpe && per_note_msg(m))).map(|(_, m, _, at)| (live_offset(*at, n), *m)));
                }
            };
            // the notes and the same messages out to the hardware synths (#1330: only CC Control's
            // went): all of them, as a synth has one bend and one pedal for all its notes. The
            // expression only as it changes - it is said anew every block, more than a MIDI cable
            // carries
            let mut out = Out { tx: self.midi_out.as_ref(), later: &mut self.out_later, now: self.frame, track: t.uid };
            if goes_out {
                let mut changed = ExprMsgs::default();
                for m in expr_msgs.iter() {
                    let of = |x: &[u8; 3]| (x[0], if x[0] == 0xB0 { x[1] } else { 0 });
                    match tr.expr_sent.iter_mut().find(|x| of(x) == of(m)) {
                        Some(x) if x == m => continue,
                        Some(x) => *x = *m,
                        None => {}
                    }
                    changed.push(*m);
                }
                fill(&mut ctl, false, &changed);
                for d in tr.devs.iter() {
                    mpe_control(d, &mut ctl, &mut []);
                }
                for to in outside.into_iter().flatten() {
                    // (switched off by its Track Activator, it plays nothing new there and lets
                    // go of what sounds - #1072)
                    send_midi_out(&mut out, to, &ctl, if t.mute { &[] } else { &tr.events }, &mut tr.ext_on, &mut tr.ext_pedal);
                }
            }
            // a pedal down on a synth the track no longer plays comes up there
            if self.midi_out.is_some() {
                tr.ext_pedal.retain(|p| {
                    let stays = outside.iter().flatten().any(|o| (o.0, o.1) == (p.0, p.1));
                    if !stays {
                        out.to(p.2, p.0, [0xB0 | p.1, 64, 0]);
                    }
                    stays
                });
            }
            // notes left sounding there when nothing plays any more are let go
            // (nothing plays any more when no clip, key or other track holds a note, nor a MIDI
            // effect one it goes on with: those of another track, of Latch, Note Length or Echo
            // weren't counted, and the synth got a click of a note - #1212)
            let goes_out = !t.output.is_empty() || tr.devs.iter().any(|d| d.on && d.kind == "ext_inst");
            let holds = |tr: &TrackRt| !(tr.events.is_empty() && tr.held.is_empty() && tr.live_held.is_empty() && tr.routed.is_empty()) || tr.devs.iter().any(holds_notes);
            if !tr.ext_on.is_empty() && (t.mute || !goes_out || !holds(tr)) {
                out.let_go(&mut tr.ext_on);
            }
            fill(&mut ctl, per_note, if per_note { &[] } else { &expr_msgs });
            tr.cc_msgs = cc_msgs;
            for d in tr.devs.iter() {
                mpe_control(d, &mut ctl, &mut tr.note_expr);
            }

            // devices (a modulator moves its mapped control here, before the devices after it
            // play this block); with tracks shared out, they run after this loop, several at once
            if parallel {
                tr.ctl = ctl;
                continue;
            }
            let (place, clock) = from.transport(&transport, c0, ready);
            run_devices(tr, t, &ctl, &place, &song, frame0, self.sr, n, place.playing, clock, &self.sc_bus, Some((&mut self.ext_send, &self.in_buf)));
            tr.ctl = ctl;
            post_stage!(ti, t, tr);
        }
        if parallel {
            // this wave's tracks' devices at once over the workers (the audio thread takes a
            // share); a track with the External Audio Effect runs on the audio thread itself
            let ctx = DevCtx { song: &*song as *const Song, frame0, sr: self.sr, n, sc_bus: &self.sc_bus as *const _ };
            // (the kept lists, emptied: their room stays - #571)
            let mut jobs = std::mem::take(&mut self.wave_jobs);
            let mut here = std::mem::take(&mut self.wave_here);
            jobs.clear();
            here.clear();
            for &ti in wave.iter() {
                let t = &song.tracks[ti];
                if t.devices.iter().any(|d| d.kind == "ext_fx" || d.kind == "ext_inst") {
                    here.push(ti);
                } else if let Some(tr) = self.tracks.get_mut(&t.uid) {
                    jobs.push(DevJob { tr: tr as *mut TrackRt, t: t as *const Track, ctx: &ctx as *const DevCtx, place: from.transport(&transport, c0, pdc.sound_lag(ti, t)) });
                }
            }
            if let Some(pool) = self.pool.as_ref() {
                pool.run(&jobs);
            }
            for &ti in here.iter() {
                let t = &song.tracks[ti];
                if let Some(tr) = self.tracks.get_mut(&t.uid) {
                    let ctl = std::mem::take(&mut tr.ctl);
                    let (place, clock) = from.transport(&transport, c0, pdc.sound_lag(ti, t));
                    run_devices(tr, t, &ctl, &place, &song, frame0, self.sr, n, place.playing, clock, &self.sc_bus, Some((&mut self.ext_send, &self.in_buf)));
                    tr.ctl = ctl;
                }
            }
            if jobs.len() >= 2 {
                perf::PARALLEL_BLOCKS.fetch_add(1, Relaxed);
                self.blocks_shared += 1;
            }
            // (the lists go back, emptied, for the next wave: no pointer is kept past it)
            jobs.clear();
            here.clear();
            self.wave_jobs = jobs;
            self.wave_here = here;
            // then, in order, what follows the devices
            for &ti in wave.iter() {
                let t = &song.tracks[ti];
                let Some(tr) = self.tracks.get_mut(&t.uid) else { continue };
                post_stage!(ti, t, tr);
            }
        }
        }
        // (live events past the block's last sample - a controller flood, keys played while no
        // output ran - wait for the next block in their order, the keyboard's other messages with
        // them: piled onto the last sample, a tap's note-off sorted before its note-on and the
        // note hung - #646. Nothing is asked for: the rest moves down in place)
        let done = self.live.len().min(live_n);
        self.live.drain(..done);
        self.live_midi.drain(..midi_n);
        for e in self.live_midi.iter_mut() {
            e.3 = e.3.saturating_sub(live_n);
        }
        // (every track has taken its own; what is left was for tracks that are gone)
        self.live_note_expr.clear();
        self.prev_ret.resize_with(song.returns.len(), || vec![vec![0.0; CHUNK]; 2]);
        // Delay Compensation: the tracks' sum waits for the returns' devices
        lag_block(&mut self.mline, &mut self.mpos, pdc.before_returns, &mut self.master_buf, n);
        if song.surround {
            for k in 0..3 {
                let (line, pos) = &mut self.sur_lag[k];
                lag_block(line, pos, pdc.before_returns, &mut self.sur_buf[k * 2..k * 2 + 2], n);
            }
        }

        // returns
        // (the tracks' sends to one that another return sends on to wait for that one's sound)
        for (k, b) in self.ret_bus.iter_mut().enumerate() {
            if let Some((line, pos)) = self.ret_line.get_mut(k) {
                lag_block(line, pos, pdc.ret_in.get(k).copied().unwrap_or(0), b, n);
            }
        }
        for (ri, t) in song.returns.iter().enumerate() {
            let Some(tr) = self.tracks.get_mut(&t.uid) else { continue };
            if let Some(bus) = self.ret_bus.get(ri) {
                for c in 0..2 {
                    tr.buf[c][..n].copy_from_slice(&bus[c][..n]);
                }
            }
            // its devices as a track's: drawn automation first, then modulators, racks and
            // effects (with their sidechains) in chain order
            // (read where the sound it gets is from - #1583)
            let ready = pdc.ret_ready + pdc.ret_in.get(ri).copied().unwrap_or(0);
            drive(&mut tr.devs, &t.devices, self.ring_beat.is_some() && ready == 0, [from.beat(ready).map(|b| (&t.auto[..], b, b)), None]);
            // (with the sound card's outputs and input: an External Audio Effect on a return
            // passed its sound through dry - #485)
            let (place, clock) = from.transport(&transport, c0, ready);
            run_devices(tr, t, &[], &place, &song, frame0, self.sr, n, place.playing, clock, &self.sc_bus, Some((&mut self.ext_send, &self.in_buf)));
            // kept for tracks that take their sound from this return
            if let Some(p) = self.prev_ret.get_mut(ri) {
                for c in 0..2 {
                    p[c][..n].copy_from_slice(&tr.buf[c][..n]);
                }
            }
            let fader = pdc.ret_fader.get(ri).copied().unwrap_or(0);
            let r_auto = from.beat(fader);
            let (own, wait) = (delay_samples(t, self.sr).0, pdc.ret.get(ri).copied().unwrap_or(0));
            let sends_on = pdc.ret_to.get(ri).filter(|_| feeds(ri, t) != 0);
            if let Some(to) = sends_on {
                // (what it sends on goes before its own wait for the slowest return, and waits only for
                // the rest of what the later one gets: it came late by both - #1740)
                lag_block(&mut tr.dline, &mut tr.dpos, 0, &mut tr.buf, n);
                lag_block(&mut tr.tline, &mut tr.tpos, own, &mut tr.buf, n);
                for c in self.ret_tmp.iter_mut().flatten() {
                    c[..n].fill(0.0);
                }
                // (its own output comes below, and is metered there: not this one)
                let metered = (tr.peak, tr.sq, tr.sq_n);
                mix_out(t, tr, n, SoloOut::of(&solo_state, ri, true), self.xfader, &mut self.ret_tmp, &mut self.ext_tmp, [(from.beat(fader - wait), None); 2], &[], 0, None, self.sr);
                (tr.peak, tr.sq, tr.sq_n) = metered;
                for k in ri + 1..self.ret_bus.len() {
                    let (line, pos) = &mut self.ret_lines[ri][k];
                    lag_block(line, pos, to.get(k).copied().unwrap_or(0), &mut self.ret_tmp[k], n);
                    for (b, v) in self.ret_bus[k].iter_mut().zip(&self.ret_tmp[k]) {
                        b[..n].iter_mut().zip(&v[..n]).for_each(|(b, v)| *b += v);
                    }
                }
                lag_block(&mut tr.pline, &mut tr.ppos, wait, &mut tr.buf, n);
            } else {
                // (nothing old left in the other lines, should they be used again)
                lag_block(&mut tr.tline, &mut tr.tpos, 0, &mut tr.buf, n);
                lag_block(&mut tr.pline, &mut tr.ppos, 0, &mut tr.buf, n);
                for (line, pos) in &mut self.ret_lines[ri] {
                    lag_block(line, pos, 0, &mut tr.buf, n);
                }
                track_delay(tr, own + wait, n);
            }
            let held = if sends_on.is_some() { self.ret_bus.len() } else { ri + 1 };
            // a return sends on to the returns after it (they haven't played yet this block);
            // a send to itself or one before it would feed back, so those buses are held out
            // (swapped with empty places and back: no allocation)
            for (b, h) in self.ret_bus.iter_mut().zip(self.ret_hold.iter_mut()).take(held) {
                std::mem::swap(b, h);
            }
            if t.output == EXT_OUT {
                // (a return sent to Ext. Out: out of its pair, as a track)
                for c in self.ext_tmp.iter_mut() {
                    c[..n].fill(0.0);
                }
                mix_out(t, tr, n, SoloOut::of(&solo_state, ri, true), self.xfader, &mut self.ret_bus, &mut self.ext_tmp, [(r_auto, None); 2], &[], 0, None, self.sr);
                add_to_ext_pair(&mut self.ext_send, t.out_ch as usize, &self.ext_tmp, n);
            } else {
                mix_out(t, tr, n, SoloOut::of(&solo_state, ri, true), self.xfader, &mut self.ret_bus, &mut self.master_buf, [(r_auto, None); 2], &[], 0, song.surround.then_some(&mut self.sur_buf[..]), self.sr);
            }
            for (b, h) in self.ret_bus.iter_mut().zip(self.ret_hold.iter_mut()).take(held) {
                std::mem::swap(b, h);
            }
        }

        // main bus
        if let Some(tr) = self.tracks.get_mut(&song.master.uid) {
            // Main's devices as a track's: automation before them (not a block late), then
            // modulators, racks and effects, sidechains included, on Main's sum
            let held = pdc.ret_ready + pdc.before_returns;
            drive(&mut tr.devs, &song.master.devices, self.ring_beat.is_some() && held == 0, [from.beat(held).map(|b| (&song.master.auto[..], b, b)), None]);
            for c in 0..2 {
                tr.buf[c][..n].copy_from_slice(&self.master_buf[c][..n]);
            }
            let (place, clock) = from.transport(&transport, c0, held);
            run_devices(tr, &song.master, &[], &place, &song, frame0, self.sr, n, place.playing, clock, &self.sc_bus, Some((&mut self.ext_send, &self.in_buf)));
            for c in 0..2 {
                self.master_buf[c][..n].copy_from_slice(&tr.buf[c][..n]);
            }

            let m_auto = from.beat(pdc.total);
            let mvol = match (m_auto, song.master.auto_lane(AutoTarget::Volume)) {
                (Some(b), Some(l)) => AutoTarget::Volume.denorm(&song.master, l.value_at(b)).unwrap_or(song.master.volume_db),
                _ => song.master.volume_db,
            };
            let mpan = match (m_auto, song.master.auto_lane(AutoTarget::Pan)) {
                (Some(b), Some(l)) => AutoTarget::Pan.denorm(&song.master, l.value_at(b)).unwrap_or(song.master.pan),
                _ => song.master.pan,
            };
            // (a modulator on Main aimed at Main's own volume or pan moves it, as on a track -
            // #486)
            let (mvol, mpan) = (modulated(AutoTarget::Volume, &song.master, mvol, tr.mod_vol), modulated(AutoTarget::Pan, &song.master, mpan, tr.mod_pan));
            let g = db_to_gain(mvol);
            let (gl, gr) = pan_gains(mpan);
            for i in 0..n {
                let l = self.master_buf[0][i] * g * gl;
                let r = self.master_buf[1][i] * g * gr;
                self.master_buf[0][i] = l;
                self.master_buf[1][i] = r;
                self.master_peak[0] = self.master_peak[0].max(l.abs());
                self.master_peak[1] = self.master_peak[1].max(r.abs());
            }
            if song.surround {
                // the panned tracks don't go through Main's (stereo) devices: they wait as long
                // as those take, and play at Main's volume
                let mlat = pdc.total.saturating_sub(pdc.ret_ready + pdc.before_returns);
                for k in 0..3 {
                    let (line, pos) = &mut self.sur_lag[3 + k];
                    lag_block(line, pos, mlat, &mut self.sur_buf[k * 2..k * 2 + 2], n);
                }
                for c in self.sur_buf.iter_mut() {
                    for v in c[..n].iter_mut() {
                        *v *= g;
                    }
                }
            }
            // kept for tracks recording or listening to Main (Resampling): in a 5.1 Set with the
            // panned tracks folded down into it (#1426)
            for c in 0..2 {
                self.prev_master[c][..n].copy_from_slice(&self.master_buf[c][..n]);
                if song.surround {
                    for (i, v) in self.prev_master[c][..n].iter_mut().enumerate() {
                        *v += self.sur_buf[c][i] + fold_down(&self.sur_buf, c, i);
                    }
                }
            }
        }

        // Delay Compensation: the cued tracks heard on the cue output wait as long as Main does
        // (the returns and Main's devices), so cue and Main stay together
        lag_block(&mut self.qline, &mut self.qpos, pdc.total.saturating_sub(pdc.ret_ready), &mut self.cue_buf, n);

        // metronome (after the main fader, like a cue click)
        let mut click_at: Option<(usize, bool)> = None;
        let counting = match self.count_in_end {
            Some(end) if a0 < end => true,
            Some(_) => {
                self.count_in_end = None;
                false
            }
            None => false,
        };
        if playing && (self.metronome || counting) {
            // the click interval (Rhythm): every beat, the chosen note value, or (below 0) every
            // bar of the signature in force (count-in: beats)
            let b = if self.click_div < 0.0 && !counting {
                let (_, start, len) = song.bar_info(e0);
                if (start - e0).abs() < 1e-9 { e0 } else { start + len }
            } else {
                let div = if self.click_div > 0.0 && !counting { self.click_div } else { 1.0 };
                (e0 / div).ceil() * div
            };
            // (from the loop's start itself after a wrap, as the notes, and not on the loop's end,
            // which is its start again: the first beat went without a click - #1223)
            // (nor, with the metronome off, on the count-in's own end, inside its last block: the
            // recording's first beat - #1512)
            let counted = !self.metronome && self.count_in_end.is_some_and(|end| b >= end - 1e-9);
            if b < a_lim && !counted {
                let off = (((b - a0) / bpf).max(0.0) as usize).min(n - 1);
                // the bar's first beat clicks higher (time signature changes included)
                let (_, bar_start, _) = song.bar_info(b + 1e-7);
                let down = (bar_start - b).abs() < 1e-6;
                click_at = Some((off, down));
            }
        }
        let sr = self.sr;
        // Sound: 0 Classic (soft sine), 1 Click (short and bright), 2 Wood (hollow, low)
        let (decay_s, f_down, f_up) = match self.click_sound {
            1 => (0.004, 3200.0, 2400.0),
            2 => (0.018, 1050.0, 760.0),
            _ => (0.012, 1760.0, 1175.0),
        };
        let decay = (-1.0 / (decay_s * sr)).exp();
        // Delay Compensation: the click waits as long as the music does
        let click_lag = pdc.total;
        if click_lag == 0 {
            if !self.cline.is_empty() {
                self.cline.clear();
                self.cpos = 0;
            }
        } else if self.cline.len() != click_lag {
            // (within the room reserved for it: nothing asked for here - #592)
            self.cline.clear();
            self.cline.resize(click_lag, 0.0);
            self.cpos = 0;
        }
        for i in 0..n {
            if let Some((off, down)) = click_at
                && off == i {
                    self.click_env = 1.0;
                    self.click_phase = 0.0;
                    self.click_freq = if down { f_down } else { f_up };
                }
            let mut v = 0.0;
            if self.click_env > 1e-4 {
                self.click_phase += std::f32::consts::TAU * self.click_freq / sr;
                let wave = match self.click_sound {
                    1 => self.click_phase.sin().signum() * 0.6,
                    2 => self.click_phase.sin() + 0.35 * (self.click_phase * 2.7).sin(),
                    _ => self.click_phase.sin(),
                };
                v = wave * self.click_env * 0.35 * self.click_vol.max(0.0);
                self.click_env *= decay;
            }
            if click_lag > 0 {
                let k = self.cpos;
                v = std::mem::replace(&mut self.cline[k], v);
                self.cpos = if k + 1 == click_lag { 0 } else { k + 1 };
            }
            if v != 0.0 {
                // the click plays through the cue output when it has its own
                let to = if cue_split { &mut self.cue_buf } else { &mut self.master_buf };
                to[0][i] += v;
                to[1][i] += v;
            }
        }

        // browser preview, at the Main track's cue volume
        let cue_gain = db_to_gain(self.song.cue_db.clamp(-70.0, 6.0));
        if let Some((data, pos)) = &mut self.preview {
            let step = data.sr as f64 / sr as f64;
            let nch = data.ch().len();
            for i in 0..n {
                if *pos as usize >= data.frames() {
                    break;
                }
                for c in 0..2 {
                    let v = sample_lerp(&data.ch()[c.min(nch - 1)], *pos) * 0.7 * cue_gain;
                    if cue_split {
                        self.cue_buf[c][i] += v;
                    } else {
                        self.master_buf[c][i] += v;
                    }
                }
                *pos += step;
            }
            if *pos as usize >= data.frames() {
                self.preview = None;
            }
        }

        if song.surround {
            // Main's two channels (and the click, the preview) are the front left and right; the
            // stereo output gets the six folded down (centre and surrounds at -3 dB)
            for i in 0..n {
                for c in 0..2 {
                    self.sur_buf[c][i] += self.master_buf[c][i];
                    self.master_buf[c][i] = self.sur_buf[c][i] + fold_down(&self.sur_buf, c, i);
                }
                self.master_peak[0] = self.master_peak[0].max(self.master_buf[0][i].abs());
                self.master_peak[1] = self.master_peak[1].max(self.master_buf[1][i].abs());
            }
            if !self.offline {
                for c in self.sur_buf.iter_mut() {
                    for v in c[..n].iter_mut() {
                        *v = v.clamp(-1.0, 1.0);
                    }
                }
            }
        }
        // (held to -1..1 only on the way to the sound card: an offline render - an export, a
        // freeze, a bounce - keeps what is past 0 dB, for a float file or Normalize to scale; it
        // was flat-topped there too - #908. An integer file is held to full scale as it is
        // written.)
        if !self.offline {
            for c in self.master_buf.iter_mut().chain(self.cue_buf.iter_mut()) {
                for v in c[..n].iter_mut() {
                    *v = v.clamp(-1.0, 1.0);
                }
            }
        }
        self.pass(playing, (a0, c0, transport.seconds), bpf, count_in);
        self.frame += n as u64;
        if playing {
            self.beat += span;
            self.clock += span;
        }
    }
}

/// A stretch the transport played without a jump: from frame `frame` (`Rt::frame`), at `beat` of the
/// song and `clock` of the session clock, `bpf` beats a frame. `count_in`: where the count-in it lies
/// in ends.
#[derive(Clone, Copy)]
struct Passed {
    frame: u64,
    beat: f64,
    clock: f64,
    /// the seconds from the song's start, and those of a frame
    secs: f64,
    spf: f64,
    bpf: f64,
    count_in: Option<f64>,
}

/// How many stretches are kept: a new one only at a jump or as the tempo moves on, so this reaches
/// back over any wait there is.
const PASSED_ROOM: usize = 2048;

/// Where the transport is for who listens (`Rt::heard`).
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    pub clock: f64,
    pub beat: f64,
    /// what is left of a count-in (beats)
    pub wait: f64,
}

impl Rt {
    /// This block noted for `heard`: `at` its first beat and clock.
    fn pass(&mut self, playing: bool, (beat, clock, secs): (f64, f64, f64), bpf: f64, count_in: Option<f64>) {
        if !playing {
            // (kept while a render rings out: what was held back still comes - #1583)
            if self.ring_beat.is_none() {
                self.passed.clear();
            }
            return;
        }
        // (one more block of the stretch before, to a hundred-thousandth of a beat - at its end too: the
        // first block at another tempo begins where the last one ended, and was taken for more of it)
        if self.passed.back().is_some_and(|p| {
            let on = (self.frame - p.frame) as f64 * p.bpf;
            p.count_in == count_in && (p.bpf - bpf).abs() * (CHUNK as f64) < 1e-5 && (p.beat + on - beat).abs() < 1e-5 && (p.clock + on - clock).abs() < 1e-5
        }) {
            return;
        }
        if self.passed.len() >= PASSED_ROOM {
            self.passed.pop_front();
        }
        self.passed.push_back(Passed { frame: self.frame, beat, clock, secs, spf: 1.0 / self.sr as f64, bpf, count_in });
    }

    /// The place in the song that is heard now: the transport's own, less Delay Compensation's wait,
    /// which the click and everything else has too. What is played now is played to that - notes
    /// written at the transport's own place came that much late (#1506, #1572). Before the first
    /// sound is heard: where playing started.
    pub fn heard(&self) -> Heard {
        let left = |end: Option<f64>, beat: f64| end.map_or(0.0, |end| (end - beat).max(0.0));
        let at = self.frame.saturating_sub(self.pdc_total as u64);
        match passed_at(&self.passed, at).filter(|_| self.playing && self.pdc_total > 0) {
            Some(p) => Heard { clock: p.clock, beat: p.beat, wait: left(p.count_in, p.beat) },
            None => Heard { clock: self.clock, beat: self.beat, wait: left(self.count_in_end, self.beat) },
        }
    }
}

/// Where the transport was at frame `at` - before its first one, that one; None with none noted.
fn passed_at(passed: &std::collections::VecDeque<Passed>, at: u64) -> Option<Passed> {
    let p = passed.iter().rev().find(|p| p.frame <= at).or(passed.front())?;
    let frame = at.max(p.frame);
    let on = (frame - p.frame) as f64 * p.bpf;
    Some(Passed { frame, beat: p.beat + on, clock: p.clock + on, secs: p.secs + (frame - p.frame) as f64 * p.spf, ..*p })
}

/// How far back from (frame, beat) the transport has played on without a jump, `most` frames at the
/// most, and the beat that was at: not into a count-in, nor past the loop's wrap or a move of the
/// playhead. A tempo that changes meanwhile is no jump.
fn played_on(passed: &std::collections::VecDeque<Passed>, (frame, beat): (u64, f64), most: usize) -> (f64, usize) {
    let (mut from, mut first) = (beat, frame);
    for p in passed.iter().rev() {
        let end = p.beat + first.saturating_sub(p.frame) as f64 * p.bpf;
        if (end - from).abs() > 1e-4 || p.count_in.is_some() || frame - first >= most as u64 {
            break;
        }
        let at = p.frame.max(frame.saturating_sub(most as u64));
        (from, first) = (p.beat + at.saturating_sub(p.frame) as f64 * p.bpf, at);
    }
    (from, (frame - first) as usize)
}

/// Where sound that is held back is from (`render_chunk`): `now` is the transport's beat and session
/// clock at this block's first frame, `frame` (None: it stands), `ring` where a render that rings out
/// ended.
struct Back<'a> {
    song: &'a Song,
    sr: f32,
    passed: &'a std::collections::VecDeque<Passed>,
    now: Option<(f64, f64)>,
    ring: Option<f64>,
    frame: u64,
}

/// What moves a track's controls (`Back::lanes`): the beat its own lanes are read at, and the playing
/// clip's envelopes with where they are read.
type Lanes<'a> = (Option<f64>, Option<(&'a [AutoLane], f64, f64)>);

impl Back<'_> {
    /// The frame, beat and session clock of what is held back `lag` frames; None: the transport
    /// stands, and no lane is in force.
    fn at(&self, lag: usize) -> Option<(u64, f64, f64)> {
        if self.now.is_none() && self.ring.is_none() {
            return None;
        }
        // (ringing out: no further than where the render ended)
        let end = self.ring.filter(|_| self.now.is_none()).unwrap_or(f64::INFINITY);
        if lag > 0 && let Some(p) = passed_at(self.passed, self.frame.saturating_sub(lag as u64)) {
            return Some((p.frame, p.beat.min(end), p.clock));
        }
        self.now.map(|(b, c)| (self.frame, b, c)).or(self.ring.map(|b| (self.frame, b, b)))
    }

    /// What a device whose sound is held back `lag` frames is told of the transport, and the session
    /// clock with it: the place its sound is from. A Pump on Main ducked at the transport's beat, before
    /// the kick it was to make room for had come through (#1753). (A hosted plug-in is told the same, as
    /// it asks for the place of the sound it is given.)
    fn transport(&self, now: &Transport, c0: f64, lag: usize) -> (Transport, f64) {
        if lag == 0 || (self.now.is_none() && self.ring.is_none()) {
            return (*now, c0);
        }
        let Some(p) = passed_at(self.passed, self.frame.saturating_sub(lag as u64)) else { return (*now, c0) };
        // (ringing out: what comes after the render's end was played with nothing running)
        if self.now.is_none() && self.ring.is_some_and(|end| p.beat >= end - 1e-9) {
            return (*now, c0);
        }
        let secs = p.secs;
        let (bar, bar_start, _) = self.song.bar_info(p.beat);
        let (numerator, denominator) = self.song.sig_at(p.beat);
        let tempo = p.bpf * 60.0 * self.sr as f64;
        let tempo = if (tempo - now.tempo).abs() < 1e-6 { now.tempo } else { tempo };
        (Transport { playing: true, tempo, numerator, denominator, samples: (secs * self.sr as f64).round() as i64, seconds: secs, quarters: p.beat, bar_start, bar, ..*now }, p.clock)
    }

    /// The song's beat there.
    fn beat(&self, lag: usize) -> Option<f64> {
        self.at(lag).map(|p| p.1)
    }

    /// What moves track `t`'s controls there: the beat its own lanes are read at - None while a
    /// session clip has it - and the playing clip's envelopes, where in the clip and how long it had
    /// played.
    fn lanes<'t>(&self, t: &'t Track, tr: &TrackRt, lag: usize) -> Lanes<'t> {
        let Some((frame, beat, clock)) = self.at(lag) else { return (None, None) };
        // (ringing out with no wait: the lanes hold, no clip plays)
        if self.now.is_none() && lag == 0 {
            return (Some(beat), None);
        }
        let (playing, arr_off) = if lag == 0 { (tr.playing, tr.arr_off) } else { tr.played.at(frame) };
        let auto_beat = (playing.is_none() && !arr_off).then_some(beat);
        let env = clip_env_at(t, playing, clock, auto_beat).filter(|(c, _, _)| !c.envelopes.is_empty());
        (auto_beat, env.map(|(c, b, e)| (c.envelopes.as_slice(), b, e)))
    }
}

/// What a track played lately - its session clip, and whether that took it over from the
/// arrangement - each with the frame it began at: a launch is heard only when Delay Compensation's
/// wait is over, and the clip before it goes on until then (`Back::lanes`).
#[derive(Default)]
struct Played {
    list: [(u64, Option<PlayState>, bool); 8],
    n: usize,
}

impl Played {
    fn note(&mut self, frame: u64, now: (Option<PlayState>, bool)) {
        if self.n > 0 && (self.list[self.n - 1].1, self.list[self.n - 1].2) == now {
            return;
        }
        if self.n == self.list.len() {
            self.list.copy_within(1.., 0);
            self.n -= 1;
        }
        self.list[self.n] = (frame, now.0, now.1);
        self.n += 1;
    }

    fn at(&self, frame: u64) -> (Option<PlayState>, bool) {
        let list = &self.list[..self.n];
        list.iter().rev().find(|p| p.0 <= frame).or(list.first()).map_or((None, false), |p| (p.1, p.2))
    }
}

/// What side `c` (0 left, 1 right) of a stereo output gets of the centre and the surround channels of
/// the six in `six`, at frame `i`: -3 dB of each.
fn fold_down(six: &[Vec<f32>], c: usize, i: usize) -> f32 {
    std::f32::consts::FRAC_1_SQRT_2 * (six[2][i] + six[4 + c][i])
}

/// The mixer's balance pan (centre 0 dB, the far side fading to silence): craft-libs' pan law
/// `PanLaw::Zero`, the same sum as before, and a NaN pan now sits in the centre.
pub(crate) fn pan_gains(pan: f32) -> (f32, f32) {
    craft_audio_dsp::pan::gains(pan, craft_audio_dsp::pan::PanLaw::Zero)
}

/// Equal-power gain for a crossfader assignment (0 = A, 1 = B) at position `xf`.
fn xfade_gain(assign: u8, xf: f32) -> f32 {
    let a = xf.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    match assign {
        1 => a.cos(),
        2 => a.sin(),
        _ => 1.0,
    }
}

/// What Solo leaves of one track's (or return's) output: whether its own output is off, and
/// which returns take its sends all the same (the soloed ones; empty: no return soloed).
#[derive(Clone, Copy, Default)]
struct SoloOut<'a> {
    off: bool,
    rets: &'a [bool],
}

impl<'a> SoloOut<'a> {
    /// Track (or return, `ret`) `k` under the solo state `solo` (`Rt::solo`).
    fn of(solo: &'a Option<(Vec<bool>, Vec<bool>)>, k: usize, ret: bool) -> Self {
        match solo {
            None => SoloOut::default(),
            Some((tracks, rets)) => {
                let heard = if ret { rets.get(k) } else { tracks.get(k) };
                SoloOut { off: !heard.copied().unwrap_or(true), rets }
            }
        }
    }

    /// Whether send `si` reaches its return: always unless the track's output is off by Solo,
    /// then only to a soloed return.
    fn send_on(&self, si: usize) -> bool {
        !self.off || self.rets.get(si).copied().unwrap_or(false)
    }
}

/// The stereo `src` (its first `n` samples) added into output pair `pair` of the Ext. Out
/// sends (the pair held to those there are): a track's or return's Ext. Out, or the External
/// Audio Effect's send.
fn add_to_ext_pair(ext_send: &mut [Vec<f32>], pair: usize, src: &[Vec<f32>], n: usize) {
    let pair = pair.min(EXT_CH / 2 - 1);
    for c in 0..2 {
        for i in 0..n {
            ext_send[pair * 2 + c][i] += src[c][i];
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn mix_out(t: &Track, tr: &mut TrackRt, n: usize, solo: SoloOut, xf: f32, ret: &mut [Vec<Vec<f32>>], master: &mut [Vec<f32>], [(auto_beat, clip_env), sends_at]: [Lanes; 2], send_pre: &[Track], send_lag: usize, mut sur: Option<&mut [Vec<f32>]>, sr: f32) {
    // (the Track Activator: nothing out, no sends; Solo turns off only the track's own output,
    // its sends to a soloed return still feed it - #757)
    let muted = t.mute;
    let out_off = solo.off;
    // drawn envelopes take over from the static controls while the timeline plays
    let vol_db = match (auto_beat, t.auto_lane(AutoTarget::Volume)) {
        (Some(b), Some(l)) => AutoTarget::Volume.denorm(t, l.value_at(b)).unwrap_or(t.volume_db),
        _ => t.volume_db,
    };
    // a modulator mapped to the mixer moves it around the setting or automation in force
    let vol_db = modulated(AutoTarget::Volume, t, vol_db, tr.mod_vol);
    let clip_lane = |target: AutoTarget, env: Option<(&[AutoLane], f64, f64)>| env.and_then(|(ls, b, e)| ls.iter().find(|l| l.target == target).map(|l| l.value_in_clip(b, e)));
    // a clip's volume envelope scales the track's volume (1 = 100%)
    let clip_vol = clip_lane(AutoTarget::Volume, clip_env).unwrap_or(1.0).clamp(0.0, 1.0);
    let pan = match (clip_lane(AutoTarget::Pan, clip_env), auto_beat, t.auto_lane(AutoTarget::Pan)) {
        (Some(v), _, _) => AutoTarget::Pan.denorm(t, v).unwrap_or(t.pan),
        (None, Some(b), Some(l)) => AutoTarget::Pan.denorm(t, l.value_at(b)).unwrap_or(t.pan),
        _ => t.pan,
    };
    let pan = modulated(AutoTarget::Pan, t, pan, tr.mod_pan);
    // (each send's level worked out where it is used, not gathered into a new list for every
    // track every chunk - #20)
    // (at the place of what comes out of the sends' line below, which it is turned up by)
    let send_val = |si: usize| match (clip_lane(AutoTarget::Send(si), sends_at.1), sends_at.0, t.auto_lane(AutoTarget::Send(si))) {
        (Some(v), _, _) => v,
        (None, Some(b), Some(l)) => l.value_at(b),
        _ => t.sends.get(si).copied().unwrap_or(0.0),
    };
    let g = if muted { 0.0 } else { db_to_gain(vol_db) * clip_vol * xfade_gain(t.xfade, xf) };
    let (gl, gr) = pan_gains(pan);
    // Split Stereo Pan: each channel placed on its own
    let split = t.split_pan.then(|| (pan_gains(t.pan_l), pan_gains(t.pan_r)));
    // Delay Compensation: the sends wait (a track inside a group sends before the group's
    // devices, so its sends wait for them)
    if send_lag == 0 {
        if !tr.sline.is_empty() {
            tr.sline.clear();
            tr.spos = 0;
        }
    } else if tr.sline.len() != send_lag {
        // (within the room reserved for it - #592)
        tr.sline.clear();
        tr.sline.resize(send_lag, [0.0; 4]);
        tr.spos = 0;
    }
    let sends_on = (0..t.sends.len()).any(|si| send_val(si) > 0.0);
    // a track sent "Sends Only" reaches the returns but not the main bus
    let to_main = t.output != "Sends Only";
    // Surround Panner (Main Out 5.1): the track goes to the six channels where it puts it,
    // instead of Main's two (the mixer's pan gives way to it); the LFE gets its low end
    let panner = if sur.is_some() && to_main {
        tr.devs.iter().find(|d| d.on && d.kind == "surround_panner").map(|d| {
            let p = |id: &str, v: f32| d.plugin.param(id).unwrap_or(v);
            let (gl6, gr6) = crate::fx5::panner_gains(p("x", 0.0) / 100.0, p("y", 100.0) / 100.0, p("spread", 50.0) / 100.0);
            let lfe = p("lfe", -70.0);
            (gl6, gr6, if lfe <= -69.9 { 0.0 } else { db_to_gain(lfe) })
        })
    } else {
        None
    };
    let lfe_a = (-std::f32::consts::TAU * 120.0 / sr.max(1.0)).exp();
    // (in pieces of up to CHUNK samples, each step a plain loop over the piece that the
    // compiler turns into four- or eight-at-once instructions; same sums in the same order as
    // one sample at a time)
    let mut start = 0;
    while start < n {
        let m = (n - start).min(CHUNK);
        let end = start + m;
        let mut post_l = [0.0f32; CHUNK];
        let mut post_r = [0.0f32; CHUNK];
        {
            let (b0, b1) = (&tr.buf[0][start..end], &tr.buf[1][start..end]);
            match split {
                _ if panner.is_some() => {
                    for i in 0..m {
                        post_l[i] = b0[i] * g;
                        post_r[i] = b1[i] * g;
                    }
                }
                None => {
                    for i in 0..m {
                        post_l[i] = b0[i] * g * gl;
                        post_r[i] = b1[i] * g * gr;
                    }
                }
                Some(((ll, lr), (rl, rr))) => {
                    for i in 0..m {
                        let (x, y) = (b0[i] * g, b1[i] * g);
                        post_l[i] = x * ll + y * rl;
                        post_r[i] = x * lr + y * rr;
                    }
                }
            }
        }
        // (the meter shows what is heard: nothing while Solo has turned the output off)
        if !out_off {
            tr.peak[0] = post_l[..m].iter().fold(tr.peak[0], |p, v| p.max(v.abs()));
            tr.peak[1] = post_r[..m].iter().fold(tr.peak[1], |p, v| p.max(v.abs()));
            tr.sq[0] += post_l[..m].iter().map(|v| v * v).sum::<f32>();
            tr.sq[1] += post_r[..m].iter().map(|v| v * v).sum::<f32>();
        }
        tr.sq_n += m as u32;
        if out_off {
            // (its own output off by Solo: only its sends below)
        } else if let (true, Some((gl6, gr6, lfe)), Some(sb)) = (to_main, panner.as_ref(), sur.as_mut()) {
            for i in 0..m {
                let (x, y) = (post_l[i], post_r[i]);
                for c in [0usize, 1, 2, 4, 5] {
                    sb[c][start + i] += x * gl6[c] + y * gr6[c];
                }
                if *lfe > 0.0 {
                    let lp = &mut tr.lfe_lp;
                    lp[0] = lfe_a * lp[0] + (1.0 - lfe_a) * (x + y) * 0.5;
                    lp[1] = lfe_a * lp[1] + (1.0 - lfe_a) * lp[0];
                    sb[3][start + i] += lp[1] * lfe;
                }
            }
        } else if to_main {
            for (d, v) in master[0][start..end].iter_mut().zip(&post_l[..m]) {
                *d += v;
            }
            for (d, v) in master[1][start..end].iter_mut().zip(&post_r[..m]) {
                *d += v;
            }
        }
        // (the lag line runs on while every send is down, so a send raised later takes the
        // sound of `send_lag` samples ago, not what was left from when it was last up - #595)
        if sends_on || send_lag > 0 {
            // what the sends take: now, or as it was `send_lag` samples ago
            let mut pre_l = [0.0f32; CHUNK];
            let mut pre_r = [0.0f32; CHUNK];
            pre_l[..m].copy_from_slice(&tr.buf[0][start..end]);
            pre_r[..m].copy_from_slice(&tr.buf[1][start..end]);
            if send_lag > 0 {
                for i in 0..m {
                    let k = tr.spos;
                    let old = tr.sline[k];
                    tr.sline[k] = [pre_l[i], pre_r[i], post_l[i], post_r[i]];
                    tr.spos = if k + 1 == send_lag { 0 } else { k + 1 };
                    [pre_l[i], pre_r[i], post_l[i], post_r[i]] = old;
                }
            }
            for si in (0..t.sends.len()).filter(|_| sends_on) {
                let s = &send_val(si);
                if *s <= 0.0 || !solo.send_on(si) {
                    continue;
                }
                // (a bus held out - a return's send to itself or an earlier one - has no channels)
                let Some(b) = ret.get_mut(si).filter(|b| b.len() >= 2) else { continue };
                // a Pre send takes the sound before the fader (a muted track sends nothing)
                let pre = send_pre.get(si).is_some_and(|r| r.send_pre);
                if pre && muted {
                    continue;
                }
                let (sl, sr) = if pre { (&pre_l, &pre_r) } else { (&post_l, &post_r) };
                for (d, v) in b[0][start..end].iter_mut().zip(&sl[..m]) {
                    *d += v * s;
                }
                for (d, v) in b[1][start..end].iter_mut().zip(&sr[..m]) {
                    *d += v * s;
                }
            }
        }
        start = end;
    }
}

/// A note's velocity within its range: `roll` (0..1) of the way from `vel` to `vel + dev`.
pub(crate) fn range_vel(vel: u8, dev: i8, roll: f32) -> u8 {
    (vel as f32 + dev as f32 * roll).round().clamp(1.0, 127.0) as u8
}

/// A repeatable number in 0..1 for one occurrence of a note (its position on the
/// timeline and its pitch), so each pass of a loop rolls its own chance.
pub(crate) fn chance_roll(beat: f64, pitch: u8) -> f32 {
    let mut h = beat.to_bits() ^ ((pitch as u64) << 56) ^ 0x9E37_79B9_7F4A_7C15;
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    h = h.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    h ^= h >> 33;
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// A block, or its first frames, on the session clock (`c0` to `c1`) and in the arrangement (`a0`
/// to `a1`; its notes from `e0` to `a_lim`, the loop's ends), `n` frames of `bpf` beats.
#[derive(Clone, Copy)]
struct Place {
    c0: f64,
    c1: f64,
    a0: f64,
    a1: f64,
    e0: f64,
    a_lim: f64,
    bpf: f64,
    n: usize,
    /// The notes already sounding here are started too.
    chase: bool,
}

/// A note's velocity under its clip's launch Velocity (-100..100 %).
fn launched_vel(vel: u8, by: i16) -> u8 {
    if by == 0 { vel } else { (vel as i32 * (100 + by as i32) / 100).clamp(1, 127) as u8 }
}

/// How loud note `nt` plays where it comes round at beat `g`, or None when it stays silent there:
/// a note with less than full Chance rolls each time, and Velocity Range has its own roll. The
/// rolls go by the place alone, so a note chased into sounds as it did from its start (#1332).
fn note_now(nt: &crate::model::Note, g: f64) -> Option<u8> {
    if nt.prob < 1.0 && chance_roll(g, nt.pitch) >= nt.prob {
        return None;
    }
    Some(if nt.vel_dev != 0 { range_vel(nt.vel, nt.vel_dev, chance_roll(g + 0.5, nt.pitch)) } else { nt.vel })
}

/// What track `t` plays over `p`: its session clip, or the arrangement.
fn play_part(t: &Track, tr: &mut TrackRt, along: &Along, p: &Place) {
    let &Place { c0, c1, a0, a1, e0, a_lim, bpf, n, chase } = p;
    // (after a loop's wrap the block begins a hair past the loop's start, and its notes with it: they
    // ended that hair late, and where the tempo drops there it was frames enough for a note across a
    // cut to count as still sounding, and the next piece's was left out - #1876)
    let late = a0 - e0;
    if let Some(ps) = tr.playing {
        if let Some(Some(clip)) = t.slots.get(ps.slot) {
            let end = clip_stops_at(clip, ps.started_at);
            // (from where it was launched: a Legato clip's origin lies before that)
            let from = ps.origin.max(ps.started_at);
            if !clip.looping && c0 >= end {
                tr.playing = None;
            } else if !clip.active {
                // a deactivated clip runs silently
            } else if t.kind == TrackKind::Audio {
                mix_audio(clip, ps.origin, from, end, c0, bpf, n, (along, false), &mut tr.aud, &mut tr.buf);
            } else {
                emit_notes(clip, ps.origin, from, end, (c0, 0.0), c1, bpf, n, clip.launch_velocity, &mut tr.events, &mut tr.held);
            }
        }
    } else if !tr.arr_off {
        for ac in &t.arrangement {
            let (s, e) = (ac.start, ac.start + ac.len);
            // a deactivated clip stays silent in the arrangement too
            if e <= a0 || s >= a1 || !ac.clip.active {
                continue;
            }
            let origin = s - ac.offset;
            if t.kind == TrackKind::Audio {
                if s > a0 - bpf {
                    carry_on(&t.arrangement, ac, along.frame, &mut tr.aud);
                }
                mix_audio_faded(&ac.clip, origin, s, e, a0, bpf, n, (along, true), ac.fades(), &mut tr.aud, &mut tr.buf);
            } else {
                if chase {
                    // (up to where `emit_notes` starts)
                    chase_notes(&ac.clip, origin, (s, f64::NEG_INFINITY), e, (e0, 0, late), bpf, &mut tr.events, &mut tr.held);
                }
                // (a piece cut out of a clip: what sounded across the cut goes on in it - #1607)
                // (on the frame the piece before ends its notes on: a hair's breadth short of a whole
                // number, the one before it, and the note still counted as sounding. What the clip it
                // was cut from left out stays out - #1737)
                if ac.chase && s >= e0 && s < a_lim && !(chase && s == e0) {
                    let at = (((s - e0) / bpf + 1e-6) as usize).min(n - 1);
                    chase_notes(&ac.clip, origin, (s, origin + ac.chase_from), e, (s, at, late), bpf, &mut tr.events, &mut tr.held);
                }
                emit_notes(&ac.clip, origin, s, e, (e0, late), a_lim, bpf, n, 0, &mut tr.events, &mut tr.held);
            }
        }
    }
}

/// The sounding clip notes `which` picks end at frame `at` of this block. One that begins there or
/// later doesn't begin at all: its note-off came before its own note-on, ended nothing, and the note
/// hung until Stop (#1580).
fn end_held(held: &mut Vec<(u8, f64, u32)>, ev: &mut Vec<Ev>, at: usize, bpf: f64, which: impl Fn(&(u8, f64, u32)) -> bool) {
    held.retain_mut(|h| {
        if !which(h) {
            return true;
        }
        if let Some(k) = ev.iter().position(|e| e.on && e.offset >= at && (e.pitch, e.id) == (h.0, h.2)) {
            ev.remove(k);
            return false;
        }
        h.1 = h.1.min(at as f64 * bpf);
        true
    });
}

/// Note-ons of `clip` that start in `[t0, t1)` (clipped to the region), with note-offs held. `late`:
/// how far into that the block begins (`Place::e0`). `by`: the clip's launch Velocity.
#[allow(clippy::too_many_arguments)]
fn emit_notes(clip: &Clip, origin: f64, reg_s: f64, reg_e: f64, (t0, late): (f64, f64), t1: f64, bpf: f64, n: usize, by: i16, ev: &mut Vec<Ev>, held: &mut Vec<(u8, f64, u32)>) {
    // a clip that doesn't loop plays up to its End marker
    let l = if clip.looping { clip.length.max(0.0625) } else { crate::model::clip_end(clip) };
    // the first pass runs from the start marker to the loop end (or the clip's end)
    let st = crate::model::clip_start(clip);
    let first = l - st;
    let lo = t0.max(reg_s);
    let mut hi = t1.min(reg_e);
    if !clip.looping {
        hi = hi.min(origin + first);
    }
    if hi <= lo {
        return;
    }
    // the first pass plays the clip from its start to the loop end; every later pass repeats
    // the loop (loop start to loop end)
    let ls = if clip.looping { clip.loop_start.clamp(0.0, l - 0.0625) } else { 0.0 };
    let ll = l - ls;
    let pass_of = |t: f64| -> i64 { if t - origin < first { 0 } else { ((t - origin - first) / ll).floor() as i64 + 1 } };
    let (k0, k1) = (pass_of(lo).max(0), pass_of(hi));
    for k in k0..=k1 {
        let (base, from) = if k == 0 { (origin - st, st) } else { (origin + first + (k - 1) as f64 * ll - ls, ls) };
        for (ni, nt) in clip.notes.iter().enumerate() {
            // (a switched-off note stays in the clip, silent)
            if nt.off || nt.start >= l || nt.start < from {
                continue;
            }
            let g = base + nt.start;
            if g >= lo && g < hi {
                let Some(vel) = note_now(nt, g) else { continue };
                let off_g = (g + nt.len.min(l - nt.start).max(0.01)).min(reg_e);
                let offset = (((g - t0) / bpf).max(0.0) as usize).min(n - 1);
                // retrigger: end a sounding copy of the same pitch first
                end_held(held, ev, offset, bpf, |h| h.0 == nt.pitch);
                // (a note that can't be followed to its end - 1,024 sounding at once - doesn't
                // start: it would never stop)
                if held.len() < 1024 {
                    let id = clip_note_id(clip.id, ni);
                    ev.push(Ev { offset, on: true, pitch: nt.pitch, vel: launched_vel(vel, by), id });
                    held.push((nt.pitch, (off_g - t0 - late).max((offset + 1) as f64 * bpf), id));
                }
            }
        }
    }
}

/// How many sound card outputs the External Audio Effect can send to (pairs 1/2..7/8).
pub const EXT_CH: usize = 8;
/// A track's or return's output naming the sound card's own outputs (the pair is `out_ch`).
pub const EXT_OUT: &str = "Ext. Out";

/// MPE Control's settings on slide (`id` "slide") or pressure ("press"), 0..1: bent by its curve
/// (below 0 slower at first, above 0 faster), then scaled by its amount.
fn mpe_curve(p: &dyn Plugin, id: &str, v: f32) -> f32 {
    let (amt, curve) = if id == "slide" { ("slide_amt", "slide_curve") } else { ("press_amt", "press_curve") };
    let g = |id: &str| p.param(id).unwrap_or(0.0);
    (v.clamp(0.0, 1.0).powf(2f32.powf(-g(curve) / 100.0 * 2.0)) * g(amt) / 100.0).clamp(0.0, 1.0)
}

/// MPE Control on one message: pitch bend scaled by Bend; slide (CC 74) and pressure (channel
/// or key) by `mpe_curve`. Other messages pass unchanged.
fn mpe_shape(p: &dyn Plugin, m: [u8; 3]) -> [u8; 3] {
    let g = |id: &str| p.param(id).unwrap_or(0.0);
    let bent = |id: &str, v: u8| (mpe_curve(p, id, v as f32 / 127.0) * 127.0).round() as u8;
    match m[0] & 0xF0 {
        0xE0 => {
            let off = (((m[2] as i32 & 0x7F) << 7) | (m[1] as i32 & 0x7F)) - 8192;
            let v = ((off as f32 * g("bend_amt") / 100.0).round() as i32).clamp(-8192, 8191) + 8192;
            [m[0], (v & 0x7F) as u8, ((v >> 7) & 0x7F) as u8]
        }
        0xB0 if m[1] == 74 => [m[0], 74, bent("slide", m[2])],
        0xD0 => [m[0], bent("press", m[1]), 0],
        0xA0 => [m[0], m[1], bent("press", m[2])],
        _ => m,
    }
}

/// MPE Control at work on the messages for the devices after it: itself, or each one in a rack
/// of MIDI effects (#1066: in a rack it did nothing). Each note's own expression, for the
/// instruments that take it, the same way (#1328: they are the ones it is meant for).
fn mpe_control(d: &DevRt, ctl: &mut [Ctl], expr: &mut [NoteExpr]) {
    if !d.on {
        return;
    }
    if d.kind == "midi_mpe" {
        for (_, m) in ctl.iter_mut() {
            *m = mpe_shape(&*d.plugin, *m);
        }
        let bend = d.plugin.param("bend_amt").unwrap_or(100.0) / 100.0;
        for (_, _, b, slide, press) in expr.iter_mut() {
            *b *= bend;
            *slide = mpe_curve(&*d.plugin, "slide", *slide);
            *press = mpe_curve(&*d.plugin, "press", *press);
        }
    } else if midi_only_rack(d) {
        let any_solo = d.chains.iter().any(|c| c.solo);
        for x in d.chains.iter().filter(|c| !c.silent(any_solo)).flat_map(|c| &c.devs) {
            mpe_control(x, ctl, expr);
        }
    }
}

/// Tells device `d`, and those in its chains, which bar the song is in.
fn bars_to(d: &mut DevRt, bars: crate::fx::Bars) {
    d.mfx.bars = bars;
    for x in d.chains.iter_mut().flat_map(|c| c.devs.iter_mut()) {
        bars_to(x, bars);
    }
}

/// What MIDI effect `d` does to the block's notes, on a track or in a rack's chain; CC Control's
/// messages go to `cc`. MPE Control does nothing here: it works on the messages (`mpe_control`).
/// (Written out for each of the three places it happens, CC Control and the Monitor did nothing
/// in racks - #1066, #1311.)
fn run_midi_fx(d: &mut DevRt, evs: &mut Vec<Ev>, cc: &mut dyn FnMut([u8; 3]), song: &Song, sr: f32, frame0: u64, n: usize) {
    match d.kind.as_str() {
        "midi_cc" => cc_control_msgs(&*d.plugin, &mut d.mfx, cc),
        "midi_mpe" => {}
        "midi_monitor" => monitor_notes(d, evs),
        // (these keep working between notes: an arpeggio, echoes, held lengths)
        kind if midi_fx_timed(kind) => midi_fx_timed_apply(kind, &*d.plugin, &mut d.mfx, song.tempo, sr, frame0, n, evs),
        kind if !evs.is_empty() => midi_fx_apply(kind, &*d.plugin, song, frame0, evs, &mut d.mfx),
        _ => {}
    }
}

/// MIDI Monitor: everything passes through; it remembers what went by for its display.
fn monitor_notes(d: &mut DevRt, events: &[Ev]) {
    let hold = d.plugin.param("hold").unwrap_or(0.0) >= 0.5;
    for e in events {
        d.mfx.log.push((e.pitch, e.vel, e.on));
        if e.on {
            if !d.mfx.down.contains(&e.pitch) {
                d.mfx.down.push(e.pitch);
            }
        } else if !hold {
            d.mfx.down.retain(|p| *p != e.pitch);
        }
    }
    let over = d.mfx.log.len().saturating_sub(12);
    d.mfx.log.drain(..over);
}

/// The instruments that play among `devs`, racks' included, in a number: which, and whether each
/// is on. Changed, CC Control sends everything again (`forget_sent`).
fn instruments_of(devs: &[DevRt], seed: u64) -> u64 {
    devs.iter().fold(seed, |h, d| {
        let h = if d.instrument { (h ^ d.uid ^ ((d.on as u64) << 63)).wrapping_mul(0x100_0000_01b3).wrapping_add(1) } else { h };
        d.chains.iter().fold(h, |h, c| instruments_of(&c.devs, h))
    })
}

fn forget_sent(devs: &mut [DevRt]) {
    for d in devs {
        d.mfx.cc_sent.clear();
        for c in &mut d.chains {
            forget_sent(&mut c.devs);
        }
    }
}

/// CC Control's messages this block: each of its controls that changed since it last sent
/// (all of them the first time).
fn cc_control_msgs(p: &dyn Plugin, st: &mut MidiFxState, out: &mut dyn FnMut([u8; 3])) {
    let g = |id: &str| p.param(id).unwrap_or(0.0);
    let now = [
        g("modwheel").round() as i32,
        ((g("bend") / 100.0).clamp(-1.0, 1.0) * 8191.0 + 8192.0).round() as i32,
        g("pressure").round() as i32,
        g("cc_a").round() as i32 * 128 + g("val_a").round() as i32,
        g("cc_b").round() as i32 * 128 + g("val_b").round() as i32,
    ];
    if st.cc_sent.len() != now.len() {
        st.cc_sent.clear();
        st.cc_sent.resize(now.len(), -1);
    }
    for (k, v) in now.iter().enumerate() {
        if st.cc_sent[k] == *v {
            continue;
        }
        st.cc_sent[k] = *v;
        let v = *v;
        out(match k {
            0 => [0xB0, 1, v.clamp(0, 127) as u8],
            1 => [0xE0, (v & 0x7F) as u8, ((v >> 7) & 0x7F) as u8],
            2 => [0xD0, v.clamp(0, 127) as u8, 0],
            _ => [0xB0, ((v >> 7) & 0x7F) as u8, (v & 0x7F) as u8],
        });
    }
}

/// Up to nine controller messages, held in place: no list is made for them on the audio thread
/// (#20).
#[derive(Default)]
struct ExprMsgs {
    m: [[u8; 3]; 9],
    n: usize,
}

impl ExprMsgs {
    fn push(&mut self, x: [u8; 3]) {
        if self.n < self.m.len() {
            self.m[self.n] = x;
            self.n += 1;
        }
    }
    fn extend(&mut self, xs: impl IntoIterator<Item = [u8; 3]>) {
        for x in xs {
            self.push(x);
        }
    }
}

impl std::ops::Deref for ExprMsgs {
    type Target = [[u8; 3]];
    fn deref(&self) -> &[[u8; 3]] {
        &self.m[..self.n]
    }
}

/// The MIDI messages for a note's expression this block (see `expression_at`): on the first
/// block the pitch bend range is set to 12 semitones (RPN 0), then pitch bend, CC 74 (slide)
/// and channel pressure; when the expression ends everything goes back to rest and to the
/// usual 2-semitone range.
fn expression_msgs(now: Option<(f32, f32, f32)>, on: &mut bool) -> ExprMsgs {
    // (the null RPN after it: the instrument stops listening, so a later CC 6 is no range)
    let range = |semis: u8| [[0xB0, 101, 0], [0xB0, 100, 0], [0xB0, 6, semis], [0xB0, 38, 0], [0xB0, 101, 127], [0xB0, 100, 127]];
    let bend = |semis: f32| {
        let v = ((semis / 12.0).clamp(-1.0, 1.0) * 8191.0 + 8192.0).round().clamp(0.0, 16383.0) as u16;
        [0xE0, (v & 0x7F) as u8, (v >> 7) as u8]
    };
    let mut out = ExprMsgs::default();
    match now {
        Some((b, slide, press)) => {
            if !*on {
                out.extend(range(12));
                *on = true;
            }
            out.push(bend(b));
            out.push([0xB0, 74, (slide.clamp(0.0, 1.0) * 127.0).round() as u8]);
            out.push([0xD0, (press.clamp(0.0, 1.0) * 127.0).round() as u8, 0]);
        }
        None if *on => {
            *on = false;
            out.push(bend(0.0));
            out.push([0xB0, 74, 64]);
            out.push([0xD0, 0, 0]);
            out.extend(range(2));
        }
        None => {}
    }
    out
}

thread_local! {
    /// Devices made ready outside the engine's lock for the sync about to happen (on the thread
    /// that syncs: the UI's), by id.
    static PREPARED: std::cell::RefCell<HashMap<u64, DevRt>> = std::cell::RefCell::new(HashMap::new());
    /// How many devices syncs on this thread took ready-made (for the tests: counted per thread,
    /// so a test running alongside, syncing its own Set, doesn't add to it - #84).
    static PREPARED_USED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Running devices a sync found the new Set no longer uses, kept to be let go after the
    /// engine's lock is (`let_go_now`): a hosted plug-in shuts down and closes its window when
    /// dropped, and under the lock the audio waited for it (#970).
    static LET_GO: std::cell::RefCell<Vec<DevRt>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Running devices the new Set has in another place, taken out of where they ran for the sync
    /// going on (`take_moved`), by id.
    static MOVED: std::cell::RefCell<HashMap<u64, DevRt>> = std::cell::RefCell::new(HashMap::new());
}

/// Takes the running devices that `song` has in another place - put into a rack (Group), taken out
/// of one, on another track - out of the place they ran in, so the sync puts them in their new one
/// as they are: each place looked only among its own devices, and a hosted plug-in that moved was
/// made anew without the patch it had (#1213). MIDI effects and modulators start afresh, as they
/// always did: what they hold belongs to the notes of their old place, which end there
/// (`let_go_of_gone`). The notes of one that moves are let go, as their note-offs go to the old
/// place.
fn take_moved(tracks: &mut HashMap<u64, TrackRt>, song: &Song) -> HashMap<u64, DevRt> {
    fn homes<'a>(ds: &'a [Device], home: u64, chain: usize, out: &mut Vec<Home<'a>>) {
        for (at, d) in ds.iter().enumerate() {
            out.push(Home { uid: d.uid, home, chain, at, hq: d.hq && crate::oversample::can_oversample(&d.kind), kind: &d.kind });
            for (k, c) in d.chains.iter().chain(d.kit_returns.iter()).enumerate() {
                homes(&c.devices, d.uid, k, out);
            }
        }
    }
    fn walk(ds: &mut Vec<DevRt>, home: u64, new: &[Home], out: &mut HashMap<u64, DevRt>) {
        let mut i = 0;
        while i < ds.len() {
            let d = &mut ds[i];
            for c in d.chains.iter_mut().chain(d.returns.iter_mut()) {
                walk(&mut c.devs, d.uid, new, out);
            }
            let stays = crate::fx::is_midi_fx(&d.kind) || crate::fx::is_modulator(&d.kind) || new.binary_search_by_key(&d.uid, |h| h.uid).map_or(true, |k| new[k].home == home || new[k].hq != d.hq);
            if stays {
                i += 1;
            } else {
                let mut d = ds.remove(i);
                d.notes_off();
                out.insert(d.uid, d);
            }
        }
    }
    let mut new = vec![];
    for t in song.all_tracks() {
        homes(&t.devices, t.uid, 0, &mut new);
    }
    new.sort_unstable_by_key(|h| (h.uid, h.home));
    let mut out = HashMap::new();
    for (uid, tr) in tracks.iter_mut() {
        let_go_of_gone(&mut tr.devs, *uid, &new, &mut tr.owed);
        walk(&mut tr.devs, *uid, &new, &mut out);
    }
    out
}

/// Where the Set being taken has a device: the track or the device it is in, which of its chains,
/// and its place there.
struct Home<'a> {
    uid: u64,
    home: u64,
    chain: usize,
    at: usize,
    hq: bool,
    kind: &'a str,
}

/// The MIDI effects among `ds` (the devices of `home` as they ran) that the Set being taken has no
/// more, has elsewhere, or has on the other side of another MIDI effect or an instrument: they let
/// go of the notes they hold - a latched chord, a Chord's tones, an arpeggio's step - and the
/// note-offs go with the next block to the device after them that stays, or to what follows the
/// chain (`end`): the effect was put aside with them, and the notes sounded until Stop (#1501).
fn let_go_of_gone(ds: &mut [DevRt], home: u64, new: &[Home], end: &mut Vec<Ev>) {
    let place = |d: &DevRt| new.binary_search_by_key(&d.uid, |h| h.uid).ok().map(|k| &new[k]).filter(|h| h.home == home && h.kind == d.kind);
    let notes = |d: &DevRt| d.instrument || d.kind == "rack" || crate::fx::is_midi_fx(&d.kind);
    for i in 0..ds.len() {
        let mut owed = vec![];
        let midi_rack = midi_only_rack(&ds[i]);
        let d = &mut ds[i];
        for c in d.chains.iter_mut() {
            let mut last = vec![];
            let_go_of_gone(&mut c.devs, d.uid, new, &mut last);
            // (what the chains of a MIDI effect rack give goes on after it; an instrument's
            // chain ends with its sound)
            if midi_rack {
                owed.append(&mut last);
            }
        }
        let me = place(&ds[i]);
        if me.is_none() {
            owed.append(&mut ds[i].owed);
        }
        if midi_rack || crate::fx::is_midi_fx(&ds[i].kind) {
            let as_it_was = |(k, x): (usize, &DevRt)| k == i || !notes(x) || place(x).is_none_or(|h| me.is_some_and(|me| h.chain == me.chain && (k < i) == (h.at < me.at)));
            if me.is_none() || !ds.iter().enumerate().all(as_it_was) {
                let_go(&mut ds[i], &mut owed);
            }
        }
        if owed.is_empty() {
            continue;
        }
        match ds[i + 1..].iter_mut().find(|x| place(x).is_some()) {
            Some(x) => x.owed.append(&mut owed),
            None => end.append(&mut owed),
        }
    }
}

/// Devices to let go of once the engine's lock is released (see `LET_GO`).
fn put_aside(devs: impl IntoIterator<Item = DevRt>) {
    LET_GO.with(|v| v.borrow_mut().extend(devs));
}

/// Lets go of the devices syncs on this thread put aside: called with the engine's lock released.
pub(crate) fn let_go_now() {
    let gone = LET_GO.with(|v| std::mem::take(&mut *v.borrow_mut()));
    if gone.is_empty() {
        return;
    }
    // (a hosted plug-in shuts down its window and drawing context when dropped, which can switch
    // the thread's context away from AbleCraft's window: it is put back - #997, as #727. Only when
    // something goes: a knob drag syncs every frame)
    let _keep = crate::glkeep::GlKeep::new();
    drop(gone);
}

/// How many devices syncs on this thread have taken ready-made.
#[cfg(test)]
fn prepared_used() -> usize {
    PREPARED_USED.with(|c| c.get())
}

/// Every device of the Set that the engine doesn't have yet - or has as another kind, or with
/// Hi-Quality the other way (a new instance either way) - made ready (racks' and kits' chains
/// looked into): plug-in created and prepared, its settings and samples handed over (a Cycle
/// Blend analyses its sources then), a rack's chains built. So switching Hi-Quality builds the
/// oversampled effect outside the engine's lock too, and the audio doesn't wait for it.
fn prepare_devices(song: &Song, have: &HashMap<u64, (String, bool)>, sr: f32, offline: bool) -> HashMap<u64, DevRt> {
    fn walk(ds: &[Device], have: &HashMap<u64, (String, bool)>, sr: f32, offline: bool, out: &mut HashMap<u64, DevRt>) {
        for d in ds {
            let hq = d.hq && crate::oversample::can_oversample(&d.kind);
            if have.get(&d.uid).is_none_or(|(kind, h)| *kind != d.kind || *h != hq) {
                // a whole new device (with whatever is inside it, but for what runs already: a
                // device put into a new rack goes on in it - `take_moved`)
                let mut d = d.clone();
                leave_running(&mut d, have);
                if let Some(dr) = sync_devices(vec![], std::slice::from_ref(&d), sr, offline).pop() {
                    out.insert(d.uid, dr);
                }
                continue;
            }
            for c in d.chains.iter().chain(d.kit_returns.iter()) {
                walk(&c.devices, have, sr, offline, out);
            }
        }
    }
    fn leave_running(d: &mut Device, have: &HashMap<u64, (String, bool)>) {
        for c in d.chains.iter_mut().chain(d.kit_returns.iter_mut()) {
            c.devices.retain(|x| !have.contains_key(&x.uid));
            for x in &mut c.devices {
                leave_running(x, have);
            }
        }
    }
    let mut out = HashMap::new();
    for t in song.all_tracks() {
        walk(&t.devices, have, sr, offline, &mut out);
    }
    out
}

/// The devices this engine has switched off after a panic in their code, and the blocks a
/// track's devices panicked in: what the edit fuzz checks after each render (#550).
pub(crate) fn faults(rt: &Rt) -> (Vec<String>, usize) {
    fn walk(ds: &[DevRt], out: &mut Vec<String>) {
        for d in ds {
            if d.faulted {
                out.push(d.kind.clone());
            }
            for c in d.chains.iter().chain(d.returns.iter()) {
                walk(&c.devs, out);
            }
        }
    }
    let mut out = vec![];
    let mut panics = 0;
    for tr in rt.tracks.values() {
        walk(&tr.devs, &mut out);
        panics += tr.panics;
    }
    (out, panics)
}

/// What went wrong while `rt` played `song`: each device switched off after a crash or silenced for
/// numbers that are none (`all`: those too) or refusing to start (#1900), by its name and its track's,
/// and each track that crashed.
/// A render nobody hears being made says it with this: its part is missing from the file (#1486,
/// #1487).
fn render_troubles(rt: &Rt, song: &Song, all: bool) -> Vec<String> {
    fn walk(ds: &[DevRt], song: &Song, track: &str, all: bool, out: &mut Vec<String>) {
        for d in ds {
            let name = || song.find_device(d.uid).map_or_else(|| d.kind.clone(), |x| x.display_name());
            if d.faulted {
                out.push(format!("{} on {track} crashed, and its part is missing from there on", name()));
            } else if d.bad_out && all {
                out.push(format!("{} on {track} gave broken sound, silenced where it did", name()));
            } else if d.on && d.asks.as_ref().is_some_and(|a| a.refused()) {
                out.push(format!("{} on {track} didn't start with its settings, and its part is missing", song.find_device(d.uid).map_or_else(name, crate::missing::plugin_label)));
            }
            for c in d.chains.iter().chain(d.returns.iter()) {
                walk(&c.devs, song, track, all, out);
            }
        }
    }
    let mut out = vec![];
    for t in song.all_tracks() {
        let Some(tr) = rt.tracks.get(&t.uid) else { continue };
        walk(&tr.devs, song, &t.name, all, &mut out);
        if tr.panics > 0 {
            out.push(format!("{} crashed: parts of it are missing", t.name));
        }
    }
    out
}

/// Every device the engine has (in racks' and kits' chains too): its kind and whether it runs
/// Hi-Quality, by id.
fn device_ids(rt: &Rt) -> HashMap<u64, (String, bool)> {
    fn walk(ds: &[DevRt], out: &mut HashMap<u64, (String, bool)>) {
        for d in ds {
            out.insert(d.uid, (d.kind.clone(), d.hq));
            for c in d.chains.iter().chain(d.returns.iter()) {
                walk(&c.devs, out);
            }
        }
    }
    let mut out = HashMap::new();
    for tr in rt.tracks.values() {
        walk(&tr.devs, &mut out);
    }
    out
}

/// Takes the UI's latest Set with the heavy work done outside the engine's lock: the devices it
/// doesn't have yet are made first (loading a plug-in, analysing samples, building a rack can
/// take a while), then the Set goes in under the lock using them - so the audio doesn't wait
/// for them. What wasn't used is let go after the lock is released.
#[cfg(test)]
pub fn sync_song(engine: &std::sync::Mutex<Rt>, song: &Song) {
    sync_song_counted(engine, song, None);
}

/// As `sync_song`; `n` (the screen's hand-over count) is kept with the Set, under the same lock.
pub fn sync_song_counted(engine: &std::sync::Mutex<Rt>, song: &Song, n: Option<u64>) {
    // (over the whole of it: making hosted plug-ins outside the lock, dropping prepared ones the
    // sync didn't use, letting go of removed ones - each can switch the thread's drawing context
    // away from AbleCraft's window; the keeps inside find none of ours current then - #997)
    let _keep = crate::glkeep::GlKeep::new();
    let lock = || match engine.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let (have, sr, offline) = {
        let rt = lock();
        (device_ids(&rt), rt.sr, rt.offline)
    };
    let ready = prepare_devices(song, &have, sr, offline);
    restart::give_patches(engine, song);
    PREPARED.with(|m| *m.borrow_mut() = ready);
    // (the Cycle Blend samples analysed here, outside the lock - #49)
    for t in song.tracks.iter().chain(song.returns.iter()).chain(std::iter::once(&song.master)) {
        crate::cycleblend::warm_analyses(&t.devices);
    }
    // the engine's copy of the Set is made before the lock, and the one it replaces is freed
    // after it (see `Rt::sync_with`)
    let grooved = Arc::new(crate::model::grooved(song));
    let old = {
        let mut rt = lock();
        let old = rt.sync_with(song, grooved);
        // (handed over without a count: unknown - it never matches the screen's count, so a
        // followed tempo is sent again rather than lost)
        rt.song_syncs = n.unwrap_or(u64::MAX);
        old
    };
    drop(old);
    let left = PREPARED.with(|m| std::mem::take(&mut *m.borrow_mut()));
    drop(left);
    let_go_now();
}

/// In `Rt::midi_route`, the "pitch" that says its track let go of every note it passed on.
const ALL_NOTES: u8 = 255;

/// Whether a MIDI effect - itself, or one in a rack's chain - holds notes it goes on with or waits
/// to play.
fn holds_notes(d: &DevRt) -> bool {
    let m = &d.mfx;
    let own = crate::fx::is_midi_fx(&d.kind) && d.kind != "midi_monitor" && (m.sounding.is_some() || !(m.pending.is_empty() && m.held.is_empty() && m.latched.is_empty() && m.became.is_empty() && m.echo_copies.is_empty()));
    d.on && (own || d.chains.iter().any(|c| c.devs.iter().any(holds_notes)))
}

/// `$body` with `$t` the sample type of the sound card format `$fmt`, or `$none` for one of those
/// that aren't in `FORMATS`.
macro_rules! with_format {
    ($fmt:expr, $t:ident => $body:expr, $other:pat => $none:expr) => {
        with_format!(@ $fmt, $t => $body, $other => $none, F32 f32, I32 i32, I24 cpal::I24, F64 f64, U32 u32, U24 cpal::U24, I16 i16, U16 u16, I8 i8, U8 u8)
    };
    (@ $fmt:expr, $t:ident => $body:expr, $other:pat => $none:expr, $($f:ident $ty:ty),*) => {
        match $fmt {
            $(cpal::SampleFormat::$f => {
                type $t = $ty;
                $body
            })*
            $other => $none,
        }
    };
}

/// `v` in the sound card's format `T`, held to what every format has: the largest 24-bit number is
/// just under 1, and 1 itself came out as the smallest one, a loud crack (#1422).
fn card_sample<T: cpal::Sample + cpal::FromSample<f32>>(v: f32) -> T {
    const TOP: f32 = 8_388_607.0 / 8_388_608.0;
    <T as cpal::Sample>::from_sample(v.clamp(-1.0, TOP))
}

/// The sound card formats played and recorded, the best first (as `with_format` has them; what
/// is left of the sound system's are 64-bit whole numbers and DSD).
const FORMATS: [cpal::SampleFormat; 10] = {
    use cpal::SampleFormat::*;
    [F32, I32, I24, F64, U32, U24, I16, U16, I8, U8]
};

/// The setup to open a sound card with: its own default, at `rate` if one is asked for, among
/// what it offers (`offered`, asked only when the default won't do). A setup has as many channels
/// as the default - the list starts with the fewest, and a stereo input was recorded as mono
/// (#1334) - and a format of `FORMATS`: the default's own when it can, else the best there is (a
/// card whose default isn't one of them gave no sound - #1335). Without one at `rate`, one at the
/// default's (the input is converted as it comes in).
fn stream_config(default: cpal::SupportedStreamConfig, offered: impl FnOnce() -> Vec<cpal::SupportedStreamConfigRange>, rate: Option<u32>) -> cpal::SupportedStreamConfig {
    let usable = FORMATS.contains(&default.sample_format());
    if usable && rate.is_none_or(|r| r == default.sample_rate()) {
        return default;
    }
    let mut offered = offered();
    offered.retain(|c| FORMATS.contains(&c.sample_format()));
    offered.sort_by_key(|c| (c.sample_format() != default.sample_format(), FORMATS.iter().position(|f| *f == c.sample_format())));
    let at = |r: u32, same: bool| offered.iter().find(|c| c.min_sample_rate() <= r && r <= c.max_sample_rate() && (!same || c.channels() == default.channels())).map(|c| c.with_sample_rate(r));
    let found = rate.and_then(|r| at(r, true));
    if usable {
        return found.unwrap_or(default);
    }
    // (nothing with the default's channels and rate: any that can be played)
    found
        .or_else(|| at(default.sample_rate(), true))
        .or_else(|| at(default.sample_rate(), false))
        .or_else(|| offered.first().map(|c| c.with_sample_rate(default.sample_rate().clamp(c.min_sample_rate(), c.max_sample_rate()))))
        .unwrap_or(default)
}

/// How many messages to hardware can wait for the music (`Out`).
const LATER_ROOM: usize = 4096;

/// The way out to the MIDI hardware. What the music waits for - Delay Compensation, a track that plays
/// sooner than the others - the hardware waits for too: a message is kept until the frame it is due at
/// (`Rt::out_later`, room made up front), and then sent with its block. With no wait it goes at once.
/// `now` is this block's first frame, `track` whose messages they are (0: the clock's). What waits lies
/// in the order it is due: (frame, track, message).
struct Out<'a> {
    tx: Option<&'a std::sync::mpsc::SyncSender<crate::midi_out::OutMsg>>,
    later: &'a mut std::collections::VecDeque<(u64, u64, crate::midi_out::OutMsg)>,
    now: u64,
    track: u64,
}

impl Out<'_> {
    /// `m` to `port`, `wait` frames from now - never before one of the same track's to the same channel
    /// (or, for the clock, the same port) that still waits: a note-off that overtook its note left it
    /// hanging. (Another track's wait is its own: a track set to play early came as late as the other
    /// one on its channel - #1750)
    fn to(&mut self, wait: usize, port: usize, m: [u8; 3]) {
        let Some(tx) = self.tx else { return };
        let line = |m: &[u8; 3]| if m[0] >= 0xF0 { 0xF0 } else { m[0] & 0x0F };
        let before = self.later.iter().rev().find(|(_, t, x)| *t == self.track && x.0 == port && line(&x.1) == line(&m)).map(|x| x.0);
        let due = before.unwrap_or(0).max(self.now + wait as u64);
        if due <= self.now && before.is_none() {
            let _ = tx.try_send((port, m));
            return;
        }
        // (no room left: the oldest goes early, nothing is lost or asked for)
        if self.later.len() >= LATER_ROOM
            && let Some((_, _, m)) = self.later.pop_front() {
                let _ = tx.try_send(m);
            }
        let at = self.later.iter().rposition(|x| x.0 <= due).map_or(0, |k| k + 1);
        self.later.insert(at, (due, self.track, (port, m)));
    }

    /// Sends what is due before frame `end`, the earliest first.
    fn due(&mut self, end: u64) {
        while self.later.front().is_some_and(|x| x.0 < end) {
            if let (Some((_, _, m)), Some(tx)) = (self.later.pop_front(), self.tx) {
                let _ = tx.try_send(m);
            }
        }
    }

    /// The outside synth `to` was told of an expression that it won't hear the end of: back at rest, with
    /// its usual bend range.
    fn expression_over(&mut self, to: &Option<(usize, u8, usize)>) {
        let Some((port, ch, wait)) = *to else { return };
        for m in expression_msgs(None, &mut true).iter() {
            self.to(wait, port, [m[0] | ch, m[1], m[2]]);
        }
    }

    /// The notes sounding on hardware (`TrackRt::ext_on`) let go, each after its own wait.
    fn let_go(&mut self, ext_on: &mut Vec<(usize, u8, u8, usize)>) {
        for (port, ch, pitch, wait) in ext_on.drain(..) {
            self.to(wait, port, crate::midi_out::note_msg(ch, false, pitch, 0));
        }
    }
}

/// The most notes a track remembers sending to outside gear at once (room made up front).
const EXT_ON_MAX: usize = 256;
/// The most outside synths whose pedal it remembers (it plays two at once at most).
const EXT_PEDALS: usize = 8;
/// `TrackRt::expr_sent` with nothing sent yet: which messages they are, with values none has.
const EXPR_NONE_SENT: [[u8; 3]; 3] = [[0xE0, 0xFF, 0xFF], [0xB0, 74, 0xFF], [0xD0, 0xFF, 0]];

/// A track's MIDI going out to an external port on channel `ch` (MIDI To a port, or the
/// External Instrument): its notes and its controller messages, each in its place among them as
/// for an instrument here (`deliver`), keeping track of the notes left sounding and the pedal left
/// down there so they can be let go.
fn send_midi_out(out: &mut Out, (port, ch, wait): (usize, u8, usize), ctl: &[Ctl], events: &[Ev], ext_on: &mut Vec<(usize, u8, u8, usize)>, pedals: &mut Vec<(usize, u8, usize)>) {
    let mut from = 0;
    for &(at, m) in ctl {
        let to = from + events[from..].iter().take_while(|e| e.offset < at).count();
        send_notes_out(out, (port, ch, wait), &events[from..to], ext_on);
        from = to;
        // (on the channel the track plays there, whatever channel the keyboard sent it on)
        if m[0] < 0xF0 {
            out.to(wait, port, [(m[0] & 0xF0) | ch, m[1], m[2]]);
        }
        if m[0] & 0xF0 == 0xB0 && m[1] == 64 {
            pedals.retain(|p| (p.0, p.1) != (port, ch));
            if m[2] >= 64 && pedals.len() < EXT_PEDALS {
                pedals.push((port, ch, wait));
            }
        }
    }
    send_notes_out(out, (port, ch, wait), &events[from..], ext_on);
}

/// The notes of `send_midi_out`.
fn send_notes_out(out: &mut Out, (port, ch, wait): (usize, u8, usize), events: &[Ev], ext_on: &mut Vec<(usize, u8, u8, usize)>) {
    for e in events {
        if e.on {
            out.to(wait, port, crate::midi_out::note_msg(ch, true, e.pitch, e.vel));
            // (within the room made for it: a track holding more notes than that on outside gear
            // keeps sending them, but no longer remembers the extra ones' ports - #30)
            if ext_on.len() < EXT_ON_MAX {
                ext_on.push((port, ch, e.pitch, wait));
            }
        } else {
            // (to the port and channel its note went to: the track's MIDI To may have changed
            // since, and the old synth would keep it sounding)
            let k = ext_on.iter().position(|x| x.0 == port && x.1 == ch && x.2 == e.pitch).or_else(|| ext_on.iter().position(|x| x.2 == e.pitch));
            // (after as long a wait as its note's, which keeps its length)
            let (p, c, w) = k.map_or((port, ch, wait), |k| (ext_on[k].0, ext_on[k].1, ext_on[k].3));
            out.to(w, p, crate::midi_out::note_msg(c, false, e.pitch, 0));
            if let Some(k) = k {
                ext_on.swap_remove(k);
            }
        }
    }
}

/// The running form of `chains`, taking over what `olds` - the rack's chains as they ran - have in
/// hand. The devices are found by id among all of them, so a chain deleted or moved doesn't make
/// the ones after it new, their state and tails lost (#207). Each chain goes on with the Delay
/// Compensation line (#736) and the held notes (a key zone edited while a key was down left its
/// note hanging - #1421) of the chain that had one of its devices, or else - an empty chain, or one
/// whose devices were all replaced - of the one that was in its place.
fn chains_rt(olds: Vec<ChainRt>, chains: &[Chain], sr: f32, offline: bool) -> Vec<ChainRt> {
    let mut pool: Vec<DevRt> = vec![];
    let mut hands = vec![];
    for c in olds {
        hands.push(Some((c.devs.iter().map(|d| d.uid).collect::<Vec<_>>(), c.lag, c.lag_pos, c.let_in)));
        pool.extend(c.devs);
    }
    let mut out: Vec<ChainRt> = chains.iter().map(|ch| chain_rt(&mut pool, ch, sr, offline)).collect();
    put_aside(pool);
    let same = |ch: &Chain, uids: &[u64]| ch.devices.iter().any(|d| uids.contains(&d.uid));
    let was: Vec<Option<usize>> = chains.iter().map(|ch| hands.iter().position(|h| h.as_ref().is_some_and(|h| same(ch, &h.0)))).collect();
    for (k, c) in out.iter_mut().enumerate() {
        let from = was[k].or_else(|| Some(k).filter(|k| !was.contains(&Some(*k))));
        if let Some((_, lag, lag_pos, let_in)) = from.and_then(|i| hands.get_mut(i)).and_then(Option::take) {
            (c.lag, c.lag_pos, c.let_in) = (lag, lag_pos, let_in);
        }
    }
    out
}

/// A chain's running form, its devices taken from `pool` (`chains_rt`).
fn chain_rt(pool: &mut Vec<DevRt>, ch: &Chain, sr: f32, offline: bool) -> ChainRt {
    ChainRt {
        evs: Vec::with_capacity(256),
        ctl: Vec::with_capacity(512),
        expr: Vec::with_capacity(256),
        let_in: 0,
        lag: vec![],
        lag_pos: 0,
        devs: sync_devices_from(pool, &ch.devices, sr, offline),
        gain: if ch.vol_db <= -69.9 { 0.0 } else { db_to_gain(ch.vol_db) },
        pan: ch.pan,
        mute: ch.mute,
        solo: ch.solo,
        buf: vec![vec![0.0; CHUNK]; 2],
        zone: ch.clone_zones(),
    }
}

/// Builds (or keeps) the running devices for `devices`: a device already running keeps its
/// state; new ones are made and prepared; every one gets the model's settings. Racks get their
/// chains the same way.
fn sync_devices(mut old: Vec<DevRt>, devices: &[Device], sr: f32, offline: bool) -> Vec<DevRt> {
    let out = sync_devices_from(&mut old, devices, sr, offline);
    // (the ones no longer used are let go after the lock - #970)
    put_aside(old);
    out
}

/// As `sync_devices`, taking the running devices from `old` and leaving the ones not used there.
fn sync_devices_from(old: &mut Vec<DevRt>, devices: &[Device], sr: f32, offline: bool) -> Vec<DevRt> {
    let mut out = Vec::with_capacity(devices.len());
    for d in devices {
                let hq = d.hq && crate::oversample::can_oversample(&d.kind);
                // (one that ran in another place first)
                let same = |x: &DevRt| x.kind == d.kind && x.hq == hq;
                let moved = MOVED.with(|m| m.borrow_mut().remove(&d.uid)).filter(same);
                let pos = if moved.is_some() { None } else { old.iter().position(|x| x.uid == d.uid && same(x)) };
                // a device made ready outside the engine's lock (see `Engine::sync_song`)
                let ready = if pos.is_none() && moved.is_none() { PREPARED.with(|m| m.borrow_mut().remove(&d.uid)).filter(same) } else { None };
                if ready.is_some() {
                    PREPARED_USED.with(|c| c.set(c.get() + 1));
                }
                let mut dr = match (pos, moved.or(ready)) {
                    (Some(p), _) => old.remove(p),
                    (None, Some(x)) => x,
                    (None, None) => {
                        let Some((p, asks)) = crate::fx::create_asking(&d.kind) else { continue };
                        // Hi-Quality: the effect inside the oversampler, at twice the rate
                        let mut p: Box<dyn Plugin> = if hq { Box::new(crate::oversample::Oversampled::new(p)) } else { p };
                        p.set_offline(offline);
                        // (its settings before it is made ready: `prepare` starts it there. Sent only
                        // afterwards, a render's or a new device's first 20 ms glided from the
                        // defaults - a Gain at -96 dB began at full level - #1325)
                        if !crate::plugins::is_hosted(&d.kind) {
                            for (pi, v) in p.info().params.iter().zip(&d.params) {
                                p.set_param(pi.id, *v);
                            }
                        }
                        // Hosted plug-ins: their saved internal state (a blob taken at the last
                        // save) carries its own parameter values, so after restoring it the
                        // push-cache is filled from the plug-in instead of pushing model values
                        // over the restored state. It comes before `prepare`, which reads the
                        // latency: read before it, a saved look-ahead wasn't counted (#1736).
                        let patch = d.state.as_deref().filter(|_| crate::plugins::is_hosted(&d.kind));
                        let mut trust_plugin = patch.is_some_and(|st| p.load_state(st));
                        p.prepare(sr, CHUNK, 2);
                        // (one that takes its state only once it is started)
                        if let Some(st) = patch.filter(|_| !trust_plugin) {
                            trust_plugin = restart::load_patch(&mut *p, asks.as_ref(), st, sr);
                        }
                        let instrument = p.info().is_instrument;
                        let scope = if crate::fx::wants_scope(&d.kind) { vec![0.0; SCOPE_LEN] } else { vec![] };
                        let release = releases(p.info(), sr);
                        let mut dr = DevRt { release, sounding: Vec::with_capacity(if instrument { 256 } else { 0 }), owed: vec![], retiring: None, quiet: 0, uid: d.uid, kind: d.kind.clone(), hit_chain: None, hits: 0, patch_no: d.patch_no, patched: None, asks, restarted: None, returns: vec![], kit_sep: vec![], sc_src: None, sc_lag: 0, sc_line: vec![], sc_pos: 0, kit_lag: vec![], work: vec![], faulted: false, bad_out: false, retry_failed: false, hq, plugin: p, instrument, on: true, ran: false, cache: vec![], sample_ptr: 0, scope, scope_pos: 0, gr: 0.0, peak: 0.0, peak_lr: [0.0; 2], points: Vec::with_capacity(96), mfx: MidiFxState::of(&d.kind), mod_targets: vec![], mod_phase: 0.0, mod_env: 0.0, mod_out: 0.0, mod_src: [0.0, 0.0, 0.5, 0.0, 0.0, 0.0], mod_stage: 0, mod_held: 0, automated: [0; 4], driven: [0; 4], rest: vec![], chains: vec![], macro_maps: vec![] };
                        if crate::plugins::is_hosted(&d.kind) {
                            dr.rest = vec![(0.0, None); dr.plugin.info().params.len()];
                        }
                        if trust_plugin {
                            // (the Set's own values count as already sent: the restored patch is
                            // the plug-in's truth, and those values - its defaults when it was
                            // added, mostly 0 - were sent over it below, which silenced a reopened
                            // Set's Surge XT. A value changed from here on is still sent.)
                            let info = dr.plugin.info();
                            dr.cache = info.params.iter().enumerate().map(|(i, pi)| d.params.get(i).copied().unwrap_or_else(|| dr.plugin.param(pi.id).unwrap_or(pi.default))).collect();
                        }
                        dr
                    }
                };
                // a plug-in given another patch while it runs (Reset to Defaults, and its Undo): it
                // takes that, and the Set's values count as sent, as when it is made (#1419)
                if dr.patch_no != d.patch_no {
                    dr.patch_no = d.patch_no;
                    // (given to it before this sync, with the engine's lock released)
                    let given = dr.patched.take().filter(|(no, _)| *no == d.patch_no).map(|(_, ok)| ok);
                    if let Some(st) = d.state.as_deref().filter(|_| crate::plugins::is_hosted(&d.kind))
                        && given.unwrap_or_else(|| restart::load_patch(&mut *dr.plugin, dr.asks.as_ref(), st, sr))
                    {
                        dr.cache = dr.plugin.info().params.iter().zip(&d.params).map(|(_, v)| *v).collect();
                        // (a control an envelope has goes back to the new patch's value, not the
                        // old one's - #1513)
                        for (i, pi) in dr.plugin.info().params.iter().enumerate().take(256) {
                            if (dr.driven[i / 64] | dr.automated[i / 64]) >> (i % 64) & 1 == 1
                                && let Some(r) = dr.rest.get_mut(i) {
                                    *r = (dr.plugin.param(pi.id).unwrap_or(pi.default), d.params.get(i).copied());
                                }
                        }
                    }
                }
                // Hi-Quality switched (a new instance, the other way round): the old one rings its
                // tail out beside the new one instead of stopping dead
                if let Some(p) = old.iter().position(|x| x.uid == d.uid && x.kind == d.kind && x.hq != hq && !x.instrument) {
                    let mut o = old.remove(p);
                    // (an effect that doesn't say how long its tail is - a delay, a resonator -
                    // gets a generous one; the last of it fades, so it never stops with a click)
                    let tail = match o.plugin.tail_samples() {
                        0 => (sr * RING_OUT_DEFAULT_S) as usize,
                        t => t,
                    };
                    let left = (tail + CHUNK).min((sr * 10.0) as usize);
                    // lined up with the new instance: an old one sooner than the new one (Hi-Quality
                    // switched on) has its output wait the difference; one later than the new one
                    // (switched off) is run that far ahead on silence, here, its output let go - Delay
                    // Compensation skips those samples on the rest of the Set as the latency drops
                    let (new_l, old_l) = (dr.plugin.latency(), o.plugin.latency());
                    let wait = new_l.saturating_sub(old_l);
                    let ahead = old_l.saturating_sub(new_l);
                    if ahead > 0 {
                        let mut skip = vec![vec![0.0; ahead]; 2];
                        o.plugin.process(&mut skip, ahead);
                    }
                    let line = if wait > 0 { vec![vec![0.0; wait]; 2] } else { vec![] };
                    dr.retiring = Some(Retiring { plugin: o.plugin, left, buf: vec![vec![0.0; CHUNK]; 2], line, pos: 0 });
                }
                // (one that has rung out is let go here, on the thread that syncs - and so is one
                // whose device is switched off: its frozen tail would come back when it is
                // switched on again)
                if dr.retiring.as_ref().is_some_and(|r| r.left == 0) || !d.on {
                    dr.retiring = None;
                }
                // (one that failed is tried again once it is switched off and on)
                // (its code can fail again: caught here too - this runs on the interface's
                // thread, under the engine's lock - and then it stays switched off)
                // (tried once per switching off: one that fails again is counted - the interface says
                // so - and left alone until it is switched on and off again)
                if d.on {
                    dr.retry_failed = false;
                }
                if !d.on && dr.faulted && !dr.retry_failed {
                    let p = &mut dr.plugin;
                    dr.faulted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.reset())).is_err();
                    if dr.faulted {
                        dr.retry_failed = true;
                        count_panic();
                    }
                }
                if dr.on && !d.on && dr.instrument && !dr.faulted {
                    let p = &mut dr.plugin;
                    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.all_notes_off())).is_err() {
                        // (counted like every other caught panic, so the interface shows it - #575)
                        count_panic();
                        dr.faulted = true;
                    }
                }
                dr.on = d.on;
                dr.sc_src = d.sidechain;
                // (the buffer a sidechain key waits in, made here, not on the audio thread)
                if dr.sc_src.is_some() && dr.work.len() < 2 {
                    dr.work = vec![vec![0.0; CHUNK]; 2];
                }
                dr.mod_targets = d.mod_targets();
                let info = dr.plugin.info();
                if dr.cache.len() != info.params.len() {
                    dr.cache = vec![f32::NAN; info.params.len()];
                }
                for (i, pi) in info.params.iter().enumerate() {
                    if let Some(v) = d.params.get(i)
                        && dr.cache[i] != *v {
                            dr.plugin.set_param(pi.id, *v);
                            dr.cache[i] = *v;
                        }
                }
                if d.kind == "drum_kit" {
                    // a kit gets one sample per pad: pick the pad, then hand over its sample
                    let ptr = d.pads.iter().enumerate().fold(1usize, |h, (i, p)| {
                        let a = p.as_ref().and_then(|a| a.data.as_ref()).map(|a| Arc::as_ptr(a) as usize).unwrap_or(0);
                        h.wrapping_mul(31).wrapping_add(a ^ i)
                    });
                    if ptr != dr.sample_ptr {
                        for i in 0..crate::fx::KIT_PADS {
                            let src = d.pads.get(i).and_then(|p| p.as_ref()).and_then(|a| a.data.clone()).map(|a| a.sample.clone() as Arc<dyn SampleSource>);
                            dr.plugin.set_param("target_pad", i as f32);
                            dr.plugin.set_sample(src);
                        }
                        dr.sample_ptr = ptr;
                    }
                    // and each pad's own mixing (level, pan, mute, solo, choke, tuning)
                    let mut kit_sep = vec![];
                    for i in 0..crate::fx::KIT_PADS {
                        let m = d.pad_mix.get(i).copied().unwrap_or_default();
                        dr.plugin.set_param("target_pad", i as f32);
                        dr.plugin.set_param("pad_vol", m.vol);
                        dr.plugin.set_param("pad_pan", m.pan);
                        dr.plugin.set_param("pad_mute", if m.mute { 1.0 } else { 0.0 });
                        dr.plugin.set_param("pad_solo", if m.solo { 1.0 } else { 0.0 });
                        dr.plugin.set_param("pad_choke", m.choke as f32);
                        dr.plugin.set_param("pad_tune", m.tune);
                        // whether this pad plays apart: through effects of its own, or into the
                        // kit's returns
                        let fx = d.chains.iter().position(|c| c.key_lo as usize == i && !c.devices.is_empty());
                        let sends = if d.kit_returns.is_empty() { [0.0; 2] } else { m.sends };
                        let apart = fx.is_some() || sends.iter().any(|v| *v > 1e-4);
                        dr.plugin.set_param("pad_fx", if apart { 1.0 } else { 0.0 });
                        if apart {
                            kit_sep.push((i, fx, sends));
                        }
                    }
                    dr.kit_sep = kit_sep;
                    // (the buffer each pad playing apart is worked in)
                    if !dr.kit_sep.is_empty() && dr.work.len() < 2 {
                        dr.work = vec![vec![0.0; CHUNK]; 2];
                    }
                    // the macros' mappings: the kit applies them itself, so a macro moved by
                    // automation or a modulator is heard straight away
                    dr.plugin.set_param("map_clear", 0.0);
                    for mm in &d.macro_maps {
                        dr.plugin.set_param("map_mac", mm.mac as f32);
                        dr.plugin.set_param("map_pad", mm.chain as f32);
                        dr.plugin.set_param("map_ctl", mm.param as f32);
                        dr.plugin.set_param("map_lo", mm.lo);
                        dr.plugin.set_param("map_hi", mm.hi);
                        dr.plugin.set_param("map_push", 0.0);
                    }
                } else if d.kind == "multi_sampler" || d.kind == "cycle_blend" {
                    // a Multi Sampler gets its zones (handed over again only when they change)
                    let key = d.zones.iter().enumerate().fold(17usize, |h, (i, z)| {
                        let a = z.sample.data.as_ref().map(|a| Arc::as_ptr(a) as usize).unwrap_or(0);
                        let bits = [z.key_lo as u32, z.key_hi as u32, z.root as u32, z.vel_lo as u32, z.vel_hi as u32, z.tune.to_bits(), z.gain_db.to_bits(), z.pan.to_bits(), z.looped as u32, z.start as u32, z.end as u32, z.warp as u32, (z.beats as f32).to_bits(), z.loop_start as u32, z.one_shot as u32, z.track.to_bits()];
                        bits.iter().fold(h.wrapping_mul(31).wrapping_add(a ^ i), |h, b| h.wrapping_mul(131).wrapping_add(*b as usize))
                    });
                    if key != dr.sample_ptr {
                        dr.plugin.set_param("zone_clear", 1.0);
                        for (i, z) in d.zones.iter().enumerate() {
                            dr.plugin.set_param("target_zone", i as f32);
                            dr.plugin.set_sample(z.sample.data.clone().map(|a| a.sample.clone() as Arc<dyn SampleSource>));
                            // (start and end in 4096s and the rest: an f32 holds frame numbers
                            // exactly only up to 16.7 million)
                            let (sk, sr_) = ((z.start / 4096) as f32, (z.start % 4096) as f32);
                            let (ek, er) = ((z.end / 4096) as f32, (z.end % 4096) as f32);
                            let (lk, lr) = ((z.loop_start / 4096) as f32, (z.loop_start % 4096) as f32);
                            // (the editor stores the beats when Warp is switched on; 120 BPM only
                            // stands in if none are stored)
                            let beats = z.warp_beats(120.0) as f32;
                            for (id, v) in [("z_lo", z.key_lo as f32), ("z_hi", z.key_hi as f32), ("z_root", z.root as f32), ("z_vlo", z.vel_lo as f32), ("z_vhi", z.vel_hi as f32), ("z_tune", z.tune), ("z_gain", z.gain_db), ("z_pan", z.pan), ("z_loop", if z.looped { 1.0 } else { 0.0 }), ("z_start_k", sk), ("z_start_r", sr_), ("z_end_k", ek), ("z_end_r", er), ("z_warp", if z.warp { 1.0 } else { 0.0 }), ("z_beats", beats), ("z_ls_k", lk), ("z_ls_r", lr), ("z_one_shot", if z.one_shot { 1.0 } else { 0.0 }), ("z_track", z.track)] {
                                dr.plugin.set_param(id, v);
                            }
                        }
                        dr.sample_ptr = key;
                    }
                } else {
                    let data = d.sample.as_ref().and_then(|a| a.data.clone());
                    let ptr = data.as_ref().map(|a| Arc::as_ptr(a) as usize).unwrap_or(0);
                    if ptr != dr.sample_ptr {
                        let src: Option<Arc<dyn SampleSource>> = data.map(|a| a.sample.clone() as Arc<dyn SampleSource>);
                        dr.plugin.set_sample(src);
                        dr.sample_ptr = ptr;
                    }
                }
                // (a drum kit keeps its pads' own effects as chains too, one per pad)
                if d.is_rack() || d.kind == "drum_kit" {
                    dr.chains = chains_rt(std::mem::take(&mut dr.chains), &d.chains, sr, offline);
                    if d.is_rack() {
                        // (each map pointed at the running device by its id: one that can't load
                        // here - a plug-in not installed - is left out of the running chain, and
                        // by place the macros moved the devices after it - #764; a map to the
                        // missing one moves nothing)
                        dr.macro_maps = d
                            .macro_maps
                            .iter()
                            .filter_map(|m| {
                                let uid = d.chains.get(m.chain)?.devices.get(m.dev)?.uid;
                                let at = dr.chains.get(m.chain)?.devs.iter().position(|x| x.uid == uid)?;
                                Some(crate::model::MacroMap { dev: at, ..*m })
                            })
                            .collect();
                        dr.instrument = d.rack_has_instrument();
                    }
                }
                // a drum kit's own return chains
                if d.kind == "drum_kit" {
                    dr.returns = chains_rt(std::mem::take(&mut dr.returns), &d.kit_returns, sr, offline);
                }
                out.push(dr);
            }
    out
}

/// An instrument's sound for the block - on a track or in a rack's chain: a drum kit with pads
/// that have their own effects or sends plays those through them.
fn play_instrument(d: &mut DevRt, buf: &mut [Vec<f32>], n: usize, transport: &Transport, sr: f32, sc_bus: &HashMap<u64, Vec<Vec<f32>>>) {
    if d.kind == "drum_kit" && !d.kit_sep.is_empty() {
        kit_with_pad_fx(d, buf, n, transport, sr, sc_bus);
    } else {
        d.plugin.process(buf, n);
    }
}

/// A drum kit whose pads may have their own effects: the pads without play together, then each
/// pad with effects plays on its own through them (at its chain's level and pan, muted with
/// it) and joins the rest.
fn kit_with_pad_fx(d: &mut DevRt, buf: &mut [Vec<f32>], n: usize, transport: &Transport, sr: f32, sc_bus: &HashMap<u64, Vec<Vec<f32>>>) {
    d.plugin.set_param("render_only", -2.0);
    d.plugin.process(buf, n);
    // Delay Compensation inside the kit: every pad waits for the slowest pad's effects, the
    // pads' sum for the slowest return, each return for the slowest of them
    let (slow_pads, slow_rets) = kit_latency(d, sr);
    d.kit_lag.resize_with(d.kit_sep.len() + 2, || (vec![], 0));
    {
        let (line, pos) = &mut d.kit_lag[0];
        lag_block(line, pos, slow_pads, buf, n);
    }
    // (the pad's buffer is the kit's own, made when it synced, and the returns gather what is
    // sent to them in their own buffers: nothing is asked for here)
    let mut pad = std::mem::take(&mut d.work);
    if pad.len() < 2 || pad.iter().any(|c| c.len() < n) {
        pad = vec![vec![0.0f32; n.max(CHUNK)]; 2];
    }
    for rc in d.returns.iter_mut() {
        for c in rc.buf.iter_mut() {
            c[..n].fill(0.0);
        }
    }
    for k in 0..d.kit_sep.len() {
        let (p, fx, sends) = d.kit_sep[k];
        d.plugin.set_param("render_only", p as f32);
        d.plugin.process(&mut pad, n);
        let mine = fx.and_then(|ci| d.chains.get(ci)).map_or(0, |c| chain_effects_latency(&c.devs, sr));
        // through the pad's own effects, at their chain's level and pan
        if let Some(ch) = fx.and_then(|ci| d.chains.get_mut(ci)) {
            for dv in ch.devs.iter_mut() {
                if dv.on && !dv.instrument {
                    transport_to(dv, transport);
                    // (as any effect: a panic or a not-a-number output is caught here, on the
                    // pad's effect - not passed on to reset the whole kit every block; a keyed one
                    // gets its key, as on a track or in a rack's chain - it got none - #823)
                    let sc = dv.sc_src.and_then(|s| sc_bus.get(&s));
                    run_keyed(dv, &mut pad, n, sc);
                    probe_update(dv, &pad, n);
                }
            }
            let (gl, gr) = pan_gains(ch.pan);
            let g = if ch.mute { 0.0 } else { ch.gain };
            for i in 0..n {
                pad[0][i] *= g * gl;
                pad[1][i] *= g * gr;
            }
        }
        {
            let (line, pos) = &mut d.kit_lag[2 + k];
            lag_block(line, pos, slow_pads - mine, &mut pad, n);
        }
        for i in 0..n {
            buf[0][i] += pad[0][i];
            if buf.len() > 1 {
                buf[1][i] += pad[1][i];
            }
        }
        // and into the kit's returns, as much as its sends say
        for (k, rc) in d.returns.iter_mut().enumerate() {
            let s = sends.get(k).copied().unwrap_or(0.0);
            if s > 0.0 {
                for c in 0..2 {
                    for i in 0..n {
                        rc.buf[c][i] += pad[c][i] * s;
                    }
                }
            }
        }
    }
    d.work = pad;
    // the pads' sum waits for the returns' effects
    if !d.returns.is_empty() {
        let (line, pos) = &mut d.kit_lag[1];
        lag_block(line, pos, slow_rets, buf, n);
    }
    // the returns play what was sent to them and join the kit's sound
    for rc in d.returns.iter_mut() {
        for dv in rc.devs.iter_mut() {
            if dv.on && !dv.instrument {
                transport_to(dv, transport);
                // (a keyed effect in a return gets its key - #823)
                let sc = dv.sc_src.and_then(|s| sc_bus.get(&s));
                run_keyed(dv, &mut rc.buf, n, sc);
                probe_update(dv, &rc.buf, n);
            }
        }
        let mine = chain_effects_latency(&rc.devs, sr);
        lag_block(&mut rc.lag, &mut rc.lag_pos, slow_rets - mine, &mut rc.buf, n);
        let (gl, gr) = pan_gains(rc.pan);
        let g = if rc.mute { 0.0 } else { rc.gain };
        for i in 0..n {
            buf[0][i] += rc.buf[0][i] * g * gl;
            if buf.len() > 1 {
                buf[1][i] += rc.buf[1][i] * g * gr;
            }
        }
    }
    d.plugin.set_param("render_only", -1.0);
}

/// A track's devices for one block: its modulators move their controls, its instruments play
/// the block's notes, its effects work on the sound - in chain order. Runs on the audio thread,
/// or on a worker thread when tracks are shared out (`ext` is then None: the External Audio
/// Effect only works on the audio thread's pass).
#[allow(clippy::too_many_arguments)]
fn run_devices(tr: &mut TrackRt, t: &Track, ctl: &[Ctl], transport: &Transport, song: &Song, frame0: u64, sr: f32, n: usize, playing: bool, c0: f64, sc_bus: &HashMap<u64, Vec<Vec<f32>>>, ext: Ext) {
    // the track's instruments - AbleCraft's own and the borrowed Poly Synth and sampler - play in
    // its tuning, which they read through `soundcraft_dsp::tune_cents`, on whichever thread runs it
    let tuning = tr.tuning.take();
    // (a panic in a device's code is caught here, on every path - the worker pool, one thread,
    // the External Audio Effect's track: the track is silent for the block and the audio goes on)
    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| soundcraft_dsp::with_tuning(tuning.as_deref(), || run_devices_tuned(tr, t, ctl, transport, song, frame0, sr, n, playing, c0, sc_bus, ext)))).is_ok();
    if !ok {
        count_panic();
        for c in tr.buf.iter_mut() {
            c.fill(0.0);
        }
    }
    tr.tuning = tuning;
}

#[allow(clippy::too_many_arguments)]
fn run_devices_tuned(tr: &mut TrackRt, t: &Track, ctl: &[Ctl], transport: &Transport, song: &Song, frame0: u64, sr: f32, n: usize, playing: bool, c0: f64, sc_bus: &HashMap<u64, Vec<Vec<f32>>>, ext: Ext) {
    tr.mod_vol = None;
    tr.mod_pan = None;
    std::mem::swap(&mut tr.mods, &mut tr.mods_before);
    tr.mods.clear();
    run_devices_in_order(tr, t, ctl, transport, song, frame0, sr, n, playing, c0, sc_bus, ext);
}

#[allow(clippy::too_many_arguments)]
fn run_devices_in_order(tr: &mut TrackRt, t: &Track, ctl: &[Ctl], transport: &Transport, song: &Song, frame0: u64, sr: f32, n: usize, playing: bool, c0: f64, sc_bus: &HashMap<u64, Vec<Vec<f32>>>, mut ext: Ext) {
    for di in 0..tr.devs.len() {
        if crate::fx::is_modulator(&tr.devs[di].kind) {
            if tr.devs[di].on && !tr.devs[di].faulted {
                // the MIDI modulators hear the keyboard's controllers, CC Control and the
                // notes' expression too (a panic in one switches it off)
                let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| modulate(tr, di, t, n, sr, song.tempo, playing, (transport.quarters, c0), ctl))).is_ok();
                if !ok {
                    tr.devs[di].faulted = true;
                    tr.devs[di].mod_out = 0.0;
                    count_panic();
                }
            } else {
                tr.devs[di].mod_out = 0.0;
            }
            continue;
        }
        let d = &mut tr.devs[di];
        // (a device that failed gets nothing more; the transport with a panic caught)
        if !d.faulted && std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| transport_to(d, transport))).is_err() {
            d.faulted = true;
            count_panic();
        }
        if d.kind == "rack" {
            // a rack plays its chains (notes for an instrument rack, sound for an effect rack)
            // and mixes them; a MIDI effect rack has done its work already
            // (a rack that failed passes its sound through, as its latency - 0 - says)
            if d.on && !d.faulted && !midi_only_rack(d) {
                process_rack(d, &tr.events, ctl, NoteCtx { held: &tr.live_held, mods: [&tr.mods, &tr.mods_before], expr: &tr.note_expr, sc_bus }, &mut tr.buf, n, transport, song, frame0, sr);
                probe_update(d, &tr.buf, n);
            }
            continue;
        }
        if d.instrument && d.kind == "ext_inst" {
            // External Instrument: the synth's sound back from the chosen input (only on the
            // audio thread's pass; its notes went out before the devices)
            if !d.on {
                continue;
            }
            let Some((_, in_buf)) = ext.as_mut() else { continue };
            let back = input_channels(in_buf, d.plugin.param("from").unwrap_or(0.0).round() as u8, n);
            let gain = db_to_gain(d.plugin.param("gain").unwrap_or(0.0));
            for c in 0..2 {
                for i in 0..n {
                    tr.buf[c][i] = back[c].get(i).copied().unwrap_or(0.0) * gain;
                }
            }
            probe_update(d, &tr.buf, n);
        } else if d.instrument {
            if !d.on {
                continue;
            }
            if d.faulted {
                for c in tr.buf.iter_mut() {
                    let m = n.min(c.len());
                    c[..m].fill(0.0);
                }
                continue;
            }
            // (a panic in its code - notes, controllers, expression or sound - switches it off:
            // see `DevRt::faulted`)
            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // a MIDI keyboard's pitch bend, mod wheel, sustain pedal and pressure, for a track
                // hearing live input
                deliver(&mut *d.plugin, &mut d.sounding, &tr.events, ctl, &tr.live_held, n);
                // each sounding note's own expression, for an instrument that takes it (by the
                // note's id: it reaches the note through a MIDI effect that moved it)
                if !tr.note_expr.is_empty() && d.plugin.per_note_expression() {
                    for &(note, id, bend, slide, press) in &tr.note_expr {
                        d.plugin.note_expression_id(note, id, bend, slide, press);
                    }
                }
                // instruments replace the buffer contents with their output (a drum kit with
                // pads that have their own effects plays those through them)
                play_instrument(d, &mut tr.buf, n, transport, sr, sc_bus);
            }))
            .is_ok();
            if !ok {
                fault(d, &mut tr.buf);
            } else {
                not_a_number_out(d, &mut tr.buf, n);
            }
            probe_update(d, &tr.buf, n);
        } else if d.on && d.kind == "ext_fx" {
            // out to the chosen output pair, back from the chosen input (only on the audio
            // thread's own pass: a Set with this device doesn't share its work out)
            let Some((ext_send, in_buf)) = ext.as_mut() else { continue };
            let g = |id: &str| d.plugin.param(id).unwrap_or(0.0);
            add_to_ext_pair(&mut ext_send[..], g("to").round() as usize, &tr.buf, n);
            let back = input_channels(in_buf, g("from").round() as u8, n);
            let (gain, wet) = (db_to_gain(g("gain")), (g("mix") / 100.0).clamp(0.0, 1.0));
            for c in 0..2 {
                for i in 0..n.min(back[c].len()) {
                    tr.buf[c][i] = tr.buf[c][i] * (1.0 - wet) + back[c][i] * gain * wet;
                }
            }
            probe_update(d, &tr.buf, n);
        } else if d.on {
            let sc = d.sc_src.and_then(|src| sc_bus.get(&src));
            run_keyed(d, &mut tr.buf, n, sc);
            probe_update(d, &tr.buf, n);
        }
    }
}

/// The sidechain key `k` copied into the device's own buffer (`d.work`, made when it synced)
/// and held back `d.sc_lag` samples, as long as Delay Compensation says. The caller gives the
/// buffer back to `d.work` once it is used.
#[inline]
fn lagged_key(d: &mut DevRt, k: &[Vec<f32>], n: usize) -> Vec<Vec<f32>> {
    let mut key = std::mem::take(&mut d.work);
    if key.len() < k.len() || key.iter().any(|c| c.len() < n) {
        key = vec![vec![0.0; n.max(CHUNK)]; k.len().max(2)];
    }
    for (dst, src) in key.iter_mut().zip(k) {
        let m = n.min(src.len());
        dst[..m].copy_from_slice(&src[..m]);
        dst[m..n].fill(0.0);
    }
    let lag = d.sc_lag;
    lag_block(&mut d.sc_line, &mut d.sc_pos, lag, &mut key, n);
    key
}

/// Hands an effect in a rack chain its sidechain key, held back as long as Delay Compensation
/// says (`sc_lag`, worked out for chain devices too), as `run_keyed` does for a track's own -
/// else the ducking led the sound it ducks (#579).
fn keyed_sidechain(d: &mut DevRt, k: &[Vec<f32>], n: usize) {
    if d.sc_lag == 0 && d.sc_line.is_empty() {
        d.plugin.sidechain(k, n);
        return;
    }
    let key = lagged_key(d, k, n);
    d.plugin.sidechain(&key, n);
    d.work = key;
}

/// `run_effect` with the sidechain key held back as long as Delay Compensation says (so the
/// key lines up with the sound reaching the device).
fn run_keyed(d: &mut DevRt, buf: &mut [Vec<f32>], n: usize, sc: Option<&Vec<Vec<f32>>>) {
    match sc {
        Some(k) if d.sc_lag > 0 || !d.sc_line.is_empty() => {
            let key = lagged_key(d, k, n);
            run_effect(d, buf, n, Some(&key));
            d.work = key;
        }
        _ => run_effect(d, buf, n, sc),
    }
}

/// The sound card input brought to the output's rate as it comes in (when the card can't run
/// at it): a straight line between the input's frames, `step` input frames per output frame.
struct Resample {
    step: f64,
    pos: f64,
    prev: [f32; 2],
}

impl Resample {
    /// One input frame in; the output frames that fall up to it out.
    fn feed(&mut self, cur: [f32; 2], mut out: impl FnMut([f32; 2])) {
        if (self.step - 1.0).abs() < 1e-12 {
            out(cur);
            return;
        }
        while self.pos <= 1.0 {
            let k = self.pos as f32;
            out([self.prev[0] + (cur[0] - self.prev[0]) * k, self.prev[1] + (cur[1] - self.prev[1]) * k]);
            self.pos += self.step;
        }
        self.pos -= 1.0;
        self.prev = cur;
    }
}

/// Whether the first `n` samples of every channel are silent (below -120 dB).
fn is_quiet(buf: &[Vec<f32>], n: usize) -> bool {
    buf.iter().all(|c| c[..n.min(c.len())].iter().all(|v| v.abs() < 1e-6))
}

/// Effects that make sound with nothing coming in, so they never rest: the Looper plays back,
/// the Signal Generator and Vinyl make their own sound, the External Audio Effect hears the
/// sound card; modulators and MIDI effects don't process audio at all.
pub(crate) fn may_rest(kind: &str) -> bool {
    !matches!(kind, "looper" | "signal_generator" | "vinyl" | "ext_fx") && !crate::fx::is_modulator(kind) && !crate::fx::is_midi_fx(kind) && !crate::plugins::is_hosted(kind)
}

/// How long an old instance rings out when its effect doesn't say (seconds), and the fade at
/// the end of every ring-out (samples).
const RING_OUT_DEFAULT_S: f32 = 4.0;
const RING_OUT_FADE: usize = 2_048;

/// An effect instance let go when Hi-Quality was switched (see `DevRt::retiring`): it plays on
/// with silence in for `left` more samples - its tail - into its own buffer, added to the new
/// instance's output. Its output waits `line`'s length more (the new instance's latency less its
/// own: Delay Compensation lines the track up for the new one), so the tail lands in step; one
/// later than the new instance was run ahead when it was let go.
struct Retiring {
    plugin: Box<dyn Plugin>,
    left: usize,
    buf: Vec<Vec<f32>>,
    line: Vec<Vec<f32>>,
    pos: usize,
}

/// The transport for the next block, to a device and to an instance of it ringing out (so a
/// tempo-synced delay's tail keeps following the tempo).
fn transport_to(d: &mut DevRt, t: &Transport) {
    d.plugin.set_transport(t);
    if let Some(r) = d.retiring.as_mut() {
        r.plugin.set_transport(t);
    }
}

/// Adds a retiring instance's tail to `buf` (nothing once it has rung out; it is let go at the
/// next sync, on the thread that syncs - not here on the audio thread).
fn ring_out(d: &mut DevRt, buf: &mut [Vec<f32>], n: usize) {
    let Some(r) = d.retiring.as_mut().filter(|r| r.left > 0) else { return };
    // (the last `RING_OUT_FADE` samples fade away)
    let fade = 1.0 / RING_OUT_FADE as f32;
    let ch = buf.len().min(r.buf.len());
    let n = n.min(r.buf.iter().map(|b| b.len()).min().unwrap_or(0));
    for b in r.buf[..ch].iter_mut() {
        b[..n].fill(0.0);
    }
    r.plugin.process(&mut r.buf[..ch], n);
    let d = r.line.first().map_or(0, |l| l.len());
    for c in 0..ch {
        for i in 0..n {
            let mut x = r.buf[c][i];
            if d > 0
                && let Some(l) = r.line.get_mut(c) {
                    std::mem::swap(&mut x, &mut l[(r.pos + i) % d]);
                }
            let left = r.left.saturating_sub(i);
            buf[c][i] += if left < RING_OUT_FADE { x * left as f32 * fade } else { x };
        }
    }
    if d > 0 {
        r.pos = (r.pos + n) % d;
    }
    r.left = r.left.saturating_sub(n);
}

/// A device's output with a sample that isn't a number (or is infinite) - from a NaN coming in,
/// a setting, its own maths: those samples are silenced so they go no further into the mix, and
/// the device is reset, so the NaN doesn't stay in its delay lines and filters for good. (Its
/// reset with a panic caught; nothing more is done while its output is clean.)
fn not_a_number_out(d: &mut DevRt, buf: &mut [Vec<f32>], n: usize) {
    let mut bad = false;
    for c in buf.iter_mut() {
        let m = n.min(c.len());
        for v in c[..m].iter_mut() {
            if !v.is_finite() {
                *v = 0.0;
                bad = true;
            }
        }
    }
    if bad {
        d.bad_out = true;
        let p = &mut d.plugin;
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.reset())).is_err() {
            d.faulted = true;
            count_panic();
        }
    }
}

/// A device whose code panicked: switched off from now on (`DevRt::faulted`), its block silent,
/// and counted for the interface to say so.
fn fault(d: &mut DevRt, buf: &mut [Vec<f32>]) {
    d.faulted = true;
    count_panic();
    for c in buf.iter_mut() {
        c.fill(0.0);
    }
}

/// Runs an audio effect on `buf` - unless it is resting: an effect that has had silence in and
/// silence out for a few blocks in a row (its reverb or echo tail has died away) is skipped
/// until sound comes in again, which saves a lot in a big Set where most tracks are quiet at
/// any moment. Hosted plug-ins always run (some make sound of their own).
fn run_effect(d: &mut DevRt, buf: &mut [Vec<f32>], n: usize, sc: Option<&Vec<Vec<f32>>>) {
    // (one that panicked before is passed by: the sound goes on through)
    if d.faulted {
        return;
    }
    // (an old instance still ringing out keeps the effect awake)
    let ringing = d.retiring.as_ref().is_some_and(|r| r.left > 0);
    let rest_ok = perf::REST.load(Relaxed) && may_rest(&d.kind) && sc.is_none() && !ringing;
    let in_quiet = rest_ok && is_quiet(buf, n);
    // (`quiet` counts silent samples in and out; it rests only once they outlast its tail - a
    // delay's first repeat or a reverb's predelay can be silent a long while - and never with
    // Freeze on: three blocks were 192 samples, and a 500 ms echo was lost - #203)
    if in_quiet && d.quiet as usize >= rest_after(d, n) {
        return;
    }
    // (a panic in the effect's code is caught: silence for the block, the audio goes on - for
    // the returns' and the Main track's effects too, which no other guard covers)
    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if let Some(k) = sc {
            d.plugin.sidechain(k, n);
        }
        d.plugin.process(buf, n);
        ring_out(d, buf, n);
    }))
    .is_ok();
    if !ok {
        fault(d, buf);
    } else {
        not_a_number_out(d, buf, n);
    }
    d.quiet = if in_quiet && is_quiet(buf, n) { d.quiet.saturating_add(n as u32) } else { 0 };
}

/// How many silent samples (in and out) an effect waits before it rests: its tail and latency,
/// three blocks at least; never while it holds a frozen sound.
fn rest_after(d: &DevRt, n: usize) -> usize {
    if d.plugin.param("freeze").is_some_and(|v| v >= 0.5) {
        return usize::MAX;
    }
    // (and till its Release is over: a compressor rested sooner held down what came after a pause,
    // however long that was - #1604)
    let release = d.release.map_or(0.0, |(id, a_ms)| d.plugin.param(id).unwrap_or(0.0) * a_ms) as usize;
    rest_wait(d.plugin.as_ref(), n).max(release)
}

/// The control by which an effect lets go of the sound before, if it is one in ms called Release, and
/// how many samples each of them takes (`dsp_common::fallen`).
fn releases(info: &'static soundcraft_dsp::PluginInfo, sr: f32) -> Option<(&'static str, f32)> {
    let p = info.params.iter().find(|p| p.id == "release" && p.unit == soundcraft_dsp::Unit::Ms)?;
    (!info.is_instrument).then_some((p.id, crate::dsp_common::fallen(1_000.0, sr) as f32 / 1_000.0))
}

/// `rest_after` for an effect that holds nothing frozen, nor the sound before with a Release.
pub(crate) fn rest_wait(p: &dyn Plugin, n: usize) -> usize {
    (p.tail_samples() + p.latency()).max(3 * n.max(1))
}

impl DevRt {
    /// Lets go of every note this device holds - and, for a rack, every instrument in its
    /// chains (racks inside racks too), so Stop leaves nothing hanging inside a rack.
    fn notes_off(&mut self) {
        // (never one that failed, and with a panic caught: Stop runs this on the window's thread
        // - #1067)
        if self.instrument && !self.faulted {
            let p = &mut self.plugin;
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.all_notes_off())).is_err() {
                self.faulted = true;
                count_panic();
            }
        }
        // (a MIDI modulator's keys go up too: their note-offs never come, and the count stayed
        // too high for good - #1058)
        self.mod_held = 0;
        if self.mod_stage != 0 {
            self.mod_stage = 3;
        }
        // (every note it had is let go: none is left to hold a note-off back)
        self.sounding.clear();
        self.owed.clear();
        // a MIDI effect forgets the keys it holds and the notes it was to play: the instruments
        // after it let every note go here too, so its note-offs aren't needed, but its steps ran
        // on with the transport stopped (#641), and Chord's record of held keys stayed (#843)
        self.mfx.forget_notes();
        for c in &mut self.chains {
            c.let_in = 0;
            for d in &mut c.devs {
                d.notes_off();
            }
        }
    }
}

/// A rack's chain while it plays: its devices, its mix, and its own buffer.
pub struct ChainRt {
    /// The notes reaching the chain this block, a list kept from block to block (#20)
    evs: Vec<Ev>,
    /// The controller messages and the notes' expression for its devices, kept likewise
    ctl: Vec<Ctl>,
    expr: Vec<NoteExpr>,
    /// A MIDI effect rack's chain: the pitches it let in and that are held (a bit each)
    let_in: u128,
    /// Delay Compensation inside a rack: this chain waits for the rack's slowest chain
    lag: Vec<Vec<f32>>,
    lag_pos: usize,
    devs: Vec<DevRt>,
    gain: f32,
    pan: f32,
    mute: bool,
    solo: bool,
    buf: Vec<Vec<f32>>,
    /// the chain's zones (a chain with no devices, kept only for them)
    zone: Chain,
}

/// A rack whose every chain holds only MIDI effects (a MIDI effect rack): it works on the
/// notes, before the instrument, and leaves the sound alone.
fn midi_only_rack(d: &DevRt) -> bool {
    d.kind == "rack" && !d.chains.is_empty() && d.chains.iter().all(|c| !c.devs.is_empty() && c.devs.iter().all(|x| crate::fx::is_midi_fx(&x.kind)))
}

/// A MIDI effect rack on this block's notes: every playing chain (On, Solo, its key and
/// velocity zones and the Chain Selector, as for any rack) takes the notes through its own
/// MIDI effects; what all the chains give comes out together.
/// `cc`: where a CC Control in a chain sends its messages.
#[allow(clippy::too_many_arguments)]
fn apply_midi_rack(d: &mut DevRt, events: &mut Vec<Ev>, cc: &mut dyn FnMut([u8; 3]), song: &Song, sr: f32, frame0: u64, n: usize) {
    let any_solo = d.chains.iter().any(|c| c.solo);
    let selector = d.plugin.param("chain_sel").unwrap_or(0.0);
    // (lists kept from block to block: the block's notes copied to the rack's spare list, the
    // chains' results back on the track's own, each chain's on its own - new lists in every
    // block with notes before, and the track's kept list swapped out for good - #645)
    let mut input = std::mem::take(&mut d.mfx.scratch);
    input.clear();
    input.extend_from_slice(events);
    events.clear();
    let out = events;
    // (the note-off of a note no chain let in goes by, to end that note alone, by its id: down
    // since before the rack came, outside its zones, it was kept here and the note hung - #1502)
    let took = |c: &ChainRt, e: &Ev| c.let_in & (1u128 << (e.pitch & 0x7F)) != 0 || (e.pitch >= c.zone.key_lo.min(c.zone.key_hi) && e.pitch <= c.zone.key_lo.max(c.zone.key_hi));
    out.extend(input.iter().filter(|e| !e.on && e.id != 0 && !d.chains.iter().any(|c| took(c, e))));
    let mut hit = None;
    for (ci, ch) in d.chains.iter_mut().enumerate() {
        // (a muted chain - or one another's solo leaves out - starts no notes, but its note-offs,
        // and those its effects are holding back, still come out: the notes it changed would
        // hang otherwise)
        let silent = ch.silent(any_solo);
        let sel_gain = crate::model::chain_select_gain(&ch.zone, selector);
        let z = &ch.zone;
        let (klo, khi) = (z.key_lo.min(z.key_hi), z.key_lo.max(z.key_hi));
        let (vlo, vhi) = (z.vel_lo.min(z.vel_hi), z.vel_lo.max(z.vel_hi));
        let mut evs = std::mem::take(&mut ch.evs);
        evs.clear();
        // (a note-off of a note the chain let in gets through whatever its key zone is now: the
        // zone edited while the key was held left it hanging - #1065)
        for e in &input {
            let bit = 1u128 << (e.pitch & 0x7F);
            let zone = e.pitch >= klo && e.pitch <= khi;
            if e.on && zone && !silent && e.vel >= vlo && e.vel <= vhi && sel_gain > 0.0 {
                ch.let_in |= bit;
                evs.push(*e);
            } else if !e.on && (zone || ch.let_in & bit != 0) {
                ch.let_in &= !bit;
                evs.push(*e);
            }
        }
        if evs.iter().any(|e| e.on) {
            hit = Some(ci);
        }
        for dv in ch.devs.iter_mut() {
            take_owed(&mut dv.owed, &mut evs);
            if !dv.on {
                let_go(dv, &mut evs);
                continue;
            }
            // (CC Control, MPE Control - `mpe_control` - and the Monitor, as on the track itself
            // - #1066)
            // (nothing from a silent chain: it says it all again when the chain comes back - #1226)
            if dv.kind == "midi_cc" && silent {
                dv.mfx.cc_sent.clear();
            } else {
                run_midi_fx(dv, &mut evs, cc, song, sr, frame0, n);
            }
        }
        if silent {
            evs.retain(|e| !e.on);
        }
        out.append(&mut evs);
        ch.evs = evs;
    }
    out.sort_unstable_by_key(|e| (e.offset, e.on));
    d.mfx.scratch = input;
    if hit.is_some() {
        d.hit_chain = hit;
        d.hits = d.hits.wrapping_add(1);
    }
}

impl ChainRt {
    /// Whether the chain makes no sound: muted, or left out by another's Solo.
    fn silent(&self, any_solo: bool) -> bool {
        self.mute || (any_solo && !self.solo)
    }
}

/// Every device that stops running with the Set just taken - switched off, or in a chain muted or
/// left out by another's Solo - starts from silence when it runs again: what an Echo or a reverb
/// still held played out then, however long after (#1225). Not a Looper, whose loop is what the
/// person recorded, nor a frozen sound, and not a hosted plug-in, whose reset is its own affair.
fn silence_stopped(devs: &mut [DevRt], here: bool) {
    for d in devs {
        let runs = here && d.on;
        // (a hosted plug-in keeps what it holds - its reset would be heard as a gap in some - but
        // the keys and the pedal down go up, there and in every instrument: their note-offs don't
        // reach it while it doesn't run, and the notes went on when it ran again - #1425, #1526)
        if d.ran && !runs && (d.instrument || crate::plugins::is_hosted(&d.kind)) {
            d.notes_off();
        }
        if d.ran && !runs && !d.faulted && d.kind != "looper" && !crate::plugins::is_hosted(&d.kind) && !crate::fx::is_midi_fx(&d.kind) && !crate::fx::is_modulator(&d.kind) && d.plugin.param("freeze").is_none_or(|v| v < 0.5) {
            let p = &mut d.plugin;
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.reset())).is_err() {
                count_panic();
                d.faulted = true;
            }
            d.retiring = None;
            d.quiet = 0;
        }
        d.ran = runs;
        let any_solo = d.kind == "rack" && d.chains.iter().any(|c| c.solo);
        for c in d.chains.iter_mut().chain(d.returns.iter_mut()) {
            let silent = c.silent(any_solo);
            silence_stopped(&mut c.devs, runs && !silent);
        }
    }
}

/// The track's live notes held now and each sounding note's own expression (see `TrackRt`),
/// passed into a rack so its chains' instruments get them as a track's own would.
#[derive(Clone, Copy)]
struct NoteCtx<'a> {
    held: &'a [(u8, u32)],
    /// What the track's modulators move this block, and moved the block before (`TrackRt::mods`).
    mods: [&'a [Moved]; 2],
    expr: &'a [NoteExpr],
    /// The sidechain keys of this block (by source track), for effects in the rack's chains.
    sc_bus: &'a HashMap<u64, Vec<Vec<f32>>>,
}

/// An instrument that takes each note's own expression - itself, or one inside a rack's chain.
fn takes_note_expr(d: &DevRt) -> bool {
    d.on && d.instrument && (d.plugin.per_note_expression() || d.chains.iter().any(|c| c.devs.iter().any(takes_note_expr)))
}

/// Message `m` after the `said` ones in front of the others in `ctl`.
fn in_front(ctl: &mut Vec<Ctl>, said: &mut usize, m: [u8; 3]) {
    ctl.insert(*said, (0, m));
    *said += 1;
}

/// A rack plays: its macros move the controls they are mapped to, then each chain plays the
/// notes (an instrument rack, from silence) or the sound coming in (an effect rack) through
/// its devices, and the chains are mixed with their volume and pan (mute and solo as on a
/// mixer).
#[allow(clippy::too_many_arguments)]
fn process_rack(d: &mut DevRt, events: &[Ev], ctl: &[Ctl], notes: NoteCtx, buf: &mut [Vec<f32>], n: usize, transport: &Transport, song: &Song, frame0: u64, sr: f32) {
    // (the macros' control names are fixed: no text is built, nor the map list copied, on the
    // audio thread)
    const MACRO_IDS: [&str; 8] = ["macro1", "macro2", "macro3", "macro4", "macro5", "macro6", "macro7", "macro8"];
    // (a rack with no chains yet leaves the sound as it is: the empty sum of no chains was
    // written over it, silencing the track - #701)
    if d.chains.is_empty() {
        return;
    }
    let macros: [f32; 8] = std::array::from_fn(|k| d.plugin.param(MACRO_IDS[k]).unwrap_or(0.0));
    for m in d.macro_maps.iter() {
        let Some(dv) = d.chains.get_mut(m.chain).and_then(|c| c.devs.get_mut(m.dev)) else { continue };
        let info = dv.plugin.info();
        let Some(pi) = info.params.get(m.param) else { continue };
        let t = macros.get(m.mac as usize).copied().unwrap_or(0.0) / 127.0;
        // (a modulator mapped to the same control moves it around where the macro has it: the macro's value
        // was written over it each block - #1754. Those after the rack moved it in the block before, and
        // add to those before it - #1878)
        let [now, before] = notes.mods;
        let moved = now.iter().find(|x| x.0 == dv.uid && x.1 as usize == m.param).map_or(0.0, |x| x.3) + moved_after(before, dv.uid, m.param);
        let v = pi.from_normalized(((m.lo + (m.hi - m.lo) * t).clamp(0.0, 1.0) + moved).clamp(0.0, 1.0));
        dv.plugin.set_param(pi.id, v);
        if let Some(c) = dv.cache.get_mut(m.param) {
            *c = v;
        }
    }
    let inst = d.instrument;
    let any_solo = d.chains.iter().any(|c| c.solo);
    let selector = d.plugin.param("chain_sel").unwrap_or(0.0);
    // (a block is at most CHUNK long: fixed arrays, not two new lists every block - #20)
    let n = n.min(CHUNK);
    let mut sum = [[0.0f32; CHUNK]; 2];
    let mut hit = None;
    // Delay Compensation inside the rack: every chain lines up with its slowest
    let slowest = d.chains.iter().map(|c| chain_inner_latency(&c.devs, sr)).max().unwrap_or(0);
    for (ci, ch) in d.chains.iter_mut().enumerate() {
        if ch.silent(any_solo) {
            // a chain muted or soloed out still lets go of its notes (else a note held as it
            // went quiet hung on when it came back), and its delay line moves on with silence
            // (else it played what it held from before) - #569
            chain_note_offs(ch, events, ctl, notes, n, song, frame0, sr);
            for c in ch.buf.iter_mut() {
                let m = n.min(c.len());
                c[..m].fill(0.0);
            }
            let mine = chain_inner_latency(&ch.devs, sr);
            lag_block(&mut ch.lag, &mut ch.lag_pos, slowest.saturating_sub(mine), &mut ch.buf, n);
            continue;
        }
        // the chain's zones: the Chain Selector sets how loud it is; the key and velocity
        // ranges which notes reach it (a chain outside the selector takes no new notes)
        let sel_gain = crate::model::chain_select_gain(&ch.zone, selector);
        let z = &ch.zone;
        let (klo, khi) = (z.key_lo.min(z.key_hi), z.key_lo.max(z.key_hi));
        let (vlo, vhi) = (z.vel_lo.min(z.vel_hi), z.vel_lo.max(z.vel_hi));
        for c in 0..2 {
            let src = buf.get(c).or(buf.first());
            for i in 0..n {
                ch.buf[c][i] = if inst { 0.0 } else { src.map(|b| b[i]).unwrap_or(0.0) };
            }
        }
        // (the chain's own list, kept and filled again: a new one every block before - #20)
        let mut evs = std::mem::take(&mut ch.evs);
        evs.clear();
        // (a note-off always gets through: the zone edited while a note is held would else
        // leave it hanging - #569)
        evs.extend(events.iter().copied().filter(|e| !e.on || (e.pitch >= klo && e.pitch <= khi && e.vel >= vlo && e.vel <= vhi && sel_gain > 0.0)));
        if evs.iter().any(|e| e.on) {
            hit = Some(ci);
        }
        // (the messages as this chain's own CC Control and MPE Control make them - #1066)
        let mut cctl = std::mem::take(&mut ch.ctl);
        cctl.clear();
        cctl.extend_from_slice(ctl);
        let mut cexpr = std::mem::take(&mut ch.expr);
        cexpr.clear();
        cexpr.extend_from_slice(notes.expr);
        // (what the chain's own MIDI effects say comes in front, in the order it is said: each was put
        // before the last - #1680)
        let mut said = 0;
        for dv in ch.devs.iter_mut() {
            take_owed(&mut dv.owed, &mut evs);
            if !dv.on {
                let_go(dv, &mut evs);
                continue;
            }
            // a MIDI effect rack in the chain works on the chain's notes for the devices after
            // it, as one on a track does - it was played as an audio rack: its chains changed
            // only their own copies, and its empty sum wrote over the chain's sound (#802)
            if midi_only_rack(dv) {
                apply_midi_rack(dv, &mut evs, &mut |m| in_front(&mut cctl, &mut said, m), song, sr, frame0, n);
                mpe_control(dv, &mut cctl, &mut cexpr);
                continue;
            }
            if crate::fx::is_midi_fx(&dv.kind) {
                transport_to(dv, transport);
                run_midi_fx(dv, &mut evs, &mut |m| in_front(&mut cctl, &mut said, m), song, sr, frame0, n);
                mpe_control(dv, &mut cctl, &mut cexpr);
                continue;
            }
            // (one that failed before: an instrument is silent, an effect passed by)
            if dv.faulted {
                if dv.instrument {
                    for c in ch.buf.iter_mut() {
                        let m = n.min(c.len());
                        c[..m].fill(0.0);
                    }
                }
                continue;
            }
            // (its work with a panic caught: the device is switched off - `DevRt::faulted` - and
            // the chain's buffer is always put back, a rack inside a rack's too)
            let mut b = std::mem::take(&mut ch.buf);
            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                transport_to(dv, transport);
                if dv.instrument && !dv.kind.eq("rack") {
                    // as on a track: two same-pitch live notes held apart, each note's own expression
                    deliver(&mut *dv.plugin, &mut dv.sounding, &evs, &cctl, notes.held, n);
                    if dv.plugin.per_note_expression() {
                        for &(note, id, bend, slide, press) in &cexpr {
                            dv.plugin.note_expression_id(note, id, bend, slide, press);
                        }
                    }
                    // (a kit's pads with their own effects and sends play through them here too:
                    // grouped into a rack, it lost them - #1221)
                    play_instrument(dv, &mut b, n, transport, sr, notes.sc_bus);
                } else if dv.kind == "rack" {
                    // a rack inside a rack
                    process_rack(dv, &evs, &cctl, NoteCtx { expr: &cexpr, ..notes }, &mut b, n, transport, song, frame0, sr);
                } else {
                    // (an effect in a chain keyed by another track gets that track's sound - #573)
                    if let Some(k) = dv.sc_src.and_then(|s| notes.sc_bus.get(&s)) {
                        keyed_sidechain(dv, k, n);
                    }
                    dv.plugin.process(&mut b, n);
                    ring_out(dv, &mut b, n);
                }
            }))
            .is_ok();
            ch.buf = b;
            if !ok {
                fault(dv, &mut ch.buf);
            } else {
                not_a_number_out(dv, &mut ch.buf, n);
            }
            probe_update(dv, &ch.buf, n);
        }
        ch.evs = evs;
        ch.ctl = cctl;
        ch.expr = cexpr;
        let mine = chain_inner_latency(&ch.devs, sr);
        lag_block(&mut ch.lag, &mut ch.lag_pos, slowest.saturating_sub(mine), &mut ch.buf, n);
        let (gl, gr) = pan_gains(ch.pan);
        let g = ch.gain * sel_gain;
        for i in 0..n {
            sum[0][i] += ch.buf[0][i] * g * gl;
            sum[1][i] += ch.buf[1][i] * g * gr;
        }
    }
    for (c, s) in sum.iter().enumerate() {
        if let Some(b) = buf.get_mut(c) {
            b[..n].copy_from_slice(&s[..n]);
        }
    }
    if hit.is_some() {
        d.hit_chain = hit;
        d.hits = d.hits.wrapping_add(1);
    }
}

/// Chase MIDI Notes: the notes of `clip` that started before `t0` and still sound at `t0`
/// start there (at the block's frame `at`) and end where they would have ended. The clip is heard from
/// `reg_s` to `reg_e`; notes begun before `begun` are left out. `late`: as for `emit_notes`.
#[allow(clippy::too_many_arguments)]
fn chase_notes(clip: &Clip, origin: f64, (reg_s, begun): (f64, f64), reg_e: f64, (t0, at, late): (f64, usize, f64), bpf: f64, ev: &mut Vec<Ev>, held: &mut Vec<(u8, f64, u32)>) {
    if t0 < reg_s || t0 >= reg_e {
        return;
    }
    let l = if clip.looping { clip.length.max(0.0625) } else { crate::model::clip_end(clip) };
    let st = crate::model::clip_start(clip);
    let first = l - st;
    let local = t0 - origin;
    if local < 0.0 || (!clip.looping && local >= first) {
        return;
    }
    // which pass of the loop is sounding now (see emit_notes)
    let ls = if clip.looping { clip.loop_start.clamp(0.0, l - 0.0625) } else { 0.0 };
    let (base, from) = if !clip.looping || local < first { (origin - st, st) } else { (origin + first + ((local - first) / (l - ls)).floor() * (l - ls) - ls, ls) };
    for (ni, nt) in clip.notes.iter().enumerate() {
        if nt.off || nt.start >= l || nt.start < from {
            continue;
        }
        let g = base + nt.start;
        let off_g = (g + nt.len.min(l - nt.start).max(0.01)).min(reg_e);
        // (one ending now, as the playhead moved off it, doesn't hold the pitch: the long note it
        // moved into stayed silent - #1215. To a frame or two: where a clip was cut, the piece before
        // ends its note that near the cut, by how the beats fall on the frames - #1607)
        let from = at as f64 * bpf;
        if g < t0 && g >= begun - 1e-9 && off_g > t0 && !held.iter().any(|h| h.0 == nt.pitch && h.1 > from + 2.5 * bpf)
            && held.len() < 1024
            && let Some(vel) = note_now(nt, g) {
                let id = clip_note_id(clip.id, ni);
                end_held(held, ev, at, bpf, |h| h.0 == nt.pitch);
                ev.push(Ev { offset: at, on: true, pitch: nt.pitch, vel, id });
                held.push((nt.pitch, from + (off_g - t0 - late).max(bpf), id));
            }
    }
}

#[allow(clippy::too_many_arguments)]
fn mix_audio(clip: &Clip, origin: f64, reg_s: f64, reg_e: f64, t0: f64, bpf: f64, n: usize, along: (&Along, bool), aud: &mut Vec<AudPos>, buf: &mut [Vec<f32>]) {
    mix_audio_faded(clip, origin, reg_s, reg_e, t0, bpf, n, along, ((0.0, 0.0), (0.0, 0.0)), aud, buf)
}

/// The Set (at this block's tempo) and the seconds along its tempo lane; the last stretch asked
/// for is kept, as clips recorded together share their start.
struct Along<'a> {
    song: &'a Song,
    /// the number of this block's first frame (`Rt::frame`)
    frame: u64,
    /// (from, to, seconds)
    last: std::cell::Cell<Option<(f64, f64, f64)>>,
}

impl Along<'_> {
    fn secs(&self, a: f64, b: f64) -> f64 {
        if let Some((_, _, s)) = self.last.get().filter(|l| l.0 == a && l.1 == b) {
            return s;
        }
        let s = crate::model::secs_between(self.song, a, b);
        self.last.set(Some((a, b, s)));
        s
    }
}

/// How many audio clips a track keeps the places of (`AudPos`).
const AUD_ROOM: usize = 16;

/// How far an audio clip playing on a track is into its sound, kept from sample to sample: the
/// seconds that went by since it began, and where its grains did. Worked out anew for each sample,
/// as all its beats so far at the tempo of the moment, they jumped as the tempo changed: the
/// recording skipped, a warped clip's grains lost their phase (#1504).
#[derive(Clone, Copy, Default)]
struct AudPos {
    /// whose place it is: the clip and where it began
    clip: u64,
    origin: f64,
    /// where it is on its own timeline (beats), where the next sample is, and how many seconds in
    local: f64,
    next: f64,
    secs: f64,
    /// the number of the frame `next` is for (`Rt::frame`): the place holds only from one frame to
    /// the very next. One left when the clip stopped, met again later at another tempo - after a
    /// locate, a Legato launch back - is another place in the sound
    frame: u64,
    /// how far its grains were apart (seconds; 0: none)
    hop: f64,
    /// the grain (`WARP_MODES`) begun last, and where on the timeline it and the one before did
    grain: f64,
    at: f64,
    before: f64,
    /// Not warped, it plays like tape: the seconds of its sound that went by until `turned` seconds
    /// in, where its speed last changed, and the speed since
    tape: f64,
    turned: f64,
    speed: f64,
}

/// How many pieces a Transposition envelope is added up in at the most when a clip begins to play in the
/// middle of it (`tape_at`); what is left goes by at the mean speed so far.
const WIND_PIECES: usize = 4_096;

#[cfg(test)]
thread_local! {
    /// For tests: how many points of a Transposition envelope `tape_at` looked at on this thread.
    static TAPE_POINTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many seconds of its sound an unwarped clip has played, from the beginning of its timeline to
/// `local` beats, `el` beats after it began: its Transposition envelope `lane` followed from point to
/// point, each once (#1751: searched for each of 2,048 steps, a long one took the callback longer than
/// it has), and each piece as long as it took at the tempo it was played at (#1739). `at`: the place on
/// the tempo lane where it is now, None in a slot.
fn tape_at(clip: &Clip, lane: &AutoLane, local: f64, el: f64, at: Option<f64>, along: &Along) -> f64 {
    let song = along.song;
    let from = pass_start(clip, el);
    let began = at.and_then(|t| Some((t - local, crate::model::tempo_at(song, t - (local - from))?)));
    let secs = |a: f64, b: f64| match began {
        Some((zero, _)) if a >= from => crate::model::secs_between(song, zero + a, zero + b),
        Some((_, bpm)) => (b - a) * 60.0 / bpm.max(1.0),
        None => (b - a) * 60.0 / song.tempo.max(1.0),
    };
    let speed = |v: f32| crate::model::pitch_factor(clip, Some(v));
    let (pts, u) = (&lane.points[..], lane.unlinked);
    // (how long it had played at the beginning of its timeline: an envelope of its own length waits for
    // that)
    let zero = el - local;
    let fine = (local / 2_048.0).max(1.0 / 16.0);
    let (mut b, mut gone, mut sum, mut k) = (0.0, 0.0, 0.0, 0);
    for _ in 0..WIND_PIECES {
        if b >= local - 1e-12 {
            return sum;
        }
        let mut d = local - b;
        if b < from {
            d = d.min(from - b);
        }
        let x = lane.beat_in_clip(b, zero + b);
        // (round its own loop: from its first point again)
        if k > 0 && pts[k - 1].beat > x + 1e-9 {
            k = 0;
        }
        while k < pts.len() && pts[k].beat <= x + 1e-9 {
            k += 1;
            #[cfg(test)]
            TAPE_POINTS.with(|n| n.set(n.get() + 1));
        }
        if u > 0.0 {
            d = d.min(if zero + b < 0.0 { -(zero + b) } else { u - x });
        }
        if k < pts.len() {
            d = d.min(pts[k].beat - x);
        }
        // the speed from here to there, on the mean: between two points, or before the first or after the
        // last
        let mean = match (k.checked_sub(1).map(|k| pts[k]), pts.get(k)) {
            (Some(p), Some(q)) if p.value != q.value && (u <= 0.0 || zero + b >= 0.0) => {
                let (span, up) = ((q.beat - p.beat).max(1e-9), q.value - p.value);
                // (a tempo that moves too: in short pieces; a bend in some for each semitone)
                if began.is_some() {
                    d = d.min(fine);
                }
                let at = |x: f64| ((x - p.beat) / span).clamp(0.0, 1.0);
                if p.curve != 0.0 {
                    d = d.min(span / (up.abs() as f64 * 192.0).ceil().clamp(1.0, 64.0)).max(1e-9);
                    speed(p.value + up * crate::model::curved_mean(at(x), at(x + d), p.curve) as f32)
                } else {
                    // (of a speed that rises by equal steps of pitch)
                    let (s0, s1) = (speed(p.value + up * at(x) as f32), speed(p.value + up * at(x + d) as f32));
                    if (s1 / s0 - 1.0).abs() < 1e-6 { s0 } else { (s1 - s0) / (s1 / s0).ln() }
                }
            }
            (Some(p), _) => speed(p.value),
            (None, Some(q)) => speed(q.value),
            (None, None) => return secs(0.0, local),
        };
        let d = d.max(1e-9);
        let t = secs(b, b + d);
        (b, gone, sum) = (b + d, gone + t, sum + t * mean);
    }
    sum + secs(b, local.max(b)) * sum / gone.max(1e-12)
}

/// Where on its own timeline the pass `clip` is in, `el` beats after it began, started: its Start marker,
/// or its loop's start.
fn pass_start(clip: &Clip, el: f64) -> f64 {
    let first = !clip.looping || el < clip.length.max(0.0625) - crate::model::clip_start(clip);
    if first { crate::model::clip_start(clip) } else { clip.loop_start.clamp(0.0, clip.length.max(0.0625) - 0.0625) }
}

impl AudPos {
    /// The sound it is at (seconds), at `speed` since it last changed.
    fn wound(&self, speed: f64) -> f64 {
        self.tape + (self.secs - self.turned) * speed
    }

    /// It begins here, `el` beats after its clip did, at `speed`: where its Transposition envelope has
    /// brought it by now (`tape_at`). It was the time gone by at the speed of the moment, so a pitch that
    /// rose ran ahead through the sound, and one that fell ran back (#1581).
    fn wind_to(&mut self, clip: &Clip, el: f64, speed: f64, at: Option<f64>, along: &Along) {
        (self.tape, self.turned, self.speed) = (0.0, 0.0, speed);
        let lane = clip.envelopes.iter().find(|l| l.target == AutoTarget::Transpose).filter(|l| l.points.len() > 1);
        if let Some(lane) = lane.filter(|_| grain_len(clip) == 0.0 && !clip.warp && self.local > 0.0) {
            (self.tape, self.turned) = (tape_at(clip, lane, self.local, el, at, along), self.secs);
        }
    }

    /// It goes on at `speed`, the last sample being `secs` long.
    fn turn(&mut self, speed: f64, secs: f64) {
        if speed != self.speed {
            let at = self.secs - secs;
            self.tape += (at - self.turned) * self.speed;
            (self.turned, self.speed) = (at, speed);
        }
    }

    /// `local` beats and `secs` seconds in, at `tempo` until now.
    fn begin(&mut self, clip: &Clip, local: f64, secs: f64, tempo: f64) {
        (self.local, self.secs) = (local, secs);
        let hop = grain_len(clip) * 0.5;
        self.hop = hop;
        if hop > 0.0 {
            self.grain = (secs / hop).floor();
            self.at = local - (secs - self.grain * hop) * tempo.max(1.0) / 60.0;
            self.before = self.at - hop * tempo.max(1.0) / 60.0;
        }
    }

    /// On to `local`, `secs` later at `tempo`.
    fn go_on(&mut self, clip: &Clip, local: f64, secs: f64, tempo: f64) {
        let hop = grain_len(clip) * 0.5;
        if hop != self.hop {
            // (another Warp Mode, or Warp switched, while it plays: its grains begin afresh here)
            return self.begin(clip, local, self.secs + secs, tempo);
        }
        self.local = local;
        self.secs += secs;
        if hop > 0.0 && (self.secs / hop).floor() != self.grain {
            self.before = self.at;
            self.grain = (self.secs / hop).floor();
            self.at = local - (self.secs - self.grain * hop) * tempo.max(1.0) / 60.0;
        }
    }
}

/// The seconds into its sound `clip` is, `el` beats after it began and at `local` on its own
/// timeline, with the arrangement at `t`: along the tempo lane from where this pass of it began.
fn secs_into(clip: &Clip, el: f64, local: f64, t: f64, along: &Along) -> f64 {
    let from = pass_start(clip, el);
    let began = t - (local - from);
    match crate::model::tempo_at(along.song, began) {
        Some(bpm) => from * 60.0 / bpm.max(1.0) + along.secs(began, t),
        None => local * 60.0 / along.song.tempo.max(1.0),
    }
}

/// A clip `ac` that begins where the one before it ends, in the same sound at the same place - the other
/// half of a split clip, a render cut for an envelope - takes over that one's place in it, as it was
/// counted from sample to sample. Worked out along the tempo lane (`secs_into`), it was up to half a
/// millisecond off on a tempo ramp: a click in a sound that runs through the cut (#1880). `frame`: this
/// block's first.
fn carry_on(arr: &[ArrClip], ac: &ArrClip, frame: u64, aud: &mut Vec<AudPos>) {
    let origin = ac.start - ac.offset;
    let own = aud.iter().position(|p| p.clip == ac.clip.id && p.origin == origin);
    if own.is_some_and(|k| aud[k].frame == frame) {
        return;
    }
    let before = |b: &&ArrClip| b.clip.id != ac.clip.id && (b.start + b.len - ac.start).abs() < 1e-6 && (b.start - b.offset - origin).abs() < 1e-6 && plays_alike(&b.clip, &ac.clip);
    let Some(b) = arr.iter().find(before) else { return };
    // (only one that played up to here: `mix_audio_faded` asks whether the place follows on, too)
    let Some(at) = aud.iter().find(|p| p.clip == b.clip.id && p.origin == b.start - b.offset && p.frame >= frame).copied() else { return };
    let at = AudPos { clip: ac.clip.id, origin, ..at };
    match own {
        Some(k) => aud[k] = at,
        None => {
            // (within the room made with the track: the oldest makes way)
            if aud.len() >= AUD_ROOM {
                aud.remove(0);
            }
            aud.push(at);
        }
    }
}

/// Whether two clips go through the same sound in the same way: their place in it is the same at the same
/// place on their timelines.
fn plays_alike(a: &Clip, b: &Clip) -> bool {
    let sound = |c: &Clip| c.audio.as_ref().and_then(|x| x.data.as_ref()).map(Arc::as_ptr);
    let bends = |c: &Clip| c.envelopes.iter().position(|l| l.target == AutoTarget::Transpose);
    sound(a) == sound(b)
        && (a.looping, a.length, a.loop_start, a.start_marker) == (b.looping, b.length, b.loop_start, b.start_marker)
        && (a.warp, a.warp_bpm, a.warp_mode, a.transpose, a.detune) == (b.warp, b.warp_bpm, b.warp_mode, b.transpose, b.detune)
        && a.warp_markers == b.warp_markers
        && a.audio_groove == b.audio_groove
        && bends(a).map(|k| &a.envelopes[k]) == bends(b).map(|k| &b.envelopes[k])
}

/// How long the grains of `clip`'s warp mode are (seconds); 0: it has none (Repitch, not warped).
fn grain_len(clip: &Clip) -> f64 {
    if !clip.warp || clip.warp_bpm <= 0.0 {
        return 0.0;
    }
    crate::model::WARP_MODES.get(clip.warp_mode as usize).map(|m| m.1).unwrap_or(0.025)
}

/// A clip's audio at `pos`. Not warped (or warped at the Set's own tempo): read straight.
/// Repitch: read faster or slower. The other modes keep the pitch: grains of the mode's length,
/// each read at the audio's own speed from where the stretched timeline had got to as it began,
/// overlap by half and cross-fade (their windows add up to one).
fn warped_sample(clip: &Clip, ch: &[f32], sr: f64, pos: &AudPos, tempo: f64, pitch: f64, jump: f64) -> f32 {
    let out_secs = pos.secs;
    if !clip.warp || clip.warp_bpm <= 0.0 {
        // unwarped: transposing plays it faster or slower, like tape; a sample offset jumps
        return sample_lerp(ch, (pos.wound(pitch) + jump * 60.0 / tempo.max(1.0)) * sr);
    }
    let rate = tempo / clip.warp_bpm;
    let grain = grain_len(clip);
    // where in the audio a place on the timeline is (warp markers and a groove bend it)
    let src = |beats: f64| crate::model::audio_secs(clip, crate::model::ungroove(clip, beats) + jump, tempo);
    if ((rate - 1.0).abs() < 1e-6 && clip.warp_markers.is_empty() && clip.audio_groove.is_none() && (pitch - 1.0).abs() < 1e-9 && jump == 0.0) || grain <= 0.0 {
        return sample_lerp(ch, src(pos.local) * sr);
    }
    let hop = grain * 0.5;
    let k = pos.grain;
    let mut v = 0.0f32;
    for (j, began) in [(k, pos.at), (k - 1.0, pos.before)] {
        if j < 0.0 {
            continue;
        }
        let start = j * hop;
        let within = out_secs - start;
        if !(0.0..grain).contains(&within) {
            continue;
        }
        let w = (std::f64::consts::PI * within / grain).sin().powi(2) as f32;
        // each grain reads at the transposed speed, so the pitch moves and the timing doesn't
        v += w * sample_lerp(ch, (src(began) + within * pitch) * sr);
    }
    // the very first half grain has only one window: lift it to full level
    if k < 1.0 {
        let within = out_secs - k * hop;
        let w = (std::f64::consts::PI * within / grain).sin().powi(2) as f32;
        if w > 1e-3 && within < hop {
            v /= w;
        }
    }
    v
}

/// The gain of a fade at position `t` of the region `reg_s..reg_e` with fade lengths
/// `(fade_in, fade_out)` in beats: a straight ramp up from the start and down to the end.
/// `levels`: where the fade-in starts from and the fade-out ends at (0 for a whole fade; more for
/// a piece cut out of one, `ArrClip::split`).
pub(crate) fn fade_gain(t: f64, reg_s: f64, reg_e: f64, fades: (f64, f64), levels: (f64, f64)) -> f32 {
    let mut g = 1.0f64;
    if fades.0 > 1e-9 {
        g = g.min(levels.0 + (1.0 - levels.0) * ((t - reg_s) / fades.0).clamp(0.0, 1.0));
    }
    if fades.1 > 1e-9 {
        g = g.min(levels.1 + (1.0 - levels.1) * ((reg_e - t) / fades.1).clamp(0.0, 1.0));
    }
    g as f32
}

/// A clip's audio into `buf`, its place kept in `aud`. `along`: the Set, and whether the clip plays
/// in the arrangement (`t0` is a place on the tempo lane then).
#[allow(clippy::too_many_arguments)]
fn mix_audio_faded(clip: &Clip, origin: f64, reg_s: f64, reg_e: f64, t0: f64, bpf: f64, n: usize, (along, arranged): (&Along, bool), (fades, levels): ((f64, f64), (f64, f64)), aud: &mut Vec<AudPos>, buf: &mut [Vec<f32>]) {
    let Some(data) = clip.audio.as_ref().and_then(|a| a.data.as_ref()) else { return };
    let tempo = along.song.tempo;
    let sample_secs = bpf * 60.0 / tempo.max(1.0);
    let known = aud.iter().position(|p| p.clip == clip.id && p.origin == origin);
    let k = known.unwrap_or_else(|| {
        // (within the room made with the track: the oldest makes way)
        if aud.len() >= AUD_ROOM {
            aud.remove(0);
        }
        aud.push(AudPos { clip: clip.id, origin, next: f64::NAN, ..Default::default() });
        aud.len() - 1
    });
    let pos = &mut aud[k];
    let l = if clip.looping { clip.length.max(0.0625) } else { crate::model::clip_end(clip) };
    let g = db_to_gain(clip.gain_db);
    let nch = data.ch().len().max(1);
    let has_pitch = clip.transpose != 0.0 || clip.detune != 0.0 || clip.envelopes.iter().any(|l| l.target == crate::model::AutoTarget::Transpose);
    let has_offset = clip.envelopes.iter().any(|l| l.target == crate::model::AutoTarget::SampleOffset);
    for i in 0..n {
        let t = t0 + i as f64 * bpf;
        if t < reg_s || t >= reg_e {
            continue;
        }
        // from the start marker; a clip that doesn't loop ends at its end
        let local = crate::model::clip_pos(clip, t - origin);
        if !clip.looping && local >= l {
            continue;
        }
        // (a sample on from the last one, or somewhere else: its start, a new pass of its loop,
        // the playhead moved, the clip edited, or stopped and started again there)
        let frame = along.frame + i as u64;
        let pitch = if has_pitch { crate::model::clip_pitch(clip, local, t - origin) } else { 1.0 };
        if frame == pos.frame && (local - pos.next).abs() < 1e-6 {
            pos.go_on(clip, local, sample_secs, tempo);
            pos.turn(pitch, sample_secs);
        } else {
            let secs = if arranged { secs_into(clip, t - origin, local, t, along) } else { local * 60.0 / tempo.max(1.0) };
            pos.begin(clip, local, secs, tempo);
            pos.wind_to(clip, t - origin, pitch, arranged.then_some(t), along);
        }
        (pos.next, pos.frame) = (local + bpf, frame + 1);
        let jump = if has_offset { crate::model::clip_offset(clip, local, t - origin) } else { 0.0 };
        let fg = if fades == (0.0, 0.0) { 1.0 } else { fade_gain(t, reg_s, reg_e, fades, levels) };
        for (c, out) in buf.iter_mut().enumerate().take(2) {
            out[i] += warped_sample(clip, &data.ch()[c.min(nch - 1)], data.sr as f64, pos, tempo, pitch, jump) * g * fg;
        }
    }
}

// ------------------------------------------------------------------ device

pub struct Engine {
    pub rt: Arc<Mutex<Rt>>,
    /// What the screen reads every frame without the lock (shared with the engine)
    readout: Arc<Readout>,
    /// The tracks' cells as last fetched, and the readout's track generation then
    cells: Vec<(u64, Arc<TrackCell>)>,
    cells_gen: u64,
    /// How many Sets the screen has handed over (`sync_song`): a glance taken before the last
    /// hand-over doesn't show that Set yet.
    syncs: std::sync::atomic::AtomicU64,
    stream: Option<cpal::Stream>,
    /// The sound card input (opened when a track wants it) and what it hands the engine.
    input_stream: Option<cpal::Stream>,
    pub input_name: String,
    /// The input device picked in Settings (None = the system default).
    pub input_choice: Option<String>,
    fifo: Arc<InputRing>,
    pub device_name: String,
    pub error: Option<String>,
    pub choice: Option<String>,
    pub channels: usize,
    /// Problems the sound card reported while running (a device unplugged, an input that
    /// failed), and whether the output stream died: the screen shows each as a notice
    /// (`take_problems`) and opens the output again.
    problems: Arc<Mutex<Vec<String>>>,
    output_lost: Arc<std::sync::atomic::AtomicBool>,
    input_lost: Arc<std::sync::atomic::AtomicBool>,
    /// For the tests: what opening the input answers in place of the computer's own, and how
    /// often it was asked.
    #[cfg(test)]
    pub(crate) stand_in_input: Option<(Result<(), String>, usize)>,
}

/// Names of the input devices (microphones, line ins) the system offers.
pub fn list_inputs() -> Vec<String> {
    #[cfg(test)]
    INPUTS_LISTED.with(|n| n.set(n.get() + 1));
    let host = cpal::default_host();
    host.input_devices()
        .map(|it| it.filter_map(|d| d.description().ok().map(|x| x.name().to_string())).collect())
        .unwrap_or_default()
}

#[cfg(test)]
thread_local! {
    /// How many times `list_inputs` asked the system on this thread (tests count it).
    pub(crate) static INPUTS_LISTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Names of the output devices the system offers.
pub fn list_outputs() -> Vec<String> {
    let host = cpal::default_host();
    host.output_devices()
        .map(|it| it.filter_map(|d| d.description().ok().map(|x| x.name().to_string())).collect())
        .unwrap_or_default()
}

impl Engine {
    pub fn new(song: &Song) -> Self {
        let rt = Rt::new(song, 48_000.0);
        Self {
            readout: rt.readout.clone(),
            cells: vec![],
            cells_gen: u64::MAX,
            syncs: std::sync::atomic::AtomicU64::new(0),
            rt: Arc::new(crate::par::ready(rt)),
            stream: None,
            input_stream: None,
            input_name: String::new(),
            input_choice: None,
            fifo: Arc::new(InputRing::new(INPUT_RING)),
            device_name: "No audio output".into(),
            error: None,
            choice: None,
            channels: 2,
            problems: Arc::new(crate::par::ready(Vec::new())),
            output_lost: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            input_lost: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            #[cfg(test)]
            stand_in_input: None,
        }
    }

    /// The sound card's problems since the last call, and whether the output stream stopped
    /// (then it is closed here, to be opened again).
    pub fn take_problems(&mut self) -> (Vec<String>, bool) {
        let list = match self.problems.lock() {
            Ok(mut g) => std::mem::take(&mut *g),
            Err(p) => std::mem::take(&mut *p.into_inner()),
        };
        let lost = self.output_lost.swap(false, std::sync::atomic::Ordering::AcqRel);
        if lost {
            self.stream = None;
        }
        // (an input that went away is closed too, so the screen opens one again when a track
        // wants it: it stayed "open" and every later take was silent - #1052)
        if self.input_lost.swap(false, std::sync::atomic::Ordering::AcqRel) {
            self.stop_input();
        }
        (list, lost)
    }

    fn problem(&self, msg: String) {
        log::warn!("{msg}");
        if let Ok(mut g) = self.problems.lock()
            && g.len() < 16 {
                g.push(msg);
            }
    }

    pub fn input_open(&self) -> bool {
        self.input_stream.is_some()
    }

    /// Opens the system's default input (microphone, line in) and feeds it to the engine. A
    /// second or so of slack is kept at most, so monitoring stays close to live.
    pub fn start_input(&mut self) -> Result<(), String> {
        #[cfg(test)]
        if let Some((answer, asked)) = &mut self.stand_in_input {
            *asked += 1;
            return answer.clone();
        }
        if self.input_stream.is_some() {
            return Ok(());
        }
        let host = cpal::default_host();
        let (chosen, missing) = match &self.input_choice {
            Some(name) => pick_device(host.input_devices().map_err(|e| e.to_string())?.map(|d| (d.description().map(|x| x.name().to_string()).unwrap_or_default(), d)), Some(name)),
            None => (None, None),
        };
        let device = chosen.or_else(|| host.default_input_device()).ok_or("no audio input device is connected")?;
        self.input_name = device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "Audio input".into());
        if let Some(name) = missing {
            self.problem(missing_device_note(false, &name, &self.input_name));
        }
        // the input at the output's rate when the card can (the engine reads one input frame per
        // output frame); else brought to it as it comes in (a take at another rate would play
        // fast and high, and monitoring would crackle as the queue ran dry)
        let out_sr = (self.lock().sr as u32).max(1);
        let default = device.default_input_config().map_err(|e| e.to_string())?;
        let sup = stream_config(default, || device.supported_input_configs().map(|c| c.collect()).unwrap_or_default(), Some(out_sr));
        let fmt = sup.sample_format();
        let config: cpal::StreamConfig = sup.config();
        let chans = (config.channels as usize).max(1);
        let keep = (out_sr as usize / 2).max(4096);
        let fifo = self.fifo.clone();
        fifo.set_keep(keep);
        let mut rate = Resample { step: config.sample_rate as f64 / out_sr as f64, pos: 0.0, prev: [0.0; 2] };
        if config.sample_rate != out_sr {
            log::warn!("audio input at {} Hz, output at {out_sr} Hz: the input is converted", config.sample_rate);
        }
        fn push<T: cpal::SizedSample>(fifo: &InputRing, data: &[T], chans: usize, _keep: usize, rate: &mut Resample)
        where
            f32: cpal::FromSample<T>,
        {
            // (no lock, no memory asked for: a frame that doesn't fit is dropped; the engine
            // keeps the queue to `keep` as it reads)
            for fr in data.chunks(chans) {
                let l: f32 = cpal::FromSample::from_sample_(fr[0]);
                let r: f32 = if chans > 1 { cpal::FromSample::from_sample_(fr[1]) } else { l };
                rate.feed([l, r], |x| {
                    fifo.push(x);
                });
            }
        }
        let (problems, lost, name) = (self.problems.clone(), self.input_lost.clone(), self.input_name.clone());
        let err = move |e: cpal::Error| {
            log::warn!("audio input error: {e}");
            // (gone: closed by `take_problems`, and opened again by the screen - #1052)
            let gone = stream_gone(&e.kind());
            if gone {
                lost.store(true, std::sync::atomic::Ordering::Release);
            }
            if let Ok(mut g) = problems.lock()
                && g.len() < 16 {
                    g.push(if gone { format!("The audio input {name} was disconnected.") } else { format!("Audio input problem: {e}") });
                }
        };
        let stream = with_format!(fmt, T => device.build_input_stream(config, move |d: &[T], _: &cpal::InputCallbackInfo| push(&fifo, d, chans, keep, &mut rate), err, None), other => return Err(format!("unsupported input format {other}")))
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        self.input_stream = Some(stream);
        self.lock().input_fifo = Some(self.fifo.clone());
        Ok(())
    }

    /// Lets go of the sound card input.
    pub fn stop_input(&mut self) {
        self.input_stream = None;
        self.lock().input_fifo = None;
        self.fifo.clear();
    }

    /// Takes the UI's latest Set, new devices made outside the lock (see `sync_song`).
    pub fn sync_song(&self, song: &Song) {
        let n = self.syncs.fetch_add(1, Relaxed) + 1;
        sync_song_counted(&self.rt, song, Some(n));
    }

    /// How many Sets have been handed over so far.
    pub fn syncs(&self) -> u64 {
        self.syncs.load(Relaxed)
    }

    /// The engine's latest meters, position and state, read without its lock. Main's meter
    /// starts again; a tempo the follower moved to is handed over once.
    pub fn glance(&self) -> Glance {
        use std::sync::atomic::Ordering::Acquire;
        let r = &*self.readout;
        let renders = r.renders.load(Acquire);
        let followed = r.has_followed.swap(false, Acquire).then(|| f64::from_bits(r.followed.load(Relaxed)));
        Glance {
            renders,
            playing: r.playing.load(Relaxed),
            beat: f64::from_bits(r.beat.load(Relaxed)),
            clock: f64::from_bits(r.clock.load(Relaxed)),
            heard: (f64::from_bits(r.heard[0].load(Relaxed)), f64::from_bits(r.heard[1].load(Relaxed))),
            tempo: f64::from_bits(r.tempo.load(Relaxed)),
            load: f32::from_bits(r.load.load(Relaxed)),
            sr: f32::from_bits(r.sr.load(Relaxed)),
            pdc_total: r.pdc_total.load(Relaxed),
            rec_latency: f32::from_bits(r.rec_latency.load(Relaxed)),
            preview: (r.preview_id.load(Relaxed), f64::from_bits(r.preview_pos.load(Relaxed))),
            notes_sent: r.notes_sent.load(Relaxed),
            any_override: r.any_override.load(Relaxed),
            followed,
            followed_syncs: r.followed_syncs.load(Relaxed),
            master: [f32::from_bits(r.master[0].swap(0, Relaxed)), f32::from_bits(r.master[1].swap(0, Relaxed))],
        }
    }

    /// Every track's cell (meters and playing state, read without the lock); fetched again,
    /// under a brief lock, only when the engine's tracks came or went.
    pub fn track_cells(&mut self) -> &[(u64, Arc<TrackCell>)] {
        let tg = self.readout.tracks_gen.load(std::sync::atomic::Ordering::Acquire);
        if tg != self.cells_gen {
            let (cells, g) = {
                let rt = match self.rt.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
                (rt.tracks.iter().map(|(k, t)| (*k, t.cell.clone())).collect(), rt.readout.tracks_gen.load(std::sync::atomic::Ordering::Acquire))
            };
            self.cells = cells;
            self.cells_gen = g;
        }
        &self.cells
    }

    /// The engine without waiting: None while the sound card's callback has it.
    pub fn try_lock(&self) -> Option<MutexGuard<'_, Rt>> {
        match self.rt.try_lock() {
            Ok(g) => Some(g),
            Err(std::sync::TryLockError::Poisoned(p)) => Some(p.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        }
    }

    /// The readout the engine writes (Network Sync reads and steers the beat through it).
    pub fn readout(&self) -> Arc<Readout> {
        self.readout.clone()
    }

    /// Makes the empty chunks recording takes will fill next, here on the screen's thread, and
    /// hands them over: `TAKE_AHEAD_SECS` of recording at this rate for each of `armed` tracks,
    /// and two more, up to `TAKE_SPARES_MAX` (two a track were half a second at 96 kHz - #487).
    /// Called every frame; nothing to do almost always.
    pub fn keep_take_room(&self, armed: usize) {
        // (what is there: the spare chunks and lists, and each live take's list - how full)
        let (have, lists, sr, short): (usize, usize, f32, Vec<(u64, usize)>) = {
            let rt = self.lock();
            let short = rt.takes.iter().filter(|(_, (_, t))| t.chunks.capacity() < t.chunks.len() + 64).map(|(u, (_, t))| (*u, t.chunks.capacity())).collect();
            (rt.spare_chunks.len(), rt.spare_lists.len(), rt.sr, short)
        };
        let per_track = ((TAKE_AHEAD_SECS * sr * 2.0) / TAKE_CHUNK as f32).ceil().max(2.0) as usize;
        let want = (per_track * armed + 2).min(TAKE_SPARES_MAX);
        let want_lists = (armed + 1).min(TAKE_LISTS_MAX);
        let room = armed.min(TAKE_LISTS_MAX);
        if have >= want && lists >= want_lists && short.is_empty() && self.lock().takes.capacity() >= room {
            return;
        }
        // (made here, outside the lock: the chunks, the lists, and a longer list for each take
        // running out of room)
        let fresh: Vec<Vec<f32>> = (have.min(want)..want).map(|_| Vec::with_capacity(TAKE_CHUNK)).collect();
        let fresh_lists: Vec<Vec<Vec<f32>>> = (lists.min(want_lists)..want_lists).map(|_| Vec::with_capacity(TAKE_LIST_ROOM)).collect();
        let longer: Vec<(u64, Vec<Vec<f32>>)> = short.iter().map(|&(u, cap)| (u, Vec::with_capacity((cap * 2).max(TAKE_LIST_ROOM)))).collect();
        let mut old: Vec<Vec<Vec<f32>>> = vec![];
        {
            let mut rt = self.lock();
            for c in fresh {
                if rt.spare_chunks.len() < TAKE_SPARES_MAX {
                    rt.spare_chunks.push(c);
                }
            }
            for l in fresh_lists {
                if rt.spare_lists.len() < TAKE_LISTS_MAX {
                    rt.spare_lists.push(l);
                }
            }
            let len = rt.takes.len();
            if rt.takes.capacity() < len + room {
                rt.takes.reserve(room);
            }
            // (the chunks' headers moved over and the lists swapped: the audio isn't copied)
            for (u, mut l) in longer {
                if let Some((_, t)) = rt.takes.get_mut(&u)
                    && l.capacity() > t.chunks.capacity() {
                        l.append(&mut t.chunks);
                        old.push(std::mem::replace(&mut t.chunks, l));
                    }
            }
        }
        // (the old lists let go of here, outside the lock)
        drop(old);
    }

    /// Tempo Nudge held down (-1), up (1) or let go (0), without the engine's lock (#758).
    pub fn set_nudge(&self, dir: i32) {
        self.readout.nudge_dir.store(dir, Relaxed);
    }

    /// Reserves the delay-line room the engine asked for (a latency rose while playing), under
    /// the lock on the screen's thread; the new waits start once it is there (#586). Called
    /// every frame; nothing to do almost always.
    pub fn keep_lag_room(&self) {
        // (and Delay Compensation's new waits, and the ones they replaced, when the audio
        // thread asked: worked out and let go of here - #706)
        let pdc = self.readout.pdc_want.load(Relaxed) || self.readout.pdc_retired.load(Relaxed);
        if pdc {
            self.lock().serve_pdc();
        }
        let want = self.readout.lag_want.swap(0, Relaxed);
        if want == 0 {
            return;
        }
        let mut rt = self.lock();
        if want > rt.lag_room {
            rt.reserve_lag_room(want);
        }
    }

    /// Starts the hosted plug-ins again that asked for it (a latency or ports that changed), here on
    /// the screen's thread and with the engine's lock released (#1736). Called every frame. Returns
    /// the devices that refused to start since (#1900).
    pub fn keep_hosted(&self) -> Vec<u64> {
        restart::answer(&self.rt, &self.readout, now_ns() as f64 * 1e-9)
    }

    /// Starts the worker threads the engine asked for, here on the screen's thread, and hands
    /// them over under the lock; the pool they replace is let go here too (its threads are
    /// joined). Called every frame; nothing to do almost always.
    pub fn keep_pool(&self) {
        // (a routing plan for a new thread count, asked by the audio callback: made here, as a
        // sync makes it - #735)
        let replanned = if self.readout.plan_want.swap(false, Relaxed) {
            let mut rt = self.lock();
            let song = rt.song.clone();
            rt.plan_for(&song);
            rt.block_plan.as_ref().map(|b| b.threads)
        } else {
            None
        };
        let mut want = self.readout.pool_want.swap(0, Relaxed);
        // (workers asked for meanwhile were for the old plan's count: the new plan's instead)
        if let Some(t) = replanned
            && want != 0 {
                want = t.saturating_sub(1);
            }
        if want == 0 {
            return;
        }
        // (the audio thread asks again every block until a pool is in place: one asked for
        // twice isn't made twice - #488)
        if self.lock().pool.as_ref().is_some_and(|p| p.workers() == want) {
            return;
        }
        let pool = Pool::new(want);
        let old = {
            let mut rt = self.lock();
            if rt.pool.as_ref().is_some_and(|p| p.workers() == want) {
                None
            } else {
                rt.readout.pool_want.store(0, Relaxed);
                rt.pool.replace(pool)
            }
        };
        drop(old);
    }

    pub fn lock(&self) -> MutexGuard<'_, Rt> {
        match self.rt.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        }
    }

    pub fn start_output(&mut self) {
        if self.stream.is_some() {
            return;
        }
        if let Err(e) = self.open() {
            self.error = Some(format!("No sound: {}. Connect speakers or headphones, or pick an output in Settings > Audio (AbleCraft keeps trying).", e.trim_end().trim_end_matches('.')));
        }
    }

    /// Whether a sound card is asking the engine for sound.
    pub fn is_open(&self) -> bool {
        self.stream.is_some()
    }

    /// Reopens the output on another device (`None` = the system default).
    pub fn restart(&mut self, choice: Option<String>) {
        self.stream = None;
        self.choice = choice;
        self.start_output();
    }

    pub fn close(&mut self) {
        self.stream = None;
        self.device_name = "Audio output off".into();
    }

    fn open(&mut self) -> Result<(), String> {
        // (a test that switches the audio on opens no sound card of the computer it runs on)
        if cfg!(test) {
            return Err("tests play through no sound card".into());
        }
        let host = cpal::default_host();
        let (chosen, missing) = match &self.choice {
            Some(name) => pick_device(host.output_devices().map_err(|e| e.to_string())?.map(|d| (d.description().map(|x| x.name().to_string()).unwrap_or_default(), d)), Some(name)),
            None => (None, None),
        };
        let device = chosen.or_else(|| host.default_output_device()).ok_or("no audio output device is connected")?;
        self.device_name = device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "Audio output".into());
        if let Some(name) = missing {
            self.problem(missing_device_note(true, &name, &self.device_name));
        }
        let sup = stream_config(device.default_output_config().map_err(|e| e.to_string())?, || device.supported_output_configs().map(|c| c.collect()).unwrap_or_default(), None);
        let fmt = sup.sample_format();
        let config: cpal::StreamConfig = sup.config();
        self.channels = config.channels as usize;
        let mut restart_input = false;
        {
            let mut rt = self.lock();
            let sr = config.sample_rate as f32;
            if (rt.sr - sr).abs() > 0.5 {
                // (the input was opened for the old rate - its format, its converter: opened
                // again below for the new one, else takes would play at the wrong speed)
                restart_input = self.input_stream.is_some();
                rt.rebuild_at(sr);
                if self.input_stream.is_some() {
                    rt.input_fifo = Some(self.fifo.clone());
                }
            }
        }
        if restart_input {
            self.stop_input();
            if let Err(e) = self.start_input() {
                self.problem(format!("The audio input couldn't be opened again at the new rate: {e}"));
            }
        }
        let stream = with_format!(fmt, T => self.build::<T>(&device, config)?, other => return Err(format!("unsupported sample format {other}")));
        stream.play().map_err(|e| e.to_string())?;
        self.stream = Some(stream);
        Ok(())
    }

    fn build<T>(&self, device: &cpal::Device, config: cpal::StreamConfig) -> Result<cpal::Stream, String>
    where
        T: cpal::SizedSample + cpal::FromSample<f32>,
    {
        let rt = self.rt.clone();
        let chans = (config.channels as usize).max(1);
        let (problems, lost) = (self.problems.clone(), self.output_lost.clone());
        let problems_cb = self.problems.clone();
        let mut reported = false;
        let name = self.device_name.clone();
        device
            .build_output_stream(
                config,
                move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                    flush_denormals();
                    let started = std::time::Instant::now();
                    let frames = data.len() / chans;
                    let mut s = match rt.lock() {
                        Ok(g) => g,
                        Err(p) => p.into_inner(),
                    };
                    // (and the screen's meters and state, without it taking the lock)
                    if !s.render_safely(frames) && !reported {
                        // (said once: the next callbacks go on as usual)
                        reported = true;
                        if let Ok(mut g) = problems_cb.lock()
                            && g.len() < 16 {
                                g.push("The audio engine hit an internal error; that moment was silenced. Please save your work.".to_string());
                            }
                    }
                    let budget = frames as f64 / s.sr.max(1.0) as f64;
                    if budget > 0.0 {
                        let load = (started.elapsed().as_secs_f64() / budget * 100.0) as f32;
                        s.load = if load > s.load { load } else { s.load * 0.97 + load * 0.03 };
                    }
                    // Main Out and Cue Out pick output pairs; one the card doesn't have falls back
                    // to 1/2 (a cue without a pair of its own then plays with the main mix)
                    let pairs = (chans / 2).max(1);
                    let mp = (s.song.main_out as usize).min(pairs - 1);
                    let split = s.song.cue_out != s.song.main_out;
                    let cp = if (s.song.cue_out as usize) < pairs { s.song.cue_out as usize } else { mp };
                    // Main Out 5.1 on a card with six outputs or more: channels 1-6 (otherwise the
                    // stereo fold-down on the main pair)
                    let six = s.song.surround && chans >= 6 && s.out6.len() >= frames * 6;
                    for (i, fr) in data.chunks_mut(chans).enumerate() {
                        for (c, smp) in fr.iter_mut().enumerate() {
                            let v = if chans == 1 {
                                (s.out[i * 2] + s.out[i * 2 + 1] + if split { s.cue_out[i * 2] + s.cue_out[i * 2 + 1] } else { 0.0 }) * 0.5
                            } else {
                                let (pair, side) = (c / 2, c % 2);
                                let mut v = 0.0;
                                if six {
                                    if c < 6 {
                                        v += s.out6[i * 6 + c];
                                    }
                                } else if pair == mp {
                                    v += s.out[i * 2 + side];
                                }
                                if split && pair == cp {
                                    v += s.cue_out[i * 2 + side];
                                }
                                if c < EXT_CH {
                                    v += s.ext_out.get(i * EXT_CH + c).copied().unwrap_or(0.0);
                                }
                                v
                            };
                            *smp = card_sample(v);
                        }
                    }
                },
                move |e: cpal::Error| {
                    log::warn!("audio output error: {e}");
                    // an unplugged or vanished device ends the stream: the screen opens one again
                    // (and one the system says must be made again: another default device chosen,
                    // the sound system's resources taken back, a new sample rate - #1053)
                    let gone = stream_gone(&e.kind());
                    if gone {
                        lost.store(true, std::sync::atomic::Ordering::Release);
                    }
                    if let Ok(mut g) = problems.lock()
                        && g.len() < 16 {
                            g.push(if gone { format!("The audio output {name} was disconnected.") } else { format!("Audio output problem: {e}") });
                        }
                },
                None,
            )
            .map_err(|e| e.to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportRange {
    Whole,
    Loop,
}

/// The file format of an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Wav,
    /// AIFF (16/24-bit), or AIFF-C 32-bit float
    Aiff,
    Flac,
    /// Apple Lossless in an M4A file (16/24-bit)
    Alac,
    /// AAC-LC in an M4A file at `ExportOpts::kbps`
    Aac,
    /// Ogg Vorbis at about `ExportOpts::kbps` (variable bit rate)
    Ogg,
    /// MP3 at `ExportOpts::kbps` (made at 44.1 or 48 kHz)
    Mp3,
}

impl ExportFormat {
    /// Every format, in the order Export Audio lists them.
    pub const ALL: [ExportFormat; 7] = [Self::Wav, Self::Aiff, Self::Flac, Self::Alac, Self::Aac, Self::Ogg, Self::Mp3];

    /// The name Export Audio shows.
    pub fn label(self) -> &'static str {
        match self {
            Self::Wav => "WAV",
            Self::Aiff => "AIFF",
            Self::Flac => "FLAC",
            Self::Alac => "Apple Lossless (M4A)",
            Self::Aac => "AAC (M4A)",
            Self::Ogg => "Ogg Vorbis",
            Self::Mp3 => "MP3",
        }
    }

    /// The file name extension.
    pub fn ext(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Aiff => "aiff",
            Self::Flac => "flac",
            Self::Alac | Self::Aac => "m4a",
            Self::Ogg => "ogg",
            Self::Mp3 => "mp3",
        }
    }

    /// The name kept in Settings (config.toml).
    pub fn key(self) -> &'static str {
        match self {
            Self::Alac => "alac",
            Self::Aac => "aac",
            f => f.ext(),
        }
    }

    /// The format a Settings name stands for.
    pub fn from_key(k: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.key() == k)
    }

    /// Lossy formats have a bit rate instead of a bit depth.
    pub fn lossy(self) -> bool {
        matches!(self, Self::Aac | Self::Ogg | Self::Mp3)
    }

    /// The bit rates offered (kbps).
    pub fn bit_rates(self) -> &'static [u32] {
        match self {
            Self::Mp3 => &crate::mp3enc::EXPORT_KBPS,
            Self::Aac | Self::Ogg => &[128, 192, 256, 320],
            _ => &[],
        }
    }

    /// Whether the format holds 32-bit float samples.
    pub fn float_ok(self) -> bool {
        matches!(self, Self::Wav | Self::Aiff)
    }

    /// The sample rate a file is made at for a wanted one.
    pub fn rate_for(self, sr: u32) -> u32 {
        match self {
            Self::Mp3 => crate::mp3enc::mp3_rate(sr),
            _ => sr.max(8000),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ExportOpts {
    pub sr: u32,
    /// 16, 24 or 32 (32 = float; WAV only — FLAC takes 16 or 24).
    pub bits: u16,
    pub range: ExportRange,
    pub format: ExportFormat,
    pub normalize: bool,
    pub tail_secs: f32,
    /// Each track to a file of its own (stems) besides the Main mix.
    pub stems: bool,
    /// MP3's bit rate (kbps)
    pub kbps: u32,
    /// Where the crossfader stands (0 = A .. 1 = B): the app's, not the Set's, so whoever exports
    /// the open Set says it - every export played both sides at -3 dB (#1064).
    pub xfader: f32,
}

impl Default for ExportOpts {
    fn default() -> Self {
        Self { sr: 44_100, bits: 16, range: ExportRange::Whole, format: ExportFormat::Wav, normalize: false, tail_secs: 2.0, stems: false, kbps: 320, xfader: 0.5 }
    }
}

/// An export that was written.
#[derive(Clone, Debug, Default)]
pub struct Exported {
    pub secs: f64,
    /// In dB
    pub peak: f32,
    /// What isn't right in the file, for the person: a device crashed, or gave broken sound.
    pub trouble: Vec<String>,
    /// The Set's switched-on devices that aren't in it, for the person: a plug-in that isn't here, or
    /// didn't load (#1564).
    pub silent: Vec<String>,
}

impl Exported {
    /// `said`, and what isn't right in the file.
    pub fn say(&self, said: &str) -> String {
        let all: Vec<&str> = self.trouble.iter().chain(&self.silent).map(String::as_str).collect();
        if all.is_empty() { said.into() } else { format!("{said} - but not all of it is right: {}", all.join("; ")) }
    }
}

/// Each switched-on device of `song` that `rt` couldn't make, by its name and its track's.
fn not_running(rt: &Rt, song: &Song) -> Vec<String> {
    fn walk(ds: &[Device], there: &HashMap<u64, (String, bool)>, track: &str, out: &mut Vec<String>) {
        for d in ds.iter().filter(|d| d.on) {
            if !there.contains_key(&d.uid) {
                // (a plug-in by its own name, not its preset's: that is what to install - #1575)
                let name = if crate::plugins::is_hosted(&d.kind) { crate::missing::plugin_label(d) } else { d.display_name() };
                out.push(format!("{name} on {track} isn't in it: it didn't load here"));
            }
            for c in d.chains.iter().chain(&d.kit_returns) {
                walk(&c.devices, there, track, out);
            }
        }
    }
    let (there, mut out) = (device_ids(rt), vec![]);
    // (only of what is heard: one on a muted track isn't missed - #1591)
    for t in crate::missing::in_mix(song, None).all_tracks() {
        walk(&t.devices, &there, &t.name, &mut out);
    }
    out
}

/// Renders the arrangement offline with the given options.
pub fn export_with(song: &Song, path: &str, o: &ExportOpts) -> Result<Exported, String> {
    export_by(song, path, o, None)
}

/// `export_with`, given up (an error, no file) once `deadline` passes - for a render nobody waits
/// for any more (an assistant's export past its answer time).
pub fn export_by(song: &Song, path: &str, o: &ExportOpts, deadline: Option<std::time::Instant>) -> Result<Exported, String> {
    // (an MP3 is made at 44.1 or 48 kHz: 88.2 and 96 kHz give those)
    let sr = o.format.rate_for(o.sr);
    let mut rt = Rt::new_offline(song, sr as f32);
    rt.back_to_arrangement();
    let (start, end) = match o.range {
        ExportRange::Loop => (song.loop_start, song.loop_start + song.loop_len),
        ExportRange::Whole => (0.0, song.arrangement_end().max(song.bar_len())),
    };
    let mut s = song.clone();
    s.loop_on = false;
    rt.sync(&s);
    rt.beat = start;
    // (the clock with it, as Play sets it: synced LFOs take their place in the song from it -
    // #1063)
    rt.clock = start;
    rt.xfader = o.xfader;
    rt.playing = true;
    // (notes that began before the range and still sound at its start are played too, as Play
    // does with Chase MIDI Notes on)
    rt.chase_pending = rt.chase;
    let tail = o.tail_secs.max(0.0) as f64 * sr as f64;
    let total = (crate::model::secs_between(&s, start, end) * sr as f64 + tail) as usize;
    // Main Out 5.1: a six-channel file (an MP3 gets the stereo fold-down)
    let nch = if song.surround && o.format != ExportFormat::Mp3 { 6 } else { 2 };
    let mut data = render_until(&mut rt, end, total, nch, deadline)?;
    let mut trouble = render_troubles(&rt, &s, true);
    // (what the mix itself made of too loud a sound: `max` passes over a NaN, and a file full of
    // them said it was fine - #1486)
    let bad = data.iter_mut().filter(|v| !v.is_finite()).map(|v| *v = 0.0).count();
    if bad > 0 {
        trouble.push(format!("{bad} samples of the mix were broken, and are silent"));
    }
    let peak = data.iter().fold(0f32, |m, v| m.max(v.abs()));
    if o.normalize && peak > 1e-6 {
        let g = 0.989 / peak;
        for v in &mut data {
            *v *= g;
        }
    }
    match o.format {
        ExportFormat::Wav => write_wav_ch(&data, nch as u16, path, sr, o.bits),
        ExportFormat::Flac => write_flac_ch(&data, nch, path, sr, o.bits),
        ExportFormat::Mp3 => write_mp3(&data, path, sr, o.kbps),
        f => write_other(f, &data, nch, path, sr, o.bits, o.kbps),
    }?;
    Ok(Exported { secs: total as f64 / sr as f64, peak: soundcraft_dsp::gain_to_db(peak), trouble, silent: not_running(&rt, &s) })
}

/// Plays `rt` (already started) for `total` frames of `nch` channels (2, or 6 for Main Out 5.1):
/// at `end` (beats) the notes stop and the tails ring out. Delay Compensation's wait at the start
/// is left out, so the render begins with what plays at its first beat.
fn render_until(rt: &mut Rt, end: f64, total: usize, nch: usize, deadline: Option<std::time::Instant>) -> Result<Vec<f32>, String> {
    let mut data: Vec<f32> = Vec::with_capacity(total * nch);
    let mut skip: Option<usize> = None;
    while data.len() < total * nch {
        if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
            return Err("the render took longer than it may and was stopped".into());
        }
        // (while it plays, a block never runs past `end`: the one that straddled it played up to
        // 1023 frames after - a note on the end into the tail, a clip on past it - #642)
        // (less than a frame left counts as there: that frame is the end's own)
        let mut n = 1024;
        let mut at_end = rt.beat >= end;
        if rt.playing && !at_end {
            let left = (crate::model::secs_between(&rt.song, rt.beat, end) * rt.sr as f64 + 1e-6).floor();
            at_end = left < 1.0;
            n = (left.max(1.0) as usize).min(n);
        }
        if at_end && rt.playing {
            n = 1024;
            // let tails ring out without new notes (the mixer's automation held where it ended,
            // a hair before the end: a step on the end itself is the next bar's)
            rt.playing = false;
            rt.ring_beat = Some((end - 1e-6).max(0.0));
            for tr in rt.tracks.values_mut() {
                tr.held.clear();
                for d in &mut tr.devs {
                    d.notes_off();
                }
            }
        }
        rt.render(n);
        take_rendered(rt, n, nch, &mut skip, &mut data);
    }
    data.truncate(total * nch);
    Ok(data)
}

/// Keeps a rendered block, less Delay Compensation's wait at the start (so a render begins
/// with what plays at its first beat, and frozen or exported audio lines up with the Set). A
/// latency that changes along the way - a plug-in started again with another (#1736), a device whose
/// own is a control (#1899) - changes that wait: what follows is moved back to its place, as much
/// silence left out or put in.
fn take_rendered(rt: &Rt, n: usize, nch: usize, skip: &mut Option<usize>, data: &mut Vec<f32>) {
    let out = if nch == 6 { &rt.out6 } else { &rt.out };
    let mut take = |left: &mut usize, from: usize, to: usize, silence: usize| {
        data.resize(data.len() + silence * nch, 0.0);
        let cut = (*left).min(to - from);
        *left -= cut;
        data.extend_from_slice(&out[(from + cut) * nch..to * nch]);
    };
    let left = skip.get_or_insert(rt.moves.first().map_or(rt.pdc_total, |m| m.1));
    let (mut from, mut silence) = (0, 0);
    for (k, &(at, was)) in rt.moves.iter().enumerate() {
        take(left, from, at, silence);
        let due = *left + rt.moves.get(k + 1).map_or(rt.pdc_total, |m| m.1);
        (*left, silence, from) = (due.saturating_sub(was), was.saturating_sub(due), at);
    }
    take(left, from, n, silence);
}

/// One stem: the Set with only track `ti` heard - with the groups it plays through, or, for a
/// group, the tracks inside it - at its own level and pan, without the returns or the Main
/// track's devices. A group sounds as it does in the Set: what is muted inside it stays muted
/// (#1427). A muted track's own stem has its sound, muted or not.
pub fn stem_song(song: &Song, ti: usize) -> Song {
    let mut s = song.clone();
    let Some(uid) = song.tracks.get(ti).map(|t| t.uid) else { return s };
    let anc = song.ancestors(ti);
    let plan = crate::model::routing_plan(song);
    // (the tracks that play into it, whether it is their group or their Audio To: a bus of those was
    // a silent file - #1586)
    let into = |k: usize| std::iter::successors(plan.audio_to[k], |&k| plan.audio_to[k]).take(song.tracks.len()).any(|k| k == ti);
    for k in 0..s.tracks.len() {
        let inside = k != ti && (song.ancestors(k).contains(&uid) || into(k));
        let keep = k == ti || anc.contains(&s.tracks[k].uid) || inside;
        let o = &mut s.tracks[k];
        o.mute = !keep || (inside && o.mute);
        o.solo = false;
        o.arm = false;
    }
    // the tracks its sound goes through by Audio To (not only groups): heard too, as its sound
    // passes through them - but not their own clips or input. Muted, they made the stem silence
    // (#707).
    // (where it leaves for the sound card's outputs, or for the returns alone, it goes to Main: neither
    // is in the file - #1586)
    let to_main = |o: &mut Track| {
        if o.output == EXT_OUT || o.output == "Sends Only" {
            o.output.clear();
            o.group = None;
        }
    };
    to_main(&mut s.tracks[ti]);
    let mut at = plan.audio_to.get(ti).copied().flatten();
    for _ in 0..s.tracks.len() {
        let Some(k) = at else { break };
        let o = &mut s.tracks[k];
        to_main(o);
        if o.mute {
            o.mute = false;
            o.arrangement.clear();
            o.slots.iter_mut().for_each(|c| *c = None);
            // (its monitoring stays: it takes the routed sound in only when it hears its input,
            // and an export has no sound card input)
        }
        at = plan.audio_to.get(k).copied().flatten();
    }
    // (a soloed return, or cueing, turned every track's own output off: the stems were silence -
    // #1324, as #1122 in `render_track`)
    for r in &mut s.returns {
        r.solo = false;
        r.mute = true;
    }
    s.cue_mode = false;
    s.master.devices.clear();
    s.master.volume_db = 0.0;
    s.master.pan = 0.0;
    // (Main's volume and pan lanes go; its tempo lane stays, as `render_track` keeps it: the
    // stems played at the fixed Set tempo and drifted from the arrangement - #761)
    s.master.auto.retain(|l| l.target == AutoTarget::Tempo);
    s
}

/// Renders track `ti` of the arrangement on its own (its devices, at full level, centred, no
/// sends, through a clean Main), from the start to the end of its clips plus a two-second tail
/// for echoes and reverbs. Returns interleaved stereo frames and the length in beats.
pub fn render_track(song: &Song, ti: usize, sr: u32) -> Result<(Vec<f32>, f64), String> {
    let t = song.tracks.get(ti).ok_or("No such track")?;
    let end = t.arrangement.iter().map(|a| a.start + a.len).fold(0.0f64, f64::max);
    if end <= 0.0 {
        return Err("The track has no clips in the arrangement to render".into());
    }
    let mut s = song.clone();
    // (no Track Delay in the render: the rendered audio goes back on a track that still delays
    // it, and every other track's early delay held it back as well - #661)
    for o in s.tracks.iter_mut().chain(s.returns.iter_mut()) {
        o.delay_ms = 0.0;
    }
    for (k, o) in s.tracks.iter_mut().enumerate() {
        o.solo = false;
        o.mute = k != ti;
        o.arm = false;
        if k == ti {
            o.volume_db = 0.0;
            o.pan = 0.0;
            o.sends.iter_mut().for_each(|v| *v = 0.0);
            // (what the mixer does when the rendered audio plays there is left out of it: the
            // crossfader and Split Stereo Pan were in it twice - #1048 -, the returns a Send lane or
            // clip envelope reached - #1049, #1123 - and a Pan envelope, which stands in the place of
            // the track's pan: with both, a clip could go silent - #1608)
            o.xfade = 0;
            o.split_pan = false;
            for c in o.arrangement.iter_mut().map(|a| &mut a.clip) {
                c.envelopes.retain(|l| !matches!(l.target, AutoTarget::Pan | AutoTarget::Send(_)));
            }
            o.output.clear();
            // (straight to Main: in a group, its sound went into the group - muted here with
            // every other track - and Consolidate and Freeze made silence - #660)
            o.group = None;
            o.auto.retain(|l| !matches!(l.target, AutoTarget::Volume | AutoTarget::Pan | AutoTarget::Send(_)));
        }
    }
    // (a soloed return, or cueing, turned the track's own output off: the render was silence -
    // #1122)
    for r in &mut s.returns {
        r.solo = false;
        r.mute = true;
    }
    s.cue_mode = false;
    // (the plain stereo sound: in a 5.1 Set its Surround Panner's place in the room was in the
    // render, folded down to two - #1337)
    s.surround = false;
    s.master.devices.clear();
    s.master.volume_db = 0.0;
    s.master.pan = 0.0;
    // (the tempo lane kept: the track renders as it plays, slowing and speeding with the Set -
    // #208)
    s.master.auto.retain(|l| l.target == AutoTarget::Tempo);
    s.loop_on = false;
    let sr = sr.max(8000);
    let mut rt = Rt::new_offline(&s, sr as f32);
    rt.back_to_arrangement();
    rt.sync(&s);
    rt.beat = 0.0;
    rt.playing = true;
    let tail = 2.0 * sr as f64;
    let total = (crate::model::secs_between(&s, 0.0, end) * sr as f64 + tail) as usize;
    let data = render_until(&mut rt, end, total, 2, None)?;
    // (Freeze, Bounce and Consolidate put it in the place of what it is made from: with a device's
    // part missing, that was lost without a word. Switched off, it isn't in the render - #1487)
    let trouble = render_troubles(&rt, &s, false);
    if !trouble.is_empty() {
        return Err(format!("Not rendered: {} - switch it off to go on without it", trouble.join("; ")));
    }
    // (the tail's beats at the tempo where the song ends)
    let beats = end + 2.0 * crate::model::tempo_at(&s, end).unwrap_or(s.tempo) / 60.0;
    Ok((data, beats))
}

/// How a rendered looping session clip is laid out: the part before its loop, and the loop, in
/// beats. A clip that starts where its loop does is the loop alone; any other plays from its
/// Start marker to the loop's end once, then the loop.
pub fn session_loop(clip: &Clip) -> (f64, f64) {
    let len = clip.length.max(0.0625);
    let start = crate::model::clip_start(clip);
    let ls = clip.loop_start.clamp(0.0, len - 0.0625);
    (if (start - ls).abs() < 1e-9 { 0.0 } else { len - start }, len - ls)
}

/// Renders one session clip (track `ti`, slot `slot`) through the track's devices, alone and at
/// full level. A looping clip comes out as `session_loop` lays it out - the audio's loop starts
/// at the first of its two lengths (#1050: a loop start other than 0 gave the wrong loop) - its
/// tail (reverb, delay, release) running on into the loop so it repeats seamlessly; a one-shot
/// clip keeps its tail. Returns the frames and their length in beats.
pub fn render_session_clip(song: &Song, ti: usize, slot: usize, sr: u32) -> Result<(Vec<f32>, f64), String> {
    let t = song.tracks.get(ti).ok_or("No such track")?;
    let mut clip = t.slots.get(slot).and_then(|c| c.clone()).ok_or("No clip in that slot")?;
    // (its notes as its launch Velocity plays them, a note's Velocity Range with them: the
    // arrangement it is rendered in has no launches - #1227)
    for n in &mut clip.notes {
        n.vel = launched_vel(n.vel, clip.launch_velocity);
        n.vel_dev = (n.vel_dev as i32 * (100 + clip.launch_velocity as i32) / 100).clamp(-127, 127) as i8;
    }
    // (what it plays when it is switched on: a deactivated one came out silent, its sound gone for
    // good after Bounce - #1423)
    clip.active = true;
    let looping = clip.looping;
    let (intro, pass) = session_loop(&clip);
    // (to its End marker, which can lie past its loop - #1424)
    let len = if looping { intro + pass } else { crate::model::once_len(&clip) };
    let mut s = song.clone();
    {
        let o = &mut s.tracks[ti];
        o.arrangement = vec![ArrClip::new(0.0, len, clip)];
        // session clips don't follow the arrangement's automation
        o.auto.clear();
    }
    let (mut data, beats) = render_track(&s, ti, sr)?;
    if !looping {
        return Ok((data, beats));
    }
    let sr = sr.max(8000) as f64;
    // (as long as the render plays it: at the tempo lane's tempo where there is one - #599)
    let frames = ((crate::model::secs_between(&s, 0.0, len) * sr).round() as usize).max(1);
    let total = data.len() / 2;
    // (after a first part, the loop as rendered has the pass before ringing into it already)
    if total > frames && intro == 0.0 {
        let tail: Vec<f32> = data[frames * 2..].to_vec();
        for (k, v) in tail.into_iter().enumerate() {
            let at = k % (frames * 2);
            data[at] += v;
        }
    }
    data.truncate(frames * 2);
    data.resize(frames * 2, 0.0);
    Ok((data, len))
}

/// Writes interleaved stereo frames as a 32-bit float WAV (frozen and bounced tracks).
pub fn write_render(data: &[f32], path: &str, sr: u32) -> Result<(), String> {
    #[cfg(test)]
    if FAIL_RENDER_WRITE.with(|f| f.borrow().iter().any(|end| path.ends_with(end.as_str()))) {
        return Err("a write made to fail by a test".into());
    }
    write_wav(data, path, sr, 32)
}

#[cfg(test)]
thread_local! {
    /// For tests on this thread: renders whose path ends so fail to be written (a stem that
    /// can't be saved). A folder put in the file's place no longer does it: new files step round
    /// names already taken (#853).
    pub static FAIL_RENDER_WRITE: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// `write_render` to a file of its own: a name already taken gets a number. Says where it is. The name
/// is claimed first, so that two written at one moment (two windows recording, two tests) never
/// share a file: the later one took the earlier one's place.
pub fn write_new_render(data: &[f32], path: &str, sr: u32) -> Result<String, String> {
    let whole = std::path::Path::new(path);
    let stem = whole.file_stem().unwrap_or_default().to_string_lossy();
    let mut free = path.to_string();
    for n in 2.. {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&free) {
            Ok(_) => break,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => free = whole.with_file_name(format!("{stem} ({n}).wav")).to_string_lossy().to_string(),
            Err(e) => return Err(e.to_string()),
        }
    }
    write_render(data, &free, sr).map(|()| free.clone()).inspect_err(|_| {
        let _ = std::fs::remove_file(&free);
    })
}

/// Writes interleaved stereo frames as a WAV file (16/24-bit int or 32-bit float).
fn write_wav(data: &[f32], path: &str, sr: u32, bits: u16) -> Result<(), String> {
    write_wav_ch(data, 2, path, sr, bits)
}

/// Interleaved frames of `ch` channels as craft-audio's planar buffer.
fn planar(data: &[f32], ch: usize, sr: u32) -> craft_audio::AudioBuffer {
    let ch = ch.max(1);
    let channels = (0..ch).map(|c| data.iter().skip(c).step_by(ch).copied().collect()).collect();
    craft_audio::AudioBuffer { sample_rate: sr, channels }
}

/// Encodes through craft-libs' `craft-audio` and writes the file safely.
fn write_encoded(buf: &craft_audio::AudioBuffer, opts: &craft_audio::EncodeOptions, path: &str) -> Result<(), String> {
    let bytes = craft_audio::encode(buf, opts).map_err(|e| format!("{path}: {e}"))?;
    crate::files::write_atomic(path, bytes)
}

/// The integer depth for 16/24, else 32-bit float.
fn depth(bits: u16, float_ok: bool) -> craft_audio::BitDepth {
    use craft_audio::BitDepth;
    match bits {
        b if b >= 32 && float_ok => BitDepth::Float32,
        b if b > 16 => BitDepth::Int24,
        _ => BitDepth::Int16,
    }
}

/// Writes interleaved frames of `ch` channels as a WAV file (craft-audio: plain PCM or IEEE
/// float, each sample rounded to the nearest step, no dither - as AbleCraft exported before).
fn write_wav_ch(data: &[f32], ch: u16, path: &str, sr: u32, bits: u16) -> Result<(), String> {
    let opts = craft_audio::EncodeOptions::new(craft_audio::EncodeFormat::Wav).with_bit_depth(depth(bits, true));
    write_encoded(&planar(data, ch as usize, sr), &opts, path)
}

/// Writes interleaved stereo frames as an MP3 file at `kbps` (craft-audio's MP3 encoder).
fn write_mp3(data: &[f32], path: &str, sr: u32, kbps: u32) -> Result<(), String> {
    let opts = craft_audio::EncodeOptions::new(craft_audio::EncodeFormat::Mp3).with_bitrate(kbps.clamp(32, 320) * 1000);
    write_encoded(&planar(data, 2, sr), &opts, path)
}

/// Writes interleaved frames of `ch` channels as AIFF, Apple Lossless, AAC or Ogg Vorbis
/// (craft-audio's writers and encoders): a bit depth for the lossless ones, a bit rate for the
/// others.
fn write_other(f: ExportFormat, data: &[f32], ch: usize, path: &str, sr: u32, bits: u16, kbps: u32) -> Result<(), String> {
    use craft_audio::EncodeFormat as E;
    let format = match f {
        ExportFormat::Aiff => E::Aiff,
        ExportFormat::Alac => E::Alac,
        ExportFormat::Aac => E::Aac,
        ExportFormat::Ogg => E::Ogg,
        ExportFormat::Wav => E::Wav,
        ExportFormat::Flac => E::Flac,
        ExportFormat::Mp3 => E::Mp3,
    };
    let opts = craft_audio::EncodeOptions::new(format);
    let opts = if f.lossy() { opts.with_bitrate(kbps.clamp(64, 320) * 1000) } else { opts.with_bit_depth(depth(bits, f.float_ok())) };
    write_encoded(&planar(data, ch, sr), &opts, path)
}

/// Writes interleaved frames of `ch` channels as a FLAC file (16 or 24-bit, craft-audio's FLAC
/// encoder: the file is exactly as long as the audio).
fn write_flac_ch(data: &[f32], ch: usize, path: &str, sr: u32, bits: u16) -> Result<(), String> {
    let opts = craft_audio::EncodeOptions::new(craft_audio::EncodeFormat::Flac).with_bit_depth(depth(bits, false));
    write_encoded(&planar(data, ch, sr.max(8000)), &opts, path)
}

/// Writes a MIDI clip as a standard MIDI file (format 0, 960 ticks per quarter, craft-midi).
pub fn export_midi(clip: &Clip, tempo: f64, sig: (u32, u32), path: &str) -> Result<(), String> {
    // (craft-midi writes the file: src/midifile.rs)
    crate::files::write_atomic(path, crate::midifile::write(clip, tempo, sig)?)
}

#[cfg(test)]
mod audio_problem_tests {
    use super::*;

    /// A chosen output that isn't connected: either it plays through another device and says
    /// which (the notice names both), or, with no device at all, the reason says how to get
    /// sound. Problems are handed over once; a lost stream is closed to be opened again.
    #[test]
    fn missing_audio_devices_are_reported() {
        // (a stand-in device list, not the machine's own hardware - #94)
        let list = || vec![("Speakers".to_string(), 1), ("Headphones".to_string(), 2)].into_iter();
        assert_eq!(super::pick_device(list(), Some("Headphones")), (Some(2), None));
        assert_eq!(super::pick_device(list(), Some("No Such Speakers 123")), (None, Some("No Such Speakers 123".to_string())));
        assert_eq!(super::pick_device(list(), None), (None, None));
        let note = super::missing_device_note(true, "No Such Speakers 123", "Speakers");
        assert!(note.contains("No Such Speakers 123") && note.contains("playing through Speakers"), "{note}");
        let note = super::missing_device_note(false, "No Such Microphone 123", "Mic");
        assert!(note.contains("No Such Microphone 123") && note.contains("listening to Mic"), "{note}");
        // a problem is told once
        let mut e = Engine::new(&Song::empty());
        e.problem(note.clone());
        let (problems, lost) = e.take_problems();
        assert!(!lost && problems == vec![note]);
        assert!(e.take_problems().0.is_empty(), "each problem is told once");
        // (the engine names a track's playing instrument, so a dropped instrument replaces it)
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Midi, 0);
        let synth = s.device("duo_synth").unwrap();
        let fx = s.device("chorus").unwrap();
        let (su, fu) = (synth.uid, fx.uid);
        s.tracks[t].devices = vec![synth, fx];
        let rt = Rt::new_offline(&s, 48_000.0);
        let found = rt.instrument_uids(s.tracks[t].uid);
        assert!(found.contains(&su) && !found.contains(&fu), "{found:?}");
        e.output_lost.store(true, std::sync::atomic::Ordering::Release);
        assert!(e.take_problems().1);
        assert!(!e.is_open(), "a lost output is closed, to be opened again");
        // a lost input too, and it feeds the engine no more (#1052)
        e.lock().input_fifo = Some(e.fifo.clone());
        e.take_problems();
        assert!(e.lock().input_fifo.is_some());
        e.input_lost.store(true, std::sync::atomic::Ordering::Release);
        assert!(!e.take_problems().1, "the output is not the one lost");
        assert!(!e.input_open() && e.lock().input_fifo.is_none(), "closed, to be opened again");
        // which errors end a stream: the device gone, or a stream to be made again (#1053)
        assert!(stream_gone(&cpal::ErrorKind::DeviceNotAvailable) && stream_gone(&cpal::ErrorKind::StreamInvalidated));
        assert!(!stream_gone(&cpal::ErrorKind::Other));

    }
}

/// Whether a stream's error ends it, so it must be opened again: its device is gone, or the
/// system says the stream must be made anew.
fn stream_gone(e: &cpal::ErrorKind) -> bool {
    matches!(e, cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::StreamInvalidated)
}

/// The device named `choice` among `devices` (each with its name), and the name chosen but not
/// there - the system's default is used then. Apart from the hardware, so it can be tested with
/// a stand-in list (#94).
fn pick_device<D>(devices: impl Iterator<Item = (String, D)>, choice: Option<&str>) -> (Option<D>, Option<String>) {
    let Some(want) = choice else { return (None, None) };
    let mut devices = devices;
    match devices.find(|(n, _)| n == want) {
        Some((_, d)) => (Some(d), None),
        None => (None, Some(want.to_string())),
    }
}

/// What the person is told when the output (or input) chosen in Settings isn't connected.
fn missing_device_note(output: bool, chosen: &str, using: &str) -> String {
    if output {
        format!("The audio output chosen in Settings, {chosen}, isn't connected: playing through {using} instead.")
    } else {
        format!("The audio input chosen in Settings, {chosen}, isn't connected: listening to {using} instead.")
    }
}

#[cfg(test)]
mod launch_tests {
    use super::*;
    use crate::dsp_common::test_util::louder;

    fn song_with_clips() -> (Song, u64) {
        let mut song = Song::default_set();
        let uid = song.tracks[0].uid;
        let track = &mut song.tracks[0];
        track.slots[0] = Some(Clip::midi("A", track.color, 0.25));
        track.slots[3] = Some(Clip::midi("B", track.color, 1.0));
        (song, uid)
    }

    #[test]
    fn follow_actions_choose_only_filled_slots() {
        let (song, _) = song_with_clips();
        let track = &song.tracks[0];
        assert_eq!(follow_slot(track, 0, FollowAction::Next, 0), Some(3));
        assert_eq!(follow_slot(track, 3, FollowAction::Previous, 0), Some(0));
        assert_eq!(follow_slot(track, 0, FollowAction::Other, 0), Some(3));
        assert_eq!(follow_slot(track, 3, FollowAction::Stop, 0), None);
    }

    /// #595: a send raised again takes the sound of `send_lag` samples ago, not the tail left in
    /// the lag line from when it was last up.
    #[test]
    fn a_send_raised_again_sends_no_old_audio() {
        let song = Song::default_set();
        let mut t = song.tracks[0].clone();
        t.sends = vec![1.0];
        t.mute = false;
        let mut tr = TrackRt::new();
        let n = CHUNK;
        let lag = 3 * CHUNK;
        let mut ret = vec![vec![vec![0.0f32; n]; 2]];
        let mut master = vec![vec![0.0f32; n]; 2];
        let mut block = |t: &Track, tr: &mut TrackRt, level: f32| -> f32 {
            for ch in tr.buf.iter_mut() {
                ch[..n].fill(level);
            }
            for ch in ret[0].iter_mut().chain(master.iter_mut()) {
                ch.fill(0.0);
            }
            mix_out(t, tr, n, SoloOut::default(), 0.5, &mut ret, &mut master, [(None, None); 2], &[], lag, None, 48000.0);
            ret[0][0].iter().chain(ret[0][1].iter()).fold(0.0f32, louder)
        };
        // loud with the send up, long enough to fill the lag line
        for _ in 0..8 {
            block(&t, &mut tr, 1.0);
        }
        // then silent with the send down, for longer than the lag
        t.sends[0] = 0.0;
        for _ in 0..8 {
            block(&t, &mut tr, 0.0);
        }
        // the send comes back up on silence: nothing reaches the return
        t.sends[0] = 1.0;
        for k in 0..6 {
            let got = block(&t, &mut tr, 0.0);
            assert!(got < 1e-6, "block {k} after raising the send let old audio through: {got}");
        }
    }

    /// #619: a Jump goes to its row's clip, and to none when that row is empty or switched off.
    #[test]
    fn a_jump_goes_to_its_rows_clip() {
        let (mut song, _) = song_with_clips();
        let track = &song.tracks[0];
        assert_eq!(follow_slot(track, 3, FollowAction::Jump(0), 0), Some(0));
        assert_eq!(follow_slot(track, 3, FollowAction::Jump(1), 0), None, "an empty row");
        song.tracks[0].slots[0].as_mut().unwrap().active = false;
        assert_eq!(follow_slot(&song.tracks[0], 3, FollowAction::Jump(0), 0), None, "a switched-off clip");
    }

    /// #600: a follow action never goes to a deactivated clip (it'd play silence).
    #[test]
    fn follow_actions_skip_deactivated_clips() {
        let (mut song, _) = song_with_clips();
        let track = &mut song.tracks[0];
        let mut off = Clip::midi("Off", track.color, 1.0);
        off.active = false;
        track.slots[2] = Some(off);
        track.slots[5] = Some(Clip::midi("C", track.color, 1.0));
        let track = &song.tracks[0];
        assert_eq!(follow_slot(track, 0, FollowAction::Next, 0), Some(3));
        assert_eq!(follow_slot(track, 3, FollowAction::Previous, 0), Some(0));
        assert_eq!(follow_slot(track, 5, FollowAction::Last, 0), Some(5));
        let mut song2 = song.clone();
        song2.tracks[0].slots[0].as_mut().unwrap().active = false;
        assert_eq!(follow_slot(&song2.tracks[0], 5, FollowAction::First, 0), Some(3));
        assert_eq!(follow_slot(&song2.tracks[0], 3, FollowAction::Previous, 0), Some(5), "wraps past the deactivated ones");
        for seed in 0..40 {
            for a in [FollowAction::Any, FollowAction::Other] {
                let got = follow_slot(track, 0, a, seed);
                assert!(matches!(got, Some(0 | 3 | 5)), "{a:?} seed {seed}: {got:?}");
                if a == FollowAction::Other {
                    assert_ne!(got, Some(0));
                }
            }
        }
        // every live clip can come up
        let any: std::collections::BTreeSet<_> = (0..40).filter_map(|s| follow_slot(track, 0, FollowAction::Any, s)).collect();
        assert_eq!(any.into_iter().collect::<Vec<_>>(), vec![0, 3, 5]);
    }

    #[test]
    fn clip_quantization_overrides_global_and_toggle_cancels_queued_launch() {
        let (mut song, uid) = song_with_clips();
        song.quant = 4.0;
        let clip = song.tracks[0].slots[0].as_mut().unwrap();
        clip.launch_quant = Some(0.5);
        clip.launch_mode = LaunchMode::Toggle;
        let mut rt = Rt::new(&song, 48_000.0);
        rt.playing = true;
        (rt.beat, rt.clock) = (0.6, 0.6);
        rt.launch(uid, 0);
        assert_eq!(rt.tracks[&uid].queued, Some((Pending::Launch(0), 1.0)));
        rt.launch(uid, 0);
        assert_eq!(rt.tracks[&uid].queued, Some((Pending::Stop, 1.0)));
    }

    /// '1 Bar' and '2 Bars' wait for the bar lines of the signature in force: 3/4 bars, and
    /// 4/4 ones after a change of signature (not every 4 or 8 beats from the start).
    #[test]
    fn bar_quantization_follows_the_time_signature() {
        let (mut song, uid) = song_with_clips();
        song.sig_num = 3;
        song.sig_den = 4;
        song.sig_changes.push(crate::model::SigChange { beat: 9.0, num: 4, den: 4 });
        let at = |song: &Song, quant: f64, clock: f64| {
            let mut s = song.clone();
            s.quant = quant;
            let mut rt = Rt::new(&s, 48_000.0);
            rt.playing = true;
            // (the playhead and the session clock together, as after Play)
            rt.clock = clock;
            rt.beat = clock;
            rt.launch(uid, 3);
            rt.tracks[&uid].queued.map(|q| q.1)
        };
        assert_eq!(at(&song, 4.0, 1.5), Some(3.0), "1 Bar in 3/4: the next 3/4 bar line");
        assert_eq!(at(&song, 4.0, 3.0), Some(3.0), "on the bar line: at once");
        assert_eq!(at(&song, 8.0, 3.5), Some(6.0), "2 Bars: every second 3/4 bar");
        assert_eq!(at(&song, 4.0, 10.0), Some(13.0), "after the change to 4/4: its bar lines");
        assert_eq!(at(&song, 8.0, 7.0), Some(13.0), "bars start at 0, 3, 6, 9 and 13: 2 Bars skips 9");
        assert_eq!(at(&song, 2.0, 1.5), Some(2.0), "a beat value stays in beats");
    }

    /// With the arrangement loop on the playhead wraps while the session clock runs on: '1 Bar'
    /// follows the bars at the playhead, and a bar line past the loop's end is the loop's end.
    #[test]
    fn bar_quantization_follows_the_playhead_in_a_loop() {
        let (mut song, uid) = song_with_clips();
        song.sig_num = 4;
        song.sig_den = 4;
        song.sig_changes.push(crate::model::SigChange { beat: 64.0, num: 3, den: 4 });
        song.quant = 4.0;
        song.loop_on = true;
        song.loop_start = 0.0;
        song.loop_len = 16.0;
        let mut rt = Rt::new(&song, 48_000.0);
        rt.playing = true;
        // the clock is far past 64 (3/4 there), the playhead at beat 5 of the 4/4 loop
        rt.clock = 101.0;
        rt.beat = 5.0;
        rt.launch(uid, 3);
        assert_eq!(rt.tracks[&uid].queued.map(|q| q.1), Some(104.0), "the 4/4 bar at beat 8 of the loop");
        // a three-bar loop (0-12), two bars from beat 9: the next even bar (16) is never
        // reached - the playhead wraps at 12
        song.quant = 8.0;
        song.loop_len = 12.0;
        let mut rt = Rt::new(&song, 48_000.0);
        rt.playing = true;
        rt.clock = 105.0;
        rt.beat = 9.0;
        rt.launch(uid, 3);
        assert_eq!(rt.tracks[&uid].queued.map(|q| q.1), Some(108.0), "the loop's end, where the playhead wraps");
    }

    /// A Repeat clip with '1 Bar' retriggers on the 3/4 bar lines, not every 4 beats.
    #[test]
    fn a_repeat_clip_retriggers_on_the_bars() {
        let (mut song, uid) = song_with_clips();
        song.sig_num = 3;
        song.sig_den = 4;
        song.quant = 4.0;
        song.loop_on = false;
        let clip = song.tracks[0].slots[3].as_mut().unwrap();
        clip.launch_mode = LaunchMode::Repeat;
        let mut rt = Rt::new(&song, 48_000.0);
        rt.playing = true;
        rt.launch_held(uid, 3);
        let mut starts = vec![];
        for _ in 0..400 {
            if let Some(ps) = rt.tracks[&uid].playing
                && starts.last() != Some(&ps.started_at) {
                    starts.push(ps.started_at);
                }
            rt.render(480);
            if rt.beat > 10.0 {
                break;
            }
        }
        assert!(starts.len() >= 3, "it retriggered: {starts:?}");
        for s in &starts {
            assert!((s / 3.0 - (s / 3.0).round()).abs() < 1e-3, "each start on a 3/4 bar line: {starts:?}");
        }
    }

    /// Halfway through a 4/4 bar a newly launched clip waits for the next bar line and then
    /// starts together with the clip that already plays; Stop/Play keeps that grid on the song's bars.
    #[test]
    fn launch_mid_bar_waits_for_the_next_bar_in_step_with_the_song() {
        let (mut song, a) = song_with_clips();
        song.quant = 4.0;
        song.sig_num = 4;
        song.sig_den = 4;
        let b = song.tracks[1].uid;
        let col = song.tracks[1].color;
        song.tracks[1].slots[0] = Some(Clip::midi("C", col, 4.0));
        let mut rt = Rt::new(&song, 48_000.0);
        let frames_per_beat = (48_000.0 * 60.0 / song.tempo) as usize;

        // a clock left over from an earlier run must not shift the bar grid
        rt.clock = 13.37;
        rt.beat = 0.0;
        rt.play();
        assert_eq!(rt.clock, 0.0);
        rt.launch(a, 3);
        assert_eq!(rt.tracks[&a].queued, Some((Pending::Launch(3), 0.0)));
        rt.render(frames_per_beat * 2); // now at 2/4 of bar 1
        assert_eq!(rt.tracks[&a].playing.map(|p| p.started_at), Some(0.0));

        rt.launch(b, 0);
        assert_eq!(rt.tracks[&b].queued, Some((Pending::Launch(0), 4.0)), "waits for bar 2");
        rt.render(frames_per_beat);
        assert!(rt.tracks[&b].playing.is_none(), "still counting in at 3/4");
        rt.render(frames_per_beat + 64);
        assert_eq!(rt.tracks[&b].playing.map(|p| p.started_at), Some(4.0));
        assert_eq!(rt.beat.floor(), 4.0, "starts exactly on the song's bar 2");

        // a launch from a stopped transport starts at once
        rt.stop();
        rt.beat = 0.0;
        rt.launch(b, 0);
        assert!(rt.playing);
        assert_eq!(rt.tracks[&b].queued, Some((Pending::Launch(0), 0.0)));
    }

    #[test]
    fn follow_action_launches_the_next_filled_slot() {
        let (mut song, uid) = song_with_clips();
        song.quant = 0.0;
        song.tracks[0].slots[0].as_mut().unwrap().follow_action = FollowAction::Next;
        let mut rt = Rt::new(&song, 48_000.0);
        rt.launch(uid, 0);
        rt.render(24_000);
        assert_eq!(rt.tracks[&uid].playing.map(|p| p.slot), Some(3));
    }

    /// A clip that doesn't loop acts when it stops at the latest: with its start marker in (it
    /// plays only part of its length), or with Follow After counting past its end (#644).
    #[test]
    fn a_one_shot_clip_follows_when_it_stops() {
        for (marker, after) in [(0.0, 2), (1.0, 1)] {
            let (mut song, uid) = song_with_clips();
            song.quant = 0.0;
            let mut c = Clip::midi("A", [0, 0, 0], 4.0);
            c.looping = false;
            c.start_marker = marker;
            c.follow_after = after;
            c.follow_action = FollowAction::Next;
            song.tracks[0].slots[0] = Some(c);
            let mut rt = Rt::new(&song, 48_000.0);
            let fpb = (48_000.0 * 60.0 / song.tempo) as usize;
            rt.launch(uid, 0);
            // (just past the part it plays: 3 beats from the marker, or its 4 beats)
            rt.render(fpb * (4 - marker as usize) + 2_048);
            assert_eq!(rt.tracks[&uid].playing.map(|p| p.slot), Some(3), "marker {marker}, Follow After {after}: the next clip plays");
        }
    }
}
#[cfg(test)]
mod midi_fx_tests {
    use super::*;

    /// Runs `kind` over `chunks` chunks of 64 frames at 120 BPM / 48 kHz, feeding `input`
    /// (absolute frame, note on?, pitch) and collecting what comes out as absolute frames.
    fn run(kind: &str, params: &[(&str, f32)], input: &[(u64, bool, u8)], chunks: u64) -> Vec<(u64, bool, u8)> {
        let mut p = crate::fx::create(kind).unwrap();
        for (k, v) in params {
            p.set_param(k, *v);
        }
        let mut st = MidiFxState::of(kind);
        let mut out = vec![];
        for c in 0..chunks {
            let f0 = c * CHUNK as u64;
            let mut evs: Vec<Ev> = input
                .iter()
                .filter(|(f, ..)| *f >= f0 && *f < f0 + CHUNK as u64)
                .map(|(f, on, pitch)| Ev { offset: (*f - f0) as usize, on: *on, pitch: *pitch, vel: if *on { 100 } else { 0 }, id: 0 })
                .collect();
            midi_fx_timed_apply(kind, &*p, &mut st, 120.0, 48000.0, f0, CHUNK, &mut evs);
            out.extend(evs.iter().map(|e| (f0 + e.offset as u64, e.on, e.pitch)));
        }
        out
    }

    #[test]
    fn the_arpeggiator_plays_held_keys_one_per_step_upwards() {
        // a sixteenth at 120 BPM is 6000 frames
        let out = run("midi_arp", &[("rate", 2.0)], &[(0, true, 64), (0, true, 60)], 300);
        let ons: Vec<(u64, u8)> = out.iter().filter(|e| e.1).map(|e| (e.0, e.2)).collect();
        assert_eq!(ons[..3], [(0, 60), (6000, 64), (12000, 60)]);
        // every arpeggio note is ended
        let offs = out.iter().filter(|e| !e.1).count();
        assert!(offs >= 2);
    }

    /// Echo's rate, or Strum's spread, made shorter while a key is held: each copy's note-off
    /// still comes after its own note-on - it came first, ended nothing, and the copy hung (#704).
    #[test]
    fn a_shorter_echo_or_strum_leaves_no_copy_hanging() {
        for (kind, slow, fast) in [("midi_strum", ("spread", 400.0), ("spread", 5.0)), ("midi_echo", ("rate", 8.0), ("rate", 0.0))] {
            let mut p = crate::fx::create(kind).unwrap();
            p.set_param("sync", 1.0);
            p.set_param(slow.0, slow.1);
            let mut st = MidiFxState::default();
            let mut out: Vec<(u64, bool, u8, u32)> = vec![];
            for b in 0..800u64 {
                let f0 = b * CHUNK as u64;
                let mut evs = vec![];
                if b == 0 {
                    // a chord for Strum (a single key for Echo)
                    for pitch in [60u8, 64, 67] {
                        evs.push(Ev { offset: 0, on: true, pitch, vel: 100, id: pitch as u32 });
                    }
                }
                if b == 75 {
                    // about 100 ms in: the setting made short, then the keys let go
                    p.set_param(fast.0, fast.1);
                    for pitch in [60u8, 64, 67] {
                        evs.push(Ev { offset: 0, on: false, pitch, vel: 0, id: pitch as u32 });
                    }
                }
                midi_fx_timed_apply(kind, &*p, &mut st, 120.0, 48_000.0, f0, CHUNK, &mut evs);
                out.extend(evs.iter().map(|e| (f0 + e.offset as u64, e.on, e.pitch, e.id)));
            }
            out.sort_by_key(|e| (e.0, e.1));
            let mut sounding: Vec<(u8, u32)> = vec![];
            for (_, on, pitch, id) in &out {
                if *on {
                    sounding.push((*pitch, *id));
                } else if let Some(k) = sounding.iter().position(|s| *s == (*pitch, *id)) {
                    sounding.remove(k);
                }
            }
            assert!(sounding.is_empty(), "{kind}: copies left hanging: {sounding:?}");
        }
    }

    /// Pitch's 'drop' range mode drops only note-ons outside the range: a note held while the
    /// range (or transpose) changes still gets its note-off, and doesn't hang (#703).
    #[test]
    fn pitch_drop_mode_lets_every_note_off_through() {
        let mut p = crate::fx::create("midi_pitch").unwrap();
        p.set_param("range_mode", 1.0);
        p.set_param("lowest", 48.0);
        p.set_param("highest", 72.0);
        let song = Song::empty();
        let ev = |on: bool, pitch: u8| Ev { offset: 0, on, pitch, vel: if on { 100 } else { 0 }, id: 7 };
        let mut evs = vec![ev(true, 60), ev(true, 80)];
        midi_fx_apply("midi_pitch", &*p, &song, 0, &mut evs, &mut MidiFxState::default());
        assert_eq!(evs.iter().map(|e| (e.on, e.pitch)).collect::<Vec<_>>(), [(true, 60)], "a note-on outside is dropped");
        // the range lowered under the held note
        p.set_param("highest", 55.0);
        let mut evs = vec![ev(false, 60)];
        midi_fx_apply("midi_pitch", &*p, &song, 0, &mut evs, &mut MidiFxState::default());
        assert_eq!(evs.iter().map(|e| (e.on, e.pitch)).collect::<Vec<_>>(), [(false, 60)], "the held note's note-off still comes");
    }

    /// Stop (or Latch switched off) while a key is down: that key's note-off never comes, and
    /// Latch still let go of each chord when the next began - it waited for the key for good,
    /// stacking every later chord (#702).
    #[test]
    fn latch_lets_go_again_after_a_stop_with_a_key_down() {
        let p = crate::fx::create("midi_latch").unwrap();
        for stop in [false, true] {
            let mut st = MidiFxState::default();
            let ev = |on: bool, pitch: u8| Ev { offset: 0, on, pitch, vel: if on { 100 } else { 0 }, id: pitch as u32 };
            let mut f = 0u64;
            let mut step = |st: &mut MidiFxState, evs: Vec<Ev>| {
                let mut evs = evs;
                midi_fx_timed_apply("midi_latch", &*p, st, 120.0, 48_000.0, f, CHUNK, &mut evs);
                f += CHUNK as u64;
                evs
            };
            step(&mut st, vec![ev(true, 60)]);
            // Stop, or Latch switched off - the key's note-off is lost either way
            if stop {
                st.forget_notes();
            } else {
                let mut out = vec![];
                let_go_timed(&mut st, &mut out);
            }
            step(&mut st, vec![ev(true, 64)]);
            step(&mut st, vec![ev(false, 64)]);
            let out = step(&mut st, vec![ev(true, 67)]);
            assert!(out.iter().any(|e| !e.on && e.pitch == 64), "stop {stop}: the next chord lets the last go: {:?}", out.iter().map(|e| (e.on, e.pitch)).collect::<Vec<_>>());
        }
    }

    #[test]
    fn note_duration_ends_every_note_after_its_set_length() {
        let out = run("midi_length", &[("length", 250.0)], &[(0, true, 60), (100, false, 60)], 300);
        let offs: Vec<u64> = out.iter().filter(|e| !e.1).map(|e| e.0).collect();
        assert_eq!(offs, vec![12000], "the played note-off is ignored and the set length is used");
    }
}


/// For the tests' stand-in devices: the Plugin methods they leave as they are - their info, an
/// empty prepare, no parameters (`reset` and the method under test stay each stub's own).
#[cfg(test)]
macro_rules! stub_basics {
    ($info:expr) => {
        fn info(&self) -> &'static soundcraft_dsp::PluginInfo {
            $info
        }
        fn prepare(&mut self, _: f32, _: usize, _: usize) {}
        fn set_param(&mut self, _: &str, _: f32) -> bool {
            false
        }
        fn param(&self, _: &str) -> Option<f32> {
            None
        }
    };
}

#[cfg(test)]
mod routing_engine_tests {
    use super::*;
    use crate::dsp_common::test_util::louder;

    /// A set with "1 Lead" (MIDI, a synth), "2 Bus" (audio) and "3 Keys" (MIDI, no instrument).
    fn set() -> (Song, u64, u64, u64) {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let b = s.add_track(TrackKind::Audio, 1);
        let c = s.add_track(TrackKind::Midi, 2);
        s.tracks[a].name = "1 Lead".into();
        s.tracks[b].name = "2 Bus".into();
        s.tracks[c].name = "3 Keys".into();
        let synth = s.device("subtractive_synth").expect("synth");
        s.tracks[a].devices.push(synth);
        for t in &mut s.tracks {
            t.sends.iter_mut().for_each(|x| *x = 0.0);
        }
        let (ua, ub, uc) = (s.tracks[a].uid, s.tracks[b].uid, s.tracks[c].uid);
        (s, ua, ub, uc)
    }

    /// `set()` with two returns holding a Stereo Utility each (and nothing else); the lead
    /// reaches only Return A. Gives the Set and the utilities' ids.
    fn with_returns() -> (Song, u64, u64, u64) {
        let (mut s, ua, _, _) = set();
        s.add_return();
        s.add_return();
        let mut ids = vec![];
        for r in &mut s.returns {
            r.devices.clear();
        }
        for k in 0..2 {
            let d = s.device("stereo_utility").expect("utility");
            ids.push(d.uid);
            s.returns[k].devices.push(d);
            s.returns[k].sends.iter_mut().for_each(|x| *x = 0.0);
        }
        let a = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        s.tracks[a].output = "Sends Only".into();
        s.tracks[a].sends[0] = 1.0;
        (s, ua, ids[0], ids[1])
    }

    /// A return's devices follow their drawn automation and their modulators, as a track's do.
    #[test]
    fn a_returns_devices_follow_automation_and_modulators() {
        let (mut s, ua, ut_a, _) = with_returns();
        s.returns[0].auto.push(AutoLane { target: AutoTarget::Device { dev: ut_a, param: 0 }, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: 0.0 }, AutoPoint { beat: 64.0, value: 0.0, curve: 0.0 }], unlinked: 0.0 });
        let mut lfo = s.device("mod_lfo").expect("an LFO");
        lfo.toggle_mod_target((ut_a, 1));
        s.returns[0].devices.insert(0, lfo);
        let mut rt = Rt::new(&s, 48_000.0);
        rt.playing = true;
        rt.live.push(LiveEv { track: ua, on: true, pitch: 60, vel: 110, id: 0 });
        let mut moved = false;
        for _ in 0..40 {
            rt.render(480);
            let tr = &rt.tracks[&s.returns[0].uid];
            moved |= tr.devs.iter().any(|d| d.kind == "mod_lfo" && d.mod_out.abs() > 1e-4);
        }
        let tr = &rt.tracks[&s.returns[0].uid];
        let ut = tr.devs.iter().find(|d| d.uid == ut_a).unwrap();
        assert!((ut.cache[0] + 35.0).abs() < 1e-3, "the drawn gain (-35 dB) is applied: {}", ut.cache[0]);
        assert!(moved, "the return's LFO runs");
    }

    /// Main's modulators run, and a Main device keyed from a track gets that track's sound.
    #[test]
    fn mains_devices_get_modulators_and_their_sidechain() {
        let (mut s, ua, _, _) = with_returns();
        let ut = s.device("stereo_utility").expect("utility");
        let ut_m = ut.uid;
        let mut lfo = s.device("mod_lfo").expect("an LFO");
        lfo.toggle_mod_target((ut_m, 1));
        let mut comp = s.device("compressor").expect("a compressor");
        comp.sidechain = Some(ua);
        s.master.devices = vec![lfo, ut, comp];
        let mut rt = Rt::new(&s, 48_000.0);
        rt.playing = true;
        rt.live.push(LiveEv { track: ua, on: true, pitch: 60, vel: 110, id: 0 });
        let mut moved = false;
        for _ in 0..40 {
            rt.render(480);
            moved |= rt.tracks[&s.master.uid].devs.iter().any(|d| d.kind == "mod_lfo" && d.mod_out.abs() > 1e-4);
        }
        assert!(moved, "Main's LFO runs");
        assert!(rt.sc_bus.contains_key(&ua), "the lead's sound is kept for Main's compressor");
    }

    /// A compressor in a rack chain keyed by another track gets that track's sound and reacts
    /// to it (#573).
    #[test]
    fn a_rack_chain_effect_gets_its_sidechain() {
        let (mut s, ua, ub, _) = set();
        let bi = s.tracks.iter().position(|t| t.uid == ub).unwrap();
        let mut comp = s.device("compressor").expect("a compressor");
        comp.set("threshold", -40.0);
        comp.sidechain = Some(ua);
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "Duck".into(), devices: vec![comp], ..Default::default() }];
        s.tracks[bi].devices = vec![rack];
        let mut rt = Rt::new(&s, 48_000.0);
        rt.playing = true;
        rt.live.push(LiveEv { track: ua, on: true, pitch: 60, vel: 110, id: 0 });
        let mut gr = 0.0f32;
        for _ in 0..40 {
            rt.render(480);
            gr = gr.max(rt.tracks[&ub].devs[0].chains[0].devs[0].plugin.gain_reduction_db().abs());
        }
        assert!(rt.sc_bus.contains_key(&ua), "the lead's sound is kept for the chain's compressor");
        assert!(gr > 1.0, "the compressor ducks to the lead: {gr} dB");
    }

    /// A return's send to a later return is heard; sends back (to itself or an earlier one)
    /// can't feed back.
    #[test]
    fn a_return_sends_on_to_later_returns_only() {
        let (mut s, ua, _, _) = with_returns();
        s.returns[0].output = "Sends Only".into();
        s.returns[0].sends[1] = 1.0;
        s.returns[1].sends[0] = 1.0;
        s.returns[1].sends[1] = 1.0;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.live.push(LiveEv { track: ua, on: true, pitch: 60, vel: 110, id: 0 });
        let mut peak = 0.0f32;
        for _ in 0..40 {
            rt.render(480);
            peak = rt.out.iter().fold(peak, louder);
        }
        assert!(peak > 0.01, "Return A's send reaches Return B, and so Main: {peak}");
        assert!(peak.is_finite() && peak < 8.0, "nothing feeds back: {peak}");
    }

    fn play(song: &Song, on: u64) -> Rt {
        let mut rt = Rt::new(song, 48_000.0);
        rt.live.push(LiveEv { track: on, on: true, pitch: 60, vel: 110, id: 0 });
        rt.render(4_800);
        rt
    }

    /// Live MPE expression: the queue is emptied every block whatever the instrument (and for
    /// tracks that are gone), and two notes of one pitch on two channels keep their own - one
    /// let go doesn't end the other's.
    #[test]
    fn live_note_expression_never_piles_up_and_keeps_each_note() {
        let (mut s, ua, _, uc) = set();
        // track a: a plain synth (no per-note expression); track c: the Duo Synth (per note)
        let duo = s.device("duo_synth").expect("duo");
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        s.tracks[ci].devices.push(duo);
        let mut rt = Rt::new(&s, 48_000.0);
        rt.live_note_expr.push((ua, 2, 60, 0, 5.0));
        rt.live_note_expr.push((999_999, 2, 60, 0, 5.0));
        rt.render(512);
        assert!(rt.live_note_expr.is_empty(), "the queue is emptied every block");
        // two notes of C4 (ids 1 and 2: two MPE fingers), each with its own bend, which reaches
        // the note with that id - under one lock with its note-on, as live input sends them
        rt.live.push(LiveEv { track: uc, on: true, pitch: 60, vel: 100, id: 1 });
        rt.queue_note_expr((uc, 1, 60, 0, 3.0));
        rt.live.push(LiveEv { track: uc, on: true, pitch: 60, vel: 100, id: 2 });
        rt.queue_note_expr((uc, 2, 60, 0, -4.0));
        rt.render(512);
        assert_eq!(rt.tracks[&uc].live_expr.len(), 2);
        // note 1 lets go: note 2 keeps its bend and stays held
        rt.live.push(LiveEv { track: uc, on: false, pitch: 60, vel: 0, id: 1 });
        rt.render(512);
        let left: Vec<(u32, f32)> = rt.tracks[&uc].live_expr.iter().map(|(k, v)| (*k, v.0[0])).collect();
        assert_eq!(left, vec![(2, -4.0)]);
        assert_eq!(rt.tracks[&uc].live_held, vec![(60, 2)]);
        assert!(rt.tracks[&uc].note_expr.iter().any(|e| (e.0, e.1, e.2) == (60, 2, -4.0)));
        // a quick retrigger: the new note (id 3) keeps the start values queued with it, whatever
        // the last note's ending left in the queue
        rt.live.push(LiveEv { track: uc, on: false, pitch: 60, vel: 0, id: 2 });
        rt.queue_note_expr((uc, 2, 60, 3, 0.0));
        rt.live.push(LiveEv { track: uc, on: true, pitch: 60, vel: 100, id: 3 });
        rt.queue_note_expr((uc, 3, 60, 1, 0.9));
        rt.render(512);
        assert_eq!(rt.tracks[&uc].live_expr.get(&3).map(|v| v.0[1]), Some(0.9));
        // with nothing rendering the queue stays small: a newer value replaces a waiting one,
        // and it never holds more than 4,096
        let mut idle = Rt::new(&s, 48_000.0);
        for k in 0..10_000 {
            idle.queue_note_expr((uc, 2, 60, 0, k as f32));
        }
        assert_eq!(idle.live_note_expr, vec![(uc, 2, 60, 0, 9_999.0)]);
        for k in 0..10_000u32 {
            idle.queue_note_expr((uc + k as u64, 2, 60, 1, 0.5));
        }
        assert_eq!(idle.live_note_expr.len(), 4096);
    }

    /// An instrument that knows notes only by pitch keeps one of two same-pitch live notes
    /// sounding until the last lets go; one that knows ids gets each note-off at once.
    #[test]
    fn a_same_pitch_note_off_waits_for_the_last_on_a_pitch_only_instrument() {
        #[derive(Default)]
        struct Count {
            ids: bool,
            offs: Vec<(u8, u32)>,
        }
        impl Plugin for Count {
            stub_basics!(&crate::inst::DUO_INFO);
            fn reset(&mut self) {}
            fn process(&mut self, _io: &mut [Vec<f32>], _frames: usize) {}
            fn note_ids(&self) -> bool {
                self.ids
            }
            fn note_off_id(&mut self, _offset: usize, note: u8, id: u32) {
                self.offs.push((note, id));
            }
        }
        let ev = |on: bool, pitch: u8, id: u32| Ev { offset: 0, on, pitch, vel: if on { 100 } else { 0 }, id };
        // two live notes reach the instrument as C5 - one played as C4 behind a +12 transpose
        // (the pitches as delivered count) - note 1 lets go while note 2 is still down; then 2
        for ids in [false, true] {
            let mut p = Count { ids, ..Default::default() };
            let mut sounding = vec![];
            super::deliver_notes(&mut p, &mut sounding, &[ev(true, 72, 1), ev(true, 72, 2)], &[(60, 1), (60, 2)], 64);
            super::deliver_notes(&mut p, &mut sounding, &[ev(false, 72, 1)], &[(60, 2)], 64);
            super::deliver_notes(&mut p, &mut sounding, &[ev(false, 72, 2)], &[], 64);
            assert_eq!(p.offs, if ids { vec![(72, 1), (72, 2)] } else { vec![(72, 2)] });
            assert!(sounding.is_empty());
        }
        // a note whose key is no longer down (its note-off went missing upstream) holds nothing
        // back: a later note of that pitch is let go at once
        let mut p = Count::default();
        let mut sounding = vec![];
        super::deliver_notes(&mut p, &mut sounding, &[ev(true, 60, 5), ev(true, 60, 6)], &[(60, 6)], 64);
        super::deliver_notes(&mut p, &mut sounding, &[ev(false, 60, 6)], &[], 64);
        assert_eq!(p.offs, vec![(60, 6)]);
    }

    /// Hi-Quality switched on or off on a reverb that is ringing: its tail plays on (the old
    /// instance rings out beside the new one) instead of stopping dead - an effect that doesn't say
    /// how long it rings stopped within 2 ms as Hi-Quality went off (#1509); the Looper is never
    /// oversampled (a recorded loop can't move to a new instance).
    #[test]
    fn switching_hi_quality_keeps_a_tail() {
        assert!(!crate::oversample::can_oversample("looper"));
        assert!(crate::oversample::can_oversample("room_reverb"));
        // (a reverb says how long its tail is; the Filter Delay doesn't, and gets the default)
        let tail_after_switch = |kind: &str, params: &[(&str, f32)], from: bool, switch: bool| -> f32 {
            let (mut s, ua, _, _) = set();
            let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
            let mut fx = s.device(kind).expect("effect");
            for (k, v) in params {
                fx.set(k, *v);
            }
            fx.hq = from;
            s.tracks[ai].devices.push(fx);
            let mut rt = Rt::new(&s, 48_000.0);
            rt.live.push(LiveEv { track: ua, on: true, pitch: 60, vel: 110, id: 1 });
            rt.render(9_600);
            rt.live.push(LiveEv { track: ua, on: false, pitch: 60, vel: 0, id: 1 });
            rt.render(2_400);
            if switch {
                let n = s.tracks[ai].devices.len();
                s.tracks[ai].devices[n - 1].hq = !from;
                rt.sync(&s);
            }
            rt.render(4_800);
            rt.tracks.get_mut(&ua).unwrap().peak = [0.0; 2];
            rt.render(4_800);
            rt.tracks[&ua].peak[0]
        };
        let delay: &[(&str, f32)] = &[("dry", -36.0), ("l_fb", 85.0), ("m_fb", 85.0), ("r_fb", 85.0)];
        for (kind, params) in [("room_reverb", &[("mix", 100.0)][..]), ("filter_delay", delay)] {
            for from in [false, true] {
                let (kept, switched) = (tail_after_switch(kind, params, from, false), tail_after_switch(kind, params, from, true));
                assert!(kept > 1e-4, "{kind} rings: {kept}");
                // (without the ring-out a reverb falls to under a third; a delay with no tail said
                // to nothing)
                assert!(switched > kept * 0.7, "{kind}, Hi-Quality first {from}, switched: the tail goes on ({switched} against {kept})");
            }
        }
        // (one that says nothing about its tail says so in Hi-Quality too)
        let silent = |hq: bool| {
            let p = crate::fx::create("auto_filter").unwrap();
            if hq { crate::oversample::Oversampled::new(p).tail_samples() } else { p.tail_samples() }
        };
        assert_eq!((silent(false), silent(true)), (0, 0));
    }

    /// A playing clip is followed to its row by its id when the Set's rows change - a scene
    /// deleted above it, the step undone - and a clip whose row is deleted stops (#65, #317,
    /// #322, #324).
    #[test]
    fn a_playing_clip_is_followed_by_its_id() {
        let (mut s, ua, _, _) = set();
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        while s.scenes.len() < 4 {
            s.scenes.push(crate::model::Scene::new("x"));
        }
        s.fix();
        let clip = |name: &str| {
            let mut c = Clip::midi(name, [0, 0, 0], 4.0);
            c.notes = vec![crate::model::Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
            c
        };
        s.tracks[ai].slots[1] = Some(clip("one"));
        s.tracks[ai].slots[2] = Some(clip("two"));
        s.fix();
        let two = s.tracks[ai].slots[2].as_ref().unwrap().id;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        rt.launch(ua, 2);
        rt.render(48_000);
        assert_eq!(rt.tracks[&ua].playing.map(|p| p.slot), Some(2));
        // scene 0 deleted: "two" is now in row 1, and plays on there (not "one")
        let before = s.clone();
        for t in s.tracks.iter_mut() {
            t.slots.remove(0);
        }
        s.scenes.remove(0);
        rt.sync(&s);
        assert_eq!(rt.tracks[&ua].playing.map(|p| (p.slot, p.clip)), Some((1, two)));
        // undone: back to row 2
        rt.sync(&before);
        assert_eq!(rt.tracks[&ua].playing.map(|p| p.slot), Some(2));
        // a stop waiting on an empty slot whose scene is deleted stays a stop - it doesn't launch
        // the clip that moves into that row (#352)
        rt.tracks.get_mut(&ua).unwrap().queued = Some((Pending::Launch(0), 1e9));
        let mut no_row0 = before.clone();
        for t in no_row0.tracks.iter_mut() {
            t.slots.remove(0);
        }
        no_row0.scenes.remove(0);
        rt.sync(&no_row0);
        assert!(matches!(rt.tracks[&ua].queued, Some((Pending::Stop, _))), "{:?}", rt.tracks[&ua].queued.map(|q| q.0));
        rt.tracks.get_mut(&ua).unwrap().queued = None;
        rt.sync(&before);
        // its own row deleted: it stops
        let mut gone = before.clone();
        for t in gone.tracks.iter_mut() {
            t.slots.remove(2);
        }
        gone.scenes.remove(2);
        rt.sync(&gone);
        assert!(rt.tracks[&ua].playing.is_none());
    }

    /// A playing clip given a new id - a copy with its id landed earlier in the Set - plays on
    /// in its row (#332); a different clip with the same name, length and note count in that row
    /// doesn't take over: the notes' pitches must match too (#355).
    #[test]
    fn a_renumbered_clip_plays_on_and_a_look_alike_does_not() {
        let (mut s, ua, _, _) = set();
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        let clip = |pitch: u8| {
            let mut c = Clip::midi("same", [0, 0, 0], 4.0);
            c.notes = vec![crate::model::Note { pitch, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
            c
        };
        s.tracks[ai].slots[0] = Some(clip(60));
        s.fix();
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        rt.launch(ua, 0);
        rt.render(48_000);
        assert!(rt.tracks[&ua].playing.is_some_and(|p| p.slot == 0));
        let mut renumbered = s.clone();
        renumbered.tracks[ai].slots[0].as_mut().unwrap().id += 1_000;
        rt.sync(&renumbered);
        assert_eq!(rt.tracks[&ua].playing.map(|p| p.slot), Some(0), "the renumbered clip plays on");
        let mut other = renumbered.clone();
        let mut c = clip(72);
        c.id = renumbered.tracks[ai].slots[0].as_ref().unwrap().id + 1_000;
        other.tracks[ai].slots[0] = Some(c);
        rt.sync(&other);
        assert!(rt.tracks[&ua].playing.is_none(), "a look-alike with other notes doesn't take over");
    }

    /// The loop's first note plays on every pass even when the tempo lane drops to well under
    /// half right after the loop end (the wrap trusts `loop_cut`'s own record, #319, #330).
    #[test]
    fn the_loop_start_plays_when_the_tempo_drops_past_the_end() {
        let (mut s, ua, _, _) = set();
        s.tempo = 233.0;
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        let mut c = Clip::midi("loop", [0, 0, 0], 4.0);
        c.notes = vec![crate::model::Note { pitch: 60, start: 0.0, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
        s.tracks[ai].arrangement.push(crate::model::ArrClip { start: 0.0, len: 4.0, clip: c, offset: 0.0, fade_in: 0.0, fade_out: 0.0, fade_in_from: 0.0, fade_out_to: 0.0, chase: false, chase_from: 0.0 });
        // (the lane's slowest: a quarter of the loop's tempo, so the overshoot the cut leaves is
        // more than two frames' worth at the new tempo about half the time)
        s.master.auto.push(crate::model::tempo_lane(&[(0.0, 233.0, 0.0), (4.0, 233.0, 0.0), (4.0, 60.0, 0.0), (64.0, 60.0, 0.0)]));
        s.loop_on = true;
        s.loop_start = 0.0;
        s.loop_len = 4.0;
        let mut rt = Rt::new(&s, 44_100.0);
        rt.play();
        // eight passes at 233 BPM (frames never land exactly on the loop end) and a bit
        let frames = (8.0 * 4.0 * 60.0 / 233.0 * 44_100.0) as usize + 1_000;
        let mut done = 0;
        while done < frames {
            rt.render(441);
            done += 441;
        }
        assert_eq!(rt.notes_sent, 9, "one note per pass");
    }

    /// Only the hair `loop_cut` leaves plays the notes from the loop start at once: a playhead
    /// that starts most of a beat past the loop end (#221), or a stale cut record from an earlier
    /// block (#353), doesn't fire every 1/16 note it skipped together.
    #[test]
    fn a_wrap_from_past_the_loop_end_fires_no_burst() {
        let (mut s, ua, _, _) = set();
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        let mut c = Clip::midi("hats", [0, 0, 0], 16.0);
        c.notes = (0..64).map(|k| crate::model::Note { pitch: 42, start: k as f64 * 0.25, len: 0.1, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }).collect();
        s.tracks[ai].arrangement.push(crate::model::ArrClip { start: 0.0, len: 16.0, clip: c, offset: 0.0, fade_in: 0.0, fade_out: 0.0, fade_in_from: 0.0, fade_out_to: 0.0, chase: false, chase_from: 0.0 });
        s.loop_on = true;
        s.loop_start = 0.0;
        s.loop_len = 16.0;
        let burst = |stale_cut: bool| {
            let mut rt = Rt::new(&s, 48_000.0);
            rt.play();
            rt.render(64);
            rt.beat = 16.9;
            if stale_cut {
                // (as if the block before had been cut at the loop end, then the playhead moved)
                rt.cut_at_loop = Some(16.0);
            }
            let before = rt.notes_sent;
            rt.render(64);
            rt.notes_sent - before
        };
        assert!(burst(false) <= 1, "{} notes at once from 16.9", burst(false));
        assert!(burst(true) <= 1, "{} notes at once with a stale cut record", burst(true));
    }

    /// Play doesn't bring back a clip that was deactivated while the transport was stopped (#350).
    #[test]
    fn play_does_not_resume_a_deactivated_clip() {
        let (mut s, ua, _, _) = set();
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        let mut c = Clip::midi("c", [0, 0, 0], 4.0);
        c.notes = vec![crate::model::Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
        s.tracks[ai].slots[0] = Some(c);
        s.fix();
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        rt.launch(ua, 0);
        rt.render(48_000);
        assert!(rt.tracks[&ua].playing.is_some());
        rt.stop();
        s.tracks[ai].slots[0].as_mut().unwrap().active = false;
        rt.sync(&s);
        rt.play();
        rt.render(4_800);
        assert!(rt.tracks[&ua].playing.is_none(), "the deactivated clip stays stopped");
    }

    /// A clip whose track Stop was pressed (queued for the bar line) stays stopped when the
    /// transport stops before the bar and plays again; a launch queued for another slot is the
    /// clip that comes back, not the one it was replacing (#801).
    #[test]
    fn a_queued_stop_or_launch_wins_over_the_playing_clip_at_the_next_play() {
        let (mut s, ua, _, _) = set();
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        for k in 0..2 {
            let mut c = Clip::midi("c", [0, 0, 0], 4.0);
            c.notes = vec![crate::model::Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
            s.tracks[ai].slots[k] = Some(c);
        }
        s.quant = 4.0;
        s.fix();
        let start = |s: &Song| {
            let mut rt = Rt::new(s, 48_000.0);
            rt.play();
            rt.launch(ua, 1);
            rt.render(48_000);
            assert_eq!(rt.tracks[&ua].playing.map(|p| p.slot), Some(1), "slot 1 plays");
            rt
        };
        // the track's Stop, queued for the bar line; the transport stops before it
        let mut rt = start(&s);
        rt.stop_track(ua);
        assert!(matches!(rt.tracks[&ua].queued, Some((Pending::Stop, _))), "the Stop waits for the bar");
        rt.stop();
        rt.play();
        rt.render(4_800);
        assert!(rt.tracks[&ua].playing.is_none(), "the stopped clip stays stopped");
        // a launch of slot 0, queued; the transport stops before it
        let mut rt = start(&s);
        rt.launch(ua, 0);
        assert!(matches!(rt.tracks[&ua].queued, Some((Pending::Launch(0), _))), "the launch waits for the bar");
        rt.stop();
        rt.play();
        rt.render(4_800);
        assert_eq!(rt.tracks[&ua].playing.map(|p| p.slot), Some(0), "the queued clip is the one that comes back");
    }

    /// A track whose Audio To goes to another (not a group) track: its stem holds its sound,
    /// through that track, and not that track's own clips. The destination was muted, and the
    /// stem was silence (#707).
    #[test]
    fn a_stem_follows_audio_to_another_track() {
        let (mut s, ua, ub, _) = set();
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        let bi = s.tracks.iter().position(|t| t.uid == ub).unwrap();
        s.tracks[ai].output = crate::model::track_tag(bi, &s.tracks[bi]);
        // (a bus hears what is routed to it with Monitor In)
        s.tracks[bi].monitor = 0;
        let mut c = Clip::midi("held", [0, 0, 0], 4.0);
        c.notes = vec![crate::model::Note { pitch: 60, start: 0.0, len: 4.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
        s.tracks[ai].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
        // the bus's own clip: a steady tone that A's stem mustn't hold
        let tone: Vec<f32> = (0..96_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
        let mut bc = Clip::midi("bus tone", [0, 0, 0], 4.0);
        bc.notes.clear();
        bc.audio = Some(crate::model::AudioRef { path: "tone.wav".into(), data: Some(Arc::new(crate::model::AudioData::new(48_000.0, vec![tone.clone(), tone]))) });
        s.tracks[bi].arrangement = vec![ArrClip::new(0.0, 4.0, bc)];
        s.fix();
        assert_eq!(crate::model::routing_plan(&s).audio_to[ai], Some(bi), "A goes to B");
        let peak_of = |song: &Song| {
            let mut rt = Rt::new_offline(song, 48_000.0);
            rt.back_to_arrangement();
            rt.sync(song);
            rt.beat = 0.0;
            rt.playing = true;
            let mut peak = 0.0f32;
            for _ in 0..40 {
                rt.render(1_024);
                peak = rt.out.iter().fold(peak, louder);
            }
            peak
        };
        let mut to_main = s.clone();
        to_main.tracks[ai].output.clear();
        to_main.tracks[bi].arrangement.clear();
        assert!(peak_of(&to_main) > 0.01, "A to Main is heard");
        let mut only_a = s.clone();
        only_a.tracks[bi].arrangement.clear();
        assert!(peak_of(&only_a) > 0.01, "A is heard through B in the Set");
        let stem = stem_song(&s, ai);
        assert!(peak_of(&stem) > 0.01, "A's stem holds A's sound");
        // with A's notes gone, its stem is silent: the bus's own clip isn't in it
        let mut quiet = s.clone();
        quiet.tracks[ai].arrangement[0].clip.notes.clear();
        assert!(peak_of(&stem_song(&quiet, ai)) < 1e-4, "the bus's own clip isn't in A's stem");
    }

    /// A device inside a rack's chain is found for its editor and its meter, as a track's own
    /// device is: only the top level was searched (#705).
    #[test]
    fn a_device_in_a_rack_chain_has_its_editor_and_meter() {
        let (mut s, ua, _, _) = set();
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        let util = s.device("stereo_utility").unwrap();
        let inner = util.uid;
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "A".into(), devices: vec![util], ..Default::default() }];
        s.tracks[ai].devices.push(rack);
        s.tracks[ai].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.live.push(LiveEv { track: ua, on: true, pitch: 60, vel: 110, id: 1 });
        rt.render(4_800);
        let p = rt.probe(ua, inner).expect("the chain's device is found");
        assert!(p.peak > 0.01, "and metered: {}", p.peak);
        let e = rt.open_editor(inner).err().unwrap_or_default();
        assert_ne!(e, "that device is not running", "its editor is asked for");
    }

    /// A rack with no chains yet passes the sound through: after a synth it silenced the track
    /// (#701).
    #[test]
    fn an_empty_rack_lets_the_sound_through() {
        let (mut s, ua, _, _) = set();
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        let rack = s.device("rack").unwrap();
        assert!(rack.chains.is_empty(), "a new rack has no chains");
        s.tracks[ai].devices.push(rack);
        s.tracks[ai].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.live.push(LiveEv { track: ua, on: true, pitch: 60, vel: 110, id: 1 });
        rt.render(4_800);
        let peak = rt.tracks[&ua].peak[0].max(rt.tracks[&ua].peak[1]);
        assert!(peak > 0.01, "the synth before the empty rack is heard: {peak}");
    }

    /// A track inside a group rendered on its own (Consolidate, Freeze): its sound reaches the
    /// render, not the group that the render mutes with every other track (#660).
    #[test]
    fn a_track_in_a_group_renders_its_own_sound() {
        let (mut s, ua, ub, _) = set();
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        let bi = s.tracks.iter().position(|t| t.uid == ub).unwrap();
        s.tracks[bi].is_group = true;
        s.tracks[bi].name = "Group".into();
        s.tracks[ai].group = Some(ub);
        let mut c = Clip::midi("held", [0, 0, 0], 2.0);
        c.notes = vec![crate::model::Note { pitch: 60, start: 0.0, len: 2.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
        s.tracks[ai].arrangement = vec![ArrClip::new(0.0, 2.0, c)];
        s.fix();
        assert_eq!(s.tracks[ai].group, Some(ub), "still in the group");
        let (data, _) = render_track(&s, ai, 48_000).expect("a render");
        let peak = data.iter().fold(0.0f32, louder);
        assert!(peak > 0.01, "the grouped track's sound is in the render: {peak}");
    }

    /// The sample place devices are told rises by exactly the block's frames from block to
    /// block, across Tempo Nudge held up and a step in the tempo lane, and starts where the beat
    /// is (at beat 64, 120 BPM, 48 kHz: 1,536,000); it jumped back when the rate changed (#910).
    #[test]
    fn the_transport_counts_samples_on_whatever_the_rate() {
        let mut s = Song::empty();
        s.add_track(TrackKind::Midi, 0);
        s.tempo = 120.0;
        s.master.auto.push(crate::model::tempo_lane(&[(0.0, 120.0, 0.0), (66.0, 120.0, 0.0), (66.0, 90.0, 0.0)]));
        s.fix();
        let mut rt = Rt::new(&s, 48_000.0);
        rt.threads_here = 1;
        rt.back_to_arrangement();
        rt.locate(64.0);
        rt.play();
        rt.beat = 64.0;
        rt.render(CHUNK);
        assert_eq!(rt.last_transport.0, 1_536_000, "where beat 64 is");
        let mut last = rt.last_transport.0;
        for k in 0..1_000 {
            if k == 50 {
                rt.readout.nudge_dir.store(1, Relaxed);
            }
            if k == 150 {
                rt.readout.nudge_dir.store(0, Relaxed);
            }
            rt.render(CHUNK);
            let now = rt.last_transport.0;
            assert_eq!(now - last, CHUNK as i64, "block {k}: from {last} to {now} (beat {})", rt.beat);
            last = now;
        }
        assert!(rt.beat > 66.0, "past the tempo step: {}", rt.beat);
    }

    /// A Looper playing a loop with a long rest in it, with no input, plays on round the loop: the
    /// engine rested it after three silent blocks and the loop stopped in its rest (#915).
    #[test]
    fn a_looper_plays_on_through_a_rest_in_its_loop() {
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Audio, 0);
        s.tracks[t].devices = vec![s.device("looper").unwrap()];
        s.fix();
        let uid = s.tracks[t].uid;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.threads_here = 1;
        rt.back_to_arrangement();
        rt.play();
        rt.render(512);
        // a loop recorded straight into the device: a short burst, then 4,000 samples of rest
        {
            let d = &mut rt.tracks.get_mut(&uid).unwrap().devs[0];
            d.plugin.set_param("state", 1.0);
            let mut io = vec![vec![0.0f32; 4_100]; 2];
            for c in io.iter_mut() {
                for v in c[..100].iter_mut() {
                    *v = 0.5;
                }
            }
            d.plugin.process(&mut io, 4_100);
            d.plugin.set_param("state", 2.0);
        }
        // three times round, with nothing coming in: the burst is heard on each round
        let mut out = vec![];
        for _ in 0..24 {
            rt.render(512);
            out.extend(rt.out.iter().step_by(2).copied());
        }
        let loud: Vec<usize> = out.chunks(4_100).map(|c| c.iter().filter(|v| v.abs() > 0.1).count()).collect();
        assert!(loud.iter().take(2).all(|&n| n > 50), "each round plays its burst: {loud:?}");
    }

    /// A device taken out of the Set, and a deleted track's devices, aren't dropped while the
    /// engine's lock is held - a hosted plug-in shuts down when dropped, and the audio waited -
    /// but put aside and let go once the lock is released (#970).
    #[test]
    fn removed_devices_are_let_go_after_the_lock() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let b = s.add_track(TrackKind::Audio, 1);
        s.tracks[a].devices = vec![s.device("gain").unwrap(), s.device("chorus").unwrap()];
        s.tracks[b].devices = vec![s.device("gain").unwrap()];
        s.fix();
        let (chorus, gone_track) = (s.tracks[a].devices[1].uid, s.tracks[b].devices[0].uid);
        let engine = std::sync::Mutex::new(Rt::new(&s, 48_000.0));
        sync_song(&engine, &s);
        let mut s2 = s.clone();
        s2.tracks[a].devices.truncate(1);
        s2.tracks.remove(b);
        // what the sync does under the lock
        {
            let mut rt = engine.lock().unwrap();
            let old = rt.sync_with(&s2, Arc::new(crate::model::grooved(&s2)));
            drop(old);
            let held: Vec<u64> = LET_GO.with(|v| v.borrow().iter().map(|d| d.uid).collect());
            assert!(held.contains(&chorus) && held.contains(&gone_track), "put aside, not dropped under the lock: {held:?}");
        }
        let_go_now();
        assert!(LET_GO.with(|v| v.borrow().is_empty()), "let go once the lock is released");
        // and sync_song itself leaves nothing put aside
        sync_song(&engine, &s);
        sync_song(&engine, &s2);
        assert!(LET_GO.with(|v| v.borrow().is_empty()), "sync_song lets go after its lock");
    }

    /// A removed hosted plug-in that switches the drawing context when it shuts down (its editor
    /// closing) leaves AbleCraft's context current: when a sync lets go of it, through
    /// `sync_song` and `Rt::sync`, and when a new sample rate rebuilds the engine (#997: #970
    /// moved the drops out of `sync_with`'s keep, and `rebuild_at` had none).
    #[test]
    fn a_removed_plug_in_closing_its_window_leaves_ablecrafts_context_current() {
        use crate::glkeep::fake;
        thread_local!(static CLOSED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
        struct ClosesItsWindow;
        impl Plugin for ClosesItsWindow {
            stub_basics!(crate::fx::info("gain").unwrap());
            fn reset(&mut self) {}
            fn process(&mut self, _: &mut [Vec<f32>], _: usize) {}
        }
        impl Drop for ClosesItsWindow {
            fn drop(&mut self) {
                // the editor's teardown makes its own context current
                fake::switch_egl(Some([7, 70, 70, 77]));
                CLOSED.with(|c| c.set(c.get() + 1));
            }
        }
        let closed = || CLOSED.with(|c| c.get());
        let ours = [1, 2, 2, 3];
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let b = s.add_track(TrackKind::Audio, 1);
        s.tracks[a].devices = vec![s.device("gain").unwrap(), s.device("gain").unwrap()];
        s.tracks[b].devices = vec![s.device("gain").unwrap()];
        s.fix();
        let (ua, ub) = (s.tracks[a].uid, s.tracks[b].uid);
        // (a) through sync_song: a device taken out and a deleted track's device
        let engine = std::sync::Mutex::new(Rt::new(&s, 48_000.0));
        sync_song(&engine, &s);
        {
            let mut rt = engine.lock().unwrap();
            rt.tracks.get_mut(&ub).unwrap().devs[0].plugin = Box::new(ClosesItsWindow);
            rt.tracks.get_mut(&ua).unwrap().devs[1].plugin = Box::new(ClosesItsWindow);
        }
        let mut s2 = s.clone();
        s2.tracks[a].devices.truncate(1);
        s2.tracks.remove(b);
        fake::start(ours);
        sync_song(&engine, &s2);
        assert_eq!(closed(), 2, "both plug-ins let go of");
        assert_eq!(fake::egl(), Some(ours), "AbleCraft's context current after sync_song");
        fake::end();
        // (b) through Rt::sync
        let mut rt = Rt::new(&s, 48_000.0);
        rt.tracks.get_mut(&ua).unwrap().devs[1].plugin = Box::new(ClosesItsWindow);
        fake::start(ours);
        rt.sync(&s2);
        assert_eq!(closed(), 3);
        assert_eq!(fake::egl(), Some(ours), "AbleCraft's context current after Rt::sync");
        fake::end();
        // (c) a new sample rate: the old engine dropped by rebuild_at
        let mut rt = Rt::new(&s, 48_000.0);
        rt.tracks.get_mut(&ua).unwrap().devs[0].plugin = Box::new(ClosesItsWindow);
        fake::start(ours);
        rt.rebuild_at(44_100.0);
        assert_eq!(closed(), 4);
        assert_eq!(fake::egl(), Some(ours), "AbleCraft's context current after rebuild_at");
        fake::end();
    }

    /// A Dual Reverb with a short Decay and a long Predelay, given one hit and then silence, is
    /// still running when the hit's reverb comes out: the engine rested it before, its tail
    /// counting only the decay, and the reverb was never heard (#918).
    #[test]
    fn a_predelayed_dual_reverb_is_heard_before_it_rests() {
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Audio, 0);
        s.tracks[t].devices = vec![s.device("dual_reverb").unwrap()];
        s.fix();
        let uid = s.tracks[t].uid;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.threads_here = 1;
        rt.back_to_arrangement();
        rt.play();
        rt.render(512);
        // the hit goes straight into the device; the track itself brings only silence
        {
            let d = &mut rt.tracks.get_mut(&uid).unwrap().devs[0];
            for (id, v) in [("decay", 0.2), ("predelay", 250.0), ("mix", 100.0)] {
                d.plugin.set_param(id, v);
            }
            let mut io = vec![vec![0.0f32; 512]; 2];
            for c in io.iter_mut() {
                for v in c[..64].iter_mut() {
                    *v = 0.5;
                }
            }
            d.plugin.process(&mut io, 512);
        }
        // 250 ms is 12,000 samples: the reverb comes out after that
        let mut out = vec![];
        for _ in 0..40 {
            rt.render(512);
            out.extend(rt.out.iter().step_by(2).copied());
        }
        let late = out.iter().skip(11_000).fold(0.0f32, louder);
        assert!(late > 0.01, "the predelayed reverb is heard: peak {late}");
    }

    /// The audio callback asks for no memory and frees none when Main Out 5.1 is switched on,
    /// off and on, when the callback asks for a bigger block, or when a sidechain is taken away:
    /// each is made ready (or let go) on the screen's side, when the Set syncs (#909).
    #[test]
    fn render_asks_for_no_memory_across_layout_changes() {
        let (mut s, ua, _, uc) = set();
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        let mut comp = s.device("compressor").expect("a compressor");
        comp.sidechain = Some(ua);
        s.tracks[ci].devices.push(comp);
        s.fix();
        let mut rt = Rt::new(&s, 48_000.0);
        rt.threads_here = 1;
        rt.back_to_arrangement();
        rt.play();
        for _ in 0..4 {
            rt.render(512);
        }
        let quiet = |rt: &mut Rt, frames: usize, what: &str| {
            let (asked, freed, _) = crate::alloc_count::count(|| rt.render(frames));
            assert_eq!((asked, freed), (0, 0), "{what}");
        };
        quiet(&mut rt, 512, "the keyed effect running");
        for (on, what) in [(true, "5.1 on"), (false, "5.1 off"), (true, "5.1 on again")] {
            s.surround = on;
            rt.sync(&s);
            quiet(&mut rt, 512, what);
        }
        rt.sync(&s);
        quiet(&mut rt, 4_096, "a bigger block");
        s.tracks[ci].devices.last_mut().unwrap().sidechain = None;
        rt.sync(&s);
        quiet(&mut rt, 512, "the sidechain taken away");
    }

    /// A track peaking at +6 dB rendered offline (Freeze, Consolidate, an export) keeps its peaks
    /// past 0 dB for a float file or Normalize; played live it is still held to -1..1 on the way to
    /// the sound card (#908: renders were flat-topped at 0 dB).
    #[test]
    fn an_offline_render_keeps_what_is_past_0_db() {
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Audio, 0);
        let data = Arc::new(crate::model::AudioData::new(48_000.0, vec![(0..96_000).map(|i| (i as f32 * 0.05).sin() * 2.0).collect()]));
        let mut c = Clip::midi("loud", [0, 0, 0], 4.0);
        c.audio = Some(crate::model::AudioRef { path: "loud.wav".into(), data: Some(data) });
        s.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
        let (out, _) = render_track(&s, t, 48_000).expect("a render");
        let peak = out.iter().fold(0.0f32, louder);
        assert!(peak > 1.5, "the render keeps its +6 dB peaks: {peak}");
        // live: held to full scale for the sound card
        let mut rt = Rt::new(&s, 48_000.0);
        rt.back_to_arrangement();
        rt.play();
        rt.render(8_192);
        let live = rt.out.iter().fold(0.0f32, louder);
        assert!(live > 0.9 && live <= 1.0, "live, held to 0 dB: {live}");
    }

    /// A track rendered on its own (Consolidate, Freeze) comes out without Track Delay - its
    /// own, or the wait another track's early delay makes: the audio goes back on a track that
    /// still delays it, so it was delayed twice (#661).
    #[test]
    fn a_render_leaves_track_delay_to_the_track() {
        let (mut s, ua, ub, _) = set();
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        let bi = s.tracks.iter().position(|t| t.uid == ub).unwrap();
        let mut c = Clip::midi("held", [0, 0, 0], 2.0);
        c.notes = vec![crate::model::Note { pitch: 60, start: 0.0, len: 2.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
        s.tracks[ai].arrangement = vec![ArrClip::new(0.0, 2.0, c)];
        let onset = |s: &Song| {
            let (data, _) = render_track(s, ai, 48_000).expect("a render");
            data.chunks(2).position(|f| f[0].abs() > 1e-4 || f[1].abs() > 1e-4).expect("sound")
        };
        let plain = onset(&s);
        s.tracks[ai].delay_ms = 40.0;
        assert_eq!(onset(&s), plain, "its own Track Delay is left to the track");
        s.tracks[ai].delay_ms = 0.0;
        s.tracks[bi].delay_ms = -30.0;
        assert_eq!(onset(&s), plain, "another track's early delay doesn't hold it back");
    }

    /// Stop mid-chord: an Arpeggiator before the synth, and one inside a rack's chain, forget the
    /// clip's keys - nothing keeps playing with the transport stopped (#641).
    #[test]
    fn stop_silences_an_arpeggiator_on_a_track_and_in_a_rack() {
        let (mut s, ua, _, uc) = set();
        let chord = |c: &mut Clip| {
            c.notes = [60u8, 64, 67]
                .iter()
                .map(|&pitch| crate::model::Note { pitch, start: 0.0, len: 4.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false })
                .collect();
        };
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        let arp = s.device("midi_arp").expect("arp");
        s.tracks[ai].devices.insert(0, arp);
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        let mut rack = s.device("rack").unwrap();
        let (arp, synth) = (s.device("midi_arp").unwrap(), s.device("subtractive_synth").unwrap());
        rack.chains = vec![crate::model::Chain { name: "Arp".into(), devices: vec![arp, synth], ..Default::default() }];
        s.tracks[ci].devices.push(rack);
        for i in [ai, ci] {
            let mut c = Clip::midi("chord", [0, 0, 0], 4.0);
            chord(&mut c);
            s.tracks[i].slots[0] = Some(c);
        }
        s.fix();
        for solo in [uc, ua] {
            let mut rt = Rt::new(&s, 48_000.0);
            rt.play();
            rt.launch(solo, 0);
            let mut peak = 0.0f32;
            for _ in 0..50 {
                rt.render(480);
                peak = rt.out.iter().fold(peak, louder);
            }
            assert!(peak > 0.01, "the arpeggio plays before Stop: {peak}");
            rt.stop();
            // the synth's release fades, then nothing new may start
            for _ in 0..100 {
                rt.render(480);
            }
            let mut after = 0.0f32;
            for _ in 0..200 {
                rt.render(480);
                after = rt.out.iter().fold(after, louder);
            }
            assert!(after < 1e-4, "the arpeggiator keeps playing after Stop ({}): {after}", if solo == ua { "track" } else { "rack" });
        }
    }

    /// Launching a scene leaves a deactivated clip alone, as launching it by itself does (#215).
    #[test]
    fn a_scene_launch_skips_deactivated_clips() {
        let (mut s, ua, _, _) = set();
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        let mut c = Clip::midi("off", [0, 0, 0], 4.0);
        c.active = false;
        s.tracks[ai].slots[0] = Some(c);
        let mut rt = Rt::new(&s, 48_000.0);
        rt.launch_scene(0);
        assert!(rt.tracks[&ua].queued.is_none() && rt.tracks[&ua].playing.is_none());
    }

    /// An Arpeggiator with Gate over 100 % and one key held: each note lasts to the next step -
    /// the late note-off of the step before doesn't cut it half a step in (#210).
    #[test]
    fn a_long_arpeggiator_gate_never_cuts_the_next_note() {
        let mut p = crate::fx::create("midi_arp").unwrap();
        p.set_param("gate", 150.0);
        let mut st = MidiFxState::default();
        let (sr, n) = (48_000.0f32, 512usize);
        let mut evs = vec![Ev { offset: 0, on: true, pitch: 60, vel: 100, id: 0 }];
        let mut log: Vec<(u64, bool)> = vec![];
        for b in 0..200u64 {
            let frame0 = b * n as u64;
            midi_fx_timed_apply("midi_arp", &*p, &mut st, 120.0, sr, frame0, n, &mut evs);
            log.extend(evs.iter().filter(|e| e.pitch == 60).map(|e| (frame0 + e.offset as u64, e.on)));
            evs.clear();
        }
        let ons: Vec<u64> = log.iter().filter(|e| e.1).map(|e| e.0).collect();
        assert!(ons.len() > 10, "it plays: {}", ons.len());
        // every note-off falls where a step starts (the note before ending as the next begins)
        for &(at, on) in &log {
            if !on {
                assert!(ons.contains(&at), "a note-off half a step in, at {at}: {log:?}");
            }
        }
    }

    /// MIDI To an external synth: a note-off goes to the port and channel its note went to,
    /// even after MIDI To changed (#214), and Stop lets every note sent out go and sends All
    /// Notes Off (#438).
    #[test]
    fn notes_sent_out_always_end() {
        let (mut s, _, _, uc) = set();
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        s.tracks[ci].output = "Synth A".into();
        s.tracks[ci].out_ch = 2;
        s.tracks[ci].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE);
        rt.midi_out = Some(tx);
        rt.out_ports = vec!["Synth A".into(), "Synth B".into()];
        rt.play();
        rt.live.push(LiveEv { track: uc, on: true, pitch: 60, vel: 100, id: 1 });
        rt.render(1_024);
        // MIDI To moved to Synth B while the key is down
        s.tracks[ci].output = "Synth B".into();
        rt.sync(&s);
        rt.live.push(LiveEv { track: uc, on: false, pitch: 60, vel: 0, id: 1 });
        rt.render(1_024);
        let sent: Vec<(usize, [u8; 3])> = rx.try_iter().collect();
        let off = sent.iter().find(|(_, m)| m[0] & 0xF0 == 0x80 || (m[0] & 0xF0 == 0x90 && m[2] == 0)).expect("a note-off");
        assert_eq!((off.0, off.1[0] & 0x0F, off.1[1]), (0, 2, 60), "to Synth A, channel 3, where the note went");
        // a note held at Stop ends, with Sustain Off and All Notes Off on its own port and
        // channel only: other ports and channels (a synth played by hand) keep theirs
        rt.live.push(LiveEv { track: uc, on: true, pitch: 64, vel: 100, id: 2 });
        rt.render(1_024);
        let _ = rx.try_iter().count();
        rt.stop();
        let sent: Vec<(usize, [u8; 3])> = rx.try_iter().collect();
        assert!(sent.iter().any(|(p, m)| *p == 1 && m[1] == 64 && (m[0] & 0xF0 == 0x80 || m[2] == 0)), "{sent:?}");
        assert!(sent.iter().any(|(p, m)| *p == 1 && *m == [0xB2, 123, 0]), "All Notes Off where the note was: {sent:?}");
        assert!(!sent.iter().any(|(p, _)| *p == usize::MAX), "not every port at Stop: {sent:?}");
        // turning the engine off or quitting: every port
        rt.release_midi_out(true);
        assert!(rx.try_iter().any(|(p, _)| p == usize::MAX), "All Notes Off on every port");
    }

    /// The engine rebuilt for an output at another rate: each hosted plug-in's new instance is
    /// given the patch its old one had - in a rack chain too - not the one from the last save
    /// (#205).
    #[test]
    fn a_new_output_rate_keeps_a_hosted_plugins_patch() {
        use crate::plugins::stand_in;
        stand_in::register();
        let mut s = crate::model::demo_song();
        let mut d = s.device("stereo_utility").unwrap();
        d.kind = stand_in::ID.into();
        let top = d.uid;
        s.tracks[0].devices.push(d);
        let mut inner = s.device("stereo_utility").unwrap();
        inner.kind = stand_in::ID.into();
        let deep = inner.uid;
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "A".into(), devices: vec![inner], ..Default::default() }];
        s.tracks[0].devices.push(rack);
        s.fix();
        let mut rt = Rt::new(&s, 44_100.0);
        let before = [rt.hosted_state(top).expect("the stand-in runs"), rt.hosted_state(deep).expect("the stand-in in the rack runs")];
        rt.rebuild_at(48_000.0);
        assert_eq!(rt.sr, 48_000.0);
        assert_eq!([rt.hosted_state(top), rt.hosted_state(deep)], before.map(Some), "the new instances have the old patches");
    }

    /// The engine rebuilt for an output at another rate: the notes sent out end first (#460),
    /// MIDI out, its port names, Chase and MIDI clock out stay (#205, #470), and the Groove Pool
    /// isn't applied a second time (#346).
    #[test]
    fn a_new_output_rate_keeps_midi_out_and_the_groove() {
        let (mut s, ua, _, uc) = set();
        let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        s.tracks[ci].output = "Synth A".into();
        s.tracks[ci].monitor = 0;
        let mut c = Clip::midi("swung", [0, 0, 0], 4.0);
        c.notes = (0..16).map(|k| crate::model::Note { pitch: 60, start: k as f64 * 0.25, len: 0.2, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }).collect();
        c.groove = Some(0);
        s.tracks[ai].slots[0] = Some(c);
        // (with Random, which moves notes again if the groove is applied twice)
        let mut pg = crate::model::PoolGroove::new(crate::model::swing_groove("Swing", 0.25, 66.0));
        pg.random = 1.0;
        s.groove_pool.push(pg);
        let mut rt = Rt::new(&s, 44_100.0);
        let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE);
        rt.midi_out = Some(tx);
        rt.out_ports = vec!["Synth A".into()];
        rt.clock_ports = vec![0];
        rt.chase = false;
        let swung = |rt: &Rt| rt.song.tracks[ai].slots[0].as_ref().unwrap().notes[1].start;
        let before = swung(&rt);
        rt.play();
        rt.live.push(LiveEv { track: uc, on: true, pitch: 60, vel: 100, id: 1 });
        rt.render(1_024);
        let _ = rx.try_iter().count();
        rt.rebuild_at(48_000.0);
        let sent: Vec<(usize, [u8; 3])> = rx.try_iter().collect();
        assert!(sent.iter().any(|(p, m)| *p == 0 && m[1] == 60 && (m[0] & 0xF0 == 0x80 || m[2] == 0)), "the held note ends: {sent:?}");
        assert_eq!(rt.sr, 48_000.0);
        assert!(rt.midi_out.is_some() && rt.out_ports == ["Synth A"] && rt.clock_ports == [0] && !rt.chase, "MIDI out, clock and chase stay");
        assert!((swung(&rt) - before).abs() < 1e-12, "grooved once: {before} -> {}", swung(&rt));
    }

    /// A track on a MIDI port playing a long note from a session clip: Back to Arrangement (all
    /// tracks or this one) and deleting the playing clip, while playing, each send the note's
    /// note-off to the port - the instruments were told, the external synth held it (#844).
    #[test]
    fn a_stopped_session_clip_lets_go_of_the_external_synths_notes() {
        for way in ["back to arrangement", "back to arrangement (one track)", "clip deleted"] {
            let (mut s, _, _, uc) = set();
            let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
            s.tracks[ci].output = "Synth A".into();
            let mut c = Clip::midi("long", [0, 0, 0], 16.0);
            c.notes = vec![crate::model::Note { pitch: 64, start: 0.0, len: 16.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
            s.tracks[ci].slots[0] = Some(c);
            let mut rt = Rt::new(&s, 48_000.0);
            let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE);
            rt.midi_out = Some(tx);
            rt.out_ports = vec!["Synth A".into()];
            rt.play();
            rt.launch(uc, 0);
            for _ in 0..8 {
                rt.render(1_024);
            }
            let sent: Vec<(usize, [u8; 3])> = rx.try_iter().collect();
            assert!(sent.iter().any(|(p, m)| *p == 0 && m[0] & 0xF0 == 0x90 && m[1] == 64 && m[2] > 0), "{way}: the note went out: {sent:?}");
            match way {
                "back to arrangement" => rt.back_to_arrangement(),
                "back to arrangement (one track)" => rt.back_to_arrangement_track(uc),
                _ => {
                    s.tracks[ci].slots[0] = None;
                    rt.sync(&s);
                }
            }
            for _ in 0..4 {
                rt.render(1_024);
            }
            let sent: Vec<(usize, [u8; 3])> = rx.try_iter().collect();
            assert!(sent.iter().any(|(p, m)| *p == 0 && m[1] == 64 && (m[0] & 0xF0 == 0x80 || m[0] & 0xF0 == 0x90 && m[2] == 0)), "{way}: its note-off went out: {sent:?}");
        }
    }

    /// A 44.1 kHz input with a 48 kHz output is converted: a second of input gives a second of
    /// output, at the same pitch (#204).
    #[test]
    fn an_input_at_another_rate_is_converted() {
        let mut r = Resample { step: 44_100.0 / 48_000.0, pos: 0.0, prev: [0.0; 2] };
        let mut out = vec![];
        for i in 0..44_100 {
            let v = (i as f32 * 440.0 / 44_100.0 * std::f32::consts::TAU).sin();
            r.feed([v, v], |x| out.push(x[0]));
        }
        assert!((out.len() as i64 - 48_000).abs() <= 1, "{} frames", out.len());
        // 440 Hz at 48 kHz: 440 upward zero crossings in the second
        let ups = out.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!((ups as i64 - 440).abs() <= 1, "{ups}");
        // the same rate passes through untouched
        let mut same = Resample { step: 1.0, pos: 0.0, prev: [0.0; 2] };
        let mut n = 0;
        same.feed([0.5, 0.5], |x| {
            assert_eq!(x, [0.5, 0.5]);
            n += 1;
        });
        assert_eq!(n, 1);
    }

    /// A quick key tap queued behind more live events than a block has samples doesn't hang:
    /// its note-off comes after its note-on, in a later block if need be (#646).
    #[test]
    fn a_tap_behind_a_flood_of_live_events_ends() {
        let (mut s, _, _, uc) = set();
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        let mut synth = s.device("subtractive_synth").unwrap();
        synth.set("release", 20.0);
        s.tracks[ci].devices.push(synth);
        s.tracks[ci].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        let ev = |on: bool, pitch: u8| LiveEv { track: uc, on, pitch, vel: 100, id: 0 };
        // 35 quick notes first (70 events), then the tap
        for k in 0..35u8 {
            rt.live.push(ev(true, 30 + k));
            rt.live.push(ev(false, 30 + k));
        }
        rt.live.push(ev(true, 90));
        rt.live.push(ev(false, 90));
        for _ in 0..4 {
            rt.render(64);
        }
        assert!(rt.live.is_empty(), "every event played in the blocks after");
        assert!(rt.tracks[&uc].live_held.is_empty(), "no key left down: {:?}", rt.tracks[&uc].live_held);
        rt.render(48_000);
        rt.tracks.get_mut(&uc).unwrap().peak = [0.0; 2];
        rt.render(4_800);
        assert!(rt.tracks[&uc].peak[0] < 1e-4, "nothing still sounding: {}", rt.tracks[&uc].peak[0]);
    }

    /// MIDI effects changed or switched off while a key is held leave no note hanging: a Pitch
    /// effect moved mid-note (#206), an Arpeggiator switched off (#22); and MIDI Echo with no
    /// audible echoes doesn't cut the same key played again (#211).
    #[test]
    fn midi_effects_changed_mid_note_leave_nothing_hanging() {
        let build = |fx: &str, params: &[(&str, f32)]| -> (Song, Rt, u64, usize) {
            let (mut s, _, _, uc) = set();
            let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
            let mut d = s.device(fx).unwrap();
            for (k, v) in params {
                d.set(k, *v);
            }
            s.tracks[ci].devices.push(d);
            let mut synth = s.device("subtractive_synth").unwrap();
            synth.set("release", 20.0);
            s.tracks[ci].devices.push(synth);
            s.tracks[ci].monitor = 0;
            let mut rt = Rt::new(&s, 48_000.0);
            rt.play();
            (s, rt, uc, ci)
        };
        let ev = |track: u64, on: bool, id: u32| LiveEv { track, on, pitch: 60, vel: 100, id };
        let quiet = |rt: &mut Rt, u: u64| {
            rt.render(48_000);
            rt.tracks.get_mut(&u).unwrap().peak = [0.0; 2];
            rt.render(4_800);
            rt.tracks[&u].peak[0]
        };
        // Pitch +5 while the key goes down, +7 by the time it comes up
        let (mut s, mut rt, u, ci) = build("midi_pitch", &[("semi", 5.0)]);
        rt.live.push(ev(u, true, 1));
        rt.render(4_800);
        s.tracks[ci].devices[0].set("semi", 7.0);
        rt.sync(&s);
        rt.live.push(ev(u, false, 1));
        assert!(quiet(&mut rt, u) < 1e-4, "the note sounding at +5 ended");
        // an Arpeggiator switched off with a key held, the key let go while it is off
        let (mut s, mut rt, u, ci) = build("midi_arp", &[]);
        rt.live.push(ev(u, true, 2));
        rt.render(9_600);
        s.tracks[ci].devices[0].on = false;
        rt.sync(&s);
        rt.render(480);
        rt.live.push(ev(u, false, 2));
        assert!(quiet(&mut rt, u) < 1e-4, "the arpeggiated note ended");
        // switched on again: it plays nothing - no key is held - not the key it missed letting go
        s.tracks[ci].devices[0].on = true;
        rt.sync(&s);
        assert!(quiet(&mut rt, u) < 1e-4, "the arpeggiator plays a key no longer held");
        // a MIDI Effect Rack whose chain (Pitch +12) is muted while the key is held (#213)
        let (mut s, _, _, uc) = set();
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        let mut up = s.device("midi_pitch").unwrap();
        up.set("semi", 12.0);
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "Up".into(), devices: vec![up], ..Default::default() }];
        s.tracks[ci].devices.push(rack);
        let mut synth = s.device("subtractive_synth").unwrap();
        synth.set("release", 20.0);
        s.tracks[ci].devices.push(synth);
        s.tracks[ci].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        rt.live.push(ev(uc, true, 5));
        rt.render(4_800);
        s.tracks[ci].devices[0].chains[0].mute = true;
        rt.sync(&s);
        rt.live.push(ev(uc, false, 5));
        assert!(quiet(&mut rt, uc) < 1e-4, "the note the muted chain moved up ended");
        // MIDI Echo with no feedback: a key let go and played again keeps sounding
        let (_s, mut rt, u, _) = build("midi_echo", &[("feedback", 0.0), ("repeats", 8.0)]);
        rt.live.push(ev(u, true, 3));
        rt.render(4_800);
        rt.live.push(ev(u, false, 3));
        rt.render(2_400);
        rt.live.push(ev(u, true, 4));
        rt.render(48_000);
        rt.tracks.get_mut(&u).unwrap().peak = [0.0; 2];
        rt.render(4_800);
        assert!(rt.tracks[&u].peak[0] > 1e-3, "the second note still sounds");
    }

    /// A Chord in a rack chain muted while a key is held: all the chord's tones end when the
    /// key is let go, not only the key's own (#577).
    #[test]
    fn a_muted_chain_lets_go_of_a_chords_tones() {
        let (mut s, _, _, uc) = set();
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        let chord = s.device("midi_chord").unwrap();
        let mut synth = s.device("subtractive_synth").unwrap();
        synth.set("release", 20.0);
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "Chords".into(), devices: vec![chord, synth], ..Default::default() }];
        s.tracks[ci].devices.push(rack);
        s.tracks[ci].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        rt.live.push(LiveEv { track: uc, on: true, pitch: 60, vel: 100, id: 1 });
        rt.render(4_800);
        let held = rt.tracks[&uc].devs[0].chains[0].devs[1].sounding.len();
        assert!(held > 1, "the chord's tones sound: {held}");
        s.tracks[ci].devices[0].chains[0].mute = true;
        rt.sync(&s);
        rt.render(480);
        rt.live.push(LiveEv { track: uc, on: false, pitch: 60, vel: 0, id: 1 });
        rt.render(480);
        assert_eq!(rt.tracks[&uc].devs[0].chains[0].devs[1].sounding.len(), 0, "every tone let go");
    }

    /// A rack chain muted with a note held on the pedal: the key let go while muted, then the
    /// pedal lifted in a later block with no note-off - the note is over when the chain is
    /// unmuted, the pedal-up reached the chain's instrument (#578).
    #[test]
    fn a_muted_chain_hears_the_pedal_lifted() {
        let (mut s, _, _, uc) = set();
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        let mut synth = s.device("fm_synth").unwrap();
        synth.set("release", 50.0);
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "Keys".into(), devices: vec![synth], ..Default::default() }];
        s.tracks[ci].devices.push(rack);
        s.tracks[ci].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        let pedal = |rt: &mut Rt, down: bool| {
            let at = rt.live.len();
            rt.live_midi.push((uc, [0xB0, 64, if down { 127 } else { 0 }], false, at));
        };
        pedal(&mut rt, true);
        rt.live.push(LiveEv { track: uc, on: true, pitch: 60, vel: 100, id: 1 });
        rt.render(4_800);
        s.tracks[ci].devices[0].chains[0].mute = true;
        rt.sync(&s);
        rt.render(480);
        rt.live.push(LiveEv { track: uc, on: false, pitch: 60, vel: 0, id: 1 });
        rt.render(4_800);
        // a later block: the pedal comes up, and no note-off with it
        pedal(&mut rt, false);
        rt.render(4_800);
        s.tracks[ci].devices[0].chains[0].mute = false;
        rt.sync(&s);
        rt.render(48_000);
        rt.tracks.get_mut(&uc).unwrap().peak = [0.0; 2];
        rt.render(4_800);
        let left = rt.tracks[&uc].peak[0];
        assert!(left < 1e-4, "the note the pedal held still sounds after unmuting ({left})");
    }

    /// A Multi Sampler in a rack chain muted while a half-pedal streams controllers below the
    /// sustain point: the key let go later still ends the note - the instrument's queue doesn't
    /// fill up and drop it (#587).
    #[test]
    fn a_muted_chains_sampler_keeps_its_note_offs_under_a_streaming_pedal() {
        let (mut s, _, _, uc) = set();
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        let mut ms = s.device("multi_sampler").unwrap();
        ms.set("release", 5.0);
        let data = Arc::new(crate::model::AudioData::new(48_000.0, vec![vec![0.5f32; 48_000 * 20]]));
        ms.zones = vec![crate::model::Zone::whole(crate::model::AudioRef { path: "long.wav".into(), data: Some(data) }, 60)];
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "Keys".into(), devices: vec![ms], ..Default::default() }];
        s.tracks[ci].devices.push(rack);
        s.tracks[ci].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        rt.live.push(LiveEv { track: uc, on: true, pitch: 60, vel: 100, id: 1 });
        rt.render(4_800);
        s.tracks[ci].devices[0].chains[0].mute = true;
        rt.sync(&s);
        // a half-pedal resting below the sustain point, sending all the time
        for k in 0..400 {
            rt.live_midi.push((uc, [0xB0, 64, 10 + (k % 20) as u8], false, 0));
            rt.render(480);
        }
        rt.live.push(LiveEv { track: uc, on: false, pitch: 60, vel: 0, id: 1 });
        rt.render(480);
        s.tracks[ci].devices[0].chains[0].mute = false;
        rt.sync(&s);
        rt.render(48_000);
        rt.tracks.get_mut(&uc).unwrap().peak = [0.0; 2];
        rt.render(4_800);
        let left = rt.tracks[&uc].peak[0];
        assert!(left < 1e-4, "the note let go while muted still sounds after unmuting ({left})");
    }

    /// A track's meter gets both levels: the RMS level of what it played, above silence and
    /// below its peak (a held note: about 0.7 of the peak for a sine-like tone, never above).
    #[test]
    fn a_tracks_meter_reads_peak_and_rms() {
        let (mut s, _, _, uc) = set();
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        let synth = s.device("subtractive_synth").unwrap();
        s.tracks[ci].devices.push(synth);
        s.tracks[ci].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        rt.live.push(LiveEv { track: uc, on: true, pitch: 60, vel: 120, id: 1 });
        rt.render(4_800);
        let cell = rt.tracks[&uc].cell.clone();
        let _ = (cell.take_peak(), cell.take_rms());
        rt.render(4_800);
        rt.publish();
        let (peak, rms) = (cell.take_peak(), cell.take_rms());
        assert!(peak[0] > 1e-3, "the note sounds: {peak:?}");
        assert!(rms[0] > peak[0] * 0.05 && rms[0] <= peak[0] + 1e-6, "RMS between silence and the peak: peak {peak:?} rms {rms:?}");
    }

    /// An effect in a rack chain keyed by another track waits for its key as long as the same
    /// effect would on the track itself, after a device with latency (#579).
    #[test]
    fn a_chain_effects_key_waits_like_a_tracks_own() {
        let lag_of = |in_rack: bool| {
            let (mut s, ua, ub, _) = set();
            let bi = s.tracks.iter().position(|t| t.uid == ub).unwrap();
            let lim = s.device("color_limiter").unwrap();
            let mut comp = s.device("compressor").unwrap();
            comp.sidechain = Some(ua);
            s.tracks[bi].devices = vec![lim];
            if in_rack {
                let mut rack = s.device("rack").unwrap();
                rack.chains = vec![crate::model::Chain { name: "Duck".into(), devices: vec![comp], ..Default::default() }];
                s.tracks[bi].devices.push(rack);
            } else {
                s.tracks[bi].devices.push(comp);
            }
            let mut rt = Rt::new(&s, 48_000.0);
            rt.playing = true;
            rt.render(480);
            let d = &rt.tracks[&ub].devs[1];
            if in_rack { d.chains[0].devs[0].sc_lag } else { d.sc_lag }
        };
        let (own, chain) = (lag_of(false), lag_of(true));
        assert!(own > 0, "the limiter's lookahead is waited for: {own}");
        assert_eq!(chain, own);
    }

    /// A keyed compressor on Main waits for its key as long as Main's sum is held up (a
    /// look-ahead limiter on a track): it kept no lag and ducked early (#762).
    #[test]
    fn a_keyed_effect_on_main_waits_for_its_key() {
        let (mut s, ua, ub, _) = set();
        let bi = s.tracks.iter().position(|t| t.uid == ub).unwrap();
        let lim = s.device("color_limiter").unwrap();
        s.tracks[bi].devices = vec![lim];
        let mut comp = s.device("compressor").unwrap();
        comp.sidechain = Some(ua);
        s.master.devices = vec![comp];
        let mut rt = Rt::new(&s, 48_000.0);
        rt.playing = true;
        rt.render(480);
        let lag = rt.tracks[&s.master.uid].devs[0].sc_lag;
        assert!(lag > 0, "Main's keyed compressor waits for the limiter's hold-up: {lag}");
    }

    /// Inside a rack chain an External Audio Effect's round trip doesn't delay a keyed effect's
    /// key (the chain doesn't count it either), and a keyed effect in a kit's return chain gets
    /// its lag (#763).
    #[test]
    fn keyed_effects_in_chains_and_kit_returns_get_their_lag() {
        let lag_of = |with_ext: bool| {
            let (mut s, ua, ub, _) = set();
            let bi = s.tracks.iter().position(|t| t.uid == ub).unwrap();
            let lim = s.device("color_limiter").unwrap();
            let mut comp = s.device("compressor").unwrap();
            comp.sidechain = Some(ua);
            let mut devices = vec![comp];
            if with_ext {
                // (its own latency setting stands in for the sound card's round trip, which a
                // test has none of: both are counted the same way)
                let mut ext = s.device("ext_fx").unwrap();
                ext.set("latency", 10.0);
                assert_eq!(ext.get("latency"), Some(10.0), "the External Audio Effect's latency");
                devices.insert(0, ext);
            }
            let mut rack = s.device("rack").unwrap();
            rack.chains = vec![crate::model::Chain { name: "Duck".into(), devices, ..Default::default() }];
            s.tracks[bi].devices = vec![lim, rack];
            let mut rt = Rt::new(&s, 48_000.0);
            rt.playing = true;
            rt.render(480);
            let d = &rt.tracks[&ub].devs[1];
            d.chains[0].devs[if with_ext { 1 } else { 0 }].sc_lag
        };
        assert_eq!(lag_of(true), lag_of(false), "the round trip isn't added inside the chain");
        // a keyed compressor in a kit's return, after a limiter on the track
        let (mut s, ua, ub, _) = set();
        let bi = s.tracks.iter().position(|t| t.uid == ub).unwrap();
        let lim = s.device("color_limiter").unwrap();
        let mut comp = s.device("compressor").unwrap();
        comp.sidechain = Some(ua);
        let mut kit = s.device("drum_kit").unwrap();
        kit.kit_returns = vec![crate::model::Chain { name: "A".into(), devices: vec![comp], ..Default::default() }];
        s.tracks[bi].devices = vec![lim, kit];
        let mut rt = Rt::new(&s, 48_000.0);
        rt.playing = true;
        rt.render(480);
        let lag = rt.tracks[&ub].devs[1].returns[0].devs[0].sc_lag;
        assert!(lag > 0, "the kit return's keyed compressor waits for the limiter: {lag}");
    }

    /// A keyed compressor in a drum kit's return, and one in a pad's own chain, duck under their
    /// key track: they get its sound (#823: kit effects ran with no key, and a return's key
    /// track wasn't kept or put first).
    #[test]
    fn keyed_compressors_in_a_kits_return_and_pad_chain_duck() {
        for in_return in [true, false] {
            let (mut s, ua, ub, _) = set();
            let bi = s.tracks.iter().position(|t| t.uid == ub).unwrap();
            let mut comp = s.device("compressor").unwrap();
            comp.set("threshold", -40.0);
            comp.set("attack", 0.0);
            comp.sidechain = Some(ua);
            let mut kit = s.device("drum_kit").unwrap();
            let pad = crate::fx::KIT_FIRST_SHOWN as usize;
            while kit.pad_mix.len() <= pad {
                kit.pad_mix.push(Default::default());
            }
            if in_return {
                kit.kit_returns = vec![crate::model::Chain { name: "A".into(), devices: vec![comp], ..Default::default() }];
                kit.pad_mix[pad].sends = [1.0, 0.0];
            } else {
                kit.chains = vec![crate::model::Chain { name: "Pad".into(), key_lo: pad as u8, key_hi: pad as u8, devices: vec![comp], ..Default::default() }];
            }
            s.tracks[bi].devices = vec![kit];
            s.fix();
            let mut rt = Rt::new(&s, 48_000.0);
            rt.playing = true;
            rt.render(480);
            assert!(rt.sc_bus.contains_key(&ua), "the key track's sound is kept (in a return: {in_return})");
            rt.live.push(LiveEv { track: ua, on: true, pitch: 60, vel: 110, id: 0 });
            let mut ducked = false;
            for _ in 0..200 {
                rt.render(64);
                let d = &rt.tracks[&ub].devs[0];
                let c = if in_return { &d.returns[0].devs[0] } else { &d.chains[0].devs[0] };
                if c.plugin.gain_reduction_db().abs() > 0.5 {
                    ducked = true;
                    break;
                }
            }
            assert!(ducked, "the compressor ducked under its key (in a return: {in_return})");
        }
    }

    /// The key itself, not only the lag worked out for it: a compressor in a rack chain after a
    /// look-ahead limiter starts ducking on the same sample as the same compressor on the track
    /// (#579).
    #[test]
    fn a_chain_compressor_ducks_on_time() {
        let onset = |in_rack: bool| {
            let (mut s, ua, ub, _) = set();
            let bi = s.tracks.iter().position(|t| t.uid == ub).unwrap();
            let lim = s.device("color_limiter").unwrap();
            let mut comp = s.device("compressor").unwrap();
            comp.set("threshold", -40.0);
            comp.set("attack", 0.0);
            comp.sidechain = Some(ua);
            s.tracks[bi].devices = vec![lim];
            if in_rack {
                let mut rack = s.device("rack").unwrap();
                rack.chains = vec![crate::model::Chain { name: "Duck".into(), devices: vec![comp], ..Default::default() }];
                s.tracks[bi].devices.push(rack);
            } else {
                s.tracks[bi].devices.push(comp);
            }
            let mut rt = Rt::new(&s, 48_000.0);
            rt.playing = true;
            rt.render(480);
            let lag = if in_rack { rt.tracks[&ub].devs[1].chains[0].devs[0].sc_lag } else { rt.tracks[&ub].devs[1].sc_lag };
            rt.live.push(LiveEv { track: ua, on: true, pitch: 60, vel: 110, id: 0 });
            for block in 0..600 {
                rt.render(8);
                let d = &rt.tracks[&ub].devs[1];
                let p = if in_rack { &d.chains[0].devs[0].plugin } else { &d.plugin };
                if p.gain_reduction_db().abs() > 0.5 {
                    return (block, lag);
                }
            }
            panic!("the compressor never ducked (in a rack: {in_rack})");
        };
        let ((own, lag), (chain, _)) = (onset(false), onset(true));
        assert!(lag >= 16, "the limiter's lookahead holds the key back by more than one block: {lag}");
        assert_eq!(chain, own, "the chain's compressor ducks when the track's own would");
    }

    /// An instrument rack: a note held in a chain that is then muted, let go while muted, is
    /// over when the chain is unmuted - it didn't hang on (#569).
    #[test]
    fn a_muted_rack_chain_lets_go_of_its_notes() {
        let (mut s, _, _, uc) = set();
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        let mut synth = s.device("subtractive_synth").unwrap();
        synth.set("release", 20.0);
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "Pad".into(), devices: vec![synth], ..Default::default() }];
        s.tracks[ci].devices.push(rack);
        s.tracks[ci].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        rt.live.push(LiveEv { track: uc, on: true, pitch: 60, vel: 100, id: 1 });
        rt.render(4_800);
        s.tracks[ci].devices[0].chains[0].mute = true;
        rt.sync(&s);
        rt.render(480);
        rt.live.push(LiveEv { track: uc, on: false, pitch: 60, vel: 0, id: 1 });
        rt.render(4_800);
        s.tracks[ci].devices[0].chains[0].mute = false;
        rt.sync(&s);
        rt.render(24_000);
        rt.tracks.get_mut(&uc).unwrap().peak = [0.0; 2];
        rt.render(4_800);
        assert!(rt.tracks[&uc].peak[0] < 1e-4, "the note let go while muted is over: {}", rt.tracks[&uc].peak[0]);
    }

    /// A whole MIDI Effect Rack switched off lets go of the notes a Latch inside it holds.
    #[test]
    fn a_rack_switched_off_lets_go_of_its_latched_notes() {
        let (mut s, _, _, uc) = set();
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        let latch = s.device("midi_latch").unwrap();
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "Hold".into(), devices: vec![latch], ..Default::default() }];
        s.tracks[ci].devices.push(rack);
        let mut synth = s.device("subtractive_synth").unwrap();
        synth.set("release", 20.0);
        s.tracks[ci].devices.push(synth);
        s.tracks[ci].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        rt.live.push(LiveEv { track: uc, on: true, pitch: 60, vel: 100, id: 1 });
        rt.render(4_800);
        rt.live.push(LiveEv { track: uc, on: false, pitch: 60, vel: 0, id: 1 });
        rt.render(4_800);
        rt.tracks.get_mut(&uc).unwrap().peak = [0.0; 2];
        rt.render(4_800);
        assert!(rt.tracks[&uc].peak[0] > 1e-3, "the latch holds the note");
        s.tracks[ci].devices[0].on = false;
        rt.sync(&s);
        rt.render(48_000);
        rt.tracks.get_mut(&uc).unwrap().peak = [0.0; 2];
        rt.render(4_800);
        assert!(rt.tracks[&uc].peak[0] < 1e-4, "the rack off: the latched note ended");
    }

    /// A timed effect's note-offs go before the block's later events, so a note-on of the same
    /// pitch later in the block isn't cut at once.
    #[test]
    fn let_go_note_offs_come_first() {
        let mut st = MidiFxState { sounding: Some((60, 0)), ..Default::default() };
        let mut evs = vec![Ev { offset: 200, on: true, pitch: 60, vel: 100, id: 7 }];
        let_go_timed(&mut st, &mut evs);
        assert_eq!(evs.len(), 2);
        assert!(!evs[0].on && evs[0].offset == 0, "the note-off first");
        assert!(evs[1].on && evs[1].offset == 200);
    }

    /// MIDI Echo's memory of its echoes is made with the device, not grown on the audio thread.
    #[test]
    fn midi_echo_remembers_without_allocating() {
        let (mut s, _, _, uc) = set();
        let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        let echo = s.device("midi_echo").unwrap();
        s.tracks[ci].devices.push(echo);
        let rt = Rt::new(&s, 48_000.0);
        let d = rt.tracks[&uc].devs.iter().find(|d| d.kind == "midi_echo").unwrap();
        assert!(d.mfx.echo_copies.capacity() >= 256);
    }

    /// The arrangement loop plays the note on its first beat on every pass (#17): the block
    /// that crosses the loop end stops there, and the next plays from the loop start itself.
    /// Tried at tempos that don't divide evenly into blocks.
    #[test]
    fn the_arrangement_loop_plays_its_first_beat_every_time() {
        for tempo in [120.0, 97.3, 173.0] {
            let (mut s, ua, _, _) = set();
            s.tempo = tempo;
            let ai = s.tracks.iter().position(|t| t.uid == ua).unwrap();
            let mut c = Clip::midi("loop", [0, 0, 0], 4.0);
            c.notes = vec![crate::model::Note { pitch: 60, start: 0.0, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }];
            s.tracks[ai].arrangement.push(crate::model::ArrClip { start: 0.0, len: 4.0, clip: c, offset: 0.0, fade_in: 0.0, fade_out: 0.0, fade_in_from: 0.0, fade_out_to: 0.0, chase: false, chase_from: 0.0 });
            s.loop_on = true;
            s.loop_start = 0.0;
            s.loop_len = 4.0;
            let mut rt = Rt::new(&s, 44_100.0);
            rt.play();
            // four passes and a bit
            let frames = (4.0 * 4.0 * 60.0 / tempo * 44_100.0) as usize + 1_000;
            let mut done = 0;
            while done < frames {
                rt.render(441);
                done += 441;
            }
            assert_eq!(rt.notes_sent, 5, "tempo {tempo}: one note per pass");
        }
    }

    /// A keyboard's sustain pedal keeps its place among the live notes of a block: a key let go
    /// just before the pedal goes down ends (it isn't held), one let go just after is held; and
    /// Stop lets the pedal go, so notes played after it end when their keys come up.
    #[test]
    fn the_pedal_keeps_its_place_among_live_notes() {
        let ev = |track: u64, on: bool| LiveEv { track, on, pitch: 60, vel: if on { 100 } else { 0 }, id: 0 };
        let sounding_after = |inst: &str, play: &dyn Fn(&mut Rt, u64)| -> f32 {
            let (mut s, _, _, uc) = set();
            let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
            let mut d = s.device(inst).expect("instrument");
            d.set("release", 50.0);
            s.tracks[ci].devices.push(d);
            let mut rt = Rt::new(&s, 48_000.0);
            rt.live.push(ev(uc, true));
            rt.render(4_800);
            play(&mut rt, uc);
            rt.render(48_000);
            rt.tracks.get_mut(&uc).unwrap().peak = [0.0; 2];
            rt.render(4_800);
            rt.tracks[&uc].peak[0]
        };
        // (each message with its place: the number of live notes queued before it)
        let pedal = |rt: &mut Rt, u: u64, down: bool| {
            let at = rt.live.len();
            rt.live_midi.push((u, [0xB0, 64, if down { 127 } else { 0 }], false, at));
        };
        for inst in ["fm_synth", "duo_synth"] {
            let off_then_pedal = sounding_after(inst, &|rt, u| {
                rt.live.push(ev(u, false));
                pedal(rt, u, true);
            });
            let pedal_then_off = sounding_after(inst, &|rt, u| {
                pedal(rt, u, true);
                rt.live.push(ev(u, false));
            });
            assert!(off_then_pedal < 1e-4, "{inst}: let go before the pedal, still sounds ({off_then_pedal})");
            assert!(pedal_then_off > 1e-3, "{inst}: let go after the pedal, held ({pedal_then_off})");
            // Stop with the pedal down: a note after it ends when its key comes up
            let after_stop = sounding_after(inst, &|rt, u| {
                pedal(rt, u, true);
                rt.render(480);
                rt.stop();
                rt.render(480);
                rt.live.push(ev(u, true));
                rt.render(4_800);
                rt.live.push(ev(u, false));
            });
            assert!(after_stop < 1e-4, "{inst}: the pedal outlived Stop ({after_stop})");
        }
    }

    /// A play-test of the note sources that make note-offs, rendered through the engine: MIDI
    /// Latch in Toggle mode, MIDI Echo, a +12 transpose with two fingers on one pitch - into the
    /// Duo Synth (notes told apart by id) and the Subtractive Synth (by pitch). After the last
    /// key is up (and Latch let go) every track falls silent: no note hangs. Two same-pitch
    /// fingers: one let go, the note still sounds; both, silence.
    #[test]
    fn play_test_no_note_hangs() {
        // (the peak still sounding: it returned a second value, always 0, as if measured - #191)
        let quiet_after = |inst: &str, fx: &[(&str, &[(&str, f32)])], play: &dyn Fn(&mut Rt, u64)| -> f32 {
            let (mut s, _, _, uc) = set();
            let ci = s.tracks.iter().position(|t| t.uid == uc).unwrap();
            for (kind, params) in fx {
                let mut d = s.device(kind).expect("midi fx");
                for (k, v) in *params {
                    d.set(k, *v);
                }
                s.tracks[ci].devices.push(d);
            }
            // ("rack:<kind>": the instrument inside an Instrument Rack's chain)
            let kind = inst.strip_prefix("rack:").unwrap_or(inst);
            let mut d = s.device(kind).expect("instrument");
            if kind == "duo_synth" {
                d.set("release", 50.0);
            }
            if inst.starts_with("rack:") {
                let mut rack = s.device("rack").expect("rack");
                rack.chains = vec![crate::model::Chain { name: "Synth".into(), devices: vec![d], ..Default::default() }];
                s.tracks[ci].devices.push(rack);
            } else {
                s.tracks[ci].devices.push(d);
            }
            let mut rt = Rt::new(&s, 48_000.0);
            play(&mut rt, uc);
            // what still sounds a few seconds on
            for _ in 0..6 {
                rt.render(24_000);
            }
            let peak = |rt: &mut Rt| {
                rt.tracks.get_mut(&uc).unwrap().peak = [0.0; 2];
                rt.render(4_800);
                rt.tracks[&uc].peak[0]
            };
            peak(&mut rt)
        };
        let ev = |track: u64, on: bool, pitch: u8, id: u32| LiveEv { track, on, pitch, vel: if on { 100 } else { 0 }, id };
        for inst in ["duo_synth", "subtractive_synth", "rack:duo_synth", "rack:subtractive_synth"] {
            // Latch, Toggle: a press latches, the next press of the key lets it go
            // (each case checks the note sounded first: a quiet end proves nothing about a
            // device that drops every note - #554)
            let shown = inst;
            let left = quiet_after(inst, &[("midi_latch", &[("mode", 1.0)])], &|rt, u| {
                rt.live.push(ev(u, true, 60, 1));
                rt.render(4_800);
                rt.live.push(ev(u, false, 60, 1));
                rt.tracks.get_mut(&u).unwrap().peak = [0.0; 2];
                rt.render(4_800);
                assert!(rt.tracks[&u].peak[0] > 1e-3, "{shown}: the latched note sounds after the key is let go");
                rt.live.push(ev(u, true, 60, 2));
                rt.render(4_800);
                rt.live.push(ev(u, false, 60, 2));
                rt.render(4_800);
            });
            assert!(left < 1e-4, "{inst}: Latch Toggle left a note sounding ({left})");
            // Echo: the copies end on their own; the original's note-off doesn't cut them
            let left = quiet_after(inst, &[("midi_echo", &[])], &|rt, u| {
                rt.live.push(ev(u, true, 60, 1));
                rt.tracks.get_mut(&u).unwrap().peak = [0.0; 2];
                rt.render(2_400);
                assert!(rt.tracks[&u].peak[0] > 1e-3, "{shown}: the note sounds through Echo");
                rt.live.push(ev(u, false, 60, 1));
            });
            assert!(left < 1e-4, "{inst}: an echo hangs ({left})");
            // a +12 transpose, two fingers on one pitch: one up, still sounding; both, silence
            let left = quiet_after(inst, &[("midi_pitch", &[("semi", 12.0)])], &|rt, u| {
                rt.live.push(ev(u, true, 60, 1));
                rt.live.push(ev(u, true, 60, 2));
                rt.render(4_800);
                rt.live.push(ev(u, false, 60, 1));
                for _ in 0..4 {
                    rt.render(12_000);
                }
                rt.tracks.get_mut(&u).unwrap().peak = [0.0; 2];
                rt.render(4_800);
                assert!(rt.tracks[&u].peak[0] > 1e-3, "one finger up: the other still sounds");
                rt.live.push(ev(u, false, 60, 2));
            });
            assert!(left < 1e-4, "{inst}: two fingers on one pitch left a note ({left})");
        }
    }

    #[test]
    fn without_routing_the_bus_stays_silent() {
        let (s, ua, ub, _) = set();
        let rt = play(&s, ua);
        assert!(rt.tracks[&ua].peak[0] > 0.0, "the synth plays");
        assert_eq!(rt.tracks[&ub].peak[0], 0.0);
    }

    #[test]
    fn audio_to_another_track_feeds_it_when_it_listens() {
        let (mut s, ua, ub, _) = set();
        s.tracks[0].output = "2-Bus".into();
        s.tracks[1].monitor = 0; // In
        let rt = play(&s, ua);
        assert!(rt.tracks[&ub].peak[0] > 0.0, "the bus hears the lead");
        assert!(rt.master_peak[0] > 0.0, "and passes it on to Main");
        // with the bus's Monitor Off, nothing gets through (the lead no longer goes to Main)
        s.tracks[1].monitor = 2;
        let rt = play(&s, ua);
        assert_eq!(rt.tracks[&ub].peak[0], 0.0);
        assert_eq!(rt.master_peak[0], 0.0);
    }

    #[test]
    fn audio_from_another_track_copies_it() {
        let (mut s, ua, ub, _) = set();
        s.tracks[1].input = "1-Lead".into();
        s.tracks[1].monitor = 0;
        let rt = play(&s, ua);
        assert!(rt.tracks[&ua].peak[0] > 0.0);
        assert!(rt.tracks[&ub].peak[0] > 0.0);
    }

    #[test]
    fn midi_to_another_track_plays_its_instrument() {
        let (mut s, ua, _, uc) = set();
        s.tracks[2].output = "1-Lead".into();
        s.tracks[0].monitor = 0;
        // the lead itself gets no keyboard: only the notes from 3-Keys
        let rt = play(&s, uc);
        assert!(rt.tracks[&ua].peak[0] > 0.0, "the lead plays the notes from 3-Keys");
        // switched to MIDI From on the lead instead, same result
        s.tracks[2].output = String::new();
        s.tracks[0].input = "3-Keys".into();
        let rt = play(&s, uc);
        assert!(rt.tracks[&ua].peak[0] > 0.0);
    }

    #[test]
    fn midi_to_an_external_port_sends_the_notes_on_its_channel() {
        let (mut s, _, _, uc) = set();
        s.tracks[2].output = "Ext Synth".into();
        s.tracks[2].out_ch = 9;
        s.tracks[2].monitor = 0;
        let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE);
        let mut rt = Rt::new(&s, 48_000.0);
        rt.midi_out = Some(tx);
        rt.out_ports = vec!["Other".into(), "Ext Synth".into()];
        rt.live.push(LiveEv { track: uc, on: true, pitch: 60, vel: 110, id: 0 });
        rt.render(4_800);
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), vec![(1, [0x99, 60, 110])]);
        // the key comes up: the note off goes out too
        rt.live.push(LiveEv { track: uc, on: false, pitch: 60, vel: 0, id: 0 });
        rt.render(4_800);
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), vec![(1, [0x89, 60, 0])]);
    }

    #[test]
    fn the_external_instrument_plays_the_hardware_synth() {
        let (mut s, _, _, uc) = set();
        let ti = s.tracks.iter().position(|t| t.uid == uc).unwrap();
        s.tracks[ti].monitor = 0;
        let mut d = crate::model::Device::new(9300, "ext_inst").expect("the device");
        d.set("port", 1.0);
        d.set("channel", 2.0);
        d.set("latency", 10.0);
        s.tracks[ti].devices = vec![d];
        let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE);
        let mut rt = Rt::new(&s, 48_000.0);
        rt.midi_out = Some(tx);
        rt.out_ports = vec!["Other".into(), "Hardware".into()];
        rt.live.push(LiveEv { track: uc, on: true, pitch: 64, vel: 90, id: 0 });
        rt.render(4_800);
        // the note goes out of the second port on channel 3
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), vec![(1, [0x92, 64, 90])]);
        // its Hardware Latency counts for Delay Compensation (10 ms = 480 samples)
        assert_eq!(chain_devs_latency(&rt.tracks[&uc].devs, 48_000.0, 0), 480);
    }

    #[test]
    fn a_notes_expression_becomes_bend_slide_and_pressure() {
        let mut on = false;
        let first = super::expression_msgs(Some((6.0, 1.0, 0.5)), &mut on);
        // the range goes to 12 semitones first, then half way up, full slide, half pressure
        assert_eq!(&first[..3], &[[0xB0, 101, 0], [0xB0, 100, 0], [0xB0, 6, 12]]);
        let bend = first.iter().find(|m| m[0] == 0xE0).expect("bend");
        let v = (bend[2] as i32) << 7 | bend[1] as i32;
        assert!((v - (8192 + 4096)).abs() <= 1, "{v}");
        assert!(first.contains(&[0xB0, 74, 127]) && first.contains(&[0xD0, 64, 0]));
        // later blocks don't repeat the range; the end puts everything back
        let next = super::expression_msgs(Some((0.0, 0.5, 0.0)), &mut on);
        assert!(!next.iter().any(|m| m[1] == 101));
        let end = super::expression_msgs(None, &mut on);
        assert!(end.contains(&[0xE0, 0, 64]) && end.contains(&[0xB0, 6, 2]) && !on);
        assert!(super::expression_msgs(None, &mut on).is_empty());
    }

    #[test]
    fn the_click_goes_to_the_cue_output_when_it_has_its_own_pair() {
        let (mut s, _, _, _) = set();
        let loud = |v: &[f32]| v.iter().fold(0.0f32, louder);
        for split in [false, true] {
            s.cue_out = if split { 1 } else { 0 };
            let mut rt = Rt::new(&s, 48_000.0);
            rt.metronome = true;
            rt.playing = true;
            rt.render(2_000);
            if split {
                assert!(loud(&rt.cue_out) > 0.05, "the click is on the cue pair");
                assert!(loud(&rt.out) < 1e-6, "and not in the main mix");
            } else {
                assert!(loud(&rt.out) > 0.05, "one pair: the click is in the main mix");
                assert!(loud(&rt.cue_out) < 1e-6);
            }
        }
    }

    /// The metronome's '1 Bar' clicks on the bar lines of the signature in force (3/4: every
    /// 3 beats), not every 4 beats as when '1 Bar' was picked in 4/4.
    #[test]
    fn a_one_bar_click_follows_the_time_signature() {
        let (mut s, _, _, _) = set();
        s.cue_out = 1;
        s.sig_num = 3;
        s.sig_den = 4;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.metronome = true;
        rt.click_div = -1.0;
        rt.playing = true;
        let loud = |v: &[f32]| v.iter().fold(0.0f32, louder);
        let mut onsets = Vec::new();
        let mut was = false;
        while rt.clock < 10.0 {
            let at = rt.clock;
            rt.render(128);
            let on = loud(&rt.cue_out) > 0.05;
            if on && !was {
                onsets.push(at);
            }
            was = loud(&rt.cue_out) > 1e-3;
        }
        assert_eq!(onsets.len(), 4, "clicks at 0, 3, 6 and 9: {onsets:?}");
        for (k, b) in onsets.iter().enumerate() {
            assert!((b - 3.0 * k as f64).abs() < 0.02, "click {k} at {b}");
        }
    }

    /// The modulator of `kind` on the lead track (mapped to its synth's first control), after
    /// `blocks` renders of 480 frames, each fed by `feed`.
    fn midi_mod_out(kind: &str, values: &[(&str, f32)], feed: &mut dyn FnMut(&mut Rt, usize, u64)) -> Vec<f32> {
        let (mut s, ua, _, _) = set();
        let synth = s.tracks[0].devices[0].uid;
        let mut m = crate::model::Device::new(9100, kind).expect("a modulator");
        for (k, v) in values {
            m.set(k, *v);
        }
        m.toggle_mod_target((synth, 0));
        s.tracks[0].devices.insert(0, m);
        s.tracks[0].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        let mut outs = vec![];
        for b in 0..40 {
            feed(&mut rt, b, ua);
            rt.render(480);
            let tr = &rt.tracks[&ua];
            outs.push(tr.devs.iter().find(|d| d.kind == kind).map(|d| d.mod_out).unwrap_or(f32::NAN));
        }
        outs
    }

    #[test]
    fn expression_control_follows_velocity_and_the_mod_wheel() {
        // velocity: a hard note moves it further than a soft one
        let hit = |vel: u8| midi_mod_out("mod_expr", &[("input", 0.0), ("depth", 100.0), ("rise", 1.0)], &mut |rt, b, u| {
            if b == 0 {
                rt.live.push(LiveEv { track: u, on: true, pitch: 60, vel, id: 0 });
            }
        });
        let (soft, hard) = (*hit(30).last().unwrap(), *hit(127).last().unwrap());
        assert!(hard > 0.9 && soft < 0.3, "soft {soft}, hard {hard}");
        // the mod wheel from a keyboard
        let wheel = midi_mod_out("mod_expr", &[("input", 1.0), ("depth", 100.0), ("rise", 1.0)], &mut |rt, b, u| {
            if b == 5 {
                rt.live_midi.push((u, [0xB0, 1, 64], false, 0));
            }
        });
        assert!(wheel[2].abs() < 1e-6 && (wheel[39] - 64.0 / 127.0).abs() < 0.02, "{:?}", &wheel[..8]);
    }

    #[test]
    fn envelope_midi_rises_with_a_note_and_falls_after_it() {
        let env = midi_mod_out("mod_envmidi", &[("attack", 5.0), ("decay", 50.0), ("sustain", 50.0), ("release", 20.0), ("vel", 0.0), ("depth", 100.0)], &mut |rt, b, u| {
            if b == 0 {
                rt.live.push(LiveEv { track: u, on: true, pitch: 60, vel: 100, id: 0 });
            }
            if b == 20 {
                rt.live.push(LiveEv { track: u, on: false, pitch: 60, vel: 0, id: 0 });
            }
        });
        let peak = env[..5].iter().fold(0.0f32, |m, v| m.max(*v));
        assert!(peak > 0.8, "attack reaches the top: {peak}");
        assert!((env[19] - 0.5).abs() < 0.1, "held: sustain {}", env[19]);
        assert!(env[39] < 0.05, "released: {}", env[39]);
    }

    #[test]
    fn shaper_midi_draws_its_shape_from_each_note() {
        // Note trigger, Rise over a whole note: low just after the note, high near the end
        let sh = midi_mod_out("mod_shaper", &[("shape", 0.0), ("trigger", 1.0), ("depth", 100.0)], &mut |rt, b, u| {
            if b == 0 {
                rt.live.push(LiveEv { track: u, on: true, pitch: 60, vel: 100, id: 0 });
            }
        });
        assert!(sh[1] < sh[30], "{} then {}", sh[1], sh[30]);
        assert!((0.0..=1.0).contains(&sh[30]));
    }

    #[test]
    fn warped_audio_keeps_or_changes_its_pitch_by_mode() {
        // a second of 440 Hz played at 120 BPM, heard in a Set at 240 BPM
        let sr = 48_000.0;
        let ch: Vec<f32> = (0..48_000).map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / sr).sin() as f32).collect();
        let mut c = Clip::midi("w", [1, 2, 3], 2.0);
        c.warp = true;
        c.warp_bpm = 120.0;
        let hzp = |c: &Clip, pitch: f64| {
            // a quarter second of output, from a little way in; count rising zero crossings
            let at = |i: usize| {
                let secs = 0.05 + i as f64 / sr;
                let mut pos = super::AudPos::default();
                pos.begin(c, secs * 240.0 / 60.0, secs, 240.0);
                pos
            };
            let ys: Vec<f32> = (0..12_000).map(|i| super::warped_sample(c, &ch, sr, &at(i), 240.0, pitch, 0.0)).collect();
            ys.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f64 / 0.25
        };
        let hz = |c: &Clip| hzp(c, 1.0);
        c.warp_mode = 3; // Repitch: twice as fast, an octave up
        assert!((hz(&c) - 880.0).abs() < 30.0, "repitch {}", hz(&c));
        c.warp_mode = 1; // Tonal: the pitch stays
        assert!((hz(&c) - 440.0).abs() < 40.0, "tonal {}", hz(&c));
        // transposed a fifth up (x1.5): the pitch moves, the stretch doesn't change it back
        assert!((hzp(&c, 1.5) - 660.0).abs() < 50.0, "tonal transposed {}", hzp(&c, 1.5));
        // not warped: read straight at its own speed; transposing speeds it up like tape
        c.warp = false;
        assert!((hz(&c) - 440.0).abs() < 10.0, "unwarped {}", hz(&c));
        assert!((hzp(&c, 2.0) - 880.0).abs() < 15.0, "unwarped transposed {}", hzp(&c, 2.0));
    }

    /// A rack chain whose first device is a plug-in that can't load here: Macro 1 still moves
    /// the Auto Filter it was mapped to, not the reverb that slid into its place (#764).
    #[test]
    fn a_macro_moves_its_device_after_one_that_cant_load() {
        let (mut s, ua, _, _) = set();
        // a chain [a plug-in not installed here, Auto Filter, Room Reverb]
        let mut missing = s.device("auto_filter").unwrap();
        missing.kind = "vst3:01EFCDAB8291EBFA566D624153675854".into();
        missing.params = vec![];
        let filter = s.device("auto_filter").unwrap();
        let verb = s.device("room_reverb").unwrap();
        let (fu, vu) = (filter.uid, verb.uid);
        let mut rack = s.device("rack").expect("rack");
        rack.chains = vec![crate::model::Chain { name: "FX".into(), devices: vec![missing, filter, verb], ..Default::default() }];
        // Macro 1 all the way up, mapped across the Auto Filter's first control (device 1)
        rack.set("macro1", 127.0);
        rack.macro_maps = vec![crate::model::MacroMap { mac: 0, chain: 0, dev: 1, param: 0, lo: 0.0, hi: 1.0 }];
        s.tracks[0].devices = vec![rack];
        let mut rt = Rt::new(&s, 48_000.0);
        rt.render(480);
        let devs = &rt.tracks[&ua].devs[0].chains[0].devs;
        assert_eq!(devs.iter().map(|d| d.uid).collect::<Vec<_>>(), vec![fu, vu], "the plug-in that can't load is left out");
        let top = devs[0].plugin.info().params[0].max;
        assert!((devs[0].cache[0] - top).abs() < 1e-3, "the macro moved the Auto Filter: {}", devs[0].cache[0]);
        assert_eq!(rt.tracks[&ua].devs[0].macro_maps[0].dev, 0, "the map points at the Auto Filter's place in the running chain");
    }

    #[test]
    fn a_rack_plays_its_chains_and_its_macros_move_controls() {
        let (mut s, ua, _, _) = set();
        let synth = s.tracks[0].devices.remove(0);
        let mut rack = s.device("rack").expect("rack");
        rack.chains = vec![crate::model::Chain { name: "Synth".into(), devices: vec![synth], ..Default::default() }];
        // Macro 1 all the way up, mapped across the synth's first control
        rack.set("macro1", 127.0);
        rack.macro_maps = vec![crate::model::MacroMap { mac: 0, chain: 0, dev: 0, param: 0, lo: 0.0, hi: 1.0 }];
        assert!(rack.is_instrument(), "a rack with a synth in it plays notes");
        s.tracks[0].devices.push(rack);
        s.tracks[0].monitor = 0;
        let play = |s: &Song| {
            let mut rt = Rt::new(s, 48_000.0);
            rt.live.push(LiveEv { track: ua, on: true, pitch: 60, vel: 110, id: 0 });
            rt.render(4_800);
            rt
        };
        let rt = play(&s);
        assert!(rt.tracks[&ua].peak[0] > 0.0, "the chain's synth sounds");
        let inner = &rt.tracks[&ua].devs[0].chains[0].devs[0];
        let top = inner.plugin.info().params[0].max;
        assert!((inner.cache[0] - top).abs() < 1e-3, "the macro moved the control to its top: {}", inner.cache[0]);
        // a muted chain is silent
        s.tracks[0].devices[0].chains[0].mute = true;
        assert!(play(&s).tracks[&ua].peak[0] < 1e-6);
        s.tracks[0].devices[0].chains[0].mute = false;
        // a key zone that leaves out the note played (60) keeps the chain silent
        s.tracks[0].devices[0].chains[0].key_lo = 72;
        assert!(play(&s).tracks[&ua].peak[0] < 1e-6, "outside the key zone");
        s.tracks[0].devices[0].chains[0].key_lo = 0;
        // the Chain Selector outside the chain's zone: silent; with a fade reaching it: softer
        s.tracks[0].devices[0].chains[0].sel_lo = 64;
        assert!(play(&s).tracks[&ua].peak[0] < 1e-6, "outside the chain zone");
        let full = {
            s.tracks[0].devices[0].chains[0].sel_lo = 0;
            play(&s).tracks[&ua].peak[0]
        };
        {
            let c = &mut s.tracks[0].devices[0].chains[0];
            c.sel_lo = 16;
            c.sel_fade = 32;
        }
        assert!((crate::model::chain_select_gain(&s.tracks[0].devices[0].chains[0], 0.0) - 0.5).abs() < 1e-6);
        let faded = play(&s).tracks[&ua].peak[0];
        assert!(faded > 0.0 && faded < full * 0.9, "half way into the fade: {faded} of {full}");
    }

    #[test]
    fn the_midi_effects_modes_do_what_they_say() {
        let s = crate::model::Song::empty();
        let ev = |pitch: u8, vel: u8, on: bool| Ev { offset: 0, on, pitch, vel, id: 0 };
        let run = |kind: &str, set: &[(&str, f32)], evs: Vec<Ev>| {
            let mut p = crate::fx::create(kind).expect(kind);
            for (k, v) in set {
                p.set_param(k, *v);
            }
            let mut evs = evs;
            super::midi_fx_apply(kind, &*p, &s, 0, &mut evs, &mut MidiFxState::default());
            evs
        };
        // Chord: a Minor 7 type stacks 3, 7 and 10 above the note
        let mut got: Vec<u8> = run("midi_chord", &[("type", 5.0)], vec![ev(60, 100, true)]).iter().map(|e| e.pitch).collect();
        got.sort();
        assert_eq!(got, vec![60, 63, 67, 70]);
        // Velocity: Gate drops notes outside the input range; Fixed plays them all alike
        let out = run("midi_velocity", &[("mode", 2.0), ("in_lo", 60.0), ("in_hi", 127.0)], vec![ev(60, 30, true), ev(62, 90, true)]);
        assert_eq!(out.iter().filter(|e| e.on).map(|e| e.pitch).collect::<Vec<_>>(), vec![62]);
        let out = run("midi_velocity", &[("mode", 3.0), ("fixed", 77.0)], vec![ev(60, 30, true)]);
        assert_eq!(out[0].vel, 77);
        // Pitch: a note above the range folds down by octaves into it, or is dropped
        assert_eq!(run("midi_pitch", &[("lowest", 48.0), ("highest", 71.0), ("range_mode", 2.0)], vec![ev(84, 100, true)])[0].pitch, 60);
        assert!(run("midi_pitch", &[("lowest", 48.0), ("highest", 71.0), ("range_mode", 1.0)], vec![ev(84, 100, true)]).is_empty());
        // Scale: its own C major, snapping C# up gives D, down gives C
        assert_eq!(run("midi_scale", &[("own", 1.0), ("dir", 1.0)], vec![ev(61, 100, true)])[0].pitch, 62);
        assert_eq!(run("midi_scale", &[("own", 1.0), ("dir", 2.0)], vec![ev(61, 100, true)])[0].pitch, 60);
        // its scale list is the Set's
        assert_eq!(crate::fx::SCALE_NAMES.len(), crate::model::SCALES.len());
        assert!(crate::fx::SCALE_NAMES.iter().zip(crate::model::SCALES.iter()).all(|(a, b)| *a == b.0));
    }

    #[test]
    fn the_arpeggiator_styles_and_note_duration_trigger() {
        let arp = |style: f32| {
            let mut p = crate::fx::create("midi_arp").expect("arp");
            p.set_param("style", style);
            p.set_param("rate", 4.0);
            let mut st = MidiFxState::default();
            let mut evs = vec![Ev { offset: 0, on: true, pitch: 60, vel: 100, id: 0 }, Ev { offset: 0, on: true, pitch: 64, vel: 100, id: 0 }, Ev { offset: 0, on: true, pitch: 67, vel: 100, id: 0 }];
            let mut ons: Vec<Vec<u8>> = vec![];
            for b in 0..60u64 {
                super::midi_fx_timed_apply("midi_arp", &*p, &mut st, 120.0, 48_000.0, b * 2048, 2048, &mut evs);
                let mut here: Vec<u8> = evs.iter().filter(|e| e.on).map(|e| e.pitch).collect();
                here.sort();
                if !here.is_empty() {
                    ons.push(here);
                }
                evs.clear();
            }
            ons
        };
        // Chord: all three together on each step
        assert!(arp(8.0).iter().take(3).all(|c| c == &vec![60, 64, 67]));
        // Thumb Up: the bottom note between each of the others
        let thumb: Vec<u8> = arp(10.0).iter().take(4).map(|c| c[0]).collect();
        assert_eq!(thumb, vec![60, 64, 60, 67]);
        // Note Duration on Key Up: nothing on the key going down, the note as it comes up
        let mut p = crate::fx::create("midi_length").expect("length");
        p.set_param("trigger", 1.0);
        let mut st = MidiFxState::default();
        let mut evs = vec![Ev { offset: 0, on: true, pitch: 60, vel: 90, id: 0 }];
        super::midi_fx_timed_apply("midi_length", &*p, &mut st, 120.0, 48_000.0, 0, 512, &mut evs);
        assert!(evs.iter().all(|e| !e.on));
        let mut evs = vec![Ev { offset: 10, on: false, pitch: 60, vel: 0, id: 0 }];
        super::midi_fx_timed_apply("midi_length", &*p, &mut st, 120.0, 48_000.0, 512, 512, &mut evs);
        assert!(evs.iter().any(|e| e.on && e.pitch == 60 && e.vel == 90));
    }

    #[test]
    fn the_sampler_plays_from_its_start_to_its_end() {
        let mut p = crate::fx::create("sampler").expect("sampler");
        p.prepare(48_000.0, 512, 2);
        // a second of a steady tone; play only its first quarter
        let ch: Vec<f32> = (0..48_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
        let data = crate::model::AudioData::new(48_000.0, vec![ch.clone(), ch]);
        p.set_sample(Some(data.sample as Arc<dyn SampleSource>));
        p.set_param("end", 25.0);
        p.set_param("release", 1.0);
        p.note_on(0, 60, 127);
        let mut io = vec![vec![0.0f32; 512]; 2];
        let mut loud = vec![];
        for _ in 0..90 {
            p.process(&mut io, 512);
            loud.push(io[0].iter().fold(0.0f32, louder));
        }
        assert!(loud[5] > 0.1, "it plays at first");
        // 0.25 s is about 23 blocks of 512; well after that it is silent
        assert!(loud[40] < 1e-3, "and stops at Sample End: {}", loud[40]);
    }

    #[test]
    fn a_drum_kit_plays_the_pad_under_each_note() {
        let (mut s, _, _, uc) = set();
        let mut kit = s.device("drum_kit").expect("kit");
        let hit = |f: f32| {
            let ch: Vec<f32> = (0..24_000).map(|i| (i as f32 * f / 48_000.0 * std::f32::consts::TAU).sin() * (-(i as f32) / 6000.0).exp()).collect();
            Some(crate::model::AudioRef { path: format!("hit{f}.wav"), data: Some(Arc::new(crate::model::AudioData::new(48_000.0, vec![ch.clone(), ch]))) })
        };
        kit.pads = vec![None; crate::fx::KIT_PADS];
        // (a pad for every note: pad 36 is C1)
        kit.pads[36] = hit(60.0);
        kit.pads[38] = hit(300.0);
        s.tracks[2].devices.push(kit);
        s.tracks[2].monitor = 0;
        let loud = |pitch: u8| {
            let mut rt = Rt::new(&s, 48_000.0);
            rt.live.push(LiveEv { track: uc, on: true, pitch, vel: 120, id: 0 });
            rt.render(4_800);
            rt.tracks[&uc].peak[0]
        };
        assert!(loud(36) > 0.05, "pad 1 sounds: {}", loud(36));
        assert!(loud(38) > 0.05, "pad 3 sounds");
        assert!(loud(37) < 1e-6, "an empty pad stays silent");
    }

    #[test]
    fn mpe_control_scales_and_curves_the_expression() {
        let mut p = crate::fx::create("midi_mpe").expect("MPE Control");
        // as it comes: nothing changes
        assert_eq!(super::mpe_shape(&*p, [0xE0, 0x7F, 0x7F]), [0xE0, 0x7F, 0x7F]);
        assert_eq!(super::mpe_shape(&*p, [0xD0, 64, 0]), [0xD0, 64, 0]);
        // half the bend: a full bend up lands half way
        p.set_param("bend_amt", 50.0);
        let m = super::mpe_shape(&*p, [0xE0, 0x7F, 0x7F]);
        let v = ((m[2] as i32) << 7 | m[1] as i32) - 8192;
        assert!((v - 4096).abs() <= 2, "{v}");
        // a slower pressure curve gives less in the middle, the same at the top
        p.set_param("press_curve", -100.0);
        assert!(super::mpe_shape(&*p, [0xD0, 64, 0])[1] < 40);
        assert_eq!(super::mpe_shape(&*p, [0xD0, 127, 0])[1], 127);
        // other messages pass
        assert_eq!(super::mpe_shape(&*p, [0x90, 60, 100]), [0x90, 60, 100]);
    }

    #[test]
    fn the_external_effect_sends_out_and_returns_from_the_card() {
        use std::sync::Arc;
        let mut song = crate::model::Song::empty();
        let ti = song.add_track(TrackKind::Audio, 0);
        song.fix();
        song.tracks[ti].monitor = 0;
        song.tracks[ti].sends.iter_mut().for_each(|x| *x = 0.0);
        let mut fx = crate::model::Device::new(9200, "ext_fx").expect("the device");
        fx.set("to", 1.0);
        fx.set("mix", 100.0);
        fx.set("gain", -6.0);
        song.tracks[ti].devices.push(fx);
        let mut rt = Rt::new_offline(&song, 48000.0);
        rt.sync(&song);
        // the input: 0.5 on both sides; the track hears it (Ext. In), sends it out of 3/4, and
        // gets it back from 1/2 at -6 dB
        rt.input_fifo = Some(Arc::new(InputRing::from_frames(&[[0.5f32, 0.5]; 4096])));
        rt.render(512);
        let ch = |c: usize| rt.ext_out.iter().skip(c).step_by(EXT_CH).fold(0.0f32, louder);
        assert!((ch(2) - 0.5).abs() < 0.01 && (ch(3) - 0.5).abs() < 0.01, "out on 3/4: {} {}", ch(2), ch(3));
        assert!(ch(0) < 1e-6 && ch(4) < 1e-6, "nothing on the other pairs");
        let back = rt.out.iter().fold(0.0f32, louder);
        assert!((back - 0.25).abs() < 0.03, "the return at -6 dB reaches the mix: {back}");
    }

    /// Audio To Ext. Out sends the track out of the pair its Output Channel names, not into
    /// Main; a return too.
    #[test]
    fn ext_out_goes_to_its_output_pair() {
        let mut song = crate::model::Song::empty();
        let ti = song.add_track(TrackKind::Audio, 0);
        song.fix();
        song.tracks[ti].monitor = 0;
        song.tracks[ti].sends.iter_mut().for_each(|x| *x = 0.0);
        song.tracks[ti].output = EXT_OUT.into();
        song.tracks[ti].out_ch = 2;
        let mut rt = Rt::new_offline(&song, 48000.0);
        rt.sync(&song);
        rt.input_fifo = Some(Arc::new(InputRing::from_frames(&[[0.5f32, 0.5]; 4096])));
        rt.render(512);
        let ch = |rt: &Rt, c: usize| rt.ext_out.iter().skip(c).step_by(EXT_CH).fold(0.0f32, louder);
        assert!(ch(&rt, 4) > 0.3 && ch(&rt, 5) > 0.3, "out on 5/6: {} {}", ch(&rt, 4), ch(&rt, 5));
        assert!(ch(&rt, 0) < 1e-6 && ch(&rt, 2) < 1e-6, "nothing on the other pairs");
        assert!(rt.out.iter().all(|v| v.abs() < 1e-6), "not in Main");
    }

    #[test]
    fn cc_control_sends_what_changed() {
        let mut p = crate::fx::create("midi_cc").expect("CC Control");
        let mut st = MidiFxState::default();
        let mut out = vec![];
        super::cc_control_msgs(&*p, &mut st, &mut |m| out.push(m));
        assert_eq!(out.len(), 5, "everything once at the start: {out:?}");
        assert!(out.contains(&[0xB0, 74, 64]) && out.contains(&[0xE0, 0, 64]));
        out.clear();
        super::cc_control_msgs(&*p, &mut st, &mut |m| out.push(m));
        assert!(out.is_empty(), "nothing changed");
        p.set_param("modwheel", 100.0);
        super::cc_control_msgs(&*p, &mut st, &mut |m| out.push(m));
        assert_eq!(out, vec![[0xB0, 1, 100]]);
    }

    #[test]
    fn midi_clock_starts_ticks_24_a_beat_and_stops() {
        let (s, _, _, _) = set();
        let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE);
        let mut rt = Rt::new(&s, 48_000.0);
        rt.midi_out = Some(tx);
        rt.out_ports = vec!["Drum Machine".into()];
        rt.clock_ports = vec![0];
        rt.playing = true;
        // two beats at the Set's tempo
        let frames = (2.0 * 60.0 / s.tempo * 48_000.0).round() as usize;
        rt.render(frames);
        let got: Vec<u8> = rx.try_iter().map(|(_, m)| m[0]).collect();
        assert_eq!(got.first(), Some(&0xFA), "Start comes first");
        let ticks = got.iter().filter(|b| **b == 0xF8).count();
        assert!((47..=49).contains(&ticks), "{ticks} ticks for two beats");
        rt.playing = false;
        rt.render(256);
        assert!(rx.try_iter().any(|(_, m)| m[0] == 0xFC), "Stop when the transport halts");
    }

    /// The MIDI clock follows a loop wrap and a move of the playhead while playing: Stop, the new
    /// Song Position and Continue, in that order (#845: nothing was sent, slaved hardware ran on).
    #[test]
    fn midi_clock_follows_a_loop_wrap_and_a_locate() {
        let (mut s, _, _, _) = set();
        s.loop_on = true;
        s.loop_start = 0.0;
        s.loop_len = 16.0;
        let (tx, rx) = std::sync::mpsc::sync_channel(crate::midi_out::QUEUE);
        let mut rt = Rt::new(&s, 48_000.0);
        rt.midi_out = Some(tx);
        rt.out_ports = vec!["Drum Machine".into()];
        rt.clock_ports = vec![0];
        rt.play();
        let mut got: Vec<[u8; 3]> = vec![];
        // past the loop's end (16 beats, 8 s at 120 BPM: 750 blocks), a block at a time
        for _ in 0..800 {
            rt.render(512);
            got.extend(rx.try_iter().map(|(_, m)| m).filter(|m| m[0] != 0xF8));
        }
        assert_eq!(got.first().map(|m| m[0]), Some(0xFA), "Start: {got:?}");
        let k = got.iter().position(|m| m[0] == 0xFC).unwrap_or_else(|| panic!("Stop at the wrap: {got:?}"));
        assert_eq!(got.get(k + 1), Some(&[0xF2, 0, 0]), "Song Position: the loop start: {got:?}");
        assert_eq!(got.get(k + 2).map(|m| m[0]), Some(0xFB), "then Continue: {got:?}");
        // the playhead moved to beat 8 while playing: position 32 sixteenths
        rt.locate(8.0);
        rt.render(512);
        let got: Vec<[u8; 3]> = rx.try_iter().map(|(_, m)| m).filter(|m| m[0] != 0xF8).collect();
        assert_eq!(got, vec![[0xFC, 0, 0], [0xF2, 32, 0], [0xFB, 0, 0]]);
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;
    use crate::dsp_common::test_util::louder;

    /// An export of the Loop range stops at the loop end to the frame: a note starting on the
    /// end isn't played into the tail (the last block ran up to 1023 frames past it - #642).
    #[test]
    fn a_loop_export_stops_at_the_loop_end() {
        let mut song = Song::empty();
        let t = song.add_track(TrackKind::Midi, 0);
        let synth = song.device("duo_synth").unwrap();
        song.tracks[t].devices.push(synth);
        let mut c = crate::model::Clip::midi("After", [200, 100, 50], 8.0);
        c.notes.push(crate::model::Note { pitch: 60, start: 4.0, len: 2.0, vel: 110, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        song.tracks[t].arrangement.push(crate::model::ArrClip::new(0.0, 8.0, c));
        song.loop_start = 0.0;
        song.loop_len = 4.0;
        let dir = crate::test_dir::TestDir::new("export-loop-end");
        let path = dir.join("loop.wav");
        // (4 beats at 120 BPM and 44.1 kHz is 88,200 frames: 86 blocks and a bit)
        let Exported { peak: peak_db, .. } = export_with(&song, &path.to_string_lossy(), &ExportOpts { sr: 44_100, range: ExportRange::Loop, tail_secs: 1.0, ..Default::default() }).expect("export");
        assert!(peak_db < -90.0, "the note on the loop end is heard: {peak_db} dB");
    }

    /// FLAC export writes a file the loader (craft-audio) reads back with the same length.
    #[test]
    fn flac_export_round_trips_through_the_loader() {
        let song = Song::empty();
        let dir = crate::test_dir::TestDir::new("export-flac");
        let path = dir.join("out.flac");
        let Exported { secs, .. } = export_with(&song, &path.to_string_lossy(), &ExportOpts { sr: 44_100, format: ExportFormat::Flac, ..Default::default() }).expect("flac export");
        let data = crate::model::load_audio(&path.to_string_lossy()).expect("flac reads back");
        assert_eq!(data.sr, 44_100.0);
        assert!((data.seconds() - secs).abs() < 0.1, "flac length {} vs reported {secs}", data.seconds());
    }

    /// MP3 export: a Set with a playing synth comes back from the loader at the rate MP3 takes,
    /// as long as it should be and with the sound in it.
    #[test]
    fn mp3_export_round_trips_through_the_loader() {
        let mut song = Song::empty();
        let t = song.add_track(TrackKind::Midi, 0);
        let synth = song.device("duo_synth").unwrap();
        song.tracks[t].devices.push(synth);
        let mut c = crate::model::Clip::midi("Notes", [200, 100, 50], 4.0);
        c.notes.push(crate::model::Note { pitch: 60, start: 0.0, len: 3.0, vel: 110, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        song.tracks[t].arrangement.push(crate::model::ArrClip::new(0.0, 4.0, c));
        let dir = crate::test_dir::TestDir::new("export-mp3");
        let path = dir.join("out.mp3");
        let Exported { secs, .. } = export_with(&song, &path.to_string_lossy(), &ExportOpts { sr: 96_000, format: ExportFormat::Mp3, kbps: 256, ..Default::default() }).expect("mp3 export");
        let data = crate::model::load_audio(&path.to_string_lossy()).expect("mp3 reads back");
        assert_eq!(data.sr, 48_000.0, "96 kHz asked: made at 48");
        assert!((data.seconds() - secs).abs() < 0.1, "mp3 length {} vs reported {secs}", data.seconds());
        assert!(data.ch()[0].iter().fold(0f32, louder) > 0.01, "the synth is in it");
    }

    /// Every export format (WAV, AIFF, FLAC, Apple Lossless, AAC, Ogg Vorbis, MP3) writes a file
    /// that opens again at its rate, as long as it should be, with the synth in it; and each
    /// format's Settings name finds it again.
    #[test]
    fn every_export_format_round_trips() {
        let mut song = Song::empty();
        let t = song.add_track(TrackKind::Midi, 0);
        let synth = song.device("duo_synth").unwrap();
        song.tracks[t].devices.push(synth);
        let mut c = crate::model::Clip::midi("Notes", [200, 100, 50], 4.0);
        c.notes.push(crate::model::Note { pitch: 60, start: 0.0, len: 3.0, vel: 110, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        song.tracks[t].arrangement.push(crate::model::ArrClip::new(0.0, 4.0, c));
        let dir = crate::test_dir::TestDir::new("export-all");
        for f in ExportFormat::ALL {
            assert_eq!(ExportFormat::from_key(f.key()), Some(f));
            let path = dir.join(format!("out-{}.{}", f.key(), f.ext()));
            let Exported { secs, .. } = export_with(&song, &path.to_string_lossy(), &ExportOpts { sr: 48_000, bits: 24, format: f, kbps: 192, ..Default::default() }).unwrap_or_else(|e| panic!("{f:?}: {e}"));
            let data = crate::model::load_audio(&path.to_string_lossy()).unwrap_or_else(|e| panic!("{f:?} reads back: {e}"));
            assert_eq!(data.sr, 48_000.0, "{f:?}");
            assert!((data.seconds() - secs).abs() < 0.1, "{f:?}: length {} vs {secs}", data.seconds());
            assert!(data.ch()[0].iter().fold(0f32, louder) > 0.01, "{f:?}: the synth is in it");
        }
    }

    /// Main Out 5.1: a track with a Surround Panner behind on the left plays from the left
    /// surround; one without stays in the front pair; the stereo output gets the fold-down and
    /// an export is a six-channel WAV.
    #[test]
    fn a_surround_panner_places_a_track_in_the_5_1_mix() {
        let mut s = Song::empty();
        s.surround = true;
        let a = s.add_track(TrackKind::Midi, 0);
        let b = s.add_track(TrackKind::Midi, 1);
        for t in [a, b] {
            let synth = s.device("duo_synth").unwrap();
            s.tracks[t].devices.push(synth);
        }
        let mut pan = s.device("surround_panner").unwrap();
        pan.set("x", -94.0);
        pan.set("y", -34.0);
        pan.set("spread", 0.0);
        pan.set("lfe", 0.0);
        s.tracks[a].devices.push(pan);
        let (ua, ub) = (s.tracks[a].uid, s.tracks[b].uid);
        let level = |only: u64| {
            let mut rt = Rt::new(&s, 48_000.0);
            rt.live.push(LiveEv { track: only, on: true, pitch: 48, vel: 120, id: 0 });
            rt.render(9_600);
            let ch = |c: usize| rt.out6.iter().skip(c).step_by(6).fold(0f32, louder);
            let st = rt.out.iter().fold(0f32, louder);
            ([ch(0), ch(1), ch(2), ch(3), ch(4), ch(5)], st)
        };
        let (pa, sta) = level(ua);
        assert!(pa[4] > 0.01, "the left surround plays it: {pa:?}");
        assert!(pa[4] > 4.0 * pa[0].max(pa[1]).max(pa[2]).max(pa[5]), "{pa:?}");
        assert!(pa[3] > 0.001, "the LFE gets its low end");
        assert!(sta > 0.005, "the stereo output gets it folded down");
        let (pb, _) = level(ub);
        assert!(pb[0] > 0.01 && pb[1] > 0.01 && pb[2] == 0.0 && pb[4] == 0.0, "no panner: the front pair {pb:?}");
        // the export is a six-channel file
        let dir = crate::test_dir::TestDir::new("export-51");
        let path = dir.join("out.wav");
        export_with(&s, &path.to_string_lossy(), &ExportOpts { sr: 48_000, ..Default::default() }).expect("5.1 export");
        let r = hound::WavReader::open(&path).unwrap();
        assert_eq!(r.spec().channels, 6);
        drop(r);
    }

    /// The WAV path is unchanged: bit depth 32 writes floats, 16 writes ints.
    #[test]
    fn wav_export_chooses_int_or_float_by_bit_depth() {
        let song = Song::empty();
        let dir = crate::test_dir::TestDir::new("export-wav");
        for (bits, float) in [(16u16, false), (32, true)] {
            let path = dir.join(format!("out{bits}.wav"));
            export_with(&song, &path.to_string_lossy(), &ExportOpts { sr: 44_100, bits, format: ExportFormat::Wav, ..Default::default() }).expect("wav export");
            let r = hound::WavReader::open(&path).expect("wav reads back");
            assert_eq!(r.spec().sample_format == hound::SampleFormat::Float, float);
            assert_eq!(r.spec().channels, 2);
        }
    }
}


/// Launching, stopping and modulating, as cycle 14 left them.
#[cfg(test)]
mod cycle14_tests {
    use super::*;

    pub(super) fn clip(name: &str, notes: &[(u8, f64, f64)], len: f64) -> Clip {
        let mut c = Clip::midi(name, [0, 0, 0], len);
        c.notes = notes.iter().map(|&(pitch, start, len)| Note { pitch, start, len, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }).collect();
        c
    }

    /// A Set at 120 BPM with `n` synth tracks and four scenes.
    pub(super) fn set(n: usize) -> Song {
        let mut s = Song::empty();
        s.tempo = 120.0;
        s.quant = 4.0;
        for _ in 0..n {
            let t = s.add_track(TrackKind::Midi, s.tracks.len());
            let d = s.device("duo_synth").unwrap();
            s.tracks[t].devices.push(d);
        }
        s.fix();
        s
    }

    /// Launching another scene, or Stop All Clips, before the bar line takes a waiting clip back
    /// (#1054, #1055); Stop All also keeps none ready for the next Play; and one track's Back to
    /// Arrangement pressed while stopped stays (#1056).
    #[test]
    fn a_waiting_clip_can_be_taken_back() {
        let mut s = set(2);
        s.tracks[0].slots[0] = Some(clip("a1", &[], 4.0));
        s.tracks[0].slots[1] = Some(clip("a2", &[], 4.0));
        s.tracks[1].slots[0] = Some(clip("b1", &[], 4.0));
        s.fix();
        let (a, b) = (s.tracks[0].uid, s.tracks[1].uid);
        let bar = 96_000;
        let mut rt = Rt::new_offline(&s, 48_000.0);
        rt.play();
        rt.render(1_000);
        rt.launch_scene(0);
        rt.launch_scene(1);
        rt.render(bar);
        assert_eq!(rt.tracks[&a].playing.map(|p| p.slot), Some(1));
        assert!(rt.tracks[&b].playing.is_none(), "scene 1's clip was taken back");
        rt.launch(b, 0);
        rt.stop_all_clips();
        rt.render(bar * 2);
        assert!(rt.tracks[&a].playing.is_none() && rt.tracks[&b].playing.is_none(), "nothing starts after Stop All");
        // kept ready by a transport stop: taken back by Stop All, and by the track's own button
        for back in [false, true] {
            rt.launch(a, 0);
            rt.render(bar * 2);
            assert!(rt.tracks[&a].playing.is_some());
            rt.stop();
            if back {
                rt.back_to_arrangement_track(a);
            } else {
                rt.stop_all_clips();
            }
            rt.play();
            rt.render(1_000);
            assert!(rt.tracks[&a].playing.is_none(), "back {back}: it doesn't start again");
            assert_eq!(rt.tracks[&a].arr_off, !back);
        }
    }

    /// The slot being recorded into stays its scene's when rows are put in, taken out or moved;
    /// with its scene deleted it is no row at all (#1141).
    #[test]
    fn a_slot_recording_follows_its_scene() {
        let mut s = set(1);
        let uid = s.tracks[0].uid;
        let mut rt = Rt::new_offline(&s, 48_000.0);
        rt.slot_rec.insert(uid, 2);
        s.scenes.insert(1, crate::model::Scene::new("new"));
        s.tracks[0].slots.insert(1, None);
        s.fix();
        rt.sync(&s);
        assert_eq!(rt.slot_rec.get(&uid), Some(&3));
        s.scenes.swap(0, 3);
        rt.sync(&s);
        assert_eq!(rt.slot_rec.get(&uid), Some(&0));
        s.scenes.remove(0);
        s.tracks[0].slots.remove(0);
        s.fix();
        rt.sync(&s);
        assert_eq!(rt.slot_rec.get(&uid), Some(&usize::MAX));
    }

    /// Drawn note expression reaching an instrument that takes it per note asks for no memory in
    /// the audio callback, block after block (#1068).
    #[test]
    fn note_expression_asks_for_no_memory() {
        let mut s = set(1);
        let mut c = clip("bends", &(0..8).map(|k| (60 + k, k as f64 * 0.25, 4.0)).collect::<Vec<_>>(), 8.0);
        for n in &mut c.notes {
            n.expr.n[0] = 2;
            (n.expr.pts[0][0], n.expr.pts[0][1]) = ([0.0, 0.0], [1.0, 2.0]);
        }
        s.tracks[0].arrangement = vec![ArrClip::new(0.0, 8.0, c)];
        s.fix();
        let uid = s.tracks[0].uid;
        let mut rt = Rt::new_offline(&s, 48_000.0);
        assert!(rt.tracks[&uid].devs.iter().any(takes_note_expr), "the synth takes it");
        rt.play();
        // (the first blocks set up what the offline engine keeps)
        for _ in 0..4 {
            rt.render(256);
        }
        let (asked, freed, ()) = crate::alloc_count::count(|| {
            for _ in 0..100 {
                rt.render(256);
            }
        });
        assert!(!rt.tracks[&uid].note_expr.is_empty(), "expressions play");
        assert_eq!((asked, freed), (0, 0));
    }

    /// A long note ends on its beat although the tempo drops while it sounds (#1062).
    #[test]
    fn a_note_ends_on_its_beat_when_the_tempo_changes() {
        let mut s = set(1);
        s.tracks[0].arrangement = vec![ArrClip::new(0.0, 8.0, clip("pad", &[(60, 0.0, 4.0)], 8.0))];
        s.master.auto.push(crate::model::tempo_lane(&[(0.0, 120.0, 0.0), (1.0, 120.0, 0.0), (1.0, 60.0, 0.0)]));
        s.fix();
        let uid = s.tracks[0].uid;
        let mut rt = Rt::new_offline(&s, 48_000.0);
        rt.play();
        // one beat in half a second, then three of a second: it ends 3.5 s in
        rt.render((48_000.0 * 3.45) as usize);
        assert_eq!(rt.tracks[&uid].held.len(), 1, "still sounding at beat {}", rt.beat);
        rt.render((48_000.0 * 0.1) as usize);
        assert!(rt.tracks[&uid].held.is_empty(), "and over at beat {}", rt.beat);
    }

    /// Stop leaves an Envelope MIDI with no keys held (#1058), and asks nothing of an instrument
    /// that has failed; one that fails as it is asked is switched off, not the window (#1067).
    #[test]
    fn stop_forgets_the_keys_and_leaves_failed_devices_alone() {
        struct Broken;
        impl Plugin for Broken {
            stub_basics!(&crate::inst::DUO_INFO);
            fn process(&mut self, _: &mut [Vec<f32>], _: usize) {}
            fn reset(&mut self) {}
            fn all_notes_off(&mut self) {
                panic!("a synth broke letting go of its notes (on purpose, in a test)");
            }
        }
        let mut s = set(1);
        let d = s.device("mod_envmidi").unwrap();
        s.tracks[0].devices.push(d);
        s.fix();
        let uid = s.tracks[0].uid;
        let mut rt = Rt::new_offline(&s, 48_000.0);
        let tr = rt.tracks.get_mut(&uid).unwrap();
        tr.devs[1].mod_held = 1;
        tr.devs[1].mod_stage = 2;
        tr.devs[0].plugin = Box::new(Broken);
        rt.stop();
        let tr = &rt.tracks[&uid];
        assert_eq!((tr.devs[1].mod_held, tr.devs[1].mod_stage), (0, 3), "released, with no key held");
        assert!(tr.devs[0].faulted, "the broken synth is switched off");
        rt.stop();
    }

    /// A note held through a MIDI effect rack ends when its key goes up, also when the chain's
    /// key zone was moved off it meanwhile (#1065); CC Control and MIDI Monitor work in a rack
    /// (#1066).
    #[test]
    fn racks_of_midi_effects_end_notes_and_send_controls() {
        let mut s = set(1);
        let mut rack = s.device("rack").unwrap();
        let mut chain = Chain { name: "c".into(), ..Default::default() };
        let mut cc = s.device("midi_cc").unwrap();
        cc.set("modwheel", 100.0);
        chain.devices = vec![s.device("midi_pitch").unwrap(), cc, s.device("midi_monitor").unwrap()];
        (chain.key_lo, chain.key_hi) = (48, 72);
        rack.chains = vec![chain];
        s.tracks[0].devices.insert(0, rack);
        s.fix();
        let mut rt = Rt::new_offline(&s, 48_000.0);
        let uid = s.tracks[0].uid;
        let d = &mut rt.tracks.get_mut(&uid).unwrap().devs[0];
        assert!(midi_only_rack(d));
        let ev = |on, pitch| Ev { offset: 0, on, pitch, vel: 100, id: 1 };
        let mut sent = vec![];
        let mut evs = vec![ev(true, 50)];
        apply_midi_rack(d, &mut evs, &mut |m| sent.push(m), &s, 48_000.0, 0, 64);
        assert_eq!(evs.iter().filter(|e| e.on).count(), 1);
        assert!(sent.contains(&[0xB0, 1, 100]), "the mod wheel: {sent:?}");
        assert_eq!(d.chains[0].devs[2].mfx.log.len(), 1, "the monitor saw it");
        d.chains[0].zone.key_lo = 60;
        let mut evs = vec![ev(false, 50)];
        apply_midi_rack(d, &mut evs, &mut |_| {}, &s, 48_000.0, 64, 64);
        assert_eq!(evs.len(), 1, "the note-off gets through");
        let seen = d.chains[0].devs[2].mfx.log.len();
        let mut evs = vec![ev(false, 50), Ev { id: 0, ..ev(false, 50) }];
        apply_midi_rack(d, &mut evs, &mut |_| {}, &s, 48_000.0, 128, 64);
        assert!(evs.len() == 1 && evs[0].id == 1, "one that let nothing in is not the chain's: by its id it goes past, without one nobody knows whose it is");
        assert_eq!(d.chains[0].devs[2].mfx.log.len(), seen, "and not through the chain");
    }

    /// In a chain before an instrument, CC Control's messages reach the instrument
    /// and MIDI Monitor sees the notes (#1066).
    #[test]
    fn a_racks_instrument_hears_the_control_devices_before_it() {
        type Heard = Arc<std::sync::Mutex<Vec<[u8; 3]>>>;
        struct Hears(Heard);
        impl Plugin for Hears {
            stub_basics!(&crate::inst::DUO_INFO);
            fn reset(&mut self) {}
            fn process(&mut self, _io: &mut [Vec<f32>], _frames: usize) {}
            fn midi(&mut self, _offset: usize, msg: [u8; 3]) {
                self.0.lock().unwrap().push(msg);
            }
        }
        let mut s = set(1);
        let mut rack = s.device("rack").unwrap();
        let mut cc = s.device("midi_cc").unwrap();
        cc.set("modwheel", 100.0);
        let devices = vec![cc, s.device("midi_monitor").unwrap(), s.device("duo_synth").unwrap()];
        rack.chains = vec![Chain { name: "c".into(), devices, ..Default::default() }];
        s.tracks[0].devices = vec![rack];
        s.tracks[0].arrangement = vec![ArrClip::new(0.0, 4.0, clip("n", &[(60, 0.0, 1.0)], 4.0))];
        s.fix();
        let uid = s.tracks[0].uid;
        let mut rt = Rt::new_offline(&s, 48_000.0);
        let heard = Heard::default();
        rt.tracks.get_mut(&uid).unwrap().devs[0].chains[0].devs[2].plugin = Box::new(Hears(heard.clone()));
        rt.play();
        rt.render(4_800);
        let heard = heard.lock().unwrap().clone();
        assert!(heard.contains(&[0xB0, 1, 100]), "the mod wheel: {heard:?}");
        assert_eq!(rt.tracks[&uid].devs[0].chains[0].devs[1].mfx.log, [(60, 100, true)], "the monitor saw the note");
    }

    /// A new instrument on the track hears everything CC Control holds (#1070).
    #[test]
    fn a_new_instrument_gets_cc_controls_settings() {
        let mut s = set(1);
        let cc = s.device("midi_cc").unwrap();
        s.tracks[0].devices.insert(0, cc);
        s.fix();
        let uid = s.tracks[0].uid;
        let mut rt = Rt::new_offline(&s, 48_000.0);
        rt.render(64);
        let sent = |rt: &Rt| rt.tracks[&uid].devs[0].mfx.cc_sent.clone();
        assert!(!sent(&rt).is_empty());
        rt.sync(&s);
        assert!(!sent(&rt).is_empty(), "the same instrument: nothing again");
        let other = s.device("duo_synth").unwrap();
        s.tracks[0].devices[1] = other;
        s.fix();
        rt.sync(&s);
        assert!(sent(&rt).is_empty(), "sent again to the new one");
    }

    /// A track switched off by its Track Activator lets go of the hardware synth it plays and
    /// starts no more notes there (#1072).
    #[test]
    fn a_switched_off_track_silences_its_hardware_synth() {
        let mut s = set(1);
        s.tracks[0].arrangement = vec![ArrClip::new(0.0, 16.0, clip("n", &[(60, 0.0, 1.0), (62, 1.5, 1.0), (64, 3.0, 1.0)], 4.0))];
        s.tracks[0].output = "Synth".into();
        s.fix();
        let mut rt = Rt::new_offline(&s, 48_000.0);
        let (tx, rx) = std::sync::mpsc::sync_channel(1024);
        rt.midi_out = Some(tx);
        rt.out_ports = vec!["Synth".into()];
        rt.play();
        rt.render(12_000);
        let heard = |rx: &std::sync::mpsc::Receiver<crate::midi_out::OutMsg>| rx.try_iter().filter(|(_, m)| m[0] & 0xF0 == 0x90 || m[0] & 0xF0 == 0x80).map(|(_, m)| (m[0] & 0xF0 == 0x90 && m[2] > 0, m[1])).collect::<Vec<_>>();
        assert_eq!(heard(&rx), [(true, 60)]);
        s.tracks[0].mute = true;
        rt.sync(&s);
        rt.render(48_000);
        assert_eq!(heard(&rx), [(false, 60)], "let go at once, nothing new");
        s.tracks[0].mute = false;
        rt.sync(&s);
        rt.render(48_000);
        assert!(heard(&rx).iter().any(|m| m.0), "back on, it plays");
    }

    /// Hardware on MIDI clock starts at the Set's start, not with the count-in before it (#1059),
    /// and is told where the playhead is between sixteenths (#1060).
    #[test]
    fn hardware_clock_stands_where_the_playhead_does() {
        let s = set(1);
        let mut rt = Rt::new_offline(&s, 48_000.0);
        let (tx, rx) = std::sync::mpsc::sync_channel(4096);
        rt.midi_out = Some(tx);
        rt.clock_ports = vec![0];
        let got = |rx: &std::sync::mpsc::Receiver<crate::midi_out::OutMsg>| rx.try_iter().map(|(_, m)| m[0]).collect::<Vec<_>>();
        rt.beat = -4.0;
        rt.clock = -4.0;
        rt.playing = true;
        rt.render(48_000);
        assert!(got(&rx).is_empty(), "two beats into the count-in");
        rt.render(48_000 + 24_000);
        let m = got(&rx);
        assert_eq!(m.first(), Some(&0xFA), "Start: {m:?}");
        let ticks = m.iter().filter(|m| **m == 0xF8).count();
        assert!((23..=25).contains(&ticks), "a beat's ticks since: {ticks}");
        rt.stop();
        rt.render(64);
        got(&rx);
        // from beat 5.2: told sixteenth 20 (beat 5) and the 4.8 ticks since
        rt.beat = 5.2;
        rt.play();
        rt.render(4_800);
        let m = got(&rx);
        // (the tick on beat 5 itself, 4.8 to 5.2 and 4.8 in the 0.2 beat more - #1222)
        assert_eq!((m[0], m[1]), (0xF2, 0xFB), "{m:?}");
        assert_eq!(m.iter().filter(|m| **m == 0xF8).count(), 10, "{m:?}");
    }

    /// Plug-ins are told the bar and signature in force after a signature change (#1061).
    #[test]
    fn plug_ins_are_told_the_bar_after_a_signature_change() {
        let mut s = set(1);
        s.sig_changes = vec![crate::model::SigChange { beat: 16.0, num: 3, den: 4 }];
        s.fix();
        let mut rt = Rt::new_offline(&s, 48_000.0);
        rt.play();
        rt.locate(13.0);
        rt.render(64);
        assert_eq!(rt.last_bar, (4, 4, 3, 12.0));
        rt.locate(20.5);
        rt.render(64);
        assert_eq!(rt.last_bar, (3, 4, 5, 19.0));
    }

    /// A modulator moves a control around its automation, and two on one control add up; the
    /// mixer's volume and pan too (#1069).
    #[test]
    fn modulators_add_to_the_value_in_force() {
        let mut s = set(1);
        let util = s.device("stereo_utility").unwrap();
        let (uu, k) = (util.uid, util.info().unwrap().params.iter().position(|p| p.id == "balance").unwrap() as u8);
        // (LFOs held at a steady quarter: a square wave's high half at depth 25%, stopped there)
        let lfo = |s: &mut Song, to: (u64, u8)| {
            let mut d = s.device("mod_lfo").unwrap();
            d.set("shape", 4.0);
            d.set("sync", 0.0);
            d.set("rate", 0.02);
            d.set("depth", 25.0);
            d.mod_target = Some(to);
            d
        };
        let one = lfo(&mut s, (uu, k));
        let two = lfo(&mut s, (uu, k));
        let tu = s.tracks[0].uid;
        s.tracks[0].devices.extend([one, util]);
        s.fix();
        let bal = |s: &Song| {
            let mut rt = Rt::new_offline(s, 48_000.0);
            rt.play();
            rt.render(256);
            let tr = &rt.tracks[&tu];
            // (from -50..50 to 0..1)
            (tr.devs.iter().find(|d| d.uid == uu).unwrap().plugin.param("balance").unwrap() + 50.0) / 100.0
        };
        let single = bal(&s);
        let m = single - 0.5;
        assert!(m.abs() > 0.05, "the LFO moves it: {single}");
        s.tracks[0].auto.push(AutoLane { target: AutoTarget::Device { dev: uu, param: k }, points: vec![AutoPoint { beat: 0.0, value: 0.3, curve: 0.0 }], unlinked: 0.0 });
        assert!((bal(&s) - (0.3 + m)).abs() < 1e-3, "around the automation: {}", bal(&s));
        s.tracks[0].devices.insert(1, two);
        s.fix();
        assert!((bal(&s) - (0.3 + 2.0 * m)).abs() < 1e-3, "both: {}", bal(&s));
        // the mixer, around the value the lane or the fader gives
        let t = &s.tracks[0];
        assert_eq!(modulated(AutoTarget::Volume, t, -6.0, None), -6.0);
        assert!((modulated(AutoTarget::Volume, t, -20.0, Some(0.1)) - (-12.4)).abs() < 1e-3);
        assert!((modulated(AutoTarget::Pan, t, 0.5, Some(-0.25)) - 0.0).abs() < 1e-5);
    }

    /// Devices moved on a track: a keyed effect's key waits for what is before it now, though
    /// the track's latency is the same (#1057).
    #[test]
    fn a_moved_keyed_effect_gets_its_keys_wait_anew() {
        let mut s = set(2);
        let slow = s.device("color_limiter").unwrap();
        let mut comp = s.device("compressor").unwrap();
        comp.sidechain = Some(s.tracks[1].uid);
        let cu = comp.uid;
        s.tracks[0].devices.extend([slow, comp]);
        s.fix();
        let uid = s.tracks[0].uid;
        let mut rt = Rt::new_offline(&s, 48_000.0);
        rt.render(64);
        let lag = |rt: &Rt| rt.tracks[&uid].devs.iter().find(|d| d.uid == cu).unwrap().sc_lag;
        let before = lag(&rt);
        assert!(before > 0, "the limiter looks ahead");
        s.tracks[0].devices.swap(1, 2);
        rt.sync(&s);
        rt.render(64);
        assert_eq!(lag(&rt), 0, "nothing before it now");
        s.tracks[0].devices.swap(1, 2);
        rt.sync(&s);
        rt.render(64);
        assert_eq!(lag(&rt), before);
    }

    /// A cued track in a group with latency is heard on the cue output with the others, not
    /// before them (#1071).
    #[test]
    fn a_cued_track_in_a_group_waits_with_the_rest() {
        let mut s = Song::empty();
        s.tempo = 120.0;
        let click = crate::model::AudioData::new(48_000.0, vec![{
            let mut v = vec![0.0f32; 48_000];
            v[1_000] = 1.0;
            v
        }]);
        let mut c = clip("click", &[], 2.0);
        c.audio = Some(crate::model::AudioRef { path: "click.wav".into(), data: Some(Arc::new(click)) });
        for _ in 0..2 {
            let t = s.add_track(TrackKind::Audio, s.tracks.len());
            s.tracks[t].arrangement = vec![ArrClip::new(0.0, 2.0, c.clone())];
        }
        let g = s.group_tracks(&[0]).unwrap();
        let slow = s.device("color_limiter").unwrap();
        s.tracks[g].devices.push(slow);
        s.cue_mode = true;
        s.cue_out = 1;
        s.fix();
        let place = |s: &Song, ti: usize| {
            let mut s = s.clone();
            s.tracks[ti].solo = true;
            let mut rt = Rt::new_offline(&s, 48_000.0);
            rt.play();
            let mut out = vec![];
            for _ in 0..200 {
                rt.render(64);
                out.extend(rt.cue_out.iter().step_by(2).copied());
            }
            let k = (0..out.len()).max_by(|&a, &b| out[a].abs().total_cmp(&out[b].abs())).unwrap();
            assert!(out[k].abs() > 0.1, "track {ti} is cued");
            k
        };
        let member = (0..s.tracks.len()).find(|&t| s.tracks[t].group.is_some()).unwrap();
        let alone = (0..s.tracks.len()).find(|&t| s.tracks[t].group.is_none() && !s.tracks[t].is_group).unwrap();
        assert_eq!(place(&s, member), place(&s, alone));
    }
}

#[cfg(test)]
mod chase_tests {
    use super::*;

    fn long_note_clip() -> Clip {
        let mut c = Clip::midi("Pad", [200, 120, 80], 4.0);
        c.notes.push(Note { pitch: 60, start: 0.0, len: 4.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        c
    }

    #[test]
    fn a_long_note_sounds_when_playback_starts_inside_it() {
        let clip = long_note_clip();
        let (mut ev, mut held) = (vec![], vec![]);
        chase_notes(&clip, 0.0, (0.0, 0.0), 4.0, (1.5, 0, 0.0), 0.001, &mut ev, &mut held);
        assert_eq!(ev.len(), 1, "the sounding note is chased");
        assert!(ev[0].on && ev[0].pitch == 60 && ev[0].offset == 0);
        // it ends where it would have: 2.5 beats later
        assert_eq!(held[0].1, 2.5);
        // starting exactly on the note is left to the normal note start
        let (mut ev, mut held) = (vec![], vec![]);
        chase_notes(&clip, 0.0, (0.0, 0.0), 4.0, (0.0, 0, 0.0), 0.001, &mut ev, &mut held);
        assert!(ev.is_empty());
    }
}

#[cfg(test)]
mod export_range_tests {
    use super::*;

    /// A Set whose one note sounds from beat 0 to beat 16, on a synth.
    fn held_pad() -> Song {
        let mut s = Song::empty();
        let m = s.add_track(TrackKind::Midi, 0);
        let synth = s.device("subtractive_synth").unwrap();
        s.tracks[m].devices.push(synth);
        let mut c = Clip::midi("Pad", [0, 0, 0], 16.0);
        c.notes.push(Note { pitch: 60, start: 0.0, len: 16.0, vel: 110, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        s.tracks[m].arrangement.push(crate::model::ArrClip { start: 0.0, len: 16.0, clip: c, offset: 0.0, fade_in: 0.0, fade_out: 0.0, fade_in_from: 0.0, fade_out_to: 0.0, chase: false, chase_from: 0.0 });
        s.loop_start = 8.0;
        s.loop_len = 4.0;
        s.fix();
        s
    }

    /// Exporting the loop range plays a note that began before the loop and still sounds (#217).
    #[test]
    fn a_loop_export_chases_a_note_begun_before_it() {
        let s = held_pad();
        let dir = crate::test_dir::TestDir::new("export-loop");
        let p = dir.join("loop.wav");
        let o = ExportOpts { range: ExportRange::Loop, tail_secs: 0.0, ..Default::default() };
        let Exported { peak, .. } = export_with(&s, &p.to_string_lossy(), &o).unwrap();
        assert!(peak > -40.0, "the held note sounds in the loop's export: peak {peak} dB");
    }

    /// An export past its deadline stops with an error and leaves no file (#366).
    #[test]
    fn an_export_past_its_deadline_stops() {
        let s = held_pad();
        let dir = crate::test_dir::TestDir::new("export-late");
        let p = dir.join("late.wav");
        let r = export_by(&s, &p.to_string_lossy(), &ExportOpts::default(), Some(std::time::Instant::now()));
        assert!(r.is_err());
        assert!(!p.exists());
        assert!(export_by(&s, &p.to_string_lossy(), &ExportOpts::default(), None).is_ok());
    }
}

#[cfg(test)]
mod fade_tests {
    use super::fade_gain;

    #[test]
    fn fades_ramp_in_and_out_and_leave_the_middle_alone() {
        let f = (1.0, 2.0);
        assert_eq!(fade_gain(0.0, 0.0, 8.0, f, (0.0, 0.0)), 0.0);
        assert!((fade_gain(0.5, 0.0, 8.0, f, (0.0, 0.0)) - 0.5).abs() < 1e-6);
        assert_eq!(fade_gain(4.0, 0.0, 8.0, f, (0.0, 0.0)), 1.0);
        assert!((fade_gain(7.0, 0.0, 8.0, f, (0.0, 0.0)) - 0.5).abs() < 1e-6);
        assert_eq!(fade_gain(3.0, 0.0, 8.0, (0.0, 0.0), (0.0, 0.0)), 1.0);
    }

    /// A clip cut anywhere - inside a fade, past it, twice - plays at exactly the level the
    /// whole clip did at every moment: no dip at the cut, no jump.
    #[test]
    fn a_cut_through_a_fade_changes_nothing() {
        use crate::model::{ArrClip, Clip};
        let mut whole = ArrClip::new(0.0, 8.0, Clip::midi("c", [0, 0, 0], 8.0));
        whole.fade_in = 3.0;
        whole.fade_out = 5.0;
        let gain = |a: &ArrClip, t: f64| {
            let (f, l) = a.fades();
            fade_gain(t, a.start, a.start + a.len, f, l)
        };
        for cuts in [vec![1.0], vec![4.0], vec![6.5], vec![1.0, 2.0], vec![2.0, 7.0]] {
            let mut pieces = vec![whole.clone()];
            for at in cuts.iter().copied() {
                crate::model::split_clips_at(&mut pieces, at);
            }
            for k in 0..=80 {
                let t = k as f64 * 0.1;
                let p = pieces.iter().rev().find(|p| t >= p.start - 1e-12).unwrap();
                assert!((gain(p, t) - gain(&whole, t)).abs() < 1e-5, "cut at {cuts:?}, t {t}: {} vs {}", gain(p, t), gain(&whole, t));
            }
        }
    }
}

#[cfg(test)]
mod render_track_tests {
    use crate::dsp_common::test_util::louder;
    #[test]
    fn a_track_renders_on_its_own_with_sound() {
        let song = crate::model::demo_song();
        // the first track with arrangement clips
        let ti = song.tracks.iter().position(|t| !t.arrangement.is_empty()).expect("a track with clips");
        let (data, beats) = super::render_track(&song, ti, 22050).expect("rendered");
        assert!(beats > 0.0);
        assert_eq!(data.len() % 2, 0);
        let peak = data.iter().fold(0.0f32, louder);
        assert!(peak > 1e-3, "the rendered track is silent");
        assert!(data.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn an_lfo_moves_the_control_it_is_mapped_to() {
        use crate::model::Device;
        // the shapes: a sine starts at 0, a square flips half-way, a saw rises
        assert!(crate::fx4::lfo_shape(0, 0.0).abs() < 1e-6);
        assert_eq!((crate::fx4::lfo_shape(4, 0.25), crate::fx4::lfo_shape(4, 0.75)), (1.0, -1.0));
        assert!(crate::fx4::lfo_shape(2, 0.1) < crate::fx4::lfo_shape(2, 0.9));
        assert_eq!(crate::fx4::lfo_shape(5, 3.2), crate::fx4::lfo_shape(5, 3.7), "Random holds for a cycle");
        // a track with an LFO (square, one bar, synced) mapped to a Utility's Gain after it:
        // the first half of each bar is much louder than the second
        let mut song = crate::model::demo_song();
        let ti = song.tracks.iter().position(|t| !t.arrangement.is_empty() && t.devices.iter().any(|d| d.is_instrument())).unwrap();
        let mut ut = Device::new(9001, "stereo_utility").unwrap();
        ut.params[0] = 0.0;
        let mut lfo = Device::new(9002, "mod_lfo").unwrap();
        lfo.set("shape", 4.0);
        lfo.set("sync", 1.0);
        lfo.set("sync_rate", 11.0);
        lfo.set("depth", 40.0);
        lfo.mod_target = Some((9001, 0));
        song.tracks[ti].devices.push(lfo);
        song.tracks[ti].devices.push(ut);
        song.tracks[ti].arrangement.retain(|a| a.start < 4.0);
        let sr = 22050u32;
        let (data, _) = super::render_track(&song, ti, sr).unwrap();
        let frames_per_beat = (sr as f64 * 60.0 / song.tempo) as usize;
        let rms = |a: usize, b: usize| {
            let s: f32 = data[a * 2..b * 2].iter().map(|v| v * v).sum();
            (s / ((b - a) * 2).max(1) as f32).sqrt()
        };
        let first = rms(0, 2 * frames_per_beat);
        let second = rms(2 * frames_per_beat, 4 * frames_per_beat);
        assert!(first > second * 5.0, "first half {first}, second half {second}");
    }

    /// The LFO's Width moves where the wave turns (a sine peaks earlier with a narrow width,
    /// a square's high part gets shorter), Jitter roughens it, Steps cuts it into levels and
    /// Offset lifts it.
    #[test]
    fn the_lfo_width_jitter_steps_and_offset_shape_it() {
        use crate::fx4::lfo_wave;
        let peak_at = |w: f32| (0..1000).max_by(|a, b| lfo_wave(0, *a as f64 / 1000.0, w, 0.0, 0.0, 0.0).total_cmp(&lfo_wave(0, *b as f64 / 1000.0, w, 0.0, 0.0, 0.0))).unwrap();
        assert!(peak_at(20.0) < peak_at(50.0) && peak_at(50.0) < peak_at(80.0));
        let high = |w: f32| (0..1000).filter(|k| lfo_wave(4, *k as f64 / 1000.0, w, 0.0, 0.0, 0.0) > 0.0).count();
        assert!(high(20.0) < high(50.0) && high(50.0) < high(80.0), "the square's duty follows Width");
        let rough = (0..200).filter(|k| (lfo_wave(0, *k as f64 / 200.0, 50.0, 60.0, 0.0, 0.0) - lfo_wave(0, *k as f64 / 200.0, 50.0, 0.0, 0.0, 0.0)).abs() > 0.05).count();
        assert!(rough > 20, "Jitter adds noise");
        let levels: std::collections::BTreeSet<i32> = (0..400).map(|k| (lfo_wave(0, k as f64 / 400.0, 50.0, 0.0, 4.0, 0.0) * 1000.0).round() as i32).collect();
        assert!(levels.len() <= 4, "four steps: {levels:?}");
        assert!(lfo_wave(0, 0.0, 50.0, 0.0, 0.0, 30.0) > 0.25, "Offset lifts it");
        // the new shapes stay in range
        for shape in [6, 7] {
            assert!((0..500).all(|k| lfo_wave(shape, k as f64 / 50.0, 50.0, 0.0, 0.0, 0.0).abs() <= 1.0));
        }
    }

    /// The LFO holds still while the song is stopped (it swung on before, moving its control
    /// with nothing playing) and swings with Run When Stopped on, or while playing.
    #[test]
    fn the_lfo_holds_while_stopped_unless_told_to_run() {
        use crate::model::Device;
        let out = |free: bool, playing: bool| -> Vec<f32> {
            let mut song = crate::model::Song::empty();
            let ti = song.add_track(crate::model::TrackKind::Midi, 0);
            song.fix();
            let mut lfo = Device::new(9102, "mod_lfo").unwrap();
            lfo.set("sync", 0.0);
            lfo.set("rate", 5.0);
            lfo.set("free_run", if free { 1.0 } else { 0.0 });
            song.tracks[ti].devices.push(lfo);
            let uid = song.tracks[ti].uid;
            let mut rt = super::Rt::new_offline(&song, 48000.0);
            rt.sync(&song);
            rt.playing = playing;
            (0..8)
                .map(|_| {
                    rt.render(2400);
                    rt.probe(uid, 9102).map(|p| p.modv).unwrap_or(0.0)
                })
                .collect()
        };
        let moves = |v: &[f32]| v.windows(2).any(|w| (w[0] - w[1]).abs() > 1e-3);
        assert!(!moves(&out(false, false)), "stopped: it holds");
        assert!(moves(&out(true, false)), "Run When Stopped: it swings");
        assert!(moves(&out(false, true)), "playing: it swings");
    }

    #[test]
    fn an_armed_audio_track_hears_and_records_the_input() {
        use std::sync::Arc;
        let mut song = crate::model::Song::empty();
        let ti = song.add_track(crate::model::TrackKind::Audio, 0);
        song.fix();
        song.tracks[ti].arm = true;
        song.tracks[ti].monitor = 0;
        let uid = song.tracks[ti].uid;
        let mut rt = super::Rt::new_offline(&song, 48000.0);
        rt.sync(&song);
        // a steady input: 0.25 on the left, -0.25 on the right
        let fifo = Arc::new(super::InputRing::from_frames(&[[0.25f32, -0.25]; 4096]));
        rt.input_fifo = Some(fifo);
        rt.playing = true;
        rt.rec_on = true;
        rt.render(1024);
        let take = rt.takes.get(&uid).expect("a take");
        assert_eq!(take.1.len(), 1024 * 2);
        let first = &take.1.chunks[0];
        assert!((first[0] - 0.25).abs() < 1e-6 && (first[1] + 0.25).abs() < 1e-6);
        // and it is heard (Monitor In)
        assert!(rt.out.iter().any(|v| v.abs() > 0.05), "the input is heard");
        // a session slot take records with Record off, and nothing records once both are off
        rt.takes.clear();
        rt.rec_on = false;
        rt.slot_rec.insert(uid, 2);
        rt.render(512);
        assert_eq!(rt.takes.get(&uid).map(|t| t.1.len()), Some(512 * 2));
        rt.slot_rec.clear();
        rt.takes.clear();
        rt.render(512);
        assert!(rt.takes.is_empty());
        // a slot take armed mid-bar waits for the launch quantization step
        if song.quant > 0.0 {
            rt.begin_slot_rec(uid, 2, false);
            assert!(rt.slot_rec_from[&uid] > rt.clock);
            rt.render(512);
            assert!(rt.takes.is_empty(), "nothing before the step");
        }
        // and starts on the frame the step falls on
        let bpf = song.tempo / 60.0 / 48000.0;
        rt.slot_rec.insert(uid, 2);
        rt.slot_rec_from.insert(uid, rt.clock + 100.5 * bpf);
        rt.render(512);
        let got = rt.takes.get(&uid).map(|t| t.1.len() / 2).unwrap_or(0);
        assert!((410..=412).contains(&got), "{got} frames");
        rt.slot_rec.clear();
        rt.takes.clear();
        // the single-channel choices put one input channel on both sides
        let inp = vec![vec![0.5f32; 4], vec![-0.5f32; 4]];
        assert_eq!(super::input_channels(&inp, 2, 4)[0][0], -0.5);
        assert_eq!(super::input_channels(&inp, 1, 4)[1][0], 0.5);
    }

    #[test]
    fn a_modulator_maps_several_controls_and_the_mixer() {
        use crate::model::Device;
        let mut lfo = Device::new(1, "mod_lfo").unwrap();
        lfo.toggle_mod_target((5, 0));
        lfo.toggle_mod_target((5, 2));
        lfo.toggle_mod_target((7, 1));
        assert_eq!(lfo.mod_targets(), vec![(5, 0), (5, 2), (7, 1)]);
        lfo.toggle_mod_target((5, 0));
        assert_eq!(lfo.mod_targets(), vec![(5, 2), (7, 1)], "unmapping the first keeps the rest");
        // an LFO on the track's own volume: loud and quiet halves of the bar
        let mut song = crate::model::demo_song();
        let ti = song.tracks.iter().position(|t| !t.arrangement.is_empty() && t.devices.iter().any(|d| d.is_instrument())).unwrap();
        let tuid = song.tracks[ti].uid;
        let mut m = Device::new(9003, "mod_lfo").unwrap();
        m.set("shape", 4.0);
        m.set("sync", 1.0);
        m.set("sync_rate", 11.0);
        m.set("depth", 60.0);
        m.toggle_mod_target((tuid, 0));
        song.tracks[ti].devices.insert(0, m);
        song.tracks[ti].arrangement.retain(|a| a.start < 4.0);
        // render_track sets the track to 0 dB; the mapped volume swings around that
        let sr = 22050u32;
        let (data, _) = super::render_track(&song, ti, sr).unwrap();
        let fpb = (sr as f64 * 60.0 / song.tempo) as usize;
        let rms = |a: usize, b: usize| (data[a * 2..b * 2].iter().map(|v| v * v).sum::<f32>() / ((b - a) * 2) as f32).sqrt();
        let (first, second) = (rms(0, 2 * fpb), rms(2 * fpb, 4 * fpb));
        assert!(first > second * 5.0, "first half {first}, second half {second}");
    }

    #[test]
    fn a_clip_volume_envelope_shapes_the_clip() {
        let mut song = crate::model::demo_song();
        let (ti, s) = song
            .tracks
            .iter()
            .enumerate()
            .find_map(|(ti, t)| t.slots.iter().position(|c| c.as_ref().is_some_and(|c| !c.notes.is_empty())).map(|s| (ti, s)))
            .expect("a session clip");
        let sr = 22050;
        let peak = |d: &[f32]| d.iter().fold(0.0f32, louder);
        let loud = peak(&super::render_session_clip(&song, ti, s, sr).unwrap().0);
        // Clip Volume drawn at 0% all the way: the clip is silent; 100% leaves it as it was
        let c = song.tracks[ti].slots[s].as_mut().unwrap();
        c.envelopes = vec![crate::model::AutoLane { target: crate::model::AutoTarget::Volume, points: vec![crate::model::AutoPoint { beat: 0.0, value: 0.0, curve: 0.0 }], unlinked: 0.0 }];
        let quiet = peak(&super::render_session_clip(&song, ti, s, sr).unwrap().0);
        assert!(loud > 1e-3 && quiet < loud * 0.01, "loud {loud}, quiet {quiet}");
        // and the clip-local position wraps for looping clips
        let mut lc = crate::model::Clip::midi("x", [0, 0, 0], 4.0);
        lc.looping = true;
        assert!((super::clip_local(&lc, 9.5) - 1.5).abs() < 1e-12);
    }

    /// The render of a track leaves out what the mixer does again when the audio plays there:
    /// the crossfader, Split Stereo Pan and the returns, sent to by a lane or a clip envelope -
    /// and a soloed return doesn't silence it (#1048, #1049, #1122, #1123).
    #[test]
    fn a_track_render_leaves_the_mixer_out() {
        use crate::model::{ArrClip, AutoLane, AutoPoint, AutoTarget, TrackKind};
        let mut song = crate::model::demo_song();
        let ti = song.tracks.iter().position(|t| t.kind == TrackKind::Midi && !t.arrangement.is_empty()).unwrap_or_else(|| {
            let ti = song.tracks.iter().position(|t| t.slots.iter().any(|c| c.as_ref().is_some_and(|c| !c.notes.is_empty()))).unwrap();
            let c = song.tracks[ti].slots.iter().flatten().find(|c| !c.notes.is_empty()).unwrap().clone();
            song.tracks[ti].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
            ti
        });
        for t in &mut song.tracks {
            t.sends.iter_mut().for_each(|v| *v = 0.0);
        }
        let sr = 22050;
        let (plain, _) = super::render_track(&song, ti, sr).unwrap();
        assert!(plain.iter().any(|v| v.abs() > 1e-3));
        let flat = |target, value| AutoLane { target, points: vec![AutoPoint { beat: 0.0, value, curve: 0.0 }], unlinked: 0.0 };
        let same = |what: &str, change: &dyn Fn(&mut crate::model::Song)| {
            let mut s = song.clone();
            change(&mut s);
            let (got, _) = super::render_track(&s, ti, sr).unwrap();
            let diff = crate::engine::worst_difference(&plain, &got);
            assert!(got.len() == plain.len() && diff < 1e-5, "{what}: {diff}");
        };
        same("crossfader", &|s| s.tracks[ti].xfade = 1);
        same("split pan", &|s| (s.tracks[ti].split_pan, s.tracks[ti].pan_l, s.tracks[ti].pan_r) = (true, -1.0, -1.0));
        same("a Send lane", &|s| s.tracks[ti].auto.push(flat(AutoTarget::Send(0), 1.0)));
        same("a clip's Send envelope", &|s| s.tracks[ti].arrangement.iter_mut().for_each(|a| a.clip.envelopes.push(flat(AutoTarget::Send(0), 1.0))));
        same("a soloed return", &|s| s.returns[0].solo = true);
    }

    /// A session clip whose loop doesn't start at its beginning renders its first pass and then
    /// one real loop pass: played with the loop where `session_loop` says, it is the clip
    /// (#1050).
    #[test]
    fn a_loop_inside_the_clip_renders_as_it_plays() {
        use crate::model::{Clip, TrackKind};
        let mut song = crate::model::Song::empty();
        song.tempo = 120.0;
        let ti = song.add_track(TrackKind::Audio, 0);
        // eight beats, each at a level of its own
        let sr = 48_000usize;
        let beat = sr / 2;
        let data = crate::model::AudioData::new(sr as f32, vec![(0..beat * 8).map(|i| 0.1 * (1 + i / beat) as f32).collect()]);
        let mut c = Clip::midi("steps", [0, 0, 0], 8.0);
        c.audio = Some(crate::model::AudioRef { path: "steps.wav".into(), data: Some(std::sync::Arc::new(data)) });
        c.looping = true;
        (c.start_marker, c.loop_start) = (2.0, 2.0);
        let levels = |d: &[f32]| (0..d.len() / 2 / beat).map(|b| (d[(b * beat + beat / 2) * 2] * 10.0 / 0.1 / 10.0).round() as i32).collect::<Vec<_>>();
        let mut render = |c: &Clip| {
            song.tracks[ti].slots[0] = Some(c.clone());
            let (d, beats) = super::render_session_clip(&song, ti, 0, sr as u32).unwrap();
            (levels(&d), beats)
        };
        // (levels relative to the first beat's of the plain clip)
        let mut whole = c.clone();
        (whole.start_marker, whole.loop_start) = (0.0, 0.0);
        let (w, beats) = render(&whole);
        assert_eq!((w.len(), beats), (8, 8.0));
        let (got, beats) = render(&c);
        assert_eq!((got.as_slice(), beats), (&w[2..], 6.0), "the loop alone");
        assert_eq!(super::session_loop(&c), (0.0, 6.0));
        (c.start_marker, c.loop_start) = (1.0, 5.0);
        let (got, beats) = render(&c);
        assert_eq!(super::session_loop(&c), (7.0, 3.0));
        let want: Vec<i32> = w[1..].iter().chain(&w[5..]).copied().collect();
        assert_eq!((got, beats), (want, 10.0), "from the start marker, then the loop");
    }

    /// An export's fade-out on Main stays down through the tail (#1047), its synced modulators
    /// start where the range does (#1063), and the crossfader stands where it is said to (#1064).
    #[test]
    fn an_export_follows_the_mixer_to_its_end() {
        use super::{ExportOpts, ExportRange};
        use crate::model::{ArrClip, AutoLane, AutoPoint, AutoTarget, Clip, TrackKind};
        let dir = crate::test_dir::TestDir::new("export-1047");
        let sr = 48_000usize;
        let mut song = crate::model::Song::empty();
        song.tempo = 120.0;
        let ti = song.add_track(TrackKind::Audio, 0);
        let mut c = Clip::midi("tone", [0, 0, 0], 8.0);
        c.audio = Some(crate::model::AudioRef { path: "tone.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(sr as f32, vec![(0..sr * 4).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()]))) });
        c.looping = false;
        song.tracks[ti].arrangement = vec![ArrClip::new(0.0, 8.0, c)];
        song.tracks[ti].sends[0] = 1.0;
        song.fix();
        let run = |s: &crate::model::Song, o: ExportOpts| {
            let p = dir.join("x.wav").to_string_lossy().to_string();
            super::export_with(s, &p, &ExportOpts { sr: sr as u32, bits: 32, ..o }).unwrap();
            crate::model::load_audio(&p).unwrap()
        };
        let peak = |a: &crate::model::AudioData, from: usize, to: usize| a.ch()[0][from.min(a.ch()[0].len())..to.min(a.ch()[0].len())].iter().fold(0.0f32, louder);
        let plain = run(&song, ExportOpts::default());
        assert!(peak(&plain, sr * 4 + sr / 10, sr * 5) > 1e-3, "the reverb rings on after the end");
        let mut faded = song.clone();
        faded.master.auto.push(AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 0.0, value: 0.92, curve: 0.0 }, AutoPoint { beat: 8.0, value: 0.0, curve: 0.0 }], unlinked: 0.0 });
        let a = run(&faded, ExportOpts::default());
        assert!(peak(&a, sr * 4 + sr / 10, sr * 6) < 1e-3, "no burst after the fade: {}", peak(&a, sr * 4, sr * 6));
        // the crossfader
        let mut x = song.clone();
        x.tracks[ti].xfade = 2;
        let (at_a, at_b) = (run(&x, ExportOpts { xfader: 0.0, ..Default::default() }), run(&x, ExportOpts { xfader: 1.0, ..Default::default() }));
        assert!(peak(&at_a, 0, sr) < 1e-3 && peak(&at_b, sr / 2, sr) > 0.3, "{} {}", peak(&at_a, 0, sr), peak(&at_b, sr / 2, sr));
        // a synced LFO moving the track's volume control: the range's export is the whole's part
        let mut l = song.clone();
        l.tracks[ti].sends[0] = 0.0;
        for k in ["mod_lfo", "stereo_utility"] {
            let d = l.device(k).unwrap();
            l.tracks[ti].devices.push(d);
        }
        let util = l.tracks[ti].devices[1].uid;
        let gain = l.tracks[ti].devices[1].info().unwrap().params.iter().position(|p| p.id == "gain").expect("a gain") as u8;
        l.tracks[ti].devices[0].mod_target = Some((util, gain));
        let sync = l.tracks[ti].devices[0].info().unwrap().params.iter().map(|p| p.id).collect::<Vec<_>>();
        assert!(sync.contains(&"sync"), "{sync:?}");
        l.tracks[ti].devices[0].set("sync", 1.0);
        // (a turn every 4 beats: the range starts off its cycle)
        l.tracks[ti].devices[0].set("sync_rate", 11.0);
        assert_eq!(crate::fx::Bars::default().sync(11.0), (4.0, 0.0));
        l.fix();
        (l.loop_start, l.loop_len) = (3.0, 4.0);
        let whole = run(&l, ExportOpts::default());
        let part = run(&l, ExportOpts { range: ExportRange::Loop, ..Default::default() });
        let from = sr * 3 / 2;
        let (mut diff, mut most) = (0.0f32, 0.0f32);
        for i in sr / 10..sr {
            diff = diff.max((whole.ch()[0][from + i] - part.ch()[0][i]).abs());
            most = most.max(whole.ch()[0][from + i].abs());
        }
        assert!(most > 0.01 && diff < most * 0.05, "the same sweep: off by {diff} of {most}");
    }

    #[test]
    fn a_looping_session_clip_renders_one_loop_long() {
        let song = crate::model::demo_song();
        let (ti, s) = song
            .tracks
            .iter()
            .enumerate()
            .find_map(|(ti, t)| t.slots.iter().position(|c| c.as_ref().is_some_and(|c| c.looping && !c.notes.is_empty())).map(|s| (ti, s)))
            .expect("a looping session clip");
        let len = song.tracks[ti].slots[s].as_ref().unwrap().length;
        let sr = 22050;
        let (data, beats) = super::render_session_clip(&song, ti, s, sr).expect("rendered");
        assert!((beats - len).abs() < 1e-9, "one loop long");
        let frames = (len * 60.0 / song.tempo * sr as f64).round() as usize;
        assert_eq!(data.len(), frames * 2);
        assert!(data.iter().fold(0.0f32, louder) > 1e-3, "it has sound");
    }
}

#[cfg(test)]
mod track_delay_tests {
    use super::*;
    use crate::dsp_common::test_util::louder;

    #[test]
    fn track_delay_moves_the_sound_later_by_its_samples() {
        let mut tr = TrackRt::new();
        // an impulse in the first block comes out 100 samples later, across blocks
        let mut got = vec![];
        for block in 0..3 {
            for c in 0..2 {
                for v in tr.buf[c].iter_mut() {
                    *v = 0.0;
                }
            }
            if block == 0 {
                tr.buf[0][10] = 1.0;
                tr.buf[1][10] = 0.5;
            }
            track_delay(&mut tr, 100, 64);
            got.extend((0..64).map(|i| (tr.buf[0][i], tr.buf[1][i])));
        }
        let at = got.iter().position(|v| v.0 > 0.5).unwrap();
        assert_eq!(at, 110);
        assert_eq!(got[110].1, 0.5);
        // no delay: nothing held back
        let mut tr = TrackRt::new();
        tr.buf[0][3] = 1.0;
        track_delay(&mut tr, 0, 64);
        assert_eq!(tr.buf[0][3], 1.0);
    }

    #[test]
    fn delay_compensation_lines_up_groups_sends_and_returns() {
        let mut s = Song::empty();
        for _ in 0..4 {
            s.add_track(TrackKind::Audio, 0);
        }
        // track 1 plays through group 2
        s.tracks[2].is_group = true;
        s.tracks[1].group = Some(s.tracks[2].uid);
        let plan = crate::model::routing_plan(&s);
        assert_eq!(plan.audio_to[1], Some(2));
        // hold-ups: track 0 1024, group 1024, return B 512, Main 100
        let p = pdc_compute(&s, &plan, plan.is_plain(), &[1024, 0, 1024, 0], &[0, 512], 100, &[], &[], &[]);
        // everything reaches Main at 1024: track 3 waits it all, the group's member nothing
        assert_eq!(p.wait, vec![0, 0, 0, 1024]);
        // the member's sends leave before the group's devices: they wait for them
        assert_eq!(p.send, vec![0, 1024, 0, 0]);
        // the returns line up with the slowest; the tracks' sum waits for it
        assert_eq!(p.ret, vec![512, 0]);
        assert_eq!(p.before_returns, 512);
        assert_eq!(p.total, 1024 + 512 + 100);
        assert_eq!(p.pre, vec![0, 0, 0, 0], "a group has no sound of its own to hold");
        // when each one's sound is at its fader: the member's before the group's devices
        assert_eq!((p.fader, p.ret_fader), (vec![1024, 0, 1024, 1024], vec![1024 + 512; 2]));
    }

    #[test]
    fn delay_compensation_lines_up_audio_to_and_audio_from() {
        let s = {
            let mut s = Song::empty();
            for _ in 0..3 {
                s.add_track(TrackKind::Audio, 0);
            }
            s
        };
        // track 0 (300) goes to track 1 (50), which has clips of its own; track 2 takes its
        // audio from track 0
        let plan = crate::model::RoutePlan {
            order: vec![0, 1, 2],
            audio_to: vec![Some(1), None, None],
            audio_from: vec![None, None, Some(crate::model::AudioSrc::Track(0))],
            midi_to: vec![None; 3],
            midi_from: vec![None; 3],
        };
        let p = pdc_compute(&s, &plan, false, &[300, 50, 0], &[], 0, &[], &[], &[]);
        // track 1's own sound waits for track 0 to arrive; so does what track 2 hears
        assert_eq!(p.pre, vec![0, 300, 300]);
        assert_eq!(p.tap, vec![0, 0, 0]);
        // both reach Main at 350
        assert_eq!(p.wait, vec![0, 0, 50]);
        assert_eq!(p.send, vec![50, 0, 0]);
        assert_eq!(p.total, 350);
    }

    /// The moment a channel first gets loud in an offline render of the arrangement.
    fn onset(s: &Song, ch: usize) -> usize {
        let mut rt = Rt::new_offline(s, 48_000.0);
        rt.back_to_arrangement();
        rt.sync(s);
        rt.beat = 0.0;
        rt.playing = true;
        let mut out = vec![];
        for _ in 0..80 {
            rt.render(1024);
            out.extend_from_slice(&rt.out[..2048]);
        }
        (0..out.len() / 2).find(|&i| out[i * 2 + ch].abs() > 0.02).unwrap_or(usize::MAX)
    }

    #[test]
    fn delay_compensation_makes_everything_play_at_once() {
        // two tracks play the same hit at beat 1, one hard left, one hard right; the left one
        // goes through a Spectral Blur (all dry: the sound held back 1024 samples, unchanged)
        let mut s = Song::empty();
        for _ in 0..2 {
            s.add_track(TrackKind::Midi, 0);
        }
        let mut c = Clip::midi("Hit", [200, 120, 80], 4.0);
        c.notes.push(Note { pitch: 60, start: 1.0, len: 0.5, vel: 120, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        for (k, pan) in [(0, -1.0), (1, 1.0)] {
            let kick = s.device("kick_synth").unwrap();
            let t = &mut s.tracks[k];
            t.devices.push(kick);
            t.pan = pan;
            t.arrangement = vec![ArrClip::new(0.0, 4.0, c.clone())];
        }
        let mut blur = s.device("spectral_blur").unwrap();
        blur.set("mix", 0.0);
        s.tracks[0].devices.push(blur);
        s.delay_comp = false;
        let (l, r) = (onset(&s, 0), onset(&s, 1));
        assert!(l > r + 900, "without it the left is late: {l} {r}");
        s.delay_comp = true;
        let (l, r) = (onset(&s, 0), onset(&s, 1));
        assert!(l.abs_diff(r) <= 2, "with it both start together: {l} {r}");
        // and a render starts on time: the hit is where it is without any hold-up
        let mut plain = s.clone();
        plain.tracks[0].devices.pop();
        let at = |s: &Song| {
            let dir = crate::test_dir::TestDir::new("ac-pdc");
            let path = dir.join("x.wav");
            export_with(s, path.to_str().unwrap(), &ExportOpts { sr: 48_000, bits: 32, tail_secs: 0.5, ..Default::default() }).unwrap();
            let r = hound::WavReader::open(&path).unwrap();
            let v: Vec<f32> = r.into_samples::<f32>().map(|x| x.unwrap()).collect();
            (0..v.len() / 2).find(|&i| v[i * 2 + 1].abs() > 0.02).unwrap()
        };
        assert!(at(&s).abs_diff(at(&plain)) <= 2, "{} {}", at(&s), at(&plain));
    }

    /// The Sets the next tests play: a hit at `at` on every track - 0 plays `early` ms sooner, 1
    /// not, 2 is inside group 3 (which plays `group` ms sooner), 4 is sent to a return only, 5 goes
    /// to 6 by Audio To - all but `heard` silent.
    fn with_an_early_track(early: f32, group: f32, at: f64, heard: usize) -> Song {
        let mut s = Song::empty();
        for k in 0..7 {
            s.add_track(if k == 3 || k == 6 { TrackKind::Audio } else { TrackKind::Midi }, k);
        }
        if s.returns.is_empty() {
            s.add_return();
        }
        s.returns.iter_mut().for_each(|r| r.devices.clear());
        // (a group hears its tracks, as one made with Group Tracks does)
        s.tracks[3].is_group = true;
        s.tracks[2].group = Some(s.tracks[3].uid);
        (s.tracks[3].monitor, s.tracks[6].monitor) = (0, 0);
        s.fix();
        s.tracks[5].output = crate::model::track_tag(6, &s.tracks[6]);
        let mut c = Clip::midi("Hit", [200, 120, 80], 8.0);
        c.notes.push(Note { pitch: 60, start: at, len: 0.5, vel: 120, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        for k in [0, 1, 2, 4, 5] {
            let kick = s.device("kick_synth").unwrap();
            s.tracks[k].devices = vec![kick];
            s.tracks[k].arrangement = if k == heard { vec![ArrClip::new(0.0, 8.0, c.clone())] } else { vec![] };
        }
        s.returns.iter_mut().for_each(|r| r.send_pre = true);
        s.tracks[4].volume_db = -70.0;
        s.tracks[4].sends = vec![1.0; s.returns.len()];
        (s.tracks[0].delay_ms, s.tracks[3].delay_ms) = (-early, -group);
        s.fix();
        s
    }

    /// With a track that plays sooner (a negative Track Delay) everything else is still in time with
    /// everything else, whatever way it takes: straight to Main, through a group, a return or
    /// another track; and a group that plays sooner has its track do so, its sends not twice
    /// (#1505).
    #[test]
    fn an_early_track_keeps_the_others_together() {
        for comp in [true, false] {
            let hit = |early: f32, group: f32, heard: usize| {
                let mut s = with_an_early_track(early, group, 1.0, heard);
                s.delay_comp = comp;
                onset(&s, 0).min(onset(&s, 1)) as i64
            };
            let near = |a: i64, b: i64| (a - b).abs() <= 2;
            let plain = hit(0.0, 0.0, 1);
            assert!(plain < 40_000, "it is heard: {plain}");
            for heard in [0, 2, 4, 5] {
                assert!(near(hit(0.0, 0.0, heard), plain), "track {heard}, no Track Delay: {} for {plain}", hit(0.0, 0.0, heard));
            }
            // 50 ms: 2,400 samples
            assert!(near(hit(50.0, 0.0, 0), plain), "the early one plays at once");
            for heard in [1, 2, 4, 5] {
                let got = hit(50.0, 0.0, heard);
                assert!(near(got, plain + 2_400), "track {heard}: {got}, not {}", plain + 2_400);
            }
            // the group 30 ms sooner than what is beside it
            assert!(near(hit(0.0, 30.0, 2), plain) && near(hit(0.0, 30.0, 1), plain + 1_440), "the group's track is 30 ms early");
            // an early track inside an early group: both
            let mut s = with_an_early_track(0.0, 30.0, 1.0, 2);
            (s.tracks[2].delay_ms, s.delay_comp) = (-20.0, comp);
            assert!(near(onset(&s, 0) as i64, plain));
            s.tracks[2].arrangement = vec![];
            s.tracks[1].arrangement = with_an_early_track(0.0, 0.0, 1.0, 1).tracks[1].arrangement.clone();
            assert!(near(onset(&s, 0) as i64, plain + 2_400), "50 ms before the others: {}", onset(&s, 0));
            // a compressor on the group, keyed by a track outside it: the group's sound is late by its
            // early track's 20 ms, and so is the key
            let mut keyed = s.device("compressor").unwrap();
            keyed.sidechain = Some(s.tracks[1].uid);
            s.tracks[3].devices = vec![keyed];
            let mut rt = Rt::new_offline(&s, 48_000.0);
            rt.render(64);
            assert_eq!(rt.tracks[&s.tracks[3].uid].devs[0].sc_lag, 960, "Delay Compensation {comp}");
        }
    }

    /// The click waits for a track that plays sooner as the other tracks do (#1506).
    #[test]
    fn the_click_waits_for_an_early_track() {
        let s = with_an_early_track(100.0, 0.0, 1.0, 1);
        let first = |s: &Song, click: bool| {
            let mut rt = Rt::new(s, 48_000.0);
            rt.metronome = click;
            rt.click_div = 1.0;
            rt.back_to_arrangement();
            rt.beat = 0.5;
            rt.playing = true;
            let mut out = vec![];
            for _ in 0..600 {
                rt.render(64);
                out.extend_from_slice(&rt.out[..128]);
            }
            out.chunks(2).position(|f| f[0].abs() > 0.02).expect("something is heard")
        };
        let mut silent = s.clone();
        silent.tracks[1].arrangement = vec![];
        // (half a beat at the Set's tempo, and 100 ms)
        let want = (0.5 * 60.0 / s.tempo * 48_000.0) as usize + 4_800;
        let (hit, click) = (first(&s, false), first(&silent, true));
        assert!(hit.abs_diff(want) < 120, "the track: {hit}, not {want}");
        assert!(click.abs_diff(want) < 120, "the click: {click}, not {want}");
    }

    /// An export, in stereo and in 5.1, and a stem of a Set with a track that plays sooner start on
    /// their first beat and keep their last one (#1507).
    #[test]
    fn an_export_starts_on_its_first_beat_with_an_early_track() {
        let dir = crate::test_dir::TestDir::new("early-export");
        let onset_of = |s: &Song, name: &str| {
            let path = dir.join(name);
            export_with(s, path.to_str().unwrap(), &ExportOpts { sr: 48_000, bits: 32, tail_secs: 0.0, range: ExportRange::Loop, ..Default::default() }).unwrap();
            let r = hound::WavReader::open(&path).unwrap();
            let ch = r.spec().channels as usize;
            let v: Vec<f32> = r.into_samples::<f32>().map(|x| x.unwrap()).collect();
            v.chunks(ch).position(|f| f.iter().any(|x| x.abs() > 0.02)).map(|at| (at, v.len() / ch))
        };
        for surround in [false, true] {
            // (the hit at the range's start, and one so near its end that 200 ms late is past it)
            for at in [1.0, 4.75] {
                let of = |early: f32| {
                    let mut s = with_an_early_track(early, 0.0, at, 1);
                    s.surround = surround;
                    (s.loop_start, s.loop_len) = (1.0, 4.0);
                    s
                };
                let (plain, early) = (of(0.0), of(200.0));
                let (a, b) = (onset_of(&plain, "a.wav").expect("a hit"), onset_of(&early, "b.wav"));
                assert!(b.is_some_and(|b| b.0.abs_diff(a.0) <= 2 && b.1 == a.1), "5.1: {surround}, the hit at {at}: {b:?}, not {a:?}");
                let stem = |s: &Song| onset_of(&stem_song(s, 1), "stem.wav");
                assert!(stem(&early).is_some_and(|b| b.0.abs_diff(stem(&plain).unwrap().0) <= 2), "its stem, 5.1: {surround}, at {at}");
            }
        }
    }

    #[test]
    fn a_sidechain_key_waits_for_the_sound_it_shapes() {
        let mut s = Song::empty();
        s.add_track(TrackKind::Audio, 0);
        s.add_track(TrackKind::Audio, 0);
        // track 1: a Spectral Blur, then a Compressor listening to track 0
        let key = s.tracks[0].uid;
        let blur = s.device("spectral_blur").unwrap();
        let mut comp = s.device("compressor").unwrap();
        comp.sidechain = Some(key);
        s.tracks[1].devices.push(blur);
        s.tracks[1].devices.push(comp);
        let mut rt = Rt::new_offline(&s, 48_000.0);
        rt.render(64);
        let devs = &rt.tracks[&s.tracks[1].uid].devs;
        assert_eq!(devs[1].sc_lag, 1024, "the key waits for the blur in front of the compressor");
        // off: nothing waits
        s.delay_comp = false;
        rt.sync(&s);
        rt.render(64);
        assert_eq!(rt.tracks[&s.tracks[1].uid].devs[1].sc_lag, 0);
    }

    #[test]
    fn a_track_plays_in_its_own_tuning() {
        let mut s = Song::empty();
        s.add_track(TrackKind::Midi, 0);
        s.add_track(TrackKind::Midi, 0);
        s.tracks[0].tuning = "Just Intonation".into();
        let tab = crate::model::track_tuning_table(&s, &s.tracks[0]).unwrap();
        // E above the key C: a just major third, 13.69 cents under equal temperament
        assert!((tab[64] + 13.69).abs() < 0.01);
        assert!(crate::model::track_tuning_table(&s, &s.tracks[1]).is_none(), "the other plays in the Set's");
        let rt = Rt::new_offline(&s, 48_000.0);
        assert_eq!(rt.tracks[&s.tracks[0].uid].tuning.as_deref(), Some(&tab));
        assert_eq!(rt.tracks[&s.tracks[1].uid].tuning.as_deref(), Some(&[0.0; 128]));
        // while a track's devices play its tuning is the one heard; after, none
        let inside = soundcraft_dsp::with_tuning(Some(&tab), || soundcraft_dsp::tune_cents(64));
        assert!((inside + 13.69).abs() < 0.01);
        assert_eq!(soundcraft_dsp::tune_cents(64), 0.0);
        // nested: the inner one, then the outer one back
        let zero = [0.0f32; 128];
        let (a, b) = soundcraft_dsp::with_tuning(Some(&tab), || (soundcraft_dsp::with_tuning(Some(&zero), || soundcraft_dsp::tune_cents(64)), soundcraft_dsp::tune_cents(64)));
        assert_eq!(a, 0.0);
        assert!((b + 13.69).abs() < 0.01);
        // a Scala scale loaded for the track: five equal steps to the octave
        s.tracks[1].tuning_scale = vec![240.0, 480.0, 720.0, 960.0, 1200.0];
        let t5 = crate::model::track_tuning_table(&s, &s.tracks[1]).unwrap();
        // one key above the key's middle note is one 240-cent step: 140 cents sharp
        assert!((t5[61] - 140.0).abs() < 0.01);
    }

    /// A sync puts the Set's tuning in force for the instruments (it was left out when the
    /// routing plan moved into its own step, #735), and only for its own engine: another one
    /// playing meanwhile - an export, another test - keeps its Set's. The tuning was one for the
    /// whole program, and renders compared with a recorded sound failed at random (#1302).
    #[test]
    fn each_engine_plays_in_its_own_sets_tuning() {
        let set = |scale: Vec<f32>| {
            let mut s = Song::empty();
            let t = s.add_track(TrackKind::Midi, 0);
            let mut synth = s.device("subtractive_synth").unwrap();
            synth.set("osc_b_level", 0.0);
            s.tracks[t].devices.push(synth);
            let mut c = Clip::midi("n", [0, 0, 0], 4.0);
            c.notes.push(Note { pitch: 61, start: 0.0, len: 4.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            s.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
            s.tuning_scale = scale;
            s
        };
        let (plain, seven) = (set(vec![]), set(vec![171.4, 342.9, 514.3, 685.7, 857.1, 1028.6, 1200.0]));
        let play = |s: &Song, between: &mut dyn FnMut()| {
            let mut rt = Rt::new_offline(s, 48_000.0);
            rt.playing = true;
            let mut out = vec![];
            for _ in 0..20 {
                between();
                rt.render(1024);
                out.extend_from_slice(&rt.out[..2048]);
            }
            out
        };
        let (a, b) = (play(&plain, &mut || {}), play(&seven, &mut || {}));
        assert!(a.iter().any(|v| v.abs() > 0.01));
        assert!(a.iter().zip(&b).any(|(x, y)| (x - y).abs() > 0.01), "the seven-step scale is heard");
        // the other Set handed to an engine of its own before every block
        let mut other = Rt::new_offline(&seven, 48_000.0);
        assert!(play(&plain, &mut || { other.sync(&seven); }) == a, "heard in its own tuning");
        let mut other = Rt::new_offline(&plain, 48_000.0);
        assert!(play(&seven, &mut || { other.sync(&plain); }) == b, "and the other way round");
    }

    #[test]
    fn the_auto_filter_sweeps_smoothly_and_still_filters() {
        let run = |lfo: f32, freq: f32| {
            let mut p = crate::fx::create("auto_filter").unwrap();
            p.prepare(48_000.0, 512, 2);
            p.set_param("freq", 1000.0);
            p.set_param("res", 90.0);
            p.set_param("lfo_amount", lfo);
            p.set_param("lfo_rate", 20.0);
            let mut peak = 0.0f32;
            for b in 0..200 {
                let mut io: Vec<Vec<f32>> = (0..2).map(|_| (0..512).map(|i| ((b * 512 + i) as f32 * freq / 48_000.0 * std::f32::consts::TAU).sin() * 0.5).collect()).collect();
                p.process(&mut io, 512);
                if b > 20 {
                    peak = peak.max(io[0].iter().fold(0.0f32, louder));
                }
            }
            peak
        };
        // a 20 Hz sweep at high resonance stays finite and bounded
        let swept = run(100.0, 1000.0);
        assert!(swept.is_finite() && swept < 20.0, "{swept}");
        // still: a low-pass at 1 kHz lets 200 Hz through and holds 8 kHz well down
        assert!(run(0.0, 200.0) > 0.3);
        assert!(run(0.0, 8000.0) < 0.05, "{}", run(0.0, 8000.0));
    }

    #[test]
    fn the_tempo_follows_the_beat_on_the_input() {
        let s = Song::default_set_with(1);
        let mut rt = Rt::new_offline(&s, 48_000.0);
        // clicks at 128 BPM on the input, 14 seconds
        let sr = 48_000usize;
        let beat = (60.0 / 128.0 * sr as f64) as usize;
        let mut q = std::collections::VecDeque::new();
        for i in 0..14 * sr {
            let k = i % beat;
            let v = if k < 1500 { ((i * 7919) % 200) as f32 / 100.0 - 1.0 } else { 0.0 } * (-(k as f32) / 300.0).exp();
            q.push_back([v, v]);
        }
        rt.input_fifo = Some(Arc::new(InputRing::from_frames(&q.into_iter().collect::<Vec<_>>())));
        rt.set_follow(true);
        rt.render(14 * sr);
        let t = rt.followed.expect("the tempo moved");
        assert!((t - 128.0).abs() < 1.5, "{t}");
        assert!((rt.song.tempo - t).abs() < 1e-9, "the engine plays at it");
    }

    #[test]
    fn a_clip_note_s_own_expression_reaches_the_duo_synth() {
        // a Duo Synth (a plain sine) playing A3 with its own pitch expression of +12 the whole
        // note long: it sounds an octave up; with no expression, at 220 Hz
        let play = |bend: Option<f32>| {
            let mut s = Song::empty();
            let a = s.add_track(TrackKind::Midi, 0);
            let mut d = s.device("duo_synth").unwrap();
            for (k, v) in [("a_shape", 0.0), ("b_level", 0.0), ("cutoff", 18000.0), ("f_env", 0.0), ("m1_amt", 0.0), ("m2_amt", 0.0)] {
                d.set(k, v);
            }
            s.tracks[a].devices.push(d);
            let mut c = Clip::midi("e", [200, 100, 50], 8.0);
            let mut n = Note { pitch: 57, start: 0.0, len: 8.0, vel: 110, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false };
            if let Some(b) = bend {
                n.expr.n[0] = 1;
                n.expr.pts[0][0] = [0.0, b];
            }
            c.notes.push(n);
            s.tracks[a].arrangement.push(ArrClip::new(0.0, 8.0, c));
            let mut rt = Rt::new_offline(&s, 48_000.0);
            rt.back_to_arrangement();
            rt.sync(&s);
            rt.beat = 0.0;
            rt.playing = true;
            rt.render(48_000);
            let left: Vec<f32> = rt.out[..96_000].iter().step_by(2).copied().collect();
            left[9600..9600 + 24_000].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32 * 2.0
        };
        let (plain, bent) = (play(None), play(Some(12.0)));
        assert!((plain - 220.0).abs() < 8.0, "{plain}");
        assert!((bent - 440.0).abs() < 12.0, "{bent}");
    }

    #[test]
    fn network_sync_starts_in_step_and_trims_the_speed() {
        network_sync_check(std::time::Duration::ZERO);
    }

    /// The same check with the test paused 200 ms after each stamp, as a busy machine does (#85).
    #[test]
    fn network_sync_check_allows_for_a_paused_test() {
        network_sync_check(std::time::Duration::from_millis(200));
    }

    fn network_sync_check(pause: std::time::Duration) {
        let s = Song::empty();
        let mut rt = Rt::new(&s, 48_000.0);
        // (the beats the session moved on while this test ran, at 2 a second, allowed for: a
        // busy machine pausing the test longer than 25 ms failed it - #85)
        let slack = |t0: u64| 0.02 + now_ns().saturating_sub(t0) as f64 * 1e-9 * 2.0;
        // the others are at beat 1.5 of a 4-beat bar now, at 2 beats a second
        let t0 = now_ns();
        rt.readout.set_session(Some((1.5, t0, 2.0, 4.0)));
        rt.beat = 0.0;
        std::thread::sleep(pause);
        rt.play();
        let sl = slack(t0);
        // starting from the bar line, this copy waits 2.5 beats so its bar starts with theirs
        assert!((rt.beat + 2.5).abs() < sl, "{}", rt.beat);
        assert!((rt.clock.rem_euclid(4.0) - 1.5).abs() < sl);
        // a little ahead of them: it skips forward instead of waiting a whole bar (the session
        // read at the time it was stamped: a pause here moved the others past the skip, and the
        // copy waited a bar - #85)
        rt.stop();
        let t0 = now_ns();
        rt.readout.set_session(Some((0.1, t0, 2.0, 4.0)));
        rt.readout.test_now.store(t0, Relaxed);
        rt.beat = 0.0;
        std::thread::sleep(pause);
        rt.play();
        rt.readout.test_now.store(0, Relaxed);
        assert!(rt.beat > 0.0 && rt.beat < 0.25 + 0.02, "{}", rt.beat);
        // the trim makes the beat move faster
        rt.readout.set_session(None);
        let before = rt.beat;
        rt.render(4_800);
        let plain = rt.beat - before;
        rt.readout.set_trim(0.05);
        let before = rt.beat;
        rt.render(4_800);
        assert!(((rt.beat - before) / plain - 1.05).abs() < 1e-6);
        let t0 = now_ns();
        rt.publish();
        let (c, bps) = rt.readout.local_clock().unwrap();
        // (at the tempo trimmed: 2.1 beats a second)
        let sl = 0.02 + now_ns().saturating_sub(t0) as f64 * 1e-9 * 2.1;
        assert!((c - rt.clock).abs() < sl && (bps - s.tempo * 1.05 / 60.0).abs() < 1e-9);
    }

    #[test]
    fn the_screen_reads_meters_and_state_without_the_lock() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let synth = s.device("duo_synth").unwrap();
        s.tracks[a].devices.push(synth);
        let ua = s.tracks[a].uid;
        let mut e = Engine::new(&s);
        let cells = e.track_cells().to_vec();
        assert!(cells.iter().any(|(k, _)| *k == ua));
        {
            let mut rt = e.lock();
            rt.play();
            rt.live.push(LiveEv { track: ua, on: true, pitch: 60, vel: 110, id: 0 });
            rt.render(4_800);
            rt.publish();
        }
        // read with the engine locked elsewhere: nothing waits
        let held = e.lock();
        let g = e.glance();
        assert!(g.playing && g.beat > 0.0 && g.renders >= 1, "{g:?}");
        assert!(g.master[0] > 0.0);
        let cell = &cells.iter().find(|(k, _)| *k == ua).unwrap().1;
        let pk = cell.take_peak();
        assert!(pk[0] > 0.0, "the track's meter");
        assert_eq!(cell.take_peak(), [0.0; 2], "taken: it starts again");
        assert_eq!(e.glance().master, [0.0; 2]);
        drop(held);
        // a launched clip's waiting state comes through the cell too
        {
            let mut rt = e.lock();
            rt.tracks.get_mut(&ua).unwrap().queued = Some((Pending::Launch(2), 4.0));
            rt.publish();
        }
        assert_eq!(cell.state().1, Some((Pending::Launch(2), 4.0)));
        // a new track: the cells are fetched again
        let b = s.add_track(TrackKind::Audio, 1);
        e.sync_song(&s);
        assert!(e.track_cells().iter().any(|(k, _)| *k == s.tracks[b].uid));
    }

    #[test]
    fn new_devices_are_made_outside_the_lock() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let rt = std::sync::Mutex::new(Rt::new_offline(&s, 48_000.0));
        // a new instrument and a rack with an effect in its chain, added to the Set
        let synth = s.device("duo_synth").unwrap();
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain::default()];
        rack.chains[0].devices.push(s.device("room_reverb").unwrap());
        s.tracks[a].devices.push(synth);
        s.tracks[a].devices.push(rack);
        let before = prepared_used();
        sync_song(&rt, &s);
        let used = prepared_used() - before;
        // both top-level devices came ready-made (the rack with its chain inside)
        assert!(used >= 2, "{used}");
        let g = rt.lock().unwrap();
        let devs = &g.tracks[&s.tracks[a].uid].devs;
        assert_eq!(devs.len(), 2);
        assert_eq!(devs[1].chains.len(), 1);
        assert_eq!(devs[1].chains[0].devs.len(), 1);
        drop(g);
        // a second sync with nothing new makes nothing; the device ids cover the chain too
        assert!(device_ids(&rt.lock().unwrap()).len() >= 3);
        let again = prepared_used();
        // another test's thread syncing its own Set with new devices meanwhile doesn't count (#84)
        std::thread::spawn(|| {
            let mut o = Song::empty();
            let t = o.add_track(TrackKind::Midi, 0);
            let ort = std::sync::Mutex::new(Rt::new_offline(&o, 48_000.0));
            let synth = o.device("duo_synth").unwrap();
            o.tracks[t].devices.push(synth);
            sync_song(&ort, &o);
        })
        .join()
        .unwrap();
        sync_song(&rt, &s);
        assert_eq!(prepared_used(), again);
        // Hi-Quality switched on for the reverb in the rack's chain: the oversampled one is made
        // outside the lock too, and takes the old one's place
        s.tracks[a].devices[1].chains[0].devices[0].hq = true;
        let before = prepared_used();
        sync_song(&rt, &s);
        assert!(prepared_used() > before, "made ready outside the lock");
        let g = rt.lock().unwrap();
        assert!(g.tracks[&s.tracks[a].uid].devs[1].chains[0].devs[0].hq);
    }

    #[test]
    fn a_rack_lines_its_chains_up() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let mut rack = s.device("rack").unwrap();
        // two chains, one through a Spectral Blur
        let blur = s.device("spectral_blur").unwrap();
        rack.chains = vec![crate::model::Chain::default(), crate::model::Chain::default()];
        rack.chains[0].devices.push(blur);
        s.tracks[a].devices.push(rack);
        let rt = Rt::new_offline(&s, 48_000.0);
        let tr = &rt.tracks[&s.tracks[a].uid];
        // the rack holds back as long as its slowest chain
        assert_eq!(chain_devs_latency(&tr.devs, 48_000.0, 0), 1024);
    }

    #[test]
    fn the_cpu_hint_names_the_busiest_unfrozen_track() {
        let mut s = Song::empty();
        s.add_track(TrackKind::Audio, 0);
        s.add_track(TrackKind::Audio, 0);
        let (a, b) = (0, 1);
        s.tracks[a].name = "Light".into();
        s.tracks[b].name = "Heavy".into();
        let d = s.device("room_reverb").unwrap();
        s.tracks[a].devices.push(d.clone());
        s.tracks[b].devices.push(d.clone());
        s.tracks[b].devices.push(d);
        assert!(crate::controlbar::cpu_hint(&s).contains("\"Heavy\" (2 devices)"));
    }

    #[test]
    fn a_negative_delay_makes_the_others_wait() {
        let mut s = Song::default_set_with(1);
        s.tracks[0].delay_ms = -10.0;
        s.tracks[1].delay_ms = 5.0;
        // the early track plays at once; the others wait 10 ms (plus their own)
        let mut rt = Rt::new_offline(&s, 48_000.0);
        rt.render(64);
        let held = |i: usize| delay_samples(&s.tracks[i], 48_000.0).0 + rt.pdc.wait[i];
        assert_eq!((held(0), held(1), held(2)), (0, 720, 480));
    }
}

#[cfg(test)]
mod velocity_range_tests {
    use super::*;

    #[test]
    fn velocity_range_spreads_repeats_within_it() {
        assert_eq!(range_vel(100, 0, 0.7), 100);
        assert_eq!(range_vel(100, 20, 0.0), 100);
        assert_eq!(range_vel(100, 20, 1.0), 120);
        assert_eq!(range_vel(100, -30, 0.5), 85);
        assert_eq!(range_vel(120, 40, 1.0), 127);
        // successive passes of a loop land on different velocities, all in range
        let vels: Vec<u8> = (0..16).map(|k| range_vel(80, 30, chance_roll(k as f64 * 4.0 + 0.5, 60))).collect();
        assert!(vels.iter().all(|v| (80..=110).contains(v)));
        assert!(vels.iter().collect::<std::collections::HashSet<_>>().len() > 4);
    }
}

#[cfg(test)]
mod split_pan_tests {
    use super::*;

    /// Split Stereo Pan through the mixer itself: a track playing 0.5 on the left and 0.25 on
    /// the right comes out with each channel where its own pan puts it (the test checked a copy
    /// of the formula the mixer didn't use - #884).
    #[test]
    fn split_pan_places_each_channel_on_its_own() {
        let out = |split: bool, pan: f32, (pl, pr): (f32, f32)| {
            let mut s = Song::empty();
            let t = s.add_track(TrackKind::Audio, 0);
            let data = Arc::new(crate::model::AudioData::new(48_000.0, vec![vec![0.5; 96_000], vec![0.25; 96_000]]));
            let mut c = Clip::midi("lr", [0, 0, 0], 4.0);
            c.audio = Some(crate::model::AudioRef { path: "lr.wav".into(), data: Some(data) });
            s.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
            (s.tracks[t].split_pan, s.tracks[t].pan, s.tracks[t].pan_l, s.tracks[t].pan_r) = (split, pan, pl, pr);
            let mut rt = Rt::new(&s, 48_000.0);
            rt.play();
            rt.render(4_096);
            (rt.out[2_000 * 2], rt.out[2_000 * 2 + 1])
        };
        let near = |(a, b): (f32, f32), (x, y): (f32, f32)| (a - x).abs() < 1e-3 && (b - y).abs() < 1e-3;
        // hard left / hard right: the sound passes as it is
        let o = out(true, 0.0, (-1.0, 1.0));
        assert!(near(o, (0.5, 0.25)), "{o:?}");
        // swapped: left input to the right speaker and the other way round
        let o = out(true, 0.0, (1.0, -1.0));
        assert!(near(o, (0.25, 0.5)), "{o:?}");
        // both to the left: everything comes out of the left speaker
        let o = out(true, 0.0, (-1.0, -1.0));
        assert!(near(o, (0.75, 0.0)), "{o:?}");
        // off: the usual balance, half to the right
        let o = out(false, 0.5, (-1.0, 1.0));
        assert!(near(o, (0.25, 0.25)), "{o:?}");
    }
}

#[cfg(test)]
mod sidechain_tests {

    #[test]
    fn a_compressor_ducks_to_another_tracks_sound() {
        let key: Vec<Vec<f32>> = vec![vec![0.9; 256]; 2];
        let run = |with_key: bool| -> f32 {
            let mut c = crate::fx::create("compressor").unwrap();
            c.prepare(48_000.0, 256, 2);
            // (the quiet input, about -26 dB, sits under this; the key, about -1 dB, far over)
            c.set_param("threshold", -20.0);
            c.set_param("ratio", 20.0);
            c.set_param("attack", 0.1);
            let mut last = 0.0;
            for _ in 0..40 {
                let mut io = vec![vec![0.05f32; 256]; 2];
                if with_key {
                    c.sidechain(&key, 256);
                }
                c.process(&mut io, 256);
                last = io[0][255];
            }
            last
        };
        // the quiet input alone sits under the threshold: untouched
        assert!((run(false) - 0.05).abs() < 0.005);
        // with a loud key it is pushed well down
        assert!(run(true) < 0.02);
    }

    #[test]
    fn a_gate_opens_to_another_tracks_sound() {
        let run = |key_level: f32| -> f32 {
            let mut g = crate::fx::create("expander_gate").unwrap();
            g.prepare(48_000.0, 256, 2);
            g.set_param("threshold", -20.0);
            let mut last = 0.0;
            for _ in 0..40 {
                let mut io = vec![vec![0.5f32; 256]; 2];
                g.sidechain(&vec![vec![key_level; 256]; 2], 256);
                g.process(&mut io, 256);
                last = io[0][255];
            }
            last
        };
        // a loud input, but a silent key: the gate closes; a loud key opens it
        assert!(run(0.0) < run(0.5) * 0.5, "{} {}", run(0.0), run(0.5));
    }
}

#[cfg(test)]
mod rack_stop_tests {
    use super::*;
    use crate::dsp_common::test_util::louder;

    #[test]
    fn stop_lets_go_of_notes_inside_a_rack() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let synth = s.device("subtractive_synth").expect("synth");
        let mut rack = s.device("rack").expect("rack");
        rack.chains = vec![crate::model::Chain { name: "Synth".into(), devices: vec![synth], ..Default::default() }];
        s.tracks[a].devices.push(rack);
        s.tracks[a].monitor = 0;
        let uid = s.tracks[a].uid;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        rt.live.push(LiveEv { track: uid, on: true, pitch: 60, vel: 110, id: 0 });
        rt.render(24_000);
        let held = rt.out.iter().fold(0f32, louder);
        assert!(held > 1e-3, "the rack's synth plays: {held}");
        // Stop with the key still down: two seconds later the rack is silent
        rt.stop();
        rt.render(96_000);
        rt.render(24_000);
        let after = rt.out.iter().fold(0f32, louder);
        assert!(after < 1e-4, "still sounding after Stop: {after}");
    }
}

#[cfg(test)]
mod rack_automation_tests {
    use super::*;
    use crate::dsp_common::test_util::louder;

    #[test]
    fn automation_moves_a_control_inside_a_rack() {
        let level = |automate: bool| -> f32 {
            let mut s = Song::empty();
            let a = s.add_track(TrackKind::Midi, 0);
            let synth = s.device("subtractive_synth").expect("synth");
            let util = s.device("stereo_utility").expect("utility");
            let util_uid = util.uid;
            let gain_k = util.info().unwrap().params.iter().position(|p| p.id == "gain").unwrap() as u8;
            let mut rack = s.device("rack").expect("rack");
            rack.chains = vec![crate::model::Chain { name: "Synth".into(), devices: vec![synth, util], ..Default::default() }];
            s.tracks[a].devices.push(rack);
            s.tracks[a].monitor = 0;
            if automate {
                // the utility's gain held at its lowest (-35 dB) all along the timeline
                s.tracks[a].auto.push(AutoLane { target: AutoTarget::Device { dev: util_uid, param: gain_k }, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: 0.0 }, AutoPoint { beat: 64.0, value: 0.0, curve: 0.0 }], unlinked: 0.0 });
            }
            let uid = s.tracks[a].uid;
            let mut rt = Rt::new(&s, 48_000.0);
            rt.play();
            rt.live.push(LiveEv { track: uid, on: true, pitch: 60, vel: 110, id: 0 });
            rt.render(24_000);
            rt.out.iter().fold(0f32, louder)
        };
        let (plain, turned_down) = (level(false), level(true));
        assert!(plain > 1e-3);
        assert!(turned_down < plain * 0.1, "{plain} vs {turned_down}");
    }
}

#[cfg(test)]
mod midi_rack_tests {
    use super::*;
    use crate::dsp_common::test_util::louder;

    #[test]
    fn a_midi_effect_rack_layers_its_chains_before_the_instrument() {
        // a rack of two MIDI chains (as played, and an octave up through Pitch) before a synth:
        // one key gives two notes, and the sound isn't doubled by the rack
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let mut pitch = s.device("midi_pitch").expect("pitch");
        pitch.set("semi", 12.0);
        let thru = s.device("midi_velocity").expect("velocity");
        let mut rack = s.device("rack").expect("rack");
        rack.chains = vec![
            crate::model::Chain { name: "As played".into(), devices: vec![thru], ..Default::default() },
            crate::model::Chain { name: "Octave".into(), devices: vec![pitch], ..Default::default() },
        ];
        s.tracks[a].devices.push(rack);
        let synth = s.device("subtractive_synth").expect("synth");
        s.tracks[a].devices.push(synth);
        s.tracks[a].monitor = 0;
        let uid = s.tracks[a].uid;
        let mut rt = Rt::new(&s, 48_000.0);
        let tr = rt.tracks.get_mut(&uid).unwrap();
        let d = tr.devs.iter_mut().find(|d| d.kind == "rack").unwrap();
        assert!(midi_only_rack(d));
        let mut evs = vec![Ev { offset: 0, on: true, pitch: 60, vel: 100, id: 0 }];
        let song = s.clone();
        apply_midi_rack(d, &mut evs, &mut |_| {}, &song, 48_000.0, 0, 256);
        let mut pitches: Vec<u8> = evs.iter().filter(|e| e.on).map(|e| e.pitch).collect();
        pitches.sort();
        assert_eq!(pitches, vec![60, 72]);
        // muting a chain takes its notes out
        d.chains[1].mute = true;
        let mut evs = vec![Ev { offset: 0, on: true, pitch: 60, vel: 100, id: 0 }];
        apply_midi_rack(d, &mut evs, &mut |_| {}, &song, 48_000.0, 0, 256);
        assert_eq!(evs.iter().filter(|e| e.on).count(), 1);
        // and it plays: the synth after it sounds
        rt.play();
        rt.live.push(LiveEv { track: uid, on: true, pitch: 60, vel: 110, id: 0 });
        rt.render(24_000);
        assert!(rt.out.iter().fold(0f32, louder) > 1e-3);
    }

    /// A held key's note-off ends what its note-on became, whatever Chord or Scale is set to by
    /// then: a 4-tone chord switched to 3 tones while held ends all four; a note without an id
    /// held while Scale's root moves ends on the key it sounded (#824: the note-offs followed
    /// the new settings and left notes hanging).
    #[test]
    fn a_held_key_ends_what_chord_or_scale_made_of_it() {
        let run = |fx: &str, set: &[(&str, f32)], change: (&str, f32), id: u32| -> Vec<u8> {
            let mut s = Song::empty();
            let a = s.add_track(TrackKind::Midi, 0);
            let mut d = s.device(fx).expect("fx");
            for &(k, v) in set {
                d.set(k, v);
            }
            s.tracks[a].devices = vec![d, s.device("subtractive_synth").unwrap()];
            s.tracks[a].monitor = 0;
            s.fix();
            let uid = s.tracks[a].uid;
            let mut rt = Rt::new(&s, 48_000.0);
            rt.play();
            rt.live.push(LiveEv { track: uid, on: true, pitch: 61, vel: 110, id });
            rt.render(4_800);
            let tr = rt.tracks.get_mut(&uid).unwrap();
            assert!(!tr.devs[1].sounding.is_empty(), "{fx}: the key sounds");
            tr.devs[0].plugin.set_param(change.0, change.1);
            rt.live.push(LiveEv { track: uid, on: false, pitch: 61, vel: 0, id });
            rt.render(4_800);
            rt.tracks[&uid].devs[1].sounding.iter().map(|&(p, _)| p).collect()
        };
        let left = run("midi_chord", &[("type", 3.0)], ("type", 1.0), 7);
        assert!(left.is_empty(), "the 4-tone chord ended whole after a switch to 3 tones: {left:?} still sound");
        let left = run("midi_scale", &[("own", 1.0), ("root", 0.0), ("scale", 0.0)], ("root", 2.0), 0);
        assert!(left.is_empty(), "the scaled note without an id ended on its own key: {left:?} still sound");
    }

    /// Chord's record of held keys is cleared by Stop and by switching it off: a key held over a
    /// Stop doesn't leave a record that a later note-off of the same id takes, 200 Stops don't
    /// fill the record up, and a Chord switched off while a key is held lets go of the tones it
    /// added, the key's own note-off ending the rest (#843: the record was never cleared).
    #[test]
    fn chord_forgets_held_keys_at_stop_and_switch_off() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let mut d = s.device("midi_chord").expect("chord");
        d.set("type", 3.0);
        s.tracks[a].devices = vec![d, s.device("subtractive_synth").unwrap()];
        s.tracks[a].monitor = 0;
        s.fix();
        let uid = s.tracks[a].uid;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        let key = |rt: &mut Rt, on: bool| rt.live.push(LiveEv { track: uid, on, pitch: 61, vel: 110, id: 7 });
        // (1) held over a Stop, then played again with fewer tones: it ends whole
        key(&mut rt, true);
        rt.render(4_800);
        rt.stop();
        rt.play();
        rt.tracks.get_mut(&uid).unwrap().devs[0].plugin.set_param("type", 1.0);
        key(&mut rt, true);
        rt.render(4_800);
        key(&mut rt, false);
        rt.render(4_800);
        let left: Vec<u8> = rt.tracks[&uid].devs[1].sounding.iter().map(|&(p, _)| p).collect();
        assert!(left.is_empty(), "the chord after the Stop ended whole: {left:?} still sound");
        assert!(rt.tracks[&uid].devs[0].mfx.became.is_empty(), "nothing left on the record");
        // (2) 200 keys held over Stops: the record is emptied each time
        for _ in 0..200 {
            key(&mut rt, true);
            rt.render(512);
            rt.stop();
            rt.play();
        }
        assert_eq!(rt.tracks[&uid].devs[0].mfx.became.len(), 0);
        // (3) a key held while the Chord is switched off: every tone it made ends
        rt.tracks.get_mut(&uid).unwrap().devs[0].plugin.set_param("type", 3.0);
        key(&mut rt, true);
        rt.render(4_800);
        assert!(rt.tracks[&uid].devs[1].sounding.len() >= 3, "the chord sounds");
        rt.tracks.get_mut(&uid).unwrap().devs[0].on = false;
        rt.render(4_800);
        // (the key itself still held: one note sounds - the tones share its id)
        assert_eq!(rt.tracks[&uid].devs[1].sounding.len(), 1, "switched off, the chord's added tones end: {:?}", rt.tracks[&uid].devs[1].sounding);
        key(&mut rt, false);
        rt.render(4_800);
        assert!(rt.tracks[&uid].devs[1].sounding.is_empty(), "and the key's own note-off ends the rest: {:?}", rt.tracks[&uid].devs[1].sounding);
    }

    /// A MIDI Effect Rack inside an instrument rack's chain changes the notes for the instrument
    /// after it, and a muted chain's note-off goes through it too, so the changed note ends
    /// (#802: it was played as an audio rack, the notes went by unchanged).
    #[test]
    fn a_midi_effect_rack_inside_a_chain_changes_the_notes() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let mut pitch = s.device("midi_pitch").expect("pitch");
        pitch.set("semi", 12.0);
        let mut midi_rack = s.device("rack").expect("rack");
        midi_rack.chains = vec![crate::model::Chain { name: "Octave".into(), devices: vec![pitch], ..Default::default() }];
        let synth = s.device("subtractive_synth").expect("synth");
        let mut outer = s.device("rack").expect("rack");
        outer.chains = vec![crate::model::Chain { name: "Synth".into(), devices: vec![midi_rack, synth], ..Default::default() }];
        s.tracks[a].devices.push(outer);
        s.tracks[a].monitor = 0;
        s.fix();
        let uid = s.tracks[a].uid;
        let mut rt = Rt::new(&s, 48_000.0);
        let sounding = |rt: &Rt| -> Vec<u8> {
            let outer = rt.tracks[&uid].devs.iter().find(|d| d.kind == "rack").unwrap();
            let synth = outer.chains[0].devs.iter().find(|d| d.kind == "subtractive_synth").unwrap();
            synth.sounding.iter().map(|&(p, _)| p).collect()
        };
        rt.play();
        rt.live.push(LiveEv { track: uid, on: true, pitch: 60, vel: 110, id: 0 });
        rt.render(4_800);
        assert_eq!(sounding(&rt), vec![72], "the synth plays the note an octave up");
        // the chain muted while the note is held: its note-off still goes through the MIDI rack
        rt.tracks.get_mut(&uid).unwrap().devs.iter_mut().find(|d| d.kind == "rack").unwrap().chains[0].mute = true;
        rt.live.push(LiveEv { track: uid, on: false, pitch: 60, vel: 0, id: 0 });
        rt.render(4_800);
        assert!(sounding(&rt).is_empty(), "the octave-up note ended: {:?}", sounding(&rt));
    }
}

#[cfg(test)]
mod auto_select_tests {
    use super::*;

    #[test]
    fn a_rack_tells_which_chain_took_the_note() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let low = s.device("subtractive_synth").expect("synth");
        let high = s.device("fm_synth").expect("fm");
        let mut rack = s.device("rack").expect("rack");
        let mut lo_chain = crate::model::Chain { name: "Low".into(), devices: vec![low], ..Default::default() };
        lo_chain.key_hi = 59;
        let mut hi_chain = crate::model::Chain { name: "High".into(), devices: vec![high], ..Default::default() };
        hi_chain.key_lo = 60;
        rack.chains = vec![lo_chain, hi_chain];
        let rack_uid = rack.uid;
        s.tracks[a].devices.push(rack);
        s.tracks[a].monitor = 0;
        let uid = s.tracks[a].uid;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.play();
        rt.live.push(LiveEv { track: uid, on: true, pitch: 72, vel: 100, id: 0 });
        rt.render(2_048);
        assert_eq!(rt.probe(uid, rack_uid).and_then(|p| p.chain), Some(1));
        rt.live.push(LiveEv { track: uid, on: true, pitch: 40, vel: 100, id: 0 });
        rt.render(2_048);
        assert_eq!(rt.probe(uid, rack_uid).and_then(|p| p.chain), Some(0));
    }
}

#[cfg(test)]
mod kit_pad_fx_tests {
    use super::*;

    #[test]
    fn a_pad_plays_through_its_own_effects() {
        let hit = || {
            let ch: Vec<f32> = (0..24_000).map(|i| (i as f32 * 200.0 / 48_000.0 * std::f32::consts::TAU).sin() * 0.5).collect();
            Some(crate::model::AudioRef { path: "hit.wav".into(), data: Some(Arc::new(crate::model::AudioData::new(48_000.0, vec![ch.clone(), ch]))) })
        };
        let peak = |gain_db: Option<f32>| -> f32 {
            let mut s = Song::empty();
            let a = s.add_track(TrackKind::Midi, 0);
            let mut kit = s.device("drum_kit").expect("kit");
            kit.pads = vec![None; crate::fx::KIT_PADS];
            kit.pads[36] = hit();
            if let Some(db) = gain_db {
                // pad 36's own effect: a utility turning it down
                let mut u = s.device("stereo_utility").expect("utility");
                u.set("gain", db);
                kit.chains = vec![crate::model::Chain { name: "Kick".into(), devices: vec![u], key_lo: 36, key_hi: 36, ..Default::default() }];
            }
            s.tracks[a].devices.push(kit);
            s.tracks[a].monitor = 0;
            let uid = s.tracks[a].uid;
            let mut rt = Rt::new(&s, 48_000.0);
            rt.live.push(LiveEv { track: uid, on: true, pitch: 36, vel: 127, id: 0 });
            rt.render(4_800);
            rt.tracks[&uid].peak[0]
        };
        let plain = peak(None);
        let through = peak(Some(-20.0));
        assert!(plain > 0.05, "{plain}");
        // the pad is heard once, through its effect: 20 dB down (a tenth)
        assert!((through / plain - 0.1).abs() < 0.03, "{plain} -> {through}");
    }

    /// Hi-Quality switched on a reverb in a pad's own chain (and in a kit return) while it
    /// rings: the tail plays on there too; and switching the effect off lets the ringing-out
    /// instance go, so a frozen tail can't come back later.
    #[test]
    fn a_kit_effect_keeps_its_tail_when_hi_quality_switches() {
        let hit = || {
            let ch: Vec<f32> = (0..2_400).map(|i| (i as f32 * 200.0 / 48_000.0 * std::f32::consts::TAU).sin() * 0.5).collect();
            Some(crate::model::AudioRef { path: "hit.wav".into(), data: Some(Arc::new(crate::model::AudioData::new(48_000.0, vec![ch.clone(), ch]))) })
        };
        // where: 0 = the pad's own chain, 1 = kit return A (fed by a full send)
        let tail = |where_: usize, switch: bool| -> f32 {
            let mut s = Song::empty();
            let a = s.add_track(TrackKind::Midi, 0);
            let mut kit = s.device("drum_kit").expect("kit");
            kit.pads = vec![None; crate::fx::KIT_PADS];
            kit.pads[36] = hit();
            let mut verb = s.device("room_reverb").expect("reverb");
            verb.set("mix", 100.0);
            if where_ == 0 {
                kit.chains = vec![crate::model::Chain { name: "Kick".into(), devices: vec![verb], key_lo: 36, key_hi: 36, ..Default::default() }];
            } else {
                kit.pad_mix = vec![crate::model::PadMix::default(); crate::fx::KIT_PADS];
                kit.pad_mix[36].sends = [1.0, 0.0];
                kit.kit_returns = vec![crate::model::Chain { name: "A".into(), devices: vec![verb], ..Default::default() }, crate::model::Chain { name: "B".into(), ..Default::default() }];
            }
            s.tracks[a].devices.push(kit);
            s.tracks[a].monitor = 0;
            let uid = s.tracks[a].uid;
            let mut rt = Rt::new(&s, 48_000.0);
            rt.live.push(LiveEv { track: uid, on: true, pitch: 36, vel: 127, id: 0 });
            rt.render(7_200);
            fn pick(s: &mut Song, a: usize, where_: usize) -> &mut Device {
                if where_ == 0 { &mut s.tracks[a].devices[0].chains[0].devices[0] } else { &mut s.tracks[a].devices[0].kit_returns[0].devices[0] }
            }
            if switch {
                pick(&mut s, a, where_).hq = true;
                rt.sync(&s);
            }
            rt.render(4_800);
            rt.tracks.get_mut(&uid).unwrap().peak = [0.0; 2];
            rt.render(4_800);
            let heard = rt.tracks[&uid].peak[0];
            if switch {
                // bypassed: the old instance is let go
                pick(&mut s, a, where_).on = false;
                rt.sync(&s);
                let k = &rt.tracks[&uid].devs[0];
                let d = if where_ == 0 { &k.chains[0].devs[0] } else { &k.returns[0].devs[0] };
                assert!(d.retiring.is_none(), "where {where_}: the ringing-out instance is dropped when switched off");
            }
            heard
        };
        for where_ in [0, 1] {
            let (kept, switched) = (tail(where_, false), tail(where_, true));
            assert!(kept > 1e-4, "where {where_}: the reverb rings: {kept}");
            assert!(switched > kept * 0.7, "where {where_}: the tail goes on ({switched} against {kept})");
        }
    }
}

#[cfg(test)]
mod kit_return_tests {
    use super::*;

    #[test]
    fn a_pad_send_feeds_the_kits_own_return() {
        let hit = || {
            let ch: Vec<f32> = (0..24_000).map(|i| (i as f32 * 200.0 / 48_000.0 * std::f32::consts::TAU).sin() * 0.4).collect();
            Some(crate::model::AudioRef { path: "hit.wav".into(), data: Some(Arc::new(crate::model::AudioData::new(48_000.0, vec![ch.clone(), ch]))) })
        };
        let peak = |send: f32| -> f32 {
            let mut s = Song::empty();
            let a = s.add_track(TrackKind::Midi, 0);
            let mut kit = s.device("drum_kit").expect("kit");
            kit.pads = vec![None; crate::fx::KIT_PADS];
            kit.pads[36] = hit();
            kit.pad_mix = vec![crate::model::PadMix::default(); crate::fx::KIT_PADS];
            kit.pad_mix[36].sends = [send, 0.0];
            // return A: a utility adding 6 dB (so what is sent shows plainly)
            let mut u = s.device("stereo_utility").expect("utility");
            u.set("gain", 6.0);
            kit.kit_returns = vec![crate::model::Chain { name: "A".into(), devices: vec![u], ..Default::default() }, crate::model::Chain { name: "B".into(), ..Default::default() }];
            s.tracks[a].devices.push(kit);
            s.tracks[a].monitor = 0;
            let uid = s.tracks[a].uid;
            let mut rt = Rt::new(&s, 48_000.0);
            rt.live.push(LiveEv { track: uid, on: true, pitch: 36, vel: 127, id: 0 });
            rt.render(4_800);
            rt.tracks[&uid].peak[0]
        };
        let dry = peak(0.0);
        let sent = peak(1.0);
        // the pad plus the full send through +6 dB: about three times as loud
        assert!(dry > 0.05);
        assert!((sent / dry - 3.0).abs() < 0.3, "{dry} -> {sent}");
    }

    /// A sync (a knob dragged, anything edited) keeps a kit return's Delay Compensation line: it
    /// was made new, started silent, and the return dropped its wait's worth of sound on every
    /// sync (#736).
    #[test]
    fn a_sync_keeps_a_kit_returns_line() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let mut kit = s.device("drum_kit").expect("kit");
        let u = s.device("stereo_utility").expect("utility");
        kit.kit_returns = vec![crate::model::Chain { name: "A".into(), devices: vec![u], ..Default::default() }, crate::model::Chain { name: "B".into(), ..Default::default() }];
        s.tracks[a].devices.push(kit);
        let uid = s.tracks[a].uid;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.sync(&s);
        // a line running on each return, as the kit's longest return makes it
        for (k, r) in rt.tracks.get_mut(&uid).unwrap().devs[0].returns.iter_mut().enumerate() {
            r.lag = vec![vec![0.25; 512]; 2];
            r.lag_pos = 100 + k;
        }
        // a knob moved
        s.tracks[a].devices[0].kit_returns[0].devices[0].set("gain", 3.0);
        rt.sync(&s);
        for (k, r) in rt.tracks[&uid].devs[0].returns.iter().enumerate() {
            assert_eq!((r.lag.first().map(Vec::len), r.lag_pos), (Some(512), 100 + k), "return {k} keeps its line");
        }
    }
}

#[cfg(test)]
mod new_midi_fx_tests {
    use super::*;

    fn run(kind: &str, set: &[(&str, f32)], chunks: &[Vec<Ev>], n: usize) -> Vec<(u64, Ev)> {
        let mut p = crate::fx::create(kind).unwrap();
        for (k, v) in set {
            p.set_param(k, *v);
        }
        let mut st = MidiFxState::of(kind);
        let mut got = vec![];
        for (c, evs) in chunks.iter().enumerate() {
            let mut e = evs.clone();
            let frame0 = (c * n) as u64;
            midi_fx_timed_apply(kind, &*p, &mut st, 120.0, 48000.0, frame0, n, &mut e);
            got.extend(e.into_iter().map(|x| (frame0 + x.offset as u64, x)));
        }
        got
    }

    fn on(offset: usize, pitch: u8) -> Ev {
        Ev { offset, on: true, pitch, vel: 100, id: 0 }
    }
    fn off(offset: usize, pitch: u8) -> Ev {
        Ev { offset, on: false, pitch, vel: 0, id: 0 }
    }

    #[test]
    fn strum_spreads_a_chord_upwards() {
        // C E G together, 10 ms apart = 480 frames
        let got = run("midi_strum", &[("spread", 10.0)], &[vec![on(0, 67), on(0, 60), on(0, 64)], vec![], vec![]], 512);
        let ons: Vec<(u64, u8)> = got.iter().filter(|(_, e)| e.on).map(|(t, e)| (*t, e.pitch)).collect();
        assert_eq!(ons, vec![(0, 60), (480, 64), (960, 67)]);
    }

    #[test]
    fn note_repeat_plays_a_held_key_again_and_again() {
        // a sixteenth at 120 bpm is 6000 frames; hold for a little over three of them
        let mut chunks = vec![vec![on(0, 60)]];
        chunks.extend((0..18).map(|_| vec![]));
        chunks.push(vec![off(0, 60)]);
        chunks.extend((0..4).map(|_| vec![]));
        let got = run("midi_repeat", &[("rate", 2.0)], &chunks, 1000);
        let ons: Vec<u64> = got.iter().filter(|(_, e)| e.on).map(|(t, _)| *t).collect();
        assert_eq!(ons, vec![0, 6000, 12000, 18000]);
        // every repeat is let go again
        assert_eq!(got.iter().filter(|(_, e)| !e.on).count(), 4);
    }

    #[test]
    fn chance_and_latch_keep_note_offs_in_step() {
        let got = run("midi_chance", &[("chance", 0.0)], &[vec![on(0, 60), off(10, 60)]], 64);
        assert!(got.is_empty(), "a dropped note leaves no note-off behind");
        let got = run("midi_chance", &[("chance", 0.0), ("keep", 90.0)], &[vec![on(0, 60), off(10, 60)]], 64);
        assert_eq!(got.len(), 2, "a loud note always plays");
        // Latch: the key comes up but the note stays; the next chord lets it go
        let got = run("midi_latch", &[], &[vec![on(0, 60)], vec![off(0, 60)], vec![on(0, 64)]], 64);
        let seq: Vec<(bool, u8)> = got.iter().map(|(_, e)| (e.on, e.pitch)).collect();
        assert_eq!(seq, vec![(true, 60), (false, 60), (true, 64)]);
    }

    #[test]
    fn bounce_repeats_come_quicker_and_softer() {
        let t: Vec<f64> = crate::fx5::bounce_times(1.0, 4, 0.5).collect();
        assert_eq!(t, vec![1.0, 1.5, 1.75, 1.875]);
        // a quarter at 120 bpm = 24000 frames; then half that, and so on
        let mut chunks = vec![vec![on(0, 60)], vec![off(0, 60)]];
        chunks.extend((0..60).map(|_| vec![]));
        let got = run("midi_bounce", &[("rate", 8.0), ("bounces", 3.0), ("shrink", 50.0), ("decay", 20.0)], &chunks, 1024);
        let ons: Vec<(u64, u8)> = got.iter().filter(|(_, e)| e.on).map(|(t, e)| (*t, e.vel)).collect();
        assert_eq!(ons, vec![(0, 100), (24000, 80), (36000, 64), (42000, 51)]);
        assert_eq!(got.iter().filter(|(_, e)| !e.on).count(), 4);
    }

    #[test]
    fn humanize_moves_a_note_and_its_note_off_together() {
        let mut chunks = vec![vec![on(0, 60)], vec![off(0, 60)]];
        chunks.extend((0..10).map(|_| vec![]));
        let got = run("midi_humanize", &[("timing", 40.0), ("velocity", 0.0)], &chunks, 2048);
        let t_on = got.iter().find(|(_, e)| e.on).map(|(t, _)| *t).unwrap();
        let t_off = got.iter().find(|(_, e)| !e.on).map(|(t, _)| *t).unwrap();
        assert_eq!(t_off - t_on, 2048, "the note keeps its length");
        assert!(t_on <= 1920, "no later than 40 ms");
    }
}

#[cfg(test)]
mod stem_tests {
    use super::*;

    #[test]
    fn a_stem_hears_one_track_and_the_groups_it_needs() {
        let mut s = Song::default_set_with(1);
        // tracks 0 and 1 inside a new group
        let g = s.group_tracks(&[0, 1]).expect("group");
        let guid = s.tracks[g].uid;
        let m0 = s.tracks.iter().position(|t| t.group == Some(guid)).unwrap();
        let stem = stem_song(&s, m0);
        // the member and its group play; its sibling and the others are muted
        assert!(!stem.tracks[m0].mute && !stem.tracks[g].mute);
        let others = stem.tracks.iter().enumerate().filter(|(k, _)| *k != m0 && *k != g).all(|(_, t)| t.mute);
        assert!(others);
        assert!(stem.returns.iter().all(|r| r.mute));
        // the group's stem has both members
        let gs = stem_song(&s, g);
        assert_eq!(gs.tracks.iter().filter(|t| !t.mute).count(), 3);
    }
}

#[cfg(test)]
mod tempo_automation_tests {
    use super::*;

    #[test]
    fn the_tempo_follows_its_lane_while_playing() {
        assert!((crate::model::norm_to_tempo(crate::model::tempo_to_norm(150.0)) - 150.0).abs() < 1e-3);
        for bpm in [20.0, 45.0, 60.0, 120.0, 123.4, 240.0, 999.0] {
            assert_eq!(crate::model::norm_to_tempo(crate::model::tempo_to_norm(bpm)), bpm, "a lane reaches every tempo a Set may have (#1136)");
        }
        let mut s = Song::default_set_with(1);
        // 120 BPM rising to 240 over eight beats
        s.master.auto.push(crate::model::tempo_lane(&[(0.0, 120.0, 0.0), (8.0, 240.0, 0.0)]));
        let mut rt = Rt::new_offline(&s, 48_000.0);
        rt.back_to_arrangement();
        rt.beat = 0.0;
        rt.playing = true;
        // two seconds: it gets faster, so more than four beats go by
        rt.render(96_000);
        assert!(rt.song.tempo > 150.0, "{}", rt.song.tempo);
        assert!(rt.beat > 4.5, "{}", rt.beat);
    }
}

#[cfg(test)]
mod panic_tests {
    use super::*;

    /// An effect whose code panics in `process`.
    struct Breaks;
    impl Plugin for Breaks {
        stub_basics!(crate::fx::info("gain").unwrap());
        fn reset(&mut self) {}
        fn process(&mut self, _: &mut [Vec<f32>], _: usize) {
            panic!("a device broke (on purpose, in a test)");
        }
    }

    /// (these tests count `DSP_PANICS`, shared by the whole run: one at a time)
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// An effect that sends NaN until it is reset (as a delay line holding one would).
    struct NanUntilReset(Arc<std::sync::atomic::AtomicUsize>, bool);
    impl Plugin for NanUntilReset {
        stub_basics!(crate::fx::info("gain").unwrap());
        fn reset(&mut self) {
            self.1 = false;
            self.0.fetch_add(1, Relaxed);
        }
        fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
            if self.1 {
                for c in io.iter_mut() {
                    c[..frames].fill(f32::NAN);
                }
            }
        }
    }

    /// A device whose output isn't a number: those samples go no further, and the device is
    /// reset so the NaN doesn't stay in it for good (#47).
    #[test]
    fn a_nan_from_a_device_is_stopped_and_cleared() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let g = s.device("gain").unwrap();
        s.tracks[a].devices.push(g);
        let mut rt = Rt::new(&s, 48_000.0);
        let u = s.tracks[a].uid;
        let resets = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        rt.tracks.get_mut(&u).unwrap().devs[0].plugin = Box::new(NanUntilReset(resets.clone(), true));
        rt.play();
        rt.render(4_800);
        assert!(rt.out.iter().all(|v| v.is_finite()), "no NaN reaches the output");
        assert_eq!(resets.load(Relaxed), 1, "reset once, then clean");
        assert!(!rt.tracks[&u].devs[0].faulted);
    }

    /// A drum pad's own effect that sends NaN is reset by itself; the kit keeps playing - it
    /// isn't reset (cutting every drum voice) on every block (#469).
    #[test]
    fn a_nan_from_a_pad_effect_leaves_the_kit_playing() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let mut kit = s.device("drum_kit").expect("kit");
        kit.pads = vec![None; crate::fx::KIT_PADS];
        let ch: Vec<f32> = (0..96_000).map(|i| (i as f32 * 200.0 / 48_000.0 * std::f32::consts::TAU).sin() * 0.5).collect();
        for p in [36, 38] {
            kit.pads[p] = Some(crate::model::AudioRef { path: "hit.wav".into(), data: Some(Arc::new(crate::model::AudioData::new(48_000.0, vec![ch.clone(), ch.clone()]))) });
        }
        let g = s.device("gain").unwrap();
        kit.chains = vec![crate::model::Chain { name: "Kick".into(), devices: vec![g], key_lo: 36, key_hi: 36, ..Default::default() }];
        s.tracks[a].devices.push(kit);
        s.tracks[a].monitor = 0;
        let u = s.tracks[a].uid;
        let mut rt = Rt::new(&s, 48_000.0);
        let resets = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        rt.tracks.get_mut(&u).unwrap().devs[0].chains[0].devs[0].plugin = Box::new(NanUntilReset(resets.clone(), true));
        // the snare (no effects) rings on while the kick's effect goes wrong
        rt.live.push(LiveEv { track: u, on: true, pitch: 38, vel: 127, id: 0 });
        rt.live.push(LiveEv { track: u, on: true, pitch: 36, vel: 127, id: 1 });
        rt.render(2_400);
        rt.tracks.get_mut(&u).unwrap().peak = [0.0; 2];
        rt.render(4_800);
        assert!(rt.out.iter().all(|v| v.is_finite()));
        assert_eq!(resets.load(Relaxed), 1, "the pad's effect is reset, once");
        assert!(rt.tracks[&u].peak[0] > 0.05, "the kit still sounds: {}", rt.tracks[&u].peak[0]);
    }

    /// An effect that holds the sound back by 480 samples (it reports so; its sound is untouched).
    struct Holds;
    impl Plugin for Holds {
        stub_basics!(crate::fx::info("gain").unwrap());
        fn reset(&mut self) {}
        fn latency(&self) -> usize {
            480
        }
        fn process(&mut self, _: &mut [Vec<f32>], _: usize) {}
    }

    /// A device switched off by a failure counts no latency, as it holds nothing back (#345);
    /// a failed rack passes its sound through rather than running on uncounted (#358).
    #[test]
    fn a_failed_device_or_rack_holds_nothing_back() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let g = s.device("gain").unwrap();
        s.tracks[a].devices.push(g);
        let u = s.tracks[a].uid;
        let mut rt = Rt::new(&s, 48_000.0);
        let d = &mut rt.tracks.get_mut(&u).unwrap().devs[0];
        d.plugin = Box::new(Holds);
        assert_eq!(dev_latency(d, 48_000.0, 0), 480);
        d.faulted = true;
        assert_eq!(dev_latency(d, 48_000.0, 0), 0, "a failed device counts none");
        // a rack turning the synth 40 dB down: once failed, the synth is heard at full level
        let peak = |fail: bool| -> f32 {
            let mut s = Song::empty();
            let m = s.add_track(TrackKind::Midi, 0);
            let mut g = s.device("gain").unwrap();
            g.set("gain", -40.0);
            let mut rack = s.device("rack").unwrap();
            rack.chains = vec![crate::model::Chain { name: "Quiet".into(), devices: vec![g], ..Default::default() }];
            let synth = s.device("subtractive_synth").unwrap();
            s.tracks[m].devices = vec![synth, rack];
            s.tracks[m].monitor = 0;
            let u = s.tracks[m].uid;
            let mut rt = Rt::new(&s, 48_000.0);
            rt.tracks.get_mut(&u).unwrap().devs[1].faulted = fail;
            rt.live.push(LiveEv { track: u, on: true, pitch: 60, vel: 127, id: 0 });
            rt.render(4_800);
            rt.tracks.get_mut(&u).unwrap().peak = [0.0; 2];
            rt.render(4_800);
            rt.tracks[&u].peak[0]
        };
        let (on, failed) = (peak(false), peak(true));
        assert!(failed > on * 20.0, "the failed rack passes the sound through: {on} -> {failed}");
    }

    /// An instrument whose code panics on a note.
    struct BreaksOnNote;
    impl Plugin for BreaksOnNote {
        stub_basics!(crate::fx::info("subtractive_synth").unwrap());
        fn reset(&mut self) {}
        fn note_on(&mut self, _: usize, _: u8, _: u8) {
            panic!("a synth broke on a note (on purpose, in a test)");
        }
        fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
            for c in io.iter_mut() {
                c[..frames].fill(0.0);
            }
        }
    }

    /// A device that also fails when it is reset.
    struct BreaksOnReset;
    impl Plugin for BreaksOnReset {
        stub_basics!(crate::fx::info("gain").unwrap());
        fn reset(&mut self) {
            panic!("a device broke on reset (on purpose, in a test)");
        }
        fn process(&mut self, _: &mut [Vec<f32>], _: usize) {
            panic!("a device broke (on purpose, in a test)");
        }
    }

    /// An instrument that panics when it lets go of its notes.
    struct BreaksOnNotesOff;
    impl Plugin for BreaksOnNotesOff {
        stub_basics!(crate::fx::info("gain").unwrap());
        fn reset(&mut self) {}
        fn all_notes_off(&mut self) {
            panic!("a synth broke letting go of its notes (on purpose, in a test)");
        }
        fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
            for c in io.iter_mut() {
                c[..frames].fill(0.0);
            }
        }
    }

    /// Switching off an instrument whose `all_notes_off` panics marks it faulted and counts the
    /// panic, as every other caught panic is, so the interface shows it (#575).
    #[test]
    fn a_panic_switching_off_an_instrument_is_counted() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = Song::empty();
        let m = s.add_track(TrackKind::Midi, 0);
        let synth = s.device("subtractive_synth").unwrap();
        s.tracks[m].devices.push(synth);
        s.tracks[m].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        let u = s.tracks[m].uid;
        rt.tracks.get_mut(&u).unwrap().devs[0].plugin = Box::new(BreaksOnNotesOff);
        rt.render(1_024);
        assert!(!rt.tracks[&u].devs[0].faulted);
        let before = panics_here();
        s.tracks[m].devices[0].on = false;
        rt.sync(&s);
        assert!(rt.tracks[&u].devs[0].faulted);
        assert_eq!(panics_here() - before, 1, "the panic is counted");
    }

    /// Switching off a crashed device whose reset fails too never takes the interface down; the
    /// failed retry is counted once and not tried again on every later edit (#344, #357).
    #[test]
    fn a_device_failing_on_reset_is_retried_once() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        s.tracks[a].devices.push(crate::model::Device::new(900, "gain").unwrap());
        s.fix();
        let u = s.tracks[a].uid;
        let mut rt = Rt::new(&s, 48_000.0);
        rt.tracks.get_mut(&u).unwrap().devs[0].plugin = Box::new(BreaksOnReset);
        rt.render(1_024);
        assert!(rt.tracks[&u].devs[0].faulted);
        let before = panics_here();
        s.tracks[a].devices[0].on = false;
        for _ in 0..5 {
            rt.sync(&s);
        }
        assert!(rt.tracks[&u].devs[0].faulted, "it stays off");
        assert_eq!(panics_here() - before, 1, "one retry, counted once");
    }

    /// An instrument that panics on a note is switched off once, not caught again on every
    /// block with a note (#343).
    #[test]
    fn an_instrument_failing_on_a_note_is_switched_off() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = Song::empty();
        let m = s.add_track(TrackKind::Midi, 0);
        let synth = s.device("subtractive_synth").unwrap();
        s.tracks[m].devices.push(synth);
        s.tracks[m].monitor = 0;
        let mut rt = Rt::new(&s, 48_000.0);
        let u = s.tracks[m].uid;
        rt.tracks.get_mut(&u).unwrap().devs[0].plugin = Box::new(BreaksOnNote);
        let before = panics_here();
        for k in 0..4 {
            rt.live.push(LiveEv { track: u, on: true, pitch: 60 + k, vel: 100, id: 0 });
            rt.render(1_024);
        }
        assert!(rt.tracks[&u].devs[0].faulted);
        assert_eq!(panics_here() - before, 1);
    }

    /// A device whose code panics - on a track rendered on one thread, on a return, on the Main
    /// track - never stops the audio: the block goes on, that sound is silent (#1, #227).
    #[test]
    fn a_panicking_device_never_stops_the_audio() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        {
            let t = &mut s.tracks[a];
            t.devices.push(crate::model::Device::new(900, "gain").unwrap());
        }
        s.add_return();
        let r = s.returns.len() - 1;
        s.returns[r].devices.push(crate::model::Device::new(901, "gain").unwrap());
        s.master.devices.push(crate::model::Device::new(902, "gain").unwrap());
        s.fix();
        let mut rt = Rt::new(&s, 48_000.0);
        let (ua, ur, um) = (s.tracks[a].uid, s.returns[r].uid, s.master.uid);
        for u in [ua, ur, um] {
            if let Some(tr) = rt.tracks.get_mut(&u) {
                for d in tr.devs.iter_mut() {
                    d.plugin = Box::new(Breaks);
                }
            }
        }
        // and a synth inside an Instrument Rack's chain on a MIDI track (#316)
        let mut s2 = Song::empty();
        let m = s2.add_track(TrackKind::Midi, 0);
        let mut rack = s2.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "Synth".into(), devices: vec![s2.device("subtractive_synth").unwrap()], ..Default::default() }];
        s2.tracks[m].devices.push(rack);
        s2.tracks[m].monitor = 0;
        let mut rt2 = Rt::new(&s2, 48_000.0);
        let um2 = s2.tracks[m].uid;
        rt2.tracks.get_mut(&um2).unwrap().devs[0].chains[0].devs[0].plugin = Box::new(Breaks);
        // (counted on each engine, not by the process-wide counter, which other tests running
        // alongside add to - #551; what the edit fuzz reads - #550)
        rt2.live.push(LiveEv { track: um2, on: true, pitch: 60, vel: 100, id: 0 });
        rt2.render(4_800);
        rt2.render(4_800);
        assert_eq!(faults(&rt2).0, vec!["subtractive_synth".to_string()], "the racked synth failed, and only it");
        assert!(rt2.tracks[&um2].devs[0].chains[0].devs[0].faulted);
        assert!(rt2.tracks[&um2].devs[0].chains[0].buf.iter().all(|c| !c.is_empty()), "the chain's buffer is put back");
        rt.play();
        rt.render(4_800);
        rt.render(4_800);
        // each of the three failed once and was switched off - not run, and failing, every block
        // (#225)
        // (four devices: a new return comes with its own reverb)
        let broken: usize = [ua, ur, um].iter().map(|u| rt.tracks[u].devs.len()).sum();
        assert_eq!(broken, 4);
        assert_eq!(faults(&rt).0.len(), broken, "each failure caught and the device switched off");
        assert!(rt.out.iter().all(|v| v.is_finite()));
        for u in [ua, ur, um] {
            assert!(rt.tracks[&u].devs.iter().all(|d| d.faulted));
        }
    }
}

#[cfg(test)]
mod rest_tests {
    use super::*;
    use crate::dsp_common::test_util::louder;

    fn dev(kind: &str) -> DevRt {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let d = s.device(kind).unwrap();
        s.tracks[a].devices.push(d);
        let mut rt = Rt::new_offline(&s, 48_000.0);
        let uid = s.tracks[a].uid;
        rt.tracks.get_mut(&uid).unwrap().devs.remove(0)
    }

    #[test]
    fn a_silent_effect_rests_and_wakes_up() {
        let mut d = dev("room_reverb");
        let mut quiet = vec![vec![0.0f32; 256]; 2];
        // a hit, then silence until the tail has died away
        let mut hit = vec![vec![0.0f32; 256]; 2];
        hit[0][0] = 1.0;
        hit[1][0] = 1.0;
        run_effect(&mut d, &mut hit, 256, None);
        for _ in 0..2000 {
            for c in quiet.iter_mut() {
                c.fill(0.0);
            }
            run_effect(&mut d, &mut quiet, 256, None);
        }
        assert!(d.quiet >= 3, "the tail should have died away: {}", d.quiet);
        // sound coming in wakes it at once
        let mut tone = vec![vec![0.5f32; 256]; 2];
        run_effect(&mut d, &mut tone, 256, None);
        assert_eq!(d.quiet, 0);
        // the Looper never rests
        assert!(!may_rest("looper") && may_rest("room_reverb"));
    }

    /// A short hit into a 500 ms echo: the effect stays awake through the silence before the
    /// first repeat, which comes out (#203); with Freeze on it never rests.
    #[test]
    fn an_echo_waits_for_its_first_repeat() {
        let mut d = dev("tempo_echo");
        for (k, v) in [("sync", 0.0), ("time_l", 500.0), ("time_r", 500.0), ("mix", 100.0), ("hp", 20.0)] {
            d.plugin.set_param(k, v);
        }
        let mut heard = 0.0f32;
        for b in 0..120 {
            let mut io = vec![vec![0.0f32; 256]; 2];
            if b == 0 {
                for c in io.iter_mut() {
                    c[..64].fill(0.8);
                }
            }
            run_effect(&mut d, &mut io, 256, None);
            if b * 256 > 20_000 {
                heard = io.iter().flatten().fold(heard, louder);
            }
        }
        assert!(heard > 0.05, "the first repeat comes out: {heard}");
        let mut f = dev("tempo_echo");
        f.plugin.set_param("freeze", 1.0);
        assert_eq!(rest_after(&f, 256), usize::MAX);
    }
}

#[cfg(test)]
mod perf_tests {
    use super::*;

    /// Playing with Threads on Automatic (the default) never asks the system how many cores it
    /// has: on Linux each answer read the cgroup files and asked for memory, once per audio
    /// block (#822).
    #[test]
    fn render_never_asks_how_many_cores() {
        let s = crate::model::demo_song();
        let mut rt = Rt::new(&s, 48_000.0);
        rt.threads_here = 0;
        let before = perf::LOOKUPS.load(std::sync::atomic::Ordering::Relaxed);
        rt.play();
        rt.render(48_000);
        assert_eq!(perf::LOOKUPS.load(std::sync::atomic::Ordering::Relaxed), before, "asked during render");
        let (asked, freed, _) = crate::alloc_count::count(perf::threads);
        assert_eq!((asked, freed), (0, 0), "no memory asked for");
    }
}

#[cfg(test)]
mod parallel_tests {
    use super::*;

    #[test]
    fn sharing_tracks_out_sounds_the_same() {
        let s = crate::model::demo_song();
        // (each engine's own thread count and count of shared blocks: the shared setting is
        // changed by tests running alongside - #83; NaN counts as a difference - #180)
        let render = |threads: usize| -> (Vec<f32>, usize) {
            let mut rt = Rt::new_offline(&s, 48_000.0);
            rt.threads_here = threads;
            rt.back_to_arrangement();
            rt.beat = 0.0;
            rt.playing = true;
            let mut out = vec![];
            for _ in 0..40 {
                rt.render(512);
                out.extend_from_slice(&rt.out[..1024]);
            }
            (out, rt.blocks_shared)
        };
        let (one, none) = render(1);
        let (four, shared) = render(4);
        assert!(one.iter().any(|v| v.abs() > 1e-4), "the demo plays");
        assert_eq!(none, 0, "one thread shares nothing out");
        assert!(shared > 0, "four threads share the demo out");
        let worst = super::worst_difference(&one, &four);
        assert!(worst < 1e-6, "differs by {worst}");
    }

    /// A worker job that panics outside the devices' own guard leaves its track's controller
    /// list as it was, room and all: lost in the panic, the next block grew it again on the
    /// audio thread (#574).
    #[test]
    fn a_panicking_job_keeps_its_tracks_controller_room() {
        let mut s = Song::empty();
        for k in 0..3 {
            let a = s.add_track(TrackKind::Audio, k);
            let g = s.device("gain").unwrap();
            s.tracks[a].devices.push(g);
        }
        s.fix();
        let mut rt = Rt::new(&s, 48_000.0);
        let pool = Pool::new(2);
        let transport = Transport { playing: true, recording: false, tempo: 120.0, numerator: 4, denominator: 4, samples: 0, seconds: 0.0, quarters: 0.0, bar_start: 0.0, bar: 0 };
        let sc_bus: HashMap<u64, Vec<Vec<f32>>> = HashMap::new();
        let ctx = DevCtx { song: &s, frame0: 0, sr: 48_000.0, n: CHUNK, sc_bus: &sc_bus };
        let uid = s.tracks[1].uid;
        rt.tracks.get_mut(&uid).unwrap().ctl.reserve(64);
        let room = rt.tracks[&uid].ctl.capacity();
        let panics0 = rt.tracks[&uid].panics;
        let target = rt.tracks.get_mut(&uid).unwrap() as *mut TrackRt as usize;
        let jobs: Vec<DevJob> = s.tracks.iter().map(|t| DevJob { tr: rt.tracks.get_mut(&t.uid).unwrap() as *mut TrackRt, t, ctx: &ctx, place: (transport, 0.0) }).collect();
        PANIC_JOB_TR.store(target, Relaxed);
        pool.run(&jobs);
        PANIC_JOB_TR.store(0, Relaxed);
        assert!(rt.tracks[&uid].panics > panics0, "the job panicked");
        assert!(rt.tracks[&uid].ctl.capacity() >= room, "the list kept its room: {} of {room}", rt.tracks[&uid].ctl.capacity());
    }

    /// The pool shares a block's tracks out and runs the calling thread's share without asking
    /// for memory on it (#5).
    #[test]
    fn the_pool_asks_for_no_memory() {
        let mut s = Song::empty();
        for k in 0..12 {
            let a = s.add_track(TrackKind::Audio, k);
            let g = s.device("gain").unwrap();
            s.tracks[a].devices.push(g);
        }
        s.fix();
        let mut rt = Rt::new(&s, 48_000.0);
        let pool = Pool::new(2);
        let transport = Transport { playing: true, recording: false, tempo: 120.0, numerator: 4, denominator: 4, samples: 0, seconds: 0.0, quarters: 0.0, bar_start: 0.0, bar: 0 };
        let sc_bus: HashMap<u64, Vec<Vec<f32>>> = HashMap::new();
        let ctx = DevCtx { song: &s, frame0: 0, sr: 48_000.0, n: CHUNK, sc_bus: &sc_bus };
        let jobs: Vec<DevJob> = s.tracks.iter().map(|t| DevJob { tr: rt.tracks.get_mut(&t.uid).unwrap() as *mut TrackRt, t, ctx: &ctx, place: (transport, 0.0) }).collect();
        // (once to settle the workers, then counted)
        pool.run(&jobs);
        for _ in 0..20 {
            let (allocs, frees, ()) = crate::alloc_count::count(|| pool.run(&jobs));
            assert_eq!((allocs, frees), (0, 0), "the calling thread asks for no memory");
        }
    }
}

#[cfg(test)]
mod wave_tests {
    use super::*;

    /// The demo song with a group (tracks 1 and 2), a sidechained compressor on track 3 keyed
    /// from track 1, and track 4 taking its audio from track 3.
    fn tangled() -> Song {
        let mut s = crate::model::demo_song();
        let key = s.tracks[0].uid;
        let mut comp = s.device("compressor").unwrap();
        comp.sidechain = Some(key);
        s.tracks[2].devices.push(comp);
        let from = crate::model::track_tag(2, &s.tracks[2]);
        s.tracks[3].input = from;
        s.tracks[3].monitor = 0;
        s.group_tracks(&[0, 1]);
        s
    }

    #[test]
    fn waves_keep_every_track_after_what_it_needs() {
        let s = tangled();
        let plan = crate::model::routing_plan(&s);
        let order: Vec<usize> = if plan.is_plain() { (0..s.tracks.len()).collect() } else { plan.order.clone() };
        let waves = track_waves(&s, &plan, &order);
        let wave_of = |ti: usize| waves.iter().position(|w| w.contains(&ti)).unwrap();
        // every track is in exactly one wave
        assert_eq!(waves.iter().map(Vec::len).sum::<usize>(), s.tracks.len());
        // a group comes after its members
        let g = s.tracks.iter().position(|t| t.is_group).unwrap();
        for (i, t) in s.tracks.iter().enumerate() {
            if t.group == Some(s.tracks[g].uid) {
                assert!(wave_of(i) < wave_of(g), "member {i} not before its group");
            }
        }
        assert!(waves.len() >= 2 && waves.iter().any(|w| w.len() >= 2), "{waves:?}");
    }

    #[test]
    fn groups_sidechains_and_routing_share_out_and_sound_the_same() {
        let s = tangled();
        let render = |threads: usize| -> (Vec<f32>, usize) {
            let mut rt = Rt::new_offline(&s, 48_000.0);
            rt.threads_here = threads;
            rt.back_to_arrangement();
            rt.beat = 16.0;
            rt.playing = true;
            let mut out = vec![];
            for _ in 0..60 {
                rt.render(512);
                out.extend_from_slice(&rt.out[..1024]);
            }
            (out, rt.blocks_shared)
        };
        let (one, none) = render(1);
        let (eight, shared) = render(8);
        assert!(one.iter().any(|v| v.abs() > 1e-4), "it plays");
        assert_eq!(none, 0, "one thread shares nothing out");
        assert!(shared > 0, "the tangled Set was shared out");
        let worst = super::worst_difference(&one, &eight);
        assert!(worst < 1e-6, "differs by {worst}");
    }
}

/// The largest difference between two renders; infinite if either has a value that isn't a
/// number (`max` drops NaN - #180).
#[cfg(test)]
pub(crate) fn worst_difference(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.iter().chain(b).any(|x| !x.is_finite()) {
        return f32::INFINITY;
    }
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max)
}

/// The export writers by extension, for `codec_tests` (`bits` is the bit rate in kbps for MP3).
#[cfg(test)]
pub fn write_file_for_tests(ext: &str, data: &[f32], ch: usize, path: &str, sr: u32, bits: u16) -> Result<(), String> {
    match ext {
        "flac" => write_flac_ch(data, ch, path, sr, bits),
        "mp3" => write_mp3(data, path, sr, bits as u32),
        "aiff" => write_other(ExportFormat::Aiff, data, ch, path, sr, bits, 0),
        "alac" => write_other(ExportFormat::Alac, data, ch, path, sr, bits, 0),
        "aac" => write_other(ExportFormat::Aac, data, ch, path, sr, 16, bits as u32),
        "ogg" => write_other(ExportFormat::Ogg, data, ch, path, sr, 16, bits as u32),
        _ => write_wav_ch(data, ch as u16, path, sr, bits),
    }
}

/// The live engine never starts worker threads in the audio callback: it asks, works the block
/// through itself meanwhile, and the screen starts them and hands them over (#19).
#[cfg(test)]
mod pool_handover_tests {
    use super::*;

    #[test]
    fn worker_threads_are_started_off_the_audio_thread() {
        let s = crate::model::demo_song();
        let e = Engine::new(&s);
        {
            let mut rt = e.lock();
            assert!(!rt.offline);
            rt.threads_here = 4;
            rt.back_to_arrangement();
            rt.playing = true;
            rt.render(512);
            assert!(rt.pool.is_none(), "no threads started in the callback");
            assert_eq!(rt.blocks_shared, 0, "worked through on this thread meanwhile");
        }
        e.keep_pool();
        let mut rt = e.lock();
        assert_eq!(rt.pool.as_ref().map(|p| p.workers()), Some(3), "handed over");
        for _ in 0..8 {
            rt.render(512);
        }
        assert!(rt.blocks_shared > 0, "then shared out");
    }
}

/// Sending MIDI to outside gear never waits or asks for memory on the audio thread: the queue
/// is of fixed size and drops what doesn't fit when the port is stuck (#30).
#[cfg(test)]
mod midi_out_queue_tests {
    use super::*;

    #[test]
    fn a_stuck_port_drops_messages_without_waiting() {
        let (tx, rx) = std::sync::mpsc::sync_channel::<crate::midi_out::OutMsg>(crate::midi_out::QUEUE);
        let events: Vec<Ev> = (0..600).map(|k| Ev { offset: 0, on: k % 3 != 2, pitch: (k % 128) as u8, vel: 100, id: 0 }).collect();
        let (mut ext_on, mut pedals) = (Vec::with_capacity(EXT_ON_MAX), Vec::with_capacity(EXT_PEDALS));
        // (nobody reads: after the queue fills, the rest are dropped, and nothing waits)
        let mut later = std::collections::VecDeque::with_capacity(LATER_ROOM);
        let (allocs, frees, ()) = crate::alloc_count::count(|| {
            let mut out = Out { tx: Some(&tx), later: &mut later, now: 0, track: 1 };
            for _ in 0..20 {
                send_midi_out(&mut out, (0, 0, 0), &[(0, [0xB0, 7, 100])], &events, &mut ext_on, &mut pedals);
            }
        });
        assert_eq!((allocs, frees), (0, 0));
        assert!(ext_on.len() <= EXT_ON_MAX);
        assert_eq!(rx.try_iter().count(), crate::midi_out::QUEUE, "the queue full, the rest dropped");
    }
}

/// An export and a track render last as long as the Set plays them, following its tempo lane:
/// sized by the Set's tempo alone, a song slowing down was cut short (#208).
#[cfg(test)]
mod tempo_lane_render_tests {
    use super::*;
    use crate::dsp_common::test_util::louder;

    fn slowing_song() -> Song {
        let mut s = Song::empty();
        s.tempo = 120.0;
        let t = s.add_track(TrackKind::Midi, 0);
        let mut c = Clip::midi("c", [0, 0, 0], 8.0);
        c.notes.push(Note { pitch: 60, start: 0.0, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        s.tracks[t].arrangement.push(ArrClip::new(0.0, 8.0, c));
        // the lane holds 60 BPM throughout: 8 beats take 8 s, not the 4 s 120 BPM would
        s.master.auto.push(crate::model::tempo_lane(&[(0.0, 60.0, 0.0)]));
        s
    }

    /// A track's stem (Export Audio with stems) follows the tempo lane as the whole mix does:
    /// it was played at the fixed Set tempo, half as long here, and out of step (#761).
    #[test]
    fn a_stem_follows_the_tempo_lane() {
        let s = slowing_song();
        let td = crate::test_dir::TestDir::new("stem-lane");
        let opts = ExportOpts { sr: 48_000, bits: 32, tail_secs: 0.0, ..Default::default() };
        let main = export_by(&s, &td.join("main.wav").to_string_lossy(), &opts, None).expect("the mix").secs;
        let stem = export_by(&stem_song(&s, 0), &td.join("stem.wav").to_string_lossy(), &opts, None).expect("the stem").secs;
        assert!((stem - main).abs() < 0.05, "the stem lasts as long as the mix: {stem} s against {main} s");
    }

    #[test]
    fn renders_follow_the_tempo_lane() {
        let s = slowing_song();
        assert!((crate::model::secs_between(&s, 0.0, 8.0) - 8.0).abs() < 1e-6);
        let dir = crate::test_dir::TestDir::new("lane");
        let path = dir.join("x.wav");
        let opts = ExportOpts { sr: 48_000, bits: 32, tail_secs: 0.0, ..Default::default() };
        let secs = export_by(&s, &path.to_string_lossy(), &opts, None).expect("exports").secs;
        assert!((secs - 8.0).abs() < 0.05, "the whole song: {secs} s");
        let (data, beats) = render_track(&s, 0, 48_000).expect("renders");
        assert!((data.len() as f64 / 2.0 / 48_000.0 - 10.0).abs() < 0.05, "8 s and the 2 s tail: {}", data.len() / 2);
        assert!((beats - 10.0).abs() < 1e-6, "its length in beats at the lane's tempo: {beats}");
        // a looping session clip is cut and folded where the render ends it: 4 beats at the
        // lane's 60 BPM are 4 s, not the 2 s the Set's 120 BPM would give (#599)
        let mut s = slowing_song();
        let mut c = Clip::midi("loop", [0, 0, 0], 4.0);
        c.looping = true;
        c.notes.push(Note { pitch: 60, start: 3.0, len: 0.5, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
        s.tracks[0].slots[0] = Some(c);
        let synth = s.device("subtractive_synth").unwrap();
        s.tracks[0].devices.push(synth);
        let (data, beats) = render_session_clip(&s, 0, 0, 48_000).expect("renders");
        assert!((beats - 4.0).abs() < 1e-9);
        assert_eq!(data.len() / 2, 4 * 48_000, "4 s of loop");
        // the note at beat 3 (3 s in) is there, not folded away
        let at3 = data[3 * 48_000 * 2..(3 * 48_000 + 12_000) * 2].iter().fold(0.0f32, louder);
        assert!(at3 > 1e-3, "the note at beat 3 sounds at 3 s: {at3}");
    }
}

/// A take records into chunks made ahead: nothing is grown and copied in the audio callback, and
/// the take comes out whole (#18).
#[cfg(test)]
mod take_chunk_tests {
    use super::*;

    #[test]
    fn a_long_take_fills_chunks_made_ahead() {
        let secs = 30;
        let mut spare: Vec<Vec<f32>> = (0..secs + 1).map(|_| Vec::with_capacity(TAKE_CHUNK)).collect();
        let mut take = Take::default();
        let frames = secs * TAKE_CHUNK / 2;
        let (allocs, frees, ()) = crate::alloc_count::count(|| {
            for i in 0..frames {
                take.push2(i as f32, -(i as f32), &mut spare);
            }
        });
        // (only the short list of chunks grows: a handful, never a copy of the audio)
        assert!(allocs <= 8 && frees <= 8, "{allocs} allocations, {frees} frees");
        assert!(take.chunks.iter().all(|c| c.capacity() == TAKE_CHUNK), "no chunk grew");
        let v = take.into_vec();
        assert_eq!(v.len(), frames * 2);
        assert!(v.chunks(2).enumerate().all(|(i, f)| f[0] == i as f32 && f[1] == -(i as f32)), "in order");
    }

    /// A long recording asks for no memory in `render` from its very first block: its chunk list
    /// is one the screen made ahead, and grown there, past 256 chunks too (#822: the list was made
    /// on the first recording block and grown at chunk 257, in the audio callback).
    #[test]
    fn a_long_recording_asks_for_no_memory_in_render() {
        use std::sync::Arc;
        let mut song = crate::model::Song::empty();
        let ti = song.add_track(crate::model::TrackKind::Audio, 0);
        song.fix();
        song.tracks[ti].arm = true;
        let uid = song.tracks[ti].uid;
        let e = Engine::new(&song);
        {
            let mut rt = e.lock();
            rt.sync(&song);
            rt.input_fifo = Some(Arc::new(super::InputRing::from_frames(&[[0.25f32, -0.25]; 4096])));
            rt.playing = true;
        }
        let sr = e.lock().sr as usize;
        // (warmed up playing first, as the other no-memory tests are; then recording starts)
        for _ in 0..2 {
            e.lock().render(sr);
        }
        e.lock().rec_on = true;
        e.keep_take_room(1);
        let mut asked = (0usize, 0usize);
        // (one chunk a second: past the 512 its first list holds)
        for k in 0..600 {
            e.keep_take_room(1);
            let mut rt = e.lock();
            let (a, f, ()) = crate::alloc_count::count(|| rt.render(sr));
            if a + f > 0 && asked == (0, 0) {
                asked = (a, f);
                assert_eq!((a, f), (0, 0), "render asked for memory at second {k}");
            }
        }
        let chunks = e.lock().takes.get(&uid).map(|t| t.1.chunks.len()).unwrap_or(0);
        assert!(chunks > TAKE_LIST_ROOM, "the take is {chunks} chunks long: past its first list's room");
    }

    /// The screen keeps two chunks ready for each armed track, and two more.
    #[test]
    fn room_is_made_for_each_armed_track() {
        let e = Engine::new(&Song::empty());
        e.keep_take_room(3);
        // (4 s at 48 kHz is 4 chunks a track: 3 tracks and 2 more)
        assert_eq!(e.lock().spare_chunks.len(), 14);
        assert!(e.lock().spare_chunks.iter().all(|c| c.capacity() == TAKE_CHUNK));
        e.keep_take_room(1);
        assert_eq!(e.lock().spare_chunks.len(), 14, "none taken back");
    }
}

#[cfg(test)]
/// Playing a Set asks for no memory on the audio thread, block after block: the demo Sets, and
/// one with an Arpeggiator, Chord and Echo, a rack of two chains, an LFO mapped to the synth and
/// sends to the returns (#20).
mod playing_alloc_tests {
    use super::*;

    /// The Sets the no-memory tests play: the demos, a busy track, one recording, one routed.
    fn test_sets() -> Vec<(&'static str, Song)> {
        let busy = {
            let mut s = crate::model::demo_song();
            let mut t = Track::new(s.uid(), "busy", TrackKind::Midi, [0, 0, 0]);
            let mut c = Clip::midi("c", [0, 0, 0], 4.0);
            for k in 0..8 {
                c.notes.push(Note { pitch: 60 + k as u8, start: k as f64 * 0.5, len: 1.0, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            }
            c.looping = true;
            t.arrangement.push(ArrClip::new(0.0, 64.0, c));
            for k in ["midi_arp", "midi_chord", "midi_echo"] {
                t.devices.push(s.device(k).unwrap());
            }
            let synth = s.device("subtractive_synth").unwrap();
            let su = synth.uid;
            t.devices.push(synth);
            let mut rack = s.device("rack").unwrap();
            rack.chains = vec![crate::model::Chain::default(), crate::model::Chain::default()];
            rack.chains[0].devices.push(s.device("chorus").unwrap());
            rack.chains[1].devices.push(s.device("tempo_echo").unwrap());
            t.devices.push(rack);
            let mut lfo = s.device("mod_lfo").unwrap();
            lfo.toggle_mod_target((su, 3));
            t.devices.push(lfo);
            t.sends = vec![0.5; s.returns.len()];
            s.tracks.push(t);
            s.fix();
            s
        };
        // a track hearing and recording the input
        let recording = {
            let mut s = Song::empty();
            let ti = s.add_track(TrackKind::Audio, 0);
            s.fix();
            s.tracks[ti].arm = true;
            s.tracks[ti].monitor = 0;
            s
        };
        // routing between tracks: the lead plays into 2-Bus (Audio To), 3-Print takes 2-Bus's
        // sound (Audio From), and a compressor in a rack on 2-Bus is keyed by the lead (#571)
        let routed = {
            let mut s = Song::empty();
            let a = s.add_track(TrackKind::Midi, 0);
            let b = s.add_track(TrackKind::Audio, 1);
            let c = s.add_track(TrackKind::Audio, 2);
            s.tracks[a].name = "Lead".into();
            s.tracks[b].name = "Bus".into();
            s.tracks[c].name = "Print".into();
            let synth = s.device("subtractive_synth").unwrap();
            s.tracks[a].devices.push(synth);
            let mut clip = Clip::midi("c", [0, 0, 0], 4.0);
            for k in 0..8 {
                clip.notes.push(Note { pitch: 60 + k as u8, start: k as f64 * 0.5, len: 0.4, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            }
            clip.looping = true;
            s.tracks[a].arrangement.push(ArrClip::new(0.0, 64.0, clip));
            s.tracks[a].output = "2-Bus".into();
            s.tracks[c].input = "2-Bus".into();
            let lead = s.tracks[a].uid;
            let mut comp = s.device("compressor").unwrap();
            comp.sidechain = Some(lead);
            let mut rack = s.device("rack").unwrap();
            rack.chains = vec![crate::model::Chain { name: "Duck".into(), devices: vec![comp], ..Default::default() }];
            s.tracks[b].devices.push(rack);
            // ...and notes passed on: an arpeggiator track with no instrument plays into Keys
            // (MIDI To), which hears it (#594)
            let d = s.add_track(TrackKind::Midi, 3);
            let e = s.add_track(TrackKind::Midi, 4);
            s.tracks[d].name = "Arp".into();
            s.tracks[e].name = "Keys".into();
            let mut arp_clip = Clip::midi("a", [0, 0, 0], 4.0);
            for k in 0..16 {
                arp_clip.notes.push(Note { pitch: 48 + k as u8, start: k as f64 * 0.25, len: 0.2, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            }
            arp_clip.looping = true;
            s.tracks[d].arrangement.push(ArrClip::new(0.0, 64.0, arp_clip));
            let arp = s.device("midi_arp").unwrap();
            s.tracks[d].devices.push(arp);
            s.tracks[d].output = format!("{}-Keys", e + 1);
            let keys_synth = s.device("subtractive_synth").unwrap();
            s.tracks[e].devices.push(keys_synth);
            s.tracks[e].monitor = 0;
            s.fix();
            assert_eq!(crate::model::routing_plan(&s).midi_to[d], Some(e), "Arp plays into Keys");
            s
        };
        vec![("demo", crate::model::demo_song()), ("demo3", crate::demo_song3::song()), ("busy", busy), ("recording", recording), ("routed", routed)]
    }

    /// An engine for `s` as the no-memory tests play it (the recording one fed input).
    fn test_rt(name: &str, s: &Song) -> Rt {
        let mut rt = Rt::new_offline(s, 48_000.0);
        if name == "recording" {
            rt.sync(s);
            rt.input_fifo = Some(Arc::new(InputRing::from_frames(&vec![[0.25f32, -0.25]; 700 * 512])));
            rt.rec_on = true;
            rt.spare_chunks.extend((0..16).map(|_| Vec::with_capacity(TAKE_CHUNK)));
            // (and the chunk lists, as `keep_take_room` makes them - #822)
            rt.spare_lists.extend((0..2).map(|_| Vec::with_capacity(TAKE_LIST_ROOM)));
        }
        rt.threads_here = 1;
        rt.back_to_arrangement();
        rt.playing = true;
        rt
    }

    #[test]
    fn playing_asks_for_no_memory() {
        for (name, s) in test_sets() {
            let mut rt = test_rt(name, &s);
            // (the lists that grow to their working size do so first)
            for _ in 0..200 {
                rt.render(512);
            }
            let (allocs, frees, ()) = crate::alloc_count::count(|| {
                for _ in 0..400 {
                    rt.render(512);
                }
            });
            assert_eq!((allocs, frees), (0, 0), "{name}: 400 blocks");
        }
    }

    /// A knob dragged while playing hands the Set over every frame: the blocks between the
    /// hand-overs ask for no memory - the routing plan and Delay Compensation are worked out
    /// in the hand-over, not in the audio callback (#593).
    #[test]
    fn a_knob_drag_asks_for_no_memory() {
        for (name, mut s) in test_sets() {
            let mut rt = test_rt(name, &s);
            for _ in 0..200 {
                rt.render(512);
            }
            let mut total = (0, 0);
            for step in 0..60 {
                // (the screen's side: the edit and the hand-over, not counted)
                s.tracks[0].volume_db = -(step as f32) * 0.1;
                s.tracks[0].pan = (step as f32 * 0.01).min(1.0);
                rt.sync(&s);
                let (allocs, frees, ()) = crate::alloc_count::count(|| {
                    for _ in 0..2 {
                        rt.render(512);
                    }
                });
                total.0 += allocs;
                total.1 += frees;
            }
            assert_eq!(total, (0, 0), "{name}: 60 hand-overs, 2 blocks after each");
        }
    }

    /// No MIDI effect asks the audio thread for memory the first times it plays thick chords, nor do the live keys held (#1756).
    #[test]
    fn midi_effects_have_their_room_before_they_play() {
        let kinds: Vec<&str> = crate::fx::midi_effects().iter().map(|d| d.id).collect();
        assert!(kinds.len() > 12 && kinds.contains(&"midi_echo"), "{kinds:?}");
        for live in [false, true] {
            for kind in std::iter::once("").chain(kinds.iter().copied()) {
                let mut s = Song::empty();
                let t = s.add_track(TrackKind::Midi, 0);
                let mut devs = vec![];
                if !kind.is_empty() {
                    let mut d = s.device(kind).unwrap();
                    for (id, v) in [("repeats", 8.0), ("octaves", 8.0), ("feedback", 90.0), ("style", 8.0), ("spread", 40.0), ("timing", 80.0), ("trigger", 1.0), ("modwheel", 40.0)] {
                        if d.info().unwrap().params.iter().any(|p| p.id == id) {
                            d.set(id, v);
                        }
                    }
                    devs.push(d);
                }
                // (nothing to hear: the notes alone are counted, not a synth's voices)
                s.tracks[t].devices = devs;
                s.tracks[t].monitor = if live { 0 } else { 1 };
                let mut c = Clip::midi("thick", [0, 0, 0], 4.0);
                for k in 0..16 {
                    for p in 0..(if live { 0 } else { 12u8 }) {
                        c.notes.push(crate::model::Note { pitch: 40 + p, start: k as f64 * 0.25, len: 0.2, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
                    }
                }
                s.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
                s.fix();
                let uid = s.tracks[t].uid;
                let mut rt = test_rt("room", &s);
                rt.render(128);
                rt.live.reserve(128);
                let mut total = (0, 0);
                for block in 0..700u32 {
                    if live && block % 100 < 80 {
                        // (100 keys down, two at a time, then up again)
                        let (k, on) = (block % 40 * 2, block % 100 < 40);
                        for k in k..k + 2 {
                            rt.live.push(LiveEv { track: uid, pitch: 20 + k as u8, vel: if on { 90 } else { 0 }, on, id: 1 + block / 100 * 100 + k });
                        }
                    }
                    let (allocs, frees, ()) = crate::alloc_count::count(|| rt.render(128));
                    total = (total.0 + allocs, total.1 + frees);
                }
                assert_eq!(total, (0, 0), "{kind}, live keys: {live}");
            }
        }
        // (fingers of their own each, as an MPE keyboard's or a mapped script's, none of them let go)
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Midi, 0);
        s.tracks[t].devices.clear();
        s.tracks[t].monitor = 0;
        let uid = s.tracks[t].uid;
        let mut rt = test_rt("room", &s);
        rt.render(128);
        rt.live.reserve(128);
        for block in 0..50u32 {
            for k in 0..20 {
                rt.live.push(LiveEv { track: uid, pitch: 40 + k as u8, vel: 90, on: true, id: 1 + block * 20 + k });
            }
            let (allocs, frees, ()) = crate::alloc_count::count(|| rt.render(128));
            assert_eq!((allocs, frees), (0, 0), "block {block}");
        }
        assert_eq!(rt.tracks[&uid].live_held.len(), LIVE_HELD);
    }

    /// Busy chords through a two-chain MIDI Effect Rack, Strum, CC Control and Latch ask the
    /// audio thread for no memory: each keeps its lists from block to block (#645, #20).
    #[test]
    fn midi_effects_on_busy_chords_ask_for_no_memory() {
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Midi, 0);
        let mut rack = s.device("rack").unwrap();
        let (pitch, chord) = (s.device("midi_pitch").unwrap(), s.device("midi_chord").unwrap());
        rack.chains = vec![
            crate::model::Chain { name: "Up".into(), devices: vec![pitch], ..Default::default() },
            crate::model::Chain { name: "Chord".into(), devices: vec![chord], ..Default::default() },
        ];
        let mut strum = s.device("midi_strum").unwrap();
        strum.set("spread", 5.0);
        let cc = s.device("midi_cc").unwrap();
        let mut bounce = s.device("midi_bounce").unwrap();
        bounce.set("rate", 2.0);
        let latch = s.device("midi_latch").unwrap();
        let synth = s.device("subtractive_synth").unwrap();
        s.tracks[t].devices = vec![rack, strum, cc, bounce, latch, synth];
        // a three-note chord on every sixteenth
        let mut c = Clip::midi("busy", [0, 0, 0], 4.0);
        for k in 0..16 {
            for p in [60u8, 64, 67] {
                c.notes.push(crate::model::Note { pitch: p, start: k as f64 * 0.25, len: 0.2, vel: 100, prob: 1.0, vel_dev: 0, expr: Default::default(), off: false });
            }
        }
        s.tracks[t].arrangement = vec![ArrClip::new(0.0, 4.0, c)];
        s.loop_on = true;
        s.loop_start = 0.0;
        s.loop_len = 4.0;
        s.fix();
        // (as the other tests here: all the work on this thread, where it is counted)
        let mut rt = test_rt("midi effects", &s);
        for _ in 0..400 {
            rt.render(128);
        }
        let mut total = (0, 0);
        for step in 0..40 {
            // (CC Control moving: it sends its messages each block it changes)
            let d = s.tracks[t].devices.iter_mut().find(|d| d.kind == "midi_cc").unwrap();
            d.set("modwheel", (step % 2) as f32 * 64.0);
            rt.sync(&s);
            let (allocs, frees, ()) = crate::alloc_count::count(|| {
                for _ in 0..8 {
                    rt.render(128);
                }
            });
            total.0 += allocs;
            total.1 += frees;
        }
        assert_eq!(total, (0, 0), "40 times 8 blocks of busy chords");
        // Bounce's copies still to come have their room before anything plays: the 400 blocks above
        // let a list that began with none grow first, unseen (#1253)
        let waiting = |rt: &Rt| {
            let d = rt.tracks[&s.tracks[t].uid].devs.iter().find(|d| d.kind == "midi_bounce").unwrap();
            (d.mfx.pending.len(), d.mfx.pending.capacity())
        };
        let mut rt = test_rt("bounce", &s);
        let (_, room) = waiting(&rt);
        let most = (0..1_600).map(|_| {
            rt.render(128);
            waiting(&rt).0
        }).max().unwrap();
        assert!(most > 40 && waiting(&rt).1 == room, "{most} waiting at once: room for {room} made up front, {} at the end", waiting(&rt).1);
    }

    /// Moving Track Delay while playing asks the audio thread for no memory: the line got its
    /// whole room when the Set synced (#572).
    #[test]
    fn moving_track_delay_asks_for_no_memory() {
        let mut s = crate::model::demo_song();
        s.tracks[0].delay_ms = 5.0;
        let rt = Rt::new_offline(&s, 48_000.0);
        let full = ((2.0 * MAX_TRACK_DELAY_MS) * 48_000.0 / 1000.0) as usize;
        let tr = &rt.tracks[&s.tracks[0].uid];
        assert!(tr.dline.len() == 2 && tr.dline.iter().all(|l| l.capacity() >= full), "the whole room, made when the Set synced");
        // every other track and every return too: a negative Track Delay elsewhere, or Delay
        // Compensation, can delay them as well (#580)
        for t in s.tracks.iter().chain(s.returns.iter()) {
            let tr = &rt.tracks[&t.uid];
            assert!(tr.dline.iter().all(|l| l.capacity() >= full), "{}: room for its line", t.name);
        }
        // a line used with one channel, then two at the same length: the new channel is made
        // the right length too, not left empty to be written past (#581)
        let (mut line, mut pos) = (vec![], 0);
        let mut mono = vec![vec![0.5f32; 64]];
        lag_block(&mut line, &mut pos, 100, &mut mono, 64);
        let mut stereo = vec![vec![0.5f32; 64]; 2];
        lag_block(&mut line, &mut pos, 100, &mut stereo, 64);
        assert!(line.len() == 2 && line.iter().all(|l| l.len() == 100));
        // the line taking new lengths within that room - as Track Delay moves - asks for nothing
        let mut line: Vec<Vec<f32>> = (0..2).map(|_| Vec::with_capacity(full)).collect();
        let mut pos = 0;
        let mut buf = vec![vec![0.5f32; 512]; 2];
        let (allocs, frees, ()) = crate::alloc_count::count(|| {
            for samples in [240usize, 1_920, 14_400, 0, 5_760, 21_600] {
                for _ in 0..4 {
                    lag_block(&mut line, &mut pos, samples, &mut buf, 512);
                }
            }
        });
        assert_eq!((allocs, frees), (0, 0));
    }
}

/// The input ring passes frames from one thread to another in order, with no lock and no
/// memory asked for; the reader keeps it to `keep` frames (#21).
#[cfg(test)]
mod input_ring_tests {
    use super::*;

    #[test]
    fn frames_pass_between_threads_in_order() {
        let ring = Arc::new(InputRing::new(1024));
        let w = ring.clone();
        let total = 200_000u32;
        let writer = std::thread::spawn(move || {
            let mut k = 0u32;
            while k < total {
                if w.push([k as f32, -(k as f32)]) {
                    k += 1;
                } else {
                    std::thread::yield_now();
                }
            }
        });
        let mut next = 0u32;
        let (allocs, _, ()) = crate::alloc_count::count(|| {
            while next < total {
                match ring.pop() {
                    Some([l, r]) => {
                        assert_eq!((l, r), (next as f32, -(next as f32)), "in order, none lost");
                        next += 1;
                    }
                    None => std::thread::yield_now(),
                }
            }
        });
        writer.join().unwrap();
        assert_eq!(allocs, 0, "the reader asks for no memory");
        assert!(ring.is_empty());
        // a full ring drops what doesn't fit; the reader keeps the newest `keep`
        let r = InputRing::new(8);
        for k in 0..10 {
            r.push([k as f32, 0.0]);
        }
        assert_eq!(r.len(), 8);
        // (nobody read while it filled: the reader lets the stale input go, and goes on with
        // what comes next - #484)
        r.trim();
        assert!(r.pop().is_none(), "stale input let go");
        r.push([42.0, 0.0]);
        r.trim();
        assert_eq!(r.pop(), Some([42.0, 0.0]), "fresh input heard");
        // the reader keeps it to `keep` frames
        for k in 0..6 {
            r.push([k as f32, 0.0]);
        }
        r.set_keep(3);
        r.trim();
        assert_eq!(r.pop(), Some([3.0, 0.0]));
        r.clear();
        assert!(r.pop().is_none());
    }
}

/// Deleting a rack's first chain keeps the later chains' running devices - their state and
/// tails - instead of making them again under the engine's lock (#207).
#[cfg(test)]
mod rack_chain_keep_tests {
    use super::*;

    fn plugin_at(rt: &Rt, uid: u64, chain: usize) -> usize {
        let d = &rt.tracks[&uid].devs[0].chains[chain].devs[0];
        &*d.plugin as *const dyn soundcraft_dsp::Plugin as *const () as usize
    }

    #[test]
    fn deleting_a_chain_keeps_the_others_devices() {
        let mut s = Song::empty();
        let ti = s.add_track(TrackKind::Audio, 0);
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain::default(), crate::model::Chain::default()];
        rack.chains[0].devices.push(s.device("chorus").unwrap());
        rack.chains[1].devices.push(s.device("tempo_echo").unwrap());
        s.tracks[ti].devices = vec![rack];
        let uid = s.tracks[ti].uid;
        let mut rt = Rt::new_offline(&s, 48_000.0);
        rt.sync(&s);
        let echo = plugin_at(&rt, uid, 1);
        s.tracks[ti].devices[0].chains.remove(0);
        rt.sync(&s);
        assert_eq!(rt.tracks[&uid].devs[0].chains.len(), 1);
        assert_eq!(plugin_at(&rt, uid, 0), echo, "the echo kept running, not made again");
    }
}

/// Solo with groups and returns (#756, #757).
#[cfg(test)]
mod solo_tests {
    use super::*;
    use crate::dsp_common::test_util::louder;

    /// A track playing a held note, and a silent one.
    fn song() -> (Song, usize, usize) {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Midi, 0);
        let b = s.add_track(TrackKind::Midi, 1);
        let synth = s.device("subtractive_synth").unwrap();
        s.tracks[a].devices.push(synth);
        s.tracks[a].monitor = 0;
        (s, a, b)
    }

    /// The loudest sample reaching Main while track `a` plays its note.
    fn main_level(s: &Song, a: usize) -> f32 {
        let mut rt = Rt::new(s, 48_000.0);
        rt.playing = true;
        rt.live.push(LiveEv { track: s.tracks[a].uid, on: true, pitch: 60, vel: 110, id: 0 });
        let mut peak = 0.0f32;
        for _ in 0..20 {
            rt.render(480);
            peak = rt.master_buf.iter().flat_map(|c| c.iter()).fold(peak, louder);
        }
        peak
    }

    /// Soloing a track in a group, or the group, keeps it heard through the group; soloing the
    /// group's other track leaves it quiet (#756).
    #[test]
    fn solo_in_a_group_is_heard_through_it() {
        let (mut s, a, b) = song();
        let g = s.group_tracks(&[a, b]).expect("a group");
        s.fix();
        let a = s.tracks.iter().position(|t| t.devices.iter().any(|d| d.kind == "subtractive_synth")).unwrap();
        let b = (0..s.tracks.len()).find(|&k| k != a && k != g && !s.tracks[k].is_group).unwrap();
        let full = main_level(&s, a);
        assert!(full > 0.01, "the note plays: {full}");
        for (who, what) in [(a, "the track in the group"), (g, "the group")] {
            let mut t = s.clone();
            t.tracks[who].solo = true;
            let heard = main_level(&t, a);
            assert!(heard > full * 0.5, "{what} soloed: heard at {heard} (of {full})");
        }
        let mut t = s.clone();
        t.tracks[b].solo = true;
        assert!(main_level(&t, a) < 1e-4, "the group's other track soloed: this one is quiet");
    }

    /// A track turned off by another one's Solo feeds no return either, which no return soloed leaves heard
    /// (#1747, #1902); the soloed one's own sends still do.
    #[test]
    fn a_track_quiet_by_solo_feeds_no_return() {
        let (mut s, a, b) = song();
        s.add_return();
        s.fix();
        s.tracks[a].sends = vec![1.0];
        // (into the return alone)
        s.tracks[a].output = "Sends Only".into();
        assert!(main_level(&s, a) > 0.01, "through the return");
        let mut t = s.clone();
        t.tracks[b].solo = true;
        assert!(main_level(&t, a) < 1e-4, "the other track soloed");
        let mut t = s.clone();
        t.tracks[a].solo = true;
        assert!(main_level(&t, a) > 0.01, "itself soloed");
    }

    /// A soloed return plays alone: the tracks' own outputs go quiet while their sends still
    /// feed it, and a return they don't send to, soloed, leaves silence (#757).
    #[test]
    fn a_soloed_return_plays_alone() {
        let (mut s, a, _) = song();
        s.add_return();
        s.add_return();
        s.fix();
        s.tracks[a].sends = vec![1.0, 0.0];
        let both = main_level(&s, a);
        assert!(both > 0.01, "the track and its return: {both}");
        let mut t = s.clone();
        t.returns[0].solo = true;
        let alone = main_level(&t, a);
        assert!((alone / both - 0.5).abs() < 0.15, "only the return, fed by the send: {alone} of {both}");
        let mut t = s.clone();
        t.returns[1].solo = true;
        assert!(main_level(&t, a) < 1e-4, "a return nothing is sent to, soloed: silence");
        // (every one soloed, or the only one there is)
        t.returns.iter_mut().for_each(|r| r.solo = true);
        assert!((main_level(&t, a) / alone - 1.0).abs() < 0.01, "all returns soloed");
        t.returns.truncate(1);
        assert!((main_level(&t, a) / alone - 1.0).abs() < 0.01, "the only return soloed");
    }
}

/// The worker pool asked for again before it was handed over isn't made a second time (#488).
#[cfg(test)]
mod pool_twice_tests {
    use super::*;

    #[test]
    fn a_pool_asked_for_twice_is_made_once() {
        let e = Engine::new(&Song::empty());
        e.readout.pool_want.store(2, Relaxed);
        e.keep_pool();
        // (a pool is told apart by its workers' channels: the slot holding it stays put)
        let first = e.lock().pool.as_ref().map(|p| p.senders.as_ptr() as usize);
        e.readout.pool_want.store(2, Relaxed);
        e.keep_pool();
        let again = e.lock().pool.as_ref().map(|p| p.senders.as_ptr() as usize);
        assert!(first.is_some() && first == again, "the same pool kept");
    }

    /// A new thread count while sound plays: the audio callback keeps the routing plan in use
    /// and asks for one, which the screen makes (with its Delay Compensation) - not the callback
    /// (#735).
    #[test]
    fn a_new_thread_count_is_planned_off_the_audio_thread() {
        let s = crate::model::demo_song();
        let e = Engine::new(&s);
        let before = {
            let mut rt = e.lock();
            rt.sync(&s);
            rt.playing = true;
            rt.render(128);
            let before = rt.block_plan.as_ref().expect("a plan").threads;
            // Settings > Threads changed
            rt.threads_here = before + 2;
            rt.render(128);
            assert_eq!(rt.block_plan.as_ref().unwrap().threads, before, "the callback kept the plan in use");
            assert!(rt.readout.plan_want.load(Relaxed), "and asked for a new one");
            before
        };
        e.keep_pool();
        let rt = e.lock();
        assert_eq!(rt.block_plan.as_ref().unwrap().threads, before + 2, "the screen made the plan for the new count");
        assert!(!rt.readout.plan_want.load(Relaxed));
    }
}

/// An External Audio Effect on a return or Main sends out of its pair and brings the return in
/// (#485); a modulator on Main aimed at Main's volume moves Main's level (#486).
#[cfg(test)]
mod return_and_main_tests {
    use super::*;
    use crate::dsp_common::test_util::louder;

    /// A song whose one audio track hears the input (0.5 both sides) and sends it to return A.
    fn hearing_song() -> (Song, usize) {
        let mut song = Song::empty();
        let ti = song.add_track(TrackKind::Audio, 0);
        song.fix();
        song.tracks[ti].monitor = 0;
        (song, ti)
    }

    fn ext_out(rt: &Rt, c: usize) -> f32 {
        rt.ext_out.iter().skip(c).step_by(EXT_CH).fold(0.0f32, louder)
    }

    #[test]
    fn an_external_effect_on_a_return_or_main_goes_out() {
        for on_main in [false, true] {
            let (mut song, ti) = hearing_song();
            let mut fx = crate::model::Device::new(9300, "ext_fx").expect("the device");
            fx.set("to", 1.0);
            fx.set("mix", 100.0);
            if on_main {
                song.tracks[ti].sends.iter_mut().for_each(|x| *x = 0.0);
                song.master.devices.push(fx);
            } else {
                if song.returns.is_empty() {
                    song.add_return();
                }
                song.tracks[ti].sends.iter_mut().for_each(|x| *x = 0.0);
                song.tracks[ti].sends[0] = 1.0;
                song.tracks[ti].output = "Sends Only".into();
                // (alone: a reverb before it holds the sound up longer than this renders)
                song.returns[0].devices = vec![fx];
            }
            let mut rt = Rt::new_offline(&song, 48000.0);
            rt.sync(&song);
            rt.input_fifo = Some(Arc::new(InputRing::from_frames(&[[0.5f32, 0.5]; 4096])));
            rt.render(512);
            assert!(ext_out(&rt, 2) > 0.1 && ext_out(&rt, 3) > 0.1, "on {}: out of 3/4: {}", if on_main { "Main" } else { "a return" }, ext_out(&rt, 2));
        }
    }

    #[test]
    fn a_modulator_on_main_moves_mains_volume() {
        let level = |with_lfo: bool| {
            let (mut song, ti) = hearing_song();
            song.tracks[ti].sends.iter_mut().for_each(|x| *x = 0.0);
            if with_lfo {
                let mut lfo = crate::model::Device::new(9301, "mod_lfo").expect("lfo");
                lfo.set("sync", 0.0);
                lfo.set("rate", 20.0);
                lfo.set("depth", 100.0);
                lfo.set("free_run", 1.0);
                let mu = song.master.uid;
                lfo.toggle_mod_target((mu, 0));
                song.master.devices.push(lfo);
            }
            let mut rt = Rt::new_offline(&song, 48000.0);
            rt.sync(&song);
            rt.input_fifo = Some(Arc::new(InputRing::from_frames(&vec![[0.5f32, 0.5]; 48_000])));
            (0..40).map(|_| {
                rt.render(512);
                rt.out.iter().fold(0.0f32, louder)
            }).collect::<Vec<f32>>()
        };
        let spread = |v: &[f32]| v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min);
        let (plain, moved) = (level(false), level(true));
        assert!(spread(&plain[4..]) < 1e-3, "steady without it: {plain:?}");
        assert!(spread(&moved[4..]) > 0.05, "Main's level moves with the LFO: {moved:?}");
    }
}

/// The delay lines' room covers Delay Compensation's real longest wait: along nested groups
/// (#583), with the sound card's round trip (#584) and inside a drum kit (#585); and a latency
/// rising while playing waits for the screen to make room instead of growing a line on the
/// audio thread (#586).
#[cfg(test)]
mod lag_room_tests {
    use super::*;

    /// Three groups, one inside another, each with a spectral effect (it holds the sound back
    /// a block), a plain track inside the deepest, and a plain track at the top.
    fn nested_groups() -> (Song, u64) {
        let mut s = Song::empty();
        let mut uids = vec![];
        for k in 0..4 {
            let i = s.add_track(TrackKind::Audio, k);
            uids.push(s.tracks[i].uid);
        }
        let top = s.add_track(TrackKind::Audio, 4);
        let top_uid = s.tracks[top].uid;
        for k in 0..3 {
            let blur = s.device("spectral_blur").unwrap();
            let t = s.tracks.iter_mut().find(|t| t.uid == uids[k]).unwrap();
            t.is_group = true;
            t.devices = vec![blur];
        }
        for k in 1..4 {
            let parent = uids[k - 1];
            s.tracks.iter_mut().find(|t| t.uid == uids[k]).unwrap().group = Some(parent);
        }
        s.fix();
        (s, top_uid)
    }

    fn room(line: &[Vec<f32>]) -> usize {
        line.iter().map(|l| l.capacity()).min().unwrap_or(0)
    }

    #[test]
    fn the_room_covers_waits_along_nested_groups() {
        let (s, top) = nested_groups();
        let rt = Rt::new_offline(&s, 48_000.0);
        let one = s.tracks.iter().filter(|t| t.is_group).map(|t| chain_devs_latency(&rt.tracks[&t.uid].devs, 48_000.0, 0)).max().unwrap();
        assert!(one > 0, "the effect holds the sound back");
        // the plain track at the top waits for all three groups' effects
        assert!(room(&rt.tracks[&top].dline) >= 3 * one, "room {} for a wait of {}", room(&rt.tracks[&top].dline), 3 * one);
    }

    /// An External Audio Effect inside a rack reaches no hardware, so it holds nothing up; on
    /// the track itself it counts its round trip and Hardware Latency (#596).
    #[test]
    fn an_external_effect_in_a_rack_holds_nothing_up() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let b = s.add_track(TrackKind::Audio, 1);
        let mut ext = s.device("ext_fx").unwrap();
        ext.set("latency", 5.0);
        let mut rack = s.device("rack").unwrap();
        rack.chains = vec![crate::model::Chain { name: "Out".into(), devices: vec![ext.clone()], ..Default::default() }];
        s.tracks[a].devices = vec![rack];
        s.tracks[b].devices = vec![ext];
        s.fix();
        let rt = Rt::new_offline(&s, 48_000.0);
        let lat = |t: usize| chain_devs_latency(&rt.tracks[&s.tracks[t].uid].devs, 48_000.0, 600);
        assert_eq!(lat(a), 0, "in a rack: nothing");
        assert_eq!(lat(b), 600 + 240, "on the track: round trip and 5 ms");
    }

    #[test]
    fn the_room_counts_the_sound_card_round_trip_and_drum_kits() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let b = s.add_track(TrackKind::Audio, 1);
        s.tracks[a].devices = vec![s.device("ext_fx").unwrap()];
        let mut kit = s.device("drum_kit").unwrap();
        kit.chains = vec![crate::model::Chain { devices: vec![s.device("spectral_blur").unwrap()], ..Default::default() }];
        s.tracks[b].devices = vec![kit];
        s.fix();
        let mut rt = Rt::new_offline(&s, 48_000.0);
        rt.round_trip = 20_000;
        // (a changed Set, so it syncs again)
        s.tempo += 1.0;
        rt.sync(&s);
        let other = &rt.tracks[&s.tracks[b].uid].dline;
        assert!(room(other) >= 20_000, "the round trip's wait has room: {}", room(other));
        let kit = &rt.tracks[&s.tracks[b].uid].devs[0];
        assert!(!kit.kit_lag.is_empty() && kit.kit_lag.iter().all(|(l, _)| room(l) >= 20_000), "the kit's own lines have room too");
    }

    /// A device that starts holding the sound back while playing, with no sync.
    struct Rises(usize);
    impl Plugin for Rises {
        stub_basics!(crate::fx::info("gain").unwrap());
        fn reset(&mut self) {}
        fn latency(&self) -> usize {
            self.0
        }
        fn process(&mut self, _: &mut [Vec<f32>], _: usize) {}
    }

    /// A plug-in's latency changing between syncs (room already there): the audio thread
    /// neither works Delay Compensation out nor frees the waits it replaces - it asks, the screen
    /// works the new waits out and lets the old ones go, and the next block takes them, all
    /// without asking for or freeing memory on the audio thread (#706).
    #[test]
    fn a_latency_change_between_syncs_allocates_nothing_on_the_audio_thread() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let _b = s.add_track(TrackKind::Audio, 1);
        s.tracks[a].devices = vec![s.device("gain").unwrap()];
        s.fix();
        let mut rt = Rt::new(&s, 48_000.0);
        assert!(!rt.offline);
        // (one thread: how a block is shared out over worker threads depends on the machine's
        // cores - on CI's Linux every block counted 64 of each, change or not)
        rt.threads_here = 1;
        rt.reserve_lag_room(48_000);
        for _ in 0..4 {
            rt.render(1_024);
        }
        // a block with nothing changed, for comparison: the change may cost no more than it
        let steady = crate::alloc_count::count(|| rt.render(1_024));
        rt.tracks.get_mut(&s.tracks[a].uid).unwrap().devs[0].plugin = Box::new(Rises(2_000));
        let (allocs, frees, ()) = crate::alloc_count::count(|| rt.render(1_024));
        assert_eq!((allocs, frees), (steady.0, steady.1), "the block that saw the change asks for and frees no more than a steady one");
        assert!(rt.readout.pdc_want.load(Relaxed), "the screen is asked");
        assert_eq!(rt.pdc_total, 0, "the old waits go on meanwhile");
        // the screen's frame
        rt.serve_pdc();
        let (allocs, frees, ()) = crate::alloc_count::count(|| rt.render(1_024));
        assert_eq!((allocs, frees), (steady.0, steady.1), "the block that took the new waits asks for and frees no more than a steady one");
        assert!(rt.pdc_total >= 2_000, "the new waits: {}", rt.pdc_total);
        assert_eq!(rt.pdc_retired.len(), 1, "the old ones kept for the screen");
        rt.serve_pdc();
        assert!(rt.pdc_retired.is_empty(), "and let go of there");
    }

    #[test]
    fn a_latency_rising_while_playing_waits_for_room() {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let _b = s.add_track(TrackKind::Audio, 1);
        s.tracks[a].devices = vec![s.device("gain").unwrap()];
        s.fix();
        let mut rt = Rt::new(&s, 48_000.0);
        rt.render(1_024);
        assert_eq!(rt.lag_room, 0, "no latency at sync: nothing reserved");
        rt.tracks.get_mut(&s.tracks[a].uid).unwrap().devs[0].plugin = Box::new(Rises(30_000));
        rt.render(1_024);
        // (the screen works the new waits out when asked - #706)
        rt.serve_pdc();
        rt.render(1_024);
        // the screen is asked; meanwhile the old waits go on and no line grew
        let want = rt.readout.lag_want.load(Relaxed);
        assert!(want >= 30_000, "the screen is asked for room: {want}");
        assert!(rt.tracks.values().all(|tr| tr.dline.iter().all(|l| l.len() < 30_000)), "no line grew on the audio thread");
        assert_eq!(rt.pdc_total, 0, "the old waits go on");
        // the screen reserves it; the new waits start
        rt.reserve_lag_room(want);
        rt.render(1_024);
        assert!(rt.pdc_total >= 30_000, "the new waits once there is room: {}", rt.pdc_total);
    }

    /// Once the room is reserved, the click's, the cue's, Main Out 5.1's and the sends' lines
    /// take a new latency within it: none is made anew on the audio thread (#592).
    #[test]
    fn every_line_takes_a_new_latency_within_its_room() {
        let (mut s, _) = nested_groups();
        s.surround = true;
        s.master.devices = vec![s.device("gain").unwrap()];
        s.fix();
        let mut rt = Rt::new(&s, 48_000.0);
        for _ in 0..3 {
            rt.render(1_024);
        }
        // the deepest group and Main start holding the sound back longer
        let deepest = s.tracks.iter().rfind(|t| t.is_group).unwrap().uid;
        rt.tracks.get_mut(&deepest).unwrap().devs[0].plugin = Box::new(Rises(9_000));
        rt.tracks.get_mut(&s.master.uid).unwrap().devs[0].plugin = Box::new(Rises(5_000));
        rt.render(1_024);
        // (the screen works the new waits out when asked - #706)
        rt.serve_pdc();
        rt.render(1_024);
        let want = rt.readout.lag_want.load(Relaxed);
        rt.reserve_lag_room(want);
        let ptrs = |rt: &Rt| -> Vec<usize> {
            let mut v = vec![rt.cline.as_ptr() as usize];
            v.extend(rt.qline.iter().map(|l| l.as_ptr() as usize));
            v.extend(rt.sur_lag.iter().flat_map(|(l, _)| l.iter().map(|c| c.as_ptr() as usize)));
            v.extend(s.tracks.iter().map(|t| rt.tracks[&t.uid].sline.as_ptr() as usize));
            v
        };
        let before = ptrs(&rt);
        for _ in 0..3 {
            rt.render(1_024);
        }
        assert!(rt.pdc_total >= 14_000, "the new waits: {}", rt.pdc_total);
        assert_eq!(rt.cline.len(), rt.pdc_total, "the click waits as long");
        assert!(rt.qline.iter().all(|l| l.len() >= 5_000), "the cue waits for Main's devices");
        assert!(rt.sur_lag[3..].iter().all(|(l, _)| l.iter().all(|c| c.len() >= 5_000)), "Main Out 5.1 waits for them too");
        assert!(s.tracks.iter().any(|t| rt.tracks[&t.uid].sline.len() >= 9_000), "a member's sends wait for its group");
        assert_eq!(ptrs(&rt), before, "every line kept the room reserved for it");
    }
}

/// A panic partway through a block, caught by `render_safely`, leaves Solo as it was: the
/// next block plays only the soloed track. Taken out for the block and put back on its last
/// line, Solo was lost until the next sync and every track was heard (#765).
#[cfg(test)]
mod solo_after_panic_tests {
    use super::*;
    use crate::dsp_common::test_util::louder;

    /// A steady level on both channels.
    struct Level(f32);
    impl Plugin for Level {
        stub_basics!(crate::fx::info("gain").unwrap());
        fn reset(&mut self) {}
        fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
            for ch in io.iter_mut() {
                for v in ch.iter_mut().take(frames) {
                    *v = self.0;
                }
            }
        }
    }

    /// The level of a block after one that panicked partway (when `fail`), as a bug in the
    /// engine's own code would - track a soloed, b not.
    fn level_after(fail: bool) -> f32 {
        let mut s = Song::empty();
        let a = s.add_track(TrackKind::Audio, 0);
        let b = s.add_track(TrackKind::Audio, 1);
        for t in [a, b] {
            s.tracks[t].devices = vec![s.device("gain").unwrap()];
        }
        s.tracks[a].solo = true;
        s.fix();
        let mut rt = Rt::new(&s, 48_000.0);
        rt.tracks.get_mut(&s.tracks[a].uid).unwrap().devs[0].plugin = Box::new(Level(0.25));
        rt.tracks.get_mut(&s.tracks[b].uid).unwrap().devs[0].plugin = Box::new(Level(0.5));
        rt.render(512);
        rt.fail_in_block = fail;
        let ok = rt.render_safely(512);
        assert_eq!(ok, !fail, "the block panicked: {}", !ok);
        rt.render(512);
        rt.out.iter().fold(0.0f32, louder)
    }

    #[test]
    fn solo_holds_after_a_panic_in_a_block() {
        let (calm, after) = (level_after(false), level_after(true));
        assert!(calm > 0.01, "the soloed track plays: {calm}");
        assert!((after - calm).abs() < 1e-4, "after the panic only the soloed track plays still: {after} against {calm}");
    }
}

/// A panic in the engine's own code costs one callback of silence, not the program (#598).
#[cfg(test)]
mod engine_panic_tests {
    use super::*;

    #[test]
    fn an_engine_panic_gives_silence_and_playing_goes_on() {
        let s = crate::model::demo_song();
        let mut rt = Rt::new_offline(&s, 48_000.0);
        rt.back_to_arrangement();
        rt.playing = true;
        assert!(rt.render_safely(512));
        rt.fail_next = true;
        assert!(!rt.render_safely(512), "the panic is caught");
        assert_eq!(rt.out.len(), 1024);
        assert!(rt.out.iter().chain(&rt.cue_out).chain(&rt.ext_out).all(|v| *v == 0.0), "that callback is silent");
        let beat = rt.beat;
        assert!(rt.render_safely(512), "the next one plays");
        assert!(rt.beat > beat, "time goes on");
    }
}

#[cfg(test)]
mod pan_law_tests {
    /// The mixer's pan on craft-libs' `PanLaw::Zero` gives the gains it always gave (centre 0 dB,
    /// the far side fading straight to silence), so a Set's mix sounds as before.
    #[test]
    fn the_mixer_pan_keeps_its_gains() {
        for k in -12..=12 {
            let pan = k as f32 / 10.0; // also past both ends
            let p = pan.clamp(-1.0, 1.0);
            let old = ((1.0 - p).min(1.0), (1.0 + p).min(1.0));
            assert_eq!(super::pan_gains(pan), old, "pan {pan}");
        }
        assert_eq!(super::pan_gains(f32::NAN), (1.0, 1.0));
    }
}

#[cfg(test)]
#[path = "note_tests.rs"]
mod note_tests;
#[cfg(test)]
#[path = "held_tests.rs"]
pub(crate) mod held_tests;
#[cfg(test)]
#[path = "playback_tests.rs"]
mod playback_tests;
#[cfg(test)]
#[path = "wait_tests.rs"]
mod wait_tests;
