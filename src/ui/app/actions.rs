//! `impl App` methods extracted from the monolithic app module.

use super::*;

impl App {
    pub fn execute_action(&mut self, action: Action) {
        if !matches!(&action, Action::InstrumentGroupSelect(_)) {
            self.last_instrument_group_click = None;
        }
        if !matches!(&action, Action::InstrumentSelect(_)) {
            self.last_instrument_click = None;
        }
        if !matches!(
            &action,
            Action::SampleSelect(_)
                | Action::SamplePrev
                | Action::SampleNext
                | Action::SampleNew
                | Action::NewLayerTypeChoose(_)
        ) {
            self.last_layer_click = None;
        }
        match action {
            Action::Tab(s) => {
                let leaving_grid = self.screen == Screen::Grid && s != Screen::Grid;
                if s != self.screen {
                    self.stop_preview_if_active();
                    if leaving_grid {
                        self.stop_grid_preview_if_active();
                    }
                }
                self.pattern_menu_open = false;
                self.pattern_menu_hover = None;
                if s != Screen::Pattern {
                    self.pattern_edit = None;
                }
                self.screen = s;
                self.num_edit = None;
                self.selected_field = None;
                // Keep the pattern block/selection preview loop alive across
                // screen switches (only transient drag/preview state is
                // cleared) so changing tabs never restarts or stops playback.
                self.pattern_drag_active = false;
                self.pattern_drag_moved = false;
                self.pattern_row_drag = false;
                self.grid_sel = None;
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
                self.grid_note_latch = false;
                self.grid_palette_popup = None;
                self.grid_note_picker = None;
                self.grid_last_click = None;
                self.grid_paint_drag = false;
                self.grid_paint_last = None;
                self.grid_paint_before = None;
                if leaving_grid {
                    self.grid_setup_mode = false;
                }
                self.map_drag_active = false;
                self.map_drag_moved = false;
                self.map_drag_changed = false;
                self.map_drag_before = None;
                self.scale_menu_anchor = None;
                self.jam_scale_menu_open = false;
                self.jam_scale_menu_hover = None;
                self.chord_type_menu_open = false;
                self.arr_slot_menu = None;
                self.arr_slot_menu_hover = None;
                self.arr_pan_popup = None;
                self.arr_pan_drag = false;
                self.chord_type_menu_hover = None;
                self.theme_menu_open = false;
                self.theme_menu_hover = None;
                self.instrument_list_focus = false;
                if s == Screen::Jam {
                    self.sync_jam_page_to_focus();
                }
            }
            Action::PatternMenu => self.toggle_pattern_menu(),
            Action::PatternSelect(idx) => {
                let open_pattern = if self.screen == Screen::Orders {
                    let now = Instant::now();
                    let double = self.last_pattern_list_click.take().is_some_and(|(p, t)| {
                        p == idx && now.duration_since(t) <= Duration::from_millis(400)
                    });
                    if !double {
                        self.last_pattern_list_click = Some((idx, now));
                    }
                    double
                } else {
                    self.last_pattern_list_click = None;
                    false
                };
                self.select_pattern_for_edit(idx);
                if open_pattern {
                    self.screen = Screen::Pattern;
                }
            }
            Action::PatternMenuNew => self.pattern_menu_new_pattern(),
            Action::PatternMenuDelete => self.pattern_menu_delete(),
            Action::ThemeCycle => self.cycle_theme(),
            Action::ThemeMenu => self.theme_menu_toggle(),
            Action::ThemeSelect(idx) => self.theme_select(idx),
            Action::GroupCreate => self.create_channel_group(),
            Action::GroupSelect(idx) => self.select_channel_group(idx),
            Action::GroupMute(idx) => self.toggle_channel_group_mute(idx),
            Action::GroupToggle(idx) => self.toggle_channel_group(idx),
            Action::GroupToggleSelected => self.toggle_current_group(),
            Action::GroupRemoveSelected => self.remove_selected_group(),
            Action::GroupRenameSelected => self.open_rename_group(),
            Action::InstrumentExtend(idx) => self.extend_instrument_selection(idx),
            Action::InstrumentTogglePick(idx) => self.toggle_instrument_pick(idx),
            Action::InstrumentGroupCreate => self.create_instrument_group(),
            Action::InstrumentGroupSelect(idx) => self.click_instrument_group_header(idx),
            Action::InstrumentGroupToggle(idx) => self.toggle_instrument_group(idx),
            Action::InstrumentGroupToggleSelected => self.toggle_current_instrument_group(),
            Action::InstrumentGroupRemoveSelected => self.remove_selected_instrument_group(),
            Action::InstrumentGroupRenameSelected => self.open_rename_instrument_group(),
            Action::GridCreateGroup(idx) => self.create_grid_from_group(idx),
            Action::GridCreateKit(idx) => self.create_grid_from_kit(idx),
            Action::GridCreateLoom3Acid => self.create_grid_loom3_acid(),
            Action::GridToggleAcidView => self.grid_toggle_acid_view(),
            Action::GridPreviewToggle => {
                let playing_grid = {
                    let eng = self.lock();
                    eng.playing && eng.preview_grid_only
                };
                if playing_grid {
                    self.execute_action(Action::Stop);
                } else {
                    self.play_grid_preview();
                }
            }
            Action::GridAcidWaveToggle => self.grid_acid_wave_toggle(),
            Action::GridAcidTuneStep(delta) => self.grid_acid_tune_step(delta),
            Action::GridAcidRand => self.grid_acid_rand(),
            Action::GridAcidMutate => self.grid_acid_mutate(),
            Action::GridAcidRotate(delta) => self.grid_acid_rotate(delta),
            Action::GridAcidTranspose(semis) => self.grid_acid_transpose(semis),
            Action::GridAcidClearPage => self.grid_acid_clear_page(),
            Action::GridAcidLockModeToggle => self.grid_acid_toggle_lock_mode(),
            Action::GridAcidToggleAccent(step) => self.grid_acid_toggle_accent(step),
            Action::GridAcidToggleSlide(step) => self.grid_acid_toggle_slide(step),
            Action::GridAcidCycleOctave(step) => self.grid_acid_cycle_octave(step),
            Action::GridAcidCycleGate(step) => self.grid_acid_cycle_gate(step),
            Action::GridStepToggleAccent => self.grid_toggle_selected_accent(),
            Action::GridStepToggleSlide => self.grid_toggle_selected_slide(),
            Action::GridSelect(idx) => self.grid_select_grid(idx),
            Action::GridOpenAt(idx) => {
                self.stop_preview_if_active();
                self.screen = Screen::Grid;
                self.grid_select_grid(idx);
            }
            Action::GridPrev => self.grid_cycle_grid(-1),
            Action::GridNext => self.grid_cycle_grid(1),
            Action::GridSetupOpen => self.grid_open_setup(),
            Action::GridSetupClose => self.grid_close_setup(),
            Action::GridTargetPrev => self.grid_target_step(-1),
            Action::GridTargetNext => self.grid_target_step(1),
            Action::GridTargetAuto => self.grid_target_auto(),
            Action::GridStep(col, row) => self.grid_toggle_step(col, row),
            Action::GridColumnAdd => self.grid_append_column(),
            Action::GridColumnRemove => self.grid_remove_last_column(),
            Action::GridColumnPick(col) => self.grid_open_picker(col),
            Action::GridPickColumn(idx) => self.grid_apply_picker(idx),
            Action::GridPickCancel => {
                self.dialog = None;
            }
            Action::GridPalette(ins) => self.grid_select_palette(ins),
            Action::GridNotePickerOpen => self.grid_open_note_picker(),
            Action::GridNoteSelect(note) => self.grid_note_select(note),
            Action::GridNoteAuto => self.grid_note_auto(),
            Action::GridNoteRootStep(delta) => self.grid_note_root_step(delta),
            Action::GridNoteScaleStep(delta) => self.grid_note_scale_step(delta),
            Action::GridNoteScaleMenu => self.grid_note_scale_menu_toggle(),
            Action::GridNoteScaleSelect(idx) => self.grid_note_scale_select(idx),
            Action::GridNoteOctStep(delta) => self.grid_note_oct_step(delta),
            Action::GridFxOpen => self.open_grid_fx_assist(),
            Action::GridColumnRoot => self.grid_toggle_root_latch(),
            Action::GridPaintVelocityStep(delta) => self.grid_velocity_stepper(delta),
            Action::GridPagePrev => self.grid_page_step(-1),
            Action::GridPageNext => self.grid_page_step(1),
            Action::GridGenApply => self.grid_generate_apply(),
            Action::GridGenCancel => {
                self.dialog = None;
                self.set_status("GRID generator closed");
            }
            Action::GridGenAdjust(field, delta) => self.grid_gen_adjust_field(field, delta),
            Action::DeckScopeToggle => {
                self.deck_spectrum = !self.deck_spectrum;
                self.set_status(if self.deck_spectrum {
                    "Deck view: SPECTRUM (click again for the waveform scope)"
                } else {
                    "Deck view: SCOPE waveform (click again for the spectrum)"
                });
            }
            Action::PlaySong => {
                if self.screen == Screen::Grid
                    && !self.grid_setup_mode
                    && !self.lock().module.grids.is_empty()
                {
                    self.play_grid_preview();
                    return;
                }
                if self.screen == Screen::Pattern
                    && self.pattern_sel_loop
                    && self.pattern_sel.is_some_and(|sel| !sel.is_single_cell())
                {
                    self.play_selection_preview();
                    return;
                }
                if self.screen == Screen::Pattern && self.pattern_sel.is_none() {
                    self.pattern_sel_loop = false;
                }
                self.pattern_edit = None;
                self.pattern_menu_open = false;
                self.pattern_menu_hover = None;
                self.stop_preview_if_active();
                self.clear_live_record_state();
                self.follow_playback = true;
                let (order, _) = {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    eng.stop();
                    let _len = eng.module.orders.len().max(1);
                    let start = 0;
                    eng.play_song(start, 0);
                    (start, 0)
                };
                self.selected_order = order;
                self.set_status("Playing song");
            }
            Action::PlayPattern => {
                self.stop_preview_if_active();
                self.clear_live_record_state();
                self.follow_playback = true;
                let pat = {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    eng.stop();
                    let pat = self.current_pattern_index(&eng.module);
                    eng.play_pattern(pat, 0);
                    pat
                };
                self.set_status(format!("Playing pattern {:02X}", pat));
            }
            Action::PlaySelection => self.play_selection_preview(),
            Action::ToggleSelectionLoop => self.toggle_pattern_selection_loop(),
            Action::SelectionTranspose(delta) => {
                if self.pattern_sel.is_none() {
                    self.set_status("Drag-select a pattern block first");
                } else {
                    self.pattern_transpose(delta);
                }
            }
            Action::PlayFromCursor => {
                self.pattern_edit = None;
                self.pattern_menu_open = false;
                self.pattern_menu_hover = None;
                self.stop_preview_if_active();
                self.clear_live_record_state();
                self.follow_playback = true;
                let (order, row) = (self.selected_order, self.cursor_row);
                let __engine_arc = Arc::clone(&self.engine);
                let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                eng.stop();
                eng.play_song(order, row);
                drop(eng);
                self.set_status(format!("Playing from order {:02X}, row {:02X}", order, row));
            }
            Action::PauseResume => self.toggle_pause(),
            Action::ToggleRecord => self.toggle_live_record(),
            Action::Undo => {
                self.do_undo();
                self.clamp_all();
            }
            Action::Redo => {
                self.do_redo();
                self.clamp_all();
            }
            Action::ToggleSamplePreview => self.toggle_sample_preview(),
            Action::PreviewScrub => {
                self.set_status("Preview waveform: click/drag playhead, Space plays/pauses")
            }
            Action::ToggleEditMode => self.toggle_edit_mode(),
            Action::EditStepDec => self.adjust_edit_step(-1),
            Action::EditStepInc => self.adjust_edit_step(1),
            Action::TogglePatternWrap => self.toggle_pattern_wrap(),
            Action::CycleCopyScope => self.cycle_copy_scope(),
            Action::ToggleChordMode => self.toggle_chord_mode(),
            Action::CycleChordType => self.cycle_chord_type(),
            Action::ChordTypeMenu => self.chord_type_menu_toggle(),
            Action::ChordTypeSelect(idx) => self.chord_type_select(idx),
            Action::OpenPatternTools => self.open_pattern_tools(),
            Action::OpenSoundLab => self.open_sound_lab(),
            Action::OpenAudioMonitor => self.open_audio_monitor(),
            Action::AudioToggleLimiter => self.toggle_audio_limiter(),
            Action::AudioSetCeiling(idx) => self.set_audio_limiter_ceiling(idx),
            Action::AudioResetCounters => self.reset_audio_counters(),
            Action::OpenAudioDevices => self.open_audio_devices(),
            Action::OpenAudioRecord => self.open_audio_record(),
            Action::RecorderDeviceSelect(row) => self.recorder_select_device(row),
            Action::RecorderRescan => self.recorder_rescan(),
            Action::RecorderSetTarget(new) => self.recorder_set_target(new),
            Action::RecorderToggle => self.recorder_toggle(),
            Action::AudioRecordClose => self.close_audio_record(),
            Action::OpenSampleRender => self.open_sample_render(),
            Action::SampleRenderScope(scope) => self.sample_render_set_scope(scope),
            Action::SampleRenderChannel(delta) => self.sample_render_step_channel(delta),
            Action::SampleRenderSetTarget(new) => self.sample_render_set_target(new),
            Action::SampleRenderToggleNormalize => self.sample_render_toggle_normalize(),
            Action::SampleRenderConfirm => self.sample_render_confirm(),
            Action::SampleRenderCancel => self.sample_render_cancel(),
            Action::OpenMidiExport => self.open_midi_export(),
            Action::MidiExportScope(idx) => self.midi_export_set_scope(idx),
            Action::MidiExportToggleChannel => self.midi_export_toggle_channel(),
            Action::MidiExportConfirm => self.midi_export_confirm(),
            Action::MidiExportCancel => self.midi_export_cancel(),
            Action::OpenMixAnalysis => self.open_mix_analysis(),
            Action::MixAnalysisTab(idx) => self.mix_analysis_select_tab(idx),
            Action::MixAnalysisRefresh => self.mix_analysis_refresh(),
            Action::MixAnalysisClose => self.mix_analysis_close(),
            Action::OpenRouting => self.open_routing(),
            Action::RoutingClose => self.close_routing(),
            Action::RoutingTab(tab) => self.routing_tab(tab),
            Action::RoutingSelectChannel(ch) => {
                self.routing_select_channel(ch);
                self.routing_select_field(0);
            }
            Action::RoutingSelectField(field) => self.routing_select_field(field),
            Action::RoutingStepChannel(ch, field, units) => {
                self.routing_select_channel(ch);
                self.routing_select_field(field);
                self.routing_step_channel(ch, field, units);
            }
            Action::RoutingSelectBus(bus) => self.routing_select_bus(bus),
            Action::RoutingSelectBusField(field) => self.routing_select_bus_field(field),
            Action::RoutingStepBus(bus, field, units) => {
                self.routing_select_bus(bus);
                self.routing_select_bus_field(field);
                self.routing_step_bus(bus, field, units);
            }
            Action::RoutingSelectLane(lane) => self.routing_select_lane(lane),
            Action::RoutingSelectLaneField(field) => self.routing_select_lane_field(field),
            Action::RoutingStepLane(field, units) => {
                self.routing_select_lane_field(field);
                self.routing_step_lane(field, units, false);
            }
            Action::RoutingNewLane => self.routing_new_lane(),
            Action::RoutingDeleteLane => self.routing_delete_lane(),
            Action::RoutingAddPoint => self.routing_add_point(),
            Action::RoutingDeletePoint => self.routing_delete_point(),
            Action::RoutingSelectMacro(idx) => self.routing_select_macro(idx),
            Action::RoutingStepMacro(macro_idx, field, units) => {
                self.routing_select_macro(macro_idx);
                self.routing_step_macro(field, units);
            }
            Action::MasterFxSelectKnob(idx) => self.master_fx_select_knob(idx),
            Action::MasterFxLearnMidi => self.master_fx_arm_learn(),
            Action::MasterFxClearMidi => self.master_fx_clear_midi(),
            Action::OpenMasterFx => {
                self.master_fx_knob_drag = None;
                self.midi_learn = None;
                self.dialog = Some(Dialog::MasterFx);
                self.set_status("Master FX Rack - drag knobs or scroll wheel, Space play/pause");
            }
            Action::MasterFxClose => {
                self.master_fx_knob_drag = None;
                self.midi_learn = None;
                self.dialog = None;
            }
            Action::MasterFxToggle => {
                let (before, enabled) = {
                    let mut eng = self.lock();
                    let before = eng.module.clone();
                    eng.module.master_fx.enabled = !eng.module.master_fx.enabled;
                    eng.module.modified = true;
                    (before, eng.module.master_fx.enabled)
                };
                self.record_module_undo_labeled(before, "toggle Master FX");
                self.set_status(if enabled {
                    "Master FX ON"
                } else {
                    "Master FX bypassed"
                });
            }
            Action::MasterFxStageToggle(stage) => {
                let (before, label, on) = {
                    let mut eng = self.lock();
                    let before = eng.module.clone();
                    let (label, on) = match stage {
                        0 => {
                            eng.module.master_fx.drive_on = !eng.module.master_fx.drive_on;
                            ("Drive/Crush", eng.module.master_fx.drive_on)
                        }
                        1 => {
                            eng.module.master_fx.delay_on = !eng.module.master_fx.delay_on;
                            ("Delay", eng.module.master_fx.delay_on)
                        }
                        _ => {
                            eng.module.master_fx.reverb_on = !eng.module.master_fx.reverb_on;
                            ("Reverb", eng.module.master_fx.reverb_on)
                        }
                    };
                    eng.module.modified = true;
                    (before, label, on)
                };
                self.record_module_undo_labeled(before, "toggle Master FX stage");
                self.set_status(format!("{label} {}", if on { "ON" } else { "OFF" }));
            }
            Action::MasterFxDelaySyncToggle => {
                let (before, synced) = {
                    let mut eng = self.lock();
                    let before = eng.module.clone();
                    eng.module.master_fx.delay_sync = !eng.module.master_fx.delay_sync;
                    eng.module.modified = true;
                    (before, eng.module.master_fx.delay_sync)
                };
                self.record_module_undo_labeled(before, "toggle delay sync");
                self.set_status(if synced {
                    "Delay time: tempo-synced"
                } else {
                    "Delay time: free ms"
                });
            }
            Action::MasterFxPreset(idx) => {
                let presets = crate::master_fx::master_fx_presets();
                if let Some((name, preset)) = presets.get(idx) {
                    let before = {
                        let mut eng = self.lock();
                        let before = eng.module.clone();
                        eng.module.master_fx = preset.clone();
                        eng.module.modified = true;
                        before
                    };
                    self.record_module_undo_labeled(before, "Master FX preset");
                    self.set_status(format!("Master FX preset: {name}"));
                }
            }
            Action::AudioDeviceSelect(row) => self.audio_devices_use(row),
            Action::AudioDeviceRescan => self.audio_devices_rescan(),
            Action::AudioDevicesClose => self.close_audio_devices(),
            Action::AudioRecordOffset(delta) => self.adjust_midi_record_offset(delta),
            Action::AudioRecordOffsetReset => self.reset_midi_record_offset(),
            Action::AudioSetBuffer(frames) => self.audio_set_buffer((frames > 0).then_some(frames)),
            Action::AudioLowerMaster => self.lower_master_five(),
            Action::AudioClose => {
                self.dialog = None;
                self.set_status("Audio monitor closed");
            }
            Action::SoundLabSelectPreset(idx) => self.sound_lab_select_preset(idx),
            Action::SoundLabSelectModel(idx) => self.sound_lab_select_model(idx),
            Action::SoundLabInit => self.sound_lab_init(),
            Action::SoundLabStep(param, delta) => self.sound_lab_step(param, delta),
            Action::SoundLabPreview => self.sound_lab_preview(),
            Action::SoundLabReseed => self.sound_lab_reseed(),
            Action::SoundLabAdd | Action::SoundLabApply => self.sound_lab_apply_primary(),
            Action::SoundLabReplace => self.sound_lab_save_as_new(),
            Action::SoundLabSaveAsNew => self.sound_lab_save_as_new(),
            Action::SoundLabAddLayer => self.sound_lab_add_layer(),
            Action::SoundLabResetToNew => self.sound_lab_reset_to_new(),
            Action::SoundLabStartAddSample => self.sound_lab_start_add_sample(),
            Action::SoundLabOpenSampleEditor => self.sound_lab_open_sample_editor(),
            Action::SoundLabCancel => {
                self.sound_lab_stop_preview();
                self.dialog = None;
                self.set_status("Sound Lab closed");
            }
            Action::PatternToolSelect(idx) => self.pattern_tools_select(idx),
            Action::PatternToolStep(param, delta) => self.pattern_tools_step(param, delta),
            Action::PatternToolApply => self.pattern_tools_apply(),
            Action::PatternToolCancel => {
                self.dialog = None;
                self.set_status("Pattern Tools closed");
            }
            Action::Stop => {
                self.lock().stop();
                self.clear_live_record_state();
                self.preview_active = false;
                self.sample_preview_active = false;
                self.pattern_preview_active = false;
                self.preview_note = None;
                self.midi_preview_owned = false;
                self.set_status("Stopped");
            }
            Action::InstrPrev => self.step_instrument(-1),
            Action::InstrNext => self.step_instrument(1),
            Action::SamplePrev => {
                let count = self
                    .lock()
                    .module
                    .instruments
                    .get((self.selected_instrument - 1) as usize)
                    .map(|i| i.samples.len())
                    .unwrap_or(0);
                if count > 0 {
                    let n = if self.selected_sample == 0 {
                        count - 1
                    } else {
                        self.selected_sample - 1
                    };
                    self.select_sample_previewing(n);
                }
            }
            Action::SampleNext => {
                let count = self
                    .lock()
                    .module
                    .instruments
                    .get((self.selected_instrument - 1) as usize)
                    .map(|i| i.samples.len())
                    .unwrap_or(0);
                if count > 0 {
                    let n = (self.selected_sample + 1) % count;
                    self.select_sample_previewing(n);
                }
            }
            Action::OrderSelect(order) => {
                let now = Instant::now();
                let double = self.last_order_click.take().is_some_and(|(o, t)| {
                    o == order && now.duration_since(t) <= Duration::from_millis(400)
                });
                let running = {
                    let eng = self.lock();
                    eng.transport_playing() && !eng.paused
                };
                if double && running {
                    self.jump_to_order(order);
                    return;
                }
                if running {
                    self.last_order_click = Some((order, now));
                }
                if self.lock().transport_playing() && self.follow_playback {
                    self.follow_playback = false;
                    self.set_status(FOLLOW_PAUSED_HINT);
                }
                self.select_order(order);
            }
            Action::InstrumentSelect(idx) => self.click_instrument_row(idx),
            Action::OpenContextHelp => self.open_context_help(),
            Action::ContextHelpPrev => self.cycle_context_help(-1),
            Action::ContextHelpNext => self.cycle_context_help(1),
            Action::ContextHelpClose => self.close_context_help(),
            Action::ContextHelpFull => {
                if let Some(state) = self.context_help.as_mut() {
                    state.detail_item = None;
                    state.full_manual = true;
                } else {
                    self.open_context_help();
                    if let Some(state) = self.context_help.as_mut() {
                        state.full_manual = true;
                    }
                }
            }
            Action::ContextHelpTour => {
                self.context_help = None;
                self.dialog = None;
                self.execute_action(Action::OpenTutorial);
            }
            Action::ContextHelpItem(idx) => self.open_context_help_item(idx),
            Action::ContextHelpBack => self.context_help_back(),
            Action::ContextHelpOrigin => self.context_help_jump_to_origin(),
            Action::MixerMasterStep(delta) => {
                let cur = self.lock().master_volume as i32;
                let next = (cur + delta).clamp(0, MAX_MASTER_VOLUME as i32) as u8;
                self.set_master_volume(next);
            }
            Action::MixerMasterReset => self.set_master_volume(DEFAULT_MASTER_VOLUME),
            Action::MixerVolumeReset(ch) => match self.mixer_mode {
                MixerMode::Volume => self.set_channel_mix_volume(ch, DEFAULT_CHANNEL_VOLUME),
                MixerMode::Pan => self.set_channel_mix_pan(ch, DEFAULT_CHANNEL_PAN),
                MixerMode::Width => self.set_channel_mix_width(ch, DEFAULT_CHANNEL_WIDTH),
            },
            Action::MixerMode(mode) => {
                self.mixer_mode = mode;
                self.set_status(match mode {
                    MixerMode::Volume => "Mixer strips: VOLUME",
                    MixerMode::Pan => "Mixer strips: PAN / balance (128 = center)",
                    MixerMode::Width => "Mixer strips: STEREO WIDTH (0 = mono, 100 = normal)",
                });
            }
            Action::ChannelMute(ch) | Action::MixerMute(ch) => {
                let __engine_arc = Arc::clone(&self.engine);
                let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                if ch < eng.module.channels.min(MAX_CHANNELS) {
                    let muted = !eng.mute[ch];
                    eng.set_channel_mute(ch, muted);
                    drop(eng);
                    self.set_status(if muted {
                        format!("Channel {} muted", ch + 1)
                    } else {
                        format!("Channel {} unmuted", ch + 1)
                    });
                }
            }
            Action::ChannelSolo(ch) | Action::MixerSolo(ch) => {
                let __engine_arc = Arc::clone(&self.engine);
                let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                if ch < eng.module.channels.min(MAX_CHANNELS) {
                    let solo = !eng.solo[ch];
                    eng.set_channel_solo(ch, solo);
                    drop(eng);
                    self.set_status(if solo {
                        format!("Channel {} soloed", ch + 1)
                    } else {
                        format!("Channel {} un-soloed", ch + 1)
                    });
                }
            }
            Action::FxAssistSelect(idx) => {
                if let Some(Dialog::FxAssist(st)) = self.dialog.as_mut() {
                    st.select_def(idx);
                }
                if idx < fx_assist::defs().len() {
                    self.fx_assist_last_def = Some(idx);
                }
                self.fx_assist_refresh_preview();
            }
            Action::FxAssistSetControl(control, value) => {
                if let Some(Dialog::FxAssist(st)) = self.dialog.as_mut() {
                    st.set_control(control, value);
                }
                self.fx_assist_refresh_preview();
            }
            Action::FxAssistStep(control, delta) => {
                if let Some(Dialog::FxAssist(st)) = self.dialog.as_mut() {
                    st.step_control(control, delta);
                }
                self.fx_assist_refresh_preview();
            }
            Action::FxAssistSetParam(value) => {
                if let Some(Dialog::FxAssist(st)) = self.dialog.as_mut() {
                    st.set_param_raw(value);
                }
                self.fx_assist_refresh_preview();
            }
            Action::FxAssistPreview => self.fx_assist_toggle_preview(),
            Action::FxAssistAutoPreview => self.fx_assist_toggle_auto_preview(),
            Action::FxAssistApply => self.fx_assist_apply(),
            Action::FxAssistApplyNext => self.fx_assist_apply_next(),
            Action::FxAssistClear => self.fx_assist_clear(),
            Action::FxAssistCancel => {
                self.fx_assist_stop_preview();
                self.dialog = None;
                self.fx_drag = None;
                self.set_status("FX Assist closed");
            }
            Action::WavExportCancel => self.cancel_wav_export(),
            Action::ArrangerPickLane => self.open_lane_picker(),
            Action::ArrangerClearLane => self.arranger_clear_lane(),
            Action::ArrangerOffLane => self.arranger_off_lane(),
            Action::ArrangerMaterializeSlot => self.arranger_materialize_slot(),
            Action::ArrangerInsertNewSlot => self.insert_new_arranger_slot(),
            Action::ArrangerCopySlot => self.copy_arranger_slot(),
            Action::ArrangerCutSlot => self.cut_arranger_slot(),
            Action::ArrangerPasteSlot => self.paste_arranger_slot(),
            Action::ArrangerPasteInsertSlot => self.paste_insert_arranger_slot(),
            Action::ArrangerPlaySlot(slot) => self.play_arranger_slot(slot),
            Action::ArrangerSlotMenuAction(idx) => self.run_arranger_slot_menu_action(idx),
            Action::ArrangerRouteChannel(ch) => self.open_routing_for_channel(ch),
            Action::ArrangerPanChannel(ch) => self.toggle_arranger_pan_popup(ch),
            Action::ArrangerPanPreset(ch, pan) => self.set_arranger_pan(ch, pan),
            Action::ArrangerPanStep(ch, delta) => self.step_arranger_pan(ch, delta),
            Action::LanePickChoose(choice) => self.lane_picker_apply(choice),
            Action::LanePickCancel => {
                self.dialog = None;
                self.set_status("Lane picker closed");
            }
            Action::SongInfo => self.open_song_info(),
            Action::SongInfoName => self.open_rename_module(),
            Action::SongInfoTracker => self.open_rename_tracker(),
            Action::SongInfoClose => {
                self.dialog = None;
                self.set_status("Song info closed");
            }
            Action::SongInfoNotes => self.open_import_notes(),
            Action::ImportNotesClose => {
                self.dialog = None;
                self.set_status("Import notes closed");
            }
            Action::SongPrev => self.song_step(-1),
            Action::SongNext => self.song_step(1),
            Action::SongList => self.open_song_list(),
            Action::SongListOpen(idx) => self.open_song_list_entry(idx),
            Action::SongListInfo => self.open_song_info(),
            Action::SongListClose => {
                self.dialog = None;
                self.set_status("Song list closed");
            }
            Action::SongListOpenFile => {
                self.dialog = None;
                self.open_file_browser(FileMode::OpenModule);
            }
            Action::SongListImportSid => {
                self.dialog = None;
                self.open_file_browser(FileMode::ImportSid);
            }
            Action::SongListNew => self.request_new_module(),
            Action::SongListSave => {
                self.dialog = None;
                self.quick_save();
            }
            Action::SongListSaveAs => {
                self.dialog = None;
                self.open_file_browser(FileMode::SaveModule);
            }
            Action::SongListSaveProject => {
                self.dialog = None;
                self.open_file_browser(FileMode::SaveProject);
            }
            Action::SongListExportWav => {
                self.dialog = None;
                self.open_file_browser(FileMode::ExportWav);
            }
            Action::SongListExportMod => {
                self.dialog = None;
                self.open_file_browser(FileMode::ExportMod);
            }
            Action::SongListExportPatternWav => {
                self.dialog = None;
                self.open_file_browser(FileMode::ExportPatternWav);
            }
            Action::OpenTutorial => {
                let total = tutorial::step_count();
                if total > 0 {
                    self.tutorial_step = self.tutorial_step.min(total - 1);
                }
                self.screen = Screen::Tutorial;
                self.set_status("Guided tutorial - Left/Right lessons, Enter next, Esc exit");
            }
            Action::TutorialPrev => {
                self.tutorial_step = self.tutorial_step.saturating_sub(1);
            }
            Action::TutorialNext => {
                let total = tutorial::step_count();
                if total == 0 {
                    return;
                }
                if self.tutorial_step + 1 < total {
                    self.tutorial_step += 1;
                } else {
                    self.screen = Screen::Pattern;
                    self.set_status("Tutorial complete - happy tracking! Press Ctrl+T to reopen.");
                }
            }
            Action::TutorialOpenTarget => {
                let total = tutorial::step_count();
                if total == 0 {
                    return;
                }
                let step = self.tutorial_step.min(total - 1);
                if let Some(target) = tutorial::STEPS[step].target {
                    self.screen = target;
                    self.set_status("Opened from tutorial - press Ctrl+T to return to the tour");
                }
            }
            Action::TutorialExit => {
                self.screen = Screen::Pattern;
                self.set_status("Tutorial closed - press Ctrl+T to reopen");
            }
            Action::SaveProject => self.open_file_browser(FileMode::SaveProject),
            Action::OrderAdd => self.add_order(),
            Action::OrderRemove => self.remove_order(),
            Action::OrderMoveUp => self.move_order(-1),
            Action::OrderMoveDown => self.move_order(1),
            Action::OrderPatternDec => self.change_order_pattern(-1),
            Action::OrderPatternInc => self.change_order_pattern(1),
            Action::NewPattern => {
                let created = self.add_new_pattern();
                // New Pat / deck N opens the new pattern in the Pattern editor,
                // except GRID keeps its own NEW PAT working inside GRID.
                if created && self.screen != Screen::Grid && self.screen != Screen::Pattern {
                    self.execute_action(Action::Tab(Screen::Pattern));
                }
            }
            Action::ChanDec => self.adjust_song_param("channels", -1),
            Action::ChanInc => self.adjust_song_param("channels", 1),
            Action::SpeedDec => self.adjust_song_param("speed", -1),
            Action::SpeedInc => self.adjust_song_param("speed", 1),
            Action::BpmDec => self.adjust_song_param("bpm", -1),
            Action::BpmInc => self.adjust_song_param("bpm", 1),
            Action::RestartDec => self.adjust_song_param("restart", -1),
            Action::RestartInc => self.adjust_song_param("restart", 1),
            Action::RowsDec => self.adjust_song_param("rows", -4),
            Action::RowsInc => self.adjust_song_param("rows", 4),
            Action::ToggleLinear => self.toggle_linear(),
            Action::RenameModule => self.open_rename_module(),
            Action::RenameInstrument => self.open_rename_instrument(),
            Action::RenameSample => self.open_rename_sample(),
            Action::EnvSelect(kind) => {
                self.env_edit = kind;
                self.env_point_sel = None;
            }
            Action::EnvToggle(kind, flag) => self.env_toggle_flag(kind, flag),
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
            Action::SampleSelect(i) => self.click_layer_row(i),
            Action::SampleImport => {
                self.screen = Screen::Instrument;
                self.open_file_browser(FileMode::ImportSample);
            }
            Action::SampleNew => self.open_new_layer_dialog(),
            Action::OpenSelectedLayerEditor => self.open_selected_layer_editor(),
            Action::NewLayerTypeChoose(idx) => self.choose_new_layer_type(idx),
            Action::OpenStarterLayerPicker => self.open_starter_layer_picker(),
            Action::StarterLayerAdd(idx) => self.add_starter_layer(idx),
            Action::StarterLayerCancel => {
                self.dialog = None;
                self.set_status("Starter Kit layer picker closed");
            }
            Action::SampleDuplicate => self.duplicate_sample(),
            Action::SampleMapAll => self.sample_map_assign_all(),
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
            Action::SampleDelete => {
                let has_sample = {
                    let __engine_arc = Arc::clone(&self.engine);
                    let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    eng.module
                        .instruments
                        .get((self.selected_instrument - 1) as usize)
                        .map(|i| self.selected_sample < i.samples.len())
                        .unwrap_or(false)
                };
                if has_sample {
                    self.dialog = Some(Dialog::Confirm {
                        title: "Delete sample".into(),
                        message: "Delete the selected sample from this instrument?".into(),
                        action: ConfirmAction::DeleteSample,
                    });
                }
            }
            Action::SampleLoopCycle => {
                let ins_idx = (self.selected_instrument - 1) as usize;
                let smp_idx = self.selected_sample;
                let __engine_arc = Arc::clone(&self.engine);
                let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                let before = eng.module.clone();
                let mut changed = false;
                if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                    if let Some(s) = ins.samples.get_mut(smp_idx) {
                        let len = s.frames() as u32;
                        let old_type = s.loop_type;
                        s.loop_type = match s.loop_type {
                            LoopType::None => {
                                if s.loop_length < 2 && len >= 2 {
                                    s.loop_start = 0;
                                    s.loop_length = len;
                                }
                                if s.loop_length >= 2 {
                                    LoopType::Forward
                                } else {
                                    LoopType::None
                                }
                            }
                            LoopType::Forward => {
                                if s.loop_length >= 2 {
                                    LoopType::PingPong
                                } else {
                                    LoopType::None
                                }
                            }
                            LoopType::PingPong => {
                                s.loop_start = 0;
                                s.loop_length = 0;
                                LoopType::None
                            }
                        };
                        if s.loop_type == LoopType::None {
                            s.loop_start = 0;
                            s.loop_length = 0;
                        }
                        if s.loop_type != old_type {
                            eng.module.modified = true;
                            changed = true;
                        }
                    }
                }
                drop(eng);
                if changed {
                    self.record_module_undo_labeled(before, "sample loop type");
                }
            }
            Action::SampleBitsCycle => {
                let ins_idx = (self.selected_instrument - 1) as usize;
                let smp_idx = self.selected_sample;
                let __engine_arc = Arc::clone(&self.engine);
                let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                let before = eng.module.clone();
                let mut changed = false;
                if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                    if let Some(s) = ins.samples.get_mut(smp_idx) {
                        s.bits = if s.bits == 8 { 16 } else { 8 };
                        eng.module.modified = true;
                        changed = true;
                    }
                }
                drop(eng);
                if changed {
                    self.record_module_undo_labeled(before, "sample bit depth");
                }
            }
            Action::SampleNormalize => self.sample_op(SampleOp::Normalize),
            Action::SampleReverse => self.sample_op(SampleOp::Reverse),
            Action::SampleCrop => self.sample_op(SampleOp::Crop),
            Action::SampleSilence => self.sample_op(SampleOp::Silence),
            Action::SampleFadeIn => self.sample_op(SampleOp::FadeIn),
            Action::SampleFadeOut => self.sample_op(SampleOp::FadeOut),
            Action::SampleAmpUp => self.sample_op(SampleOp::AmpUp),
            Action::SampleAmpDown => self.sample_op(SampleOp::AmpDown),
            Action::SampleLoopSel => self.sample_op(SampleOp::LoopSel),
            Action::SampleLoopOff => self.sample_op(SampleOp::LoopOff),
            Action::SampleClearSel => self.sample_op(SampleOp::ClearSel),
            Action::SampleStereoMono => self.sample_op(SampleOp::StereoMono),
            Action::SampleSwapChannels => self.sample_op(SampleOp::SwapChannels),
            Action::SampleMsEncode => self.sample_op(SampleOp::MsEncode),
            Action::SampleMsDecode => self.sample_op(SampleOp::MsDecode),
            Action::SampleNarrow => self.sample_op(SampleOp::Narrow),
            Action::SampleWiden => self.sample_op(SampleOp::Widen),
            Action::SampleTrim => self.sample_op(SampleOp::Trim),
            Action::SampleSliceTransient => self.slice_sample_by_transient(),
            Action::ExportMod => self.open_file_browser(FileMode::ExportMod),
            Action::ExportWav => self.open_file_browser(FileMode::ExportWav),
            Action::ExportPatternWav => self.open_file_browser(FileMode::ExportPatternWav),
            Action::RescanMidi => {
                self.midi_rescan_requested = true;
                self.set_status("Rescanning MIDI inputs...");
            }
            Action::JamClip(order) => self.jam_clip(order, false),
            Action::JamLaunch(order) => self.jam_clip(order, true),
            Action::JamPlaySelected => {
                let order = self.selected_order;
                self.jam_clip(order, true);
            }
            Action::JamPagePrev => self.jam_change_page(-1),
            Action::JamPageNext => self.jam_change_page(1),
            Action::JamScaleMenu => {
                self.execute_action(Action::ScaleMenuToggle(ScaleMenuAnchor::Jam));
            }
            Action::ScaleMenuToggle(anchor) => {
                if self.scale_menu_anchor == Some(anchor) && self.jam_scale_menu_open {
                    self.scale_menu_anchor = None;
                    self.jam_scale_menu_open = false;
                    self.jam_scale_menu_hover = None;
                } else {
                    let (cur_scale, total) = {
                        let eng = self.lock();
                        (eng.module.scale_idx(), eng.module.scale_count())
                    };
                    self.chord_type_menu_open = false;
                    self.chord_type_menu_hover = None;
                    self.theme_menu_open = false;
                    self.theme_menu_hover = None;
                    self.arr_slot_menu = None;
                    self.arr_slot_menu_hover = None;
                    self.scale_menu_anchor = Some(anchor);
                    self.jam_scale_menu_open = true;
                    self.jam_scale_menu_hover = Some(cur_scale);
                    self.scale_menu_scroll = cur_scale
                        .saturating_sub(SCALE_MENU_VISIBLE / 2)
                        .min(total.saturating_sub(SCALE_MENU_VISIBLE));
                }
            }
            Action::JamScaleSelect(idx) => {
                let (valid, root, name, lock) = {
                    let mut eng = self.lock();
                    if idx < eng.module.scale_count() {
                        let root = eng.module.scale_root_pc();
                        let lock = if idx != 0 {
                            true
                        } else {
                            eng.module.scale_lock
                        };
                        eng.module.set_song_scale(root, idx, lock);
                        let name = eng.module.scale_name_at(idx);
                        (true, root, name, lock)
                    } else {
                        (false, 0, String::new(), false)
                    }
                };
                if valid {
                    self.scale_menu_anchor = None;
                    self.jam_scale_menu_open = false;
                    self.jam_scale_menu_hover = None;
                    if let Some(p) = self.grid_note_picker.as_mut() {
                        p.scale_menu_open = false;
                        p.scale_hover = None;
                        p.hover = None;
                    }
                    self.grid_resnap_paint_note();
                    self.set_status(format!(
                        "Scale: {} {}{}",
                        JAM_ROOT_NAMES[root as usize],
                        name,
                        if lock && idx != 0 { " (locked)" } else { "" }
                    ));
                }
            }
            Action::JamRootCycle => self.execute_action(Action::JamRootStep(1)),
            Action::JamRootStep(delta) => {
                let (root, name) = {
                    let mut eng = self.lock();
                    let next = ((eng.module.scale_root_pc() as i32 + delta).rem_euclid(12)) as u8;
                    let scale_idx = eng.module.scale_idx();
                    let lock = eng.module.scale_lock;
                    eng.module.set_song_scale(next, scale_idx, lock);
                    (next, eng.module.scale_name())
                };
                self.set_status(format!(
                    "Scale root: {} {}",
                    JAM_ROOT_NAMES[root as usize], name
                ));
            }
            Action::SongScaleStep(delta) => {
                let (root, name) = {
                    let mut eng = self.lock();
                    let count = eng.module.scale_count() as i32;
                    let next = ((eng.module.scale_idx() as i32 + delta).rem_euclid(count)) as usize;
                    let root = eng.module.scale_root_pc();
                    let lock = if next != 0 {
                        true
                    } else {
                        eng.module.scale_lock
                    };
                    eng.module.set_song_scale(root, next, lock);
                    (root, eng.module.scale_name())
                };
                self.set_status(format!("Scale: {} {}", JAM_ROOT_NAMES[root as usize], name));
            }
            Action::JamScaleLockToggle => {
                let (lock, root, scale_idx, name) = {
                    let mut eng = self.lock();
                    let lock = !eng.module.scale_lock;
                    eng.module.scale_lock = lock;
                    eng.module.modified = true;
                    (
                        lock,
                        eng.module.scale_root_pc(),
                        eng.module.scale_idx(),
                        eng.module.scale_name(),
                    )
                };
                if lock && scale_idx == 0 {
                    self.set_status("Scale lock ON (pick a non-chromatic scale to snap notes)");
                } else if lock {
                    self.set_status(format!(
                        "Scale lock ON ({} {})",
                        JAM_ROOT_NAMES[root as usize], name
                    ));
                } else {
                    self.set_status("Scale lock OFF (free chromatic notes)");
                }
            }
            Action::OpenScaleEditor => self.open_scale_editor(),
            Action::ScaleEditorSelect(idx) => self.scale_editor_select(idx),
            Action::ScaleEditorNew => self.scale_editor_new(),
            Action::ScaleEditorDuplicate => self.scale_editor_duplicate(),
            Action::ScaleEditorDelete => self.scale_editor_delete(),
            Action::ScaleEditorRenameToggle => self.scale_editor_rename_toggle(),
            Action::ScaleEditorToggleSemi(semi) => self.scale_editor_toggle_semi(semi),
            Action::ScaleEditorPresetStep(delta) => self.scale_editor_preset_step(delta),
            Action::ScaleEditorCopyPreset => self.scale_editor_copy_preset(),
            Action::ScaleEditorAll => self.scale_editor_set_mask(0x0FFF),
            Action::ScaleEditorClear => self.scale_editor_set_mask(0x0001),
            Action::ScaleEditorInvert => self.scale_editor_invert(),
            Action::ScaleEditorUse => self.scale_editor_use_selected(),
            Action::ScaleEditorPreview => self.scale_editor_preview_scale(),
            Action::ScaleEditorClose => {
                self.dialog = None;
                self.stop_preview_if_active();
            }
            Action::OpenWelcome => self.open_welcome(),
            Action::WelcomeClose => {
                self.dialog = None;
            }
            Action::WelcomeRecoverAutosave => self.welcome_recover_autosave(),
            Action::WelcomeDiscardAutosave => self.welcome_discard_autosave(),
            Action::WelcomeOpenRecent(idx) => self.welcome_open_recent(idx),
            Action::WelcomeOpenFile => {
                self.dialog = None;
                self.open_file_browser(FileMode::OpenModule);
            }
            Action::WelcomeNewTemplate(idx) => self.welcome_new_template(idx),
            Action::WelcomeOpenDemo(idx) => self.welcome_open_demo(idx),
            Action::WelcomeToggleShow => self.welcome_toggle_show(),
            Action::WelcomeToggleUpdates => self.welcome_toggle_updates(),
            Action::UpdateCheck => self.start_update_check(),
            Action::UpdateInstall => self.start_update_install(),
            Action::UpdateOpenReleasePage => self.open_update_release_page(),
            Action::OpenAiAssist => self.open_ai_assist(),
            Action::AiClose => {
                self.ai_resolve_write(false);
                self.ai_state.drag = None;
                self.dialog = None;
            }
            Action::AiTab(tab) => self.ai_set_tab(tab),
            Action::AiFocus(field) => self.ai_focus_field(field),
            Action::AiSend => self.ai_send_prompt(),
            Action::AiClear => self.ai_clear_chat(),
            Action::AiUseStarter(idx) => self.ai_use_starter(idx),
            Action::AiPreset(idx) => self.ai_apply_preset(idx),
            Action::AiSaveConfig => self.ai_save_config(),
            Action::AiScanLocal => self.ai_scan_local(),
            Action::AiSelectDiscovered(idx) => self.ai_select_discovered(idx),
            Action::AiWriteAllow => self.ai_resolve_write(true),
            Action::AiWriteDeny => self.ai_resolve_write(false),
            Action::JamViewToggle => {
                self.jam_stems_mode = !self.jam_stems_mode;
                self.set_status(if self.jam_stems_mode {
                    "Jam view: STEMS (scene x channel mute matrix)"
                } else {
                    "Jam view: CLIPS"
                });
            }
            Action::JamQuantizeCycle => {
                self.jam_quantize = self.jam_quantize.next();
                self.lock().jam_quantize = self.jam_quantize;
                self.set_status(format!(
                    "Jam launch quantize: {}",
                    self.jam_quantize.label()
                ));
            }
            Action::JamAutoChainToggle => {
                self.jam_auto_chain = !self.jam_auto_chain;
                self.lock().jam_auto_chain = self.jam_auto_chain;
                self.set_status(if self.jam_auto_chain {
                    "Jam auto-chain: SEQ (advance to next clip)"
                } else {
                    "Jam auto-chain: LOOP (stay on current clip)"
                });
            }
            Action::JamCaptureToggle => {
                self.jam_capture = !self.jam_capture;
                if self.jam_capture {
                    let (seq, playing_pos) = {
                        let eng = self.lock();
                        let pos =
                            (eng.playing && eng.mode == PlayMode::Jam).then_some(eng.song_pos);
                        (eng.jam_launch_seq, pos)
                    };
                    self.jam_last_launch_seq = seq;
                    if let Some(pos) = playing_pos {
                        if self.jam_captured.len() < MAX_ORDERS {
                            self.jam_captured.push(pos);
                        }
                    }
                    self.set_status("Jam capture ON - launched clips record into sequence");
                } else {
                    self.set_status(format!(
                        "Jam capture OFF ({} clip(s) captured)",
                        self.jam_captured.len()
                    ));
                }
            }
            Action::JamCaptureCommit => self.jam_commit_capture(),
            Action::JamCaptureClear => {
                self.jam_captured.clear();
                self.set_status("Cleared captured Jam sequence");
            }
            Action::JamPadNote(note) => self.jam_preview_note(note),
            Action::JamStemToggleMute(ch) => self.execute_action(Action::ChannelMute(ch)),
            Action::JamStemLaunch(order, ch) => {
                let (playing_jam, song_pos) = {
                    let eng = self.lock();
                    (eng.playing && eng.mode == PlayMode::Jam, eng.song_pos)
                };
                if !playing_jam || song_pos != order {
                    self.jam_clip(order, false);
                } else {
                    self.execute_action(Action::ChannelMute(ch));
                }
            }
            Action::JamUnmuteAll => {
                {
                    let mut eng = self.lock();
                    let ch_count = eng.module.channels.min(MAX_CHANNELS);
                    for ch in 0..ch_count {
                        eng.set_channel_mute(ch, false);
                    }
                    eng.clear_solo();
                }
                self.set_status("All channels unmuted");
            }
            Action::FileEntry(i) => self.file_click_entry(i),
            Action::FileUp => self.file_go_parent(),
            Action::FileConfirm => self.file_confirm(),
            Action::FileToggleGroup => self.file_toggle_group_import(),
            Action::FileCancel => self.file_cancel(),
            Action::FileFocusFilename => {
                if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                    state.filename_focus = true;
                    state.clamp_filename_cursor();
                    state.error = None;
                }
            }
            Action::FileFocusList => {
                if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                    state.filename_focus = false;
                }
            }
            Action::FileFocusLocation => self.file_focus_location(),
            Action::FileBookmarkToggle => self.file_bookmark_toggle(),
            Action::FileBookmarkGo(idx) => self.file_bookmark_go(idx),
            Action::FileBookmarkRemove(idx) => self.file_bookmark_remove(idx),
            Action::FileSwitchLoad => self.file_switch_to_load(),
            Action::ConfirmYes => self.confirm_yes(),
            Action::ConfirmNo => {
                let discard_autosave = matches!(
                    self.dialog,
                    Some(Dialog::Confirm {
                        action: ConfirmAction::RecoverAutosave,
                        ..
                    })
                );
                self.dialog = None;
                self.pending_quit_after_save = false;
                if discard_autosave {
                    self.autosave_clear();
                    self.set_status("Autosave discarded");
                } else {
                    self.set_status("Cancelled");
                }
            }
            Action::CloseSave => self.close_save_and_quit(),
            Action::CloseDiscard => self.close_discard_and_quit(),
            Action::CloseCancel => self.close_cancel(),
            Action::DropImportGrouped => self.resolve_drop_import(true),
            Action::DropImportSeparate => self.resolve_drop_import(false),
            Action::DropImportCancel => {
                self.dialog = None;
                self.set_status("Drop import cancelled");
            }
            Action::PromptOk => self.commit_prompt(),
            Action::PromptCancel => {
                self.dialog = None;
                self.num_edit = None;
            }
            Action::DialogOk => {
                self.dialog = None;
            }
        }
    }

    pub fn confirm_yes(&mut self) {
        let Some(Dialog::Confirm { action, .. }) = self.dialog.take() else {
            return;
        };
        match action {
            ConfirmAction::OpenPath(path, autoplay) => self.load_module_from_opts(&path, autoplay),
            ConfirmAction::NewModule => self.new_module(),
            ConfirmAction::DeleteSample => self.delete_selected_sample(),
            ConfirmAction::RemoveInstrument => self.remove_selected_instrument(),
            ConfirmAction::LoadStarterKit => self.load_starter_kit(),
            ConfirmAction::SaveOverwrite { path, mode } => self.perform_save(path, mode),
            ConfirmAction::RecoverAutosave => self.recover_autosave(),
        }
    }
}
