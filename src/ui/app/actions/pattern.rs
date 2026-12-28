//! Pattern editing, order and song-parameter actions.

use super::*;

impl App {
    pub(super) fn handle_pattern_action(&mut self, action: Action) -> Result<(), Action> {
        match action {
            Action::PatternMenu => self.toggle_pattern_menu(),
            Action::PatternSelect(idx) => {
                let open_pattern = if self.screen == Screen::Orders {
                    let now = Instant::now();
                    let double = self.last_pattern_list_click.take().is_some_and(|(p, t)| {
                        p == idx && now.duration_since(t) <= Duration::from_millis(400)
                    });
                    if !double {
                        self.last_pattern_list_click = Some((idx, now));
                    }
                    double
                } else {
                    self.last_pattern_list_click = None;
                    false
                };
                self.select_pattern_for_edit(idx);
                if open_pattern {
                    self.screen = Screen::Pattern;
                }
            }
            Action::PatternMenuNew => self.pattern_menu_new_pattern(),
            Action::PatternMenuDelete => self.pattern_menu_delete(),
            Action::ToggleSelectionLoop => self.toggle_pattern_selection_loop(),
            Action::SelectionTranspose(delta) => {
                if self.pattern_sel.is_none() {
                    self.set_status("Drag-select a pattern block first");
                } else {
                    self.pattern_transpose(delta);
                }
            }
            Action::TogglePatternWrap => self.toggle_pattern_wrap(),
            Action::CycleCopyScope => self.cycle_copy_scope(),
            Action::ToggleChordMode => self.toggle_chord_mode(),
            Action::CycleChordType => self.cycle_chord_type(),
            Action::ChordTypeMenu => self.chord_type_menu_toggle(),
            Action::ChordTypeSelect(idx) => self.chord_type_select(idx),
            Action::OpenPatternTools => self.open_pattern_tools(),
            Action::PatternToolSelect(idx) => self.pattern_tools_select(idx),
            Action::PatternToolStep(param, delta) => self.pattern_tools_step(param, delta),
            Action::PatternToolApply => self.pattern_tools_apply(),
            Action::PatternToolCancel => {
                self.dialog = None;
                self.set_status("Pattern Tools closed");
            }
            Action::OrderSelect(order) => {
                let now = Instant::now();
                let double = self.last_order_click.take().is_some_and(|(o, t)| {
                    o == order && now.duration_since(t) <= Duration::from_millis(400)
                });
                let running = {
                    let eng = self.lock();
                    eng.transport_playing() && !eng.paused
                };
                if double && running {
                    self.jump_to_order(order);
                    return Ok(());
                }
                if running {
                    self.last_order_click = Some((order, now));
                }
                if self.lock().transport_playing() && self.follow_playback {
                    self.follow_playback = false;
                    self.set_status(FOLLOW_PAUSED_HINT);
                }
                self.select_order(order);
            }
            Action::OrderAdd => self.add_order(),
            Action::OrderRemove => self.remove_order(),
            Action::OrderMoveUp => self.move_order(-1),
            Action::OrderMoveDown => self.move_order(1),
            Action::OrderPatternDec => self.change_order_pattern(-1),
            Action::OrderPatternInc => self.change_order_pattern(1),
            Action::NewPattern => {
                let created = self.add_new_pattern();
                // New Pat / deck N opens the new pattern in the Pattern editor,
                // except GRID keeps its own NEW PAT working inside GRID.
                if created && self.screen != Screen::Grid && self.screen != Screen::Pattern {
                    self.execute_action(Action::Tab(Screen::Pattern));
                }
            }
            Action::ChanDec => self.adjust_song_param("channels", -1),
            Action::ChanInc => self.adjust_song_param("channels", 1),
            Action::SpeedDec => self.adjust_song_param("speed", -1),
            Action::SpeedInc => self.adjust_song_param("speed", 1),
            Action::BpmDec => self.adjust_song_param("bpm", -1),
            Action::BpmInc => self.adjust_song_param("bpm", 1),
            Action::RestartDec => self.adjust_song_param("restart", -1),
            Action::RestartInc => self.adjust_song_param("restart", 1),
            Action::RowsDec => self.adjust_song_param("rows", -4),
            Action::RowsInc => self.adjust_song_param("rows", 4),
            Action::ToggleLinear => self.toggle_linear(),
            other => return Err(other),
        }
        Ok(())
    }
}
