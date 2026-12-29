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

    pub(crate) fn grid_pattern_info(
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

    /// Open the list of existing GRID instruments (click the GRID header name).
    pub fn open_grid_select_dialog(&mut self) {
        let (total, current) = {
            let eng = self.lock();
            let total = eng.module.grids.len();
            let current = Self::active_grid_index(&eng.module, self.grid_index)
                .unwrap_or(self.grid_index.min(total.saturating_sub(1)));
            (total, current)
        };
        if total == 0 {
            self.set_status("Create a GRID instrument first");
            return;
        }
        let mut state = GridSelectState::default();
        state.select(current, total, crate::ui::layout::GRID_SELECT_VISIBLE);
        self.grid_note_latch = false;
        self.grid_palette_popup = None;
        self.grid_note_picker = None;
        self.dialog = Some(Dialog::GridSelect(state));
    }

    pub fn close_grid_select_dialog(&mut self) {
        if matches!(self.dialog, Some(Dialog::GridSelect(_))) {
            self.dialog = None;
        }
    }

    /// Select one GRID instrument by index (clicking a selector button).
    pub fn grid_select_grid(&mut self, idx: usize) {
        let exists = { self.lock().module.grids.get(idx).is_some() };
        if !exists {
            self.set_status("No such GRID instrument");
            return;
        }
        if matches!(self.dialog, Some(Dialog::GridSelect(_))) {
            self.dialog = None;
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
                let multipage = self.grid_multipage_step_active(&eng.module);
                let (_, rows) =
                    Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
                let pages = crate::grid::page_count(rows).max(1);
                let neighbor = if !multipage && col_delta != 0 && self.grid_sel.is_none() {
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
                (total_cols, neighbor, multipage, pages)
            })
        };
        let Some((total_cols, neighbor, multipage, pages)) = info else {
            return;
        };
        if multipage {
            if row_delta != 0 {
                if self.grid_sel.is_some() {
                    // Selection stays on its page; wrap inside the page only.
                    self.grid_row = (self.grid_row as isize + row_delta)
                        .rem_euclid(crate::grid::GRID_STEPS as isize)
                        as usize;
                } else {
                    let page = self.grid_page.min(pages.saturating_sub(1));
                    let total_steps = pages * crate::grid::GRID_STEPS;
                    let linear =
                        (page * crate::grid::GRID_STEPS + self.grid_row) as isize + row_delta;
                    let next = linear.rem_euclid(total_steps as isize) as usize;
                    self.grid_page = next / crate::grid::GRID_STEPS;
                    self.grid_row = next % crate::grid::GRID_STEPS;
                    self.grid_sel = None;
                }
            }
            if col_delta != 0 && self.grid_sel.is_none() {
                let next = (self.grid_page as isize + col_delta)
                    .clamp(0, pages.saturating_sub(1) as isize) as usize;
                if next != self.grid_page {
                    self.grid_page_select(next);
                }
            }
            return;
        }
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

    pub(in crate::ui::app) fn grid_create_status(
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

    fn grid_after_kit_create(&mut self, grid_idx: usize, before: Module, undo_label: &'static str) {
        let before_channels = before.channels;
        self.stop_grid_preview_if_active();
        self.record_module_undo_labeled(before, undo_label);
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

    pub fn create_grid_from_kit(&mut self, kit_idx: usize) {
        let target = self.grid_target_channel;
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::create_from_kit(&mut eng.module, kit_idx, target);
            (before, res)
        };
        match res {
            Ok(grid_idx) => self.grid_after_kit_create(grid_idx, before, "create GRID kit"),
            Err(msg) => self.set_status(msg),
        }
    }

    pub fn create_grid_from_sid_kit(&mut self, kit_idx: usize) {
        let target = self.grid_target_channel;
        let (before, res) = {
            let mut eng = self.lock();
            eng.stop_preview();
            let before = eng.module.clone();
            let res = crate::grid::create_from_sid_kit(&mut eng.module, kit_idx, target);
            (before, res)
        };
        match res {
            Ok(grid_idx) => self.grid_after_kit_create(grid_idx, before, "create SID kit"),
            Err(msg) => self.set_status(msg),
        }
    }

    fn default_sid_kit_marks() -> Vec<usize> {
        let first = &crate::grid::SID_KITS[0];
        crate::grid::sid_preset_indices()
            .into_iter()
            .filter(|&pi| {
                let name = crate::synth::preset_info(pi).name;
                first
                    .presets
                    .iter()
                    .any(|(preset, _)| name.eq_ignore_ascii_case(preset))
            })
            .collect()
    }

    fn sid_picker_current_preset(&self) -> Option<usize> {
        let Some(Dialog::GridSidPicker(st)) = self.dialog.as_ref() else {
            return None;
        };
        let list = crate::grid::sid_preset_indices();
        list.get(st.selected.min(list.len().saturating_sub(1)))
            .copied()
    }

    pub fn open_grid_sid_picker(&mut self) {
        {
            let mut eng = self.lock();
            eng.stop_preview();
        }
        let marked = Self::default_sid_kit_marks();
        self.dialog = Some(Dialog::GridSidPicker(GridSidPickerState {
            selected: 0,
            marked,
            message: String::new(),
        }));
        self.set_status(
            "Custom SID kit: click/Space marks & auditions presets, Up/Down selects, Enter builds Group + GRID",
        );
        self.grid_sid_picker_preview_selected();
    }

    pub fn grid_sid_picker_preview_selected(&mut self) {
        let Some(preset_idx) = self.sid_picker_current_preset() else {
            return;
        };
        let info = crate::synth::preset_info(preset_idx);
        let params = crate::synth::preset_params(preset_idx);
        let root = crate::grid::default_sid_root_note(info.name);
        let started = {
            let mut eng = self.lock();
            eng.stop_preview();
            eng.preview_sid_patch(params.sid, root, Some(0.75))
        };
        if started {
            self.preview_active = false;
            self.sample_preview_active = false;
            self.pattern_preview_active = false;
            self.preview_note = None;
            self.midi_preview_owned = false;
            self.midi_active_note = None;
            let selected = self
                .sid_picker_current_preset()
                .and_then(|pi| {
                    crate::grid::sid_preset_indices()
                        .iter()
                        .position(|&p| p == pi)
                })
                .unwrap_or(0);
            self.set_status(format!(
                "SID preview {:02} {} ({}) - Space mark, Enter build",
                selected + 1,
                info.name,
                note_to_string(root)
            ));
        }
    }

    pub fn grid_sid_picker_select(&mut self, idx: usize) {
        let n = crate::grid::sid_preset_indices().len().max(1);
        let idx = idx.min(n - 1);
        if let Some(Dialog::GridSidPicker(st)) = self.dialog.as_mut() {
            st.selected = idx;
            st.message.clear();
        }
        self.grid_sid_picker_preview_selected();
    }

    pub fn grid_sid_picker_move(&mut self, delta: i32) {
        let Some(Dialog::GridSidPicker(st)) = self.dialog.as_ref() else {
            return;
        };
        let n = crate::grid::sid_preset_indices().len().max(1) as i32;
        let next = (st.selected as i32 + delta).rem_euclid(n) as usize;
        self.grid_sid_picker_select(next);
    }

    pub fn grid_sid_picker_toggle(&mut self, preset_idx: usize) {
        let list = crate::grid::sid_preset_indices();
        let Some(pos) = list.iter().position(|&p| p == preset_idx) else {
            return;
        };
        if let Some(Dialog::GridSidPicker(st)) = self.dialog.as_mut() {
            st.selected = pos;
            if let Some(ix) = st.marked.iter().position(|&p| p == preset_idx) {
                st.marked.remove(ix);
                st.message.clear();
            } else if st.marked.len() >= crate::grid::SID_KIT_MAX_COLUMNS {
                st.message = format!(
                    "{} marked is the maximum - unmark one first.",
                    crate::grid::SID_KIT_MAX_COLUMNS
                );
            } else {
                st.marked.push(preset_idx);
                st.marked
                    .sort_by_key(|p| list.iter().position(|q| q == p).unwrap_or(usize::MAX));
                st.message.clear();
            }
        }
        self.grid_sid_picker_preview_selected();
    }

    pub fn grid_sid_picker_toggle_selected(&mut self) {
        if let Some(pi) = self.sid_picker_current_preset() {
            self.grid_sid_picker_toggle(pi);
        }
    }

    pub fn grid_sid_picker_clear(&mut self) {
        if let Some(Dialog::GridSidPicker(st)) = self.dialog.as_mut() {
            st.marked.clear();
            st.message.clear();
        }
        self.set_status("SID kit: marks cleared - click or Space to mark presets");
    }

    pub fn grid_sid_picker_default(&mut self) {
        let marked = Self::default_sid_kit_marks();
        if let Some(Dialog::GridSidPicker(st)) = self.dialog.as_mut() {
            st.marked = marked;
            st.message.clear();
        }
        self.set_status("SID kit: restored CHIP CLASSIC marks");
    }

    pub fn grid_sid_picker_cancel(&mut self) {
        {
            let mut eng = self.lock();
            eng.stop_preview();
        }
        if matches!(self.dialog, Some(Dialog::GridSidPicker(_))) {
            self.dialog = None;
            self.set_status("Custom SID kit closed");
        }
    }

    pub fn grid_sid_picker_confirm(&mut self) {
        let Some(Dialog::GridSidPicker(st)) = self.dialog.as_ref() else {
            return;
        };
        let list = crate::grid::sid_preset_indices();
        let marked: Vec<usize> = list
            .iter()
            .copied()
            .filter(|pi| st.marked.contains(pi))
            .collect();
        if marked.len() < crate::grid::SID_KIT_MIN_COLUMNS {
            let msg = format!(
                "Mark at least {} SID presets to build a Group + GRID.",
                crate::grid::SID_KIT_MIN_COLUMNS
            );
            if let Some(Dialog::GridSidPicker(st)) = self.dialog.as_mut() {
                st.message = msg.clone();
            }
            self.set_status(msg);
            return;
        }
        if marked.len() > crate::grid::SID_KIT_MAX_COLUMNS {
            let msg = format!(
                "{} marked exceeds the {}-column SID kit limit.",
                marked.len(),
                crate::grid::SID_KIT_MAX_COLUMNS
            );
            if let Some(Dialog::GridSidPicker(st)) = self.dialog.as_mut() {
                st.message = msg.clone();
            }
            self.set_status(msg);
            return;
        }
        {
            let mut eng = self.lock();
            eng.stop_preview();
        }
        let target = self.grid_target_channel;
        let (before, res) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let res = crate::grid::create_from_sid_preset_indices(
                &mut eng.module,
                "SID KIT",
                &marked,
                target,
            );
            (before, res)
        };
        match res {
            Ok(grid_idx) => {
                self.dialog = None;
                self.grid_after_kit_create(grid_idx, before, "create SID kit");
            }
            Err(msg) => {
                if let Some(Dialog::GridSidPicker(st)) = self.dialog.as_mut() {
                    st.message = msg.clone();
                }
                self.set_status(msg);
            }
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
        self.set_status(
            "GRID setup: R record audio, S slice sample, C custom SID kit, A acid, L Loom3 presets, or pick a group/kit",
        );
    }

    /// Open the Slice planner for the currently selected audio sample (e.g. a
    /// recording not yet sliced) targeting a new Instrument Group + GRID.
    pub fn grid_slice_selected_sample(&mut self) {
        let ok = {
            let eng = self.lock();
            let slot = (self.selected_instrument.max(1) - 1) as usize;
            eng.module
                .instruments
                .get(slot)
                .and_then(|ins| ins.samples.get(self.selected_sample))
                .is_some_and(|smp| {
                    !smp.data.is_empty() && smp.frames() >= crate::sample_edit::MIN_SLICE_FRAMES
                })
        };
        if !ok {
            self.set_status("Select an audio sample or recording first (Sample editor or F3)");
            return;
        }
        self.open_sample_slice_for_grid();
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
