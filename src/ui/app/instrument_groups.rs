//! Generic INSTRUMENTS-sidebar groups (non-destructive `.loomtrak` metadata).

use super::*;

impl App {
    /// Lane index that the sidebar viewport should keep visible: the selected
    /// group header when one is selected, else the selected instrument's lane
    /// (or its group header if the group is collapsed).
    pub fn sidebar_instrument_focus_lane(&self, module: &Module) -> usize {
        let lanes = module.instrument_lanes();
        if let Some(gi) = self.selected_instrument_group {
            if let Some(pos) = lanes
                .iter()
                .position(|lane| matches!(lane, InstrumentLane::Group(g) if *g == gi))
            {
                return pos;
            }
        }
        let total = module.instruments.len().min(MAX_INSTRUMENTS).max(1);
        let sel = (self.selected_instrument.saturating_sub(1) as usize).min(total - 1);
        if let Some(pos) = lanes
            .iter()
            .position(|lane| matches!(lane, InstrumentLane::Instrument(i) if *i == sel))
        {
            return pos;
        }
        if let Some(gi) = module.instrument_group_at(sel) {
            if let Some(pos) = lanes
                .iter()
                .position(|lane| matches!(lane, InstrumentLane::Group(g) if *g == gi))
            {
                return pos;
            }
        }
        0
    }

    pub(super) fn ensure_instrument_scroll(&mut self) {
        let (total, focus) = {
            let eng = self.lock();
            let total = eng.module.instrument_lanes().len().max(1);
            let focus = self.sidebar_instrument_focus_lane(&eng.module);
            (total, focus)
        };
        self.side_instr_scroll = visible_scroll_offset(
            self.side_instr_scroll,
            focus,
            total,
            SIDEBAR_INSTRUMENTS_VISIBLE,
        );
    }

    /// Resolve the sidebar instrument selection (Shift range + Ctrl picks, or
    /// the focused instrument) to sorted 0-based slot indices.
    pub fn instrument_selection_within(&self, total: usize) -> Vec<usize> {
        let total = total.min(MAX_INSTRUMENTS);
        if total == 0 {
            return Vec::new();
        }
        let mut out: Vec<usize> = Vec::new();
        if let Some((a, b)) = self.instrument_sel {
            let lo = a.min(b).min(total - 1);
            let hi = a.max(b).min(total - 1);
            out.extend(lo..=hi);
        }
        for &i in &self.instrument_multi {
            if i < total && !out.contains(&i) {
                out.push(i);
            }
        }
        if out.is_empty() {
            out.push((self.selected_instrument.saturating_sub(1) as usize).min(total - 1));
        }
        out.sort_unstable();
        out
    }

    pub fn selected_instrument_indices(&self) -> Vec<usize> {
        let total = self.lock().module.instruments.len().min(MAX_INSTRUMENTS);
        self.instrument_selection_within(total)
    }

    /// Store a normalized selection set. Contiguous multi-selections become
    /// `instrument_sel` (so Ctrl+G can group them); discontiguous ones live in
    /// `instrument_multi`. `focus` is the newly clicked row (or a removed one,
    /// in which case the nearest remaining member becomes focused).
    fn set_instrument_selection_set(&mut self, set: &[usize], focus: usize, total: usize) {
        let mut sorted: Vec<usize> = set.iter().copied().filter(|&i| i < total).collect();
        sorted.sort_unstable();
        sorted.dedup();
        self.selected_instrument_group = None;
        self.selected_group = None;
        self.instrument_sel = None;
        self.instrument_multi.clear();
        if sorted.is_empty() {
            return;
        }
        if sorted.len() == 1 {
            self.apply_instrument_selection((sorted[0] + 1) as u8);
            return;
        }
        let lo = sorted[0];
        let hi = *sorted.last().unwrap();
        if hi - lo + 1 == sorted.len() {
            self.instrument_sel = Some((lo, hi));
        } else {
            self.instrument_multi = sorted.clone();
        }
        let focus = if sorted.contains(&focus) {
            focus
        } else {
            sorted
                .iter()
                .copied()
                .min_by_key(|&i| (i as isize - focus as isize).unsigned_abs())
                .unwrap_or(lo)
        };
        self.apply_instrument_selection((focus + 1) as u8);
    }

    /// Extend the sidebar instrument range selection (Shift+click). Keeps the
    /// original anchor so repeated Shift-clicks adjust one endpoint; replaces
    /// any Ctrl-picked rows.
    pub fn extend_instrument_selection(&mut self, idx: usize) {
        let total = self
            .lock()
            .module
            .instruments
            .len()
            .min(MAX_INSTRUMENTS)
            .max(1);
        let idx = idx.min(total - 1);
        let anchor = self
            .instrument_sel
            .map(|(a, _)| a)
            .unwrap_or(self.selected_instrument.saturating_sub(1) as usize)
            .min(total - 1);
        self.selected_instrument_group = None;
        self.selected_group = None;
        self.instrument_multi.clear();
        self.instrument_sel = Some((anchor, idx));
        self.apply_instrument_selection((idx + 1) as u8);
        let (lo, hi) = if anchor <= idx {
            (anchor, idx)
        } else {
            (idx, anchor)
        };
        self.set_status(format!(
            "Instruments {:02X}-{:02X} selected - Ctrl+G groups, Del removes (F3)",
            lo + 1,
            hi + 1
        ));
    }

    /// Ctrl+click an instrument row: toggle it in the multi-selection so any
    /// set of instruments can be cherry-picked (e.g. for Del/removal).
    pub fn toggle_instrument_pick(&mut self, idx: usize) {
        let total = self.lock().module.instruments.len().min(MAX_INSTRUMENTS);
        if total == 0 {
            return;
        }
        let idx = idx.min(total - 1);
        let mut set = self.instrument_selection_within(total);
        if set.contains(&idx) {
            if set.len() == 1 {
                self.set_instrument_selection_set(&set, idx, total);
                self.set_status(format!(
                    "Instrument {:02X} selected - Ctrl-click other rows to multi-select",
                    idx + 1
                ));
                return;
            }
            set.retain(|&i| i != idx);
        } else {
            set.push(idx);
        }
        set.sort_unstable();
        self.set_instrument_selection_set(&set, idx, total);
        if set.len() >= 2 {
            self.set_status(format!(
                "{} instruments selected - Ctrl-click toggles, Del removes",
                set.len()
            ));
        } else {
            self.set_status(format!(
                "Instrument {:02X} selected - Ctrl-click adds more",
                set[0] + 1
            ));
        }
    }

    /// Create an instrument group covering the contiguous sidebar selection
    /// (or the selected instrument when nothing is multi-selected).
    pub fn create_instrument_group(&mut self) {
        let total = self
            .lock()
            .module
            .instruments
            .len()
            .min(MAX_INSTRUMENTS)
            .max(1);
        let selection = self.instrument_selection_within(total);
        let i0 = selection[0];
        let i1 = *selection.last().unwrap();
        if selection.len() > 1 && i1 - i0 + 1 != selection.len() {
            self.set_status("Instrument group needs a contiguous selection - Shift-click a range");
            return;
        }
        let result = {
            let mut eng = self.lock();
            if let Some(other) = eng.module.instrument_groups.iter().find(|g| {
                let end = g.start.saturating_add(g.count);
                i0 < end && i1 + 1 > g.start
            }) {
                Err(format!(
                    "Selection overlaps group '{}' - ungroup it first",
                    other.name
                ))
            } else if eng.module.instrument_groups.len() >= MAX_INSTRUMENT_GROUPS {
                Err(format!(
                    "Instrument group limit reached ({MAX_INSTRUMENT_GROUPS})"
                ))
            } else {
                let mut n = 1usize;
                let name = loop {
                    let candidate = format!("GROUP {n}");
                    if !eng
                        .module
                        .instrument_groups
                        .iter()
                        .any(|g| g.name.eq_ignore_ascii_case(&candidate))
                    {
                        break candidate;
                    }
                    n += 1;
                };
                let before = eng.module.clone();
                let start = i0;
                let count = i1 - i0 + 1;
                eng.module.instrument_groups.push(InstrumentGroup {
                    name: name.clone(),
                    start,
                    count,
                    collapsed: false,
                });
                eng.module.sanitize_instrument_groups();
                let idx = eng
                    .module
                    .instrument_groups
                    .iter()
                    .position(|g| g.start == start && g.count == count && g.name == name)
                    .unwrap_or(0);
                eng.module.modified = true;
                Ok((before, idx, name, start, count))
            }
        };
        match result {
            Ok((before, idx, name, start, count)) => {
                self.record_module_undo_labeled(before, "group instruments");
                self.instrument_sel = None;
                self.instrument_multi.clear();
                self.selected_instrument_group = Some(idx);
                self.ensure_instrument_scroll();
                self.set_status(format!(
                    "Grouped I{:02X}-I{:02X} as '{}' (Enter fold, R rename, Del ungroup)",
                    start + 1,
                    start + count,
                    name
                ));
            }
            Err(msg) => self.set_status(msg),
        }
    }

    /// Click a sidebar instrument-group header: single click selects it; a
    /// second click within 400 ms opens the rename prompt directly from the
    /// INSTRUMENTS list (works from every screen, no F3 switch required).
    pub fn click_instrument_group_header(&mut self, idx: usize) {
        let now = Instant::now();
        let double = self
            .last_instrument_group_click
            .take()
            .is_some_and(|(gi, t)| {
                gi == idx && now.duration_since(t) <= Duration::from_millis(400)
            });
        if double {
            self.select_instrument_group(idx);
            self.open_rename_instrument_group();
            return;
        }
        self.last_instrument_group_click = Some((idx, now));
        self.select_instrument_group(idx);
    }

    pub fn select_instrument_group(&mut self, idx: usize) {
        let info = {
            let eng = self.lock();
            eng.module
                .instrument_groups
                .get(idx)
                .map(|g| (g.name.clone(), g.start, g.count, g.collapsed))
        };
        let Some((name, start, count, collapsed)) = info else {
            self.selected_instrument_group = None;
            return;
        };
        self.selected_instrument_group = Some(idx);
        self.instrument_sel = None;
        self.instrument_multi.clear();
        self.selected_group = None;
        self.ensure_instrument_scroll();
        let keys = if self.screen == Screen::Instrument {
            "dbl-click/R rename, Enter fold, Del ungroup"
        } else {
            "dbl-click rename; arrow folds; F3 for keys"
        };
        self.set_status(format!(
            "Group '{}' I{:02X}-I{:02X} ({}): {}",
            name,
            start + 1,
            start + count,
            if collapsed { "collapsed" } else { "expanded" },
            keys
        ));
    }

    pub fn toggle_instrument_group(&mut self, idx: usize) {
        let info = {
            let mut eng = self.lock();
            let Some(g) = eng.module.instrument_groups.get_mut(idx) else {
                return;
            };
            g.collapsed = !g.collapsed;
            let g = &eng.module.instrument_groups[idx];
            (g.name.clone(), g.start, g.count, g.collapsed)
        };
        let (name, start, count, collapsed) = info;
        self.instrument_sel = None;
        self.instrument_multi.clear();
        self.ensure_instrument_scroll();
        self.set_status(format!(
            "Group '{}' {} (I{:02X}-I{:02X})",
            name,
            if collapsed { "collapsed" } else { "expanded" },
            start + 1,
            start + count
        ));
    }

    /// Collapse/expand the selected instrument group or the group containing
    /// the selected instrument.
    pub fn toggle_current_instrument_group(&mut self) {
        if let Some(idx) = self.selected_instrument_group {
            let valid = self.lock().module.instrument_groups.get(idx).is_some();
            if valid {
                self.toggle_instrument_group(idx);
                return;
            }
            self.selected_instrument_group = None;
        }
        let idx = self
            .lock()
            .module
            .instrument_group_at(self.selected_instrument.saturating_sub(1) as usize);
        if let Some(idx) = idx {
            self.toggle_instrument_group(idx);
        } else {
            self.set_status("No instrument group at selected instrument");
        }
    }

    pub fn remove_instrument_group(&mut self, idx: usize) {
        let result = {
            let mut eng = self.lock();
            if idx >= eng.module.instrument_groups.len() {
                None
            } else {
                let before = eng.module.clone();
                let group = eng.module.instrument_groups.remove(idx);
                eng.module.modified = true;
                Some((before, group))
            }
        };
        let Some((before, group)) = result else {
            self.selected_instrument_group = None;
            self.set_status("No instrument group selected");
            return;
        };
        self.record_module_undo_labeled(before, "ungroup instruments");
        self.selected_instrument_group = None;
        self.instrument_sel = None;
        self.instrument_multi.clear();
        self.ensure_instrument_scroll();
        self.set_status(format!(
            "Ungrouped '{}' (I{:02X}-I{:02X} kept)",
            group.name,
            group.start + 1,
            group.start + group.count
        ));
    }

    pub fn remove_selected_instrument_group(&mut self) {
        if let Some(idx) = self.selected_instrument_group {
            self.remove_instrument_group(idx);
        } else {
            self.set_status("No instrument group selected");
        }
    }

    pub fn open_rename_instrument_group(&mut self) {
        let Some(idx) = self.selected_instrument_group else {
            self.set_status("No instrument group selected");
            return;
        };
        let info = {
            let eng = self.lock();
            eng.module
                .instrument_groups
                .get(idx)
                .map(|g| (g.name.clone(), g.start, g.start + g.count))
        };
        let Some((name, start, end)) = info else {
            self.selected_instrument_group = None;
            return;
        };
        self.dialog = Some(Dialog::Prompt {
            title: format!("Instrument group name (I{:02X}-I{:02X})", start + 1, end),
            value: name,
            action: PromptAction::RenameInstrumentGroup(idx),
            max_len: MAX_GROUP_NAME_CHARS,
            help: "Enter = accept   Esc = cancel".into(),
        });
    }

    fn instrument_slot_label(module: &Module, slot: usize) -> String {
        let name = module
            .instruments
            .get(slot)
            .map(|ins| {
                if !ins.name.is_empty() {
                    ins.name.clone()
                } else if let Some(s) = ins.samples.iter().find(|s| !s.name.is_empty()) {
                    s.name.clone()
                } else if ins.has_samples() {
                    "(unnamed)".to_string()
                } else {
                    "--".to_string()
                }
            })
            .unwrap_or_else(|| "--".to_string());
        let short: String = name.chars().take(18).collect();
        format!("I{:02X} '{}'", slot + 1, short)
    }

    /// Begin a pending instrument-row drag from `idx` at pointer `(x, y)`.
    pub(crate) fn begin_instrument_drag(&mut self, idx: usize, x: i32, y: i32) {
        let draggable = {
            let eng = self.lock();
            eng.module
                .instruments
                .get(idx)
                .is_some_and(|ins| !ins.is_unused_slot())
        };
        if !draggable {
            return;
        }
        self.instrument_drag = Some(InstrumentDrag {
            from: idx,
            start_x: x,
            start_y: y,
            active: false,
            target: None,
        });
    }

    /// Sidebar lane under pointer `(x, y)` and its top y coordinate (matches
    /// rendering geometry). Used for right-click instrument renaming.
    pub(crate) fn sidebar_instrument_lane_at(
        &self,
        x: i32,
        y: i32,
    ) -> Option<(InstrumentLane, i32)> {
        let ox = SIDEBAR_X + 2;
        let oy = SIDEBAR_INSTRUMENTS_Y;
        let ow = SIDEBAR_W - 4;
        let ly = oy + 12;
        let rh = SIDEBAR_INSTRUMENTS_ROW_H;
        let row_x = ox + 2;
        let row_w = ow - 14;
        let (lanes, scroll, visible) = self.sidebar_instrument_view();
        if x < row_x || x >= row_x + row_w {
            return None;
        }
        let list_bottom = ly + visible as i32 * rh;
        if y < ly || y >= list_bottom {
            return None;
        }
        let row = ((y - ly) / rh) as usize;
        if row >= visible {
            return None;
        }
        let lane = *lanes.get(scroll + row)?;
        Some((lane, ly + row as i32 * rh))
    }

    /// Visible sidebar instrument lanes and scroll offset (matches rendering).
    fn sidebar_instrument_view(&self) -> (Vec<InstrumentLane>, usize, usize) {
        let eng = self.lock();
        let module = &eng.module;
        let lanes = module.instrument_lanes();
        let total_instruments = module.instruments.len().min(MAX_INSTRUMENTS).max(1);
        let visible = SIDEBAR_INSTRUMENTS_VISIBLE;
        let scroll = if !module.instrument_groups.is_empty() {
            let focus = self.sidebar_instrument_focus_lane(module);
            visible_scroll_offset(self.side_instr_scroll, focus, lanes.len().max(1), visible)
        } else {
            self.side_instr_scroll
                .min(total_instruments.saturating_sub(visible))
        };
        (lanes, scroll, visible)
    }

    /// Resolve the drop target under pointer `(x, y)`, or `None` when outside
    /// the instrument list rows.
    fn sidebar_drop_target_at(&self, x: i32, y: i32) -> Option<InstrumentDropTarget> {
        let ox = SIDEBAR_X + 2;
        let oy = SIDEBAR_INSTRUMENTS_Y;
        let ow = SIDEBAR_W - 4;
        let ly = oy + 12;
        let rh = SIDEBAR_INSTRUMENTS_ROW_H;
        let row_x = ox + 2;
        let row_w = ow - 14;
        let (lanes, scroll, visible) = self.sidebar_instrument_view();
        if x < row_x || x >= row_x + row_w {
            return None;
        }
        let list_bottom = ly + visible as i32 * rh;
        if y < ly || y >= list_bottom {
            return None;
        }
        let row = ((y - ly) / rh) as usize;
        if row >= visible {
            return None;
        }
        let lane_idx = scroll + row;
        let lane = *lanes.get(lane_idx)?;
        let row_top = ly + row as i32 * rh;
        let eng = self.lock();
        let module = &eng.module;
        let total = module.instruments.len().min(MAX_INSTRUMENTS);
        match lane {
            InstrumentLane::Instrument(idx) => {
                let lower = y >= row_top + rh / 2;
                Some(InstrumentDropTarget {
                    insert_before: if lower { idx + 1 } else { idx }.min(total),
                    group: module.instrument_group_at(idx),
                    lane: lane_idx,
                    line_y: if lower { row_top + rh } else { row_top },
                })
            }
            InstrumentLane::Group(gi) => {
                let group = module.instrument_groups.get(gi)?;
                let line_y = if group.collapsed {
                    row_top + rh
                } else {
                    (row_top + (1 + group.count as i32) * rh).min(list_bottom)
                };
                Some(InstrumentDropTarget {
                    insert_before: group.start.saturating_add(group.count).min(total),
                    group: Some(gi),
                    lane: lane_idx,
                    line_y,
                })
            }
        }
    }

    fn set_instrument_drag_status(&mut self, drag: InstrumentDrag) {
        let (label, group_name) = {
            let eng = self.lock();
            let label = Self::instrument_slot_label(&eng.module, drag.from);
            let group_name = drag.target.and_then(|t| {
                t.group
                    .and_then(|gi| eng.module.instrument_groups.get(gi))
                    .map(|g| g.name.clone())
            });
            (label, group_name)
        };
        let msg = match drag.target {
            None => format!("Moving {label} - drop on a group or row (Esc cancels)"),
            Some(_) if group_name.is_some() => format!(
                "Moving {label} -> group '{}' (drop to place, Esc cancels)",
                group_name.unwrap_or_default()
            ),
            Some(_) => format!("Moving {label} -> ungrouped (drop to place, Esc cancels)"),
        };
        self.set_status(msg);
    }

    /// Handle mouse input while an instrument drag is pending/active.
    /// Returns true when the event was consumed by the drag.
    pub(crate) fn handle_instrument_drag_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        _released: bool,
    ) -> bool {
        let Some(mut drag) = self.instrument_drag else {
            return false;
        };
        if clicked {
            // Missed release edge: cancel the stale drag and let the click proceed.
            self.instrument_drag = None;
            return false;
        }
        if down {
            if !drag.active && ((x - drag.start_x).abs() >= 4 || (y - drag.start_y).abs() >= 4) {
                drag.active = true;
                self.stop_preview_if_active();
            }
            if drag.active {
                let target = self.sidebar_drop_target_at(x, y);
                let changed = target != drag.target;
                drag.target = target;
                self.instrument_drag = Some(drag);
                if changed {
                    self.set_instrument_drag_status(drag);
                }
            } else {
                self.instrument_drag = Some(drag);
            }
            return true;
        }
        if drag.active {
            let target = self.sidebar_drop_target_at(x, y);
            self.instrument_drag = None;
            self.apply_instrument_drop(drag.from, target);
            return true;
        }
        self.instrument_drag = None;
        false
    }

    /// Commit a sidebar drop: move the instrument to the drop boundary and
    /// group, remapping pattern/GRID references and recording one undo step.
    fn apply_instrument_drop(&mut self, from: usize, target: Option<InstrumentDropTarget>) {
        let Some(target) = target else {
            self.set_status("Instrument move cancelled");
            return;
        };
        let (before, from_label, target_name) = {
            let eng = self.lock();
            let from_label = Self::instrument_slot_label(&eng.module, from);
            let target_name = target
                .group
                .and_then(|gi| eng.module.instrument_groups.get(gi))
                .map(|g| g.name.clone());
            (eng.module.clone(), from_label, target_name)
        };
        self.stop_preview_if_active();
        let res = {
            let mut eng = self.lock();
            let res = eng
                .module
                .move_instrument_slot(from, target.insert_before, target.group);
            if res.as_ref().is_ok_and(|mv| mv.changed) {
                // Slot numbers changed and pattern/GRID references were
                // remapped; stop transport so live channels do not keep old
                // slot numbers.
                eng.stop();
            }
            res
        };
        match res {
            Ok(mv) if mv.changed => {
                self.clear_live_record_state();
                self.preview_active = false;
                self.sample_preview_active = false;
                self.pattern_preview_active = false;
                self.preview_note = None;
                self.midi_preview_owned = false;
                self.record_module_undo_labeled(before, "move instrument");
                let map = &mv.slot_map;
                let map_num = |n: u8| -> u8 {
                    let idx = n as usize;
                    if idx > 0 && idx < map.len() {
                        map[idx]
                    } else {
                        n
                    }
                };
                self.selected_instrument =
                    map_num(self.selected_instrument).clamp(1, MAX_INSTRUMENTS as u8);
                if let Some(paint) = self.grid_paint {
                    self.grid_paint = Some(map_num(paint));
                }
                self.selected_instrument_group = None;
                self.instrument_sel = None;
                self.instrument_multi.clear();
                self.last_instrument_click = None;
                self.last_instrument_group_click = None;
                self.grid_palette_popup = None;
                self.grid_note_picker = None;
                self.ensure_instrument_scroll();
                let dest = match target_name {
                    Some(name) => format!(" in group '{}'", name),
                    None => " (ungrouped)".to_string(),
                };
                self.set_status(format!(
                    "Moved {} to I{:02X}{}",
                    from_label,
                    mv.new_slot + 1,
                    dest
                ));
            }
            Ok(_) => self.set_status("Instrument is already in that position/group"),
            Err(msg) => self.set_status(msg),
        }
    }

    /// Step the selected instrument to the previous/next *visible* sidebar
    /// instrument, wrapping around (skips members of collapsed groups).
    pub fn step_instrument(&mut self, delta: isize) {
        let visible = self.lock().module.visible_instruments();
        if visible.is_empty() {
            self.set_status("All instruments are collapsed - expand a group header to browse");
            return;
        }
        let cur = (self.selected_instrument.saturating_sub(1) as usize).min(MAX_INSTRUMENTS - 1);
        let next = if let Some(pos) = visible.iter().position(|&i| i == cur) {
            let n = (pos as isize + delta).rem_euclid(visible.len() as isize) as usize;
            visible[n]
        } else if delta >= 0 {
            visible
                .iter()
                .copied()
                .find(|&i| i > cur)
                .unwrap_or(visible[0])
        } else {
            visible
                .iter()
                .rev()
                .copied()
                .find(|&i| i < cur)
                .unwrap_or(*visible.last().unwrap())
        };
        self.select_instrument((next + 1) as u8);
    }
}
