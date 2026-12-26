//! Custom Scale Editor actions (create, duplicate, delete, rename, edit intervals).

use super::*;
use crate::model::{
    mask_from_intervals, CustomScale, JAM_SCALES, MAX_CUSTOM_SCALES, MAX_SCALE_NAME_CHARS,
};

impl App {
    pub fn open_scale_editor(&mut self) {
        self.scale_menu_anchor = None;
        self.jam_scale_menu_open = false;
        self.jam_scale_menu_hover = None;
        if let Some(p) = self.grid_note_picker.as_mut() {
            p.scale_menu_open = false;
            p.scale_hover = None;
        }
        let (selected, preset_idx) = {
            let eng = self.lock();
            let cur = eng.module.scale_idx();
            let selected = if cur >= JAM_SCALES.len() {
                Some(cur - JAM_SCALES.len())
            } else if !eng.module.custom_scales.is_empty() {
                Some(0)
            } else {
                None
            };
            let preset_idx = if cur < JAM_SCALES.len() && cur != 0 {
                cur
            } else {
                1
            };
            (selected, preset_idx)
        };
        self.dialog = Some(Dialog::ScaleEditor(ScaleEditorState {
            selected,
            scroll: 0,
            preset_idx,
            editing_name: false,
            last_semi: None,
        }));
        self.set_status("Scale Editor: create custom scales or click piano keys to toggle notes");
    }

    pub(in crate::ui) fn scale_editor_select(&mut self, idx: usize) {
        let len = self.lock().module.custom_scales.len();
        if idx >= len {
            return;
        }
        if let Some(Dialog::ScaleEditor(st)) = self.dialog.as_mut() {
            st.selected = Some(idx);
            st.editing_name = false;
            st.last_semi = None;
        }
    }

    pub(super) fn scale_editor_new(&mut self) {
        let preset_idx = match self.dialog.as_ref() {
            Some(Dialog::ScaleEditor(st)) => st.preset_idx % JAM_SCALES.len(),
            _ => 1,
        };
        let (before, added) = {
            let mut eng = self.lock();
            if eng.module.custom_scales.len() >= MAX_CUSTOM_SCALES {
                drop(eng);
                self.set_status(format!(
                    "Limit of {MAX_CUSTOM_SCALES} custom scales reached"
                ));
                return;
            }
            let before = eng.module.clone();
            let n = eng.module.custom_scales.len() + 1;
            let mask = mask_from_intervals(JAM_SCALES[preset_idx].1);
            eng.module.custom_scales.push(
                CustomScale {
                    name: format!("MY SCALE {n}"),
                    mask,
                }
                .sanitized(),
            );
            let idx = eng.module.custom_scales.len() - 1;
            let root = eng.module.scale_root_pc();
            eng.module
                .set_song_scale(root, JAM_SCALES.len() + idx, true);
            (before, Some(idx))
        };
        if let Some(idx) = added {
            self.record_module_undo_labeled(before, "new custom scale");
            if let Some(Dialog::ScaleEditor(st)) = self.dialog.as_mut() {
                st.selected = Some(idx);
                st.editing_name = true;
            }
            self.set_status("Created custom scale - click keys to toggle notes, type to rename");
        }
    }

    pub(super) fn scale_editor_duplicate(&mut self) {
        let Some(sel) = (match self.dialog.as_ref() {
            Some(Dialog::ScaleEditor(st)) => st.selected,
            _ => None,
        }) else {
            self.scale_editor_new();
            return;
        };
        let (before, added) = {
            let mut eng = self.lock();
            if eng.module.custom_scales.len() >= MAX_CUSTOM_SCALES {
                drop(eng);
                self.set_status(format!(
                    "Limit of {MAX_CUSTOM_SCALES} custom scales reached"
                ));
                return;
            }
            let Some(src) = eng.module.custom_scales.get(sel).cloned() else {
                return;
            };
            let before = eng.module.clone();
            let copy_name = format!(
                "{}*",
                src.name
                    .chars()
                    .take(MAX_SCALE_NAME_CHARS - 1)
                    .collect::<String>()
            );
            eng.module.custom_scales.push(
                CustomScale {
                    name: copy_name,
                    mask: src.mask,
                }
                .sanitized(),
            );
            let idx = eng.module.custom_scales.len() - 1;
            eng.module.modified = true;
            (before, idx)
        };
        self.record_module_undo_labeled(before, "duplicate custom scale");
        if let Some(Dialog::ScaleEditor(st)) = self.dialog.as_mut() {
            st.selected = Some(added);
            st.editing_name = false;
        }
        self.set_status("Duplicated custom scale");
    }

    pub(super) fn scale_editor_delete(&mut self) {
        let Some(sel) = (match self.dialog.as_ref() {
            Some(Dialog::ScaleEditor(st)) => st.selected,
            _ => None,
        }) else {
            return;
        };
        let (before, next_sel) = {
            let mut eng = self.lock();
            if sel >= eng.module.custom_scales.len() {
                return;
            }
            let before = eng.module.clone();
            let removed_global = JAM_SCALES.len() + sel;
            eng.module.custom_scales.remove(sel);
            // Keep active song/GRID scale indices valid after deletion.
            let remap = |s: u8| -> u8 {
                let si = s as usize;
                if si == removed_global {
                    1 // fall back to MINOR
                } else if si > removed_global {
                    (si - 1) as u8
                } else {
                    s
                }
            };
            eng.module.scale = remap(eng.module.scale);
            for g in &mut eng.module.grids {
                g.scale = remap(g.scale);
            }
            eng.module.modified = true;
            let next_sel = if eng.module.custom_scales.is_empty() {
                None
            } else {
                Some(sel.min(eng.module.custom_scales.len() - 1))
            };
            (before, next_sel)
        };
        self.record_module_undo_labeled(before, "delete custom scale");
        if let Some(Dialog::ScaleEditor(st)) = self.dialog.as_mut() {
            st.selected = next_sel;
            st.editing_name = false;
        }
        self.set_status("Deleted custom scale");
    }

    pub(super) fn scale_editor_rename_toggle(&mut self) {
        if let Some(Dialog::ScaleEditor(st)) = self.dialog.as_mut() {
            if st.selected.is_some() {
                st.editing_name = !st.editing_name;
            }
        }
    }

    pub(crate) fn scale_editor_name_push(&mut self, ch: char) {
        let Some(sel) = (match self.dialog.as_ref() {
            Some(Dialog::ScaleEditor(st)) if st.editing_name => st.selected,
            _ => None,
        }) else {
            return;
        };
        let mut eng = self.lock();
        if let Some(cs) = eng.module.custom_scales.get_mut(sel) {
            if cs.name.chars().count() < MAX_SCALE_NAME_CHARS {
                cs.name.push(ch);
                eng.module.modified = true;
            }
        }
    }

    pub(crate) fn scale_editor_name_backspace(&mut self) {
        let Some(sel) = (match self.dialog.as_ref() {
            Some(Dialog::ScaleEditor(st)) if st.editing_name => st.selected,
            _ => None,
        }) else {
            return;
        };
        let mut eng = self.lock();
        if let Some(cs) = eng.module.custom_scales.get_mut(sel) {
            cs.name.pop();
            eng.module.modified = true;
        }
    }

    pub(super) fn scale_editor_toggle_semi(&mut self, semi: u8) {
        let semi = semi % 12;
        let sel = match self.dialog.as_ref() {
            Some(Dialog::ScaleEditor(st)) => st.selected,
            _ => None,
        };
        let Some(sel) = sel else {
            // Auto-create a custom scale based on current song scale on first click!
            self.scale_editor_new();
            if semi != 0 {
                self.scale_editor_toggle_semi(semi);
            }
            return;
        };
        let (before, note, enabled) = {
            let mut eng = self.lock();
            let Some(cs) = eng.module.custom_scales.get(sel) else {
                return;
            };
            let _ = cs;
            let before = eng.module.clone();
            let root = eng.module.scale_root_pc();
            let note = (1 + (self.octave.clamp(1, 6) as i32) * 12 + root as i32 + semi as i32)
                .clamp(1, 96) as u8;
            let enabled = if let Some(cs) = eng.module.custom_scales.get_mut(sel) {
                cs.toggle_semitone(semi);
                cs.has_semitone(semi)
            } else {
                return;
            };
            eng.module.modified = true;
            eng.preview_note_on(self.selected_instrument, note);
            (before, note, enabled)
        };
        self.record_module_undo_labeled(before, "edit custom scale");
        self.preview_active = true;
        self.preview_note = Some(note);
        if let Some(Dialog::ScaleEditor(st)) = self.dialog.as_mut() {
            st.last_semi = Some(semi);
        }
        self.set_status(format!(
            "{} ({})",
            note_to_string(note),
            if semi == 0 {
                "root always ON"
            } else if enabled {
                "added"
            } else {
                "removed"
            }
        ));
    }

    pub(super) fn scale_editor_preset_step(&mut self, delta: i32) {
        if let Some(Dialog::ScaleEditor(st)) = self.dialog.as_mut() {
            let count = JAM_SCALES.len() as i32;
            st.preset_idx = ((st.preset_idx as i32 + delta).rem_euclid(count)) as usize;
        }
    }

    pub(super) fn scale_editor_copy_preset(&mut self) {
        let preset_idx = match self.dialog.as_ref() {
            Some(Dialog::ScaleEditor(st)) => st.preset_idx % JAM_SCALES.len(),
            _ => return,
        };
        let mask = mask_from_intervals(JAM_SCALES[preset_idx].1);
        self.scale_editor_set_mask(mask);
        self.set_status(format!(
            "Copied intervals from {}",
            JAM_SCALES[preset_idx].0
        ));
    }

    pub(super) fn scale_editor_set_mask(&mut self, mask: u16) {
        let Some(sel) = (match self.dialog.as_ref() {
            Some(Dialog::ScaleEditor(st)) => st.selected,
            _ => None,
        }) else {
            return;
        };
        let before = {
            let mut eng = self.lock();
            let Some(cs) = eng.module.custom_scales.get(sel) else {
                return;
            };
            let _ = cs;
            let before = eng.module.clone();
            if let Some(cs) = eng.module.custom_scales.get_mut(sel) {
                cs.mask = (mask & 0x0FFF) | 1;
                eng.module.modified = true;
            }
            before
        };
        self.record_module_undo_labeled(before, "edit custom scale");
    }

    pub(super) fn scale_editor_invert(&mut self) {
        let Some(sel) = (match self.dialog.as_ref() {
            Some(Dialog::ScaleEditor(st)) => st.selected,
            _ => None,
        }) else {
            return;
        };
        let before = {
            let mut eng = self.lock();
            let Some(cs) = eng.module.custom_scales.get(sel) else {
                return;
            };
            let _ = cs;
            let before = eng.module.clone();
            if let Some(cs) = eng.module.custom_scales.get_mut(sel) {
                cs.mask = ((!cs.mask) & 0x0FFE) | 1;
                eng.module.modified = true;
            }
            before
        };
        self.record_module_undo_labeled(before, "invert custom scale");
        self.set_status("Inverted custom scale intervals");
    }

    pub(super) fn scale_editor_use_selected(&mut self) {
        let Some(sel) = (match self.dialog.as_ref() {
            Some(Dialog::ScaleEditor(st)) => st.selected,
            _ => None,
        }) else {
            return;
        };
        let (root, name) = {
            let mut eng = self.lock();
            if sel >= eng.module.custom_scales.len() {
                return;
            }
            let root = eng.module.scale_root_pc();
            let idx = JAM_SCALES.len() + sel;
            eng.module.set_song_scale(root, idx, true);
            (root, eng.module.scale_name_at(idx))
        };
        self.set_status(format!(
            "Active song scale: {} {} (locked)",
            JAM_ROOT_NAMES[root as usize], name
        ));
    }

    pub(super) fn scale_editor_preview_scale(&mut self) {
        let (root, note) = {
            let eng = self.lock();
            let root = eng.module.scale_root_pc();
            let note = (1 + (self.octave.clamp(1, 6) as i32) * 12 + root as i32).clamp(1, 96) as u8;
            (root, note)
        };
        let mut eng = self.lock();
        eng.preview_note_on(self.selected_instrument, note);
        drop(eng);
        self.preview_active = true;
        self.preview_note = Some(note);
        self.set_status(format!(
            "Preview root {} ({})",
            JAM_ROOT_NAMES[root as usize],
            note_to_string(note)
        ));
    }
}
