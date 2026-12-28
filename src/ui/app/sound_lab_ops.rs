//! `impl App` methods extracted from the monolithic app module.

use super::*;
use crate::ui::sound_lab::{SoundLabState, SoundLabTarget};
use minifb::Key;

impl App {
    fn first_free_instrument_slot(module: &Module) -> Option<usize> {
        (0..module.instruments.len().min(MAX_INSTRUMENTS))
            .find(|&i| module.instruments[i].is_unused_slot())
    }

    pub fn open_sound_lab(&mut self) {
        {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.stop_preview();
        }
        self.preview_active = false;
        self.sample_preview_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
        self.midi_keys_down.clear();
        self.midi_sustained.clear();
        self.midi_sustain = false;
        self.midi_active_note = None;

        let sel_ins = (self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8) - 1) as usize;
        let sel_smp = self.selected_sample;
        let preset = self.last_sound_lab_preset;
        let (state, opened_status) = {
            let eng = self.lock();
            let module = &eng.module;
            let ins = module.instruments.get(sel_ins);
            if let Some(patch) = ins.and_then(|i| i.sid) {
                let name = ins.map(|i| i.name.clone()).unwrap_or_default();
                (
                    SoundLabState::edit_sid(sel_ins, patch, name),
                    format!(
                        "Sound Lab: editing CHIPTUNE/SID patch in I{:02X} - Enter=apply Space=preview",
                        sel_ins + 1
                    ),
                )
            } else if let Some(smp) = ins.and_then(|i| i.samples.get(sel_smp)) {
                if let Some(recipe) = smp.generator.as_deref() {
                    (
                        SoundLabState::edit_sample(
                            sel_ins,
                            sel_smp,
                            recipe.clone(),
                            smp.name.clone(),
                        ),
                        format!(
                            "Sound Lab: editing sample S{:02X} of I{:02X} - Enter=apply Shift+Enter=save as new",
                            sel_smp + 1,
                            sel_ins + 1
                        ),
                    )
                } else {
                    (
                        SoundLabState::audio(sel_ins, sel_smp, smp.clone(), smp.name.clone()),
                        format!(
                            "Sound Lab: sample I{:02X}/S{:02X} is imported audio - use Sample editor or create a new sound",
                            sel_ins + 1,
                            sel_smp + 1
                        ),
                    )
                }
            } else {
                // Empty/unused instrument selected: create a new instrument in
                // that slot; otherwise allocate the first free slot.
                let target = if ins.is_some_and(|i| i.is_unused_slot()) {
                    Some(sel_ins)
                } else {
                    Self::first_free_instrument_slot(module)
                };
                let status = match target {
                    Some(t) => format!(
                        "Sound Lab: new instrument -> I{:02X} - Enter=create Space=preview",
                        t + 1
                    ),
                    None => "Sound Lab: all 128 instruments are in use".to_string(),
                };
                (SoundLabState::new_instrument(target, preset), status)
            }
        };
        self.dialog = Some(Dialog::SoundLab(state));
        self.set_status(opened_status);
    }

    /// Explicit "Add Instrument -> New Instrument in Sound Lab" path: always
    /// starts a new-instrument draft in a free slot regardless of the selected
    /// sample/instrument.
    pub fn open_sound_lab_new_instrument(&mut self) {
        {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.stop_preview();
        }
        self.preview_active = false;
        self.sample_preview_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
        self.midi_keys_down.clear();
        self.midi_sustained.clear();
        self.midi_sustain = false;
        self.midi_active_note = None;
        let sel_ins = (self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8) - 1) as usize;
        let target = {
            let eng = self.lock();
            if eng
                .module
                .instruments
                .get(sel_ins)
                .is_some_and(|i| i.is_unused_slot())
            {
                Some(sel_ins)
            } else {
                Self::first_free_instrument_slot(&eng.module)
            }
        };
        let state = SoundLabState::new_instrument(target, self.last_sound_lab_preset);
        self.dialog = Some(Dialog::SoundLab(state));
        let status = match target {
            Some(t) => format!(
                "Sound Lab: new instrument -> I{:02X} - Enter=create Space=preview",
                t + 1
            ),
            None => "Sound Lab: all 128 instruments are in use".to_string(),
        };
        self.set_status(status);
    }

    pub fn sound_lab_stop_preview(&mut self) {
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        eng.stop_raw_preview();
        self.preview_active = false;
        self.sample_preview_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
        self.midi_keys_down.clear();
        self.midi_active_note = None;
        self.acid_knob_drag = None;
    }

    pub fn sound_lab_select_preset(&mut self, idx: usize) {
        let selected = if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.select_preset(idx);
            if !st.target.is_audio() && st.custom_name().is_none() {
                Some(st.preset_index)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(pi) = selected {
            if pi < synth::preset_count() {
                self.last_sound_lab_preset = pi;
            }
            // Selecting a preset immediately auditions it so browsing the
            // list gives instant feedback.
            self.sound_lab_preview();
        } else {
            self.sound_lab_stop_preview();
        }
    }

    pub fn sound_lab_select_relative_preset(&mut self, dir: i32) {
        let selected = if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.select_relative_preset(dir);
            if !st.target.is_audio() && st.custom_name().is_none() {
                Some(st.preset_index)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(pi) = selected {
            if pi < synth::preset_count() {
                self.last_sound_lab_preset = pi;
            }
            self.sound_lab_preview();
        } else {
            self.sound_lab_stop_preview();
        }
    }

    pub fn sound_lab_open_save_preset(&mut self) {
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.prompt_save_custom_preset();
        }
    }

    pub fn sound_lab_confirm_save_preset(&mut self) {
        let result = if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            if st.commit_save_custom_preset() {
                Some((st.message.clone(), st.user_presets.clone()))
            } else {
                None
            }
        } else {
            None
        };
        if let Some((msg, presets)) = result {
            self.acid_presets = presets;
            self.set_status(msg);
        }
    }

    pub fn sound_lab_cancel_save_preset(&mut self) {
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.cancel_save_custom_preset();
        }
    }

    pub fn sound_lab_select_model(&mut self, model_idx: usize) {
        let Some(model) = synth::SoundModel::from_u8(model_idx as u8) else {
            return;
        };
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.select_model(model);
        }
        self.sound_lab_stop_preview();
    }

    pub fn sound_lab_init(&mut self) {
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            let model = st.model_tab;
            st.init_model(model);
        }
        self.sound_lab_stop_preview();
    }

    pub fn sound_lab_cycle_control(&mut self, dir: i32) {
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.cycle_control(dir);
        }
    }

    pub fn sound_lab_step(&mut self, param_idx: usize, delta: i32) {
        let acid_live = if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            let param = synth::SoundParam::from_index(param_idx);
            st.step_param(param, delta);
            (st.model() == synth::SoundModel::Acid && param != synth::SoundParam::AcidWave)
                .then_some(st.params.acid)
        } else {
            None
        };
        if let Some(patch) = acid_live {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.update_acid_preview_patch(patch);
        } else {
            self.sound_lab_stop_preview();
        }
    }

    pub fn sound_lab_step_active(&mut self, delta: i32) {
        let acid_live = if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            let is_wave = st
                .controls()
                .get(st.active_control)
                .is_some_and(|c| c.param == synth::SoundParam::AcidWave);
            st.step_active(delta);
            (st.model() == synth::SoundModel::Acid && !is_wave).then_some(st.params.acid)
        } else {
            None
        };
        if let Some(patch) = acid_live {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.update_acid_preview_patch(patch);
        } else {
            self.sound_lab_stop_preview();
        }
    }

    pub fn sound_lab_reseed(&mut self) {
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.reseed();
        }
        self.sound_lab_stop_preview();
    }

    pub fn sound_lab_preview_note(&mut self, note: u8) {
        enum Audition {
            Sid(crate::model::SidPatch),
            Acid(crate::model::AcidPatch),
            Raw(Sample),
        }
        let audition = {
            let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() else {
                return;
            };
            if st.target.is_audio() {
                Audition::Raw(st.preview_sample().clone())
            } else if st.model() == synth::SoundModel::Sid {
                Audition::Sid(st.params.sid)
            } else if st.model() == synth::SoundModel::Acid {
                Audition::Acid(st.params.acid)
            } else {
                Audition::Raw(synth::generate_sound(&st.params, st.preset_name()))
            }
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        match audition {
            Audition::Sid(patch) => {
                eng.preview_sid_patch(patch, note, None);
            }
            Audition::Acid(patch) => {
                eng.preview_acid_patch(patch, note, None);
            }
            Audition::Raw(sample) => {
                eng.preview_raw_sample(sample, note);
            }
        }
    }

    pub fn sound_lab_preview(&mut self) {
        let note = 1 + self.octave.min(7) * 12;
        self.sound_lab_preview_note(note);
    }

    /// Audition the current Sound Lab draft with a tracker piano key
    /// (`Z S X D C V G B H N J M` / `Q 2 W 3 E R 5 T 6 Y 7 U`) at the
    /// current pattern octave. The key-up path stops it via preview hold
    /// cleanup, matching Pattern/Sample keyboard auditioning.
    pub fn sound_lab_preview_piano_key(&mut self, key: Key) -> bool {
        let Some(semi) = crate::ui::input::piano_key_semitone(key) else {
            return false;
        };
        let raw = 1 + self.octave.min(7) as i32 * 12 + semi;
        if raw > 96 {
            return false;
        }
        let note = raw as u8;
        self.sound_lab_preview_note(note);
        self.sample_preview_active = false;
        self.preview_active = true;
        self.preview_note = Some(note);
        self.midi_preview_owned = false;
        true
    }

    fn sound_lab_fail(&mut self, msg: impl Into<String>) {
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.message = msg.into();
        }
    }

    /// Create or apply the current draft depending on the dialog context.
    pub fn sound_lab_apply_primary(&mut self) {
        let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() else {
            return;
        };
        let target = st.target;
        match target {
            SoundLabTarget::Audio { .. } => self.sound_lab_open_sample_editor(),
            SoundLabTarget::New { instrument } => self.sound_lab_create_new(instrument),
            SoundLabTarget::NewSample { instrument } => {
                self.sound_lab_add_generated_sample(instrument, true)
            }
            SoundLabTarget::EditSample { instrument, sample } => {
                self.sound_lab_edit_sample(instrument, sample)
            }
            SoundLabTarget::EditSid { instrument } => self.sound_lab_edit_sid(instrument),
        }
    }

    fn sound_lab_create_new(&mut self, target: Option<usize>) {
        let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() else {
            return;
        };
        let preset_name = st.preset_name().to_string();
        let model = st.model();
        let params = st.params.clone();
        let patch = st.params.sid;
        let Some(ins_idx) = target else {
            self.sound_lab_fail("All 128 instruments are in use - free a slot first");
            return;
        };
        let ins_idx = ins_idx.min(MAX_INSTRUMENTS - 1);
        let before = {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.stop_raw_preview();
            if eng
                .module
                .instruments
                .get(ins_idx)
                .is_none_or(|ins| !ins.is_unused_slot())
            {
                drop(eng);
                self.sound_lab_fail(format!(
                    "Slot I{:02X} is no longer free - choose New Instrument again",
                    ins_idx + 1
                ));
                return;
            }
            let snapshot = eng.module.clone();
            let mut ins = Instrument::default();
            if model == synth::SoundModel::Sid {
                crate::sid::install_patch(&mut ins, patch, &preset_name);
            } else {
                let sample = synth::generate_sound(&params, &preset_name);
                ins.name = preset_name.chars().take(22).collect();
                ins.sample_map = [0; 96];
                ins.samples.push(sample);
            }
            if let Some(slot) = eng.module.instruments.get_mut(ins_idx) {
                *slot = ins;
            }
            eng.module.modified = true;
            snapshot
        };
        self.record_module_undo_labeled(
            before,
            if model == synth::SoundModel::Sid {
                "Sound Lab create SID"
            } else {
                "Sound Lab create instrument"
            },
        );
        self.dialog = None;
        self.apply_instrument_selection((ins_idx + 1) as u8);
        self.selected_sample = 0;
        self.wave_sel = None;
        self.env_point_sel = None;
        self.selected_field = None;
        self.num_edit = None;
        self.set_status(format!(
            "Created '{}' in I{:02X} ({})",
            preset_name,
            ins_idx + 1,
            if model == synth::SoundModel::Sid {
                "live CHIPTUNE/SID"
            } else {
                "Sound Lab instrument"
            }
        ));
    }

    fn sound_lab_edit_sid(&mut self, ins_idx: usize) {
        let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() else {
            return;
        };
        let preset_name = st.preset_name().to_string();
        let patch = st.params.sid;
        let before = {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.stop_raw_preview();
            let Some(ins) = eng.module.instruments.get(ins_idx).cloned() else {
                drop(eng);
                self.sound_lab_fail("Target instrument no longer exists");
                return;
            };
            if ins.sid.is_none() {
                drop(eng);
                self.sound_lab_fail("Target instrument is no longer a SID instrument");
                return;
            }
            let snapshot = eng.module.clone();
            let name = if ins.name.trim().is_empty() {
                preset_name.clone()
            } else {
                ins.name.clone()
            };
            let mut updated = ins;
            crate::sid::install_patch(&mut updated, patch, &name);
            if let Some(slot) = eng.module.instruments.get_mut(ins_idx) {
                *slot = updated;
            }
            eng.module.modified = true;
            snapshot
        };
        self.record_module_undo_labeled(before, "Sound Lab edit SID");
        self.dialog = None;
        self.set_status(format!(
            "Updated CHIPTUNE/SID patch in I{:02X}",
            ins_idx + 1
        ));
    }

    fn sound_lab_edit_sample(&mut self, ins_idx: usize, smp_idx: usize) {
        let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() else {
            return;
        };
        let preset_name = st.preset_name().to_string();
        let params = st.params.clone();
        let before = {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.stop_raw_preview();
            let Some(existing) = eng
                .module
                .instruments
                .get(ins_idx)
                .and_then(|ins| ins.samples.get(smp_idx))
                .cloned()
            else {
                drop(eng);
                self.sound_lab_fail("Target sample no longer exists");
                return;
            };
            let snapshot = eng.module.clone();
            let mut generated = synth::generate_sound(&params, &preset_name);
            if !existing.name.trim().is_empty() {
                generated.name = existing.name;
            }
            generated.volume = existing.volume;
            generated.finetune = existing.finetune;
            generated.panning = existing.panning;
            generated.rel_note = existing.rel_note;
            generated.bits = existing.bits;
            generated.generator = Some(Box::new(params));
            if let Some(smp) = eng
                .module
                .instruments
                .get_mut(ins_idx)
                .and_then(|ins| ins.samples.get_mut(smp_idx))
            {
                *smp = generated;
            }
            eng.module.modified = true;
            snapshot
        };
        self.record_module_undo_labeled(before, "Sound Lab edit sample");
        self.dialog = None;
        self.wave_sel = None;
        self.set_status(format!(
            "Updated sample S{:02X} of I{:02X}",
            smp_idx + 1,
            ins_idx + 1
        ));
    }

    fn sound_lab_add_generated_sample(&mut self, ins_idx: usize, close: bool) {
        let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() else {
            return;
        };
        let preset_name = st.preset_name().to_string();
        let params = st.params.clone();
        let model = st.model();
        let sample = synth::generate_sound(&params, &preset_name);
        let (before, idx) = {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.stop_raw_preview();
            let Some(ins) = eng.module.instruments.get(ins_idx) else {
                drop(eng);
                self.sound_lab_fail("Target instrument no longer exists");
                return;
            };
            let legacy_sid = ins.sid.is_some();
            if !legacy_sid && ins.samples.len() >= MAX_SAMPLES_PER_INSTRUMENT {
                drop(eng);
                self.sound_lab_fail("Instrument already has 16 layers - delete one first");
                return;
            }
            let snapshot = eng.module.clone();
            if legacy_sid {
                super::layers::convert_legacy_sid_to_layer_locked(&mut eng.module, ins_idx);
            }
            let slot = {
                let Some(ins) = eng.module.instruments.get_mut(ins_idx) else {
                    drop(eng);
                    self.sound_lab_fail("Target instrument no longer exists");
                    return;
                };
                if ins.samples.len() >= MAX_SAMPLES_PER_INSTRUMENT {
                    drop(eng);
                    self.sound_lab_fail("Instrument already has 16 layers - delete one first");
                    return;
                }
                let slot = ins.samples.len();
                let sample_name = preset_name.chars().take(22).collect::<String>();
                let mut sample = sample;
                sample.name = sample_name.clone();
                ins.samples.push(sample);
                if slot == 0 {
                    ins.sample_map = [0; 96];
                }
                if ins.name.is_empty() {
                    ins.name = sample_name;
                }
                slot
            };
            eng.module.modified = true;
            (snapshot, slot)
        };
        self.record_module_undo_labeled(
            before,
            if model == synth::SoundModel::Sid {
                "Sound Lab add SID layer"
            } else {
                "Sound Lab add layer"
            },
        );
        if close {
            self.dialog = None;
            self.apply_instrument_selection((ins_idx + 1) as u8);
            self.selected_sample = idx;
            self.wave_sel = None;
            let kind = if model == synth::SoundModel::Sid {
                "SID"
            } else {
                model.label()
            };
            if idx > 0 {
                self.set_status(format!(
                    "Added '{}' {} layer S{:02X} to I{:02X} - map it in LAYER MAP or MAP ALL",
                    preset_name,
                    kind,
                    idx + 1,
                    ins_idx + 1
                ));
            } else {
                self.set_status(format!(
                    "Added '{}' {} layer (mapped to all notes)",
                    preset_name, kind
                ));
            }
        }
    }

    /// Save the current edit draft as a new instrument in a free slot.
    pub fn sound_lab_save_as_new(&mut self) {
        let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() else {
            return;
        };
        if !st.target.is_edit() {
            self.sound_lab_apply_primary();
            return;
        }
        let preset_name = st.preset_name().to_string();
        let model = st.model();
        let params = st.params.clone();
        let patch = st.params.sid;
        let target = {
            let eng = self.lock();
            Self::first_free_instrument_slot(&eng.module)
        };
        let Some(ins_idx) = target else {
            self.sound_lab_fail("All 128 instruments are in use - free a slot first");
            return;
        };
        let before = {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.stop_raw_preview();
            let snapshot = eng.module.clone();
            let mut ins = Instrument::default();
            if model == synth::SoundModel::Sid {
                crate::sid::install_patch(&mut ins, patch, &preset_name);
            } else {
                let sample = synth::generate_sound(&params, &preset_name);
                ins.name = preset_name.chars().take(22).collect();
                ins.sample_map = [0; 96];
                ins.samples.push(sample);
            }
            if let Some(slot) = eng.module.instruments.get_mut(ins_idx) {
                *slot = ins;
            }
            eng.module.modified = true;
            snapshot
        };
        self.record_module_undo_labeled(before, "Sound Lab save as new");
        self.dialog = None;
        self.apply_instrument_selection((ins_idx + 1) as u8);
        self.selected_sample = 0;
        self.wave_sel = None;
        self.status = None;
        self.set_status(format!(
            "Saved '{}' as new instrument I{:02X}",
            preset_name,
            ins_idx + 1
        ));
    }

    /// Append the current generated sound as a new layer/sample in the
    /// instrument being edited.
    pub fn sound_lab_add_layer(&mut self) {
        let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() else {
            return;
        };
        match st.target {
            SoundLabTarget::EditSample { instrument, .. }
            | SoundLabTarget::NewSample { instrument } => {
                self.sound_lab_add_generated_sample(instrument, true)
            }
            _ => {
                self.sound_lab_fail("Layers can only be added while editing an instrument sample");
            }
        }
    }

    pub fn sound_lab_reset_to_new(&mut self) {
        let target = {
            let eng = self.lock();
            Self::first_free_instrument_slot(&eng.module)
        };
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.start_new_instrument(target);
        }
        self.sound_lab_stop_preview();
        let msg = match target {
            Some(t) => format!("Sound Lab: new instrument -> I{:02X}", t + 1),
            None => "Sound Lab: all 128 instruments are in use".to_string(),
        };
        self.set_status(msg);
    }

    pub fn sound_lab_start_add_sample(&mut self) {
        let instrument = match self.dialog.as_ref() {
            Some(Dialog::SoundLab(st)) => match st.target {
                SoundLabTarget::Audio { instrument, .. } => instrument,
                _ => return,
            },
            _ => return,
        };
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.start_add_sample(instrument);
        }
        self.sound_lab_stop_preview();
        self.set_status(format!(
            "Sound Lab: add generated sample to I{:02X}",
            instrument + 1
        ));
    }

    pub fn sound_lab_open_sample_editor(&mut self) {
        let target = match self.dialog.as_ref() {
            Some(Dialog::SoundLab(st)) => st.target,
            _ => return,
        };
        if let SoundLabTarget::Audio { instrument, sample } = target {
            self.sound_lab_stop_preview();
            self.dialog = None;
            self.screen = Screen::Sample;
            self.apply_instrument_selection((instrument + 1) as u8);
            self.selected_sample = sample;
            self.set_status(format!(
                "Sample editor: I{:02X} S{:02X} (imported audio has no Sound Lab recipe)",
                instrument + 1,
                sample + 1
            ));
        }
    }
}
