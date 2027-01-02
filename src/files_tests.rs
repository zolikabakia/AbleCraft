//! Tests of the files AbleCraft writes and reads beside its Sets: drum kits, copies, exports.

use super::patch_tests::{device_menu, pick, plugins_of};
use super::*;
use crate::model::{Chain, PadMix};
use crate::plugins::stand_in;
use crate::test_dir::TestDir;
use craft_dialogs::Answer;

/// The next file dialog of `app`, the `k`th of this test, is answered with `path`.
fn answer(app: &mut App, k: u64, path: &std::path::Path) {
    // (one dialog a frame per place that asks: each is asked in a frame of its own)
    app.frame_count = 100 + k;
    let path = path.to_path_buf();
    app.dialogs.set_override(Some(Box::new(move |_| Answer::Paths(vec![path.clone()]))));
}

fn answered(app: &mut App) {
    for _ in 0..3 {
        app.dialogs.show_pending(None::<&eframe::Frame>);
        app.file_dialog_answers(&egui::Context::default());
    }
    app.finish_edit();
}

/// A Set with one MIDI track, a Drum Kit on it, picked.
fn kit_app() -> (App, u64) {
    let mut app = App::for_tests();
    app.song = Song::empty();
    let t = app.song.add_track(TrackKind::Midi, 0);
    let d = app.song.device("drum_kit").unwrap();
    let uid = d.uid;
    app.song.tracks[t].devices = vec![d];
    app.finish_edit();
    app.sel.set_track(TrackRef::Track(t));
    app.sel.set_device(Some(0));
    (app, uid)
}

fn pad(note: u8) -> usize {
    (note - crate::fx::KIT_BASE_NOTE) as usize
}

/// Save Kit As... keeps the pads' level, pan, mute, solo, tuning, choke group and sends, their effects -
/// a plug-in's patch too - and the kit's returns, and Load Kit... brings them back (#1592), in place of
/// all the loaded-over kit had, whose lanes go (#1593). So does the kit dropped from the browser. A kit
/// saved before has none of it, and loads plain.
#[test]
fn a_kit_keeps_what_is_on_its_pads() {
    stand_in::register();
    let dir = TestDir::new("kit-1592");
    let wav = dir.join("hit1592.wav");
    crate::engine::write_render(&vec![0.3; 9_600], &wav.to_string_lossy(), 48_000).unwrap();
    let hit = || Some(AudioRef { path: wav.to_string_lossy().into(), data: crate::model::load_audio(&wav.to_string_lossy()).ok() });
    let (mut app, uid) = kit_app();
    let hat = PadMix { vol: -9.0, pan: -0.5, mute: true, solo: true, choke: 1, tune: 3.0, sends: [0.25, 0.5] };
    let mut sat = app.song.device("saturator").unwrap();
    sat.set("drive", 11.0);
    let mut plug = app.song.device("stereo_utility").unwrap();
    plug.kind = stand_in::ID.into();
    let patched = plug.uid;
    let verb = app.song.device("room_reverb").unwrap();
    let d = app.song.find_device_mut(uid).unwrap();
    d.pads = vec![None; crate::fx::KIT_PADS];
    d.pad_mix = vec![PadMix::default(); crate::fx::KIT_PADS];
    (d.pads[pad(36)], d.pads[pad(42)], d.pad_mix[pad(42)]) = (hit(), hit(), hat);
    d.chains = vec![Chain { name: "Kick".into(), devices: vec![sat, plug], key_lo: 36, key_hi: 36, ..Default::default() }];
    d.kit_returns = vec![Chain { name: "Room".into(), devices: vec![verb], ..Default::default() }];
    app.changed();
    app.finish_edit();
    pick(&app, patched, b"mine");
    let file = dir.join("Mine.ackit");
    answer(&mut app, 0, &file);
    device_menu(&mut app, "Save Kit As...");
    answered(&mut app);
    assert!(app.status.contains("Saved kit"), "{}", app.status);

    let has_it = |d: &Device, what: &str| {
        assert!(d.pads[pad(36)].as_ref().is_some_and(|a| a.data.is_some()) && d.pads[pad(42)].is_some(), "{what}");
        assert_eq!((d.pad_mix[pad(42)], d.pad_mix[pad(36)]), (hat, PadMix::default()), "{what}");
        assert_eq!(d.chains.iter().map(|c| (c.key_lo, c.devices.len())).collect::<Vec<_>>(), [(36, 2)], "{what}");
        assert_eq!(d.chains[0].devices[0].get("drive"), Some(11.0), "{what}");
        assert_eq!(d.chains[0].devices[1].state.as_deref(), Some(&b"mine"[..]), "{what}");
        assert_eq!(d.kit_returns.iter().map(|c| c.devices[0].kind.as_str()).collect::<Vec<_>>(), ["room_reverb"], "{what}");
    };
    // into a kit with other settings, and effects that are automated
    let (mut app, uid) = kit_app();
    let old = app.song.device("auto_filter").unwrap();
    let gone = old.uid;
    let d = app.song.find_device_mut(uid).unwrap();
    d.pad_mix = vec![PadMix { tune: -5.0, mute: true, ..Default::default() }; crate::fx::KIT_PADS];
    d.chains = vec![Chain { devices: vec![old], key_lo: 38, key_hi: 38, ..Default::default() }];
    let lane = |dev: u64| AutoLane { target: AutoTarget::Device { dev, param: 0 }, points: vec![crate::model::AutoPoint { beat: 0.0, value: 0.5, curve: 0.0 }], unlinked: 0.0 };
    app.song.tracks[0].auto = vec![lane(gone), lane(uid)];
    app.changed();
    app.finish_edit();
    answer(&mut app, 1, &file);
    device_menu(&mut app, "Load Kit...");
    answered(&mut app);
    has_it(app.song.find_device(uid).unwrap(), "loaded");
    assert_eq!(app.song.find_device(uid).unwrap().preset, "Mine");
    let lanes: Vec<u64> = app.song.tracks[0].auto.iter().filter_map(|l| if let AutoTarget::Device { dev, .. } = l.target { Some(dev) } else { None }).collect();
    assert_eq!(lanes, [uid], "the lane of the effect that went");
    app.undo();
    assert_eq!(app.song.find_device(uid).unwrap().pad_mix[pad(42)].tune, -5.0, "Undo");
    // (twice from the browser: each with devices of its own)
    let two: Vec<Device> = (0..2).map(|_| app.device_from_item(&BrowserItem::Kit(file.clone())).expect("the kit")).collect();
    for d in &two {
        has_it(d, "from the browser");
    }
    assert_ne!(plugins_of(&two[..1]), plugins_of(&two[1..]));
    // a kit as it was saved before
    let plain = dir.join("Old.ackit");
    std::fs::write(&plain, r#"{"format":"ablecraft-kit","version":1,"name":"Old","pads":[{"note":36,"path":"hit1592.wav"}]}"#).unwrap();
    answer(&mut app, 2, &plain);
    device_menu(&mut app, "Load Kit...");
    answered(&mut app);
    let d = app.song.find_device(uid).unwrap();
    assert!(d.pads[pad(36)].as_ref().is_some_and(|a| a.data.is_some()) && d.pad_mix.iter().all(|m| *m == PadMix::default()) && d.chains.is_empty() && d.kit_returns.is_empty(), "{}", app.status);
}

/// A MIDI track saved as the default with the numbers Linux gave its port goes to that port by the name
/// it has now (#1598).
#[test]
fn a_default_tracks_port_is_found_again() {
    let mut app = App::for_tests();
    let mut d = Track::new(1, "1 MIDI", TrackKind::Midi, [0, 0, 0]);
    d.output = "Synth:Synth MIDI 1 24:0".into();
    app.prefs.default_midi_track = Some(serde_json::to_string(&d).unwrap());
    let i = app.insert_track(TrackKind::Midi);
    assert_eq!(app.song.tracks[i].output, "Synth:Synth MIDI 1");
}

/// Save a Copy writes a recording that has no file yet first, and says so when it can't (#1715).
#[test]
fn a_copy_says_what_has_no_file() {
    let dir = TestDir::new("copy-1715");
    let take = || Arc::new(AudioData::new(48_000.0, vec![vec![0.1; 480]; 2]));
    // (a name no folder can hold)
    for (k, (name, written)) in [("take\0one.wav", false), ("take1715.wav", true)].into_iter().enumerate() {
        let mut app = App::for_tests();
        let at = dir.join(name);
        let mut c = Clip::midi("Take", [0, 0, 0], 1.0);
        c.audio = Some(crate::model::AudioRef { path: at.to_string_lossy().into(), data: Some(take()) });
        app.song.tracks[0].slots[0] = Some(c);
        app.unsaved_takes = vec![(at.clone(), take())];
        let copy = dir.join(format!("Copy {k}.ablecraft"));
        answer(&mut app, k as u64, &copy);
        app.save_copy();
        answered(&mut app);
        assert!(copy.is_file() && app.status.contains("Saved a copy"), "{}", app.status);
        assert_eq!(app.status.contains("a recording has no file yet"), !written, "{}", app.status);
        assert_eq!((at.is_file(), app.unsaved_takes.len()), (written, usize::from(!written)));
    }
}

/// The Export window's settings are kept for a stems export as for the mix alone (#1716).
#[test]
fn a_stems_exports_settings_are_kept() {
    let dir = TestDir::new("stems-1716");
    for (k, stems) in [false, true].into_iter().enumerate() {
        let mut app = App::for_tests();
        app.prefs.export_sr = 44_100;
        app.export_opts = crate::engine::ExportOpts { sr: 96_000, bits: 24, normalize: true, format: crate::engine::ExportFormat::Flac, stems, ..app.export_opts };
        answer(&mut app, k as u64, &dir.join("x.flac"));
        app.export_now();
        let p = &app.prefs;
        assert_eq!((p.export_sr, p.export_bits, p.export_normalize, p.export_flac, p.export_format.as_str()), (96_000, 24, true, true, "flac"), "stems {stems}");
    }
}

/// Save Kit As... keeps the kit's macros and what they move, and Load Kit... brings them in place of those
/// of the kit loaded over, which went on moving the new pads (#1776).
#[test]
fn a_kit_keeps_its_macros() {
    use crate::model::MacroMap;
    let dir = TestDir::new("kit-1776");
    let mine = MacroMap { mac: 2, chain: pad(38), dev: 0, param: 0, lo: 0.2, hi: 0.8 };
    let (mut app, uid) = kit_app();
    let d = app.song.find_device_mut(uid).unwrap();
    d.macro_maps = vec![mine];
    d.set("macro3", 40.0);
    app.finish_edit();
    let file = dir.join("Macros.ackit");
    answer(&mut app, 0, &file);
    device_menu(&mut app, "Save Kit As...");
    answered(&mut app);
    assert!(app.status.contains("Saved kit"), "{}", app.status);
    let plain = dir.join("Plain.ackit");
    std::fs::write(&plain, r#"{"format": "ablecraft-kit", "version": 1, "name": "Plain", "pads": []}"#).unwrap();
    for (k, from, maps, third) in [(1, &file, vec![mine], 40.0), (2, &plain, vec![], 90.0)] {
        let (mut app, uid) = kit_app();
        let d = app.song.find_device_mut(uid).unwrap();
        d.macro_maps = vec![MacroMap { mac: 0, chain: pad(36), dev: 0, param: 2, lo: 0.0, hi: 1.0 }];
        d.set("macro3", 90.0);
        app.finish_edit();
        answer(&mut app, k, from);
        device_menu(&mut app, "Load Kit...");
        answered(&mut app);
        let d = app.song.find_device(uid).unwrap();
        assert_eq!((&d.macro_maps, d.get("macro3")), (&maps, Some(third)), "{}", app.status);
        // (the pads as they are heard)
        assert_eq!(crate::fx::kit_pad_mix(d, pad(36)).tune, 0.0);
        assert_eq!(crate::fx::kit_pad_mix(d, pad(38)).vol != 0.0, !maps.is_empty());
    }
}

/// A sample copied into the folder after a search is found by the next one straight away (#1777).
#[test]
fn a_sample_copied_since_is_found() {
    let dir = TestDir::new("relink-1777");
    let mut app = App::for_tests();
    app.song = Song::empty();
    let t = app.song.add_track(TrackKind::Audio, 0);
    let mut c = Clip::midi("c", [0, 0, 0], 4.0);
    c.audio = Some(AudioRef { path: dir.join("gone").join("Kick1777.wav").to_string_lossy().into(), data: None });
    app.song.tracks[t].slots[0] = Some(c);
    app.song.fix();
    app.finish_edit();
    let here = dir.join("Samples");
    std::fs::create_dir_all(here.join("New")).unwrap();
    let said = |app: &App| app.toast.as_ref().map(|t| t.0.clone()).unwrap_or_default();
    app.relink_from(here.clone());
    assert!(said(&app).contains("1 still missing"), "{}", said(&app));
    crate::engine::write_render(&vec![0.3; 960], &here.join("New").join("Kick1777.wav").to_string_lossy(), 48_000).unwrap();
    app.relink_from(here);
    assert!(said(&app).contains("Found all 1"), "{}", said(&app));
    assert!(app.song.tracks[t].slots[0].as_ref().unwrap().audio.as_ref().unwrap().data.is_some());
}

/// A folder with more files than the browser lists is said to be listed in part, in its own list, in
/// Samples and in Drums; one that is listed whole isn't (#1778).
#[test]
fn a_folder_listed_in_part_says_so() {
    let dir = TestDir::new("big-1778");
    for k in 0..30 {
        std::fs::create_dir_all(dir.join(format!("{}", k / 10))).unwrap();
        std::fs::write(dir.join(format!("{}", k / 10)).join(format!("zz Kick {k}.wav")), b"x").unwrap();
    }
    let counted = |most: usize| {
        let (v, cut) = crate::library::scan_up_to(&dir, most);
        (v.len(), cut)
    };
    assert_eq!([counted(29), counted(30), counted(31)], [(29, true), (30, false), (30, false)]);
    assert_eq!(crate::places::entries_up_to(&dir.join("0"), 9), (crate::places::entries_up_to(&dir.join("0"), 9).0, true));
    assert!(!crate::places::entries_up_to(&dir.join("0"), 10).1);
    for big in [false, true] {
        let mut app = App::for_tests();
        let place = if big { dir.join("big") } else { dir.to_path_buf() };
        if big {
            std::fs::create_dir_all(&place).unwrap();
            for k in 0..crate::library::SCAN_MOST + 1 {
                std::fs::write(place.join(format!("{k}.wav")), b"").unwrap();
            }
        }
        let place = place.to_string_lossy().into_owned();
        app.prefs.places = vec![place.clone()];
        // (the sampled instruments in it are in Instruments and All too)
        for list in ["Samples", "Drums", "Instruments", "All", &format!("folder:{place}")] {
            app.browser_go(list);
            let (rows, note) = app.listed(list);
            assert!(rows >= if big { crate::library::SCAN_MOST } else { 30 } || ["Drums", "Instruments", "All"].contains(&list), "{list}: {rows}");
            assert_eq!(note.is_some_and(|n| n.contains("only its first 4,000")), big, "{list}: {note:?}");
            // and it is on the screen, under the last row: of the whole list and of a few found
            for find in ["", "kick 7"] {
                if !big && find.is_empty() {
                    continue;
                }
                app.browser_filter = find.into();
                let mut h = crate::testui::Harness::new(320.0, 700.0);
                let mut view = |ui: &mut egui::Ui| app.browser(ui);
                (0..2).for_each(|_| h.frame(vec![], &mut view));
                let down = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -1e6), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel };
                h.frame(vec![egui::Event::PointerMoved(egui::pos2(200.0, 560.0))], &mut view);
                h.frame(vec![down], &mut view);
                (0..20).for_each(|_| h.frame(vec![], &mut view));
                let said = h.placed.iter().filter(|p| p.0 == crate::browser::LISTED_IN_PART && p.1.bottom() < 700.0 && p.1.top() > 0.0).count();
                assert_eq!(said, usize::from(big), "{list}, looking for {find:?}: {:?}", h.labels());
            }
            app.browser_filter.clear();
        }
    }
}
