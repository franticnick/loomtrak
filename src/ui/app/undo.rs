//! `impl App` methods extracted from the monolithic app module.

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
        let mut total: usize = self.undo.iter().map(UndoEntry::memory_cost).sum();
        while self.undo.len() > 1 && total > Self::UNDO_MAX_BYTES {
            let removed = self.undo.remove(0);
            total = total.saturating_sub(removed.memory_cost());
        }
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
        self.push_undo_entry(label, UndoKind::Module(ModuleSnapshot::new(module)));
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
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        if eng.row_preview_active() {
            eng.stop();
        }
        // Keep the current file path (saving is not an undoable edit), and mark
        // the restored content as unsaved.
        let path = eng.module.path.clone();
        let current = ModuleSnapshot::new(eng.module.clone());
        let mut restored = *snap.module;
        restored.path = path;
        restored.modified = true;
        let transport_ok = !eng.transport_playing()
            || (eng.song_pos < restored.orders.len()
                && eng.pattern_index < restored.patterns.len());
        eng.module = restored;
        if eng.transport_playing() && !transport_ok {
            eng.stop();
        }
        drop(eng);
        UndoKind::Module(current)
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
                if let Some(current) = eng.module.patterns.get(snap.pattern_idx).cloned() {
                    self.redo.push(UndoEntry {
                        label,
                        kind: UndoKind::Pattern(PatternSnapshot {
                            pattern_idx: snap.pattern_idx,
                            pattern: current,
                        }),
                    });
                    eng.module.patterns[snap.pattern_idx] = snap.pattern;
                    eng.module.modified = true;
                }
                drop(eng);
            }
            UndoKind::Module(snap) => {
                let redo_kind = self.restore_module_snapshot(snap);
                self.redo.push(UndoEntry {
                    label,
                    kind: redo_kind,
                });
                self.env_point_sel = None;
                self.wave_sel = None;
                self.num_edit = None;
                self.selected_field = None;
                self.num_edit_undo_pushed = false;
                self.drag = DragState::None;
            }
        }
        self.set_status(format!("Undo: {label}"));
        self.clamp_all();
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
                if let Some(current) = eng.module.patterns.get(snap.pattern_idx).cloned() {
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
                }
                drop(eng);
            }
            UndoKind::Module(snap) => {
                let undo_kind = self.restore_module_snapshot(snap);
                self.undo.push(UndoEntry {
                    label,
                    kind: undo_kind,
                });
                self.trim_undo_history();
                self.env_point_sel = None;
                self.wave_sel = None;
                self.num_edit = None;
                self.selected_field = None;
                self.num_edit_undo_pushed = false;
                self.drag = DragState::None;
            }
        }
        self.set_status(format!("Redo: {label}"));
        self.clamp_all();
    }
}
