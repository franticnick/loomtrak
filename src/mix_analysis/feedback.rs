//! Clipping events, channel activity helpers and deterministic mix feedback.

use super::dsp::*;
use crate::engine::MixSnapshot;
use crate::json::Json;
use crate::model::{Module, MAX_CHANNELS};

// ---------------------------------------------------------------------------
// Clipping events
// ---------------------------------------------------------------------------

pub(crate) fn clip_events(pcm: &[f32], rate: u32, threshold: f32) -> (usize, Vec<Json>, usize) {
    let frames = pcm.len() / 2;
    let gap = ((rate as f64 * 0.02) as usize).max(1);
    let mut events: Vec<Json> = Vec::new();
    let mut total_samples = 0usize;
    let mut dropped = 0usize;
    let mut in_event = false;
    let mut start = 0usize;
    let mut last = 0usize;
    let mut event_samples = 0usize;
    let mut event_peak = 0.0f32;
    let mut has_l = false;
    let mut has_r = false;

    let flush = |events: &mut Vec<Json>,
                 dropped: &mut usize,
                 start: usize,
                 last: usize,
                 event_samples: usize,
                 event_peak: f32,
                 has_l: bool,
                 has_r: bool| {
        if events.len() >= 32 {
            *dropped += 1;
            return;
        }
        let end = last + 1;
        let channels = match (has_l, has_r) {
            (true, true) => "both",
            (true, false) => "left",
            _ => "right",
        };
        events.push(Json::obj(vec![
            ("start_s", Json::Number(round3(start as f64 / rate as f64))),
            ("end_s", Json::Number(round3(end as f64 / rate as f64))),
            (
                "duration_ms",
                Json::Number(round1((end - start) as f64 * 1000.0 / rate as f64)),
            ),
            ("peak_db", Json::Number(round2(to_db(event_peak as f64)))),
            ("channels", Json::str(channels)),
            ("samples", Json::int(event_samples as i64)),
        ]));
    };

    for f in 0..frames {
        let l = pcm[f * 2].abs();
        let r = pcm[f * 2 + 1].abs();
        let hit = l >= threshold || r >= threshold;
        if hit {
            if l >= threshold {
                total_samples += 1;
            }
            if r >= threshold {
                total_samples += 1;
            }
            if in_event && f > last + gap {
                flush(
                    &mut events,
                    &mut dropped,
                    start,
                    last,
                    event_samples,
                    event_peak,
                    has_l,
                    has_r,
                );
                in_event = false;
            }
            if !in_event {
                start = f;
                event_samples = 0;
                event_peak = 0.0;
                has_l = false;
                has_r = false;
                in_event = true;
            }
            last = f;
            event_samples += 1;
            event_peak = event_peak.max(l).max(r);
            has_l |= l >= threshold;
            has_r |= r >= threshold;
        }
    }
    if in_event {
        flush(
            &mut events,
            &mut dropped,
            start,
            last,
            event_samples,
            event_peak,
            has_l,
            has_r,
        );
    }
    (total_samples, events, dropped)
}

// ---------------------------------------------------------------------------
// Channel/activity helpers and feedback
// ---------------------------------------------------------------------------

pub(crate) fn audible_channels(mix: &MixSnapshot, channels: usize) -> Vec<usize> {
    let any_solo = (0..channels).any(|ch| mix.solo[ch]);
    (0..channels)
        .filter(|&ch| {
            if any_solo {
                mix.solo[ch]
            } else {
                !mix.mute[ch]
            }
        })
        .collect()
}

pub(crate) fn channel_note_counts(module: &Module, ch: usize) -> usize {
    let mut notes = 0usize;
    for slot in 0..module.orders.len() {
        let rows = module
            .pattern_at(module.pattern_for_order(slot))
            .map(|p| p.rows)
            .unwrap_or(0);
        for row in 0..rows {
            let cell = module.arranger_cell(slot, ch, row);
            if (1..=96).contains(&cell.note) {
                notes += 1;
            }
        }
    }
    notes
}

pub(crate) fn active_channels_with_notes(module: &Module, mix: &MixSnapshot) -> Vec<usize> {
    let ch_count = module.channels.min(MAX_CHANNELS);
    audible_channels(mix, ch_count)
        .into_iter()
        .filter(|&ch| channel_note_counts(module, ch) > 0)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Severity {
    Info,
    Warn,
    Critical,
}

impl Severity {
    fn as_str(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Warn => "warn",
            Severity::Critical => "critical",
        }
    }
}

pub(crate) fn feedback_item(
    code: &str,
    severity: Severity,
    message: &str,
    suggestion: Option<&str>,
    channels: Option<&[usize]>,
) -> Json {
    let mut fields = vec![
        ("code", Json::str(code)),
        ("severity", Json::str(severity.as_str())),
        ("message", Json::str(message)),
    ];
    if let Some(s) = suggestion {
        fields.push(("suggestion", Json::str(s)));
    }
    if let Some(chs) = channels {
        fields.push((
            "channels",
            Json::Array(chs.iter().map(|&c| Json::int(c as i64)).collect()),
        ));
    }
    Json::obj(fields)
}

/// Deterministic mix feedback over the master metrics + clipping measurements.
pub(crate) fn mix_feedback(
    module: &Module,
    mix: &MixSnapshot,
    peak_db: f64,
    true_peak_db: f64,
    crest_db: f64,
    lufs: f64,
    dc: f64,
    corr: f64,
    width: f64,
    active_chs: &[usize],
    clip: &ClipInfo,
    spec: &Spectrum,
) -> Vec<Json> {
    let mut out = Vec::new();
    if peak_db <= -60.0 || spec.total_energy <= 1e-18 {
        out.push(feedback_item(
            "silence",
            Severity::Critical,
            "The rendered mix is silent (check notes, mutes, solos and sample data).",
            Some("Add notes or unmute the channels you want to hear."),
            None,
        ));
        return out;
    }
    if clip.raw_over_frames > 0 {
        out.push(feedback_item(
            "hard_clipping",
            Severity::Critical,
            &format!(
                "The raw mix exceeds 0 dBFS on {} frame(s) before the limiter; hard clipping occurs when the limiter is off.",
                clip.raw_over_frames
            ),
            Some("Lower master/channel volume or trim transient peaks until raw_over_frames is 0."),
            None,
        ));
    } else if clip.output_clip_samples > 0 {
        out.push(feedback_item(
            "output_clipping",
            Severity::Warn,
            &format!(
                "The rendered output reaches full scale on {} sample(s).",
                clip.output_clip_samples
            ),
            Some("Reduce master volume slightly or enable the limiter."),
            None,
        ));
    }
    if clip.limiter_enabled && clip.limiter_hits > 0 {
        let pct = clip.limiter_hits as f64 / clip.frames.max(1) as f64 * 100.0;
        let sev = if pct > 1.0 {
            Severity::Warn
        } else {
            Severity::Info
        };
        out.push(feedback_item(
            "limiter_activity",
            sev,
            &format!(
                "The master limiter is reducing {:.2}% of frames ({} hits, ceiling {:.2} dBFS).",
                pct, clip.limiter_hits, clip.limiter_ceiling_db
            ),
            if pct > 1.0 {
                Some("Give the mix 1-3 dB more headroom so the limiter only catches peaks.")
            } else {
                None
            },
            None,
        ));
    }
    if true_peak_db > -0.05 {
        out.push(feedback_item(
            "true_peak_hot",
            Severity::Warn,
            &format!(
                "True peak is {:.2} dBTP, leaving no inter-sample headroom.",
                true_peak_db
            ),
            Some("Aim for -1 dBTP on the master; lower master volume or ceiling a little."),
            None,
        ));
    }
    if lufs < -26.0 {
        out.push(feedback_item(
            "quiet_mix",
            Severity::Warn,
            &format!("Integrated loudness is {:.1} LUFS, which is quiet for a finished mix.", lufs),
            Some("Raise master or channel volumes / layer more parts; target roughly -16 to -10 LUFS."),
            None,
        ));
    } else if lufs > -8.0 {
        out.push(feedback_item(
            "loud_mix",
            Severity::Warn,
            &format!("Integrated loudness is {:.1} LUFS, above the usual streaming target (-14 to -9 LUFS).", lufs),
            Some("Lower master volume and keep dynamics; check limiter_activity."),
            None,
        ));
    }
    if crest_db < 4.5 && lufs > -14.0 {
        out.push(feedback_item(
            "dense_mix",
            Severity::Info,
            &format!(
                "Crest factor is only {:.1} dB; transients and drums may feel squashed.",
                crest_db
            ),
            Some("Trim channel peaks or leave more space between loud parts."),
            None,
        ));
    }
    if dc.abs() > 0.02 {
        out.push(feedback_item(
            "dc_offset",
            Severity::Warn,
            &format!("DC offset is {:.4}; it steals headroom and can click.", dc),
            Some("Use edit_sample {dc_remove:true} on the offending layers or check synth DC."),
            None,
        ));
    }
    if active_chs.len() >= 2 {
        let spread = active_chs
            .iter()
            .map(|&ch| (mix.channel_pan[ch] as i32 - 128).abs())
            .max()
            .unwrap_or(0);
        let any_width = active_chs.iter().any(|&ch| mix.channel_width[ch] != 100);
        if corr > 0.995 && spread <= 6 && !any_width {
            out.push(feedback_item(
                "narrow_stereo",
                Severity::Info,
                "All active channels are centered at the same pan/width, so the mix is effectively mono.",
                Some("In --live mode pan channels apart or change width with set_mixer; stereo samples also widen automatically."),
                Some(active_chs),
            ));
        }
        if corr < -0.05 && width > 0.1 {
            out.push(feedback_item(
                "phase_issue",
                Severity::Warn,
                &format!("Stereo correlation is {:.2}; the mix may lose energy in mono.", corr),
                Some("Narrow or invert/flip the offending stereo layer (edit_sample swap_channels / stereo_to_mono) and check panning."),
                None,
            ));
        }
    }
    let pct = |names: &[&str]| -> f64 {
        BANDS
            .iter()
            .enumerate()
            .filter(|(_, &(n, _, _))| names.contains(&n))
            .map(|(i, _)| spec.band_pct(i))
            .sum()
    };
    let low_pct = pct(&["sub", "bass", "low_bass"]);
    let high_pct = pct(&["presence", "brilliance", "air", "ultra"]);
    let low_mid_pct = pct(&["low_mid"]);
    let mid_pct = pct(&["mid"]);
    if low_pct > 62.0 && spec.total_energy > 1e-18 {
        out.push(feedback_item(
            "bass_heavy",
            Severity::Warn,
            &format!(
                "{:.0}% of spectral energy is below 250 Hz; the mix may be boomy or muddy.",
                low_pct
            ),
            Some("Lower bass channel volume, shorten bass notes, or trim sub content."),
            None,
        ));
    }
    if high_pct < 3.0 && spec.total_energy > 1e-18 {
        out.push(feedback_item(
            "dull_highs",
            Severity::Info,
            &format!(
                "Only {:.1}% of energy is above 2 kHz; hats/leads may sound buried.",
                high_pct
            ),
            Some("Raise hats/lead volumes or add brighter synth layers."),
            None,
        ));
    }
    if low_mid_pct > 26.0 {
        out.push(feedback_item(
            "boxy_mids",
            Severity::Info,
            &format!(
                "{:.0}% of energy sits in 250-500 Hz, which can sound boxy.",
                low_mid_pct
            ),
            Some("Thin or re-voice instruments in that region or lower their volume."),
            None,
        ));
    }
    if mid_pct > 60.0 && spec.total_energy > 1e-18 {
        out.push(feedback_item(
            "mid_heavy",
            Severity::Info,
            &format!("{:.0}% of energy is concentrated at 500 Hz-1 kHz.", mid_pct),
            Some("Spread elements across bass and highs for a fuller balance."),
            None,
        ));
    }
    // Mention module-level context.
    if !module.master_fx.enabled
        && (module.master_fx.drive_on && module.master_fx.drive > 40
            || module.master_fx.reverb_on && module.master_fx.reverb_mix > 0)
    {
        out.push(feedback_item(
            "master_fx_bypassed",
            Severity::Info,
            "Master FX settings are configured but the Master FX bus is disabled.",
            Some("Call set_master_fx {enabled:true} or apply_master_fx_preset to hear the bus."),
            None,
        ));
    }
    if out.is_empty() {
        out.push(feedback_item(
            "healthy_mix",
            Severity::Info,
            "No obvious level, clipping, stereo or spectral balance issues detected.",
            None,
            None,
        ));
    }
    out
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ClipInfo {
    pub(crate) frames: usize,
    pub(crate) output_clip_samples: usize,
    pub(crate) limiter_hits: u64,
    pub(crate) limiter_enabled: bool,
    pub(crate) limiter_ceiling_db: f64,
    pub(crate) raw_over_frames: u64,
    pub(crate) raw_clip_samples: usize,
}

pub(crate) fn clipping_json(
    info: &ClipInfo,
    output_events: &[Json],
    raw_events: &[Json],
    dropped_raw: usize,
) -> Json {
    Json::obj(vec![
        ("limiter_enabled", Json::Bool(info.limiter_enabled)),
        (
            "limiter_ceiling_db",
            Json::Number(round2(info.limiter_ceiling_db)),
        ),
        ("limiter_hits", Json::int(info.limiter_hits as i64)),
        (
            "limiter_active_pct",
            Json::Number(round2(
                info.limiter_hits as f64 / info.frames.max(1) as f64 * 100.0,
            )),
        ),
        (
            "output_clip_samples",
            Json::int(info.output_clip_samples as i64),
        ),
        ("output_clip_events", Json::Array(output_events.to_vec())),
        ("raw_over_frames", Json::int(info.raw_over_frames as i64)),
        ("raw_clip_samples", Json::int(info.raw_clip_samples as i64)),
        ("raw_clip_events", Json::Array(raw_events.to_vec())),
        ("raw_events_dropped", Json::int(dropped_raw as i64)),
    ])
}

pub(crate) fn build_feedback_json(items: Vec<Json>) -> Json {
    Json::Array(items)
}
