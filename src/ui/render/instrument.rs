//! Rendering helpers extracted from the monolithic render module.

use super::*;

pub(super) fn draw_instrument(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    let ins_num = app.current_instrument_number();
    let ins = &module.instruments[(ins_num - 1) as usize];

    // Left panel.
    f.fill(2, 145, 318, 241, PANEL_BG);
    f.rect(2, 145, 318, 241, PANEL_LINE);
    f.text(8, 150, &format!("INS {:02X}/80", ins_num), YELLOW);
    f.button(84, 148, 16, 12, "<", LGRAY, 0x000066, false);
    spot(spots, 84, 148, 16, 12, Action::InstrPrev);
    let iname = if ins.name.is_empty() {
        "(unnamed)"
    } else {
        &ins.name
    };
    f.text_lim(
        102,
        150,
        iname,
        if ins.name.is_empty() { DGRAY } else { WHITE },
        15,
    );
    f.button(230, 148, 16, 12, ">", LGRAY, 0x000066, false);
    spot(spots, 230, 148, 16, 12, Action::InstrNext);
    f.button(250, 148, 64, 12, "Rename", LGRAY, 0x000066, false);
    spot(spots, 250, 148, 64, 12, Action::RenameInstrument);

    // Envelope selector / flags.
    let (env_flags, env_pts_len) = {
        let env = app.active_env(ins);
        (env.flags, env.points.len())
    };
    let by = 163;
    f.button(
        8,
        by,
        40,
        14,
        "VOL",
        WHITE,
        0x000066,
        app.env_edit == EnvKind::Vol,
    );
    spot(spots, 8, by, 40, 14, Action::EnvSelect(EnvKind::Vol));
    f.button(
        50,
        by,
        40,
        14,
        "PAN",
        WHITE,
        0x000066,
        app.env_edit == EnvKind::Pan,
    );
    spot(spots, 50, by, 40, 14, Action::EnvSelect(EnvKind::Pan));
    f.button(96, by, 40, 14, "ON", LGRAY, 0x000066, env_flags & 1 != 0);
    spot(
        spots,
        96,
        by,
        40,
        14,
        Action::EnvToggle(app.env_edit, EnvelopeFlag::On as u8),
    );
    f.button(138, by, 44, 14, "SUS", LGRAY, 0x000066, env_flags & 2 != 0);
    spot(
        spots,
        138,
        by,
        44,
        14,
        Action::EnvToggle(app.env_edit, EnvelopeFlag::Sustain as u8),
    );
    f.button(184, by, 48, 14, "LOOP", LGRAY, 0x000066, env_flags & 4 != 0);
    spot(
        spots,
        184,
        by,
        48,
        14,
        Action::EnvToggle(app.env_edit, EnvelopeFlag::Loop as u8),
    );
    f.text(242, by + 3, &format!("PTS {}/12", env_pts_len), LBLUE);

    // Envelope graph.
    let gx = INS_GRAPH_X;
    let gy = INS_GRAPH_Y;
    let gw = INS_GRAPH_W;
    let gh = INS_GRAPH_H;
    let ticks = env_graph_ticks(ins);
    f.fill(gx, gy, gw, gh, SCOPE_BG);
    f.rect(gx, gy, gw, gh, PANEL_LINE);
    // Grid.
    for k in 0..=4 {
        let tx = ticks * k / 4;
        let (px, _) = env_point_px(ticks, gx, gy, gw, gh, tx, 0);
        f.vline(
            px,
            gy + 2,
            gh - 4,
            if k == 0 || k == 4 { 0x223050 } else { 0x18263C },
        );
        let vy = 64 * k / 4;
        let (_, py) = env_point_px(ticks, gx, gy, gw, gh, 0, vy);
        f.hline(
            gx + 2,
            py,
            gw - 4,
            if k == 2 {
                0x2A3A58
            } else if k == 0 || k == 4 {
                0x223050
            } else {
                0x18263C
            },
        );
    }
    match app.env_edit {
        EnvKind::Vol => {
            draw_env_curve(
                f,
                gx,
                gy,
                gw,
                gh,
                ticks,
                &ins.pan_env,
                EnvKind::Pan,
                false,
                None,
            );
            draw_env_curve(
                f,
                gx,
                gy,
                gw,
                gh,
                ticks,
                &ins.vol_env,
                EnvKind::Vol,
                true,
                app.env_point_sel,
            );
        }
        EnvKind::Pan => {
            draw_env_curve(
                f,
                gx,
                gy,
                gw,
                gh,
                ticks,
                &ins.vol_env,
                EnvKind::Vol,
                false,
                None,
            );
            draw_env_curve(
                f,
                gx,
                gy,
                gw,
                gh,
                ticks,
                &ins.pan_env,
                EnvKind::Pan,
                true,
                app.env_point_sel,
            );
        }
    }
    // Axis legend / empty hint.
    if app.active_env(ins).points.is_empty() {
        f.text_center(
            gx + gw / 2,
            gy + gh / 2 - 4,
            "Click to add envelope points",
            0x557799,
        );
    }
    f.text(gx + 4, gy + gh - 10, &format!("T 0..{}", ticks), 0x446688);
    f.text(gx + gw - 84, gy + 2, "V 0..64", 0x446688);

    // Envelope parameter fields.
    let fy = INS_FIELDS_Y;
    let (sus_f, lps_f, lpe_f) = match app.env_edit {
        EnvKind::Vol => (
            NumField::VolSustain,
            NumField::VolLoopStart,
            NumField::VolLoopEnd,
        ),
        EnvKind::Pan => (
            NumField::PanSustain,
            NumField::PanLoopStart,
            NumField::PanLoopEnd,
        ),
    };
    draw_edit_field(f, spots, app, eng, 8, fy + 2, "SUS", 36, fy, 20, sus_f, 2);
    draw_edit_field(f, spots, app, eng, 66, fy + 2, "LPS", 94, fy, 20, lps_f, 2);
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        124,
        fy + 2,
        "LPE",
        152,
        fy,
        20,
        lpe_f,
        2,
    );
    f.text(184, fy + 2, &format!("PTS {:02}", env_pts_len), DGRAY);
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        236,
        fy + 2,
        "FADE",
        268,
        fy,
        28,
        NumField::Fadeout,
        3,
    );

    // Vibrato row.
    let vy = INS_VIB_Y;
    f.text(8, vy + 2, "VIB", DGRAY);
    let vtype = ["SINE", "SQR", "RAMP+", "RAMP-"][(ins.vibrato.kind & 3) as usize];
    f.button(36, vy, 56, 12, vtype, LGRAY, 0x000066, false);
    spot(spots, 36, vy, 56, 12, Action::VibTypeCycle);
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        100,
        vy + 2,
        "SWP",
        128,
        vy,
        20,
        NumField::VibSweep,
        2,
    );
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        154,
        vy + 2,
        "DEP",
        182,
        vy,
        20,
        NumField::VibDepth,
        2,
    );
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        208,
        vy + 2,
        "RATE",
        240,
        vy,
        20,
        NumField::VibRate,
        2,
    );

    // Sample map.
    f.text(8, 305, "SAMPLE MAP", LBLUE);
    f.text(92, 305, "click=cyc drag=paint", DGRAY);
    f.button(256, 302, 60, 12, "MAP ALL", LGRAY, 0x000066, false);
    spot(spots, 256, 302, 60, 12, Action::SampleMapAll);
    for row in 0..INS_MAP_ROWS {
        for col in 0..INS_MAP_COLS {
            let note_idx = (row * 12 + col) as usize;
            if note_idx >= 96 {
                continue;
            }
            let cx = INS_MAP_X + col * INS_MAP_CW;
            let cy = INS_MAP_Y + row * INS_MAP_CH;
            let map = ins.sample_map[note_idx];
            let exists = (map as usize) < ins.samples.len();
            let selected = exists && map as usize == app.selected_sample;
            let (bg, border) = if selected {
                (0x00142E, 0x3A6FA8)
            } else if exists {
                (0x060E1C, 0x25507A)
            } else {
                (0x080810, 0x1B1E2C)
            };
            let cell_w = INS_MAP_CW - 2;
            f.fill(cx, cy, cell_w, INS_MAP_CH, bg);
            f.rect(cx, cy, cell_w, INS_MAP_CH, border);
            let txt = if ins.samples.is_empty() {
                "..".to_string()
            } else {
                hex(map as u32, 2)
            };
            let colr = if selected {
                YELLOW
            } else if exists {
                LGRAY
            } else {
                DGRAY
            };
            f.text(cx + 1, cy, &txt, colr);
        }
    }

    // Right panel.
    let rpw = MAIN_W - 322 - 4;
    f.fill(322, 145, rpw, 241, PANEL_BG);
    f.rect(322, 145, rpw, 241, PANEL_LINE);
    let legacy_sid = ins.sid.is_some();
    let layer_count = if legacy_sid { 1 } else { ins.samples.len() };
    f.text(328, 150, &format!("LAYERS ({}/16)", layer_count), LBLUE);
    let starter_x = MAIN_W - 8 - 112;
    f.button(
        starter_x,
        146,
        112,
        14,
        "Starter Kit",
        LGRAY,
        0x000066,
        false,
    );
    spot(
        spots,
        starter_x,
        146,
        112,
        14,
        Action::OpenStarterLayerPicker,
    );

    if legacy_sid {
        let x = INS_LIST_X;
        let y = INS_LIST_Y;
        let cell_w = INS_LIST_COL_W - 6;
        f.fill(x, y, cell_w, 12, CURSOR_BG);
        f.rect(x, y, cell_w, 12, YELLOW);
        f.text(x + 3, y + 2, "00", YELLOW);
        let nm = if ins.name.is_empty() {
            "SID Patch"
        } else {
            ins.name.as_str()
        };
        f.text_lim(x + 24, y + 2, nm, YELLOW, 11);
        f.text_lim(x + 118, y + 2, "SID", LGREEN, 6);
        spot(spots, x, y, 148, 12, Action::SampleSelect(0));
    } else if ins.samples.is_empty() {
        f.text(328, 168, "No layers in this instrument yet.", DGRAY);
        f.text(328, 180, "Import audio, or press New to", DGRAY);
        f.text(328, 192, "choose Synth, Drum, FX, SID or", DGRAY);
        f.text(328, 204, "LOOM3.", DGRAY);
    } else {
        for i in 0..ins.samples.len().min(MAX_SAMPLES_PER_INSTRUMENT) {
            let col = i / INS_LIST_ROWS;
            let row = i % INS_LIST_ROWS;
            let x = 326 + col as i32 * INS_LIST_COL_W;
            let y = INS_LIST_Y + row as i32 * INS_LIST_ROW_H;
            let s = &ins.samples[i];
            let selected = i == app.selected_sample;
            let bg = if selected { CURSOR_BG } else { DIM_BG };
            let cell_w = INS_LIST_COL_W - 6;
            f.fill(x, y, cell_w, 12, bg);
            f.rect(
                x,
                y,
                cell_w,
                12,
                if selected { YELLOW } else { PANEL_LINE_DIM },
            );
            let nm = if s.name.is_empty() {
                "(unnamed)"
            } else {
                s.name.as_str()
            };
            let type_tag = s
                .generator
                .as_deref()
                .map(|g| match g.model {
                    crate::synth::SoundModel::Synth => "SY",
                    crate::synth::SoundModel::Drum => "DR",
                    crate::synth::SoundModel::Fx => "FX",
                    crate::synth::SoundModel::Sid => "SD",
                    crate::synth::SoundModel::Acid => "L3",
                })
                .unwrap_or("AU");
            let name_col = if selected {
                YELLOW
            } else if s
                .generator
                .as_deref()
                .is_some_and(|g| g.model == crate::synth::SoundModel::Sid)
            {
                LGREEN
            } else if s
                .generator
                .as_deref()
                .is_some_and(|g| g.model == crate::synth::SoundModel::Acid)
            {
                0xFF8833
            } else if s.generator.is_some() {
                LCYAN
            } else {
                WHITE
            };
            f.text(
                x + 3,
                y + 2,
                &format!("{:02X}", i),
                if selected { YELLOW } else { LBLUE },
            );
            f.text_lim(x + 24, y + 2, nm, name_col, 11);
            f.text_lim(x + 118, y + 2, type_tag, LGRAY, 2);
            spot(spots, x, y, 148, 12, Action::SampleSelect(i));
        }
    }
    // Buttons under sample list.
    let btn_y = 278;
    f.button(326, btn_y, 88, 14, "Import...", LGRAY, 0x000066, false);
    spot(spots, 326, btn_y, 88, 14, Action::SampleImport);
    f.button(418, btn_y, 56, 14, "New", LGRAY, 0x000066, false);
    spot(spots, 418, btn_y, 56, 14, Action::SampleNew);
    f.button(478, btn_y, 56, 14, "Delete", LGRAY, 0x000066, false);
    spot(spots, 478, btn_y, 56, 14, Action::SampleDelete);
    f.button(538, btn_y, 72, 14, "Name", LGRAY, 0x000066, false);
    spot(spots, 538, btn_y, 72, 14, Action::RenameSample);

    // Current sample properties.
    let smp = ins.samples.get(app.selected_sample);
    let ny = 300;
    let nm = smp
        .map(|s| s.name.as_str())
        .unwrap_or("(no sample selected)");
    f.text(328, ny, "NAME", DGRAY);
    f.text_lim(
        372,
        ny,
        if nm.is_empty() { "(unnamed)" } else { nm },
        if smp.is_some() { LCYAN } else { DGRAY },
        22,
    );
    spot(spots, 328, ny - 2, 280, 12, Action::RenameSample);

    draw_edit_field(
        f,
        spots,
        app,
        eng,
        326,
        316,
        "VOL",
        352,
        314,
        28,
        NumField::SmpVolume,
        2,
    );
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        386,
        316,
        "FIN",
        412,
        314,
        20,
        NumField::SmpFinetune,
        2,
    );
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        440,
        316,
        "PAN",
        466,
        314,
        32,
        NumField::SmpPanning,
        3,
    );
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        506,
        316,
        "REL",
        532,
        314,
        40,
        NumField::SmpRelNote,
        4,
    );

    let loop_label = smp.map(|s| s.loop_type.label()).unwrap_or("OFF");
    f.text(326, 334, "LOOP", DGRAY);
    f.button(
        364,
        330,
        44,
        14,
        loop_label,
        LGRAY,
        0x000066,
        smp.map(|s| s.loop_type != LoopType::None).unwrap_or(false),
    );
    spot(spots, 364, 330, 44, 14, Action::SampleLoopCycle);
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        414,
        334,
        "START",
        458,
        332,
        48,
        NumField::SmpLoopStart,
        6,
    );
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        512,
        334,
        "LEN",
        544,
        332,
        48,
        NumField::SmpLoopLength,
        6,
    );

    let bits = smp.map(|s| s.bits).unwrap_or(16);
    f.text(326, 352, "BITS", DGRAY);
    f.button(
        364,
        348,
        44,
        14,
        &format!("{}", bits),
        LGRAY,
        0x000066,
        false,
    );
    spot(spots, 364, 348, 44, 14, Action::SampleBitsCycle);
    if let Some(s) = smp {
        f.text(
            418,
            352,
            &format!(
                "FRAMES {}{}",
                s.frames(),
                if s.is_stereo() { " ST" } else { "" }
            ),
            LGRAY,
        );
    }
    // Instrument/sample workflow actions.
    let wy = 365;
    f.button(326, wy, 60, 14, "New Ins", LGRAY, 0x000066, false);
    spot(spots, 326, wy, 60, 14, Action::NewInstrument);
    f.button(390, wy, 60, 14, "Dup Ins", LGRAY, 0x000066, false);
    spot(spots, 390, wy, 60, 14, Action::DuplicateInstrument);
    f.button(454, wy, 60, 14, "Dup Smp", LGRAY, 0x000066, false);
    spot(spots, 454, wy, 60, 14, Action::SampleDuplicate);
    f.button(518, wy, 86, 14, "To New Ins", LGRAY, 0x000066, false);
    spot(spots, 518, wy, 86, 14, Action::MoveSampleNewInstrument);
}

pub(super) fn draw_preview_waveform(
    f: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    smp: &Sample,
    selection: Option<(usize, usize)>,
    play_frame: Option<f64>,
) {
    if w <= 0 || h <= 0 || smp.data.is_empty() {
        return;
    }
    let len = smp.frames();
    f.fill(x, y, w, h, 0x000810);
    // Loop region background.
    if smp.has_valid_loop() {
        let x0 = sample_to_px(smp.loop_start as usize, len, x, w).clamp(x, x + w - 1);
        let x1 = sample_to_px(smp.loop_end(), len, x, w).clamp(x, x + w - 1);
        let (a, b) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        f.fill(a, y, (b - a).max(1), h, 0x0A2038);
    }
    // Selection background (normally empty on F3, kept in sync with F4).
    if let Some((a, b)) = selection {
        if b > a && b <= len {
            let x0 = sample_to_px(a, len, x, w).clamp(x, x + w - 1);
            let x1 = sample_to_px(b, len, x, w).clamp(x, x + w - 1);
            f.fill(x0.min(x1), y, (x1 - x0).abs().max(1), h, 0x272600);
        }
    }
    // Subtle grid + center/quarter lines.
    for k in 1..8 {
        f.vline(x + k * w / 8, y, h, 0x0E1E32);
    }
    let cy = y + h / 2;
    f.hline(x, cy, w, 0x183654);
    f.hline(x, y + h / 4, w, 0x0A182A);
    f.hline(x, y + 3 * h / 4, w, 0x0A182A);

    // Two-tone min/max waveform: muted teal body with bright cyan peak edges.
    let amp = (h as f32 / 2.0 - 2.0).max(1.0);
    for px in 0..w {
        let start = px as usize * len / w as usize;
        let mut end = (px as usize + 1) * len / w as usize;
        if end <= start {
            end = (start + 1).min(len);
        }
        if start >= len {
            break;
        }
        let mut mn = f32::INFINITY;
        let mut mx = f32::NEG_INFINITY;
        let ch = smp.channels();
        let raw = smp.data.raw();
        for i in start..end.min(len) {
            let v = if ch == 2 {
                (raw[i * 2] + raw[i * 2 + 1]) * 0.5
            } else {
                raw[i]
            };
            if v < mn {
                mn = v;
            }
            if v > mx {
                mx = v;
            }
        }
        if !mn.is_finite() {
            continue;
        }
        let y0 = cy - (mx.clamp(-1.0, 1.0) * amp).round() as i32;
        let y1 = cy - (mn.clamp(-1.0, 1.0) * amp).round() as i32;
        let (ya, yb) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        if yb - ya >= 2 {
            f.vline(x + px, ya + 1, yb - ya - 1, 0x187E8E);
            f.pixel(x + px, ya, LCYAN);
            f.pixel(x + px, yb, LCYAN);
        } else {
            f.vline(x + px, ya, yb - ya + 1, LCYAN);
        }
    }

    // Loop boundary markers (dashed) on top of waveform.
    if smp.has_valid_loop() {
        let x0 = sample_to_px(smp.loop_start as usize, len, x, w).clamp(x, x + w - 1);
        let x1 = sample_to_px(smp.loop_end(), len, x, w).clamp(x, x + w - 1);
        for yy in (y..y + h).step_by(3) {
            f.pixel(x0, yy, LBLUE);
            f.pixel(x1, yy, LBLUE);
        }
        f.fill(x0.saturating_sub(1).max(x), y, 3, 3, LBLUE);
        f.fill(x1.saturating_sub(1).max(x), y, 3, 3, LBLUE);
    }

    // Selection edges.
    if let Some((a, b)) = selection {
        if b > a && b <= len {
            let x0 = sample_to_px(a, len, x, w).clamp(x, x + w - 1);
            let x1 = sample_to_px(b, len, x, w).clamp(x, x + w - 1);
            f.vline(x0, y, h, YELLOW);
            f.vline(x1, y, h, YELLOW);
        }
    }

    // Animated playhead.
    if let Some(pos) = play_frame {
        let frac = (pos / len as f64).clamp(0.0, 0.999_999);
        let px = x + (frac * (w - 1) as f64).round() as i32;
        let px = px.clamp(x, x + w - 1);
        // Dark 1px shadow, then bright line and a top cap.
        if px + 1 < x + w {
            f.vline(px + 1, y, h, 0x4A3D00);
        }
        f.vline(px, y, h, YELLOW);
        f.fill((px - 2).max(x), y, 5.min(x + w - (px - 2).max(x)), 3, WHITE);
    }
}

pub(super) fn draw_instrument_bottom(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    spots: &mut Vec<Hotspot>,
) {
    let module = &eng.module;
    let ins_num = app.current_instrument_number();
    let ins = &module.instruments[(ins_num - 1) as usize];
    let x = 4;
    let y = BOTTOM_PANEL_Y;
    let w = MAIN_W - 8;
    let h = BOTTOM_PANEL_H;
    let smp = ins.samples.get(app.selected_sample);
    let title_name = smp
        .map(|s| {
            if s.name.is_empty() {
                "(unnamed)"
            } else {
                s.name.as_str()
            }
        })
        .unwrap_or("(no sample)");
    f.panel(
        x,
        y,
        w,
        h,
        &format!(
            "SAMPLE PREVIEW  SMP {:02X}  {}",
            app.selected_sample,
            take_chars(title_name, 22)
        ),
        YELLOW,
    );
    let wx = PREVIEW_WAVE_X;
    let ww = PREVIEW_WAVE_W;
    match smp {
        Some(s) if !s.data.is_empty() => {
            let len = s.frames();
            let sel = app.wave_sel.filter(|(a, b)| *b <= len && b > a);
            let play_pos = eng.preview_sample_pos(ins_num, app.selected_sample);
            let playing = play_pos.is_some();
            let cursor_frame = app.preview_cursor_frame(ins_num, app.selected_sample, len);
            let frame_no = if playing {
                play_pos.unwrap_or(0.0).round() as usize
            } else {
                cursor_frame.unwrap_or(0)
            };
            // Show a persistent needle while paused too (at the cursor, or at
            // frame 0 before any scrub/play).
            let shown_pos = play_pos.unwrap_or(frame_no as f64);
            let loop_txt = if s.has_valid_loop() {
                format!(
                    "LOOP {} {}+{}",
                    s.loop_type.label(),
                    s.loop_start,
                    s.loop_length
                )
            } else {
                "ONE-SHOT".to_string()
            };
            let pct = ((frame_no as f64 / len as f64) * 100.0).round() as i32;
            let info = format!(
                "{}  FRAME {:05}/{} ({:3}%)  {}",
                if playing { "PLAY" } else { "READY" },
                frame_no.min(len.saturating_sub(1)),
                len,
                pct,
                loop_txt
            );
            let bw = 100;
            let edit_w = 104;
            let edit_x = wx + ww - edit_w;
            let bx = edit_x - 6 - bw;
            let by = y + 12;
            f.text_lim(
                wx,
                y + 14,
                &info,
                if playing { YELLOW } else { LGRAY },
                ((bx - 8 - wx) / 8).max(8) as usize,
            );
            f.button(
                bx,
                by,
                bw,
                13,
                if playing {
                    "PAUSE [Space]"
                } else {
                    "PLAY [Space]"
                },
                WHITE,
                0x000066,
                playing,
            );
            spot(spots, bx, by, bw, 13, Action::ToggleSamplePreview);
            f.button(
                edit_x,
                by,
                edit_w,
                13,
                "EDIT [Enter]",
                WHITE,
                0x000066,
                false,
            );
            spot(
                spots,
                edit_x,
                by,
                edit_w,
                13,
                Action::OpenSelectedLayerEditor,
            );

            let wy = PREVIEW_WAVE_Y;
            let wh = PREVIEW_WAVE_H;
            f.fill(wx, wy, ww, wh, 0x000810);
            draw_preview_waveform(f, wx + 1, wy + 1, ww - 2, wh - 2, s, sel, Some(shown_pos));
            f.rect(wx, wy, ww, wh, PANEL_LINE_DIM);
            // LMB click/drag moves the playhead; Space plays/pauses.
            spot(spots, wx, wy, ww, wh, Action::PreviewScrub);
        }
        Some(_) => {
            let edit_w = 104;
            let edit_x = wx + ww - edit_w;
            f.button(
                edit_x,
                y + 12,
                edit_w,
                13,
                "EDIT [Enter]",
                WHITE,
                0x000066,
                false,
            );
            spot(
                spots,
                edit_x,
                y + 12,
                edit_w,
                13,
                Action::OpenSelectedLayerEditor,
            );
            let wy = PREVIEW_WAVE_Y;
            let wh = PREVIEW_WAVE_H;
            f.fill(wx, wy, ww, wh, 0x000810);
            f.rect(wx, wy, ww, wh, PANEL_LINE_DIM);
            f.text_center(wx + ww / 2, wy + wh / 2 - 4, "EMPTY SAMPLE", DGRAY);
        }
        None => {
            let wy = y + 14;
            let wh = h - 20;
            f.fill(wx, wy, ww, wh, 0x000810);
            f.rect(wx, wy, ww, wh, PANEL_LINE_DIM);
            f.text_center(wx + ww / 2, wy + wh / 2 - 8, "NO SAMPLE SELECTED", DGRAY);
            f.text_center(
                wx + ww / 2,
                wy + wh / 2 + 6,
                "Use the LAYERS list above, or Import audio",
                0x446688,
            );
        }
    }
}
