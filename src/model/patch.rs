//! Instrument envelopes, vibrato and SID/acid patch parameter blocks.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeFlag {
    On = 1,
    Sustain = 2,
    Loop = 4,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Envelope {
    /// Up to 12 points: (tick, value). Values are 0..=64.
    pub points: Vec<(u16, u16)>,
    pub sustain: u8,
    pub loop_start: u8,
    pub loop_end: u8,
    pub flags: u8,
}

impl Envelope {
    pub fn enabled(&self) -> bool {
        self.flags & EnvelopeFlag::On as u8 != 0 && !self.points.is_empty()
    }

    pub fn sustain_enabled(&self) -> bool {
        self.enabled() && self.flags & EnvelopeFlag::Sustain as u8 != 0
    }

    pub fn loop_enabled(&self) -> bool {
        self.enabled() && self.flags & EnvelopeFlag::Loop as u8 != 0
    }

    pub fn point_count(&self) -> usize {
        self.points.len().min(MAX_ENVELOPE_POINTS)
    }

    /// Ensure an envelope is always in a valid, editable state for the UI.
    pub fn normalized(&self) -> Envelope {
        let mut e = self.clone();
        e.points.truncate(MAX_ENVELOPE_POINTS);
        if e.points.is_empty() {
            e.points = vec![(0, 64), (63, 48)];
        }
        let last = e.points.len() as u8 - 1;
        e.sustain = e.sustain.min(last);
        e.loop_start = e.loop_start.min(last);
        e.loop_end = e.loop_end.min(last);
        if e.loop_end < e.loop_start {
            e.loop_end = e.loop_start;
        }
        e
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Vibrato {
    /// 0 = sine, 1 = square, 2 = ramp up, 3 = ramp down.
    pub kind: u8,
    pub sweep: u8,
    pub depth: u8,
    pub rate: u8,
}

/// Voice-level **Loom3** diode-ladder acid bass patch (`.loomtrak` only).
/// Stored as a `SoundModel::Acid` layer recipe in `Sample::generator`; XM/MOD
/// exports fall back to the rendered sample PCM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcidPatch {
    /// 0 = Sawtooth, 1 = Hollow Square.
    pub waveform: u8,
    /// Semitone tuning offset (-24..=24).
    pub tuning: i8,
    /// Base filter cutoff (0..=100).
    pub cutoff: u8,
    /// Diode-ladder filter resonance (0..=100).
    pub resonance: u8,
    /// Filter envelope modulation depth (0..=100).
    pub env_mod: u8,
    /// Filter envelope decay time (0..=100).
    pub decay: u8,
    /// Non-linear accent depth (0..=100).
    pub accent: u8,
    /// Soft asymmetric overdrive amount (0..=100).
    pub drive: u8,
    /// Filter-envelope attack time (0..=100; 25 = classic ~2.5 ms snap).
    pub filter_attack: u8,
    /// Amplitude decay time while the gate is held (0..=100; 100 = hold/sustain).
    pub amp_decay: u8,
    /// Amplitude release time after note-off (0..=100; 25 = classic ~12 ms).
    pub amp_release: u8,
    /// RC pitch-glide time for slides (0..=100; 50 = classic ~22 ms).
    pub slide_time: u8,
    /// Filter key tracking (0..=100; 0 = fixed cutoff response).
    pub key_track: u8,
    /// Accent charge / excitation tail time (0..=100; 50 = classic ~0.28 s).
    pub accent_decay: u8,
    /// Square-wave pulse width percentage (5..=95; 56 = classic hollow square).
    pub pulse_width: u8,
    /// Sine sub-oscillator level one octave below the main oscillator (0..=100).
    pub sub_level: u8,
    /// Pre-filter saturation/drive (0..=100; 0 = clean filter input).
    pub pre_drive: u8,
}

impl Default for AcidPatch {
    fn default() -> Self {
        Self {
            waveform: 0,
            tuning: 0,
            cutoff: 32,
            resonance: 68,
            env_mod: 65,
            decay: 38,
            accent: 65,
            drive: 25,
            filter_attack: 25,
            amp_decay: 100,
            amp_release: 25,
            slide_time: 50,
            key_track: 0,
            accent_decay: 50,
            pulse_width: 56,
            sub_level: 0,
            pre_drive: 0,
        }
    }
}

impl AcidPatch {
    pub fn clamped(self) -> Self {
        Self {
            waveform: self.waveform.min(1),
            tuning: self.tuning.clamp(-24, 24),
            cutoff: self.cutoff.min(100),
            resonance: self.resonance.min(100),
            env_mod: self.env_mod.min(100),
            decay: self.decay.min(100),
            accent: self.accent.min(100),
            drive: self.drive.min(100),
            filter_attack: self.filter_attack.min(100),
            amp_decay: self.amp_decay.min(100),
            amp_release: self.amp_release.min(100),
            slide_time: self.slide_time.min(100),
            key_track: self.key_track.min(100),
            accent_decay: self.accent_decay.min(100),
            pulse_width: self.pulse_width.clamp(5, 95),
            sub_level: self.sub_level.min(100),
            pre_drive: self.pre_drive.min(100),
        }
    }
}

/// Voice-level ChipTune/SID patch (`.loomtrak` only). An instrument with this
/// set plays through the live MOS 6581/8580 voice engine; `samples` carries
/// baked multisamples for XM/MOD export and fallback playback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidPatch {
    /// 0 = MOS 6581, 1 = MOS 8580.
    pub model: u8,
    /// 0 = PAL (985248 Hz), 1 = NTSC (1022727 Hz).
    pub clock: u8,
    /// 0..=7: TRI, SAW, SAW+TRI, PULSE, PULSE+TRI, PULSE+SAW, ALL, NOISE.
    pub waveform: u8,
    /// Pulse width percentage (1..=99).
    pub pulse_width: u8,
    /// ADSR nibbles (0..=15).
    pub attack: u8,
    pub decay: u8,
    pub sustain: u8,
    pub release: u8,
    /// 11-bit filter cutoff register value.
    pub cutoff: u16,
    /// Filter resonance nibble (0..=15).
    pub resonance: u8,
    /// 0=off, 1=low-pass, 2=band-pass, 3=high-pass, 4=notch.
    pub filter_mode: u8,
    /// Per-note filter cutoff sweep in percent of full range (-100..=100).
    pub filter_env_amount: i16,
    /// Filter envelope decay in SID frames (0..=255; 50/60 Hz).
    pub filter_env_decay: u8,
    /// Pulse-width LFO speed (0..=255; 0 = off).
    pub pwm_rate: u8,
    /// Pulse-width LFO depth in percent (0..=100).
    pub pwm_depth: u8,
    /// When true (SID file import), pitch changes on an already-gated voice
    /// update the frequency legato-style without restarting ADSR/oscillator
    /// phase, matching how a SID player changes frequency on a held gate.
    pub legato: bool,
    /// Enable SID ring modulation (triangle waveform only).
    pub ring_mod: bool,
    /// Enable hard oscillator sync from the internal modulator oscillator.
    pub sync: bool,
    /// Modulator oscillator pitch relative to the played note, in semitones
    /// (-48..=48). Hardware ring/sync use the modulator accumulator, so tuning
    /// is the only modulator parameter that affects the target voice.
    pub mod_pitch: i8,
}

impl Default for SidPatch {
    fn default() -> Self {
        SidPatch {
            model: 0,
            clock: 0,
            waveform: 3,
            pulse_width: 50,
            attack: 0,
            decay: 8,
            sustain: 12,
            release: 8,
            cutoff: 1024,
            resonance: 0,
            filter_mode: 0,
            filter_env_amount: 0,
            filter_env_decay: 0,
            pwm_rate: 0,
            pwm_depth: 0,
            legato: false,
            ring_mod: false,
            sync: false,
            mod_pitch: 12,
        }
    }
}
