//! GRID paint drag, clipboard, column management, picker, and paging.

use super::*;

impl App {
    /// Begin a plain left-drag paint stroke on one GRID cell. The first cell
    /// uses click semantics (paint / repaint / clear) and the pre-stroke
    /// pattern is snapshotted so the whole stroke undoes as one step on release.
    pub fn grid_begin_paint_drag(&mut self, col: usize, row: usize) {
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
        self.grid_note_latch = false;
        let (before, before_data, changed) = {
            let mut eng = self.lock();
            let before = eng.module.patterns.get(pat_idx).cloned();
            let before_data =
                crate::grid::read_step_data(&eng.module, grid_idx, pat_idx, col, page, row);
            let changed = crate::grid::paint_step_with_note_vel(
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
        self.grid_paint_drag = true;
        self.grid_paint_last = Some((page, col, row));
        self.grid_paint_before = before.map(|b| (pat_idx, b));
        if changed {
            let name = {
                let eng = self.lock();
                Self::grid_instrument_name(&eng.module, paint)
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
                "GRID column {} row {:02X} {} I{:02X} {} (drag to draw)",
                col + 1,
                pattern_row,
                action,
                paint,
                name
            ));
        } else {
            let (name, note_val) = {
                let eng = self.lock();
                let note_val = paint_note.unwrap_or(if before_data.on {
                    before_data.note
                } else {
                    crate::grid::GRID_NOTE
                });
                (Self::grid_instrument_name(&eng.module, paint), note_val)
            };
            self.set_status(format!(
                "GRID column {} row {:02X} selected I{:02X} {} {} (double-click clears)",
                col + 1,
                pattern_row,
                paint,
                note_to_string(note_val),
                name
            ));
        }
    }

    /// Clear one GRID step (double-click) as one undoable edit.
    pub fn grid_clear_step_at(&mut self, col: usize, row: usize) {
        let row = row.min(crate::grid::GRID_STEPS - 1);
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).and_then(|grid_idx| {
                let grid = &eng.module.grids[grid_idx];
                let total_cols = grid.columns.len();
                if total_cols == 0 {
                    return None;
                }
                let (pat_idx, rows) =
                    Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
                let pages = crate::grid::page_count(rows);
                let page = self.grid_page.min(pages - 1);
                let col = col.min(total_cols - 1);
                Some((pat_idx, rows, page, grid_idx, col, total_cols))
            })
        };
        let Some((pat_idx, rows, page, grid_idx, col, total_cols)) = info else {
            return;
        };
        let pattern_row = crate::grid::step_row(page, row);
        if pattern_row >= rows {
            return;
        }
        self.grid_col = col;
        self.grid_row = row;
        self.grid_page = page;
        self.grid_ensure_col_scroll(col, total_cols);
        self.grid_note_latch = false;
        let (before, changed) = {
            let mut eng = self.lock();
            let before = eng.module.patterns.get(pat_idx).cloned();
            let changed =
                crate::grid::clear_step(&mut eng.module, grid_idx, pat_idx, col, page, row);
            (before, changed)
        };
        if changed {
            if let Some(before) = before {
                self.push_undo_labeled(pat_idx, &before, "GRID clear");
            }
            self.set_status(format!(
                "GRID column {} row {:02X} cleared",
                col + 1,
                pattern_row
            ));
        }
    }

    /// Clear the selected GRID beat block (all lit steps inside it), or the
    /// cursor step when no block is selected. Used by Delete/Backspace in the
    /// GRID editor; one undo step.
    pub fn grid_clear_selection_or_cursor(&mut self) {
        let target = {
            let eng = self.lock();
            Self::grid_area_target(
                &eng.module,
                self.grid_index,
                self.selected_order,
                self.pattern_edit,
                self.grid_page,
                self.grid_col,
                self.grid_row,
                self.grid_sel,
                true,
            )
        };
        let Some(t) = target else {
            self.set_status("Create a GRID instrument first");
            return;
        };
        let single = t.col0 == t.col1 && t.step0 == t.step1;
        let (before, changed) = {
            let mut eng = self.lock();
            let before = eng.module.patterns.get(t.pat_idx).cloned();
            let mut changed = 0usize;
            for col in t.col0..=t.col1 {
                for step in t.step0..=t.step1 {
                    if crate::grid::clear_step(
                        &mut eng.module,
                        t.grid,
                        t.pat_idx,
                        col,
                        t.page,
                        step,
                    ) {
                        changed += 1;
                    }
                }
            }
            (before, changed)
        };
        if changed > 0 {
            if let Some(before) = before {
                self.push_undo_labeled(t.pat_idx, &before, "GRID clear");
            }
            if single {
                self.set_status(format!(
                    "GRID column {} row {:02X} cleared",
                    t.col0 + 1,
                    crate::grid::step_row(t.page, t.step0)
                ));
            } else {
                self.set_status(format!(
                    "Cleared {} GRID step{} in selection",
                    changed,
                    if changed == 1 { "" } else { "s" }
                ));
            }
        } else if single {
            self.set_status("GRID step is already empty");
        } else {
            self.set_status("No lit GRID steps in the selection to clear");
        }
    }

    /// Continue an active paint stroke over a newly entered GRID cell. Forced
    /// paint: never clears a cell, only adds or recolors it with the paint
    /// instrument. Returns true while the stroke is active (event consumed).
    pub fn grid_drag_paint_to(&mut self, col: usize, row: usize) -> bool {
        if !self.grid_paint_drag {
            return false;
        }
        let row = row.min(crate::grid::GRID_STEPS - 1);
        let info = {
            let eng = self.lock();
            let Some(grid_idx) = Self::active_grid_index(&eng.module, self.grid_index) else {
                return true;
            };
            let grid = &eng.module.grids[grid_idx];
            let total_cols = grid.columns.len();
            if total_cols == 0 {
                return true;
            }
            let (pat_idx, rows) =
                Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
            let pages = crate::grid::page_count(rows);
            let page = self.grid_page.min(pages - 1);
            let col = col.min(total_cols - 1);
            let paint =
                Self::resolve_grid_paint(&eng.module, grid_idx, self.grid_paint, col).unwrap_or(1);
            let paint_note =
                Self::resolve_grid_paint_note(&eng.module, grid_idx, self.grid_paint_note, col);
            (
                pat_idx, rows, page, grid_idx, col, total_cols, paint, paint_note,
            )
        };
        let (pat_idx, rows, page, grid_idx, col, total_cols, paint, paint_note) = info;
        if self.grid_paint_last == Some((page, col, row)) {
            return true;
        }
        let pattern_row = crate::grid::step_row(page, row);
        if pattern_row >= rows {
            return true;
        }
        self.grid_col = col;
        self.grid_row = row;
        self.grid_page = page;
        self.grid_ensure_col_scroll(col, total_cols);
        self.grid_paint_last = Some((page, col, row));
        let (before_data, changed) = {
            let mut eng = self.lock();
            let before_data =
                crate::grid::read_step_data(&eng.module, grid_idx, pat_idx, col, page, row);
            let changed = crate::grid::paint_step_with_note_vel(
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
            (before_data, changed)
        };
        if changed {
            let name = {
                let eng = self.lock();
                Self::grid_instrument_name(&eng.module, paint)
            };
            let action = if before_data.on {
                "repainted"
            } else {
                "painted"
            };
            self.set_status(format!(
                "GRID column {} row {:02X} {} I{:02X} {} (drag to draw)",
                col + 1,
                pattern_row,
                action,
                paint,
                name
            ));
        }
        true
    }

    /// Finish an active paint stroke, recording one undo step when anything
    /// changed during the drag.
    pub fn grid_end_paint_drag(&mut self) {
        self.grid_paint_drag = false;
        self.grid_paint_last = None;
        let Some((pat_idx, before)) = self.grid_paint_before.take() else {
            return;
        };
        let changed = {
            let eng = self.lock();
            eng.module
                .patterns
                .get(pat_idx)
                .map(|p| p.cells != before.cells)
                .unwrap_or(false)
        };
        if changed {
            self.push_undo_labeled(pat_idx, &before, "GRID paint");
        }
    }

    /// Copy the selected GRID beat block into the GRID clipboard; `cut` also
    /// clears the source steps (one undo step). Selection is page-local and is
    /// created with Shift+drag or Shift+arrows.
    pub fn grid_copy_selection(&mut self, cut: bool) {
        let Some(sel) = self.grid_sel else {
            self.set_status("Shift-drag to select GRID steps first");
            return;
        };
        let (c0, c1, r0, r1) = sel.bounds();
        let info = {
            let eng = self.lock();
            if let Some(grid_idx) = Self::active_grid_index(&eng.module, self.grid_index) {
                let grid = &eng.module.grids[grid_idx];
                let (pat_idx, rows) =
                    Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
                let pages = crate::grid::page_count(rows);
                let page = self.grid_page.min(pages.saturating_sub(1));
                Some((pat_idx, rows, page, grid_idx, grid.columns.len()))
            } else {
                None
            }
        };
        let Some((pat_idx, rows, page, grid_idx, total_cols)) = info else {
            self.set_status("Create a GRID instrument first");
            return;
        };
        if total_cols == 0 {
            self.set_status("GRID has no columns");
            return;
        }
        let c1 = c1.min(total_cols - 1);
        let page_start = page * crate::grid::GRID_STEPS;
        if page_start >= rows {
            self.set_status("That GRID page is past the end of the pattern");
            return;
        }
        let valid_steps = (rows - page_start).min(crate::grid::GRID_STEPS);
        let r1 = r1.min(valid_steps - 1);
        if c0 > c1 || r0 > r1 {
            self.set_status("Selection is outside the GRID");
            return;
        }
        let mut cells = Vec::with_capacity(r1 - r0 + 1);
        let mut on_count = 0usize;
        {
            let eng = self.lock();
            for r in r0..=r1 {
                let mut row = Vec::with_capacity(c1 - c0 + 1);
                for c in c0..=c1 {
                    let data =
                        crate::grid::read_step_data(&eng.module, grid_idx, pat_idx, c, page, r);
                    if data.on {
                        on_count += 1;
                    }
                    row.push(data);
                }
                cells.push(row);
            }
        }
        let clip_rows = cells.len();
        let clip_cols = cells.first().map(|r| r.len()).unwrap_or(0);
        self.grid_clip = Some(GridClip {
            rows: clip_rows,
            cols: clip_cols,
            cells,
        });
        if cut && on_count > 0 {
            let (before, cleared) = {
                let mut eng = self.lock();
                let before = eng.module.patterns.get(pat_idx).cloned();
                let mut cleared = 0usize;
                for r in r0..=r1 {
                    for c in c0..=c1 {
                        let data =
                            crate::grid::read_step_data(&eng.module, grid_idx, pat_idx, c, page, r);
                        if data.on
                            && crate::grid::write_step_data(
                                &mut eng.module,
                                grid_idx,
                                pat_idx,
                                c,
                                page,
                                r,
                                crate::grid::GridStepData::default(),
                            )
                        {
                            cleared += 1;
                        }
                    }
                }
                (before, cleared)
            };
            if cleared > 0 {
                if let Some(before) = before {
                    self.push_undo_labeled(pat_idx, &before, "GRID cut");
                }
            }
        }
        self.grid_sel = Some(GridSelection {
            anchor_col: c0,
            anchor_row: r0,
            col: c1,
            row: r1,
        });
        let action = if cut { "Cut" } else { "Copied" };
        self.set_status(format!(
            "{action} {clip_cols} cols x {clip_rows} steps GRID block ({on_count} on steps; click a cell to paste)"
        ));
    }

    /// Paste the GRID clipboard anchored at `(anchor_col, anchor_step)` (a
    /// clicked cell or the current GRID cursor). On steps write ordinary C-4
    /// hits with the destination column's instrument; off steps clear matching
    /// destination steps inside the pasted block. Clipped to the current page
    /// and visible/all columns, and one undo step when something changes.
    pub fn grid_paste_at(&mut self, anchor_col: usize, anchor_step: usize) {
        let Some(clip) = self.grid_clip.clone() else {
            self.set_status("GRID clipboard is empty - select steps and press Ctrl+C");
            return;
        };
        let info = {
            let eng = self.lock();
            if let Some(grid_idx) = Self::active_grid_index(&eng.module, self.grid_index) {
                let grid = &eng.module.grids[grid_idx];
                let (pat_idx, rows) =
                    Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
                let pages = crate::grid::page_count(rows);
                let page = self.grid_page.min(pages.saturating_sub(1));
                Some((pat_idx, rows, page, grid_idx, grid.columns.len()))
            } else {
                None
            }
        };
        let Some((pat_idx, rows, page, grid_idx, total_cols)) = info else {
            self.set_status("Create a GRID instrument first");
            return;
        };
        if total_cols == 0 || anchor_col >= total_cols {
            self.set_status("That GRID column is outside the grid");
            return;
        }
        let page_start = page * crate::grid::GRID_STEPS;
        let valid_steps = rows.saturating_sub(page_start).min(crate::grid::GRID_STEPS);
        if anchor_step >= valid_steps {
            self.set_status("That step is past the end of the pattern");
            return;
        }
        let clip_on: usize = clip.cells.iter().flatten().filter(|c| c.on).count();
        let (before, changed, pasted, end_col, end_step) = {
            let mut eng = self.lock();
            let before = eng.module.patterns.get(pat_idx).cloned();
            let mut pasted = 0usize;
            let mut end_col = anchor_col;
            let mut end_step = anchor_step;
            for dr in 0..clip.rows {
                let dst_step = anchor_step + dr;
                if dst_step >= crate::grid::GRID_STEPS || dst_step >= valid_steps {
                    break;
                }
                for dc in 0..clip.cols {
                    let dst_col = anchor_col + dc;
                    if dst_col >= total_cols {
                        break;
                    }
                    let data = clip
                        .cells
                        .get(dr)
                        .and_then(|row| row.get(dc))
                        .copied()
                        .unwrap_or_default();
                    crate::grid::write_step_data(
                        &mut eng.module,
                        grid_idx,
                        pat_idx,
                        dst_col,
                        page,
                        dst_step,
                        data,
                    );
                    end_col = end_col.max(dst_col);
                    end_step = end_step.max(dst_step);
                    pasted += 1;
                }
            }
            let changed = before
                .as_ref()
                .and_then(|b| eng.module.patterns.get(pat_idx).map(|a| b.cells != a.cells))
                .unwrap_or(false);
            (before, changed, pasted, end_col, end_step)
        };
        if pasted == 0 {
            self.set_status("Nothing pasted - target is outside the pattern");
            return;
        }
        if changed {
            if let Some(before) = before {
                self.push_undo_labeled(pat_idx, &before, "GRID paste");
            }
        }
        self.grid_sel = Some(GridSelection {
            anchor_col,
            anchor_row: anchor_step,
            col: end_col,
            row: end_step,
        });
        self.grid_col = anchor_col;
        self.grid_row = anchor_step;
        self.grid_ensure_col_scroll(anchor_col, total_cols);
        self.set_status(format!(
            "Pasted {} cols x {} steps GRID block at col {} row {:02X} ({} on steps; click another cell or Esc)",
            clip.cols,
            clip.rows,
            anchor_col + 1,
            crate::grid::step_row(page, anchor_step),
            clip_on
        ));
    }

    /// Paste the GRID clipboard at the current GRID cursor (Ctrl+V).
    pub fn grid_paste(&mut self) {
        let (col, row) = (self.grid_col, self.grid_row);
        self.grid_paste_at(col, row);
    }

    /// Select the whole current GRID page (all columns and valid steps).
    pub fn grid_select_all(&mut self) {
        let info = {
            let eng = self.lock();
            if let Some(grid_idx) = Self::active_grid_index(&eng.module, self.grid_index) {
                let grid = &eng.module.grids[grid_idx];
                let (_, rows) =
                    Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
                let pages = crate::grid::page_count(rows);
                let page = self.grid_page.min(pages.saturating_sub(1));
                let page_start = page * crate::grid::GRID_STEPS;
                let valid_steps = rows.saturating_sub(page_start).min(crate::grid::GRID_STEPS);
                Some((grid.columns.len(), valid_steps))
            } else {
                None
            }
        };
        let Some((cols, steps)) = info else {
            self.set_status("Create a GRID instrument first");
            return;
        };
        if cols == 0 || steps == 0 {
            self.set_status("That GRID page is past the end of the pattern");
            return;
        }
        self.grid_sel = Some(GridSelection {
            anchor_col: 0,
            anchor_row: 0,
            col: cols - 1,
            row: steps - 1,
        });
        self.set_status(format!(
            "Selected whole GRID page ({cols} cols x {steps} steps)"
        ));
    }

    pub fn grid_append_column(&mut self) {
        let (grid_idx, paint_instrument) = {
            let eng = self.lock();
            let grid_idx = Self::active_grid_index(&eng.module, self.grid_index);
            let paint_instrument = grid_idx.and_then(|gi| {
                let grid = &eng.module.grids[gi];
                let ins = self.grid_paint?;
                crate::grid::grid_palette_instruments(&eng.module, grid)
                    .contains(&ins)
                    .then_some(ins)
            });
            (grid_idx, paint_instrument)
        };
        // A palette paint color chosen for the grid defines appended columns;
        // otherwise fall back to the tracker's currently selected instrument.
        let instrument = paint_instrument.unwrap_or_else(|| self.current_instrument_number());
        let Some(grid_idx) = grid_idx else {
            self.set_status("Create a GRID instrument first");
            return;
        };
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::append_column(&mut eng.module, grid_idx, instrument);
            (before, res)
        };
        match res {
            Ok(new_col) => {
                self.record_module_undo_labeled(before, "GRID add column");
                // Structural changes invalidate page-local selection, clipboard
                // and drag state (otherwise clicks keep pasting/selecting stale
                // coordinates or highlight unrelated cells).
                self.grid_sel = None;
                self.grid_clip = None;
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
                self.grid_paint_drag = false;
                self.grid_paint_last = None;
                self.grid_paint_before = None;
                self.grid_last_click = None;
                self.grid_note_latch = false;
                self.grid_palette_popup = None;
                self.grid_note_picker = None;
                let (total, ch) = {
                    let eng = self.lock();
                    eng.module
                        .grids
                        .get(grid_idx)
                        .map(|g| (g.columns.len(), g.channel_for_column(new_col) + 1))
                        .unwrap_or((new_col + 1, 0))
                };
                self.grid_col = new_col.min(total.saturating_sub(1));
                self.grid_ensure_col_scroll(self.grid_col, total);
                self.set_status(format!(
                    "Extended GRID to column {} on CH{:02} using instrument {:02X} (existing notes kept)",
                    self.grid_col + 1,
                    ch,
                    instrument
                ));
            }
            Err(msg) => self.set_status(msg),
        }
    }

    /// Remove the currently selected GRID column (undoable) without touching
    /// underlying channel pattern data.
    pub fn grid_remove_selected_column(&mut self) {
        let (before, res, remaining) = {
            let mut eng = self.lock();
            let Some(gi) = Self::active_grid_index(&eng.module, self.grid_index) else {
                drop(eng);
                self.set_status("No GRID instrument");
                return;
            };
            let col = self.grid_col;
            let len = eng.module.grids[gi].columns.len();
            if len <= 1 {
                drop(eng);
                self.grid_remove_last_column();
                return;
            }
            if col >= len {
                return;
            }
            let before = eng.module.clone();
            let ins = eng.module.grids[gi].columns.remove(col);
            if col < eng.module.grids[gi].notes.len() {
                eng.module.grids[gi].notes.remove(col);
            }
            eng.module.modified = true;
            let rem = eng.module.grids[gi].columns.len();
            (before, (col, ins), rem)
        };
        self.record_module_undo_labeled(before, "GRID remove column");
        self.grid_palette_popup = None;
        self.grid_note_picker = None;
        self.grid_sel = None;
        self.grid_col = self.grid_col.min(remaining.saturating_sub(1));
        self.grid_ensure_col_scroll(self.grid_col, remaining);
        self.clamp_all();
        self.set_status(format!(
            "Removed GRID column {} (instrument {:02X}); channel data kept",
            res.0 + 1,
            res.1
        ));
    }

    /// Swap the currently selected GRID column left (`-1`) or right (`+1`),
    /// undoable.
    pub fn grid_move_selected_column(&mut self, delta: isize) {
        let (before, moved) = {
            let mut eng = self.lock();
            let Some(gi) = Self::active_grid_index(&eng.module, self.grid_index) else {
                return;
            };
            let len = eng.module.grids[gi].columns.len();
            if len < 2 {
                return;
            }
            let col = self.grid_col.min(len - 1);
            let dst = col as isize + delta;
            if dst < 0 || dst >= len as isize {
                return;
            }
            let dst = dst as usize;
            let before = eng.module.clone();
            eng.module.grids[gi].columns.swap(col, dst);
            let notes_len = eng.module.grids[gi].notes.len();
            if col < notes_len && dst < notes_len {
                eng.module.grids[gi].notes.swap(col, dst);
            }
            eng.module.modified = true;
            (before, Some((col, dst, len)))
        };
        if let Some((_src, dst, len)) = moved {
            self.record_module_undo_labeled(before, "GRID reorder column");
            self.grid_col = dst;
            self.grid_ensure_col_scroll(dst, len);
            self.set_status(format!("Moved GRID column to position {}/{}", dst + 1, len));
        }
    }

    pub fn grid_remove_last_column(&mut self) {
        let grid_idx = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
        };
        let Some(grid_idx) = grid_idx else {
            self.set_status("No GRID instrument to detach a column from");
            return;
        };
        let was_only_column = {
            let eng = self.lock();
            eng.module
                .grids
                .get(grid_idx)
                .map(|g| g.columns.len() == 1)
                .unwrap_or(true)
        };
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::remove_last_column(&mut eng.module, grid_idx);
            (before, res)
        };
        match res {
            Ok((_removed_col, ins)) => {
                self.record_module_undo_labeled(before, "GRID remove column");
                self.grid_palette_popup = None;
                self.grid_note_picker = None;
                self.grid_sel = None;
                self.grid_clip = None;
                self.grid_last_click = None;
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
                self.grid_paint_drag = false;
                self.grid_paint_last = None;
                self.grid_paint_before = None;
                self.clamp_all();
                if was_only_column {
                    self.grid_setup_mode = false;
                    self.set_status(format!(
                        "Removed GRID instrument (last column instrument {:02X}); channel data kept",
                        ins
                    ));
                } else {
                    let total = {
                        let eng = self.lock();
                        Self::active_grid_index(&eng.module, self.grid_index)
                            .map(|idx| eng.module.grids[idx].columns.len())
                            .unwrap_or(1)
                    };
                    self.grid_col = self.grid_col.min(total.saturating_sub(1));
                    self.grid_ensure_col_scroll(self.grid_col, total);
                    self.set_status(format!(
                        "Detached last GRID column (instrument {:02X}); channel data kept",
                        ins
                    ));
                }
            }
            Err(msg) => self.set_status(msg),
        }
    }

    pub fn grid_open_picker(&mut self, column: usize) {
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).and_then(|grid_idx| {
                eng.module.grids[grid_idx]
                    .columns
                    .get(column)
                    .copied()
                    .map(|ins| {
                        (
                            grid_idx,
                            column,
                            (ins.saturating_sub(1) as usize).min(MAX_INSTRUMENTS - 1),
                        )
                    })
            })
        };
        let Some((grid_idx, column, selected)) = info else {
            return;
        };
        let total = {
            let eng = self.lock();
            eng.module.grids[grid_idx].columns.len()
        };
        self.grid_col = column;
        self.grid_ensure_col_scroll(column, total);
        self.grid_note_latch = false;
        self.grid_palette_popup = None;
        self.grid_note_picker = None;
        self.dialog = Some(Dialog::GridInstrument(GridPickerState {
            grid: grid_idx,
            column,
            selected,
            scroll: selected.saturating_sub(crate::grid::GRID_PICKER_VISIBLE - 1),
        }));
    }

    pub fn grid_apply_picker(&mut self, idx: usize) {
        let state = match self.dialog.take() {
            Some(Dialog::GridInstrument(state)) => state,
            other => {
                self.dialog = other;
                return;
            }
        };
        let idx = idx.min(MAX_INSTRUMENTS - 1);
        let instrument = (idx + 1) as u8;
        let current = {
            let eng = self.lock();
            eng.module
                .grids
                .get(state.grid)
                .and_then(|g| g.columns.get(state.column).copied())
        };
        if current == Some(instrument) {
            self.dialog = None;
            self.set_status("GRID column instrument unchanged");
            return;
        }
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::set_column_instrument(
                &mut eng.module,
                state.grid,
                state.column,
                instrument,
            );
            (before, res)
        };
        match res {
            Ok(()) => {
                self.record_module_undo_labeled(before, "GRID instrument");
                self.grid_paint = None;
                self.grid_palette_popup = None;
                self.grid_note_picker = None;
                let (total, grids_len) = {
                    let eng = self.lock();
                    (
                        eng.module
                            .grids
                            .get(state.grid)
                            .map(|g| g.columns.len())
                            .unwrap_or(0),
                        eng.module.grids.len(),
                    )
                };
                self.grid_index = state.grid.min(grids_len.saturating_sub(1));
                self.grid_col = state.column;
                self.grid_ensure_col_scroll(self.grid_col, total);
                let name = {
                    let eng = self.lock();
                    eng.module
                        .instruments
                        .get(idx)
                        .map(|i| {
                            if !i.name.is_empty() {
                                i.name.clone()
                            } else if let Some(s) = i.samples.iter().find(|s| !s.name.is_empty()) {
                                s.name.clone()
                            } else {
                                "(unnamed)".to_string()
                            }
                        })
                        .unwrap_or_else(|| "(unnamed)".to_string())
                };
                self.set_status(format!(
                    "GRID column {} -> instrument {:02X} {}",
                    state.column + 1,
                    instrument,
                    name
                ));
            }
            Err(msg) => self.set_status(msg),
        }
    }

    pub fn grid_picker_move(&mut self, delta: isize) {
        let Some(Dialog::GridInstrument(state)) = self.dialog.as_mut() else {
            return;
        };
        let total = MAX_INSTRUMENTS;
        let next = (state.selected as isize + delta).clamp(0, total as isize - 1) as usize;
        state.selected = next;
        let visible = crate::grid::GRID_PICKER_VISIBLE;
        if next < state.scroll {
            state.scroll = next;
        } else if next >= state.scroll + visible {
            state.scroll = next + 1 - visible;
        }
        let max_scroll = total.saturating_sub(visible);
        state.scroll = state.scroll.min(max_scroll);
    }

    pub fn grid_page_step(&mut self, delta: isize) {
        let pages = {
            let eng = self.lock();
            let (_, rows) =
                Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
            crate::grid::page_count(rows)
        };
        let next = (self.grid_page as isize + delta).clamp(0, pages as isize - 1) as usize;
        self.grid_page_select(next);
    }

    /// Make GRID page `page` active (used by page buttons, page headers and
    /// the multi-page STEP overview).
    pub fn grid_page_select(&mut self, page: usize) {
        let pages = {
            let eng = self.lock();
            let (_, rows) =
                Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
            crate::grid::page_count(rows)
        };
        let next = page.min(pages.saturating_sub(1));
        let changed = next != self.grid_page;
        if !changed {
            let preview_active = {
                let eng = self.lock();
                eng.playing && eng.preview_grid_only
            };
            if preview_active {
                self.play_grid_preview_page(next);
            }
            return;
        }
        self.grid_page = next;
        self.grid_sel = None;
        self.grid_drag_active = false;
        self.grid_drag_moved = false;
        self.grid_note_latch = false;
        self.grid_paint_drag = false;
        self.grid_paint_last = None;
        self.grid_paint_before = None;
        // Selecting a page while a GRID preview is active focuses preview on
        // that page alone (page headers start this even while stopped).
        let preview_active = {
            let eng = self.lock();
            eng.playing && eng.preview_grid_only
        };
        if preview_active {
            self.play_grid_preview_page(next);
        } else {
            self.set_status(format!("GRID page {}/{}", next + 1, pages));
        }
    }

    /// Clicking a page header in the multi-page STEP overview selects that
    /// page and previews only it (single-page loop), retargeting any active
    /// all-pages preview.
    pub fn grid_page_header_click(&mut self, page: usize) {
        let pages = {
            let eng = self.lock();
            let (_, rows) =
                Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
            crate::grid::page_count(rows)
        };
        let next = page.min(pages.saturating_sub(1));
        if next != self.grid_page {
            self.grid_page = next;
            self.grid_sel = None;
            self.grid_drag_active = false;
            self.grid_drag_moved = false;
            self.grid_note_latch = false;
            self.grid_paint_drag = false;
            self.grid_paint_last = None;
            self.grid_paint_before = None;
        }
        self.play_grid_preview_page(next);
    }
}
