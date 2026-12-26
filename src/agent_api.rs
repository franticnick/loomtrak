//! Shared music-semantic JSON tool layer for AI agents and MCP servers.
//!
//! Designed around readable musical concepts (`"C-3"`, `"F#4"`, `"OFF"`, scale
//! names, synth preset names, Matrix slots, Master FX knobs) rather than raw XM
//! bytes. Every mutating tool pushes a labeled undo snapshot so changes are
//! always safely reversible.

use std::path::PathBuf;

use crate::engine::{render_module, Engine};
use crate::grid;
use crate::json::Json;
use crate::model::{
    effect_from_char, effect_to_char, note_to_string, CustomScale, Instrument, LaneRef, Module,
    Pattern, JAM_ROOT_NAMES, JAM_SCALES, MAX_CHANNELS, MAX_CUSTOM_SCALES, MAX_INSTRUMENTS,
    MAX_PATTERNS, MAX_ROWS, NOTE_OFF,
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
}

impl AgentSession {
    pub fn new(module: Module) -> Self {
        Self {
            module,
            undo_stack: Vec::new(),
        }
    }

    pub fn from_new_song(channels: usize) -> Self {
        Self::new(Module::new(channels.clamp(2, MAX_CHANNELS)))
    }

    fn push_undo(&mut self, label: impl Into<String>) {
        if self.undo_stack.len() >= MAX_UNDO {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push((label.into(), self.module.clone()));
    }

    /// Execute a tool by name with JSON object arguments.
    pub fn call_tool(&mut self, name: &str, args: &Json) -> Result<Json, String> {
        match name {
            "get_song_summary" => Ok(self.get_song_summary()),
            "list_scales" => Ok(self.list_scales()),
            "list_instruments" => Ok(self.list_instruments(args)),
            "list_presets" => Ok(self.list_presets(args)),
            "get_pattern" => self.get_pattern(args),
            "get_matrix_orders" => Ok(self.get_matrix_orders()),
            "get_master_fx" => Ok(self.get_master_fx()),
            "analyze_audio" => self.analyze_audio(args),
            "new_song" => self.new_song(args),
            "load_song" => self.load_song(args),
            "save_song" => self.save_song(args),
            "set_song_meta" => self.set_song_meta(args),
            "add_custom_scale" => self.add_custom_scale(args),
            "create_pattern" => self.create_pattern(args),
            "set_pattern_notes" => self.set_pattern_notes(args),
            "set_matrix_slot" => self.set_matrix_slot(args),
            "set_matrix_orders" => self.set_matrix_orders(args),
            "delete_matrix_slot" => self.delete_matrix_slot(args),
            "create_grid_kit" => self.create_grid_kit(args),
            "create_loom3_acid" => self.create_loom3_acid(args),
            "generate_acid_line" => self.generate_acid_line(args),
            "set_instrument_synth" => self.set_instrument_synth(args),
            "set_master_fx" => self.set_master_fx(args),
            "export_wav" => self.export_wav(args),
            "export_mod" => self.export_mod(args),
            "undo" => self.undo(),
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
            out.push(Json::obj(vec![
                ("slot", Json::int((i + 1) as i64)),
                ("name", Json::str(&ins.name)),
                ("samples", Json::int(ins.samples.len() as i64)),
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
        let mut out = Vec::new();
        for i in 0..preset_count() {
            let info = preset_info(i);
            let cat = format!("{:?}", info.model);
            if let Some(q) = filter.as_deref() {
                if !info.name.to_ascii_lowercase().contains(q)
                    && !cat.to_ascii_lowercase().contains(q)
                {
                    continue;
                }
            }
            out.push(Json::obj(vec![
                ("index", Json::int(i as i64)),
                ("name", Json::str(info.name)),
                ("model", Json::str(cat)),
            ]));
        }
        Json::Array(out)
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
                    fields.push(("vol", Json::int(cell.volume as i64)));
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

    fn get_master_fx(&self) -> Json {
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
        let max_frames = (seconds * rate as f64) as usize;
        let ch_count = self.module.channels.min(MAX_CHANNELS);

        // Single offline render pass capturing overall stereo stats + per-channel VU.
        let mut eng = Engine::new(self.module.clone(), rate);
        eng.stop_at_end = true;
        eng.play_song(0, 0);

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
        self.push_undo("AI: set song metadata");
        if let Some(name) = args.get("name").and_then(Json::as_str) {
            self.module.name = name.chars().take(20).collect();
        }
        if let Some(bpm) = args.get("bpm").and_then(Json::as_u64) {
            self.module.bpm = (bpm as u16).clamp(32, 255);
        }
        if let Some(speed) = args.get("speed").and_then(Json::as_u64) {
            self.module.speed = (speed as u16).clamp(1, 31);
        }
        if let Some(linear) = args.get("linear").and_then(Json::as_bool) {
            self.module.set_linear(linear);
        }
        if let Some(ch) = args.get("channels").and_then(Json::as_usize) {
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
            }
        }
        if let Some(l) = args.get("scale_lock").and_then(Json::as_bool) {
            lock = l;
            scale_touched = true;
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

    fn set_pattern_notes(&mut self, args: &Json) -> Result<Json, String> {
        let pat_idx = args
            .get("pattern")
            .and_then(Json::as_usize)
            .unwrap_or_else(|| self.module.pattern_for_order(0));
        if pat_idx >= self.module.patterns.len() {
            return Err(format!("pattern {pat_idx} not found"));
        }
        let events = args
            .get("events")
            .and_then(Json::as_array)
            .ok_or("missing 'events' array")?;
        let snap = args
            .get("snap_to_scale")
            .and_then(Json::as_bool)
            .unwrap_or(self.module.scale_snaps());
        let channels = self.module.channels;
        self.push_undo("AI: edit pattern notes");

        if let Some(clear_arr) = args.get("clear_channels").and_then(Json::as_array) {
            let pat = &mut self.module.patterns[pat_idx];
            for ch_val in clear_arr {
                if let Some(ch) = ch_val.as_usize() {
                    if ch < channels {
                        for r in 0..pat.rows {
                            if let Some(cell) = pat.get_mut(r, ch, channels) {
                                *cell = Default::default();
                            }
                        }
                    }
                }
            }
        }

        let mut written = 0usize;
        for ev in events {
            let Some(row) = ev.get("row").and_then(Json::as_usize) else {
                continue;
            };
            let Some(ch) = ev.get("ch").and_then(Json::as_usize) else {
                continue;
            };
            if ch >= channels || row >= self.module.patterns[pat_idx].rows {
                continue;
            }
            let note_opt = if let Some(s) = ev.get("note").and_then(Json::as_str) {
                let raw = parse_note_name(s).ok_or_else(|| format!("invalid note name '{s}'"))?;
                let snapped = if snap && (1..=96).contains(&raw) {
                    crate::model::snap_note_to_mask(
                        raw,
                        self.module.scale_root_pc(),
                        self.module.scale_mask(),
                    )
                } else {
                    raw
                };
                Some(snapped)
            } else {
                ev.get("note").and_then(Json::as_u64).map(|n| n as u8)
            };
            let ins_opt = ev
                .get("ins")
                .and_then(Json::as_u64)
                .map(|v| (v as u8).min(128));
            let vol_opt = ev.get("vol").and_then(Json::as_u64).map(|v| v as u8);
            let fx_opt = ev
                .get("fx")
                .and_then(Json::as_str)
                .and_then(|s| s.chars().next())
                .and_then(effect_from_char);
            let param_opt = ev.get("param").and_then(Json::as_u64).map(|v| v as u8);
            if let Some(cell) = self.module.patterns[pat_idx].get_mut(row, ch, channels) {
                if let Some(n) = note_opt {
                    cell.note = n;
                }
                if let Some(i) = ins_opt {
                    cell.instrument = i;
                }
                if let Some(v) = vol_opt {
                    cell.volume = v;
                }
                if let Some(fx) = fx_opt {
                    cell.effect = fx;
                }
                if let Some(p) = param_opt {
                    cell.param = p;
                }
                written += 1;
            }
        }
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("pattern", Json::int(pat_idx as i64)),
            ("written", Json::int(written as i64)),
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
        let kit_idx = args
            .get("kit_index")
            .and_then(Json::as_usize)
            .unwrap_or(0)
            .min(crate::drumsynth::KITS.len() - 1);
        let base_ch = args.get("base_channel").and_then(Json::as_usize);
        self.push_undo("AI: create GRID kit");
        let idx = grid::create_from_kit(&mut self.module, kit_idx, base_ch)?;
        Ok(Json::obj(vec![
            ("grid_index", Json::int(idx as i64)),
            ("kit", Json::str(crate::drumsynth::KITS[kit_idx].name)),
            ("channels", Json::int(self.module.channels as i64)),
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
        Ok(Json::obj(vec![
            ("grid_index", Json::int(idx as i64)),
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
        let buf = render_module(&self.module, rate, duration);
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
        Ok(Json::obj(vec![
            ("undone", Json::str(label)),
            ("undo_depth", Json::int(self.undo_stack.len() as i64)),
        ]))
    }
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
            "List instruments (slot, name, sample/SID/acid flags).",
            vec![(
                "only_used",
                prop("boolean", "Skip empty slots (default true)."),
            )],
            vec![],
        ),
        tool_def(
            "list_presets",
            "Search built-in Sound Lab synth/drum presets.",
            vec![("query", prop("string", "Optional case-insensitive filter."))],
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
            "analyze_audio",
            "Render offline audio and return peak/RMS/crest dB, DC offset, clips, stereo width/correlation, 6-band FFT energy (sub/bass/low_mid/mid/high_mid/air), spectral centroid, and per-channel levels.",
            vec![
                (
                    "seconds",
                    prop("number", "Max seconds to render (0.5..30, default 8)."),
                ),
                ("rate", prop("integer", "Sample rate Hz (default 44100).")),
            ],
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
            "load_song",
            "Load a .loomtrak, .xm, .mod, .s3m, .it, or .sid file.",
            vec![("path", prop("string", "File path to open."))],
            vec!["path"],
        ),
        tool_def(
            "save_song",
            "Save current song as .loomtrak (lossless) or .xm.",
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
            "Write notes/FX into a pattern using readable note names (C-3, F#4, OFF).",
            vec![
                ("pattern", prop("integer", "Pattern index.")),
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
                    prop("boolean", "Snap written notes to the song scale."),
                ),
                (
                    "events",
                    Json::obj(vec![
                        ("type", Json::str("array")),
                        (
                            "description",
                            Json::str("Objects with row, ch, note?, ins?, vol?, fx?, param?."),
                        ),
                    ]),
                ),
            ],
            vec!["events"],
        ),
        tool_def(
            "set_matrix_slot",
            "Set primary pattern or per-channel overrides on a song Matrix slot (auto-extends orders up to 256 if slot >= length).",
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
            "Replace the full song Matrix/order sequence in one call.",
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
            "Delete a song Matrix/order slot (shifts lane overrides; keeps at least 1 slot).",
            vec![("slot", prop("integer", "0-based order slot to delete."))],
            vec!["slot"],
        ),
        tool_def(
            "create_grid_kit",
            "Attach a built-in drum kit GRID (0=BOOM, 1=CHIP, 2=TRAP, 3=BREAK, 4=LO-FI).",
            vec![
                ("kit_index", prop("integer", "Kit index 0..4.")),
                (
                    "base_channel",
                    prop("integer", "Optional 0-based start channel."),
                ),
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
            "set_master_fx",
            "Configure the retro Master FX bus (Drive/Crush, Delay, Reverb).",
            vec![
                ("enabled", prop("boolean", "Master FX on/off.")),
                ("drive_on", prop("boolean", "Drive stage on/off.")),
                ("drive", prop("integer", "Drive 0..100.")),
                ("delay_on", prop("boolean", "Delay stage on/off.")),
                ("delay_mix", prop("integer", "Delay mix 0..100.")),
                ("reverb_on", prop("boolean", "Reverb stage on/off.")),
                ("reverb_mix", prop("integer", "Reverb mix 0..100.")),
            ],
            vec![],
        ),
        tool_def(
            "export_wav",
            "Render and save a 16-bit stereo WAV.",
            vec![
                ("path", prop("string", "Output .wav path.")),
                ("rate", prop("integer", "Sample rate Hz.")),
                ("duration", prop("number", "Max seconds.")),
            ],
            vec!["path"],
        ),
        tool_def(
            "export_mod",
            "Export current song as a 4-channel ProTracker MOD.",
            vec![("path", prop("string", "Output .mod path."))],
            vec!["path"],
        ),
        tool_def("undo", "Revert the last AI edit.", vec![], vec![]),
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
        let undo_before = s.undo_stack.len();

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
        assert_eq!(s.undo_stack.len(), undo_before);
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
}
