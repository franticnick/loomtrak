//! Pure sample-editing analysis: silence trimming and transient detection.
//!
//! These helpers work on mono or stereo [`Pcm`] buffers without touching the
//! UI so the algorithms can be tested directly.

use crate::model::{Pcm, BASE_SAMPLE_RATE};

/// One detected attack inside a sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transient {
    /// Frame offset of the detected attack (always inside the buffer and
    /// after the start).
    pub frame: usize,
    /// Positive energy jump at the attack, used to rank candidates.
    pub strength: f32,
}

/// Approximate playback rate of a tracker sample when played at C-4 with its
/// stored relative note and finetune.
pub fn sample_native_rate(rel_note: i8, finetune: i8) -> f32 {
    BASE_SAMPLE_RATE as f32 * 2.0f32.powf(rel_note as f32 / 12.0 + finetune as f32 / (12.0 * 128.0))
}

/// First and exclusive last frame that contain audio above
/// `threshold_ratio * peak`. Returns `None` for empty/silent samples or when
/// there is no leading/trailing silence to remove.
pub fn trim_bounds(pcm: &Pcm, threshold_ratio: f32) -> Option<(usize, usize)> {
    let frames = pcm.frames();
    if frames == 0 {
        return None;
    }
    let peak = pcm.peak();
    if peak <= 1e-7 {
        return None;
    }
    let threshold = (peak * threshold_ratio.max(0.0)).max(1e-6);
    let channels = pcm.channels();
    let raw = pcm.raw();
    let loud = |frame: usize| {
        let base = frame * channels;
        raw[base..base + channels]
            .iter()
            .any(|sample| sample.abs() > threshold)
    };
    let first = (0..frames).find(|&i| loud(i))?;
    let last = (0..frames).rev().find(|&i| loud(i))?;
    let end = last + 1;
    if first == 0 && end == frames {
        None
    } else {
        Some((first, end))
    }
}

/// Slice count limit for one slicing pass (also the GRID column limit).
pub const MAX_SLICE_COUNT: usize = 16;
/// Shortest slice kept by grid/equal planning and manual marker editing.
pub const MIN_SLICE_FRAMES: usize = 64;

/// Flux threshold multipliers for sensitivity 1.0 (fewer, stronger attacks)
/// to 9.0 (more, weaker attacks); 5.0 is the historical default. Fractional
/// sensitivity values interpolate smoothly between these anchors.
const TRANSIENT_SENSITIVITY: [f32; 9] = [2.4, 1.9, 1.5, 1.2, 1.0, 0.83, 0.69, 0.57, 0.47];

/// Range and fine step for the continuous transient sensitivity knob.
pub const TRANSIENT_SENSITIVITY_MIN: f32 = 1.0;
pub const TRANSIENT_SENSITIVITY_MAX: f32 = 9.0;
pub const TRANSIENT_SENSITIVITY_STEP: f32 = 0.1;

/// Quantize a sensitivity value to the UI's 0.1 readout grid.
pub fn quantize_transient_sensitivity(value: f32) -> f32 {
    if !value.is_finite() {
        return 5.0;
    }
    ((value.clamp(TRANSIENT_SENSITIVITY_MIN, TRANSIENT_SENSITIVITY_MAX) * 10.0).round()) / 10.0
}

/// Threshold multiplier for a continuous sensitivity in `1.0..=9.0`.
pub fn transient_sensitivity_multiplier(sensitivity: f32) -> f32 {
    let s = if sensitivity.is_finite() {
        sensitivity.clamp(TRANSIENT_SENSITIVITY_MIN, TRANSIENT_SENSITIVITY_MAX)
    } else {
        5.0
    };
    let pos = s - 1.0;
    let idx = pos.floor() as usize;
    if idx >= TRANSIENT_SENSITIVITY.len() - 1 {
        return TRANSIENT_SENSITIVITY[TRANSIENT_SENSITIVITY.len() - 1];
    }
    let frac = pos - idx as f32;
    TRANSIENT_SENSITIVITY[idx] * (1.0 - frac) + TRANSIENT_SENSITIVITY[idx + 1] * frac
}

/// Detect attacks (transients) in `pcm`.
///
/// `native_rate` is the sample's approximate C-4 playback rate in Hz (from
/// [`sample_native_rate`]); it sets the analysis window, shared silence floor
/// and minimum ~35 ms spacing so double triggers inside one hit stay merged.
/// A one-frame analysis window is about 1 ms at the sample's native rate.
pub fn detect_transients(pcm: &Pcm, native_rate: f32) -> Vec<Transient> {
    detect_transients_with_sensitivity(pcm, native_rate, 5.0)
}

/// Detect attacks with an adjustable continuous sensitivity (`1.0..=9.0`;
/// `5.0` matches [`detect_transients`]). Fractional values interpolate
/// smoothly between the integer sensitivity anchors.
pub fn detect_transients_with_sensitivity(
    pcm: &Pcm,
    native_rate: f32,
    sensitivity: f32,
) -> Vec<Transient> {
    detect_transients_scaled(
        pcm,
        native_rate,
        transient_sensitivity_multiplier(sensitivity),
    )
}

fn detect_transients_scaled(pcm: &Pcm, native_rate: f32, threshold_scale: f32) -> Vec<Transient> {
    let frames = pcm.frames();
    if frames < 32 {
        return Vec::new();
    }
    let rate = if native_rate.is_finite() && native_rate > 100.0 {
        native_rate
    } else {
        BASE_SAMPLE_RATE as f32
    };
    // A 20 ms energy window (at least a few cycles of a typical tone) smooths
    // out waveform-period ripple so a steady note is not mistaken for hits.
    let win = ((rate * 0.020).round() as usize)
        .clamp(32, 2048)
        .min(frames / 2);
    if win == 0 {
        return Vec::new();
    }
    let hop = ((rate * 0.002).round() as usize).clamp(4, 256);
    if frames <= win + hop {
        return Vec::new();
    }
    let channels = pcm.channels();
    let raw = pcm.raw();

    // Prefix sum of per-frame mean-square energy across channels.
    let mut prefix = Vec::with_capacity(frames + 1);
    prefix.push(0.0f64);
    let mut total = 0.0f64;
    for frame in 0..frames {
        let mut energy = 0.0f64;
        let base = frame * channels;
        for c in 0..channels {
            let value = raw[base + c] as f64;
            energy += value * value;
        }
        total += energy / channels as f64;
        prefix.push(total);
    }

    let mut starts: Vec<usize> = (0..=frames - win).step_by(hop).collect();
    if starts.last().copied() != Some(frames - win) {
        starts.push(frames - win);
    }
    let env: Vec<f64> = starts
        .iter()
        .map(|&start| ((prefix[start + win] - prefix[start]) / win as f64).sqrt())
        .collect();
    let peak_env = env.iter().cloned().fold(0.0f64, f64::max);
    if peak_env <= 1e-6 {
        return Vec::new();
    }
    let flux: Vec<f64> = (0..env.len())
        .map(|i| {
            if i == 0 {
                0.0
            } else {
                (env[i] - env[i - 1]).max(0.0)
            }
        })
        .collect();
    let max_flux = flux.iter().cloned().fold(0.0f64, f64::max);
    if max_flux <= 1e-7 {
        return Vec::new();
    }
    let threshold_scale = f64::from(threshold_scale);
    let threshold = (max_flux * 0.22 * threshold_scale).max(peak_env * 0.08 * threshold_scale);
    let min_gap = ((rate * 0.035).round() as usize).max(win * 2);
    let min_first = (win / 2).max(16);
    let min_tail = win.max(16);

    let mut out: Vec<Transient> = Vec::new();
    let mut last: Option<usize> = None;
    for i in 1..env.len() {
        if flux[i] < threshold {
            continue;
        }
        // Wait for the peak of a multi-window rise so one attack yields one
        // boundary; the final window has no successor and is accepted.
        if i + 1 < flux.len() && flux[i + 1] > flux[i] {
            continue;
        }
        let start = starts[i];
        let end = (start + win).min(frames);
        let mut window_peak = 0.0f32;
        for frame in start..end {
            let base = frame * channels;
            for c in 0..channels {
                window_peak = window_peak.max(raw[base + c].abs());
            }
        }
        if window_peak <= 1e-7 {
            continue;
        }
        // Refine the attack from the energy window down to the first sample
        // that clearly leaves the floor.
        let level = window_peak * 0.25;
        let mut onset = start;
        'scan: for frame in start..end {
            let base = frame * channels;
            for c in 0..channels {
                if raw[base + c].abs() >= level {
                    onset = frame;
                    break 'scan;
                }
            }
        }
        if onset < min_first {
            continue;
        }
        if frames.saturating_sub(onset) < min_tail {
            continue;
        }
        if let Some(prev) = last {
            if onset.saturating_sub(prev) < min_gap {
                continue;
            }
        }
        out.push(Transient {
            frame: onset,
            strength: flux[i] as f32,
        });
        last = Some(onset);
    }
    out
}

/// Boundaries for transient slicing (relative to `pcm`, always starting at 0
/// and ending at `pcm.frames()`). Fewer than three entries means only one
/// slice / no usable attacks were found.
pub fn transient_slice_bounds(
    pcm: &Pcm,
    native_rate: f32,
    sensitivity: f32,
    max_slices: usize,
) -> Vec<usize> {
    let frames = pcm.frames();
    if frames < 2 {
        return vec![0, frames];
    }
    let max_slices = max_slices.clamp(2, MAX_SLICE_COUNT);
    let mut transients = detect_transients_with_sensitivity(pcm, native_rate, sensitivity);
    if transients.is_empty() {
        return vec![0, frames];
    }
    if transients.len() > max_slices - 1 {
        transients.sort_by(|a, b| {
            b.strength
                .partial_cmp(&a.strength)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        transients.truncate(max_slices - 1);
        transients.sort_by_key(|t| t.frame);
    }
    // If everything before the first detected attack is silence, start the
    // first slice at the hit instead of emitting an empty leading slice.
    // Audio before the first attack (e.g. a sustained pad) is kept.
    let threshold = (pcm.peak() * 0.002).max(1e-6);
    let leading_silent = transients.first().is_some_and(|t| {
        let channels = pcm.channels();
        let end = (t.frame * channels).min(pcm.raw().len());
        pcm.raw()[..end].iter().all(|v| v.abs() <= threshold)
    });
    let mut bounds: Vec<usize> = Vec::with_capacity(transients.len() + 2);
    if leading_silent {
        bounds.push(transients[0].frame);
        transients.remove(0);
    } else {
        bounds.push(0);
    }
    for t in transients {
        if t.frame > *bounds.last().unwrap_or(&0) && t.frame < frames {
            bounds.push(t.frame);
        }
    }
    if *bounds.last().unwrap_or(&0) != frames {
        bounds.push(frames);
    }
    bounds
}

/// Boundaries for equal-length slicing into roughly `parts` pieces.
pub fn equal_slice_bounds(frames: usize, parts: usize) -> Vec<usize> {
    let parts = parts.clamp(2, MAX_SLICE_COUNT);
    if frames < 2 {
        return vec![0, frames];
    }
    let mut bounds = Vec::with_capacity(parts + 1);
    let mut last = 0usize;
    bounds.push(0);
    for i in 1..parts {
        let pos = (i * frames) / parts;
        if pos > last && pos < frames {
            bounds.push(pos);
            last = pos;
        }
    }
    if last != frames {
        bounds.push(frames);
    }
    bounds
}

/// Boundaries for fixed-step slicing (e.g. a beat grid). A short remainder
/// under [`MIN_SLICE_FRAMES`] is absorbed into the final slice.
pub fn grid_slice_bounds(frames: usize, step_frames: usize) -> Vec<usize> {
    if frames < 2 || step_frames == 0 {
        return vec![0, frames];
    }
    let mut bounds = vec![0usize];
    let mut pos = step_frames;
    while pos < frames {
        let remaining = frames - pos;
        if remaining < MIN_SLICE_FRAMES || pos - *bounds.last().unwrap_or(&0) < MIN_SLICE_FRAMES {
            break;
        }
        bounds.push(pos);
        pos += step_frames;
    }
    if *bounds.last().unwrap_or(&0) != frames {
        bounds.push(frames);
    }
    bounds
}

/// Nudge interior slice boundaries to nearby low-amplitude frames (zero
/// crossings) to reduce clicks. Endpoints and ordering are preserved.
pub fn snap_bounds_to_zero_crossings(pcm: &Pcm, bounds: &[usize], max_shift: usize) -> Vec<usize> {
    let mut out = bounds.to_vec();
    let frames = pcm.frames();
    if out.len() < 3 || frames < 3 || max_shift == 0 {
        return out;
    }
    let channels = pcm.channels();
    let raw = pcm.raw();
    let frame_peak = |frame: usize| -> f32 {
        let base = frame * channels;
        raw[base..base + channels]
            .iter()
            .fold(0.0f32, |m, v| m.max(v.abs()))
    };
    for i in 1..out.len() - 1 {
        let original = out[i];
        if original == 0 || original >= frames {
            continue;
        }
        let lo = original.saturating_sub(max_shift).max(out[i - 1] + 1);
        let hi = (original + max_shift).min(frames - 1);
        let hi = if i + 1 < out.len() {
            hi.min(out[i + 1].saturating_sub(1))
        } else {
            hi
        };
        if lo > hi {
            continue;
        }
        let mut best = original.clamp(lo, hi);
        let mut best_peak = frame_peak(best);
        let mut best_dist = best.abs_diff(original);
        for frame in lo..=hi {
            if frame == best {
                continue;
            }
            let peak = frame_peak(frame);
            let dist = frame.abs_diff(original);
            if peak < best_peak || (peak == best_peak && dist < best_dist) {
                best = frame;
                best_peak = peak;
                best_dist = dist;
            }
        }
        out[i] = best;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo_pulses(frames: usize, starts: &[usize], width: usize, amp: f32) -> Pcm {
        let mut interleaved = vec![0.0f32; frames * 2];
        for &start in starts {
            for i in start..(start + width).min(frames) {
                let v = if i % 2 == 0 { amp } else { -amp };
                interleaved[i * 2] = v;
                interleaved[i * 2 + 1] = v * 0.5;
            }
        }
        Pcm::from_interleaved_stereo(interleaved)
    }

    #[test]
    fn trim_finds_audio_inside_silence_on_both_channels() {
        let mut data = vec![0.0f32; 40 * 2];
        for frame in 10..30 {
            data[frame * 2] = 0.0;
            data[frame * 2 + 1] = if frame == 10 || frame == 29 { 0.5 } else { 0.0 };
        }
        let pcm = Pcm::from_interleaved_stereo(data);
        assert_eq!(trim_bounds(&pcm, 0.002), Some((10, 30)));

        let mut mono = vec![0.0f32; 100];
        for v in &mut mono[20..80] {
            *v = 0.25;
        }
        let pcm = Pcm::from_vec(mono);
        assert_eq!(trim_bounds(&pcm, 0.002), Some((20, 80)));

        // Already tight / fully silent -> nothing to trim.
        let tight = Pcm::from_vec(vec![0.5; 64]);
        assert_eq!(trim_bounds(&tight, 0.002), None);
        let silent = Pcm::from_vec(vec![0.0; 64]);
        assert_eq!(trim_bounds(&silent, 0.002), None);
        let empty = Pcm::from_vec(Vec::new());
        assert_eq!(trim_bounds(&empty, 0.002), None);
    }

    #[test]
    fn transient_detector_finds_separated_attacks_in_stereo() {
        // 1 second at 8 kHz: four bursts at 0.0, 0.25, 0.5 and 0.75 seconds.
        let starts = [0usize, 2000, 4000, 6000];
        let pcm = stereo_pulses(8000, &starts, 120, 0.7);
        let found = detect_transients(&pcm, 8000.0);
        assert_eq!(found.len(), 3, "found {found:?}");
        for (hit, &want) in found.iter().zip(&starts[1..]) {
            assert!(
                hit.frame.abs_diff(want) <= 2,
                "transient {} not at {want}",
                hit.frame
            );
            assert!(hit.strength > 0.0);
        }
    }

    #[test]
    fn transient_detector_handles_leading_silence_and_mono() {
        let mut mono = vec![0.0f32; 6000];
        // First hit at 600 frames (~75 ms at 8 kHz), second at 3000.
        for start in [600usize, 3000] {
            for (k, v) in mono[start..start + 100].iter_mut().enumerate() {
                *v = if k % 2 == 0 { 0.6 } else { -0.6 };
            }
        }
        let pcm = Pcm::from_vec(mono);
        let found = detect_transients(&pcm, 8000.0);
        assert_eq!(found.len(), 2, "found {found:?}");
        assert!(found[0].frame.abs_diff(600) <= 2);
        assert!(found[1].frame.abs_diff(3000) <= 2);
    }

    #[test]
    fn transient_detector_ignores_silence_and_steady_tone() {
        let silent = Pcm::from_vec(vec![0.0; 4000]);
        assert!(detect_transients(&silent, 8000.0).is_empty());
        let steady = Pcm::from_vec(
            (0..4000)
                .map(|i| (i as f32 * 0.2).sin() * 0.5)
                .collect::<Vec<_>>(),
        );
        assert!(detect_transients(&steady, 8000.0).is_empty());
        assert!(detect_transients(&Pcm::from_vec(vec![0.5; 20]), 8000.0).is_empty());
    }

    #[test]
    fn native_rate_matches_relnote_folding() {
        assert!((sample_native_rate(0, 0) - BASE_SAMPLE_RATE as f32).abs() < 1e-3);
        let (rel, fine) = crate::model::rate_to_relnote(44_100);
        let rate = sample_native_rate(rel, fine);
        assert!((rate - 44_100.0).abs() / 44_100.0 < 0.01, "rate {rate}");
    }

    #[test]
    fn slice_planners_cover_equal_grid_and_transients() {
        assert_eq!(equal_slice_bounds(4000, 4), vec![0, 1000, 2000, 3000, 4000]);
        assert_eq!(equal_slice_bounds(10, 8).last(), Some(&10));
        assert_eq!(equal_slice_bounds(0, 4), vec![0, 0]);

        assert_eq!(
            grid_slice_bounds(10000, 2500),
            vec![0, 2500, 5000, 7500, 10000]
        );
        // Short remainder (< 64) is absorbed into the final slice.
        assert_eq!(grid_slice_bounds(5010, 2500), vec![0, 2500, 5010]);
        assert_eq!(grid_slice_bounds(8000, 20000), vec![0, 8000]);

        // Transient bounds keep leading audio and cap at max_slices.
        let starts = [500usize, 2000, 3500];
        let pcm = stereo_pulses(6000, &starts, 220, 0.6);
        let bounds = transient_slice_bounds(&pcm, 8363.0, 5.0, 16);
        assert_eq!(bounds, vec![500, 2000, 3500, 6000]);
        let capped = transient_slice_bounds(&pcm, 8363.0, 5.0, 2);
        assert_eq!(capped.len(), 3, "capped to 2 slices: {capped:?}");
        let flat = Pcm::from_vec(vec![0.4; 4000]);
        assert_eq!(
            transient_slice_bounds(&flat, 8363.0, 5.0, 16),
            vec![0, 4000]
        );
    }

    #[test]
    fn sensitivity_changes_transient_threshold() {
        // A loud hit plus a much quieter second attack: low sensitivity keeps
        // only the loud one, high sensitivity finds both.
        let mut mono = vec![0.0f32; 8000];
        for (k, v) in mono[400..520].iter_mut().enumerate() {
            *v = if k % 2 == 0 { 0.9 } else { -0.9 };
        }
        for (k, v) in mono[4000..4120].iter_mut().enumerate() {
            *v = if k % 2 == 0 { 0.12 } else { -0.12 };
        }
        let pcm = Pcm::from_vec(mono);
        let low = detect_transients_with_sensitivity(&pcm, 8000.0, 1.0);
        let high = detect_transients_with_sensitivity(&pcm, 8000.0, 9.0);
        assert!(
            high.len() >= low.len(),
            "high sensitivity should find at least as many: low={low:?} high={high:?}"
        );
        assert!(
            high.iter().any(|t| t.frame.abs_diff(4000) <= 2),
            "high sensitivity missed quiet hit: {high:?}"
        );
    }

    #[test]
    fn zero_crossing_snap_moves_markers_to_quiet_frames() {
        // Ramp from -1 to 1 across 200 frames; frame 100 is near zero.
        let data: Vec<f32> = (0..200).map(|i| (i as f32 - 100.0) / 100.0).collect();
        let pcm = Pcm::from_vec(data.clone());
        let snapped = snap_bounds_to_zero_crossings(&pcm, &[0, 110, 200], 30);
        assert_eq!(snapped[0], 0);
        assert_eq!(snapped[2], 200);
        assert_eq!(snapped[1], 100, "must land on the quietest frame");
        assert!(data[snapped[1]].abs() < 1e-6);
        // Out-of-range / ordered bounds stay untouched.
        assert_eq!(
            snap_bounds_to_zero_crossings(&pcm, &[0, 200], 30),
            vec![0, 200]
        );
    }
    #[test]
    fn fractional_sensitivity_interpolates_smoothly() {
        let m5 = transient_sensitivity_multiplier(5.0);
        assert!((m5 - 1.0).abs() < 1e-6, "5.0 is historical default: {m5}");
        let m45 = transient_sensitivity_multiplier(4.5);
        assert!(
            (m45 - 1.1).abs() < 1e-5,
            "4.5 should interpolate halfway between 1.2 and 1.0: {m45}"
        );
        assert!(transient_sensitivity_multiplier(9.0) <= transient_sensitivity_multiplier(8.9));
        assert!(transient_sensitivity_multiplier(1.0) >= transient_sensitivity_multiplier(1.1));
        assert_eq!(quantize_transient_sensitivity(4.53), 4.5);
        assert_eq!(quantize_transient_sensitivity(99.0), 9.0);
        assert_eq!(quantize_transient_sensitivity(0.0), 1.0);
        assert_eq!(quantize_transient_sensitivity(f32::NAN), 5.0);
    }
}
