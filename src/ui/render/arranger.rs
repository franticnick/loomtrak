//! Rendering helpers extracted from the monolithic render module.

use super::*;

pub(super) fn draw_arranger(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    let orders = module.orders.len();
    let channels = module.channels.max(1);
    let slot = app.selected_order.min(orders.saturating_sub(1));
    let primary = module.pattern_for_order(slot);
    let overrides = module.arranger_override_count();

    // Header / action bar.
    f.fill(
        0,
        ARR_HEADER_Y,
        MAIN_W,
        ARR_COLHEAD_Y - ARR_HEADER_Y,
        0x00002A,
    );
    f.hline(0, ARR_COLHEAD_Y - 1, MAIN_W, PANEL_LINE);
    f.text(6, ARR_HEADER_Y + 2, "ARRANGER", YELLOW);
    f.text_lim(
        78,
        ARR_HEADER_Y + 2,
        &format!(
            "SLOT {:02X}/{:02X} P{:02X} O{:02X}",
            slot,
            orders.max(1),
            primary,
            overrides
        ),
        LBLUE,
        19,
    );
    let by = ARR_HEADER_Y + 1;
    let bh = 12;
    let buttons: [(&str, i32, i32, Action); 7] = [
        ("+Slot", 240, 44, Action::OrderAdd),
        ("-Slot", 288, 44, Action::OrderRemove),
        ("Up", 336, 30, Action::OrderMoveUp),
        ("Down", 370, 40, Action::OrderMoveDown),
        ("Pick", 414, 36, Action::ArrangerPickLane),
        ("To Pat", 454, 52, Action::ArrangerMaterializeSlot),
        ("Save Proj", 510, 76, Action::SaveProject),
    ];
    for (label, bx, bw, action) in buttons {
        f.button(bx, by, bw, bh, label, LGRAY, 0x000066, false);
        spot(spots, bx, by, bw, bh, action);
    }

    // Channel column header.
    f.fill(
        0,
        ARR_COLHEAD_Y,
        MAIN_W,
        ARR_ROWS_Y - ARR_COLHEAD_Y,
        0x000018,
    );
    f.hline(0, ARR_ROWS_Y - 1, MAIN_W, PANEL_LINE_DIM);
    f.text(4, ARR_COLHEAD_Y + 1, "SLOT", LBLUE);
    for col in 0..ARR_VIEW_CHANNELS {
        let ch = app.scroll_channel + col;
        if ch >= channels {
            break;
        }
        let x = ARR_GUTTER + col as i32 * ARR_CELL_W;
        f.text(
            x + 4,
            ARR_COLHEAD_Y + 1,
            &format!("CH{:02}", ch + 1),
            if ch == app.cursor_channel {
                YELLOW
            } else {
                LBLUE
            },
        );
    }

    let scroll = visible_scroll_offset(app.arr_scroll, slot, orders.max(1), ARR_VISIBLE);
    let playing_order = if eng.playing && matches!(eng.mode, PlayMode::Song | PlayMode::Jam) {
        Some(eng.song_pos)
    } else {
        None
    };
    for vis in 0..ARR_VISIBLE {
        let s_idx = scroll + vis;
        if s_idx >= orders {
            break;
        }
        let y = ARR_ROWS_Y + vis as i32 * ARR_ROW_H;
        let selected_slot = s_idx == app.selected_order;
        let play = playing_order == Some(s_idx);
        let row_bg = if play {
            PLAY_BG
        } else if selected_slot {
            0x001030
        } else if vis % 2 == 0 {
            0x000C1C
        } else {
            0x000008
        };
        f.fill(0, y, MAIN_W, ARR_ROW_H, row_bg);
        if play {
            f.fill(0, y, 2, ARR_ROW_H, LRED);
        }
        f.text(
            8,
            y + 6,
            &format!("{:02X}", s_idx),
            if play || selected_slot { YELLOW } else { LGRAY },
        );

        for col in 0..ARR_VIEW_CHANNELS {
            let ch = app.scroll_channel + col;
            if ch >= channels {
                break;
            }
            let x = ARR_GUTTER + col as i32 * ARR_CELL_W;
            let cw = ARR_CELL_W - 3;
            let ch_h = ARR_ROW_H - 2;
            let cx = x + 1;
            let cy = y + 1;
            let lane = module.lane_ref(s_idx, ch);
            let selected_cell = selected_slot && ch == app.cursor_channel;
            let (label, fg, bg, border) = match lane {
                LaneRef::Primary => {
                    let pat = module.pattern_for_order(s_idx);
                    (
                        format!("P{:02X}", pat),
                        pattern_color(pat),
                        if selected_cell { CURSOR_BG } else { 0x060E1C },
                        if selected_cell {
                            YELLOW
                        } else {
                            PANEL_LINE_DIM
                        },
                    )
                }
                LaneRef::Pattern(p) => {
                    let pc = pattern_color(p as usize);
                    (
                        format!("*P{:02X}", p),
                        if selected_cell { YELLOW } else { pc },
                        if selected_cell { CURSOR_BG } else { 0x14263F },
                        if selected_cell { YELLOW } else { pc },
                    )
                }
                LaneRef::Off => (
                    "OFF".to_string(),
                    if selected_cell { YELLOW } else { RED },
                    if selected_cell { CURSOR_BG } else { 0x0A0808 },
                    if selected_cell {
                        YELLOW
                    } else {
                        PANEL_LINE_DIM
                    },
                ),
            };
            f.fill(cx, cy, cw, ch_h, bg);
            f.rect(cx, cy, cw, ch_h, border);
            f.text_lim(cx + 6, cy + 5, &label, fg, 9);
        }
    }

    draw_pattern_channel_bar(f, app, module);
}
