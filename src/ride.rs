//! Automation Arm: a track's volume or pan moved while the timeline plays is written into its
//! automation lane (#1286). From where the move starts the lane is what the control does; once it
//! is let go the lane goes on as it was. A move is one undo step, points included.

use crate::app::App;
use crate::model::{AutoLane, AutoPoint, AutoTarget};

/// How far a written lane may be from the moves made (a quarter of a dB on a fader): points closer
/// to the line between their neighbours than this are left out, so a move isn't a point a frame.
const CLOSE: f32 = 0.25 / 76.0;

/// A move this short (beats) is a jump - a double-click, a mapped key: it holds until the lane's
/// next point, where a longer move gives the lane back as soon as it is let go.
const JUMP: f64 = 1.0 / 16.0;

/// How long before the loop's end (beats) a control held is carried over to its start, for the transport
/// to find there.
const SOON: f64 = 0.25;

/// A control being moved while the timeline plays.
pub struct Ride {
    uid: u64,
    target: AutoTarget,
    /// The lane as it was before.
    was: Option<AutoLane>,
    /// Where the move began, and the value heard just before it.
    from: f64,
    before: f32,
    /// Known to be a move, however short this part of it is: it was held when the timeline went
    /// round the loop, or elsewhere.
    held: bool,
    /// What was written since, in beat order.
    points: Vec<AutoPoint>,
    /// The place heard at the last frame and the one before, and the transport's clock at the last.
    at: f64,
    prev: f64,
    clock: f64,
    /// The loop's start, while the transport is about to go round or plays there already, though what
    /// is heard isn't there yet (Delay Compensation's wait): the lane holds the control's value from
    /// there until then.
    ahead: Option<f64>,
}

fn point(beat: f64, value: f32) -> AutoPoint {
    AutoPoint { beat, value, curve: 0.0 }
}

impl Ride {
    fn new(uid: u64, target: AutoTarget, was: Option<AutoLane>, (at, clock): (f64, f64), before: f32) -> Self {
        let before = was.as_ref().filter(|l| !l.points.is_empty()).map_or(before, |l| l.value_at(at));
        Ride { uid, target, was, from: at, before, held: false, points: vec![], at, prev: at, clock, ahead: None }
    }

    /// The control stands at `value` now.
    fn put(&mut self, value: f32) {
        if let Some(l) = self.points.last().copied() {
            if l.beat >= self.at {
                self.points.pop();
            } else if self.prev > l.beat {
                // (held still until the last frame: no slope from where it last moved)
                self.points.push(point(self.prev, l.value));
            }
        }
        self.points.push(point(self.at, value));
    }

    /// The lane with the move in it. While it goes on (`done` false) its last value holds, and
    /// what comes after is put back once it is let go: the control is heard as it stands.
    fn lane(&self, done: bool) -> AutoLane {
        let was = self.was.as_ref();
        let mut points: Vec<AutoPoint> = was.map_or(vec![], |l| l.points.iter().take_while(|p| p.beat < self.from).copied().collect());
        if let (Some(p), Some(l)) = (points.last_mut(), was) {
            p.curve = l.piece_curve(p.beat, self.from);
        }
        if self.points.first().is_none_or(|p| (p.value - self.before).abs() > 1e-6) {
            points.push(point(self.from, self.before));
        }
        thin(&self.points, &mut points);
        if done && let Some(v) = self.points.last().map(|p| p.value) {
            let next = was.and_then(|l| l.points.iter().position(|p| p.beat > self.at).map(|k| (l, k)));
            let jump = !self.held && self.at - self.from < JUMP;
            let held = match next {
                Some((l, k)) if jump => l.points[k].beat,
                _ => self.at,
            };
            if points.last().is_some_and(|p| p.beat < held) {
                points.push(point(held, v));
            }
            // (after its last point too, where the lane goes on at that value: with none put back
            // the move's last value stayed for the rest of the song)
            if let Some(l) = was.filter(|l| !jump && !l.points.is_empty()) {
                let curve = next.map_or(0.0, |(l, k)| l.piece_curve(self.at, l.points[k].beat));
                points.push(AutoPoint { beat: self.at, value: l.value_after(self.at), curve });
            }
            if let Some((l, k)) = next {
                points.extend_from_slice(&l.points[k..]);
            }
        }
        // (the engine reads the lane at the loop's start before that is heard: it still had its old values
        // there, and the control jumped back for as long as the wait - #1816)
        if let (false, Some(start), Some(v)) = (done, self.ahead.filter(|s| *s < self.from), self.points.last().map(|p| p.value)) {
            let first = was.filter(|l| !l.points.is_empty()).map_or(self.before, |l| l.value_at(start));
            points.retain(|p| p.beat < start || p.beat >= self.from);
            let k = points.iter().take_while(|p| p.beat < start).count();
            points.splice(k..k, [point(start, first), point(start, v), point(self.from, v)]);
        }
        AutoLane { target: self.target, points, unlinked: was.map_or(0.0, |l| l.unlinked) }
    }
}

/// Adds `pts` to `out` without those the line between their neighbours passes within `CLOSE`.
fn thin(pts: &[AutoPoint], out: &mut Vec<AutoPoint>) {
    let (Some(a), Some(b)) = (pts.first(), pts.last()) else { return };
    out.push(*a);
    let mut todo = vec![(0, pts.len() - 1)];
    let mut keep = vec![];
    while let Some((i, j)) = todo.pop() {
        let (p, q) = (pts[i], pts[j]);
        let off = |r: &AutoPoint| (r.value - (p.value + (q.value - p.value) * ((r.beat - p.beat) / (q.beat - p.beat).max(1e-9)) as f32)).abs();
        let far = (i + 1..j).map(|k| (k, off(&pts[k]))).max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((k, d)) = far && d > CLOSE {
            keep.push(k);
            todo.extend([(i, k), (k, j)]);
        }
    }
    keep.sort_unstable();
    out.extend(keep.into_iter().map(|k| pts[k]));
    if pts.len() > 1 {
        out.push(*b);
    }
}

/// A track's id, volume (dB) and pan, as before a move.
pub type Mix = (u64, f32, f32);

impl App {
    /// Every track's, return's and Main's volume and pan now, for `write_rides`.
    pub(crate) fn mix_now(&self) -> Vec<Mix> {
        self.song.all_tracks().map(|t| (t.uid, t.volume_db, t.pan)).collect()
    }

    /// Whether the timeline is what track `uid` plays now: its lanes are in force. (A session clip
    /// that took the track over, or a stopped transport, leaves them out.)
    fn timeline_plays(&self, uid: u64) -> bool {
        self.rv.playing && self.rv.heard().0 >= 0.0 && self.rv.tracks.get(&uid).is_none_or(|v| v.playing.is_none() && !v.arr_off)
    }

    /// The person moved volumes or pans, `before` as they were: with Automation Arm on and the
    /// timeline playing, each that differs now is written into its lane. Called as part of the
    /// edit that moved them.
    pub(crate) fn write_rides(&mut self, before: &[Mix]) {
        if !self.auto_arm {
            return;
        }
        // (where it is heard, not the transport's own place: with Delay Compensation's wait the move
        // lay that much late in the lane - #1578)
        let place = self.rv.heard();
        for &(uid, db, pan) in before {
            if !self.timeline_plays(uid) {
                continue;
            }
            let Some(t) = self.song.all_tracks_mut().find(|t| t.uid == uid) else { continue };
            let moves = [(AutoTarget::Volume, crate::model::volume_norm(db), t.volume_db != db), (AutoTarget::Pan, crate::model::pan_norm(pan), t.pan != pan)];
            for (target, was, moved) in moves {
                let Some(now) = target.current_norm(t).filter(|_| moved) else { continue };
                let k = self.rides.iter().position(|r| r.uid == uid && r.target == target).unwrap_or_else(|| {
                    self.rides.push(Ride::new(uid, target, t.auto_lane(target).cloned(), place, was));
                    self.rides.len() - 1
                });
                self.rides[k].put(now);
                t.set_auto_lane(self.rides[k].lane(false));
            }
        }
    }

    /// Follows the playhead with the controls being moved, once a frame: one held still goes on
    /// writing, over the loop's end too; where the timeline stops, or goes elsewhere, the lane
    /// gets back what comes after.
    pub(crate) fn ride_frame(&mut self) {
        if self.rides.is_empty() {
            return;
        }
        let (beat, clock) = self.rv.heard();
        let (start, end) = (self.song.loop_start, self.song.loop_start + self.song.loop_len);
        // (the transport has gone round, or is a few blocks from it: the next look may be too late)
        let round = self.song.loop_on && (start..=end + 1e-3).contains(&beat) && self.rv.beat >= start && (self.rv.beat < beat - 1e-6 || self.rv.beat >= end - SOON);
        for mut r in std::mem::take(&mut self.rides) {
            let plays = self.timeline_plays(r.uid);
            let ahead = (plays && round).then_some(start);
            if ahead != r.ahead {
                r.ahead = ahead;
                if let Some(t) = self.song.all_tracks_mut().find(|t| t.uid == r.uid) {
                    t.set_auto_lane(r.lane(false));
                }
                self.changed();
            }
            // (the two are read one after the other while the engine plays on: a block apart at most)
            if plays && beat >= r.at && (beat - r.at - (clock - r.clock)).abs() < 0.25 {
                (r.prev, r.at, r.clock) = (r.at, beat, clock);
                self.rides.push(r);
                continue;
            }
            let looped = plays && self.song.loop_on && beat < r.at && beat >= start && r.at <= end + 1e-3;
            if looped {
                r.at = end;
            }
            // (held as the timeline went on elsewhere: no jump, to be written on past here)
            r.held |= plays;
            let held = r.points.last().map(|p| p.value);
            self.end_ride(&r);
            if let (true, Some(v)) = (plays, held) {
                let was = self.song.all_tracks().find(|t| t.uid == r.uid).and_then(|t| t.auto_lane(r.target)).cloned();
                let mut next = Ride::new(r.uid, r.target, was, (if looped { start } else { beat }, clock), v);
                next.held = true;
                next.put(v);
                next.at = beat;
                if let Some(t) = self.song.all_tracks_mut().find(|t| t.uid == r.uid) {
                    t.set_auto_lane(next.lane(false));
                }
                self.rides.push(next);
            }
            self.changed();
        }
    }

    fn end_ride(&mut self, r: &Ride) {
        if let Some(t) = self.song.all_tracks_mut().find(|t| t.uid == r.uid) {
            t.set_auto_lane(r.lane(true));
        }
    }

    /// The moves are over (they become an undo step now): each lane goes on as it was from where
    /// its control was let go. Whether there were any.
    pub(crate) fn end_rides(&mut self) -> bool {
        let rides = std::mem::take(&mut self.rides);
        for r in &rides {
            self.end_ride(r);
        }
        !rides.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::View;
    use crate::model::{MapTarget, TrackKind};
    use crate::testui::Harness;
    use egui::{Event, Id, Pos2, vec2};

    /// Two tracks, `view` shown, the timeline playing, and Automation Arm on as its button puts it.
    fn playing(view: View) -> (App, Harness, u64) {
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        app.song.add_track(TrackKind::Audio, 0);
        app.song.add_track(TrackKind::Audio, 0);
        app.song.fix();
        app.view = view;
        app.show_mixer = true;
        app.changed();
        app.finish_edit();
        assert!(!app.auto_arm, "off until it is asked for");
        let mut bar = Harness::new(2200.0, 60.0);
        let mut draw = |ui: &mut egui::Ui| {
            let ctx = ui.ctx().clone();
            app.control_bar(ui, &ctx)
        };
        bar.frame(vec![], &mut draw);
        bar.frame(vec![], &mut draw);
        let b = bar.rect_of(Id::new("cb_autoarm")).expect("the button");
        bar.click(b.center(), false, &mut draw);
        assert!(app.auto_arm, "its button turns it on");
        app.rv.playing = true;
        let uid = app.song.tracks[0].uid;
        let mut h = Harness::new(1400.0, 700.0);
        for _ in 0..3 {
            frame(&mut app, &mut h, 0.0, vec![]);
        }
        (app, h, uid)
    }

    /// A frame `on` beats later.
    fn frame(app: &mut App, h: &mut Harness, on: f64, events: Vec<Event>) {
        app.rv.beat += on;
        app.rv.clock += on;
        app.ride_frame();
        h.frame(events, &mut |ui: &mut egui::Ui| if app.view == View::Session { app.session_view(ui) } else { app.arrange_view(ui) });
        if app.change_pending() {
            app.settle_edits();
        }
    }

    fn button(at: Pos2, pressed: bool) -> Vec<Event> {
        vec![Event::PointerMoved(at), crate::testui::button(at, pressed)]
    }

    /// Control `id` dragged from beat 4: up in steps to beat 5, held still to beat 7, up again to
    /// beat 8 and let go.
    fn drag(app: &mut App, h: &mut Harness, id: Id) {
        (app.rv.beat, app.rv.clock) = (4.0, 4.0);
        let mut at = h.rect_of(id).unwrap_or_else(|| panic!("{id:?} is drawn")).center();
        frame(app, h, 0.0, vec![Event::PointerMoved(at)]);
        frame(app, h, 0.0, button(at, true));
        for k in 0..40 {
            if !(10..30).contains(&k) {
                at += vec2(0.0, -3.0);
            }
            frame(app, h, 0.1, vec![Event::PointerMoved(at)]);
        }
        frame(app, h, 0.0, button(at, false));
        app.finish_edit();
    }

    fn lane(app: &App, uid: u64, target: AutoTarget) -> AutoLane {
        app.song.all_tracks().find(|t| t.uid == uid).unwrap().auto_lane(target).cloned().unwrap_or_else(|| panic!("no {target:?} lane"))
    }

    /// The mixer's fader and pan, the Arrangement header's, and Main's: a drag while the timeline
    /// plays writes what was moved into its lane, held still where the hand held still, as one
    /// undo step (#1286).
    #[test]
    fn a_fader_moved_while_playing_is_written_into_its_lane() {
        for (view, name, target, main) in [
            (View::Session, "vol", AutoTarget::Volume, false),
            (View::Session, "volfield", AutoTarget::Volume, false),
            (View::Session, "pan", AutoTarget::Pan, false),
            (View::Session, "vol", AutoTarget::Volume, true),
            (View::Arrange, "arrvol", AutoTarget::Volume, false),
            (View::Arrange, "arrpan", AutoTarget::Pan, false),
        ] {
            let (mut app, mut h, uid) = playing(view);
            let uid = if main { app.song.master.uid } else { uid };
            app.song.all_tracks_mut().find(|t| t.uid == uid).unwrap().volume_db = -20.0;
            app.changed();
            app.finish_edit();
            let was = target.current_norm(app.song.all_tracks().find(|t| t.uid == uid).unwrap()).unwrap();
            let steps = app.changes;
            drag(&mut app, &mut h, Id::new((name, uid)));
            let l = lane(&app, uid, target);
            let now = target.current_norm(app.song.all_tracks().find(|t| t.uid == uid).unwrap()).unwrap();
            let what = format!("{name}: {:?}", l.points);
            assert!(now > was + 0.05 && app.changes > steps, "{what}");
            assert_eq!(l.value_at(3.9), was, "before the move: {what}");
            assert_eq!(l.value_at(99.0), now, "after it: {what}");
            // (held still from beat 5 to 7, and part of the way there)
            let held = l.value_at(6.0);
            assert!(held > was + 0.02 && held < now - 0.02, "{what}");
            assert!((l.value_at(5.2) - held).abs() < 0.005 && (l.value_at(6.9) - held).abs() < 0.005, "{what}");
            assert!(l.points.len() < 14, "not a point a frame: {what}");
            assert!(l.points.is_sorted_by(|a, b| a.beat <= b.beat), "{what}");
            // one Undo takes back the move and its points
            app.undo();
            let t = app.song.all_tracks().find(|t| t.uid == uid).unwrap();
            assert_eq!((target.current_norm(t), t.auto_lane(target).is_none()), (Some(was), true), "{name}");
        }
    }

    /// A control moved to what is heard is written where that is, not where the transport is by then:
    /// with everything held back 100 ms, moved as beat 2 is heard and let go on beat 3, the lane moves
    /// from 2 to 3 (#1578); so too round the loop's end. With no wait, at the transport's place.
    #[test]
    fn a_move_is_written_where_it_is_heard() {
        for (delay, looped) in [(0.0, false), (-100.0, false), (-100.0, true)] {
            let (mut app, uid, wait) = held_back(delay, |a| (a.song.loop_on, a.song.loop_start, a.song.loop_len) = (looped, 0.0, 2.5));
            assert_eq!(wait, if delay < 0.0 { 75 } else { 0 });
            // (a look at the engine every 5 blocks; 375 blocks a beat)
            let mut moved = 0;
            for block in (0..1_400 + wait).step_by(5) {
                app.read_engine(block as f64 * 64.0 / 48_000.0);
                app.ride_frame();
                if (750 + wait..1_125 + wait).contains(&block) {
                    moved += 1;
                    app.set_mapping_value(MapTarget::Volume(uid), 0.3 + 0.005 * moved as f32);
                } else if block >= 1_125 + wait && moved > 0 {
                    app.finish_edit();
                    app.end_rides();
                    break;
                }
                let mut rt = app.engine.lock();
                rt.render(320);
                rt.publish();
            }
            let l = lane(&app, uid, AutoTarget::Volume);
            let what = format!("delay {delay}, looped {looped}: {:?}", l.points);
            let at: Vec<f64> = l.points.iter().map(|p| p.beat).collect();
            let near = |b: f64| at.iter().any(|x| (x - b).abs() < 0.03);
            assert!(near(2.0), "from beat 2: {what}");
            if looped {
                assert!(near(2.5) && near(0.5) && !at.iter().any(|b| (0.55..1.95).contains(b)), "to the loop's end, and on to beat 0.5: {what}");
            } else {
                assert!(near(3.0) && !at.iter().any(|b| *b < 1.97 || *b > 3.03), "to beat 3: {what}");
            }
        }
    }

    /// A control moved and let go within one frame, and a locator, lie where they are heard too, not where
    /// the transport is by then (#1578, #1744).
    #[test]
    fn a_click_and_a_locator_lie_where_they_are_heard() {
        for delay in [0.0, -100.0] {
            let (mut app, uid, wait) = held_back(delay, |_| {});
            assert_eq!(wait, if delay < 0.0 { 75 } else { 0 });
            // (375 blocks a beat: the click as beat 2 is heard, the locator at 2.4 - the nearest beat is 2,
            // and with the wait's fifth of a beat on it would be 3)
            for block in (0..=900 + wait).step_by(5) {
                app.read_engine(block as f64 * 64.0 / 48_000.0);
                app.ride_frame();
                if block == 750 + wait {
                    app.set_mapping_value(MapTarget::Volume(uid), 0.3);
                    app.finish_edit();
                    app.end_rides();
                }
                let mut rt = app.engine.lock();
                rt.render(320);
                rt.publish();
            }
            app.add_locator();
            let l = lane(&app, uid, AutoTarget::Volume);
            assert!(l.points.iter().any(|p| (p.beat - 2.0).abs() < 0.03) && !l.points.iter().any(|p| (2.03..3.0).contains(&p.beat)), "delay {delay}: {:?}", l.points);
            assert_eq!(app.song.locators.iter().map(|l| l.beat).collect::<Vec<_>>(), [2.0], "delay {delay}");
        }
    }

    /// Two audio tracks at 120 BPM, the second `delay` ms late (early below 0), playing with Automation Arm
    /// on, the Set first changed by `set`: the program, the first track, and how many blocks of 64 are
    /// held back.
    fn held_back(delay: f32, set: impl FnOnce(&mut App)) -> (App, u64, usize) {
        let mut app = App::for_tests();
        app.song = crate::model::Song::empty();
        app.song.tempo = 120.0;
        for k in 0..2 {
            app.song.add_track(TrackKind::Audio, k);
        }
        app.song.tracks[1].delay_ms = delay;
        set(&mut app);
        app.song.fix();
        app.finish_edit();
        app.auto_arm = true;
        let uid = app.song.tracks[0].uid;
        app.engine.lock().rebuild_at(48_000.0);
        app.engine.sync_song(&app.song);
        app.engine.lock().render(64);
        app.engine.lock().play();
        let wait = app.engine.lock().pdc_total / 64;
        (app, uid, wait)
    }

    /// A lane that is there keeps its shape before the move and after it is let go; one jump
    /// holds until the lane's next point; the engine plays the move while it goes on (#1286).
    #[test]
    fn a_move_goes_over_a_lane_and_the_lane_goes_on() {
        let (mut app, mut h, uid) = playing(View::Session);
        let ramp = AutoLane { target: AutoTarget::Volume, points: vec![AutoPoint { beat: 0.0, value: 0.0, curve: 0.5 }, point(16.0, 0.4), point(20.0, 0.1)], unlinked: 0.0 };
        app.song.tracks[0].auto = vec![ramp.clone()];
        app.changed();
        app.finish_edit();
        drag(&mut app, &mut h, Id::new(("vol", uid)));
        let l = lane(&app, uid, AutoTarget::Volume);
        for b in [0.0, 1.0, 3.9, 8.1, 12.0, 16.0, 18.0, 20.0] {
            assert!((l.value_at(b) - ramp.value_at(b)).abs() < 0.01, "at {b}: {} for {}, {:?}", l.value_at(b), ramp.value_at(b), l.points);
        }
        assert!((l.value_at(7.9) - app.song.tracks[0].auto_lane(AutoTarget::Volume).unwrap().value_at(7.95)).abs() < 0.1 && l.value_at(7.9) > 0.9, "{:?}", l.points);
        // a mapped key's jump
        (app.rv.beat, app.rv.clock) = (17.0, 30.0);
        app.run_mapping_in(MapTarget::Volume(uid), (0.7, 0.8));
        app.finish_edit();
        let l = lane(&app, uid, AutoTarget::Volume);
        let v = l.value_at(17.5);
        assert!((v - 0.7).abs() < 0.001 || (v - 0.8).abs() < 0.001, "{:?}", l.points);
        assert_eq!((l.value_at(19.9), l.value_at(21.0)), (v, 0.1));
    }

    /// A controller's knob mapped to the pan writes too (#1286).
    #[test]
    fn a_mapped_knob_writes_its_moves() {
        let (mut app, _, uid) = playing(View::Session);
        (app.rv.beat, app.rv.clock) = (2.0, 2.0);
        app.set_mapping_value(MapTarget::Pan(uid), 0.9);
        app.finish_edit();
        let l = lane(&app, uid, AutoTarget::Pan);
        assert_eq!((l.value_at(1.9), l.value_at(3.0)), (0.5, 0.9));
    }

    /// While a control is moved its value is what plays, whatever the lane does further on; held
    /// over the loop's end it is written up to there and on from the loop's start (#1286).
    #[test]
    fn a_held_fader_is_heard_and_goes_round_the_loop() {
        let (mut app, _, uid) = playing(View::Session);
        app.song.tracks[0].auto = vec![AutoLane { target: AutoTarget::Volume, points: vec![point(0.0, 0.2), point(8.0, 0.2), point(9.0, 0.6)], unlinked: 0.0 }];
        (app.song.loop_on, app.song.loop_start, app.song.loop_len) = (true, 0.0, 8.0);
        app.changed();
        app.finish_edit();
        let before = lane(&app, uid, AutoTarget::Volume);
        (app.rv.beat, app.rv.clock) = (7.0, 7.0);
        app.surface_act(crate::surface::Act::Volume { strip: 0, db: -5.0 });
        let v = crate::model::volume_norm(-5.0);
        assert_eq!(lane(&app, uid, AutoTarget::Volume).value_at(8.9), v, "heard as it stands");
        let on = |app: &mut App, beat: f64, clock: f64| {
            (app.rv.beat, app.rv.clock) = (beat, clock);
            app.ride_frame();
        };
        on(&mut app, 7.9, 7.9);
        on(&mut app, 0.1, 8.1);
        on(&mut app, 1.0, 9.0);
        app.finish_edit();
        let l = lane(&app, uid, AutoTarget::Volume);
        let at = |b: f64| (l.value_at(b) * 1000.0).round() / 1000.0;
        let v = (v * 1000.0).round() / 1000.0;
        assert_eq!((at(0.05), at(0.9), at(1.1), at(6.9), at(7.1), at(7.95), at(9.0)), (v, v, 0.2, 0.2, v, v, 0.6), "{:?}", l.points);
        app.undo();
        assert_eq!(lane(&app, uid, AutoTarget::Volume), before, "one step");
    }

    /// A fader held down over the loop's end stays down as the next round begins, with Delay Compensation's
    /// wait and without: the engine plays round that much before it is heard, and read the lane's old
    /// values there (#1816). Let go before the end is heard, nothing is written at the loop's start.
    #[test]
    fn a_held_fader_stays_down_round_the_loop() {
        // (round a loop that doesn't begin with the song too: what is heard before the first sound is beat 0,
        // which hid the wait's part in the first - #1883)
        for (delay, let_go, start) in [(0.0, false, 0.0), (-200.0, false, 0.0), (-200.0, true, 0.0), (0.0, false, 4.0), (-200.0, false, 4.0), (-200.0, true, 4.0)] {
            let (mut app, uid, wait) = held_back(delay, |a| {
                let mut c = crate::model::Clip::midi("tone", [0, 0, 0], 4.0);
                c.audio = Some(crate::model::AudioRef { path: "tone.wav".into(), data: Some(std::sync::Arc::new(crate::model::AudioData::new(48_000.0, vec![vec![0.5; 96_000]; 2]))) });
                a.song.tracks[0].arrangement = vec![crate::model::ArrClip::new(start, 4.0, c)];
                (a.song.loop_on, a.song.loop_start, a.song.loop_len) = (true, start, 4.0);
            });
            app.engine.lock().locate(start);
            assert_eq!(wait, (-delay * 48.0 / 64.0) as usize);
            app.show_mixer = true;
            let mut h = Harness::new(1400.0, 700.0);
            let mut look = |app: &mut App, events: Vec<Event>| {
                let mut rect = Pos2::ZERO;
                h.frame(events, &mut |ui: &mut egui::Ui| app.session_view(ui));
                if let Some(r) = h.rect_of(Id::new(("vol", uid))) {
                    rect = r.center();
                }
                rect
            };
            for _ in 0..3 {
                look(&mut app, vec![]);
            }
            let fader = look(&mut app, vec![]);
            // (a look every 10 blocks, a sixtieth of a second; 375 blocks a beat: down in beat 2, held)
            let (mut low, mut after) = (0.0f32, 0.0f32);
            for block in (0..2_600 + wait).step_by(10) {
                app.read_engine(block as f64 * 64.0 / 48_000.0);
                app.ride_frame();
                let down = fader + vec2(0.0, (block.clamp(750, 900) - 750) as f32 * 0.4);
                let mut events = vec![Event::PointerMoved(down)];
                if block == 750 {
                    events.push(crate::testui::button(down, true));
                }
                let gone = let_go && block == 1_500 + wait / 20 * 10;
                if gone {
                    events.push(crate::testui::button(down, false));
                }
                look(&mut app, events);
                if app.change_pending() {
                    app.settle_edits();
                }
                if gone {
                    app.finish_edit();
                    assert!(app.rides.is_empty());
                }
                app.engine.sync_song(&app.song);
                let mut rt = app.engine.lock();
                for k in block..block + 10 {
                    rt.render(64);
                    let level = rt.out.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                    if k == 1_400 + wait {
                        low = level;
                    }
                    if (1_500 + wait + 2..2_200 + wait).contains(&k) {
                        after = after.max(level);
                    }
                }
                rt.publish();
            }
            let what = format!("delay {delay}, let go {let_go}, from {start}: {low} at the loop's end, {after} after it");
            if let_go {
                assert!(low > 0.0 && after > low * 2.0, "the next round as it was: {what}");
                let l = lane(&app, uid, AutoTarget::Volume);
                assert!(l.value_at(start) > 0.85, "{:?}", l.points);
            } else {
                assert!(low > 0.0 && after < low * 1.05, "{what}");
            }
        }
    }

    /// Let go past the lane's last point, the lane goes on at its last value to the end of the song,
    /// as the manual says ("let go, and the lane goes on as it was"): the move's last value stayed
    /// (#1286).
    #[test]
    fn a_move_after_the_lanes_last_point_ends_when_it_is_let_go() {
        for points in [vec![point(0.0, 0.2)], vec![point(0.0, 0.6), point(2.0, 0.2)], vec![point(0.0, 0.6), point(6.0, 0.2)]] {
            let (mut app, mut h, uid) = playing(View::Session);
            let was = AutoLane { target: AutoTarget::Volume, points, unlinked: 0.0 };
            app.song.tracks[0].auto = vec![was.clone()];
            app.changed();
            app.finish_edit();
            drag(&mut app, &mut h, Id::new(("vol", uid)));
            let l = lane(&app, uid, AutoTarget::Volume);
            assert!(l.value_at(7.9) > 0.8, "the move: {:?}", l.points);
            for b in [0.0, 1.0, 3.9, 8.1, 30.0, 999.0] {
                assert!((l.value_at(b) - was.value_at(b)).abs() < 0.01, "at {b}: {} for {}: {:?}", l.value_at(b), was.value_at(b), l.points);
            }
        }
        let said = crate::test_dir::repo_text("docs/04-arrangement-view.md").map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "));
        assert!(said.is_none_or(|t| t.contains("let go, and the lane goes on as it was")));
    }

    /// A control held over the loop's end is a move however near the end, or the start, it is
    /// taken or let go: written up to the end and from the start, with the lane as it was past the
    /// loop and after the letting go, also after its last point (#1286).
    #[test]
    fn a_move_round_the_loop_stays_inside_it() {
        let v = crate::model::volume_norm(-5.0);
        for points in [vec![point(0.0, 0.2)], vec![point(0.0, 0.2), point(9.0, 0.2), point(12.0, 0.6)]] {
            for (from, off) in [(7.97, 1.0), (7.0, 0.03), (7.97, 0.03)] {
                let (mut app, _, uid) = playing(View::Session);
                let was = AutoLane { target: AutoTarget::Volume, points: points.clone(), unlinked: 0.0 };
                app.song.tracks[0].auto = vec![was.clone()];
                (app.song.loop_on, app.song.loop_start, app.song.loop_len) = (true, 0.0, 8.0);
                app.changed();
                app.finish_edit();
                (app.rv.beat, app.rv.clock) = (from, from);
                app.surface_act(crate::surface::Act::Volume { strip: 0, db: -5.0 });
                // (a frame a tenth of a beat, as a held control has them)
                let mut clock: f64 = from;
                while clock < 8.0 + off {
                    clock = (clock + 0.1).min(if clock < 7.99 { 7.99 } else { 8.0 + off });
                    (app.rv.beat, app.rv.clock) = (if clock < 8.0 { clock } else { clock - 8.0 }, clock);
                    app.ride_frame();
                }
                app.finish_edit();
                let l = lane(&app, uid, AutoTarget::Volume);
                let what = format!("{from} to {off}: {:?}", l.points);
                for b in [(from + 8.0) / 2.0, 7.995, off * 0.9] {
                    assert!((l.value_at(b) - v).abs() < 0.001, "at {b}, {what}");
                }
                for b in [off + 0.01, 3.0, from - 0.01, 8.01, 8.9, 10.0, 12.0, 50.0] {
                    assert!((l.value_at(b) - was.value_at(b)).abs() < 0.001, "at {b}, {what}");
                }
            }
        }
    }

    /// Nothing is written with Automation Arm off, with the transport stopped, or on a track a
    /// session clip took over; a stop while a control is held gives the lane back (#1286).
    #[test]
    fn nothing_is_written_when_the_timeline_isnt_what_plays() {
        type Way = (&'static str, fn(&mut App, u64));
        let ways: [Way; 3] = [
            ("off", |a, _| a.auto_arm = false),
            ("stopped", |a, _| a.rv.playing = false),
            ("a session clip plays", |a, u| {
                a.rv.tracks.insert(u, crate::app::TrackView { arr_off: true, ..Default::default() });
            }),
        ];
        for (what, set) in ways {
            let (mut app, mut h, uid) = playing(View::Session);
            set(&mut app, uid);
            drag(&mut app, &mut h, Id::new(("vol", uid)));
            assert!(app.song.tracks[0].volume_db != 0.0, "{what}: it moved");
            assert!(app.song.tracks[0].auto.is_empty(), "{what}: {:?}", app.song.tracks[0].auto);
        }
        let (mut app, _, uid) = playing(View::Session);
        app.song.tracks[0].auto = vec![AutoLane { target: AutoTarget::Volume, points: vec![point(0.0, 0.2), point(8.0, 0.3)], unlinked: 0.0 }];
        app.surface_act(crate::surface::Act::Volume { strip: 0, db: -5.0 });
        assert!(lane(&app, uid, AutoTarget::Volume).value_at(8.0) > 0.8);
        app.rv.playing = false;
        app.ride_frame();
        assert_eq!(lane(&app, uid, AutoTarget::Volume).value_at(8.0), 0.3);
    }
}
