//! Sample slicing and offline render-to-sample tools for `AgentSession`:
//! `slice_sample` and `render_to_sample`.

use crate::agent_api::AgentSession;
use crate::json::Json;
use crate::model::{
    Instrument, InstrumentGroup, LoopType, Module, Sample, MAX_CHANNELS, MAX_GROUP_NAME_CHARS,
    MAX_INSTRUMENTS, MAX_INSTRUMENT_GROUPS, MAX_SAMPLES_PER_INSTRUMENT,
};
use crate::resample::{render_to_sample_with_limiter as bounce_to_sample, BounceTarget};

fn slice_group_free_run(module: &Module, source_slot: usize, count: usize) -> Option<usize> {
    let total = module.instruments.len().min(MAX_INSTRUMENTS);
    if count == 0 || count > total {
        return None;
    }
    let covered = |slot: usize| {
        module.instrument_groups.iter().any(|g| {
            let end = g.start.saturating_add(g.count);
            slot >= g.start && slot < end
        })
    };
    for start in 0..=total - count {
        let ok = (start..start + count).all(|slot| {
            slot != source_slot && module.instruments[slot].is_unused_slot() && !covered(slot)
        });
        if ok {
            return Some(start);
        }
    }
    None
}

fn slice_unique_group_name(module: &Module, base_short: &str) -> String {
    let taken = |name: &str| {
        module
            .instrument_groups
            .iter()
            .any(|g| g.name.eq_ignore_ascii_case(name))
            || module
                .channel_groups
                .iter()
                .any(|g| g.name.eq_ignore_ascii_case(name))
    };
    let base: String = format!("{base_short} SLC")
        .chars()
        .take(MAX_GROUP_NAME_CHARS)
        .collect();
    if !taken(&base) {
        return base;
    }
    for n in 2usize.. {
        let suffix = format!(" {n}");
        let keep = MAX_GROUP_NAME_CHARS.saturating_sub(suffix.chars().count());
        let stem: String = base.chars().take(keep).collect();
        let candidate = format!("{stem}{suffix}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}

impl AgentSession {
    pub(crate) fn slice_sample(&mut self, args: &Json) -> Result<Json, String> {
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
        let source = self.module.instruments[slot - 1].samples[layer].clone();
        let source_ins_name = self.module.instruments[slot - 1].name.clone();
        let len = source.frames();
        let region_start = args
            .get("start_frame")
            .and_then(Json::as_usize)
            .unwrap_or(0)
            .min(len);
        let region_end = args
            .get("end_frame")
            .and_then(Json::as_usize)
            .unwrap_or(len)
            .clamp(region_start, len);
        if region_end.saturating_sub(region_start) < 64 {
            return Err(format!(
                "sample region is too short to slice ({} frames; need at least 64)",
                region_end.saturating_sub(region_start)
            ));
        }

        let destination_raw = args
            .get("destination")
            .and_then(Json::as_str)
            .unwrap_or("instrument")
            .trim()
            .to_ascii_lowercase();
        let destination_group = match destination_raw.as_str() {
            "instrument" | "merged" | "merged_instrument" | "map" => false,
            "group" | "instrument_group" | "instrument-group" => true,
            "layers" | "instrument_layers" | "split_layers" | "split" => false,
            other => {
                return Err(format!(
                    "unknown destination '{other}' (use 'instrument', 'group' or 'layers')"
                ))
            }
        };
        let destination_layers = matches!(
            destination_raw.as_str(),
            "layers" | "instrument_layers" | "split_layers" | "split"
        );
        let create_grid = args
            .get("create_grid")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        if create_grid && !destination_group {
            return Err("create_grid requires destination 'group'".into());
        }
        if destination_group && args.get("dest_slot").is_some() {
            return Err("dest_slot applies only to destination 'instrument'".into());
        }
        if destination_layers && args.get("dest_slot").is_some() {
            return Err("dest_slot applies only to destination 'instrument'".into());
        }
        let normalize = args
            .get("normalize")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let zero_snap = args
            .get("zero_snap")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let edge_fade = args
            .get("edge_fade")
            .and_then(Json::as_bool)
            .unwrap_or(false);

        let mut pcm = source.data.clone();
        if region_start > 0 || region_end < len {
            pcm.crop(region_start, region_end);
        }
        let region_frames = pcm.frames();
        let native_rate = crate::sample_edit::sample_native_rate(source.rel_note, source.finetune);
        let mode_raw = args
            .get("mode")
            .and_then(Json::as_str)
            .unwrap_or("transient")
            .trim()
            .to_ascii_lowercase();
        let mut bounds: Vec<usize> = match mode_raw.as_str() {
            "transient" | "by_transient" => {
                let sensitivity = args
                    .get("sensitivity")
                    .and_then(Json::as_f64)
                    .unwrap_or(5.0) as f32;
                let sensitivity = crate::sample_edit::quantize_transient_sensitivity(sensitivity);
                let max_slices = args
                    .get("max_slices")
                    .and_then(Json::as_usize)
                    .unwrap_or(16)
                    .clamp(2, MAX_SAMPLES_PER_INSTRUMENT.min(16));
                let detected = crate::sample_edit::detect_transients_with_sensitivity(
                    &pcm,
                    native_rate,
                    sensitivity,
                );
                if detected.is_empty() {
                    return Err("no transients detected in this sample region".into());
                }
                let b = crate::sample_edit::transient_slice_bounds(
                    &pcm,
                    native_rate,
                    sensitivity,
                    max_slices,
                );
                if b.len() < 3 {
                    return Err("no usable transients found (need at least two slices)".into());
                }
                b
            }
            "grid" | "beat_grid" | "beat" => {
                let div = if let Some(step) = args.get("grid_step").and_then(Json::as_str) {
                    match step.trim().to_ascii_lowercase().replace(' ', "").as_str() {
                        "1/16" | "16th" => 0usize,
                        "1/8" | "8th" => 1,
                        "1/4" | "4th" | "quarter" => 2,
                        "1/2" | "half" => 3,
                        "1bar" | "bar" | "1" => 4,
                        other => {
                            return Err(format!(
                                "unknown grid_step '{other}' (use 1/16, 1/8, 1/4, 1/2 or 1bar)"
                            ))
                        }
                    }
                } else {
                    args.get("grid_div")
                        .and_then(Json::as_usize)
                        .unwrap_or(4)
                        .min(4)
                };
                let beats = [0.25f32, 0.5, 1.0, 2.0, 4.0][div];
                let bpm = self.module.bpm.max(1) as f32;
                let step = ((60.0 / bpm * beats * native_rate).round() as usize).max(1);
                crate::sample_edit::grid_slice_bounds(region_frames, step)
            }
            "equal" | "equal_parts" => {
                let parts = args
                    .get("equal_parts")
                    .or_else(|| args.get("parts"))
                    .and_then(Json::as_usize)
                    .unwrap_or(4)
                    .clamp(2, 16);
                crate::sample_edit::equal_slice_bounds(region_frames, parts)
            }
            "manual" => {
                let markers = args
                    .get("markers")
                    .and_then(Json::as_array)
                    .ok_or("manual mode needs 'markers' (absolute frame numbers)")?;
                let mut rel: Vec<usize> = Vec::new();
                for v in markers {
                    let frame = v.as_usize().ok_or("markers must be frame numbers")?;
                    if frame > region_start && frame < region_end {
                        rel.push(frame - region_start);
                    }
                }
                rel.sort_unstable();
                rel.dedup();
                let mut filtered = Vec::new();
                let mut prev = 0usize;
                for m in rel {
                    if m >= prev + crate::sample_edit::MIN_SLICE_FRAMES
                        && region_frames >= m + crate::sample_edit::MIN_SLICE_FRAMES
                    {
                        filtered.push(m);
                        prev = m;
                    }
                }
                let mut b = Vec::with_capacity(filtered.len() + 2);
                b.push(0usize);
                b.extend(filtered);
                b.push(region_frames);
                b
            }
            other => {
                return Err(format!(
                    "unknown slice mode '{other}' (use transient, grid, equal or manual)"
                ))
            }
        };
        if zero_snap {
            let radius = ((native_rate * 0.002).round() as usize).clamp(16, 512);
            bounds = crate::sample_edit::snap_bounds_to_zero_crossings(&pcm, &bounds, radius);
        }
        let slice_count = bounds.len().saturating_sub(1);
        if slice_count < 2 {
            let msg = match mode_raw.as_str() {
                "grid" | "beat_grid" | "beat" => {
                    "grid step is too large for this region (need at least two slices)"
                }
                "equal" | "equal_parts" => "region is too short for equal slices",
                "manual" => {
                    "manual markers need at least one valid interior marker (64-frame spacing)"
                }
                _ => "no usable transients found (need at least two slices)",
            };
            return Err(msg.into());
        }
        if slice_count > 16 {
            return Err(format!(
                "{slice_count} slices exceeds the 16-slice limit - use a larger step, fewer parts, or a narrower region"
            ));
        }
        if destination_layers {
            let existing = self.module.instruments[slot - 1].samples.len();
            let capacity = MAX_SAMPLES_PER_INSTRUMENT.saturating_sub(existing.saturating_sub(1));
            if existing == 0 || slice_count > capacity {
                return Err(format!(
                    "instrument {slot} has room for {capacity} slice layer(s) after replacing layer {layer} - need {slice_count}; delete layers or use destination 'instrument'"
                ));
            }
        }

        let base = if !source.name.trim().is_empty() {
            source.name.trim().to_string()
        } else if !source_ins_name.trim().is_empty() {
            source_ins_name.trim().to_string()
        } else {
            "Sample".to_string()
        };
        let base_short: String = base.chars().take(16).collect();
        let fade_frames = ((native_rate * 0.0015).round() as usize).max(1);
        let mut slices: Vec<Sample> = Vec::with_capacity(slice_count);
        let mut slice_json = Vec::with_capacity(slice_count);
        for i in 0..slice_count {
            let (a, b) = (bounds[i], bounds[i + 1]);
            let mut data = pcm.clone();
            data.crop(a, b);
            if edge_fade {
                let frames = data.frames();
                let n = fade_frames.min(frames / 2);
                if n > 0 {
                    data.fade_range(0, n, true);
                    data.fade_range(frames - n, frames, false);
                }
            }
            if normalize {
                let peak = data.peak();
                if peak > 1e-6 {
                    let gain = 0.95 / peak;
                    for sample in data.raw_mut() {
                        *sample = (*sample * gain).clamp(-1.0, 1.0);
                    }
                }
            }
            let name: String = format!("{base_short} {:02}", i + 1)
                .chars()
                .take(22)
                .collect();
            let frames = data.frames();
            let rel_note = if destination_group {
                source.rel_note
            } else {
                source.rel_note.saturating_sub(i as i8)
            };
            slices.push(Sample {
                name: name.clone(),
                data,
                volume: source.volume,
                finetune: source.finetune,
                panning: source.panning,
                rel_note,
                loop_start: 0,
                loop_length: 0,
                loop_type: LoopType::None,
                bits: source.bits,
                generator: None,
            });
            slice_json.push(Json::obj(vec![
                ("layer", Json::int(i as i64)),
                ("name", Json::str(name)),
                ("frames", Json::int(frames as i64)),
                ("start_frame", Json::int((region_start + a) as i64)),
                ("end_frame", Json::int((region_start + b) as i64)),
                ("rel_note", Json::int(rel_note as i64)),
            ]));
        }

        if destination_group {
            if self.module.instrument_groups.len() >= MAX_INSTRUMENT_GROUPS {
                return Err(format!(
                    "instrument group limit reached ({MAX_INSTRUMENT_GROUPS})"
                ));
            }
            if create_grid && self.module.channels.max(1) + slice_count > MAX_CHANNELS {
                return Err(format!(
                    "GRID needs {slice_count} channels starting at CH{:02} (limit CH{:02})",
                    self.module.channels.max(1) + 1,
                    MAX_CHANNELS
                ));
            }
            let start =
                slice_group_free_run(&self.module, slot - 1, slice_count).ok_or_else(|| {
                    format!(
                    "need {slice_count} free consecutive instrument slots for an instrument group"
                )
                })?;
            let group_name = slice_unique_group_name(&self.module, &base_short);
            let before = self.module.clone();
            self.push_undo_snapshot("AI: slice sample", before.clone());
            for (i, sample) in slices.into_iter().enumerate() {
                let name: String = format!("{base_short} {:02}", i + 1)
                    .chars()
                    .take(22)
                    .collect();
                let mut ins = Instrument::default();
                ins.name = name;
                let _ = ins.add_sample(sample);
                ins.sample_map = [0; 96];
                self.module.instruments[start + i] = ins;
            }
            self.module.instrument_groups.push(InstrumentGroup {
                name: group_name.clone(),
                start,
                count: slice_count,
                collapsed: false,
            });
            self.module.sanitize_instrument_groups();
            let group_idx =
                match self.module.instrument_groups.iter().position(|g| {
                    g.start == start && g.count == slice_count && g.name == group_name
                }) {
                    Some(idx) => idx,
                    None => {
                        self.module = before;
                        return Err("could not create instrument group".into());
                    }
                };
            let grid_json = if create_grid {
                match crate::grid::create_from_instrument_group(&mut self.module, group_idx, None) {
                    Ok(grid_idx) => {
                        let grid = &self.module.grids[grid_idx];
                        let channels: Vec<Json> = (grid.base_channel + 1..=grid.end_channel())
                            .map(|ch| Json::int(ch as i64))
                            .collect();
                        Some(Json::obj(vec![
                            ("index", Json::int(grid_idx as i64)),
                            ("name", Json::str(grid.name.clone())),
                            ("base_channel", Json::int(grid.base_channel as i64)),
                            ("columns", Json::int(grid.columns.len() as i64)),
                            ("channels", Json::Array(channels)),
                        ]))
                    }
                    Err(e) => {
                        self.module = before;
                        return Err(e);
                    }
                }
            } else {
                None
            };
            self.module.modified = true;
            let slots: Vec<Json> = (start..start + slice_count)
                .map(|slot| Json::int((slot + 1) as i64))
                .collect();
            return Ok(Json::obj(vec![
                ("destination", Json::str("group")),
                ("mode", Json::str(&mode_raw)),
                (
                    "group",
                    Json::obj(vec![
                        ("index", Json::int(group_idx as i64)),
                        ("name", Json::str(group_name)),
                        ("start_slot", Json::int((start + 1) as i64)),
                        ("count", Json::int(slice_count as i64)),
                        ("slots", Json::Array(slots.clone())),
                    ]),
                ),
                ("slots", Json::Array(slots)),
                ("source_slot", Json::int(slot as i64)),
                ("source_layer", Json::int(layer as i64)),
                ("slice_count", Json::int(slice_count as i64)),
                ("mapped_from", Json::str("C-4")),
                ("stereo", Json::Bool(pcm.is_stereo())),
                ("grid", grid_json.unwrap_or(Json::Null)),
                ("slices", Json::Array(slice_json)),
            ]));
        }

        if destination_layers {
            let src_idx = layer;
            let count = slice_count;
            let existing = self.module.instruments[slot - 1].samples.len();
            if existing == 0 || src_idx >= existing {
                return Err("source layer is no longer available".into());
            }
            if existing - 1 + count > MAX_SAMPLES_PER_INSTRUMENT {
                return Err(format!(
                    "instrument {slot} has room for {} slice layer(s) after replacing layer {src_idx} - need {count}",
                    MAX_SAMPLES_PER_INSTRUMENT.saturating_sub(existing - 1)
                ));
            }
            self.push_undo("AI: slice sample into layers");
            let old_map = self.module.instruments[slot - 1].sample_map;
            let ins = &mut self.module.instruments[slot - 1];
            let mut new_samples = Vec::with_capacity(existing - 1 + count);
            let mut slices_opt = Some(slices);
            for (i, smp) in ins.samples.iter().enumerate() {
                if i == src_idx {
                    new_samples.extend(slices_opt.take().unwrap_or_default());
                } else {
                    new_samples.push(smp.clone());
                }
            }
            let mut new_map = [0u8; 96];
            for (note, &old) in old_map.iter().enumerate() {
                let old = old as usize;
                let mapped = if old < src_idx {
                    old
                } else if old == src_idx {
                    src_idx
                } else {
                    old + count - 1
                };
                new_map[note] = mapped.min(new_samples.len().saturating_sub(1)) as u8;
            }
            let start_note = 48usize.min(96usize.saturating_sub(count));
            for i in 0..count {
                new_map[start_note + i] = (src_idx + i) as u8;
            }
            ins.samples = new_samples;
            ins.sample_map = new_map;
            self.module.modified = true;
            return Ok(Json::obj(vec![
                ("destination", Json::str("layers")),
                ("mode", Json::str(&mode_raw)),
                ("slot", Json::int(slot as i64)),
                ("source_slot", Json::int(slot as i64)),
                ("source_layer", Json::int(layer as i64)),
                ("layer_start", Json::int(src_idx as i64)),
                ("slice_count", Json::int(count as i64)),
                ("mapped_from", Json::str("C-4")),
                ("stereo", Json::Bool(pcm.is_stereo())),
                ("slices", Json::Array(slice_json)),
            ]));
        }

        // Destination slot validation before undo.
        let dest_idx = if let Some(d) = args.get("dest_slot").and_then(Json::as_usize) {
            if d == 0 || d > MAX_INSTRUMENTS {
                return Err(format!("dest_slot must be 1..={MAX_INSTRUMENTS}"));
            }
            let idx = d - 1;
            if idx == slot - 1 {
                return Err("dest_slot must differ from the source instrument".into());
            }
            if !self.module.instruments[idx].is_unused_slot() {
                return Err(format!("dest_slot {d} is not empty"));
            }
            idx
        } else {
            (0..MAX_INSTRUMENTS)
                .find(|&i| {
                    i != slot - 1
                        && self
                            .module
                            .instruments
                            .get(i)
                            .is_some_and(|ins| ins.is_unused_slot())
                })
                .ok_or("all 128 instrument slots are in use; pass an empty dest_slot")?
        };

        let new_inst_name: String = format!("{base_short} SLC").chars().take(22).collect();
        self.push_undo("AI: slice sample");
        let ins = &mut self.module.instruments[dest_idx];
        *ins = Instrument::default();
        let mut added = 0usize;
        for sample in slices {
            if ins.add_sample(sample).is_none() {
                break;
            }
            added += 1;
        }
        let start_note = 48usize.min(96usize.saturating_sub(added));
        for i in 0..added {
            ins.sample_map[start_note + i] = i as u8;
        }
        ins.name = new_inst_name.clone();
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("destination", Json::str("instrument")),
            ("mode", Json::str(&mode_raw)),
            ("slot", Json::int((dest_idx + 1) as i64)),
            ("name", Json::str(new_inst_name)),
            ("source_slot", Json::int(slot as i64)),
            ("source_layer", Json::int(layer as i64)),
            ("slice_count", Json::int(added as i64)),
            ("mapped_from", Json::str("C-4")),
            ("stereo", Json::Bool(pcm.is_stereo())),
            ("slices", Json::Array(slice_json)),
        ]))
    }

    pub(crate) fn render_to_sample(&mut self, args: &Json) -> Result<Json, String> {
        let scope = args
            .get("scope")
            .and_then(Json::as_str)
            .unwrap_or("pattern")
            .trim()
            .to_ascii_lowercase();
        let target = match scope.as_str() {
            "pattern" => {
                let pattern = args.get("pattern").and_then(Json::as_usize).unwrap_or(0);
                if pattern >= self.module.patterns.len() {
                    return Err(format!(
                        "pattern {pattern} not found (song has {} patterns)",
                        self.module.patterns.len()
                    ));
                }
                BounceTarget::Pattern {
                    pattern,
                    channel: None,
                }
            }
            "channel" => {
                let ch = args
                    .get("ch")
                    .and_then(Json::as_usize)
                    .ok_or("missing 0-based 'ch' for channel scope")?;
                if ch >= self.module.channels.min(MAX_CHANNELS) {
                    return Err(format!(
                        "channel {ch} out of range (song has {} channels)",
                        self.module.channels
                    ));
                }
                let pattern = args.get("pattern").and_then(Json::as_usize).unwrap_or(0);
                if pattern >= self.module.patterns.len() {
                    return Err(format!(
                        "pattern {pattern} not found (song has {} patterns)",
                        self.module.patterns.len()
                    ));
                }
                BounceTarget::Pattern {
                    pattern,
                    channel: Some(ch),
                }
            }
            "song" => BounceTarget::Song,
            other => {
                return Err(format!(
                    "unknown scope '{other}' (use 'pattern', 'channel', or 'song')"
                ))
            }
        };
        let rate = args
            .get("rate")
            .and_then(Json::as_u64)
            .unwrap_or(44_100)
            .clamp(8_000, 96_000) as u32;
        let max_seconds = args
            .get("max_seconds")
            .and_then(Json::as_f64)
            .unwrap_or(30.0)
            .clamp(1.0, crate::resample::RESAMPLE_MAX_SECONDS);
        let normalize = args
            .get("normalize")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let as_layer = args
            .get("as_layer")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let dest_idx = if let Some(d) = args.get("dest_slot").and_then(Json::as_usize) {
            if d == 0 || d > MAX_INSTRUMENTS {
                return Err(format!("dest_slot must be 1..={MAX_INSTRUMENTS}"));
            }
            let idx = d - 1;
            let ins = &self.module.instruments[idx];
            if as_layer && !ins.is_unused_slot() {
                if ins.sid.is_some() && ins.samples.is_empty() {
                    return Err(format!(
                        "instrument {d} holds a legacy SID patch; convert it to a layer first or choose an unused slot"
                    ));
                }
                if ins.samples.len() >= MAX_SAMPLES_PER_INSTRUMENT {
                    return Err(format!(
                        "instrument {d} already has the maximum of {MAX_SAMPLES_PER_INSTRUMENT} layers"
                    ));
                }
            }
            idx
        } else {
            (0..MAX_INSTRUMENTS)
                .find(|&i| {
                    self.module
                        .instruments
                        .get(i)
                        .is_some_and(|ins| ins.is_unused_slot())
                })
                .ok_or("all 128 instrument slots are in use; pass dest_slot")?
        };
        let default_name = match target {
            BounceTarget::Pattern {
                pattern,
                channel: None,
            } => format!("Pattern {:02} Rnd", pattern),
            BounceTarget::Pattern {
                pattern,
                channel: Some(ch),
            } => format!("Ch{:02} P{:02} Rnd", ch + 1, pattern),
            BounceTarget::Song => "Song Rnd".to_string(),
        };
        let name: String = args
            .get("name")
            .and_then(Json::as_str)
            .unwrap_or(&default_name)
            .chars()
            .take(22)
            .collect();
        let result = bounce_to_sample(
            &self.module,
            &self.mix,
            target,
            rate,
            max_seconds,
            normalize,
            &name,
            self.limiter_enabled,
            self.limiter_ceiling_db,
        )?;
        let peak = result.sample.data.peak();
        let rel_note = result.sample.rel_note;
        let finetune = result.sample.finetune;
        let frames = result.frames;
        let seconds = result.seconds;
        let truncated = result.truncated;
        self.push_undo("AI: render to sample");
        let ins = &mut self.module.instruments[dest_idx];
        let layer_idx;
        let mut created_new = false;
        if as_layer && !ins.is_unused_slot() {
            layer_idx = ins.samples.len();
            if ins.add_sample(result.sample).is_none() {
                return Err(format!(
                    "instrument {} is full ({MAX_SAMPLES_PER_INSTRUMENT} layers)",
                    dest_idx + 1
                ));
            }
            if ins.name.is_empty() {
                ins.name = name.clone();
            }
        } else {
            created_new = true;
            *ins = Instrument {
                name: name.clone(),
                sample_map: [0; 96],
                samples: vec![result.sample],
                ..Instrument::default()
            };
            layer_idx = 0;
        }
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("slot", Json::int((dest_idx + 1) as i64)),
            ("layer", Json::int(layer_idx as i64)),
            ("name", Json::str(&name)),
            ("created_new_instrument", Json::Bool(created_new)),
            ("scope", Json::str(scope)),
            ("frames", Json::int(frames as i64)),
            (
                "seconds",
                Json::Number((seconds as f64 * 100.0).round() / 100.0),
            ),
            ("truncated", Json::Bool(truncated)),
            ("stereo", Json::Bool(true)),
            ("channels", Json::int(2)),
            (
                "peak",
                Json::Number((peak as f64 * 10000.0).round() / 10000.0),
            ),
            ("rel_note", Json::int(rel_note as i64)),
            ("finetune", Json::int(finetune as i64)),
            ("rate", Json::int(rate as i64)),
            ("normalized", Json::Bool(normalize)),
        ]))
    }
}

#[cfg(test)]
mod tests {
    use crate::agent_tools_test_support::{demo_session, stereo_pulse_sample};
    use crate::json::Json;
    use crate::model::Instrument;

    #[test]
    fn sample_tools_cover_auto_trim_stereo_slice_render_remove_and_midi() {
        let mut s = demo_session();
        // Put a stereo pulse sample into instrument 4 (mono synth patches untouched).
        let pulse = stereo_pulse_sample();
        let total_frames = pulse.frames();
        s.module.instruments[3] = Instrument {
            name: "Pulses".into(),
            sample_map: [0; 96],
            samples: vec![pulse],
            ..Instrument::default()
        };

        // Auto-trim + stereo width.
        let edited = s
            .call_tool(
                "edit_sample",
                &Json::parse(
                    r#"{"slot":4,"trim_silence":true,"stereo_width":0.5,"swap_channels":true}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(edited.get("stereo").and_then(Json::as_bool), Some(true));
        assert_eq!(edited.get("channels").and_then(Json::as_i64), Some(2));
        assert!(
            edited
                .get("trimmed_leading")
                .and_then(Json::as_i64)
                .unwrap()
                > 0
        );
        assert!(
            edited
                .get("trimmed_trailing")
                .and_then(Json::as_i64)
                .unwrap()
                > 0
        );
        assert!(edited.get("frames").and_then(Json::as_i64).unwrap() < total_frames as i64);

        // Slice the trimmed stereo sample into a new instrument.
        let sliced = s
            .call_tool(
                "slice_sample",
                &Json::parse(r#"{"slot":4,"dest_slot":5}"#).unwrap(),
            )
            .unwrap();
        let count = sliced.get("slice_count").and_then(Json::as_i64).unwrap();
        assert!(count >= 2, "{sliced:?}");
        assert_eq!(sliced.get("stereo").and_then(Json::as_bool), Some(true));
        assert_eq!(
            sliced.get("mapped_from").and_then(Json::as_str),
            Some("C-4")
        );
        let ins5 = &s.module.instruments[4];
        assert_eq!(ins5.sample_map[48], 0);
        assert!(ins5.samples.iter().all(|smp| smp.is_stereo()));

        // Mono-only stereo ops fail before undo; stereo_to_mono then works.
        let undo_before = s.undo_depth();
        let mono_conv = s
            .call_tool(
                "edit_sample",
                &Json::parse(r#"{"slot":5,"layer":0,"stereo_to_mono":true}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(mono_conv.get("channels").and_then(Json::as_i64), Some(1));
        let undo_after_conv = s.undo_depth();
        assert_eq!(undo_after_conv, undo_before + 1);
        let err = s
            .call_tool(
                "edit_sample",
                &Json::parse(r#"{"slot":5,"layer":0,"swap_channels":true}"#).unwrap(),
            )
            .unwrap_err();
        assert!(err.contains("mono"), "{err}");
        assert_eq!(
            s.undo_depth(),
            undo_after_conv,
            "failed stereo op pushed undo"
        );

        // get_instrument exposes per-layer stereo details.
        let info = s
            .call_tool("get_instrument", &Json::parse(r#"{"slot":4}"#).unwrap())
            .unwrap();
        let layers = info.get("layers").and_then(Json::as_array).unwrap();
        assert_eq!(layers[0].get("channels").and_then(Json::as_i64), Some(2));

        // Render pattern and channel to new samples.
        let rendered = s
            .call_tool(
                "render_to_sample",
                &Json::parse(r#"{"scope":"pattern","pattern":0,"max_seconds":0.25,"normalize":true,"name":"Bounce"}"#)
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(rendered.get("stereo").and_then(Json::as_bool), Some(true));
        assert_eq!(rendered.get("channels").and_then(Json::as_i64), Some(2));
        assert!(rendered.get("frames").and_then(Json::as_i64).unwrap() > 100);
        let slot = rendered.get("slot").and_then(Json::as_i64).unwrap();
        assert_eq!(
            rendered
                .get("created_new_instrument")
                .and_then(Json::as_bool),
            Some(true)
        );
        assert!(
            slot != 4 && slot != 5,
            "expected a new instrument slot, got {slot}"
        );
        let as_layer = s
            .call_tool(
                "render_to_sample",
                &Json::parse(&format!(
                    r#"{{"scope":"channel","ch":0,"pattern":0,"max_seconds":0.25,"dest_slot":{slot},"as_layer":true}}"#
                ))
                .unwrap(),
            )
            .unwrap();
        assert_eq!(as_layer.get("layer").and_then(Json::as_i64), Some(1));
        assert_eq!(s.module.instruments[slot as usize - 1].samples.len(), 2);

        // Batch remove clears both slots in one undo step; undo restores.
        let s_slot = 5;
        let undo_r = s.undo_depth();
        let removed = s
            .call_tool(
                "remove_instruments",
                &Json::parse(&format!(r#"{{"slots":[{s_slot},{slot}]}}"#)).unwrap(),
            )
            .unwrap();
        assert_eq!(removed.get("cleared").and_then(Json::as_i64), Some(2));
        assert!(s.module.instruments[4].is_unused_slot());
        assert!(s.module.instruments[slot as usize - 1].is_unused_slot());
        assert_eq!(s.undo_depth(), undo_r + 1);
        s.call_tool("undo", &Json::obj(vec![])).unwrap();
        assert!(!s.module.instruments[4].is_unused_slot());

        // MIDI export writes a valid SMF file.
        let path =
            std::env::temp_dir().join(format!("loomtrak_ai_midi_{}.mid", std::process::id()));
        let midi = s
            .call_tool(
                "export_midi",
                &Json::parse(&format!(
                    r#"{{"path":"{}"}}"#,
                    path.to_string_lossy().replace('\\', "\\\\")
                ))
                .unwrap(),
            )
            .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(&bytes[0..4], b"MThd");
        assert!(midi.get("notes").and_then(Json::as_i64).unwrap() >= 2);
        assert_eq!(midi.get("format").and_then(Json::as_str), Some("midi"));
        assert!(midi
            .get("exported")
            .and_then(Json::as_str)
            .unwrap()
            .ends_with(".mid"));
        // MIDI export must not push undo.
        let undo_m = s.undo_depth();
        let _ = s
            .call_tool(
                "export_midi",
                &Json::parse(&format!(
                    r#"{{"path":"{}"}}"#,
                    path.to_string_lossy().replace('\\', "\\\\")
                ))
                .unwrap(),
            )
            .unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(s.undo_depth(), undo_m);
    }

    #[test]
    fn slice_sample_modes_group_and_grid_parity() {
        let mut s = demo_session();
        s.module.instruments[3] = Instrument {
            name: "Pulses".into(),
            sample_map: [0; 96],
            samples: vec![stereo_pulse_sample()],
            ..Instrument::default()
        };
        let undo0 = s.undo_depth();

        // Equal mode -> Instrument Group (no GRID), one normalized stereo
        // instrument per slice, one undo step.
        let grouped = s
            .call_tool(
                "slice_sample",
                &Json::parse(
                    r#"{"slot":4,"mode":"equal","equal_parts":3,"destination":"group","normalize":true,"edge_fade":true}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(
            grouped.get("destination").and_then(Json::as_str),
            Some("group")
        );
        assert_eq!(grouped.get("slice_count").and_then(Json::as_i64), Some(3));
        assert!(matches!(grouped.get("grid"), Some(Json::Null)));
        let slots: Vec<usize> = grouped
            .get("slots")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .map(|v| v.as_usize().unwrap())
            .collect();
        assert_eq!(slots.len(), 3);
        assert_eq!(slots[1], slots[0] + 1);
        assert_eq!(slots[2], slots[1] + 1);
        let group = grouped.get("group").unwrap();
        assert_eq!(group.get("name").and_then(Json::as_str), Some("Pulses SLC"));
        assert_eq!(group.get("count").and_then(Json::as_i64), Some(3));
        assert_eq!(s.module.instrument_groups.len(), 1);
        assert!(s.module.grids.is_empty());
        for &one_based in &slots {
            let ins = &s.module.instruments[one_based - 1];
            assert_eq!(ins.samples.len(), 1);
            assert!(ins.samples[0].is_stereo());
            assert!((ins.samples[0].data.peak() - 0.95).abs() < 0.01);
            assert_eq!(
                ins.samples[0].rel_note, 0,
                "group slices stay at native pitch"
            );
            assert!(ins.sample_map.iter().all(|&v| v == 0));
            assert!(ins.name.starts_with("Pulses "));
        }
        assert_eq!(s.undo_depth(), undo0 + 1);
        s.call_tool("undo", &Json::obj(vec![])).unwrap();
        assert!(s.module.instrument_groups.is_empty());
        assert!(!s.module.instruments[3].samples.is_empty());
        assert!(s.module.instruments[4].is_unused_slot());

        // Group + create_grid (beat grid at 120 BPM, 1 BAR -> region is
        // shorter than one bar, so choose 1/4 -> 2 slices for this sample).
        let channels_before = s.module.channels;
        let gridded = s
            .call_tool(
                "slice_sample",
                &Json::parse(
                    r#"{"slot":4,"mode":"grid","grid_step":"1/4","destination":"group","create_grid":true}"#,
                )
                .unwrap(),
            )
            .unwrap();
        let count = gridded.get("slice_count").and_then(Json::as_i64).unwrap();
        assert!((2..=16).contains(&count), "{gridded:?}");
        let grid = gridded.get("grid").unwrap();
        assert_eq!(grid.get("name").and_then(Json::as_str), Some("Pulses SLC"));
        assert_eq!(
            grid.get("base_channel").and_then(Json::as_i64),
            Some(channels_before as i64)
        );
        assert_eq!(grid.get("columns").and_then(Json::as_i64), Some(count));
        assert_eq!(
            s.module.channels,
            channels_before + count as usize,
            "GRID grows channels"
        );
        assert_eq!(s.module.grids.len(), 1);
        assert_eq!(
            s.module.grids[0].columns.len() as i64,
            count,
            "grid columns match slice instruments"
        );
        assert!(s
            .module
            .channel_groups
            .iter()
            .any(|g| g.name == "Pulses SLC"));
        assert!(s
            .module
            .instrument_groups
            .iter()
            .any(|g| g.name == "Pulses SLC" && g.count as i64 == count));
        // Undo removes instruments, group, grid, channels in one step.
        s.call_tool("undo", &Json::obj(vec![])).unwrap();
        assert!(s.module.grids.is_empty());
        assert!(s.module.instrument_groups.is_empty());
        assert_eq!(s.module.channels, channels_before);
        assert!(!s.module.instruments[3].samples.is_empty());
        assert!(s.module.instruments[4].is_unused_slot());

        // Manual markers -> merged instrument with exact boundaries.
        let manual = s
            .call_tool(
                "slice_sample",
                &Json::parse(
                    r#"{"slot":4,"mode":"manual","markers":[2500,6000],"destination":"instrument"}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(manual.get("slice_count").and_then(Json::as_i64), Some(3));
        let lens: Vec<i64> = manual
            .get("slices")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .map(|sl| {
                let a = sl.get("start_frame").and_then(Json::as_i64).unwrap();
                let b = sl.get("end_frame").and_then(Json::as_i64).unwrap();
                b - a
            })
            .collect();
        assert_eq!(lens, vec![2500, 3500, 3900]);
        let dest_slot = manual.get("slot").and_then(Json::as_i64).unwrap() as usize;
        assert_eq!(s.module.instruments[dest_slot - 1].samples.len(), 3);

        // Destination "layers" replaces the selected layer with one layer per
        // slice inside the same instrument, mapped from C-4.
        let undo_layers = s.undo_depth();
        let layered = s
            .call_tool(
                "slice_sample",
                &Json::parse(r#"{"slot":4,"mode":"equal","equal_parts":3,"destination":"layers"}"#)
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(
            layered.get("destination").and_then(Json::as_str),
            Some("layers")
        );
        assert_eq!(layered.get("slot").and_then(Json::as_i64), Some(4));
        assert_eq!(layered.get("layer_start").and_then(Json::as_i64), Some(0));
        assert_eq!(layered.get("slice_count").and_then(Json::as_i64), Some(3));
        {
            let ins = &s.module.instruments[3];
            assert_eq!(ins.samples.len(), 3);
            for i in 0..3 {
                assert!(ins.samples[i].is_stereo());
                assert_eq!(ins.samples[i].rel_note, -(i as i8));
                assert_eq!(ins.sample_map[48 + i], i as u8);
            }
        }
        assert_eq!(s.undo_depth(), undo_layers + 1);
        s.call_tool("undo", &Json::obj(vec![])).unwrap();
        assert_eq!(s.module.instruments[3].samples.len(), 1);
        assert!(s.module.instruments[3].sample_map.iter().all(|&v| v == 0));

        // Fractional transient sensitivity is accepted and interpolated.
        let fractional = s
            .call_tool(
                "slice_sample",
                &Json::parse(
                    r#"{"slot":4,"mode":"transient","sensitivity":4.5,"destination":"instrument"}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert!(
            fractional
                .get("slice_count")
                .and_then(Json::as_i64)
                .is_some_and(|c| c >= 3),
            "{fractional:?}"
        );
        s.call_tool("undo", &Json::obj(vec![])).unwrap();

        // Invalid combinations fail before pushing undo.
        let undo_bad = s.undo_depth();
        for bad in [
            r#"{"slot":4,"destination":"group","dest_slot":9}"#,
            r#"{"slot":4,"destination":"instrument","create_grid":true}"#,
            r#"{"slot":4,"mode":"nope"}"#,
            r#"{"slot":4,"mode":"manual","markers":[]}"#,
        ] {
            assert!(
                s.call_tool("slice_sample", &Json::parse(bad).unwrap())
                    .is_err(),
                "expected error for {bad}"
            );
            assert_eq!(s.undo_depth(), undo_bad, "bad call pushed undo: {bad}");
        }
    }
}
