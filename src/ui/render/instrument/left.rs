//! Instrument editor left panel (envelope and sample-map tabs).

use super::*;

pub(super) fn draw_instrument_left_panel(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    ins: &Instrument,
    spots: &mut Vec<Hotspot>,
) {
    f.fill(INS_LEFT_X, INST_BODY_Y, INS_LEFT_W, INST_BODY_H, PANEL_BG);
    f.rect(INS_LEFT_X, INST_BODY_Y, INS_LEFT_W, INST_BODY_H, PANEL_LINE);
    for (i, tab) in InstrumentTab::ALL.iter().enumerate() {
        let (bx, bw) = if i == 0 { (8, 84) } else { (96, 48) };
        let active = app.instrument_tab == *tab;
        f.button(
            bx,
            INS_TAB_Y,
            bw,
            INS_TAB_H,
            tab.label(),
            if active { YELLOW } else { LGRAY },
            0x000044,
            active,
        );
        spot(
            spots,
            bx,
            INS_TAB_Y,
            bw,
            INS_TAB_H,
            Action::InstrumentTab(i),
        );
    }
    f.text(162, INS_TAB_Y + 3, "INSTRUMENT", 0x446688);

    match app.instrument_tab {
        InstrumentTab::Envelope => {
            let (env_flags, env_pts_len) = {
                let env = app.active_env(ins);
                (env.flags, env.points.len())
            };
            // Envelope selector / flags.
            let by = 189;
            f.button(
                8,
                by,
                36,
                14,
                "VOL",
                WHITE,
                0x000066,
                app.env_edit == EnvKind::Vol,
            );
            spot(spots, 8, by, 36, 14, Action::EnvSelect(EnvKind::Vol));
            f.button(
                46,
                by,
                36,
                14,
                "PAN",
                WHITE,
                0x000066,
                app.env_edit == EnvKind::Pan,
            );
            spot(spots, 46, by, 36, 14, Action::EnvSelect(EnvKind::Pan));
            f.button(84, by, 34, 14, "ON", LGRAY, 0x000066, env_flags & 1 != 0);
            spot(
                spots,
                84,
                by,
                34,
                14,
                Action::EnvToggle(app.env_edit, EnvelopeFlag::On as u8),
            );
            f.button(120, by, 40, 14, "SUS", LGRAY, 0x000066, env_flags & 2 != 0);
            spot(
                spots,
                120,
                by,
                40,
                14,
                Action::EnvToggle(app.env_edit, EnvelopeFlag::Sustain as u8),
            );
            f.button(162, by, 46, 14, "LOOP", LGRAY, 0x000066, env_flags & 4 != 0);
            spot(
                spots,
                162,
                by,
                46,
                14,
                Action::EnvToggle(app.env_edit, EnvelopeFlag::Loop as u8),
            );

            // Envelope graph.
            let gx = INS_GRAPH_X;
            let gy = INS_GRAPH_Y;
            let gw = INS_GRAPH_W;
            let gh = INS_GRAPH_H;
            let ticks = env_graph_ticks(ins);
            f.fill(gx, gy, gw, gh, SCOPE_BG);
            f.rect(gx, gy, gw, gh, PANEL_LINE);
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
            if app.active_env(ins).points.is_empty() {
                f.text_center(
                    gx + gw / 2,
                    gy + gh / 2 - 4,
                    "Click to add envelope points",
                    0x557799,
                );
            }
            if app.env_point_sel.is_none() {
                f.text(gx + 4, gy + 2, &format!("PTS {}/12", env_pts_len), 0x446688);
            } else {
                f.text(gx + 4, gy + 2, &format!("PTS {}/12", env_pts_len), YELLOW);
            }
            f.text(gx + gw - 60, gy + 2, "V 0..64", 0x446688);
            f.text(gx + 4, gy + gh - 10, &format!("T 0..{}", ticks), 0x446688);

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
            draw_edit_field(f, spots, app, eng, 8, fy + 2, "SUS", 32, fy, 20, sus_f, 2);
            draw_edit_field(f, spots, app, eng, 56, fy + 2, "LPS", 80, fy, 20, lps_f, 2);
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                104,
                fy + 2,
                "LPE",
                128,
                fy,
                20,
                lpe_f,
                2,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                154,
                fy + 2,
                "FADE",
                188,
                fy,
                28,
                NumField::Fadeout,
                3,
            );

            // Vibrato row.
            let vy = INS_VIB_Y;
            f.text(8, vy + 2, "VIB", DGRAY);
            let vtype = ["SINE", "SQR", "RAMP+", "RAMP-"][(ins.vibrato.kind & 3) as usize];
            f.button(32, vy, 50, 12, vtype, LGRAY, 0x000066, false);
            spot(spots, 32, vy, 50, 12, Action::VibTypeCycle);
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                88,
                vy + 2,
                "SWP",
                114,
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
                140,
                vy + 2,
                "DEP",
                166,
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
                192,
                vy + 2,
                "RATE",
                228,
                vy,
                20,
                NumField::VibRate,
                2,
            );

            f.text_lim(8, 345, "Drag points; right-click deletes", 0x6688AA, 30);
            f.text_lim(8, 359, "Tab switches VOL/PAN env.", 0x6688AA, 30);
            f.text_lim(8, 373, "Envelope is per instrument.", 0x6688AA, 30);
        }
        InstrumentTab::Map => {
            f.text_lim(8, 191, "click=cycle drag=paint", LGRAY, 22);
            f.button(188, 188, 60, 14, "MAP ALL", LGRAY, 0x000066, false);
            spot(spots, 188, 188, 60, 14, Action::SampleMapAll);
            let cell_h = INS_MAP_CH - 1;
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
                    f.fill(cx, cy, cell_w, cell_h, bg);
                    f.rect(cx, cy, cell_w, cell_h, border);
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
                    f.text(cx + 1, cy + 1, &txt, colr);
                }
            }
            f.text_lim(8, 316, "Top row C-0, bottom row B-7.", 0x6688AA, 30);
            f.text_lim(8, 331, "Click a cell to cycle layers.", 0x6688AA, 30);
            f.text_lim(8, 346, "Drag across cells to paint.", 0x6688AA, 30);
            f.text_lim(8, 361, "MAP ALL fills all 96 notes.", 0x6688AA, 30);
        }
    }
}
