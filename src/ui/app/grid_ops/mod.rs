//! GRID step-editor `impl App` methods split by responsibility.

use super::*;

mod acid;
pub(in crate::ui) use acid::{ACID_GRID_KNOBS, ACID_GRID_KNOB_LABELS};
mod area;
mod editing;
mod palette;
mod setup;

impl App {
    /// True when the vertical STEP view should show a single-column LOOM3
    /// grid as side-by-side page columns (all pages at once).
    pub(crate) fn grid_multipage_step_active(&self, module: &Module) -> bool {
        if self.grid_acid_view_active(module) {
            return false;
        }
        let Some(grid_idx) = Self::active_grid_index(module, self.grid_index) else {
            return false;
        };
        let grid = &module.grids[grid_idx];
        if grid.columns.len() != 1 {
            return false;
        }
        let Some(&ins) = grid.columns.first() else {
            return false;
        };
        if !crate::grid::is_acid_instrument(module, ins) {
            return false;
        }
        let (_, rows) = Self::grid_pattern_info(module, self.selected_order, self.pattern_edit);
        crate::grid::page_count(rows) >= 2
    }

    /// Click/Enter one GRID step using the selected palette color. An off cell
    /// paints the selected instrument, a lit cell with the same instrument
    /// clears, and a lit cell with another instrument repaints (keeping note,
    /// velocity and effect).
    pub fn grid_toggle_step(&mut self, col: usize, row: usize) {
        self.grid_last_click = None;
        let row = row.min(crate::grid::GRID_STEPS - 1);
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).and_then(|grid_idx| {
                let grid = &eng.module.grids[grid_idx];
                let (pat_idx, rows) =
                    Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
                let pages = crate::grid::page_count(rows);
                let page = self.grid_page.min(pages - 1);
                let total_cols = grid.columns.len();
                if total_cols == 0 {
                    return None;
                }
                let col = col.min(total_cols - 1);
                let paint = Self::resolve_grid_paint(&eng.module, grid_idx, self.grid_paint, col)
                    .unwrap_or(1);
                let paint_note =
                    Self::resolve_grid_paint_note(&eng.module, grid_idx, self.grid_paint_note, col);
                Some((
                    pat_idx, rows, page, grid_idx, col, total_cols, paint, paint_note,
                ))
            })
        };
        let Some((pat_idx, rows, page, grid_idx, col, total_cols, paint, paint_note)) = info else {
            self.set_status("Create a GRID instrument first");
            return;
        };
        let pattern_row = crate::grid::step_row(page, row);
        if pattern_row >= rows {
            self.set_status("That step is past the end of the pattern");
            return;
        }
        self.grid_col = col;
        self.grid_row = row;
        self.grid_page = page;
        self.grid_ensure_col_scroll(col, total_cols);
        let (before, before_data, changed) = {
            let mut eng = self.lock();
            let before = eng.module.patterns.get(pat_idx).cloned();
            let before_data =
                crate::grid::read_step_data(&eng.module, grid_idx, pat_idx, col, page, row);
            let changed = crate::grid::click_paint_step_with_note_vel(
                &mut eng.module,
                grid_idx,
                pat_idx,
                col,
                page,
                row,
                paint,
                paint_note,
                self.grid_paint_velocity,
            );
            (before, before_data, changed)
        };
        if changed {
            if let Some(before) = before {
                self.push_undo_labeled(pat_idx, &before, "GRID step");
            }
            let (name, target_note) = {
                let eng = self.lock();
                let note = paint_note.unwrap_or_else(|| {
                    eng.module
                        .grids
                        .get(grid_idx)
                        .map(|g| g.root_note(col))
                        .unwrap_or(crate::grid::GRID_NOTE)
                });
                (Self::grid_instrument_name(&eng.module, paint), note)
            };
            let exact_match = before_data.on
                && if paint_note == Some(NOTE_OFF) {
                    before_data.note == NOTE_OFF
                } else {
                    before_data.instrument == paint
                        && paint_note.is_none_or(|n| before_data.note == n)
                };
            let action = if exact_match {
                "cleared"
            } else if before_data.on {
                "repainted"
            } else {
                "painted"
            };
            self.set_status(format!(
                "GRID column {} row {:02X} {} I{:02X} {} {}",
                col + 1,
                pattern_row,
                action,
                paint,
                note_to_string(target_note),
                name
            ));
        }
    }
}
