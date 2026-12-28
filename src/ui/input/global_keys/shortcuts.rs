//! Function-key, transport, Ctrl-shortcut and Escape handling for global keys.

use super::*;

impl App {
    /// Handle F1-F12 global function keys.
    pub(super) fn handle_function_key(&mut self, key: Key, shift: bool) -> bool {
        // Function keys first.
        match key {
            Key::F1 => {
                self.open_context_help();
                return true;
            }
            Key::F2 => {
                self.execute_action(Action::Tab(Screen::Pattern));
                return true;
            }
            Key::F3 => {
                self.execute_action(Action::Tab(Screen::Instrument));
                return true;
            }
            Key::F4 => {
                self.execute_action(Action::Tab(Screen::Grid));
                return true;
            }
            Key::F12 => {
                self.execute_action(Action::Tab(Screen::Orders));
                return true;
            }
            Key::F5 => {
                self.execute_action(Action::PlaySong);
                return true;
            }
            Key::F6 => {
                self.execute_action(Action::PlayPattern);
                return true;
            }
            Key::F7 => {
                self.execute_action(Action::PlayFromCursor);
                return true;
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
                return true;
            }
            Key::F9 => {
                self.stop_preview_if_active();
                self.open_file_browser(FileMode::OpenModule);
                return true;
            }
            Key::F10 => {
                self.stop_preview_if_active();
                self.open_file_browser(FileMode::SaveModule);
                return true;
            }
            Key::F11 => {
                self.stop_preview_if_active();
                self.open_file_browser(FileMode::ExportWav);
                return true;
            }
            _ => {}
        }
        false
    }

    /// Handle Space play/pause, P pause, Ctrl+Space EDIT and I song info.
    pub(super) fn handle_transport_shortcut(&mut self, key: Key, shift: bool, ctrl: bool) -> bool {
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
                return true;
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
            return true;
        }
        if ctrl && key == Key::Space {
            self.execute_action(Action::ToggleEditMode);
            return true;
        }
        if !ctrl && matches!(key, Key::P | Key::Pause) {
            self.execute_action(Action::PauseResume);
            return true;
        }
        if !ctrl && key == Key::I {
            if self.screen == Screen::Grid {
                let acid_view = {
                    let eng = self.lock();
                    self.grid_acid_view_active(&eng.module)
                };
                if acid_view {
                    self.open_grid_acid_preset_picker();
                } else {
                    self.grid_open_picker(self.grid_col);
                }
            } else {
                self.execute_action(Action::SongInfo);
            }
            return true;
        }
        false
    }

    /// Handle Ctrl/Shift global shortcuts.
    pub(super) fn handle_ctrl_shortcut(&mut self, key: Key, shift: bool, ctrl: bool) -> bool {
        if ctrl {
            if key == Key::PageUp {
                self.song_step(-1);
                return true;
            }
            if key == Key::PageDown {
                self.song_step(1);
                return true;
            }
            if shift && key == Key::U {
                self.clone_current_pattern();
                return true;
            }
            if key == Key::Enter {
                self.jump_to_cursor_instrument();
                return true;
            }
            if shift && key == Key::S {
                self.stop_preview_if_active();
                self.open_file_browser(FileMode::SaveProject);
                return true;
            }
            if shift && key == Key::B {
                self.execute_action(Action::Tab(Screen::Grid));
                return true;
            }
            if shift && key == Key::M {
                self.execute_action(Action::Tab(Screen::Arranger));
                return true;
            }
            if shift && key == Key::D {
                self.open_sound_lab();
                return true;
            }
            if shift && key == Key::E {
                self.execute_action(Action::OpenMasterFx);
                return true;
            }
            if shift && key == Key::A {
                self.execute_action(Action::OpenMixAnalysis);
                return true;
            }
            if shift && key == Key::I {
                self.open_ai_assist();
                return true;
            }
            if key == Key::J {
                self.execute_action(Action::Tab(Screen::Jam));
                return true;
            }
            if key == Key::K {
                self.execute_action(Action::Tab(Screen::Visualizer));
                return true;
            }
            if key == Key::T {
                if shift {
                    self.execute_action(Action::ThemeCycle);
                } else {
                    self.execute_action(Action::OpenTutorial);
                }
                return true;
            }
            if shift && key == Key::L {
                self.integer_scale = !self.integer_scale;
                self.set_status(if self.integer_scale {
                    "Display scaling: INTEGER (crisp pixels, themed borders)"
                } else {
                    "Display scaling: FIT (stretch to window)"
                });
                return true;
            }
            if shift && key == Key::W {
                self.execute_action(Action::ExportPatternWav);
                return true;
            }
            if key == Key::R {
                if shift {
                    self.execute_action(Action::RescanMidi);
                } else {
                    self.toggle_live_record();
                }
                return true;
            }
            if key == Key::H {
                if shift {
                    self.cycle_chord_type();
                } else {
                    self.toggle_chord_mode();
                }
                return true;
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
                return true;
            }
            if self.screen == Screen::Grid {
                match key {
                    Key::C => {
                        self.grid_copy_selection(false);
                        return true;
                    }
                    Key::X => {
                        self.grid_copy_selection(true);
                        return true;
                    }
                    Key::V => {
                        self.grid_paste();
                        return true;
                    }
                    Key::A => {
                        self.grid_select_all();
                        return true;
                    }
                    Key::E => {
                        self.grid_open_generator();
                        return true;
                    }
                    Key::D if !shift => {
                        self.grid_duplicate_next_page();
                        return true;
                    }
                    Key::Up => {
                        self.grid_rotate_selection(-1);
                        return true;
                    }
                    Key::Down => {
                        self.grid_rotate_selection(1);
                        return true;
                    }
                    Key::Left if shift => {
                        self.grid_move_selected_column(-1);
                        return true;
                    }
                    Key::Right if shift => {
                        self.grid_move_selected_column(1);
                        return true;
                    }
                    Key::Delete => {
                        self.grid_remove_selected_column();
                        return true;
                    }
                    Key::Left | Key::Right => {
                        self.grid_mirror_selection();
                        return true;
                    }
                    _ => {}
                }
            }
            if self.screen == Screen::Arranger {
                match key {
                    Key::C => {
                        self.execute_action(Action::ArrangerCopySlot);
                        return true;
                    }
                    Key::X => {
                        self.execute_action(Action::ArrangerCutSlot);
                        return true;
                    }
                    Key::V if shift => {
                        self.execute_action(Action::ArrangerPasteInsertSlot);
                        return true;
                    }
                    Key::V => {
                        self.execute_action(Action::ArrangerPasteSlot);
                        return true;
                    }
                    Key::D if !shift => {
                        self.execute_action(Action::OrderAdd);
                        return true;
                    }
                    Key::N if shift => {
                        self.execute_action(Action::ArrangerInsertNewSlot);
                        return true;
                    }
                    _ => {}
                }
            }
            if self.screen == Screen::Pattern {
                if key == Key::P {
                    self.open_pattern_tools();
                    return true;
                }
                if key == Key::W {
                    self.toggle_pattern_wrap();
                    return true;
                }
                if !shift {
                    if let Some(d) = number_key_value(key) {
                        self.set_edit_step(d);
                        return true;
                    }
                }
                if matches!(key, Key::Minus | Key::NumPadMinus) {
                    self.adjust_edit_step(-1);
                    return true;
                }
                if matches!(key, Key::Equal | Key::NumPadPlus) {
                    self.adjust_edit_step(1);
                    return true;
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
                        return true;
                    }
                }
                match key {
                    Key::C if shift => {
                        self.pattern_copy_track(false);
                        return true;
                    }
                    Key::X if shift => {
                        self.pattern_copy_track(true);
                        return true;
                    }
                    Key::V if shift => {
                        self.pattern_paste_track();
                        return true;
                    }
                    Key::F if shift => {
                        self.cycle_copy_scope();
                        return true;
                    }
                    Key::C => {
                        self.pattern_copy(false);
                        return true;
                    }
                    Key::X => {
                        self.pattern_copy(true);
                        return true;
                    }
                    Key::V => {
                        self.pattern_paste();
                        return true;
                    }
                    Key::A => {
                        self.pattern_select_all();
                        return true;
                    }
                    Key::E => {
                        self.pattern_interpolate();
                        return true;
                    }
                    _ => {}
                }
            }
            match key {
                Key::S => {
                    self.quick_save();
                    return true;
                }
                Key::O => {
                    self.open_file_browser(FileMode::OpenModule);
                    return true;
                }
                Key::N => {
                    self.request_new_module();
                    return true;
                }
                Key::I => {
                    self.screen = Screen::Instrument;
                    self.grid_palette_popup = None;
                    self.grid_note_picker = None;
                    self.open_file_browser(FileMode::ImportSample);
                    return true;
                }
                Key::F => {
                    self.toggle_follow_playback();
                    return true;
                }
                Key::M => {
                    self.open_file_browser(FileMode::ExportMod);
                    return true;
                }
                Key::Z => {
                    if shift {
                        self.do_redo();
                    } else {
                        self.do_undo();
                    }
                    self.clamp_all();
                    return true;
                }
                Key::Y => {
                    self.do_redo();
                    self.clamp_all();
                    return true;
                }
                Key::Up => {
                    if !matches!(self.screen, Screen::Orders | Screen::Arranger) {
                        self.execute_action(Action::InstrPrev);
                        return true;
                    }
                }
                Key::Down if !matches!(self.screen, Screen::Orders | Screen::Arranger) => {
                    self.execute_action(Action::InstrNext);
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    /// Handle Escape cancellation/selection clearing.
    pub(super) fn handle_escape_shortcut(&mut self, key: Key) -> bool {
        if key == Key::Escape {
            if self.grid_note_picker.is_some() {
                self.grid_close_note_picker();
                return true;
            }
            if self.grid_palette_popup.is_some() {
                self.grid_close_palette_popup();
                return true;
            }
            if self.selected_instrument_group.is_some() {
                self.selected_instrument_group = None;
                self.set_status("Instrument group selection cleared");
                return true;
            }
            if self.instrument_sel.is_some() || !self.instrument_multi.is_empty() {
                self.instrument_sel = None;
                self.instrument_multi.clear();
                self.set_status("Instrument selection cleared");
                return true;
            }
            if self.selected_group.is_some() {
                self.selected_group = None;
                self.set_status("Group selection cleared");
                return true;
            }
            if self.num_edit.is_some() || self.selected_field.is_some() {
                self.num_edit = None;
                self.selected_field = None;
                return true;
            }
            if self.screen == Screen::Grid
                && self.grid_setup_mode
                && !self.lock().module.grids.is_empty()
            {
                self.grid_close_setup();
                return true;
            }
            if self.screen == Screen::Grid && self.grid_note_latch {
                self.grid_note_latch = false;
                self.set_status("GRID root note edit cancelled");
                return true;
            }
            if self.screen == Screen::Grid && (self.grid_sel.is_some() || self.grid_drag_active) {
                self.grid_sel = None;
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
                self.set_status("GRID selection cleared");
                return true;
            }
            if self.pattern_sel.is_some() {
                self.clear_pattern_selection();
                return true;
            }
            if self.lock().playing {
                self.execute_action(Action::Stop);
                return true;
            }
            if self.screen != Screen::Pattern {
                self.screen = Screen::Pattern;
                return true;
            }
            if self.edit_mode {
                self.edit_mode = false;
                self.set_status("EDIT OFF (JAZZ) - keys audition only; press REC to record");
            }
            return true;
        }

        false
    }
}
