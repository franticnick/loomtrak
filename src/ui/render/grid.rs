//! GRID screen: setup from instrument groups or built-in kits, plus the
//! 16-step page grid over ordinary pattern channels.

use super::*;
use crate::drumsynth::KITS;
use crate::grid as grid_dom;

const GRID_PANEL_X: i32 = 8;
const GRID_PANEL_Y: i32 = 146;
const GRID_PANEL_W: i32 = MAIN_W - 16;
const GRID_PANEL_H: i32 = 348;
const GRID_ROW_Y: i32 = 206;
const GRID_ROW_H: i32 = 14;
const GRID_LABEL_X: i32 = 16;
const GRID_LABEL_W: i32 = 164;
const GRID_STEP_X: i32 = 184;
const GRID_STEP_PITCH: i32 = 30;
const GRID_STEP_W: i32 = 29;
const GRID_STEP_H: i32 = 12;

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
    if module.grid.is_none() {
        draw_grid_setup(f, module, spots);
    } else {
        draw_grid_editor(f, app, eng, module, spots);
    }
}

fn draw_grid_setup(f: &mut Frame, module: &Module, spots: &mut Vec<Hotspot>) {
    let x0 = GRID_PANEL_X + 8;
    let y0 = GRID_PANEL_Y + 14;
    f.text(
        x0,
        y0,
        "STEP GRID OF INSTRUMENT GROUPS  -  ONE ROW = ONE PATTERN CHANNEL",
        LCYAN,
    );
    let intro = "Pick a sidebar instrument group to allocate its channels and channel group, or start from a built-in drum kit. Steps write ordinary C-4 pattern notes.";
    for (i, line) in wrap_text(intro, 82).iter().enumerate() {
        f.text(x0, y0 + 12 + i as i32 * 10, line, LGRAY);
    }

    let groups = &module.instrument_groups;
    let groups_label_y = y0 + 38;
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
            if by + 13 > GRID_PANEL_Y + 210 {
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
    let Some(grid) = module.grid.as_ref() else {
        return;
    };
    let pat_idx = app.current_pattern_index(module);
    let rows = module
        .pattern_at(pat_idx)
        .map(|p| p.rows)
        .unwrap_or(DEFAULT_ROWS);
    let pages = grid_dom::page_count(rows);
    let page = app.grid_page.min(pages - 1);
    let x0 = GRID_PANEL_X + 8;
    let y0 = GRID_PANEL_Y + 14;

    f.text(
        x0,
        y0,
        &format!("GRID: {}", take_chars(&grid.name, 24)),
        YELLOW,
    );
    let ch_end = grid.base_channel + grid.rows.len();
    let info = format!(
        "CH{:02X}-CH{:02X}  P{:02X}  PAGE {}/{}",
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
    f.button(x0, by, 52, 14, "+ ROW", LGRAY, 0x000066, false);
    spot(spots, x0, by, 52, 14, Action::GridRowAdd);
    f.button(x0 + 56, by, 58, 14, "- LAST", LGRAY, 0x000066, false);
    spot(spots, x0 + 56, by, 58, 14, Action::GridRowRemove);
    f.button(x0 + 118, by, 54, 14, "PICK", LGRAY, 0x000066, false);
    spot(
        spots,
        x0 + 118,
        by,
        54,
        14,
        Action::GridRowPick(app.grid_row),
    );
    f.button(x0 + 182, by, 56, 14, "< PAGE", LGRAY, 0x000066, false);
    spot(spots, x0 + 182, by, 56, 14, Action::GridPagePrev);
    f.text(x0 + 244, by + 3, &format!("{}/{}", page + 1, pages), YELLOW);
    f.button(x0 + 276, by, 56, 14, "PAGE >", LGRAY, 0x000066, false);
    spot(spots, x0 + 276, by, 56, 14, Action::GridPageNext);
    f.button(x0 + 340, by, 64, 14, "NEW PAT", LGRAY, 0x000066, false);
    spot(spots, x0 + 340, by, 64, 14, Action::NewPattern);
    f.text(
        x0 + 414,
        by + 3,
        &format!("ROWS {}  STEP {}", grid.rows.len(), app.grid_step + 1),
        LGRAY,
    );

    // Column header.
    let hy = GRID_ROW_Y - 12;
    f.text(GRID_LABEL_X + 3, hy, "CHANNEL  INS  NAME", LBLUE);
    for c in 0..grid_dom::GRID_STEPS {
        let sx = GRID_STEP_X + c as i32 * GRID_STEP_PITCH;
        let label = format!("{}", c + 1);
        let tx = sx + (GRID_STEP_W - label.chars().count() as i32 * 8) / 2;
        let col = if c % 4 == 0 { LBLUE } else { DGRAY };
        f.text(tx, hy, &label, col);
    }

    let scroll = app
        .grid_row_scroll
        .min(grid.rows.len().saturating_sub(grid_dom::GRID_ROWS_VISIBLE));
    let visible = grid.rows.len().min(grid_dom::GRID_ROWS_VISIBLE);
    let play_step = if eng.playing && eng.pattern_index == pat_idx && rows > 0 {
        let bar = eng.row / grid_dom::GRID_STEPS;
        if bar == page {
            Some(eng.row % grid_dom::GRID_STEPS)
        } else {
            None
        }
    } else {
        None
    };

    for vis in 0..visible {
        let row_idx = scroll + vis;
        let Some(&ins_num) = grid.rows.get(row_idx) else {
            break;
        };
        let ry = GRID_ROW_Y + vis as i32 * GRID_ROW_H;
        let selected_row = row_idx == app.grid_row;
        let ch = grid.channel_for_row(row_idx);
        let ins = module.instruments.get((ins_num.saturating_sub(1)) as usize);
        let name = ins.map(instrument_display_name).unwrap_or("--");
        let label = format!("CH{:02} {:02X} {}", ch + 1, ins_num, name);
        let lbg = if selected_row { 0x1B2A55 } else { 0x000C1C };
        f.fill(GRID_LABEL_X, ry + 1, GRID_LABEL_W, 12, lbg);
        f.rect(
            GRID_LABEL_X,
            ry + 1,
            GRID_LABEL_W,
            12,
            if selected_row { YELLOW } else { PANEL_LINE_DIM },
        );
        f.text_lim(
            GRID_LABEL_X + 3,
            ry + 3,
            &label,
            if selected_row { YELLOW } else { LGRAY },
            20,
        );
        spot(
            spots,
            GRID_LABEL_X,
            ry + 1,
            GRID_LABEL_W,
            12,
            Action::GridRowPick(row_idx),
        );

        for c in 0..grid_dom::GRID_STEPS {
            let sx = GRID_STEP_X + c as i32 * GRID_STEP_PITCH;
            let sy = ry + 1;
            let pattern_row = grid_dom::step_row(page, c);
            let valid = pattern_row < rows;
            let on = grid_dom::read_step(module, pat_idx, row_idx, page, c);
            let selected_cell = selected_row && c == app.grid_step;
            let playing = valid && play_step == Some(c);
            let base = if c % 4 == 0 { 0x122036 } else { 0x08121E };
            let bg = if !valid {
                0x04080C
            } else if on {
                0x123D2B
            } else {
                base
            };
            f.fill(sx, sy, GRID_STEP_W, GRID_STEP_H, bg);
            if on {
                f.fill(sx + 4, sy + 3, GRID_STEP_W - 8, GRID_STEP_H - 6, LGREEN);
            }
            let border = if selected_cell {
                YELLOW
            } else if playing {
                LCYAN
            } else if on {
                LGREEN
            } else if !valid {
                0x10151C
            } else if c % 4 == 0 {
                0x2A4466
            } else {
                0x1A2A3C
            };
            f.rect(sx, sy, GRID_STEP_W, GRID_STEP_H, border);
            spot(
                spots,
                sx,
                sy,
                GRID_STEP_W,
                GRID_STEP_H,
                Action::GridStep(row_idx, c),
            );
        }
    }

    let shown_first = scroll + 1;
    let shown_last = (scroll + visible).min(grid.rows.len());
    f.text(
        x0,
        GRID_PANEL_Y + GRID_PANEL_H + 4,
        &format!(
            "Rows {}-{}/{}  Click=step  Row=pick  Ins=+row  Del=-last  PgUp/Dn=page",
            shown_first,
            shown_last,
            grid.rows.len()
        ),
        DGRAY,
    );
    let credit = "Kits: ShAIWhisperer's LoomTrak fork (MIT)";
    let cx = MAIN_W - 8 - credit.chars().count() as i32 * 8;
    f.text(cx, GRID_PANEL_Y + GRID_PANEL_H + 16, credit, DGRAY);
}
