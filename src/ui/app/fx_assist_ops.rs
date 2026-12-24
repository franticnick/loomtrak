//! `impl App` methods extracted from the monolithic app module.

use super::*;

impl App {
    /// Open the retro FX picker/parameter editor for the pattern cell under the
    /// cursor. Existing effects load into their matching entry; empty cells use
    /// the last effect chosen in the session (default: Set Volume).
    pub fn open_fx_assist(&mut self) {
        self.stop_pattern_preview();
        self.fx_assist_stop_preview();
        let (pat_idx, rows, channels, cell) = {
            let eng = self.lock();
            let pat_idx = self.current_pattern_index(&eng.module);
            let rows = eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64);
            let channels = eng.module.channels.max(1);
            let row = self.cursor_row.min(rows.saturating_sub(1));
            let ch = self.cursor_channel.min(channels - 1);
            let cell = eng
                .module
                .pattern_at(pat_idx)
                .map(|p| p.get(row, ch, eng.module.channels))
                .unwrap_or_default();
            (pat_idx, rows, channels, cell)
        };
        let (def_index, param) = if cell.has_effect() {
            if let Some(idx) = fx_assist::find_def_for(cell.effect, cell.param) {
                (idx, cell.param)
            } else {
                let idx = self
                    .fx_assist_last_def
                    .unwrap_or_else(fx_assist::default_def_index);
                (idx, fx_assist::defs()[idx].default_param)
            }
        } else {
            let idx = self
                .fx_assist_last_def
                .unwrap_or_else(fx_assist::default_def_index);
            (idx, fx_assist::defs()[idx].default_param)
        };
        let def_index = def_index.min(fx_assist::defs().len() - 1);
        self.fx_assist_last_def = Some(def_index);
        let row = self.cursor_row.min(rows.saturating_sub(1));
        let ch = self.cursor_channel.min(channels.saturating_sub(1));
        self.dialog = Some(Dialog::FxAssist(FxAssistState {
            def_index,
            param,
            active_control: 0,
            target_pat: pat_idx,
            target_row: row,
            target_ch: ch,
            grid: None,
        }));
        self.fx_drag = None;
        self.set_status("FX Assist: pick an effect, shape params, Enter inserts");
    }

    /// Open FX Assist for the selected GRID cell (active column, step row).
    pub fn open_grid_fx_assist(&mut self) {
        self.stop_pattern_preview();
        self.fx_assist_stop_preview();
        let info = {
            let eng = self.lock();
            let module = &eng.module;
            let Some(grid_idx) = Self::active_grid_index(module, self.grid_index) else {
                drop(eng);
                self.set_status("Create a GRID instrument first");
                return;
            };
            let grid = &module.grids[grid_idx];
            let total_cols = grid.columns.len();
            if total_cols == 0 {
                drop(eng);
                return;
            }
            let col = self.grid_col.min(total_cols - 1);
            let pat_idx = module.pattern_for_order(
                self.selected_order
                    .min(module.orders.len().saturating_sub(1)),
            );
            let rows = module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64);
            let pages = crate::grid::page_count(rows);
            let page = self.grid_page.min(pages.saturating_sub(1));
            let page_start = page * crate::grid::GRID_STEPS;
            let valid_steps = rows.saturating_sub(page_start).min(crate::grid::GRID_STEPS);
            if valid_steps == 0 {
                drop(eng);
                return;
            }
            let step = self.grid_row.min(valid_steps - 1);
            let row = crate::grid::step_row(page, step);
            let ch = grid.channel_for_column(col);
            if ch >= module.channels {
                drop(eng);
                return;
            }
            let cell = module
                .pattern_at(pat_idx)
                .map(|p| p.get(row, ch, module.channels))
                .unwrap_or_default();
            (grid_idx, pat_idx, page, col, step, row, ch, cell)
        };
        let (grid_idx, pat_idx, page, col, step, row, ch, cell) = info;
        let (def_index, param) = if cell.has_effect() {
            if let Some(idx) = fx_assist::find_def_for(cell.effect, cell.param) {
                (idx, cell.param)
            } else {
                let idx = self
                    .fx_assist_last_def
                    .unwrap_or_else(fx_assist::default_def_index);
                (idx, fx_assist::defs()[idx].default_param)
            }
        } else {
            let idx = self
                .fx_assist_last_def
                .unwrap_or_else(fx_assist::default_def_index);
            (idx, fx_assist::defs()[idx].default_param)
        };
        let def_index = def_index.min(fx_assist::defs().len() - 1);
        self.fx_assist_last_def = Some(def_index);
        self.grid_index = grid_idx;
        self.grid_page = page;
        self.grid_col = col;
        self.grid_row = step;
        let total = {
            let eng = self.lock();
            eng.module
                .grids
                .get(grid_idx)
                .map(|g| g.columns.len())
                .unwrap_or(col + 1)
        };
        self.grid_ensure_col_scroll(col, total);
        if self.grid_palette_popup.is_some() || self.grid_note_picker.is_some() {
            self.stop_preview_if_active();
        }
        self.grid_last_click = None;
        self.grid_palette_popup = None;
        self.grid_note_picker = None;
        self.dialog = Some(Dialog::FxAssist(FxAssistState {
            def_index,
            param,
            active_control: 0,
            target_pat: pat_idx,
            target_row: row,
            target_ch: ch,
            grid: Some(fx_assist::GridFxContext {
                grid: grid_idx,
                page,
                col,
                step,
            }),
        }));
        self.fx_drag = None;
        self.set_status("GRID FX: pick an effect, shape params, Enter inserts");
    }

    /// Write effect/param into the cell captured when FX Assist opened.
    pub(super) fn fx_assist_write_cell(&mut self, effect: u8, param: u8) -> Option<(usize, usize)> {
        let (pat_idx, row, ch) = match self.dialog.as_ref() {
            Some(Dialog::FxAssist(st)) => (st.target_pat, st.target_row, st.target_ch),
            _ => return None,
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels;
        let pat = eng.module.patterns.get(pat_idx)?.clone();
        if row >= pat.rows || ch >= channels {
            return None;
        }
        if let Some(existing) = pat.cells.get(row * channels + ch) {
            if existing.effect == effect && existing.param == param {
                return Some((row, ch));
            }
        }
        self.push_undo_labeled(pat_idx, &pat, "FX Assist");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            if let Some(cell) = p.get_mut(row, ch, channels) {
                cell.effect = effect;
                cell.param = param;
            }
        }
        eng.module.modified = true;
        Some((row, ch))
    }

    /// Build the draft cell FX Assist preview would play: the stored target
    /// cell when it holds a real note, otherwise a synthetic note from the
    /// GRID column root/default sound (or C-4 + selected instrument in Pattern)
    /// so effect-only/empty cells are still audible. Draft effect/param replace
    /// the stored effect without modifying the pattern.
    fn fx_preview_cell(&self) -> Option<(usize, usize, usize, Cell)> {
        let st = match self.dialog.as_ref() {
            Some(Dialog::FxAssist(st)) => st,
            _ => return None,
        };
        let def = &fx_assist::defs()[st.def_index.min(fx_assist::defs().len() - 1)];
        let effect = def.effect;
        let param = st.param;
        let eng = self.lock();
        let module = &eng.module;
        let pat = module.pattern_at(st.target_pat)?;
        if st.target_row >= pat.rows || st.target_ch >= module.channels {
            return None;
        }
        let base = pat.get(st.target_row, st.target_ch, module.channels);
        let fallback_grid_inst = st.grid.and_then(|ctx| {
            module.grids.get(ctx.grid).and_then(|g| {
                let col = ctx.col.min(g.columns.len().saturating_sub(1));
                Some(g.columns.get(col).copied().unwrap_or(1))
            })
        });
        let (note, instrument, volume) = if base.note != 0 && base.note != NOTE_OFF {
            let fallback = fallback_grid_inst
                .unwrap_or_else(|| self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8));
            let ins = if base.instrument != 0 {
                base.instrument
            } else {
                fallback
            };
            (base.note, ins, base.volume)
        } else if let Some(ctx) = st.grid {
            let grid = module.grids.get(ctx.grid)?;
            let col = ctx.col.min(grid.columns.len().saturating_sub(1));
            (
                grid.root_note(col),
                grid.columns.get(col).copied().unwrap_or(1),
                0,
            )
        } else {
            (
                49,
                self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8),
                0,
            )
        };
        Some((
            st.target_pat,
            st.target_row,
            st.target_ch,
            Cell {
                note,
                instrument,
                volume,
                effect,
                param,
                ..Cell::default()
            },
        ))
    }

    pub fn fx_assist_start_preview(&mut self, continuous: bool) {
        let Some((pat, row, ch, cell)) = self.fx_preview_cell() else {
            return;
        };
        {
            let mut eng = self.lock();
            eng.play_fx_preview(pat, row, ch, cell);
        }
        self.fx_assist_preview_active = true;
        self.fx_assist_preview_loop = continuous;
        self.fx_assist_preview_deadline = if continuous {
            None
        } else {
            Some(Instant::now() + Duration::from_millis(1300))
        };
        self.sample_preview_active = false;
        self.preview_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
    }

    /// Stop the FX Assist draft preview (only if it is our preview loop).
    pub fn fx_assist_stop_preview(&mut self) {
        self.fx_assist_preview_active = false;
        self.fx_assist_preview_loop = false;
        self.fx_assist_preview_deadline = None;
        let mut eng = self.lock();
        if eng.fx_preview_active() {
            eng.stop();
        }
    }

    /// TEST / Space: toggle a continuous preview loop of the draft cell.
    pub fn fx_assist_toggle_preview(&mut self) {
        if !matches!(self.dialog, Some(Dialog::FxAssist(_))) {
            return;
        }
        let active = { self.lock().fx_preview_active() };
        if active {
            self.fx_assist_stop_preview();
            self.set_status("FX preview stopped");
        } else {
            self.fx_assist_start_preview(true);
            self.set_status("FX preview playing - Space stops");
        }
    }

    /// Toggle automatic short preview on every effect/parameter change.
    pub fn fx_assist_toggle_auto_preview(&mut self) {
        self.fx_assist_auto_preview = !self.fx_assist_auto_preview;
        if !self.fx_assist_auto_preview
            && self.fx_assist_preview_active
            && !self.fx_assist_preview_loop
        {
            self.fx_assist_stop_preview();
        }
        self.set_status(if self.fx_assist_auto_preview {
            "FX auto-preview ON - changes audition automatically"
        } else {
            "FX auto-preview OFF - press Space/TEST to audition"
        });
    }

    /// Called after any FX Assist effect/parameter change: update a running
    /// preview live, or start a short auto-preview when enabled.
    pub fn fx_assist_refresh_preview(&mut self) {
        if !matches!(self.dialog, Some(Dialog::FxAssist(_))) {
            return;
        }
        let active = { self.lock().fx_preview_active() };
        if active {
            if let Some((_pat, _row, _ch, cell)) = self.fx_preview_cell() {
                let mut eng = self.lock();
                eng.update_fx_preview_cell(cell);
            }
            if !self.fx_assist_preview_loop {
                self.fx_assist_preview_deadline =
                    Some(Instant::now() + Duration::from_millis(1300));
            }
        } else if self.fx_assist_auto_preview {
            self.fx_assist_start_preview(false);
        }
    }

    /// Per-frame housekeeping: stop expired auto previews or previews whose
    /// dialog was closed by another path.
    pub fn update_fx_preview(&mut self) {
        let engine_active = { self.lock().fx_preview_active() };
        if self.fx_assist_preview_active && !engine_active {
            self.fx_assist_preview_active = false;
            self.fx_assist_preview_loop = false;
            self.fx_assist_preview_deadline = None;
        }
        if self.dialog.is_none() && engine_active {
            self.fx_assist_stop_preview();
            return;
        }
        if let Some(deadline) = self.fx_assist_preview_deadline {
            if Instant::now() >= deadline && !self.fx_assist_preview_loop {
                self.fx_assist_stop_preview();
            }
        }
    }

    pub fn fx_assist_apply(&mut self) {
        let Some((effect, param, def_idx, code, grid_ctx)) =
            self.dialog.as_ref().and_then(|d| match d {
                Dialog::FxAssist(st) => Some((
                    st.def().effect,
                    st.param,
                    st.def_index,
                    st.def().code,
                    st.grid,
                )),
                _ => None,
            })
        else {
            return;
        };
        let Some((row, ch)) = self.fx_assist_write_cell(effect, param) else {
            return;
        };
        self.fx_assist_last_def = Some(def_idx);
        self.fx_assist_stop_preview();
        self.dialog = None;
        self.fx_drag = None;
        if let Some(ctx) = grid_ctx {
            if effect == 0 && param == 0 {
                self.set_status(format!(
                    "Cleared GRID FX at col {} step {:02X}",
                    ctx.col + 1,
                    ctx.step
                ));
            } else {
                self.set_status(format!(
                    "Inserted GRID FX {} {:02X} at col {} step {:02X}",
                    code,
                    param,
                    ctx.col + 1,
                    ctx.step
                ));
            }
        } else if effect == 0 && param == 0 {
            self.set_status(format!("Cleared FX at row {row:02X} ch {:02X}", ch + 1));
        } else {
            self.set_status(format!(
                "Inserted FX {} {:02X} at row {:02X} ch {:02X}",
                code,
                param,
                row,
                ch + 1
            ));
        }
    }

    /// Apply to the current row, advance the cursor one row and keep the dialog
    /// open for rapid entry along a pattern column (from GRID: next step on the
    /// active page, following pages if the row wraps).
    pub fn fx_assist_apply_next(&mut self) {
        let Some((effect, param, def_idx, code, active_control, target_pat, grid_ctx)) =
            self.dialog.as_ref().and_then(|d| match d {
                Dialog::FxAssist(st) => Some((
                    st.def().effect,
                    st.param,
                    st.def_index,
                    st.def().code,
                    st.active_control,
                    st.target_pat,
                    st.grid,
                )),
                _ => None,
            })
        else {
            return;
        };
        let Some((row, ch)) = self.fx_assist_write_cell(effect, param) else {
            return;
        };
        self.fx_assist_last_def = Some(def_idx);
        self.fx_assist_stop_preview();
        let rows = {
            let eng = self.lock();
            eng.module
                .pattern_at(target_pat)
                .map(|p| p.rows)
                .unwrap_or(64)
        };
        let (next_row, next_grid) = if let Some(ctx) = grid_ctx {
            let total_rows = rows.max(1);
            let next_row = (row + 1) % total_rows;
            let next_page = next_row / crate::grid::GRID_STEPS;
            let next_step = next_row % crate::grid::GRID_STEPS;
            self.grid_index = ctx.grid;
            self.grid_page = next_page;
            self.grid_row = next_step;
            self.grid_col = ctx.col;
            let total_cols = {
                let eng = self.lock();
                eng.module
                    .grids
                    .get(ctx.grid)
                    .map(|g| g.columns.len())
                    .unwrap_or(ctx.col + 1)
            };
            self.grid_ensure_col_scroll(ctx.col, total_cols);
            (
                next_row,
                Some(fx_assist::GridFxContext {
                    grid: ctx.grid,
                    page: next_page,
                    col: ctx.col,
                    step: next_step,
                }),
            )
        } else {
            let next_row = (row + self.edit_step.max(1)) % rows.max(1);
            self.cursor_channel = ch;
            self.cursor_row = row;
            self.cursor_row = next_row;
            self.ensure_cursor_visible();
            (next_row, None)
        };
        let (new_def, new_param) = {
            let eng = self.lock();
            let cell = eng
                .module
                .pattern_at(target_pat)
                .map(|p| p.get(next_row, ch, eng.module.channels))
                .unwrap_or_default();
            if cell.has_effect() {
                if let Some(idx) = fx_assist::find_def_for(cell.effect, cell.param) {
                    (idx, cell.param)
                } else {
                    (def_idx, param)
                }
            } else {
                (def_idx, param)
            }
        };
        let active_control =
            active_control.min(fx_assist::defs()[new_def].controls.len().saturating_sub(1));
        self.dialog = Some(Dialog::FxAssist(FxAssistState {
            def_index: new_def,
            param: new_param,
            active_control,
            target_pat,
            target_row: next_row,
            target_ch: ch,
            grid: next_grid,
        }));
        self.fx_drag = None;
        if next_grid.is_some() {
            self.set_status(format!(
                "Inserted FX {} {:02X}; next GRID step ready",
                code, param
            ));
        } else {
            self.set_status(format!(
                "Inserted FX {} {:02X}; next row ready",
                code, param
            ));
        }
    }

    pub fn fx_assist_clear(&mut self) {
        self.fx_assist_stop_preview();
        let Some((row, ch)) = self.fx_assist_write_cell(0, 0) else {
            self.dialog = None;
            self.fx_drag = None;
            return;
        };
        self.dialog = None;
        self.fx_drag = None;
        self.set_status(format!("Cleared FX at row {row:02X} ch {:02X}", ch + 1));
    }

    pub fn fx_assist_move_selection(&mut self, delta: i32) {
        let idx = match self.dialog.as_ref() {
            Some(Dialog::FxAssist(st)) => {
                ((st.def_index as i32 + delta).rem_euclid(fx_assist::defs().len() as i32)) as usize
            }
            _ => return,
        };
        self.execute_action(Action::FxAssistSelect(idx));
    }

    pub fn fx_assist_cycle_control(&mut self, dir: i32) {
        if let Some(Dialog::FxAssist(st)) = self.dialog.as_mut() {
            st.cycle_control(dir);
        }
    }

    pub fn fx_assist_adjust_active(&mut self, dir: i32) {
        if let Some(Dialog::FxAssist(st)) = self.dialog.as_mut() {
            let n = st.step_count();
            if n == 0 {
                return;
            }
            let c = st.active_control.min(n - 1);
            let step = st
                .def()
                .controls
                .get(c)
                .map(|x| (x.step as i32).max(1))
                .unwrap_or(1);
            st.step_control(c, dir * step);
        }
        self.fx_assist_refresh_preview();
    }

    pub fn fx_assist_set_active_fraction(&mut self, quarter: u8) {
        if let Some(Dialog::FxAssist(st)) = self.dialog.as_mut() {
            let n = st.step_count();
            if n == 0 {
                return;
            }
            let c = st.active_control.min(n - 1);
            let max = st.def().controls[c].field.max();
            let q = quarter.min(4) as u16;
            let value = ((max as u16 * q + 2) / 4) as u8;
            st.set_control(c, value);
        }
        self.fx_assist_refresh_preview();
    }
}
