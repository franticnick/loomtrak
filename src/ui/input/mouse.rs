//! Top-level mouse dispatch and shared mouse/scroll entry points.

use super::*;

mod dialogs;
mod mixer;
mod scroll;

impl App {
    /// block (or hints how to select one).
    /// needing a prior selection. In the Pattern grid it plays the selected
    /// on an envelope point deletes it (undoable), mirroring Delete without
    /// Handle the right mouse button. On the Instrument screen a right click
    pub fn handle_mouse_right(&mut self, x: i32, y: i32, down: bool) {
        let clicked = down && !self.mouse_prev_right_down;
        self.mouse_prev_right_down = down;
        if !clicked || self.context_help.is_some() || self.dialog.is_some() {
            return;
        }
        if let Some((InstrumentLane::Instrument(idx), _)) = self.sidebar_instrument_lane_at(x, y) {
            self.last_instrument_click = None;
            let n = (idx.min(MAX_INSTRUMENTS - 1) + 1) as u8;
            self.select_instrument(n);
            self.open_rename_instrument();
            return;
        }
        if let Some((slot, ch)) = self.deck_order_cell_at(x, y) {
            self.step_deck_order_lane(slot, ch, -1);
            return;
        }
        match self.screen {
            Screen::Instrument => self.delete_env_point_at(x, y),
            Screen::Pattern => {
                if self.in_pattern_grid(x, y) {
                    if self.pattern_sel.is_some() {
                        self.play_selection_preview();
                    } else {
                        self.pattern_sel_loop = false;
                        self.set_status(
                            "Drag-select a pattern block, then right-click or PLAY SEL to loop it",
                        );
                    }
                }
            }
            Screen::Grid => {
                if self.grid_note_picker.is_some() {
                    self.grid_close_note_picker();
                } else if self.grid_palette_popup.is_some() {
                    self.grid_close_palette_popup();
                } else if self.grid_acid_view_active(&self.lock().module) {
                    if let Some(step) = acid_step_at_x(x) {
                        if (ACID_GATE_Y..ACID_GATE_Y + ACID_GATE_H).contains(&y) {
                            self.grid_acid_set_gate_off(step);
                        } else if (ACID_LOCK_Y..ACID_LOCK_Y + ACID_LOCK_H).contains(&y) {
                            self.grid_acid_set_lock(step, None, true);
                        }
                    }
                } else {
                    if let Some((col, row, page)) = self.grid_cell_at(x, y) {
                        self.grid_page = page;
                        self.grid_col = col;
                        self.grid_row = row;
                    }
                    self.grid_open_palette_popup(x, y);
                }
            }
            Screen::Arranger => {
                if self.arr_pan_popup.is_some() {
                    self.arr_pan_popup = None;
                    self.arr_pan_drag = false;
                } else if self.arr_slot_menu.is_some() {
                    self.arr_slot_menu = None;
                    self.arr_slot_menu_hover = None;
                } else if (0..ARR_GUTTER).contains(&x)
                    && y >= ARR_ROWS_Y
                    && y < ARR_ROWS_Y + ARR_VISIBLE as i32 * ARR_ROW_H
                {
                    let orders = self.lock().module.orders.len();
                    let scroll = visible_scroll_offset(
                        self.arr_scroll,
                        self.selected_order,
                        orders.max(1),
                        ARR_VISIBLE,
                    );
                    let slot_row = scroll + ((y - ARR_ROWS_Y) / ARR_ROW_H) as usize;
                    if slot_row < orders {
                        self.select_arranger_slot(slot_row);
                        self.arr_slot_menu = Some((slot_row, x, y));
                        self.arr_slot_menu_hover = Some(0);
                    }
                }
            }
            _ => {}
        }
    }

    pub fn handle_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        shift: bool,
        scroll: Option<(f32, f32)>,
    ) {
        let clicked = down && !self.mouse_prev_down;
        let released = !down && self.mouse_prev_down;
        self.hover_hint = self.hotspot_at(x, y).and_then(|a| self.hotspot_hint(&a));
        if self.pattern_sel.is_none() {
            self.pattern_sel_loop = false;
            self.pattern_row_drag = false;
        }
        if clicked && self.dialog.is_none() && self.context_help.is_none() {
            self.instrument_list_focus = (SIDEBAR_X..SIDEBAR_X + SIDEBAR_W).contains(&x)
                && (SIDEBAR_INSTRUMENTS_Y..SIDEBAR_INSTRUMENTS_Y + SIDEBAR_INSTRUMENTS_H)
                    .contains(&y);
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.instrument_drag.is_some()
            && self.handle_instrument_drag_mouse(x, y, down, clicked, released)
        {
            self.mouse_prev_down = down;
            return;
        }

        if let Some((sx, sy)) = scroll {
            self.handle_scroll(x, y, sx, sy, shift);
        }

        if self.context_help.is_some() {
            if clicked {
                if let Some(action) = self.hotspot_at(x, y) {
                    self.execute_action(action);
                }
            }
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none() && self.context_help.is_none() && self.pattern_menu_open {
            let total = self.lock().module.patterns.len();
            let scroll = self
                .pattern_menu_scroll
                .min(total.saturating_sub(PATTERN_MENU_VISIBLE));
            let hit = pattern_menu_hit(x, y, total, scroll);
            if let Some(idx) = hit {
                if self.pattern_menu_hover != Some(idx) {
                    self.pattern_menu_hover = Some(idx);
                }
            }
            if clicked {
                if let Some(idx) = hit {
                    if shift {
                        self.pattern_menu_toggle_mark(idx);
                    } else {
                        self.select_pattern_for_edit(idx);
                    }
                } else {
                    let (nx, ny, nw, nh) = pattern_menu_new_btn_rect();
                    let (dx, dy, dw, dh) = pattern_menu_delete_btn_rect();
                    if rect_contains(nx, ny, nw, nh, x, y) {
                        self.execute_action(Action::PatternMenuNew);
                    } else if rect_contains(dx, dy, dw, dh, x, y) {
                        self.execute_action(Action::PatternMenuDelete);
                    } else {
                        self.close_pattern_menu();
                    }
                }
            }
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none() && self.theme_menu_open {
            let hit = theme_menu_hit(x, y);
            if self.theme_menu_hover != hit {
                self.theme_menu_hover = hit;
            }
            if clicked {
                match self.hotspot_at(x, y) {
                    Some(action @ Action::ThemeMenu) | Some(action @ Action::ThemeSelect(_)) => {
                        self.execute_action(action);
                    }
                    _ => {
                        self.theme_menu_open = false;
                        self.theme_menu_hover = None;
                    }
                }
            }
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.screen == Screen::Arranger
            && self.arr_pan_popup.is_some()
        {
            let popup = self.arr_pan_popup.unwrap();
            let (px, py, pw, ph) = arr_pan_popup_rect(popup.anchor_x);
            let inside = rect_contains(px, py, pw, ph, x, y);
            let (sx, sy, sw, sh) = arr_pan_slider_rect(popup.anchor_x);
            let in_slider = rect_contains(sx, sy, sw, sh, x, y);
            if self.arr_pan_drag {
                if down {
                    let pan = arr_pan_slider_value(popup.anchor_x, x);
                    self.set_arranger_pan(popup.channel, pan);
                } else {
                    self.arr_pan_drag = false;
                }
                self.mouse_prev_down = down;
                return;
            }
            if clicked {
                if in_slider {
                    self.arr_pan_drag = true;
                    let pan = arr_pan_slider_value(popup.anchor_x, x);
                    self.set_arranger_pan(popup.channel, pan);
                } else if inside {
                    if let Some(
                        action @ (Action::ArrangerPanPreset(..)
                        | Action::ArrangerPanStep(..)
                        | Action::ArrangerPanChannel(..)),
                    ) = self.hotspot_at(x, y)
                    {
                        self.execute_action(action);
                    }
                } else {
                    match self.hotspot_at(x, y) {
                        Some(
                            action @ (Action::ArrangerPanChannel(_)
                            | Action::ArrangerRouteChannel(_)),
                        ) => self.execute_action(action),
                        _ => {
                            self.arr_pan_popup = None;
                            self.arr_pan_drag = false;
                        }
                    }
                }
                self.mouse_prev_down = down;
                return;
            }
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none() && self.context_help.is_none() && self.screen == Screen::Arranger {
            if let Some((_, px, py)) = self.arr_slot_menu {
                let hit = arr_slot_menu_hit(px, py, x, y);
                if self.arr_slot_menu_hover != hit {
                    self.arr_slot_menu_hover = hit;
                }
                if clicked {
                    if let Some(idx) = hit {
                        self.run_arranger_slot_menu_action(idx);
                    } else {
                        self.arr_slot_menu = None;
                        self.arr_slot_menu_hover = None;
                    }
                }
                self.mouse_prev_down = down;
                return;
            }
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.screen == Screen::Pattern
            && self.chord_type_menu_open
        {
            let hit = pat_chord_menu_hit(x, y);
            if self.chord_type_menu_hover != hit {
                self.chord_type_menu_hover = hit;
            }
            if clicked {
                match self.hotspot_at(x, y) {
                    Some(action @ Action::ChordTypeMenu)
                    | Some(action @ Action::ChordTypeSelect(_)) => {
                        self.execute_action(action);
                    }
                    _ => {
                        self.chord_type_menu_open = false;
                        self.chord_type_menu_hover = None;
                    }
                }
            }
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.jam_scale_menu_open
            && self.scale_menu_anchor.is_some()
        {
            let anchor = self.scale_menu_anchor.unwrap();
            let total = self.lock().module.scale_count();
            let grid_pos = self.grid_note_picker.map(|p| (p.x, p.y));
            let hit = scale_menu_hit_row(anchor, total, self.scale_menu_scroll, grid_pos, x, y);
            if self.jam_scale_menu_hover != hit {
                self.jam_scale_menu_hover = hit;
            }
            if clicked {
                match self.hotspot_at(x, y) {
                    Some(action @ Action::JamScaleMenu)
                    | Some(action @ Action::ScaleMenuToggle(_))
                    | Some(action @ Action::JamScaleSelect(_))
                    | Some(action @ Action::OpenScaleEditor) => {
                        self.execute_action(action);
                    }
                    _ => {
                        self.scale_menu_anchor = None;
                        self.jam_scale_menu_open = false;
                        self.jam_scale_menu_hover = None;
                    }
                }
            }
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.grid_note_picker.is_some()
            && self.handle_grid_note_picker_mouse(x, y, clicked)
        {
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.grid_palette_popup.is_some()
            && self.handle_grid_palette_popup_mouse(x, y, clicked)
        {
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.handle_deck_order_mouse(x, y, down, clicked, released)
        {
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none()
            && self.screen == Screen::Grid
            && self.handle_grid_mouse(x, y, down, clicked, released, shift)
        {
            self.mouse_prev_down = down;
            return;
        }

        if self.handle_scrollbar_mouse(x, y, down, clicked, released) {
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_some() {
            self.mixer_drag = None;
            if matches!(self.dialog, Some(Dialog::SampleSlice(_)))
                && self.handle_slice_mouse(x, y, down, clicked, released)
            {
                self.mouse_prev_down = down;
                return;
            }
            if matches!(self.dialog, Some(Dialog::FxAssist(_))) {
                self.handle_fx_assist_mouse(x, y, down, clicked, released);
                self.mouse_prev_down = down;
                return;
            }
            if matches!(self.dialog, Some(Dialog::SoundLab(_))) {
                self.handle_sound_lab_mouse(x, y, down, clicked, released);
                self.mouse_prev_down = down;
                return;
            }
            if matches!(self.dialog, Some(Dialog::MasterFx)) {
                self.handle_master_fx_mouse(x, y, down, clicked, released);
                self.mouse_prev_down = down;
                return;
            }
            if matches!(self.dialog, Some(Dialog::Routing(_))) {
                self.handle_routing_mouse(x, y, down, clicked, released);
                self.mouse_prev_down = down;
                return;
            }
            if matches!(self.dialog, Some(Dialog::AiAssist)) {
                self.handle_ai_assist_mouse(x, y, down, clicked, released);
                self.mouse_prev_down = down;
                return;
            }
            if clicked {
                if let Some(action) = self.hotspot_at(x, y) {
                    match action {
                        Action::FileEntry(i) => {
                            self.file_click_entry_modified(i, shift, self.mouse_ctrl);
                        }
                        other => self.execute_action(other),
                    }
                }
            }
            self.mouse_prev_down = down;
            return;
        }

        if self.handle_mixer_mouse(x, y, down, clicked, released) {
            self.mouse_prev_down = down;
            return;
        }

        // The Loop? checkbox and ▼/▲ transpose buttons overlay the pattern
        // selection inside the grid; hit-test them from live geometry so a
        // click never falls through to a pattern cell (even before the frame's
        // hotspots are refreshed). Shift+click on ▲/▼ transposes by one octave.
        if clicked && self.screen == Screen::Pattern {
            let hit_button = {
                let eng = self.lock();
                self.pattern_selection_frame(&eng.module)
                    .and_then(|frame| frame.button_at(x, y, shift))
            };
            if let Some(action) = hit_button {
                self.execute_action(action);
                self.mouse_prev_down = down;
                return;
            }
        }

        // The Instrument SAMPLE PREVIEW waveform scrubs the preview playhead
        // directly (LMB click/drag) instead of toggling playback.
        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.screen == Screen::Instrument
            && self.handle_preview_scrub_mouse(x, y, down, clicked, released)
        {
            self.mouse_prev_down = down;
            return;
        }

        if clicked {
            // Hotspots: top bar, deck, tabs, editor buttons.
            if let Some(action) = self.hotspot_at(x, y) {
                let action = match action {
                    Action::ChannelMute(ch) if shift => Action::ChannelSolo(ch),
                    Action::GroupSelect(gi) if shift => Action::GroupMute(gi),
                    Action::JamClip(order) if shift => Action::JamLaunch(order),
                    Action::InstrumentSelect(idx) if shift => Action::InstrumentExtend(idx),
                    Action::InstrumentSelect(idx) if self.mouse_ctrl => {
                        Action::InstrumentTogglePick(idx)
                    }
                    Action::SelectionTranspose(d) if shift => Action::SelectionTranspose(d * 12),
                    other => other,
                };
                let drag_from = match &action {
                    Action::InstrumentSelect(idx) => Some(*idx),
                    _ => None,
                };
                let consumes_grid_click = matches!(
                    &action,
                    Action::ToggleSelectionLoop | Action::SelectionTranspose(_)
                );
                self.execute_action(action);
                if let Some(idx) = drag_from {
                    if self.dialog.is_none() && self.context_help.is_none() {
                        self.begin_instrument_drag(idx, x, y);
                    }
                }
                // After a hotspot click, don't fall through to raw pattern clicks unless
                // the pointer is inside the pattern grid (the Loop? checkbox overlays
                // the selection inside the grid, so swallow that click explicitly).
                if consumes_grid_click || !self.in_pattern_grid(x, y) {
                    self.mouse_prev_down = down;
                    return;
                }
            } else {
                self.last_instrument_group_click = None;
                self.last_instrument_click = None;
            }
        }

        match self.screen {
            Screen::Pattern => self.handle_pattern_mouse(x, y, down, clicked, released, shift),
            Screen::Instrument => self.handle_instrument_mouse(x, y, down, clicked, released),
            Screen::Sample => self.handle_sample_mouse(x, y, down, clicked, released),
            Screen::Arranger => self.handle_arranger_mouse(x, y, down, clicked, released, shift),
            _ => {}
        }
        self.mouse_prev_down = down;
    }
}
