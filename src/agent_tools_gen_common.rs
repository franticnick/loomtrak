//! Shared parsing/commit helpers for the music-theory and generator tools.

use std::collections::{BTreeMap, HashSet};

use crate::agent_api::{parse_instrument_slot, parse_note_name, AgentSession};
use crate::json::Json;
use crate::model::{Cell, Pattern, NOTE_OFF};
use crate::music_theory::{invert_note_diatonic, note_degree_index, register_notes, ScaleInfo};

pub(crate) const ROWS_PER_BAR: usize = 16;

#[derive(Clone, Copy)]
pub(crate) struct GenNote {
    pub row: usize,
    pub len: usize,
    pub note: u8,
    pub ins: u8,
    pub vol: u8,
    pub fx: u8,
    pub param: u8,
}

pub(crate) fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub(crate) fn parse_pattern_arg(session: &AgentSession, args: &Json) -> Result<usize, String> {
    let pat_idx = args
        .get("pattern")
        .and_then(Json::as_usize)
        .unwrap_or_else(|| session.module.pattern_for_order(0));
    if pat_idx >= session.module.patterns.len() {
        return Err(format!(
            "pattern {pat_idx} not found (song has {} patterns)",
            session.module.patterns.len()
        ));
    }
    Ok(pat_idx)
}

pub(crate) fn parse_channel_arg(
    args: &Json,
    channels: usize,
    key: &str,
    default: usize,
) -> Result<usize, String> {
    let alias = match key {
        "ch" => Some("channel"),
        "target_channel" => Some("target_ch"),
        _ => None,
    };
    let ch = match args.get(key).or_else(|| alias.and_then(|a| args.get(a))) {
        Some(v) => v
            .as_usize()
            .ok_or_else(|| format!("'{key}' must be a 0-based channel index"))?,
        None => default,
    };
    if ch >= channels {
        return Err(format!(
            "channel {ch} out of range (song has {channels} channels)"
        ));
    }
    Ok(ch)
}

pub(crate) fn parse_ins_arg(args: &Json, key: &str, default: u8) -> Result<u8, String> {
    match args.get(key) {
        Some(v) => {
            if v.as_u64() == Some(0) {
                Ok(0)
            } else {
                parse_instrument_slot(v)
                    .map(|s| s as u8)
                    .ok_or_else(|| format!("'{key}' must be a 1-based instrument slot 0..=128"))
            }
        }
        None => Ok(default),
    }
}

pub(crate) fn parse_note_bound(v: &Json) -> Result<u8, String> {
    if let Some(n) = v.as_u64() {
        if (1..=96).contains(&n) {
            return Ok(n as u8);
        }
        return Err(format!("note byte {n} out of range 1..=96"));
    }
    if let Some(s) = v.as_str() {
        if let Some(n) = parse_note_name(s) {
            if (1..=96).contains(&n) {
                return Ok(n);
            }
        }
    }
    Err("pitch bound must be a note name like C-4/F#3 or byte 1..=96".into())
}

pub(crate) fn parse_range_args(
    args: &Json,
    low_keys: &[&str],
    high_keys: &[&str],
    default_low: u8,
    default_high: u8,
) -> Result<(u8, u8), String> {
    let mut low = default_low;
    let mut high = default_high;
    if let Some(reg) = args.get("register") {
        if let Some(arr) = reg.as_array() {
            if arr.len() == 2 {
                low = parse_note_bound(&arr[0])?;
                high = parse_note_bound(&arr[1])?;
            } else {
                return Err("'register' array must be [low, high]".into());
            }
        } else if let Some(s) = reg.as_str() {
            let (a, b) = s
                .split_once("..")
                .ok_or("'register' string must look like 'C-4..C-6'")?;
            low = parse_note_bound(&Json::str(a.trim()))?;
            high = parse_note_bound(&Json::str(b.trim()))?;
        } else {
            return Err("'register' must be 'C-4..C-6' or [low, high]".into());
        }
    }
    for key in low_keys {
        if let Some(v) = args.get(key) {
            low = parse_note_bound(v)?;
        }
    }
    for key in high_keys {
        if let Some(v) = args.get(key) {
            high = parse_note_bound(v)?;
        }
    }
    if high < low {
        return Err(format!(
            "register high {} is below low {}",
            crate::model::note_to_string(high),
            crate::model::note_to_string(low)
        ));
    }
    Ok((low, high))
}

/// Resolve a generator's row range from start_row/bar and rows/bars.
pub(crate) fn parse_row_range(
    args: &Json,
    pat_rows: usize,
    default_bars: usize,
    require_explicit: bool,
) -> Result<(usize, usize), String> {
    let start = if let Some(v) = args.get("start_row") {
        v.as_usize()
            .ok_or("'start_row' must be a non-negative integer")?
    } else if let Some(v) = args.get("bar") {
        v.as_usize()
            .ok_or("'bar' must be a non-negative integer")?
            .saturating_mul(ROWS_PER_BAR)
    } else {
        0
    };
    let range_rows = if let Some(v) = args.get("rows") {
        v.as_usize().ok_or("'rows' must be a positive integer")?
    } else if let Some(v) = args.get("bars") {
        v.as_usize()
            .ok_or("'bars' must be a positive integer")?
            .saturating_mul(ROWS_PER_BAR)
    } else if require_explicit {
        default_bars.saturating_mul(ROWS_PER_BAR)
    } else {
        pat_rows.saturating_sub(start)
    };
    if range_rows == 0 {
        return Err("row range must contain at least one row".into());
    }
    let end = start.checked_add(range_rows).ok_or("row range overflow")?;
    if start >= pat_rows {
        return Err(format!(
            "start row {start} is outside the pattern ({pat_rows} rows)"
        ));
    }
    let end = end.min(pat_rows);
    if end <= start {
        return Err("row range is empty".into());
    }
    Ok((start, end))
}

pub(crate) fn apply_generated_notes(
    pat: &mut Pattern,
    ch: usize,
    channels: usize,
    start: usize,
    end: usize,
    notes: &[GenNote],
    clear: bool,
) -> (usize, usize) {
    if clear {
        for r in start..end.min(pat.rows) {
            if let Some(cell) = pat.get_mut(r, ch, channels) {
                *cell = Cell::default();
            }
        }
    }
    let mut by_row: BTreeMap<usize, GenNote> = BTreeMap::new();
    for n in notes {
        if n.row >= start && n.row < end && n.row < pat.rows && (1..=96).contains(&n.note) {
            by_row.insert(n.row, *n);
        }
    }
    let note_rows: HashSet<usize> = by_row.keys().copied().collect();
    let mut written = 0usize;
    for n in by_row.values() {
        if let Some(cell) = pat.get_mut(n.row, ch, channels) {
            cell.note = n.note;
            cell.instrument = n.ins;
            cell.volume = if n.vol == 0 { 0 } else { 0x10 + n.vol.min(64) };
            cell.effect = n.fx;
            cell.param = n.param;
            written += 1;
        }
    }
    let mut offs = 0usize;
    for n in by_row.values() {
        if n.len == 0 {
            continue;
        }
        let off_row = n.row.saturating_add(n.len);
        if off_row < n.row || off_row >= end || off_row >= pat.rows {
            continue;
        }
        if note_rows.contains(&off_row) {
            continue;
        }
        if let Some(cell) = pat.get_mut(off_row, ch, channels) {
            if cell.note == 0 {
                cell.note = NOTE_OFF;
                offs += 1;
            }
        }
    }
    (written, offs)
}

pub(crate) fn notes_json(notes: &[GenNote], offset_row: usize, scale: Option<&ScaleInfo>) -> Json {
    Json::Array(
        notes
            .iter()
            .map(|n| {
                let mut fields = vec![
                    ("row", Json::int((n.row - offset_row) as i64)),
                    ("abs_row", Json::int(n.row as i64)),
                    ("note", Json::str(crate::model::note_to_string(n.note))),
                    ("note_byte", Json::int(n.note as i64)),
                    ("length", Json::int(n.len as i64)),
                    ("vol", Json::int(n.vol as i64)),
                ];
                if let Some(s) = scale {
                    if let Some(idx) = note_degree_index(n.note, s.root, &s.intervals) {
                        let len = s.scale_len();
                        let deg = idx.rem_euclid(len) + 1;
                        fields.push(("degree", Json::int(deg as i64)));
                    }
                }
                if n.fx != 0 || n.param != 0 {
                    fields.push(("fx", Json::str(format!("{:X}", n.fx))));
                    fields.push(("param", Json::int(n.param as i64)));
                }
                Json::obj(fields)
            })
            .collect(),
    )
}

pub(crate) fn commit_pattern_edit(
    session: &mut AgentSession,
    pat_idx: usize,
    before: Pattern,
    pat: Pattern,
    dry_run: bool,
    label: &str,
) -> bool {
    let changed = pat != before;
    if changed && !dry_run {
        session.push_undo(label);
        session.module.patterns[pat_idx] = pat;
        session.module.modified = true;
    }
    changed
}

pub(crate) fn parse_octave_arg(args: &Json, key: &str, default: i32) -> Result<i32, String> {
    let oct = args
        .get(key)
        .and_then(Json::as_i64)
        .unwrap_or(default as i64) as i32;
    if !(0..=7).contains(&oct) {
        return Err(format!("'{key}' octave {oct} out of range 0..7"));
    }
    Ok(oct)
}

pub(crate) fn clamp_note_to_range(note: i32, low: u8, high: u8, scale: &ScaleInfo) -> Option<u8> {
    if low > high {
        return None;
    }
    let notes = register_notes(scale, low, high);
    if notes.is_empty() {
        return None;
    }
    notes
        .iter()
        .copied()
        .min_by_key(|&n| (n as i32 - note).abs())
}

pub(crate) fn invert_note_in_range(
    note: u8,
    pivot: u8,
    scale: &ScaleInfo,
    low: u8,
    high: u8,
) -> Option<u8> {
    invert_note_diatonic(note, pivot, scale, low, high).or_else(|| {
        let pivot_idx = note_degree_index(pivot, scale.root, &scale.intervals)?;
        let note_idx = note_degree_index(note, scale.root, &scale.intervals)?;
        let target = 2 * pivot_idx - note_idx;
        let mut best: Option<(i32, u8)> = None;
        for n in register_notes(scale, low, high) {
            if let Some(idx) = note_degree_index(n, scale.root, &scale.intervals) {
                let dist = (idx - target).abs();
                if best.is_none_or(|(d, _)| dist < d) {
                    best = Some((dist, n));
                }
            }
        }
        best.map(|(_, n)| n)
    })
}

#[cfg(test)]
pub(crate) mod test_support {
    use crate::agent_api::AgentSession;
    use crate::json::Json;

    pub(crate) fn parse(s: &str) -> Json {
        Json::parse(s).unwrap()
    }

    pub(crate) fn call(s: &mut AgentSession, name: &str, args: &str) -> Json {
        s.call_tool(name, &parse(args)).unwrap()
    }

    pub(crate) fn arr_len(v: &Json, key: &str) -> usize {
        v.get(key).unwrap().as_array().unwrap().len()
    }
}
