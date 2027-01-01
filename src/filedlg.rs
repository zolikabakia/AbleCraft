//! File dialogs on craft-libs' `craft-dialogs`: a request is queued with what to do with the
//! answer, shown at the end of the frame with AbleCraft's window as its parent, and answered on a
//! later frame. The window never waits inside a dialog (on macOS a blocking dialog inside the
//! window's event handler can crash the app when a file is dragged over it meanwhile), and one
//! dialog shows at a time, the next one when it closes.
//!
//! What to do with the answer is a small closure over the app (`ask_files`), so each place that
//! asks reads as before. A device panel's request finds its device again by id when the answer
//! comes (`edit_device`), since the panel's own copy of it is gone by then.

use crate::app::App;
use crate::model::Device;
use craft_dialogs::{Answer, Dialogs, FileDialog};
use std::path::PathBuf;

/// What to do with the chosen paths (never called for Cancel).
pub type Then = Box<dyn FnOnce(&mut App, &egui::Context, Vec<PathBuf>)>;

/// The app's queue of file dialogs.
pub fn queue(ctx: &egui::Context) -> Dialogs<Then> {
    let ctx = ctx.clone();
    Dialogs::new(craft_dialogs::Wake::new(move || ctx.request_repaint()))
}

/// What to do with a list of paths where one was asked for: `then` with the first.
fn first_of(then: impl FnOnce(&mut App, &egui::Context, PathBuf) + 'static) -> impl FnOnce(&mut App, &egui::Context, Vec<PathBuf>) + 'static {
    move |app, ctx, paths| {
        if let Some(p) = paths.into_iter().next() {
            then(app, ctx, p);
        }
    }
}

impl App {
    /// Asks for files with `dialog`; `then` runs with the paths once they are chosen - unless another
    /// Set was opened meanwhile, whose tracks and devices can have the ids of this one's (#1359).
    #[track_caller]
    pub(crate) fn ask_files(&mut self, dialog: FileDialog, then: impl FnOnce(&mut App, &egui::Context, Vec<PathBuf>) + 'static) {
        self.ask_files_for(0, false, dialog, then);
    }

    /// Asks for one file or folder that isn't for the Set (a preference, a Set to open, a file made
    /// of what is already in hand): `then` runs with it whatever Set is open by then.
    #[track_caller]
    pub(crate) fn ask_file_any_set(&mut self, dialog: FileDialog, then: impl FnOnce(&mut App, &egui::Context, PathBuf) + 'static) {
        self.ask_files_for(0, true, dialog, first_of(then));
    }

    /// ask_files for the thing `who` (a device's id; 0 for none). One request per place in the
    /// code and `who` per frame: a dialog body laid out twice in a pass (craft frames measure,
    /// then paint) never queues the same dialog twice, while a different dialog asked for in
    /// the same frame (a key and a click, two devices' Load buttons) is still queued (#509).
    #[track_caller]
    fn ask_files_for(&mut self, who: u64, any_set: bool, dialog: FileDialog, then: impl FnOnce(&mut App, &egui::Context, Vec<PathBuf>) + 'static) {
        type Asked = (u64, Vec<(&'static std::panic::Location<'static>, u64)>);
        thread_local!(static ASKED: std::cell::RefCell<Asked> = const { std::cell::RefCell::new((u64::MAX, Vec::new())) });
        let key = (std::panic::Location::caller(), who);
        let again = ASKED.with(|a| {
            let mut a = a.borrow_mut();
            if a.0 != self.frame_count {
                *a = (self.frame_count, Vec::new());
            }
            let again = a.1.contains(&key);
            if !again {
                a.1.push(key);
            }
            again
        });
        if again {
            return;
        }
        let asked_in = self.set_gen;
        self.dialogs.ask(dialog, Box::new(move |app, ctx, paths| {
            if any_set || app.set_gen == asked_in {
                then(app, ctx, paths);
            } else {
                app.notify("Another Set was opened while the file dialog was: nothing was done with the choice");
            }
        }));
    }

    /// Asks for one file or folder; `then` runs with it.
    #[track_caller]
    pub(crate) fn ask_file(&mut self, dialog: FileDialog, then: impl FnOnce(&mut App, &egui::Context, PathBuf) + 'static) {
        self.ask_file_for(0, dialog, then);
    }

    /// ask_file for the thing `who` (see ask_files_for).
    #[track_caller]
    fn ask_file_for(&mut self, who: u64, dialog: FileDialog, then: impl FnOnce(&mut App, &egui::Context, PathBuf) + 'static) {
        self.ask_files_for(who, false, dialog, first_of(then));
    }

    /// Changes the device with id `uid` (wherever it is in the Set) and marks the Set changed.
    pub(crate) fn edit_device(&mut self, uid: u64, f: impl FnOnce(&mut Device)) {
        // (the returns and the Main track too: a Convolution Reverb usually sits on a return)
        if let Some(d) = self.song.find_device_mut(uid) {
            f(d);
            self.changed();
            return;
        }
        self.status = "The device was removed before its file was chosen".into();
    }

    /// Load Kit: `kit` in place of all the Drum Kit with id `uid` had on its pads - the samples, their
    /// levels and tuning, their effects. The automation and modulation of the effects that went goes
    /// too, as with a device swapped out. (The new samples played with the old kit's settings - #1593.)
    pub(crate) fn put_kit(&mut self, uid: u64, kit: crate::library::Kit) {
        let Some(mut d) = self.song.find_device_mut(uid).map(|d| d.clone()) else {
            return self.edit_device(uid, |_| {});
        };
        if let Some(t) = crate::library::kit_missing_text(&kit.name, &kit.missing) {
            self.notify(&t);
        }
        let mut gone = crate::model::device_uids_deep(&d);
        gone.retain(|u| *u != uid);
        kit.put_in(&mut self.song, &mut d);
        for t in self.song.all_tracks_mut() {
            crate::model::forget_devices(t, &gone);
        }
        self.edit_device(uid, |dev| *dev = d);
    }

    /// A device panel's Load button: asks for an audio file (of `exts`) and makes it the sample of
    /// the device with id `uid` once it is chosen and read.
    #[track_caller]
    pub(crate) fn ask_device_sample(&mut self, uid: u64, exts: &[&str]) {
        let dialog = FileDialog::open().filter("Audio files", exts);
        self.ask_file_for(uid, dialog, move |app, _, f| match crate::model::load_audio(&f.to_string_lossy()) {
            Ok(data) => app.edit_device(uid, |dev| dev.sample = Some(crate::model::AudioRef { path: f.to_string_lossy().into(), data: Some(data) })),
            Err(e) => app.status = e,
        });
    }

    /// Each frame: the answers that came in run, then a queued dialog shows (with the window as
    /// its parent).
    pub(crate) fn file_dialogs_frame(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        self.file_dialog_answers(ctx);
        self.dialogs.show_pending(Some(frame));
    }

    /// Runs what was to be done with each answer that came in.
    pub(crate) fn file_dialog_answers(&mut self, ctx: &egui::Context) {
        for (then, answer) in self.dialogs.take_answers() {
            match answer {
                Answer::Paths(paths) => then(self, ctx, paths),
                Answer::Saved { path, .. } => then(self, ctx, vec![path]),
                Answer::Unavailable(why) => self.notify(&format!("No file dialog could be shown: {why}")),
                Answer::Cancelled | Answer::Message(_) => {}
            }
        }
    }

    /// Whether a file dialog is open or waiting to show.
    pub(crate) fn file_dialog_busy(&self) -> bool {
        self.dialogs.is_open() || self.dialogs.queued() > 0
    }
}

#[cfg(test)]
mod tests {
    /// A device inside a rack's chain is found by id, and changed in place.
    #[test]
    fn devices_are_found_at_any_depth() {
        let mut song = crate::model::Song::default_set_with(1);
        let Some(mut rack) = song.device("rack") else { return };
        let Some(inner) = song.device("multi_sampler") else { return };
        let uid = inner.uid;
        rack.chains.push(Default::default());
        rack.chains[0].devices.push(inner);
        song.tracks[0].devices.push(rack);
        let found = crate::model::find_device_deep_mut(&mut song.tracks[0].devices, uid);
        assert!(found.is_some_and(|d| d.kind == "multi_sampler"));
        assert!(crate::model::find_device_deep_mut(&mut song.tracks[0].devices, u64::MAX).is_none());
    }
}

#[cfg(test)]
mod no_blocking_dialogs {
    /// Every file dialog goes through the queue (`ask_file` / `ask_files`): no source file calls
    /// a blocking dialog itself.
    #[test]
    fn no_file_waits_inside_a_dialog() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![src];
        let mut found = vec![];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&p).unwrap_or_default();
                    let needle = ["rfd", "::FileDialog::new()"].concat();
                    if text.contains(&needle) {
                        found.push(p.display().to_string());
                    }
                }
            }
        }
        assert!(found.is_empty(), "blocking file dialogs in: {found:?}");
    }
}

/// Two different dialogs asked for in one frame are both queued; one asked twice in a frame
/// (a body laid out twice) only once (#509).
#[cfg(test)]
mod same_frame_tests {
    use super::*;

    #[test]
    fn different_dialogs_in_one_frame_are_both_asked() {
        let mut app = App::for_tests();
        let n0 = app.dialogs.queued();
        for _ in 0..2 {
            app.ask_device_sample(11, &["wav"]);
        }
        app.ask_device_sample(12, &["wav"]);
        app.ask_file(FileDialog::open(), |_, _, _| {});
        assert_eq!(app.dialogs.queued() - n0, 3, "one per device and one for the other place");
        app.frame_count += 1;
        app.ask_device_sample(11, &["wav"]);
        assert_eq!(app.dialogs.queued() - n0, 4, "the next frame asks again");
    }
}
