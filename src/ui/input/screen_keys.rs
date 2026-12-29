//! Instrument, sample, orders, jam, tutorial, arranger, and GRID key handlers.

use super::*;

impl App {
    pub(super) fn handle_instrument_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        if ctrl {
            return;
        }
        // Sidebar group-header shortcuts are scoped to the Instrument screen so
        // selecting a group header cannot hijack Pattern/Sample/GRID keys.
        if let Some(_gi) = self.selected_instrument_group {
            match key {
                Key::Enter | Key::Space => {
                    self.execute_action(Action::InstrumentGroupToggleSelected);
                    return;
                }
                Key::Delete | Key::Backspace => {
                    self.execute_action(Action::InstrumentGroupRemoveSelected);
                    return;
                }
                Key::R if !shift => {
                    self.execute_action(Action::InstrumentGroupRenameSelected);
                    return;
                }
                Key::Up
                | Key::Down
                | Key::Left
                | Key::Right
                | Key::PageUp
                | Key::PageDown
                | Key::Home
                | Key::End
                | Key::Tab => {
                    self.selected_instrument_group = None;
                }
                _ => {}
            }
        }
        if self.selected_field.is_some() {
            match key {
                Key::Enter | Key::Escape => {
                    self.num_edit = None;
                    self.selected_field = None;
                }
                Key::Backspace => self.num_field_backspace(),
                Key::Tab => {
                    self.num_edit = None;
                    self.selected_field = None;
                    self.env_edit = match self.env_edit {
                        EnvKind::Vol => EnvKind::Pan,
                        EnvKind::Pan => EnvKind::Vol,
                    };
                    self.env_point_sel = None;
                }
                Key::Delete => {
                    self.delete_selected_env_point();
                }
                _ => {
                    if let Some(c) = key_to_char(key, false) {
                        if c.is_ascii_hexdigit() || c == '-' {
                            self.num_field_input(c.to_ascii_uppercase());
                        }
                    }
                }
            }
            return;
        }
        if key == Key::Space {
            self.toggle_sample_preview();
            return;
        }
        if key == Key::PageUp || key == Key::PageDown {
            self.instrument_set_tab(1 - self.instrument_tab.index());
            return;
        }
        // Piano keys preview the selected instrument; envelope shortcuts use Shift
        // because plain S/V/E (and others) are musical keys.
        if shift {
            if let Some(c) = key_letter(key) {
                let handled = match c {
                    'V' => {
                        self.instrument_set_tab(0);
                        self.env_edit = EnvKind::Vol;
                        self.env_point_sel = None;
                        true
                    }
                    'P' => {
                        self.instrument_set_tab(0);
                        self.env_edit = EnvKind::Pan;
                        self.env_point_sel = None;
                        true
                    }
                    'E' => {
                        self.instrument_set_tab(0);
                        self.env_toggle_flag(self.env_edit, EnvelopeFlag::On as u8);
                        true
                    }
                    'S' => {
                        self.instrument_set_tab(0);
                        self.env_toggle_flag(self.env_edit, EnvelopeFlag::Sustain as u8);
                        true
                    }
                    'L' => {
                        self.instrument_set_tab(0);
                        self.env_toggle_flag(self.env_edit, EnvelopeFlag::Loop as u8);
                        true
                    }
                    _ => false,
                };
                if handled {
                    return;
                }
            }
        }
        if self.preview_piano_key(key) {
            return;
        }
        if key == Key::Enter {
            self.open_selected_layer_editor();
            return;
        }
        match key {
            Key::Tab => {
                self.env_edit = match self.env_edit {
                    EnvKind::Vol => EnvKind::Pan,
                    EnvKind::Pan => EnvKind::Vol,
                };
                self.env_point_sel = None;
            }
            Key::Delete => {
                if self.env_point_sel.is_some() {
                    self.delete_selected_env_point();
                } else {
                    self.request_remove_instrument();
                }
            }
            Key::Backspace => self.delete_selected_env_point(),
            _ => {}
        }
    }

    pub fn delete_selected_env_point(&mut self) {
        let Some(idx) = self.env_point_sel else {
            return;
        };
        let ins_idx = (self.selected_instrument - 1) as usize;
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let can_remove = eng
            .module
            .instruments
            .get(ins_idx)
            .map(|ins| {
                let env = match self.env_edit {
                    EnvKind::Vol => &ins.vol_env,
                    EnvKind::Pan => &ins.pan_env,
                };
                env.points.len() > 2 && idx < env.points.len()
            })
            .unwrap_or(false);
        let before = if can_remove {
            Some(eng.module.clone())
        } else {
            None
        };
        if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
            let env = match self.env_edit {
                EnvKind::Vol => &mut ins.vol_env,
                EnvKind::Pan => &mut ins.pan_env,
            };
            if can_remove {
                env.points.remove(idx);
                let last = env.points.len().saturating_sub(1) as u8;
                env.sustain = env.sustain.min(last);
                env.loop_start = env.loop_start.min(last);
                env.loop_end = env.loop_end.clamp(env.loop_start, last);
                eng.module.modified = true;
            }
        }
        drop(eng);
        if let Some(before) = before {
            self.record_module_undo_labeled(before, "delete envelope point");
        }
        self.env_point_sel = None;
    }

    // ---- Sample editor keys -------------------------------------------------

    pub(super) fn handle_sample_key(&mut self, key: Key, _shift: bool, ctrl: bool) {
        if ctrl {
            return;
        }
        if self.selected_field.is_some() {
            match key {
                Key::Enter | Key::Escape => {
                    self.num_edit = None;
                    self.selected_field = None;
                }
                Key::Backspace => self.num_field_backspace(),
                Key::Tab => {
                    self.num_edit = None;
                    self.selected_field = None;
                    self.execute_action(Action::SampleNext);
                }
                _ => {
                    if let Some(c) = key_to_char(key, false) {
                        if c.is_ascii_hexdigit() || c == '-' {
                            self.num_field_input(c.to_ascii_uppercase());
                        }
                    }
                }
            }
            return;
        }
        if key == Key::Space {
            self.toggle_sample_preview();
            return;
        }
        match key {
            Key::Minus | Key::NumPadMinus => {
                self.sample_zoom_step(-1);
                return;
            }
            Key::Equal | Key::NumPadPlus => {
                self.sample_zoom_step(1);
                return;
            }
            Key::Key0 | Key::NumPad0 => {
                self.sample_zoom_fit();
                return;
            }
            Key::LeftBracket => {
                self.sample_scroll_view(-1);
                return;
            }
            Key::RightBracket => {
                self.sample_scroll_view(1);
                return;
            }
            Key::PageUp => {
                let n = SampleTab::ALL.len();
                self.sample_set_tab((self.sample_tab.index() + n - 1) % n);
                return;
            }
            Key::PageDown => {
                let n = SampleTab::ALL.len();
                self.sample_set_tab((self.sample_tab.index() + 1) % n);
                return;
            }
            _ => {}
        }
        if self.preview_sample_piano_key(key) {
            return;
        }
        match key {
            Key::Left => self.execute_action(Action::SamplePrev),
            Key::Right => self.execute_action(Action::SampleNext),
            Key::Tab => self.execute_action(Action::SampleNext),
            Key::Delete | Key::Backspace => self.wave_sel = None,
            _ => {}
        }
    }

    // ---- Orders screen keys -------------------------------------------------

    pub(super) fn handle_orders_key(&mut self, key: Key, _shift: bool, ctrl: bool) {
        let order_len = self.lock().module.orders.len().max(1);
        match key {
            Key::Up => {
                if ctrl {
                    self.move_order(-1);
                } else if self.selected_order > 0 {
                    self.select_order(self.selected_order - 1);
                } else {
                    self.select_order(order_len - 1);
                }
            }
            Key::Down => {
                if ctrl {
                    self.move_order(1);
                } else {
                    self.select_order((self.selected_order + 1) % order_len);
                }
            }
            Key::PageUp => {
                self.select_order(self.selected_order.saturating_sub(ORDERS_VISIBLE));
            }
            Key::PageDown => {
                self.select_order((self.selected_order + ORDERS_VISIBLE).min(order_len - 1));
            }
            Key::Home => self.select_order(0),
            Key::End => self.select_order(order_len - 1),
            Key::Left => self.change_order_pattern(-1),
            Key::Right => self.change_order_pattern(1),
            Key::Insert => self.add_order(),
            Key::Delete => self.remove_order(),
            Key::Space => {
                if self.lock().playing {
                    self.execute_action(Action::Stop);
                } else {
                    self.execute_action(Action::PlaySong);
                }
            }
            _ => {}
        }
    }

    // ---- Live Jam keys ------------------------------------------------------

    pub(super) fn handle_jam_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        let order_len = self.lock().module.orders.len().max(1);
        if ctrl {
            // Ctrl+1..0 queue clips 01..10 on the current page (Ctrl+Shift launches immediately),
            // leaving the full two-octave tracker piano keyboard (incl. 2/3/5/6/7/9/0) untouched.
            let slot = match key {
                Key::Key1 => Some(0),
                Key::Key2 => Some(1),
                Key::Key3 => Some(2),
                Key::Key4 => Some(3),
                Key::Key5 => Some(4),
                Key::Key6 => Some(5),
                Key::Key7 => Some(6),
                Key::Key8 => Some(7),
                Key::Key9 => Some(8),
                Key::Key0 => Some(9),
                _ => None,
            };
            if let Some(s) = slot {
                let target = self.jam_page * JAM_PER_PAGE + s;
                if target < order_len {
                    self.jam_clip(target, shift);
                }
            }
            return;
        }
        if shift {
            match key {
                Key::Q => {
                    self.execute_action(Action::JamQuantizeCycle);
                    return;
                }
                Key::C => {
                    self.execute_action(Action::JamAutoChainToggle);
                    return;
                }
                Key::R => {
                    self.execute_action(Action::JamCaptureToggle);
                    return;
                }
                Key::A => {
                    self.execute_action(Action::JamCaptureCommit);
                    return;
                }
                _ => {}
            }
        }
        match key {
            Key::Tab => {
                self.execute_action(Action::JamViewToggle);
                return;
            }
            Key::Space => {
                let playing_jam = {
                    let a = Arc::clone(&self.engine);
                    let eng = a.lock().unwrap_or_else(|p| p.into_inner());
                    eng.playing && eng.mode == PlayMode::Jam
                };
                if playing_jam {
                    self.execute_action(Action::Stop);
                } else {
                    self.execute_action(Action::JamPlaySelected);
                }
                return;
            }
            Key::Enter => {
                let o = self.selected_order;
                self.jam_clip(o, shift);
                return;
            }
            Key::Up | Key::Down => {
                if self.lock().playing && self.follow_playback {
                    self.follow_playback = false;
                    self.set_status(FOLLOW_PAUSED_HINT);
                }
                let next = if key == Key::Up {
                    if self.selected_order > 0 {
                        self.selected_order - 1
                    } else {
                        order_len - 1
                    }
                } else {
                    (self.selected_order + 1) % order_len
                };
                self.select_order(next);
                let pages = self.jam_page_count(order_len);
                self.jam_page = (self.selected_order / JAM_PER_PAGE).min(pages - 1);
                return;
            }
            Key::Left => {
                if self.jam_stems_mode {
                    self.scroll_channel = self.scroll_channel.saturating_sub(1);
                } else {
                    self.execute_action(Action::JamPagePrev);
                }
                return;
            }
            Key::Right => {
                if self.jam_stems_mode {
                    let chs = self.lock().module.channels;
                    let max_scroll = chs.saturating_sub(JAM_STEMS_COLS);
                    self.scroll_channel = (self.scroll_channel + 1).min(max_scroll);
                } else {
                    self.execute_action(Action::JamPageNext);
                }
                return;
            }
            Key::LeftBracket => {
                self.octave = self.octave.saturating_sub(1);
                self.set_status(format!("Jam octave {}", self.octave));
                return;
            }
            Key::RightBracket => {
                self.octave = (self.octave + 1).min(7);
                self.set_status(format!("Jam octave {}", self.octave));
                return;
            }
            _ => {}
        }
        if let Some(semi) = piano_key_semitone(key) {
            let raw = 1 + self.octave as i32 * 12 + semi;
            if raw <= 96 {
                self.jam_preview_note(raw as u8);
            }
        }
    }

    // ---- Dialog keys --------------------------------------------------------

    pub(super) fn handle_tutorial_key(&mut self, key: Key) {
        let total = tutorial::step_count();
        if total == 0 {
            return;
        }
        match key {
            Key::Left | Key::Up | Key::PageUp => self.execute_action(Action::TutorialPrev),
            Key::Right | Key::Down | Key::PageDown | Key::Space | Key::Enter => {
                self.execute_action(Action::TutorialNext)
            }
            Key::Home => self.tutorial_step = 0,
            Key::End => self.tutorial_step = total - 1,
            _ => {}
        }
    }

    pub(super) fn handle_arranger_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        let (len, channels) = {
            let eng = self.lock();
            (eng.module.orders.len().max(1), eng.module.channels.max(1))
        };
        if ctrl {
            match key {
                Key::Up => self.execute_action(Action::OrderMoveUp),
                Key::Down => self.execute_action(Action::OrderMoveDown),
                Key::Delete => self.execute_action(Action::OrderRemove),
                _ => {}
            }
            return;
        }
        match key {
            Key::Up => self.select_arranger_slot(self.selected_order.saturating_sub(1)),
            Key::Down => self.select_arranger_slot((self.selected_order + 1).min(len - 1)),
            Key::PageUp => {
                self.select_arranger_slot(self.selected_order.saturating_sub(ARR_VISIBLE))
            }
            Key::PageDown => {
                self.select_arranger_slot((self.selected_order + ARR_VISIBLE).min(len - 1))
            }
            Key::Home => self.select_arranger_slot(0),
            Key::End => self.select_arranger_slot(len - 1),
            Key::Left | Key::Tab if shift => {
                self.cursor_channel = if self.cursor_channel == 0 {
                    channels - 1
                } else {
                    self.cursor_channel - 1
                };
                self.ensure_cursor_visible();
            }
            Key::Right | Key::Tab => {
                self.cursor_channel = (self.cursor_channel + 1) % channels;
                self.ensure_cursor_visible();
            }
            Key::Enter => self.open_lane_picker(),
            Key::Delete | Key::Backspace => self.arranger_clear_lane(),
            Key::O => self.arranger_off_lane(),
            Key::U => self.arranger_materialize_slot(),
            Key::Insert => self.execute_action(Action::OrderAdd),
            _ => {}
        }
    }

    pub(super) fn handle_grid_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        if ctrl {
            return;
        }
        let show_setup = {
            let eng = self.lock();
            self.grid_setup_visible(&eng.module)
        };
        if show_setup {
            match key {
                Key::Left => self.grid_target_step(-1),
                Key::Right => self.grid_target_step(1),
                Key::Home => self.grid_target_auto(),
                Key::R => self.open_audio_record_for_grid(),
                Key::S => self.grid_slice_selected_sample(),
                Key::C => self.open_grid_sid_picker(),
                Key::A => self.create_grid_loom3_acid(),
                Key::L => self.open_grid_loom3_preset_picker(),
                _ => {}
            }
            return;
        }
        let acid_active = {
            let eng = self.lock();
            self.grid_acid_view_active(&eng.module)
        };
        if acid_active {
            match key {
                Key::Left => {
                    self.grid_row = if self.grid_row == 0 {
                        crate::grid::GRID_STEPS - 1
                    } else {
                        self.grid_row - 1
                    };
                }
                Key::Right => {
                    self.grid_row = (self.grid_row + 1) % crate::grid::GRID_STEPS;
                }
                Key::Up => self.grid_acid_step_note(self.grid_row, if shift { 12 } else { 1 }),
                Key::Down => self.grid_acid_step_note(self.grid_row, if shift { -12 } else { -1 }),
                Key::Enter if shift => self.open_grid_fx_assist(),
                Key::Enter => self.grid_acid_cycle_gate(self.grid_row),
                Key::Delete | Key::Backspace => self.grid_acid_set_gate_off(self.grid_row),
                Key::A if shift => self.grid_acid_toggle_accent(self.grid_row),
                Key::S if shift => self.grid_acid_toggle_slide(self.grid_row),
                Key::I => self.open_grid_acid_preset_picker(),
                Key::K => self.toggle_grid_key_jam(),
                Key::PageUp => self.grid_page_step(-1),
                Key::PageDown => self.grid_page_step(1),
                Key::LeftBracket => {
                    self.octave = self.octave.saturating_sub(1);
                    self.set_status(format!("ACID note octave {}", self.octave));
                }
                Key::RightBracket => {
                    self.octave = (self.octave + 1).min(7);
                    self.set_status(format!("ACID note octave {}", self.octave));
                }
                Key::Tab => self.grid_cycle_grid(if shift { -1 } else { 1 }),
                _ => {
                    if let Some(semi) = piano_key_semitone(key) {
                        let raw = 1 + self.octave as i32 * 12 + semi;
                        if raw <= 96 {
                            if self.grid_key_jam {
                                let note = self.grid_preview_snapped_note(raw as u8);
                                self.grid_acid_audition_note(note);
                                self.set_status(format!(
                                    "KEY JAM {} - Loom3 preview only (K toggles write + play)",
                                    note_to_string(note)
                                ));
                            } else if let Some(note) =
                                self.grid_acid_set_note(self.grid_row, raw as u8, true)
                            {
                                self.grid_acid_audition_note(note);
                            }
                        } else {
                            self.set_status("Note above B-7 - lower the octave with [ ]");
                        }
                    }
                }
            }
            return;
        }
        // Root-note latch: the next piano key sets the selected column's
        // default note; [ ] change the octave; Esc cancels globally.
        if self.grid_note_latch {
            if let Some(semi) = piano_key_semitone(key) {
                let raw = 1 + self.octave as i32 * 12 + semi;
                if raw <= 96 {
                    if let Some(note) = self.grid_apply_root_note(raw as u8) {
                        self.grid_step_audition_note(note);
                    }
                } else {
                    self.set_status("Note above B-7 - lower the octave with [ ]");
                }
                return;
            }
            match key {
                Key::LeftBracket => {
                    self.octave = self.octave.saturating_sub(1);
                    self.set_status(format!("GRID root note octave {}", self.octave));
                    return;
                }
                Key::RightBracket => {
                    self.octave = (self.octave + 1).min(7);
                    self.set_status(format!("GRID root note octave {}", self.octave));
                    return;
                }
                _ => {
                    self.grid_note_latch = false;
                }
            }
        }
        let delta = match key {
            Key::Up => Some((-1, 0)),
            Key::Down => Some((1, 0)),
            Key::Left => Some((0, -1)),
            Key::Right => Some((0, 1)),
            _ => None,
        };
        if let Some((dr, dc)) = delta {
            if shift {
                if self.grid_sel.is_none() {
                    let (col, row) = (self.grid_col, self.grid_row);
                    self.grid_sel = Some(GridSelection {
                        anchor_col: col,
                        anchor_row: row,
                        col,
                        row,
                    });
                }
                self.grid_move_selection(dr, dc);
                if let Some(sel) = self.grid_sel.as_mut() {
                    sel.col = self.grid_col;
                    sel.row = self.grid_row;
                }
            } else {
                self.grid_sel = None;
                self.grid_move_selection(dr, dc);
            }
            return;
        }
        // Piano keys write real notes into the cursor step and audition them
        // through the selected paint/column sound (or only audition in KEY JAM).
        if let Some(semi) = piano_key_semitone(key) {
            let raw = 1 + self.octave as i32 * 12 + semi;
            if raw > 96 {
                self.set_status("Note above B-7 - lower the octave with [ ]");
                return;
            }
            if self.grid_key_jam {
                let note = self.grid_preview_snapped_note(raw as u8);
                self.grid_step_audition_note(note);
                self.set_status(format!(
                    "KEY JAM {} - GRID preview only (K toggles write + play)",
                    note_to_string(note)
                ));
            } else if let Some(note) = self.grid_set_step_note(raw as u8) {
                self.grid_step_audition_note(note);
            }
            return;
        }
        match key {
            Key::Enter if shift => {
                self.open_grid_fx_assist();
            }
            Key::Enter => {
                let (col, row) = (self.grid_col, self.grid_row);
                self.grid_toggle_step(col, row);
            }
            Key::K => self.toggle_grid_key_jam(),
            Key::A if shift => self.grid_toggle_selected_accent(),
            Key::S if shift => self.grid_toggle_selected_slide(),
            Key::Minus | Key::NumPadMinus => self.grid_adjust_velocity(-1),
            Key::Equal | Key::NumPadPlus => self.grid_adjust_velocity(1),
            Key::LeftBracket => {
                self.octave = self.octave.saturating_sub(1);
                self.set_status(format!("GRID note octave {}", self.octave));
            }
            Key::RightBracket => {
                self.octave = (self.octave + 1).min(7);
                self.set_status(format!("GRID note octave {}", self.octave));
            }
            Key::F => self.grid_flip_selection(),
            Key::O => self.grid_invert_selection(),
            Key::I => self.grid_open_picker(self.grid_col),
            Key::Insert => self.grid_append_column(),
            Key::Delete | Key::Backspace => self.grid_clear_selection_or_cursor(),
            Key::PageUp => self.grid_page_step(-1),
            Key::PageDown => self.grid_page_step(1),
            Key::Tab => self.grid_cycle_grid(if shift { -1 } else { 1 }),
            _ => {}
        }
    }
}
