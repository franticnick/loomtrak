//! Rendering helpers extracted from the monolithic render module.

use super::*;

pub(super) fn draw_jam(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    let total = module.orders.len();
    let pages = app.jam_page_count(total.max(1));
    let page = app.jam_page.min(pages - 1);
    let playing_jam = eng.playing && eng.mode == PlayMode::Jam;
    let queued = if playing_jam {
        eng.queued_jam_order
    } else {
        None
    };

    f.text_lim(
        8,
        151,
        "LIVE JAM  click=queue  Shift+click=launch now",
        0x88AACC,
        78,
    );

    for idx in 0..JAM_PER_PAGE {
        let oi = page * JAM_PER_PAGE + idx;
        if oi >= total {
            break;
        }
        let col = idx % JAM_COLS;
        let row = idx / JAM_COLS;
        let x = JAM_GRID_X + col as i32 * (JAM_CELL_W + JAM_GAP_X);
        let y = JAM_GRID_Y + row as i32 * (JAM_CELL_H + JAM_GAP_Y);
        let pat_idx = module.pattern_for_order(oi);
        let rows = module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(0);
        let events = module.slot_event_count(oi);
        let is_playing = playing_jam && eng.song_pos == oi;
        let is_queued = queued == Some(oi);
        let is_selected = app.selected_order == oi;
        let bg = if is_playing {
            PLAY_BG
        } else if is_queued {
            0x243C00
        } else if is_selected {
            CURSOR_BG
        } else {
            DIM_BG
        };
        f.fill(x, y, JAM_CELL_W, JAM_CELL_H, bg);
        let border = if is_playing {
            LRED
        } else if is_queued {
            YELLOW
        } else if is_selected {
            WHITE
        } else {
            PANEL_LINE_DIM
        };
        f.rect(x, y, JAM_CELL_W, JAM_CELL_H, border);
        if is_playing {
            f.fill(x, y, 2, JAM_CELL_H, LRED);
        }
        let c1 = if is_playing {
            WHITE
        } else if is_queued || is_selected {
            YELLOW
        } else {
            LCYAN
        };
        f.text(x + 6, y + 4, &format!("{:02X}  P{:02X}", oi, pat_idx), c1);
        let (line2, c2) = if is_playing {
            ("PLAYING".to_string(), YELLOW)
        } else if is_queued {
            ("QUEUED (NEXT)".to_string(), YELLOW)
        } else {
            (format!("{}r {}ev", rows, events), LGRAY)
        };
        f.text_lim(x + 6, y + 15, &line2, c2, 14);
        spot(spots, x, y, JAM_CELL_W, JAM_CELL_H, Action::JamClip(oi));
    }

    f.text_lim(
        8,
        488,
        "Click: queue clip for next pattern boundary.  Shift+click: launch now.",
        0x6688AA,
        78,
    );
    f.text_lim(
        8,
        499,
        "Piano keys preview the selected instrument, snapped to scale when LOCK is on.",
        0x6688AA,
        78,
    );

    // ---- Right control panel --------------------------------------------
    let px = JAM_PANEL_X;
    let py = JAM_PANEL_Y;
    let pw = JAM_PANEL_W;
    let ph = JAM_PANEL_H;
    f.panel(px, py, pw, ph, "JAM", YELLOW);
    let ix = px + 6;
    let iw = pw - 12;

    let (state_txt, state_col) = if playing_jam {
        ("PLAY", YELLOW)
    } else if eng.playing {
        ("OTHER", LGRAY)
    } else {
        ("STOP", LGRAY)
    };
    draw_parts_owned(
        f,
        ix,
        py + 12,
        &[("STATE ".into(), DGRAY), (state_txt.into(), state_col)],
    );
    let focus = if playing_jam {
        eng.song_pos
    } else {
        app.selected_order
    };
    let focus = focus.min(total.saturating_sub(1));
    let focus_pat = module.pattern_for_order(focus);
    draw_parts_owned(
        f,
        ix,
        py + 23,
        &[
            ("CLIP ".into(), DGRAY),
            (format!("{:02X} P{:02X}", focus, focus_pat), LCYAN),
        ],
    );
    let next_txt = match queued {
        Some(o) => format!("{:02X}", o),
        None => "--".to_string(),
    };
    draw_parts_owned(
        f,
        ix,
        py + 34,
        &[
            ("NEXT ".into(), DGRAY),
            (next_txt, if queued.is_some() { YELLOW } else { DGRAY }),
        ],
    );

    f.button(ix, py + 48, 50, 16, "PLAY", WHITE, 0x000066, playing_jam);
    spot(spots, ix, py + 48, 50, 16, Action::JamPlaySelected);
    f.button(
        ix + 54,
        py + 48,
        iw - 54,
        16,
        "STOP",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, ix + 54, py + 48, iw - 54, 16, Action::Stop);

    f.text(ix, py + 72, &format!("PAGE {}/{}", page + 1, pages), DGRAY);
    f.button(ix, py + 82, 50, 16, "<<", WHITE, 0x000066, false);
    spot(spots, ix, py + 82, 50, 16, Action::JamPagePrev);
    f.button(ix + 54, py + 82, iw - 54, 16, ">>", WHITE, 0x000066, false);
    spot(spots, ix + 54, py + 82, iw - 54, 16, Action::JamPageNext);

    f.text(ix, py + 108, "SCALE LOCK", LBLUE);
    f.button(
        ix,
        py + 118,
        50,
        14,
        "LOCK",
        LGRAY,
        0x000066,
        app.jam_scale_lock,
    );
    spot(spots, ix, py + 118, 50, 14, Action::JamScaleLockToggle);
    let root_name = JAM_ROOT_NAMES[(app.jam_root % 12) as usize];
    f.button(
        ix + 54,
        py + 118,
        iw - 54,
        14,
        root_name,
        WHITE,
        0x000066,
        true,
    );
    spot(spots, ix + 54, py + 118, iw - 54, 14, Action::JamRootCycle);

    let scale_name = JAM_SCALES[app.jam_scale % JAM_SCALES.len()].0;
    let scale_label = format!(
        "{} {}",
        scale_name,
        if app.jam_scale_menu_open { "^" } else { "v" }
    );
    f.button(ix, py + 138, iw, 14, &scale_label, WHITE, 0x000066, true);
    spot(spots, ix, py + 138, iw, 14, Action::JamScaleMenu);

    let (note_txt, note_col) = match app.jam_last_note {
        Some(n) if n > 0 && n < NOTE_OFF => (note_to_string(n), YELLOW),
        _ => ("---".to_string(), DGRAY),
    };
    draw_parts_owned(
        f,
        ix,
        py + 162,
        &[("NOTE ".into(), DGRAY), (note_txt, note_col)],
    );
    f.text_lim(ix, py + 176, "Piano keys", 0x557799, 13);
    f.text_lim(ix, py + 186, "preview notes", 0x557799, 13);
    f.text_lim(ix, py + 196, "in this scale", 0x557799, 13);
    f.hline(ix, py + 210, iw, PANEL_LINE_DIM);
    let tips = [
        "Click=queue",
        "Shift=launch",
        "Enter=launch",
        "Space=play",
        "Wheel=page",
        "Up/Dn=clip",
    ];
    for (i, tip) in tips.iter().enumerate() {
        f.text_lim(ix, py + 219 + i as i32 * 10, tip, 0x446688, 13);
    }

    if app.jam_scale_menu_open {
        let (mx, my, mw, mh) = jam_scale_menu_rect();
        f.fill(mx + 1, my + 1, mw - 2, mh - 2, 0x000008);
        f.rect(mx, my, mw, mh, YELLOW);
        for (idx, (name, _)) in JAM_SCALES.iter().enumerate() {
            let (rx, ry, rw, rh) = jam_scale_menu_item_rect(idx);
            let hovered = app.jam_scale_menu_hover == Some(idx);
            let selected = app.jam_scale % JAM_SCALES.len() == idx;
            let bg = if hovered {
                0x1B4076
            } else if selected {
                0x1B2A55
            } else {
                0x000818
            };
            let border = if hovered {
                WHITE
            } else if selected {
                YELLOW
            } else {
                PANEL_LINE_DIM
            };
            let fg = if hovered {
                WHITE
            } else if selected {
                YELLOW
            } else {
                LGRAY
            };
            f.fill(rx, ry, rw, rh, bg);
            f.rect(rx, ry, rw, rh, border);
            f.text_lim(rx + 4, ry + 3, name, fg, ((rw - 8) / 8) as usize);
            spot(spots, rx, ry, rw, rh, Action::JamScaleSelect(idx));
        }
    }
}
