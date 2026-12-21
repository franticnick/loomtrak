//! `impl App` methods extracted from the monolithic app module.

use super::*;

impl App {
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
        let state = SoundLabState::new(self.last_sound_lab_preset);
        self.dialog = Some(Dialog::SoundLab(state));
        self.set_status("Sound Lab: Up/Dn preset Tab field Space preview Enter add");
    }

    pub fn sound_lab_stop_preview(&mut self) {
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        eng.stop_raw_preview();
        self.midi_keys_down.clear();
        self.midi_active_note = None;
    }

    pub fn sound_lab_select_preset(&mut self, idx: usize) {
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.select_preset(idx);
        }
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() {
            self.last_sound_lab_preset = st.preset_index;
        }
        self.sound_lab_stop_preview();
    }

    pub fn sound_lab_cycle_control(&mut self, dir: i32) {
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.cycle_control(dir);
        }
    }

    pub fn sound_lab_step(&mut self, param_idx: usize, delta: i32) {
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            let param = synth::SoundParam::from_index(param_idx);
            st.step_param(param, delta);
        }
        self.sound_lab_stop_preview();
    }

    pub fn sound_lab_step_active(&mut self, delta: i32) {
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.step_active(delta);
        }
        self.sound_lab_stop_preview();
    }

    pub fn sound_lab_reseed(&mut self) {
        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
            st.reseed();
        }
        self.sound_lab_stop_preview();
    }

    pub fn sound_lab_preview_note(&mut self, note: u8) {
        let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() else {
            return;
        };
        let sample = synth::generate_sound(&st.params, st.preset_name());
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        eng.preview_raw_sample(sample, note);
    }

    pub fn sound_lab_preview(&mut self) {
        let note = 1 + self.octave.min(7) * 12;
        self.sound_lab_preview_note(note);
    }

    pub fn sound_lab_apply(&mut self, replace: bool) {
        let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() else {
            return;
        };
        let preset_name = st.preset_name();
        let sample = synth::generate_sound(&st.params, preset_name);
        let ins_idx = (self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8) - 1) as usize;
        let mut added_idx: Option<usize> = None;
        let mut error: Option<String> = None;
        let mut before: Option<Module> = None;
        {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.stop_raw_preview();
            match eng.module.instruments.get(ins_idx).map(|i| i.samples.len()) {
                None => error = Some("No selected instrument".into()),
                Some(count) if replace && self.selected_sample >= count => {
                    error = Some(format!(
                        "Instrument {:02X} has no sample {} to replace - use Add Sample",
                        ins_idx + 1,
                        self.selected_sample + 1
                    ));
                }
                Some(count) if !replace && count >= MAX_SAMPLES_PER_INSTRUMENT => {
                    error = Some(
                        "Instrument already has 16 samples - replace or delete one first".into(),
                    );
                }
                Some(_) => {
                    before = Some(eng.module.clone());
                    if replace {
                        let si = self.selected_sample;
                        if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                            ins.samples[si] = sample;
                            if ins.name.is_empty() {
                                ins.name = preset_name.chars().take(22).collect();
                            }
                        }
                    } else if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                        added_idx = ins.add_sample(sample);
                        if let Some(idx) = added_idx {
                            if idx == 0 {
                                ins.sample_map = [0; 96];
                            }
                            if ins.name.is_empty() {
                                ins.name = preset_name.chars().take(22).collect();
                            }
                        }
                    }
                    if added_idx.is_some() || replace {
                        eng.module.modified = true;
                    } else {
                        error = Some("Could not add sample to instrument".into());
                        before = None;
                    }
                }
            }
        }
        if let Some(msg) = error {
            if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
                st.message = msg;
            }
            return;
        }
        if let Some(before) = before {
            self.record_module_undo_labeled(
                before,
                if replace {
                    "Sound Lab replace"
                } else {
                    "Sound Lab add"
                },
            );
        }
        self.dialog = None;
        if let Some(idx) = added_idx {
            self.selected_sample = idx;
        }
        self.wave_sel = None;
        if let Some(idx) = added_idx {
            if idx > 0 {
                self.set_status(format!(
                    "Added '{}' as sample {:02X} - use SAMPLE MAP or MAP ALL to assign notes",
                    preset_name, idx
                ));
            } else {
                self.set_status(format!(
                    "Added sample '{}' (mapped to all notes)",
                    preset_name
                ));
            }
        } else {
            self.set_status(format!("Replaced sample '{}'", preset_name));
        }
    }
}
