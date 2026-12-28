//! Modal dialog and context-help keyboard handlers.

use super::*;

impl App {
    pub(super) fn handle_context_help_key(&mut self, key: Key) {
        let in_detail = self
            .context_help
            .as_ref()
            .is_some_and(|s| s.detail_item.is_some());
        let can_back = self
            .context_help
            .as_ref()
            .is_some_and(|s| s.detail_item.is_some() || s.full_manual);
        match key {
            Key::F1 => self.close_context_help(),
            Key::Backspace if can_back => self.context_help_back(),
            Key::Escape => {
                if can_back {
                    self.context_help_back();
                } else {
                    self.close_context_help();
                }
            }
            Key::Left | Key::Up | Key::PageUp => {
                if in_detail {
                    self.context_help_step_item(-1);
                } else {
                    self.cycle_context_help(-1);
                }
            }
            Key::Right | Key::Down | Key::PageDown => {
                if in_detail {
                    self.context_help_step_item(1);
                } else {
                    self.cycle_context_help(1);
                }
            }
            _ => {
                if let Some(n) = number_key_value(key) {
                    if (1..=9).contains(&n) {
                        self.open_context_help_item(n - 1);
                    }
                }
            }
        }
    }

    pub(super) fn handle_dialog_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        let Some(dialog) = self.dialog.as_ref() else {
            return;
        };
        if key == Key::F1 {
            self.open_context_help();
            return;
        }
        match dialog {
            Dialog::Message { .. } => {
                if matches!(key, Key::Enter | Key::Escape | Key::Space) {
                    self.dialog = None;
                }
            }
            Dialog::Confirm { .. } => match key {
                Key::Enter | Key::Y => self.confirm_yes(),
                Key::Escape | Key::N | Key::Backspace => self.execute_action(Action::ConfirmNo),
                _ => {}
            },
            Dialog::CloseConfirm { .. } => match key {
                Key::Enter | Key::S | Key::Y => self.execute_action(Action::CloseSave),
                Key::D | Key::N => self.execute_action(Action::CloseDiscard),
                Key::Escape | Key::Backspace => self.execute_action(Action::CloseCancel),
                _ => {}
            },
            Dialog::DropImport { .. } => match key {
                Key::G => self.execute_action(Action::DropImportGrouped),
                Key::S | Key::Enter => self.execute_action(Action::DropImportSeparate),
                Key::Escape | Key::Backspace => self.execute_action(Action::DropImportCancel),
                _ => {}
            },
            Dialog::Prompt { .. } => match key {
                Key::Enter => self.commit_prompt(),
                Key::Escape => {
                    self.dialog = None;
                }
                Key::Backspace => {
                    if let Some(Dialog::Prompt { value, .. }) = self.dialog.as_mut() {
                        value.pop();
                    }
                }
                Key::Space => {
                    if !self.text_callback_active {
                        if let Some(Dialog::Prompt { value, max_len, .. }) = self.dialog.as_mut() {
                            if value.chars().count() < *max_len {
                                value.push(' ');
                            }
                        }
                    }
                }
                _ => {
                    if !self.text_callback_active {
                        if let Some(c) = key_to_char(key, shift) {
                            if let Some(Dialog::Prompt { value, max_len, .. }) =
                                self.dialog.as_mut()
                            {
                                if value.chars().count() < *max_len && !c.is_control() {
                                    value.push(c);
                                }
                            }
                        }
                    }
                }
            },
            Dialog::File(_) => self.handle_file_dialog_key(key, shift, ctrl),
            Dialog::FxAssist(_) => self.handle_fx_assist_key(key, shift, ctrl),
            Dialog::PatternTools(_) => self.handle_pattern_tools_key(key, shift, ctrl),
            Dialog::SoundLab(_) => self.handle_sound_lab_key(key, shift, ctrl),
            Dialog::WavExport => {
                if matches!(key, Key::Escape) {
                    self.cancel_wav_export();
                }
            }
            Dialog::LanePicker(_) => self.handle_lane_picker_key(key),
            Dialog::SongList(_) => self.handle_song_list_key(key),
            Dialog::AudioDevices(_) => self.handle_audio_devices_key(key),
            Dialog::AudioRecord(_) => self.handle_audio_record_key(key),
            Dialog::SampleRender(_) => self.handle_sample_render_key(key),
            Dialog::SampleSlice(_) => self.handle_sample_slice_key(key),
            Dialog::MidiExport(_) => self.handle_midi_export_key(key, shift, ctrl),
            Dialog::MixAnalysis(_) => self.handle_mix_analysis_key(key, shift, ctrl),
            Dialog::ScaleEditor(_) => self.handle_scale_editor_key(key, shift, ctrl),
            Dialog::Welcome => {
                if matches!(key, Key::Escape | Key::Enter) {
                    self.dialog = None;
                }
            }
            Dialog::AiAssist => {
                if self.ai_state.pending_write.is_some() {
                    match key {
                        Key::Enter | Key::Y => self.ai_resolve_write(true),
                        Key::Escape | Key::N | Key::Backspace => self.ai_resolve_write(false),
                        _ => {}
                    }
                } else {
                    match key {
                        Key::Escape => {
                            self.ai_state.drag = None;
                            self.dialog = None;
                        }
                        Key::Tab => self.ai_cycle_field(),
                        Key::Enter => {
                            if self.ai_state.tab == AiTab::Chat {
                                self.ai_send_prompt();
                            } else {
                                self.ai_save_config();
                            }
                        }
                        Key::Backspace => self.ai_text_backspace(),
                        Key::Delete => self.ai_text_delete(),
                        Key::Left => self.ai_move_cursor(-1),
                        Key::Right => self.ai_move_cursor(1),
                        Key::Home => self.ai_cursor_home(),
                        Key::End => self.ai_cursor_end(),
                        Key::Up => self.ai_history_prev(),
                        Key::Down => self.ai_history_next(),
                        _ => {
                            if !ctrl && !self.text_callback_active {
                                if let Some(c) = key_to_char(key, shift) {
                                    if !c.is_control() {
                                        self.ai_text_push(c);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Dialog::Routing(_) => self.handle_routing_key(key, shift, ctrl),
            Dialog::MasterFx => match key {
                Key::Escape => {
                    self.master_fx_knob_drag = None;
                    if self.midi_learn.take().is_some() {
                        self.set_status("MIDI learn cancelled");
                    } else {
                        self.dialog = None;
                    }
                }
                Key::Left => {
                    let cur = self.master_fx_selected.min(11);
                    self.execute_action(Action::MasterFxSelectKnob((cur + 11) % 12));
                }
                Key::Right => {
                    let cur = self.master_fx_selected.min(11);
                    self.execute_action(Action::MasterFxSelectKnob((cur + 1) % 12));
                }
                Key::L => self.execute_action(Action::MasterFxLearnMidi),
                Key::U => self.execute_action(Action::MasterFxClearMidi),
                Key::Space => {
                    let playing = self.lock().playing;
                    if playing {
                        self.execute_action(Action::PauseResume);
                    } else {
                        self.execute_action(Action::PlaySong);
                    }
                }
                Key::B | Key::M => self.execute_action(Action::MasterFxToggle),
                Key::Key1 => self.execute_action(Action::MasterFxStageToggle(0)),
                Key::Key2 => self.execute_action(Action::MasterFxStageToggle(1)),
                Key::Key3 => self.execute_action(Action::MasterFxStageToggle(2)),
                Key::S => self.execute_action(Action::MasterFxDelaySyncToggle),
                Key::LeftBracket | Key::RightBracket => {
                    let presets = crate::master_fx::master_fx_presets();
                    if !presets.is_empty() {
                        let cur = {
                            let eng = self.lock();
                            presets
                                .iter()
                                .position(|(_, p)| p == &eng.module.master_fx)
                                .unwrap_or(0)
                        };
                        let next = if key == Key::LeftBracket {
                            (cur + presets.len() - 1) % presets.len()
                        } else {
                            (cur + 1) % presets.len()
                        };
                        self.execute_action(Action::MasterFxPreset(next));
                    }
                }
                _ => {}
            },
            Dialog::GridInstrument(_) => self.handle_grid_picker_key(key),
            Dialog::GridGen(_) => self.handle_grid_gen_key(key, shift),
            Dialog::GridAcidPreset(st) => match key {
                Key::Escape => self.execute_action(Action::GridAcidPresetCancel),
                Key::Enter => {
                    let n = st.entries.len();
                    if n > 0 {
                        let idx = st.entries[st.selected.min(n - 1)];
                        self.execute_action(Action::GridAcidPresetApply(idx));
                    }
                }
                Key::Up => {
                    if let Some(Dialog::GridAcidPreset(st)) = self.dialog.as_mut() {
                        st.move_selection(-1, crate::ui::layout::GRID_ACID_PRESET_VISIBLE);
                    }
                }
                Key::Down => {
                    if let Some(Dialog::GridAcidPreset(st)) = self.dialog.as_mut() {
                        st.move_selection(1, crate::ui::layout::GRID_ACID_PRESET_VISIBLE);
                    }
                }
                Key::PageUp => {
                    if let Some(Dialog::GridAcidPreset(st)) = self.dialog.as_mut() {
                        st.move_selection(
                            -(crate::ui::layout::GRID_ACID_PRESET_VISIBLE as i32),
                            crate::ui::layout::GRID_ACID_PRESET_VISIBLE,
                        );
                    }
                }
                Key::PageDown => {
                    if let Some(Dialog::GridAcidPreset(st)) = self.dialog.as_mut() {
                        st.move_selection(
                            crate::ui::layout::GRID_ACID_PRESET_VISIBLE as i32,
                            crate::ui::layout::GRID_ACID_PRESET_VISIBLE,
                        );
                    }
                }
                Key::Home => {
                    if let Some(Dialog::GridAcidPreset(st)) = self.dialog.as_mut() {
                        st.select(0, crate::ui::layout::GRID_ACID_PRESET_VISIBLE);
                    }
                }
                Key::End => {
                    if let Some(Dialog::GridAcidPreset(st)) = self.dialog.as_mut() {
                        let last = st.entries.len().saturating_sub(1);
                        st.select(last, crate::ui::layout::GRID_ACID_PRESET_VISIBLE);
                    }
                }
                _ => {}
            },
            Dialog::GridSelect(st) => {
                let selected = st.selected;
                let total = self.lock().module.grids.len();
                let visible = crate::ui::layout::GRID_SELECT_VISIBLE;
                match key {
                    Key::Escape => self.execute_action(Action::GridSelectClose),
                    Key::Enter => {
                        if selected < total {
                            self.execute_action(Action::GridSelect(selected));
                        }
                    }
                    Key::Up => {
                        if let Some(Dialog::GridSelect(st)) = self.dialog.as_mut() {
                            st.move_selection(-1, total, visible);
                        }
                    }
                    Key::Down => {
                        if let Some(Dialog::GridSelect(st)) = self.dialog.as_mut() {
                            st.move_selection(1, total, visible);
                        }
                    }
                    Key::PageUp => {
                        if let Some(Dialog::GridSelect(st)) = self.dialog.as_mut() {
                            st.move_selection(-(visible as i32), total, visible);
                        }
                    }
                    Key::PageDown => {
                        if let Some(Dialog::GridSelect(st)) = self.dialog.as_mut() {
                            st.move_selection(visible as i32, total, visible);
                        }
                    }
                    Key::Home => {
                        if let Some(Dialog::GridSelect(st)) = self.dialog.as_mut() {
                            st.select(0, total, visible);
                        }
                    }
                    Key::End => {
                        if let Some(Dialog::GridSelect(st)) = self.dialog.as_mut() {
                            st.select(total.saturating_sub(1), total, visible);
                        }
                    }
                    _ => {}
                }
            }
            Dialog::GridSidPicker(_) => match key {
                Key::Escape => self.grid_sid_picker_cancel(),
                Key::Enter => self.grid_sid_picker_confirm(),
                Key::Space => self.grid_sid_picker_toggle_selected(),
                Key::Up => self.grid_sid_picker_move(-1),
                Key::Down => self.grid_sid_picker_move(1),
                Key::Left | Key::PageUp => {
                    self.grid_sid_picker_move(-(crate::ui::layout::GRID_SID_ROWS as i32))
                }
                Key::Right | Key::PageDown => {
                    self.grid_sid_picker_move(crate::ui::layout::GRID_SID_ROWS as i32)
                }
                Key::Home => self.grid_sid_picker_select(0),
                Key::End => {
                    let n = crate::grid::sid_preset_indices().len().saturating_sub(1);
                    self.grid_sid_picker_select(n);
                }
                Key::C => self.grid_sid_picker_clear(),
                Key::D => self.grid_sid_picker_default(),
                _ => {}
            },
            Dialog::StarterLayerPicker(st) => match key {
                Key::Escape => self.execute_action(Action::StarterLayerCancel),
                Key::Enter => self.execute_action(Action::StarterLayerAdd(st.selected)),
                Key::Space => self.execute_action(Action::StarterLayerPreview),
                Key::Up => self.starter_layer_move(-1),
                Key::Down => self.starter_layer_move(1),
                Key::Home => self.starter_layer_select(0),
                Key::End => {
                    let n = crate::starter::STARTER_KIT_COUNT.max(1);
                    self.starter_layer_select(n - 1);
                }
                _ => {}
            },
            Dialog::NewLayerType => match key {
                Key::Escape => {
                    self.dialog = None;
                    self.set_status("New layer cancelled");
                }
                Key::Key1 | Key::S => self.execute_action(Action::NewLayerTypeChoose(0)),
                Key::Key2 | Key::D => self.execute_action(Action::NewLayerTypeChoose(1)),
                Key::Key3 | Key::F => self.execute_action(Action::NewLayerTypeChoose(2)),
                Key::Key4 | Key::I => self.execute_action(Action::NewLayerTypeChoose(3)),
                Key::Key5 | Key::L => self.execute_action(Action::NewLayerTypeChoose(4)),
                Key::Key6 | Key::R => self.execute_action(Action::NewLayerRecord),
                _ => {}
            },
            Dialog::AddInstrument => match key {
                Key::Escape => self.execute_action(Action::InstrumentAddCancel),
                Key::Enter | Key::L => self.execute_action(Action::InstrumentAddSoundLab),
                Key::N => self.execute_action(Action::InstrumentAddNew),
                Key::W => self.execute_action(Action::InstrumentAddWav),
                Key::S => self.execute_action(Action::InstrumentAddStarter),
                Key::A => self.execute_action(Action::InstrumentAddLoom3),
                Key::Key1 => self.execute_action(Action::InstrumentAddKit(0)),
                Key::Key2 => self.execute_action(Action::InstrumentAddKit(1)),
                Key::Key3 => self.execute_action(Action::InstrumentAddKit(2)),
                Key::Key4 => self.execute_action(Action::InstrumentAddKit(3)),
                Key::Key5 => self.execute_action(Action::InstrumentAddKit(4)),
                _ => {}
            },
            Dialog::ImportNotes(_) => self.handle_import_notes_key(key),
            Dialog::SongInfo => {
                if ctrl && key == Key::PageUp {
                    self.song_step(-1);
                } else if ctrl && key == Key::PageDown {
                    self.song_step(1);
                } else if matches!(key, Key::Escape | Key::Enter | Key::Space) {
                    self.dialog = None;
                } else if key == Key::N {
                    self.open_rename_module();
                } else if key == Key::T {
                    self.open_rename_tracker();
                }
            }
            Dialog::AudioMonitor => match key {
                Key::Escape | Key::Enter => {
                    self.dialog = None;
                    self.set_status("Audio monitor closed");
                }
                Key::L => self.toggle_audio_limiter(),
                Key::Left => {
                    let idx = self.lock().limiter_ceiling_preset();
                    self.set_audio_limiter_ceiling(idx.saturating_sub(1));
                }
                Key::Right => {
                    let idx = self.lock().limiter_ceiling_preset();
                    let max = crate::engine::LIMITER_CEILING_PRESETS.len() - 1;
                    self.set_audio_limiter_ceiling((idx + 1).min(max));
                }
                Key::R => self.reset_audio_counters(),
                Key::M => self.lower_master_five(),
                Key::D => self.open_audio_devices(),
                Key::B => self.audio_cycle_buffer(),
                Key::Minus => self.adjust_midi_record_offset(-5),
                Key::Equal => self.adjust_midi_record_offset(5),
                Key::Key0 => self.reset_midi_record_offset(),
                _ => {}
            },
        }
    }

    pub(super) fn handle_audio_devices_key(&mut self, key: Key) {
        match key {
            Key::Escape => self.close_audio_devices(),
            Key::Enter | Key::Space => {
                if let Some(Dialog::AudioDevices(st)) = self.dialog.as_ref() {
                    let row = st.selected;
                    self.audio_devices_use(row);
                }
            }
            Key::R => self.audio_devices_rescan(),
            Key::Up => self.audio_devices_move(-1),
            Key::Down => self.audio_devices_move(1),
            Key::PageUp => self.audio_devices_move(-4),
            Key::PageDown => self.audio_devices_move(4),
            Key::Home => {
                if let Some(Dialog::AudioDevices(st)) = self.dialog.as_mut() {
                    st.selected = 0;
                    st.scroll = 0;
                }
            }
            Key::End => {
                if let Some(Dialog::AudioDevices(st)) = self.dialog.as_mut() {
                    st.selected = st.devices.len();
                    st.scroll = usize::MAX;
                    let (scroll, selected, total) = (st.scroll, st.selected, st.devices.len() + 1);
                    st.scroll = visible_scroll_offset(
                        scroll,
                        selected,
                        total,
                        crate::ui::layout::AUDIO_DEVICES_VISIBLE,
                    );
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle_import_notes_key(&mut self, key: Key) {
        match key {
            Key::Escape | Key::Enter | Key::Space => {
                self.execute_action(Action::ImportNotesClose);
            }
            _ => {
                if let Some(Dialog::ImportNotes(st)) = self.dialog.as_mut() {
                    let total = import_notes_lines(&st.notes, IMPORT_NOTES_WRAP).len();
                    let max_scroll = total.saturating_sub(IMPORT_NOTES_VISIBLE);
                    match key {
                        Key::Up => st.scroll = st.scroll.saturating_sub(1),
                        Key::Down => st.scroll = (st.scroll + 1).min(max_scroll),
                        Key::PageUp => {
                            st.scroll = st.scroll.saturating_sub(IMPORT_NOTES_VISIBLE);
                        }
                        Key::PageDown => {
                            st.scroll = (st.scroll + IMPORT_NOTES_VISIBLE).min(max_scroll);
                        }
                        Key::Home => st.scroll = 0,
                        Key::End => st.scroll = max_scroll,
                        _ => {}
                    }
                }
            }
        }
    }

    pub(super) fn handle_grid_picker_key(&mut self, key: Key) {
        match key {
            Key::Escape => self.execute_action(Action::GridPickCancel),
            Key::Enter | Key::Space => {
                let idx = match self.dialog.as_ref() {
                    Some(Dialog::GridInstrument(st)) => st.selected,
                    _ => return,
                };
                self.grid_apply_picker(idx);
            }
            Key::Up => self.grid_picker_move(-1),
            Key::Down => self.grid_picker_move(1),
            Key::PageUp => self.grid_picker_move(-(crate::grid::GRID_PICKER_VISIBLE as isize)),
            Key::PageDown => self.grid_picker_move(crate::grid::GRID_PICKER_VISIBLE as isize),
            Key::Home => {
                if let Some(Dialog::GridInstrument(st)) = self.dialog.as_mut() {
                    st.selected = 0;
                    st.scroll = 0;
                }
            }
            Key::End => {
                if let Some(Dialog::GridInstrument(st)) = self.dialog.as_mut() {
                    st.selected = MAX_INSTRUMENTS - 1;
                    st.scroll = st
                        .selected
                        .saturating_sub(crate::grid::GRID_PICKER_VISIBLE - 1);
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle_grid_gen_key(&mut self, key: Key, shift: bool) {
        if !matches!(self.dialog, Some(Dialog::GridGen(_))) {
            return;
        }
        match key {
            Key::Escape => {
                self.dialog = None;
                self.set_status("GRID generator closed");
            }
            Key::Enter => self.grid_generate_apply(),
            Key::Space => {
                if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
                    let f = st.active_field();
                    st.adjust_field(f, if shift { -1 } else { 1 });
                }
            }
            Key::Up | Key::PageUp => {
                if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
                    st.cycle_active_field(-1);
                }
            }
            Key::Down | Key::PageDown => {
                if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
                    st.cycle_active_field(1);
                }
            }
            Key::Tab => {
                if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
                    st.cycle_active_field(if shift { -1 } else { 1 });
                }
            }
            Key::Left | Key::Minus | Key::LeftBracket => {
                if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
                    let f = st.active_field();
                    st.adjust_field(f, -1);
                }
            }
            Key::Right | Key::Equal | Key::RightBracket => {
                if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
                    let f = st.active_field();
                    st.adjust_field(f, 1);
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle_song_list_key(&mut self, key: Key) {
        match key {
            Key::Escape => self.execute_action(Action::SongListClose),
            Key::Enter | Key::Space => {
                let idx = match self.dialog.as_ref() {
                    Some(Dialog::SongList(st)) => st.selected,
                    _ => return,
                };
                self.open_song_list_entry(idx);
            }
            Key::I => self.open_song_info(),
            Key::O => self.execute_action(Action::SongListOpenFile),
            Key::D => self.execute_action(Action::SongListImportSid),
            Key::N => self.execute_action(Action::SongListNew),
            Key::S => self.execute_action(Action::SongListSave),
            Key::A => self.execute_action(Action::SongListSaveAs),
            Key::P => self.execute_action(Action::SongListSaveProject),
            Key::W => self.execute_action(Action::SongListExportWav),
            Key::M => self.execute_action(Action::SongListExportMod),
            Key::T => self.execute_action(Action::SongListExportPatternWav),
            Key::Up => self.song_list_move(-1),
            Key::Down => self.song_list_move(1),
            Key::PageUp => self.song_list_move(-(SONG_LIST_VISIBLE as i32)),
            Key::PageDown => self.song_list_move(SONG_LIST_VISIBLE as i32),
            Key::Home => {
                if let Some(Dialog::SongList(st)) = self.dialog.as_mut() {
                    st.selected = 0;
                    st.scroll = 0;
                }
            }
            Key::End => {
                if let Some(Dialog::SongList(st)) = self.dialog.as_mut() {
                    st.selected = st.entries.len().saturating_sub(1);
                    st.scroll = visible_scroll_offset(
                        st.scroll,
                        st.selected,
                        st.entries.len(),
                        SONG_LIST_VISIBLE,
                    );
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle_lane_picker_key(&mut self, key: Key) {
        match key {
            Key::Escape => {
                self.dialog = None;
                self.set_status("Lane picker closed");
            }
            Key::Enter => {
                if let Some(Dialog::LanePicker(st)) = self.dialog.as_ref() {
                    let choice = st.selected;
                    self.lane_picker_apply(choice);
                }
            }
            Key::Up => self.lane_picker_move(-1),
            Key::Down => self.lane_picker_move(1),
            Key::PageUp => self.lane_picker_move(-6),
            Key::PageDown => self.lane_picker_move(6),
            Key::Home => {
                if let Some(Dialog::LanePicker(st)) = self.dialog.as_mut() {
                    st.selected = 0;
                    st.scroll = 0;
                }
            }
            Key::End => {
                let total = 2 + self.lock().module.patterns.len();
                if let Some(Dialog::LanePicker(st)) = self.dialog.as_mut() {
                    st.selected = total.saturating_sub(1);
                    let visible = LANE_PICKER_VISIBLE;
                    st.scroll = st.selected.saturating_sub(visible - 1);
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle_sound_lab_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        if self.dialog.is_none() {
            return;
        }
        let prompt_active = matches!(
            self.dialog.as_ref(),
            Some(Dialog::SoundLab(st)) if st.preset_save_prompt.is_some()
        );
        if prompt_active {
            match key {
                Key::Escape => self.sound_lab_cancel_save_preset(),
                Key::Enter => self.sound_lab_confirm_save_preset(),
                Key::Backspace => {
                    if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
                        st.pop_preset_prompt_char();
                    }
                }
                Key::Space => {
                    if !self.text_callback_active {
                        if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
                            st.push_preset_prompt_char(' ');
                        }
                    }
                }
                _ => {
                    if !ctrl && !self.text_callback_active {
                        if let Some(c) = key_to_char(key, shift) {
                            if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
                                st.push_preset_prompt_char(c);
                            }
                        }
                    }
                }
            }
            return;
        }
        let audio = matches!(
            self.dialog.as_ref(),
            Some(Dialog::SoundLab(st)) if st.target.is_audio()
        );
        // Shift+Up/Down changes the octave used by piano-key previews.
        if shift && !ctrl && matches!(key, Key::Up | Key::Down) {
            self.octave = if key == Key::Up {
                self.octave.saturating_sub(1)
            } else {
                (self.octave + 1).min(7)
            };
            self.sound_lab_stop_preview();
            self.set_status(format!("Sound Lab octave {}", self.octave));
            return;
        }
        if audio {
            match key {
                Key::Escape => {
                    self.sound_lab_stop_preview();
                    self.dialog = None;
                    self.set_status("Sound Lab closed");
                }
                Key::Enter => self.sound_lab_open_sample_editor(),
                Key::N => self.sound_lab_reset_to_new(),
                Key::A => self.sound_lab_start_add_sample(),
                Key::Space => self.sound_lab_preview(),
                _ => {
                    if !ctrl {
                        self.sound_lab_preview_piano_key(key);
                    }
                }
            }
            return;
        }
        // Piano keys audition the current draft. Shift+R keeps the noise-
        // reseed shortcut for Synth/Drum/FX; plain R is a piano key (F).
        if shift && !ctrl && key == Key::R {
            self.sound_lab_reseed();
            return;
        }
        if !ctrl && self.sound_lab_preview_piano_key(key) {
            return;
        }
        match key {
            Key::Escape => {
                self.sound_lab_stop_preview();
                self.dialog = None;
                self.set_status("Sound Lab closed");
            }
            Key::Up | Key::PageUp => {
                self.sound_lab_select_relative_preset(-1);
            }
            Key::Down | Key::PageDown => {
                self.sound_lab_select_relative_preset(1);
            }
            Key::Home => {
                let list = match self.dialog.as_ref() {
                    Some(Dialog::SoundLab(st)) => st.browser_entries(),
                    _ => return,
                };
                if let Some(&idx) = list.first() {
                    self.sound_lab_select_preset(idx);
                }
            }
            Key::End => {
                let list = match self.dialog.as_ref() {
                    Some(Dialog::SoundLab(st)) => st.browser_entries(),
                    _ => return,
                };
                if let Some(&idx) = list.last() {
                    self.sound_lab_select_preset(idx);
                }
            }
            Key::Tab => self.sound_lab_cycle_control(if shift { -1 } else { 1 }),
            Key::Left | Key::Minus | Key::LeftBracket => {
                self.sound_lab_step_active(if shift { -5 } else { -1 });
            }
            Key::Right | Key::Equal | Key::RightBracket => {
                self.sound_lab_step_active(if shift { 5 } else { 1 });
            }
            Key::Enter => {
                if shift {
                    self.sound_lab_save_as_new();
                } else if ctrl {
                    self.sound_lab_add_layer();
                } else {
                    self.sound_lab_apply_primary();
                }
            }
            Key::Space => self.sound_lab_preview(),
            Key::I => self.sound_lab_init(),
            Key::P => self.sound_lab_open_save_preset(),
            _ => {}
        }
    }

    pub(super) fn handle_pattern_tools_key(&mut self, key: Key, shift: bool, _ctrl: bool) {
        if self.dialog.is_none() {
            return;
        }
        match key {
            Key::Escape => {
                self.dialog = None;
                self.set_status("Pattern Tools closed");
            }
            Key::Enter => self.pattern_tools_apply(),
            Key::Up => {
                let cur = match self.dialog.as_ref() {
                    Some(Dialog::PatternTools(st)) => st.tool_index,
                    _ => return,
                };
                let n = pattern_tools::tool_count().max(1);
                self.pattern_tools_select((cur + n - 1) % n);
            }
            Key::Down => {
                let cur = match self.dialog.as_ref() {
                    Some(Dialog::PatternTools(st)) => st.tool_index,
                    _ => return,
                };
                let n = pattern_tools::tool_count().max(1);
                self.pattern_tools_select((cur + 1) % n);
            }
            Key::PageUp => {
                let cur = match self.dialog.as_ref() {
                    Some(Dialog::PatternTools(st)) => st.tool_index,
                    _ => return,
                };
                let n = pattern_tools::tool_count().max(1);
                self.pattern_tools_select((cur + n - 1) % n);
            }
            Key::PageDown => {
                let cur = match self.dialog.as_ref() {
                    Some(Dialog::PatternTools(st)) => st.tool_index,
                    _ => return,
                };
                let n = pattern_tools::tool_count().max(1);
                self.pattern_tools_select((cur + 1) % n);
            }
            Key::Home => self.pattern_tools_select(0),
            Key::End => self.pattern_tools_select(pattern_tools::tool_count().saturating_sub(1)),
            Key::Tab => self.pattern_tools_cycle_control(if shift { -1 } else { 1 }),
            Key::Left | Key::Minus | Key::LeftBracket => self.pattern_tools_step_active(-1),
            Key::Right | Key::Equal | Key::RightBracket => self.pattern_tools_step_active(1),
            _ => {}
        }
    }

    pub(super) fn handle_fx_assist_key(&mut self, key: Key, shift: bool, _ctrl: bool) {
        if self.dialog.is_none() {
            return;
        }
        match key {
            Key::Escape => {
                self.fx_assist_stop_preview();
                self.dialog = None;
                self.fx_drag = None;
                self.set_status("FX Assist closed");
            }
            Key::Enter => {
                if shift {
                    self.fx_assist_apply_next();
                } else {
                    self.fx_assist_apply();
                }
            }
            Key::Up => self.fx_assist_move_selection(-1),
            Key::Down => self.fx_assist_move_selection(1),
            Key::PageUp => self.fx_assist_move_selection(-6),
            Key::PageDown => self.fx_assist_move_selection(6),
            Key::Home => {
                self.execute_action(Action::FxAssistSelect(0));
            }
            Key::End => {
                let last = fx_assist::defs().len().saturating_sub(1);
                self.execute_action(Action::FxAssistSelect(last));
            }
            Key::Tab => self.fx_assist_cycle_control(if shift { -1 } else { 1 }),
            Key::Left | Key::Minus | Key::LeftBracket => self.fx_assist_adjust_active(-1),
            Key::Right | Key::Equal | Key::RightBracket => self.fx_assist_adjust_active(1),
            Key::Key1 => self.fx_assist_set_active_fraction(0),
            Key::Key2 => self.fx_assist_set_active_fraction(1),
            Key::Key3 => self.fx_assist_set_active_fraction(2),
            Key::Key4 => self.fx_assist_set_active_fraction(3),
            Key::Key5 => self.fx_assist_set_active_fraction(4),
            Key::Space => self.fx_assist_toggle_preview(),
            Key::A => self.fx_assist_toggle_auto_preview(),
            _ => {}
        }
    }

    pub(super) fn handle_file_dialog_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        let Some(Dialog::File(state)) = self.dialog.as_ref() else {
            return;
        };
        let mode = state.mode;
        let filename_mode = matches!(
            mode,
            FileMode::SaveModule
                | FileMode::SaveProject
                | FileMode::ExportWav
                | FileMode::ExportPatternWav
                | FileMode::ExportMod
                | FileMode::ExportMidi
        );
        let focus_name = filename_mode && state.filename_focus;
        let focus_location = state.location_focus;
        let import_mode = mode == FileMode::ImportSample;
        let import_as_new = state.import_as_new;
        let selected = state.selected;
        let total = state.entries.len();
        let last = total.saturating_sub(1);

        if key == Key::L && ctrl && !focus_location {
            self.file_focus_location();
            return;
        }
        if focus_location {
            match key {
                Key::Escape => self.file_location_cancel(),
                Key::Enter => self.file_submit_location(),
                Key::Tab => {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.location_focus = false;
                        state.filename_focus = filename_mode;
                        state.clamp_filename_cursor();
                        state.error = None;
                    }
                }
                Key::Left => self.file_location_move(-1),
                Key::Right => self.file_location_move(1),
                Key::Home => self.file_location_home(),
                Key::End => self.file_location_end(),
                Key::Backspace => self.file_location_backspace(),
                Key::Delete => self.file_location_delete(),
                _ => {
                    if !ctrl && !self.text_callback_active {
                        if let Some(c) = key_to_char(key, shift) {
                            if !c.is_control() {
                                if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                                    if state.location.chars().count() < 256 {
                                        state.location_insert(c);
                                        state.error = None;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            return;
        }
        if key == Key::B && !focus_name {
            self.file_bookmark_toggle();
            return;
        }
        if key == Key::F9 && filename_mode {
            self.execute_action(Action::FileSwitchLoad);
            return;
        }
        if import_mode {
            if key == Key::Space {
                self.file_toggle_mark_current();
                return;
            }
            if key == Key::G && import_as_new && !ctrl && !shift {
                self.file_toggle_group_import();
                return;
            }
            if key == Key::A && ctrl {
                self.file_select_all_audio();
                return;
            }
        }
        match key {
            Key::Escape => {
                self.file_cancel();
                return;
            }
            Key::Tab => {
                if filename_mode {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.filename_focus = !state.filename_focus;
                        state.error = None;
                    }
                }
                return;
            }
            Key::Left if focus_name => {
                if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                    state.filename_move_cursor(-1);
                }
                return;
            }
            Key::Right if focus_name => {
                if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                    state.filename_move_cursor(1);
                }
                return;
            }
            Key::Delete if focus_name => {
                if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                    state.filename_delete();
                    state.error = None;
                }
                return;
            }
            Key::Up => {
                if focus_name {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.filename_focus = false;
                    }
                } else {
                    self.file_select_move(selected.saturating_sub(1), shift);
                }
                return;
            }
            Key::Down => {
                if focus_name {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.filename_focus = false;
                    }
                } else {
                    self.file_select_move((selected + 1).min(last), shift);
                }
                return;
            }
            Key::PageUp => {
                self.file_select_move(selected.saturating_sub(FILE_VISIBLE_ROWS), shift);
                return;
            }
            Key::PageDown => {
                self.file_select_move((selected + FILE_VISIBLE_ROWS).min(last), shift);
                return;
            }
            Key::Home => {
                if focus_name {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.filename_cursor_home();
                    }
                } else {
                    self.file_select_move(0, shift);
                }
                return;
            }
            Key::End => {
                if focus_name {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.filename_cursor_end();
                    }
                } else {
                    self.file_select_move(last, shift);
                }
                return;
            }
            Key::Enter => {
                self.file_confirm();
                return;
            }
            Key::Backspace => {
                if focus_name {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.filename_backspace();
                        state.error = None;
                    }
                } else {
                    self.file_go_parent();
                }
                return;
            }
            _ => {}
        }
        if focus_name {
            if ctrl || self.text_callback_active {
                return;
            }
            if let Some(c) = key_to_char(key, shift) {
                if !c.is_control() {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        if state.filename.chars().count() < 64 {
                            state.filename_insert(c);
                            state.error = None;
                        }
                    }
                }
            }
        }
    }

    fn handle_scale_editor_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        let editing_name = matches!(
            self.dialog.as_ref(),
            Some(Dialog::ScaleEditor(st)) if st.editing_name
        );
        if editing_name {
            match key {
                Key::Enter | Key::Escape => {
                    if let Some(Dialog::ScaleEditor(st)) = self.dialog.as_mut() {
                        st.editing_name = false;
                    }
                    let sel = match self.dialog.as_ref() {
                        Some(Dialog::ScaleEditor(st)) => st.selected,
                        _ => None,
                    };
                    if let Some(idx) = sel {
                        let mut eng = self.lock();
                        if let Some(cs) = eng.module.custom_scales.get_mut(idx) {
                            *cs = cs.clone().sanitized();
                        }
                    }
                }
                Key::Backspace => self.scale_editor_name_backspace(),
                _ => {
                    if !ctrl {
                        if let Some(c) = key_to_char(key, shift) {
                            if !c.is_control() {
                                self.scale_editor_name_push(c);
                            }
                        }
                    }
                }
            }
            return;
        }
        match key {
            Key::Escape | Key::Enter => self.execute_action(Action::ScaleEditorClose),
            Key::Up | Key::Down => {
                let len = self.lock().module.custom_scales.len();
                if len == 0 {
                    return;
                }
                let next = match self.dialog.as_ref() {
                    Some(Dialog::ScaleEditor(st)) => {
                        let cur = st.selected.unwrap_or(0).min(len - 1);
                        if key == Key::Up {
                            (cur + len - 1) % len
                        } else {
                            (cur + 1) % len
                        }
                    }
                    _ => 0,
                };
                self.scale_editor_select(next);
            }
            Key::LeftBracket => {
                self.octave = self.octave.saturating_sub(1);
                self.set_status(format!("Scale preview octave {}", self.octave));
            }
            Key::RightBracket => {
                self.octave = (self.octave + 1).min(7);
                self.set_status(format!("Scale preview octave {}", self.octave));
            }
            _ => {}
        }
    }

    // ---- Mouse handling -----------------------------------------------------
}
