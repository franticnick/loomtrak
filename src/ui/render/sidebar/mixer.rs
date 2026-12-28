//! Sidebar mixer panel and master output strip.

use super::*;

pub(crate) fn draw_sidebar_mixer(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    spots: &mut Vec<Hotspot>,
    ox: i32,
    ow: i32,
) {
    let module = &eng.module;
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
}
