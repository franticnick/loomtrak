//! Top-level mouse dispatch, deck/mixer/scrollbar/channel-bar, arranger, and wheel scrolling.

use super::*;

impl App {
    /// Handle the right mouse button. On the Instrument screen a right click
    /// on an envelope point deletes it (undoable), mirroring Delete without
    /// needing a prior selection. In the Pattern grid it plays the selected
    /// block (or hints how to select one).
    pub fn handle_mouse_right(&mut self, x: i32, y: i32, down: bool) {
        let clicked = down && !self.mouse_prev_right_down;
        self.mouse_prev_right_down = down;
        if !clicked || self.context_help.is_some() || self.dialog.is_some() {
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

    pub(super) fn delete_env_point_at(&mut self, x: i32, y: i32) {
        if !click_in(x, y, INS_GRAPH_X, INS_GRAPH_Y, INS_GRAPH_W, INS_GRAPH_H) {
            return;
        }
        let ins_idx = (self.selected_instrument - 1) as usize;
        let active = self.env_edit;
        let found = {
            let eng = self.lock();
            eng.module.instruments.get(ins_idx).and_then(|ins| {
                let ticks = env_graph_ticks(ins);
                let hit = nearest_env_point(ins, ticks, x, y, active)?;
                let count = match hit.0 {
                    EnvKind::Vol => ins.vol_env.points.len(),
                    EnvKind::Pan => ins.pan_env.points.len(),
                };
                Some((hit, count))
            })
        };
        let Some(((kind, idx, _), count)) = found else {
            return;
        };
        if count <= 2 {
            self.set_status("Envelope needs at least 2 points");
            return;
        }
        self.env_edit = kind;
        self.env_point_sel = Some(idx);
        self.delete_selected_env_point();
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

    /// Resolve the deck ORDER lane-matrix cell `(order slot, channel)` under
    /// the pointer, if any.
    pub(super) fn deck_order_cell_at(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        let visible = DECK_ORDER_VISIBLE;
        if y < DECK_ORDER_Y || y >= DECK_ORDER_Y + visible as i32 * DECK_ORDER_ROW_H {
            return None;
        }
        let row = ((y - DECK_ORDER_Y) / DECK_ORDER_ROW_H) as usize;
        if row >= visible {
            return None;
        }
        let visible_ch = DECK_ORDER_VISIBLE_CHANNELS;
        let pitch = DECK_ORDER_CELL_W + DECK_ORDER_CELL_GAP;
        let x_rel = x - DECK_ORDER_CELL_X;
        if x_rel < 0 || x_rel >= visible_ch as i32 * pitch - DECK_ORDER_CELL_GAP {
            return None;
        }
        let col = (x_rel / pitch) as usize;
        if col >= visible_ch || x_rel % pitch >= DECK_ORDER_CELL_W {
            return None;
        }
        let eng = self.lock();
        let module = &eng.module;
        let orders = module.orders.len();
        if orders == 0 {
            return None;
        }
        let playing_order = if eng.playing && matches!(eng.mode, PlayMode::Song | PlayMode::Jam) {
            Some(eng.song_pos)
        } else {
            None
        };
        let scroll = deck_order_scroll_offset(
            self.deck_order_scroll,
            self.selected_order,
            playing_order,
            self.follow_playback,
            orders,
        );
        let oi = scroll + row;
        if oi >= orders {
            return None;
        }
        let total_ch = module.channels.max(1);
        let ch_scroll = self.deck_ch_scroll.min(total_ch.saturating_sub(visible_ch));
        let ch = ch_scroll + col;
        (ch < total_ch).then_some((oi, ch))
    }

    /// Deck ORDER lane matrix interaction: horizontal scrollbar drag/click and
    /// left-click pattern-number increment on a channel cell.
    pub(super) fn handle_deck_order_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) -> bool {
        let visible_ch = DECK_ORDER_VISIBLE_CHANNELS;
        let total_ch = self.lock().module.channels.max(1);
        let max_scroll = total_ch.saturating_sub(visible_ch);
        if down {
            if self.deck_ch_drag.is_none()
                && clicked
                && (DECK_ORDER_HSCROLL_X..DECK_ORDER_HSCROLL_X + DECK_ORDER_HSCROLL_W).contains(&x)
                && (DECK_ORDER_HSCROLL_Y..DECK_ORDER_HSCROLL_Y + DECK_ORDER_HSCROLL_H).contains(&y)
            {
                if max_scroll > 0 {
                    let offset = self.deck_ch_scroll.min(max_scroll);
                    let (tx, tw) = hscroll_thumb(
                        DECK_ORDER_HSCROLL_X,
                        DECK_ORDER_HSCROLL_W,
                        total_ch,
                        visible_ch,
                        offset,
                    );
                    if x >= tx && x < tx + tw {
                        self.deck_ch_drag = Some(x - tx);
                    } else {
                        let off = hscroll_offset_for_thumb(
                            DECK_ORDER_HSCROLL_X,
                            DECK_ORDER_HSCROLL_W,
                            total_ch,
                            visible_ch,
                            x - tw / 2,
                        )
                        .min(max_scroll);
                        self.deck_ch_scroll = off;
                        let (atx, _) = hscroll_thumb(
                            DECK_ORDER_HSCROLL_X,
                            DECK_ORDER_HSCROLL_W,
                            total_ch,
                            visible_ch,
                            off,
                        );
                        self.deck_ch_drag = Some((x - atx).clamp(0, (tw - 1).max(0)));
                    }
                }
                return true;
            }
            if let Some(grab) = self.deck_ch_drag {
                let off = hscroll_offset_for_thumb(
                    DECK_ORDER_HSCROLL_X,
                    DECK_ORDER_HSCROLL_W,
                    total_ch,
                    visible_ch,
                    x - grab,
                )
                .min(max_scroll);
                self.deck_ch_scroll = off;
                return true;
            }
            if clicked {
                if let Some((slot, ch)) = self.deck_order_cell_at(x, y) {
                    self.step_deck_order_lane(slot, ch, 1);
                    return true;
                }
            }
        } else if released && self.deck_ch_drag.take().is_some() {
            return true;
        }
        false
    }

    /// Sidebar mixer fader drag handling (master strip and channel bars).
    /// Returns true when the event was consumed by a fader drag or press.
    pub(super) fn handle_mixer_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        _released: bool,
    ) -> bool {
        if let Some(target) = self.mixer_drag {
            if down {
                if clicked {
                    // Missed release edge: discard stale drag and start fresh below.
                    self.mixer_drag = None;
                } else {
                    self.apply_mixer_drag(target, x);
                    return true;
                }
            } else {
                self.mixer_drag = None;
                return true;
            }
        }
        if !clicked {
            return false;
        }
        if x < SIDEBAR_X || !(SIDEBAR_MIXER_Y..SIDEBAR_MIXER_Y + SIDEBAR_MIXER_H).contains(&y) {
            return false;
        }
        if (SIDEBAR_MASTER_Y..SIDEBAR_MASTER_Y + SIDEBAR_MASTER_H).contains(&y) {
            if (SIDEBAR_MASTER_BAR_X..SIDEBAR_MASTER_BAR_X + SIDEBAR_MASTER_BAR_W).contains(&x) {
                self.mixer_drag = Some(MixerTarget::Master);
                self.apply_mixer_drag(MixerTarget::Master, x);
                return true;
            }
            return false;
        }
        if (SIDEBAR_MIX_Y..SIDEBAR_MIX_Y + SIDEBAR_MIX_CHANNELS as i32 * SIDEBAR_MIX_ROW_H)
            .contains(&y)
            && (SIDEBAR_MIX_VOL_BAR_X..SIDEBAR_MIX_VOL_BAR_X + SIDEBAR_MIX_VOL_BAR_W).contains(&x)
        {
            let slot = ((y - SIDEBAR_MIX_Y) / SIDEBAR_MIX_ROW_H) as usize;
            let (channels, pages) = {
                let eng = self.lock();
                let channels = eng.module.channels.max(1);
                (channels, channels.div_ceil(SIDEBAR_MIX_CHANNELS).max(1))
            };
            let page = self.ch_page.min(pages - 1);
            let ch = page * SIDEBAR_MIX_CHANNELS + slot;
            if ch < channels {
                let target = match self.mixer_mode {
                    MixerMode::Volume => MixerTarget::Channel(ch),
                    MixerMode::Pan => MixerTarget::ChannelPan(ch),
                    MixerMode::Width => MixerTarget::ChannelWidth(ch),
                };
                self.mixer_drag = Some(target);
                self.apply_mixer_drag(target, x);
                return true;
            }
        }
        false
    }

    pub(super) fn apply_mixer_drag(&mut self, target: MixerTarget, x: i32) {
        match target {
            MixerTarget::Master => {
                let v = gain_from_bar_x(
                    x,
                    SIDEBAR_MASTER_BAR_X,
                    SIDEBAR_MASTER_BAR_W,
                    MAX_MASTER_VOLUME,
                );
                self.set_master_volume(v);
            }
            MixerTarget::Channel(ch) => {
                let v = gain_from_bar_x(
                    x,
                    SIDEBAR_MIX_VOL_BAR_X,
                    SIDEBAR_MIX_VOL_BAR_W,
                    MAX_CHANNEL_VOLUME,
                );
                self.set_channel_mix_volume(ch, v);
            }
            MixerTarget::ChannelPan(ch) => {
                let v = gain_from_bar_x(
                    x,
                    SIDEBAR_MIX_VOL_BAR_X,
                    SIDEBAR_MIX_VOL_BAR_W,
                    MAX_CHANNEL_PAN,
                );
                self.set_channel_mix_pan(ch, v);
            }
            MixerTarget::ChannelWidth(ch) => {
                let v = gain_from_bar_x(
                    x,
                    SIDEBAR_MIX_VOL_BAR_X,
                    SIDEBAR_MIX_VOL_BAR_W,
                    MAX_CHANNEL_WIDTH,
                );
                self.set_channel_mix_width(ch, v);
            }
        }
    }

    pub(super) fn hotspot_at(&self, x: i32, y: i32) -> Option<Action> {
        self.hotspots
            .iter()
            .rev()
            .find(|h| h.hit(x, y))
            .map(|h| h.action.clone())
    }

    pub(super) fn fx_assist_drag_to(&mut self, control: usize, x: i32) {
        let mut changed = false;
        if let Some(Dialog::FxAssist(st)) = self.dialog.as_mut() {
            if let Some(ctrl) = st.def().controls.get(control).copied() {
                let value = fx_assist::slider_value_at(control, x, ctrl.field);
                st.set_control(control, value);
                changed = true;
            }
        }
        if changed {
            self.fx_assist_refresh_preview();
        }
    }

    pub(super) fn handle_fx_assist_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        let nctl = match self.dialog.as_ref() {
            Some(Dialog::FxAssist(st)) => st.step_count(),
            _ => return,
        };
        if clicked {
            if let Some(control) = fx_assist::slider_at(nctl, x, y) {
                self.fx_drag = Some(control);
                self.fx_assist_drag_to(control, x);
                return;
            }
            if let Some(action) = self.hotspot_at(x, y) {
                self.execute_action(action);
            }
            return;
        }
        if down {
            if let Some(control) = self.fx_drag {
                self.fx_assist_drag_to(control, x);
            }
        }
        if released {
            self.fx_drag = None;
        }
    }

    /// Handle mouse clicks and vertical drags on Sound Lab's rotary knobs
    /// across all 5 engines, falling back to normal hotspot buttons otherwise.
    pub(super) fn handle_sound_lab_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        let ctx = match self.dialog.as_ref() {
            Some(Dialog::SoundLab(st)) if !st.target.is_audio() => {
                Some((st.model(), st.params.looped))
            }
            _ => None,
        };
        if clicked {
            if let Some((model, looped)) = ctx {
                if let Some(ctrl_idx) = crate::ui::sound_lab::sound_lab_knob_at(model, looped, x, y)
                {
                    let start_val = match self.dialog.as_mut() {
                        Some(Dialog::SoundLab(st)) => {
                            st.active_control = ctrl_idx;
                            st.controls()
                                .get(ctrl_idx)
                                .map(|c| st.params.get_param(c.param))
                                .unwrap_or(0)
                        }
                        _ => 0,
                    };
                    self.acid_knob_drag = Some((ctrl_idx, y, start_val));
                    return;
                }
            }
            if let Some(action) = self.hotspot_at(x, y) {
                self.execute_action(action);
            }
            return;
        }
        if down {
            if let Some((ctrl_idx, start_y, start_val)) = self.acid_knob_drag {
                let acid_patch = match self.dialog.as_mut() {
                    Some(Dialog::SoundLab(st)) => {
                        if let Some(ctrl) = st.controls().get(ctrl_idx).copied() {
                            let span = (ctrl.max - ctrl.min).max(1) as f32;
                            let delta = ((start_y - y) as f32 * (span / 110.0)).round() as i32;
                            st.params.set_param(ctrl.param, start_val + delta);
                            st.refresh_preview();
                        }
                        (st.model() == crate::synth::SoundModel::Acid).then_some(st.params.acid)
                    }
                    _ => None,
                };
                if let Some(patch) = acid_patch {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    eng.update_acid_preview_patch(patch);
                }
            }
        }
        if released {
            self.acid_knob_drag = None;
        }
    }

    pub(super) fn handle_master_fx_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        if clicked {
            if let Some(idx) = crate::ui::render::master_fx_knob_at(x, y) {
                self.master_fx_selected = idx;
                let (before, cur_val) = {
                    let eng = self.lock();
                    (
                        eng.module.clone(),
                        crate::ui::render::master_fx_knob_value(&eng.module.master_fx, idx),
                    )
                };
                self.master_fx_knob_drag = Some((idx, y, cur_val, Some(before)));
                return;
            }
            if let Some(action) = self.hotspot_at(x, y) {
                self.execute_action(action);
            }
            return;
        }
        if down {
            if let Some((idx, start_y, start_val, before)) = self.master_fx_knob_drag.take() {
                let k = crate::ui::render::MASTER_FX_KNOBS[idx];
                let (min, max, sync) = {
                    let eng = self.lock();
                    let sync = idx == 4 && eng.module.master_fx.delay_sync;
                    if sync {
                        (0, 5, true)
                    } else {
                        (k.min, k.max, false)
                    }
                };
                let span = (max - min).max(1) as f32;
                let px_range = if sync { 72.0 } else { 110.0 };
                let delta = ((start_y - y) as f32 * (span / px_range)).round() as i32;
                let next = (start_val + delta).clamp(min, max);
                {
                    let mut eng = self.lock();
                    crate::ui::render::set_master_fx_knob_value(
                        &mut eng.module.master_fx,
                        idx,
                        next,
                    );
                    eng.module.modified = true;
                }
                self.master_fx_knob_drag = Some((idx, start_y, start_val, before));
            }
        }
        if released {
            if let Some((_idx, _sy, _sv, Some(before))) = self.master_fx_knob_drag.take() {
                let changed = self.lock().module.master_fx != before.master_fx;
                if changed {
                    self.record_module_undo_labeled(before, "Master FX knob");
                }
            }
            self.master_fx_knob_drag = None;
        }
    }

    pub(super) fn handle_routing_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        if clicked {
            let knob = match self.dialog.as_ref() {
                Some(Dialog::Routing(st)) if st.tab == 0 => routing_knob_at(x, y),
                _ => None,
            };
            if let Some(field) = knob {
                let channels = self.lock().module.channels.clamp(1, MAX_CHANNELS);
                let Some(Dialog::Routing(st)) = self.dialog.as_ref() else {
                    return;
                };
                let ch = st.channel.min(channels - 1);
                let (before, start_val) = {
                    let eng = self.lock();
                    (
                        eng.module.clone(),
                        crate::ui::render::routing_knob_value(&eng.module, channels, ch, field),
                    )
                };
                self.execute_action(Action::RoutingSelectField(field));
                self.routing_knob_drag = Some((ch, field, y, start_val, before));
                return;
            }
            if let Some(action) = self.hotspot_at(x, y) {
                self.execute_action(action);
            }
            return;
        }
        if down {
            if let Some((ch, field, start_y, start_val, before)) = self.routing_knob_drag.take() {
                let channels = self.lock().module.channels.clamp(1, MAX_CHANNELS);
                let ch = ch.min(channels - 1);
                let (min, max) = crate::ui::render::routing_knob_range(channels, field);
                let span = (max - min).max(1) as f32;
                let delta = ((start_y - y) as f32 * (span / 110.0)).round() as i32;
                let next = (start_val + delta).clamp(min, max);
                {
                    let mut eng = self.lock();
                    if crate::ui::render::set_routing_knob_value(
                        &mut eng.module,
                        channels,
                        ch,
                        field,
                        next,
                    ) {
                        eng.module.modified = true;
                    }
                }
                self.routing_knob_drag = Some((ch, field, start_y, start_val, before));
            }
        }
        if released {
            if let Some((ch, field, _sy, start_val, before)) = self.routing_knob_drag.take() {
                let channels = self.lock().module.channels.clamp(1, MAX_CHANNELS);
                let ch = ch.min(channels - 1);
                let now = {
                    let eng = self.lock();
                    crate::ui::render::routing_knob_value(&eng.module, channels, ch, field)
                };
                if now != start_val {
                    self.record_module_undo_labeled(before, "routing");
                }
            }
            self.routing_knob_drag = None;
        }
    }

    pub(super) fn handle_ai_assist_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        if self.ai_state.pending_write.is_some() {
            // A file-write confirmation is modal inside the dialog: only its
            // ALLOW / DENY buttons respond until the user answers.
            if clicked {
                if let Some(action) = self.hotspot_at(x, y) {
                    if matches!(action, Action::AiWriteAllow | Action::AiWriteDeny) {
                        self.execute_action(action);
                    }
                }
            }
            return;
        }
        if clicked {
            // Chat log scrollbar: click/drag jumps the log to that position.
            if self.ai_state.tab == AiTab::Chat {
                let (sx, sy, sw, sh) = self.ai_state.chat_scrollbar_rect();
                if x >= sx && x < sx + sw && y >= sy && y < sy + sh {
                    self.ai_state.log_scroll_drag = true;
                    self.ai_scroll_chat_to_y(y);
                    return;
                }
            }
            // Clicking inside a text field jumps the caret to that character
            // column (prompt bar on CHAT, settings fields on SETTINGS).
            if self.ai_state.tab == AiTab::Chat {
                let (ix, iy, iw, ih) = self.ai_state.prompt_input_rect();
                if x >= ix && x < ix + iw && y >= iy && y < iy + ih {
                    let col = ((x - (ix + 6)).max(0) / 8) as usize;
                    self.ai_click_text_field(AiField::Prompt, col);
                    return;
                }
            } else {
                for field in [AiField::BaseUrl, AiField::Model, AiField::ApiKey] {
                    if let Some((fx, fy, fw, fh)) = self.ai_state.settings_field_rect(field) {
                        if x >= fx && x < fx + fw && y >= fy && y < fy + fh {
                            let col = ((x - (fx + 6)).max(0) / 8) as usize;
                            self.ai_click_text_field(field, col);
                            return;
                        }
                    }
                }
            }
            let (wx, wy, ww, _) = self.ai_state.modal_rect();
            // Drag from the modal title bar (leave the top-right `?` help button clickable).
            if x >= wx && x < wx + ww - 22 && y >= wy && y < wy + 18 {
                self.ai_state.drag = Some((x - wx, y - wy));
                return;
            }
            if let Some(action) = self.hotspot_at(x, y) {
                self.execute_action(action);
            }
            return;
        }
        if down {
            if self.ai_state.log_scroll_drag {
                self.ai_scroll_chat_to_y(y);
                return;
            }
            if let Some((dx, dy)) = self.ai_state.drag {
                let max_x = (crate::ui::SCREEN_W as i32 - crate::ui::app::AI_MODAL_W).max(0);
                let max_y = (crate::ui::SCREEN_H as i32 - crate::ui::app::AI_MODAL_H).max(0);
                self.ai_state.pos = Some(((x - dx).clamp(0, max_x), (y - dy).clamp(0, max_y)));
            }
        }
        if released {
            self.ai_state.drag = None;
            self.ai_state.log_scroll_drag = false;
        }
    }

    /// Move the AI chat log scrollbar to the track position under mouse `y`.
    pub(super) fn ai_scroll_chat_to_y(&mut self, y: i32) {
        let total = ai_chat_lines(&self.ai_state).len();
        let max_scroll = total.saturating_sub(AI_LOG_VISIBLE);
        if max_scroll == 0 {
            self.ai_state.scroll = 0;
            self.ai_state.log_follow = true;
            return;
        }
        let (_sx, sy, _sw, sh) = self.ai_state.chat_scrollbar_rect();
        let track = (sh - 2).max(1) as f32;
        let frac = ((y - (sy + 1)) as f32 / track).clamp(0.0, 1.0);
        let off = (frac * max_scroll as f32).round() as usize;
        self.ai_state.scroll = off.min(max_scroll);
        self.ai_state.log_follow = self.ai_state.scroll >= max_scroll;
    }

    pub(super) fn scrollbar_geometry(
        &self,
        target: ScrollTarget,
    ) -> Option<(i32, i32, i32, i32, usize, usize, usize)> {
        match target {
            ScrollTarget::FileList => {
                let Some(Dialog::File(st)) = self.dialog.as_ref() else {
                    return None;
                };
                let total = st.entries.len();
                let visible = FILE_VISIBLE_ROWS;
                let offset = visible_scroll_offset(st.scroll, st.selected, total, visible);
                Some((
                    FILE_SCROLL_X,
                    FILE_SCROLL_Y,
                    FILE_SCROLL_W,
                    FILE_SCROLL_H,
                    total,
                    visible,
                    offset,
                ))
            }
            ScrollTarget::LanePicker => {
                let Some(Dialog::LanePicker(st)) = self.dialog.as_ref() else {
                    return None;
                };
                let total = 2 + self.lock().module.patterns.len();
                let visible = LANE_PICKER_VISIBLE;
                let offset = visible_scroll_offset(st.scroll, st.selected, total, visible);
                Some((
                    LANE_PICKER_SCROLL_X,
                    LANE_PICKER_SCROLL_Y,
                    LANE_PICKER_SCROLL_W,
                    LANE_PICKER_SCROLL_H,
                    total,
                    visible,
                    offset,
                ))
            }
            ScrollTarget::SoundLabPresets => {
                let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() else {
                    return None;
                };
                if st.target.is_audio() {
                    return None;
                }
                let total = crate::ui::sound_lab::browser_len(st.model_tab);
                let visible = crate::ui::layout::SOUND_LAB_PRESET_VISIBLE;
                let offset = st.scroll.min(total.saturating_sub(visible));
                Some((
                    crate::ui::layout::SOUND_LAB_SCROLL_X,
                    crate::ui::layout::SOUND_LAB_SCROLL_Y,
                    crate::ui::layout::SOUND_LAB_SCROLL_W,
                    crate::ui::layout::SOUND_LAB_SCROLL_H,
                    total,
                    visible,
                    offset,
                ))
            }
            ScrollTarget::RoutingChannels => {
                let Some(Dialog::Routing(st)) = self.dialog.as_ref() else {
                    return None;
                };
                if st.tab != 0 {
                    return None;
                }
                let total = self.lock().module.channels.clamp(1, MAX_CHANNELS);
                let visible = ROUTING_VISIBLE_CHANNELS;
                if total <= visible {
                    return None;
                }
                let offset = st.ch_scroll.min(total.saturating_sub(visible));
                Some((
                    ROUTING_CH_SCROLL_X,
                    ROUTING_CH_SCROLL_Y,
                    ROUTING_CH_SCROLL_W,
                    ROUTING_CH_SCROLL_H,
                    total,
                    visible,
                    offset,
                ))
            }
            _ => {
                if self.dialog.is_some() {
                    return None;
                }
                let (orders, rows, instrument_lanes, instrument_focus) = {
                    let a = Arc::clone(&self.engine);
                    let eng = a.lock().unwrap_or_else(|p| p.into_inner());
                    let pat_idx = self.current_pattern_index(&eng.module);
                    let lanes = eng.module.instrument_lanes();
                    let focus = self.sidebar_instrument_focus_lane(&eng.module);
                    (
                        eng.module.orders.len(),
                        eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64),
                        lanes.len().max(1),
                        focus,
                    )
                };
                match target {
                    ScrollTarget::PatternRows => {
                        if self.screen != Screen::Pattern {
                            return None;
                        }
                        let visible = PAT_VISIBLE_ROWS;
                        let offset = visible_scroll_offset(
                            self.scroll_row,
                            self.cursor_row.min(rows.saturating_sub(1)),
                            rows,
                            visible,
                        );
                        Some((
                            PATTERN_ROWS_SCROLL_X,
                            PAT_ROWS_Y,
                            PATTERN_ROWS_SCROLL_W,
                            PATTERN_ROWS_SCROLL_H,
                            rows,
                            visible,
                            offset,
                        ))
                    }
                    ScrollTarget::OrdersMain => {
                        if self.screen != Screen::Orders {
                            return None;
                        }
                        let (pats, cur_pat) = {
                            let eng = self.lock();
                            (
                                eng.module.patterns.len().max(1),
                                self.current_pattern_index(&eng.module),
                            )
                        };
                        let visible = ORDERS_VISIBLE;
                        let offset =
                            visible_scroll_offset(self.order_scroll, cur_pat, pats, visible);
                        Some((
                            ORDERS_SCROLL_X,
                            ORDERS_SCROLL_Y,
                            ORDERS_SCROLL_W,
                            ORDERS_SCROLL_H,
                            pats,
                            visible,
                            offset,
                        ))
                    }
                    ScrollTarget::ArrangerRows => {
                        if self.screen != Screen::Arranger {
                            return None;
                        }
                        let visible = ARR_VISIBLE;
                        let offset = visible_scroll_offset(
                            self.arr_scroll,
                            self.selected_order,
                            orders,
                            visible,
                        );
                        Some((
                            ARR_SCROLL_X,
                            ARR_SCROLL_Y,
                            ARR_SCROLL_W,
                            ARR_SCROLL_H,
                            orders,
                            visible,
                            offset,
                        ))
                    }
                    ScrollTarget::SidebarInstruments => {
                        let visible = SIDEBAR_INSTRUMENTS_VISIBLE;
                        let offset = visible_scroll_offset(
                            self.side_instr_scroll,
                            instrument_focus,
                            instrument_lanes,
                            visible,
                        );
                        Some((
                            SIDEBAR_INSTRUMENTS_SCROLL_X,
                            SIDEBAR_INSTRUMENTS_SCROLL_Y,
                            SIDEBAR_INSTRUMENTS_SCROLL_W,
                            SIDEBAR_INSTRUMENTS_SCROLL_H,
                            instrument_lanes,
                            visible,
                            offset,
                        ))
                    }
                    ScrollTarget::DeckOrders => {
                        let visible = DECK_ORDER_VISIBLE;
                        let offset = visible_scroll_offset(
                            self.deck_order_scroll,
                            self.selected_order,
                            orders,
                            visible,
                        );
                        Some((
                            DECK_ORDER_SCROLL_X,
                            DECK_ORDER_SCROLL_Y,
                            DECK_ORDER_SCROLL_W,
                            DECK_ORDER_SCROLL_H,
                            orders,
                            visible,
                            offset,
                        ))
                    }
                    ScrollTarget::FileList
                    | ScrollTarget::LanePicker
                    | ScrollTarget::SoundLabPresets
                    | ScrollTarget::RoutingChannels => None,
                }
            }
        }
    }

    pub(super) fn scrollbar_at(
        &self,
        x: i32,
        y: i32,
    ) -> Option<(ScrollTarget, i32, i32, i32, i32, usize, usize, usize)> {
        for target in [
            ScrollTarget::FileList,
            ScrollTarget::LanePicker,
            ScrollTarget::SoundLabPresets,
            ScrollTarget::RoutingChannels,
            ScrollTarget::PatternRows,
            ScrollTarget::OrdersMain,
            ScrollTarget::ArrangerRows,
            ScrollTarget::SidebarInstruments,
            ScrollTarget::DeckOrders,
        ] {
            if let Some((rx, ry, rw, rh, total, visible, offset)) = self.scrollbar_geometry(target)
            {
                if x >= rx && x < rx + rw && y >= ry && y < ry + rh {
                    return Some((target, rx, ry, rw, rh, total, visible, offset));
                }
            }
        }
        None
    }

    pub(super) fn apply_scrollbar_offset(&mut self, target: ScrollTarget, offset: usize) {
        match target {
            ScrollTarget::PatternRows => {
                let rows = {
                    let a = Arc::clone(&self.engine);
                    let eng = a.lock().unwrap_or_else(|p| p.into_inner());
                    let pat_idx = self.current_pattern_index(&eng.module);
                    eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64)
                };
                self.set_pattern_rows_scroll_from_bar(offset, rows);
            }
            ScrollTarget::OrdersMain | ScrollTarget::ArrangerRows | ScrollTarget::DeckOrders => {
                self.apply_order_scroll(target, offset);
            }
            ScrollTarget::SidebarInstruments => {
                self.apply_instrument_scroll(offset);
            }
            ScrollTarget::FileList => {
                if let Some(Dialog::File(st)) = self.dialog.as_mut() {
                    let total = st.entries.len();
                    let visible = FILE_VISIBLE_ROWS;
                    let s = offset.min(total.saturating_sub(visible));
                    st.scroll = s;
                    if total > 0 {
                        let last = (s + visible - 1).min(total - 1);
                        let sel = st.selected.min(total - 1);
                        st.selected = if sel < s {
                            s
                        } else if sel > last {
                            last
                        } else {
                            sel
                        };
                    }
                }
            }
            ScrollTarget::LanePicker => {
                let total = 2 + self.lock().module.patterns.len();
                if let Some(Dialog::LanePicker(st)) = self.dialog.as_mut() {
                    let visible = LANE_PICKER_VISIBLE;
                    let s = offset.min(total.saturating_sub(visible));
                    st.scroll = s;
                    if total > 0 {
                        let last = (s + visible - 1).min(total - 1);
                        let sel = st.selected.min(total - 1);
                        st.selected = if sel < s {
                            s
                        } else if sel > last {
                            last
                        } else {
                            sel
                        };
                    }
                }
            }
            ScrollTarget::SoundLabPresets => {
                let visible = crate::ui::layout::SOUND_LAB_PRESET_VISIBLE;
                if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
                    if !st.target.is_audio() {
                        let total = crate::ui::sound_lab::browser_len(st.model_tab);
                        st.scroll = offset.min(total.saturating_sub(visible));
                    }
                }
            }
            ScrollTarget::RoutingChannels => {
                let total = self.lock().module.channels.clamp(1, MAX_CHANNELS);
                if let Some(Dialog::Routing(st)) = self.dialog.as_mut() {
                    st.ch_scroll = offset.min(total.saturating_sub(ROUTING_VISIBLE_CHANNELS));
                }
            }
        }
    }

    pub(super) fn handle_scrollbar_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) -> bool {
        if let Some(drag) = self.scroll_drag {
            if down {
                if let Some((_, ry, _, rh, total, visible, _)) =
                    self.scrollbar_geometry(drag.target)
                {
                    if total > visible && total > 0 {
                        let off = vscroll_offset_for_thumb(ry, rh, total, visible, y - drag.grab);
                        self.apply_scrollbar_offset(drag.target, off);
                    }
                }
                return true;
            }
            if released {
                self.scroll_drag = None;
                return true;
            }
        }
        if !clicked {
            return false;
        }
        if let Some((target, _rx, ry, _rw, rh, total, visible, offset)) = self.scrollbar_at(x, y) {
            if total > visible && total > 0 {
                let (thumb_top, thumb_h) = vscroll_thumb(ry, rh, total, visible, offset);
                if y >= thumb_top && y < thumb_top + thumb_h {
                    self.scroll_drag = Some(ScrollDrag {
                        target,
                        grab: y - thumb_top,
                    });
                } else {
                    let span = (rh - 2 - thumb_h).max(1);
                    let new_top = (y - thumb_h / 2).clamp(ry + 1, ry + 1 + span);
                    let off = vscroll_offset_for_thumb(ry, rh, total, visible, new_top);
                    self.apply_scrollbar_offset(target, off);
                    let (actual_top, actual_h) = vscroll_thumb(ry, rh, total, visible, off);
                    self.scroll_drag = Some(ScrollDrag {
                        target,
                        grab: (y - actual_top).clamp(0, (actual_h - 1).max(0)),
                    });
                }
            }
            return true;
        }
        false
    }

    /// Shared horizontal channel-scrollbar interaction for Pattern and Arranger.
    /// Returns true when the event was consumed by the scrollbar strip or an
    /// active thumb drag.
    pub(super) fn handle_channel_bar_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
        channels: usize,
    ) -> bool {
        let total = if self.screen == Screen::Pattern {
            self.lock().module.pattern_lanes().len().max(1)
        } else {
            channels
        };
        if (PAT_SCROLL_Y..PAT_SCROLL_Y + PAT_SCROLL_H).contains(&y) && (0..MAIN_W).contains(&x) {
            if clicked {
                self.pat_ch_drag = None;
                if total > PAT_VISIBLE_CHANNELS {
                    if (PAT_CH_ARROW_L_X..PAT_CH_ARROW_L_X + PAT_CH_ARROW_W).contains(&x) {
                        self.scroll_pattern_channels(-1);
                    } else if (PAT_CH_ARROW_R_X..PAT_CH_ARROW_R_X + PAT_CH_ARROW_W).contains(&x) {
                        self.scroll_pattern_channels(1);
                    } else if (PAT_CH_TRACK_X..PAT_CH_TRACK_X + PAT_CH_TRACK_W).contains(&x) {
                        let (tx, tw) = pat_channel_thumb(self.scroll_channel, total);
                        if x >= tx && x < tx + tw {
                            self.pat_ch_drag = Some(x - tx);
                        } else {
                            let scroll = pat_channel_from_thumb_x(x - tw / 2, total);
                            self.set_pattern_channel_scroll(scroll);
                            self.pat_ch_drag = Some(tw / 2);
                        }
                    }
                }
            } else if down {
                if let Some(grab) = self.pat_ch_drag {
                    let scroll = pat_channel_from_thumb_x(x - grab, total);
                    self.set_pattern_channel_scroll(scroll);
                }
            }
            if released {
                self.pat_ch_drag = None;
            }
            return true;
        }
        if down {
            if let Some(grab) = self.pat_ch_drag {
                let scroll = pat_channel_from_thumb_x(x - grab, total);
                self.set_pattern_channel_scroll(scroll);
                return true;
            }
        }
        if released {
            self.pat_ch_drag = None;
        }
        false
    }

    pub(super) fn handle_arranger_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
        _shift: bool,
    ) {
        let (orders, channels) = {
            let eng = self.lock();
            (eng.module.orders.len(), eng.module.channels.max(1))
        };
        if self.handle_channel_bar_mouse(x, y, down, clicked, released, channels) {
            return;
        }
        if clicked
            && (0..ARR_SCROLL_X).contains(&x)
            && y >= ARR_ROWS_Y
            && y < ARR_ROWS_Y + ARR_VISIBLE as i32 * ARR_ROW_H
        {
            let scroll = visible_scroll_offset(
                self.arr_scroll,
                self.selected_order,
                orders.max(1),
                ARR_VISIBLE,
            );
            let slot_row = scroll + ((y - ARR_ROWS_Y) / ARR_ROW_H) as usize;
            if slot_row < orders {
                if x < ARR_GUTTER {
                    let now = Instant::now();
                    let double = self.last_arr_slot_click.take().is_some_and(|(s, t)| {
                        s == slot_row && now.duration_since(t) <= Duration::from_millis(400)
                    });
                    if double {
                        self.play_arranger_slot(slot_row);
                    } else {
                        self.last_arr_slot_click = Some((slot_row, now));
                        if self.lock().transport_playing() && self.follow_playback {
                            self.follow_playback = false;
                            self.set_status(FOLLOW_PAUSED_HINT);
                        }
                        self.select_arranger_slot(slot_row);
                    }
                } else {
                    self.last_arr_slot_click = None;
                    let col = ((x - ARR_GUTTER) / ARR_CELL_W) as usize;
                    let ch = self.scroll_channel + col;
                    if col < ARR_VIEW_CHANNELS && ch < channels {
                        self.select_arranger_cell(slot_row, ch);
                        self.open_lane_picker();
                    }
                }
            }
        }
    }

    pub(super) fn handle_scroll(&mut self, x: i32, y: i32, sx: f32, sy: f32, shift: bool) {
        if sx == 0.0 && sy == 0.0 {
            return;
        }
        if self.context_help.is_some() {
            if sy != 0.0 {
                let delta = if sy > 0.0 { -1 } else { 1 };
                let in_detail = self
                    .context_help
                    .as_ref()
                    .is_some_and(|s| s.detail_item.is_some());
                if in_detail {
                    self.context_help_step_item(delta);
                } else {
                    self.cycle_context_help(delta);
                }
            }
            return;
        }
        if self.dialog.is_none() && self.jam_scale_menu_open {
            if sy != 0.0 {
                let total = self.lock().module.scale_count();
                let max_scroll = total.saturating_sub(SCALE_MENU_VISIBLE);
                if sy > 0.0 {
                    self.scale_menu_scroll = self.scale_menu_scroll.saturating_sub(1);
                } else {
                    self.scale_menu_scroll = (self.scale_menu_scroll + 1).min(max_scroll);
                }
            }
            return;
        }
        if self.dialog.is_none()
            && (self.theme_menu_open
                || self.chord_type_menu_open
                || self.arr_slot_menu.is_some()
                || self.arr_pan_popup.is_some()
                || self.grid_note_picker.is_some()
                || self.grid_palette_popup.is_some())
        {
            return;
        }
        if self.dialog.is_none() && self.pattern_menu_open {
            if sy != 0.0 {
                let delta = if sy > 0.0 { -1 } else { 1 };
                self.pattern_menu_move(delta);
            }
            return;
        }
        if self.dialog.is_none() && self.screen == Screen::Grid {
            let acid_active = {
                let eng = self.lock();
                self.grid_acid_view_active(&eng.module)
            };
            if acid_active && sy != 0.0 {
                let dir = if sy > 0.0 { 1 } else { -1 };
                if let Some(idx) = acid_grid_knob_at(x, y) {
                    if let Some(&param) = crate::ui::app::grid_ops::ACID_GRID_KNOBS.get(idx) {
                        let (before, cur) = {
                            let eng = self.lock();
                            let cur = Self::active_grid_index(&eng.module, self.grid_index)
                                .and_then(|gi| {
                                    let col = self.grid_acid_column(&eng.module)?;
                                    let ins = eng.module.grids[gi].columns[col];
                                    let (_, patch) =
                                        crate::grid::acid_instrument_patch(&eng.module, ins)?;
                                    let val = match param {
                                        crate::synth::SoundParam::AcidCutoff => patch.cutoff,
                                        crate::synth::SoundParam::AcidResonance => patch.resonance,
                                        crate::synth::SoundParam::AcidEnvMod => patch.env_mod,
                                        crate::synth::SoundParam::AcidDecay => patch.decay,
                                        crate::synth::SoundParam::AcidAccent => patch.accent,
                                        crate::synth::SoundParam::AcidDrive => patch.drive,
                                        _ => 0,
                                    };
                                    Some(val as i32)
                                })
                                .unwrap_or(0);
                            (eng.module.clone(), cur)
                        };
                        let next = (cur + dir * 2).clamp(0, 100);
                        if self.grid_acid_apply_param(param, next) {
                            self.record_module_undo_labeled(before, "LOOM3 knob");
                            self.set_status(format!(
                                "LOOM3 {}: {}%",
                                crate::ui::app::grid_ops::ACID_GRID_KNOB_LABELS[idx],
                                next
                            ));
                        }
                    }
                    return;
                }
                if let Some(step) = acid_step_at_x(x) {
                    if (ACID_NOTE_Y..ACID_NOTE_Y + ACID_NOTE_H).contains(&y) {
                        self.grid_acid_step_note(step, dir);
                        return;
                    }
                    if (ACID_LOCK_Y..ACID_LOCK_Y + ACID_LOCK_H).contains(&y) {
                        let is_res = self.grid_acid_lock_mode;
                        let cur = {
                            let eng = self.lock();
                            Self::active_grid_index(&eng.module, self.grid_index)
                                .and_then(|gi| {
                                    let col = self.grid_acid_column(&eng.module)?;
                                    let pat = self.current_pattern_index(&eng.module);
                                    let rows =
                                        eng.module.pattern_at(pat).map(|p| p.rows).unwrap_or(64);
                                    let page =
                                        self.grid_page.min(crate::grid::page_count(rows) - 1);
                                    let s = crate::grid::read_acid_step(
                                        &eng.module,
                                        gi,
                                        pat,
                                        col,
                                        page,
                                        step,
                                    );
                                    if is_res {
                                        s.lock_res
                                    } else {
                                        s.lock_cutoff
                                    }
                                })
                                .unwrap_or(50) as i32
                        };
                        let next = (cur + dir * 4).clamp(0, 100) as u8;
                        self.grid_acid_set_lock(step, Some(next), true);
                        return;
                    }
                }
            }
            if !acid_active && self.mouse_ctrl && sy != 0.0 {
                if let Some((col, row)) = self.grid_cell_at(x, y) {
                    self.grid_col = col;
                    self.grid_row = row;
                    let dir = if sy > 0.0 { 1 } else { -1 };
                    self.grid_adjust_velocity(dir);
                    return;
                }
            }
            if sx != 0.0 {
                let dir = if sx > 0.0 { 1 } else { -1 };
                self.grid_scroll_columns(dir);
                return;
            }
            if shift && sy != 0.0 {
                let dir = if sy > 0.0 { -1 } else { 1 };
                self.grid_scroll_columns(dir);
                return;
            }
        }
        let over_channel_grid = (self.screen == Screen::Pattern
            && x >= PAT_GUTTER
            && y >= PAT_ROWS_Y
            && y < PAT_ROWS_Y + PAT_ROW_H * PAT_VISIBLE_ROWS as i32)
            || (self.screen == Screen::Arranger
                && x >= ARR_GUTTER
                && y >= ARR_ROWS_Y
                && y < ARR_ROWS_Y + ARR_ROW_H * ARR_VISIBLE as i32);
        if self.dialog.is_none() && sx != 0.0 && over_channel_grid {
            let dir = if sx > 0.0 { 1 } else { -1 };
            self.scroll_pattern_channels(dir);
            return;
        }
        if self.dialog.is_none()
            && sx != 0.0
            && (DECK_ORDER_CELL_X..DECK_ORDER_CELL_X + DECK_ORDER_GRID_W).contains(&x)
            && y >= DECK_ORDER_Y
            && y < DECK_ORDER_Y + DECK_ORDER_VISIBLE as i32 * DECK_ORDER_ROW_H
        {
            let channels = self.lock().module.channels.max(1);
            let visible = DECK_ORDER_VISIBLE_CHANNELS;
            let max_scroll = channels.saturating_sub(visible);
            let dir = if sx > 0.0 { 1 } else { -1 };
            let next = (self.deck_ch_scroll as i32 + dir).clamp(0, max_scroll as i32) as usize;
            if next != self.deck_ch_scroll {
                self.deck_ch_scroll = next;
                let last = (next + visible).min(channels);
                self.set_status(format!(
                    "Deck channels {}-{} of {}",
                    next + 1,
                    last,
                    channels
                ));
            }
            return;
        }
        if sy == 0.0 {
            return;
        }
        let dir = if sy > 0.0 { -1 } else { 1 };
        if matches!(self.dialog, Some(Dialog::AiAssist)) {
            if self.ai_state.pending_write.is_none() && self.ai_state.tab == AiTab::Chat {
                let total = ai_chat_lines(&self.ai_state).len();
                let max_scroll = total.saturating_sub(AI_LOG_VISIBLE);
                let cur = if self.ai_state.log_follow {
                    max_scroll
                } else {
                    self.ai_state.scroll.min(max_scroll)
                };
                let step = 3usize;
                let next = if sy > 0.0 {
                    cur.saturating_sub(step)
                } else {
                    (cur + step).min(max_scroll)
                };
                self.ai_state.scroll = next;
                self.ai_state.log_follow = next >= max_scroll;
            }
            return;
        }
        if let Some(Dialog::MixAnalysis(_)) = self.dialog.as_ref() {
            let total = match self.dialog.as_ref() {
                Some(Dialog::MixAnalysis(st)) => st.lines.len(),
                _ => 0,
            };
            let visible = crate::ui::app::analysis_visible_lines();
            let max_scroll = total.saturating_sub(visible);
            let step = 3usize;
            if let Some(Dialog::MixAnalysis(st)) = self.dialog.as_mut() {
                let delta = if sy > 0.0 {
                    -(step as i32)
                } else {
                    step as i32
                };
                st.scroll = (st.scroll as i32 + delta).clamp(0, max_scroll as i32) as usize;
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::WavExport | Dialog::AddInstrument)) {
            return;
        }
        if matches!(self.dialog, Some(Dialog::Routing(_))) {
            let knob = match self.dialog.as_ref() {
                Some(Dialog::Routing(st)) if st.tab == 0 => routing_knob_at(x, y),
                _ => None,
            };
            if let Some(field) = knob {
                let Some(Dialog::Routing(st)) = self.dialog.as_ref() else {
                    return;
                };
                let ch = st.channel;
                let dir = if sy > 0.0 { 1 } else { -1 };
                self.routing_select_field(field);
                self.routing_step_channel(ch, field, dir);
                return;
            }
            let over_list = (ROUTING_LIST_X..ROUTING_LIST_X + ROUTING_LIST_W).contains(&x)
                && (ROUTING_LIST_Y..ROUTING_LIST_Y + ROUTING_LIST_H).contains(&y);
            if over_list {
                let on_channels_tab = matches!(
                    self.dialog.as_ref(),
                    Some(Dialog::Routing(st)) if st.tab == 0
                );
                if on_channels_tab {
                    let channels = self.lock().module.channels.clamp(1, MAX_CHANNELS);
                    let max_scroll = channels.saturating_sub(ROUTING_VISIBLE_CHANNELS);
                    let delta = if sy > 0.0 { -1 } else { 1 };
                    if let Some(Dialog::Routing(st)) = self.dialog.as_mut() {
                        st.ch_scroll =
                            (st.ch_scroll as i32 + delta).clamp(0, max_scroll as i32) as usize;
                    }
                }
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::LanePicker(_))) {
            let delta = if sy > 0.0 { -1 } else { 1 };
            self.lane_picker_move(delta);
            return;
        }
        if matches!(self.dialog, Some(Dialog::SongList(_))) {
            let delta = if sy > 0.0 { -1 } else { 1 };
            self.song_list_move(delta);
            return;
        }
        if matches!(self.dialog, Some(Dialog::AudioDevices(_))) {
            let delta = if sy > 0.0 { -1 } else { 1 };
            self.audio_devices_move(delta);
            return;
        }
        if matches!(self.dialog, Some(Dialog::MasterFx)) {
            if let Some(idx) = crate::ui::render::master_fx_knob_at(x, y) {
                self.master_fx_selected = idx;
                let k = crate::ui::render::MASTER_FX_KNOBS[idx];
                let step_dir = if sy > 0.0 { 1 } else { -1 };
                let before = {
                    let mut eng = self.lock();
                    let before = eng.module.clone();
                    let cur = crate::ui::render::master_fx_knob_value(&eng.module.master_fx, idx);
                    let step = if idx == 4 && eng.module.master_fx.delay_sync {
                        1
                    } else {
                        k.step.max(1)
                    };
                    crate::ui::render::set_master_fx_knob_value(
                        &mut eng.module.master_fx,
                        idx,
                        cur + step_dir * step,
                    );
                    eng.module.modified = true;
                    before
                };
                if self.lock().module.master_fx != before.master_fx {
                    self.record_module_undo_labeled(before, "Master FX knob");
                }
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::GridInstrument(_))) {
            let delta = if sy > 0.0 { -1 } else { 1 };
            self.grid_picker_move(delta);
            return;
        }
        if let Some(Dialog::ImportNotes(st)) = self.dialog.as_mut() {
            let total = import_notes_lines(&st.notes, IMPORT_NOTES_WRAP).len();
            let max_scroll = total.saturating_sub(IMPORT_NOTES_VISIBLE);
            let delta = if sy > 0.0 { -2 } else { 2 };
            st.scroll = (st.scroll as i32 + delta).clamp(0, max_scroll as i32) as usize;
            return;
        }
        if matches!(self.dialog, Some(Dialog::SoundLab(_))) {
            let ctx = match self.dialog.as_ref() {
                Some(Dialog::SoundLab(st)) if !st.target.is_audio() => {
                    Some((st.model(), st.params.looped))
                }
                _ => None,
            };
            if let Some((model, looped)) = ctx {
                if let Some(ctrl_idx) = crate::ui::sound_lab::sound_lab_knob_at(model, looped, x, y)
                {
                    let acid_patch = match self.dialog.as_mut() {
                        Some(Dialog::SoundLab(st)) => {
                            st.active_control = ctrl_idx;
                            let step = st
                                .controls()
                                .get(ctrl_idx)
                                .map(|c| c.step.max(1))
                                .unwrap_or(1);
                            let delta = if sy > 0.0 { step } else { -step };
                            st.step_active(delta);
                            (st.model() == crate::synth::SoundModel::Acid).then_some(st.params.acid)
                        }
                        _ => None,
                    };
                    if let Some(patch) = acid_patch {
                        let __engine_arc = Arc::clone(&self.engine);
                        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                        eng.update_acid_preview_patch(patch);
                    }
                    return;
                }
            }
            let delta = if sy > 0.0 { -1 } else { 1 };
            if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
                st.scroll_presets(delta);
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::FxAssist(_))) {
            if let Some(Dialog::FxAssist(st)) = self.dialog.as_mut() {
                let nctl = st.step_count();
                if nctl > 0 {
                    let target = fx_assist::slider_at(nctl, x, y)
                        .unwrap_or_else(|| st.active_control.min(nctl - 1));
                    let step = st.def().controls[target].step.max(1) as i32;
                    let delta = if sy > 0.0 { step } else { -step };
                    st.step_control(target, delta);
                }
            }
            self.fx_assist_refresh_preview();
            return;
        }
        if let Some(Dialog::File(state)) = self.dialog.as_ref() {
            let last = state.entries.len().saturating_sub(1);
            let cur = state.selected as i32 + dir * 3;
            let new = cur.clamp(0, last as i32) as usize;
            self.file_select_move(new, false);
            return;
        }
        // Wheel over the expanded deck order list steps the selected order on
        // every screen (only when no modal dialog is blocking the background).
        if self.dialog.is_none()
            && (DECK_ORDER_X..DECK_ORDER_X + DECK_ORDER_W).contains(&x)
            && (DECK_Y..DECK_Y + DECK_H).contains(&y)
        {
            let len = self.lock().module.orders.len();
            if len > 0 {
                if self.lock().transport_playing() && self.follow_playback {
                    self.follow_playback = false;
                    self.set_status(FOLLOW_PAUSED_HINT);
                }
                let n = (self.selected_order as i32 + dir).clamp(0, len as i32 - 1) as usize;
                self.select_order(n);
            }
            return;
        }
        // Persistent sidebar: orders list steps selection; mixer pages channels.
        if self.dialog.is_none()
            && x >= SIDEBAR_X
            && (SIDEBAR_Y..SIDEBAR_Y + SIDEBAR_H).contains(&y)
        {
            if (SIDEBAR_INSTRUMENTS_Y..SIDEBAR_INSTRUMENTS_Y + SIDEBAR_INSTRUMENTS_H).contains(&y) {
                let visible = self.lock().module.visible_instruments();
                if !visible.is_empty() {
                    let cur = (self.selected_instrument.saturating_sub(1) as usize)
                        .min(MAX_INSTRUMENTS - 1);
                    let next = if let Some(pos) = visible.iter().position(|&i| i == cur) {
                        let ni = (pos as i32 + dir).clamp(0, visible.len() as i32 - 1);
                        visible[ni as usize]
                    } else if dir >= 0 {
                        visible
                            .iter()
                            .copied()
                            .find(|&i| i > cur)
                            .unwrap_or(*visible.last().unwrap())
                    } else {
                        visible
                            .iter()
                            .rev()
                            .copied()
                            .find(|&i| i < cur)
                            .unwrap_or(visible[0])
                    };
                    self.select_instrument((next + 1) as u8);
                } else {
                    self.set_status("All instruments are collapsed - expand a group header");
                }
            } else if (SIDEBAR_MIXER_Y..SIDEBAR_MIXER_Y + SIDEBAR_MIXER_H).contains(&y) {
                let channels = self.lock().module.channels.max(1);
                let pages = channels.div_ceil(SIDEBAR_MIX_CHANNELS).max(1);
                let new_page = (self.ch_page as i32 + dir).clamp(0, pages as i32 - 1) as usize;
                if new_page != self.ch_page {
                    self.ch_page = new_page;
                    let first = self.ch_page * SIDEBAR_MIX_CHANNELS + 1;
                    let last = (first + SIDEBAR_MIX_CHANNELS - 1).min(channels);
                    self.set_status(format!("Mixer channels {}-{} of {}", first, last, channels));
                }
            }
            return;
        }
        if self.dialog.is_some() {
            return;
        }
        match self.screen {
            Screen::Pattern => {
                let (rows, channels) = {
                    let __engine_arc = Arc::clone(&self.engine);
                    let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    let pat = self.current_pattern_index(&eng.module);
                    (
                        eng.module.pattern_at(pat).map(|p| p.rows).unwrap_or(64),
                        eng.module.channels,
                    )
                };
                if y < PAT_ROWS_Y && x >= 24 && (DECK_Y..DECK_Y + DECK_H).contains(&y) {
                    // Over the deck order list: scroll selected order.
                    let len = self.lock().module.orders.len();
                    if (432..536).contains(&x) && len > 0 {
                        if dir > 0 {
                            self.select_order((self.selected_order + 1).min(len - 1));
                        } else {
                            self.select_order(self.selected_order.saturating_sub(1));
                        }
                    }
                    return;
                }
                if self.lock().transport_playing() && self.follow_playback {
                    self.follow_playback = false;
                    self.set_status(FOLLOW_PAUSED_HINT);
                }
                let step = 3 * dir;
                let max_scroll = rows.saturating_sub(PAT_VISIBLE_ROWS);
                self.scroll_row =
                    (self.scroll_row as i32 + step).clamp(0, max_scroll as i32) as usize;
                let _ = channels;
            }
            Screen::Orders => {
                if x < 250 {
                    let total = self.lock().module.patterns.len();
                    let max_scroll = total.saturating_sub(ORDERS_VISIBLE);
                    self.order_scroll =
                        (self.order_scroll as i32 + 3 * dir).clamp(0, max_scroll as i32) as usize;
                } else {
                    let len = self.lock().module.orders.len();
                    if len > 0 {
                        if self.lock().transport_playing() && self.follow_playback {
                            self.follow_playback = false;
                            self.set_status(FOLLOW_PAUSED_HINT);
                        }
                        let n = (self.selected_order as i32 + 3 * dir).clamp(0, len as i32 - 1)
                            as usize;
                        self.select_order(n);
                    }
                }
            }
            Screen::Arranger => {
                let len = self.lock().module.orders.len();
                if len > 0 {
                    if self.lock().transport_playing() && self.follow_playback {
                        self.follow_playback = false;
                        self.set_status(FOLLOW_PAUSED_HINT);
                    }
                    let n =
                        (self.selected_order as i32 + 3 * dir).clamp(0, len as i32 - 1) as usize;
                    self.select_arranger_slot(n);
                }
            }
            Screen::Grid => {
                self.grid_page_step(if dir > 0 { 1 } else { -1 });
            }
            Screen::Jam => {
                if self.jam_stems_mode {
                    if shift {
                        let chs = self.lock().module.channels;
                        let max_ch = chs.saturating_sub(JAM_STEMS_COLS);
                        self.scroll_channel =
                            (self.scroll_channel as i32 + dir).clamp(0, max_ch as i32) as usize;
                    } else {
                        let len = self.lock().module.orders.len();
                        let max_s = len.saturating_sub(JAM_STEMS_VISIBLE_ROWS);
                        self.jam_stems_scroll =
                            (self.jam_stems_scroll as i32 + dir).clamp(0, max_s as i32) as usize;
                    }
                } else {
                    self.execute_action(if dir > 0 {
                        Action::JamPageNext
                    } else {
                        Action::JamPagePrev
                    });
                }
            }
            Screen::Instrument
                // Wheel over the sample list cycles the instrument; elsewhere cycle sample.
                if x >= 320 => {
                    let count = self
                        .lock()
                        .module
                        .instruments
                        .get((self.selected_instrument - 1) as usize)
                        .map(|i| i.samples.len())
                        .unwrap_or(0);
                    if count > 0 {
                        let n =
                            (self.selected_sample as i32 + dir).rem_euclid(count as i32) as usize;
                        self.select_sample_previewing(n);
                    }
                }
            _ => {}
        }
    }
}
