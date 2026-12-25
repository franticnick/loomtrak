//! GRID editor, note picker, and palette popup mouse handlers.

use super::*;

impl App {
    /// Map a screen coordinate to a visible GRID `(column, step)` cell.
    pub(super) fn grid_cell_at(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        let eng = self.lock();
        let grid = eng.module.grids.get(
            self.grid_index
                .min(eng.module.grids.len().saturating_sub(1)),
        )?;
        let total_cols = grid.columns.len();
        if total_cols == 0 {
            return None;
        }
        let visible_cols = total_cols.min(crate::grid::GRID_VISIBLE_COLS);
        let rows_h = crate::grid::GRID_STEPS as i32 * GRID_ROW_H;
        if x < GRID_COL_X
            || x >= GRID_COL_X + visible_cols as i32 * GRID_COL_PITCH
            || y < GRID_ROWS_Y
            || y >= GRID_ROWS_Y + rows_h
        {
            return None;
        }
        let step = ((y - GRID_ROWS_Y) / GRID_ROW_H) as usize;
        let vis = ((x - GRID_COL_X) / GRID_COL_PITCH) as usize;
        let scroll = self
            .grid_col_scroll
            .min(total_cols.saturating_sub(crate::grid::GRID_VISIBLE_COLS));
        let col = (scroll + vis).min(total_cols - 1);
        Some((col, step))
    }

    /// Note/scale picker popup mouse handling: hover auditions notes, clicks
    /// inside dispatch the rendered popup hotspots, and a click outside closes
    /// the picker without touching the grid underneath.
    pub(super) fn handle_grid_note_picker_mouse(&mut self, x: i32, y: i32, clicked: bool) -> bool {
        if self.grid_note_picker.is_none() {
            return false;
        }
        self.update_grid_note_picker_hover(x, y);
        let Some(popup) = self.grid_note_picker else {
            return true;
        };
        if clicked {
            let size = {
                let eng = self.lock();
                if self.screen != Screen::Grid || self.grid_setup_visible(&eng.module) {
                    None
                } else {
                    Self::active_grid_index(&eng.module, self.grid_index).map(|gi| {
                        let grid = &eng.module.grids[gi];
                        let notes = scale_notes_in_two_octaves(
                            grid.scale_root_pc(),
                            grid.scale_idx(),
                            popup.octave,
                        );
                        grid_note_popup_size(notes.len())
                    })
                }
            };
            let Some((w, h)) = size else {
                self.grid_close_note_picker();
                return true;
            };
            let inside = x >= popup.x && x < popup.x + w && y >= popup.y && y < popup.y + h;
            if inside {
                if let Some(action) = self.hotspot_at(x, y) {
                    self.execute_action(action);
                } else if popup.scale_menu_open {
                    self.grid_note_scale_menu_toggle();
                }
            } else {
                self.grid_close_note_picker();
            }
        }
        true
    }

    /// Palette popup mouse handling: hover audits swatches, a left click picks
    /// the hovered instrument and closes the popup, and a click outside closes
    /// it without painting the underlying grid. Returns true when consumed.
    pub(super) fn handle_grid_palette_popup_mouse(&mut self, x: i32, y: i32, clicked: bool) -> bool {
        if self.grid_palette_popup.is_none() {
            return false;
        }
        self.update_grid_palette_popup_hover(x, y);
        let Some(popup) = self.grid_palette_popup else {
            return true;
        };
        if !clicked {
            return true;
        }
        let entries = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
                .map(|gi| crate::grid::grid_palette_instruments(&eng.module, &eng.module.grids[gi]))
                .unwrap_or_default()
        };
        let pick = grid_palette_popup_hit(popup.x, popup.y, entries.len(), x, y)
            .and_then(|i| entries.get(i).copied());
        if let Some(ins) = pick {
            // Close first so the hover audition stops; choosing a color should
            // not leave a looping synth preview playing until a cell is drawn.
            self.grid_close_palette_popup();
            self.grid_choose_palette(ins, false);
        } else {
            self.grid_close_palette_popup();
        }
        true
    }

    /// Shift+drag selects a GRID beat block; after Ctrl+C a plain left click on
    /// another cell pastes the copied block there. Returns true when the event
    /// was consumed by GRID selection/paste/step handling.
    pub(super) fn handle_grid_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
        shift: bool,
    ) -> bool {
        if self.screen != Screen::Grid
            || self.grid_setup_mode
            || self.lock().module.grids.is_empty()
        {
            self.grid_drag_active = false;
            self.grid_drag_moved = false;
            return false;
        }
        if self.grid_drag_active {
            if down {
                if let Some((col, row)) = self.grid_cell_at(x, y) {
                    let mut moved = false;
                    if let Some(sel) = self.grid_sel.as_mut() {
                        if sel.col != col || sel.row != row {
                            sel.col = col;
                            sel.row = row;
                            moved = true;
                        }
                    }
                    self.grid_col = col;
                    self.grid_row = row;
                    let total_cols = {
                        let eng = self.lock();
                        eng.module
                            .grids
                            .get(
                                self.grid_index
                                    .min(eng.module.grids.len().saturating_sub(1)),
                            )
                            .map(|g| g.columns.len())
                            .unwrap_or(0)
                    };
                    self.grid_ensure_col_scroll(col, total_cols);
                    if moved {
                        self.grid_drag_moved = true;
                    }
                }
            }
            if released {
                if self.grid_drag_moved {
                    if let Some(sel) = self.grid_sel {
                        let (c0, c1, r0, r1) = sel.bounds();
                        self.set_status(format!(
                            "Selected {} cols x {} steps GRID block (Ctrl+C copy, Ctrl+X cut, click to paste)",
                            c1 - c0 + 1,
                            r1 - r0 + 1
                        ));
                    }
                } else {
                    self.grid_sel = None;
                }
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
            }
            return true;
        }
        if self.grid_paint_drag {
            if down {
                if let Some((col, row)) = self.grid_cell_at(x, y) {
                    self.grid_drag_paint_to(col, row);
                }
                return true;
            }
            if released {
                self.grid_end_paint_drag();
            }
            return true;
        }
        if !clicked {
            return false;
        }
        let Some((col, row)) = self.grid_cell_at(x, y) else {
            return false;
        };
        self.grid_note_latch = false;
        let total_cols = {
            let eng = self.lock();
            eng.module
                .grids
                .get(
                    self.grid_index
                        .min(eng.module.grids.len().saturating_sub(1)),
                )
                .map(|g| g.columns.len())
                .unwrap_or(0)
        };
        if total_cols == 0 {
            return false;
        }
        if shift {
            let (anchor_col, anchor_row) = match self.grid_sel {
                Some(sel) => (sel.anchor_col, sel.anchor_row),
                None => (col, row),
            };
            self.grid_last_click = None;
            self.grid_sel = Some(GridSelection {
                anchor_col,
                anchor_row,
                col,
                row,
            });
            self.grid_drag_active = true;
            self.grid_drag_moved = anchor_col != col || anchor_row != row;
            self.grid_col = col;
            self.grid_row = row;
            self.grid_ensure_col_scroll(col, total_cols);
            return true;
        }
        if self.grid_sel.is_some() && self.grid_clip.is_some() {
            self.grid_last_click = None;
            self.grid_paste_at(col, row);
            return true;
        }
        if self.grid_sel.is_some() {
            self.grid_sel = None;
        }
        let now = Instant::now();
        let double = self.grid_last_click.is_some_and(|(c, r, t)| {
            c == col && r == row && now.duration_since(t) <= Duration::from_millis(400)
        });
        if double {
            self.grid_last_click = None;
            self.grid_clear_step_at(col, row);
        } else {
            self.grid_last_click = Some((col, row, now));
            self.grid_begin_paint_drag(col, row);
        }
        true
    }

}
