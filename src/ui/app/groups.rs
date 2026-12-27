//! Generic Pattern-editor channel groups (non-destructive `.loomtrak` metadata).

use super::*;

impl App {
    /// Create a channel group covering the selected block's channel span (or
    /// the cursor channel when there is no selection).
    pub fn create_channel_group(&mut self) {
        let result = {
            let mut eng = self.lock();
            let channels = eng.module.channels.max(1);
            let (c0, c1) = if let Some(sel) = self.pattern_sel {
                let (_, _, a, b) = sel.bounds();
                (a.min(channels - 1), b.min(channels - 1))
            } else {
                let ch = self.cursor_channel.min(channels - 1);
                (ch, ch)
            };
            if let Some(other) = eng.module.channel_groups.iter().find(|g| {
                let end = g.start.saturating_add(g.count);
                c0 < end && c1 + 1 > g.start
            }) {
                Err(format!(
                    "Selection overlaps group '{}' - ungroup it first",
                    other.name
                ))
            } else if eng.module.channel_groups.len() >= MAX_CHANNEL_GROUPS {
                Err(format!(
                    "Channel group limit reached ({MAX_CHANNEL_GROUPS})"
                ))
            } else {
                let mut n = 1usize;
                let name = loop {
                    let candidate = format!("GROUP {n}");
                    if !eng
                        .module
                        .channel_groups
                        .iter()
                        .any(|g| g.name.eq_ignore_ascii_case(&candidate))
                    {
                        break candidate;
                    }
                    n += 1;
                };
                let before = eng.module.clone();
                let start = c0;
                let count = c1 - c0 + 1;
                eng.module.channel_groups.push(ChannelGroup {
                    name: name.clone(),
                    start,
                    count,
                    collapsed: false,
                });
                eng.module.sanitize_channel_groups();
                let idx = eng
                    .module
                    .channel_groups
                    .iter()
                    .position(|g| g.start == start && g.count == count && g.name == name)
                    .unwrap_or(0);
                eng.module.modified = true;
                Ok((before, idx, name, start, count))
            }
        };
        match result {
            Ok((before, idx, name, start, count)) => {
                self.record_module_undo_labeled(before, "group channels");
                self.clear_pattern_block();
                self.selected_group = Some(idx);
                self.ensure_cursor_visible();
                self.set_status(format!(
                    "Grouped CH{:02}-CH{:02} as '{}' (Enter fold, R rename, Del ungroup)",
                    start + 1,
                    start + count,
                    name
                ));
            }
            Err(msg) => self.set_status(msg),
        }
    }

    pub fn select_channel_group(&mut self, idx: usize) {
        let info = {
            let mut eng = self.lock();
            eng.module
                .channel_groups
                .get(idx)
                .map(|g| (g.name.clone(), g.start, g.count, g.collapsed))
                .map(|(name, start, count, collapsed)| {
                    let solo_status = if eng.transport_playing() {
                        let ch_count = eng.module.channels.min(MAX_CHANNELS);
                        let end = start.saturating_add(count).min(ch_count);
                        let start_c = start.min(ch_count);
                        if start_c < end {
                            let already_sole =
                                eng.solo.iter().take(ch_count).enumerate().all(|(i, &s)| {
                                    let in_group = (start_c..end).contains(&i);
                                    s == in_group
                                });
                            eng.clear_solo();
                            if already_sole {
                                Some(format!("Group '{}' - all channels playing", name))
                            } else {
                                for ch in start_c..end {
                                    eng.set_channel_solo(ch, true);
                                    eng.set_channel_mute(ch, false);
                                }
                                Some(format!(
                                    "Solo group '{}' CH{:02}-CH{:02} (click again for all channels)",
                                    name,
                                    start + 1,
                                    start + count
                                ))
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    (name, start, count, collapsed, solo_status)
                })
        };
        let Some((name, start, count, collapsed, solo_status)) = info else {
            self.selected_group = None;
            return;
        };
        self.selected_group = Some(idx);
        self.clear_pattern_block();
        self.set_status(solo_status.unwrap_or_else(|| {
            format!(
                "Group '{}' CH{:02}-CH{:02} ({}) - Enter fold/expand, R rename, Del ungroup",
                name,
                start + 1,
                start + count,
                if collapsed { "collapsed" } else { "expanded" }
            )
        }));
    }

    /// Shift+click on a channel-group title (banner or collapsed header):
    /// mute every member channel, or unmute them all if every member is
    /// already muted. Mirrors Shift+click on a channel header.
    pub fn toggle_channel_group_mute(&mut self, idx: usize) {
        let info = {
            let mut eng = self.lock();
            let Some(group) = eng.module.channel_groups.get(idx) else {
                return;
            };
            let (name, start, count) = (group.name.clone(), group.start, group.count);
            let ch_count = eng.module.channels.min(MAX_CHANNELS);
            let start_c = start.min(ch_count);
            let end = start.saturating_add(count).min(ch_count);
            if start_c >= end {
                return;
            }
            let all_muted = (start_c..end).all(|ch| eng.mute[ch]);
            let mute = !all_muted;
            for ch in start_c..end {
                eng.set_channel_mute(ch, mute);
            }
            (name, start, count, mute)
        };
        let (name, start, count, muted) = info;
        self.set_status(format!(
            "Group '{}' {} (CH{:02}-CH{:02})",
            name,
            if muted { "muted" } else { "unmuted" },
            start + 1,
            start + count
        ));
    }

    pub fn toggle_channel_group(&mut self, idx: usize) {
        let info = {
            let mut eng = self.lock();
            let Some(g) = eng.module.channel_groups.get_mut(idx) else {
                return;
            };
            g.collapsed = !g.collapsed;
            let g = &eng.module.channel_groups[idx];
            let visible = eng.module.visible_pattern_channels();
            (g.name.clone(), g.start, g.count, g.collapsed, visible)
        };
        let (name, start, count, collapsed, visible) = info;
        self.selected_group = Some(idx);
        if collapsed {
            if !visible.contains(&self.cursor_channel) {
                let next = visible
                    .iter()
                    .copied()
                    .find(|&c| c >= start + count)
                    .or_else(|| visible.last().copied());
                if let Some(ch) = next {
                    self.cursor_channel = ch;
                }
            }
            if let Some(sel) = self.pattern_sel {
                let (_, _, c0, c1) = sel.bounds();
                if c0 < start + count && c1 >= start {
                    self.clear_pattern_block();
                }
            }
        }
        self.ensure_toggled_group_visible(idx, !collapsed);
        self.set_status(format!(
            "Group '{}' {} (CH{:02}-CH{:02})",
            name,
            if collapsed { "collapsed" } else { "expanded" },
            start + 1,
            start + count
        ));
    }

    /// Keep a toggled group in view: a collapsed group's fold lane, or the
    /// first member channel lane of an expanded group (which owns no lane of
    /// its own). Then keep the cursor on a visible channel.
    fn ensure_toggled_group_visible(&mut self, idx: usize, expanded: bool) {
        let (scroll, moved_cursor) = {
            let eng = self.lock();
            let lanes = eng.module.pattern_lanes();
            let Some(group) = eng.module.channel_groups.get(idx) else {
                return;
            };
            let anchor = if expanded {
                lanes
                    .iter()
                    .position(|lane| matches!(lane, PatternLane::Channel(ch) if *ch == group.start))
            } else {
                lanes
                    .iter()
                    .position(|lane| *lane == PatternLane::Group(idx))
            };
            let Some(anchor) = anchor else {
                return;
            };
            let total = lanes.len().max(1);
            let visible_slots = crate::ui::layout::PAT_VISIBLE_CHANNELS;
            let max_scroll = total.saturating_sub(visible_slots);
            let mut s = self.scroll_channel.min(max_scroll);
            if anchor < s {
                s = anchor;
            } else if anchor >= s + visible_slots {
                s = (anchor + 1 - visible_slots).min(max_scroll);
            }
            // If the minimal shift scrolled the cursor just out of the window,
            // pull it to the nearest visible channel in the new window instead
            // of letting ensure_cursor_visible() undo the shift.
            let cursor_lane = lanes.iter().position(
                |lane| matches!(lane, PatternLane::Channel(ch) if *ch == self.cursor_channel),
            );
            let moved_cursor = cursor_lane.and_then(|lane_idx| {
                if (s..s + visible_slots).contains(&lane_idx) {
                    return None;
                }
                let window: Vec<usize> = lanes
                    .iter()
                    .skip(s)
                    .take(visible_slots)
                    .filter_map(|lane| match lane {
                        PatternLane::Channel(ch) => Some(*ch),
                        PatternLane::Group(_) => None,
                    })
                    .collect();
                if lane_idx < s {
                    window.first().copied()
                } else {
                    window.last().copied()
                }
            });
            (s, moved_cursor)
        };
        self.scroll_channel = scroll;
        if let Some(ch) = moved_cursor {
            self.cursor_channel = ch;
        }
        self.ensure_cursor_visible();
    }

    /// Collapse/expand the selected group header or the group containing the
    /// cursor channel.
    pub fn toggle_current_group(&mut self) {
        if let Some(idx) = self.selected_group {
            let valid = self.lock().module.channel_groups.get(idx).is_some();
            if valid {
                self.toggle_channel_group(idx);
                return;
            }
            self.selected_group = None;
        }
        let idx = self.lock().module.channel_group_at(self.cursor_channel);
        if let Some(idx) = idx {
            self.toggle_channel_group(idx);
        } else {
            self.set_status("No channel group at cursor");
        }
    }

    pub fn remove_channel_group(&mut self, idx: usize) {
        let result = {
            let mut eng = self.lock();
            if idx >= eng.module.channel_groups.len() {
                None
            } else {
                let before = eng.module.clone();
                let group = eng.module.channel_groups.remove(idx);
                eng.module.modified = true;
                Some((before, group))
            }
        };
        let Some((before, group)) = result else {
            self.selected_group = None;
            self.set_status("No channel group selected");
            return;
        };
        self.record_module_undo_labeled(before, "ungroup channels");
        self.selected_group = None;
        self.pattern_drag_active = false;
        self.pattern_drag_moved = false;
        self.ensure_cursor_visible();
        self.set_status(format!(
            "Ungrouped '{}' (CH{:02}-CH{:02} kept)",
            group.name,
            group.start + 1,
            group.start + group.count
        ));
    }

    pub fn remove_selected_group(&mut self) {
        if let Some(idx) = self.selected_group {
            self.remove_channel_group(idx);
        } else {
            self.set_status("No channel group selected");
        }
    }

    pub fn open_rename_group(&mut self) {
        let Some(idx) = self.selected_group else {
            self.set_status("No channel group selected");
            return;
        };
        let info = {
            let eng = self.lock();
            eng.module
                .channel_groups
                .get(idx)
                .map(|g| (g.name.clone(), g.start, g.start + g.count))
        };
        let Some((name, start, end)) = info else {
            self.selected_group = None;
            return;
        };
        self.dialog = Some(Dialog::Prompt {
            title: format!("Group name (CH{:02}-CH{:02})", start + 1, end),
            value: name,
            action: PromptAction::RenameGroup(idx),
            max_len: MAX_GROUP_NAME_CHARS,
            help: "Enter = accept   Esc = cancel".into(),
        });
    }
}
