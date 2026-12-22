//! App-level GRID device operations (creation, step edits, row management).

use super::*;

impl App {
    fn grid_pattern_info(module: &Module, selected_order: usize) -> (usize, usize) {
        let pat_idx =
            module.pattern_for_order(selected_order.min(module.orders.len().saturating_sub(1)));
        let rows = module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64);
        (pat_idx, rows)
    }

    pub(super) fn grid_ensure_row_scroll(&mut self, row: usize, total_rows: usize) {
        if row < self.grid_row_scroll {
            self.grid_row_scroll = row;
        } else if row >= self.grid_row_scroll + crate::grid::GRID_ROWS_VISIBLE {
            self.grid_row_scroll = row + 1 - crate::grid::GRID_ROWS_VISIBLE;
        }
        let max_scroll = total_rows.saturating_sub(crate::grid::GRID_ROWS_VISIBLE);
        self.grid_row_scroll = self.grid_row_scroll.min(max_scroll);
    }

    pub fn grid_select_row(&mut self, row: usize) {
        let total = self
            .lock()
            .module
            .grid
            .as_ref()
            .map(|g| g.rows.len())
            .unwrap_or(0);
        if total == 0 {
            return;
        }
        self.grid_row = row.min(total - 1);
        self.grid_ensure_row_scroll(self.grid_row, total);
    }

    pub fn grid_move_selection(&mut self, row_delta: isize, step_delta: isize) {
        let total_rows = self
            .lock()
            .module
            .grid
            .as_ref()
            .map(|g| g.rows.len())
            .unwrap_or(0);
        if total_rows > 0 {
            let next =
                (self.grid_row as isize + row_delta).clamp(0, total_rows as isize - 1) as usize;
            self.grid_row = next;
            self.grid_ensure_row_scroll(next, total_rows);
        }
        self.grid_step = (self.grid_step as isize + step_delta)
            .rem_euclid(crate::grid::GRID_STEPS as isize) as usize;
    }

    pub fn create_grid_from_group(&mut self, group_idx: usize) {
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::create_from_instrument_group(&mut eng.module, group_idx);
            (before, res)
        };
        match res {
            Ok(()) => {
                self.record_module_undo_labeled(before, "create GRID");
                self.grid_row = 0;
                self.grid_step = 0;
                self.grid_page = 0;
                self.grid_row_scroll = 0;
                let info = {
                    let eng = self.lock();
                    eng.module
                        .grid
                        .as_ref()
                        .map(|g| (g.name.clone(), g.base_channel, g.rows.len()))
                };
                if let Some((name, base, n)) = info {
                    self.set_status(format!(
                        "GRID '{}' created on CH{:02}-CH{:02} ({} rows)",
                        name,
                        base + 1,
                        base + n,
                        n
                    ));
                }
            }
            Err(msg) => self.set_status(msg),
        }
    }

    pub fn create_grid_from_kit(&mut self, kit_idx: usize) {
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::create_from_kit(&mut eng.module, kit_idx);
            (before, res)
        };
        match res {
            Ok(()) => {
                self.record_module_undo_labeled(before, "create GRID kit");
                self.grid_row = 0;
                self.grid_step = 0;
                self.grid_page = 0;
                self.grid_row_scroll = 0;
                let info = {
                    let eng = self.lock();
                    eng.module
                        .grid
                        .as_ref()
                        .map(|g| (g.name.clone(), g.base_channel, g.rows.len()))
                };
                if let Some((name, base, n)) = info {
                    self.set_status(format!(
                        "GRID kit '{}' created on CH{:02}-CH{:02} ({} rows)",
                        name,
                        base + 1,
                        base + n,
                        n
                    ));
                }
            }
            Err(msg) => self.set_status(msg),
        }
    }

    pub fn grid_toggle_step(&mut self, row: usize, step: usize) {
        let step = step.min(crate::grid::GRID_STEPS - 1);
        let (pat_idx, rows, page, total_rows) = {
            let eng = self.lock();
            let Some(grid) = eng.module.grid.as_ref() else {
                return;
            };
            let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
            let pages = crate::grid::page_count(rows);
            let page = self.grid_page.min(pages - 1);
            (pat_idx, rows, page, grid.rows.len())
        };
        if total_rows == 0 {
            return;
        }
        let row = row.min(total_rows - 1);
        let pattern_row = crate::grid::step_row(page, step);
        if pattern_row >= rows {
            self.set_status("That step is past the end of the pattern");
            return;
        }
        self.grid_row = row;
        self.grid_step = step;
        self.grid_page = page;
        self.grid_ensure_row_scroll(row, total_rows);
        let (before, on, ok) = {
            let mut eng = self.lock();
            let before = eng.module.patterns.get(pat_idx).cloned();
            let on = crate::grid::read_step(&eng.module, pat_idx, row, page, step);
            let ok = crate::grid::write_step(&mut eng.module, pat_idx, row, page, step, !on);
            (before, on, ok)
        };
        if ok {
            if let Some(before) = before {
                self.push_undo_labeled(pat_idx, &before, "GRID step");
            }
            self.set_status(format!(
                "GRID row {} step {} {}",
                row + 1,
                step + 1,
                if on { "off" } else { "on" }
            ));
        }
    }

    pub fn grid_append_row(&mut self) {
        let instrument = self.current_instrument_number();
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::append_row(&mut eng.module, instrument);
            (before, res)
        };
        match res {
            Ok(new_row) => {
                self.record_module_undo_labeled(before, "GRID add row");
                let total = self
                    .lock()
                    .module
                    .grid
                    .as_ref()
                    .map(|g| g.rows.len())
                    .unwrap_or(new_row + 1);
                self.grid_row = new_row.min(total.saturating_sub(1));
                self.grid_ensure_row_scroll(self.grid_row, total);
                let ch = self
                    .lock()
                    .module
                    .grid
                    .as_ref()
                    .map(|g| g.channel_for_row(self.grid_row) + 1)
                    .unwrap_or(0);
                self.set_status(format!(
                    "Added GRID row {} on CH{:02} using instrument {:02X} - click the row to change it",
                    self.grid_row + 1,
                    ch,
                    instrument
                ));
            }
            Err(msg) => self.set_status(msg),
        }
    }

    pub fn grid_remove_last_row(&mut self) {
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::remove_last_row(&mut eng.module);
            (before, res)
        };
        match res {
            Ok((_removed_row, ins)) => {
                self.record_module_undo_labeled(before, "GRID remove row");
                self.clamp_all();
                let total = self
                    .lock()
                    .module
                    .grid
                    .as_ref()
                    .map(|g| g.rows.len())
                    .unwrap_or(1);
                self.grid_row = self.grid_row.min(total.saturating_sub(1));
                self.grid_ensure_row_scroll(self.grid_row, total);
                self.set_status(format!("Removed last GRID row (instrument {:02X})", ins));
            }
            Err(msg) => self.set_status(msg),
        }
    }

    pub fn grid_open_picker(&mut self, row: usize) {
        let info = {
            let eng = self.lock();
            eng.module
                .grid
                .as_ref()
                .and_then(|g| g.rows.get(row).copied())
                .map(|ins| {
                    (
                        row,
                        (ins.saturating_sub(1) as usize).min(MAX_INSTRUMENTS - 1),
                    )
                })
        };
        let Some((row, selected)) = info else {
            return;
        };
        self.grid_row = row;
        self.dialog = Some(Dialog::GridInstrument(GridPickerState {
            row,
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
                .grid
                .as_ref()
                .and_then(|g| g.rows.get(state.row).copied())
        };
        if current == Some(instrument) {
            self.dialog = None;
            self.set_status("GRID row instrument unchanged");
            return;
        }
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::set_row_instrument(&mut eng.module, state.row, instrument);
            (before, res)
        };
        match res {
            Ok(()) => {
                self.record_module_undo_labeled(before, "GRID instrument");
                self.grid_row = state.row;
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
                    "GRID row {} -> instrument {:02X} {}",
                    state.row + 1,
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
            let (_, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
            crate::grid::page_count(rows)
        };
        let next = (self.grid_page as isize + delta).clamp(0, pages as isize - 1) as usize;
        if next != self.grid_page {
            self.grid_page = next;
            self.set_status(format!("GRID page {}/{}", next + 1, pages));
        }
    }

    /// Preview the current GRID page alone: loop its 16 rows with only the
    /// GRID device channels audible (song/pattern order and other channels do
    /// not play).
    pub fn play_grid_preview(&mut self) {
        self.clear_live_record_state();
        let info = {
            let eng = self.lock();
            eng.module.grid.as_ref().map(|grid| {
                let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
                let pages = crate::grid::page_count(rows);
                let page = self.grid_page.min(pages.saturating_sub(1));
                let start = page * crate::grid::GRID_STEPS;
                let end = (start + crate::grid::GRID_STEPS).min(rows);
                (
                    pat_idx,
                    pages,
                    page,
                    start,
                    end,
                    grid.base_channel,
                    grid.rows.len(),
                )
            })
        };
        let Some((pat_idx, pages, page, start, end, base, count)) = info else {
            self.set_status("Create a GRID device first");
            return;
        };
        if start >= end {
            self.set_status("That GRID page is past the end of the pattern");
            return;
        }
        let mut eng = self.lock();
        eng.stop();
        eng.play_grid_preview(pat_idx, start, end);
        drop(eng);
        self.grid_page = page;
        self.set_status(format!(
            "GRID preview: page {}/{} rows {:02X}-{:02X}, CH{:02X}-CH{:02X} only",
            page + 1,
            pages,
            start,
            end - 1,
            base + 1,
            base + count
        ));
    }
}
