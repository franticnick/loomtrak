//! Mixer, FX Assist, Master FX, routing and mix analysis actions.

use super::*;

impl App {
    pub(super) fn handle_mixer_routing_action(&mut self, action: Action) -> Result<(), Action> {
        match action {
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
            other => return Err(other),
        }
        Ok(())
    }
}
