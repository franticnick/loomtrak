//! Shared music-semantic JSON tool layer for AI agents and MCP servers.
//!
//! Designed around readable musical concepts (`"C-3"`, `"F#4"`, `"OFF"`, scale
//! names, synth preset names, Arranger slots, Master FX knobs) rather than raw XM
//! bytes. Every mutating tool pushes a labeled undo snapshot so changes are
//! always safely reversible.

use std::path::PathBuf;

use crate::engine::{Engine, MixSnapshot};
use crate::grid;
use crate::json::Json;
use crate::model::{
    effect_to_char, note_to_string, CustomScale, Instrument, LaneRef, Module, Pattern,
    JAM_ROOT_NAMES, JAM_SCALES, MAX_CHANNELS, MAX_CUSTOM_SCALES, MAX_INSTRUMENTS, MAX_PATTERNS,
    MAX_ROWS, MAX_SAMPLES_PER_INSTRUMENT, NOTE_OFF,
};
use crate::project::write_project;
use crate::synth::{generate_sound, preset_count, preset_info, preset_params};
use crate::ui::visualizer::fft_in_place;
use crate::wav::WavStreamWriter;
use crate::{load_module, save_module};

const MAX_UNDO: usize = 32;

/// Stateful headless editing session backing MCP and AI Assist tool loops.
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
            "list_instruments" => Ok(self.list_instruments(args)),
            "get_instrument" => self.get_instrument(args),
            "list_presets" => Ok(self.list_presets(args)),
            "list_effects" => Ok(self.list_effects(args)),
            "get_pattern" => self.get_pattern(args),
            "get_grid" => self.get_grid(args),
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
            "set_matrix_slot" => self.set_matrix_slot(args),
            "set_matrix_orders" => self.set_matrix_orders(args),
            "delete_matrix_slot" => self.delete_matrix_slot(args),
            "create_grid_kit" => self.create_grid_kit(args),
            "generate_drums" => self.generate_drums(args),
            "create_loom3_acid" => self.create_loom3_acid(args),
            "generate_acid_line" => self.generate_acid_line(args),
            "set_instrument_synth" => self.set_instrument_synth(args),
            "set_instrument_params" => self.set_instrument_params(args),
            "set_loom3_params" => self.set_loom3_params(args),
            "set_sid_patch" => self.set_sid_patch(args),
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

    fn get_song_summary(&self) -> Json {
        let m = &self.module;
        let grids: Vec<Json> = m
            .grids
            .iter()
            .enumerate()
            .map(|(i, g)| {
                Json::obj(vec![
                    ("index", Json::int(i as i64)),
                    ("name", Json::str(&g.name)),
                    ("base_channel", Json::int(g.base_channel as i64)),
                    ("columns", Json::int(g.columns.len() as i64)),
                    ("is_acid", Json::Bool(grid::grid_is_acid(m, g))),
                ])
            })
            .collect();
        let used_instruments = m
            .instruments
            .iter()
            .filter(|ins| ins.has_samples() || ins.sid.is_some())
            .count();
        Json::obj(vec![
            ("name", Json::str(&m.name)),
            (
                "path",
                m.path
                    .as_ref()
                    .map(|p| Json::str(p.to_string_lossy().to_string()))
                    .unwrap_or(Json::Null),
            ),
            ("bpm", Json::int(m.bpm as i64)),
            ("speed", Json::int(m.speed as i64)),
            ("channels", Json::int(m.channels as i64)),
            ("patterns", Json::int(m.patterns.len() as i64)),
            ("orders", Json::int(m.orders.len() as i64)),
            ("linear", Json::Bool(m.linear())),
            ("modified", Json::Bool(m.modified)),
            ("undo_depth", Json::int(self.undo_stack.len() as i64)),
            (
                "scale",
                Json::obj(vec![
                    (
                        "root",
                        Json::str(JAM_ROOT_NAMES[m.scale_root_pc() as usize]),
                    ),
                    ("root_pc", Json::int(m.scale_root_pc() as i64)),
                    ("index", Json::int(m.scale_idx() as i64)),
                    ("name", Json::str(m.scale_name())),
                    ("lock", Json::Bool(m.scale_lock)),
                    ("custom_count", Json::int(m.custom_scales.len() as i64)),
                ]),
            ),
            ("used_instruments", Json::int(used_instruments as i64)),
            ("grids", Json::Array(grids)),
            ("master_fx_enabled", Json::Bool(m.master_fx.enabled)),
        ])
    }

    fn list_scales(&self) -> Json {
        let mut out = Vec::with_capacity(self.module.scale_count());
        for i in 0..self.module.scale_count() {
            let intervals: Vec<Json> = self
                .module
                .scale_intervals_at(i)
                .into_iter()
                .map(|s| Json::int(s as i64))
                .collect();
            out.push(Json::obj(vec![
                ("index", Json::int(i as i64)),
                ("name", Json::str(self.module.scale_name_at(i))),
                ("custom", Json::Bool(self.module.is_custom_scale(i))),
                ("intervals", Json::Array(intervals)),
            ]));
        }
        Json::Array(out)
    }

    fn list_instruments(&self, args: &Json) -> Json {
        let only_used = args
            .get("only_used")
            .and_then(Json::as_bool)
            .unwrap_or(true);
        let mut out = Vec::new();
        for (i, ins) in self.module.instruments.iter().enumerate() {
            let used = ins.has_samples() || ins.sid.is_some() || !ins.name.trim().is_empty();
            if only_used && !used {
                continue;
            }
            let stereo = ins.samples.iter().any(|s| s.is_stereo());
            let frames: usize = ins.samples.iter().map(|s| s.frames()).sum();
            out.push(Json::obj(vec![
                ("slot", Json::int((i + 1) as i64)),
                ("name", Json::str(&ins.name)),
                ("samples", Json::int(ins.samples.len() as i64)),
                ("layers", Json::int(ins.samples.len() as i64)),
                ("stereo", Json::Bool(stereo)),
                ("frames", Json::int(frames as i64)),
                ("has_sid", Json::Bool(ins.sid.is_some())),
                (
                    "has_acid",
                    Json::Bool(grid::is_acid_instrument(&self.module, (i + 1) as u8)),
                ),
            ]));
        }
        Json::Array(out)
    }

    fn list_presets(&self, args: &Json) -> Json {
        let filter = args
            .get("query")
            .and_then(Json::as_str)
            .map(|s| s.to_ascii_lowercase());
        let role_filter = args
            .get("role")
            .and_then(Json::as_str)
            .map(|s| s.to_ascii_lowercase());
        let model_filter = args
            .get("model")
            .and_then(Json::as_str)
            .map(|s| s.to_ascii_lowercase());
        let looped_filter = args.get("looped").and_then(Json::as_bool);
        let needs_off_filter = args.get("needs_off").and_then(Json::as_bool);
        let mut out = Vec::new();
        for i in 0..preset_count() {
            let meta = crate::agent_tools_music::preset_meta(i);
            if let Some(q) = filter.as_deref() {
                let hay = format!(
                    "{} {} {} {} {} {}",
                    meta.name,
                    meta.model,
                    meta.role,
                    meta.tags.join(" "),
                    meta.character,
                    meta.description
                )
                .to_ascii_lowercase();
                if !hay.contains(q) {
                    continue;
                }
            }
            if let Some(r) = role_filter.as_deref() {
                if !meta.role.eq_ignore_ascii_case(r) {
                    continue;
                }
            }
            if let Some(m) = model_filter.as_deref() {
                if !meta.model.to_ascii_lowercase().contains(m) {
                    continue;
                }
            }
            if let Some(l) = looped_filter {
                if meta.looped != l {
                    continue;
                }
            }
            if let Some(n) = needs_off_filter {
                if meta.needs_off != n {
                    continue;
                }
            }
            out.push(crate::agent_tools_music::preset_meta_json(i));
        }
        Json::Array(out)
    }

    fn list_effects(&self, args: &Json) -> Json {
        let code_filter = args
            .get("code")
            .and_then(Json::as_str)
            .map(|s| s.trim().to_ascii_uppercase());
        let cat_filter = args
            .get("category")
            .and_then(Json::as_str)
            .map(|s| s.trim().to_ascii_lowercase());
        let items: Vec<Json> = crate::ui::fx_assist::defs()
            .iter()
            .filter(|d| {
                if let Some(ref c) = code_filter {
                    if !d.code.eq_ignore_ascii_case(c) {
                        return false;
                    }
                }
                if let Some(ref cat) = cat_filter {
                    if !d.category.to_ascii_lowercase().contains(cat) {
                        return false;
                    }
                }
                true
            })
            .map(|d| {
                let mut fields = vec![
                    ("code", Json::str(d.code)),
                    ("name", Json::str(d.name)),
                    ("category", Json::str(d.category)),
                    ("desc", Json::str(d.desc)),
                    (
                        "default_param_hex",
                        Json::str(format!("{:02X}", d.default_param)),
                    ),
                ];
                if let Some(hi) = d.fixed_hi {
                    fields.push(("fixed_hi_hex", Json::str(format!("{hi:X}"))));
                }
                Json::obj(fields)
            })
            .collect();
        Json::Array(items)
    }

    fn get_pattern(&self, args: &Json) -> Result<Json, String> {
        let pat_idx = args
            .get("pattern")
            .and_then(Json::as_usize)
            .unwrap_or_else(|| self.module.pattern_for_order(0));
        let Some(pat) = self.module.pattern_at(pat_idx) else {
            return Err(format!("pattern {pat_idx} not found"));
        };
        let row_start = args.get("row_start").and_then(Json::as_usize).unwrap_or(0);
        let row_end = args
            .get("row_end")
            .and_then(Json::as_usize)
            .unwrap_or(pat.rows)
            .min(pat.rows);
        let ch_filter: Option<Vec<usize>> =
            args.get("channels").and_then(Json::as_array).map(|arr| {
                arr.iter()
                    .filter_map(Json::as_usize)
                    .filter(|&c| c < self.module.channels)
                    .collect()
            });
        let mut events = Vec::new();
        for r in row_start..row_end {
            for ch in 0..self.module.channels {
                if let Some(f) = ch_filter.as_ref() {
                    if !f.contains(&ch) {
                        continue;
                    }
                }
                let cell = pat.get(r, ch, self.module.channels);
                if cell.is_empty() {
                    continue;
                }
                let mut fields = vec![("row", Json::int(r as i64)), ("ch", Json::int(ch as i64))];
                if cell.note != 0 {
                    fields.push(("note", Json::str(note_to_string(cell.note))));
                }
                if cell.instrument != 0 {
                    fields.push(("ins", Json::int(cell.instrument as i64)));
                }
                if cell.volume != 0 {
                    if (0x10..=0x50).contains(&cell.volume) {
                        fields.push(("vol", Json::int((cell.volume - 0x10) as i64)));
                    } else {
                        let label = cell.volume_label();
                        fields.push(("vol_cmd", Json::str(format!("{}{}", label[0], label[1]))));
                        fields.push(("vol_raw", Json::int(cell.volume as i64)));
                    }
                }
                if cell.effect != 0 || cell.param != 0 {
                    fields.push(("fx", Json::str(effect_to_char(cell.effect).to_string())));
                    fields.push(("param", Json::int(cell.param as i64)));
                }
                events.push(Json::obj(fields));
            }
        }
        Ok(Json::obj(vec![
            ("pattern", Json::int(pat_idx as i64)),
            ("rows", Json::int(pat.rows as i64)),
            ("channels", Json::int(self.module.channels as i64)),
            ("events", Json::Array(events)),
        ]))
    }

    fn get_matrix_orders(&self) -> Json {
        let mut slots = Vec::with_capacity(self.module.orders.len());
        for slot in 0..self.module.orders.len() {
            let primary = self.module.pattern_for_order(slot);
            let mut overrides = Vec::new();
            for ch in 0..self.module.channels {
                match self.module.lane_ref(slot, ch) {
                    LaneRef::Primary => {}
                    LaneRef::Off => overrides.push(Json::obj(vec![
                        ("ch", Json::int(ch as i64)),
                        ("ref", Json::str("off")),
                    ])),
                    LaneRef::Pattern(p) => overrides.push(Json::obj(vec![
                        ("ch", Json::int(ch as i64)),
                        ("ref", Json::int(p as i64)),
                    ])),
                }
            }
            slots.push(Json::obj(vec![
                ("slot", Json::int(slot as i64)),
                ("primary", Json::int(primary as i64)),
                ("overrides", Json::Array(overrides)),
            ]));
        }
        Json::Array(slots)
    }

    pub(crate) fn get_master_fx(&self) -> Json {
        let fx = &self.module.master_fx;
        Json::obj(vec![
            ("enabled", Json::Bool(fx.enabled)),
            ("drive_on", Json::Bool(fx.drive_on)),
            ("drive", Json::int(fx.drive as i64)),
            ("bits", Json::int(fx.bits as i64)),
            ("crush", Json::int(fx.crush as i64)),
            ("drive_tone", Json::int(fx.drive_tone as i64)),
            ("delay_on", Json::Bool(fx.delay_on)),
            ("delay_sync", Json::Bool(fx.delay_sync)),
            ("delay_div", Json::int(fx.delay_div as i64)),
            ("delay_ms", Json::int(fx.delay_ms as i64)),
            ("delay_fb", Json::int(fx.delay_fb as i64)),
            ("delay_tone", Json::int(fx.delay_tone as i64)),
            ("delay_mix", Json::int(fx.delay_mix as i64)),
            ("reverb_on", Json::Bool(fx.reverb_on)),
            ("reverb_size", Json::int(fx.reverb_size as i64)),
            ("reverb_damp", Json::int(fx.reverb_damp as i64)),
            ("reverb_predelay", Json::int(fx.reverb_predelay as i64)),
            ("reverb_mix", Json::int(fx.reverb_mix as i64)),
        ])
    }

    fn analyze_audio(&self, args: &Json) -> Result<Json, String> {
        let rate = args
            .get("rate")
            .and_then(Json::as_u64)
            .unwrap_or(44_100)
            .clamp(8_000, 96_000) as u32;
        let seconds = args
            .get("seconds")
            .and_then(Json::as_f64)
            .unwrap_or(8.0)
            .clamp(0.5, 30.0);
        let start_order = args
            .get("start_order")
            .and_then(Json::as_usize)
            .unwrap_or(0)
            .min(self.module.orders.len().saturating_sub(1));
        let max_frames = (seconds * rate as f64) as usize;
        let ch_count = self.module.channels.min(MAX_CHANNELS);

        // Single offline render pass capturing overall stereo stats + per-channel VU.
        let mut eng = Engine::new(self.module.clone(), rate);
        eng.apply_mix_snapshot(&self.mix);
        eng.set_limiter_enabled(self.limiter_enabled);
        let ceiling = 10.0f32.powf((self.limiter_ceiling_db / 20.0) as f32);
        eng.set_limiter_ceiling(ceiling);
        eng.stop_at_end = true;
        eng.play_song(start_order, 0);

        let mut interleaved: Vec<f32> = Vec::with_capacity(max_frames.min(rate as usize * 30) * 2);
        let mut buf = [0.0f32; 2 * 1024];
        let mut ch_peak = vec![0.0f64; ch_count];
        let mut ch_sum_sq = vec![0.0f64; ch_count];
        let mut blocks = 0usize;

        while eng.playing && interleaved.len() / 2 < max_frames {
            eng.render(&mut buf);
            let remaining = max_frames - interleaved.len() / 2;
            let take = remaining.min(1024) * 2;
            interleaved.extend_from_slice(&buf[..take]);
            for ch in 0..ch_count {
                let v = (eng.vu_l[ch].max(eng.vu_r[ch])) as f64;
                if v > ch_peak[ch] {
                    ch_peak[ch] = v;
                }
                ch_sum_sq[ch] += v * v;
            }
            blocks += 1;
        }

        let frames = interleaved.len() / 2;
        let mut peak = 0.0f64;
        let mut sum_sq = 0.0f64;
        let mut sum_sq_l = 0.0f64;
        let mut sum_sq_r = 0.0f64;
        let mut sum_lr = 0.0f64;
        let mut sum_mid_sq = 0.0f64;
        let mut sum_side_sq = 0.0f64;
        let mut sum = 0.0f64;
        let mut clips = 0usize;
        let mut mono = Vec::with_capacity(frames);

        for pair in interleaved.chunks_exact(2) {
            let l = pair[0] as f64;
            let r = pair[1] as f64;
            let al = l.abs();
            let ar = r.abs();
            if al > peak {
                peak = al;
            }
            if ar > peak {
                peak = ar;
            }
            if al >= 0.999 {
                clips += 1;
            }
            if ar >= 0.999 {
                clips += 1;
            }
            sum_sq_l += l * l;
            sum_sq_r += r * r;
            sum_lr += l * r;
            sum_sq += l * l + r * r;
            sum += l + r;
            let mid = (l + r) * 0.5;
            let side = (l - r) * 0.5;
            sum_mid_sq += mid * mid;
            sum_side_sq += side * side;
            mono.push(mid as f32);
        }

        let n_frames = frames.max(1) as f64;
        let count = interleaved.len().max(1) as f64;
        let rms = (sum_sq / count).sqrt();
        let rms_l = (sum_sq_l / n_frames).sqrt();
        let rms_r = (sum_sq_r / n_frames).sqrt();
        let mid_rms = (sum_mid_sq / n_frames).sqrt();
        let side_rms = (sum_side_sq / n_frames).sqrt();
        let dc = sum / count;
        let to_db = |lin: f64| {
            if lin > 1e-9 {
                20.0 * lin.log10()
            } else {
                -120.0
            }
        };
        let round1 = |v: f64| (v * 10.0).round() / 10.0;
        let round2 = |v: f64| (v * 100.0).round() / 100.0;
        let peak_db = to_db(peak);
        let rms_db = to_db(rms);
        let crest_db = (peak_db - rms_db).max(0.0);
        let lr_balance_db = if rms_l > 1e-9 || rms_r > 1e-9 {
            (to_db(rms_r) - to_db(rms_l)).clamp(-60.0, 60.0)
        } else {
            0.0
        };
        let stereo_corr = if sum_sq_l > 1e-12 && sum_sq_r > 1e-12 {
            (sum_lr / (sum_sq_l * sum_sq_r).sqrt()).clamp(-1.0, 1.0)
        } else {
            1.0
        };
        let stereo_width = if mid_rms + side_rms > 1e-9 {
            (side_rms / (mid_rms + side_rms)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // 6-band Hann-windowed averaged power spectrum (reuses visualizer FFT).
        const FFT_N: usize = 2048;
        const HOP: usize = 1024;
        const BANDS: [(&str, f64, f64); 6] = [
            ("sub", 20.0, 60.0),
            ("bass", 60.0, 250.0),
            ("low_mid", 250.0, 500.0),
            ("mid", 500.0, 2_000.0),
            ("high_mid", 2_000.0, 6_000.0),
            ("air", 6_000.0, 20_000.0),
        ];
        let mut band_energy = [0.0f64; 6];
        let mut weighted_freq = 0.0f64;
        let mut total_spec_energy = 0.0f64;
        let mut windows = 0usize;

        if mono.len() >= 128 {
            let mut twiddle = Vec::with_capacity(FFT_N / 2);
            for k in 0..FFT_N / 2 {
                let ang = -2.0 * std::f32::consts::PI * k as f32 / FFT_N as f32;
                twiddle.push((ang.cos(), ang.sin()));
            }
            let hann: Vec<f32> = (0..FFT_N)
                .map(|i| 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / FFT_N as f32).cos()))
                .collect();
            let mut re = vec![0.0f32; FFT_N];
            let mut im = vec![0.0f32; FFT_N];
            let bin_hz = rate as f64 / FFT_N as f64;
            // Coherent gain compensation for Hann window (~0.5) so a 0 dBFS sine sits near 0 dB.
            let norm = 2.0 / (FFT_N as f64 * 0.5);

            let mut offset = 0usize;
            while offset < mono.len() {
                let avail = (mono.len() - offset).min(FFT_N);
                for i in 0..FFT_N {
                    re[i] = if i < avail {
                        mono[offset + i] * hann[i]
                    } else {
                        0.0
                    };
                    im[i] = 0.0;
                }
                fft_in_place(&mut re, &mut im, &twiddle);
                for k in 1..FFT_N / 2 {
                    let freq = k as f64 * bin_hz;
                    let mag = ((re[k] as f64).hypot(im[k] as f64)) * norm;
                    let pwr = mag * mag;
                    if (20.0..=20_000.0).contains(&freq) {
                        total_spec_energy += pwr;
                        weighted_freq += freq * pwr;
                        for (b_idx, &(_, lo, hi)) in BANDS.iter().enumerate() {
                            if freq >= lo && freq < hi {
                                band_energy[b_idx] += pwr;
                                break;
                            }
                        }
                    }
                }
                windows += 1;
                if offset + FFT_N >= mono.len() {
                    break;
                }
                offset += HOP;
            }
        }

        let win_div = windows.max(1) as f64;
        let mut dominant_idx = 0usize;
        let mut dominant_val = -1.0f64;
        let mut bands_db = Vec::with_capacity(BANDS.len());
        let mut bands_pct = Vec::with_capacity(BANDS.len());
        for (i, &(name, _, _)) in BANDS.iter().enumerate() {
            let e = band_energy[i];
            if e > dominant_val {
                dominant_val = e;
                dominant_idx = i;
            }
            let db = if e > 1e-18 {
                10.0 * (e / win_div).log10()
            } else {
                -120.0
            };
            let pct = if total_spec_energy > 1e-18 {
                e / total_spec_energy * 100.0
            } else {
                0.0
            };
            bands_db.push((name, Json::Number(round1(db))));
            bands_pct.push((name, Json::Number(round1(pct))));
        }
        let dominant_band = if total_spec_energy > 1e-18 {
            BANDS[dominant_idx].0
        } else {
            "silent"
        };
        let centroid_hz = if total_spec_energy > 1e-18 {
            weighted_freq / total_spec_energy
        } else {
            0.0
        };

        let mut ch_json = Vec::new();
        let blk_div = blocks.max(1) as f64;
        for ch in 0..ch_count {
            let pk = ch_peak[ch];
            let r_ch = (ch_sum_sq[ch] / blk_div).sqrt();
            let pk_db = to_db(pk);
            if ch_count <= 8 || pk_db > -90.0 {
                ch_json.push(Json::obj(vec![
                    ("ch", Json::int(ch as i64)),
                    ("peak_db", Json::Number(round1(pk_db))),
                    ("rms_db", Json::Number(round1(to_db(r_ch)))),
                    ("active", Json::Bool(pk_db > -90.0)),
                ]));
            }
        }

        Ok(Json::obj(vec![
            ("rate", Json::int(rate as i64)),
            (
                "duration_s",
                Json::Number(round2(frames as f64 / rate as f64)),
            ),
            ("peak_db", Json::Number(round2(peak_db))),
            ("rms_db", Json::Number(round2(rms_db))),
            ("crest_factor_db", Json::Number(round2(crest_db))),
            (
                "dc_offset",
                Json::Number((dc * 10_000.0).round() / 10_000.0),
            ),
            ("clip_samples", Json::int(clips as i64)),
            ("lr_balance_db", Json::Number(round2(lr_balance_db))),
            ("stereo_correlation", Json::Number(round2(stereo_corr))),
            ("stereo_width", Json::Number(round2(stereo_width))),
            ("dominant_band", Json::str(dominant_band)),
            ("spectral_centroid_hz", Json::Number(round1(centroid_hz))),
            ("bands_db", Json::obj(bands_db)),
            ("bands_pct", Json::obj(bands_pct)),
            ("channels", Json::Array(ch_json)),
        ]))
    }

    fn new_song(&mut self, args: &Json) -> Result<Json, String> {
        let channels = args
            .get("channels")
            .and_then(Json::as_usize)
            .unwrap_or(4)
            .clamp(2, MAX_CHANNELS);
        self.push_undo("AI: new song");
        let mut m = Module::new(channels);
        if let Some(name) = args.get("name").and_then(Json::as_str) {
            m.name = name.chars().take(20).collect();
        }
        if let Some(bpm) = args.get("bpm").and_then(Json::as_u64) {
            m.bpm = (bpm as u16).clamp(32, 255);
        }
        if let Some(speed) = args.get("speed").and_then(Json::as_u64) {
            m.speed = (speed as u16).clamp(1, 31);
        }
        self.module = m;
        self.sync_mix_from_module();
        Ok(self.get_song_summary())
    }

    fn load_song(&mut self, args: &Json) -> Result<Json, String> {
        let path_str = args
            .get("path")
            .and_then(Json::as_str)
            .ok_or("missing 'path'")?;
        let path = PathBuf::from(path_str);
        let m = load_module(&path).map_err(|e| e.to_string())?;
        self.push_undo("AI: load song");
        self.module = m;
        self.sync_mix_from_module();
        Ok(self.get_song_summary())
    }

    fn save_song(&mut self, args: &Json) -> Result<Json, String> {
        let path = match args.get("path").and_then(Json::as_str) {
            Some(p) => PathBuf::from(p),
            None => self
                .module
                .path
                .clone()
                .ok_or("no current path; pass 'path'")?,
        };
        let is_project = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("loomtrak"));
        if is_project {
            write_project(&path, &self.module).map_err(|e| e.to_string())?;
        } else {
            save_module(&path, &self.module).map_err(|e| e.to_string())?;
        }
        self.module.path = Some(path.clone());
        self.module.modified = false;
        Ok(Json::obj(vec![
            ("saved", Json::str(path.to_string_lossy().to_string())),
            (
                "format",
                Json::str(if is_project { "loomtrak" } else { "xm" }),
            ),
        ]))
    }

    fn set_song_meta(&mut self, args: &Json) -> Result<Json, String> {
        // Validate every field before touching the module or undo stack so an
        // invalid scale/root never leaves a partially resized song behind.
        let name = args
            .get("name")
            .and_then(Json::as_str)
            .map(|s| s.chars().take(20).collect::<String>());
        let bpm = args
            .get("bpm")
            .and_then(Json::as_u64)
            .map(|v| (v as u16).clamp(32, 255));
        let speed = args
            .get("speed")
            .and_then(Json::as_u64)
            .map(|v| (v as u16).clamp(1, 31));
        let restart_pos = args
            .get("restart_pos")
            .and_then(Json::as_u64)
            .map(|rp| (rp as usize).min(self.module.orders.len().saturating_sub(1)) as u16);
        let linear = args.get("linear").and_then(Json::as_bool);
        let channels = args.get("channels").and_then(Json::as_usize);
        let mut root = self.module.scale_root_pc();
        let mut scale = self.module.scale_idx();
        let mut lock = self.module.scale_lock;
        let mut scale_touched = false;
        if let Some(r_val) = args.get("scale_root") {
            if let Some(s) = r_val.as_str() {
                root = parse_root_pc(s).ok_or_else(|| format!("unknown scale root '{s}'"))?;
                scale_touched = true;
            } else if let Some(n) = r_val.as_u64() {
                root = (n % 12) as u8;
                scale_touched = true;
            } else {
                return Err("'scale_root' must be a note name or 0..11 pitch class".into());
            }
        }
        if let Some(s_val) = args.get("scale") {
            if let Some(name) = s_val.as_str() {
                let found = (0..self.module.scale_count())
                    .find(|&i| self.module.scale_name_at(i).eq_ignore_ascii_case(name))
                    .ok_or_else(|| format!("unknown scale '{name}'"))?;
                scale = found;
                scale_touched = true;
            } else if let Some(idx) = s_val.as_usize() {
                if idx >= self.module.scale_count() {
                    return Err(format!("scale index {idx} out of range"));
                }
                scale = idx;
                scale_touched = true;
            } else {
                return Err("'scale' must be a scale name or index".into());
            }
        }
        if let Some(l) = args.get("scale_lock").and_then(Json::as_bool) {
            lock = l;
            scale_touched = true;
        }
        self.push_undo("AI: set song metadata");
        if let Some(name) = name {
            self.module.name = name;
        }
        if let Some(bpm) = bpm {
            self.module.bpm = bpm;
        }
        if let Some(speed) = speed {
            self.module.speed = speed;
        }
        if let Some(rp) = restart_pos {
            self.module.restart_pos = rp;
        }
        if let Some(linear) = linear {
            self.module.set_linear(linear);
        }
        if let Some(ch) = channels {
            let new_ch = ch.clamp(2, MAX_CHANNELS);
            let old_ch = self.module.channels;
            if new_ch != old_ch {
                for pat in &mut self.module.patterns {
                    pat.resize_channels(new_ch, old_ch);
                }
                self.module.channels = new_ch;
                if let Some(arr) = self.module.arranger.as_mut() {
                    for row in &mut arr.slots {
                        row.resize(new_ch, LaneRef::Primary);
                    }
                }
                self.module.sanitize();
            }
        }
        if scale_touched {
            self.module.set_song_scale(root, scale, lock);
        }
        self.module.modified = true;
        Ok(self.get_song_summary())
    }

    fn add_custom_scale(&mut self, args: &Json) -> Result<Json, String> {
        if self.module.custom_scales.len() >= MAX_CUSTOM_SCALES {
            return Err(format!(
                "limit of {MAX_CUSTOM_SCALES} custom scales reached"
            ));
        }
        let name = args
            .get("name")
            .and_then(Json::as_str)
            .ok_or("missing 'name'")?;
        let arr = args
            .get("intervals")
            .and_then(Json::as_array)
            .ok_or("missing 'intervals' array")?;
        let intervals: Vec<i32> = arr
            .iter()
            .filter_map(Json::as_i64)
            .map(|n| n as i32)
            .collect();
        if intervals.is_empty() {
            return Err("'intervals' must not be empty".into());
        }
        self.push_undo("AI: add custom scale");
        let cs = CustomScale::from_intervals(name, &intervals);
        let idx = JAM_SCALES.len() + self.module.custom_scales.len();
        self.module.custom_scales.push(cs.clone());
        if args.get("apply").and_then(Json::as_bool).unwrap_or(true) {
            let root = self.module.scale_root_pc();
            self.module.set_song_scale(root, idx, true);
        }
        self.module.modified = true;
        let note_count = cs.note_count() as i64;
        Ok(Json::obj(vec![
            ("index", Json::int(idx as i64)),
            ("name", Json::str(cs.name)),
            ("note_count", Json::int(note_count)),
        ]))
    }

    fn create_pattern(&mut self, args: &Json) -> Result<Json, String> {
        if self.module.patterns.len() >= MAX_PATTERNS {
            return Err(format!("pattern limit ({MAX_PATTERNS}) reached"));
        }
        let rows = args
            .get("rows")
            .and_then(Json::as_usize)
            .unwrap_or(64)
            .clamp(1, MAX_ROWS);
        self.push_undo("AI: create pattern");
        let idx = self.module.patterns.len();
        self.module
            .patterns
            .push(Pattern::new(rows, self.module.channels));
        if args
            .get("add_to_order")
            .and_then(Json::as_bool)
            .unwrap_or(true)
        {
            self.module.orders.push(idx as u16);
        }
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("pattern", Json::int(idx as i64)),
            ("rows", Json::int(rows as i64)),
        ]))
    }

    fn set_matrix_slot(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args
            .get("slot")
            .and_then(Json::as_usize)
            .ok_or("missing 'slot'")?;
        if slot >= crate::model::MAX_ORDERS {
            return Err(format!(
                "slot {slot} out of range (max {})",
                crate::model::MAX_ORDERS - 1
            ));
        }
        let primary_opt = if let Some(v) = args.get("primary_pattern") {
            let p = v
                .as_usize()
                .ok_or("'primary_pattern' must be a non-negative integer")?;
            if p >= self.module.patterns.len() {
                return Err(format!("pattern {p} out of range"));
            }
            Some(p as u16)
        } else {
            None
        };
        let mut parsed_lanes: Vec<(usize, LaneRef)> = Vec::new();
        if let Some(lanes) = args.get("lanes").and_then(Json::as_array) {
            for item in lanes {
                let Some(ch) = item.get("ch").and_then(Json::as_usize) else {
                    continue;
                };
                if ch >= self.module.channels {
                    continue;
                }
                if let Some(r) = item.get("ref") {
                    let lane_ref = if let Some(s) = r.as_str() {
                        match s.to_ascii_lowercase().as_str() {
                            "primary" => LaneRef::Primary,
                            "off" => LaneRef::Off,
                            _ => return Err(format!("invalid lane ref '{s}'")),
                        }
                    } else if let Some(p) = r.as_usize() {
                        if p >= self.module.patterns.len() {
                            return Err(format!("pattern {p} out of range"));
                        }
                        LaneRef::Pattern(p as u16)
                    } else {
                        continue;
                    };
                    parsed_lanes.push((ch, lane_ref));
                }
            }
        }
        self.push_undo("AI: edit matrix slot");
        if slot >= self.module.orders.len() {
            let fill = self.module.orders.last().copied().unwrap_or(0);
            self.module.orders.resize(slot + 1, fill);
            self.module.arranger_sync();
        }
        if let Some(p) = primary_opt {
            self.module.orders[slot] = p;
        }
        for (ch, lane_ref) in parsed_lanes {
            self.module.set_lane_ref(slot, ch, lane_ref);
        }
        self.module.sanitize_arranger();
        self.module.modified = true;
        Ok(self.get_matrix_orders())
    }

    fn set_matrix_orders(&mut self, args: &Json) -> Result<Json, String> {
        let arr = args
            .get("orders")
            .and_then(Json::as_array)
            .ok_or("missing 'orders' array")?;
        if arr.is_empty() {
            return Err("'orders' must contain at least 1 pattern index".into());
        }
        if arr.len() > crate::model::MAX_ORDERS {
            return Err(format!(
                "'orders' exceeds maximum length of {}",
                crate::model::MAX_ORDERS
            ));
        }
        let mut new_orders = Vec::with_capacity(arr.len());
        for (i, item) in arr.iter().enumerate() {
            let p = item
                .as_usize()
                .ok_or_else(|| format!("orders[{i}] must be a non-negative integer"))?;
            if p >= self.module.patterns.len() {
                return Err(format!("orders[{i}] pattern {p} out of range"));
            }
            new_orders.push(p as u16);
        }
        let clear_overrides = args
            .get("clear_overrides")
            .and_then(Json::as_bool)
            .unwrap_or(true);
        self.push_undo("AI: set matrix orders");
        self.module.orders = new_orders;
        if clear_overrides {
            self.module.arranger = None;
        } else {
            self.module.sanitize_arranger();
        }
        if self.module.restart_pos as usize >= self.module.orders.len() {
            self.module.restart_pos = 0;
        }
        self.module.modified = true;
        Ok(self.get_matrix_orders())
    }

    fn delete_matrix_slot(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args
            .get("slot")
            .and_then(Json::as_usize)
            .ok_or("missing 'slot'")?;
        if slot >= self.module.orders.len() {
            return Err(format!("slot {slot} out of range"));
        }
        if self.module.orders.len() <= 1 {
            return Err("cannot delete the last remaining matrix slot".into());
        }
        self.push_undo("AI: delete matrix slot");
        self.module.orders.remove(slot);
        self.module.arranger_remove_slot(slot);
        self.module.sanitize_arranger();
        if self.module.restart_pos as usize >= self.module.orders.len() {
            self.module.restart_pos = self.module.orders.len().saturating_sub(1) as u16;
        }
        self.module.modified = true;
        Ok(self.get_matrix_orders())
    }

    fn create_grid_kit(&mut self, args: &Json) -> Result<Json, String> {
        let kit_idx = if let Some(name) = args.get("kit").and_then(Json::as_str) {
            crate::drumsynth::KITS
                .iter()
                .position(|k| k.name.eq_ignore_ascii_case(name.trim()))
                .ok_or_else(|| {
                    format!("unknown drum kit '{name}' (use BOOM, PUNCH, LO-FI, ELECTRO or CRUNCH)")
                })?
        } else {
            args.get("kit_index")
                .and_then(Json::as_usize)
                .unwrap_or(0)
                .min(crate::drumsynth::KITS.len() - 1)
        };
        let base_ch = args.get("base_channel").and_then(Json::as_usize);
        let before = self.module.clone();
        let idx = grid::create_from_kit(&mut self.module, kit_idx, base_ch)?;
        self.push_undo_snapshot("AI: create GRID kit", before);
        let kit = &crate::drumsynth::KITS[kit_idx];
        let voices = crate::agent_tools_music::drum_kit_mapping(&self.module, idx)?;
        let base_channel = self.module.grids[idx].base_channel;
        let instrument_slots: Vec<Json> = self.module.grids[idx]
            .columns
            .iter()
            .map(|&s| Json::int(s as i64))
            .collect();
        Ok(Json::obj(vec![
            ("grid_index", Json::int(idx as i64)),
            ("kit", Json::str(kit.name)),
            ("kit_index", Json::int(kit_idx as i64)),
            ("blurb", Json::str(kit.blurb)),
            ("base_channel", Json::int(base_channel as i64)),
            ("channels", Json::int(self.module.channels as i64)),
            ("instrument_slots", Json::Array(instrument_slots)),
            ("voices", Json::Array(voices)),
        ]))
    }

    fn create_loom3_acid(&mut self, args: &Json) -> Result<Json, String> {
        let base_ch = args.get("base_channel").and_then(Json::as_usize);
        let gen = args.get("generate").and_then(Json::as_bool).unwrap_or(true);
        let seed = args.get("seed").and_then(Json::as_u64).unwrap_or(1) as u32;
        self.push_undo("AI: create LOOM3 ACID");
        let idx = grid::create_loom3_acid(&mut self.module, base_ch)?;
        if gen {
            let pat = self.module.pattern_for_order(0);
            let _ = grid::generate_acid_line(&mut self.module, idx, pat, 0, seed);
        }
        let mut ins_slot = None;
        if let Some(g) = self.module.grids.get(idx) {
            ins_slot = g.columns.first().copied().map(|s| s as i64);
        }
        Ok(Json::obj(vec![
            ("grid_index", Json::int(idx as i64)),
            (
                "instrument_slot",
                ins_slot.map(Json::int).unwrap_or(Json::Null),
            ),
            ("channels", Json::int(self.module.channels as i64)),
        ]))
    }

    fn generate_acid_line(&mut self, args: &Json) -> Result<Json, String> {
        let gi = args
            .get("grid_index")
            .and_then(Json::as_usize)
            .or_else(|| {
                self.module
                    .grids
                    .iter()
                    .position(|g| grid::grid_is_acid(&self.module, g))
            })
            .ok_or("no LOOM3 ACID grid found")?;
        let pat = args
            .get("pattern")
            .and_then(Json::as_usize)
            .unwrap_or_else(|| self.module.pattern_for_order(0));
        let page = args.get("page").and_then(Json::as_usize).unwrap_or(0);
        let seed = args.get("seed").and_then(Json::as_u64).unwrap_or(7) as u32;
        self.push_undo("AI: generate acid line");
        let changed = grid::generate_acid_line(&mut self.module, gi, pat, page, seed);
        Ok(Json::obj(vec![
            ("grid_index", Json::int(gi as i64)),
            ("pattern", Json::int(pat as i64)),
            ("changed_steps", Json::int(changed as i64)),
        ]))
    }

    fn set_instrument_synth(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args
            .get("slot")
            .and_then(Json::as_usize)
            .ok_or("missing 1-based 'slot'")?;
        if slot == 0 || slot > MAX_INSTRUMENTS {
            return Err(format!("slot must be 1..={MAX_INSTRUMENTS}"));
        }
        let preset_name = args
            .get("preset")
            .and_then(Json::as_str)
            .ok_or("missing 'preset' name")?;
        let pi = (0..preset_count())
            .find(|&i| preset_info(i).name.eq_ignore_ascii_case(preset_name))
            .ok_or_else(|| format!("unknown synth preset '{preset_name}'"))?;
        self.push_undo("AI: set instrument synth");
        let params = preset_params(pi);
        let info = preset_info(pi);
        let mut smp = generate_sound(&params, info.name);
        smp.generator = Some(Box::new(params));
        let mut ins = Instrument::default();
        ins.name = args
            .get("name")
            .and_then(Json::as_str)
            .unwrap_or(info.name)
            .chars()
            .take(22)
            .collect();
        ins.sample_map = [0; 96];
        ins.samples.push(smp);
        self.module.instruments[slot - 1] = ins;
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("slot", Json::int(slot as i64)),
            ("preset", Json::str(info.name)),
        ]))
    }

    fn get_instrument(&self, args: &Json) -> Result<Json, String> {
        let slot = args
            .get("slot")
            .and_then(Json::as_usize)
            .ok_or("missing 1-based 'slot'")?;
        if slot == 0 || slot > MAX_INSTRUMENTS {
            return Err(format!("slot must be 1..={MAX_INSTRUMENTS}"));
        }
        let ins = &self.module.instruments[slot - 1];
        let mut fields = vec![
            ("slot", Json::int(slot as i64)),
            ("name", Json::str(&ins.name)),
            ("fadeout", Json::int(ins.fadeout as i64)),
            ("sample_count", Json::int(ins.samples.len() as i64)),
            ("vol_env_enabled", Json::Bool(ins.vol_env.enabled())),
            ("pan_env_enabled", Json::Bool(ins.pan_env.enabled())),
        ];
        if let Some(smp) = ins.samples.first() {
            fields.push(("volume", Json::int(smp.volume as i64)));
            fields.push(("panning", Json::int(smp.panning as i64)));
            fields.push(("finetune", Json::int(smp.finetune as i64)));
            fields.push(("relative_note", Json::int(smp.rel_note as i64)));
            fields.push(("frames", Json::int(smp.frames() as i64)));
            fields.push(("channels", Json::int(smp.channels() as i64)));
            if let Some(gen) = smp.generator.as_deref() {
                fields.push(("model", Json::str(format!("{:?}", gen.model))));
                if gen.model == crate::synth::SoundModel::Acid {
                    let a = &gen.acid;
                    fields.push((
                        "loom3",
                        Json::obj(vec![
                            (
                                "waveform",
                                Json::str(if a.waveform == 0 { "saw" } else { "square" }),
                            ),
                            ("tuning", Json::int(a.tuning as i64)),
                            ("cutoff", Json::int(a.cutoff as i64)),
                            ("resonance", Json::int(a.resonance as i64)),
                            ("env_mod", Json::int(a.env_mod as i64)),
                            ("decay", Json::int(a.decay as i64)),
                            ("accent", Json::int(a.accent as i64)),
                            ("drive", Json::int(a.drive as i64)),
                        ]),
                    ));
                } else if gen.model == crate::synth::SoundModel::Synth {
                    fields.push((
                        "synth",
                        Json::obj(vec![
                            ("waveform", Json::int(gen.waveform as i64)),
                            ("looped", Json::Bool(gen.looped)),
                            ("brightness", Json::int(gen.brightness as i64)),
                            ("pulse_width", Json::int(gen.pulse_width as i64)),
                            ("sub_mix", Json::int(gen.sub_mix as i64)),
                            ("attack_ms", Json::int(gen.attack_ms as i64)),
                            ("decay_pct", Json::int(gen.decay_pct as i64)),
                            ("synth_length_ms", Json::int(gen.synth_length_ms as i64)),
                        ]),
                    ));
                } else if gen.model == crate::synth::SoundModel::Drum {
                    fields.push((
                        "drum",
                        Json::obj(vec![
                            ("drum_pitch_start", Json::int(gen.drum_pitch_start as i64)),
                            ("drum_pitch_end", Json::int(gen.drum_pitch_end as i64)),
                            ("drum_pitch_decay", Json::int(gen.drum_pitch_decay as i64)),
                            ("drum_length_ms", Json::int(gen.drum_length_ms as i64)),
                            ("drum_body_decay", Json::int(gen.drum_body_decay as i64)),
                            ("noise_mix", Json::int(gen.noise_mix as i64)),
                            ("noise_decay", Json::int(gen.noise_decay as i64)),
                            ("noise_tone", Json::int(gen.noise_tone as i64)),
                            ("click", Json::int(gen.click as i64)),
                        ]),
                    ));
                } else if gen.model == crate::synth::SoundModel::Fx {
                    fields.push((
                        "fx",
                        Json::obj(vec![
                            ("fx_duration_ms", Json::int(gen.fx_duration_ms as i64)),
                            ("fx_start_hz", Json::int(gen.fx_start_hz as i64)),
                            ("fx_end_hz", Json::int(gen.fx_end_hz as i64)),
                            ("fx_tone_mix", Json::int(gen.fx_tone_mix as i64)),
                            ("fx_filter", Json::int(gen.fx_filter as i64)),
                        ]),
                    ));
                }
            }
        }
        if let Some(sid) = ins.sid.as_ref() {
            fields.push((
                "sid",
                Json::obj(vec![
                    ("model", Json::int(sid.model as i64)),
                    ("clock", Json::int(sid.clock as i64)),
                    ("waveform", Json::int(sid.waveform as i64)),
                    ("pulse_width", Json::int(sid.pulse_width as i64)),
                    ("attack", Json::int(sid.attack as i64)),
                    ("decay", Json::int(sid.decay as i64)),
                    ("sustain", Json::int(sid.sustain as i64)),
                    ("release", Json::int(sid.release as i64)),
                    ("cutoff", Json::int(sid.cutoff as i64)),
                    ("resonance", Json::int(sid.resonance as i64)),
                    ("filter_mode", Json::int(sid.filter_mode as i64)),
                    ("filter_env_amount", Json::int(sid.filter_env_amount as i64)),
                    ("filter_env_decay", Json::int(sid.filter_env_decay as i64)),
                    ("pwm_rate", Json::int(sid.pwm_rate as i64)),
                    ("pwm_depth", Json::int(sid.pwm_depth as i64)),
                ]),
            ));
        }
        let layers_json: Vec<Json> = ins
            .samples
            .iter()
            .enumerate()
            .map(|(li, smp)| {
                let loop_mode = match smp.loop_type {
                    crate::model::LoopType::None => "none",
                    crate::model::LoopType::Forward => "forward",
                    crate::model::LoopType::PingPong => "pingpong",
                };
                let model = smp
                    .generator
                    .as_deref()
                    .map(|g| format!("{:?}", g.model))
                    .unwrap_or_default();
                let (peak_l, peak_r) = smp.data.peak_lr();
                Json::obj(vec![
                    ("layer", Json::int(li as i64)),
                    ("name", Json::str(&smp.name)),
                    ("frames", Json::int(smp.frames() as i64)),
                    ("channels", Json::int(smp.channels() as i64)),
                    ("stereo", Json::Bool(smp.is_stereo())),
                    (
                        "peak_l",
                        Json::Number((peak_l as f64 * 1000.0).round() / 1000.0),
                    ),
                    (
                        "peak_r",
                        Json::Number((peak_r as f64 * 1000.0).round() / 1000.0),
                    ),
                    ("volume", Json::int(smp.volume as i64)),
                    ("panning", Json::int(smp.panning as i64)),
                    ("rel_note", Json::int(smp.rel_note as i64)),
                    ("finetune", Json::int(smp.finetune as i64)),
                    ("loop_mode", Json::str(loop_mode)),
                    ("loop_start", Json::int(smp.loop_start as i64)),
                    ("loop_length", Json::int(smp.loop_length as i64)),
                    ("model", Json::str(model)),
                ])
            })
            .collect();
        fields.push(("layers", Json::Array(layers_json)));
        Ok(Json::obj(fields))
    }

    fn set_loom3_params(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args
            .get("slot")
            .and_then(Json::as_usize)
            .ok_or("missing 1-based 'slot'")?;
        if slot == 0 || slot > MAX_INSTRUMENTS {
            return Err(format!("slot must be 1..={MAX_INSTRUMENTS}"));
        }
        let wave_opt = if let Some(v) = args.get("waveform") {
            if let Some(s) = v.as_str() {
                match s.trim().to_ascii_lowercase().as_str() {
                    "saw" | "sawtooth" => Some(0u8),
                    "square" | "sq" => Some(1u8),
                    _ => {
                        return Err(format!(
                            "invalid LOOM3 waveform '{s}' (use 'saw' or 'square')"
                        ))
                    }
                }
            } else if let Some(n) = v.as_u64() {
                Some((n.min(1)) as u8)
            } else {
                return Err("'waveform' must be 'saw', 'square', 0, or 1".into());
            }
        } else {
            None
        };
        let is_acid = self.module.instruments[slot - 1]
            .samples
            .first()
            .and_then(|s| s.generator.as_deref())
            .is_some_and(|g| g.model == crate::synth::SoundModel::Acid);
        if !is_acid {
            return Err(format!(
                "instrument {slot} is not a LOOM3 ACID instrument (call create_loom3_acid first)"
            ));
        }
        self.push_undo("AI: tweak LOOM3 params");
        let ins = &mut self.module.instruments[slot - 1];
        let smp = &mut ins.samples[0];
        let (vol, pan, fine, rel, smp_name) = (
            smp.volume,
            smp.panning,
            smp.finetune,
            smp.rel_note,
            smp.name.clone(),
        );
        let mut params = *smp.generator.clone().unwrap();
        if let Some(w) = wave_opt {
            params.acid.waveform = w;
        }
        if let Some(v) = args.get("tuning").and_then(Json::as_i64) {
            params.acid.tuning = v.clamp(-24, 24) as i8;
        }
        if let Some(v) = args.get("cutoff").and_then(Json::as_u64) {
            params.acid.cutoff = v.min(100) as u8;
        }
        if let Some(v) = args.get("resonance").and_then(Json::as_u64) {
            params.acid.resonance = v.min(100) as u8;
        }
        if let Some(v) = args.get("env_mod").and_then(Json::as_u64) {
            params.acid.env_mod = v.min(100) as u8;
        }
        if let Some(v) = args.get("decay").and_then(Json::as_u64) {
            params.acid.decay = v.min(100) as u8;
        }
        if let Some(v) = args.get("accent").and_then(Json::as_u64) {
            params.acid.accent = v.min(100) as u8;
        }
        if let Some(v) = args.get("drive").and_then(Json::as_u64) {
            params.acid.drive = v.min(100) as u8;
        }
        let mut rebuilt = generate_sound(&params, &smp_name);
        rebuilt.volume = vol;
        rebuilt.panning = pan;
        rebuilt.finetune = fine;
        rebuilt.rel_note = rel;
        rebuilt.generator = Some(Box::new(params));
        *smp = rebuilt;
        self.module.modified = true;
        self.get_instrument(&Json::obj(vec![("slot", Json::int(slot as i64))]))
    }

    fn set_instrument_params(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args
            .get("slot")
            .and_then(Json::as_usize)
            .ok_or("missing 1-based 'slot'")?;
        if slot == 0 || slot > MAX_INSTRUMENTS {
            return Err(format!("slot must be 1..={MAX_INSTRUMENTS}"));
        }
        if self.module.instruments[slot - 1].samples.is_empty()
            && self.module.instruments[slot - 1].sid.is_none()
        {
            return Err(format!("instrument slot {slot} is empty"));
        }
        self.push_undo("AI: edit instrument params");
        let ins = &mut self.module.instruments[slot - 1];
        if let Some(name) = args.get("name").and_then(Json::as_str) {
            ins.name = name.chars().take(22).collect();
        }
        if let Some(v) = args.get("fadeout").and_then(Json::as_u64) {
            ins.fadeout = v.min(32_768) as u16;
        }
        if let Some(v) = args.get("vol_env_enabled").and_then(Json::as_bool) {
            if v {
                ins.vol_env.flags |= crate::model::EnvelopeFlag::On as u8;
            } else {
                ins.vol_env.flags &= !(crate::model::EnvelopeFlag::On as u8);
            }
        }
        if let Some(v) = args.get("pan_env_enabled").and_then(Json::as_bool) {
            if v {
                ins.pan_env.flags |= crate::model::EnvelopeFlag::On as u8;
            } else {
                ins.pan_env.flags &= !(crate::model::EnvelopeFlag::On as u8);
            }
        }
        if let Some(smp) = ins.samples.first_mut() {
            let mut gen_dirty = false;
            let mut next_gen = smp.generator.clone();
            if let Some(gen) = next_gen.as_deref_mut() {
                macro_rules! set_u8 {
                    ($key:expr, $field:expr, $max:expr) => {
                        if let Some(v) = args.get($key).and_then(Json::as_u64) {
                            $field = v.min($max) as u8;
                            gen_dirty = true;
                        }
                    };
                }
                macro_rules! set_u16 {
                    ($key:expr, $field:expr, $min:expr, $max:expr) => {
                        if let Some(v) = args.get($key).and_then(Json::as_u64) {
                            $field = v.clamp($min, $max) as u16;
                            gen_dirty = true;
                        }
                    };
                }
                set_u8!("waveform", gen.waveform, 4);
                if let Some(v) = args.get("looped").and_then(Json::as_bool) {
                    gen.looped = v;
                    gen_dirty = true;
                }
                if let Some(v) = args.get("brightness").and_then(Json::as_u64) {
                    gen.brightness = v.clamp(1, 16) as u8;
                    gen_dirty = true;
                }
                if let Some(v) = args.get("pulse_width").and_then(Json::as_u64) {
                    gen.pulse_width = v.clamp(5, 95) as u8;
                    gen_dirty = true;
                }
                set_u8!("sub_mix", gen.sub_mix, 64);
                set_u16!("attack_ms", gen.attack_ms, 0, 300);
                set_u8!("decay_pct", gen.decay_pct, 100);
                set_u16!("synth_length_ms", gen.synth_length_ms, 40, 2_000);
                set_u16!("drum_pitch_start", gen.drum_pitch_start, 20, 2_000);
                set_u16!("drum_pitch_end", gen.drum_pitch_end, 20, 1_000);
                set_u16!("drum_pitch_decay", gen.drum_pitch_decay, 5, 1_000);
                set_u16!("drum_length_ms", gen.drum_length_ms, 20, 2_000);
                set_u16!("drum_body_decay", gen.drum_body_decay, 5, 2_000);
                set_u8!("noise_mix", gen.noise_mix, 100);
                set_u16!("noise_decay", gen.noise_decay, 5, 2_000);
                set_u8!("noise_tone", gen.noise_tone, 100);
                set_u8!("click", gen.click, 64);
                set_u16!("fx_duration_ms", gen.fx_duration_ms, 100, 2_000);
                set_u16!("fx_start_hz", gen.fx_start_hz, 40, 4_000);
                set_u16!("fx_end_hz", gen.fx_end_hz, 40, 4_000);
                set_u8!("fx_tone_mix", gen.fx_tone_mix, 64);
                if let Some(v) = args.get("fx_filter").and_then(Json::as_u64) {
                    gen.fx_filter = v.clamp(5, 100) as u8;
                    gen_dirty = true;
                }
            }
            if gen_dirty {
                let (vol, pan, fine, rel, smp_name) = (
                    smp.volume,
                    smp.panning,
                    smp.finetune,
                    smp.rel_note,
                    smp.name.clone(),
                );
                let params = *next_gen.unwrap();
                let mut rebuilt = generate_sound(&params, &smp_name);
                rebuilt.volume = vol;
                rebuilt.panning = pan;
                rebuilt.finetune = fine;
                rebuilt.rel_note = rel;
                rebuilt.generator = Some(Box::new(params));
                *smp = rebuilt;
            }
            if let Some(v) = args.get("volume").and_then(Json::as_u64) {
                smp.volume = v.min(64) as u8;
            }
            if let Some(v) = args.get("panning").and_then(Json::as_u64) {
                smp.panning = v.min(255) as u8;
            }
            if let Some(v) = args.get("finetune").and_then(Json::as_i64) {
                smp.finetune = v.clamp(-128, 127) as i8;
            }
            if let Some(v) = args.get("relative_note").and_then(Json::as_i64) {
                smp.rel_note = v.clamp(-96, 95) as i8;
            }
        }
        self.module.modified = true;
        self.get_instrument(&Json::obj(vec![("slot", Json::int(slot as i64))]))
    }

    fn set_sid_patch(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args
            .get("slot")
            .and_then(Json::as_usize)
            .ok_or("missing 1-based 'slot'")?;
        if slot == 0 || slot > MAX_INSTRUMENTS {
            return Err(format!("slot must be 1..={MAX_INSTRUMENTS}"));
        }
        self.push_undo("AI: edit SID patch");
        let ins = &mut self.module.instruments[slot - 1];
        let mut sid = ins.sid.unwrap_or_default();
        if let Some(v) = args.get("model").and_then(Json::as_u64) {
            sid.model = v.min(1) as u8;
        }
        if let Some(v) = args.get("clock").and_then(Json::as_u64) {
            sid.clock = v.min(1) as u8;
        }
        if let Some(v) = args.get("waveform").and_then(Json::as_u64) {
            sid.waveform = v.min(7) as u8;
        }
        if let Some(v) = args.get("pulse_width").and_then(Json::as_u64) {
            sid.pulse_width = v.clamp(1, 99) as u8;
        }
        if let Some(v) = args.get("attack").and_then(Json::as_u64) {
            sid.attack = v.min(15) as u8;
        }
        if let Some(v) = args.get("decay").and_then(Json::as_u64) {
            sid.decay = v.min(15) as u8;
        }
        if let Some(v) = args.get("sustain").and_then(Json::as_u64) {
            sid.sustain = v.min(15) as u8;
        }
        if let Some(v) = args.get("release").and_then(Json::as_u64) {
            sid.release = v.min(15) as u8;
        }
        if let Some(v) = args.get("cutoff").and_then(Json::as_u64) {
            sid.cutoff = v.min(2047) as u16;
        }
        if let Some(v) = args.get("resonance").and_then(Json::as_u64) {
            sid.resonance = v.min(15) as u8;
        }
        if let Some(v) = args.get("filter_mode").and_then(Json::as_u64) {
            sid.filter_mode = v.min(4) as u8;
        }
        if let Some(v) = args.get("filter_env_amount").and_then(Json::as_i64) {
            sid.filter_env_amount = v.clamp(-100, 100) as i16;
        }
        if let Some(v) = args.get("filter_env_decay").and_then(Json::as_u64) {
            sid.filter_env_decay = v.min(255) as u8;
        }
        if let Some(v) = args.get("pwm_rate").and_then(Json::as_u64) {
            sid.pwm_rate = v.min(255) as u8;
        }
        if let Some(v) = args.get("pwm_depth").and_then(Json::as_u64) {
            sid.pwm_depth = v.min(100) as u8;
        }
        if let Some(name) = args.get("name").and_then(Json::as_str) {
            ins.name = name.chars().take(22).collect();
        } else if ins.name.is_empty() {
            ins.name = "SID Patch".into();
        }
        ins.sid = Some(sid);
        self.module.modified = true;
        self.get_instrument(&Json::obj(vec![("slot", Json::int(slot as i64))]))
    }

    fn import_sample(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args
            .get("slot")
            .and_then(Json::as_usize)
            .ok_or("missing 1-based 'slot'")?;
        if slot == 0 || slot > MAX_INSTRUMENTS {
            return Err(format!("slot must be 1..={MAX_INSTRUMENTS}"));
        }
        let path_str = args
            .get("path")
            .and_then(Json::as_str)
            .ok_or("missing 'path' (WAV, MP3 or FLAC file)")?;
        let path = PathBuf::from(path_str);
        if !path.is_file() {
            return Err(format!("audio file not found: {}", path.display()));
        }
        let audio = crate::audiofile::load_audio_file(&path).map_err(|e| e.to_string())?;
        let default_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Sample");
        let name: String = args
            .get("name")
            .and_then(Json::as_str)
            .unwrap_or(default_name)
            .chars()
            .take(22)
            .collect();
        let mut smp = crate::audiofile::audio_to_sample(&audio, &name);
        let frames = smp.frames();
        if let Some(lm) = args.get("loop_mode").and_then(Json::as_str) {
            let lt = match lm.trim().to_ascii_lowercase().as_str() {
                "none" | "off" => crate::model::LoopType::None,
                "forward" | "fwd" | "loop" => crate::model::LoopType::Forward,
                "pingpong" | "bidi" | "ping-pong" => crate::model::LoopType::PingPong,
                other => {
                    return Err(format!(
                        "invalid loop_mode '{other}' (use 'none', 'forward', or 'pingpong')"
                    ))
                }
            };
            smp.loop_type = lt;
            if !matches!(lt, crate::model::LoopType::None) && frames > 0 {
                let start = args
                    .get("loop_start")
                    .and_then(Json::as_u64)
                    .map(|v| (v as usize).min(frames.saturating_sub(1)))
                    .unwrap_or(0);
                let max_len = frames.saturating_sub(start);
                let len = args
                    .get("loop_length")
                    .and_then(Json::as_u64)
                    .map(|v| (v as usize).clamp(1, max_len.max(1)))
                    .unwrap_or(max_len);
                smp.loop_start = start as u32;
                smp.loop_length = len as u32;
            } else {
                smp.loop_start = 0;
                smp.loop_length = 0;
            }
        }
        if let Some(v) = args.get("volume").and_then(Json::as_u64) {
            smp.volume = v.min(64) as u8;
        }
        if let Some(v) = args.get("panning").and_then(Json::as_u64) {
            smp.panning = v.min(255) as u8;
        }
        let as_layer = args.get("layer").and_then(Json::as_bool).unwrap_or(false);
        let target = &self.module.instruments[slot - 1];
        if as_layer && !target.is_unused_slot() {
            if target.sid.is_some() && target.samples.is_empty() {
                return Err(format!(
                    "instrument {slot} holds a legacy SID patch; convert it to a layer first or import into an unused slot"
                ));
            }
            if target.samples.len() >= MAX_SAMPLES_PER_INSTRUMENT {
                return Err(format!(
                    "instrument {slot} already has the maximum of {MAX_SAMPLES_PER_INSTRUMENT} layers"
                ));
            }
        }
        self.push_undo("AI: import sample");
        let loop_mode = match smp.loop_type {
            crate::model::LoopType::None => "none",
            crate::model::LoopType::Forward => "forward",
            crate::model::LoopType::PingPong => "pingpong",
        };
        let (ls, ll, rel, fine) = (smp.loop_start, smp.loop_length, smp.rel_note, smp.finetune);
        let ins = &mut self.module.instruments[slot - 1];
        if as_layer && !ins.is_unused_slot() {
            let layer_idx = ins.add_sample(smp).ok_or_else(|| {
                format!(
                    "instrument {slot} already has the maximum of {MAX_SAMPLES_PER_INSTRUMENT} layers"
                )
            })?;
            if layer_idx == 0 {
                ins.sample_map = [0; 96];
            }
            if ins.name.is_empty() {
                ins.name = name.clone();
            }
        } else {
            let mut new_ins = Instrument::default();
            new_ins.name = name.clone();
            new_ins.sample_map = [0; 96];
            new_ins.samples.push(smp);
            *ins = new_ins;
        }
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("slot", Json::int(slot as i64)),
            ("name", Json::str(name)),
            ("source", Json::str(path.to_string_lossy().to_string())),
            ("sample_rate", Json::int(audio.sample_rate as i64)),
            ("frames", Json::int(frames as i64)),
            ("loop_mode", Json::str(loop_mode)),
            ("loop_start", Json::int(ls as i64)),
            ("loop_length", Json::int(ll as i64)),
            ("rel_note", Json::int(rel as i64)),
            ("finetune", Json::int(fine as i64)),
        ]))
    }

    fn set_master_fx(&mut self, args: &Json) -> Result<Json, String> {
        self.push_undo("AI: set master FX");
        let fx = &mut self.module.master_fx;
        if let Some(v) = args.get("enabled").and_then(Json::as_bool) {
            fx.enabled = v;
        }
        if let Some(v) = args.get("drive_on").and_then(Json::as_bool) {
            fx.drive_on = v;
        }
        if let Some(v) = args.get("drive").and_then(Json::as_u64) {
            fx.drive = v as u8;
        }
        if let Some(v) = args.get("bits").and_then(Json::as_u64) {
            fx.bits = v as u8;
        }
        if let Some(v) = args.get("crush").and_then(Json::as_u64) {
            fx.crush = v as u8;
        }
        if let Some(v) = args.get("drive_tone").and_then(Json::as_u64) {
            fx.drive_tone = v as u8;
        }
        if let Some(v) = args.get("delay_on").and_then(Json::as_bool) {
            fx.delay_on = v;
        }
        if let Some(v) = args.get("delay_sync").and_then(Json::as_bool) {
            fx.delay_sync = v;
        }
        if let Some(v) = args.get("delay_div").and_then(Json::as_u64) {
            fx.delay_div = v as u8;
        }
        if let Some(v) = args.get("delay_ms").and_then(Json::as_u64) {
            fx.delay_ms = v as u16;
        }
        if let Some(v) = args.get("delay_fb").and_then(Json::as_u64) {
            fx.delay_fb = v as u8;
        }
        if let Some(v) = args.get("delay_tone").and_then(Json::as_u64) {
            fx.delay_tone = v as u8;
        }
        if let Some(v) = args.get("delay_mix").and_then(Json::as_u64) {
            fx.delay_mix = v as u8;
        }
        if let Some(v) = args.get("reverb_on").and_then(Json::as_bool) {
            fx.reverb_on = v;
        }
        if let Some(v) = args.get("reverb_size").and_then(Json::as_u64) {
            fx.reverb_size = v as u8;
        }
        if let Some(v) = args.get("reverb_damp").and_then(Json::as_u64) {
            fx.reverb_damp = v as u8;
        }
        if let Some(v) = args.get("reverb_predelay").and_then(Json::as_u64) {
            fx.reverb_predelay = v as u8;
        }
        if let Some(v) = args.get("reverb_mix").and_then(Json::as_u64) {
            fx.reverb_mix = v as u8;
        }
        *fx = fx.clamped();
        self.module.modified = true;
        Ok(self.get_master_fx())
    }

    fn export_wav(&self, args: &Json) -> Result<Json, String> {
        let path_str = args
            .get("path")
            .and_then(Json::as_str)
            .ok_or("missing 'path'")?;
        let path = PathBuf::from(path_str);
        let rate = args
            .get("rate")
            .and_then(Json::as_u64)
            .unwrap_or(44_100)
            .clamp(8_000, 96_000) as u32;
        let duration = args
            .get("duration")
            .and_then(Json::as_f64)
            .unwrap_or(30.0)
            .clamp(0.5, 600.0);
        let buf = render_module_with_mix(
            &self.module,
            &self.mix,
            self.limiter_enabled,
            self.limiter_ceiling_db,
            rate,
            duration,
        );
        let mut writer = WavStreamWriter::create(&path, rate).map_err(|e| e.to_string())?;
        writer.write_interleaved(&buf).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        Ok(Json::obj(vec![
            ("exported", Json::str(path.to_string_lossy().to_string())),
            ("frames", Json::int((buf.len() / 2) as i64)),
        ]))
    }

    fn export_mod(&self, args: &Json) -> Result<Json, String> {
        let path_str = args
            .get("path")
            .and_then(Json::as_str)
            .ok_or("missing 'path'")?;
        let path = PathBuf::from(path_str);
        crate::modfile::save_mod(&path, &self.module).map_err(|e| e.to_string())?;
        Ok(Json::obj(vec![(
            "exported",
            Json::str(path.to_string_lossy().to_string()),
        )]))
    }

    fn undo(&mut self) -> Result<Json, String> {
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

/// Offline stereo render using an explicit mixer snapshot and limiter state
/// (same short end fade as `engine::render_module`).
fn render_module_with_mix(
    module: &Module,
    mix: &MixSnapshot,
    limiter_enabled: bool,
    limiter_ceiling_db: f64,
    rate: u32,
    max_seconds: f64,
) -> Vec<f32> {
    let mut e = Engine::new(module.clone(), rate);
    e.apply_mix_snapshot(mix);
    e.set_limiter_enabled(limiter_enabled);
    let ceiling = 10.0f32.powf((limiter_ceiling_db.clamp(-24.0, 0.0) / 20.0) as f32);
    e.set_limiter_ceiling(ceiling);
    e.stop_at_end = true;
    e.play_song(0, 0);
    let max_frames = (max_seconds.max(0.1) * rate as f64) as usize;
    let mut out: Vec<f32> = Vec::new();
    let mut buf = [0.0f32; 2 * 1024];
    while e.playing && out.len() / 2 < max_frames {
        e.render(&mut buf);
        let remaining = max_frames - out.len() / 2;
        let take = remaining.min(1024) * 2;
        out.extend_from_slice(&buf[..take]);
    }
    let frames = out.len() / 2;
    if frames == 0 {
        return vec![0.0; 2];
    }
    let fade_frames = (rate as usize / 200).min(frames);
    for i in 0..fade_frames {
        let idx = frames - 1 - i;
        let g = i as f32 / fade_frames as f32;
        out[idx * 2] *= g;
        out[idx * 2 + 1] *= g;
    }
    out
}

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

fn tool_def(name: &str, description: &str, props: Vec<(&str, Json)>, required: Vec<&str>) -> Json {
    let mut schema = vec![
        ("type", Json::str("object")),
        ("properties", Json::obj(props)),
    ];
    if !required.is_empty() {
        schema.push((
            "required",
            Json::Array(required.into_iter().map(Json::str).collect()),
        ));
    }
    Json::obj(vec![
        ("name", Json::str(name)),
        ("description", Json::str(description)),
        ("inputSchema", Json::obj(schema)),
    ])
}

fn prop(ty: &str, desc: &str) -> Json {
    Json::obj(vec![
        ("type", Json::str(ty)),
        ("description", Json::str(desc)),
    ])
}

/// Read-only inspection/analysis tools that never modify the module or push
/// undo snapshots. Shared by AI Assist and the live MCP bridge.
pub fn is_read_only_tool(name: &str) -> bool {
    matches!(
        name,
        "get_song_summary"
            | "list_scales"
            | "list_instruments"
            | "get_instrument"
            | "list_presets"
            | "list_effects"
            | "get_pattern"
            | "get_grid"
            | "get_matrix_orders"
            | "get_master_fx"
            | "analyze_audio"
            | "analyze_mix"
            | "analyze_spectrum"
            | "analyze_masking"
            | "analyze_clipping"
            | "compare_stems"
            | "analyze_arrangement"
            | "analyze_composition"
            | "critique_song"
            | "get_agent_guide"
            | "get_mixer_state"
            | "get_routing"
    )
}

/// Tools that never change the in-memory module: read-only inspection and
/// analysis plus file exports (which write to disk only). Live MCP/AI bridges
/// use this to avoid committing a module snapshot or recording an undo step.
pub fn is_stateless_tool(name: &str) -> bool {
    is_read_only_tool(name)
        || matches!(
            name,
            "export_wav" | "export_mod" | "export_stems" | "export_midi"
        )
}

/// Complete MCP tool schema list exposed by `loomtrak mcp` and in-app AI Assist.
pub fn tool_definitions() -> Json {
    Json::Array(vec![
        tool_def(
            "get_song_summary",
            "Inspect song BPM, speed, channels, scale, patterns, orders, and grids.",
            vec![],
            vec![],
        ),
        tool_def(
            "list_scales",
            "List all 16 built-in scales and custom scales in this song.",
            vec![],
            vec![],
        ),
        tool_def(
            "list_instruments",
            "List instruments (slot, name, layer count, stereo flag, frames, SID/acid flags).",
            vec![(
                "only_used",
                prop("boolean", "Skip empty slots (default true)."),
            )],
            vec![],
        ),
        tool_def(
            "list_presets",
            "Search built-in Sound Lab/SID/LOOM3 presets with role, tags, looped/needs_off flags, register hint and plain description (e.g. role=bass, lead, pad, keys, pluck, kick, snare, clap, hat, tom, perc, cymbal, fx).",
            vec![
                ("query", prop("string", "Optional case-insensitive filter over name/model/role/tags/description.")),
                ("role", prop("string", "Optional role filter: bass, lead, pad, keys, pluck, kick, snare, clap, hat, tom, perc, cymbal, fx, drum, arp.")),
                ("model", prop("string", "Optional model filter: Synth, Drum, Fx, Sid, Acid.")),
                ("looped", prop("boolean", "Only looped (true) or non-looped (false) presets.")),
                ("needs_off", prop("boolean", "Only presets that sustain until OFF (true) or one-shots (false).")),
            ],
            vec![],
        ),
        tool_def(
            "get_pattern",
            "Read non-empty cells of a pattern with readable note names.",
            vec![
                ("pattern", prop("integer", "Pattern index (0-based).")),
                (
                    "channels",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        ("description", Json::str("Optional 0-based channel filter.")),
                    ]),
                ),
                ("row_start", prop("integer", "Optional start row.")),
                ("row_end", prop("integer", "Optional exclusive end row.")),
            ],
            vec![],
        ),
        tool_def(
            "get_grid",
            "Inspect a GRID instrument: channel/instrument/voice mapping per column, per-page 16-step hit strings, and lit step details (note, velocity level, instrument, FX) or LOOM3 acid gate/accent/slide/lock steps. Read-only.",
            vec![
                ("grid_index", prop("integer", "GRID index (default 0).")),
                ("pattern", prop("integer", "Pattern index (default first order pattern).")),
                ("page", prop("integer", "0-based 16-step page (default 0).")),
            ],
            vec![],
        ),
        tool_def(
            "get_matrix_orders",
            "Read song order slots and per-channel lane overrides.",
            vec![],
            vec![],
        ),
        tool_def(
            "get_master_fx",
            "Read all Master FX bus parameters.",
            vec![],
            vec![],
        ),
        tool_def(
            "get_agent_guide",
            "Read the deterministic iterative-composition workflow: stages, tool sets, rules, mix targets, current song state and suggested next steps.",
            vec![],
            vec![],
        ),
        tool_def(
            "get_mixer_state",
            "Read master volume, limiter enabled/ceiling and per-channel volume/pan/width/mute/solo (live mixer in --live mode, defaults headless).",
            vec![],
            vec![],
        ),
        tool_def(
            "analyze_audio",
            "Render offline audio and return peak/RMS/crest dB, DC offset, clips, stereo width/correlation, 6-band FFT energy (sub/bass/low_mid/mid/high_mid/air), spectral centroid, and per-channel levels.",
            vec![
                (
                    "seconds",
                    prop("number", "Max seconds to render (0.5..30, default 8)."),
                ),
                ("rate", prop("integer", "Sample rate Hz (default 44100).")),
                (
                    "start_order",
                    prop("integer", "Optional 0-based order slot to start rendering from."),
                ),
            ],
            vec![],
        ),
        tool_def(
            "analyze_mix",
            "Master mix analysis: peak/true-peak/RMS/crest dB, K-weighted LUFS (integrated/momentary/short-term), DC, stereo correlation/width/balance, 10-band spectrum + centroid/rolloff/flatness, clipping/limiter report, active channels and deterministic audio-aware feedback codes with suggestions.",
            vec![
                ("seconds", prop("number", "Max seconds to render (0.25..30, default 15).")),
                ("rate", prop("integer", "Sample rate Hz (default 44100).")),
                ("start_order", prop("integer", "Optional 0-based order slot to start from.")),
            ],
            vec![],
        ),
        tool_def(
            "analyze_spectrum",
            "Detailed spectral analysis: 10 mix bands, 30 third-octave bands (Hz, dB, %), top 5 peaks, centroid, 85% rolloff, spectral flatness and basic level metrics.",
            vec![
                ("seconds", prop("number", "Max seconds to render (0.25..30, default 15).")),
                ("rate", prop("integer", "Sample rate Hz (default 44100).")),
                ("start_order", prop("integer", "Optional 0-based order slot to start from.")),
            ],
            vec![],
        ),
        tool_def(
            "analyze_masking",
            "Render each audible channel isolated (pre-master) and report per-channel spectral profiles plus pairwise overlap/conflict/level-gap masking pairs and feedback warnings.",
            vec![
                ("seconds", prop("number", "Seconds per channel render (0.25..15, default 6).")),
                ("rate", prop("integer", "Sample rate Hz (default 44100).")),
                ("start_order", prop("integer", "Optional 0-based order slot to start from.")),
            ],
            vec![],
        ),
        tool_def(
            "analyze_clipping",
            "Clipping/limiter safety report: heard output clip samples/events, limiter hits/ceiling, plus a limiter-bypass pass with hard-clip frames and clip events (start/duration/peak/channels) and feedback.",
            vec![
                ("seconds", prop("number", "Max seconds to render (0.25..30, default 15).")),
                ("rate", prop("integer", "Sample rate Hz (default 44100).")),
                ("start_order", prop("integer", "Optional 0-based order slot to start from.")),
            ],
            vec![],
        ),
        tool_def(
            "compare_stems",
            "Compare the master mix against the sum of per-channel pre-master stems and a direct pre-master render: loudness/peak/band deltas, stem energies, linearity check and Master FX/limiter explanation.",
            vec![
                ("seconds", prop("number", "Max seconds to render (0.25..30, default 15).")),
                ("rate", prop("integer", "Sample rate Hz (default 44100).")),
                ("start_order", prop("integer", "Optional 0-based order slot to start from.")),
            ],
            vec![],
        ),
        tool_def(
            "analyze_arrangement",
            "Arrangement overview: per-order pattern/rows/nominal timing/measured energy/LUFS/active channels/note counts, channel coverage, unused patterns, dynamic arc and structural feedback.",
            vec![
                ("seconds", prop("number", "Max seconds to render (0.25..120, default 60).")),
                ("rate", prop("integer", "Sample rate Hz (default 44100).")),
            ],
            vec![],
        ),
        tool_def(
            "analyze_composition",
            "Symbolic song critique (alias: critique_song): key/scale fit, looped-note bleed without OFF, missing instruments, register overlap, dense parts, semitone clashes, melodic repetition/leaps, arrangement contrast, and velocity dynamics. Returns a 0..100 scorecard, per-channel/pattern/slot metrics, and prioritized issues with locations, suggestions and suggested_tool. Read-only (no audio render).",
            vec![],
            vec![],
        ),
        tool_def(
            "new_song",
            "Create a fresh empty module.",
            vec![
                ("channels", prop("integer", "Channel count (2..32).")),
                ("name", prop("string", "Song title (max 20 chars).")),
                ("bpm", prop("integer", "Tempo BPM (32..255).")),
                ("speed", prop("integer", "Ticks per row (1..31).")),
            ],
            vec![],
        ),
        tool_def(
            "create_starter",
            "Replace the song with a musical starter template: 2 patterns (4 bars each by default), orders [0,0,1,0], a mapped drum-kit GRID with groove and last-bar fill, bass, 3-channel chord pad, lead/arp, balanced mixer and light reverb/delay sends. Styles: techno, house, acid, synthwave, chiptune, dnb, hiphop, electro. One undo step.",
            vec![
                ("style", prop("string", "techno | house | acid | synthwave | chiptune | dnb | hiphop | electro (default techno).")),
                ("key", prop("string", "Root/key note (C, C#, D, ...; default C). Also accepts scale_root/root.")),
                ("scale", prop("string", "Built-in scale name from list_scales (default style-specific, usually MINOR; chiptune MAJOR).")),
                ("bpm", prop("integer", "Optional BPM override (32..255).")),
                ("bars", prop("integer", "Bars per pattern 2..16 (default 4; rows = bars*16).")),
                ("channels", prop("integer", "Total channels 15..32 (default 16: 10 kit + bass + 3 chord + lead).")),
                ("name", prop("string", "Song title (max 20 chars; default 'Starter <Style>').")),
                ("seed", prop("integer", "Variation seed for pattern 1 lead (default 1).")),
            ],
            vec![],
        ),
        tool_def(
            "load_song",
            "Load a .loomtrak, .xm, .mod, .s3m, .it, or .sid file.",
            vec![("path", prop("string", "File path to open."))],
            vec!["path"],
        ),
        tool_def(
            "save_song",
            "Save current song as .loomtrak (lossless) or .xm. AI Assist asks the user to confirm file writes.",
            vec![(
                "path",
                prop("string", "Destination path (optional if already saved)."),
            )],
            vec![],
        ),
        tool_def(
            "set_song_meta",
            "Update title, BPM, speed, channel count, linear flag, or song scale/lock.",
            vec![
                ("name", prop("string", "Song title.")),
                ("bpm", prop("integer", "BPM (32..255).")),
                ("speed", prop("integer", "Ticks per row (1..31).")),
                ("channels", prop("integer", "Channel count.")),
                ("linear", prop("boolean", "XM linear frequency table.")),
                (
                    "scale_root",
                    prop("string", "Root note name (C, C#, D, ..., B)."),
                ),
                ("scale", prop("string", "Scale name from list_scales.")),
                (
                    "scale_lock",
                    prop("boolean", "Enable/disable scale snapping."),
                ),
            ],
            vec![],
        ),
        tool_def(
            "add_custom_scale",
            "Create a custom scale (and optionally apply it to the song).",
            vec![
                ("name", prop("string", "Scale name (max 12 chars).")),
                (
                    "intervals",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        ("description", Json::str("Semitones 0..11 above root.")),
                    ]),
                ),
                (
                    "apply",
                    prop(
                        "boolean",
                        "Apply and lock this scale immediately (default true).",
                    ),
                ),
            ],
            vec!["name", "intervals"],
        ),
        tool_def(
            "create_pattern",
            "Create a new empty pattern and optionally append to orders.",
            vec![
                ("rows", prop("integer", "Row count (default 64).")),
                (
                    "add_to_order",
                    prop("boolean", "Append to orders (default true)."),
                ),
            ],
            vec![],
        ),
        tool_def(
            "set_pattern_notes",
            "Atomic pattern note/FX writer (legacy name; same validated engine as write_track, auto_off defaults false). Notes are C-3/F#4/OFF; vol is tracker volume 0..64. Returns applied/rejected/warnings/snapped_notes; invalid events never partially mutate the pattern.",
            vec![
                ("pattern", prop("integer", "Pattern index (default first order pattern).")),
                ("ch", prop("integer", "Optional default 0-based channel for events without ch.")),
                ("ins", prop("integer", "Optional default 1-based instrument for note events.")),
                (
                    "clear_channels",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        (
                            "description",
                            Json::str("Optional 0-based channels to clear first."),
                        ),
                    ]),
                ),
                (
                    "snap_to_scale",
                    prop("boolean", "Snap written notes to the song scale (default: following song scale lock)."),
                ),
                ("dry_run", prop("boolean", "Validate and report without mutating or pushing undo.")),
                (
                    "events",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        (
                            "description",
                            Json::str("Objects with row (or bar/beat/step), ch, note?/notes?, ins?, vol? 0..64 (or vol_raw), fx?, param?, length?/length_beats?."),
                        ),
                    ]),
                ),
            ],
            vec!["events"],
        ),
        tool_def(
            "write_track",
            "Preferred high-level atomic pattern writer: readable notes, chords across channels, bar/beat/step or row addressing, note lengths that emit OFF, auto_off closing looped patches at pattern end, tracker vol 0..64, dry_run, and detailed applied/rejected/warnings/snapped_notes. Rows: 4 per beat, 16 per bar.",
            vec![
                ("pattern", prop("integer", "Pattern index (default first order pattern).")),
                ("ch", prop("integer", "Optional default 0-based channel for events without ch.")),
                ("ins", prop("integer", "Optional default 1-based instrument for note events.")),
                (
                    "clear_channels",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        ("description", Json::str("Optional 0-based channels to clear first.")),
                    ]),
                ),
                (
                    "snap_to_scale",
                    prop("boolean", "Snap notes to the song scale (default: follow song scale lock); snapped_notes reports changes."),
                ),
                (
                    "auto_off",
                    prop("boolean", "Close looped/SID notes still open at pattern end with OFF (default true)."),
                ),
                ("dry_run", prop("boolean", "Validate and report without mutating or pushing undo.")),
                (
                    "events",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        (
                            "description",
                            Json::str("Objects: row OR bar+beat?+step? (bar*16+beat*4+step); ch?; note? OR notes?[] for a chord (one note per consecutive channel from ch, or explicit channels[]); ins?; vol? 0..64; vol_raw?; fx?; param?; length? (rows) or length_beats? (emits OFF at row+length)."),
                        ),
                    ]),
                ),
            ],
            vec!["events"],
        ),
        tool_def(
            "set_matrix_slot",
            "Set primary pattern or per-channel overrides on a song Arranger slot (auto-extends orders up to 256 if slot >= length).",
            vec![
                ("slot", prop("integer", "0-based order slot (0..255).")),
                ("primary_pattern", prop("integer", "Primary pattern index.")),
                (
                    "lanes",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        (
                            "description",
                            Json::str(
                                "Objects with ch and ref ('primary', 'off', or pattern index).",
                            ),
                        ),
                    ]),
                ),
            ],
            vec!["slot"],
        ),
        tool_def(
            "set_matrix_orders",
            "Replace the full song Arranger/order sequence in one call.",
            vec![
                (
                    "orders",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        (
                            "description",
                            Json::str("Ordered list of pattern indices (1..256 entries)."),
                        ),
                    ]),
                ),
                (
                    "clear_overrides",
                    prop(
                        "boolean",
                        "Clear existing per-channel lane overrides (default true).",
                    ),
                ),
            ],
            vec!["orders"],
        ),
        tool_def(
            "delete_matrix_slot",
            "Delete a song Arranger/order slot (shifts lane overrides; keeps at least 1 slot).",
            vec![("slot", prop("integer", "0-based order slot to delete."))],
            vec!["slot"],
        ),
        tool_def(
            "create_grid_kit",
            "Attach a built-in 10-voice drum kit (Kick, Snare, Clap, Closed Hat, Open Hat, Low Tom, High Tom, Rim, Cowbell, Cymbal) as instruments + GRID columns. Kits: 0=BOOM, 1=PUNCH, 2=LO-FI, 3=ELECTRO, 4=CRUNCH. Returns the full voice -> instrument slot -> channel mapping in 'voices'.",
            vec![
                ("kit", prop("string", "Kit name: BOOM | PUNCH | LO-FI | ELECTRO | CRUNCH (alternative to kit_index).")),
                ("kit_index", prop("integer", "Kit index 0..4 (default 0).")),
                (
                    "base_channel",
                    prop("integer", "Optional 0-based start channel."),
                ),
            ],
            vec![],
        ),
        tool_def(
            "generate_drums",
            "Generate a deterministic drum pattern into a drum-kit GRID (create_grid_kit): styles basic|house|techno|acid|synthwave|dnb|hiphop|electro, optional custom 16-step strings per voice (x=hit, X=accent, o/g=ghost, . or - = rest, 1..8=velocity), bars, swing (EDx ticks), last-bar fill. Clears affected grid rows by default. One undo step.",
            vec![
                ("grid_index", prop("integer", "Drum GRID index (default first non-acid GRID).")),
                ("pattern", prop("integer", "Pattern index (default first order pattern).")),
                ("style", prop("string", "basic | house | techno | acid | synthwave | dnb | hiphop | electro (default basic).")),
                ("bars", prop("integer", "Number of 16-step bars/pages to generate (default all pages of the pattern).")),
                ("start_page", prop("integer", "0-based starting page (default 0).")),
                ("clear", prop("boolean", "Clear affected grid rows first (default true).")),
                ("fill_last_bar", prop("boolean", "Add a snare 16th roll + tom fill in the last bar (default false).")),
                ("swing", prop("integer", "Optional odd-step EDx note delay 0..15 ticks (also accepts swing_ticks).")),
                ("steps", prop("object", "Optional overrides per voice: {kick:'x...x...', snare:'....x...', closed_hat, open_hat, low_tom, high_tom, rim, cowbell, cymbal, clap}; each 16 chars.")),
            ],
            vec![],
        ),
        tool_def(
            "create_loom3_acid",
            "Create a LOOM3 ACID bass instrument & GRID (optionally generate a riff).",
            vec![
                ("base_channel", prop("integer", "Optional 0-based channel.")),
                (
                    "generate",
                    prop(
                        "boolean",
                        "Generate initial 16-step acid line (default true).",
                    ),
                ),
                ("seed", prop("integer", "Random seed.")),
            ],
            vec![],
        ),
        tool_def(
            "generate_acid_line",
            "Generate a 16-step acid bassline on a LOOM3 ACID grid using the active scale.",
            vec![
                ("grid_index", prop("integer", "Grid index.")),
                ("pattern", prop("integer", "Pattern index.")),
                ("page", prop("integer", "16-step page index.")),
                ("seed", prop("integer", "Random seed.")),
            ],
            vec![],
        ),
        tool_def(
            "get_instrument",
            "Inspect an instrument slot (1-based): mix fields, envelopes, LOOM3/Sound Lab/SID patch knobs, and per-layer sample details (channels, frames, peaks, loops).",
            vec![("slot", prop("integer", "1-based instrument slot."))],
            vec!["slot"],
        ),
        tool_def(
            "list_effects",
            "List all LoomTrak tracker effect codes (0..Z, E1..EE, X1/X2, Y/Z LOOM3 cutoff/res) with descriptions and defaults.",
            vec![
                ("code", prop("string", "Optional exact code filter (e.g. 'Z', 'E9', 'A').")),
                ("category", prop("string", "Optional category substring filter.")),
            ],
            vec![],
        ),
        tool_def(
            "set_instrument_synth",
            "Populate an instrument slot (1-based) from a Sound Lab preset.",
            vec![
                ("slot", prop("integer", "1-based instrument slot.")),
                ("preset", prop("string", "Preset name from list_presets.")),
                ("name", prop("string", "Optional custom instrument name.")),
            ],
            vec!["slot", "preset"],
        ),
        tool_def(
            "set_instrument_params",
            "Edit instrument mix/envelope settings (volume, panning, finetune, relative_note, fadeout) and Sound Lab synth/drum/FX generator knobs (auto re-renders sample).",
            vec![
                ("slot", prop("integer", "1-based instrument slot.")),
                ("name", prop("string", "Instrument name (max 22 chars).")),
                ("volume", prop("integer", "Sample volume 0..64.")),
                ("panning", prop("integer", "Sample panning 0..255.")),
                ("finetune", prop("integer", "Finetune -128..127.")),
                ("relative_note", prop("integer", "Relative note offset -96..95.")),
                ("fadeout", prop("integer", "Key-off fadeout 0..32768.")),
                ("vol_env_enabled", prop("boolean", "Enable volume envelope.")),
                ("pan_env_enabled", prop("boolean", "Enable panning envelope.")),
                ("brightness", prop("integer", "Synth harmonics 1..16.")),
                ("pulse_width", prop("integer", "Synth pulse width 5..95.")),
                ("sub_mix", prop("integer", "Synth sub oscillator mix 0..64.")),
                ("attack_ms", prop("integer", "Synth attack ms 0..300.")),
                ("decay_pct", prop("integer", "Synth decay percent 0..100.")),
                ("drum_pitch_start", prop("integer", "Drum start pitch Hz 20..2000.")),
                ("drum_pitch_end", prop("integer", "Drum end pitch Hz 20..1000.")),
                ("drum_pitch_decay", prop("integer", "Drum pitch decay ms 5..1000.")),
                ("drum_body_decay", prop("integer", "Drum body decay ms 5..2000.")),
                ("noise_mix", prop("integer", "Drum noise mix 0..100.")),
                ("noise_decay", prop("integer", "Drum noise decay ms 5..2000.")),
                ("noise_tone", prop("integer", "Drum noise tone 0..100.")),
                ("click", prop("integer", "Drum transient click 0..64.")),
                ("fx_duration_ms", prop("integer", "FX duration ms 100..2000.")),
                ("fx_start_hz", prop("integer", "FX start Hz 40..4000.")),
                ("fx_end_hz", prop("integer", "FX end Hz 40..4000.")),
                ("fx_tone_mix", prop("integer", "FX tone mix 0..64.")),
                ("fx_filter", prop("integer", "FX filter 5..100.")),
            ],
            vec!["slot"],
        ),
        tool_def(
            "set_loom3_params",
            "Tune a LOOM3 ACID instrument (waveform, tuning, cutoff, resonance, env_mod, decay, accent, drive) and re-render its patch sample.",
            vec![
                ("slot", prop("integer", "1-based LOOM3 instrument slot.")),
                ("waveform", prop("string", "'saw' or 'square' (or 0/1).")),
                ("tuning", prop("integer", "Semitone tuning -24..24.")),
                ("cutoff", prop("integer", "Filter cutoff 0..100.")),
                ("resonance", prop("integer", "Filter resonance 0..100.")),
                ("env_mod", prop("integer", "Filter env modulation 0..100.")),
                ("decay", prop("integer", "Filter env decay 0..100.")),
                ("accent", prop("integer", "Accent depth 0..100.")),
                ("drive", prop("integer", "Overdrive 0..100.")),
            ],
            vec!["slot"],
        ),
        tool_def(
            "set_sid_patch",
            "Create or edit a live ChipTune/SID patch on a 1-based instrument slot.",
            vec![
                ("slot", prop("integer", "1-based instrument slot.")),
                ("name", prop("string", "Optional instrument name.")),
                ("model", prop("integer", "0=6581, 1=8580.")),
                ("clock", prop("integer", "0=PAL, 1=NTSC.")),
                ("waveform", prop("integer", "0..7 (TRI..NOISE).")),
                ("pulse_width", prop("integer", "Pulse width 1..99.")),
                ("attack", prop("integer", "Attack nibble 0..15.")),
                ("decay", prop("integer", "Decay nibble 0..15.")),
                ("sustain", prop("integer", "Sustain nibble 0..15.")),
                ("release", prop("integer", "Release nibble 0..15.")),
                ("cutoff", prop("integer", "11-bit filter cutoff 0..2047.")),
                ("resonance", prop("integer", "Resonance nibble 0..15.")),
                ("filter_mode", prop("integer", "0=off,1=LP,2=BP,3=HP,4=notch.")),
                ("filter_env_amount", prop("integer", "Filter env sweep -100..100.")),
                ("filter_env_decay", prop("integer", "Filter env decay frames 0..255.")),
                ("pwm_rate", prop("integer", "PWM LFO speed 0..255.")),
                ("pwm_depth", prop("integer", "PWM LFO depth 0..100.")),
            ],
            vec!["slot"],
        ),
        tool_def(
            "import_sample",
            "Import a WAV, MP3 or FLAC audio file into a 1-based instrument slot (preserving pitch via rel_note/finetune).",
            vec![
                ("slot", prop("integer", "1-based instrument slot.")),
                ("path", prop("string", "Path to .wav, .mp3, or .flac file.")),
                ("name", prop("string", "Optional instrument/sample name.")),
                ("loop_mode", prop("string", "'none', 'forward', or 'pingpong'.")),
                ("loop_start", prop("integer", "Optional loop start frame.")),
                ("loop_length", prop("integer", "Optional loop length frames.")),
                ("volume", prop("integer", "Sample volume 0..64.")),
                ("panning", prop("integer", "Sample panning 0..255.")),
                ("layer", prop("boolean", "Append as extra sample layer instead of replacing (default false).")),
            ],
            vec!["slot", "path"],
        ),
        tool_def(
            "set_master_fx",
            "Configure the retro Master FX bus (Drive/Crush, Delay, Reverb).",
            vec![
                ("enabled", prop("boolean", "Master FX on/off.")),
                ("drive_on", prop("boolean", "Drive stage on/off.")),
                ("drive", prop("integer", "Drive 0..100.")),
                ("bits", prop("integer", "Bit depth 4..16.")),
                ("crush", prop("integer", "Sample-rate crush 0..100.")),
                ("drive_tone", prop("integer", "Drive tone 0..100.")),
                ("delay_on", prop("boolean", "Delay stage on/off.")),
                ("delay_sync", prop("boolean", "Tempo-sync delay.")),
                ("delay_div", prop("integer", "Delay division index.")),
                ("delay_ms", prop("integer", "Delay time ms.")),
                ("delay_fb", prop("integer", "Delay feedback 0..95.")),
                ("delay_tone", prop("integer", "Delay tone 0..100.")),
                ("delay_mix", prop("integer", "Delay mix 0..100.")),
                ("reverb_on", prop("boolean", "Reverb stage on/off.")),
                ("reverb_size", prop("integer", "Reverb size 0..100.")),
                ("reverb_damp", prop("integer", "Reverb damping 0..100.")),
                ("reverb_predelay", prop("integer", "Reverb pre-delay ms.")),
                ("reverb_mix", prop("integer", "Reverb mix 0..100.")),
            ],
            vec![],
        ),
        tool_def(
            "export_wav",
            "Render and save a 16-bit stereo WAV. AI Assist asks the user to confirm file writes.",
            vec![
                ("path", prop("string", "Output .wav path.")),
                ("rate", prop("integer", "Sample rate Hz.")),
                ("duration", prop("number", "Max seconds.")),
            ],
            vec!["path"],
        ),
        tool_def(
            "export_mod",
            "Export current song as a 4-channel ProTracker MOD. AI Assist asks the user to confirm file writes.",
            vec![("path", prop("string", "Output .mod path."))],
            vec!["path"],
        ),
        tool_def(
            "export_midi",
            "Export song, one pattern, or a pattern row/channel selection as a Standard MIDI File (SMF type 1, 96 PPQ, one track per active channel, order markers, EDx note delays, volume/pan CCs). AI Assist asks the user to confirm file writes.",
            vec![
                ("path", prop("string", "Output .mid path.")),
                ("scope", prop("string", "'song' (default full order list), 'pattern' (one pattern), or 'selection' (row_start..row_end block of pattern, compacted to row 0).")),
                ("pattern", prop("integer", "0-based pattern index for pattern/selection scope (default 0).")),
                ("row_start", prop("integer", "selection: start row (default 0).")),
                ("row_end", prop("integer", "selection: exclusive end row (default pattern rows).")),
                ("channels", prop("array", "Optional 0-based tracker channels to include; for selection defaults to all channels.")),
                ("bpm", prop("integer", "Optional tempo override 32..255 (default module BPM).")),
            ],
            vec!["path"],
        ),
        tool_def(
            "set_instrument_envelope",
            "Configure volume/panning envelope breakpoints, sustain/loop flags, and instrument vibrato.",
            vec![
                ("slot", prop("integer", "1-based instrument slot.")),
                (
                    "vol_env",
                    prop("object", "{ enabled?, points?:[[tick,val],...], sustain?, sustain_enabled?, loop_start?, loop_end?, loop_enabled? }"),
                ),
                (
                    "pan_env",
                    prop("object", "{ enabled?, points?:[[tick,val],...], sustain?, sustain_enabled?, loop_start?, loop_end?, loop_enabled? }"),
                ),
                (
                    "vibrato",
                    prop("object", "{ kind?:0..3, sweep?:0..255, depth?:0..15, rate?:0..63 }"),
                ),
            ],
            vec!["slot"],
        ),
        tool_def(
            "clone_pattern",
            "Duplicate an existing pattern into a new slot (optionally inserting into orders).",
            vec![
                ("source", prop("integer", "Source pattern index (default order 0).")),
                ("add_to_order", prop("boolean", "Append cloned pattern to orders (default true).")),
                ("insert_at", prop("integer", "Optional 0-based order position to insert at.")),
            ],
            vec![],
        ),
        tool_def(
            "batch_transform",
            "Apply one transform op (transpose, scale_velocity, humanize, groove, rotate, clear, euclidean, resize) across multiple patterns (or all) in ONE undo step. Accepts 'patterns' array or omits to target every pattern; same op parameters as transform_pattern plus optional pattern.",
            vec![
                ("patterns", prop("array", "0-based pattern indices to transform (omit for all patterns).")),
                ("pattern", prop("integer", "Single pattern fallback when 'patterns' is omitted.")),
                ("op", prop("string", "transpose | scale_velocity | humanize | groove | rotate | clear | euclidean | resize")),
                ("ch", prop("integer", "Optional 0-based channel.")),
                ("channels", prop("array", "Optional 0-based channel indices.")),
                ("row_start", prop("integer", "Optional start row (per pattern).")),
                ("row_end", prop("integer", "Optional exclusive end row (per pattern).")),
                ("semitones", prop("integer", "Transpose semitones.")),
                ("snap_to_scale", prop("boolean", "Transpose scale-awareness override.")),
                ("factor", prop("number", "Velocity scale multiplier.")),
                ("offset", prop("integer", "Velocity additive offset.")),
                ("amount", prop("integer", "Humanize velocity jitter 1..32.")),
                ("timing", prop("integer", "Humanize note-delay jitter 0..15 ticks.")),
                ("pan_jitter", prop("integer", "Humanize panning jitter 0..64 around center.")),
                ("swing_ticks", prop("integer", "Groove: delay odd rows 0..15 ticks.")),
                ("accent_every", prop("integer", "Groove: accent every N rows (0=off, default 4).")),
                ("accent_offset", prop("integer", "Groove: row offset inside accent cycle.")),
                ("accent", prop("integer", "Groove: velocity delta -32..32.")),
                ("ghost_every", prop("integer", "Groove: ghost-note cycle length (0=off).")),
                ("ghost_offset", prop("integer", "Groove: row offset inside ghost cycle.")),
                ("ghost_vel", prop("integer", "Groove: max ghost velocity 0..64.")),
                ("seed", prop("integer", "Random seed for humanize.")),
                ("rows", prop("integer", "Row count for resize or shift for rotate.")),
                ("steps", prop("integer", "Euclidean total steps.")),
                ("hits", prop("integer", "Euclidean hit count.")),
                ("stride", prop("integer", "Euclidean row stride.")),
                ("note", prop("string", "Note for euclidean hits.")),
                ("ins", prop("integer", "1-based instrument for euclidean hits.")),
                ("vol", prop("integer", "Velocity for euclidean hits.")),
            ],
            vec!["op"],
        ),
        tool_def(
            "arrange_song",
            "Build the order list from sections [{pattern, repeats?}] (repeats 1..64, max 256 slots), optionally keeping existing lane overrides; one undo step.",
            vec![
                ("sections", prop("array", "[{pattern:0-based, repeats?:1}] sections to play in order.")),
                ("clear_overrides", prop("boolean", "Clear Arranger lane overrides (default true).")),
            ],
            vec!["sections"],
        ),
        tool_def(
            "edit_arrangement",
            "Edit order slots and their Arranger lanes: op repeat|copy (start,end,times?,insert_at?), move (start,end,to), remove (start,end), reverse (start,end).",
            vec![
                ("op", prop("string", "repeat | copy | move | remove | reverse")),
                ("start", prop("integer", "0-based start slot.")),
                ("end", prop("integer", "Exclusive end slot (default start+1).")),
                ("times", prop("integer", "repeat/copy: copies to insert 1..16 (default 1).")),
                ("insert_at", prop("integer", "repeat/copy: insertion slot (default end).")),
                ("to", prop("integer", "move: destination start in the resulting order list.")),
            ],
            vec!["op", "start"],
        ),
        tool_def(
            "transform_pattern",
            "Bulk musical transform on a pattern/channel/row range (humanize adds deterministic velocity/timing/pan jitter; groove adds swing/accent/ghost patterns).",
            vec![
                ("pattern", prop("integer", "Pattern index (default order 0).")),
                ("op", prop("string", "transpose | scale_velocity | humanize | groove | rotate | clear | euclidean | resize")),
                ("ch", prop("integer", "Optional 0-based channel (omit for all).")),
                ("channels", prop("array", "Optional 0-based channel indices (alternative to ch), e.g. [1,2] for a block selection.")),
                ("row_start", prop("integer", "Optional start row (default 0).")),
                ("row_end", prop("integer", "Optional exclusive end row.")),
                ("semitones", prop("integer", "Transpose semitones; non-octave values step through the scale when scale LOCK or snap_to_scale is active.")),
                ("snap_to_scale", prop("boolean", "Explicit override: true = scale-aware transpose (scale steps; nearest-note snap for 0 or octave shifts), false = chromatic. Omit to follow the song scale LOCK.")),
                ("factor", prop("number", "Velocity scale multiplier.")),
                ("offset", prop("integer", "Velocity additive offset.")),
                ("amount", prop("integer", "Humanize velocity jitter 1..32.")),
                ("timing", prop("integer", "Humanize note-delay jitter 0..15 ticks (EDx).")),
                ("pan_jitter", prop("integer", "Humanize pan jitter 0..64 around center (8xx when effect free).")),
                ("seed", prop("integer", "Random seed for humanize.")),
                ("swing_ticks", prop("integer", "Groove: delay odd rows 0..15 ticks (EDx).")),
                ("accent_every", prop("integer", "Groove: accent every N rows (0=off, default 4).")),
                ("accent_offset", prop("integer", "Groove: row offset in accent cycle.")),
                ("accent", prop("integer", "Groove: velocity delta -32..32.")),
                ("ghost_every", prop("integer", "Groove: ghost-note cycle length (0=off).")),
                ("ghost_offset", prop("integer", "Groove: row offset in ghost cycle.")),
                ("ghost_vel", prop("integer", "Groove: max ghost velocity 0..64.")),
                ("rows", prop("integer", "Row count for resize or shift for rotate.")),
                ("steps", prop("integer", "Euclidean total steps (default 16).")),
                ("hits", prop("integer", "Euclidean hit count.")),
                ("stride", prop("integer", "Row stride for euclidean (default 1).")),
                ("note", prop("string", "Note for euclidean hits (default C-4).")),
                ("ins", prop("integer", "1-based instrument for euclidean hits.")),
                ("vol", prop("integer", "Velocity 0..64 for euclidean hits.")),
            ],
            vec!["op"],
        ),
        tool_def(
            "edit_sample",
            "Edit a sample layer in-place: DC remove, auto-trim silence (trim_silence), crop, reverse, stereo tools (swap_channels, ms_encode, ms_decode, stereo_width, stereo_to_mono), fades, normalize, loop points, sample_map. Order: dc -> trim_silence -> trim_start/end -> reverse -> stereo ops -> fades -> normalize -> loop.",
            vec![
                ("slot", prop("integer", "1-based instrument slot.")),
                ("layer", prop("integer", "0-based sample layer (default 0).")),
                ("dc_remove", prop("boolean", "Remove DC offset.")),
                ("trim_silence", prop("boolean", "Auto-trim leading/trailing silence.")),
                ("trim_threshold", prop("number", "Auto-trim threshold ratio 0.0001..0.25 (default 0.002).")),
                ("trim_start", prop("integer", "Trim start frame (after auto-trim).")),
                ("trim_end", prop("integer", "Trim exclusive end frame (after auto-trim).")),
                ("reverse", prop("boolean", "Reverse sample PCM.")),
                ("swap_channels", prop("boolean", "Swap L/R stereo channels.")),
                ("ms_encode", prop("boolean", "Encode stereo L/R to Mid/Side (L=M, R=S).")),
                ("ms_decode", prop("boolean", "Decode Mid/Side back to L/R.")),
                ("stereo_width", prop("number", "Scale side signal 0.0..4.0 (0.75 narrow, 1.25 wide, stereo only).")),
                ("stereo_to_mono", prop("boolean", "Downmix stereo layer to mono.")),
                ("fade_in_frames", prop("integer", "Fade-in length in frames.")),
                ("fade_out_frames", prop("integer", "Fade-out length in frames.")),
                ("normalize", prop("boolean", "Normalize peak level.")),
                ("target_peak", prop("number", "Normalize target 0.05..1.0 (default 0.95).")),
                ("loop_mode", prop("string", "'none', 'forward', or 'pingpong'.")),
                ("loop_start", prop("integer", "Loop start frame.")),
                ("loop_length", prop("integer", "Loop length frames.")),
                ("sample_map", prop("array", "Optional [{ note:0..95, layer:0..N }] map overrides.")),
            ],
            vec!["slot"],
        ),
        tool_def(
            "slice_sample",
            "Detect transients in a sample (or start_frame..end_frame region), keep the strongest hits (max 16) and create a new pitch-compensated sliced instrument mapped from C-4 (stereo preserved).",
            vec![
                ("slot", prop("integer", "1-based source instrument slot.")),
                ("layer", prop("integer", "0-based source layer (default 0).")),
                ("start_frame", prop("integer", "Optional region start frame.")),
                ("end_frame", prop("integer", "Optional exclusive region end frame.")),
                ("max_slices", prop("integer", "Max slices 2..16 (default 16).")),
                ("dest_slot", prop("integer", "Optional empty 1-based destination instrument slot.")),
            ],
            vec!["slot"],
        ),
        tool_def(
            "render_to_sample",
            "Bounce a pattern, one isolated channel of a pattern, or the full song offline through the mixer into a new stereo sample (44.1 kHz default, 120 s cap). Destination new/empty slot or existing slot; optionally layer; undoable.",
            vec![
                ("scope", prop("string", "'pattern' (default), 'channel', or 'song'.")),
                ("pattern", prop("integer", "0-based pattern for pattern/channel scope (default 0).")),
                ("ch", prop("integer", "0-based channel for 'channel' scope.")),
                ("rate", prop("integer", "Sample rate Hz 8000..96000 (default 44100).")),
                ("max_seconds", prop("number", "Bounce length cap 1..120 s (default 30).")),
                ("normalize", prop("boolean", "Normalize peak to 0.95 (default false).")),
                ("dest_slot", prop("integer", "Optional 1-based destination instrument slot (empty to create new).")),
                ("as_layer", prop("boolean", "Append as a new layer instead of replacing (default false).")),
                ("name", prop("string", "Optional sample/instrument name (max 22 chars).")),
            ],
            vec![],
        ),
        tool_def(
            "remove_instruments",
            "Clear multiple instrument slots (samples, maps, envelopes, patches) in ONE undo step; pattern notes stay.",
            vec![("slots", prop("array", "1-based instrument slots to remove, e.g. [1,3,5]."))],
            vec!["slots"],
        ),
        tool_def(
            "set_groups",
            "Create or replace sidebar channel_groups and instrument_groups.",
            vec![
                ("channel_groups", prop("array", "[{ name, start, count, collapsed? }]")),
                ("instrument_groups", prop("array", "[{ name, start, count, collapsed? }]")),
            ],
            vec![],
        ),
        tool_def(
            "apply_master_fx_preset",
            "List or apply a built-in Master FX preset (omit 'preset' to list names).",
            vec![("preset", prop("string", "Preset name (case-insensitive substring)."))],
            vec![],
        ),
        tool_def(
            "export_stems",
            "Bounce individual active channel WAV stems into a directory. AI Assist asks the user to confirm file writes.",
            vec![
                ("dir", prop("string", "Output directory path.")),
                ("prefix", prop("string", "Filename prefix (default 'stem').")),
                ("rate", prop("integer", "Sample rate Hz (default 44100).")),
                ("duration", prop("number", "Max seconds (default 30).")),
            ],
            vec!["dir"],
        ),
        tool_def(
            "set_mixer",
            "Adjust the song's master_volume (0..200), limiter (enabled/ceiling_db), restart_pos and per-channel volume (0..200)/pan (0..255)/width (0..200)/mute/solo. Stored in .loomtrak (MIXS) in headless and live mode; global_volume and swing are live-GUI performance controls.",
            vec![
                ("global_volume", prop("integer", "Global volume 0..64 (--live only).")),
                ("master_volume", prop("integer", "Master volume 0..200 (default 100).")),
                ("swing", prop("integer", "Row-pair swing percent 20..80 (50=straight; --live only).")),
                ("restart_pos", prop("integer", "Song loop restart order.")),
                ("limiter_enabled", prop("boolean", "Master lookahead limiter on/off.")),
                ("limiter_ceiling_db", prop("number", "Limiter ceiling dB (e.g. -0.2, -1.0, -3.0, -6.0).")),
                (
                    "channels",
                    prop(
                        "array",
                        "[{ ch, volume?:0..200 (100=unity), pan?:0..255 (128=center), width?:0..200 (100=normal), mute?:bool, solo?:bool }]",
                    ),
                ),
            ],
            vec![],
        ),
        tool_def(
            "get_routing",
            "Inspect per-channel sends (Delay A / Reverb B), low-pass filter, sidechain ducking, send bus settings, automation lanes, macros and MIDI mappings.",
            vec![],
            vec![],
        ),
        tool_def(
            "set_routing",
            "Set per-channel send_a/send_b/filter/ducking, shared Delay/Reverb bus parameters and macro values/targets in one undo step.",
            vec![
                (
                    "channels",
                    prop(
                        "array",
                        "[{ ch, send_a?:0..100, send_b?:0..100, filter?:0..100 (100=open), duck_source?:0..N-1 | -1 | 'off', duck_depth?:0..100, duck_release?:10..2000 ms }]",
                    ),
                ),
                (
                    "buses",
                    prop(
                        "object",
                        "{ delay: { enabled, sync, div:0..5, ms:40..1500, feedback:0..92, tone:0..100, return_level:0..100 }, reverb: { enabled, size:0..100, damp:0..100, predelay:0..80, return_level:0..100 } }",
                    ),
                ),
                (
                    "macros",
                    prop(
                        "array",
                        "[{ index:0..7, value?:0..100, target?: 'none'|'mfx:0..11'|'send_a:ch'|'send_b:ch'|'filter:ch'|'return:0|1'|'duck:ch' }]",
                    ),
                ),
            ],
            vec![],
        ),
        tool_def(
            "set_automation",
            "Create or replace song-timeline automation envelopes (volume/pan/filter/PWM) as breakpoints over absolute song rows; one undo step.",
            vec![
                (
                    "lanes",
                    prop(
                        "array",
                        "[{ ch, param:'volume'|'pan'|'filter'|'pwm', points:[[row,value],...] or [{row,value},...] }]",
                    ),
                ),
                ("replace", prop("boolean", "Clear all existing lanes before adding (default false).")),
                ("clear", prop("boolean", "Remove all automation lanes.")),
            ],
            vec![],
        ),
        tool_def(
            "transport",
            "Live GUI playback & screen control (requires --live): play_song | play_pattern | stop | pause | jump_order | switch_screen | mute | solo | unsolo_all.",
            vec![
                ("action", prop("string", "play_song | play_pattern | stop | pause | jump_order | switch_screen | mute | solo | unsolo_all")),
                ("order", prop("integer", "Order slot for jump_order / play_song.")),
                ("pattern", prop("integer", "Pattern index for play_pattern.")),
                ("ch", prop("integer", "0-based channel for mute/solo.")),
                ("enabled", prop("boolean", "Optional explicit mute/solo state.")),
                ("screen", prop("string", "pattern | instrument | sample | song | matrix | grid | jam | vis")),
            ],
            vec!["action"],
        ),
        tool_def("undo", "Revert the last AI/GUI edit.", vec![], vec![]),
        tool_def("redo", "Re-apply the last undone edit (--live GUI mode).", vec![], vec![]),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_readable_note_names() {
        assert_eq!(parse_note_name("C-0"), Some(1));
        assert_eq!(parse_note_name("C-4"), Some(49));
        assert_eq!(parse_note_name("C4"), Some(49));
        assert_eq!(parse_note_name("F#3"), Some(43));
        assert_eq!(parse_note_name("Bb2"), Some(35));
        assert_eq!(parse_note_name("OFF"), Some(NOTE_OFF));
        assert_eq!(parse_note_name("..."), Some(0));
        assert_eq!(parse_note_name("Z9"), None);
    }

    #[test]
    fn agent_session_edits_scales_notes_and_undoes() {
        let mut s = AgentSession::from_new_song(4);
        let summary = s
            .call_tool(
                "set_song_meta",
                &Json::parse(r#"{"name":"MCP Test","bpm":128,"scale_root":"C","scale":"MINOR","scale_lock":true}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(summary.get("bpm").and_then(Json::as_i64), Some(128));

        // C#-4 (50) snaps down to C-4 (49) when scale lock is active.
        s.call_tool(
            "set_pattern_notes",
            &Json::parse(
                r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C#4","ins":1,"vol":64}]}"#,
            )
            .unwrap(),
        )
        .unwrap();
        let pat = s
            .call_tool("get_pattern", &Json::parse(r#"{"pattern":0}"#).unwrap())
            .unwrap();
        let evs = pat.get("events").and_then(Json::as_array).unwrap();
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].get("note").and_then(Json::as_str), Some("C-4"));

        // Undo reverts pattern edit cleanly.
        s.call_tool("undo", &Json::obj(vec![])).unwrap();
        let pat = s
            .call_tool("get_pattern", &Json::parse(r#"{"pattern":0}"#).unwrap())
            .unwrap();
        assert!(pat
            .get("events")
            .and_then(Json::as_array)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn matrix_slot_auto_extends_validates_before_undo_and_deletes_cleanly() {
        let mut s = AgentSession::from_new_song(4);
        assert_eq!(s.module.orders, vec![0]);

        // Create patterns 1, 2, 3 without appending to orders so auto-extend is exercised.
        for _ in 0..3 {
            s.call_tool(
                "create_pattern",
                &Json::parse(r#"{"add_to_order":false}"#).unwrap(),
            )
            .unwrap();
        }
        let undo_before = s.undo_depth();

        // Invalid pattern or lane ref must fail without pushing undo.
        assert!(s
            .call_tool(
                "set_matrix_slot",
                &Json::parse(r#"{"slot":1,"primary_pattern":99}"#).unwrap()
            )
            .is_err());
        assert!(s
            .call_tool(
                "set_matrix_slot",
                &Json::parse(r#"{"slot":1,"lanes":[{"ch":0,"ref":"bogus"}]}"#).unwrap()
            )
            .is_err());
        assert_eq!(s.undo_depth(), undo_before);
        assert_eq!(s.module.orders, vec![0]);

        // Auto-extend slots 1..=5 directly.
        for (slot, pat) in [(1, 1), (2, 2), (3, 1), (4, 3), (5, 3)] {
            s.call_tool(
                "set_matrix_slot",
                &Json::parse(&format!(r#"{{"slot":{slot},"primary_pattern":{pat}}}"#)).unwrap(),
            )
            .unwrap();
        }
        assert_eq!(s.module.orders, vec![0, 1, 2, 1, 3, 3]);

        // Add lane override on slot 3, then delete slot 1: override shifts to slot 2.
        s.call_tool(
            "set_matrix_slot",
            &Json::parse(r#"{"slot":3,"lanes":[{"ch":2,"ref":"off"}]}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(s.module.lane_ref(3, 2), LaneRef::Off);
        s.call_tool("delete_matrix_slot", &Json::parse(r#"{"slot":1}"#).unwrap())
            .unwrap();
        assert_eq!(s.module.orders, vec![0, 2, 1, 3, 3]);
        assert_eq!(s.module.lane_ref(2, 2), LaneRef::Off);

        // Replace full arrangement and clear overrides.
        s.call_tool(
            "set_matrix_orders",
            &Json::parse(r#"{"orders":[0,2,3]}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(s.module.orders, vec![0, 2, 3]);
        assert!(s.module.arranger.is_none());

        // Cannot empty orders or delete the last remaining slot.
        assert!(s
            .call_tool(
                "set_matrix_orders",
                &Json::parse(r#"{"orders":[]}"#).unwrap()
            )
            .is_err());
        s.call_tool(
            "set_matrix_orders",
            &Json::parse(r#"{"orders":[0]}"#).unwrap(),
        )
        .unwrap();
        assert!(s
            .call_tool("delete_matrix_slot", &Json::parse(r#"{"slot":0}"#).unwrap())
            .is_err());
    }

    #[test]
    fn analyze_audio_reports_bands_stereo_and_per_channel_levels() {
        let mut s = AgentSession::from_new_song(4);
        s.call_tool(
            "set_instrument_synth",
            &Json::parse(r#"{"slot":1,"preset":"Saw Bass"}"#).unwrap(),
        )
        .unwrap();
        s.call_tool(
            "set_pattern_notes",
            &Json::parse(
                r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C-2","ins":1,"vol":64}]}"#,
            )
            .unwrap(),
        )
        .unwrap();
        let low = s
            .call_tool("analyze_audio", &Json::parse(r#"{"seconds":1.0}"#).unwrap())
            .unwrap();
        assert!(low.get("peak_db").and_then(Json::as_f64).unwrap() > -60.0);
        assert!(low.get("crest_factor_db").and_then(Json::as_f64).is_some());
        assert!(low
            .get("stereo_correlation")
            .and_then(Json::as_f64)
            .is_some());
        assert!(low.get("stereo_width").and_then(Json::as_f64).is_some());
        let bands_pct = low.get("bands_pct").unwrap();
        assert!(bands_pct.get("bass").and_then(Json::as_f64).is_some());
        assert!(low.get("bands_db").and_then(|b| b.get("sub")).is_some());
        let chs = low.get("channels").and_then(Json::as_array).unwrap();
        assert_eq!(chs.len(), 4);
        assert_eq!(chs[0].get("active").and_then(Json::as_bool), Some(true));
        let low_centroid = low
            .get("spectral_centroid_hz")
            .and_then(Json::as_f64)
            .unwrap();

        // Higher note should produce a noticeably brighter spectral centroid.
        let mut s_hi = AgentSession::from_new_song(4);
        s_hi.call_tool(
            "set_instrument_synth",
            &Json::parse(r#"{"slot":1,"preset":"Saw Bass"}"#).unwrap(),
        )
        .unwrap();
        s_hi.call_tool(
            "set_pattern_notes",
            &Json::parse(
                r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C-6","ins":1,"vol":64}]}"#,
            )
            .unwrap(),
        )
        .unwrap();
        let hi = s_hi
            .call_tool("analyze_audio", &Json::parse(r#"{"seconds":1.0}"#).unwrap())
            .unwrap();
        let hi_centroid = hi
            .get("spectral_centroid_hz")
            .and_then(Json::as_f64)
            .unwrap();
        assert!(
            hi_centroid > low_centroid,
            "expected C-6 centroid ({hi_centroid}) > C-2 centroid ({low_centroid})"
        );
    }

    #[test]
    fn sound_shaping_tools_edit_loom3_instrument_and_sid_patches() {
        let mut s = AgentSession::from_new_song(4);
        let acid = s
            .call_tool("create_loom3_acid", &Json::obj(vec![]))
            .unwrap();
        let slot = acid.get("instrument_slot").and_then(Json::as_i64).unwrap();
        let tuned = s
            .call_tool(
                "set_loom3_params",
                &Json::parse(&format!(
                    r#"{{"slot":{slot},"waveform":"square","cutoff":28,"resonance":84,"env_mod":90,"decay":42,"accent":75,"drive":55}}"#
                ))
                .unwrap(),
            )
            .unwrap();
        let l3 = tuned.get("loom3").unwrap();
        assert_eq!(l3.get("waveform").and_then(Json::as_str), Some("square"));
        assert_eq!(l3.get("cutoff").and_then(Json::as_i64), Some(28));
        assert_eq!(l3.get("resonance").and_then(Json::as_i64), Some(84));

        // Tweak mix fields on the LOOM3 slot without losing its patch.
        let mixed = s
            .call_tool(
                "set_instrument_params",
                &Json::parse(&format!(r#"{{"slot":{slot},"volume":52,"panning":110}}"#)).unwrap(),
            )
            .unwrap();
        assert_eq!(mixed.get("volume").and_then(Json::as_i64), Some(52));
        assert_eq!(mixed.get("panning").and_then(Json::as_i64), Some(110));
        assert_eq!(
            mixed
                .get("loom3")
                .and_then(|x| x.get("cutoff"))
                .and_then(Json::as_i64),
            Some(28)
        );

        // Shape a Sound Lab synth slot.
        s.call_tool(
            "set_instrument_synth",
            &Json::parse(r#"{"slot":3,"preset":"Saw Bass"}"#).unwrap(),
        )
        .unwrap();
        let shaped = s
            .call_tool(
                "set_instrument_params",
                &Json::parse(r#"{"slot":3,"brightness":12,"decay_pct":60}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(
            shaped
                .get("synth")
                .and_then(|x| x.get("brightness"))
                .and_then(Json::as_i64),
            Some(12)
        );

        // Create and edit a live SID patch.
        let sid_res = s
            .call_tool(
                "set_sid_patch",
                &Json::parse(
                    r#"{"slot":4,"name":"Acid SID","waveform":3,"pulse_width":25,"attack":1,"decay":6,"sustain":4,"release":3,"cutoff":900,"resonance":12,"filter_mode":1}"#,
                )
                .unwrap(),
            )
            .unwrap();
        let sid = sid_res.get("sid").unwrap();
        assert_eq!(sid.get("waveform").and_then(Json::as_i64), Some(3));
        assert_eq!(sid.get("cutoff").and_then(Json::as_i64), Some(900));
        assert_eq!(sid.get("resonance").and_then(Json::as_i64), Some(12));
    }

    #[test]
    fn list_effects_and_import_sample_work_cleanly() {
        let mut s = AgentSession::from_new_song(4);
        let all_fx = s.call_tool("list_effects", &Json::obj(vec![])).unwrap();
        let arr = all_fx.as_array().unwrap();
        assert!(arr.len() >= 25);
        assert!(arr
            .iter()
            .any(|e| e.get("code").and_then(Json::as_str) == Some("Z")));
        assert!(arr
            .iter()
            .any(|e| e.get("code").and_then(Json::as_str) == Some("Y")));

        let only_z = s
            .call_tool("list_effects", &Json::parse(r#"{"code":"z"}"#).unwrap())
            .unwrap();
        assert_eq!(only_z.as_array().unwrap().len(), 1);

        // Missing file must fail without pushing undo.
        let undo_before = s.undo_depth();
        assert!(s
            .call_tool(
                "import_sample",
                &Json::parse(r#"{"slot":1,"path":"/tmp/does_not_exist_loomtrak.wav"}"#).unwrap()
            )
            .is_err());
        assert_eq!(s.undo_depth(), undo_before);

        // Write a real temp WAV and import it with forward looping.
        let path =
            std::env::temp_dir().join(format!("loomtrak_mcp_imp_{}.wav", std::process::id()));
        let pcm: Vec<f32> = (0..1024).map(|i| (i as f32 * 0.1).sin() * 0.5).collect();
        crate::wav::write_wav_mono(&path, 44_100, &pcm).unwrap();
        let res = s
            .call_tool(
                "import_sample",
                &Json::parse(&format!(
                    r#"{{"slot":1,"path":"{}","name":"AI Sine","loop_mode":"forward","volume":50,"panning":140}}"#,
                    path.to_string_lossy().replace('\\', "\\\\")
                ))
                .unwrap(),
            )
            .unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(res.get("frames").and_then(Json::as_i64), Some(1024));
        assert_eq!(res.get("loop_mode").and_then(Json::as_str), Some("forward"));
        assert_eq!(s.module.instruments[0].samples[0].volume, 50);
        assert_eq!(s.module.instruments[0].samples[0].panning, 140);
    }

    #[test]
    fn set_song_meta_rejects_bad_scale_without_partial_mutation_or_undo() {
        let mut s = AgentSession::from_new_song(4);
        s.call_tool(
            "set_pattern_notes",
            &Json::parse(r#"{"pattern":0,"events":[{"row":0,"ch":3,"note":"C-4","ins":1}]}"#)
                .unwrap(),
        )
        .unwrap();
        let undo_before = s.undo_depth();
        let summary = s.get_song_summary();
        let before_name = summary
            .get("name")
            .and_then(Json::as_str)
            .unwrap()
            .to_string();
        let err = s
            .call_tool(
                "set_song_meta",
                &Json::parse(r#"{"channels":2,"scale":"BOGUS","name":"Should Not Apply"}"#)
                    .unwrap(),
            )
            .unwrap_err();
        assert!(err.contains("unknown scale"), "{err}");
        assert_eq!(s.module.channels, 4);
        assert_eq!(s.module.name, before_name);
        assert_eq!(s.module.patterns[0].get(0, 3, 4).note, 49);
        assert_eq!(s.undo_depth(), undo_before);
    }

    #[test]
    fn import_sample_layer_respects_capacity_and_legacy_sid_slots() {
        let mut s = AgentSession::from_new_song(2);
        let path =
            std::env::temp_dir().join(format!("loomtrak_mcp_layer_{}.wav", std::process::id()));
        crate::wav::write_wav_mono(&path, 44_100, &[0.1, -0.1, 0.2, -0.2]).unwrap();
        let path_json = path.to_string_lossy().replace('\\', "\\\\");

        // A legacy SID-only instrument must not be silently replaced by a
        // sample import with layer:true.
        s.call_tool(
            "set_sid_patch",
            &Json::parse(r#"{"slot":2,"name":"Legacy SID","waveform":1}"#).unwrap(),
        )
        .unwrap();
        let undo_before = s.undo_depth();
        let err = s
            .call_tool(
                "import_sample",
                &Json::parse(&format!(
                    r#"{{"slot":2,"path":"{path_json}","layer":true}}"#
                ))
                .unwrap(),
            )
            .unwrap_err();
        assert!(err.contains("legacy SID"), "{err}");
        assert!(s.module.instruments[1].sid.is_some());
        assert_eq!(s.module.instruments[1].name, "Legacy SID");
        assert_eq!(s.undo_depth(), undo_before);

        // A full 16-layer instrument rejects another layer before pushing undo.
        for _ in 0..MAX_SAMPLES_PER_INSTRUMENT {
            s.module.instruments[0]
                .samples
                .push(crate::model::Sample::default());
        }
        let undo_before = s.undo_depth();
        let err = s
            .call_tool(
                "import_sample",
                &Json::parse(&format!(
                    r#"{{"slot":1,"path":"{path_json}","layer":true}}"#
                ))
                .unwrap(),
            )
            .unwrap_err();
        assert!(err.contains("maximum of 16 layers"), "{err}");
        assert_eq!(
            s.module.instruments[0].samples.len(),
            MAX_SAMPLES_PER_INSTRUMENT
        );
        assert_eq!(s.undo_depth(), undo_before);
        let _ = std::fs::remove_file(&path);
    }
}
