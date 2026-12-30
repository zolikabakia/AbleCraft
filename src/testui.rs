//! For tests: draws a view with no window, feeds it mouse and key events as a person would, and
//! finds its buttons by their label (from the accessibility tree egui builds).

use egui::{Event, PointerButton, Rect, pos2, vec2};

pub struct Harness {
    pub ctx: egui::Context,
    pub area: Rect,
    k: usize,
    nodes: Vec<(String, Rect)>,
    /// Every text painted on the last frame (painter text has no label in the tree).
    pub painted: Vec<String>,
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
        Harness { ctx, area: Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h)), k: 0, nodes: Vec::new(), painted: Vec::new(), shapes: 0, picked: Vec::new(), mods: egui::Modifiers::default() }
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
        self.painted.clear();
        self.picked.clear();
        fn texts(s: &egui::Shape, into: &mut Vec<String>) {
            match s {
                egui::Shape::Text(t) => into.push(t.galley.text().to_string()),
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, into)),
                _ => {}
            }
        }
        self.shapes = out.shapes.len();
        for c in &out.shapes {
            texts(&c.shape, &mut self.painted);
        }
        if let Some(u) = out.platform_output.accesskit_update {
            for (_, n) in u.nodes {
                if let Some(l) = n.label().filter(|_| n.is_selected() == Some(true) || n.toggled() == Some(egui::accesskit::Toggled::True)) {
                    self.picked.push(l.trim().to_string());
                }
                if let (Some(l), Some(b)) = (n.label().or(n.value()), n.bounds()) {
                    self.nodes.push((l.to_string(), Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32))));
                }
            }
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

    /// Clicks the widget labelled `label`; false when none was drawn.
    pub fn click_label(&mut self, label: &str, view: &mut impl FnMut(&mut egui::Ui)) -> bool {
        let Some(r) = self.find(label) else { return false };
        self.click(r.center(), false, view);
        true
    }
}
