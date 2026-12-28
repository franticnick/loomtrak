//! Rendering helpers extracted from the monolithic render module.

use super::*;

/// 8x8 pixel glyphs for the Arranger channel-header buttons (drawn at 1:1 so
/// they stay crisp in the custom 960x540 framebuffer).
const ROUTE_GLYPH: [&str; 8] = [
    ".X....X.", ".X....X.", "XXX...X.", ".X....X.", ".X....X.", ".X...XXX", ".X....X.", ".X....X.",
];
const PAN_GLYPH: [&str; 8] = [
    "..XXXX..", ".X....X.", "X...X..X", "X...X..X", "X...X..X", "X...X..X", ".X....X.", "..XXXX..",
];

struct HeaderButtonPalette {
    bg: u32,
    bg_on: u32,
    well: u32,
    well_on: u32,
    hi: u32,
    hi_on: u32,
    lo: u32,
    lo_on: u32,
    icon: u32,
    icon_on: u32,
    text: u32,
    text_on: u32,
}

const ROUTE_PALETTE: HeaderButtonPalette = HeaderButtonPalette {
    bg: 0x0A2E3C,
    bg_on: 0x007A96,
    well: 0x041820,
    well_on: 0x004F66,
    hi: LCYAN,
    hi_on: WHITE,
    lo: 0x0A6678,
    lo_on: LCYAN,
    icon: YELLOW,
    icon_on: WHITE,
    text: WHITE,
    text_on: YELLOW,
};

const PAN_PALETTE: HeaderButtonPalette = HeaderButtonPalette {
    bg: 0x2E102C,
    bg_on: 0x8A1C78,
    well: 0x1C081C,
    well_on: 0x5C1050,
    hi: LMAGENTA,
    hi_on: WHITE,
    lo: 0x6A1260,
    lo_on: LMAGENTA,
    icon: YELLOW,
    icon_on: WHITE,
    text: WHITE,
    text_on: YELLOW,
};

/// Draw a tall retro bevel button: an 8x8 8-bit icon in an inset dark well
/// above a centered 8px label. `active` lights the button, border, icon and
/// label so engaged routing/pan settings stand out at a glance.
fn header_button(
    f: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    glyph: &[&str; 8],
    label: &str,
    palette: &HeaderButtonPalette,
    active: bool,
) {
    let (bg, well, hi, lo, icon_fg, text_fg) = if active {
        (
            palette.bg_on,
            palette.well_on,
            palette.hi_on,
            palette.lo_on,
            palette.icon_on,
            palette.text_on,
        )
    } else {
        (
            palette.bg,
            palette.well,
            palette.hi,
            palette.lo,
            palette.icon,
            palette.text,
        )
    };
    f.fill(x, y, w, h, bg);
    f.hline(x, y, w, hi);
    f.vline(x, y, h, hi);
    f.hline(x, y + h - 1, w, lo);
    f.vline(x + w - 1, y, h, lo);
    // Icon well (12x10) centered above the label.
    let well_w = 12;
    let well_h = 10;
    let well_x = x + (w - well_w) / 2;
    let well_y = y + 2;
    f.fill(well_x, well_y, well_w, well_h, well);
    f.hline(well_x, well_y, well_w, lo);
    f.vline(well_x, well_y, well_h, lo);
    f.hline(well_x, well_y + well_h - 1, well_w, hi);
    f.vline(well_x + well_w - 1, well_y, well_h, hi);
    let icon_x = well_x + 2;
    let icon_y = well_y + 1;
    for (row, bits) in glyph.iter().enumerate() {
        for (col, ch) in bits.chars().enumerate() {
            if ch != '.' {
                f.pixel(icon_x + col as i32, icon_y + row as i32, icon_fg);
            }
        }
    }
    let label_y = y + 13;
    let tw = label.chars().count() as i32 * 8;
    f.text(x + (w - tw) / 2, label_y, label, text_fg);
}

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
    f.text_lim(
        6,
        ARR_HEADER_Y + 2,
        &format!("SLOT {:02X}/{:02X}", slot, orders.max(1)),
        LBLUE,
        11,
    );
    let _ = (primary, overrides);
    let by = ARR_HEADER_Y + 1;
    let bh = 12;
    let has_clip = app.arranger_clip.is_some();
    let buttons: [(&str, i32, i32, Action, bool); 11] = [
        ("+New", 166, 40, Action::ArrangerInsertNewSlot, false),
        ("Dup", 208, 34, Action::OrderAdd, false),
        ("Del", 244, 34, Action::OrderRemove, false),
        ("Up", 280, 26, Action::OrderMoveUp, false),
        ("Dn", 308, 26, Action::OrderMoveDown, false),
        ("Copy", 341, 42, Action::ArrangerCopySlot, false),
        ("Cut", 385, 34, Action::ArrangerCutSlot, false),
        ("Paste", 421, 50, Action::ArrangerPasteSlot, has_clip),
        ("Pick", 478, 42, Action::ArrangerPickLane, false),
        ("To Pat", 522, 58, Action::ArrangerMaterializeSlot, false),
        ("Save", 582, 48, Action::SaveProject, false),
    ];
    f.vline(337, by + 1, bh - 2, PANEL_LINE_DIM);
    f.vline(474, by + 1, bh - 2, PANEL_LINE_DIM);
    for (label, bx, bw, action, active) in buttons {
        let fg = if matches!(action, Action::ArrangerPasteSlot) && !has_clip {
            DGRAY
        } else {
            LGRAY
        };
        f.button(bx, by, bw, bh, label, fg, 0x000066, active);
        spot(spots, bx, by, bw, bh, action);
    }

    // Two-line channel column header: CHxx + routing flags, ROUTE/PAN buttons.
    f.fill(
        0,
        ARR_COLHEAD_Y,
        MAIN_W,
        ARR_ROWS_Y - ARR_COLHEAD_Y,
        0x000018,
    );
    f.hline(0, ARR_ROWS_Y - 1, MAIN_W, PANEL_LINE_DIM);
    f.text(4, ARR_COLHEAD_Y + 6, "SLOT", LBLUE);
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
        let send_a = module.channel_send_a.get(ch).copied().unwrap_or(0) > 0;
        let send_b = module.channel_send_b.get(ch).copied().unwrap_or(0) > 0;
        let filter_on = module.channel_filter.get(ch).copied().unwrap_or(100) < 100;
        let duck_on = module.channel_duck.get(ch).is_some_and(|d| d.is_active());
        let pan = eng
            .channel_pan
            .get(ch)
            .copied()
            .unwrap_or(DEFAULT_CHANNEL_PAN);
        let mut ix = x + 38;
        if send_a {
            ix = f.text(ix, ARR_COLHEAD_Y + 1, "A", LCYAN);
        }
        if send_b {
            ix = f.text(ix, ARR_COLHEAD_Y + 1, "B", LCYAN);
        }
        if filter_on {
            ix = f.text(ix, ARR_COLHEAD_Y + 1, "F", YELLOW);
        }
        if duck_on {
            ix = f.text(ix, ARR_COLHEAD_Y + 1, "D", LRED);
        }
        let _ = ix;
        let route_active = send_a || send_b || filter_on || duck_on;
        header_button(
            f,
            x + ARR_ROUTE_BTN_X,
            ARR_COLHEAD_Y + ARR_HEADER_BTN_Y,
            ARR_ROUTE_BTN_W,
            ARR_HEADER_BTN_H,
            &ROUTE_GLYPH,
            "ROUTE",
            &ROUTE_PALETTE,
            route_active,
        );
        spot(
            spots,
            x + ARR_ROUTE_BTN_X,
            ARR_COLHEAD_Y + ARR_HEADER_BTN_Y,
            ARR_ROUTE_BTN_W,
            ARR_HEADER_BTN_H,
            Action::ArrangerRouteChannel(ch),
        );
        let pan_active = pan != DEFAULT_CHANNEL_PAN;
        header_button(
            f,
            x + ARR_PAN_BTN_X,
            ARR_COLHEAD_Y + ARR_HEADER_BTN_Y,
            ARR_PAN_BTN_W,
            ARR_HEADER_BTN_H,
            &PAN_GLYPH,
            "PAN",
            &PAN_PALETTE,
            pan_active,
        );
        spot(
            spots,
            x + ARR_PAN_BTN_X,
            ARR_COLHEAD_Y + ARR_HEADER_BTN_Y,
            ARR_PAN_BTN_W,
            ARR_HEADER_BTN_H,
            Action::ArrangerPanChannel(ch),
        );
    }

    let playing_order = if eng.playing && matches!(eng.mode, PlayMode::Song | PlayMode::Jam) {
        Some(eng.song_pos)
    } else {
        None
    };
    let mut scroll = visible_scroll_offset(app.arr_scroll, slot, orders.max(1), ARR_VISIBLE);
    if app.follow_playback {
        if let Some(po) = playing_order {
            scroll = visible_scroll_offset(scroll, po, orders.max(1), ARR_VISIBLE);
        }
    }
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
        f.fill(0, y, ARR_SCROLL_X, ARR_ROW_H, row_bg);
        if play {
            f.fill(0, y, 2, ARR_ROW_H, LRED);
            f.text(2, y + 6, ">", YELLOW);
        }
        f.text(
            11,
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

    f.scrollbar_v(
        ARR_SCROLL_X,
        ARR_SCROLL_Y,
        ARR_SCROLL_W,
        ARR_SCROLL_H,
        orders,
        ARR_VISIBLE,
        scroll,
    );

    draw_pattern_channel_bar(f, app, module);
    if let Some((menu_slot, px, py)) = app.arr_slot_menu {
        draw_arranger_slot_menu(f, app, menu_slot, px, py, spots);
    }
    if let Some(popup) = app.arr_pan_popup {
        draw_arranger_pan_popup(f, module, eng, popup, spots);
    }
}

fn draw_arranger_pan_popup(
    f: &mut Frame,
    module: &Module,
    eng: &Engine,
    popup: ArrPanPopup,
    spots: &mut Vec<Hotspot>,
) {
    let ch = popup.channel;
    let channels = module.channels.clamp(1, MAX_CHANNELS);
    if ch >= channels {
        return;
    }
    let pan = eng
        .channel_pan
        .get(ch)
        .copied()
        .unwrap_or(DEFAULT_CHANNEL_PAN);
    let (px, py, pw, ph) = arr_pan_popup_rect(popup.anchor_x);
    f.fill(px + 2, py + 2, pw, ph, 0x000004);
    f.fill(px, py, pw, ph, 0x00081A);
    f.rect(px, py, pw, ph, YELLOW);
    f.fill(px + 1, py + 1, pw - 2, 13, PANEL_HEAD);
    f.text(px + 6, py + 3, &format!("PAN CH{:02}", ch + 1), YELLOW);
    let pan_txt = if pan == DEFAULT_CHANNEL_PAN {
        format!("{} C", pan)
    } else if pan < DEFAULT_CHANNEL_PAN {
        format!("{} L{}", pan, DEFAULT_CHANNEL_PAN - pan)
    } else {
        format!("{} R{}", pan, pan - DEFAULT_CHANNEL_PAN)
    };
    let txt_x = px + pw - 6 - pan_txt.chars().count() as i32 * 8;
    f.text(
        txt_x,
        py + 3,
        &pan_txt,
        if pan == DEFAULT_CHANNEL_PAN {
            LGRAY
        } else {
            LCYAN
        },
    );

    let (sx, sy, sw, sh) = arr_pan_slider_rect(popup.anchor_x);
    f.fill(sx, sy, sw, sh, BLACK);
    let center = sx + sw / 2;
    let pos = sx + ((pan as f32 / MAX_CHANNEL_PAN as f32) * (sw - 1) as f32).round() as i32;
    if pos > center {
        f.fill(center + 1, sy, pos - center, sh, LCYAN);
    } else if pos < center {
        f.fill(pos, sy, center - pos, sh, LCYAN);
    }
    f.rect(sx, sy, sw, sh, PANEL_LINE_DIM);
    f.vline(center, sy - 1, sh + 2, 0x7799BB);
    f.fill(pos.saturating_sub(1), sy - 1, 3, sh + 2, YELLOW);

    let specs: [(&str, Action, bool); 5] = [
        ("L", Action::ArrangerPanPreset(ch, 0), pan == 0),
        (
            "C",
            Action::ArrangerPanPreset(ch, DEFAULT_CHANNEL_PAN),
            pan == DEFAULT_CHANNEL_PAN,
        ),
        (
            "R",
            Action::ArrangerPanPreset(ch, MAX_CHANNEL_PAN),
            pan == MAX_CHANNEL_PAN,
        ),
        ("-", Action::ArrangerPanStep(ch, -ARR_PAN_STEP), false),
        ("+", Action::ArrangerPanStep(ch, ARR_PAN_STEP), false),
    ];
    for (idx, (label, action, active)) in specs.into_iter().enumerate() {
        let (bx, by, bw, bh) = arr_pan_button_rect(popup.anchor_x, idx);
        f.button(bx, by, bw, bh, label, LGRAY, 0x000066, active);
        spot(spots, bx, by, bw, bh, action);
    }
}

pub(super) fn draw_arranger_slot_menu(
    f: &mut Frame,
    app: &App,
    slot: usize,
    px: i32,
    py: i32,
    spots: &mut Vec<Hotspot>,
) {
    let (x, y, w, h) = arr_slot_menu_rect(px, py);
    f.fill(x + 2, y + 2, w, h, 0x000004);
    f.fill(x, y, w, h, 0x00081A);
    f.rect(x, y, w, h, YELLOW);
    f.fill(x + 1, y + 1, w - 2, ARR_SLOT_MENU_HEADER_H - 1, PANEL_HEAD);
    f.text(x + 6, y + 3, &format!("SLOT {:02X}", slot), YELLOW);
    let has_clip = app.arranger_clip.is_some();
    let labels: [(&str, bool); ARR_SLOT_MENU_COUNT] = [
        ("Play Slot", true),
        ("New Empty Slot", true),
        ("Duplicate Slot", true),
        ("Copy       ^C", true),
        ("Cut        ^X", true),
        ("Paste      ^V", has_clip),
        ("Paste Below", has_clip),
        ("Move Up    ^Up", true),
        ("Move Down  ^Dn", true),
        ("Delete    ^Del", true),
    ];
    for (idx, (label, enabled)) in labels.iter().enumerate() {
        let ry = y + ARR_SLOT_MENU_HEADER_H + idx as i32 * ARR_SLOT_MENU_ROW_H;
        let hovered = app.arr_slot_menu_hover == Some(idx);
        let bg = if hovered && *enabled {
            0x1B4076
        } else if idx % 2 == 0 {
            0x0E1C33
        } else {
            0x0A1628
        };
        f.fill(x + 1, ry, w - 2, ARR_SLOT_MENU_ROW_H, bg);
        if hovered && *enabled {
            f.rect(x + 1, ry, w - 2, ARR_SLOT_MENU_ROW_H, WHITE);
        }
        let fg = if !enabled {
            DGRAY
        } else if hovered {
            YELLOW
        } else {
            LGRAY
        };
        f.text_lim(x + 6, ry + 3, label, fg, ((w - 12) / 8) as usize);
        spot(
            spots,
            x + 1,
            ry,
            w - 2,
            ARR_SLOT_MENU_ROW_H,
            Action::ArrangerSlotMenuAction(idx),
        );
    }
}
