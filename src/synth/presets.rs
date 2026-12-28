//! Declarative Sound Lab preset bank.
//!
//! Each entry pairs its display metadata (`name`, `model`) with its
//! parameter overrides in a single table so names, tabs and parameters
//! cannot drift out of sync.

use crate::model::{AcidPatch, SidPatch};

use super::{
    PresetInfo, SoundModel, SoundParams, WAVE_PULSE, WAVE_SAW, WAVE_SINE, WAVE_SQUARE,
    WAVE_TRIANGLE,
};

const fn default_sid() -> SidPatch {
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

const fn default_acid() -> AcidPatch {
    AcidPatch {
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

#[derive(Clone, Copy)]
struct PresetSpec {
    waveform: u8,
    looped: bool,
    brightness: u8,
    pulse_width: u8,
    sub_mix: u8,
    pitch_start: i8,
    pitch_end: i8,
    pitch_time_ms: u16,
    attack_ms: u16,
    decay_pct: u8,
    synth_length_ms: u16,
    drum_pitch_start: u16,
    drum_pitch_end: u16,
    drum_pitch_decay: u16,
    drum_length_ms: u16,
    drum_body_decay: u16,
    noise_mix: u8,
    noise_decay: u16,
    noise_tone: u8,
    click: u8,
    fx_duration_ms: u16,
    fx_start_hz: u16,
    fx_end_hz: u16,
    fx_tone_mix: u8,
    fx_filter: u8,
    seed: u16,
    sid: SidPatch,
    acid: AcidPatch,
}

const BASE: PresetSpec = PresetSpec {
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
    sid: default_sid(),
    acid: default_acid(),
};

struct PresetEntry {
    info: PresetInfo,
    spec: PresetSpec,
}

const PRESET_TABLE: &[PresetEntry] = &[
    PresetEntry {
        info: PresetInfo {
            name: "Sub Sine",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_SINE,
            brightness: 1,
            sub_mix: 0,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Saw Bass",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_SAW,
            brightness: 8,
            sub_mix: 24,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Pulse Lead",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_PULSE,
            brightness: 10,
            pulse_width: 25,
            sub_mix: 0,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Chip Square",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_SQUARE,
            brightness: 12,
            sub_mix: 8,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Synth Pluck",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_SAW,
            brightness: 6,
            looped: false,
            pitch_start: 0,
            pitch_end: 0,
            pitch_time_ms: 100,
            attack_ms: 0,
            decay_pct: 95,
            synth_length_ms: 350,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Soft Bell",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_TRIANGLE,
            brightness: 5,
            looped: false,
            pitch_start: 0,
            pitch_end: 0,
            attack_ms: 5,
            decay_pct: 85,
            synth_length_ms: 900,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Kick",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 180,
            drum_pitch_end: 55,
            drum_pitch_decay: 120,
            drum_length_ms: 300,
            drum_body_decay: 180,
            noise_mix: 6,
            noise_decay: 20,
            noise_tone: 60,
            click: 22,
            seed: 7,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Snare",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 240,
            drum_pitch_end: 150,
            drum_pitch_decay: 80,
            drum_length_ms: 260,
            drum_body_decay: 120,
            noise_mix: 50,
            noise_decay: 150,
            noise_tone: 85,
            click: 12,
            seed: 11,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Clap",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 320,
            drum_pitch_end: 200,
            drum_pitch_decay: 30,
            drum_length_ms: 300,
            drum_body_decay: 30,
            noise_mix: 64,
            noise_decay: 160,
            noise_tone: 75,
            click: 30,
            seed: 23,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Hat",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 1500,
            drum_pitch_end: 1200,
            drum_pitch_decay: 60,
            drum_length_ms: 90,
            drum_body_decay: 35,
            noise_mix: 64,
            noise_decay: 25,
            noise_tone: 95,
            click: 35,
            seed: 31,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Tom",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 160,
            drum_pitch_end: 90,
            drum_pitch_decay: 180,
            drum_length_ms: 350,
            drum_body_decay: 220,
            noise_mix: 10,
            noise_decay: 40,
            noise_tone: 50,
            click: 8,
            seed: 5,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Riser",
            model: SoundModel::Fx,
        },
        spec: PresetSpec {
            fx_duration_ms: 900,
            fx_start_hz: 160,
            fx_end_hz: 1200,
            fx_tone_mix: 26,
            fx_filter: 80,
            seed: 3,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Downlifter",
            model: SoundModel::Fx,
        },
        spec: PresetSpec {
            fx_duration_ms: 800,
            fx_start_hz: 1000,
            fx_end_hz: 110,
            fx_tone_mix: 22,
            fx_filter: 60,
            seed: 9,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Noise Sweep",
            model: SoundModel::Fx,
        },
        spec: PresetSpec {
            fx_duration_ms: 700,
            fx_start_hz: 60,
            fx_end_hz: 2000,
            fx_tone_mix: 0,
            fx_filter: 90,
            seed: 17,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Laser",
            model: SoundModel::Fx,
        },
        spec: PresetSpec {
            fx_duration_ms: 320,
            fx_start_hz: 1800,
            fx_end_hz: 180,
            fx_tone_mix: 64,
            fx_filter: 20,
            seed: 1,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Bass",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Lead",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Pad",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Arp",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Snare",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Chip Hit",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Warm Pad",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_TRIANGLE,
            brightness: 5,
            pulse_width: 50,
            sub_mix: 32,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Hollow Pad",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_PULSE,
            brightness: 4,
            pulse_width: 55,
            sub_mix: 24,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Acid Bass",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_SAW,
            brightness: 14,
            pulse_width: 15,
            sub_mix: 12,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Organ",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_SQUARE,
            brightness: 7,
            pulse_width: 50,
            sub_mix: 28,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Brass Synth",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_SAW,
            brightness: 12,
            pulse_width: 35,
            sub_mix: 8,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Pluck Square",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_SQUARE,
            brightness: 10,
            pulse_width: 30,
            sub_mix: 8,
            looped: false,
            attack_ms: 0,
            decay_pct: 92,
            synth_length_ms: 260,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Glass Pluck",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_PULSE,
            brightness: 4,
            pulse_width: 60,
            sub_mix: 0,
            looped: false,
            pitch_start: 12,
            pitch_end: 0,
            pitch_time_ms: 60,
            attack_ms: 0,
            decay_pct: 96,
            synth_length_ms: 550,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Deep Triangle",
            model: SoundModel::Synth,
        },
        spec: PresetSpec {
            waveform: WAVE_TRIANGLE,
            brightness: 2,
            pulse_width: 50,
            sub_mix: 48,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Kick Deep",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 140,
            drum_pitch_end: 42,
            drum_pitch_decay: 170,
            drum_length_ms: 380,
            drum_body_decay: 260,
            noise_mix: 4,
            noise_decay: 25,
            noise_tone: 45,
            click: 16,
            seed: 13,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Rimshot",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 420,
            drum_pitch_end: 280,
            drum_pitch_decay: 35,
            drum_length_ms: 140,
            drum_body_decay: 35,
            noise_mix: 40,
            noise_decay: 50,
            noise_tone: 90,
            click: 55,
            seed: 37,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Closed Hat",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 1800,
            drum_pitch_end: 1500,
            drum_pitch_decay: 40,
            drum_length_ms: 65,
            drum_body_decay: 25,
            noise_mix: 64,
            noise_decay: 18,
            noise_tone: 98,
            click: 20,
            seed: 41,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Open Hat",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 1700,
            drum_pitch_end: 1300,
            drum_pitch_decay: 70,
            drum_length_ms: 320,
            drum_body_decay: 90,
            noise_mix: 64,
            noise_decay: 90,
            noise_tone: 92,
            click: 15,
            seed: 43,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Ride",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 1950,
            drum_pitch_end: 1700,
            drum_pitch_decay: 50,
            drum_length_ms: 420,
            drum_body_decay: 120,
            noise_mix: 48,
            noise_decay: 140,
            noise_tone: 99,
            click: 25,
            seed: 47,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Crash",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 1900,
            drum_pitch_end: 1200,
            drum_pitch_decay: 90,
            drum_length_ms: 700,
            drum_body_decay: 180,
            noise_mix: 64,
            noise_decay: 280,
            noise_tone: 94,
            click: 30,
            seed: 53,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Tom High",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 230,
            drum_pitch_end: 140,
            drum_pitch_decay: 130,
            drum_length_ms: 260,
            drum_body_decay: 160,
            noise_mix: 8,
            noise_decay: 30,
            noise_tone: 55,
            click: 10,
            seed: 59,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Clave",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 900,
            drum_pitch_end: 820,
            drum_pitch_decay: 25,
            drum_length_ms: 100,
            drum_body_decay: 30,
            noise_mix: 4,
            noise_decay: 12,
            noise_tone: 85,
            click: 48,
            seed: 61,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Cowbell",
            model: SoundModel::Drum,
        },
        spec: PresetSpec {
            drum_pitch_start: 720,
            drum_pitch_end: 640,
            drum_pitch_decay: 70,
            drum_length_ms: 300,
            drum_body_decay: 120,
            noise_mix: 18,
            noise_decay: 45,
            noise_tone: 68,
            click: 20,
            seed: 67,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Whoosh",
            model: SoundModel::Fx,
        },
        spec: PresetSpec {
            fx_duration_ms: 800,
            fx_start_hz: 120,
            fx_end_hz: 1600,
            fx_tone_mix: 20,
            fx_filter: 55,
            seed: 29,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Reverse Swell",
            model: SoundModel::Fx,
        },
        spec: PresetSpec {
            fx_duration_ms: 1100,
            fx_start_hz: 80,
            fx_end_hz: 2400,
            fx_tone_mix: 48,
            fx_filter: 75,
            seed: 33,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Siren",
            model: SoundModel::Fx,
        },
        spec: PresetSpec {
            fx_duration_ms: 900,
            fx_start_hz: 420,
            fx_end_hz: 840,
            fx_tone_mix: 58,
            fx_filter: 35,
            seed: 39,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Alarm",
            model: SoundModel::Fx,
        },
        spec: PresetSpec {
            fx_duration_ms: 500,
            fx_start_hz: 900,
            fx_end_hz: 600,
            fx_tone_mix: 64,
            fx_filter: 25,
            seed: 43,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Sub Drop",
            model: SoundModel::Fx,
        },
        spec: PresetSpec {
            fx_duration_ms: 650,
            fx_start_hz: 240,
            fx_end_hz: 42,
            fx_tone_mix: 44,
            fx_filter: 20,
            seed: 49,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Radio Static",
            model: SoundModel::Fx,
        },
        spec: PresetSpec {
            fx_duration_ms: 600,
            fx_start_hz: 400,
            fx_end_hz: 2200,
            fx_tone_mix: 10,
            fx_filter: 88,
            seed: 53,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Zap",
            model: SoundModel::Fx,
        },
        spec: PresetSpec {
            fx_duration_ms: 180,
            fx_start_hz: 3200,
            fx_end_hz: 240,
            fx_tone_mix: 56,
            fx_filter: 18,
            seed: 57,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Air Burst",
            model: SoundModel::Fx,
        },
        spec: PresetSpec {
            fx_duration_ms: 450,
            fx_start_hz: 700,
            fx_end_hz: 3600,
            fx_tone_mix: 30,
            fx_filter: 92,
            seed: 63,
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Sub Bass",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Acid Bass",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Pluck",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Brass",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Strings",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Organ",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
                waveform: 4, // PULSE+TRI
                pulse_width: 50,
                attack: 0,
                decay: 0,
                sustain: 15,
                release: 2,
                cutoff: 1700,
                resonance: 0,
                filter_mode: 0, // OFF
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Flute",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Bell",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Chime",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Pulse Bass",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Growl",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Sweep Pad",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Stab",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Ring Lead",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Sync Lead",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Hi-Hat",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Noise Perc",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "SID Chip Drum",
            model: SoundModel::Sid,
        },
        spec: PresetSpec {
            sid: SidPatch {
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
                ..default_sid()
            },
            ..BASE
        },
    },
    // Loom3 diode-ladder acid bass bank (10 presets).
    PresetEntry {
        info: PresetInfo {
            name: "Loom3 Classic",
            model: SoundModel::Acid,
        },
        spec: PresetSpec {
            acid: AcidPatch {
                waveform: 0,
                tuning: 0,
                cutoff: 28,
                resonance: 74,
                env_mod: 72,
                decay: 36,
                accent: 75,
                drive: 28,
                ..default_acid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Loom3 Deep Sub",
            model: SoundModel::Acid,
        },
        spec: PresetSpec {
            acid: AcidPatch {
                waveform: 0,
                tuning: -12,
                cutoff: 18,
                resonance: 52,
                env_mod: 48,
                decay: 52,
                accent: 55,
                drive: 16,
                ..default_acid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Loom3 Square",
            model: SoundModel::Acid,
        },
        spec: PresetSpec {
            acid: AcidPatch {
                waveform: 1,
                tuning: 0,
                cutoff: 30,
                resonance: 70,
                env_mod: 68,
                decay: 32,
                accent: 72,
                drive: 22,
                ..default_acid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Loom3 Scream",
            model: SoundModel::Acid,
        },
        spec: PresetSpec {
            acid: AcidPatch {
                waveform: 0,
                tuning: 0,
                cutoff: 38,
                resonance: 92,
                env_mod: 88,
                decay: 42,
                accent: 90,
                drive: 48,
                ..default_acid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Loom3 Hard Acid",
            model: SoundModel::Acid,
        },
        spec: PresetSpec {
            acid: AcidPatch {
                waveform: 0,
                tuning: 0,
                cutoff: 34,
                resonance: 84,
                env_mod: 82,
                decay: 26,
                accent: 96,
                drive: 82,
                ..default_acid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Loom3 Liquid",
            model: SoundModel::Acid,
        },
        spec: PresetSpec {
            acid: AcidPatch {
                waveform: 1,
                tuning: 0,
                cutoff: 42,
                resonance: 78,
                env_mod: 58,
                decay: 68,
                accent: 60,
                drive: 32,
                ..default_acid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Loom3 Sub Drive",
            model: SoundModel::Acid,
        },
        spec: PresetSpec {
            acid: AcidPatch {
                waveform: 0,
                tuning: 0,
                cutoff: 22,
                resonance: 60,
                env_mod: 55,
                decay: 45,
                accent: 70,
                drive: 55,
                sub_level: 65,
                pre_drive: 55,
                key_track: 30,
                amp_release: 30,
                ..default_acid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Loom3 Slow Sweep",
            model: SoundModel::Acid,
        },
        spec: PresetSpec {
            acid: AcidPatch {
                waveform: 0,
                tuning: 0,
                cutoff: 20,
                resonance: 78,
                env_mod: 90,
                decay: 70,
                accent: 50,
                drive: 24,
                filter_attack: 70,
                amp_release: 35,
                key_track: 20,
                accent_decay: 60,
                pre_drive: 20,
                ..default_acid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Loom3 Rubber Glide",
            model: SoundModel::Acid,
        },
        spec: PresetSpec {
            acid: AcidPatch {
                waveform: 1,
                tuning: 0,
                cutoff: 34,
                resonance: 76,
                env_mod: 62,
                decay: 52,
                accent: 72,
                drive: 30,
                pulse_width: 40,
                sub_level: 18,
                pre_drive: 10,
                slide_time: 65,
                key_track: 45,
                accent_decay: 70,
                amp_decay: 60,
                amp_release: 55,
                ..default_acid()
            },
            ..BASE
        },
    },
    PresetEntry {
        info: PresetInfo {
            name: "Loom3 Bright Pluck",
            model: SoundModel::Acid,
        },
        spec: PresetSpec {
            acid: AcidPatch {
                waveform: 0,
                tuning: 0,
                cutoff: 36,
                resonance: 72,
                env_mod: 85,
                decay: 18,
                accent: 80,
                drive: 38,
                filter_attack: 0,
                amp_decay: 35,
                amp_release: 20,
                slide_time: 35,
                key_track: 65,
                accent_decay: 35,
                pre_drive: 30,
                ..default_acid()
            },
            ..BASE
        },
    },
];

const PRESET_COUNT: usize = 74;

const fn build_preset_meta() -> [PresetInfo; PRESET_COUNT] {
    assert!(PRESET_TABLE.len() == PRESET_COUNT);
    let mut arr = [PresetInfo {
        name: "",
        model: SoundModel::Synth,
    }; PRESET_COUNT];
    let mut i = 0;
    while i < PRESET_COUNT {
        arr[i] = PRESET_TABLE[i].info;
        i += 1;
    }
    arr
}

static PRESET_META_ARRAY: [PresetInfo; PRESET_COUNT] = build_preset_meta();
pub static PRESET_META: &[PresetInfo] = &PRESET_META_ARRAY;

pub fn preset_count() -> usize {
    PRESET_TABLE.len()
}

pub fn preset_info(index: usize) -> PresetInfo {
    PRESET_TABLE[index % PRESET_TABLE.len()].info
}

/// Global preset indices belonging to one Sound Lab engine tab.
pub fn presets_for_model(model: SoundModel) -> Vec<usize> {
    PRESET_TABLE
        .iter()
        .enumerate()
        .filter(|(_, p)| p.info.model == model)
        .map(|(i, _)| i)
        .collect()
}

pub fn preset_params(index: usize) -> SoundParams {
    let entry = &PRESET_TABLE[index % PRESET_TABLE.len()];
    let s = &entry.spec;
    SoundParams {
        model: entry.info.model,
        waveform: s.waveform,
        looped: s.looped,
        brightness: s.brightness,
        pulse_width: s.pulse_width,
        sub_mix: s.sub_mix,
        pitch_start: s.pitch_start,
        pitch_end: s.pitch_end,
        pitch_time_ms: s.pitch_time_ms,
        attack_ms: s.attack_ms,
        decay_pct: s.decay_pct,
        synth_length_ms: s.synth_length_ms,
        drum_pitch_start: s.drum_pitch_start,
        drum_pitch_end: s.drum_pitch_end,
        drum_pitch_decay: s.drum_pitch_decay,
        drum_length_ms: s.drum_length_ms,
        drum_body_decay: s.drum_body_decay,
        noise_mix: s.noise_mix,
        noise_decay: s.noise_decay,
        noise_tone: s.noise_tone,
        click: s.click,
        fx_duration_ms: s.fx_duration_ms,
        fx_start_hz: s.fx_start_hz,
        fx_end_hz: s.fx_end_hz,
        fx_tone_mix: s.fx_tone_mix,
        fx_filter: s.fx_filter,
        seed: s.seed,
        sid: s.sid,
        acid: s.acid,
    }
}
