//! Song, pattern-order and GRID-instrument management tools for
//! `AgentSession`: song lifecycle/metadata, custom scales, patterns, matrix
//! slots, GRID kit/SID kit/LOOM3 ACID creation, and instrument retargeting.

use std::path::PathBuf;

use crate::agent_api::{instrument_hex_label, parse_instrument_slot, parse_root_pc, AgentSession};
use crate::grid;
use crate::json::Json;
use crate::model::{
    note_to_string, CustomScale, LaneRef, Module, Pattern, JAM_ROOT_NAMES, JAM_SCALES,
    MAX_CHANNELS, MAX_CUSTOM_SCALES, MAX_PATTERNS, MAX_ROWS,
};
use crate::project::write_project;
use crate::{load_module, save_module};

impl AgentSession {
    pub(crate) fn new_song(&mut self, args: &Json) -> Result<Json, String> {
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

    pub(crate) fn load_song(&mut self, args: &Json) -> Result<Json, String> {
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

    pub(crate) fn save_song(&mut self, args: &Json) -> Result<Json, String> {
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

    pub(crate) fn set_song_meta(&mut self, args: &Json) -> Result<Json, String> {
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

    pub(crate) fn add_custom_scale(&mut self, args: &Json) -> Result<Json, String> {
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

    pub(crate) fn create_pattern(&mut self, args: &Json) -> Result<Json, String> {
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

    pub(crate) fn set_matrix_slot(&mut self, args: &Json) -> Result<Json, String> {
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

    pub(crate) fn set_matrix_orders(&mut self, args: &Json) -> Result<Json, String> {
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

    pub(crate) fn delete_matrix_slot(&mut self, args: &Json) -> Result<Json, String> {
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

    pub(crate) fn create_grid_kit(&mut self, args: &Json) -> Result<Json, String> {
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

    pub(crate) fn sid_kit_response(&self, grid_idx: usize) -> Result<Json, String> {
        let grid = self
            .module
            .grids
            .get(grid_idx)
            .ok_or_else(|| "SID kit GRID missing after create".to_string())?;
        let group = crate::grid::source_instrument_group(&self.module, grid)
            .map(|g| Json::str(&g.name))
            .unwrap_or(Json::Null);
        let mut columns = Vec::with_capacity(grid.columns.len());
        for (col, &ins) in grid.columns.iter().enumerate() {
            let name = self
                .module
                .instrument(ins)
                .map(|i| i.name.clone())
                .unwrap_or_default();
            let root = grid.root_note(col);
            columns.push(Json::obj(vec![
                ("column", Json::int(col as i64)),
                ("ch", Json::int(grid.channel_for_column(col) as i64)),
                ("instrument", Json::int(ins as i64)),
                (
                    "instrument_hex",
                    Json::str(instrument_hex_label(ins as usize)),
                ),
                ("instrument_name", Json::str(&name)),
                ("root_note", Json::str(note_to_string(root))),
                ("root_note_num", Json::int(root as i64)),
            ]));
        }
        let scale_root = JAM_ROOT_NAMES[grid.scale_root_pc() as usize % 12];
        let scale_name = self.module.scale_name_at(grid.scale_idx());
        Ok(Json::obj(vec![
            ("grid_index", Json::int(grid_idx as i64)),
            ("name", Json::str(&grid.name)),
            ("group", group),
            ("base_channel", Json::int(grid.base_channel as i64)),
            ("channels", Json::int(self.module.channels as i64)),
            ("columns", Json::Array(columns)),
            (
                "scale",
                Json::obj(vec![
                    ("root", Json::str(scale_root)),
                    ("name", Json::str(scale_name)),
                    ("lock", Json::Bool(self.module.scale_lock)),
                ]),
            ),
        ]))
    }

    pub(crate) fn create_sid_kit(&mut self, args: &Json) -> Result<Json, String> {
        let kit_idx = if let Some(name) = args.get("kit").and_then(Json::as_str) {
            crate::grid::SID_KITS
                .iter()
                .position(|k| k.name.eq_ignore_ascii_case(name.trim()))
                .ok_or_else(|| {
                    let names: Vec<&str> = crate::grid::SID_KITS.iter().map(|k| k.name).collect();
                    format!("unknown SID kit '{name}' (use {})", names.join(", "))
                })?
        } else {
            let idx = args.get("kit_index").and_then(Json::as_usize).unwrap_or(0);
            if idx >= crate::grid::SID_KITS.len() {
                return Err(format!(
                    "kit_index {idx} out of range (0..{})",
                    crate::grid::SID_KITS.len() - 1
                ));
            }
            idx
        };
        let base_ch = args.get("base_channel").and_then(Json::as_usize);
        let before = self.module.clone();
        let idx = crate::grid::create_from_sid_kit(&mut self.module, kit_idx, base_ch)?;
        self.push_undo_snapshot("AI: create SID kit", before);
        self.sid_kit_response(idx)
    }

    pub(crate) fn create_grid_from_sid_presets(&mut self, args: &Json) -> Result<Json, String> {
        let arr = args
            .get("presets")
            .and_then(Json::as_array)
            .ok_or("missing 'presets' array of SID preset names")?;
        let mut presets = Vec::with_capacity(arr.len());
        for item in arr {
            let name = item
                .as_str()
                .ok_or("'presets' must contain SID preset name strings")?;
            presets.push(name.to_string());
        }
        let name = args.get("name").and_then(Json::as_str).unwrap_or("SID KIT");
        let base_ch = args.get("base_channel").and_then(Json::as_usize);
        let before = self.module.clone();
        let idx =
            crate::grid::create_from_sid_preset_names(&mut self.module, name, &presets, base_ch)?;
        self.push_undo_snapshot("AI: create SID kit", before);
        self.sid_kit_response(idx)
    }

    pub(crate) fn create_loom3_acid(&mut self, args: &Json) -> Result<Json, String> {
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

    pub(crate) fn generate_acid_line(&mut self, args: &Json) -> Result<Json, String> {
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

    /// Retarget existing pattern notes from one instrument slot to another
    /// across the song, one pattern, or one channel; preserves notes, volume
    /// and FX. One undo step (unless `dry_run`).
    pub(crate) fn replace_instrument(&mut self, args: &Json) -> Result<Json, String> {
        let from = args.get("from").and_then(parse_instrument_slot).ok_or(
            "missing/invalid 'from' instrument slot (decimal 1..=128 or UI hex like \"0D\")",
        )?;
        let to = args.get("to").and_then(parse_instrument_slot).ok_or(
            "missing/invalid 'to' instrument slot (decimal 1..=128 or UI hex like \"0D\")",
        )?;
        let pattern_filter = args.get("pattern").and_then(Json::as_usize);
        if let Some(p) = pattern_filter {
            if p >= self.module.patterns.len() {
                return Err(format!(
                    "pattern {p} not found (song has {} patterns)",
                    self.module.patterns.len()
                ));
            }
        }
        let ch_filter = args
            .get("channel")
            .or_else(|| args.get("ch"))
            .and_then(Json::as_usize);
        let channels = self.module.channels;
        if let Some(ch) = ch_filter {
            if ch >= channels {
                return Err(format!(
                    "channel {ch} out of range (song has {channels} channels)"
                ));
            }
        }
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let before = self.module.clone();
        let pats: Vec<usize> = match pattern_filter {
            Some(p) => vec![p],
            None => (0..self.module.patterns.len()).collect(),
        };
        let mut changed_cells = 0usize;
        let mut changed_patterns: Vec<usize> = Vec::new();
        for pi in pats {
            let mut changed_here = false;
            let rows = self.module.patterns[pi].rows;
            for r in 0..rows {
                for ch in 0..channels {
                    if ch_filter.is_some_and(|want| want != ch) {
                        continue;
                    }
                    if let Some(cell) = self.module.patterns[pi].get_mut(r, ch, channels) {
                        if cell.note != 0
                            && cell.note != crate::model::NOTE_OFF
                            && cell.instrument as usize == from
                            && from != to
                        {
                            cell.instrument = to as u8;
                            changed_cells += 1;
                            changed_here = true;
                        }
                    }
                }
            }
            if changed_here {
                changed_patterns.push(pi);
            }
        }
        if dry_run {
            self.module = before;
        } else if changed_cells > 0 {
            self.module.modified = true;
            self.push_undo_snapshot("AI: replace instrument", before);
        }
        let from_name = self
            .module
            .instruments
            .get(from - 1)
            .map(|i| i.name.clone())
            .unwrap_or_default();
        Ok(Json::obj(vec![
            ("from", Json::int(from as i64)),
            ("from_hex", Json::str(instrument_hex_label(from))),
            ("from_name", Json::str(from_name)),
            ("to", Json::int(to as i64)),
            ("to_hex", Json::str(instrument_hex_label(to))),
            ("changed_cells", Json::int(changed_cells as i64)),
            (
                "changed_patterns",
                Json::Array(
                    changed_patterns
                        .into_iter()
                        .map(|p| Json::int(p as i64))
                        .collect(),
                ),
            ),
            ("dry_run", Json::Bool(dry_run)),
        ]))
    }

    /// Change the instrument assigned to a GRID column (like the GRID PICK
    /// button): remaps existing hits from the old default instrument on the
    /// column's channel to the new slot and updates the column mapping.
    pub(crate) fn set_grid_column_instrument(&mut self, args: &Json) -> Result<Json, String> {
        let gi = args.get("grid_index").and_then(Json::as_usize).unwrap_or(0);
        if gi >= self.module.grids.len() {
            return Err(format!(
                "grid_index {gi} out of range (song has {} GRID instruments)",
                self.module.grids.len()
            ));
        }
        let col_count = self.module.grids[gi].columns.len();
        if col_count == 0 {
            return Err(format!("GRID {gi} has no columns"));
        }
        let column = args
            .get("column")
            .and_then(Json::as_usize)
            .ok_or("missing 0-based 'column'")?;
        if column >= col_count {
            return Err(format!(
                "column {column} out of range (GRID {gi} has {col_count} columns)"
            ));
        }
        let slot_arg = args
            .get("instrument")
            .or_else(|| args.get("slot"))
            .ok_or("missing 1-based 'instrument' slot (decimal 1..=128 or UI hex like \"0D\")")?;
        let slot = parse_instrument_slot(slot_arg)
            .ok_or("'instrument' must be a 1-based slot 1..=128 (decimal or UI hex like \"0D\")")?;
        let old = self.module.grids[gi].columns[column] as usize;
        let ch = self.module.grids[gi].channel_for_column(column);
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let before = self.module.clone();
        let mut remapped = 0usize;
        if old != slot {
            let channels = self.module.channels;
            for pat in &self.module.patterns {
                for r in 0..pat.rows {
                    let cell = pat.get(r, ch, channels);
                    if cell.note != 0
                        && cell.note != crate::model::NOTE_OFF
                        && cell.instrument as usize == old
                    {
                        remapped += 1;
                    }
                }
            }
        }
        let changed = old != slot;
        if changed {
            crate::grid::set_column_instrument(&mut self.module, gi, column, slot as u8)?;
        }
        if changed && !dry_run {
            self.module.modified = true;
            self.push_undo_snapshot("AI: GRID column instrument", before);
        } else if dry_run {
            self.module = before;
        }
        let name = self
            .module
            .instruments
            .get(slot - 1)
            .map(|i| i.name.clone())
            .unwrap_or_default();
        Ok(Json::obj(vec![
            ("grid_index", Json::int(gi as i64)),
            ("column", Json::int(column as i64)),
            ("ch", Json::int(ch as i64)),
            ("old_instrument", Json::int(old as i64)),
            ("old_instrument_hex", Json::str(instrument_hex_label(old))),
            ("instrument", Json::int(slot as i64)),
            ("instrument_hex", Json::str(instrument_hex_label(slot))),
            ("instrument_name", Json::str(name)),
            ("remapped_hits", Json::int(remapped as i64)),
            ("changed", Json::Bool(changed)),
            ("dry_run", Json::Bool(dry_run)),
        ]))
    }
}
