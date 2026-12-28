//! Sound Lab dialog state: context-aware instrument/source designer for the
//! offline Synth/Drum/FX generator and live ChipTune/SID patches.

use std::path::PathBuf;

use crate::model::{Sample, SidPatch};
use crate::preset_store::{
    self, custom_index, custom_virtual_index, is_custom_index, UserPreset, MAX_PRESET_NAME,
};
use crate::synth::{self, ControlDef, SoundModel, SoundParam, SoundParams};
use crate::ui::layout::{visible_scroll_offset, SOUND_LAB_PRESET_VISIBLE};

/// What the Sound Lab draft is targeting when Apply/Create is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundLabTarget {
    /// Create a brand-new instrument in a free slot (0-based).
    New { instrument: Option<usize> },
    /// Add the generated sample as a new layer in an existing instrument.
    NewSample { instrument: usize },
    /// Edit a generated Synth/Drum/FX sample recipe in place.
    EditSample { instrument: usize, sample: usize },
    /// Edit an existing live ChipTune/SID patch in place.
    EditSid { instrument: usize },
    /// Selected sample is imported/audio PCM without generator parameters.
    Audio { instrument: usize, sample: usize },
}

impl SoundLabTarget {
    pub fn instrument(self) -> Option<usize> {
        match self {
            SoundLabTarget::New { instrument } => instrument,
            SoundLabTarget::NewSample { instrument }
            | SoundLabTarget::EditSample { instrument, .. }
            | SoundLabTarget::EditSid { instrument }
            | SoundLabTarget::Audio { instrument, .. } => Some(instrument),
        }
    }

    pub fn sample(self) -> Option<usize> {
        match self {
            SoundLabTarget::EditSample { sample, .. } | SoundLabTarget::Audio { sample, .. } => {
                Some(sample)
            }
            _ => None,
        }
    }

    pub fn is_audio(self) -> bool {
        matches!(self, SoundLabTarget::Audio { .. })
    }

    pub fn is_edit(self) -> bool {
        matches!(
            self,
            SoundLabTarget::EditSample { .. } | SoundLabTarget::EditSid { .. }
        )
    }
}

/// Global preset indices shown in the browser for the selected engine tab.
/// Only presets belonging to `model` are listed; switching tabs swaps the bank.
pub fn browser_entries(model: SoundModel) -> Vec<usize> {
    synth::presets_for_model(model)
}

pub fn browser_len(model: SoundModel) -> usize {
    browser_entries(model).len()
}

#[derive(Clone, Debug)]
pub struct SoundLabState {
    /// Where the draft will be written.
    pub target: SoundLabTarget,
    /// Engine locked for edit targets so an existing patch/sample cannot be
    /// accidentally converted to another kind while tweaking it.
    locked_model: Option<SoundModel>,
    /// Active model tab.
    pub model_tab: SoundModel,
    /// Last globally selected preset index (kept stable for tests/actions).
    pub preset_index: usize,
    /// First visible preset-browser row (shared by wheel and scrollbar).
    pub scroll: usize,
    pub active_control: usize,
    pub params: SoundParams,
    /// Display/generated name: preset name, INIT name or existing name.
    custom_name: Option<String>,
    /// Cached waveform/preview sample for the current parameters.
    preview: Sample,
    /// Inline validation/status message shown in the dialog.
    pub message: String,
    /// User-created presets loaded from the per-user presets file.
    pub user_presets: Vec<UserPreset>,
    /// Override for the presets file path (tests); `None` uses the config dir.
    pub presets_path: Option<PathBuf>,
    /// Inline "save custom preset" name prompt (Some = editing a name).
    pub preset_save_prompt: Option<String>,
    /// Validation error shown inside the save-preset prompt.
    pub preset_save_error: Option<String>,
}

/// One rotary knob rendered inside the Sound Lab right panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnobSlot {
    pub ctrl_idx: usize,
    pub cx: i32,
    pub cy: i32,
    pub radius: i32,
}

/// Sound Lab panel geometry shared by the knob renderer and mouse input.
pub const SOUND_LAB_W: i32 = 760;
pub const SOUND_LAB_H: i32 = 460;

fn grid_knobs(
    controls: &[usize],
    cols: usize,
    radius: i32,
    top_y: i32,
    row_h: i32,
) -> Vec<KnobSlot> {
    let x = (crate::ui::fb::SCREEN_W as i32 - SOUND_LAB_W) / 2;
    let y = (crate::ui::fb::SCREEN_H as i32 - SOUND_LAB_H) / 2;
    let rx = x + 210;
    let ry = y + 24;
    let rw = SOUND_LAB_W - 220;
    let cell_w = (rw - 24) / cols as i32;
    let mut out = Vec::with_capacity(controls.len());
    for (slot, &ctrl_idx) in controls.iter().enumerate() {
        let row = slot / cols;
        let col = slot % cols;
        // Center an incomplete last row (e.g., FX's 3+2 layout).
        let remaining = controls.len() - row * cols;
        let row_items = remaining.min(cols) as i32;
        let row_left = rx + 12 + ((rw - 24) - row_items * cell_w) / 2;
        let cx = row_left + col as i32 * cell_w + cell_w / 2;
        let cy = ry + top_y + row as i32 * row_h;
        out.push(KnobSlot {
            ctrl_idx,
            cx,
            cy,
            radius,
        });
    }
    out
}

/// Rotary knob layout for any Sound Lab engine (single source of truth for
/// rendering, click/drag hit-testing, and mouse-wheel control).
pub fn sound_lab_knob_layout(model: SoundModel, looped: bool) -> Vec<KnobSlot> {
    match model {
        SoundModel::Synth if looped => grid_knobs(&[2, 3, 4], 3, 28, 224, 96),
        SoundModel::Synth => grid_knobs(&[2, 3, 4, 5, 6, 7, 8, 9, 10], 3, 15, 176, 65),
        SoundModel::Drum => grid_knobs(&[0, 1, 2, 3, 4, 5, 6, 7, 8], 3, 15, 176, 65),
        SoundModel::Fx => grid_knobs(&[0, 1, 2, 3, 4], 3, 25, 186, 102),
        SoundModel::Sid => grid_knobs(&[2, 3, 4, 5, 6, 7, 9, 10, 1, 13, 14, 15], 4, 14, 176, 65),
        SoundModel::Acid => grid_knobs(
            &[2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
            5,
            16,
            176,
            65,
        ),
    }
}

/// Find which rotary knob (if any) contains logical coordinate `(mx, my)`.
pub fn sound_lab_knob_at(model: SoundModel, looped: bool, mx: i32, my: i32) -> Option<usize> {
    for slot in sound_lab_knob_layout(model, looped) {
        let hit = slot.radius + 8;
        let dx = mx - slot.cx;
        let dy = my - slot.cy;
        if dx * dx + dy * dy <= hit * hit {
            return Some(slot.ctrl_idx);
        }
    }
    None
}

impl SoundLabState {
    fn base(
        target: SoundLabTarget,
        locked_model: Option<SoundModel>,
        params: SoundParams,
        custom_name: Option<String>,
        preset_index: usize,
        preview: Sample,
    ) -> Self {
        let model_tab = params.model;
        let presets_path = preset_store::preset_path();
        let user_presets = presets_path
            .as_deref()
            .map(preset_store::load_presets_from)
            .unwrap_or_default();
        let mut st = Self {
            target,
            locked_model,
            model_tab,
            preset_index,
            scroll: 0,
            active_control: 0,
            params,
            custom_name,
            preview,
            message: String::new(),
            user_presets,
            presets_path,
            preset_save_prompt: None,
            preset_save_error: None,
        };
        st.ensure_preset_visible();
        st
    }

    /// Start a new-instrument draft in a free slot.
    pub fn new_instrument(instrument: Option<usize>, preset_index: usize) -> Self {
        let idx = preset_index % synth::preset_count();
        let params = synth::preset_params(idx);
        let name = synth::preset_info(idx).name.to_string();
        let mut st = Self::base(
            SoundLabTarget::New { instrument },
            None,
            params,
            Some(name),
            idx,
            Sample::default(),
        );
        // A normal preset selection (not a custom/INIT draft) highlights the
        // preset row; base() receives a custom name only for INIT drafts.
        st.custom_name = None;
        st.refresh_preview();
        st.ensure_preset_visible();
        st
    }

    /// Start a "add generated sample to existing instrument" draft.
    pub fn new_sample(instrument: usize, preset_index: usize) -> Self {
        let idx = preset_index % synth::preset_count();
        let params = synth::preset_params(idx);
        let mut st = Self::base(
            SoundLabTarget::NewSample { instrument },
            None,
            params,
            Some(synth::preset_info(idx).name.to_string()),
            idx,
            Sample::default(),
        );
        st.custom_name = None;
        st.refresh_preview();
        st.ensure_preset_visible();
        st
    }

    /// Start an add-layer draft for a specific engine (New Layer → Synth/Drum/FX/SID).
    pub fn new_sample_with_model(instrument: usize, model: SoundModel) -> Self {
        let mut params = SoundParams::defaults(model);
        params.model = model;
        let mut st = Self::base(
            SoundLabTarget::NewSample { instrument },
            None,
            params,
            Some(model.init_name().to_string()),
            synth::presets_for_model(model)
                .first()
                .copied()
                .unwrap_or(0),
            Sample::default(),
        );
        st.refresh_preview();
        st.ensure_preset_visible();
        st
    }

    /// Edit an existing generated Synth/Drum/FX recipe in place.
    pub fn edit_sample(
        instrument: usize,
        sample: usize,
        params: SoundParams,
        sample_name: String,
    ) -> Self {
        let model = params.model;
        let preset_index = synth::presets_for_model(model)
            .first()
            .copied()
            .unwrap_or(0);
        let name = if sample_name.trim().is_empty() {
            params.model.init_name().to_string()
        } else {
            sample_name
        };
        let mut st = Self::base(
            SoundLabTarget::EditSample { instrument, sample },
            Some(model),
            params,
            Some(name),
            preset_index,
            Sample::default(),
        );
        st.refresh_preview();
        st
    }

    /// Edit an existing live SID patch in place.
    pub fn edit_sid(instrument: usize, patch: SidPatch, instrument_name: String) -> Self {
        let mut params = SoundParams::defaults(SoundModel::Sid);
        params.model = SoundModel::Sid;
        params.sid = patch;
        let preset_index = synth::presets_for_model(SoundModel::Sid)
            .first()
            .copied()
            .unwrap_or(0);
        let name = if instrument_name.trim().is_empty() {
            "SID Instrument".to_string()
        } else {
            instrument_name
        };
        let mut st = Self::base(
            SoundLabTarget::EditSid { instrument },
            Some(SoundModel::Sid),
            params,
            Some(name),
            preset_index,
            Sample::default(),
        );
        st.refresh_preview();
        st
    }

    /// Read-only view of an imported/audio sample with no generator recipe.
    pub fn audio(
        instrument: usize,
        sample: usize,
        sample_data: Sample,
        sample_name: String,
    ) -> Self {
        let mut params = SoundParams::defaults(SoundModel::Synth);
        params.model = SoundModel::Synth;
        let mut preview = sample_data;
        preview.name = if sample_name.trim().is_empty() {
            "Audio Sample".to_string()
        } else {
            sample_name.clone()
        };
        Self::base(
            SoundLabTarget::Audio { instrument, sample },
            None,
            params,
            Some(preview.name.clone()),
            synth::presets_for_model(SoundModel::Synth)
                .first()
                .copied()
                .unwrap_or(0),
            preview,
        )
    }

    /// Preset-browser entries for the active model: built-in indices followed
    /// by virtual custom-preset indices.
    pub fn browser_entries(&self) -> Vec<usize> {
        preset_store::preset_entries_for_model(self.model_tab, &self.user_presets)
    }

    pub fn browser_len(&self) -> usize {
        self.browser_entries().len()
    }

    /// Whether a browser entry is a user-created custom preset.
    pub fn is_custom_preset(&self, idx: usize) -> bool {
        custom_index(idx).is_some_and(|ci| ci < self.user_presets.len())
    }

    /// Display/browser label for a built-in or custom preset index.
    pub fn preset_label(&self, idx: usize) -> String {
        if let Some(ci) = custom_index(idx) {
            self.user_presets
                .get(ci)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "Custom".to_string())
        } else {
            synth::preset_info(idx).name.to_string()
        }
    }

    pub fn preset_name(&self) -> &str {
        if let Some(name) = &self.custom_name {
            return name;
        }
        if let Some(ci) = custom_index(self.preset_index) {
            if let Some(p) = self.user_presets.get(ci) {
                return &p.name;
            }
        }
        synth::preset_info(self.preset_index).name
    }

    pub fn custom_name(&self) -> Option<&str> {
        self.custom_name.as_deref()
    }

    pub fn model(&self) -> SoundModel {
        self.params.model
    }

    pub fn locked_model(&self) -> Option<SoundModel> {
        self.locked_model
    }

    pub fn can_switch_model(&self) -> bool {
        self.locked_model.is_none() && !self.target.is_audio()
    }

    /// Replace the draft with an INIT default for the current engine.
    pub fn init_model(&mut self, model: SoundModel) {
        if let Some(locked) = self.locked_model {
            if locked != model {
                self.message = format!(
                    "Editing a {} source - use NEW INSTRUMENT to change engine",
                    locked.tab_label()
                );
                return;
            }
        }
        self.model_tab = model;
        self.params = SoundParams::defaults(model);
        self.params.model = model;
        self.custom_name = Some(model.init_name().to_string());
        self.active_control = 0;
        self.message.clear();
        self.ensure_preset_visible();
        self.refresh_preview();
    }

    pub fn select_model(&mut self, model: SoundModel) {
        if self.target.is_audio() {
            return;
        }
        if let Some(locked) = self.locked_model {
            if locked != model {
                self.message = format!(
                    "Editing a {} source - use NEW INSTRUMENT to change engine",
                    locked.tab_label()
                );
            }
            // Clicking the already-active tab while editing must not reset the
            // loaded patch/recipe; INIT resets explicitly.
            return;
        }
        self.init_model(model);
    }

    pub fn select_preset(&mut self, index: usize) {
        if self.target.is_audio() {
            return;
        }
        let (idx, model, params, custom_selected) = if let Some(ci) = custom_index(index) {
            let Some(p) = self.user_presets.get(ci) else {
                return;
            };
            (
                custom_virtual_index(ci),
                p.params.model,
                p.params.clone(),
                true,
            )
        } else {
            let idx = index % synth::preset_count();
            let info = synth::preset_info(idx);
            (idx, info.model, synth::preset_params(idx), false)
        };
        if let Some(locked) = self.locked_model {
            if model != locked {
                self.message = format!(
                    "Editing a {} source - use NEW INSTRUMENT to change engine",
                    locked.tab_label()
                );
                return;
            }
        }
        self.preset_index = idx;
        self.model_tab = model;
        self.params = params;
        self.custom_name = None;
        self.active_control = 0;
        self.message.clear();
        self.preset_save_prompt = None;
        self.preset_save_error = None;
        let _ = custom_selected;
        self.ensure_preset_visible();
        self.refresh_preview();
    }

    /// Move selection within the current engine's preset group.
    pub fn select_relative_preset(&mut self, dir: i32) {
        let list = self.browser_entries();
        if list.is_empty() {
            return;
        }
        let pos = if self.custom_name.is_none() {
            list.iter().position(|&i| i == self.preset_index)
        } else {
            None
        };
        let n = list.len() as i32;
        let next = match pos {
            Some(p) => (p as i32 + dir).rem_euclid(n) as usize,
            None => {
                if dir >= 0 {
                    0
                } else {
                    list.len() - 1
                }
            }
        };
        self.select_preset(list[next]);
    }

    /// Clamp and keep the selected preset visible in the selected model's bank.
    pub fn ensure_preset_visible(&mut self) {
        let entries = self.browser_entries();
        let pos = if self.custom_name.is_none() {
            entries
                .iter()
                .position(|&i| i == self.preset_index)
                .unwrap_or(0)
        } else {
            0
        };
        self.scroll =
            visible_scroll_offset(self.scroll, pos, entries.len(), SOUND_LAB_PRESET_VISIBLE);
    }

    /// Scroll the browser viewport without changing the draft.
    pub fn scroll_presets(&mut self, delta: i32) {
        let max_scroll = self.browser_len().saturating_sub(SOUND_LAB_PRESET_VISIBLE);
        self.scroll = (self.scroll as i32 + delta).clamp(0, max_scroll as i32) as usize;
    }

    /// Begin the inline custom-preset naming prompt, prefilled with the
    /// current preset/custom name.
    pub fn prompt_save_custom_preset(&mut self) {
        if self.target.is_audio() {
            return;
        }
        let seed = if let Some(name) = &self.custom_name {
            name.clone()
        } else {
            self.preset_name().to_string()
        };
        self.preset_save_prompt = Some(seed.chars().take(MAX_PRESET_NAME).collect());
        self.preset_save_error = None;
        self.message.clear();
    }

    pub fn cancel_save_custom_preset(&mut self) {
        self.preset_save_prompt = None;
        self.preset_save_error = None;
    }

    pub fn push_preset_prompt_char(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        if let Some(name) = self.preset_save_prompt.as_mut() {
            if name.chars().count() < MAX_PRESET_NAME {
                name.push(c);
                self.preset_save_error = None;
            }
        }
    }

    pub fn pop_preset_prompt_char(&mut self) {
        if let Some(name) = self.preset_save_prompt.as_mut() {
            name.pop();
            self.preset_save_error = None;
        }
    }

    /// Save the current draft as a named custom preset in the user preset
    /// file and select the resulting custom preset. Keeps the name prompt open
    /// with an inline error when validation or disk writing fails.
    pub fn commit_save_custom_preset(&mut self) -> bool {
        let Some(raw) = self.preset_save_prompt.clone() else {
            return false;
        };
        let name = match preset_store::sanitize_preset_name(&raw) {
            Ok(name) => name,
            Err(err) => {
                self.preset_save_error = Some(err);
                return false;
            }
        };
        let Some(path) = self.presets_path.clone() else {
            self.preset_save_error = Some("No user config directory for presets".into());
            return false;
        };
        let mut next = self.user_presets.clone();
        let ci = match preset_store::upsert_preset(&mut next, &name, &self.params) {
            Ok(ci) => ci,
            Err(err) => {
                self.preset_save_error = Some(err);
                return false;
            }
        };
        if let Err(err) = preset_store::save_presets_to(&path, &next) {
            self.preset_save_error = Some(err);
            return false;
        }
        self.user_presets = next;
        self.preset_save_prompt = None;
        self.preset_save_error = None;
        self.model_tab = self.params.model;
        self.preset_index = custom_virtual_index(ci);
        self.custom_name = None;
        self.ensure_preset_visible();
        self.message = format!("Saved custom preset '{}'", name);
        self.refresh_preview();
        true
    }

    /// Cached preview/waveform sample for the current model and parameters.
    pub fn preview_sample(&self) -> &Sample {
        &self.preview
    }

    pub(crate) fn refresh_preview(&mut self) {
        if self.target.is_audio() {
            return;
        }
        self.preview = synth::generate_sound(&self.params, self.preset_name());
    }

    pub fn controls(&self) -> &'static [ControlDef] {
        if self.target.is_audio() {
            &[]
        } else {
            self.params.controls()
        }
    }

    pub fn clamp_active_control(&mut self) {
        let n = self.controls().len();
        if n == 0 {
            self.active_control = 0;
        } else if self.active_control >= n {
            self.active_control = n - 1;
        }
    }

    pub fn cycle_control(&mut self, dir: i32) {
        let n = self.controls().len();
        if n == 0 {
            self.active_control = 0;
            return;
        }
        self.active_control = ((self.active_control as i32 + dir).rem_euclid(n as i32)) as usize;
    }

    pub fn step_param(&mut self, param: SoundParam, delta: i32) {
        if self.target.is_audio() {
            return;
        }
        let def = synth::param_def(param);
        let current = self.params.get_param(param);
        let next = current.saturating_add(delta.saturating_mul(def.step.max(1)));
        self.params.set_param(param, next);
        self.clamp_active_control();
        self.message.clear();
        self.refresh_preview();
    }

    pub fn step_active(&mut self, delta: i32) {
        let Some(ctrl) = self.controls().get(self.active_control).copied() else {
            return;
        };
        self.step_param(ctrl.param, delta);
    }

    pub fn reseed(&mut self) {
        if self.target.is_audio() || matches!(self.params.model, SoundModel::Sid | SoundModel::Acid)
        {
            return;
        }
        self.params.seed = (self.params.seed + 37) % 256;
        self.message.clear();
        self.refresh_preview();
    }

    /// Switch an audio-sample view into a new-instrument draft.
    pub fn start_new_instrument(&mut self, instrument: Option<usize>) {
        let idx = if is_custom_index(self.preset_index) {
            0
        } else {
            self.preset_index % synth::preset_count()
        };
        let params = synth::preset_params(idx);
        self.target = SoundLabTarget::New { instrument };
        self.locked_model = None;
        self.model_tab = params.model;
        self.params = params;
        self.custom_name = None;
        self.active_control = 0;
        self.message.clear();
        self.ensure_preset_visible();
        self.refresh_preview();
    }

    /// Switch an audio-sample view into adding a generated layer to the same
    /// instrument.
    pub fn start_add_sample(&mut self, instrument: usize) {
        let mut idx = if is_custom_index(self.preset_index) {
            0
        } else {
            self.preset_index % synth::preset_count()
        };
        if matches!(
            synth::preset_info(idx).model,
            SoundModel::Sid | SoundModel::Acid
        ) {
            idx = 0;
        }
        let params = synth::preset_params(idx);
        self.target = SoundLabTarget::NewSample { instrument };
        self.locked_model = None;
        self.model_tab = params.model;
        self.params = params;
        self.custom_name = None;
        self.active_control = 0;
        self.message.clear();
        self.ensure_preset_visible();
        self.refresh_preview();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_switch_and_loop_control_clamp() {
        let mut st = SoundLabState::new_instrument(Some(0), 0);
        assert_eq!(st.preset_name(), "Sub Sine");
        assert_eq!(st.model(), SoundModel::Synth);
        // Looped preset: 5 controls; switch Loop off -> 11 controls.
        assert_eq!(st.controls().len(), 5);
        st.step_param(SoundParam::Loop, -1);
        assert_eq!(st.controls().len(), 11);
        st.active_control = 10;
        st.step_param(SoundParam::Loop, 1);
        assert_eq!(st.controls().len(), 5);
        assert_eq!(st.active_control, 4);
        st.select_preset(6);
        assert_eq!(st.preset_name(), "Kick");
        assert_eq!(st.model(), SoundModel::Drum);
        assert_eq!(st.active_control, 0);
    }

    #[test]
    fn browser_entries_filter_presets_by_model() {
        let synth_entries = browser_entries(SoundModel::Synth);
        let drum_entries = browser_entries(SoundModel::Drum);
        let fx_entries = browser_entries(SoundModel::Fx);
        let sid_entries = browser_entries(SoundModel::Sid);
        let acid_entries = browser_entries(SoundModel::Acid);
        assert_eq!(synth_entries.len(), 14);
        assert_eq!(drum_entries.len(), 14);
        assert_eq!(fx_entries.len(), 12);
        assert_eq!(sid_entries.len(), 24);
        assert_eq!(acid_entries.len(), 10);
        assert_eq!(
            synth_entries.len()
                + drum_entries.len()
                + fx_entries.len()
                + sid_entries.len()
                + acid_entries.len(),
            synth::preset_count()
        );
        for (model, entries) in [
            (SoundModel::Synth, &synth_entries),
            (SoundModel::Drum, &drum_entries),
            (SoundModel::Fx, &fx_entries),
            (SoundModel::Sid, &sid_entries),
            (SoundModel::Acid, &acid_entries),
        ] {
            assert!(entries
                .iter()
                .all(|&i| synth::preset_info(i).model == model));
        }
        assert_eq!(sid_entries[0], 15);
        assert!(sid_entries.contains(&46));
        assert!(sid_entries.contains(&63));
        assert!(!sid_entries.contains(&0));
        assert!(!synth_entries.contains(&15));
    }

    #[test]
    fn init_draft_and_edit_lock_behaviour() {
        let mut st = SoundLabState::new_instrument(Some(0), 0);
        st.select_model(SoundModel::Sid);
        assert_eq!(st.model(), SoundModel::Sid);
        assert_eq!(st.preset_name(), "Init SID");
        assert_eq!(st.model_tab, SoundModel::Sid);
        assert_eq!(st.scroll, 0);
        let patch = SidPatch::default();
        let mut edit = SoundLabState::edit_sid(2, patch, "Imported".into());
        assert_eq!(edit.preset_name(), "Imported");
        assert_eq!(edit.model(), SoundModel::Sid);
        edit.select_preset(0); // Synth preset must be rejected while editing SID.
        assert_eq!(edit.model(), SoundModel::Sid);
        assert!(edit.message.contains("NEW INSTRUMENT"));
    }

    #[test]
    fn custom_presets_extend_scrollable_browser_banks() {
        let mut st = SoundLabState::new_instrument(Some(0), 0);
        assert_eq!(
            st.browser_len(),
            synth::presets_for_model(SoundModel::Synth).len()
        );
        let base_params = SoundParams::defaults(SoundModel::Synth);
        for i in 0..25 {
            st.user_presets.push(UserPreset {
                name: format!("User {:02}", i + 1),
                params: base_params.clone(),
            });
        }
        assert_eq!(
            st.browser_len(),
            synth::presets_for_model(SoundModel::Synth).len() + 25
        );
        let last = custom_virtual_index(st.user_presets.len() - 1);
        st.select_preset(last);
        assert_eq!(st.preset_index, last);
        assert_eq!(st.preset_name(), "User 25");
        assert!(
            st.scroll > 0,
            "selecting a far custom preset scrolls the list"
        );
        let scroll_before = st.scroll;
        st.scroll_presets(-3);
        assert_eq!(st.scroll, scroll_before - 3);
        st.scroll_presets(100);
        assert_eq!(st.scroll, st.browser_len() - SOUND_LAB_PRESET_VISIBLE);
        // The custom preset does not appear under another model's tab.
        st.select_model(SoundModel::Drum);
        assert!(!st.browser_entries().iter().any(|&idx| is_custom_index(idx)));
    }

    #[test]
    fn loom3_knob_layout_exposes_extended_controls_within_panel() {
        let slots = sound_lab_knob_layout(SoundModel::Acid, false);
        assert_eq!(slots.len(), 15);
        let params = SoundParams::defaults(SoundModel::Acid);
        assert_eq!(params.controls().len(), 17);
        let mut seen = std::collections::BTreeSet::new();
        let rx = (crate::ui::fb::SCREEN_W as i32 - SOUND_LAB_W) / 2 + 210;
        let ry = (crate::ui::fb::SCREEN_H as i32 - SOUND_LAB_H) / 2 + 24;
        let rw = SOUND_LAB_W - 220;
        let rh = 380;
        for slot in &slots {
            assert!(seen.insert(slot.ctrl_idx));
            assert!((2..params.controls().len()).contains(&slot.ctrl_idx));
            assert!(slot.cx - slot.radius >= rx);
            assert!(slot.cx + slot.radius <= rx + rw);
            assert!(slot.cy - slot.radius - 14 >= ry);
            assert!(slot.cy + slot.radius + 18 <= ry + rh);
        }
        assert_eq!(seen.len(), 15);
        // Every extended LOOM3 control has a unique parameter mapping.
        let acid = params.controls();
        for (a, b) in [
            (SoundParam::AcidFilterAttack, SoundParam::AcidAmpDecay),
            (SoundParam::AcidAmpRelease, SoundParam::AcidSlideTime),
            (SoundParam::AcidKeyTrack, SoundParam::AcidPulseWidth),
            (SoundParam::AcidSubLevel, SoundParam::AcidAccentDecay),
        ] {
            assert_ne!(a.index(), b.index());
            assert!(acid.iter().any(|c| c.param == a));
            assert!(acid.iter().any(|c| c.param == b));
        }
        assert!(acid.iter().any(|c| c.param == SoundParam::AcidPreDrive));
        assert_eq!(
            crate::synth::format_param(SoundParam::AcidAmpDecay, 100),
            "HOLD"
        );
        assert!(crate::synth::format_param(SoundParam::AcidSlideTime, 50).ends_with("ms"));
    }
}
