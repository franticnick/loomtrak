//! **Loom3** — a compact, zero-dependency, diode-ladder acid bass synthesizer.
//!
//! Designed specifically for LoomTrak as a live tracker voice (and preview/XM
//! fallback generator):
//! - PolyBLEP sawtooth and slightly asymmetric hollow square oscillators
//! - 2x-oversampled 4-pole diode-ladder resonant filter with soft saturation
//! - True non-linear accent (boosts cutoff/env-mod/gain, tightens decay, and
//!   accumulates charge across consecutive accented notes)
//! - Fixed-time RC exponential slide without retriggering the filter envelope
//! - Warm asymmetric overdrive stage
//!
//! Patches are stored as `SoundModel::Acid` recipes inside `.loomtrak` project
//! layers and render sample-accurate PCM for previews and XM/MOD fallback.

use crate::error::{format_err, Result};
use crate::model::{AcidPatch, Instrument, LoopType, Sample, MAX_SAMPLE_FRAMES};

/// Waveform names displayed in Sound Lab.
pub const ACID_WAVEFORMS: [&str; 2] = ["SAW", "SQUARE"];

/// Nominal output gain matching Loom3 to LoomTrak's sample instruments.
const ACID_LIVE_GAIN: f32 = 0.92;

/// Classic ~60 ms RC glide time constant for acid slides.
const SLIDE_TIME_SECS: f32 = 0.022;

/// PolyBLEP antialiasing residual for a discontinuity at phase wrap.
#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Fast, finite-safe soft saturator.
#[inline]
fn soft_sat(x: f32) -> f32 {
    if !x.is_finite() {
        0.0
    } else {
        x.tanh()
    }
}

/// Convert a MIDI/XM note number (1..=120, C-4 = 49 → 261.63 Hz) plus semitone
/// tuning offset to frequency in Hz.
pub fn note_to_hz(note: u8, tuning: i8) -> f32 {
    let semi = note.clamp(1, 120) as f32 - 49.0 + tuning.clamp(-24, 24) as f32;
    261.625_6 * (2.0f32).powf(semi / 12.0)
}

/// Serialize an [`AcidPatch`] (8 bytes) for `.loomtrak` recipes.
pub fn encode_patch(patch: &AcidPatch, out: &mut Vec<u8>) {
    out.push(patch.waveform.min(1));
    out.push(patch.tuning.clamp(-24, 24) as u8);
    out.push(patch.cutoff.min(100));
    out.push(patch.resonance.min(100));
    out.push(patch.env_mod.min(100));
    out.push(patch.decay.min(100));
    out.push(patch.accent.min(100));
    out.push(patch.drive.min(100));
}

/// Decode an [`AcidPatch`] written by [`encode_patch`].
pub fn decode_patch(data: &[u8], pos: &mut usize) -> Result<AcidPatch> {
    let end = pos
        .checked_add(8)
        .filter(|&e| e <= data.len())
        .ok_or_else(|| crate::error::Ft2Error::Format("truncated Loom3 patch".into()))?;
    let b = &data[*pos..end];
    *pos = end;
    Ok(AcidPatch {
        waveform: b[0].min(1),
        tuning: (b[1] as i8).clamp(-24, 24),
        cutoff: b[2].min(100),
        resonance: b[3].min(100),
        env_mod: b[4].min(100),
        decay: b[5].min(100),
        accent: b[6].min(100),
        drive: b[7].min(100),
    })
}

/// Extract a Loom3 patch from a sample's Sound Lab recipe, if present.
pub fn sample_acid_patch(sample: &Sample) -> Option<AcidPatch> {
    sample
        .generator
        .as_deref()
        .filter(|p| p.model == crate::synth::SoundModel::Acid)
        .map(|p| p.acid)
}

/// Whether an instrument contains a Loom3 layer.
pub fn instrument_has_acid(ins: &Instrument) -> bool {
    ins.samples.iter().any(|s| sample_acid_patch(s).is_some())
}

/// One live **Loom3** monophonic acid voice.
#[derive(Clone, Debug)]
pub struct AcidVoice {
    patch: AcidPatch,
    sample_rate: f32,
    phase: f32,
    /// Current glided frequency and slide destination (Hz).
    current_hz: f32,
    target_hz: f32,
    slide_coeff: f32,
    /// 4-pole diode ladder stage states + gentle DC-blocker/HPF state.
    s1: f32,
    s2: f32,
    s3: f32,
    s4: f32,
    hp_x1: f32,
    hp_y1: f32,
    /// Post-drive DC blocker (~15 Hz) so sawtooth/asymmetric drive never adds DC offset.
    dc_x1: f32,
    dc_y1: f32,
    /// Filter envelope (0..=1), amp envelope (0..=1), and accent charge.
    filter_env: f32,
    filter_atk_done: bool,
    amp_env: f32,
    accent_charge: f32,
    step_accent: f32,
    gate: bool,
    cutoff_override: Option<u8>,
    res_override: Option<u8>,
    release_frames: u64,
    active_decay_coeff: f32,
}

impl AcidVoice {
    pub fn new(patch: AcidPatch, note: u8, sample_rate: u32, accented: bool) -> Self {
        let sr = sample_rate.max(8000) as f32;
        let hz = note_to_hz(note, patch.tuning);
        let slide_coeff = 1.0 - (-1.0 / (SLIDE_TIME_SECS * sr)).exp();
        let mut voice = Self {
            patch: patch.clamped(),
            sample_rate: sr,
            phase: 0.0,
            current_hz: hz,
            target_hz: hz,
            slide_coeff,
            s1: 0.0,
            s2: 0.0,
            s3: 0.0,
            s4: 0.0,
            hp_x1: 0.0,
            hp_y1: 0.0,
            dc_x1: 0.0,
            dc_y1: 0.0,
            filter_env: 0.0,
            filter_atk_done: false,
            amp_env: 0.0,
            accent_charge: 0.0,
            step_accent: 0.0,
            gate: true,
            cutoff_override: None,
            res_override: None,
            release_frames: 0,
            active_decay_coeff: 0.999,
        };
        voice.trigger_envelopes(accented);
        voice
    }

    /// Retrigger the voice for a new note. When `slide` is true and the voice
    /// is still active, pitch glides exponentially without resetting the
    /// filter/amp envelopes (authentic 303 tie+slide feel).
    pub fn retrigger(
        &mut self,
        patch: AcidPatch,
        note: u8,
        sample_rate: u32,
        accented: bool,
        slide: bool,
    ) {
        self.patch = patch.clamped();
        self.sample_rate = sample_rate.max(8000) as f32;
        self.slide_coeff = 1.0 - (-1.0 / (SLIDE_TIME_SECS * self.sample_rate)).exp();
        let hz = note_to_hz(note, self.patch.tuning);
        self.target_hz = hz;
        if slide && self.gate {
            // Slide without resetting the envelope; still charge accent gently.
            if accented {
                let acc = self.patch.accent as f32 / 100.0;
                self.accent_charge = (self.accent_charge * 0.45 + acc).min(1.4);
                self.step_accent = acc;
            }
            return;
        }
        self.current_hz = hz;
        self.gate = true;
        self.release_frames = 0;
        self.trigger_envelopes(accented);
    }

    fn trigger_envelopes(&mut self, accented: bool) {
        let acc_depth = self.patch.accent as f32 / 100.0;
        if accented {
            self.accent_charge = (self.accent_charge * 0.42 + acc_depth).min(1.45);
            self.step_accent = acc_depth;
        } else {
            self.accent_charge *= 0.45;
            self.step_accent = 0.0;
        }
        // Decay time: 0 -> ~100 ms, 100 -> ~2100 ms. Accent noticeably tightens
        // the filter envelope decay for that classic snapping acid bite.
        let dec_norm = self.patch.decay as f32 / 100.0;
        let base_secs = 0.095 * (22.0f32).powf(dec_norm);
        let accent_tighten = 1.0 - 0.62 * self.step_accent.clamp(0.0, 1.0);
        let dec_secs = (base_secs * accent_tighten).max(0.055);
        self.active_decay_coeff = (-1.0 / (dec_secs * self.sample_rate)).exp();
        self.filter_atk_done = false;
        self.filter_env = self.filter_env.max(0.05);
        self.amp_env = self.amp_env.max(0.25);
    }

    /// Update live target frequency (e.g. from pitch slides/vibrato/portamento).
    pub fn set_frequency_hz(&mut self, hz: f32) {
        if hz.is_finite() && hz > 10.0 {
            let shifted = hz * (2.0f32).powf(self.patch.tuning.clamp(-24, 24) as f32 / 12.0);
            self.target_hz = shifted.clamp(16.0, self.sample_rate * 0.42);
            self.current_hz = self.target_hz;
        }
    }

    pub fn set_cutoff_override(&mut self, value: Option<u8>) {
        self.cutoff_override = value.map(|v| v.min(100));
    }

    pub fn set_resonance_override(&mut self, value: Option<u8>) {
        self.res_override = value.map(|v| v.min(100));
    }

    /// Update patch parameters in place while a note is sounding (for live
    /// knob tweaking in Sound Lab).
    pub fn set_patch_live(&mut self, patch: AcidPatch) {
        let clamped = patch.clamped();
        let tuning_changed = clamped.tuning != self.patch.tuning;
        if tuning_changed {
            let delta = (clamped.tuning - self.patch.tuning) as f32;
            let mult = (2.0f32).powf(delta / 12.0);
            self.target_hz = (self.target_hz * mult).clamp(16.0, self.sample_rate * 0.42);
            self.current_hz = (self.current_hz * mult).clamp(16.0, self.sample_rate * 0.42);
        }
        self.patch = clamped;
    }

    pub fn note_off(&mut self) {
        self.gate = false;
    }

    pub fn gate_on(&self) -> bool {
        self.gate
    }

    pub fn finished(&self) -> bool {
        !self.gate && self.release_frames > (self.sample_rate * 0.06) as u64 && self.amp_env < 1e-4
    }

    #[inline]
    fn osc_sample(&mut self, dt: f32) -> f32 {
        let t = self.phase;
        let raw = if self.patch.waveform == 0 {
            // Band-limited sawtooth with slight curvature bias.
            let mut s = 2.0 * t - 1.0;
            s -= poly_blep(t, dt);
            s
        } else {
            // Slightly asymmetric hollow pulse/square (~56% duty).
            let pw = 0.56;
            let mut s = if t < pw { 1.0 } else { -1.0 };
            s += poly_blep(t, dt);
            let shifted = (t + 1.0 - pw).fract();
            s -= poly_blep(shifted, dt);
            s * 0.92
        };
        self.phase += dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        // Subtle ~24 Hz high-pass tilt removes DC and gives the square its hollow bounce.
        let y = raw - self.hp_x1 + 0.9965 * self.hp_y1;
        self.hp_x1 = raw;
        self.hp_y1 = y;
        y
    }

    #[inline]
    fn diode_filter_step(&mut self, input: f32, g: f32, k: f32) -> f32 {
        // 4-pole diode ladder with soft asymmetric feedback and inter-stage
        // tanh saturation (input-compensated for strong, balanced bass output).
        let fb = soft_sat((self.s4 * 1.15 - self.s3 * 0.12) * 0.95);
        let u = input * (1.0 + 0.55 * k) - k * fb;
        let x0 = soft_sat(u * 0.92) / 0.92;
        self.s1 += g * (x0 - self.s1);
        self.s2 += g * (soft_sat(self.s1 * 1.08) / 1.08 - self.s2);
        self.s3 += g * (soft_sat(self.s2 * 1.05) / 1.05 - self.s3);
        self.s4 += g * (self.s3 - self.s4);
        // Subtle guard against denormals / runaway states.
        if !self.s4.is_finite() {
            self.s1 = 0.0;
            self.s2 = 0.0;
            self.s3 = 0.0;
            self.s4 = 0.0;
        }
        self.s4
    }

    pub fn next_sample(&mut self) -> f32 {
        if self.finished() {
            return 0.0;
        }
        // Smooth RC exponential pitch slide.
        self.current_hz += (self.target_hz - self.current_hz) * self.slide_coeff;
        let hz = self.current_hz.clamp(16.0, self.sample_rate * 0.42);
        let dt = (hz / self.sample_rate).clamp(1e-5, 0.45);

        // Filter envelope: snappy ~2.5 ms attack, exponential decay.
        if !self.filter_atk_done {
            let atk_step = 1.0 / (0.0025 * self.sample_rate).max(1.0);
            self.filter_env += atk_step;
            if self.filter_env >= 1.0 {
                self.filter_env = 1.0;
                self.filter_atk_done = true;
            }
        } else {
            self.filter_env *= self.active_decay_coeff;
        }

        // Accent charge relaxes gradually between accented hits.
        let acc_decay = (-1.0 / (0.28 * self.sample_rate)).exp();
        self.accent_charge *= acc_decay;

        // Amp envelope: fast click-free attack, ~12 ms release on note off.
        if self.gate {
            let atk_step = 1.0 / (0.0012 * self.sample_rate).max(1.0);
            self.amp_env = (self.amp_env + atk_step).min(1.0);
        } else {
            self.release_frames += 1;
            let rel = (-1.0 / (0.012 * self.sample_rate)).exp();
            self.amp_env *= rel;
        }

        // Effective cutoff & resonance (live pattern overrides take precedence).
        let cut_pct = self.cutoff_override.unwrap_or(self.patch.cutoff) as f32 / 100.0;
        let res_pct = self.res_override.unwrap_or(self.patch.resonance) as f32 / 100.0;
        let env_mod = self.patch.env_mod as f32 / 100.0;

        // Base cutoff ~45 Hz..~2200 Hz, modulated exponentially up to ~9 kHz+.
        let base_hz = 45.0 * (48.0f32).powf(cut_pct);
        let mod_octaves =
            (env_mod * 4.4 + self.accent_charge * 1.15) * self.filter_env + self.step_accent * 0.45;
        let cutoff_hz = (base_hz * (2.0f32).powf(mod_octaves)).clamp(30.0, self.sample_rate * 0.42);

        // 2x-oversampled diode ladder filter for crisp resonance without aliasing.
        let os_sr = self.sample_rate * 2.0;
        let g = (std::f32::consts::PI * cutoff_hz / os_sr)
            .tan()
            .clamp(0.0015, 0.72);
        let g_clamped = g / (1.0 + g);
        // Feedback gain calibrated for musical squelch (self-oscillates gently near max).
        let k = (res_pct * 4.15 + self.accent_charge * 0.28).clamp(0.0, 4.45);

        let osc0 = self.osc_sample(dt * 0.5);
        let osc1 = self.osc_sample(dt * 0.5);
        let f0 = self.diode_filter_step(osc0, g_clamped, k);
        let f1 = self.diode_filter_step(osc1, g_clamped, k);
        let filtered = (f0 + f1) * 0.5;

        // Warm asymmetric overdrive / soft clipping (DC-compensated so silence = 0).
        let drive_pct = self.patch.drive as f32 / 100.0;
        let drive_gain = 1.0 + drive_pct * 5.2;
        let accent_boost = 1.0 + self.accent_charge * 0.34;
        let bias = 0.04 * drive_pct;
        let driven = ((filtered * drive_gain * accent_boost + bias).tanh() - bias.tanh())
            / (1.0 + drive_pct * 0.25);

        let dc_r = (-std::f32::consts::TAU * 15.0 / self.sample_rate).exp();
        let clean = driven - self.dc_x1 + dc_r * self.dc_y1;
        self.dc_x1 = driven;
        self.dc_y1 = if clean.is_finite() { clean } else { 0.0 };

        (self.dc_y1 * self.amp_env * ACID_LIVE_GAIN).clamp(-1.0, 1.0)
    }
}

/// Render a deterministic preview / XM-fallback sample for a Loom3 patch.
pub fn preview_sample(patch: &AcidPatch, name: &str) -> Sample {
    const PREVIEW_RATE: u32 = 8363;
    const PREVIEW_FRAMES: usize = 4200; // ~0.50 s at 8363 Hz
    let mut voice = AcidVoice::new(patch.clamped(), 37 /* C-3 */, PREVIEW_RATE, true);
    let mut data = Vec::with_capacity(PREVIEW_FRAMES.min(MAX_SAMPLE_FRAMES));
    for i in 0..PREVIEW_FRAMES {
        if i == PREVIEW_FRAMES - 600 {
            voice.note_off();
        }
        data.push(voice.next_sample());
    }
    Sample {
        name: name.chars().take(22).collect(),
        data: data.into(),
        volume: 64,
        finetune: 0,
        panning: 128,
        rel_note: 0,
        loop_start: 0,
        loop_length: 0,
        loop_type: LoopType::None,
        bits: 16,
        generator: None,
    }
}

/// Validate that a patch decodes and stays finite across extreme settings.
pub fn check_finite(patch: &AcidPatch) -> Result<()> {
    let smp = preview_sample(patch, "check");
    if smp.data.iter().any(|v| !v.is_finite()) {
        return format_err("Loom3 produced non-finite output");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acid_patch_codec_round_trips_and_clamps() {
        let patch = AcidPatch {
            waveform: 1,
            tuning: -12,
            cutoff: 42,
            resonance: 88,
            env_mod: 73,
            decay: 35,
            accent: 90,
            drive: 55,
        };
        let mut buf = Vec::new();
        encode_patch(&patch, &mut buf);
        assert_eq!(buf.len(), 8);
        let mut pos = 0;
        let decoded = decode_patch(&buf, &mut pos).unwrap();
        assert_eq!(decoded, patch);
        assert_eq!(pos, 8);
    }

    #[test]
    fn loom303_produces_finite_audio_at_extreme_settings() {
        for wave in [0u8, 1] {
            for res in [0u8, 100] {
                for drive in [0u8, 100] {
                    let patch = AcidPatch {
                        waveform: wave,
                        tuning: 0,
                        cutoff: 30,
                        resonance: res,
                        env_mod: 100,
                        decay: 40,
                        accent: 100,
                        drive,
                    };
                    let mut voice = AcidVoice::new(patch, 37, 44100, true);
                    let mut peak = 0.0f32;
                    for _ in 0..4000 {
                        let s = voice.next_sample();
                        assert!(s.is_finite(), "non-finite sample for wave={wave} res={res}");
                        peak = peak.max(s.abs());
                    }
                    assert!(peak > 0.05, "expected audible acid output, peak={peak}");
                }
            }
        }
    }

    #[test]
    fn accent_and_slide_behave_as_expected() {
        let patch = AcidPatch::default();
        let mut normal = AcidVoice::new(patch, 37, 44100, false);
        let mut accented = AcidVoice::new(patch, 37, 44100, true);
        let mut peak_n = 0.0f32;
        let mut peak_a = 0.0f32;
        for _ in 0..2000 {
            peak_n = peak_n.max(normal.next_sample().abs());
            peak_a = peak_a.max(accented.next_sample().abs());
        }
        assert!(
            peak_a > peak_n,
            "accented note should hit harder ({peak_a} vs {peak_n})"
        );

        // Slide keeps the filter envelope active and glides pitch smoothly.
        let env_before = accented.filter_env;
        let hz_before = accented.current_hz;
        accented.retrigger(patch, 49, 44100, false, true);
        assert!(accented.filter_env <= env_before + 0.01);
        assert!((accented.current_hz - hz_before).abs() < 1e-2);
        accented.next_sample();
        assert!(accented.current_hz > hz_before);
    }
}
