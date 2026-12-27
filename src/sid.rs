//! Voice-level ChipTune / SID (MOS 6581/8580) support built on the clean-room
//! MIT `sidera` emulator core.
//!
//! Each `SidVoice` is a complete SID signal path (oscillator, ADSR, pulse
//! width, non-linear filter and analogue RC output) used as a regular tracker
//! instrument voice. The same patch is baked into multisamples for XM and
//! MOD exports.

use sidera::high::{midi_freq_reg, ChipClock};
use sidera::registers::*;
use sidera::{ChipModel, Sid, NTSC_CLOCK, PAL_CLOCK};

use crate::error::{format_err, Result};
use crate::model::{Instrument, LoopType, Sample, SidPatch};

/// Waveform names shown in Sound Lab.
pub const SID_WAVEFORMS: [&str; 8] = [
    "TRI",
    "SAW",
    "SAW+TRI",
    "PULSE",
    "PULSE+TRI",
    "PULSE+SAW",
    "ALL",
    "NOISE",
];

/// Chip/clock combinations encoded in [`SidPatch::model`]/`clock`:
/// bit 0 = model (0: 6581, 1: 8580), bit 1 = clock (0: PAL, 1: NTSC).
pub const SID_CHIPS: [&str; 4] = ["6581 PAL", "8580 PAL", "6581 NTSC", "8580 NTSC"];

pub const SID_FILTER_MODES: [&str; 5] = ["OFF", "LOW", "BAND", "HIGH", "NOTCH"];

/// SID attack times in milliseconds (datasheet values; decay/release are ×3).
const ATTACK_MS: [u16; 16] = [
    2, 8, 16, 24, 38, 56, 68, 80, 100, 250, 500, 800, 1000, 3000, 5000, 8000,
];

pub fn attack_ms(nibble: u8) -> u16 {
    ATTACK_MS[(nibble & 0x0F) as usize]
}

pub fn decay_ms(nibble: u8) -> u16 {
    attack_ms(nibble).saturating_mul(3)
}

pub fn release_ms(nibble: u8) -> u16 {
    decay_ms(nibble)
}

pub fn waveform_bits(value: u8) -> u8 {
    match value & 7 {
        0 => CTRL_TRI,
        1 => CTRL_SAW,
        2 => CTRL_TRI | CTRL_SAW,
        3 => CTRL_PULSE,
        4 => CTRL_TRI | CTRL_PULSE,
        5 => CTRL_SAW | CTRL_PULSE,
        6 => CTRL_TRI | CTRL_SAW | CTRL_PULSE,
        _ => CTRL_NOISE,
    }
}

fn chip_model(patch: &SidPatch) -> ChipModel {
    if patch.model & 1 == 1 {
        ChipModel::Mos8580
    } else {
        ChipModel::Mos6581
    }
}

fn chip_clock(patch: &SidPatch) -> u32 {
    if patch.clock & 1 == 1 {
        NTSC_CLOCK
    } else {
        PAL_CLOCK
    }
}

fn clock_enum(patch: &SidPatch) -> ChipClock {
    if patch.clock & 1 == 1 {
        ChipClock::Ntsc
    } else {
        ChipClock::Pal
    }
}

fn filter_mode_bits(mode: u8) -> u8 {
    match mode & 7 {
        1 => 0x10, // low-pass
        2 => 0x20, // band-pass
        3 => 0x40, // high-pass
        4 => 0x50, // notch = LP + HP
        _ => 0x00,
    }
}

fn pulse_width_reg(percent: u8) -> u16 {
    let p = percent.clamp(0, 100) as u32;
    ((p * 4095 + 50) / 100).min(4095) as u16
}

/// Output gain matching a single SID voice to LoomTrak's sample instruments.
const SID_LIVE_GAIN: f32 = 2.5;

/// One live SID voice with optional note-local modulation.
pub struct SidVoice {
    chip: Sid,
    patch: SidPatch,
    clock_hz: u32,
    sample_rate: u32,
    gate_on: bool,
    release_frames: u64,
    frame_period: u32,
    frame_accum: u32,
    pwm_phase: u16,
    filter_env_pos: u16,
    last_freq_reg: u16,
    last_pulse_reg: u16,
    last_cutoff_reg: u16,
    last_mod_freq_reg: u16,
    last_mod_pitch: i8,
    pwm_override: Option<u8>,
    pulse_reg_override: Option<u16>,
    cutoff_override: Option<u16>,
    mod_freq_override: Option<u16>,
    ad_override: Option<u8>,
    sr_override: Option<u8>,
    last_ad: u8,
    last_sr: u8,
    control_override: Option<u8>,
}

fn mod_freq_reg_for(target_reg: u16, semitones: i8) -> u16 {
    if target_reg == 0 {
        return 0;
    }
    let ratio = 2f64.powf(semitones as f64 / 12.0);
    ((target_reg as f64) * ratio).round().clamp(0.0, 65535.0) as u16
}

impl SidVoice {
    pub fn new(patch: SidPatch, note: u8, sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(8000);
        let clock_hz = chip_clock(&patch);
        let mut chip = Sid::new(sample_rate);
        chip.set_model(chip_model(&patch));
        chip.set_chip_clock(clock_hz);

        let note = note.clamp(1, 96);
        let midi = note.saturating_add(11);
        let freq_reg = midi_freq_reg(midi, clock_enum(&patch));
        chip.write_register(V1_FREQ_LO, (freq_reg & 0xFF) as u8);
        chip.write_register(V1_FREQ_HI, (freq_reg >> 8) as u8);
        chip.write_register(
            V1_ATTACK_DECAY,
            ((patch.attack & 0x0F) << 4) | (patch.decay & 0x0F),
        );
        chip.write_register(
            V1_SUSTAIN_RELEASE,
            ((patch.sustain & 0x0F) << 4) | (patch.release & 0x0F),
        );
        let pulse_reg = pulse_width_reg(patch.pulse_width);
        chip.write_register(V1_PULSE_LO, (pulse_reg & 0xFF) as u8);
        chip.write_register(V1_PULSE_HI, ((pulse_reg >> 8) & 0x0F) as u8);
        // Voice 3 is an internal (muted) modulator oscillator; SID voice 1
        // takes its ring-modulation/sync reference from oscillator 3.
        let mod_reg = mod_freq_reg_for(freq_reg, patch.mod_pitch);
        chip.write_register(V3_FREQ_LO, (mod_reg & 0xFF) as u8);
        chip.write_register(V3_FREQ_HI, (mod_reg >> 8) as u8);
        chip.write_register(V3_CONTROL, CTRL_TRI);

        let mut voice = SidVoice {
            chip,
            patch,
            clock_hz,
            sample_rate,
            gate_on: true,
            release_frames: 0,
            frame_period: (sample_rate / if patch.clock & 1 == 1 { 60 } else { 50 }).max(1),
            frame_accum: 0,
            pwm_phase: 0,
            filter_env_pos: 0,
            last_freq_reg: freq_reg,
            last_pulse_reg: pulse_reg,
            last_cutoff_reg: u16::MAX,
            last_mod_freq_reg: mod_reg,
            last_mod_pitch: patch.mod_pitch,
            pwm_override: None,
            pulse_reg_override: None,
            cutoff_override: None,
            mod_freq_override: None,
            ad_override: None,
            sr_override: None,
            last_ad: ((patch.attack & 0x0F) << 4) | (patch.decay & 0x0F),
            last_sr: ((patch.sustain & 0x0F) << 4) | (patch.release & 0x0F),
            control_override: None,
        };
        voice.write_filter(patch.cutoff);
        voice.write_control(CTRL_GATE);
        voice.update_modulation();
        voice
    }

    /// Create a silent, gate-off SID voice whose oscillators/filter can be
    /// clocked through pre-note automation so imported voices that start later
    /// in a song keep the captured phase/state.
    pub fn new_silent(patch: SidPatch, note: u8, sample_rate: u32) -> Self {
        let mut voice = Self::new(patch, note, sample_rate);
        voice.gate_on = false;
        voice.release_frames = 0;
        voice.write_control(0);
        voice
    }

    /// Retrigger this voice with a new note/patch while preserving the chip's
    /// oscillator/filter state (avoids clicks from recreating a fresh SID on
    /// every gate-on or timbre change).
    pub fn retrigger(&mut self, patch: SidPatch, note: u8, sample_rate: u32) {
        let sample_rate = sample_rate.max(8000);
        if self.sample_rate != sample_rate
            || self.patch.model != patch.model
            || self.patch.clock != patch.clock
        {
            *self = SidVoice::new(patch, note, sample_rate);
            return;
        }
        self.patch = patch;
        self.mod_freq_override = None;
        let note = note.clamp(1, 96);
        let midi = note.saturating_add(11);
        let freq_reg = midi_freq_reg(midi, clock_enum(&patch));
        self.set_frequency_reg(freq_reg);
        self.chip.write_register(
            V1_ATTACK_DECAY,
            ((patch.attack & 0x0F) << 4) | (patch.decay & 0x0F),
        );
        self.chip.write_register(
            V1_SUSTAIN_RELEASE,
            ((patch.sustain & 0x0F) << 4) | (patch.release & 0x0F),
        );
        self.last_ad = ((patch.attack & 0x0F) << 4) | (patch.decay & 0x0F);
        self.last_sr = ((patch.sustain & 0x0F) << 4) | (patch.release & 0x0F);
        self.ad_override = None;
        self.sr_override = None;
        self.control_override = None;
        let pulse_reg = pulse_width_reg(patch.pulse_width);
        self.chip
            .write_register(V1_PULSE_LO, (pulse_reg & 0xFF) as u8);
        self.chip
            .write_register(V1_PULSE_HI, ((pulse_reg >> 8) & 0x0F) as u8);
        self.last_pulse_reg = pulse_reg;
        self.pwm_phase = 0;
        self.filter_env_pos = 0;
        self.pwm_override = None;
        self.pulse_reg_override = None;
        self.cutoff_override = None;
        self.write_filter(patch.cutoff);
        let was_gate_on = self.gate_on;
        self.gate_on = true;
        self.release_frames = 0;
        self.frame_accum = 0;
        if was_gate_on {
            // Produce an explicit 1 -> 0 -> 1 gate edge so the SID ADSR restarts.
            self.write_control(0);
        }
        self.write_control(CTRL_GATE);
        self.update_modulation();
    }

    pub fn patch(&self) -> &SidPatch {
        &self.patch
    }

    pub fn gate_on(&self) -> bool {
        self.gate_on
    }

    pub fn set_pwm_override(&mut self, width_pct: Option<u8>) {
        self.pwm_override = width_pct.map(|v| v.min(100));
    }

    pub fn set_cutoff_override(&mut self, cutoff: Option<u16>) {
        self.cutoff_override = cutoff.map(|v| v.min(2047));
    }

    /// Override the pulse width with an exact 12-bit register value (used by
    /// imported SID automation; bypasses percentage quantisation). Applied
    /// immediately so row-accurate PWM lands on the row boundary.
    pub fn set_pulse_reg_override(&mut self, pulse: Option<u16>) {
        let pulse = pulse.map(|v| v.min(0x0FFF));
        if self.pulse_reg_override == pulse {
            return;
        }
        self.pulse_reg_override = pulse;
        if let Some(reg) = pulse {
            if reg != self.last_pulse_reg {
                self.chip.write_register(V1_PULSE_LO, (reg & 0xFF) as u8);
                self.chip
                    .write_register(V1_PULSE_HI, ((reg >> 8) & 0x0F) as u8);
                self.last_pulse_reg = reg;
            }
        }
    }

    /// Set the oscillator frequency from an exact 16-bit SID register value
    /// without resetting oscillator phase or the envelope. When no exact
    /// modulator override is active, the internal modulator oscillator tracks
    /// this pitch through the patch's Mod Pitch offset.
    pub fn set_frequency_reg(&mut self, reg: u16) {
        let freq_changed = reg != self.last_freq_reg;
        if freq_changed {
            self.chip.write_register(V1_FREQ_LO, (reg & 0xFF) as u8);
            self.chip.write_register(V1_FREQ_HI, (reg >> 8) as u8);
            self.last_freq_reg = reg;
        }
        if self.mod_freq_override.is_none()
            && (freq_changed || self.last_mod_pitch != self.patch.mod_pitch)
        {
            let mod_reg = mod_freq_reg_for(self.last_freq_reg, self.patch.mod_pitch);
            self.last_mod_pitch = self.patch.mod_pitch;
            self.write_mod_frequency(mod_reg);
        }
    }

    fn write_mod_frequency(&mut self, reg: u16) {
        if reg != self.last_mod_freq_reg {
            self.chip.write_register(V3_FREQ_LO, (reg & 0xFF) as u8);
            self.chip.write_register(V3_FREQ_HI, (reg >> 8) as u8);
            self.last_mod_freq_reg = reg;
        }
    }

    /// Override the internal modulator oscillator with an exact 16-bit SID
    /// frequency register (used by imported ring-mod/sync automation), or
    /// pass `None` to derive it from the patch's Mod Pitch.
    pub fn set_mod_frequency_override(&mut self, reg: Option<u16>) {
        if self.mod_freq_override == reg {
            return;
        }
        self.mod_freq_override = reg;
        let next = reg.unwrap_or_else(|| {
            self.last_mod_pitch = self.patch.mod_pitch;
            mod_freq_reg_for(self.last_freq_reg, self.patch.mod_pitch)
        });
        self.write_mod_frequency(next);
    }

    /// Override the captured CONTROL register bits (waveform/sync/ring/test,
    /// gate excluded) while preserving the engine's gate state.
    pub fn set_control_override(&mut self, ctrl: Option<u8>) {
        let ctrl = ctrl.map(|v| v & 0xFE);
        if self.control_override == ctrl {
            return;
        }
        self.control_override = ctrl;
        self.write_control(if self.gate_on { CTRL_GATE } else { 0 });
    }

    /// Override exact captured ADSR register bytes (imported SID automation).
    /// Pass `None` to fall back to the patch's ADSR values.
    pub fn set_adsr_override(&mut self, ad: Option<u8>, sr: Option<u8>) {
        self.ad_override = ad;
        self.sr_override = sr;
        let target_ad = ad.unwrap_or(((self.patch.attack & 0x0F) << 4) | (self.patch.decay & 0x0F));
        let target_sr =
            sr.unwrap_or(((self.patch.sustain & 0x0F) << 4) | (self.patch.release & 0x0F));
        if target_ad != self.last_ad {
            self.chip.write_register(V1_ATTACK_DECAY, target_ad);
            self.last_ad = target_ad;
        }
        if target_sr != self.last_sr {
            self.chip.write_register(V1_SUSTAIN_RELEASE, target_sr);
            self.last_sr = target_sr;
        }
    }

    fn write_control(&mut self, extra_bits: u8) {
        let mut ctrl = if let Some(over) = self.control_override {
            over & 0xFE
        } else {
            let mut c = waveform_bits(self.patch.waveform);
            if self.patch.sync {
                c |= CTRL_SYNC;
            }
            if self.patch.ring_mod {
                c |= CTRL_RING;
            }
            c
        };
        ctrl |= extra_bits & 0x0F;
        self.chip.write_register(V1_CONTROL, ctrl);
    }

    fn write_filter(&mut self, cutoff: u16) {
        let cutoff = cutoff.min(2047);
        self.chip.write_register(FC_LO, (cutoff & 0x07) as u8);
        self.chip.write_register(FC_HI, (cutoff >> 3) as u8);
        let mode = filter_mode_bits(self.patch.filter_mode);
        // A voice routed into the filter with no filter mode selected is
        // silenced by the real chip (and by sidera), so only route voice 1
        // when a filter mode is actually active.
        let routing = if mode == 0 { 0x00 } else { 0x01 };
        self.chip
            .write_register(RES_FILT, ((self.patch.resonance & 0x0F) << 4) | routing);
        // Voice 3 is only an internal ring/sync modulator for this voice;
        // keep it muted in the mix. Its oscillator keeps running for ring/sync.
        self.chip.write_register(MODE_VOL, mode | 0x80 | 0x0F);
        self.last_cutoff_reg = cutoff;
    }

    /// Update oscillator pitch from an engine frequency in Hz.
    pub fn set_frequency_hz(&mut self, hz: f64) {
        if !hz.is_finite() || hz <= 0.0 {
            return;
        }
        let reg = (hz * 16_777_216.0 / self.clock_hz as f64)
            .round()
            .clamp(0.0, 65535.0) as u16;
        self.set_frequency_reg(reg);
    }

    /// Release the gate and schedule voice teardown after the SID release time.
    pub fn note_off(&mut self) {
        if !self.gate_on {
            return;
        }
        self.gate_on = false;
        let ctrl = self.chip.control(0) & !CTRL_GATE;
        self.chip.write_register(V1_CONTROL, ctrl);
        let ms = release_ms(self.last_sr & 0x0F) as u64;
        self.release_frames =
            (ms * self.sample_rate as u64 / 1000).max(1) + (self.sample_rate as u64 / 50).max(1);
    }

    pub fn finished(&self) -> bool {
        !self.gate_on && self.release_frames == 0
    }

    fn update_modulation(&mut self) {
        // Filter cutoff envelope: sweep from base + amount to base.
        let base_cutoff = self.cutoff_override.unwrap_or(self.patch.cutoff).min(2047) as i32;
        let mut cutoff = base_cutoff;
        if self.patch.filter_env_amount != 0 && self.patch.filter_env_decay > 0 {
            let pos = self.filter_env_pos.min(self.patch.filter_env_decay as u16) as i32;
            let decay = self.patch.filter_env_decay as i32;
            let env = (decay - pos).max(0) as f32 / decay as f32;
            cutoff += (self.patch.filter_env_amount as f32 / 100.0 * 2047.0 * env).round() as i32;
            if self.filter_env_pos < self.patch.filter_env_decay as u16 {
                self.filter_env_pos = self.filter_env_pos.saturating_add(1);
            }
        }
        let cutoff = cutoff.clamp(0, 2047) as u16;
        if cutoff != self.last_cutoff_reg {
            self.chip.write_register(FC_LO, (cutoff & 0x07) as u8);
            self.chip.write_register(FC_HI, (cutoff >> 3) as u8);
            self.last_cutoff_reg = cutoff;
        }

        // Exact pulse-width register override (SID file import).
        let pulse_reg = if let Some(reg) = self.pulse_reg_override {
            reg.min(0x0FFF)
        } else {
            // Pulse-width LFO (triangle, SID frame rate).
            let base_pw = self.pwm_override.unwrap_or(self.patch.pulse_width) as i32;
            let mut pw = base_pw;
            if self.patch.pwm_depth > 0 && self.patch.pwm_rate > 0 {
                let p = self.pwm_phase % 1024;
                let tri = if p < 512 { p as i32 } else { 1023 - p as i32 } - 256;
                pw += (tri * self.patch.pwm_depth as i32) / 256;
                // Cap step below Nyquist (512 of 1024) so pwm_rate 129..=255
                // never aliases backward.
                let step = (self.patch.pwm_rate as u16).min(127).saturating_mul(4);
                self.pwm_phase = (self.pwm_phase + step) % 1024;
            }
            let pw = pw.clamp(0, 100) as u8;
            pulse_width_reg(pw)
        };
        if pulse_reg != self.last_pulse_reg {
            self.chip
                .write_register(V1_PULSE_LO, (pulse_reg & 0xFF) as u8);
            self.chip
                .write_register(V1_PULSE_HI, ((pulse_reg >> 8) & 0x0F) as u8);
            self.last_pulse_reg = pulse_reg;
        }
    }

    /// Produce one mono output sample in approximately [-1, 1].
    pub fn next_sample(&mut self) -> f32 {
        if self.frame_accum == 0 {
            self.update_modulation();
        }
        self.frame_accum += 1;
        if self.frame_accum >= self.frame_period {
            self.frame_accum = 0;
        }
        let s = (self.chip.clock() as f32 / 32768.0 * SID_LIVE_GAIN).clamp(-1.5, 1.5);
        if !self.gate_on && self.release_frames > 0 {
            self.release_frames -= 1;
        }
        s
    }
}

/// Convert an engine tracker period to a note frequency in Hz.
pub fn period_to_hz(period: i32, linear: bool) -> f64 {
    let p = period.max(1) as f64;
    if linear {
        261.625_565 * 2f64.powf((4608.0 - p) / 768.0)
    } else {
        261.625_565 * 1712.0 / p
    }
}

fn normalize_peak(data: &mut [f32], target: f32) {
    let mut peak = 0.0f32;
    for &v in data.iter() {
        if v.is_finite() {
            peak = peak.max(v.abs());
        }
    }
    if peak > 1e-6 {
        let scale = target / peak;
        for v in data.iter_mut() {
            *v = (*v * scale).clamp(-1.0, 1.0);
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

fn render_voice(
    patch: &SidPatch,
    note: u8,
    sample_rate: u32,
    total_ms: u32,
    gate_ms: u32,
) -> Vec<f32> {
    let frames = ((total_ms as u64 * sample_rate as u64 / 1000) as usize).max(32);
    let gate_frames = ((gate_ms as u64 * sample_rate as u64 / 1000) as usize).min(frames);
    let mut voice = SidVoice::new(*patch, note, sample_rate);
    let mut data = Vec::with_capacity(frames);
    for i in 0..frames {
        if i == gate_frames {
            voice.note_off();
        }
        data.push(voice.next_sample());
    }
    fade_tail(&mut data, (sample_rate as usize / 200).max(8));
    data
}

/// Return the live SID patch stored in a layer recipe (`Sample.generator`
/// with `SoundModel::Sid`), if this sample is a SID layer.
pub fn sample_sid_patch(sample: &Sample) -> Option<SidPatch> {
    sample
        .generator
        .as_deref()
        .filter(|p| p.model == crate::synth::SoundModel::Sid)
        .map(|p| p.sid)
}

/// True if an instrument has a legacy instrument-level SID patch or any
/// layer-format SID recipe.
pub fn has_sid_source(ins: &Instrument) -> bool {
    ins.sid.is_some() || ins.samples.iter().any(|s| sample_sid_patch(s).is_some())
}

/// Short one-shot preview sample for Sound Lab waveform display.
pub fn preview_sample(patch: &SidPatch, name: &str) -> Sample {
    let mut data = render_voice(patch, 49, 44100, 500, 360);
    normalize_peak(&mut data, 0.9);
    Sample {
        name: name.chars().take(22).collect(),
        data: data.into(),
        volume: 56,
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

/// Sample rate used for XM multisample bakes: C-4 playback rate multiplied by
/// 2^(29/12), paired with per-zone relative notes so the tracker reproduces the
/// rendered pitch at 44.46 kHz.
pub const BAKE_SAMPLE_RATE: u32 = 44_653;
pub const BAKE_TOTAL_MS: u32 = 1000;
pub const BAKE_GATE_MS: u32 = 750;

/// Bake a SID patch into 16 multisamples covering all 96 notes (6-note zones).
pub fn bake_multisamples(patch: &SidPatch, name: &str) -> (Vec<Sample>, [u8; 96]) {
    let mut samples = Vec::with_capacity(16);
    let mut map = [0u8; 96];
    let base: String = name.chars().take(16).collect();
    for zone in 0..16usize {
        let root_note = zone * 6 + 3; // 1-based XM note (3..=93)
        let mut data = render_voice(
            patch,
            root_note as u8,
            BAKE_SAMPLE_RATE,
            BAKE_TOTAL_MS,
            BAKE_GATE_MS,
        );
        normalize_peak(&mut data, 0.88);
        samples.push(Sample {
            name: format!("{} Z{:02}", base, zone),
            data: data.into(),
            volume: 64,
            finetune: 0,
            panning: 128,
            rel_note: (78 - root_note as i32) as i8,
            loop_start: 0,
            loop_length: 0,
            loop_type: LoopType::None,
            bits: 16,
            generator: None,
        });
        for note_idx in zone * 6..(zone * 6 + 6).min(96) {
            map[note_idx] = zone as u8;
        }
    }
    (samples, map)
}

/// Bake one C-4 sample at the tracker's base playback rate for MOD export.
pub fn bake_mod_instrument(ins: &Instrument) -> Instrument {
    let Some(patch) = ins.sid else {
        return ins.clone();
    };
    let mut data = render_voice(&patch, 49, 8363, BAKE_TOTAL_MS, BAKE_GATE_MS);
    normalize_peak(&mut data, 0.88);
    let name: String = if ins.name.is_empty() {
        "SID".to_string()
    } else {
        ins.name.chars().take(22).collect()
    };
    Instrument {
        name,
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "SID Bake".into(),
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
        }],
        vol_env: Default::default(),
        pan_env: Default::default(),
        vibrato: Default::default(),
        fadeout: 0,
        sid: None,
    }
}

/// Install a SID patch into an instrument slot, replacing samples/map/envelopes
/// with baked XM multisamples for export/fallback.
/// Install a legacy instrument-level live SID patch without rendering baked
/// multisamples yet. Kept for old projects and the legacy conversion path;
/// SID file import and new layers use SID sample recipes instead.
pub fn install_patch_live(ins: &mut Instrument, patch: SidPatch, preset_name: &str) {
    ins.samples.clear();
    ins.sample_map = [0; 96];
    ins.vol_env = Default::default();
    ins.pan_env = Default::default();
    ins.vibrato = Default::default();
    ins.fadeout = 0;
    ins.sid = Some(patch);
    if ins.name.is_empty() {
        ins.name = preset_name.chars().take(22).collect();
    }
}

/// Ensure an instrument with a live SID patch has baked XM multisamples.
/// Returns true when samples were generated.
pub fn ensure_baked_samples(ins: &mut Instrument) -> bool {
    let Some(patch) = ins.sid else {
        return false;
    };
    if !ins.samples.is_empty() && ins.samples.iter().any(|s| !s.data.is_empty()) {
        return false;
    }
    let name = if ins.name.is_empty() {
        "SID".to_string()
    } else {
        ins.name.clone()
    };
    let (samples, map) = bake_multisamples(&patch, &name);
    ins.samples = samples;
    ins.sample_map = map;
    ins.vol_env = Default::default();
    ins.pan_env = Default::default();
    ins.vibrato = Default::default();
    ins.fadeout = 0;
    true
}

/// Ensure a layer-format SID instrument exports with usable XM samples.
///
/// A single SID layer mapped to every note becomes a full 16-zone multisample
/// bake (matching legacy SID export quality). Mixed instruments keep their
/// layer layout and get a single C-4 bake in place for each SID layer.
pub fn ensure_baked_sid_layers(ins: &mut Instrument) -> bool {
    if ins.sid.is_some() {
        return ensure_baked_samples(ins);
    }
    let sid_indices: Vec<usize> = (0..ins.samples.len())
        .filter(|&i| sample_sid_patch(&ins.samples[i]).is_some())
        .collect();
    if sid_indices.is_empty() {
        return false;
    }
    let mapped: Vec<usize> = ins.sample_map.iter().map(|&i| i as usize).collect();
    let mapped_sid: Vec<usize> = sid_indices
        .iter()
        .copied()
        .filter(|i| mapped.contains(i))
        .collect();
    let any_other_mapped = mapped.iter().any(|i| !sid_indices.contains(i));
    if mapped_sid.len() == 1 && !any_other_mapped && mapped.iter().all(|&i| i == mapped_sid[0]) {
        let patch = sample_sid_patch(&ins.samples[mapped_sid[0]]).unwrap();
        let name = if ins.name.is_empty() {
            "SID".to_string()
        } else {
            ins.name.clone()
        };
        let (samples, map) = bake_multisamples(&patch, &name);
        ins.samples = samples;
        ins.sample_map = map;
        ins.vol_env = Default::default();
        ins.pan_env = Default::default();
        ins.vibrato = Default::default();
        ins.fadeout = 0;
        return true;
    }
    let mut changed = false;
    for i in sid_indices {
        if !mapped.contains(&i) {
            continue;
        }
        let patch = sample_sid_patch(&ins.samples[i]).unwrap();
        let mut data = render_voice(&patch, 49, 8363, BAKE_TOTAL_MS, BAKE_GATE_MS);
        normalize_peak(&mut data, 0.88);
        let sample = &mut ins.samples[i];
        sample.data = data.into();
        sample.name = "SID Bake".into();
        sample.volume = 64;
        sample.finetune = 0;
        sample.rel_note = 0;
        sample.loop_start = 0;
        sample.loop_length = 0;
        sample.loop_type = LoopType::None;
        sample.bits = 16;
        sample.generator = None;
        changed = true;
    }
    changed
}

/// Bake layer-format SID instruments for MOD export. Legacy instrument-level
/// SID patches use the existing single-C-4 [`bake_mod_instrument`] path.
pub fn bake_mod_sid_layers(ins: &mut Instrument) -> bool {
    if ins.sid.is_some() {
        *ins = bake_mod_instrument(ins);
        return true;
    }
    let mut changed = false;
    for i in 0..ins.samples.len() {
        let Some(patch) = sample_sid_patch(&ins.samples[i]) else {
            continue;
        };
        let mut data = render_voice(&patch, 49, 8363, BAKE_TOTAL_MS, BAKE_GATE_MS);
        normalize_peak(&mut data, 0.88);
        let sample = &mut ins.samples[i];
        sample.data = data.into();
        sample.name = "SID Bake".into();
        sample.volume = 64;
        sample.finetune = 0;
        sample.rel_note = 0;
        sample.loop_start = 0;
        sample.loop_length = 0;
        sample.loop_type = LoopType::None;
        sample.bits = 16;
        sample.generator = None;
        changed = true;
    }
    changed
}

pub fn install_patch(ins: &mut Instrument, patch: SidPatch, preset_name: &str) {
    let (samples, map) = bake_multisamples(&patch, preset_name);
    ins.samples = samples;
    ins.sample_map = map;
    ins.vol_env = Default::default();
    ins.pan_env = Default::default();
    ins.vibrato = Default::default();
    ins.fadeout = 0;
    ins.sid = Some(patch);
    if ins.name.is_empty() {
        ins.name = preset_name.chars().take(22).collect();
    }
}

fn push_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn push_i16(out: &mut Vec<u8>, v: i16) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// Serialize one patch to a versioned binary blob (used in `.loomtrak`).
/// Version 2 appends the imported-voice legato flag; version 3 appends
/// ring-modulation, oscillator-sync and modulator-pitch settings. Older blobs
/// are still accepted by [`decode_patch`].
pub fn encode_patch(patch: &SidPatch, out: &mut Vec<u8>) {
    out.push(3);
    out.push(patch.model);
    out.push(patch.clock);
    out.push(patch.waveform);
    out.push(patch.pulse_width);
    out.push(patch.attack);
    out.push(patch.decay);
    out.push(patch.sustain);
    out.push(patch.release);
    push_u16(out, patch.cutoff);
    out.push(patch.resonance);
    out.push(patch.filter_mode);
    push_i16(out, patch.filter_env_amount);
    out.push(patch.filter_env_decay);
    out.push(patch.pwm_rate);
    out.push(patch.pwm_depth);
    out.push(u8::from(patch.legato));
    out.push(u8::from(patch.ring_mod));
    out.push(u8::from(patch.sync));
    out.push(patch.mod_pitch as u8);
}

pub const PATCH_BLOB_LEN: usize = 22;
const PATCH_BLOB_V1_LEN: usize = 18;
const PATCH_BLOB_V2_LEN: usize = 19;

pub fn decode_patch(data: &[u8], pos: &mut usize) -> Result<SidPatch> {
    if *pos >= data.len() {
        return format_err("truncated LoomTrak SID patch");
    }
    let version = data[*pos];
    let len = match version {
        1 => PATCH_BLOB_V1_LEN,
        2 => PATCH_BLOB_V2_LEN,
        3 => PATCH_BLOB_LEN,
        other => return format_err(format!("unsupported LoomTrak SID patch version {other}")),
    };
    if *pos + len > data.len() {
        return format_err("truncated LoomTrak SID patch");
    }
    let b = &data[*pos..*pos + len];
    *pos += len;
    let cutoff = u16::from_le_bytes([b[9], b[10]]);
    let filter_env_amount = i16::from_le_bytes([b[13], b[14]]);
    Ok(SidPatch {
        model: b[1].min(1),
        clock: b[2].min(1),
        waveform: b[3].min(7),
        pulse_width: b[4].clamp(1, 99),
        attack: b[5] & 0x0F,
        decay: b[6] & 0x0F,
        sustain: b[7] & 0x0F,
        release: b[8] & 0x0F,
        cutoff: cutoff.min(2047),
        resonance: b[11] & 0x0F,
        filter_mode: b[12].min(4),
        filter_env_amount: filter_env_amount.clamp(-100, 100),
        filter_env_decay: b[15],
        pwm_rate: b[16],
        pwm_depth: b[17].min(100),
        legato: b.len() > 18 && b[18] != 0,
        ring_mod: b.len() > 19 && b[19] != 0,
        sync: b.len() > 20 && b[20] != 0,
        mod_pitch: if b.len() > 21 {
            (b[21] as i8).clamp(-48, 48)
        } else {
            12
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sid_voice_renders_and_modulates() {
        let mut patch = SidPatch::default();
        patch.waveform = 3; // pulse
        patch.pwm_depth = 40;
        patch.pwm_rate = 24;
        patch.filter_mode = 1;
        patch.cutoff = 1300;
        patch.filter_env_amount = 60;
        patch.filter_env_decay = 40;

        let mut voice = SidVoice::new(patch, 49, 44100);
        let mut peak = 0.0f32;
        for _ in 0..8000 {
            let s = voice.next_sample();
            assert!(s.is_finite());
            peak = peak.max(s.abs());
        }
        assert!(peak > 0.01, "SID voice should produce audio: {peak}");
        voice.note_off();
        for _ in 0..1000 {
            voice.next_sample();
        }
        let mut finished = false;
        for _ in 0..44100 * 2 {
            voice.next_sample();
            if voice.finished() {
                finished = true;
                break;
            }
        }
        assert!(finished, "voice should finish after release");
    }

    #[test]
    fn sid_voice_sustains_with_filter_off() {
        // Regression: filter-off voices must bypass the filter instead of
        // being routed into an inactive filter (which silenced them).
        let mut voice = SidVoice::new(SidPatch::default(), 49, 44100);
        for _ in 0..(44100 / 2) {
            voice.next_sample();
        }
        let mut peak = 0.0f32;
        for _ in 0..2205 {
            peak = peak.max(voice.next_sample().abs());
        }
        assert!(peak > 0.1, "filter-off SID voice should sustain: {peak}");
    }

    #[test]
    fn internal_modulator_is_muted_without_ring_or_sync() {
        let mut patch = SidPatch {
            waveform: 3, // pulse
            pulse_width: 40,
            attack: 0,
            decay: 8,
            sustain: 12,
            release: 8,
            ..SidPatch::default()
        };
        let mut plain = SidVoice::new(patch, 49, 44100);
        patch.mod_pitch = 31;
        let mut shifted = SidVoice::new(patch, 49, 44100);
        let mut peak = 0.0f32;
        for i in 0..4096 {
            let a = plain.next_sample();
            let b = shifted.next_sample();
            peak = peak.max(a.abs());
            assert!(
                (a - b).abs() < 1e-6,
                "internal modulator leaked into output at sample {i}: {a} vs {b}"
            );
        }
        assert!(peak > 0.01, "pulse voice should still be audible: {peak}");
    }

    #[test]
    fn patch_serialization_roundtrips() {
        let mut p = SidPatch::default();
        p.model = 1;
        p.clock = 1;
        p.waveform = 5;
        p.pulse_width = 33;
        p.attack = 2;
        p.decay = 9;
        p.sustain = 11;
        p.release = 7;
        p.cutoff = 1777;
        p.resonance = 12;
        p.filter_mode = 3;
        p.filter_env_amount = -75;
        p.filter_env_decay = 123;
        p.pwm_rate = 42;
        p.pwm_depth = 66;
        p.legato = true;
        p.ring_mod = true;
        p.sync = true;
        p.mod_pitch = -19;
        let mut bytes = Vec::new();
        encode_patch(&p, &mut bytes);
        let mut pos = 0;
        let decoded = decode_patch(&bytes, &mut pos).unwrap();
        assert_eq!(pos, PATCH_BLOB_LEN);
        assert_eq!(decoded, p);
        // Version 1 blobs (before legato/ring/sync) and version 2 blobs (before
        // ring/sync) still decode with safe defaults.
        let v1_len = 18;
        let mut v1 = bytes[..v1_len].to_vec();
        v1[0] = 1;
        let mut pos = 0;
        let old1 = decode_patch(&v1, &mut pos).unwrap();
        assert_eq!(pos, v1_len);
        assert!(!old1.legato);
        assert!(!old1.ring_mod && !old1.sync);
        assert_eq!(old1.mod_pitch, 12);
        assert_eq!(old1.waveform, p.waveform);
        let v2_len = 19;
        let mut v2 = bytes[..v2_len].to_vec();
        v2[0] = 2;
        let mut pos = 0;
        let old2 = decode_patch(&v2, &mut pos).unwrap();
        assert_eq!(pos, v2_len);
        assert!(old2.legato);
        assert!(!old2.ring_mod && !old2.sync);
    }

    #[test]
    fn sid_voice_ring_modulation_and_hard_sync_change_timbre() {
        let render = |patch: SidPatch| -> Vec<f32> {
            let mut voice = SidVoice::new(patch, 49, 44100);
            (0..8192).map(|_| voice.next_sample()).collect()
        };
        let mean_diff = |a: &[f32], b: &[f32]| -> f32 {
            a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32
        };

        // Ring modulation only affects the triangle waveform; with an offset
        // modulator oscillator it must change the waveform audibly.
        let tri = SidPatch {
            waveform: 0,
            attack: 0,
            decay: 0,
            sustain: 15,
            release: 8,
            ..SidPatch::default()
        };
        let plain = render(tri);
        let mut ring_patch = tri;
        ring_patch.ring_mod = true;
        ring_patch.mod_pitch = 7;
        let ring = render(ring_patch);
        assert!(
            mean_diff(&plain, &ring) > 0.02,
            "ring modulation should alter triangle timbre: {}",
            mean_diff(&plain, &ring)
        );
        assert!(ring.iter().fold(0.0f32, |a, &v| a.max(v.abs())) > 0.05);

        // Hard sync resets the target oscillator at the modulator rate.
        let saw = SidPatch {
            waveform: 1,
            attack: 0,
            decay: 0,
            sustain: 15,
            release: 8,
            ..SidPatch::default()
        };
        let plain_saw = render(saw);
        let mut sync_patch = saw;
        sync_patch.sync = true;
        sync_patch.mod_pitch = 19;
        let synced = render(sync_patch);
        assert!(
            mean_diff(&plain_saw, &synced) > 0.02,
            "oscillator sync should alter saw timbre: {}",
            mean_diff(&plain_saw, &synced)
        );
        assert!(synced.iter().fold(0.0f32, |a, &v| a.max(v.abs())) > 0.05);

        // An exact modulator-frequency override must change the modulation
        // rate independently of the patch's Mod Pitch.
        let mut v1 = SidVoice::new(ring_patch, 49, 44100);
        let mut v2 = SidVoice::new(ring_patch, 49, 44100);
        v2.set_mod_frequency_override(Some(0x6000));
        let a: Vec<f32> = (0..8192).map(|_| v1.next_sample()).collect();
        let b: Vec<f32> = (0..8192).map(|_| v2.next_sample()).collect();
        assert!(mean_diff(&a, &b) > 0.02);
    }

    #[test]
    fn bake_multisamples_cover_all_notes() {
        let patch = SidPatch {
            waveform: 1,
            filter_mode: 0,
            ..SidPatch::default()
        };
        let (samples, map) = bake_multisamples(&patch, "Test");
        assert_eq!(samples.len(), 16);
        assert!(samples.iter().all(|s| !s.data.is_empty()));
        assert_eq!(map[0], 0);
        assert_eq!(map[95], 15);
        for sample in &samples {
            let peak = sample
                .data
                .raw()
                .iter()
                .fold(0.0f32, |a, &v| a.max(v.abs()));
            assert!(peak > 0.5);
        }
    }

    #[test]
    fn fade_tail_ramps_down_to_zero() {
        let mut buf = vec![1.0f32; 16];
        fade_tail(&mut buf, 8);
        assert_eq!(buf[0], 1.0);
        assert_eq!(buf[7], 1.0);
        assert!(buf[8] > buf[15]);
        assert!(buf[15].abs() < 1e-6);
        for w in buf[8..].windows(2) {
            assert!(w[0] > w[1], "tail should strictly decrease: {buf:?}");
        }
    }

    #[test]
    fn chip_labels_match_model_and_clock_bit_packing() {
        for model in 0..=1u8 {
            for clock in 0..=1u8 {
                let idx = ((model & 1) | ((clock & 1) << 1)) as usize;
                let label = SID_CHIPS[idx];
                assert!(label.contains(if model == 0 { "6581" } else { "8580" }));
                assert!(label.contains(if clock == 0 { "PAL" } else { "NTSC" }));
            }
        }
    }

    #[test]
    fn note_off_honors_sr_override_release_time() {
        let patch = SidPatch {
            release: 0, // shortest patch release (~6 ms)
            ..SidPatch::default()
        };
        let mut v = SidVoice::new(patch, 49, 44100);
        // Override release nibble to 15 (longest release: 24,000 ms).
        v.set_adsr_override(None, Some(0xF));
        v.note_off();
        assert!(
            v.release_frames > 44100,
            "release should honor sr_override, got {} frames",
            v.release_frames
        );
    }
}
