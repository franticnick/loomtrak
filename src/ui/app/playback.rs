//! `impl App` methods extracted from the monolithic app module.

use super::*;

impl App {
    /// Keep the pattern editor's order/pattern and row viewport on the
    /// currently playing position. Called once per UI frame while playing.
    pub fn update_playback_follow(&mut self) {
        if !self.follow_playback || self.dialog.is_some() {
            self.pattern_centered_follow = false;
            self.pattern_view_top = self.scroll_row as i32;
            self.pattern_scroll_offset_px = 0;
            return;
        }
        if self.screen == Screen::Jam {
            self.pattern_centered_follow = false;
            self.pattern_view_top = self.scroll_row as i32;
            let info = {
                let a = Arc::clone(&self.engine);
                let eng = a.lock().unwrap_or_else(|p| p.into_inner());
                if eng.playing && eng.mode == PlayMode::Jam {
                    Some((eng.song_pos, eng.module.orders.len().max(1)))
                } else {
                    None
                }
            };
            if let Some((song_pos, len)) = info {
                let pages = self.jam_page_count(len);
                self.jam_page = (song_pos / JAM_PER_PAGE).min(pages - 1);
            }
            return;
        }
        if self.screen != Screen::Pattern {
            self.pattern_centered_follow = false;
            self.pattern_view_top = self.scroll_row as i32;
            self.pattern_scroll_offset_px = 0;
            return;
        }
        let info = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            if !eng.transport_playing() {
                None
            } else {
                let pat_idx = eng.pattern_index;
                let rows = eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64);
                // While paused, snap the visual follow position to the exact
                // paused row instead of freezing between two rows.
                let progress = if eng.paused { 0.0 } else { eng.row_progress() };
                Some((
                    eng.mode,
                    eng.song_pos,
                    pat_idx,
                    eng.row,
                    progress,
                    rows,
                    eng.module.orders.clone(),
                ))
            }
        };
        let Some((mode, song_pos, played_pat, played_row, progress, played_rows, orders)) = info
        else {
            self.pattern_centered_follow = false;
            self.pattern_view_top = self.scroll_row as i32;
            self.pattern_scroll_offset_px = 0;
            return;
        };
        if orders.is_empty() {
            return;
        }
        // In song mode follow the playing order; in pattern mode make sure the
        // played pattern is the one on screen (select an order that contains it
        // if the user clicked a different order meanwhile).
        let target_order = if matches!(mode, PlayMode::Song | PlayMode::Jam) {
            song_pos.min(orders.len() - 1)
        } else {
            let cur_pat = {
                let __engine_arc = Arc::clone(&self.engine);
                let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                self.current_pattern_index(&eng.module)
            };
            if cur_pat == played_pat {
                self.selected_order.min(orders.len() - 1)
            } else {
                orders
                    .iter()
                    .position(|&p| p as usize == played_pat)
                    .unwrap_or(self.selected_order.min(orders.len() - 1))
            }
        };
        if target_order != self.selected_order {
            self.select_order(target_order);
        }
        // Centered smooth follow: keep the active row centered and scroll the
        // pattern stream continuously through it. Neighbouring orders/patterns
        // are rendered above and below so pattern/order wraps stay seamless.
        let rows = played_rows.max(1);
        let (top, offset) = crate::ui::layout::centered_scroll_origin(played_row, progress);
        self.pattern_centered_follow = true;
        self.pattern_view_top = top;
        self.pattern_scroll_offset_px = offset.clamp(0, crate::ui::layout::PAT_ROW_H - 1);
        let max_scroll = rows.saturating_sub(PAT_VISIBLE_ROWS) as i32;
        self.scroll_row = top.clamp(0, max_scroll.max(0)) as usize;
    }

    pub fn toggle_follow_playback(&mut self) {
        self.follow_playback = !self.follow_playback;
        if !self.follow_playback {
            self.pattern_scroll_offset_px = 0;
            self.pattern_centered_follow = false;
            self.pattern_view_top = self.scroll_row as i32;
        }
        let msg = if self.follow_playback {
            "Playback follow ON"
        } else {
            "Playback follow OFF (Ctrl+F to resume)"
        };
        self.set_status(msg);
    }

    pub(super) fn apply_instrument_selection(&mut self, number: u8) {
        let n = number.clamp(1, MAX_INSTRUMENTS as u8);
        self.preview_cursor = None;
        self.preview_scrub_active = false;
        if n != self.selected_instrument {
            self.selected_instrument = n;
            self.selected_sample = 0;
            self.env_point_sel = None;
            self.wave_sel = None;
            self.selected_field = None;
            self.num_edit = None;
            self.preview_cursor = None;
            self.preview_scrub_active = false;
            self.reset_sample_view();
        }
        let (total_lanes, lane) = {
            let eng = self.lock();
            let lanes = eng.module.instrument_lanes();
            let total = lanes.len().max(1);
            let total_instruments = eng.module.instruments.len().min(MAX_INSTRUMENTS).max(1);
            let idx = (self.selected_instrument as usize - 1).min(total_instruments - 1);
            let lane = lanes
                .iter()
                .position(|lane| matches!(lane, InstrumentLane::Instrument(i) if *i == idx))
                .or_else(|| {
                    eng.module.instrument_group_at(idx).and_then(|gi| {
                        lanes
                            .iter()
                            .position(|lane| matches!(lane, InstrumentLane::Group(g) if *g == gi))
                    })
                })
                .unwrap_or(0);
            (total, lane)
        };
        self.side_instr_scroll = visible_scroll_offset(
            self.side_instr_scroll,
            lane,
            total_lanes,
            SIDEBAR_INSTRUMENTS_VISIBLE,
        );
    }

    pub fn select_instrument(&mut self, number: u8) {
        self.selected_instrument_group = None;
        self.instrument_sel = None;
        self.instrument_multi.clear();
        self.apply_instrument_selection(number);
    }

    pub fn select_sample(&mut self, idx: usize) {
        let n_samples = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.module
                .instruments
                .get((self.selected_instrument - 1) as usize)
                .map(|i| i.samples.len())
                .unwrap_or(0)
        };
        if n_samples == 0 {
            self.selected_sample = 0;
        } else {
            self.selected_sample = idx.min(n_samples - 1);
        }
        self.wave_sel = None;
        self.env_point_sel = None;
        self.selected_field = None;
        self.num_edit = None;
        self.reset_sample_view();
        self.preview_cursor = None;
        self.preview_scrub_active = false;
    }

    /// Jump playback immediately to an order (double-click while playing).
    /// Song mode starts at that order's row 0, Pattern loop switches to that
    /// order's pattern, and Jam launches the slot.
    pub fn jump_to_order(&mut self, order: usize) {
        self.clear_live_record_state();
        self.follow_playback = true;
        let (order, msg) = {
            let arc = Arc::clone(&self.engine);
            let mut eng = arc.lock().unwrap_or_else(|p| p.into_inner());
            let order = order.min(eng.module.orders.len().saturating_sub(1));
            let pat = eng.module.pattern_for_order(order);
            let mode = eng.mode;
            eng.stop();
            match mode {
                PlayMode::Pattern => eng.play_pattern(pat, 0),
                PlayMode::Jam => eng.play_jam(order),
                PlayMode::Song => eng.play_song(order, 0),
            }
            let msg = match mode {
                PlayMode::Pattern => format!("Looping pattern {:02X} (order {:02X})", pat, order),
                PlayMode::Jam => format!("Jam: playing order {:02X} (pattern {:02X})", order, pat),
                PlayMode::Song => format!("Jumped to order {:02X} (pattern {:02X})", order, pat),
            };
            (order, msg)
        };
        self.select_order(order);
        self.set_status(msg);
    }

    pub fn select_order(&mut self, order: usize) {
        self.pattern_edit = None;
        self.close_pattern_menu();
        let len = self.lock().module.orders.len();
        if len == 0 {
            self.selected_order = 0;
            return;
        }
        self.selected_order = order.min(len - 1);
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.module.pattern_for_order(self.selected_order)
        };
        let rows = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64)
        };
        if self.cursor_row >= rows {
            self.cursor_row = rows.saturating_sub(1);
        }
        let max_scroll = len.saturating_sub(ORDERS_VISIBLE);
        if self.order_scroll > max_scroll {
            self.order_scroll = max_scroll;
        }
        if self.selected_order < self.order_scroll {
            self.order_scroll = self.selected_order;
        } else if self.selected_order >= self.order_scroll + ORDERS_VISIBLE {
            self.order_scroll = self.selected_order + 1 - ORDERS_VISIBLE;
        }
        let max_deck_scroll = len.saturating_sub(DECK_ORDER_VISIBLE);
        if self.deck_order_scroll > max_deck_scroll {
            self.deck_order_scroll = max_deck_scroll;
        }
        if self.selected_order < self.deck_order_scroll {
            self.deck_order_scroll = self.selected_order;
        } else if self.selected_order >= self.deck_order_scroll + DECK_ORDER_VISIBLE {
            self.deck_order_scroll = self.selected_order + 1 - DECK_ORDER_VISIBLE;
        }
    }

    /// Apply a scrollbar offset to one of the order lists, keeping the selected
    /// order inside that list's visible window and synchronizing the other
    /// order-list scroll fields so thumbnails and views stay consistent.
    pub fn apply_order_scroll(&mut self, target: ScrollTarget, offset: usize) {
        if target == ScrollTarget::OrdersMain {
            let total = self.lock().module.patterns.len();
            if total == 0 {
                return;
            }
            self.order_scroll = offset.min(total.saturating_sub(ORDERS_VISIBLE));
            return;
        }
        let len = self.lock().module.orders.len();
        if len == 0 {
            return;
        }
        let visible = match target {
            ScrollTarget::ArrangerRows => ARR_VISIBLE,
            ScrollTarget::DeckOrders => DECK_ORDER_VISIBLE,
            _ => return,
        };
        if self.lock().transport_playing() && self.follow_playback {
            self.follow_playback = false;
            self.set_status(FOLLOW_PAUSED_HINT);
        }
        let s = offset.min(len.saturating_sub(visible));
        let last = (s + visible - 1).min(len - 1);
        let sel = self.selected_order.min(len - 1);
        self.selected_order = if sel < s {
            s
        } else if sel > last {
            last
        } else {
            sel
        };
        match target {
            ScrollTarget::OrdersMain => self.order_scroll = s,
            ScrollTarget::ArrangerRows => self.arr_scroll = s,
            ScrollTarget::DeckOrders => self.deck_order_scroll = s,
            _ => {}
        }
        self.order_scroll =
            visible_scroll_offset(self.order_scroll, self.selected_order, len, ORDERS_VISIBLE);
        self.deck_order_scroll = visible_scroll_offset(
            self.deck_order_scroll,
            self.selected_order,
            len,
            DECK_ORDER_VISIBLE,
        );
        self.clamp_selection();
    }

    /// Apply the sidebar instrument scrollbar offset, keeping the selected
    /// instrument inside the visible window.
    pub fn apply_instrument_scroll(&mut self, offset: usize) {
        let visible = SIDEBAR_INSTRUMENTS_VISIBLE;
        let (total_lanes, s, cur_lane, window_instruments) = {
            let eng = self.lock();
            let lanes = eng.module.instrument_lanes();
            let total = lanes.len().max(1);
            let s = offset.min(total.saturating_sub(visible));
            let last = (s + visible - 1).min(total - 1);
            let total_instruments = eng.module.instruments.len().min(MAX_INSTRUMENTS).max(1);
            let sel =
                (self.selected_instrument.saturating_sub(1) as usize).min(total_instruments - 1);
            let cur_lane = lanes
                .iter()
                .position(|lane| matches!(lane, InstrumentLane::Instrument(i) if *i == sel))
                .or_else(|| {
                    eng.module.instrument_group_at(sel).and_then(|gi| {
                        lanes
                            .iter()
                            .position(|lane| matches!(lane, InstrumentLane::Group(g) if *g == gi))
                    })
                })
                .unwrap_or(0);
            let window_instruments = if s <= last {
                lanes[s..=last]
                    .iter()
                    .filter_map(|lane| match lane {
                        InstrumentLane::Instrument(i) => Some(*i),
                        InstrumentLane::Group(_) => None,
                    })
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            (total, s, cur_lane, window_instruments)
        };
        let mut target = self.selected_instrument;
        if cur_lane < s || cur_lane >= s + visible {
            let picked = if cur_lane < s {
                window_instruments.first().copied()
            } else {
                window_instruments.last().copied()
            };
            if let Some(i) = picked {
                target = (i + 1) as u8;
            }
        }
        self.side_instr_scroll = s;
        self.select_instrument(target);
        let focus = {
            let eng = self.lock();
            self.sidebar_instrument_focus_lane(&eng.module)
        };
        self.side_instr_scroll =
            visible_scroll_offset(self.side_instr_scroll, focus, total_lanes, visible);
    }

    /// Apply the pattern vertical row scrollbar offset, keeping the edit cursor
    /// inside the visible row window.
    pub fn set_pattern_rows_scroll_from_bar(&mut self, offset: usize, rows: usize) {
        if rows == 0 {
            return;
        }
        if self.lock().transport_playing() && self.follow_playback {
            self.follow_playback = false;
            self.set_status(FOLLOW_PAUSED_HINT);
        }
        let s = offset.min(rows.saturating_sub(PAT_VISIBLE_ROWS));
        self.scroll_row = s;
        let last = (s + PAT_VISIBLE_ROWS - 1).min(rows - 1);
        let row = self.cursor_row.min(rows - 1);
        self.cursor_row = if row < s {
            s
        } else if row > last {
            last
        } else {
            row
        };
    }

    pub(super) fn launchkey_session_led_note(slot: usize) -> u8 {
        if slot < 8 {
            96 + slot as u8
        } else {
            112 + (slot - 8) as u8
        }
    }

    pub(super) fn launchkey_drum_led_note(slot: usize) -> u8 {
        const TOP: [u8; 8] = [40, 41, 42, 43, 48, 49, 50, 51];
        const BOTTOM: [u8; 8] = [36, 37, 38, 39, 44, 45, 46, 47];
        if slot < 8 {
            TOP[slot]
        } else {
            BOTTOM[slot - 8]
        }
    }

    pub(super) fn launchkey_session_pad_colors(&self) -> [u8; 16] {
        let eng = self.lock();
        let channels = eng.module.channels.min(8);
        let orders_len = eng.module.orders.len();
        let playing_jam = eng.playing && eng.mode == PlayMode::Jam;
        let queued = eng.queued_jam_order;
        let mut out = [Self::LK_OFF; 16];
        for col in 0..8 {
            if col >= channels {
                continue;
            }
            // Top row: channel mute state (blue = active, yellow = muted).
            out[col] = if eng.mute[col] {
                Self::LK_YELLOW
            } else {
                Self::LK_BLUE
            };
            // Bottom row: current Stop/Solo/Mute/Clips pad mode.
            out[8 + col] = match self.launchkey_ssm_mode {
                0 => {
                    let order = self.jam_page * JAM_PER_PAGE + col;
                    if order < orders_len {
                        if playing_jam && eng.song_pos == order {
                            Self::LK_GREEN
                        } else if queued == Some(order) {
                            Self::LK_YELLOW
                        } else if self.selected_order == order {
                            Self::LK_ORANGE
                        } else {
                            Self::LK_CYAN
                        }
                    } else {
                        Self::LK_OFF
                    }
                }
                1 => Self::LK_RED,
                2 => {
                    if eng.solo[col] {
                        Self::LK_BLUE
                    } else {
                        Self::LK_OFF
                    }
                }
                _ => {
                    if eng.mute[col] {
                        Self::LK_YELLOW
                    } else {
                        Self::LK_BLUE
                    }
                }
            };
        }
        out
    }

    pub(super) fn launchkey_drum_pad_colors(&self) -> [u8; 16] {
        let idle = if self.live_record {
            Self::LK_RED
        } else if self.edit_mode {
            Self::LK_ORANGE
        } else {
            Self::LK_BLUE
        };
        let mut out = [Self::LK_OFF; 16];
        for (slot, color) in out.iter_mut().enumerate() {
            let note = Self::launchkey_drum_led_note(slot);
            *color = if self.midi_keys_down.contains(&note) {
                Self::LK_GREEN
            } else {
                idle
            };
        }
        out
    }

    /// Compute changed Launchkey pad LED messages for the current state.
    /// Session pads show mute/mixer/clip state; Drum pads show the current
    /// EDIT/REC state and light green while held. Unsupported custom layouts
    /// leave the device LEDs alone.
    pub fn launchkey_led_updates(&mut self) -> Vec<[u8; 3]> {
        let mode = self.launchkey_pad_mode;
        if mode != 1 && mode != 2 {
            if self.launchkey_led_mode != mode {
                self.launchkey_led_mode = mode;
                self.launchkey_led_cache = [0xFF; 16];
            }
            return Vec::new();
        }
        if self.launchkey_led_mode != mode {
            self.launchkey_led_mode = mode;
            self.launchkey_led_cache = [0xFF; 16];
        }
        let colors = if mode == 2 {
            self.launchkey_session_pad_colors()
        } else {
            self.launchkey_drum_pad_colors()
        };
        // Session static colour is Note On channel 1; Drum static is channel 10.
        let status = if mode == 2 { 0x90u8 } else { 0x99u8 };
        let mut messages = Vec::new();
        for slot in 0..16 {
            let color = colors[slot];
            if self.launchkey_led_cache[slot] == color {
                continue;
            }
            self.launchkey_led_cache[slot] = color;
            let note = if mode == 2 {
                Self::launchkey_session_led_note(slot)
            } else {
                Self::launchkey_drum_led_note(slot)
            };
            messages.push([status, note, color]);
        }
        messages
    }

    /// Set the user master output gain (0..=200%, 100% = unity).
    pub fn set_master_volume(&mut self, volume: u8) {
        let v = volume.min(MAX_MASTER_VOLUME);
        self.lock().set_master_volume(v);
        self.set_status(format!("Master volume {}%", v));
    }

    /// Set one channel's mixer fader gain (0..=200%, 100% = unity).
    pub fn set_channel_mix_volume(&mut self, ch: usize, volume: u8) {
        let channels = {
            let mut eng = self.lock();
            if ch >= eng.module.channels.min(MAX_CHANNELS) {
                return;
            }
            let v = volume.min(MAX_CHANNEL_VOLUME);
            eng.set_channel_volume(ch, v);
            v
        };
        self.set_status(format!("Channel {:02} volume {}%", ch + 1, channels));
    }

    /// Set one channel's mixer pan/balance (0..=255, 128 = center).
    pub fn set_channel_mix_pan(&mut self, ch: usize, pan: u8) {
        let pan = {
            let mut eng = self.lock();
            if ch >= eng.module.channels.min(MAX_CHANNELS) {
                return;
            }
            eng.set_channel_pan(ch, pan);
            pan
        };
        let label = if pan == 128 {
            "C".to_string()
        } else if pan < 128 {
            format!("L{}", 128 - pan)
        } else {
            format!("R{}", pan - 128)
        };
        self.set_status(format!("Channel {:02} pan {} ({})", ch + 1, pan, label));
    }

    /// Set one channel's stereo width in percent (0..=200, 100 = normal).
    pub fn set_channel_mix_width(&mut self, ch: usize, width: u8) {
        let width = {
            let mut eng = self.lock();
            if ch >= eng.module.channels.min(MAX_CHANNELS) {
                return;
            }
            let v = width.min(MAX_CHANNEL_WIDTH);
            eng.set_channel_width(ch, v);
            v
        };
        self.set_status(format!("Channel {:02} stereo width {}%", ch + 1, width));
    }

    /// Start a non-blocking WAV render on a background thread and show the
    /// progress dialog. The module and live mixer settings are cloned, so
    /// playback/editing can continue conceptually and cancelling never leaves
    /// a partial destination file.
    pub fn start_wav_export(&mut self, path: PathBuf) {
        let (module, mix) = {
            let eng = self.lock();
            (eng.module.clone(), eng.mix_snapshot())
        };
        let job = wavexport::spawn_wav_export_mix(
            module,
            path,
            wavexport::EXPORT_SAMPLE_RATE,
            wavexport::EXPORT_MAX_SECONDS,
            mix,
        );
        self.wav_export = Some(job);
        self.dialog = Some(Dialog::WavExport);
        self.set_status("Rendering WAV...");
    }

    /// Render only the currently selected pattern/order slot to WAV.
    pub fn start_pattern_wav_export(&mut self, path: PathBuf) {
        let (module, mix, pat_idx) = {
            let eng = self.lock();
            let pat_idx = self.current_pattern_index(&eng.module);
            (eng.module.clone(), eng.mix_snapshot(), pat_idx)
        };
        let job = wavexport::spawn_wav_export_pattern_mix(
            module,
            path,
            wavexport::EXPORT_SAMPLE_RATE,
            wavexport::EXPORT_MAX_SECONDS,
            mix,
            pat_idx,
        );
        self.wav_export = Some(job);
        self.dialog = Some(Dialog::WavExport);
        self.set_status(format!("Rendering pattern P{pat_idx:02X} WAV..."));
    }

    pub fn cancel_wav_export(&mut self) {
        if let Some(job) = self.wav_export.as_ref() {
            job.cancel();
            self.set_status("Cancelling WAV export...");
        }
    }

    /// Poll the background exporter once per UI frame. On completion it closes
    /// the progress modal and reports success, cancellation or an error.
    pub fn poll_wav_export(&mut self) {
        let Some(outcome) = self.wav_export.as_mut().and_then(|j| j.take_outcome()) else {
            return;
        };
        self.wav_export = None;
        if matches!(self.dialog, Some(Dialog::WavExport)) {
            self.dialog = None;
        }
        match outcome {
            WavExportOutcome::Completed(done) => {
                if let Some(parent) = done.path.parent() {
                    if !parent.as_os_str().is_empty() {
                        self.last_dir = parent.to_path_buf();
                    }
                }
                self.set_status(format!(
                    "Exported {} ({:.1}s)",
                    done.path.display(),
                    done.seconds
                ));
            }
            WavExportOutcome::Cancelled => {
                self.set_status("WAV export cancelled");
            }
            WavExportOutcome::Failed(e) => {
                self.dialog = Some(Dialog::Message {
                    title: "Export failed".into(),
                    lines: wrap_text(&e, 62),
                    error: true,
                });
            }
        }
    }

    /// Clear transient MIDI/key preview state before reconnecting devices.
    pub fn reset_midi_after_rescan(&mut self) {
        self.launchkey_connected = false;
        self.launchkey_shift = false;
        self.launchkey_led_cache = [0xFF; 16];
        self.launchkey_led_mode = 0xFF;
        self.midi_keys_down.clear();
        self.midi_sustained.clear();
        self.midi_sustain = false;
        self.midi_active_note = None;
        self.preview_active = false;
        self.sample_preview_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
        self.lock().stop_preview();
    }

    pub fn toggle_pause(&mut self) {
        let (previewing_note, resumable) = {
            let eng = self.lock();
            (
                eng.row_preview_active() && !eng.paused_preview_resumable(),
                eng.paused_preview_resumable(),
            )
        };
        if previewing_note {
            self.set_status("Previewing note - F8 stops");
            return;
        }
        let result = {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.toggle_pause()
        };
        match result {
            Some(true) => self.set_status("Paused - press Space to resume (or P / PAUSE)"),
            Some(false) => {
                if resumable {
                    self.pattern_preview_active = false;
                }
                self.set_status("Resumed")
            }
            None => self.set_status("Nothing is playing"),
        }
    }

    pub fn toggle_linear(&mut self) {
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let before = eng.module.clone();
        let new = !eng.module.linear();
        eng.module.set_linear(new);
        eng.module.modified = true;
        drop(eng);
        self.record_module_undo_labeled(before, "engine toggle");
        self.set_status(if new {
            "Engine: XM linear periods"
        } else {
            "Engine: ProTracker Amiga periods"
        });
    }

    pub fn open_audio_monitor(&mut self) {
        self.sync_audio_state();
        self.dialog = Some(Dialog::AudioMonitor);
        self.set_status(
            "Audio monitor: L limiter  Left/Right ceiling  M mstr -5%  R reset  D device",
        );
    }

    /// Bring `audio_ok` / `audio_label` in line with the audio owner (the
    /// stream may have failed or been rebuilt since the last look).
    pub fn sync_audio_state(&mut self) {
        self.audio_ok = self.audio.is_live();
        self.audio_label = self.audio.label();
    }

    /// Picker row for the device in use: 0 for the system default.
    fn audio_devices_row(devices: &[crate::audio::OutputDevice], device: Option<&str>) -> usize {
        device
            .and_then(|name| devices.iter().position(|d| d.name == name))
            .map_or(0, |idx| idx + 1)
    }

    pub fn open_audio_devices(&mut self) {
        let (devices, message) = match self.audio.devices() {
            Ok(devices) => (devices, String::new()),
            Err(e) => (Vec::new(), e),
        };
        let selected = Self::audio_devices_row(&devices, self.audio.device());
        self.dialog = Some(Dialog::AudioDevices(AudioDevicesState {
            devices,
            selected,
            scroll: 0,
            message,
        }));
        self.set_status("Audio output device: Up/Down  Enter use  R rescan  Esc back");
    }

    /// Ask the host for its devices again (devices plugged in since the
    /// picker opened); the highlighted device is kept when it still exists.
    pub fn audio_devices_rescan(&mut self) {
        let Some(Dialog::AudioDevices(st)) = self.dialog.as_mut() else {
            return;
        };
        let wanted = match st.selected {
            0 => None,
            idx => st.devices.get(idx - 1).map(|d| d.name.clone()),
        };
        match self.audio.devices() {
            Ok(devices) => {
                let selected = Self::audio_devices_row(&devices, wanted.as_deref());
                st.devices = devices;
                st.selected = selected;
                st.scroll = 0;
                st.message = format!("{} output device(s) found", st.devices.len() + 1);
            }
            Err(e) => {
                st.devices.clear();
                st.selected = 0;
                st.message = e;
            }
        }
    }

    /// Move the picker highlight, keeping it visible.
    pub fn audio_devices_move(&mut self, delta: i32) {
        if let Some(Dialog::AudioDevices(st)) = self.dialog.as_mut() {
            let last = st.devices.len() as i32;
            st.selected = (st.selected as i32 + delta).clamp(0, last) as usize;
            st.scroll = visible_scroll_offset(
                st.scroll,
                st.selected,
                st.devices.len() + 1,
                crate::ui::layout::AUDIO_DEVICES_VISIBLE,
            );
        }
    }

    /// Switch audio output to a picker row (0 = system default). Playback is
    /// not interrupted: the old stream only stops once the new one runs.
    pub fn audio_devices_use(&mut self, row: usize) {
        let name = match self.dialog.as_ref() {
            Some(Dialog::AudioDevices(st)) if row > 0 => match st.devices.get(row - 1) {
                Some(device) => Some(device.name.clone()),
                None => return,
            },
            Some(Dialog::AudioDevices(_)) => None,
            _ => return,
        };
        let shown = name
            .clone()
            .unwrap_or_else(|| "the system default".to_string());
        let result = self.audio.select_device(name.as_deref());
        self.sync_audio_state();
        if let Some(Dialog::AudioDevices(st)) = self.dialog.as_mut() {
            st.selected = row;
            match &result {
                Ok(label) => st.message = format!("Audio plays through {label}"),
                Err(e) => st.message = format!("Could not open {shown}: {e}"),
            }
        }
        if result.is_ok() {
            // Remember the choice for the next start.
            if let Some(path) = self.settings_path.clone() {
                crate::ui::settings::update(&path, |s| {
                    s.audio_device = name.clone();
                });
            }
        }
    }

    /// Largest record offset in either direction.
    pub const MIDI_RECORD_OFFSET_LIMIT: i32 = 500;

    /// Shift live-recorded notes by `delta_ms` more (positive = earlier).
    pub fn adjust_midi_record_offset(&mut self, delta_ms: i32) {
        let limit = Self::MIDI_RECORD_OFFSET_LIMIT;
        let next = (self.midi_record_offset_ms + delta_ms).clamp(-limit, limit);
        if next == self.midi_record_offset_ms {
            return;
        }
        self.midi_record_offset_ms = next;
        self.save_midi_record_offset();
        self.set_status(format!(
            "MIDI record offset {} ms (output latency is added automatically)",
            signed_ms(next)
        ));
    }

    pub fn reset_midi_record_offset(&mut self) {
        if self.midi_record_offset_ms == 0 {
            return;
        }
        self.midi_record_offset_ms = 0;
        self.save_midi_record_offset();
        self.set_status("MIDI record offset reset (output latency is still compensated)");
    }

    fn save_midi_record_offset(&self) {
        if let Some(path) = &self.settings_path {
            crate::ui::settings::update(path, |s| {
                s.midi_latency_ms = Some(self.midi_record_offset_ms);
            });
        }
    }

    /// Text for the Audio Monitor: the user's offset and the latency that is
    /// compensated on top of it.
    pub fn midi_record_offset_label(&self) -> String {
        let auto_ms = (self.midi_record_lead() * 1000.0).round() as i64
            - i64::from(self.midi_record_offset_ms);
        format!(
            "{} ms  (+{} ms auto)",
            signed_ms(self.midi_record_offset_ms),
            auto_ms
        )
    }

    /// Choose a fixed output buffer size (`None` = automatic) and apply it
    /// live; the choice is remembered in the settings file.
    pub fn audio_set_buffer(&mut self, frames: Option<u32>) {
        match self.audio.select_buffer(frames) {
            Ok(message) => {
                self.sync_audio_state();
                self.set_status(format!("Audio buffer: {message}"));
                if let Some(path) = self.settings_path.clone() {
                    crate::ui::settings::update(&path, |s| s.audio_buffer = frames);
                }
            }
            Err(e) => {
                self.sync_audio_state();
                self.set_status(format!("Audio buffer: {e}"));
            }
        }
    }

    /// Cycle AUTO -> 512 -> 1024 -> 2048 -> 4096 -> AUTO (Audio Monitor `B`).
    pub fn audio_cycle_buffer(&mut self) {
        let options = crate::audio::BUFFER_OPTIONS;
        let current = self.audio.buffer_preference();
        let idx = options.iter().position(|&o| o == current).unwrap_or(0);
        self.audio_set_buffer(options[(idx + 1) % options.len()]);
    }

    pub fn close_audio_devices(&mut self) {
        self.dialog = Some(Dialog::AudioMonitor);
        self.set_status(
            "Audio monitor: L limiter  Left/Right ceiling  M mstr -5%  R reset  D device",
        );
    }

    pub fn toggle_audio_limiter(&mut self) {
        let enabled = {
            let mut eng = self.lock();
            let next = !eng.limiter_enabled();
            eng.set_limiter_enabled(next);
            next
        };
        self.set_status(if enabled {
            "Limiter ON (transparent lookahead peak limiter)"
        } else {
            "Limiter OFF - output is hard-clamped and clipping is counted"
        });
    }

    pub fn set_audio_limiter_ceiling(&mut self, preset: usize) {
        let ceiling = crate::engine::LIMITER_CEILING_PRESETS
            [preset.min(crate::engine::LIMITER_CEILING_PRESETS.len() - 1)];
        let db = {
            let mut eng = self.lock();
            eng.set_limiter_ceiling(ceiling);
            eng.limiter_ceiling_db()
        };
        self.set_status(format!("Limiter ceiling {:.1} dBFS", db));
    }

    pub fn reset_audio_counters(&mut self) {
        self.lock().reset_audio_counters();
        self.set_status("Audio limiter/clip counters reset");
    }

    pub fn lower_master_five(&mut self) {
        let next = self.lock().master_volume.saturating_sub(5);
        self.set_master_volume(next);
    }
}

/// `+12`, `-5`, `0` style number for status texts.
fn signed_ms(ms: i32) -> String {
    if ms > 0 {
        format!("+{ms}")
    } else {
        ms.to_string()
    }
}
