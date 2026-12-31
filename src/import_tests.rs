//! Tests of what comes in from outside: racks, Samplers and drum pads of the original's Sets and
//! presets, whichever way a file keeps them; default presets; older presets; and a file chosen
//! after another Set was opened.

use super::*;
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
    assert_eq!((z.start, z.end, z.looped, z.loop_start), (1_000, 9_000, true, 2_000));
    let z = &many.zones[0];
    assert_eq!((z.start, z.end, z.looped, z.gain_db), (0, 23_999, false, 0.0));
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
    let d = app.device_from_item(&BrowserItem::DevicePreset(p)).expect(&app.status);
    let a = d.sample.expect("its sample's place");
    assert!(a.path == far && a.data.is_none());
    assert!(app.status.contains("pluck.wav"), "{}", app.status);
    // (on Windows, where a network path hands over the sign-in, it was refused, not tried)
    assert_eq!(crate::library::REFUSED.lock().unwrap().iter().any(|r| r == far), cfg!(windows));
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
