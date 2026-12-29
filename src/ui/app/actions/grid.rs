//! GRID setup, step painting, palette, note picker, generation and acid actions.

use super::*;

impl App {
    pub(super) fn handle_grid_action(&mut self, action: Action) -> Result<(), Action> {
        match action {
            Action::GridCreateGroup(idx) => self.create_grid_from_group(idx),
            Action::GridCreateKit(idx) => self.create_grid_from_kit(idx),
            Action::GridCreateSidKit(idx) => self.create_grid_from_sid_kit(idx),
            Action::GridSidCustom => self.open_grid_sid_picker(),
            Action::GridSidToggle(pi) => self.grid_sid_picker_toggle(pi),
            Action::GridSidClear => self.grid_sid_picker_clear(),
            Action::GridSidDefault => self.grid_sid_picker_default(),
            Action::GridSidConfirm => self.grid_sid_picker_confirm(),
            Action::GridSidCancel => self.grid_sid_picker_cancel(),
            Action::GridCreateLoom3Acid => self.create_grid_loom3_acid(),
            Action::GridCreateLoom3Preset(idx) => self.create_grid_from_loom3_preset_idx(idx),
            Action::GridLoom3Presets => self.open_grid_loom3_preset_picker(),
            Action::GridRecordAudio => self.open_audio_record_for_grid(),
            Action::GridSliceSelected => self.grid_slice_selected_sample(),
            Action::GridToggleAcidView => self.grid_toggle_acid_view(),
            Action::GridPreviewToggle => {
                let playing_grid = {
                    let eng = self.lock();
                    eng.playing && eng.preview_grid_only
                };
                if playing_grid {
                    self.execute_action(Action::Stop);
                } else {
                    self.play_grid_preview();
                }
            }
            Action::GridAcidWaveToggle => self.grid_acid_wave_toggle(),
            Action::GridAcidPresetOpen => self.open_grid_acid_preset_picker(),
            Action::GridAcidPresetApply(idx) => self.grid_acid_preset_apply(idx),
            Action::GridAcidPresetCancel => self.grid_acid_preset_cancel(),
            Action::GridAcidPresetPrev => self.grid_acid_cycle_preset(-1),
            Action::GridAcidPresetNext => self.grid_acid_cycle_preset(1),
            Action::GridSelectOpen => self.open_grid_select_dialog(),
            Action::GridSelectClose => self.close_grid_select_dialog(),
            Action::GridAcidTuneStep(delta) => self.grid_acid_tune_step(delta),
            Action::GridAcidRand => self.grid_acid_rand(),
            Action::GridAcidMutate => self.grid_acid_mutate(),
            Action::GridAcidRotate(delta) => self.grid_acid_rotate(delta),
            Action::GridAcidTranspose(semis) => self.grid_acid_transpose(semis),
            Action::GridAcidClearPage => self.grid_acid_clear_page(),
            Action::GridAcidLockModeToggle => self.grid_acid_toggle_lock_mode(),
            Action::GridAcidToggleAccent(step) => self.grid_acid_toggle_accent(step),
            Action::GridAcidToggleSlide(step) => self.grid_acid_toggle_slide(step),
            Action::GridAcidCycleOctave(step) => self.grid_acid_cycle_octave(step),
            Action::GridAcidCycleGate(step) => self.grid_acid_cycle_gate(step),
            Action::GridStepToggleAccent => self.grid_toggle_selected_accent(),
            Action::GridStepToggleSlide => self.grid_toggle_selected_slide(),
            Action::GridSelect(idx) => self.grid_select_grid(idx),
            Action::GridOpenAt(idx) => {
                self.stop_preview_if_active();
                self.screen = Screen::Grid;
                self.grid_select_grid(idx);
            }
            Action::GridPrev => self.grid_cycle_grid(-1),
            Action::GridNext => self.grid_cycle_grid(1),
            Action::GridSetupOpen => self.grid_open_setup(),
            Action::GridSetupClose => self.grid_close_setup(),
            Action::GridTargetPrev => self.grid_target_step(-1),
            Action::GridTargetNext => self.grid_target_step(1),
            Action::GridTargetAuto => self.grid_target_auto(),
            Action::GridStep(col, row) => self.grid_toggle_step(col, row),
            Action::GridStepPage(page, col, row) => {
                self.grid_page = page;
                self.grid_sel = None;
                self.grid_last_click = None;
                self.grid_toggle_step(col, row);
            }
            Action::GridColumnAdd => self.grid_append_column(),
            Action::GridColumnRemove => self.grid_remove_last_column(),
            Action::GridColumnPick(col) => self.grid_open_picker(col),
            Action::GridPickColumn(idx) => self.grid_apply_picker(idx),
            Action::GridPickCancel => {
                self.dialog = None;
            }
            Action::GridPalette(ins) => self.grid_select_palette(ins),
            Action::GridPaletteOff => self.grid_choose_palette_off(),
            Action::GridNotePickerOpen => self.grid_open_note_picker(),
            Action::GridNoteSelect(note) => self.grid_note_select(note),
            Action::GridNoteAuto => self.grid_note_auto(),
            Action::GridNoteRootStep(delta) => self.grid_note_root_step(delta),
            Action::GridNoteScaleStep(delta) => self.grid_note_scale_step(delta),
            Action::GridNoteScaleMenu => self.grid_note_scale_menu_toggle(),
            Action::GridNoteScaleSelect(idx) => self.grid_note_scale_select(idx),
            Action::GridNoteOctStep(delta) => self.grid_note_oct_step(delta),
            Action::GridFxOpen => self.open_grid_fx_assist(),
            Action::GridColumnRoot => self.grid_toggle_root_latch(),
            Action::GridPaintVelocityStep(delta) => self.grid_velocity_stepper(delta),
            Action::GridPagePrev => self.grid_page_step(-1),
            Action::GridPageNext => self.grid_page_step(1),
            Action::GridPageSelect(page) => self.grid_page_header_click(page),
            Action::GridGenApply => self.grid_generate_apply(),
            Action::GridGenCancel => {
                self.dialog = None;
                self.set_status("GRID generator closed");
            }
            Action::GridGenAdjust(field, delta) => self.grid_gen_adjust_field(field, delta),
            other => return Err(other),
        }
        Ok(())
    }
}
