//! Read-only inspection and audio-analysis tools for `AgentSession`:
//! song summary, scale/preset/effect listings, pattern/order lookup,
//! Master FX state, and the single-pass offline audio analysis tool.

use crate::agent_api::{instrument_hex_label, AgentSession};
use crate::engine::Engine;
use crate::grid;
use crate::json::Json;
use crate::model::{effect_to_char, note_to_string, LaneRef, JAM_ROOT_NAMES, MAX_CHANNELS};
use crate::synth::preset_count;
use crate::ui::visualizer::fft_in_place;

impl AgentSession {
    pub(crate) fn get_song_summary(&self) -> Json {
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
            ("undo_depth", Json::int(self.undo_depth() as i64)),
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

    pub(crate) fn list_scales(&self) -> Json {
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

    pub(crate) fn list_instruments(&self, args: &Json) -> Json {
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
                ("slot_hex", Json::str(instrument_hex_label(i + 1))),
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

    pub(crate) fn list_presets(&self, args: &Json) -> Json {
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

    pub(crate) fn list_effects(&self, args: &Json) -> Json {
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

    pub(crate) fn get_pattern(&self, args: &Json) -> Result<Json, String> {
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
                    fields.push((
                        "ins_hex",
                        Json::str(instrument_hex_label(cell.instrument as usize)),
                    ));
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

    pub(crate) fn get_matrix_orders(&self) -> Json {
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

    pub(crate) fn analyze_audio(&self, args: &Json) -> Result<Json, String> {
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
}

impl AgentSession {
    pub(crate) fn analyze_mix(&mut self, args: &Json) -> Result<Json, String> {
        let opts = self.analysis_opts(args, 15.0);
        crate::mix_analysis::analyze_mix(&self.module, &self.mix, opts)
    }
    pub(crate) fn analyze_spectrum(&mut self, args: &Json) -> Result<Json, String> {
        let opts = self.analysis_opts(args, 15.0);
        crate::mix_analysis::analyze_spectrum(&self.module, &self.mix, opts)
    }
    pub(crate) fn analyze_masking(&mut self, args: &Json) -> Result<Json, String> {
        let opts = self.analysis_opts(args, 6.0);
        crate::mix_analysis::analyze_masking(&self.module, &self.mix, opts)
    }
    pub(crate) fn analyze_clipping(&mut self, args: &Json) -> Result<Json, String> {
        let opts = self.analysis_opts(args, 15.0);
        crate::mix_analysis::analyze_clipping(&self.module, &self.mix, opts)
    }
    pub(crate) fn compare_stems_tool(&mut self, args: &Json) -> Result<Json, String> {
        let opts = self.analysis_opts(args, 15.0);
        crate::mix_analysis::compare_stems(&self.module, &self.mix, opts)
    }
    pub(crate) fn analyze_arrangement(&mut self, args: &Json) -> Result<Json, String> {
        let opts = self.analysis_opts(args, 60.0);
        crate::mix_analysis::analyze_arrangement(&self.module, &self.mix, opts)
    }
}

#[cfg(test)]
mod tests {
    use crate::agent_tools_test_support::{demo_session, jf};
    use crate::json::Json;

    #[test]
    fn analysis_tools_are_deterministic_read_only_and_return_feedback() {
        let mut s = demo_session();
        let undo_before = s.undo_depth();
        let mix = s
            .call_tool("analyze_mix", &Json::parse(r#"{"seconds":0.5}"#).unwrap())
            .unwrap();
        for key in [
            "peak_db",
            "true_peak_db",
            "rms_db",
            "crest_factor_db",
            "lufs_integrated",
            "lufs_momentary_max",
            "lufs_short_term_max",
            "stereo_correlation",
            "stereo_width",
            "spectral_centroid_hz",
            "spectral_rolloff85_hz",
            "spectral_flatness",
        ] {
            assert!(jf(&mix, key).is_finite(), "missing {key}: {mix:?}");
        }
        assert!(jf(&mix, "lufs_integrated") > -60.0);
        assert!(mix.get("bands_pct").and_then(|b| b.get("sub")).is_some());
        assert!(mix
            .get("clipping")
            .and_then(|c| c.get("raw_over_frames"))
            .is_some());
        let fb = mix.get("feedback").and_then(Json::as_array).unwrap();
        assert!(!fb.is_empty());
        let first = &fb[0];
        assert!(first.get("code").and_then(Json::as_str).is_some());
        assert!(first.get("severity").and_then(Json::as_str).is_some());
        assert!(first.get("message").and_then(Json::as_str).is_some());

        let spec = s
            .call_tool(
                "analyze_spectrum",
                &Json::parse(r#"{"seconds":0.5}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(
            spec.get("third_octave")
                .and_then(Json::as_array)
                .unwrap()
                .len(),
            30
        );
        assert!(
            spec.get("top_peaks")
                .and_then(Json::as_array)
                .unwrap()
                .len()
                <= 5
        );

        let mask = s
            .call_tool(
                "analyze_masking",
                &Json::parse(r#"{"seconds":0.4}"#).unwrap(),
            )
            .unwrap();
        assert!(mask.get("channels").and_then(Json::as_array).unwrap().len() >= 2);
        assert_eq!(mask.get("pairs").and_then(Json::as_array).unwrap().len(), 1);

        let clip = s
            .call_tool(
                "analyze_clipping",
                &Json::parse(r#"{"seconds":0.4}"#).unwrap(),
            )
            .unwrap();
        assert!(clip
            .get("clipping")
            .and_then(|c| c.get("limiter_hits"))
            .is_some());
        assert!(clip.get("raw_limiter_bypassed").is_some());

        let stems = s
            .call_tool("compare_stems", &Json::parse(r#"{"seconds":0.4}"#).unwrap())
            .unwrap();
        assert_eq!(
            stems
                .get("sum_vs_premaster")
                .and_then(|v| v.get("matches"))
                .and_then(Json::as_bool),
            Some(true),
            "{stems:?}"
        );
        assert!(stems.get("master_vs_premaster").is_some());
        assert!(!stems
            .get("stems")
            .and_then(Json::as_array)
            .unwrap()
            .is_empty());

        let arr = s
            .call_tool(
                "analyze_arrangement",
                &Json::parse(r#"{"seconds":0.5}"#).unwrap(),
            )
            .unwrap();
        let detail = arr.get("order_detail").and_then(Json::as_array).unwrap();
        assert_eq!(detail.len(), 1);
        assert_eq!(detail[0].get("notes").and_then(Json::as_i64), Some(2));

        let mixer = s.call_tool("get_mixer_state", &Json::obj(vec![])).unwrap();
        assert_eq!(
            mixer.get("limiter_enabled").and_then(Json::as_bool),
            Some(true)
        );
        let guide = s.call_tool("get_agent_guide", &Json::obj(vec![])).unwrap();
        assert!(
            guide
                .get("workflow")
                .and_then(Json::as_array)
                .unwrap()
                .len()
                >= 5
        );
        assert!(guide.get("rules").and_then(Json::as_array).unwrap().len() >= 5);
        assert!(guide
            .get("suggested_next")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap_or("").contains("analyze_mix")));
        assert_eq!(
            guide
                .get("current_state")
                .and_then(|c| c.get("notes"))
                .and_then(Json::as_i64),
            Some(2)
        );

        // Determinism and no undo/module side effects.
        let again = s
            .call_tool("analyze_mix", &Json::parse(r#"{"seconds":0.5}"#).unwrap())
            .unwrap();
        assert_eq!(mix.to_json_string(), again.to_json_string());
        assert_eq!(s.undo_depth(), undo_before);
    }
}
