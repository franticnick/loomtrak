//! Scale, chord-progression and chord-generation tools for `AgentSession`:
//! `get_scale`/`describe_scale`, `set_grid_scale`, `write_progression` and
//! `generate_chords`, plus roman/degree progression parsing and voicing helpers.

use crate::agent_api::AgentSession;
use crate::agent_tools_gen_common::{
    commit_pattern_edit, parse_channel_arg, parse_ins_arg, parse_octave_arg, parse_pattern_arg,
    parse_range_args, ROWS_PER_BAR,
};
use crate::json::Json;
use crate::model::{Pattern, JAM_ROOT_NAMES, MAX_CHANNELS, NOTE_OFF};
use crate::music_theory::{
    build_chord_notes, common_progression_degrees, common_progressions_roman, diatonic_roman_label,
    note_from_degree, parse_chord_json, parse_chord_symbol, pc_name, resolve_chord_quality,
    resolve_scale_from_args, scale_display_notes, voice_chord, RomanChord, ScaleInfo,
};

// Scale helpers: get_scale / describe_scale / set_grid_scale
// ---------------------------------------------------------------------------

impl AgentSession {
    pub(crate) fn get_scale(&self, args: &Json) -> Result<Json, String> {
        let scale = resolve_scale_from_args(&self.module, args)?;
        let start_octave = args
            .get("octave")
            .and_then(Json::as_i64)
            .unwrap_or(4)
            .clamp(0, 7) as i32;
        let degrees_json: Vec<Json> = scale
            .intervals
            .iter()
            .enumerate()
            .map(|(i, &semi)| {
                let note =
                    note_from_degree(scale.root, &scale.intervals, (i + 1) as i32, start_octave)
                        .ok();
                Json::obj(vec![
                    ("degree", Json::int((i + 1) as i64)),
                    ("interval", Json::int(semi as i64)),
                    (
                        "note",
                        Json::str(note.map(crate::model::note_to_string).unwrap_or_default()),
                    ),
                    ("note_byte", Json::int(note.unwrap_or(0) as i64)),
                ])
            })
            .collect();

        let notes_two_octaves: Vec<Json> = scale_display_notes(&scale, start_octave)
            .into_iter()
            .map(|(degree, semi, note, name)| {
                Json::obj(vec![
                    ("degree", Json::int(degree as i64)),
                    ("semitone", Json::int(semi as i64)),
                    ("note", Json::str(name)),
                    ("note_byte", Json::int(note as i64)),
                ])
            })
            .collect();

        let triad_count = scale.intervals.len().max(1).min(7);
        let triads: Vec<Json> = (1..=triad_count as i32)
            .map(|degree| {
                let q = scale.diatonic_triad(degree);
                let intervals = scale.stack_degrees(degree, 3);
                let root = scale.note_for_degree(degree, start_octave).ok();
                let notes: Vec<Json> = root
                    .map(|r| {
                        build_chord_notes(r, q)
                            .unwrap_or_default()
                            .into_iter()
                            .map(|n| Json::str(crate::model::note_to_string(n)))
                            .collect()
                    })
                    .unwrap_or_default();
                Json::obj(vec![
                    ("degree", Json::int(degree as i64)),
                    (
                        "roman",
                        Json::str(diatonic_roman_label(&scale, degree, false)),
                    ),
                    ("quality", Json::str(q.name())),
                    (
                        "intervals",
                        Json::Array(intervals.into_iter().map(|v| Json::int(v as i64)).collect()),
                    ),
                    ("notes", Json::Array(notes)),
                ])
            })
            .collect();

        let sevenths: Vec<Json> = (1..=triad_count as i32)
            .map(|degree| {
                let q = scale.diatonic_seventh(degree);
                let intervals = scale.stack_degrees(degree, 4);
                let root = scale.note_for_degree(degree, start_octave).ok();
                let notes: Vec<Json> = root
                    .map(|r| {
                        build_chord_notes(r, q)
                            .unwrap_or_default()
                            .into_iter()
                            .map(|n| Json::str(crate::model::note_to_string(n)))
                            .collect()
                    })
                    .unwrap_or_default();
                Json::obj(vec![
                    ("degree", Json::int(degree as i64)),
                    (
                        "roman",
                        Json::str(diatonic_roman_label(&scale, degree, true)),
                    ),
                    ("quality", Json::str(q.name())),
                    (
                        "intervals",
                        Json::Array(intervals.into_iter().map(|v| Json::int(v as i64)).collect()),
                    ),
                    ("notes", Json::Array(notes)),
                ])
            })
            .collect();

        let common: Vec<Json> = common_progressions_roman(&scale)
            .into_iter()
            .map(|prog| Json::Array(prog.into_iter().map(Json::str).collect()))
            .collect();
        let common_degrees: Vec<Json> = common_progression_degrees(&scale)
            .into_iter()
            .map(|prog| Json::Array(prog.into_iter().map(|d| Json::int(d as i64)).collect()))
            .collect();

        Ok(Json::obj(vec![
            ("root", Json::str(pc_name(scale.root))),
            ("root_pc", Json::int(scale.root as i64)),
            ("scale", Json::str(&scale.name)),
            ("scale_index", Json::int(scale.idx as i64)),
            ("custom", Json::Bool(scale.custom)),
            (
                "intervals",
                Json::Array(scale.intervals.iter().map(|&v| Json::int(v as i64)).collect()),
            ),
            ("degree_count", Json::int(scale.intervals.len() as i64)),
            ("octave", Json::int(start_octave as i64)),
            ("scale_degrees", Json::Array(degrees_json)),
            ("notes", Json::Array(notes_two_octaves)),
            ("diatonic_triads", Json::Array(triads)),
            ("diatonic_sevenths", Json::Array(sevenths)),
            ("common_progressions", Json::Array(common)),
            ("common_progression_degrees", Json::Array(common_degrees)),
            (
                "song_scale",
                Json::obj(vec![
                    ("root", Json::str(JAM_ROOT_NAMES[self.module.scale_root_pc() as usize])),
                    ("scale", Json::str(self.module.scale_name())),
                    ("lock", Json::Bool(self.module.scale_lock)),
                ]),
            ),
            (
                "note",
                Json::str("1-based scale degrees map onto the selected scale; common_progressions are roman numerals with diatonic qualities (works for any scale); accidentals like bVII and suffixes like V7/sus4/add9 are accepted by write_progression/generate_chords."),
            ),
        ]))
    }

    pub(crate) fn set_grid_scale(&mut self, args: &Json) -> Result<Json, String> {
        let gi = args.get("grid_index").and_then(Json::as_usize).unwrap_or(0);
        if gi >= self.module.grids.len() {
            return Err(format!(
                "grid_index {gi} out of range (song has {} GRID instruments)",
                self.module.grids.len()
            ));
        }
        let scale = resolve_scale_from_args(&self.module, args)?;
        let sync_song = args
            .get("song_wide")
            .or_else(|| args.get("sync_song"))
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let old_root = self.module.grids[gi].scale_root_pc();
        let old_scale = self.module.grids[gi].scale_idx();
        let changed = old_root != scale.root || old_scale != scale.idx || sync_song;
        if changed && !dry_run {
            self.push_undo("AI: set GRID scale");
            if sync_song {
                let lock = self.module.scale_lock || scale.intervals.len() < 12;
                self.module.set_song_scale(scale.root, scale.idx, lock);
            } else {
                let grid = &mut self.module.grids[gi];
                grid.scale_root = scale.root;
                grid.scale = (scale.idx.min(u8::MAX as usize)) as u8;
                self.module.modified = true;
            }
        }
        let g = &self.module.grids[gi];
        Ok(Json::obj(vec![
            ("grid_index", Json::int(gi as i64)),
            ("name", Json::str(&g.name)),
            ("root", Json::str(pc_name(g.scale_root_pc()))),
            ("root_pc", Json::int(g.scale_root_pc() as i64)),
            ("scale", Json::str(self.module.scale_name_at(g.scale_idx()))),
            ("scale_index", Json::int(g.scale_idx() as i64)),
            ("song_wide", Json::Bool(sync_song)),
            ("changed", Json::Bool(changed && !dry_run)),
            ("dry_run", Json::Bool(dry_run)),
            (
                "song_scale",
                Json::obj(vec![
                    (
                        "root",
                        Json::str(JAM_ROOT_NAMES[self.module.scale_root_pc() as usize]),
                    ),
                    ("scale", Json::str(self.module.scale_name())),
                    ("lock", Json::Bool(self.module.scale_lock)),
                ]),
            ),
        ]))
    }
}

// ---------------------------------------------------------------------------
// Progression parsing/writing
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub(crate) struct ProgEntry {
    pub(crate) roman: Option<RomanChord>,
    pub(crate) rest: bool,
    pub(crate) rows: Option<usize>,
    pub(crate) inversion: Option<i32>,
    pub(crate) voicing: Option<String>,
}

fn parse_duration_rows(obj: &Json) -> Option<usize> {
    if let Some(v) = obj.get("rows").and_then(Json::as_usize) {
        return Some(v.max(1));
    }
    if let Some(v) = obj.get("bars").and_then(Json::as_f64) {
        return Some(((v * ROWS_PER_BAR as f64).round() as usize).max(1));
    }
    if let Some(v) = obj.get("beats").and_then(Json::as_f64) {
        return Some(((v * 4.0).round() as usize).max(1));
    }
    None
}

pub(crate) fn parse_progression_entry(v: &Json) -> Result<ProgEntry, String> {
    if let Some(s) = v.as_str() {
        let t = s.trim();
        if matches!(t.to_ascii_lowercase().as_str(), "-" | "rest" | "r" | ".") {
            return Ok(ProgEntry {
                roman: None,
                rest: true,
                rows: None,
                inversion: None,
                voicing: None,
            });
        }
        return Ok(ProgEntry {
            roman: Some(parse_chord_symbol(t)?),
            rest: false,
            rows: None,
            inversion: None,
            voicing: None,
        });
    }
    if let Some(n) = v.as_i64() {
        if n == 0 {
            return Err("degree 0 is invalid (degrees are 1-based)".into());
        }
        return Ok(ProgEntry {
            roman: Some(RomanChord {
                degree: n as i32,
                accidental: 0,
                quality: None,
                minor_case: false,
                raw: n.to_string(),
            }),
            rest: false,
            rows: None,
            inversion: None,
            voicing: None,
        });
    }
    if v.as_object().is_none() {
        return Err("progression entries must be roman strings, degree numbers, or objects".into());
    }
    if v.get("rest").and_then(Json::as_bool).unwrap_or(false) {
        return Ok(ProgEntry {
            roman: None,
            rest: true,
            rows: parse_duration_rows(v),
            inversion: None,
            voicing: None,
        });
    }
    let roman_val = v
        .get("roman")
        .or_else(|| v.get("chord"))
        .or_else(|| v.get("numeral"))
        .or_else(|| v.get("degree"));
    let roman = match roman_val {
        Some(x) => Some(parse_chord_json(x)?),
        None => {
            return Err("progression object needs 'roman'/'chord'/'degree' (or rest:true)".into())
        }
    };
    let voicing = v
        .get("voicing")
        .or_else(|| v.get("quality"))
        .and_then(Json::as_str)
        .map(|s| s.to_ascii_lowercase());
    if let Some(ref q) = voicing {
        if !matches!(
            q.as_str(),
            "triad" | "auto" | "7th" | "seventh" | "sus" | "sus2" | "sus4" | "add9" | "9th" | "9"
        ) {
            return Err(format!(
                "unknown voicing '{q}' (use triad, 7th, sus, sus2, sus4, add9 or 9th)"
            ));
        }
    }
    Ok(ProgEntry {
        roman,
        rest: false,
        rows: parse_duration_rows(v),
        inversion: v.get("inversion").and_then(Json::as_i64).map(|n| n as i32),
        voicing,
    })
}

pub(crate) fn parse_progression_arg(args: &Json) -> Result<Option<Vec<ProgEntry>>, String> {
    let Some(v) = args.get("progression") else {
        return Ok(None);
    };
    if let Some(s) = v.as_str() {
        let parts: Vec<&str> = s
            .split(|c: char| c.is_whitespace() || c == ',' || c == '|')
            .filter(|p| !p.is_empty())
            .collect();
        if parts.is_empty() {
            return Err("'progression' string is empty".into());
        }
        let mut out = Vec::with_capacity(parts.len());
        for p in parts {
            out.push(parse_progression_entry(&Json::str(p))?);
        }
        return Ok(Some(out));
    }
    let arr = v
        .as_array()
        .ok_or("'progression' must be an array of roman numerals/degrees/objects or a string")?;
    if arr.is_empty() {
        return Err("'progression' must contain at least one chord".into());
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        out.push(parse_progression_entry(item)?);
    }
    Ok(Some(out))
}

pub(crate) fn default_progression_entries(
    scale: &ScaleInfo,
    total_rows: usize,
    default_rows: usize,
) -> Vec<ProgEntry> {
    let degrees = common_progression_degrees(scale)
        .into_iter()
        .next()
        .unwrap_or_else(|| vec![1, 4, 5, 1]);
    let mut out = Vec::new();
    let mut filled = 0usize;
    while filled < total_rows {
        for &deg in &degrees {
            let rows = default_rows.max(1);
            out.push(ProgEntry {
                roman: Some(RomanChord {
                    degree: deg,
                    accidental: 0,
                    quality: None,
                    minor_case: false,
                    raw: deg.to_string(),
                }),
                rest: false,
                rows: Some(rows),
                inversion: None,
                voicing: None,
            });
            filled += rows;
            if filled >= total_rows {
                break;
            }
        }
    }
    out
}

pub(crate) fn expand_progression_to_rows(
    entries: Vec<ProgEntry>,
    default_rows: usize,
    target_rows: Option<usize>,
) -> Result<Vec<ProgEntry>, String> {
    if entries.is_empty() {
        return Err("progression is empty".into());
    }
    let mut base = Vec::with_capacity(entries.len());
    for e in entries {
        let rows = e.rows.unwrap_or(default_rows).max(1);
        base.push(ProgEntry {
            rows: Some(rows),
            ..e
        });
    }
    let Some(target) = target_rows else {
        return Ok(base);
    };
    if target == 0 {
        return Err("target row count must be > 0".into());
    }
    let mut out = Vec::new();
    let mut used = 0usize;
    let mut idx = 0usize;
    while used < target {
        let mut e = base[idx % base.len()].clone();
        let natural = e.rows.unwrap_or(default_rows).max(1);
        let remaining = target - used;
        let rows = natural.min(remaining);
        e.rows = Some(rows);
        out.push(e);
        used += rows;
        idx += 1;
    }
    Ok(out)
}

pub(crate) fn voicing_from_args(args: &Json) -> Result<Option<String>, String> {
    let Some(v) = args.get("voicing").or_else(|| args.get("quality")) else {
        return Ok(None);
    };
    let s = v
        .as_str()
        .ok_or("'voicing'/'quality' must be a string")?
        .trim()
        .to_ascii_lowercase();
    if !matches!(
        s.as_str(),
        "triad" | "auto" | "7th" | "seventh" | "sus" | "sus2" | "sus4" | "add9" | "9th" | "9"
    ) {
        return Err(format!(
            "unknown voicing '{s}' (use triad, auto, 7th, sus, sus2, sus4, add9 or 9th)"
        ));
    }
    Ok(Some(s))
}

/// Render one chord's note cells across consecutive channels; returns notes.
fn write_chord_at(
    pat: &mut Pattern,
    channels: usize,
    ch: usize,
    row: usize,
    end_row: usize,
    notes: &[u8],
    ins: u8,
    vol: u8,
) {
    for (i, &note) in notes.iter().enumerate() {
        let c = ch + i;
        if c >= channels {
            break;
        }
        if let Some(cell) = pat.get_mut(row, c, channels) {
            cell.note = note;
            cell.instrument = ins;
            cell.volume = if vol == 0 { 0 } else { 0x10 + vol.min(64) };
            cell.effect = 0;
            cell.param = 0;
        }
        if end_row > row && end_row < pat.rows {
            if let Some(cell) = pat.get_mut(end_row, c, channels) {
                if cell.note == 0 && cell.effect == 0 && cell.param == 0 {
                    cell.note = NOTE_OFF;
                }
            }
        }
    }
}

fn write_bass_root(
    pat: &mut Pattern,
    channels: usize,
    bass_ch: usize,
    row: usize,
    end_row: usize,
    note: u8,
    ins: u8,
    vol: u8,
) {
    if bass_ch >= channels {
        return;
    }
    if let Some(cell) = pat.get_mut(row, bass_ch, channels) {
        cell.note = note;
        cell.instrument = ins;
        cell.volume = if vol == 0 { 0 } else { 0x10 + vol.min(64) };
        cell.effect = 0;
        cell.param = 0;
    }
    if end_row > row && end_row < pat.rows {
        if let Some(cell) = pat.get_mut(end_row, bass_ch, channels) {
            if cell.note == 0 && cell.effect == 0 && cell.param == 0 {
                cell.note = NOTE_OFF;
            }
        }
    }
}

impl AgentSession {
    pub(crate) fn write_progression(&mut self, args: &Json) -> Result<Json, String> {
        let pat_idx = parse_pattern_arg(self, args)?;
        let scale = resolve_scale_from_args(&self.module, args)?;
        let channels = self.module.channels.min(MAX_CHANNELS);
        let pat_rows = self.module.patterns[pat_idx].rows;
        let start = if let Some(v) = args.get("start_row") {
            v.as_usize().ok_or("'start_row' must be non-negative")?
        } else if let Some(v) = args.get("bar") {
            v.as_usize().ok_or("'bar' must be non-negative")? * ROWS_PER_BAR
        } else {
            0
        };
        if start >= pat_rows {
            return Err(format!(
                "start row {start} outside pattern ({pat_rows} rows)"
            ));
        }
        let ch = parse_channel_arg(args, channels, "ch", 0)?;
        let ins = parse_ins_arg(args, "ins", 1)?;
        let vol = args.get("vol").and_then(Json::as_u64).unwrap_or(48).min(64) as u8;
        let voice_leading = args
            .get("voice_leading")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let default_inversion = args.get("inversion").and_then(Json::as_i64).unwrap_or(0) as i32;
        let base_octave = parse_octave_arg(args, "octave", 4)?;
        let bass_octave = parse_octave_arg(args, "bass_octave", 2)?;
        let (range_low, range_high) =
            parse_range_args(args, &["range_low", "low"], &["range_high", "high"], 25, 73)?;
        let tool_voicing = voicing_from_args(args)?;
        let bass_channel_arg = args.get("bass_channel").or_else(|| args.get("bass_ch"));
        let bass_channel = match bass_channel_arg {
            Some(v) => Some(
                v.as_usize()
                    .ok_or("'bass_channel' must be a 0-based channel index")?,
            ),
            None => None,
        };
        if let Some(bc) = bass_channel {
            if bc >= channels {
                return Err(format!(
                    "bass_channel {bc} out of range (song has {channels} channels)"
                ));
            }
        }
        let auto_bass = args
            .get("auto_bass")
            .and_then(Json::as_bool)
            .unwrap_or(bass_channel.is_some());
        if auto_bass && bass_channel.is_none() {
            return Err("auto_bass requires 'bass_channel' (0-based channel index)".into());
        }
        let bass_ins = parse_ins_arg(args, "bass_ins", ins)?;
        let bass_vol = args
            .get("bass_vol")
            .and_then(Json::as_u64)
            .unwrap_or(56)
            .min(64) as u8;
        let default_rows = if let Some(v) = args.get("bars_per_chord").and_then(Json::as_f64) {
            ((v * ROWS_PER_BAR as f64).round() as usize).max(1)
        } else if let Some(v) = args.get("beats_per_chord").and_then(Json::as_f64) {
            ((v * 4.0).round() as usize).max(1)
        } else if let Some(v) = args.get("rows_per_chord").and_then(Json::as_usize) {
            v.max(1)
        } else {
            ROWS_PER_BAR
        };
        let raw_entries = parse_progression_arg(args)?.ok_or(
            "missing 'progression' (array/string of roman numerals or degrees, e.g. ['i','VI','III','VII'] or 'I IV V I')",
        )?;
        let entries = expand_progression_to_rows(raw_entries, default_rows, None)?;
        let total_rows: usize = entries.iter().map(|e| e.rows.unwrap_or(default_rows)).sum();
        if total_rows == 0 {
            return Err("progression has zero duration".into());
        }
        if start + total_rows > pat_rows {
            return Err(format!(
                "progression needs {total_rows} rows from row {start}, exceeding pattern length {pat_rows} (start rows={} or shorten progression)",
                pat_rows.saturating_sub(start)
            ));
        }
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let before = self.module.patterns[pat_idx].clone();
        let mut pat = before.clone();
        let mut row = start;
        let mut prev_voicing: Vec<u8> = Vec::new();
        let mut chord_json = Vec::new();
        let mut bass_json = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        for (ci, entry) in entries.iter().enumerate() {
            let rows = entry.rows.unwrap_or(default_rows).max(1);
            let end_row = row + rows;
            if entry.rest || entry.roman.is_none() {
                row = end_row;
                prev_voicing.clear();
                continue;
            }
            let roman = entry.roman.as_ref().unwrap();
            let voicing = entry.voicing.as_deref().or(tool_voicing.as_deref());
            let quality = resolve_chord_quality(&scale, roman, voicing)?;
            let inversion = entry.inversion.unwrap_or(default_inversion);
            let notes = voice_chord(
                &scale,
                roman,
                quality,
                base_octave,
                inversion,
                &prev_voicing,
                range_low,
                range_high,
                voice_leading,
            )
            .map_err(|e| format!("chord {ci} ('{}'): {e}", roman.raw))?;
            if ch + notes.len() > channels {
                return Err(format!(
                    "chord {ci} ('{}') needs {} channels starting at {ch}, song has {channels}",
                    roman.raw,
                    notes.len()
                ));
            }
            if let Some(bc) = bass_channel {
                if bc >= ch && bc < ch + notes.len() {
                    return Err(format!(
                        "bass_channel {bc} overlaps chord channels {ch}..{}",
                        ch + notes.len() - 1
                    ));
                }
            }
            write_chord_at(&mut pat, channels, ch, row, end_row, &notes, ins, vol);
            let names: Vec<Json> = notes
                .iter()
                .map(|&n| Json::str(crate::model::note_to_string(n)))
                .collect();
            chord_json.push(Json::obj(vec![
                ("index", Json::int(ci as i64)),
                ("roman", Json::str(&roman.raw)),
                ("degree", Json::int(roman.degree as i64)),
                ("quality", Json::str(quality.name())),
                ("inversion", Json::int(inversion as i64)),
                ("row", Json::int(row as i64)),
                ("abs_row", Json::int(row as i64)),
                ("rows", Json::int(rows as i64)),
                ("notes", Json::Array(names)),
                (
                    "note_bytes",
                    Json::Array(notes.iter().map(|&n| Json::int(n as i64)).collect()),
                ),
            ]));
            if auto_bass {
                let bc = bass_channel.unwrap_or(0);
                let bass_root =
                    scale.note_for_degree(roman.degree, bass_octave)? as i32 + roman.accidental;
                if (1..=96).contains(&bass_root) {
                    let bnote = bass_root as u8;
                    write_bass_root(
                        &mut pat, channels, bc, row, end_row, bnote, bass_ins, bass_vol,
                    );
                    bass_json.push(Json::obj(vec![
                        ("index", Json::int(ci as i64)),
                        ("row", Json::int(row as i64)),
                        ("abs_row", Json::int(row as i64)),
                        ("rows", Json::int(rows as i64)),
                        ("note", Json::str(crate::model::note_to_string(bnote))),
                        ("ch", Json::int(bc as i64)),
                    ]));
                } else {
                    warnings.push(format!(
                        "bass root for chord {ci} ('{}') out of range",
                        roman.raw
                    ));
                }
            }
            prev_voicing = notes;
            row = end_row;
        }
        let changed =
            commit_pattern_edit(self, pat_idx, before, pat, dry_run, "AI: write progression");
        Ok(Json::obj(vec![
            ("pattern", Json::int(pat_idx as i64)),
            ("key", Json::str(pc_name(scale.root))),
            ("scale", Json::str(&scale.name)),
            ("ch", Json::int(ch as i64)),
            ("start_row", Json::int(start as i64)),
            ("rows", Json::int(total_rows as i64)),
            ("chord_count", Json::int(chord_json.len() as i64)),
            ("chords", Json::Array(chord_json)),
            ("bass", Json::Array(bass_json)),
            ("changed", Json::Bool(changed)),
            ("dry_run", Json::Bool(dry_run)),
            (
                "warnings",
                Json::Array(warnings.into_iter().map(Json::str).collect()),
            ),
        ]))
    }

    pub(crate) fn generate_chords(&mut self, args: &Json) -> Result<Json, String> {
        let pat_idx = parse_pattern_arg(self, args)?;
        let scale = resolve_scale_from_args(&self.module, args)?;
        let channels = self.module.channels.min(MAX_CHANNELS);
        let pat_rows = self.module.patterns[pat_idx].rows;
        let start = if let Some(v) = args.get("start_row") {
            v.as_usize().ok_or("'start_row' must be non-negative")?
        } else if let Some(v) = args.get("bar") {
            v.as_usize().ok_or("'bar' must be non-negative")? * ROWS_PER_BAR
        } else {
            0
        };
        if start >= pat_rows {
            return Err(format!(
                "start row {start} outside pattern ({pat_rows} rows)"
            ));
        }
        let ch = parse_channel_arg(args, channels, "ch", 0)?;
        let ins = parse_ins_arg(args, "ins", 1)?;
        let vol = args.get("vol").and_then(Json::as_u64).unwrap_or(46).min(64) as u8;
        let accent_vol = args
            .get("accent_vol")
            .and_then(Json::as_u64)
            .unwrap_or((vol as u64 + 8).min(64))
            .min(64) as u8;
        let style = args
            .get("style")
            .or_else(|| args.get("comp_style"))
            .and_then(Json::as_str)
            .unwrap_or("pad")
            .trim()
            .to_ascii_lowercase();
        let rhythm_default = match style.as_str() {
            "pad" | "sustain" | "long" => "",
            "keys" | "key" => "x.......x.......",
            "comp" | "comping" => "x...x...x...x...",
            "stab" | "stabs" | "push" => "x..x..x.x..x..x.",
            "pulse" | "eighths" => "x.x.x.x.x.x.x.x.",
            other => {
                return Err(format!(
                    "unknown chord style '{other}' (use pad, keys, comp, stab or pulse)"
                ))
            }
        };
        let rhythm = args
            .get("rhythm")
            .and_then(Json::as_str)
            .unwrap_or(rhythm_default)
            .to_string();
        let hit_rows = args
            .get("hit_rows")
            .or_else(|| args.get("hit_length"))
            .and_then(Json::as_usize)
            .unwrap_or(4)
            .max(1);
        let voice_leading = args
            .get("voice_leading")
            .and_then(Json::as_bool)
            .unwrap_or(true);
        let default_inversion = args.get("inversion").and_then(Json::as_i64).unwrap_or(0) as i32;
        let base_octave = parse_octave_arg(args, "octave", 4)?;
        let bass_octave = parse_octave_arg(args, "bass_octave", 2)?;
        let (range_low, range_high) =
            parse_range_args(args, &["range_low", "low"], &["range_high", "high"], 25, 73)?;
        let tool_voicing = voicing_from_args(args)?;
        let bass_channel = match args.get("bass_channel").or_else(|| args.get("bass_ch")) {
            Some(v) => Some(
                v.as_usize()
                    .ok_or("'bass_channel' must be a 0-based channel index")?,
            ),
            None => None,
        };
        if let Some(bc) = bass_channel {
            if bc >= channels {
                return Err(format!(
                    "bass_channel {bc} out of range (song has {channels} channels)"
                ));
            }
        }
        let auto_bass = args
            .get("auto_bass")
            .and_then(Json::as_bool)
            .unwrap_or(bass_channel.is_some());
        if auto_bass && bass_channel.is_none() {
            return Err("auto_bass requires 'bass_channel' (0-based channel index)".into());
        }
        let bass_ins = parse_ins_arg(args, "bass_ins", ins)?;
        let bass_vol = args
            .get("bass_vol")
            .and_then(Json::as_u64)
            .unwrap_or(56)
            .min(64) as u8;
        let default_rows = if let Some(v) = args.get("bars_per_chord").and_then(Json::as_f64) {
            ((v * ROWS_PER_BAR as f64).round() as usize).max(1)
        } else if let Some(v) = args.get("beats_per_chord").and_then(Json::as_f64) {
            ((v * 4.0).round() as usize).max(1)
        } else if let Some(v) = args.get("rows_per_chord").and_then(Json::as_usize) {
            v.max(1)
        } else {
            ROWS_PER_BAR
        };
        let explicit_target = if args.get("rows").is_some() || args.get("bars").is_some() {
            let end = if let Some(v) = args.get("rows").and_then(Json::as_usize) {
                start + v
            } else {
                start + args.get("bars").and_then(Json::as_usize).unwrap_or(4) * ROWS_PER_BAR
            };
            if end <= start || end > pat_rows {
                return Err(format!(
                    "row range {start}..{end} is outside pattern ({pat_rows} rows)"
                ));
            }
            Some(end - start)
        } else {
            None
        };
        let entries = if let Some(entries) = parse_progression_arg(args)? {
            if explicit_target.is_some() {
                expand_progression_to_rows(entries, default_rows, explicit_target)?
            } else {
                expand_progression_to_rows(entries, default_rows, None)?
            }
        } else {
            let target = explicit_target.unwrap_or(4 * ROWS_PER_BAR);
            expand_progression_to_rows(
                default_progression_entries(&scale, target, default_rows),
                default_rows,
                Some(target),
            )?
        };
        let total_rows: usize = entries.iter().map(|e| e.rows.unwrap_or(default_rows)).sum();
        if start + total_rows > pat_rows {
            return Err(format!(
                "chords need {total_rows} rows from row {start}, exceeding pattern length {pat_rows}"
            ));
        }
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let before = self.module.patterns[pat_idx].clone();
        let mut pat = before.clone();
        let mut row = start;
        let mut prev_voicing: Vec<u8> = Vec::new();
        let mut chords_json = Vec::new();
        let mut bass_json = Vec::new();
        let mut hits_total = 0usize;
        let mut warnings = Vec::new();
        for (ci, entry) in entries.iter().enumerate() {
            let rows = entry.rows.unwrap_or(default_rows).max(1);
            let span_end = row + rows;
            if entry.rest || entry.roman.is_none() {
                prev_voicing.clear();
                row = span_end;
                continue;
            }
            let roman = entry.roman.as_ref().unwrap();
            let voicing = entry.voicing.as_deref().or(tool_voicing.as_deref());
            let quality = resolve_chord_quality(&scale, roman, voicing)?;
            let inversion = entry.inversion.unwrap_or(default_inversion);
            let notes = voice_chord(
                &scale,
                roman,
                quality,
                base_octave,
                inversion,
                &prev_voicing,
                range_low,
                range_high,
                voice_leading,
            )
            .map_err(|e| format!("chord {ci} ('{}'): {e}", roman.raw))?;
            if ch + notes.len() > channels {
                return Err(format!(
                    "chord {ci} ('{}') needs {} channels starting at {ch}, song has {channels}",
                    roman.raw,
                    notes.len()
                ));
            }
            if let Some(bc) = bass_channel {
                if bc >= ch && bc < ch + notes.len() {
                    return Err(format!(
                        "bass_channel {bc} overlaps chord channels {ch}..{}",
                        ch + notes.len() - 1
                    ));
                }
            }
            let mut hits = 0usize;
            if rhythm.is_empty() || style == "pad" || style == "sustain" || style == "long" {
                write_chord_at(&mut pat, channels, ch, row, span_end, &notes, ins, vol);
                hits = 1;
            } else {
                let rchars: Vec<char> = rhythm.chars().collect();
                if rchars.is_empty() {
                    write_chord_at(&mut pat, channels, ch, row, span_end, &notes, ins, vol);
                    hits = 1;
                } else {
                    for off in 0..rows {
                        let ch_at = rchars[off % 16 % rchars.len()];
                        if matches!(ch_at, '.' | '-' | '_' | ' ') || ch_at.is_ascii_digit() {
                            if ch_at.is_ascii_digit() {
                                // digits 1..8 are velocity-ish hits; fall through as hit
                            } else {
                                continue;
                            }
                        }
                        let hit_row = row + off;
                        let hit_end = (hit_row + hit_rows).min(span_end);
                        let v = if ch_at == 'X' || off % ROWS_PER_BAR == 0 {
                            accent_vol
                        } else {
                            vol
                        };
                        write_chord_at(&mut pat, channels, ch, hit_row, hit_end, &notes, ins, v);
                        hits += 1;
                    }
                }
            }
            hits_total += hits;
            chords_json.push(Json::obj(vec![
                ("index", Json::int(ci as i64)),
                ("roman", Json::str(&roman.raw)),
                ("quality", Json::str(quality.name())),
                ("inversion", Json::int(inversion as i64)),
                ("row", Json::int(row as i64)),
                ("abs_row", Json::int(row as i64)),
                ("rows", Json::int(rows as i64)),
                ("hits", Json::int(hits as i64)),
                (
                    "notes",
                    Json::Array(
                        notes
                            .iter()
                            .map(|&n| Json::str(crate::model::note_to_string(n)))
                            .collect(),
                    ),
                ),
            ]));
            if auto_bass {
                let bc = bass_channel.unwrap_or(0);
                let bass_root =
                    scale.note_for_degree(roman.degree, bass_octave)? as i32 + roman.accidental;
                if (1..=96).contains(&bass_root) {
                    let bnote = bass_root as u8;
                    write_bass_root(
                        &mut pat, channels, bc, row, span_end, bnote, bass_ins, bass_vol,
                    );
                    bass_json.push(Json::obj(vec![
                        ("index", Json::int(ci as i64)),
                        ("row", Json::int(row as i64)),
                        ("abs_row", Json::int(row as i64)),
                        ("rows", Json::int(rows as i64)),
                        ("note", Json::str(crate::model::note_to_string(bnote))),
                        ("ch", Json::int(bc as i64)),
                    ]));
                } else {
                    warnings.push(format!("bass root for chord {ci} out of range"));
                }
            }
            prev_voicing = notes;
            row = span_end;
        }
        let changed =
            commit_pattern_edit(self, pat_idx, before, pat, dry_run, "AI: generate chords");
        Ok(Json::obj(vec![
            ("pattern", Json::int(pat_idx as i64)),
            ("key", Json::str(pc_name(scale.root))),
            ("scale", Json::str(&scale.name)),
            ("style", Json::str(style)),
            ("ch", Json::int(ch as i64)),
            ("start_row", Json::int(start as i64)),
            ("rows", Json::int(total_rows as i64)),
            ("chord_count", Json::int(chords_json.len() as i64)),
            ("chords", Json::Array(chords_json)),
            ("hits", Json::int(hits_total as i64)),
            ("bass", Json::Array(bass_json)),
            ("changed", Json::Bool(changed)),
            ("dry_run", Json::Bool(dry_run)),
            (
                "warnings",
                Json::Array(warnings.into_iter().map(Json::str).collect()),
            ),
        ]))
    }
}

#[cfg(test)]
mod tests {
    use crate::agent_api::AgentSession;
    use crate::agent_tools_gen_common::test_support::{arr_len, call};
    use crate::model::note_to_string;

    #[test]
    fn scale_helpers_and_grid_scale() {
        let mut s = AgentSession::from_new_song(16);
        let g = call(
            &mut s,
            "get_scale",
            r#"{"key":"C","scale":"MAJOR","octave":4}"#,
        );
        assert_eq!(g.get("root").unwrap().as_str(), Some("C"));
        assert_eq!(g.get("scale").unwrap().as_str(), Some("MAJOR"));
        assert_eq!(arr_len(&g, "scale_degrees"), 7);
        assert_eq!(arr_len(&g, "diatonic_triads"), 7);
        assert_eq!(arr_len(&g, "diatonic_sevenths"), 7);
        assert!(!g
            .get("common_progressions")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        let degrees = g.get("scale_degrees").unwrap().as_array().unwrap();
        assert_eq!(degrees[0].get("note").unwrap().as_str(), Some("C-4"));
        assert_eq!(degrees[4].get("note").unwrap().as_str(), Some("G-4"));
        let triads = g.get("diatonic_triads").unwrap().as_array().unwrap();
        assert_eq!(triads[1].get("roman").unwrap().as_str(), Some("ii"));
        assert_eq!(triads[1].get("quality").unwrap().as_str(), Some("minor"));
        let sevenths = g.get("diatonic_sevenths").unwrap().as_array().unwrap();
        assert_eq!(
            sevenths[4].get("quality").unwrap().as_str(),
            Some("dominant7")
        );
        assert_eq!(
            sevenths[6].get("quality").unwrap().as_str(),
            Some("half_diminished7")
        );
        let d = call(&mut s, "describe_scale", r#"{"key":"C","scale":"MINOR"}"#);
        assert_eq!(d.get("scale").unwrap().as_str(), Some("MINOR"));
        assert_eq!(d.get("root").unwrap().as_str(), Some("C"));

        call(&mut s, "create_grid_kit", r#"{"kit":"BOOM"}"#);
        let before = s.module.grids[0].scale_root_pc();
        assert_eq!(before, 0);
        let dry = call(
            &mut s,
            "set_grid_scale",
            r#"{"grid_index":0,"key":"D","scale":"DORIAN","dry_run":true}"#,
        );
        assert_eq!(dry.get("changed").unwrap().as_bool(), Some(false));
        assert_eq!(dry.get("dry_run").unwrap().as_bool(), Some(true));
        assert_eq!(s.module.grids[0].scale_root_pc(), 0);
        let r = call(
            &mut s,
            "set_grid_scale",
            r#"{"grid_index":0,"key":"D","scale":"DORIAN"}"#,
        );
        assert_eq!(r.get("root").unwrap().as_str(), Some("D"));
        assert_eq!(r.get("scale").unwrap().as_str(), Some("DORIAN"));
        assert_eq!(r.get("changed").unwrap().as_bool(), Some(true));
        assert_eq!(s.module.grids[0].scale_root_pc(), 2);
        assert_eq!(s.module.scale_root_pc(), 0); // song-wide not touched
        let sw = call(
            &mut s,
            "set_grid_scale",
            r#"{"grid_index":0,"key":"E","scale":"MINOR","song_wide":true}"#,
        );
        assert_eq!(sw.get("song_wide").unwrap().as_bool(), Some(true));
        assert_eq!(s.module.scale_root_pc(), 4);
        assert_eq!(s.module.scale_name(), "MINOR");
        assert_eq!(s.module.grids[0].scale_root_pc(), 4);
    }

    #[test]
    fn write_progression_supports_roman_degrees_voicings_bass_and_dry_run() {
        let mut s = AgentSession::from_new_song(16);
        let depth0 = s.undo_depth();
        let before = s.module.patterns[0].clone();
        let out = call(
            &mut s,
            "write_progression",
            r#"{
                "key":"C","scale":"MINOR",
                "progression":["i","VI","III","VII"],
                "ch":1,"ins":1,"vol":50,
                "bars_per_chord":1,"start_row":0,
                "voice_leading":true,"range_low":"C-3","range_high":"C-5",
                "bass_channel":0,"bass_octave":2,"bass_ins":1,"bass_vol":60
            }"#,
        );
        assert_eq!(out.get("chord_count").unwrap().as_i64(), Some(4));
        assert_eq!(out.get("rows").unwrap().as_i64(), Some(64));
        assert_eq!(arr_len(&out, "bass"), 4);
        assert_eq!(out.get("changed").unwrap().as_bool(), Some(true));
        assert_eq!(s.undo_depth(), depth0 + 1);
        let chords = out.get("chords").unwrap().as_array().unwrap();
        assert_eq!(chords[0].get("quality").unwrap().as_str(), Some("minor"));
        assert_eq!(chords[0].get("notes").unwrap().as_array().unwrap().len(), 3);
        // Chords and automatic bass roots are written to the expected cells.
        let pat = &s.module.patterns[0];
        let ch_count = s.module.channels;
        assert!((1..=96).contains(&pat.get(0, 0, ch_count).note));
        assert_eq!(note_to_string(pat.get(0, 0, ch_count).note), "C-2");
        for ch in 1..=3 {
            assert!((1..=96).contains(&pat.get(0, ch, ch_count).note));
            assert!((1..=96).contains(&pat.get(16, ch, ch_count).note));
        }
        assert!((1..=96).contains(&pat.get(48, 1, ch_count).note));
        // Voice-leading keeps consecutive chord motion compact.
        let first: Vec<i32> = (1..=3)
            .map(|ch| pat.get(0, ch, ch_count).note as i32)
            .collect();
        let second: Vec<i32> = (1..=3)
            .map(|ch| pat.get(16, ch, ch_count).note as i32)
            .collect();
        let motion: i32 = first
            .iter()
            .zip(second.iter())
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(motion <= 12, "voice leading motion too wide: {motion}");

        // dry_run validates and reports without mutating or pushing undo.
        let pat_before_dry = s.module.patterns[0].clone();
        let depth1 = s.undo_depth();
        let dry = call(
            &mut s,
            "write_progression",
            r#"{"key":"C","scale":"MAJOR","progression":"I V","ch":5,"bars_per_chord":1,"dry_run":true}"#,
        );
        assert_eq!(dry.get("changed").unwrap().as_bool(), Some(true));
        assert_eq!(dry.get("dry_run").unwrap().as_bool(), Some(true));
        assert_eq!(s.undo_depth(), depth1);
        assert_eq!(s.module.patterns[0], pat_before_dry);

        // String progression + bar addressing, voicing options and inversions.
        let bar1 = call(
            &mut s,
            "write_progression",
            r#"{"key":"A","scale":"MINOR","bar":1,"progression":"i7 V7","voicing":"7th","ch":6,"bars_per_chord":1}"#,
        );
        assert_eq!(bar1.get("chord_count").unwrap().as_i64(), Some(2));
        let chords = bar1.get("chords").unwrap().as_array().unwrap();
        assert_eq!(chords[0].get("row").unwrap().as_i64(), Some(16));
        assert_eq!(chords[0].get("abs_row").unwrap().as_i64(), Some(16));
        assert_eq!(chords[0].get("quality").unwrap().as_str(), Some("minor7"));
        assert_eq!(
            chords[1].get("quality").unwrap().as_str(),
            Some("dominant7")
        );
        assert_eq!(chords[0].get("notes").unwrap().as_array().unwrap().len(), 4);
        let _ = before;
    }
}
