//! Pattern editor mouse selection, dragging, and audition handlers.

use super::*;

impl App {
    pub fn in_pattern_grid(&self, x: i32, y: i32) -> bool {
        self.screen == Screen::Pattern
            && self.dialog.is_none()
            && y >= PAT_ROWS_Y
            && y < PAT_ROWS_Y + PAT_ROW_H * PAT_VISIBLE_ROWS as i32
            && x >= PAT_GUTTER
            && x < PAT_GUTTER + PAT_CELL_W * PAT_VISIBLE_CHANNELS as i32
    }

    pub(super) fn update_pattern_drag_selection(&mut self, row: usize, ch: usize) {
        if let Some(sel) = self.pattern_sel.as_mut() {
            if sel.row != row || sel.ch != ch {
                sel.row = row;
                sel.ch = ch;
            }
            if sel.row != sel.anchor_row || sel.ch != sel.anchor_ch {
                self.pattern_drag_moved = true;
            }
        }
        self.cursor_row = row;
        self.cursor_channel = ch;
        self.ensure_cursor_visible();
    }

    pub(super) fn handle_pattern_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
        shift: bool,
    ) {
        let (rows, channels, pat_idx, lanes) = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            let pat_idx = self.current_pattern_index(&eng.module);
            (
                eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64),
                eng.module.channels,
                pat_idx,
                eng.module.pattern_lanes(),
            )
        };
        // While a block drag is active, pointer events belong to the drag
        // (including auto-scroll over the header/toolbar/channel strips).
        if !self.pattern_drag_active {
            // Channel header row.
            if click_in(
                x,
                y,
                PAT_GUTTER,
                PAT_HEADER_Y,
                PAT_CELL_W * PAT_VISIBLE_CHANNELS as i32,
                PAT_HEADER_H,
            ) {
                if clicked {
                    let slot = ((x - PAT_GUTTER) / PAT_CELL_W) as usize;
                    if let Some(PatternLane::Channel(ch)) =
                        lanes.get(self.scroll_channel + slot).copied()
                    {
                        if ch < channels {
                            let slot_x = PAT_GUTTER + slot as i32 * PAT_CELL_W;
                            let grid_jump = {
                                let eng = self.lock();
                                (slot_x + 37..slot_x + 55)
                                    .contains(&x)
                                    .then(|| {
                                        crate::ui::render::pattern_channel_grid_badge(
                                            &eng.module,
                                            ch,
                                        )
                                        .map(|(gidx, _)| gidx)
                                    })
                                    .flatten()
                            };
                            if let Some(gidx) = grid_jump {
                                self.execute_action(Action::GridOpenAt(gidx));
                                return;
                            }
                            self.selected_group = None;
                            self.cursor_channel = ch;
                            self.ensure_cursor_visible();
                            if shift {
                                self.execute_action(Action::ChannelMute(ch));
                            } else {
                                let last_row = rows.saturating_sub(1);
                                self.pattern_sel = Some(PatternSelection {
                                    anchor_row: 0,
                                    anchor_ch: ch,
                                    row: last_row,
                                    ch,
                                });
                                self.pattern_drag_active = false;
                                self.pattern_drag_moved = false;
                                self.pattern_row_drag = false;
                                let solo_status = {
                                    let mut eng = self.lock();
                                    if eng.transport_playing() {
                                        let ch_count = eng.module.channels.min(MAX_CHANNELS);
                                        let already_sole = eng.solo[ch]
                                            && eng
                                                .solo
                                                .iter()
                                                .take(ch_count)
                                                .enumerate()
                                                .all(|(i, &s)| i == ch || !s);
                                        eng.clear_solo();
                                        if already_sole {
                                            Some(format!(
                                                "Selected CH{:02} - all channels playing",
                                                ch + 1
                                            ))
                                        } else {
                                            eng.set_channel_solo(ch, true);
                                            eng.set_channel_mute(ch, false);
                                            Some(format!(
                                                "Solo CH{:02} (click again for all channels)",
                                                ch + 1
                                            ))
                                        }
                                    } else {
                                        None
                                    }
                                };
                                self.set_status(solo_status.unwrap_or_else(|| {
                                    format!(
                                        "Selected track CH{:02} ({} rows) - Ctrl+C copy",
                                        ch + 1,
                                        rows
                                    )
                                }));
                            }
                        }
                    }
                }
                return;
            }
            if self.handle_channel_bar_mouse(x, y, down, clicked, released, channels) {
                return;
            }
        }

        if clicked {
            // Row-number gutter: click or drag the hexadecimal row labels to
            // select whole lines across every channel.
            let in_row_gutter = (0..PAT_GUTTER).contains(&x)
                && y >= PAT_ROWS_Y
                && y < PAT_ROWS_Y + PAT_ROW_H * PAT_VISIBLE_ROWS as i32;
            if in_row_gutter {
                if let Some(row) = pattern_grid_row_at(
                    self.pattern_view_top_row(),
                    self.pattern_scroll_offset(),
                    rows,
                    y,
                ) {
                    self.selected_group = None;
                    let anchor_row = if shift {
                        self.pattern_sel.map(|s| s.anchor_row).unwrap_or(row)
                    } else {
                        row
                    };
                    self.cursor_row = row;
                    self.retarget_paused_resume_row(row);
                    self.pattern_sel = Some(PatternSelection {
                        anchor_row,
                        anchor_ch: 0,
                        row,
                        ch: channels.saturating_sub(1),
                    });
                    self.pattern_drag_active = true;
                    self.pattern_drag_moved = anchor_row != row;
                    self.pattern_row_drag = true;
                    self.ensure_cursor_visible();
                }
                let _ = pat_idx;
                return;
            }
            if let Some((row, ch, col)) = pattern_grid_cell(
                self.pattern_view_top_row(),
                self.pattern_scroll_offset(),
                &lanes,
                self.scroll_channel,
                rows,
                channels,
                x,
                y,
            ) {
                self.selected_group = None;
                let (anchor_row, anchor_ch, extend) = if shift {
                    if let Some(sel) = self.pattern_sel {
                        (sel.anchor_row, sel.anchor_ch, true)
                    } else {
                        (row, ch, false)
                    }
                } else {
                    (row, ch, false)
                };
                self.cursor_channel = ch;
                self.cursor_row = row;
                self.cursor_pos = match col {
                    0..=2 => 0,
                    3 => 1,
                    4 => 2,
                    5 => 3,
                    6 => 4,
                    7 => 5,
                    8 => 6,
                    _ => 7,
                };
                self.pattern_sel = Some(PatternSelection {
                    anchor_row,
                    anchor_ch,
                    row,
                    ch,
                });
                self.pattern_drag_active = true;
                self.pattern_drag_moved = extend && (anchor_row != row || anchor_ch != ch);
                self.pattern_row_drag = false;
                self.ensure_cursor_visible();
                // Plain clicks audition the clicked cell through the engine
                // pipeline (volume column, effects, envelopes/auto-vibrato).
                // Only when transport is stopped/paused; preview_pattern_cell
                // never interrupts active playback.
                if !shift {
                    self.preview_pattern_cell(pat_idx, row, ch);
                }
            } else if self.pattern_drag_active {
                self.pattern_drag_active = false;
                self.pattern_drag_moved = false;
                self.pattern_row_drag = false;
            }
            let _ = pat_idx;
            return;
        }

        if self.pattern_drag_active {
            if self.pattern_row_drag {
                if down && (0..MAIN_W).contains(&x) {
                    let grid_top = PAT_ROWS_Y;
                    let grid_bottom = PAT_ROWS_Y + PAT_ROW_H * PAT_VISIBLE_ROWS as i32;
                    let mut row = pattern_grid_row_at(
                        self.pattern_view_top_row(),
                        self.pattern_scroll_offset(),
                        rows,
                        y,
                    );
                    if row.is_none() {
                        // Dragging above/below the grid auto-scrolls and pins
                        // the selection to the visible edge row.
                        if y < grid_top {
                            if self.scroll_row > 0 {
                                self.scroll_row -= 1;
                            }
                            row = Some(self.scroll_row.min(rows.saturating_sub(1)));
                        } else if y >= grid_bottom {
                            let max_scroll = rows.saturating_sub(PAT_VISIBLE_ROWS);
                            if self.scroll_row < max_scroll {
                                self.scroll_row += 1;
                            }
                            row = Some(
                                (self.scroll_row + PAT_VISIBLE_ROWS - 1)
                                    .min(rows.saturating_sub(1)),
                            );
                        }
                    }
                    if let Some(row) = row {
                        let mut moved = false;
                        if let Some(sel) = self.pattern_sel.as_mut() {
                            if sel.row != row {
                                sel.row = row;
                                moved = true;
                            }
                            sel.anchor_ch = 0;
                            sel.ch = channels.saturating_sub(1);
                        }
                        if moved {
                            self.pattern_drag_moved = true;
                        }
                        self.cursor_row = row;
                        self.ensure_cursor_visible();
                    }
                }
                if released {
                    if let Some(sel) = self.pattern_sel {
                        let (r0, r1, _, _) = sel.bounds();
                        if r0 == r1 {
                            self.set_status(format!(
                                "Selected row {:02X} (all channels) - Loop? + F5 previews",
                                r0
                            ));
                        } else {
                            self.set_status(format!(
                                "Selected rows {:02X}-{:02X} ({} lines, all channels) - Loop? + F5 previews",
                                r0,
                                r1,
                                r1 - r0 + 1
                            ));
                        }
                    }
                    self.pattern_drag_active = false;
                    self.pattern_drag_moved = false;
                    self.pattern_row_drag = false;
                }
                return;
            }
            if down {
                if let Some((row, ch, _col)) = pattern_grid_cell(
                    self.pattern_view_top_row(),
                    self.pattern_scroll_offset(),
                    &lanes,
                    self.scroll_channel,
                    rows,
                    channels,
                    x,
                    y,
                ) {
                    self.update_pattern_drag_selection(row, ch);
                } else if (0..MAIN_W).contains(&x) {
                    // Dragging above/below the visible rows auto-scrolls the
                    // pattern and extends the selection to the edge row.
                    let grid_top = PAT_ROWS_Y;
                    let grid_bottom = PAT_ROWS_Y + PAT_ROW_H * PAT_VISIBLE_ROWS as i32;
                    let mut scrolled = false;
                    if y < grid_top && self.scroll_row > 0 {
                        self.scroll_row -= 1;
                        scrolled = true;
                    } else if y >= grid_bottom {
                        let max_scroll = rows.saturating_sub(PAT_VISIBLE_ROWS);
                        if self.scroll_row < max_scroll {
                            self.scroll_row += 1;
                            scrolled = true;
                        }
                    }
                    if scrolled || y < grid_top || y >= grid_bottom {
                        let row = if y < grid_top {
                            self.scroll_row.min(rows.saturating_sub(1))
                        } else if y >= grid_bottom {
                            (self.scroll_row + PAT_VISIBLE_ROWS - 1).min(rows.saturating_sub(1))
                        } else {
                            (self.scroll_row + ((y - grid_top) / PAT_ROW_H) as usize)
                                .min(rows.saturating_sub(1))
                        };
                        let rel_x =
                            (x - PAT_GUTTER).clamp(0, PAT_CELL_W * PAT_VISIBLE_CHANNELS as i32 - 1);
                        let slot = (rel_x / PAT_CELL_W) as usize;
                        if let Some(PatternLane::Channel(ch)) =
                            lanes.get(self.scroll_channel + slot).copied()
                        {
                            let ch = ch.min(channels.saturating_sub(1));
                            self.update_pattern_drag_selection(row, ch);
                        }
                    }
                }
            }
            if released {
                if self.pattern_drag_moved {
                    if let Some(sel) = self.pattern_sel {
                        let (r0, r1, c0, c1) = sel.bounds();
                        self.set_status(format!(
                            "Selected {}x{} block (Ctrl+C copy, Ctrl+X cut)",
                            r1 - r0 + 1,
                            c1 - c0 + 1
                        ));
                    }
                } else {
                    self.clear_pattern_block();
                }
                self.pattern_drag_active = false;
                self.pattern_drag_moved = false;
                self.pattern_row_drag = false;
            }
        }
    }
}
