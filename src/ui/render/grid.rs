//! GRID screen: setup from instrument groups or built-in kits, plus the
//! vertical 16-row page grid over ordinary pattern channels.

use super::*;
use crate::drumsynth::KITS;
use crate::grid as grid_dom;

const GRID_PANEL_X: i32 = 8;
const GRID_PANEL_Y: i32 = 146;
const GRID_PANEL_W: i32 = MAIN_W - 16;
const GRID_PANEL_H: i32 = 348;

fn instrument_display_name(ins: &Instrument) -> &str {
    if !ins.name.is_empty() {
        ins.name.as_str()
    } else if let Some(s) = ins.samples.iter().find(|s| !s.name.is_empty()) {
        s.name.as_str()
    } else if ins.has_samples() {
        "(unnamed)"
    } else {
        "--"
    }
}

pub(super) fn draw_grid(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    f.panel(
        GRID_PANEL_X,
        GRID_PANEL_Y,
        GRID_PANEL_W,
        GRID_PANEL_H,
        "GRID",
        YELLOW,
    );
    if app.grid_setup_visible(module) {
        draw_grid_setup(f, app, module, spots);
    } else {
        draw_grid_editor(f, app, eng, module, spots);
    }
}

fn draw_grid_setup(f: &mut Frame, app: &App, module: &Module, spots: &mut Vec<Hotspot>) {
    let x0 = GRID_PANEL_X + 8;
    let y0 = GRID_PANEL_Y + 14;
    if !module.grids.is_empty() {
        f.button(
            x0 + GRID_PANEL_W - 16 - 88,
            y0 - 2,
            88,
            12,
            "BACK TO GRID",
            LGRAY,
            0x000066,
            false,
        );
        spot(
            spots,
            x0 + GRID_PANEL_W - 16 - 88,
            y0 - 2,
            88,
            12,
            Action::GridSetupClose,
        );
    }
    f.text(
        x0,
        y0,
        "GRID INSTRUMENTS  -  NON-DESTRUCTIVE VIEW OVER CHANNEL LINES",
        LCYAN,
    );
    let intro = "Pick a sidebar instrument group or a built-in drum kit to create one GRID instrument per group/kit. GRID attaches to ordinary channels without clearing their notes or groups: existing notes show as steps, and multiple GRIDs use non-overlapping channel spans.";
    let intro_lines = wrap_text(intro, 82);
    for (i, line) in intro_lines.iter().enumerate() {
        f.text(x0, y0 + 12 + i as i32 * 10, line, LGRAY);
    }
    let mut y_cursor = y0 + 12 + intro_lines.len() as i32 * 10 + 4;

    // Existing GRID instruments as clickable tabs (one active unit each).
    if !module.grids.is_empty() {
        f.text(x0, y_cursor, "EXISTING GRID INSTRUMENTS", LBLUE);
        let mut bx = x0;
        let mut by = y_cursor + 12;
        for (gi, grid) in module.grids.iter().enumerate() {
            let label = format!(
                "{} CH{:02}-{:02}",
                take_chars(&grid.name, 10),
                grid.base_channel + 1,
                grid.end_channel()
            );
            let bw = (label.chars().count() as i32 * 8 + 10).max(60);
            if bx + bw > x0 + GRID_PANEL_W - 16 {
                bx = x0;
                by += 14;
            }
            f.button(bx, by, bw, 12, &label, LGRAY, 0x000066, false);
            spot(spots, bx, by, bw, 12, Action::GridSelect(gi));
            bx += bw + 4;
        }
        y_cursor = by + 16;
    }

    // Target start-channel controls: the selected group/kit attaches to
    // start..start+columns-1 without clearing existing data.
    let target_y = y_cursor + 2;
    f.text(x0, target_y + 3, "GRID CHANNELS", LBLUE);
    let ctrl_x = x0 + 112;
    f.button(ctrl_x, target_y, 16, 14, "<", LGRAY, 0x000066, false);
    spot(spots, ctrl_x, target_y, 16, 14, Action::GridTargetPrev);
    let vx = ctrl_x + 18;
    f.fill(vx, target_y, 56, 14, 0x000008);
    f.rect(vx, target_y, 56, 14, PANEL_LINE_DIM);
    let target_base = app.grid_target_channel.unwrap_or(module.channels);
    let target_txt = if target_base < MAX_CHANNELS {
        format!("CH{:02}", target_base + 1)
    } else {
        "--".to_string()
    };
    f.text_center(vx + 28, target_y + 3, &target_txt, YELLOW);
    let next_x = vx + 58;
    f.button(next_x, target_y, 16, 14, ">", LGRAY, 0x000066, false);
    spot(spots, next_x, target_y, 16, 14, Action::GridTargetNext);
    let auto_x = next_x + 20;
    f.button(
        auto_x,
        target_y,
        38,
        14,
        "AUTO",
        LGRAY,
        0x000066,
        app.grid_target_channel.is_none(),
    );
    spot(spots, auto_x, target_y, 38, 14, Action::GridTargetAuto);
    let target_hint = match app.grid_target_channel {
        Some(base) if base < module.channels => "attaches (existing notes shown)".to_string(),
        Some(base) if base == module.channels => "appends at end".to_string(),
        Some(_) => "adds empty channels before GRID".to_string(),
        None if module.channels < MAX_CHANNELS => "auto append".to_string(),
        None => "full - choose a start".to_string(),
    };
    f.text(auto_x + 48, target_y + 3, &target_hint, LGRAY);
    f.text(
        x0,
        target_y + 16,
        "Nothing is cleared: existing notes, channel groups and arranger lanes stay.",
        DGRAY,
    );

    let groups = &module.instrument_groups;
    let groups_label_y = target_y + 32;
    f.text(x0, groups_label_y, "INSTRUMENT GROUPS", LBLUE);
    f.hline(
        x0 + 152,
        groups_label_y + 4,
        GRID_PANEL_W - 176,
        PANEL_LINE_DIM,
    );
    let list_y = groups_label_y + 12;
    if groups.is_empty() {
        f.text(x0, list_y, "No instrument groups yet.", YELLOW);
        let hint = "Shift-click instruments in the sidebar INSTRUMENTS list, then press Ctrl+G on F3 (or with the sidebar range selected).";
        for (i, line) in wrap_text(hint, 82).iter().enumerate() {
            f.text(x0, list_y + 12 + i as i32 * 10, line, LGRAY);
        }
    } else {
        for (gi, g) in groups.iter().enumerate() {
            let row = gi / 3;
            let col = gi % 3;
            let bx = x0 + col as i32 * 218;
            let by = list_y + row as i32 * 13;
            if by + 13 > GRID_PANEL_Y + GRID_PANEL_H - 96 {
                break;
            }
            let label = format!(
                "{}  I{:02X}-I{:02X}",
                take_chars(&g.name, 15),
                g.start + 1,
                g.start + g.count
            );
            f.button(bx, by, 210, 12, &label, LGRAY, 0x000066, false);
            spot(spots, bx, by, 210, 12, Action::GridCreateGroup(gi));
        }
    }

    let kits_y = if groups.is_empty() {
        list_y + 42
    } else {
        (list_y + ((groups.len().min(33) + 2) / 3) as i32 * 13 + 10).max(list_y + 52)
    };
    let kits_title = "DEFAULT DRUM KITS  (adapted from ShAIWhisperer's LoomTrak fork, MIT)";
    f.text(x0, kits_y, kits_title, LBLUE);
    let line_x = x0 + kits_title.chars().count() as i32 * 8 + 6;
    f.hline(
        line_x,
        kits_y + 4,
        (x0 + GRID_PANEL_W - 16 - line_x).max(0),
        PANEL_LINE_DIM,
    );
    let cards_y = kits_y + 12;
    for (ki, kit) in KITS.iter().enumerate() {
        let cx = x0 + ki as i32 * 131;
        let cw = 126;
        let ch = 48;
        f.fill(cx, cards_y, cw, ch, 0x000C1C);
        f.rect(cx, cards_y, cw, ch, PANEL_LINE_DIM);
        f.text(cx + 6, cards_y + 5, kit.name, YELLOW);
        for (li, line) in wrap_text(kit.blurb, 14).iter().take(2).enumerate() {
            f.text(cx + 6, cards_y + 18 + li as i32 * 10, line, LGRAY);
        }
        spot(spots, cx, cards_y, cw, ch, Action::GridCreateKit(ki));
    }
    f.text(
        x0,
        cards_y + 58,
        "Kits and their procedural drum synthesis by ShAIWhisperer (LoomTrak fork, MIT).",
        DGRAY,
    );
}

fn draw_grid_editor(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    module: &Module,
    spots: &mut Vec<Hotspot>,
) {
    if module.grids.is_empty() {
        return;
    }
    let total_grids = module.grids.len();
    let grid_idx = app.grid_index.min(total_grids - 1);
    let grid = &module.grids[grid_idx];
    let pat_idx = app.current_pattern_index(module);
    let rows = module
        .pattern_at(pat_idx)
        .map(|p| p.rows)
        .unwrap_or(DEFAULT_ROWS);
    let pages = grid_dom::page_count(rows);
    let page = app.grid_page.min(pages - 1);
    let x0 = GRID_PANEL_X + 8;
    let y0 = GRID_PANEL_Y + 14;
    let total_cols = grid.columns.len();
    let sel_col = app.grid_col.min(total_cols.saturating_sub(1));
    let sel_bounds = app.grid_sel.map(|s| s.bounds());

    // GRID instrument selector: each instrument group/kit is one unit;
    // Left/Right/Tab steps through GRID instruments in channel order.
    let nav_y = y0 - 2;
    f.button(x0, nav_y, 14, 12, "<", LGRAY, 0x000066, false);
    spot(spots, x0, nav_y, 14, 12, Action::GridPrev);
    let title = format!(
        "GRID: {} ({}/{})",
        take_chars(&grid.name, 14),
        grid_idx + 1,
        total_grids
    );
    let title_x = x0 + 18;
    f.text(title_x, y0, &title, YELLOW);
    let next_x = title_x + title.chars().count() as i32 * 8 + 6;
    f.button(next_x, nav_y, 14, 12, ">", LGRAY, 0x000066, false);
    spot(spots, next_x, nav_y, 14, 12, Action::GridNext);
    f.button(next_x + 18, nav_y, 48, 12, "+ GRID", LGRAY, 0x000066, false);
    spot(spots, next_x + 18, nav_y, 48, 12, Action::GridSetupOpen);
    let ch_end = grid.base_channel + total_cols;
    let info = format!(
        "CH{:02}-CH{:02}  P{:02X}  PAGE {}/{}",
        grid.base_channel + 1,
        ch_end,
        pat_idx,
        page + 1,
        pages
    );
    let ix = GRID_PANEL_X + GRID_PANEL_W - 12 - info.chars().count() as i32 * 8;
    f.text(ix, y0, &info, LCYAN);

    // Control strip.
    let by = y0 + 12;
    f.button(x0, by, 46, 14, "+ COL", LGRAY, 0x000066, false);
    spot(spots, x0, by, 46, 14, Action::GridColumnAdd);
    f.button(x0 + 50, by, 52, 14, "- LAST", LGRAY, 0x000066, false);
    spot(spots, x0 + 50, by, 52, 14, Action::GridColumnRemove);
    f.button(x0 + 106, by, 42, 14, "PICK", LGRAY, 0x000066, false);
    spot(spots, x0 + 106, by, 42, 14, Action::GridColumnPick(sel_col));
    f.button(x0 + 152, by, 54, 14, "< PAGE", LGRAY, 0x000066, false);
    spot(spots, x0 + 152, by, 54, 14, Action::GridPagePrev);
    f.text(x0 + 212, by + 3, &format!("{}/{}", page + 1, pages), YELLOW);
    f.button(x0 + 242, by, 54, 14, "PAGE >", LGRAY, 0x000066, false);
    spot(spots, x0 + 242, by, 54, 14, Action::GridPageNext);
    f.button(x0 + 300, by, 62, 14, "NEW PAT", LGRAY, 0x000066, false);
    spot(spots, x0 + 300, by, 62, 14, Action::NewPattern);
    f.button(
        x0 + 366,
        by,
        44,
        14,
        "ROOT",
        LGRAY,
        0x000066,
        app.grid_note_latch,
    );
    spot(spots, x0 + 366, by, 44, 14, Action::GridColumnRoot);
    let counts = if total_cols > grid_dom::GRID_VISIBLE_COLS {
        let first = app
            .grid_col_scroll
            .min(total_cols.saturating_sub(grid_dom::GRID_VISIBLE_COLS))
            + 1;
        format!(
            "COLS {:02}-{:02}/{:02}",
            first,
            first + grid_dom::GRID_VISIBLE_COLS - 1,
            total_cols
        )
    } else {
        format!("COLS {:02}", total_cols)
    };
    let cx = x0 + 414;
    f.text(cx, by + 3, &counts, LGRAY);
    let play_x = GRID_PANEL_X + GRID_PANEL_W - 8 - 68;
    let playing_pattern = eng.playing
        && eng.mode == PlayMode::Pattern
        && !eng.preview_grid_only
        && eng.preview_channels.is_none();
    f.button(
        play_x,
        by,
        68,
        14,
        "PLAY PAT",
        LGRAY,
        0x000066,
        playing_pattern,
    );
    spot(spots, play_x, by, 68, 14, Action::PlayPattern);

    // Selected column info strip.
    let info_y = y0 + 30;
    if let (Some(&ins_num), Some(ins)) = (
        grid.columns.get(sel_col),
        module.instruments.get(
            grid.columns
                .get(sel_col)
                .map(|&i| i.saturating_sub(1) as usize)
                .unwrap_or(0),
        ),
    ) {
        let ch = grid.channel_for_column(sel_col);
        let name = instrument_display_name(ins);
        let root = note_to_string(grid.root_note(sel_col));
        let sel_txt = format!("CH{:02}-{:02X}  {}  ROOT {}", ch + 1, ins_num, name, root);
        f.text_lim(
            x0,
            info_y,
            &sel_txt,
            WHITE,
            ((cx - x0 - 8) / 8).max(12) as usize,
        );
    }

    let scroll = app
        .grid_col_scroll
        .min(total_cols.saturating_sub(grid_dom::GRID_VISIBLE_COLS));
    let visible_cols = total_cols.min(grid_dom::GRID_VISIBLE_COLS);

    // Column headers: compact CHxx-II labels (channel + instrument slot).
    f.text(x0 + 2, GRID_COL_HEADER_Y + 3, "ROW", LBLUE);
    for vis_c in 0..visible_cols {
        let col_idx = scroll + vis_c;
        let Some(&ins_num) = grid.columns.get(col_idx) else {
            break;
        };
        let x = GRID_COL_X + vis_c as i32 * GRID_COL_PITCH;
        let ch = grid.channel_for_column(col_idx);
        let selected = col_idx == sel_col;
        let label = format!("CH{:02}-{:02X}", ch + 1, ins_num);
        let bg = if selected {
            0x1B2A55
        } else if vis_c % 2 == 0 {
            0x0E1C33
        } else {
            0x0A1628
        };
        f.fill(x, GRID_COL_HEADER_Y, GRID_COL_W, GRID_COL_HEADER_H, bg);
        f.rect(
            x,
            GRID_COL_HEADER_Y,
            GRID_COL_W,
            GRID_COL_HEADER_H,
            if selected { YELLOW } else { PANEL_LINE_DIM },
        );
        f.text(
            x + 1,
            GRID_COL_HEADER_Y + 3,
            &label,
            if selected { YELLOW } else { LCYAN },
        );
        spot(
            spots,
            x,
            GRID_COL_HEADER_Y,
            GRID_COL_W,
            GRID_COL_HEADER_H,
            Action::GridColumnPick(col_idx),
        );
    }

    let play_row = if eng.playing && eng.pattern_index == pat_idx && rows > 0 {
        let bar = eng.row / grid_dom::GRID_STEPS;
        if bar == page {
            Some(eng.row % grid_dom::GRID_STEPS)
        } else {
            None
        }
    } else {
        None
    };

    for row in 0..grid_dom::GRID_STEPS {
        let ry = GRID_ROWS_Y + row as i32 * GRID_ROW_H;
        let pattern_row = grid_dom::step_row(page, row);
        let valid = pattern_row < rows;
        let selected_row = row == app.grid_row;
        let playing_row = valid && play_row == Some(row);
        let grid_w = GRID_COL_X + visible_cols as i32 * GRID_COL_PITCH;
        if playing_row {
            f.fill(x0, ry, grid_w - x0, GRID_ROW_H, 0x122A3E);
        } else if selected_row {
            f.fill(x0, ry, grid_w - x0, GRID_ROW_H, 0x0C1C2C);
        }
        let row_col = if !valid {
            DGRAY
        } else if selected_row {
            YELLOW
        } else if playing_row {
            LCYAN
        } else if row % 4 == 0 {
            LGRAY
        } else {
            DGRAY
        };
        f.text(x0 + 8, ry + 4, &format!("{:02X}", pattern_row), row_col);

        for vis_c in 0..visible_cols {
            let col_idx = scroll + vis_c;
            if col_idx >= total_cols {
                break;
            }
            let sx = GRID_COL_X + vis_c as i32 * GRID_COL_PITCH;
            let sy = ry + 1;
            let step_data = grid_dom::read_step_data(module, grid_idx, pat_idx, col_idx, page, row);
            let on = step_data.on;
            let selected_cell = selected_row && col_idx == sel_col;
            let in_sel = sel_bounds.is_some_and(|(c0, c1, r0, r1)| {
                col_idx >= c0 && col_idx <= c1 && row >= r0 && row <= r1
            });
            let base = if !valid {
                0x04080C
            } else if row % 4 == 0 {
                if col_idx % 2 == 0 {
                    0x122036
                } else {
                    0x16263C
                }
            } else if col_idx % 2 == 0 {
                0x08121E
            } else {
                0x0C1828
            };
            let bg = if on {
                0x123D2B
            } else if in_sel {
                0x0D2B55
            } else {
                base
            };
            f.fill(sx, sy, GRID_COL_W, GRID_CELL_H, bg);
            if on {
                // Velocity level 1..=8 scales the inner bar width; pitched
                // steps also show their note name over the bar.
                let inner_max = GRID_COL_W - 8;
                let level = step_data.level.clamp(1, grid_dom::GRID_VEL_LEVELS) as i32;
                let span = grid_dom::GRID_VEL_LEVELS as i32 - 1;
                let bar_w = 6 + ((inner_max - 6) * (level - 1)) / span;
                f.fill(sx + 4, sy + 3, bar_w, GRID_CELL_H - 6, LGREEN);
                if step_data.note != grid_dom::GRID_NOTE {
                    let label = note_to_string(step_data.note);
                    let tw = label.chars().count() as i32 * 8;
                    let tx = sx + (GRID_COL_W - tw) / 2;
                    f.fill(tx - 2, sy + 3, tw + 4, GRID_CELL_H - 6, 0x04140C);
                    f.text(tx, sy + 3, &label, YELLOW);
                }
            }
            let border = if selected_cell {
                YELLOW
            } else if in_sel {
                LCYAN
            } else if on {
                LGREEN
            } else if !valid {
                0x10151C
            } else if row % 4 == 0 {
                0x2A4466
            } else {
                0x1A2A3C
            };
            f.rect(sx, sy, GRID_COL_W, GRID_CELL_H, border);
            spot(
                spots,
                sx,
                sy,
                GRID_COL_W,
                GRID_CELL_H,
                Action::GridStep(col_idx, row),
            );
        }
    }

    let hint_y = GRID_PANEL_Y + GRID_PANEL_H + 1;
    f.text(
        x0,
        hint_y,
        "Click=step  Piano=note  +/-=vel  Shift+Drag=select  Ctrl+C/X/V  Esc=clear",
        DGRAY,
    );
    f.text(
        x0,
        hint_y + 10,
        "Ctrl+E=gen  Ctrl+Up/Dn=rotate  F=flip  O=invert  Ctrl+L/R=mirror  Ctrl+D=dup",
        DGRAY,
    );
    f.text(
        x0,
        hint_y + 20,
        "Arrows/Tab=grid Pg I=pick Ins=+col Del=detach [ ]=oct F6=pat",
        DGRAY,
    );
    let credit = "GRID kits: ShAIWhisperer (MIT)";
    let c_x = MAIN_W - 8 - credit.chars().count() as i32 * 8;
    f.text(c_x, hint_y + 20, credit, DGRAY);
}
