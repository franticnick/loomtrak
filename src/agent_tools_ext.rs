//! Extended music-semantic MCP tools for `AgentSession`:
//! - Envelopes & vibrato (`set_instrument_envelope`)
//! - Pattern cloning & bulk musical transforms (`clone_pattern`, `transform_pattern`)
//! - Sample editing & multisample mapping (`edit_sample`)
//! - Channel & instrument groups (`set_groups`)
//! - Master FX presets (`apply_master_fx_preset`)
//! - Per-channel WAV stem export (`export_stems`)
//! - Song mixer/limiter state (`set_mixer`; persisted in `.loomtrak` `MIXS`)

use std::path::PathBuf;

use crate::agent_api::{parse_instrument_slot, parse_note_name, AgentSession};
use crate::engine::Engine;
use crate::json::Json;
use crate::master_fx::master_fx_presets;
use crate::model::{
    note_in_scale_mask, snap_note_to_mask, transpose_note_in_scale_mask, ChannelGroup, Envelope,
    EnvelopeFlag, InstrumentGroup, LoopType, Sample, Vibrato, FX_ARPEGGIO, FX_EXTENDED,
    MAX_CHANNELS, MAX_INSTRUMENTS, MAX_PATTERNS, MAX_ROWS, NOTE_OFF,
};
use crate::music_theory::{
    invert_note_diatonic, parse_degree_json, parse_root_arg, resolve_scale_from_args,
    transpose_note_diatonic,
};
use crate::wav::WavStreamWriter;

impl AgentSession {
    pub(crate) fn set_instrument_envelope(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args.get("slot").and_then(parse_instrument_slot).ok_or(
            "missing/invalid 1-based 'slot' (decimal 1..=128 or UI hex like \"0D\" = slot 13)",
        )?;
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
        let pat_idx = match args.get("pattern") {
            Some(v) => v
                .as_usize()
                .ok_or("'pattern' must be a 0-based pattern index")?,
            None => self.module.pattern_for_order(0),
        };
        if pat_idx >= self.module.patterns.len() {
            return Err(format!("pattern {pat_idx} not found"));
        }
        self.transform_patterns(args, vec![pat_idx], false)
    }

    /// Apply one transform across several patterns as a single undo step.
    /// Targets come from `patterns` (array of 0-based indices) or default to
    /// every pattern when omitted.
    pub(crate) fn batch_transform(&mut self, args: &Json) -> Result<Json, String> {
        let targets: Vec<usize> = if let Some(v) = args.get("patterns") {
            let arr = v
                .as_array()
                .ok_or("'patterns' must be an array of 0-based pattern indices")?;
            let mut out = Vec::new();
            for item in arr {
                let p = item
                    .as_usize()
                    .ok_or("'patterns' must be an array of 0-based pattern indices")?;
                if p >= self.module.patterns.len() {
                    return Err(format!("pattern {p} not found"));
                }
                if !out.contains(&p) {
                    out.push(p);
                }
            }
            if out.is_empty() {
                return Err("'patterns' must contain at least one pattern".into());
            }
            out
        } else if let Some(v) = args.get("pattern") {
            let p = v
                .as_usize()
                .ok_or("'pattern' must be a 0-based pattern index")?;
            if p >= self.module.patterns.len() {
                return Err(format!("pattern {p} not found"));
            }
            vec![p]
        } else {
            if self.module.patterns.is_empty() {
                return Err("song has no patterns".into());
            }
            (0..self.module.patterns.len()).collect()
        };
        self.transform_patterns(args, targets, true)
    }

    fn transform_patterns(
        &mut self,
        args: &Json,
        patterns: Vec<usize>,
        batch: bool,
    ) -> Result<Json, String> {
        let op_raw = args
            .get("op")
            .and_then(Json::as_str)
            .ok_or(
                "missing 'op' (transpose|transpose_diatonic|scale_velocity|humanize|groove|rotate|retrograde|invert|arpeggiate|legato|off_cleanup|quantize_to_scale|clear|euclidean|resize)",
            )?
            .trim()
            .to_ascii_lowercase()
            .replace('-', "_");
        let op = match op_raw.as_str() {
            "transpose_diatonic" | "diatonic_transpose" | "transpose_scale" => "transpose_diatonic",
            "retrograde" | "reverse" => "retrograde",
            "invert" | "inversion" => "invert",
            "arpeggiate" | "arpeggio" | "arp" => "arpeggiate",
            "legato" => "legato",
            "off_cleanup" | "cleanup_off" | "off_clean" | "clean_off" => "off_cleanup",
            "quantize" | "quantize_to_scale" | "snap_to_scale" | "snap_notes_to_scale" => {
                "quantize_to_scale"
            }
            other => other,
        }
        .to_string();
        if !matches!(
            op.as_str(),
            "transpose"
                | "transpose_diatonic"
                | "scale_velocity"
                | "humanize"
                | "groove"
                | "rotate"
                | "retrograde"
                | "invert"
                | "arpeggiate"
                | "legato"
                | "off_cleanup"
                | "quantize_to_scale"
                | "clear"
                | "euclidean"
                | "resize"
        ) {
            return Err(format!(
                "unknown transform op '{op_raw}' (use transpose|transpose_diatonic|scale_velocity|humanize|groove|rotate|retrograde|invert|arpeggiate|legato|off_cleanup|quantize_to_scale|clear|euclidean|resize)"
            ));
        }
        let ch_arg = match args.get("ch") {
            Some(v) => Some(v.as_usize().ok_or("'ch' must be a 0-based channel index")?),
            None => None,
        };
        let chs_arg = match args.get("channels") {
            Some(v) => Some(
                v.as_array()
                    .ok_or("'channels' must be an array of 0-based channel indices")?,
            ),
            None => None,
        };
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
        let ch_count = self.module.channels;
        let ch_range: Vec<usize> = match ch_selection.as_ref() {
            Some(list) => list.clone(),
            None => (0..ch_count).collect(),
        };
        let transform_scale = resolve_scale_from_args(&self.module, args)?;
        let song_root = transform_scale.root;
        let song_mask = transform_scale.mask;
        let song_snaps = if transform_scale.idx == self.module.scale_idx()
            && transform_scale.root == self.module.scale_root_pc()
        {
            self.module.scale_snaps()
        } else if args.get("scale").is_none()
            && args.get("scale_name").is_none()
            && args.get("scale_index").is_none()
        {
            self.module.scale_snaps()
        } else {
            true
        };
        // Pivot for diatonic inversion: explicit 'axis'/'pivot' or the first
        // pitched note encountered in the selected range.
        let invert_pivot = if matches!(op.as_str(), "invert") {
            if let Some(v) = args.get("axis").or_else(|| args.get("pivot")) {
                if let Ok((deg, acc)) = parse_degree_json(v) {
                    Some(
                        crate::music_theory::note_from_degree(
                            transform_scale.root,
                            &transform_scale.intervals,
                            deg,
                            args.get("octave").and_then(Json::as_i64).unwrap_or(4) as i32,
                        )?
                        .saturating_add_signed(acc as i8)
                        .clamp(1, 96),
                    )
                } else if let Some(s) = v.as_str() {
                    parse_root_arg(s)
                        .map(|pc| 49 + pc)
                        .or_else(|| parse_note_name(s))
                        .and_then(|n| (1..=96).contains(&n).then_some(n))
                        .ok_or_else(|| format!("invalid inversion axis '{s}'"))?
                        .into()
                } else {
                    return Err("'axis' must be a note name, note byte, or scale degree".into());
                }
            } else {
                let mut found = None;
                'find_pivot: for pat_idx in &patterns {
                    let pat = &self.module.patterns[*pat_idx];
                    for r in 0..pat.rows {
                        for &ch in &ch_range {
                            let cell = pat.get(r, ch, ch_count);
                            if (1..=96).contains(&cell.note) {
                                found = Some(cell.note);
                                break 'find_pivot;
                            }
                        }
                    }
                }
                found.or_else(|| transform_scale.note_for_degree(1, 4).ok())
            }
        } else {
            None
        };
        let arp_param = if matches!(op.as_str(), "arpeggiate") {
            let intervals: Vec<u8> = if let Some(arr) =
                args.get("intervals").and_then(Json::as_array)
            {
                arr.iter()
                    .map(|v| v.as_u64().unwrap_or(0).min(15) as u8)
                    .collect()
            } else {
                match args
                    .get("chord")
                    .or_else(|| args.get("quality"))
                    .and_then(Json::as_str)
                    .unwrap_or("minor")
                    .trim()
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "major" | "maj" | "triad" => vec![0, 4, 7],
                    "minor" | "min" | "m" => vec![0, 3, 7],
                    "sus2" => vec![0, 2, 7],
                    "sus4" | "sus" => vec![0, 5, 7],
                    "dim" | "diminished" => vec![0, 3, 6],
                    "aug" | "augmented" => vec![0, 4, 8],
                    "maj7" => vec![0, 4, 7, 11],
                    "min7" | "m7" => vec![0, 3, 7, 10],
                    "dom7" | "7" => vec![0, 4, 7, 10],
                    other => {
                        return Err(format!(
                            "unknown arpeggio chord '{other}' (use major, minor, sus2, sus4, dim, aug, maj7, min7, dom7 or intervals)"
                        ))
                    }
                }
            };
            if intervals.len() < 3 {
                return Err("arpeggiate needs at least 3 chord intervals (root, x, y)".into());
            }
            let x = intervals[1].min(15);
            let y = intervals[2].min(15);
            Some((x << 4) | y)
        } else {
            None
        };
        let transform_low = args
            .get("low")
            .or_else(|| args.get("range_low"))
            .and_then(|v| {
                if let Some(n) = v.as_u64() {
                    (1..=96).contains(&n).then_some(n as u8)
                } else {
                    v.as_str().and_then(parse_note_name)
                }
            })
            .unwrap_or(1);
        let transform_high = args
            .get("high")
            .or_else(|| args.get("range_high"))
            .and_then(|v| {
                if let Some(n) = v.as_u64() {
                    (1..=96).contains(&n).then_some(n as u8)
                } else {
                    v.as_str().and_then(parse_note_name)
                }
            })
            .unwrap_or(96);
        if transform_high < transform_low {
            return Err("'high' must be >= 'low'".into());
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
        // Validate resize before undo.
        let resize_rows = if op == "resize" {
            Some(
                args.get("rows")
                    .and_then(Json::as_usize)
                    .ok_or("missing 'rows' for resize")?
                    .clamp(1, MAX_ROWS),
            )
        } else {
            None
        };

        self.push_undo(if batch {
            format!("AI: batch transform {op}")
        } else {
            format!("AI: transform {op}")
        });

        // Deterministic RNG shared across the whole call, so batch transforms
        // produce a continuous, repeatable humanize stream.
        let mut rng = args.get("seed").and_then(Json::as_u64).unwrap_or(42) as u32;
        let mut total_affected = 0usize;
        let mut total_delayed = 0usize;
        let mut total_timing_skipped = 0usize;
        let mut total_pan_applied = 0usize;
        let mut total_accented = 0usize;
        let mut total_ghosted = 0usize;
        let mut per_pattern = Vec::with_capacity(patterns.len());

        for pat_idx in patterns {
            let pat = &mut self.module.patterns[pat_idx];
            let pat_rows = pat.rows;
            let row_start = args
                .get("row_start")
                .and_then(Json::as_usize)
                .unwrap_or(0)
                .min(pat_rows);
            let row_end = args
                .get("row_end")
                .and_then(Json::as_usize)
                .unwrap_or(pat_rows)
                .min(pat_rows);
            let mut affected = 0usize;
            let mut delayed = 0usize;
            let mut timing_skipped = 0usize;
            let mut pan_applied = 0usize;
            let mut accented = 0usize;
            let mut ghosted = 0usize;

            match op.as_str() {
                "resize" => {
                    let new_rows = resize_rows.unwrap_or(pat_rows);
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
                    // omitted, follow it just like the Pattern editor's transpose.
                    let scale_aware = args
                        .get("snap_to_scale")
                        .or_else(|| args.get("quantize_to_scale"))
                        .or_else(|| args.get("snap_notes_to_scale"))
                        .and_then(Json::as_bool)
                        .unwrap_or(song_snaps);
                    let by_scale_steps = scale_aware && semi % 12 != 0;
                    for r in row_start..row_end {
                        for &ch in &ch_range {
                            if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                                if (1..=96).contains(&cell.note) {
                                    let old = cell.note;
                                    let next = if by_scale_steps {
                                        transpose_note_in_scale_mask(
                                            old, semi, song_root, song_mask,
                                        )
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
                "quantize_to_scale" => {
                    for r in row_start..row_end {
                        for &ch in &ch_range {
                            if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                                if (1..=96).contains(&cell.note) {
                                    let snapped = snap_note_to_mask(
                                        cell.note,
                                        transform_scale.root,
                                        transform_scale.mask,
                                    );
                                    if snapped != cell.note {
                                        cell.clear_sid_automation();
                                        cell.note = snapped;
                                        affected += 1;
                                    }
                                }
                            }
                        }
                    }
                }
                "transpose_diatonic" => {
                    let steps = args
                        .get("steps")
                        .or_else(|| args.get("degrees"))
                        .or_else(|| args.get("scale_steps"))
                        .and_then(Json::as_i64)
                        .unwrap_or(1) as i32;
                    for r in row_start..row_end {
                        for &ch in &ch_range {
                            if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                                if (1..=96).contains(&cell.note) {
                                    let old = cell.note;
                                    let base = if note_in_scale_mask(
                                        old,
                                        transform_scale.root,
                                        transform_scale.mask,
                                    ) {
                                        old
                                    } else {
                                        snap_note_to_mask(
                                            old,
                                            transform_scale.root,
                                            transform_scale.mask,
                                        )
                                    };
                                    let next = transpose_note_diatonic(
                                        base,
                                        steps,
                                        &transform_scale,
                                        transform_low,
                                        transform_high,
                                    );
                                    if let Some(n) = next {
                                        if n != old {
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
                "invert" => {
                    let pivot = invert_pivot.unwrap_or(49);
                    let explicit_axis = args.get("axis").is_some() || args.get("pivot").is_some();
                    let _ = explicit_axis;
                    for r in row_start..row_end {
                        for &ch in &ch_range {
                            if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                                if (1..=96).contains(&cell.note) {
                                    let old = cell.note;
                                    let base = if note_in_scale_mask(
                                        old,
                                        transform_scale.root,
                                        transform_scale.mask,
                                    ) {
                                        old
                                    } else {
                                        snap_note_to_mask(
                                            old,
                                            transform_scale.root,
                                            transform_scale.mask,
                                        )
                                    };
                                    let next = invert_note_diatonic(
                                        base,
                                        pivot,
                                        &transform_scale,
                                        transform_low,
                                        transform_high,
                                    );
                                    if let Some(n) = next {
                                        if n != old {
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
                "retrograde" => {
                    let len = row_end.saturating_sub(row_start);
                    if len > 1 {
                        for &ch in &ch_range {
                            let col: Vec<_> = (row_start..row_end)
                                .map(|r| pat.get(r, ch, ch_count))
                                .collect();
                            for (i, r) in (row_start..row_end).enumerate() {
                                let src_i = len - 1 - i;
                                if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                                    let src = col[src_i];
                                    if *cell != src {
                                        *cell = src;
                                        affected += 1;
                                    }
                                }
                            }
                        }
                    }
                }
                "arpeggiate" => {
                    let param = arp_param.unwrap_or(0x37);
                    let force = args.get("force").and_then(Json::as_bool).unwrap_or(true);
                    for r in row_start..row_end {
                        for &ch in &ch_range {
                            if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                                if !(1..=96).contains(&cell.note) {
                                    continue;
                                }
                                if !force && !(cell.effect == 0 && cell.param == 0) {
                                    continue;
                                }
                                if cell.effect != FX_ARPEGGIO || cell.param != param {
                                    cell.effect = FX_ARPEGGIO;
                                    cell.param = param;
                                    affected += 1;
                                }
                            }
                        }
                    }
                }
                "legato" => {
                    for &ch in &ch_range {
                        let mut seen_note = false;
                        for r in row_start..row_end {
                            let is_off = pat.get(r, ch, ch_count).note == NOTE_OFF;
                            if is_off {
                                if seen_note {
                                    let has_later_note = (r + 1..row_end).any(|rr| {
                                        (1..=96).contains(&pat.get(rr, ch, ch_count).note)
                                    });
                                    if has_later_note {
                                        if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                                            cell.note = 0;
                                            affected += 1;
                                        }
                                    }
                                }
                            } else if (1..=96).contains(&pat.get(r, ch, ch_count).note) {
                                seen_note = true;
                            }
                        }
                    }
                }
                "off_cleanup" => {
                    for &ch in &ch_range {
                        let mut last_was_off = false;
                        let mut seen_note = false;
                        for r in row_start..row_end {
                            let note = pat.get(r, ch, ch_count).note;
                            if note == NOTE_OFF {
                                let leading = !seen_note
                                    && args
                                        .get("drop_leading")
                                        .and_then(Json::as_bool)
                                        .unwrap_or(false);
                                if last_was_off || leading {
                                    if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                                        cell.note = 0;
                                        affected += 1;
                                    }
                                } else {
                                    last_was_off = true;
                                }
                            } else if (1..=96).contains(&note) {
                                last_was_off = false;
                                seen_note = true;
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
                    let timing = args
                        .get("timing")
                        .and_then(Json::as_u64)
                        .unwrap_or(0)
                        .min(15) as u32;
                    let pan_jitter = args
                        .get("pan_jitter")
                        .and_then(Json::as_u64)
                        .unwrap_or(0)
                        .min(64) as i32;
                    for r in row_start..row_end {
                        for &ch in &ch_range {
                            if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                                if (1..=96).contains(&cell.note) {
                                    rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                                    let jitter = ((rng >> 16) % (amt * 2 + 1)) as i32 - amt as i32;
                                    let base = if cell.volume >= 0x10 && cell.volume <= 0x50 {
                                        (cell.volume - 0x10) as i32
                                    } else {
                                        56
                                    };
                                    cell.volume = 0x10 + (base + jitter).clamp(1, 64) as u8;
                                    affected += 1;
                                    if timing > 0 {
                                        rng =
                                            rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                                        let delay = (rng >> 16) % (timing + 1);
                                        if delay > 0 {
                                            match apply_note_delay(cell, delay as u8) {
                                                Some(true) => delayed += 1,
                                                Some(false) => {}
                                                None => timing_skipped += 1,
                                            }
                                        }
                                    }
                                    if pan_jitter > 0 {
                                        rng =
                                            rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                                        let span = (pan_jitter * 2 + 1) as u32;
                                        let off = ((rng >> 16) % span) as i32 - pan_jitter;
                                        let pan = (128 + off).clamp(0, 255) as u8;
                                        if cell.effect == 0 || cell.effect == 0x08 {
                                            cell.effect = 0x08;
                                            cell.param = pan;
                                            pan_applied += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                "groove" => {
                    let swing = args
                        .get("swing_ticks")
                        .and_then(Json::as_u64)
                        .unwrap_or(0)
                        .min(15) as u8;
                    let accent_every = args
                        .get("accent_every")
                        .and_then(Json::as_u64)
                        .unwrap_or(4)
                        .min(64) as usize;
                    let accent_offset = args
                        .get("accent_offset")
                        .and_then(Json::as_u64)
                        .unwrap_or(0) as usize;
                    let accent_delta = args
                        .get("accent")
                        .and_then(Json::as_i64)
                        .unwrap_or(8)
                        .clamp(-32, 32) as i32;
                    let ghost_every = args
                        .get("ghost_every")
                        .and_then(Json::as_u64)
                        .unwrap_or(0)
                        .min(64) as usize;
                    let ghost_offset =
                        args.get("ghost_offset").and_then(Json::as_u64).unwrap_or(0) as usize;
                    let ghost_vel = args
                        .get("ghost_vel")
                        .and_then(Json::as_u64)
                        .unwrap_or(32)
                        .min(64) as u8;
                    for r in row_start..row_end {
                        let rel = r - row_start;
                        let is_offbeat = rel % 2 == 1;
                        let is_accent = accent_every > 0
                            && accent_delta != 0
                            && rel % accent_every == accent_offset % accent_every;
                        let is_ghost =
                            ghost_every > 0 && rel % ghost_every == ghost_offset % ghost_every;
                        for &ch in &ch_range {
                            if let Some(cell) = pat.get_mut(r, ch, ch_count) {
                                if !(1..=96).contains(&cell.note) {
                                    continue;
                                }
                                if is_accent {
                                    let base = if cell.volume >= 0x10 && cell.volume <= 0x50 {
                                        (cell.volume - 0x10) as i32
                                    } else {
                                        56
                                    };
                                    cell.volume = 0x10 + (base + accent_delta).clamp(1, 64) as u8;
                                    accented += 1;
                                }
                                if is_ghost {
                                    let base = if cell.volume >= 0x10 && cell.volume <= 0x50 {
                                        cell.volume - 0x10
                                    } else {
                                        56
                                    };
                                    cell.volume = 0x10 + base.min(ghost_vel);
                                    ghosted += 1;
                                }
                                if swing > 0 && is_offbeat {
                                    match apply_note_delay(cell, swing) {
                                        Some(true) => delayed += 1,
                                        Some(false) => {}
                                        None => timing_skipped += 1,
                                    }
                                }
                                if is_accent || is_ghost || (swing > 0 && is_offbeat) {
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
            total_affected += affected;
            total_delayed += delayed;
            total_timing_skipped += timing_skipped;
            total_pan_applied += pan_applied;
            total_accented += accented;
            total_ghosted += ghosted;
            per_pattern.push(Json::obj(vec![
                ("pattern", Json::int(pat_idx as i64)),
                ("rows", Json::int(self.module.patterns[pat_idx].rows as i64)),
                ("affected", Json::int(affected as i64)),
            ]));
        }
        self.module.modified = true;
        if batch {
            Ok(Json::obj(vec![
                ("op", Json::str(op)),
                ("pattern_count", Json::int(per_pattern.len() as i64)),
                ("affected", Json::int(total_affected as i64)),
                ("delayed", Json::int(total_delayed as i64)),
                ("timing_skipped", Json::int(total_timing_skipped as i64)),
                ("pan_applied", Json::int(total_pan_applied as i64)),
                ("accented", Json::int(total_accented as i64)),
                ("ghosted", Json::int(total_ghosted as i64)),
                ("patterns", Json::Array(per_pattern)),
            ]))
        } else {
            let p = &per_pattern[0];
            let pat_idx = p.get("pattern").and_then(Json::as_i64).unwrap_or(0);
            let rows = p.get("rows").and_then(Json::as_i64).unwrap_or(0);
            let affected = p.get("affected").and_then(Json::as_i64).unwrap_or(0);
            Ok(Json::obj(vec![
                ("pattern", Json::int(pat_idx)),
                ("op", Json::str(op)),
                ("rows", Json::int(rows)),
                ("affected", Json::int(affected)),
                ("delayed", Json::int(total_delayed as i64)),
                ("timing_skipped", Json::int(total_timing_skipped as i64)),
                ("pan_applied", Json::int(total_pan_applied as i64)),
                ("accented", Json::int(total_accented as i64)),
                ("ghosted", Json::int(total_ghosted as i64)),
            ]))
        }
    }

    pub(crate) fn edit_sample(&mut self, args: &Json) -> Result<Json, String> {
        let slot = args.get("slot").and_then(parse_instrument_slot).ok_or(
            "missing/invalid 1-based 'slot' (decimal 1..=128 or UI hex like \"0D\" = slot 13)",
        )?;
        let layer = args.get("layer").and_then(Json::as_usize).unwrap_or(0);
        if layer >= self.module.instruments[slot - 1].samples.len() {
            return Err(format!("instrument {slot} has no sample layer {layer}"));
        }
        // Parse and validate everything before pushing an undo snapshot so a
        // bad request never changes the module or undo stack.
        let loop_mode_opt = if let Some(lm) = args.get("loop_mode").and_then(Json::as_str) {
            Some(match lm.trim().to_ascii_lowercase().as_str() {
                "none" | "off" => LoopType::None,
                "forward" | "fwd" | "loop" => LoopType::Forward,
                "pingpong" | "bidi" | "ping-pong" => LoopType::PingPong,
                other => return Err(format!("invalid loop_mode '{other}'")),
            })
        } else {
            None
        };
        let stereo_width_opt = match args.get("stereo_width") {
            None => None,
            Some(v) => {
                let f = v
                    .as_f64()
                    .ok_or("'stereo_width' must be a number (0.0..4.0)")?;
                if !f.is_finite() || !(0.0..=4.0).contains(&f) {
                    return Err("'stereo_width' must be between 0.0 and 4.0".into());
                }
                Some(f as f32)
            }
        };
        let do_swap = args
            .get("swap_channels")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let do_ms_enc = args
            .get("ms_encode")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let do_ms_dec = args
            .get("ms_decode")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let do_to_mono = args
            .get("stereo_to_mono")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let is_stereo = self.module.instruments[slot - 1].samples[layer].is_stereo();
        let stereo_only_requested = do_swap || do_ms_enc || do_ms_dec || stereo_width_opt.is_some();
        if stereo_only_requested && !is_stereo {
            return Err(format!(
                "instrument {slot} layer {layer} is mono; swap_channels/ms_encode/ms_decode/stereo_width require a stereo layer"
            ));
        }
        let trim_threshold = args
            .get("trim_threshold")
            .and_then(Json::as_f64)
            .unwrap_or(0.002)
            .clamp(0.0001, 0.25) as f32;

        // Keep loops valid across frame-changing operations: crops shift the
        // loop window, reverse mirrors it, and final clamping runs below.
        let adjust_loop_after_crop = |smp: &mut Sample, crop_start: usize, old_frames: usize| {
            if smp.loop_type == LoopType::None {
                return;
            }
            let new_frames = smp.frames();
            let old_start = smp.loop_start as usize;
            let old_end = old_start
                .saturating_add(smp.loop_length as usize)
                .min(old_frames);
            let start = old_start.saturating_sub(crop_start).min(new_frames);
            let end = old_end.saturating_sub(crop_start).min(new_frames);
            let len = end.saturating_sub(start);
            if len >= 2 {
                smp.loop_start = start as u32;
                smp.loop_length = len as u32;
            } else {
                smp.loop_type = LoopType::None;
                smp.loop_start = 0;
                smp.loop_length = 0;
            }
        };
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
        let ch = smp.channels();
        let before_frames = smp.frames();

        if args
            .get("dc_remove")
            .and_then(Json::as_bool)
            .unwrap_or(false)
            && smp.frames() > 0
        {
            let frames = smp.frames();
            let raw = smp.data.raw_mut();
            for c in 0..ch {
                let mean = (0..frames).map(|i| raw[i * ch + c] as f64).sum::<f64>() / frames as f64;
                for i in 0..frames {
                    let v = raw[i * ch + c];
                    raw[i * ch + c] = (v as f64 - mean).clamp(-1.0, 1.0) as f32;
                }
            }
        }
        let mut auto_trimmed = (0usize, 0usize);
        if args
            .get("trim_silence")
            .and_then(Json::as_bool)
            .unwrap_or(false)
        {
            if let Some((a, b)) = crate::sample_edit::trim_bounds(&smp.data, trim_threshold) {
                let len = smp.frames();
                smp.data.crop(a, b);
                adjust_loop_after_crop(smp, a, len);
                auto_trimmed = (a, len.saturating_sub(b));
            }
        }
        let frames = smp.frames();
        let trim_start = args
            .get("trim_start")
            .and_then(Json::as_usize)
            .unwrap_or(0)
            .min(frames);
        let trim_end = args
            .get("trim_end")
            .and_then(Json::as_usize)
            .unwrap_or(frames)
            .clamp(trim_start, frames);
        if trim_start > 0 || trim_end < frames {
            let old_len = smp.frames();
            smp.data.crop(trim_start, trim_end);
            adjust_loop_after_crop(smp, trim_start, old_len);
        }
        if args.get("reverse").and_then(Json::as_bool).unwrap_or(false) {
            if smp.loop_type != LoopType::None {
                let len = smp.frames() as u32;
                let end = smp.loop_start.saturating_add(smp.loop_length).min(len);
                let start = smp.loop_start.min(len);
                if end > start {
                    smp.loop_start = len.saturating_sub(end);
                    smp.loop_length = end - start;
                } else {
                    smp.loop_type = LoopType::None;
                    smp.loop_start = 0;
                    smp.loop_length = 0;
                }
            }
            smp.data.reverse();
        }
        if do_swap {
            smp.data.swap_channels();
        }
        if do_ms_enc {
            smp.data.ms_encode();
        }
        if do_ms_dec {
            smp.data.ms_decode();
        }
        if let Some(factor) = stereo_width_opt {
            smp.data.scale_side(factor);
        }
        let converted_to_mono = if do_to_mono {
            smp.data.downmix_to_mono()
        } else {
            false
        };
        let frames = smp.frames();
        if let Some(fi) = args.get("fade_in_frames").and_then(Json::as_usize) {
            let n = fi.min(frames);
            smp.data.fade_range(0, n, true);
        }
        if let Some(fo) = args.get("fade_out_frames").and_then(Json::as_usize) {
            let n = fo.min(frames);
            smp.data.fade_range(frames - n, frames, false);
        }
        if args
            .get("normalize")
            .and_then(Json::as_bool)
            .unwrap_or(false)
        {
            let peak = smp.data.peak();
            if peak > 1e-6 {
                let target = args
                    .get("target_peak")
                    .and_then(Json::as_f64)
                    .unwrap_or(0.95)
                    .clamp(0.05, 1.0) as f32;
                let g = target / peak;
                for v in smp.data.raw_mut() {
                    *v = (*v * g).clamp(-1.0, 1.0);
                }
            }
        }
        let frames = smp.frames();

        if let Some(lm) = loop_mode_opt {
            smp.loop_type = lm;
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
        } else {
            if smp.loop_length == 0 && frames > 0 {
                smp.loop_length = frames.saturating_sub(smp.loop_start as usize) as u32;
            }
            let start = (smp.loop_start as usize).min(frames);
            let len = (smp.loop_length as usize).min(frames.saturating_sub(start));
            if len >= 2 {
                smp.loop_start = start as u32;
                smp.loop_length = len as u32;
            } else {
                smp.loop_type = LoopType::None;
                smp.loop_start = 0;
                smp.loop_length = 0;
            }
        }
        let peak = smp.data.peak();
        let channels = smp.channels();
        let stereo = smp.is_stereo();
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
            ("frames_before", Json::int(before_frames as i64)),
            ("trimmed_leading", Json::int(auto_trimmed.0 as i64)),
            ("trimmed_trailing", Json::int(auto_trimmed.1 as i64)),
            ("channels", Json::int(channels as i64)),
            ("stereo", Json::Bool(stereo)),
            (
                "peak",
                Json::Number((peak as f64 * 10000.0).round() / 10000.0),
            ),
            ("converted_to_mono", Json::Bool(converted_to_mono)),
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
            eng.apply_mix_snapshot(&self.mix);
            eng.set_limiter_enabled(self.limiter_enabled);
            let ceiling = 10.0f32.powf((self.limiter_ceiling_db.clamp(-24.0, 0.0) / 20.0) as f32);
            eng.set_limiter_ceiling(ceiling);
            eng.stop_at_end = true;
            eng.mute = [false; MAX_CHANNELS];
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
        let mut next = self.module.clone();
        let ch_count = next.channels.clamp(1, MAX_CHANNELS);
        let mut touched = false;
        if let Some(v) = args.get("master_volume").and_then(Json::as_u64) {
            next.mixer.master_volume = v.min(crate::engine::MAX_MASTER_VOLUME as u64) as u8;
            touched = true;
        }
        if let Some(v) = args.get("limiter_enabled").and_then(Json::as_bool) {
            next.mixer.limiter_enabled = v;
            touched = true;
        }
        if let Some(v) = args.get("limiter_ceiling_db").and_then(Json::as_f64) {
            next.mixer.limiter_ceiling = 10.0f32.powf((v.clamp(-24.0, 0.0) / 20.0) as f32);
            touched = true;
        }
        if let Some(rp) = args.get("restart_pos").and_then(Json::as_u64) {
            next.restart_pos = (rp as usize).min(next.orders.len().saturating_sub(1)) as u16;
            touched = true;
        }
        if let Some(chs) = args.get("channels").and_then(Json::as_array) {
            for item in chs {
                let ch = item
                    .get("ch")
                    .and_then(Json::as_usize)
                    .ok_or("each channel entry needs 0-based 'ch'")?;
                if ch >= ch_count {
                    return Err(format!(
                        "channel {ch} out of range (song has {ch_count} channels)"
                    ));
                }
                if let Some(vol) = item.get("volume").and_then(Json::as_u64) {
                    next.mixer.channel_volume[ch] =
                        vol.min(crate::engine::MAX_CHANNEL_VOLUME as u64) as u8;
                    touched = true;
                }
                if let Some(pan) = item.get("pan").and_then(Json::as_u64) {
                    next.mixer.channel_pan[ch] =
                        pan.min(crate::engine::MAX_CHANNEL_PAN as u64) as u8;
                    touched = true;
                }
                if let Some(width) = item.get("width").and_then(Json::as_u64) {
                    next.mixer.channel_width[ch] =
                        width.min(crate::engine::MAX_CHANNEL_WIDTH as u64) as u8;
                    touched = true;
                }
                if let Some(m) = item.get("mute").and_then(Json::as_bool) {
                    next.mixer.mute[ch] = m;
                    touched = true;
                }
                if let Some(s) = item.get("solo").and_then(Json::as_bool) {
                    next.mixer.solo[ch] = s;
                    touched = true;
                }
            }
        }
        if !touched {
            if args.get("global_volume").is_some() || args.get("swing").is_some() {
                return Err(
                    "global_volume and swing are live GUI performance controls; headless set_mixer stores master_volume, limiter, restart_pos and per-channel volume/pan/width/mute/solo in the song"
                        .into(),
                );
            }
            return Err("set_mixer: no mixer fields provided".into());
        }
        next.mixer = next.mixer.sanitized();
        self.push_undo("AI: set mixer");
        next.modified = true;
        self.module = next;
        self.sync_mix_from_module();
        let mut out = self.get_mixer_state(&Json::obj(vec![]))?;
        if let Json::Object(pairs) = &mut out {
            pairs.push((
                "restart_pos".to_string(),
                Json::int(self.module.restart_pos as i64),
            ));
            pairs.push(("updated".to_string(), Json::Bool(true)));
        }
        Ok(out)
    }
}

/// Apply/add a tracker note delay (`EDx`) to a cell. Returns `Some(true)`
/// when a new delay was written, `Some(false)` when the cell already had the
/// same delay, and `None` when another effect occupies the effect column.
pub(crate) fn apply_note_delay(cell: &mut crate::model::Cell, delay: u8) -> Option<bool> {
    let delay = delay.min(15);
    if cell.effect == 0 && cell.param == 0 {
        cell.effect = FX_EXTENDED;
        cell.param = 0xD0 | delay;
        Some(delay > 0)
    } else if cell.effect == FX_EXTENDED && (cell.param & 0xF0) == 0xD0 {
        let old = cell.param & 0x0F;
        let new = old.saturating_add(delay).min(15);
        if new == old {
            Some(false)
        } else {
            cell.param = 0xD0 | new;
            Some(true)
        }
    } else {
        None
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
    use crate::model::{Pattern, Pcm};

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

    #[test]
    fn transform_rejects_wrong_types_instead_of_targeting_everything() {
        let mut s = AgentSession::from_new_song(4);
        s.call_tool(
            "set_pattern_notes",
            &Json::parse(r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C-4","ins":1}]}"#)
                .unwrap(),
        )
        .unwrap();
        s.module.patterns.push(Pattern::new(64, 4));
        let before = s.module.patterns.clone();
        let undo_before = s.undo_depth();

        let err = s
            .call_tool(
                "batch_transform",
                &Json::parse(r#"{"op":"clear","patterns":0}"#).unwrap(),
            )
            .unwrap_err();
        assert!(err.contains("patterns"), "{err}");
        assert_eq!(s.module.patterns, before);
        assert_eq!(s.undo_depth(), undo_before);

        let err = s
            .call_tool(
                "transform_pattern",
                &Json::parse(r#"{"pattern":0,"op":"transpose","channels":"0","semitones":12}"#)
                    .unwrap(),
            )
            .unwrap_err();
        assert!(err.contains("channels"), "{err}");
        assert_eq!(s.module.patterns, before);
        assert_eq!(s.undo_depth(), undo_before);

        let err = s
            .call_tool(
                "transform_pattern",
                &Json::parse(r#"{"pattern":"zero","op":"clear"}"#).unwrap(),
            )
            .unwrap_err();
        assert!(err.contains("pattern"), "{err}");
        assert_eq!(s.module.patterns, before);
        assert_eq!(s.undo_depth(), undo_before);
    }

    #[test]
    fn edit_sample_trim_keeps_loop_points_valid() {
        let mut s = AgentSession::from_new_song(2);
        let pcm: Vec<f32> = (0..400).map(|i| (i as f32 / 400.0) * 0.5).collect();
        s.module.instruments[0].samples.push(Sample {
            name: "Loop".into(),
            data: Pcm::from_vec(pcm),
            loop_start: 120,
            loop_length: 100,
            loop_type: LoopType::Forward,
            ..Sample::default()
        });
        let res = s
            .call_tool(
                "edit_sample",
                &Json::parse(r#"{"slot":1,"layer":0,"trim_start":100,"trim_end":380}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(res.get("frames").and_then(Json::as_i64), Some(280));
        assert_eq!(res.get("loop_start").and_then(Json::as_i64), Some(20));
        assert_eq!(res.get("loop_length").and_then(Json::as_i64), Some(100));
        assert_eq!(res.get("loop_mode").and_then(Json::as_str), Some("forward"));
        let smp = &s.module.instruments[0].samples[0];
        assert!(smp.has_valid_loop());
        assert_eq!((smp.loop_start, smp.loop_length), (20, 100));

        // Auto-trim also shifts a loop inside the trimmed window.
        s.module.instruments[1].samples.push(Sample {
            name: "Silent Ends".into(),
            data: Pcm::from_vec({
                let mut v = vec![0.0f32; 50];
                v.extend(std::iter::repeat_n(0.5, 200));
                v.extend(vec![0.0f32; 50]);
                v
            }),
            loop_start: 70,
            loop_length: 120,
            loop_type: LoopType::Forward,
            ..Sample::default()
        });
        let res = s
            .call_tool(
                "edit_sample",
                &Json::parse(r#"{"slot":2,"layer":0,"trim_silence":true}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(res.get("loop_mode").and_then(Json::as_str), Some("forward"));
        assert_eq!(res.get("loop_start").and_then(Json::as_i64), Some(20));
        assert_eq!(res.get("loop_length").and_then(Json::as_i64), Some(120));
    }
}
