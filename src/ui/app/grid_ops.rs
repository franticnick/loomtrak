//! App-level GRID device operations (creation, step edits, column management).

use super::*;

impl App {
    fn grid_instrument_name(module: &Module, instrument: u8) -> String {
        module
            .instruments
            .get((instrument.saturating_sub(1)) as usize)
            .map(|ins| {
                if !ins.name.is_empty() {
                    ins.name.clone()
                } else if let Some(s) = ins.samples.iter().find(|s| !s.name.is_empty()) {
                    s.name.clone()
                } else if ins.has_samples() {
                    "(unnamed)".to_string()
                } else {
                    "--".to_string()
                }
            })
            .unwrap_or_else(|| "--".to_string())
    }

    /// Active paint instrument for `grid_idx`: the selected palette color when
    /// it still belongs to the grid's palette, otherwise the selected column's
    /// default instrument (or the first palette entry).
    fn resolve_grid_paint(
        module: &Module,
        grid_idx: usize,
        selected: Option<u8>,
        col: usize,
    ) -> Option<u8> {
        let grid = module.grids.get(grid_idx)?;
        crate::grid::resolve_paint_instrument(module, grid, selected, col)
    }

    /// Resolve the explicit paint pitch for the selected GRID column: a valid
    /// selected pitch snapped to the grid's active scale, or `None` when paint
    /// should follow the column root note.
    fn resolve_grid_paint_note(
        module: &Module,
        grid_idx: usize,
        selected: Option<u8>,
        _col: usize,
    ) -> Option<u8> {
        let grid = module.grids.get(grid_idx)?;
        let note = selected?;
        if note == NOTE_OFF {
            return Some(NOTE_OFF);
        }
        if !(1..=96).contains(&note) {
            return None;
        }
        Some(grid.snap_note(note))
    }

    fn grid_sample_for_note(module: &Module, instrument: u8, note: u8) -> Option<usize> {
        module.instrument(instrument).and_then(|ins| {
            let nonempty = |s: usize| ins.samples.get(s).is_some_and(|smp| !smp.data.is_empty());
            ins.sample_for_note(note)
                .filter(|&s| nonempty(s))
                .or_else(|| ins.samples.iter().position(|smp| !smp.data.is_empty()))
        })
    }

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

    /// Clamped active GRID index helper shared by view operations.
    pub(crate) fn active_grid_index(module: &Module, index: usize) -> Option<usize> {
        if module.grids.is_empty() {
            None
        } else {
            Some(index.min(module.grids.len() - 1))
        }
    }

    /// True when the GRID screen should show the setup chooser instead of the
    /// editor: when no GRID instrument exists yet, or the user opened setup to
    /// add another one.
    pub fn grid_setup_visible(&self, module: &Module) -> bool {
        module.grids.is_empty() || self.grid_setup_mode
    }

    pub fn grid_select_column(&mut self, col: usize) {
        let total = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
                .map(|idx| eng.module.grids[idx].columns.len())
                .unwrap_or(0)
        };
        if total == 0 {
            return;
        }
        self.grid_col = col.min(total - 1);
        self.grid_ensure_col_scroll(self.grid_col, total);
    }

    /// Switch the active GRID instrument to `next_idx`, landing on `landing`
    /// (first column when None) and clearing page-local selection state.
    fn grid_switch_to(&mut self, next_idx: usize, landing: Option<usize>, row_delta: isize) {
        let info = {
            let eng = self.lock();
            let total_grids = eng.module.grids.len();
            eng.module.grids.get(next_idx).map(|g| {
                (
                    g.name.clone(),
                    g.base_channel,
                    g.end_channel(),
                    g.columns.len(),
                    total_grids,
                )
            })
        };
        let Some((name, base, end, total, total_grids)) = info else {
            return;
        };
        // A page preview belongs to the GRID it started on; switching to
        // another GRID must not leave Space pausing/resuming the old one.
        self.stop_grid_preview_if_active();
        self.grid_index = next_idx;
        self.grid_setup_mode = false;
        self.grid_sel = None;
        self.grid_drag_active = false;
        self.grid_drag_moved = false;
        self.grid_note_latch = false;
        self.grid_paint = None;
        self.grid_paint_note = None;
        self.grid_palette_popup = None;
        self.grid_note_picker = None;
        self.grid_last_click = None;
        self.grid_clip = None;
        self.grid_paint_drag = false;
        self.grid_paint_last = None;
        self.grid_paint_before = None;
        let col = landing.unwrap_or(0).min(total.saturating_sub(1));
        self.grid_col = col;
        self.grid_col_scroll = 0;
        self.grid_ensure_col_scroll(col, total);
        if row_delta != 0 {
            self.grid_row = (self.grid_row as isize + row_delta)
                .rem_euclid(crate::grid::GRID_STEPS as isize) as usize;
        }
        self.set_status(format!(
            "GRID '{}' CH{:02}-CH{:02} ({} columns, {}/{})",
            name,
            base + 1,
            end,
            total,
            next_idx + 1,
            total_grids
        ));
    }

    /// Select one GRID instrument by index (clicking a selector button).
    pub fn grid_select_grid(&mut self, idx: usize) {
        let exists = { self.lock().module.grids.get(idx).is_some() };
        if !exists {
            self.set_status("No such GRID instrument");
            return;
        }
        self.grid_switch_to(idx, Some(0), 0);
    }

    /// Move to the previous (`delta < 0`) or next (`delta > 0`) GRID
    /// instrument in channel order.
    pub fn grid_cycle_grid(&mut self, delta: isize) {
        let cur = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
        };
        let Some(cur) = cur else {
            self.set_status("Create a GRID instrument first");
            return;
        };
        let next = {
            let eng = self.lock();
            crate::grid::neighbor_grid(&eng.module, cur, delta.signum())
        };
        match next {
            Some(idx) => {
                let landing = if delta > 0 { Some(0) } else { None };
                self.grid_switch_to(idx, landing, 0);
            }
            None => self.set_status(if delta < 0 {
                "Already at the first GRID instrument"
            } else {
                "Already at the last GRID instrument"
            }),
        }
    }

    pub fn grid_move_selection(&mut self, row_delta: isize, col_delta: isize) {
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).map(|grid_idx| {
                let total_cols = eng.module.grids[grid_idx].columns.len();
                let neighbor = if col_delta != 0 && self.grid_sel.is_none() {
                    let target = self.grid_col as isize + col_delta;
                    if target < 0 || target >= total_cols as isize {
                        let dir = if col_delta > 0 { 1 } else { -1 };
                        crate::grid::neighbor_grid(&eng.module, grid_idx, dir)
                    } else {
                        None
                    }
                } else {
                    None
                };
                (total_cols, neighbor)
            })
        };
        let Some((total_cols, neighbor)) = info else {
            return;
        };
        if let Some(next_idx) = neighbor {
            let landing = if col_delta > 0 {
                Some(0)
            } else {
                Some(usize::MAX)
            };
            // usize::MAX clamps to the last column in grid_switch_to.
            self.grid_switch_to(next_idx, landing, row_delta);
            return;
        }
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
        let total = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
                .map(|idx| eng.module.grids[idx].columns.len())
                .unwrap_or(0)
        };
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
            "attaches to existing channels (notes preserved)"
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
            self.set_status(
                "GRID target: append (module already has 32 channels - choose a start to attach)",
            );
        }
    }

    fn grid_create_status(
        before_channels: usize,
        name: &str,
        base: usize,
        n: usize,
        kit: bool,
    ) -> String {
        let kind = if kit { "kit " } else { "" };
        if base < before_channels {
            format!(
                "GRID {}'{}' on CH{:02}-CH{:02} ({} columns; attached, existing notes shown)",
                kind,
                name,
                base + 1,
                base + n,
                n
            )
        } else {
            format!(
                "GRID {}'{}' on CH{:02}-CH{:02} ({} columns)",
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
            Ok(grid_idx) => {
                let before_channels = before.channels;
                self.stop_grid_preview_if_active();
                self.record_module_undo_labeled(before, "create GRID");
                self.grid_index = grid_idx;
                self.grid_setup_mode = false;
                self.grid_row = 0;
                self.grid_col = 0;
                self.grid_page = 0;
                self.grid_col_scroll = 0;
                self.grid_target_channel = None;
                self.grid_sel = None;
                self.grid_clip = None;
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
                self.grid_note_latch = false;
                self.grid_paint = None;
                self.grid_paint_note = None;
                self.grid_palette_popup = None;
                self.grid_note_picker = None;
                self.grid_last_click = None;
                self.grid_paint_drag = false;
                self.grid_paint_last = None;
                self.grid_paint_before = None;
                self.selected_group = None;
                let info = {
                    let eng = self.lock();
                    eng.module
                        .grids
                        .get(grid_idx)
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
            Ok(grid_idx) => {
                let before_channels = before.channels;
                self.stop_grid_preview_if_active();
                self.record_module_undo_labeled(before, "create GRID kit");
                self.grid_index = grid_idx;
                self.grid_setup_mode = false;
                self.grid_row = 0;
                self.grid_col = 0;
                self.grid_page = 0;
                self.grid_col_scroll = 0;
                self.grid_target_channel = None;
                self.grid_sel = None;
                self.grid_clip = None;
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
                self.grid_note_latch = false;
                self.grid_paint = None;
                self.grid_paint_note = None;
                self.grid_palette_popup = None;
                self.grid_note_picker = None;
                self.grid_last_click = None;
                self.grid_paint_drag = false;
                self.grid_paint_last = None;
                self.grid_paint_before = None;
                self.selected_group = None;
                self.selected_instrument_group = None;
                self.instrument_sel = None;
                let info = {
                    let eng = self.lock();
                    eng.module
                        .grids
                        .get(grid_idx)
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

    /// Open the setup chooser to add another GRID instrument.
    pub fn grid_open_setup(&mut self) {
        self.grid_setup_mode = true;
        self.grid_sel = None;
        self.grid_drag_active = false;
        self.grid_drag_moved = false;
        self.grid_note_latch = false;
        self.grid_palette_popup = None;
        self.grid_note_picker = None;
        self.grid_last_click = None;
        self.grid_paint_drag = false;
        self.grid_paint_last = None;
        self.grid_paint_before = None;
        self.set_status("GRID setup: choose an instrument group or kit for a new GRID instrument");
    }

    /// Close setup and return to the active GRID editor.
    pub fn grid_close_setup(&mut self) {
        if self.lock().module.grids.is_empty() {
            self.set_status("Create a GRID instrument first");
            return;
        }
        self.grid_setup_mode = false;
        self.grid_target_channel = None;
        self.set_status("GRID setup closed");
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
                let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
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
            let changed = crate::grid::click_paint_step_with_note(
                &mut eng.module,
                grid_idx,
                pat_idx,
                col,
                page,
                row,
                paint,
                paint_note,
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

    /// Select a palette color (instrument slot) for painting and audition it at
    /// the matching column root note (C-4 fallback).
    pub fn grid_select_palette(&mut self, instrument: u8) {
        self.grid_palette_popup = None;
        self.grid_note_picker = None;
        self.grid_last_click = None;
        self.grid_choose_palette(instrument, true);
    }

    /// Validate a palette instrument for the active GRID and gather the data
    /// needed to preview it: display name, preview note and sample index.
    fn grid_palette_preview_info(
        module: &Module,
        grid_idx: usize,
        instrument: u8,
    ) -> Option<(String, u8, Option<usize>)> {
        let grid = module.grids.get(grid_idx)?;
        let palette = crate::grid::grid_palette_instruments(module, grid);
        if !palette.contains(&instrument) {
            return None;
        }
        let note = grid
            .columns
            .iter()
            .position(|&ins| ins == instrument)
            .map(|col| grid.root_note(col))
            .unwrap_or(crate::grid::GRID_NOTE);
        let name = Self::grid_instrument_name(module, instrument);
        let sample_idx = Self::grid_sample_for_note(module, instrument, note);
        Some((name, note, sample_idx))
    }

    /// Start (or restart) a one-shot audition of a palette instrument, keeping
    /// the standard sample-preview lifecycle flags in sync. Returns true when
    /// the engine actually started a preview.
    fn grid_start_palette_preview(
        &mut self,
        instrument: u8,
        note: u8,
        sample_idx: Option<usize>,
    ) -> bool {
        self.selected_instrument = instrument;
        if let Some(sample_idx) = sample_idx {
            self.selected_sample = sample_idx;
            let started = {
                let mut eng = self.lock();
                eng.stop_preview();
                eng.preview_sample_on(instrument, sample_idx, note);
                eng.preview_sample_pos(instrument, sample_idx).is_some()
            };
            if started {
                self.sample_preview_active = true;
                self.preview_active = false;
                self.preview_note = None;
                self.midi_preview_owned = false;
                self.midi_active_note = None;
                self.midi_keys_down.clear();
                self.midi_sustained.clear();
            }
            started
        } else {
            self.lock().stop_preview();
            self.sample_preview_active = false;
            self.preview_active = false;
            self.preview_note = None;
            false
        }
    }

    pub(crate) fn grid_choose_palette(&mut self, instrument: u8, preview: bool) {
        if instrument == 0 || instrument > MAX_INSTRUMENTS as u8 {
            return;
        }
        let info = {
            let eng = self.lock();
            let Some(grid_idx) = Self::active_grid_index(&eng.module, self.grid_index) else {
                drop(eng);
                self.set_status("Create a GRID instrument first");
                return;
            };
            Self::grid_palette_preview_info(&eng.module, grid_idx, instrument)
        };
        let Some((name, note, sample_idx)) = info else {
            self.set_status("That instrument is not in this GRID's palette");
            return;
        };
        self.grid_paint = Some(instrument);
        self.grid_note_latch = false;
        self.grid_last_click = None;
        self.selected_instrument = instrument;
        if preview {
            if sample_idx.is_some() {
                let started = self.grid_start_palette_preview(instrument, note, sample_idx);
                if started {
                    self.set_status(format!(
                        "GRID paint {:02X} {} ({}) - preview; click or drag cells to draw",
                        instrument,
                        name,
                        note_to_string(note)
                    ));
                } else {
                    self.set_status(format!(
                        "GRID paint {:02X} {} - click or drag cells to draw",
                        instrument, name
                    ));
                }
            } else {
                self.grid_start_palette_preview(instrument, note, None);
                self.set_status(format!(
                    "GRID paint {:02X} {} (no sample to preview)",
                    instrument, name
                ));
            }
        } else {
            self.set_status(format!(
                "GRID paint {:02X} {} - click cells to draw",
                instrument, name
            ));
        }
    }

    /// Open the floating sound palette popup near `(x, y)` (right-click on the
    /// GRID editor).
    pub(crate) fn grid_open_palette_popup(&mut self, x: i32, y: i32) -> bool {
        let info = {
            let eng = self.lock();
            if self.screen != Screen::Grid || self.grid_setup_visible(&eng.module) {
                return false;
            }
            let Some(grid_idx) = Self::active_grid_index(&eng.module, self.grid_index) else {
                return false;
            };
            let palette =
                crate::grid::grid_palette_instruments(&eng.module, &eng.module.grids[grid_idx]);
            if palette.is_empty() {
                return false;
            }
            let (w, h) = grid_palette_popup_size(palette.len());
            let max_x = (MAIN_W - w - 4).max(4);
            let px = (x + 8).clamp(4, max_x);
            let max_y = (STATUS_Y - h - 4).max(TOP_H + 4);
            let py = (y + 8).clamp(TOP_H + 4, max_y);
            (px, py)
        };
        let (px, py) = info;
        if self.grid_note_picker.take().is_some() {
            self.stop_preview_if_active();
        }
        self.grid_last_click = None;
        self.grid_palette_popup = Some(GridPalettePopup {
            x: px,
            y: py,
            hover: None,
        });
        self.grid_note_latch = false;
        self.set_status("GRID palette: hover to preview, click to choose, Esc closes");
        true
    }

    /// Close the palette popup and stop any hover audition.
    pub(crate) fn grid_close_palette_popup(&mut self) {
        self.grid_last_click = None;
        if self.grid_palette_popup.take().is_some() {
            self.stop_preview_if_active();
            self.set_status("GRID palette closed");
        }
    }

    /// Track the pointer over the open palette popup; entering a swatch
    /// auditions its instrument. Called every mouse frame while the popup is up.
    pub(crate) fn update_grid_palette_popup_hover(&mut self, x: i32, y: i32) {
        let Some(popup) = self.grid_palette_popup else {
            return;
        };
        let entries = {
            let eng = self.lock();
            if self.screen != Screen::Grid || self.grid_setup_visible(&eng.module) {
                Vec::new()
            } else {
                Self::active_grid_index(&eng.module, self.grid_index)
                    .map(|gi| {
                        crate::grid::grid_palette_instruments(&eng.module, &eng.module.grids[gi])
                    })
                    .unwrap_or_default()
            }
        };
        if entries.is_empty() {
            self.grid_palette_popup = None;
            return;
        }
        let hit = grid_palette_popup_hit(popup.x, popup.y, entries.len(), x, y)
            .and_then(|i| entries.get(i).copied());
        if popup.hover == hit {
            return;
        }
        if let Some(p) = self.grid_palette_popup.as_mut() {
            p.hover = hit;
        }
        if let Some(ins) = hit {
            let info = {
                let eng = self.lock();
                Self::active_grid_index(&eng.module, self.grid_index)
                    .and_then(|gi| Self::grid_palette_preview_info(&eng.module, gi, ins))
            };
            if let Some((name, note, sample_idx)) = info {
                self.grid_start_palette_preview(ins, note, sample_idx);
                self.set_status(format!(
                    "GRID palette: preview {:02X} {} - click to choose",
                    ins, name
                ));
            }
        } else {
            self.stop_preview_if_active();
            self.set_status("GRID palette: hover to preview, click to choose, Esc closes");
        }
    }

    /// Open the GRID note & scale picker popup (anchored under the NOTE button).
    pub fn grid_open_note_picker(&mut self) {
        let info = {
            let eng = self.lock();
            if self.screen != Screen::Grid || self.grid_setup_visible(&eng.module) {
                return;
            }
            Self::active_grid_index(&eng.module, self.grid_index).and_then(|grid_idx| {
                let grid = &eng.module.grids[grid_idx];
                let total_cols = grid.columns.len();
                if total_cols == 0 {
                    return None;
                }
                let col = self.grid_col.min(total_cols - 1);
                let resolved = match Self::resolve_grid_paint_note(
                    &eng.module,
                    grid_idx,
                    self.grid_paint_note,
                    col,
                ) {
                    Some(NOTE_OFF) | None => grid.root_note(col),
                    Some(n) => n,
                };
                let octave = ((resolved.saturating_sub(1)) / 12).min(6);
                let notes =
                    scale_notes_in_two_octaves(grid.scale_root_pc(), grid.scale_idx(), octave);
                let (w, h) = grid_note_popup_size(notes.len());
                let px = (GRID_NOTE_BTN_X + GRID_NOTE_BTN_W / 2 - w / 2)
                    .clamp(4, (MAIN_W - w - 4).max(4));
                let py = (GRID_NOTE_BTN_Y + GRID_NOTE_BTN_H + 2)
                    .clamp(TOP_H + 4, (STATUS_Y - h - 4).max(TOP_H + 4));
                Some((px, py, octave))
            })
        };
        let Some((px, py, octave)) = info else {
            self.set_status("Create a GRID instrument first");
            return;
        };
        self.grid_palette_popup = None;
        self.grid_note_latch = false;
        self.grid_last_click = None;
        self.stop_preview_if_active();
        self.grid_note_picker = Some(GridNotePicker {
            x: px,
            y: py,
            octave,
            hover: None,
            scale_menu_open: false,
            scale_hover: None,
        });
        self.set_status(
            "GRID note & scale: hover a note to preview, click to choose, AUTO follows column root",
        );
    }

    pub(crate) fn grid_close_note_picker(&mut self) {
        self.grid_last_click = None;
        if self.grid_note_picker.take().is_some() {
            self.stop_preview_if_active();
            self.set_status("GRID note picker closed");
        }
    }

    /// Snap the explicit paint note to the active GRID scale after a key/scale
    /// change (no-op when following the column root or the scale is chromatic).
    fn grid_resnap_paint_note(&mut self) {
        let snapped = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
                .and_then(|gi| eng.module.grids.get(gi))
                .and_then(|g| {
                    self.grid_paint_note
                        .filter(|n| (1..=96).contains(n))
                        .map(|n| g.snap_note(n))
                })
        };
        if let Some(n) = snapped {
            self.grid_paint_note = Some(n);
        }
    }

    /// Pick an explicit paint pitch and close the note picker.
    pub fn grid_note_select(&mut self, note: u8) {
        if !(1..=96).contains(&note) && note != NOTE_OFF {
            return;
        }
        self.grid_close_note_picker();
        let snapped = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
                .and_then(|gi| eng.module.grids.get(gi))
                .map(|g| g.snap_note(note))
                .unwrap_or(note)
        };
        self.grid_paint_note = Some(snapped);
        self.grid_note_latch = false;
        self.grid_last_click = None;
        self.set_status(format!(
            "GRID note: {} - click/drag cells to paint (AUTO follows column root)",
            note_to_string(snapped)
        ));
    }

    /// Clear the explicit paint pitch; new cells follow the column root note.
    pub fn grid_note_auto(&mut self) {
        self.grid_close_note_picker();
        self.grid_paint_note = None;
        self.grid_note_latch = false;
        self.grid_last_click = None;
        self.set_status("GRID note: follow column root note");
    }

    /// Cycle the active GRID's key root (0=C .. 11=B), wrapping around.
    pub fn grid_note_root_step(&mut self, delta: i32) {
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).map(|gi| {
                let grid = &eng.module.grids[gi];
                (gi, grid.scale_root_pc(), grid.scale_idx())
            })
        };
        let Some((grid_idx, old_root, scale_idx)) = info else {
            return;
        };
        let new_root = ((old_root as i32 + delta).rem_euclid(12)) as u8;
        if new_root == old_root {
            return;
        }
        let before = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            if let Some(grid) = eng.module.grids.get_mut(grid_idx) {
                grid.scale_root = new_root;
            }
            eng.module.modified = true;
            before
        };
        self.record_module_undo_labeled(before, "GRID key");
        self.grid_last_click = None;
        self.grid_resnap_paint_note();
        if let Some(p) = self.grid_note_picker.as_mut() {
            p.hover = None;
            p.scale_menu_open = false;
            p.scale_hover = None;
        }
        self.stop_preview_if_active();
        self.set_status(format!(
            "GRID key: {} {}",
            JAM_ROOT_NAMES[new_root as usize], JAM_SCALES[scale_idx].0
        ));
    }

    /// Open/close the note picker's scale dropdown.
    pub fn grid_note_scale_menu_toggle(&mut self) {
        let Some(p) = self.grid_note_picker.as_mut() else {
            return;
        };
        p.scale_menu_open = !p.scale_menu_open;
        p.scale_hover = None;
        p.hover = None;
        self.grid_last_click = None;
        self.stop_preview_if_active();
    }

    /// Pick scale index `idx` from the note picker's dropdown.
    pub fn grid_note_scale_select(&mut self, idx: usize) {
        if idx >= JAM_SCALES.len() {
            return;
        }
        self.grid_note_scale_set(idx);
    }

    fn grid_note_scale_set(&mut self, scale: usize) {
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).map(|gi| {
                let grid = &eng.module.grids[gi];
                (gi, grid.scale_root_pc(), grid.scale_idx())
            })
        };
        let Some((grid_idx, root, old_scale)) = info else {
            return;
        };
        let new_scale = (scale % JAM_SCALES.len()) as u8;
        if new_scale as usize == old_scale {
            if let Some(p) = self.grid_note_picker.as_mut() {
                p.scale_menu_open = false;
                p.scale_hover = None;
            }
            return;
        }
        let before = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            if let Some(grid) = eng.module.grids.get_mut(grid_idx) {
                grid.scale = new_scale;
            }
            eng.module.modified = true;
            before
        };
        self.record_module_undo_labeled(before, "GRID scale");
        self.grid_last_click = None;
        self.grid_resnap_paint_note();
        if let Some(p) = self.grid_note_picker.as_mut() {
            p.hover = None;
            p.scale_menu_open = false;
            p.scale_hover = None;
        }
        self.stop_preview_if_active();
        self.set_status(format!(
            "GRID scale: {} {}",
            JAM_ROOT_NAMES[root as usize], JAM_SCALES[new_scale as usize].0
        ));
    }

    /// Cycle the active GRID's scale (chromatic, minor, major, dorian, ...).
    pub fn grid_note_scale_step(&mut self, delta: i32) {
        let old_scale = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
                .map(|gi| eng.module.grids[gi].scale_idx())
        };
        let Some(old_scale) = old_scale else {
            return;
        };
        let new_scale = ((old_scale as i32 + delta).rem_euclid(JAM_SCALES.len() as i32)) as usize;
        self.grid_note_scale_set(new_scale);
    }

    /// Page the note picker's displayed two-octave range.
    pub fn grid_note_oct_step(&mut self, delta: i32) {
        let Some(p) = self.grid_note_picker.as_mut() else {
            return;
        };
        let next = ((p.octave as i32 + delta).rem_euclid(7)) as u8;
        if next == p.octave {
            return;
        }
        p.octave = next;
        p.hover = None;
        p.scale_menu_open = false;
        p.scale_hover = None;
        self.grid_last_click = None;
        self.stop_preview_if_active();
        self.set_status(format!(
            "GRID note picker octave {} (C-{}..B-{})",
            next,
            next,
            (next as i32 + 1).min(7)
        ));
    }

    /// Audition the active paint sound at a note hovered in the note picker.
    fn grid_preview_paint_note(&mut self, note: u8) {
        let info = {
            let eng = self.lock();
            let module = &eng.module;
            let Some(grid_idx) = Self::active_grid_index(module, self.grid_index) else {
                return;
            };
            let grid = &module.grids[grid_idx];
            let col = self.grid_col.min(grid.columns.len().saturating_sub(1));
            let Some(ins) = Self::resolve_grid_paint(module, grid_idx, self.grid_paint, col) else {
                return;
            };
            let name = Self::grid_instrument_name(module, ins);
            let sample_idx = Self::grid_sample_for_note(module, ins, note);
            (ins, name, sample_idx)
        };
        let (ins, name, sample_idx) = info;
        self.grid_start_palette_preview(ins, note, sample_idx);
        self.set_status(format!(
            "GRID note: preview {} I{:02X} {} - click to choose",
            note_to_string(note),
            ins,
            name
        ));
    }

    /// Track the pointer over the note picker; entering a note auditions the
    /// active paint sound at that pitch.
    pub(crate) fn update_grid_note_picker_hover(&mut self, x: i32, y: i32) {
        let Some(popup) = self.grid_note_picker else {
            return;
        };
        let notes = {
            let eng = self.lock();
            if self.screen != Screen::Grid || self.grid_setup_visible(&eng.module) {
                Vec::new()
            } else {
                Self::active_grid_index(&eng.module, self.grid_index)
                    .map(|gi| {
                        let grid = &eng.module.grids[gi];
                        scale_notes_in_two_octaves(
                            grid.scale_root_pc(),
                            grid.scale_idx(),
                            popup.octave,
                        )
                    })
                    .unwrap_or_default()
            }
        };
        if notes.is_empty() {
            self.grid_note_picker = None;
            return;
        }
        if popup.scale_menu_open {
            let hit = grid_note_scale_menu_hit(popup.x, popup.y, x, y);
            if popup.scale_hover == hit && popup.hover.is_none() {
                return;
            }
            if let Some(p) = self.grid_note_picker.as_mut() {
                p.scale_hover = hit;
                p.hover = None;
            }
            self.stop_preview_if_active();
            return;
        }
        let hit = grid_note_popup_hit(popup.x, popup.y, notes.len(), x, y)
            .and_then(|i| notes.get(i).copied());
        if popup.hover == hit {
            return;
        }
        if let Some(p) = self.grid_note_picker.as_mut() {
            p.hover = hit;
        }
        if let Some(note) = hit {
            self.grid_preview_paint_note(note);
        } else {
            self.stop_preview_if_active();
            self.set_status(
                "GRID note & scale: hover a note to preview, click to choose, AUTO follows column root",
            );
        }
    }

    /// Begin a plain left-drag paint stroke on one GRID cell. The first cell
    /// uses click semantics (paint / repaint / clear) and the pre-stroke
    /// pattern is snapshotted so the whole stroke undoes as one step on release.
    pub fn grid_begin_paint_drag(&mut self, col: usize, row: usize) {
        let row = row.min(crate::grid::GRID_STEPS - 1);
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).and_then(|grid_idx| {
                let grid = &eng.module.grids[grid_idx];
                let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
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
            let changed = crate::grid::paint_step_with_note(
                &mut eng.module,
                grid_idx,
                pat_idx,
                col,
                page,
                row,
                paint,
                paint_note,
            );
            (before, before_data, changed)
        };
        self.grid_paint_drag = true;
        self.grid_paint_last = Some((col, row));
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
                let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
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

    /// Continue an active paint stroke over a newly entered GRID cell. Forced
    /// paint: never clears a cell, only adds or recolors it with the paint
    /// instrument. Returns true while the stroke is active (event consumed).
    pub fn grid_drag_paint_to(&mut self, col: usize, row: usize) -> bool {
        if !self.grid_paint_drag {
            return false;
        }
        let row = row.min(crate::grid::GRID_STEPS - 1);
        if self.grid_paint_last == Some((col, row)) {
            return true;
        }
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
            let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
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
        let pattern_row = crate::grid::step_row(page, row);
        if pattern_row >= rows {
            return true;
        }
        self.grid_col = col;
        self.grid_row = row;
        self.grid_ensure_col_scroll(col, total_cols);
        self.grid_paint_last = Some((col, row));
        let (before_data, changed) = {
            let mut eng = self.lock();
            let before_data =
                crate::grid::read_step_data(&eng.module, grid_idx, pat_idx, col, page, row);
            let changed = crate::grid::paint_step_with_note(
                &mut eng.module,
                grid_idx,
                pat_idx,
                col,
                page,
                row,
                paint,
                paint_note,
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
                let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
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
                let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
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
            let (_, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
            crate::grid::page_count(rows)
        };
        let next = (self.grid_page as isize + delta).clamp(0, pages as isize - 1) as usize;
        if next != self.grid_page {
            self.grid_page = next;
            self.grid_sel = None;
            self.grid_drag_active = false;
            self.grid_drag_moved = false;
            self.grid_note_latch = false;
            self.grid_paint_drag = false;
            self.grid_paint_last = None;
            self.grid_paint_before = None;
            self.set_status(format!("GRID page {}/{}", next + 1, pages));
        }
    }

    /// Clamp the current GRID selection/cursor to a page-local target area.
    /// Selection wins when present; otherwise the fallback is either the
    /// current column across the whole page or a single cursor cell.
    fn grid_area_target(
        module: &Module,
        grid_index: usize,
        selected_order: usize,
        grid_page: usize,
        grid_col: usize,
        grid_row: usize,
        grid_sel: Option<GridSelection>,
        single_cell_fallback: bool,
    ) -> Option<GridAreaTarget> {
        let grid_idx = Self::active_grid_index(module, grid_index)?;
        let grid = module.grids.get(grid_idx)?;
        let total_cols = grid.columns.len();
        if total_cols == 0 {
            return None;
        }
        let (pat_idx, rows) = Self::grid_pattern_info(module, selected_order);
        let pages = crate::grid::page_count(rows);
        let page = grid_page.min(pages.saturating_sub(1));
        let page_start = page * crate::grid::GRID_STEPS;
        let valid_steps = rows.saturating_sub(page_start).min(crate::grid::GRID_STEPS);
        if valid_steps == 0 {
            return None;
        }
        if let Some(sel) = grid_sel {
            let (c0, c1, r0, r1) = sel.bounds();
            let c0 = c0.min(total_cols - 1);
            let c1 = c1.min(total_cols - 1);
            let r0 = r0.min(valid_steps - 1);
            let r1 = r1.min(valid_steps - 1);
            if c0 <= c1 && r0 <= r1 {
                return Some(GridAreaTarget {
                    grid: grid_idx,
                    pat_idx,
                    rows,
                    page,
                    valid_steps,
                    total_cols,
                    col0: c0,
                    col1: c1,
                    step0: r0,
                    step1: r1,
                });
            }
        }
        let col = grid_col.min(total_cols - 1);
        let (step0, step1) = if single_cell_fallback {
            let r = grid_row.min(valid_steps - 1);
            (r, r)
        } else {
            (0, valid_steps - 1)
        };
        Some(GridAreaTarget {
            grid: grid_idx,
            pat_idx,
            rows,
            page,
            valid_steps,
            total_cols,
            col0: col,
            col1: col,
            step0,
            step1,
        })
    }

    /// Arm/cancel the root-note latch for the selected GRID column.
    pub fn grid_toggle_root_latch(&mut self) {
        let cols = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
                .map(|idx| eng.module.grids[idx].columns.len())
                .unwrap_or(0)
        };
        if cols == 0 {
            self.set_status("Create a GRID instrument first");
            return;
        }
        self.grid_note_latch = !self.grid_note_latch;
        if self.grid_note_latch {
            let col = self.grid_col.min(cols - 1);
            self.grid_col = col;
            self.set_status(format!(
                "GRID column {} root note: press a piano key (octave {}) - [ ] changes octave, Esc cancels",
                col + 1,
                self.octave
            ));
        } else {
            self.set_status("GRID root note edit cancelled");
        }
    }

    /// Apply a piano-key note as the selected GRID column's root/default note.
    pub fn grid_apply_root_note(&mut self, note: u8) {
        if !self.grid_note_latch {
            return;
        }
        let col = self.grid_col;
        let (before, old, res, applied) = {
            let mut eng = self.lock();
            let grid_idx = Self::active_grid_index(&eng.module, self.grid_index);
            let old = grid_idx.and_then(|idx| {
                let g = &eng.module.grids[idx];
                g.columns.get(col).map(|_| g.root_note(col))
            });
            let applied = grid_idx
                .and_then(|idx| eng.module.grids.get(idx).map(|g| g.snap_note(note)))
                .unwrap_or(note);
            let before = eng.module.clone();
            let res = match grid_idx {
                Some(idx) => crate::grid::set_column_root_note(&mut eng.module, idx, col, applied),
                None => Err("No GRID instrument".to_string()),
            };
            (before, old, res, applied)
        };
        match res {
            Ok(()) => {
                self.grid_note_latch = false;
                if old != Some(applied) {
                    self.record_module_undo_labeled(before, "GRID root note");
                }
                self.set_status(format!(
                    "GRID column {} root note {} (new steps; existing hits keep their notes)",
                    col + 1,
                    note_to_string(applied)
                ));
            }
            Err(msg) => self.set_status(msg),
        }
    }

    /// Write a real note into the cursor GRID step (turning it on if needed).
    pub fn grid_set_step_note(&mut self, note: u8) {
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).and_then(|grid_idx| {
                let total_cols = eng.module.grids[grid_idx].columns.len();
                if total_cols == 0 {
                    return None;
                }
                let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
                let pages = crate::grid::page_count(rows);
                let page = self.grid_page.min(pages.saturating_sub(1));
                let page_start = page * crate::grid::GRID_STEPS;
                let valid_steps = rows.saturating_sub(page_start).min(crate::grid::GRID_STEPS);
                if valid_steps == 0 {
                    return None;
                }
                let col = self.grid_col.min(total_cols - 1);
                let paint = Self::resolve_grid_paint(&eng.module, grid_idx, self.grid_paint, col)
                    .unwrap_or(1);
                let snapped = eng.module.grids[grid_idx].snap_note(note);
                Some((
                    grid_idx,
                    pat_idx,
                    page,
                    col,
                    self.grid_row.min(valid_steps - 1),
                    paint,
                    snapped,
                ))
            })
        };
        let Some((grid_idx, pat_idx, page, col, row, paint, note)) = info else {
            self.set_status("Create a GRID instrument first (or that step is outside the pattern)");
            return;
        };
        self.grid_col = col;
        self.grid_row = row;
        let (before, changed) = {
            let mut eng = self.lock();
            let before = eng.module.patterns.get(pat_idx).cloned();
            let wrote = crate::grid::set_step_note_with_instrument(
                &mut eng.module,
                grid_idx,
                pat_idx,
                col,
                page,
                row,
                note,
                paint,
            );
            let changed = wrote
                && before
                    .as_ref()
                    .and_then(|b| eng.module.patterns.get(pat_idx).map(|a| a.cells != b.cells))
                    .unwrap_or(false);
            (before, changed)
        };
        if changed {
            if let Some(before) = before {
                self.push_undo_labeled(pat_idx, &before, "GRID note");
            }
        }
        self.set_status(format!(
            "GRID column {} row {:02X} note {}",
            col + 1,
            crate::grid::step_row(page, row),
            note_to_string(note)
        ));
    }

    /// Raise/lower the velocity level of the selected step (or every lit step
    /// in the selected GRID block) by one eighth of full volume.
    pub fn grid_adjust_velocity(&mut self, delta: i32) {
        let target = {
            let eng = self.lock();
            Self::grid_area_target(
                &eng.module,
                self.grid_index,
                self.selected_order,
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
        let (before, data_before, changed) = {
            let mut eng = self.lock();
            let before = eng.module.patterns.get(t.pat_idx).cloned();
            let data_before = if single {
                Some(crate::grid::read_step_data(
                    &eng.module,
                    t.grid,
                    t.pat_idx,
                    t.col0,
                    t.page,
                    t.step0,
                ))
            } else {
                None
            };
            let changed = crate::grid::adjust_velocity_area(
                &mut eng.module,
                t.grid,
                t.pat_idx,
                t.page,
                t.col0,
                t.col1,
                t.step0,
                t.step1,
                delta,
            );
            (before, data_before, changed)
        };
        if changed > 0 {
            if let Some(before) = before {
                self.push_undo_labeled(t.pat_idx, &before, "GRID velocity");
            }
            if single {
                let level = {
                    let eng = self.lock();
                    crate::grid::read_step_velocity(
                        &eng.module,
                        t.grid,
                        t.pat_idx,
                        t.col0,
                        t.page,
                        t.step0,
                    )
                    .unwrap_or(crate::grid::GRID_VEL_LEVELS)
                };
                self.set_status(format!(
                    "GRID step velocity {}/8 (volume {:02X})",
                    level,
                    crate::grid::velocity_byte(level)
                ));
            } else {
                self.set_status(format!(
                    "GRID velocity {} on {} lit step{} in selection",
                    if delta < 0 { "down" } else { "up" },
                    changed,
                    if changed == 1 { "" } else { "s" }
                ));
            }
        } else if single {
            if data_before.map(|d| !d.on).unwrap_or(true) {
                self.set_status("Turn a step on first (Space/Enter/click)");
            } else {
                let level = {
                    let eng = self.lock();
                    crate::grid::read_step_velocity(
                        &eng.module,
                        t.grid,
                        t.pat_idx,
                        t.col0,
                        t.page,
                        t.step0,
                    )
                    .unwrap_or(crate::grid::GRID_VEL_LEVELS)
                };
                self.set_status(format!("GRID step velocity already {}/8", level));
            }
        } else {
            self.set_status("No lit GRID steps in the selection to adjust");
        }
    }

    fn grid_area_edit(
        &mut self,
        label: &'static str,
        op: impl FnOnce(&mut Module, &GridAreaTarget) -> usize,
    ) -> Option<(GridAreaTarget, usize)> {
        let eng = self.lock();
        let target = Self::grid_area_target(
            &eng.module,
            self.grid_index,
            self.selected_order,
            self.grid_page,
            self.grid_col,
            self.grid_row,
            self.grid_sel,
            false,
        )?;
        drop(eng);
        let (before, changed) = {
            let mut eng = self.lock();
            let before = eng.module.patterns.get(target.pat_idx).cloned();
            let changed = op(&mut eng.module, &target);
            (before, changed)
        };
        if changed > 0 {
            if let Some(before) = before {
                self.push_undo_labeled(target.pat_idx, &before, label);
            }
        }
        Some((target, changed))
    }

    /// Rotate the target GRID block vertically: `delta < 0` moves steps
    /// up/earlier, `delta > 0` moves them down/later.
    pub fn grid_rotate_selection(&mut self, delta: i32) {
        let result = self.grid_area_edit("GRID rotate", |module, t| {
            crate::grid::rotate_area(
                module, t.grid, t.pat_idx, t.page, t.col0, t.col1, t.step0, t.step1, delta,
            )
        });
        match result {
            Some((t, n)) if n > 0 => self.set_status(format!(
                "Rotated GRID block {} ({} col x {} steps, {} cells)",
                if delta < 0 {
                    "up/earlier"
                } else {
                    "down/later"
                },
                t.cols(),
                t.steps(),
                n
            )),
            Some(_) => self.set_status("Nothing to rotate in the GRID target"),
            None => self.set_status("Create a GRID instrument first"),
        }
    }

    /// Reverse the target GRID block vertically (time mirror).
    pub fn grid_flip_selection(&mut self) {
        let result = self.grid_area_edit("GRID flip", |module, t| {
            crate::grid::flip_area(
                module, t.grid, t.pat_idx, t.page, t.col0, t.col1, t.step0, t.step1,
            )
        });
        match result {
            Some((t, n)) if n > 0 => self.set_status(format!(
                "Flipped GRID block vertically ({} col x {} steps, {} cells)",
                t.cols(),
                t.steps(),
                n
            )),
            Some(_) => self.set_status("Nothing to flip in the GRID target"),
            None => self.set_status("Create a GRID instrument first"),
        }
    }

    /// Reverse the column order inside the target GRID block left-to-right.
    pub fn grid_mirror_selection(&mut self) {
        let result = self.grid_area_edit("GRID mirror", |module, t| {
            crate::grid::mirror_columns_area(
                module, t.grid, t.pat_idx, t.page, t.col0, t.col1, t.step0, t.step1,
            )
        });
        match result {
            Some((t, _)) if t.cols() < 2 => {
                self.set_status("Select 2+ GRID columns to mirror (Shift+drag)")
            }
            Some((t, n)) if n > 0 => self.set_status(format!(
                "Mirrored GRID block columns left/right ({} col x {} steps, {} cells)",
                t.cols(),
                t.steps(),
                n
            )),
            Some(_) => self.set_status("Nothing to mirror in the GRID target"),
            None => self.set_status("Create a GRID instrument first"),
        }
    }

    /// Invert on/off steps across the target GRID block.
    pub fn grid_invert_selection(&mut self) {
        let result = self.grid_area_edit("GRID invert", |module, t| {
            crate::grid::invert_area(
                module, t.grid, t.pat_idx, t.page, t.col0, t.col1, t.step0, t.step1,
            )
        });
        match result {
            Some((t, n)) if n > 0 => self.set_status(format!(
                "Inverted GRID block ({} col x {} steps, {} cells)",
                t.cols(),
                t.steps(),
                n
            )),
            Some(_) => self.set_status("Nothing to invert in the GRID target"),
            None => self.set_status("Create a GRID instrument first"),
        }
    }

    /// Duplicate the target GRID block into the next 16-step page, switch to
    /// that page and select the pasted block.
    pub fn grid_duplicate_next_page(&mut self) {
        let target = {
            let eng = self.lock();
            Self::grid_area_target(
                &eng.module,
                self.grid_index,
                self.selected_order,
                self.grid_page,
                self.grid_col,
                self.grid_row,
                self.grid_sel,
                false,
            )
        };
        let Some(t) = target else {
            self.set_status("Create a GRID instrument first");
            return;
        };
        let pages = crate::grid::page_count(t.rows);
        let dst_page = t.page + 1;
        if dst_page >= pages {
            self.set_status("No next GRID page to duplicate into");
            return;
        }
        let dst_start = dst_page * crate::grid::GRID_STEPS;
        let dst_valid = t
            .rows
            .saturating_sub(dst_start)
            .min(crate::grid::GRID_STEPS);
        if dst_valid == 0 {
            self.set_status("No next GRID page to duplicate into");
            return;
        }
        let (before, changed) = {
            let mut eng = self.lock();
            let before = eng.module.patterns.get(t.pat_idx).cloned();
            let changed = crate::grid::copy_area_to_page(
                &mut eng.module,
                t.grid,
                t.pat_idx,
                t.page,
                dst_page,
                t.col0,
                t.col1,
                t.step0,
                t.step1,
            );
            (before, changed)
        };
        if changed == 0 {
            self.set_status(
                "Nothing changed duplicating the GRID block (empty or already identical)",
            );
            return;
        }
        if let Some(before) = before {
            self.push_undo_labeled(t.pat_idx, &before, "GRID duplicate");
        }
        let end_step = t.step1.min(dst_valid - 1);
        self.grid_page = dst_page;
        self.grid_sel = Some(GridSelection {
            anchor_col: t.col0,
            anchor_row: t.step0,
            col: t.col1,
            row: end_step,
        });
        self.grid_col = t.col0;
        self.grid_row = t.step0;
        self.grid_ensure_col_scroll(t.col0, t.total_cols);
        self.grid_note_latch = false;
        self.set_status(format!(
            "Duplicated GRID block to page {} ({} col x {} steps)",
            dst_page + 1,
            t.cols(),
            end_step.saturating_sub(t.step0) + 1
        ));
    }

    /// Open the GRID rhythm generator dialog for the selection or current
    /// column/page.
    pub fn grid_open_generator(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        let target = {
            let eng = self.lock();
            Self::grid_area_target(
                &eng.module,
                self.grid_index,
                self.selected_order,
                self.grid_page,
                self.grid_col,
                self.grid_row,
                self.grid_sel,
                false,
            )
        };
        let Some(t) = target else {
            self.set_status("Create a GRID instrument first");
            return;
        };
        let cycle = t.steps().clamp(1, crate::grid::GRID_STEPS);
        let pulses = (cycle / 4).max(1).min(cycle);
        self.dialog = Some(Dialog::GridGen(GridGenState {
            grid: t.grid,
            pat_idx: t.pat_idx,
            page: t.page,
            col0: t.col0,
            col1: t.col1,
            step0: t.step0,
            step1: t.step1,
            mode: GridGenMode::Euclid,
            pulses,
            cycle,
            rotate: 0,
            density: 4,
            active: 0,
            message: String::new(),
        }));
        self.grid_note_latch = false;
        self.set_status(
            "GRID Generator: Up/Down field  Left/Right adjust  Enter apply  Esc cancel",
        );
    }

    /// Adjust one visible generator field via its modal +/- buttons.
    pub fn grid_gen_adjust_field(&mut self, idx: usize, delta: i32) {
        if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
            let fields = st.visible_fields();
            let Some(&field) = fields.get(idx) else {
                return;
            };
            st.active = idx;
            st.adjust_field(field, delta);
        }
    }

    /// Apply the open GRID generator dialog to its captured target area.
    pub fn grid_generate_apply(&mut self) {
        let Some(Dialog::GridGen(st)) = self.dialog.as_ref() else {
            return;
        };
        let st = st.clone();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
            ^ ((st.page as u64) << 32)
            ^ ((st.col0 as u64) << 16)
            ^ st.step0 as u64;
        let prepared = {
            let mut eng = self.lock();
            eng.module.patterns.get(st.pat_idx).cloned().map(|before| {
                let changed = match st.mode {
                    GridGenMode::Euclid => crate::grid::euclid_area(
                        &mut eng.module,
                        st.grid,
                        st.pat_idx,
                        st.page,
                        st.col0,
                        st.col1,
                        st.step0,
                        st.step1,
                        st.pulses,
                        st.cycle,
                        st.rotate,
                    ),
                    GridGenMode::Random => crate::grid::random_area(
                        &mut eng.module,
                        st.grid,
                        st.pat_idx,
                        st.page,
                        st.col0,
                        st.col1,
                        st.step0,
                        st.step1,
                        st.density as u8,
                        seed,
                    ),
                };
                let changed_actual = eng
                    .module
                    .patterns
                    .get(st.pat_idx)
                    .map(|a| a.cells != before.cells)
                    .unwrap_or(false);
                (before, changed, changed_actual)
            })
        };
        let Some((before, changed, changed_actual)) = prepared else {
            self.dialog = None;
            self.set_status("GRID generator target pattern no longer exists");
            return;
        };
        if changed_actual {
            self.push_undo_labeled(
                st.pat_idx,
                &before,
                match st.mode {
                    GridGenMode::Euclid => "GRID euclid",
                    GridGenMode::Random => "GRID random",
                },
            );
        }
        let cols = st.col1.saturating_sub(st.col0) + 1;
        let steps = st.step1.saturating_sub(st.step0) + 1;
        let msg = match st.mode {
            GridGenMode::Euclid => format!(
                "GRID Euclidean {} pulses / {} steps (rotate {}) on {} col x {} steps ({} cells changed)",
                st.pulses, st.cycle, st.rotate, cols, steps, changed
            ),
            GridGenMode::Random => format!(
                "GRID random fill {}/8 ({}%) on {} col x {} steps ({} cells changed)",
                st.density,
                st.density * 100 / 8,
                cols,
                steps,
                changed
            ),
        };
        self.dialog = None;
        self.set_status(msg);
    }

    /// Preview the current GRID page alone: loop its 16 rows with only the
    /// GRID device channels audible (song/pattern order and other channels do
    /// not play).
    pub fn play_grid_preview(&mut self) {
        self.stop_preview_if_active();
        self.clear_live_record_state();
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).and_then(|grid_idx| {
                let grid = &eng.module.grids[grid_idx];
                let (pat_idx, rows) = Self::grid_pattern_info(&eng.module, self.selected_order);
                let pages = crate::grid::page_count(rows);
                let page = self.grid_page.min(pages.saturating_sub(1));
                let start = page * crate::grid::GRID_STEPS;
                let end = (start + crate::grid::GRID_STEPS).min(rows);
                Some((
                    pat_idx,
                    pages,
                    page,
                    start,
                    end,
                    grid.base_channel,
                    grid.end_channel(),
                    grid.name.clone(),
                ))
            })
        };
        let Some((pat_idx, pages, page, start, end, base, end_ch, name)) = info else {
            self.set_status("Create a GRID instrument first");
            return;
        };
        if start >= end {
            self.set_status("That GRID page is past the end of the pattern");
            return;
        }
        let mut eng = self.lock();
        eng.stop();
        eng.play_grid_preview(pat_idx, start, end, base, end_ch);
        drop(eng);
        self.grid_page = page;
        self.set_status(format!(
            "GRID '{}' preview: page {}/{} rows {:02X}-{:02X}, CH{:02}-CH{:02} only",
            name,
            page + 1,
            pages,
            start,
            end - 1,
            base + 1,
            end_ch
        ));
    }
}

/// Clamped GRID edit target used by the rhythm tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GridAreaTarget {
    grid: usize,
    pat_idx: usize,
    rows: usize,
    page: usize,
    valid_steps: usize,
    total_cols: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
}

impl GridAreaTarget {
    fn cols(&self) -> usize {
        self.col1.saturating_sub(self.col0) + 1
    }

    fn steps(&self) -> usize {
        self.step1.saturating_sub(self.step0) + 1
    }
}
