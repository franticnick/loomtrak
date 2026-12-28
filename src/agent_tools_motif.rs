//! Motif development and melodic critique tools for `AgentSession`:
//! `develop_motif` and `critique_melody`.

use std::collections::{BTreeMap, BTreeSet};

use crate::agent_api::{parse_note_name, AgentSession};
use crate::agent_tools_gen_common::{
    apply_generated_notes, clamp_note_to_range, commit_pattern_edit, invert_note_in_range,
    notes_json, parse_channel_arg, parse_pattern_arg, parse_range_args, round2, GenNote,
    ROWS_PER_BAR,
};
use crate::json::Json;
use crate::model::{Module, Pattern, MAX_CHANNELS, NOTE_OFF};
use crate::music_theory::{
    parse_degree_text, pc_name, resolve_scale_from_args, transpose_note_diatonic, ScaleInfo,
};

#[derive(Clone, Copy)]
struct PhraseEvent {
    off: usize,
    len: usize,
    note: u8,
    ins: u8,
    vol: u8,
    fx: u8,
    param: u8,
}

fn extract_phrase(
    pat: &Pattern,
    channels: usize,
    ch: usize,
    start: usize,
    end: usize,
) -> Vec<PhraseEvent> {
    let mut out = Vec::new();
    let end = end.min(pat.rows);
    for r in start..end {
        let cell = pat.get(r, ch, channels);
        if !(1..=96).contains(&cell.note) {
            continue;
        }
        let mut len = end - r;
        for rr in (r + 1)..end {
            let c = pat.get(rr, ch, channels);
            if c.note == NOTE_OFF || (1..=96).contains(&c.note) {
                len = rr - r;
                break;
            }
        }
        out.push(PhraseEvent {
            off: r - start,
            len: len.max(1),
            note: cell.note,
            ins: cell.instrument,
            vol: if (0x10..=0x50).contains(&cell.volume) {
                cell.volume - 0x10
            } else {
                0
            },
            fx: cell.effect,
            param: cell.param,
        });
    }
    out
}

#[derive(Clone, Copy, Default)]
struct MotifOp {
    kind: &'static str,
    steps: i32,
    factor: f64,
    ornament: &'static str,
    trill_steps: usize,
}

fn parse_motif_op(v: &Json, maybe_str: Option<&str>) -> Result<MotifOp, String> {
    let (raw_kind, obj) = if let Some(s) = maybe_str {
        (s.to_string(), None)
    } else if let Some(s) = v.as_str() {
        (s.to_string(), None)
    } else {
        let obj = v
            .as_object()
            .ok_or("ops entries must be strings or objects with 'op'")?;
        let _ = obj;
        let k = v
            .get("op")
            .or_else(|| v.get("operation"))
            .and_then(Json::as_str)
            .ok_or("motif op object needs 'op'")?;
        (k.to_string(), Some(v))
    };
    let norm = raw_kind
        .trim()
        .to_ascii_lowercase()
        .replace(['-', ' '], "_");
    let (kind, ornament) = match norm.as_str() {
        "sequence" | "seq" => ("sequence", ""),
        "transpose" | "transpose_diatonic" | "diatonic_transpose" => ("transpose", ""),
        "invert" | "inversion" => ("invert", ""),
        "retrograde" | "retro" | "reverse" => ("retrograde", ""),
        "augment" | "augmentation" => ("augment", ""),
        "diminish" | "diminution" => ("diminish", ""),
        "ornament" | "ornament_passing" | "passing" => ("ornament", "passing"),
        "ornament_neighbor" | "neighbor" | "neighbour" => ("ornament", "neighbor"),
        "trill" | "ornament_trill" => ("ornament", "trill"),
        other => {
            return Err(format!(
                "unknown motif op '{other}' (use sequence, transpose, invert, retrograde, augment, diminish, ornament, neighbor or trill)"
            ))
        }
    };
    let steps = obj
        .and_then(|o| {
            o.get("steps")
                .or_else(|| o.get("degrees"))
                .or_else(|| o.get("semitones"))
        })
        .and_then(Json::as_i64)
        .or_else(|| {
            if maybe_str.is_none() {
                v.get("steps")
                    .or_else(|| v.get("degrees"))
                    .and_then(Json::as_i64)
            } else {
                None
            }
        })
        .unwrap_or(if kind == "sequence" { 1 } else { 0 }) as i32;
    let factor = obj
        .and_then(|o| o.get("factor"))
        .and_then(Json::as_f64)
        .unwrap_or_else(|| if kind == "augment" { 2.0 } else { 0.5 })
        .clamp(0.25, 4.0);
    let ornament = obj
        .and_then(|o| o.get("style").or_else(|| o.get("ornament")))
        .and_then(Json::as_str)
        .map(|s| match s.to_ascii_lowercase().as_str() {
            "passing" => "passing",
            "neighbor" | "neighbour" | "upper" => "neighbor",
            "trill" => "trill",
            _ => ornament,
        })
        .unwrap_or(ornament);
    let trill_steps = obj
        .and_then(|o| o.get("steps_count").or_else(|| o.get("trill_steps")))
        .and_then(Json::as_usize)
        .unwrap_or(4)
        .clamp(1, 16);
    Ok(MotifOp {
        kind,
        steps,
        factor,
        ornament,
        trill_steps,
    })
}

impl AgentSession {
    pub(crate) fn develop_motif(&mut self, args: &Json) -> Result<Json, String> {
        let src_pat = parse_pattern_arg(self, args)?;
        let scale = resolve_scale_from_args(&self.module, args)?;
        let channels = self.module.channels.min(MAX_CHANNELS);
        let pat_rows = self.module.patterns[src_pat].rows;
        let src_ch = parse_channel_arg(args, channels, "ch", 0)?;
        let src_start = if let Some(v) = args.get("row_start") {
            v.as_usize().ok_or("'row_start' must be non-negative")?
        } else if let Some(v) = args.get("bar") {
            v.as_usize().ok_or("'bar' must be non-negative")? * ROWS_PER_BAR
        } else {
            0
        };
        if src_start >= pat_rows {
            return Err(format!(
                "source row_start {src_start} outside pattern ({pat_rows} rows)"
            ));
        }
        let src_end = args
            .get("row_end")
            .and_then(Json::as_usize)
            .unwrap_or(pat_rows)
            .clamp(src_start + 1, pat_rows);
        let source = extract_phrase(
            &self.module.patterns[src_pat],
            channels,
            src_ch,
            src_start,
            src_end,
        );
        if source.is_empty() {
            return Err(format!(
                "no pitched notes on CH{:02} rows {src_start}..{src_end} to develop",
                src_ch + 1
            ));
        }
        let (low, high) =
            parse_range_args(args, &["range_low", "low"], &["range_high", "high"], 1, 96)?;
        let ops_raw: Vec<Json> = if let Some(arr) = args.get("ops").and_then(Json::as_array) {
            if arr.is_empty() {
                return Err("'ops' must not be empty".into());
            }
            arr.to_vec()
        } else if let Some(v) = args
            .get("op")
            .or_else(|| args.get("operation"))
            .or_else(|| args.get("mode"))
        {
            vec![v.clone()]
        } else {
            return Err("missing 'op' or 'ops' (sequence, transpose, invert, retrograde, augment, diminish, ornament, neighbor, trill)".into());
        };
        let mut ops = Vec::with_capacity(ops_raw.len());
        for item in &ops_raw {
            ops.push(parse_motif_op(item, None)?);
        }
        let target_pat = args
            .get("target_pattern")
            .and_then(Json::as_usize)
            .unwrap_or(src_pat);
        if target_pat >= self.module.patterns.len() {
            return Err(format!("target_pattern {target_pat} not found"));
        }
        let target_ch = parse_channel_arg(args, channels, "target_channel", src_ch)?;
        let target_row = if let Some(v) = args.get("target_row") {
            v.as_usize().ok_or("'target_row' must be non-negative")?
        } else if let Some(v) = args.get("target_bar") {
            v.as_usize().ok_or("'target_bar' must be non-negative")? * ROWS_PER_BAR
        } else {
            src_start
        };
        let target_rows_limit = self.module.patterns[target_pat].rows;
        if target_row >= target_rows_limit {
            return Err(format!(
                "target_row {target_row} outside pattern ({target_rows_limit} rows)"
            ));
        }
        let dry_run = args.get("dry_run").and_then(Json::as_bool).unwrap_or(false);
        let clear = args.get("clear").and_then(Json::as_bool).unwrap_or(true);
        let default_ornament = args
            .get("ornament")
            .and_then(Json::as_str)
            .map(|s| match s.to_ascii_lowercase().as_str() {
                "passing" => "passing",
                "neighbor" | "neighbour" => "neighbor",
                "trill" => "trill",
                _ => "",
            })
            .unwrap_or("");
        let axis_arg = args.get("axis").or_else(|| args.get("pivot"));
        let source_notes = source.len();
        let mut phrase_len = src_end - src_start;
        let mut events = source;
        let mut warnings: Vec<String> = Vec::new();
        let mut ops_applied: Vec<Json> = Vec::new();
        for mut spec in ops {
            if spec.kind == "ornament" && spec.ornament.is_empty() {
                spec.ornament = if default_ornament.is_empty() {
                    "passing"
                } else {
                    default_ornament
                };
            }
            let before_count = events.len();
            let before_len = phrase_len;
            match spec.kind {
                "sequence" | "transpose" => {
                    let steps = if spec.kind == "sequence" && spec.steps == 0 {
                        1
                    } else {
                        spec.steps
                    };
                    if steps == 0 {
                        warnings.push("transpose with 0 steps is a no-op".into());
                    }
                    for ev in &mut events {
                        if let Some(n) = transpose_note_diatonic(ev.note, steps, &scale, low, high)
                        {
                            ev.note = n;
                        }
                    }
                    phrase_len = before_len;
                }
                "invert" => {
                    let pivot = if let Some(v) = axis_arg {
                        if let Some(s) = v.as_str() {
                            if let Some(n) = parse_note_name(s) {
                                n
                            } else if let Ok((deg, acc)) = parse_degree_text(s) {
                                scale
                                    .note_for_degree(deg, 4)
                                    .map(|n| (n as i32 + acc).clamp(1, 96) as u8)?
                            } else {
                                return Err(format!("invalid inversion axis '{s}'"));
                            }
                        } else if let Some(n) = v.as_u64() {
                            if (1..=96).contains(&n) {
                                n as u8
                            } else {
                                return Err("axis byte must be 1..=96".into());
                            }
                        } else {
                            return Err("invalid inversion axis".into());
                        }
                    } else {
                        events
                            .iter()
                            .min_by_key(|e| e.off)
                            .map(|e| e.note)
                            .unwrap_or(49)
                    };
                    for ev in &mut events {
                        if let Some(n) = invert_note_in_range(ev.note, pivot, &scale, low, high) {
                            ev.note = n;
                        }
                    }
                }
                "retrograde" => {
                    let mut mapped: Vec<PhraseEvent> = events
                        .iter()
                        .map(|ev| {
                            let newoff = phrase_len.saturating_sub(ev.off + ev.len);
                            PhraseEvent { off: newoff, ..*ev }
                        })
                        .collect();
                    mapped.sort_by_key(|e| e.off);
                    events = mapped;
                }
                "augment" | "diminish" => {
                    let factor = spec.factor.clamp(0.25, 4.0);
                    let mut mapped: Vec<PhraseEvent> = Vec::with_capacity(events.len());
                    for ev in &events {
                        let off = ((ev.off as f64) * factor).round() as usize;
                        let len = (((ev.len as f64) * factor).round() as usize).max(1);
                        mapped.push(PhraseEvent { off, len, ..*ev });
                    }
                    mapped.sort_by_key(|e| e.off);
                    let mut dedup: Vec<PhraseEvent> = Vec::new();
                    for ev in mapped {
                        if let Some(last) = dedup.last_mut() {
                            if last.off == ev.off {
                                warnings.push(format!(
                                    "{}: note at row {} collapsed onto the previous note",
                                    spec.kind, ev.off
                                ));
                                *last = ev;
                                continue;
                            }
                        }
                        dedup.push(ev);
                    }
                    events = dedup;
                    phrase_len = (((phrase_len as f64) * factor).round() as usize).max(1);
                }
                "ornament" => {
                    events.sort_by_key(|e| e.off);
                    let existing: BTreeSet<usize> = events.iter().map(|e| e.off).collect();
                    let mut extra: Vec<PhraseEvent> = Vec::new();
                    match spec.ornament {
                        "passing" => {
                            for i in 0..events.len() {
                                let ev = events[i];
                                let next_note_opt = events.get(i + 1).map(|n| n.note);
                                let next_off =
                                    events.get(i + 1).map(|n| n.off).unwrap_or(phrase_len);
                                let span = next_off.saturating_sub(ev.off);
                                let gap_start = ev.off + ev.len;
                                let exercise = (span >= 2
                                    && next_note_opt
                                        .is_some_and(|nn| (nn as i32 - ev.note as i32).abs() >= 2))
                                .then_some(ev.off + span / 2)
                                .or_else(|| {
                                    (next_off > gap_start + 1).then_some((gap_start + next_off) / 2)
                                });
                                if let Some(mid) = exercise {
                                    if mid > ev.off && mid < next_off && !existing.contains(&mid) {
                                        let next_note = next_note_opt.unwrap_or(ev.note);
                                        // Try the scale tone between the two pitches; fall
                                        // back to the nearest scale tone to their midpoint.
                                        let between = if next_note > ev.note {
                                            neighbor_note(ev.note, true, &scale, low, high)
                                        } else {
                                            neighbor_note(ev.note, false, &scale, low, high)
                                        };
                                        let target = ((ev.note as i32 + next_note as i32) / 2)
                                            .clamp(low as i32, high as i32);
                                        let pnote = between
                                            .filter(|&n| {
                                                (n as i32 - target).abs()
                                                    <= (target - ev.note as i32).abs().max(2)
                                            })
                                            .or_else(|| {
                                                clamp_note_to_range(target, low, high, &scale)
                                            });
                                        if let Some(pnote) = pnote {
                                            // Shorten the main note to the passing tone and
                                            // sustain the passing tone into the next note.
                                            events[i].len = (mid - ev.off).max(1);
                                            extra.push(PhraseEvent {
                                                off: mid,
                                                len: (next_off - mid).max(1),
                                                note: pnote,
                                                ..ev
                                            });
                                        }
                                    }
                                }
                            }
                        }
                        "neighbor" => {
                            let mut adjusted = Vec::with_capacity(events.len() * 2);
                            for ev in &events {
                                let next_off = next_event_off(&events, ev.off, phrase_len);
                                let mut main = *ev;
                                if next_off.saturating_sub(ev.off) >= 2
                                    && !existing.contains(&(ev.off + 1))
                                {
                                    main.len = 1;
                                    if let Some(up) =
                                        neighbor_note(ev.note, true, &scale, low, high)
                                    {
                                        adjusted.push(main);
                                        adjusted.push(PhraseEvent {
                                            off: ev.off + 1,
                                            len: 1,
                                            note: up,
                                            ..*ev
                                        });
                                        continue;
                                    }
                                }
                                adjusted.push(main);
                            }
                            events = adjusted;
                            events.sort_by_key(|e| e.off);
                        }
                        "trill" => {
                            let mut adjusted = Vec::with_capacity(events.len() * 2);
                            for ev in &events {
                                let next_off = next_event_off(&events, ev.off, phrase_len);
                                let limit = next_off.min(phrase_len);
                                let mut main = *ev;
                                main.len = 1;
                                adjusted.push(main);
                                let upper = neighbor_note(ev.note, true, &scale, low, high);
                                let mut on_upper = true;
                                let mut added = 0usize;
                                for r in (ev.off + 1)..limit {
                                    if added >= spec.trill_steps {
                                        break;
                                    }
                                    if existing.contains(&r) || adjusted.iter().any(|e| e.off == r)
                                    {
                                        continue;
                                    }
                                    let note = if on_upper {
                                        upper.unwrap_or(ev.note)
                                    } else {
                                        ev.note
                                    };
                                    adjusted.push(PhraseEvent {
                                        off: r,
                                        len: 1,
                                        note,
                                        ..*ev
                                    });
                                    added += 1;
                                    on_upper = !on_upper;
                                }
                            }
                            events = adjusted;
                            events.sort_by_key(|e| e.off);
                        }
                        other => {
                            return Err(format!(
                                "unknown ornament '{other}' (use passing, neighbor or trill)"
                            ))
                        }
                    }
                    if !extra.is_empty() {
                        events.extend(extra);
                        events.sort_by_key(|e| e.off);
                        let mut dedup: Vec<PhraseEvent> = Vec::new();
                        for ev in events.drain(..) {
                            if dedup.last().is_some_and(|l| l.off == ev.off) {
                                continue;
                            }
                            dedup.push(ev);
                        }
                        events = dedup;
                    }
                }
                _ => unreachable!(),
            }
            ops_applied.push(Json::obj(vec![
                ("op", Json::str(spec.kind)),
                ("steps", Json::int(spec.steps as i64)),
                ("factor", Json::Number(round2(spec.factor))),
                ("ornament", Json::str(spec.ornament)),
                ("notes_before", Json::int(before_count as i64)),
                ("notes_after", Json::int(events.len() as i64)),
                ("phrase_rows", Json::int(phrase_len as i64)),
            ]));
        }
        // Clip to destination pattern and build GenNotes.
        let dest_end = (target_row + phrase_len).min(target_rows_limit);
        let clipped = target_row + phrase_len > target_rows_limit;
        if clipped {
            warnings.push(format!(
                "developed phrase ({} rows) exceeds pattern end; clipped to {} rows",
                phrase_len,
                target_rows_limit.saturating_sub(target_row)
            ));
        }
        let mut gen_notes: Vec<GenNote> = Vec::new();
        for ev in &events {
            let row = target_row + ev.off;
            if row >= dest_end {
                continue;
            }
            let len = ev.len.min(dest_end - row).max(1);
            gen_notes.push(GenNote {
                row,
                len,
                note: ev.note,
                ins: ev.ins,
                vol: ev.vol.min(64),
                fx: ev.fx,
                param: ev.param,
            });
        }
        gen_notes.sort_by_key(|n| n.row);
        let before = self.module.patterns[target_pat].clone();
        let mut pat = before.clone();
        let (written, offs) = apply_generated_notes(
            &mut pat, target_ch, channels, target_row, dest_end, &gen_notes, clear,
        );
        let changed =
            commit_pattern_edit(self, target_pat, before, pat, dry_run, "AI: develop motif");
        Ok(Json::obj(vec![
            ("source_pattern", Json::int(src_pat as i64)),
            ("source_ch", Json::int(src_ch as i64)),
            ("source_row_start", Json::int(src_start as i64)),
            ("source_row_end", Json::int(src_end as i64)),
            ("target_pattern", Json::int(target_pat as i64)),
            ("target_ch", Json::int(target_ch as i64)),
            ("target_row", Json::int(target_row as i64)),
            (
                "target_rows",
                Json::int((dest_end.saturating_sub(target_row)) as i64),
            ),
            ("key", Json::str(pc_name(scale.root))),
            ("scale", Json::str(&scale.name)),
            ("ops", Json::Array(ops_applied)),
            ("source_notes", Json::int(source_notes as i64)),
            ("written", Json::int(written as i64)),
            ("note_offs_added", Json::int(offs as i64)),
            ("notes", notes_json(&gen_notes, target_row, Some(&scale))),
            ("changed", Json::Bool(changed)),
            ("dry_run", Json::Bool(dry_run)),
            (
                "warnings",
                Json::Array(warnings.into_iter().map(Json::str).collect()),
            ),
        ]))
    }
}

fn next_event_off(events: &[PhraseEvent], off: usize, phrase_len: usize) -> usize {
    events
        .iter()
        .filter(|e| e.off > off)
        .map(|e| e.off)
        .min()
        .unwrap_or(phrase_len)
}

fn neighbor_note(note: u8, upper: bool, scale: &ScaleInfo, low: u8, high: u8) -> Option<u8> {
    transpose_note_diatonic(note, if upper { 1 } else { -1 }, scale, low, high)
}

#[derive(Clone, Copy)]
struct CritNote {
    row: usize,
    note: u8,
}

pub(crate) fn critique_channel_pattern(
    module: &Module,
    pat_idx: usize,
    ch: usize,
    row_start: usize,
    row_end: usize,
) -> Result<Json, String> {
    let channels = module.channels.min(MAX_CHANNELS);
    let pat = module
        .pattern_at(pat_idx)
        .ok_or_else(|| format!("pattern {pat_idx} not found"))?;
    let rows = pat.rows;
    let row_start = row_start.min(rows);
    let row_end = row_end.clamp(row_start, rows);
    if row_start >= row_end {
        return Err("empty row range".into());
    }
    let scale = ScaleInfo {
        root: module.scale_root_pc(),
        idx: module.scale_idx(),
        name: module.scale_name(),
        intervals: module.scale_intervals_at(module.scale_idx()),
        mask: module.scale_mask(),
        custom: module.is_custom_scale(module.scale_idx()),
    };
    let mut notes: Vec<CritNote> = Vec::new();
    for r in row_start..row_end {
        let cell = pat.get(r, ch, channels);
        if (1..=96).contains(&cell.note) {
            notes.push(CritNote {
                row: r,
                note: cell.note,
            });
        }
    }
    if notes.is_empty() {
        return Err(format!(
            "CH{:02} has no pitched notes in rows {row_start}..{row_end}",
            ch + 1
        ));
    }
    let mut intervals: Vec<i32> = Vec::new();
    let mut same_prev = 0usize;
    let mut sign_changes = 0usize;
    let mut last_sign = 0i32;
    for pair in notes.windows(2) {
        let d = pair[1].note as i32 - pair[0].note as i32;
        intervals.push(d);
        if d == 0 {
            same_prev += 1;
        }
        let sign = d.signum();
        if sign != 0 {
            if last_sign != 0 && sign != last_sign {
                sign_changes += 1;
            }
            last_sign = sign;
        }
    }
    let abs_intervals: Vec<i32> = intervals.iter().map(|d| d.abs()).collect();
    let interval_count = abs_intervals.len();
    let avg_interval = if interval_count > 0 {
        abs_intervals.iter().sum::<i32>() as f64 / interval_count as f64
    } else {
        0.0
    };
    let max_leap = abs_intervals.iter().copied().max().unwrap_or(0);
    let leap_count = abs_intervals.iter().filter(|&&d| d > 2).count();
    let wide_leap_count = abs_intervals.iter().filter(|&&d| d >= 5).count();
    let stepwise_pct = if interval_count > 0 {
        abs_intervals.iter().filter(|&&d| d > 0 && d <= 2).count() as f64 / interval_count as f64
            * 100.0
    } else {
        0.0
    };
    let leap_pct = if interval_count > 0 {
        leap_count as f64 / interval_count as f64 * 100.0
    } else {
        0.0
    };
    let first = notes[0].note;
    let last = notes.last().unwrap().note;
    let max_note = notes.iter().map(|n| n.note).max().unwrap_or(first);
    let min_note = notes.iter().map(|n| n.note).min().unwrap_or(first);
    let max_i = notes.iter().position(|n| n.note == max_note).unwrap_or(0);
    let min_i = notes.iter().position(|n| n.note == min_note).unwrap_or(0);
    let range_semi = max_note as i32 - min_note as i32;
    let net = last as i32 - first as i32;
    let contour = if notes.len() <= 1 || range_semi <= 2 {
        "flat"
    } else if max_i > 0 && max_i + 1 < notes.len() && last < max_note && first < max_note {
        "arch"
    } else if min_i > 0 && min_i + 1 < notes.len() && last > min_note && first > min_note {
        "arch_down"
    } else if net > 0 && min_i <= 1 {
        "ascending"
    } else if net < 0 && max_i <= 1 {
        "descending"
    } else if sign_changes >= 2 {
        "wave"
    } else if net > 0 {
        "ascending"
    } else if net < 0 {
        "descending"
    } else {
        "mixed"
    };
    let scale_check = |n: u8| crate::model::note_in_scale_mask(n, scale.root, scale.mask);
    let out_of_scale: Vec<Json> = notes
        .iter()
        .filter(|n| !scale_check(n.note))
        .map(|n| {
            Json::obj(vec![
                ("row", Json::int(n.row as i64)),
                ("note", Json::str(crate::model::note_to_string(n.note))),
            ])
        })
        .collect();
    let in_scale = notes.len().saturating_sub(out_of_scale.len());
    let scale_fit_pct = in_scale as f64 / notes.len() as f64 * 100.0;

    // Phrase segmentation: gaps > half a bar (8 rows) start a new phrase.
    let mut phrases: Vec<Vec<CritNote>> = Vec::new();
    for n in &notes {
        if phrases
            .last()
            .is_some_and(|p| n.row.saturating_sub(p.last().unwrap().row) <= 8)
        {
            phrases.last_mut().unwrap().push(*n);
        } else {
            phrases.push(vec![*n]);
        }
    }
    let phrase_lengths: Vec<Json> = phrases
        .iter()
        .map(|p| {
            let start = p.first().unwrap().row;
            let end = p.last().unwrap().row;
            Json::obj(vec![
                ("notes", Json::int(p.len() as i64)),
                ("start_row", Json::int(start as i64)),
                ("end_row", Json::int(end as i64)),
                ("rows", Json::int((end.saturating_sub(start) + 1) as i64)),
            ])
        })
        .collect();
    let bars_in_range = ((row_end - row_start) as f64 / ROWS_PER_BAR as f64).max(1.0);
    let rock_density = notes.len() as f64 / bars_in_range;
    let offbeat_pct =
        notes.iter().filter(|n| n.row % 4 != 0).count() as f64 / notes.len() as f64 * 100.0;
    let repetition_pct = if notes.len() > 1 {
        same_prev as f64 / (notes.len() - 1) as f64 * 100.0
    } else {
        0.0
    };
    // Repeated interval signature (motif repetition) on 4-note windows.
    let mut motif_repeats = 0usize;
    let mut window_counts: BTreeMap<Vec<i32>, usize> = BTreeMap::new();
    if intervals.len() >= 3 {
        for w in intervals.windows(3) {
            *window_counts.entry(w.to_vec()).or_insert(0) += 1;
        }
        motif_repeats = window_counts
            .values()
            .filter(|&&c| c > 1)
            .map(|c| c - 1)
            .sum();
    }

    // Tension / resolution against other channels sounding on beat rows.
    let mut harmony_rows = 0usize;
    let mut tension_rows = 0usize;
    let mut resolved = 0usize;
    for (i, n) in notes.iter().enumerate() {
        if n.row % 4 != 0 {
            continue;
        }
        let mut other_pcs: Vec<u8> = Vec::new();
        for oc in 0..channels {
            if oc == ch {
                continue;
            }
            let cell = pat.get(n.row, oc, channels);
            if (1..=96).contains(&cell.note) {
                other_pcs.push((cell.note - 1) % 12);
            }
        }
        if other_pcs.is_empty() {
            continue;
        }
        harmony_rows += 1;
        let pcn = (n.note - 1) % 12;
        let tension = other_pcs.iter().any(|&opc| {
            let d = ((pcn as i32 - opc as i32).rem_euclid(12)) as u8;
            let m = d.min(12 - d);
            matches!(m, 1 | 2 | 6)
        });
        if tension {
            tension_rows += 1;
            // Resolves if the next melody note moves by a scale step (1..=2 semitones).
            if let Some(next) = notes.get(i + 1) {
                let step = (next.note as i32 - n.note as i32).abs();
                if (1..=2).contains(&step) {
                    resolved += 1;
                }
            }
        }
    }
    let tension_pct = if harmony_rows > 0 {
        tension_rows as f64 / harmony_rows as f64 * 100.0
    } else {
        0.0
    };
    let resolution_pct = if tension_rows > 0 {
        resolved as f64 / tension_rows as f64 * 100.0
    } else {
        0.0
    };

    let mut suggested: Vec<String> = Vec::new();
    if !out_of_scale.is_empty() {
        suggested.push(format!(
            "Snap {} out-of-scale note(s) (first at row {}) using write_track/transform_pattern with quantize_to_scale:true or rewrite them into {} {}.",
            out_of_scale.len(),
            notes.iter().find(|n| !scale_check(n.note)).map(|n| n.row).unwrap_or(0),
            pc_name(scale.root),
            scale.name
        ));
    }
    if interval_count >= 3 && stepwise_pct < 45.0 {
        suggested.push(format!(
            "Contour is leap-heavy ({:.0}% stepwise, largest leap {} semitones): connect chord tones with passing/neighbor notes or use develop_motif op:'ornament', ornament:'passing'.",
            stepwise_pct, max_leap
        ));
    }
    if repetition_pct > 35.0 {
        suggested.push(format!(
            "Pitch repetition is {:.0}%: vary repeated notes with develop_motif sequence/inversion or generate_melody variation:'mixed'.",
            repetition_pct
        ));
    }
    if phrases.len() == 1 && notes.len() > 8 {
        suggested.push(
            "Only one phrase: add a rest boundary after 2 bars or answer with call_response/motif development."
                .into(),
        );
    }
    if rock_density > 8.0 {
        suggested.push(format!(
            "Rhythm is dense ({:.1} notes/bar): add rests, use a larger grid_rows, or reduce density.",
            rock_density
        ));
    }
    if harmony_rows > 0 && tension_pct > 40.0 {
        suggested.push(format!(
            "High harmonic tension ({:.0}% of beat notes), {:.0}% resolved stepwise: target chord tones on strong beats and approach color tones by step.",
            tension_pct, resolution_pct
        ));
    }
    if suggested.is_empty() {
        suggested.push(
            "Phrase reads clearly: keep the contour and try a sequence or call-response answer in the next phrase."
                .into(),
        );
    }
    let mut largest_leap_json = Json::Null;
    if interval_count > 0 {
        if let Some((idx, _)) = abs_intervals.iter().enumerate().max_by_key(|(_, &d)| d) {
            if max_leap > 0 {
                let from = notes[idx];
                let to = notes[idx + 1];
                largest_leap_json = Json::obj(vec![
                    ("semitones", Json::int(intervals[idx] as i64)),
                    ("from_row", Json::int(from.row as i64)),
                    ("to_row", Json::int(to.row as i64)),
                    ("from", Json::str(crate::model::note_to_string(from.note))),
                    ("to", Json::str(crate::model::note_to_string(to.note))),
                ]);
            }
        }
    }
    Ok(Json::obj(vec![
        ("pattern", Json::int(pat_idx as i64)),
        ("ch", Json::int(ch as i64)),
        ("row_start", Json::int(row_start as i64)),
        ("row_end", Json::int(row_end as i64)),
        ("key", Json::str(pc_name(scale.root))),
        ("scale", Json::str(&scale.name)),
        ("note_count", Json::int(notes.len() as i64)),
        ("unique_notes", Json::int(notes.iter().map(|n| n.note).collect::<BTreeSet<_>>().len() as i64)),
        ("contour", Json::str(contour)),
        ("interval_stats", Json::obj(vec![
            ("average_semitones", Json::Number(round2(avg_interval))),
            ("max_leap_semitones", Json::int(max_leap as i64)),
            ("largest_leap", largest_leap_json),
            ("leap_count", Json::int(leap_count as i64)),
            ("wide_leap_count", Json::int(wide_leap_count as i64)),
            ("stepwise_pct", Json::Number(round2(stepwise_pct))),
            ("leap_pct", Json::Number(round2(leap_pct))),
            ("interval_direction_changes", Json::int(sign_changes as i64)),
        ])),
        ("scale_fit_pct", Json::Number(round2(scale_fit_pct))),
        ("out_of_scale", Json::Array(out_of_scale)),
        ("repetition_pct", Json::Number(round2(repetition_pct))),
        ("motif_repeats", Json::int(motif_repeats as i64)),
        ("phrase_count", Json::int(phrases.len() as i64)),
        ("phrase_lengths", Json::Array(phrase_lengths)),
        ("rhythmic_density_per_bar", Json::Number(round2(rock_density))),
        ("offbeat_pct", Json::Number(round2(offbeat_pct))),
        ("tension_pct", Json::Number(round2(tension_pct))),
        ("resolution_pct", Json::Number(round2(resolution_pct))),
        ("harmony_rows", Json::int(harmony_rows as i64)),
        ("suggested_edits", Json::Array(suggested.into_iter().map(Json::str).collect())),
        (
            "note",
            Json::str("Read-only melodic critique; use transform_pattern/develop_motif/write_track to apply the suggested edits."),
        ),
    ]))
}

impl AgentSession {
    pub(crate) fn critique_melody(&self, args: &Json) -> Result<Json, String> {
        let pat_idx = parse_pattern_arg(self, args)?;
        let channels = self.module.channels.min(MAX_CHANNELS);
        let pat_rows = self.module.patterns[pat_idx].rows;
        let row_start = args
            .get("row_start")
            .and_then(Json::as_usize)
            .unwrap_or(0)
            .min(pat_rows);
        let row_end = args
            .get("row_end")
            .and_then(Json::as_usize)
            .unwrap_or(pat_rows)
            .clamp(row_start, pat_rows);
        let ch = match args.get("ch").or_else(|| args.get("channel")) {
            Some(v) => {
                let c = v.as_usize().ok_or("'ch' must be a 0-based channel index")?;
                if c >= channels {
                    return Err(format!(
                        "channel {c} out of range (song has {channels} channels)"
                    ));
                }
                c
            }
            None => {
                // Pick the channel with the most pitched notes in range.
                let pat = self
                    .module
                    .pattern_at(pat_idx)
                    .ok_or_else(|| format!("pattern {pat_idx} not found"))?;
                let mut best = (0usize, 0usize);
                for c in 0..channels {
                    let count = (row_start..row_end)
                        .filter(|&r| (1..=96).contains(&pat.get(r, c, channels).note))
                        .count();
                    if count > best.1 {
                        best = (c, count);
                    }
                }
                if best.1 == 0 {
                    return Err(format!(
                        "pattern {pat_idx} has no pitched notes in rows {row_start}..{row_end}"
                    ));
                }
                best.0
            }
        };
        critique_channel_pattern(&self.module, pat_idx, ch, row_start, row_end)
    }
}

#[cfg(test)]
mod tests {
    use crate::agent_api::AgentSession;
    use crate::agent_tools_gen_common::test_support::call;

    #[test]
    fn develop_motif_and_critique_melody_work_end_to_end() {
        let mut s = AgentSession::from_new_song(16);
        call(
            &mut s,
            "generate_melody",
            r#"{"bars":4,"key":"C","scale":"MAJOR","ch":4,"ins":2,"seed":3,"density":0.8,"grid_rows":2,"motif":[1,3,5,3],"phrase_bars":1,"variation":"repeat"}"#,
        );
        let depth = s.undo_depth();
        let dev = call(
            &mut s,
            "develop_motif",
            r#"{"key":"C","scale":"MAJOR","ch":4,"row_start":0,"row_end":16,"ops":[{"op":"sequence","steps":2},{"op":"ornament","ornament":"passing"}],"target_ch":5,"target_row":0,"dry_run":false}"#,
        );
        assert_eq!(dev.get("changed").unwrap().as_bool(), Some(true));
        let source_notes = dev.get("source_notes").unwrap().as_i64().unwrap();
        assert!(source_notes >= 4, "source notes: {source_notes}");
        assert_eq!(dev.get("ops").unwrap().as_array().unwrap().len(), 2);
        assert_eq!(s.undo_depth(), depth + 1);
        let pat = &s.module.patterns[0];
        let count_ch5 = (0..16)
            .filter(|&r| {
                let n = pat.get(r, 5, s.module.channels).note;
                (1..=96).contains(&n)
            })
            .count();
        assert!(count_ch5 >= source_notes as usize);

        // Retrograde / invert / augment / diminish also work in place.
        let rt = call(
            &mut s,
            "develop_motif",
            r#"{"key":"C","scale":"MAJOR","ch":4,"row_start":0,"row_end":16,"op":"retrograde","target_ch":6,"dry_run":false}"#,
        );
        assert!(
            rt.get("written").unwrap().as_i64().unwrap() >= source_notes,
            "retrograde wrote fewer notes"
        );
        let inv = call(
            &mut s,
            "develop_motif",
            r#"{"key":"C","scale":"MAJOR","ch":4,"row_start":0,"row_end":16,"op":"invert","axis":"3","target_ch":7,"dry_run":false}"#,
        );
        assert!(inv.get("written").unwrap().as_i64().unwrap() >= source_notes);
        let dry = call(
            &mut s,
            "develop_motif",
            r#"{"key":"C","scale":"MAJOR","ch":4,"row_start":0,"row_end":16,"op":"augment","factor":2,"target_ch":8,"dry_run":true}"#,
        );
        assert_eq!(dry.get("changed").unwrap().as_bool(), Some(true));
        assert_eq!(dry.get("dry_run").unwrap().as_bool(), Some(true));

        // critique_melody reports the requested metrics and suggested edits.
        let crit = call(
            &mut s,
            "critique_melody",
            r#"{"key":"C","scale":"MAJOR","ch":4}"#,
        );
        // critique_melody is read-only; note it uses the song scale, so just
        // verify the shape and concrete fields.
        for key in [
            "contour",
            "interval_stats",
            "scale_fit_pct",
            "repetition_pct",
            "phrase_count",
            "phrase_lengths",
            "rhythmic_density_per_bar",
            "offbeat_pct",
            "tension_pct",
            "resolution_pct",
            "suggested_edits",
        ] {
            assert!(crit.get(key).is_some(), "critique_melody missing {key}");
        }
        assert!(!crit
            .get("suggested_edits")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(crit
            .get("interval_stats")
            .unwrap()
            .get("stepwise_pct")
            .is_some());
    }
}
