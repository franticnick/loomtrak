//! `impl App` methods extracted from the monolithic app module.

use super::*;

impl App {
    pub fn active_env<'a>(&self, ins: &'a Instrument) -> &'a Envelope {
        match self.env_edit {
            EnvKind::Vol => &ins.vol_env,
            EnvKind::Pan => &ins.pan_env,
        }
    }

    pub fn active_env_mut<'a>(&self, ins: &'a mut Instrument) -> &'a mut Envelope {
        match self.env_edit {
            EnvKind::Vol => &mut ins.vol_env,
            EnvKind::Pan => &mut ins.pan_env,
        }
    }

    pub fn num_field_value(&self, eng: &Engine, field: NumField) -> i32 {
        let ins_idx = (self.selected_instrument.max(1) - 1) as usize;
        let Some(ins) = eng.module.instruments.get(ins_idx) else {
            return 0;
        };
        let smp = ins.samples.get(self.selected_sample);
        match field {
            NumField::VolSustain => ins.vol_env.sustain as i32,
            NumField::VolLoopStart => ins.vol_env.loop_start as i32,
            NumField::VolLoopEnd => ins.vol_env.loop_end as i32,
            NumField::PanSustain => ins.pan_env.sustain as i32,
            NumField::PanLoopStart => ins.pan_env.loop_start as i32,
            NumField::PanLoopEnd => ins.pan_env.loop_end as i32,
            NumField::Fadeout => ins.fadeout as i32,
            NumField::VibType => ins.vibrato.kind as i32,
            NumField::VibSweep => ins.vibrato.sweep as i32,
            NumField::VibDepth => ins.vibrato.depth as i32,
            NumField::VibRate => ins.vibrato.rate as i32,
            NumField::SmpVolume => smp.map(|s| s.volume as i32).unwrap_or(0),
            NumField::SmpFinetune => smp.map(|s| s.finetune as i32).unwrap_or(0),
            NumField::SmpPanning => smp.map(|s| s.panning as i32).unwrap_or(0),
            NumField::SmpRelNote => smp.map(|s| s.rel_note as i32).unwrap_or(0),
            NumField::SmpLoopStart => smp.map(|s| s.loop_start as i32).unwrap_or(0),
            NumField::SmpLoopLength => smp.map(|s| s.loop_length as i32).unwrap_or(0),
        }
    }

    /// Apply a raw numeric entry (value already parsed according to field format).
    pub fn set_num_field(&mut self, eng: &mut Engine, field: NumField, value: i32) {
        let ins_idx = (self.selected_instrument.max(1) - 1) as usize;
        let sample_idx = self.selected_sample;
        let Some(ins) = eng.module.instruments.get_mut(ins_idx) else {
            return;
        };
        let mut changed = true;
        match field {
            NumField::VolSustain => {
                let last = ins.vol_env.points.len().saturating_sub(1) as i32;
                ins.vol_env.sustain = value.clamp(0, last.max(0)) as u8;
            }
            NumField::VolLoopStart => {
                let last = ins.vol_env.points.len().saturating_sub(1) as i32;
                let v = value.clamp(0, last.max(0)) as u8;
                ins.vol_env.loop_start = v;
                if ins.vol_env.loop_end < v {
                    ins.vol_env.loop_end = v;
                }
            }
            NumField::VolLoopEnd => {
                let last = ins.vol_env.points.len().saturating_sub(1) as i32;
                let v = value.clamp(0, last.max(0)) as u8;
                ins.vol_env.loop_end = v.max(ins.vol_env.loop_start);
            }
            NumField::PanSustain => {
                let last = ins.pan_env.points.len().saturating_sub(1) as i32;
                ins.pan_env.sustain = value.clamp(0, last.max(0)) as u8;
            }
            NumField::PanLoopStart => {
                let last = ins.pan_env.points.len().saturating_sub(1) as i32;
                let v = value.clamp(0, last.max(0)) as u8;
                ins.pan_env.loop_start = v;
                if ins.pan_env.loop_end < v {
                    ins.pan_env.loop_end = v;
                }
            }
            NumField::PanLoopEnd => {
                let last = ins.pan_env.points.len().saturating_sub(1) as i32;
                let v = value.clamp(0, last.max(0)) as u8;
                ins.pan_env.loop_end = v.max(ins.pan_env.loop_start);
            }
            NumField::Fadeout => ins.fadeout = value.clamp(0, 0x0FFF) as u16,
            NumField::VibType => ins.vibrato.kind = value.clamp(0, 3) as u8,
            NumField::VibSweep => ins.vibrato.sweep = value.clamp(0, 255) as u8,
            NumField::VibDepth => ins.vibrato.depth = value.clamp(0, 255) as u8,
            NumField::VibRate => ins.vibrato.rate = value.clamp(0, 255) as u8,
            NumField::SmpVolume
            | NumField::SmpFinetune
            | NumField::SmpPanning
            | NumField::SmpRelNote
            | NumField::SmpLoopStart
            | NumField::SmpLoopLength => {
                let Some(smp) = ins.samples.get_mut(sample_idx) else {
                    return;
                };
                let len = smp.data.len();
                match field {
                    NumField::SmpVolume => smp.volume = value.clamp(0, 64) as u8,
                    NumField::SmpFinetune => smp.finetune = value.clamp(-128, 127) as i8,
                    NumField::SmpPanning => smp.panning = value.clamp(0, 255) as u8,
                    NumField::SmpRelNote => smp.rel_note = value.clamp(-128, 127) as i8,
                    NumField::SmpLoopStart => {
                        smp.loop_start = value.clamp(0, len as i32) as u32;
                        if (smp.loop_start as usize) + (smp.loop_length as usize) > len {
                            smp.loop_length = (len - smp.loop_start as usize) as u32;
                        }
                    }
                    NumField::SmpLoopLength => {
                        let start = smp.loop_start as usize;
                        smp.loop_length = value.clamp(0, len.saturating_sub(start) as i32) as u32;
                    }
                    _ => {}
                }
            }
        }
        let _ = &mut changed;
        eng.module.modified = true;
    }

    /// Feed a character into the currently selected numeric field.
    pub fn num_field_input(&mut self, c: char) -> bool {
        let Some(field) = self.selected_field else {
            return false;
        };
        let c = c.to_ascii_uppercase();
        let allowed = if field.is_signed_decimal() && c == '-' {
            self.num_edit.as_ref().map(|e| e.len == 0).unwrap_or(true)
        } else if field.is_decimal() || field.is_signed_decimal() {
            c.is_ascii_digit()
        } else {
            c.is_ascii_hexdigit()
        };
        if !allowed {
            return false;
        }
        if field.is_signed_decimal()
            && c == '-'
            && self.num_edit.as_ref().map(|e| e.len > 0).unwrap_or(false)
        {
            return false;
        }
        let max_digits = field.max_digits();
        let state = self.num_edit.get_or_insert(NumEditState {
            field,
            buffer: [' '; 8],
            len: 0,
        });
        if state.field != field {
            *state = NumEditState {
                field,
                buffer: [' '; 8],
                len: 0,
            };
        }
        if state.len >= max_digits {
            // Start over when the digit budget is full.
            state.len = 0;
        }
        if !state.push(c) {
            return false;
        }
        let text = state.as_string();
        let value = if field.is_signed_decimal() || field.is_decimal() {
            text.parse::<i32>().unwrap_or(0)
        } else {
            i32::from_str_radix(&text, 16).unwrap_or(0)
        };
        let value = if field == NumField::SmpFinetune {
            // Two hex digits represent a signed byte (00..FF -> -128..127).
            let b = value as u8;
            b as i8 as i32
        } else {
            value
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let old = self.num_field_value(&eng, field);
        let before = if !self.num_edit_undo_pushed {
            Some(eng.module.clone())
        } else {
            None
        };
        self.set_num_field(&mut eng, field, value);
        let changed = self.num_field_value(&eng, field) != old;
        drop(eng);
        if changed {
            self.num_edit_undo_pushed = true;
            if let Some(before) = before {
                self.record_module_undo_labeled(before, field.label());
            }
        }
        true
    }

    pub fn num_field_backspace(&mut self) {
        let Some(field) = self.selected_field else {
            return;
        };
        if let Some(state) = self.num_edit.as_mut() {
            if state.field == field {
                if state.pop() {
                    let text = state.as_string();
                    let value = if field.is_signed_decimal() || field.is_decimal() {
                        if text == "-" || text.is_empty() {
                            0
                        } else {
                            text.parse::<i32>().unwrap_or(0)
                        }
                    } else if text.is_empty() {
                        0
                    } else {
                        i32::from_str_radix(&text, 16).unwrap_or(0)
                    };
                    let value = if field == NumField::SmpFinetune {
                        value as u8 as i8 as i32
                    } else {
                        value
                    };
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    let old = self.num_field_value(&eng, field);
                    let before = if !self.num_edit_undo_pushed {
                        Some(eng.module.clone())
                    } else {
                        None
                    };
                    self.set_num_field(&mut eng, field, value);
                    let changed = self.num_field_value(&eng, field) != old;
                    drop(eng);
                    if changed {
                        self.num_edit_undo_pushed = true;
                        if let Some(before) = before {
                            self.record_module_undo_labeled(before, field.label());
                        }
                    }
                }
            }
        }
    }

    pub fn clear_num_edit(&mut self) {
        self.num_edit = None;
        self.num_edit_undo_pushed = false;
    }

    pub fn env_toggle_flag(&mut self, kind: EnvKind, flag: u8) {
        let ins_idx = (self.selected_instrument - 1) as usize;
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let before = eng.module.clone();
        let mut changed = false;
        if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
            let env = match kind {
                EnvKind::Vol => &mut ins.vol_env,
                EnvKind::Pan => &mut ins.pan_env,
            };
            if env.points.is_empty() {
                // Give empty envelopes a sensible default shape when first enabled.
                let center = match kind {
                    EnvKind::Vol => 64,
                    EnvKind::Pan => 32,
                };
                env.points = vec![(0, center), (63, center)];
            }
            env.flags ^= flag;
            if env.loop_start as usize >= env.points.len() {
                env.loop_start = 0;
            }
            if env.loop_end as usize >= env.points.len() {
                env.loop_end = env.points.len().saturating_sub(1) as u8;
            }
            if env.loop_end < env.loop_start {
                env.loop_end = env.loop_start;
            }
            ins.vol_env.points.truncate(MAX_ENVELOPE_POINTS);
            ins.pan_env.points.truncate(MAX_ENVELOPE_POINTS);
            eng.module.modified = true;
            changed = true;
        }
        drop(eng);
        if changed {
            self.record_module_undo_labeled(before, "envelope flag");
        }
        self.env_point_sel = None;
    }

    pub fn env_cycle_sustain_after_point_change(&mut self, kind: EnvKind, chosen_idx: usize) {
        let ins_idx = (self.selected_instrument - 1) as usize;
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
            let env = match kind {
                EnvKind::Vol => &mut ins.vol_env,
                EnvKind::Pan => &mut ins.pan_env,
            };
            let last = env.points.len().saturating_sub(1) as u8;
            let _ = chosen_idx;
            env.sustain = env.sustain.min(last);
            env.loop_start = env.loop_start.min(last);
            env.loop_end = env.loop_end.clamp(env.loop_start, last);
        }
    }

    pub fn selected_sample_mut<'a>(&self, ins: &'a mut Instrument) -> Option<&'a mut Sample> {
        ins.samples.get_mut(self.selected_sample)
    }

    pub fn selected_sample_ref<'a>(&self, ins: &'a Instrument) -> Option<&'a Sample> {
        ins.samples.get(self.selected_sample)
    }

    pub fn sample_op(&mut self, op: SampleOp) {
        let ins_num = self.current_instrument_number();
        let ins_idx = (ins_num - 1) as usize;
        let smp_idx = self.selected_sample;
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let was_previewing = eng.preview_sample_pos(ins_num, smp_idx).is_some();
        let undo_label = match op {
            SampleOp::Normalize => "normalize sample",
            SampleOp::Reverse => "reverse sample",
            SampleOp::Crop => "crop sample",
            SampleOp::Silence => "silence sample",
            SampleOp::FadeIn | SampleOp::FadeOut => "fade sample",
            SampleOp::AmpUp | SampleOp::AmpDown => "amplify sample",
            SampleOp::LoopSel => "set sample loop",
            SampleOp::LoopOff => "clear sample loop",
            SampleOp::ClearSel => "sample edit",
        };
        let before = if matches!(op, SampleOp::ClearSel) {
            None
        } else {
            Some(eng.module.clone())
        };
        let Some(ins) = eng.module.instruments.get_mut(ins_idx) else {
            return;
        };
        let Some(smp) = ins.samples.get_mut(smp_idx) else {
            drop(eng);
            self.set_status("No sample selected");
            return;
        };
        let len = smp.data.len();
        let sel = self.wave_sel;
        let mut msg = String::new();
        let mut changed = false;
        match op {
            SampleOp::Normalize => {
                let peak = smp.data.iter().fold(0.0f32, |a, b| a.max(b.abs()));
                if peak > 1e-6 {
                    let gain = 0.95 / peak;
                    for x in &mut smp.data {
                        *x = (*x * gain).clamp(-1.0, 1.0);
                    }
                    msg = format!("Normalized (gain x{:.2})", gain);
                    changed = true;
                }
            }
            SampleOp::Reverse => {
                if len > 1 {
                    smp.data.reverse();
                    if smp.loop_type != LoopType::None && smp.loop_length > 0 {
                        let end = smp.loop_start + smp.loop_length;
                        if end as usize <= len {
                            smp.loop_start = (len as u32).saturating_sub(end);
                        }
                    }
                    self.wave_sel = None;
                    msg = "Reversed sample".into();
                    changed = true;
                }
            }
            SampleOp::Crop => {
                if let Some((a, b)) = sel {
                    let (a, b) = (a.min(len), b.min(len));
                    if b > a + 1 {
                        smp.data = smp.data[a..b].to_vec();
                        let new_len = smp.data.len() as u32;
                        if smp.loop_type != LoopType::None && smp.loop_length > 0 {
                            let ls = smp.loop_start;
                            let le = ls + smp.loop_length;
                            if ls >= a as u32 && le <= b as u32 {
                                smp.loop_start = ls - a as u32;
                            } else {
                                smp.loop_type = LoopType::None;
                                smp.loop_start = 0;
                                smp.loop_length = 0;
                            }
                        }
                        smp.loop_start = smp.loop_start.min(new_len);
                        smp.loop_length = smp.loop_length.min(new_len - smp.loop_start);
                        self.wave_sel = None;
                        msg = format!("Cropped to {} frames", new_len);
                        changed = true;
                    } else {
                        msg = "Selection too small to crop".into();
                    }
                } else {
                    msg = "Select a range on the waveform first".into();
                }
            }
            SampleOp::Silence => {
                if let Some((a, b)) = sel {
                    for x in &mut smp.data[a.min(len)..b.min(len)] {
                        *x = 0.0;
                    }
                    msg = "Silenced selection".into();
                    changed = len > 0;
                } else {
                    for x in &mut smp.data {
                        *x = 0.0;
                    }
                    msg = "Cleared sample".into();
                    changed = len > 0;
                }
            }
            SampleOp::FadeIn | SampleOp::FadeOut => {
                let (a, b) = sel.unwrap_or((0, len));
                let (a, b) = (a.min(len), b.min(len));
                let n = (b - a).max(1);
                for i in 0..(b - a) {
                    let g = i as f32 / n as f32;
                    let g = if op == SampleOp::FadeIn { g } else { 1.0 - g };
                    smp.data[a + i] *= g;
                }
                msg = if op == SampleOp::FadeIn {
                    "Applied fade in".into()
                } else {
                    "Applied fade out".into()
                };
                changed = b > a;
            }
            SampleOp::AmpUp => {
                if len > 0 {
                    for x in &mut smp.data {
                        *x = (*x * 1.25).clamp(-1.0, 1.0);
                    }
                    msg = "Amplified +25%".into();
                    changed = true;
                }
            }
            SampleOp::AmpDown => {
                if len > 0 {
                    for x in &mut smp.data {
                        *x *= 0.8;
                    }
                    msg = "Attenuated -20%".into();
                    changed = true;
                }
            }
            SampleOp::LoopSel => {
                if let Some((a, b)) = sel {
                    let (a, b) = (a.min(len), b.min(len));
                    if b > a + 1 {
                        smp.loop_start = a as u32;
                        smp.loop_length = (b - a) as u32;
                        smp.loop_type = LoopType::Forward;
                        msg = format!("Loop set {}+{}", a, b - a);
                        changed = true;
                    } else {
                        msg = "Selection too small for a loop".into();
                    }
                } else {
                    msg = "Select a loop range first".into();
                }
            }
            SampleOp::LoopOff => {
                if smp.loop_type != LoopType::None || smp.loop_start != 0 || smp.loop_length != 0 {
                    smp.loop_type = LoopType::None;
                    smp.loop_start = 0;
                    smp.loop_length = 0;
                    msg = "Loop disabled".into();
                    changed = true;
                }
            }
            SampleOp::ClearSel => {
                self.wave_sel = None;
                msg = "Selection cleared".into();
            }
        }
        if changed {
            eng.module.modified = true;
        }
        drop(eng);
        if changed {
            if let Some(before) = before {
                self.record_module_undo_labeled(before, undo_label);
            }
            if was_previewing {
                let note = self.preview_note.unwrap_or(49);
                self.lock().preview_sample_on(ins_num, smp_idx, note);
            }
        }
        if !msg.is_empty() {
            self.set_status(msg);
        }
    }

    pub fn import_sample_from(&mut self, path: PathBuf) {
        let wav_data = match wav::load_wav_file(&path) {
            Ok(w) => w,
            Err(e) => {
                self.dialog = Some(Dialog::Message {
                    title: "Import failed".into(),
                    lines: wrap_text(&format!("{}: {e}", path.display()), 62),
                    error: true,
                });
                return;
            }
        };
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Sample".into());
        let new_sample = wav::wav_to_sample(&wav_data, &stem);
        let frames = new_sample.data.len();
        let ins_idx = (self.selected_instrument - 1) as usize;
        let mut failed = false;
        let mut idx_out = 0usize;
        let mut before: Option<Module> = None;
        {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            let can_add = eng
                .module
                .instruments
                .get(ins_idx)
                .map(|i| i.samples.len() < MAX_SAMPLES_PER_INSTRUMENT)
                .unwrap_or(false);
            if can_add {
                before = Some(eng.module.clone());
                if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                    if let Some(idx) = ins.add_sample(new_sample) {
                        idx_out = idx;
                        if idx == 0 {
                            ins.sample_map = [0; 96];
                        }
                        if ins.name.is_empty() {
                            ins.name = stem.chars().take(22).collect();
                        }
                        eng.module.modified = true;
                    } else {
                        failed = true;
                    }
                } else {
                    failed = true;
                }
            } else {
                failed = true;
            }
        }
        if failed {
            self.dialog = Some(Dialog::Message {
                title: "Import failed".into(),
                lines: vec!["This instrument already has the maximum of 16 samples.".into()],
                error: true,
            });
            return;
        }
        if let Some(before) = before {
            self.record_module_undo_labeled(before, "import sample");
        }
        if let Some(parent) = path.parent() {
            self.last_dir = parent.to_path_buf();
        }
        self.selected_sample = idx_out;
        self.wave_sel = None;
        if idx_out > 0 {
            self.set_status(format!(
                "Imported '{}' ({} frames) as sample {:02X} - use SAMPLE MAP or MAP ALL to assign notes",
                stem,
                frames,
                idx_out
            ));
        } else {
            self.set_status(format!(
                "Imported '{}' ({} frames) as sample 00 (mapped to all notes)",
                stem, frames
            ));
        }
    }

    /// Ask before replacing a non-empty instrument bank; load immediately on
    /// a fresh blank module. Patterns/orders and instruments beyond the kit are
    /// kept.
    pub fn request_load_starter_kit(&mut self) {
        let has_content = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.module
                .instruments
                .iter()
                .any(|i| i.has_samples() || !i.name.is_empty())
        };
        if has_content {
            self.dialog = Some(Dialog::Confirm {
                title: "Load Starter Kit".into(),
                message: format!(
                    "Replace instruments 01-{:02X} with the built-in Starter Kit?\nPatterns, orders and other instruments are kept.",
                    starter::STARTER_KIT_COUNT
                ),
                action: ConfirmAction::LoadStarterKit,
            });
        } else {
            self.load_starter_kit();
        }
    }

    /// Replace the first Starter Kit instrument slots with the procedurally
    /// generated bank (drums, bass, leads, pads/keys, FX).
    pub fn load_starter_kit(&mut self) {
        let kit = starter::build_starter_instruments();
        let count = kit.len();
        let before = {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            let before = eng.module.clone();
            for (i, ins) in kit.into_iter().enumerate() {
                if i < eng.module.instruments.len() {
                    eng.module.instruments[i] = ins;
                }
            }
            // Sidebar groups that lived inside the replaced slots would now
            // label unrelated Starter Kit instruments. Drop fully replaced
            // groups and trim a group that continues into kept slots.
            let replaced_end = count.min(eng.module.instruments.len());
            let old_groups = std::mem::take(&mut eng.module.instrument_groups);
            for mut g in old_groups {
                let g_end = g.start.saturating_add(g.count);
                if g.start >= replaced_end {
                    eng.module.instrument_groups.push(g);
                } else if g_end > replaced_end {
                    g.start = replaced_end;
                    g.count = g_end - replaced_end;
                    eng.module.instrument_groups.push(g);
                }
            }
            eng.module.sanitize_instrument_groups();
            eng.module.modified = true;
            eng.stop_preview();
            before
        };
        self.record_module_undo_labeled(before, "Starter Kit");
        self.preview_active = false;
        self.sample_preview_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
        self.midi_active_note = None;
        self.midi_keys_down.clear();
        self.midi_sustained.clear();
        self.selected_instrument_group = None;
        self.instrument_sel = None;
        self.selected_instrument = 1;
        self.selected_sample = 0;
        self.inst_list_scroll = 0;
        self.wave_sel = None;
        self.env_point_sel = None;
        self.env_edit = EnvKind::Vol;
        self.selected_field = None;
        self.num_edit = None;
        self.set_status(format!(
            "Starter Kit loaded: {} instruments (F3 to browse, keys preview)",
            count
        ));
    }

    pub fn new_blank_sample(&mut self) {
        let ins_idx = (self.selected_instrument - 1) as usize;
        let sample = Sample {
            name: "New Sample".into(),
            data: vec![0.0; 256],
            volume: 64,
            finetune: 0,
            panning: 128,
            rel_note: 0,
            loop_start: 0,
            loop_length: 0,
            loop_type: LoopType::None,
            bits: 16,
        };
        let mut added = None;
        let mut before = None;
        {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            let can_add = eng
                .module
                .instruments
                .get(ins_idx)
                .map(|i| i.samples.len() < MAX_SAMPLES_PER_INSTRUMENT)
                .unwrap_or(false);
            if can_add {
                before = Some(eng.module.clone());
                if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                    if let Some(idx) = ins.add_sample(sample) {
                        if idx == 0 {
                            ins.sample_map = [0; 96];
                        }
                        if ins.name.is_empty() {
                            ins.name = "Instrument".into();
                        }
                        eng.module.modified = true;
                        added = Some(idx);
                    }
                }
            }
        }
        if let Some(idx) = added {
            if let Some(before) = before {
                self.record_module_undo_labeled(before, "new sample");
            }
            self.selected_sample = idx;
            if idx > 0 {
                self.set_status(format!(
                    "Added blank sample as {:02X} - use SAMPLE MAP or MAP ALL to assign notes",
                    idx
                ));
            } else {
                self.set_status("Added blank sample (256 frames, mapped to all notes)");
            }
        } else {
            self.set_status("Instrument already has 16 samples");
        }
    }

    pub fn delete_selected_sample(&mut self) {
        let ins_idx = (self.selected_instrument - 1) as usize;
        let smp_idx = self.selected_sample;
        let mut before = None;
        let mut changed = false;
        {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            let exists = eng
                .module
                .instruments
                .get(ins_idx)
                .map(|ins| smp_idx < ins.samples.len())
                .unwrap_or(false);
            if exists {
                before = Some(eng.module.clone());
                if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                    ins.remove_sample(smp_idx);
                    eng.module.modified = true;
                    changed = true;
                }
            }
        }
        if changed {
            if let Some(before) = before {
                self.record_module_undo_labeled(before, "delete sample");
            }
            if self.preview_active || self.sample_preview_active || self.midi_preview_owned {
                self.lock().stop_preview();
            }
            self.preview_active = false;
            self.sample_preview_active = false;
            self.preview_note = None;
            self.midi_preview_owned = false;
            self.midi_active_note = None;
        }
        self.wave_sel = None;
        self.clamp_selection();
        self.set_status("Deleted sample");
    }

    /// True when an instrument slot has no user content.
    pub(super) fn instrument_is_empty(ins: &Instrument) -> bool {
        ins.is_unused_slot()
    }

    pub(super) fn copy_name(base: &str, fallback: &str) -> String {
        let mut base = if base.trim().is_empty() {
            fallback.to_string()
        } else {
            base.trim().to_string()
        };
        if base.chars().count() > 17 {
            base = base.chars().take(17).collect();
        }
        format!("{base} Copy").chars().take(22).collect()
    }

    pub(super) fn first_empty_instrument_except(
        module: &Module,
        skip: Option<usize>,
    ) -> Option<usize> {
        (0..module.instruments.len())
            .find(|&i| Some(i) != skip && Self::instrument_is_empty(&module.instruments[i]))
    }

    /// Select an unused instrument slot (or the current one if already empty).
    pub fn new_instrument(&mut self) {
        let cur = (self.current_instrument_number() - 1) as usize;
        let target = {
            let eng = self.lock();
            if Self::instrument_is_empty(&eng.module.instruments[cur]) {
                Some(cur)
            } else {
                Self::first_empty_instrument_except(&eng.module, Some(cur))
            }
        };
        match target {
            Some(idx) => {
                self.selected_instrument_group = None;
                self.instrument_sel = None;
                self.selected_instrument = (idx + 1) as u8;
                self.selected_sample = 0;
                self.env_point_sel = None;
                self.selected_field = None;
                self.num_edit = None;
                self.ensure_instrument_scroll();
                self.set_status(format!(
                    "Instrument {:02X} ready - add or import a sample",
                    idx + 1
                ));
            }
            None => self.set_status("All 128 instruments are in use"),
        }
    }

    pub fn open_add_instrument_dialog(&mut self) {
        self.dialog = Some(Dialog::AddInstrument);
    }

    /// Pick an empty instrument slot (the current one when it is already
    /// empty) and open the WAV browser so the import creates a new instrument.
    pub fn open_import_new_instrument(&mut self) {
        let cur = (self.current_instrument_number() - 1) as usize;
        let target = {
            let eng = self.lock();
            if eng
                .module
                .instruments
                .get(cur)
                .is_some_and(Self::instrument_is_empty)
            {
                Some(cur)
            } else {
                Self::first_empty_instrument_except(&eng.module, Some(cur))
            }
        };
        match target {
            Some(idx) => {
                self.selected_instrument_group = None;
                self.instrument_sel = None;
                self.selected_group = None;
                self.apply_instrument_selection((idx + 1) as u8);
                self.selected_sample = 0;
                self.wave_sel = None;
                self.env_point_sel = None;
                self.selected_field = None;
                self.num_edit = None;
                self.ensure_instrument_scroll();
                self.open_file_browser(FileMode::ImportSample);
                self.set_status(format!(
                    "Import WAV as new instrument {:02X} - choose a WAV file",
                    idx + 1
                ));
            }
            None => self.set_status("All 128 instruments are in use"),
        }
    }

    /// Ask before clearing a non-empty instrument slot; an empty slot just
    /// reports that there is nothing to remove.
    pub fn request_remove_instrument(&mut self) {
        if self.selected_instrument_group.is_some() {
            self.set_status("Select an instrument in the list to remove");
            return;
        }
        let idx = (self.current_instrument_number() - 1) as usize;
        let info = {
            let eng = self.lock();
            eng.module
                .instruments
                .get(idx)
                .map(|ins| (Self::instrument_is_empty(ins), ins.name.trim().to_string()))
        };
        let Some((empty, name)) = info else {
            return;
        };
        if empty {
            self.set_status(format!("Instrument {:02X} is already empty", idx + 1));
            return;
        }
        let label = if name.is_empty() {
            format!("Instrument {:02X}", idx + 1)
        } else {
            format!("Instrument {:02X} '{}'", idx + 1, name)
        };
        self.dialog = Some(Dialog::Confirm {
            title: "Remove instrument".into(),
            message: format!(
                "Remove {label}? Its samples, sample map and envelopes will be cleared; pattern notes stay."
            ),
            action: ConfirmAction::RemoveInstrument,
        });
    }

    /// Clear the selected instrument slot (samples, map, envelopes). Pattern
    /// references by instrument number remain unchanged.
    pub fn remove_selected_instrument(&mut self) {
        let idx = (self.current_instrument_number() - 1) as usize;
        let before = {
            let mut eng = self.lock();
            let Some(ins) = eng.module.instruments.get(idx) else {
                return;
            };
            if Self::instrument_is_empty(ins) {
                drop(eng);
                self.set_status(format!("Instrument {:02X} is already empty", idx + 1));
                return;
            }
            let before = eng.module.clone();
            eng.module.instruments[idx] = Instrument::default();
            eng.module.modified = true;
            Some(before)
        };
        let Some(before) = before else {
            return;
        };
        if self.preview_active || self.sample_preview_active || self.midi_preview_owned {
            self.lock().stop_preview();
        }
        self.preview_active = false;
        self.sample_preview_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
        self.midi_active_note = None;
        self.record_module_undo_labeled(before, "remove instrument");
        self.selected_sample = 0;
        self.wave_sel = None;
        self.env_point_sel = None;
        self.selected_field = None;
        self.num_edit = None;
        self.clamp_selection();
        self.set_status(format!("Removed instrument {:02X}", idx + 1));
    }

    pub fn duplicate_instrument(&mut self) {
        let cur = (self.current_instrument_number() - 1) as usize;
        let mut eng = self.lock();
        let Some(target) = Self::first_empty_instrument_except(&eng.module, Some(cur)) else {
            drop(eng);
            self.set_status("All 128 instruments are in use");
            return;
        };
        let before = eng.module.clone();
        let mut copy = eng.module.instruments[cur].clone();
        copy.name = Self::copy_name(&copy.name, "Instrument");
        let name = copy.name.clone();
        eng.module.instruments[target] = copy;
        eng.module.modified = true;
        drop(eng);
        self.record_module_undo_labeled(before, "duplicate instrument");
        self.selected_instrument_group = None;
        self.instrument_sel = None;
        self.selected_instrument = (target + 1) as u8;
        self.selected_sample = 0;
        self.env_point_sel = None;
        self.ensure_instrument_scroll();
        self.set_status(format!(
            "Duplicated instrument {:02X} to {:02X} '{}'",
            cur + 1,
            target + 1,
            name
        ));
    }

    pub fn duplicate_sample(&mut self) {
        let ins_idx = (self.current_instrument_number() - 1) as usize;
        let smp_idx = self.selected_sample;
        let mut eng = self.lock();
        let Some(ins) = eng.module.instruments.get(ins_idx) else {
            drop(eng);
            self.set_status("No instrument selected");
            return;
        };
        if smp_idx >= ins.samples.len() {
            drop(eng);
            self.set_status("No sample selected");
            return;
        }
        if ins.samples.len() >= MAX_SAMPLES_PER_INSTRUMENT {
            drop(eng);
            self.set_status("Instrument already has 16 samples");
            return;
        }
        let before = eng.module.clone();
        let mut copy = ins.samples[smp_idx].clone();
        let source_name = copy.name.clone();
        copy.name = Self::copy_name(&copy.name, "Sample");
        let name = copy.name.clone();
        let new_idx = {
            let ins = eng.module.instruments.get_mut(ins_idx).unwrap();
            ins.samples.push(copy);
            ins.samples.len() - 1
        };
        eng.module.modified = true;
        drop(eng);
        self.record_module_undo_labeled(before, "duplicate sample");
        self.selected_sample = new_idx;
        self.wave_sel = None;
        self.set_status(format!(
            "Duplicated sample {:02X} '{}' to {:02X} '{}'",
            smp_idx, source_name, new_idx, name
        ));
    }

    pub fn move_sample_to_new_instrument(&mut self) {
        let ins_idx = (self.current_instrument_number() - 1) as usize;
        let smp_idx = self.selected_sample;
        let mut eng = self.lock();
        let Some(sample_len) = eng.module.instruments.get(ins_idx).map(|i| i.samples.len()) else {
            drop(eng);
            self.set_status("No instrument selected");
            return;
        };
        if smp_idx >= sample_len {
            drop(eng);
            self.set_status("No sample selected");
            return;
        }
        let Some(target) = Self::first_empty_instrument_except(&eng.module, Some(ins_idx)) else {
            drop(eng);
            self.set_status("All 128 instruments are in use");
            return;
        };
        let before = eng.module.clone();
        let moved = {
            let ins = eng.module.instruments.get_mut(ins_idx).unwrap();
            let sample = ins.samples[smp_idx].clone();
            let moved_name = sample.name.clone();
            ins.remove_sample(smp_idx);
            if ins.samples.is_empty() && ins.name == moved_name {
                ins.name.clear();
            }
            let mut new_ins = Instrument::default();
            new_ins.name = moved_name.chars().take(22).collect();
            new_ins.samples.push(sample);
            new_ins.sample_map = [0; 96];
            eng.module.instruments[target] = new_ins;
            moved_name
        };
        eng.module.modified = true;
        drop(eng);
        self.record_module_undo_labeled(before, "move sample to instrument");
        self.selected_instrument_group = None;
        self.instrument_sel = None;
        self.selected_instrument = (target + 1) as u8;
        self.selected_sample = 0;
        self.wave_sel = None;
        self.env_point_sel = None;
        self.selected_field = None;
        self.num_edit = None;
        self.ensure_instrument_scroll();
        self.set_status(format!(
            "Moved sample '{}' to new instrument {:02X}",
            moved,
            target + 1
        ));
    }

    pub fn sample_map_assign_all(&mut self) {
        let ins_idx = (self.current_instrument_number() - 1) as usize;
        let smp_idx = self.selected_sample;
        let mut eng = self.lock();
        let Some(ins) = eng.module.instruments.get(ins_idx) else {
            drop(eng);
            self.set_status("No instrument selected");
            return;
        };
        if smp_idx >= ins.samples.len() {
            drop(eng);
            self.set_status("No sample selected to map");
            return;
        }
        let before = eng.module.clone();
        if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
            ins.sample_map = [smp_idx as u8; 96];
        }
        eng.module.modified = true;
        drop(eng);
        self.record_module_undo_labeled(before, "map all notes");
        self.set_status(format!("Mapped all 96 notes to sample {:02X}", smp_idx));
    }
}
