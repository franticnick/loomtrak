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

    /// Extend the sidebar instrument range selection (Shift+click). Keeps the
    /// original anchor so repeated Shift-clicks adjust one endpoint.
    pub fn extend_instrument_selection(&mut self, idx: usize) {
        let idx = idx.min(MAX_INSTRUMENTS - 1);
        let anchor = self.instrument_sel.map(|(a, _)| a).unwrap_or(
            (self.selected_instrument.saturating_sub(1) as usize).min(MAX_INSTRUMENTS - 1),
        );
        self.selected_instrument_group = None;
        self.selected_group = None;
        self.instrument_sel = Some((anchor, idx));
        self.apply_instrument_selection((idx + 1) as u8);
        let (lo, hi) = if anchor <= idx {
            (anchor, idx)
        } else {
            (idx, anchor)
        };
        self.set_status(format!(
            "Instruments {:02X}-{:02X} selected - Ctrl+G groups (F3)",
            lo + 1,
            hi + 1
        ));
    }

    /// Create an instrument group covering the sidebar range selection (or the
    /// selected instrument when there is no range).
    pub fn create_instrument_group(&mut self) {
        let result = {
            let mut eng = self.lock();
            let total = eng.module.instruments.len().min(MAX_INSTRUMENTS).max(1);
            let (i0, i1) = if let Some((a, b)) = self.instrument_sel {
                let lo = a.min(b).min(total - 1);
                let hi = a.max(b).min(total - 1);
                (lo, hi)
            } else {
                let i = (self.selected_instrument.saturating_sub(1) as usize).min(total - 1);
                (i, i)
            };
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
