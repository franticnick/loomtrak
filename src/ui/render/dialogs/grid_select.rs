//! Existing GRID instrument picker modal (opens from clicking the GRID name).

use super::*;
use crate::grid as grid_dom;

pub(super) fn draw_grid_select_modal(
    f: &mut Frame,
    eng: &Engine,
    state: &GridSelectState,
    spots: &mut Vec<Hotspot>,
) {
    let module = &eng.module;
    let (x, y, w, h) = grid_select_modal_rect();
    modal_frame(f, spots, x, y, w, h, "GRID INSTRUMENTS");
    f.text_lim(
        x + 14,
        y + 22,
        "Select an existing GRID instrument:",
        LGRAY,
        ((w - 28) / 8) as usize,
    );
    let lx = x + 12;
    let ly = y + 36;
    let lw = w - 24;
    let visible = crate::ui::layout::GRID_SELECT_VISIBLE;
    let row_h = crate::ui::layout::GRID_SELECT_ROW_H;
    let total = module.grids.len();
    let max_scroll = total.saturating_sub(visible);
    let scroll = state.scroll.min(max_scroll);
    for row in 0..visible {
        let i = scroll + row;
        if i >= total {
            break;
        }
        let grid = &module.grids[i];
        let selected = i == state.selected.min(total.saturating_sub(1));
        let acid = grid_dom::grid_has_acid(module, grid);
        let name = take_chars(&grid.name, 16);
        let label = format!(
            "{:02}  {:<16} CH{:02}-{:02}  {:02}C{}",
            i + 1,
            name,
            grid.base_channel + 1,
            grid.end_channel(),
            grid.columns.len(),
            if acid { " ACID" } else { "" }
        );
        let ry = ly + row as i32 * row_h;
        f.fill(
            lx,
            ry,
            lw - 10,
            row_h - 1,
            if selected {
                CURSOR_BG
            } else if row % 2 == 0 {
                0x000C1C
            } else {
                PANEL_BG
            },
        );
        f.rect(
            lx,
            ry,
            lw - 10,
            row_h - 1,
            if selected { YELLOW } else { PANEL_LINE_DIM },
        );
        f.text_lim(
            lx + 5,
            ry + 3,
            &label,
            if selected {
                YELLOW
            } else if acid {
                0xFF8833
            } else {
                LGRAY
            },
            ((lw - 24) / 8) as usize,
        );
        spot(spots, lx, ry, lw - 10, row_h - 1, Action::GridSelect(i));
    }
    if total > visible {
        f.scrollbar_v(
            lx + lw - 8,
            ly,
            7,
            visible as i32 * row_h - 1,
            total,
            visible,
            scroll,
        );
    }
    f.text_lim(
        x + 12,
        y + h - 21,
        "Wheel/Up/Dn  Enter/click  Esc",
        0x6688AA,
        30,
    );
    f.button(
        x + w - 92,
        y + h - 28,
        80,
        16,
        "CANCEL",
        WHITE,
        0x000066,
        false,
    );
    spot(
        spots,
        x + w - 92,
        y + h - 28,
        80,
        16,
        Action::GridSelectClose,
    );
}
