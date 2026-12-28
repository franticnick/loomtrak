use super::*;
use crate::model::{LaneRef, MAX_SAMPLES_PER_INSTRUMENT};

#[test]
fn parses_readable_note_names() {
    assert_eq!(parse_note_name("C-0"), Some(1));
    assert_eq!(parse_note_name("C-4"), Some(49));
    assert_eq!(parse_note_name("C4"), Some(49));
    assert_eq!(parse_note_name("F#3"), Some(43));
    assert_eq!(parse_note_name("Bb2"), Some(35));
    assert_eq!(parse_note_name("OFF"), Some(NOTE_OFF));
    assert_eq!(parse_note_name("..."), Some(0));
    assert_eq!(parse_note_name("Z9"), None);
}

#[test]
fn agent_session_edits_scales_notes_and_undoes() {
    let mut s = AgentSession::from_new_song(4);
    let summary = s
        .call_tool(
            "set_song_meta",
            &Json::parse(r#"{"name":"MCP Test","bpm":128,"scale_root":"C","scale":"MINOR","scale_lock":true}"#).unwrap(),
        )
        .unwrap();
    assert_eq!(summary.get("bpm").and_then(Json::as_i64), Some(128));

    // C#-4 (50) snaps down to C-4 (49) when scale lock is active.
    s.call_tool(
        "set_pattern_notes",
        &Json::parse(r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C#4","ins":1,"vol":64}]}"#)
            .unwrap(),
    )
    .unwrap();
    let pat = s
        .call_tool("get_pattern", &Json::parse(r#"{"pattern":0}"#).unwrap())
        .unwrap();
    let evs = pat.get("events").and_then(Json::as_array).unwrap();
    assert_eq!(evs.len(), 1);
    assert_eq!(evs[0].get("note").and_then(Json::as_str), Some("C-4"));

    // Undo reverts pattern edit cleanly.
    s.call_tool("undo", &Json::obj(vec![])).unwrap();
    let pat = s
        .call_tool("get_pattern", &Json::parse(r#"{"pattern":0}"#).unwrap())
        .unwrap();
    assert!(pat
        .get("events")
        .and_then(Json::as_array)
        .unwrap()
        .is_empty());
}

#[test]
fn matrix_slot_auto_extends_validates_before_undo_and_deletes_cleanly() {
    let mut s = AgentSession::from_new_song(4);
    assert_eq!(s.module.orders, vec![0]);

    // Create patterns 1, 2, 3 without appending to orders so auto-extend is exercised.
    for _ in 0..3 {
        s.call_tool(
            "create_pattern",
            &Json::parse(r#"{"add_to_order":false}"#).unwrap(),
        )
        .unwrap();
    }
    let undo_before = s.undo_depth();

    // Invalid pattern or lane ref must fail without pushing undo.
    assert!(s
        .call_tool(
            "set_matrix_slot",
            &Json::parse(r#"{"slot":1,"primary_pattern":99}"#).unwrap()
        )
        .is_err());
    assert!(s
        .call_tool(
            "set_matrix_slot",
            &Json::parse(r#"{"slot":1,"lanes":[{"ch":0,"ref":"bogus"}]}"#).unwrap()
        )
        .is_err());
    assert_eq!(s.undo_depth(), undo_before);
    assert_eq!(s.module.orders, vec![0]);

    // Auto-extend slots 1..=5 directly.
    for (slot, pat) in [(1, 1), (2, 2), (3, 1), (4, 3), (5, 3)] {
        s.call_tool(
            "set_matrix_slot",
            &Json::parse(&format!(r#"{{"slot":{slot},"primary_pattern":{pat}}}"#)).unwrap(),
        )
        .unwrap();
    }
    assert_eq!(s.module.orders, vec![0, 1, 2, 1, 3, 3]);

    // Add lane override on slot 3, then delete slot 1: override shifts to slot 2.
    s.call_tool(
        "set_matrix_slot",
        &Json::parse(r#"{"slot":3,"lanes":[{"ch":2,"ref":"off"}]}"#).unwrap(),
    )
    .unwrap();
    assert_eq!(s.module.lane_ref(3, 2), LaneRef::Off);
    s.call_tool("delete_matrix_slot", &Json::parse(r#"{"slot":1}"#).unwrap())
        .unwrap();
    assert_eq!(s.module.orders, vec![0, 2, 1, 3, 3]);
    assert_eq!(s.module.lane_ref(2, 2), LaneRef::Off);

    // Replace full arrangement and clear overrides.
    s.call_tool(
        "set_matrix_orders",
        &Json::parse(r#"{"orders":[0,2,3]}"#).unwrap(),
    )
    .unwrap();
    assert_eq!(s.module.orders, vec![0, 2, 3]);
    assert!(s.module.arranger.is_none());

    // Cannot empty orders or delete the last remaining slot.
    assert!(s
        .call_tool(
            "set_matrix_orders",
            &Json::parse(r#"{"orders":[]}"#).unwrap()
        )
        .is_err());
    s.call_tool(
        "set_matrix_orders",
        &Json::parse(r#"{"orders":[0]}"#).unwrap(),
    )
    .unwrap();
    assert!(s
        .call_tool("delete_matrix_slot", &Json::parse(r#"{"slot":0}"#).unwrap())
        .is_err());
}

#[test]
fn analyze_audio_reports_bands_stereo_and_per_channel_levels() {
    let mut s = AgentSession::from_new_song(4);
    s.call_tool(
        "set_instrument_synth",
        &Json::parse(r#"{"slot":1,"preset":"Saw Bass"}"#).unwrap(),
    )
    .unwrap();
    s.call_tool(
        "set_pattern_notes",
        &Json::parse(r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C-2","ins":1,"vol":64}]}"#)
            .unwrap(),
    )
    .unwrap();
    let low = s
        .call_tool("analyze_audio", &Json::parse(r#"{"seconds":1.0}"#).unwrap())
        .unwrap();
    assert!(low.get("peak_db").and_then(Json::as_f64).unwrap() > -60.0);
    assert!(low.get("crest_factor_db").and_then(Json::as_f64).is_some());
    assert!(low
        .get("stereo_correlation")
        .and_then(Json::as_f64)
        .is_some());
    assert!(low.get("stereo_width").and_then(Json::as_f64).is_some());
    let bands_pct = low.get("bands_pct").unwrap();
    assert!(bands_pct.get("bass").and_then(Json::as_f64).is_some());
    assert!(low.get("bands_db").and_then(|b| b.get("sub")).is_some());
    let chs = low.get("channels").and_then(Json::as_array).unwrap();
    assert_eq!(chs.len(), 4);
    assert_eq!(chs[0].get("active").and_then(Json::as_bool), Some(true));
    let low_centroid = low
        .get("spectral_centroid_hz")
        .and_then(Json::as_f64)
        .unwrap();

    // Higher note should produce a noticeably brighter spectral centroid.
    let mut s_hi = AgentSession::from_new_song(4);
    s_hi.call_tool(
        "set_instrument_synth",
        &Json::parse(r#"{"slot":1,"preset":"Saw Bass"}"#).unwrap(),
    )
    .unwrap();
    s_hi.call_tool(
        "set_pattern_notes",
        &Json::parse(r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C-6","ins":1,"vol":64}]}"#)
            .unwrap(),
    )
    .unwrap();
    let hi = s_hi
        .call_tool("analyze_audio", &Json::parse(r#"{"seconds":1.0}"#).unwrap())
        .unwrap();
    let hi_centroid = hi
        .get("spectral_centroid_hz")
        .and_then(Json::as_f64)
        .unwrap();
    assert!(
        hi_centroid > low_centroid,
        "expected C-6 centroid ({hi_centroid}) > C-2 centroid ({low_centroid})"
    );
}

#[test]
fn sound_shaping_tools_edit_loom3_instrument_and_sid_patches() {
    let mut s = AgentSession::from_new_song(4);
    let acid = s
        .call_tool("create_loom3_acid", &Json::obj(vec![]))
        .unwrap();
    let slot = acid.get("instrument_slot").and_then(Json::as_i64).unwrap();
    let tuned = s
        .call_tool(
            "set_loom3_params",
            &Json::parse(&format!(
                r#"{{"slot":{slot},"waveform":"square","cutoff":28,"resonance":84,"env_mod":90,"decay":42,"accent":75,"drive":55,"pre_drive":35,"filter_attack":40,"amp_decay":80,"amp_release":60,"slide_time":70,"key_track":55,"accent_decay":65,"pulse_width":35,"sub_level":40}}"#
            ))
            .unwrap(),
        )
        .unwrap();
    let l3 = tuned.get("loom3").unwrap();
    assert_eq!(l3.get("waveform").and_then(Json::as_str), Some("square"));
    assert_eq!(l3.get("cutoff").and_then(Json::as_i64), Some(28));
    assert_eq!(l3.get("resonance").and_then(Json::as_i64), Some(84));
    assert_eq!(l3.get("pre_drive").and_then(Json::as_i64), Some(35));
    assert_eq!(l3.get("filter_attack").and_then(Json::as_i64), Some(40));
    assert_eq!(l3.get("amp_decay").and_then(Json::as_i64), Some(80));
    assert_eq!(l3.get("amp_release").and_then(Json::as_i64), Some(60));
    assert_eq!(l3.get("slide_time").and_then(Json::as_i64), Some(70));
    assert_eq!(l3.get("key_track").and_then(Json::as_i64), Some(55));
    assert_eq!(l3.get("accent_decay").and_then(Json::as_i64), Some(65));
    assert_eq!(l3.get("pulse_width").and_then(Json::as_i64), Some(35));
    assert_eq!(l3.get("sub_level").and_then(Json::as_i64), Some(40));

    // Tweak mix fields on the LOOM3 slot without losing its patch.
    let mixed = s
        .call_tool(
            "set_instrument_params",
            &Json::parse(&format!(r#"{{"slot":{slot},"volume":52,"panning":110}}"#)).unwrap(),
        )
        .unwrap();
    assert_eq!(mixed.get("volume").and_then(Json::as_i64), Some(52));
    assert_eq!(mixed.get("panning").and_then(Json::as_i64), Some(110));
    assert_eq!(
        mixed
            .get("loom3")
            .and_then(|x| x.get("cutoff"))
            .and_then(Json::as_i64),
        Some(28)
    );
    // Extended fields can also be edited through set_instrument_params.
    let extended = s
        .call_tool(
            "set_instrument_params",
            &Json::parse(&format!(
                r#"{{"slot":{slot},"acid":{{"key_track":25,"sub_level":15,"amp_decay":90}},"filter_attack":45}}"#
            ))
            .unwrap(),
        )
        .unwrap();
    let l3 = extended.get("loom3").unwrap();
    assert_eq!(l3.get("key_track").and_then(Json::as_i64), Some(25));
    assert_eq!(l3.get("sub_level").and_then(Json::as_i64), Some(15));
    assert_eq!(l3.get("amp_decay").and_then(Json::as_i64), Some(90));
    assert_eq!(l3.get("filter_attack").and_then(Json::as_i64), Some(45));
    assert_eq!(l3.get("cutoff").and_then(Json::as_i64), Some(28));
    let layer_params = extended
        .get("layers")
        .and_then(Json::as_array)
        .and_then(|layers| layers.first())
        .and_then(|layer| layer.get("params"))
        .and_then(|params| params.get("acid"))
        .unwrap();
    assert_eq!(
        layer_params.get("key_track").and_then(Json::as_i64),
        Some(25)
    );
    assert_eq!(
        layer_params.get("sub_level").and_then(Json::as_i64),
        Some(15)
    );

    // Shape a Sound Lab synth slot.
    s.call_tool(
        "set_instrument_synth",
        &Json::parse(r#"{"slot":3,"preset":"Saw Bass"}"#).unwrap(),
    )
    .unwrap();
    let shaped = s
        .call_tool(
            "set_instrument_params",
            &Json::parse(r#"{"slot":3,"brightness":12,"decay_pct":60}"#).unwrap(),
        )
        .unwrap();
    assert_eq!(
        shaped
            .get("synth")
            .and_then(|x| x.get("brightness"))
            .and_then(Json::as_i64),
        Some(12)
    );

    // Create and edit a live SID patch.
    let sid_res = s
        .call_tool(
            "set_sid_patch",
            &Json::parse(
                r#"{"slot":4,"name":"Acid SID","waveform":3,"pulse_width":25,"attack":1,"decay":6,"sustain":4,"release":3,"cutoff":900,"resonance":12,"filter_mode":1}"#,
            )
            .unwrap(),
        )
        .unwrap();
    let sid = sid_res.get("sid").unwrap();
    assert_eq!(sid.get("waveform").and_then(Json::as_i64), Some(3));
    assert_eq!(sid.get("cutoff").and_then(Json::as_i64), Some(900));
    assert_eq!(sid.get("resonance").and_then(Json::as_i64), Some(12));
}

#[test]
fn list_effects_and_import_sample_work_cleanly() {
    let mut s = AgentSession::from_new_song(4);
    let all_fx = s.call_tool("list_effects", &Json::obj(vec![])).unwrap();
    let arr = all_fx.as_array().unwrap();
    assert!(arr.len() >= 25);
    assert!(arr
        .iter()
        .any(|e| e.get("code").and_then(Json::as_str) == Some("Z")));
    assert!(arr
        .iter()
        .any(|e| e.get("code").and_then(Json::as_str) == Some("Y")));

    let only_z = s
        .call_tool("list_effects", &Json::parse(r#"{"code":"z"}"#).unwrap())
        .unwrap();
    assert_eq!(only_z.as_array().unwrap().len(), 1);

    // Missing file must fail without pushing undo.
    let undo_before = s.undo_depth();
    assert!(s
        .call_tool(
            "import_sample",
            &Json::parse(r#"{"slot":1,"path":"/tmp/does_not_exist_loomtrak.wav"}"#).unwrap()
        )
        .is_err());
    assert_eq!(s.undo_depth(), undo_before);

    // Write a real temp WAV and import it with forward looping.
    let path = std::env::temp_dir().join(format!("loomtrak_mcp_imp_{}.wav", std::process::id()));
    let pcm: Vec<f32> = (0..1024).map(|i| (i as f32 * 0.1).sin() * 0.5).collect();
    crate::wav::write_wav_mono(&path, 44_100, &pcm).unwrap();
    let res = s
        .call_tool(
            "import_sample",
            &Json::parse(&format!(
                r#"{{"slot":1,"path":"{}","name":"AI Sine","loop_mode":"forward","volume":50,"panning":140}}"#,
                path.to_string_lossy().replace('\\', "\\\\")
            ))
            .unwrap(),
        )
        .unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(res.get("frames").and_then(Json::as_i64), Some(1024));
    assert_eq!(res.get("loop_mode").and_then(Json::as_str), Some("forward"));
    assert_eq!(s.module.instruments[0].samples[0].volume, 50);
    assert_eq!(s.module.instruments[0].samples[0].panning, 140);
}

#[test]
fn set_song_meta_rejects_bad_scale_without_partial_mutation_or_undo() {
    let mut s = AgentSession::from_new_song(4);
    s.call_tool(
        "set_pattern_notes",
        &Json::parse(r#"{"pattern":0,"events":[{"row":0,"ch":3,"note":"C-4","ins":1}]}"#).unwrap(),
    )
    .unwrap();
    let undo_before = s.undo_depth();
    let summary = s.get_song_summary();
    let before_name = summary
        .get("name")
        .and_then(Json::as_str)
        .unwrap()
        .to_string();
    let err = s
        .call_tool(
            "set_song_meta",
            &Json::parse(r#"{"channels":2,"scale":"BOGUS","name":"Should Not Apply"}"#).unwrap(),
        )
        .unwrap_err();
    assert!(err.contains("unknown scale"), "{err}");
    assert_eq!(s.module.channels, 4);
    assert_eq!(s.module.name, before_name);
    assert_eq!(s.module.patterns[0].get(0, 3, 4).note, 49);
    assert_eq!(s.undo_depth(), undo_before);
}

#[test]
fn import_sample_layer_respects_capacity_and_legacy_sid_slots() {
    let mut s = AgentSession::from_new_song(2);
    let path = std::env::temp_dir().join(format!("loomtrak_mcp_layer_{}.wav", std::process::id()));
    crate::wav::write_wav_mono(&path, 44_100, &[0.1, -0.1, 0.2, -0.2]).unwrap();
    let path_json = path.to_string_lossy().replace('\\', "\\\\");

    // A legacy SID-only instrument must not be silently replaced by a
    // sample import with layer:true.
    s.call_tool(
        "set_sid_patch",
        &Json::parse(r#"{"slot":2,"name":"Legacy SID","waveform":1}"#).unwrap(),
    )
    .unwrap();
    let undo_before = s.undo_depth();
    let err = s
        .call_tool(
            "import_sample",
            &Json::parse(&format!(
                r#"{{"slot":2,"path":"{path_json}","layer":true}}"#
            ))
            .unwrap(),
        )
        .unwrap_err();
    assert!(err.contains("legacy SID"), "{err}");
    assert!(s.module.instruments[1].sid.is_some());
    assert_eq!(s.module.instruments[1].name, "Legacy SID");
    assert_eq!(s.undo_depth(), undo_before);

    // A full 16-layer instrument rejects another layer before pushing undo.
    for _ in 0..MAX_SAMPLES_PER_INSTRUMENT {
        s.module.instruments[0]
            .samples
            .push(crate::model::Sample::default());
    }
    let undo_before = s.undo_depth();
    let err = s
        .call_tool(
            "import_sample",
            &Json::parse(&format!(
                r#"{{"slot":1,"path":"{path_json}","layer":true}}"#
            ))
            .unwrap(),
        )
        .unwrap_err();
    assert!(err.contains("maximum of 16 layers"), "{err}");
    assert_eq!(
        s.module.instruments[0].samples.len(),
        MAX_SAMPLES_PER_INSTRUMENT
    );
    assert_eq!(s.undo_depth(), undo_before);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn sid_kit_tools_create_live_sid_grids_and_validate() {
    let mut s = AgentSession::from_new_song(4);
    let undo0 = s.undo_depth();
    let res = s
        .call_tool(
            "create_sid_kit",
            &Json::parse(r#"{"kit":"CHIP DANCE","base_channel":0}"#).unwrap(),
        )
        .unwrap();
    assert_eq!(res.get("grid_index").and_then(Json::as_i64), Some(0));
    assert_eq!(res.get("name").and_then(Json::as_str), Some("CHIP DANCE"));
    assert_eq!(res.get("base_channel").and_then(Json::as_i64), Some(0));
    let cols = res.get("columns").and_then(Json::as_array).unwrap();
    let names: Vec<&str> = cols
        .iter()
        .filter_map(|c| c.get("instrument_name").and_then(Json::as_str))
        .collect();
    assert_eq!(
        names,
        [
            "SID Sub Bass",
            "SID Sync Lead",
            "SID Arp",
            "SID Pad",
            "SID Snare",
            "SID Noise Perc"
        ]
    );
    let roots: Vec<i64> = cols
        .iter()
        .filter_map(|c| c.get("root_note_num").and_then(Json::as_i64))
        .collect();
    assert_eq!(roots, vec![37, 49, 61, 49, 61, 61]);
    assert_eq!(cols[0].get("root_note").and_then(Json::as_str), Some("C-3"));
    assert_eq!(s.module.channels, 6);
    assert_eq!(s.module.scale_name(), "MINOR");
    assert!(s.module.scale_lock);
    assert_eq!(s.module.grids[0].columns.len(), 6);
    assert_eq!(s.module.instrument_groups[0].name, "CHIP DANCE");
    let generator = s.module.instruments[0].samples[0]
        .generator
        .as_deref()
        .expect("live SID recipe");
    assert_eq!(generator.model, crate::synth::SoundModel::Sid);
    assert_eq!(s.undo_depth(), undo0 + 1);

    // Unknown kit names fail before mutating or pushing undo.
    let err = s
        .call_tool(
            "create_sid_kit",
            &Json::parse(r#"{"kit":"BOGUS"}"#).unwrap(),
        )
        .unwrap_err();
    assert!(err.contains("unknown SID kit"), "{err}");
    assert_eq!(s.undo_depth(), undo0 + 1);

    // Custom SID presets become another Group + GRID and auto-append.
    let custom = s
        .call_tool(
            "create_grid_from_sid_presets",
            &Json::parse(r#"{"presets":["SID Bass","SID Lead","SID Pulse Bass"],"name":"TRIO"}"#)
                .unwrap(),
        )
        .unwrap();
    assert_eq!(custom.get("name").and_then(Json::as_str), Some("TRIO"));
    assert_eq!(custom.get("base_channel").and_then(Json::as_i64), Some(6));
    assert_eq!(custom.get("group").and_then(Json::as_str), Some("TRIO"));
    let custom_roots: Vec<i64> = custom
        .get("columns")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|c| c.get("root_note_num").and_then(Json::as_i64))
        .collect();
    assert_eq!(custom_roots, vec![37, 49, 37]);
    assert_eq!(s.module.channels, 9);
    assert_eq!(s.module.grids.len(), 2);
    assert_eq!(s.module.instrument_groups[1].name, "TRIO");
    assert_eq!(s.undo_depth(), undo0 + 2);

    // Non-SID presets and too-few presets are rejected cleanly.
    let undo_before = s.undo_depth();
    let err = s
        .call_tool(
            "create_grid_from_sid_presets",
            &Json::parse(r#"{"presets":["SID Bass","Saw Bass"]}"#).unwrap(),
        )
        .unwrap_err();
    assert!(err.contains("ChipTune/SID preset"), "{err}");
    assert_eq!(s.undo_depth(), undo_before);
    assert_eq!(s.module.grids.len(), 2);
    let err = s
        .call_tool(
            "create_grid_from_sid_presets",
            &Json::parse(r#"{"presets":["SID Bass"]}"#).unwrap(),
        )
        .unwrap_err();
    assert!(err.contains("at least 2"), "{err}");

    // Undo removes the custom SID kit as one snapshot.
    s.call_tool("undo", &Json::parse("{}").unwrap()).unwrap();
    assert_eq!(s.module.grids.len(), 1);
    assert_eq!(s.module.channels, 6);
    assert_eq!(s.module.instrument_groups.len(), 1);
}

#[test]
fn instrument_hex_labels_and_retargeting_tools_work() {
    let mut s = AgentSession::from_new_song(4);
    // Slot 13 in UI hex is 0D.
    s.call_tool(
        "set_instrument_synth",
        &Json::parse(r#"{"slot":"0D","preset":"Saw Bass","name":"Hoover Stab"}"#).unwrap(),
    )
    .unwrap();
    s.call_tool(
        "set_instrument_synth",
        &Json::parse(r#"{"slot":14,"preset":"Warm Pad"}"#).unwrap(),
    )
    .unwrap();
    let ins = s
        .call_tool("get_instrument", &Json::parse(r#"{"slot":"0D"}"#).unwrap())
        .unwrap();
    assert_eq!(ins.get("slot").and_then(Json::as_i64), Some(13));
    assert_eq!(ins.get("slot_hex").and_then(Json::as_str), Some("0D"));

    let list = s
        .call_tool(
            "list_instruments",
            &Json::parse(r#"{"only_used":true}"#).unwrap(),
        )
        .unwrap();
    let arr = list.as_array().unwrap();
    assert!(arr.iter().any(|i| {
        i.get("slot").and_then(Json::as_i64) == Some(13)
            && i.get("slot_hex").and_then(Json::as_str) == Some("0D")
    }));

    // write_track accepts UI hex ins strings; get_pattern exposes both forms.
    s.call_tool(
        "write_track",
        &Json::parse(
            r#"{"pattern":0,"auto_off":false,"events":[{"row":0,"ch":0,"note":"C-4","ins":"0D"},{"row":4,"ch":1,"note":"E-4","ins":"0D"}]}"#,
        )
        .unwrap(),
    )
    .unwrap();
    let pat = s
        .call_tool("get_pattern", &Json::parse(r#"{"pattern":0}"#).unwrap())
        .unwrap();
    let evs = pat.get("events").and_then(Json::as_array).unwrap();
    assert_eq!(evs.len(), 2);
    assert_eq!(evs[0].get("ins").and_then(Json::as_i64), Some(13));
    assert_eq!(evs[0].get("ins_hex").and_then(Json::as_str), Some("0D"));

    // Ins-only events retarget an existing note while keeping note/volume/FX.
    s.call_tool(
        "write_track",
        &Json::parse(
            r#"{"pattern":0,"auto_off":false,"events":[{"row":0,"ch":0,"vol":40},{"row":0,"ch":0,"ins":"0E"}]}"#,
        )
        .unwrap(),
    )
    .unwrap();
    let pat = s
        .call_tool(
            "get_pattern",
            &Json::parse(r#"{"pattern":0,"row_end":1}"#).unwrap(),
        )
        .unwrap();
    let ev = &pat.get("events").and_then(Json::as_array).unwrap()[0];
    assert_eq!(ev.get("note").and_then(Json::as_str), Some("C-4"));
    assert_eq!(ev.get("ins").and_then(Json::as_i64), Some(14));
    assert_eq!(ev.get("ins_hex").and_then(Json::as_str), Some("0E"));
    assert_eq!(ev.get("vol").and_then(Json::as_i64), Some(40));

    // replace_instrument bulk-replaces 0D -> 0E (decimal 13 -> 14).
    let rep = s
        .call_tool(
            "replace_instrument",
            &Json::parse(r#"{"from":"0D","to":"0E"}"#).unwrap(),
        )
        .unwrap();
    assert_eq!(rep.get("from").and_then(Json::as_i64), Some(13));
    assert_eq!(rep.get("to").and_then(Json::as_i64), Some(14));
    assert_eq!(rep.get("changed_cells").and_then(Json::as_i64), Some(1));
    let pat = s
        .call_tool("get_pattern", &Json::parse(r#"{"pattern":0}"#).unwrap())
        .unwrap();
    let evs = pat.get("events").and_then(Json::as_array).unwrap();
    assert!(evs
        .iter()
        .all(|e| e.get("ins").and_then(Json::as_i64) == Some(14)));
    // Undo restores the single retargeted note.
    s.call_tool("undo", &Json::obj(vec![])).unwrap();
    let pat = s
        .call_tool(
            "get_pattern",
            &Json::parse(r#"{"pattern":0,"row_end":1}"#).unwrap(),
        )
        .unwrap();
    assert_eq!(
        pat.get("events").and_then(Json::as_array).unwrap()[0]
            .get("ins")
            .and_then(Json::as_i64),
        Some(14)
    );
    let pat = s
        .call_tool(
            "get_pattern",
            &Json::parse(r#"{"pattern":0,"row_start":4,"row_end":5}"#).unwrap(),
        )
        .unwrap();
    assert_eq!(
        pat.get("events").and_then(Json::as_array).unwrap()[0]
            .get("ins")
            .and_then(Json::as_i64),
        Some(13)
    );

    // GRID column instrument pick (PICK equivalent) with hex slot.
    s.call_tool(
        "create_grid_kit",
        &Json::parse(r#"{"kit_index":0,"base_channel":0}"#).unwrap(),
    )
    .unwrap();
    s.call_tool(
        "generate_drums",
        &Json::parse(r#"{"grid_index":0,"style":"basic","bars":1}"#).unwrap(),
    )
    .unwrap();
    let grid = s
        .call_tool("get_grid", &Json::parse(r#"{}"#).unwrap())
        .unwrap();
    let col0 = &grid.get("columns").and_then(Json::as_array).unwrap()[0];
    assert!(col0.get("instrument_hex").and_then(Json::as_str).is_some());
    let old_ins = col0.get("instrument").and_then(Json::as_i64).unwrap();
    let set = s
        .call_tool(
            "set_grid_column_instrument",
            &Json::parse(r#"{"grid_index":0,"column":0,"instrument":"0D"}"#).unwrap(),
        )
        .unwrap();
    assert_eq!(set.get("instrument").and_then(Json::as_i64), Some(13));
    assert_eq!(set.get("instrument_hex").and_then(Json::as_str), Some("0D"));
    assert_eq!(set.get("changed").and_then(Json::as_bool), Some(true));
    assert!(
        set.get("remapped_hits").and_then(Json::as_i64).unwrap() > 0,
        "new GRID hits should be remapped from old instrument {old_ins}"
    );
    let grid = s
        .call_tool("get_grid", &Json::parse(r#"{}"#).unwrap())
        .unwrap();
    let col0 = &grid.get("columns").and_then(Json::as_array).unwrap()[0];
    assert_eq!(col0.get("instrument").and_then(Json::as_i64), Some(13));
    assert_eq!(
        col0.get("instrument_hex").and_then(Json::as_str),
        Some("0D")
    );
    // Undo restores the old column instrument and hits.
    s.call_tool("undo", &Json::obj(vec![])).unwrap();
    let grid = s
        .call_tool("get_grid", &Json::parse(r#"{}"#).unwrap())
        .unwrap();
    assert_eq!(
        grid.get("columns").and_then(Json::as_array).unwrap()[0]
            .get("instrument")
            .and_then(Json::as_i64),
        Some(old_ins)
    );
}

#[test]
fn tool_definitions_expose_new_composition_sound_design_and_analysis_tools() {
    let defs = tool_definitions();
    let arr = defs.as_array().expect("tool list");
    assert_eq!(arr.len(), 84);
    let by_name = |name: &str| {
        arr.iter()
            .find(|d| d.get("name").and_then(Json::as_str) == Some(name))
            .unwrap_or_else(|| panic!("missing tool definition {name}"))
    };
    for name in [
        "get_scale",
        "set_grid_scale",
        "write_progression",
        "generate_melody",
        "generate_bassline",
        "generate_arp",
        "generate_chords",
        "develop_motif",
        "critique_melody",
        "analyze_timbre",
        "add_layer",
        "edit_layer",
        "remove_layer",
        "set_layer_type",
        "apply_motion_recipe",
    ] {
        let d = by_name(name);
        assert!(d.get("description").and_then(Json::as_str).is_some());
        let schema = d.get("inputSchema").unwrap();
        assert_eq!(schema.get("type").and_then(Json::as_str), Some("object"));
        assert!(
            is_read_only_tool(name)
                || name == "set_grid_scale"
                || !is_read_only_tool("write_track")
        );
    }
    for ro in [
        "get_scale",
        "critique_melody",
        "analyze_timbre",
        "describe_scale",
        "analyze_instrument",
    ] {
        assert!(is_read_only_tool(ro), "{ro} should be read-only");
        assert!(is_stateless_tool(ro), "{ro} should be stateless");
    }
    // New schemas expose their key arguments.
    let wt = by_name("write_track");
    let props = wt.get("inputSchema").unwrap().get("properties").unwrap();
    assert!(props.get("quantize_to_scale").is_some());
    assert!(props.get("snap_notes_to_scale").is_some());
    let tp = by_name("transform_pattern");
    let opdesc = tp
        .get("inputSchema")
        .unwrap()
        .get("properties")
        .unwrap()
        .get("op")
        .unwrap()
        .get("description")
        .unwrap()
        .as_str()
        .unwrap();
    for op in [
        "transpose_diatonic",
        "invert",
        "retrograde",
        "arpeggiate",
        "legato",
        "off_cleanup",
    ] {
        assert!(opdesc.contains(op), "transform op schema missing {op}");
    }
    let sip = by_name("set_instrument_params");
    let props = sip.get("inputSchema").unwrap().get("properties").unwrap();
    assert!(props.get("layer").is_some());
    assert!(props.get("params").is_some());
    let ssp = by_name("set_sid_patch");
    let props = ssp.get("inputSchema").unwrap().get("properties").unwrap();
    assert!(props.get("layer").is_some());
}

#[test]
fn tool_definitions_use_valid_json_schema_types() {
    const VALID_TYPES: &[&str] = &[
        "string", "number", "integer", "boolean", "object", "array", "null",
    ];
    fn check_schema(node: &Json, path: &str) {
        if let Some(ty) = node.get("type") {
            match ty {
                Json::Str(s) => assert!(
                    VALID_TYPES.contains(&s.as_str()),
                    "{path}/type has invalid JSON Schema type {s:?}"
                ),
                Json::Array(types) => {
                    assert!(!types.is_empty(), "{path}/type array is empty");
                    for item in types {
                        let s = item.as_str().unwrap_or_else(|| {
                            panic!("{path}/type array contains a non-string entry")
                        });
                        assert!(
                            VALID_TYPES.contains(&s),
                            "{path}/type has invalid JSON Schema type {s:?}"
                        );
                    }
                }
                _ => panic!("{path}/type must be a string or array of strings"),
            }
        }
        if let Some(props) = node.get("properties").and_then(Json::as_object) {
            for (key, prop) in props {
                check_schema(prop, &format!("{path}/properties/{key}"));
            }
        }
        if let Some(items) = node.get("items") {
            check_schema(items, &format!("{path}/items"));
        }
        if let Some(additional) = node
            .get("additionalProperties")
            .filter(|v| v.as_object().is_some())
        {
            check_schema(additional, &format!("{path}/additionalProperties"));
        }
        for keyword in ["anyOf", "oneOf", "allOf"] {
            if let Some(entries) = node.get(keyword).and_then(Json::as_array) {
                for (idx, entry) in entries.iter().enumerate() {
                    check_schema(entry, &format!("{path}/{keyword}/{idx}"));
                }
            }
        }
    }
    let defs = tool_definitions();
    for def in defs.as_array().expect("tool list") {
        let name = def.get("name").and_then(Json::as_str).expect("tool name");
        let schema = def.get("inputSchema").expect("inputSchema");
        check_schema(schema, name);
    }
}
