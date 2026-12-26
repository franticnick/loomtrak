//! Pattern editor keyboard and cell-entry handlers.

use super::*;

impl App {
    pub(super) fn handle_pattern_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        if ctrl {
            return;
        }
        if let Some(_gi) = self.selected_group {
            match key {
                Key::Enter | Key::Space => {
                    self.execute_action(Action::GroupToggleSelected);
                    return;
                }
                Key::Delete | Key::Backspace => {
                    self.execute_action(Action::GroupRemoveSelected);
                    return;
                }
                Key::R => {
                    self.execute_action(Action::GroupRenameSelected);
                    return;
                }
                Key::Left
                | Key::Right
                | Key::Up
                | Key::Down
                | Key::PageUp
                | Key::PageDown
                | Key::Home
                | Key::End
                | Key::Tab => {
                    self.selected_group = None;
                }
                _ => return,
            }
        }
        let (rows, channels, lanes, visible_channels) = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            (
                eng.module
                    .pattern_at(self.current_pattern_index(&eng.module))
                    .map(|p| p.rows)
                    .unwrap_or(64),
                eng.module.channels.max(1),
                eng.module.pattern_lanes(),
                eng.module.visible_pattern_channels(),
            )
        };
        let cursor_visible = lanes
            .iter()
            .any(|lane| matches!(lane, PatternLane::Channel(ch) if *ch == self.cursor_channel));
        if !cursor_visible {
            self.set_status("All channels are collapsed - expand a group header to edit");
            return;
        }
        if key == Key::Enter {
            self.open_fx_assist();
            return;
        }
        // Live recording: while playing with REC armed, note keys write at the
        // playing row regardless of the cursor column and do not advance it.
        if self.live_recording_active() {
            if let Some(semi) = piano_key_semitone(key) {
                let raw = 1 + self.octave as i32 * 12 + semi;
                if raw > 96 {
                    return;
                }
                let note = {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    let note = eng.module.snap_note(raw as u8);
                    eng.preview_note_on(self.selected_instrument, note);
                    note
                };
                self.sample_preview_active = false;
                self.preview_active = true;
                self.preview_note = Some(note);
                self.midi_preview_owned = false;
                self.record_live_note(note, LiveNoteSource::Keyboard);
                return;
            }
            if matches!(key, Key::Key1 | Key::Backquote | Key::Backspace) {
                self.record_live_note_off_at_playhead();
                return;
            }
        }
        // Shift+Left/Right extends the block selection by whole visible channels.
        if shift && matches!(key, Key::Left | Key::Right) {
            self.begin_pattern_selection();
            let dir = if key == Key::Left { -1 } else { 1 };
            self.cursor_channel = step_visible_channel(&visible_channels, self.cursor_channel, dir);
            self.update_pattern_selection();
            self.ensure_cursor_visible();
            return;
        }
        match key {
            Key::Up => {
                if shift {
                    self.begin_pattern_selection();
                } else {
                    self.clear_pattern_block();
                }
                if self.cursor_row > 0 {
                    self.cursor_row -= 1;
                } else {
                    self.cursor_row = rows.saturating_sub(1);
                }
                if shift {
                    self.update_pattern_selection();
                }
                self.ensure_cursor_visible();
                if !shift {
                    self.preview_cursor_pattern_cell();
                }
                return;
            }
            Key::Down => {
                if shift {
                    self.begin_pattern_selection();
                } else {
                    self.clear_pattern_block();
                }
                self.cursor_row = (self.cursor_row + 1) % rows.max(1);
                if shift {
                    self.update_pattern_selection();
                }
                self.ensure_cursor_visible();
                if !shift {
                    self.preview_cursor_pattern_cell();
                }
                return;
            }
            Key::PageUp => {
                if shift {
                    self.begin_pattern_selection();
                } else {
                    self.clear_pattern_block();
                }
                let step = 16.min(rows);
                self.cursor_row = self.cursor_row.saturating_sub(step);
                if shift {
                    self.update_pattern_selection();
                }
                self.ensure_cursor_visible();
                if !shift {
                    self.preview_cursor_pattern_cell();
                }
                return;
            }
            Key::PageDown => {
                if shift {
                    self.begin_pattern_selection();
                } else {
                    self.clear_pattern_block();
                }
                let step = 16.min(rows);
                self.cursor_row = (self.cursor_row + step).min(rows.saturating_sub(1));
                if shift {
                    self.update_pattern_selection();
                }
                self.ensure_cursor_visible();
                if !shift {
                    self.preview_cursor_pattern_cell();
                }
                return;
            }
            Key::Home => {
                if shift {
                    self.begin_pattern_selection();
                } else {
                    self.clear_pattern_block();
                }
                self.cursor_row = 0;
                if shift {
                    self.update_pattern_selection();
                }
                self.ensure_cursor_visible();
                if !shift {
                    self.preview_cursor_pattern_cell();
                }
                return;
            }
            Key::End => {
                if shift {
                    self.begin_pattern_selection();
                } else {
                    self.clear_pattern_block();
                }
                self.cursor_row = rows.saturating_sub(1);
                if shift {
                    self.update_pattern_selection();
                }
                self.ensure_cursor_visible();
                if !shift {
                    self.preview_cursor_pattern_cell();
                }
                return;
            }
            Key::Tab => {
                self.clear_pattern_block();
                let dir = if shift { -1 } else { 1 };
                self.cursor_channel =
                    step_visible_channel(&visible_channels, self.cursor_channel, dir);
                self.ensure_cursor_visible();
                return;
            }
            Key::Left => {
                self.clear_pattern_block();
                if self.cursor_pos > 0 {
                    self.cursor_pos -= 1;
                } else {
                    self.cursor_channel =
                        step_visible_channel(&visible_channels, self.cursor_channel, -1);
                    self.cursor_pos = 7;
                }
                let _ = (channels, &lanes);
                self.ensure_cursor_visible();
                return;
            }
            Key::Right => {
                self.clear_pattern_block();
                if self.cursor_pos < 7 {
                    self.cursor_pos += 1;
                } else {
                    self.cursor_channel =
                        step_visible_channel(&visible_channels, self.cursor_channel, 1);
                    self.cursor_pos = 0;
                }
                let _ = (channels, &lanes);
                self.ensure_cursor_visible();
                return;
            }
            Key::LeftBracket | Key::Minus => {
                self.octave = self.octave.saturating_sub(1);
                self.set_status(format!("Octave {}", self.octave));
                return;
            }
            Key::RightBracket | Key::Equal => {
                self.octave = (self.octave + 1).min(7);
                self.set_status(format!("Octave {}", self.octave));
                return;
            }
            Key::Insert => {
                if self.edit_mode {
                    self.insert_pattern_row();
                }
                return;
            }
            Key::Delete => {
                if self.edit_mode {
                    if shift {
                        self.delete_pattern_row();
                    } else if self.pattern_sel.is_some() {
                        self.pattern_clear_selection();
                    } else {
                        self.clear_current_cell();
                    }
                }
                return;
            }
            _ => {}
        }

        // Cursor position 0: note column.
        if self.cursor_pos == 0 {
            if let Some(semi) = piano_key_semitone(key) {
                let raw = 1 + self.octave as i32 * 12 + semi;
                if raw > 96 {
                    return;
                }
                let note = {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    let note = eng.module.snap_note(raw as u8);
                    eng.preview_note_on(self.selected_instrument, note);
                    note
                };
                self.sample_preview_active = false;
                self.preview_active = true;
                self.preview_note = Some(note);
                self.midi_preview_owned = false;
                if self.edit_mode {
                    if self.step_entry_allowed() {
                        self.write_note_at_cursor(note);
                    } else if !self.live_record {
                        self.set_status("Playback: keys audition only - press REC to record live");
                    }
                }
                return;
            }
            if key == Key::Key1 || key == Key::Backquote || key == Key::Backspace {
                if self.edit_mode {
                    if self.step_entry_allowed() {
                        self.write_note_off_at_cursor();
                    } else if !self.live_record {
                        self.set_status("Playback: keys audition only - press REC to record live");
                    }
                }
                return;
            }
            return;
        }

        // Instrument column positions 1..=2.
        if self.cursor_pos == 1 || self.cursor_pos == 2 {
            if let Some(d) = key_hex_digit(key) {
                if self.edit_mode {
                    self.edit_instrument_digit(self.cursor_pos, d);
                }
            }
            return;
        }

        // Volume column positions 3 (command/first char) and 4 (second char).
        if self.cursor_pos == 3 || self.cursor_pos == 4 {
            if self.edit_mode {
                if self.cursor_pos == 3 {
                    if let Some(d) = key_hex_digit(key) {
                        if d <= 4 {
                            self.edit_volume_digit(3, d);
                            self.cursor_pos = 4;
                            return;
                        }
                    }
                    if let Some(letter) = key_letter(key) {
                        self.edit_volume_command(letter);
                    }
                    return;
                } else if let Some(d) = key_hex_digit(key) {
                    self.edit_volume_digit(4, d);
                }
            }
            return;
        }

        // Effect command position 5.
        if self.cursor_pos == 5 {
            if let Some(ch) =
                key_letter(key).or_else(|| key_hex_digit(key).map(|d| (b'0' + d) as char))
            {
                if let Some(effect) = effect_from_char(ch) {
                    if self.edit_mode {
                        self.edit_effect_command(effect);
                    }
                }
            }
            return;
        }

        // Effect parameter positions 6..=7.
        if self.cursor_pos == 6 || self.cursor_pos == 7 {
            if let Some(d) = key_hex_digit(key) {
                if self.edit_mode {
                    self.edit_effect_param_digit(self.cursor_pos, d);
                }
            }
        }
    }

    pub(super) fn clear_current_cell(&mut self) {
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(pat) = eng.module.patterns.get(pat_idx).cloned() {
            let cur = pat.get(self.cursor_row, self.cursor_channel, eng.module.channels);
            if cur.is_empty() && !cur.has_sid_automation() {
                return;
            }
            self.push_undo_labeled(pat_idx, &pat, "clear cell");
            let channels = eng.module.channels;
            if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
                if let Some(cell) = p.get_mut(self.cursor_row, self.cursor_channel, channels) {
                    cell.clear();
                }
            }
            eng.module.modified = true;
        }
    }

    pub(super) fn write_note_at_cursor(&mut self, note: u8) {
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let notes: Vec<u8> = if self.chord_mode {
            self.chord_notes_for(note)
        } else {
            vec![note]
        };
        if notes.is_empty() {
            return;
        }
        let ins = self.selected_instrument;
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels.max(1);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        if self.cursor_row >= pat.rows {
            return;
        }
        let ch0 = self.cursor_channel.min(channels - 1);
        self.push_undo_labeled(pat_idx, &pat, "step entry");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            for (i, &n) in notes.iter().enumerate() {
                let ch = ch0 + i;
                if ch >= channels {
                    break;
                }
                if let Some(cell) = p.get_mut(self.cursor_row, ch, channels) {
                    cell.clear_sid_automation();
                    cell.note = n;
                    cell.instrument = ins;
                }
            }
        }
        eng.module.modified = true;
        let rows = eng
            .module
            .patterns
            .get(pat_idx)
            .map(|p| p.rows)
            .unwrap_or(64);
        drop(eng);
        self.advance_cursor_after_entry(rows);
    }

    pub(super) fn write_note_off_at_cursor(&mut self) {
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let width = if self.chord_mode {
            self.chord_width()
        } else {
            1
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels.max(1);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        if self.cursor_row >= pat.rows {
            return;
        }
        let ch0 = self.cursor_channel.min(channels - 1);
        self.push_undo_labeled(pat_idx, &pat, "note off");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            for i in 0..width {
                let ch = ch0 + i;
                if ch >= channels {
                    break;
                }
                if let Some(cell) = p.get_mut(self.cursor_row, ch, channels) {
                    cell.clear_sid_automation();
                    cell.note = NOTE_OFF;
                    cell.instrument = 0;
                }
            }
        }
        eng.module.modified = true;
        let rows = eng
            .module
            .patterns
            .get(pat_idx)
            .map(|p| p.rows)
            .unwrap_or(64);
        drop(eng);
        self.advance_cursor_after_entry(rows);
    }

    pub(super) fn edit_instrument_digit(&mut self, pos: usize, d: u8) {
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
        self.push_undo_labeled(pat_idx, &pat, "edit instrument");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            if let Some(cell) = p.get_mut(self.cursor_row, self.cursor_channel, channels) {
                let old = cell.instrument;
                let mut new = if pos == 1 {
                    (d << 4) | (old & 0x0F)
                } else {
                    (old & 0xF0) | d
                };
                if new > MAX_INSTRUMENTS as u8 {
                    new = MAX_INSTRUMENTS as u8;
                }
                cell.clear_sid_automation();
                cell.instrument = new;
            }
        }
        eng.module.modified = true;
        drop(eng);
        if pos == 1 {
            self.cursor_pos = 2;
        }
    }

    pub(super) fn edit_volume_command(&mut self, letter: char) {
        let base: Option<u8> = match letter {
            'V' => Some(0x10),
            'D' => Some(0x60),
            'U' => Some(0x70),
            'F' => Some(0x80),
            'G' => Some(0x90),
            'S' => Some(0xA0),
            'W' => Some(0xB0),
            'P' => Some(0xC0),
            'L' => Some(0xD0),
            'R' => Some(0xE0),
            'T' => Some(0xF0),
            _ => None,
        };
        let Some(base) = base else { return };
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
        self.push_undo_labeled(pat_idx, &pat, "edit volume");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            if let Some(cell) = p.get_mut(self.cursor_row, self.cursor_channel, channels) {
                let low = cell.volume & 0x0F;
                cell.clear_sid_automation();
                cell.volume = base | low;
            }
        }
        eng.module.modified = true;
        drop(eng);
        self.cursor_pos = 4;
    }

    pub(super) fn edit_volume_digit(&mut self, pos: usize, d: u8) {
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
        self.push_undo_labeled(pat_idx, &pat, "edit volume");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            if let Some(cell) = p.get_mut(self.cursor_row, self.cursor_channel, channels) {
                cell.clear_sid_automation();
                let old = cell.volume;
                if old & 0xF0 == 0 {
                    // Empty volume column: hex input starts a set-volume command.
                    let vol = if pos == 3 {
                        (d << 4).min(0x40)
                    } else {
                        d.min(0x40)
                    };
                    cell.volume = 0x10 + vol;
                } else if (0x10..=0x50).contains(&old) {
                    let curv = old - 0x10;
                    let mut nv = if pos == 3 {
                        (d << 4) | (curv & 0x0F)
                    } else {
                        (curv & 0xF0) | d
                    };
                    if nv > 0x40 {
                        nv = 0x40;
                    }
                    cell.volume = 0x10 + nv;
                } else if pos == 4 {
                    cell.volume = (old & 0xF0) | (d & 0x0F);
                }
            }
        }
        eng.module.modified = true;
        drop(eng);
        if pos == 3 {
            self.cursor_pos = 4;
        }
    }

    pub(super) fn edit_effect_command(&mut self, effect: u8) {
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
        self.push_undo_labeled(pat_idx, &pat, "edit effect");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            if let Some(cell) = p.get_mut(self.cursor_row, self.cursor_channel, channels) {
                cell.clear_sid_automation();
                cell.effect = effect;
                if effect == 0 && cell.param == 0 {
                    // still empty; fine
                }
            }
        }
        eng.module.modified = true;
        drop(eng);
        self.cursor_pos = 6;
    }

    pub(super) fn edit_effect_param_digit(&mut self, pos: usize, d: u8) {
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
        self.push_undo_labeled(pat_idx, &pat, "edit effect");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            if let Some(cell) = p.get_mut(self.cursor_row, self.cursor_channel, channels) {
                cell.clear_sid_automation();
                let old = cell.param;
                cell.param = if pos == 6 {
                    (d << 4) | (old & 0x0F)
                } else {
                    (old & 0xF0) | (d & 0x0F)
                };
            }
        }
        eng.module.modified = true;
        drop(eng);
        if pos == 6 {
            self.cursor_pos = 7;
        }
    }

    // ---- Instrument editor keys --------------------------------------------
}
