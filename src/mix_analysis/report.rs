//! Public analysis entry points: mix, spectrum, clipping, masking, stems and
//! arrangement reports.

use super::dsp::*;
use super::feedback::*;
use crate::engine::MixSnapshot;
use crate::json::Json;
use crate::model::{Module, MAX_CHANNELS, MAX_ORDERS};

// ---------------------------------------------------------------------------
// Public analysis entry points
// ---------------------------------------------------------------------------

/// Full master mix report: levels, true peak, LUFS, stereo, spectrum, clipping
/// safety and deterministic feedback.
pub fn analyze_mix(module: &Module, mix: &MixSnapshot, opts: AnalysisOpts) -> Result<Json, String> {
    let opts = opts.sanitized(30.0);
    let render_opts = RenderOpts {
        rate: opts.rate,
        max_seconds: opts.seconds,
        start_order: opts.start_order,
        limiter_enabled: opts.limiter_enabled,
        limiter_ceiling_db: opts.limiter_ceiling_db,
        master_fx_enabled: true,
    };
    let heard = render_with(module, mix, &render_opts, None);
    // Raw (limiter bypassed) pass to detect overloads hidden by limiting.
    let raw = render_with(
        module,
        mix,
        &RenderOpts {
            limiter_enabled: false,
            ..render_opts
        },
        None,
    );
    let rate = opts.rate;
    let base = basic_metrics(&heard.pcm, rate);
    let spec = spectrum(&heard.pcm, rate);
    let raw_spec_peak = raw.pcm.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    let _ = raw_spec_peak;
    let (out_clip_samples, out_events, _) = clip_events(&heard.pcm, rate, 0.999);
    let (raw_clip_samples, raw_events, dropped_raw) = clip_events(&raw.pcm, rate, 0.9999);
    let info = ClipInfo {
        frames: heard.frames,
        output_clip_samples: out_clip_samples,
        limiter_hits: heard.limiter_hits,
        limiter_enabled: heard.limiter_enabled,
        limiter_ceiling_db: heard.limiter_ceiling_db,
        raw_over_frames: raw.hard_clip_frames,
        raw_clip_samples,
    };
    let get_f = |key: &str| -> f64 { base.get(key).and_then(Json::as_f64).unwrap_or(0.0) };
    let active_chs = active_channels_with_notes(module, mix);
    let feedback = mix_feedback(
        module,
        mix,
        get_f("peak_db"),
        get_f("true_peak_db"),
        get_f("crest_factor_db"),
        get_f("lufs_integrated"),
        get_f("dc_offset"),
        get_f("stereo_correlation"),
        get_f("stereo_width"),
        &active_chs,
        &info,
        &spec,
    );
    let mut fields = match base {
        Json::Object(pairs) => pairs,
        _ => Vec::new(),
    };
    fields.push(("dominant_band".to_string(), Json::str(spec.dominant_band())));
    fields.push((
        "spectral_centroid_hz".to_string(),
        Json::Number(round1(spec.centroid_hz)),
    ));
    fields.push((
        "spectral_rolloff85_hz".to_string(),
        Json::Number(round1(spec.rolloff85_hz)),
    ));
    fields.push((
        "spectral_flatness".to_string(),
        Json::Number(round3(spec.flatness)),
    ));
    fields.push(("bands_db".to_string(), spec.bands_db_json()));
    fields.push(("bands_pct".to_string(), spec.bands_pct_json()));
    fields.push((
        "clipping".to_string(),
        clipping_json(&info, &out_events, &raw_events, dropped_raw),
    ));
    fields.push((
        "active_channels".to_string(),
        Json::Array(active_chs.iter().map(|&c| Json::int(c as i64)).collect()),
    ));
    fields.push(("truncated".to_string(), Json::Bool(heard.truncated)));
    fields.push(("feedback".to_string(), build_feedback_json(feedback)));
    Ok(Json::Object(fields))
}

/// Detailed spectrum: 10 mix bands, 30 third-octave bands, strongest peaks,
/// centroid, 85% rolloff and flatness.
pub fn analyze_spectrum(
    module: &Module,
    mix: &MixSnapshot,
    opts: AnalysisOpts,
) -> Result<Json, String> {
    let opts = opts.sanitized(30.0);
    let heard = render_with(
        module,
        mix,
        &RenderOpts {
            rate: opts.rate,
            max_seconds: opts.seconds,
            start_order: opts.start_order,
            limiter_enabled: opts.limiter_enabled,
            limiter_ceiling_db: opts.limiter_ceiling_db,
            master_fx_enabled: true,
        },
        None,
    );
    let spec = spectrum(&heard.pcm, opts.rate);
    let base = basic_metrics(&heard.pcm, opts.rate);
    let third: Vec<Json> = THIRD_CENTERS
        .iter()
        .enumerate()
        .map(|(i, &hz)| {
            let e = spec.third_energy[i];
            let pct = if spec.total_energy > 1e-18 {
                e / spec.total_energy * 100.0
            } else {
                0.0
            };
            Json::obj(vec![
                ("hz", Json::Number(hz)),
                ("db", Json::Number(round1(pwr_db(e)))),
                ("pct", Json::Number(round2(pct))),
            ])
        })
        .collect();
    let top_db = spec
        .peaks
        .first()
        .map(|&(_, p)| pwr_db(p))
        .unwrap_or(SILENCE_DB);
    let peaks: Vec<Json> = spec
        .peaks
        .iter()
        .map(|&(hz, p)| {
            Json::obj(vec![
                ("hz", Json::Number(round1(hz))),
                ("db", Json::Number(round1(pwr_db(p)))),
                ("relative_db", Json::Number(round1(pwr_db(p) - top_db))),
            ])
        })
        .collect();
    let windows = spec.windows;
    let _ = &spec.power;
    let _ = spec.bin_hz;
    Ok(Json::obj(vec![
        ("rate", Json::int(opts.rate as i64)),
        (
            "duration_s",
            Json::Number(round2(heard.frames as f64 / opts.rate as f64)),
        ),
        ("frames", Json::int(heard.frames as i64)),
        ("windows", Json::int(windows as i64)),
        ("silent", Json::Bool(spec.total_energy <= 1e-18)),
        ("dominant_band", Json::str(spec.dominant_band())),
        ("centroid_hz", Json::Number(round1(spec.centroid_hz))),
        ("rolloff85_hz", Json::Number(round1(spec.rolloff85_hz))),
        ("flatness", Json::Number(round3(spec.flatness))),
        ("bands_db", spec.bands_db_json()),
        ("bands_pct", spec.bands_pct_json()),
        ("third_octave", Json::Array(third)),
        ("top_peaks", Json::Array(peaks)),
        ("level", base),
        ("truncated", Json::Bool(heard.truncated)),
    ]))
}

/// Detailed clipping/limiter report (both the heard render and a limiter-bypass
/// pass that exposes overloads).
pub fn analyze_clipping(
    module: &Module,
    mix: &MixSnapshot,
    opts: AnalysisOpts,
) -> Result<Json, String> {
    let opts = opts.sanitized(30.0);
    let heard = render_with(
        module,
        mix,
        &RenderOpts {
            rate: opts.rate,
            max_seconds: opts.seconds,
            start_order: opts.start_order,
            limiter_enabled: opts.limiter_enabled,
            limiter_ceiling_db: opts.limiter_ceiling_db,
            master_fx_enabled: true,
        },
        None,
    );
    let raw = render_with(
        module,
        mix,
        &RenderOpts {
            rate: opts.rate,
            max_seconds: opts.seconds,
            start_order: opts.start_order,
            limiter_enabled: false,
            limiter_ceiling_db: opts.limiter_ceiling_db,
            master_fx_enabled: true,
        },
        None,
    );
    let rate = opts.rate;
    let (out_clip_samples, out_events, out_dropped) = clip_events(&heard.pcm, rate, 0.999);
    let (raw_clip_samples, raw_events, raw_dropped) = clip_events(&raw.pcm, rate, 0.9999);
    let raw_peak = raw.pcm.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    let raw_rms = (raw
        .pcm
        .iter()
        .map(|&v| (v as f64) * (v as f64))
        .sum::<f64>()
        / raw.pcm.len().max(1) as f64)
        .sqrt();
    let info = ClipInfo {
        frames: heard.frames,
        output_clip_samples: out_clip_samples,
        limiter_hits: heard.limiter_hits,
        limiter_enabled: heard.limiter_enabled,
        limiter_ceiling_db: heard.limiter_ceiling_db,
        raw_over_frames: raw.hard_clip_frames,
        raw_clip_samples,
    };
    let base = basic_metrics(&heard.pcm, rate);
    let mut feedback = Vec::new();
    if info.raw_over_frames > 0 {
        feedback.push(feedback_item(
            "hard_clipping",
            Severity::Critical,
            &format!(
                "Raw mix exceeds 0 dBFS on {} frame(s) with the limiter bypassed.",
                info.raw_over_frames
            ),
            Some("Lower master/channel volume or reduce transient peaks."),
            None,
        ));
    }
    if info.limiter_enabled && info.limiter_hits > 0 {
        feedback.push(feedback_item(
            "limiter_activity",
            if info.limiter_hits as f64 / info.frames.max(1) as f64 > 0.01 {
                Severity::Warn
            } else {
                Severity::Info
            },
            &format!(
                "Limiter hit {} frame(s) at ceiling {:.2} dBFS.",
                info.limiter_hits, info.limiter_ceiling_db
            ),
            Some("Check headroom; a few peak catches are normal, constant limiting is not."),
            None,
        ));
    }
    if info.output_clip_samples > 0 {
        feedback.push(feedback_item(
            "output_clipping",
            Severity::Warn,
            &format!(
                "Heard output reaches 0 dBFS on {} sample(s).",
                info.output_clip_samples
            ),
            Some("Enable the limiter or lower master volume."),
            None,
        ));
    }
    if feedback.is_empty() {
        feedback.push(feedback_item(
            "clean_headroom",
            Severity::Info,
            "No hard clipping or limiter overload detected in the analyzed window.",
            None,
            None,
        ));
    }
    let _ = out_dropped;
    Ok(Json::obj(vec![
        ("rate", Json::int(rate as i64)),
        ("frames", Json::int(heard.frames as i64)),
        (
            "duration_s",
            Json::Number(round2(heard.frames as f64 / rate as f64)),
        ),
        ("level", base),
        (
            "clipping",
            clipping_json(&info, &out_events, &raw_events, raw_dropped),
        ),
        (
            "raw_limiter_bypassed",
            Json::obj(vec![
                ("peak_db", Json::Number(round2(to_db(raw_peak as f64)))),
                ("rms_db", Json::Number(round2(to_db(raw_rms)))),
                ("hard_clip_frames", Json::int(raw.hard_clip_frames as i64)),
                ("raw_clip_samples", Json::int(raw_clip_samples as i64)),
                ("clip_events", Json::Array(raw_events.clone())),
            ]),
        ),
        ("truncated", Json::Bool(heard.truncated)),
        ("feedback", build_feedback_json(feedback)),
    ]))
}

/// Per-channel spectral isolation + pairwise masking conflicts.
pub fn analyze_masking(
    module: &Module,
    mix: &MixSnapshot,
    opts: AnalysisOpts,
) -> Result<Json, String> {
    let opts = opts.sanitized(15.0);
    let ch_count = module.channels.min(MAX_CHANNELS);
    let candidates = audible_channels(mix, ch_count);
    let render_opts = RenderOpts {
        rate: opts.rate,
        max_seconds: opts.seconds,
        start_order: opts.start_order,
        limiter_enabled: false,
        limiter_ceiling_db: opts.limiter_ceiling_db,
        master_fx_enabled: false,
    };
    struct StemData {
        ch: usize,
        lufs: f64,
        rms_db: f64,
        peak_db: f64,
        centroid: f64,
        bands_pct: [f64; 10],
        third: [f64; 30],
        energy: f64,
    }
    let mut stems: Vec<StemData> = Vec::new();
    for ch in candidates {
        let r = render_with(module, mix, &render_opts, Some(ch));
        let peak = r.pcm.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        if peak < 1e-4 {
            continue;
        }
        let base = basic_metrics(&r.pcm, opts.rate);
        let spec = spectrum(&r.pcm, opts.rate);
        let bands_pct = BANDS.map(|_| 0.0f64);
        let mut bp = bands_pct;
        for i in 0..10 {
            bp[i] = spec.band_pct(i);
        }
        let lufs = base
            .get("lufs_integrated")
            .and_then(Json::as_f64)
            .unwrap_or(-70.0);
        let rms_db = base
            .get("rms_db")
            .and_then(Json::as_f64)
            .unwrap_or(SILENCE_DB);
        let peak_db = base
            .get("peak_db")
            .and_then(Json::as_f64)
            .unwrap_or(SILENCE_DB);
        stems.push(StemData {
            ch,
            lufs,
            rms_db,
            peak_db,
            centroid: spec.centroid_hz,
            bands_pct: bp,
            third: spec.third_energy,
            energy: spec.total_energy,
        });
    }
    let channels_json: Vec<Json> = stems
        .iter()
        .map(|s| {
            let mut b = Vec::new();
            for i in 0..10 {
                b.push((BANDS[i].0, Json::Number(round1(s.bands_pct[i]))));
            }
            Json::obj(vec![
                ("ch", Json::int(s.ch as i64)),
                ("lufs_integrated", Json::Number(round1(s.lufs))),
                ("rms_db", Json::Number(round2(s.rms_db))),
                ("peak_db", Json::Number(round2(s.peak_db))),
                ("centroid_hz", Json::Number(round1(s.centroid))),
                ("spectral_energy", Json::Number(s.energy)),
                ("bands_pct", Json::obj(b)),
            ])
        })
        .collect();
    let mut pairs: Vec<(f64, f64, f64, usize, usize, Vec<&'static str>)> = Vec::new();
    for i in 0..stems.len() {
        for j in (i + 1)..stems.len() {
            let a = &stems[i];
            let b = &stems[j];
            let mut min_sum = 0.0f64;
            let mut max_sum = 0.0f64;
            let mut band_overlap = [(0.0f64, 0usize); 30];
            for k in 0..30 {
                let ea = a.third[k];
                let eb = b.third[k];
                let mn = ea.min(eb);
                let mx = ea.max(eb);
                min_sum += mn;
                max_sum += mx;
                band_overlap[k] = (mn, k);
            }
            let ea_tot: f64 = a.third.iter().sum();
            let eb_tot: f64 = b.third.iter().sum();
            let quieter = ea_tot.min(eb_tot);
            let overlap_pct = if max_sum > 1e-18 {
                100.0 * min_sum / max_sum
            } else {
                0.0
            };
            let conflict_pct = if quieter > 1e-18 {
                (100.0 * min_sum / quieter).min(100.0)
            } else {
                0.0
            };
            let level_diff_db = (a.lufs - b.lufs).abs();
            // Shared energy concentrated in the 10 mix bands (for readable advice).
            let mut shared = [0.0f64; 10];
            for k in 0..30 {
                let c = THIRD_CENTERS[k];
                for (bi, &(_, lo, hi)) in BANDS.iter().enumerate() {
                    if c >= lo && c < hi {
                        shared[bi] += band_overlap[k].0;
                        break;
                    }
                }
            }
            let mut order: Vec<usize> = (0..10).collect();
            order.sort_by(|&x, &y| {
                shared[y]
                    .partial_cmp(&shared[x])
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(x.cmp(&y))
            });
            let mut top_bands = Vec::new();
            for &bi in order.iter().take(3) {
                if shared[bi] > 1e-18 {
                    top_bands.push(BANDS[bi].0);
                }
            }
            pairs.push((
                overlap_pct,
                conflict_pct,
                level_diff_db,
                a.ch,
                b.ch,
                top_bands,
            ));
        }
    }
    pairs.sort_by(|a, b| {
        let score_a = a.0 * a.1;
        let score_b = b.0 * b.1;
        score_b
            .partial_cmp(&score_a)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.3.cmp(&b.3))
            .then(a.4.cmp(&b.4))
    });
    let mut feedback = Vec::new();
    let pairs_json: Vec<Json> = pairs
        .iter()
        .map(|&(overlap, conflict, level_diff, ca, cb, ref top_bands)| {
            let severity = if overlap >= 55.0 && conflict >= 50.0 && level_diff <= 9.0 {
                "high"
            } else if overlap >= 35.0 && conflict >= 30.0 && level_diff <= 12.0 {
                "medium"
            } else {
                "low"
            };
            if severity == "high" && feedback.len() < 4 {
                feedback.push(feedback_item(
                    "masking_conflict",
                    Severity::Warn,
                    &format!(
                        "Channels {:02X} and {:02X} share {:.0}% spectral overlap (level gap {:.1} dB); they compete in {}.",
                        ca + 1,
                        cb + 1,
                        overlap,
                        level_diff,
                        if top_bands.is_empty() {
                            "the same bands".to_string()
                        } else {
                            top_bands.join("/")
                        }
                    ),
                    Some("Pan them apart, lower the supporting part, or reshape one part's register/octave."),
                    Some(&[ca, cb]),
                ));
            }
            Json::obj(vec![
                ("a", Json::int(ca as i64)),
                ("b", Json::int(cb as i64)),
                ("overlap_pct", Json::Number(round1(overlap))),
                ("conflict_pct", Json::Number(round1(conflict))),
                ("level_diff_db", Json::Number(round1(level_diff))),
                ("severity", Json::str(severity)),
                (
                    "shared_bands",
                    Json::Array(top_bands.iter().map(|s| Json::str(*s)).collect()),
                ),
            ])
        })
        .collect();
    if feedback.is_empty() {
        if stems.len() < 2 {
            feedback.push(feedback_item(
                "not_enough_channels",
                Severity::Info,
                "Fewer than two audible channels have content, so there is little masking to measure.",
                Some("Add another part or unmute channels to analyze masking."),
                None,
            ));
        } else {
            feedback.push(feedback_item(
                "low_masking",
                Severity::Info,
                "No strong pairwise spectral masking detected between active channels.",
                None,
                None,
            ));
        }
    }
    Ok(Json::obj(vec![
        ("rate", Json::int(opts.rate as i64)),
        ("seconds", Json::Number(round2(opts.seconds))),
        ("channels", Json::Array(channels_json)),
        ("pairs", Json::Array(pairs_json)),
        ("feedback", build_feedback_json(feedback)),
        (
            "note",
            Json::str("Each channel is rendered isolated pre-master (Master FX and limiter off) for linear spectral comparison."),
        ),
    ]))
}

/// Compare the master mix against the sum of per-channel stems and against a
/// direct pre-master render. Explains the difference caused by Master FX and
/// the limiter.
pub fn compare_stems(
    module: &Module,
    mix: &MixSnapshot,
    opts: AnalysisOpts,
) -> Result<Json, String> {
    let opts = opts.sanitized(30.0);
    let heard_opts = RenderOpts {
        rate: opts.rate,
        max_seconds: opts.seconds,
        start_order: opts.start_order,
        limiter_enabled: opts.limiter_enabled,
        limiter_ceiling_db: opts.limiter_ceiling_db,
        master_fx_enabled: true,
    };
    let premaster_opts = RenderOpts {
        limiter_enabled: false,
        master_fx_enabled: false,
        ..heard_opts
    };
    let master = render_with(module, mix, &heard_opts, None);
    let premaster = render_with(module, mix, &premaster_opts, None);
    let ch_count = module.channels.min(MAX_CHANNELS);
    let candidates = audible_channels(mix, ch_count);
    let mut sum: Vec<f64> = vec![0.0; premaster.pcm.len()];
    struct StemInfo {
        ch: usize,
        active: bool,
        energy: f64,
        instrument: String,
        metrics: Json,
    }
    let mut stems: Vec<StemInfo> = Vec::new();
    let mut total_stem_energy = 0.0f64;
    for ch in candidates {
        let r = render_with(module, mix, &premaster_opts, Some(ch));
        let peak = r.pcm.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        let energy: f64 = r.pcm.iter().map(|&v| (v as f64) * (v as f64)).sum();
        total_stem_energy += energy;
        let active = peak >= 1e-4;
        if active {
            for (dst, &v) in sum.iter_mut().zip(r.pcm.iter()) {
                *dst += v as f64;
            }
        }
        // First instrument used on this channel across the order list.
        let mut instrument = String::new();
        'find_ins: for slot in 0..module.orders.len() {
            let rows = module
                .pattern_at(module.pattern_for_order(slot))
                .map(|p| p.rows)
                .unwrap_or(0);
            for row in 0..rows {
                let cell = module.arranger_cell(slot, ch, row);
                if cell.instrument != 0 {
                    if let Some(ins) = module.instruments.get(cell.instrument as usize - 1) {
                        if !ins.name.trim().is_empty() {
                            instrument = ins.name.clone();
                        }
                    }
                    if !instrument.is_empty() {
                        break 'find_ins;
                    }
                }
            }
        }
        stems.push(StemInfo {
            ch,
            active,
            energy,
            instrument,
            metrics: basic_metrics(&r.pcm, opts.rate),
        });
    }
    let mut re_stems = Vec::with_capacity(stems.len());
    for s in &stems {
        let mut fields = vec![
            ("ch", Json::int(s.ch as i64)),
            ("active", Json::Bool(s.active)),
            ("instrument", Json::str(s.instrument.clone())),
            (
                "energy_share_pct",
                Json::Number(round1(if total_stem_energy > 1e-18 {
                    s.energy / total_stem_energy * 100.0
                } else {
                    0.0
                })),
            ),
        ];
        if let Json::Object(pairs) = &s.metrics {
            for (k, v) in pairs {
                fields.push((k.as_str(), v.clone()));
            }
        }
        re_stems.push(Json::obj(fields));
    }
    let sum_f32: Vec<f32> = sum.iter().map(|&v| v.clamp(-1.0, 1.0) as f32).collect();
    let sum_json = basic_metrics(&sum_f32, opts.rate);
    let premaster_json = basic_metrics(&premaster.pcm, opts.rate);
    let master_json = basic_metrics(&master.pcm, opts.rate);

    // Compare sum vs direct premaster sample-by-sample.
    let n = sum.len().min(premaster.pcm.len());
    let mut diff_peak = 0.0f64;
    let mut ref_peak = 0.0f64;
    for i in 0..n {
        let d = sum[i] - premaster.pcm[i] as f64;
        diff_peak = diff_peak.max(d.abs());
        ref_peak = ref_peak.max((premaster.pcm[i] as f64).abs());
    }
    let max_diff_db = to_db(diff_peak);
    let ref_db = to_db(ref_peak);
    let matches = max_diff_db <= ref_db - 80.0 || diff_peak < 1e-6;

    let get_f = |j: &Json, key: &str| -> f64 { j.get(key).and_then(Json::as_f64).unwrap_or(0.0) };
    let lufs_delta =
        get_f(&sum_json, "lufs_integrated") - get_f(&premaster_json, "lufs_integrated");
    let peak_delta = get_f(&sum_json, "peak_db") - get_f(&premaster_json, "peak_db");
    let rms_delta = get_f(&sum_json, "rms_db") - get_f(&premaster_json, "rms_db");
    let master_lufs_delta =
        get_f(&master_json, "lufs_integrated") - get_f(&premaster_json, "lufs_integrated");
    let master_peak_delta = get_f(&master_json, "peak_db") - get_f(&premaster_json, "peak_db");
    let master_true_peak_delta =
        get_f(&master_json, "true_peak_db") - get_f(&premaster_json, "true_peak_db");

    let master_spec = spectrum(&master.pcm, opts.rate);
    let sum_spec = spectrum(&sum_f32, opts.rate);
    let band_delta: Vec<(&str, Json)> = BANDS
        .iter()
        .enumerate()
        .map(|(i, &(name, _, _))| {
            (
                name,
                Json::Number(round1(master_spec.band_pct(i) - sum_spec.band_pct(i))),
            )
        })
        .collect();

    let mut feedback = Vec::new();
    if premaster.frames == 0 || get_f(&premaster_json, "peak_db") <= -60.0 {
        feedback.push(feedback_item(
            "stems_silent",
            Severity::Warn,
            "Pre-master mix is silent; stems have no audible content.",
            Some("Check pattern notes, sample data and mutes."),
            None,
        ));
    }
    if !matches {
        feedback.push(feedback_item(
            "stem_sum_mismatch",
            Severity::Warn,
            &format!(
                "Sum of stems differs from the direct pre-master render by {:.1} dB peak.",
                max_diff_db
            ),
            Some("Check whether a channel render failed; offline isolated stems are expected to sum linearly."),
            None,
        ));
    }
    if master_lufs_delta.abs() > 1.5 {
        feedback.push(feedback_item(
            "master_bus_shaping",
            Severity::Info,
            &format!(
                "Master FX/limiter change integrated loudness by {:+.1} LU relative to the pre-master sum.",
                master_lufs_delta
            ),
            Some("This is expected when Master FX/limiter are active; compare pre-master for raw balance."),
            None,
        ));
    }
    if master.limiter_hits > 0 {
        feedback.push(feedback_item(
            "limiter_activity",
            if master.limiter_hits as f64 / master.frames.max(1) as f64 > 0.01 {
                Severity::Warn
            } else {
                Severity::Info
            },
            &format!(
                "Master limiter caught {} frame(s) while rendering the master.",
                master.limiter_hits
            ),
            Some("Leave more headroom or rely on the pre-master comparison to judge balance."),
            None,
        ));
    }
    if feedback.is_empty() {
        feedback.push(feedback_item(
            "stems_match",
            Severity::Info,
            "Channel stems sum to the pre-master mix; Master FX/limiter differences are documented above.",
            None,
            None,
        ));
    }

    Ok(Json::obj(vec![
        ("rate", Json::int(opts.rate as i64)),
        ("seconds", Json::Number(round2(opts.seconds))),
        ("master_fx_active", Json::Bool(module.master_fx.enabled)),
        ("limiter_enabled", Json::Bool(heard_opts.limiter_enabled)),
        ("master", master_json),
        ("premaster_direct", premaster_json),
        ("stems_sum_premaster", sum_json),
        (
            "sum_vs_premaster",
            Json::obj(vec![
                ("lufs_delta", Json::Number(round2(lufs_delta))),
                ("peak_delta_db", Json::Number(round2(peak_delta))),
                ("rms_delta_db", Json::Number(round2(rms_delta))),
                ("max_sample_diff_db", Json::Number(round2(max_diff_db))),
                ("matches", Json::Bool(matches)),
            ]),
        ),
        (
            "master_vs_premaster",
            Json::obj(vec![
                ("lufs_delta", Json::Number(round2(master_lufs_delta))),
                ("peak_delta_db", Json::Number(round2(master_peak_delta))),
                (
                    "true_peak_delta_db",
                    Json::Number(round2(master_true_peak_delta)),
                ),
                ("band_pct_delta", Json::obj(band_delta)),
            ]),
        ),
        ("stems", Json::Array(re_stems)),
        ("limiter_hits", Json::int(master.limiter_hits as i64)),
        ("feedback", build_feedback_json(feedback)),
    ]))
}

/// Arrangement overview: per-order nominal timing, measured energy, channel
/// activity and skill-oriented feedback.
pub fn analyze_arrangement(
    module: &Module,
    mix: &MixSnapshot,
    opts: AnalysisOpts,
) -> Result<Json, String> {
    let opts = opts.sanitized(120.0);
    let rate = opts.rate;
    let orders = module.orders.len();
    let bpm = module.bpm.clamp(32, 255) as f64;
    let speed = module.speed.clamp(1, 31) as f64;
    let row_s = speed * 2.5 / bpm;
    let mut cum_s = 0.0f64;
    let mut order_spans: Vec<(usize, usize, f64, f64, usize, f64)> = Vec::new();
    for slot in 0..orders {
        let pat = module.pattern_for_order(slot);
        let rows = module.pattern_at(pat).map(|p| p.rows).unwrap_or(0);
        let dur = rows as f64 * row_s;
        let start = cum_s;
        cum_s += dur;
        order_spans.push((slot, pat, start, cum_s, rows, dur));
    }
    let total_nominal_s = cum_s;
    let heard = render_with(
        module,
        mix,
        &RenderOpts {
            rate,
            max_seconds: opts.seconds.min(total_nominal_s.max(0.25)),
            start_order: 0,
            limiter_enabled: opts.limiter_enabled,
            limiter_ceiling_db: opts.limiter_ceiling_db,
            master_fx_enabled: true,
        },
        None,
    );
    let rendered_frames = heard.frames;
    let mut orders_json = Vec::with_capacity(orders);
    let mut empty_orders = Vec::new();
    let mut silent_orders = Vec::new();
    let mut max_energy_db = SILENCE_DB;
    let mut min_active_energy = f64::INFINITY;
    let mut feedback = Vec::new();
    let mut prev_lufs: Option<(usize, f64)> = None;
    for &(slot, pat, start_s, end_s, rows, dur) in &order_spans {
        let start_f = ((start_s * rate as f64).round() as usize).min(rendered_frames);
        let end_f = ((end_s * rate as f64).round() as usize).min(rendered_frames);
        let mut peak = 0.0f64;
        let mut sum_sq = 0.0f64;
        let mut frames = 0usize;
        if end_f > start_f {
            let slice = &heard.pcm[start_f * 2..end_f * 2];
            for pair in slice.chunks_exact(2) {
                let l = pair[0] as f64;
                let r = pair[1] as f64;
                peak = peak.max(l.abs()).max(r.abs());
                sum_sq += (l * l + r * r) * 0.5;
                frames += 1;
            }
        }
        let energy_db = if frames > 0 && sum_sq > 1e-12 {
            10.0 * (sum_sq / frames as f64).log10()
        } else {
            SILENCE_DB
        };
        let measured = end_f > start_f;
        let mut cell_count = 0usize;
        let mut note_count = 0usize;
        let mut active_notes_per_ch = vec![0usize; module.channels];
        let mut active_orders = vec![false; module.channels];
        for row in 0..rows {
            for ch in 0..module.channels.min(MAX_CHANNELS) {
                let cell = module.arranger_cell(slot, ch, row);
                if !cell.is_empty() {
                    cell_count += 1;
                }
                if (1..=96).contains(&cell.note) {
                    note_count += 1;
                    active_notes_per_ch[ch] += 1;
                    active_orders[ch] = true;
                }
            }
        }
        if note_count == 0 {
            empty_orders.push(slot);
        }
        if measured && energy_db <= -70.0 {
            silent_orders.push(slot);
        }
        if measured && energy_db > -70.0 {
            max_energy_db = max_energy_db.max(energy_db);
            min_active_energy = min_active_energy.min(energy_db);
        }
        let lufs_slice = if frames > 0 {
            loudness(&heard.pcm[start_f * 2..end_f * 2], rate).integrated
        } else {
            -70.0
        };
        if let Some((prev_slot, prev_l)) = prev_lufs {
            if measured
                && lufs_slice > -70.0
                && prev_l > -70.0
                && (lufs_slice - prev_l).abs() >= 12.0
            {
                feedback.push(feedback_item(
                    "arrangement_level_jump",
                    Severity::Info,
                    &format!(
                        "Order {} to {} jumps {:.0} dB in loudness ({:.1} -> {:.1} LUFS).",
                        prev_slot, slot, (lufs_slice - prev_l).abs(), prev_l, lufs_slice
                    ),
                    Some("A big jump can be a dramatic transition; if unintended, balance channel volumes or density."),
                    None,
                ));
            }
        }
        if measured && lufs_slice > -70.0 {
            prev_lufs = Some((slot, lufs_slice));
        }
        let mut active_list = Vec::new();
        for (ch, active) in active_orders.iter().enumerate() {
            if *active {
                active_list.push(ch);
            }
        }
        orders_json.push(Json::obj(vec![
            ("slot", Json::int(slot as i64)),
            ("pattern", Json::int(pat as i64)),
            ("rows", Json::int(rows as i64)),
            ("start_s", Json::Number(round2(start_s))),
            ("duration_s", Json::Number(round2(dur))),
            ("measured", Json::Bool(measured)),
            ("energy_db", Json::Number(round1(energy_db))),
            ("peak_db", Json::Number(round2(to_db(peak)))),
            ("lufs_integrated", Json::Number(round1(lufs_slice))),
            ("cells", Json::int(cell_count as i64)),
            ("notes", Json::int(note_count as i64)),
            (
                "active_channels",
                Json::Array(active_list.iter().map(|&c| Json::int(c as i64)).collect()),
            ),
        ]));
    }
    let mut channel_json = Vec::new();
    let mut sparse_channels = Vec::new();
    for ch in 0..module.channels.min(MAX_CHANNELS) {
        let notes = channel_note_counts(module, ch);
        let mut slots_active = 0usize;
        for slot in 0..orders {
            let rows = module
                .pattern_at(module.pattern_for_order(slot))
                .map(|p| p.rows)
                .unwrap_or(0);
            if (0..rows).any(|row| (1..=96).contains(&module.arranger_cell(slot, ch, row).note)) {
                slots_active += 1;
            }
        }
        if notes > 0 && orders > 0 && slots_active * 4 <= orders {
            sparse_channels.push((ch, slots_active));
        }
        channel_json.push(Json::obj(vec![
            ("ch", Json::int(ch as i64)),
            ("notes", Json::int(notes as i64)),
            ("orders_active", Json::int(slots_active as i64)),
            (
                "order_coverage_pct",
                Json::Number(round1(if orders > 0 {
                    slots_active as f64 / orders as f64 * 100.0
                } else {
                    0.0
                })),
            ),
        ]));
    }
    let pattern_use: Vec<usize> = (0..module.patterns.len())
        .map(|p| module.orders.iter().filter(|&&o| o as usize == p).count())
        .collect();
    let unused_patterns: Vec<usize> = pattern_use
        .iter()
        .enumerate()
        .filter(|&(_, &n)| n == 0)
        .map(|(i, _)| i)
        .collect();
    let used_count = pattern_use.iter().filter(|&&n| n > 0).count();
    let unique_notes = {
        let mut set = std::collections::BTreeSet::new();
        for slot in 0..orders {
            let rows = module
                .pattern_at(module.pattern_for_order(slot))
                .map(|p| p.rows)
                .unwrap_or(0);
            for row in 0..rows {
                for ch in 0..module.channels.min(MAX_CHANNELS) {
                    let c = module.arranger_cell(slot, ch, row);
                    if (1..=96).contains(&c.note) {
                        set.insert(c.note);
                    }
                }
            }
        }
        set.len()
    };

    if orders == 1 {
        feedback.push(feedback_item(
            "single_order",
            Severity::Info,
            "The song has only one order slot; arrangement contrast is not possible yet.",
            Some("Use create_pattern/clone_pattern and edit_arrangement to build intro/A/B sections."),
            None,
        ));
    }
    if !empty_orders.is_empty() {
        feedback.push(feedback_item(
            "empty_orders",
            Severity::Warn,
            &format!(
                "{} order slot(s) contain no notes: {:?}.",
                empty_orders.len(),
                &empty_orders[..empty_orders.len().min(8)]
            ),
            Some("Fill or remove them with set_matrix_orders/edit_arrangement."),
            None,
        ));
    }
    if !silent_orders.is_empty() {
        feedback.push(feedback_item(
            "silent_orders",
            Severity::Warn,
            &format!(
                "{} order slot(s) render silent in the measured window: {:?}.",
                silent_orders.len(),
                &silent_orders[..silent_orders.len().min(8)]
            ),
            Some("Check sample data, mutes/solos and note instruments for those sections."),
            None,
        ));
    }
    if !unused_patterns.is_empty() {
        feedback.push(feedback_item(
            "unused_patterns",
            Severity::Info,
            &format!(
                "Pattern(s) {:?} are not referenced by the order list.",
                unused_patterns
            ),
            Some("Add them to the arrangement or remove them to keep the song tidy."),
            None,
        ));
    }
    if !sparse_channels.is_empty() && orders >= 4 {
        let list: Vec<String> = sparse_channels
            .iter()
            .take(6)
            .map(|(ch, slots)| format!("{:02X} ({slots}/{orders})", ch + 1))
            .collect();
        feedback.push(feedback_item(
            "sparse_channels",
            Severity::Info,
            &format!(
                "Sparse channels used in 25% or fewer order slots: {}.",
                list.join(", ")
            ),
            Some("Consider alternating features or adding them to more sections for cohesion."),
            None,
        ));
    }
    if total_nominal_s > opts.seconds + 0.01 {
        feedback.push(feedback_item(
            "window_truncated",
            Severity::Info,
            &format!(
                "Only the first {:.1} s of the {:.1} s arrangement was rendered; later orders show structure only.",
                opts.seconds, total_nominal_s
            ),
            Some("Pass a larger 'seconds' (up to 120) to measure the full song."),
            None,
        ));
    }
    if max_energy_db > -70.0 && min_active_energy < f64::INFINITY {
        let range = max_energy_db - min_active_energy;
        if range > 18.0 {
            feedback.push(feedback_item(
                "wide_dynamic_arc",
                Severity::Info,
                &format!("Order energy spans {:.1} dB across the arrangement.", range),
                Some("A wide arc can be intentional; check quiet sections still carry the idea."),
                None,
            ));
        }
    }
    if feedback.is_empty() {
        feedback.push(feedback_item(
            "arrangement_ok",
            Severity::Info,
            "Arrangement has no empty/silent orders or obvious structural gaps.",
            None,
            None,
        ));
    }
    let _ = MAX_ORDERS;
    Ok(Json::obj(vec![
        ("orders", Json::int(orders as i64)),
        ("patterns", Json::int(module.patterns.len() as i64)),
        ("used_patterns", Json::int(used_count as i64)),
        ("unique_notes", Json::int(unique_notes as i64)),
        ("bpm", Json::int(module.bpm as i64)),
        ("speed", Json::int(module.speed as i64)),
        ("nominal_duration_s", Json::Number(round2(total_nominal_s))),
        (
            "rendered_seconds",
            Json::Number(round2(heard.frames as f64 / rate as f64)),
        ),
        ("truncated", Json::Bool(heard.truncated)),
        ("order_detail", Json::Array(orders_json)),
        ("channels", Json::Array(channel_json)),
        (
            "unused_patterns",
            Json::Array(
                unused_patterns
                    .iter()
                    .map(|&p| Json::int(p as i64))
                    .collect(),
            ),
        ),
        ("feedback", build_feedback_json(feedback)),
    ]))
}
