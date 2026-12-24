//! Offline sample synthesis used by the Sound Lab editor.
//!
//! Sound Lab generates plain mono XM-ready samples from a compact parameter
//! set (Synth oscillator, Drum percussion, or FX sweep). Everything is
//! deterministic for a given seed so presets and random variations are
//! reproducible.

use std::f32::consts::TAU;

use crate::error::{format_err, Result};
use crate::model::{LoopType, Sample, SidPatch, MAX_SAMPLE_FRAMES};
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
}

impl SoundModel {
    pub fn label(self) -> &'static str {
        match self {
            SoundModel::Synth => "SYNTH",
            SoundModel::Drum => "DRUM",
            SoundModel::Fx => "FX",
            SoundModel::Sid => "CHIPTUNE",
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            SoundModel::Synth => 0,
            SoundModel::Drum => 1,
            SoundModel::Fx => 2,
            SoundModel::Sid => 3,
        }
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(SoundModel::Synth),
            1 => Some(SoundModel::Drum),
            2 => Some(SoundModel::Fx),
            3 => Some(SoundModel::Sid),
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
        }
    }

    /// Name used for a fresh INIT draft of this model.
    pub fn init_name(self) -> &'static str {
        match self {
            SoundModel::Synth => "Init Synth",
            SoundModel::Drum => "Init Drum",
            SoundModel::Fx => "Init FX",
            SoundModel::Sid => "Init SID",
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
        }
    }

    pub fn controls(&self) -> &'static [ControlDef] {
        match self.model {
            SoundModel::Synth if self.looped => &SYNTH_LOOP_CONTROLS,
            SoundModel::Synth => &SYNTH_ONESHOT_CONTROLS,
            SoundModel::Drum => &DRUM_CONTROLS,
            SoundModel::Fx => &FX_CONTROLS,
            SoundModel::Sid => &SID_CONTROLS,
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
        _ => format!("{}", value),
    }
}

#[derive(Clone, Copy)]
pub struct PresetInfo {
    pub name: &'static str,
    pub model: SoundModel,
}

pub static PRESET_META: &[PresetInfo] = &[
    PresetInfo {
        name: "Sub Sine",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Saw Bass",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Pulse Lead",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Chip Square",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Synth Pluck",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Soft Bell",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Kick",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Snare",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Clap",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Hat",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Tom",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Riser",
        model: SoundModel::Fx,
    },
    PresetInfo {
        name: "Downlifter",
        model: SoundModel::Fx,
    },
    PresetInfo {
        name: "Noise Sweep",
        model: SoundModel::Fx,
    },
    PresetInfo {
        name: "Laser",
        model: SoundModel::Fx,
    },
    PresetInfo {
        name: "SID Bass",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Lead",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Pad",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Arp",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Snare",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Chip Hit",
        model: SoundModel::Sid,
    },
    // Expanded Synth bank.
    PresetInfo {
        name: "Warm Pad",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Hollow Pad",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Acid Bass",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Organ",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Brass Synth",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Pluck Square",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Glass Pluck",
        model: SoundModel::Synth,
    },
    PresetInfo {
        name: "Deep Triangle",
        model: SoundModel::Synth,
    },
    // Expanded Drum bank.
    PresetInfo {
        name: "Kick Deep",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Rimshot",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Closed Hat",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Open Hat",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Ride",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Crash",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Tom High",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Clave",
        model: SoundModel::Drum,
    },
    PresetInfo {
        name: "Cowbell",
        model: SoundModel::Drum,
    },
    // Expanded FX bank.
    PresetInfo {
        name: "Whoosh",
        model: SoundModel::Fx,
    },
    PresetInfo {
        name: "Reverse Swell",
        model: SoundModel::Fx,
    },
    PresetInfo {
        name: "Siren",
        model: SoundModel::Fx,
    },
    PresetInfo {
        name: "Alarm",
        model: SoundModel::Fx,
    },
    PresetInfo {
        name: "Sub Drop",
        model: SoundModel::Fx,
    },
    PresetInfo {
        name: "Radio Static",
        model: SoundModel::Fx,
    },
    PresetInfo {
        name: "Zap",
        model: SoundModel::Fx,
    },
    PresetInfo {
        name: "Air Burst",
        model: SoundModel::Fx,
    },
    // Expanded ChipTune/SID bank.
    PresetInfo {
        name: "SID Sub Bass",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Acid Bass",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Pluck",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Brass",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Strings",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Organ",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Flute",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Bell",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Chime",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Pulse Bass",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Growl",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Sweep Pad",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Stab",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Ring Lead",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Sync Lead",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Hi-Hat",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Noise Perc",
        model: SoundModel::Sid,
    },
    PresetInfo {
        name: "SID Chip Drum",
        model: SoundModel::Sid,
    },
];

pub fn preset_count() -> usize {
    PRESET_META.len()
}

pub fn preset_info(index: usize) -> PresetInfo {
    PRESET_META[index % PRESET_META.len()]
}

/// Global preset indices belonging to one Sound Lab engine tab.
pub fn presets_for_model(model: SoundModel) -> Vec<usize> {
    PRESET_META
        .iter()
        .enumerate()
        .filter(|(_, info)| info.model == model)
        .map(|(i, _)| i)
        .collect()
}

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
    }
}

pub fn preset_params(index: usize) -> SoundParams {
    let i = index % PRESET_META.len();
    let mut p = SoundParams::defaults(PRESET_META[i].model);
    match i {
        0 => {
            // Sub Sine
            p.waveform = WAVE_SINE;
            p.brightness = 1;
            p.sub_mix = 0;
        }
        1 => {
            // Saw Bass
            p.waveform = WAVE_SAW;
            p.brightness = 8;
            p.sub_mix = 24;
        }
        2 => {
            // Pulse Lead
            p.waveform = WAVE_PULSE;
            p.brightness = 10;
            p.pulse_width = 25;
            p.sub_mix = 0;
        }
        3 => {
            // Chip Square
            p.waveform = WAVE_SQUARE;
            p.brightness = 12;
            p.sub_mix = 8;
        }
        4 => {
            // Synth Pluck
            p.waveform = WAVE_SAW;
            p.brightness = 6;
            p.looped = false;
            p.pitch_start = 0;
            p.pitch_end = 0;
            p.pitch_time_ms = 100;
            p.attack_ms = 0;
            p.decay_pct = 95;
            p.synth_length_ms = 350;
        }
        5 => {
            // Soft Bell
            p.waveform = WAVE_TRIANGLE;
            p.brightness = 5;
            p.looped = false;
            p.pitch_start = 0;
            p.pitch_end = 0;
            p.attack_ms = 5;
            p.decay_pct = 85;
            p.synth_length_ms = 900;
        }
        6 => {
            // Kick
            p.drum_pitch_start = 180;
            p.drum_pitch_end = 55;
            p.drum_pitch_decay = 120;
            p.drum_length_ms = 300;
            p.drum_body_decay = 180;
            p.noise_mix = 6;
            p.noise_decay = 20;
            p.noise_tone = 60;
            p.click = 22;
            p.seed = 7;
        }
        7 => {
            // Snare
            p.drum_pitch_start = 240;
            p.drum_pitch_end = 150;
            p.drum_pitch_decay = 80;
            p.drum_length_ms = 260;
            p.drum_body_decay = 120;
            p.noise_mix = 50;
            p.noise_decay = 150;
            p.noise_tone = 85;
            p.click = 12;
            p.seed = 11;
        }
        8 => {
            // Clap
            p.drum_pitch_start = 320;
            p.drum_pitch_end = 200;
            p.drum_pitch_decay = 30;
            p.drum_length_ms = 300;
            p.drum_body_decay = 30;
            p.noise_mix = 64;
            p.noise_decay = 160;
            p.noise_tone = 75;
            p.click = 30;
            p.seed = 23;
        }
        9 => {
            // Hat
            p.drum_pitch_start = 1500;
            p.drum_pitch_end = 1200;
            p.drum_pitch_decay = 60;
            p.drum_length_ms = 90;
            p.drum_body_decay = 35;
            p.noise_mix = 64;
            p.noise_decay = 25;
            p.noise_tone = 95;
            p.click = 35;
            p.seed = 31;
        }
        10 => {
            // Tom
            p.drum_pitch_start = 160;
            p.drum_pitch_end = 90;
            p.drum_pitch_decay = 180;
            p.drum_length_ms = 350;
            p.drum_body_decay = 220;
            p.noise_mix = 10;
            p.noise_decay = 40;
            p.noise_tone = 50;
            p.click = 8;
            p.seed = 5;
        }
        11 => {
            // Riser
            p.fx_duration_ms = 900;
            p.fx_start_hz = 160;
            p.fx_end_hz = 1200;
            p.fx_tone_mix = 26;
            p.fx_filter = 80;
            p.seed = 3;
        }
        12 => {
            // Downlifter
            p.fx_duration_ms = 800;
            p.fx_start_hz = 1000;
            p.fx_end_hz = 110;
            p.fx_tone_mix = 22;
            p.fx_filter = 60;
            p.seed = 9;
        }
        13 => {
            // Noise Sweep
            p.fx_duration_ms = 700;
            p.fx_start_hz = 60;
            p.fx_end_hz = 2000;
            p.fx_tone_mix = 0;
            p.fx_filter = 90;
            p.seed = 17;
        }
        14 => {
            // Laser
            p.fx_duration_ms = 320;
            p.fx_start_hz = 1800;
            p.fx_end_hz = 180;
            p.fx_tone_mix = 64;
            p.fx_filter = 20;
            p.seed = 1;
        }
        15 => {
            // SID Bass: filtered pulse with fast decay and subtle PWM.
            p.sid = SidPatch {
                waveform: 3, // PULSE
                pulse_width: 40,
                attack: 0,
                decay: 9,
                sustain: 11,
                release: 8,
                cutoff: 980,
                resonance: 5,
                filter_mode: 1, // LOW
                filter_env_amount: 35,
                filter_env_decay: 18,
                pwm_rate: 12,
                pwm_depth: 12,
                ..SidPatch::default()
            };
        }
        16 => {
            // SID Lead: bright pulse with classic PWM sweep and resonant filter.
            p.sid = SidPatch {
                waveform: 3, // PULSE
                pulse_width: 30,
                attack: 0,
                decay: 10,
                sustain: 13,
                release: 9,
                cutoff: 1250,
                resonance: 8,
                filter_mode: 1, // LOW
                filter_env_amount: 45,
                filter_env_decay: 24,
                pwm_rate: 24,
                pwm_depth: 26,
                ..SidPatch::default()
            };
        }
        17 => {
            // SID Pad: warm combined waveform with slow filter sweep.
            p.sid = SidPatch {
                waveform: 4, // PULSE+TRI
                pulse_width: 50,
                attack: 5,
                decay: 10,
                sustain: 14,
                release: 11,
                cutoff: 820,
                resonance: 4,
                filter_mode: 1, // LOW
                filter_env_amount: 55,
                filter_env_decay: 60,
                pwm_rate: 8,
                pwm_depth: 30,
                ..SidPatch::default()
            };
        }
        18 => {
            // SID Arp: snappy pulse with wide PWM for fast arpeggio parts.
            p.sid = SidPatch {
                waveform: 3, // PULSE
                pulse_width: 25,
                attack: 0,
                decay: 8,
                sustain: 12,
                release: 7,
                cutoff: 1450,
                resonance: 7,
                filter_mode: 1, // LOW
                filter_env_amount: 50,
                filter_env_decay: 14,
                pwm_rate: 36,
                pwm_depth: 34,
                ..SidPatch::default()
            };
        }
        19 => {
            // SID Snare: band-passed noise burst.
            p.sid = SidPatch {
                waveform: 7, // NOISE
                pulse_width: 50,
                attack: 0,
                decay: 7,
                sustain: 3,
                release: 7,
                cutoff: 1180,
                resonance: 9,
                filter_mode: 2, // BAND
                filter_env_amount: -35,
                filter_env_decay: 12,
                pwm_rate: 0,
                pwm_depth: 0,
                ..SidPatch::default()
            };
        }
        20 => {
            // SID Chip Hit: resonant high-passed noise hit.
            p.sid = SidPatch {
                waveform: 7, // NOISE
                pulse_width: 50,
                attack: 0,
                decay: 6,
                sustain: 1,
                release: 6,
                cutoff: 700,
                resonance: 12,
                filter_mode: 3, // HIGH
                filter_env_amount: 60,
                filter_env_decay: 10,
                ..SidPatch::default()
            };
        }
        21 => {
            // Warm Pad: soft triangle pad with a rich sub layer.
            p.waveform = WAVE_TRIANGLE;
            p.brightness = 5;
            p.pulse_width = 50;
            p.sub_mix = 32;
        }
        22 => {
            // Hollow Pad: wide pulse with strong sub support.
            p.waveform = WAVE_PULSE;
            p.brightness = 4;
            p.pulse_width = 55;
            p.sub_mix = 24;
        }
        23 => {
            // Acid Bass: bright resonant saw with a narrow pulse edge.
            p.waveform = WAVE_SAW;
            p.brightness = 14;
            p.pulse_width = 15;
            p.sub_mix = 12;
        }
        24 => {
            // Organ: steady square with fuller harmonics.
            p.waveform = WAVE_SQUARE;
            p.brightness = 7;
            p.pulse_width = 50;
            p.sub_mix = 28;
        }
        25 => {
            // Brass Synth: bright saw with a compact pulse component.
            p.waveform = WAVE_SAW;
            p.brightness = 12;
            p.pulse_width = 35;
            p.sub_mix = 8;
        }
        26 => {
            // Pluck Square: short bright one-shot for staccato parts.
            p.waveform = WAVE_SQUARE;
            p.brightness = 10;
            p.pulse_width = 30;
            p.sub_mix = 8;
            p.looped = false;
            p.attack_ms = 0;
            p.decay_pct = 92;
            p.synth_length_ms = 260;
        }
        27 => {
            // Glass Pluck: octave drop one-shot with a glassy pulse.
            p.waveform = WAVE_PULSE;
            p.brightness = 4;
            p.pulse_width = 60;
            p.sub_mix = 0;
            p.looped = false;
            p.pitch_start = 12;
            p.pitch_end = 0;
            p.pitch_time_ms = 60;
            p.attack_ms = 0;
            p.decay_pct = 96;
            p.synth_length_ms = 550;
        }
        28 => {
            // Deep Triangle: pure triangle sub-bass with plenty of body.
            p.waveform = WAVE_TRIANGLE;
            p.brightness = 2;
            p.pulse_width = 50;
            p.sub_mix = 48;
        }
        29 => {
            // Kick Deep: long sub-heavy kick.
            p.drum_pitch_start = 140;
            p.drum_pitch_end = 42;
            p.drum_pitch_decay = 170;
            p.drum_length_ms = 380;
            p.drum_body_decay = 260;
            p.noise_mix = 4;
            p.noise_decay = 25;
            p.noise_tone = 45;
            p.click = 16;
            p.seed = 13;
        }
        30 => {
            // Rimshot: tight woody hit with a bright transient.
            p.drum_pitch_start = 420;
            p.drum_pitch_end = 280;
            p.drum_pitch_decay = 35;
            p.drum_length_ms = 140;
            p.drum_body_decay = 35;
            p.noise_mix = 40;
            p.noise_decay = 50;
            p.noise_tone = 90;
            p.click = 55;
            p.seed = 37;
        }
        31 => {
            // Closed Hat: very short filtered noise tick.
            p.drum_pitch_start = 1800;
            p.drum_pitch_end = 1500;
            p.drum_pitch_decay = 40;
            p.drum_length_ms = 65;
            p.drum_body_decay = 25;
            p.noise_mix = 64;
            p.noise_decay = 18;
            p.noise_tone = 98;
            p.click = 20;
            p.seed = 41;
        }
        32 => {
            // Open Hat: longer sizzling metal wash.
            p.drum_pitch_start = 1700;
            p.drum_pitch_end = 1300;
            p.drum_pitch_decay = 70;
            p.drum_length_ms = 320;
            p.drum_body_decay = 90;
            p.noise_mix = 64;
            p.noise_decay = 90;
            p.noise_tone = 92;
            p.click = 15;
            p.seed = 43;
        }
        33 => {
            // Ride: metallic ping with a ringing tail.
            p.drum_pitch_start = 1950;
            p.drum_pitch_end = 1700;
            p.drum_pitch_decay = 50;
            p.drum_length_ms = 420;
            p.drum_body_decay = 120;
            p.noise_mix = 48;
            p.noise_decay = 140;
            p.noise_tone = 99;
            p.click = 25;
            p.seed = 47;
        }
        34 => {
            // Crash: wide noisy wash with a long decay.
            p.drum_pitch_start = 1900;
            p.drum_pitch_end = 1200;
            p.drum_pitch_decay = 90;
            p.drum_length_ms = 700;
            p.drum_body_decay = 180;
            p.noise_mix = 64;
            p.noise_decay = 280;
            p.noise_tone = 94;
            p.click = 30;
            p.seed = 53;
        }
        35 => {
            // Tom High: shorter, higher second tom.
            p.drum_pitch_start = 230;
            p.drum_pitch_end = 140;
            p.drum_pitch_decay = 130;
            p.drum_length_ms = 260;
            p.drum_body_decay = 160;
            p.noise_mix = 8;
            p.noise_decay = 30;
            p.noise_tone = 55;
            p.click = 10;
            p.seed = 59;
        }
        36 => {
            // Clave: crisp pitched woodblock.
            p.drum_pitch_start = 900;
            p.drum_pitch_end = 820;
            p.drum_pitch_decay = 25;
            p.drum_length_ms = 100;
            p.drum_body_decay = 30;
            p.noise_mix = 4;
            p.noise_decay = 12;
            p.noise_tone = 85;
            p.click = 48;
            p.seed = 61;
        }
        37 => {
            // Cowbell: ringing metallic body.
            p.drum_pitch_start = 720;
            p.drum_pitch_end = 640;
            p.drum_pitch_decay = 70;
            p.drum_length_ms = 300;
            p.drum_body_decay = 120;
            p.noise_mix = 18;
            p.noise_decay = 45;
            p.noise_tone = 68;
            p.click = 20;
            p.seed = 67;
        }
        38 => {
            // Whoosh: rising air sweep.
            p.fx_duration_ms = 800;
            p.fx_start_hz = 120;
            p.fx_end_hz = 1600;
            p.fx_tone_mix = 20;
            p.fx_filter = 55;
            p.seed = 29;
        }
        39 => {
            // Reverse Swell: long rising wash.
            p.fx_duration_ms = 1100;
            p.fx_start_hz = 80;
            p.fx_end_hz = 2400;
            p.fx_tone_mix = 48;
            p.fx_filter = 75;
            p.seed = 33;
        }
        40 => {
            // Siren: oscillating alert sweep.
            p.fx_duration_ms = 900;
            p.fx_start_hz = 420;
            p.fx_end_hz = 840;
            p.fx_tone_mix = 58;
            p.fx_filter = 35;
            p.seed = 39;
        }
        41 => {
            // Alarm: short descending tone burst.
            p.fx_duration_ms = 500;
            p.fx_start_hz = 900;
            p.fx_end_hz = 600;
            p.fx_tone_mix = 64;
            p.fx_filter = 25;
            p.seed = 43;
        }
        42 => {
            // Sub Drop: deep end-of-bar drop.
            p.fx_duration_ms = 650;
            p.fx_start_hz = 240;
            p.fx_end_hz = 42;
            p.fx_tone_mix = 44;
            p.fx_filter = 20;
            p.seed = 49;
        }
        43 => {
            // Radio Static: choked noise sweep.
            p.fx_duration_ms = 600;
            p.fx_start_hz = 400;
            p.fx_end_hz = 2200;
            p.fx_tone_mix = 10;
            p.fx_filter = 88;
            p.seed = 53;
        }
        44 => {
            // Zap: quick high-to-low laser stab.
            p.fx_duration_ms = 180;
            p.fx_start_hz = 3200;
            p.fx_end_hz = 240;
            p.fx_tone_mix = 56;
            p.fx_filter = 18;
            p.seed = 57;
        }
        45 => {
            // Air Burst: wide bright noise burst.
            p.fx_duration_ms = 450;
            p.fx_start_hz = 700;
            p.fx_end_hz = 3600;
            p.fx_tone_mix = 30;
            p.fx_filter = 92;
            p.seed = 63;
        }
        46 => {
            // SID Sub Bass: filtered triangle with a firm sustain.
            p.sid = SidPatch {
                waveform: 0, // TRI
                pulse_width: 50,
                attack: 0,
                decay: 10,
                sustain: 9,
                release: 7,
                cutoff: 520,
                resonance: 2,
                filter_mode: 1, // LOW
                filter_env_amount: 20,
                filter_env_decay: 18,
                ..SidPatch::default()
            };
        }
        47 => {
            // SID Acid Bass: resonant saw with a fast filter envelope.
            p.sid = SidPatch {
                waveform: 1, // SAW
                pulse_width: 50,
                attack: 0,
                decay: 8,
                sustain: 8,
                release: 6,
                cutoff: 620,
                resonance: 13,
                filter_mode: 1, // LOW
                filter_env_amount: 65,
                filter_env_decay: 10,
                ..SidPatch::default()
            };
        }
        48 => {
            // SID Pluck: bright combined waveform with a quick decay.
            p.sid = SidPatch {
                waveform: 2, // SAW+TRI
                pulse_width: 50,
                attack: 0,
                decay: 7,
                sustain: 4,
                release: 8,
                cutoff: 900,
                resonance: 5,
                filter_mode: 1, // LOW
                filter_env_amount: 50,
                filter_env_decay: 10,
                ..SidPatch::default()
            };
        }
        49 => {
            // SID Brass: saw with a gentle attack and filter swell.
            p.sid = SidPatch {
                waveform: 1, // SAW
                pulse_width: 50,
                attack: 3,
                decay: 9,
                sustain: 13,
                release: 9,
                cutoff: 780,
                resonance: 6,
                filter_mode: 1, // LOW
                filter_env_amount: 42,
                filter_env_decay: 20,
                ..SidPatch::default()
            };
        }
        50 => {
            // SID Strings: slow combined waveform with gentle PWM.
            p.sid = SidPatch {
                waveform: 5, // PULSE+SAW
                pulse_width: 50,
                attack: 5,
                decay: 10,
                sustain: 14,
                release: 12,
                cutoff: 1100,
                resonance: 3,
                filter_mode: 1, // LOW
                filter_env_amount: 22,
                filter_env_decay: 45,
                pwm_rate: 14,
                pwm_depth: 24,
                ..SidPatch::default()
            };
        }
        51 => {
            // SID Organ: steady full-sustain combined pulse/triangle.
            p.sid = SidPatch {
                waveform: 4, // PULSE+TRI
                pulse_width: 50,
                attack: 0,
                decay: 0,
                sustain: 15,
                release: 2,
                cutoff: 1700,
                resonance: 0,
                filter_mode: 0, // OFF
                ..SidPatch::default()
            };
        }
        52 => {
            // SID Flute: soft triangle with a breathy filter opening.
            p.sid = SidPatch {
                waveform: 0, // TRI
                pulse_width: 50,
                attack: 4,
                decay: 8,
                sustain: 14,
                release: 10,
                cutoff: 1550,
                resonance: 2,
                filter_mode: 1, // LOW
                filter_env_amount: 15,
                filter_env_decay: 35,
                ..SidPatch::default()
            };
        }
        53 => {
            // SID Bell: glassy combined waveform with a short filter decay.
            p.sid = SidPatch {
                waveform: 2, // SAW+TRI
                pulse_width: 50,
                attack: 0,
                decay: 8,
                sustain: 2,
                release: 9,
                cutoff: 1450,
                resonance: 4,
                filter_mode: 1, // LOW
                filter_env_amount: 50,
                filter_env_decay: 18,
                ..SidPatch::default()
            };
        }
        54 => {
            // SID Chime: delicate pulse/triangle ping.
            p.sid = SidPatch {
                waveform: 4, // PULSE+TRI
                pulse_width: 35,
                attack: 0,
                decay: 7,
                sustain: 1,
                release: 10,
                cutoff: 1750,
                resonance: 3,
                filter_mode: 1, // LOW
                filter_env_amount: 35,
                filter_env_decay: 12,
                ..SidPatch::default()
            };
        }
        55 => {
            // SID Pulse Bass: narrow pulse with subtle PWM and filter bite.
            p.sid = SidPatch {
                waveform: 3, // PULSE
                pulse_width: 20,
                attack: 0,
                decay: 9,
                sustain: 10,
                release: 7,
                cutoff: 740,
                resonance: 7,
                filter_mode: 1, // LOW
                filter_env_amount: 48,
                filter_env_decay: 15,
                pwm_rate: 10,
                pwm_depth: 8,
                ..SidPatch::default()
            };
        }
        56 => {
            // SID Growl: dark resonant combined waveform.
            p.sid = SidPatch {
                waveform: 2, // SAW+TRI
                pulse_width: 50,
                attack: 3,
                decay: 10,
                sustain: 12,
                release: 9,
                cutoff: 540,
                resonance: 12,
                filter_mode: 1, // LOW
                filter_env_amount: 72,
                filter_env_decay: 28,
                ..SidPatch::default()
            };
        }
        57 => {
            // SID Sweep Pad: slow PWM pulse with a long filter sweep.
            p.sid = SidPatch {
                waveform: 3, // PULSE
                pulse_width: 50,
                attack: 4,
                decay: 11,
                sustain: 14,
                release: 13,
                cutoff: 700,
                resonance: 5,
                filter_mode: 1, // LOW
                filter_env_amount: 62,
                filter_env_decay: 90,
                pwm_rate: 6,
                pwm_depth: 42,
                ..SidPatch::default()
            };
        }
        58 => {
            // SID Stab: short punchy pulse chord stab.
            p.sid = SidPatch {
                waveform: 3, // PULSE
                pulse_width: 30,
                attack: 0,
                decay: 6,
                sustain: 3,
                release: 8,
                cutoff: 1500,
                resonance: 6,
                filter_mode: 1, // LOW
                filter_env_amount: 48,
                filter_env_decay: 12,
                pwm_rate: 18,
                pwm_depth: 18,
                ..SidPatch::default()
            };
        }
        59 => {
            // SID Ring Lead: ringing triangle lead.
            p.sid = SidPatch {
                waveform: 0, // TRI
                pulse_width: 50,
                attack: 0,
                decay: 9,
                sustain: 12,
                release: 8,
                cutoff: 1200,
                resonance: 4,
                filter_mode: 1, // LOW
                filter_env_amount: 25,
                filter_env_decay: 22,
                ring_mod: true,
                mod_pitch: 12,
                ..SidPatch::default()
            };
        }
        60 => {
            // SID Sync Lead: hard-synced pulse lead with PWM.
            p.sid = SidPatch {
                waveform: 3, // PULSE
                pulse_width: 35,
                attack: 0,
                decay: 9,
                sustain: 13,
                release: 8,
                cutoff: 1280,
                resonance: 7,
                filter_mode: 1, // LOW
                filter_env_amount: 38,
                filter_env_decay: 20,
                pwm_rate: 22,
                pwm_depth: 20,
                sync: true,
                mod_pitch: 7,
                ..SidPatch::default()
            };
        }
        61 => {
            // SID Hi-Hat: crisp high-passed noise tick.
            p.sid = SidPatch {
                waveform: 7, // NOISE
                pulse_width: 50,
                attack: 0,
                decay: 5,
                sustain: 0,
                release: 4,
                cutoff: 1800,
                resonance: 8,
                filter_mode: 3, // HIGH
                filter_env_amount: 50,
                filter_env_decay: 8,
                ..SidPatch::default()
            };
        }
        62 => {
            // SID Noise Perc: band-passed noise percussion hit.
            p.sid = SidPatch {
                waveform: 7, // NOISE
                pulse_width: 50,
                attack: 0,
                decay: 6,
                sustain: 1,
                release: 5,
                cutoff: 820,
                resonance: 10,
                filter_mode: 2, // BAND
                filter_env_amount: -40,
                filter_env_decay: 10,
                ..SidPatch::default()
            };
        }
        63 => {
            // SID Chip Drum: short filtered triangle thump.
            p.sid = SidPatch {
                waveform: 0, // TRI
                pulse_width: 50,
                attack: 0,
                decay: 5,
                sustain: 0,
                release: 4,
                cutoff: 380,
                resonance: 6,
                filter_mode: 1, // LOW
                filter_env_amount: 60,
                filter_env_decay: 8,
                ..SidPatch::default()
            };
        }
        _ => {
            // Unreachable: PRESET_META is the source of all valid indices.
        }
    }
    p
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
    for i in 0..frames {
        let idx = n - frames + i;
        data[idx] *= i as f32 / frames.max(1) as f32;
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
            let duty = pulse_width.clamp(5, 95) as f32 / 100.0;
            let cyc = (phase / TAU).rem_euclid(1.0);
            if cyc < duty {
                0.7
            } else {
                -0.7
            }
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
    let frames = ((ms * SR / 1000.0) as usize).clamp(32, MAX_SAMPLE_FRAMES);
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
    let frames = ((ms * SR / 1000.0) as usize).clamp(32, MAX_SAMPLE_FRAMES);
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
    let frames = ((ms * SR / 1000.0) as usize).clamp(32, MAX_SAMPLE_FRAMES);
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
        SoundModel::Sid => sid::preview_sample(&params.sid, name).data,
    };
    let len = data.len() as u32;
    Sample {
        name: name.chars().take(22).collect(),
        data,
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
    out.push(1); // recipe format version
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
}

/// Decode a Sound Lab generator recipe written by [`encode_sound_params`].
pub fn decode_sound_params(data: &[u8], pos: &mut usize) -> Result<SoundParams> {
    let version = read_synth_u8(data, pos)?;
    if version != 1 {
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
            for &v in &s.data {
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
            assert!(s.data.iter().any(|v| v.abs() > 0.05), "wave {w} silent");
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
        assert_eq!(p.sid.ring_mod, true);
        assert_eq!(p.sid.sync, true);
        assert_eq!(p.sid.mod_pitch, -7);
        assert_eq!(format_param(SoundParam::SidRingMod, 1), "ON");
        assert_eq!(format_param(SoundParam::SidModPitch, 7), "+7 st");
        let sample = generate_sound(&p, "Ring Test");
        assert!(sample.data.iter().any(|v| v.abs() > 0.01));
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
}
