//! `impl App` methods extracted from the monolithic app module.

use std::collections::{HashMap, HashSet};

use super::*;

impl App {
    pub(super) fn push_undo_entry(&mut self, label: &'static str, kind: UndoKind) {
        self.undo.push(UndoEntry { label, kind });
        self.redo.clear();
        self.trim_undo_history();
    }

    pub(super) fn trim_undo_history(&mut self) {
        while self.undo.len() > Self::UNDO_MAX_ENTRIES {
            self.undo.remove(0);
        }
        while self.redo.len() > Self::UNDO_MAX_ENTRIES {
            self.redo.remove(0);
        }
        // Sample PCM is shared between snapshots and with the live module, so
        // the byte budget counts each buffer once and only while the history
        // stacks are its sole owners. Shared buffers are charged to the newest
        // entry that references them: entries are dropped oldest-first, so the
        // running total stays exact as entries are removed.
        let (mut undo_costs, mut redo_costs) = Self::history_costs(&self.undo, &self.redo);
        let mut total: usize = undo_costs.iter().sum::<usize>() + redo_costs.iter().sum::<usize>();
        while total > Self::UNDO_MAX_BYTES && (self.undo.len() > 1 || self.redo.len() > 1) {
            if self.undo.len() > 1 {
                self.undo.remove(0);
                total = total.saturating_sub(undo_costs.remove(0));
            } else {
                self.redo.remove(0);
                total = total.saturating_sub(redo_costs.remove(0));
            }
        }
    }

    /// Per-entry memory cost aligned with `undo` and `redo`: an entry's private
    /// heap plus the sample buffers that would be freed when the history drops
    /// it (buffers no live module still references).
    fn history_costs(undo: &[UndoEntry], redo: &[UndoEntry]) -> (Vec<usize>, Vec<usize>) {
        let mut refs: HashMap<usize, usize> = HashMap::new();
        for entry in undo.iter().chain(redo) {
            if let UndoKind::Module(snap) = &entry.kind {
                snap.for_each_pcm(|pcm| *refs.entry(pcm.ptr_id()).or_default() += 1);
            }
        }
        let mut seen: HashSet<usize> = HashSet::new();
        let mut cost = |entry: &UndoEntry| -> usize {
            match &entry.kind {
                UndoKind::Pattern(_) => entry.memory_cost(),
                UndoKind::Module(snap) => {
                    let mut bytes = snap.bytes;
                    snap.for_each_pcm(|pcm| {
                        let id = pcm.ptr_id();
                        if seen.insert(id) && pcm.strong_count() == refs[&id] {
                            bytes += pcm.heap_bytes();
                        }
                    });
                    bytes
                }
            }
        };
        // Newest first so a buffer shared by several entries is charged to the
        // one dropped last.
        let redo_costs: Vec<usize> = redo.iter().rev().map(&mut cost).collect();
        let mut undo_costs: Vec<usize> = undo.iter().rev().map(&mut cost).collect();
        undo_costs.reverse();
        let mut redo_costs = redo_costs;
        redo_costs.reverse();
        (undo_costs, redo_costs)
    }

    pub fn push_undo(&mut self, pattern_idx: usize, pattern: &Pattern) {
        self.push_undo_labeled(pattern_idx, pattern, "pattern edit");
    }

    pub fn push_undo_labeled(
        &mut self,
        pattern_idx: usize,
        pattern: &Pattern,
        label: &'static str,
    ) {
        self.push_undo_entry(
            label,
            UndoKind::Pattern(PatternSnapshot {
                pattern_idx,
                pattern: pattern.clone(),
            }),
        );
    }

    /// Record a previously captured module snapshot as one undo step.
    pub fn record_module_undo(&mut self, module: Module) {
        self.record_module_undo_labeled(module, "edit");
    }

    pub fn record_module_undo_labeled(&mut self, module: Module, label: &'static str) {
        let snapshot =
            ModuleSnapshot::with_selection(module, self.selected_instrument, self.selected_sample);
        self.push_undo_entry(label, UndoKind::Module(snapshot));
    }

    /// Capture the current module as a module-level undo step.
    pub fn push_module_undo(&mut self, label: &'static str) {
        let module = { self.lock().module.clone() };
        self.record_module_undo_labeled(module, label);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub(super) fn restore_module_snapshot(&mut self, snap: ModuleSnapshot) -> UndoKind {
        let prev_selection = (self.selected_instrument, self.selected_sample);
        let restored_selection = (snap.selected_instrument, snap.selected_sample);
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        if eng.row_preview_active() {
            eng.stop_preview();
        }
        // Keep the current file path (saving is not an undoable edit), and mark
        // the restored content as unsaved. Swap in place to avoid cloning the
        // entire module while `snap` is still live.
        let path = eng.module.path.clone();
        // Mixer/limiter state lives on the song (MIXS) but is not part of the
        // undo history: keep the current live mix when restoring a musical edit.
        let current_mixer = eng.mixer_state();
        let mut restored = *snap.module;
        restored.path = path;
        restored.mixer = current_mixer;
        restored.modified = true;
        let current = std::mem::replace(&mut eng.module, restored.into());
        let transport_ok = !eng.transport_playing()
            || (eng.song_pos < eng.module.orders.len()
                && eng.pattern_index < eng.module.patterns.len());
        if eng.transport_playing() && !transport_ok {
            eng.stop();
        }
        drop(eng);
        // The returned snapshot is used for the opposite direction (redo after
        // undo, undo after redo), so it keeps the selection active right now,
        // before we jump back to the selection stored with the restored state.
        let redo = ModuleSnapshot::with_selection(
            current.into_inner(),
            prev_selection.0,
            prev_selection.1,
        );
        self.apply_instrument_selection(restored_selection.0);
        self.selected_sample = restored_selection.1;
        UndoKind::Module(redo)
    }

    pub fn do_undo(&mut self) {
        let Some(UndoEntry { label, kind }) = self.undo.pop() else {
            self.set_status("Nothing to undo");
            return;
        };
        self.title_scroll_epoch = Instant::now();
        match kind {
            UndoKind::Pattern(snap) => {
                let __engine_arc = Arc::clone(&self.engine);
                let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                let Some(current) = eng.module.patterns.get(snap.pattern_idx).cloned() else {
                    drop(eng);
                    self.set_status("Undo skipped (pattern no longer exists)");
                    self.clamp_all();
                    return;
                };
                self.redo.push(UndoEntry {
                    label,
                    kind: UndoKind::Pattern(PatternSnapshot {
                        pattern_idx: snap.pattern_idx,
                        pattern: current,
                    }),
                });
                self.trim_undo_history();
                eng.module.patterns[snap.pattern_idx] = snap.pattern;
                eng.module.modified = true;
                drop(eng);
            }
            UndoKind::Module(snap) => {
                let redo_kind = self.restore_module_snapshot(snap);
                self.redo.push(UndoEntry {
                    label,
                    kind: redo_kind,
                });
                self.trim_undo_history();
                self.clear_module_transient_state();
            }
        }
        self.set_status(format!("Undo: {label}"));
        self.clamp_all();
    }

    fn clear_module_transient_state(&mut self) {
        self.env_point_sel = None;
        self.wave_sel = None;
        self.num_edit = None;
        self.selected_field = None;
        self.num_edit_undo_pushed = false;
        self.drag = DragState::None;
        self.drag_undo_pushed = false;
        self.map_drag_before = None;
        self.grid_paint_before = None;
        self.grid_paint_drag = false;
        self.grid_palette_popup = None;
        self.grid_note_picker = None;
        self.pattern_edit = None;
        self.pattern_menu_marks.clear();
        self.selected_group = None;
    }

    pub fn do_redo(&mut self) {
        let Some(UndoEntry { label, kind }) = self.redo.pop() else {
            self.set_status("Nothing to redo");
            return;
        };
        self.title_scroll_epoch = Instant::now();
        match kind {
            UndoKind::Pattern(snap) => {
                let __engine_arc = Arc::clone(&self.engine);
                let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                let Some(current) = eng.module.patterns.get(snap.pattern_idx).cloned() else {
                    drop(eng);
                    self.set_status("Redo skipped (pattern no longer exists)");
                    self.clamp_all();
                    return;
                };
                self.undo.push(UndoEntry {
                    label,
                    kind: UndoKind::Pattern(PatternSnapshot {
                        pattern_idx: snap.pattern_idx,
                        pattern: current,
                    }),
                });
                self.trim_undo_history();
                eng.module.patterns[snap.pattern_idx] = snap.pattern;
                eng.module.modified = true;
                drop(eng);
            }
            UndoKind::Module(snap) => {
                let undo_kind = self.restore_module_snapshot(snap);
                self.undo.push(UndoEntry {
                    label,
                    kind: undo_kind,
                });
                self.trim_undo_history();
                self.clear_module_transient_state();
            }
        }
        self.set_status(format!("Redo: {label}"));
        self.clamp_all();
    }
}
