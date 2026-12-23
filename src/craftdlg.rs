//! AbleCraft's small dialogs on craft-libs' interface (the ArtCraft guidelines' dialog frame:
//! title row, the fields in one label column, Cancel and the action button in the footer), drawn
//! in AbleCraft's own colours through the runtime's theme (`craftui::craft_theme`). Borrowed from
//! AudioCraft's `craft_form` and `craft_name_field` (the person's own MIT project).
//!
//! The window around a craft dialog is a bare carrier with no chrome of its own (`carrier`): the
//! craft frame draws everything inside.

use craft_ui::buttons::Button;
use craft_ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft_ui::form::{Field, FieldGroup};
use craft_ui::text::TextField;
use craft_ui_panels::dialog::DialogFrame;

/// A bare window for a craft dialog, centred a little above the middle of the screen.
pub fn carrier(id: &str) -> egui::Window<'static> {
    egui::Window::new("")
        .id(egui::Id::new(("ablecraft_dialog", id.to_owned())))
        .title_bar(false)
        .frame(egui::Frame::NONE)
        .collapsible(false)
        .resizable(false)
        // (above a question's dimmed backdrop)
        .order(egui::Order::Foreground)
        // by its top edge, a fixed way down the window: a dialog whose content changes height
        // grows downwards instead of jumping up and down around its middle
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, dialog_top()))
}

/// The main window's height (points), kept each frame for `carrier`, which has no context.
static ROOM_H: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Remember the main window's height this frame (called at the start of each frame).
pub fn set_room(h: f32) {
    ROOM_H.store(h.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// How far down the window a dialog's top edge sits: a sixth of the way, at least 40 points.
fn dialog_top() -> f32 {
    let h = f32::from_bits(ROOM_H.load(std::sync::atomic::Ordering::Relaxed));
    (h / 6.0).max(40.0)
}

/// A craft question titled `title`: a heading, lines of text (`muted` ones quieter), and a footer
/// with `buttons` in order, the one at `primary` drawn as the main action. Sets `choice` to the
/// chosen button's number (1 for the first) when one is clicked.
pub fn question(ui: &mut egui::Ui, title: &str, heading: &str, lines: &[(&str, bool)], buttons: &[&str], primary: usize, choice: &mut usize) {
    question_detail(ui, title, heading, None, lines, buttons, primary, choice);
}

/// `question` with a `detail` under the heading, whole however long: in a box that scrolls
/// once it is taller than 240 points (what an Allow is for must be readable to its end).
#[allow(clippy::too_many_arguments)]
pub fn question_detail(ui: &mut egui::Ui, title: &str, heading: &str, detail: Option<&str>, lines: &[(&str, bool)], buttons: &[&str], primary: usize, choice: &mut usize) {
    DialogFrame::new(title.to_owned())
        .footer(|ui, _| {
            for (k, label) in buttons.iter().enumerate() {
                let mut b = Button::new((*label).to_owned());
                if k == primary {
                    b = b.variant(craft_theme::variant::Variant::PRIMARY);
                }
                if b.show(ui).clicked() {
                    *choice = k + 1;
                }
            }
        })
        .show(ui, |ui, _| {
            ui.set_max_width(440.0);
            craft_ui::display::Text::new(heading.to_owned()).show(ui);
            if let Some(d) = detail {
                egui::ScrollArea::vertical().id_salt(("question_detail", title)).max_height(240.0).show(ui, |ui| {
                    craft_ui::display::Text::new(d.to_owned()).show(ui);
                });
            }
            for (text, muted) in lines {
                let t = craft_ui::display::Text::new((*text).to_owned());
                if *muted {
                    t.shade(craft_ui::display::Shade::Muted).show(ui);
                } else {
                    t.show(ui);
                }
            }
        });
}

/// A craft form dialog titled `title`: `body`'s fields in one shared label column, and a footer
/// with Cancel (sets `close`) and the primary `action` button (sets `ok`).
pub fn form(ui: &mut egui::Ui, title: &str, action: &str, ok: &mut bool, close: &mut bool, mut body: impl FnMut(&mut egui::Ui)) {
    // (craft containers run their body more than once a pass: measure, then paint)
    DialogFrame::new(title.to_owned())
        .footer(|ui, _| {
            if Button::new("Cancel").show(ui).clicked() {
                *close = true;
            }
            if Button::new(action.to_owned()).variant(craft_theme::variant::Variant::PRIMARY).show(ui).clicked() {
                *ok = true;
            }
        })
        .show(ui, |ui, _| {
            FieldGroup::new(title.to_owned()).show(ui, |ui, _| body(ui));
        });
}

/// A labelled text field that takes the focus when the dialog opens (from nothing, or from
/// AbleCraft's focus sink). Returns (Enter pressed in it, Escape pressed in it).
pub fn name_field(ui: &mut egui::Ui, label: &str, value: &mut String, sink: egui::Id) -> (bool, bool) {
    let mut out = (false, false);
    Field::new(label.to_owned()).show(ui, |ui, _| {
        let r = TextField::new(label.to_owned(), Bind::bound(value)).show(ui);
        if ui.memory(|m| m.focused().is_none() || m.focused() == Some(sink)) {
            r.response.request_focus();
        }
        out = (r.submitted, r.escaped);
    });
    out
}

/// A craft information dialog titled `title`: a heading, then lines of text (`muted` ones in the
/// quiet text colour), and a footer with Close (sets `close`).
pub fn info(ui: &mut egui::Ui, title: &str, heading: &str, lines: &[(&str, bool)], close: &mut bool) {
    DialogFrame::new(title.to_owned())
        .footer(|ui, _| {
            if Button::new("Close").variant(craft_theme::variant::Variant::PRIMARY).show(ui).clicked() {
                *close = true;
            }
        })
        .show(ui, |ui, _| {
            ui.set_max_width(460.0);
            craft_ui::display::Text::new(heading.to_owned()).show(ui);
            for (text, muted) in lines {
                let t = craft_ui::display::Text::new((*text).to_owned());
                if *muted {
                    t.shade(craft_ui::display::Shade::Muted).show(ui);
                } else {
                    t.show(ui);
                }
            }
        });
}

/// A craft panel dialog titled `title` around `body` (laid out by the caller), with Close in the
/// footer (sets `close`): for windows with pages of their own, such as Settings.
pub fn panel(ui: &mut egui::Ui, title: &str, close: &mut bool, mut body: impl FnMut(&mut egui::Ui)) {
    DialogFrame::new(title.to_owned())
        .footer(|ui, _| {
            if Button::new("Close").variant(craft_theme::variant::Variant::PRIMARY).show(ui).clicked() {
                *close = true;
            }
        })
        .show(ui, |ui, _| body(ui));
}

/// Where a tool window first opens: in the middle of the screen, or with a corner (`Align2`)
/// at a point.
pub enum Place {
    Middle,
    At(egui::Align2, egui::Pos2),
}

/// A movable craft panel for AbleCraft's tool windows (Groove Pool, Undo History, the Manual,
/// File Manager, ...): the same frame as Settings and the dialogs (title row, Close in the
/// footer, AbleCraft's colours), `size` points of room for `body` (the frame scrolls what is
/// taller), dragged by its empty parts. Close sets `open` to false. Returns where the window is.
pub fn tool_window(ctx: &egui::Context, id: impl std::hash::Hash + std::fmt::Debug, title: &str, open: &mut bool, size: [f32; 2], place: Place, mut body: impl FnMut(&mut egui::Ui)) -> Option<egui::Rect> {
    if !*open {
        return None;
    }
    let wid = egui::Id::new(("ablecraft_tool", id));
    let w = egui::Window::new("").id(wid).title_bar(false).frame(egui::Frame::NONE).collapsible(false).resizable(false);
    let room = ctx.content_rect();
    let (corner, at) = match place {
        // (by its top-left corner from the room it asks for: a window's size isn't known on the
        // frame it first shows, so centring it by its pivot lands it off to one side)
        Place::Middle => (egui::Align2::LEFT_TOP, room.center() - egui::vec2(size[0] / 2.0 + 16.0, (size[1] / 2.0 + 60.0).min(room.height() / 2.0 - 40.0))),
        Place::At(corner, p) => (corner, p),
    };
    // placed again when the room changes (the interface zoom applied after a window opened at
    // start, the main window resized); otherwise it stays where it was dragged
    let key = wid.with("room");
    let changed = ctx.data(|d| d.get_temp::<egui::Rect>(key)).is_some_and(|r| r != room);
    ctx.data_mut(|d| d.insert_temp(key, room));
    let w = if changed { w.pivot(corner).current_pos(at) } else { w.pivot(corner).default_pos(at) };
    let mut close = false;
    let shown = w.show(ctx, |ui| {
        panel(ui, title, &mut close, |ui| {
            // one size whatever the content, so the window doesn't grow or shrink as it changes
            ui.set_width(size[0]);
            ui.set_min_height(size[1]);
            ui.set_max_height(size[1]);
            // picked rows in the popups' accent tint (src/menus.rs)
            crate::menus::picked_rows(ui.visuals_mut());
            body(ui);
        });
    });
    if close {
        *open = false;
    }
    shown.map(|s| s.response.rect)
}

/// A craft check box with `text` beside it; true when it was clicked (the value changed). The
/// text is the check box's own label: screen readers name it by it, and a click on the text
/// toggles it (a separate text beside an unnamed box did neither - #927).
pub fn toggle(ui: &mut egui::Ui, value: &mut bool, text: &str) -> bool {
    let before = *value;
    let _ = craft_ui::choice::Checkbox::new(Bind::bound(&mut *value)).label(text.to_owned()).show(ui);
    *value != before
}

/// A craft drop-down picker named `label` among `entries`; true when the choice changed.
pub fn pick<T: Clone + PartialEq + Send + Sync + 'static>(ui: &mut egui::Ui, label: &str, value: &mut T, entries: &[craft_ui::contract::Entry<T>]) -> bool {
    let before = value.clone();
    craft_ui::pickers::Select::new(label.to_owned(), Bind::bound(&mut *value), entries).show(ui);
    *value != before
}

/// `toggle` with `hint` shown when the pointer rests on it.
pub fn toggle_hint(ui: &mut egui::Ui, value: &mut bool, text: &str, hint: &str) -> bool {
    let before = *value;
    ui.horizontal(|ui| {
        let _ = craft_ui::choice::Checkbox::new(Bind::bound(&mut *value)).label(text.to_owned()).show(ui);
    })
    .response
    .on_hover_text(hint);
    *value != before
}

// ---- form rows (each a label in the form's shared column and a craft control)

/// A segmented choice among `entries` (AudioCraft's `craft_choice`).
pub fn choice<T: Clone + PartialEq + Send + Sync + 'static>(ui: &mut egui::Ui, label: &str, value: &mut T, entries: &[craft_ui::contract::Entry<T>]) {
    Field::new(label.to_owned()).show(ui, |ui, _| {
        craft_ui::choice::Segmented::new(label.to_owned(), Bind::bound(&mut *value), entries).show(ui);
    });
}

/// A drop-down picker among `entries`.
pub fn select<T: Clone + PartialEq + Send + Sync + 'static>(ui: &mut egui::Ui, label: &str, value: &mut T, entries: &[craft_ui::contract::Entry<T>]) {
    Field::new(label.to_owned()).show(ui, |ui, _| {
        craft_ui::pickers::Select::new(label.to_owned(), Bind::bound(&mut *value), entries).show(ui);
    });
}

/// A number field kept within `range`; `unit` is shown after it.
pub fn number(ui: &mut egui::Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f64>, unit: &str) {
    Field::new(label.to_owned()).show(ui, |ui, _| {
        ui.horizontal(|ui| {
            let mut n = Some(*value as f64);
            craft_ui::text::NumberField::new(label.to_owned(), Bind::bound(&mut n)).range(range.clone()).show(ui);
            if let Some(v) = n.filter(|v| v.is_finite()) {
                *value = v.clamp(*range.start(), *range.end()) as f32;
            }
            if !unit.is_empty() {
                note(ui, unit);
            }
        });
    });
}

/// A checkbox in a labelled row, with `text` beside it (the craft check box draws only its box;
/// its name is the row's label).
pub fn check(ui: &mut egui::Ui, label: &str, text: &str, value: &mut bool) {
    Field::new(label.to_owned()).show(ui, |ui, _| {
        ui.horizontal(|ui| {
            let _ = craft_ui::choice::Checkbox::new(Bind::bound(&mut *value)).show(ui);
            craft_ui::display::Text::new(text.to_owned()).show(ui);
        });
    });
}

/// A quiet line of explanation, in a labelled row (`label` may be empty).
pub fn note_row(ui: &mut egui::Ui, label: &str, text: &str) {
    Field::new(label.to_owned()).show(ui, |ui, _| note(ui, text));
}

/// A quiet line of text.
pub fn note(ui: &mut egui::Ui, text: &str) {
    craft_ui::display::Text::new(text.to_owned()).shade(craft_ui::display::Shade::Muted).show(ui);
}

// ---- inline controls over a number (for pages laid out by the caller): each takes the value
// shown now and returns the new one when it was changed

/// A craft number field named `label` within `range`, with `unit` after it.
pub fn num(ui: &mut egui::Ui, label: &str, value: f64, range: std::ops::RangeInclusive<f64>, unit: &str) -> Option<f64> {
    let mut n = Some(value);
    ui.horizontal(|ui| {
        craft_ui::text::NumberField::new(label.to_owned(), Bind::bound(&mut n)).range(range.clone()).id_salt(("ablecraft_num", label.to_owned())).show(ui);
        if !unit.is_empty() {
            note(ui, unit);
        }
    });
    n.filter(|v| v.is_finite() && *v != value).map(|v| v.clamp(*range.start(), *range.end()))
}

/// A craft slider with its number field, named `label`, within `range`, with `unit` after it.
/// `id` keeps each slider's value its own (two locals at one address would look like one value).
pub fn slider(ui: &mut egui::Ui, id: &str, label: &str, value: f64, range: std::ops::RangeInclusive<f64>, unit: &str) -> Option<f64> {
    let mut v = value;
    ui.horizontal(|ui| {
        craft_ui::form::SliderField::new(label.to_owned(), Bind::bound(&mut v), range.clone())
            .layout(craft_ui::form::SliderFieldLayout::Inline)
            .id_salt(("ablecraft_slider", id.to_owned()))
            .show(ui);
        if !unit.is_empty() {
            note(ui, unit);
        }
    });
    (v.is_finite() && v != value).then(|| v.clamp(*range.start(), *range.end()))
}

/// A plain craft button; true when it was clicked.
pub fn button(ui: &mut egui::Ui, text: &str) -> bool {
    Button::new(text.to_owned()).show(ui).clicked()
}

/// `button` with `hint` shown when the pointer rests on it.
pub fn button_hint(ui: &mut egui::Ui, text: &str, hint: &str) -> bool {
    let out = Button::new(text.to_owned()).show(ui);
    let clicked = out.clicked();
    out.response.on_hover_text(hint);
    clicked
}

/// A craft segmented choice named `label` among `entries` (inline); true when it changed.
pub fn segments<T: Clone + PartialEq + Send + Sync + 'static>(ui: &mut egui::Ui, label: &str, value: &mut T, entries: &[craft_ui::contract::Entry<T>]) -> bool {
    let before = value.clone();
    craft_ui::choice::Segmented::new(label.to_owned(), Bind::bound(&mut *value), entries).show(ui);
    *value != before
}
