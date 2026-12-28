use super::dsp::*;
use super::*;
use crate::engine::MixSnapshot;
use crate::json::Json;
use crate::model::{Cell, Instrument, LoopType, Module, Pattern, Sample};

fn tone_module() -> Module {
    let mut m = Module::new(2);
    m.channels = 2;
    m.speed = 1;
    m.bpm = 255;
    m.orders = vec![0];
    m.patterns[0] = Pattern::new(16, 2);
    for (ch, note, amp) in [(0usize, 37u8, 0.25f32), (1usize, 61u8, 0.18f32)] {
        m.instruments[ch] = Instrument {
            name: format!("Tone{}", ch + 1),
            sample_map: [0; 96],
            samples: vec![Sample {
                name: format!("tone{}", ch + 1),
                data: vec![amp; 1800].into(),
                volume: 64,
                loop_start: 0,
                loop_length: 1800,
                loop_type: LoopType::Forward,
                ..Sample::default()
            }],
            ..Instrument::default()
        };
        m.patterns[0].set(
            0,
            ch,
            2,
            Cell {
                note,
                instrument: (ch + 1) as u8,
                ..Cell::default()
            },
        );
    }
    m
}

fn get_f(j: &Json, key: &str) -> f64 {
    j.get(key).and_then(Json::as_f64).unwrap()
}

#[test]
fn loudness_tracks_gain_and_silence() {
    let rate = 44_100;
    let frames = rate as usize;
    let mut pcm = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let s = (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / rate as f32).sin() * 0.1;
        pcm.push(s);
        pcm.push(s);
    }
    let quiet = loudness(&pcm, rate);
    let peaks = true_peak(&pcm, rate);
    assert!((peaks - 0.1).abs() < 0.005, "true peak {peaks}");
    assert!(
        quiet.integrated > -30.0 && quiet.integrated < -15.0,
        "{quiet:?}"
    );
    let doubled: Vec<f32> = pcm.iter().map(|v| v * 2.0).collect();
    let loud = loudness(&doubled, rate);
    assert!(
        (loud.integrated - quiet.integrated - 6.02).abs() < 0.2,
        "{} vs {}",
        quiet.integrated,
        loud.integrated
    );
    let silent = vec![0.0f32; frames * 2];
    assert_eq!(loudness(&silent, rate).integrated, -70.0);
}

#[test]
fn mix_analysis_reports_metrics_spectrum_clipping_and_feedback() {
    let m = tone_module();
    let mix = MixSnapshot::default();
    let report = analyze_mix(
        &m,
        &mix,
        AnalysisOpts {
            seconds: 0.5,
            ..AnalysisOpts::default()
        },
    )
    .unwrap();
    assert!(get_f(&report, "peak_db") > -30.0);
    assert!(get_f(&report, "lufs_integrated") > -40.0);
    assert!(report.get("bands_pct").and_then(|b| b.get("mid")).is_some());
    assert!(report
        .get("clipping")
        .and_then(|c| c.get("limiter_hits"))
        .is_some());
    let fb = report.get("feedback").and_then(Json::as_array).unwrap();
    assert!(!fb.is_empty());
    let codes: Vec<&str> = fb
        .iter()
        .filter_map(|f| f.get("code").and_then(Json::as_str))
        .collect();
    assert!(
        codes.contains(&"narrow_stereo") || codes.contains(&"healthy_mix"),
        "codes {codes:?}"
    );

    // Hot master triggers clipping feedback in the bypass pass.
    let mut hot = mix;
    hot.master_volume = 200;
    hot.channel_volume[0] = 200;
    hot.channel_volume[1] = 200;
    let hot_report = analyze_mix(
        &m,
        &hot,
        AnalysisOpts {
            seconds: 0.5,
            ..AnalysisOpts::default()
        },
    )
    .unwrap();
    let hot_codes: Vec<&str> = hot_report
        .get("feedback")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|f| f.get("code").and_then(Json::as_str))
        .collect();
    assert!(
        hot_codes.contains(&"hard_clipping") || hot_codes.contains(&"output_clipping"),
        "codes {hot_codes:?}"
    );
}

#[test]
fn spectrum_separates_low_and_high_tones() {
    let mut m = tone_module();
    // Only channel 0 at C-2 -> low fundamental.
    m.patterns[0] = Pattern::new(16, 2);
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 37,
            instrument: 1,
            ..Cell::default()
        },
    );
    let low = analyze_spectrum(
        &m,
        &MixSnapshot::default(),
        AnalysisOpts {
            seconds: 0.5,
            ..AnalysisOpts::default()
        },
    )
    .unwrap();
    let low_centroid = get_f(&low, "centroid_hz");
    let third = low.get("third_octave").and_then(Json::as_array).unwrap();
    assert_eq!(third.len(), 30);
    assert!(low.get("top_peaks").and_then(Json::as_array).unwrap().len() <= 5);

    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 85,
            instrument: 1,
            ..Cell::default()
        },
    );
    let high = analyze_spectrum(
        &m,
        &MixSnapshot::default(),
        AnalysisOpts {
            seconds: 0.5,
            ..AnalysisOpts::default()
        },
    )
    .unwrap();
    assert!(
        get_f(&high, "centroid_hz") > low_centroid,
        "high {} <= low {}",
        get_f(&high, "centroid_hz"),
        low_centroid
    );
}

#[test]
fn masking_and_stems_and_arrangement_reports_are_deterministic() {
    let mut m = tone_module();
    // Add a second pattern and arrangement intro/outro.
    m.patterns.push(Pattern::new(16, 2));
    m.patterns[1].set(
        0,
        0,
        2,
        Cell {
            note: 37,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.orders = vec![0, 1, 0];
    let mix = MixSnapshot::default();
    let opts = AnalysisOpts {
        seconds: 1.0,
        ..AnalysisOpts::default()
    };
    let masking = analyze_masking(&m, &mix, opts).unwrap();
    let chs = masking.get("channels").and_then(Json::as_array).unwrap();
    assert_eq!(chs.len(), 2);
    let pairs = masking.get("pairs").and_then(Json::as_array).unwrap();
    assert_eq!(pairs.len(), 1);
    assert!(get_f(&pairs[0], "overlap_pct") > 0.0);

    let stems = compare_stems(&m, &mix, opts).unwrap();
    assert_eq!(
        stems
            .get("sum_vs_premaster")
            .and_then(|s| s.get("matches"))
            .and_then(Json::as_bool),
        Some(true),
        "{stems:?}"
    );
    let stems_a = analyze_masking(&m, &mix, opts).unwrap().to_json_string();
    let stems_b = analyze_masking(&m, &mix, opts).unwrap().to_json_string();
    assert_eq!(stems_a, stems_b);

    let arr = analyze_arrangement(&m, &mix, opts).unwrap();
    assert_eq!(arr.get("orders").and_then(Json::as_i64), Some(3));
    let detail = arr.get("order_detail").and_then(Json::as_array).unwrap();
    assert_eq!(detail.len(), 3);
    assert_eq!(detail[1].get("notes").and_then(Json::as_i64), Some(1));
    assert_eq!(
        arr.get("unused_patterns")
            .and_then(Json::as_array)
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn clipping_tool_reports_clean_and_overloaded_cases() {
    let m = tone_module();
    let clean = analyze_clipping(
        &m,
        &MixSnapshot::default(),
        AnalysisOpts {
            seconds: 0.25,
            ..AnalysisOpts::default()
        },
    )
    .unwrap();
    let clean_codes: Vec<&str> = clean
        .get("feedback")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|f| f.get("code").and_then(Json::as_str))
        .collect();
    assert!(clean_codes.contains(&"clean_headroom"), "{clean_codes:?}");
    assert_eq!(
        clean
            .get("raw_limiter_bypassed")
            .and_then(|r| r.get("hard_clip_frames"))
            .and_then(Json::as_i64),
        Some(0)
    );

    let mut hot = MixSnapshot::default();
    hot.master_volume = 200;
    hot.channel_volume[0] = 200;
    hot.channel_volume[1] = 200;
    let overload = analyze_clipping(
        &m,
        &hot,
        AnalysisOpts {
            seconds: 0.25,
            ..AnalysisOpts::default()
        },
    )
    .unwrap();
    assert!(
        overload
            .get("raw_limiter_bypassed")
            .and_then(|r| r.get("hard_clip_frames"))
            .and_then(Json::as_i64)
            .unwrap()
            > 0
    );
    let events = overload
        .get("clipping")
        .and_then(|c| c.get("raw_clip_events"))
        .and_then(Json::as_array)
        .unwrap();
    assert!(!events.is_empty());
    assert!(
        overload
            .get("clipping")
            .and_then(|c| c.get("limiter_hits"))
            .and_then(Json::as_i64)
            .unwrap()
            > 0
    );
}
