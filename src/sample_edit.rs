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

/// Detect attacks (transients) in `pcm`.
///
/// `native_rate` is the sample's approximate C-4 playback rate in Hz (from
/// [`sample_native_rate`]); it sets the analysis window, shared silence floor
/// and minimum ~35 ms spacing so double triggers inside one hit stay merged.
/// A one-frame analysis window is about 1 ms at the sample's native rate.
pub fn detect_transients(pcm: &Pcm, native_rate: f32) -> Vec<Transient> {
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
    let threshold = (max_flux * 0.22).max(peak_env * 0.08);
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
}
