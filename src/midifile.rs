//! Standard MIDI Files (.mid) for Import MIDI File and Export MIDI Clip, on craft-libs'
//! `craft-midi` (its bounded reader and its writer, from the published file format). This module
//! only turns its model into AbleCraft's: each track's notes (split by channel when one track
//! holds several), its name, and the file's first tempo and time signature, in beats.
//!
//! What craft-midi does differently from the reader AbleCraft had before (tested below): a file
//! that counts time in SMPTE frames opens (read at 120 BPM) instead of being refused; a damaged
//! file keeps what came before the damage (the lenient reader) instead of stopping at it; and a
//! format-1 file's tempo track with no notes is folded away, as before in effect.

use crate::model::Note;
use craft_midi::{PPQ, Smf, SmfTrack};

/// One part of the file: a track (or one channel of a track) with notes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub name: String,
    pub channel: u8,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MidiFile {
    pub parts: Vec<Part>,
    pub tempo: Option<f64>,
    pub sig: Option<(u32, u32)>,
    /// What of the file could not be read, in words (the first of what the reader says).
    pub missing: Option<String>,
}

fn note(pitch: u8, start: f64, len: f64, vel: u8) -> Note {
    Note { pitch, start, len: len.max(1.0 / 64.0), vel: vel.max(1), prob: 1.0, vel_dev: 0, expr: Default::default(), off: false }
}

fn beats(ticks: i64) -> f64 {
    ticks.max(0) as f64 / PPQ as f64
}

/// Reads a whole file. Times come out in beats (quarter notes).
pub fn parse(data: &[u8]) -> Result<MidiFile, String> {
    let read = craft_midi::read_smf_lenient(data).map_err(|e| format!("not a MIDI file ({e})"))?;
    for w in &read.warnings {
        log::warn!("MIDI file: {w}");
    }
    // (said with the import too: a file cut off half way read as imported whole - #1682)
    let missing = read.warnings.first().cloned().or_else(|| read.over_limit.then(|| "it is longer than AbleCraft reads".into()));
    let smf = read.smf;
    let mut out = MidiFile {
        missing,
        parts: vec![],
        tempo: smf.tempos.first().map(|t| t.1).filter(|t| t.is_finite() && *t > 0.0),
        sig: smf.meters.first().map(|m| (m.1 as u32, m.2 as u32)).filter(|s| s.0 > 0 && s.1 > 0),
    };
    for t in &smf.tracks {
        let name = crate::model::short_name(t.name.trim());
        let mut by_ch: Vec<Vec<Note>> = vec![vec![]; 16];
        for n in &t.sequence.notes {
            by_ch[(n.channel & 15) as usize].push(note(n.pitch & 0x7f, beats(n.start), beats(n.length), n.velocity & 0x7f));
        }
        let used: Vec<usize> = (0..16).filter(|c| !by_ch[*c].is_empty()).collect();
        for &c in &used {
            let mut notes = std::mem::take(&mut by_ch[c]);
            notes.sort_by(|x, y| x.start.total_cmp(&y.start).then(x.pitch.cmp(&y.pitch)));
            let nm = if used.len() > 1 || name.is_empty() {
                if name.is_empty() { format!("Channel {}", c + 1) } else { format!("{name} {}", c + 1) }
            } else {
                name.clone()
            };
            out.parts.push(Part { name: nm, channel: c as u8, notes });
        }
    }
    Ok(out)
}

/// A MIDI clip as a file (format 0): its notes at `tempo` in the time signature `sig`, named after the
/// clip.
pub fn write(clip: &crate::model::Clip, tempo: f64, sig: (u32, u32)) -> Result<Vec<u8>, String> {
    let tick = |b: f64| (b * PPQ as f64).round().max(0.0) as i64;
    let mut track = SmfTrack { name: clip.name.clone(), ..Default::default() };
    // (what the clip plays: from its start marker to its end - the loop's end for a looping
    // clip - the file starting where playback does; a deactivated note doesn't play, so it isn't
    // written - #651; a note's chance and velocity range vary only its playing, so it is)
    let st = crate::model::clip_start(clip);
    let end_at = crate::model::clip_end(clip);
    for n in clip.notes.iter().filter(|n| !n.off && n.start >= st - 1e-9 && n.start < end_at - 1e-9) {
        let start = tick(n.start - st);
        let end = tick((n.start + n.len).min(end_at) - st).max(start + 1);
        track.sequence.notes.push(craft_midi::Note { pitch: n.pitch & 0x7f, velocity: n.vel.clamp(1, 127), release_velocity: 0, channel: 0, start, length: end - start });
    }
    track.sequence.sort();
    // (without one other programs take the file for 4/4 - #1692; the format can only hold a beat of a
    // half, a quarter, an eighth...)
    let meters = match (u8::try_from(sig.0), u8::try_from(sig.1)) {
        (Ok(n), Ok(d)) if n > 0 && d.is_power_of_two() => vec![(0, n, d)],
        _ => vec![],
    };
    let smf = Smf { format: 0, tracks: vec![track], tempos: vec![(0, tempo.clamp(1.0, 999.0))], meters, ..Default::default() };
    craft_midi::write_smf(&smf).map_err(|e| format!("could not write the MIDI file: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Export MIDI Clip writes what the clip plays: from its start marker, to its end (#379).
    #[test]
    fn the_export_starts_where_playback_does() {
        let mut c = crate::model::Clip::midi("Riff", [255, 0, 0], 8.0);
        c.start_marker = 4.0;
        c.notes = vec![note(60, 0.0, 1.0, 100), note(64, 4.0, 1.0, 90), note(67, 6.0, 1.0, 80)];
        let smf = craft_midi::read_smf(&write(&c, 120.0, (4, 4)).unwrap()).unwrap();
        let notes: Vec<(u8, i64)> = smf.tracks.iter().flat_map(|t| t.sequence.notes.iter().map(|n| (n.pitch, n.start))).collect();
        assert_eq!(notes, vec![(64, 0), (67, 2 * PPQ as i64)], "the skipped bar left out, the rest from tick 0");
    }

    /// A deactivated note, which doesn't play, isn't written either (#651).
    #[test]
    fn the_export_leaves_out_deactivated_notes() {
        let mut c = crate::model::Clip::midi("Riff", [255, 0, 0], 4.0);
        c.notes = vec![note(60, 0.0, 1.0, 100), note(62, 1.0, 1.0, 100), note(64, 2.0, 1.0, 100)];
        c.notes[1].off = true;
        let smf = craft_midi::read_smf(&write(&c, 120.0, (4, 4)).unwrap()).unwrap();
        let pitches: Vec<u8> = smf.tracks.iter().flat_map(|t| t.sequence.notes.iter().map(|n| n.pitch)).collect();
        assert_eq!(pitches, vec![60, 64], "the switched-off note is left out");
    }

    #[test]
    fn a_written_clip_reads_back() {
        // write a clip with the exporter, then read it
        let mut c = crate::model::Clip::midi("Riff", [255, 0, 0], 4.0);
        c.notes = vec![note(60, 0.0, 1.0, 100), note(64, 1.0, 0.5, 90), note(67, 2.5, 1.5, 80)];
        let dir = crate::test_dir::TestDir::new("mid");
        let path = dir.join("riff.mid");
        crate::engine::export_midi(&c, 96.0, (4, 4), &path.to_string_lossy()).unwrap();
        let data = std::fs::read(&path).unwrap();
        let f = parse(&data).unwrap();
        assert_eq!(f.parts.len(), 1);
        assert_eq!(f.parts[0].name, "Riff");
        assert!((f.tempo.unwrap() - 96.0).abs() < 0.01);
        let n = &f.parts[0].notes;
        assert_eq!(n.iter().map(|x| (x.pitch, x.vel)).collect::<Vec<_>>(), vec![(60, 100), (64, 90), (67, 80)]);
        assert!((n[2].start - 2.5).abs() < 1e-6 && (n[2].len - 1.5).abs() < 1e-6);
    }

    /// A file AbleCraft's earlier reader was tested with: a name, two channels, running status,
    /// a note-on of velocity 0 as a note-off, at 96 ticks a beat. craft-midi gives the same parts.
    #[test]
    fn running_status_channels_and_names_are_read() {
        let mut trk: Vec<u8> = vec![0x00, 0xFF, 0x03, 0x04, b'S', b'o', b'n', b'g'];
        trk.extend([0x00, 0x90, 60, 100]); // ch 1 on
        trk.extend([0x00, 62, 90]); // running status: another ch 1 on
        trk.extend([0x00, 0x99, 36, 120]); // ch 10 drum
        trk.extend([0x60, 0x80, 60, 0]); // a beat later: ch 1 off
        trk.extend([0x00, 0x90, 62, 0]); // note-on with velocity 0 = off
        trk.extend([0x00, 0x89, 36, 0]);
        trk.extend([0x00, 0xFF, 0x2F, 0x00]);
        let mut d: Vec<u8> = b"MThd".to_vec();
        d.extend([0, 0, 0, 6, 0, 0, 0, 1, 0, 96]);
        d.extend(b"MTrk");
        d.extend((trk.len() as u32).to_be_bytes());
        d.extend(trk);
        let f = parse(&d).unwrap();
        assert_eq!(f.parts.len(), 2);
        assert_eq!(f.parts[0].name, "Song 1");
        assert_eq!(f.parts[0].notes.len(), 2);
        assert!((f.parts[0].notes[0].len - 1.0).abs() < 1e-9);
        assert_eq!((f.parts[1].channel, f.parts[1].notes[0].pitch), (9, 36));
        assert!(parse(b"not midi at all").is_err());
    }

    /// Format 1 with a tempo track (tempo and 3/4, no notes) and a named part: the tempo track is
    /// folded away, its tempo and meter kept.
    #[test]
    fn a_tempo_track_is_folded_and_its_meter_kept() {
        let chunk = |t: Vec<u8>| {
            let mut c = b"MTrk".to_vec();
            c.extend((t.len() as u32).to_be_bytes());
            c.extend(t);
            c
        };
        let conductor = vec![0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20, 0x00, 0xFF, 0x58, 0x04, 3, 2, 24, 8, 0x00, 0xFF, 0x2F, 0x00];
        let part = vec![0x00, 0xFF, 0x03, 0x04, b'B', b'a', b's', b's', 0x00, 0x90, 40, 99, 0x83, 0x60, 0x80, 40, 0, 0x00, 0xFF, 0x2F, 0x00];
        let mut d: Vec<u8> = b"MThd".to_vec();
        d.extend([0, 0, 0, 6, 0, 1, 0, 2, 0x01, 0xE0]); // 480 ticks a beat
        d.extend(chunk(conductor));
        d.extend(chunk(part));
        let f = parse(&d).unwrap();
        assert!((f.tempo.unwrap() - 120.0).abs() < 0.01);
        assert_eq!(f.sig, Some((3, 4)));
        assert_eq!(f.parts.len(), 1);
        assert_eq!(f.parts[0].name, "Bass");
        assert!((f.parts[0].notes[0].len - 1.0).abs() < 1e-9, "480 ticks = one beat");
    }
}
