//! Tests of what comes in from outside: racks, Samplers and drum pads of the original's Sets and
//! presets, whichever way a file keeps them; default presets; older presets; and a file chosen
//! after another Set was opened.

use super::*;
use crate::dsp_common::test_util::louder;
use crate::test_dir::TestDir;
use crate::testui::Harness;
use craft_dialogs::{Answer, FileDialog};

/// A tone of `hz`, half a second, as `name` in `dir`; its path as a file names it.
fn tone(dir: &std::path::Path, name: &str, hz: f32) -> String {
    let x: Vec<f32> = (0..24_000).flat_map(|i| [(i as f32 * hz * std::f32::consts::TAU / 48_000.0).sin() * 0.5; 2]).collect();
    let p = dir.join(name);
    crate::engine::write_render(&x, &p.to_string_lossy(), 48_000).unwrap();
    p.to_string_lossy().replace('\\', "/")
}

fn sample_ref(path: &str) -> String {
    format!(r#"<SampleRef><FileRef><Path Value="{path}"/></FileRef></SampleRef>"#)
}

fn value(tag: &str, v: &str) -> String {
    format!(r#"<{tag}><Manual Value="{v}"/></{tag}>"#)
}

/// A chain's mixer: its gain, pan and whether it is on.
fn mixer(gain: &str, pan: &str, on: bool) -> String {
    format!("{}{}{}", value("Volume", gain), value("Panorama", pan), value("Speaker", if on { "true" } else { "false" }))
}

/// A chain as a Set keeps it, called `name`, with devices `devs`, mixer `mix` and `more` in it.
fn set_chain(tag: &str, name: &str, devs: &[&str], mix: &str, more: &str) -> String {
    format!(
        r#"<{tag}><Name><EffectiveName Value="{name}"/></Name><DeviceChain><MidiToAudioDeviceChain><Devices>{}</Devices></MidiToAudioDeviceChain></DeviceChain><MixerDevice>{mix}</MixerDevice>{more}</{tag}>"#,
        devs.concat()
    )
}

/// The same chain as a preset is believed to keep it: a preset for each device and for the mixer.
fn preset_chain(tag: &str, name: &str, devs: &[&str], mix: &str, more: &str) -> String {
    let devs: String = devs.iter().map(|d| if d.starts_with("<GroupDevicePreset") { d.to_string() } else { format!("<AbletonDevicePreset><Device>{d}</Device></AbletonDevicePreset>") }).collect();
    format!(
        r#"<{tag}Preset><Name Value="{name}"/><DevicePresets>{devs}</DevicePresets><MixerPreset><AbletonDevicePreset><Device><AudioBranchMixerDevice>{mix}</AudioBranchMixerDevice></Device></AbletonDevicePreset></MixerPreset>{more}</{tag}Preset>"#
    )
}

/// Rack `tag` with its chains inside it, as in a Set.
fn set_rack(tag: &str, chains: &[String]) -> String {
    format!("<{tag}><Branches>{}</Branches></{tag}>", chains.concat())
}

/// Rack `tag` with its chains beside it, as in a preset.
fn preset_rack(tag: &str, chains: &[String]) -> String {
    format!("<GroupDevicePreset><Device><{tag}><Branches/></{tag}></Device><BranchPresets>{}</BranchPresets></GroupDevicePreset>", chains.concat())
}

/// The app after opening a Live Set with `devs` on its one MIDI track.
fn opened(dir: &std::path::Path, devs: &str) -> App {
    let p = dir.join("Song.als");
    let set = format!(r#"<Ableton><LiveSet><Tracks><MidiTrack Id="1"><Name><EffectiveName Value="Keys"/><UserName Value=""/></Name><DeviceChain><DeviceChain><Devices>{devs}</Devices></DeviceChain></DeviceChain></MidiTrack></Tracks></LiveSet></Ableton>"#);
    std::fs::write(&p, set).unwrap();
    let mut app = App::for_tests();
    app.open_path_now(&p);
    assert_eq!(app.song.tracks[0].name, "Keys", "{}", app.status);
    app
}

/// The device the file `name` holding `xml` in its root becomes when it is dropped, and what is said.
fn dropped(dir: &std::path::Path, name: &str, xml: &str) -> (Option<Device>, String) {
    let p = dir.join(name);
    std::fs::write(&p, format!("<Ableton>{xml}</Ableton>")).unwrap();
    let mut app = App::for_tests();
    app.status.clear();
    let d = app.device_from_item(&BrowserItem::Kit(p));
    (d, app.status.clone())
}

fn kinds(c: &Chain) -> Vec<&str> {
    c.devices.iter().map(|d| d.kind.as_str()).collect()
}

/// A Live rack split over the keys and layered by velocity stays so, from a Set and from a preset:
/// every chain played on every key (#1344).
#[test]
fn a_racks_key_and_velocity_zones_come_in() {
    let dir = TestDir::new("als-1344");
    let range = |tag: &str, lo: u8, hi: u8| format!(r#"<{tag}><Min Value="{lo}"/><Max Value="{hi}"/></{tag}>"#);
    let zones = |k: (u8, u8), v: (u8, u8)| format!("{}{}", range("KeyRange", k.0, k.1), range("VelocityRange", v.0, v.1));
    let inside = |z: String| format!("<ZoneSettings>{z}</ZoneSettings>");
    let mix = mixer("1", "0", true);
    let chains = |f: fn(&str, &str, &[&str], &str, &str) -> String| {
        [
            f("InstrumentBranch", "Bass", &["<Operator/>"], &mix, &inside(zones((0, 47), (1, 127)))),
            f("InstrumentBranch", "Soft", &["<LoungeLizard/>"], &mix, &inside(zones((48, 127), (1, 79)))),
            // (written right in the chain, as another version may; a velocity from 0 is from 1)
            f("InstrumentBranch", "Hard", &["<LoungeLizard/>"], &mix, &zones((48, 120), (0, 127))),
            f("InstrumentBranch", "All", &["<LoungeLizard/>"], &mix, ""),
        ]
    };
    let app = opened(&dir, &set_rack("InstrumentGroupDevice", &chains(set_chain)));
    let (preset, said) = dropped(&dir, "Split.adg", &preset_rack("InstrumentGroupDevice", &chains(preset_chain)));
    for rack in [&app.song.tracks[0].devices[0], &preset.expect(&said)] {
        let got: Vec<_> = rack.chains.iter().map(|c| (c.name.as_str(), c.key_lo, c.key_hi, c.vel_lo, c.vel_hi)).collect();
        assert_eq!(got, [("Bass", 0, 47, 1, 127), ("Soft", 48, 127, 1, 79), ("Hard", 48, 120, 1, 127), ("All", 0, 127, 1, 127)]);
    }
}

/// A rack preset whose chains are beside the rack comes in with them, their levels, and a rack
/// inside one - not as an empty rack (#1345).
#[test]
fn a_rack_preset_with_its_chains_beside_it_comes_in_whole() {
    let dir = TestDir::new("adg-1345");
    let select = r#"<IsSoloed Value="true"/><BranchSelectorRange><Min Value="10"/><Max Value="63"/></BranchSelectorRange>"#;
    let inner = preset_rack("AudioEffectGroupDevice", &[preset_chain("AudioEffectBranch", "Deep", &["<Saturator/>", "<Eq8/>"], &mixer("1", "0", true), "")]);
    let chains = [
        preset_chain("AudioEffectBranch", "Verb", &["<Reverb/>"], &mixer("0.5011872", "-0.5", true), select),
        preset_chain("AudioEffectBranch", "Echo", &["<Delay/>", &inner, "<SomethingUnknown/>"], &mixer("1", "0", false), ""),
    ];
    let (rack, said) = dropped(&dir, "Space.adg", &preset_rack("AudioEffectGroupDevice", &chains));
    let rack = rack.expect(&said);
    assert_eq!(rack.chains.len(), 2);
    let (a, b) = (&rack.chains[0], &rack.chains[1]);
    assert_eq!((a.name.as_str(), kinds(a), b.name.as_str(), kinds(b)), ("Verb", vec!["room_reverb"], "Echo", vec!["tempo_echo", "rack"]));
    assert!((a.vol_db + 6.0).abs() < 0.05 && (a.pan + 0.5).abs() < 1e-6 && a.solo && !a.mute && b.mute, "{} {}", a.vol_db, a.pan);
    assert_eq!((a.sel_lo, a.sel_hi), (10, 63));
    assert_eq!(kinds(&b.devices[1].chains[0]), ["saturator", "eq_7band"]);
    assert!(said.contains("SomethingUnknown"), "{said}");
}

/// A drum pad plays its own sample, not the preset its Simpler came from; a pad with only a synth has
/// none, and none is said to be missing (#1346).
#[test]
fn a_drum_pads_sample_is_its_own() {
    let dir = TestDir::new("adg-1346");
    let kick = tone(&dir, "kick1346.wav", 100.0);
    let from = r#"<LastPresetRef><Value><FilePresetRef><FileRef><Path Value="C:/Presets/Some Simpler.adv"/></FileRef></FilePresetRef></Value></LastPresetRef>"#;
    let note = |n: u8| format!(r#"<ZoneSettings><ReceivingNote Value="{}"/></ZoneSettings>"#, 128 - n);
    let simpler = format!("<OriginalSimpler>{from}{}</OriginalSimpler>", sample_ref(&kick));
    let synth = format!("<Operator>{from}</Operator>");
    let mix = mixer("1", "0", true);
    let chains = |f: fn(&str, &str, &[&str], &str, &str) -> String| [f("DrumBranch", "Kick", &[&simpler], &mix, &note(36)), f("DrumBranch", "Zap", &[&synth], &mix, &note(38))];
    let app = opened(&dir, &set_rack("DrumGroupDevice", &chains(set_chain)));
    let (kit, said) = dropped(&dir, "Kit.adg", &preset_rack("DrumGroupDevice", &chains(preset_chain)));
    for (kit, said) in [(&app.song.tracks[0].devices[0], &app.status), (&kit.expect(&said), &said)] {
        let pads: Vec<(usize, &str, bool)> = kit.pads.iter().enumerate().filter_map(|(i, p)| p.as_ref().map(|a| (i, a.path.rsplit(['/', '\\']).next().unwrap(), a.data.is_some()))).collect();
        assert_eq!(pads, [(36, "kick1346.wav", true)], "{said}");
        assert!(!said.contains("Some Simpler") && !said.contains("sample"), "{said}");
    }
}

/// A Sampler with a sample for each part of the keyboard keeps them all, each on its keys and
/// velocities at its own root, tuning, level, pan and loop: the one at middle C played on every key
/// (#1347). One with a single sample is a Sampler as before.
#[test]
fn a_samplers_samples_each_get_their_zone() {
    let dir = TestDir::new("als-1347");
    let (low, high) = (tone(&dir, "low1347.wav", 110.0), tone(&dir, "high1347.wav", 880.0));
    let part = |path: &str, keys: (u8, u8), vels: (u8, u8), root: u8, more: &str| {
        format!(
            r#"<MultiSamplePart><KeyRange><Min Value="{}"/><Max Value="{}"/></KeyRange><VelocityRange><Min Value="{}"/><Max Value="{}"/></VelocityRange><RootKey Value="{root}"/>{more}{}</MultiSamplePart>"#,
            keys.0, keys.1, vels.0, vels.1, sample_ref(path)
        )
    };
    let mixed = r#"<Detune Value="-12"/><TuneScale Value="50"/><Volume Value="0.5011872"/><Panorama Value="0.5"/><SampleStart Value="1000"/><SampleEnd Value="20000"/><SustainLoop><Start Value="3000"/><End Value="9000"/><Mode Value="1"/></SustainLoop>"#;
    let plain = r#"<Volume Value="1"/><SampleStart Value="0"/><SampleEnd Value="23999"/><SustainLoop><Start Value="0"/><End Value="23999"/><Mode Value="0"/></SustainLoop>"#;
    let amp = r#"<VolumeAndPan><VolumeVelScale><Manual Value="0.25"/></VolumeVelScale><Envelope><AttackTime><Manual Value="12"/></AttackTime></Envelope></VolumeAndPan>"#;
    let sampler = |parts: &[String]| format!("<MultiSampler><Player><MultiSampleMap><SampleParts>{}</SampleParts></MultiSampleMap></Player>{amp}</MultiSampler>", parts.concat());
    let parts = [part(&low, (0, 59), (1, 127), 45, plain), part(&high, (60, 127), (1, 90), 81, mixed), part("Z:/gone/hard1347.wav", (60, 127), (91, 127), 81, plain)];
    let app = opened(&dir, &format!("{}{}", sampler(&parts), sampler(&parts[1..2])));
    let (many, one) = (&app.song.tracks[0].devices[0], &app.song.tracks[0].devices[1]);
    assert_eq!((many.kind.as_str(), many.get("attack"), many.get("vel_sens")), ("multi_sampler", Some(12.0), Some(25.0)));
    let got: Vec<_> = many.zones.iter().map(|z| (z.sample.path.rsplit(['/', '\\']).next().unwrap(), z.sample.data.is_some(), z.key_lo, z.key_hi, z.vel_lo, z.vel_hi, z.root)).collect();
    assert_eq!(got, [("low1347.wav", true, 0, 59, 1, 127, 45), ("high1347.wav", true, 60, 127, 1, 90, 81), ("hard1347.wav", false, 60, 127, 91, 127, 81)]);
    let z = &many.zones[1];
    assert!((z.gain_db + 6.0).abs() < 0.05 && (z.tune, z.track, z.pan) == (-12.0, 50.0, 0.5), "{} {} {} {}", z.gain_db, z.tune, z.track, z.pan);
    assert_eq!((z.start, z.end, z.looped, z.loop_start), (1_000, 9_001, true, 2_000));
    let z = &many.zones[0];
    assert_eq!((z.start, z.end, z.looped, z.gain_db), (0, 24_000, false, 0.0));
    assert!(app.status.contains("hard1347.wav"), "{}", app.status);
    assert_eq!((one.kind.as_str(), one.get("root_note"), one.get("velocity")), ("sampler", Some(81.0), Some(25.0)));
    assert!(one.sample.as_ref().is_some_and(|a| a.data.is_some() && a.path.ends_with("high1347.wav")));
    // (on a drum pad, which plays one sample, the ones left out are said)
    let note = r#"<BranchInfo><ReceivingNote Value="92"/></BranchInfo>"#;
    let app = opened(&dir, &set_rack("DrumGroupDevice", &[set_chain("DrumBranch", "Layers", &[&sampler(&parts)], &mixer("1", "0", true), note)]));
    assert!(app.song.tracks[0].devices[0].pads[36].is_some() && app.status.contains("2 more samples (on the drum pad Layers)"), "{}", app.status);
}

/// A Live drum rack's pads keep their own level, pan, mute, solo and choke group, from a Set and from
/// a dropped preset, whose pads keep their effects too (#1348).
#[test]
fn a_drum_racks_pad_levels_come_in() {
    let dir = TestDir::new("adg-1348");
    let wav = tone(&dir, "hat1348.wav", 4_000.0);
    let simpler = format!("<OriginalSimpler>{}</OriginalSimpler>", sample_ref(&wav));
    let note = |n: u8, choke: u8| format!(r#"<BranchInfo><ReceivingNote Value="{}"/><ChokeGroup Value="{choke}"/></BranchInfo>"#, 128 - n);
    let chains = |f: fn(&str, &str, &[&str], &str, &str) -> String| {
        [
            f("DrumBranch", "Hat", &[&simpler, "<Reverb/>"], &mixer("0.2511886", "-0.5", true), &note(42, 3)),
            f("DrumBranch", "Clap", &[&simpler], &mixer("1", "0", false), &note(39, 0)),
            f("DrumBranch", "Kick", &[&simpler], &mixer("1", "0", true), &format!(r#"{}<IsSoloed Value="true"/>"#, note(36, 0))),
            f("DrumBranch", "Snare", &[&simpler], &mixer("1", "0", true), &note(38, 0)),
        ]
    };
    let app = opened(&dir, &set_rack("DrumGroupDevice", &chains(set_chain)));
    let (kit, said) = dropped(&dir, "My Kit.adg", &preset_rack("DrumGroupDevice", &chains(preset_chain)));
    let kit = kit.expect(&said);
    assert_eq!(kit.preset, "My Kit");
    for kit in [&app.song.tracks[0].devices[0], &kit] {
        let m = |i: usize| kit.pad_mix[i];
        assert!((m(42).vol + 12.0).abs() < 0.05 && m(42).pan == -0.5 && !m(42).mute && m(42).choke == 3, "{:?}", m(42));
        assert_eq!((m(39).mute, m(39).solo, m(36).solo, m(36).mute), (true, false, true, false));
        assert_eq!(m(38), PadMix::default());
        assert_eq!((kit.chains.len(), kit.chains[0].key_lo, kinds(&kit.chains[0])), (1, 42, vec!["room_reverb"]));
        assert!([36, 38, 39, 42].iter().all(|&i| kit.pads[i].as_ref().is_some_and(|a| a.data.is_some())));
    }
}

/// A single device's preset, the device right under its root, loads - an effect on an audio track too
/// - and one AbleCraft has no version of is named (#1358).
#[test]
fn a_single_devices_preset_loads() {
    let dir = TestDir::new("adv-1358");
    let (d, said) = dropped(&dir, "Hall.adv", &format!("<Reverb>{}</Reverb>", value("DecayTime", "4000")));
    let d = d.expect(&said);
    assert_eq!((d.kind.as_str(), d.get("decay")), ("room_reverb", Some(4.0)));
    let wav = tone(&dir, "pluck1358.wav", 440.0);
    // (not the first thing in the file, nor what a device inside it holds)
    let (d, said) = dropped(&dir, "Pluck.adv", &format!(r#"<Annotation Value=""/><OriginalSimpler><Device><Saturator/></Device>{}</OriginalSimpler>"#, sample_ref(&wav)));
    assert!(d.expect(&said).sample.is_some_and(|a| a.data.is_some()));
    let mut app = App::for_tests();
    app.song = Song::empty();
    let t = app.song.add_track(TrackKind::Audio, 0);
    let ok = |name: &str| app.drop_ok(&BrowserItem::Kit(dir.join(name)), t);
    assert_eq!((ok("Hall.adv"), ok("Pluck.adv")), (true, false));
    let (d, said) = dropped(&dir, "New.adv", "<SomeFutureDevice/>");
    assert!(d.is_none() && said.contains("SomeFutureDevice"), "{said}");
}

/// Save as Default Preset, on a plug-in's own menu, is kept - its id holds a colon, which no file
/// name can on Windows - and the next copy added from the browser starts with its patch and controls
/// (#1353). A default saved under a built-in device's name is where it was.
#[test]
fn a_plug_ins_default_preset_is_kept_and_used() {
    use crate::plugins::stand_in;
    stand_in::register();
    let dir = TestDir::new("default-1353");
    crate::library::TEST_DEFAULTS.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    let mut app = App::for_tests();
    app.song = Song::empty();
    let t = app.song.add_track(TrackKind::Audio, 0);
    let mut d = app.song.device(stand_in::ID).unwrap();
    d.set("gain", -7.0);
    let uid = d.uid;
    app.song.tracks[t].devices.push(d);
    app.finish_edit();
    app.sel.set_track(TrackRef::Track(t));
    TEST_HOSTED_STATE.with(|s| s.borrow_mut().insert(uid, b"my patch".to_vec()));
    let mut h = Harness::new(1_600.0, 700.0);
    let mut view = |ui: &mut egui::Ui| app.device_chain(ui);
    h.frame(vec![], &mut view);
    h.frame(vec![], &mut view);
    assert!(h.click_label("Device Options", &mut view), "the menu button");
    h.frame(vec![], &mut view);
    assert!(h.click_label("Save as Default Preset", &mut view), "its row");
    drop(view);
    TEST_HOSTED_STATE.with(|s| s.borrow_mut().clear());
    let files: Vec<String> = std::fs::read_dir(&*dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    assert!(files.len() == 1 && !files[0].contains(':') && files[0].contains("stand-in"), "{files:?}: {}", app.status);
    let made = app.device_from_item(&BrowserItem::Plugin { id: stand_in::ID.into(), name: "Stand-In".into() }).expect(&app.status);
    assert_eq!((made.state.as_deref(), made.get("gain")), (Some(&b"my patch"[..]), Some(-7.0)));
    // a built-in device's, as before
    let mut echo = app.song.device("tempo_echo").unwrap();
    echo.set("feedback", 71.0);
    crate::library::save_default_preset(&echo).unwrap();
    assert!(dir.join("tempo_echo.acpreset").is_file());
    assert_eq!(app.device_from_item(&BrowserItem::Effect("tempo_echo")).unwrap().get("feedback"), Some(71.0));
    crate::library::TEST_DEFAULTS.with(|d| *d.borrow_mut() = None);
}

/// An older preset whose sample is on another computer isn't opened there, but keeps its path and
/// says so: Locate Missing Samples had nothing to look for (#1354).
#[test]
fn an_older_presets_network_sample_keeps_its_path() {
    let dir = TestDir::new("preset-1354");
    let far = r"\\nas-1354.invalid\samples\pluck.wav";
    let p = dir.join("Pluck.acpreset");
    std::fs::write(&p, serde_json::json!({"format": "ablecraft-preset", "version": 1, "name": "Pluck", "kind": "sampler", "params": [], "sample": far}).to_string()).unwrap();
    let mut app = App::for_tests();
    let item = BrowserItem::DevicePreset(p);
    let d = app.device_from_item(&item).expect(&app.status);
    let a = d.sample.expect("its sample's place");
    assert!(a.path == far && a.data.is_none());
    assert!(app.status.contains("pluck.wav"), "{}", app.status);
    // (on Windows, where a network path hands over the sign-in, it was refused, not tried; the list
    // is one for the program, and another test opening a Set meanwhile empties it: a few tries)
    let refused = (0..200).any(|_| app.device_from_item(&item).is_some() && crate::library::REFUSED.lock().unwrap().iter().any(|r| r == far));
    assert_eq!(refused, cfg!(windows));
}

/// A Scala tuning written before UTF-8, with an accent in its description, loads (#1352).
#[test]
fn an_old_tuning_with_an_accent_loads() {
    let dir = TestDir::new("scala-1352");
    let p = dir.join("old.scl");
    std::fs::write(&p, b"! old.scl\nTemp\xe9rament \xe9gal\n2\n600.0\n2/1\n").unwrap();
    let (name, cents) = crate::library::load_scala_scale(&p).unwrap();
    assert_eq!((name.as_str(), cents), ("Temp\u{e9}rament \u{e9}gal", vec![600.0, 1_200.0]));
}

/// Several Sets handed over by another launch: the first opens, and the others are said with it
/// (#1397).
#[test]
fn a_hand_over_of_several_sets_says_what_stayed_out() {
    let dir = TestDir::new("handed-1397");
    let sets: Vec<std::path::PathBuf> = ["one.ablecraft", "two.ablecraft"].map(|n| dir.join(n)).into();
    for s in &sets {
        std::fs::write(s, serde_json::to_string(&Song::empty()).unwrap()).unwrap();
    }
    let ctx = egui::Context::default();
    for (names, said) in [(&sets[..], true), (&sets[..1], false)] {
        let mut app = App::for_tests();
        app.open_handed([&[dir.join("notes.txt")], names].concat());
        let t0 = std::time::Instant::now();
        while app.path.as_ref() != Some(&sets[0]) && t0.elapsed().as_secs() < 30 {
            app.poll_opening(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(app.status.contains("one.ablecraft") && app.status.contains("two.ablecraft was not opened") == said, "{}", app.status);
    }
}

/// A file chosen after another Set was opened does nothing to it, though a device there has the same
/// id; in the Set that asked it is loaded, and a dialog that isn't for the Set answers whatever is
/// open (#1359).
#[test]
fn a_file_chosen_for_another_set_is_left_alone() {
    let dir = TestDir::new("dialog-1359");
    let wav = std::path::PathBuf::from(tone(&dir, "chosen1359.wav", 330.0));
    let ctx = egui::Context::default();
    let set = |kind: &str| {
        let mut s = Song::empty();
        let t = s.add_track(TrackKind::Midi, 0);
        let d = s.device(kind).unwrap();
        s.tracks[t].devices.push(d);
        s
    };
    for (k, (kind, other)) in [("sampler", true), ("sampler", false), ("multi_sampler", true), ("multi_sampler", false)].into_iter().enumerate() {
        let mut app = App::for_tests();
        // (one dialog a frame per place that asks: each round is a frame of its own)
        app.frame_count = 100 + k as u64;
        let path = wav.clone();
        app.dialogs.set_override(Some(Box::new(move |_| Answer::Paths(vec![path.clone()]))));
        app.song = set(kind);
        app.finish_edit();
        app.sel.set_track(TrackRef::Track(0));
        let uid = app.song.tracks[0].devices[0].uid;
        if kind == "sampler" {
            app.ask_device_sample(uid, &["wav"]);
        } else {
            // (the Multi Sampler's own button)
            let mut h = Harness::new(1_600.0, 700.0);
            let mut view = |ui: &mut egui::Ui| app.device_chain(ui);
            h.frame(vec![], &mut view);
            h.frame(vec![], &mut view);
            assert!(h.click_label("Add Sample...", &mut view), "the button");
        }
        app.ask_file_any_set(FileDialog::folder(), |app, _, _| app.prefs.places = vec!["chosen".into()]);
        if other {
            let p = dir.join("Other.ablecraft");
            std::fs::write(&p, serde_json::to_string(&set(kind)).unwrap()).unwrap();
            app.open_path_now(&p);
            assert_eq!(app.song.tracks[0].devices[0].uid, uid, "the same id in the other Set");
        }
        for _ in 0..3 {
            app.dialogs.show_pending(None::<&eframe::Frame>);
            app.file_dialog_answers(&ctx);
        }
        let d = &app.song.tracks[0].devices[0];
        assert_eq!((d.sample.is_some() || !d.zones.is_empty(), app.dirty), (!other, !other), "{kind}, another Set {other}: {}", app.status);
        assert_eq!(app.prefs.places, ["chosen"], "a choice that isn't for the Set");
    }
}

/// The app after opening a Live Set holding `inside`.
fn opened_set(dir: &std::path::Path, inside: &str) -> App {
    let p = dir.join("Whole.als");
    std::fs::write(&p, format!("<Ableton><LiveSet>{inside}</LiveSet></Ableton>")).unwrap();
    let mut app = App::for_tests();
    app.open_path_now(&p);
    assert!(app.status.starts_with("Opened"), "{}", app.status);
    app
}

/// A Live Set's one track (`kind`: MidiTrack or AudioTrack) with `clip` in its first slot, its mixer
/// holding `mixer` and its automation `envs`.
fn one_track(kind: &str, clip: &str, mixer: &str, envs: &str) -> String {
    format!(
        r#"<Tracks><{kind} Id="1"><Name><EffectiveName Value="T"/><UserName Value=""/></Name><AutomationEnvelopes><Envelopes>{envs}</Envelopes></AutomationEnvelopes>
        <DeviceChain><Mixer>{mixer}</Mixer><MainSequencer><ClipSlotList><ClipSlot Id="0"><ClipSlot><Value>{clip}</Value></ClipSlot></ClipSlot></ClipSlotList></MainSequencer></DeviceChain></{kind}></Tracks>"#
    )
}

/// A warped clip of a Live Set goes on after its last marker at the tempo of the last two - the
/// closing one Live writes 1/32 beat after the last pin - and before its first at that of the first
/// two; on the average of all it drifted (#1432).
#[test]
fn a_warped_clip_goes_on_at_its_last_tempo() {
    let dir = TestDir::new("als-1432");
    let wav = tone(&dir, "loop1432.wav", 200.0);
    let secs_at = |marks: &[(f64, f64)], beat: f64| {
        let marks: String = marks.iter().map(|(s, b)| format!(r#"<WarpMarker SecTime="{s}" BeatTime="{b}"/>"#)).collect();
        let clip = format!(
            r#"<AudioClip Id="0" Time="0"><Name Value="Loop"/><Loop><LoopStart Value="0"/><LoopEnd Value="16"/><StartRelative Value="0"/><LoopOn Value="true"/></Loop><IsWarped Value="true"/>{}<WarpMarkers>{marks}</WarpMarkers></AudioClip>"#,
            sample_ref(&wav)
        );
        let app = opened_set(&dir, &one_track("AudioTrack", &clip, "", ""));
        crate::model::audio_secs(app.song.tracks[0].slots[0].as_ref().unwrap(), beat, app.song.tempo)
    };
    // (the write-up's: 2.2 s for the first four beats, then 128 BPM)
    let tail = 0.03125 * 60.0 / 128.0;
    let marks = [(0.0, 0.0), (2.2, 4.0), (2.2 + tail, 4.03125)];
    for (beat, secs) in [(0.0, 0.0), (2.0, 1.1), (4.0, 2.2), (8.0, 2.2 + 4.0 * 60.0 / 128.0), (16.0, 2.2 + 12.0 * 60.0 / 128.0)] {
        assert!((secs_at(&marks, beat) - secs).abs() < 1e-6, "beat {beat}: {} s, not {secs}", secs_at(&marks, beat));
    }
    // a small step of tempo, each marker within 2 ms of the average: 100 to 100.05 BPM
    let slow = [(0.0, 0.0), (1.2, 2.0), (1.2 + 0.03125 * 60.0 / 100.05, 2.03125)];
    let at16 = 1.2 + 14.0 * 60.0 / 100.05;
    assert!((secs_at(&slow, 16.0) - at16).abs() < 1e-6, "{} not {at16}", secs_at(&slow, 16.0));
    // before the first marker (beat 4 at 3 s, 60 BPM up to beat 6): beat 0 is 4 s earlier
    let late = [(3.0, 4.0), (5.0, 6.0), (6.0, 8.0)];
    assert!((secs_at(&late, 0.0) + 1.0).abs() < 1e-6, "{}", secs_at(&late, 0.0));
    // a steady clip is as before: no pins, one tempo
    assert!((secs_at(&[(0.0, 0.0), (8.0, 16.0)], 13.0) - 6.5).abs() < 1e-9);
    // slower or faster than a clip's tempo goes, all along or after the last marker (#1527)
    for (marks, beat, secs) in [
        (vec![(0.0, 0.0), (24.0, 4.0)], 2.0, 12.0),
        (vec![(0.0, 0.0), (24.0, 4.0)], 16.0, 96.0),
        (vec![(0.0, 0.0), (1.0, 40.0)], 16.0, 0.4),
        (vec![(0.0, 0.0), (1.0, 40.0)], 4_000.0, 100.0),
        (vec![(0.0, 0.0), (2.0, 4.0), (26.0, 8.0)], 16.0, 74.0),
        (vec![(1.0, 2.0), (25.0, 6.0)], 16.0, 85.0),
    ] {
        assert!((secs_at(&marks, beat) - secs).abs() < 1e-6, "{marks:?}, beat {beat}: {} s, not {secs}", secs_at(&marks, beat));
    }
}

/// A Live Delay with one side synced and the other in ms plays both as long as there, and says what
/// changed: AbleCraft's has one Sync for both (#1528).
#[test]
fn a_delay_synced_on_one_side_keeps_both_times() {
    let dir = TestDir::new("als-1528");
    let delay = |sync_l: bool, sync_r: bool, link: bool| {
        let on = |b: bool| if b { "true" } else { "false" };
        let parts = [("SyncL", on(sync_l)), ("SyncR", on(sync_r)), ("SyncedSixteenthL", "1"), ("SyncedSixteenthR", "2"), ("TimeL", "0.4"), ("TimeR", "0.023"), ("Link", on(link))];
        format!("<Delay>{}</Delay>", parts.map(|(tag, v)| value(&format!("DelayLine_{tag}"), v)).concat())
    };
    // (at 120 BPM two sixteenths are 250 ms and three 375)
    for (l, r, link, want, sync, said) in [
        (true, false, false, (250.0, 23.0), 0.0, true),
        (false, true, false, (400.0, 375.0), 0.0, true),
        (true, true, false, (250.0, 375.0), 1.0, false),
        (false, false, false, (400.0, 23.0), 0.0, false),
        (true, false, true, (250.0, 250.0), 1.0, false),
        (false, true, true, (400.0, 400.0), 0.0, false),
    ] {
        let app = opened(&dir, &delay(l, r, link));
        let d = &app.song.tracks[0].devices[0];
        let got = crate::fx::echo_times(&d.params, 120.0, Default::default());
        assert!((got.0 - want.0).abs() < 0.1 && (got.1 - want.1).abs() < 0.1, "synced {l} {r}, link {link}: {got:?}, not {want:?}");
        assert_eq!((d.get("sync"), app.status.contains("one side synced")), (Some(sync), said), "synced {l} {r}, link {link}: {}", app.status);
    }
}

/// A Live rack's macros past the eighth, which AbleCraft's racks haven't got, are said when they move
/// something - also a rack's inside another; those that move nothing aren't (#1529).
#[test]
fn a_racks_far_macros_are_said() {
    let dir = TestDir::new("als-1529");
    let filter = |mac: u8, ch: u8| format!(r#"<AutoFilter><Cutoff><KeyMidi><Channel Value="{ch}"/><NoteOrController Value="{mac}"/></KeyMidi><Manual Value="60"/></Cutoff></AutoFilter>"#);
    let rack = |inside: &[&str]| set_rack("AudioEffectGroupDevice", &[set_chain("AudioEffectBranch", "Chain", inside, &mixer("1", "0", true), "")]).replacen("<Branches>", r#"<MacroControls.12><Manual Value="3"/></MacroControls.12><Branches>"#, 1);
    let said = |devs: &str| opened(&dir, devs).status;
    let far = "Macro 12 and what it moves";
    assert!(said(&rack(&[&filter(11, 16)])).contains(far));
    let s = said(&rack(&[&rack(&[&filter(11, 16)]), &filter(1, 16)]));
    assert_eq!(s.matches("and what it moves").count(), 1, "the inner rack's, once: {s}");
    assert!(s.contains(far), "{s}");
    // (Macro 8, and a pedal on another channel)
    for (mac, ch) in [(7, 16), (11, 1)] {
        assert!(!said(&rack(&[&filter(mac, ch)])).contains("what it moves"));
    }
    let (_, s) = dropped(&dir, "Rack.adg", &preset_rack("AudioEffectGroupDevice", &[preset_chain("AudioEffectBranch", "Chain", &[&filter(14, 16), &filter(9, 16)], &mixer("1", "0", true), "")]));
    assert!(s.contains("Macro 10, 15 and what it moves"), "{s}");
}

/// A short loop goes round its whole length in a Sampler with several samples, as in one with a single
/// sample: a frame short, one of 100 was 17 cents sharp (#1534).
#[test]
fn a_samplers_short_loop_is_in_tune() {
    let dir = TestDir::new("als-1534");
    // (a cycle of 480 Hz is 100 frames)
    let wav = tone(&dir, "short1534.wav", 480.0);
    let part = |lo: u8, hi: u8| {
        format!(
            r#"<MultiSamplePart><KeyRange><Min Value="{lo}"/><Max Value="{hi}"/></KeyRange><RootKey Value="60"/><Volume Value="1"/><SampleStart Value="0"/><SampleEnd Value="23999"/><SustainLoop><Start Value="1000"/><End Value="1099"/><Mode Value="1"/></SustainLoop>{}</MultiSamplePart>"#,
            sample_ref(&wav)
        )
    };
    let env = r#"<VolumeAndPan><Envelope><SustainLevel><Manual Value="1"/></SustainLevel></Envelope></VolumeAndPan>"#;
    for parts in [part(0, 127), format!("{}{}", part(0, 72), part(73, 127))] {
        let mut app = opened(&dir, &format!("<MultiSampler><Player><MultiSampleMap><SampleParts>{parts}</SampleParts></MultiSampleMap></Player>{env}</MultiSampler>"));
        let kind = app.song.tracks[0].devices[0].kind.clone();
        let mut c = Clip::midi("c", [0, 0, 0], 8.0);
        c.notes = vec![super::picks_tests::note(60, 0.0, 8.0)];
        app.song.tracks[0].arrangement = vec![ArrClip::new(0.0, 8.0, c)];
        let mut rt = crate::engine::Rt::new_offline(&app.song, 48_000.0);
        rt.back_to_arrangement();
        rt.play();
        let mut out: Vec<f32> = vec![];
        for _ in 0..120 {
            rt.render(512);
            out.extend(rt.out.iter().step_by(2));
        }
        let ups: Vec<usize> = (9_600..out.len()).filter(|&i| out[i - 1] < 0.0 && out[i] >= 0.0).collect();
        assert!(ups.len() > 100, "{kind}: silent");
        let period = (ups[ups.len() - 1] - ups[0]) as f64 / (ups.len() - 1) as f64;
        assert!((period - 100.0).abs() < 0.1, "{kind}: a cycle of {period} frames");
    }
}

/// A clip envelope drawn as one flat line comes in, from its one event far before the start or from
/// two equal ones: the clip played at full level (#1433). A track's flat automation, which says what
/// its fader does, stays out.
#[test]
fn a_flat_clip_envelope_is_heard() {
    let dir = TestDir::new("als-1433");
    let vol = r#"<Volume><Manual Value="1"/><AutomationTarget Id="77"/></Volume>"#;
    let env = |tag: &str, events: &str| format!(r#"<{tag} Id="0"><EnvelopeTarget><PointeeId Value="77"/></EnvelopeTarget><Automation><Events>{events}</Events></Automation></{tag}>"#);
    let one = r#"<FloatEvent Id="0" Time="-63072000" Value="0.5"/>"#;
    let two = r#"<FloatEvent Id="0" Time="-63072000" Value="0.5"/><FloatEvent Id="1" Time="0" Value="0.5"/>"#;
    let mut peaks = vec![];
    for events in ["", one, two] {
        let own = if events.is_empty() { String::new() } else { env("ClipEnvelope", events) };
        let clip = format!(
            r#"<AudioClip Id="0" Time="0"><Name Value="Loop"/><Loop><LoopStart Value="0"/><LoopEnd Value="0.5"/><StartRelative Value="0"/><LoopOn Value="false"/></Loop><IsWarped Value="false"/>{}<Envelopes><Envelopes>{own}</Envelopes></Envelopes></AudioClip>"#,
            sample_ref(&tone(&dir, "loop1433.wav", 200.0))
        );
        let app = opened_set(&dir, &one_track("AudioTrack", &clip, vol, &env("AutomationEnvelope", one)));
        let t = &app.song.tracks[0];
        assert!(t.auto.is_empty(), "the track's flat automation: {:?}", t.auto);
        let mut rt = crate::engine::Rt::new_offline(&app.song, 48_000.0);
        rt.play();
        rt.launch(t.uid, 0);
        rt.render(12_000);
        peaks.push(rt.out.iter().fold(0.0f32, louder));
    }
    assert!(peaks[0] > 0.1, "{peaks:?}");
    for p in &peaks[1..] {
        assert!((p / peaks[0] - 0.5).abs() < 0.02, "half as loud: {peaks:?}");
    }
}

/// A Simpler of a Live Set plays the part of its sample it is set to, at its pitch, on its keys and
/// velocities, and loops where the file says; a Sampler with several samples is transposed too, and
/// a drum pad is tuned, its crop said (#1434).
#[test]
fn a_simpler_keeps_its_crop_loop_and_pitch() {
    let dir = TestDir::new("als-1434");
    // (24,000 frames)
    let wav = tone(&dir, "long1434.wav", 440.0);
    let pitch = r#"<Pitch><TransposeKey><Manual Value="-12"/></TransposeKey><TransposeFine><Manual Value="10"/></TransposeFine></Pitch>"#;
    let part = |root: u8, more: &str| {
        format!(
            r#"<MultiSamplePart><KeyRange><Min Value="24"/><Max Value="96"/></KeyRange><VelocityRange><Min Value="10"/><Max Value="100"/></VelocityRange><RootKey Value="{root}"/><Detune Value="5"/><Volume Value="0.5011872"/>{more}{}</MultiSamplePart>"#,
            sample_ref(&wav)
        )
    };
    let crop = r#"<SampleStart Value="6000"/><SampleEnd Value="17999"/><SustainLoop><Start Value="12000"/><End Value="17999"/><Mode Value="1"/></SustainLoop>"#;
    let whole = r#"<SampleStart Value="0"/><SampleEnd Value="23999"/><SustainLoop><Start Value="0"/><End Value="23999"/><Mode Value="0"/></SustainLoop>"#;
    let simpler = |tag: &str, parts: &str| format!("<{tag}><Player><MultiSampleMap><SampleParts>{parts}</SampleParts></MultiSampleMap></Player>{pitch}</{tag}>");
    let app = opened(&dir, &format!("{}{}{}", simpler("OriginalSimpler", &part(60, crop)), simpler("MultiSampler", &part(60, whole)), simpler("MultiSampler", &format!("{}{}", part(60, whole), part(72, crop)))));
    let devs = &app.song.tracks[0].devices;
    let got = |d: &Device, ids: &[&str]| ids.iter().map(|id| d.get(id).unwrap_or(f32::NAN)).collect::<Vec<_>>();
    let ids = ["transpose", "fine_tune", "key_low", "key_high", "vel_low", "vel_high", "root_note"];
    assert_eq!(got(&devs[0], &ids), [-12.0, 15.0, 24.0, 96.0, 10.0, 100.0, 60.0]);
    assert!((devs[0].get("level").unwrap() + 6.0).abs() < 0.05);
    let parts = ["start", "end", "loop_mode", "loop_start", "loop_end"];
    let near = got(&devs[0], &parts).iter().map(|v| (v * 100.0).round() / 100.0).collect::<Vec<_>>();
    assert_eq!(near, [25.0, 75.0, 1.0, 50.0, 75.0]);
    // (one with the whole of its sample: nothing cropped, no loop)
    assert_eq!(got(&devs[1], &parts), [0.0, 100.0, 0.0, 0.0, 100.0]);
    assert_eq!(got(&devs[1], &ids[..2]), [-12.0, 15.0]);
    // several samples: the device's semitones on its own control, each zone the sample's cents and the
    // device's (the semitones on both were two octaves for one - #1769)
    assert_eq!(devs[2].kind, "multi_sampler");
    assert_eq!(devs[2].get("transpose"), Some(-12.0));
    assert_eq!(devs[2].zones.iter().map(|z| z.tune.round()).collect::<Vec<_>>(), [15.0, 15.0]);
    // on a drum pad: its tuning, and what a pad can't do is said
    let note = |n: u8| format!(r#"<BranchInfo><ReceivingNote Value="{}"/><SendingNote Value="60"/></BranchInfo>"#, 128 - n);
    let rack = set_rack(
        "DrumGroupDevice",
        &[
            set_chain("DrumBranch", "Kick", &[&simpler("OriginalSimpler", &part(60, crop))], &mixer("1", "0", true), &note(36)),
            set_chain("DrumBranch", "Clap", &[&simpler("OriginalSimpler", &part(72, whole))], &mixer("1", "0", true), &note(39)),
        ],
    );
    let app = opened(&dir, &rack);
    let kit = &app.song.tracks[0].devices[0];
    assert!((kit.pad_mix[36].tune + 11.85).abs() < 1e-3 && (kit.pad_mix[39].tune + 23.85).abs() < 1e-3, "{} {}", kit.pad_mix[36].tune, kit.pad_mix[39].tune);
    assert!(app.status.contains("start, end and loop (on the drum pad Kick)") && !app.status.contains("drum pad Clap"), "{}", app.status);
}

/// Two layers on one pad of a Live drum rack: the first plays, the second is said to be left out -
/// it went to the first empty pad, whose note then played a sound it never had (#1436).
#[test]
fn a_pads_second_layer_goes_to_no_other_pad() {
    let dir = TestDir::new("als-1436");
    let simpler = |name: &str| format!("<OriginalSimpler>{}</OriginalSimpler>", sample_ref(&tone(&dir, name, 300.0)));
    let note = r#"<BranchInfo><ReceivingNote Value="90"/></BranchInfo>"#;
    let chain = |name: &str, devs: &[&str], gain: &str| set_chain("DrumBranch", name, devs, &mixer(gain, "0", true), note);
    let (body, noise) = (simpler("body1436.wav"), simpler("noise1436.wav"));
    // (a synth layered first: the pad is the sampled chain's, whose level it has)
    let rack = set_rack("DrumGroupDevice", &[chain("Tone", &["<Operator/>"], "0.1"), chain("Snare Body", &[&body, "<Reverb/>"], "0.5011872"), chain("Snare Noise", &[&noise, "<Chorus2/>"], "1")]);
    let app = opened(&dir, &rack);
    let set = (app.song.tracks[0].devices.first().cloned(), app.status.clone());
    for (kit, status) in [set, dropped(&dir, "Kit.adg", &rack)] {
        let kit = kit.filter(|d| d.kind == "drum_kit").expect("a kit");
        let on: Vec<(usize, &str)> = kit.pads.iter().enumerate().filter_map(|(i, p)| Some((i, p.as_ref()?.path.rsplit(['/', '\\']).next().unwrap()))).collect();
        assert_eq!(on, [(38, "body1436.wav")]);
        assert!((kit.pad_mix[38].vol + 6.0).abs() < 0.05, "{}", kit.pad_mix[38].vol);
        assert_eq!(kit.chains.iter().flat_map(|c| &c.devices).map(|d| d.kind.as_str()).collect::<Vec<_>>(), ["room_reverb"], "only its own effects");
        for said in ["Snare Noise (another layer on the drum pad Snare Body)", "Tone (another layer on the drum pad Snare Body)"] {
            assert!(status.contains(said), "{status}");
        }
    }
}

/// The scenes' own tempos and time signatures (#1437) and the time signature changes along the
/// arrangement (#1438) come in from a Live Set; those switched off don't.
#[test]
fn a_live_sets_scenes_and_bars_come_in() {
    let dir = TestDir::new("als-1437");
    let scene = |name: &str, tempo: &str, t_on: bool, sig: u32, s_on: bool| {
        format!(r#"<Scene Id="0"><Name Value="{name}"/><Tempo Value="{tempo}"/><IsTempoEnabled Value="{t_on}"/><TimeSignatureId Value="{sig}"/><IsTimeSignatureEnabled Value="{s_on}"/></Scene>"#)
    };
    let scenes = [scene("", "120", false, 201, false), scene("Slow", "90", true, 200, false), scene("Fast", "140.5", true, 302, true), scene("Huge", "99999", true, 201, false)].concat();
    let events = r#"<EnumEvent Id="0" Time="-63072000" Value="201"/><EnumEvent Id="1" Time="64" Value="200"/><EnumEvent Id="2" Time="76" Value="201"/><EnumEvent Id="3" Time="92" Value="201"/>"#;
    let main = format!(
        r#"<MainTrack><AutomationEnvelopes><Envelopes><AutomationEnvelope Id="0"><EnvelopeTarget><PointeeId Value="9"/></EnvelopeTarget><Automation><Events><FloatEvent Id="0" Time="-63072000" Value="1"/></Events></Automation></AutomationEnvelope><AutomationEnvelope Id="1"><EnvelopeTarget><PointeeId Value="10"/></EnvelopeTarget><Automation><Events>{events}</Events></Automation></AutomationEnvelope></Envelopes></AutomationEnvelopes>
        <DeviceChain><Mixer><Tempo><Manual Value="120"/><AutomationTarget Id="8"/></Tempo><TimeSignature><Manual Value="302"/><AutomationTarget Id="10"/></TimeSignature></Mixer></DeviceChain></MainTrack>"#
    );
    let mut app = opened_set(&dir, &format!("{}{main}<Scenes>{scenes}</Scenes>", one_track("MidiTrack", "", "", "")));
    let got: Vec<_> = app.song.scenes.iter().map(|s| (s.name.as_str(), s.tempo, s.sig)).collect();
    assert_eq!(got, [("1", None, None), ("Slow", Some(90.0), None), ("Fast", Some(140.5), Some((6, 8))), ("Huge", Some(crate::model::clamp_tempo(99_999.0)), None)]);
    app.launch_scene(1);
    assert_eq!(app.song.tempo, 90.0, "launched, the scene sets its tempo");
    // 4/4 up to beat 64, four bars of 3/4, 4/4 again (the last event changes nothing)
    assert_eq!((app.song.sig_num, app.song.sig_den), (4, 4));
    let changes: Vec<_> = app.song.sig_changes.iter().map(|c| (c.beat, c.num, c.den)).collect();
    assert_eq!(changes, [(64.0, 3, 4), (76.0, 4, 4)]);
    assert_eq!(app.song.bar_info(77.0).0, 20, "16 bars, 4 of 3/4: beat 77 is in the 21st");
}

/// A Live Set's tempo-synced Delay keeps its note lengths: each of the file's eight, and a 5/16,
/// which AbleCraft's list doesn't have, as long in ms (#1439).
#[test]
fn a_synced_delay_keeps_its_times() {
    let dir = TestDir::new("als-1439");
    let delay = |l: usize, r: usize, link: bool| {
        format!(
            "<Delay>{}{}{}{}</Delay>",
            value("DelayLine_SyncL", "true"),
            value("DelayLine_SyncedSixteenthL", &l.to_string()),
            value("DelayLine_SyncedSixteenthR", &r.to_string()),
            value("DelayLine_Link", if link { "true" } else { "false" })
        )
    };
    let sixteenths = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 16.0];
    let pairs: Vec<(usize, usize, bool)> = (0..8).map(|k| (k, 7 - k, false)).chain([(1, 4, true)]).collect();
    let app = opened(&dir, &pairs.iter().map(|&(l, r, link)| delay(l, r, link)).collect::<String>());
    for (d, &(l, r, link)) in app.song.tracks[0].devices.iter().zip(&pairs) {
        // (at the Set's 120 BPM a sixteenth is 125 ms)
        let (ms_l, ms_r) = crate::fx::echo_times(&d.params, 120.0, Default::default());
        assert!((ms_l - sixteenths[l] * 125.0).abs() < 0.01 && (ms_r - sixteenths[if link { l } else { r }] * 125.0).abs() < 0.01, "{l} {r}: {ms_l} {ms_r}");
        assert_eq!(d.get("sync"), Some(if !link && (l == 4 || r == 4) { 0.0 } else { 1.0 }), "{l} {r}");
    }
    assert!(app.status.contains("synced 5/16 time"), "{}", app.status);
}

/// A Set's sample from a library that moved is found by the longest end of its old path that is
/// there, however deep that path was - not another file of its name (#1435).
#[test]
fn a_moved_librarys_own_sample_is_found() {
    let dir = TestDir::new("als-1435");
    let place = dir.join("User Library");
    // (wrong ones on both sides of it, whichever is met first when the folder is searched for the name)
    for d in ["A", "Z", "ZZ"] {
        std::fs::create_dir_all(place.join("Samples").join("Drums").join(d)).unwrap();
        tone(&place.join("Samples").join("Drums").join(d), "Kick1435.wav", if d == "Z" { 900.0 } else { 100.0 });
    }
    for old in ["C:/Users/me/Documents/Music/Ableton/User Library", "/home/me", &format!("C:/{}User Library", "deep/".repeat(40))] {
        let gone = Some(format!("{old}/Samples/Drums/Z/Kick1435.wav"));
        let got = crate::library::locate_sample(&gone, &None, &dir, std::slice::from_ref(&place)).expect("found");
        assert_eq!(got, place.join("Samples").join("Drums").join("Z").join("Kick1435.wav"), "{old}");
    }
    // through opening the Set, with the library's folder beside it
    let simpler = format!("<OriginalSimpler>{}</OriginalSimpler>", sample_ref("C:/a/b/c/d/e/f/g/User Library/Samples/Drums/Z/Kick1435.wav"));
    let xml = one_track("MidiTrack", "", "", "").replace("</DeviceChain>", &format!("<DeviceChain><Devices>{simpler}</Devices></DeviceChain></DeviceChain>"));
    let (song, notes) = crate::als::parse_als(&format!("<Ableton><LiveSet>{xml}</LiveSet></Ableton>"), &dir, &[place]).unwrap();
    assert!(notes.missing_samples.is_empty(), "{:?}", notes.missing_samples);
    let path = song.tracks[0].devices[0].sample.as_ref().unwrap().path.replace('\\', "/");
    assert!(path.ends_with("Drums/Z/Kick1435.wav"), "{path}");
}

/// An SFZ made on Windows names its samples and `#include`s in another letter case than its files
/// have: on Linux it loaded silent, or not at all (#1440).
#[test]
fn an_sfz_in_another_letter_case_loads() {
    let dir = TestDir::new("sfz-1440");
    let parts = dir.join("samples").join("soft");
    std::fs::create_dir_all(&parts).unwrap();
    std::fs::create_dir_all(dir.join("maps")).unwrap();
    tone(&parts, "piano_c4.wav", 261.0);
    tone(&dir, "exact.wav", 300.0);
    std::fs::write(dir.join("maps").join("high.sfz"), "<region> sample=SAMPLES\\soft\\PIANO_C4.wav lokey=72 hikey=84 pitch_keycenter=60\n").unwrap();
    std::fs::write(dir.join("Keys.sfz"), "<region> sample=Samples\\Soft\\Piano_C4.WAV lokey=0 hikey=71 pitch_keycenter=60\n<region> sample=exact.wav lokey=85 hikey=90\n<region> sample=Samples\\none.wav lokey=91 hikey=92\n#include \"Maps/High.SFZ\"\n").unwrap();
    let mut app = App::for_tests();
    app.status.clear();
    let d = app.device_from_item(&BrowserItem::Kit(dir.join("Keys.sfz"))).expect(&app.status);
    let got: Vec<_> = d.zones.iter().map(|z| (z.key_lo, z.sample.data.is_some())).collect();
    assert_eq!(got, [(0, true), (85, true), (91, false), (72, true)], "{}", app.status);
    assert_eq!(app.status, "Keys: 1 of its samples weren't found (Samples/none.wav)");
    // (never out of the instrument's folder by another name of it, and only the names there are)
    let mut any = crate::files::AnyCase::default();
    let found = any.find(&dir, std::path::Path::new("SAMPLES/Soft/Piano_C4.wav"));
    assert!(found.is_file(), "{}", found.display());
    assert_eq!(any.find(&dir, std::path::Path::new("samples/other.wav")), dir.join("samples/other.wav"));
}

/// A SoundFont with more than one preset says which it loaded, not that a sample is missing (#1442);
/// an SFZ says both what is missing and what it couldn't include, each as it is.
#[test]
fn a_soundfonts_note_is_no_missing_sample() {
    use craft_sf2::fixture::{Sample, range};
    let dir = TestDir::new("sf2-1442");
    let mut bytes = craft_sf2::fixture::build(&[Sample { data: vec![8_000; 4_000], rate: 44_100, pitch: 60, gens: vec![(43, range(0, 127))] }], &[], 2);
    // (the builder makes one preset of two zones: a second header gives the last zone to another)
    let at = bytes.windows(4).position(|w| w == b"phdr").unwrap();
    let mut second = bytes[at + 8..at + 8 + 38].to_vec();
    second[..7].copy_from_slice(b"Second\0");
    second[20] = 6;
    second[24] = 1;
    for size in [4, at - 8, at + 4] {
        let n = u32::from_le_bytes(bytes[size..size + 4].try_into().unwrap()) + 38;
        bytes[size..size + 4].copy_from_slice(&n.to_le_bytes());
    }
    bytes.splice(at + 8 + 38..at + 8 + 38, second);
    let p = dir.join("GM.sf2");
    std::fs::write(&p, &bytes).unwrap();
    let mut app = App::for_tests();
    let mut dropped = |p: std::path::PathBuf| {
        app.status.clear();
        let d = app.device_from_item(&BrowserItem::Kit(p)).expect(&app.status);
        (d.zones.len(), app.status.clone())
    };
    let (zones, said) = dropped(p);
    assert_eq!(zones, 1);
    assert!(said.contains("has 2 presets; its first, Test, was loaded") && !said.contains("found"), "{said}");
    tone(&dir, "low.wav", 100.0);
    std::fs::write(dir.join("Keys.sfz"), "<region> sample=low.wav lokey=0 hikey=59\n<region> sample=high.wav lokey=60 hikey=127\n#include \"gone.sfz\"\n").unwrap();
    let (zones, said) = dropped(dir.join("Keys.sfz"));
    assert_eq!((zones, said.as_str()), (2, "Keys: 1 of its samples weren't found (high.wav); gone.sfz (an #include that couldn't be read)"));
}

/// A Sampler part over `keys` with sample `path` and `more` settings.
fn layer(path: &str, keys: (u8, u8), more: &str) -> String {
    format!(r#"<MultiSamplePart><KeyRange><Min Value="{}"/><Max Value="{}"/></KeyRange><RootKey Value="60"/><Volume Value="1"/><SampleStart Value="0"/><SampleEnd Value="23999"/>{more}{}</MultiSamplePart>"#, keys.0, keys.1, sample_ref(path))
}

/// A Sampler with `parts` and `more` settings.
fn sampler_of(parts: &[String], more: &str) -> String {
    format!("<MultiSampler><Player><MultiSampleMap><SampleParts>{}</SampleParts></MultiSampleMap></Player>{more}</MultiSampler>", parts.concat())
}

/// Of a Sampler's layers only those its sample selector is on come in, and the others are said: they
/// all played at once on every note (#1590). Layers over the whole selector all stay.
#[test]
fn a_samplers_selector_picks_its_layers() {
    let dir = TestDir::new("als-1590");
    let wavs: Vec<String> = (0..3).map(|k| tone(&dir, &format!("layer{k}.wav"), 200.0 + 100.0 * k as f32)).collect();
    let on = |lo: u8, hi: u8| format!(r#"<SelectorRange><Min Value="{lo}"/><Max Value="{hi}"/></SelectorRange>"#);
    let parts = [layer(&wavs[0], (0, 127), &on(0, 15)), layer(&wavs[1], (0, 127), &on(16, 31)), layer(&wavs[2], (0, 127), &on(0, 127))];
    let playing = |app: &App| -> Vec<String> {
        let d = &app.song.tracks[0].devices[0];
        let all = d.zones.iter().map(|z| &z.sample).chain(&d.sample);
        all.map(|a| a.path.rsplit('/').next().unwrap().to_string()).collect()
    };
    for (selector, want) in [(String::new(), ["layer0.wav", "layer2.wav"]), (value("SampleSelector", "20"), ["layer1.wav", "layer2.wav"])] {
        let app = opened(&dir, &sampler_of(&parts, &selector));
        assert_eq!(playing(&app), want);
        assert!(app.status.contains("1 sample layer of a Sampler its sample selector isn't on"), "{}", app.status);
    }
    // (one left: a Sampler with its one sample)
    let app = opened(&dir, &sampler_of(&parts[..2], ""));
    assert_eq!((app.song.tracks[0].devices[0].kind.as_str(), playing(&app)), ("sampler", vec!["layer0.wav".to_string()]));
    for parts in [vec![layer(&wavs[0], (0, 59), &on(0, 127)), layer(&wavs[1], (60, 127), "")], vec![layer(&wavs[0], (0, 59), &on(40, 50)), layer(&wavs[1], (60, 127), &on(60, 70))]] {
        let app = opened(&dir, &sampler_of(&parts, ""));
        assert!(playing(&app).len() == 2 && !app.status.contains("selector"), "{}", app.status);
    }
}

/// What a Simpler or Sampler does that AbleCraft's hasn't got is said: Slice mode, on a track and on a
/// drum pad (#1594), and a back-and-forth loop among several samples (#1595).
#[test]
fn a_samplers_lost_modes_are_said() {
    let dir = TestDir::new("als-1594");
    let wav = tone(&dir, "break1594.wav", 200.0);
    let simpler = |mode: u8| format!(r#"<OriginalSimpler>{}<Globals><PlaybackMode Value="{mode}"/></Globals></OriginalSimpler>"#, layer(&wav, (0, 127), ""));
    let on_pad = |devs: &str| set_rack("DrumGroupDevice", &[set_chain("DrumBranch", "Break", &[devs], &mixer("1", "0", true), r#"<BranchInfo><ReceivingNote Value="92"/></BranchInfo>"#)]);
    for mode in 0..3 {
        for (devs, place) in [(simpler(mode), ""), (on_pad(&simpler(mode)), "(on the drum pad Break)")] {
            let said = opened(&dir, &devs).status;
            assert_eq!(said.contains("Slice mode"), mode == 2, "mode {mode}: {said}");
            assert!(mode != 2 || said.contains(place), "{said}");
        }
    }
    let looped = |mode: u8| format!(r#"<SustainLoop><Start Value="100"/><End Value="9000"/><Mode Value="{mode}"/></SustainLoop>"#);
    for (modes, says) in [([2, 2], Some("the back-and-forth loop of 2 samples")), ([1, 2], Some("the back-and-forth loop of 1 sample ")), ([1, 0], None)] {
        let app = opened(&dir, &sampler_of(&[layer(&wav, (0, 59), &looped(modes[0])), layer(&wav, (60, 127), &looped(modes[1]))], ""));
        assert_eq!(app.song.tracks[0].devices[0].zones.len(), 2);
        match says {
            Some(s) => assert!(app.status.contains(s), "{}", app.status),
            None => assert!(!app.status.contains("back-and-forth"), "{}", app.status),
        }
    }
}

/// The macros of a Live Drum Rack, which a Drum Kit hasn't got, are said when they move something on a
/// pad, from a Set and from a preset; those of a rack inside a pad are that rack's (#1596).
#[test]
fn a_drum_racks_macros_are_said() {
    let dir = TestDir::new("als-1596");
    let filter = |mac: u8, ch: u8| format!(r#"<AutoFilter><Cutoff><KeyMidi><Channel Value="{ch}"/><NoteOrController Value="{mac}"/></KeyMidi><Manual Value="60"/></Cutoff></AutoFilter>"#);
    let note = |n: u8| format!(r#"<BranchInfo><ReceivingNote Value="{}"/></BranchInfo>"#, 128 - n);
    let mix = mixer("1", "0", true);
    let (a, b, pedal) = (filter(0, 16), filter(2, 16), filter(5, 1));
    let inner = set_rack("AudioEffectGroupDevice", &[set_chain("AudioEffectBranch", "Inside", &[&filter(6, 16)], &mix, "")]);
    let chains = |f: fn(&str, &str, &[&str], &str, &str) -> String| [f("DrumBranch", "Kick", &["<OriginalSimpler/>", &a], &mix, &note(36)), f("DrumBranch", "Snare", &["<OriginalSimpler/>", &b, &pedal], &mix, &note(38))];
    let says = "a Drum Rack's Macro 1, 3 and what it moves";
    let said = opened(&dir, &set_rack("DrumGroupDevice", &chains(set_chain))).status;
    assert!(said.contains(says), "{said}");
    let (_, said) = dropped(&dir, "Kit.adg", &preset_rack("DrumGroupDevice", &chains(preset_chain)));
    assert!(said.contains(says), "{said}");
    let said = opened(&dir, &set_rack("DrumGroupDevice", &[set_chain("DrumBranch", "Kick", &["<OriginalSimpler/>", &inner, &pedal], &mix, &note(36))])).status;
    assert!(!said.contains("Drum Rack's Macro"), "{said}");
}

/// The level and pan set in a drum pad's Simpler, and in its sample, are the pad's, on top of its chain's;
/// its envelope and filter are said when they do something (#1770).
#[test]
fn a_drum_pad_is_as_loud_as_its_simpler() {
    let dir = TestDir::new("als-1770");
    let wav = tone(&dir, "pad1770.wav", 440.0);
    let simpler = |vol: &str, part: &str, more: &str| {
        format!(
            r#"<OriginalSimpler><Player><MultiSampleMap><SampleParts><MultiSamplePart><RootKey Value="60"/>{part}{}</MultiSamplePart></SampleParts></MultiSampleMap></Player><VolumeAndPan>{}{more}</VolumeAndPan></OriginalSimpler>"#,
            sample_ref(&wav),
            value("Volume", vol)
        )
    };
    let note = |n: u8| format!(r#"<BranchInfo><ReceivingNote Value="{}"/><SendingNote Value="60"/></BranchInfo>"#, 128 - n);
    let env = |attack: &str, sustain: &str| format!("<Envelope>{}{}</Envelope>", value("AttackTime", attack), value("SustainLevel", sustain));
    let rack = set_rack(
        "DrumGroupDevice",
        &[
            set_chain("DrumBranch", "Kick", &[&simpler("0", "", &env("0.1", "1"))], &mixer("1", "0", true), &note(36)),
            set_chain("DrumBranch", "Hat", &[&simpler("-18", r#"<Volume Value="0.5011872"/><Panorama Value="0.25"/>"#, &env("0.1", "0.2"))], &mixer("0.5011872", "0.5", true), &note(42)),
            set_chain("DrumBranch", "Off", &[&simpler("12", "", "")], &mixer("0", "0", true), &note(43)),
        ],
    );
    let app = opened(&dir, &rack);
    let kit = &app.song.tracks[0].devices[0];
    let mix = |n: u8| kit.pad_mix[(n - crate::fx::KIT_BASE_NOTE) as usize];
    assert_eq!((mix(36).vol, mix(36).pan), (0.0, 0.0));
    assert!((mix(42).vol + 30.0).abs() < 0.05 && (mix(42).pan - 0.75).abs() < 1e-3, "{:?}", mix(42));
    assert_eq!(mix(43).vol, -70.0, "a chain turned all the way down stays silent");
    let said = app.toast.as_ref().map(|t| t.0.clone()).unwrap_or_default();
    assert!(said.contains("a sampler's volume envelope (on the drum pad Hat)") && !said.contains("drum pad Kick"), "{said}");
}

/// What a Live Set has that AbleCraft can't take over is said as it opens, once each: follow actions, launch
/// velocity and grooves (#1771), crossfader sides (#1772), a Drum Rack's returns (#1773), Drum Sampler's
/// settings (#1774), automation of other controls and its curves (#1775). One without them says nothing.
#[test]
fn what_a_live_set_loses_is_said() {
    let event = |t: f64, v: f64, more: &str| format!(r#"<FloatEvent Time="{t}" Value="{v}"{more}/>"#);
    let lane = |id: u32, events: &str| format!(r#"<AutomationEnvelope><EnvelopeTarget><PointeeId Value="{id}"/></EnvelopeTarget><Automation><Events>{events}</Events></Automation></AutomationEnvelope>"#);
    let set = |full: bool| {
        let pick = |a: &str, b: &str| if full { a.to_string() } else { b.to_string() };
        let clip = |follow: &str, velocity: &str, groove: &str| format!(r#"<MidiClip Time="0"><CurrentEnd Value="4"/><Loop><LoopStart Value="0"/><LoopEnd Value="4"/></Loop><FollowAction>{follow}</FollowAction><VelocityAmount Value="{velocity}"/><GrooveSettings><GrooveId Value="{groove}"/></GrooveSettings></MidiClip>"#);
        // (switched on; switched off; an older file's, which has no switch, doing something and doing nothing)
        let on = r#"<FollowActionA Value="4"/><FollowChanceA Value="100"/><FollowActionEnabled Value="true"/>"#;
        let off = r#"<FollowActionA Value="4"/><FollowChanceA Value="100"/><FollowActionEnabled Value="false"/>"#;
        let old = r#"<FollowActionA Value="4"/><FollowChanceA Value="1"/>"#;
        let none = r#"<FollowActionA Value="0"/><FollowChanceA Value="1"/>"#;
        let clips: String = [
            clip(&pick(on, off), &pick("0.5", "0"), &pick("3", "-1")),
            clip(&pick(old, none), "0", "-1"),
            clip(off, "0", "-1"),
        ]
        .iter()
        .map(|c| format!("<ClipSlot><ClipSlot><Value>{c}</Value></ClipSlot></ClipSlot>"))
        .collect();
        // (the volume's lane is read, the activator's isn't; one that only says the setting isn't counted)
        let lanes = format!(
            "{}{}{}",
            lane(11, &format!("{}{}", event(0.0, 1.0, &pick(r#" CurveControl1X="0.3" CurveControl1Y="0.9""#, "")), event(8.0, 0.1, ""))),
            pick(&lane(12, &format!("{}{}", event(0.0, 1.0, ""), event(8.0, 0.0, ""))), ""),
            lane(13, &event(-63072000.0, 1.0, "")),
        );
        let (side, returns, cell) = (pick("0", "1"), pick("<ReturnBranches><ReturnBranch/></ReturnBranches>", "<ReturnBranches/>"), pick("DrumCell", "OriginalSimpler"));
        format!(
            r#"<Ableton><LiveSet><Tracks><MidiTrack Id="1"><Name><EffectiveName Value="A"/></Name><AutomationEnvelopes><Envelopes>{lanes}</Envelopes></AutomationEnvelopes>
            <DeviceChain><Mixer><Volume><Manual Value="1"/><AutomationTarget Id="11"/></Volume><CrossFadeState Value="{side}"/></Mixer><MainSequencer><ClipSlotList>{clips}</ClipSlotList></MainSequencer>
            <DeviceChain><Devices><DrumGroupDevice><Branches><DrumBranch><Name><EffectiveName Value="Tom"/></Name><DeviceChain><MidiToAudioDeviceChain><Devices><{cell}/></Devices></MidiToAudioDeviceChain></DeviceChain><BranchInfo><ReceivingNote Value="90"/></BranchInfo></DrumBranch></Branches>{returns}</DrumGroupDevice></Devices></DeviceChain></DeviceChain></MidiTrack></Tracks>
            <MainTrack><AutomationEnvelopes><Envelopes>{}</Envelopes></AutomationEnvelopes><DeviceChain><Mixer><TimeSignature><Manual Value="201"/><AutomationTarget Id="21"/></TimeSignature></Mixer></DeviceChain></MainTrack></LiveSet></Ableton>"#,
            lane(21, r#"<EnumEvent Time="0" Value="201"/><EnumEvent Time="8" Value="200"/>"#)
        )
    };
    let read = |full: bool| crate::als::parse_als_with(&set(full), std::path::Path::new("."), &[], false).unwrap();
    let (song, notes) = read(true);
    assert_eq!(song.tracks[0].slots.iter().flatten().count(), 3);
    assert_eq!(song.tracks[0].auto.len(), 1);
    let said = notes.left_out();
    for what in [
        "the follow actions of 2 clips",
        "the launch velocity amount of 1 clip",
        "the groove of 1 clip",
        "the crossfader side of 1 track",
        "1 return chain inside a Drum Rack",
        "of Drum Sampler on 1 drum pad",
        "the automation of 1 control AbleCraft hasn't",
        "the curves of 1 automation lane",
    ] {
        assert!(said.contains(what), "{what}: {said}");
    }
    assert_eq!(read(false).1.left_out(), "");
}

/// A sample that isn't there is counted once, however many clips play it, in a Set and in a preset (#1784).
#[test]
fn a_missing_sample_is_counted_once() {
    let dir = TestDir::new("als-1784");
    let clip = |file: &str| format!(r#"<AudioClip Time="0"><Loop><LoopEnd Value="4"/></Loop>{}</AudioClip>"#, sample_ref(&format!("{}/{file}", dir.to_string_lossy().replace('\\', "/"))));
    let clips: String = (0..40).map(|k| format!("<ClipSlot><ClipSlot><Value>{}</Value></ClipSlot></ClipSlot>", clip(if k == 20 { "b.wav" } else { "loop.wav" }))).collect();
    let set = format!(r#"<Ableton><LiveSet><Tracks><AudioTrack Id="1"><DeviceChain><MainSequencer><ClipSlotList>{clips}</ClipSlotList></MainSequencer></DeviceChain></AudioTrack></Tracks></LiveSet></Ableton>"#);
    let (song, notes) = crate::als::parse_als(&set, &dir, &[]).unwrap();
    assert_eq!(song.tracks[0].slots.iter().flatten().count(), 40);
    assert!(notes.left_out().contains("2 sample(s) not found (first: loop.wav"), "{}", notes.left_out());
    let chain = |name: &str| set_chain("InstrumentBranch", name, &["<Tunerish/>", &format!("<OriginalSimpler><Player><MultiSampleMap><SampleParts><MultiSamplePart>{}</MultiSamplePart></SampleParts></MultiSampleMap></Player></OriginalSimpler>", sample_ref("C:/no/where1784.wav"))], "", "");
    let preset = format!("<Ableton>{}</Ableton>", set_rack("InstrumentGroupDevice", &[chain("a"), chain("b")]));
    let (d, notes) = crate::als::parse_preset_device(&preset, &dir, &[], true, &mut Song::empty()).unwrap();
    assert!(d.is_some_and(|d| d.chains.len() == 2));
    assert_eq!((notes.missing_samples.len(), notes.skipped_devices.iter().filter(|s| s.contains("Tunerish")).count()), (1, 1), "{:?} {:?}", notes.missing_samples, notes.skipped_devices);
}
