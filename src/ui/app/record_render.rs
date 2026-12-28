//! Audio recording and offline render-to-sample workflows.

use super::*;

use minifb::Key;

/// How long the dialog waits for a background input-open/scan before letting
/// the user try a different device (a broken ALSA/audio-server route can make
/// CPAL's device open block indefinitely).
const RECORDER_OPEN_TIMEOUT: Duration = Duration::from_secs(8);
const RECORDER_LIST_TIMEOUT: Duration = Duration::from_secs(5);

impl App {
    // ---- Audio input recording -------------------------------------------

    pub fn open_audio_record(&mut self) {
        self.grid_record_intent = false;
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
        if let Some(rec) = self.recorder.take() {
            Self::discard_recorder_bg(rec);
        }
        self.recorder_open = None;
        self.recorder_list = None;
        self.recorder_default_failed = false;
        let remembered = self.input_audio_device.clone();
        if self.async_io {
            // Device enumeration and CPAL stream opening can block on a broken
            // audio-server route, so run both on worker threads and keep the
            // dialog responsive. A remembered input is selected once the list
            // arrives instead of opening the system default first.
            self.dialog = Some(Dialog::AudioRecord(AudioRecordState {
                devices: Vec::new(),
                device_row: 0,
                scroll: 0,
                target_new: true,
                slice_after: true,
                recording: false,
                message: if remembered.is_some() {
                    "Scanning input devices...".into()
                } else {
                    "Scanning input devices and opening the default input...".into()
                },
            }));
            if let Some(name) = remembered {
                self.start_recorder_list(Some(name), true);
            } else {
                self.start_recorder_list(None, false);
                self.start_recorder_open(None);
            }
        } else {
            self.dialog = Some(Dialog::AudioRecord(AudioRecordState {
                devices: Vec::new(),
                device_row: 0,
                scroll: 0,
                target_new: true,
                slice_after: true,
                recording: false,
                message: "Audio input capture needs an interactive audio session".into(),
            }));
        }
        self.set_status(
            "Record audio: Enter/Space starts or stops; T target; S slice-after; Esc cancels",
        );
    }

    /// Open Record Audio for adding a recorded sound as a new layer in the
    /// currently selected instrument (used by the New Layer chooser). Slice
    /// After stays on so the take can be split immediately.
    pub fn open_audio_record_as_layer(&mut self) {
        self.open_audio_record();
        if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
            st.target_new = false;
            st.slice_after = true;
        }
        self.set_status(
            "Record new layer: Enter/Space starts or stops; S slice-after; Esc cancels",
        );
    }

    /// Open Record Audio from GRID setup: the take becomes a new instrument,
    /// Slice opens automatically with Instrument Group + Create GRID defaults,
    /// and applying lands in the new GRID.
    pub fn open_audio_record_for_grid(&mut self) {
        self.open_audio_record();
        self.grid_record_intent = true;
        if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
            st.target_new = true;
            st.slice_after = true;
        }
        self.set_status(
            "Record for GRID: Enter/Space starts or stops; take opens Slice -> Group + GRID",
        );
    }

    /// Close the record dialog, discarding any take in progress.
    pub fn close_audio_record(&mut self) {
        self.grid_record_intent = false;
        if let Some(rec) = self.recorder.take() {
            Self::discard_recorder_bg(rec);
        }
        self.recorder_open = None;
        self.recorder_list = None;
        self.dialog = None;
        self.set_status("Audio record closed");
    }

    /// Cancel/drop a recorder off the UI thread (CPAL stream teardown can wait
    /// on the audio server).
    fn discard_recorder_bg(rec: crate::recorder::Recorder) {
        let _ = std::thread::spawn(move || {
            rec.cancel();
            drop(rec);
        });
    }

    /// Start opening an input device on a worker thread. Any previous stream
    /// is cancelled and dropped on that worker, never on the UI thread.
    fn start_recorder_open(&mut self, device_name: Option<String>) {
        let old = self.recorder.take();
        let is_default = device_name.is_none();
        let shown = device_name
            .clone()
            .unwrap_or_else(|| "the system default".to_string());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            if let Some(old) = old {
                old.cancel();
                drop(old);
            }
            let _ = tx.send(crate::recorder::Recorder::open(device_name.as_deref()));
        });
        self.recorder_open = Some(RecorderOpenPending {
            rx,
            shown: shown.clone(),
            is_default,
            started: Instant::now(),
        });
        if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
            st.recording = false;
            st.message = format!("Opening {shown}...");
        }
        self.set_status(format!("Opening audio input: {shown}"));
    }

    /// Start scanning input devices on a worker thread.
    fn start_recorder_list(&mut self, wanted: Option<String>, reopen: bool) {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::recorder::list_input_devices());
        });
        self.recorder_list = Some(RecorderListPending {
            rx,
            wanted,
            reopen,
            started: Instant::now(),
        });
        if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
            st.message = "Scanning input devices...".into();
        }
    }

    /// True while a background input device open is still running.
    pub fn recorder_opening(&self) -> bool {
        self.recorder_open.is_some()
    }

    /// When the system default input cannot be opened (broken audio-server
    /// route/timeout), fall back to the first listed hardware input so
    /// recording works without hunting for the right row.
    fn recorder_default_fallback(&mut self) {
        let first = match self.dialog.as_ref() {
            Some(Dialog::AudioRecord(st)) => st.devices.first().map(|d| d.name.clone()),
            _ => None,
        };
        if let Some(name) = first {
            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                let total = st.devices.len() + 1;
                st.device_row = 1;
                st.scroll = visible_scroll_offset(st.scroll, 1, total, RECORD_DEVICES_VISIBLE);
            }
            self.recorder_default_failed = false;
            self.start_recorder_open(Some(name));
        } else {
            self.recorder_default_failed = true;
        }
    }

    fn audio_record_selected_name(&self) -> Option<String> {
        match self.dialog.as_ref() {
            Some(Dialog::AudioRecord(st)) if st.device_row > 0 => {
                st.devices.get(st.device_row - 1).map(|d| d.name.clone())
            }
            _ => None,
        }
    }

    /// Remember the chosen input device (`None` = system default) for the
    /// next time the record dialog opens.
    fn remember_recorder_input(&mut self, name: Option<String>) {
        if self.input_audio_device == name {
            return;
        }
        let saved = name.clone();
        self.input_audio_device = name;
        if let Some(path) = self.settings_path.clone() {
            crate::ui::settings::update(&path, |s| {
                s.input_audio_device = saved;
            });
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
        self.remember_recorder_input(name.clone());
        if !self.async_io {
            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                st.message = "Audio input capture needs an interactive audio session".into();
            }
            return;
        }
        self.start_recorder_open(name);
    }

    pub fn recorder_toggle_slice_after(&mut self) {
        if self.grid_record_intent {
            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                st.slice_after = true;
                st.message = "GRID recording always opens Slice after stopping".into();
            }
            return;
        }
        let mut on = false;
        if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
            if st.recording {
                st.message = "Stop recording before changing options".into();
                return;
            }
            st.slice_after = !st.slice_after;
            on = st.slice_after;
            st.message = if on {
                "Stopping the take will open the Slice planner".into()
            } else {
                "Stopping the take will add the sample without opening Slice".into()
            };
        }
        if on {
            self.set_status("Slice after recording: ON");
        } else {
            self.set_status("Slice after recording: OFF");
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
        self.start_recorder_list(wanted, true);
    }

    pub fn recorder_set_target(&mut self, target_new: bool) {
        if self.grid_record_intent && !target_new {
            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                st.target_new = true;
                st.slice_after = true;
                st.message =
                    "GRID recording creates a new instrument, then slices to Group + GRID".into();
            }
            return;
        }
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
            let Some(rec) = self.recorder.take() else {
                if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                    st.recording = false;
                    st.message = "Input stream is not open".into();
                }
                return;
            };
            let captured = rec.stop();
            let _ = std::thread::spawn(move || drop(rec));
            let Some(captured) = captured else {
                if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                    st.recording = false;
                    st.message = "Nothing was captured".into();
                }
                return;
            };
            let target_new = st.target_new;
            let slice_after = st.slice_after;
            let seconds = captured.seconds();
            let channels = captured.channels;
            let rate = captured.sample_rate;
            let sample = crate::recorder::captured_to_sample(&captured, "Recording");
            self.dialog = None;
            match self.finish_recorded_take(sample, target_new, slice_after) {
                Ok((slot, smp_idx, frames)) => {
                    let msg = format!(
                        "Recorded {:.2}s ({} {} Hz, {} frames) as sample {:02X} of instrument {:02X}",
                        seconds,
                        if channels == 2 { "stereo" } else { "mono" },
                        rate,
                        frames,
                        smp_idx,
                        slot + 1
                    );
                    if !matches!(self.dialog, Some(Dialog::SampleSlice(_))) {
                        self.set_status(msg);
                    }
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
                    st.message = if self.recorder_open.is_some() {
                        "Opening input device - please wait".into()
                    } else if self.recorder_list.is_some() {
                        "Scanning input devices - please wait".into()
                    } else {
                        "No input device is open - pick one or press R to rescan".into()
                    };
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
    /// gone, applies background device-list/open results, surfaces backend
    /// errors, and reports whether meters/timer need a redraw.
    pub fn poll_recorder(&mut self) -> bool {
        if !matches!(self.dialog, Some(Dialog::AudioRecord(_))) {
            let had = self.recorder.is_some()
                || self.recorder_open.is_some()
                || self.recorder_list.is_some();
            if let Some(rec) = self.recorder.take() {
                Self::discard_recorder_bg(rec);
            }
            self.recorder_open = None;
            self.recorder_list = None;
            return had;
        }
        let mut changed = false;

        // ---- Background device list result --------------------------------
        if self.recorder_list.is_some() {
            let mut clear = false;
            let mut outcome: Option<Result<Vec<crate::recorder::InputDevice>, String>> = None;
            let mut timed_out = false;
            {
                let pending = self.recorder_list.as_ref().unwrap();
                match pending.rx.try_recv() {
                    Ok(res) => {
                        clear = true;
                        outcome = Some(res);
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        clear = true;
                        outcome = Some(Err("input device scan stopped unexpectedly".into()));
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        if pending.started.elapsed() >= RECORDER_LIST_TIMEOUT {
                            clear = true;
                            timed_out = true;
                        }
                    }
                }
            }
            let pending = if clear {
                changed = true;
                self.recorder_list.take()
            } else {
                None
            };
            if let Some(pending) = pending {
                if let Some(result) = outcome {
                    match result {
                        Ok(devices) => {
                            let row = pending
                                .wanted
                                .and_then(|name| devices.iter().position(|d| d.name == name))
                                .map_or(0, |idx| idx + 1);
                            let count = devices.len() + 1;
                            let fallback_name = devices.first().map(|d| d.name.clone());
                            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                                st.devices = devices;
                                st.device_row = row.min(count.saturating_sub(1));
                                st.scroll = visible_scroll_offset(
                                    0,
                                    st.device_row,
                                    count,
                                    RECORD_DEVICES_VISIBLE,
                                );
                                if !pending.reopen
                                    && self.recorder_open.is_none()
                                    && self.recorder.is_none()
                                    && st.message.starts_with("Scanning input devices")
                                {
                                    st.message = format!("{count} input device(s) found");
                                }
                            }
                            if pending.reopen {
                                let name = self.audio_record_selected_name();
                                self.start_recorder_open(name);
                            } else if self.recorder_default_failed
                                && self.recorder_open.is_none()
                                && self.recorder.is_none()
                            {
                                if let Some(name) = fallback_name {
                                    if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                                        st.device_row = 1;
                                        st.scroll = visible_scroll_offset(
                                            st.scroll,
                                            1,
                                            st.devices.len() + 1,
                                            RECORD_DEVICES_VISIBLE,
                                        );
                                    }
                                    self.recorder_default_failed = false;
                                    self.start_recorder_open(Some(name));
                                }
                            }
                        }
                        Err(e) => {
                            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                                st.devices.clear();
                                st.device_row = 0;
                                st.scroll = 0;
                                st.message = if pending.reopen {
                                    format!("Could not list input devices: {e}")
                                } else {
                                    e
                                };
                            }
                            if pending.reopen
                                && self.recorder.is_none()
                                && self.recorder_open.is_none()
                            {
                                self.start_recorder_open(None);
                            }
                        }
                    }
                } else if timed_out {
                    if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                        if pending.reopen || st.message.starts_with("Scanning input devices") {
                            st.message =
                                "Listing input devices timed out - press R to rescan".into();
                        }
                    }
                    if pending.reopen && self.recorder.is_none() && self.recorder_open.is_none() {
                        self.start_recorder_open(None);
                    }
                }
            }
        }

        // ---- Background input-open result ---------------------------------
        if self.recorder_open.is_some() {
            let mut clear = false;
            let mut outcome: Option<Result<crate::recorder::Recorder, String>> = None;
            let mut timed_out = false;
            {
                let pending = self.recorder_open.as_ref().unwrap();
                match pending.rx.try_recv() {
                    Ok(res) => {
                        clear = true;
                        outcome = Some(res);
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        clear = true;
                        outcome = Some(Err("input open helper stopped unexpectedly".into()));
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        if pending.started.elapsed() >= RECORDER_OPEN_TIMEOUT {
                            clear = true;
                            timed_out = true;
                        }
                    }
                }
            }
            let pending = if clear {
                changed = true;
                self.recorder_open.take()
            } else {
                None
            };
            if let Some(pending) = pending {
                if let Some(result) = outcome {
                    match result {
                        Ok(rec) => {
                            self.recorder_default_failed = false;
                            let label = rec.info().label();
                            self.recorder = Some(rec);
                            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                                st.message = format!("{label} ready to record");
                            }
                        }
                        Err(e) => {
                            self.recorder = None;
                            if pending.is_default {
                                let has_devices = matches!(
                                    self.dialog.as_ref(),
                                    Some(Dialog::AudioRecord(st)) if !st.devices.is_empty()
                                );
                                if has_devices {
                                    self.recorder_default_fallback();
                                } else {
                                    self.recorder_default_failed = true;
                                    if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                                        st.message =
                                            "System default unavailable - pick an input device below"
                                                .into();
                                    }
                                }
                            } else if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                                st.message = format!("Could not open {}: {e}", pending.shown);
                            }
                        }
                    }
                } else if timed_out {
                    if let Some(rec) = self.recorder.take() {
                        Self::discard_recorder_bg(rec);
                    }
                    if pending.is_default {
                        let has_devices = matches!(
                            self.dialog.as_ref(),
                            Some(Dialog::AudioRecord(st)) if !st.devices.is_empty()
                        );
                        if has_devices {
                            self.recorder_default_fallback();
                        } else {
                            self.recorder_default_failed = true;
                            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                                st.message =
                                    "System default timed out - pick an input device below".into();
                            }
                        }
                    } else if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                        st.message = "Open timed out - pick another input device below".into();
                    }
                }
            }
        }

        // ---- Stream error reported by the audio callback ------------------
        let error = self.recorder.as_ref().and_then(|rec| rec.take_error());
        if let Some(err) = error {
            if let Some(rec) = self.recorder.take() {
                Self::discard_recorder_bg(rec);
            }
            if let Some(Dialog::AudioRecord(st)) = self.dialog.as_mut() {
                st.recording = false;
                st.message = format!("Input stream error: {err}");
            }
            return true;
        }
        // While a stream is open, keep redrawing so the live meters update
        // even before recording is armed.
        changed
            || self.recorder.is_some()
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
            Key::S if !recording => self.recorder_toggle_slice_after(),
            Key::R if !recording => self.recorder_rescan(),
            _ => {}
        }
    }

    // ---- Inserting samples -------------------------------------------------

    /// Insert a completed recording take and, when enabled, land in the Slice
    /// planner on that sample (one undo step from the insert).
    pub(super) fn finish_recorded_take(
        &mut self,
        sample: Sample,
        target_new: bool,
        slice_after: bool,
    ) -> Result<(usize, usize, usize), String> {
        let for_grid = std::mem::replace(&mut self.grid_record_intent, false);
        let inserted =
            self.insert_sample_targeted(sample, target_new, "record audio", "Recording")?;
        if slice_after {
            self.screen = Screen::Sample;
            if target_new {
                self.open_sample_slice();
            } else {
                self.open_sample_slice_for_layer();
            }
            if for_grid && matches!(self.dialog, Some(Dialog::SampleSlice(_))) {
                let target = self.grid_target_channel;
                if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
                    st.destination = SliceDestinationUi::InstrumentGroup;
                    st.create_grid = true;
                    st.grid_base_channel = target;
                }
                self.recompute_sample_slice();
                self.screen = Screen::Grid;
                self.grid_setup_mode = true;
                self.set_status(
                    "Recorded - slice the take: Del removes a slice, Enter builds Group + GRID",
                );
            }
        }
        Ok(inserted)
    }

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
        self.reset_sample_view();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn app_with_new_song() -> App {
        let engine = Arc::new(Mutex::new(Engine::new(Module::new(4), 44100)));
        App::new(engine, false, "test".into(), None)
    }

    fn pulse_recording() -> Sample {
        let frames = 6000usize;
        let mut interleaved = vec![0.0f32; frames * 2];
        for start in [500usize, 2000, 3500] {
            for i in start..start + 220 {
                interleaved[i * 2] = 0.6;
                interleaved[i * 2 + 1] = -0.3;
            }
        }
        Sample {
            name: "Recording".into(),
            data: Pcm::from_interleaved_stereo(interleaved),
            volume: 64,
            ..Sample::default()
        }
    }

    #[test]
    fn finish_recorded_take_opens_slice_planner_when_enabled() {
        let mut app = app_with_new_song();
        app.screen = Screen::Instrument;
        let inserted = app
            .finish_recorded_take(pulse_recording(), true, true)
            .unwrap();
        assert_eq!(inserted.0, 0);
        assert_eq!(app.screen, Screen::Sample);
        assert_eq!(app.selected_instrument, 1);
        assert_eq!(app.selected_sample, 0);
        assert_eq!(app.undo.len(), 1, "one undo step for the recording insert");
        match app.dialog.as_ref() {
            Some(Dialog::SampleSlice(st)) => {
                assert_eq!(st.slot, 0);
                assert_eq!(st.sample, 0);
                assert!(st.valid, "{}", st.message);
                assert_eq!(st.bounds.len(), 4);
                assert_eq!(st.bounds[0], 500);
                assert_eq!(st.bounds[3], 6000);
                assert!(st.bounds[1].abs_diff(2000) <= 2);
                assert!(st.bounds[2].abs_diff(3500) <= 2);
            }
            other => panic!("expected Slice dialog after recording, got {other:?}"),
        }

        // Recording into the current instrument (New Layer -> Record) opens
        // the Slice planner defaulted to splitting the take into layers.
        let mut app = app_with_new_song();
        app.screen = Screen::Instrument;
        let inserted = app
            .finish_recorded_take(pulse_recording(), false, true)
            .unwrap();
        assert_eq!(inserted, (0, 0, 6000));
        assert_eq!(app.screen, Screen::Sample);
        assert!(matches!(
            app.dialog.as_ref(),
            Some(Dialog::SampleSlice(st))
                if st.destination == SliceDestinationUi::LayersInInstrument
                    && st.slot == 0
                    && st.valid
        ));

        // With Slice After off the take is simply inserted and selected.
        let mut app = app_with_new_song();
        app.screen = Screen::Instrument;
        app.finish_recorded_take(pulse_recording(), true, false)
            .unwrap();
        assert_eq!(app.screen, Screen::Instrument);
        assert!(app.dialog.is_none());
        assert_eq!(app.selected_instrument, 1);
        assert_eq!(app.lock().module.instruments[0].samples.len(), 1);
        assert_eq!(app.undo.len(), 1);

        // A too-short take still inserts; the planner declines to open.
        let mut app = app_with_new_song();
        let tiny = Sample {
            name: "Recording".into(),
            data: vec![0.25; 32].into(),
            ..Sample::default()
        };
        app.finish_recorded_take(tiny, true, true).unwrap();
        assert!(app.dialog.is_none());
        assert!(app
            .status
            .as_ref()
            .is_some_and(|(m, _)| m.contains("too short to slice")));
        assert_eq!(app.lock().module.instruments[0].samples.len(), 1);
    }

    #[test]
    fn finish_recorded_take_for_grid_opens_group_grid_planner() {
        let mut app = app_with_new_song();
        app.screen = Screen::Grid;
        app.grid_setup_mode = true;
        app.grid_target_channel = Some(2);
        app.grid_record_intent = true;
        app.finish_recorded_take(pulse_recording(), true, true)
            .unwrap();
        assert_eq!(app.screen, Screen::Grid);
        assert!(app.grid_setup_mode);
        assert!(!app.grid_record_intent, "intent consumed by the take");
        assert!(matches!(
            app.dialog.as_ref(),
            Some(Dialog::SampleSlice(st))
                if st.destination == SliceDestinationUi::InstrumentGroup
                    && st.create_grid
                    && st.grid_base_channel == Some(2)
                    && st.valid
        ));
        // Applying builds the group + GRID on the setup target channel and
        // lands in the GRID editor.
        app.slice_confirm();
        assert!(app.dialog.is_none());
        assert_eq!(app.screen, Screen::Grid);
        assert!(!app.grid_setup_mode);
        {
            let eng = app.lock();
            assert_eq!(eng.module.grids.len(), 1);
            let grid = &eng.module.grids[0];
            assert_eq!(grid.name, "Recording SLC");
            assert_eq!(grid.base_channel, 2);
            assert_eq!(grid.columns.len(), 3);
            assert!(eng.module.channels >= 5);
        }

        // Cancelling Slice returns to GRID setup with the raw take kept.
        let mut app = app_with_new_song();
        app.screen = Screen::Grid;
        app.grid_setup_mode = true;
        app.grid_record_intent = true;
        app.finish_recorded_take(pulse_recording(), true, true)
            .unwrap();
        app.slice_cancel();
        assert!(app.dialog.is_none());
        assert_eq!(app.screen, Screen::Grid);
        assert!(app.grid_setup_mode);
        assert!(app.lock().module.grids.is_empty());
        assert_eq!(app.lock().module.instruments[0].samples.len(), 1);

        // Record-for-GRID locks target/Slice After and closes cleanly.
        let mut app = app_with_new_song();
        app.open_audio_record_for_grid();
        assert!(app.grid_record_intent);
        assert!(matches!(
            app.dialog.as_ref(),
            Some(Dialog::AudioRecord(st)) if st.target_new && st.slice_after
        ));
        app.recorder_set_target(false);
        app.recorder_toggle_slice_after();
        assert!(matches!(
            app.dialog.as_ref(),
            Some(Dialog::AudioRecord(st)) if st.target_new && st.slice_after
        ));
        app.close_audio_record();
        assert!(!app.grid_record_intent);
        assert!(app.dialog.is_none());
    }
}
