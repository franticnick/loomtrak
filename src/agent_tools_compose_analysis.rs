//! Symbolic composition analysis tools for `AgentSession`:
//! `analyze_composition` / `critique_song` with scorecard, arrangement/density
//! checks, melody critique and actionable suggestions.

use std::collections::BTreeSet;

use crate::agent_api::AgentSession;
use crate::agent_tools_compose::{
    effective_instrument_at, instrument_is_drum, instrument_loops, ROWS_PER_BAR, ROWS_PER_BEAT,
};
use crate::json::Json;
use crate::model::{note_in_scale_mask, note_to_string, Module, MAX_CHANNELS, NOTE_OFF};

impl AgentSession {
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

        // ---- Per-pattern melodic critique (contour, intervals, scale fit,
        // repetition, phrases, rhythmic density, tension/resolution and
        // concrete suggested edits) for every pitched channel. -------------
        let mut melody_entries: Vec<Json> = Vec::new();
        for &pat_idx in &used_patterns {
            let Some(pat) = module.pattern_at(pat_idx) else {
                continue;
            };
            for ch in 0..channels {
                let has_pitched = (0..pat.rows).any(|r| {
                    let cell = pat.get(r, ch, channels);
                    (1..=96).contains(&cell.note) && {
                        let ins = effective_instrument_at(pat, channels, ch, r);
                        !instrument_is_drum(module, ins)
                    }
                });
                if !has_pitched {
                    continue;
                }
                if let Ok(Json::Object(entries)) =
                    crate::agent_tools_motif::critique_channel_pattern(
                        module, pat_idx, ch, 0, pat.rows,
                    )
                {
                    let mut fields: Vec<(String, Json)> =
                        vec![("pattern".to_string(), Json::int(pat_idx as i64))];
                    for (k, v) in entries {
                        if k != "pattern" {
                            fields.push((k, v));
                        }
                    }
                    melody_entries.push(Json::Object(fields));
                }
            }
        }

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
            ("melody", Json::Array(melody_entries)),
            ("issues", Json::Array(issues_json)),
            (
                "note",
                Json::str(
                    "Symbolic critique only (no audio render). The 'melody' array adds per-pattern/channel contour, interval stats, scale fit, repetition, phrase lengths, rhythmic density, tension/resolution and suggested edits (same metrics as critique_melody). Fix highest-severity issues, then re-run analyze_composition and analyze_mix.",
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
    fn analyze_composition_reports_melody_critique_and_guide_has_playbook() {
        let mut s = AgentSession::from_new_song(8);
        add_synth(&mut s, 1, "Synth Pluck");
        s.module.set_song_scale(0, 2, true); // C MAJOR + lock
        s.call_tool(
            "generate_melody",
            &parse(
                r#"{"bars":4,"ch":0,"ins":1,"seed":5,"density":0.75,"grid_rows":2,"contour":"arch","phrase_bars":2,"variation":"mixed"}"#,
            ),
        )
        .unwrap();
        let comp = s.call_tool("analyze_composition", &parse("{}")).unwrap();
        let melody = comp.get("melody").unwrap().as_array().unwrap();
        assert!(!melody.is_empty());
        let m = &melody[0];
        for key in [
            "contour",
            "interval_stats",
            "scale_fit_pct",
            "repetition_pct",
            "phrase_count",
            "phrase_lengths",
            "rhythmic_density_per_bar",
            "tension_pct",
            "resolution_pct",
            "suggested_edits",
        ] {
            assert!(
                m.get(key).is_some(),
                "analyze_composition melody missing {key}"
            );
        }
        assert!(!m
            .get("suggested_edits")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(comp.get("scorecard").is_some());
        assert!(comp.get("issues").is_some());

        let guide = s.call_tool("get_agent_guide", &parse("{}")).unwrap();
        let pb = guide.get("composition_playbook").unwrap();
        for key in [
            "start_here",
            "scale_and_chord_tables",
            "register_separation",
            "motif_development",
            "genre_sound_design",
            "steps",
        ] {
            assert!(pb.get(key).is_some(), "playbook missing {key}");
        }
        let table = pb.get("scale_and_chord_tables").unwrap();
        assert!(table.get("diatonic_triads").is_some());
        assert!(table.get("diatonic_sevenths").is_some());
        assert!(table.get("common_progressions").is_some());
        let genre = pb.get("genre_sound_design").unwrap();
        for style in [
            "techno",
            "house",
            "synthwave",
            "chiptune_sid",
            "acid",
            "hiphop",
        ] {
            assert!(genre.get(style).is_some(), "genre missing {style}");
        }
        let text = guide.to_json_string();
        for tool in [
            "get_scale",
            "write_progression",
            "generate_melody",
            "generate_bassline",
            "generate_arp",
            "generate_chords",
            "develop_motif",
            "critique_melody",
            "add_layer",
            "edit_layer",
            "analyze_timbre",
            "apply_motion_recipe",
        ] {
            assert!(text.contains(tool), "guide missing {tool}");
        }
    }
}
