//! Deterministic offline mix/arrangement analysis for AI Assist and MCP.
//!
//! Everything here renders the song offline through the real engine with a
//! [`MixSnapshot`] and returns JSON-ready facts: loudness (BS.1770-style
//! K-weighted LUFS), true peak, stereo image, spectral balance, masking
//! between channel stems, clipping/limiter activity, arrangement energy and a
//! deterministic feedback rule set. No randomness, wall-clock time or live
//! device state is involved.

use crate::engine::{Engine, MixSnapshot};
use crate::json::Json;
use crate::model::{Module, MAX_CHANNELS, MAX_ORDERS};
use crate::ui::visualizer::fft_in_place;

const FFT_N: usize = 4096;
const HOP: usize = 2048;
const SILENCE_DB: f64 = -120.0;

/// The 10 mix bands reported by `analyze_mix`/`analyze_spectrum`.
pub const BANDS: [(&str, f64, f64); 10] = [
    ("sub", 20.0, 60.0),
    ("bass", 60.0, 120.0),
    ("low_bass", 120.0, 250.0),
    ("low_mid", 250.0, 500.0),
    ("mid", 500.0, 1_000.0),
    ("high_mid", 1_000.0, 2_000.0),
    ("presence", 2_000.0, 4_000.0),
    ("brilliance", 4_000.0, 8_000.0),
    ("air", 8_000.0, 12_000.0),
    ("ultra", 12_000.0, 20_000.0),
];

/// Standard 1/3-octave centers (Hz).
const THIRD_CENTERS: [f64; 30] = [
    25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0,
    630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0, 8000.0,
    10000.0, 12500.0, 16000.0, 20000.0,
];

/// Analysis render options shared by all tools. `limiter_enabled` reflects
/// whether the measured master was rendered with the lookahead limiter.
#[derive(Clone, Copy, Debug)]
pub struct AnalysisOpts {
    pub rate: u32,
    pub seconds: f64,
    pub start_order: usize,
    pub limiter_enabled: bool,
    pub limiter_ceiling_db: f64,
}

impl Default for AnalysisOpts {
    fn default() -> Self {
        Self {
            rate: 44_100,
            seconds: 15.0,
            start_order: 0,
            limiter_enabled: true,
            limiter_ceiling_db: -0.175_5,
        }
    }
}

impl AnalysisOpts {
    pub fn sanitized(mut self, max_seconds: f64) -> Self {
        self.rate = self.rate.clamp(8_000, 96_000);
        self.seconds = self.seconds.clamp(0.25, max_seconds);
        self.limiter_ceiling_db = self.limiter_ceiling_db.clamp(-24.0, 0.0);
        self
    }
}

fn to_db(lin: f64) -> f64 {
    if lin > 1e-9 {
        20.0 * lin.log10()
    } else {
        SILENCE_DB
    }
}

fn pwr_db(lin: f64) -> f64 {
    if lin > 1e-18 {
        10.0 * lin.log10()
    } else {
        SILENCE_DB
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

struct RenderOpts {
    rate: u32,
    max_seconds: f64,
    start_order: usize,
    limiter_enabled: bool,
    limiter_ceiling_db: f64,
    master_fx_enabled: bool,
}

struct Rendered {
    pcm: Vec<f32>,
    frames: usize,
    limiter_hits: u64,
    hard_clip_frames: u64,
    limiter_enabled: bool,
    limiter_ceiling_db: f64,
    truncated: bool,
}

fn render_with(
    module: &Module,
    mix: &MixSnapshot,
    opts: &RenderOpts,
    solo_channel: Option<usize>,
) -> Rendered {
    let rate = opts.rate.max(8_000);
    let mut mod_clone;
    let module_ref = if opts.master_fx_enabled {
        module
    } else {
        mod_clone = module.clone();
        mod_clone.master_fx.enabled = false;
        &mod_clone
    };
    let mut eng = Engine::new(module_ref.clone(), rate);
    eng.apply_mix_snapshot(mix);
    if let Some(ch) = solo_channel {
        eng.mute = [false; MAX_CHANNELS];
        eng.solo = [false; MAX_CHANNELS];
        eng.solo[ch] = true;
    }
    eng.set_limiter_enabled(opts.limiter_enabled);
    let ceiling = 10.0f32.powf((opts.limiter_ceiling_db / 20.0) as f32);
    eng.set_limiter_ceiling(ceiling);
    eng.stop_at_end = true;
    let start_order = opts
        .start_order
        .min(module_ref.orders.len().saturating_sub(1));
    eng.play_song(start_order, 0);

    let max_frames = (opts.max_seconds.max(0.1) * rate as f64) as usize;
    let mut pcm: Vec<f32> = Vec::new();
    let mut buf = [0.0f32; 2 * 1024];
    let mut truncated = false;
    while eng.playing {
        if pcm.len() / 2 >= max_frames {
            truncated = true;
            break;
        }
        eng.render(&mut buf);
        let remaining = max_frames - pcm.len() / 2;
        let take = remaining.min(1024) * 2;
        pcm.extend_from_slice(&buf[..take]);
    }
    if pcm.is_empty() {
        pcm.extend_from_slice(&[0.0, 0.0]);
    }
    let frames = pcm.len() / 2;
    Rendered {
        pcm,
        frames,
        limiter_hits: eng.limiter_hits,
        hard_clip_frames: eng.hard_clip_frames,
        limiter_enabled: eng.limiter_enabled(),
        limiter_ceiling_db: eng.limiter_ceiling_db() as f64,
        truncated,
    }
}

// ---------------------------------------------------------------------------
// Loudness (BS.1770-style K-weighting) and peak helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
struct Loudness {
    integrated: f64,
    momentary_max: f64,
    short_max: f64,
}

fn k_weight_channel(samples: &[f32], rate: u32) -> Vec<f64> {
    let fs = rate as f64;
    // Stage 1: high-shelf pre-filter.
    let f0 = 1_681.974_450_955_533_f64;
    let g = 3.999_843_853_973_347_f64;
    let q = 0.707_175_236_955_419_6_f64;
    let k = (std::f64::consts::PI * f0 / fs).tan();
    let vh = 10.0_f64.powf(g / 20.0);
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    let sb0 = (vh + vb * k / q + k * k) / a0;
    let sb1 = 2.0 * (k * k - vh) / a0;
    let sb2 = (vh - vb * k / q + k * k) / a0;
    let sa1 = 2.0 * (k * k - 1.0) / a0;
    let sa2 = (1.0 - k / q + k * k) / a0;

    // Stage 2: RLB high-pass.
    let f0 = 38.135_470_876_024_44_f64;
    let q = 0.500_327_037_323_877_3_f64;
    let k = (std::f64::consts::PI * f0 / fs).tan();
    let a0 = 1.0 + k / q + k * k;
    let hb0 = 1.0 / a0;
    let hb1 = -2.0 / a0;
    let hb2 = 1.0 / a0;
    let ha1 = 2.0 * (k * k - 1.0) / a0;
    let ha2 = (1.0 - k / q + k * k) / a0;

    let mut out = Vec::with_capacity(samples.len());
    let (mut sz1, mut sz2) = (0.0f64, 0.0f64);
    let (mut hz1, mut hz2) = (0.0f64, 0.0f64);
    for &s in samples {
        let x = s as f64;
        let y = sb0 * x + sz1;
        sz1 = sb1 * x - sa1 * y + sz2;
        sz2 = sb2 * x - sa2 * y;
        let z = hb0 * y + hz1;
        hz1 = hb1 * y - ha1 * z + hz2;
        hz2 = hb2 * y - ha2 * z;
        out.push(z);
    }
    out
}

/// K-weighted integrated, maximum momentary (400 ms) and maximum short-term
/// (3 s) loudness in LUFS. Gating follows BS.1770: absolute -70 LUFS then
/// relative -10 LU.
fn loudness(pcm: &[f32], rate: u32) -> Loudness {
    let frames = pcm.len() / 2;
    let fs = rate.max(8_000) as f64;
    if frames == 0 {
        return Loudness {
            integrated: -70.0,
            momentary_max: -70.0,
            short_max: -70.0,
        };
    }
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for pair in pcm.chunks_exact(2) {
        left.push(pair[0]);
        right.push(pair[1]);
    }
    let kl = k_weight_channel(&left, rate);
    let kr = k_weight_channel(&right, rate);
    // Prefix sum of combined channel energy.
    let mut prefix = Vec::with_capacity(frames + 1);
    prefix.push(0.0f64);
    let mut acc = 0.0f64;
    for i in 0..frames {
        acc += kl[i] * kl[i] + kr[i] * kr[i];
        prefix.push(acc);
    }
    let energy = |start: usize, len: usize| -> f64 {
        if len == 0 {
            0.0
        } else {
            (prefix[start + len] - prefix[start]) / len as f64
        }
    };
    let loud = |power: f64| -> f64 {
        if power > 1e-12 {
            -0.691 + 10.0 * power.log10()
        } else {
            -70.0
        }
    };

    // Momentary 400 ms blocks with 100 ms hop.
    let block_std = ((0.4 * fs).round() as usize).max(1);
    let hop = ((0.1 * fs).round() as usize).max(1);
    let mut blocks: Vec<f64> = Vec::new();
    if frames < block_std {
        blocks.push(energy(0, frames));
    } else {
        let mut start = 0usize;
        while start + block_std <= frames {
            blocks.push(energy(start, block_std));
            start += hop;
        }
        // Include the final tail block when the buffer does not end on the
        // reference grid.
        let tail_start = frames - block_std;
        if blocks.is_empty() || tail_start % hop != 0 {
            blocks.push(energy(tail_start, block_std));
        }
    }
    let momentary_max = blocks.iter().map(|&p| loud(p)).fold(-70.0f64, f64::max);

    let abs_ok: Vec<f64> = blocks
        .iter()
        .copied()
        .filter(|&p| loud(p) > -70.0)
        .collect();
    let integrated = if abs_ok.is_empty() {
        -70.0
    } else {
        let mean_abs = abs_ok.iter().sum::<f64>() / abs_ok.len() as f64;
        let rel_threshold_db = loud(mean_abs) - 10.0;
        let rel_ok: Vec<f64> = abs_ok
            .into_iter()
            .filter(|&p| loud(p) > rel_threshold_db)
            .collect();
        if rel_ok.is_empty() {
            -70.0
        } else {
            loud(rel_ok.iter().sum::<f64>() / rel_ok.len() as f64)
        }
    };

    // Short-term 3 s windows.
    let short_std = ((3.0 * fs).round() as usize).max(1);
    let short_len = short_std.min(frames);
    let short_hop = hop.max(1);
    let mut short_max = -70.0f64;
    if frames <= short_len {
        short_max = loud(energy(0, frames));
    } else {
        let mut start = 0usize;
        while start + short_len <= frames {
            short_max = short_max.max(loud(energy(start, short_len)));
            start += short_hop;
        }
        short_max = short_max.max(loud(energy(frames - short_len, short_len)));
    }

    Loudness {
        integrated,
        momentary_max,
        short_max,
    }
}

fn true_peak(pcm: &[f32], rate: u32) -> f64 {
    let frames = pcm.len() / 2;
    if frames == 0 {
        return 0.0;
    }
    // Catmull-Rom 4x interpolation is a good, deterministic approximation of
    // inter-sample peaks without needing a full oversampling filter bank.
    let mut peak = 0.0f64;
    let _ = rate;
    for ch in 0..2 {
        let at = |i: isize| -> f64 {
            let idx = i.clamp(0, frames as isize - 1) as usize;
            pcm[idx * 2 + ch] as f64
        };
        for i in 0..frames {
            let p0 = at(i as isize - 1);
            let p1 = at(i as isize);
            let p2 = at(i as isize + 1);
            let p3 = at(i as isize + 2);
            peak = peak.max(p1.abs());
            for &t in &[0.25f64, 0.5, 0.75] {
                let t2 = t * t;
                let t3 = t2 * t;
                let v = 0.5
                    * ((2.0 * p1)
                        + (-p0 + p2) * t
                        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);
                peak = peak.max(v.abs());
            }
        }
    }
    peak
}

// ---------------------------------------------------------------------------
// Spectrum
// ---------------------------------------------------------------------------

struct Spectrum {
    /// Averaged power per FFT bin (bin 0..FFT_N/2).
    power: Vec<f64>,
    bin_hz: f64,
    windows: usize,
    band_energy: [f64; 10],
    third_energy: [f64; 30],
    total_energy: f64,
    centroid_hz: f64,
    rolloff85_hz: f64,
    flatness: f64,
    peaks: Vec<(f64, f64)>,
}

fn avg_power(pcm: &[f32], rate: u32) -> (Vec<f64>, usize, f64) {
    let frames = pcm.len() / 2;
    let bins = FFT_N / 2;
    if frames < 32 {
        return (vec![0.0; bins], 0, rate as f64 / FFT_N as f64);
    }
    let mut twiddle = Vec::with_capacity(FFT_N / 2);
    for k in 0..FFT_N / 2 {
        let ang = -2.0 * std::f32::consts::PI * k as f32 / FFT_N as f32;
        twiddle.push((ang.cos(), ang.sin()));
    }
    let hann: Vec<f32> = (0..FFT_N)
        .map(|i| 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / FFT_N as f32).cos()))
        .collect();
    let norm = 2.0 / (FFT_N as f64 * 0.5);
    let norm_p = norm * norm;
    let mut sum = vec![0.0f64; bins];
    let mut re = vec![0.0f32; FFT_N];
    let mut im = vec![0.0f32; FFT_N];
    let mut offset = 0usize;
    let mut windows = 0usize;
    while offset < frames {
        for ch in 0..2 {
            let avail = (frames - offset).min(FFT_N);
            for i in 0..FFT_N {
                re[i] = if i < avail {
                    pcm[(offset + i) * 2 + ch] * hann[i]
                } else {
                    0.0
                };
                im[i] = 0.0;
            }
            fft_in_place(&mut re, &mut im, &twiddle);
            for k in 1..bins {
                let p =
                    ((re[k] as f64) * (re[k] as f64) + (im[k] as f64) * (im[k] as f64)) * norm_p;
                sum[k] += p * 0.5;
            }
        }
        windows += 1;
        if offset + FFT_N >= frames {
            break;
        }
        offset += HOP;
    }
    let w = windows.max(1) as f64;
    for v in &mut sum {
        *v /= w;
    }
    (sum, windows, rate as f64 / FFT_N as f64)
}

fn spectrum(pcm: &[f32], rate: u32) -> Spectrum {
    let (power, windows, bin_hz) = avg_power(pcm, rate);
    let nyq = rate as f64 * 0.5;
    let hi = 20_000.0f64.min(nyq * 0.98);
    let mut band_energy = [0.0f64; 10];
    let mut third_energy = [0.0f64; 30];
    let mut total = 0.0f64;
    let mut weighted = 0.0f64;
    let mut third_bounds = [(0.0f64, 0.0f64); 30];
    for (i, &c) in THIRD_CENTERS.iter().enumerate() {
        let lo = c * 2.0f64.powf(-1.0 / 6.0);
        let hi_b = c * 2.0f64.powf(1.0 / 6.0);
        third_bounds[i] = (lo, hi_b);
    }
    for k in 1..power.len() {
        let freq = k as f64 * bin_hz;
        let p = power[k];
        if !(20.0..=hi).contains(&freq) {
            continue;
        }
        total += p;
        weighted += freq * p;
        for (b, &(_, lo, high)) in BANDS.iter().enumerate() {
            if freq >= lo && freq < high {
                band_energy[b] += p;
                break;
            }
        }
        for (i, &(lo, high)) in third_bounds.iter().enumerate() {
            if freq >= lo && freq < high {
                third_energy[i] += p;
                break;
            }
        }
    }
    let centroid_hz = if total > 1e-18 { weighted / total } else { 0.0 };

    // 85% rolloff.
    let mut rolloff85_hz = 0.0;
    if total > 1e-18 {
        let mut acc = 0.0f64;
        for k in 1..power.len() {
            let freq = k as f64 * bin_hz;
            if !(20.0..=hi).contains(&freq) {
                continue;
            }
            acc += power[k];
            if acc >= total * 0.85 {
                rolloff85_hz = freq;
                break;
            }
        }
    }

    // Spectral flatness over 20 Hz..20 kHz bins.
    let mut sum_p = 0.0f64;
    let mut sum_ln = 0.0f64;
    let mut n_bins = 0usize;
    let lo_bin = ((20.0 / bin_hz).ceil() as usize).max(1);
    let hi_bin = ((hi / bin_hz).floor() as usize).min(power.len().saturating_sub(1));
    for k in lo_bin..=hi_bin {
        let p = power[k];
        sum_p += p;
        sum_ln += (p + 1e-24).ln();
        n_bins += 1;
    }
    let flatness = if n_bins > 0 && sum_p > 1e-18 {
        let arith = sum_p / n_bins as f64;
        let geom = (sum_ln / n_bins as f64).exp();
        (geom / arith).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // Strongest spectral peaks, at least 1/6 octave apart.
    let mut cand: Vec<(usize, f64)> = (lo_bin..=hi_bin)
        .map(|k| (k, power[k]))
        .filter(|&(_, p)| p > 1e-16)
        .collect();
    cand.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.cmp(&b.0))
    });
    let mut peaks: Vec<(f64, f64)> = Vec::new();
    for (k, p) in cand {
        let freq = k as f64 * bin_hz;
        if peaks
            .iter()
            .any(|&(f, _)| (f / freq).max(freq / f) < 2.0f64.powf(1.0 / 6.0))
        {
            continue;
        }
        peaks.push((freq, p));
        if peaks.len() >= 5 {
            break;
        }
    }

    Spectrum {
        power,
        bin_hz,
        windows,
        band_energy,
        third_energy,
        total_energy: total,
        centroid_hz,
        rolloff85_hz,
        flatness,
        peaks,
    }
}

impl Spectrum {
    fn band_db(&self, i: usize) -> f64 {
        pwr_db(self.band_energy[i])
    }

    fn band_pct(&self, i: usize) -> f64 {
        if self.total_energy > 1e-18 {
            self.band_energy[i] / self.total_energy * 100.0
        } else {
            0.0
        }
    }

    fn dominant_band(&self) -> &'static str {
        if self.total_energy <= 1e-18 {
            return "silent";
        }
        let mut best = 0usize;
        let mut best_e = -1.0f64;
        for i in 0..BANDS.len() {
            if self.band_energy[i] > best_e {
                best_e = self.band_energy[i];
                best = i;
            }
        }
        BANDS[best].0
    }

    fn bands_db_json(&self) -> Json {
        Json::obj(
            BANDS
                .iter()
                .enumerate()
                .map(|(i, &(name, _, _))| (name, Json::Number(round1(self.band_db(i)))))
                .collect(),
        )
    }

    fn bands_pct_json(&self) -> Json {
        Json::obj(
            BANDS
                .iter()
                .enumerate()
                .map(|(i, &(name, _, _))| (name, Json::Number(round1(self.band_pct(i)))))
                .collect(),
        )
    }
}

fn basic_metrics(pcm: &[f32], rate: u32) -> Json {
    let frames = pcm.len() / 2;
    let n_frames = frames.max(1) as f64;
    let mut peak = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut sum_sq_l = 0.0f64;
    let mut sum_sq_r = 0.0f64;
    let mut sum_lr = 0.0f64;
    let mut sum_mid_sq = 0.0f64;
    let mut sum_side_sq = 0.0f64;
    let mut sum = 0.0f64;
    let mut clip_samples = 0usize;
    for pair in pcm.chunks_exact(2) {
        let l = pair[0] as f64;
        let r = pair[1] as f64;
        peak = peak.max(l.abs()).max(r.abs());
        if l.abs() >= 0.999 {
            clip_samples += 1;
        }
        if r.abs() >= 0.999 {
            clip_samples += 1;
        }
        sum_sq_l += l * l;
        sum_sq_r += r * r;
        sum_lr += l * r;
        sum_sq += l * l + r * r;
        sum += l + r;
        let mid = (l + r) * 0.5;
        let side = (l - r) * 0.5;
        sum_mid_sq += mid * mid;
        sum_side_sq += side * side;
    }
    let rms = (sum_sq / (pcm.len().max(1) as f64)).sqrt();
    let rms_l = (sum_sq_l / n_frames).sqrt();
    let rms_r = (sum_sq_r / n_frames).sqrt();
    let mid_rms = (sum_mid_sq / n_frames).sqrt();
    let side_rms = (sum_side_sq / n_frames).sqrt();
    let dc = sum / pcm.len().max(1) as f64;
    let peak_db = to_db(peak);
    let rms_db = to_db(rms);
    let crest_db = (peak_db - rms_db).max(0.0);
    let lr_balance_db = if rms_l > 1e-9 || rms_r > 1e-9 {
        (to_db(rms_r) - to_db(rms_l)).clamp(-60.0, 60.0)
    } else {
        0.0
    };
    let stereo_corr = if sum_sq_l > 1e-12 && sum_sq_r > 1e-12 {
        (sum_lr / (sum_sq_l * sum_sq_r).sqrt()).clamp(-1.0, 1.0)
    } else {
        1.0
    };
    let stereo_width = if mid_rms + side_rms > 1e-9 {
        (side_rms / (mid_rms + side_rms)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let loud = loudness(pcm, rate);
    let tp = true_peak(pcm, rate);
    Json::obj(vec![
        ("rate", Json::int(rate as i64)),
        ("frames", Json::int(frames as i64)),
        (
            "duration_s",
            Json::Number(round2(frames as f64 / rate as f64)),
        ),
        ("peak_db", Json::Number(round2(peak_db))),
        ("true_peak_db", Json::Number(round2(to_db(tp)))),
        ("rms_db", Json::Number(round2(rms_db))),
        ("crest_factor_db", Json::Number(round2(crest_db))),
        ("lufs_integrated", Json::Number(round1(loud.integrated))),
        (
            "lufs_momentary_max",
            Json::Number(round1(loud.momentary_max)),
        ),
        ("lufs_short_term_max", Json::Number(round1(loud.short_max))),
        (
            "dc_offset",
            Json::Number((dc * 10_000.0).round() / 10_000.0),
        ),
        ("clip_samples", Json::int(clip_samples as i64)),
        ("lr_balance_db", Json::Number(round2(lr_balance_db))),
        ("stereo_correlation", Json::Number(round2(stereo_corr))),
        ("stereo_width", Json::Number(round2(stereo_width))),
    ])
}

// ---------------------------------------------------------------------------
// Clipping events
// ---------------------------------------------------------------------------

fn clip_events(pcm: &[f32], rate: u32, threshold: f32) -> (usize, Vec<Json>, usize) {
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

fn audible_channels(mix: &MixSnapshot, channels: usize) -> Vec<usize> {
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

fn channel_note_counts(module: &Module, ch: usize) -> usize {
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

fn active_channels_with_notes(module: &Module, mix: &MixSnapshot) -> Vec<usize> {
    let ch_count = module.channels.min(MAX_CHANNELS);
    audible_channels(mix, ch_count)
        .into_iter()
        .filter(|&ch| channel_note_counts(module, ch) > 0)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Severity {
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

fn feedback_item(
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
fn mix_feedback(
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
struct ClipInfo {
    frames: usize,
    output_clip_samples: usize,
    limiter_hits: u64,
    limiter_enabled: bool,
    limiter_ceiling_db: f64,
    raw_over_frames: u64,
    raw_clip_samples: usize,
}

fn clipping_json(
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

fn build_feedback_json(items: Vec<Json>) -> Json {
    Json::Array(items)
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Cell, Instrument, LoopType, Pattern, Sample};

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
}
