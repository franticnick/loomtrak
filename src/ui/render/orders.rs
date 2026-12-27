//! Rendering helpers extracted from the monolithic render module.

use super::*;

pub(super) fn draw_orders(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    let total_orders = module.orders.len();
    let total_pats = module.patterns.len();
    let cur_pat_idx = app.current_pattern_index(module);

    // Count how many order slots actually reference each pattern on at least
    // one effective channel lane (respecting per-channel *Pxx / OFF overrides).
    let mut pat_counts = vec![0usize; total_pats];
    let ch_count = module.channels.max(1);
    for slot in 0..total_orders {
        let primary = module.pattern_for_order(slot);
        let mut slot_uses = Vec::new();
        for ch in 0..ch_count {
            let eff = match module.lane_ref(slot, ch) {
                LaneRef::Primary => Some(primary),
                LaneRef::Pattern(p) => Some(p as usize),
                LaneRef::Off => None,
            };
            if let Some(p) = eff {
                if p < total_pats && !slot_uses.contains(&p) {
                    slot_uses.push(p);
                }
            }
        }
        for p in slot_uses {
            pat_counts[p] += 1;
        }
    }
    let used_pats = pat_counts.iter().filter(|&&c| c > 0).count();

    // Left pane: Pattern usage & quick jump (order arranging lives in ARRANGER).
    f.fill(4, 145, 244, 378, PANEL_BG);
    f.rect(4, 145, 244, 378, PANEL_LINE);
    f.text(
        10,
        148,
        &format!("PATTERNS {:02X} ({} used)", total_pats, used_pats),
        LBLUE,
    );
    let visible = ORDERS_VISIBLE;
    let scroll = app.order_scroll.min(total_pats.saturating_sub(visible));
    let playing_pat = if eng.playing {
        Some(eng.pattern_index)
    } else {
        None
    };
    for i in 0..visible {
        let pi = scroll + i;
        if pi >= total_pats {
            break;
        }
        let ry = ORDERS_LIST_Y + i as i32 * ORDERS_ROW_H;
        let sel = pi == cur_pat_idx;
        let play = playing_pat == Some(pi);
        let bg = if play {
            PLAY_BG
        } else if sel {
            CURSOR_BG
        } else if i % 2 == 0 {
            0x000C1C
        } else {
            PANEL_BG
        };
        let row_w = (ORDERS_SCROLL_X - 8 - 2).max(40);
        f.fill(8, ry, row_w, ORDERS_ROW_H, bg);
        if play {
            f.fill(8, ry, 2, ORDERS_ROW_H, LRED);
        }
        let (rows, events) = module
            .pattern_at(pi)
            .map(|p| (p.rows, p.cells.iter().filter(|c| !c.is_empty()).count()))
            .unwrap_or((0, 0));
        let count = pat_counts.get(pi).copied().unwrap_or(0);
        let usage = if count == 0 {
            "unused".to_string()
        } else {
            format!("x{count:<2}")
        };
        let marker = if play {
            ">"
        } else if sel {
            "*"
        } else {
            " "
        };
        let txt = format!(
            "{} P{:02X} {:3}r {:4}ev {}",
            marker, pi, rows, events, usage
        );
        let fg = if play || sel {
            YELLOW
        } else if count == 0 {
            DGRAY
        } else {
            pattern_color(pi)
        };
        f.text_lim(11, ry + 2, &txt, fg, ((row_w - 6) / 8) as usize);
        spot(spots, 8, ry, row_w, ORDERS_ROW_H, Action::PatternSelect(pi));
    }
    f.scrollbar_v(
        ORDERS_SCROLL_X,
        ORDERS_SCROLL_Y,
        ORDERS_SCROLL_W,
        ORDERS_SCROLL_H,
        total_pats,
        visible,
        scroll,
    );

    // Right settings panel.
    let rpw = MAIN_W - 250 - 4;
    f.fill(250, 145, rpw, 378, PANEL_BG);
    f.rect(250, 145, rpw, 378, PANEL_LINE);
    f.text(258, 150, "SONG SETTINGS", YELLOW);

    let mname = if module.name.is_empty() {
        "(untitled)"
    } else {
        &module.name
    };
    f.text(258, 170, "Name", DGRAY);
    f.text_lim(306, 170, mname, LCYAN, 24);
    f.button(500, 166, 116, 14, "Rename Module", LGRAY, 0x000066, false);
    spot(spots, 500, 166, 116, 14, Action::RenameModule);

    // Helper for a labeled value with -/+ buttons.
    let draw_stepper = |f: &mut Frame,
                        spots: &mut Vec<Hotspot>,
                        y: i32,
                        label: &str,
                        value: String,
                        dec: Action,
                        inc: Action| {
        f.text(258, y + 2, label, LGRAY);
        f.button(360, y, 20, 14, "-", WHITE, 0x000066, false);
        spot(spots, 360, y, 20, 14, dec);
        f.fill(384, y, 52, 14, BLACK);
        f.rect(384, y, 52, 14, PANEL_LINE_DIM);
        f.text(392, y + 2, &value, YELLOW);
        f.button(440, y, 20, 14, "+", WHITE, 0x000066, false);
        spot(spots, 440, y, 20, 14, inc);
    };

    draw_stepper(
        f,
        spots,
        190,
        "Channels",
        format!("{}", module.channels),
        Action::ChanDec,
        Action::ChanInc,
    );
    draw_stepper(
        f,
        spots,
        208,
        "Speed",
        format!("{}", module.speed),
        Action::SpeedDec,
        Action::SpeedInc,
    );
    draw_stepper(
        f,
        spots,
        226,
        "BPM",
        format!("{}", module.bpm),
        Action::BpmDec,
        Action::BpmInc,
    );
    draw_stepper(
        f,
        spots,
        244,
        "Restart ord",
        format!("{:02X}", module.restart_pos),
        Action::RestartDec,
        Action::RestartInc,
    );

    f.text(258, 266, "Engine", LGRAY);
    f.button(
        368,
        262,
        112,
        14,
        if module.linear() {
            "XM LINEAR"
        } else {
            "PT AMIGA"
        },
        LGRAY,
        0x000066,
        true,
    );
    spot(spots, 368, 262, 112, 14, Action::ToggleLinear);
    f.text(494, 265, "click to switch", DGRAY);

    // Song & export actions (order slot arranging lives in ARRANGER).
    let ay = 286;
    for (label, bx, bw, fg, bg, action) in [
        (
            "Arranger",
            258,
            68,
            LCYAN,
            0x001830,
            Action::Tab(Screen::Arranger),
        ),
        ("New Pat", 330, 64, LGRAY, 0x000066, Action::NewPattern),
        ("Info", 398, 40, LGRAY, 0x000066, Action::SongInfo),
        ("MIDI", 442, 44, LGRAY, 0x000066, Action::OpenMidiExport),
        ("ANALYZE", 490, 68, LCYAN, 0x001830, Action::OpenMixAnalysis),
        ("ROUTE", 562, 60, LBLUE, 0x001830, Action::OpenRouting),
    ] {
        f.button(bx, ay, bw, 16, label, fg, bg, false);
        spot(spots, bx, ay, bw, 16, action);
    }
    let ey = ay + 20;
    for (label, bx, bw, action) in [
        ("Exp MOD", 258, 64, Action::ExportMod),
        ("Exp WAV", 326, 64, Action::ExportWav),
        ("Pat WAV", 394, 64, Action::ExportPatternWav),
    ] {
        f.button(bx, ey, bw, 16, label, LGRAY, 0x000066, false);
        spot(spots, bx, ey, bw, 16, action);
    }
    let cur_order = app.selected_order.min(total_orders.saturating_sub(1));
    let cur_pat = module.orders.get(cur_order).copied().unwrap_or(0) as usize;
    let cur_rows = module.pattern_at(cur_pat).map(|p| p.rows).unwrap_or(0);
    f.text_lim(
        466,
        ey + 4,
        &format!(
            "Order {:02X} -> P{:02X}, {} rows",
            cur_order, cur_pat, cur_rows
        ),
        0x557799,
        27,
    );
    draw_stepper(
        f,
        spots,
        326,
        "Order pattern",
        format!("{:02X}", cur_pat),
        Action::OrderPatternDec,
        Action::OrderPatternInc,
    );
    draw_stepper(
        f,
        spots,
        344,
        "Pattern rows",
        format!("{}", cur_rows),
        Action::RowsDec,
        Action::RowsInc,
    );
    f.text(494, 329, "selected order", DGRAY);
    f.text(494, 347, "step = 4 rows", DGRAY);

    // Transport buttons.
    let ty = 362;
    f.button(
        258,
        ty,
        104,
        16,
        "Play Song F5",
        LGRAY,
        0x000066,
        eng.playing && eng.mode == PlayMode::Song,
    );
    spot(spots, 258, ty, 104, 16, Action::PlaySong);
    f.button(
        366,
        ty,
        124,
        16,
        "Play Pattern F6",
        LGRAY,
        0x000066,
        eng.playing && eng.mode == PlayMode::Pattern,
    );
    spot(spots, 366, ty, 124, 16, Action::PlayPattern);
    f.button(494, ty, 124, 16, "From Cursor F7", LGRAY, 0x000066, false);
    spot(spots, 494, ty, 124, 16, Action::PlayFromCursor);

    f.hline(258, 388, MAIN_W - 4 - 258 - 8, PANEL_LINE_DIM);
    f.text(258, 396, "SONG SCALE", YELLOW);
    let root_pc = module.scale_root_pc();
    let root_name = JAM_ROOT_NAMES[root_pc as usize];
    let scale_open =
        app.jam_scale_menu_open && app.scale_menu_anchor == Some(ScaleMenuAnchor::Song);
    let sy = SONG_SCALE_BTN_Y;
    f.button(258, sy, 48, 14, "LOCK", LGRAY, 0x000066, module.scale_lock);
    spot(spots, 258, sy, 48, 14, Action::JamScaleLockToggle);
    f.button(312, sy, 16, 14, "<", LGRAY, 0x000066, false);
    spot(spots, 312, sy, 16, 14, Action::JamRootStep(-1));
    f.fill(330, sy, 32, 14, BLACK);
    f.rect(330, sy, 32, 14, PANEL_LINE_DIM);
    f.text_center(346, sy + 2, root_name, YELLOW);
    f.button(364, sy, 16, 14, ">", LGRAY, 0x000066, false);
    spot(spots, 364, sy, 16, 14, Action::JamRootStep(1));

    let s_label = format!(
        "{} {}",
        take_chars(&module.scale_name(), 12),
        if scale_open { "^" } else { "v" }
    );
    f.button(
        SONG_SCALE_BTN_X,
        sy,
        SONG_SCALE_BTN_W,
        SONG_SCALE_BTN_H,
        &s_label,
        WHITE,
        0x000066,
        scale_open || module.scale_snaps(),
    );
    spot(
        spots,
        SONG_SCALE_BTN_X,
        sy,
        SONG_SCALE_BTN_W,
        SONG_SCALE_BTN_H,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Song),
    );
    f.button(522, sy, 114, 14, "EDIT SCALES", LCYAN, 0x001E34, false);
    spot(spots, 522, sy, 114, 14, Action::OpenScaleEditor);

    // Compact 12-note strip showing the active song scale.
    let mask = module.scale_mask();
    let ky = sy + 22;
    let kw = 29;
    let kh = 18;
    for semi in 0..12u8 {
        let kx = 258 + semi as i32 * (kw + 2);
        let pc = (root_pc as usize + semi as usize) % 12;
        let on = (mask & (1u16 << semi)) != 0;
        let is_root = semi == 0;
        let bg = if is_root {
            0x0E3A4E
        } else if on {
            0x284014
        } else {
            0x0A101C
        };
        let border = if is_root {
            LCYAN
        } else if on {
            YELLOW
        } else {
            PANEL_LINE_DIM
        };
        f.fill(kx, ky, kw, kh, bg);
        f.rect(kx, ky, kw, kh, border);
        f.text_center(
            kx + kw / 2,
            ky + 5,
            JAM_ROOT_NAMES[pc],
            if is_root {
                LCYAN
            } else if on {
                YELLOW
            } else {
                0x445566
            },
        );
    }

    let hint_y = ky + 28;
    f.text_lim(
        258,
        hint_y,
        &format!(
            "Shared by PAT/JAM/GRID/MIDI  ({} custom)",
            module.custom_scales.len()
        ),
        0x6688AA,
        48,
    );
    f.text_lim(
        258,
        hint_y + 14,
        "Dbl-click a pattern on the left to open in F2.",
        0x557799,
        48,
    );
    f.text_lim(
        258,
        hint_y + 28,
        "Slot arranging lives in ARRANGER (Ctrl+Shift+M).",
        0x557799,
        48,
    );

    if scale_open {
        draw_scale_menu(f, app, module, ScaleMenuAnchor::Song, None, spots);
    }
}
