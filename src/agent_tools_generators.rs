//! Deterministic melody, bassline and arpeggio generators for `AgentSession`:
//! `generate_melody`, `generate_bassline` and `generate_arp`.

use crate::agent_api::{parse_note_name, AgentSession};
use crate::agent_tools_gen_common::{
    apply_generated_notes, clamp_note_to_range, commit_pattern_edit, invert_note_in_range,
    notes_json, parse_channel_arg, parse_ins_arg, parse_octave_arg, parse_pattern_arg,
    parse_range_args, parse_row_range, round2, GenNote, ROWS_PER_BAR,
};
use crate::agent_tools_theory::{
    default_progression_entries, expand_progression_to_rows, parse_progression_arg,
    parse_progression_entry, voicing_from_args,
};
use crate::json::Json;
use crate::model::{Cell, MAX_CHANNELS};
use crate::music_theory::{
    limit_leap, note_degree_index, note_from_degree_index, parse_degree_text, pc_name,
    register_notes, resolve_chord_quality, resolve_scale_from_args, transpose_note_diatonic,
    voice_chord, RomanChord, SeededRng,
};

impl AgentSession {
    pub(crate) fn generate_arp(&mut self, args: &Json) -> Result<Json, String> {
        let pat_idx = parse_pattern_arg(self, args)?;
        let scale = resolve_scale_from_args(&self.module, args)?;
        let channels = self.module.channels.min(MAX_CHANNELS);
        let pat_rows = self.module.patterns[pat_idx].rows;
        let (start, end) = parse_row_range(args, pat_rows, 4, true)?;
        let total_rows = end - start;
        let ch = parse_channel_arg(args, channels, "ch", 0)?;
        let ins = parse_ins_arg(args, "ins", 1)?;
        let vol = args.get("vol").and_then(Json::as_u64).unwrap_or(50).min(64) as u8;
        let accent_vol = args
            .get("accent_vol")
            .and_then(Json::as_u64)
            .unwrap_or((vol as u64 + 8).min(64))
            .min(64) as u8;
        let gate = args
            .get("gate")
            .and_then(Json::as_f64)
            .unwrap_or(0.8)
            .clamp(0.1, 1.5);
        let step_rows = if let Some(v) = args.get("step_rows").and_then(Json::as_usize) {
            v.max(1)
        } else if let Some(v) = args.get("rate") {
            if let Some(s) = v.as_str() {
                match s.trim().to_ascii_lowercase().as_str() {
                    "1/16" | "16th" | "sixteenth" => 1usize,
                    "1/8" | "8th" | "eighth" => 2,
                    "1/4" | "quarter" => 4,
                    "1/2" | "half" => 8,
                    "1" | "bar" | "1bar" => 16,
                    other => {
                        return Err(format!(
                            "unknown rate '{other}' (use 1/16, 1/8, 1/4, 1/2, bar)"
                        ))
                    }
                }
            } else if let Some(n) = v.as_usize() {
                n.max(1)
            } else {
                return Err("'rate' must be a string like '1/8' or step rows".into());
            }
        } else {
            2usize
        };
        let direction = args
            .get("direction")
            .and_then(Json::as_str)
            .unwrap_or("up")
            .trim()
            .to_ascii_lowercase()
            .replace('-', "_");
        if !matches!(
            direction.as_str(),
            "up" | "down" | "updown" | "up_down" | "downup" | "down_up" | "random"
        ) {
            return Err(format!(
                "unknown arp direction '{direction}' (use up, down, updown, downup, random)"
            ));
        }
        let octave_span = args
            .get("octave_span")
            .or_else(|| args.get("octaves"))
            .and_then(Json::as_usize)
            .unwrap_or(2)
            .clamp(1, 4);
        let base_octave = parse_octave_arg(args, "octave", 4)?;
        let (range_low, range_high) =
            parse_range_args(args, &["range_low", "low"], &["range_high", "high"], 25, 85)?;
        let seed = args.get("seed").and_then(Json::as_u64).unwrap_or(1);
        let accent = args.get("accent").and_then(Json::as_bool).unwrap_or(true);
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let clear = args.get("clear").and_then(Json::as_bool).unwrap_or(true);
        let scale_mode = args
            .get("scale_arp")
            .and_then(Json::as_bool)
            .unwrap_or(false)
            || args
                .get("mode")
                .and_then(Json::as_str)
                .is_some_and(|m| m.eq_ignore_ascii_case("scale"))
            || args
                .get("chord")
                .and_then(Json::as_str)
                .is_some_and(|c| c.eq_ignore_ascii_case("scale"));

        let mut rng = SeededRng::new(seed);
        let mut spans: Vec<(usize, usize, Vec<u8>, String)> = Vec::new();
        let mut notes_out: Vec<GenNote> = Vec::new();
        let mut voicing_notes_cache: Vec<Json> = Vec::new();
        if scale_mode {
            let low = if args.get("low").is_none() && args.get("register").is_none() {
                scale.note_for_degree(1, base_octave)?
            } else {
                range_low
            };
            let high = if args.get("high").is_none() && args.get("register").is_none() {
                ((low as i32) + 24).min(96) as u8
            } else {
                range_high
            };
            let mut scale_notes = register_notes(&scale, low, high);
            if scale_notes.is_empty() {
                return Err("scale has no notes in the requested register".into());
            }
            let mut expanded = Vec::new();
            for oct in 0..octave_span as i32 {
                for &n in &scale_notes {
                    let v = n as i32 + oct * 12;
                    if v >= low as i32 && v <= high as i32 && (1..=96).contains(&v) {
                        expanded.push(v as u8);
                    }
                }
            }
            expanded.sort_unstable();
            expanded.dedup();
            scale_notes = expanded;
            spans.push((start, end, scale_notes, "scale".into()));
        } else {
            let default_rows = if let Some(v) = args.get("bars_per_chord").and_then(Json::as_f64) {
                ((v * ROWS_PER_BAR as f64).round() as usize).max(1)
            } else if let Some(v) = args.get("beats_per_chord").and_then(Json::as_f64) {
                ((v * 4.0).round() as usize).max(1)
            } else if let Some(v) = args.get("rows_per_chord").and_then(Json::as_usize) {
                v.max(1)
            } else {
                ROWS_PER_BAR
            };
            let entries = if let Some(entries) = parse_progression_arg(args)? {
                expand_progression_to_rows(entries, default_rows, Some(total_rows))?
            } else if let Some(chord_v) = args.get("chord") {
                let entry = parse_progression_entry(chord_v)?;
                expand_progression_to_rows(vec![entry], default_rows, Some(total_rows))?
            } else {
                expand_progression_to_rows(
                    default_progression_entries(&scale, total_rows, default_rows),
                    default_rows,
                    Some(total_rows),
                )?
            };
            let tool_voicing = voicing_from_args(args)?;
            let inversion = args.get("inversion").and_then(Json::as_i64).unwrap_or(0) as i32;
            let voice_leading = args
                .get("voice_leading")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            let mut row = start;
            let mut prev = Vec::new();
            for entry in entries {
                let rows = entry.rows.unwrap_or(default_rows).max(1);
                let span_end = (row + rows).min(end);
                if entry.rest || entry.roman.is_none() {
                    row += rows;
                    prev.clear();
                    continue;
                }
                let roman = entry.roman.as_ref().unwrap();
                let voicing = entry.voicing.as_deref().or(tool_voicing.as_deref());
                let quality = resolve_chord_quality(&scale, roman, voicing)?;
                let inv = entry.inversion.unwrap_or(inversion);
                let chord_notes = voice_chord(
                    &scale,
                    roman,
                    quality,
                    base_octave,
                    inv,
                    &prev,
                    range_low,
                    range_high,
                    voice_leading,
                )
                .map_err(|e| format!("arp chord '{}': {e}", roman.raw))?;
                let mut expanded = Vec::new();
                for &n in &chord_notes {
                    for oct in 0..octave_span as i32 {
                        let v = n as i32 + oct * 12;
                        if v >= range_low as i32 && v <= range_high as i32 && (1..=96).contains(&v)
                        {
                            expanded.push(v as u8);
                        }
                    }
                }
                expanded.sort_unstable();
                expanded.dedup();
                if expanded.is_empty() {
                    expanded = chord_notes.clone();
                }
                voicing_notes_cache.push(Json::obj(vec![
                    ("row", Json::int(row as i64)),
                    ("roman", Json::str(&roman.raw)),
                    ("quality", Json::str(quality.name())),
                    (
                        "notes",
                        Json::Array(
                            expanded
                                .iter()
                                .map(|&n| Json::str(crate::model::note_to_string(n)))
                                .collect(),
                        ),
                    ),
                ]));
                prev = chord_notes;
                spans.push((row, span_end, expanded, roman.raw.clone()));
                row += rows;
            }
        }
        let gate_len = |step: usize| -> usize { ((step as f64 * gate).round() as usize).max(1) };
        let arp_rhythm: Option<Vec<char>> = args
            .get("rhythm")
            .and_then(Json::as_str)
            .map(|s| s.chars().collect::<Vec<char>>())
            .filter(|v| !v.is_empty());
        for (idx_span, (span_start, span_end, seq, _label)) in spans.iter().enumerate() {
            if seq.is_empty() || span_start >= span_end {
                continue;
            }
            let len = seq.len();
            let mut k = 0usize;
            let mut row_local = *span_start;
            while row_local < *span_end {
                let pos = match direction.as_str() {
                    "down" => len - 1 - (k % len),
                    "updown" | "up_down" => {
                        if len == 1 {
                            0
                        } else {
                            let period = 2 * len - 2;
                            let p = k % period;
                            if p < len {
                                p
                            } else {
                                period - p
                            }
                        }
                    }
                    "downup" | "down_up" => {
                        if len == 1 {
                            0
                        } else {
                            let period = 2 * len - 2;
                            let p = (period - (k % period)) % period;
                            if p < len {
                                len - 1 - p
                            } else {
                                len - 1 - (period - p)
                            }
                        }
                    }
                    "random" => rng.index(len),
                    _ => k % len,
                };
                let note = seq[pos];
                let mut v = if accent && (row_local - start) % 4 == 0 {
                    accent_vol
                } else {
                    vol
                };
                if let Some(rc) = arp_rhythm.as_ref() {
                    let ch_at = rc[k % rc.len()];
                    if matches!(ch_at, '.' | '-' | '_' | ' ') {
                        row_local += step_rows;
                        k += 1;
                        continue;
                    }
                    if ch_at == 'X' {
                        v = accent_vol;
                    }
                }
                let lim = (*span_end).saturating_sub(row_local);
                notes_out.push(GenNote {
                    row: row_local,
                    len: gate_len(step_rows).min(lim.max(1)),
                    note,
                    ins,
                    vol: v,
                    fx: 0,
                    param: 0,
                });
                row_local += step_rows;
                k += 1;
            }
            let _ = idx_span;
        }
        let before = self.module.patterns[pat_idx].clone();
        let mut pat = before.clone();
        let (written, offs) =
            apply_generated_notes(&mut pat, ch, channels, start, end, &notes_out, clear);
        let changed = commit_pattern_edit(self, pat_idx, before, pat, dry_run, "AI: generate arp");
        Ok(Json::obj(vec![
            ("pattern", Json::int(pat_idx as i64)),
            ("key", Json::str(pc_name(scale.root))),
            ("scale", Json::str(&scale.name)),
            (
                "mode",
                Json::str(if scale_mode { "scale" } else { "chord" }),
            ),
            ("ch", Json::int(ch as i64)),
            ("start_row", Json::int(start as i64)),
            ("rows", Json::int(total_rows as i64)),
            ("rate_rows", Json::int(step_rows as i64)),
            ("direction", Json::str(direction)),
            ("octave_span", Json::int(octave_span as i64)),
            ("gate", Json::Number(round2(gate))),
            ("voicings", Json::Array(voicing_notes_cache)),
            ("written", Json::int(written as i64)),
            ("note_offs_added", Json::int(offs as i64)),
            ("notes", notes_json(&notes_out, start, Some(&scale))),
            ("changed", Json::Bool(changed)),
            ("dry_run", Json::Bool(dry_run)),
        ]))
    }

    pub(crate) fn generate_bassline(&mut self, args: &Json) -> Result<Json, String> {
        let pat_idx = parse_pattern_arg(self, args)?;
        let scale = resolve_scale_from_args(&self.module, args)?;
        let channels = self.module.channels.min(MAX_CHANNELS);
        let pat_rows = self.module.patterns[pat_idx].rows;
        let (start, end) = parse_row_range(args, pat_rows, 4, true)?;
        let total_rows = end - start;
        let ch = parse_channel_arg(args, channels, "ch", 0)?;
        let ins = parse_ins_arg(args, "ins", 1)?;
        let vol = args.get("vol").and_then(Json::as_u64).unwrap_or(48).min(64) as u8;
        let accent_vol = args
            .get("accent_vol")
            .and_then(Json::as_u64)
            .unwrap_or((vol as u64 + 16).min(64))
            .min(64) as u8;
        let octave = parse_octave_arg(args, "octave", 2)?;
        let (low, high) =
            parse_range_args(args, &["range_low", "low"], &["range_high", "high"], 13, 60)?;
        let gate = args
            .get("gate")
            .and_then(Json::as_f64)
            .unwrap_or(0.85)
            .clamp(0.1, 1.5);
        let groove_raw = args
            .get("groove")
            .and_then(Json::as_str)
            .unwrap_or("straight")
            .trim()
            .to_ascii_lowercase();
        let template = match groove_raw.as_str() {
            "straight" | "basic" | "half" => "x.......x.......",
            "driving" | "eighths" | "8th" | "8ths" | "pulse" => "x.x.x.x.x.x.x.x.",
            "sixteenths" | "16th" | "16ths" => "xxxxxxxxxxxxxxxx",
            "syncopated" | "sync" => "x..x..x...x..x..",
            "funk" | "funky" => "x..x.x..x..x..x.",
            "acid" | "acidic" => "x.x.xx.x..x.x.xx",
            "walking" | "walk" => "x...x...x...x...",
            other => {
                return Err(format!(
                    "unknown bass groove '{other}' (use straight, driving, syncopated, funk, acid, walking, sixteenths or a custom 'rhythm')"
                ))
            }
        };
        let rhythm = args
            .get("rhythm")
            .and_then(Json::as_str)
            .unwrap_or(template)
            .to_string();
        if rhythm.is_empty() {
            return Err("bass rhythm must not be empty".into());
        }
        let passing_tones = args
            .get("passing_tones")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let slides = args.get("slides").and_then(Json::as_bool).unwrap_or(true);
        let slide_speed = args
            .get("slide_speed")
            .and_then(Json::as_u64)
            .unwrap_or(0x20)
            .min(255) as u8;
        let default_rows = if let Some(v) = args.get("bars_per_chord").and_then(Json::as_f64) {
            ((v * ROWS_PER_BAR as f64).round() as usize).max(1)
        } else if let Some(v) = args.get("beats_per_chord").and_then(Json::as_f64) {
            ((v * 4.0).round() as usize).max(1)
        } else if let Some(v) = args.get("rows_per_chord").and_then(Json::as_usize) {
            v.max(1)
        } else {
            ROWS_PER_BAR
        };
        let entries = if let Some(entries) = parse_progression_arg(args)? {
            expand_progression_to_rows(entries, default_rows, Some(total_rows))?
        } else {
            expand_progression_to_rows(
                default_progression_entries(&scale, total_rows, default_rows),
                default_rows,
                Some(total_rows),
            )?
        };
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let clear = args.get("clear").and_then(Json::as_bool).unwrap_or(true);

        let fold_note = |n: i32| -> Option<u8> {
            let mut v = n;
            while v < low as i32 {
                v += 12;
            }
            while v > high as i32 {
                v -= 12;
            }
            ((1..=96).contains(&v) && v >= low as i32 && v <= high as i32).then_some(v as u8)
        };
        let mut warnings = Vec::new();
        let mut spans: Vec<(usize, usize, RomanChord, Vec<GenNote>)> = Vec::new();
        let mut row = start;
        let mut prog_json = Vec::new();
        for (ci, entry) in entries.iter().enumerate() {
            let rows = entry.rows.unwrap_or(default_rows).max(1);
            let span_end = (row + rows).min(end);
            if entry.rest || entry.roman.is_none() {
                row += rows;
                continue;
            }
            let roman = entry.roman.as_ref().unwrap().clone();
            let base_root = match scale.note_for_degree(roman.degree, octave) {
                Ok(n) => n as i32 + roman.accidental,
                Err(e) => {
                    warnings.push(format!("chord {ci} bass root: {e}"));
                    row += rows;
                    continue;
                }
            };
            let Some(base_note) = fold_note(base_root) else {
                warnings.push(format!(
                    "chord {ci} bass root out of range {}..{}",
                    low, high
                ));
                row += rows;
                continue;
            };
            let mut notes: Vec<GenNote> = Vec::new();
            let mut prev_note: Option<u8> = None;
            let rchars: Vec<char> = rhythm.chars().collect();
            for off in 0..(span_end - row) {
                let ch_at = rchars[(off % ROWS_PER_BAR) % rchars.len()];
                if matches!(ch_at, '.' | '-' | '_' | ' ') {
                    continue;
                }
                let mut note = base_note;
                match ch_at {
                    'o' | 'O' => {
                        if let Some(n) = fold_note(note as i32 + 12) {
                            note = n;
                        }
                    }
                    'f' | 'F' | '5' => {
                        if let Some(n) = fold_note(note as i32 + 7) {
                            note = n;
                        }
                    }
                    'p' | 'P' => {
                        // Diatonic passing/approach tone toward the next chord root.
                        let next_roman = entries
                            .iter()
                            .skip(ci + 1)
                            .find_map(|e| e.roman.as_ref())
                            .unwrap_or(&roman);
                        let next_root = scale
                            .note_for_degree(next_roman.degree, octave)
                            .map(|n| n as i32 + next_roman.accidental)
                            .ok()
                            .and_then(fold_note)
                            .unwrap_or(base_note);
                        let approach = if let (Some(cur_i), Some(next_i)) = (
                            note_degree_index(base_note, scale.root, &scale.intervals),
                            note_degree_index(next_root, scale.root, &scale.intervals),
                        ) {
                            let dir = if next_i >= cur_i { -1 } else { 1 };
                            note_from_degree_index(
                                next_i + dir,
                                scale.root,
                                &scale.intervals,
                                low,
                                high,
                            )
                            .or_else(|| {
                                note_from_degree_index(
                                    next_i - dir,
                                    scale.root,
                                    &scale.intervals,
                                    low,
                                    high,
                                )
                            })
                        } else {
                            None
                        };
                        if let Some(a) = approach {
                            note = a;
                        }
                    }
                    _ => {}
                }
                let mut fx = 0u8;
                let mut param = 0u8;
                if slides && matches!(ch_at, 's' | 'S' | '~') && prev_note.is_some() {
                    fx = crate::model::FX_TONE_PORTA;
                    param = slide_speed;
                }
                let accent = ch_at == 'X' || off % ROWS_PER_BAR == 0;
                notes.push(GenNote {
                    row: row + off,
                    len: 1,
                    note,
                    ins,
                    vol: if accent { accent_vol } else { vol },
                    fx,
                    param,
                });
                prev_note = Some(note);
            }
            // Optional passing tone in the last free grid slot before the next
            // chord when the roots differ.
            if passing_tones && span_end > row {
                let last = span_end - 1;
                if !notes.iter().any(|n| n.row == last) {
                    let next_roman = entries.iter().skip(ci + 1).find_map(|e| e.roman.as_ref());
                    if let Some(next_roman) = next_roman {
                        let next_root = scale
                            .note_for_degree(next_roman.degree, octave)
                            .map(|n| n as i32 + next_roman.accidental)
                            .ok()
                            .and_then(fold_note);
                        if let Some(next_root_note) = next_root {
                            if next_root_note != base_note {
                                let cur_i =
                                    note_degree_index(base_note, scale.root, &scale.intervals);
                                let next_i =
                                    note_degree_index(next_root_note, scale.root, &scale.intervals);
                                if let (Some(ci_idx), Some(ni)) = (cur_i, next_i) {
                                    let dir = if ni >= ci_idx { -1 } else { 1 };
                                    if let Some(pnote) = note_from_degree_index(
                                        ni + dir,
                                        scale.root,
                                        &scale.intervals,
                                        low,
                                        high,
                                    ) {
                                        notes.push(GenNote {
                                            row: last,
                                            len: 1,
                                            note: pnote,
                                            ins,
                                            vol: vol.saturating_sub(4),
                                            fx: 0,
                                            param: 0,
                                        });
                                        notes.sort_by_key(|n| n.row);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // Bass notes sustain until the next hit (or span end), with gate.
            notes.sort_by_key(|n| n.row);
            for i in 0..notes.len() {
                let next_row = notes.get(i + 1).map(|n| n.row).unwrap_or(span_end);
                let gap = next_row.saturating_sub(notes[i].row).max(1);
                notes[i].len = ((gap as f64 * gate).round() as usize).clamp(1, gap.max(1));
            }
            prog_json.push(Json::obj(vec![
                ("index", Json::int(ci as i64)),
                ("roman", Json::str(&roman.raw)),
                ("row", Json::int(row as i64)),
                ("abs_row", Json::int(row as i64)),
                ("rows", Json::int(rows as i64)),
                ("root", Json::str(crate::model::note_to_string(base_note))),
            ]));
            spans.push((row, span_end, roman, notes));
            row += rows;
        }
        let all_notes: Vec<GenNote> = spans
            .iter()
            .flat_map(|(_, _, _, n)| n.iter().copied())
            .collect();
        let before = self.module.patterns[pat_idx].clone();
        let mut pat = before.clone();
        let (written, offs) =
            apply_generated_notes(&mut pat, ch, channels, start, end, &all_notes, clear);
        let changed =
            commit_pattern_edit(self, pat_idx, before, pat, dry_run, "AI: generate bassline");
        let accents = all_notes.iter().filter(|n| n.vol == accent_vol).count();
        let slide_count = all_notes
            .iter()
            .filter(|n| n.fx == crate::model::FX_TONE_PORTA)
            .count();
        let mut hints = Vec::new();
        if !slides {
            hints.push(Json::str(
                "Slides disabled: pass slides:true to write tone-porta (3xx) slides on 's' rhythm steps.",
            ));
        }
        if slide_count == 0 {
            hints.push(Json::str(
                "Slide idea: put 's' or '~' at a rhythm step to glide from the previous note.",
            ));
        }
        if accents == 0 {
            hints.push(Json::str(
                "Accent idea: use 'X' at a step or set accent_vol to lift downbeats.",
            ));
        }
        Ok(Json::obj(vec![
            ("pattern", Json::int(pat_idx as i64)),
            ("key", Json::str(pc_name(scale.root))),
            ("scale", Json::str(&scale.name)),
            ("ch", Json::int(ch as i64)),
            ("start_row", Json::int(start as i64)),
            ("rows", Json::int(total_rows as i64)),
            ("groove", Json::str(groove_raw)),
            ("rhythm", Json::str(rhythm)),
            ("octave", Json::int(octave as i64)),
            ("passing_tones", Json::Bool(passing_tones)),
            ("progression", Json::Array(prog_json)),
            ("written", Json::int(written as i64)),
            ("note_offs_added", Json::int(offs as i64)),
            ("accents", Json::int(accents as i64)),
            ("slides", Json::int(slide_count as i64)),
            ("hints", Json::Array(hints)),
            ("notes", notes_json(&all_notes, start, Some(&scale))),
            ("changed", Json::Bool(changed)),
            ("dry_run", Json::Bool(dry_run)),
            (
                "warnings",
                Json::Array(warnings.into_iter().map(Json::str).collect()),
            ),
        ]))
    }

    pub(crate) fn generate_melody(&mut self, args: &Json) -> Result<Json, String> {
        let pat_idx = parse_pattern_arg(self, args)?;
        let scale = resolve_scale_from_args(&self.module, args)?;
        let channels = self.module.channels.min(MAX_CHANNELS);
        let pat_rows = self.module.patterns[pat_idx].rows;
        let (start, end) = parse_row_range(args, pat_rows, 4, true)?;
        let total_rows = end - start;
        let ch = parse_channel_arg(args, channels, "ch", 0)?;
        let ins = parse_ins_arg(args, "ins", 1)?;
        let vol = args.get("vol").and_then(Json::as_u64).unwrap_or(52).min(64) as u8;
        let octave = parse_octave_arg(args, "octave", 4)?;
        let (formula_low, formula_high) = if args.get("low").is_none()
            && args.get("high").is_none()
            && args.get("register_low").is_none()
            && args.get("register_high").is_none()
            && args.get("register").is_none()
        {
            let lo = scale.note_for_degree(1, octave)?;
            let hi = scale.note_for_degree(1, (octave + 1).min(7)).unwrap_or(lo);
            (lo, hi.max(lo))
        } else {
            parse_range_args(
                args,
                &["register_low", "low"],
                &["register_high", "high"],
                49,
                72,
            )?
        };
        let low = formula_low.min(formula_high);
        let high = formula_low.max(formula_high);
        let scale_notes = register_notes(&scale, low, high);
        if scale_notes.len() < 2 {
            return Err(format!(
                "register {}..{} has fewer than two {} notes",
                crate::model::note_to_string(low),
                crate::model::note_to_string(high),
                scale.name
            ));
        }
        let grid_rows = args
            .get("grid_rows")
            .or_else(|| args.get("step_rows"))
            .and_then(Json::as_usize)
            .unwrap_or(2)
            .clamp(1, 16);
        if total_rows < grid_rows {
            return Err(format!(
                "row range ({total_rows}) is shorter than one grid row ({grid_rows})"
            ));
        }
        let phrase_bars = args
            .get("phrase_bars")
            .or_else(|| args.get("phrase_length"))
            .and_then(Json::as_usize)
            .unwrap_or(2)
            .clamp(1, 64);
        let phrase_rows = (phrase_bars * ROWS_PER_BAR).min(total_rows).max(grid_rows);
        let phrase_slots = (phrase_rows / grid_rows).max(1);
        let phrase_count = total_rows.div_ceil(phrase_rows).max(1);
        let density = args
            .get("density")
            .and_then(Json::as_f64)
            .unwrap_or(0.65)
            .clamp(0.05, 1.0) as f32;
        let rests = args
            .get("rest_chance")
            .or_else(|| args.get("rests"))
            .and_then(Json::as_f64)
            .unwrap_or(0.08)
            .clamp(0.0, 0.9) as f32;
        let syncopation = args
            .get("syncopation")
            .and_then(Json::as_f64)
            .unwrap_or(0.0)
            .clamp(0.0, 1.0) as f32;
        let contour = args
            .get("contour")
            .and_then(Json::as_str)
            .unwrap_or("arch")
            .trim()
            .to_ascii_lowercase();
        if !matches!(
            contour.as_str(),
            "arch" | "ascending" | "asc" | "descending" | "desc" | "wave" | "flat" | "random"
        ) {
            return Err(format!(
                "unknown contour '{contour}' (use arch, ascending, descending, wave, flat or random)"
            ));
        }
        let max_leap = args
            .get("max_leap")
            .and_then(Json::as_i64)
            .unwrap_or(7)
            .clamp(1, 24) as i32;
        let gate = args
            .get("gate")
            .and_then(Json::as_f64)
            .unwrap_or(0.9)
            .clamp(0.1, 1.5);
        let seed = args.get("seed").and_then(Json::as_u64).unwrap_or(1);
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let clear = args.get("clear").and_then(Json::as_bool).unwrap_or(true);
        let repetition = args
            .get("repetition")
            .and_then(Json::as_bool)
            .unwrap_or(true);
        let variation = args
            .get("variation")
            .or_else(|| args.get("development"))
            .and_then(Json::as_str)
            .unwrap_or("mixed")
            .trim()
            .to_ascii_lowercase()
            .replace('-', "_");
        if !matches!(
            variation.as_str(),
            "repeat"
                | "sequence"
                | "inversion"
                | "invert"
                | "call_response"
                | "callresponse"
                | "mixed"
                | "auto"
        ) {
            return Err(format!(
                "unknown variation '{variation}' (use repeat, sequence, inversion, call-response or mixed)"
            ));
        }
        let seq_step = args
            .get("sequence_step")
            .or_else(|| args.get("sequence_steps"))
            .or_else(|| args.get("steps"))
            .and_then(Json::as_i64)
            .unwrap_or(1) as i32;
        let explicit_motif = match args.get("motif") {
            Some(v) => {
                let arr = v
                    .as_array()
                    .ok_or("'motif' must be an array of scale degrees or note names")?;
                let mut out = Vec::new();
                for item in arr {
                    let note = if let Some(d) = item.as_i64() {
                        let (deg, acc) = parse_degree_text(&d.to_string())?;
                        scale
                            .note_for_degree(deg, octave)
                            .map(|n| n as i32 + acc)
                            .ok()
                            .and_then(|n| clamp_note_to_range(n, low, high, &scale))
                    } else if let Some(s) = item.as_str() {
                        if let Ok((deg, acc)) = parse_degree_text(s) {
                            scale
                                .note_for_degree(deg, octave)
                                .map(|n| n as i32 + acc)
                                .ok()
                                .and_then(|n| clamp_note_to_range(n, low, high, &scale))
                        } else {
                            parse_note_name(s)
                                .filter(|&n| (1..=96).contains(&n))
                                .and_then(|n| clamp_note_to_range(n as i32, low, high, &scale))
                        }
                    } else {
                        None
                    };
                    let note = note.ok_or_else(|| {
                        "motif entries must be scale degrees or note names inside the register"
                            .to_string()
                    })?;
                    out.push(note);
                }
                if out.is_empty() {
                    return Err("'motif' must not be empty".into());
                }
                Some(out)
            }
            None => None,
        };
        let humanize = parse_humanize_args(args)?;
        let mut rng = SeededRng::new(seed);
        let rhythm_chars: Option<Vec<char>> = args
            .get("rhythm")
            .or_else(|| args.get("rhythm_grid"))
            .and_then(Json::as_str)
            .map(|s| {
                s.chars()
                    .filter(|c| !c.is_whitespace())
                    .collect::<Vec<char>>()
            })
            .filter(|v| !v.is_empty());

        // Rhythm template for one phrase.
        let mut rhythm_template: Vec<bool> = vec![false; phrase_slots];
        if let Some(chars) = rhythm_chars.as_deref() {
            for (i, slot) in rhythm_template.iter_mut().enumerate() {
                let c = chars[i % chars.len()];
                *slot = !matches!(c, '.' | '-' | '_' | '0');
            }
        } else {
            for (i, slot) in rhythm_template.iter_mut().enumerate() {
                let mut p = density;
                if syncopation > 0.0 {
                    if i % 2 == 1 {
                        p = (p + 0.25 * syncopation).min(0.98);
                    } else {
                        p *= 1.0 - 0.5 * syncopation;
                    }
                }
                if i == 0 && density > 0.1 {
                    p = p.max(0.85);
                }
                *slot = rng.chance(p) && !rng.chance(rests);
            }
            if phrase_slots >= 2 && rhythm_template.iter().filter(|&&b| b).count() < 2 {
                rhythm_template[0] = true;
                rhythm_template[phrase_slots / 2] = true;
            }
        }
        let onset_slots: Vec<usize> = rhythm_template
            .iter()
            .enumerate()
            .filter_map(|(i, &on)| on.then_some(i))
            .collect();
        if onset_slots.is_empty() {
            return Err(
                "melody rhythm/density produced no notes; raise density or add x marks".into(),
            );
        }

        let make_pitches = |rng: &mut SeededRng| -> Vec<u8> {
            let mut pitches = Vec::with_capacity(onset_slots.len());
            let mut prev: Option<u8> = None;
            for (oi, _slot) in onset_slots.iter().enumerate() {
                let note = if let Some(motif) = explicit_motif.as_ref() {
                    let n = motif[oi % motif.len()];
                    if let Some(pv) = prev {
                        limit_leap(pv, n, &scale, low, high, max_leap)
                    } else {
                        n
                    }
                } else if contour == "random" {
                    let candidates: Vec<u8> = match prev {
                        Some(pv) => scale_notes
                            .iter()
                            .copied()
                            .filter(|&n| (n as i32 - pv as i32).abs() <= max_leap && n != pv)
                            .collect(),
                        None => scale_notes.clone(),
                    };
                    if candidates.is_empty() {
                        scale_notes[rng.index(scale_notes.len())]
                    } else {
                        candidates[rng.index(candidates.len())]
                    }
                } else {
                    let pos = if onset_slots.len() <= 1 {
                        0.5
                    } else {
                        oi as f32 / (onset_slots.len() - 1) as f32
                    };
                    let frac = match contour.as_str() {
                        "ascending" | "asc" => pos,
                        "descending" | "desc" => 1.0 - pos,
                        "wave" => 0.5 + 0.36 * (pos * std::f32::consts::TAU * 2.0).sin(),
                        "flat" => 0.5 + 0.08 * (pos * std::f32::consts::TAU).sin(),
                        _ => (pos * std::f32::consts::PI).sin(),
                    }
                    .clamp(0.0, 1.0);
                    let jitter = rng.range_i32(-2, 2);
                    let target_note =
                        (low as f32 + (high as f32 - low as f32) * frac + jitter as f32) as i32;
                    let target_note = target_note.clamp(low as i32, high as i32) as u8;
                    let mut best: Option<(i32, u8)> = None;
                    if let Some(pv) = prev {
                        for &cand in &scale_notes {
                            if (cand as i32 - pv as i32).abs() > max_leap {
                                continue;
                            }
                            let mut score = (cand as i32 - target_note as i32).abs();
                            if cand == pv {
                                score += 2;
                            }
                            if best.is_none_or(|(s, _)| score < s) {
                                best = Some((score, cand));
                            }
                        }
                        best.map(|(_, n)| n).unwrap_or_else(|| {
                            limit_leap(pv, target_note, &scale, low, high, max_leap)
                        })
                    } else {
                        scale_notes
                            .iter()
                            .copied()
                            .min_by_key(|&cand| (cand as i32 - target_note as i32).abs())
                            .unwrap_or(49)
                    }
                };
                pitches.push(note);
                prev = Some(note);
            }
            pitches
        };

        let motif_pitches = make_pitches(&mut rng);
        let motif_pivot = motif_pitches.first().copied().unwrap_or(scale_notes[0]);
        let mut phrase_info: Vec<Json> = Vec::new();
        let mut all_events: Vec<GenNote> = Vec::new();
        let mut humanize_rng = SeededRng::new(seed ^ 0xA5A5_5A5A);
        let mut pan_applied = 0usize;
        let mut timing_applied = 0usize;
        for p in 0..phrase_count {
            let phrase_start = start + p * phrase_rows;
            if phrase_start >= end {
                break;
            }
            let this_phrase_rows = (end - phrase_start).min(phrase_rows);
            let variant = if !repetition && p > 0 {
                "fresh"
            } else {
                match variation.as_str() {
                    "repeat" => "repeat",
                    "sequence" => "sequence",
                    "inversion" | "invert" => {
                        if p % 2 == 1 {
                            "inversion"
                        } else {
                            "repeat"
                        }
                    }
                    "call_response" | "callresponse" => {
                        if p % 2 == 1 {
                            "answer"
                        } else {
                            "call"
                        }
                    }
                    _ => match p % 4 {
                        0 => "repeat",
                        1 => "sequence",
                        2 => "inversion",
                        _ => "sequence",
                    },
                }
            };
            let base_pitches = if variant == "fresh" {
                make_pitches(&mut rng)
            } else {
                motif_pitches.clone()
            };
            let mut pitches: Vec<u8> = base_pitches
                .iter()
                .map(|&n| match variant {
                    "sequence" => {
                        let steps = seq_step
                            * if variation == "mixed" || variation == "auto" {
                                if p % 4 == 1 {
                                    1
                                } else {
                                    2
                                }
                            } else {
                                p as i32
                            };
                        transpose_note_diatonic(n, steps, &scale, low, high).unwrap_or(n)
                    }
                    "inversion" | "answer" => {
                        let mut inv =
                            invert_note_in_range(n, motif_pivot, &scale, low, high).unwrap_or(n);
                        if variant == "answer" && seq_step != 0 {
                            inv = transpose_note_diatonic(inv, seq_step, &scale, low, high)
                                .unwrap_or(inv);
                        }
                        inv
                    }
                    _ => n,
                })
                .collect();
            // Enforce max leap across the phrase and from the previous phrase.
            let mut prev = all_events.last().map(|e| e.note);
            for (oi, &slot) in onset_slots.iter().enumerate() {
                let off = slot * grid_rows;
                if off >= this_phrase_rows {
                    continue;
                }
                if let Some(pv) = prev {
                    pitches[oi] = limit_leap(pv, pitches[oi], &scale, low, high, max_leap);
                }
                prev = Some(pitches[oi]);
            }
            let mut phrase_notes = 0usize;
            for (oi, &slot) in onset_slots.iter().enumerate() {
                let off = slot * grid_rows;
                if off >= this_phrase_rows {
                    continue;
                }
                let next_off = onset_slots
                    .iter()
                    .skip(oi + 1)
                    .map(|&s| s * grid_rows)
                    .find(|&o| o < this_phrase_rows)
                    .unwrap_or(this_phrase_rows);
                let spacing = next_off.saturating_sub(off).max(1);
                let len = ((spacing as f64 * gate).round() as usize).clamp(1, spacing.max(1));
                let accent = slot % 4 == 0;
                let mut note_vol = if accent { (vol + 8).min(64) } else { vol };
                if humanize.amount > 0 {
                    let jitter = humanize_rng.range_i32(-humanize.amount, humanize.amount);
                    note_vol = (note_vol as i32 + jitter).clamp(1, 64) as u8;
                }
                let mut fx = 0u8;
                let mut param = 0u8;
                if humanize.timing > 0 {
                    let delay = (humanize_rng.next_u32() % (humanize.timing as u32 + 1)) as u8;
                    if delay > 0 {
                        let mut cell = Cell::default();
                        if crate::agent_tools_ext::apply_note_delay(&mut cell, delay) == Some(true)
                        {
                            fx = cell.effect;
                            param = cell.param;
                            timing_applied += 1;
                        }
                    }
                }
                if humanize.pan_jitter > 0 && fx == 0 && param == 0 {
                    let off_pan = humanize_rng.range_i32(-humanize.pan_jitter, humanize.pan_jitter);
                    let pan = (128 + off_pan).clamp(0, 255) as u8;
                    fx = crate::model::FX_SET_PANNING;
                    param = pan;
                    pan_applied += 1;
                }
                all_events.push(GenNote {
                    row: phrase_start + off,
                    len,
                    note: pitches[oi],
                    ins,
                    vol: note_vol,
                    fx,
                    param,
                });
                phrase_notes += 1;
            }
            phrase_info.push(Json::obj(vec![
                ("index", Json::int(p as i64)),
                ("start_row", Json::int((phrase_start - start) as i64)),
                ("rows", Json::int(this_phrase_rows as i64)),
                ("variation", Json::str(variant)),
                ("notes", Json::int(phrase_notes as i64)),
            ]));
        }
        all_events.sort_by_key(|n| n.row);
        let before = self.module.patterns[pat_idx].clone();
        let mut pat = before.clone();
        let (written, offs) =
            apply_generated_notes(&mut pat, ch, channels, start, end, &all_events, clear);
        let changed =
            commit_pattern_edit(self, pat_idx, before, pat, dry_run, "AI: generate melody");
        Ok(Json::obj(vec![
            ("pattern", Json::int(pat_idx as i64)),
            ("key", Json::str(pc_name(scale.root))),
            ("scale", Json::str(&scale.name)),
            ("ch", Json::int(ch as i64)),
            ("start_row", Json::int(start as i64)),
            ("rows", Json::int(total_rows as i64)),
            ("register_low", Json::str(crate::model::note_to_string(low))),
            (
                "register_high",
                Json::str(crate::model::note_to_string(high)),
            ),
            ("grid_rows", Json::int(grid_rows as i64)),
            ("contour", Json::str(contour)),
            ("variation", Json::str(variation)),
            ("repetition", Json::Bool(repetition)),
            ("sequence_step", Json::int(seq_step as i64)),
            ("max_leap", Json::int(max_leap as i64)),
            ("density", Json::Number(round2(density as f64))),
            ("syncopation", Json::Number(round2(syncopation as f64))),
            ("seed", Json::int(seed as i64)),
            (
                "motif",
                Json::Array(
                    motif_pitches
                        .iter()
                        .map(|&n| Json::str(crate::model::note_to_string(n)))
                        .collect(),
                ),
            ),
            ("phrases", Json::Array(phrase_info)),
            ("written", Json::int(written as i64)),
            ("note_offs_added", Json::int(offs as i64)),
            ("humanized_timing", Json::int(timing_applied as i64)),
            ("humanized_pan", Json::int(pan_applied as i64)),
            ("notes", notes_json(&all_events, start, Some(&scale))),
            ("changed", Json::Bool(changed)),
            ("dry_run", Json::Bool(dry_run)),
        ]))
    }
}

#[derive(Clone, Copy, Default)]
struct HumanizeArgs {
    amount: i32,
    timing: u8,
    pan_jitter: i32,
}

fn parse_humanize_args(args: &Json) -> Result<HumanizeArgs, String> {
    let mut h = HumanizeArgs::default();
    if let Some(v) = args.get("humanize") {
        if let Some(b) = v.as_bool() {
            if b {
                h.amount = 6;
            }
        } else if let Some(n) = v.as_i64() {
            h.amount = n.clamp(0, 32) as i32;
        } else if let Some(obj) = v.as_object() {
            let _ = obj;
            h.amount = v
                .get("amount")
                .and_then(Json::as_i64)
                .unwrap_or(0)
                .clamp(0, 32) as i32;
            h.timing = v.get("timing").and_then(Json::as_u64).unwrap_or(0).min(15) as u8;
            h.pan_jitter = v
                .get("pan_jitter")
                .or_else(|| v.get("pan"))
                .and_then(Json::as_i64)
                .unwrap_or(0)
                .clamp(0, 64) as i32;
        } else {
            return Err(
                "'humanize' must be a bool, number, or {amount, timing, pan_jitter}".into(),
            );
        }
    }
    if let Some(v) = args.get("humanize_amount").and_then(Json::as_i64) {
        h.amount = v.clamp(0, 32) as i32;
    }
    if let Some(v) = args.get("humanize_timing").and_then(Json::as_u64) {
        h.timing = v.min(15) as u8;
    }
    if let Some(v) = args.get("pan_jitter").and_then(Json::as_i64) {
        h.pan_jitter = v.clamp(0, 64) as i32;
    }
    Ok(h)
}

#[cfg(test)]
mod tests {
    use crate::agent_api::AgentSession;
    use crate::agent_tools_gen_common::test_support::{arr_len, call};
    use crate::model::note_in_scale_mask;

    #[test]
    fn deterministic_generators_are_seeded_dry_run_and_one_undo() {
        let mut s = AgentSession::from_new_song(16);
        // generate_melody dry run then real.
        let depth0 = s.undo_depth();
        let empty = s.module.patterns[0].clone();
        let dry = call(
            &mut s,
            "generate_melody",
            r#"{"bars":4,"key":"C","scale":"MAJOR","ch":4,"ins":2,"seed":7,"density":0.7,"grid_rows":2,"dry_run":true}"#,
        );
        assert_eq!(dry.get("dry_run").unwrap().as_bool(), Some(true));
        assert_eq!(dry.get("changed").unwrap().as_bool(), Some(true));
        assert!(dry.get("written").unwrap().as_i64().unwrap() > 0);
        assert_eq!(s.undo_depth(), depth0);
        assert_eq!(s.module.patterns[0], empty);

        let args = r#"{"bars":4,"key":"C","scale":"MAJOR","ch":4,"ins":2,"seed":7,"density":0.7,"grid_rows":2,"contour":"arch","motif":[1,3,5,3],"variation":"mixed","humanize":{"amount":5,"timing":2,"pan_jitter":12}}"#;
        let m1 = call(&mut s, "generate_melody", args);
        assert_eq!(m1.get("changed").unwrap().as_bool(), Some(true));
        assert!(m1.get("written").unwrap().as_i64().unwrap() > 0);
        assert_eq!(
            arr_len(&m1, "notes"),
            m1.get("written").unwrap().as_usize().unwrap()
        );
        assert!(!m1.get("phrases").unwrap().as_array().unwrap().is_empty());
        assert_eq!(s.undo_depth(), depth0 + 1);
        let pat1 = s.module.patterns[0].clone();
        let ch_count = s.module.channels;
        for r in 0..pat1.rows {
            let cell = pat1.get(r, 4, ch_count);
            if cell.note != 0 && cell.note != crate::model::NOTE_OFF {
                assert!(note_in_scale_mask(cell.note, 0, 0x0AB5));
            }
        }
        // Same seed produces identical output.
        let mut s2 = AgentSession::from_new_song(16);
        let m2 = call(&mut s2, "generate_melody", args);
        assert_eq!(m1.get("written"), m2.get("written"));
        assert_eq!(pat1, s2.module.patterns[0]);
        let mut s3 = AgentSession::from_new_song(16);
        let m3 = call(
            &mut s3,
            "generate_melody",
            r#"{"bars":4,"key":"C","scale":"MAJOR","ch":4,"ins":2,"seed":8,"density":0.7,"grid_rows":2}"#,
        );
        assert_ne!(m1.get("notes"), m3.get("notes"));

        // generate_chords with voicing + automatic bass roots.
        let c_depth = s.undo_depth();
        let ch = call(
            &mut s,
            "generate_chords",
            r#"{"key":"A","scale":"MINOR","progression":["i","VI","III","VII"],"ch":6,"ins":3,"style":"keys","voicing":"7th","bass_channel":5,"bars_per_chord":1,"bars":4}"#,
        );
        assert_eq!(ch.get("changed").unwrap().as_bool(), Some(true));
        assert_eq!(ch.get("chord_count").unwrap().as_i64(), Some(4));
        assert_eq!(arr_len(&ch, "bass"), 4);
        assert_eq!(s.undo_depth(), c_depth + 1);

        // generate_arp chord and scale modes.
        let a1 = call(
            &mut s,
            "generate_arp",
            r#"{"key":"C","scale":"MINOR","progression":["i","VI"],"ch":8,"ins":4,"rate":"1/8","gate":0.5,"direction":"updown","octave_span":2,"bars":2}"#,
        );
        assert_eq!(a1.get("mode").unwrap().as_str(), Some("chord"));
        assert!(a1.get("written").unwrap().as_i64().unwrap() > 8);
        assert!(a1.get("note_offs_added").unwrap().as_i64().unwrap() > 0);
        let a2 = call(
            &mut s,
            "generate_arp",
            r#"{"key":"C","scale":"MAJOR","mode":"scale","ch":9,"ins":4,"rate":"1/8","direction":"down","octave_span":2,"bars":1}"#,
        );
        assert_eq!(a2.get("mode").unwrap().as_str(), Some("scale"));
        assert!(a2.get("written").unwrap().as_i64().unwrap() > 0);

        // generate_bassline with groove, accents, passing tones and slides.
        let b1 = call(
            &mut s,
            "generate_bassline",
            r#"{"key":"C","scale":"MINOR","ch":1,"ins":1,"progression":["i","VI","III","VII"],"groove":"acid","bars":4,"slides":true,"passing_tones":true,"octave":2}"#,
        );
        assert_eq!(b1.get("changed").unwrap().as_bool(), Some(true));
        assert_eq!(arr_len(&b1, "progression"), 4);
        assert!(b1.get("accents").unwrap().as_i64().unwrap() > 0);
        assert!(b1.get("notes").unwrap().as_array().unwrap().len() >= 8);
        let b_dry = call(
            &mut s,
            "generate_bassline",
            r#"{"key":"C","scale":"MINOR","ch":1,"ins":1,"groove":"acid","bars":4,"dry_run":true}"#,
        );
        assert_eq!(b_dry.get("changed").unwrap().as_bool(), Some(true));
        assert_eq!(b_dry.get("dry_run").unwrap().as_bool(), Some(true));
    }
}
