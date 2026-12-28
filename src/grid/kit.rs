//! GRID setup: kits, SID kits, instrument groups and GRID/column installation.

use super::*;

/// Steps shown per GRID page (one 16-row bar).
pub const GRID_STEPS: usize = 16;
/// Default note written for every GRID step (C-4).
pub const GRID_NOTE: u8 = DEFAULT_GRID_NOTE;
/// Number of velocity/volume levels exposed per GRID step (1..=8).
pub const GRID_VEL_LEVELS: u8 = 8;
/// Instrument columns visible on the GRID screen at once.
pub const GRID_VISIBLE_COLS: usize = 10;
/// Instrument-picker rows visible in the GRID modal.
pub const GRID_PICKER_VISIBLE: usize = 12;

/// Minimum and maximum columns in a custom SID kit GRID.
pub const SID_KIT_MIN_COLUMNS: usize = 2;
pub const SID_KIT_MAX_COLUMNS: usize = 16;
/// Suggested root notes (XM note bytes) for SID kit columns.
pub const SID_ROOT_BASS: u8 = 37; // C-3
pub const SID_ROOT_MID: u8 = 49; // C-4
pub const SID_ROOT_HIGH: u8 = 61; // C-5

/// One curated ChipTune/SID kit shown in the GRID setup screen.
pub struct SidKitDef {
    pub name: &'static str,
    pub blurb: &'static str,
    /// `(Sound Lab preset name, suggested GRID column root note)`.
    pub presets: &'static [(&'static str, u8)],
}

/// Built-in SID kits: live Sound Lab SID instruments grouped into one
/// Instrument Group and a ready-to-play GRID. Four columns each fit the
/// GRID setup card row (four kits + the custom picker).
pub static SID_KITS: [SidKitDef; 4] = [
    SidKitDef {
        name: "CHIP CLASSIC",
        blurb: "pulse bass, lead, arp, snare, hat",
        presets: &[
            ("SID Bass", SID_ROOT_BASS),
            ("SID Lead", SID_ROOT_MID),
            ("SID Arp", SID_ROOT_HIGH),
            ("SID Snare", SID_ROOT_HIGH),
            ("SID Hi-Hat", SID_ROOT_HIGH),
        ],
    },
    SidKitDef {
        name: "CHIP DANCE",
        blurb: "sub bass, sync lead, arp, drums",
        presets: &[
            ("SID Sub Bass", SID_ROOT_BASS),
            ("SID Sync Lead", SID_ROOT_MID),
            ("SID Arp", SID_ROOT_HIGH),
            ("SID Pad", SID_ROOT_MID),
            ("SID Snare", SID_ROOT_HIGH),
            ("SID Noise Perc", SID_ROOT_HIGH),
        ],
    },
    SidKitDef {
        name: "CHIP MELODIC",
        blurb: "pulse bass, pluck, bell, pad",
        presets: &[
            ("SID Pulse Bass", SID_ROOT_BASS),
            ("SID Pluck", SID_ROOT_HIGH),
            ("SID Lead", SID_ROOT_MID),
            ("SID Bell", SID_ROOT_HIGH),
            ("SID Pad", SID_ROOT_MID),
            ("SID Chip Hit", SID_ROOT_HIGH),
        ],
    },
    SidKitDef {
        name: "C64 3-VOICE",
        blurb: "pulse bass, lead, chip drum",
        presets: &[
            ("SID Pulse Bass", SID_ROOT_BASS),
            ("SID Lead", SID_ROOT_MID),
            ("SID Chip Drum", SID_ROOT_HIGH),
        ],
    },
];

/// Global Sound Lab preset indices belonging to the ChipTune/SID model.
pub fn sid_preset_indices() -> Vec<usize> {
    crate::synth::presets_for_model(crate::synth::SoundModel::Sid)
}

/// Suggested GRID root note for a SID preset based on its name/role.
pub fn default_sid_root_note(preset_name: &str) -> u8 {
    let lower = preset_name.to_ascii_lowercase();
    if lower.contains("bass") {
        SID_ROOT_BASS
    } else if lower.contains("hi-hat")
        || lower.contains("hat")
        || lower.contains("snare")
        || lower.contains("perc")
        || lower.contains("drum")
        || lower.contains("chip hit")
        || lower.contains("arp")
        || lower.contains("bell")
        || lower.contains("chime")
        || lower.contains("pluck")
    {
        SID_ROOT_HIGH
    } else {
        SID_ROOT_MID
    }
}

fn find_sid_preset_by_name(name: &str) -> Option<usize> {
    let wanted = name.trim();
    sid_preset_indices().into_iter().find(|&idx| {
        crate::synth::preset_info(idx)
            .name
            .eq_ignore_ascii_case(wanted)
    })
}

fn grow_channels(module: &mut Module, need: usize) -> Result<(), String> {
    if need > MAX_CHANNELS {
        return Err(format!(
            "GRID needs {} channels, but the module limit is {}",
            need, MAX_CHANNELS
        ));
    }
    if need > module.channels {
        let old = module.channels;
        for pat in &mut module.patterns {
            pat.resize_channels(need, old);
        }
        module.channels = need;
        module.arranger_sync();
    }
    Ok(())
}

pub(crate) fn group_overlaps_instrument(
    group: &InstrumentGroup,
    start: usize,
    count: usize,
) -> bool {
    let end = start + count;
    let g_end = group.start.saturating_add(group.count);
    start < g_end && end > group.start
}

pub(crate) fn grid_layout(
    module: &Module,
    name: String,
    instruments: &[u8],
    base_channel: Option<usize>,
) -> Result<GridDevice, String> {
    let columns: Vec<u8> = instruments.to_vec();
    let n = columns.len();
    if n == 0 {
        return Err("Choose a non-empty instrument group for GRID".to_string());
    }
    if n > MAX_CHANNELS {
        return Err(format!(
            "GRID needs {n} channels, but the module limit is {MAX_CHANNELS}"
        ));
    }
    let base = base_channel.unwrap_or(module.channels);
    if base >= MAX_CHANNELS || base + n > MAX_CHANNELS {
        return Err(format!(
            "GRID needs {n} channels starting at CH{:02} (module limit CH{:02})",
            base + 1,
            MAX_CHANNELS
        ));
    }
    Ok(GridDevice {
        name,
        base_channel: base,
        columns,
        notes: vec![DEFAULT_GRID_NOTE; n],
        scale_root: 0,
        scale: 0,
    })
}

/// Channel span `(start, end)` covered by a GRID instrument.
pub fn grid_span(grid: &GridDevice) -> (usize, usize) {
    (grid.base_channel, grid.end_channel())
}

/// Distinct instrument slots (1-based) bound to a GRID's columns, in column
/// order. This is the GRID's sound palette and defines the paint choices.
pub fn palette_instruments(grid: &GridDevice) -> Vec<u8> {
    let max = MAX_INSTRUMENTS as u8;
    let mut out: Vec<u8> = Vec::new();
    for &ins in &grid.columns {
        if (1..=max).contains(&ins) && !out.contains(&ins) {
            out.push(ins);
        }
    }
    out
}

/// Instrument group a GRID was created from, if it still exists. Prefers a
/// same-named group, then the group containing the most GRID column
/// instruments (so regrouping/renaming keeps the palette linked).
pub fn source_instrument_group<'a>(
    module: &'a Module,
    grid: &GridDevice,
) -> Option<&'a InstrumentGroup> {
    let total = module.instruments.len().min(MAX_INSTRUMENTS).max(1);
    let mut best: Option<(bool, usize, &InstrumentGroup)> = None;
    for group in &module.instrument_groups {
        let start = group.start.min(total);
        let end = group.start.saturating_add(group.count).min(total);
        if end <= start {
            continue;
        }
        let overlap = grid
            .columns
            .iter()
            .filter(|&&ins| {
                let slot = (ins as usize).saturating_sub(1);
                ins > 0 && slot >= start && slot < end
            })
            .count();
        let name_match = group.name == grid.name;
        let candidate = (name_match, overlap);
        if candidate.1 == 0 {
            continue;
        }
        let better = match best {
            None => true,
            Some((best_name, best_overlap, _)) => {
                if candidate.1 != best_overlap {
                    candidate.1 > best_overlap
                } else {
                    candidate.0 && !best_name
                }
            }
        };
        if better {
            best = Some((candidate.0, candidate.1, group));
        }
    }
    best.map(|(_, _, group)| group)
}

/// Palette for a GRID: its column instruments plus every current member of
/// the instrument group the GRID was created from. Adding a new instrument to
/// that group makes it selectable in the right-click SOUND PALETTE without
/// rewriting existing GRID columns.
pub fn grid_palette_instruments(module: &Module, grid: &GridDevice) -> Vec<u8> {
    let mut out = palette_instruments(grid);
    if let Some(group) = source_instrument_group(module, grid) {
        let total = module.instruments.len().min(MAX_INSTRUMENTS).max(1);
        let start = group.start.min(total);
        let end = group.start.saturating_add(group.count).min(total);
        for slot in start..end {
            let ins = (slot + 1) as u8;
            if !out.contains(&ins) {
                out.push(ins);
            }
        }
    }
    out
}

/// Resolve the active paint instrument for a GRID: `selected` when it is still
/// part of the grid's palette, else the selected column's default instrument
/// (falling back to the first palette entry).
pub fn resolve_paint_instrument(
    module: &Module,
    grid: &GridDevice,
    selected: Option<u8>,
    col: usize,
) -> Option<u8> {
    let palette = grid_palette_instruments(module, grid);
    if let Some(ins) = selected {
        if palette.contains(&ins) {
            return Some(ins);
        }
    }
    grid.columns
        .get(col.min(grid.columns.len().saturating_sub(1)))
        .copied()
        .or_else(|| palette.first().copied())
}

/// Index of the first GRID instrument overlapping `[base, base + len)`.
pub fn overlapping_grid(
    module: &Module,
    base: usize,
    len: usize,
    skip: Option<usize>,
) -> Option<usize> {
    let end = base + len;
    module.grids.iter().enumerate().find_map(|(idx, grid)| {
        if Some(idx) == skip {
            return None;
        }
        let (g_start, g_end) = grid_span(grid);
        (base < g_end && end > g_start).then_some(idx)
    })
}

/// GRID instrument index at `channel`, if a channel belongs to any GRID.
pub fn grid_index_at_channel(module: &Module, channel: usize) -> Option<usize> {
    module
        .grids
        .iter()
        .position(|grid| grid.contains_channel(channel))
}

/// Index of the GRID instrument before/after `current` in channel order.
pub fn neighbor_grid(module: &Module, current: usize, delta: isize) -> Option<usize> {
    module.grids.get(current)?;
    let mut order: Vec<usize> = (0..module.grids.len()).collect();
    order.sort_by_key(|&idx| module.grids[idx].base_channel);
    let pos = order.iter().position(|&idx| idx == current)? as isize;
    let next = pos + delta;
    if next < 0 || next >= order.len() as isize {
        return None;
    }
    Some(order[next as usize])
}

pub(crate) fn install_grid(
    module: &mut Module,
    name: String,
    base_channel: usize,
    columns: Vec<u8>,
) -> Result<usize, String> {
    let n = columns.len();
    let need = base_channel + n;
    if let Some(other) = overlapping_grid(module, base_channel, n, None) {
        let existing = &module.grids[other];
        let (g_start, g_end) = grid_span(existing);
        return Err(format!(
            "GRID CH{:02}-CH{:02} overlaps GRID '{}' (CH{:02}-CH{:02})",
            base_channel + 1,
            need,
            existing.name,
            g_start + 1,
            g_end
        ));
    }
    // Non-destructive attach: only grow the channel list when the span runs
    // past the current end. Existing pattern cells, channel groups and
    // arranger lanes are left untouched.
    grow_channels(module, need)?;
    let idx = module.grids.len();
    // Give multi-column GRID instruments a collapsible Pattern-view group when
    // the span is free of existing channel groups. Single-channel GRIDs (such
    // as LOOM3 ACID) stay as plain standalone channels without an extra group
    // header lane. Existing groups are never trimmed or replaced.
    let overlaps_group = module.channel_groups.iter().any(|g| {
        let g_end = g.start.saturating_add(g.count);
        base_channel < g_end && need > g.start
    });
    let grid_name = name.clone();
    module.grids.push(GridDevice {
        name,
        base_channel,
        columns,
        notes: vec![DEFAULT_GRID_NOTE; n],
        scale_root: module.scale_root_pc(),
        scale: module.scale_idx() as u8,
    });
    if n > 1 && !overlaps_group && module.channel_groups.len() < MAX_CHANNEL_GROUPS {
        module.channel_groups.push(ChannelGroup {
            name: grid_name,
            start: base_channel,
            count: n,
            collapsed: false,
        });
        module.sanitize_channel_groups();
    }
    module.modified = true;
    Ok(idx)
}

/// Create a GRID instrument from a sidebar instrument group. The whole group
/// is one GRID instrument/unit; all members become columns in ascending slot
/// order (lowest slot leftmost) over a contiguous channel span starting at
/// `base_channel` (or appended at the end when `None`). Attaching never clears
/// existing pattern data, channel groups or arranger lanes; existing notes in
/// the span show up as steps. Spans must not overlap another GRID instrument.
pub fn create_from_instrument_group(
    module: &mut Module,
    group_idx: usize,
    base_channel: Option<usize>,
) -> Result<usize, String> {
    let group = module
        .instrument_groups
        .get(group_idx)
        .ok_or_else(|| "Instrument group not found".to_string())?
        .clone();
    let total = module.instruments.len().min(MAX_INSTRUMENTS).max(1);
    let start = group.start.min(total);
    let end = group.start.saturating_add(group.count).min(total);
    if end <= start {
        return Err("Instrument group is empty".to_string());
    }
    let instruments: Vec<u8> = (start..end).map(|i| (i + 1) as u8).collect();
    let layout = grid_layout(module, group.name.clone(), &instruments, base_channel)?;
    install_grid(module, layout.name, layout.base_channel, layout.columns)
}

fn kit_free_slot(module: &Module, kit_name: &str) -> Result<usize, String> {
    let total = module.instruments.len().min(MAX_INSTRUMENTS);
    if total < VOICE_COUNT {
        return Err(format!(
            "No {} free consecutive instrument slots for the {} kit",
            VOICE_COUNT, kit_name
        ));
    }
    for start in 0..=total - VOICE_COUNT {
        let empty = (start..start + VOICE_COUNT).all(|i| {
            module.instruments[i].is_unused_slot()
                && !module
                    .instrument_groups
                    .iter()
                    .any(|g| group_overlaps_instrument(g, i, 1))
        });
        if empty {
            return Ok(start);
        }
    }
    Err(format!(
        "No {} free consecutive instrument slots for the {} kit",
        VOICE_COUNT, kit_name
    ))
}

fn render_kit_instruments(module: &mut Module, kit_idx: usize, start: usize) {
    let kit = &KITS[kit_idx % KITS.len()];
    for voice in DrumVoice::ALL {
        let idx = start + voice.index();
        let sample = drumsynth::make_sample(voice, &kit.voices[voice.index()], kit.grit);
        let mut ins = Instrument::default();
        ins.name = format!("{} {}", kit.name, voice_display_name(voice));
        ins.sample_map = [0; 96];
        ins.samples.push(sample);
        module.instruments[idx] = ins;
    }
}

pub(crate) fn unique_instrument_group_name(module: &Module, base: &str) -> String {
    let taken = |name: &str| {
        module
            .instrument_groups
            .iter()
            .any(|g| g.name.eq_ignore_ascii_case(name))
            || module
                .channel_groups
                .iter()
                .any(|g| g.name.eq_ignore_ascii_case(name))
    };
    if !taken(base) {
        return base.to_string();
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{base} {n}");
        if !taken(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// Create only the ten built-in kit instruments and their sidebar instrument
/// group in free slots (no GRID device, channels or channel group). Used by
/// the INSTRUMENTS list **+** chooser.
pub fn create_instruments_from_kit(
    module: &mut Module,
    kit_idx: usize,
) -> Result<(String, usize, usize), String> {
    let kit = &KITS[kit_idx % KITS.len()];
    let start = kit_free_slot(module, kit.name)?;
    let group_name = unique_instrument_group_name(module, kit.name);
    render_kit_instruments(module, kit_idx, start);
    module.instrument_groups.push(InstrumentGroup {
        name: group_name.clone(),
        start,
        count: VOICE_COUNT,
        collapsed: false,
    });
    module.sanitize_instrument_groups();
    module.modified = true;
    Ok((group_name, start, VOICE_COUNT))
}

/// Create a built-in drum kit (samples rendered procedurally by
/// [`crate::drumsynth`]) in free instrument slots, plus an instrument group and
/// one GRID instrument. Kick is the leftmost column and Cymbal the rightmost;
/// every voice maps to its own channel. `base_channel` selects the starting
/// channel (or appends at the end when `None`). Attaching is non-destructive:
/// existing pattern data, channel groups and arranger lanes are left alone, and
/// overlapping GRID instruments are rejected.
pub fn create_from_kit(
    module: &mut Module,
    kit_idx: usize,
    base_channel: Option<usize>,
) -> Result<usize, String> {
    let kit = &KITS[kit_idx % KITS.len()];
    let start = kit_free_slot(module, kit.name)?;
    let instruments: Vec<u8> = (0..VOICE_COUNT).map(|i| (start + i + 1) as u8).collect();
    let group_name = unique_instrument_group_name(module, kit.name);
    let layout = grid_layout(module, group_name.clone(), &instruments, base_channel)?;
    // Validate channel overlap before mutating instruments so a failed attach
    // leaves the module untouched.
    if let Some(other) = overlapping_grid(module, layout.base_channel, layout.columns.len(), None) {
        let existing = &module.grids[other];
        let (g_start, g_end) = grid_span(existing);
        return Err(format!(
            "GRID CH{:02}-CH{:02} overlaps GRID '{}' (CH{:02}-CH{:02})",
            layout.base_channel + 1,
            layout.base_channel + layout.columns.len(),
            existing.name,
            g_start + 1,
            g_end
        ));
    }
    render_kit_instruments(module, kit_idx, start);
    module.instrument_groups.push(InstrumentGroup {
        name: group_name,
        start,
        count: VOICE_COUNT,
        collapsed: false,
    });
    module.sanitize_instrument_groups();
    install_grid(module, layout.name, layout.base_channel, layout.columns)
}

fn sid_kit_free_slot(module: &Module, kit_name: &str, count: usize) -> Result<usize, String> {
    let total = module.instruments.len().min(MAX_INSTRUMENTS);
    if count == 0 || count > total {
        return Err(format!(
            "No {} free consecutive instrument slots for the {} kit",
            count, kit_name
        ));
    }
    for start in 0..=total - count {
        let empty = (start..start + count).all(|i| {
            module.instruments[i].is_unused_slot()
                && !module
                    .instrument_groups
                    .iter()
                    .any(|g| group_overlaps_instrument(g, i, 1))
        });
        if empty {
            return Ok(start);
        }
    }
    Err(format!(
        "No {} free consecutive instrument slots for the {} kit",
        count, kit_name
    ))
}

/// Apply per-column root notes and the song/grid scale to a freshly created
/// SID kit GRID. An untouched default C-chromatic song switches to C MINOR
/// with scale lock ON (same convention as LOOM3 ACID); an existing song scale
/// is preserved for the grid.
fn apply_sid_kit_grid_meta(module: &mut Module, grid_idx: usize, roots: &[u8]) {
    let (song_root, song_scale) = (module.scale_root_pc(), module.scale_idx());
    let (target_root, target_scale, set_song) = if song_root != 0 || song_scale != 0 {
        (song_root, song_scale as u8, false)
    } else {
        let minor = JAM_SCALES
            .iter()
            .position(|(n, _)| n.eq_ignore_ascii_case("Minor"))
            .unwrap_or(0) as u8;
        (0, minor, true)
    };
    if let Some(grid) = module.grids.get_mut(grid_idx) {
        grid.notes = roots.to_vec();
        grid.scale_root = target_root;
        grid.scale = target_scale;
    }
    if set_song {
        module.scale_root = target_root;
        module.scale = target_scale;
        module.scale_lock = true;
    }
}

fn create_sid_grid(
    module: &mut Module,
    kit_name: &str,
    selections: &[(usize, u8)],
    base_channel: Option<usize>,
) -> Result<usize, String> {
    let count = selections.len();
    if count < SID_KIT_MIN_COLUMNS {
        return Err(format!(
            "Select at least {SID_KIT_MIN_COLUMNS} SID presets for a GRID"
        ));
    }
    if count > SID_KIT_MAX_COLUMNS {
        return Err(format!(
            "{count} presets exceeds the {SID_KIT_MAX_COLUMNS}-column SID kit limit"
        ));
    }
    let base: String = kit_name.trim().chars().take(MAX_GROUP_NAME_CHARS).collect();
    let base = if base.is_empty() {
        "SID KIT".to_string()
    } else {
        base
    };
    let start = sid_kit_free_slot(module, &base, count)?;
    let instruments: Vec<u8> = (0..count).map(|i| (start + i + 1) as u8).collect();
    let group_name = unique_instrument_group_name(module, &base);
    let layout = grid_layout(module, group_name.clone(), &instruments, base_channel)?;
    // Validate channel overlap before mutating instruments so a failed attach
    // leaves the module untouched.
    if let Some(other) = overlapping_grid(module, layout.base_channel, layout.columns.len(), None) {
        let existing = &module.grids[other];
        let (g_start, g_end) = grid_span(existing);
        return Err(format!(
            "GRID CH{:02}-CH{:02} overlaps GRID '{}' (CH{:02}-CH{:02})",
            layout.base_channel + 1,
            layout.base_channel + layout.columns.len(),
            existing.name,
            g_start + 1,
            g_end
        ));
    }
    for (i, &(preset_idx, _root)) in selections.iter().enumerate() {
        let info = crate::synth::preset_info(preset_idx);
        let params = crate::synth::preset_params(preset_idx);
        let mut sample = crate::synth::generate_sound(&params, info.name);
        // Keep the live SID generator recipe so Sound Lab can edit the patch.
        sample.generator = Some(Box::new(params));
        let mut ins = Instrument::default();
        ins.name = info.name.chars().take(22).collect();
        ins.sample_map = [0; 96];
        ins.samples.push(sample);
        module.instruments[start + i] = ins;
    }
    module.instrument_groups.push(InstrumentGroup {
        name: group_name,
        start,
        count,
        collapsed: false,
    });
    module.sanitize_instrument_groups();
    let grid_idx = install_grid(module, layout.name, layout.base_channel, layout.columns)?;
    let roots: Vec<u8> = selections.iter().map(|&(_, root)| root).collect();
    apply_sid_kit_grid_meta(module, grid_idx, &roots);
    module.modified = true;
    Ok(grid_idx)
}

/// Create a curated ChipTune/SID kit (live SID instruments in an Instrument
/// Group) plus one GRID instrument. `base_channel` selects the starting
/// channel (or appends when `None`). All failures leave the module untouched.
pub fn create_from_sid_kit(
    module: &mut Module,
    kit_idx: usize,
    base_channel: Option<usize>,
) -> Result<usize, String> {
    let kit = &SID_KITS[kit_idx % SID_KITS.len()];
    let mut selections = Vec::with_capacity(kit.presets.len());
    for &(preset_name, root) in kit.presets {
        let preset_idx = find_sid_preset_by_name(preset_name)
            .ok_or_else(|| format!("built-in SID kit preset '{preset_name}' is missing"))?;
        if crate::synth::preset_info(preset_idx).model != crate::synth::SoundModel::Sid {
            return Err(format!("'{preset_name}' is not a ChipTune/SID preset"));
        }
        selections.push((preset_idx, root));
    }
    create_sid_grid(module, kit.name, &selections, base_channel)
}

/// Create a custom SID kit GRID from Sound Lab preset indices. Only SID-model
/// presets are accepted; root notes use [`default_sid_root_note`].
pub fn create_from_sid_preset_indices(
    module: &mut Module,
    name: &str,
    presets: &[usize],
    base_channel: Option<usize>,
) -> Result<usize, String> {
    if presets.len() < SID_KIT_MIN_COLUMNS {
        return Err(format!(
            "Select at least {SID_KIT_MIN_COLUMNS} SID presets for a GRID"
        ));
    }
    if presets.len() > SID_KIT_MAX_COLUMNS {
        return Err(format!(
            "{} presets exceeds the {}-column SID kit limit",
            presets.len(),
            SID_KIT_MAX_COLUMNS
        ));
    }
    let count = crate::synth::preset_count();
    let mut selections = Vec::with_capacity(presets.len());
    for &preset_idx in presets {
        if preset_idx >= count {
            return Err(format!("preset index {preset_idx} out of range"));
        }
        let info = crate::synth::preset_info(preset_idx);
        if info.model != crate::synth::SoundModel::Sid {
            return Err(format!(
                "preset '{}' is not a ChipTune/SID preset",
                info.name
            ));
        }
        selections.push((preset_idx, default_sid_root_note(info.name)));
    }
    create_sid_grid(module, name, &selections, base_channel)
}

/// Create a custom SID kit GRID from Sound Lab preset names (case-insensitive).
pub fn create_from_sid_preset_names(
    module: &mut Module,
    name: &str,
    presets: &[String],
    base_channel: Option<usize>,
) -> Result<usize, String> {
    let mut indices = Vec::with_capacity(presets.len());
    for raw in presets {
        let preset_idx = find_sid_preset_by_name(raw)
            .ok_or_else(|| format!("unknown ChipTune/SID preset '{raw}'"))?;
        let info = crate::synth::preset_info(preset_idx);
        if info.model != crate::synth::SoundModel::Sid {
            return Err(format!(
                "preset '{}' is not a ChipTune/SID preset",
                info.name
            ));
        }
        indices.push(preset_idx);
    }
    create_from_sid_preset_indices(module, name, &indices, base_channel)
}

fn voice_display_name(voice: DrumVoice) -> &'static str {
    match voice {
        DrumVoice::Kick => "Kick",
        DrumVoice::Snare => "Snare",
        DrumVoice::Clap => "Clap",
        DrumVoice::ClosedHat => "Closed Hat",
        DrumVoice::OpenHat => "Open Hat",
        DrumVoice::LowTom => "Low Tom",
        DrumVoice::HighTom => "High Tom",
        DrumVoice::Rim => "Rim",
        DrumVoice::Cowbell => "Cowbell",
        DrumVoice::Cymbal => "Cymbal",
    }
}

/// Append one column at the right end of a GRID instrument. The column spans
/// the next channel after the current range: an existing channel is attached
/// non-destructively (its notes stay), or a new empty trailing channel is
/// created only when the span runs past the module's channel count. Refuses if
/// the next channel belongs to another GRID instrument.
pub fn append_column(
    module: &mut Module,
    grid_idx: usize,
    instrument: u8,
) -> Result<usize, String> {
    let grid = module
        .grids
        .get(grid_idx)
        .cloned()
        .ok_or_else(|| "Create a GRID instrument first".to_string())?;
    let old_len = grid.columns.len();
    let base = grid.base_channel;
    if old_len >= MAX_CHANNELS - base {
        return Err(format!(
            "GRID channel limit reached ({} columns / {} channels)",
            old_len, MAX_CHANNELS
        ));
    }
    let new_ch = base + old_len;
    if let Some(other) = module
        .grids
        .iter()
        .enumerate()
        .find_map(|(idx, g)| (idx != grid_idx && g.contains_channel(new_ch)).then_some(idx))
    {
        let other_name = module.grids[other].name.clone();
        return Err(format!(
            "CH{:02} belongs to GRID '{}' - append past a free channel instead",
            new_ch + 1,
            other_name
        ));
    }
    if new_ch >= module.channels {
        grow_channels(module, new_ch + 1)?;
    }
    let grid_name = grid.name.clone();
    {
        let grid = module.grids.get_mut(grid_idx).expect("grid checked above");
        if grid.notes.len() != old_len {
            grid.notes.resize(old_len, DEFAULT_GRID_NOTE);
        }
        grid.columns
            .push(instrument.clamp(1, MAX_INSTRUMENTS as u8));
        grid.notes.push(DEFAULT_GRID_NOTE);
    }
    // Keep a matching GRID-owned Pattern channel group in sync with the span.
    let old_end = base + old_len;
    let new_end = old_end + 1;
    if let Some(gi) = module
        .channel_groups
        .iter()
        .position(|g| g.name == grid_name && g.start == base && g.start + g.count == old_end)
    {
        let conflicts = module.channel_groups.iter().enumerate().any(|(i, g)| {
            let g_end = g.start.saturating_add(g.count);
            i != gi && base < g_end && new_end > g.start
        });
        if !conflicts {
            module.channel_groups[gi].count = old_len + 1;
        }
    }
    module.modified = true;
    Ok(old_len)
}

/// Detach the last (rightmost) column from a GRID instrument. The channel and
/// its pattern data are left untouched; removing the final column removes the
/// GRID instrument itself.
pub fn remove_last_column(module: &mut Module, grid_idx: usize) -> Result<(usize, u8), String> {
    let grid = module
        .grids
        .get(grid_idx)
        .cloned()
        .ok_or_else(|| "No GRID instrument".to_string())?;
    let old_len = grid.columns.len();
    if old_len == 0 {
        return Err("GRID has no columns".to_string());
    }
    let removed_col = old_len - 1;
    let removed_ins = grid.columns[removed_col];
    let empty = {
        let grid = module.grids.get_mut(grid_idx).expect("grid checked above");
        if grid.notes.len() != old_len {
            grid.notes.resize(old_len, DEFAULT_GRID_NOTE);
        }
        grid.columns.pop();
        grid.notes.pop();
        grid.columns.is_empty()
    };
    if empty {
        module.grids.remove(grid_idx);
    }
    // Shrink/remove the matching GRID-owned Pattern channel group only; other
    // channel groups and channels themselves are left intact.
    let old_end = grid.base_channel + old_len;
    if let Some(gi) = module.channel_groups.iter().position(|g| {
        g.name == grid.name && g.start == grid.base_channel && g.start + g.count == old_end
    }) {
        if old_len <= 1 {
            module.channel_groups.remove(gi);
        } else {
            module.channel_groups[gi].count = old_len - 1;
        }
        module.sanitize_channel_groups();
    }
    module.modified = true;
    Ok((removed_col, removed_ins))
}

/// Change the default instrument assigned to one GRID column. Existing note
/// hits on that column's channel that used the old default instrument are
/// remapped to the new instrument; notes from other instruments are preserved.
pub fn set_column_instrument(
    module: &mut Module,
    grid_idx: usize,
    column: usize,
    instrument: u8,
) -> Result<(), String> {
    let grid = module
        .grids
        .get(grid_idx)
        .cloned()
        .ok_or_else(|| "No GRID instrument".to_string())?;
    if column >= grid.columns.len() {
        return Err("GRID column out of range".to_string());
    }
    let new_ins = instrument.clamp(1, MAX_INSTRUMENTS as u8);
    let old_ins = grid.columns[column];
    if old_ins == new_ins {
        return Ok(());
    }
    let ch = grid.channel_for_column(column);
    if ch >= module.channels {
        return Err("GRID channel is outside the module".to_string());
    }
    let channels = module.channels;
    for pat in &mut module.patterns {
        for r in 0..pat.rows {
            if let Some(cell) = pat.get_mut(r, ch, channels) {
                if cell.note != 0 && cell.note != NOTE_OFF && cell.instrument == old_ins {
                    cell.instrument = new_ins;
                }
            }
        }
    }
    if let Some(grid) = module.grids.get_mut(grid_idx) {
        grid.columns[column] = new_ins;
    }
    module.modified = true;
    Ok(())
}
