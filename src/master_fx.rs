//! Retro Send/Master FX bus: Drive/Bitcrush + Tempo-Synced Ping-Pong Delay +
//! Stereo Schroeder/Moorer Reverb.
//!
//! Runs right before the master lookahead limiter so live playback, previews,
//! and offline WAV rendering share the exact same sound. All buffers are
//! preallocated in [`MasterFxDsp::configure`] — zero heap allocations happen on
//! the audio thread.

use crate::model::{DelayBus, MasterFx, ReverbBus};

/// Tempo-synced delay division labels.
pub const DELAY_DIV_LABELS: [&str; 6] = ["1/16", "1/8D", "1/8", "1/4", "3/8", "1/2"];

/// Quarter-note multiplier for each delay division.
const DELAY_DIV_BEATS: [f32; 6] = [0.25, 0.375, 0.5, 1.0, 1.5, 2.0];

/// Classic Freeverb-inspired comb filter lengths at 44.1 kHz (stereo spread).
const COMB_TUNING_L: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASS_TUNING_L: [usize; 4] = [556, 441, 341, 225];
const STEREO_SPREAD: usize = 23;

/// Maximum delay buffer duration in seconds.
const MAX_DELAY_SECS: f32 = 2.0;
/// Maximum reverb pre-delay duration in seconds.
const MAX_PREDELAY_SECS: f32 = 0.085;

/// Built-in musical presets for the Master FX rack.
pub fn master_fx_presets() -> [(&'static str, MasterFx); 6] {
    [
        ("OFF", MasterFx::default()),
        (
            "TAPE WARM",
            MasterFx {
                enabled: true,
                drive_on: true,
                drive: 24,
                bits: 16,
                crush: 1,
                drive_tone: 72,
                delay_on: false,
                reverb_on: true,
                reverb_size: 42,
                reverb_damp: 62,
                reverb_predelay: 10,
                reverb_mix: 18,
                ..MasterFx::default()
            },
        ),
        (
            "DUB ECHO",
            MasterFx {
                enabled: true,
                drive_on: true,
                drive: 18,
                bits: 16,
                crush: 1,
                drive_tone: 68,
                delay_on: true,
                delay_sync: true,
                delay_div: 1, // 1/8D
                delay_fb: 54,
                delay_tone: 48,
                delay_mix: 34,
                reverb_on: true,
                reverb_size: 72,
                reverb_damp: 55,
                reverb_predelay: 20,
                reverb_mix: 26,
                ..MasterFx::default()
            },
        ),
        (
            "DARK HALL",
            MasterFx {
                enabled: true,
                drive_on: false,
                delay_on: false,
                reverb_on: true,
                reverb_size: 84,
                reverb_damp: 58,
                reverb_predelay: 26,
                reverb_mix: 34,
                ..MasterFx::default()
            },
        ),
        (
            "CRUNCH BUS",
            MasterFx {
                enabled: true,
                drive_on: true,
                drive: 42,
                bits: 10,
                crush: 3,
                drive_tone: 66,
                delay_on: true,
                delay_sync: true,
                delay_div: 0, // 1/16
                delay_fb: 26,
                delay_tone: 52,
                delay_mix: 16,
                reverb_on: true,
                reverb_size: 38,
                reverb_damp: 50,
                reverb_predelay: 6,
                reverb_mix: 14,
                ..MasterFx::default()
            },
        ),
        (
            "ACID SPACE",
            MasterFx {
                enabled: true,
                drive_on: true,
                drive: 28,
                bits: 16,
                crush: 1,
                drive_tone: 82,
                delay_on: true,
                delay_sync: true,
                delay_div: 1, // 1/8D
                delay_fb: 48,
                delay_tone: 62,
                delay_mix: 30,
                reverb_on: true,
                reverb_size: 64,
                reverb_damp: 42,
                reverb_predelay: 14,
                reverb_mix: 26,
                ..MasterFx::default()
            },
        ),
    ]
}

/// Convert a delay division index and BPM into a delay time in milliseconds.
pub fn synced_delay_ms(div: u8, bpm: u16) -> f32 {
    let beats = DELAY_DIV_BEATS[(div as usize).min(DELAY_DIV_BEATS.len() - 1)];
    let bpm = bpm.clamp(32, 255) as f32;
    (beats * 60_000.0 / bpm).clamp(40.0, 1500.0)
}

/// Configure a wet-only delay send bus via the shared Master FX delay DSP.
pub fn delay_bus_config(bus: &DelayBus) -> MasterFx {
    let bus = bus.sanitized();
    MasterFx {
        enabled: bus.enabled,
        drive_on: false,
        delay_on: true,
        delay_sync: bus.sync,
        delay_div: bus.div,
        delay_ms: bus.ms,
        delay_fb: bus.feedback,
        delay_tone: bus.tone,
        delay_mix: 100,
        reverb_on: false,
        ..MasterFx::default()
    }
}

/// Configure a wet-only reverb send bus via the shared Master FX reverb DSP.
pub fn reverb_bus_config(bus: &ReverbBus) -> MasterFx {
    let bus = bus.sanitized();
    MasterFx {
        enabled: bus.enabled,
        drive_on: false,
        delay_on: false,
        reverb_on: true,
        reverb_size: bus.size,
        reverb_damp: bus.damp,
        reverb_predelay: bus.predelay,
        reverb_mix: 100,
        ..MasterFx::default()
    }
}

/// Set one of the 12 Master FX knobs from a 0..=100 normalized macro/CC value,
/// mapping the percent linearly onto the knob's own range (delay time follows
/// the current SYNC/FREE mode).
pub fn set_master_fx_knob_percent(fx: &mut MasterFx, idx: usize, pct: u8) {
    let p = pct.min(100) as i32;
    let map = |min: i32, max: i32| min + ((max - min) * p + 50) / 100;
    match idx {
        0 => fx.drive = map(0, 100) as u8,
        1 => fx.bits = map(4, 16) as u8,
        2 => fx.crush = map(1, 16) as u8,
        3 => fx.drive_tone = map(0, 100) as u8,
        4 => {
            if fx.delay_sync {
                fx.delay_div = map(0, 5) as u8;
            } else {
                fx.delay_ms = map(40, 1500) as u16;
            }
        }
        5 => fx.delay_fb = map(0, 92) as u8,
        6 => fx.delay_tone = map(0, 100) as u8,
        7 => fx.delay_mix = map(0, 100) as u8,
        8 => fx.reverb_size = map(0, 100) as u8,
        9 => fx.reverb_damp = map(0, 100) as u8,
        10 => fx.reverb_predelay = map(0, 80) as u8,
        11 => fx.reverb_mix = map(0, 100) as u8,
        _ => {}
    }
}

/// Serialize [`MasterFx`] into a trailing `.loomtrak` `MFX1` chunk.
pub fn encode_master_fx(fx: &MasterFx, out: &mut Vec<u8>) {
    let fx = fx.clamped();
    let flags = (fx.enabled as u8)
        | ((fx.drive_on as u8) << 1)
        | ((fx.delay_on as u8) << 2)
        | ((fx.delay_sync as u8) << 3)
        | ((fx.reverb_on as u8) << 4);
    out.push(1); // version
    out.push(flags);
    out.push(fx.drive);
    out.push(fx.bits);
    out.push(fx.crush);
    out.push(fx.drive_tone);
    out.push(fx.delay_div);
    out.extend_from_slice(&fx.delay_ms.to_le_bytes());
    out.push(fx.delay_fb);
    out.push(fx.delay_tone);
    out.push(fx.delay_mix);
    out.push(fx.reverb_size);
    out.push(fx.reverb_damp);
    out.push(fx.reverb_predelay);
    out.push(fx.reverb_mix);
}

/// Decode a [`MasterFx`] written by [`encode_master_fx`].
pub fn decode_master_fx(data: &[u8], pos: &mut usize) -> crate::error::Result<MasterFx> {
    let end = pos
        .checked_add(16)
        .filter(|&e| e <= data.len())
        .ok_or_else(|| crate::error::Ft2Error::Format("truncated MasterFx MFX1 chunk".into()))?;
    let b = &data[*pos..end];
    *pos = end;
    let ver = b[0];
    if ver != 1 {
        return crate::error::format_err(format!("unsupported MasterFx MFX1 version {ver}"));
    }
    let flags = b[1];
    Ok(MasterFx {
        enabled: (flags & 1) != 0,
        drive_on: (flags & 2) != 0,
        delay_on: (flags & 4) != 0,
        delay_sync: (flags & 8) != 0,
        reverb_on: (flags & 16) != 0,
        drive: b[2],
        bits: b[3],
        crush: b[4],
        drive_tone: b[5],
        delay_div: b[6],
        delay_ms: u16::from_le_bytes([b[7], b[8]]),
        delay_fb: b[9],
        delay_tone: b[10],
        delay_mix: b[11],
        reverb_size: b[12],
        reverb_damp: b[13],
        reverb_predelay: b[14],
        reverb_mix: b[15],
    }
    .clamped())
}

#[inline]
fn sanitize(x: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

struct Comb {
    buf: Vec<f32>,
    idx: usize,
    filter_store: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(8)],
            idx: 0,
            filter_store: 0.0,
        }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.idx = 0;
        self.filter_store = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32, feedback: f32, damp1: f32, damp2: f32) -> f32 {
        let output = self.buf[self.idx];
        self.filter_store = sanitize(output * damp2 + self.filter_store * damp1);
        self.buf[self.idx] = sanitize(input + self.filter_store * feedback);
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        output
    }
}

struct Allpass {
    buf: Vec<f32>,
    idx: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(8)],
            idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.idx = 0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let buf_out = self.buf[self.idx];
        let output = -input + buf_out;
        self.buf[self.idx] = sanitize(input + buf_out * 0.5);
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        output
    }
}

/// Real-time stereo Master FX processor.
pub(crate) struct MasterFxDsp {
    sample_rate: u32,
    was_active: bool,
    // Drive/Crush state
    crush_counter: u8,
    hold_l: f32,
    hold_r: f32,
    drive_lp_l: f32,
    drive_lp_r: f32,
    dc_r: f32,
    dc_x_l: f32,
    dc_y_l: f32,
    dc_x_r: f32,
    dc_y_r: f32,
    // Ping-pong delay state
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    delay_pos: usize,
    delay_frames_smooth: f32,
    delay_lp_l: f32,
    delay_lp_r: f32,
    // Stereo reverb state
    predelay_l: Vec<f32>,
    predelay_r: Vec<f32>,
    predelay_pos: usize,
    combs_l: Vec<Comb>,
    combs_r: Vec<Comb>,
    allpass_l: Vec<Allpass>,
    allpass_r: Vec<Allpass>,
    /// Remaining frames to keep running after transport stops so tails ring out.
    tail_frames: usize,
}

impl MasterFxDsp {
    pub fn new(sample_rate: u32) -> Self {
        let mut dsp = Self {
            sample_rate: sample_rate.max(8000),
            was_active: false,
            crush_counter: 0,
            hold_l: 0.0,
            hold_r: 0.0,
            drive_lp_l: 0.0,
            drive_lp_r: 0.0,
            dc_r: 0.9978,
            dc_x_l: 0.0,
            dc_y_l: 0.0,
            dc_x_r: 0.0,
            dc_y_r: 0.0,
            delay_l: Vec::new(),
            delay_r: Vec::new(),
            delay_pos: 0,
            delay_frames_smooth: 1.0,
            delay_lp_l: 0.0,
            delay_lp_r: 0.0,
            predelay_l: Vec::new(),
            predelay_r: Vec::new(),
            predelay_pos: 0,
            combs_l: Vec::new(),
            combs_r: Vec::new(),
            allpass_l: Vec::new(),
            allpass_r: Vec::new(),
            tail_frames: 0,
        };
        dsp.configure(sample_rate);
        dsp
    }

    pub fn configure(&mut self, sample_rate: u32) {
        let sr = sample_rate.max(8000);
        self.sample_rate = sr;
        self.dc_r = (-std::f32::consts::TAU * 15.0 / sr as f32).exp();
        let max_delay = ((sr as f32 * MAX_DELAY_SECS).round() as usize).max(256);
        self.delay_l = vec![0.0; max_delay];
        self.delay_r = vec![0.0; max_delay];
        self.delay_pos = 0;
        self.delay_frames_smooth = (sr as f32 * 0.25).min((max_delay - 2) as f32);

        let max_pre = ((sr as f32 * MAX_PREDELAY_SECS).round() as usize).max(64);
        self.predelay_l = vec![0.0; max_pre];
        self.predelay_r = vec![0.0; max_pre];
        self.predelay_pos = 0;

        let scale = sr as f32 / 44_100.0;
        let spread = ((STEREO_SPREAD as f32 * scale).round() as usize).max(1);
        self.combs_l = COMB_TUNING_L
            .iter()
            .map(|&t| Comb::new(((t as f32 * scale).round() as usize).max(16)))
            .collect();
        self.combs_r = COMB_TUNING_L
            .iter()
            .map(|&t| Comb::new(((t as f32 * scale).round() as usize).max(16) + spread))
            .collect();
        self.allpass_l = ALLPASS_TUNING_L
            .iter()
            .map(|&t| Allpass::new(((t as f32 * scale).round() as usize).max(16)))
            .collect();
        self.allpass_r = ALLPASS_TUNING_L
            .iter()
            .map(|&t| Allpass::new(((t as f32 * scale).round() as usize).max(16) + spread))
            .collect();
        self.reset();
    }

    pub fn reset(&mut self) {
        self.crush_counter = 0;
        self.hold_l = 0.0;
        self.hold_r = 0.0;
        self.drive_lp_l = 0.0;
        self.drive_lp_r = 0.0;
        self.dc_x_l = 0.0;
        self.dc_y_l = 0.0;
        self.dc_x_r = 0.0;
        self.dc_y_r = 0.0;
        self.delay_l.fill(0.0);
        self.delay_r.fill(0.0);
        self.delay_pos = 0;
        self.delay_lp_l = 0.0;
        self.delay_lp_r = 0.0;
        self.predelay_l.fill(0.0);
        self.predelay_r.fill(0.0);
        self.predelay_pos = 0;
        for c in &mut self.combs_l {
            c.reset();
        }
        for c in &mut self.combs_r {
            c.reset();
        }
        for a in &mut self.allpass_l {
            a.reset();
        }
        for a in &mut self.allpass_r {
            a.reset();
        }
        self.tail_frames = 0;
    }

    /// True while delay/reverb energy may still be decaying after transport stops.
    #[inline]
    pub fn has_tail(&self) -> bool {
        self.tail_frames > 0
    }

    #[inline]
    fn read_delay_linear(buf: &[f32], pos: usize, delay_frames: f32) -> f32 {
        let len = buf.len();
        let max_d = (len - 2) as f32;
        let d = delay_frames.clamp(1.0, max_d);
        let d_int = d.floor() as usize;
        let frac = d - d_int as f32;
        let i0 = (pos + len - d_int) % len;
        let i1 = (i0 + len - 1) % len;
        buf[i0] + (buf[i1] - buf[i0]) * frac
    }

    #[inline]
    pub fn process(&mut self, in_l: f32, in_r: f32, cfg: &MasterFx, bpm: u16) -> (f32, f32) {
        let (out_l, out_r, _wet_l, _wet_r) = self.process_parts(in_l, in_r, cfg, bpm);
        (out_l, out_r)
    }

    /// Process `in_l`/`in_r` and return only the wet (delay + reverb) signal,
    /// used by the shared send buses (dry signal stays on its channel).
    #[inline]
    pub fn process_wet(&mut self, in_l: f32, in_r: f32, cfg: &MasterFx, bpm: u16) -> (f32, f32) {
        let (_out_l, _out_r, wet_l, wet_r) = self.process_parts(in_l, in_r, cfg, bpm);
        (wet_l, wet_r)
    }

    #[inline]
    fn process_parts(
        &mut self,
        in_l: f32,
        in_r: f32,
        cfg: &MasterFx,
        bpm: u16,
    ) -> (f32, f32, f32, f32) {
        let active = cfg.enabled && (cfg.drive_on || cfg.delay_on || cfg.reverb_on);
        if !active {
            if self.was_active {
                self.reset();
                self.was_active = false;
            }
            return (in_l, in_r, 0.0, 0.0);
        }
        self.was_active = true;

        let mut l = sanitize(in_l);
        let mut r = sanitize(in_r);

        // 1. Drive / Bitcrush
        if cfg.drive_on {
            let crush = cfg.crush.clamp(1, 16);
            if crush > 1 {
                if self.crush_counter == 0 {
                    self.hold_l = l;
                    self.hold_r = r;
                }
                self.crush_counter = (self.crush_counter + 1) % crush;
                l = self.hold_l;
                r = self.hold_r;
            } else {
                self.crush_counter = 0;
            }

            let bits = cfg.bits.clamp(4, 16);
            if bits < 16 {
                let levels = (1u32 << (bits - 1)) as f32;
                l = (l * levels).round() / levels;
                r = (r * levels).round() / levels;
            }

            let drv = cfg.drive.min(100) as f32 / 100.0;
            if drv > 0.001 {
                let g = 1.0 + drv * 3.8;
                let norm = 1.0 / (1.0 + drv * 0.55);
                // Mild asymmetric warmth (even harmonics).
                l = ((l * g + 0.08 * drv * l * l.abs()).tanh()) * norm;
                r = ((r * g + 0.08 * drv * r * r.abs()).tanh()) * norm;
            }

            let tone = cfg.drive_tone.min(100) as f32 / 100.0;
            let lp_coeff = (0.04 + tone * tone * 0.96).clamp(0.04, 1.0);
            self.drive_lp_l += (l - self.drive_lp_l) * lp_coeff;
            self.drive_lp_r += (r - self.drive_lp_r) * lp_coeff;
            l = sanitize(self.drive_lp_l);
            r = sanitize(self.drive_lp_r);

            // ~15 Hz DC blocker removes any offset introduced by asymmetric
            // saturation before delay, reverb, and the peak limiter.
            let yl = sanitize(l - self.dc_x_l + self.dc_r * self.dc_y_l);
            self.dc_x_l = l;
            self.dc_y_l = yl;
            l = yl;

            let yr = sanitize(r - self.dc_x_r + self.dc_r * self.dc_y_r);
            self.dc_x_r = r;
            self.dc_y_r = yr;
            r = yr;
        }

        let mut wet_l = 0.0f32;
        let mut wet_r = 0.0f32;

        // 2. Stereo Ping-Pong Delay
        if cfg.delay_on && cfg.delay_mix > 0 {
            let target_ms = if cfg.delay_sync {
                synced_delay_ms(cfg.delay_div, bpm)
            } else {
                cfg.delay_ms.clamp(40, 1500) as f32
            };
            let max_d = (self.delay_l.len() - 2) as f32;
            let target_frames = (target_ms * 0.001 * self.sample_rate as f32).clamp(1.0, max_d);
            // Smooth time transitions to prevent zipper/clicks.
            self.delay_frames_smooth += (target_frames - self.delay_frames_smooth) * 0.004;

            let dl =
                Self::read_delay_linear(&self.delay_l, self.delay_pos, self.delay_frames_smooth);
            let dr =
                Self::read_delay_linear(&self.delay_r, self.delay_pos, self.delay_frames_smooth);

            let tone = cfg.delay_tone.min(100) as f32 / 100.0;
            let lp = (0.06 + tone * tone * 0.88).clamp(0.06, 0.94);
            self.delay_lp_l += (dl - self.delay_lp_l) * lp;
            self.delay_lp_r += (dr - self.delay_lp_r) * lp;

            let fb = (cfg.delay_fb.min(92) as f32) * 0.01;
            let mono_in = (l + r) * 0.5;
            // Cross-feed L->R->L for wide stereo ping-pong bounces.
            self.delay_l[self.delay_pos] = sanitize(mono_in + self.delay_lp_r * fb);
            self.delay_r[self.delay_pos] = sanitize(self.delay_lp_l * fb);
            self.delay_pos = (self.delay_pos + 1) % self.delay_l.len();

            let mix = cfg.delay_mix.min(100) as f32 * 0.01;
            wet_l += self.delay_lp_l * mix;
            wet_r += self.delay_lp_r * mix;
        }

        // 3. Stereo Schroeder/Moorer Reverb (Freeverb-inspired)
        if cfg.reverb_on && cfg.reverb_mix > 0 {
            let pre_len = self.predelay_l.len();
            let pre_frames =
                ((cfg.reverb_predelay.min(80) as f32 * 0.001 * self.sample_rate as f32).round()
                    as usize)
                    .min(pre_len - 1);
            let read_idx = (self.predelay_pos + pre_len - pre_frames) % pre_len;
            let rev_in_l = self.predelay_l[read_idx];
            let rev_in_r = self.predelay_r[read_idx];
            self.predelay_l[self.predelay_pos] = sanitize((l + r) * 0.5 * 0.018);
            self.predelay_r[self.predelay_pos] = sanitize((l + r) * 0.5 * 0.018);
            self.predelay_pos = (self.predelay_pos + 1) % pre_len;

            let room = 0.70 + (cfg.reverb_size.min(100) as f32 * 0.01) * 0.27;
            let damp1 = (cfg.reverb_damp.min(100) as f32 * 0.01) * 0.45;
            let damp2 = 1.0 - damp1;

            let mut acc_l = 0.0f32;
            let mut acc_r = 0.0f32;
            for c in &mut self.combs_l {
                acc_l += c.process(rev_in_l, room, damp1, damp2);
            }
            for c in &mut self.combs_r {
                acc_r += c.process(rev_in_r, room, damp1, damp2);
            }
            for a in &mut self.allpass_l {
                acc_l = a.process(acc_l);
            }
            for a in &mut self.allpass_r {
                acc_r = a.process(acc_r);
            }
            let mix = cfg.reverb_mix.min(100) as f32 * 0.01;
            wet_l += sanitize(acc_l) * mix;
            wet_r += sanitize(acc_r) * mix;
        }

        let out_l = sanitize(l + wet_l);
        let out_r = sanitize(r + wet_r);

        // Keep tail alive for ~2.5s after any audible signal so echoes/reverb ring out cleanly.
        let energy = in_l.abs().max(in_r.abs()).max(wet_l.abs()).max(wet_r.abs());
        if energy > 0.0005 {
            self.tail_frames = (self.sample_rate as f32 * 2.5) as usize;
        } else {
            self.tail_frames = self.tail_frames.saturating_sub(1);
        }

        (out_l, out_r, wet_l, wet_r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_master_fx_is_bit_exact() {
        let mut dsp = MasterFxDsp::new(48000);
        let fx = MasterFx::default();
        assert!(!fx.enabled);
        assert_eq!(dsp.process(0.1234, -0.5678, &fx, 125), (0.1234, -0.5678));
        assert!(!dsp.has_tail());
    }

    #[test]
    fn ping_pong_delay_echoes_on_left_then_right() {
        let sr = 48000u32;
        let mut dsp = MasterFxDsp::new(sr);
        let fx = MasterFx {
            enabled: true,
            drive_on: false,
            delay_on: true,
            delay_sync: false,
            delay_ms: 100,
            delay_fb: 60,
            delay_tone: 90,
            delay_mix: 100,
            reverb_on: false,
            ..MasterFx::default()
        };
        let delay_samples = (sr as f32 * 0.1) as usize;
        // Feed a single impulse.
        let _ = dsp.process(1.0, 1.0, &fx, 125);
        let mut first_l_peak = 0.0f32;
        let mut first_r_peak = 0.0f32;
        let mut second_r_peak = 0.0f32;
        for i in 1..(delay_samples * 3) {
            let (l, r) = dsp.process(0.0, 0.0, &fx, 125);
            if (delay_samples - 20..delay_samples + 20).contains(&i) {
                first_l_peak = first_l_peak.max(l.abs());
                first_r_peak = first_r_peak.max(r.abs());
            }
            if (delay_samples * 2 - 20..delay_samples * 2 + 20).contains(&i) {
                second_r_peak = second_r_peak.max(r.abs());
            }
        }
        assert!(
            first_l_peak > 0.2,
            "expected first echo on L, got {first_l_peak}"
        );
        assert!(
            first_r_peak < 0.05,
            "expected R quiet on first echo, got {first_r_peak}"
        );
        assert!(
            second_r_peak > 0.08,
            "expected second ping-pong echo on R, got {second_r_peak}"
        );
    }

    #[test]
    fn reverb_produces_stereo_decay_tail() {
        let mut dsp = MasterFxDsp::new(48000);
        let fx = MasterFx {
            enabled: true,
            drive_on: false,
            delay_on: false,
            reverb_on: true,
            reverb_size: 75,
            reverb_damp: 40,
            reverb_predelay: 10,
            reverb_mix: 60,
            ..MasterFx::default()
        };
        let _ = dsp.process(1.0, 1.0, &fx, 125);
        let mut tail_energy = 0.0f32;
        for i in 1..24000 {
            let (l, r) = dsp.process(0.0, 0.0, &fx, 125);
            assert!(l.is_finite() && r.is_finite());
            if i > 2000 {
                tail_energy += l.abs() + r.abs();
            }
        }
        assert!(
            tail_energy > 5.0,
            "expected audible reverb tail, got {tail_energy}"
        );
        assert!(dsp.has_tail());
    }

    #[test]
    fn drive_crush_and_all_presets_stay_finite_and_bounded() {
        for (name, fx) in master_fx_presets() {
            let mut dsp = MasterFxDsp::new(48000);
            for i in 0..4000 {
                let s = ((i as f32 * 0.05).sin()) * 0.6;
                let (l, r) = dsp.process(s, -s, &fx, 130);
                assert!(
                    l.is_finite() && r.is_finite() && l.abs() < 4.0 && r.abs() < 4.0,
                    "preset {name} blew up at sample {i}: ({l}, {r})"
                );
            }
        }
    }

    #[test]
    fn mfx_round_trips_encode_decode() {
        let fx = master_fx_presets()[5].1.clone();
        let mut buf = Vec::new();
        encode_master_fx(&fx, &mut buf);
        let mut pos = 0;
        let decoded = decode_master_fx(&buf, &mut pos).unwrap();
        assert_eq!(pos, buf.len());
        assert_eq!(decoded, fx);
    }

    #[test]
    fn drive_dc_blocker_removes_asymmetric_dc_offset() {
        let mut dsp = MasterFxDsp::new(44100);
        let fx = MasterFx {
            enabled: true,
            drive_on: true,
            drive: 60,
            drive_tone: 100,
            delay_on: false,
            reverb_on: false,
            ..MasterFx::default()
        };
        // Feed a strongly biased asymmetric signal (DC + sine) for ~2 seconds
        // and confirm the residual DC over the final half-second is tiny.
        let mut sum_l = 0.0f64;
        let mut sum_r = 0.0f64;
        let mut count = 0usize;
        for i in 0..88200 {
            let phase = i as f32 * std::f32::consts::TAU * 110.0 / 44100.0;
            let in_l = 0.25 + 0.4 * phase.sin();
            let in_r = -0.25 + 0.4 * phase.sin();
            let (l, r) = dsp.process(in_l, in_r, &fx, 125);
            assert!(l.is_finite() && r.is_finite());
            if i >= 66150 {
                sum_l += l as f64;
                sum_r += r as f64;
                count += 1;
            }
        }
        let dc_l = (sum_l / count as f64).abs();
        let dc_r = (sum_r / count as f64).abs();
        assert!(dc_l < 0.005, "expected DC L removed, got {dc_l}");
        assert!(dc_r < 0.005, "expected DC R removed, got {dc_r}");
    }
}
