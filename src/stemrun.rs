//! Separate Stems to New Audio Tracks: the separation (src/stems.rs) on a thread of its own while the
//! window goes on drawing and the Set can be worked on, its four files put in when it is done - as
//! opening a Set is (#799). On the window's thread a long recording froze it (#1443).

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, mpsc};

use crate::app::{App, ClipSel};
use crate::editops::safe_file_name;
use crate::model::{ArrClip, AudioData, AudioRef, TrackKind, TrackRef, load_audio};
use crate::stems::STEM_NAMES;

/// A separation going on (`App::stem_run`). Dropped, it stops.
pub struct StemRun {
    /// The clip's name and id, and the file it plays: what the stems are of.
    name: String,
    clip: u64,
    path: String,
    /// That file's sound: Collect All and Save meanwhile gives it another path (#1498).
    data: Arc<AudioData>,
    /// The Set it is of (`App::set_gen`): another one in its place ends it.
    set_gen: u64,
    rx: mpsc::Receiver<StemFiles>,
    stop: Arc<AtomicBool>,
    percent: Arc<AtomicU32>,
}

impl Drop for StemRun {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl StemRun {
    /// What the status line says of it.
    pub fn progress(&self) -> String {
        format!("Separating {}: {} %", self.name, self.percent.load(Ordering::Relaxed))
    }
}

/// The stems written so far, by name. Its files go with it, unless the stems were put in the Set: one
/// stopped, or done too late, leaves none behind.
#[derive(Default)]
struct StemFiles {
    made: Vec<(&'static str, AudioRef)>,
    written: Vec<String>,
    /// The stems that couldn't be written.
    failed: Vec<&'static str>,
}

impl Drop for StemFiles {
    fn drop(&mut self) {
        for p in &self.written {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// The stems of `data`, each written to `dir` as `base` and its name; None when `stop` was set.
fn stem_files(data: &AudioData, dir: &Path, base: &str, stop: &AtomicBool, percent: &AtomicU32) -> Option<StemFiles> {
    let go = |done: f32| {
        percent.store((done * 90.0) as u32, Ordering::Relaxed);
        !stop.load(Ordering::Relaxed)
    };
    let stems = crate::stems::separate(data.ch(), data.sr, &go)?;
    let mut out = StemFiles::default();
    for (stem, name) in stems.iter().zip(STEM_NAMES) {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let frames = stem.first().map(|c| c.len()).unwrap_or(0);
        let mut inter = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let l = stem[0][i];
            inter.push(l);
            inter.push(stem.get(1).map(|c| c[i]).unwrap_or(l));
        }
        let path = dir.join(format!("{base} {name}.wav")).to_string_lossy().to_string();
        let Ok(path) = crate::engine::write_new_render(&inter, &path, data.sr as u32) else {
            out.failed.push(name);
            continue;
        };
        out.written.push(path.clone());
        match load_audio(&path) {
            Ok(audio) => out.made.push((name, AudioRef { path, data: Some(audio) })),
            Err(_) => out.failed.push(name),
        }
        percent.fetch_add(2, Ordering::Relaxed);
    }
    Some(out)
}

impl App {
    /// Separate Stems to New Audio Tracks: the selected audio clip's sound split into vocals, drums,
    /// bass and the rest, each on a new audio track right after the clip's own, in the same place and
    /// with the same timing (a copy of the clip playing its stem); the original clip is switched off,
    /// so together they sound as it did. It works on a thread of its own (`poll_stems` puts them in).
    pub fn separate_stems(&mut self) {
        if let Some(r) = &self.stem_run {
            let busy = format!("{} - Create > Stop Separating Stems ends it; then separate another", r.progress());
            self.notify(&busy);
            return;
        }
        if self.clip_out_of_sight() {
            return;
        }
        let Some(sel) = self.sel.clip() else {
            self.notify("Select an audio clip to separate");
            return;
        };
        let (ClipSel::Slot(ti, _) | ClipSel::Arr(ti, _)) = sel;
        let Some(clip) = self.clip_ref(sel).cloned() else { return };
        // (a frozen track's clip is its render: switched off, Unfreeze brought the part back
        // beside its stems, playing twice - #781)
        if self.song.tracks.get(ti).is_some_and(|t| t.frozen.is_some()) {
            self.notify("That track is frozen: unfreeze it first to separate its clip");
            return;
        }
        let Some((path, data)) = clip.audio.as_ref().and_then(|a| Some((a.path.clone(), a.data.clone()?))) else {
            self.notify("That isn't an audio clip (or its audio isn't loaded)");
            return;
        };
        if !crate::stems::fits(data.frames(), data.sr) {
            self.notify(&format!("Separate Stems takes recordings up to {} minutes: cut this one shorter first", (crate::stems::MAX_SECS / 60.0) as u32));
            return;
        }
        let dir = self.render_dir("Separated");
        let base = format!("{} {}", safe_file_name(&clip.name).trim(), self.file_stamp(&dir));
        let (tx, rx) = mpsc::channel();
        let (stop, percent) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let theirs = (stop.clone(), percent.clone());
        let ours = data.clone();
        #[cfg(test)]
        let fail = crate::engine::FAIL_RENDER_WRITE.with(|f| f.borrow().clone());
        let work = move || {
            #[cfg(test)]
            crate::engine::FAIL_RENDER_WRITE.with(|f| *f.borrow_mut() = fail);
            if let Some(files) = stem_files(&data, &dir, &base, &theirs.0, &theirs.1) {
                let _ = tx.send(files);
            }
        };
        if let Err(e) = std::thread::Builder::new().name("ablecraft-stems".into()).spawn(work) {
            self.notify(&format!("Separate Stems couldn't start: {e}"));
            return;
        }
        self.stem_run = Some(StemRun { name: clip.name.clone(), clip: clip.id, path, data: ours, set_gen: self.set_gen, rx, stop, percent });
        self.notify(&format!("Separating {} into stems: you can go on working (Create > Stop Separating Stems ends it)", clip.name));
    }

    /// Stops the separation going on: nothing is put in, and no file stays.
    pub fn stop_stems(&mut self) {
        if let Some(r) = self.stem_run.take() {
            self.notify(&format!("Stopped separating {}", r.name));
        }
    }

    /// Each frame while stems are being separated: puts them in when they are done, and not in the
    /// middle of a drag. Another Set in place of this one ends it.
    pub(crate) fn poll_stems(&mut self, ctx: &egui::Context) {
        let Some(r) = self.stem_run.as_ref() else { return };
        if r.set_gen != self.set_gen {
            self.stem_run = None;
            return;
        }
        let files = if self.person_busy() { Err(mpsc::TryRecvError::Empty) } else { r.rx.try_recv() };
        match files {
            Ok(files) => {
                if let Some(r) = self.stem_run.take() {
                    self.put_stems(&r, files);
                }
            }
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(250)),
            Err(mpsc::TryRecvError::Disconnected) => {
                let name = r.name.clone();
                self.stem_run = None;
                self.notify(&format!("Couldn't separate {name}"));
            }
        }
    }

    /// The stems of `r` on new tracks after the clip's, wherever the clip is by now, with the timing it
    /// has now.
    fn put_stems(&mut self, r: &StemRun, mut files: StemFiles) {
        if files.made.is_empty() {
            self.notify("The stems couldn't be written");
            return;
        }
        // (a stem that couldn't be written: the others go and the original plays on - switched off
        // with a stem missing, that part of its sound was gone without a word; left on beside the
        // others, they would play twice - #754)
        if !files.failed.is_empty() {
            self.notify(&format!("Separate Stems couldn't write the {} stem{}: nothing was changed (is the disk full?)", files.failed.join(", "), if files.failed.len() == 1 { "" } else { "s" }));
            return;
        }
        let here = |t: &crate::model::Track, ti: usize| {
            let slot = t.slots.iter().position(|c| c.as_ref().is_some_and(|c| c.id == r.clip)).map(|s| ClipSel::Slot(ti, s));
            slot.or_else(|| t.arrangement.iter().position(|a| a.clip.id == r.clip).map(|k| ClipSel::Arr(ti, k)))
        };
        let at = self.song.tracks.iter().enumerate().find_map(|(ti, t)| here(t, ti));
        let plays = |a: &AudioRef| a.path == r.path || a.data.as_ref().is_some_and(|d| Arc::ptr_eq(d, &r.data));
        let clip = at.and_then(|at| self.clip_ref(at)).filter(|c| c.audio.as_ref().is_some_and(plays)).cloned();
        // (a frozen track plays its render: the clip is in its original - #1499)
        if self.song.tracks.iter().any(|t| t.frozen.as_deref().is_some_and(|f| here(f, 0).is_some())) {
            self.notify(&format!("The stems of {} weren't put in: its track was frozen meanwhile", r.name));
            return;
        }
        let (Some(sel), Some(clip)) = (at, clip) else {
            self.notify(&format!("The stems of {} weren't put in: the clip is no longer there", r.name));
            return;
        };
        let (ClipSel::Slot(ti, _) | ClipSel::Arr(ti, _)) = sel;
        let place = if let ClipSel::Arr(_, k) = sel { Some(self.song.tracks[ti].arrangement[k].clone()) } else { None };
        // (what the person has picked by now stays picked: the new tracks aren't)
        let (picks, picked) = (self.sel.picks(), self.sel.track());
        let picked_uid = self.song.track(picked).map(|t| t.uid);
        let device = self.sel.device();
        let mut after = ti;
        for (name, audio) in std::mem::take(&mut files.made) {
            // a copy of the clip (its warping, loop and markers) playing the stem
            let mut c = clip.clone();
            c.id = crate::model::new_clip_id();
            // (on, even when the clip it came from was switched off: the stems stand in for it - #522)
            c.active = true;
            c.name = format!("{} {name}", clip.name);
            c.audio = Some(audio);
            self.sel.set_track(TrackRef::Track(after));
            // (plain: the default audio track's effects and level on each stem kept them from
            // adding up to the original - #779)
            let nt = self.insert_plain_track(TrackKind::Audio);
            let t = &mut self.song.tracks[nt];
            t.name = c.name.clone();
            match (&sel, &place) {
                (_, Some(a)) => t.arrangement.push(ArrClip { clip: c, ..a.clone() }),
                (ClipSel::Slot(_, s), None) => {
                    if t.slots.len() <= *s {
                        t.slots.resize(s + 1, None);
                    }
                    t.slots[*s] = Some(c);
                }
                _ => {}
            }
            after = nt;
        }
        files.written.clear();
        // the original clip off: the stems together sound as it did (its track is before the new
        // ones, so its place is the same)
        if let Some(c) = self.clip_mut(sel) {
            c.active = false;
        }
        let back = match picked {
            TrackRef::Track(_) => self.song.tracks.iter().position(|t| Some(t.uid) == picked_uid).map(TrackRef::Track),
            other => Some(other),
        };
        self.sel.set_track(back.unwrap_or(TrackRef::Track(ti)));
        self.sel.set_device(device);
        self.sel.put_back(picks);
        self.notify(&format!("Separated into {} stems on new tracks (the original clip is switched off)", STEM_NAMES.len()));
        self.changed();
    }

    /// For tests: runs what each frame does until the separation is over.
    #[cfg(test)]
    pub(crate) fn wait_for_stems(&mut self) {
        let ctx = egui::Context::default();
        let t0 = std::time::Instant::now();
        while self.stem_run.is_some() {
            assert!(t0.elapsed().as_secs() < 120, "the stems never came");
            self.poll_stems(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Clip, Song};

    /// A saved Set with a clip playing `secs` seconds of sound in its first slot, picked, and a MIDI
    /// track after it.
    fn app_with(dir: &Path, secs: usize) -> App {
        let mut app = App::for_tests();
        app.song = Song::empty();
        app.path = Some(dir.join("Set.ablecraft"));
        let t = app.song.add_track(TrackKind::Audio, 0);
        app.song.add_track(TrackKind::Midi, 1);
        let data = AudioData::new(8_000.0, vec![(0..secs * 8_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()]);
        let mut c = Clip::midi("mix", [0, 0, 0], 4.0);
        c.audio = Some(AudioRef { path: "mix.wav".into(), data: Some(Arc::new(data)) });
        app.song.tracks[t].slots[0] = Some(c);
        app.song.fix();
        app.changed();
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(t));
        app.sel.set_clip(Some(ClipSel::Slot(t, 0)));
        app
    }

    fn files(dir: &Path) -> usize {
        std::fs::read_dir(dir.join("Samples").join("Separated")).map_or(0, |d| d.flatten().filter(|e| e.path().is_file()).count())
    }

    /// The Create menu's row `label`, clicked.
    fn menu(app: &mut App, label: &str) {
        let mut h = crate::testui::Harness::new(400.0, 1_000.0);
        let mut view = |ui: &mut egui::Ui| app.create_menu(ui);
        h.frame(vec![], &mut view);
        assert!(h.click_label(label, &mut view), "no {label}: {:?}", h.labels());
    }

    /// Separate Stems gives the window back at once and says how far it is; meanwhile the clip can be
    /// moved and another track picked, and the stems come in beside the clip where it is then, as one
    /// undo step (#1443).
    #[test]
    fn stems_come_while_the_set_is_worked_on() {
        let dir = crate::test_dir::TestDir::new("stems-1443");
        let mut app = app_with(&dir, 60);
        let t0 = std::time::Instant::now();
        menu(&mut app, "Separate Stems to New Audio Tracks");
        let handed_back = t0.elapsed();
        let run = app.stem_run.as_ref().expect("it is running");
        assert!(run.progress().starts_with("Separating mix: "), "{}", run.progress());
        assert_eq!(app.song.tracks.len(), 2, "nothing is put in yet");
        // the clip goes two scenes down, and the other track is picked
        let c = app.song.tracks[0].slots[0].take();
        app.song.tracks[0].slots[2] = c;
        app.changed();
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(1));
        app.sel.set_clip(None);
        let midi = app.song.tracks[1].uid;
        let steps = app.history_pos();
        app.wait_for_stems();
        let worked = t0.elapsed();
        assert!(handed_back < worked / 2, "handed back after {handed_back:?} of {worked:?}");
        app.finish_edit();
        assert_eq!(app.history_pos(), steps + 1, "one step");
        let names: Vec<&str> = app.song.tracks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names[1..5], ["mix Vocals", "mix Drums", "mix Bass", "mix Other"]);
        assert!(app.song.tracks[1..5].iter().all(|t| t.slots[2].as_ref().is_some_and(|c| c.active && c.audio.as_ref().unwrap().data.is_some())), "where the clip is now");
        assert!(!app.song.tracks[0].slots[2].as_ref().unwrap().active, "the original is off");
        assert_eq!(app.song.track(app.sel.track()).map(|t| t.uid), Some(midi), "the track picked meanwhile stays picked");
        assert_eq!(files(&dir), 4);
    }

    /// Collect All and Save while they are made gives the clip's sample another path: the stems come in
    /// all the same (#1498).
    #[test]
    fn stems_come_after_collect_all() {
        let dir = crate::test_dir::TestDir::new("stems-1498");
        let home = dir.join("set");
        std::fs::create_dir_all(&home).unwrap();
        let mut app = app_with(&home, 4);
        let outside = dir.join("mix.wav").to_string_lossy().to_string();
        let a = app.song.tracks[0].slots[0].as_mut().unwrap().audio.as_mut().unwrap();
        let x: Vec<f32> = a.data.as_ref().unwrap().ch()[0].iter().flat_map(|v| [*v, *v]).collect();
        crate::engine::write_render(&x, &outside, 8_000).unwrap();
        a.path = outside.clone();
        app.changed();
        app.finish_edit();
        menu(&mut app, "Separate Stems to New Audio Tracks");
        assert!(app.stem_run.is_some());
        assert_eq!(app.collect_all_and_save().map(|c| c.copied), Some(1), "{}", app.status);
        assert_ne!(app.song.tracks[0].slots[0].as_ref().unwrap().audio.as_ref().unwrap().path, outside);
        app.wait_for_stems();
        assert_eq!(app.song.tracks.iter().filter(|t| t.name.starts_with("mix ")).count(), 4, "{}", app.status);
        assert_eq!(files(&home), 4);
    }

    /// A track frozen while its clip's stems are made: nothing is put in, and it says why (#1499).
    #[test]
    fn stems_of_a_track_frozen_meanwhile_say_so() {
        let dir = crate::test_dir::TestDir::new("stems-1499");
        let mut app = app_with(&dir, 4);
        app.separate_stems();
        app.freeze_track(0, true);
        assert!(app.song.tracks[0].frozen.is_some(), "{}", app.status);
        app.wait_for_stems();
        assert!(app.status.contains("was frozen meanwhile"), "{}", app.status);
        assert_eq!((app.song.tracks.len(), files(&dir)), (2, 0));
    }

    /// Stopped from the menu, with another Set in its place, or with the clip gone, nothing is put in
    /// and no file stays; a second separation waits for the first (#1443).
    #[test]
    fn a_stopped_separation_leaves_nothing() {
        let dir = crate::test_dir::TestDir::new("stems-stop-1443");
        let ctx = egui::Context::default();
        type End = fn(&mut App);
        let ends: [(&str, End); 3] = [
            ("stopped", |a| menu(a, "Stop Separating Stems")),
            ("another Set", |a| {
                a.new_set();
            }),
            ("the clip is gone", |a| {
                a.song.tracks[0].slots[0] = None;
                a.changed();
                a.finish_edit();
                a.wait_for_stems();
                assert!(a.status.contains("no longer there"), "{}", a.status);
            }),
        ];
        for (what, end) in ends {
            let mut app = app_with(&dir, 4);
            app.separate_stems();
            app.separate_stems();
            assert!(app.status.contains("Stop Separating Stems"), "{}", app.status);
            end(&mut app);
            let tracks = app.song.tracks.len();
            app.poll_stems(&ctx);
            assert!(app.stem_run.is_none(), "{what}");
            // (the worker sees it, and takes back what it wrote)
            let t0 = std::time::Instant::now();
            while files(&dir) > 0 || t0.elapsed().as_millis() < 400 {
                assert!(t0.elapsed().as_secs() < 60, "{what}: {} files stay", files(&dir));
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(app.song.tracks.len(), tracks, "{what}");
            assert!(app.song.tracks.iter().all(|t| !t.name.starts_with("mix ")), "{what}");
        }
    }
}
