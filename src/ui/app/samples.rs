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
                let len = smp.frames();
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
            if state.field == field && state.pop() {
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
            SampleOp::StereoMono => "downmix stereo sample",
            SampleOp::SwapChannels => "swap sample channels",
            SampleOp::MsEncode | SampleOp::MsDecode => "mid/side sample",
            SampleOp::Narrow | SampleOp::Widen => "sample stereo width",
            SampleOp::Trim => "trim sample",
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
        let len = smp.frames();
        let sel = self.wave_sel;
        let mut msg = String::new();
        let mut changed = false;
        match op {
            SampleOp::Normalize => {
                let peak = smp.data.peak();
                if peak > 1e-6 {
                    let gain = 0.95 / peak;
                    for x in smp.data.raw_mut() {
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
                        smp.data.crop(a, b);
                        let new_len = smp.frames() as u32;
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
                    smp.data.zero_range(a.min(len), b.min(len));
                    msg = "Silenced selection".into();
                    changed = len > 0;
                } else {
                    smp.data.zero_range(0, len);
                    msg = "Cleared sample".into();
                    changed = len > 0;
                }
            }
            SampleOp::FadeIn | SampleOp::FadeOut => {
                let (a, b) = sel.unwrap_or((0, len));
                let (a, b) = (a.min(len), b.min(len));
                if b > a {
                    smp.data.fade_range(a, b, op == SampleOp::FadeIn);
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
                    for x in smp.data.raw_mut() {
                        *x = (*x * 1.25).clamp(-1.0, 1.0);
                    }
                    msg = "Amplified +25%".into();
                    changed = true;
                }
            }
            SampleOp::AmpDown => {
                if len > 0 {
                    for x in smp.data.raw_mut() {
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
            SampleOp::StereoMono => {
                if smp.data.downmix_to_mono() {
                    msg = "Downmixed stereo to mono".into();
                    changed = true;
                } else {
                    msg = "Sample is already mono".into();
                }
            }
            SampleOp::SwapChannels => {
                if smp.data.swap_channels() {
                    msg = "Swapped L/R channels".into();
                    changed = true;
                } else {
                    msg = "Sample is mono - nothing to swap".into();
                }
            }
            SampleOp::MsEncode => {
                if smp.data.ms_encode() {
                    msg = "Encoded to Mid/Side (L=Mid, R=Side)".into();
                    changed = true;
                } else {
                    msg = "Mid/Side tools need a stereo sample".into();
                }
            }
            SampleOp::MsDecode => {
                if smp.data.ms_decode() {
                    msg = "Decoded Mid/Side to L/R".into();
                    changed = true;
                } else {
                    msg = "Mid/Side tools need a stereo sample".into();
                }
            }
            SampleOp::Narrow | SampleOp::Widen => {
                let factor = if op == SampleOp::Narrow { 0.75 } else { 1.25 };
                if smp.data.scale_side(factor) {
                    msg = if op == SampleOp::Narrow {
                        "Narrowed stereo image".into()
                    } else {
                        "Widened stereo image".into()
                    };
                    changed = true;
                } else {
                    msg = "Stereo width needs a stereo sample".into();
                }
            }
            SampleOp::Trim => {
                if let Some((a, b)) = crate::sample_edit::trim_bounds(&smp.data, 0.002) {
                    if b > a {
                        let leading = a;
                        let trailing = len.saturating_sub(b);
                        smp.data.crop(a, b);
                        let new_len = smp.frames() as u32;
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
                        msg = format!("Trimmed {leading} leading / {trailing} trailing frames");
                        changed = true;
                    }
                } else {
                    msg = "Sample has no silence to trim".into();
                }
            }
        }
        if changed {
            eng.module.modified = true;
        }
        drop(eng);
        if changed {
            self.preview_cursor = None;
            self.preview_scrub_active = false;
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

    /// Split the selected range (or whole sample) at detected transients and
    /// place the slices in a new instrument mapped from C-4 upward, each slice
    /// pitch-compensated so every slice plays at the source speed.
    pub fn slice_sample_by_transient(&mut self) {
        let ins_idx = (self.selected_instrument.max(1) - 1) as usize;
        let smp_idx = self.selected_sample;
        let (source, inst_name, region) = {
            let eng = self.lock();
            let Some(ins) = eng.module.instruments.get(ins_idx) else {
                drop(eng);
                self.set_status("No instrument selected");
                return;
            };
            let Some(smp) = ins.samples.get(smp_idx) else {
                drop(eng);
                self.set_status("No sample selected");
                return;
            };
            let len = smp.frames();
            if len < 64 {
                drop(eng);
                self.set_status("Sample is too short to slice");
                return;
            }
            let region = self
                .wave_sel
                .filter(|(a, b)| *a < *b && *b <= len && b - a >= 64)
                .unwrap_or((0, len));
            (smp.clone(), ins.name.clone(), region)
        };

        let mut pcm = source.data.clone();
        if region != (0, pcm.frames()) {
            pcm.crop(region.0, region.1);
        }
        let native_rate = crate::sample_edit::sample_native_rate(source.rel_note, source.finetune);
        let mut transients = crate::sample_edit::detect_transients(&pcm, native_rate);
        if transients.is_empty() {
            self.set_status("No transients detected in this sample");
            return;
        }
        let max_slices = MAX_SAMPLES_PER_INSTRUMENT.min(16);
        if transients.len() > max_slices - 1 {
            transients.sort_by(|a, b| {
                b.strength
                    .partial_cmp(&a.strength)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            transients.truncate(max_slices - 1);
            transients.sort_by_key(|t| t.frame);
        }
        // If everything before the first detected attack is silence, start
        // the first slice at the hit instead of emitting an empty leading
        // slice. Audio before the first attack (e.g. a sustained pad) is kept.
        let threshold = (pcm.peak() * 0.002).max(1e-6);
        let leading_silent = transients.first().is_some_and(|t| {
            let channels = pcm.channels();
            let end = (t.frame * channels).min(pcm.raw().len());
            pcm.raw()[..end].iter().all(|v| v.abs() <= threshold)
        });
        let mut bounds: Vec<usize> = Vec::with_capacity(transients.len() + 2);
        if leading_silent {
            bounds.push(transients[0].frame);
            transients.remove(0);
        } else {
            bounds.push(0);
        }
        for t in transients {
            if t.frame > *bounds.last().unwrap_or(&0) && t.frame < pcm.frames() {
                bounds.push(t.frame);
            }
        }
        bounds.push(pcm.frames());
        let slice_count = bounds.len().saturating_sub(1);
        if slice_count < 2 {
            self.set_status("No transients detected in this sample");
            return;
        }
        let base = if !source.name.trim().is_empty() {
            source.name.trim().to_string()
        } else if !inst_name.trim().is_empty() {
            inst_name.trim().to_string()
        } else {
            "Sample".to_string()
        };
        let base_short: String = base.chars().take(16).collect();
        let mut slices: Vec<Sample> = Vec::with_capacity(slice_count);
        for i in 0..slice_count {
            let (a, b) = (bounds[i], bounds[i + 1]);
            let mut data = pcm.clone();
            data.crop(a, b);
            let name = format!("{base_short} {:02}", i + 1);
            slices.push(Sample {
                name: name.chars().take(22).collect(),
                data,
                volume: source.volume,
                finetune: source.finetune,
                panning: source.panning,
                // Slice i is mapped to C-4 + i, so lower its relative note by
                // the same amount to keep the original playback speed.
                rel_note: source.rel_note.saturating_sub(i as i8),
                loop_start: 0,
                loop_length: 0,
                loop_type: LoopType::None,
                bits: source.bits,
                generator: None,
            });
        }
        let new_inst_name: String = format!("{base_short} SLC").chars().take(22).collect();

        let slot = {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            let Some(slot) = Self::first_empty_instrument_except(&eng.module, Some(ins_idx)) else {
                drop(eng);
                self.set_status("All 128 instruments are in use - cannot create slice instrument");
                return;
            };
            let before = eng.module.clone();
            let module = &mut eng.module;
            let ins = &mut module.instruments[slot];
            *ins = Instrument::default();
            for sample in slices {
                if ins.add_sample(sample).is_none() {
                    break;
                }
            }
            let count = ins.samples.len();
            ins.sample_map = [0; 96];
            let start_note = (48).min(96usize.saturating_sub(count));
            for i in 0..count {
                ins.sample_map[start_note + i] = i as u8;
            }
            ins.name = new_inst_name;
            module.modified = true;
            drop(eng);
            self.record_module_undo_labeled(before, "slice sample by transient");
            (slot, count)
        };
        let (slot, count) = slot;
        self.selected_instrument_group = None;
        self.instrument_sel = None;
        self.instrument_multi.clear();
        self.selected_group = None;
        self.apply_instrument_selection((slot + 1) as u8);
        self.selected_sample = 0;
        self.preview_cursor = None;
        self.preview_scrub_active = false;
        self.wave_sel = None;
        self.env_point_sel = None;
        self.selected_field = None;
        self.num_edit = None;
        self.ensure_instrument_scroll();
        self.set_status(format!(
            "Sliced into {count} samples in instrument {:02X} (mapped from C-4)",
            slot + 1
        ));
    }

    pub(super) fn decode_audio_import_paths(
        paths: &[PathBuf],
    ) -> (Vec<(PathBuf, String, Sample)>, Vec<String>) {
        let mut loaded = Vec::new();
        let mut errors = Vec::new();
        for path in paths {
            match audiofile::load_audio_file(path) {
                Ok(data) => {
                    let stem = path
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| "Sample".into());
                    if data.samples.is_empty() {
                        errors.push(format!("{}: audio contains no frames", path.display()));
                        continue;
                    }
                    let sample = audiofile::audio_to_sample(&data, &stem);
                    loaded.push((path.clone(), stem, sample));
                }
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            }
        }
        (loaded, errors)
    }

    fn import_group_desired_name(paths: &[PathBuf]) -> String {
        paths
            .first()
            .and_then(|p| p.parent())
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(|n| n.chars().take(MAX_GROUP_NAME_CHARS).collect())
            .unwrap_or_else(|| "IMPORTED".into())
    }

    fn unique_instrument_group_name(groups: &[InstrumentGroup], desired: &str) -> String {
        let base: String = desired.trim().chars().take(MAX_GROUP_NAME_CHARS).collect();
        let base = if base.is_empty() {
            "IMPORTED".to_string()
        } else {
            base
        };
        if !groups.iter().any(|g| g.name.eq_ignore_ascii_case(&base)) {
            return base;
        }
        for n in 2..=999usize {
            let suffix = format!(" {n}");
            let keep = MAX_GROUP_NAME_CHARS.saturating_sub(suffix.chars().count());
            let prefix: String = base.chars().take(keep).collect();
            let candidate = format!("{prefix}{suffix}");
            if !groups
                .iter()
                .any(|g| g.name.eq_ignore_ascii_case(&candidate))
            {
                return candidate;
            }
        }
        base
    }

    fn choose_import_slots(
        module: &Module,
        count: usize,
        prefer: Option<usize>,
        group: bool,
    ) -> (Vec<usize>, bool, Option<String>) {
        let total = module.instruments.len();
        if total == 0 {
            return (Vec::new(), false, None);
        }
        let is_free = |i: usize| Self::instrument_is_empty(&module.instruments[i]);
        let mut slots = Vec::new();
        let mut make_group = false;
        let mut notice = None;
        if group && count >= 2 {
            if module.instrument_groups.len() >= MAX_INSTRUMENT_GROUPS {
                notice = Some("Group not created: instrument group limit reached".into());
            } else {
                let run_ok = |s: usize| {
                    s + count <= total
                        && (s..s + count)
                            .all(|i| is_free(i) && module.instrument_group_at(i).is_none())
                };
                let mut run = None;
                if let Some(p) = prefer {
                    if p < total && is_free(p) && run_ok(p) {
                        run = Some(p);
                    }
                }
                if run.is_none() {
                    for s in 0..=total.saturating_sub(count) {
                        if run_ok(s) {
                            run = Some(s);
                            break;
                        }
                    }
                }
                if let Some(s) = run {
                    slots = (s..s + count).collect();
                    make_group = true;
                } else {
                    notice = Some("Group not created: no contiguous free instrument slots".into());
                }
            }
        }
        if slots.is_empty() {
            let start = prefer.filter(|&i| i < total && is_free(i)).unwrap_or(0);
            for step in 0..total {
                let i = (start + step) % total;
                if is_free(i) {
                    slots.push(i);
                }
            }
        }
        (slots, make_group, notice)
    }

    fn show_import_as_new_report(
        &mut self,
        imported: &[(usize, String, usize)],
        errors: Vec<String>,
        notices: Vec<String>,
        group: Option<&str>,
    ) {
        if let Some((slot, stem, _)) = imported.first() {
            let msg = if imported.len() == 1 {
                format!("Imported '{}' as instrument {:02X}", stem, slot + 1)
            } else {
                let lo = imported.iter().map(|x| x.0).min().unwrap_or(*slot);
                let hi = imported.iter().map(|x| x.0).max().unwrap_or(*slot);
                let base = format!(
                    "Imported {} audio files as instruments {:02X}-{:02X}",
                    imported.len(),
                    lo + 1,
                    hi + 1
                );
                match group {
                    Some(name) => format!("{base} in group '{name}'"),
                    None => base,
                }
            };
            self.set_status(msg);
        }
        if errors.is_empty() && notices.is_empty() {
            return;
        }
        let mut lines = Vec::new();
        if !imported.is_empty() {
            lines.push(format!(
                "Imported {} audio file(s) as new instruments.",
                imported.len()
            ));
            if let Some(name) = group {
                lines.push(format!("Created instrument group '{name}'."));
            }
        }
        for notice in notices {
            lines.extend(wrap_text(&notice, 62));
        }
        for error in &errors {
            lines.extend(wrap_text(error, 62));
        }
        let (title, error) = if imported.is_empty() {
            ("Import failed".to_string(), true)
        } else if !errors.is_empty() {
            ("Some files skipped".to_string(), false)
        } else {
            ("Import notes".to_string(), false)
        };
        self.dialog = Some(Dialog::Message {
            title,
            lines,
            error,
        });
    }

    fn show_drop_report(&mut self, imported: &[(usize, String, usize)], errors: Vec<String>) {
        if let Some((slot, stem, _)) = imported.first() {
            let msg = if imported.len() == 1 {
                format!("Dropped '{}' as instrument {:02X}", stem, slot + 1)
            } else {
                format!(
                    "Dropped {} audio files as instruments {:02X}-{:02X}",
                    imported.len(),
                    slot + 1,
                    imported.last().map(|x| x.0).unwrap_or(*slot) + 1
                )
            };
            self.set_status(msg);
        }
        if errors.is_empty() {
            return;
        }
        let mut lines = Vec::new();
        if !imported.is_empty() {
            lines.push(format!(
                "Imported {} audio file(s) as new instruments.",
                imported.len()
            ));
        }
        for error in errors {
            lines.extend(wrap_text(&error, 62));
        }
        self.dialog = Some(Dialog::Message {
            title: if imported.is_empty() {
                "Drop import failed".into()
            } else {
                "Some dropped files skipped".into()
            },
            lines,
            error: imported.is_empty(),
        });
    }

    /// Import audio files (WAV, MP3, FLAC) dropped from Finder/File Explorer
    /// as new instruments. Each file is decoded and copied into the module as
    /// a normal sample (embedded in the project/XM on save), so the project
    /// stays self-contained.
    ///
    /// A dropped song (XM, MOD, S3M, IT, SID or .loomtrak) opens like File >
    /// Open: unsaved changes prompt first, music keeps playing, and audio
    /// files dropped in the same gesture are imported into the new song.
    pub fn handle_dropped_files(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let mut songs: Vec<PathBuf> = Vec::new();
        let paths: Vec<PathBuf> = paths
            .into_iter()
            .filter(|path| {
                let is_song = path.is_file()
                    && path
                        .file_name()
                        .is_some_and(|name| is_module_filename(&name.to_string_lossy()));
                if is_song {
                    songs.push(path.clone());
                }
                !is_song
            })
            .collect();
        let mut audio_paths: Vec<PathBuf> = Vec::new();
        let mut errors: Vec<String> = Vec::new();
        for path in paths {
            if path.is_dir() {
                let mut found = Vec::new();
                match std::fs::read_dir(&path) {
                    Ok(rd) => {
                        for entry in rd.flatten() {
                            let p = entry.path();
                            if p.is_file() && audiofile::is_supported_audio_path(&p) {
                                found.push(p);
                            }
                        }
                    }
                    Err(e) => errors.push(format!("{}: {e}", path.display())),
                }
                found.sort();
                if found.is_empty() {
                    errors.push(format!("{}: no supported audio files", path.display()));
                } else {
                    audio_paths.extend(found);
                }
            } else if audiofile::is_supported_audio_path(&path) {
                if path.is_file() {
                    audio_paths.push(path);
                } else {
                    errors.push(format!("{}: file not found", path.display()));
                }
            } else {
                errors.push(format!(
                    "{}: not a supported audio file (WAV/MP3/FLAC)",
                    path.display()
                ));
            }
        }
        if let Some(song) = songs.first().cloned() {
            for other in &songs[1..] {
                errors.push(format!(
                    "{}: drop one song at a time to open it",
                    other.display()
                ));
            }
            // When unsaved changes prompt first, the audio files stay out of
            // the request so they cannot land in the song about to be left.
            let queue_audio = !audio_paths.is_empty() && !self.lock().module.modified;
            if queue_audio {
                self.pending_drop_audio = Some(std::mem::take(&mut audio_paths));
            }
            let autoplay = {
                let eng = self.lock();
                eng.transport_playing() && !eng.paused
            };
            self.confirm_or_open_module_opts(song, autoplay);
            self.show_drop_report(&[], errors);
            return;
        }
        if audio_paths.is_empty() {
            self.show_drop_report(&[], errors);
            return;
        }
        if audio_paths.len() > 1 {
            self.dialog = Some(Dialog::DropImport {
                paths: audio_paths,
                errors,
            });
        } else {
            self.import_audio_as_new_instruments_with_errors(audio_paths, false, errors);
        }
    }

    /// Apply the user's choice from the multi-file drop prompt.
    pub fn resolve_drop_import(&mut self, group: bool) {
        let Some(Dialog::DropImport { paths, errors }) = self.dialog.take() else {
            return;
        };
        self.import_audio_as_new_instruments_with_errors(paths, group, errors);
    }

    /// Import one or more audio files as new instruments (Add Instrument
    /// chooser, multi-select Import browser or drag and drop). Optionally
    /// creates a sidebar instrument group spanning the newly imported
    /// instruments.
    pub fn import_audio_as_new_instruments(&mut self, paths: Vec<PathBuf>, group: bool) {
        self.import_audio_as_new_instruments_with_errors(paths, group, Vec::new());
    }

    pub fn import_audio_as_new_instruments_with_errors(
        &mut self,
        paths: Vec<PathBuf>,
        group: bool,
        extra_errors: Vec<String>,
    ) {
        if paths.is_empty() {
            return;
        }
        if self.async_io {
            self.start_background_audio_import(paths, group, extra_errors);
            return;
        }
        let (loaded, errors) = Self::decode_audio_import_paths(&paths);
        self.apply_audio_import(paths, group, extra_errors, loaded, errors);
    }

    /// Put decoded audio files into new instruments (directly, or once a
    /// background decode finishes).
    pub(super) fn apply_audio_import(
        &mut self,
        paths: Vec<PathBuf>,
        group: bool,
        extra_errors: Vec<String>,
        loaded: Vec<(PathBuf, String, Sample)>,
        mut errors: Vec<String>,
    ) {
        let desired_group = Self::import_group_desired_name(&paths);
        let last_dir = paths
            .last()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()));
        errors.extend(extra_errors);
        if loaded.is_empty() {
            let mut lines = Vec::new();
            for error in errors {
                lines.extend(wrap_text(&error, 62));
            }
            self.dialog = Some(Dialog::Message {
                title: "Import failed".into(),
                lines,
                error: true,
            });
            return;
        }
        let mut imported: Vec<(usize, String, usize)> = Vec::new();
        let mut notices = Vec::new();
        let mut group_idx = None;
        let mut group_name_out = None;
        let mut overflow = 0usize;
        {
            let mut eng = self.lock();
            let module = &mut eng.module;
            if module.instruments.is_empty() {
                drop(eng);
                self.show_import_as_new_report(
                    &[],
                    vec!["All 128 instruments are in use".into()],
                    Vec::new(),
                    None,
                );
                return;
            }
            let total = module.instruments.len();
            let cur = (self.selected_instrument.saturating_sub(1) as usize).min(total - 1);
            let prefer = Self::instrument_is_empty(&module.instruments[cur]).then_some(cur);
            let count = loaded.len();
            let (slots, make_group, slot_notice) =
                Self::choose_import_slots(module, count, prefer, group);
            if let Some(note) = slot_notice {
                notices.push(note);
            }
            if slots.is_empty() {
                drop(eng);
                self.show_import_as_new_report(
                    &[],
                    vec!["All 128 instruments are in use".into()],
                    Vec::new(),
                    None,
                );
                return;
            }
            let before = module.clone();
            let mut changed = false;
            for (i, (_path, stem, sample)) in loaded.into_iter().enumerate() {
                let Some(&slot) = slots.get(i) else {
                    overflow += 1;
                    continue;
                };
                let frames = sample.frames();
                let ins = &mut module.instruments[slot];
                *ins = Instrument::default();
                if ins.add_sample(sample).is_some() {
                    ins.sample_map = [0; 96];
                    ins.name = stem.chars().take(22).collect();
                    imported.push((slot, stem, frames));
                    changed = true;
                }
            }
            if make_group && imported.len() >= 2 {
                let contiguous = imported
                    .iter()
                    .enumerate()
                    .all(|(k, (slot, _, _))| *slot == imported[0].0 + k);
                if contiguous && module.instrument_groups.len() < MAX_INSTRUMENT_GROUPS {
                    let name = Self::unique_instrument_group_name(
                        &module.instrument_groups,
                        &desired_group,
                    );
                    let start = imported[0].0;
                    let count = imported.len();
                    module.instrument_groups.push(InstrumentGroup {
                        name: name.clone(),
                        start,
                        count,
                        collapsed: false,
                    });
                    module.sanitize_instrument_groups();
                    group_idx = module
                        .instrument_groups
                        .iter()
                        .position(|g| g.start == start && g.count == count && g.name == name);
                    if group_idx.is_some() {
                        group_name_out = Some(name);
                        changed = true;
                    }
                } else if contiguous {
                    notices.push("Group not created: instrument group limit reached".into());
                } else {
                    notices.push("Group not created: imported slots were not contiguous".into());
                }
            }
            module.modified |= changed;
            drop(eng);
            if changed {
                let label = if imported.len() == 1 {
                    "import audio instrument"
                } else {
                    "import audio instruments"
                };
                self.record_module_undo_labeled(before, label);
            }
        }
        if overflow > 0 {
            errors.push(format!(
                "{overflow} file(s) skipped: all 128 instruments are in use"
            ));
        }
        if let Some(parent) = last_dir {
            if !parent.as_os_str().is_empty() {
                self.last_dir = parent;
            }
        }
        if let Some(&(slot, _, _)) = imported.last() {
            self.selected_instrument_group = group_idx;
            self.instrument_sel = None;
            self.instrument_multi.clear();
            self.selected_group = None;
            self.apply_instrument_selection((slot + 1) as u8);
            self.selected_sample = 0;
            self.preview_cursor = None;
            self.preview_scrub_active = false;
            self.wave_sel = None;
            self.env_point_sel = None;
            self.selected_field = None;
            self.num_edit = None;
            self.ensure_instrument_scroll();
        }
        self.show_import_as_new_report(&imported, errors, notices, group_name_out.as_deref());
    }

    /// Import multiple audio files as additional samples in the currently
    /// selected instrument (Ctrl+I multi-selection in the audio browser).
    pub fn import_samples_into_current(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let last_dir = paths
            .last()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()));
        let (loaded, mut errors) = Self::decode_audio_import_paths(&paths);
        if loaded.is_empty() {
            let mut lines = Vec::new();
            for error in errors {
                lines.extend(wrap_text(&error, 62));
            }
            self.dialog = Some(Dialog::Message {
                title: "Import failed".into(),
                lines,
                error: true,
            });
            return;
        }
        let ins_idx = (self.selected_instrument.max(1) - 1) as usize;
        let mut imported = 0usize;
        let mut skipped = 0usize;
        let mut last_sample_idx = 0usize;
        let mut before_done = false;
        {
            let mut eng = self.lock();
            if ins_idx >= eng.module.instruments.len() {
                drop(eng);
                self.dialog = Some(Dialog::Message {
                    title: "Import failed".into(),
                    lines: vec!["Selected instrument slot does not exist.".into()],
                    error: true,
                });
                return;
            }
            let before = eng.module.clone();
            let mut changed = false;
            if eng
                .module
                .instruments
                .get(ins_idx)
                .is_some_and(|ins| ins.sid.is_some())
            {
                super::layers::convert_legacy_sid_to_layer_locked(&mut eng.module, ins_idx);
                changed = true;
            }
            {
                let ins = &mut eng.module.instruments[ins_idx];
                for (_path, stem, sample) in loaded {
                    if ins.samples.len() >= MAX_SAMPLES_PER_INSTRUMENT {
                        skipped += 1;
                        continue;
                    }
                    let next_idx = ins.samples.len();
                    if ins.add_sample(sample).is_some() {
                        if next_idx == 0 {
                            ins.sample_map = [0; 96];
                            if ins.name.is_empty() {
                                ins.name = stem.chars().take(22).collect();
                            }
                        }
                        last_sample_idx = next_idx;
                        imported += 1;
                        changed = true;
                    } else {
                        skipped += 1;
                    }
                }
            }
            if changed {
                eng.module.modified = true;
                before_done = true;
            }
            drop(eng);
            if before_done {
                self.record_module_undo_labeled(
                    before,
                    if imported == 1 {
                        "import sample"
                    } else {
                        "import samples"
                    },
                );
            }
        }
        if skipped > 0 {
            errors.push(format!(
                "{skipped} file(s) skipped: this instrument already has the maximum of 16 samples"
            ));
        }
        if let Some(parent) = last_dir {
            if !parent.as_os_str().is_empty() {
                self.last_dir = parent;
            }
        }
        if imported > 0 {
            self.selected_sample = last_sample_idx;
            self.preview_cursor = None;
            self.preview_scrub_active = false;
            self.wave_sel = None;
            self.selected_field = None;
            self.num_edit = None;
            self.set_status(format!(
                "Imported {} audio file(s) as sample(s) in instrument {:02X}",
                imported,
                ins_idx + 1
            ));
        }
        if !errors.is_empty() {
            let mut lines = Vec::new();
            if imported > 0 {
                lines.push(format!(
                    "Imported {} audio file(s) into instrument {:02X}.",
                    imported,
                    ins_idx + 1
                ));
            }
            for error in errors {
                lines.extend(wrap_text(&error, 62));
            }
            self.dialog = Some(Dialog::Message {
                title: if imported == 0 {
                    "Import failed".into()
                } else {
                    "Some files skipped".into()
                },
                lines,
                error: imported == 0,
            });
        }
    }

    pub fn import_sample_from(&mut self, path: PathBuf) {
        let audio = match audiofile::load_audio_file(&path) {
            Ok(a) => a,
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
        let new_sample = audiofile::audio_to_sample(&audio, &stem);
        let frames = new_sample.frames();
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
                if eng
                    .module
                    .instruments
                    .get(ins_idx)
                    .is_some_and(|ins| ins.sid.is_some())
                {
                    super::layers::convert_legacy_sid_to_layer_locked(&mut eng.module, ins_idx);
                }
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
        self.preview_cursor = None;
        self.preview_scrub_active = false;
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
        self.instrument_multi.clear();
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
            data: vec![0.0; 256].into(),
            volume: 64,
            finetune: 0,
            panning: 128,
            rel_note: 0,
            loop_start: 0,
            loop_length: 0,
            loop_type: LoopType::None,
            bits: 16,
            generator: None,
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
            self.preview_cursor = None;
            self.preview_scrub_active = false;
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
            let legacy_sid = eng
                .module
                .instruments
                .get(ins_idx)
                .is_some_and(|ins| ins.sid.is_some())
                && smp_idx == 0;
            let exists = legacy_sid
                || eng
                    .module
                    .instruments
                    .get(ins_idx)
                    .map(|ins| smp_idx < ins.samples.len())
                    .unwrap_or(false);
            if exists {
                before = Some(eng.module.clone());
                if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                    if legacy_sid {
                        ins.sid = None;
                        ins.samples.clear();
                        ins.sample_map = [0; 96];
                    } else {
                        ins.remove_sample(smp_idx);
                    }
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
            self.preview_cursor = None;
            self.preview_scrub_active = false;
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
                self.instrument_multi.clear();
                self.selected_instrument = (idx + 1) as u8;
                self.selected_sample = 0;
                self.preview_cursor = None;
                self.preview_scrub_active = false;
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
    /// empty) and open the audio browser so the import creates a new instrument.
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
                self.instrument_multi.clear();
                self.selected_group = None;
                self.apply_instrument_selection((idx + 1) as u8);
                self.selected_sample = 0;
                self.wave_sel = None;
                self.env_point_sel = None;
                self.selected_field = None;
                self.num_edit = None;
                self.ensure_instrument_scroll();
                self.open_file_browser(FileMode::ImportSample);
                if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                    state.import_as_new = true;
                    state.filename_focus = false;
                }
                self.set_status(format!(
                    "Import audio as new instrument {:02X} - select one or more WAV, MP3 or FLAC files",
                    idx + 1
                ));
            }
            None => self.set_status("All 128 instruments are in use"),
        }
    }

    /// Ask before clearing the selected non-empty instrument(s); empty
    /// selections just report that there is nothing to remove.
    pub fn request_remove_instrument(&mut self) {
        if self.selected_instrument_group.is_some() {
            // The sidebar '-' button removes the selected instrument group
            // (ungroup only; member instruments are kept).
            self.remove_selected_instrument_group();
            return;
        }
        let total = self.lock().module.instruments.len().min(MAX_INSTRUMENTS);
        let selected = self.instrument_selection_within(total);
        let targets: Vec<(usize, String)> = {
            let eng = self.lock();
            selected
                .iter()
                .filter_map(|&idx| {
                    let ins = eng.module.instruments.get(idx)?;
                    (!Self::instrument_is_empty(ins)).then(|| (idx, ins.name.trim().to_string()))
                })
                .collect()
        };
        if targets.is_empty() {
            if selected.len() == 1 {
                self.set_status(format!(
                    "Instrument {:02X} is already empty",
                    selected[0] + 1
                ));
            } else {
                self.set_status("Selected instruments are already empty");
            }
            return;
        }
        let (title, message) = if targets.len() == 1 {
            let (idx, name) = &targets[0];
            let label = if name.is_empty() {
                format!("Instrument {:02X}", idx + 1)
            } else {
                format!("Instrument {:02X} '{}'", idx + 1, name)
            };
            (
                "Remove instrument".to_string(),
                format!(
                    "Remove {label}? Its samples, sample map and envelopes will be cleared; pattern notes stay."
                ),
            )
        } else {
            let mut slots: Vec<String> = targets
                .iter()
                .take(8)
                .map(|(idx, _)| format!("{:02X}", idx + 1))
                .collect();
            if targets.len() > 8 {
                slots.push("...".to_string());
            }
            (
                "Remove instruments".to_string(),
                format!(
                    "Remove {} instruments ({})? Their samples, sample maps and envelopes will be cleared; pattern notes stay.",
                    targets.len(),
                    slots.join(", ")
                ),
            )
        };
        self.dialog = Some(Dialog::Confirm {
            title,
            message,
            action: ConfirmAction::RemoveInstrument,
        });
    }

    /// Clear the selected instrument slot(s) (samples, map, envelopes) as one
    /// undo step. Pattern references by instrument number remain unchanged.
    pub fn remove_selected_instrument(&mut self) {
        let total = self.lock().module.instruments.len().min(MAX_INSTRUMENTS);
        let selected = self.instrument_selection_within(total);
        let targets: Vec<usize> = {
            let eng = self.lock();
            selected
                .iter()
                .copied()
                .filter(|&idx| {
                    eng.module
                        .instruments
                        .get(idx)
                        .is_some_and(|ins| !Self::instrument_is_empty(ins))
                })
                .collect()
        };
        if targets.is_empty() {
            if selected.len() == 1 {
                self.set_status(format!(
                    "Instrument {:02X} is already empty",
                    selected[0] + 1
                ));
            } else {
                self.set_status("Selected instruments are already empty");
            }
            return;
        }
        let before = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            for &idx in &targets {
                eng.module.instruments[idx] = Instrument::default();
            }
            eng.module.modified = true;
            before
        };
        if self.preview_active || self.sample_preview_active || self.midi_preview_owned {
            self.lock().stop_preview();
        }
        self.preview_active = false;
        self.sample_preview_active = false;
        self.preview_cursor = None;
        self.preview_scrub_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
        self.midi_active_note = None;
        let count = targets.len();
        let label = if count == 1 {
            "remove instrument"
        } else {
            "remove instruments"
        };
        self.record_module_undo_labeled(before, label);
        self.instrument_sel = None;
        self.instrument_multi.clear();
        self.selected_sample = 0;
        self.wave_sel = None;
        self.env_point_sel = None;
        self.selected_field = None;
        self.num_edit = None;
        self.clamp_selection();
        if count == 1 {
            self.set_status(format!("Removed instrument {:02X}", targets[0] + 1));
        } else {
            let mut slots: Vec<String> = targets
                .iter()
                .take(8)
                .map(|idx| format!("{:02X}", idx + 1))
                .collect();
            if count > 8 {
                slots.push("...".to_string());
            }
            self.set_status(format!(
                "Removed {count} instruments ({})",
                slots.join(", ")
            ));
        }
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
        self.instrument_multi.clear();
        self.selected_instrument = (target + 1) as u8;
        self.selected_sample = 0;
        self.preview_cursor = None;
        self.preview_scrub_active = false;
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
        self.preview_cursor = None;
        self.preview_scrub_active = false;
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
        self.instrument_multi.clear();
        self.selected_instrument = (target + 1) as u8;
        self.selected_sample = 0;
        self.preview_cursor = None;
        self.preview_scrub_active = false;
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
