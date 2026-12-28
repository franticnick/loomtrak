//! GRID paint palette, preview audition, note picker, and scale menu.

use super::*;

impl App {
    /// Select a palette color (instrument slot) for painting and audition it at
    /// the matching column root note (C-4 fallback).
    pub fn grid_select_palette(&mut self, instrument: u8) {
        self.grid_palette_popup = None;
        self.grid_note_picker = None;
        self.grid_last_click = None;
        self.grid_choose_palette(instrument, true);
    }

    /// Validate a palette instrument for the active GRID and gather the data
    /// needed to preview it: display name, preview note and sample index.
    pub(super) fn grid_palette_preview_info(
        module: &Module,
        grid_idx: usize,
        instrument: u8,
    ) -> Option<(String, u8, Option<usize>)> {
        let grid = module.grids.get(grid_idx)?;
        let palette = crate::grid::grid_palette_instruments(module, grid);
        if !palette.contains(&instrument) {
            return None;
        }
        let note = grid
            .columns
            .iter()
            .position(|&ins| ins == instrument)
            .map(|col| grid.root_note(col))
            .unwrap_or(crate::grid::GRID_NOTE);
        let name = Self::grid_instrument_name(module, instrument);
        let sample_idx = Self::grid_sample_for_note(module, instrument, note);
        Some((name, note, sample_idx))
    }

    /// Start (or restart) a one-shot audition of a palette instrument, keeping
    /// the standard sample-preview lifecycle flags in sync. Returns true when
    /// the engine actually started a preview.
    pub(super) fn grid_start_palette_preview(
        &mut self,
        instrument: u8,
        note: u8,
        sample_idx: Option<usize>,
    ) -> bool {
        self.selected_instrument = instrument;
        if let Some(sample_idx) = sample_idx {
            self.selected_sample = sample_idx;
            let started = {
                let mut eng = self.lock();
                eng.stop_preview();
                eng.preview_sample_on(instrument, sample_idx, note);
                eng.preview_voice_active()
            };
            if started {
                self.sample_preview_active = true;
                self.preview_active = false;
                self.preview_note = None;
                self.midi_preview_owned = false;
                self.midi_active_note = None;
                self.midi_keys_down.clear();
                self.midi_sustained.clear();
            } else {
                self.sample_preview_active = false;
                self.preview_active = false;
                self.preview_note = None;
                self.midi_preview_owned = false;
                self.midi_active_note = None;
            }
            started
        } else {
            self.lock().stop_preview();
            self.sample_preview_active = false;
            self.preview_active = false;
            self.preview_note = None;
            false
        }
    }

    pub(crate) fn grid_choose_palette(&mut self, instrument: u8, preview: bool) {
        if instrument == 0 || instrument > MAX_INSTRUMENTS as u8 {
            return;
        }
        let info = {
            let eng = self.lock();
            let Some(grid_idx) = Self::active_grid_index(&eng.module, self.grid_index) else {
                drop(eng);
                self.set_status("Create a GRID instrument first");
                return;
            };
            Self::grid_palette_preview_info(&eng.module, grid_idx, instrument)
        };
        let Some((name, note, sample_idx)) = info else {
            self.set_status("That instrument is not in this GRID's palette");
            return;
        };
        self.grid_paint = Some(instrument);
        if self.grid_paint_note == Some(NOTE_OFF) {
            self.grid_paint_note = None;
        }
        self.grid_note_latch = false;
        self.grid_last_click = None;
        self.selected_instrument = instrument;
        if preview {
            if sample_idx.is_some() {
                let started = self.grid_start_palette_preview(instrument, note, sample_idx);
                if started {
                    self.set_status(format!(
                        "GRID paint {:02X} {} ({}) - preview; click or drag cells to draw",
                        instrument,
                        name,
                        note_to_string(note)
                    ));
                } else {
                    self.set_status(format!(
                        "GRID paint {:02X} {} - click or drag cells to draw",
                        instrument, name
                    ));
                }
            } else {
                self.grid_start_palette_preview(instrument, note, None);
                self.set_status(format!(
                    "GRID paint {:02X} {} (no sample to preview)",
                    instrument, name
                ));
            }
        } else {
            self.set_status(format!(
                "GRID paint {:02X} {} - click cells to draw",
                instrument, name
            ));
        }
    }

    /// Choose the OFF entry in the right-click SOUND PALETTE: painting with it
    /// writes key-off cells that stop sustained notes (SID, pads, etc.).
    pub fn grid_choose_palette_off(&mut self) {
        self.grid_palette_popup = None;
        self.grid_note_picker = None;
        self.grid_paint_note = Some(NOTE_OFF);
        self.grid_note_latch = false;
        self.grid_last_click = None;
        self.stop_preview_if_active();
        self.set_status("GRID paint OFF (key-off) - click/drag steps to stop sustained notes");
    }

    /// Open the floating sound palette popup near `(x, y)` (right-click on the
    /// GRID editor).
    pub(crate) fn grid_open_palette_popup(&mut self, x: i32, y: i32) -> bool {
        let info = {
            let eng = self.lock();
            if self.screen != Screen::Grid || self.grid_setup_visible(&eng.module) {
                return false;
            }
            let Some(grid_idx) = Self::active_grid_index(&eng.module, self.grid_index) else {
                return false;
            };
            let palette =
                crate::grid::grid_palette_instruments(&eng.module, &eng.module.grids[grid_idx]);
            if palette.is_empty() {
                return false;
            }
            let (w, h) = grid_palette_popup_size(palette.len() + 1);
            let max_x = (MAIN_W - w - 4).max(4);
            let px = (x + 8).clamp(4, max_x);
            let max_y = (STATUS_Y - h - 4).max(TOP_H + 4);
            let py = (y + 8).clamp(TOP_H + 4, max_y);
            (px, py)
        };
        let (px, py) = info;
        if self.grid_note_picker.take().is_some() {
            self.stop_preview_if_active();
        }
        self.grid_last_click = None;
        self.grid_palette_popup = Some(GridPalettePopup {
            x: px,
            y: py,
            hover: None,
        });
        self.grid_note_latch = false;
        self.set_status("GRID palette: hover to preview, click to choose, Esc closes");
        true
    }

    /// Close the palette popup and stop any hover audition.
    pub(crate) fn grid_close_palette_popup(&mut self) {
        self.grid_last_click = None;
        if self.grid_palette_popup.take().is_some() {
            self.stop_preview_if_active();
            self.set_status("GRID palette closed");
        }
    }

    /// Track the pointer over the open palette popup; entering a swatch
    /// auditions its instrument. Called every mouse frame while the popup is up.
    pub(crate) fn update_grid_palette_popup_hover(&mut self, x: i32, y: i32) {
        let Some(popup) = self.grid_palette_popup else {
            return;
        };
        let entries = {
            let eng = self.lock();
            if self.screen != Screen::Grid || self.grid_setup_visible(&eng.module) {
                Vec::new()
            } else {
                Self::active_grid_index(&eng.module, self.grid_index)
                    .map(|gi| {
                        crate::grid::grid_palette_instruments(&eng.module, &eng.module.grids[gi])
                    })
                    .unwrap_or_default()
            }
        };
        if entries.is_empty() {
            self.grid_palette_popup = None;
            self.stop_preview_if_active();
            return;
        }
        let off_index = entries.len();
        let hit = grid_palette_popup_hit(popup.x, popup.y, entries.len() + 1, x, y).map(|i| {
            if i == off_index {
                0
            } else {
                entries[i]
            }
        });
        if popup.hover == hit {
            return;
        }
        if let Some(p) = self.grid_palette_popup.as_mut() {
            p.hover = hit;
        }
        if hit == Some(0) {
            self.stop_preview_if_active();
            self.set_status(
                "GRID palette: OFF key-off - click to paint key-off (stops SID sustains)",
            );
        } else if let Some(ins) = hit {
            let info = {
                let eng = self.lock();
                Self::active_grid_index(&eng.module, self.grid_index)
                    .and_then(|gi| Self::grid_palette_preview_info(&eng.module, gi, ins))
            };
            if let Some((name, note, sample_idx)) = info {
                self.grid_start_palette_preview(ins, note, sample_idx);
                self.set_status(format!(
                    "GRID palette: preview {:02X} {} - click to choose",
                    ins, name
                ));
            }
        } else {
            self.stop_preview_if_active();
            self.set_status("GRID palette: hover to preview, click to choose, Esc closes");
        }
    }

    /// Open the GRID note & scale picker popup (anchored under the NOTE button).
    pub fn grid_open_note_picker(&mut self) {
        let info = {
            let eng = self.lock();
            if self.screen != Screen::Grid || self.grid_setup_visible(&eng.module) {
                return;
            }
            Self::active_grid_index(&eng.module, self.grid_index).and_then(|grid_idx| {
                let grid = &eng.module.grids[grid_idx];
                let total_cols = grid.columns.len();
                if total_cols == 0 {
                    return None;
                }
                let col = self.grid_col.min(total_cols - 1);
                let resolved = match Self::resolve_grid_paint_note(
                    &eng.module,
                    grid_idx,
                    self.grid_paint_note,
                    col,
                ) {
                    Some(NOTE_OFF) | None => grid.root_note(col),
                    Some(n) => n,
                };
                let octave = ((resolved.saturating_sub(1)) / 12).min(6);
                let mask = eng.module.scale_mask_at(grid.scale_idx());
                let notes = scale_notes_in_two_octaves_mask(grid.scale_root_pc(), mask, octave);
                let (w, h) = grid_note_popup_size(notes.len());
                let px = (GRID_NOTE_BTN_X + GRID_NOTE_BTN_W / 2 - w / 2)
                    .clamp(4, (MAIN_W - w - 4).max(4));
                let py = (GRID_NOTE_BTN_Y + GRID_NOTE_BTN_H + 2)
                    .clamp(TOP_H + 4, (STATUS_Y - h - 4).max(TOP_H + 4));
                Some((px, py, octave))
            })
        };
        let Some((px, py, octave)) = info else {
            self.set_status("Create a GRID instrument first");
            return;
        };
        self.grid_palette_popup = None;
        self.grid_note_latch = false;
        self.grid_last_click = None;
        self.stop_preview_if_active();
        self.grid_note_picker = Some(GridNotePicker {
            x: px,
            y: py,
            octave,
            hover: None,
            scale_menu_open: false,
            scale_hover: None,
        });
        self.set_status(
            "GRID note & scale: hover a note to preview, click to choose, AUTO follows column root",
        );
    }

    pub(crate) fn grid_close_note_picker(&mut self) {
        self.grid_last_click = None;
        if self.grid_note_picker.take().is_some() {
            self.stop_preview_if_active();
            self.set_status("GRID note picker closed");
        }
    }

    /// Snap the explicit paint note to the active GRID scale after a key/scale
    /// change (no-op when following the column root or the scale is chromatic).
    pub(in crate::ui::app) fn grid_resnap_paint_note(&mut self) {
        let snapped = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
                .and_then(|gi| eng.module.grids.get(gi))
                .and_then(|g| {
                    self.grid_paint_note
                        .filter(|n| (1..=96).contains(n))
                        .map(|n| eng.module.grid_snap_note(g, n))
                })
        };
        if let Some(n) = snapped {
            self.grid_paint_note = Some(n);
        }
    }

    /// Pick an explicit paint pitch and close the note picker.
    pub fn grid_note_select(&mut self, note: u8) {
        if !(1..=96).contains(&note) && note != NOTE_OFF {
            return;
        }
        self.grid_close_note_picker();
        let snapped = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
                .and_then(|gi| eng.module.grids.get(gi))
                .map(|g| eng.module.grid_snap_note(g, note))
                .unwrap_or(note)
        };
        self.grid_paint_note = Some(snapped);
        self.grid_note_latch = false;
        self.grid_last_click = None;
        self.set_status(format!(
            "GRID note: {} - click/drag cells to paint (AUTO follows column root)",
            note_to_string(snapped)
        ));
    }

    /// Clear the explicit paint pitch; new cells follow the column root note.
    pub fn grid_note_auto(&mut self) {
        self.grid_close_note_picker();
        self.grid_paint_note = None;
        self.grid_note_latch = false;
        self.grid_last_click = None;
        self.set_status("GRID note: follow column root note");
    }

    /// Cycle the active GRID's key root (0=C .. 11=B), wrapping around.
    pub fn grid_note_root_step(&mut self, delta: i32) {
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).map(|gi| {
                let grid = &eng.module.grids[gi];
                (gi, grid.scale_root_pc(), grid.scale_idx())
            })
        };
        let Some((_grid_idx, old_root, scale_idx)) = info else {
            return;
        };
        let new_root = ((old_root as i32 + delta).rem_euclid(12)) as u8;
        if new_root == old_root {
            return;
        }
        let before = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let lock = eng.module.scale_lock;
            eng.module.set_song_scale(new_root, scale_idx, lock);
            before
        };
        self.record_module_undo_labeled(before, "GRID key");
        self.grid_last_click = None;
        self.grid_resnap_paint_note();
        if let Some(p) = self.grid_note_picker.as_mut() {
            p.hover = None;
            p.scale_menu_open = false;
            p.scale_hover = None;
        }
        self.stop_preview_if_active();
        let scale_name = self.lock().module.scale_name_at(scale_idx);
        self.set_status(format!(
            "GRID key: {} {}",
            JAM_ROOT_NAMES[new_root as usize], scale_name
        ));
    }

    /// Open/close the note picker's scale dropdown (uses the unified popup).
    pub fn grid_note_scale_menu_toggle(&mut self) {
        self.stop_preview_if_active();
        if let Some(p) = self.grid_note_picker.as_mut() {
            p.scale_menu_open = false;
            p.scale_hover = None;
            p.hover = None;
        }
        self.execute_action(Action::ScaleMenuToggle(ScaleMenuAnchor::Grid));
    }

    /// Pick scale index `idx` from the note picker's dropdown.
    pub fn grid_note_scale_select(&mut self, idx: usize) {
        if idx >= self.lock().module.scale_count() {
            return;
        }
        self.grid_note_scale_set(idx);
    }

    pub(super) fn grid_note_scale_set(&mut self, scale: usize) {
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index).map(|gi| {
                let grid = &eng.module.grids[gi];
                (
                    gi,
                    grid.scale_root_pc(),
                    grid.scale_idx(),
                    eng.module.scale_count(),
                )
            })
        };
        let Some((_grid_idx, root, old_scale, count)) = info else {
            return;
        };
        let new_scale = (scale % count.max(1)) as u8;
        if new_scale as usize == old_scale {
            self.scale_menu_anchor = None;
            self.jam_scale_menu_open = false;
            self.jam_scale_menu_hover = None;
            if let Some(p) = self.grid_note_picker.as_mut() {
                p.scale_menu_open = false;
                p.scale_hover = None;
            }
            return;
        }
        let (before, name) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let lock = if new_scale != 0 {
                true
            } else {
                eng.module.scale_lock
            };
            eng.module.set_song_scale(root, new_scale as usize, lock);
            let name = eng.module.scale_name_at(new_scale as usize);
            (before, name)
        };
        self.record_module_undo_labeled(before, "GRID scale");
        self.grid_last_click = None;
        self.grid_resnap_paint_note();
        self.scale_menu_anchor = None;
        self.jam_scale_menu_open = false;
        self.jam_scale_menu_hover = None;
        if let Some(p) = self.grid_note_picker.as_mut() {
            p.hover = None;
            p.scale_menu_open = false;
            p.scale_hover = None;
        }
        self.stop_preview_if_active();
        self.set_status(format!(
            "GRID scale: {} {}",
            JAM_ROOT_NAMES[root as usize], name
        ));
    }

    /// Cycle the active GRID's scale (built-in + custom).
    pub fn grid_note_scale_step(&mut self, delta: i32) {
        let info = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
                .map(|gi| (eng.module.grids[gi].scale_idx(), eng.module.scale_count()))
        };
        let Some((old_scale, count)) = info else {
            return;
        };
        let new_scale = ((old_scale as i32 + delta).rem_euclid(count.max(1) as i32)) as usize;
        self.grid_note_scale_set(new_scale);
    }

    /// Page the note picker's displayed two-octave range.
    pub fn grid_note_oct_step(&mut self, delta: i32) {
        let Some(p) = self.grid_note_picker.as_mut() else {
            return;
        };
        let next = ((p.octave as i32 + delta).rem_euclid(7)) as u8;
        if next == p.octave {
            return;
        }
        p.octave = next;
        p.hover = None;
        p.scale_menu_open = false;
        p.scale_hover = None;
        self.grid_last_click = None;
        self.stop_preview_if_active();
        self.set_status(format!(
            "GRID note picker octave {} (C-{}..B-{})",
            next,
            next,
            (next as i32 + 1).min(7)
        ));
    }

    /// Audition the active paint sound at a note hovered in the note picker.
    pub(super) fn grid_preview_paint_note(&mut self, note: u8) {
        let info = {
            let eng = self.lock();
            let module = &eng.module;
            let Some(grid_idx) = Self::active_grid_index(module, self.grid_index) else {
                return;
            };
            let grid = &module.grids[grid_idx];
            let col = self.grid_col.min(grid.columns.len().saturating_sub(1));
            let Some(ins) = Self::resolve_grid_paint(module, grid_idx, self.grid_paint, col) else {
                return;
            };
            let name = Self::grid_instrument_name(module, ins);
            let sample_idx = Self::grid_sample_for_note(module, ins, note);
            (ins, name, sample_idx)
        };
        let (ins, name, sample_idx) = info;
        self.grid_start_palette_preview(ins, note, sample_idx);
        self.set_status(format!(
            "GRID note: preview {} I{:02X} {} - click to choose",
            note_to_string(note),
            ins,
            name
        ));
    }

    /// Track the pointer over the note picker; entering a note auditions the
    /// active paint sound at that pitch.
    pub(crate) fn update_grid_note_picker_hover(&mut self, x: i32, y: i32) {
        let Some(popup) = self.grid_note_picker else {
            return;
        };
        let notes = {
            let eng = self.lock();
            if self.screen != Screen::Grid || self.grid_setup_visible(&eng.module) {
                Vec::new()
            } else {
                Self::active_grid_index(&eng.module, self.grid_index)
                    .map(|gi| {
                        let grid = &eng.module.grids[gi];
                        let mask = eng.module.scale_mask_at(grid.scale_idx());
                        scale_notes_in_two_octaves_mask(grid.scale_root_pc(), mask, popup.octave)
                    })
                    .unwrap_or_default()
            }
        };
        if notes.is_empty() {
            self.grid_note_picker = None;
            return;
        }
        if popup.scale_menu_open {
            let hit = grid_note_scale_menu_hit(popup.x, popup.y, x, y);
            if popup.scale_hover == hit && popup.hover.is_none() {
                return;
            }
            if let Some(p) = self.grid_note_picker.as_mut() {
                p.scale_hover = hit;
                p.hover = None;
            }
            self.stop_preview_if_active();
            return;
        }
        let hit = grid_note_popup_hit(popup.x, popup.y, notes.len(), x, y)
            .and_then(|i| notes.get(i).copied());
        if popup.hover == hit {
            return;
        }
        if let Some(p) = self.grid_note_picker.as_mut() {
            p.hover = hit;
        }
        if let Some(note) = hit {
            self.grid_preview_paint_note(note);
        } else {
            self.stop_preview_if_active();
            self.set_status(
                "GRID note & scale: hover a note to preview, click to choose, AUTO follows column root",
            );
        }
    }
}
