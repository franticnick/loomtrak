//! Screen navigation, context help, tutorial and theme actions.

use super::*;

impl App {
    pub(super) fn handle_navigation_action(&mut self, action: Action) -> Result<(), Action> {
        match action {
            Action::Tab(s) => {
                let leaving_grid = self.screen == Screen::Grid && s != Screen::Grid;
                if s != self.screen {
                    self.stop_preview_if_active();
                    if leaving_grid {
                        self.stop_grid_preview_if_active();
                    }
                }
                self.pattern_menu_open = false;
                self.pattern_menu_hover = None;
                if s != Screen::Pattern {
                    self.pattern_edit = None;
                }
                self.screen = s;
                self.num_edit = None;
                self.selected_field = None;
                // Keep the pattern block/selection preview loop alive across
                // screen switches (only transient drag/preview state is
                // cleared) so changing tabs never restarts or stops playback.
                self.pattern_drag_active = false;
                self.pattern_drag_moved = false;
                self.pattern_row_drag = false;
                self.grid_sel = None;
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
                self.grid_note_latch = false;
                self.grid_palette_popup = None;
                self.grid_note_picker = None;
                self.grid_last_click = None;
                self.grid_paint_drag = false;
                self.grid_paint_last = None;
                self.grid_paint_before = None;
                if leaving_grid {
                    self.grid_setup_mode = false;
                }
                self.map_drag_active = false;
                self.map_drag_moved = false;
                self.map_drag_changed = false;
                self.map_drag_before = None;
                self.scale_menu_anchor = None;
                self.jam_scale_menu_open = false;
                self.jam_scale_menu_hover = None;
                self.chord_type_menu_open = false;
                self.arr_slot_menu = None;
                self.arr_slot_menu_hover = None;
                self.arr_pan_popup = None;
                self.arr_pan_drag = false;
                self.chord_type_menu_hover = None;
                self.theme_menu_open = false;
                self.theme_menu_hover = None;
                self.instrument_list_focus = false;
                if s == Screen::Jam {
                    self.sync_jam_page_to_focus();
                }
            }
            Action::ThemeCycle => self.cycle_theme(),
            Action::ThemeMenu => self.theme_menu_toggle(),
            Action::ThemeSelect(idx) => self.theme_select(idx),
            Action::InstrPrev => self.step_instrument(-1),
            Action::InstrNext => self.step_instrument(1),
            Action::InstrumentSelect(idx) => self.click_instrument_row(idx),
            Action::OpenContextHelp => self.open_context_help(),
            Action::ContextHelpPrev => self.cycle_context_help(-1),
            Action::ContextHelpNext => self.cycle_context_help(1),
            Action::ContextHelpClose => self.close_context_help(),
            Action::ContextHelpFull => {
                if let Some(state) = self.context_help.as_mut() {
                    state.detail_item = None;
                    state.full_manual = true;
                } else {
                    self.open_context_help();
                    if let Some(state) = self.context_help.as_mut() {
                        state.full_manual = true;
                    }
                }
            }
            Action::ContextHelpTour => {
                self.context_help = None;
                self.dialog = None;
                self.execute_action(Action::OpenTutorial);
            }
            Action::ContextHelpItem(idx) => self.open_context_help_item(idx),
            Action::ContextHelpBack => self.context_help_back(),
            Action::ContextHelpOrigin => self.context_help_jump_to_origin(),
            Action::OpenTutorial => {
                let total = tutorial::step_count();
                if total > 0 {
                    self.tutorial_step = self.tutorial_step.min(total - 1);
                }
                self.screen = Screen::Tutorial;
                self.set_status("Guided tutorial - Left/Right lessons, Enter next, Esc exit");
            }
            Action::TutorialPrev => {
                self.tutorial_step = self.tutorial_step.saturating_sub(1);
            }
            Action::TutorialNext => {
                let total = tutorial::step_count();
                if total == 0 {
                    return Ok(());
                }
                if self.tutorial_step + 1 < total {
                    self.tutorial_step += 1;
                } else {
                    self.screen = Screen::Pattern;
                    self.set_status("Tutorial complete - happy tracking! Press Ctrl+T to reopen.");
                }
            }
            Action::TutorialOpenTarget => {
                let total = tutorial::step_count();
                if total == 0 {
                    return Ok(());
                }
                let step = self.tutorial_step.min(total - 1);
                if let Some(target) = tutorial::STEPS[step].target {
                    self.screen = target;
                    self.set_status("Opened from tutorial - press Ctrl+T to return to the tour");
                }
            }
            Action::TutorialExit => {
                self.screen = Screen::Pattern;
                self.set_status("Tutorial closed - press Ctrl+T to reopen");
            }
            Action::RenameModule => self.open_rename_module(),
            other => return Err(other),
        }
        Ok(())
    }
}
