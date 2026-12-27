//! Global keyboard shortcut handler.

use super::*;

impl App {
    pub(super) fn handle_global_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        if self.pattern_menu_open && self.dialog.is_none() && self.context_help.is_none() {
            match key {
                Key::Escape => {
                    self.close_pattern_menu();
                    return;
                }
                Key::Up => {
                    self.pattern_menu_move(-1);
                    return;
                }
                Key::Down => {
                    self.pattern_menu_move(1);
                    return;
                }
                Key::PageUp => {
                    self.pattern_menu_move(-(PATTERN_MENU_VISIBLE as i32));
                    return;
                }
                Key::PageDown => {
                    self.pattern_menu_move(PATTERN_MENU_VISIBLE as i32);
                    return;
                }
                Key::Home => {
                    self.pattern_menu_jump(0);
                    return;
                }
                Key::End => {
                    let total = self.lock().module.patterns.len();
                    self.pattern_menu_jump(total.saturating_sub(1));
                    return;
                }
                Key::Enter => {
                    self.pattern_menu_select_hover();
                    return;
                }
                Key::Space if !ctrl && !shift => {
                    if let Some(idx) = self.pattern_menu_hover {
                        self.pattern_menu_toggle_mark(idx);
                    }
                    return;
                }
                Key::Delete | Key::Backspace => {
                    self.execute_action(Action::PatternMenuDelete);
                    return;
                }
                Key::Z if ctrl => {
                    self.close_pattern_menu();
                    if shift {
                        self.do_redo();
                    } else {
                        self.do_undo();
                    }
                    self.clamp_all();
                    return;
                }
                Key::Y if ctrl => {
                    self.close_pattern_menu();
                    self.do_redo();
                    self.clamp_all();
                    return;
                }
                _ => {
                    self.close_pattern_menu();
                }
            }
        }
        if key == Key::Escape && self.instrument_drag.is_some() {
            self.instrument_drag = None;
            self.set_status("Instrument move cancelled");
            return;
        }
        // A floating dropdown captures navigation keys while open.
        if self.theme_menu_open {
            let count = Theme::all().len();
            match key {
                Key::Escape => {
                    self.theme_menu_open = false;
                    self.theme_menu_hover = None;
                    return;
                }
                Key::Up | Key::Down => {
                    let cur = self
                        .theme_menu_hover
                        .unwrap_or(self.theme.index())
                        .min(count.saturating_sub(1));
                    let next = if key == Key::Up {
                        (cur + count.saturating_sub(1)) % count.max(1)
                    } else {
                        (cur + 1) % count.max(1)
                    };
                    self.theme_menu_hover = Some(next);
                    return;
                }
                Key::Enter => {
                    if let Some(idx) = self.theme_menu_hover {
                        self.execute_action(Action::ThemeSelect(idx));
                    }
                    return;
                }
                _ => {
                    self.theme_menu_open = false;
                    self.theme_menu_hover = None;
                }
            }
        }
        if self.jam_scale_menu_open {
            let (count, cur_scale) = {
                let eng = self.lock();
                (eng.module.scale_count(), eng.module.scale_idx())
            };
            match key {
                Key::Escape => {
                    self.scale_menu_anchor = None;
                    self.jam_scale_menu_open = false;
                    self.jam_scale_menu_hover = None;
                    return;
                }
                Key::Up | Key::Down => {
                    let cur = self
                        .jam_scale_menu_hover
                        .unwrap_or(cur_scale.min(count.saturating_sub(1)));
                    let next = if key == Key::Up {
                        (cur + count.saturating_sub(1)) % count.max(1)
                    } else {
                        (cur + 1) % count.max(1)
                    };
                    self.jam_scale_menu_hover = Some(next);
                    if next < self.scale_menu_scroll {
                        self.scale_menu_scroll = next;
                    } else if next >= self.scale_menu_scroll + SCALE_MENU_VISIBLE {
                        self.scale_menu_scroll = next + 1 - SCALE_MENU_VISIBLE;
                    }
                    return;
                }
                Key::Enter => {
                    if let Some(idx) = self.jam_scale_menu_hover {
                        self.execute_action(Action::JamScaleSelect(idx));
                    }
                    return;
                }
                _ => {
                    self.scale_menu_anchor = None;
                    self.jam_scale_menu_open = false;
                    self.jam_scale_menu_hover = None;
                }
            }
        }
        if self.arr_pan_popup.is_some() && self.dialog.is_none() && self.context_help.is_none() {
            let popup = self.arr_pan_popup.unwrap();
            match key {
                Key::Escape => {
                    self.arr_pan_popup = None;
                    self.arr_pan_drag = false;
                    return;
                }
                Key::Left | Key::Right => {
                    let step = if shift {
                        ARR_PAN_STEP * 4
                    } else {
                        ARR_PAN_STEP
                    };
                    let delta = if key == Key::Left { -step } else { step };
                    self.step_arranger_pan(popup.channel, delta);
                    return;
                }
                _ => {
                    self.arr_pan_popup = None;
                    self.arr_pan_drag = false;
                }
            }
        }
        if self.arr_slot_menu.is_some() {
            let count = ARR_SLOT_MENU_COUNT;
            match key {
                Key::Escape => {
                    self.arr_slot_menu = None;
                    self.arr_slot_menu_hover = None;
                    return;
                }
                Key::Up | Key::Down => {
                    let cur = self.arr_slot_menu_hover.unwrap_or(0).min(count - 1);
                    let next = if key == Key::Up {
                        (cur + count - 1) % count
                    } else {
                        (cur + 1) % count
                    };
                    self.arr_slot_menu_hover = Some(next);
                    return;
                }
                Key::Enter => {
                    let idx = self.arr_slot_menu_hover.unwrap_or(0);
                    self.run_arranger_slot_menu_action(idx);
                    return;
                }
                _ => {
                    self.arr_slot_menu = None;
                    self.arr_slot_menu_hover = None;
                }
            }
        }
        if self.chord_type_menu_open {
            let count = CHORD_TYPES.len();
            match key {
                Key::Escape => {
                    self.chord_type_menu_open = false;
                    self.chord_type_menu_hover = None;
                    return;
                }
                Key::Up | Key::Down => {
                    let cur = self
                        .chord_type_menu_hover
                        .unwrap_or(self.chord_type.min(count.saturating_sub(1)));
                    let next = if key == Key::Up {
                        (cur + count.saturating_sub(1)) % count.max(1)
                    } else {
                        (cur + 1) % count.max(1)
                    };
                    self.chord_type_menu_hover = Some(next);
                    return;
                }
                Key::Enter => {
                    if let Some(idx) = self.chord_type_menu_hover {
                        self.execute_action(Action::ChordTypeSelect(idx));
                    }
                    return;
                }
                _ => {
                    self.chord_type_menu_open = false;
                    self.chord_type_menu_hover = None;
                }
            }
        }
        // Delete removes the selected instrument(s) or instrument group while
        // the INSTRUMENTS list has focus (equivalent to its '-' button). A
        // click elsewhere clears list focus, so Grid/Pattern/Sample Delete
        // keys keep their own action.
        if key == Key::Delete
            && !shift
            && !ctrl
            && self.instrument_list_focus
            && self.selected_field.is_none()
        {
            if self.selected_instrument_group.is_some() {
                self.execute_action(Action::InstrumentGroupRemoveSelected);
            } else {
                self.request_remove_instrument();
            }
            return;
        }
        // Function keys first.
        match key {
            Key::F1 => {
                self.open_context_help();
                return;
            }
            Key::F2 => {
                self.execute_action(Action::Tab(Screen::Pattern));
                return;
            }
            Key::F3 => {
                self.execute_action(Action::Tab(Screen::Instrument));
                return;
            }
            Key::F4 => {
                self.execute_action(Action::Tab(Screen::Grid));
                return;
            }
            Key::F12 => {
                self.execute_action(Action::Tab(Screen::Orders));
                return;
            }
            Key::F5 => {
                self.execute_action(Action::PlaySong);
                return;
            }
            Key::F6 => {
                self.execute_action(Action::PlayPattern);
                return;
            }
            Key::F7 => {
                self.execute_action(Action::PlayFromCursor);
                return;
            }
            Key::F8 => {
                if shift {
                    self.preview_active = false;
                    self.sample_preview_active = false;
                    self.pattern_preview_active = false;
                    self.preview_note = None;
                    self.lock().panic_all_notes_off();
                    self.set_status("Panic: all notes off");
                } else {
                    self.execute_action(Action::Stop);
                }
                return;
            }
            Key::F9 => {
                self.stop_preview_if_active();
                self.open_file_browser(FileMode::OpenModule);
                return;
            }
            Key::F10 => {
                self.stop_preview_if_active();
                self.open_file_browser(FileMode::SaveModule);
                return;
            }
            Key::F11 => {
                self.stop_preview_if_active();
                self.open_file_browser(FileMode::ExportWav);
                return;
            }
            _ => {}
        }
        if !ctrl
            && key == Key::Space
            && matches!(
                self.screen,
                Screen::Pattern | Screen::Arranger | Screen::Visualizer | Screen::Grid
            )
        {
            if shift {
                // Shift+Space starts from the beginning: restart the armed
                // selection loop, the current pattern (row 0), or on GRID the
                // current page preview from its first step.
                if self.screen == Screen::Grid {
                    self.execute_action(Action::PlaySong);
                } else if self.screen == Screen::Pattern
                    && self.pattern_sel_loop
                    && self.pattern_sel.is_some_and(|sel| !sel.is_single_cell())
                {
                    self.play_selection_preview();
                } else {
                    self.execute_action(Action::PlayPattern);
                }
                return;
            }
            // Space toggles play/pause in place: start when stopped, pause
            // when playing, resume from the same position on the next press.
            // On GRID, if a non-GRID song/pattern is paused (e.g. paused in
            // Pattern tab before switching to GRID), start the GRID preview
            // instead of resuming the unrelated song.
            let (playing, paused, grid_only, has_grids) = {
                let eng = self.lock();
                (
                    eng.playing,
                    eng.paused,
                    eng.preview_grid_only,
                    !eng.module.grids.is_empty(),
                )
            };
            let start_grid_instead_of_resume = self.screen == Screen::Grid
                && !self.grid_setup_mode
                && has_grids
                && paused
                && !grid_only;
            if playing && !start_grid_instead_of_resume {
                self.execute_action(Action::PauseResume);
            } else {
                self.execute_action(Action::PlaySong);
            }
            return;
        }
        if ctrl && key == Key::Space {
            self.execute_action(Action::ToggleEditMode);
            return;
        }
        if !ctrl && matches!(key, Key::P | Key::Pause) {
            self.execute_action(Action::PauseResume);
            return;
        }
        if !ctrl && key == Key::I {
            if self.screen == Screen::Grid {
                self.grid_open_picker(self.grid_col);
            } else {
                self.execute_action(Action::SongInfo);
            }
            return;
        }
        if ctrl {
            if key == Key::PageUp {
                self.song_step(-1);
                return;
            }
            if key == Key::PageDown {
                self.song_step(1);
                return;
            }
            if shift && key == Key::U {
                self.clone_current_pattern();
                return;
            }
            if key == Key::Enter {
                self.jump_to_cursor_instrument();
                return;
            }
            if shift && key == Key::S {
                self.stop_preview_if_active();
                self.open_file_browser(FileMode::SaveProject);
                return;
            }
            if shift && key == Key::B {
                self.execute_action(Action::Tab(Screen::Grid));
                return;
            }
            if shift && key == Key::M {
                self.execute_action(Action::Tab(Screen::Arranger));
                return;
            }
            if shift && key == Key::D {
                self.open_sound_lab();
                return;
            }
            if shift && key == Key::E {
                self.execute_action(Action::OpenMasterFx);
                return;
            }
            if shift && key == Key::A {
                self.execute_action(Action::OpenMixAnalysis);
                return;
            }
            if shift && key == Key::I {
                self.open_ai_assist();
                return;
            }
            if key == Key::J {
                self.execute_action(Action::Tab(Screen::Jam));
                return;
            }
            if key == Key::K {
                self.execute_action(Action::Tab(Screen::Visualizer));
                return;
            }
            if key == Key::T {
                if shift {
                    self.execute_action(Action::ThemeCycle);
                } else {
                    self.execute_action(Action::OpenTutorial);
                }
                return;
            }
            if shift && key == Key::L {
                self.integer_scale = !self.integer_scale;
                self.set_status(if self.integer_scale {
                    "Display scaling: INTEGER (crisp pixels, themed borders)"
                } else {
                    "Display scaling: FIT (stretch to window)"
                });
                return;
            }
            if shift && key == Key::W {
                self.execute_action(Action::ExportPatternWav);
                return;
            }
            if key == Key::R {
                if shift {
                    self.execute_action(Action::RescanMidi);
                } else {
                    self.toggle_live_record();
                }
                return;
            }
            if key == Key::H {
                if shift {
                    self.cycle_chord_type();
                } else {
                    self.toggle_chord_mode();
                }
                return;
            }
            if key == Key::G {
                let instr_range =
                    self.instrument_sel.is_some() || !self.instrument_multi.is_empty();
                let instr_screen = self.screen == Screen::Instrument;
                if shift {
                    if self.selected_instrument_group.is_some() || instr_screen || instr_range {
                        self.execute_action(Action::InstrumentGroupToggleSelected);
                    } else {
                        self.execute_action(Action::GroupToggleSelected);
                    }
                } else if instr_range || instr_screen {
                    self.execute_action(Action::InstrumentGroupCreate);
                } else if self.screen == Screen::Pattern {
                    self.execute_action(Action::GroupCreate);
                } else {
                    self.set_status(
                        "Channel groups: Pattern F2; instrument groups: Instrument F3 or Shift/Ctrl-click instruments",
                    );
                }
                return;
            }
            if self.screen == Screen::Grid {
                match key {
                    Key::C => {
                        self.grid_copy_selection(false);
                        return;
                    }
                    Key::X => {
                        self.grid_copy_selection(true);
                        return;
                    }
                    Key::V => {
                        self.grid_paste();
                        return;
                    }
                    Key::A => {
                        self.grid_select_all();
                        return;
                    }
                    Key::E => {
                        self.grid_open_generator();
                        return;
                    }
                    Key::D if !shift => {
                        self.grid_duplicate_next_page();
                        return;
                    }
                    Key::Up => {
                        self.grid_rotate_selection(-1);
                        return;
                    }
                    Key::Down => {
                        self.grid_rotate_selection(1);
                        return;
                    }
                    Key::Left if shift => {
                        self.grid_move_selected_column(-1);
                        return;
                    }
                    Key::Right if shift => {
                        self.grid_move_selected_column(1);
                        return;
                    }
                    Key::Delete => {
                        self.grid_remove_selected_column();
                        return;
                    }
                    Key::Left | Key::Right => {
                        self.grid_mirror_selection();
                        return;
                    }
                    _ => {}
                }
            }
            if self.screen == Screen::Arranger {
                match key {
                    Key::C => {
                        self.execute_action(Action::ArrangerCopySlot);
                        return;
                    }
                    Key::X => {
                        self.execute_action(Action::ArrangerCutSlot);
                        return;
                    }
                    Key::V if shift => {
                        self.execute_action(Action::ArrangerPasteInsertSlot);
                        return;
                    }
                    Key::V => {
                        self.execute_action(Action::ArrangerPasteSlot);
                        return;
                    }
                    Key::D if !shift => {
                        self.execute_action(Action::OrderAdd);
                        return;
                    }
                    Key::N if shift => {
                        self.execute_action(Action::ArrangerInsertNewSlot);
                        return;
                    }
                    _ => {}
                }
            }
            if self.screen == Screen::Pattern {
                if key == Key::P {
                    self.open_pattern_tools();
                    return;
                }
                if key == Key::W {
                    self.toggle_pattern_wrap();
                    return;
                }
                if !shift {
                    if let Some(d) = number_key_value(key) {
                        self.set_edit_step(d);
                        return;
                    }
                }
                if matches!(key, Key::Minus | Key::NumPadMinus) {
                    self.adjust_edit_step(-1);
                    return;
                }
                if matches!(key, Key::Equal | Key::NumPadPlus) {
                    self.adjust_edit_step(1);
                    return;
                }
                if shift {
                    let delta = match key {
                        Key::Up => Some(1),
                        Key::Down => Some(-1),
                        Key::PageUp => Some(12),
                        Key::PageDown => Some(-12),
                        _ => None,
                    };
                    if let Some(d) = delta {
                        self.pattern_transpose(d);
                        return;
                    }
                }
                match key {
                    Key::C if shift => {
                        self.pattern_copy_track(false);
                        return;
                    }
                    Key::X if shift => {
                        self.pattern_copy_track(true);
                        return;
                    }
                    Key::V if shift => {
                        self.pattern_paste_track();
                        return;
                    }
                    Key::F if shift => {
                        self.cycle_copy_scope();
                        return;
                    }
                    Key::C => {
                        self.pattern_copy(false);
                        return;
                    }
                    Key::X => {
                        self.pattern_copy(true);
                        return;
                    }
                    Key::V => {
                        self.pattern_paste();
                        return;
                    }
                    Key::A => {
                        self.pattern_select_all();
                        return;
                    }
                    Key::E => {
                        self.pattern_interpolate();
                        return;
                    }
                    _ => {}
                }
            }
            match key {
                Key::S => {
                    self.quick_save();
                    return;
                }
                Key::O => {
                    self.open_file_browser(FileMode::OpenModule);
                    return;
                }
                Key::N => {
                    self.request_new_module();
                    return;
                }
                Key::I => {
                    self.screen = Screen::Instrument;
                    self.grid_palette_popup = None;
                    self.grid_note_picker = None;
                    self.open_file_browser(FileMode::ImportSample);
                    return;
                }
                Key::F => {
                    self.toggle_follow_playback();
                    return;
                }
                Key::M => {
                    self.open_file_browser(FileMode::ExportMod);
                    return;
                }
                Key::Z => {
                    if shift {
                        self.do_redo();
                    } else {
                        self.do_undo();
                    }
                    self.clamp_all();
                    return;
                }
                Key::Y => {
                    self.do_redo();
                    self.clamp_all();
                    return;
                }
                Key::Up => {
                    if !matches!(self.screen, Screen::Orders | Screen::Arranger) {
                        self.execute_action(Action::InstrPrev);
                        return;
                    }
                }
                Key::Down if !matches!(self.screen, Screen::Orders | Screen::Arranger) => {
                    self.execute_action(Action::InstrNext);
                    return;
                }
                _ => {}
            }
        }
        if key == Key::Escape {
            if self.grid_note_picker.is_some() {
                self.grid_close_note_picker();
                return;
            }
            if self.grid_palette_popup.is_some() {
                self.grid_close_palette_popup();
                return;
            }
            if self.selected_instrument_group.is_some() {
                self.selected_instrument_group = None;
                self.set_status("Instrument group selection cleared");
                return;
            }
            if self.instrument_sel.is_some() || !self.instrument_multi.is_empty() {
                self.instrument_sel = None;
                self.instrument_multi.clear();
                self.set_status("Instrument selection cleared");
                return;
            }
            if self.selected_group.is_some() {
                self.selected_group = None;
                self.set_status("Group selection cleared");
                return;
            }
            if self.num_edit.is_some() || self.selected_field.is_some() {
                self.num_edit = None;
                self.selected_field = None;
                return;
            }
            if self.screen == Screen::Grid
                && self.grid_setup_mode
                && !self.lock().module.grids.is_empty()
            {
                self.grid_close_setup();
                return;
            }
            if self.screen == Screen::Grid && self.grid_note_latch {
                self.grid_note_latch = false;
                self.set_status("GRID root note edit cancelled");
                return;
            }
            if self.screen == Screen::Grid && (self.grid_sel.is_some() || self.grid_drag_active) {
                self.grid_sel = None;
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
                self.set_status("GRID selection cleared");
                return;
            }
            if self.pattern_sel.is_some() {
                self.clear_pattern_selection();
                return;
            }
            if self.lock().playing {
                self.execute_action(Action::Stop);
                return;
            }
            if self.screen != Screen::Pattern {
                self.screen = Screen::Pattern;
                return;
            }
            if self.edit_mode {
                self.edit_mode = false;
                self.set_status("EDIT OFF (JAZZ) - keys audition only; press REC to record");
            }
            return;
        }

        match self.screen {
            Screen::Pattern => self.handle_pattern_key(key, shift, ctrl),
            Screen::Instrument => self.handle_instrument_key(key, shift, ctrl),
            Screen::Sample => self.handle_sample_key(key, shift, ctrl),
            Screen::Orders => self.handle_orders_key(key, shift, ctrl),
            Screen::Arranger => self.handle_arranger_key(key, shift, ctrl),
            Screen::Grid => self.handle_grid_key(key, shift, ctrl),
            Screen::Jam => self.handle_jam_key(key, shift, ctrl),
            Screen::Help | Screen::Visualizer => {}
            Screen::Tutorial => self.handle_tutorial_key(key),
        }
    }

    // ---- Pattern editor keys ------------------------------------------------
}
