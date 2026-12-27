//! Advanced MCP/AI tools for `AgentSession`: offline mix/spectrum/masking/
//! clipping/stem/arrangement analysis, deterministic groove/batch/arrangement
//! transforms, transient slicing, render-to-sample, batch instrument removal,
//! MIDI export and the iterative composition guide.

use std::path::PathBuf;

use crate::agent_api::AgentSession;
use crate::json::Json;
use crate::midi_export::{
    export_midi as write_midi, export_to_json, MidiExportOptions, MidiExportScope,
};
use crate::model::{
    Arranger, AutomationLane, AutomationParam, AutomationPoint, Instrument, LaneRef, LoopType,
    MacroTarget, MacroTargetKind, Module, Sample, DUCK_OFF, MAX_AUTOMATION_LANES,
    MAX_AUTOMATION_POINTS, MAX_CHANNELS, MAX_INSTRUMENTS, MAX_MACROS, MAX_ORDERS,
    MAX_SAMPLES_PER_INSTRUMENT,
};
use crate::resample::{render_to_sample_with_limiter as bounce_to_sample, BounceTarget};

impl AgentSession {
    // -----------------------------------------------------------------
    // Offline audio analysis
    // -----------------------------------------------------------------

    pub(crate) fn analyze_mix(&mut self, args: &Json) -> Result<Json, String> {
        let opts = self.analysis_opts(args, 15.0);
        crate::mix_analysis::analyze_mix(&self.module, &self.mix, opts)
    }

    pub(crate) fn analyze_spectrum(&mut self, args: &Json) -> Result<Json, String> {
        let opts = self.analysis_opts(args, 15.0);
        crate::mix_analysis::analyze_spectrum(&self.module, &self.mix, opts)
    }

    pub(crate) fn analyze_masking(&mut self, args: &Json) -> Result<Json, String> {
        let opts = self.analysis_opts(args, 6.0);
        crate::mix_analysis::analyze_masking(&self.module, &self.mix, opts)
    }

    pub(crate) fn analyze_clipping(&mut self, args: &Json) -> Result<Json, String> {
        let opts = self.analysis_opts(args, 15.0);
        crate::mix_analysis::analyze_clipping(&self.module, &self.mix, opts)
    }

    pub(crate) fn compare_stems_tool(&mut self, args: &Json) -> Result<Json, String> {
        let opts = self.analysis_opts(args, 15.0);
        crate::mix_analysis::compare_stems(&self.module, &self.mix, opts)
    }

    pub(crate) fn analyze_arrangement(&mut self, args: &Json) -> Result<Json, String> {
        let opts = self.analysis_opts(args, 60.0);
        crate::mix_analysis::analyze_arrangement(&self.module, &self.mix, opts)
    }

    pub(crate) fn get_mixer_state(&self, _args: &Json) -> Result<Json, String> {
        let ch_count = self.module.channels.min(MAX_CHANNELS);
        let channels: Vec<Json> = (0..ch_count)
            .map(|ch| {
                Json::obj(vec![
                    ("ch", Json::int(ch as i64)),
                    ("volume", Json::int(self.mix.channel_volume[ch] as i64)),
                    ("pan", Json::int(self.mix.channel_pan[ch] as i64)),
                    ("width", Json::int(self.mix.channel_width[ch] as i64)),
                    ("mute", Json::Bool(self.mix.mute[ch])),
                    ("solo", Json::Bool(self.mix.solo[ch])),
                ])
            })
            .collect();
        Ok(Json::obj(vec![
            ("master_volume", Json::int(self.mix.master_volume as i64)),
            ("limiter_enabled", Json::Bool(self.limiter_enabled)),
            (
                "limiter_ceiling_db",
                Json::Number((self.limiter_ceiling_db * 100.0).round() / 100.0),
            ),
            ("channels", Json::Array(channels)),
            (
                "note",
                Json::str(
                    "volume 0..200 (100=unity), pan 0..255 (128=center), width 0..200 (100=normal). Stored per song in .loomtrak (MIXS); --live also reflects the GUI mixer/limiter and global_volume/swing.",
                ),
            ),
        ]))
    }

    // -----------------------------------------------------------------
    // Agent workflow guide
    // -----------------------------------------------------------------

    pub(crate) fn get_agent_guide(&self) -> Json {
        let m = &self.module;
        let ch_count = m.channels.min(MAX_CHANNELS);
        let mut note_cells = 0usize;
        let mut active_channels = Vec::new();
        for ch in 0..ch_count {
            let mut ch_notes = 0usize;
            for slot in 0..m.orders.len() {
                let rows = m
                    .pattern_at(m.pattern_for_order(slot))
                    .map(|p| p.rows)
                    .unwrap_or(0);
                for row in 0..rows {
                    let cell = m.arranger_cell(slot, ch, row);
                    if (1..=96).contains(&cell.note) {
                        ch_notes += 1;
                    }
                }
            }
            note_cells += ch_notes;
            if ch_notes > 0 {
                active_channels.push(ch as i64);
            }
        }
        let mut total_layers = 0usize;
        let mut stereo_layers = 0usize;
        let mut used_instruments = 0usize;
        for ins in &m.instruments {
            if !ins.is_unused_slot() {
                used_instruments += 1;
            }
            for smp in &ins.samples {
                if !smp.is_empty() {
                    total_layers += 1;
                    if smp.is_stereo() {
                        stereo_layers += 1;
                    }
                }
            }
        }
        let mut suggested = Vec::new();
        if note_cells == 0 {
            suggested.push(Json::str(
                "The song has no notes yet: for a fast high-quality start call create_starter {style:'techno'|'house'|'acid'|'synthwave'|'chiptune'|'dnb'|'hiphop'|'electro'}, then refine with analyze_composition. Or build from scratch: create_grid_kit + generate_drums, then write_track (chords, lengths, auto-OFF).",
            ));
        } else {
            if !m.grids.is_empty() {
                suggested.push(Json::str(
                    "Inspect drum GRID layout/steps with get_grid; rewrite grooves with generate_drums {style, bars, steps, fill_last_bar, swing}.",
                ));
            }
            suggested.push(Json::str(
                "Run analyze_composition (alias critique_song) for a musical scorecard and issues (key fit, looped-note bleed, register overlap, density, arrangement contrast, dynamics); fix the highest-severity issue and re-run it.",
            ));
            suggested.push(Json::str(
                "Run analyze_mix to read LUFS/true peak/crest/spectrum/clipping, then follow its feedback codes; re-run after every change to verify.",
            ));
            if m.orders.len() <= 1 {
                suggested.push(Json::str(
                    "Only one order slot exists: use clone_pattern + arrange_song/edit_arrangement to build intro/A/B sections and contrast.",
                ));
            }
            if active_channels.len() >= 2 {
                suggested.push(Json::str(
                    "Run analyze_masking and compare_stems to catch competing channels and confirm stems sum cleanly to the pre-master mix.",
                ));
            }
            suggested.push(Json::str(
                "Apply one focused change (transform_pattern groove/humanize, batch_transform, set_master_fx or live set_mixer), analyze again, then export MIDI/WAV/stems when satisfied.",
            ));
        }
        let workflow = vec![
            Json::obj(vec![
                ("stage", Json::str("1. Inspect")),
                (
                    "tools",
                    Json::Array(vec![
                        "get_agent_guide",
                        "get_song_summary",
                        "get_mixer_state",
                        "get_routing",
                        "list_instruments",
                        "get_instrument",
                        "get_pattern",
                        "get_grid",
                        "get_matrix_orders",
                        "list_scales",
                        "list_presets",
                        "list_effects",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect()),
                ),
                (
                    "note",
                    Json::str("Orient first: slots are 1-based for instruments, 0-based for patterns/channels/rows/order slots. list_presets returns role/tags/looped/needs_off/register; get_grid shows a GRID's voice/instrument/channel mapping and page steps."),
                ),
            ]),
            Json::obj(vec![
                ("stage", Json::str("2. Compose")),
                (
                    "tools",
                    Json::Array(vec![
                        "create_starter",
                        "create_pattern",
                        "write_track",
                        "set_pattern_notes",
                        "clone_pattern",
                        "transform_pattern",
                        "batch_transform",
                        "create_grid_kit",
                        "generate_drums",
                        "create_loom3_acid",
                        "generate_acid_line",
                        "set_instrument_synth",
                        "import_sample",
                        "slice_sample",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect()),
                ),
                (
                    "note",
                    Json::str("Fast start: create_starter {style, key, scale, bpm, bars} builds a full 2-pattern song with drum-kit GRID, bass, chords and lead plus a balanced mix; inspect/edit it with get_grid/write_track/transform_pattern. For manual parts prefer write_track: row or bar/beat/step positions (16 rows/bar, 4 rows/beat), chords via notes[] across consecutive channels, length/length_beats for OFF, tracker vol 0..64, auto_off for looped patches, snap_to_scale, dry_run and rejected/warnings. generate_drums programs a drum-kit GRID from styles or custom 16-step patterns."),
                ),
            ]),
            Json::obj(vec![
                ("stage", Json::str("3. Sound design & samples")),
                (
                    "tools",
                    Json::Array(vec![
                        "set_instrument_params",
                        "set_instrument_envelope",
                        "set_loom3_params",
                        "set_sid_patch",
                        "edit_sample",
                        "slice_sample",
                        "render_to_sample",
                        "remove_instruments",
                        "set_groups",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect()),
                ),
                (
                    "note",
                    Json::str("edit_sample covers auto-trim (trim_silence), crop/reverse/fades/normalize, loops and stereo ops; render_to_sample bounces a pattern/channel/song into a stereo sample."),
                ),
            ]),
            Json::obj(vec![
                ("stage", Json::str("4. Arrange & groove")),
                (
                    "tools",
                    Json::Array(vec![
                        "arrange_song",
                        "edit_arrangement",
                        "set_matrix_slot",
                        "set_matrix_orders",
                        "delete_matrix_slot",
                        "transform_pattern (groove/humanize)",
                        "batch_transform",
                        "set_routing",
                        "set_automation",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect()),
                ),
                (
                    "note",
                    Json::str("arrange_song builds orders from [{pattern,repeats}]; edit_arrangement repeat/copy/move/remove/reverse preserves lane overrides. set_routing shapes per-channel sends/filters/ducking, buses and macros; set_automation draws song-row volume/pan/filter/PWM envelopes."),
                ),
            ]),
            Json::obj(vec![
                ("stage", Json::str("5. Analyze & iterate")),
                (
                    "tools",
                    Json::Array(vec![
                        "analyze_composition",
                        "analyze_mix",
                        "analyze_spectrum",
                        "analyze_masking",
                        "analyze_clipping",
                        "compare_stems",
                        "analyze_arrangement",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect()),
                ),
                (
                    "note",
                    Json::str("analyze_composition (alias critique_song) is symbolic and fast: scorecard + issues with locations/suggestions for scale fit, looped-note bleed, missing instruments, register overlap, dense parts, semitone clashes, melody repetition/leaps, arrangement contrast and dynamics. analyze_mix/others render offline through the real engine with deterministic feedback. Act on highest severity first."),
                ),
            ]),
            Json::obj(vec![
                ("stage", Json::str("6. Deliver")),
                (
                    "tools",
                    Json::Array(vec![
                        "export_wav",
                        "export_stems",
                        "export_midi",
                        "save_song",
                        "undo",
                        "redo",
                    ]
                    .into_iter()
                    .map(Json::str)
                    .collect()),
                ),
                (
                    "note",
                    Json::str("AI Assist asks the user to confirm every file write (save_song/export_*); undo/redo manage edit history."),
                ),
            ]),
        ];
        let rules = vec![
            "Every mutating tool creates at most one undo snapshot (only when the song changes); call undo to revert the last edit.",
            "write_track/set_pattern_notes validate all events before mutating: invalid events are returned in 'rejected' with reasons and never partially edit. vol is tracker velocity 0..64 (vol_raw is a raw XM byte); get_pattern returns decoded 'vol' 0..64. length/length_beats emits OFF; write_track auto_off (default true) closes looped/SID notes at pattern end; dry_run previews without mutating.",
            "Note addressing: 4 rows per beat, 16 rows per bar. write_track event row = bar*16 + beat*4 + step; chords use notes[] one per consecutive channel starting at ch (or explicit channels[]).",
            "create_starter replaces the song with a tested template (one undo step): inspect its layout from the response (drums mapping, instruments, progression_degrees, chord_bars), then refine parts with write_track/transform_pattern or replace grooves with generate_drums. Use list_presets role/needs_off filters to pick sounds by role; sustained/SID presets require OFF or length/auto_off.",
            "create_grid_kit returns voices: [{voice, instrument, instrument_name, channel, lane}]; generate_drums targets that kit GRID (styles basic|house|techno|acid|synthwave|dnb|hiphop|electro, custom 16-char steps per voice, fill_last_bar, swing); get_grid is the read-only inspector for mapping and per-page hits/acid steps.",
            "Read-only inspection/analysis tools (including get_agent_guide, analyze_*, compare_stems, get_mixer_state) never modify the song or undo stack.",
            "Transforms are deterministic: pass 'seed' to humanize for repeatable jitter; groove is fully rule-based.",
            "Humanize timing and groove swing use the tracker note-delay effect (EDx) and skip cells already using another effect; pan_jitter uses 8xx only when the effect column is free.",
            "Analysis is deterministic offline rendering at the chosen rate/seconds with the session MixSnapshot and limiter state. In --live mode it uses the GUI mixer/limiter; headless defaults apply otherwise.",
            "set_mixer stores master volume, limiter state, restart_pos and per-channel volume/pan/width/mute/solo in the song (MIXS) in both headless and --live sessions; global_volume and swing are live GUI performance controls.",
            "AI Assist runs up to 10 tool rounds per prompt; keep each round purposeful and inspect tool output before the next edit.",
            "MIDI export is SMF type 1 at 96 PPQ: one track per up to 16 active channels, markers at each order, EDx note delays, 7/8xx mapped to CC7/CC10; tempo/jump effects are not baked into note timing.",
            "Routing: channel send_a/send_b levels feed shared wet-only Delay/Reverb buses post-fader; channel filter is a per-channel low-pass (100=open); ducking triggers on source-channel note-ons and decays with release_ms; automation rows are absolute song rows (slots sum their primary pattern rows) and hold first/last values. get_routing reads everything; set_routing and set_automation each create one undo step.",
            "Microphone recording is an interactive hardware/GUI workflow and is intentionally not exposed to headless MCP tools; bounce/render existing audio with render_to_sample instead.",
        ];
        let mix_targets = Json::obj(vec![
            (
                "lufs_integrated",
                Json::str(
                    "roughly -16 to -10 LUFS for a finished mix; -14 is a common streaming target",
                ),
            ),
            ("true_peak_db", Json::str("aim for -1 dBTP or lower")),
            (
                "crest_factor_db",
                Json::str("around 8-16 dB for dynamic material; under 5 dB can feel squashed"),
            ),
            (
                "raw_over_frames",
                Json::str("0; if > 0 the raw mix clips without the limiter"),
            ),
            (
                "stereo_correlation",
                Json::str("above -0.05; negative values risk mono cancellation"),
            ),
            (
                "masking_overlap_pct",
                Json::str("keep channel pairs below ~55% overlap unless intentionally layered"),
            ),
        ]);
        Json::obj(vec![
            (
                "purpose",
                Json::str("Iterative composition workflow for LoomTrak AI Assist and MCP agents"),
            ),
            ("workflow", Json::Array(workflow)),
            (
                "rules",
                Json::Array(rules.into_iter().map(Json::str).collect()),
            ),
            ("mix_targets", mix_targets),
            (
                "current_state",
                Json::obj(vec![
                    ("name", Json::str(&m.name)),
                    ("bpm", Json::int(m.bpm as i64)),
                    ("speed", Json::int(m.speed as i64)),
                    ("channels", Json::int(ch_count as i64)),
                    ("patterns", Json::int(m.patterns.len() as i64)),
                    ("orders", Json::int(m.orders.len() as i64)),
                    ("notes", Json::int(note_cells as i64)),
                    (
                        "active_channels",
                        Json::Array(active_channels.into_iter().map(Json::int).collect()),
                    ),
                    ("used_instruments", Json::int(used_instruments as i64)),
                    ("sample_layers", Json::int(total_layers as i64)),
                    ("stereo_layers", Json::int(stereo_layers as i64)),
                    ("master_fx_enabled", Json::Bool(m.master_fx.enabled)),
                    ("limiter_enabled", Json::Bool(self.limiter_enabled)),
                    ("scale", Json::str(m.scale_name())),
                    ("scale_lock", Json::Bool(m.scale_lock)),
                ]),
            ),
            ("suggested_next", Json::Array(suggested)),
        ])
    }

    // -----------------------------------------------------------------
    // Arrangement tools
    // -----------------------------------------------------------------

    pub(crate) fn arrange_song(&mut self, args: &Json) -> Result<Json, String> {
        let sections = args
            .get("sections")
            .and_then(Json::as_array)
            .ok_or("missing 'sections' array ([{pattern, repeats?}, ...])")?;
        if sections.is_empty() {
            return Err("'sections' must contain at least one section".into());
        }
        let mut orders: Vec<u16> = Vec::new();
        let mut report_sections = Vec::new();
        for (i, item) in sections.iter().enumerate() {
            let (pat, repeats) = if let Some(p) = item.as_usize() {
                (p, 1usize)
            } else {
                let p = item
                    .get("pattern")
                    .and_then(Json::as_usize)
                    .ok_or_else(|| format!("sections[{i}] needs 'pattern'"))?;
                let r = item.get("repeats").and_then(Json::as_usize).unwrap_or(1);
                if r == 0 || r > 64 {
                    return Err(format!("sections[{i}].repeats must be in 1..=64 (got {r})"));
                }
                (p, r)
            };
            if pat >= self.module.patterns.len() {
                return Err(format!(
                    "sections[{i}] pattern {pat} out of range (song has {} patterns)",
                    self.module.patterns.len()
                ));
            }
            if orders.len() + repeats > MAX_ORDERS {
                return Err(format!(
                    "'sections' exceeds the maximum of {MAX_ORDERS} order slots"
                ));
            }
            for _ in 0..repeats {
                orders.push(pat as u16);
            }
            report_sections.push(Json::obj(vec![
                ("pattern", Json::int(pat as i64)),
                ("repeats", Json::int(repeats as i64)),
            ]));
        }
        let clear_overrides = args
            .get("clear_overrides")
            .and_then(Json::as_bool)
            .unwrap_or(true);
        let duration = nominal_orders_seconds(&self.module, &orders);
        self.push_undo("AI: arrange song");
        self.module.orders = orders.clone();
        if clear_overrides {
            self.module.arranger = None;
        } else {
            self.module.arranger_sync();
            self.module.sanitize_arranger();
        }
        if self.module.restart_pos as usize >= self.module.orders.len() {
            self.module.restart_pos = 0;
        }
        self.module.modified = true;
        let mut counts = vec![0i64; self.module.patterns.len()];
        for &p in &orders {
            if let Some(c) = counts.get_mut(p as usize) {
                *c += 1;
            }
        }
        Ok(Json::obj(vec![
            (
                "orders",
                Json::Array(orders.iter().map(|&p| Json::int(p as i64)).collect()),
            ),
            ("slots", Json::int(orders.len() as i64)),
            ("sections", Json::Array(report_sections)),
            (
                "pattern_counts",
                Json::Array(counts.into_iter().map(Json::int).collect()),
            ),
            (
                "nominal_duration_s",
                Json::Number((duration * 100.0).round() / 100.0),
            ),
            ("restart_pos", Json::int(self.module.restart_pos as i64)),
        ]))
    }

    pub(crate) fn edit_arrangement(&mut self, args: &Json) -> Result<Json, String> {
        let op = args
            .get("op")
            .and_then(Json::as_str)
            .ok_or("missing 'op' (repeat|copy|move|remove|reverse)")?
            .trim()
            .to_ascii_lowercase();
        if !matches!(
            op.as_str(),
            "repeat" | "copy" | "move" | "remove" | "reverse"
        ) {
            return Err(format!(
                "unknown arrangement op '{op}' (use repeat|copy|move|remove|reverse)"
            ));
        }
        let orders_len = self.module.orders.len();
        let start = args
            .get("start")
            .and_then(Json::as_usize)
            .ok_or("missing 0-based 'start' slot")?;
        let end = args
            .get("end")
            .and_then(Json::as_usize)
            .unwrap_or(start + 1);
        if start >= orders_len || end > orders_len || start >= end {
            return Err(format!(
                "range [{start},{end}) is invalid for {orders_len} order slot(s)"
            ));
        }
        let range_len = end - start;
        let mut orders = self.module.orders.clone();
        let mut lanes: Option<Vec<Vec<LaneRef>>> = self.module.arranger.as_ref().map(|a| {
            let mut synced = a.clone();
            synced.sync(orders_len, self.module.channels);
            synced.slots
        });
        let detail: String = match op.as_str() {
            "repeat" | "copy" => {
                let times = args.get("times").and_then(Json::as_usize).unwrap_or(1);
                if times == 0 || times > 16 {
                    return Err("'times' must be in 1..=16".into());
                }
                let insert_at = args
                    .get("insert_at")
                    .and_then(Json::as_usize)
                    .unwrap_or(end);
                if insert_at > orders_len {
                    return Err(format!(
                        "'insert_at' {insert_at} out of range (0..={orders_len})"
                    ));
                }
                let new_len = orders_len + times * range_len;
                if new_len > MAX_ORDERS {
                    return Err(format!(
                        "arrangement would have {new_len} slots, exceeding the maximum of {MAX_ORDERS}"
                    ));
                }
                let slice = orders[start..end].to_vec();
                let mut inserted = Vec::with_capacity(times * range_len);
                for _ in 0..times {
                    inserted.extend_from_slice(&slice);
                }
                orders.splice(insert_at..insert_at, inserted);
                if let Some(ls) = lanes.as_mut() {
                    let slice_l = ls[start..end].to_vec();
                    let mut inserted_l = Vec::with_capacity(times * range_len);
                    for _ in 0..times {
                        inserted_l.extend_from_slice(&slice_l);
                    }
                    ls.splice(insert_at..insert_at, inserted_l);
                }
                format!("inserted {times} x {range_len} slot(s) at slot {insert_at}")
            }
            "move" => {
                let to = args
                    .get("to")
                    .and_then(Json::as_usize)
                    .ok_or("missing 'to' destination slot for move")?;
                let remaining_len = orders_len - range_len;
                if to > remaining_len {
                    return Err(format!(
                        "'to' {to} out of range after removing the range (0..={remaining_len})"
                    ));
                }
                let removed_o: Vec<u16> = orders.drain(start..end).collect();
                orders.splice(to..to, removed_o);
                if let Some(ls) = lanes.as_mut() {
                    let removed_l: Vec<Vec<LaneRef>> = ls.drain(start..end).collect();
                    ls.splice(to..to, removed_l);
                }
                format!("moved slots [{start},{end}) to start at {to}")
            }
            "remove" => {
                if orders_len == range_len {
                    return Err("cannot remove every order slot (at least 1 is required)".into());
                }
                orders.drain(start..end);
                if let Some(ls) = lanes.as_mut() {
                    ls.drain(start..end);
                }
                format!("removed {range_len} slot(s) at {start}")
            }
            "reverse" => {
                orders[start..end].reverse();
                if let Some(ls) = lanes.as_mut() {
                    ls[start..end].reverse();
                }
                format!("reversed slots [{start},{end})")
            }
            _ => unreachable!(),
        };
        let new_len = orders.len();
        let duration = nominal_orders_seconds(&self.module, &orders);
        self.push_undo(format!("AI: arrangement {op}"));
        self.module.orders = orders.clone();
        self.module.arranger = lanes.map(|slots| Arranger { slots });
        self.module.sanitize_arranger();
        if self.module.restart_pos as usize >= self.module.orders.len() {
            self.module.restart_pos = self.module.orders.len().saturating_sub(1) as u16;
        }
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("op", Json::str(op)),
            ("detail", Json::str(detail)),
            (
                "orders",
                Json::Array(orders.iter().map(|&p| Json::int(p as i64)).collect()),
            ),
            ("slots_before", Json::int(orders_len as i64)),
            ("slots", Json::int(new_len as i64)),
            (
                "nominal_duration_s",
                Json::Number((duration * 100.0).round() / 100.0),
            ),
            ("restart_pos", Json::int(self.module.restart_pos as i64)),
        ]))
    }

    // -----------------------------------------------------------------
    // Instruments / samples
    // -----------------------------------------------------------------

    pub(crate) fn remove_instruments(&mut self, args: &Json) -> Result<Json, String> {
        let slots_arr = args
            .get("slots")
            .and_then(Json::as_array)
            .ok_or("missing 'slots' array of 1-based instrument slots")?;
        if slots_arr.is_empty() {
            return Err("'slots' must contain at least one instrument slot".into());
        }
        let mut slots: Vec<usize> = Vec::new();
        for (i, item) in slots_arr.iter().enumerate() {
            let s = item
                .as_usize()
                .ok_or_else(|| format!("slots[{i}] must be a 1-based instrument number"))?;
            if s == 0 || s > MAX_INSTRUMENTS {
                return Err(format!("slot {s} must be 1..={MAX_INSTRUMENTS}"));
            }
            let idx = s - 1;
            if !slots.contains(&idx) {
                slots.push(idx);
            }
        }
        slots.sort_unstable();
        let targets: Vec<usize> = slots
            .iter()
            .copied()
            .filter(|&idx| !self.module.instruments[idx].is_unused_slot())
            .collect();
        if targets.is_empty() {
            return Err("all selected instruments are already empty".into());
        }
        let skipped: Vec<usize> = slots
            .iter()
            .copied()
            .filter(|idx| self.module.instruments[*idx].is_unused_slot())
            .collect();
        let names: Vec<String> = targets
            .iter()
            .map(|&idx| {
                let n = self.module.instruments[idx].name.trim();
                if n.is_empty() {
                    format!("{:02X}", idx + 1)
                } else {
                    format!("{:02X} '{}'", idx + 1, n)
                }
            })
            .collect();
        self.push_undo("AI: remove instruments");
        for &idx in &targets {
            self.module.instruments[idx] = Instrument::default();
        }
        self.module.modified = true;
        Ok(Json::obj(vec![
            (
                "removed",
                Json::Array(targets.iter().map(|&i| Json::int((i + 1) as i64)).collect()),
            ),
            (
                "removed_labels",
                Json::Array(names.into_iter().map(Json::str).collect()),
            ),
            (
                "skipped_empty",
                Json::Array(skipped.iter().map(|&i| Json::int((i + 1) as i64)).collect()),
            ),
            ("cleared", Json::int(targets.len() as i64)),
            (
                "note",
                Json::str("Samples, sample maps, envelopes and patches were cleared; pattern notes still reference these instrument numbers."),
            ),
        ]))
    }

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
        let max_slices = args
            .get("max_slices")
            .and_then(Json::as_usize)
            .unwrap_or(16)
            .clamp(2, MAX_SAMPLES_PER_INSTRUMENT.min(16));
        let mut pcm = source.data.clone();
        if region_start > 0 || region_end < len {
            pcm.crop(region_start, region_end);
        }
        let native_rate = crate::sample_edit::sample_native_rate(source.rel_note, source.finetune);
        let mut transients = crate::sample_edit::detect_transients(&pcm, native_rate);
        if transients.is_empty() {
            return Err("no transients detected in this sample region".into());
        }
        if transients.len() > max_slices - 1 {
            transients.sort_by(|a, b| {
                b.strength
                    .partial_cmp(&a.strength)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            transients.truncate(max_slices - 1);
            transients.sort_by_key(|t| t.frame);
        }
        let threshold = (pcm.peak() * 0.002).max(1e-6);
        let leading_silent = transients.first().is_some_and(|t| {
            let channels = pcm.channels();
            let end = (t.frame * channels).min(pcm.raw().len());
            pcm.raw()[..end].iter().all(|v| v.abs() <= threshold)
        });
        let mut bounds: Vec<usize> = Vec::with_capacity(transients.len() + 2);
        if leading_silent {
            bounds.push(transients[0].frame);
            transients.remove(0);
        } else {
            bounds.push(0);
        }
        for t in transients {
            if t.frame > *bounds.last().unwrap_or(&0) && t.frame < pcm.frames() {
                bounds.push(t.frame);
            }
        }
        bounds.push(pcm.frames());
        let slice_count = bounds.len().saturating_sub(1);
        if slice_count < 2 {
            return Err("no usable transients found (need at least two slices)".into());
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

        let base = if !source.name.trim().is_empty() {
            source.name.trim().to_string()
        } else if !source_ins_name.trim().is_empty() {
            source_ins_name.trim().to_string()
        } else {
            "Sample".to_string()
        };
        let base_short: String = base.chars().take(16).collect();
        let mut slices: Vec<Sample> = Vec::with_capacity(slice_count);
        let mut slice_json = Vec::with_capacity(slice_count);
        for i in 0..slice_count {
            let (a, b) = (bounds[i], bounds[i + 1]);
            let mut data = pcm.clone();
            data.crop(a, b);
            let name: String = format!("{base_short} {:02}", i + 1)
                .chars()
                .take(22)
                .collect();
            let frames = data.frames();
            let rel_note = source.rel_note.saturating_sub(i as i8);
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

    // -----------------------------------------------------------------
    // MIDI export
    // -----------------------------------------------------------------

    pub(crate) fn export_midi(&mut self, args: &Json) -> Result<Json, String> {
        let path_str = args
            .get("path")
            .and_then(Json::as_str)
            .ok_or("missing 'path'")?;
        let path = PathBuf::from(path_str);
        let parse_channels = |args: &Json| -> Result<Option<Vec<usize>>, String> {
            if let Some(arr) = args.get("channels").and_then(Json::as_array) {
                let mut list = Vec::with_capacity(arr.len());
                for (i, item) in arr.iter().enumerate() {
                    let ch = item
                        .as_usize()
                        .ok_or_else(|| format!("channels[{i}] must be a 0-based integer"))?;
                    if ch >= self.module.channels {
                        return Err(format!(
                            "channel {ch} out of range (song has {} channels)",
                            self.module.channels
                        ));
                    }
                    list.push(ch);
                }
                Ok(Some(list))
            } else {
                Ok(None)
            }
        };
        let scope_name = args
            .get("scope")
            .and_then(Json::as_str)
            .unwrap_or("song")
            .trim()
            .to_ascii_lowercase();
        let (scope, channels) = match scope_name.as_str() {
            "song" => (MidiExportScope::Song, parse_channels(args)?),
            "pattern" => {
                let pattern = args.get("pattern").and_then(Json::as_usize).unwrap_or(0);
                if pattern >= self.module.patterns.len() {
                    return Err(format!(
                        "pattern {pattern} not found (song has {} patterns)",
                        self.module.patterns.len()
                    ));
                }
                (MidiExportScope::Pattern { pattern }, parse_channels(args)?)
            }
            "selection" => {
                let pattern = args.get("pattern").and_then(Json::as_usize).unwrap_or(0);
                let Some(pat) = self.module.patterns.get(pattern) else {
                    return Err(format!(
                        "pattern {pattern} not found (song has {} patterns)",
                        self.module.patterns.len()
                    ));
                };
                let row_start = args.get("row_start").and_then(Json::as_usize).unwrap_or(0);
                let row_end = args
                    .get("row_end")
                    .and_then(Json::as_usize)
                    .unwrap_or(pat.rows);
                if row_start >= row_end || row_end > pat.rows {
                    return Err(format!(
                        "selection rows [{row_start},{row_end}) are invalid for pattern {pattern} ({} rows)",
                        pat.rows
                    ));
                }
                let sel_channels = match parse_channels(args)? {
                    Some(list) => list,
                    None => (0..self.module.channels.min(MAX_CHANNELS)).collect(),
                };
                if sel_channels.is_empty() {
                    return Err("selection MIDI export needs at least one channel".into());
                }
                (
                    MidiExportScope::Selection {
                        pattern,
                        row_start,
                        row_end,
                        channels: sel_channels,
                    },
                    None,
                )
            }
            other => {
                return Err(format!(
                    "unknown MIDI scope '{other}' (use 'song', 'pattern', or 'selection')"
                ))
            }
        };
        let bpm = match args.get("bpm") {
            Some(v) => {
                let b = v.as_u64().ok_or("'bpm' must be an integer 32..255")?;
                if !(32..=255).contains(&b) {
                    return Err("'bpm' must be in 32..=255".into());
                }
                Some(b as u16)
            }
            None => None,
        };
        let res = write_midi(
            &self.module,
            &MidiExportOptions {
                channels,
                bpm,
                scope,
            },
        )?;
        crate::write_file_atomic(&path, &res.bytes)
            .map_err(|e| format!("cannot write MIDI file: {e}"))?;
        let mut fields = match export_to_json(&res) {
            Json::Object(pairs) => pairs,
            _ => Vec::new(),
        };
        fields.push((
            "exported".to_string(),
            Json::str(path.to_string_lossy().to_string()),
        ));
        Ok(Json::Object(fields))
    }

    // -----------------------------------------------------------------
    // Channel routing, send buses, ducking, automation & macros
    // -----------------------------------------------------------------

    /// JSON summary shared by get_routing and the setter tools.
    pub(crate) fn routing_json(&self) -> Json {
        let m = &self.module;
        let ch_count = m.channels.clamp(1, MAX_CHANNELS);
        let channels: Vec<Json> = (0..ch_count)
            .map(|ch| {
                let d = m.channel_duck[ch].sanitized();
                let src = d.source_channel(ch_count);
                Json::obj(vec![
                    ("ch", Json::int(ch as i64)),
                    ("send_a", Json::int(m.channel_send_a[ch] as i64)),
                    ("send_b", Json::int(m.channel_send_b[ch] as i64)),
                    ("filter", Json::int(m.channel_filter[ch] as i64)),
                    (
                        "duck_source",
                        src.map(|s| Json::int(s as i64)).unwrap_or(Json::Null),
                    ),
                    ("duck_depth", Json::int(d.depth as i64)),
                    ("duck_release_ms", Json::int(d.release_ms as i64)),
                ])
            })
            .collect();
        let delay = m.send_buses.delay.sanitized();
        let reverb = m.send_buses.reverb.sanitized();
        let delay_eff_ms = if delay.sync {
            crate::master_fx::synced_delay_ms(delay.div, m.bpm).round()
        } else {
            delay.ms as f32
        };
        let buses = Json::obj(vec![
            (
                "delay",
                Json::obj(vec![
                    ("enabled", Json::Bool(delay.enabled)),
                    ("sync", Json::Bool(delay.sync)),
                    ("div", Json::int(delay.div as i64)),
                    ("ms", Json::int(delay.ms as i64)),
                    ("effective_ms", Json::int(delay_eff_ms.round() as i64)),
                    ("feedback", Json::int(delay.feedback as i64)),
                    ("tone", Json::int(delay.tone as i64)),
                    ("return_level", Json::int(delay.return_level as i64)),
                ]),
            ),
            (
                "reverb",
                Json::obj(vec![
                    ("enabled", Json::Bool(reverb.enabled)),
                    ("size", Json::int(reverb.size as i64)),
                    ("damp", Json::int(reverb.damp as i64)),
                    ("predelay", Json::int(reverb.predelay as i64)),
                    ("return_level", Json::int(reverb.return_level as i64)),
                ]),
            ),
        ]);
        let automation: Vec<Json> = m
            .automation
            .iter()
            .map(|lane| {
                Json::obj(vec![
                    ("ch", Json::int(lane.channel as i64)),
                    ("param", Json::str(automation_param_name(lane.param))),
                    (
                        "points",
                        Json::Array(
                            lane.points
                                .iter()
                                .map(|p| {
                                    Json::obj(vec![
                                        ("row", Json::int(p.row as i64)),
                                        ("value", Json::int(p.value as i64)),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect();
        let macros: Vec<Json> = m
            .macros
            .iter()
            .enumerate()
            .map(|(i, mac)| {
                let t = mac.target.sanitized();
                Json::obj(vec![
                    ("index", Json::int(i as i64)),
                    ("value", Json::int(mac.value.min(100) as i64)),
                    ("target", Json::str(macro_target_string(t))),
                    ("target_kind", Json::str(macro_kind_name(t.kind))),
                    ("target_index", Json::int(t.index as i64)),
                    ("target_label", Json::str(t.label())),
                ])
            })
            .collect();
        let midi_map: Vec<Json> = m
            .midi_map
            .iter()
            .map(|map| {
                let t = map.target.sanitized();
                let target = match t {
                    crate::model::MidiTarget::MasterFx(k) => format!("mfx:{k}"),
                    crate::model::MidiTarget::Macro(i) => format!("macro:{i}"),
                };
                Json::obj(vec![
                    ("channel", Json::int(map.channel as i64)),
                    ("controller", Json::int(map.controller as i64)),
                    ("target", Json::str(target)),
                ])
            })
            .collect();
        Json::obj(vec![
            ("channels", Json::Array(channels)),
            ("buses", buses),
            ("automation", Json::Array(automation)),
            ("macros", Json::Array(macros)),
            ("midi_map", Json::Array(midi_map)),
            (
                "note",
                Json::str(
                    "Channel indices are 0-based. send_a/send_b/filter/duck_depth are 0..100; filter 100 = open; duck_source null = off; release in ms. Automation points use absolute song rows and hold first/last values. Macro target strings: none, mfx:0..11, send_a:ch, send_b:ch, filter:ch, return:0|1, duck:ch.",
                ),
            ),
        ])
    }

    pub(crate) fn get_routing(&self, _args: &Json) -> Result<Json, String> {
        Ok(self.routing_json())
    }

    pub(crate) fn set_routing(&mut self, args: &Json) -> Result<Json, String> {
        let mut next = self.module.clone();
        let ch_count = next.channels.clamp(1, MAX_CHANNELS);
        let mut touched = false;

        if let Some(value) = args.get("channels") {
            let list = value
                .as_array()
                .ok_or("'channels' must be an array of channel objects")?;
            for item in list {
                let ch = item
                    .get("ch")
                    .and_then(Json::as_usize)
                    .ok_or("each channel entry needs 0-based 'ch'")?;
                if ch >= ch_count {
                    return Err(format!(
                        "channel {ch} out of range (song has {ch_count} channels)"
                    ));
                }
                if let Some(v) = item.get("send_a").and_then(Json::as_i64) {
                    next.channel_send_a[ch] = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = item.get("send_b").and_then(Json::as_i64) {
                    next.channel_send_b[ch] = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = item.get("filter").and_then(Json::as_i64) {
                    next.channel_filter[ch] = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = item.get("duck_source") {
                    let src = if v
                        .as_str()
                        .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "off" | "none"))
                    {
                        DUCK_OFF
                    } else if let Some(n) = v.as_i64() {
                        if n < 0 {
                            DUCK_OFF
                        } else if (n as usize) < ch_count {
                            n as u8
                        } else {
                            return Err(format!(
                                "duck_source {n} out of range (use -1/'off' or 0..{})",
                                ch_count - 1
                            ));
                        }
                    } else {
                        return Err("duck_source must be a channel number, -1 or 'off'".into());
                    };
                    next.channel_duck[ch].source = src;
                    touched = true;
                }
                if let Some(v) = item.get("duck_depth").and_then(Json::as_i64) {
                    next.channel_duck[ch].depth = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = item.get("duck_release").and_then(Json::as_i64) {
                    next.channel_duck[ch].release_ms = v.clamp(10, 2000) as u16;
                    touched = true;
                }
            }
        }

        if let Some(buses) = args.get("buses") {
            if let Some(delay) = buses.get("delay") {
                if let Some(v) = delay.get("enabled").and_then(Json::as_bool) {
                    next.send_buses.delay.enabled = v;
                    touched = true;
                }
                if let Some(v) = delay.get("sync").and_then(Json::as_bool) {
                    next.send_buses.delay.sync = v;
                    touched = true;
                }
                if let Some(v) = delay.get("div").and_then(Json::as_i64) {
                    next.send_buses.delay.div = v.clamp(0, 5) as u8;
                    touched = true;
                }
                if let Some(v) = delay.get("ms").and_then(Json::as_i64) {
                    next.send_buses.delay.ms = v.clamp(40, 1500) as u16;
                    touched = true;
                }
                if let Some(v) = delay.get("feedback").and_then(Json::as_i64) {
                    next.send_buses.delay.feedback = v.clamp(0, 92) as u8;
                    touched = true;
                }
                if let Some(v) = delay.get("tone").and_then(Json::as_i64) {
                    next.send_buses.delay.tone = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = delay.get("return_level").and_then(Json::as_i64) {
                    next.send_buses.delay.return_level = v.clamp(0, 100) as u8;
                    touched = true;
                }
            }
            if let Some(reverb) = buses.get("reverb") {
                if let Some(v) = reverb.get("enabled").and_then(Json::as_bool) {
                    next.send_buses.reverb.enabled = v;
                    touched = true;
                }
                if let Some(v) = reverb.get("size").and_then(Json::as_i64) {
                    next.send_buses.reverb.size = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = reverb.get("damp").and_then(Json::as_i64) {
                    next.send_buses.reverb.damp = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = reverb.get("predelay").and_then(Json::as_i64) {
                    next.send_buses.reverb.predelay = v.clamp(0, 80) as u8;
                    touched = true;
                }
                if let Some(v) = reverb.get("return_level").and_then(Json::as_i64) {
                    next.send_buses.reverb.return_level = v.clamp(0, 100) as u8;
                    touched = true;
                }
            }
        }

        if let Some(value) = args.get("macros") {
            let list = value
                .as_array()
                .ok_or("'macros' must be an array of macro objects")?;
            for item in list {
                let idx = item
                    .get("index")
                    .and_then(Json::as_usize)
                    .ok_or("each macro entry needs 0-based 'index'")?;
                if idx >= MAX_MACROS {
                    return Err(format!(
                        "macro index {idx} out of range (0..{})",
                        MAX_MACROS - 1
                    ));
                }
                let old = next.macros[idx];
                let mut new_target = old.target.sanitized();
                if let Some(t) = item.get("target") {
                    let s = t.as_str().ok_or("macro 'target' must be a string")?;
                    new_target = parse_macro_target(s)?;
                } else if let Some(k) = item.get("target_kind") {
                    let s = k.as_str().ok_or("macro 'target_kind' must be a string")?;
                    let kind = parse_macro_kind(s)?;
                    let index = item
                        .get("target_index")
                        .and_then(Json::as_usize)
                        .unwrap_or(0);
                    if index >= kind.target_count() {
                        return Err(format!(
                            "target_index {index} out of range for {} (0..{})",
                            kind.label(),
                            kind.target_count().saturating_sub(1)
                        ));
                    }
                    new_target = MacroTarget {
                        kind,
                        index: index as u8,
                    };
                }
                let new_value = item
                    .get("value")
                    .map(|v| {
                        v.as_i64()
                            .map(|n| n.clamp(0, 100) as u8)
                            .ok_or("macro 'value' must be a number".to_string())
                    })
                    .transpose()?;
                let mut updated = old;
                updated.target = new_target;
                if let Some(v) = new_value {
                    updated.value = v;
                }
                if updated != old {
                    next.macros[idx] = updated;
                    next.apply_macro(idx);
                    touched = true;
                }
            }
        }

        if !touched {
            return Err(
                "set_routing: provide at least one of 'channels', 'buses' or 'macros'".into(),
            );
        }
        next.sanitize();
        self.push_undo("AI: set routing");
        next.modified = true;
        self.module = next;
        Ok(self.routing_json())
    }

    pub(crate) fn set_automation(&mut self, args: &Json) -> Result<Json, String> {
        let mut next = self.module.clone();
        let ch_count = next.channels.clamp(1, MAX_CHANNELS);
        let clear = args.get("clear").and_then(Json::as_bool).unwrap_or(false);
        let replace = args.get("replace").and_then(Json::as_bool).unwrap_or(false);
        let mut touched = false;
        if clear || replace {
            next.automation.clear();
            touched = true;
        }
        if let Some(value) = args.get("lanes") {
            let list = value
                .as_array()
                .ok_or("'lanes' must be an array of automation lane objects")?;
            for item in list {
                let ch = item
                    .get("ch")
                    .and_then(Json::as_usize)
                    .ok_or("each lane needs 0-based 'ch'")?;
                if ch >= ch_count {
                    return Err(format!(
                        "lane channel {ch} out of range (song has {ch_count} channels)"
                    ));
                }
                let param_str = item
                    .get("param")
                    .and_then(Json::as_str)
                    .ok_or("each lane needs 'param' (volume|pan|filter|pwm)")?;
                let param = parse_automation_param(param_str)?;
                let pts = item
                    .get("points")
                    .and_then(Json::as_array)
                    .ok_or("each lane needs a 'points' array")?;
                if pts.len() > MAX_AUTOMATION_POINTS {
                    return Err(format!(
                        "too many automation points ({} > {MAX_AUTOMATION_POINTS})",
                        pts.len()
                    ));
                }
                let mut points = Vec::with_capacity(pts.len());
                for p in pts {
                    let (row_v, val_v) = if let Some(pair) = p.as_array() {
                        if pair.len() != 2 {
                            return Err("point arrays must be [row, value]".into());
                        }
                        (&pair[0], &pair[1])
                    } else {
                        if let Some(v) = p.get("row") {
                            let val = p.get("value").ok_or("point needs 'value'")?;
                            (v, val)
                        } else {
                            return Err("points must be [row, value] or {row, value}".into());
                        }
                    };
                    let row = row_v
                        .as_u64()
                        .filter(|&r| r <= u32::MAX as u64)
                        .ok_or("point row must be 0..4294967295")?;
                    let raw = val_v
                        .as_i64()
                        .ok_or("point value must be a number 0..100")?;
                    if !(0..=100).contains(&raw) {
                        return Err(format!("point value {raw} out of range 0..100"));
                    }
                    points.push(AutomationPoint {
                        row: row as u32,
                        value: raw as u8,
                    });
                }
                let lane = AutomationLane {
                    channel: ch as u8,
                    param,
                    points,
                }
                .sanitized();
                if let Some(existing) = next
                    .automation
                    .iter_mut()
                    .find(|l| l.channel == lane.channel && l.param == lane.param)
                {
                    *existing = lane;
                } else {
                    if next.automation.len() >= MAX_AUTOMATION_LANES {
                        return Err(format!(
                            "automation lane limit reached ({MAX_AUTOMATION_LANES})"
                        ));
                    }
                    next.automation.push(lane);
                }
                touched = true;
            }
        }
        if !touched {
            return Err("set_automation: provide 'lanes' and/or clear/replace".into());
        }
        next.sanitize();
        self.push_undo("AI: set automation");
        next.modified = true;
        self.module = next;
        Ok(self.routing_json())
    }
}

fn automation_param_name(p: AutomationParam) -> &'static str {
    match p {
        AutomationParam::Volume => "volume",
        AutomationParam::Pan => "pan",
        AutomationParam::Filter => "filter",
        AutomationParam::Pwm => "pwm",
    }
}

fn parse_automation_param(s: &str) -> Result<AutomationParam, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "volume" | "vol" => Ok(AutomationParam::Volume),
        "pan" | "panning" => Ok(AutomationParam::Pan),
        "filter" | "lpf" | "cutoff" => Ok(AutomationParam::Filter),
        "pwm" | "pulse" | "pulse_width" => Ok(AutomationParam::Pwm),
        other => Err(format!(
            "unknown automation param '{other}' (use volume|pan|filter|pwm)"
        )),
    }
}

fn macro_kind_name(kind: MacroTargetKind) -> &'static str {
    match kind {
        MacroTargetKind::None => "none",
        MacroTargetKind::MasterFx => "mfx",
        MacroTargetKind::SendA => "send_a",
        MacroTargetKind::SendB => "send_b",
        MacroTargetKind::ChannelFilter => "filter",
        MacroTargetKind::BusReturn => "return",
        MacroTargetKind::DuckDepth => "duck",
    }
}

fn parse_macro_kind(s: &str) -> Result<MacroTargetKind, String> {
    match s.trim().to_ascii_lowercase().replace('-', "_").as_str() {
        "none" => Ok(MacroTargetKind::None),
        "mfx" | "masterfx" | "master_fx" => Ok(MacroTargetKind::MasterFx),
        "send_a" | "senda" => Ok(MacroTargetKind::SendA),
        "send_b" | "sendb" => Ok(MacroTargetKind::SendB),
        "filter" | "channel_filter" | "chipfilter" | "ch_filter" => {
            Ok(MacroTargetKind::ChannelFilter)
        }
        "return" | "bus_return" | "busreturn" | "bus" => Ok(MacroTargetKind::BusReturn),
        "duck" | "duck_depth" | "duckdepth" => Ok(MacroTargetKind::DuckDepth),
        other => Err(format!(
            "unknown macro target kind '{other}' (use none|mfx|send_a|send_b|filter|return|duck)"
        )),
    }
}

fn macro_target_string(t: MacroTarget) -> String {
    let t = t.sanitized();
    match t.kind {
        MacroTargetKind::None => "none".to_string(),
        MacroTargetKind::MasterFx => format!("mfx:{}", t.index),
        MacroTargetKind::SendA => format!("send_a:{}", t.index),
        MacroTargetKind::SendB => format!("send_b:{}", t.index),
        MacroTargetKind::ChannelFilter => format!("filter:{}", t.index),
        MacroTargetKind::BusReturn => format!("return:{}", t.index),
        MacroTargetKind::DuckDepth => format!("duck:{}", t.index),
    }
}

fn parse_macro_target(s: &str) -> Result<MacroTarget, String> {
    let raw = s.trim().to_ascii_lowercase();
    if raw.is_empty() || raw == "none" {
        return Ok(MacroTarget::default());
    }
    let (kind_s, idx_s) = raw
        .split_once(':')
        .or_else(|| raw.split_once(' '))
        .ok_or_else(|| {
            format!("invalid macro target '{s}' (use e.g. mfx:11, send_a:0, return:1)")
        })?;
    let kind = parse_macro_kind(kind_s)?;
    let index = idx_s
        .trim()
        .parse::<usize>()
        .map_err(|_| format!("invalid target index in macro target '{s}'"))?;
    if kind == MacroTargetKind::None {
        return Ok(MacroTarget::default());
    }
    if index >= kind.target_count() {
        return Err(format!(
            "target index {index} out of range for {} (0..{})",
            kind.label(),
            kind.target_count().saturating_sub(1)
        ));
    }
    Ok(MacroTarget {
        kind,
        index: index as u8,
    })
}

fn nominal_orders_seconds(module: &Module, orders: &[u16]) -> f64 {
    let bpm = module.bpm.clamp(32, 255) as f64;
    let speed = module.speed.clamp(1, 31) as f64;
    let row_s = speed * 2.5 / bpm;
    orders
        .iter()
        .map(|&p| {
            module
                .pattern_at(p as usize)
                .map(|pat| pat.rows as f64 * row_s)
                .unwrap_or(0.0)
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Json;
    use crate::model::{Cell, Pattern, Pcm};

    fn jf(j: &Json, key: &str) -> f64 {
        j.get(key).and_then(Json::as_f64).unwrap_or(f64::NAN)
    }

    fn demo_session() -> AgentSession {
        let mut s = AgentSession::from_new_song(4);
        s.call_tool(
            "set_song_meta",
            &Json::parse(r#"{"name":"Pro Tools","bpm":120,"speed":6}"#).unwrap(),
        )
        .unwrap();
        s.call_tool(
            "set_instrument_synth",
            &Json::parse(r#"{"slot":1,"preset":"Saw Bass"}"#).unwrap(),
        )
        .unwrap();
        s.call_tool(
            "set_instrument_synth",
            &Json::parse(r#"{"slot":2,"preset":"Warm Pad"}"#).unwrap(),
        )
        .unwrap();
        s.call_tool(
            "set_pattern_notes",
            &Json::parse(
                r#"{"pattern":0,"events":[{"row":0,"ch":0,"note":"C-2","ins":1,"vol":40},{"row":0,"ch":1,"note":"C-4","ins":2,"vol":40},{"row":8,"ch":0,"note":"OFF"}]}"#,
            )
            .unwrap(),
        )
        .unwrap();
        s
    }

    #[test]
    fn analysis_tools_are_deterministic_read_only_and_return_feedback() {
        let mut s = demo_session();
        let undo_before = s.undo_depth();
        let mix = s
            .call_tool("analyze_mix", &Json::parse(r#"{"seconds":0.5}"#).unwrap())
            .unwrap();
        for key in [
            "peak_db",
            "true_peak_db",
            "rms_db",
            "crest_factor_db",
            "lufs_integrated",
            "lufs_momentary_max",
            "lufs_short_term_max",
            "stereo_correlation",
            "stereo_width",
            "spectral_centroid_hz",
            "spectral_rolloff85_hz",
            "spectral_flatness",
        ] {
            assert!(jf(&mix, key).is_finite(), "missing {key}: {mix:?}");
        }
        assert!(jf(&mix, "lufs_integrated") > -60.0);
        assert!(mix.get("bands_pct").and_then(|b| b.get("sub")).is_some());
        assert!(mix
            .get("clipping")
            .and_then(|c| c.get("raw_over_frames"))
            .is_some());
        let fb = mix.get("feedback").and_then(Json::as_array).unwrap();
        assert!(!fb.is_empty());
        let first = &fb[0];
        assert!(first.get("code").and_then(Json::as_str).is_some());
        assert!(first.get("severity").and_then(Json::as_str).is_some());
        assert!(first.get("message").and_then(Json::as_str).is_some());

        let spec = s
            .call_tool(
                "analyze_spectrum",
                &Json::parse(r#"{"seconds":0.5}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(
            spec.get("third_octave")
                .and_then(Json::as_array)
                .unwrap()
                .len(),
            30
        );
        assert!(
            spec.get("top_peaks")
                .and_then(Json::as_array)
                .unwrap()
                .len()
                <= 5
        );

        let mask = s
            .call_tool(
                "analyze_masking",
                &Json::parse(r#"{"seconds":0.4}"#).unwrap(),
            )
            .unwrap();
        assert!(mask.get("channels").and_then(Json::as_array).unwrap().len() >= 2);
        assert_eq!(mask.get("pairs").and_then(Json::as_array).unwrap().len(), 1);

        let clip = s
            .call_tool(
                "analyze_clipping",
                &Json::parse(r#"{"seconds":0.4}"#).unwrap(),
            )
            .unwrap();
        assert!(clip
            .get("clipping")
            .and_then(|c| c.get("limiter_hits"))
            .is_some());
        assert!(clip.get("raw_limiter_bypassed").is_some());

        let stems = s
            .call_tool("compare_stems", &Json::parse(r#"{"seconds":0.4}"#).unwrap())
            .unwrap();
        assert_eq!(
            stems
                .get("sum_vs_premaster")
                .and_then(|v| v.get("matches"))
                .and_then(Json::as_bool),
            Some(true),
            "{stems:?}"
        );
        assert!(stems.get("master_vs_premaster").is_some());
        assert!(!stems
            .get("stems")
            .and_then(Json::as_array)
            .unwrap()
            .is_empty());

        let arr = s
            .call_tool(
                "analyze_arrangement",
                &Json::parse(r#"{"seconds":0.5}"#).unwrap(),
            )
            .unwrap();
        let detail = arr.get("order_detail").and_then(Json::as_array).unwrap();
        assert_eq!(detail.len(), 1);
        assert_eq!(detail[0].get("notes").and_then(Json::as_i64), Some(2));

        let mixer = s.call_tool("get_mixer_state", &Json::obj(vec![])).unwrap();
        assert_eq!(
            mixer.get("limiter_enabled").and_then(Json::as_bool),
            Some(true)
        );
        let guide = s.call_tool("get_agent_guide", &Json::obj(vec![])).unwrap();
        assert!(
            guide
                .get("workflow")
                .and_then(Json::as_array)
                .unwrap()
                .len()
                >= 5
        );
        assert!(guide.get("rules").and_then(Json::as_array).unwrap().len() >= 5);
        assert!(guide
            .get("suggested_next")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap_or("").contains("analyze_mix")));
        assert_eq!(
            guide
                .get("current_state")
                .and_then(|c| c.get("notes"))
                .and_then(Json::as_i64),
            Some(2)
        );

        // Determinism and no undo/module side effects.
        let again = s
            .call_tool("analyze_mix", &Json::parse(r#"{"seconds":0.5}"#).unwrap())
            .unwrap();
        assert_eq!(mix.to_json_string(), again.to_json_string());
        assert_eq!(s.undo_depth(), undo_before);
    }

    #[test]
    fn groove_humanize_batch_and_arrangement_are_one_undo_each() {
        let mut s = demo_session();
        // Add a second pattern with notes on rows 0..8.
        s.call_tool(
            "create_pattern",
            &Json::parse(r#"{"add_to_order":false}"#).unwrap(),
        )
        .unwrap();
        s.call_tool(
            "set_pattern_notes",
            &Json::parse(
                r#"{"pattern":1,"events":[{"row":0,"ch":0,"note":"C-4","ins":1},{"row":1,"ch":0,"note":"C-4","ins":1},{"row":2,"ch":0,"note":"C-4","ins":1},{"row":3,"ch":0,"note":"C-4","ins":1}]}"#,
            )
            .unwrap(),
        )
        .unwrap();
        // Groove pattern 1: swing odd rows, accent every 4 rows, ghost rows 2 mod 4.
        let undo_before = s.undo_depth();
        let groove = s
            .call_tool(
                "transform_pattern",
                &Json::parse(
                    r#"{"pattern":1,"op":"groove","swing_ticks":2,"accent_every":4,"accent":8,"ghost_every":4,"ghost_offset":2,"ghost_vel":20}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(s.undo_depth(), undo_before + 1);
        assert_eq!(groove.get("delayed").and_then(Json::as_i64), Some(2));
        assert_eq!(groove.get("accented").and_then(Json::as_i64), Some(1));
        assert_eq!(groove.get("ghosted").and_then(Json::as_i64), Some(1));
        let p = &s.module.patterns[1];
        assert_eq!(p.get(1, 0, 4).effect, crate::model::FX_EXTENDED);
        assert_eq!(p.get(1, 0, 4).param, 0xD2);
        assert_eq!(p.get(0, 0, 4).volume, 0x10 + 64); // 56 + 8 clamped to 64
        assert_eq!(p.get(2, 0, 4).volume, 0x10 + 20);

        // Humanize timing uses EDx, and pan_jitter uses 8xx when free.
        let hum = s
            .call_tool(
                "transform_pattern",
                &Json::parse(r#"{"pattern":0,"op":"humanize","amount":1,"timing":15,"seed":7}"#)
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(hum.get("timing_skipped").and_then(Json::as_i64), Some(0));
        assert!(hum.get("delayed").and_then(Json::as_i64).unwrap() > 0);
        let pan = s
            .call_tool(
                "transform_pattern",
                &Json::parse(
                    r#"{"pattern":0,"op":"humanize","amount":1,"pan_jitter":32,"seed":7}"#,
                )
                .unwrap(),
            )
            .unwrap();
        // Row 0/1 cells already got EDx from the timing humanize, so panning
        // can only land on cells whose effect column is free.
        assert!(pan.get("pan_applied").and_then(Json::as_i64).is_some());

        // Batch transpose both patterns as a single undo step.
        let undo_mid = s.undo_depth();
        let batch = s
            .call_tool(
                "batch_transform",
                &Json::parse(
                    r#"{"patterns":[0,1],"op":"transpose","semitones":12,"snap_to_scale":false}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(batch.get("pattern_count").and_then(Json::as_i64), Some(2));
        assert_eq!(s.undo_depth(), undo_mid + 1);
        let n0: Vec<u8> = (0..4)
            .map(|r| s.module.patterns[0].get(r, 0, 4).note)
            .filter(|&n| (1..=96).contains(&n))
            .collect();
        let n1: Vec<u8> = (0..4)
            .map(|r| s.module.patterns[1].get(r, 0, 4).note)
            .filter(|&n| (1..=96).contains(&n))
            .collect();
        assert!(n0.iter().all(|&n| n == 25 + 12), "{n0:?}");
        assert!(n1.iter().all(|&n| n == 49 + 12), "{n1:?}");
        s.call_tool("undo", &Json::obj(vec![])).unwrap();
        assert_eq!(s.module.patterns[1].get(0, 0, 4).note, 49);
        assert_eq!(s.module.patterns[0].get(0, 0, 4).note, 25);

        // Arrangement build + lane-preserving repeat + move/reverse/remove.
        let arr = s
            .call_tool(
                "arrange_song",
                &Json::parse(r#"{"sections":[{"pattern":0,"repeats":2},{"pattern":1}]}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(arr.get("orders").and_then(Json::as_array).unwrap().len(), 3);
        assert_eq!(s.module.orders, vec![0, 0, 1]);
        s.call_tool(
            "set_matrix_slot",
            &Json::parse(r#"{"slot":0,"lanes":[{"ch":1,"ref":"off"}]}"#).unwrap(),
        )
        .unwrap();
        let rep = s
            .call_tool(
                "edit_arrangement",
                &Json::parse(r#"{"op":"repeat","start":0,"end":1,"insert_at":1}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(rep.get("slots").and_then(Json::as_i64), Some(4));
        assert_eq!(s.module.orders, vec![0, 0, 0, 1]);
        assert_eq!(s.module.lane_ref(1, 1), LaneRef::Off);
        let rev = s
            .call_tool(
                "edit_arrangement",
                &Json::parse(r#"{"op":"reverse","start":1,"end":4}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(rev.get("orders").unwrap().to_json_string(), "[0,1,0,0]");
        let mv = s
            .call_tool(
                "edit_arrangement",
                &Json::parse(r#"{"op":"move","start":0,"end":1,"to":3}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(mv.get("orders").unwrap().to_json_string(), "[1,0,0,0]");
        let rm = s
            .call_tool(
                "edit_arrangement",
                &Json::parse(r#"{"op":"remove","start":0,"end":2}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(rm.get("slots").and_then(Json::as_i64), Some(2));
        let undo = s.undo_depth();
        let err = s
            .call_tool(
                "edit_arrangement",
                &Json::parse(r#"{"op":"remove","start":0,"end":2}"#).unwrap(),
            )
            .unwrap_err();
        assert!(err.contains("every order slot"), "{err}");
        assert_eq!(s.undo_depth(), undo, "invalid edit must not push undo");
        let _ = Pattern::new(4, 4);
        let _ = Cell::default();
    }

    fn stereo_pulse_sample() -> Sample {
        // 1000 frames silence, 700 frame tone, 3000 silence, 700 tone, 3000
        // silence, 700 tone, 800 tail. Stereo with a different right amplitude.
        let mut frames: Vec<(f32, f32)> = Vec::new();
        let segs = [
            (1000usize, 0.0f32),
            (700, 0.55),
            (3000, 0.0),
            (700, 0.35),
            (3000, 0.0),
            (700, 0.65),
            (800, 0.0),
        ];
        for (si, (len, amp)) in segs.iter().enumerate() {
            for i in 0..*len {
                if *amp == 0.0 {
                    frames.push((0.0, 0.0));
                } else {
                    let phase = 2.0 * std::f32::consts::PI * 440.0 * i as f32 / 44_100.0;
                    let s = phase.sin() * amp;
                    let side = if si % 2 == 1 { 0.02 } else { -0.02 };
                    frames.push((s + side, s - side));
                }
            }
        }
        let interleaved: Vec<f32> = frames.into_iter().flat_map(|(l, r)| [l, r]).collect();
        Sample {
            name: "Pulses".into(),
            data: Pcm::from_interleaved_stereo(interleaved),
            volume: 64,
            loop_type: LoopType::None,
            ..Sample::default()
        }
    }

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
}

#[cfg(test)]
mod schema_tests {
    use crate::agent_api::{is_read_only_tool, is_stateless_tool, tool_definitions};
    use crate::json::Json;

    #[test]
    fn new_tools_are_schema_listed_and_classified() {
        let defs = tool_definitions();
        let arr = defs.as_array().unwrap();
        let names: Vec<&str> = arr
            .iter()
            .filter_map(|t| t.get("name").and_then(Json::as_str))
            .collect();
        let mut uniq = names.clone();
        uniq.sort_unstable();
        uniq.dedup();
        assert_eq!(uniq.len(), names.len(), "duplicate tool names");
        assert!(
            arr.len() >= 60,
            "expected at least 60 tools, got {}",
            arr.len()
        );
        for name in [
            "get_agent_guide",
            "get_mixer_state",
            "analyze_mix",
            "analyze_spectrum",
            "analyze_masking",
            "analyze_clipping",
            "compare_stems",
            "analyze_arrangement",
            "batch_transform",
            "arrange_song",
            "edit_arrangement",
            "slice_sample",
            "render_to_sample",
            "remove_instruments",
            "export_midi",
            "get_routing",
            "set_routing",
            "set_automation",
            "write_track",
            "analyze_composition",
            "create_starter",
            "generate_drums",
            "get_grid",
        ] {
            assert!(names.contains(&name), "missing schema for {name}");
            assert!(
                arr.iter()
                    .find(|t| t.get("name").and_then(Json::as_str) == Some(name))
                    .and_then(|t| t.get("description"))
                    .and_then(Json::as_str)
                    .is_some_and(|d| !d.is_empty()),
                "empty description for {name}"
            );
        }
        for read in [
            "get_agent_guide",
            "get_mixer_state",
            "analyze_mix",
            "analyze_spectrum",
            "analyze_masking",
            "analyze_clipping",
            "compare_stems",
            "analyze_arrangement",
            "analyze_composition",
            "critique_song",
            "get_grid",
            "get_routing",
        ] {
            assert!(is_read_only_tool(read), "{read} should be read-only");
            assert!(is_stateless_tool(read), "{read} should be stateless");
        }
        for mutating in [
            "set_routing",
            "set_automation",
            "batch_transform",
            "transform_pattern",
            "arrange_song",
            "edit_arrangement",
            "slice_sample",
            "render_to_sample",
            "remove_instruments",
            "edit_sample",
            "write_track",
            "create_starter",
            "generate_drums",
        ] {
            assert!(
                !is_read_only_tool(mutating),
                "{mutating} must not be read-only"
            );
            assert!(!is_stateless_tool(mutating), "{mutating} must be stateful");
        }
        assert!(is_stateless_tool("export_midi"));
        assert!(!is_stateless_tool("save_song"));
    }

    #[test]
    fn routing_tools_validate_apply_in_one_undo_and_read_back() {
        let mut s = crate::agent_api::AgentSession::from_new_song(4);
        let before = s.undo_depth();
        let res = s
            .call_tool(
                "set_routing",
                &Json::parse(
                    r#"{"channels":[{"ch":1,"send_a":40,"send_b":25,"filter":60,"duck_source":0,"duck_depth":80,"duck_release":50}],"buses":{"delay":{"enabled":true,"sync":false,"ms":220,"feedback":50,"tone":70,"return_level":90},"reverb":{"size":75,"damp":40,"predelay":20,"return_level":60}},"macros":[{"index":0,"value":50,"target":"mfx:11"},{"index":1,"value":30,"target":"send_a:2"},{"index":2,"value":100,"target":"send_b:0"}]}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(s.undo_depth(), before + 1);
        assert_eq!(s.module.channel_send_a[1], 40);
        assert_eq!(s.module.channel_send_b[1], 25);
        assert_eq!(s.module.channel_filter[1], 60);
        assert_eq!(s.module.channel_duck[1].source, 0);
        assert_eq!(s.module.channel_duck[1].depth, 80);
        assert_eq!(s.module.channel_duck[1].release_ms, 50);
        assert!(!s.module.send_buses.delay.sync);
        assert_eq!(s.module.send_buses.delay.ms, 220);
        assert_eq!(s.module.send_buses.reverb.size, 75);
        assert_eq!(s.module.master_fx.reverb_mix, 50);
        assert_eq!(s.module.channel_send_a[2], 30, "send_a macro applies");
        assert_eq!(s.module.channel_send_b[0], 100, "send_b macro applies");
        let ch1 = res
            .get("channels")
            .and_then(Json::as_array)
            .unwrap()
            .get(1)
            .unwrap();
        assert_eq!(ch1.get("send_a").and_then(Json::as_i64), Some(40));
        assert_eq!(ch1.get("duck_source").and_then(Json::as_i64), Some(0));
        let m0 = res
            .get("macros")
            .and_then(Json::as_array)
            .unwrap()
            .first()
            .unwrap();
        assert_eq!(m0.get("target").and_then(Json::as_str), Some("mfx:11"));

        // Automation: replace the volume lane deterministically.
        let before_auto = s.undo_depth();
        s.call_tool(
            "set_automation",
            &Json::parse(
                r#"{"replace":true,"lanes":[{"ch":1,"param":"volume","points":[[64,100],[0,20]]},{"ch":1,"param":"filter","points":[{"row":0,"value":100},{"row":32,"value":30}]}]}"#,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(s.undo_depth(), before_auto + 1);
        assert_eq!(s.module.automation.len(), 2);
        assert_eq!(s.module.automation[0].points[0].row, 0);
        assert_eq!(s.module.automation[0].points[0].value, 20);
        assert_eq!(s.module.automation[0].points[1].row, 64);
        assert_eq!(
            s.module.automation[1].param,
            crate::model::AutomationParam::Filter
        );
        let routing = s.call_tool("get_routing", &Json::obj(vec![])).unwrap();
        assert_eq!(
            routing
                .get("automation")
                .and_then(Json::as_array)
                .map(|a| a.len()),
            Some(2)
        );

        // Validation failures must not push undo or mutate the module.
        let undo_now = s.undo_depth();
        assert!(s
            .call_tool(
                "set_routing",
                &Json::parse(r#"{"channels":[{"ch":9,"send_a":50}]}"#).unwrap()
            )
            .is_err());
        assert!(s
            .call_tool(
                "set_routing",
                &Json::parse(r#"{"macros":[{"index":0,"target":"mfx:99"}]}"#).unwrap()
            )
            .is_err());
        assert!(s
            .call_tool(
                "set_automation",
                &Json::parse(r#"{"lanes":[{"ch":0,"param":"bogus","points":[[0,50]]}]}"#).unwrap()
            )
            .is_err());
        assert_eq!(s.undo_depth(), undo_now);
        assert_eq!(s.module.automation.len(), 2);

        // One undo reverts the whole automation edit.
        s.call_tool("undo", &Json::obj(vec![])).unwrap();
        assert!(s.module.automation.is_empty());
    }

    #[test]
    fn headless_mixer_state_persists_in_projects_and_resets_on_other_songs() {
        let mut s = crate::agent_api::AgentSession::from_new_song(4);
        let before = s.undo_depth();
        let res = s
            .call_tool(
                "set_mixer",
                &Json::parse(
                    r#"{"master_volume":70,"limiter_enabled":false,"limiter_ceiling_db":-3.0,"channels":[{"ch":1,"volume":140,"pan":40,"width":160,"mute":true,"solo":false}]}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(s.undo_depth(), before + 1);
        assert_eq!(res.get("master_volume").and_then(Json::as_i64), Some(70));
        assert_eq!(
            res.get("limiter_enabled").and_then(Json::as_bool),
            Some(false)
        );
        assert!(
            res.get("limiter_ceiling_db")
                .and_then(Json::as_f64)
                .unwrap()
                < -2.9
        );
        let ch1 = res.get("channels").and_then(Json::as_array).unwrap()[1].clone();
        assert_eq!(ch1.get("volume").and_then(Json::as_i64), Some(140));
        assert_eq!(ch1.get("pan").and_then(Json::as_i64), Some(40));
        assert_eq!(ch1.get("width").and_then(Json::as_i64), Some(160));
        assert_eq!(ch1.get("mute").and_then(Json::as_bool), Some(true));
        assert_eq!(s.module.mixer.master_volume, 70);
        assert_eq!(s.module.mixer.channel_volume[1], 140);
        assert!(s.module.mixer.mute[1]);
        assert!(!s.module.mixer.limiter_enabled);
        assert_eq!(s.mix.master_volume, 70);
        assert_eq!(s.mix.channel_volume[1], 140);
        assert!(!s.limiter_enabled);

        // Project saves the mixer/limiter; loading it fills a fresh session
        // (including the analysis mixer snapshot and limiter state).
        let dir = std::env::temp_dir();
        let project = dir.join(format!("loomtrak_mcp_mix_{}.loomtrak", std::process::id()));
        s.call_tool(
            "save_song",
            &Json::obj(vec![(
                "path",
                Json::str(project.to_string_lossy().to_string()),
            )]),
        )
        .unwrap();
        let mut t = crate::agent_api::AgentSession::from_new_song(2);
        t.call_tool(
            "load_song",
            &Json::obj(vec![(
                "path",
                Json::str(project.to_string_lossy().to_string()),
            )]),
        )
        .unwrap();
        assert_eq!(t.module.mixer.master_volume, 70);
        assert_eq!(t.module.mixer.channel_volume[1], 140);
        assert_eq!(t.module.mixer.channel_pan[1], 40);
        assert_eq!(t.module.mixer.channel_width[1], 160);
        assert!(t.module.mixer.mute[1]);
        assert!(!t.module.mixer.limiter_enabled);
        assert_eq!(
            t.mix,
            crate::engine::MixSnapshot::from_mixer_state(&t.module.mixer)
        );
        assert!(!t.limiter_enabled);
        let state = t.call_tool("get_mixer_state", &Json::obj(vec![])).unwrap();
        assert_eq!(state.get("master_volume").and_then(Json::as_i64), Some(70));
        assert_eq!(
            state.get("limiter_enabled").and_then(Json::as_bool),
            Some(false)
        );

        // Loading a plain XM (no MIXS) resets the session's mixer/limiter.
        let xm = dir.join(format!("loomtrak_mcp_mix_{}.xm", std::process::id()));
        crate::save_module(&xm, &crate::model::Module::new(4)).unwrap();
        t.call_tool(
            "load_song",
            &Json::obj(vec![("path", Json::str(xm.to_string_lossy().to_string()))]),
        )
        .unwrap();
        assert_eq!(t.module.mixer, crate::model::MixerState::default());
        assert_eq!(t.mix, crate::engine::MixSnapshot::default());
        assert!(t.limiter_enabled);
        let _ = std::fs::remove_file(&project);
        let _ = std::fs::remove_file(&xm);

        // Undo restores the previous stored mixer in a headless session.
        let mut u = crate::agent_api::AgentSession::from_new_song(2);
        u.call_tool(
            "set_mixer",
            &Json::parse(r#"{"master_volume":60}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(u.module.mixer.master_volume, 60);
        u.call_tool("undo", &Json::obj(vec![])).unwrap();
        assert_eq!(u.module.mixer.master_volume, 100);
        assert_eq!(u.mix.master_volume, 100);

        // Invalid channels fail without pushing undo or changing the mixer, and
        // live-only controls are reported clearly in headless mode.
        let undo_now = u.undo_depth();
        assert!(u
            .call_tool(
                "set_mixer",
                &Json::parse(r#"{"channels":[{"ch":9,"volume":50}]}"#).unwrap()
            )
            .is_err());
        assert_eq!(u.undo_depth(), undo_now);
        assert!(u
            .call_tool("set_mixer", &Json::parse(r#"{"swing":60}"#).unwrap())
            .is_err());
        assert_eq!(u.module.mixer, crate::model::MixerState::default());
    }
}
