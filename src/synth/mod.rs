//! Offline sample synthesis used by the Sound Lab editor.
//!
//! Sound Lab generates plain mono XM-ready samples from a compact parameter
//! set (Synth oscillator, Drum percussion, or FX sweep). Everything is
//! deterministic for a given seed so presets and random variations are
//! reproducible.

use std::f32::consts::TAU;

use crate::acid;
use crate::error::{format_err, Result};
use crate::model::{AcidPatch, LoopType, Sample, SidPatch};
use crate::sid;

const SR: f32 = 8363.0;

pub const WAVE_SINE: u8 = 0;
pub const WAVE_TRIANGLE: u8 = 1;
pub const WAVE_SAW: u8 = 2;
pub const WAVE_SQUARE: u8 = 3;
pub const WAVE_PULSE: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundModel {
    Synth,
    Drum,
    Fx,
    /// ChipTune / SID voice patch (MOS 6581/8580).
    Sid,
    /// Loom3 diode-ladder acid bass voice.
    Acid,
}

impl SoundModel {
    pub fn label(self) -> &'static str {
        match self {
            SoundModel::Synth => "SYNTH",
            SoundModel::Drum => "DRUM",
            SoundModel::Fx => "FX",
            SoundModel::Sid => "CHIPTUNE",
            SoundModel::Acid => "LOOM3",
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            SoundModel::Synth => 0,
            SoundModel::Drum => 1,
            SoundModel::Fx => 2,
            SoundModel::Sid => 3,
            SoundModel::Acid => 4,
        }
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(SoundModel::Synth),
            1 => Some(SoundModel::Drum),
            2 => Some(SoundModel::Fx),
            3 => Some(SoundModel::Sid),
            4 => Some(SoundModel::Acid),
            _ => None,
        }
    }

    /// Short label shown in Sound Lab engine tabs.
    pub fn tab_label(self) -> &'static str {
        match self {
            SoundModel::Synth => "SYNTH",
            SoundModel::Drum => "DRUM",
            SoundModel::Fx => "FX",
            SoundModel::Sid => "SID",
            SoundModel::Acid => "LOOM3",
        }
    }

    /// Name used for a fresh INIT draft of this model.
    pub fn init_name(self) -> &'static str {
        match self {
            SoundModel::Synth => "Init Synth",
            SoundModel::Drum => "Init Drum",
            SoundModel::Fx => "Init FX",
            SoundModel::Sid => "Init SID",
            SoundModel::Acid => "Init Loom3",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundParam {
    Waveform,
    Loop,
    Brightness,
    PulseWidth,
    SubMix,
    PitchStart,
    PitchEnd,
    PitchTime,
    Attack,
    Decay,
    SynthLength,
    DrumPitchStart,
    DrumPitchEnd,
    DrumPitchDecay,
    DrumLength,
    BodyDecay,
    NoiseMix,
    NoiseDecay,
    NoiseTone,
    Click,
    FxDuration,
    FxStart,
    FxEnd,
    FxToneMix,
    FxFilter,
    Seed,
    SidWaveform,
    SidPulseWidth,
    SidAttack,
    SidDecay,
    SidSustain,
    SidRelease,
    SidCutoff,
    SidResonance,
    SidFilterMode,
    SidFilterEnvAmount,
    SidFilterEnvDecay,
    SidPwmRate,
    SidPwmDepth,
    SidChip,
    SidRingMod,
    SidSync,
    SidModPitch,
    AcidWave,
    AcidTuning,
    AcidCutoff,
    AcidResonance,
    AcidEnvMod,
    AcidDecay,
    AcidAccent,
    AcidDrive,
    AcidPreDrive,
    AcidFilterAttack,
    AcidAmpDecay,
    AcidAmpRelease,
    AcidSlideTime,
    AcidKeyTrack,
    AcidPulseWidth,
    AcidSubLevel,
    AcidAccentDecay,
}

impl SoundParam {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => SoundParam::Waveform,
            1 => SoundParam::Loop,
            2 => SoundParam::Brightness,
            3 => SoundParam::PulseWidth,
            4 => SoundParam::SubMix,
            5 => SoundParam::PitchStart,
            6 => SoundParam::PitchEnd,
            7 => SoundParam::PitchTime,
            8 => SoundParam::Attack,
            9 => SoundParam::Decay,
            10 => SoundParam::SynthLength,
            11 => SoundParam::DrumPitchStart,
            12 => SoundParam::DrumPitchEnd,
            13 => SoundParam::DrumPitchDecay,
            14 => SoundParam::DrumLength,
            15 => SoundParam::BodyDecay,
            16 => SoundParam::NoiseMix,
            17 => SoundParam::NoiseDecay,
            18 => SoundParam::NoiseTone,
            19 => SoundParam::Click,
            20 => SoundParam::FxDuration,
            21 => SoundParam::FxStart,
            22 => SoundParam::FxEnd,
            23 => SoundParam::FxToneMix,
            24 => SoundParam::FxFilter,
            25 => SoundParam::Seed,
            26 => SoundParam::SidWaveform,
            27 => SoundParam::SidPulseWidth,
            28 => SoundParam::SidAttack,
            29 => SoundParam::SidDecay,
            30 => SoundParam::SidSustain,
            31 => SoundParam::SidRelease,
            32 => SoundParam::SidCutoff,
            33 => SoundParam::SidResonance,
            34 => SoundParam::SidFilterMode,
            35 => SoundParam::SidFilterEnvAmount,
            36 => SoundParam::SidFilterEnvDecay,
            37 => SoundParam::SidPwmRate,
            38 => SoundParam::SidPwmDepth,
            39 => SoundParam::SidChip,
            40 => SoundParam::SidRingMod,
            41 => SoundParam::SidSync,
            42 => SoundParam::SidModPitch,
            43 => SoundParam::AcidWave,
            44 => SoundParam::AcidTuning,
            45 => SoundParam::AcidCutoff,
            46 => SoundParam::AcidResonance,
            47 => SoundParam::AcidEnvMod,
            48 => SoundParam::AcidDecay,
            49 => SoundParam::AcidAccent,
            50 => SoundParam::AcidDrive,
            51 => SoundParam::AcidPreDrive,
            52 => SoundParam::AcidFilterAttack,
            53 => SoundParam::AcidAmpDecay,
            54 => SoundParam::AcidAmpRelease,
            55 => SoundParam::AcidSlideTime,
            56 => SoundParam::AcidKeyTrack,
            57 => SoundParam::AcidPulseWidth,
            58 => SoundParam::AcidSubLevel,
            59 => SoundParam::AcidAccentDecay,
            _ => SoundParam::Seed,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ControlDef {
    pub param: SoundParam,
    pub label: &'static str,
    pub min: i32,
    pub max: i32,
    pub step: i32,
}

const fn ctl(param: SoundParam, label: &'static str, min: i32, max: i32, step: i32) -> ControlDef {
    ControlDef {
        param,
        label,
        min,
        max,
        step,
    }
}

const CTL_WAVEFORM: ControlDef = ctl(SoundParam::Waveform, "Waveform", 0, 4, 1);
const CTL_LOOP: ControlDef = ctl(SoundParam::Loop, "Loop", 0, 1, 1);
const CTL_BRIGHTNESS: ControlDef = ctl(SoundParam::Brightness, "Harmonics", 1, 16, 1);
const CTL_PULSE_WIDTH: ControlDef = ctl(SoundParam::PulseWidth, "Pulse Width", 5, 95, 5);
const CTL_SUB_MIX: ControlDef = ctl(SoundParam::SubMix, "Sub Mix", 0, 64, 4);
const CTL_PITCH_START: ControlDef = ctl(SoundParam::PitchStart, "Pitch Start", -24, 24, 1);
const CTL_PITCH_END: ControlDef = ctl(SoundParam::PitchEnd, "Pitch End", -24, 24, 1);
const CTL_PITCH_TIME: ControlDef = ctl(SoundParam::PitchTime, "Pitch Time", 5, 500, 5);
const CTL_ATTACK: ControlDef = ctl(SoundParam::Attack, "Attack", 0, 300, 5);
const CTL_DECAY: ControlDef = ctl(SoundParam::Decay, "Decay", 0, 100, 5);
const CTL_SYNTH_LEN: ControlDef = ctl(SoundParam::SynthLength, "Length", 40, 2000, 10);
const CTL_DRUM_PS: ControlDef = ctl(SoundParam::DrumPitchStart, "Pitch Start", 30, 2000, 10);
const CTL_DRUM_PE: ControlDef = ctl(SoundParam::DrumPitchEnd, "Pitch End", 30, 2000, 5);
const CTL_DRUM_PD: ControlDef = ctl(SoundParam::DrumPitchDecay, "Pitch Decay", 5, 500, 5);
const CTL_DRUM_LEN: ControlDef = ctl(SoundParam::DrumLength, "Length", 30, 1500, 10);
const CTL_BODY_DECAY: ControlDef = ctl(SoundParam::BodyDecay, "Body Decay", 10, 1000, 10);
const CTL_NOISE_MIX: ControlDef = ctl(SoundParam::NoiseMix, "Noise Mix", 0, 64, 4);
const CTL_NOISE_DECAY: ControlDef = ctl(SoundParam::NoiseDecay, "Noise Decay", 5, 500, 5);
const CTL_NOISE_TONE: ControlDef = ctl(SoundParam::NoiseTone, "Noise Tone", 0, 100, 5);
const CTL_CLICK: ControlDef = ctl(SoundParam::Click, "Click", 0, 64, 4);
const CTL_FX_DURATION: ControlDef = ctl(SoundParam::FxDuration, "Duration", 100, 2000, 50);
const CTL_FX_START: ControlDef = ctl(SoundParam::FxStart, "Start Hz", 40, 4000, 10);
const CTL_FX_END: ControlDef = ctl(SoundParam::FxEnd, "End Hz", 40, 4000, 10);
const CTL_FX_TONE: ControlDef = ctl(SoundParam::FxToneMix, "Tone Mix", 0, 64, 4);
const CTL_FX_FILTER: ControlDef = ctl(SoundParam::FxFilter, "Noise Filter", 5, 100, 5);
const CTL_SEED: ControlDef = ctl(SoundParam::Seed, "Seed", 0, 255, 1);
const CTL_SID_WAVE: ControlDef = ctl(SoundParam::SidWaveform, "Waveform", 0, 7, 1);
const CTL_SID_PW: ControlDef = ctl(SoundParam::SidPulseWidth, "Pulse Width", 5, 95, 5);
const CTL_SID_ATTACK: ControlDef = ctl(SoundParam::SidAttack, "Attack", 0, 15, 1);
const CTL_SID_DECAY: ControlDef = ctl(SoundParam::SidDecay, "Decay", 0, 15, 1);
const CTL_SID_SUSTAIN: ControlDef = ctl(SoundParam::SidSustain, "Sustain", 0, 15, 1);
const CTL_SID_RELEASE: ControlDef = ctl(SoundParam::SidRelease, "Release", 0, 15, 1);
const CTL_SID_CUTOFF: ControlDef = ctl(SoundParam::SidCutoff, "Filter Cutoff", 0, 2047, 32);
const CTL_SID_RESONANCE: ControlDef = ctl(SoundParam::SidResonance, "Resonance", 0, 15, 1);
const CTL_SID_FILTER_MODE: ControlDef = ctl(SoundParam::SidFilterMode, "Filter Mode", 0, 4, 1);
const CTL_SID_FENV_AMT: ControlDef = ctl(
    SoundParam::SidFilterEnvAmount,
    "Filter Env Amount",
    -100,
    100,
    5,
);
const CTL_SID_FENV_DECAY: ControlDef =
    ctl(SoundParam::SidFilterEnvDecay, "Filter Env Decay", 0, 255, 5);
const CTL_SID_PWM_RATE: ControlDef = ctl(SoundParam::SidPwmRate, "PWM Rate", 0, 255, 4);
const CTL_SID_PWM_DEPTH: ControlDef = ctl(SoundParam::SidPwmDepth, "PWM Depth", 0, 100, 5);
const CTL_SID_CHIP: ControlDef = ctl(SoundParam::SidChip, "Chip / Clock", 0, 3, 1);
const CTL_SID_RING: ControlDef = ctl(SoundParam::SidRingMod, "Ring Mod", 0, 1, 1);
const CTL_SID_SYNC: ControlDef = ctl(SoundParam::SidSync, "Sync", 0, 1, 1);
const CTL_SID_MOD_PITCH: ControlDef = ctl(SoundParam::SidModPitch, "Mod Pitch", -48, 48, 1);

static SYNTH_LOOP_CONTROLS: [ControlDef; 5] = [
    CTL_WAVEFORM,
    CTL_LOOP,
    CTL_BRIGHTNESS,
    CTL_PULSE_WIDTH,
    CTL_SUB_MIX,
];

static SYNTH_ONESHOT_CONTROLS: [ControlDef; 11] = [
    CTL_WAVEFORM,
    CTL_LOOP,
    CTL_BRIGHTNESS,
    CTL_PULSE_WIDTH,
    CTL_SUB_MIX,
    CTL_PITCH_START,
    CTL_PITCH_END,
    CTL_PITCH_TIME,
    CTL_ATTACK,
    CTL_DECAY,
    CTL_SYNTH_LEN,
];

static DRUM_CONTROLS: [ControlDef; 10] = [
    CTL_DRUM_PS,
    CTL_DRUM_PE,
    CTL_DRUM_PD,
    CTL_DRUM_LEN,
    CTL_BODY_DECAY,
    CTL_NOISE_MIX,
    CTL_NOISE_DECAY,
    CTL_NOISE_TONE,
    CTL_CLICK,
    CTL_SEED,
];

static FX_CONTROLS: [ControlDef; 6] = [
    CTL_FX_DURATION,
    CTL_FX_START,
    CTL_FX_END,
    CTL_FX_TONE,
    CTL_FX_FILTER,
    CTL_SEED,
];

static SID_CONTROLS: [ControlDef; 17] = [
    CTL_SID_WAVE,
    CTL_SID_PW,
    CTL_SID_ATTACK,
    CTL_SID_DECAY,
    CTL_SID_SUSTAIN,
    CTL_SID_RELEASE,
    CTL_SID_CUTOFF,
    CTL_SID_RESONANCE,
    CTL_SID_FILTER_MODE,
    CTL_SID_FENV_AMT,
    CTL_SID_FENV_DECAY,
    CTL_SID_RING,
    CTL_SID_SYNC,
    CTL_SID_MOD_PITCH,
    CTL_SID_PWM_RATE,
    CTL_SID_PWM_DEPTH,
    CTL_SID_CHIP,
];

const CTL_ACID_WAVE: ControlDef = ctl(SoundParam::AcidWave, "WAVEFORM", 0, 1, 1);
const CTL_ACID_TUNING: ControlDef = ctl(SoundParam::AcidTuning, "TUNE", -24, 24, 1);
const CTL_ACID_CUTOFF: ControlDef = ctl(SoundParam::AcidCutoff, "CUTOFF", 0, 100, 2);
const CTL_ACID_RESONANCE: ControlDef = ctl(SoundParam::AcidResonance, "RESONANCE", 0, 100, 2);
const CTL_ACID_ENV_MOD: ControlDef = ctl(SoundParam::AcidEnvMod, "ENV MOD", 0, 100, 2);
const CTL_ACID_DECAY: ControlDef = ctl(SoundParam::AcidDecay, "DECAY", 0, 100, 2);
const CTL_ACID_ACCENT: ControlDef = ctl(SoundParam::AcidAccent, "ACCENT", 0, 100, 2);
const CTL_ACID_DRIVE: ControlDef = ctl(SoundParam::AcidDrive, "DRIVE", 0, 100, 2);
const CTL_ACID_PRE_DRIVE: ControlDef = ctl(SoundParam::AcidPreDrive, "PRE DRIVE", 0, 100, 2);
const CTL_ACID_FILTER_ATTACK: ControlDef = ctl(SoundParam::AcidFilterAttack, "FILT ATK", 0, 100, 2);
const CTL_ACID_AMP_DECAY: ControlDef = ctl(SoundParam::AcidAmpDecay, "AMP DECAY", 0, 100, 2);
const CTL_ACID_AMP_RELEASE: ControlDef = ctl(SoundParam::AcidAmpRelease, "AMP REL", 0, 100, 2);
const CTL_ACID_SLIDE_TIME: ControlDef = ctl(SoundParam::AcidSlideTime, "SLIDE", 0, 100, 2);
const CTL_ACID_KEY_TRACK: ControlDef = ctl(SoundParam::AcidKeyTrack, "KEY TRK", 0, 100, 2);
const CTL_ACID_PULSE_WIDTH: ControlDef = ctl(SoundParam::AcidPulseWidth, "PULSE W", 5, 95, 1);
const CTL_ACID_SUB_LEVEL: ControlDef = ctl(SoundParam::AcidSubLevel, "SUB", 0, 100, 2);
const CTL_ACID_ACCENT_DECAY: ControlDef = ctl(SoundParam::AcidAccentDecay, "ACC DECAY", 0, 100, 2);

static ACID_CONTROLS: [ControlDef; 17] = [
    CTL_ACID_WAVE,
    CTL_ACID_TUNING,
    CTL_ACID_CUTOFF,
    CTL_ACID_RESONANCE,
    CTL_ACID_ENV_MOD,
    CTL_ACID_DECAY,
    CTL_ACID_ACCENT,
    CTL_ACID_DRIVE,
    CTL_ACID_PRE_DRIVE,
    CTL_ACID_FILTER_ATTACK,
    CTL_ACID_AMP_DECAY,
    CTL_ACID_AMP_RELEASE,
    CTL_ACID_SLIDE_TIME,
    CTL_ACID_KEY_TRACK,
    CTL_ACID_PULSE_WIDTH,
    CTL_ACID_SUB_LEVEL,
    CTL_ACID_ACCENT_DECAY,
];

pub fn param_def(param: SoundParam) -> ControlDef {
    match param {
        SoundParam::Waveform => CTL_WAVEFORM,
        SoundParam::Loop => CTL_LOOP,
        SoundParam::Brightness => CTL_BRIGHTNESS,
        SoundParam::PulseWidth => CTL_PULSE_WIDTH,
        SoundParam::SubMix => CTL_SUB_MIX,
        SoundParam::PitchStart => CTL_PITCH_START,
        SoundParam::PitchEnd => CTL_PITCH_END,
        SoundParam::PitchTime => CTL_PITCH_TIME,
        SoundParam::Attack => CTL_ATTACK,
        SoundParam::Decay => CTL_DECAY,
        SoundParam::SynthLength => CTL_SYNTH_LEN,
        SoundParam::DrumPitchStart => CTL_DRUM_PS,
        SoundParam::DrumPitchEnd => CTL_DRUM_PE,
        SoundParam::DrumPitchDecay => CTL_DRUM_PD,
        SoundParam::DrumLength => CTL_DRUM_LEN,
        SoundParam::BodyDecay => CTL_BODY_DECAY,
        SoundParam::NoiseMix => CTL_NOISE_MIX,
        SoundParam::NoiseDecay => CTL_NOISE_DECAY,
        SoundParam::NoiseTone => CTL_NOISE_TONE,
        SoundParam::Click => CTL_CLICK,
        SoundParam::FxDuration => CTL_FX_DURATION,
        SoundParam::FxStart => CTL_FX_START,
        SoundParam::FxEnd => CTL_FX_END,
        SoundParam::FxToneMix => CTL_FX_TONE,
        SoundParam::FxFilter => CTL_FX_FILTER,
        SoundParam::Seed => CTL_SEED,
        SoundParam::SidWaveform => CTL_SID_WAVE,
        SoundParam::SidPulseWidth => CTL_SID_PW,
        SoundParam::SidAttack => CTL_SID_ATTACK,
        SoundParam::SidDecay => CTL_SID_DECAY,
        SoundParam::SidSustain => CTL_SID_SUSTAIN,
        SoundParam::SidRelease => CTL_SID_RELEASE,
        SoundParam::SidCutoff => CTL_SID_CUTOFF,
        SoundParam::SidResonance => CTL_SID_RESONANCE,
        SoundParam::SidFilterMode => CTL_SID_FILTER_MODE,
        SoundParam::SidFilterEnvAmount => CTL_SID_FENV_AMT,
        SoundParam::SidFilterEnvDecay => CTL_SID_FENV_DECAY,
        SoundParam::SidPwmRate => CTL_SID_PWM_RATE,
        SoundParam::SidPwmDepth => CTL_SID_PWM_DEPTH,
        SoundParam::SidChip => CTL_SID_CHIP,
        SoundParam::SidRingMod => CTL_SID_RING,
        SoundParam::SidSync => CTL_SID_SYNC,
        SoundParam::SidModPitch => CTL_SID_MOD_PITCH,
        SoundParam::AcidWave => CTL_ACID_WAVE,
        SoundParam::AcidTuning => CTL_ACID_TUNING,
        SoundParam::AcidCutoff => CTL_ACID_CUTOFF,
        SoundParam::AcidResonance => CTL_ACID_RESONANCE,
        SoundParam::AcidEnvMod => CTL_ACID_ENV_MOD,
        SoundParam::AcidDecay => CTL_ACID_DECAY,
        SoundParam::AcidAccent => CTL_ACID_ACCENT,
        SoundParam::AcidDrive => CTL_ACID_DRIVE,
        SoundParam::AcidPreDrive => CTL_ACID_PRE_DRIVE,
        SoundParam::AcidFilterAttack => CTL_ACID_FILTER_ATTACK,
        SoundParam::AcidAmpDecay => CTL_ACID_AMP_DECAY,
        SoundParam::AcidAmpRelease => CTL_ACID_AMP_RELEASE,
        SoundParam::AcidSlideTime => CTL_ACID_SLIDE_TIME,
        SoundParam::AcidKeyTrack => CTL_ACID_KEY_TRACK,
        SoundParam::AcidPulseWidth => CTL_ACID_PULSE_WIDTH,
        SoundParam::AcidSubLevel => CTL_ACID_SUB_LEVEL,
        SoundParam::AcidAccentDecay => CTL_ACID_ACCENT_DECAY,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SoundParams {
    pub model: SoundModel,
    // Synth
    pub waveform: u8,
    pub looped: bool,
    pub brightness: u8,
    pub pulse_width: u8,
    pub sub_mix: u8,
    pub pitch_start: i8,
    pub pitch_end: i8,
    pub pitch_time_ms: u16,
    pub attack_ms: u16,
    pub decay_pct: u8,
    pub synth_length_ms: u16,
    // Drum
    pub drum_pitch_start: u16,
    pub drum_pitch_end: u16,
    pub drum_pitch_decay: u16,
    pub drum_length_ms: u16,
    pub drum_body_decay: u16,
    pub noise_mix: u8,
    pub noise_decay: u16,
    pub noise_tone: u8,
    pub click: u8,
    // FX
    pub fx_duration_ms: u16,
    pub fx_start_hz: u16,
    pub fx_end_hz: u16,
    pub fx_tone_mix: u8,
    pub fx_filter: u8,
    // Shared random seed
    pub seed: u16,
    // ChipTune / SID voice patch
    pub sid: SidPatch,
    // Loom303 diode-ladder acid bass patch
    pub acid: AcidPatch,
}

impl SoundParams {
    pub fn defaults(model: SoundModel) -> Self {
        Self {
            model,
            waveform: WAVE_SAW,
            looped: true,
            brightness: 8,
            pulse_width: 50,
            sub_mix: 0,
            pitch_start: 0,
            pitch_end: 0,
            pitch_time_ms: 100,
            attack_ms: 0,
            decay_pct: 90,
            synth_length_ms: 400,
            drum_pitch_start: 180,
            drum_pitch_end: 55,
            drum_pitch_decay: 120,
            drum_length_ms: 300,
            drum_body_decay: 180,
            noise_mix: 20,
            noise_decay: 80,
            noise_tone: 70,
            click: 10,
            fx_duration_ms: 700,
            fx_start_hz: 160,
            fx_end_hz: 1200,
            fx_tone_mix: 32,
            fx_filter: 70,
            seed: 1,
            sid: SidPatch::default(),
            acid: AcidPatch::default(),
        }
    }

    pub fn controls(&self) -> &'static [ControlDef] {
        match self.model {
            SoundModel::Synth if self.looped => &SYNTH_LOOP_CONTROLS,
            SoundModel::Synth => &SYNTH_ONESHOT_CONTROLS,
            SoundModel::Drum => &DRUM_CONTROLS,
            SoundModel::Fx => &FX_CONTROLS,
            SoundModel::Sid => &SID_CONTROLS,
            SoundModel::Acid => &ACID_CONTROLS,
        }
    }

    pub fn get_param(&self, param: SoundParam) -> i32 {
        match param {
            SoundParam::Waveform => self.waveform as i32,
            SoundParam::Loop => self.looped as i32,
            SoundParam::Brightness => self.brightness as i32,
            SoundParam::PulseWidth => self.pulse_width as i32,
            SoundParam::SubMix => self.sub_mix as i32,
            SoundParam::PitchStart => self.pitch_start as i32,
            SoundParam::PitchEnd => self.pitch_end as i32,
            SoundParam::PitchTime => self.pitch_time_ms as i32,
            SoundParam::Attack => self.attack_ms as i32,
            SoundParam::Decay => self.decay_pct as i32,
            SoundParam::SynthLength => self.synth_length_ms as i32,
            SoundParam::DrumPitchStart => self.drum_pitch_start as i32,
            SoundParam::DrumPitchEnd => self.drum_pitch_end as i32,
            SoundParam::DrumPitchDecay => self.drum_pitch_decay as i32,
            SoundParam::DrumLength => self.drum_length_ms as i32,
            SoundParam::BodyDecay => self.drum_body_decay as i32,
            SoundParam::NoiseMix => self.noise_mix as i32,
            SoundParam::NoiseDecay => self.noise_decay as i32,
            SoundParam::NoiseTone => self.noise_tone as i32,
            SoundParam::Click => self.click as i32,
            SoundParam::FxDuration => self.fx_duration_ms as i32,
            SoundParam::FxStart => self.fx_start_hz as i32,
            SoundParam::FxEnd => self.fx_end_hz as i32,
            SoundParam::FxToneMix => self.fx_tone_mix as i32,
            SoundParam::FxFilter => self.fx_filter as i32,
            SoundParam::Seed => self.seed as i32,
            SoundParam::SidWaveform => self.sid.waveform as i32,
            SoundParam::SidPulseWidth => self.sid.pulse_width as i32,
            SoundParam::SidAttack => self.sid.attack as i32,
            SoundParam::SidDecay => self.sid.decay as i32,
            SoundParam::SidSustain => self.sid.sustain as i32,
            SoundParam::SidRelease => self.sid.release as i32,
            SoundParam::SidCutoff => self.sid.cutoff as i32,
            SoundParam::SidResonance => self.sid.resonance as i32,
            SoundParam::SidFilterMode => self.sid.filter_mode as i32,
            SoundParam::SidFilterEnvAmount => self.sid.filter_env_amount as i32,
            SoundParam::SidFilterEnvDecay => self.sid.filter_env_decay as i32,
            SoundParam::SidPwmRate => self.sid.pwm_rate as i32,
            SoundParam::SidPwmDepth => self.sid.pwm_depth as i32,
            SoundParam::SidChip => ((self.sid.model & 1) | ((self.sid.clock & 1) << 1)) as i32,
            SoundParam::SidRingMod => i32::from(self.sid.ring_mod),
            SoundParam::SidSync => i32::from(self.sid.sync),
            SoundParam::SidModPitch => self.sid.mod_pitch as i32,
            SoundParam::AcidWave => self.acid.waveform as i32,
            SoundParam::AcidTuning => self.acid.tuning as i32,
            SoundParam::AcidCutoff => self.acid.cutoff as i32,
            SoundParam::AcidResonance => self.acid.resonance as i32,
            SoundParam::AcidEnvMod => self.acid.env_mod as i32,
            SoundParam::AcidDecay => self.acid.decay as i32,
            SoundParam::AcidAccent => self.acid.accent as i32,
            SoundParam::AcidDrive => self.acid.drive as i32,
            SoundParam::AcidPreDrive => self.acid.pre_drive as i32,
            SoundParam::AcidFilterAttack => self.acid.filter_attack as i32,
            SoundParam::AcidAmpDecay => self.acid.amp_decay as i32,
            SoundParam::AcidAmpRelease => self.acid.amp_release as i32,
            SoundParam::AcidSlideTime => self.acid.slide_time as i32,
            SoundParam::AcidKeyTrack => self.acid.key_track as i32,
            SoundParam::AcidPulseWidth => self.acid.pulse_width as i32,
            SoundParam::AcidSubLevel => self.acid.sub_level as i32,
            SoundParam::AcidAccentDecay => self.acid.accent_decay as i32,
        }
    }

    pub fn set_param(&mut self, param: SoundParam, value: i32) {
        let def = param_def(param);
        let v = value.clamp(def.min, def.max);
        match param {
            SoundParam::Waveform => self.waveform = v as u8,
            SoundParam::Loop => self.looped = v != 0,
            SoundParam::Brightness => self.brightness = v as u8,
            SoundParam::PulseWidth => self.pulse_width = v as u8,
            SoundParam::SubMix => self.sub_mix = v as u8,
            SoundParam::PitchStart => self.pitch_start = v as i8,
            SoundParam::PitchEnd => self.pitch_end = v as i8,
            SoundParam::PitchTime => self.pitch_time_ms = v as u16,
            SoundParam::Attack => self.attack_ms = v as u16,
            SoundParam::Decay => self.decay_pct = v as u8,
            SoundParam::SynthLength => self.synth_length_ms = v as u16,
            SoundParam::DrumPitchStart => self.drum_pitch_start = v as u16,
            SoundParam::DrumPitchEnd => self.drum_pitch_end = v as u16,
            SoundParam::DrumPitchDecay => self.drum_pitch_decay = v as u16,
            SoundParam::DrumLength => self.drum_length_ms = v as u16,
            SoundParam::BodyDecay => self.drum_body_decay = v as u16,
            SoundParam::NoiseMix => self.noise_mix = v as u8,
            SoundParam::NoiseDecay => self.noise_decay = v as u16,
            SoundParam::NoiseTone => self.noise_tone = v as u8,
            SoundParam::Click => self.click = v as u8,
            SoundParam::FxDuration => self.fx_duration_ms = v as u16,
            SoundParam::FxStart => self.fx_start_hz = v as u16,
            SoundParam::FxEnd => self.fx_end_hz = v as u16,
            SoundParam::FxToneMix => self.fx_tone_mix = v as u8,
            SoundParam::FxFilter => self.fx_filter = v as u8,
            SoundParam::Seed => self.seed = v as u16,
            SoundParam::SidWaveform => self.sid.waveform = v as u8,
            SoundParam::SidPulseWidth => self.sid.pulse_width = v as u8,
            SoundParam::SidAttack => self.sid.attack = v as u8,
            SoundParam::SidDecay => self.sid.decay = v as u8,
            SoundParam::SidSustain => self.sid.sustain = v as u8,
            SoundParam::SidRelease => self.sid.release = v as u8,
            SoundParam::SidCutoff => self.sid.cutoff = v as u16,
            SoundParam::SidResonance => self.sid.resonance = v as u8,
            SoundParam::SidFilterMode => self.sid.filter_mode = v as u8,
            SoundParam::SidFilterEnvAmount => self.sid.filter_env_amount = v as i16,
            SoundParam::SidFilterEnvDecay => self.sid.filter_env_decay = v as u8,
            SoundParam::SidPwmRate => self.sid.pwm_rate = v as u8,
            SoundParam::SidPwmDepth => self.sid.pwm_depth = v as u8,
            SoundParam::SidChip => {
                self.sid.model = (v & 1) as u8;
                self.sid.clock = ((v >> 1) & 1) as u8;
            }
            SoundParam::SidRingMod => self.sid.ring_mod = v != 0,
            SoundParam::SidSync => self.sid.sync = v != 0,
            SoundParam::SidModPitch => self.sid.mod_pitch = v as i8,
            SoundParam::AcidWave => self.acid.waveform = v as u8,
            SoundParam::AcidTuning => self.acid.tuning = v as i8,
            SoundParam::AcidCutoff => self.acid.cutoff = v as u8,
            SoundParam::AcidResonance => self.acid.resonance = v as u8,
            SoundParam::AcidEnvMod => self.acid.env_mod = v as u8,
            SoundParam::AcidDecay => self.acid.decay = v as u8,
            SoundParam::AcidAccent => self.acid.accent = v as u8,
            SoundParam::AcidDrive => self.acid.drive = v as u8,
            SoundParam::AcidPreDrive => self.acid.pre_drive = v as u8,
            SoundParam::AcidFilterAttack => self.acid.filter_attack = v as u8,
            SoundParam::AcidAmpDecay => self.acid.amp_decay = v as u8,
            SoundParam::AcidAmpRelease => self.acid.amp_release = v as u8,
            SoundParam::AcidSlideTime => self.acid.slide_time = v as u8,
            SoundParam::AcidKeyTrack => self.acid.key_track = v as u8,
            SoundParam::AcidPulseWidth => self.acid.pulse_width = v as u8,
            SoundParam::AcidSubLevel => self.acid.sub_level = v as u8,
            SoundParam::AcidAccentDecay => self.acid.accent_decay = v as u8,
        }
    }
}

pub fn waveform_name(value: i32) -> &'static str {
    match value.clamp(0, 4) {
        0 => "SINE",
        1 => "TRIANGLE",
        2 => "SAW",
        3 => "SQUARE",
        _ => "PULSE",
    }
}

fn format_acid_ms(secs: f32) -> String {
    let ms = secs * 1000.0;
    if ms < 10.0 {
        format!("{:.1}ms", ms)
    } else {
        format!("{:.0}ms", ms)
    }
}

pub fn format_param(param: SoundParam, value: i32) -> String {
    match param {
        SoundParam::Waveform => waveform_name(value).to_string(),
        SoundParam::Loop => {
            if value != 0 {
                "ON".to_string()
            } else {
                "OFF".to_string()
            }
        }
        SoundParam::PulseWidth
        | SoundParam::Decay
        | SoundParam::NoiseTone
        | SoundParam::FxFilter => format!("{}%", value),
        SoundParam::PitchStart | SoundParam::PitchEnd => format!("{:+} st", value),
        SoundParam::PitchTime
        | SoundParam::Attack
        | SoundParam::SynthLength
        | SoundParam::DrumPitchDecay
        | SoundParam::DrumLength
        | SoundParam::BodyDecay
        | SoundParam::NoiseDecay
        | SoundParam::FxDuration => format!("{} ms", value),
        SoundParam::DrumPitchStart
        | SoundParam::DrumPitchEnd
        | SoundParam::FxStart
        | SoundParam::FxEnd => {
            format!("{} Hz", value)
        }
        SoundParam::SidWaveform => sid::SID_WAVEFORMS[value.clamp(0, 7) as usize].to_string(),
        SoundParam::SidPulseWidth | SoundParam::SidPwmDepth => format!("{}%", value),
        SoundParam::SidAttack => {
            format!("{:X} {}ms", value, sid::attack_ms(value.clamp(0, 15) as u8))
        }
        SoundParam::SidDecay => {
            format!("{:X} {}ms", value, sid::decay_ms(value.clamp(0, 15) as u8))
        }
        SoundParam::SidSustain => format!("{:X}/15", value),
        SoundParam::SidRelease => format!(
            "{:X} {}ms",
            value,
            sid::release_ms(value.clamp(0, 15) as u8)
        ),
        SoundParam::SidCutoff => format!("{}", value),
        SoundParam::SidResonance => format!("{:X}/15", value),
        SoundParam::SidFilterMode => sid::SID_FILTER_MODES[value.clamp(0, 4) as usize].to_string(),
        SoundParam::SidFilterEnvAmount => format!("{:+}%", value),
        SoundParam::SidFilterEnvDecay => format!("{} fr", value),
        SoundParam::SidPwmRate => {
            if value == 0 {
                "OFF".to_string()
            } else {
                format!("{}", value)
            }
        }
        SoundParam::SidChip => sid::SID_CHIPS[value.clamp(0, 3) as usize].to_string(),
        SoundParam::SidRingMod | SoundParam::SidSync => {
            if value != 0 {
                "ON".to_string()
            } else {
                "OFF".to_string()
            }
        }
        SoundParam::SidModPitch => format!("{:+} st", value),
        SoundParam::AcidWave => acid::ACID_WAVEFORMS[value.clamp(0, 1) as usize].to_string(),
        SoundParam::AcidTuning => format!("{:+} st", value),
        SoundParam::AcidCutoff
        | SoundParam::AcidResonance
        | SoundParam::AcidEnvMod
        | SoundParam::AcidDecay
        | SoundParam::AcidAccent
        | SoundParam::AcidDrive
        | SoundParam::AcidPreDrive
        | SoundParam::AcidKeyTrack
        | SoundParam::AcidPulseWidth
        | SoundParam::AcidSubLevel => format!("{}%", value),
        SoundParam::AcidFilterAttack => {
            format_acid_ms(acid::filter_attack_secs(value.clamp(0, 100) as u8))
        }
        SoundParam::AcidAmpDecay => match acid::amp_decay_secs(value.clamp(0, 100) as u8) {
            Some(secs) => format_acid_ms(secs),
            None => "HOLD".to_string(),
        },
        SoundParam::AcidAmpRelease => {
            format_acid_ms(acid::amp_release_secs(value.clamp(0, 100) as u8))
        }
        SoundParam::AcidSlideTime => {
            format_acid_ms(acid::slide_time_secs(value.clamp(0, 100) as u8))
        }
        SoundParam::AcidAccentDecay => {
            format_acid_ms(acid::accent_decay_secs(value.clamp(0, 100) as u8))
        }
        _ => format!("{}", value),
    }
}

#[derive(Clone, Copy)]
pub struct PresetInfo {
    pub name: &'static str,
    pub model: SoundModel,
}

mod presets;
pub use presets::{preset_count, preset_info, preset_params, presets_for_model, PRESET_META};

/// Section heading used to group controls in the Sound Lab inspector.
pub fn control_group(param: SoundParam) -> &'static str {
    match param {
        SoundParam::Waveform
        | SoundParam::Brightness
        | SoundParam::PulseWidth
        | SoundParam::SubMix => "OSCILLATOR",
        SoundParam::Loop
        | SoundParam::PitchStart
        | SoundParam::PitchEnd
        | SoundParam::PitchTime
        | SoundParam::Attack
        | SoundParam::Decay
        | SoundParam::SynthLength => "AMP / PITCH",
        SoundParam::DrumPitchStart
        | SoundParam::DrumPitchEnd
        | SoundParam::DrumPitchDecay
        | SoundParam::DrumLength => "PITCH / LENGTH",
        SoundParam::BodyDecay => "BODY",
        SoundParam::NoiseMix | SoundParam::NoiseDecay | SoundParam::NoiseTone => "NOISE",
        SoundParam::Click | SoundParam::Seed => "CHARACTER",
        SoundParam::FxDuration
        | SoundParam::FxStart
        | SoundParam::FxEnd
        | SoundParam::FxToneMix
        | SoundParam::FxFilter => "SWEEP",
        SoundParam::SidWaveform | SoundParam::SidPulseWidth => "VOICE",
        SoundParam::SidAttack
        | SoundParam::SidDecay
        | SoundParam::SidSustain
        | SoundParam::SidRelease => "ADSR",
        SoundParam::SidCutoff
        | SoundParam::SidResonance
        | SoundParam::SidFilterMode
        | SoundParam::SidFilterEnvAmount
        | SoundParam::SidFilterEnvDecay => "FILTER",
        SoundParam::SidRingMod
        | SoundParam::SidSync
        | SoundParam::SidModPitch
        | SoundParam::SidPwmRate
        | SoundParam::SidPwmDepth => "MODULATION",
        SoundParam::SidChip => "CHIP / CLOCK",
        SoundParam::AcidWave
        | SoundParam::AcidTuning
        | SoundParam::AcidPulseWidth
        | SoundParam::AcidSubLevel => "OSCILLATOR",
        SoundParam::AcidCutoff
        | SoundParam::AcidResonance
        | SoundParam::AcidEnvMod
        | SoundParam::AcidDecay
        | SoundParam::AcidFilterAttack
        | SoundParam::AcidKeyTrack => "DIODE FILTER",
        SoundParam::AcidAmpDecay | SoundParam::AcidAmpRelease => "AMP ENVELOPE",
        SoundParam::AcidAccent | SoundParam::AcidDrive | SoundParam::AcidPreDrive => "ACID DRIVE",
        SoundParam::AcidSlideTime | SoundParam::AcidAccentDecay => "PERFORMANCE",
    }
}

fn rng(state: &mut u32) -> f32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    (x as i32 as f32) / (i32::MAX as f32)
}

fn normalize(data: &mut [f32], target_peak: f32) {
    let mut peak = 0.0f32;
    for &v in data.iter() {
        if v.is_finite() {
            peak = peak.max(v.abs());
        } else {
            peak = 1.0;
        }
    }
    if peak > 1e-6 {
        let scale = target_peak / peak;
        for v in data.iter_mut() {
            if v.is_finite() {
                *v = (*v * scale).clamp(-1.0, 1.0);
            } else {
                *v = 0.0;
            }
        }
    }
}

fn fade_tail(data: &mut [f32], frames: usize) {
    let n = data.len();
    let frames = frames.min(n);
    if frames == 0 {
        return;
    }
    for i in 0..frames {
        let idx = n - frames + i;
        data[idx] *= (frames - 1 - i) as f32 / frames as f32;
    }
}

fn saw(phase: f32, harmonics: usize) -> f32 {
    let h = harmonics.clamp(1, 32);
    let mut s = 0.0f32;
    for k in 1..=h {
        s += (phase * k as f32).sin() / k as f32;
    }
    s * 0.55
}

fn square(phase: f32, harmonics: usize) -> f32 {
    let h = harmonics.clamp(1, 32);
    let mut s = 0.0f32;
    let mut k = 1usize;
    while k <= h {
        s += (phase * k as f32).sin() / k as f32;
        k += 2;
    }
    s * 0.8
}

fn triangle(phase: f32, harmonics: usize) -> f32 {
    let h = harmonics.clamp(1, 32);
    let mut s = 0.0f32;
    let mut k = 1usize;
    let mut sign = 1.0f32;
    while k <= h {
        let kf = k as f32;
        s += sign * (phase * kf).sin() / (kf * kf);
        sign = -sign;
        k += 2;
    }
    s * 0.9
}

fn wave_value(waveform: u8, phase: f32, brightness: u8, pulse_width: u8) -> f32 {
    match waveform {
        WAVE_SINE => phase.sin(),
        WAVE_TRIANGLE => triangle(phase, brightness as usize),
        WAVE_SAW => saw(phase, brightness as usize),
        WAVE_SQUARE => square(phase, brightness as usize),
        _ => {
            // Band-limited, DC-free pulse wave via additive Fourier series
            // (respects `brightness` harmonic cap just like saw/square/triangle).
            let duty = pulse_width.clamp(5, 95) as f32 / 100.0;
            let h = (brightness as usize).clamp(1, 32);
            let mut s = 0.0f32;
            for k in 1..=h {
                let kf = k as f32;
                let amp = (std::f32::consts::PI * kf * duty).sin() / kf;
                s += amp * (kf * (phase - std::f32::consts::PI * duty)).cos();
            }
            s * 0.9
        }
    }
}

fn synth_looped(p: &SoundParams) -> Vec<f32> {
    let frames = 64usize;
    let mut data = Vec::with_capacity(frames);
    for i in 0..frames {
        let phase = TAU * 2.0 * i as f32 / frames as f32;
        let w = wave_value(p.waveform, phase, p.brightness, p.pulse_width);
        let sub = (phase * 0.5).sin() * (p.sub_mix as f32 / 64.0) * 0.8;
        data.push(w + sub);
    }
    normalize(&mut data, 0.92);
    data
}

fn synth_oneshot(p: &SoundParams) -> Vec<f32> {
    let ms = p.synth_length_ms.clamp(40, 2000) as f32;
    let frames = ((ms * SR / 1000.0) as usize).max(32);
    let mut data = Vec::with_capacity(frames);
    let mut phase = 0.0f32;
    let pitch_start = p.pitch_start as f32;
    let pitch_end = p.pitch_end as f32;
    let pitch_time = p.pitch_time_ms.max(1) as f32;
    let attack = p.attack_ms as f32;
    let decay = p.decay_pct as f32 / 100.0;
    for i in 0..frames {
        let t = i as f32 / frames as f32;
        let t_ms = t * ms;
        let offset = if (pitch_start - pitch_end).abs() > 0.01 {
            let k = (-t_ms / pitch_time).exp();
            pitch_end + (pitch_start - pitch_end) * k
        } else {
            pitch_end
        };
        let freq = 261.63 * 2f32.powf(offset / 12.0);
        phase += TAU * freq / SR;
        let w = wave_value(p.waveform, phase, p.brightness, p.pulse_width);
        let sub = (phase * 0.5).sin() * (p.sub_mix as f32 / 64.0) * 0.8;
        let attack_gain = if attack <= 0.0 {
            1.0
        } else {
            (t_ms / attack).min(1.0)
        };
        let decay_gain = (1.0 - decay * t).max(0.0);
        data.push((w + sub) * attack_gain * decay_gain);
    }
    fade_tail(&mut data, (SR * 0.004) as usize);
    normalize(&mut data, 0.93);
    data
}

fn drum_oneshot(p: &SoundParams) -> Vec<f32> {
    let ms = p.drum_length_ms.clamp(30, 1500) as f32;
    let frames = ((ms * SR / 1000.0) as usize).max(32);
    let mut data = Vec::with_capacity(frames);
    let mut phase = 0.0f32;
    let mut r = (p.seed as u32).wrapping_mul(0x9E37_79B1) ^ 0xA341_316C | 1;
    let mut hp_prev = 0.0f32;
    let pitch_start = p.drum_pitch_start.max(1) as f32;
    let pitch_end = p.drum_pitch_end.max(1) as f32;
    let pitch_decay = p.drum_pitch_decay.max(1) as f32;
    let body_decay = p.drum_body_decay.max(1) as f32;
    let noise_mix = p.noise_mix as f32 / 64.0;
    let noise_decay = p.noise_decay.max(1) as f32;
    let hp_coef = (p.noise_tone as f32 / 100.0) * 0.92;
    let click = p.click as f32 / 64.0;
    for i in 0..frames {
        let t_ms = i as f32 * 1000.0 / SR;
        let freq = pitch_end + (pitch_start - pitch_end) * (-t_ms / pitch_decay).exp();
        phase += TAU * freq / SR;
        let body = phase.sin() * (-t_ms / body_decay).exp();
        let noise = rng(&mut r);
        let hp = noise - hp_prev * hp_coef;
        hp_prev = noise;
        let noise_sig = hp * (-t_ms / noise_decay).exp() * noise_mix * 1.2;
        let click_sig = rng(&mut r) * (-t_ms / 0.8).exp() * click * 0.8;
        let attack = (t_ms / 0.6).min(1.0);
        data.push((body + noise_sig + click_sig) * attack);
    }
    fade_tail(&mut data, (SR * 0.004) as usize);
    normalize(&mut data, 0.93);
    data
}

fn fx_oneshot(p: &SoundParams) -> Vec<f32> {
    let ms = p.fx_duration_ms.clamp(100, 2000) as f32;
    let frames = ((ms * SR / 1000.0) as usize).max(32);
    let mut data = Vec::with_capacity(frames);
    let start = p.fx_start_hz.max(1) as f32;
    let end = p.fx_end_hz.max(1) as f32;
    let rising = end >= start;
    let tone_mix = p.fx_tone_mix as f32 / 64.0;
    let filter_open = p.fx_filter as f32 / 100.0;
    let mut phase = 0.0f32;
    let mut lp = 0.0f32;
    let mut r = (p.seed as u32).wrapping_mul(0x85EB_CA6B) ^ 0xC2B2_AE35 | 1;
    for i in 0..frames {
        let t = i as f32 / frames as f32;
        let freq = start * (end / start).powf(t);
        phase += TAU * freq / SR;
        let noise = rng(&mut r);
        let motion = if rising { t } else { 1.0 - t };
        let coeff = 0.02 + filter_open * 0.4 * motion;
        lp += (noise - lp) * coeff;
        let mixed = phase.sin() * tone_mix + lp * (1.0 - tone_mix) * 1.4;
        let env = if rising {
            t.powf(1.2)
        } else {
            (1.0 - t).powf(1.4)
        };
        let attack = (t / 0.02).min(1.0);
        data.push(mixed * env * attack);
    }
    fade_tail(&mut data, (SR * 0.004) as usize);
    normalize(&mut data, 0.93);
    data
}

/// Generate a playable XM sample from the Sound Lab parameters.
pub fn generate_sound(params: &SoundParams, name: &str) -> Sample {
    let looped = params.model == SoundModel::Synth && params.looped;
    let data = match params.model {
        SoundModel::Synth if params.looped => synth_looped(params),
        SoundModel::Synth => synth_oneshot(params),
        SoundModel::Drum => drum_oneshot(params),
        SoundModel::Fx => fx_oneshot(params),
        SoundModel::Sid => sid::preview_sample(&params.sid, name).data.to_mono_vec(),
        SoundModel::Acid => acid::preview_sample(&params.acid, name).data.to_mono_vec(),
    };
    let len = data.len() as u32;
    Sample {
        name: name.chars().take(22).collect(),
        data: data.into(),
        volume: 56,
        finetune: 0,
        panning: 128,
        rel_note: 0,
        loop_start: 0,
        loop_length: if looped { len } else { 0 },
        loop_type: if looped {
            LoopType::Forward
        } else {
            LoopType::None
        },
        bits: 16,
        generator: Some(Box::new(params.clone())),
    }
}

fn push_synth_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn read_synth_u8(data: &[u8], pos: &mut usize) -> Result<u8> {
    if *pos >= data.len() {
        return format_err("truncated Sound Lab recipe");
    }
    let v = data[*pos];
    *pos += 1;
    Ok(v)
}

fn read_synth_u16(data: &[u8], pos: &mut usize) -> Result<u16> {
    if *pos + 2 > data.len() {
        return format_err("truncated Sound Lab recipe");
    }
    let v = u16::from_le_bytes([data[*pos], data[*pos + 1]]);
    *pos += 2;
    Ok(v)
}

/// Serialize a Sound Lab generator recipe for `.loomtrak` sample metadata.
pub fn encode_sound_params(params: &SoundParams, out: &mut Vec<u8>) {
    let version = if params.model == SoundModel::Acid {
        3
    } else {
        1
    };
    out.push(version); // recipe format version
    out.push(params.model.as_u8());
    out.push(params.waveform);
    out.push(u8::from(params.looped));
    out.push(params.brightness);
    out.push(params.pulse_width);
    out.push(params.sub_mix);
    out.push(params.pitch_start as u8);
    out.push(params.pitch_end as u8);
    push_synth_u16(out, params.pitch_time_ms);
    push_synth_u16(out, params.attack_ms);
    out.push(params.decay_pct);
    push_synth_u16(out, params.synth_length_ms);
    push_synth_u16(out, params.drum_pitch_start);
    push_synth_u16(out, params.drum_pitch_end);
    push_synth_u16(out, params.drum_pitch_decay);
    push_synth_u16(out, params.drum_length_ms);
    push_synth_u16(out, params.drum_body_decay);
    out.push(params.noise_mix);
    push_synth_u16(out, params.noise_decay);
    out.push(params.noise_tone);
    out.push(params.click);
    push_synth_u16(out, params.fx_duration_ms);
    push_synth_u16(out, params.fx_start_hz);
    push_synth_u16(out, params.fx_end_hz);
    out.push(params.fx_tone_mix);
    out.push(params.fx_filter);
    push_synth_u16(out, params.seed);
    crate::sid::encode_patch(&params.sid, out);
    if version >= 2 {
        acid::encode_patch(&params.acid, out);
    }
}

/// Decode a Sound Lab generator recipe written by [`encode_sound_params`].
pub fn decode_sound_params(data: &[u8], pos: &mut usize) -> Result<SoundParams> {
    let version = read_synth_u8(data, pos)?;
    if version != 1 && version != 2 && version != 3 {
        return format_err(format!("unsupported Sound Lab recipe version {version}"));
    }
    let model = SoundModel::from_u8(read_synth_u8(data, pos)?)
        .ok_or_else(|| crate::error::Ft2Error::Format("invalid Sound Lab recipe model".into()))?;
    let waveform = read_synth_u8(data, pos)?;
    let looped = read_synth_u8(data, pos)? != 0;
    let brightness = read_synth_u8(data, pos)?;
    let pulse_width = read_synth_u8(data, pos)?;
    let sub_mix = read_synth_u8(data, pos)?;
    let pitch_start = read_synth_u8(data, pos)? as i8;
    let pitch_end = read_synth_u8(data, pos)? as i8;
    let pitch_time_ms = read_synth_u16(data, pos)?;
    let attack_ms = read_synth_u16(data, pos)?;
    let decay_pct = read_synth_u8(data, pos)?;
    let synth_length_ms = read_synth_u16(data, pos)?;
    let drum_pitch_start = read_synth_u16(data, pos)?;
    let drum_pitch_end = read_synth_u16(data, pos)?;
    let drum_pitch_decay = read_synth_u16(data, pos)?;
    let drum_length_ms = read_synth_u16(data, pos)?;
    let drum_body_decay = read_synth_u16(data, pos)?;
    let noise_mix = read_synth_u8(data, pos)?;
    let noise_decay = read_synth_u16(data, pos)?;
    let noise_tone = read_synth_u8(data, pos)?;
    let click = read_synth_u8(data, pos)?;
    let fx_duration_ms = read_synth_u16(data, pos)?;
    let fx_start_hz = read_synth_u16(data, pos)?;
    let fx_end_hz = read_synth_u16(data, pos)?;
    let fx_tone_mix = read_synth_u8(data, pos)?;
    let fx_filter = read_synth_u8(data, pos)?;
    let seed = read_synth_u16(data, pos)?;
    let sid = crate::sid::decode_patch(data, pos)?;
    let acid = if version >= 3 {
        acid::decode_patch(data, pos)?
    } else if version == 2 {
        acid::decode_patch_legacy(data, pos)?
    } else {
        AcidPatch::default()
    };
    let mut params = SoundParams {
        model,
        waveform,
        looped,
        brightness,
        pulse_width,
        sub_mix,
        pitch_start,
        pitch_end,
        pitch_time_ms,
        attack_ms,
        decay_pct,
        synth_length_ms,
        drum_pitch_start,
        drum_pitch_end,
        drum_pitch_decay,
        drum_length_ms,
        drum_body_decay,
        noise_mix,
        noise_decay,
        noise_tone,
        click,
        fx_duration_ms,
        fx_start_hz,
        fx_end_hz,
        fx_tone_mix,
        fx_filter,
        seed,
        sid,
        acid,
    };
    // Clamp each value to its documented control range so malformed or
    // newer recipes cannot drive generation outside bounds.
    for ctrl in [
        SoundParam::Waveform,
        SoundParam::Loop,
        SoundParam::Brightness,
        SoundParam::PulseWidth,
        SoundParam::SubMix,
        SoundParam::PitchStart,
        SoundParam::PitchEnd,
        SoundParam::PitchTime,
        SoundParam::Attack,
        SoundParam::Decay,
        SoundParam::SynthLength,
        SoundParam::DrumPitchStart,
        SoundParam::DrumPitchEnd,
        SoundParam::DrumPitchDecay,
        SoundParam::DrumLength,
        SoundParam::BodyDecay,
        SoundParam::NoiseMix,
        SoundParam::NoiseDecay,
        SoundParam::NoiseTone,
        SoundParam::Click,
        SoundParam::FxDuration,
        SoundParam::FxStart,
        SoundParam::FxEnd,
        SoundParam::FxToneMix,
        SoundParam::FxFilter,
        SoundParam::Seed,
        SoundParam::SidWaveform,
        SoundParam::SidPulseWidth,
        SoundParam::SidAttack,
        SoundParam::SidDecay,
        SoundParam::SidSustain,
        SoundParam::SidRelease,
        SoundParam::SidCutoff,
        SoundParam::SidResonance,
        SoundParam::SidFilterMode,
        SoundParam::SidFilterEnvAmount,
        SoundParam::SidFilterEnvDecay,
        SoundParam::SidPwmRate,
        SoundParam::SidPwmDepth,
        SoundParam::SidChip,
        SoundParam::SidRingMod,
        SoundParam::SidSync,
        SoundParam::SidModPitch,
    ] {
        let v = params.get_param(ctrl);
        let def = param_def(ctrl);
        if v < def.min || v > def.max {
            params.set_param(ctrl, v);
        }
    }
    Ok(params)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_valid_and_generate_clean_samples() {
        assert!(preset_count() >= 12);
        let mut names = Vec::new();
        for i in 0..preset_count() {
            let info = preset_info(i);
            assert!(
                !names.contains(&info.name),
                "duplicate preset {}",
                info.name
            );
            names.push(info.name);
            let p = preset_params(i);
            assert_eq!(p.model, info.model);
            // Every control value stays within its bounds after setting.
            for c in p.controls() {
                let v = p.get_param(c.param);
                assert!(v >= c.min && v <= c.max, "{} out of range", info.name);
            }
            let s = generate_sound(&p, info.name);
            assert!(!s.data.is_empty());
            assert_eq!(s.name, info.name.chars().take(22).collect::<String>());
            let mut peak = 0.0f32;
            for &v in s.data.raw() {
                assert!(v.is_finite(), "{} non-finite", info.name);
                assert!(v.abs() <= 1.0 + 1e-5, "{} clipping", info.name);
                peak = peak.max(v.abs());
            }
            assert!(peak > 0.5, "{} too quiet", info.name);
            if p.model == SoundModel::Synth && p.looped {
                assert!(s.has_valid_loop(), "{} loop invalid", info.name);
            } else {
                assert_eq!(s.loop_type, LoopType::None);
            }
        }
    }

    #[test]
    fn waveform_controls_and_seed_are_deterministic() {
        let mut p = SoundParams::defaults(SoundModel::Synth);
        p.looped = false;
        p.waveform = WAVE_SQUARE;
        p.brightness = 12;
        p.synth_length_ms = 120;
        let a = generate_sound(&p, "Sq");
        let b = generate_sound(&p, "Sq");
        assert_eq!(a.data, b.data);
        // Every waveform produces a non-silent sample.
        for w in 0..=4u8 {
            p.waveform = w;
            let s = generate_sound(&p, "W");
            assert!(
                s.data.raw().iter().any(|v| v.abs() > 0.05),
                "wave {w} silent"
            );
        }
        // Drum/FX noise is seed-deterministic and varies with seed.
        let mut d1 = SoundParams::defaults(SoundModel::Drum);
        d1.seed = 5;
        let first = generate_sound(&d1, "D").data;
        let again = generate_sound(&d1, "D").data;
        assert_eq!(first, again);
        d1.seed = 6;
        let other = generate_sound(&d1, "D").data;
        assert_ne!(first, other);
        // Looped synth toggling hides envelope-only controls.
        let mut lp = SoundParams::defaults(SoundModel::Synth);
        lp.looped = true;
        assert_eq!(lp.controls().len(), 5);
        lp.set_param(SoundParam::Loop, 0);
        assert_eq!(lp.controls().len(), 11);
    }

    #[test]
    fn loom3_recipe_roundtrips_and_generates_audio() {
        let mut p = SoundParams::defaults(SoundModel::Acid);
        assert_eq!(p.model.label(), "LOOM3");
        assert_eq!(p.model.tab_label(), "LOOM3");
        assert_eq!(p.controls().len(), 17);
        p.set_param(SoundParam::AcidWave, 1);
        p.set_param(SoundParam::AcidTuning, -12);
        p.set_param(SoundParam::AcidCutoff, 45);
        p.set_param(SoundParam::AcidResonance, 88);
        p.set_param(SoundParam::AcidEnvMod, 70);
        p.set_param(SoundParam::AcidDecay, 30);
        p.set_param(SoundParam::AcidAccent, 85);
        p.set_param(SoundParam::AcidDrive, 50);
        p.set_param(SoundParam::AcidPreDrive, 35);
        p.set_param(SoundParam::AcidKeyTrack, 40);
        p.set_param(SoundParam::AcidSubLevel, 60);
        p.set_param(SoundParam::AcidPulseWidth, 30);
        p.set_param(SoundParam::AcidAmpDecay, 70);
        let smp = generate_sound(&p, "Loom3 Test");
        assert!(smp.data.raw().iter().any(|v| v.abs() > 0.05));
        let mut out = Vec::new();
        encode_sound_params(&p, &mut out);
        assert_eq!(out[0], 3);
        let mut pos = 0;
        let decoded = decode_sound_params(&out, &mut pos).unwrap();
        assert_eq!(pos, out.len());
        assert_eq!(decoded, p);
        assert_eq!(format_param(SoundParam::AcidWave, 1), "SQUARE");
        assert_eq!(format_param(SoundParam::AcidTuning, -12), "-12 st");
        assert_eq!(format_param(SoundParam::AcidCutoff, 45), "45%");
    }

    #[test]
    fn sid_recipe_roundtrips_ring_sync_and_mod_pitch() {
        let mut p = SoundParams::defaults(SoundModel::Sid);
        assert_eq!(p.model, SoundModel::Sid);
        assert_eq!(p.controls().len(), 17);
        for param in [
            SoundParam::SidRingMod,
            SoundParam::SidSync,
            SoundParam::SidModPitch,
        ] {
            assert!(p.controls().iter().any(|c| c.param == param), "{param:?}");
        }
        p.set_param(SoundParam::SidRingMod, 1);
        p.set_param(SoundParam::SidSync, 1);
        p.set_param(SoundParam::SidModPitch, -7);
        assert!(p.sid.ring_mod);
        assert!(p.sid.sync);
        assert_eq!(p.sid.mod_pitch, -7);
        assert_eq!(format_param(SoundParam::SidRingMod, 1), "ON");
        assert_eq!(format_param(SoundParam::SidModPitch, 7), "+7 st");
        let sample = generate_sound(&p, "Ring Test");
        assert!(sample.data.raw().iter().any(|v| v.abs() > 0.01));
        let mut out = Vec::new();
        encode_sound_params(&p, &mut out);
        let mut pos = 0;
        let decoded = decode_sound_params(&out, &mut pos).unwrap();
        assert_eq!(pos, out.len());
        assert_eq!(decoded, p);
        p.set_param(SoundParam::SidModPitch, 999);
        assert_eq!(p.sid.mod_pitch, 48);
        p.set_param(SoundParam::SidModPitch, -999);
        assert_eq!(p.sid.mod_pitch, -48);
    }

    #[test]
    fn legacy_loom3_recipe_v2_decodes_with_extended_defaults() {
        let mut p = SoundParams::defaults(SoundModel::Acid);
        p.acid.cutoff = 44;
        p.acid.drive = 61;
        p.acid.key_track = 80;
        p.acid.sub_level = 55;
        let mut out = Vec::new();
        encode_sound_params(&p, &mut out);
        assert_eq!(out[0], 3);
        // Rewrite as a legacy version-2 recipe (8-byte acid patch at the end).
        out[0] = 2;
        out.truncate(out.len() - 9);
        let mut pos = 0;
        let decoded = decode_sound_params(&out, &mut pos).unwrap();
        assert_eq!(pos, out.len());
        assert_eq!(decoded.model, SoundModel::Acid);
        assert_eq!(decoded.acid.cutoff, 44);
        assert_eq!(decoded.acid.drive, 61);
        assert_eq!(decoded.acid.key_track, 0);
        assert_eq!(decoded.acid.sub_level, 0);
        assert_eq!(decoded.acid.filter_attack, 25);
        assert_eq!(decoded.acid.pulse_width, 56);
        // Re-encoding upgrades to version 3 and preserves the decoded state.
        let mut upgraded = Vec::new();
        encode_sound_params(&decoded, &mut upgraded);
        assert_eq!(upgraded[0], 3);
        let mut pos = 0;
        let round = decode_sound_params(&upgraded, &mut pos).unwrap();
        assert_eq!(round, decoded);
    }
}
