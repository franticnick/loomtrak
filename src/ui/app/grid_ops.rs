//! App-level GRID device operations (creation, step edits, column management).

use super::*;

impl App {
    fn grid_pattern_info(module: &Module, selected_order: usize) -> (usize, usize) {
        let pat_idx =
            module.pattern_for_order(selected_order.min(module.orders.len().saturating_sub(1)));
        let rows = module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64);
        (pat_idx, rows)
    }

    pub(crate) fn grid_ensure_col_scroll(&mut self, col: usize, total_cols: usize) {
        if col < self.grid_col_scroll {
            self.grid_col_scroll = col;
        } else if col >= self.grid_col_scroll + crate::grid::GRID_VISIBLE_COLS {
            self.grid_col_scroll = col + 1 - crate::grid::GRID_VISIBLE_COLS;
        }
        let max_scroll = total_cols.saturating_sub(crate::grid::GRID_VISIBLE_COLS);
        self.grid_col_scroll = self.grid_col_scroll.min(max_scroll);
    }

    pub fn grid_select_column(&mut self, col: usize) {
        let total = self
            .lock()
            .module
            .grid
            .as_ref()
            .map(|g| g.columns.len())
            .unwrap_or(0);
        if total == 0 {
            return;
        }
        self.grid_col = col.min(total - 1);
        self.grid_ensure_col_scroll(self.grid_col, total);
    }

    pub fn grid_move_selection(&mut self, row_delta: isize, col_delta: isize) {
        let total_cols = self
            .lock()
            .module
            .grid
            .as_ref()
            .map(|g| g.columns.len())
            .unwrap_or(0);
        if total_cols > 0 {
            let next =
                (self.grid_col as isize + col_delta).clamp(0, total_cols as isize - 1) as usize;
            self.grid_col = next;
            self.grid_ensure_col_scroll(next, total_cols);
        }
        self.grid_row = (self.grid_row as isize + row_delta)
            .rem_euclid(crate::grid::GRID_STEPS as isize) as usize;
    }

    pub fn grid_scroll_columns(&mut self, delta: isize) {
        let total = self
            .lock()
            .module
            .grid
            .as_ref()
            .map(|g| g.columns.len())
            .unwrap_or(0);
        if total <= crate::grid::GRID_VISIBLE_COLS {
            return;
        }
        let max = total - crate::grid::GRID_VISIBLE_COLS;
        let next = (self.grid_col_scroll as isize + delta).clamp(0, max as isize) as usize;
        if next == self.grid_col_scroll {
            return;
        }
        self.grid_col_scroll = next;
        if self.grid_col < next {
            self.grid_col = next;
        } else if self.grid_col >= next + crate::grid::GRID_VISIBLE_COLS {
            self.grid_col = next + crate::grid::GRID_VISIBLE_COLS - 1;
        }
    }

    pub fn grid_target_start(&self) -> usize {
        let eng = self.lock();
        self.grid_target_channel.unwrap_or(eng.module.channels)
    }

    pub fn grid_target_step(&mut self, delta: isize) {
        let (current, channels) = {
            let eng = self.lock();
            (
                self.grid_target_channel.unwrap_or(eng.module.channels),
                eng.module.channels,
            )
        };
        let next = (current as isize + delta).clamp(0, MAX_CHANNELS as isize - 1) as usize;
        self.grid_target_channel = Some(next);
        let mode = if next < channels {
            "overwrites existing channels"
        } else if next == channels {
            "appends at the end"
        } else {
            "adds empty channels before the GRID"
        };
        self.set_status(format!(
            "GRID target starts at CH{:02} ({})",
            next + 1,
            mode
        ));
    }

    pub fn grid_target_auto(&mut self) {
        self.grid_target_channel = None;
        let next = self.lock().module.channels;
        if next < MAX_CHANNELS {
            self.set_status(format!(
                "GRID target: append at CH{:02} (end of module)",
                next + 1
            ));
        } else {
            self.set_status("GRID target: append (module already has 32 channels - choose a start to overwrite)");
        }
    }

    fn grid_create_status(
        before_channels: usize,
        name: &str,
        base: usize,
        n: usize,
        kit: bool,
    ) -> String {
        let end_ch = base.min(before_channels);
        let overwritten = if base < before_channels {
            before_channels.min(base + n).saturating_sub(end_ch)
        } else {
            0
        };
        let kind = if kit { "kit " } else { "" };
        if overwritten > 0 {
            format!(
                "GRID {}'{}' created on CH{:02}-CH{:02} ({} columns; overwrote {} existing channels)",
                kind,
                name,
                base + 1,
                base + n,
                n,
                overwritten
            )
        } else {
            format!(
                "GRID {}'{}' created on CH{:02}-CH{:02} ({} columns)",
                kind,
                name,
                base + 1,
                base + n,
                n
            )
        }
    }

    pub fn create_grid_from_group(&mut self, group_idx: usize) {
        let target = self.grid_target_channel;
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::create_from_instrument_group(&mut eng.module, group_idx, target);
            (before, res)
        };
        match res {
            Ok(()) => {
                let before_channels = before.channels;
                self.record_module_undo_labeled(before, "create GRID");
                self.grid_row = 0;
                self.grid_col = 0;
                self.grid_page = 0;
                self.grid_col_scroll = 0;
                self.grid_target_channel = None;
                self.grid_sel = None;
                self.grid_clip = None;
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
                self.selected_group = None;
                let info = {
                    let eng = self.lock();
                    eng.module
                        .grid
                        .as_ref()
                        .map(|g| (g.name.clone(), g.base_channel, g.columns.len()))
                };
                if let Some((name, base, n)) = info {
                    let msg = Self::grid_create_status(before_channels, &name, base, n, false);
                    self.set_status(msg);
                }
            }
            Err(msg) => self.set_status(msg),
        }
    }

    pub fn create_grid_from_kit(&mut self, kit_idx: usize) {
        let target = self.grid_target_channel;
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::create_from_kit(&mut eng.module, kit_idx, target);
            (before, res)
        };
        match res {
            Ok(()) => {
                let before_channels = before.channels;
                self.record_module_undo_labeled(before, "create GRID kit");
                self.grid_row = 0;
                self.grid_col = 0;
                self.grid_page = 0;
                self.grid_col_scroll = 0;
                self.grid_target_channel = None;
                self.grid_sel = None;
                self.grid_clip = None;
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
                self.selected_group = None;
                self.selected_instrument_group = None;
                self.instrument_sel = None;
                let info = {
                    let eng = self.lock();
                    eng.module
                        .grid
                        .as_ref()
                        .map(|g| (g.name.clone(), g.base_channel, g.columns.len()))
                };
                if let Some((name, base, n)) = info {
                    let msg = Self::grid_create_status(before_channels, &name, base, n, true);
                    self.set_status(msg);
                }
            }
            Err(msg) => self.set_status(msg),
        }
    }

    /// Add only the ten instruments of a built-in drum kit into free slots and
    /// group them in the sidebar (no GRID device/channels are created).
    pub fn add_drum_kit_instruments(&mut self, kit_idx: usize) {
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::create_instruments_from_kit(&mut eng.module, kit_idx);
            (before, res)
        };
        match res {
            Ok((name, start, count)) => {
                self.record_module_undo_labeled(before, "add drum kit");
                self.selected_instrument_group = None;
                self.instrument_sel = None;
                self.selected_group = None;
                self.apply_instrument_selection((start + 1) as u8);
                self.selected_sample = 0;
                self.wave_sel = None;
                self.env_point_sel = None;
                self.selected_field = None;
                self.num_edit = None;
                self.ensure_instrument_scroll();
                self.set_status(format!(
                    "Added {} kit instruments in I{:02X}-I{:02X} (grouped in sidebar)",
                    name,
                    start + 1,
                    start + count
                ));
            }
            Err(msg) => self.set_status(msg),
        }
    }

    /// Toggle one cell: `col` selects the instrument column, `row` is the
    /// top-to-bottom step row within the current page.
    pub fn grid_toggle_step(&mut self, col: usize, row: usize) {
        let row = row.min(crate::grid::GRID_STEPS - 1);
        let (pat_idx, rows, page, total_cols) = {
            let eng = self.lock();
            let Some(grid) = eng.module.grid.as_ref() else {
                return;
            };
            let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
            let pages = crate::grid::page_count(rows);
            let page = self.grid_page.min(pages - 1);
            (pat_idx, rows, page, grid.columns.len())
        };
        if total_cols == 0 {
            return;
        }
        let col = col.min(total_cols - 1);
        let pattern_row = crate::grid::step_row(page, row);
        if pattern_row >= rows {
            self.set_status("That step is past the end of the pattern");
            return;
        }
        self.grid_col = col;
        self.grid_row = row;
        self.grid_page = page;
        self.grid_ensure_col_scroll(col, total_cols);
        let (before, on, ok) = {
            let mut eng = self.lock();
            let before = eng.module.patterns.get(pat_idx).cloned();
            let on = crate::grid::read_step(&eng.module, pat_idx, col, page, row);
            let ok = crate::grid::write_step(&mut eng.module, pat_idx, col, page, row, !on);
            (before, on, ok)
        };
        if ok {
            if let Some(before) = before {
                self.push_undo_labeled(pat_idx, &before, "GRID step");
            }
            self.set_status(format!(
                "GRID column {} row {:02X} {}",
                col + 1,
                pattern_row,
                if on { "off" } else { "on" }
            ));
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
            if let Some(grid) = eng.module.grid.as_ref() {
                let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
                let pages = crate::grid::page_count(rows);
                let page = self.grid_page.min(pages.saturating_sub(1));
                Some((pat_idx, rows, page, grid.columns.len()))
            } else {
                None
            }
        };
        let Some((pat_idx, rows, page, total_cols)) = info else {
            self.set_status("Create a GRID device first");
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
                    let on = crate::grid::read_step(&eng.module, pat_idx, c, page, r);
                    if on {
                        on_count += 1;
                    }
                    row.push(on);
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
                        let on = crate::grid::read_step(&eng.module, pat_idx, c, page, r);
                        if on
                            && crate::grid::write_step(&mut eng.module, pat_idx, c, page, r, false)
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
            if let Some(grid) = eng.module.grid.as_ref() {
                let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
                let pages = crate::grid::page_count(rows);
                let page = self.grid_page.min(pages.saturating_sub(1));
                Some((pat_idx, rows, page, grid.columns.len()))
            } else {
                None
            }
        };
        let Some((pat_idx, rows, page, total_cols)) = info else {
            self.set_status("Create a GRID device first");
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
        let clip_on: usize = clip.cells.iter().flatten().filter(|&&on| on).count();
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
                    let on = clip
                        .cells
                        .get(dr)
                        .and_then(|row| row.get(dc))
                        .copied()
                        .unwrap_or(false);
                    crate::grid::write_step(&mut eng.module, pat_idx, dst_col, page, dst_step, on);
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
            if let Some(grid) = eng.module.grid.as_ref() {
                let (_, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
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
            self.set_status("Create a GRID device first");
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
        let instrument = self.current_instrument_number();
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::append_column(&mut eng.module, instrument);
            (before, res)
        };
        match res {
            Ok(new_col) => {
                self.record_module_undo_labeled(before, "GRID add column");
                let total = self
                    .lock()
                    .module
                    .grid
                    .as_ref()
                    .map(|g| g.columns.len())
                    .unwrap_or(new_col + 1);
                self.grid_col = new_col.min(total.saturating_sub(1));
                self.grid_ensure_col_scroll(self.grid_col, total);
                let ch = self
                    .lock()
                    .module
                    .grid
                    .as_ref()
                    .map(|g| g.channel_for_column(self.grid_col) + 1)
                    .unwrap_or(0);
                self.set_status(format!(
                    "Added GRID column {} on CH{:02} using instrument {:02X} - click the header to change it",
                    self.grid_col + 1,
                    ch,
                    instrument
                ));
            }
            Err(msg) => self.set_status(msg),
        }
    }

    pub fn grid_remove_last_column(&mut self) {
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::remove_last_column(&mut eng.module);
            (before, res)
        };
        match res {
            Ok((_removed_col, ins)) => {
                self.record_module_undo_labeled(before, "GRID remove column");
                self.grid_sel = None;
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
                self.clamp_all();
                let total = self
                    .lock()
                    .module
                    .grid
                    .as_ref()
                    .map(|g| g.columns.len())
                    .unwrap_or(1);
                self.grid_col = self.grid_col.min(total.saturating_sub(1));
                self.grid_ensure_col_scroll(self.grid_col, total);
                self.set_status(format!("Removed last GRID column (instrument {:02X})", ins));
            }
            Err(msg) => self.set_status(msg),
        }
    }

    pub fn grid_open_picker(&mut self, column: usize) {
        let info = {
            let eng = self.lock();
            eng.module
                .grid
                .as_ref()
                .and_then(|g| g.columns.get(column).copied())
                .map(|ins| {
                    (
                        column,
                        (ins.saturating_sub(1) as usize).min(MAX_INSTRUMENTS - 1),
                    )
                })
        };
        let Some((column, selected)) = info else {
            return;
        };
        let total = self
            .lock()
            .module
            .grid
            .as_ref()
            .map(|g| g.columns.len())
            .unwrap_or(0);
        self.grid_col = column;
        self.grid_ensure_col_scroll(column, total);
        self.dialog = Some(Dialog::GridInstrument(GridPickerState {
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
                .grid
                .as_ref()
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
            let res = crate::grid::set_column_instrument(&mut eng.module, state.column, instrument);
            (before, res)
        };
        match res {
            Ok(()) => {
                self.record_module_undo_labeled(before, "GRID instrument");
                let total = self
                    .lock()
                    .module
                    .grid
                    .as_ref()
                    .map(|g| g.columns.len())
                    .unwrap_or(0);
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
            let (_, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
            crate::grid::page_count(rows)
        };
        let next = (self.grid_page as isize + delta).clamp(0, pages as isize - 1) as usize;
        if next != self.grid_page {
            self.grid_page = next;
            self.grid_sel = None;
            self.grid_drag_active = false;
            self.grid_drag_moved = false;
            self.set_status(format!("GRID page {}/{}", next + 1, pages));
        }
    }

    /// Preview the current GRID page alone: loop its 16 rows with only the
    /// GRID device channels audible (song/pattern order and other channels do
    /// not play).
    pub fn play_grid_preview(&mut self) {
        self.stop_preview_if_active();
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
                    grid.columns.len(),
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
            "GRID preview: page {}/{} rows {:02X}-{:02X}, CH{:02}-CH{:02} only",
            page + 1,
            pages,
            start,
            end - 1,
            base + 1,
            base + count
        ));
    }
}
