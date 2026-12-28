//! Sidebar audio-strip and mixer-fader drawing helpers.

use super::*;

pub(crate) fn audio_db_short(db: f32) -> String {
    let s = if db <= -99.0 {
        "-inf".to_string()
    } else {
        format!("{db:.0}")
    };
    format!("{s:>4}")
}

pub(crate) fn audio_peak_color(eng: &Engine, db: f32) -> u32 {
    if db <= -99.0 {
        DGRAY
    } else if eng.hard_clip_frames_display() > 0 {
        LRED
    } else if !eng.limiter_enabled() {
        YELLOW
    } else {
        LGREEN
    }
}

pub(crate) fn audio_count_short(n: u64) -> String {
    if n < 10_000 {
        format!("{n}")
    } else if n < 1_000_000 {
        let k = (n / 1_000).min(999);
        let rounded = if k < 100 {
            ((k + 2) / 5) * 5
        } else {
            (((k + 5) / 10) * 10).min(999)
        };
        format!("{rounded}k")
    } else {
        format!("{}M", (n / 1_000_000).min(999))
    }
}

pub(crate) fn draw_audio_bar(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, frac: f32) {
    if w <= 2 || h <= 2 {
        return;
    }
    f.fill(x, y, w, h, 0x000810);
    f.rect(x, y, w, h, PANEL_LINE_DIM);
    let inner = w - 2;
    let filled = (frac.clamp(0.0, 1.0) * inner as f32).round() as i32;
    let denom = (inner - 1).max(1) as f32;
    for px in 0..filled {
        let t = px as f32 / denom;
        let col = if t >= 0.85 {
            LRED
        } else if t >= 0.60 {
            YELLOW
        } else {
            LGREEN
        };
        f.vline(x + 1 + px, y + 1, h - 2, col);
    }
}

pub(crate) fn draw_right_text(f: &mut Frame, right_x: i32, y: i32, s: &str, col: u32) {
    let w = s.chars().count() as i32 * 8;
    f.text(right_x - w, y, s, col);
}

pub(crate) fn draw_audio_strip(f: &mut Frame, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let ox = SIDEBAR_X + 2;
    let oy = SIDEBAR_AUDIO_Y;
    let ow = SIDEBAR_W - 4;
    let oh = SIDEBAR_AUDIO_H;
    f.fill(ox, oy, ow, oh, 0x000814);
    f.rect(ox, oy, ow, oh, PANEL_LINE);
    let ty = oy + 4;
    let x = ox + 50;
    f.button(ox + 2, oy + 2, 44, 12, "AUDIO", LGRAY, 0x000044, false);
    spot(spots, ox, oy, ow, oh, Action::OpenAudioMonitor);

    f.text(x, ty, "DSP", LBLUE);
    draw_audio_bar(f, x + 26, oy + 5, 24, 6, eng.dsp_load.clamp(0.0, 1.0));
    let pct = (eng.dsp_load * 100.0).min(999.0).round() as u32;
    let load_col = if eng.dsp_load >= 0.85 {
        LRED
    } else if eng.dsp_load >= 0.60 {
        YELLOW
    } else {
        LGREEN
    };
    f.text(x + 52, ty, &format!("{pct:>3}%"), load_col);

    let db = eng.meter_peak_db();
    f.text(x + 86, ty, &audio_db_short(db), audio_peak_color(eng, db));

    let lim_on = eng.limiter_enabled();
    let lim_hits = eng.limiter_hits_display();
    let lim_txt = if lim_on {
        audio_count_short(lim_hits)
    } else {
        "--".to_string()
    };
    let lim_col = if !lim_on {
        DGRAY
    } else if lim_hits > 0 {
        YELLOW
    } else {
        LGRAY
    };
    f.text(x + 122, ty, "L", LBLUE);
    draw_right_text(f, x + 164, ty, &lim_txt, lim_col);

    let hard_clips = eng.hard_clip_frames_display();
    let clip_col = if hard_clips > 0 { LRED } else { DGRAY };
    f.text(x + 168, ty, "C", LBLUE);
    draw_right_text(f, x + 212, ty, &audio_count_short(hard_clips), clip_col);
}

pub(crate) fn draw_mixer_fader(f: &mut Frame, x: i32, y: i32, w: i32, value: u8, max: u8) {
    let h = 7;
    f.fill(x, y, w, h, BLACK);
    let ratio = (value.min(max) as f32 / max.max(1) as f32).clamp(0.0, 1.0);
    let filled = ((ratio * w as f32).round() as i32).clamp(0, w);
    if filled > 0 {
        let col = if value > 100 {
            YELLOW
        } else if value == 0 {
            DGRAY
        } else {
            LCYAN
        };
        f.fill(x, y, filled, h, col);
    }
    f.rect(x, y, w, h, PANEL_LINE_DIM);
    let unity = x + ((100.0 / max.max(1) as f32) * w as f32).round() as i32;
    f.vline(unity, y - 1, h + 2, 0x7799BB);
}

/// Bipolar centered bar for per-channel pan/balance.
pub(crate) fn draw_mixer_pan_bar(f: &mut Frame, x: i32, y: i32, w: i32, pan: u8, max: u8) {
    let h = 7;
    f.fill(x, y, w, h, BLACK);
    let ratio = (pan.min(max) as f32 / max.max(1) as f32).clamp(0.0, 1.0);
    let center = x + w / 2;
    let pos = x + (ratio * (w - 1) as f32).round() as i32;
    if pos > center {
        f.fill(center + 1, y, pos - center, h, LCYAN);
    } else if pos < center {
        f.fill(pos, y, center - pos, h, LCYAN);
    }
    f.rect(x, y, w, h, PANEL_LINE_DIM);
    f.vline(center, y - 1, h + 2, 0x7799BB);
}
