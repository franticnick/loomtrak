//! Shared fixtures for the headless agent-tool tests.

use crate::agent_api::AgentSession;
use crate::json::Json;
use crate::model::{LoopType, Pcm, Sample};

pub(crate) fn jf(j: &Json, key: &str) -> f64 {
    j.get(key).and_then(Json::as_f64).unwrap_or(f64::NAN)
}

pub(crate) fn demo_session() -> AgentSession {
    let mut s = AgentSession::from_new_song(4);
    s.call_tool(
        "set_song_meta",
        &Json::parse(r#"{"name":"Pro Tools","bpm":120,"speed":6}"#).unwrap(),
    )
    .unwrap();
    s.call_tool(
        "set_instrument_synth",
        &Json::parse(r#"{"slot":1,"preset":"Saw Bass"}"#).unwrap(),
    )
    .unwrap();
    s.call_tool(
        "set_instrument_synth",
        &Json::parse(r#"{"slot":2,"preset":"Warm Pad"}"#).unwrap(),
    )
    .unwrap();
    s.call_tool(
        "set_pattern_notes",
        &Json::parse(
            r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C-2","ins":1,"vol":40},{"row":0,"ch":1,"note":"C-4","ins":2,"vol":40},{"row":8,"ch":0,"note":"OFF"}]}"#,
        )
        .unwrap(),
    )
    .unwrap();
    s
}

pub(crate) fn stereo_pulse_sample() -> Sample {
    // 1000 frames silence, 700 frame tone, 3000 silence, 700 tone, 3000
    // silence, 700 tone, 800 tail. Stereo with a different right amplitude.
    let mut frames: Vec<(f32, f32)> = Vec::new();
    let segs = [
        (1000usize, 0.0f32),
        (700, 0.55),
        (3000, 0.0),
        (700, 0.35),
        (3000, 0.0),
        (700, 0.65),
        (800, 0.0),
    ];
    for (si, (len, amp)) in segs.iter().enumerate() {
        for i in 0..*len {
            if *amp == 0.0 {
                frames.push((0.0, 0.0));
            } else {
                let phase = 2.0 * std::f32::consts::PI * 440.0 * i as f32 / 44_100.0;
                let s = phase.sin() * amp;
                let side = if si % 2 == 1 { 0.02 } else { -0.02 };
                frames.push((s + side, s - side));
            }
        }
    }
    let interleaved: Vec<f32> = frames.into_iter().flat_map(|(l, r)| [l, r]).collect();
    Sample {
        name: "Pulses".into(),
        data: Pcm::from_interleaved_stereo(interleaved),
        volume: 64,
        loop_type: LoopType::None,
        ..Sample::default()
    }
}
