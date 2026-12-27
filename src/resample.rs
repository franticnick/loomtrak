//! Offline resampling/bouncing of the current pattern, one channel, or the
//! whole song into a normal stereo [`Sample`].
//!
//! This mirrors the WAV exporter's engine setup (one pattern or full song,
//! current mixer snapshot, stop at the end) but keeps the rendered audio in
//! memory as a tracker sample instead of writing a file.

use crate::engine::{Engine, MixSnapshot};
use crate::model::{Module, Sample, MAX_CHANNELS};
use crate::wav;

/// Maximum bounce length. Long looping songs stop at this cap (the UI shows
/// when the cap was reached).
pub const RESAMPLE_SAMPLE_RATE: u32 = 44_100;
pub const RESAMPLE_MAX_SECONDS: f64 = 120.0;
const CHUNK_FRAMES: usize = 1024;

/// What to bounce. Pattern bounces run the selected pattern once through the
/// current mixer; `channel: Some(ch)` isolates one 0-based channel. Song
/// bounces run the order list once with arranger lanes and stops at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BounceTarget {
    Pattern {
        pattern: usize,
        channel: Option<usize>,
    },
    Song,
}

/// Result of a successful bounce.
#[derive(Clone, Debug)]
pub struct BounceResult {
    pub sample: Sample,
    pub frames: usize,
    pub seconds: f32,
    /// True when rendering hit `max_seconds` before the song ended.
    pub truncated: bool,
}

/// Render `target` at `sample_rate` into a stereo sample named `name`.
/// `normalize` scales the result so its peak is 0.95.
pub fn render_to_sample(
    module: &Module,
    mix: &MixSnapshot,
    target: BounceTarget,
    sample_rate: u32,
    max_seconds: f64,
    normalize: bool,
    name: &str,
) -> Result<BounceResult, String> {
    render_to_sample_with_limiter(
        module,
        mix,
        target,
        sample_rate,
        max_seconds,
        normalize,
        name,
        true,
        -0.175_5,
    )
}

/// Like [`render_to_sample`] but uses an explicit limiter state/ceiling,
/// matching the live mixer snapshot used by MCP/AI analysis.
#[allow(clippy::too_many_arguments)]
pub fn render_to_sample_with_limiter(
    module: &Module,
    mix: &MixSnapshot,
    target: BounceTarget,
    sample_rate: u32,
    max_seconds: f64,
    normalize: bool,
    name: &str,
    limiter_enabled: bool,
    limiter_ceiling_db: f64,
) -> Result<BounceResult, String> {
    let sample_rate = sample_rate.max(8000);
    let max_seconds = max_seconds.max(0.1);
    let mut module = module.clone();
    let mut mix = *mix;

    match target {
        BounceTarget::Pattern { pattern, channel } => {
            if module.patterns.is_empty() {
                return Err("This song has no patterns to render".into());
            }
            let idx = pattern.min(module.patterns.len() - 1);
            module.orders = vec![idx as u16];
            module.restart_pos = 0;
            module.arranger = None;
            if let Some(ch) = channel {
                if ch >= module.channels.min(MAX_CHANNELS) {
                    return Err(format!(
                        "Channel {:02X} does not exist (song has {} channels)",
                        ch + 1,
                        module.channels
                    ));
                }
                // Isolate the requested channel regardless of live mute/solo,
                // while keeping its fader, pan and width settings.
                mix.mute = [false; MAX_CHANNELS];
                mix.solo = [false; MAX_CHANNELS];
                mix.solo[ch] = true;
            }
        }
        BounceTarget::Song => {}
    }

    let mut eng = Engine::new(module, sample_rate);
    eng.apply_mix_snapshot(&mix);
    eng.set_limiter_enabled(limiter_enabled);
    let ceiling = 10.0f32.powf((limiter_ceiling_db.clamp(-24.0, 0.0) / 20.0) as f32);
    eng.set_limiter_ceiling(ceiling);
    eng.stop_at_end = true;
    eng.play_song(0, 0);

    let max_frames = (max_seconds * sample_rate as f64) as usize;
    let mut out: Vec<f32> = Vec::new();
    let mut buf = vec![0.0f32; CHUNK_FRAMES * 2];
    let mut rendered = 0usize;
    let mut truncated = false;

    while eng.playing {
        if rendered >= max_frames {
            truncated = true;
            break;
        }
        let want = (max_frames - rendered).min(CHUNK_FRAMES);
        let slice = &mut buf[..want * 2];
        eng.render(slice);
        out.extend_from_slice(slice);
        rendered += want;
    }
    if rendered > 0 && eng.playing {
        truncated = true;
    }

    if out.len() < 2 || rendered == 0 {
        return Err("Nothing to render (the pattern is empty)".into());
    }

    // Short end fade, identical to the offline WAV renderer.
    let fade_frames = (sample_rate as usize / 200).max(1).min(rendered);
    for i in 0..fade_frames {
        let idx = rendered - 1 - i;
        let gain = i as f32 / fade_frames as f32;
        out[idx * 2] *= gain;
        out[idx * 2 + 1] *= gain;
    }

    let mut peak = 0.0f32;
    for &v in &out {
        peak = peak.max(v.abs());
    }
    if peak <= 1e-6 {
        return Err("Nothing audible to render (check mutes and the selected channel)".into());
    }
    if normalize {
        let gain = 0.95 / peak;
        for v in &mut out {
            *v = (*v * gain).clamp(-1.0, 1.0);
        }
    }

    let sample = wav::sample_from_interleaved_stereo_rate(&out, name, Some(sample_rate));
    let frames = sample.frames();
    Ok(BounceResult {
        sample,
        frames,
        seconds: frames as f32 / sample_rate as f32,
        truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::model::{Cell, Instrument, LoopType, Pattern};

    fn test_module() -> Module {
        let mut m = Module::new(2);
        m.channels = 2;
        m.speed = 1;
        m.bpm = 255;
        m.orders = vec![0, 0];
        m.patterns[0] = Pattern::new(2, 2);
        for (ch, amp) in [(0usize, 0.2f32), (1usize, 0.3f32)] {
            m.instruments[ch] = Instrument {
                name: format!("Tone{}", ch + 1),
                sample_map: [0; 96],
                samples: vec![Sample {
                    name: format!("tone{}", ch + 1),
                    data: vec![amp; 400].into(),
                    volume: 64,
                    loop_start: 0,
                    loop_length: 400,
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
                    note: 49,
                    instrument: (ch + 1) as u8,
                    ..Cell::default()
                },
            );
        }
        m
    }

    fn channel_peaks(sample: &Sample) -> (f32, f32) {
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        let raw = sample.data.raw();
        for pair in raw.chunks_exact(2) {
            left = left.max(pair[0].abs());
            right = right.max(pair[1].abs());
        }
        (left, right)
    }

    #[test]
    fn pattern_bounce_renders_stereo_and_folds_rate() {
        let m = test_module();
        let mix = MixSnapshot::default();
        let result = render_to_sample(
            &m,
            &mix,
            BounceTarget::Pattern {
                pattern: 0,
                channel: None,
            },
            44_100,
            30.0,
            false,
            "Pattern 00",
        )
        .unwrap();
        assert!(result.sample.is_stereo());
        assert!(result.frames > 1000);
        assert!(!result.truncated);
        let (l, r) = channel_peaks(&result.sample);
        assert!(l > 0.01 && r > 0.01, "stereo channels missing: {l} {r}");
        let (rel, fine) = crate::model::rate_to_relnote(44_100);
        assert_eq!(result.sample.rel_note, rel);
        assert_eq!(result.sample.finetune, fine);
    }

    #[test]
    fn channel_bounce_isolates_only_that_channel() {
        let m = test_module();
        let mut mix = MixSnapshot::default();
        mix.channel_pan[0] = 0; // hard left
        mix.channel_pan[1] = 255; // hard right
        let left_only = render_to_sample(
            &m,
            &mix,
            BounceTarget::Pattern {
                pattern: 0,
                channel: Some(0),
            },
            44_100,
            30.0,
            false,
            "Channel 01",
        )
        .unwrap();
        let (l, r) = channel_peaks(&left_only.sample);
        assert!(l > 0.01, "left channel should carry channel 0: {l}");
        assert!(r < 1e-4, "right channel should be silent: {r}");

        let right_only = render_to_sample(
            &m,
            &mix,
            BounceTarget::Pattern {
                pattern: 0,
                channel: Some(1),
            },
            44_100,
            30.0,
            false,
            "Channel 02",
        )
        .unwrap();
        let (l, r) = channel_peaks(&right_only.sample);
        assert!(l < 1e-4, "left channel should be silent: {l}");
        assert!(r > 0.01, "right channel should carry channel 1: {r}");
    }

    #[test]
    fn channel_bounce_ignores_live_mute_and_solo() {
        let m = test_module();
        let mut mix = MixSnapshot::default();
        mix.mute[0] = true;
        mix.solo[1] = true;
        let bounce = render_to_sample(
            &m,
            &mix,
            BounceTarget::Pattern {
                pattern: 0,
                channel: Some(0),
            },
            44_100,
            30.0,
            false,
            "Channel 01",
        )
        .unwrap();
        let (l, r) = channel_peaks(&bounce.sample);
        assert!(l.max(r) > 0.01);
    }

    #[test]
    fn normalize_scales_peak_to_target() {
        let m = test_module();
        let mix = MixSnapshot::default();
        let raw = render_to_sample(
            &m,
            &mix,
            BounceTarget::Pattern {
                pattern: 0,
                channel: None,
            },
            44_100,
            30.0,
            false,
            "raw",
        )
        .unwrap();
        let normalized = render_to_sample(
            &m,
            &mix,
            BounceTarget::Pattern {
                pattern: 0,
                channel: None,
            },
            44_100,
            30.0,
            true,
            "norm",
        )
        .unwrap();
        assert!(normalized.sample.data.peak() > raw.sample.data.peak());
        assert!((normalized.sample.data.peak() - 0.95).abs() < 0.01);
    }

    #[test]
    fn song_bounce_is_longer_than_one_pattern_and_empty_is_rejected() {
        let m = test_module();
        let mix = MixSnapshot::default();
        let pat = render_to_sample(
            &m,
            &mix,
            BounceTarget::Pattern {
                pattern: 0,
                channel: None,
            },
            44_100,
            30.0,
            false,
            "pat",
        )
        .unwrap();
        let song =
            render_to_sample(&m, &mix, BounceTarget::Song, 44_100, 30.0, false, "song").unwrap();
        assert!(
            song.frames > pat.frames,
            "song {} vs pattern {}",
            song.frames,
            pat.frames
        );

        let empty = Module::new(4);
        let err = render_to_sample(
            &empty,
            &mix,
            BounceTarget::Pattern {
                pattern: 0,
                channel: None,
            },
            44_100,
            30.0,
            false,
            "empty",
        )
        .unwrap_err();
        assert!(err.contains("Nothing audible"));
    }

    #[test]
    fn bounce_respects_mixer_mute_and_master() {
        let m = test_module();
        let mut muted = MixSnapshot::default();
        muted.mute = [true; MAX_CHANNELS];
        let err = render_to_sample(
            &m,
            &muted,
            BounceTarget::Pattern {
                pattern: 0,
                channel: None,
            },
            44_100,
            30.0,
            false,
            "muted",
        )
        .unwrap_err();
        assert!(err.contains("Nothing audible"));

        let mut quiet = MixSnapshot::default();
        quiet.master_volume = 20;
        let a = render_to_sample(
            &m,
            &MixSnapshot::default(),
            BounceTarget::Pattern {
                pattern: 0,
                channel: None,
            },
            44_100,
            30.0,
            false,
            "a",
        )
        .unwrap();
        let b = render_to_sample(
            &m,
            &quiet,
            BounceTarget::Pattern {
                pattern: 0,
                channel: None,
            },
            44_100,
            30.0,
            false,
            "b",
        )
        .unwrap();
        assert!(b.sample.data.peak() < a.sample.data.peak());
    }

    #[test]
    fn bounce_truncates_looping_song_at_cap() {
        let mut m = test_module();
        // Jump back to order 0 forever via a pattern jump effect.
        m.patterns[0].set(
            1,
            0,
            2,
            Cell {
                effect: 0x0B,
                param: 0x00,
                ..Cell::default()
            },
        );
        let result = render_to_sample(
            &m,
            &MixSnapshot::default(),
            BounceTarget::Pattern {
                pattern: 0,
                channel: None,
            },
            44_100,
            0.25,
            false,
            "loop",
        )
        .unwrap();
        assert!(result.truncated);
        assert!(result.frames <= (0.25 * 44_100.0) as usize + 2);
        // Sanity: engine agrees the module renders as stereo audio.
        let eng = Engine::new(m, 44_100);
        assert!(!eng.playing);
    }

    #[test]
    fn bounce_with_limiter_honors_explicit_state_and_ceiling() {
        let m = test_module();
        let mut mix = MixSnapshot::default();
        mix.master_volume = 200;
        mix.channel_volume = [200; MAX_CHANNELS];
        let unlimited = render_to_sample_with_limiter(
            &m,
            &mix,
            BounceTarget::Pattern {
                pattern: 0,
                channel: None,
            },
            44_100,
            30.0,
            false,
            "open",
            false,
            -0.1755,
        )
        .unwrap();
        let limited = render_to_sample_with_limiter(
            &m,
            &mix,
            BounceTarget::Pattern {
                pattern: 0,
                channel: None,
            },
            44_100,
            30.0,
            false,
            "limited",
            true,
            -24.0,
        )
        .unwrap();
        assert!(unlimited.sample.data.peak() > 0.8);
        assert!(limited.sample.data.peak() < 0.15);
    }
}
