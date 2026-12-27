//! High-level composition tools for MCP / AI agents:
//! - `write_track`: atomic, validated pattern writing with bar/beat addressing,
//!   chords across channels, note lengths / automatic OFF and structured
//!   rejection/warning feedback.
//! - `analyze_composition`: deterministic symbolic song critique (key fit,
//!   looped-note bleed, register overlap, rhythm/density, arrangement contrast,
//!   dynamics) with a numeric scorecard and actionable issues.

use std::collections::{BTreeSet, HashSet};

use crate::agent_api::{parse_note_name, AgentSession};
use crate::json::Json;
use crate::model::{
    effect_from_char, note_in_scale_mask, note_to_string, snap_note_to_mask, Cell, Module, Pattern,
    MAX_CHANNELS, NOTE_OFF,
};
use crate::synth::SoundModel;

const ROWS_PER_BEAT: usize = 4;
const ROWS_PER_BAR: usize = 16;

// ---------------------------------------------------------------------------
// write_track / set_pattern_notes shared implementation
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct OpFields {
    ins: Option<u8>,
    vol: Option<u8>,
    fx: Option<u8>,
    param: Option<u8>,
}

#[derive(Clone, Copy)]
struct TargetOp {
    event_index: usize,
    ch: usize,
    row: usize,
    note: Option<u8>,
    fields: OpFields,
    length_rows: Option<usize>,
}

#[derive(Clone, Copy)]
struct NoteWrite {
    event_index: usize,
    row: usize,
    ch: usize,
    note: u8,
    length_rows: Option<usize>,
}

struct ParseCtx {
    channels: usize,
    rows: usize,
    root: u8,
    mask: u16,
    snap: bool,
    default_ch: Option<usize>,
    default_ins: Option<u8>,
}

fn rejected_json(index: usize, reason: &str) -> Json {
    Json::obj(vec![
        ("index", Json::int(index as i64)),
        ("reason", Json::str(reason)),
    ])
}

fn snap_json(event_index: usize, row: usize, ch: usize, from: u8, to: u8) -> Json {
    Json::obj(vec![
        ("event", Json::int(event_index as i64)),
        ("row", Json::int(row as i64)),
        ("ch", Json::int(ch as i64)),
        ("from", Json::str(note_to_string(from))),
        ("to", Json::str(note_to_string(to))),
    ])
}

fn parse_note_json(v: &Json) -> Result<u8, String> {
    if let Some(s) = v.as_str() {
        parse_note_name(s).ok_or_else(|| format!("invalid note name '{s}'"))
    } else if let Some(n) = v.as_u64() {
        if n > NOTE_OFF as u64 {
            Err(format!(
                "note value {n} out of range 0..={NOTE_OFF} (use a note name or 0..=97)"
            ))
        } else {
            Ok(n as u8)
        }
    } else {
        Err("note must be a name like 'C-4'/'F#3'/'OFF' or a number 0..=97".into())
    }
}

fn parse_row(ev: &Json, rows: usize) -> Result<usize, String> {
    let has_row = ev.get("row").is_some();
    let has_bar = ev.get("bar").is_some();
    let has_beat = ev.get("beat").is_some();
    let has_step = ev.get("step").is_some();
    if has_row && (has_bar || has_beat || has_step) {
        return Err("use either 'row' or 'bar'/'beat'/'step', not both".into());
    }
    if has_row {
        let row = ev
            .get("row")
            .and_then(Json::as_usize)
            .ok_or("'row' must be a non-negative integer")?;
        if row >= rows {
            return Err(format!("row {row} out of range (pattern has {rows} rows)"));
        }
        return Ok(row);
    }
    if has_bar {
        let bar = ev
            .get("bar")
            .and_then(Json::as_usize)
            .ok_or("'bar' must be a non-negative integer")?;
        let beat = match ev.get("beat") {
            Some(v) => v
                .as_usize()
                .ok_or("'beat' must be a non-negative integer")?,
            None => 0,
        };
        let step = match ev.get("step") {
            Some(v) => v
                .as_usize()
                .ok_or("'step' must be a non-negative integer")?,
            None => 0,
        };
        if beat >= ROWS_PER_BEAT {
            return Err(format!("beat {beat} out of range 0..3 (4 beats per bar)"));
        }
        if step >= ROWS_PER_BEAT {
            return Err(format!("step {step} out of range 0..3 (4 steps per beat)"));
        }
        let row = bar
            .checked_mul(ROWS_PER_BAR)
            .and_then(|v| v.checked_add(beat * ROWS_PER_BEAT))
            .and_then(|v| v.checked_add(step))
            .ok_or("bar/beat/step position overflow")?;
        if row >= rows {
            return Err(format!(
                "bar {bar} beat {beat} step {step} resolves to row {row}, out of range (pattern has {rows} rows)"
            ));
        }
        return Ok(row);
    }
    Err("missing 'row' (or 'bar' with optional 'beat'/'step')".into())
}

fn parse_event(
    ev: &Json,
    index: usize,
    ctx: &ParseCtx,
    snapped: &mut Vec<Json>,
) -> Result<Vec<TargetOp>, String> {
    if ev.as_object().is_none() {
        return Err("event must be an object".into());
    }
    let row = parse_row(ev, ctx.rows)?;

    let ev_ch_raw = match ev.get("ch") {
        Some(v) => Some(
            v.as_usize()
                .ok_or("'ch' must be a non-negative 0-based channel index")?,
        ),
        None => ctx.default_ch,
    };
    if let Some(ch) = ev_ch_raw {
        if ch >= ctx.channels {
            return Err(format!(
                "channel {ch} out of range (song has {} channels)",
                ctx.channels
            ));
        }
    }

    let ins = match ev.get("ins") {
        Some(v) => {
            let i = v
                .as_u64()
                .ok_or("'ins' must be a 1-based instrument slot 0..=128")?;
            if i > 128 {
                return Err(format!("instrument slot {i} out of range 0..=128"));
            }
            Some(i as u8)
        }
        None => ctx.default_ins,
    };

    if ev.get("vol").is_some() && ev.get("vol_raw").is_some() {
        return Err("use either 'vol' (0..64) or 'vol_raw' (XM byte), not both".into());
    }
    let vol = if let Some(v) = ev.get("vol_raw") {
        let raw = v.as_u64().ok_or("'vol_raw' must be an integer 0..255")?;
        if raw > 255 {
            return Err(format!("'vol_raw' {raw} out of range 0..255"));
        }
        Some(raw as u8)
    } else if let Some(v) = ev.get("vol") {
        let v = v.as_u64().ok_or("'vol' must be an integer 0..64")?;
        if v > 64 {
            return Err(format!(
                "'vol' {v} out of range 0..64 (use vol_raw for a raw XM volume-column byte)"
            ));
        }
        Some(0x10 + v as u8)
    } else {
        None
    };

    let fx = match ev.get("fx") {
        Some(v) => {
            let s = v
                .as_str()
                .ok_or("'fx' must be a single effect letter/digit such as 'A' or '4'")?
                .trim();
            if s.chars().count() != 1 {
                return Err(format!(
                    "invalid fx '{s}' (use one effect letter/digit, e.g. 'A' or '4')"
                ));
            }
            let c = s.chars().next().unwrap();
            let eff = effect_from_char(c).ok_or_else(|| format!("unknown effect code '{s}'"))?;
            Some(eff)
        }
        None => None,
    };
    let param = match ev.get("param") {
        Some(v) => {
            let p = v.as_u64().ok_or("'param' must be an integer 0..255")?;
            if p > 255 {
                return Err(format!("'param' {p} out of range 0..255"));
            }
            Some(p as u8)
        }
        None => None,
    };
    let fields = OpFields {
        ins,
        vol,
        fx,
        param,
    };

    let has_note = ev.get("note").is_some();
    let has_notes = ev.get("notes").is_some();
    if has_note && has_notes {
        return Err("use either 'note' or 'notes', not both".into());
    }
    if !has_note
        && !has_notes
        && fields.ins.is_none()
        && fields.vol.is_none()
        && fields.fx.is_none()
        && fields.param.is_none()
    {
        return Err("event has no note/notes/ins/vol/fx/param to write".into());
    }

    let mut length_rows = None;
    if ev.get("length").is_some() || ev.get("length_beats").is_some() {
        if ev.get("length").is_some() && ev.get("length_beats").is_some() {
            return Err("use either 'length' (rows) or 'length_beats', not both".into());
        }
        let rows = if let Some(v) = ev.get("length") {
            let n = v
                .as_usize()
                .ok_or("'length' must be a positive integer number of rows")?;
            if n == 0 {
                return Err("'length' must be >= 1 row".into());
            }
            n
        } else {
            let beats = ev
                .get("length_beats")
                .and_then(Json::as_f64)
                .ok_or("'length_beats' must be a positive number")?;
            if !beats.is_finite() || beats <= 0.0 {
                return Err("'length_beats' must be > 0".into());
            }
            let n = (beats * ROWS_PER_BEAT as f64).round() as usize;
            if n == 0 {
                return Err("'length_beats' is shorter than one row".into());
            }
            n
        };
        length_rows = Some(rows);
    }
    if length_rows.is_some() && !has_note && !has_notes {
        return Err("'length' requires a note or notes".into());
    }

    let snap_one = |raw: u8| -> u8 {
        if ctx.snap && (1..=96).contains(&raw) {
            snap_note_to_mask(raw, ctx.root, ctx.mask)
        } else {
            raw
        }
    };

    let mut ops = Vec::new();
    let mut local_snapped = Vec::new();

    if let Some(notes_val) = ev.get("notes") {
        let arr = notes_val
            .as_array()
            .ok_or("'notes' must be an array of note names")?;
        if arr.is_empty() {
            return Err("'notes' must not be empty".into());
        }
        let channels_override = match ev.get("channels") {
            Some(v) => Some(
                v.as_array()
                    .ok_or("'channels' must be an array of 0-based channel indices")?,
            ),
            None => None,
        };
        if let Some(cs) = channels_override {
            if cs.len() != arr.len() {
                return Err(format!(
                    "'channels' ({}) must have the same length as 'notes' ({})",
                    cs.len(),
                    arr.len()
                ));
            }
        }
        let need_base = channels_override.is_none();
        let base_ch = if need_base {
            Some(ev_ch_raw.ok_or("missing 'ch' (or top-level default ch) for a chord event")?)
        } else {
            None
        };
        let mut used = HashSet::new();
        for (i, nv) in arr.iter().enumerate() {
            let raw = parse_note_json(nv)?;
            if !(1..=96).contains(&raw) {
                return Err(format!(
                    "chord note at index {i} must be pitched (1..=96), got {}",
                    note_to_string(raw)
                ));
            }
            let ch = if let Some(cs) = channels_override {
                let c = cs[i]
                    .as_usize()
                    .ok_or("'channels' entries must be 0-based channel indices")?;
                if c >= ctx.channels {
                    return Err(format!(
                        "channel {c} out of range (song has {} channels)",
                        ctx.channels
                    ));
                }
                c
            } else {
                let base = base_ch.unwrap();
                let c = base + i;
                if c >= ctx.channels {
                    return Err(format!(
                        "chord starting at channel {base} needs {} channels but song has {}",
                        base + arr.len(),
                        ctx.channels
                    ));
                }
                c
            };
            if !used.insert(ch) {
                return Err(format!("duplicate channel {ch} in chord"));
            }
            let note = snap_one(raw);
            if note != raw {
                local_snapped.push(snap_json(index, row, ch, raw, note));
            }
            ops.push(TargetOp {
                event_index: index,
                ch,
                row,
                note: Some(note),
                fields,
                length_rows,
            });
        }
    } else if has_note {
        let ch = ev_ch_raw.ok_or("missing 'ch' (or top-level default ch)")?;
        let raw = parse_note_json(ev.get("note").unwrap())?;
        let note = snap_one(raw);
        if note != raw {
            local_snapped.push(snap_json(index, row, ch, raw, note));
        }
        ops.push(TargetOp {
            event_index: index,
            ch,
            row,
            note: Some(note),
            fields,
            length_rows,
        });
    } else {
        let ch = ev_ch_raw.ok_or("missing 'ch' (or top-level default ch)")?;
        ops.push(TargetOp {
            event_index: index,
            ch,
            row,
            note: None,
            fields,
            length_rows: None,
        });
    }

    snapped.extend(local_snapped);
    Ok(ops)
}

fn instrument_loops(module: &Module, ins_num: u8) -> bool {
    if ins_num == 0 || ins_num as usize > module.instruments.len() {
        return false;
    }
    let ins = &module.instruments[ins_num as usize - 1];
    if ins.sid.is_some() {
        return true;
    }
    if ins.samples.iter().any(|s| {
        s.has_valid_loop()
            || s.generator.as_deref().is_some_and(|g| {
                matches!(g.model, SoundModel::Sid) || (g.model == SoundModel::Synth && g.looped)
            })
    }) {
        return true;
    }
    false
}

fn instrument_is_drum(module: &Module, ins_num: u8) -> bool {
    if ins_num == 0 || ins_num as usize > module.instruments.len() {
        return false;
    }
    let ins = &module.instruments[ins_num as usize - 1];
    if ins.samples.iter().any(|s| {
        s.generator
            .as_deref()
            .is_some_and(|g| g.model == SoundModel::Drum)
    }) {
        return true;
    }
    let name = ins.name.to_ascii_lowercase();
    let sname = ins
        .samples
        .first()
        .map(|s| s.name.to_ascii_lowercase())
        .unwrap_or_default();
    [
        "kick", "snare", "hat", "clap", "tom", "rim", "cowbell", "cymbal", "drum", "perc",
    ]
    .iter()
    .any(|k| name.contains(k) || sname.contains(k))
}

fn effective_instrument_at(pat: &Pattern, channels: usize, ch: usize, row: usize) -> u8 {
    let mut last = 0u8;
    let end = row.min(pat.rows.saturating_sub(1));
    for r in 0..=end {
        let cell = pat.get(r, ch, channels);
        if cell.instrument != 0 {
            last = cell.instrument;
        }
    }
    last
}

impl AgentSession {
    /// Shared implementation for `set_pattern_notes` (track_mode=false) and
    /// `write_track` (track_mode=true). Validates every event before touching
    /// the module, applies changes atomically, and returns detailed feedback.
    pub(crate) fn write_pattern_events(
        &mut self,
        args: &Json,
        track_mode: bool,
    ) -> Result<Json, String> {
        let pat_idx = args
            .get("pattern")
            .and_then(Json::as_usize)
            .unwrap_or_else(|| self.module.pattern_for_order(0));
        if pat_idx >= self.module.patterns.len() {
            return Err(format!("pattern {pat_idx} not found"));
        }
        let rows = self.module.patterns[pat_idx].rows;
        let channels = self.module.channels.min(MAX_CHANNELS);
        let snap = args
            .get("snap_to_scale")
            .and_then(Json::as_bool)
            .unwrap_or(self.module.scale_snaps());
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let auto_off = args
            .get("auto_off")
            .and_then(Json::as_bool)
            .unwrap_or(track_mode);

        let default_ch = match args.get("ch") {
            Some(v) => {
                let ch = v
                    .as_usize()
                    .ok_or("'ch' must be a non-negative 0-based channel index")?;
                if ch >= channels {
                    return Err(format!(
                        "channel {ch} out of range (song has {channels} channels)"
                    ));
                }
                Some(ch)
            }
            None => None,
        };
        let default_ins = match args.get("ins") {
            Some(v) => {
                let i = v
                    .as_u64()
                    .ok_or("'ins' must be a 1-based instrument slot 0..=128")?;
                if i > 128 {
                    return Err(format!("'ins' {i} out of range 0..=128"));
                }
                Some(i as u8)
            }
            None => None,
        };
        let events = args
            .get("events")
            .and_then(Json::as_array)
            .ok_or("missing 'events' array")?;

        let mut clear_channels: Vec<usize> = Vec::new();
        if let Some(clear) = args.get("clear_channels") {
            let arr = clear
                .as_array()
                .ok_or("'clear_channels' must be an array of 0-based channel indices")?;
            for v in arr {
                let ch = v
                    .as_usize()
                    .ok_or("'clear_channels' entries must be 0-based channel indices")?;
                if ch >= channels {
                    return Err(format!(
                        "clear_channel {ch} out of range (song has {channels} channels)"
                    ));
                }
                if !clear_channels.contains(&ch) {
                    clear_channels.push(ch);
                }
            }
        }

        let ctx = ParseCtx {
            channels,
            rows,
            root: self.module.scale_root_pc(),
            mask: self.module.scale_mask(),
            snap,
            default_ch,
            default_ins,
        };

        let mut rejected = Vec::new();
        let mut snapped = Vec::new();
        let mut ops: Vec<TargetOp> = Vec::new();
        let mut applied_events = 0usize;
        for (idx, ev) in events.iter().enumerate() {
            let mut local_snapped = Vec::new();
            match parse_event(ev, idx, &ctx, &mut local_snapped) {
                Ok(mut ev_ops) => {
                    applied_events += 1;
                    snapped.extend(local_snapped);
                    ops.append(&mut ev_ops);
                }
                Err(reason) => rejected.push(rejected_json(idx, &reason)),
            }
        }

        let base = self.module.patterns[pat_idx].clone();
        let mut pat = base.clone();
        for &ch in &clear_channels {
            for r in 0..pat.rows {
                if let Some(cell) = pat.get_mut(r, ch, self.module.channels) {
                    *cell = Cell::default();
                }
            }
        }

        let mut warnings: Vec<String> = Vec::new();
        let mut note_writes: Vec<NoteWrite> = Vec::new();
        let mut batch_note_positions: HashSet<(usize, usize)> = HashSet::new();
        let mut cells_written = 0usize;
        for op in &ops {
            if let Some(cell) = pat.get_mut(op.row, op.ch, self.module.channels) {
                if let Some(n) = op.note {
                    cell.note = n;
                }
                if let Some(i) = op.fields.ins {
                    cell.instrument = i;
                }
                if let Some(v) = op.fields.vol {
                    cell.volume = v;
                }
                if let Some(f) = op.fields.fx {
                    cell.effect = f;
                }
                if let Some(p) = op.fields.param {
                    cell.param = p;
                }
                cells_written += 1;
                if let Some(n) = op.note {
                    if (1..=96).contains(&n) {
                        batch_note_positions.insert((op.row, op.ch));
                        note_writes.push(NoteWrite {
                            event_index: op.event_index,
                            row: op.row,
                            ch: op.ch,
                            note: n,
                            length_rows: op.length_rows,
                        });
                    }
                }
            }
        }

        // Explicit note lengths: place OFF at row + length unless another note
        // (or an existing cell note) owns that row.
        let mut note_offs_added = 0usize;
        let mut explicit_off_positions: HashSet<(usize, usize)> = HashSet::new();
        for nw in &note_writes {
            let Some(len) = nw.length_rows else { continue };
            if pat.get(nw.row, nw.ch, channels).note != nw.note {
                continue; // overwritten by a later event in the same call
            }
            let raw_end = nw.row.saturating_add(len);
            let target = if raw_end >= rows {
                warnings.push(format!(
                    "event {}: length {len} from row {} on CH{:02} extends past the pattern end; OFF clamped to row {}",
                    nw.event_index,
                    nw.row,
                    nw.ch + 1,
                    rows.saturating_sub(1)
                ));
                rows.saturating_sub(1)
            } else {
                raw_end
            };
            if target <= nw.row {
                warnings.push(format!(
                    "event {}: no room for OFF at row {} on CH{:02} (pattern ends)",
                    nw.event_index,
                    nw.row,
                    nw.ch + 1
                ));
                continue;
            }
            if explicit_off_positions.contains(&(target, nw.ch)) {
                continue;
            }
            let existing_note = pat.get(target, nw.ch, channels).note;
            if existing_note != 0 {
                if !batch_note_positions.contains(&(target, nw.ch)) {
                    warnings.push(format!(
                        "event {}: OFF skipped at row {target} CH{:02}: cell already has {}",
                        nw.event_index,
                        nw.ch + 1,
                        note_to_string(existing_note)
                    ));
                }
                continue;
            }
            if let Some(cell) = pat.get_mut(target, nw.ch, self.module.channels) {
                cell.note = NOTE_OFF;
                explicit_off_positions.insert((target, nw.ch));
                note_offs_added += 1;
            }
        }

        // Automatic pattern-end OFF for looped patches that would otherwise
        // sustain past the pattern boundary into the next order.
        if auto_off {
            let mut auto_off_positions: HashSet<(usize, usize)> = HashSet::new();
            for nw in &note_writes {
                if nw.length_rows.is_some() {
                    continue;
                }
                if pat.get(nw.row, nw.ch, channels).note != nw.note {
                    continue;
                }
                let has_later = (nw.row + 1..rows).any(|r| pat.get(r, nw.ch, channels).note != 0);
                if has_later {
                    continue;
                }
                let eff_ins = effective_instrument_at(&pat, channels, nw.ch, nw.row);
                if !instrument_loops(&self.module, eff_ins) {
                    continue;
                }
                let last = rows.saturating_sub(1);
                if last <= nw.row {
                    warnings.push(format!(
                        "event {}: looped note on CH{:02} at the last row {last} has no room for auto OFF",
                        nw.event_index,
                        nw.ch + 1
                    ));
                    continue;
                }
                if auto_off_positions.contains(&(last, nw.ch))
                    || explicit_off_positions.contains(&(last, nw.ch))
                {
                    continue;
                }
                if pat.get(last, nw.ch, channels).note == 0 {
                    if let Some(cell) = pat.get_mut(last, nw.ch, self.module.channels) {
                        cell.note = NOTE_OFF;
                        auto_off_positions.insert((last, nw.ch));
                        note_offs_added += 1;
                    }
                }
            }
        }

        let changed = pat != base;
        if changed && !dry_run {
            let label = if track_mode {
                "AI: write track"
            } else {
                "AI: edit pattern notes"
            };
            self.push_undo(label);
            self.module.patterns[pat_idx] = pat;
            self.module.modified = true;
        }

        let mut out = vec![
            ("pattern", Json::int(pat_idx as i64)),
            ("rows", Json::int(rows as i64)),
            ("dry_run", Json::Bool(dry_run)),
            ("changed", Json::Bool(changed)),
            ("written", Json::int(applied_events as i64)),
            ("applied", Json::int(applied_events as i64)),
            ("cells_written", Json::int(cells_written as i64)),
            ("cleared_channels", Json::int(clear_channels.len() as i64)),
            ("note_offs_added", Json::int(note_offs_added as i64)),
            ("rejected", Json::Array(rejected.to_vec())),
            (
                "warnings",
                Json::Array(warnings.into_iter().map(Json::str).collect()),
            ),
            ("snapped_notes", Json::Array(snapped)),
        ];
        out.shrink_to_fit();
        Ok(Json::obj(out))
    }

    // -----------------------------------------------------------------------
    // analyze_composition / critique_song
    // -----------------------------------------------------------------------

    pub(crate) fn analyze_composition(&self) -> Json {
        let module = &self.module;
        let channels = module.channels.min(MAX_CHANNELS);
        let orders = module.orders.len();
        let root = module.scale_root_pc();
        let mask = module.scale_mask();
        let scale_non_chromatic = (mask & 0x0FFF) != 0x0FFF;

        let mut used_patterns: BTreeSet<usize> = BTreeSet::new();
        for slot in 0..orders {
            used_patterns.insert(module.pattern_for_order(slot));
            if let Some(arr) = module.arranger.as_ref() {
                if let Some(slot_lanes) = arr.slots.get(slot) {
                    for lane in slot_lanes {
                        if let crate::model::LaneRef::Pattern(p) = lane {
                            used_patterns.insert(*p as usize);
                        }
                    }
                }
            }
        }
        let unused_patterns: Vec<usize> = (0..module.patterns.len())
            .filter(|p| !used_patterns.contains(p) && pattern_note_count(module, *p) > 0)
            .collect();

        // Whether a channel ever gets an instrument number anywhere in the song.
        let mut channel_any_ins = vec![false; channels];
        for pat in &module.patterns {
            for row in 0..pat.rows {
                for ch in 0..channels {
                    if pat.get(row, ch, channels).instrument != 0 {
                        channel_any_ins[ch] = true;
                    }
                }
            }
        }

        struct NoteRec {
            pattern: usize,
            row: usize,
            ch: usize,
            note: u8,
            ins: u8,
        }

        struct PatternAnalysis {
            pattern: usize,
            rows: usize,
            notes: usize,
            active_channels: Vec<usize>,
            bars: usize,
            out_of_scale: Vec<(usize, usize, u8, u8)>, // ch,row,note,ins
            looped_open: Vec<(usize, u8, usize)>,      // ch,ins,start_row
            missing_ins: Vec<(usize, usize)>,          // ch,row
            dense: Vec<(usize, usize, usize)>,         // ch,bar,count
            zero_vol: Vec<(usize, usize)>,             // ch,row
            clashes: Vec<(usize, usize, usize, u8, u8)>, // row,ch_a,ch_b,note_a,note_b
        }

        let mut note_recs: Vec<NoteRec> = Vec::new();
        let mut pattern_analyses: Vec<PatternAnalysis> = Vec::new();
        let mut total_out_of_scale = 0usize;
        let mut total_looped_open = 0usize;
        let mut total_missing_ins = 0usize;
        let mut total_clash_rows = 0usize;
        let mut total_dense = 0usize;
        let mut total_zero_vol = 0usize;
        let mut all_velocities: Vec<u8> = Vec::new();
        let mut pitched_notes = 0usize;
        let mut pitched_out_of_scale = 0usize;

        for &pat_idx in &used_patterns {
            let Some(pat) = module.pattern_at(pat_idx) else {
                continue;
            };
            let rows = pat.rows;
            let bars = rows.div_ceil(ROWS_PER_BAR).max(1);
            let mut bar_notes = vec![0usize; bars];
            let mut active = vec![false; channels];
            let mut last_ins = vec![0u8; channels];
            let mut open: Vec<Option<(usize, u8, u8)>> = vec![None; channels];
            let mut current_note: Vec<Option<(u8, u8)>> = vec![None; channels]; // note, ins
            let mut out_of_scale = Vec::new();
            let mut missing_ins = Vec::new();
            let mut zero_vol = Vec::new();
            let mut clashes = Vec::new();
            let mut dense_counts = vec![vec![0usize; bars]; channels];

            for row in 0..rows {
                for ch in 0..channels {
                    let cell = pat.get(row, ch, channels);
                    if cell.instrument != 0 {
                        last_ins[ch] = cell.instrument;
                    }
                    if cell.note == NOTE_OFF {
                        open[ch] = None;
                        current_note[ch] = None;
                    } else if (1..=96).contains(&cell.note) {
                        let eff_ins = last_ins[ch];
                        active[ch] = true;
                        open[ch] = Some((row, cell.note, eff_ins));
                        current_note[ch] = Some((cell.note, eff_ins));
                        bar_notes[row / ROWS_PER_BAR] += 1;
                        dense_counts[ch][row / ROWS_PER_BAR] += 1;
                        if (0x10..=0x50).contains(&cell.volume) {
                            let v = cell.volume - 0x10;
                            all_velocities.push(v);
                            if v == 0 {
                                zero_vol.push((ch, row));
                            }
                        }
                        let drum = instrument_is_drum(module, eff_ins);
                        let pitched = !drum;
                        if pitched {
                            pitched_notes += 1;
                        }
                        if eff_ins == 0 && !channel_any_ins[ch] {
                            missing_ins.push((ch, row));
                        }
                        if scale_non_chromatic
                            && pitched
                            && !note_in_scale_mask(cell.note, root, mask)
                        {
                            out_of_scale.push((ch, row, cell.note, eff_ins));
                            pitched_out_of_scale += 1;
                        }
                        note_recs.push(NoteRec {
                            pattern: pat_idx,
                            row,
                            ch,
                            note: cell.note,
                            ins: eff_ins,
                        });
                    }
                }
                // Harmonic clash check on beat rows after processing the row.
                if row % ROWS_PER_BEAT == 0 {
                    let mut active_pitched: Vec<(usize, u8)> = Vec::new();
                    for ch in 0..channels {
                        if let Some((note, ins)) = current_note[ch] {
                            if !instrument_is_drum(module, ins) {
                                active_pitched.push((ch, note));
                            }
                        }
                    }
                    for a in 0..active_pitched.len() {
                        for b in a + 1..active_pitched.len() {
                            let (cha, na) = active_pitched[a];
                            let (chb, nb) = active_pitched[b];
                            let diff = (na as i32 - nb as i32).unsigned_abs() as i32;
                            let pc = diff % 12;
                            if (na != nb) && (pc == 1 || pc == 11) {
                                clashes.push((row, cha, chb, na, nb));
                            }
                        }
                    }
                }
            }
            let looped_open: Vec<(usize, u8, usize)> = open
                .iter()
                .enumerate()
                .filter_map(|(ch, o)| {
                    let (start_row, _note, ins) = (*o)?;
                    instrument_loops(module, ins).then_some((ch, ins, start_row))
                })
                .collect();
            let mut dense = Vec::new();
            for ch in 0..channels {
                for (bar, &count) in dense_counts[ch].iter().enumerate() {
                    if count > 8 {
                        dense.push((ch, bar, count));
                    }
                }
            }
            let active_channels: Vec<usize> = active
                .iter()
                .enumerate()
                .filter_map(|(ch, &a)| a.then_some(ch))
                .collect();
            total_out_of_scale += out_of_scale.len();
            total_looped_open += looped_open.len();
            total_missing_ins += missing_ins.len();
            total_dense += dense.len();
            total_zero_vol += zero_vol.len();
            // Count unique beat-rows with at least one semitone clash.
            let clash_rows: BTreeSet<usize> = clashes.iter().map(|c| c.0).collect();
            total_clash_rows += clash_rows.len();
            let pattern_notes: usize = bar_notes.iter().sum();
            pattern_analyses.push(PatternAnalysis {
                pattern: pat_idx,
                rows,
                notes: pattern_notes,
                active_channels,
                bars,
                out_of_scale,
                looped_open,
                missing_ins,
                dense,
                zero_vol,
                clashes,
            });
        }

        // ---- Per-channel aggregate stats ---------------------------------
        let mut per_ch: Vec<Vec<&NoteRec>> = vec![Vec::new(); channels];
        for rec in &note_recs {
            if rec.ch < channels {
                per_ch[rec.ch].push(rec);
            }
        }
        struct ChanStats {
            ch: usize,
            notes: usize,
            min_note: u8,
            max_note: u8,
            median_note: u8,
            distinct: usize,
            repetition_pct: f64,
            avg_interval: f64,
            max_leap: i32,
            out_of_scale: usize,
            looped_open: usize,
            percussive: bool,
            main_ins: u8,
        }
        let mut chan_stats: Vec<ChanStats> = Vec::new();
        for ch in 0..channels {
            let recs = &mut per_ch[ch];
            if recs.is_empty() {
                continue;
            }
            recs.sort_by_key(|r| (r.pattern, r.row));
            let notes = recs.len();
            let min_note = recs.iter().map(|r| r.note).min().unwrap_or(0);
            let max_note = recs.iter().map(|r| r.note).max().unwrap_or(0);
            let mut sorted_notes: Vec<u8> = recs.iter().map(|r| r.note).collect();
            sorted_notes.sort_unstable();
            let median_note = sorted_notes[sorted_notes.len() / 2];
            let distinct: BTreeSet<u8> = recs.iter().map(|r| r.note).collect();
            let same_prev = recs.windows(2).filter(|w| w[0].note == w[1].note).count();
            let repetition_pct = if notes > 1 {
                same_prev as f64 / (notes - 1) as f64 * 100.0
            } else {
                0.0
            };
            let mut interval_sum = 0i32;
            let mut interval_count = 0usize;
            let mut max_leap = 0i32;
            for pair in recs.windows(2) {
                if pair[0].pattern != pair[1].pattern {
                    continue;
                }
                let d = (pair[1].note as i32 - pair[0].note as i32).abs();
                interval_sum += d;
                interval_count += 1;
                max_leap = max_leap.max(d);
            }
            let avg_interval = if interval_count > 0 {
                interval_sum as f64 / interval_count as f64
            } else {
                0.0
            };
            let out_of_scale = recs
                .iter()
                .filter(|r| {
                    scale_non_chromatic
                        && !instrument_is_drum(module, r.ins)
                        && !note_in_scale_mask(r.note, root, mask)
                })
                .count();
            let looped_open = pattern_analyses
                .iter()
                .filter(|pa| pa.looped_open.iter().any(|(c, _, _)| *c == ch))
                .count();
            let drum_count = recs
                .iter()
                .filter(|r| instrument_is_drum(module, r.ins))
                .count();
            let percussive = if drum_count == 0 {
                false
            } else if drum_count == notes {
                true
            } else {
                drum_count * 2 > notes
            };
            let mut ins_counts: std::collections::BTreeMap<u8, usize> =
                std::collections::BTreeMap::new();
            for r in recs.iter() {
                if r.ins != 0 {
                    *ins_counts.entry(r.ins).or_insert(0) += 1;
                }
            }
            let main_ins = ins_counts
                .into_iter()
                .max_by_key(|&(ins, n)| (n, std::cmp::Reverse(ins)))
                .map(|(ins, _)| ins)
                .unwrap_or(0);
            chan_stats.push(ChanStats {
                ch,
                notes,
                min_note,
                max_note,
                median_note,
                distinct: distinct.len(),
                repetition_pct,
                avg_interval,
                max_leap,
                out_of_scale,
                looped_open,
                percussive,
                main_ins,
            });
        }

        // ---- Slot profiles / arrangement contrast -------------------------
        struct SlotProfile {
            slot: usize,
            pattern: usize,
            rows: usize,
            notes: usize,
            active_channels: Vec<usize>,
            density_per_bar: f64,
        }
        let mut slot_profiles: Vec<SlotProfile> = Vec::new();
        let mut empty_slots: Vec<usize> = Vec::new();
        for slot in 0..orders {
            let pat = module.pattern_for_order(slot);
            let rows = module.pattern_at(pat).map(|p| p.rows).unwrap_or(0);
            let mut notes = 0usize;
            let mut active_channels = Vec::new();
            let mut per_ch_counts = vec![0usize; channels];
            for row in 0..rows {
                for ch in 0..channels {
                    let cell = module.arranger_cell(slot, ch, row);
                    if (1..=96).contains(&cell.note) {
                        notes += 1;
                        per_ch_counts[ch] += 1;
                    }
                }
            }
            for ch in 0..channels {
                if per_ch_counts[ch] > 0 {
                    active_channels.push(ch);
                }
            }
            if notes == 0 {
                empty_slots.push(slot);
            }
            let bars = rows.div_ceil(ROWS_PER_BAR).max(1);
            slot_profiles.push(SlotProfile {
                slot,
                pattern: pat,
                rows,
                notes,
                active_channels,
                density_per_bar: notes as f64 / bars as f64,
            });
        }

        // ---- Issues ------------------------------------------------------
        #[derive(Clone)]
        struct Issue {
            code: &'static str,
            severity: &'static str,
            message: String,
            suggestion: &'static str,
            suggested_tool: Option<&'static str>,
            pattern: Option<usize>,
            slot: Option<usize>,
            ch: Option<usize>,
            rows: Option<Vec<usize>>,
            channels: Option<Vec<usize>>,
        }
        let mut issues: Vec<Issue> = Vec::new();
        let total_notes: usize = note_recs.len();

        if total_notes == 0 {
            issues.push(Issue {
                code: "no_notes",
                severity: "warn",
                message: "The song has no notes in any order slot.".into(),
                suggestion: "Write parts with write_track (chords, lengths, auto-OFF) or generate a starter groove.", 
                suggested_tool: Some("write_track"),
                pattern: None,
                slot: None,
                ch: None,
                rows: None,
                channels: None,
            });
        }

        for pa in &pattern_analyses {
            let mut grouped_scale: std::collections::BTreeMap<usize, Vec<(usize, u8)>> =
                std::collections::BTreeMap::new();
            for &(ch, row, note, _ins) in &pa.out_of_scale {
                grouped_scale.entry(ch).or_default().push((row, note));
            }
            for (ch, list) in grouped_scale {
                let rows: Vec<usize> = list.iter().map(|(r, _)| *r).collect();
                let examples: Vec<String> = list
                    .iter()
                    .take(4)
                    .map(|(r, n)| format!("{}@{}", note_to_string(*n), r))
                    .collect();
                issues.push(Issue {
                    code: "out_of_scale_notes",
                    severity: if list.len() >= 3 { "warn" } else { "info" },
                    message: format!(
                        "P{:02X} CH{:02} has {} note(s) outside the {} {} scale ({}).",
                        pa.pattern,
                        ch + 1,
                        list.len(),
                        crate::model::JAM_ROOT_NAMES[root as usize],
                        module.scale_name(),
                        examples.join(", ")
                    ),
                    suggestion: "Snap/rewrite these notes to scale tones, or enable scale lock and use snap_to_scale.",
                    suggested_tool: Some("write_track"),
                    pattern: Some(pa.pattern),
                    slot: None,
                    ch: Some(ch),
                    rows: Some(rows.into_iter().take(16).collect()),
                    channels: None,
                });
            }

            for &(ch, ins, start_row) in &pa.looped_open {
                issues.push(Issue {
                    code: "looped_note_without_off",
                    severity: "warn",
                    message: format!(
                        "P{:02X} CH{:02} starts a looped instrument I{:02} at row {start_row} with no OFF/retrigger before the pattern ends; it will bleed into the next order.",
                        pa.pattern,
                        ch + 1,
                        ins
                    ),
                    suggestion: "Write OFF at the last free row or give notes a length (write_track auto-closes looped patches).",
                    suggested_tool: Some("write_track"),
                    pattern: Some(pa.pattern),
                    slot: None,
                    ch: Some(ch),
                    rows: Some(vec![start_row]),
                    channels: None,
                });
            }

            let mut grouped_missing: std::collections::BTreeMap<usize, Vec<usize>> =
                std::collections::BTreeMap::new();
            for &(ch, row) in &pa.missing_ins {
                grouped_missing.entry(ch).or_default().push(row);
            }
            for (ch, rows) in grouped_missing {
                issues.push(Issue {
                    code: "note_without_instrument",
                    severity: "warn",
                    message: format!(
                        "P{:02X} CH{:02} has {} note(s) at rows {:?} but no instrument number is ever set on that channel.",
                        pa.pattern,
                        ch + 1,
                        rows.len(),
                        rows.iter().take(8).collect::<Vec<_>>()
                    ),
                    suggestion: "Set ins on the note/cell or pass a top-level ins to write_track.",
                    suggested_tool: Some("write_track"),
                    pattern: Some(pa.pattern),
                    slot: None,
                    ch: Some(ch),
                    rows: Some(rows.into_iter().take(16).collect()),
                    channels: None,
                });
            }

            let mut grouped_dense: std::collections::BTreeMap<usize, Vec<(usize, usize)>> =
                std::collections::BTreeMap::new();
            for &(ch, bar, count) in &pa.dense {
                grouped_dense.entry(ch).or_default().push((bar, count));
            }
            for (ch, bars) in grouped_dense {
                let desc: Vec<String> = bars
                    .iter()
                    .take(4)
                    .map(|(bar, count)| format!("bar {} ({} notes)", bar + 1, count))
                    .collect();
                issues.push(Issue {
                    code: "dense_part",
                    severity: "info",
                    message: format!(
                        "P{:02X} CH{:02} is busy: {}.",
                        pa.pattern,
                        ch + 1,
                        desc.join(", ")
                    ),
                    suggestion: "Leave rests or thin the line; dense 16th runs mask other parts.",
                    suggested_tool: Some("transform_pattern"),
                    pattern: Some(pa.pattern),
                    slot: None,
                    ch: Some(ch),
                    rows: None,
                    channels: None,
                });
            }

            if !pa.zero_vol.is_empty() {
                let rows: Vec<usize> = pa.zero_vol.iter().map(|(_, r)| *r).collect();
                let chs: Vec<usize> = {
                    let mut s: Vec<usize> = pa.zero_vol.iter().map(|(c, _)| *c).collect();
                    s.sort_unstable();
                    s.dedup();
                    s
                };
                issues.push(Issue {
                    code: "zero_volume_note",
                    severity: "warn",
                    message: format!(
                        "P{:02X} has {} note(s) whose volume column is set to 0 (silent).",
                        pa.pattern,
                        pa.zero_vol.len()
                    ),
                    suggestion: "Raise their volume (1..64) or remove the cells.",
                    suggested_tool: Some("write_track"),
                    pattern: Some(pa.pattern),
                    slot: None,
                    ch: None,
                    rows: Some(rows.into_iter().take(16).collect()),
                    channels: Some(chs),
                });
            }

            if !pa.clashes.is_empty() {
                let rows: Vec<usize> = {
                    let mut s: BTreeSet<usize> = pa.clashes.iter().map(|c| c.0).collect();
                    std::mem::take(&mut s).into_iter().collect()
                };
                let (row, ca, cb, na, nb) = pa.clashes[0];
                issues.push(Issue {
                    code: "harmonic_semitone_clash",
                    severity: "info",
                    message: format!(
                        "P{:02X} has {} beat row(s) with a semitone clash between active notes (e.g. row {row}: CH{:02} {} vs CH{:02} {}).",
                        pa.pattern,
                        rows.len(),
                        ca + 1,
                        note_to_string(na),
                        cb + 1,
                        note_to_string(nb)
                    ),
                    suggestion: "Check chord voicings; spread voices or use chord tones on strong beats.",
                    suggested_tool: Some("write_track"),
                    pattern: Some(pa.pattern),
                    slot: None,
                    ch: None,
                    rows: Some(rows.into_iter().take(16).collect()),
                    channels: Some(vec![ca, cb]),
                });
            }
        }

        // Register overlap between pitched channels (median within 5 semitones).
        for i in 0..chan_stats.len() {
            for j in i + 1..chan_stats.len() {
                let a = &chan_stats[i];
                let b = &chan_stats[j];
                if a.percussive || b.percussive || a.notes < 4 || b.notes < 4 {
                    continue;
                }
                // Same instrument used across channels is usually a chord/voicing or
                // layering, not two competing lead parts.
                if a.main_ins != 0 && a.main_ins == b.main_ins {
                    continue;
                }
                let diff = (a.median_note as i32 - b.median_note as i32).abs();
                if diff <= 5 {
                    issues.push(Issue {
                        code: "register_overlap",
                        severity: "info",
                        message: format!(
                            "CH{:02} (median {}) and CH{:02} (median {}) occupy the same register (within {} semitones).",
                            a.ch + 1,
                            note_to_string(a.median_note),
                            b.ch + 1,
                            note_to_string(b.median_note),
                            diff
                        ),
                        suggestion: "Move one part an octave away or pan them apart; check which should lead.",
                        suggested_tool: Some("transform_pattern"),
                        pattern: None,
                        slot: None,
                        ch: Some(a.ch),
                        rows: None,
                        channels: Some(vec![a.ch, b.ch]),
                    });
                }
            }
        }

        // Melodic/repetition diagnostics per channel.
        for st in &chan_stats {
            if st.percussive || st.notes < 8 {
                continue;
            }
            if st.notes >= 16 && (st.distinct <= 2 || st.repetition_pct >= 75.0) {
                issues.push(Issue {
                    code: "repetitive_part",
                    severity: "info",
                    message: format!(
                        "CH{:02} is repetitive: {} notes, {} distinct pitch(es), {:.0}% consecutive repeats.",
                        st.ch + 1,
                        st.notes,
                        st.distinct,
                        st.repetition_pct
                    ),
                    suggestion: "Add a variation: transpose a phrase, change the rhythm on the last bar, or use transform_pattern/groove.",
                    suggested_tool: Some("transform_pattern"),
                    pattern: None,
                    slot: None,
                    ch: Some(st.ch),
                    rows: None,
                    channels: None,
                });
            }
            if st.notes >= 8 && st.max_leap >= 19 && st.avg_interval > 7.0 {
                issues.push(Issue {
                    code: "wide_melodic_leaps",
                    severity: "info",
                    message: format!(
                        "CH{:02} jumps widely: max leap {} semitones, average interval {:.1}.",
                        st.ch + 1,
                        st.max_leap,
                        st.avg_interval
                    ),
                    suggestion: "Connect large jumps with passing tones or bring the line into a single register.",
                    suggested_tool: Some("transform_pattern"),
                    pattern: None,
                    slot: None,
                    ch: Some(st.ch),
                    rows: None,
                    channels: None,
                });
            }
        }

        // Arrangement diagnostics.
        if orders <= 1 {
            issues.push(Issue {
                code: "single_order",
                severity: "warn",
                message: "The song has only one order slot; arrangement contrast is not possible yet.".into(),
                suggestion: "Clone patterns and build intro/A/B sections with arrange_song/edit_arrangement.",
                suggested_tool: Some("arrange_song"),
                pattern: None,
                slot: None,
                ch: None,
                rows: None,
                channels: None,
            });
        }
        if !empty_slots.is_empty() {
            issues.push(Issue {
                code: "empty_orders",
                severity: "warn",
                message: format!(
                    "{} order slot(s) contain no notes: {:?}.",
                    empty_slots.len(),
                    &empty_slots[..empty_slots.len().min(12)]
                ),
                suggestion: "Fill or remove them with edit_arrangement/set_matrix_orders.",
                suggested_tool: Some("edit_arrangement"),
                pattern: None,
                slot: None,
                ch: None,
                rows: None,
                channels: None,
            });
        }
        // Long identical runs.
        let mut run_start = 0usize;
        for slot in 1..=orders {
            let same = slot < orders
                && slot_profiles[slot].pattern == slot_profiles[slot - 1].pattern
                && slot_profiles[slot].active_channels == slot_profiles[slot - 1].active_channels;
            if !same {
                let run_len = slot - run_start;
                if run_len >= 5 {
                    issues.push(Issue {
                        code: "repetitive_sections",
                        severity: "info",
                        message: format!(
                            "Slots {}..{} repeat the same pattern/instrumentation {} times in a row.",
                            run_start,
                            slot - 1,
                            run_len
                        ),
                        suggestion: "Add a variation, fill, or breakdown so the repeat stays interesting.",
                        suggested_tool: Some("clone_pattern"),
                        pattern: Some(slot_profiles[run_start].pattern),
                        slot: Some(run_start),
                        ch: None,
                        rows: None,
                        channels: None,
                    });
                }
                run_start = slot;
            }
        }
        if orders >= 4 && !slot_profiles.is_empty() {
            let first_channels = &slot_profiles[0].active_channels;
            let all_same_channels = slot_profiles
                .iter()
                .all(|s| &s.active_channels == first_channels);
            let min_notes = slot_profiles.iter().map(|s| s.notes).min().unwrap_or(0);
            let max_notes = slot_profiles.iter().map(|s| s.notes).max().unwrap_or(0);
            let variation = max_notes.saturating_sub(min_notes);
            if all_same_channels && variation <= (max_notes / 10).max(2) {
                issues.push(Issue {
                    code: "no_section_contrast",
                    severity: "info",
                    message: format!(
                        "All {} order slots use the same channels and almost the same note count ({}..{} notes).",
                        orders, min_notes, max_notes
                    ),
                    suggestion: "Vary instrumentation, add a break or build-up, and use fills to mark transitions.",
                    suggested_tool: Some("edit_arrangement"),
                    pattern: None,
                    slot: None,
                    ch: None,
                    rows: None,
                    channels: None,
                });
            }
        }
        if !unused_patterns.is_empty() {
            issues.push(Issue {
                code: "unused_patterns",
                severity: "info",
                message: format!(
                    "Pattern(s) {:?} contain notes but are not referenced by any order slot.",
                    unused_patterns
                ),
                suggestion: "Add them to the arrangement or remove them to keep the song focused.",
                suggested_tool: Some("arrange_song"),
                pattern: None,
                slot: None,
                ch: None,
                rows: None,
                channels: None,
            });
        }
        // Dynamics check.
        if total_notes >= 16 {
            if all_velocities.is_empty() {
                issues.push(Issue {
                    code: "flat_velocity",
                    severity: "info",
                    message: "No note uses the volume column; every hit has the same velocity.".into(),
                    suggestion: "Add accents/dynamics with write_track vol (0..64), transform_pattern groove/humanize, or volume-column accents.",
                    suggested_tool: Some("transform_pattern"),
                    pattern: None,
                    slot: None,
                    ch: None,
                    rows: None,
                    channels: None,
                });
            } else {
                let vmin = *all_velocities.iter().min().unwrap_or(&0);
                let vmax = *all_velocities.iter().max().unwrap_or(&0);
                if vmax.saturating_sub(vmin) <= 2 {
                    issues.push(Issue {
                        code: "flat_velocity",
                        severity: "info",
                        message: format!(
                            "Volume-column velocities are nearly flat (values {}..{}).",
                            vmin, vmax
                        ),
                        suggestion: "Vary velocities on accents/ghosts (transform_pattern groove/humanize or write_track vol).",
                        suggested_tool: Some("transform_pattern"),
                        pattern: None,
                        slot: None,
                        ch: None,
                        rows: None,
                        channels: None,
                    });
                }
            }
        }

        // Deterministic priority ordering: warn before info, then code/location.
        let sev_rank = |s: &str| match s {
            "critical" => 0i32,
            "warn" => 1,
            _ => 2,
        };
        issues.sort_by(|a, b| {
            (
                sev_rank(a.severity),
                a.code,
                a.pattern,
                a.slot,
                a.ch,
                a.message.clone(),
            )
                .cmp(&(
                    sev_rank(b.severity),
                    b.code,
                    b.pattern,
                    b.slot,
                    b.ch,
                    b.message.clone(),
                ))
        });
        let issue_count = issues.len();
        let issues_json: Vec<Json> = issues
            .iter()
            .map(|it| {
                let mut fields = vec![
                    ("code", Json::str(it.code)),
                    ("severity", Json::str(it.severity)),
                    ("message", Json::str(it.message.clone())),
                    ("suggestion", Json::str(it.suggestion)),
                ];
                if let Some(tool) = it.suggested_tool {
                    fields.push(("suggested_tool", Json::str(tool)));
                }
                if let Some(p) = it.pattern {
                    fields.push(("pattern", Json::int(p as i64)));
                }
                if let Some(s) = it.slot {
                    fields.push(("slot", Json::int(s as i64)));
                }
                if let Some(c) = it.ch {
                    fields.push(("ch", Json::int(c as i64)));
                }
                if let Some(rows) = &it.rows {
                    fields.push((
                        "rows",
                        Json::Array(rows.iter().map(|&r| Json::int(r as i64)).collect()),
                    ));
                }
                if let Some(chs) = &it.channels {
                    fields.push((
                        "channels",
                        Json::Array(chs.iter().map(|&c| Json::int(c as i64)).collect()),
                    ));
                }
                Json::obj(fields)
            })
            .collect();

        // ---- Scorecard (0..100) ------------------------------------------
        let clamp100 = |v: f64| -> i64 { v.round().clamp(0.0, 100.0) as i64 };
        let mut harmony = 100.0f64;
        if pitched_notes > 0 {
            let ratio = pitched_out_of_scale as f64 / pitched_notes as f64;
            harmony -= ratio * 45.0;
        }
        harmony -= (total_clash_rows as f64 * 2.0).min(15.0);
        let rhythm = clamp100(100.0 - (total_dense as f64 * 5.0).min(30.0));
        let melody_penalties = issues
            .iter()
            .filter(|i| matches!(i.code, "repetitive_part" | "wide_melodic_leaps"))
            .count();
        let melody = clamp100(100.0 - (melody_penalties as f64 * 12.0).min(48.0));
        let mut arrangement = 100.0f64;
        if orders <= 1 {
            arrangement -= 30.0;
        }
        arrangement -= (empty_slots.len() as f64 * 10.0).min(30.0);
        let rep_runs = issues
            .iter()
            .filter(|i| i.code == "repetitive_sections")
            .count();
        arrangement -= (rep_runs as f64 * 10.0).min(20.0);
        if issues.iter().any(|i| i.code == "no_section_contrast") {
            arrangement -= 12.0;
        }
        if issues.iter().any(|i| i.code == "unused_patterns") {
            arrangement -= 5.0;
        }
        let arrangement = clamp100(arrangement);
        let mut hygiene = 100.0f64;
        let looped_groups = pattern_analyses
            .iter()
            .filter(|p| !p.looped_open.is_empty())
            .count();
        hygiene -= (looped_groups as f64 * 12.0).min(48.0);
        let missing_groups = pattern_analyses
            .iter()
            .filter(|p| !p.missing_ins.is_empty())
            .count();
        hygiene -= (missing_groups as f64 * 10.0).min(30.0);
        hygiene -= (total_zero_vol as f64 * 4.0).min(20.0);
        let hygiene_score = clamp100(hygiene);
        let dynamics = if total_notes == 0 {
            50
        } else if all_velocities.is_empty() {
            65
        } else {
            let vmin = *all_velocities.iter().min().unwrap_or(&0);
            let vmax = *all_velocities.iter().max().unwrap_or(&0);
            let spread = vmax.saturating_sub(vmin);
            if spread >= 8 {
                95
            } else if spread >= 3 {
                85
            } else {
                65
            }
        };
        let overall = clamp100(
            harmony * 0.25
                + rhythm as f64 * 0.15
                + melody as f64 * 0.20
                + arrangement as f64 * 0.25
                + hygiene_score as f64 * 0.10
                + dynamics as f64 * 0.05,
        );

        // ---- Summary / metrics JSON --------------------------------------
        let scale_fit_pct = if pitched_notes > 0 {
            ((pitched_notes - pitched_out_of_scale) as f64 / pitched_notes as f64 * 1000.0).round()
                / 10.0
        } else {
            100.0
        };
        let active_channels: Vec<Json> =
            chan_stats.iter().map(|c| Json::int(c.ch as i64)).collect();
        let chan_json: Vec<Json> = chan_stats
            .iter()
            .map(|c| {
                Json::obj(vec![
                    ("ch", Json::int(c.ch as i64)),
                    ("notes", Json::int(c.notes as i64)),
                    ("min_note", Json::str(note_to_string(c.min_note))),
                    ("max_note", Json::str(note_to_string(c.max_note))),
                    ("median_note", Json::str(note_to_string(c.median_note))),
                    (
                        "range_semitones",
                        Json::int((c.max_note - c.min_note) as i64),
                    ),
                    ("distinct_notes", Json::int(c.distinct as i64)),
                    (
                        "repetition_pct",
                        Json::Number((c.repetition_pct * 10.0).round() / 10.0),
                    ),
                    (
                        "avg_interval",
                        Json::Number((c.avg_interval * 10.0).round() / 10.0),
                    ),
                    ("max_leap", Json::int(c.max_leap as i64)),
                    ("out_of_scale", Json::int(c.out_of_scale as i64)),
                    ("looped_open", Json::int(c.looped_open as i64)),
                    ("percussive", Json::Bool(c.percussive)),
                ])
            })
            .collect();
        let slots_json: Vec<Json> = slot_profiles
            .iter()
            .map(|s| {
                Json::obj(vec![
                    ("slot", Json::int(s.slot as i64)),
                    ("pattern", Json::int(s.pattern as i64)),
                    ("rows", Json::int(s.rows as i64)),
                    ("notes", Json::int(s.notes as i64)),
                    (
                        "active_channels",
                        Json::Array(
                            s.active_channels
                                .iter()
                                .map(|&c| Json::int(c as i64))
                                .collect(),
                        ),
                    ),
                    (
                        "density_per_bar",
                        Json::Number((s.density_per_bar * 10.0).round() / 10.0),
                    ),
                ])
            })
            .collect();
        let patterns_json: Vec<Json> = pattern_analyses
            .iter()
            .map(|p| {
                let avg_density = if p.bars > 0 {
                    p.notes as f64 / p.bars as f64
                } else {
                    0.0
                };
                Json::obj(vec![
                    ("pattern", Json::int(p.pattern as i64)),
                    ("rows", Json::int(p.rows as i64)),
                    ("notes", Json::int(p.notes as i64)),
                    (
                        "active_channels",
                        Json::Array(
                            p.active_channels
                                .iter()
                                .map(|&c| Json::int(c as i64))
                                .collect(),
                        ),
                    ),
                    (
                        "density_per_bar",
                        Json::Number((avg_density * 10.0).round() / 10.0),
                    ),
                    ("out_of_scale", Json::int(p.out_of_scale.len() as i64)),
                    ("looped_open", Json::int(p.looped_open.len() as i64)),
                    ("dense_bars", Json::int(p.dense.len() as i64)),
                ])
            })
            .collect();
        let velocity_spread = if all_velocities.is_empty() {
            Json::Null
        } else {
            let vmin = *all_velocities.iter().min().unwrap();
            let vmax = *all_velocities.iter().max().unwrap();
            Json::int((vmax - vmin) as i64)
        };
        let summary = Json::obj(vec![
            (
                "root",
                Json::str(crate::model::JAM_ROOT_NAMES[root as usize]),
            ),
            ("scale", Json::str(module.scale_name())),
            ("scale_lock", Json::Bool(module.scale_lock)),
            ("bpm", Json::int(module.bpm as i64)),
            ("speed", Json::int(module.speed as i64)),
            ("rows_per_beat", Json::int(ROWS_PER_BEAT as i64)),
            ("rows_per_bar", Json::int(ROWS_PER_BAR as i64)),
            ("channels", Json::int(channels as i64)),
            ("orders", Json::int(orders as i64)),
            ("patterns", Json::int(module.patterns.len() as i64)),
            ("used_patterns", Json::int(used_patterns.len() as i64)),
            (
                "unused_patterns",
                Json::Array(
                    unused_patterns
                        .iter()
                        .map(|&p| Json::int(p as i64))
                        .collect(),
                ),
            ),
            ("notes", Json::int(total_notes as i64)),
            ("pitched_notes", Json::int(pitched_notes as i64)),
            (
                "unique_notes",
                Json::int(
                    unique_note_count(&note_recs.iter().map(|r| r.note).collect::<Vec<_>>()) as i64,
                ),
            ),
            ("active_channels", Json::Array(active_channels)),
            ("scale_fit_pct", Json::Number(scale_fit_pct)),
            ("out_of_scale_notes", Json::int(total_out_of_scale as i64)),
            ("looped_open_notes", Json::int(total_looped_open as i64)),
            (
                "note_without_instrument",
                Json::int(total_missing_ins as i64),
            ),
            ("harmonic_clash_rows", Json::int(total_clash_rows as i64)),
            ("dense_bars", Json::int(total_dense as i64)),
            ("zero_volume_notes", Json::int(total_zero_vol as i64)),
            ("velocity_spread", velocity_spread),
            ("issues", Json::int(issue_count as i64)),
        ]);
        let scorecard = Json::obj(vec![
            ("overall", Json::int(overall)),
            ("harmony", Json::int(clamp100(harmony))),
            ("rhythm", Json::int(rhythm)),
            ("melody", Json::int(melody)),
            ("arrangement", Json::int(arrangement)),
            ("sound_hygiene", Json::int(hygiene_score)),
            ("dynamics", Json::int(dynamics)),
        ]);
        Json::obj(vec![
            ("summary", summary),
            ("scorecard", scorecard),
            ("channels", Json::Array(chan_json)),
            ("patterns", Json::Array(patterns_json)),
            ("slots", Json::Array(slots_json)),
            ("issues", Json::Array(issues_json)),
            (
                "note",
                Json::str(
                    "Symbolic critique only (no audio render). Fix highest-severity issues, then re-run analyze_composition and analyze_mix.",
                ),
            ),
        ])
    }
}

fn pattern_note_count(module: &Module, pat_idx: usize) -> usize {
    let Some(pat) = module.pattern_at(pat_idx) else {
        return 0;
    };
    let channels = module.channels.min(MAX_CHANNELS);
    let mut n = 0;
    for row in 0..pat.rows {
        for ch in 0..channels {
            if (1..=96).contains(&pat.get(row, ch, channels).note) {
                n += 1;
            }
        }
    }
    n
}

fn unique_note_count(notes: &[u8]) -> usize {
    notes.iter().copied().collect::<BTreeSet<u8>>().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Json {
        Json::parse(s).unwrap()
    }

    fn add_synth(s: &mut AgentSession, slot: usize, preset: &str) {
        let args = format!(r#"{{"slot":{slot},"preset":"{preset}"}}"#);
        s.call_tool("set_instrument_synth", &parse(&args)).unwrap();
    }

    #[test]
    fn write_track_validates_atomically_writes_chords_lengths_and_offs() {
        let mut s = AgentSession::from_new_song(4);
        add_synth(&mut s, 1, "Saw Bass");
        add_synth(&mut s, 2, "Synth Pluck");
        let depth_before = s.undo_depth();
        let args = parse(
            r#"{
                "pattern": 0,
                "events": [
                    {"bar":0,"beat":0,"step":0,"ch":0,"notes":["C3","Eb3","G3"],"ins":1,"vol":56,"length_beats":1},
                    {"row":999,"ch":0,"note":"C-4"},
                    {"row":1,"ch":0,"note":"Z9"},
                    {"bar":0,"beat":1,"step":2,"ch":0,"notes":["C4","Eb4","G4"],"ins":2,"vol":32,"length":6},
                    {"row":2,"ch":9,"note":"C-4"},
                    {"row":2,"ch":1,"note":"C-4","vol":99},
                    {"row":2,"ch":1,"note":"C-4","fx":"?"}
                ]
            }"#,
        );
        let res = s.call_tool("write_track", &args).unwrap();
        assert_eq!(res.get("applied").and_then(Json::as_i64), Some(2));
        assert_eq!(
            res.get("rejected").and_then(Json::as_array).unwrap().len(),
            5
        );
        assert_eq!(res.get("cells_written").and_then(Json::as_i64), Some(6));
        assert_eq!(res.get("note_offs_added").and_then(Json::as_i64), Some(6));
        assert_eq!(res.get("changed").and_then(Json::as_bool), Some(true));
        assert_eq!(s.undo_depth(), depth_before + 1);
        let p = &s.module.patterns[0];
        assert_eq!(p.get(0, 0, 4).note, parse_note_name("C3").unwrap());
        assert_eq!(p.get(0, 0, 4).instrument, 1);
        assert_eq!(p.get(0, 0, 4).volume, 0x10 + 56);
        assert_eq!(p.get(0, 1, 4).note, parse_note_name("Eb3").unwrap());
        assert_eq!(p.get(0, 2, 4).note, parse_note_name("G3").unwrap());
        // Rejected events left no trace.
        assert_eq!(p.get(1, 0, 4).note, 0);
        assert_eq!(p.get(2, 1, 4).note, 0);
        // Chord 2 resolved to row 6 (bar 0, beat 1, step 2), length 6 -> OFF row 12.
        assert_eq!(p.get(6, 0, 4).note, parse_note_name("C4").unwrap());
        assert_eq!(p.get(6, 0, 4).instrument, 2);
        assert_eq!(p.get(6, 0, 4).volume, 0x10 + 32);
        for ch in 0..3 {
            assert_eq!(p.get(4, ch, 4).note, NOTE_OFF);
            assert_eq!(p.get(12, ch, 4).note, NOTE_OFF);
        }
        // get_pattern decodes the volume column to tracker volume 0..64.
        let pat = s
            .call_tool("get_pattern", &parse(r#"{"pattern":0}"#))
            .unwrap();
        let evs = pat.get("events").and_then(Json::as_array).unwrap();
        let ev0 = evs
            .iter()
            .find(|e| {
                e.get("row").and_then(Json::as_i64) == Some(0)
                    && e.get("ch").and_then(Json::as_i64) == Some(0)
            })
            .unwrap();
        assert_eq!(ev0.get("vol").and_then(Json::as_i64), Some(56));
    }

    #[test]
    fn write_track_auto_off_and_dry_run() {
        let mut s = AgentSession::from_new_song(4);
        add_synth(&mut s, 1, "Saw Bass");
        add_synth(&mut s, 2, "Synth Pluck");
        let depth = s.undo_depth();
        // dry_run reports looped-patch auto OFF without mutating.
        let dry = s
            .call_tool(
                "write_track",
                &parse(
                    r#"{"pattern":0,"dry_run":true,"events":[{"row":0,"ch":0,"note":"C-2","ins":1,"vol":40}]}"#,
                ),
            )
            .unwrap();
        assert_eq!(dry.get("changed").and_then(Json::as_bool), Some(true));
        assert_eq!(dry.get("note_offs_added").and_then(Json::as_i64), Some(1));
        assert_eq!(s.undo_depth(), depth);
        assert_eq!(s.module.patterns[0].get(0, 0, 4).note, 0);

        let args = parse(
            r#"{"pattern":0,"events":[
                {"row":0,"ch":0,"note":"C-2","ins":1,"vol":40},
                {"row":0,"ch":1,"note":"C-3","ins":2,"vol":40},
                {"row":0,"ch":2,"note":"G-2","ins":1,"vol":40}
            ]}"#,
        );
        let res = s.call_tool("write_track", &args).unwrap();
        assert_eq!(res.get("note_offs_added").and_then(Json::as_i64), Some(2));
        assert_eq!(s.undo_depth(), depth + 1);
        let p = &s.module.patterns[0];
        assert_eq!(p.get(63, 0, 4).note, NOTE_OFF);
        assert_eq!(p.get(63, 1, 4).note, 0);
        assert_eq!(p.get(63, 2, 4).note, NOTE_OFF);
        // Re-writing identical events is a no-op and does not push undo.
        let before = s.undo_depth();
        let res2 = s.call_tool("write_track", &args).unwrap();
        assert_eq!(res2.get("changed").and_then(Json::as_bool), Some(false));
        assert_eq!(s.undo_depth(), before);
    }

    #[test]
    fn write_track_reports_snapping_and_set_pattern_notes_is_atomic() {
        let mut s = AgentSession::from_new_song(4);
        add_synth(&mut s, 1, "Saw Bass");
        s.call_tool(
            "set_song_meta",
            &parse(r#"{"scale_root":"C","scale":"MINOR","scale_lock":true}"#),
        )
        .unwrap();
        let res = s
            .call_tool(
                "write_track",
                &parse(
                    r#"{"pattern":0,"events":[
                        {"row":0,"ch":0,"note":"C#4","ins":1,"vol":64},
                        {"row":1,"ch":0,"note":"C-4","ins":1,"vol":64}
                    ]}"#,
                ),
            )
            .unwrap();
        let snapped = res.get("snapped_notes").and_then(Json::as_array).unwrap();
        assert_eq!(snapped.len(), 1);
        assert_eq!(snapped[0].get("from").and_then(Json::as_str), Some("C#4"));
        assert_eq!(snapped[0].get("to").and_then(Json::as_str), Some("C-4"));
        assert_eq!(
            s.module.patterns[0].get(0, 0, 4).note,
            parse_note_name("C-4").unwrap()
        );

        // Invalid events are returned in rejected; valid ones still apply.
        let depth = s.undo_depth();
        let res = s
            .call_tool(
                "set_pattern_notes",
                &parse(
                    r#"{"pattern":0,"snap_to_scale":false,"events":[
                        {"row":4,"ch":1,"note":"E-4","ins":1,"vol":50},
                        {"row":5,"ch":1,"note":"BAD"},
                        {"row":500,"ch":1,"note":"C-4"}
                    ]}"#,
                ),
            )
            .unwrap();
        assert_eq!(res.get("applied").and_then(Json::as_i64), Some(1));
        assert_eq!(
            res.get("rejected").and_then(Json::as_array).unwrap().len(),
            2
        );
        assert_eq!(
            s.module.patterns[0].get(4, 1, 4).note,
            parse_note_name("E-4").unwrap()
        );
        assert_eq!(s.module.patterns[0].get(4, 1, 4).volume, 0x10 + 50);
        assert_eq!(s.module.patterns[0].get(5, 1, 4).note, 0);
        assert_eq!(s.undo_depth(), depth + 1);

        // A call where every event is rejected changes nothing and pushes no undo.
        let depth = s.undo_depth();
        let res = s
            .call_tool(
                "set_pattern_notes",
                &parse(r#"{"pattern":0,"events":[{"row":5,"ch":1,"note":"BAD"}]}"#),
            )
            .unwrap();
        assert_eq!(res.get("changed").and_then(Json::as_bool), Some(false));
        assert_eq!(res.get("applied").and_then(Json::as_i64), Some(0));
        assert_eq!(s.undo_depth(), depth);
    }

    #[test]
    fn analyze_composition_reports_musical_issues_and_scorecard() {
        let mut s = AgentSession::from_new_song(4);
        add_synth(&mut s, 1, "Saw Bass");
        add_synth(&mut s, 2, "Synth Pluck");
        add_synth(&mut s, 3, "Synth Pluck");
        s.call_tool(
            "set_song_meta",
            &parse(r#"{"scale_root":"C","scale":"MINOR","scale_lock":true}"#),
        )
        .unwrap();
        let mut events: Vec<String> = Vec::new();
        // ch0: 16 mostly repeated C-3 notes with one F#3 (out of scale).
        for i in 0..16 {
            let row = i * 4;
            let note = if i == 8 { "F#3" } else { "C-3" };
            events.push(format!(
                r#"{{"row":{row},"ch":0,"note":"{note}","ins":2,"vol":40}}"#
            ));
        }
        // ch1: looped Saw Bass note left open at pattern end.
        events.push(r#"{"row":0,"ch":1,"note":"C-3","ins":1,"vol":40}"#.into());
        // ch2: dense C#3 run (out of scale, dense bar, clashes with C-3).
        for row in 0..10 {
            events.push(format!(
                r#"{{"row":{row},"ch":2,"note":"C#3","ins":3,"vol":40}}"#
            ));
        }
        // ch3: note with no instrument number anywhere on the channel.
        events.push(r#"{"row":0,"ch":3,"note":"G-4","vol":40}"#.into());
        let args = parse(&format!(
            r#"{{"pattern":0,"snap_to_scale":false,"auto_off":false,"events":[{}]}}"#,
            events.join(",")
        ));
        let wr = s.call_tool("write_track", &args).unwrap();
        assert_eq!(
            wr.get("rejected").and_then(Json::as_array).unwrap().len(),
            0,
            "{wr:?}"
        );

        let depth = s.undo_depth();
        let comp = s
            .call_tool("analyze_composition", &Json::obj(vec![]))
            .unwrap();
        assert_eq!(s.undo_depth(), depth, "critique must be read-only");
        let issues = comp.get("issues").and_then(Json::as_array).unwrap();
        let codes: Vec<&str> = issues
            .iter()
            .filter_map(|i| i.get("code").and_then(Json::as_str))
            .collect();
        for want in [
            "looped_note_without_off",
            "out_of_scale_notes",
            "note_without_instrument",
            "dense_part",
            "harmonic_semitone_clash",
            "register_overlap",
            "repetitive_part",
            "flat_velocity",
            "single_order",
        ] {
            assert!(codes.contains(&want), "missing {want}: {codes:?}");
        }
        let summary = comp.get("summary").unwrap();
        assert_eq!(
            summary.get("looped_open_notes").and_then(Json::as_i64),
            Some(1)
        );
        assert_eq!(
            summary
                .get("note_without_instrument")
                .and_then(Json::as_i64),
            Some(1)
        );
        assert!(
            summary
                .get("out_of_scale_notes")
                .and_then(Json::as_i64)
                .unwrap()
                >= 11
        );
        let score = comp.get("scorecard").unwrap();
        for k in [
            "overall",
            "harmony",
            "rhythm",
            "melody",
            "arrangement",
            "sound_hygiene",
            "dynamics",
        ] {
            let v = score.get(k).and_then(Json::as_i64).unwrap();
            assert!((0..=100).contains(&v), "{k} out of range: {v}");
        }
        assert!(score.get("harmony").and_then(Json::as_i64).unwrap() < 100);
        assert!(score.get("sound_hygiene").and_then(Json::as_i64).unwrap() < 100);
        assert!(score.get("arrangement").and_then(Json::as_i64).unwrap() < 100);
        // Alias + deterministic output.
        let again = s.call_tool("critique_song", &Json::obj(vec![])).unwrap();
        assert_eq!(comp.to_json_string(), again.to_json_string());
    }

    #[test]
    fn analyze_composition_flags_repetitive_empty_and_unused_sections() {
        let mut s = AgentSession::from_new_song(4);
        add_synth(&mut s, 1, "Synth Pluck");
        s.call_tool(
            "write_track",
            &parse(r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C-4","ins":1,"vol":40}]}"#),
        )
        .unwrap();
        // Pattern 1 has a note but stays unused; pattern 2 is empty.
        s.call_tool("create_pattern", &parse(r#"{"add_to_order":false}"#))
            .unwrap();
        s.call_tool("create_pattern", &parse(r#"{"add_to_order":false}"#))
            .unwrap();
        s.call_tool(
            "write_track",
            &parse(r#"{"pattern":1,"events":[{"row":0,"ch":0,"note":"D-4","ins":1,"vol":40}]}"#),
        )
        .unwrap();
        s.call_tool("set_matrix_orders", &parse(r#"{"orders":[0,0,0,0,0,2]}"#))
            .unwrap();
        let comp = s
            .call_tool("analyze_composition", &Json::obj(vec![]))
            .unwrap();
        let codes: Vec<&str> = comp
            .get("issues")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .filter_map(|i| i.get("code").and_then(Json::as_str))
            .collect();
        for want in ["repetitive_sections", "empty_orders", "unused_patterns"] {
            assert!(codes.contains(&want), "missing {want}: {codes:?}");
        }
        assert!(!codes.contains(&"single_order"));
    }

    #[test]
    fn agent_guide_lists_composition_tools_and_rules() {
        let mut s = AgentSession::from_new_song(4);
        add_synth(&mut s, 1, "Saw Bass");
        s.call_tool(
            "write_track",
            &parse(r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C-2","ins":1,"vol":40}]}"#),
        )
        .unwrap();
        let guide = s.call_tool("get_agent_guide", &Json::obj(vec![])).unwrap();
        let text = guide.to_json_string();
        assert!(text.contains("analyze_composition"));
        assert!(text.contains("write_track"));
        let suggested = guide
            .get("suggested_next")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap_or("").contains("analyze_composition"));
        assert!(suggested);
    }
}
