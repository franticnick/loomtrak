//! `impl App` methods extracted from the monolithic app module.

use super::*;

impl App {
    pub fn ensure_arranger_visible(&mut self) {
        let total = self.lock().module.orders.len().max(1);
        if self.selected_order < self.arr_scroll {
            self.arr_scroll = self.selected_order;
        } else if self.selected_order >= self.arr_scroll + ARR_VISIBLE {
            self.arr_scroll = self.selected_order + 1 - ARR_VISIBLE;
        }
        let max_scroll = total.saturating_sub(ARR_VISIBLE);
        if self.arr_scroll > max_scroll {
            self.arr_scroll = max_scroll;
        }
    }

    pub fn select_arranger_slot(&mut self, slot: usize) {
        self.pattern_edit = None;
        self.close_pattern_menu();
        let len = self.lock().module.orders.len().max(1);
        self.selected_order = slot.min(len - 1);
        self.ensure_arranger_visible();
    }

    pub fn select_arranger_cell(&mut self, slot: usize, ch: usize) {
        self.pattern_edit = None;
        self.close_pattern_menu();
        let (len, channels) = {
            let eng = self.lock();
            (eng.module.orders.len().max(1), eng.module.channels.max(1))
        };
        self.selected_order = slot.min(len - 1);
        self.cursor_channel = ch.min(channels - 1);
        self.ensure_cursor_visible();
        self.ensure_arranger_visible();
    }

    pub fn open_lane_picker(&mut self) {
        let (slot, ch, cur) = {
            let eng = self.lock();
            let slot = self
                .selected_order
                .min(eng.module.orders.len().saturating_sub(1));
            let ch = self
                .cursor_channel
                .min(eng.module.channels.saturating_sub(1));
            (slot, ch, eng.module.lane_ref(slot, ch))
        };
        let selected = match cur {
            LaneRef::Primary => 0,
            LaneRef::Off => 1,
            LaneRef::Pattern(p) => 2 + p as usize,
        };
        let mut state = LanePickerState {
            slot,
            ch,
            selected,
            scroll: 0,
        };
        // Center the selected entry in the visible list.
        let visible = LANE_PICKER_VISIBLE;
        if state.selected >= visible {
            state.scroll = state.selected + 1 - visible;
        }
        self.dialog = Some(Dialog::LanePicker(state));
    }

    pub fn lane_picker_apply(&mut self, choice: usize) {
        let Some(Dialog::LanePicker(state)) = self.dialog.as_ref() else {
            return;
        };
        let (slot, ch) = (state.slot, state.ch);
        let patterns_len = self.lock().module.patterns.len();
        let lane = match choice {
            0 => LaneRef::Primary,
            1 => LaneRef::Off,
            n if n >= 2 && n - 2 < patterns_len => LaneRef::Pattern((n - 2) as u16),
            _ => LaneRef::Primary,
        };
        self.dialog = None;
        self.set_arranger_lane(slot, ch, lane);
    }

    /// Deck ORDER lane click: select the cell and cycle its source pattern
    /// number by `delta` (+1 left click, -1 right click). Primary uses the
    /// order's primary pattern as its current number; OFF enters the pattern
    /// cycle at pattern 0 (forward) or the last pattern (backward).
    pub fn step_deck_order_lane(&mut self, slot: usize, ch: usize, delta: i32) {
        self.select_order(slot);
        self.cursor_channel = ch;
        if self.screen == Screen::Pattern {
            self.ensure_cursor_visible();
        }
        let patterns_len = self.lock().module.patterns.len();
        if patterns_len == 0 {
            self.set_status("No patterns to assign");
            return;
        }
        let (primary, current) = {
            let eng = self.lock();
            (
                eng.module.pattern_for_order(slot),
                eng.module.lane_ref(slot, ch),
            )
        };
        let current_num = match current {
            LaneRef::Primary => Some(primary as usize),
            LaneRef::Pattern(p) => Some(p as usize),
            LaneRef::Off => None,
        };
        let next = match current_num {
            Some(p) => (p as i32 + delta).rem_euclid(patterns_len as i32) as usize,
            None if delta > 0 => 0,
            None => patterns_len - 1,
        };
        let lane = if next == primary as usize {
            LaneRef::Primary
        } else {
            LaneRef::Pattern(next as u16)
        };
        self.set_arranger_lane(slot, ch, lane);
    }

    pub fn set_arranger_lane(&mut self, slot: usize, ch: usize, lane: LaneRef) {
        let (changed, primary, before) = {
            let mut eng = self.lock();
            let will_change = eng.module.lane_ref(slot, ch) != lane;
            let before = if will_change {
                Some(eng.module.clone())
            } else {
                None
            };
            let changed = eng.module.set_lane_ref(slot, ch, lane);
            let primary = eng.module.pattern_for_order(slot);
            if changed {
                eng.module.modified = true;
            }
            (changed, primary, before)
        };
        if !changed {
            self.set_status("Lane unchanged");
            return;
        }
        if let Some(before) = before {
            self.record_module_undo_labeled(before, "arranger lane");
        }
        let desc = match lane {
            LaneRef::Primary => format!("Primary (P{:02X})", primary),
            LaneRef::Off => "OFF (silent)".to_string(),
            LaneRef::Pattern(p) if p as usize == primary => {
                format!("Primary (P{:02X})", primary)
            }
            LaneRef::Pattern(p) => format!("P{:02X}", p),
        };
        self.set_status(format!(
            "Arranger slot {:02X} ch {:02X} -> {}",
            slot,
            ch + 1,
            desc
        ));
    }

    pub fn arranger_clear_lane(&mut self) {
        let (slot, ch) = {
            let eng = self.lock();
            (
                self.selected_order
                    .min(eng.module.orders.len().saturating_sub(1)),
                self.cursor_channel
                    .min(eng.module.channels.saturating_sub(1)),
            )
        };
        self.set_arranger_lane(slot, ch, LaneRef::Primary);
    }

    pub fn arranger_off_lane(&mut self) {
        let (slot, ch, cur) = {
            let eng = self.lock();
            let slot = self
                .selected_order
                .min(eng.module.orders.len().saturating_sub(1));
            let ch = self
                .cursor_channel
                .min(eng.module.channels.saturating_sub(1));
            (slot, ch, eng.module.lane_ref(slot, ch))
        };
        let lane = if cur == LaneRef::Off {
            LaneRef::Primary
        } else {
            LaneRef::Off
        };
        self.set_arranger_lane(slot, ch, lane);
    }

    /// Turn the selected arranger slot into a new full pattern: creates a
    /// unique copy of the slot's primary pattern, overlays all resolved lane
    /// content into it, assigns it to the slot and clears that slot's lane
    /// overrides. This is LoomTrak's "Make Unique / bake slot" operation.
    pub fn arranger_materialize_slot(&mut self) {
        let slot = {
            let eng = self.lock();
            self.selected_order
                .min(eng.module.orders.len().saturating_sub(1))
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels.max(1);
        if eng.module.patterns.len() >= MAX_PATTERNS {
            drop(eng);
            self.set_status("Pattern limit reached (256)");
            return;
        }
        let before = eng.module.clone();
        let primary = eng.module.pattern_for_order(slot);
        let rows = eng
            .module
            .pattern_at(primary)
            .map(|p| p.rows)
            .unwrap_or(DEFAULT_ROWS);
        let mut pat = Pattern::new(rows, channels);
        for ch in 0..channels {
            for row in 0..rows {
                pat.set(row, ch, channels, eng.module.arranger_cell(slot, ch, row));
            }
        }
        let new_idx = eng.module.patterns.len();
        eng.module.patterns.push(pat);
        if slot < eng.module.orders.len() {
            eng.module.orders[slot] = new_idx as u16;
        }
        if let Some(arr) = eng.module.arranger.as_mut() {
            if let Some(lanes) = arr.slots.get_mut(slot) {
                for lane in lanes.iter_mut() {
                    *lane = LaneRef::Primary;
                }
            }
        }
        eng.module.sanitize_arranger();
        eng.module.modified = true;
        drop(eng);
        self.record_module_undo_labeled(before, "materialize slot");
        self.set_status(format!(
            "Slot {:02X} materialized as new pattern P{:02X}",
            slot, new_idx
        ));
        self.clamp_all();
    }

    pub fn lane_picker_move(&mut self, delta: i32) {
        let pattern_count = self.lock().module.patterns.len();
        let total = 2 + pattern_count;
        if let Some(Dialog::LanePicker(st)) = self.dialog.as_mut() {
            st.selected = (st.selected as i32 + delta).rem_euclid(total as i32) as usize;
            let visible = LANE_PICKER_VISIBLE;
            if st.selected < st.scroll {
                st.scroll = st.selected;
            } else if st.selected >= st.scroll + visible {
                st.scroll = st.selected + 1 - visible;
            }
            let max_scroll = total.saturating_sub(visible);
            st.scroll = st.scroll.min(max_scroll);
        }
    }

    pub fn add_order(&mut self) {
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        if eng.module.orders.len() >= MAX_ORDERS {
            drop(eng);
            self.set_status("Order list is full (256)");
            return;
        }
        let source_slot = self.selected_order.min(eng.module.orders.len() - 1);
        let insert_at = (self.selected_order + 1).min(eng.module.orders.len());
        let pat = eng.module.pattern_for_order(source_slot) as u16;
        let before = eng.module.clone();
        eng.module
            .arranger_insert_slot(insert_at, Some(source_slot));
        eng.module.orders.insert(insert_at, pat);
        eng.module.sanitize_arranger();
        eng.module.modified = true;
        drop(eng);
        self.record_module_undo_labeled(before, "add order");
        self.selected_order = insert_at;
        self.set_status("Added order");
    }

    pub fn remove_order(&mut self) {
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        if eng.module.orders.len() <= 1 {
            drop(eng);
            self.set_status("Song must keep at least one order");
            return;
        }
        let idx = self.selected_order.min(eng.module.orders.len() - 1);
        let before = eng.module.clone();
        eng.module.arranger_remove_slot(idx);
        eng.module.orders.remove(idx);
        eng.module.sanitize_arranger();
        if eng.module.restart_pos as usize >= eng.module.orders.len() {
            eng.module.restart_pos = 0;
        }
        eng.module.modified = true;
        drop(eng);
        self.record_module_undo_labeled(before, "remove order");
        let new_len = {
            let __engine_arc = Arc::clone(&self.engine);
            let g = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            let n = g.module.orders.len();
            n
        };
        self.selected_order = idx.min(new_len.saturating_sub(1));
        self.clamp_all();
        self.set_status("Removed order");
    }

    pub fn move_order(&mut self, delta: isize) {
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let len = eng.module.orders.len();
        if len < 2 {
            drop(eng);
            return;
        }
        let idx = self.selected_order.min(len - 1) as isize;
        let ni = idx + delta;
        if ni < 0 || ni >= len as isize {
            drop(eng);
            return;
        }
        let before = eng.module.clone();
        eng.module.orders.swap(idx as usize, ni as usize);
        eng.module.arranger_swap_slots(idx as usize, ni as usize);
        eng.module.modified = true;
        drop(eng);
        self.record_module_undo_labeled(before, "move order");
        self.selected_order = ni as usize;
    }

    pub fn change_order_pattern(&mut self, delta: i32) {
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let len = eng.module.orders.len();
        if len == 0 || eng.module.patterns.is_empty() {
            drop(eng);
            return;
        }
        let idx = self.selected_order.min(len - 1);
        let cur = eng.module.orders[idx] as i32;
        let np = eng.module.patterns.len() as i32;
        let next = (cur + delta).rem_euclid(np);
        if next == cur {
            return;
        }
        let before = eng.module.clone();
        eng.module.orders[idx] = next as u16;
        eng.module.sanitize_arranger();
        eng.module.modified = true;
        drop(eng);
        self.record_module_undo_labeled(before, "change order pattern");
        self.set_status(format!("Order {:02X} assigned pattern {:02X}", idx, next));
    }

    pub fn add_new_pattern(&mut self) {
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        if eng.module.patterns.len() >= MAX_PATTERNS {
            drop(eng);
            self.set_status("Pattern limit reached (256)");
            return;
        }
        let channels = eng.module.channels;
        let idx = eng.module.patterns.len();
        let before = eng.module.clone();
        eng.module
            .patterns
            .push(Pattern::new(DEFAULT_ROWS, channels));
        if eng.module.orders.len() < MAX_ORDERS {
            let insert_at = (self.selected_order + 1).min(eng.module.orders.len());
            if eng.module.orders.len() == 1 && eng.module.orders[0] == 0 && idx == 1 {
                // Append; keeping order 0 is expected.
            }
            eng.module.arranger_insert_slot(insert_at, None);
            eng.module.orders.insert(insert_at, idx as u16);
            eng.module.sanitize_arranger();
            self.selected_order = insert_at;
        }
        eng.module.modified = true;
        drop(eng);
        self.record_module_undo_labeled(before, "new pattern");
        self.set_status(format!("Created pattern {:02X}", idx));
        self.clamp_all();
    }

    pub fn adjust_song_param(&mut self, what: &str, delta: i32) {
        let undo_label = match what {
            "speed" => "song speed",
            "bpm" => "song BPM",
            "restart" => "restart order",
            "channels" => "channel count",
            "rows" => "pattern rows",
            _ => "song setting",
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let before = eng.module.clone();
        let mut changed = false;
        match what {
            "speed" => {
                let next = (eng.module.speed as i32 + delta).clamp(1, MAX_SPEED as i32) as u16;
                if next != eng.module.speed {
                    eng.module.speed = next;
                    changed = true;
                }
            }
            "bpm" => {
                let next =
                    (eng.module.bpm as i32 + delta).clamp(MIN_BPM as i32, MAX_BPM as i32) as u16;
                if next != eng.module.bpm {
                    eng.module.bpm = next;
                    changed = true;
                }
            }
            "restart" => {
                let last = eng.module.orders.len().saturating_sub(1) as i32;
                let cur = eng.module.restart_pos as i32;
                let next = (cur + delta).clamp(0, last.max(0)) as u16;
                if next != eng.module.restart_pos {
                    eng.module.restart_pos = next;
                    changed = true;
                }
            }
            "channels" => {
                let new_ch =
                    (eng.module.channels as i32 + delta).clamp(1, MAX_CHANNELS as i32) as usize;
                if new_ch != eng.module.channels {
                    let old = eng.module.channels;
                    for pat in &mut eng.module.patterns {
                        pat.resize_channels(new_ch, old);
                    }
                    eng.module.channels = new_ch;
                    eng.module.arranger_sync();
                    eng.module.sanitize_channel_groups();
                    eng.module.sanitize_grids();
                    changed = true;
                }
            }
            "rows" => {
                let pat_idx = self.current_pattern_index(&eng.module);
                let channels = eng.module.channels;
                if let Some(pat) = eng.module.patterns.get_mut(pat_idx) {
                    let new_rows = (pat.rows as i32 + delta).clamp(1, MAX_ROWS as i32) as usize;
                    if new_rows != pat.rows {
                        pat.resize_rows(new_rows, channels);
                        changed = true;
                    }
                }
            }
            _ => {}
        }
        if changed {
            eng.module.modified = true;
        }
        let ch = eng.module.channels;
        let pat_idx = self.current_pattern_index(&eng.module);
        let rows = eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64);
        drop(eng);
        if changed {
            self.record_module_undo_labeled(before, undo_label);
        }
        if self.cursor_channel >= ch {
            self.cursor_channel = ch - 1;
        }
        if self.cursor_row >= rows {
            self.cursor_row = rows - 1;
        }
        self.clamp_all();
    }

    pub fn jam_page_count(&self, order_count: usize) -> usize {
        order_count.div_ceil(JAM_PER_PAGE).max(1)
    }

    /// Point the Jam page at the playing clip (when Jam is active) or at the
    /// selected order otherwise.
    pub fn sync_jam_page_to_focus(&mut self) {
        let (playing_jam, song_pos, len) = {
            let a = Arc::clone(&self.engine);
            let eng = a.lock().unwrap_or_else(|p| p.into_inner());
            (
                eng.playing && eng.mode == PlayMode::Jam,
                eng.song_pos,
                eng.module.orders.len().max(1),
            )
        };
        let focus = if playing_jam {
            song_pos
        } else {
            self.selected_order
        };
        let pages = self.jam_page_count(len);
        self.jam_page = (focus / JAM_PER_PAGE).min(pages - 1);
    }

    pub fn jam_change_page(&mut self, delta: i32) {
        let len = self.lock().module.orders.len().max(1);
        let pages = self.jam_page_count(len).max(1);
        let new_page = (self.jam_page as i32 + delta).clamp(0, pages as i32 - 1) as usize;
        if new_page != self.jam_page {
            if self.lock().playing && self.follow_playback {
                self.follow_playback = false;
                self.set_status(FOLLOW_PAUSED_HINT);
            }
            self.jam_page = new_page;
            self.set_status(format!("Jam page {}/{}", new_page + 1, pages));
        }
    }

    pub fn jam_clip(&mut self, order: usize, immediate: bool) {
        let len = self.lock().module.orders.len().max(1);
        let target = order.min(len - 1);
        let pages = self.jam_page_count(len);
        let already_jam = {
            let a = Arc::clone(&self.engine);
            let eng = a.lock().unwrap_or_else(|p| p.into_inner());
            eng.playing && eng.mode == PlayMode::Jam
        };
        if already_jam && !immediate {
            let a = Arc::clone(&self.engine);
            let mut eng = a.lock().unwrap_or_else(|p| p.into_inner());
            eng.queue_jam_order(target);
            drop(eng);
            let pat = self.lock().module.pattern_for_order(target);
            self.set_status(format!(
                "Queued clip {:02X} (pattern {:02X}) for next pattern boundary",
                target, pat
            ));
        } else {
            let a = Arc::clone(&self.engine);
            let mut eng = a.lock().unwrap_or_else(|p| p.into_inner());
            eng.stop();
            eng.play_jam(target);
            drop(eng);
            self.selected_order = target;
            self.jam_page = (target / JAM_PER_PAGE).min(pages - 1);
            self.follow_playback = true;
            let pat = self.lock().module.pattern_for_order(target);
            self.set_status(format!(
                "Jam: playing clip {:02X} (pattern {:02X})",
                target, pat
            ));
        }
    }

    /// Preview a note in the Jam screen using the scale-lock settings.
    pub fn jam_preview_note(&mut self, raw_note: u8) {
        let note = if self.jam_scale_lock {
            snap_note_to_scale(raw_note, self.jam_root, self.jam_scale)
        } else {
            raw_note
        };
        self.jam_last_note = Some(note);
        let a = Arc::clone(&self.engine);
        let mut eng = a.lock().unwrap_or_else(|p| p.into_inner());
        eng.preview_note_on(self.selected_instrument, note);
        drop(eng);
        self.sample_preview_active = false;
        self.preview_active = true;
        self.preview_note = Some(note);
        self.midi_preview_owned = false;
    }
}
