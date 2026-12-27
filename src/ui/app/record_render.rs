//! Audio recording and offline render-to-sample workflows.

use super::*;

use minifb::Key;

impl App {
    // ---- Audio input recording -------------------------------------------

    pub fn open_audio_record(&mut self) {
        // Stop transport and previews first so microphone capture does not
        // pick up LoomTrak playing back through the speakers, and the record
        // dialog's modal keys cannot leave unseen audio running.
        {
            let mut eng = self.lock();
            eng.stop();
            eng.stop_preview();
        }
        self.clear_live_record_state();
        self.preview_active = false;
        self.sample_preview_active = false;
        self.preview_cursor = None;
        self.preview_scrub_active = false;
        self.pattern_preview_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
        self.recorder = None;
        let mut message = String::new();
        let devices = if self.async_io {
            match crate::recorder::list_input_devices() {
                Ok(devices) => devices,
                Err(e) => {
                    message = e;
                    Vec::new()
                }
            }
        } else {
            message = "Audio input capture needs an interactive audio session".into();
            Vec::new()
        };
        let mut recorder = None;
        if self.async_io && message.is_empty() {
            match crate::recorder::Recorder::open(None) {
                Ok(rec) => {
                    message = format!("{} ready to record", rec.info().label());
                    recorder = Some(rec);
                }
                Err(e) => message = e,
            }
        }
        self.recorder = recorder;
        self.dialog = Some(Dialog::AudioRecord(AudioRecordState {
            devices,
            device_row: 0,
            scroll: 0,
            target_new: true,
            recording: false,
            message,
        }));
        self.set_status("Record audio: Enter/Space starts or stops; T target; Esc cancels");
    }

    /// Close the record dialog, discarding any take in progress.
    pub fn close_audio_record(&mut self) {
        if let Some(rec) = self.recorder.take() {
            rec.cancel();
        }
        self.dialog = None;
        self.set_status("Audio record closed");
    }

    fn audio_record_selected_name(&self) -> Option<String> {
        match self.dialog.as_ref() {
            Some(Dialog::AudioRecord(st)) if st.device_row > 0 => {
                st.devices.get(st.device_row - 1).map(|d| d.name.clone())
            }
            _ => None,
        }
    }

    pub fn recorder_move(&mut self, delta: i32) {
        let (row, recording, total) = match self.dialog.as_ref() {
            Some(Dialog::AudioRecord(st)) => (st.device_row, st.recording, st.devices.len() + 1),
            _ => return,
        };
        if recording {
            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                st.message = "Stop recording before changing the input device".into();
            }
            return;
        }
        let next = (row as i32 + delta).clamp(0, total.saturating_sub(1) as i32) as usize;
        self.recorder_select_device(next);
    }

    pub fn recorder_select_device(&mut self, row: usize) {
        let (row, recording, total) = match self.dialog.as_ref() {
            Some(Dialog::AudioRecord(st)) => (
                row.min(st.devices.len()),
                st.recording,
                st.devices.len() + 1,
            ),
            _ => return,
        };
        if recording {
            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                st.message = "Stop recording before changing the input device".into();
            }
            return;
        }
        let name = match self.dialog.as_ref() {
            Some(Dialog::AudioRecord(st)) if row > 0 => {
                st.devices.get(row - 1).map(|d| d.name.clone())
            }
            _ => None,
        };
        if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
            st.device_row = row;
            st.scroll = visible_scroll_offset(st.scroll, row, total, RECORD_DEVICES_VISIBLE);
        }
        if !self.async_io {
            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                st.message = "Audio input capture needs an interactive audio session".into();
            }
            return;
        }
        let shown = name
            .clone()
            .unwrap_or_else(|| "the system default".to_string());
        match crate::recorder::Recorder::open(name.as_deref()) {
            Ok(rec) => {
                let label = rec.info().label();
                self.recorder = Some(rec);
                if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                    st.message = format!("{label} ready to record");
                }
            }
            Err(e) => {
                self.recorder = None;
                if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                    st.message = format!("Could not open {shown}: {e}");
                }
            }
        }
    }

    pub fn recorder_rescan(&mut self) {
        let recording = matches!(
            self.dialog.as_ref(),
            Some(Dialog::AudioRecord(st)) if st.recording
        );
        if recording {
            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                st.message = "Stop recording before rescanning input devices".into();
            }
            return;
        }
        if !self.async_io {
            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                st.message = "Audio input capture needs an interactive audio session".into();
            }
            return;
        }
        let wanted = self.audio_record_selected_name();
        match crate::recorder::list_input_devices() {
            Ok(devices) => {
                let row = wanted
                    .and_then(|name| devices.iter().position(|d| d.name == name))
                    .map_or(0, |idx| idx + 1);
                if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                    let count = devices.len() + 1;
                    st.devices = devices;
                    st.device_row = row.min(count.saturating_sub(1));
                    st.scroll = 0;
                    st.message = format!("{count} input device(s) found");
                }
                if self.async_io {
                    self.recorder_select_device(row);
                }
            }
            Err(e) => {
                if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                    st.devices.clear();
                    st.device_row = 0;
                    st.scroll = 0;
                    st.message = e;
                }
            }
        }
    }

    pub fn recorder_set_target(&mut self, target_new: bool) {
        if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
            st.target_new = target_new;
            st.message = if target_new {
                "Recording goes to a new instrument".into()
            } else {
                "Recording is added to the current instrument".into()
            };
        }
    }

    fn sample_destination_available(&self, target_new: bool) -> Result<(), String> {
        let eng = self.lock();
        let module = &eng.module;
        let cur = (self.selected_instrument.max(1) - 1) as usize;
        if target_new {
            if module
                .instruments
                .get(cur)
                .is_some_and(Self::instrument_is_empty)
                || Self::first_empty_instrument_except(module, Some(cur)).is_some()
            {
                Ok(())
            } else {
                Err("All 128 instruments are in use".into())
            }
        } else if module
            .instruments
            .get(cur)
            .is_some_and(|i| i.samples.len() < MAX_SAMPLES_PER_INSTRUMENT)
        {
            Ok(())
        } else {
            Err("This instrument already has the maximum of 16 samples".into())
        }
    }

    pub fn recorder_toggle(&mut self) {
        let Some(Dialog::AudioRecord(st)) = self.dialog.as_ref() else {
            return;
        };
        if st.recording {
            let Some(rec) = self.recorder.as_ref() else {
                if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                    st.recording = false;
                    st.message = "Input stream is not open".into();
                }
                return;
            };
            let captured = rec.stop();
            let Some(captured) = captured else {
                if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                    st.recording = false;
                    st.message = "Nothing was captured".into();
                }
                return;
            };
            let target_new = st.target_new;
            let seconds = captured.seconds();
            let channels = captured.channels;
            let rate = captured.sample_rate;
            let sample = crate::recorder::captured_to_sample(&captured, "Recording");
            // Drop the stream before inserting so the dialog is fully closed.
            self.recorder = None;
            self.dialog = None;
            match self.insert_sample_targeted(sample, target_new, "record audio", "Recording") {
                Ok((slot, smp_idx, frames)) => {
                    self.set_status(format!(
                        "Recorded {:.2}s ({} {} Hz, {} frames) as sample {:02X} of instrument {:02X}",
                        seconds,
                        if channels == 2 { "stereo" } else { "mono" },
                        rate,
                        frames,
                        smp_idx,
                        slot + 1
                    ));
                }
                Err(e) => {
                    self.dialog = Some(Dialog::Message {
                        title: "Record failed".into(),
                        lines: wrap_text(&e, 62),
                        error: true,
                    });
                }
            }
        } else {
            let target_new = st.target_new;
            if let Err(e) = self.sample_destination_available(target_new) {
                if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                    st.message = e;
                }
                return;
            }
            let Some(rec) = self.recorder.as_ref() else {
                if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                    st.message = "No input device is open - pick one or press R to rescan".into();
                }
                return;
            };
            match rec.start() {
                Ok(()) => {
                    if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                        st.recording = true;
                        st.message = "Recording... press Enter or Space to stop and add".into();
                    }
                    self.set_status("Recording audio...");
                }
                Err(e) => {
                    if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                        st.message = e;
                    }
                }
            }
        }
    }

    /// Called once per UI frame: drops the input stream when the dialog is
    /// gone, surfaces backend errors, and reports whether meters/timer need a
    /// redraw.
    pub fn poll_recorder(&mut self) -> bool {
        if !matches!(self.dialog, Some(Dialog::AudioRecord(_))) {
            if self.recorder.is_some() {
                self.recorder = None;
                return true;
            }
            return false;
        }
        let error = self.recorder.as_ref().and_then(|rec| rec.take_error());
        if let Some(err) = error {
            self.recorder = None;
            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                st.recording = false;
                st.message = format!("Input stream error: {err}");
            }
            return true;
        }
        // While a stream is open, keep redrawing so the live meters update
        // even before recording is armed.
        self.recorder.is_some()
            || matches!(self.dialog.as_ref(), Some(Dialog::AudioRecord(st)) if st.recording)
    }

    pub(crate) fn handle_audio_record_key(&mut self, key: Key) {
        let recording = matches!(
            self.dialog.as_ref(),
            Some(Dialog::AudioRecord(st)) if st.recording
        );
        match key {
            Key::Escape => self.close_audio_record(),
            Key::Enter | Key::Space => self.recorder_toggle(),
            Key::Up => self.recorder_move(-1),
            Key::Down => self.recorder_move(1),
            Key::PageUp => self.recorder_move(-4),
            Key::PageDown => self.recorder_move(4),
            Key::Home => self.recorder_select_device(0),
            Key::End => {
                let last = match self.dialog.as_ref() {
                    Some(Dialog::AudioRecord(st)) => st.devices.len(),
                    _ => 0,
                };
                self.recorder_select_device(last);
            }
            Key::T if !recording => {
                let next = match self.dialog.as_ref() {
                    Some(Dialog::AudioRecord(st)) => !st.target_new,
                    _ => return,
                };
                self.recorder_set_target(next);
            }
            Key::R if !recording => self.recorder_rescan(),
            _ => {}
        }
    }

    // ---- Inserting samples -------------------------------------------------

    /// Add `sample` as a new instrument (reusing the current slot if empty) or
    /// as an extra sample on the current instrument. Records one undo step and
    /// selects the new sample.
    pub(super) fn insert_sample_targeted(
        &mut self,
        sample: Sample,
        target_new: bool,
        undo_label: &'static str,
        default_name: &str,
    ) -> Result<(usize, usize, usize), String> {
        let cur = (self.selected_instrument.max(1) - 1) as usize;
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        if eng.module.instruments.is_empty() {
            return Err("This song has no instrument slots".into());
        }
        let before = eng.module.clone();
        let result: Result<(usize, usize, bool), String> = (|| {
            let module = &mut eng.module;
            if target_new {
                let slot = if module
                    .instruments
                    .get(cur)
                    .is_some_and(Self::instrument_is_empty)
                {
                    cur
                } else {
                    Self::first_empty_instrument_except(module, Some(cur))
                        .ok_or_else(|| "All 128 instruments are in use".to_string())?
                };
                let ins = &mut module.instruments[slot];
                *ins = Instrument::default();
                let idx = ins
                    .add_sample(sample)
                    .ok_or_else(|| "Could not add sample".to_string())?;
                ins.sample_map = [0; 96];
                ins.name = default_name.chars().take(22).collect();
                Ok((slot, idx, true))
            } else {
                if cur >= module.instruments.len() {
                    return Err("Selected instrument slot does not exist".into());
                }
                if module.instruments[cur].sid.is_some() {
                    super::layers::convert_legacy_sid_to_layer_locked(module, cur);
                }
                let ins = &mut module.instruments[cur];
                let idx = ins.add_sample(sample).ok_or_else(|| {
                    "This instrument already has the maximum of 16 samples".to_string()
                })?;
                if idx == 0 {
                    ins.sample_map = [0; 96];
                    if ins.name.trim().is_empty() {
                        ins.name = default_name.chars().take(22).collect();
                    }
                }
                Ok((cur, idx, false))
            }
        })();
        let (slot, smp_idx, created_new_instrument) = result?;
        eng.module.modified = true;
        let frames = eng.module.instruments[slot].samples[smp_idx].frames();
        drop(eng);
        self.record_module_undo_labeled(before, undo_label);
        if created_new_instrument {
            self.selected_instrument_group = None;
            self.instrument_sel = None;
            self.instrument_multi.clear();
            self.selected_group = None;
            self.apply_instrument_selection((slot + 1) as u8);
            self.selected_sample = smp_idx;
        } else {
            self.selected_sample = smp_idx;
        }
        self.wave_sel = None;
        self.env_point_sel = None;
        self.selected_field = None;
        self.num_edit = None;
        self.preview_cursor = None;
        self.preview_scrub_active = false;
        self.ensure_instrument_scroll();
        Ok((slot, smp_idx, frames))
    }

    // ---- Offline render to sample -----------------------------------------

    pub fn open_sample_render(&mut self) {
        let channels = self.lock().module.channels.max(1);
        let channel = self.cursor_channel.min(channels.saturating_sub(1));
        self.dialog = Some(Dialog::SampleRender(SampleRenderState {
            scope: SampleRenderScope::Pattern,
            channel,
            target_new: true,
            normalize: false,
            message: String::new(),
        }));
        self.set_status(
            "Render to sample: Left/Right scope  Up/Down channel (CHANNEL)  T target  N normalize  Enter render",
        );
    }

    fn sample_render_channel_count(&self) -> usize {
        self.lock().module.channels.max(1)
    }

    pub fn sample_render_set_scope(&mut self, scope: usize) {
        let channels = self.sample_render_channel_count();
        if let Some(Dialog::SampleRender(st)) = self.dialog.as_mut() {
            st.scope = match scope {
                0 => SampleRenderScope::Pattern,
                1 => SampleRenderScope::Channel,
                _ => SampleRenderScope::Song,
            };
            st.channel = st.channel.min(channels.saturating_sub(1));
            st.message.clear();
        }
    }

    pub fn sample_render_step_channel(&mut self, delta: i32) {
        let channels = self.sample_render_channel_count() as i32;
        if let Some(Dialog::SampleRender(st)) = self.dialog.as_mut() {
            if st.scope != SampleRenderScope::Channel {
                return;
            }
            st.channel = (st.channel as i32 + delta).clamp(0, (channels - 1).max(0)) as usize;
            st.message.clear();
        }
    }

    pub fn sample_render_set_target(&mut self, target_new: bool) {
        if let Some(Dialog::SampleRender(st)) = self.dialog.as_mut() {
            st.target_new = target_new;
            st.message.clear();
        }
    }

    pub fn sample_render_toggle_normalize(&mut self) {
        if let Some(Dialog::SampleRender(st)) = self.dialog.as_mut() {
            st.normalize = !st.normalize;
            st.message.clear();
        }
    }

    pub fn sample_render_cancel(&mut self) {
        self.dialog = None;
        self.set_status("Render to sample cancelled");
    }

    pub fn sample_render_confirm(&mut self) {
        let Some(Dialog::SampleRender(st)) = self.dialog.as_ref() else {
            return;
        };
        let scope = st.scope;
        let channel = st.channel;
        let target_new = st.target_new;
        let normalize = st.normalize;
        if let Err(e) = self.sample_destination_available(target_new) {
            if let Some(Dialog::SampleRender(st)) = self.dialog.as_mut() {
                st.message = e;
            }
            return;
        }
        let (module, mix, pattern_idx, channels, limiter_enabled, limiter_ceiling_db) = {
            let eng = self.lock();
            (
                eng.module.clone(),
                eng.mix_snapshot(),
                self.current_pattern_index(&eng.module),
                eng.module.channels.max(1),
                eng.limiter_enabled(),
                eng.limiter_ceiling_db(),
            )
        };
        let (target, sample_name, default_inst) = match scope {
            SampleRenderScope::Pattern => (
                crate::resample::BounceTarget::Pattern {
                    pattern: pattern_idx,
                    channel: None,
                },
                format!("P{pattern_idx:02X} mix"),
                format!("P{pattern_idx:02X} render"),
            ),
            SampleRenderScope::Channel => {
                if channel >= channels {
                    if let Some(Dialog::SampleRender(st)) = self.dialog.as_mut() {
                        st.message = format!(
                            "Channel {:02X} does not exist (song has {} channels)",
                            channel + 1,
                            channels
                        );
                    }
                    return;
                }
                (
                    crate::resample::BounceTarget::Pattern {
                        pattern: pattern_idx,
                        channel: Some(channel),
                    },
                    format!("P{pattern_idx:02X} ch{:02X}", channel + 1),
                    format!("P{pattern_idx:02X} ch{:02X}", channel + 1),
                )
            }
            SampleRenderScope::Song => {
                let title = module.name.trim();
                let name: String = if title.is_empty() {
                    "Song mix".to_string()
                } else {
                    title.chars().take(22).collect()
                };
                (crate::resample::BounceTarget::Song, name.clone(), name)
            }
        };
        self.set_status("Rendering to sample...");
        match crate::resample::render_to_sample_with_limiter(
            &module,
            &mix,
            target,
            crate::resample::RESAMPLE_SAMPLE_RATE,
            crate::resample::RESAMPLE_MAX_SECONDS,
            normalize,
            &sample_name,
            limiter_enabled,
            limiter_ceiling_db as f64,
        ) {
            Ok(result) => {
                let seconds = result.seconds;
                let frames = result.frames;
                let truncated = result.truncated;
                match self.insert_sample_targeted(
                    result.sample,
                    target_new,
                    "render to sample",
                    &default_inst,
                ) {
                    Ok((slot, smp_idx, _)) => {
                        self.dialog = None;
                        let mut msg = format!(
                            "Rendered '{}' ({:.2}s, {} frames, stereo 44.1 kHz) as sample {:02X} of instrument {:02X}",
                            sample_name, seconds, frames, smp_idx, slot + 1
                        );
                        if truncated {
                            msg.push_str(" - stopped at the 2:00 cap");
                        }
                        self.set_status(msg);
                    }
                    Err(e) => {
                        if let Some(Dialog::SampleRender(st)) = self.dialog.as_mut() {
                            st.message = e;
                        }
                    }
                }
            }
            Err(e) => {
                if let Some(Dialog::SampleRender(st)) = self.dialog.as_mut() {
                    st.message = e;
                }
            }
        }
    }

    pub(crate) fn handle_sample_render_key(&mut self, key: Key) {
        let scope = match self.dialog.as_ref() {
            Some(Dialog::SampleRender(st)) => st.scope.index(),
            _ => return,
        };
        match key {
            Key::Escape => self.sample_render_cancel(),
            Key::Enter => self.sample_render_confirm(),
            Key::Left | Key::Right | Key::Tab => {
                let next = if key == Key::Left {
                    (scope + 2) % 3
                } else {
                    (scope + 1) % 3
                };
                self.sample_render_set_scope(next);
            }
            Key::Up => self.sample_render_step_channel(-1),
            Key::Down => self.sample_render_step_channel(1),
            Key::N => self.sample_render_toggle_normalize(),
            Key::T => {
                let next = match self.dialog.as_ref() {
                    Some(Dialog::SampleRender(st)) => !st.target_new,
                    _ => return,
                };
                self.sample_render_set_target(next);
            }
            _ => {}
        }
    }
}
