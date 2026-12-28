//! Dropdown/menu and focused-list keyboard capture for global shortcuts.

use super::*;

impl App {
    /// Navigate/close the Pattern picker when it is open.
    pub(super) fn handle_pattern_menu_key(&mut self, key: Key, shift: bool, ctrl: bool) -> bool {
        if self.pattern_menu_open && self.dialog.is_none() && self.context_help.is_none() {
            match key {
                Key::Escape => {
                    self.close_pattern_menu();
                    return true;
                }
                Key::Up => {
                    self.pattern_menu_move(-1);
                    return true;
                }
                Key::Down => {
                    self.pattern_menu_move(1);
                    return true;
                }
                Key::PageUp => {
                    self.pattern_menu_move(-(PATTERN_MENU_VISIBLE as i32));
                    return true;
                }
                Key::PageDown => {
                    self.pattern_menu_move(PATTERN_MENU_VISIBLE as i32);
                    return true;
                }
                Key::Home => {
                    self.pattern_menu_jump(0);
                    return true;
                }
                Key::End => {
                    let total = self.lock().module.patterns.len();
                    self.pattern_menu_jump(total.saturating_sub(1));
                    return true;
                }
                Key::Enter => {
                    self.pattern_menu_select_hover();
                    return true;
                }
                Key::Space if !ctrl && !shift => {
                    if let Some(idx) = self.pattern_menu_hover {
                        self.pattern_menu_toggle_mark(idx);
                    }
                    return true;
                }
                Key::Delete | Key::Backspace => {
                    self.execute_action(Action::PatternMenuDelete);
                    return true;
                }
                Key::Z if ctrl => {
                    self.close_pattern_menu();
                    if shift {
                        self.do_redo();
                    } else {
                        self.do_undo();
                    }
                    self.clamp_all();
                    return true;
                }
                Key::Y if ctrl => {
                    self.close_pattern_menu();
                    self.do_redo();
                    self.clamp_all();
                    return true;
                }
                _ => {
                    self.close_pattern_menu();
                }
            }
        }
        if key == Key::Escape && self.instrument_drag.is_some() {
            self.instrument_drag = None;
            self.set_status("Instrument move cancelled");
            return true;
        }
        false
    }

    /// Navigate/close the floating THEME dropdown when open.
    pub(super) fn handle_theme_menu_key(&mut self, key: Key) -> bool {
        // A floating dropdown captures navigation keys while open.
        if self.theme_menu_open {
            let count = Theme::all().len();
            match key {
                Key::Escape => {
                    self.theme_menu_open = false;
                    self.theme_menu_hover = None;
                    return true;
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
                    return true;
                }
                Key::Enter => {
                    if let Some(idx) = self.theme_menu_hover {
                        self.execute_action(Action::ThemeSelect(idx));
                    }
                    return true;
                }
                _ => {
                    self.theme_menu_open = false;
                    self.theme_menu_hover = None;
                }
            }
        }
        false
    }

    /// Navigate/close the JAM scale dropdown when open.
    pub(super) fn handle_jam_scale_menu_key(&mut self, key: Key) -> bool {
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
                    return true;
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
                    return true;
                }
                Key::Enter => {
                    if let Some(idx) = self.jam_scale_menu_hover {
                        self.execute_action(Action::JamScaleSelect(idx));
                    }
                    return true;
                }
                _ => {
                    self.scale_menu_anchor = None;
                    self.jam_scale_menu_open = false;
                    self.jam_scale_menu_hover = None;
                }
            }
        }
        false
    }

    /// Navigate/close arranger pan and slot popups.
    pub(super) fn handle_arranger_popup_keys(&mut self, key: Key, shift: bool) -> bool {
        if self.arr_pan_popup.is_some() && self.dialog.is_none() && self.context_help.is_none() {
            let popup = self.arr_pan_popup.unwrap();
            match key {
                Key::Escape => {
                    self.arr_pan_popup = None;
                    self.arr_pan_drag = false;
                    return true;
                }
                Key::Left | Key::Right => {
                    let step = if shift {
                        ARR_PAN_STEP * 4
                    } else {
                        ARR_PAN_STEP
                    };
                    let delta = if key == Key::Left { -step } else { step };
                    self.step_arranger_pan(popup.channel, delta);
                    return true;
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
                    return true;
                }
                Key::Up | Key::Down => {
                    let cur = self.arr_slot_menu_hover.unwrap_or(0).min(count - 1);
                    let next = if key == Key::Up {
                        (cur + count - 1) % count
                    } else {
                        (cur + 1) % count
                    };
                    self.arr_slot_menu_hover = Some(next);
                    return true;
                }
                Key::Enter => {
                    let idx = self.arr_slot_menu_hover.unwrap_or(0);
                    self.run_arranger_slot_menu_action(idx);
                    return true;
                }
                _ => {
                    self.arr_slot_menu = None;
                    self.arr_slot_menu_hover = None;
                }
            }
        }
        false
    }

    /// Navigate/close the Pattern chord type menu.
    pub(super) fn handle_chord_type_menu_key(&mut self, key: Key) -> bool {
        if self.chord_type_menu_open {
            let count = CHORD_TYPES.len();
            match key {
                Key::Escape => {
                    self.chord_type_menu_open = false;
                    self.chord_type_menu_hover = None;
                    return true;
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
                    return true;
                }
                Key::Enter => {
                    if let Some(idx) = self.chord_type_menu_hover {
                        self.execute_action(Action::ChordTypeSelect(idx));
                    }
                    return true;
                }
                _ => {
                    self.chord_type_menu_open = false;
                    self.chord_type_menu_hover = None;
                }
            }
        }
        false
    }

    /// Delete the focused instrument/group from the INSTRUMENTS list.
    pub(super) fn handle_instrument_list_delete(
        &mut self,
        key: Key,
        shift: bool,
        ctrl: bool,
    ) -> bool {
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
            return true;
        }
        false
    }
}
