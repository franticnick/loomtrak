//! JAM clip launcher, scale menus, tiers and capture actions.

use super::*;

impl App {
    pub(super) fn handle_jam_action(&mut self, action: Action) -> Result<(), Action> {
        match action {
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
            other => return Err(other),
        }
        Ok(())
    }
}
