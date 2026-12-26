//! Extended music-semantic MCP tools for `AgentSession`:
//! - Envelopes & vibrato (`set_instrument_envelope`)
//! - Pattern cloning & bulk musical transforms (`clone_pattern`, `transform_pattern`)
//! - Sample editing & multisample mapping (`edit_sample`)
//! - Channel & instrument groups (`set_groups`)
//! - Master FX presets (`apply_master_fx_preset`)
//! - Per-channel WAV stem export (`export_stems`)
//! - Live mixer/limiter/transport schema stubs (`set_mixer`, `transport`, `redo`)

use std::path::PathBuf;

use crate::agent_api::{parse_note_name, AgentSession};
use crate::engine::Engine;
use crate::json::Json;
use crate::master_fx::master_fx_presets;
use crate::model::{
    snap_note_to_mask, transpose_note_in_scale_mask, ChannelGroup, Envelope, EnvelopeFlag,
    InstrumentGroup, LoopType, Vibrato, MAX_CHANNELS, MAX_INSTRUMENTS, MAX_PATTERNS, MAX_ROWS,
};
use crate::wav::WavStreamWriter;

impl AgentSession {
    pub(crate) fn set_instrument_envelope(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args
            .get("slot")
            .and_then(Json::as_usize)
            .ok_or("missing 1-based 'slot'")?;
        if slot == 0 || slot > MAX_INSTRUMENTS {
            return Err(format!("slot must be 1..={MAX_INSTRUMENTS}"));
        }
        self.push_undo("AI: edit instrument envelope");
        let ins = &mut self.module.instruments[slot - 1];
        if let Some(ev) = args.get("vol_env") {
            apply_envelope_json(&mut ins.vol_env, ev)?;
        }
        if let Some(pv) = args.get("pan_env") {
            apply_envelope_json(&mut ins.pan_env, pv)?;
        }
        if let Some(vib) = args.get("vibrato") {
            apply_vibrato_json(&mut ins.vibrato, vib);
        }
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("slot", Json::int(slot as i64)),
            ("vol_env", envelope_to_json(&ins.vol_env)),
            ("pan_env", envelope_to_json(&ins.pan_env)),
            (
                "vibrato",
                Json::obj(vec![
                    ("kind", Json::int(ins.vibrato.kind as i64)),
                    ("sweep", Json::int(ins.vibrato.sweep as i64)),
                    ("depth", Json::int(ins.vibrato.depth as i64)),
                    ("rate", Json::int(ins.vibrato.rate as i64)),
                ]),
            ),
        ]))
    }

    pub(crate) fn clone_pattern(&mut self, args: &Json) -> Result<Json, String> {
        if self.module.patterns.len() >= MAX_PATTERNS {
            return Err(format!("pattern limit ({MAX_PATTERNS}) reached"));
        }
        let src = args
            .get("source")
            .and_then(Json::as_usize)
            .unwrap_or_else(|| self.module.pattern_for_order(0));
        let Some(pat) = self.module.pattern_at(src).cloned() else {
            return Err(format!("source pattern {src} not found"));
        };
        let add_to_order = args
            .get("add_to_order")
            .and_then(Json::as_bool)
            .unwrap_or(true);
        let insert_at = args.get("insert_at").and_then(Json::as_usize);
        self.push_undo("AI: clone pattern");
        let new_idx = self.module.patterns.len();
        let rows = pat.rows;
        let channels = self.module.channels;
        self.module.patterns.push(pat);
        if let Some(at) = insert_at {
            let pos = at
                .min(self.module.orders.len())
                .min(crate::model::MAX_ORDERS - 1);
            if self.module.orders.len() < crate::model::MAX_ORDERS {
                self.module.orders.insert(pos, new_idx as u16);
                self.module.arranger_insert_slot(pos, None);
                self.module.sanitize_arranger();
            }
        } else if add_to_order && self.module.orders.len() < crate::model::MAX_ORDERS {
            self.module.orders.push(new_idx as u16);
            self.module.arranger_sync();
        }
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("source", Json::int(src as i64)),
            ("pattern", Json::int(new_idx as i64)),
            ("rows", Json::int(rows as i64)),
            ("channels", Json::int(channels as i64)),
            ("orders", Json::int(self.module.orders.len() as i64)),
        ]))
    }

    pub(crate) fn transform_pattern(&mut self, args: &Json) -> Result<Json, String> {
        let pat_idx = args
            .get("pattern")
            .and_then(Json::as_usize)
            .unwrap_or_else(|| self.module.pattern_for_order(0));
        if pat_idx >= self.module.patterns.len() {
            return Err(format!("pattern {pat_idx} not found"));
        }
        let op = args
            .get("op")
            .and_then(Json::as_str)
            .ok_or(
                "missing 'op' (transpose|scale_velocity|humanize|rotate|clear|euclidean|resize)",
            )?
            .trim()
            .to_ascii_lowercase();
        let ch_arg = args.get("ch").and_then(Json::as_usize);
        let chs_arg = args.get("channels").and_then(Json::as_array);
        let ch_selection: Option<Vec<usize>> = match (ch_arg, chs_arg) {
            (Some(_), Some(_)) => return Err("use either 'ch' or 'channels', not both".into()),
            (Some(ch), None) => {
                if ch >= self.module.channels {
                    return Err(format!("channel {ch} out of range"));
                }
                Some(vec![ch])
            }
            (None, Some(arr)) => {
                let mut list = Vec::new();
                for item in arr {
                    let ch = item
                        .as_usize()
                        .ok_or("'channels' must be an array of 0-based channel indices")?;
                    if ch >= self.module.channels {
                        return Err(format!("channel {ch} out of range"));
                    }
                    if !list.contains(&ch) {
                        list.push(ch);
                    }
                }
                if list.is_empty() {
                    return Err("'channels' must contain at least one channel".into());
                }
                Some(list)
            }
            (None, None) => None,
        };
        let rows_now = self.module.patterns[pat_idx].rows;
        let row_start = args
            .get("row_start")
            .and_then(Json::as_usize)
            .unwrap_or(0)
            .min(rows_now);
        let row_end = args
            .get("row_end")
            .and_then(Json::as_usize)
            .unwrap_or(rows_now)
            .min(rows_now);
        let ch_count = self.module.channels;
        let song_root = self.module.scale_root_pc();
        let song_mask = self.module.scale_mask_at(self.module.scale_idx());
        let song_snaps = self.module.scale_snaps();

        // Validate op before pushing undo.
        if !matches!(
            op.as_str(),
            "transpose"
                | "scale_velocity"
                | "humanize"
                | "rotate"
                | "clear"
                | "euclidean"
                | "resize"
        ) {
            return Err(format!(
                "unknown transform op '{op}' (use transpose|scale_velocity|humanize|rotate|clear|euclidean|resize)"
            ));
        }

        let euclid_ch = if op == "euclidean" {
            match ch_selection.as_deref() {
                Some([ch]) => *ch,
                Some(_) => return Err("euclidean takes a single channel (use 'ch')".into()),
                None => 0,
            }
        } else {
            0
        };

        self.push_undo(format!("AI: transform {op}"));
        let pat = &mut self.module.patterns[pat_idx];
        let mut affected = 0usize;

        let ch_range: Vec<usize> = match ch_selection {
            Some(list) => list,
            None => (0..ch_count).collect(),
        };

        match op.as_str() {
            "resize" => {
                let new_rows = args
                    .get("rows")
                    .and_then(Json::as_usize)
                    .ok_or("missing 'rows' for resize")?
                    .clamp(1, MAX_ROWS);
                pat.resize_rows(new_rows, ch_count);
                affected = new_rows;
            }
            "clear" => {
                for r in row_start..row_end {
                    for &ch in &ch_range {
                        if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                            *cell = Default::default();
                            affected += 1;
                        }
                    }
                }
            }
            "transpose" => {
                let semi = args.get("semitones").and_then(Json::as_i64).unwrap_or(0) as i32;
                // An explicit snap_to_scale overrides the song's LOCK; when
                // omitted, follow it just like the Pattern editor's transpose:
                // non-octave steps move through the scale, octave/zero shifts
                // snap the result into the scale.
                let scale_aware = args
                    .get("snap_to_scale")
                    .and_then(Json::as_bool)
                    .unwrap_or(song_snaps);
                let by_scale_steps = scale_aware && semi % 12 != 0;
                for r in row_start..row_end {
                    for &ch in &ch_range {
                        if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                            if (1..=96).contains(&cell.note) {
                                let old = cell.note;
                                let next = if by_scale_steps {
                                    transpose_note_in_scale_mask(old, semi, song_root, song_mask)
                                } else {
                                    let n = old as i32 + semi;
                                    if !(1..=96).contains(&n) {
                                        None
                                    } else if scale_aware {
                                        Some(snap_note_to_mask(n as u8, song_root, song_mask))
                                    } else {
                                        Some(n as u8)
                                    }
                                };
                                if let Some(n) = next {
                                    if n != old {
                                        // Same as manual/HUD transpose: a moved
                                        // note drops hidden SID-import automation.
                                        cell.clear_sid_automation();
                                        cell.note = n;
                                        affected += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            "scale_velocity" => {
                let factor = args.get("factor").and_then(Json::as_f64).unwrap_or(1.0);
                let offset = args.get("offset").and_then(Json::as_i64).unwrap_or(0) as i32;
                for r in row_start..row_end {
                    for &ch in &ch_range {
                        if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                            if cell.volume >= 0x10 && cell.volume <= 0x50 {
                                let v = (cell.volume - 0x10) as f64;
                                let nv =
                                    (v * factor + offset as f64).round().clamp(0.0, 64.0) as u8;
                                cell.volume = 0x10 + nv;
                                affected += 1;
                            } else if offset != 0
                                && (1..=96).contains(&cell.note)
                                && cell.volume == 0
                            {
                                let nv = (64 + offset).clamp(0, 64) as u8;
                                cell.volume = 0x10 + nv;
                                affected += 1;
                            }
                        }
                    }
                }
            }
            "humanize" => {
                let amt = args
                    .get("amount")
                    .and_then(Json::as_i64)
                    .unwrap_or(8)
                    .clamp(1, 32) as u32;
                let mut state = args.get("seed").and_then(Json::as_u64).unwrap_or(42) as u32;
                for r in row_start..row_end {
                    for &ch in &ch_range {
                        if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                            if (1..=96).contains(&cell.note) {
                                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                                let jitter = ((state >> 16) % (amt * 2 + 1)) as i32 - amt as i32;
                                let base = if cell.volume >= 0x10 && cell.volume <= 0x50 {
                                    (cell.volume - 0x10) as i32
                                } else {
                                    56
                                };
                                cell.volume = 0x10 + (base + jitter).clamp(1, 64) as u8;
                                affected += 1;
                            }
                        }
                    }
                }
            }
            "rotate" => {
                let shift = args.get("rows").and_then(Json::as_i64).unwrap_or(0);
                let len = row_end.saturating_sub(row_start);
                if len > 1 && shift != 0 {
                    let s = shift.rem_euclid(len as i64) as usize;
                    for &ch in &ch_range {
                        let col: Vec<_> = (row_start..row_end)
                            .map(|r| pat.get(r, ch, ch_count))
                            .collect();
                        for (i, r) in (row_start..row_end).enumerate() {
                            let src_i = (i + len - s) % len;
                            if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                                *cell = col[src_i];
                                affected += 1;
                            }
                        }
                    }
                }
            }
            "euclidean" => {
                let ch = euclid_ch;
                let steps = args
                    .get("steps")
                    .and_then(Json::as_usize)
                    .unwrap_or(16)
                    .clamp(1, row_end.saturating_sub(row_start).max(1));
                let hits = args
                    .get("hits")
                    .and_then(Json::as_usize)
                    .unwrap_or(4)
                    .min(steps);
                let offset = args.get("offset").and_then(Json::as_usize).unwrap_or(0);
                let stride = args
                    .get("stride")
                    .and_then(Json::as_usize)
                    .unwrap_or(1)
                    .max(1);
                let note = args
                    .get("note")
                    .and_then(Json::as_str)
                    .and_then(parse_note_name)
                    .unwrap_or(49); // C-4
                let ins = args.get("ins").and_then(Json::as_u64).unwrap_or(1).min(255) as u8;
                let vol = args.get("vol").and_then(Json::as_u64).unwrap_or(56).min(64) as u8;
                for i in 0..steps {
                    let r = row_start + i * stride;
                    if r >= row_end {
                        break;
                    }
                    let idx = (i + offset) % steps;
                    let on = hits > 0 && ((idx * hits) % steps) < hits;
                    if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                        if on {
                            cell.note = note;
                            cell.instrument = ins;
                            cell.volume = 0x10 + vol;
                            affected += 1;
                        } else {
                            cell.note = 0;
                            cell.instrument = 0;
                            cell.volume = 0;
                        }
                    }
                }
            }
            _ => unreachable!(),
        }
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("pattern", Json::int(pat_idx as i64)),
            ("op", Json::str(op)),
            ("rows", Json::int(self.module.patterns[pat_idx].rows as i64)),
            ("affected", Json::int(affected as i64)),
        ]))
    }

    pub(crate) fn edit_sample(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args
            .get("slot")
            .and_then(Json::as_usize)
            .ok_or("missing 1-based 'slot'")?;
        if slot == 0 || slot > MAX_INSTRUMENTS {
            return Err(format!("slot must be 1..={MAX_INSTRUMENTS}"));
        }
        let layer = args.get("layer").and_then(Json::as_usize).unwrap_or(0);
        if layer >= self.module.instruments[slot - 1].samples.len() {
            return Err(format!("instrument {slot} has no sample layer {layer}"));
        }
        self.push_undo("AI: edit sample");
        let ins = &mut self.module.instruments[slot - 1];
        if let Some(map_arr) = args.get("sample_map").and_then(Json::as_array) {
            for item in map_arr {
                if let (Some(note), Some(li)) = (
                    item.get("note").and_then(Json::as_usize),
                    item.get("layer").and_then(Json::as_usize),
                ) {
                    if note < 96 && li < ins.samples.len() {
                        ins.sample_map[note] = li as u8;
                    }
                }
            }
        }
        let smp = &mut ins.samples[layer];
        let mut pcm: Vec<f32> = smp.data.iter().copied().collect();

        if args
            .get("dc_remove")
            .and_then(Json::as_bool)
            .unwrap_or(false)
            && !pcm.is_empty()
        {
            let mean = pcm.iter().map(|&v| v as f64).sum::<f64>() / pcm.len() as f64;
            for v in &mut pcm {
                *v = (*v as f64 - mean).clamp(-1.0, 1.0) as f32;
            }
        }
        let trim_start = args
            .get("trim_start")
            .and_then(Json::as_usize)
            .unwrap_or(0)
            .min(pcm.len());
        let trim_end = args
            .get("trim_end")
            .and_then(Json::as_usize)
            .unwrap_or(pcm.len())
            .clamp(trim_start, pcm.len());
        if trim_start > 0 || trim_end < pcm.len() {
            pcm = pcm[trim_start..trim_end].to_vec();
        }
        if args.get("reverse").and_then(Json::as_bool).unwrap_or(false) {
            pcm.reverse();
        }
        if let Some(fi) = args.get("fade_in_frames").and_then(Json::as_usize) {
            let n = fi.min(pcm.len());
            for (i, v) in pcm.iter_mut().take(n).enumerate() {
                *v *= i as f32 / n.max(1) as f32;
            }
        }
        if let Some(fo) = args.get("fade_out_frames").and_then(Json::as_usize) {
            let n = fo.min(pcm.len());
            let start = pcm.len() - n;
            for i in 0..n {
                pcm[start + i] *= (n - 1 - i) as f32 / n.max(1) as f32;
            }
        }
        if args
            .get("normalize")
            .and_then(Json::as_bool)
            .unwrap_or(false)
        {
            let peak = pcm.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
            if peak > 1e-6 {
                let target = args
                    .get("target_peak")
                    .and_then(Json::as_f64)
                    .unwrap_or(0.95)
                    .clamp(0.05, 1.0) as f32;
                let g = target / peak;
                for v in &mut pcm {
                    *v = (*v * g).clamp(-1.0, 1.0);
                }
            }
        }
        let frames = pcm.len();
        smp.data = pcm.into();

        if let Some(lm) = args.get("loop_mode").and_then(Json::as_str) {
            smp.loop_type = match lm.trim().to_ascii_lowercase().as_str() {
                "none" | "off" => LoopType::None,
                "forward" | "fwd" | "loop" => LoopType::Forward,
                "pingpong" | "bidi" | "ping-pong" => LoopType::PingPong,
                other => return Err(format!("invalid loop_mode '{other}'")),
            };
        }
        if let Some(ls) = args.get("loop_start").and_then(Json::as_u64) {
            smp.loop_start = (ls as usize).min(frames.saturating_sub(1)) as u32;
        }
        if let Some(ll) = args.get("loop_length").and_then(Json::as_u64) {
            let max_len = frames.saturating_sub(smp.loop_start as usize);
            smp.loop_length = (ll as usize).min(max_len) as u32;
        }
        if matches!(smp.loop_type, LoopType::None) {
            smp.loop_start = 0;
            smp.loop_length = 0;
        } else if smp.loop_length == 0 && frames > 0 {
            smp.loop_length = frames.saturating_sub(smp.loop_start as usize) as u32;
        }
        self.module.modified = true;
        let loop_mode = match smp.loop_type {
            LoopType::None => "none",
            LoopType::Forward => "forward",
            LoopType::PingPong => "pingpong",
        };
        Ok(Json::obj(vec![
            ("slot", Json::int(slot as i64)),
            ("layer", Json::int(layer as i64)),
            ("frames", Json::int(frames as i64)),
            ("loop_mode", Json::str(loop_mode)),
            ("loop_start", Json::int(smp.loop_start as i64)),
            ("loop_length", Json::int(smp.loop_length as i64)),
        ]))
    }

    pub(crate) fn set_groups(&mut self, args: &Json) -> Result<Json, String> {
        self.push_undo("AI: update groups");
        if let Some(arr) = args.get("channel_groups").and_then(Json::as_array) {
            let mut groups = Vec::new();
            for item in arr {
                let name = item
                    .get("name")
                    .and_then(Json::as_str)
                    .unwrap_or("GROUP")
                    .chars()
                    .take(16)
                    .collect();
                let start = item.get("start").and_then(Json::as_usize).unwrap_or(0);
                let count = item.get("count").and_then(Json::as_usize).unwrap_or(1);
                let collapsed = item
                    .get("collapsed")
                    .and_then(Json::as_bool)
                    .unwrap_or(false);
                if count > 0 && start < self.module.channels {
                    groups.push(ChannelGroup {
                        name,
                        start,
                        count,
                        collapsed,
                    });
                }
            }
            self.module.channel_groups = groups;
            self.module.sanitize_channel_groups();
        }
        if let Some(arr) = args.get("instrument_groups").and_then(Json::as_array) {
            let mut groups = Vec::new();
            for item in arr {
                let name = item
                    .get("name")
                    .and_then(Json::as_str)
                    .unwrap_or("GROUP")
                    .chars()
                    .take(16)
                    .collect();
                let start = item.get("start").and_then(Json::as_usize).unwrap_or(0);
                let count = item.get("count").and_then(Json::as_usize).unwrap_or(1);
                let collapsed = item
                    .get("collapsed")
                    .and_then(Json::as_bool)
                    .unwrap_or(false);
                if count > 0 && start < MAX_INSTRUMENTS {
                    groups.push(InstrumentGroup {
                        name,
                        start,
                        count,
                        collapsed,
                    });
                }
            }
            self.module.instrument_groups = groups;
            self.module.sanitize_instrument_groups();
        }
        self.module.modified = true;
        let ch_out: Vec<Json> = self
            .module
            .channel_groups
            .iter()
            .map(|g| {
                Json::obj(vec![
                    ("name", Json::str(&g.name)),
                    ("start", Json::int(g.start as i64)),
                    ("count", Json::int(g.count as i64)),
                    ("collapsed", Json::Bool(g.collapsed)),
                ])
            })
            .collect();
        let ins_out: Vec<Json> = self
            .module
            .instrument_groups
            .iter()
            .map(|g| {
                Json::obj(vec![
                    ("name", Json::str(&g.name)),
                    ("start", Json::int(g.start as i64)),
                    ("count", Json::int(g.count as i64)),
                    ("collapsed", Json::Bool(g.collapsed)),
                ])
            })
            .collect();
        Ok(Json::obj(vec![
            ("channel_groups", Json::Array(ch_out)),
            ("instrument_groups", Json::Array(ins_out)),
        ]))
    }

    pub(crate) fn apply_master_fx_preset(&mut self, args: &Json) -> Result<Json, String> {
        let presets = master_fx_presets();
        let Some(want) = args.get("preset").and_then(Json::as_str) else {
            let names: Vec<Json> = presets.iter().map(|(n, _)| Json::str(*n)).collect();
            return Ok(Json::obj(vec![("presets", Json::Array(names))]));
        };
        let found = presets
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(want.trim()))
            .or_else(|| {
                let lw = want.trim().to_ascii_lowercase();
                presets
                    .iter()
                    .find(|(n, _)| n.to_ascii_lowercase().contains(&lw))
            })
            .ok_or_else(|| {
                let names: Vec<&str> = presets.iter().map(|(n, _)| *n).collect();
                format!("unknown preset '{want}' (available: {})", names.join(", "))
            })?;
        self.push_undo("AI: Master FX preset");
        self.module.master_fx = found.1.clone();
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("applied", Json::str(found.0)),
            ("master_fx", self.get_master_fx()),
        ]))
    }

    pub(crate) fn export_stems(&self, args: &Json) -> Result<Json, String> {
        let dir_str = args
            .get("dir")
            .and_then(Json::as_str)
            .ok_or("missing 'dir' output folder")?;
        let dir = PathBuf::from(dir_str);
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create dir: {e}"))?;
        let prefix = args
            .get("prefix")
            .and_then(Json::as_str)
            .unwrap_or("stem")
            .replace(['/', '\\', ' '], "_");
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
        let max_frames = (duration * rate as f64) as usize;
        let ch_count = self.module.channels.min(MAX_CHANNELS);
        let mut written = Vec::new();
        for ch in 0..ch_count {
            let mut eng = Engine::new(self.module.clone(), rate);
            eng.stop_at_end = true;
            for c in 0..MAX_CHANNELS {
                eng.solo[c] = c == ch;
            }
            eng.play_song(0, 0);
            let mut pcm = Vec::new();
            let mut buf = [0.0f32; 2 * 1024];
            let mut peak = 0.0f32;
            while eng.playing && pcm.len() / 2 < max_frames {
                eng.render(&mut buf);
                let take = (max_frames - pcm.len() / 2).min(1024) * 2;
                for &s in &buf[..take] {
                    peak = peak.max(s.abs());
                }
                pcm.extend_from_slice(&buf[..take]);
            }
            if peak < 1e-4 {
                continue;
            }
            let out_path = dir.join(format!("{prefix}_ch{:02}.wav", ch + 1));
            let mut writer = WavStreamWriter::create(&out_path, rate).map_err(|e| e.to_string())?;
            writer.write_interleaved(&pcm).map_err(|e| e.to_string())?;
            writer.finish().map_err(|e| e.to_string())?;
            written.push(Json::obj(vec![
                ("ch", Json::int(ch as i64)),
                ("path", Json::str(out_path.to_string_lossy().to_string())),
                ("frames", Json::int((pcm.len() / 2) as i64)),
            ]));
        }
        Ok(Json::obj(vec![
            ("dir", Json::str(dir.to_string_lossy().to_string())),
            ("stems", Json::Array(written)),
        ]))
    }

    pub(crate) fn set_mixer_headless(&mut self, args: &Json) -> Result<Json, String> {
        if let Some(rp) = args.get("restart_pos").and_then(Json::as_u64) {
            self.push_undo("AI: set restart_pos");
            self.module.restart_pos =
                (rp as usize).min(self.module.orders.len().saturating_sub(1)) as u16;
            self.module.modified = true;
            return Ok(Json::obj(vec![
                ("restart_pos", Json::int(self.module.restart_pos as i64)),
                (
                    "note",
                    Json::str("Live mixer/limiter/swing controls apply in --live GUI mode."),
                ),
            ]));
        }
        Err("set_mixer live channel/limiter/swing controls require --live GUI mode (only restart_pos is stored in headless module)".into())
    }
}

fn apply_envelope_json(env: &mut Envelope, v: &Json) -> Result<(), String> {
    if let Some(pts) = v.get("points").and_then(Json::as_array) {
        let mut new_pts = Vec::with_capacity(pts.len().min(12));
        for item in pts.iter().take(12) {
            if let Some(pair) = item.as_array() {
                if pair.len() >= 2 {
                    let tick = pair[0].as_u64().unwrap_or(0).min(32_767) as u16;
                    let val = pair[1].as_u64().unwrap_or(0).min(64) as u16;
                    new_pts.push((tick, val));
                }
            }
        }
        env.points = new_pts;
    }
    if let Some(s) = v.get("sustain").and_then(Json::as_u64) {
        env.sustain = (s as usize).min(env.points.len().saturating_sub(1)) as u8;
    }
    if let Some(ls) = v.get("loop_start").and_then(Json::as_u64) {
        env.loop_start = (ls as usize).min(env.points.len().saturating_sub(1)) as u8;
    }
    if let Some(le) = v.get("loop_end").and_then(Json::as_u64) {
        env.loop_end = (le as usize).min(env.points.len().saturating_sub(1)) as u8;
    }
    let set_flag = |flags: &mut u8, bit: EnvelopeFlag, on: bool| {
        if on {
            *flags |= bit as u8;
        } else {
            *flags &= !(bit as u8);
        }
    };
    if let Some(b) = v.get("enabled").and_then(Json::as_bool) {
        set_flag(&mut env.flags, EnvelopeFlag::On, b);
    }
    if let Some(b) = v.get("sustain_enabled").and_then(Json::as_bool) {
        set_flag(&mut env.flags, EnvelopeFlag::Sustain, b);
    }
    if let Some(b) = v.get("loop_enabled").and_then(Json::as_bool) {
        set_flag(&mut env.flags, EnvelopeFlag::Loop, b);
    }
    *env = env.normalized();
    Ok(())
}

fn apply_vibrato_json(vib: &mut Vibrato, v: &Json) {
    if let Some(k) = v.get("kind").and_then(Json::as_u64) {
        vib.kind = k.min(3) as u8;
    }
    if let Some(sw) = v.get("sweep").and_then(Json::as_u64) {
        vib.sweep = sw.min(255) as u8;
    }
    if let Some(d) = v.get("depth").and_then(Json::as_u64) {
        vib.depth = d.min(15) as u8;
    }
    if let Some(r) = v.get("rate").and_then(Json::as_u64) {
        vib.rate = r.min(63) as u8;
    }
}

fn envelope_to_json(env: &Envelope) -> Json {
    let pts: Vec<Json> = env
        .points
        .iter()
        .map(|&(t, v)| Json::Array(vec![Json::int(t as i64), Json::int(v as i64)]))
        .collect();
    Json::obj(vec![
        ("enabled", Json::Bool(env.enabled())),
        ("sustain_enabled", Json::Bool(env.sustain_enabled())),
        ("loop_enabled", Json::Bool(env.loop_enabled())),
        ("sustain", Json::int(env.sustain as i64)),
        ("loop_start", Json::int(env.loop_start as i64)),
        ("loop_end", Json::int(env.loop_end as i64)),
        ("points", Json::Array(pts)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extended_tools_cover_envelopes_patterns_samples_groups_and_fx_presets() {
        let mut s = AgentSession::from_new_song(8);

        // 1. Instrument synth + envelope + vibrato.
        s.call_tool(
            "set_instrument_synth",
            &Json::parse(r#"{"slot":1,"preset":"Warm Pad"}"#).unwrap(),
        )
        .unwrap();
        let env = s
            .call_tool(
                "set_instrument_envelope",
                &Json::parse(
                    r#"{"slot":1,"vol_env":{"enabled":true,"points":[[0,0],[12,64],[40,32],[80,0]],"sustain_enabled":true,"sustain":2},"vibrato":{"kind":0,"depth":4,"rate":12,"sweep":8}}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(
            env.get("vol_env")
                .and_then(|e| e.get("enabled"))
                .and_then(Json::as_bool),
            Some(true)
        );
        assert_eq!(
            env.get("vibrato")
                .and_then(|v| v.get("depth"))
                .and_then(Json::as_i64),
            Some(4)
        );

        // 2. Euclidean + transpose + clone_pattern + resize.
        s.call_tool(
            "transform_pattern",
            &Json::parse(
                r#"{"pattern":0,"ch":0,"op":"euclidean","steps":16,"hits":5,"note":"C-4","ins":1,"vol":56}"#,
            )
            .unwrap(),
        )
        .unwrap();
        let pat = s
            .call_tool("get_pattern", &Json::parse(r#"{"pattern":0}"#).unwrap())
            .unwrap();
        assert_eq!(pat.get("events").and_then(Json::as_array).unwrap().len(), 5);

        let cloned = s
            .call_tool("clone_pattern", &Json::parse(r#"{"source":0}"#).unwrap())
            .unwrap();
        let p1 = cloned.get("pattern").and_then(Json::as_i64).unwrap();
        s.call_tool(
            "transform_pattern",
            &Json::parse(&format!(
                r#"{{"pattern":{p1},"op":"transpose","semitones":12}}"#
            ))
            .unwrap(),
        )
        .unwrap();
        let pat1 = s
            .call_tool(
                "get_pattern",
                &Json::parse(&format!(r#"{{"pattern":{p1}}}"#)).unwrap(),
            )
            .unwrap();
        assert_eq!(
            pat1.get("events").and_then(Json::as_array).unwrap()[0]
                .get("note")
                .and_then(Json::as_str),
            Some("C-5")
        );

        // 3. Edit sample (normalize + reverse + loop).
        let es = s
            .call_tool(
                "edit_sample",
                &Json::parse(
                    r#"{"slot":1,"dc_remove":true,"normalize":true,"reverse":true,"loop_mode":"pingpong"}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(es.get("loop_mode").and_then(Json::as_str), Some("pingpong"));

        // 4. Groups.
        let gr = s
            .call_tool(
                "set_groups",
                &Json::parse(
                    r#"{"channel_groups":[{"name":"DRUMS","start":0,"count":4}],"instrument_groups":[{"name":"SYNTH","start":0,"count":2}]}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(
            gr.get("channel_groups")
                .and_then(Json::as_array)
                .unwrap()
                .len(),
            1
        );

        // 5. Master FX presets list & apply.
        let list = s
            .call_tool("apply_master_fx_preset", &Json::obj(vec![]))
            .unwrap();
        let first = list.get("presets").and_then(Json::as_array).unwrap()[1]
            .as_str()
            .unwrap()
            .to_string();
        let applied = s
            .call_tool(
                "apply_master_fx_preset",
                &Json::parse(&format!(r#"{{"preset":"{first}"}}"#)).unwrap(),
            )
            .unwrap();
        assert_eq!(
            applied.get("applied").and_then(Json::as_str),
            Some(first.as_str())
        );

        // 6. Export stems.
        let dir = std::env::temp_dir().join(format!("loomtrak_stems_{}", std::process::id()));
        let stems = s
            .call_tool(
                "export_stems",
                &Json::parse(&format!(
                    r#"{{"dir":"{}","seconds":0.5,"duration":0.5}}"#,
                    dir.to_string_lossy().replace('\\', "\\\\")
                ))
                .unwrap(),
            )
            .unwrap();
        assert!(!stems
            .get("stems")
            .and_then(Json::as_array)
            .unwrap()
            .is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn transform_pattern_transpose_follows_scale_lock_and_clears_sid_automation() {
        use crate::model::{Cell, Pattern, JAM_SCALES};

        let mut s = AgentSession::from_new_song(4);
        s.call_tool(
            "set_song_meta",
            &Json::parse(r#"{"scale_root":"C","scale":"MINOR","scale_lock":true}"#).unwrap(),
        )
        .unwrap();
        let minor = JAM_SCALES
            .iter()
            .position(|(name, _)| *name == "MINOR")
            .unwrap();
        assert_eq!(s.module.scale_idx(), minor);
        {
            let pat = &mut s.module.patterns[0];
            let put = |pat: &mut Pattern, row: usize, ch: usize, note: u8| {
                let mut c = Cell::default();
                c.note = note;
                c.instrument = 1;
                pat.set(row, ch, 4, c);
            };
            put(pat, 2, 0, 49); // ch0: outside the transposed channel range
            put(pat, 2, 1, 49); // C-4
            put(pat, 3, 2, 51); // D-4
            put(pat, 4, 1, 50); // C#-4 (out of scale)
            put(pat, 2, 3, 49);
            pat.get_mut(2, 1, 4).unwrap().sid_freq = 0x1234;
            pat.get_mut(3, 2, 4).unwrap().sid_pw = 0x0ABC;
        }

        // Scale LOCK on: non-octave transpose steps through C minor, and a
        // channel list mirrors a block selection (rows 2..5, channels 1 and 2).
        s.call_tool(
            "transform_pattern",
            &Json::parse(
                r#"{"pattern":0,"op":"transpose","channels":[1,2],"row_start":2,"row_end":5,"semitones":1}"#,
            )
            .unwrap(),
        )
        .unwrap();
        let pat = &s.module.patterns[0];
        assert_eq!(pat.get(2, 1, 4).note, 51, "C-4 up one scale step -> D-4");
        assert_eq!(pat.get(3, 2, 4).note, 52, "D-4 up one scale step -> Eb-4");
        assert_eq!(
            pat.get(4, 1, 4).note,
            51,
            "out-of-scale C#-4 steps up to D-4"
        );
        assert_eq!(pat.get(2, 0, 4).note, 49, "unselected channel untouched");
        assert_eq!(pat.get(2, 3, 4).note, 49);
        assert!(
            !pat.get(2, 1, 4).has_sid_automation(),
            "transpose must clear hidden SID automation like the UI"
        );
        assert!(!pat.get(3, 2, 4).has_sid_automation());

        // Explicit snap_to_scale:false overrides LOCK and transposes chromatically.
        s.call_tool(
            "transform_pattern",
            &Json::parse(
                r#"{"pattern":0,"op":"transpose","channels":[1],"row_start":2,"row_end":3,"semitones":1,"snap_to_scale":false}"#,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(s.module.patterns[0].get(2, 1, 4).note, 52);

        // With LOCK off, explicit snap_to_scale:true still steps through the scale.
        s.call_tool(
            "set_song_meta",
            &Json::parse(r#"{"scale_lock":false}"#).unwrap(),
        )
        .unwrap();
        s.call_tool(
            "transform_pattern",
            &Json::parse(
                r#"{"pattern":0,"op":"transpose","channels":[1],"row_start":2,"row_end":3,"semitones":1,"snap_to_scale":true}"#,
            )
            .unwrap(),
        )
        .unwrap();
        // 52 = Eb-4; the next C-minor note above is F-4 (54).
        assert_eq!(s.module.patterns[0].get(2, 1, 4).note, 54);

        // 'ch' and 'channels' together are rejected before any edit is made.
        let err = s
            .call_tool(
                "transform_pattern",
                &Json::parse(
                    r#"{"pattern":0,"op":"transpose","ch":0,"channels":[1],"semitones":1}"#,
                )
                .unwrap(),
            )
            .unwrap_err();
        assert!(err.contains("either 'ch' or 'channels'"), "{err}");
    }
}
