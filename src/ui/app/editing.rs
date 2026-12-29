//! `impl App` methods extracted from the monolithic app module.

use super::*;

impl App {
    /// Clamped preview playhead for `instrument`/`sample_idx` when a cursor
    /// exists for that sample.
    pub fn preview_cursor_frame(
        &self,
        instrument: u8,
        sample_idx: usize,
        frames: usize,
    ) -> Option<usize> {
        let cursor = self.preview_cursor?;
        if cursor.instrument != instrument || cursor.sample != sample_idx || frames == 0 {
            return None;
        }
        Some(cursor.frame.min(frames - 1))
    }

    fn set_preview_cursor(&mut self, instrument: u8, sample_idx: usize, frame: f64, frames: usize) {
        if frames == 0 {
            self.preview_cursor = None;
            return;
        }
        let frame = if frame.is_finite() {
            frame.round().clamp(0.0, (frames - 1) as f64) as usize
        } else {
            0
        };
        self.preview_cursor = Some(PreviewCursor {
            instrument,
            sample: sample_idx,
            frame,
        });
    }

    /// Move the sample-preview playhead (LMB on the preview waveform). A
    /// running preview seeks live and keeps playing; a paused/stopped preview
    /// only moves the cursor so Space/PLAY starts from there.
    pub fn scrub_preview_to_frame(&mut self, frame: usize) {
        let ins = self.current_instrument_number();
        let sample_idx = self.selected_sample;
        let (frames, voice_active) = {
            let eng = self.lock();
            let frames = eng
                .module
                .instrument(ins)
                .and_then(|i| i.samples.get(sample_idx))
                .map(|s| s.frames())
                .unwrap_or(0);
            (
                frames,
                eng.sid_preview_active() || eng.acid_preview_active(),
            )
        };
        if frames == 0 {
            return;
        }
        let frame = frame.min(frames - 1);
        self.set_preview_cursor(ins, sample_idx, frame as f64, frames);
        let seeking = {
            let mut eng = self.lock();
            eng.seek_preview_frame(ins, sample_idx, frame as f64)
        };
        if seeking {
            self.sample_preview_active = true;
            self.preview_active = false;
            self.preview_note = None;
            self.midi_preview_owned = false;
            self.midi_active_note = None;
            self.set_status(format!("Sample preview at frame {frame} - Space pauses"));
        } else if !voice_active {
            self.sample_preview_active = false;
            self.set_status(format!("Preview playhead at frame {frame} - Space plays"));
        }
    }

    /// Start (or restart) one-shot/looped audition of the currently selected
    /// sample at C-4 from the preview cursor (or frame 0). Used by clicking a
    /// layer row, Space/PLAY, and sample selection browsing.
    pub fn start_sample_preview(&mut self) {
        let ins = self.current_instrument_number();
        let sample_idx = self.selected_sample;
        let frames = {
            let eng = self.lock();
            eng.module
                .instrument(ins)
                .and_then(|i| i.samples.get(sample_idx))
                .map(|s| s.frames())
                .unwrap_or(0)
        };
        let start_frame = self
            .preview_cursor_frame(ins, sample_idx, frames)
            .unwrap_or(0);
        let sid_patch = {
            let eng = self.lock();
            eng.module.instrument(ins).and_then(|i| i.sid)
        };
        if let Some(patch) = sid_patch {
            let started = {
                let mut eng = self.lock();
                eng.stop_preview();
                eng.preview_sid_patch(patch, 49, Some(1.5))
            };
            if started {
                self.sample_preview_active = true;
                self.preview_active = false;
                self.preview_note = None;
                self.midi_preview_owned = false;
                self.midi_active_note = None;
                self.midi_keys_down.clear();
                self.midi_sustained.clear();
                self.set_status("CHIPTUNE/SID preview playing - PLAY/Space stops");
            }
            return;
        }
        let has_sample = {
            let eng = self.lock();
            eng.module
                .instrument(ins)
                .and_then(|i| i.samples.get(sample_idx))
                .map(|s| !s.data.is_empty())
                .unwrap_or(false)
        };
        if !has_sample {
            self.lock().stop_preview();
            self.sample_preview_active = false;
            self.preview_active = false;
            self.preview_note = None;
            self.midi_preview_owned = false;
            self.midi_active_note = None;
            self.set_status("No sample to preview");
            return;
        }
        let started = {
            let mut eng = self.lock();
            eng.stop_preview();
            eng.preview_sample_on_at(ins, sample_idx, 49, start_frame as f64);
            eng.preview_voice_active()
        };
        if started {
            self.set_preview_cursor(ins, sample_idx, start_frame as f64, frames);
            self.sample_preview_active = true;
            self.preview_active = false;
            self.preview_note = None;
            self.midi_preview_owned = false;
            self.midi_active_note = None;
            self.midi_keys_down.clear();
            self.midi_sustained.clear();
            if start_frame > 0 {
                self.set_status(format!(
                    "Sample preview playing from frame {start_frame} - Space pauses"
                ));
            } else {
                self.set_status("Sample preview playing - Space pauses");
            }
        }
    }

    /// Select a sample; when one-shot sample preview is already playing, restart
    /// preview on the newly selected sample so browsing keeps auditioning.
    pub fn select_sample_previewing(&mut self, idx: usize) {
        let was_previewing = self.sample_preview_active;
        self.select_sample(idx);
        if was_previewing {
            self.start_sample_preview();
        }
    }

    fn pattern_menu_scroll_for(selected: usize, total: usize) -> usize {
        let visible = PATTERN_MENU_VISIBLE;
        if total <= visible {
            0
        } else {
            selected
                .saturating_sub(visible / 2)
                .min(total.saturating_sub(visible))
        }
    }

    pub fn close_pattern_menu(&mut self) {
        self.pattern_menu_open = false;
        self.pattern_menu_hover = None;
        self.pattern_menu_marks.clear();
    }

    pub fn pattern_menu_toggle_mark(&mut self, idx: usize) {
        let total = self.lock().module.patterns.len();
        if idx >= total {
            return;
        }
        if let Some(pos) = self.pattern_menu_marks.iter().position(|&m| m == idx) {
            self.pattern_menu_marks.remove(pos);
        } else {
            self.pattern_menu_marks.push(idx);
            self.pattern_menu_marks.sort_unstable();
        }
    }

    /// Add a fresh empty pattern from the picker (same as Orders New: inserts
    /// an order for it and selects it) and open it for editing.
    pub fn pattern_menu_new_pattern(&mut self) {
        let total = self.lock().module.patterns.len();
        if total >= MAX_PATTERNS {
            self.set_status("Pattern limit reached (256)");
            return;
        }
        self.close_pattern_menu();
        if !self.add_new_pattern() {
            return;
        }
        let (new_idx, has_order) = {
            let eng = self.lock();
            let new_idx = eng.module.patterns.len().saturating_sub(1);
            let has_order = eng
                .module
                .orders
                .get(self.selected_order)
                .copied()
                .is_some_and(|p| p as usize == new_idx);
            (new_idx, has_order)
        };
        self.clamp_all();
        self.set_status(format!(
            "Created pattern P{:02X} - editing{}",
            new_idx,
            if has_order { "" } else { " (not in an order)" }
        ));
    }

    /// Clone the currently edited pattern into a new slot ("Make Unique") and
    /// replace the active order entry (or switch `pattern_edit` when detached).
    pub fn clone_current_pattern(&mut self) {
        let (before, new_idx, detached) = {
            let mut eng = self.lock();
            if eng.module.patterns.len() >= MAX_PATTERNS {
                drop(eng);
                self.set_status("Pattern limit reached (256)");
                return;
            }
            let src_idx = self.current_pattern_index(&eng.module);
            let Some(cloned) = eng.module.patterns.get(src_idx).cloned() else {
                return;
            };
            let before = eng.module.clone();
            let new_idx = eng.module.patterns.len();
            eng.module.patterns.push(cloned);
            let detached = self.pattern_edit.is_some();
            if !detached {
                if let Some(slot) = eng.module.orders.get_mut(self.selected_order) {
                    *slot = new_idx as u16;
                }
            }
            eng.module.modified = true;
            (before, new_idx, detached)
        };
        self.record_module_undo_labeled(before, "clone pattern");
        if detached {
            self.pattern_edit = Some(new_idx);
        }
        self.clamp_all();
        self.set_status(format!(
            "Cloned to unique pattern P{:02X}{}",
            new_idx,
            if detached {
                " (detached)"
            } else {
                " in current order"
            }
        ));
    }

    /// Jump straight to the Instrument editor for the instrument under the
    /// cursor in Pattern or GRID (`Ctrl+Enter`).
    pub fn jump_to_cursor_instrument(&mut self) {
        let ins = match self.screen {
            Screen::Pattern => {
                let eng = self.lock();
                let pat_idx = self.current_pattern_index(&eng.module);
                let cell = eng
                    .module
                    .pattern_at(pat_idx)
                    .map(|p| p.get(self.cursor_row, self.cursor_channel, eng.module.channels))
                    .unwrap_or_default();
                if cell.instrument > 0 {
                    Some(cell.instrument)
                } else {
                    None
                }
            }
            Screen::Grid => {
                let eng = self.lock();
                Self::active_grid_index(&eng.module, self.grid_index)
                    .and_then(|gi| eng.module.grids[gi].columns.get(self.grid_col).copied())
            }
            _ => None,
        };
        let Some(ins) = ins.filter(|&i| i >= 1 && i as usize <= MAX_INSTRUMENTS) else {
            self.set_status("No instrument under cursor");
            return;
        };
        let back = match self.screen {
            Screen::Grid => "F4 returns to GRID",
            _ => "F2 returns to Pattern",
        };
        self.selected_instrument = ins;
        self.selected_sample = 0;
        self.execute_action(Action::Tab(Screen::Instrument));
        self.set_status(format!("Editing instrument {:02X} ({back})", ins));
    }

    /// Delete the marked patterns (or the highlighted pattern when none are
    /// marked). Order slots whose primary pattern is deleted are removed and
    /// arranger lane overrides that borrowed a deleted pattern fall back to
    /// Primary; everything is undoable as one step.
    pub fn pattern_menu_delete(&mut self) {
        let targets = if self.pattern_menu_marks.is_empty() {
            self.pattern_menu_hover.into_iter().collect::<Vec<_>>()
        } else {
            self.pattern_menu_marks.clone()
        };
        if targets.is_empty() {
            self.set_status("Select a pattern to delete");
            return;
        }
        if self.lock().playing {
            self.execute_action(Action::Stop);
        }
        self.stop_preview_if_active();
        let old_hover = self.pattern_menu_hover;
        let old_selected_order = self.selected_order;
        let old_current = {
            let eng = self.lock();
            self.current_pattern_index(&eng.module)
        };
        let applied = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            match eng.module.delete_patterns(&targets) {
                Ok(res) => {
                    eng.stop();
                    Some((before, res))
                }
                Err(msg) => {
                    drop(eng);
                    self.set_status(msg);
                    None
                }
            }
        };
        let Some((before, res)) = applied else {
            return;
        };
        self.record_module_undo_labeled(before, "delete patterns");
        if let Some(p) = self.pattern_edit {
            self.pattern_edit = res.pattern_map.get(p).copied().flatten();
        }
        let (orders_len, new_total) = {
            let eng = self.lock();
            let module = &eng.module;
            (module.orders.len(), module.patterns.len())
        };
        self.selected_order = res
            .order_map
            .get(old_selected_order)
            .copied()
            .flatten()
            .unwrap_or_else(|| old_selected_order.min(orders_len.saturating_sub(1)));
        let new_current = {
            let eng = self.lock();
            self.current_pattern_index(&eng.module)
        };
        if new_current != old_current {
            self.clear_pattern_selection();
        }
        self.clear_live_record_state();
        self.preview_active = false;
        self.sample_preview_active = false;
        self.pattern_preview_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
        self.pattern_menu_marks.clear();
        let new_hover = old_hover
            .and_then(|h| res.pattern_map.get(h).copied().flatten())
            .or_else(|| Some(new_current.min(new_total.saturating_sub(1))));
        self.pattern_menu_hover = new_hover;
        self.pattern_menu_scroll = Self::pattern_menu_scroll_for(new_hover.unwrap_or(0), new_total);
        self.clamp_all();
        let names = res
            .deleted
            .iter()
            .map(|&idx| format!("P{:02X}", idx))
            .collect::<Vec<_>>()
            .join(", ");
        let mut msg = format!(
            "Deleted {} pattern{}: {}",
            res.deleted.len(),
            if res.deleted.len() == 1 { "" } else { "s" },
            names
        );
        if !res.removed_orders.is_empty() {
            let n = res.removed_orders.len();
            msg.push_str(&format!(
                " (removed {} order{})",
                n,
                if n == 1 { "" } else { "s" }
            ));
        }
        self.set_status(msg);
    }

    pub fn toggle_pattern_menu(&mut self) {
        if self.screen != Screen::Pattern {
            return;
        }
        if self.pattern_menu_open {
            self.close_pattern_menu();
            return;
        }
        let (total, current) = {
            let eng = self.lock();
            (
                eng.module.patterns.len(),
                self.current_pattern_index(&eng.module),
            )
        };
        if total == 0 {
            self.set_status("No patterns in this module");
            return;
        }
        let idx = current.min(total - 1);
        self.pattern_menu_marks.clear();
        self.pattern_menu_open = true;
        self.pattern_menu_hover = Some(idx);
        self.pattern_menu_scroll = Self::pattern_menu_scroll_for(idx, total);
        self.set_status("Picker: Enter select, Space/Shift+click mark, Del delete, Esc");
    }

    pub fn pattern_menu_move(&mut self, delta: i32) {
        let (total, current) = {
            let eng = self.lock();
            let current = self
                .pattern_menu_hover
                .unwrap_or_else(|| self.current_pattern_index(&eng.module));
            (eng.module.patterns.len(), current)
        };
        if total == 0 {
            self.close_pattern_menu();
            return;
        }
        let next = (current as i32 + delta).clamp(0, total as i32 - 1) as usize;
        self.pattern_menu_hover = Some(next);
        self.pattern_menu_scroll = Self::pattern_menu_scroll_for(next, total);
    }

    pub fn pattern_menu_jump(&mut self, idx: usize) {
        let total = self.lock().module.patterns.len();
        if total == 0 {
            self.close_pattern_menu();
            return;
        }
        let idx = idx.min(total - 1);
        self.pattern_menu_hover = Some(idx);
        self.pattern_menu_scroll = Self::pattern_menu_scroll_for(idx, total);
    }

    pub fn pattern_menu_select_hover(&mut self) {
        if let Some(idx) = self.pattern_menu_hover {
            self.select_pattern_for_edit(idx);
        } else {
            self.close_pattern_menu();
        }
    }

    /// Pick a pattern for editing from the header pattern menu. If an order
    /// uses it, that order is selected; otherwise the pattern is edited
    /// directly via `pattern_edit` (and F6 plays it).
    pub fn select_pattern_for_edit(&mut self, idx: usize) {
        let info = {
            let eng = self.lock();
            let module = &eng.module;
            if idx >= module.patterns.len() {
                None
            } else {
                let selected = self
                    .selected_order
                    .min(module.orders.len().saturating_sub(1));
                let used_order = module
                    .orders
                    .get(selected)
                    .copied()
                    .is_some_and(|p| p as usize == idx)
                    .then_some(selected)
                    .or_else(|| module.orders.iter().position(|&p| p as usize == idx));
                Some(used_order)
            }
        };
        let Some(used_order) = info else {
            self.close_pattern_menu();
            self.set_status("That pattern does not exist");
            return;
        };
        self.close_pattern_menu();
        if let Some(slot) = used_order {
            self.pattern_edit = None;
            self.select_order(slot);
            self.set_status(format!("Editing pattern P{:02X} (order {:02X})", idx, slot));
        } else {
            self.pattern_edit = Some(idx);
            self.set_status(format!(
                "Editing pattern P{:02X} (not used by an order - F6 plays it)",
                idx
            ));
        }
        self.clamp_all();
    }

    /// Click a sidebar instrument row: single click selects and previews the
    /// instrument; a second click within 400 ms opens the rename prompt
    /// directly from the INSTRUMENTS list (works from every screen).
    pub fn click_instrument_row(&mut self, idx: usize) {
        let n = (idx.min(MAX_INSTRUMENTS - 1) + 1) as u8;
        let now = Instant::now();
        let double = self
            .last_instrument_click
            .take()
            .is_some_and(|(i, t)| i == idx && now.duration_since(t) <= Duration::from_millis(400));
        self.selected_group = None;
        if double {
            self.select_instrument(n);
            self.open_instrument_sound_editor();
            return;
        }
        self.last_instrument_click = Some((idx, now));
        self.select_instrument(n);
        self.preview_current_instrument();
    }

    /// Select and audition the current instrument's C-4 mapped sample (or its
    /// first non-empty sample). Used by clicking a sidebar instrument or sample.
    pub fn preview_current_instrument(&mut self) {
        let ins = self.current_instrument_number();
        let has_sid = {
            let eng = self.lock();
            eng.module.instrument(ins).is_some_and(|i| i.sid.is_some())
        };
        if has_sid {
            self.start_sample_preview();
            return;
        }
        let sample_idx = {
            let eng = self.lock();
            eng.module.instrument(ins).and_then(|ins_data| {
                let nonempty = |s: usize| {
                    ins_data
                        .samples
                        .get(s)
                        .is_some_and(|smp| !smp.data.is_empty())
                };
                ins_data
                    .sample_for_note(49)
                    .filter(|&s| nonempty(s))
                    .or_else(|| nonempty(self.selected_sample).then_some(self.selected_sample))
                    .or_else(|| ins_data.samples.iter().position(|smp| !smp.data.is_empty()))
            })
        };
        if let Some(idx) = sample_idx {
            self.select_sample(idx);
            self.start_sample_preview();
        } else {
            self.lock().stop_preview();
            self.sample_preview_active = false;
            self.preview_active = false;
            self.preview_note = None;
            self.midi_preview_owned = false;
            self.midi_active_note = None;
            self.set_status("No sample to preview");
        }
    }

    /// Toggle one-shot/looped audition of the currently selected sample at
    /// C-4 (used by the F3 sample preview PLAY button, waveform click and
    /// Space on F3/F4). The live playhead reads the engine preview position.
    pub fn toggle_sample_preview(&mut self) {
        let ins = self.current_instrument_number();
        let sample_idx = self.selected_sample;
        let (active_pos, voice_active, frames) = {
            let eng = self.lock();
            let frames = eng
                .module
                .instrument(ins)
                .and_then(|i| i.samples.get(sample_idx))
                .map(|s| s.frames())
                .unwrap_or(0);
            (
                eng.preview_sample_pos(ins, sample_idx),
                eng.sid_preview_active() || eng.acid_preview_active(),
                frames,
            )
        };
        if let Some(pos) = active_pos {
            // Pause: keep the needle where the preview stopped so Space/PLAY
            // resumes from the same frame.
            self.set_preview_cursor(ins, sample_idx, pos, frames);
            let frame = self
                .preview_cursor_frame(ins, sample_idx, frames)
                .unwrap_or(0);
            self.lock().stop_preview();
            self.sample_preview_active = false;
            self.preview_active = false;
            self.preview_note = None;
            self.midi_preview_owned = false;
            self.midi_active_note = None;
            self.set_status(format!(
                "Sample preview paused at frame {frame} - Space plays"
            ));
            return;
        }
        if voice_active {
            self.lock().stop_preview();
            self.sample_preview_active = false;
            self.preview_active = false;
            self.preview_note = None;
            self.midi_preview_owned = false;
            self.midi_active_note = None;
            self.set_status("Sample preview stopped");
            return;
        }
        self.start_sample_preview();
    }

    /// Per-frame housekeeping for click audition: when the engine's short
    /// preview timer has stopped the preview (or another action replaced the
    /// engine state), clear the UI flag and refresh the status line.
    pub fn update_pattern_preview(&mut self) {
        if self.pattern_preview_active && !self.lock().row_preview_active() {
            self.pattern_preview_active = false;
            if self
                .status_message()
                .is_some_and(|s| s.starts_with("Preview "))
            {
                self.status = None;
            }
        }
    }

    /// Stop a pattern-cell click audition if one is running.
    pub fn stop_pattern_preview(&mut self) {
        let active = { self.lock().row_preview_active() };
        if active {
            self.lock().stop_preview();
        }
        self.pattern_preview_active = false;
    }

    /// Click-audition one pattern cell through the normal channel pipeline so
    /// its volume column, effect/param, instrument envelopes and auto-vibrato
    /// all apply. Only available while transport is stopped or paused (or
    /// while replacing another click preview); active playback is never
    /// interrupted. The preview holds the row and stops itself after
    /// [`crate::engine::ROW_PREVIEW_SECONDS`].
    ///
    /// While paused, choosing a cell also moves the paused transport to that
    /// row so Space/PAUSE resumes from there (the preview's row is where the
    /// song continues, instead of the row that was paused).
    pub fn preview_pattern_cell(&mut self, pat_idx: usize, row: usize, ch: usize) {
        let (was_row_preview, can_preview) = {
            let eng = self.lock();
            let row_preview = eng.row_preview_active();
            (row_preview, !eng.playing || eng.paused || row_preview)
        };
        if !can_preview {
            return;
        }
        // Finish any paused audition first so the seek applies to the saved
        // paused transport.
        let retargeted = {
            let mut eng = self.lock();
            eng.retarget_paused_row(pat_idx, row)
        };
        let fallback = self.current_instrument_number();
        let started = {
            let mut eng = self.lock();
            eng.play_row_preview(pat_idx, row, ch, fallback)
        };
        if let Some(cell) = started {
            self.pattern_preview_active = true;
            self.preview_active = false;
            self.sample_preview_active = false;
            self.preview_note = None;
            self.midi_preview_owned = false;
            self.midi_active_note = None;
            self.midi_keys_down.clear();
            self.midi_sustained.clear();
            let fx = if cell.has_effect() {
                let label = cell.effect_label();
                format!(" + FX {}{}{}", label[0], label[1], label[2])
            } else {
                String::new()
            };
            self.set_status(format!(
                "Preview {} CH{:02} I{:02X}{} - stops automatically",
                note_to_string(cell.note),
                ch + 1,
                cell.instrument,
                fx
            ));
        } else {
            if was_row_preview {
                self.stop_pattern_preview();
            }
            if retargeted {
                self.set_status(format!("Paused at row {:02X} - Space resumes there", row));
            }
        }
    }

    /// Preview the pattern cell under the cursor through the same one-shot
    /// pipeline as a mouse click (used while moving the cursor with arrows).
    pub fn preview_cursor_pattern_cell(&mut self) {
        let pat_idx = {
            let eng = self.lock();
            self.current_pattern_index(&eng.module)
        };
        self.preview_pattern_cell(pat_idx, self.cursor_row, self.cursor_channel);
    }

    /// While paused, move the paused transport to `row` of the pattern on
    /// screen so the next Space/PAUSE starts there. Used by selection clicks
    /// that do not audition a cell (e.g. the row-number gutter).
    pub fn retarget_paused_resume_row(&mut self, row: usize) {
        let pat_idx = {
            let eng = self.lock();
            self.current_pattern_index(&eng.module)
        };
        let moved = {
            let mut eng = self.lock();
            eng.retarget_paused_row(pat_idx, row)
        };
        if moved {
            self.pattern_preview_active = false;
            self.set_status(format!("Paused at row {:02X} - Space resumes there", row));
        }
    }

    pub fn begin_pattern_selection(&mut self) {
        if self.pattern_sel.is_none() {
            self.pattern_sel = Some(PatternSelection {
                anchor_row: self.cursor_row,
                anchor_ch: self.cursor_channel,
                row: self.cursor_row,
                ch: self.cursor_channel,
            });
        }
    }

    pub fn update_pattern_selection(&mut self) {
        if let Some(sel) = self.pattern_sel.as_mut() {
            sel.row = self.cursor_row;
            sel.ch = self.cursor_channel;
        }
    }

    /// Clear all cells in the current rectangular selection (single undo step).
    pub fn pattern_clear_selection(&mut self) -> bool {
        let Some(sel) = self.pattern_sel else {
            return false;
        };
        let (r0, r1, c0, c1) = sel.bounds();
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let pat_idx = self.current_pattern_index(&eng.module);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return false;
        };
        let channels = eng.module.channels.max(1);
        let r1 = r1.min(pat.rows.saturating_sub(1));
        let c1 = c1.min(channels - 1);
        if r0 > r1 || c0 > c1 {
            return false;
        }
        let mut cleared = 0usize;
        for r in r0..=r1 {
            for c in c0..=c1 {
                if !pat.get(r, c, channels).is_empty() {
                    cleared += 1;
                }
            }
        }
        if cleared == 0 {
            drop(eng);
            self.set_status("Selection is already empty");
            return false;
        }
        self.push_undo_labeled(pat_idx, &pat, "clear selection");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            for r in r0..=r1 {
                for c in c0..=c1 {
                    if let Some(cell) = p.get_mut(r, c, channels) {
                        cell.clear();
                    }
                }
            }
        }
        eng.module.modified = true;
        drop(eng);
        self.set_status(format!("Cleared {cleared} cell(s) in selection"));
        true
    }

    /// True while the engine is playing the selection-block loop preview (not
    /// full song/pattern transport, GRID page preview, FX Assist or click
    /// audition loops).
    fn selection_preview_loop_active(&self) -> bool {
        let eng = self.lock();
        eng.playing
            && matches!(eng.mode, crate::engine::PlayMode::Pattern)
            && eng.preview_channels.is_some()
            && eng.loop_rows.is_some()
            && !eng.preview_grid_only
            && !eng.fx_preview_active()
            && !eng.row_preview_active()
    }

    /// Stop the GRID-only page preview when leaving the GRID screen so it
    /// cannot keep looping one page as Pattern/other transport playback.
    pub(crate) fn stop_grid_preview_if_active(&mut self) -> bool {
        let active = {
            let eng = self.lock();
            eng.playing && eng.preview_grid_only
        };
        if !active {
            return false;
        }
        self.execute_action(Action::Stop);
        true
    }

    /// Stop the active selection-block preview loop, if one owns playback.
    fn stop_selection_preview_loop_if_active(&mut self) -> bool {
        if !self.selection_preview_loop_active() {
            return false;
        }
        self.execute_action(Action::Stop);
        true
    }

    /// Clear the pattern block selection (and its Loop? state/drag state).
    /// Stops an active selection preview loop tied to that selection.
    pub fn clear_pattern_block(&mut self) {
        self.pattern_sel = None;
        self.pattern_sel_loop = false;
        self.pattern_drag_active = false;
        self.pattern_drag_moved = false;
        self.pattern_row_drag = false;
        self.stop_selection_preview_loop_if_active();
    }

    pub fn clear_pattern_selection(&mut self) {
        let had_selection = self.pattern_sel.is_some();
        self.clear_pattern_block();
        if had_selection {
            self.set_status("Selection cleared");
        }
    }

    /// Toggle the Loop? checkbox on the selection frame. When checked, F5
    /// plays the selected rows/channels in a loop with only selected channels
    /// audible. Unchecking while that selection loop is playing stops it
    /// immediately so it cannot keep repeating under an unchecked box.
    pub fn toggle_pattern_selection_loop(&mut self) {
        let Some(sel) = self.pattern_sel else {
            self.pattern_sel_loop = false;
            self.set_status("Drag-select a pattern block first");
            return;
        };
        if sel.is_single_cell() {
            self.pattern_sel_loop = false;
            self.set_status("Drag-select a block of 2+ cells to loop-preview");
            return;
        }
        self.pattern_sel_loop = !self.pattern_sel_loop;
        let (r0, r1, c0, c1) = sel.bounds();
        if self.pattern_sel_loop {
            self.set_status(format!(
                "Selection loop ON: F5 plays rows {:02X}-{:02X}, CH{:02}-CH{:02} in loop",
                r0,
                r1,
                c0 + 1,
                c1 + 1
            ));
        } else {
            let stopped = self.stop_selection_preview_loop_if_active();
            self.set_status(if stopped {
                "Selection loop OFF - stopped"
            } else {
                "Selection loop OFF: F5 plays the song"
            });
        }
    }

    /// Loop-preview the selected pattern block, filtering audio to the
    /// selected channel range. Started from the toolbar PLAY SEL button or a
    /// right-click in the pattern grid.
    pub fn play_selection_preview(&mut self) {
        let Some(sel) = self.pattern_sel else {
            self.set_status("Drag-select a pattern block, then right-click or PLAY SEL");
            return;
        };
        self.stop_preview_if_active();
        self.clear_live_record_state();
        let info = {
            let eng = self.lock();
            let pat_idx = self.current_pattern_index(&eng.module);
            let rows = eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(0);
            let channels = eng.module.channels.max(1);
            let (r0, r1, c0, c1) = sel.bounds();
            if rows == 0 {
                None
            } else {
                let r1 = r1.min(rows - 1);
                let c1 = c1.min(channels - 1);
                (r0 <= r1 && c0 <= c1).then_some((pat_idx, r0, r1, c0, c1))
            }
        };
        let Some((pat_idx, r0, r1, c0, c1)) = info else {
            self.set_status("Selection is outside the pattern");
            return;
        };
        {
            let mut eng = self.lock();
            eng.stop();
            eng.play_selection_preview(pat_idx, r0, r1 + 1, c0, c1 + 1);
        }
        // Right-click / PLAY SEL always loops the selected block; arm the
        // frame's Loop? checkbox too so the UI state matches the audio and
        // F5/Space keep looping the same block. A single cell has no frame.
        self.pattern_sel_loop = !sel.is_single_cell();
        if self.pattern_sel_loop {
            self.set_status(format!(
                "Selection preview (loop): rows {:02X}-{:02X}, CH{:02}-CH{:02} - Loop? armed, F8 stops",
                r0,
                r1,
                c0 + 1,
                c1 + 1
            ));
        } else {
            self.set_status(format!(
                "Selection preview (loop): rows {:02X}-{:02X}, CH{:02}-CH{:02} - F8 stops",
                r0,
                r1,
                c0 + 1,
                c1 + 1
            ));
        }
    }

    /// Copy the selected block (or the current cell when nothing is selected)
    /// to the pattern clipboard; if `cut`, clear the source cells.
    pub fn pattern_copy(&mut self, cut: bool) {
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let pat_idx = self.current_pattern_index(&eng.module);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        let channels = eng.module.channels.max(1);
        let (r0, r1, c0, c1) = match self.pattern_sel {
            Some(sel) => {
                let (a, b, c, d) = sel.bounds();
                (
                    a.min(pat.rows.saturating_sub(1)),
                    b.min(pat.rows.saturating_sub(1)),
                    c.min(channels - 1),
                    d.min(channels - 1),
                )
            }
            None => (
                self.cursor_row.min(pat.rows.saturating_sub(1)),
                self.cursor_row.min(pat.rows.saturating_sub(1)),
                self.cursor_channel.min(channels - 1),
                self.cursor_channel.min(channels - 1),
            ),
        };
        if r0 > r1 || c0 > c1 {
            return;
        }
        let scope = self.copy_scope;
        let mut cells = Vec::with_capacity(r1 - r0 + 1);
        let mut non_empty = 0usize;
        for r in r0..=r1 {
            let mut row = Vec::with_capacity(c1 - c0 + 1);
            for c in c0..=c1 {
                let cell = pat.get(r, c, channels);
                if scope_has_content(cell, scope) {
                    non_empty += 1;
                }
                row.push(cell);
            }
            cells.push(row);
        }
        let rows = cells.len();
        let cols = cells.first().map(|r| r.len()).unwrap_or(0);
        self.pattern_clip = Some(PatternClip {
            rows,
            cols,
            cells,
            scope,
        });
        if cut && non_empty > 0 {
            self.push_undo_labeled(pat_idx, &pat, "cut block");
            if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
                for r in r0..=r1 {
                    for c in c0..=c1 {
                        if let Some(cell) = p.get_mut(r, c, channels) {
                            clear_scoped_cell(cell, scope);
                        }
                    }
                }
            }
            eng.module.modified = true;
        }
        drop(eng);
        let action = if cut { "Cut" } else { "Copied" };
        self.set_status(format!(
            "{action} {rows}x{cols} block [{}] ({non_empty} non-empty cells)",
            scope.label()
        ));
    }

    /// Copy/cut the whole current track (all rows of the current channel).
    /// Ignoring a block selection makes full-track transfer a single shortcut.
    pub fn pattern_copy_track(&mut self, cut: bool) {
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let pat_idx = self.current_pattern_index(&eng.module);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        let channels = eng.module.channels.max(1);
        let ch = self.cursor_channel.min(channels - 1);
        let scope = self.copy_scope;
        let rows = pat.rows;
        let mut cells = Vec::with_capacity(rows);
        let mut non_empty = 0usize;
        for r in 0..rows {
            let cell = pat.get(r, ch, channels);
            if scope_has_content(cell, scope) {
                non_empty += 1;
            }
            cells.push(vec![cell]);
        }
        self.pattern_clip = Some(PatternClip {
            rows,
            cols: 1,
            cells,
            scope,
        });
        if cut && non_empty > 0 {
            self.push_undo_labeled(pat_idx, &pat, "cut track");
            if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
                for r in 0..rows {
                    if let Some(cell) = p.get_mut(r, ch, channels) {
                        clear_scoped_cell(cell, scope);
                    }
                }
            }
            eng.module.modified = true;
        }
        drop(eng);
        let action = if cut { "Cut" } else { "Copied" };
        self.set_status(format!(
            "{action} track ch {:02} ({} rows, {} non-empty) [{}]",
            ch + 1,
            rows,
            non_empty,
            scope.label()
        ));
    }

    pub fn cycle_copy_scope(&mut self) {
        self.copy_scope = self.copy_scope.next();
        self.set_status(format!("Copy scope: {}", self.copy_scope.description()));
    }

    pub fn pattern_paste(&mut self) {
        let Some(clip) = self.pattern_clip.clone() else {
            self.set_status("Clipboard is empty");
            return;
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let pat_idx = self.current_pattern_index(&eng.module);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        let channels = eng.module.channels.max(1);
        let top = self.cursor_row.min(pat.rows.saturating_sub(1));
        let left = self.cursor_channel.min(channels - 1);
        self.push_undo_labeled(pat_idx, &pat, "paste block");
        let mut pasted = 0usize;
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            for r in 0..clip.rows {
                let dst_row = top + r;
                if dst_row >= pat.rows {
                    break;
                }
                for c in 0..clip.cols {
                    let dst_ch = left + c;
                    if dst_ch >= channels {
                        break;
                    }
                    if let Some(cell) = p.get_mut(dst_row, dst_ch, channels) {
                        merge_scoped_cell(cell, clip.cells[r][c], clip.scope);
                        pasted += 1;
                    }
                }
            }
        }
        eng.module.modified = true;
        drop(eng);
        let end_row = (top + clip.rows - 1).min(pat.rows - 1);
        let end_ch = (left + clip.cols - 1).min(channels - 1);
        self.pattern_sel = Some(PatternSelection {
            anchor_row: top,
            anchor_ch: left,
            row: end_row,
            ch: end_ch,
        });
        self.cursor_row = top;
        self.cursor_channel = left;
        self.cursor_pos = 0;
        self.ensure_cursor_visible();
        self.set_status(format!(
            "Pasted {} cell(s) [{}]",
            pasted,
            clip.scope.label()
        ));
    }

    /// Paste the clipboard anchored at row 0 of the current track (channel).
    /// The clipboard's captured scope decides which fields are merged.
    pub fn pattern_paste_track(&mut self) {
        let Some(clip) = self.pattern_clip.clone() else {
            self.set_status("Clipboard is empty");
            return;
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let pat_idx = self.current_pattern_index(&eng.module);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        let channels = eng.module.channels.max(1);
        let left = self.cursor_channel.min(channels - 1);
        self.push_undo_labeled(pat_idx, &pat, "paste track");
        let mut pasted = 0usize;
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            for r in 0..clip.rows {
                if r >= pat.rows {
                    break;
                }
                for c in 0..clip.cols {
                    let dst_ch = left + c;
                    if dst_ch >= channels {
                        break;
                    }
                    if let Some(cell) = p.get_mut(r, dst_ch, channels) {
                        merge_scoped_cell(cell, clip.cells[r][c], clip.scope);
                        pasted += 1;
                    }
                }
            }
        }
        eng.module.modified = true;
        drop(eng);
        let end_row = (clip.rows.saturating_sub(1)).min(pat.rows.saturating_sub(1));
        let end_ch = (left + clip.cols - 1).min(channels - 1);
        self.pattern_sel = Some(PatternSelection {
            anchor_row: 0,
            anchor_ch: left,
            row: end_row,
            ch: end_ch,
        });
        self.cursor_row = 0;
        self.cursor_channel = left;
        self.cursor_pos = 0;
        self.ensure_cursor_visible();
        self.set_status(format!(
            "Pasted {} cell(s) into track [{}]",
            pasted,
            clip.scope.label()
        ));
    }

    pub fn pattern_select_all(&mut self) {
        let (rows, channels) = {
            let a = Arc::clone(&self.engine);
            let eng = a.lock().unwrap_or_else(|p| p.into_inner());
            let pat_idx = self.current_pattern_index(&eng.module);
            (
                eng.module
                    .patterns
                    .get(pat_idx)
                    .map(|p| p.rows)
                    .unwrap_or(64),
                eng.module.channels.max(1),
            )
        };
        self.cursor_row = 0;
        self.cursor_channel = 0;
        self.cursor_pos = 0;
        self.pattern_sel = Some(PatternSelection {
            anchor_row: 0,
            anchor_ch: 0,
            row: rows.saturating_sub(1),
            ch: channels.saturating_sub(1),
        });
        self.ensure_cursor_visible();
        self.set_status(format!("Selected whole pattern ({}x{})", rows, channels));
    }

    /// Transpose notes in the selected block, or the whole pattern when no
    /// block is selected. Notes that would leave the C-0..B-7 range are skipped.
    ///
    /// When the song-level scale is locked (`LOCK` on a non-chromatic scale),
    /// non-octave deltas step through the scale instead of semitones so the
    /// transposed notes stay in the selected scale. Octave shifts (`±12`) and
    /// unlocked transposition stay chromatic.
    pub fn pattern_transpose(&mut self, delta: i32) {
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let pat_idx = self.current_pattern_index(&eng.module);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        let channels = eng.module.channels.max(1);
        let scale = if eng.module.scale_snaps() {
            Some((eng.module.scale_root_pc(), eng.module.scale_mask()))
        } else {
            None
        };
        let by_scale_steps = scale.is_some() && delta % 12 != 0;
        let (r0, r1, c0, c1) = match self.pattern_sel {
            Some(sel) => {
                let (a, b, c, d) = sel.bounds();
                (
                    a.min(pat.rows.saturating_sub(1)),
                    b.min(pat.rows.saturating_sub(1)),
                    c.min(channels - 1),
                    d.min(channels - 1),
                )
            }
            None => (0, pat.rows.saturating_sub(1), 0, channels - 1),
        };
        let mut changed = 0usize;
        let mut skipped = 0usize;
        let mut updates: Vec<(usize, usize, u8)> = Vec::new();
        for r in r0..=r1 {
            for c in c0..=c1 {
                let cell = pat.get(r, c, channels);
                if cell.note > 0 && cell.note < NOTE_OFF {
                    let new_note = match scale {
                        Some((root, mask)) if by_scale_steps => {
                            crate::model::transpose_note_in_scale_mask(cell.note, delta, root, mask)
                        }
                        Some((root, mask)) => {
                            // Octave shifts keep the pitch class; still snap so
                            // an out-of-scale note lands back in the scale.
                            let n = cell.note as i32 + delta;
                            (1..=96)
                                .contains(&n)
                                .then(|| crate::model::snap_note_to_mask(n as u8, root, mask))
                        }
                        None => {
                            let n = cell.note as i32 + delta;
                            (1..=96).contains(&n).then_some(n as u8)
                        }
                    };
                    match new_note {
                        Some(note) => updates.push((r, c, note)),
                        None => skipped += 1,
                    }
                }
            }
        }
        if !updates.is_empty() {
            self.push_undo_labeled(pat_idx, &pat, "transpose");
            if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
                for (r, c, note) in &updates {
                    if let Some(cell) = p.get_mut(*r, *c, channels) {
                        cell.clear_sid_automation();
                        cell.note = *note;
                        changed += 1;
                    }
                }
            }
            eng.module.modified = true;
        }
        drop(eng);
        let (amount, unit) = if by_scale_steps {
            (delta, "scale step(s)")
        } else if delta != 0 && delta % 12 == 0 {
            (delta / 12, "octave(s)")
        } else {
            (delta, "semitone(s)")
        };
        if changed == 0 {
            self.set_status(if skipped > 0 {
                "No notes transposed (out of range)"
            } else {
                "No notes to transpose"
            });
        } else if skipped > 0 {
            self.set_status(format!(
                "Transposed {changed} note(s) by {amount:+} {unit}; skipped {skipped} out of range"
            ));
        } else {
            self.set_status(format!("Transposed {changed} note(s) by {amount:+} {unit}"));
        }
    }

    /// Linearly interpolate set-volume and same-effect parameters between the
    /// first and last rows of the selected block.
    pub fn pattern_interpolate(&mut self) {
        match self.interpolate_selection_result(false) {
            Ok(msg) | Err(msg) => self.set_status(msg),
        }
    }

    /// Logarithmically interpolate set-volume endpoints (effects stay linear).
    pub fn pattern_log_interpolate(&mut self) {
        match self.interpolate_selection_result(true) {
            Ok(msg) | Err(msg) => self.set_status(msg),
        }
    }

    pub(super) fn interpolate_selection_result(
        &mut self,
        logarithmic: bool,
    ) -> Result<String, String> {
        let Some(sel) = self.pattern_sel else {
            return Err("Select a block spanning at least two rows to interpolate".into());
        };
        let (r0, r1, c0, c1) = sel.bounds();
        if r1 <= r0 {
            return Err("Select at least two rows to interpolate".into());
        }
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let pat_idx = self.current_pattern_index(&eng.module);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return Err("No pattern to interpolate".into());
        };
        let channels = eng.module.channels.max(1);
        if r1 >= pat.rows || c0 >= channels {
            return Err("Selection is outside the pattern".into());
        }
        let c1 = c1.min(channels - 1);
        let span = (r1 - r0) as i32;
        // Plan changes from the unmodified pattern so each channel's endpoints stay stable.
        let mut vol_updates: Vec<(usize, usize, u8)> = Vec::new();
        let mut fx_updates: Vec<(usize, usize, u8, u8)> = Vec::new();
        for ch in c0..=c1 {
            let first = pat.get(r0, ch, channels);
            let last = pat.get(r1, ch, channels);
            // Volume interpolation for set-volume cells.
            if (0x10..=0x50).contains(&first.volume) && (0x10..=0x50).contains(&last.volume) {
                let v0 = (first.volume - 0x10) as i32;
                let v1 = (last.volume - 0x10) as i32;
                for r in r0 + 1..r1 {
                    let cell = pat.get(r, ch, channels);
                    if cell.volume == 0 || (0x10..=0x50).contains(&cell.volume) {
                        let t = (r - r0) as i32;
                        let v = if logarithmic && v0 > 0 && v1 > 0 {
                            let ratio = v1 as f32 / v0 as f32;
                            (v0 as f32 * ratio.powf(t as f32 / span as f32)).round() as i32
                        } else {
                            v0 + ((v1 - v0) * t + if v1 >= v0 { span / 2 } else { -span / 2 })
                                / span
                        };
                        vol_updates.push((r, ch, 0x10 + v.clamp(0, 64) as u8));
                    }
                }
            }
            // Effect-parameter interpolation when both ends use the same effect.
            let has_first = first.effect != 0 || first.param != 0;
            let has_last = last.effect != 0 || last.param != 0;
            if has_first && has_last && first.effect == last.effect {
                let p0 = first.param as i32;
                let p1 = last.param as i32;
                for r in r0 + 1..r1 {
                    let cell = pat.get(r, ch, channels);
                    if (cell.effect == 0 && cell.param == 0) || cell.effect == first.effect {
                        let t = (r - r0) as i32;
                        let v = p0
                            + ((p1 - p0) * t + if p1 >= p0 { span / 2 } else { -span / 2 }) / span;
                        fx_updates.push((r, ch, first.effect, v.clamp(0, 255) as u8));
                    }
                }
            }
        }
        if vol_updates.is_empty() && fx_updates.is_empty() {
            return Err(
                "Nothing to interpolate (need matching set-volumes or effect endpoints)".into(),
            );
        }
        self.push_undo_labeled(pat_idx, &pat, "interpolate");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            for (r, ch, volume) in &vol_updates {
                if let Some(cell) = p.get_mut(*r, *ch, channels) {
                    cell.clear_sid_automation();
                    cell.volume = *volume;
                }
            }
            for (r, ch, effect, param) in &fx_updates {
                if let Some(cell) = p.get_mut(*r, *ch, channels) {
                    cell.clear_sid_automation();
                    cell.effect = *effect;
                    cell.param = *param;
                }
            }
        }
        eng.module.modified = true;
        let total = vol_updates.len() + fx_updates.len();
        Ok(format!(
            "Interpolated {total} cell value(s) across {} rows",
            span + 1
        ))
    }

    /// Scroll the pattern channel viewport to `scroll` (lanes on the Pattern
    /// screen, channels on the Arranger), keeping the cursor channel inside the
    /// visible 8-slot window so editing can continue after using the scrollbar.
    pub fn set_pattern_channel_scroll(&mut self, scroll: usize) {
        let pattern_screen = self.screen == Screen::Pattern;
        let (s, total, visible) = {
            let eng = self.lock();
            if pattern_screen {
                let lanes = eng.module.pattern_lanes();
                let total = lanes.len().max(1);
                let max_scroll = total.saturating_sub(PAT_VISIBLE_CHANNELS);
                let s = scroll.min(max_scroll);
                let visible = eng
                    .module
                    .visible_channels_in_lane_window(s, PAT_VISIBLE_CHANNELS);
                (s, total, Some(visible))
            } else {
                let total = eng.module.channels.max(1);
                let max_scroll = total.saturating_sub(PAT_VISIBLE_CHANNELS);
                let s = scroll.min(max_scroll);
                let visible = (s..(s + PAT_VISIBLE_CHANNELS).min(total)).collect();
                (s, total, Some(visible))
            }
        };
        self.scroll_channel = s;
        let visible = visible.unwrap_or_default();
        if pattern_screen {
            if !visible.is_empty() {
                let first = visible[0];
                let last = *visible.last().unwrap();
                if self.cursor_channel < first {
                    self.cursor_channel = first;
                } else if self.cursor_channel > last {
                    self.cursor_channel = last;
                } else if !visible.contains(&self.cursor_channel) {
                    self.cursor_channel = visible
                        .iter()
                        .copied()
                        .find(|&c| c > self.cursor_channel)
                        .unwrap_or(last);
                }
            }
        } else if self.cursor_channel < s {
            self.cursor_channel = s.min(total - 1);
        } else if self.cursor_channel >= s + PAT_VISIBLE_CHANNELS {
            self.cursor_channel = (s + PAT_VISIBLE_CHANNELS - 1).min(total - 1);
        }
    }

    /// Step the pattern channel viewport by `delta` slots.
    pub fn scroll_pattern_channels(&mut self, delta: i32) {
        let target = (self.scroll_channel as i32 + delta).max(0) as usize;
        self.set_pattern_channel_scroll(target);
    }

    pub fn ensure_cursor_visible(&mut self) {
        let pattern_screen = self.screen == Screen::Pattern;
        let (lanes, chrome) = {
            let eng = self.lock();
            (eng.module.pattern_lanes(), eng.module.channels.max(1))
        };
        if pattern_screen {
            let max_scroll = lanes.len().saturating_sub(PAT_VISIBLE_CHANNELS);
            if self.scroll_channel > max_scroll {
                self.scroll_channel = max_scroll;
            }
            let mut visible: Vec<(usize, usize)> = lanes
                .iter()
                .enumerate()
                .filter_map(|(li, lane)| match lane {
                    PatternLane::Channel(ch) => Some((li, *ch)),
                    PatternLane::Group(_) => None,
                })
                .collect();
            if !visible.is_empty() {
                if let Some((lane_idx, _)) = visible
                    .iter()
                    .find(|(_, ch)| *ch == self.cursor_channel)
                    .copied()
                {
                    if lane_idx < self.scroll_channel {
                        self.scroll_channel = lane_idx;
                    } else if lane_idx >= self.scroll_channel + PAT_VISIBLE_CHANNELS {
                        self.scroll_channel = lane_idx + 1 - PAT_VISIBLE_CHANNELS;
                    }
                } else {
                    // Cursor was inside a collapsed group: move to the nearest
                    // visible channel and scroll it into view.
                    let chosen = visible
                        .iter()
                        .find(|(_, ch)| *ch >= self.cursor_channel)
                        .copied()
                        .unwrap_or_else(|| *visible.last().unwrap());
                    self.cursor_channel = chosen.1;
                    let lane_idx = chosen.0;
                    if lane_idx < self.scroll_channel {
                        self.scroll_channel = lane_idx;
                    } else if lane_idx >= self.scroll_channel + PAT_VISIBLE_CHANNELS {
                        self.scroll_channel = lane_idx + 1 - PAT_VISIBLE_CHANNELS;
                    }
                }
            }
            let _ = &mut visible;
        } else {
            let max_scroll_ch = chrome.saturating_sub(PAT_VISIBLE_CHANNELS);
            if self.scroll_channel > max_scroll_ch {
                self.scroll_channel = max_scroll_ch;
            }
            if self.cursor_channel < self.scroll_channel {
                self.scroll_channel = self.cursor_channel;
            } else if self.cursor_channel >= self.scroll_channel + PAT_VISIBLE_CHANNELS {
                self.scroll_channel = self.cursor_channel + 1 - PAT_VISIBLE_CHANNELS;
            }
        }
        if self.cursor_row < self.scroll_row {
            self.scroll_row = self.cursor_row;
        } else if self.cursor_row >= self.scroll_row + PAT_VISIBLE_ROWS {
            self.scroll_row = self.cursor_row + 1 - PAT_VISIBLE_ROWS;
        }
    }

    pub fn cursor_cell(&self, eng: &Engine) -> Cell {
        let pat_idx = self.current_pattern_index(&eng.module);
        eng.module
            .pattern_at(pat_idx)
            .map(|p| p.get(self.cursor_row, self.cursor_channel, eng.module.channels))
            .unwrap_or_default()
    }

    /// True while playback is actively advancing (not stopped or paused).
    pub fn playback_running(&self) -> bool {
        let eng = self.lock();
        eng.transport_playing() && !eng.paused
    }

    /// Step entry is only allowed when playback is not running; during
    /// playback, REC (live recording) is the only way notes enter a pattern.
    pub fn step_entry_allowed(&self) -> bool {
        !self.playback_running()
    }

    pub fn toggle_edit_mode(&mut self) {
        self.edit_mode = !self.edit_mode;
        if self.edit_mode {
            self.set_status("EDIT ON - step entry when stopped; REC records live during playback");
        } else {
            self.set_status("EDIT OFF (JAZZ) - keys audition only; press REC to record");
        }
    }

    pub fn set_edit_step(&mut self, step: usize) {
        self.edit_step = step.min(MAX_EDIT_STEP);
        self.set_status(format!("Edit step {}", self.edit_step));
    }

    pub fn adjust_edit_step(&mut self, delta: i32) {
        let step = (self.edit_step as i32 + delta).clamp(0, MAX_EDIT_STEP as i32) as usize;
        self.set_edit_step(step);
    }

    /// Advance the step-entry cursor by the current edit step. A step of zero
    /// leaves the cursor in place (useful for overdubbing the same row). With
    /// pattern wrap enabled, stepping past the last row continues into the next
    /// order/pattern.
    pub fn advance_cursor_after_entry(&mut self, rows: usize) {
        if self.edit_step == 0 {
            return;
        }
        let cur_rows = rows.max(1);
        let target = self.cursor_row + self.edit_step;
        if !self.pattern_wrap_next || target < cur_rows {
            self.cursor_row = target % cur_rows;
            self.ensure_cursor_visible();
            return;
        }
        let order_rows: Vec<usize> = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            let len = eng.module.orders.len();
            let mut rows_per_order = Vec::with_capacity(len);
            for o in 0..len {
                let pidx = eng.module.pattern_for_order(o);
                rows_per_order.push(
                    eng.module
                        .pattern_at(pidx)
                        .map(|p| p.rows)
                        .unwrap_or(64)
                        .max(1),
                );
            }
            rows_per_order
        };
        if order_rows.is_empty() || self.selected_order + 1 >= order_rows.len() {
            self.cursor_row = target % cur_rows;
            self.ensure_cursor_visible();
            return;
        }
        let mut rem = target - cur_rows;
        let mut order = self.selected_order + 1;
        while order + 1 < order_rows.len() && rem >= order_rows[order] {
            rem -= order_rows[order];
            order += 1;
        }
        let next_rows = order_rows[order];
        self.select_order(order);
        self.cursor_row = rem % next_rows;
        self.ensure_cursor_visible();
    }

    pub fn toggle_pattern_wrap(&mut self) {
        self.pattern_wrap_next = !self.pattern_wrap_next;
        self.set_status(if self.pattern_wrap_next {
            "Pattern wrap: continues into next order/pattern"
        } else {
            "Pattern wrap: wraps within current pattern"
        });
    }

    pub fn chord_name(&self) -> &'static str {
        CHORD_TYPES[self.chord_type % CHORD_TYPES.len()].0
    }

    pub fn chord_intervals(&self) -> &'static [i32] {
        CHORD_TYPES[self.chord_type % CHORD_TYPES.len()].1
    }

    pub fn chord_width(&self) -> usize {
        self.chord_intervals().len().max(1)
    }

    /// Expand a root note (1..=96) into the active chord's playable notes.
    pub fn chord_notes_for(&self, root: u8) -> Vec<u8> {
        let mut notes = Vec::new();
        if root == 0 || root >= NOTE_OFF {
            return notes;
        }
        for &iv in self.chord_intervals() {
            let n = root as i32 + iv;
            if (1..=96).contains(&n) {
                notes.push(n as u8);
            }
        }
        notes
    }

    pub fn toggle_chord_mode(&mut self) {
        self.chord_mode = !self.chord_mode;
        if self.chord_mode {
            self.set_status(format!(
                "Chord mode ON: {} (spread across channels)",
                self.chord_name()
            ));
        } else {
            self.set_status("Chord mode OFF");
        }
    }

    fn announce_chord_type(&mut self) {
        if self.chord_mode {
            self.set_status(format!("Chord type: {}", self.chord_name()));
        } else {
            self.set_status(format!(
                "Chord type: {} (enable CHORD to use)",
                self.chord_name()
            ));
        }
    }

    pub fn cycle_chord_type(&mut self) {
        self.chord_type = (self.chord_type + 1) % CHORD_TYPES.len();
        self.chord_type_menu_open = false;
        self.chord_type_menu_hover = None;
        self.announce_chord_type();
    }

    /// Open/close the Pattern toolbar chord-type drop-up menu.
    pub fn chord_type_menu_toggle(&mut self) {
        self.chord_type_menu_open = !self.chord_type_menu_open;
        self.chord_type_menu_hover = if self.chord_type_menu_open {
            Some(self.chord_type % CHORD_TYPES.len())
        } else {
            None
        };
    }

    /// Pick chord type index `idx` from the drop-up menu and close it.
    pub fn chord_type_select(&mut self, idx: usize) {
        if idx < CHORD_TYPES.len() {
            self.chord_type = idx;
            self.announce_chord_type();
        }
        self.chord_type_menu_open = false;
        self.chord_type_menu_hover = None;
    }

    pub fn toggle_live_record(&mut self) {
        self.live_record = !self.live_record;
        if !self.live_record {
            self.clear_live_record_state();
            self.set_status("Live record OFF");
        } else if self.screen == Screen::Pattern {
            self.set_status("Live record ON - F5/F6 to play, notes write to playing row");
        } else {
            self.set_status("Live record ON - open F2 Pattern and play to record");
        }
    }

    pub fn clear_live_record_state(&mut self) {
        self.live_recorded.clear();
    }

    /// True when live recording can accept a note right now.
    pub fn live_recording_active(&self) -> bool {
        if !self.live_record || self.screen != Screen::Pattern || self.dialog.is_some() {
            return false;
        }
        let __engine_arc = Arc::clone(&self.engine);
        let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        eng.transport_playing() && !eng.paused
    }

    pub(super) fn playing_position(&self) -> Option<(usize, usize)> {
        let __engine_arc = Arc::clone(&self.engine);
        let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        if eng.transport_playing() && !eng.paused {
            Some((eng.pattern_index, eng.row))
        } else {
            None
        }
    }

    pub(super) fn ranges_overlap(a0: usize, a1: usize, b0: usize, b1: usize) -> bool {
        a0 <= b1 && b0 <= a1
    }

    /// Write a live-recorded note (or chord spread across channels) on the
    /// cursor channel at the playing row.
    pub fn record_live_note(&mut self, note: u8, source: LiveNoteSource) {
        self.record_live_note_at(note, source, None);
    }

    /// Time by which a recorded note is moved back: the user's record offset
    /// plus an estimate of the audio output latency, so a note played by ear
    /// lands on the row that was heard rather than a little late.
    pub fn midi_record_lead(&self) -> f64 {
        // Right after a buffer is rendered the playhead is a whole buffer
        // ahead of what is heard, and a quarter buffer just before the next
        // one; five eighths of the buffer is the middle of that range.
        let output = match self.audio.info() {
            Some(info) => {
                f64::from(info.buffer_frames.unwrap_or(1024)) * 0.625 / f64::from(info.sample_rate)
            }
            None => 0.0,
        };
        output + f64::from(self.midi_record_offset_ms) / 1000.0
    }

    /// Pattern row for something played at `at` (None = now): the playhead
    /// moved back by the time since then and by the record lead.
    fn recording_position(&self, at: Option<Instant>) -> Option<(usize, usize)> {
        let seconds = at.map_or(0.0, |pressed| pressed.elapsed().as_secs_f64());
        self.lock()
            .row_seconds_ago(seconds + self.midi_record_lead())
    }

    /// `record_live_note` for a note the input thread delivered at `at`.
    pub fn record_live_note_at(&mut self, note: u8, source: LiveNoteSource, at: Option<Instant>) {
        let Some((pat_idx, row)) = self.recording_position(at) else {
            return;
        };
        let notes = if self.chord_mode {
            self.chord_notes_for(note)
        } else {
            vec![note]
        };
        if notes.is_empty() {
            return;
        }
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels;
        let ch0 = self.cursor_channel.min(channels.saturating_sub(1));
        let ins = self.current_instrument_number();
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        if row >= pat.rows || channels == 0 {
            return;
        }
        let mut writes: Vec<(usize, u8)> = Vec::new();
        for (i, &n) in notes.iter().enumerate() {
            let ch = ch0 + i;
            if ch >= channels {
                break;
            }
            writes.push((ch, n));
        }
        if writes.is_empty() {
            return;
        }
        let ch_end = writes.last().map(|w| w.0).unwrap_or(ch0);
        let changed = writes.iter().any(|&(ch, n)| {
            let existing = pat.get(row, ch, channels);
            existing.note != n || existing.instrument != ins
        });
        if changed {
            self.push_undo_labeled(pat_idx, &pat, "live record");
            if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
                for &(ch, n) in &writes {
                    if let Some(cell) = p.get_mut(row, ch, channels) {
                        cell.clear_sid_automation();
                        cell.note = n;
                        cell.instrument = ins;
                    }
                }
            }
            eng.module.modified = true;
        }
        drop(eng);
        // An XM channel is monophonic: a new note replaces older held notes on
        // any channel it overlaps.
        self.live_recorded.retain(|n| {
            n.pattern_idx != pat_idx || !Self::ranges_overlap(n.channel, n.channel_end, ch0, ch_end)
        });
        self.live_recorded.push(LiveRecordedNote {
            source,
            pattern_idx: pat_idx,
            channel: ch0,
            channel_end: ch_end,
            row,
        });
    }

    /// Write an explicit note-off at the playing position while live recording.
    pub fn record_live_note_off_at_playhead(&mut self) {
        let Some((pat_idx, row)) = self.playing_position() else {
            return;
        };
        let width = if self.chord_mode {
            self.chord_width()
        } else {
            1
        };
        let channels = self.lock().module.channels.max(1);
        let ch0 = self.cursor_channel.min(channels - 1);
        let ch1 = (ch0 + width.saturating_sub(1)).min(channels - 1);
        self.write_live_note_off_range(pat_idx, row, ch0, ch1, true);
    }

    /// Handle a released live-recorded key. Removes it from the held list and,
    /// when it was the last held note on its channel range, writes note-offs at
    /// the current release row (unless that row already holds another note).
    pub fn release_live_recorded(&mut self, source: LiveNoteSource) {
        self.release_live_recorded_at(source, None);
    }

    /// `release_live_recorded` for a release the input thread delivered at
    /// `at`.
    pub fn release_live_recorded_at(&mut self, source: LiveNoteSource, at: Option<Instant>) {
        let Some(pos) = self.live_recorded.iter().position(|n| n.source == source) else {
            return;
        };
        let entry = self.live_recorded.remove(pos);
        let Some((pat_idx, row)) = self.recording_position(at) else {
            return;
        };
        if pat_idx != entry.pattern_idx || row <= entry.row {
            return;
        }
        if self.live_recorded.iter().any(|n| {
            n.pattern_idx == pat_idx
                && Self::ranges_overlap(n.channel, n.channel_end, entry.channel, entry.channel_end)
        }) {
            return;
        }
        self.write_live_note_off_range(
            entry.pattern_idx,
            row,
            entry.channel,
            entry.channel_end,
            false,
        );
    }

    pub(super) fn write_live_note_off_range(
        &mut self,
        pat_idx: usize,
        row: usize,
        ch0: usize,
        ch1: usize,
        overwrite: bool,
    ) {
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels.max(1);
        let ch0 = ch0.min(channels - 1);
        let ch1 = ch1.min(channels - 1);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        if row >= pat.rows || ch0 > ch1 {
            return;
        }
        let mut targets = Vec::new();
        for ch in ch0..=ch1 {
            let cell = pat.get(row, ch, channels);
            if !overwrite && cell.note != 0 {
                continue;
            }
            if cell.note == NOTE_OFF && cell.instrument == 0 {
                continue;
            }
            targets.push(ch);
        }
        if targets.is_empty() {
            return;
        }
        self.push_undo_labeled(pat_idx, &pat, "live note-off");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            for ch in targets {
                if let Some(c) = p.get_mut(row, ch, channels) {
                    c.clear_sid_automation();
                    c.note = NOTE_OFF;
                    c.instrument = 0;
                }
            }
        }
        eng.module.modified = true;
    }

    /// Insert a blank row at the cursor row in the current channel, shifting
    /// the data below down (the last row is dropped).
    pub fn insert_pattern_row(&mut self) {
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels;
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        let ch = self.cursor_channel;
        let row = self.cursor_row;
        if ch >= channels || row >= pat.rows {
            return;
        }
        self.push_undo_labeled(pat_idx, &pat, "insert row");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            for r in (row + 1..p.rows).rev() {
                let prev = p.get(r - 1, ch, channels);
                p.set(r, ch, channels, prev);
            }
            p.set(row, ch, channels, Cell::default());
        }
        eng.module.modified = true;
        drop(eng);
        self.set_status(format!("Inserted row at {:02X}", row));
    }

    /// Delete the row under the cursor in the current channel, shifting the
    /// data below up (the last row becomes empty).
    pub fn delete_pattern_row(&mut self) {
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels;
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        let ch = self.cursor_channel;
        let row = self.cursor_row;
        if ch >= channels || row >= pat.rows {
            return;
        }
        self.push_undo_labeled(pat_idx, &pat, "delete row");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            for r in row..p.rows.saturating_sub(1) {
                let next = p.get(r + 1, ch, channels);
                p.set(r, ch, channels, next);
            }
            p.set(p.rows - 1, ch, channels, Cell::default());
        }
        eng.module.modified = true;
        drop(eng);
        self.set_status(format!("Deleted row at {:02X}", row));
    }
}
