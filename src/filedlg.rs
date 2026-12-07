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

/// A device's id among `devs` and, inside racks, their chains' devices (at any depth).
fn device_mut(devs: &mut [Device], uid: u64) -> Option<&mut Device> {
    for d in devs.iter_mut() {
        if d.uid == uid {
            return Some(d);
        }
        for c in d.chains.iter_mut() {
            if let Some(x) = device_mut(&mut c.devices, uid) {
                return Some(x);
            }
        }
    }
    None
}

impl App {
    /// Asks for files with `dialog`; `then` runs with the paths once they are chosen.
    pub(crate) fn ask_files(&mut self, dialog: FileDialog, then: impl FnOnce(&mut App, &egui::Context, Vec<PathBuf>) + 'static) {
        // one request per frame: a dialog body laid out twice in a pass (craft frames measure,
        // then paint) must never queue the same dialog twice
        thread_local!(static LAST_ASK: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) });
        if LAST_ASK.with(|c| c.replace(Some(self.frame_count))) == Some(self.frame_count) {
            return;
        }
        self.dialogs.ask(dialog, Box::new(then));
    }

    /// Asks for one file or folder; `then` runs with it.
    pub(crate) fn ask_file(&mut self, dialog: FileDialog, then: impl FnOnce(&mut App, &egui::Context, PathBuf) + 'static) {
        self.ask_files(dialog, move |app, ctx, paths| {
            if let Some(p) = paths.into_iter().next() {
                then(app, ctx, p);
            }
        });
    }

    /// Changes the device with id `uid` (wherever it is in the Set) and marks the Set changed.
    pub(crate) fn edit_device(&mut self, uid: u64, f: impl FnOnce(&mut Device)) {
        // (the returns and the Main track too: a Convolution Reverb usually sits on a return)
        let mut f = Some(f);
        let mut found = false;
        for t in self.song.all_tracks_mut() {
            if let Some(d) = device_mut(&mut t.devices, uid) {
                if let Some(f) = f.take() {
                    f(d);
                }
                found = true;
                break;
            }
        }
        if found {
            self.changed();
            return;
        }
        self.status = "The device was removed before its file was chosen".into();
    }

    /// A device panel's Load button: asks for an audio file (of `exts`) and makes it the sample of
    /// the device with id `uid` once it is chosen and read.
    pub(crate) fn ask_device_sample(&mut self, uid: u64, exts: &[&str]) {
        let dialog = FileDialog::open().filter("Audio files", exts);
        self.ask_file(dialog, move |app, _, f| match crate::model::load_audio(&f.to_string_lossy()) {
            Ok(data) => app.edit_device(uid, |dev| dev.sample = Some(crate::model::AudioRef { path: f.to_string_lossy().into(), data: Some(data) })),
            Err(e) => app.status = e,
        });
    }

    /// Each frame: the answers that came in run, then a queued dialog shows (with the window as
    /// its parent).
    pub(crate) fn file_dialogs_frame(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        for (then, answer) in self.dialogs.take_answers() {
            match answer {
                Answer::Paths(paths) => then(self, ctx, paths),
                Answer::Saved { path, .. } => then(self, ctx, vec![path]),
                Answer::Unavailable(why) => self.notify(&format!("No file dialog could be shown: {why}")),
                Answer::Cancelled | Answer::Message(_) => {}
            }
        }
        self.dialogs.show_pending(Some(frame));
    }

    /// Whether a file dialog is open or waiting to show.
    pub(crate) fn file_dialog_busy(&self) -> bool {
        self.dialogs.is_open() || self.dialogs.queued() > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let found = device_mut(&mut song.tracks[0].devices, uid);
        assert!(found.is_some_and(|d| d.kind == "multi_sampler"));
        assert!(device_mut(&mut song.tracks[0].devices, u64::MAX).is_none());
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
