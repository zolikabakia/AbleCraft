//! The manual as a PDF: every chapter in `docs/` and the Device Reference, laid out on A4 pages
//! with a contents page (its entries are links), bookmarks for each chapter, page numbers and
//! the manual's pictures. Help > Read the AbleCraft Manual saves it (Save as PDF...), and
//! `ablecraft --docs DIR` writes it beside the reference.
//!
//! Written here, with no PDF library: the text is set in Inter (the interface's font, embedded
//! whole - OFL-1.1) and Courier for code, in the Windows-1252 character set; a character outside
//! it is spelt out (`−` as `-`, `⌘` as `Cmd`, a superscript as `^`).

use flate2::Compression;
use flate2::write::ZlibEncoder;
use std::io::Write as _;

/// The interface font, also embedded in the PDF.
pub static INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
pub static INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

const PAGE_W: f32 = 595.0;
const PAGE_H: f32 = 842.0;
const MARGIN: f32 = 56.0;
const TOP: f32 = PAGE_H - MARGIN;
const BOTTOM: f32 = MARGIN + 22.0;
const TEXT_W: f32 = PAGE_W - 2.0 * MARGIN;

/// The fonts: 0 Inter, 1 Inter SemiBold, 2 Courier.
const REGULAR: u8 = 0;
const BOLD: u8 = 1;
const CODE: u8 = 2;

/// Windows-1252's characters 0x80-0x9F (0: none).
const CP1252_HIGH: [u32; 32] = [
    0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0, 0x017D, 0, 0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161,
    0x203A, 0x0153, 0, 0x017E, 0x0178,
];

/// The character a Windows-1252 code stands for.
fn cp1252_char(code: u8) -> Option<char> {
    match code {
        0x20..=0x7E | 0xA0..=0xFF => Some(code as char),
        0x80..=0x9F => char::from_u32(CP1252_HIGH[(code - 0x80) as usize]).filter(|c| *c != '\0'),
        _ => None,
    }
}

/// Text in Windows-1252, a character outside it spelt out.
fn encode(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut sup = false;
    for ch in s.chars() {
        // (a superscript run - 10⁻⁷ - as ^-7)
        let plain_sup = match ch {
            '⁰' => Some('0'),
            '¹' => Some('1'),
            '²' => Some('2'),
            '³' => Some('3'),
            '⁴' => Some('4'),
            '⁵' => Some('5'),
            '⁶' => Some('6'),
            '⁷' => Some('7'),
            '⁸' => Some('8'),
            '⁹' => Some('9'),
            '⁻' => Some('-'),
            _ => None,
        };
        if let Some(p) = plain_sup {
            if !sup {
                out.push(b'^');
                sup = true;
            }
            out.push(p as u8);
            continue;
        }
        sup = false;
        let c = ch as u32;
        if (0x20..0x7F).contains(&c) || (0xA0..=0xFF).contains(&c) {
            out.push(c as u8);
        } else if let Some(k) = CP1252_HIGH.iter().position(|&h| h == c && h != 0) {
            out.push(0x80 + k as u8);
        } else {
            let spelt: &str = match ch {
                '−' | '‐' | '‑' => "-",
                '→' | '⟶' => "->",
                '←' => "<-",
                '↑' => "up",
                '↓' => "down",
                '▶' => ">",
                '≈' => "~",
                '≤' => "<=",
                '≥' => ">=",
                '⌘' => "Cmd",
                '⇧' => "Shift",
                '⌥' => "Option",
                '\t' => "    ",
                _ if ch.is_control() => "",
                _ => "?",
            };
            out.extend_from_slice(spelt.as_bytes());
        }
    }
    out
}

/// A font's advance widths, per 1000 units of its size, for codes 0-255.
struct Widths([f32; 256]);

impl Widths {
    fn truetype(data: &[u8]) -> Self {
        let mut w = [0.0f32; 256];
        if let Ok(face) = ttf_parser::Face::parse(data, 0) {
            let upem = face.units_per_em().max(1) as f32;
            let adv = |c: char| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).map(|a| a as f32 * 1000.0 / upem);
            let space = adv(' ').unwrap_or(250.0);
            for (code, slot) in w.iter_mut().enumerate() {
                *slot = cp1252_char(code as u8).and_then(adv).unwrap_or(space);
            }
        }
        Widths(w)
    }

    fn courier() -> Self {
        Widths([600.0; 256])
    }

    fn of(&self, text: &[u8], size: f32) -> f32 {
        text.iter().map(|&b| self.0[b as usize]).sum::<f32>() * size / 1000.0
    }
}

/// A piece of text in one font.
type Run = (String, u8);

/// A Markdown line's inline text as runs: `**bold**`, `` `code` ``, `[text](link)` as its
/// text, `*emphasis*` as plain text, `\` escapes.
fn inline(line: &str, base: u8) -> Vec<Run> {
    let mut runs: Vec<Run> = vec![];
    let mut cur = String::new();
    let (mut bold, mut code) = (false, false);
    let font = |bold: bool, code: bool| if code { CODE } else if bold || base == BOLD { BOLD } else { base };
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let flush = |cur: &mut String, f: u8, runs: &mut Vec<Run>| {
        if !cur.is_empty() {
            runs.push((std::mem::take(cur), f));
        }
    };
    while i < chars.len() {
        let c = chars[i];
        if code {
            if c == '`' {
                flush(&mut cur, font(bold, code), &mut runs);
                code = false;
            } else {
                cur.push(c);
            }
            i += 1;
            continue;
        }
        match c {
            '\\' if i + 1 < chars.len() => {
                cur.push(chars[i + 1]);
                i += 2;
            }
            '`' => {
                flush(&mut cur, font(bold, code), &mut runs);
                code = true;
                i += 1;
            }
            '*' if chars.get(i + 1) == Some(&'*') => {
                flush(&mut cur, font(bold, code), &mut runs);
                bold = !bold;
                i += 2;
            }
            // (emphasis: the asterisks left out, the words kept)
            '*' if chars.get(i + 1).is_some_and(|n| !n.is_whitespace()) || i > 0 && !chars[i - 1].is_whitespace() => {
                i += 1;
            }
            '[' => {
                // [text](link): the text
                let rest: String = chars[i + 1..].iter().collect();
                if let Some((text, after)) = rest.split_once("](")
                    && let Some(end) = after.find(')')
                    && !text.contains('[')
                {
                    cur.push_str(text);
                    i += 1 + text.chars().count() + 2 + after[..end].chars().count() + 1;
                } else {
                    cur.push(c);
                    i += 1;
                }
            }
            _ => {
                cur.push(c);
                i += 1;
            }
        }
    }
    flush(&mut cur, font(bold, code), &mut runs);
    runs
}

/// A picture placed in the PDF: its size and its pixels (RGB, compressed).
struct Picture {
    w: u32,
    h: u32,
    data: Vec<u8>,
}

/// A link on a page: its rectangle and the page and height it leads to.
struct Link {
    rect: [f32; 4],
    page: usize,
    y: f32,
}

#[derive(Default)]
struct Page {
    ops: Vec<u8>,
    pictures: Vec<usize>,
    links: Vec<Link>,
}

/// The layout: pages so far, where the next line goes, the chapters' places.
struct Layout {
    widths: [Widths; 3],
    pages: Vec<Page>,
    y: f32,
    pictures: Vec<Picture>,
    /// each picture's place in `pictures`, by its path (one shown twice is stored once)
    picture_at: Vec<(&'static str, usize)>,
    /// (title, page, height) of each chapter
    chapters: Vec<(String, usize, f32)>,
}

fn esc(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 2);
    out.push(b'(');
    for &b in text {
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out.push(b')');
    out
}

/// The words of `runs`, each with its font and whether a space comes before it (shared by
/// `flow` and `count_lines`, so a cell is measured as it is drawn).
fn words_of(runs: &[Run]) -> Vec<(Vec<u8>, u8, bool)> {
    let mut words = vec![];
    let mut space_next = false;
    for (text, font) in runs {
        for (k, part) in text.split(' ').enumerate() {
            if k > 0 {
                space_next = true;
            }
            if part.is_empty() {
                continue;
            }
            words.push((encode(part), *font, space_next));
            space_next = false;
        }
        if text.ends_with(' ') {
            space_next = true;
        }
    }
    words
}

impl Layout {
    fn new() -> Self {
        Layout { widths: [Widths::truetype(INTER_REGULAR), Widths::truetype(INTER_SEMIBOLD), Widths::courier()], pages: vec![], y: TOP, pictures: vec![], picture_at: vec![], chapters: vec![] }
    }

    fn page(&mut self) -> &mut Page {
        if self.pages.is_empty() {
            self.pages.push(Page::default());
        }
        self.pages.last_mut().expect("a page")
    }

    fn new_page(&mut self) {
        self.pages.push(Page::default());
        self.y = TOP;
    }

    /// Room for `h` more points on this page, else a new one.
    fn need(&mut self, h: f32) {
        if self.pages.is_empty() || self.y - h < BOTTOM {
            self.new_page();
        }
    }

    fn op(&mut self, s: &str) {
        self.page().ops.extend_from_slice(s.as_bytes());
    }

    fn text_at(&mut self, x: f32, y: f32, font: u8, size: f32, gray: f32, text: &[u8]) {
        let mut v = format!("{gray:.2} g BT /F{} {size:.1} Tf {x:.2} {y:.2} Td ", font + 1).into_bytes();
        v.extend(esc(text));
        v.extend_from_slice(b" Tj ET\n");
        self.page().ops.extend(v);
    }

    fn rule(&mut self, x1: f32, y: f32, x2: f32, gray: f32, w: f32) {
        self.op(&format!("{gray:.2} G {w:.2} w {x1:.2} {y:.2} m {x2:.2} {y:.2} l S\n"));
    }

    /// Runs set in lines `width` wide from `x0`: words wrapped, each line `lead` below the
    /// last. Returns how many lines.
    fn flow(&mut self, runs: &[Run], x0: f32, width: f32, size: f32, lead: f32, gray: f32) -> usize {
        let words = words_of(runs);
        if words.is_empty() {
            return 0;
        }
        let mut lines = 0;
        let mut line: Vec<(f32, Vec<u8>, u8)> = vec![];
        let mut x = x0;
        let flush = |me: &mut Layout, line: &mut Vec<(f32, Vec<u8>, u8)>| {
            me.need(lead);
            let base = me.y - size;
            for (wx, w, f) in line.drain(..) {
                me.text_at(wx, base, f, size, gray, &w);
            }
            me.y -= lead;
        };
        for (w, f, sp) in words {
            let ww = self.widths[f as usize].of(&w, size);
            let gap = if sp && !line.is_empty() { self.widths[f as usize].of(b" ", size) } else { 0.0 };
            if !line.is_empty() && x + gap + ww > x0 + width {
                flush(self, &mut line);
                lines += 1;
                x = x0;
                line.push((x, w, f));
                x += ww;
            } else {
                x += gap;
                line.push((x, w, f));
                x += ww;
            }
        }
        if !line.is_empty() {
            flush(self, &mut line);
            lines += 1;
        }
        lines
    }

    /// How many lines `flow` takes for `runs`: the same words, spaces and wrapping (a space
    /// between runs - `text **bold**` - was left out here, so a row could be measured a line
    /// short and overlap the next - #630).
    fn count_lines(&self, runs: &[Run], width: f32, size: f32) -> usize {
        let mut lines = 1;
        let mut x = 0.0;
        let mut first = true;
        for (w, f, sp) in words_of(runs) {
            let ww = self.widths[f as usize].of(&w, size);
            let gap = if sp && !first { self.widths[f as usize].of(b" ", size) } else { 0.0 };
            if !first && x + gap + ww > width {
                lines += 1;
                x = ww;
            } else {
                x += gap + ww;
            }
            first = false;
        }
        lines
    }

    fn heading(&mut self, text: &str, size: f32, space_before: f32) {
        // (kept with the lines after it)
        self.need(space_before + size * 1.3 + 30.0);
        if self.y < TOP - 1.0 {
            self.y -= space_before;
        }
        self.flow(&inline(text, BOLD), MARGIN, TEXT_W, size, size * 1.3, 0.1);
        self.y -= size * 0.35;
    }

    fn picture(&mut self, caption: &str, path: &'static str, bytes: &[u8]) {
        let k = match self.picture_at.iter().find(|(p, _)| *p == path) {
            Some(&(_, k)) => k,
            None => {
                let Ok(img) = image::load_from_memory_with_format(bytes, image::ImageFormat::Png) else { return };
                let img = img.to_rgb8();
                let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
                let _ = z.write_all(img.as_raw());
                self.pictures.push(Picture { w: img.width(), h: img.height(), data: z.finish().unwrap_or_default() });
                self.picture_at.push((path, self.pictures.len() - 1));
                self.pictures.len() - 1
            }
        };
        let (pw, ph) = (self.pictures[k].w, self.pictures[k].h);
        let scale = (TEXT_W / pw as f32).min(330.0 / ph as f32);
        let (w, h) = (pw as f32 * scale, ph as f32 * scale);
        self.need(h + 24.0);
        let x = MARGIN + (TEXT_W - w) / 2.0;
        let y = self.y - h;
        self.op(&format!("q {w:.2} 0 0 {h:.2} {x:.2} {y:.2} cm /Im{k} Do Q\n"));
        if !self.page().pictures.contains(&k) {
            self.page().pictures.push(k);
        }
        self.y = y - 4.0;
        if !caption.is_empty() {
            self.flow(&[(caption.to_string(), REGULAR)], MARGIN, TEXT_W, 8.5, 11.0, 0.4);
        }
        self.y -= 6.0;
    }

    fn table(&mut self, rows: &[Vec<String>]) {
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        if cols == 0 {
            return;
        }
        let size = 8.5;
        let pad = 4.0;
        // each column as wide as its longest cell would like, scaled to fit the page
        let mut want = vec![30.0f32; cols];
        for (k, r) in rows.iter().enumerate() {
            for (c, cell) in r.iter().enumerate() {
                // (in the font it is drawn in: the headings' wider one broke them in two - #1659)
                let w: f32 = inline(cell, if k == 0 { BOLD } else { REGULAR }).iter().map(|(t, f)| self.widths[*f as usize].of(&encode(t), size)).sum();
                want[c] = want[c].max(w.min(260.0) + 2.0 * pad);
            }
        }
        let total: f32 = want.iter().sum();
        let widths: Vec<f32> = want.iter().map(|w| w * (TEXT_W / total).min(1.0)).collect();
        let lead = size * 1.3;
        for (k, r) in rows.iter().enumerate() {
            let font = if k == 0 { BOLD } else { REGULAR };
            let runs: Vec<Vec<Run>> = (0..cols).map(|c| inline(r.get(c).map(String::as_str).unwrap_or(""), font)).collect();
            let lines = runs.iter().zip(&widths).map(|(rs, w)| self.count_lines(rs, w - 2.0 * pad, size)).max().unwrap_or(1);
            let h = lines as f32 * lead + 2.0 * pad;
            self.need(h);
            let top = self.y;
            let mut x = MARGIN;
            for (c, rs) in runs.iter().enumerate() {
                self.y = top - pad;
                self.flow(rs, x + pad, widths[c] - 2.0 * pad, size, lead, 0.13);
                x += widths[c];
            }
            self.y = top - h;
            self.rule(MARGIN, self.y, MARGIN + widths.iter().sum::<f32>(), if k == 0 { 0.45 } else { 0.8 }, if k == 0 { 0.8 } else { 0.4 });
        }
        self.y -= 8.0;
    }

    fn code(&mut self, lines: &[String]) {
        let size = 8.5;
        let lead = 11.0;
        let per_line = (TEXT_W - 12.0) / (size * 0.6);
        for l in lines {
            let text = encode(l);
            // (a line too long for the page goes on underneath)
            let chunks: Vec<&[u8]> = if text.is_empty() { vec![&text[..]] } else { text.chunks(per_line.max(10.0) as usize).collect() };
            for ch in chunks {
                self.need(lead);
                self.op(&format!("0.95 g {:.2} {:.2} {:.2} {lead:.2} re f\n", MARGIN, self.y - lead, TEXT_W));
                let base = self.y - size - 1.0;
                self.text_at(MARGIN + 6.0, base, CODE, size, 0.15, ch);
                self.y -= lead;
            }
        }
        self.y -= 6.0;
    }

    /// A block quote: its lines indented with a grey bar beside them, kept on one page when it
    /// fits on one; a longer one gets a bar on each page beside its lines there. (The bar was
    /// drawn from where the quote began to where it ended, whatever page each was on: one
    /// pushed to a new page got a bar down most of the page, or none - #840.)
    fn quote(&mut self, runs: &[Run]) {
        let (width, size, lead) = (TEXT_W - 14.0, 10.0, 13.5);
        let h = self.count_lines(runs, width, size) as f32 * lead;
        self.need(h.min(TOP - BOTTOM));
        let (p0, top) = (self.pages.len() - 1, self.y);
        self.flow(runs, MARGIN + 14.0, width, size, lead, 0.3);
        let (p1, bottom) = (self.pages.len() - 1, self.y);
        for k in p0..=p1 {
            let y0 = if k == p0 { top } else { TOP };
            let y1 = if k == p1 { bottom } else { BOTTOM };
            let bar = format!("0.75 G 2 w {:.2} {:.2} m {:.2} {:.2} l S\n", MARGIN + 4.0, y0 - 2.0, MARGIN + 4.0, y1 + 2.0);
            self.pages[k].ops.extend_from_slice(bar.as_bytes());
        }
        self.y -= 3.0;
    }

    /// One chapter's Markdown, from a new page.
    fn chapter(&mut self, title: &str, text: &str) {
        self.new_page();
        let page = self.pages.len() - 1;
        self.chapters.push((title.to_string(), page, TOP));
        let mut first_heading = true;
        let lines = crate::docs::join_wrapped(text);
        let mut i = 0;
        let mut in_comment = false;
        if !text.trim_start().starts_with("# ") {
            self.heading(title, 20.0, 0.0);
            first_heading = false;
        }
        while i < lines.len() {
            let line = lines[i].as_str();
            let t = line.trim();
            if in_comment {
                in_comment = !t.contains("-->");
                i += 1;
                continue;
            }
            if t.starts_with("<!--") {
                in_comment = !t.contains("-->");
                i += 1;
                continue;
            }
            if t.starts_with("```") {
                let mut code = vec![];
                i += 1;
                while i < lines.len() && !lines[i].trim().starts_with("```") {
                    code.push(lines[i].trim_end().to_string());
                    i += 1;
                }
                i += 1;
                self.code(&code);
                continue;
            }
            if t.starts_with('|') {
                let mut rows = vec![];
                while i < lines.len() && lines[i].trim().starts_with('|') {
                    let r = lines[i].trim().trim_matches('|');
                    let cells: Vec<String> = r.split('|').map(|c| c.trim().to_string()).collect();
                    // (the line under the header)
                    if !cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':' | ' '))) {
                        rows.push(cells);
                    }
                    i += 1;
                }
                self.table(&rows);
                continue;
            }
            i += 1;
            if t.is_empty() {
                self.y -= 4.0;
                continue;
            }
            if let Some((alt, path)) = crate::docs::picture(t) {
                if let Some(&(p, bytes)) = crate::docs::IMAGES.iter().find(|(p, _)| *p == path) {
                    self.picture(alt, p, bytes);
                }
                continue;
            }
            if let Some(h) = t.strip_prefix("# ") {
                self.heading(h, 20.0, if first_heading { 0.0 } else { 14.0 });
                first_heading = false;
            } else if let Some(h) = t.strip_prefix("## ") {
                self.heading(h, 14.0, 10.0);
            } else if let Some(h) = t.strip_prefix("### ").or_else(|| t.strip_prefix("#### ")) {
                self.heading(h, 11.5, 6.0);
            } else if t.chars().all(|c| c == '-' || c == '*' || c == '_') && t.len() >= 3 {
                self.need(10.0);
                self.rule(MARGIN, self.y - 4.0, PAGE_W - MARGIN, 0.75, 0.6);
                self.y -= 10.0;
            } else if let Some(q) = t.strip_prefix('>') {
                self.quote(&inline(q.trim(), REGULAR));
            } else if let Some((marker, item)) = list_item(line) {
                let indent = (line.len() - line.trim_start().len()) as f32 / 2.0 * 12.0;
                let x = MARGIN + 6.0 + indent;
                self.need(13.5);
                let y = self.y - 10.0;
                let m = encode(&marker);
                self.text_at(x, y, REGULAR, 10.0, 0.25, &m);
                // (room for "10." as well as a bullet)
                let gap = if marker.ends_with('.') { self.widths[0].of(b"00.", 10.0) + 5.0 } else { 14.0 };
                self.flow(&inline(item, REGULAR), x + gap, TEXT_W - 6.0 - gap - indent, 10.0, 13.5, 0.13);
                self.y -= 1.5;
            } else {
                self.flow(&inline(t, REGULAR), MARGIN, TEXT_W, 10.0, 13.5, 0.13);
                self.y -= 3.0;
            }
        }
    }
}

/// A list line's marker (a bullet, or its number) and its text.
fn list_item(line: &str) -> Option<(String, &str)> {
    let t = line.trim_start();
    if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) {
        return Some(("•".to_string(), rest));
    }
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && digits < 4 && t[digits..].starts_with(". ") {
        return Some((t[..digits + 1].to_string(), &t[digits + 2..]));
    }
    None
}

/// The PDF objects, numbered from 1, and the bytes of the file they make.
struct Objects(Vec<Vec<u8>>);

impl Objects {
    fn add(&mut self, body: Vec<u8>) -> usize {
        self.0.push(body);
        self.0.len()
    }
    fn reserve(&mut self) -> usize {
        self.add(vec![])
    }
    fn set(&mut self, id: usize, body: Vec<u8>) {
        self.0[id - 1] = body;
    }
    fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
        let mut v = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
        v.extend_from_slice(data);
        v.extend_from_slice(b"\nendstream");
        v
    }
    fn bytes(&self, root: usize, info: usize) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::with_capacity(self.0.len());
        for (k, body) in self.0.iter().enumerate() {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n", k + 1).into_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", self.0.len() + 1).into_bytes());
        for o in offsets {
            out.extend(format!("{o:010} 00000 n \n").into_bytes());
        }
        out.extend(format!("trailer\n<< /Size {} /Root {root} 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n", self.0.len() + 1).into_bytes());
        out
    }
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::best());
    let _ = z.write_all(data);
    z.finish().unwrap_or_default()
}

/// An embedded TrueType font (Windows-1252), as its font object's number.
fn truetype_font(objs: &mut Objects, name: &str, data: &[u8], widths: &Widths) -> usize {
    let file = objs.add(Objects::stream(&format!("/Filter /FlateDecode /Length1 {}", data.len()), &deflate(data)));
    let (mut bbox, mut ascent, mut descent, mut cap) = ([0i32, -250, 1000, 1000], 900, -250, 700);
    if let Ok(face) = ttf_parser::Face::parse(data, 0) {
        let s = 1000.0 / face.units_per_em().max(1) as f32;
        let b = face.global_bounding_box();
        bbox = [(b.x_min as f32 * s) as i32, (b.y_min as f32 * s) as i32, (b.x_max as f32 * s) as i32, (b.y_max as f32 * s) as i32];
        ascent = (face.ascender() as f32 * s) as i32;
        descent = (face.descender() as f32 * s) as i32;
        cap = face.capital_height().map_or(700, |c| (c as f32 * s) as i32);
    }
    let desc = objs.add(
        format!(
            "<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {ascent} /Descent {descent} /CapHeight {cap} /StemV 80 /FontFile2 {file} 0 R >>",
            bbox[0], bbox[1], bbox[2], bbox[3]
        )
        .into_bytes(),
    );
    let w: Vec<String> = (32..=255).map(|c| format!("{:.0}", widths.0[c])).collect();
    objs.add(format!("<< /Type /Font /Subtype /TrueType /BaseFont /{name} /FirstChar 32 /LastChar 255 /Widths [{}] /FontDescriptor {desc} 0 R /Encoding /WinAnsiEncoding >>", w.join(" ")).into_bytes())
}

/// The whole manual as a PDF file's bytes.
pub fn manual_pdf() -> Vec<u8> {
    let mut lay = Layout::new();
    for c in crate::docs::CHAPTERS {
        lay.chapter(c.title, c.text);
    }
    lay.chapter("Device Reference", &crate::docs::device_reference());
    // the front: a title page and the contents (its entries link to the chapters)
    let front = 2;
    let mut front_lay = Layout::new();
    front_lay.new_page();
    front_lay.y = PAGE_H * 0.62;
    front_lay.flow(&[("AbleCraft".into(), BOLD)], MARGIN, TEXT_W, 34.0, 42.0, 0.1);
    front_lay.flow(&[("The Manual".into(), REGULAR)], MARGIN, TEXT_W, 18.0, 26.0, 0.3);
    front_lay.flow(&[(format!("For AbleCraft {}", crate::VERSION), REGULAR)], MARGIN, TEXT_W, 10.0, 14.0, 0.45);
    front_lay.new_page();
    front_lay.heading("Contents", 20.0, 0.0);
    front_lay.y -= 6.0;
    let mut toc_links = vec![];
    for (title, page, y) in &lay.chapters {
        let line_top = front_lay.y;
        let base = line_top - 11.0;
        let t = encode(title);
        front_lay.text_at(MARGIN, base, REGULAR, 11.0, 0.13, &t);
        let num = encode(&format!("{}", page + front + 1));
        let nw = front_lay.widths[0].of(&num, 11.0);
        front_lay.text_at(PAGE_W - MARGIN - nw, base, REGULAR, 11.0, 0.35, &num);
        let tw = front_lay.widths[0].of(&t, 11.0);
        front_lay.op(&format!("[1 2] 0 d 0.75 G 0.5 w {:.2} {:.2} m {:.2} {:.2} l S [] 0 d\n", MARGIN + tw + 6.0, base + 2.0, PAGE_W - MARGIN - nw - 6.0, base + 2.0));
        toc_links.push(Link { rect: [MARGIN, base - 4.0, PAGE_W - MARGIN, line_top], page: page + front, y: *y });
        front_lay.y -= 17.0;
    }
    front_lay.pages[1].links = toc_links;
    // every page in order: the front, then the chapters (pictures numbered after the front's)
    let mut pages = front_lay.pages;
    pages.extend(lay.pages);
    let pictures = lay.pictures;
    let total = pages.len();
    let footer_w = Widths::truetype(INTER_REGULAR);
    for (k, p) in pages.iter_mut().enumerate().skip(1) {
        let num = encode(&format!("{}", k + 1));
        let nw = footer_w.of(&num, 8.0);
        let mut v = format!("0.5 g BT /F1 8 Tf {:.2} {:.2} Td ", MARGIN, MARGIN - 6.0).into_bytes();
        v.extend(esc(b"AbleCraft Manual"));
        v.extend_from_slice(format!(" Tj ET BT /F1 8 Tf {:.2} {:.2} Td ", PAGE_W - MARGIN - nw, MARGIN - 6.0).as_bytes());
        v.extend(esc(&num));
        v.extend_from_slice(b" Tj ET\n");
        p.ops.extend(v);
    }

    let mut objs = Objects(vec![]);
    let catalog = objs.reserve();
    let pages_id = objs.reserve();
    let outlines = objs.reserve();
    let f1 = truetype_font(&mut objs, "Inter-Regular", INTER_REGULAR, &lay.widths[0]);
    let f2 = truetype_font(&mut objs, "Inter-SemiBold", INTER_SEMIBOLD, &lay.widths[1]);
    let f3 = objs.add(b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_vec());
    let pic_ids: Vec<usize> = pictures.iter().map(|p| objs.add(Objects::stream(&format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode", p.w, p.h), &p.data))).collect();
    let page_ids: Vec<usize> = (0..total).map(|_| objs.reserve()).collect();
    for (k, p) in pages.iter().enumerate() {
        let content = objs.add(Objects::stream("/Filter /FlateDecode", &deflate(&p.ops)));
        let xobj: Vec<String> = p.pictures.iter().map(|&i| format!("/Im{i} {} 0 R", pic_ids[i])).collect();
        let annots: Vec<String> = p
            .links
            .iter()
            .map(|l| {
                format!(
                    "<< /Type /Annot /Subtype /Link /Rect [{:.2} {:.2} {:.2} {:.2}] /Border [0 0 0] /Dest [{} 0 R /XYZ 0 {:.2} 0] >>",
                    l.rect[0], l.rect[1], l.rect[2], l.rect[3], page_ids[l.page.min(total - 1)], l.y
                )
            })
            .collect();
        let body = format!(
            "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Contents {content} 0 R /Resources << /Font << /F1 {f1} 0 R /F2 {f2} 0 R /F3 {f3} 0 R >> /XObject << {} >> >>{} >>",
            xobj.join(" "),
            if annots.is_empty() { String::new() } else { format!(" /Annots [{}]", annots.join(" ")) }
        );
        objs.set(page_ids[k], body.into_bytes());
    }
    let kids: Vec<String> = page_ids.iter().map(|i| format!("{i} 0 R")).collect();
    objs.set(pages_id, format!("<< /Type /Pages /Kids [{}] /Count {total} >>", kids.join(" ")).into_bytes());
    // the bookmarks: one for each chapter
    let n = lay.chapters.len();
    let item_ids: Vec<usize> = (0..n).map(|_| objs.reserve()).collect();
    for (k, (title, page, y)) in lay.chapters.iter().enumerate() {
        let mut body = b"<< /Title ".to_vec();
        body.extend(esc(&encode(title)));
        body.extend(format!(" /Parent {outlines} 0 R /Dest [{} 0 R /XYZ 0 {y:.2} 0]", page_ids[page + front]).into_bytes());
        if k > 0 {
            body.extend(format!(" /Prev {} 0 R", item_ids[k - 1]).into_bytes());
        }
        if k + 1 < n {
            body.extend(format!(" /Next {} 0 R", item_ids[k + 1]).into_bytes());
        }
        body.extend_from_slice(b" >>");
        objs.set(item_ids[k], body);
    }
    if n > 0 {
        objs.set(outlines, format!("<< /Type /Outlines /First {} 0 R /Last {} 0 R /Count {n} >>", item_ids[0], item_ids[n - 1]).into_bytes());
    } else {
        objs.set(outlines, b"<< /Type /Outlines /Count 0 >>".to_vec());
    }
    objs.set(catalog, format!("<< /Type /Catalog /Pages {pages_id} 0 R /Outlines {outlines} 0 R /PageMode /UseOutlines >>").into_bytes());
    let mut info = b"<< /Title (AbleCraft Manual) /Creator (AbleCraft ".to_vec();
    info.extend_from_slice(crate::VERSION.as_bytes());
    info.extend_from_slice(b") >>");
    let info_id = objs.add(info);
    objs.bytes(catalog, info_id)
}

/// `ablecraft --docs DIR` and Save as PDF...: the manual written to `path`.
pub fn write_manual(path: &std::path::Path) -> Result<(), String> {
    crate::files::write_atomic(path, manual_pdf())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table's heading that fits on the page stays on one line: its column was measured in the
    /// narrower font of the other rows (#1659).
    #[test]
    fn a_tables_headings_stay_on_one_line() {
        for heads in [&["Times realtime", "ms per second of audio"][..], &["Speed-up vs before", "Share of a core", "WWWW MMMM"]] {
            let mut p = Layout::new();
            p.new_page();
            let rows = vec![heads.iter().map(|h| h.to_string()).collect::<Vec<_>>(), vec!["1".to_string(); heads.len()]];
            let top = p.y;
            p.table(&rows);
            // (two rows of one line each, and the space after the table)
            let line = 8.5 * 1.3 + 8.0;
            assert!((top - p.y - 2.0 * line - 8.0).abs() < 0.01, "{heads:?}: {} high", top - p.y);
        }
    }

    /// The PDF is whole: its cross-reference table points at every object, it has a page for
    /// the front and for each chapter, bookmarks, the fonts embedded and the pictures.
    #[test]
    fn the_manual_makes_a_whole_pdf() {
        let pdf = manual_pdf();
        assert!(pdf.starts_with(b"%PDF-1.7") && pdf.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&pdf);
        let tail = String::from_utf8_lossy(&pdf[pdf.len() - 40..]).to_string();
        let start: usize = tail.rsplit("startxref\n").next().and_then(|s| s.lines().next()).and_then(|s| s.trim().parse().ok()).expect("startxref");
        assert!(pdf[start..].starts_with(b"xref\n"), "startxref points at the table");
        let table = String::from_utf8_lossy(&pdf[start..]).to_string();
        let count: usize = table.lines().nth(1).and_then(|l| l.split(' ').nth(1)).and_then(|n| n.parse().ok()).expect("the count");
        for (k, l) in table.lines().skip(3).take(count - 1).enumerate() {
            let off: usize = l[..10].parse().expect("an offset");
            let head = format!("{} 0 obj", k + 1);
            assert!(pdf[off..].starts_with(head.as_bytes()), "object {} at {off}", k + 1);
        }
        let pages = text.matches("/Type /Page ").count();
        assert!(pages > crate::docs::CHAPTERS.len() + 2, "{pages} pages");
        assert!(text.contains(&format!("/Count {pages}")), "the page tree counts every page");
        assert_eq!(text.matches("/Subtype /TrueType").count(), 2, "both fonts embedded");
        assert_eq!(text.matches("/Subtype /Image").count(), crate::docs::IMAGES.len(), "every picture");
        assert_eq!(text.matches("/Parent 3 0 R /Dest").count(), crate::docs::CHAPTERS.len() + 1, "a bookmark for each chapter and the reference");
        assert!(text.contains("/Subtype /Link"), "the contents link to the chapters");
    }

    /// Nothing the manual says is printed as a question mark: every character of its chapters and
    /// of the Device Reference has a spelling (#1304).
    #[test]
    fn every_character_of_the_manual_is_spelt() {
        let reference = crate::docs::device_reference();
        let texts = crate::docs::CHAPTERS.iter().map(|c| (c.title, c.text)).chain([("Device Reference", reference.as_str())]);
        let lost: Vec<(&str, char)> = texts.flat_map(|(t, s)| s.chars().filter(|c| *c != '?' && encode(&c.to_string()).contains(&b'?')).map(move |c| (t, c))).collect();
        assert!(lost.is_empty(), "{lost:?}");
        assert_eq!(encode("The ▶ beside"), b"The > beside");
    }

    #[test]
    fn text_is_spelt_in_windows_1252() {
        assert_eq!(encode("a – b"), b"a \x96 b");
        assert_eq!(encode("10⁻⁷ s"), b"10^-7 s");
        assert_eq!(encode("−3 dB × 2"), b"-3 dB \xD7 2");
        assert_eq!(encode("⌘K"), b"CmdK");
        let r = inline("Press **Ctrl+K** or `x` in [the menu](a.md), *now*", REGULAR);
        let all: String = r.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(all, "Press Ctrl+K or x in the menu, now");
        assert!(r.iter().any(|(t, f)| t == "Ctrl+K" && *f == BOLD) && r.iter().any(|(t, f)| t == "x" && *f == CODE));
    }
}

/// A table cell is measured with the lines it is drawn with, spaces between bold, italic and
/// plain runs included (#630).
#[cfg(test)]
mod measure_tests {
    use super::*;

    /// A block quote coming near a page's end: wherever it lands, each bar runs beside the
    /// quote's own lines on its page - one pushed to a new page got a bar down most of the page,
    /// or none (#840).
    #[test]
    fn a_quote_near_a_page_break_has_its_bar_beside_its_lines() {
        let num = |w: &str| w.parse::<f32>().unwrap_or(f32::NAN);
        for filler in 30..70 {
            let mut md = String::new();
            for k in 0..filler {
                md.push_str(&format!("Paragraph {k} of the filler.\n\n"));
            }
            md.push_str("> A quote long enough to take three or four lines of the page, so that it can cross the page's end when it comes near it, and its bar has to follow its lines there and nowhere else at all.\n");
            let mut l = Layout::new();
            l.chapter("Quotes", &md);
            let mut seen = 0;
            for (k, pg) in l.pages.iter().enumerate() {
                let ops = String::from_utf8_lossy(&pg.ops).to_string();
                // the quote's lines: text set at its indent
                let lines: Vec<f32> = ops.lines().filter_map(|o| o.split(" Tf ").nth(1)).filter(|rest| rest.starts_with(&format!("{:.2} ", MARGIN + 14.0))).filter_map(|rest| rest.split(' ').nth(1).map(num)).collect();
                let bars: Vec<(f32, f32)> = ops.lines().filter(|o| o.starts_with("0.75 G 2 w ")).map(|o| {
                    let w: Vec<&str> = o.split(' ').collect();
                    (num(w[5]), num(w[8]))
                }).collect();
                assert_eq!(bars.is_empty(), lines.is_empty(), "filler {filler}, page {k}: a bar where the quote's lines are, and only there ({} lines, {bars:?})", lines.len());
                if let (Some(hi), Some(lo)) = (lines.iter().copied().reduce(f32::max), lines.iter().copied().reduce(f32::min)) {
                    for (a, b) in &bars {
                        assert!(*a <= hi + 16.0 && *b >= lo - 6.0, "filler {filler}, page {k}: the bar {a}..{b} runs past the lines {lo}..{hi}");
                    }
                    seen += 1;
                }
            }
            assert!(seen >= 1, "filler {filler}: the quote is set");
        }
    }

    #[test]
    fn a_cell_is_measured_as_it_is_drawn() {
        let runs = inline("Set the **Gain** knob and *then* the `Out` level, then **press** play *again*", REGULAR);
        let mut l = Layout::new();
        for w in (30..500).step_by(2) {
            let w = w as f32;
            let measured = l.count_lines(&runs, w, 10.0);
            let drawn = l.flow(&runs, 0.0, w, 10.0, 12.0, 0.1);
            assert_eq!(measured, drawn, "at width {w}");
        }
    }
}
