//! `impl App` methods extracted from the monolithic app module.

use super::*;

impl App {
    /// Open the retro FX picker/parameter editor for the pattern cell under the
    /// cursor. Existing effects load into their matching entry; empty cells use
    /// the last effect chosen in the session (default: Set Volume).
    pub fn open_fx_assist(&mut self) {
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
        }));
        self.fx_drag = None;
        self.set_status("FX Assist: pick an effect, shape params, Enter inserts");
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

    pub fn fx_assist_apply(&mut self) {
        let Some((effect, param, def_idx, code)) = self.dialog.as_ref().and_then(|d| match d {
            Dialog::FxAssist(st) => Some((st.def().effect, st.param, st.def_index, st.def().code)),
            _ => None,
        }) else {
            return;
        };
        let Some((row, ch)) = self.fx_assist_write_cell(effect, param) else {
            return;
        };
        self.fx_assist_last_def = Some(def_idx);
        self.dialog = None;
        self.fx_drag = None;
        if effect == 0 && param == 0 {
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
    /// open for rapid entry along a pattern column.
    pub fn fx_assist_apply_next(&mut self) {
        let Some((effect, param, def_idx, code, active_control)) =
            self.dialog.as_ref().and_then(|d| match d {
                Dialog::FxAssist(st) => Some((
                    st.def().effect,
                    st.param,
                    st.def_index,
                    st.def().code,
                    st.active_control,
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
        self.cursor_channel = ch;
        self.cursor_row = row;
        let (pat_idx, rows) = {
            let eng = self.lock();
            let pat_idx = self.current_pattern_index(&eng.module);
            let rows = eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64);
            (pat_idx, rows)
        };
        let next_row = (row + self.edit_step.max(1)) % rows.max(1);
        self.cursor_row = next_row;
        self.ensure_cursor_visible();
        let (new_def, new_param) = {
            let eng = self.lock();
            let cell = eng
                .module
                .pattern_at(pat_idx)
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
            target_pat: pat_idx,
            target_row: next_row,
            target_ch: ch,
        }));
        self.fx_drag = None;
        self.set_status(format!(
            "Inserted FX {} {:02X}; next row ready",
            code, param
        ));
    }

    pub fn fx_assist_clear(&mut self) {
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
    }
}
