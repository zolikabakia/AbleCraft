//! Network Sync: AbleCraft copies on the same network (or the same computer) share one tempo,
//! keep their beats in step and - when Start/Stop Sync is on - start and stop together.
//!
//! AbleCraft's own small protocol over UDP (it doesn't talk to other programs): every copy
//! sends a short message five times a second (and at once when something changes) to the
//! network's broadcast address and to every copy it has heard of. The first copy on a computer
//! listens on port 20809; others take any free port and are found through the messages, which
//! also pass on the addresses each copy knows.
//!
//! - Tempo: the last change wins, everywhere. Each change carries a stamp (a counter one above
//!   the highest seen, and the id of the copy that made it); a copy takes any tempo whose stamp
//!   is higher than its own. A copy that joins takes the session's tempo.
//! - Beats: while playing, each copy measures how far its beat is from the others' within a bar
//!   (the quantum) and plays a touch faster or slower (at most 5 %) until it is in step. A copy
//!   that starts playing while others play waits (or skips a little) so that it starts in step.
//! - Start / stop: like the tempo, the last start or stop wins - for the copies that have Start/
//!   Stop Sync on.

use crate::engine::{Readout, now_ns};
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The port the first copy on a computer listens on.
pub const PORT: u16 = 20809;
const MAGIC: [u8; 4] = *b"ACNS";
const VERSION: u8 = 1;
const SEND_EVERY: Duration = Duration::from_millis(200);
/// A copy not heard from for this long has gone.
const PEER_TIMEOUT: Duration = Duration::from_millis(1500);
/// How long a copy that hears nobody is still a newcomer (takes the first tempo it hears).
const JOIN_WINDOW: Duration = Duration::from_millis(1500);
/// Most addresses one message passes on.
const MAX_GOSSIP: usize = 16;
/// The highest change counter a packet may carry (far past any real session's).
const MAX_STAMP: u64 = 1 << 48;
/// How far ahead of the stamp held another copy's may be: real copies step their stamps one
/// change at a time and hear each other all along, so a jump this large is forged (taken only
/// when joining, from the first copy heard).
const MAX_STAMP_JUMP: u64 = 1 << 32;
/// The most copies and gossiped addresses kept (the oldest go first).
const MAX_PEERS: usize = 32;
/// The most messages read in one round before sending and tidying (a flood can't stop those).
const MAX_READS: usize = 64;

/// Which change is newer: a counter, then the id of the copy that made it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stamp(pub u64, pub u64);

/// One message.
#[derive(Clone, Debug, PartialEq)]
pub struct Packet {
    pub id: u64,
    /// the copy is leaving
    pub bye: bool,
    pub tempo: f64,
    pub tempo_st: Stamp,
    /// the session's transport (Start/Stop Sync) and its stamp
    pub run: bool,
    pub run_st: Stamp,
    /// the copy's own transport, and where its beat is in the bar (beats) and how fast it moves
    /// (beats a second)
    pub playing: bool,
    pub phase: f64,
    pub bps: f64,
    pub quantum: f64,
    /// copies it knows of
    pub peers: Vec<SocketAddrV4>,
}

impl Packet {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(96 + self.peers.len() * 6);
        b.extend_from_slice(&MAGIC);
        b.push(VERSION);
        b.push(self.bye as u8 | (self.run as u8) << 1 | (self.playing as u8) << 2);
        b.extend_from_slice(&self.id.to_le_bytes());
        b.extend_from_slice(&self.tempo.to_le_bytes());
        b.extend_from_slice(&self.tempo_st.0.to_le_bytes());
        b.extend_from_slice(&self.tempo_st.1.to_le_bytes());
        b.extend_from_slice(&self.run_st.0.to_le_bytes());
        b.extend_from_slice(&self.run_st.1.to_le_bytes());
        b.extend_from_slice(&self.phase.to_le_bytes());
        b.extend_from_slice(&self.bps.to_le_bytes());
        b.extend_from_slice(&self.quantum.to_le_bytes());
        let n = self.peers.len().min(MAX_GOSSIP);
        b.push(n as u8);
        for a in &self.peers[..n] {
            b.extend_from_slice(&a.ip().octets());
            b.extend_from_slice(&a.port().to_le_bytes());
        }
        b
    }

    pub fn decode(b: &[u8]) -> Option<Packet> {
        if b.len() < 79 || b[..4] != MAGIC || b[4] != VERSION {
            return None;
        }
        let u = |at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
        let f = |at: usize| f64::from_le_bytes(b[at..at + 8].try_into().unwrap());
        let flags = b[5];
        let n = b[78] as usize;
        if b.len() < 79 + n * 6 {
            return None;
        }
        let peers = (0..n)
            .map(|k| {
                let at = 79 + k * 6;
                SocketAddrV4::new(Ipv4Addr::new(b[at], b[at + 1], b[at + 2], b[at + 3]), u16::from_le_bytes([b[at + 4], b[at + 5]]))
            })
            .collect();
        let p = Packet {
            bye: flags & 1 != 0,
            run: flags & 2 != 0,
            playing: flags & 4 != 0,
            id: u(6),
            tempo: f(14),
            tempo_st: Stamp(u(22), u(30)),
            run_st: Stamp(u(38), u(46)),
            phase: f(54),
            bps: f(62),
            quantum: f(70),
            peers,
        };
        // nonsense from a stray sender is ignored
        // (each number within what a real session can have: a forged huge one would overflow the
        // session's clock into NaN)
        // (stamps a real session reaches - a forged one near the top would freeze the tempo for
        // good - and no more gossiped addresses than a copy sends)
        let ok = p.tempo_st.0 <= MAX_STAMP && p.run_st.0 <= MAX_STAMP && n <= MAX_GOSSIP && crate::model::TEMPO.contains(&p.tempo) && (0.0..=20.0).contains(&p.bps) && p.quantum > 0.0 && p.quantum <= 1024.0 && (0.0..=p.quantum).contains(&p.phase);
        ok.then_some(p)
    }
}

/// An address on a local network: private, link-local, this computer, or a VPN's shared range
/// (100.64.0.0/10, as Tailscale uses). Never an internet address: packets are taken only from
/// these (`handle`), and only these are passed on to.
fn local_ip(ip: &std::net::Ipv4Addr) -> bool {
    let o = ip.octets();
    let cgnat = o[0] == 100 && (64..128).contains(&o[1]);
    ip.is_private() || ip.is_link_local() || ip.is_loopback() || cgnat
}

/// Whether an address another copy passes on (from `from`) may be sent to: one on a local
/// network (`local_ip`), and a loopback one only from this computer itself - 127.0.0.1 in
/// another computer's list means that computer, and taking it let a LAN host make this copy
/// send to any port here (#842).
fn passed_on_ok(ip: &std::net::Ipv4Addr, from: &SocketAddr) -> bool {
    local_ip(ip) && (!ip.is_loopback() || from.ip().is_loopback())
}

/// What one message teaches: the copy that sent it, and the addresses it passes on - only
/// addresses on a local network (a packet can't make this copy send to an internet address it
/// names, #766), and no more than `MAX_PEERS` of each (the longest unheard go). The sender is
/// already known to be local (`handle`).
fn learn(known: &mut HashMap<SocketAddr, Instant>, peers: &mut HashMap<u64, Peer>, p: &Packet, from: SocketAddr, now: Instant) {
    for a in p.peers.iter().filter(|a| passed_on_ok(a.ip(), &from)) {
        known.insert(SocketAddr::V4(*a), now);
    }
    peers.insert(p.id, Peer { addr: from, seen: now, playing: p.playing, phase: p.phase, bps: p.bps, quantum: p.quantum });
    while known.len() > MAX_PEERS {
        if let Some(old) = known.iter().min_by_key(|(_, t)| **t).map(|(a, _)| *a) {
            known.remove(&old);
        }
    }
    while peers.len() > MAX_PEERS {
        if let Some(old) = peers.iter().min_by_key(|(_, p)| p.seen).map(|(k, _)| *k) {
            peers.remove(&old);
        }
    }
}

/// `x` brought into -q/2 .. q/2.
pub fn wrap(x: f64, q: f64) -> f64 {
    (x + q / 2.0).rem_euclid(q) - q / 2.0
}

/// How much faster (or, below zero, slower) to play to close a gap of `err` beats: half the gap
/// a second's worth at most 5 %, nothing for a gap too small to hear.
pub fn trim_for(err: f64) -> f64 {
    if err.abs() < 0.002 { 0.0 } else { (err * 0.5).clamp(-0.05, 0.05) }
}

/// Where a group of copies' beats are in the bar, from each one's: the first one's, moved by the
/// average of the others' differences from it (so beats on either side of the bar line agree).
pub fn session_phase(phases: &[f64], q: f64) -> Option<f64> {
    let p0 = *phases.first()?;
    let d = phases.iter().map(|p| wrap(p - p0, q)).sum::<f64>() / phases.len() as f64;
    Some((p0 + d).rem_euclid(q))
}

/// What the app and the network thread share.
#[derive(Debug)]
pub struct State {
    pub id: u64,
    pub tempo: f64,
    pub tempo_st: Stamp,
    /// whether the session plays (known with Start/Stop Sync off too; acted on only with it on)
    pub run: bool,
    pub run_st: Stamp,
    /// Start/Stop Sync on here
    pub start_stop: bool,
    /// the Set's bar length in beats
    pub quantum: f64,
    /// how many other copies are connected
    pub peers: usize,
    /// how many starts and stops came from the other copies (the app acts on each)
    pub run_events: u64,
    /// the port listened on, and why it couldn't, if it couldn't
    pub port: u16,
    pub error: Option<String>,
    /// nothing heard yet: the first copy heard from gives its tempo (joining a session)
    fresh: bool,
    /// still joining, as to starts and stops: no copy that already is the session heard (another
    /// newcomer isn't one), the join window not passed and nothing done here yet. What the session's
    /// transport does is taken over then, not acted on (#1588)
    joining: bool,
    /// send now
    dirty: bool,
}

impl State {
    fn new(id: u64) -> Self {
        Self {
            id,
            tempo: 120.0,
            tempo_st: Stamp(0, id),
            run: false,
            run_st: Stamp(0, id),
            start_stop: false,
            quantum: 4.0,
            peers: 0,
            run_events: 0,
            port: 0,
            error: None,
            fresh: true,
            joining: true,
            dirty: true,
        }
    }

    /// The join window passed with no other copy heard: this copy is the session. Its tempo's
    /// stamp goes to at least 1, so a copy joining later (whose stamp stays at 0) can't win a
    /// tie on its id and switch the session to its own tempo (#601).
    fn now_the_session(&mut self) {
        self.fresh = false;
        self.joining = false;
        if self.tempo_st.0 == 0 {
            // (whose tempo it is stays: copies that agreed on one go on agreeing)
            self.tempo_st = Stamp(1, self.tempo_st.1);
            self.dirty = true;
        }
    }

    /// The person changed the tempo here: it goes to the session.
    pub fn set_tempo(&mut self, t: f64) {
        if (t - self.tempo).abs() > 1e-9 {
            self.tempo = t;
            // (a copy still joining - it hasn't heard the session, and the join window hasn't
            // passed - keeps its tempo's stamp at 0: its first message can't win over the
            // session's tempo, whatever its id; never past what other copies accept either)
            // (never the stamp a copy gives itself as its join window passes (`now_the_session`): of
            // copies started together, one that got there just then won over the change by its id)
            if !self.fresh {
                self.tempo_st = Stamp(self.tempo_st.0.saturating_add(1).clamp(2, MAX_STAMP), self.id);
            }
            self.dirty = true;
        }
    }

    /// The transport started or stopped here (with Start/Stop Sync on): it goes to the session.
    pub fn set_run(&mut self, run: bool) {
        if run != self.run {
            self.run = run;
            self.joining = false;
            self.run_st = Stamp(self.run_st.0.max(self.tempo_st.0).saturating_add(1).min(MAX_STAMP), self.id);
            self.dirty = true;
        }
    }

    /// Takes what is newer in another copy's message.
    pub fn take(&mut self, p: &Packet) {
        if p.bye {
            return;
        }
        let fresh = std::mem::take(&mut self.fresh);
        // (a stamp far ahead of the one held is forged: it would win every change after it)
        let near = |mine: Stamp, theirs: Stamp| fresh || theirs.0 <= mine.0.saturating_add(MAX_STAMP_JUMP);
        if (p.tempo_st > self.tempo_st && near(self.tempo_st, p.tempo_st)) || fresh {
            self.tempo = p.tempo;
            self.tempo_st = self.tempo_st.max(p.tempo_st);
            if fresh {
                self.tempo_st = p.tempo_st;
            }
        }
        if p.run_st > self.run_st && near(self.run_st, p.run_st) {
            // joining: the session's start/stop is known but not acted on
            if !self.joining && self.start_stop && p.run != self.run {
                self.run_events += 1;
            }
            // (the session's transport is always kept - only acting on it waits for Start/Stop
            // Sync: kept only with it on, a copy switching it on later compared against a stale
            // state and sent nothing - #648)
            self.run = p.run;
            self.run_st = p.run_st;
        }
        // (a copy that is the session says so by its stamps: a newcomer's are 0)
        if p.tempo_st.0.max(p.run_st.0) > 0 {
            self.joining = false;
        }
    }
}

struct Peer {
    addr: SocketAddr,
    seen: Instant,
    playing: bool,
    phase: f64,
    bps: f64,
    /// its beats per bar: its phase runs 0..quantum
    quantum: f64,
}

/// A running Network Sync (its thread stops, saying goodbye, when this is dropped).
pub struct NetSync {
    pub state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(test)]
thread_local! {
    /// For a test: `NetSync::start` on this thread finds its thread refused, as a system short
    /// of threads or memory would.
    static FAIL_START: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl NetSync {
    /// Starts sharing tempo and beats through the engine's readout: on the network (`port`,
    /// broadcast) or, with `local_only`, among copies on this computer only.
    pub fn start(readout: Arc<Readout>, port: u16, local_only: bool) -> Self {
        let id = {
            use std::hash::{BuildHasher, Hasher};
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(now_ns());
            h.write_u32(std::process::id());
            h.finish() | 1
        };
        let state = Arc::new(Mutex::new(State::new(id)));
        let stop = Arc::new(AtomicBool::new(false));
        let (st, sp) = (state.clone(), stop.clone());
        // (a test stands in for a system that won't start the thread)
        #[cfg(test)]
        let refused = FAIL_START.with(|f| f.get());
        #[cfg(not(test))]
        let refused = false;
        let spawned = if refused { Err(std::io::Error::other("the system refused the thread")) } else { std::thread::Builder::new().name("ablecraft-netsync".into()).spawn(move || run(st, sp, readout, port, local_only)) };
        let thread = match spawned {
            Ok(t) => Some(t),
            Err(e) => {
                // (said in Settings, not shown as on and silent)
                if let Ok(mut s) = state.lock() {
                    s.error = Some(format!("Network Sync couldn't start: {e}"));
                }
                None
            }
        };
        Self { state, stop, thread }
    }

    pub fn state(&self) -> std::sync::MutexGuard<'_, State> {
        match self.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        }
    }
}

impl Drop for NetSync {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn bind(port: u16, local_only: bool) -> std::io::Result<(UdpSocket, bool)> {
    let ip = if local_only { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
    match UdpSocket::bind(SocketAddrV4::new(ip, port)) {
        Ok(s) => Ok((s, true)),
        Err(_) => Ok((UdpSocket::bind(SocketAddrV4::new(ip, 0))?, false)),
    }
}

/// One message that came in, from `from`. Only a sender on a local network is listened to -
/// its tempo, start and stop, goodbye and the addresses it names alike: a packet from an
/// internet address (one sent with a forged source too) changes nothing (#26, #766, #803).
fn handle(state: &Mutex<State>, known: &mut HashMap<SocketAddr, Instant>, peers: &mut HashMap<u64, Peer>, readout: &Readout, p: &Packet, from: SocketAddr, now: Instant) {
    if !matches!(from, SocketAddr::V4(f) if local_ip(f.ip())) {
        return;
    }
    let lock = || match state.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let st = lock();
    if p.id == st.id {
        return;
    }
    if p.bye {
        // (only the copy at that address says its own goodbye: a forged one names a known
        // copy's id from somewhere else)
        if peers.get(&p.id).is_some_and(|peer| peer.addr == from) {
            peers.remove(&p.id);
        }
        return;
    }
    let q = st.quantum.max(0.25);
    drop(st);
    learn(known, peers, p, from, now);
    // the session's beat is known to the engine before a start in this message reaches
    // the app (which starts the transport in step with it)
    let (session, bps, qc) = session_now(peers, q, now);
    readout.set_session(session.map(|s| (s, now_ns(), bps, qc)));
    lock().take(p);
}

fn run(state: Arc<Mutex<State>>, stop: Arc<AtomicBool>, readout: Arc<Readout>, port: u16, local_only: bool) {
    let lock = || match state.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let (mut sock, mut holds) = match bind(port, local_only) {
        Ok(x) => x,
        Err(e) => {
            lock().error = Some(e.to_string());
            return;
        }
    };
    let setup = |s: &UdpSocket| {
        let _ = s.set_read_timeout(Some(Duration::from_millis(20)));
        if !local_only {
            let _ = s.set_broadcast(true);
        }
    };
    setup(&sock);
    lock().port = sock.local_addr().map(|a| a.port()).unwrap_or(0);
    let mut fixed: Vec<SocketAddr> = vec![SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port))];
    if !local_only {
        fixed.push(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::BROADCAST, port)));
    }
    let mut peers: HashMap<u64, Peer> = HashMap::new();
    // addresses heard of from others (and when last mentioned)
    let mut known: HashMap<SocketAddr, Instant> = HashMap::new();
    let mut last_send = Instant::now() - SEND_EVERY;
    let started = Instant::now();
    let mut last_bind = Instant::now();
    let mut buf = [0u8; 512];
    while !stop.load(Ordering::Relaxed) {
        // what came in (at most `MAX_READS` messages a round: a stream of them can't keep this
        // copy from sending and tidying)
        let mut first = true;
        for _ in 0..MAX_READS {
            if !first {
                let _ = sock.set_nonblocking(true);
            }
            let got = sock.recv_from(&mut buf);
            if !first {
                let _ = sock.set_nonblocking(false);
            }
            first = false;
            let (n, from) = match got {
                Ok(x) => x,
                // (Windows reports a message that found nobody at an address this way)
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => continue,
                Err(_) => break,
            };
            let Some(p) = Packet::decode(&buf[..n]) else { continue };
            handle(&state, &mut known, &mut peers, &readout, &p, from, Instant::now());
        }
        let now = Instant::now();
        peers.retain(|_, p| now.duration_since(p.seen) < PEER_TIMEOUT);
        known.retain(|_, t| now.duration_since(*t) < PEER_TIMEOUT * 3);
        // the well-known port freed up (its copy quit): take it, so newcomers find this one
        if !holds && now.duration_since(last_bind) > Duration::from_secs(3) {
            last_bind = now;
            if let Ok(s) = UdpSocket::bind(SocketAddrV4::new(if local_only { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED }, port)) {
                setup(&s);
                sock = s;
                holds = true;
                lock().port = port;
            }
        }
        // the beats: the session's place in the bar, and how far this copy is from it
        let q = lock().quantum.max(0.25);
        let (session, bps, qc) = session_now(&peers, q, now);
        readout.set_session(session.map(|s| (s, now_ns(), bps, qc)));
        let local = readout.local_clock();
        let trim = match (session, local) {
            (Some(s), Some((c, _))) => trim_for(wrap(s - c.rem_euclid(qc), qc)),
            _ => 0.0,
        };
        // (a copy that has played on its own a while is the session, not a newcomer: one that
        // joins later takes its tempo - not the other way round)
        // (and so are copies that started together: still at the newcomers' stamp, they took the
        // tempo of one that joined later - #1515)
        if now.duration_since(started) > JOIN_WINDOW {
            let mut st = lock();
            if st.fresh || st.joining || st.tempo_st.0 == 0 {
                st.now_the_session();
            }
        }
        readout.set_trim(trim);
        // what goes out
        let mut st = lock();
        st.peers = peers.len();
        if st.dirty || now.duration_since(last_send) >= SEND_EVERY {
            st.dirty = false;
            last_send = now;
            let (playing, phase, lbps) = match local {
                Some((c, b)) => (true, c.rem_euclid(q), b),
                None => (false, 0.0, 0.0),
            };
            let p = Packet {
                id: st.id,
                bye: false,
                tempo: st.tempo,
                tempo_st: st.tempo_st,
                run: st.run,
                run_st: st.run_st,
                playing,
                phase,
                bps: lbps,
                quantum: q,
                peers: peers.values().filter_map(|p| if let SocketAddr::V4(a) = p.addr { Some(a) } else { None }).take(MAX_GOSSIP).collect(),
            };
            drop(st);
            let bytes = p.encode();
            for a in targets(&fixed, &peers, &known) {
                let _ = sock.send_to(&bytes, a);
            }
        }
    }
    // goodbye
    let st = lock();
    let p = Packet { id: st.id, bye: true, tempo: st.tempo, tempo_st: st.tempo_st, run: st.run, run_st: st.run_st, playing: false, phase: 0.0, bps: 0.0, quantum: st.quantum.max(0.25), peers: vec![] };
    drop(st);
    let bytes = p.encode();
    for a in targets(&fixed, &peers, &known) {
        let _ = sock.send_to(&bytes, a);
    }
    readout.set_session(None);
    readout.set_trim(0.0);
}

/// The playing copies' place in the bar now (from what they last said, moved on by the time
/// since), their speed, and the length of the "bar" compared: this copy's `q`, or what fits both
/// bars when a playing copy counts another bar length - one beat for 3/4 against 4/4 (their bars
/// never line up, their beats do), half a beat when one of them is 7/8.
fn session_now(peers: &HashMap<u64, Peer>, q: f64, now: Instant) -> (Option<f64>, f64, f64) {
    let mut common = q;
    for p in peers.values().filter(|p| p.playing && (p.quantum - q).abs() >= 1e-9) {
        // (the longest part of a beat that goes into both bars: each copy says its place in its
        // own bar, so within a whole beat a 7/8 bar's was half a beat off every second bar, and
        // the copies pulled each other out of step - #1229)
        common = [1.0, 0.5, 0.25, 0.125].into_iter().find(|s| [common.min(1.0), q, p.quantum].iter().all(|b| (b / s - (b / s).round()).abs() < 1e-6)).unwrap_or(0.0625);
    }
    let phases: Vec<f64> = peers
        .values()
        .filter(|p| p.playing)
        .map(|p| (p.phase + now.duration_since(p.seen).as_secs_f64() * p.bps).rem_euclid(common))
        .collect();
    let bps = peers.values().filter(|p| p.playing).map(|p| p.bps).next().unwrap_or(0.0);
    (session_phase(&phases, common), bps, common)
}

fn targets(fixed: &[SocketAddr], peers: &HashMap<u64, Peer>, known: &HashMap<SocketAddr, Instant>) -> Vec<SocketAddr> {
    let mut seen: std::collections::HashSet<SocketAddr> = fixed.iter().copied().collect();
    let mut v: Vec<SocketAddr> = fixed.to_vec();
    for a in peers.values().map(|p| p.addr).chain(known.keys().copied()) {
        if seen.insert(a) {
            v.push(a);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether `f` comes true within a minute (asked every 10 ms; it does at once, but on a busy
    /// computer).
    fn wait(f: impl Fn() -> bool) -> bool {
        let t = std::time::Instant::now();
        while !f() && t.elapsed() < std::time::Duration::from_secs(60) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        f()
    }

    fn packet() -> Packet {
        Packet {
            id: 42,
            bye: false,
            tempo: 128.5,
            tempo_st: Stamp(3, 7),
            run: true,
            run_st: Stamp(2, 9),
            playing: true,
            phase: 1.25,
            bps: 2.1,
            quantum: 4.0,
            peers: vec![SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 20), 50123)],
        }
    }

    #[test]
    fn messages_go_there_and_back() {
        let p = packet();
        assert_eq!(Packet::decode(&p.encode()), Some(p.clone()));
        // other data and a nonsense tempo are ignored
        assert_eq!(Packet::decode(b"hello"), None);
        let mut bad = p.clone();
        bad.tempo = f64::NAN;
        assert_eq!(Packet::decode(&bad.encode()), None);
        // a forged packet with huge (finite) numbers would overflow the session's clock into NaN
        // and stop the playhead (#26): refused
        for (phase, bps, quantum) in [(f64::MAX, f64::MAX, 4.0), (1.0, 1e9, 4.0), (-1.0, 2.0, 4.0), (5.0, 2.0, 4.0), (1.0, 2.0, 1e300)] {
            let mut forged = p.clone();
            (forged.phase, forged.bps, forged.quantum) = (phase, bps, quantum);
            assert_eq!(Packet::decode(&forged.encode()), None, "{phase} {bps} {quantum}");
        }
        // and a trim that isn't a number never reaches the engine
        let r = crate::engine::Readout::default();
        r.set_trim(f64::NAN);
        assert_eq!(r.trim(), 0.0);
    }

    /// A packet with a stamp near the top or more gossiped addresses than a copy sends is
    /// refused (#27, #2); a tempo change at the top stamp doesn't wrap round (#27); copies with
    /// different bar lengths are compared by the beat (#193).
    #[test]
    fn packets_are_bounded_and_bars_of_other_lengths_agree() {
        let mut p = packet();
        p.tempo_st = Stamp(u64::MAX, 7);
        assert_eq!(Packet::decode(&p.encode()), None);
        let mut p = packet();
        let mut b = p.encode();
        // (a peer count past the limit, the addresses there)
        b[78] = (MAX_GOSSIP + 1) as u8;
        b.extend(std::iter::repeat_n(1u8, 6 * (MAX_GOSSIP + 1)));
        assert_eq!(Packet::decode(&b), None);
        p.peers.clear();
        let mut st = State::new(1);
        st.fresh = false;
        st.tempo_st = Stamp(u64::MAX, 1);
        st.set_tempo(99.0);
        assert_eq!(st.tempo_st.0, MAX_STAMP, "no wrap to 0, and never past what others accept");
        // a 3/4 copy at beat 1 of its bar and this 4/4 copy: compared by the beat
        let now = Instant::now();
        let mut peers = HashMap::new();
        peers.insert(5, Peer { addr: "127.0.0.1:1".parse().unwrap(), seen: now, playing: true, phase: 2.0, bps: 2.0, quantum: 3.0 });
        let (s, _, qc) = session_now(&peers, 4.0, now);
        assert_eq!(qc, 1.0);
        assert!(s.is_some_and(|s| s.abs() < 1e-9 || (s - 1.0).abs() < 1e-9), "{s:?}");
    }

    /// Two copies in step, one in 4/4 and one with another bar: neither is pulled, wherever they
    /// are - a 7/8 bar begins on a half beat every second bar, and the 4/4 copy played 5 % off for
    /// all of it (#1229). One that is off is still pulled back.
    #[test]
    fn copies_in_step_stay_so_whatever_their_bars() {
        for (mine, theirs) in [(4.0, 3.5), (3.5, 4.0), (4.0, 2.5), (4.0, 3.0), (3.5, 2.5), (4.0, 1.25), (0.9375, 4.0), (3.5, 3.5)] {
            for k in 0..96 {
                let beat = k as f64 * 0.37;
                // (the other copy's message, as the network brings it)
                let p = Packet { playing: true, phase: beat.rem_euclid(theirs), bps: 0.0, quantum: theirs, ..packet() };
                let state = Mutex::new(State::new(1));
                state.lock().unwrap().quantum = mine;
                let readout = crate::engine::Readout::default();
                let (mut known, mut peers) = (HashMap::new(), HashMap::new());
                let now = Instant::now();
                handle(&state, &mut known, &mut peers, &readout, &Packet::decode(&p.encode()).expect("a message"), "192.168.1.2:20809".parse().unwrap(), now);
                let (s, _, q) = session_now(&peers, mine, now);
                let pull = |off: f64| trim_for(wrap(s.expect("the other copy plays") - (beat + off).rem_euclid(mine).rem_euclid(q), q));
                assert_eq!(pull(0.0), 0.0, "bars of {mine} and {theirs}: in step at beat {beat}, compared within {q}");
                assert!(pull(0.02) < 0.0, "bars of {mine} and {theirs}: 0.02 beats ahead");
            }
        }
    }

    /// A copy still joining can't switch the session to its own tempo, whatever its id: its
    /// tempo goes out with stamp 0 until it has heard the session (#480).
    #[test]
    fn a_joining_copy_cant_switch_the_session() {
        let mut a = State::new(1);
        a.fresh = false;
        a.set_tempo(128.0);
        let mut b = State::new(u64::MAX - 1);
        b.set_tempo(100.0);
        let msg = Packet { id: b.id, tempo: b.tempo, tempo_st: b.tempo_st, run: b.run, run_st: b.run_st, ..packet() };
        a.take(&msg);
        assert_eq!(a.tempo, 128.0, "the session keeps its tempo");
        // once B has heard the session it follows it, and its own changes count again
        let back = Packet { id: a.id, tempo: a.tempo, tempo_st: a.tempo_st, run: a.run, run_st: a.run_st, ..packet() };
        b.take(&back);
        assert_eq!(b.tempo, 128.0);
        b.set_tempo(90.0);
        a.take(&Packet { id: b.id, tempo: b.tempo, tempo_st: b.tempo_st, run: b.run, run_st: b.run_st, ..packet() });
        assert_eq!(a.tempo, 90.0, "a joined copy's change goes through");
    }

    /// A session copy that never changed its tempo keeps it when a copy joins, whatever the two
    /// ids are (#601).
    #[test]
    fn a_joining_copy_cant_switch_a_session_whose_tempo_never_changed() {
        for (ida, idb) in [(1, u64::MAX - 1), (u64::MAX - 1, 1)] {
            let mut a = State::new(ida);
            a.tempo = 128.0;
            // played alone past the join window, never touching its tempo
            a.now_the_session();
            let mut b = State::new(idb);
            b.set_tempo(100.0);
            a.take(&Packet { id: b.id, tempo: b.tempo, tempo_st: b.tempo_st, run: b.run, run_st: b.run_st, ..packet() });
            assert_eq!(a.tempo, 128.0, "ids {ida}, {idb}: the session keeps its tempo");
            b.take(&Packet { id: a.id, tempo: a.tempo, tempo_st: a.tempo_st, run: a.run, run_st: a.run_st, ..packet() });
            assert_eq!(b.tempo, 128.0, "ids {ida}, {idb}: the newcomer takes it");
        }
    }

    /// A forged stamp far ahead is not taken (once joined), and a copy's own stamps never pass
    /// what other copies accept, so its messages keep arriving (#468).
    #[test]
    fn a_forged_stamp_neither_freezes_nor_cuts_off() {
        let mut a = State::new(1);
        let mut first = packet();
        first.tempo = 120.0;
        first.tempo_st = Stamp(3, 9);
        a.take(&first);
        let mut forged = packet();
        forged.tempo = 33.0;
        forged.tempo_st = Stamp(MAX_STAMP, u64::MAX);
        forged.run_st = Stamp(MAX_STAMP, u64::MAX);
        let p = Packet::decode(&forged.encode()).expect("in range");
        a.take(&p);
        assert_eq!(a.tempo, 120.0, "the forged tempo is not taken");
        a.set_tempo(125.0);
        let mut b = State::new(2);
        b.take(&first);
        let mut mine = packet();
        mine.tempo = a.tempo;
        mine.tempo_st = a.tempo_st;
        b.take(&Packet::decode(&mine.encode()).expect("arrives"));
        assert_eq!(b.tempo, 125.0, "an honest change still goes through");
        // a copy that took a top stamp when joining still sends ones the others accept
        let mut c = State::new(3);
        c.take(&p);
        c.set_tempo(90.0);
        assert!(c.tempo_st.0 <= MAX_STAMP);
        let mut out = packet();
        out.tempo_st = c.tempo_st;
        assert!(Packet::decode(&out.encode()).is_some(), "its messages aren't dropped");
    }

    /// Gossip keeps a VPN's shared range, never a public address - not even one in the
    /// sender's own /24 (#766).
    #[test]
    fn gossip_keeps_vpn_addresses_only() {
        let mut known = HashMap::new();
        let mut peers = HashMap::new();
        let mut p = packet();
        p.peers = vec![SocketAddrV4::new(Ipv4Addr::new(100, 101, 2, 3), 1), SocketAddrV4::new(Ipv4Addr::new(203, 0, 113, 7), 2), SocketAddrV4::new(Ipv4Addr::new(8, 8, 8, 8), 3)];
        learn(&mut known, &mut peers, &p, "100.101.2.9:9".parse().unwrap(), Instant::now());
        assert!(known.contains_key(&"100.101.2.3:1".parse().unwrap()), "Tailscale range");
        assert!(peers.contains_key(&p.id), "a VPN sender is a peer");
        assert!(!known.contains_key(&"203.0.113.7:2".parse().unwrap()), "not a public address");
        assert!(!known.contains_key(&"8.8.8.8:3".parse().unwrap()), "not a far public address");
    }

    /// Another computer's gossip naming 127.0.0.1 ports adds nothing (that is its own loopback;
    /// taken, a LAN host could make this copy send to any port here); the same list from a copy
    /// on this computer is taken (#842).
    #[test]
    fn another_computers_loopback_addresses_are_not_taken() {
        let state = Mutex::new(State::new(1));
        let readout = crate::engine::Readout::default();
        let mut p = packet();
        p.peers = vec![SocketAddrV4::new(Ipv4Addr::LOCALHOST, 8080), SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 5353)];
        let (mut known, mut peers) = (HashMap::new(), HashMap::new());
        handle(&state, &mut known, &mut peers, &readout, &p, "192.168.1.2:20809".parse().unwrap(), Instant::now());
        assert!(peers.contains_key(&p.id), "the LAN copy is a peer");
        assert!(known.is_empty(), "its loopback addresses were kept: {known:?}");
        assert!(!targets(&[], &peers, &known).iter().any(|a| a.ip().is_loopback()), "nothing is sent to this computer's ports");
        // a copy on this computer: its loopback addresses are this computer's copies
        let (mut known, mut peers) = (HashMap::new(), HashMap::new());
        handle(&state, &mut known, &mut peers, &readout, &p, "127.0.0.1:20810".parse().unwrap(), Instant::now());
        assert_eq!(known.len(), 2, "{known:?}");
    }

    /// A packet from a public (perhaps forged) source changes nothing: no peer and none of the
    /// addresses it names (#766), and not the tempo, the transport or their stamps either; a
    /// forged goodbye with a known copy's id doesn't drop it; the same packet from the local
    /// network is taken (#803: only `learn` looked at the sender).
    #[test]
    fn a_public_sender_changes_nothing() {
        let state = Mutex::new(State::new(1));
        let readout = crate::engine::Readout::default();
        let mut known = HashMap::new();
        let mut peers = HashMap::new();
        let mut p = packet();
        p.tempo = 33.0;
        p.tempo_st = Stamp(99, 7);
        p.run = false;
        p.run_st = Stamp(99, 7);
        p.peers = (1..=16).map(|k| SocketAddrV4::new(Ipv4Addr::new(203, 0, 113, k), 20809)).chain([SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 7), 20809)]).collect();
        let (tempo, run, ts, rs) = { let st = state.lock().unwrap(); (st.tempo, st.run, st.tempo_st, st.run_st) };
        handle(&state, &mut known, &mut peers, &readout, &p, "203.0.113.5:20809".parse().unwrap(), Instant::now());
        assert!(peers.is_empty(), "the public sender became a peer ({} peers)", peers.len());
        assert!(known.is_empty(), "its gossip was kept: {known:?}");
        assert!(targets(&[], &peers, &known).is_empty());
        {
            let st = state.lock().unwrap();
            assert_eq!((st.tempo, st.run, st.tempo_st, st.run_st), (tempo, run, ts, rs), "tempo, transport and stamps unchanged");
        }
        // a copy on the local network, then a goodbye in its name from the internet
        let local: SocketAddr = "192.168.1.2:20809".parse().unwrap();
        handle(&state, &mut known, &mut peers, &readout, &p, local, Instant::now());
        assert!(peers.contains_key(&p.id), "the local copy is a peer");
        assert_eq!(state.lock().unwrap().tempo, 33.0, "and its tempo is taken");
        let mut bye = p.clone();
        bye.bye = true;
        handle(&state, &mut known, &mut peers, &readout, &bye, "203.0.113.5:20809".parse().unwrap(), Instant::now());
        assert!(peers.contains_key(&p.id), "a forged goodbye from the internet keeps the copy");
        handle(&state, &mut known, &mut peers, &readout, &bye, "192.168.1.9:20809".parse().unwrap(), Instant::now());
        assert!(peers.contains_key(&p.id), "and so does one from another local address");
        handle(&state, &mut known, &mut peers, &readout, &bye, local, Instant::now());
        assert!(!peers.contains_key(&p.id), "its own goodbye drops it");
    }

    /// Gossiped addresses are kept only on a local network, and at most `MAX_PEERS` addresses
    /// and copies are held, the longest unheard going first (#2).
    #[test]
    fn gossip_is_local_only_and_bounded() {
        let mut known = HashMap::new();
        let mut peers = HashMap::new();
        let t0 = Instant::now();
        let mut p = packet();
        p.peers = vec![SocketAddrV4::new(Ipv4Addr::new(8, 8, 8, 8), 1), SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 9), 2), SocketAddrV4::new(Ipv4Addr::LOCALHOST, 3)];
        learn(&mut known, &mut peers, &p, "192.168.1.2:9".parse().unwrap(), t0);
        // (the public address left out, and the sender's own loopback too - #842)
        assert_eq!(known.len(), 1, "only the LAN address is kept: {known:?}");
        assert!(!known.contains_key(&"8.8.8.8:1".parse().unwrap()));
        assert!(!known.contains_key(&"127.0.0.1:3".parse().unwrap()));
        for k in 0..100u64 {
            let mut q = packet();
            q.id = 1_000 + k;
            q.peers = (0..MAX_GOSSIP as u16).map(|j| SocketAddrV4::new(Ipv4Addr::new(10, 0, k as u8, j as u8), 4000)).collect();
            learn(&mut known, &mut peers, &q, "10.0.0.1:9".parse().unwrap(), t0 + Duration::from_millis(k + 1));
        }
        assert!(known.len() <= MAX_PEERS && peers.len() <= MAX_PEERS, "{} {}", known.len(), peers.len());
        assert!(peers.contains_key(&1_099), "the newest copy stays");
    }

    #[test]
    fn beats_are_compared_within_the_bar() {
        assert!((wrap(3.9, 4.0) + 0.1).abs() < 1e-9);
        assert!((wrap(-3.9, 4.0) - 0.1).abs() < 1e-9);
        // copies just either side of the bar line agree on the bar line
        let s = session_phase(&[3.95, 0.05], 4.0).unwrap();
        assert!(wrap(s, 4.0).abs() < 1e-9, "{s}");
        assert_eq!(trim_for(0.001), 0.0);
        assert!(trim_for(0.04) > 0.0 && trim_for(-0.04) < 0.0);
        assert_eq!(trim_for(3.0), 0.05);
    }

    #[test]
    fn the_last_change_wins() {
        let mut a = State::new(1);
        let mut b = State::new(2);
        a.start_stop = true;
        b.start_stop = true;
        b.set_tempo(90.0);
        // a joins: it takes the session's tempo, and doesn't start for an old start
        b.set_run(true);
        let msg = |s: &State| Packet { id: s.id, tempo: s.tempo, tempo_st: s.tempo_st, run: s.run, run_st: s.run_st, ..packet() };
        a.take(&msg(&b));
        assert_eq!(a.tempo, 90.0);
        assert_eq!(a.run_events, 0);
        a.set_tempo(140.0);
        b.take(&msg(&a));
        assert_eq!(b.tempo, 140.0, "a's newer change wins");
        // an older message changes nothing
        let old = Packet { tempo: 70.0, tempo_st: Stamp(0, 99), ..msg(&a) };
        b.take(&old);
        assert_eq!(b.tempo, 140.0);
        // a stop made on b reaches a, as an event to act on
        b.set_run(false);
        a.take(&msg(&b));
        assert!(!a.run);
        assert_eq!(a.run_events, 1);
        // without Start/Stop Sync the stop is known but not acted on
        let mut c = State::new(3);
        c.take(&msg(&a));
        c.run = true;
        b.set_run(true);
        b.set_run(false);
        c.take(&msg(&b));
        assert!(!c.run && c.run_events == 0);
    }

    /// A copy without Start/Stop Sync still knows whether the session plays: switched on later,
    /// its stop reaches the others (it compared against a start/stop it never took, and sent
    /// nothing - #648).
    #[test]
    fn start_stop_sync_switched_on_later_knows_the_session() {
        let msg = |s: &State| Packet { id: s.id, tempo: s.tempo, tempo_st: s.tempo_st, run: s.run, run_st: s.run_st, ..packet() };
        let mut a = State::new(1);
        a.start_stop = true;
        let mut c = State::new(3);
        // c joins the stopped session with Start/Stop Sync off (the two hear each other); a starts
        a.take(&msg(&c));
        c.take(&msg(&a));
        a.set_run(true);
        c.take(&msg(&a));
        assert!(c.run, "c knows the session plays");
        assert_eq!(c.run_events, 0, "without Start/Stop Sync it doesn't act on it");
        // c, started by hand, switches Start/Stop Sync on and is stopped by hand: the window sends
        // the stop when the session's state differs from its own (as `net_frame` does)
        c.start_stop = true;
        let playing_here = false;
        if c.run != playing_here {
            c.set_run(playing_here);
        }
        a.take(&msg(&c));
        assert!(!a.run && a.run_events == 1, "a stops with c");
    }

    /// `s`'s message, taken in by `to` as its thread does.
    fn says(s: &State, to: &Mutex<State>) {
        let p = Packet { id: s.id, tempo: s.tempo, tempo_st: s.tempo_st, run: s.run, run_st: s.run_st, ..packet() };
        handle(to, &mut HashMap::new(), &mut HashMap::new(), &Readout::default(), &p, "192.168.1.2:9".parse().unwrap(), Instant::now());
    }

    /// A copy joining a session that plays doesn't start by itself when it hears another newcomer
    /// first, nor when that one passes the session's start on (#1588). What starts or stops after it
    /// joined it follows, and so do copies started together, once their join window is over.
    #[test]
    fn joining_beside_another_newcomer_starts_nothing() {
        for relayed in [false, true] {
            let mut a = State::new(1);
            a.now_the_session();
            (a.run, a.run_st) = (true, Stamp(5, 1));
            let b = Mutex::new(State::new(2));
            let c = Mutex::new(State::new(3));
            c.lock().unwrap().start_stop = true;
            says(&b.lock().unwrap(), &c);
            if relayed {
                says(&a, &b);
                says(&b.lock().unwrap(), &c);
            }
            says(&a, &c);
            {
                let c = c.lock().unwrap();
                assert!(c.run && c.run_events == 0, "relayed {relayed}: joined, not started: {c:?}");
            }
            a.set_run(false);
            says(&a, &c);
            let c = c.into_inner().unwrap();
            assert!(!c.run && c.run_events == 1, "a stop after that is followed: {c:?}");
        }
        // two started together: the one's start reaches the other after the window
        let mut a = State::new(1);
        let b = Mutex::new(State::new(2));
        b.lock().unwrap().start_stop = true;
        says(&a, &b);
        b.lock().unwrap().now_the_session();
        a.set_run(true);
        says(&a, &b);
        assert_eq!(b.lock().unwrap().run_events, 1);
    }

    /// A tempo changed by hand stays when another copy's join window ends just then, whichever of them
    /// has the higher id: both changes had the same count, and the id decided (a test of two copies that
    /// failed once on a busy computer).
    #[test]
    fn a_tempo_set_by_hand_wins_over_a_join_window_ending() {
        for (ida, idb) in [(1, 2), (2, 1)] {
            let (a, b) = (Mutex::new(State::new(ida)), Mutex::new(State::new(idb)));
            says(&a.lock().unwrap(), &b);
            says(&b.lock().unwrap(), &a);
            a.lock().unwrap().set_tempo(133.0);
            b.lock().unwrap().now_the_session();
            says(&a.lock().unwrap(), &b);
            says(&b.lock().unwrap(), &a);
            assert_eq!((a.lock().unwrap().tempo, b.lock().unwrap().tempo), (133.0, 133.0), "ids {ida} and {idb}");
        }
    }

    #[test]
    fn two_copies_find_each_other_and_share_the_tempo() {
        // both on this computer only, on a port of the test's own
        let port = 20000 + (std::process::id() % 9000) as u16;
        let ra = Arc::new(Readout::default());
        let rb = Arc::new(Readout::default());
        let a = NetSync::start(ra, port, true);
        let b = NetSync::start(rb, port, true);
        assert!(wait(|| a.state().peers == 1 && b.state().peers == 1), "they find each other");
        assert!(a.state().port == port || b.state().port == port, "one listens on the shared port");
        a.state().set_tempo(133.0);
        assert!(wait(|| (b.state().tempo - 133.0).abs() < 1e-9), "the tempo reaches the other copy");
        b.state().set_tempo(97.0);
        assert!(wait(|| (a.state().tempo - 97.0).abs() < 1e-9), "and back");
        drop(b);
        assert!(wait(|| a.state().peers == 0), "a copy leaving says so");
    }

    /// A copy that has played alone past the join window is the session: one that starts
    /// later with a tempo of its own takes the session's, it doesn't switch the session to its
    /// own (the rule runs in the network thread) (#192).
    #[test]
    fn a_copy_joining_later_takes_the_sessions_tempo() {
        let port = 40000 + (std::process::id() % 9000) as u16;
        let a = NetSync::start(Arc::new(Readout::default()), port, true);
        std::thread::sleep(JOIN_WINDOW + Duration::from_millis(500));
        a.state().set_tempo(128.0);
        let b = NetSync::start(Arc::new(Readout::default()), port, true);
        b.state().set_tempo(100.0);
        assert!(wait(|| a.state().peers == 1 && b.state().peers == 1), "they find each other");
        assert!(wait(|| (b.state().tempo - 128.0).abs() < 1e-9), "the newcomer takes the session's tempo: {}", b.state().tempo);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(a.state().tempo, 128.0, "the session keeps its tempo");
    }

    /// Copies started together, whose tempo nobody has touched, are the session too: one that joins
    /// later takes their tempo, whatever its id - it switched them to its own about every other time
    /// (#1515).
    #[test]
    fn a_copy_joining_copies_started_together_takes_their_tempo() {
        let port = 11000 + (std::process::id() % 9000) as u16;
        let start = |tempo: f64, id: u64| {
            let n = NetSync::start(Arc::new(Readout::default()), port, true);
            {
                let mut st = n.state();
                (st.id, st.tempo_st, st.run_st) = (id, Stamp(0, id), Stamp(0, id));
                st.set_tempo(tempo);
            }
            n
        };
        let (a, b) = (start(128.0, 5), start(128.0, 6));
        assert!(wait(|| a.state().peers == 1 && b.state().peers == 1), "they find each other");
        std::thread::sleep(JOIN_WINDOW + Duration::from_millis(500));
        let c = start(100.0, u64::MAX - 1);
        assert!(wait(|| c.state().peers == 2 && a.state().peers == 2 && b.state().peers == 2), "the third finds them");
        assert!(wait(|| c.state().tempo == 128.0), "it takes their tempo: {}", c.state().tempo);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!((a.state().tempo, b.state().tempo), (128.0, 128.0), "the session keeps its own");
    }

    /// Network Sync whose thread can't start says so in Settings (its state's error), instead
    /// of showing as on with no error while it never syncs (#368).
    #[test]
    fn a_network_sync_that_cannot_start_says_why() {
        FAIL_START.with(|f| f.set(true));
        let ns = NetSync::start(Arc::new(Readout::default()), 0, true);
        FAIL_START.with(|f| f.set(false));
        let err = ns.state().error.clone();
        assert!(err.as_deref().is_some_and(|e| e.contains("couldn't start")), "the reason is shown: {err:?}");
    }

    /// A copy flooded with packets still sends: at most `MAX_READS` are read a round, then it
    /// sends and tidies (a stream of them kept it reading for good) (#29).
    #[test]
    fn a_flooded_copy_still_sends() {
        let port = 30000 + (std::process::id() % 9000) as u16;
        let (ra, rb) = (Arc::new(Readout::default()), Arc::new(Readout::default()));
        let a = NetSync::start(ra, port, true);
        let b = NetSync::start(rb, port, true);
        assert!(wait(|| a.state().peers == 1 && b.state().peers == 1), "they find each other");
        // the copy on the shared port is flooded with packets that aren't messages
        let (flooded, other) = if a.state().port == port { (&a, &b) } else { (&b, &a) };
        let stop = Arc::new(AtomicBool::new(false));
        let flood: Vec<_> = (0..6)
            .map(|_| {
                let stop = stop.clone();
                std::thread::spawn(move || {
                    let s = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    while !stop.load(Ordering::Relaxed) {
                        let _ = s.send_to(b"flood", (Ipv4Addr::LOCALHOST, port));
                    }
                })
            })
            .collect();
        std::thread::sleep(Duration::from_millis(200));
        flooded.state().set_tempo(111.0);
        let reached = wait(|| (other.state().tempo - 111.0).abs() < 1e-9);
        stop.store(true, Ordering::Relaxed);
        for f in flood {
            let _ = f.join();
        }
        assert!(reached, "the flooded copy's tempo still reaches the other");
    }
}
