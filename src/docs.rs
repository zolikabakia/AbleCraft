//! The AbleCraft manual: the chapters in `docs/` (Markdown, readable in any editor or on a
//! code host), built into the program for Help > Read the AbleCraft Manual, plus a Device
//! Reference written from the devices themselves (every control, its range and default), so it
//! is always complete. `ablecraft --docs DIR` writes that reference as DIR/devices.md.

use soundcraft_dsp::{Category, PluginInfo, Unit};

pub struct Chapter {
    pub title: &'static str,
    pub file: &'static str,
    pub text: &'static str,
}

macro_rules! chapter {
    ($title:expr, $file:expr) => {
        Chapter { title: $title, file: $file, text: include_str!(concat!("../docs/", $file)) }
    };
}

pub const CHAPTERS: &[Chapter] = &[
    chapter!("Welcome", "README.md"),
    chapter!("Getting Started", "01-getting-started.md"),
    chapter!("The Window", "02-interface.md"),
    chapter!("Session View", "03-session-view.md"),
    chapter!("Arrangement View", "04-arrangement-view.md"),
    chapter!("Clips and Notes", "05-clips-and-notes.md"),
    chapter!("Devices and Racks", "06-devices-and-racks.md"),
    chapter!("Mixing and Routing", "07-mixing-and-routing.md"),
    chapter!("Recording", "08-recording.md"),
    chapter!("Audio Tools", "09-audio-tools.md"),
    chapter!("Files, Import and Export", "10-files.md"),
    chapter!("MIDI, Sync and Plug-ins", "11-midi-sync-plugins.md"),
    chapter!("Settings and Performance", "12-settings-performance.md"),
    chapter!("Keyboard Shortcuts", "13-shortcuts.md"),
    chapter!("The Feature Showcase", "14-showcase.md"),
    chapter!("Instruments and Sound Design", "15-instruments.md"),
    chapter!("Measured Performance", "performance.md"),
    chapter!("Device Costs", "device-profile.md"),
];

/// The manual's pictures (docs/images), built in so the in-app manual shows them too.
pub const IMAGES: &[(&str, &[u8])] = &[
    ("images/session-view.png", include_bytes!("../docs/images/session-view.png")),
    ("images/arrangement-view.png", include_bytes!("../docs/images/arrangement-view.png")),
    ("images/browser.png", include_bytes!("../docs/images/browser.png")),
    ("images/device-chain.png", include_bytes!("../docs/images/device-chain.png")),
];

/// A Markdown picture line, `![caption](path)`, as (caption, path).
pub fn picture(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim().strip_prefix("![")?;
    let (alt, rest) = rest.split_once("](")?;
    let path = rest.strip_suffix(')')?;
    Some((alt, path))
}

/// One of the manual's pictures as a texture (decoded the first time it is shown, then kept).
fn picture_texture(ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
    let id = egui::Id::new(("manual_picture", path));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let bytes = IMAGES.iter().find(|(p, _)| *p == path)?.1;
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    let tex = ctx.load_texture(format!("manual {path}"), color, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    Some(tex)
}

fn unit_name(u: Unit) -> &'static str {
    match u {
        Unit::Db => " dB",
        Unit::Hz => " Hz",
        Unit::Ms => " ms",
        Unit::Percent => " %",
        Unit::Semitones => " st",
        Unit::Cents => " ct",
        Unit::Seconds => " s",
        Unit::Ratio => ":1",
        _ => "",
    }
}

fn num(v: f32) -> String {
    if (v - v.round()).abs() < 1e-4 { format!("{}", v.round() as i64) } else if v.abs() >= 100.0 { format!("{v:.0}") } else { format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').to_string() }
}

fn family(c: Category) -> &'static str {
    match c {
        Category::Eq => "EQ and Filters",
        Category::Dynamics => "Dynamics",
        Category::PitchShift => "Pitch",
        Category::Reverb => "Reverb",
        Category::Delay => "Delay",
        Category::Modulation => "Modulation",
        Category::Harmonic => "Distortion and Character",
        Category::Dither => "Utilities",
        Category::Instrument => "Instruments",
        Category::Other => "Utilities and Others",
    }
}

fn device_md(i: &PluginInfo, out: &mut String) {
    out.push_str(&format!("### {}\n\n", i.name));
    out.push_str(&format!("Kind: `{}`\n\n", i.id));
    if let Some(a) = crate::device_about::about(i.id) {
        out.push_str(&format!("{a}\n\n"));
    }
    if i.params.is_empty() {
        out.push_str("No controls.\n\n");
        return;
    }
    out.push_str("| Control | Range | Default |\n|---|---|---|\n");
    for p in i.params {
        let (range, def) = match p.unit {
            Unit::Choice => (p.choices.join(", "), p.choices.get(p.default as usize).copied().unwrap_or("").to_string()),
            Unit::Toggle => ("Off / On".to_string(), if p.default >= 0.5 { "On".into() } else { "Off".into() }),
            u => (format!("{} to {}{}", num(p.min), num(p.max), unit_name(u)), format!("{}{}", num(p.default), unit_name(u))),
        };
        out.push_str(&format!("| {} | {} | {} |\n", p.name, range, def));
    }
    out.push('\n');
}

/// The Device Reference: every device AbleCraft has, grouped, with each control's range and
/// default.
pub fn device_reference() -> String {
    let all = crate::fx::all_devices();
    let mut out = String::from("# Device Reference\n\nEvery device in AbleCraft with its controls: their range and their default. Written from the devices themselves, so it always matches the program. Hosted VST3 and CLAP plug-ins bring their own controls and are not listed.\n\n");
    let instruments: Vec<&PluginInfo> = all.iter().copied().filter(|i| i.is_instrument).collect();
    let midi: Vec<&PluginInfo> = all.iter().copied().filter(|i| crate::fx::is_midi_fx(i.id)).collect();
    let mods: Vec<&PluginInfo> = all.iter().copied().filter(|i| crate::fx::is_modulator(i.id)).collect();
    let audio: Vec<&PluginInfo> = all.iter().copied().filter(|i| !i.is_instrument && !crate::fx::is_midi_fx(i.id) && !crate::fx::is_modulator(i.id)).collect();
    out.push_str(&format!("{} instruments, {} audio effects, {} MIDI effects, {} modulators.\n\n", instruments.len(), audio.len(), midi.len(), mods.len()));
    let section = |title: &str, list: &[&PluginInfo], out: &mut String| {
        out.push_str(&format!("## {title}\n\n"));
        let mut l = list.to_vec();
        l.sort_by_key(|i| i.name.to_lowercase());
        for i in l {
            device_md(i, out);
        }
    };
    section("Instruments", &instruments, &mut out);
    section("MIDI Effects", &midi, &mut out);
    section("Modulators", &mods, &mut out);
    // audio effects by family
    let mut fams: Vec<&str> = audio.iter().map(|i| family(i.category)).collect();
    fams.sort_unstable();
    fams.dedup();
    out.push_str("## Audio Effects\n\n");
    for f in fams {
        let list: Vec<&PluginInfo> = audio.iter().copied().filter(|i| family(i.category) == f).collect();
        out.push_str(&format!("## Audio Effects: {f}\n\n"));
        let mut l = list;
        l.sort_by_key(|i| i.name.to_lowercase());
        for i in l {
            device_md(i, &mut out);
        }
    }
    out
}

/// `ablecraft --docs DIR`: writes the Device Reference into DIR.
pub fn write_reference(dir: &std::path::Path) -> Result<std::path::PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let p = dir.join("devices.md");
    crate::files::write_atomic(&p, device_reference())?;
    Ok(p)
}

/// The chapters whose text contains every word of `query` (any letter case), as (index,
/// the first matching line); the Device Reference `reference` too, after the last of them (#1633).
pub fn search(query: &str, reference: &str) -> Vec<(usize, String)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return vec![];
    }
    CHAPTERS
        .iter()
        .map(|c| c.text)
        .chain([reference])
        .enumerate()
        .filter_map(|(k, text)| {
            let low = text.to_lowercase();
            if !words.iter().all(|w| low.contains(w.as_str())) {
                return None;
            }
            let line = text.lines().find(|l| words.iter().any(|w| l.to_lowercase().contains(w.as_str()))).unwrap_or("").trim().trim_start_matches('#').trim().to_string();
            Some((k, line))
        })
        .collect()
}

/// Draws a chapter's Markdown: headings, paragraphs, bullet and numbered lists, tables and
/// code, with `**bold**` and `` `code` `` inside lines.
pub fn show_markdown(ui: &mut egui::Ui, text: &str) {
    let accent = crate::theme::hot();
    let mut in_code = false;
    for line in join_wrapped(text) {
        let line = line.as_str();
        let t = line.trim_end();
        if t.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            ui.label(egui::RichText::new(t).monospace());
            continue;
        }
        if t.is_empty() {
            ui.add_space(4.0);
            continue;
        }
        // a picture: as wide as the page allows (at most its own size), its caption under it
        if let Some((alt, path)) = picture(t) {
            if let Some(tex) = picture_texture(ui.ctx(), path) {
                let [w, h] = tex.size();
                let scale = (ui.available_width() / w as f32).min(1.0);
                ui.add_space(4.0);
                ui.image((tex.id(), egui::vec2(w as f32 * scale, h as f32 * scale)));
                ui.label(egui::RichText::new(alt).italics().weak());
                ui.add_space(4.0);
            } else {
                ui.label(egui::RichText::new(format!("(picture: {alt})")).weak());
            }
            continue;
        }
        if let Some(h) = t.strip_prefix("### ") {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(h).strong().size(14.0).color(accent));
        } else if let Some(h) = t.strip_prefix("## ") {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(h).strong().size(16.0));
        } else if let Some(h) = t.strip_prefix("# ") {
            ui.label(egui::RichText::new(h).strong().size(20.0));
        } else if t.starts_with('|') {
            // a table row (the line of dashes under the head is skipped)
            if t.chars().all(|c| matches!(c, '|' | '-' | ' ' | ':')) {
                continue;
            }
            let cells: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
            ui.horizontal_wrapped(|ui| {
                for (k, c) in cells.iter().enumerate() {
                    let rt = inline(c);
                    ui.add(egui::Label::new(if k == 0 { rt.strong() } else { rt }));
                    if k + 1 < cells.len() {
                        ui.label(egui::RichText::new("|").weak());
                    }
                }
            });
        } else if let Some(b) = t.trim_start().strip_prefix("- ") {
            let indent = (t.len() - t.trim_start().len()) as f32 * 6.0;
            ui.horizontal_wrapped(|ui| {
                ui.add_space(8.0 + indent);
                ui.label("\u{2022}");
                ui.label(inline(b));
            });
        } else if t.chars().next().is_some_and(|c| c.is_ascii_digit()) && t.contains(". ") && t.split_once(". ").is_some_and(|(a, _)| a.chars().all(|c| c.is_ascii_digit())) {
            let (n, rest) = t.split_once(". ").unwrap_or(("", t));
            ui.horizontal_wrapped(|ui| {
                ui.add_space(8.0);
                ui.label(format!("{n}."));
                ui.label(inline(rest));
            });
        } else {
            ui.label(inline(t));
        }
    }
}

/// The text's lines with soft-wrapped ones joined: a line that doesn't start a heading, list
/// item, table row or code block continues the paragraph or list item above it.
pub fn join_wrapped(text: &str) -> Vec<String> {
    let numbered = |t: &str| t.split_once(". ").is_some_and(|(a, _)| !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()));
    let mut out: Vec<String> = vec![];
    let mut in_code = false;
    for line in text.lines() {
        let t = line.trim_end();
        if t.starts_with("```") {
            in_code = !in_code;
            out.push(t.to_string());
            continue;
        }
        if in_code {
            out.push(t.to_string());
            continue;
        }
        let tt = t.trim_start();
        let starts = t.is_empty() || tt.starts_with('#') || tt.starts_with('|') || tt.starts_with("- ") || tt.starts_with("![") || numbered(tt);
        if !starts
            && let Some(last) = out.last_mut() {
                let l = last.trim_start();
                if !last.is_empty() && !l.starts_with('#') && !l.starts_with('|') && !l.starts_with("```") && !l.starts_with("![") {
                    last.push(' ');
                    last.push_str(tt);
                    continue;
                }
            }
        out.push(t.to_string());
    }
    out
}

/// A line's `**bold**` and `` `code` `` turned plain for display (egui labels take one style
/// per label; code is shown in monospace when the whole line is code).
fn inline(s: &str) -> egui::RichText {
    let plain = s.replace("**", "").replace('`', "");
    if s.starts_with('`') && s.ends_with('`') && s.matches('`').count() == 2 {
        return egui::RichText::new(plain).monospace();
    }
    egui::RichText::new(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Device Reference in the repository (docs/devices.md, which its README leads to) is the one the
    /// program writes: it had fallen behind (#1651). Written again with `ablecraft --docs docs`.
    #[test]
    fn the_written_reference_matches_the_devices() {
        // (a packed copy may leave it out)
        let Some(written) = crate::test_dir::repo_text("docs/devices.md") else { return };
        let now = device_reference();
        let line = written.lines().zip(now.lines()).position(|(a, b)| a != b);
        assert!(written == now, "docs/devices.md is out of date (from line {line:?}): run `ablecraft --docs docs`");
    }

    #[test]
    fn the_manual_and_the_reference_are_complete() {
        assert!(CHAPTERS.iter().all(|c| c.text.len() > 200), "a chapter is nearly empty");
        let r = device_reference();
        // every device AbleCraft offers is in it, with its controls
        for i in crate::fx::all_devices() {
            assert!(r.contains(&format!("### {}\n", i.name)), "{} is missing", i.name);
        }
        assert!(r.contains("| Decay |"));
        assert!(!search("convolution impulse", "").is_empty());
        assert!(search("zzzz-not-a-word", "").is_empty());
        // a wrapped paragraph and a wrapped list item read as one line each
        let j = join_wrapped("First line
second line

- item
  goes on
- next");
        assert_eq!(j, vec!["First line second line", "", "- item goes on", "- next"]);
        // every picture a chapter shows is built in, and reads as a picture
        for c in CHAPTERS {
            for l in c.text.lines() {
                if let Some((alt, path)) = picture(l) {
                    assert!(!alt.is_empty(), "{}: a picture without a caption", c.file);
                    let bytes = IMAGES.iter().find(|(p, _)| *p == path).unwrap_or_else(|| panic!("{}: {path} is not built in", c.file)).1;
                    assert!(image::load_from_memory(bytes).is_ok(), "{path} decodes");
                }
            }
        }
        assert!(CHAPTERS.iter().any(|c| c.text.contains("![")), "the chapters have pictures");
    }
}
