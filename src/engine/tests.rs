use super::*;
use crate::demo::build_demo_song;

#[test]
fn row_progress_advances_through_ticks_and_freezes_while_paused() {
    let mut m = dc_module();
    m.speed = 2;
    m.bpm = 250;
    m.patterns[0].resize_rows(4, 1);
    // 50000 Hz at 250 BPM => 500 frames per tick, 1000 per row.
    let mut e = Engine::new(m, 50000);
    e.play_song(0, 0);
    assert!(e.row_progress().abs() < 1e-4);
    let mut buf = vec![0.0f32; 2 * 250];
    e.render(&mut buf); // half of tick 0
    let p = e.row_progress();
    assert!((p - 0.25).abs() < 0.02, "half tick should be 1/4 row: {p}");
    assert_eq!(e.toggle_pause(), Some(true));
    let frozen = e.row_progress();
    e.render(&mut vec![0.0f32; 2 * 300]);
    assert!((e.row_progress() - frozen).abs() < 1e-6);
    assert_eq!(e.toggle_pause(), Some(false));
    e.render(&mut vec![0.0f32; 2 * 500]);
    let p2 = e.row_progress();
    assert!(p2 > 0.6, "progress should continue after resume: {p2}");
}

#[test]
fn period_tables() {
    // C-4 finetune 0: linear 4608, Amiga 1712, both -> 8363 Hz at C-4.
    assert_eq!(note_period(true, 49, 0), 4608);
    assert_eq!(note_period(false, 49, 0), 1712);
    let step = period_to_step(4608, true, 8363);
    assert!((step - 1.0).abs() < 1e-9);
    // One octave up halves the period in linear mode.
    assert_eq!(note_period(true, 61, 0), 4608 - 12 * 64);
}

#[test]
fn envelope_sustain_and_loop() {
    let env = Envelope {
        points: vec![(0, 64), (5, 32), (10, 64)],
        sustain: 1,
        loop_start: 0,
        loop_end: 2,
        flags: 0x01 | 0x02 | 0x04,
    };
    let mut st = EnvEval { tick: -1, pos: 0 };
    let vals: Vec<i32> = (0..8)
        .map(|_| eval_envelope(&env, &mut st, false))
        .collect();
    assert_eq!(vals[0], 64);
    assert_eq!(vals[5], 32);
    // Held at sustain after tick 5.
    assert_eq!(vals[6], 32);
    assert_eq!(vals[7], 32);
    let rel: Vec<i32> = (0..7).map(|_| eval_envelope(&env, &mut st, true)).collect();
    // After key-off it moves through the loop.
    assert!(rel.iter().any(|&v| v > 32));
}

fn row_preview_module() -> Module {
    let mut m = Module::new(2);
    m.channels = 2;
    m.speed = 6;
    m.bpm = 250;
    m.orders = vec![0];
    m.patterns[0] = Pattern::new(4, 2);
    for (i, ins) in m.instruments.iter_mut().take(2).enumerate() {
        *ins = Instrument {
            name: format!("I{}", i + 1),
            sample_map: [0; 96],
            samples: vec![Sample {
                name: "dc".into(),
                data: vec![0.5; 64].into(),
                volume: 64,
                panning: 128,
                loop_start: 0,
                loop_length: 64,
                loop_type: LoopType::Forward,
                bits: 16,
                ..Sample::default()
            }],
            ..Instrument::default()
        };
    }
    m
}

#[test]
fn row_preview_applies_volume_column_and_effect_to_one_channel() {
    let mut m = row_preview_module();
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            volume: 0x30, // physical volume 32 (half)
            effect: FX_SET_PANNING,
            param: 0xFF, // hard right,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        0,
        1,
        2,
        Cell {
            note: 49,
            instrument: 2,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        1,
        0,
        2,
        Cell {
            note: 61,
            instrument: 1,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m.clone(), 44100);
    let played = e.play_row_preview(0, 0, 0, 1).expect("playable cell");
    assert_eq!(played.instrument, 1);
    assert!(e.row_preview_active());
    assert!(!e.transport_playing());
    assert_eq!(e.preview_channels, Some((0, 1)));
    let mut buf = vec![0.0f32; 2 * 1024];
    e.render(&mut buf);
    let left: f32 = buf.iter().step_by(2).map(|v| v.abs()).sum();
    let right: f32 = buf.iter().skip(1).step_by(2).map(|v| v.abs()).sum();
    assert!(
        right > left * 8.0,
        "effect panning should push audition hard right: L={left} R={right}"
    );
    assert_eq!(e.vu_l[1], 0.0, "other channels stay silent");
    assert!(
        e.vu_r[0] > 0.001,
        "clicked channel should produce audio: vu={}",
        e.vu_r[0]
    );

    // Volume column 0x30 (32) must be half the level of 0x50 (64).
    let peak_for_volume = |volume: u8| -> f32 {
        let mut m2 = m.clone();
        m2.patterns[0].set(
            0,
            0,
            2,
            Cell {
                note: 49,
                instrument: 1,
                volume,
                ..Cell::default()
            },
        );
        let mut e2 = Engine::new(m2, 44100);
        e2.play_row_preview(0, 0, 0, 1).unwrap();
        let mut b = vec![0.0f32; 2 * 512];
        e2.render(&mut b);
        b.iter().fold(0.0f32, |a, &v| a.max(v.abs()))
    };
    let full = peak_for_volume(0x50);
    let half = peak_for_volume(0x30);
    assert!(
        (full / half - 2.0).abs() < 0.05,
        "volume column should scale row preview: full={full} half={half}"
    );
}

#[test]
fn row_preview_plays_sampleless_sid_instruments() {
    let mut m = row_preview_module();
    m.instruments[0] = Instrument {
        name: "SID".into(),
        sid: Some(crate::model::SidPatch::default()),
        samples: Vec::new(),
        sample_map: [0; 96],
        ..Instrument::default()
    };
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            sid_freq: 0x4141,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    let played = e
        .play_row_preview(0, 0, 0, 1)
        .expect("sampleless SID instrument should be previewable");
    assert_eq!(played.instrument, 1);
    assert!(e.row_preview_active());
    let mut buf = vec![0.0f32; 2 * 8192];
    e.render(&mut buf);
    let peak = buf.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
    assert!(
        peak > 0.001,
        "SID row preview should produce audio: peak={peak}"
    );
}

#[test]
fn row_preview_applies_hidden_sid_modulator_frequency() {
    let mut m = row_preview_module();
    m.instruments[0] = Instrument {
        name: "SID Ring".into(),
        sid: Some(crate::model::SidPatch {
            waveform: 0, // triangle (ring modulation)
            attack: 0,
            decay: 0,
            sustain: 15,
            release: 8,
            ring_mod: true,
            mod_pitch: 0,
            ..crate::model::SidPatch::default()
        }),
        samples: Vec::new(),
        sample_map: [0; 96],
        ..Instrument::default()
    };
    let render = |mod_freq: u16| -> Vec<f32> {
        let mut m2 = m.clone();
        m2.patterns[0].set(
            0,
            0,
            2,
            Cell {
                note: 49,
                instrument: 1,
                sid_freq: 0x4141,
                sid_mod_freq: mod_freq,
                ..Cell::default()
            },
        );
        let mut e = Engine::new(m2, 44100);
        e.play_row_preview(0, 0, 0, 1).expect("SID preview");
        let mut buf = vec![0.0f32; 2 * 8192];
        e.render(&mut buf);
        buf
    };
    let a = render(0x2000);
    let b = render(0x5000);
    let diff: f32 = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32;
    assert!(
        diff > 0.01,
        "hidden modulator frequency should alter ring-mod timbre: {diff}"
    );
    assert!(a.iter().fold(0.0f32, |p, &v| p.max(v.abs())) > 0.001);
}

#[test]
fn sid_oscillator_keeps_running_during_rests() {
    let render = |rest_freq: u16| -> Vec<f32> {
        let mut m = Module::new(2);
        m.channels = 2;
        m.speed = 1;
        m.bpm = 125;
        m.patterns[0] = Pattern::new(8, 2);
        m.instruments[0] = Instrument {
            name: "SID".into(),
            sid: Some(crate::model::SidPatch {
                waveform: 3, // pulse
                pulse_width: 40,
                attack: 0,
                decay: 0,
                sustain: 15,
                release: 0,
                ..crate::model::SidPatch::default()
            }),
            samples: Vec::new(),
            sample_map: [0; 96],
            ..Instrument::default()
        };
        m.patterns[0].set(
            0,
            0,
            2,
            Cell {
                note: 49,
                instrument: 1,
                sid_freq: 0x4141,
                sid_pw: 0x800,
                ..Cell::default()
            },
        );
        m.patterns[0].set(
            1,
            0,
            2,
            Cell {
                note: NOTE_OFF,
                sid_freq: 0x4141,
                sid_pw: 0x800,
                ..Cell::default()
            },
        );
        // Hidden automation on empty rest rows still clocks the free-running
        // SID oscillator at this exact frequency.
        for row in 2..5 {
            m.patterns[0].set(
                row,
                0,
                2,
                Cell {
                    sid_freq: rest_freq,
                    sid_pw: 0x800,
                    ..Cell::default()
                },
            );
        }
        m.patterns[0].set(
            5,
            0,
            2,
            Cell {
                note: 49,
                instrument: 1,
                sid_freq: 0x4141,
                sid_pw: 0x800,
                ..Cell::default()
            },
        );
        let mut e = Engine::new(m, 44100);
        e.solo[0] = true;
        e.set_limiter_enabled(false);
        e.play_pattern(0, 0);
        let row_frames = 882usize;
        let mut out = vec![0.0f32; 2 * row_frames * 6];
        e.render(&mut out);
        let start = 5 * row_frames;
        (0..row_frames)
            .map(|i| out[(start + i) * 2] + out[(start + i) * 2 + 1])
            .collect()
    };
    let slow_rest = render(0x1000);
    let fast_rest = render(0x7000);
    let peak: f32 = slow_rest.iter().fold(0.0f32, |p, &v| p.max(v.abs()));
    assert!(peak > 0.001, "second note should sound");
    let diff: f32 = slow_rest
        .iter()
        .zip(&fast_rest)
        .map(|(a, b)| (a - b).abs())
        .sum::<f32>()
        / slow_rest.len() as f32;
    assert!(
        diff > 0.002,
        "rest-row SID automation should advance oscillator phase: diff={diff}"
    );
}

#[test]
fn sid_pre_voice_hidden_automation_sets_ring_mod_phase() {
    let render = |pre_mod_freq: u16| -> Vec<f32> {
        let mut m = Module::new(2);
        m.channels = 2;
        m.speed = 1;
        m.bpm = 125;
        m.patterns[0] = Pattern::new(4, 2);
        m.instruments[0] = Instrument {
            name: "Ring".into(),
            sid: Some(crate::model::SidPatch {
                waveform: 0, // triangle, ring modulation
                attack: 0,
                decay: 0,
                sustain: 15,
                release: 0,
                ring_mod: true,
                mod_pitch: 0,
                ..crate::model::SidPatch::default()
            }),
            samples: Vec::new(),
            sample_map: [0; 96],
            ..Instrument::default()
        };
        // Rows 0..2: no note/instrument, only captured hidden register
        // automation + ring/triangle control bits (gate excluded).
        for row in 0..3 {
            m.patterns[0].set(
                row,
                0,
                2,
                Cell {
                    sid_freq: 0,
                    sid_pw: 0x800,
                    sid_ad: Some(0x00),
                    sid_sr: Some(0xF0),
                    sid_ctrl: Some(0x14), // TRI | RING
                    sid_mod_freq: pre_mod_freq,
                    ..Cell::default()
                },
            );
        }
        m.patterns[0].set(
            3,
            0,
            2,
            Cell {
                note: 49,
                instrument: 1,
                sid_freq: 0x4141,
                sid_pw: 0x800,
                sid_ad: Some(0x00),
                sid_sr: Some(0xF0),
                sid_ctrl: Some(0x14),
                sid_mod_freq: 0x2000,
                ..Cell::default()
            },
        );
        let mut e = Engine::new(m, 8000);
        e.solo[0] = true;
        e.set_limiter_enabled(false);
        e.play_pattern(0, 0);
        let row_frames = 160usize;
        let mut out = vec![0.0f32; 2 * row_frames * 4];
        e.render(&mut out);
        let start = 3 * row_frames;
        (0..row_frames)
            .map(|i| out[(start + i) * 2] + out[(start + i) * 2 + 1])
            .collect()
    };
    let a = render(0x1000);
    let b = render(0x7000);
    let peak: f32 = a.iter().fold(0.0f32, |p, &v| p.max(v.abs()));
    assert!(peak > 0.001, "first note should sound: {peak}");
    let diff: f32 = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32;
    assert!(
        diff > 0.002,
        "pre-note hidden ring-mod frequency should advance source phase: diff={diff}"
    );
}

#[test]
fn row_preview_holds_row_runs_fx_ticks_and_auto_stops() {
    let mut m = row_preview_module();
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            effect: FX_VOLUME_SLIDE,
            param: 0x04, // slide down 4 per tick
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        1,
        0,
        2,
        Cell {
            note: 61,
            instrument: 1,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    assert!(e.play_row_preview(0, 0, 0, 1).is_some());
    let start_vol = e.channel_final_volume(0);
    // Render ~0.1 s: one row at 250 BPM is 2646 frames, so several ticks
    // run and the row is held without advancing to row 1.
    let mut buf = vec![0.0f32; 2 * 4410];
    e.render(&mut buf);
    assert_eq!(e.row, 0, "row preview must not advance the pattern");
    assert_eq!(e.channel_note(0), 49, "row 1 note must not retrigger");
    assert!(e.row_preview_active());
    assert!(
        e.channel_final_volume(0) < start_vol * 0.85,
        "volume slide ticks should evolve during held preview: start={start_vol} now={}",
        e.channel_final_volume(0)
    );
    // Render past ROW_PREVIEW_SECONDS: the preview releases itself.
    let more = ((ROW_PREVIEW_SECONDS + 0.1) * 44100.0) as usize;
    let mut tail = vec![0.0f32; 2 * more];
    e.render(&mut tail);
    assert!(!e.row_preview_active());
    assert!(!e.playing, "row preview should stop the transport");
    assert_eq!(e.row, 0);
}

#[test]
fn row_preview_while_paused_restores_paused_transport() {
    let mut m = row_preview_module();
    m.patterns[0].resize_rows(16, 2);
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    e.play_song(0, 0);
    // Advance past row 0 (2646 frames per row at 250 BPM) and pause.
    e.render(&mut vec![0.0f32; 2 * 3000]);
    assert_eq!(e.row, 1);
    assert_eq!(e.toggle_pause(), Some(true));
    let saved = (
        e.mode,
        e.song_pos,
        e.pattern_index,
        e.row,
        e.tick,
        e.frames_left,
        e.elapsed_seconds,
        e.total_ticks,
    );
    let saved_pos: Vec<f64> = e.channels.iter().map(|c| c.pos).collect();
    let saved_note = e.channel_note(0);

    // Click-auditioning row 0 while paused replaces the transport temporarily.
    assert!(e.play_row_preview(0, 0, 0, 1).is_some());
    assert!(e.row_preview_active());
    assert!(!e.paused);
    assert_eq!(e.row, 0);
    e.render(&mut vec![0.0f32; 2 * 4410]);
    assert_eq!(e.row, 0, "the audition holds its row");

    // Re-previewing another cell keeps the original paused snapshot.
    assert!(e.play_row_preview(0, 0, 0, 1).is_some());
    let more = ((ROW_PREVIEW_SECONDS + 0.1) * 44100.0) as usize;
    e.render(&mut vec![0.0f32; 2 * more]);
    assert!(!e.row_preview_active());
    assert!(e.playing && e.paused, "paused transport should be restored");
    assert_eq!(
        (
            e.mode,
            e.song_pos,
            e.pattern_index,
            e.row,
            e.tick,
            e.frames_left,
            e.elapsed_seconds,
            e.total_ticks,
        ),
        saved
    );
    assert_eq!(e.channel_note(0), saved_note);
    let restored_pos: Vec<f64> = e.channels.iter().map(|c| c.pos).collect();
    assert_eq!(restored_pos, saved_pos);

    // Resuming continues from the restored paused position.
    assert_eq!(e.toggle_pause(), Some(false));
    e.render(&mut vec![0.0f32; 2 * 1024]);
    assert!(e.elapsed_seconds > saved.6);
    assert!(e
        .channels
        .iter()
        .zip(saved_pos.iter())
        .any(|(c, p)| c.pos != *p));
}

#[test]
fn toggle_pause_during_row_preview_resumes_paused_transport() {
    let mut m = row_preview_module();
    m.patterns[0].resize_rows(16, 2);
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    e.play_song(0, 0);
    e.render(&mut vec![0.0f32; 2 * 3000]);
    assert_eq!(e.toggle_pause(), Some(true));
    let saved_row = e.row;
    let saved_tick = e.tick;
    let saved_frames = e.frames_left;
    assert!(saved_row > 0);

    assert!(e.play_row_preview(0, 0, 0, 1).is_some());
    assert!(e.paused_preview_resumable());
    // Space/PAUSE during the audition dismisses it and continues playback
    // from the paused spot instead of losing it.
    assert_eq!(e.toggle_pause(), Some(false));
    assert!(e.playing && !e.paused);
    assert!(!e.row_preview_active());
    assert!(!e.paused_preview_resumable());
    assert_eq!(e.mode, PlayMode::Song);
    assert_eq!(e.row, saved_row);
    assert_eq!(e.tick, saved_tick);
    assert_eq!(e.frames_left, saved_frames);
    assert!(e.row_preview.is_none());
}

#[test]
fn seek_paused_row_moves_transport_and_retargets_previewed_pause() {
    let mut m = row_preview_module();
    m.patterns[0].resize_rows(16, 2);
    for (row, note) in [(0usize, 49u8), (2usize, 49u8), (9usize, 61u8)] {
        m.patterns[0].set(
            row,
            0,
            2,
            Cell {
                note,
                instrument: 1,
                ..Cell::default()
            },
        );
    }
    let mut e = Engine::new(m.clone(), 44100);
    e.play_song(0, 0);
    e.render(&mut vec![0.0f32; 2 * 3000]);
    assert_eq!(e.toggle_pause(), Some(true));
    let elapsed = e.elapsed_seconds;
    assert_eq!(e.channel_note(0), 49);

    // Wrong pattern or out-of-range rows are ignored.
    assert!(!e.seek_paused_row(1, 9));
    assert!(!e.seek_paused_row(0, 16));
    // Seeking moves the paused transport and runs the destination row's
    // tick zero (still silent and paused, without advancing song time).
    assert!(e.seek_paused_row(0, 9));
    assert_eq!((e.row, e.tick), (9, 0));
    assert!(e.playing && e.paused);
    assert_eq!(e.channel_note(0), 61);
    assert_eq!(e.elapsed_seconds, elapsed);
    // Resuming starts playing from the new row.
    assert_eq!(e.toggle_pause(), Some(false));
    assert_eq!((e.row, e.tick), (9, 0));
    e.render(&mut vec![0.0f32; 2 * 64]);
    assert_eq!(e.row, 9);
    assert!(e.elapsed_seconds > elapsed);

    // A paused click audition borrows the transport; retargeting finishes
    // the audition and moves the paused snapshot, so Space resumes there.
    let mut e = Engine::new(m.clone(), 44100);
    e.play_song(0, 0);
    e.render(&mut vec![0.0f32; 2 * 3000]);
    assert_eq!(e.toggle_pause(), Some(true));
    assert!(e.play_row_preview(0, 2, 0, 1).is_some());
    assert!(e.paused_preview_resumable());
    assert!(
        !e.seek_paused_row(0, 9),
        "an active audition blocks a direct seek"
    );
    assert!(e.retarget_paused_row(0, 9));
    assert!(e.playing && e.paused);
    assert!(!e.row_preview_active());
    assert!(!e.paused_preview_resumable());
    assert_eq!((e.row, e.tick), (9, 0));
    assert_eq!(e.channel_note(0), 61);
    assert_eq!(e.toggle_pause(), Some(false));
    assert_eq!((e.row, e.tick), (9, 0));

    // An audition started from stopped transport is left alone by retarget.
    let mut e = Engine::new(m, 44100);
    assert!(e.play_row_preview(0, 2, 0, 1).is_some());
    assert!(!e.retarget_paused_row(0, 9));
    assert!(e.row_preview_active());
}

#[test]
fn row_preview_tone_portamento_glides_from_previous_note() {
    let mut m = row_preview_module();
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        1,
        0,
        2,
        Cell {
            note: 61,
            instrument: 1,
            effect: FX_TONE_PORTA,
            param: 0x20,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    let cell = e
        .play_row_preview(0, 1, 0, 1)
        .expect("tone porta row previews");
    assert_eq!(cell.note, 61);
    assert!(
        e.channels[0].active,
        "tone porta must have a sounding voice"
    );
    let mut buf = vec![0.0f32; 2 * 1024];
    e.render(&mut buf);
    assert!(
        buf.iter().any(|v| v.abs() > 0.01),
        "tone porta preview should be audible"
    );
    // It starts near the previous note's pitch and glides toward the target.
    let start_period = e.channels[0].final_period;
    let target = note_period(e.module.linear(), 61, e.channels[0].finetune);
    assert!(
            start_period > target,
            "portamento should glide upward from the previous note: start={start_period} target={target}"
        );
}

#[test]
fn row_preview_inherits_instrument_and_rejects_empty_cells() {
    let mut m = row_preview_module();
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            instrument: 2,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        1,
        0,
        2,
        Cell {
            note: 49,
            instrument: 0,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    let cell = e.play_row_preview(0, 1, 0, 1).unwrap();
    assert_eq!(cell.instrument, 2, "previous channel instrument applies");
    let mut m2 = row_preview_module();
    m2.patterns[0].set(0, 0, 2, Cell::default());
    let mut e2 = Engine::new(m2, 44100);
    assert!(e2.play_row_preview(0, 0, 0, 1).is_none());
    assert!(!e2.playing);
}

#[test]
fn preview_applies_volume_and_pan_envelopes() {
    let mut m = Module::new(2);
    m.instruments[0] = Instrument {
        name: "S".into(),
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "dc".into(),
            data: vec![0.5; 64].into(),
            volume: 64,
            loop_start: 0,
            loop_length: 64,
            loop_type: LoopType::Forward,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    let rms =
        |buf: &[f32]| -> f32 { (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt() };
    let mut e = Engine::new(m.clone(), 44100);
    e.preview_note_on(1, 49);
    let mut flat = vec![0.0f32; 2 * 10000];
    e.render(&mut flat);
    let flat_rms = rms(&flat);
    assert!(flat_rms > 0.01);

    // A volume envelope that drops to zero after one tick must reduce preview output.
    m.instruments[0].vol_env = Envelope {
        points: vec![(0, 64), (1, 0)],
        flags: 0x01,
        ..Envelope::default()
    };
    let mut e = Engine::new(m.clone(), 44100);
    e.preview_note_on(1, 49);
    let mut shaped = vec![0.0f32; 2 * 10000];
    e.render(&mut shaped);
    assert!(
        rms(&shaped) < flat_rms * 0.45,
        "volume envelope should shape preview: flat={flat_rms} shaped={}",
        rms(&shaped)
    );

    // A hard-right panning envelope must push preview output to the right channel.
    m.instruments[0].vol_env = Envelope::default();
    m.instruments[0].pan_env = Envelope {
        points: vec![(0, 64), (63, 64)],
        flags: 0x01,
        ..Envelope::default()
    };
    let mut e = Engine::new(m, 44100);
    e.preview_note_on(1, 49);
    let mut panned = vec![0.0f32; 2 * 2000];
    e.render(&mut panned);
    let left: f32 = panned.iter().step_by(2).map(|v| v.abs()).sum();
    let right: f32 = panned.iter().skip(1).step_by(2).map(|v| v.abs()).sum();
    assert!(
        right > left * 4.0,
        "panning envelope should shift preview right: L={left} R={right}"
    );
}

fn dc_module() -> Module {
    let mut m = Module::new(1);
    m.channels = 1;
    m.speed = 1;
    m.bpm = 255;
    m.orders = vec![0];
    m.patterns[0] = Pattern::new(1, 1);
    m.instruments[0] = Instrument {
        sample_map: [0; 96],
        samples: vec![Sample {
            data: vec![0.2; 64].into(),
            volume: 64,
            loop_start: 0,
            loop_length: 64,
            loop_type: LoopType::Forward,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    m.patterns[0].set(
        0,
        0,
        1,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    m
}

#[test]
fn master_and_channel_volume_scale_output() {
    let m = dc_module();
    let sample = |master: u8, ch: u8| -> f32 {
        let mut e = Engine::new(m.clone(), 44100);
        e.set_master_volume(master);
        e.set_channel_volume(0, ch);
        e.play_song(0, 0);
        let mut buf = vec![0.0f32; 2 * 128];
        e.render(&mut buf);
        buf[buf.len() - 2].abs()
    };
    let base = sample(100, 100);
    assert!(base > 0.05, "base level too low: {base}");
    // Values stay below the limiter ceiling, so scaling is linear.
    assert!((sample(200, 100) - base * 2.0).abs() < 1e-4);
    assert!((sample(50, 100) - base * 0.5).abs() < 1e-4);
    assert!(sample(0, 100) < 1e-6);
    assert!(sample(100, 0) < 1e-6);
    assert!((sample(100, 50) - base * 0.5).abs() < 1e-4);
    assert!((sample(100, 200) - base * 2.0).abs() < 1e-4);
    assert!((sample(50, 50) - base * 0.25).abs() < 1e-4);
}

#[test]
fn mixer_setters_sync_to_song_state_and_load_per_module() {
    let mut e = Engine::new(Module::new(2), 44100);
    assert_eq!(e.master_volume, DEFAULT_MASTER_VOLUME);
    assert!(e
        .channel_volume
        .iter()
        .all(|&v| v == DEFAULT_CHANNEL_VOLUME));
    e.set_master_volume(250);
    assert_eq!(e.master_volume, MAX_MASTER_VOLUME);
    e.adjust_master_volume(-50);
    assert_eq!(e.master_volume, 150);
    e.adjust_master_volume(-999);
    assert_eq!(e.master_volume, 0);
    e.set_master_volume(125);
    e.set_channel_volume(1, 255);
    assert_eq!(e.channel_volume[1], MAX_CHANNEL_VOLUME);
    e.adjust_channel_volume(1, -75);
    assert_eq!(e.channel_volume[1], 125);
    e.set_channel_volume(3, 80);
    e.set_channel_pan(1, 20);
    e.set_channel_width(1, 150);
    e.set_channel_mute(0, true);
    e.set_channel_solo(2, true);
    e.set_limiter_enabled(false);
    e.set_limiter_ceiling(LIMITER_CEILING_PRESETS[2]);

    // Every mixer/limiter change is mirrored into the song's stored mixer.
    assert_eq!(e.module.mixer.master_volume, 125);
    assert_eq!(e.module.mixer.channel_volume[1], 125);
    assert_eq!(e.module.mixer.channel_volume[3], 80);
    assert_eq!(e.module.mixer.channel_pan[1], 20);
    assert_eq!(e.module.mixer.channel_width[1], 150);
    assert!(e.module.mixer.mute[0]);
    assert!(e.module.mixer.solo[2]);
    assert!(!e.module.mixer.limiter_enabled);
    assert!((e.module.mixer.limiter_ceiling - LIMITER_CEILING_PRESETS[2]).abs() < 1e-6);

    let snap = e.mix_snapshot();
    let mut loaded = Engine::new(Module::new(4), 44100);
    loaded.apply_mix_snapshot(&snap);
    assert_eq!(loaded.master_volume, 125);
    assert_eq!(loaded.channel_volume[1], 125);
    assert_eq!(loaded.channel_volume[3], 80);
    assert!(loaded.mute[0]);
    assert!(loaded.solo[2]);

    // A fresh engine starts with the mixer/limiter stored on that module.
    let mut stored = Module::new(2);
    stored.mixer = e.module.mixer;
    let fresh = Engine::new(stored.clone(), 44100);
    assert_eq!(fresh.master_volume, 125);
    assert_eq!(fresh.channel_volume[1], 125);
    assert_eq!(fresh.channel_pan[1], 20);
    assert!(fresh.mute[0]);
    assert!(fresh.solo[2]);
    assert!(!fresh.limiter_enabled());
    assert!((fresh.limiter_ceiling() - LIMITER_CEILING_PRESETS[2]).abs() < 1e-6);

    // Loading a module without stored mixer data starts from defaults instead
    // of carrying the previous song's mixer; loading stored data restores it.
    e.set_module(build_demo_song());
    assert_eq!(e.master_volume, DEFAULT_MASTER_VOLUME);
    assert!(e
        .channel_volume
        .iter()
        .all(|&v| v == DEFAULT_CHANNEL_VOLUME));
    assert!(e.channel_pan.iter().all(|&v| v == DEFAULT_CHANNEL_PAN));
    assert!(e.channel_width.iter().all(|&v| v == DEFAULT_CHANNEL_WIDTH));
    assert!(!e.mute[0]);
    assert!(!e.solo[2]);
    assert!(e.limiter_enabled());
    assert!((e.limiter_ceiling() - LIMITER_CEILING).abs() < 1e-6);

    e.set_module(stored);
    assert_eq!(e.master_volume, 125);
    assert_eq!(e.channel_volume[1], 125);
    assert_eq!(e.channel_pan[1], 20);
    assert!(e.mute[0]);
    assert!(e.solo[2]);
    assert!(!e.limiter_enabled());
    assert!((e.limiter_ceiling() - LIMITER_CEILING_PRESETS[2]).abs() < 1e-6);
}

#[test]
fn stored_song_mixer_and_limiter_apply_to_offline_render() {
    let m = dc_module();
    let render = |master: u8, limiter: bool| -> f32 {
        let mut m = m.clone();
        m.mixer.master_volume = master;
        m.mixer.limiter_enabled = limiter;
        let buf = render_module(&m, 44100, 0.05);
        buf.iter().fold(0.0f32, |p, &v| p.max(v.abs()))
    };
    let base = render(100, true);
    let half = render(50, true);
    assert!(base > 0.05);
    assert!((half - base * 0.5).abs() < 1e-3, "base={base} half={half}");
}

#[test]
fn engine_renders_demo_audio() {
    let m = build_demo_song();
    let out = render_module(&m, 44100, 20.0);
    assert!(out.len() > 44100 * 2, "should render at least a second");
    let peak = out.iter().cloned().fold(0.0f32, |a, b| a.max(b.abs()));
    let rms = (out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32).sqrt();
    assert!(peak > 0.05, "peak too low: {peak}");
    assert!(rms > 0.005, "rms too low: {rms}");
    assert!(
        peak <= LIMITER_CEILING + 1e-4,
        "output must stay under the limiter ceiling: {peak}"
    );
    assert!(out.iter().all(|x| x.is_finite()));
}

#[test]
fn lookahead_limiter_keeps_peaks_below_ceiling_without_waveshaping() {
    let mut m = Module::new(1);
    m.channels = 1;
    m.speed = 1;
    m.bpm = 255;
    m.orders = vec![0];
    m.patterns[0] = Pattern::new(1, 1);
    let data: Vec<f32> = (0..64)
        .map(|i| (i as f32 * std::f32::consts::TAU / 64.0).sin())
        .collect();
    m.instruments[0] = Instrument {
        sample_map: [0; 96],
        samples: vec![Sample {
            data: data.into(),
            volume: 64,
            loop_start: 0,
            loop_length: 64,
            loop_type: LoopType::Forward,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    m.patterns[0].set(
        0,
        0,
        1,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    let render = |master: u8| -> Vec<f32> {
        let mut e = Engine::new(m.clone(), 44100);
        e.set_master_volume(master);
        e.play_song(0, 0);
        let mut buf = vec![0.0f32; 2 * 4096];
        e.render(&mut buf);
        buf
    };
    let low = render(50);
    let high = render(200);
    assert!(low.iter().all(|x| x.abs() < LIMITER_CEILING));
    assert!(high.iter().all(|x| x.abs() <= LIMITER_CEILING + 1e-5));
    assert!(high.iter().any(|x| x.abs() > LIMITER_CEILING * 0.9));

    // The overdriven signal keeps the clean waveform shape: the limiter
    // applies a smooth gain envelope instead of clipping peaks.
    let mut min_ratio = f32::INFINITY;
    let mut max_ratio = 0.0f32;
    for i in 500..4000 {
        let l = low[i * 2].abs();
        if l > 0.05 {
            let ratio = high[i * 2].abs() / l;
            min_ratio = min_ratio.min(ratio);
            max_ratio = max_ratio.max(ratio);
        }
    }
    assert!(min_ratio > 0.0);
    assert!(
        max_ratio / min_ratio < 1.02,
        "limiter should not waveshape the waveform: ratio {min_ratio}..{max_ratio}"
    );
}

#[test]
fn audio_monitor_tracks_peak_counters_and_limiter_settings() {
    let mut m = Module::new(1);
    m.channels = 1;
    m.speed = 1;
    m.bpm = 255;
    m.orders = vec![0];
    m.patterns[0] = Pattern::new(1, 1);
    let data: Vec<f32> = (0..64)
        .map(|i| (i as f32 * std::f32::consts::TAU / 64.0).sin())
        .collect();
    m.instruments[0] = Instrument {
        sample_map: [0; 96],
        samples: vec![Sample {
            data: data.into(),
            volume: 64,
            loop_start: 0,
            loop_length: 64,
            loop_type: LoopType::Forward,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    m.patterns[0].set(
        0,
        0,
        1,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    let rendered = |enabled: bool, ceiling: Option<f32>| -> (Engine, Vec<f32>) {
        let mut e = Engine::new(m.clone(), 44100);
        e.set_master_volume(200);
        e.set_limiter_enabled(enabled);
        if let Some(c) = ceiling {
            e.set_limiter_ceiling(c);
        }
        e.reset_audio_counters();
        e.play_song(0, 0);
        let mut buf = vec![0.0f32; 2 * 4096];
        e.render(&mut buf);
        (e, buf)
    };

    // Default limiter: pre-limiter peak is visible, hits are counted, no
    // hard clips reach the output, and the ceiling is respected.
    let (eng, buf) = rendered(true, None);
    assert!(eng.limiter_enabled());
    assert!(
        eng.limiter_hits > 0,
        "limiter should report hits on overdrive"
    );
    assert_eq!(eng.hard_clip_frames, 0);
    assert!(
        eng.meter_peak() > 1.0,
        "pre-limiter peak should expose overdrive: {}",
        eng.meter_peak()
    );
    let out_peak = buf.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    assert!(out_peak <= LIMITER_CEILING + 1e-5, "peak {out_peak}");
    assert_eq!(eng.limiter_ceiling_preset(), 0);
    assert!((eng.limiter_ceiling_db() - (-0.2)).abs() < 0.05);

    // Bypassed limiter: output is hard-clamped and over-range frames are
    // counted as hard clips instead of limiter hits.
    let (mut bypassed, buf) = rendered(false, None);
    assert!(!bypassed.limiter_enabled());
    assert_eq!(bypassed.limiter_hits, 0);
    assert!(bypassed.hard_clip_frames > 0);
    let bypass_peak = buf.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    assert!(bypass_peak <= 1.0 + 1e-6 && bypass_peak > 0.99);

    // Ceiling presets change the limiter threshold and UI selection.
    let (mut quiet, buf) = rendered(true, Some(LIMITER_CEILING_PRESETS[3]));
    assert_eq!(quiet.limiter_ceiling_preset(), 3);
    assert!((quiet.limiter_ceiling_db() - (-6.0)).abs() < 0.05);
    let quiet_peak = buf.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    assert!(quiet_peak <= LIMITER_CEILING_PRESETS[3] + 1e-5);
    assert!(quiet.limiter_hits > 0);
    assert_eq!(quiet.hard_clip_frames, 0);

    quiet.reset_audio_counters();
    assert_eq!(quiet.limiter_hits, 0);
    assert_eq!(quiet.hard_clip_frames, 0);

    // Limiter settings survive rate reconfiguration and song restart.
    quiet.set_mix_rate(48000);
    quiet.play_song(0, 0);
    assert!(quiet.limiter_enabled());
    assert!((quiet.limiter_ceiling() - LIMITER_CEILING_PRESETS[3]).abs() < 1e-6);
    bypassed.set_mix_rate(48000);
    bypassed.play_song(0, 0);
    assert!(!bypassed.limiter_enabled());
}

#[test]
fn dsp_load_tracks_render_time_against_buffer_budget() {
    let mut e = Engine::new(Module::new(1), 44100);
    assert_eq!(e.dsp_load, 0.0);
    // 10 ms of work for a 1 s buffer (44100 frames) = 1% sample; first
    // EMA step is 20% of that.
    e.note_render_time(Duration::from_millis(10), 44100);
    assert!(e.dsp_load > 0.0 && e.dsp_load < 0.01);
    for _ in 0..40 {
        e.note_render_time(Duration::from_millis(10), 44100);
    }
    let steady = e.dsp_load;
    assert!((steady - 0.01).abs() < 0.002, "steady load {steady}");
    e.note_render_time(Duration::from_secs(1), 44100);
    assert!(e.dsp_load > steady, "heavy render should raise load");
    assert!(e.dsp_load <= 9.99 + 1e-4);
    // Zero-frame reports are ignored.
    let before = e.dsp_load;
    e.note_render_time(Duration::from_secs(1), 0);
    assert_eq!(e.dsp_load, before);
}

#[test]
fn audio_monitor_peak_display_is_held_and_throttled() {
    let mut e = Engine::new(dc_module(), 44100);
    assert!(e.meter_peak_db() <= -99.0);
    e.play_song(0, 0);
    let mut buf = vec![0.0f32; 2 * 4096];
    e.render(&mut buf);
    assert!(
        e.meter_peak_db() <= -99.0,
        "display should wait for the 8 Hz refresh interval"
    );
    e.render(&mut buf);
    let db = e.meter_peak_db();
    assert!(db < -10.0 && db > -20.0, "held peak dB={db}");
    // A short block between refresh ticks must leave the readout untouched.
    let mut tiny = vec![0.0f32; 2 * 128];
    e.render(&mut tiny);
    assert_eq!(e.meter_peak_db(), db);
    // After stopping, the readout refreshes and falls quickly.
    e.stop();
    let mut silence = vec![0.0f32; 2 * 5000];
    e.render(&mut silence);
    e.render(&mut silence);
    assert!(
        e.meter_peak_db() < db,
        "stopped peak should decay on the next refresh: {db} -> {}",
        e.meter_peak_db()
    );
}

#[test]
fn preview_stops_playhead_when_volume_envelope_reaches_silence() {
    let mut m = Module::new(1);
    m.instruments[0] = Instrument {
        sample_map: [0; 96],
        samples: vec![Sample {
            data: vec![0.5; 4].into(),
            volume: 64,
            loop_start: 0,
            loop_length: 4,
            loop_type: LoopType::Forward,
            bits: 16,
            ..Sample::default()
        }],
        vol_env: Envelope {
            points: vec![(0, 64), (1, 0)],
            flags: 0x01, // On, no sustain/loop
            ..Envelope::default()
        },
        ..Instrument::default()
    };
    let mut e = Engine::new(m, 8000);
    e.preview_note_on(1, 49);
    assert!(e.preview_sample_pos(1, 0).is_some());
    let mut buf = vec![0.0f32; 2 * 500];
    e.render(&mut buf);
    assert!(
        e.preview_sample_pos(1, 0).is_none(),
        "silent looped preview must stop once its envelope ends"
    );
}

#[test]
fn preview_sample_pos_tracks_and_wraps_loops() {
    let mut m = Module::new(1);
    m.instruments[0] = Instrument {
        sample_map: [0; 96],
        samples: vec![Sample {
            data: vec![0.25, -0.25, 0.25, -0.25].into(),
            volume: 64,
            loop_start: 0,
            loop_length: 4,
            loop_type: LoopType::None,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    // One-shot: position advances and disappears after the sample ends.
    let mut e = Engine::new(m.clone(), 8363);
    e.preview_sample_on(1, 0, 49);
    assert_eq!(e.preview_sample_pos(1, 0), Some(0.0));
    let mut buf = [0.0f32; 4];
    e.render(&mut buf); // 2 frames -> pos 2
    let p = e.preview_sample_pos(1, 0).expect("one-shot preview active");
    assert!((p - 2.0).abs() < 0.01, "one-shot pos was {p}");
    let mut buf = [0.0f32; 2 * 8];
    e.render(&mut buf);
    assert_eq!(e.preview_sample_pos(1, 0), None);

    // Forward loop wraps the playhead inside the loop region.
    m.instruments[0].samples[0].loop_type = LoopType::Forward;
    let mut e = Engine::new(m.clone(), 8363);
    e.preview_sample_on(1, 0, 49);
    let mut buf = vec![0.0f32; 2 * 6];
    e.render(&mut buf); // raw pos 6 -> 6 mod 4 = 2
    let p = e.preview_sample_pos(1, 0).expect("forward loop active");
    assert!((p - 2.0).abs() < 0.01, "forward loop pos was {p}");

    // Ping-pong loop bounces back inside the loop region.
    m.instruments[0].samples[0].loop_type = LoopType::PingPong;
    let mut e = Engine::new(m, 8363);
    e.preview_sample_on(1, 0, 49);
    let mut buf = vec![0.0f32; 2 * 6];
    e.render(&mut buf); // raw pos 6 -> bounce 1
    let p = e
        .preview_sample_pos(1, 0)
        .expect("ping-pong preview active");
    assert!((p - 1.0).abs() < 0.01, "ping-pong pos was {p}");
    assert_eq!(e.preview_sample_pos(2, 0), None);
}

#[test]
fn preview_sample_on_at_starts_and_seek_moves_frame() {
    let mut m = Module::new(1);
    m.instruments[0] = Instrument {
        sample_map: [0; 96],
        samples: vec![Sample {
            data: vec![0.25; 100].into(),
            volume: 64,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    let mut e = Engine::new(m, 8363);
    e.preview_sample_on_at(1, 0, 49, 40.0);
    assert_eq!(e.preview_sample_pos(1, 0), Some(40.0));
    let mut buf = vec![0.0f32; 2 * 6];
    e.render(&mut buf); // 6 output frames at 1:1 step
    let p = e.preview_sample_pos(1, 0).unwrap();
    assert!((p - 46.0).abs() < 0.01, "pos was {p}");

    assert!(e.seek_preview_frame(1, 0, 80.0));
    assert!((e.preview_sample_pos(1, 0).unwrap() - 80.0).abs() < 0.01);
    assert!(!e.seek_preview_frame(2, 0, 10.0));
    assert!(!e.seek_preview_frame(1, 1, 10.0));
    assert!((e.preview_sample_pos(1, 0).unwrap() - 80.0).abs() < 0.01);
    // Clamped to the sample bounds.
    assert!(e.seek_preview_frame(1, 0, 999.0));
    assert!((e.preview_sample_pos(1, 0).unwrap() - 99.0).abs() < 0.01);
    assert!(e.seek_preview_frame(1, 0, -5.0));
    assert_eq!(e.preview_sample_pos(1, 0), Some(0.0));

    // Starting past the end clamps to the last frame; plain preview starts at 0.
    e.preview_sample_on_at(1, 0, 49, 500.0);
    assert!((e.preview_sample_pos(1, 0).unwrap() - 99.0).abs() < 0.01);
    e.preview_sample_on(1, 0, 49);
    assert_eq!(e.preview_sample_pos(1, 0), Some(0.0));
}

#[test]
fn volume_and_panning_effects() {
    let mut m = Module::new(2);
    m.instruments[0] = Instrument {
        name: "S".into(),
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "dc".into(),
            data: vec![0.5; 10000].into(),
            volume: 64,
            loop_start: 0,
            loop_length: 10000,
            loop_type: LoopType::Forward,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    // Row 0: note C-4, instrument 1, volume 64, set panning hard left (80 = 0x50? no 0x00 left)
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            volume: 0x50,
            effect: FX_SET_PANNING,
            param: 0x00,
            ..Cell::default()
        },
    );
    // Row 1: volume slide down 0x10 (down 0? 0x10 = up 1). Use 0x02 down.
    m.patterns[0].set(
        1,
        0,
        2,
        Cell {
            instrument: 0,
            volume: 0,
            effect: FX_VOLUME_SLIDE,
            param: 0x02,
            ..Cell::default()
        },
    );
    m.speed = 3;
    m.bpm = 125;
    let mut e = Engine::new(m, 44100);
    e.play_pattern(0, 0);
    let mut buf = vec![0.0f32; 2 * 5000];
    e.render(&mut buf);
    let left: f32 = buf.iter().step_by(2).map(|x| x.abs()).fold(0.0, f32::max);
    let right: f32 = buf
        .iter()
        .skip(1)
        .step_by(2)
        .map(|x| x.abs())
        .fold(0.0, f32::max);
    assert!(left > 0.05, "left channel should have signal, got {left}");
    assert!(
        left > right * 4.0,
        "hard-left panning should suppress right: L={left} R={right}"
    );
}

#[test]
fn position_jump_out_of_range_wraps_to_order_zero() {
    let mut m = Module::new(2);
    m.speed = 1;
    m.bpm = 255;
    m.patterns.push(Pattern::new(4, 2));
    m.patterns[1].resize_rows(4, 2);
    m.orders = vec![0, 1];
    // Start at order 1; B40 is beyond the order list and must wrap to 0.
    m.patterns[0].resize_rows(4, 2);
    m.patterns[1].set(
        0,
        0,
        2,
        Cell {
            effect: FX_POSITION_JUMP,
            param: 0x40,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    e.stop_at_end = true;
    e.play_song(1, 0);
    e.advance_tick();
    assert!(e.playing, "out-of-range Bxx should wrap, not end the song");
    assert_eq!((e.song_pos, e.row), (0, 0));
}

#[test]
fn position_jump_and_break_combine_regardless_of_channel_order() {
    let mut m = Module::new(2);
    m.speed = 1;
    m.bpm = 255;
    m.patterns[0].resize_rows(4, 2);
    m.patterns.push(Pattern::new(4, 2));
    m.orders = vec![0, 1];
    // Pattern break on the lower-numbered channel, position jump on the next.
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            effect: FX_PATTERN_BREAK,
            param: 0x02,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        0,
        1,
        2,
        Cell {
            effect: FX_POSITION_JUMP,
            param: 0x01,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    e.play_song(0, 0);
    e.advance_tick();
    assert_eq!((e.song_pos, e.row), (1, 2));
}

#[test]
fn jam_mode_loops_clip_and_switches_on_queue() {
    let mut m = Module::new(2);
    m.speed = 1;
    m.bpm = 250;
    m.patterns[0].resize_rows(4, 2);
    m.patterns.push(Pattern::new(4, 2));
    m.orders = vec![0, 1];
    let mut e = Engine::new(m, 50000);
    e.play_jam(0);
    assert_eq!(e.mode, PlayMode::Jam);
    assert_eq!((e.song_pos, e.row), (0, 0));
    // Play through all 4 rows: the clip must loop on itself.
    for _ in 0..4 {
        e.advance_tick();
    }
    assert_eq!((e.song_pos, e.row), (0, 0));
    assert!(e.playing);
    // Queue clip 1 and let the current clip reach its boundary.
    e.queue_jam_order(1);
    assert_eq!(e.queued_jam_order, Some(1));
    e.advance_tick(); // row 1
    e.advance_tick(); // row 2
    e.advance_tick(); // row 3
    e.advance_tick(); // boundary -> queued clip 1
    assert_eq!((e.song_pos, e.row), (1, 0));
    assert_eq!(e.queued_jam_order, None);
    // Clip 1 loops until another clip is queued or launched.
    for _ in 0..4 {
        e.advance_tick();
    }
    assert_eq!((e.song_pos, e.row), (1, 0));
    e.play_jam(0);
    assert_eq!((e.song_pos, e.row), (0, 0));
}

#[test]
fn jam_quantize_bar16_and_auto_chain_switch_clips() {
    let mut m = Module::new(4);
    m.speed = 1;
    m.orders = vec![0, 1];
    m.patterns = vec![Pattern::new(64, 4), Pattern::new(64, 4)];
    let mut e = Engine::new(m, 44100);
    e.jam_quantize = JamQuantize::Bar16;
    e.play_jam(0);
    assert_eq!((e.song_pos, e.row), (0, 0));
    e.queue_jam_order(1);
    for _ in 0..15 {
        e.advance_tick();
    }
    assert_eq!((e.song_pos, e.row), (0, 15));
    e.advance_tick(); // hits row 16 -> switches mid-pattern to clip 1
    assert_eq!((e.song_pos, e.row), (1, 0));
    assert_eq!(e.queued_jam_order, None);

    // Auto-chain advances to clip 0 at end of clip 1 without queuing.
    e.jam_auto_chain = true;
    for _ in 0..64 {
        e.advance_tick();
    }
    assert_eq!((e.song_pos, e.row), (0, 0));
}

/// The last 48 non-zero samples before silence are small: the fade is
/// far lower than any audible signal level.
fn assert_ends_quietly(buf: &[f32]) {
    let last = buf.iter().rposition(|&v| v != 0.0).expect("some audio");
    let tail = &buf[last.saturating_sub(47)..=last];
    let peak = tail.iter().fold(0.0f32, |m, &v| m.max(v.abs()));
    assert!(peak < 0.2, "cut instead of faded: last samples peak {peak}");
}

/// Frames the post-cut fade lasts at the engine's rate.
fn fade_frames(e: &Engine) -> usize {
    ((e.mix_rate as f32 * STOP_FADE_SECS).round() as u32).max(64) as usize
}

#[test]
fn stop_pauses_and_auditions_fade_out_instead_of_clicking() {
    let mut e = Engine::new(build_demo_song(), 50000);
    e.play_song(0, 0);
    let mut buf = vec![0.0f32; 2 * 4096];
    e.render(&mut buf);
    let loud = buf.iter().filter(|&&v| v.abs() > 1e-3).count();
    assert!(loud > 100, "the demo song must be audible");

    // A hard stop keeps rendering the last sample gliding to zero.
    e.stop();
    assert!(!e.playing);
    assert!(e.stop_fade_active());
    buf.fill(1.0);
    e.render(&mut buf);
    let fade = fade_frames(&e);
    // The limiter's lookahead is still carrying real audio when the
    // fade starts; afterwards everything is exactly silent.
    assert!(buf[..2 * fade].iter().any(|&v| v != 0.0));
    assert!(
        buf[2 * (fade + 128)..].iter().all(|&v| v == 0.0),
        "silence after the fade"
    );
    // No click: the sound does not jump from full level to silence but
    // creeps into it. A cut would end on samples as large as the signal.
    assert_ends_quietly(&buf);
    assert!(!e.stop_fade_active(), "fade finished");
    // Stopping again from silence fades nothing.
    e.stop();
    assert!(!e.stop_fade_active());
    buf.fill(1.0);
    e.render(&mut buf);
    assert!(buf.iter().all(|&v| v == 0.0));

    // Pause fades the same way and resuming continues.
    e.play_song(0, 0);
    buf.fill(0.0);
    e.render(&mut buf);
    assert_eq!(e.toggle_pause(), Some(true));
    assert!(e.stop_fade_active());
    buf.fill(1.0);
    e.render(&mut buf);
    assert!(buf[..2 * fade].iter().any(|&v| v != 0.0));
    assert!(buf[2 * (fade + 128)..].iter().all(|&v| v == 0.0));
    assert_ends_quietly(&buf);

    // A finished audition also fades instead of being cut.
    e.stop();
    e.preview_note_on(1, 60);
    buf.fill(0.0);
    e.render(&mut buf);
    assert!(buf.iter().any(|&v| v.abs() > 1e-3), "audition sounds");
    e.stop_preview();
    assert!(e.stop_fade_active());
    buf.fill(1.0);
    e.render(&mut buf);
    assert!(buf[..2 * fade].iter().any(|&v| v != 0.0));
    assert!(buf[2 * (fade + 128)..].iter().all(|&v| v == 0.0));
    assert_ends_quietly(&buf);
}

#[test]
fn pause_freezes_transport_and_resume_continues() {
    let m = build_demo_song();
    let mut e = Engine::new(m, 50000);
    e.play_song(0, 0);
    let mut buf = vec![0.0f32; 2 * 4096];
    e.render(&mut buf);
    assert!(buf.iter().any(|&v| v.abs() > 1e-5));
    let elapsed = e.elapsed_seconds;
    let row = e.row;
    let tick = e.tick;
    let frames_left = e.frames_left;
    let pos0: Vec<f64> = e.channels.iter().map(|c| c.pos).collect();
    let note0 = e.channel_note(0);
    assert_eq!(e.toggle_pause(), Some(true));
    assert!(e.paused);
    // Paused render is silent (no preview active) apart from the short
    // click-free fade of the sound that was playing, and changes no state.
    buf.fill(1.0);
    e.render(&mut buf);
    assert!(buf[2 * fade_frames(&e)..].iter().all(|&v| v == 0.0));
    assert!(!e.stop_fade_active(), "the fade is over after one block");
    buf.fill(1.0);
    e.render(&mut buf);
    assert!(buf.iter().all(|&v| v == 0.0));
    assert_eq!(e.elapsed_seconds, elapsed);
    assert_eq!((e.row, e.tick), (row, tick));
    assert_eq!(e.frames_left, frames_left);
    for (c, p) in e.channels.iter().zip(pos0.iter()) {
        assert_eq!(c.pos, *p);
    }
    assert_eq!(e.channel_note(0), note0);
    // Resuming continues from the exact same point and produces audio again.
    assert_eq!(e.toggle_pause(), Some(false));
    assert!(!e.paused);
    buf.fill(0.0);
    e.render(&mut buf);
    assert!(buf.iter().any(|&v| v.abs() > 1e-5));
    assert!(e.elapsed_seconds > elapsed);
    assert!(e.channels.iter().zip(pos0.iter()).any(|(c, p)| c.pos != *p));
    // Stopping clears pause; toggling while stopped does nothing.
    e.toggle_pause();
    assert!(e.paused);
    e.stop();
    assert!(!e.paused);
    assert_eq!(e.toggle_pause(), None);
}

#[test]
fn arranger_lanes_resolve_per_channel_in_song_and_jam() {
    let mut m = Module::new(2);
    m.speed = 1;
    m.bpm = 250;
    m.patterns[0].resize_rows(4, 2);
    m.patterns.push(Pattern::new(4, 2));
    m.orders = vec![0];
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    // Slate channel 1 primary empty; source pattern 1 carries a note there.
    m.patterns[1].set(
        0,
        1,
        2,
        Cell {
            note: 53,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.set_lane_ref(0, 1, LaneRef::Pattern(1));
    let mut e = Engine::new(m, 50000);
    e.play_song(0, 0);
    assert_eq!(e.channel_note(0), 49);
    assert_eq!(e.channel_note(1), 53);
    // Same resolution applies to Live Jam clips.
    e.play_jam(0);
    assert_eq!(e.channel_note(0), 49);
    assert_eq!(e.channel_note(1), 53);
    // Muting a lane drops only that channel's row trigger.
    {
        let m = &mut e.module;
        m.set_lane_ref(0, 0, LaneRef::Off);
    }
    e.play_song(0, 0);
    assert_eq!(e.channel_note(0), 0);
    assert_eq!(e.channel_note(1), 53);
}

#[test]
fn pattern_delay_repeats_row_without_retriggering_notes() {
    let mut m = Module::new(2);
    m.speed = 1;
    m.bpm = 255;
    m.patterns[0].resize_rows(4, 2);
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            effect: FX_EXTENDED,
            param: 0xE2,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    e.play_song(0, 0);
    let mut rows = vec![e.row];
    for _ in 0..5 {
        e.advance_tick();
        rows.push(e.row);
    }
    // Row 0 is played once plus two extra repeats (EE2), then row 1.
    assert_eq!(rows, vec![0, 0, 0, 1, 2, 3], "rows: {rows:?}");
}

#[test]
fn position_jump_and_pattern_break_order() {
    let mut m = Module::new(2);
    m.speed = 1;
    m.bpm = 255;
    for _ in 0..4 {
        m.patterns.push(Pattern::new(4, 2));
    }
    m.patterns[0].resize_rows(4, 2);
    m.patterns[1].resize_rows(4, 2);
    m.patterns[2].resize_rows(4, 2);
    m.patterns[3].resize_rows(4, 2);
    m.orders = vec![0, 1, 2, 3];
    // Order 0 row 0 jumps to order 2; order 2 row 0 breaks to row 2 and
    // therefore continues at order 3 row 2.
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            effect: FX_POSITION_JUMP,
            param: 2,
            ..Cell::default()
        },
    );
    m.patterns[2].set(
        0,
        0,
        2,
        Cell {
            effect: FX_PATTERN_BREAK,
            param: 0x02,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    e.play_song(0, 0);
    e.advance_tick();
    assert_eq!(
        (e.song_pos, e.row),
        (2, 0),
        "Bxx should jump to order 2 row 0"
    );
    e.advance_tick();
    assert_eq!(
        (e.song_pos, e.row),
        (3, 2),
        "Dxx should break to row 2 of the next order"
    );
}

#[test]
fn pingpong_loop_keeps_playing() {
    let mut m = Module::new(2);
    m.instruments[0] = Instrument {
        name: "loop".into(),
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "sine".into(),
            data: (0..100).map(|i| ((i as f32) * 0.2).sin() * 0.5).collect(),
            volume: 64,
            loop_start: 0,
            loop_length: 100,
            loop_type: LoopType::PingPong,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    e.play_song(0, 0);
    let mut buf = vec![0.0f32; 2 * 44100];
    e.render(&mut buf);
    let tail_energy: f32 = buf[buf.len() - 4410..].iter().map(|x| x * x).sum();
    let peak = buf.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    assert!(
        peak > 0.05,
        "ping-pong loop should produce audio, peak={peak}"
    );
    assert!(
        tail_energy > 0.01,
        "ping-pong loop should still be sounding after one second"
    );
    assert!(buf.iter().all(|x| x.is_finite()));
}

#[test]
fn pattern_loop_and_break() {
    let mut m = Module::new(2);
    m.speed = 1;
    m.bpm = 255;
    // E60 at row 0 sets loop start, E61 at row 1 loops once, D03 at row 2 breaks to row 3 next order.
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            effect: FX_EXTENDED,
            param: 0x60,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        1,
        0,
        2,
        Cell {
            effect: FX_EXTENDED,
            param: 0x61,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        2,
        0,
        2,
        Cell {
            effect: FX_PATTERN_BREAK,
            param: 0x03,
            ..Cell::default()
        },
    );
    m.patterns.push(Pattern::new(64, 2));
    m.orders = vec![0, 1];
    let mut e = Engine::new(m, 44100);
    e.stop_at_end = true;
    e.play_song(0, 0);
    let mut visited = vec![(e.song_pos, e.row)];
    for _ in 0..8 {
        e.advance_tick();
        visited.push((e.song_pos, e.row));
    }
    // Row 0, 1 (loop back), 0, 1, 2 (break to next order row 3), 3, 4, 5.
    assert_eq!(
        &visited[..7],
        &[(0, 0), (0, 1), (0, 0), (0, 1), (0, 2), (1, 3), (1, 4)],
        "visited: {visited:?}"
    );
}
#[test]
fn swing_stretches_even_rows_and_shortens_odd_rows() {
    let mut m = Module::new(2);
    m.speed = 1;
    m.bpm = 125;
    let mut e = Engine::new(m, 44100);
    e.play_pattern(0, 0);
    let straight = e.tick_duration_frames();
    e.set_swing(66);
    e.row = 0;
    let even = e.tick_duration_frames();
    e.row = 1;
    let odd = e.tick_duration_frames();
    assert!(even > straight);
    assert!(odd < straight);
    assert!(((even + odd) * 0.5 - straight).abs() < 0.001);
    e.set_swing(20);
    e.row = 0;
    assert!(e.tick_duration_frames() < straight);
    e.row = 1;
    assert!(e.tick_duration_frames() > straight);
    e.set_swing(10);
    assert_eq!(e.swing, 20);
    e.set_swing(200);
    assert_eq!(e.swing, 80);
    e.set_swing(50);
    assert!((e.tick_duration_frames() - straight).abs() < 0.001);
}

#[test]
fn lookahead_limiter_sanitizes_nan_and_matches_sliding_min() {
    let mut lim = LookaheadLimiter::new(44100);
    let (l, r) = lim.process(f32::NAN, 0.5);
    assert!(l.is_finite() && r.is_finite());
    let (l, r) = lim.process(f32::INFINITY, -f32::INFINITY);
    assert!(l.is_finite() && r.is_finite());
    // Feed a large peak and verify subsequent delayed outputs stay <= ceiling.
    let mut max_out = 0.0f32;
    lim.process(4.0, 4.0);
    for _ in 0..lim.lookahead * 2 {
        let (ol, or) = lim.process(0.0, 0.0);
        max_out = max_out.max(ol.abs()).max(or.abs());
    }
    assert!(max_out <= lim.ceiling + 1e-6);
}

#[test]
fn note_off_with_instrument_number_releases_the_voice() {
    // Looping DC samples, no volume envelope: only the key-off itself can
    // silence the voice, so an instrument number beside the note-off
    // (=== 02, K00 02, ED1 === 02) must not restore the default volume.
    let cases: [(&str, Cell, usize); 3] = [
        (
            "note-off + instrument",
            Cell {
                note: NOTE_OFF,
                instrument: 2,
                ..Cell::default()
            },
            0,
        ),
        (
            "K00 + instrument",
            Cell {
                effect: FX_KEY_OFF,
                param: 0,
                instrument: 2,
                ..Cell::default()
            },
            0,
        ),
        (
            "ED1 note-off + instrument",
            Cell {
                effect: FX_EXTENDED,
                param: 0xD1,
                note: NOTE_OFF,
                instrument: 2,
                ..Cell::default()
            },
            1,
        ),
    ];
    for (label, cell, release_tick) in cases {
        let mut m = dc_module();
        m.speed = 6;
        m.patterns[0].resize_rows(3, 1);
        m.instruments[1] = m.instruments[0].clone();
        m.patterns[0].set(1, 0, 1, cell);
        let mut e = Engine::new(m, 44100);
        e.play_song(0, 0);
        assert!(e.channels[0].final_vol > 0.0, "{label}: row 0 should sound");
        for _ in 0..6 {
            e.advance_tick();
        }
        assert_eq!((e.row, e.tick), (1, 0), "{label}");
        for _ in 0..release_tick {
            e.advance_tick();
        }
        assert_eq!(
            e.channels[0].final_vol, 0.0,
            "{label}: voice must be released on the key-off row"
        );
    }
}

#[test]
fn pattern_loop_start_addresses_rows_beyond_255() {
    let mut m = Module::new(1);
    m.channels = 1;
    m.speed = 1;
    m.bpm = 255;
    m.orders = vec![0];
    m.patterns[0] = Pattern::new(300, 1);
    m.patterns[0].set(
        260,
        0,
        1,
        Cell {
            effect: FX_EXTENDED,
            param: 0x60,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        270,
        0,
        1,
        Cell {
            effect: FX_EXTENDED,
            param: 0x61,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    e.play_pattern(0, 260);
    let mut visited = vec![e.row];
    for _ in 0..24 {
        e.advance_tick();
        visited.push(e.row);
    }
    // Rows 260..270, back to the E60 row (not row 260 mod 256 = 4) for the
    // single E61 repeat, then on past 270.
    let expected: Vec<usize> = (260..=270).chain(260..=273).collect();
    assert_eq!(visited, expected, "visited: {visited:?}");
}

#[test]
fn row_seconds_ago_walks_back_at_the_current_tempo() {
    let mut m = Module::new(1);
    m.channels = 1;
    m.speed = 6;
    // A row lasts speed * 2.5 / bpm = 100 ms.
    m.bpm = 150;
    m.orders = vec![0, 1];
    m.patterns[0] = Pattern::new(8, 1);
    m.patterns.push(Pattern::new(16, 1));
    let mut e = Engine::new(m, 44100);
    assert_eq!(e.row_seconds_ago(0.05), None, "not playing");

    e.play_song(1, 5);
    assert_eq!(e.row_seconds_ago(0.0), Some((1, 5)));
    // Half a row back floors into the previous row.
    assert_eq!(e.row_seconds_ago(0.05), Some((1, 4)));
    assert_eq!(e.row_seconds_ago(0.5), Some((1, 0)));
    // Across the order boundary into the end of the previous pattern.
    assert_eq!(e.row_seconds_ago(0.6), Some((0, 7)));
    // Far beyond one pattern stays at that pattern's end region.
    assert_eq!(e.row_seconds_ago(1.0), Some((0, 3)));

    // At the start of the song there is nothing earlier: the first row.
    e.play_song(0, 0);
    assert_eq!(e.row_seconds_ago(1.0), Some((0, 0)));
    e.stop();
    assert_eq!(e.row_seconds_ago(0.0), None, "stopped");
}

#[test]
fn tracked_module_serial_marks_edits_only() {
    let mut e = Engine::new(dc_module(), 44100);
    let initial = e.module.edit_serial();
    // Reads and module clones do not change the serial.
    let _ = e.module.bpm;
    let _ = e.module.clone();
    e.set_swing(60);
    assert_eq!(e.module.edit_serial(), initial);
    // Any mutation through the engine's module does.
    e.module.bpm = 100;
    let edited = e.module.edit_serial();
    assert_ne!(edited, initial);
    e.set_bpm(150);
    assert_ne!(e.module.edit_serial(), edited);
    // Replacing the module yields a serial no earlier state ever had.
    let before = e.module.edit_serial();
    let mut restored = Module::new(4);
    restored.bpm = 100;
    let current = std::mem::replace(&mut e.module, restored.into());
    assert_ne!(e.module.edit_serial(), before);
    assert_ne!(e.module.edit_serial(), initial);
    assert_ne!(e.module.edit_serial(), edited);
    assert_eq!(current.into_inner().bpm, 150);
}

#[test]
fn loom3_preview_produces_audio_when_stopped() {
    let mut e = Engine::new(Module::new(4), 44100);
    assert!(!e.playing);
    assert!(e.preview_acid_patch(AcidPatch::default(), 37, None));
    assert!(e.acid_preview_active());
    let mut buf = vec![0.0f32; 2048 * 2];
    e.render(&mut buf);
    let peak = buf.iter().fold(0.0f32, |p, &s| p.max(s.abs()));
    assert!(
        peak > 0.1,
        "Loom3 preview should produce audible output while stopped (peak={peak})"
    );
}

#[test]
fn loom3_cutoff_override_clears_on_unlocked_note_and_stop() {
    let mut m = Module::new(4);
    let gi = crate::grid::create_loom3_acid(&mut m, Some(0)).unwrap();
    let ch = m.grids[gi].channel_for_column(0);
    // Row 0: locked Z10 (16% cutoff). Row 1: unlocked note (must reset cutoff override).
    m.patterns[0].set(
        0,
        ch,
        m.channels,
        Cell {
            note: 27,
            instrument: m.grids[gi].columns[0],
            volume: 0x40,
            effect: FX_SID_CUTOFF,
            param: 16,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        1,
        ch,
        m.channels,
        Cell {
            note: 27,
            instrument: m.grids[gi].columns[0],
            volume: 0x40,
            ..Cell::default()
        },
    );
    let mut e = Engine::new(m, 44100);
    e.play_pattern(0, 0);
    let mut buf = vec![0.0f32; 512 * 2];
    e.render(&mut buf);
    assert_eq!(e.channels[ch].acid_cutoff, Some(16));
    // Advance past row 0 into row 1 (~120 ms at 125 BPM).
    for _ in 0..20 {
        e.render(&mut buf);
        if e.row >= 1 {
            break;
        }
    }
    assert_eq!(e.channels[ch].acid_cutoff, None);
    // Stopping also clears any leftover lock.
    e.channels[ch].acid_cutoff = Some(50);
    e.channels[ch].acid_res = Some(75);
    e.stop_channel(ch);
    assert_eq!(e.channels[ch].acid_cutoff, None);
    assert_eq!(e.channels[ch].acid_res, None);
}

fn stereo_mix_module() -> Module {
    let mut m = Module::new(1);
    m.speed = 1;
    m.bpm = 250;
    m.patterns[0] = Pattern::new(4, 1);
    m.patterns[0].set(
        0,
        0,
        1,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.instruments[0] = Instrument {
        name: "Stereo".into(),
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "st".into(),
            data: Pcm::from_interleaved_stereo([0.4, -0.2].repeat(64)),
            volume: 64,
            panning: 128,
            loop_start: 0,
            loop_length: 64,
            loop_type: LoopType::Forward,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    m
}

fn render_stereo_level(m: Module, tweak: impl FnOnce(&mut Engine)) -> (f32, f32) {
    let mut e = Engine::new(m, 44100);
    tweak(&mut e);
    e.play_pattern(0, 0);
    let mut buf = vec![0.0f32; 2 * 1024];
    e.render(&mut buf);
    (buf[2 * 1023], buf[2 * 1023 + 1])
}

#[test]
fn stereo_samples_mix_lr_with_channel_pan_and_width() {
    // Centre pan, width 100%: stereo L/R pass through unchanged.
    let (l, r) = render_stereo_level(stereo_mix_module(), |_| {});
    assert!((l - 0.4).abs() < 1e-3, "L={l}");
    assert!((r + 0.2).abs() < 1e-3, "R={r}");

    // Channel pan acts as stereo balance: hard left keeps L, mutes R.
    let (l, r) = render_stereo_level(stereo_mix_module(), |e| e.set_channel_pan(0, 0));
    assert!((l - 0.4).abs() < 1e-3, "L={l}");
    assert!(r.abs() < 1e-4, "R={r}");
    let (l, r) = render_stereo_level(stereo_mix_module(), |e| e.set_channel_pan(0, 255));
    assert!(l.abs() < 1e-4, "L={l}");
    assert!((r + 0.2).abs() < 1e-3, "R={r}");

    // Width 0% folds to mono mid (0.1); width 200% widens to (0.7, -0.5).
    let (l, r) = render_stereo_level(stereo_mix_module(), |e| e.set_channel_width(0, 0));
    assert!(
        (l - 0.1).abs() < 1e-3 && (r - 0.1).abs() < 1e-3,
        "L={l} R={r}"
    );
    let (l, r) = render_stereo_level(stereo_mix_module(), |e| e.set_channel_width(0, 200));
    assert!(
        (l - 0.7).abs() < 1e-3 && (r + 0.5).abs() < 1e-3,
        "L={l} R={r}"
    );

    // Width is ignored for mono samples; mixer pan still shifts mono output.
    let mut mono = stereo_mix_module();
    mono.instruments[0].samples[0].data = Pcm::from_vec(vec![0.4; 128]);
    mono.instruments[0].samples[0].loop_length = 128;
    let (l, r) = render_stereo_level(mono.clone(), |e| {
        e.set_channel_pan(0, 0);
        e.set_channel_width(0, 0);
    });
    assert!(l > 0.3 && r.abs() < 1e-3, "mono pan L={l} R={r}");

    // Mix snapshot round-trips pan/width and applies to offline renders.
    let mut e = Engine::new(stereo_mix_module(), 44100);
    e.set_channel_pan(0, 20);
    e.set_channel_width(0, 150);
    let snap = e.mix_snapshot();
    let mut loaded = Engine::new(Module::new(1), 44100);
    loaded.apply_mix_snapshot(&snap);
    assert_eq!(loaded.channel_pan[0], 20);
    assert_eq!(loaded.channel_width[0], 150);
    // Method clamps at engine limits.
    e.set_channel_width(0, 250);
    assert_eq!(e.channel_width[0], MAX_CHANNEL_WIDTH);
    e.set_channel_pan(0, 255);
    assert_eq!(e.channel_pan[0], MAX_CHANNEL_PAN);
}

fn stereo_rms(buf: &[f32], frame_start: usize, frames: usize) -> f32 {
    let mut sum = 0.0f64;
    let end = (frame_start + frames).min(buf.len() / 2);
    for f in frame_start.min(end)..end {
        let l = buf[f * 2] as f64;
        let r = buf[f * 2 + 1] as f64;
        sum += l * l + r * r;
    }
    let n = (end.saturating_sub(frame_start)).max(1) as f64;
    (sum / (2.0 * n)).sqrt() as f32
}

fn impulse_loop_note_module(rows: usize) -> Module {
    let mut m = Module::new(1);
    m.channels = 1;
    m.speed = 4;
    m.bpm = 125;
    m.orders = vec![0];
    m.patterns[0] = Pattern::new(rows, 1);
    m.instruments[0] = Instrument {
        sample_map: [0; 96],
        samples: vec![Sample {
            data: vec![0.3; 64].into(),
            volume: 64,
            panning: 128,
            loop_start: 0,
            loop_length: 64,
            loop_type: LoopType::Forward,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    m.patterns[0].set(
        0,
        0,
        1,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    m
}

fn high_freq_loop_module() -> Module {
    let mut m = impulse_loop_note_module(3);
    let mut data = Vec::with_capacity(64);
    for i in 0..64 {
        let phase = i as f32 * std::f32::consts::TAU * 16.0 / 64.0;
        data.push(phase.sin() * 0.5);
    }
    m.instruments[0].samples[0].data = data.into();
    m
}

#[test]
fn channel_send_bus_returns_delayed_echo_without_changing_dry_signal() {
    let sr = 44100u32;
    let render = |send: u8| -> Vec<f32> {
        let mut m = Module::new(1);
        m.channels = 1;
        m.speed = 1;
        m.bpm = 125;
        m.orders = vec![0];
        m.patterns[0] = Pattern::new(4, 1);
        let mut data = vec![0.0f32; 64];
        data[0] = 0.6;
        m.instruments[0] = Instrument {
            sample_map: [0; 96],
            samples: vec![Sample {
                data: data.into(),
                volume: 64,
                panning: 128,
                bits: 16,
                ..Sample::default()
            }],
            ..Instrument::default()
        };
        m.patterns[0].set(
            0,
            0,
            1,
            Cell {
                note: 49,
                instrument: 1,
                ..Cell::default()
            },
        );
        m.patterns[0].set(
            1,
            0,
            1,
            Cell {
                note: NOTE_OFF,
                ..Cell::default()
            },
        );
        m.channel_send_a[0] = send;
        m.send_buses.delay = DelayBus {
            enabled: true,
            sync: false,
            ms: 100,
            feedback: 0,
            tone: 100,
            return_level: 100,
            ..DelayBus::default()
        };
        m.send_buses.reverb.enabled = false;
        let mut e = Engine::new(m, sr);
        e.set_limiter_enabled(false);
        e.play_song(0, 0);
        let mut buf = vec![0.0f32; 2 * 6000];
        e.render(&mut buf);
        buf
    };
    let dry = render(0);
    let sent = render(100);
    let delay_frames = (0.1 * sr as f32) as usize;
    let dry_echo = stereo_rms(&dry, delay_frames - 40, 500);
    let wet_echo = stereo_rms(&sent, delay_frames - 40, 500);
    assert!(
        wet_echo > 0.01,
        "expected delayed send echo, got RMS {wet_echo}"
    );
    assert!(
        dry_echo < 1e-4,
        "no bus send should leave the echo region silent, got {dry_echo}"
    );
    // The direct signal is untouched by the send bus.
    let dry_direct = stereo_rms(&dry, 0, 250);
    let wet_direct = stereo_rms(&sent, 0, 250);
    assert!((dry_direct - wet_direct).abs() < 1e-3);
}

#[test]
fn sidechain_ducking_attenuates_target_on_source_note_and_recovers() {
    let build = |depth: u8| -> Module {
        let mut m = impulse_loop_note_module(3);
        m.channels = 2;
        m.patterns[0] = Pattern::new(3, 2);
        m.patterns[0].set(
            0,
            1,
            2,
            Cell {
                note: 49,
                instrument: 1,
                ..Cell::default()
            },
        );
        m.patterns[0].set(
            1,
            0,
            2,
            Cell {
                note: 49,
                instrument: 1,
                ..Cell::default()
            },
        );
        m.channel_duck[1] = ChannelDucking {
            source: 0,
            depth,
            release_ms: 20,
        };
        m
    };
    let sr = 44100;
    let render = |depth: u8| -> (Vec<f32>, usize) {
        let mut e = Engine::new(build(depth), sr);
        e.set_limiter_enabled(false);
        e.mute[0] = true; // trigger source stays silent; only target is heard
        e.play_song(0, 0);
        let row = e.tick_duration_frames() as usize * 4;
        let mut buf = vec![0.0f32; 2 * row * 3];
        e.render(&mut buf);
        (buf, row)
    };
    let (base, row) = render(0);
    let (ducked, _) = render(100);
    let base_during = stereo_rms(&base, row + 80, 240);
    let duck_during = stereo_rms(&ducked, row + 80, 240);
    assert!(
        duck_during < base_during * 0.45,
        "target should duck heavily right after trigger: base={base_during} ducked={duck_during}"
    );
    let base_after = stereo_rms(&base, row * 2 + 1200, 300);
    let duck_after = stereo_rms(&ducked, row * 2 + 1200, 300);
    assert!(
        duck_after > base_after * 0.9,
        "target should recover after release: base={base_after} ducked={duck_after}"
    );
}

#[test]
fn volume_pan_and_filter_automation_follow_song_row_time() {
    let sr = 44100;
    // Volume envelope 0 -> 100 over two rows.
    let mut m = impulse_loop_note_module(3);
    m.automation.push(AutomationLane {
        channel: 0,
        param: AutomationParam::Volume,
        points: vec![
            AutomationPoint { row: 0, value: 0 },
            AutomationPoint { row: 2, value: 100 },
        ],
    });
    let mut e = Engine::new(m, sr);
    e.set_limiter_enabled(false);
    e.play_song(0, 0);
    let row = e.tick_duration_frames() as usize * 4;
    let mut buf = vec![0.0f32; 2 * row * 2];
    e.render(&mut buf);
    let start = stereo_rms(&buf, 0, 400);
    let late = stereo_rms(&buf, row * 2 - 500, 400);
    assert!(
        start < 0.01,
        "volume automation should start silent: {start}"
    );
    assert!(late > 0.05, "volume automation should rise: {late}");
    assert!(late > start * 8.0);

    // Pan envelope 0 (hard left) -> 100 (hard right).
    let mut m = impulse_loop_note_module(3);
    m.automation.push(AutomationLane {
        channel: 0,
        param: AutomationParam::Pan,
        points: vec![
            AutomationPoint { row: 0, value: 0 },
            AutomationPoint { row: 2, value: 100 },
        ],
    });
    let mut e = Engine::new(m, sr);
    e.set_limiter_enabled(false);
    e.play_song(0, 0);
    let mut buf = vec![0.0f32; 2 * row * 2];
    e.render(&mut buf);
    let energy = |start: usize, frames: usize| -> (f32, f32) {
        let mut l = 0.0f64;
        let mut r = 0.0f64;
        for f in start..start + frames {
            l += (buf[f * 2] as f64).powi(2);
            r += (buf[f * 2 + 1] as f64).powi(2);
        }
        (
            (l / frames as f64).sqrt() as f32,
            (r / frames as f64).sqrt() as f32,
        )
    };
    let (l0, r0) = energy(50, 400);
    let (l1, r1) = energy(row * 2 - 450, 400);
    assert!(
        l0 > r0 * 5.0,
        "pan automation should start left: L={l0} R={r0}"
    );
    assert!(
        r1 > l1 * 5.0,
        "pan automation should end right: L={l1} R={r1}"
    );

    // Filter envelope 0 (closed) -> 100 (open) on a bright loop.
    let mut m = high_freq_loop_module();
    m.automation.push(AutomationLane {
        channel: 0,
        param: AutomationParam::Filter,
        points: vec![
            AutomationPoint { row: 0, value: 0 },
            AutomationPoint { row: 2, value: 100 },
        ],
    });
    let mut e = Engine::new(m, sr);
    e.set_limiter_enabled(false);
    e.play_song(0, 0);
    let mut buf = vec![0.0f32; 2 * row * 2];
    e.render(&mut buf);
    let dark = stereo_rms(&buf, 100, 400);
    let bright = stereo_rms(&buf, row * 2 - 450, 400);
    assert!(
        bright > dark * 2.0,
        "filter automation should open the channel: dark={dark} bright={bright}"
    );
}

#[test]
fn channel_base_filter_and_pwm_automation_change_the_sound() {
    let sr = 44100;
    let render_filter = |cut: u8| -> f32 {
        let mut m = high_freq_loop_module();
        m.channel_filter[0] = cut;
        let mut e = Engine::new(m, sr);
        e.set_limiter_enabled(false);
        e.play_song(0, 0);
        let mut buf = vec![0.0f32; 2 * 3000];
        e.render(&mut buf);
        stereo_rms(&buf, 600, 1200)
    };
    let open = render_filter(100);
    let closed = render_filter(0);
    assert!(open > 0.05);
    assert!(
        closed < open * 0.35,
        "closed channel filter should darken: open={open} closed={closed}"
    );

    // PWM automation overrides SID pulse width; two widths must differ.
    let render_pwm = |pct: u8| -> Vec<f32> {
        let mut m = Module::new(1);
        m.channels = 1;
        m.speed = 2;
        m.bpm = 125;
        m.orders = vec![0];
        m.patterns[0] = Pattern::new(2, 1);
        m.instruments[0] = Instrument {
            name: "SID".into(),
            sid: Some(crate::model::SidPatch {
                waveform: 3, // pulse
                pulse_width: 50,
                attack: 0,
                decay: 0,
                sustain: 15,
                release: 0,
                ..crate::model::SidPatch::default()
            }),
            samples: Vec::new(),
            sample_map: [0; 96],
            ..Instrument::default()
        };
        m.patterns[0].set(
            0,
            0,
            1,
            Cell {
                note: 49,
                instrument: 1,
                ..Cell::default()
            },
        );
        m.automation.push(AutomationLane {
            channel: 0,
            param: AutomationParam::Pwm,
            points: vec![AutomationPoint { row: 0, value: pct }],
        });
        let mut e = Engine::new(m, sr);
        e.set_limiter_enabled(false);
        e.play_song(0, 0);
        let mut buf = vec![0.0f32; 2 * 4000];
        e.render(&mut buf);
        buf
    };
    let a = render_pwm(10);
    let b = render_pwm(90);
    let diff: f32 = a
        .iter()
        .zip(b.iter())
        .map(|(x, y)| (x - y).abs())
        .fold(0.0f32, f32::max);
    assert!(
        diff > 0.001,
        "PWM automation should change the SID pulse waveform (max diff {diff})"
    );
    assert!(a.iter().all(|v| v.is_finite()) && b.iter().all(|v| v.is_finite()));
}

#[test]
fn automation_uses_absolute_song_rows_across_orders() {
    let sr = 44100;
    let mut m = impulse_loop_note_module(8);
    m.speed = 1;
    m.bpm = 250;
    m.patterns = vec![Pattern::new(8, 1), Pattern::new(8, 1)];
    m.patterns[0].set(
        0,
        0,
        1,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.patterns[1].set(
        0,
        0,
        1,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.orders = vec![0, 1];
    // Full at row 0, silent at absolute row 16 (start of order 1 is row 8).
    m.automation.push(AutomationLane {
        channel: 0,
        param: AutomationParam::Volume,
        points: vec![
            AutomationPoint { row: 0, value: 100 },
            AutomationPoint { row: 16, value: 0 },
        ],
    });
    let render = |order: usize, row: usize| -> f32 {
        let mut e = Engine::new(m.clone(), sr);
        e.set_limiter_enabled(false);
        e.play_song(order, row);
        let mut buf = vec![0.0f32; 2 * 400];
        e.render(&mut buf);
        stereo_rms(&buf, 50, 250)
    };
    let from_first = render(0, 0);
    let from_second = render(1, 0);
    let from_second_later = render(1, 4);
    assert!(
        from_first > 0.05,
        "order 0 should be at full volume: {from_first}"
    );
    assert!(
        from_first > from_second * 1.6,
        "order 1 starts at absolute row 8 (half level): {from_second} vs {from_first}"
    );
    assert!(
        from_second > from_second_later * 1.4,
        "order 1 row 4 sits at absolute row 12 (lower level): {from_second} vs {from_second_later}"
    );
}
