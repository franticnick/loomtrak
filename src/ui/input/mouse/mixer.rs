//! Deck order matrix, mixer, channel bar and arranger mouse handling.

use super::*;

impl App {
    /// the pointer, if any.
    /// Resolve the deck ORDER lane-matrix cell `(order slot, channel)` under
    pub(crate) fn deck_order_cell_at(&self, x: i32, y: i32) -> Option<(usize, usize)> {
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

    /// left-click pattern-number increment on a channel cell.
    /// Deck ORDER lane matrix interaction: horizontal scrollbar drag/click and
    pub(crate) fn handle_deck_order_mouse(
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

    /// Returns true when the event was consumed by a fader drag or press.
    /// Sidebar mixer fader drag handling (master strip and channel bars).
    pub(crate) fn handle_mixer_mouse(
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

    pub(crate) fn apply_mixer_drag(&mut self, target: MixerTarget, x: i32) {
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

    /// active thumb drag.
    /// Returns true when the event was consumed by the scrollbar strip or an
    /// Shared horizontal channel-scrollbar interaction for Pattern and Arranger.
    pub(crate) fn handle_channel_bar_mouse(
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

    pub(crate) fn handle_arranger_mouse(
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
}
