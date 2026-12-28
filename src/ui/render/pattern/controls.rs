//! Pattern selection frame, toolbar, scale menu, chord menu and pattern picker.

use super::*;

/// Outline the selected pattern block and draw its bottom-right button bar:
/// the Loop? checkbox (arms F5/Space to loop the selected rows/channels) and
/// ▼/▲ transpose buttons (one scale step when LOCK is on, else ±1 semitone).
pub(crate) fn draw_pattern_selection_frame(
    f: &mut Frame,
    app: &App,
    module: &Module,
    view_top: i32,
    row_px: i32,
    spots: &mut Vec<Hotspot>,
) {
    let Some(frame) = app.pattern_selection_frame_at(module, view_top, row_px) else {
        return;
    };
    let armed = app.pattern_sel_loop;
    let col = if armed { YELLOW } else { WHITE };
    f.rect(frame.x, frame.y, frame.w, frame.h, col);

    let (bx, by, bw, bh) = frame.toggle;
    f.fill(bx, by, bw, bh, if armed { 0x1B2A55 } else { 0x000A1A });
    f.rect(bx, by, bw, bh, col);
    f.text(bx + 2, by + 2, "Loop?", if armed { YELLOW } else { WHITE });
    let cx = bx + 42;
    let cy = by + 2;
    f.rect(cx, cy, 8, 8, if armed { YELLOW } else { LGRAY });
    if armed {
        f.line(cx + 1, cy + 1, cx + 6, cy + 6, YELLOW);
        f.line(cx + 6, cy + 1, cx + 1, cy + 6, YELLOW);
    }
    spot(spots, bx, by, bw, bh, Action::ToggleSelectionLoop);

    draw_selection_arrow(
        f,
        spots,
        frame.transpose_down,
        false,
        col,
        Action::SelectionTranspose(-1),
    );
    draw_selection_arrow(
        f,
        spots,
        frame.transpose_up,
        true,
        col,
        Action::SelectionTranspose(1),
    );
}

/// One of the selection bar's triangle transpose buttons (▼ when `up` is
/// false, ▲ when true).
pub(crate) fn draw_selection_arrow(
    f: &mut Frame,
    spots: &mut Vec<Hotspot>,
    rect: (i32, i32, i32, i32),
    up: bool,
    col: u32,
    action: Action,
) {
    let (x, y, w, h) = rect;
    f.fill(x, y, w, h, 0x000A1A);
    f.rect(x, y, w, h, col);
    let cx = x + w / 2;
    let top = y + (h - 5) / 2;
    for row in 0..5 {
        let half = if up { row } else { 4 - row };
        f.fill(cx - half, top + row, half * 2 + 1, 1, WHITE);
    }
    spot(spots, x, y, w, h, action);
}

pub(crate) fn pat_toolbar_button(
    f: &mut Frame,
    spots: &mut Vec<Hotspot>,
    x: i32,
    w: i32,
    label: &str,
    active: bool,
    tint: u8,
    action: Action,
) {
    let (bg, border, fg) = if active {
        match tint {
            1 => (0x660000, LRED, LRED),
            2 => (0x553300, 0xCC8800, YELLOW),
            _ => (CURSOR_BG, YELLOW, WHITE),
        }
    } else if tint == 3 {
        (0x000014, 0x182838, DGRAY)
    } else {
        (0x000044, PANEL_LINE_DIM, LGRAY)
    };
    let y = PAT_TOOLBAR_Y;
    f.fill(x, y, w, PAT_TOOLBAR_H, bg);
    f.rect(x, y, w, PAT_TOOLBAR_H, border);
    let tw = label.chars().count() as i32 * 8;
    if tw <= w - 2 {
        f.text(x + (w - tw) / 2, y + 1, label, fg);
    }
    spot(spots, x, y, w, PAT_TOOLBAR_H, action);
}

pub(crate) fn draw_pattern_toolbar(
    f: &mut Frame,
    app: &App,
    module: &Module,
    spots: &mut Vec<Hotspot>,
) {
    let y = PAT_TOOLBAR_Y;
    f.fill(0, y, MAIN_W, PAT_TOOLBAR_H, 0x000014);
    f.hline(0, y, MAIN_W, PANEL_LINE_DIM);
    let mut x = 2;
    pat_toolbar_button(f, spots, x, 46, "TOOLS", false, 0, Action::OpenPatternTools);
    x += 48;
    f.text(x, y + 1, "STEP", LBLUE);
    x += 34;
    pat_toolbar_button(f, spots, x, 12, "-", false, 0, Action::EditStepDec);
    x += 13;
    f.fill(x, y + 1, 18, PAT_TOOLBAR_H - 2, BLACK);
    f.rect(x, y + 1, 18, PAT_TOOLBAR_H - 2, PANEL_LINE_DIM);
    let step_txt = format!("{:>2}", app.edit_step);
    f.text(x + 1, y + 1, &step_txt, YELLOW);
    x += 19;
    pat_toolbar_button(f, spots, x, 12, "+", false, 0, Action::EditStepInc);
    x += 14;
    pat_toolbar_button(
        f,
        spots,
        x,
        42,
        "WRAP",
        app.pattern_wrap_next,
        0,
        Action::TogglePatternWrap,
    );
    x += 44;
    let cp_label = format!("CP:{}", app.copy_scope.short_label());
    pat_toolbar_button(
        f,
        spots,
        x,
        62,
        &cp_label,
        app.copy_scope != CopyScope::All,
        0,
        Action::CycleCopyScope,
    );
    x += 64;
    pat_toolbar_button(
        f,
        spots,
        x,
        44,
        "CHORD",
        app.chord_mode,
        0,
        Action::ToggleChordMode,
    );
    pat_toolbar_button(
        f,
        spots,
        PAT_CHORD_TYPE_BTN_X,
        PAT_CHORD_TYPE_BTN_W,
        app.chord_name(),
        app.chord_mode || app.chord_type_menu_open,
        0,
        Action::ChordTypeMenu,
    );
    x = PAT_CHORD_TYPE_BTN_X + PAT_CHORD_TYPE_BTN_W + 6;
    let edit_label = if app.edit_mode { "EDIT ON" } else { "EDIT OFF" };
    pat_toolbar_button(
        f,
        spots,
        x,
        68,
        edit_label,
        app.edit_mode,
        2,
        Action::ToggleEditMode,
    );
    x += 74;
    let has_sel = app.pattern_sel.is_some_and(|sel| !sel.is_single_cell());
    pat_toolbar_button(
        f,
        spots,
        x,
        72,
        "PLAY SEL",
        false,
        if has_sel { 0 } else { 3 },
        Action::PlaySelection,
    );
    let sel_x = x + 80;
    let sel_txt = match app.pattern_sel {
        Some(sel) => {
            let (r0, r1, c0, c1) = sel.bounds();
            format!("SEL {}x{}", r1 - r0 + 1, c1 - c0 + 1)
        }
        None => "SEL --".to_string(),
    };
    let scale_lock_x = 572;
    let max_chars = ((scale_lock_x - sel_x - 2) / 8).max(1) as usize;
    f.text_lim(sel_x, y + 1, &sel_txt, DGRAY, max_chars);
    let lock_tint = if module.scale_snaps() { 2 } else { 0 };
    pat_toolbar_button(
        f,
        spots,
        scale_lock_x,
        38,
        "LOCK",
        module.scale_lock,
        lock_tint,
        Action::JamScaleLockToggle,
    );
    let root_label = JAM_ROOT_NAMES[module.scale_root_pc() as usize];
    pat_toolbar_button(
        f,
        spots,
        612,
        22,
        root_label,
        module.scale_snaps(),
        0,
        Action::JamRootCycle,
    );
    pat_toolbar_button(
        f,
        spots,
        PAT_SCALE_BTN_X,
        PAT_SCALE_BTN_W,
        &module.scale_short(),
        module.scale_snaps()
            || (app.jam_scale_menu_open && app.scale_menu_anchor == Some(ScaleMenuAnchor::Pattern)),
        0,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Pattern),
    );
    if app.chord_type_menu_open {
        draw_chord_type_menu(f, app, spots);
    }
    if app.jam_scale_menu_open && app.scale_menu_anchor == Some(ScaleMenuAnchor::Pattern) {
        draw_scale_menu(f, app, module, ScaleMenuAnchor::Pattern, None, spots);
    }
}

/// Shared Chord-Type-style scrollable scale selector popup used by Pattern,
/// Jam, Song, and Grid. Includes built-in scales, custom scales, and a pinned
/// button to open the Custom Scale Editor modal.
pub(crate) fn draw_scale_menu(
    f: &mut Frame,
    app: &App,
    module: &Module,
    anchor: ScaleMenuAnchor,
    grid_popup: Option<(i32, i32)>,
    spots: &mut Vec<Hotspot>,
) {
    let total = module.scale_count();
    let visible = SCALE_MENU_VISIBLE.min(total.max(1));
    let scroll = app.scale_menu_scroll.min(total.saturating_sub(visible));
    let (x, y, w, h) = scale_menu_rect(anchor, total, grid_popup);
    f.fill(x + 2, y + 2, w, h, 0x000004);
    f.fill(x, y, w, h, 0x00081A);
    f.rect(x, y, w, h, WHITE);
    f.fill(x + 1, y + 1, w - 2, SCALE_MENU_HEADER_H - 1, PANEL_HEAD);
    f.text(x + 6, y + 3, "SCALE", YELLOW);
    let current = module.scale_idx();
    let counter = format!("{}/{}", current + 1, total);
    let cw = counter.chars().count() as i32 * 8;
    f.text(x + w - cw - 4, y + 3, &counter, LBLUE);
    for vis in 0..visible {
        let idx = scroll + vis;
        if idx >= total {
            break;
        }
        let (rx, ry, rw, rh) = scale_menu_item_rect(anchor, total, vis, grid_popup);
        let hovered = app.jam_scale_menu_hover == Some(idx);
        let selected = current == idx;
        let is_custom = module.is_custom_scale(idx);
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
        } else if is_custom {
            LCYAN
        } else {
            LGRAY
        };
        f.fill(rx, ry, rw, rh - 1, bg);
        f.rect(rx, ry, rw, rh - 1, border);
        if selected {
            f.text(rx + 4, ry + 3, "*", YELLOW);
        } else if is_custom {
            f.text(rx + 4, ry + 3, "+", LCYAN);
        }
        let name = module.scale_name_at(idx);
        f.text_lim(rx + 14, ry + 3, &name, fg, ((rw - 18) / 8).max(1) as usize);
        spot(spots, rx, ry, rw, rh, Action::JamScaleSelect(idx));
    }
    if total > SCALE_MENU_VISIBLE {
        f.scrollbar_v(
            x + w - 8,
            y + SCALE_MENU_HEADER_H + 1,
            7,
            visible as i32 * SCALE_MENU_ROW_H,
            total,
            visible,
            scroll,
        );
    }
    let (ex, ey, ew, eh) = scale_menu_edit_rect(anchor, total, grid_popup);
    f.button(ex, ey, ew, eh, "EDIT SCALES...", LCYAN, 0x001E34, false);
    spot(spots, ex, ey, ew, eh, Action::OpenScaleEditor);
}

pub(crate) fn draw_chord_type_menu(f: &mut Frame, app: &App, spots: &mut Vec<Hotspot>) {
    let (x, y, w, h) = pat_chord_menu_rect();
    f.fill(x + 2, y + 2, w, h, 0x000004);
    f.fill(x, y, w, h, 0x00081A);
    f.rect(x, y, w, h, WHITE);
    f.fill(x + 1, y + 1, w - 2, PAT_CHORD_MENU_HEADER_H - 1, PANEL_HEAD);
    f.text(x + 6, y + 4, "CHORD TYPE", YELLOW);
    for (idx, (name, _)) in CHORD_TYPES.iter().enumerate() {
        let (rx, ry, rw, rh) = pat_chord_menu_item_rect(idx);
        let hovered = app.chord_type_menu_hover == Some(idx);
        let selected = app.chord_type % CHORD_TYPES.len() == idx;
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
        f.fill(rx, ry, rw, rh - 1, bg);
        f.rect(rx, ry, rw, rh - 1, border);
        if selected {
            f.text(rx + 4, ry + 3, "*", YELLOW);
        }
        f.text_lim(rx + 14, ry + 3, name, fg, ((rw - 18) / 8) as usize);
        spot(spots, rx, ry, rw, rh, Action::ChordTypeSelect(idx));
    }
}

/// Header pattern selector drop-down: lists every pattern in the module with
/// row/event counts and order usage. Selecting a referenced pattern switches
/// to an order using it; unreferenced patterns open for direct editing.
pub(crate) fn draw_pattern_menu(
    f: &mut Frame,
    app: &App,
    module: &Module,
    spots: &mut Vec<Hotspot>,
) {
    if !app.pattern_menu_open {
        return;
    }
    let (x, y, w, h) = pattern_menu_rect();
    f.fill(x + 2, y + 2, w, h, 0x000004);
    f.fill(x, y, w, h, 0x00081A);
    f.rect(x, y, w, h, YELLOW);
    f.fill(x + 1, y + 1, w - 2, PATTERN_MENU_HEADER_H - 1, PANEL_HEAD);
    f.text(x + 6, y + 3, "PATTERNS", YELLOW);
    let total = module.patterns.len();
    let visible = PATTERN_MENU_VISIBLE;
    let scroll = app.pattern_menu_scroll.min(total.saturating_sub(visible));
    let current = app.current_pattern_index(module);
    let selected = app
        .pattern_menu_hover
        .unwrap_or(current)
        .min(total.saturating_sub(1));
    if total > 0 {
        let count = format!("{:02X}/{:02X}", selected, total);
        let cx = x + w - 6 - count.chars().count() as i32 * 8;
        f.text(cx, y + 3, &count, LBLUE);
    }
    for vis in 0..visible {
        let idx = scroll + vis;
        if idx >= total {
            break;
        }
        let (rx, ry, rw, rh) = pattern_menu_item_rect(vis);
        let hovered = app.pattern_menu_hover == Some(idx);
        let is_current = idx == current;
        let marked = app.pattern_menu_marks.contains(&idx);
        let bg = if hovered {
            0x1B4076
        } else if is_current {
            0x1B2A55
        } else if vis % 2 == 0 {
            0x0E1C33
        } else {
            0x0A1628
        };
        f.fill(rx, ry, rw, rh, bg);
        if hovered || is_current {
            f.rect(rx, ry, rw, rh, if hovered { WHITE } else { YELLOW });
        }
        f.text(
            rx + 3,
            ry + 2,
            if marked { "[x]" } else { "[ ]" },
            if marked { LCYAN } else { DGRAY },
        );
        let pc = pattern_color(idx);
        let (rows, events) = module
            .pattern_at(idx)
            .map(|p| (p.rows, p.cells.iter().filter(|c| !c.is_empty()).count()))
            .unwrap_or((0, 0));
        let used: Vec<usize> = module
            .orders
            .iter()
            .enumerate()
            .filter_map(|(oi, &p)| (p as usize == idx).then_some(oi))
            .collect();
        let mut lane_uses: Vec<(usize, usize)> = Vec::new();
        for slot in 0..module.orders.len() {
            for ch in 0..module.channels {
                if let LaneRef::Pattern(p) = module.lane_ref(slot, ch) {
                    if p as usize == idx && lane_uses.len() < 3 {
                        lane_uses.push((slot, ch));
                    }
                }
            }
        }
        let usage = if used.is_empty() && lane_uses.is_empty() {
            "unused".to_string()
        } else {
            let mut s = String::new();
            if !used.is_empty() {
                s.push_str("ORD ");
                for (i, &oi) in used.iter().take(3).enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    s.push_str(&format!("{:02X}", oi));
                }
                if used.len() > 3 {
                    s.push('+');
                }
            }
            if !lane_uses.is_empty() {
                if !s.is_empty() {
                    s.push(' ');
                }
                s.push_str("LANE ");
                for (i, &(slot, ch)) in lane_uses.iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    s.push_str(&format!("{:02X}:{}", slot, ch + 1));
                }
            }
            s
        };
        let marker = if is_current { "*" } else { " " };
        let label = format!(
            "{}P{:02X} {:>3}r {:>5}ev  {}",
            marker, idx, rows, events, usage
        );
        let fg = if hovered {
            YELLOW
        } else if is_current {
            WHITE
        } else if marked {
            LCYAN
        } else {
            pc
        };
        f.text_lim(rx + 30, ry + 2, &label, fg, ((rw - 34) / 8) as usize);
        spot(spots, rx, ry, rw, rh, Action::PatternSelect(idx));
    }
    if total > visible {
        f.scrollbar_v(
            x + w - 8,
            y + PATTERN_MENU_HEADER_H,
            7,
            visible as i32 * PATTERN_MENU_ROW_H,
            total,
            visible,
            scroll,
        );
    }
    let (nx, ny, nw, nh) = pattern_menu_new_btn_rect();
    f.button(nx, ny, nw, nh, "+ NEW", LGRAY, 0x000066, false);
    spot(spots, nx, ny, nw, nh, Action::PatternMenuNew);
    let (dx, dy, dw, dh) = pattern_menu_delete_btn_rect();
    let marked_count = app.pattern_menu_marks.len();
    let can_delete = marked_count > 0 || app.pattern_menu_hover.is_some();
    let del_label = if marked_count > 0 {
        format!("DELETE {}", marked_count)
    } else {
        "DELETE".to_string()
    };
    f.button(
        dx,
        dy,
        dw,
        dh,
        &del_label,
        if can_delete { LGRAY } else { DGRAY },
        0x000066,
        false,
    );
    spot(spots, dx, dy, dw, dh, Action::PatternMenuDelete);
    let hint = "Space=mark";
    let hx = nx + nw + 4;
    if hx + hint.chars().count() as i32 * 8 < dx - 2 {
        f.text(hx, ny + 4, hint, 0x4C6C8C);
    }
}
