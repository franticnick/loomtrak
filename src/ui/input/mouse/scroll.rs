//! Scrollbar geometry/dragging and mouse wheel scrolling.

use super::*;

impl App {
    pub(crate) fn scrollbar_geometry(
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
            ScrollTarget::SongList => {
                let Some(Dialog::SongList(st)) = self.dialog.as_ref() else {
                    return None;
                };
                let total = st.entries.len();
                let visible = SONG_LIST_VISIBLE;
                if total <= visible {
                    return None;
                }
                let offset = visible_scroll_offset(st.scroll, st.selected, total, visible);
                let (sx, sy, sw, sh) = song_list_scrollbar_rect();
                Some((sx, sy, sw, sh, total, visible, offset))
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
                let total = st.browser_len();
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
            ScrollTarget::StarterLayer => {
                let Some(Dialog::StarterLayerPicker(st)) = self.dialog.as_ref() else {
                    return None;
                };
                let total = crate::starter::STARTER_KIT_COUNT.max(1);
                let visible = STARTER_LAYER_VISIBLE;
                let max_scroll = total.saturating_sub(visible);
                let offset = st.scroll.min(max_scroll);
                let (sx, sy, sw, sh) = starter_layer_scrollbar_rect();
                Some((sx, sy, sw, sh, total, visible, offset))
            }
            ScrollTarget::RecordDevices => {
                let Some(Dialog::AudioRecord(st)) = self.dialog.as_ref() else {
                    return None;
                };
                let (sx, sy, sw, sh) = record_device_scrollbar_rect(st.devices.len())?;
                let rows = st.devices.len() + 1;
                let visible = RECORD_DEVICES_VISIBLE;
                let offset = st.scroll.min(rows.saturating_sub(visible));
                Some((sx, sy, sw, sh, rows, visible, offset))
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
                    | ScrollTarget::SongList
                    | ScrollTarget::LanePicker
                    | ScrollTarget::SoundLabPresets
                    | ScrollTarget::RoutingChannels
                    | ScrollTarget::RecordDevices
                    | ScrollTarget::StarterLayer => None,
                }
            }
        }
    }

    pub(crate) fn scrollbar_at(
        &self,
        x: i32,
        y: i32,
    ) -> Option<(ScrollTarget, i32, i32, i32, i32, usize, usize, usize)> {
        for target in [
            ScrollTarget::FileList,
            ScrollTarget::SongList,
            ScrollTarget::LanePicker,
            ScrollTarget::SoundLabPresets,
            ScrollTarget::RoutingChannels,
            ScrollTarget::RecordDevices,
            ScrollTarget::StarterLayer,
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

    pub(crate) fn apply_scrollbar_offset(&mut self, target: ScrollTarget, offset: usize) {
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
            ScrollTarget::SongList => {
                let visible = SONG_LIST_VISIBLE;
                if let Some(Dialog::SongList(st)) = self.dialog.as_mut() {
                    let total = st.entries.len();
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
                        let total = st.browser_len();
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
            ScrollTarget::StarterLayer => {
                let total = crate::starter::STARTER_KIT_COUNT.max(1);
                let visible = STARTER_LAYER_VISIBLE;
                let max_scroll = total.saturating_sub(visible);
                let s = offset.min(max_scroll);
                let selected = if let Some(Dialog::StarterLayerPicker(st)) = self.dialog.as_mut() {
                    st.scroll = s;
                    let last = (s + visible - 1).min(total - 1);
                    st.selected = st.selected.clamp(s, last);
                    Some(st.selected)
                } else {
                    None
                };
                if let Some(idx) = selected {
                    self.starter_layer_preview(idx);
                }
            }
            ScrollTarget::RecordDevices => {
                if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                    let rows = st.devices.len() + 1;
                    let visible = rows.min(RECORD_DEVICES_VISIBLE);
                    st.scroll = offset.min(rows.saturating_sub(visible));
                }
            }
        }
    }

    pub(crate) fn handle_scrollbar_mouse(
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

    pub(crate) fn handle_scroll(&mut self, x: i32, y: i32, sx: f32, sy: f32, shift: bool) {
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
        if self.dialog.is_none()
            && self.screen == Screen::Sample
            && (WAVE_X..WAVE_X + WAVE_W).contains(&x)
            && (WAVE_Y..WAVE_Y + WAVE_H).contains(&y)
        {
            if sy != 0.0 {
                if shift {
                    let dir = if sy > 0.0 { 1 } else { -1 };
                    self.sample_zoom_step(dir);
                } else {
                    let dir = if sy > 0.0 { -1 } else { 1 };
                    self.sample_scroll_view(dir);
                }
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
                if let Some((col, row, page)) = self.grid_cell_at(x, y) {
                    self.grid_col = col;
                    self.grid_row = row;
                    self.grid_page = page;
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
        if matches!(self.dialog, Some(Dialog::SampleSlice(_))) {
            let knob = matches!(
                self.dialog.as_ref(),
                Some(Dialog::SampleSlice(st))
                    if st.mode == SliceModeUi::Transient && slice_sensitivity_knob_at(x, y)
            );
            if knob {
                let step = crate::sample_edit::TRANSIENT_SENSITIVITY_STEP;
                let delta = if sy > 0.0 { step } else { -step };
                self.slice_adjust_sensitivity(delta);
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::StarterLayerPicker(_))) {
            let delta = if sy > 0.0 { -1 } else { 1 };
            self.starter_layer_move(delta);
            return;
        }
        if matches!(self.dialog, Some(Dialog::GridSidPicker(_))) {
            let delta = if sy > 0.0 { -1 } else { 1 };
            self.grid_sid_picker_move(delta);
            return;
        }
        if matches!(self.dialog, Some(Dialog::GridAcidPreset(_))) {
            let delta = if sy > 0.0 { -1 } else { 1 };
            if let Some(Dialog::GridAcidPreset(st)) = self.dialog.as_mut() {
                st.move_selection(delta, crate::ui::layout::GRID_ACID_PRESET_VISIBLE);
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::GridSelect(_))) {
            let delta = if sy > 0.0 { -1 } else { 1 };
            let total = self.lock().module.grids.len();
            if let Some(Dialog::GridSelect(st)) = self.dialog.as_mut() {
                st.move_selection(delta, total, crate::ui::layout::GRID_SELECT_VISIBLE);
            }
            return;
        }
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
        if matches!(self.dialog, Some(Dialog::AudioRecord(_))) {
            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                let rows = st.devices.len() + 1;
                let visible = rows.min(RECORD_DEVICES_VISIBLE);
                let max_scroll = rows.saturating_sub(visible) as i32;
                if max_scroll > 0 {
                    let delta = if sy > 0.0 { -1 } else { 1 };
                    st.scroll = (st.scroll as i32 + delta).clamp(0, max_scroll) as usize;
                }
            }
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
        if matches!(
            self.dialog.as_ref(),
            Some(Dialog::SoundLab(st)) if st.preset_save_prompt.is_some()
        ) {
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
                // Wheel over the layer workspace cycles the selected layer.
                if x >= INS_RIGHT_X => {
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
