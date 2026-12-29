//! GRID area transforms, root notes, velocity, generator, and preview.

use super::*;

impl App {
    /// Clamp the current GRID selection/cursor to a page-local target area.
    /// Selection wins when present; otherwise the fallback is either the
    /// current column across the whole page or a single cursor cell.
    pub(super) fn grid_area_target(
        module: &Module,
        grid_index: usize,
        selected_order: usize,
        pattern_edit: Option<usize>,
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
        let (pat_idx, rows) = Self::grid_pattern_info(module, selected_order, pattern_edit);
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
    pub fn grid_apply_root_note(&mut self, note: u8) -> Option<u8> {
        if !self.grid_note_latch {
            return None;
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
                .and_then(|idx| {
                    eng.module
                        .grids
                        .get(idx)
                        .map(|g| eng.module.grid_snap_note(g, note))
                })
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
                Some(applied)
            }
            Err(msg) => {
                self.set_status(msg);
                None
            }
        }
    }

    /// Write a real note into the cursor GRID step (turning it on if needed).
    /// Returns the snapped note written, or `None` when there is no valid
    /// GRID/step target.
    pub fn grid_set_step_note(&mut self, note: u8) -> Option<u8> {
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).and_then(|grid_idx| {
                let total_cols = eng.module.grids[grid_idx].columns.len();
                if total_cols == 0 {
                    return None;
                }
                let (pat_idx, rows) =
                    Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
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
                let snapped = eng.module.grid_snap_note(&eng.module.grids[grid_idx], note);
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
            return None;
        };
        self.grid_col = col;
        self.grid_row = row;
        let (before, changed) = {
            let mut eng = self.lock();
            let before = eng.module.patterns.get(pat_idx).cloned();
            let wrote = crate::grid::set_step_note_with_instrument_vel(
                &mut eng.module,
                grid_idx,
                pat_idx,
                col,
                page,
                row,
                note,
                paint,
                self.grid_paint_velocity,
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
        Some(note)
    }

    /// Context-aware velocity stepper (the `V8` -/+ buttons): when the cursor
    /// cell has a note (or a selected block contains lit steps), adjust that
    /// step/selection's velocity; on an empty step adjust the paint velocity
    /// written into new steps.
    pub fn grid_velocity_stepper(&mut self, delta: i32) {
        let has_lit_target = {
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
            .is_some_and(|t| {
                let mut lit = false;
                for col in t.col0..=t.col1 {
                    for step in t.step0..=t.step1 {
                        if crate::grid::read_step(&eng.module, t.grid, t.pat_idx, col, t.page, step)
                        {
                            lit = true;
                            break;
                        }
                    }
                    if lit {
                        break;
                    }
                }
                lit
            })
        };
        if has_lit_target {
            self.grid_adjust_velocity(delta);
        } else {
            self.grid_step_paint_velocity(delta);
        }
    }

    /// Change the velocity level (1..=8) used when painting new GRID steps.
    pub fn grid_step_paint_velocity(&mut self, delta: i32) {
        let next = (self.grid_paint_velocity as i32 + delta).clamp(1, 8) as u8;
        if next == self.grid_paint_velocity {
            self.set_status(format!("GRID paint velocity already {}/8", next));
        } else {
            self.grid_paint_velocity = next;
            self.set_status(format!("GRID paint velocity {}/8 for new steps", next));
        }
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

    pub(super) fn grid_area_edit(
        &mut self,
        label: &'static str,
        op: impl FnOnce(&mut Module, &GridAreaTarget) -> usize,
    ) -> Option<(GridAreaTarget, usize)> {
        let eng = self.lock();
        let target = Self::grid_area_target(
            &eng.module,
            self.grid_index,
            self.selected_order,
            self.pattern_edit,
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
                self.pattern_edit,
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
                self.pattern_edit,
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
    /// not play). In the multi-page Loom3 STEP overview this plays all pages
    /// sequentially; page headers use [`Self::play_grid_preview_page`] to loop
    /// just one selected page.
    pub fn play_grid_preview(&mut self) {
        self.play_grid_preview_inner(false);
    }

    /// Preview just `page` (used by multi-page page headers and page switches
    /// while a GRID preview is active).
    pub fn play_grid_preview_page(&mut self, page: usize) {
        let pages = {
            let eng = self.lock();
            let (_, rows) =
                Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
            crate::grid::page_count(rows)
        };
        self.grid_page = page.min(pages.saturating_sub(1));
        self.play_grid_preview_inner(true);
    }

    fn play_grid_preview_inner(&mut self, page_only: bool) {
        self.stop_preview_if_active();
        self.clear_live_record_state();
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).map(|grid_idx| {
                let grid = &eng.module.grids[grid_idx];
                let (pat_idx, rows) =
                    Self::grid_pattern_info(&eng.module, self.selected_order, self.pattern_edit);
                let pages = crate::grid::page_count(rows);
                let page = self.grid_page.min(pages.saturating_sub(1));
                let multipage = !page_only && self.grid_multipage_step_active(&eng.module);
                let (start, end) = if multipage {
                    // STEP multi-page overview plays page columns one after
                    // another (the whole pattern rows).
                    (0, rows)
                } else {
                    let start = page * crate::grid::GRID_STEPS;
                    (start, (start + crate::grid::GRID_STEPS).min(rows))
                };
                (
                    pat_idx,
                    pages,
                    page,
                    start,
                    end,
                    multipage,
                    grid.base_channel,
                    grid.end_channel(),
                    grid.name.clone(),
                )
            })
        };
        let Some((pat_idx, pages, page, start, end, multipage, base, end_ch, name)) = info else {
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
        if multipage {
            self.set_status(format!(
                "GRID '{}' preview: all {} pages (rows {:02X}-{:02X}), CH{:02}-CH{:02} only",
                name,
                pages,
                start,
                end - 1,
                base + 1,
                end_ch
            ));
        } else {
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
}

/// Clamped GRID edit target used by the rhythm tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GridAreaTarget {
    pub(super) grid: usize,
    pub(super) pat_idx: usize,
    pub(super) rows: usize,
    pub(super) page: usize,
    pub(super) valid_steps: usize,
    pub(super) total_cols: usize,
    pub(super) col0: usize,
    pub(super) col1: usize,
    pub(super) step0: usize,
    pub(super) step1: usize,
}

impl GridAreaTarget {
    pub(super) fn cols(&self) -> usize {
        self.col1.saturating_sub(self.col0) + 1
    }

    pub(super) fn steps(&self) -> usize {
        self.step1.saturating_sub(self.step0) + 1
    }
}
