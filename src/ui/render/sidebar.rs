//! Rendering helpers extracted from the monolithic render module.

use super::*;

pub(super) fn audio_db_short(db: f32) -> String {
    let s = if db <= -99.0 {
        "-inf".to_string()
    } else {
        format!("{db:.0}")
    };
    format!("{s:>4}")
}

pub(super) fn audio_peak_color(eng: &Engine, db: f32) -> u32 {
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

pub(super) fn audio_count_short(n: u64) -> String {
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

pub(super) fn draw_audio_bar(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, frac: f32) {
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

pub(super) fn draw_right_text(f: &mut Frame, right_x: i32, y: i32, s: &str, col: u32) {
    let w = s.chars().count() as i32 * 8;
    f.text(right_x - w, y, s, col);
}

pub(super) fn draw_audio_strip(f: &mut Frame, eng: &Engine, spots: &mut Vec<Hotspot>) {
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

pub(super) fn draw_mixer_fader(f: &mut Frame, x: i32, y: i32, w: i32, value: u8, max: u8) {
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
fn draw_mixer_pan_bar(f: &mut Frame, x: i32, y: i32, w: i32, pan: u8, max: u8) {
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

fn draw_sidebar_instruments(f: &mut Frame, app: &App, module: &Module, spots: &mut Vec<Hotspot>) {
    let ox = SIDEBAR_X + 2;
    let oy = SIDEBAR_INSTRUMENTS_Y;
    let ow = SIDEBAR_W - 4;
    let oh = SIDEBAR_INSTRUMENTS_H;
    let total_instruments = module.instruments.len().min(MAX_INSTRUMENTS).max(1);
    let lanes = module.instrument_lanes();
    let has_groups = !module.instrument_groups.is_empty();
    let total_lanes = lanes.len().max(1);
    let visible = SIDEBAR_INSTRUMENTS_VISIBLE;
    let selected_idx =
        (app.selected_instrument.saturating_sub(1) as usize).min(total_instruments - 1);
    let scroll = if has_groups {
        let focus = app.sidebar_instrument_focus_lane(module);
        visible_scroll_offset(app.side_instr_scroll, focus, total_lanes, visible)
    } else {
        app.side_instr_scroll
            .min(total_instruments.saturating_sub(visible))
    };
    let title = if has_groups {
        let gcount = module.instrument_groups.len();
        format!("INSTRUMENTS {:02X} +{}G", total_instruments, gcount)
    } else {
        format!(
            "INSTRUMENTS {:02X}-{:02X}/{:02X}",
            scroll + 1,
            (scroll + visible).min(total_instruments),
            total_instruments
        )
    };
    f.panel(ox, oy, ow, oh, &title, YELLOW);
    let add_x = ox + ow - 40;
    let del_x = ox + ow - 24;
    let btn_y = oy + 1;
    f.button(add_x, btn_y, 14, 10, "+", LGRAY, 0x000066, false);
    spot(spots, add_x, btn_y, 14, 10, Action::OpenAddInstrument);
    f.button(del_x, btn_y, 14, 10, "-", LGRAY, 0x000066, false);
    spot(spots, del_x, btn_y, 14, 10, Action::RemoveInstrument);
    let ly = oy + 12;
    let rh = SIDEBAR_INSTRUMENTS_ROW_H;
    let row_x = ox + 2;
    let row_w = ow - 14;
    let selected_set = app.instrument_selection_within(total_instruments);
    let multi_selected = selected_set.len() > 1;
    for i in 0..visible {
        let lane_idx = scroll + i;
        let Some(lane) = lanes.get(lane_idx).copied() else {
            break;
        };
        let ry = ly + i as i32 * rh;
        match lane {
            InstrumentLane::Group(gi) => {
                let Some(group) = module.instrument_groups.get(gi) else {
                    continue;
                };
                let selected = app.selected_instrument_group == Some(gi);
                let accent = super::pattern::group_accent(gi);
                let bg = if selected {
                    0x1B2A55
                } else {
                    mix_rgb(0x0E1C33, accent, 0.16)
                };
                f.fill(row_x, ry, row_w, rh, bg);
                f.fill(
                    row_x,
                    ry,
                    2,
                    rh,
                    if selected {
                        YELLOW
                    } else {
                        mix_rgb(accent, BLACK, 0.25)
                    },
                );
                f.hline(
                    row_x,
                    ry + rh - 1,
                    row_w,
                    if selected {
                        YELLOW
                    } else {
                        mix_rgb(accent, BLACK, 0.45)
                    },
                );
                f.text(
                    row_x + 4,
                    ry,
                    if group.collapsed { ">" } else { "v" },
                    if selected { YELLOW } else { accent },
                );
                f.text_lim(
                    row_x + 15,
                    ry,
                    &group.name,
                    if selected { YELLOW } else { WHITE },
                    20,
                );
                let rng = format!("{:02X}-{:02X}", group.start + 1, group.start + group.count);
                f.text(
                    row_x + row_w - 44,
                    ry,
                    &rng,
                    if selected {
                        YELLOW
                    } else {
                        mix_rgb(accent, WHITE, 0.25)
                    },
                );
                spot(
                    spots,
                    row_x,
                    ry,
                    row_w,
                    rh,
                    Action::InstrumentGroupSelect(gi),
                );
                spot(spots, row_x, ry, 14, rh, Action::InstrumentGroupToggle(gi));
            }
            InstrumentLane::Instrument(idx) => {
                let ins = &module.instruments[idx];
                let sel = idx == selected_idx;
                let in_range = multi_selected && selected_set.contains(&idx);
                let member_group = module.instrument_group_at(idx).and_then(|gi| {
                    module
                        .instrument_groups
                        .get(gi)
                        .filter(|g| !g.collapsed)
                        .map(|_| gi)
                });
                let has_any = ins.has_samples()
                    || !ins.name.is_empty()
                    || ins.samples.iter().any(|s| !s.name.is_empty());
                let mut bg = if i % 2 == 0 { 0x000C1C } else { PANEL_BG };
                if let Some(gi) = member_group {
                    bg = mix_rgb(bg, super::pattern::group_accent(gi), 0.10);
                }
                if in_range {
                    bg = 0x0D2B55;
                }
                if sel {
                    bg = CURSOR_BG;
                }
                f.fill(row_x, ry, row_w, rh, bg);
                let stripe = if sel {
                    Some(YELLOW)
                } else if let Some(gi) = member_group {
                    Some(mix_rgb(super::pattern::group_accent(gi), BLACK, 0.25))
                } else if in_range {
                    Some(LBLUE)
                } else {
                    None
                };
                if let Some(col) = stripe {
                    f.fill(row_x, ry, 2, rh, col);
                }
                let marker = if sel { ">" } else { " " };
                let display_name = if !ins.name.is_empty() {
                    ins.name.as_str()
                } else if let Some(s) = ins.samples.iter().find(|s| !s.name.is_empty()) {
                    s.name.as_str()
                } else if ins.has_samples() {
                    "(unnamed)"
                } else {
                    "--"
                };
                let sc = if ins.has_samples() {
                    let n = ins.samples.iter().filter(|s| !s.data.is_empty()).count();
                    format!("{:>2}s", n)
                } else {
                    "   ".to_string()
                };
                let txt = format!(
                    "{} {:02X} {:<22} {}",
                    marker,
                    idx + 1,
                    take_chars(display_name, 22),
                    sc
                );
                let col = if sel {
                    YELLOW
                } else if in_range {
                    WHITE
                } else if has_any {
                    LGRAY
                } else {
                    DGRAY
                };
                f.text(ox + 5, ry, &txt, col);
                // Compact color dot marking live generator / SID instruments
                // (plain audio samples leave the gap blank).
                let badge_col = if ins.sid.is_some()
                    || ins.samples.iter().any(|s| {
                        s.generator
                            .as_deref()
                            .is_some_and(|p| p.model == crate::synth::SoundModel::Sid)
                    }) {
                    Some(LMAGENTA)
                } else if ins.samples.iter().any(|s| {
                    s.generator
                        .as_deref()
                        .is_some_and(|p| p.model == crate::synth::SoundModel::Acid)
                }) {
                    Some(LGREEN)
                } else if ins.samples.iter().any(|s| {
                    s.generator
                        .as_deref()
                        .is_some_and(|p| p.model == crate::synth::SoundModel::Synth)
                }) {
                    Some(LCYAN)
                } else if ins.samples.iter().any(|s| {
                    s.generator
                        .as_deref()
                        .is_some_and(|p| p.model == crate::synth::SoundModel::Drum)
                }) {
                    Some(0xFF8833)
                } else if ins.samples.iter().any(|s| {
                    s.generator
                        .as_deref()
                        .is_some_and(|p| p.model == crate::synth::SoundModel::Fx)
                }) {
                    Some(YELLOW)
                } else {
                    None
                };
                if let Some(bc) = badge_col {
                    f.fill(row_x + row_w - 28, ry + 2, 3, 4, bc);
                }
                spot(spots, row_x, ry, row_w, rh, Action::InstrumentSelect(idx));
            }
        }
    }
    if let Some(drag) = app.instrument_drag {
        if drag.active {
            if let Some(src_lane) = lanes
                .iter()
                .position(|lane| matches!(lane, InstrumentLane::Instrument(i) if *i == drag.from))
            {
                if src_lane >= scroll && src_lane < scroll + visible {
                    let sy = ly + (src_lane - scroll) as i32 * rh;
                    f.rect(row_x, sy, row_w, rh, LCYAN);
                }
            }
            if let Some(target) = drag.target {
                if target.lane >= scroll && target.lane < scroll + visible {
                    let ty = ly + (target.lane - scroll) as i32 * rh;
                    f.rect(row_x, ty, row_w, rh, YELLOW);
                }
                let list_top = ly;
                let list_bottom = ly + visible as i32 * rh;
                if target.line_y >= list_top && target.line_y <= list_bottom {
                    let yy = (target.line_y - 1).clamp(list_top, list_bottom - 2);
                    f.hline(row_x, yy, row_w, YELLOW);
                    f.hline(row_x, yy + 1, row_w, YELLOW);
                }
            }
        }
    }
    f.scrollbar_v(
        SIDEBAR_INSTRUMENTS_SCROLL_X,
        SIDEBAR_INSTRUMENTS_SCROLL_Y,
        SIDEBAR_INSTRUMENTS_SCROLL_W,
        SIDEBAR_INSTRUMENTS_SCROLL_H,
        if has_groups {
            total_lanes
        } else {
            total_instruments
        },
        visible,
        scroll,
    );
}

pub(super) fn draw_sidebar(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    f.fill(SIDEBAR_X, SIDEBAR_Y, SIDEBAR_W, SIDEBAR_H, 0x00000C);
    f.vline(SIDEBAR_X, SIDEBAR_Y, SIDEBAR_H, PANEL_LINE);

    let ox = SIDEBAR_X + 2;
    let ow = SIDEBAR_W - 4;
    draw_sidebar_instruments(f, app, module, spots);

    draw_audio_strip(f, eng, spots);

    // ---- Mixer ----------------------------------------------------------
    let my = SIDEBAR_MIXER_Y;
    let mh = SIDEBAR_MIXER_H;
    let channels = module.channels.max(1);
    let pages = channels.div_ceil(SIDEBAR_MIX_CHANNELS).max(1);
    let page = app.ch_page.min(pages - 1);
    let first = page * SIDEBAR_MIX_CHANNELS;
    let last = (first + SIDEBAR_MIX_CHANNELS).min(channels);
    f.panel(
        ox,
        my,
        ow,
        mh,
        &format!("MIXER CH {}-{}/{}", first + 1, last, channels),
        YELLOW,
    );
    // Strip mode buttons: volume / pan-balance / stereo width.
    let mode_w = 38;
    let mode_y = my + 1;
    for (i, (mode, label)) in [
        (MixerMode::Volume, "VOL"),
        (MixerMode::Pan, "PAN"),
        (MixerMode::Width, "WID"),
    ]
    .into_iter()
    .enumerate()
    {
        let bx = ox + ow - 2 - (3 - i as i32) * mode_w;
        let active = app.mixer_mode == mode;
        f.button(
            bx,
            mode_y,
            mode_w - 2,
            10,
            label,
            if active { YELLOW } else { LCYAN },
            if active { 0x102850 } else { 0x000044 },
            active,
        );
        spot(spots, bx, mode_y, mode_w - 2, 10, Action::MixerMode(mode));
    }
    for slot in 0..SIDEBAR_MIX_CHANNELS {
        let ch = first + slot;
        if ch >= channels {
            break;
        }
        let ry = SIDEBAR_MIX_Y + slot as i32 * SIDEBAR_MIX_ROW_H;
        if slot % 2 == 0 {
            f.fill(ox + 2, ry, ow - 4, SIDEBAR_MIX_ROW_H - 1, 0x060C1C);
        }
        let muted = eng.mute.get(ch).copied().unwrap_or(false);
        let soloed = eng.solo.get(ch).copied().unwrap_or(false);
        let num_col = if muted {
            RED
        } else if soloed {
            YELLOW
        } else if app.screen == Screen::Pattern && ch == app.cursor_channel {
            WHITE
        } else {
            LCYAN
        };
        f.text(SIDEBAR_MIX_CH_X, ry + 4, &format!("{:02}", ch + 1), num_col);
        let (ntxt, ncol) = if eng.playing && eng.channel_is_active(ch) {
            let n = eng.channel_note(ch);
            if n > 0 && n < NOTE_OFF {
                (note_to_string(n), LGRAY)
            } else {
                ("...".into(), DGRAY)
            }
        } else {
            ("...".into(), DGRAY)
        };
        f.text(SIDEBAR_MIX_NOTE_X, ry + 4, &ntxt, ncol);
        let ins = eng.channel_instrument(ch);
        f.text(
            SIDEBAR_MIX_INS_X,
            ry + 4,
            &format!("I{:02X}", ins),
            if ins > 0 { LGRAY } else { DGRAY },
        );
        let vol = eng.channel_volume.get(ch).copied().unwrap_or(100);
        let (value_txt, vcol, bar_value, bar_max) = match app.mixer_mode {
            MixerMode::Volume => {
                let col = if vol == 0 {
                    DGRAY
                } else if muted {
                    RED
                } else if vol > 100 {
                    YELLOW
                } else if vol < 100 {
                    LBLUE
                } else {
                    LGRAY
                };
                (vol, col, vol, MAX_CHANNEL_VOLUME)
            }
            MixerMode::Pan => {
                let pan = eng
                    .channel_pan
                    .get(ch)
                    .copied()
                    .unwrap_or(DEFAULT_CHANNEL_PAN);
                let col = if muted {
                    RED
                } else if pan == DEFAULT_CHANNEL_PAN {
                    LGRAY
                } else if pan < DEFAULT_CHANNEL_PAN {
                    LBLUE
                } else {
                    YELLOW
                };
                (pan, col, pan, MAX_CHANNEL_PAN)
            }
            MixerMode::Width => {
                let width = eng
                    .channel_width
                    .get(ch)
                    .copied()
                    .unwrap_or(DEFAULT_CHANNEL_WIDTH);
                let col = if muted {
                    RED
                } else if width > DEFAULT_CHANNEL_WIDTH {
                    YELLOW
                } else if width < DEFAULT_CHANNEL_WIDTH {
                    LBLUE
                } else {
                    LGRAY
                };
                (width, col, width, MAX_CHANNEL_WIDTH)
            }
        };
        f.text(
            SIDEBAR_MIX_VOL_TEXT_X,
            ry + 4,
            &format!("{:3}", value_txt),
            vcol,
        );
        spot(
            spots,
            SIDEBAR_MIX_VOL_TEXT_X,
            ry,
            SIDEBAR_MIX_VOL_TEXT_W,
            SIDEBAR_MIX_ROW_H,
            Action::MixerVolumeReset(ch),
        );
        if app.mixer_mode == MixerMode::Pan {
            draw_mixer_pan_bar(
                f,
                SIDEBAR_MIX_VOL_BAR_X,
                ry + 4,
                SIDEBAR_MIX_VOL_BAR_W,
                bar_value,
                bar_max,
            );
        } else {
            draw_mixer_fader(
                f,
                SIDEBAR_MIX_VOL_BAR_X,
                ry + 4,
                SIDEBAR_MIX_VOL_BAR_W,
                bar_value,
                bar_max,
            );
        }
        let level = if eng.playing && !eng.is_muted_by_user(ch) {
            eng.vu_l[ch].max(eng.vu_r[ch])
        } else {
            0.0
        };
        f.vu_bar(
            SIDEBAR_MIX_VU_X,
            ry + 5,
            SIDEBAR_MIX_VU_X + SIDEBAR_MIX_VU_W,
            level,
            true,
        );
        f.button(
            SIDEBAR_MIX_MUTE_X,
            ry + 1,
            SIDEBAR_MIX_BTN_W,
            14,
            "M",
            WHITE,
            0x000066,
            muted,
        );
        spot(
            spots,
            SIDEBAR_MIX_MUTE_X,
            ry + 1,
            SIDEBAR_MIX_BTN_W,
            14,
            Action::MixerMute(ch),
        );
        f.button(
            SIDEBAR_MIX_SOLO_X,
            ry + 1,
            SIDEBAR_MIX_BTN_W,
            14,
            "S",
            WHITE,
            0x000066,
            soloed,
        );
        spot(
            spots,
            SIDEBAR_MIX_SOLO_X,
            ry + 1,
            SIDEBAR_MIX_BTN_W,
            14,
            Action::MixerSolo(ch),
        );
    }
    // Master output strip in the panel footer.
    let master = eng.master_volume;
    f.hline(ox + 2, SIDEBAR_MASTER_Y - 1, ow - 4, PANEL_LINE_DIM);
    f.text(SIDEBAR_MIX_CH_X, SIDEBAR_MASTER_Y + 2, "MSTR", YELLOW);
    f.button(
        SIDEBAR_MASTER_DEC_X,
        SIDEBAR_MASTER_Y,
        SIDEBAR_MASTER_STEP_W,
        SIDEBAR_MASTER_H,
        "-",
        WHITE,
        0x000066,
        false,
    );
    spot(
        spots,
        SIDEBAR_MASTER_DEC_X,
        SIDEBAR_MASTER_Y,
        SIDEBAR_MASTER_STEP_W,
        SIDEBAR_MASTER_H,
        Action::MixerMasterStep(-5),
    );
    let mcol = if master == 0 {
        DGRAY
    } else if master > 100 {
        YELLOW
    } else if master < 100 {
        LBLUE
    } else {
        LGRAY
    };
    f.fill(
        SIDEBAR_MASTER_VAL_X,
        SIDEBAR_MASTER_Y + 1,
        SIDEBAR_MASTER_VAL_W,
        SIDEBAR_MASTER_H - 2,
        BLACK,
    );
    f.rect(
        SIDEBAR_MASTER_VAL_X,
        SIDEBAR_MASTER_Y + 1,
        SIDEBAR_MASTER_VAL_W,
        SIDEBAR_MASTER_H - 2,
        PANEL_LINE_DIM,
    );
    f.text(
        SIDEBAR_MASTER_VAL_X + 1,
        SIDEBAR_MASTER_Y + 2,
        &format!("{:3}%", master),
        mcol,
    );
    spot(
        spots,
        SIDEBAR_MASTER_VAL_X,
        SIDEBAR_MASTER_Y,
        SIDEBAR_MASTER_VAL_W,
        SIDEBAR_MASTER_H,
        Action::MixerMasterReset,
    );
    f.button(
        SIDEBAR_MASTER_INC_X,
        SIDEBAR_MASTER_Y,
        SIDEBAR_MASTER_STEP_W,
        SIDEBAR_MASTER_H,
        "+",
        WHITE,
        0x000066,
        false,
    );
    spot(
        spots,
        SIDEBAR_MASTER_INC_X,
        SIDEBAR_MASTER_Y,
        SIDEBAR_MASTER_STEP_W,
        SIDEBAR_MASTER_H,
        Action::MixerMasterStep(5),
    );
    draw_mixer_fader(
        f,
        SIDEBAR_MASTER_BAR_X,
        SIDEBAR_MASTER_Y + 2,
        SIDEBAR_MASTER_BAR_W,
        master,
        MAX_MASTER_VOLUME,
    );
    let mfx_on = eng.module.master_fx.enabled;
    f.button(
        SIDEBAR_MASTER_FX_X,
        SIDEBAR_MASTER_Y,
        SIDEBAR_MASTER_FX_W,
        SIDEBAR_MASTER_H,
        "FX",
        if mfx_on { 0xFF8833 } else { LGRAY },
        if mfx_on { 0x381600 } else { 0x000044 },
        mfx_on,
    );
    spot(
        spots,
        SIDEBAR_MASTER_FX_X,
        SIDEBAR_MASTER_Y,
        SIDEBAR_MASTER_FX_W,
        SIDEBAR_MASTER_H,
        Action::OpenMasterFx,
    );

    // ---- Inspector ------------------------------------------------------
    let iy = SIDEBAR_INSPECTOR_Y;
    let ih = SIDEBAR_INSPECTOR_H;
    f.panel(ox, iy, ow, ih, "INSPECTOR", YELLOW);
    let ix = SIDEBAR_X + 8;
    let state_line = if eng.row_preview_active() {
        "PREVIEW"
    } else if eng.transport_playing() {
        if eng.paused {
            match eng.mode {
                PlayMode::Song => "PAUSED SONG",
                PlayMode::Pattern => "PAUSED PTN",
                PlayMode::Jam => "PAUSED JAM",
            }
        } else {
            match eng.mode {
                PlayMode::Song => "PLAY SONG",
                PlayMode::Pattern => "PLAY PTN",
                PlayMode::Jam => "PLAY JAM",
            }
        }
    } else {
        "STOPPED"
    };
    let engine_line = format!(
        "{}  {}",
        if module.linear() {
            "XM-LINEAR"
        } else {
            "PT-AMIGA"
        },
        state_line
    );
    f.text_lim(ix, iy + 14, &engine_line, LGRAY, 38);

    let mut info: Vec<String> = Vec::new();
    let tips: &[&str] = match app.screen {
        Screen::Pattern => {
            let pat_idx = app.current_pattern_index(module);
            let pat = module.pattern_at(pat_idx);
            let rows = pat.map(|p| p.rows).unwrap_or(64);
            let row = app.cursor_row.min(rows.saturating_sub(1));
            let ch = app.cursor_channel.min(module.channels.saturating_sub(1));
            let cell = pat
                .map(|p| p.get(row, ch, module.channels))
                .unwrap_or_default();
            let mut ctext = String::new();
            ctext.extend(note_label(cell.note));
            ctext.extend(cell.instrument_label());
            ctext.extend(cell.volume_label());
            ctext.extend(cell.effect_label());
            let sel_order = app
                .selected_order
                .min(module.orders.len().saturating_sub(1));
            info.push(format!(
                "ORD {:02X}  PAT {:02X}  ROW {:02X}  CH {:02X}",
                sel_order,
                pat_idx,
                row,
                ch + 1
            ));
            info.push(format!(
                "CELL {}  OCT {}  {}",
                ctext,
                app.octave,
                if app.edit_mode { "EDIT" } else { "JAZZ" }
            ));
            let sel_txt = match app.pattern_sel {
                Some(sel) => {
                    let (r0, r1, c0, c1) = sel.bounds();
                    format!("{}x{}", r1 - r0 + 1, c1 - c0 + 1)
                }
                None => "--".into(),
            };
            let clip_txt = match &app.pattern_clip {
                Some(clip) if clip.scope != CopyScope::All => {
                    format!("{}x{} {}", clip.rows, clip.cols, clip.scope.label())
                }
                Some(clip) => format!("{}x{}", clip.rows, clip.cols),
                None => "--".into(),
            };
            info.push(format!(
                "SEL {}  CLIP {}  UNDO {}",
                sel_txt,
                clip_txt,
                app.undo.len()
            ));
            info.push(format!(
                "FOLLOW {}  PAT {}  CP {}",
                if app.follow_playback { "ON" } else { "OFF" },
                rows,
                app.copy_scope.label()
            ));
            &[
                "Shift+Arrows select block",
                "Ctrl+C/X/V block  +Shift track",
                "Ctrl+Shift+F scope Ctrl+E interp",
                "Ctrl+P Tools  Enter FX Assist",
                "Ctrl+H chord  Ctrl+W wrap",
            ]
        }
        Screen::Instrument => {
            let ins_num = app.current_instrument_number();
            let ins = module.instruments.get((ins_num - 1) as usize);
            let n = ins.map(|i| i.samples.len()).unwrap_or(0);
            info.push(format!(
                "INS {:02X}  SAMPLES {}/16  ENV {}",
                ins_num,
                n,
                match app.env_edit {
                    EnvKind::Vol => "VOL",
                    EnvKind::Pan => "PAN",
                }
            ));
            if let Some(i) = ins {
                let env = app.active_env(i);
                info.push(format!(
                    "ENV PTS {}/12  FLAGS {:X}",
                    env.points.len(),
                    env.flags
                ));
                if let Some(s) = i.samples.get(app.selected_sample) {
                    info.push(format!(
                        "SMP {:02X}  {} fr  {} bit  VOL {}",
                        app.selected_sample,
                        s.frames(),
                        s.bits,
                        s.volume
                    ));
                    info.push(format!(
                        "LOOP {:?}  START {}  LEN {}",
                        s.loop_type, s.loop_start, s.loop_length
                    ));
                } else {
                    info.push("No sample selected".into());
                }
            }
            &[
                "Piano keys Z-M / Q-U preview",
                "Click graph: add/drag points",
                "Drag sample map cells",
                "Shift+V/P/E/S/L envelope keys",
                "Ctrl+I or drop audio files",
            ]
        }
        Screen::Sample => {
            let ins_num = app.current_instrument_number();
            let ins = module.instruments.get((ins_num - 1) as usize);
            let n = ins.map(|i| i.samples.len()).unwrap_or(0);
            info.push(format!(
                "INS {:02X}  SMP {}/{}",
                ins_num,
                if n == 0 { 0 } else { app.selected_sample + 1 },
                n
            ));
            if let Some(s) = ins.and_then(|i| i.samples.get(app.selected_sample)) {
                let end = s.loop_start.saturating_add(s.loop_length);
                info.push(format!(
                    "LEN {} fr  {} bit{}",
                    s.frames(),
                    s.bits,
                    if s.is_stereo() { "  STEREO" } else { "" }
                ));
                info.push(format!("LOOP {:?}  {}..{}", s.loop_type, s.loop_start, end));
                match app.wave_sel {
                    Some((a, b)) if b > a => info.push(format!("SEL {}..{} ({} fr)", a, b, b - a)),
                    _ => info.push("SEL none (drag waveform)".into()),
                }
            } else {
                info.push("No sample selected".into());
            }
            &[
                "Piano keys preview sample",
                "Drag waveform to select",
                "Drag top lane to set loop",
                "LoopSel uses selection",
                "Delete clears selection",
            ]
        }
        Screen::Orders => {
            info.push(format!(
                "SPEED {}  BPM {}  GVOL {}",
                module.speed, module.bpm, eng.global_volume
            ));
            info.push(format!(
                "CH {}  PAT {}  ORD {}",
                module.channels,
                module.patterns.len(),
                module.orders.len()
            ));
            let cur_order = app
                .selected_order
                .min(module.orders.len().saturating_sub(1));
            let cur_pat = module.orders.get(cur_order).copied().unwrap_or(0) as usize;
            info.push(format!(
                "SELECTED ORD {:02X} -> P{:02X}",
                cur_order, cur_pat
            ));
            info.push(format!(
                "RESTART ORD {:02X}  {}",
                module.restart_pos,
                if module.linear() { "XM" } else { "PT" }
            ));
            &[
                "Dbl-click pattern opens F2",
                "ARRANGER edits slots/lanes",
                "Ctrl+M exports ProTracker MOD",
                "F5/F6/F7 playback",
            ]
        }
        Screen::Arranger => {
            let total = module.orders.len().max(1);
            let slot = app.selected_order.min(total - 1);
            let ch = app.cursor_channel.min(module.channels.saturating_sub(1));
            let primary = module.pattern_for_order(slot);
            let lane = module.lane_ref(slot, ch);
            let lane_txt = match lane {
                LaneRef::Primary => format!("Primary P{:02X}", primary),
                LaneRef::Off => "OFF".to_string(),
                LaneRef::Pattern(p) => format!("Pattern P{:02X}", p),
            };
            info.push(format!(
                "SLOT {:02X}/{:02X}  PRIMARY P{:02X}",
                slot, total, primary
            ));
            info.push(format!("LANE CH{:02X} -> {}", ch + 1, lane_txt));
            let clip_txt = match &app.arranger_clip {
                Some(clip) => {
                    let ovr = clip
                        .lanes
                        .iter()
                        .filter(|l| !matches!(l, LaneRef::Primary))
                        .count();
                    format!("P{:02X}({}o)", clip.primary, ovr)
                }
                None => "--".to_string(),
            };
            info.push(format!(
                "OVR {}  CH {}  CLIP {}",
                module.arranger_override_count(),
                module.channels,
                clip_txt
            ));
            info.push(format!(
                "STORE: {}",
                if module
                    .path
                    .as_ref()
                    .and_then(|p| p.extension())
                    .map(|e| e.eq_ignore_ascii_case("loomtrak"))
                    .unwrap_or(false)
                {
                    "LOOMTRAK PROJECT"
                } else {
                    "XM/MOD (flatten save)"
                }
            ));
            &[
                "Dbl-click/RClick SLOT menu",
                "Ctrl+C/X/V slot  +Shift ins",
                "Ins dup  Ctrl+Del -slot",
                "Ctrl+Up/Dn move  U to pat",
                "Ctrl+Shift+S save project",
            ]
        }
        Screen::Jam => {
            let total = module.orders.len().max(1);
            let pages = app.jam_page_count(total);
            let page = app.jam_page.min(pages - 1);
            let scale_name = module.scale_name();
            let root_name = JAM_ROOT_NAMES[module.scale_root_pc() as usize];
            info.push(format!(
                "SCALE {} {}  LOCK {}",
                root_name,
                scale_name,
                if module.scale_lock { "ON" } else { "OFF" }
            ));
            info.push(format!(
                "PAGE {}/{}  CLIPS {}  NEXT {}",
                page + 1,
                pages,
                total,
                match eng.queued_jam_order {
                    Some(o) if eng.playing && eng.mode == PlayMode::Jam => format!("{:02X}", o),
                    _ => "--".to_string(),
                }
            ));
            info.push(format!(
                "SELECTED CLIP {:02X}  {:>4}",
                app.selected_order.min(total.saturating_sub(1)),
                if eng.playing && eng.mode == PlayMode::Jam {
                    format!("POS {:02X}", eng.song_pos)
                } else {
                    "IDLE".into()
                }
            ));
            info.push(format!(
                "PREVIEW {}",
                match app.jam_last_note {
                    Some(n) if n > 0 && n < NOTE_OFF => note_to_string(n),
                    _ => "---".to_string(),
                }
            ));
            &[
                "Click=queue Shift+click=launch",
                "Enter launches selected clip",
                "Piano keys preview in scale",
                "Left/Right change clip page",
            ]
        }
        Screen::Grid => {
            if app.grid_setup_visible(module) {
                info.push(format!(
                    "GRID setup  {} instrument{}",
                    module.grids.len(),
                    if module.grids.len() == 1 { "" } else { "s" }
                ));
            } else {
                let grid_idx = app.grid_index.min(module.grids.len() - 1);
                let grid = &module.grids[grid_idx];
                let pat_idx = app.current_pattern_index(module);
                let rows = module
                    .pattern_at(pat_idx)
                    .map(|p| p.rows)
                    .unwrap_or(DEFAULT_ROWS);
                let pages = crate::grid::page_count(rows);
                let page = app.grid_page.min(pages.saturating_sub(1));
                let row =
                    (page * crate::grid::GRID_STEPS + app.grid_row).min(rows.saturating_sub(1));
                info.push(format!(
                    "GRID {}/{} {}  COLS {:02}",
                    grid_idx + 1,
                    module.grids.len(),
                    take_chars(&grid.name, 12),
                    grid.columns.len()
                ));
                info.push(format!(
                    "CH{:02}-CH{:02}  ROW {:02X}",
                    grid.base_channel + 1,
                    grid.end_channel(),
                    row
                ));
            }
            &[
                "F5=grid page F6=full pattern",
                "NOTE=note+scale FX=effects",
                "Right-click=palette popup",
                "Click/drag cells to paint",
                "F1 opens contextual help",
            ]
        }
        Screen::Help => {
            info.push(format!("LoomTrak {}", env!("CARGO_PKG_VERSION")));
            info.push("Dual-engine retro tracker".into());
            info.push(format!("UI logical canvas {}x{}", SCREEN_W, SCREEN_H));
            info.push("Default window 1920x1080".into());
            &[
                "F2-f3 editor screens",
                "F9 open  F10 save XM",
                "F11 WAV  Ctrl+M MOD",
                "Window is resizable (16:9)",
            ]
        }
        Screen::Tutorial => {
            let total = tutorial::step_count();
            let step = app.tutorial_step.min(total.saturating_sub(1));
            let item = &tutorial::STEPS[step];
            info.push(format!("LESSON {:02}/{:02}", step + 1, total));
            info.push(format!("TOPIC {}", take_chars(item.title, 28)));
            if let Some(target) = item.target {
                info.push(format!("OPEN {}", target.title()));
            }
            info.push("Ctrl+T reopens at this step".into());
            &[
                "Left/Right change lesson",
                "Enter next  Esc exit",
                "Open button jumps to editor",
                "Ctrl+T returns to tour",
                "F1 opens contextual help",
            ]
        }
        Screen::Visualizer => {
            info.push(format!("STEREO COR {:+.2}", app.vis.correlation));
            info.push(format!("SPECTRUM {} BANDS", visualizer::SPECTRUM_BARS));
            &[
                "Click a scope to mute it",
                "Ctrl+K opens this screen",
                "Deck SCOPE click: spectrum",
                "F1 opens contextual help",
            ]
        }
    };
    let screen_name = match app.screen {
        Screen::Pattern => "PATTERN",
        Screen::Instrument => "INSTRUMENT",
        Screen::Sample => "SAMPLE",
        Screen::Orders => "SONG",
        Screen::Arranger => "ARRANGER",
        Screen::Grid => "GRID",
        Screen::Jam => "LIVE JAM",
        Screen::Help => "HELP",
        Screen::Tutorial => "TUTORIAL",
        Screen::Visualizer => "VISUALIZER",
    };
    info.insert(0, format!("SCREEN {}", screen_name));
    let text_chars = ((ow - 14) / 8).max(16) as usize;
    for (i, line) in info.iter().take(5).enumerate() {
        f.text_lim(ix, iy + 24 + i as i32 * 10, line, LCYAN, text_chars);
    }
    f.hline(ix, iy + 74, ow - 12, PANEL_LINE_DIM);
    for (i, line) in tips.iter().take(5).enumerate() {
        f.text_lim(ix, iy + 77 + i as i32 * 10, line, 0x446688, text_chars);
    }
    // Global Undo/Redo buttons always available at the bottom of the Inspector.
    let uy = iy + ih - 14;
    let undo_label = format!("UNDO {}  Ctrl+Z", app.undo.len());
    let redo_label = format!("REDO {}  Ctrl+Y", app.redo.len());
    let bw = (ow - 16 - 4) / 2;
    let bx1 = SIDEBAR_X + 8;
    let bx2 = bx1 + bw + 4;
    f.button(
        bx1,
        uy,
        bw,
        12,
        &undo_label,
        if app.can_undo() { LGRAY } else { DGRAY },
        0x000044,
        false,
    );
    spot(spots, bx1, uy, bw, 12, Action::Undo);
    f.button(
        bx2,
        uy,
        bw,
        12,
        &redo_label,
        if app.can_redo() { LGRAY } else { DGRAY },
        0x000044,
        false,
    );
    spot(spots, bx2, uy, bw, 12, Action::Redo);
}
