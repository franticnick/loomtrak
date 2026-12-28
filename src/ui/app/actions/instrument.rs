//! Instrument editor, layers, Sound Lab and starter-kit actions.

use super::*;

impl App {
    pub(super) fn handle_instrument_action(&mut self, action: Action) -> Result<(), Action> {
        match action {
            Action::InstrumentExtend(idx) => self.extend_instrument_selection(idx),
            Action::InstrumentTogglePick(idx) => self.toggle_instrument_pick(idx),
            Action::OpenSoundLab => self.open_sound_lab(),
            Action::SoundLabSelectPreset(idx) => self.sound_lab_select_preset(idx),
            Action::SoundLabSelectModel(idx) => self.sound_lab_select_model(idx),
            Action::SoundLabInit => self.sound_lab_init(),
            Action::SoundLabStep(param, delta) => self.sound_lab_step(param, delta),
            Action::SoundLabPreview => self.sound_lab_preview(),
            Action::SoundLabReseed => self.sound_lab_reseed(),
            Action::SoundLabAdd | Action::SoundLabApply => self.sound_lab_apply_primary(),
            Action::SoundLabReplace => self.sound_lab_save_as_new(),
            Action::SoundLabSaveAsNew => self.sound_lab_save_as_new(),
            Action::SoundLabSavePreset => self.sound_lab_open_save_preset(),
            Action::SoundLabSavePresetConfirm => self.sound_lab_confirm_save_preset(),
            Action::SoundLabSavePresetCancel => self.sound_lab_cancel_save_preset(),
            Action::SoundLabAddLayer => self.sound_lab_add_layer(),
            Action::SoundLabResetToNew => self.sound_lab_reset_to_new(),
            Action::SoundLabStartAddSample => self.sound_lab_start_add_sample(),
            Action::SoundLabOpenSampleEditor => self.sound_lab_open_sample_editor(),
            Action::SoundLabCancel => {
                self.sound_lab_stop_preview();
                self.dialog = None;
                self.set_status("Sound Lab closed");
            }
            Action::RenameInstrument => self.open_rename_instrument(),
            Action::RenameSample => self.open_rename_sample(),
            Action::EnvSelect(kind) => {
                self.instrument_set_tab(0);
                self.env_edit = kind;
                self.env_point_sel = None;
            }
            Action::EnvToggle(kind, flag) => self.env_toggle_flag(kind, flag),
            Action::InstrumentTab(idx) => self.instrument_set_tab(idx),
            Action::NumFieldSelect(field) => {
                self.selected_field = Some(field);
                self.num_edit_undo_pushed = false;
                self.num_edit = Some(NumEditState {
                    field,
                    buffer: [' '; 8],
                    len: 0,
                });
            }
            Action::VibTypeCycle => {
                let ins_idx = (self.selected_instrument - 1) as usize;
                let __engine_arc = Arc::clone(&self.engine);
                let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                let before = eng.module.clone();
                let mut changed = false;
                if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                    ins.vibrato.kind = (ins.vibrato.kind + 1) & 3;
                    eng.module.modified = true;
                    changed = true;
                }
                drop(eng);
                if changed {
                    self.record_module_undo_labeled(before, "vibrato type");
                }
            }
            Action::OpenSelectedLayerEditor => self.open_selected_layer_editor(),
            Action::NewLayerTypeChoose(idx) => self.choose_new_layer_type(idx),
            Action::NewLayerRecord => self.open_audio_record_as_layer(),
            Action::OpenStarterLayerPicker => self.open_starter_layer_picker(),
            Action::StarterLayerAdd(idx) => self.add_starter_layer(idx),
            Action::StarterLayerSelect(idx) => self.starter_layer_select(idx),
            Action::StarterLayerPreview => self.starter_layer_preview_selected(),
            Action::StarterLayerCancel => self.close_starter_layer_picker(),
            Action::NewInstrument => self.new_instrument(),
            Action::OpenAddInstrument => self.open_add_instrument_dialog(),
            Action::InstrumentAddNew => {
                self.dialog = None;
                self.new_instrument();
            }
            Action::InstrumentAddSoundLab => {
                self.dialog = None;
                self.open_sound_lab_new_instrument();
            }
            Action::InstrumentAddWav => {
                self.dialog = None;
                self.open_import_new_instrument();
            }
            Action::InstrumentAddStarter => {
                self.dialog = None;
                self.request_load_starter_kit();
            }
            Action::InstrumentAddLoom3 => {
                self.dialog = None;
                self.open_add_loom3_instrument_picker();
            }
            Action::InstrumentAddKit(kit_idx) => {
                self.dialog = None;
                self.add_drum_kit_instruments(kit_idx);
            }
            Action::InstrumentAddCancel => {
                self.dialog = None;
            }
            Action::RemoveInstrument => self.request_remove_instrument(),
            Action::DuplicateInstrument => self.duplicate_instrument(),
            Action::MoveSampleNewInstrument => self.move_sample_to_new_instrument(),
            Action::LoadStarterKit => self.request_load_starter_kit(),
            other => return Err(other),
        }
        Ok(())
    }
}
