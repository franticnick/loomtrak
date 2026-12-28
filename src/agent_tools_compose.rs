//! High-level composition tools for MCP / AI agents:
//! - `write_track`: atomic, validated pattern writing with bar/beat addressing,
//!   chords across channels, note lengths / automatic OFF and structured
//!   rejection/warning feedback.
//! - `analyze_composition`: deterministic symbolic song critique (key fit,
//!   looped-note bleed, register overlap, rhythm/density, arrangement contrast,
//!   dynamics) with a numeric scorecard and actionable issues.

use std::collections::HashSet;

use crate::agent_api::{parse_instrument_slot, parse_note_name, AgentSession};
use crate::json::Json;
use crate::model::{
    effect_from_char, note_to_string, snap_note_to_mask, Cell, Module, Pattern, MAX_CHANNELS,
    NOTE_OFF,
};
use crate::music_theory::{
    note_from_degree, parse_chord_json, parse_degree_json, resolve_chord_quality,
    resolve_scale_from_args, voice_chord, ScaleInfo,
};
use crate::synth::SoundModel;

pub(crate) const ROWS_PER_BEAT: usize = 4;
pub(crate) const ROWS_PER_BAR: usize = 16;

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
    scale: ScaleInfo,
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
            let slot = if v.as_u64() == Some(0) {
                Some(0u8)
            } else {
                parse_instrument_slot(v).map(|s| s as u8)
            };
            Some(slot.ok_or(
                "'ins' must be a 1-based instrument slot 0..=128 (decimal or UI hex like \"0D\")",
            )?)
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
    let has_degree = ev.get("degree").is_some();
    let roman_val = ev.get("roman").or_else(|| ev.get("chord"));
    let has_roman = roman_val.is_some();
    let note_modes = has_note as u8 + has_notes as u8 + has_degree as u8 + has_roman as u8;
    if note_modes > 1 {
        return Err(
            "use only one of 'note', 'notes', 'degree' or 'roman'/'chord' in an event".into(),
        );
    }
    let has_note_input = note_modes > 0;
    if !has_note_input
        && fields.ins.is_none()
        && fields.vol.is_none()
        && fields.fx.is_none()
        && fields.param.is_none()
    {
        return Err("event has no note/notes/degree/roman/ins/vol/fx/param to write".into());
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
    if length_rows.is_some() && !has_note_input {
        return Err("'length' requires a note, notes, degree or roman chord".into());
    }

    let ev_snap = ev
        .get("quantize_to_scale")
        .or_else(|| ev.get("snap_notes_to_scale"))
        .or_else(|| ev.get("snap_to_scale"))
        .and_then(Json::as_bool)
        .unwrap_or(ctx.snap);
    let snap_one = |raw: u8| -> u8 {
        if ev_snap && (1..=96).contains(&raw) {
            snap_note_to_mask(raw, ctx.root, ctx.mask)
        } else {
            raw
        }
    };

    let mut ops = Vec::new();
    let mut local_snapped = Vec::new();

    let mut chord_notes: Option<Vec<u8>> = None;
    let mut single_note: Option<(u8, bool)> = None;
    if let Some(notes_val) = ev.get("notes") {
        let arr = notes_val
            .as_array()
            .ok_or("'notes' must be an array of note names")?;
        if arr.is_empty() {
            return Err("'notes' must not be empty".into());
        }
        let mut notes = Vec::with_capacity(arr.len());
        for (i, nv) in arr.iter().enumerate() {
            let raw = parse_note_json(nv)?;
            if !(1..=96).contains(&raw) {
                return Err(format!(
                    "chord note at index {i} must be pitched (1..=96), got {}",
                    note_to_string(raw)
                ));
            }
            notes.push(raw);
        }
        chord_notes = Some(notes);
    } else if has_degree {
        let (deg, acc) = parse_degree_json(ev.get("degree").unwrap())?;
        let oct = ev.get("octave").and_then(Json::as_i64).unwrap_or(4);
        if !(0..=7).contains(&oct) {
            return Err(format!("octave {oct} out of range 0..=7"));
        }
        let raw =
            note_from_degree(ctx.scale.root, &ctx.scale.intervals, deg, oct as i32)? as i32 + acc;
        if !(1..=96).contains(&raw) {
            return Err(format!(
                "degree {deg} resolves outside C-0..B-7 (got note byte {raw})"
            ));
        }
        single_note = Some((raw as u8, acc == 0));
    } else if let Some(rv) = roman_val {
        let roman = parse_chord_json(rv)?;
        let oct = ev.get("octave").and_then(Json::as_i64).unwrap_or(4);
        if !(0..=7).contains(&oct) {
            return Err(format!("octave {oct} out of range 0..=7"));
        }
        let voicing = ev.get("voicing").and_then(Json::as_str);
        let quality = resolve_chord_quality(&ctx.scale, &roman, voicing)?;
        let inversion = ev.get("inversion").and_then(Json::as_i64).unwrap_or(0) as i32;
        let notes = voice_chord(
            &ctx.scale,
            &roman,
            quality,
            oct as i32,
            inversion,
            &[],
            1,
            96,
            false,
        )?;
        chord_notes = Some(notes);
    } else if has_note {
        single_note = Some((parse_note_json(ev.get("note").unwrap())?, true));
    }

    if let Some(raw_notes) = chord_notes {
        let channels_override = match ev.get("channels") {
            Some(v) => Some(
                v.as_array()
                    .ok_or("'channels' must be an array of 0-based channel indices")?,
            ),
            None => None,
        };
        if let Some(cs) = channels_override {
            if cs.len() != raw_notes.len() {
                return Err(format!(
                    "'channels' ({}) must have the same length as the chord notes ({})",
                    cs.len(),
                    raw_notes.len()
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
        for (i, &raw) in raw_notes.iter().enumerate() {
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
                        base + raw_notes.len(),
                        ctx.channels
                    ));
                }
                c
            };
            if !used.insert(ch) {
                return Err(format!("duplicate channel {ch} in chord"));
            }
            // Roman chords are voiced with explicit qualities (sus/add9 etc.),
            // so they are never force-snapped; notes[] still follows snap.
            let note = if has_roman { raw } else { snap_one(raw) };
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
    } else if let Some((raw, allow_snap)) = single_note {
        let ch = ev_ch_raw.ok_or("missing 'ch' (or top-level default ch)")?;
        let note = if allow_snap { snap_one(raw) } else { raw };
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

pub(crate) fn instrument_loops(module: &Module, ins_num: u8) -> bool {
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

pub(crate) fn instrument_is_drum(module: &Module, ins_num: u8) -> bool {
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

pub(crate) fn effective_instrument_at(pat: &Pattern, channels: usize, ch: usize, row: usize) -> u8 {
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
            .or_else(|| args.get("quantize_to_scale"))
            .or_else(|| args.get("snap_notes_to_scale"))
            .and_then(Json::as_bool)
            .unwrap_or(self.module.scale_snaps());
        let scale = resolve_scale_from_args(&self.module, args)?;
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
                let slot = if v.as_u64() == Some(0) {
                    Some(0u8)
                } else {
                    parse_instrument_slot(v).map(|s| s as u8)
                };
                Some(slot.ok_or(
                    "'ins' must be a 1-based instrument slot 0..=128 (decimal or UI hex like \"0D\")",
                )?)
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
            root: scale.root,
            mask: scale.mask,
            snap,
            default_ch,
            default_ins,
            scale,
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::note_in_scale_mask;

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
    fn write_track_accepts_degrees_romans_and_quantize_aliases() {
        let mut s = AgentSession::from_new_song(8);
        add_synth(&mut s, 1, "Synth Pluck");
        add_synth(&mut s, 2, "Synth Pluck");
        let out = s
            .call_tool(
                "write_track",
                &parse(
                    r#"{
                        "pattern":0,"key":"C","scale":"MAJOR","quantize_to_scale":false,
                        "events":[
                            {"row":0,"ch":0,"degree":1,"octave":4,"ins":1,"vol":50,"length":2},
                            {"row":2,"ch":0,"degree":5,"octave":4,"ins":1,"vol":50},
                            {"row":4,"ch":0,"degree":"b3","octave":4,"ins":1,"vol":50},
                            {"row":6,"ch":0,"degree":8,"octave":4,"ins":1,"vol":50},
                            {"row":8,"ch":0,"roman":"i","voicing":"triad","octave":4,"ins":2,"vol":46,"length":4},
                            {"row":14,"ch":4,"roman":"V7","octave":4,"ins":2,"vol":46}
                        ]
                    }"#,
                ),
            )
            .unwrap();
        assert_eq!(out.get("rejected").unwrap().as_array().unwrap().len(), 0);
        let pat = &s.module.patterns[0];
        let ch = s.module.channels;
        assert_eq!(note_to_string(pat.get(0, 0, ch).note), "C-4");
        assert_eq!(note_to_string(pat.get(2, 0, ch).note), "G-4");
        assert_eq!(
            pat.get(4, 0, ch).note as i32,
            pat.get(0, 0, ch).note as i32 + 3
        );
        assert_eq!(note_to_string(pat.get(6, 0, ch).note), "C-5");
        // Roman minor triad in C major (case drives quality): C-Eb-G.
        let base = pat.get(8, 0, ch).note;
        let rel: Vec<i32> = (0..3)
            .map(|i| pat.get(8, i, ch).note as i32 - base as i32)
            .collect();
        assert_eq!(rel, vec![0, 3, 7]);
        // V7 in C major: dominant 7th chord across channels 4..8.
        let base = pat.get(14, 4, ch).note;
        let rel: Vec<i32> = (0..4)
            .map(|i| pat.get(14, 4 + i, ch).note as i32 - base as i32)
            .collect();
        let mut sorted = rel.clone();
        sorted.sort_unstable();
        assert_eq!(sorted.len(), 4);
        let pcs: Vec<i32> = sorted.iter().map(|v| v.rem_euclid(12)).collect();
        let mut expect = vec![0, 4, 7, 10];
        expect.sort_unstable();
        assert_eq!(pcs, expect);

        // Explicit key/scale override for degree input (A minor degree 1 -> A-4).
        let a = s
            .call_tool(
                "write_track",
                &parse(
                    r#"{"pattern":0,"key":"A","scale":"MINOR","quantize_to_scale":false,"events":[{"row":20,"ch":0,"degree":1,"octave":4,"ins":1}]}"#,
                ),
            )
            .unwrap();
        assert_eq!(a.get("rejected").unwrap().as_array().unwrap().len(), 0);
        assert_eq!(
            note_to_string(s.module.patterns[0].get(20, 0, ch).note),
            "A-4"
        );

        // quantize_to_scale / snap_notes_to_scale snap out-of-scale notes.
        let q = s
            .call_tool(
                "write_track",
                &parse(
                    r#"{"pattern":0,"key":"C","scale":"MAJOR","quantize_to_scale":true,"snap_notes_to_scale":true,
                        "events":[
                            {"row":24,"ch":1,"note":"C#4","ins":1},
                            {"row":25,"ch":1,"note":"F#4","ins":1}
                        ]}"#,
                ),
            )
            .unwrap();
        assert!(!q
            .get("snapped_notes")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        for r in [24, 25] {
            let n = s.module.patterns[0].get(r, 1, ch).note;
            assert!(note_in_scale_mask(n, 0, 0x0AB5));
        }
    }

    #[test]
    fn transform_pattern_supports_diatonic_invert_retrograde_arp_legato_and_cleanup() {
        let mut s = AgentSession::from_new_song(8);
        add_synth(&mut s, 1, "Synth Pluck");
        let base = [
            r#"{"row":0,"ch":0,"note":"C-4","ins":1}"#,
            r#"{"row":1,"ch":0,"note":"OFF"}"#,
            r#"{"row":2,"ch":0,"note":"E-4","ins":1}"#,
            r#"{"row":3,"ch":0,"note":"OFF"}"#,
            r#"{"row":4,"ch":0,"note":"OFF"}"#,
            r#"{"row":6,"ch":0,"note":"G-4","ins":1}"#,
            r#"{"row":8,"ch":1,"note":"C-4","ins":1}"#,
            r#"{"row":10,"ch":1,"note":"D-4","ins":1}"#,
            r#"{"row":12,"ch":2,"note":"C#4","ins":1}"#,
        ];
        let args = format!(r#"{{"pattern":0,"events":[{}]}}"#, base.join(","));
        s.call_tool("write_track", &parse(&args)).unwrap();
        let ch = s.module.channels;

        // quantize_to_scale snaps an out-of-scale note and reports changes.
        let q = s
            .call_tool(
                "transform_pattern",
                &parse(
                    r#"{"pattern":0,"op":"quantize_to_scale","key":"C","scale":"MAJOR","ch":2,"row_start":12,"row_end":13}"#,
                ),
            )
            .unwrap();
        assert_eq!(q.get("affected").unwrap().as_i64(), Some(1));
        let n = s.module.patterns[0].get(12, 2, ch).note;
        assert!(note_in_scale_mask(n, 0, 0x0AB5));

        // diatonic transpose: C -> E in C major (2 scale steps).
        let td = s
            .call_tool(
                "transform_pattern",
                &parse(
                    r#"{"pattern":0,"op":"transpose_diatonic","key":"C","scale":"MAJOR","ch":0,"row_start":0,"row_end":1,"steps":2}"#,
                ),
            )
            .unwrap();
        assert_eq!(td.get("affected").unwrap().as_i64(), Some(1));
        assert_eq!(
            note_to_string(s.module.patterns[0].get(0, 0, ch).note),
            "E-4"
        );

        // restore C for later checks, then invert around C.
        s.call_tool(
            "write_track",
            &parse(r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C-4","ins":1}]}"#),
        )
        .unwrap();
        let inv = s
            .call_tool(
                "transform_pattern",
                &parse(
                    r#"{"pattern":0,"op":"invert","key":"C","scale":"MAJOR","ch":0,"row_start":2,"row_end":3,"axis":"C-4"}"#,
                ),
            )
            .unwrap();
        assert_eq!(inv.get("affected").unwrap().as_i64(), Some(1));
        assert_eq!(
            note_to_string(s.module.patterns[0].get(2, 0, ch).note),
            "A-3"
        );

        // retrograde reverses the row sequence on a channel range.
        let rt = s
            .call_tool(
                "transform_pattern",
                &parse(r#"{"pattern":0,"op":"retrograde","ch":1,"row_start":8,"row_end":12}"#),
            )
            .unwrap();
        assert!(rt.get("affected").unwrap().as_i64().unwrap() > 0);
        assert_eq!(s.module.patterns[0].get(8, 1, ch).note, 0);
        assert_eq!(
            note_to_string(s.module.patterns[0].get(9, 1, ch).note),
            "D-4"
        );
        assert_eq!(
            note_to_string(s.module.patterns[0].get(11, 1, ch).note),
            "C-4"
        );

        // arpeggiate writes the arp effect on pitched cells.
        let arp = s
            .call_tool(
                "transform_pattern",
                &parse(
                    r#"{"pattern":0,"op":"arpeggiate","ch":0,"row_start":0,"row_end":1,"chord":"minor"}"#,
                ),
            )
            .unwrap();
        assert_eq!(arp.get("affected").unwrap().as_i64(), Some(1));
        let cell = s.module.patterns[0].get(0, 0, ch);
        assert_eq!(cell.effect, crate::model::FX_ARPEGGIO);
        assert_eq!(cell.param, 0x37);

        // legato removes an OFF between two pitched notes.
        let leg = s
            .call_tool(
                "transform_pattern",
                &parse(r#"{"pattern":0,"op":"legato","ch":0,"row_start":0,"row_end":3}"#),
            )
            .unwrap();
        assert_eq!(leg.get("affected").unwrap().as_i64(), Some(1));
        assert_eq!(s.module.patterns[0].get(1, 0, ch).note, 0);

        // off_cleanup removes duplicate OFFs (row4 after row3) and keeps the first.
        let cl = s
            .call_tool(
                "transform_pattern",
                &parse(r#"{"pattern":0,"op":"off_cleanup","ch":0,"row_start":3,"row_end":5}"#),
            )
            .unwrap();
        assert_eq!(cl.get("affected").unwrap().as_i64(), Some(1));
        assert_eq!(s.module.patterns[0].get(4, 0, ch).note, 0);
    }
}
