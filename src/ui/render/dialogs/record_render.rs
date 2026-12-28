//! Audio recording and offline render-to-sample modals.

use super::*;

fn db_text(peak: f32) -> String {
    if peak <= 1e-5 {
        "-inf".to_string()
    } else {
        format!("{:>6.1}", 20.0 * peak.max(1e-6).log10())
    }
}

fn fmt_time(seconds: f64) -> String {
    let total = seconds.max(0.0);
    let mins = (total / 60.0).floor() as u32;
    let secs = total - mins as f64 * 60.0;
    format!("{mins:02}:{secs:05.2}")
}

fn draw_input_meter(f: &mut Frame, x: i32, y: i32, w: i32, label: &str, peak: f32, label_col: u32) {
    f.text(x, y, label, label_col);
    let bx = x + 14;
    let bw = w;
    f.fill(bx, y, bw, 8, 0x000008);
    f.rect(bx, y, bw, 8, PANEL_LINE_DIM);
    let frac = peak.clamp(0.0, 1.0);
    let fill_w = if frac > 0.0 {
        ((bw - 2) as f32 * frac).round().max(1.0) as i32
    } else {
        0
    };
    let col = if frac >= 0.95 {
        LRED
    } else if frac >= 0.70 {
        YELLOW
    } else {
        LGREEN
    };
    if fill_w > 0 {
        f.fill(bx + 1, y + 1, fill_w, 6, col);
    }
    let db = db_text(peak);
    f.text(
        bx + bw + 6,
        y,
        &format!("{db} dBFS"),
        if peak <= 1e-5 { DGRAY } else { col },
    );
}

pub(in crate::ui::render) fn draw_audio_record_modal(
    f: &mut Frame,
    app: &App,
    state: &AudioRecordState,
    spots: &mut Vec<Hotspot>,
) {
    let device_count = state.devices.len();
    let (x, y, w, h) = record_modal_rect(device_count);
    let rows = device_count + 1;
    let visible_rows = rows.min(RECORD_DEVICES_VISIBLE);
    let grid_mode = app.grid_record_intent;
    modal_frame(
        f,
        spots,
        x,
        y,
        w,
        h,
        if grid_mode {
            "RECORD AUDIO - NEW GRID"
        } else {
            "RECORD AUDIO"
        },
    );

    let recorder = app.recorder.as_ref();
    // Stream line: device, rate, channel layout.
    f.text(x + 14, y + 23, "INPUT", LBLUE);
    if let Some(rec) = recorder {
        let info = rec.info();
        f.text_lim(
            x + 58,
            y + 23,
            &info.label(),
            LGREEN,
            ((w - 72) / 8) as usize,
        );
    } else {
        f.text_lim(
            x + 58,
            y + 23,
            "no input stream open",
            YELLOW,
            ((w - 72) / 8) as usize,
        );
    }

    // ---- Input device list ------------------------------------------------
    f.text(x + 14, y + 42, "INPUT DEVICE", LBLUE);
    f.hline(x + 110, y + 46, w - 124, PANEL_LINE_DIM);
    f.button(x + w - 88, y + 38, 74, 16, "RESCAN", WHITE, 0x000044, false);
    spot(spots, x + w - 88, y + 38, 74, 16, Action::RecorderRescan);

    let (lx, ly, lw, lh) = record_device_list_rect(device_count);
    f.fill(lx, ly, lw, lh, 0x000008);
    f.rect(lx, ly, lw, lh, PANEL_LINE_DIM);
    let scroll = state.scroll.min(rows.saturating_sub(visible_rows));
    for i in 0..RECORD_DEVICES_VISIBLE {
        let idx = scroll + i;
        if idx >= rows {
            break;
        }
        let ry = ly + 1 + i as i32 * RECORD_DEVICE_ROW_H;
        let name = if idx == 0 {
            "System default"
        } else {
            state.devices[idx - 1].name.as_str()
        };
        let selected = state.device_row == idx;
        let row_bg = if selected {
            0x1B4076
        } else if i % 2 == 0 {
            0x000818
        } else {
            0x000A14
        };
        f.fill(lx + 1, ry, lw - 2, RECORD_DEVICE_ROW_H - 1, row_bg);
        if selected {
            f.text(lx + 5, ry + 4, ">", YELLOW);
        }
        f.text_lim(
            lx + 16,
            ry + 4,
            name,
            if selected {
                YELLOW
            } else if idx == 0 {
                LCYAN
            } else {
                LGRAY
            },
            ((lw - 28) / 8) as usize,
        );
        spot(
            spots,
            lx,
            ry,
            lw - 2,
            RECORD_DEVICE_ROW_H,
            Action::RecorderDeviceSelect(idx),
        );
    }
    if let Some((sx, sy, sw, sh)) = record_device_scrollbar_rect(device_count) {
        f.scrollbar_v(sx, sy, sw, sh, rows, visible_rows, scroll);
    }

    // Message / status line.
    let message_col = if recorder.is_some() {
        if state.recording {
            LRED
        } else {
            LGRAY
        }
    } else {
        LRED
    };
    let msg = if state.message.is_empty() {
        "Select an input device, then start recording."
    } else {
        state.message.as_str()
    };
    f.text_lim(
        x + 14,
        ly + lh + 7,
        msg,
        message_col,
        ((w - 28) / 8) as usize,
    );

    // ---- Live meter + timer cards ----------------------------------------
    let panel_y = ly + lh + 20;
    let panel_h = 48;
    let (peak_l, peak_r) = recorder.map_or((0.0, 0.0), |rec| rec.peaks());
    let seconds = recorder.map_or(0.0, |rec| rec.seconds());
    let frames = recorder.map_or(0, |rec| rec.frames());

    f.fill(x + 14, panel_y, 356, panel_h, 0x000010);
    f.rect(x + 14, panel_y, 356, panel_h, PANEL_LINE_DIM);
    f.text(x + 20, panel_y + 4, "INPUT LEVELS", LBLUE);
    draw_input_meter(f, x + 20, panel_y + 16, 225, "L", peak_l, LCYAN);
    draw_input_meter(f, x + 20, panel_y + 31, 225, "R", peak_r, LGREEN);

    f.fill(x + 378, panel_y, 248, panel_h, 0x000010);
    f.rect(x + 378, panel_y, 248, panel_h, PANEL_LINE_DIM);
    f.text(x + 384, panel_y + 4, "TIME", LBLUE);
    let time_col = if state.recording {
        LRED
    } else if recorder.is_some() {
        YELLOW
    } else {
        DGRAY
    };
    f.fill(x + 384, panel_y + 17, 96, 16, 0x000008);
    f.rect(x + 384, panel_y + 17, 96, 16, PANEL_LINE_DIM);
    f.text(x + 392, panel_y + 21, &fmt_time(seconds), time_col);
    f.text(x + 490, panel_y + 21, "FRAMES", DGRAY);
    f.text(
        x + 490,
        panel_y + 33,
        &format!("{frames}"),
        if recorder.is_some() { LGRAY } else { DGRAY },
    );

    // ---- Destination ------------------------------------------------------
    let dest_label_y = panel_y + panel_h + 12;
    f.text(x + 14, dest_label_y, "DESTINATION", LBLUE);
    f.hline(x + 106, dest_label_y + 4, w - 120, PANEL_LINE_DIM);
    let by = dest_label_y + 9;
    f.button(
        x + 14,
        by,
        162,
        22,
        "NEW INSTRUMENT",
        if state.target_new || grid_mode {
            YELLOW
        } else {
            LGRAY
        },
        0x000044,
        state.target_new || grid_mode,
    );
    spot(spots, x + 14, by, 162, 22, Action::RecorderSetTarget(true));
    f.button(
        x + 182,
        by,
        190,
        22,
        "CURRENT INSTRUMENT",
        if grid_mode {
            DGRAY
        } else if state.target_new {
            LGRAY
        } else {
            YELLOW
        },
        0x000044,
        !state.target_new && !grid_mode,
    );
    spot(
        spots,
        x + 182,
        by,
        190,
        22,
        Action::RecorderSetTarget(false),
    );
    let slice_label = if state.slice_after {
        "SLICE AFTER: ON"
    } else {
        "SLICE AFTER: OFF"
    };
    f.button(
        x + 378,
        by,
        248,
        22,
        slice_label,
        if state.slice_after || grid_mode {
            YELLOW
        } else {
            LGRAY
        },
        0x000044,
        state.slice_after || grid_mode,
    );
    spot(
        spots,
        x + 378,
        by,
        248,
        22,
        Action::RecorderToggleSliceAfter,
    );

    let target_note = if grid_mode {
        "GRID mode: new instrument -> Slice -> Instrument Group + GRID."
    } else {
        match (state.target_new, state.slice_after) {
            (true, true) => "New instrument; Slice planner opens after stopping.",
            (true, false) => "New instrument with this take (undoable).",
            (false, true) => "Current instrument; Slice planner opens after stopping.",
            (false, false) => "Adds the take as a sample on the current instrument.",
        }
    };
    f.text_lim(x + 14, by + 28, target_note, LGRAY, ((w - 28) / 8) as usize);

    // ---- Record toggle + close -------------------------------------------
    let ready = recorder.is_some();
    let opening = app.recorder_opening();
    let (btn_label, btn_col) = if state.recording {
        if grid_mode {
            ("STOP & SLICE TO GRID [Enter]", LRED)
        } else if state.slice_after {
            ("STOP & SLICE [Enter]", LRED)
        } else {
            ("STOP & ADD [Enter]", LRED)
        }
    } else if ready {
        if grid_mode {
            ("START GRID RECORDING [Enter]", LGREEN)
        } else {
            ("START RECORDING [Enter]", LGREEN)
        }
    } else if opening {
        ("OPENING INPUT...", YELLOW)
    } else {
        ("NO INPUT DEVICE [Enter]", DGRAY)
    };
    let btx = x + w / 2 - 150;
    let bty = y + h - 68;
    f.button(
        btx,
        bty,
        300,
        24,
        btn_label,
        btn_col,
        0x000044,
        state.recording,
    );
    spot(spots, btx, bty, 300, 24, Action::RecorderToggle);
    f.button(
        x + w - 118,
        bty + 3,
        104,
        18,
        "CLOSE [Esc]",
        LGRAY,
        0x000044,
        false,
    );
    spot(
        spots,
        x + w - 118,
        bty + 3,
        104,
        18,
        Action::AudioRecordClose,
    );

    f.text_lim(
        x + 14,
        y + h - 22,
        "Enter rec  Up/Dn device  R rescan  T target  S slice-after  Esc close",
        0x6688AA,
        ((w - 28) / 8) as usize,
    );
}

pub(in crate::ui::render) fn draw_sample_render_modal(
    f: &mut Frame,
    eng: &Engine,
    state: &SampleRenderState,
    spots: &mut Vec<Hotspot>,
) {
    let w = 560;
    let h = 312;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, "RENDER TO SAMPLE");

    f.text(
        x + 14,
        y + 23,
        "Bounce audio offline at 44.1 kHz stereo into a normal sample.",
        LGRAY,
    );

    // ---- Scope ------------------------------------------------------------
    f.text(x + 14, y + 41, "SCOPE", LBLUE);
    f.hline(x + 62, y + 45, w - 76, PANEL_LINE_DIM);
    let modes = [
        (SampleRenderScope::Pattern, 0, 114),
        (SampleRenderScope::Channel, 118, 110),
        (SampleRenderScope::Song, 232, 86),
    ];
    for (scope, ox, bw) in modes {
        let active = state.scope == scope;
        f.button(
            x + 14 + ox,
            y + 52,
            bw,
            18,
            scope.label(),
            if active { YELLOW } else { LGRAY },
            0x000044,
            active,
        );
        spot(
            spots,
            x + 14 + ox,
            y + 52,
            bw,
            18,
            Action::SampleRenderScope(scope.index()),
        );
    }
    let channels = eng.module.channels.max(1);
    let row_desc = match state.scope {
        SampleRenderScope::Pattern => "Current pattern through the live mixer and mute/solo.",
        SampleRenderScope::Channel => {
            "Only this channel is audible; fader, pan and width are kept."
        }
        SampleRenderScope::Song => {
            "Whole order list once with mixer and arranger lanes (max 2:00)."
        }
    };
    f.text_lim(x + 14, y + 78, row_desc, LGRAY, ((w - 28) / 8) as usize);

    // ---- Channel selector ------------------------------------------------
    let cy = y + 96;
    let ch_active = state.scope == SampleRenderScope::Channel;
    f.text(
        x + 14,
        cy + 3,
        "CHANNEL",
        if ch_active { LBLUE } else { DGRAY },
    );
    let ch = (state.channel + 1).min(channels);
    f.button(
        x + 110,
        cy,
        22,
        16,
        "<",
        if ch_active { WHITE } else { DGRAY },
        0x000044,
        false,
    );
    spot(spots, x + 110, cy, 22, 16, Action::SampleRenderChannel(-1));
    f.fill(x + 136, cy, 64, 16, 0x000008);
    f.rect(
        x + 136,
        cy,
        64,
        16,
        if ch_active { YELLOW } else { PANEL_LINE_DIM },
    );
    let ch_label = format!("CH {:02X}/{:02X}", ch, channels);
    f.text(
        x + 136 + (64 - ch_label.chars().count() as i32 * 8) / 2,
        cy + 4,
        &ch_label,
        if ch_active { YELLOW } else { DGRAY },
    );
    f.button(
        x + 204,
        cy,
        22,
        16,
        ">",
        if ch_active { WHITE } else { DGRAY },
        0x000044,
        false,
    );
    spot(spots, x + 204, cy, 22, 16, Action::SampleRenderChannel(1));
    let ch_note = if ch_active {
        "Up/Down changes channel."
    } else {
        "Pick CHANNEL scope to isolate one."
    };
    f.text(x + 238, cy + 4, ch_note, 0x557799);

    // ---- Destination ------------------------------------------------------
    let ty = y + 126;
    f.text(x + 14, ty, "DESTINATION", LBLUE);
    f.hline(x + 106, ty + 4, w - 120, PANEL_LINE_DIM);
    f.button(
        x + 14,
        ty + 10,
        152,
        18,
        "NEW INSTRUMENT",
        if state.target_new { YELLOW } else { LGRAY },
        0x000044,
        state.target_new,
    );
    spot(
        spots,
        x + 14,
        ty + 10,
        152,
        18,
        Action::SampleRenderSetTarget(true),
    );
    f.button(
        x + 172,
        ty + 10,
        176,
        18,
        "CURRENT INSTRUMENT",
        if state.target_new { LGRAY } else { YELLOW },
        0x000044,
        !state.target_new,
    );
    spot(
        spots,
        x + 172,
        ty + 10,
        176,
        18,
        Action::SampleRenderSetTarget(false),
    );

    // ---- Output options ---------------------------------------------------
    let oy = y + 166;
    f.text(x + 14, oy, "OUTPUT", LBLUE);
    f.hline(x + 70, oy + 4, w - 84, PANEL_LINE_DIM);
    f.button(
        x + 14,
        oy + 10,
        138,
        18,
        &format!("NORMALIZE: {}", if state.normalize { "ON" } else { "OFF" }),
        if state.normalize { YELLOW } else { LGRAY },
        0x000044,
        state.normalize,
    );
    spot(
        spots,
        x + 14,
        oy + 10,
        138,
        18,
        Action::SampleRenderToggleNormalize,
    );
    f.text(
        x + 162,
        oy + 15,
        if state.normalize {
            "Peak scaled to 0.95 after end fade."
        } else {
            "Keeps mix level (normalize later)."
        },
        0x6688AA,
    );

    // ---- Summary / message ------------------------------------------------
    let sy = y + 206;
    let dest_note = if state.target_new {
        "Result becomes a new instrument (undoable)."
    } else {
        "Result is added as a new sample in the current instrument."
    };
    f.text(x + 14, sy, dest_note, LGRAY);
    if !state.message.is_empty() {
        f.text_lim(
            x + 14,
            sy + 14,
            &state.message,
            if state.message.starts_with("Rendering") {
                YELLOW
            } else {
                LRED
            },
            ((w - 28) / 8) as usize,
        );
    }

    // ---- Actions ----------------------------------------------------------
    let by = y + h - 56;
    f.button(x + 14, by, 168, 22, "RENDER [Enter]", WHITE, 0x000066, true);
    spot(spots, x + 14, by, 168, 22, Action::SampleRenderConfirm);
    f.button(
        x + w - 158,
        by,
        144,
        22,
        "CANCEL [Esc]",
        WHITE,
        0x000044,
        false,
    );
    spot(spots, x + w - 158, by, 144, 22, Action::SampleRenderCancel);
    f.text(
        x + 14,
        y + h - 20,
        "Left/Right scope  Up/Down ch  T target  N norm  Enter render",
        0x6688AA,
    );
}
