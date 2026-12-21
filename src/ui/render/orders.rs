//! Rendering helpers extracted from the monolithic render module.

use super::*;

pub(super) fn draw_orders(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    let total = module.orders.len();
    // Left list panel.
    f.fill(4, 145, 244, 378, PANEL_BG);
    f.rect(4, 145, 244, 378, PANEL_LINE);
    f.text(10, 148, &format!("ORDER LIST ({:02X})", total), LBLUE);
    let visible = ORDERS_VISIBLE;
    let mut scroll = app.order_scroll.min(total.saturating_sub(visible));
    let ensure = |s: &mut usize, idx: usize| {
        if idx < *s {
            *s = idx;
        } else if idx >= *s + visible {
            *s = idx + 1 - visible;
        }
    };
    ensure(&mut scroll, app.selected_order.min(total.saturating_sub(1)));
    let playing_order = if eng.playing && matches!(eng.mode, PlayMode::Song | PlayMode::Jam) {
        Some(eng.song_pos)
    } else {
        None
    };
    if let Some(po) = playing_order {
        if app.follow_playback {
            ensure(&mut scroll, po);
        }
    }
    for i in 0..visible {
        let oi = scroll + i;
        if oi >= total {
            break;
        }
        let ry = ORDERS_LIST_Y + i as i32 * ORDERS_ROW_H;
        let sel = oi == app.selected_order;
        let play = playing_order == Some(oi);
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
        let pat_idx = module.orders[oi] as usize;
        let (rows, events) = module
            .pattern_at(pat_idx)
            .map(|p| (p.rows, p.cells.iter().filter(|c| !c.is_empty()).count()))
            .unwrap_or((0, 0));
        let marker = if play {
            ">"
        } else if sel {
            "*"
        } else {
            " "
        };
        let txt = format!(
            "{} {:02X} PAT {:02X} {:3}r {:4}ev",
            marker, oi, pat_idx, rows, events
        );
        f.text_lim(
            11,
            ry + 2,
            &txt,
            if play || sel { YELLOW } else { LGRAY },
            ((row_w - 6) / 8) as usize,
        );
        spot(spots, 8, ry, row_w, ORDERS_ROW_H, Action::OrderSelect(oi));
    }
    f.scrollbar_v(
        ORDERS_SCROLL_X,
        ORDERS_SCROLL_Y,
        ORDERS_SCROLL_W,
        ORDERS_SCROLL_H,
        total,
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
        "Restart order",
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

    // Order actions.
    let ay = 286;
    f.button(258, ay, 42, 16, "+Ord", LGRAY, 0x000066, false);
    spot(spots, 258, ay, 42, 16, Action::OrderAdd);
    f.button(304, ay, 42, 16, "-Ord", LGRAY, 0x000066, false);
    spot(spots, 304, ay, 42, 16, Action::OrderRemove);
    f.button(350, ay, 34, 16, "Up", LGRAY, 0x000066, false);
    spot(spots, 350, ay, 34, 16, Action::OrderMoveUp);
    f.button(388, ay, 42, 16, "Down", LGRAY, 0x000066, false);
    spot(spots, 388, ay, 42, 16, Action::OrderMoveDown);
    f.button(434, ay, 42, 16, "New", LGRAY, 0x000066, false);
    spot(spots, 434, ay, 42, 16, Action::NewPattern);
    f.button(480, ay, 66, 16, "Exp MOD", LGRAY, 0x000066, false);
    spot(spots, 480, ay, 66, 16, Action::ExportMod);
    f.button(550, ay, 66, 16, "Exp WAV", LGRAY, 0x000066, false);
    spot(spots, 550, ay, 66, 16, Action::ExportWav);

    let cur_order = app.selected_order.min(total.saturating_sub(1));
    let cur_pat = module.orders.get(cur_order).copied().unwrap_or(0) as usize;
    let cur_rows = module.pattern_at(cur_pat).map(|p| p.rows).unwrap_or(0);
    draw_stepper(
        f,
        spots,
        310,
        "Order pattern",
        format!("{:02X}", cur_pat),
        Action::OrderPatternDec,
        Action::OrderPatternInc,
    );
    draw_stepper(
        f,
        spots,
        328,
        "Pattern rows",
        format!("{}", cur_rows),
        Action::RowsDec,
        Action::RowsInc,
    );
    f.text(494, 313, "step = 4 rows", DGRAY);
    f.text(494, 331, "selected order", DGRAY);

    // Transport buttons.
    let ty = 350;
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

    f.text_lim(
        258,
        372,
        &format!(
            "Selected order {:02X} -> pattern {:02X}, {} rows",
            cur_order, cur_pat, cur_rows
        ),
        0x557799,
        44,
    );

    f.hline(258, 388, MAIN_W - 4 - 258 - 8, PANEL_LINE_DIM);
    f.text(258, 396, "ENGINE & EXPORT NOTES", YELLOW);
    let notes = [
        "Engine: XM linear or ProTracker Amiga periods.",
        "MOD export: 4 channels, 31 samples, 64 rows.",
        "Samples convert to 8-bit; bad FX are warned.",
        "Over-limit orders/patterns are clamped.",
        "Deck ORDER list jumps fast; wheel scrolls.",
    ];
    for (i, line) in notes.iter().enumerate() {
        f.text_lim(258, 412 + i as i32 * 12, line, 0x6688AA, 46);
    }
}
