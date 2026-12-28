//! Global keyboard shortcut handler: coordinates popup menus, shortcuts,
//! Escape handling and screen-specific key dispatch.

use super::*;

mod menus;
mod shortcuts;

impl App {
    pub(super) fn handle_global_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        if self.handle_pattern_menu_key(key, shift, ctrl) {
            return;
        }
        if key == Key::Escape && self.instrument_drag.is_some() {
            self.instrument_drag = None;
            self.set_status("Instrument move cancelled");
            return;
        }
        if self.handle_theme_menu_key(key) {
            return;
        }
        if self.handle_jam_scale_menu_key(key) {
            return;
        }
        if self.handle_arranger_popup_keys(key, shift) {
            return;
        }
        if self.handle_chord_type_menu_key(key) {
            return;
        }
        if self.handle_instrument_list_delete(key, shift, ctrl) {
            return;
        }
        if self.handle_function_key(key, shift) {
            return;
        }
        if self.handle_transport_shortcut(key, shift, ctrl) {
            return;
        }
        if self.handle_ctrl_shortcut(key, shift, ctrl) {
            return;
        }
        if self.handle_escape_shortcut(key) {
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
}
