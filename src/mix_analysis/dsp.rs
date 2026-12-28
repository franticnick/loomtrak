//! Deterministic offline rendering and DSP measurements (loudness, true peak,
//! spectrum, basic level metrics).

use crate::engine::{Engine, MixSnapshot};
use crate::json::Json;
use crate::model::{Module, MAX_CHANNELS};
use crate::ui::visualizer::fft_in_place;

pub(crate) const FFT_N: usize = 4096;
pub(crate) const HOP: usize = 2048;
pub(crate) const SILENCE_DB: f64 = -120.0;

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
pub(crate) const THIRD_CENTERS: [f64; 30] = [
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

pub(crate) fn to_db(lin: f64) -> f64 {
    if lin > 1e-9 {
        20.0 * lin.log10()
    } else {
        SILENCE_DB
    }
}

pub(crate) fn pwr_db(lin: f64) -> f64 {
    if lin > 1e-18 {
        10.0 * lin.log10()
    } else {
        SILENCE_DB
    }
}

pub(crate) fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub(crate) fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub(crate) fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

pub(crate) struct RenderOpts {
    pub(crate) rate: u32,
    pub(crate) max_seconds: f64,
    pub(crate) start_order: usize,
    pub(crate) limiter_enabled: bool,
    pub(crate) limiter_ceiling_db: f64,
    pub(crate) master_fx_enabled: bool,
}

pub(crate) struct Rendered {
    pub(crate) pcm: Vec<f32>,
    pub(crate) frames: usize,
    pub(crate) limiter_hits: u64,
    pub(crate) hard_clip_frames: u64,
    pub(crate) limiter_enabled: bool,
    pub(crate) limiter_ceiling_db: f64,
    pub(crate) truncated: bool,
}

pub(crate) fn render_with(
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
pub(crate) struct Loudness {
    pub(crate) integrated: f64,
    pub(crate) momentary_max: f64,
    pub(crate) short_max: f64,
}

pub(crate) fn k_weight_channel(samples: &[f32], rate: u32) -> Vec<f64> {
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
pub(crate) fn loudness(pcm: &[f32], rate: u32) -> Loudness {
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

pub(crate) fn true_peak(pcm: &[f32], rate: u32) -> f64 {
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

pub(crate) struct Spectrum {
    /// Averaged power per FFT bin (bin 0..FFT_N/2).
    pub(crate) power: Vec<f64>,
    pub(crate) bin_hz: f64,
    pub(crate) windows: usize,
    pub(crate) band_energy: [f64; 10],
    pub(crate) third_energy: [f64; 30],
    pub(crate) total_energy: f64,
    pub(crate) centroid_hz: f64,
    pub(crate) rolloff85_hz: f64,
    pub(crate) flatness: f64,
    pub(crate) peaks: Vec<(f64, f64)>,
}

pub(crate) fn avg_power(pcm: &[f32], rate: u32) -> (Vec<f64>, usize, f64) {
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

pub(crate) fn spectrum(pcm: &[f32], rate: u32) -> Spectrum {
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
    pub(crate) fn band_db(&self, i: usize) -> f64 {
        pwr_db(self.band_energy[i])
    }

    pub(crate) fn band_pct(&self, i: usize) -> f64 {
        if self.total_energy > 1e-18 {
            self.band_energy[i] / self.total_energy * 100.0
        } else {
            0.0
        }
    }

    pub(crate) fn dominant_band(&self) -> &'static str {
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

    pub(crate) fn bands_db_json(&self) -> Json {
        Json::obj(
            BANDS
                .iter()
                .enumerate()
                .map(|(i, &(name, _, _))| (name, Json::Number(round1(self.band_db(i)))))
                .collect(),
        )
    }

    pub(crate) fn bands_pct_json(&self) -> Json {
        Json::obj(
            BANDS
                .iter()
                .enumerate()
                .map(|(i, &(name, _, _))| (name, Json::Number(round1(self.band_pct(i)))))
                .collect(),
        )
    }
}

pub(crate) fn basic_metrics(pcm: &[f32], rate: u32) -> Json {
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
