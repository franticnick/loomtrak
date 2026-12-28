//! Dialog, envelope, FX Assist, Sound Lab, Master FX, routing and AI mouse handling.

use super::*;

impl App {
    pub(crate) fn delete_env_point_at(&mut self, x: i32, y: i32) {
        if self.instrument_tab != InstrumentTab::Envelope
            || !click_in(x, y, INS_GRAPH_X, INS_GRAPH_Y, INS_GRAPH_W, INS_GRAPH_H)
        {
            return;
        }
        let ins_idx = (self.selected_instrument - 1) as usize;
        let active = self.env_edit;
        let found = {
            let eng = self.lock();
            eng.module.instruments.get(ins_idx).and_then(|ins| {
                let ticks = env_graph_ticks(ins);
                let hit = nearest_env_point(ins, ticks, x, y, active)?;
                let count = match hit.0 {
                    EnvKind::Vol => ins.vol_env.points.len(),
                    EnvKind::Pan => ins.pan_env.points.len(),
                };
                Some((hit, count))
            })
        };
        let Some(((kind, idx, _), count)) = found else {
            return;
        };
        if count <= 2 {
            self.set_status("Envelope needs at least 2 points");
            return;
        }
        self.env_edit = kind;
        self.env_point_sel = Some(idx);
        self.delete_selected_env_point();
    }

    pub(crate) fn hotspot_at(&self, x: i32, y: i32) -> Option<Action> {
        self.hotspots
            .iter()
            .rev()
            .find(|h| h.hit(x, y))
            .map(|h| h.action.clone())
    }

    pub(crate) fn fx_assist_drag_to(&mut self, control: usize, x: i32) {
        let mut changed = false;
        if let Some(Dialog::FxAssist(st)) = self.dialog.as_mut() {
            if let Some(ctrl) = st.def().controls.get(control).copied() {
                let value = fx_assist::slider_value_at(control, x, ctrl.field);
                st.set_control(control, value);
                changed = true;
            }
        }
        if changed {
            self.fx_assist_refresh_preview();
        }
    }

    pub(crate) fn handle_fx_assist_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        let nctl = match self.dialog.as_ref() {
            Some(Dialog::FxAssist(st)) => st.step_count(),
            _ => return,
        };
        if clicked {
            if let Some(control) = fx_assist::slider_at(nctl, x, y) {
                self.fx_drag = Some(control);
                self.fx_assist_drag_to(control, x);
                return;
            }
            if let Some(action) = self.hotspot_at(x, y) {
                self.execute_action(action);
            }
            return;
        }
        if down {
            if let Some(control) = self.fx_drag {
                self.fx_assist_drag_to(control, x);
            }
        }
        if released {
            self.fx_drag = None;
        }
    }

    /// across all 5 engines, falling back to normal hotspot buttons otherwise.
    /// Handle mouse clicks and vertical drags on Sound Lab's rotary knobs
    pub(crate) fn handle_sound_lab_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        if matches!(
            self.dialog.as_ref(),
            Some(Dialog::SoundLab(st)) if st.preset_save_prompt.is_some()
        ) {
            if clicked {
                if let Some(action) = self.hotspot_at(x, y) {
                    if matches!(
                        action,
                        Action::SoundLabSavePresetConfirm | Action::SoundLabSavePresetCancel
                    ) {
                        self.execute_action(action);
                    }
                }
            }
            return;
        }
        let ctx = match self.dialog.as_ref() {
            Some(Dialog::SoundLab(st)) if !st.target.is_audio() => {
                Some((st.model(), st.params.looped))
            }
            _ => None,
        };
        if clicked {
            if let Some((model, looped)) = ctx {
                if let Some(ctrl_idx) = crate::ui::sound_lab::sound_lab_knob_at(model, looped, x, y)
                {
                    let start_val = match self.dialog.as_mut() {
                        Some(Dialog::SoundLab(st)) => {
                            st.active_control = ctrl_idx;
                            st.controls()
                                .get(ctrl_idx)
                                .map(|c| st.params.get_param(c.param))
                                .unwrap_or(0)
                        }
                        _ => 0,
                    };
                    self.acid_knob_drag = Some((ctrl_idx, y, start_val));
                    return;
                }
            }
            if let Some(action) = self.hotspot_at(x, y) {
                self.execute_action(action);
            }
            return;
        }
        if down {
            if let Some((ctrl_idx, start_y, start_val)) = self.acid_knob_drag {
                let acid_patch = match self.dialog.as_mut() {
                    Some(Dialog::SoundLab(st)) => {
                        if let Some(ctrl) = st.controls().get(ctrl_idx).copied() {
                            let span = (ctrl.max - ctrl.min).max(1) as f32;
                            let delta = ((start_y - y) as f32 * (span / 110.0)).round() as i32;
                            st.params.set_param(ctrl.param, start_val + delta);
                            st.refresh_preview();
                        }
                        (st.model() == crate::synth::SoundModel::Acid).then_some(st.params.acid)
                    }
                    _ => None,
                };
                if let Some(patch) = acid_patch {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    eng.update_acid_preview_patch(patch);
                }
            }
        }
        if released {
            self.acid_knob_drag = None;
        }
    }

    pub(crate) fn handle_master_fx_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        if clicked {
            if let Some(idx) = crate::ui::render::master_fx_knob_at(x, y) {
                self.master_fx_selected = idx;
                let (before, cur_val) = {
                    let eng = self.lock();
                    (
                        eng.module.clone(),
                        crate::ui::render::master_fx_knob_value(&eng.module.master_fx, idx),
                    )
                };
                self.master_fx_knob_drag = Some((idx, y, cur_val, Some(before)));
                return;
            }
            if let Some(action) = self.hotspot_at(x, y) {
                self.execute_action(action);
            }
            return;
        }
        if down {
            if let Some((idx, start_y, start_val, before)) = self.master_fx_knob_drag.take() {
                let k = crate::ui::render::MASTER_FX_KNOBS[idx];
                let (min, max, sync) = {
                    let eng = self.lock();
                    let sync = idx == 4 && eng.module.master_fx.delay_sync;
                    if sync {
                        (0, 5, true)
                    } else {
                        (k.min, k.max, false)
                    }
                };
                let span = (max - min).max(1) as f32;
                let px_range = if sync { 72.0 } else { 110.0 };
                let delta = ((start_y - y) as f32 * (span / px_range)).round() as i32;
                let next = (start_val + delta).clamp(min, max);
                {
                    let mut eng = self.lock();
                    crate::ui::render::set_master_fx_knob_value(
                        &mut eng.module.master_fx,
                        idx,
                        next,
                    );
                    eng.module.modified = true;
                }
                self.master_fx_knob_drag = Some((idx, start_y, start_val, before));
            }
        }
        if released {
            if let Some((_idx, _sy, _sv, Some(before))) = self.master_fx_knob_drag.take() {
                let changed = self.lock().module.master_fx != before.master_fx;
                if changed {
                    self.record_module_undo_labeled(before, "Master FX knob");
                }
            }
            self.master_fx_knob_drag = None;
        }
    }

    pub(crate) fn handle_routing_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        if clicked {
            let knob = match self.dialog.as_ref() {
                Some(Dialog::Routing(st)) if st.tab == 0 => routing_knob_at(x, y),
                _ => None,
            };
            if let Some(field) = knob {
                let channels = self.lock().module.channels.clamp(1, MAX_CHANNELS);
                let Some(Dialog::Routing(st)) = self.dialog.as_ref() else {
                    return;
                };
                let ch = st.channel.min(channels - 1);
                let (before, start_val) = {
                    let eng = self.lock();
                    (
                        eng.module.clone(),
                        crate::ui::render::routing_knob_value(&eng.module, channels, ch, field),
                    )
                };
                self.execute_action(Action::RoutingSelectField(field));
                self.routing_knob_drag = Some((ch, field, y, start_val, before));
                return;
            }
            if let Some(action) = self.hotspot_at(x, y) {
                self.execute_action(action);
            }
            return;
        }
        if down {
            if let Some((ch, field, start_y, start_val, before)) = self.routing_knob_drag.take() {
                let channels = self.lock().module.channels.clamp(1, MAX_CHANNELS);
                let ch = ch.min(channels - 1);
                let (min, max) = crate::ui::render::routing_knob_range(channels, field);
                let span = (max - min).max(1) as f32;
                let delta = ((start_y - y) as f32 * (span / 110.0)).round() as i32;
                let next = (start_val + delta).clamp(min, max);
                {
                    let mut eng = self.lock();
                    if crate::ui::render::set_routing_knob_value(
                        &mut eng.module,
                        channels,
                        ch,
                        field,
                        next,
                    ) {
                        eng.module.modified = true;
                    }
                }
                self.routing_knob_drag = Some((ch, field, start_y, start_val, before));
            }
        }
        if released {
            if let Some((ch, field, _sy, start_val, before)) = self.routing_knob_drag.take() {
                let channels = self.lock().module.channels.clamp(1, MAX_CHANNELS);
                let ch = ch.min(channels - 1);
                let now = {
                    let eng = self.lock();
                    crate::ui::render::routing_knob_value(&eng.module, channels, ch, field)
                };
                if now != start_val {
                    self.record_module_undo_labeled(before, "routing");
                }
            }
            self.routing_knob_drag = None;
        }
    }

    pub(crate) fn handle_ai_assist_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        if self.ai_state.pending_write.is_some() {
            // A file-write confirmation is modal inside the dialog: only its
            // ALLOW / DENY buttons respond until the user answers.
            if clicked {
                if let Some(action) = self.hotspot_at(x, y) {
                    if matches!(action, Action::AiWriteAllow | Action::AiWriteDeny) {
                        self.execute_action(action);
                    }
                }
            }
            return;
        }
        if clicked {
            // Chat log scrollbar: click/drag jumps the log to that position.
            if self.ai_state.tab == AiTab::Chat {
                let (sx, sy, sw, sh) = self.ai_state.chat_scrollbar_rect();
                if x >= sx && x < sx + sw && y >= sy && y < sy + sh {
                    self.ai_state.log_scroll_drag = true;
                    self.ai_scroll_chat_to_y(y);
                    return;
                }
            }
            // Clicking inside a text field jumps the caret to that character
            // column (prompt bar on CHAT, settings fields on SETTINGS).
            if self.ai_state.tab == AiTab::Chat {
                let (ix, iy, iw, ih) = self.ai_state.prompt_input_rect();
                if x >= ix && x < ix + iw && y >= iy && y < iy + ih {
                    let col = ((x - (ix + 6)).max(0) / 8) as usize;
                    self.ai_click_text_field(AiField::Prompt, col);
                    return;
                }
            } else {
                for field in [AiField::BaseUrl, AiField::Model, AiField::ApiKey] {
                    if let Some((fx, fy, fw, fh)) = self.ai_state.settings_field_rect(field) {
                        if x >= fx && x < fx + fw && y >= fy && y < fy + fh {
                            let col = ((x - (fx + 6)).max(0) / 8) as usize;
                            self.ai_click_text_field(field, col);
                            return;
                        }
                    }
                }
            }
            let (wx, wy, ww, _) = self.ai_state.modal_rect();
            // Drag from the modal title bar (leave the top-right `?` help button clickable).
            if x >= wx && x < wx + ww - 22 && y >= wy && y < wy + 18 {
                self.ai_state.drag = Some((x - wx, y - wy));
                return;
            }
            if let Some(action) = self.hotspot_at(x, y) {
                self.execute_action(action);
            }
            return;
        }
        if down {
            if self.ai_state.log_scroll_drag {
                self.ai_scroll_chat_to_y(y);
                return;
            }
            if let Some((dx, dy)) = self.ai_state.drag {
                let max_x = (crate::ui::SCREEN_W as i32 - crate::ui::app::AI_MODAL_W).max(0);
                let max_y = (crate::ui::SCREEN_H as i32 - crate::ui::app::AI_MODAL_H).max(0);
                self.ai_state.pos = Some(((x - dx).clamp(0, max_x), (y - dy).clamp(0, max_y)));
            }
        }
        if released {
            self.ai_state.drag = None;
            self.ai_state.log_scroll_drag = false;
        }
    }

    /// Move the AI chat log scrollbar to the track position under mouse `y`.
    pub(crate) fn ai_scroll_chat_to_y(&mut self, y: i32) {
        let total = ai_chat_lines(&self.ai_state).len();
        let max_scroll = total.saturating_sub(AI_LOG_VISIBLE);
        if max_scroll == 0 {
            self.ai_state.scroll = 0;
            self.ai_state.log_follow = true;
            return;
        }
        let (_sx, sy, _sw, sh) = self.ai_state.chat_scrollbar_rect();
        let track = (sh - 2).max(1) as f32;
        let frac = ((y - (sy + 1)) as f32 / track).clamp(0.0, 1.0);
        let off = (frac * max_scroll as f32).round() as usize;
        self.ai_state.scroll = off.min(max_scroll);
        self.ai_state.log_follow = self.ai_state.scroll >= max_scroll;
    }
}
