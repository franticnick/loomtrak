//! Precomputed period/vibrato tables and envelope evaluator.

use super::*;

/// Precomputed period tables (96 notes x 16 finetune values, 16 per note).
pub(super) fn linear_period_lut() -> &'static [i32; 1936] {
    static LUT: OnceLock<[i32; 1936]> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut t = [0i32; 1936];
        for (i, v) in t.iter_mut().enumerate() {
            *v = (1936 - i as i32) * 4;
        }
        t
    })
}

pub(super) fn amiga_period_lut() -> &'static [i32; 1936] {
    static LUT: OnceLock<[i32; 1936]> = OnceLock::new();
    LUT.get_or_init(|| {
        // Nominal mid-C=8363Hz tuning: period = round(1712*64 / 2^((368+i)/192)).
        let mut t = [0i32; 1936];
        for (i, v) in t.iter_mut().enumerate() {
            let p = 109568.0 / 2f64.powf((368 + i) as f64 / 192.0);
            *v = (p.round() as i32).max(1);
        }
        t
    })
}

pub(super) fn vibrato_table() -> &'static [u8; 32] {
    static T: OnceLock<[u8; 32]> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0u8; 32];
        for (i, v) in t.iter_mut().enumerate() {
            *v = (255.0 * (i as f64 * std::f64::consts::PI / 32.0).sin()).floor() as u8;
        }
        t
    })
}

pub(super) fn auto_vib_sine() -> &'static [i8; 256] {
    static T: OnceLock<[i8; 256]> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0i8; 256];
        for (i, v) in t.iter_mut().enumerate() {
            let x = -(i as f64) * std::f64::consts::TAU / 256.0;
            *v = (64.0 * x.sin()).round() as i8;
        }
        t
    })
}

/// Period value for an actual (relative-note-adjusted) XM note 1..=121.
pub(super) fn note_period(linear: bool, note: i32, finetune: i8) -> i32 {
    let fine = ((finetune >> 3) as i32 + 16).clamp(0, 31);
    let idx = (((note - 1) * 16 + fine).clamp(0, 1935)) as usize;
    if linear {
        linear_period_lut()[idx]
    } else {
        amiga_period_lut()[idx]
    }
}

pub(super) fn period_to_step(period: i32, linear: bool, mix_rate: u32) -> f64 {
    let p = period.max(1) as f64;
    let hz = if linear {
        8363.0 * 2f64.powf((4608.0 - p) / 768.0)
    } else {
        8363.0 * 1712.0 / p
    };
    hz / mix_rate as f64
}

pub(super) fn transpose_period(period: i32, semitones: i32, linear: bool) -> i32 {
    if semitones == 0 {
        return period.max(1);
    }
    let p = if linear {
        period as f64 - semitones as f64 * 64.0
    } else {
        period as f64 / 2f64.powf(semitones as f64 / 12.0)
    };
    (p.round() as i32).clamp(1, 31999)
}

#[derive(Clone, Copy)]
pub(super) struct EnvEval {
    pub(super) tick: i32,
    pub(super) pos: usize,
}

pub(super) fn eval_envelope(env: &Envelope, st: &mut EnvEval, key_off: bool) -> i32 {
    let pts = &env.points;
    if !env.enabled() || pts.is_empty() {
        return 64;
    }
    let last = pts.len() - 1;
    st.tick = st.tick.saturating_add(1).max(0);

    let sustain_idx = (env.sustain as usize).min(last);
    let sustain_on = env.sustain_enabled();
    let loop_start = (env.loop_start as usize).min(last);
    let loop_end = (env.loop_end as usize).min(last);

    let mut held = false;
    if sustain_on && !key_off {
        let sx = pts[sustain_idx].0 as i32;
        if st.tick >= sx {
            st.tick = sx;
            held = true;
        }
    }
    if env.loop_enabled() && loop_end > loop_start {
        let x0 = pts[loop_start].0 as i32;
        let x1 = pts[loop_end].0 as i32;
        if x1 > x0 && !(held && sustain_idx == loop_end) && st.tick >= x1 {
            let span = x1 - x0;
            st.tick = x0 + (st.tick - x1) % span;
        }
    }

    let t = st.tick;
    let value;
    if t <= pts[0].0 as i32 {
        value = pts[0].1 as i32;
        st.pos = 0;
    } else if t >= pts[last].0 as i32 {
        value = pts[last].1 as i32;
        st.pos = last;
    } else {
        let mut seg = last.saturating_sub(1);
        for i in 0..last {
            if t >= pts[i].0 as i32 && t < pts[i + 1].0 as i32 {
                seg = i;
                break;
            }
        }
        st.pos = seg;
        let (x0, y0) = pts[seg];
        let (x1, y1) = pts[seg + 1];
        if x1 <= x0 {
            value = y1 as i32;
        } else {
            let dy = y1 as i32 - y0 as i32;
            value = y0 as i32 + (dy * (t - x0 as i32)) / (x1 as i32 - x0 as i32);
        }
    }
    value.clamp(0, 64)
}

