//! GRID editor, note picker, and palette popup mouse handlers.

use super::*;

impl App {
    /// Map a screen coordinate to a visible GRID `(column, step, page)` cell.
    /// In the multi-page Loom3 STEP overview each visual page column resolves
    /// to the same grid column with a different page index.
    pub(super) fn grid_cell_at(&self, x: i32, y: i32) -> Option<(usize, usize, usize)> {
        let eng = self.lock();
        let grid = eng.module.grids.get(
            self.grid_index
                .min(eng.module.grids.len().saturating_sub(1)),
        )?;
        let total_cols = grid.columns.len();
        if total_cols == 0 {
            return None;
        }
        let rows_h = crate::grid::GRID_STEPS as i32 * GRID_ROW_H;
        if y < GRID_ROWS_Y || y >= GRID_ROWS_Y + rows_h {
            return None;
        }
        let step = ((y - GRID_ROWS_Y) / GRID_ROW_H) as usize;
        let (_, rows) =
            Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
        let pages = crate::grid::page_count(rows).max(1);
        let page = self.grid_page.min(pages - 1);
        if self.grid_multipage_step_active(&eng.module) {
            if x < GRID_COL_X {
                return None;
            }
            let rel = x - GRID_COL_X;
            let vis = (rel / GRID_MP_COL_PITCH) as usize;
            let in_col = rel % GRID_MP_COL_PITCH < GRID_MP_COL_W;
            let (base, count) = crate::ui::layout::grid_mp_page_window(page, pages);
            if !in_col || vis >= count {
                return None;
            }
            return Some((0, step, base + vis));
        }
        let visible_cols = total_cols.min(crate::grid::GRID_VISIBLE_COLS);
        if x < GRID_COL_X || x >= GRID_COL_X + visible_cols as i32 * GRID_COL_PITCH {
            return None;
        }
        let vis = ((x - GRID_COL_X) / GRID_COL_PITCH) as usize;
        let scroll = self
            .grid_col_scroll
            .min(total_cols.saturating_sub(crate::grid::GRID_VISIBLE_COLS));
        let col = (scroll + vis).min(total_cols - 1);
        Some((col, step, page))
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
                        let mask = eng.module.scale_mask_at(grid.scale_idx());
                        let notes = scale_notes_in_two_octaves_mask(
                            grid.scale_root_pc(),
                            mask,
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
    pub(super) fn handle_grid_palette_popup_mouse(
        &mut self,
        x: i32,
        y: i32,
        clicked: bool,
    ) -> bool {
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
        let off_index = entries.len();
        let pick = grid_palette_popup_hit(popup.x, popup.y, entries.len() + 1, x, y);
        if pick == Some(off_index) {
            self.grid_close_palette_popup();
            self.grid_choose_palette_off();
        } else if let Some(ins) = pick.and_then(|i| entries.get(i).copied()) {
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
            self.grid_acid_knob_drag = None;
            self.grid_acid_note_drag = None;
            self.grid_acid_lock_before = None;
            return false;
        }
        let acid_active = {
            let eng = self.lock();
            self.grid_acid_view_active(&eng.module)
        };
        if acid_active {
            return self.handle_grid_acid_mouse(x, y, down, clicked, released);
        }
        if self.grid_drag_active {
            if down {
                if let Some((col, row, hit_page)) = self.grid_cell_at(x, y) {
                    // Block selection is page-local; dragging across page
                    // columns keeps the original page selection.
                    if hit_page == self.grid_page {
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
                if let Some((col, row, hit_page)) = self.grid_cell_at(x, y) {
                    self.grid_page = hit_page;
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
        let Some((col, row, hit_page)) = self.grid_cell_at(x, y) else {
            return false;
        };
        let page_changed = hit_page != self.grid_page;
        self.grid_page = hit_page;
        if page_changed {
            self.grid_last_click = None;
        }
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
                Some(sel) if !page_changed => (sel.anchor_col, sel.anchor_row),
                _ => (col, row),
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
        let double = self.grid_last_click.is_some_and(|(c, r, p, t)| {
            c == col
                && r == row
                && p == hit_page
                && now.duration_since(t) <= Duration::from_millis(400)
        });
        if double {
            self.grid_last_click = None;
            self.grid_clear_step_at(col, row);
        } else {
            self.grid_last_click = Some((col, row, hit_page, now));
            self.grid_begin_paint_drag(col, row);
        }
        true
    }

    /// Mouse handling for the horizontal 16-step `LOOM3 ACID` GRID view:
    /// vertical drag on inline rotary knobs and NOTE cells, drag-painting on
    /// the `CUT`/`RES` lock bar lane; single clicks on buttons fall through to
    /// normal hotspot dispatch.
    fn handle_grid_acid_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) -> bool {
        if let Some((idx, start_y, start_val, before)) = self.grid_acid_knob_drag.take() {
            if down {
                if let Some(&param) = crate::ui::app::grid_ops::ACID_GRID_KNOBS.get(idx) {
                    let delta = ((start_y - y) as f32 * (100.0 / 110.0)).round() as i32;
                    let next = (start_val + delta).clamp(0, 100);
                    self.grid_acid_apply_param(param, next);
                    self.set_status(format!(
                        "LOOM3 {}: {}%",
                        crate::ui::app::grid_ops::ACID_GRID_KNOB_LABELS[idx],
                        next
                    ));
                }
                self.grid_acid_knob_drag = Some((idx, start_y, start_val, before));
                return true;
            }
            if let Some(before) = before {
                let changed = {
                    let eng = self.lock();
                    Self::active_grid_index(&eng.module, self.grid_index).is_some_and(|gi| {
                        self.grid_acid_column(&eng.module).is_some_and(|col| {
                            let ins = eng.module.grids[gi].columns[col];
                            let after_p = crate::grid::acid_instrument_patch(&eng.module, ins)
                                .map(|(_, p)| p);
                            let before_p =
                                crate::grid::acid_instrument_patch(&before, ins).map(|(_, p)| p);
                            after_p != before_p
                        })
                    })
                };
                if changed {
                    self.record_module_undo_labeled(before, "LOOM3 knob");
                }
            }
            return released;
        }

        if let Some((step, start_y, start_note, before)) = self.grid_acid_note_drag.take() {
            if down {
                let delta = (start_y - y) / 6;
                let target = (start_note as i32 + delta).clamp(1, 96) as u8;
                let _ = self.grid_acid_set_note(step, target, false);
                self.grid_acid_note_drag = Some((step, start_y, start_note, before));
                return true;
            }
            if let Some(before) = before {
                let pat_idx = self.current_pattern_index(&self.lock().module);
                let changed = self
                    .lock()
                    .module
                    .patterns
                    .get(pat_idx)
                    .is_some_and(|p| p != &before);
                if changed {
                    self.push_undo_labeled(pat_idx, &before, "acid note");
                }
            }
            return released;
        }

        if let Some((pat_idx, before)) = self.grid_acid_lock_before.take() {
            if down {
                if let Some(step) = acid_step_at_x(x) {
                    let rel = (ACID_LOCK_Y + ACID_LOCK_H - 3 - y).clamp(0, ACID_LOCK_H - 14);
                    let val = ((rel * 100) / (ACID_LOCK_H - 14)).clamp(0, 100) as u8;
                    self.grid_acid_set_lock(step, Some(val), false);
                }
                self.grid_acid_lock_before = Some((pat_idx, before));
                return true;
            }
            let changed = self
                .lock()
                .module
                .patterns
                .get(pat_idx)
                .is_some_and(|p| p != &before);
            if changed {
                self.push_undo_labeled(pat_idx, &before, "acid lock");
            }
            return released;
        }

        if !clicked {
            return false;
        }

        // 1. Live rotary knobs.
        if let Some(idx) = acid_grid_knob_at(x, y) {
            if let Some(&param) = crate::ui::app::grid_ops::ACID_GRID_KNOBS.get(idx) {
                let (before, cur_val) = {
                    let eng = self.lock();
                    let cur_val = Self::active_grid_index(&eng.module, self.grid_index)
                        .and_then(|gi| {
                            let col = self.grid_acid_column(&eng.module)?;
                            let ins = eng.module.grids[gi].columns[col];
                            let (_, patch) = crate::grid::acid_instrument_patch(&eng.module, ins)?;
                            let val = match param {
                                crate::synth::SoundParam::AcidCutoff => patch.cutoff,
                                crate::synth::SoundParam::AcidResonance => patch.resonance,
                                crate::synth::SoundParam::AcidEnvMod => patch.env_mod,
                                crate::synth::SoundParam::AcidDecay => patch.decay,
                                crate::synth::SoundParam::AcidAccent => patch.accent,
                                crate::synth::SoundParam::AcidDrive => patch.drive,
                                _ => 0,
                            };
                            Some(val as i32)
                        })
                        .unwrap_or(0);
                    (eng.module.clone(), cur_val)
                };
                self.grid_acid_knob_drag = Some((idx, y, cur_val, Some(before)));
                return true;
            }
        }

        // 2. NOTE cell vertical drag.
        if (ACID_NOTE_Y..ACID_NOTE_Y + ACID_NOTE_H).contains(&y) {
            if let Some(step) = acid_step_at_x(x) {
                let (pat_idx, before, start_note) = {
                    let eng = self.lock();
                    let pat_idx = self.current_pattern_index(&eng.module);
                    let before = eng.module.patterns.get(pat_idx).cloned();
                    let start_note = Self::active_grid_index(&eng.module, self.grid_index)
                        .and_then(|gi| {
                            let col = self.grid_acid_column(&eng.module)?;
                            let rows = eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64);
                            let page = self.grid_page.min(crate::grid::page_count(rows) - 1);
                            let s = crate::grid::read_acid_step(
                                &eng.module,
                                gi,
                                pat_idx,
                                col,
                                page,
                                step,
                            );
                            Some(if s.gate == crate::grid::AcidGate::Hit {
                                s.note
                            } else {
                                eng.module.grids[gi].root_note(col)
                            })
                        })
                        .unwrap_or(crate::grid::ACID_DEFAULT_NOTE);
                    (pat_idx, before, start_note)
                };
                self.grid_row = step;
                let _ = self.grid_acid_set_note(step, start_note, false);
                let _ = pat_idx;
                self.grid_acid_note_drag = Some((step, y, start_note, before));
                return true;
            }
        }

        // 3. CUT / RES lock bar drag.
        if (ACID_LOCK_Y..ACID_LOCK_Y + ACID_LOCK_H).contains(&y) {
            if let Some(step) = acid_step_at_x(x) {
                let (pat_idx, before) = {
                    let eng = self.lock();
                    let pat_idx = self.current_pattern_index(&eng.module);
                    (pat_idx, eng.module.patterns.get(pat_idx).cloned())
                };
                let rel = (ACID_LOCK_Y + ACID_LOCK_H - 3 - y).clamp(0, ACID_LOCK_H - 14);
                let val = ((rel * 100) / (ACID_LOCK_H - 14)).clamp(0, 100) as u8;
                self.grid_row = step;
                self.grid_acid_set_lock(step, Some(val), false);
                if let Some(before) = before {
                    self.grid_acid_lock_before = Some((pat_idx, before));
                }
                return true;
            }
        }

        false
    }
}
