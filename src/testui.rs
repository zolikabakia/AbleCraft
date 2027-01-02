//! For tests: draws a view with no window, feeds it mouse and key events as a person would, and
//! finds its buttons by their label (from the accessibility tree egui builds).

use crate::app::{App, ClipSel, DetailMode};
use crate::model::{Device, TrackRef};
use egui::{Event, PointerButton, Rect, pos2, vec2};

/// The primary button pressed or let go at `pos`.
pub fn button(pos: egui::Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }
}

/// A file as egui hands it over when it is dropped on the window.
#[derive(Debug)]
pub struct Dropped(pub std::path::PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

/// The lower panel drawn (twice: what a first frame measures, the next one uses), `size` big.
fn shown(app: &mut App, detail: DetailMode, size: (f32, f32)) -> Harness {
    app.finish_edit();
    app.detail = detail;
    app.show_detail = true;
    let mut h = Harness::new(size.0, size.1);
    for _ in 0..2 {
        h.frame(vec![], &mut |ui: &mut egui::Ui| app.detail_view(ui));
    }
    h
}

/// `devices` alone on track `t`, shown in a Devices panel `height` high.
pub fn shown_devices(app: &mut App, t: usize, devices: Vec<Device>, height: f32) -> Harness {
    app.song.tracks[t].devices = devices;
    app.sel.set_track(TrackRef::Track(t));
    shown(app, DetailMode::Devices, (1600.0, height))
}

/// The Arrangement clip `i` of track `t`, shown in the clip panel.
pub fn shown_clip(app: &mut App, t: usize, i: usize) -> Harness {
    app.sel.set_clip(Some(ClipSel::Arr(t, i)));
    shown(app, DetailMode::Clip, (1500.0, 1400.0))
}

pub struct Harness {
    pub ctx: egui::Context,
    pub area: Rect,
    /// The list rows drawn on the last frame, each with its place in its list and how many that has.
    pub in_sets: Vec<(String, usize, usize)>,
    k: usize,
    nodes: Vec<(String, Rect)>,
    /// Every text painted on the last frame (painter text has no label in the tree).
    pub painted: Vec<String>,
    /// The same texts, each with where it was painted.
    pub placed: Vec<(String, Rect)>,
    /// The part of the screen each of them could be painted in, in the same order.
    pub cut: Vec<Rect>,
    /// The same texts, a piece for each colour they are drawn in.
    pub inks: Vec<(String, egui::Color32)>,
    /// Every filled rectangle painted on the last frame, and every line.
    pub rects: Vec<(Rect, egui::Color32)>,
    pub lines: Vec<([egui::Pos2; 2], egui::Color32)>,
    /// Every line of more points painted on the last frame.
    pub paths: Vec<Vec<egui::Pos2>>,
    /// How many shapes the last frame drew.
    pub shapes: usize,
    /// The labels of the widgets shown as picked (selected or toggled on) on the last frame.
    pub picked: Vec<String>,
    /// The keys held (Ctrl, Shift...) on the frames to come.
    pub mods: egui::Modifiers,
}

impl Harness {
    pub fn new(w: f32, h: f32) -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        // (the craft-ui runtime, as the app has it: AbleCraft's knobs and faders are craft-ui
        // components - src/craftdrag.rs - which take no press without it)
        crate::craftui::install(&ctx);
        Harness { ctx, area: Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h)), k: 0, nodes: Vec::new(), painted: Vec::new(), placed: Vec::new(), cut: Vec::new(), inks: Vec::new(), rects: Vec::new(), lines: Vec::new(), paths: Vec::new(), shapes: 0, picked: Vec::new(), in_sets: Vec::new(), mods: egui::Modifiers::default() }
    }

    /// One frame with these events; remembers every labelled widget it drew.
    pub fn frame(&mut self, events: Vec<Event>, view: &mut impl FnMut(&mut egui::Ui)) {
        self.k += 1;
        let input = egui::RawInput { events, time: Some(self.k as f64 * 0.05), screen_rect: Some(self.area), focused: true, ..Default::default() };
        let mut input = input;
        input.events.insert(0, Event::ModifiersChanged(self.mods));
        crate::craftui::root_input(&self.ctx);
        let mut out = self.ctx.run_ui(input, |ui| view(ui));
        out.textures_delta.clear();
        self.nodes.clear();
        self.placed.clear();
        self.cut.clear();
        self.inks.clear();
        self.rects.clear();
        self.lines.clear();
        self.paths.clear();
        self.picked.clear();
        self.in_sets.clear();
        self.shapes = out.shapes.len();
        for c in &out.shapes {
            self.take_shape(&c.shape);
            self.cut.resize(self.placed.len(), c.clip_rect);
        }
        self.painted = self.placed.iter().map(|p| p.0.clone()).collect();
        if let Some(u) = out.platform_output.accesskit_update {
            // (how many a list has is said by what holds the rows)
            let holds: std::collections::HashMap<_, _> = u.nodes.iter().flat_map(|(id, n)| n.children().iter().map(move |c| (*c, *id))).collect();
            let sizes: std::collections::HashMap<_, _> = u.nodes.iter().filter_map(|(id, n)| Some((*id, n.size_of_set()?))).collect();
            for (id, n) in u.nodes {
                if let Some(l) = n.label().filter(|_| n.is_selected() == Some(true) || n.toggled() == Some(egui::accesskit::Toggled::True)) {
                    self.picked.push(l.trim().to_string());
                }
                if let (Some(l), Some(at)) = (n.label(), n.position_in_set())
                    && let Some(of) = std::iter::successors(Some(&id), |i| holds.get(i)).find_map(|i| sizes.get(i)) {
                        self.in_sets.push((l.to_string(), at, *of));
                    }
                if let (Some(l), Some(b)) = (n.label().or(n.value()), n.bounds()) {
                    self.nodes.push((l.to_string(), Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32))));
                }
            }
        }
    }

    fn take_shape(&mut self, s: &egui::Shape) {
        match s {
            egui::Shape::Text(t) => {
                self.placed.push((t.galley.text().to_string(), t.visual_bounding_rect()));
                for s in &t.galley.job.sections {
                    let own = if s.format.color == egui::Color32::PLACEHOLDER { t.fallback_color } else { s.format.color };
                    self.inks.push((t.galley.job.text[s.byte_range.start.0..s.byte_range.end.0].to_string(), t.override_text_color.unwrap_or(own)));
                }
            }
            egui::Shape::Rect(r) => self.rects.push((r.rect, r.fill)),
            egui::Shape::LineSegment { points, stroke } => self.lines.push((*points, stroke.color)),
            egui::Shape::Path(p) if !p.closed => self.paths.push(p.points.clone()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| self.take_shape(s)),
            _ => {}
        }
    }

    /// The primary button pressed at `from`, moved to `to` over a few frames, and let go there.
    pub fn drag(&mut self, from: egui::Pos2, to: egui::Pos2, view: &mut impl FnMut(&mut egui::Ui)) {
        self.frame(vec![Event::PointerMoved(from)], view);
        self.frame(vec![button(from, true)], view);
        for k in 1..=8 {
            self.frame(vec![Event::PointerMoved(from + (to - from) * (k as f32 / 8.0))], view);
        }
        self.frame(vec![button(to, false)], view);
        self.frame(vec![], view);
    }

    /// The primary button pressed at `from`, moved to `to` in one frame, and let go there.
    pub fn flick(&mut self, from: egui::Pos2, to: egui::Pos2, view: &mut impl FnMut(&mut egui::Ui)) {
        for events in [vec![Event::PointerMoved(from)], vec![button(from, true)], vec![Event::PointerMoved(to)], vec![], vec![button(to, false)], vec![]] {
            self.frame(events, view);
        }
    }

    /// Where the widget labelled `label` was drawn on the last frame (a menu entry's label ends
    /// with its shortcut, after a space).
    pub fn find(&self, label: &str) -> Option<Rect> {
        // (the menu bar's entries are indented with spaces; an exact label wins over a prefix)
        let exact = self.nodes.iter().find(|(l, _)| l.trim() == label);
        exact.or_else(|| self.nodes.iter().find(|(l, _)| l.trim().strip_prefix(label).is_some_and(|rest| rest.starts_with(' ')))).map(|(_, r)| *r)
    }

    /// Where every widget labelled `label` was drawn on the last frame, in order.
    pub fn find_all(&self, label: &str) -> Vec<Rect> {
        let mut v: Vec<Rect> = self.nodes.iter().filter(|(l, _)| l.trim() == label).map(|(_, r)| *r).collect();
        v.sort_by(|a, b| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())));
        v
    }

    /// Whether `text` was painted on the last frame.
    pub fn shows(&self, text: &str) -> bool {
        self.painted.iter().any(|t| t == text)
    }

    /// Every label drawn on the last frame (for a failing test's message).
    pub fn labels(&self) -> Vec<&str> {
        self.nodes.iter().map(|(l, _)| l.as_str()).collect()
    }

    /// Where the widget with this id was on the last frame.
    pub fn rect_of(&self, id: egui::Id) -> Option<Rect> {
        self.ctx.widget_rect_last_pass(id).map(|w| w.rect)
    }

    /// A click (or a right-click) at `at`, over three frames, then one more for what it opens.
    pub fn click(&mut self, at: egui::Pos2, secondary: bool, view: &mut impl FnMut(&mut egui::Ui)) {
        let button = if secondary { PointerButton::Secondary } else { PointerButton::Primary };
        let ev = |pressed| Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
        self.frame(vec![Event::PointerMoved(at)], view);
        self.frame(vec![ev(true)], view);
        self.frame(vec![ev(false)], view);
        self.frame(vec![], view);
    }

    /// The view drawn twice (what the first frame measures, the next one uses), then a click - or a
    /// right-click - on the widget with this id.
    pub fn click_id(&mut self, id: egui::Id, secondary: bool, view: &mut impl FnMut(&mut egui::Ui)) {
        self.frame(vec![], view);
        self.frame(vec![], view);
        let r = self.rect_of(id).unwrap_or_else(|| panic!("no widget {id:?} on screen"));
        self.click(r.center(), secondary, view);
    }

    /// Clicks the widget labelled `label`; false when none was drawn.
    pub fn click_label(&mut self, label: &str, view: &mut impl FnMut(&mut egui::Ui)) -> bool {
        let Some(r) = self.find(label) else { return false };
        self.click(r.center(), false, view);
        true
    }
}
