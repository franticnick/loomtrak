//! GRID helpers, selection/navigation, and setup/kit creation.

use super::*;

impl App {
    pub(super) fn grid_instrument_name(module: &Module, instrument: u8) -> String {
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
    pub(super) fn resolve_grid_paint(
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
    pub(super) fn resolve_grid_paint_note(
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
        Some(module.grid_snap_note(grid, note))
    }

    pub(super) fn grid_sample_for_note(module: &Module, instrument: u8, note: u8) -> Option<usize> {
        module.instrument(instrument).and_then(|ins| {
            let nonempty = |s: usize| ins.samples.get(s).is_some_and(|smp| !smp.data.is_empty());
            ins.sample_for_note(note)
                .filter(|&s| nonempty(s))
                .or_else(|| ins.samples.iter().position(|smp| !smp.data.is_empty()))
        })
    }

    pub(super) fn grid_pattern_info(
        module: &Module,
        selected_order: usize,
        pattern_edit: Option<usize>,
    ) -> (usize, usize) {
        let pat_idx = if let Some(idx) = pattern_edit {
            idx.min(module.patterns.len().saturating_sub(1))
        } else {
            module.pattern_for_order(selected_order.min(module.orders.len().saturating_sub(1)))
        };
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
    pub(super) fn grid_switch_to(
        &mut self,
        next_idx: usize,
        landing: Option<usize>,
        row_delta: isize,
    ) {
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
        self.grid_acid_view_override = None;
        self.grid_acid_knob_drag = None;
        self.grid_acid_note_drag = None;
        self.grid_acid_lock_before = None;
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

    pub(super) fn grid_create_status(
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
                self.grid_acid_view_override = None;
                self.grid_acid_knob_drag = None;
                self.grid_acid_note_drag = None;
                self.grid_acid_lock_before = None;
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
                self.grid_acid_view_override = None;
                self.grid_acid_knob_drag = None;
                self.grid_acid_note_drag = None;
                self.grid_acid_lock_before = None;
                self.selected_group = None;
                self.selected_instrument_group = None;
                self.instrument_sel = None;
                self.instrument_multi.clear();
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
                self.instrument_multi.clear();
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
}
