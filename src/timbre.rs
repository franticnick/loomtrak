//! Isolated timbre analysis: render one note or pattern channel through the
//! real engine and extract envelope, spectral, stereo and harmonic/noise facts
//! for sound-design feedback.

use crate::engine::{Engine, MixSnapshot};
use crate::json::Json;
use crate::mix_analysis::{spectrum, BANDS};
use crate::model::{Cell, Module, Pattern, NOTE_OFF};

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn to_db(lin: f64) -> f64 {
    if lin > 1e-10 {
        20.0 * lin.log10()
    } else {
        -120.0
    }
}

fn render_song_or_pattern(
    module: Module,
    mix: &MixSnapshot,
    rate: u32,
    seconds: f64,
    pattern: Option<usize>,
    solo_ch: Option<usize>,
) -> (Vec<f32>, bool) {
    let mut eng = Engine::new(module, rate);
    eng.apply_mix_snapshot(mix);
    eng.set_limiter_enabled(false);
    eng.stop_at_end = true;
    match pattern {
        Some(p) => eng.play_pattern(p, 0),
        None => eng.play_song(0, 0),
    }
    let max_frames = ((seconds.max(0.05) * rate as f64).round() as usize).max(1);
    let mut pcm: Vec<f32> = Vec::with_capacity(max_frames * 2);
    let mut buf = [0.0f32; 2 * 512];
    let mut truncated = false;
    while pcm.len() / 2 < max_frames && eng.playing {
        eng.render(&mut buf);
        let remaining = max_frames - pcm.len() / 2;
        let take = remaining.min(512) * 2;
        pcm.extend_from_slice(&buf[..take]);
    }
    if pcm.len() / 2 < max_frames {
        truncated = false;
    }
    if pcm.is_empty() {
        pcm.extend_from_slice(&[0.0, 0.0]);
    }
    let _ = solo_ch;
    (pcm, truncated)
}

fn render_single_note(
    module: &Module,
    slot: usize,
    note: u8,
    vol: u8,
    rate: u32,
    seconds: f64,
    hold_ms: Option<f64>,
) -> Result<Vec<f32>, String> {
    let ins = module
        .instruments
        .get(slot - 1)
        .ok_or_else(|| format!("instrument slot {slot} out of range"))?
        .clone();
    if ins.is_empty() {
        return Err(format!("instrument slot {slot} is empty"));
    }
    let mut m = Module::new(2);
    m.channels = 2;
    m.name = module.name.clone();
    m.speed = 6;
    m.bpm = 120;
    m.master_fx.enabled = false;
    m.orders = vec![0];
    m.patterns = vec![Pattern::new(64, 2)];
    m.instruments[0] = ins;
    let row_ms = 6.0 * (2.5 / 120.0) * 1000.0; // 125 ms per row
    let cell = Cell {
        note,
        instrument: 1,
        volume: if vol == 0 { 0 } else { 0x10 + vol.min(64) },
        ..Cell::default()
    };
    if let Some(c) = m.patterns[0].get_mut(0, 0, 2) {
        *c = cell;
    }
    if let Some(hold) = hold_ms {
        let row = ((hold.max(1.0) / row_ms).round() as usize).clamp(1, 62);
        if let Some(c) = m.patterns[0].get_mut(row, 0, 2) {
            c.note = NOTE_OFF;
        }
    }
    let mix = MixSnapshot::default();
    let (pcm, _) = render_song_or_pattern(m, &mix, rate, seconds.min(8.0), None, None);
    Ok(pcm)
}

fn render_pattern_channel(
    module: &Module,
    pat_idx: usize,
    ch: usize,
    rate: u32,
    seconds: f64,
) -> Result<Vec<f32>, String> {
    let mut m = module.clone();
    m.master_fx.enabled = false;
    let mut mix = MixSnapshot::default();
    mix.mute = [false; crate::model::MAX_CHANNELS];
    mix.solo = [false; crate::model::MAX_CHANNELS];
    if ch < crate::model::MAX_CHANNELS {
        mix.solo[ch] = true;
    }
    let (pcm, _) = render_song_or_pattern(m, &mix, rate, seconds.min(8.0), Some(pat_idx), Some(ch));
    Ok(pcm)
}

fn envelope_metrics(pcm: &[f32], rate: u32) -> (f64, f64, f64, f64, f64) {
    let frames = pcm.len() / 2;
    if frames == 0 {
        return (0.0, 0.0, 0.0, -120.0, 0.0);
    }
    let win = ((rate as f64 * 0.005).round() as usize).max(16);
    let mut env = Vec::new();
    let mut i = 0usize;
    while i < frames {
        let end = (i + win).min(frames);
        let mut sum = 0.0f64;
        for f in i..end {
            let l = pcm[f * 2] as f64;
            let r = pcm[f * 2 + 1] as f64;
            sum += l * l + r * r;
        }
        env.push((sum / (2.0 * (end - i) as f64)).sqrt());
        i = end;
    }
    if env.is_empty() {
        return (0.0, 0.0, 0.0, -120.0, 0.0);
    }
    let peak = env.iter().copied().fold(0.0f64, f64::max);
    if peak <= 1e-9 {
        return (0.0, 0.0, 0.0, -120.0, 0.0);
    }
    let peak_idx = env
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(i, _)| i)
        .unwrap_or(0);
    let hop_ms = win as f64 / rate as f64 * 1000.0;
    let attack_ms = peak_idx as f64 * hop_ms;
    let decay_threshold = peak * 0.251; // about -12 dB from peak
    let mut decay_ms = 0.0f64;
    let mut found_decay = false;
    for (j, &v) in env.iter().enumerate().skip(peak_idx + 1) {
        if v <= decay_threshold {
            decay_ms = (j - peak_idx) as f64 * hop_ms;
            found_decay = true;
            break;
        }
    }
    if !found_decay {
        decay_ms = 0.0;
    }
    let tail = &env[env.len().saturating_sub(env.len().div_ceil(10).max(1))..];
    let tail_rms = (tail.iter().map(|v| v * v).sum::<f64>() / tail.len().max(1) as f64).sqrt();
    let sustain_db = to_db(tail_rms / peak);
    (
        attack_ms,
        decay_ms,
        peak,
        sustain_db,
        if found_decay { 1.0 } else { 0.0 },
    )
}

fn autocorrelation_harmonicity(pcm: &[f32], rate: u32) -> f64 {
    let frames = pcm.len() / 2;
    if frames < 256 {
        return 0.0;
    }
    let start = frames / 4;
    let seg_len = (frames - start).min(4096);
    if seg_len < 128 {
        return 0.0;
    }
    let mono: Vec<f64> = (0..seg_len)
        .map(|i| (pcm[(start + i) * 2] as f64 + pcm[(start + i) * 2 + 1] as f64) * 0.5)
        .collect();
    let mean = mono.iter().sum::<f64>() / mono.len() as f64;
    let centered: Vec<f64> = mono.iter().map(|v| v - mean).collect();
    let energy: f64 = centered.iter().map(|v| v * v).sum();
    if energy <= 1e-12 {
        return 0.0;
    }
    let min_lag = (rate as f64 / 1200.0).round() as usize;
    let max_lag = ((rate as f64 / 40.0).round() as usize).min(seg_len / 2);
    let mut best = 0.0f64;
    for lag in min_lag.max(1)..=max_lag.max(1) {
        if lag >= seg_len {
            break;
        }
        let mut num = 0.0f64;
        let mut e1 = 0.0f64;
        let mut e2 = 0.0f64;
        for i in lag..seg_len {
            let a = centered[i];
            let b = centered[i - lag];
            num += a * b;
            e1 += a * a;
            e2 += b * b;
        }
        let denom = (e1 * e2).sqrt();
        if denom > 1e-12 {
            let corr = (num / denom).clamp(-1.0, 1.0);
            if corr > best {
                best = corr;
            }
        }
    }
    best
}

fn analyze_pcm(pcm: &[f32], rate: u32, note: Option<u8>) -> Json {
    let frames = pcm.len() / 2;
    let mut peak = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut mid_sq = 0.0f64;
    let mut side_sq = 0.0f64;
    let mut sum_lr = 0.0f64;
    let mut sum_l_sq = 0.0f64;
    let mut sum_r_sq = 0.0f64;
    for pair in pcm.chunks_exact(2) {
        let l = pair[0] as f64;
        let r = pair[1] as f64;
        peak = peak.max(l.abs()).max(r.abs());
        sum_sq += l * l + r * r;
        sum_l_sq += l * l;
        sum_r_sq += r * r;
        sum_lr += l * r;
        let mid = (l + r) * 0.5;
        let side = (l - r) * 0.5;
        mid_sq += mid * mid;
        side_sq += side * side;
    }
    let n = frames.max(1) as f64;
    let rms = (sum_sq / (2.0 * n)).sqrt();
    let rms_db = to_db(rms);
    let peak_db = to_db(peak);
    let crest_db = peak_db - rms_db;
    let (attack_ms, decay_ms, _env_peak, sustain_db, has_decay) = envelope_metrics(pcm, rate);
    let side_rms = (side_sq / n).sqrt();
    let mid_rms = (mid_sq / n).sqrt();
    let stereo_width = if mid_rms > 1e-9 {
        side_rms / mid_rms
    } else {
        0.0
    };
    let corr_denom = (sum_l_sq * sum_r_sq).sqrt();
    let correlation = if corr_denom > 1e-12 {
        (sum_lr / corr_denom).clamp(-1.0, 1.0)
    } else {
        1.0
    };
    let spec = spectrum(pcm, rate);
    let bands: Vec<Json> = BANDS
        .iter()
        .enumerate()
        .map(|(i, (name, lo, hi))| {
            Json::obj(vec![
                ("name", Json::str(*name)),
                ("hz_low", Json::Number(*lo)),
                ("hz_high", Json::Number(*hi)),
                ("db", Json::Number(round1(spec.band_db(i)))),
                ("pct", Json::Number(round2(spec.band_pct(i)))),
            ])
        })
        .collect();
    let harmonic_ratio = if let Some(note) = note {
        let midi = note as f64 + 11.0;
        let f0 = 440.0 * 2.0f64.powf((midi - 69.0) / 12.0);
        if f0 > 0.0 && spec.total_energy > 1e-18 {
            let mut harm = 0.0f64;
            for k in 1..=16 {
                let target = f0 * k as f64;
                if target >= rate as f64 * 0.48 {
                    break;
                }
                let lo = target * 0.97;
                let hi = target * 1.03;
                for (bin, &p) in spec.power.iter().enumerate().skip(1) {
                    let freq = bin as f64 * spec.bin_hz;
                    if freq >= lo && freq <= hi {
                        harm += p;
                    }
                }
            }
            (harm / spec.total_energy).clamp(0.0, 1.0)
        } else {
            0.0
        }
    } else {
        autocorrelation_harmonicity(pcm, rate)
    };
    let noise_ratio = (1.0 - harmonic_ratio).clamp(0.0, 1.0);
    let character = if spec.total_energy <= 1e-18 {
        "silent"
    } else if harmonic_ratio < 0.22 || spec.flatness > 0.35 {
        "noisy"
    } else if harmonic_ratio > 0.62 && spec.flatness < 0.22 {
        if has_decay > 0.5 && attack_ms < 20.0 {
            "percussive_tonal"
        } else {
            "tonal"
        }
    } else {
        "mixed"
    };
    Json::obj(vec![
        ("frames", Json::int(frames as i64)),
        (
            "duration_s",
            Json::Number(round2(frames as f64 / rate as f64)),
        ),
        ("rate", Json::int(rate as i64)),
        ("peak", Json::Number(round3(peak))),
        ("peak_db", Json::Number(round1(peak_db))),
        ("rms", Json::Number(round3(rms))),
        ("rms_db", Json::Number(round1(rms_db))),
        ("crest_db", Json::Number(round1(crest_db))),
        ("attack_ms", Json::Number(round1(attack_ms))),
        ("decay_ms", Json::Number(round1(decay_ms))),
        ("decay_found", Json::Bool(has_decay > 0.5)),
        ("sustain_db", Json::Number(round1(sustain_db))),
        (
            "spectral_centroid_hz",
            Json::Number(round1(spec.centroid_hz)),
        ),
        (
            "spectral_rolloff85_hz",
            Json::Number(round1(spec.rolloff85_hz)),
        ),
        ("spectral_flatness", Json::Number(round3(spec.flatness))),
        ("harmonic_ratio", Json::Number(round3(harmonic_ratio))),
        ("noise_ratio", Json::Number(round3(noise_ratio))),
        (
            "harmonic_character",
            Json::str(if harmonic_ratio > 0.6 {
                "harmonic"
            } else if noise_ratio > 0.7 {
                "noisy"
            } else {
                "mixed"
            }),
        ),
        ("character", Json::str(character)),
        ("bands", Json::Array(bands)),
        ("stereo_width", Json::Number(round3(stereo_width))),
        ("stereo_correlation", Json::Number(round3(correlation))),
        ("stereo", Json::Bool(side_rms > 1e-5)),
    ])
}

impl crate::agent_api::AgentSession {
    pub(crate) fn analyze_timbre(&self, args: &Json) -> Result<Json, String> {
        let slot = args
            .get("slot")
            .and_then(crate::agent_api::parse_instrument_slot)
            .ok_or(
                "missing/invalid 1-based 'slot' (decimal 1..=128 or UI hex like \"0D\" = slot 13)",
            )?;
        let rate = args
            .get("rate")
            .and_then(Json::as_u64)
            .unwrap_or(44_100)
            .clamp(8_000, 96_000) as u32;
        let mode = args
            .get("mode")
            .and_then(Json::as_str)
            .unwrap_or(if args.get("pattern").is_some() {
                "pattern"
            } else {
                "note"
            })
            .trim()
            .to_ascii_lowercase();
        if mode == "pattern" {
            let pat_idx = args
                .get("pattern")
                .and_then(Json::as_usize)
                .unwrap_or_else(|| self.module.pattern_for_order(0));
            if pat_idx >= self.module.patterns.len() {
                return Err(format!("pattern {pat_idx} not found"));
            }
            let channels = self.module.channels.min(crate::model::MAX_CHANNELS);
            let ch = args
                .get("ch")
                .or_else(|| args.get("channel"))
                .and_then(Json::as_usize)
                .unwrap_or(0);
            if ch >= channels {
                return Err(format!(
                    "channel {ch} out of range (song has {channels} channels)"
                ));
            }
            let seconds = args
                .get("seconds")
                .and_then(Json::as_f64)
                .unwrap_or(2.0)
                .clamp(0.1, 8.0);
            let pcm = render_pattern_channel(&self.module, pat_idx, ch, rate, seconds)?;
            let metrics = analyze_pcm(&pcm, rate, None);
            return Ok(Json::obj(vec![
                ("mode", Json::str("pattern")),
                ("slot", Json::int(slot as i64)),
                (
                    "instrument_name",
                    Json::str(self.module.instruments[slot - 1].name.clone()),
                ),
                ("pattern", Json::int(pat_idx as i64)),
                ("ch", Json::int(ch as i64)),
                ("params", metrics),
            ]));
        }
        let note = match args.get("note") {
            Some(v) => {
                if let Some(s) = v.as_str() {
                    crate::agent_api::parse_note_name(s)
                        .filter(|&n| (1..=96).contains(&n))
                        .ok_or_else(|| format!("invalid note '{s}'"))?
                } else if let Some(n) = v.as_u64() {
                    if (1..=96).contains(&n) {
                        n as u8
                    } else {
                        return Err("note byte must be 1..=96".into());
                    }
                } else {
                    return Err("'note' must be a note name or byte 1..=96".into());
                }
            }
            None => 49,
        };
        let vol = args.get("vol").and_then(Json::as_u64).unwrap_or(64).min(64) as u8;
        let seconds = args
            .get("seconds")
            .and_then(Json::as_f64)
            .unwrap_or(1.5)
            .clamp(0.1, 8.0);
        let hold_ms = args.get("hold_ms").and_then(Json::as_f64);
        let pcm = render_single_note(&self.module, slot, note, vol, rate, seconds, hold_ms)?;
        let metrics = analyze_pcm(&pcm, rate, Some(note));
        Ok(Json::obj(vec![
            ("mode", Json::str("note")),
            ("slot", Json::int(slot as i64)),
            (
                "instrument_name",
                Json::str(self.module.instruments[slot - 1].name.clone()),
            ),
            ("note", Json::str(crate::model::note_to_string(note))),
            ("note_byte", Json::int(note as i64)),
            ("params", metrics),
        ]))
    }
}
