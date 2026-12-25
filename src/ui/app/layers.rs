//! Instrument layer actions: New-layer type chooser, double-click layer editor
//! routing and legacy SID-patch to SID-layer conversion.

use super::*;

/// Convert a legacy instrument-level SID patch into a normal SID sample layer
/// (Sample.generator with SoundModel::Sid) so it can coexist with audio and
/// generated layers. Caller owns snapshot/undo bookkeeping.
pub(super) fn convert_legacy_sid_to_layer_locked(module: &mut Module, ins_idx: usize) -> bool {
    let Some(ins) = module.instruments.get_mut(ins_idx) else {
        return false;
    };
    let Some(patch) = ins.sid.take() else {
        return false;
    };
    let name = if ins.name.is_empty() {
        "SID".to_string()
    } else {
        ins.name.chars().take(16).collect()
    };
    let mut params = synth::SoundParams::defaults(synth::SoundModel::Sid);
    params.sid = patch;
    let mut sample = synth::generate_sound(&params, &format!("{name} SID"));
    sample.name = "SID Layer".into();
    ins.samples.clear();
    ins.sample_map = [0; 96];
    ins.samples.push(sample);
    module.modified = true;
    true
}

impl App {
    pub fn open_new_layer_dialog(&mut self) {
        let has_slot = {
            let eng = self.lock();
            let ins_idx = (self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8) - 1) as usize;
            eng.module
                .instruments
                .get(ins_idx)
                .is_some_and(|ins| ins.samples.len() < MAX_SAMPLES_PER_INSTRUMENT)
        };
        if !has_slot {
            self.set_status("Instrument already has 16 layers");
            return;
        }
        self.stop_preview_if_active();
        self.dialog = Some(Dialog::NewLayerType);
    }

    /// Choose Synth/Drum/FX/SID in the New Layer dialog and open the matching
    /// layer editor (Sound Lab modal in "add layer" mode, starting from INIT).
    pub fn choose_new_layer_type(&mut self, idx: usize) {
        let model = match idx {
            0 => synth::SoundModel::Synth,
            1 => synth::SoundModel::Drum,
            2 => synth::SoundModel::Fx,
            3 => synth::SoundModel::Sid,
            4 => synth::SoundModel::Acid,
            _ => return,
        };
        let ins_idx = (self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8) - 1) as usize;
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
        let mut state = SoundLabState::new_sample_with_model(ins_idx, model);
        state.select_model(model);
        self.dialog = Some(Dialog::SoundLab(state));
        self.set_status(format!(
            "New {} layer in I{:02X} - adjust parameters, Space preview, Enter add",
            model.label(),
            ins_idx + 1
        ));
    }

    /// Open the correct editor for a layer row (double-click or F4 shortcut):
    /// SID/generator layers open Sound Lab in edit mode; audio samples open the
    /// sample editor child view.
    pub fn open_layer_editor(&mut self, sample_idx: usize) {
        let ins_idx = (self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8) - 1) as usize;
        let (legacy_sid, has_sample, has_generator) = {
            let eng = self.lock();
            let Some(ins) = eng.module.instruments.get(ins_idx) else {
                return;
            };
            let smp = ins.samples.get(sample_idx);
            (
                ins.sid.is_some(),
                smp.is_some(),
                smp.is_some_and(|s| s.generator.is_some()),
            )
        };
        if legacy_sid {
            self.open_sound_lab();
            return;
        }
        if !has_sample {
            return;
        }
        self.select_sample(sample_idx);
        if has_generator {
            self.open_sound_lab();
        } else {
            self.stop_preview_if_active();
            self.wave_sel = None;
            self.selected_field = None;
            self.num_edit = None;
            self.screen = Screen::Sample;
            self.set_status(format!(
                "Sample editor: I{:02X} layer {:02X} - F3 returns to layers",
                ins_idx + 1,
                sample_idx + 1
            ));
        }
    }

    /// Single click selects/previews a layer; a second click within 400 ms
    /// opens that layer's editor.
    pub fn click_layer_row(&mut self, idx: usize) {
        if self.selected_instrument_group.is_some() {
            self.selected_instrument_group = None;
        }
        let now = Instant::now();
        let double = self
            .last_layer_click
            .take()
            .is_some_and(|(i, t)| i == idx && now.duration_since(t) <= Duration::from_millis(400));
        if double {
            self.open_layer_editor(idx);
            return;
        }
        self.last_layer_click = Some((idx, now));
        self.select_sample(idx);
        self.start_sample_preview();
    }

    pub fn open_selected_layer_editor(&mut self) {
        self.open_layer_editor(self.selected_sample);
    }

    pub fn open_starter_layer_picker(&mut self) {
        let has_room = {
            let eng = self.lock();
            let ins_idx = (self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8) - 1) as usize;
            eng.module.instruments.get(ins_idx).is_some_and(|ins| {
                ins.sid.is_some() || ins.samples.len() < MAX_SAMPLES_PER_INSTRUMENT
            })
        };
        if !has_room {
            self.set_status("Instrument already has 16 layers");
            return;
        }
        self.stop_preview_if_active();
        self.dialog = Some(Dialog::StarterLayerPicker(StarterLayerState {
            selected: 0,
        }));
    }

    /// Add one Starter Kit sound as an ordinary audio layer in the selected
    /// instrument (mixed with existing layers; legacy SID patches convert).
    pub fn add_starter_layer(&mut self, kit_idx: usize) {
        let kit = crate::starter::build_starter_instruments();
        let Some(kit_ins) = kit.get(kit_idx) else {
            return;
        };
        let sound_name = kit_ins.name.clone();
        let Some(mut sample) = kit_ins.samples.first().cloned() else {
            return;
        };
        sample.name = sound_name.chars().take(22).collect();
        let ins_idx = (self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8) - 1) as usize;
        let result = {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.stop_preview();
            let Some(ins) = eng.module.instruments.get(ins_idx) else {
                drop(eng);
                self.set_status("Target instrument no longer exists");
                return;
            };
            let legacy = ins.sid.is_some();
            if !legacy && ins.samples.len() >= MAX_SAMPLES_PER_INSTRUMENT {
                drop(eng);
                self.set_status("Instrument already has 16 layers - delete one first");
                return;
            }
            let before = eng.module.clone();
            if legacy {
                convert_legacy_sid_to_layer_locked(&mut eng.module, ins_idx);
            }
            let slot = {
                let Some(ins) = eng.module.instruments.get_mut(ins_idx) else {
                    return;
                };
                if ins.samples.len() >= MAX_SAMPLES_PER_INSTRUMENT {
                    drop(eng);
                    self.set_status("Instrument already has 16 layers - delete one first");
                    return;
                }
                let slot = ins.samples.len();
                ins.samples.push(sample);
                if slot == 0 {
                    ins.sample_map = [0; 96];
                }
                if ins.name.is_empty() {
                    ins.name = sound_name.chars().take(22).collect();
                }
                slot
            };
            eng.module.modified = true;
            (before, slot)
        };
        let (before, slot) = result;
        self.record_module_undo_labeled(before, "add Starter Kit layer");
        self.dialog = None;
        self.apply_instrument_selection((ins_idx + 1) as u8);
        self.selected_sample = slot;
        self.wave_sel = None;
        self.set_status(if slot > 0 {
            format!(
                "Added Starter Kit '{}' as layer S{:02X} of I{:02X} - map in SAMPLE MAP or MAP ALL",
                sound_name,
                slot + 1,
                ins_idx + 1
            )
        } else {
            format!("Added Starter Kit '{sound_name}' (mapped to all notes)")
        });
    }

    /// Clamp selection after switching to the Instrument/child sample editor.
    pub fn sync_selected_layer(&mut self) {
        let n = {
            let eng = self.lock();
            let ins_idx = (self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8) - 1) as usize;
            eng.module
                .instruments
                .get(ins_idx)
                .map(|ins| ins.samples.len())
                .unwrap_or(0)
        };
        if n == 0 {
            self.selected_sample = 0;
        } else if self.selected_sample >= n {
            self.selected_sample = n - 1;
        }
    }
}
