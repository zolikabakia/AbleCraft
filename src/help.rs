//! Help > Built-In Lessons and Help > Read the AbleCraft Manual: short lessons that walk
//! through AbleCraft page by page, and a manual with one section per part of the program. The
//! wording is AbleCraft's own.

use crate::app::App;

/// A lesson: its title and its pages.
pub struct Lesson {
    pub title: &'static str,
    pub pages: &'static [&'static str],
}

pub const LESSONS: &[Lesson] = &[
    Lesson {
        title: "A First Tour",
        pages: &[
            "Welcome to AbleCraft. The window has two main views: the Session View (a grid of clips you can start in any order) and the Arrangement View (a timeline). Tab switches between them.",
            "On the left is the browser: sounds, drums, instruments, effects and your own files. Drag something onto a track, or double-click it to put it on the selected track.",
            "At the bottom is the detail area. Shift+Tab switches between the Clip View (notes or audio of the selected clip) and the Device View (the selected track's instruments and effects).",
            "Space starts and stops playback. Help > Load Demo Set opens a small song to explore.",
        ],
    },
    Lesson {
        title: "Playing Clips",
        pages: &[
            "Each column of the Session View is a track and each cell a clip slot. Click a clip's play button to start it; it waits for the next bar (the launch quantization in the control bar) so everything stays in time.",
            "The buttons on the right start whole rows (scenes) at once. The square in an empty slot stops that track.",
            "Select a clip and look at the clip panel on the left of the Clip View: Start, End, Loop, Position and Length decide what part of the clip plays and how it repeats.",
            "A clip can follow on by itself: set a Follow Action in the Launch section, for example Next, and how many times it plays first.",
        ],
    },
    Lesson {
        title: "Writing Notes",
        pages: &[
            "Double-click an empty slot on a MIDI track to make an empty clip, then double-click in the note editor to add notes. Drag them to move them, drag their ends to make them longer.",
            "B (or the pencil in the control bar) switches Draw Mode on, where dragging paints notes on the grid.",
            "The velocity lane under the notes sets how hard each note plays. The Transform and Generate sections of the clip panel reshape notes or make new ones, and each clip remembers its own settings.",
            "Ctrl+U quantizes the selected notes to the grid. Ctrl+Z undoes anything; Edit > Undo History shows every step.",
        ],
    },
    Lesson {
        title: "Sounds and Effects",
        pages: &[
            "Pick a sound from Sounds or Drums in the browser and drop it on a MIDI track. Play it with the computer keyboard (M switches the keyboard on) or a MIDI keyboard.",
            "Audio Effects go after the instrument. Drag one into the Device View; drag devices to change their order; the round switch at a device's top left turns it off.",
            "Every knob can be mapped: Ctrl+M (MIDI Map) or Ctrl+K (Key Map), click a control, then move a knob on your controller or press a key.",
        ],
    },
    Lesson {
        title: "Recording",
        pages: &[
            "Arm a track with its arm button (the circle under the track). An armed MIDI track hears the keyboard; an armed audio track hears the sound card input.",
            "In the Session View, click the record circle in an empty slot to record a clip there. In the Arrangement View, press the Record button (F9) and recording runs along the timeline.",
            "The metronome menu sets a count-in. Punch In and Punch Out keep a recording inside the loop brace. If recordings land late, adjust Driver Error Compensation in Settings > Audio.",
        ],
    },
    Lesson {
        title: "Mixing and Exporting",
        pages: &[
            "Each track has volume, pan, sends to the return tracks (A and B), solo and an on/off switch (the Track Activator). Group tracks with Ctrl+G to mix them together.",
            "Draw automation in the Arrangement: press A to show the envelopes, then pick a control and click to add points.",
            "File > Export Audio/Video writes the song as WAV or FLAC, and can render each track as its own file.",
        ],
    },
];

/// The Device Reference, written once from the devices themselves.
fn reference_text(ctx: &egui::Context) -> std::sync::Arc<String> {
    ctx.data_mut(|d| d.get_temp_mut_or_insert_with(egui::Id::new("manual_reference"), || std::sync::Arc::new(crate::docs::device_reference())).clone())
}

impl App {
    /// The Built-In Lessons and Manual windows, when open.
    pub fn help_windows(&mut self, ctx: &egui::Context) {
        if self.show_lessons {
            let mut open = true;
            let (mut li, mut pi) = self.lesson_at;
            crate::craftdlg::tool_window(ctx, "lessons", "Built-In Lessons", &mut open, [520.0, 300.0], crate::craftdlg::Place::Middle, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(150.0);
                        for (k, l) in LESSONS.iter().enumerate() {
                            if ui.selectable_label(k == li, l.title).clicked() {
                                li = k;
                                pi = 0;
                            }
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        let l = &LESSONS[li.min(LESSONS.len() - 1)];
                        ui.heading(l.title);
                        ui.label(egui::RichText::new(format!("Page {} of {}", pi + 1, l.pages.len())).small().color(crate::theme::g(150)));
                        ui.add_space(6.0);
                        ui.label(crate::commands::in_text(l.pages[pi.min(l.pages.len() - 1)]));
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui.add_enabled(pi > 0, egui::Button::new("Back")).clicked() {
                                pi -= 1;
                            }
                            let last = pi + 1 >= l.pages.len();
                            if last && li + 1 < LESSONS.len() {
                                if ui.button("Next Lesson").clicked() {
                                    li += 1;
                                    pi = 0;
                                }
                            } else if ui.add_enabled(!last, egui::Button::new("Next")).clicked() {
                                pi += 1;
                            }
                        });
                    });
                });
            });
            self.lesson_at = (li, pi);
            self.show_lessons = open;
        }
        if self.show_manual {
            // the manual's chapters (the files in docs/), then the Device Reference written from
            // the devices themselves; a search box finds the chapters that mention every word
            let mut open = true;
            let chapters = crate::docs::CHAPTERS;
            let reference = chapters.len();
            let mut si = self.manual_at.min(reference);
            let qid = egui::Id::new("manual_search");
            let mut query: String = ctx.data(|d| d.get_temp(qid)).unwrap_or_default();
            let mut save_pdf = false;
            crate::craftdlg::tool_window(ctx, "manual", "AbleCraft Manual", &mut open, [860.0, 600.0], crate::craftdlg::Place::Middle, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(190.0);
                        // the whole manual as a PDF, to read or print away from AbleCraft
                        let pdf = ui.add_sized([185.0, 22.0], egui::Button::new("Save as PDF..."));
                        if pdf.clicked() {
                            save_pdf = true;
                        }
                        pdf.on_hover_text("Saves the whole manual - every chapter and the Device Reference - as a PDF, with a contents page and bookmarks, and opens it.");
                        ui.add_space(4.0);
                        ui.add(egui::TextEdit::singleline(&mut query).hint_text("Search the manual").desired_width(185.0));
                        ui.add_space(4.0);
                        // (searched when the words change: every chapter and the whole reference)
                        type Found = (String, Vec<(usize, String)>);
                        let found_id = egui::Id::new("manual_found");
                        let found: Option<std::sync::Arc<Found>> = ui.ctx().data(|d| d.get_temp(found_id));
                        let found = found.filter(|f| f.0 == query).unwrap_or_else(|| {
                            let f = std::sync::Arc::new((query.clone(), crate::docs::search(&query, &reference_text(ui.ctx()))));
                            ui.ctx().data_mut(|d| d.insert_temp(found_id, f.clone()));
                            f
                        });
                        let hits = &found.1;
                        if !query.trim().is_empty() {
                            if hits.is_empty() {
                                ui.label(egui::RichText::new("Nothing found").small().color(crate::theme::g(150)));
                            }
                            for (k, line) in hits {
                                if ui.selectable_label(*k == si, chapters.get(*k).map_or("Device Reference", |c| c.title)).on_hover_text(line).clicked() {
                                    si = *k;
                                }
                            }
                            ui.separator();
                        }
                        egui::ScrollArea::vertical().id_salt("manual_toc").max_height(520.0).show(ui, |ui| {
                            for (k, c) in chapters.iter().enumerate() {
                                if ui.selectable_label(k == si, c.title).clicked() {
                                    si = k;
                                }
                            }
                            if ui.selectable_label(si == reference, "Device Reference").clicked() {
                                si = reference;
                            }
                        });
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().id_salt(("manual_page", si)).max_height(560.0).show(ui, |ui| {
                        ui.vertical(|ui| {
                        ui.set_width(620.0);
                        if si == reference {
                            let r = reference_text(ui.ctx());
                            crate::docs::show_markdown(ui, &r);
                        } else {
                            let c = &chapters[si];
                            crate::docs::show_markdown(ui, c.text);
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new(format!("docs/{}", c.file)).small().color(crate::theme::g(130)));
                        }
                        });
                    });
                });
            });
            ctx.data_mut(|d| d.insert_temp(qid, query));
            self.manual_at = si;
            self.show_manual = open;
            if save_pdf {
                self.save_manual_pdf();
            }
        }
    }
}

impl App {
    /// Help > Read the AbleCraft Manual > Save as PDF...: the manual written where the person
    /// chooses, then opened in their PDF reader.
    pub fn save_manual_pdf(&mut self) {
        let dialog = craft_dialogs::FileDialog::save().filter("PDF", &["pdf"]).file_name("AbleCraft Manual.pdf");
        self.ask_file_any_set(dialog, |app, _, p| {
            let p = if p.extension().is_none() { p.with_extension("pdf") } else { p };
            match crate::manual_pdf::write_manual(&p) {
                Ok(()) => {
                    app.notify(&format!("Saved the manual as {}", p.display()));
                    let _ = craft_platform::open::open_external(&p.to_string_lossy());
                }
                Err(e) => app.notify(&format!("Couldn't save the manual: {e}")),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lesson_has_text() {
        assert!(LESSONS.iter().all(|l| !l.pages.is_empty() && l.pages.iter().all(|p| p.len() > 20)));
    }
}
