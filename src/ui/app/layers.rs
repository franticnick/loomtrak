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

    /// Sidebar instrument double-click: jump from the instrument list straight
    /// into sound editing. A single generator/SID layer opens Sound Lab, a
    /// single audio layer opens the Sample editor, an empty slot opens the New
    /// Layer chooser, and a multi-layer instrument opens the F3 layer hub.
    pub fn open_instrument_sound_editor(&mut self) {
        let ins_num = self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8);
        let ins_idx = (ins_num - 1) as usize;
        let (legacy_sid, sample_count) = {
            let eng = self.lock();
            let Some(ins) = eng.module.instruments.get(ins_idx) else {
                return;
            };
            (ins.sid.is_some(), ins.samples.len())
        };
        self.stop_preview_if_active();
        self.screen = Screen::Instrument;
        if legacy_sid {
            self.open_sound_lab();
            return;
        }
        match sample_count {
            0 => {
                self.set_status(format!(
                    "Instrument I{:02X} has no layers - choose a layer type",
                    ins_num
                ));
                self.open_new_layer_dialog();
            }
            1 => {
                self.select_sample(0);
                self.open_layer_editor(0);
            }
            n => {
                self.select_sample(self.selected_sample.min(n.saturating_sub(1)));
                self.set_status(format!(
                    "Instrument I{:02X} sound: {} layers - double-click a layer or press Enter to edit",
                    ins_num, n
                ));
            }
        }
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
            scroll: 0,
        }));
    }

    fn starter_layer_scroll_to(&mut self, idx: usize) {
        let n = crate::starter::STARTER_KIT_COUNT.max(1);
        let visible = STARTER_LAYER_VISIBLE;
        let max_scroll = n.saturating_sub(visible);
        if let Some(Dialog::StarterLayerPicker(st)) = self.dialog.as_mut() {
            if idx < st.scroll {
                st.scroll = idx;
            } else if idx >= st.scroll + visible {
                st.scroll = idx + 1 - visible;
            }
            st.scroll = st.scroll.min(max_scroll);
        }
    }

    /// Preview a Starter Kit sound through the engine's raw-sample voice
    /// without modifying the song. Stops any previous preview first.
    pub fn starter_layer_preview(&mut self, idx: usize) {
        let kit = crate::starter::build_starter_instruments();
        let Some(ins) = kit.get(idx) else {
            return;
        };
        let sound_name = ins.name.clone();
        let Some(sample) = ins.samples.first().cloned() else {
            return;
        };
        let started = {
            let mut eng = self.lock();
            eng.stop_preview();
            eng.preview_raw_sample(sample, 49);
            eng.raw_preview_active()
        };
        if started {
            self.preview_active = false;
            self.sample_preview_active = false;
            self.pattern_preview_active = false;
            self.slice_preview = None;
            self.preview_note = None;
            self.midi_preview_owned = false;
            self.midi_active_note = None;
            self.set_status(format!(
                "Starter Kit preview: {:02} {} - Enter/ADD LAYER adds it, Esc closes",
                idx + 1,
                sound_name
            ));
        }
    }

    /// Click/arrow selection in the Starter Kit picker: select, scroll into
    /// view, and audition the sound (Enter/ADD LAYER is still required to add).
    pub fn starter_layer_select(&mut self, idx: usize) {
        let n = crate::starter::STARTER_KIT_COUNT.max(1);
        let idx = idx.min(n - 1);
        if let Some(Dialog::StarterLayerPicker(st)) = self.dialog.as_mut() {
            st.selected = idx;
        }
        self.starter_layer_scroll_to(idx);
        self.starter_layer_preview(idx);
    }

    /// Move the picker selection by `delta` rows with wraparound (keys/wheel).
    pub fn starter_layer_move(&mut self, delta: i32) {
        let Some(Dialog::StarterLayerPicker(st)) = self.dialog.as_ref() else {
            return;
        };
        let cur = st.selected as i32;
        let n = crate::starter::STARTER_KIT_COUNT.max(1) as i32;
        let next = (cur + delta).rem_euclid(n) as usize;
        self.starter_layer_select(next);
    }

    /// Replay the selected Starter Kit sound preview (Space / PREVIEW button).
    pub fn starter_layer_preview_selected(&mut self) {
        let Some(Dialog::StarterLayerPicker(st)) = self.dialog.as_ref() else {
            return;
        };
        let idx = st.selected;
        self.starter_layer_preview(idx);
    }

    /// Close the Starter Kit picker, stopping any audition.
    pub fn close_starter_layer_picker(&mut self) {
        {
            let mut eng = self.lock();
            eng.stop_preview();
        }
        if matches!(self.dialog, Some(Dialog::StarterLayerPicker(_))) {
            self.dialog = None;
            self.set_status("Starter Kit layer picker closed");
        }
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
