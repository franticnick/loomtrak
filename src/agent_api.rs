//! Shared music-semantic JSON tool layer for AI agents and MCP servers.
//!
//! Designed around readable musical concepts (`"C-3"`, `"F#4"`, `"OFF"`, scale
//! names, synth preset names, Arranger slots, Master FX knobs) rather than raw
//! XM bytes. Every mutating tool pushes a labeled undo snapshot so changes are
//! always safely reversible.
//!
//! This module owns the `AgentSession` state, undo stack, tool dispatch and
//! shared value parsers. Tool implementations live in the `agent_tools_*`
//! modules; the MCP/AI schema catalog lives in `agent_tool_schemas`.

use crate::engine::MixSnapshot;
use crate::json::Json;
use crate::model::{Module, MAX_CHANNELS, MAX_INSTRUMENTS, NOTE_OFF};

const MAX_UNDO: usize = 32;

/// Stateful headless editing session backing MCP and AI Assist tool loops.
/// Two-digit uppercase hex label matching the Pattern/GRID instrument numbers
/// (e.g. slot 13 displays as `0D`).
pub(crate) fn instrument_hex_label(slot: usize) -> String {
    if slot == 0 {
        return "00".to_string();
    }
    format!("{:02X}", slot.min(MAX_INSTRUMENTS))
}

/// Parse a 1-based instrument slot from a JSON integer/decimal string or a UI
/// hex label/string (e.g. `13`, `"13"`, `"0D"`, `"0x0D"`). Returns `None`
/// outside `1..=128`.
pub(crate) fn parse_instrument_slot(v: &Json) -> Option<usize> {
    let n = if let Some(u) = v.as_u64() {
        u
    } else {
        let raw = v.as_str()?;
        let s = raw.trim();
        if s.is_empty() {
            return None;
        }
        if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
            u64::from_str_radix(h, 16).ok()?
        } else if s.chars().any(|c| c.is_ascii_alphabetic()) {
            u64::from_str_radix(s, 16).ok()?
        } else {
            s.parse::<u64>().ok()?
        }
    };
    (1..=MAX_INSTRUMENTS as u64)
        .contains(&n)
        .then_some(n as usize)
}

pub struct AgentSession {
    pub module: Module,
    undo_stack: Vec<(String, Module)>,
    /// Mixer snapshot used for offline analysis, renders and exports. Headless
    /// sessions use defaults; the live GUI bridge fills it from the engine.
    pub mix: MixSnapshot,
    pub limiter_enabled: bool,
    pub limiter_ceiling_db: f64,
}

impl AgentSession {
    pub fn new(mut module: Module) -> Self {
        module.mixer = module.mixer.sanitized();
        let mix = MixSnapshot::from_mixer_state(&module.mixer);
        let limiter_enabled = module.mixer.limiter_enabled;
        let limiter_ceiling_db = 20.0 * module.mixer.limiter_ceiling.max(1e-6).log10() as f64;
        Self {
            module,
            undo_stack: Vec::new(),
            mix,
            limiter_enabled,
            limiter_ceiling_db,
        }
    }

    /// Build a session whose offline analysis/renders use the live mixer and
    /// limiter settings from the GUI engine. The song module's stored mixer
    /// state is also updated so any committed edit/save keeps the live mix.
    pub fn with_mix(
        mut module: Module,
        mix: MixSnapshot,
        limiter_enabled: bool,
        limiter_ceiling_db: f64,
    ) -> Self {
        let ceiling = 10.0f32.powf((limiter_ceiling_db.clamp(-24.0, 0.0) / 20.0) as f32);
        let limiter_ceiling = if module.mixer.limiter_enabled == limiter_enabled
            && (module.mixer.limiter_ceiling - ceiling).abs() <= 1e-4
        {
            module.mixer.limiter_ceiling
        } else {
            ceiling
        };
        module.mixer =
            crate::engine::mixer_state_from_snapshot(&mix, limiter_enabled, limiter_ceiling);
        let mix = MixSnapshot::from_mixer_state(&module.mixer);
        let limiter_enabled = module.mixer.limiter_enabled;
        let limiter_ceiling_db = 20.0 * module.mixer.limiter_ceiling.max(1e-6).log10() as f64;
        Self {
            module,
            undo_stack: Vec::new(),
            mix,
            limiter_enabled,
            limiter_ceiling_db,
        }
    }

    /// Refresh the session's analysis/exports mixer snapshot from the stored
    /// song mixer state (after loading, undoing or `set_mixer`).
    pub(crate) fn sync_mix_from_module(&mut self) {
        let mix = &self.module.mixer;
        self.mix = MixSnapshot::from_mixer_state(mix);
        self.limiter_enabled = mix.limiter_enabled;
        self.limiter_ceiling_db = 20.0 * mix.limiter_ceiling.max(1e-6).log10() as f64;
    }

    pub(crate) fn analysis_opts(
        &self,
        args: &Json,
        default_seconds: f64,
    ) -> crate::mix_analysis::AnalysisOpts {
        crate::mix_analysis::AnalysisOpts {
            rate: args
                .get("rate")
                .and_then(Json::as_u64)
                .unwrap_or(44_100)
                .clamp(8_000, 96_000) as u32,
            seconds: args
                .get("seconds")
                .and_then(Json::as_f64)
                .unwrap_or(default_seconds),
            start_order: args
                .get("start_order")
                .and_then(Json::as_usize)
                .unwrap_or(0)
                .min(self.module.orders.len().saturating_sub(1)),
            limiter_enabled: self.limiter_enabled,
            limiter_ceiling_db: self.limiter_ceiling_db,
        }
    }

    pub fn from_new_song(channels: usize) -> Self {
        Self::new(Module::new(channels.clamp(2, MAX_CHANNELS)))
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub(crate) fn push_undo(&mut self, label: impl Into<String>) {
        if self.undo_stack.len() >= MAX_UNDO {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push((label.into(), self.module.clone()));
    }

    /// Push an explicit pre-mutation snapshot (used by tools that build or
    /// validate changes offline before committing them).
    pub(crate) fn push_undo_snapshot(&mut self, label: impl Into<String>, snapshot: Module) {
        if self.undo_stack.len() >= MAX_UNDO {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push((label.into(), snapshot));
    }

    /// Execute a tool by name with JSON object arguments.
    pub fn call_tool(&mut self, name: &str, args: &Json) -> Result<Json, String> {
        match name {
            "get_song_summary" => Ok(self.get_song_summary()),
            "list_scales" => Ok(self.list_scales()),
            "get_scale" | "describe_scale" => self.get_scale(args),
            "set_grid_scale" => self.set_grid_scale(args),
            "list_instruments" => Ok(self.list_instruments(args)),
            "get_instrument" => self.get_instrument(args),
            "list_presets" => Ok(self.list_presets(args)),
            "list_effects" => Ok(self.list_effects(args)),
            "get_pattern" => self.get_pattern(args),
            "get_grid" => self.get_grid(args),
            "set_grid_column_instrument" => self.set_grid_column_instrument(args),
            "get_matrix_orders" => Ok(self.get_matrix_orders()),
            "get_master_fx" => Ok(self.get_master_fx()),
            "analyze_audio" => self.analyze_audio(args),
            "analyze_mix" => self.analyze_mix(args),
            "analyze_spectrum" => self.analyze_spectrum(args),
            "analyze_masking" => self.analyze_masking(args),
            "analyze_clipping" => self.analyze_clipping(args),
            "compare_stems" => self.compare_stems_tool(args),
            "analyze_arrangement" => self.analyze_arrangement(args),
            "analyze_composition" | "critique_song" => Ok(self.analyze_composition()),
            "critique_melody" => self.critique_melody(args),
            "analyze_timbre" | "analyze_instrument" => self.analyze_timbre(args),
            "get_agent_guide" => Ok(self.get_agent_guide()),
            "get_mixer_state" => self.get_mixer_state(args),
            "get_routing" => self.get_routing(args),
            "set_routing" => self.set_routing(args),
            "set_automation" => self.set_automation(args),
            "new_song" => self.new_song(args),
            "create_starter" => self.create_starter(args),
            "load_song" => self.load_song(args),
            "save_song" => self.save_song(args),
            "set_song_meta" => self.set_song_meta(args),
            "add_custom_scale" => self.add_custom_scale(args),
            "create_pattern" => self.create_pattern(args),
            "set_pattern_notes" => self.write_pattern_events(args, false),
            "write_track" => self.write_pattern_events(args, true),
            "write_progression" => self.write_progression(args),
            "generate_melody" => self.generate_melody(args),
            "generate_bassline" => self.generate_bassline(args),
            "generate_arp" => self.generate_arp(args),
            "generate_chords" => self.generate_chords(args),
            "develop_motif" => self.develop_motif(args),
            "replace_instrument" => self.replace_instrument(args),
            "set_matrix_slot" => self.set_matrix_slot(args),
            "set_matrix_orders" => self.set_matrix_orders(args),
            "delete_matrix_slot" => self.delete_matrix_slot(args),
            "create_grid_kit" => self.create_grid_kit(args),
            "create_sid_kit" => self.create_sid_kit(args),
            "create_grid_from_sid_presets" => self.create_grid_from_sid_presets(args),
            "generate_drums" => self.generate_drums(args),
            "create_loom3_acid" => self.create_loom3_acid(args),
            "generate_acid_line" => self.generate_acid_line(args),
            "set_instrument_synth" => self.set_instrument_synth(args),
            "set_instrument_params" => self.set_instrument_params(args),
            "set_loom3_params" => self.set_loom3_params(args),
            "set_sid_patch" => self.set_sid_patch(args),
            "add_layer" => self.add_layer(args),
            "edit_layer" => self.edit_layer(args),
            "remove_layer" => self.remove_layer(args),
            "set_layer_type" => self.set_layer_type(args),
            "apply_motion_recipe" | "motion_recipe" => self.apply_motion_recipe(args),
            "import_sample" => self.import_sample(args),
            "set_master_fx" => self.set_master_fx(args),
            "export_wav" => self.export_wav(args),
            "export_mod" => self.export_mod(args),
            "export_stems" => self.export_stems(args),
            "export_midi" => self.export_midi(args),
            "set_instrument_envelope" => self.set_instrument_envelope(args),
            "clone_pattern" => self.clone_pattern(args),
            "transform_pattern" => self.transform_pattern(args),
            "batch_transform" => self.batch_transform(args),
            "edit_sample" => self.edit_sample(args),
            "slice_sample" => self.slice_sample(args),
            "render_to_sample" => self.render_to_sample(args),
            "remove_instruments" => self.remove_instruments(args),
            "arrange_song" => self.arrange_song(args),
            "edit_arrangement" => self.edit_arrangement(args),
            "set_groups" => self.set_groups(args),
            "apply_master_fx_preset" => self.apply_master_fx_preset(args),
            "set_mixer" => self.set_mixer_headless(args),
            "transport" => Err("transport requires --live GUI mode".into()),
            "undo" => self.undo(),
            "redo" => Err("redo requires --live GUI mode".into()),
            _ => Err(format!("unknown tool: {name}")),
        }
    }

    pub(crate) fn undo(&mut self) -> Result<Json, String> {
        let Some((label, prev)) = self.undo_stack.pop() else {
            return Err("undo stack is empty".into());
        };
        self.module = prev;
        self.sync_mix_from_module();
        Ok(Json::obj(vec![
            ("undone", Json::str(label)),
            ("undo_depth", Json::int(self.undo_stack.len() as i64)),
        ]))
    }
}

/// Parse a pitch root name (`"C"`, `"C#"`, `"Db"`, ..., `"B"`) into `0..=11`.
/// Parse a pitch root name (`"C"`, `"C#"`, `"Db"`, ..., `"B"`) into `0..=11`.
pub fn parse_root_pc(s: &str) -> Option<u8> {
    match s.trim().to_ascii_uppercase().as_str() {
        "C" => Some(0),
        "C#" | "DB" => Some(1),
        "D" => Some(2),
        "D#" | "EB" => Some(3),
        "E" => Some(4),
        "F" => Some(5),
        "F#" | "GB" => Some(6),
        "G" => Some(7),
        "G#" | "AB" => Some(8),
        "A" => Some(9),
        "A#" | "BB" => Some(10),
        "B" => Some(11),
        _ => None,
    }
}

/// Parse a human-readable note name (`"C-4"`, `"C4"`, `"F#3"`, `"Bb2"`, `"OFF"`, `"..."`)
/// into an XM note byte (`0` = empty, `1..=96` = C-0..B-7, `97` = note off).
pub fn parse_note_name(s: &str) -> Option<u8> {
    let t = s.trim().to_ascii_uppercase();
    if t.is_empty() || t == "..." || t == "---" {
        return Some(0);
    }
    if t == "OFF" || t == "===" || t == "KEYOFF" {
        return Some(NOTE_OFF);
    }
    let mut chars = t.chars();
    let letter = chars.next()?;
    let base: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (acc, oct_str) = if let Some(r) = rest.strip_prefix('#') {
        (1, r)
    } else if let Some(r) = rest.strip_prefix('B') {
        (-1, r)
    } else {
        (0, rest.as_str())
    };
    let oct_str = oct_str.trim_start_matches('-');
    let oct: i32 = oct_str.parse().ok()?;
    let note = 1 + oct * 12 + base + acc;
    if (1..=96).contains(&note) {
        Some(note as u8)
    } else {
        None
    }
}

pub use crate::agent_tool_schemas::{is_read_only_tool, is_stateless_tool, tool_definitions};

#[cfg(test)]
mod tests;
