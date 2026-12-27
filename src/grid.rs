//! GRID instruments: non-destructive vertical step-sequencer views over
//! ordinary pattern channels. Each GRID instrument covers a contiguous channel
//! span; one column maps to one channel. Time runs top-to-bottom like the
//! Pattern editor; steps are ordinary pattern cells, so playback, WAV rendering
//! and XM/MOD export work without any engine special-casing. Multiple GRID
//! instruments may coexist over non-overlapping spans, and attaching never
//! clears pattern data or rewrites channel groups/arranger lanes.

use crate::drumsynth::{self, DrumVoice, KITS, VOICE_COUNT};
use crate::model::*;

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

fn group_overlaps_instrument(group: &InstrumentGroup, start: usize, count: usize) -> bool {
    let end = start + count;
    let g_end = group.start.saturating_add(group.count);
    start < g_end && end > group.start
}

fn grid_layout(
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

fn install_grid(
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

fn unique_instrument_group_name(module: &Module, base: &str) -> String {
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

/// Pattern row edited by a GRID step on `page`.
pub fn step_row(page: usize, step: usize) -> usize {
    page * GRID_STEPS + step
}

/// Page count for a pattern of `rows` rows.
pub fn page_count(rows: usize) -> usize {
    rows.div_ceil(GRID_STEPS).max(1)
}

/// Read whether the grid step is lit. `column` maps to one channel; any real
/// note in that cell is shown as a lit step, regardless of instrument.
pub fn read_step(
    module: &Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
) -> bool {
    let Some(grid) = module.grids.get(grid_idx) else {
        return false;
    };
    if column >= grid.columns.len() {
        return false;
    }
    let ch = grid.channel_for_column(column);
    if ch >= module.channels {
        return false;
    }
    let Some(pat) = module.patterns.get(pat_idx) else {
        return false;
    };
    let r = step_row(page, step);
    if r >= pat.rows {
        return false;
    }
    let cell = pat.get(r, ch, module.channels);
    cell_is_grid_hit(&cell)
}

/// Toggle/write one GRID step as an ordinary pattern cell. Turning a step on
/// writes the column's default root note/instrument (keeping an existing
/// volume/effect); turning it off clears any real note in that channel cell.
pub fn write_step(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    on: bool,
) -> bool {
    let Some(grid) = module.grids.get(grid_idx) else {
        return false;
    };
    if column >= grid.columns.len() {
        return false;
    }
    let ins = grid.columns[column];
    let ch = grid.channel_for_column(column);
    let channels = module.channels;
    if ch >= channels {
        return false;
    }
    let is_acid = is_acid_instrument(module, ins);
    let r = step_row(page, step);
    let Some(pat) = module.patterns.get_mut(pat_idx) else {
        return false;
    };
    if r >= pat.rows {
        return false;
    }
    let Some(cell) = pat.get_mut(r, ch, channels) else {
        return false;
    };
    if on {
        let keep_fx = cell.has_effect();
        let (fx, param) = (cell.effect, cell.param);
        let keep_vol =
            if (0x10..=0x50).contains(&cell.volume) || (is_acid && (cell.volume & 0xF0) == 0xF0) {
                cell.volume
            } else if is_acid {
                ACID_VOL_NORMAL
            } else {
                0
            };
        let root = grid.root_note(column);
        *cell = Cell {
            note: root,
            instrument: ins,
            volume: keep_vol,
            ..Cell::default()
        };
        if keep_fx {
            cell.effect = fx;
            cell.param = param;
        }
    } else if cell_is_grid_hit(cell) {
        cell.clear();
    } else {
        return false;
    }
    module.modified = true;
    true
}

/// Clear the entire pattern cell at one GRID step (note, instrument, volume
/// and effect), returning true when it changed. Used by double-click removal.
pub fn clear_step(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
) -> bool {
    let Some((cell, _ins, _root)) = step_cell_mut(module, grid_idx, pat_idx, column, page, step)
    else {
        return false;
    };
    if *cell == Cell::default() {
        return false;
    }
    cell.clear();
    module.modified = true;
    true
}

/// Paint one GRID step without clearing it: an off cell turns on with the
/// selected instrument and (`note` or the column root note); a lit cell keeps
/// its velocity and effect, adopts the new instrument and, when `note` is
/// supplied, moves to that pitch. `Some(NOTE_OFF)` paints a key-off cell
/// (instrument/volume cleared). `None` keeps the column root for new cells and
/// preserves an existing lit cell's note. Returns true when the pattern
/// changed.
pub fn paint_step_with_note(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    instrument: u8,
    note: Option<u8>,
) -> bool {
    paint_step_with_note_vel(
        module,
        grid_idx,
        pat_idx,
        column,
        page,
        step,
        instrument,
        note,
        GRID_VEL_LEVELS,
    )
}

/// Like [`paint_step_with_note`], but newly lit cells get velocity level
/// `velocity_level` (1..=8); existing lit cells keep their velocity.
#[allow(clippy::too_many_arguments)]
pub fn paint_step_with_note_vel(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    instrument: u8,
    note: Option<u8>,
    velocity_level: u8,
) -> bool {
    let default_ins = module
        .grids
        .get(grid_idx)
        .and_then(|g| g.columns.get(column).copied())
        .unwrap_or(1);
    let is_acid = is_acid_instrument(module, resolve_step_instrument(instrument, default_ins));
    let Some((cell, ins, root)) = step_cell_mut(module, grid_idx, pat_idx, column, page, step)
    else {
        return false;
    };
    let instrument = resolve_step_instrument(instrument, ins);
    let explicit_note = note.filter(|n| (1..=96).contains(n) || *n == NOTE_OFF);
    let writing_off = explicit_note == Some(NOTE_OFF);
    let changed = if cell_is_grid_hit(cell) {
        let mut changed = false;
        if writing_off {
            if cell.note != NOTE_OFF {
                cell.note = NOTE_OFF;
                changed = true;
            }
            if cell.instrument != 0 {
                cell.instrument = 0;
                changed = true;
            }
            if cell.volume != 0 {
                cell.volume = 0;
                changed = true;
            }
        } else {
            // Painting a sound/note over a key-off cell replaces OFF with a
            // real note again.
            if cell.note == NOTE_OFF {
                let new_note = explicit_note.unwrap_or(root);
                if cell.note != new_note {
                    cell.note = new_note;
                    changed = true;
                }
            } else if let Some(n) = explicit_note {
                if cell.note != n {
                    cell.note = n;
                    changed = true;
                }
            }
            if cell.instrument != instrument {
                cell.instrument = instrument;
                changed = true;
            }
        }
        changed
    } else if writing_off {
        let keep_fx = cell.has_effect();
        let (fx, param) = (cell.effect, cell.param);
        *cell = Cell {
            note: NOTE_OFF,
            effect: if keep_fx { fx } else { 0 },
            param: if keep_fx { param } else { 0 },
            ..Cell::default()
        };
        true
    } else {
        let keep_fx = cell.has_effect();
        let (fx, param) = (cell.effect, cell.param);
        let keep_vol =
            if (0x10..=0x50).contains(&cell.volume) || (is_acid && (cell.volume & 0xF0) == 0xF0) {
                cell.volume
            } else {
                paint_velocity_volume(is_acid, velocity_level)
            };
        *cell = Cell {
            note: explicit_note.unwrap_or(root),
            instrument,
            volume: keep_vol,
            ..Cell::default()
        };
        if keep_fx {
            cell.effect = fx;
            cell.param = param;
        }
        true
    };
    if changed {
        module.modified = true;
    }
    changed
}

/// Paint one GRID step with `instrument` and no explicit pitch (see
/// [`paint_step_with_note`]).
pub fn paint_step(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    instrument: u8,
) -> bool {
    paint_step_with_note(
        module, grid_idx, pat_idx, column, page, step, instrument, None,
    )
}

/// Toggle paint semantics for one GRID step (used by `Enter`/click): off
/// cells get the selected instrument/pitch; a lit cell already matching the
/// selected instrument (and selected pitch, when one is supplied) is cleared;
/// otherwise it is repainted keeping its velocity and effect. With `note` =
/// `None` the old behavior is preserved (same instrument clears regardless of
/// the cell's note). Returns true when the pattern changed.
pub fn click_paint_step_with_note(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    instrument: u8,
    note: Option<u8>,
) -> bool {
    click_paint_step_with_note_vel(
        module,
        grid_idx,
        pat_idx,
        column,
        page,
        step,
        instrument,
        note,
        GRID_VEL_LEVELS,
    )
}

/// Like [`click_paint_step_with_note`], applying `velocity_level` to newly lit
/// steps (existing lit cells keep their velocity).
#[allow(clippy::too_many_arguments)]
pub fn click_paint_step_with_note_vel(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    instrument: u8,
    note: Option<u8>,
    velocity_level: u8,
) -> bool {
    let data = read_step_data(module, grid_idx, pat_idx, column, page, step);
    let default_ins = module
        .grids
        .get(grid_idx)
        .and_then(|g| g.columns.get(column).copied())
        .unwrap_or(1);
    let instrument = resolve_step_instrument(instrument, default_ins);
    let explicit_note = note.filter(|n| (1..=96).contains(n) || *n == NOTE_OFF);
    let clears = data.on
        && if explicit_note == Some(NOTE_OFF) {
            data.note == NOTE_OFF
        } else {
            data.instrument == instrument && explicit_note.is_none_or(|n| data.note == n)
        };
    if clears {
        write_step(module, grid_idx, pat_idx, column, page, step, false)
    } else {
        paint_step_with_note_vel(
            module,
            grid_idx,
            pat_idx,
            column,
            page,
            step,
            instrument,
            explicit_note,
            velocity_level,
        )
    }
}

/// Single-click paint with no explicit pitch (see [`click_paint_step_with_note`]).
pub fn click_paint_step(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    instrument: u8,
) -> bool {
    click_paint_step_with_note(
        module, grid_idx, pat_idx, column, page, step, instrument, None,
    )
}

/// Snapshot of one GRID step's musical data (on/off, note, instrument slot,
/// velocity level and effect/param). `instrument` is 0 for new/off steps,
/// meaning "use the destination column's default instrument" when written
/// back. `effect`/`param` are 0 when the step has no effect command; off steps
/// may still carry an effect-only command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridStepData {
    pub on: bool,
    pub note: u8,
    pub level: u8,
    pub instrument: u8,
    pub effect: u8,
    pub param: u8,
}

impl Default for GridStepData {
    fn default() -> Self {
        Self {
            on: false,
            note: 0,
            level: GRID_VEL_LEVELS,
            instrument: 0,
            effect: 0,
            param: 0,
        }
    }
}

/// XM volume-column set-volume byte for a GRID velocity level (1..=8).
pub fn velocity_byte(level: u8) -> u8 {
    0x10 + level.clamp(1, GRID_VEL_LEVELS) * 8
}

/// Volume byte for a new GRID step painted at `level` (1..=8). Full level 8
/// stays implicit (no volume column) for normal instruments; Loom3 columns use
/// the default unaccented volume and keep lower levels below the accent byte.
fn paint_velocity_volume(is_acid: bool, level: u8) -> u8 {
    let level = level.clamp(1, GRID_VEL_LEVELS);
    if is_acid {
        if level >= GRID_VEL_LEVELS {
            ACID_VOL_NORMAL
        } else {
            let v = velocity_byte(level);
            if v >= 0x48 {
                0x47
            } else {
                v
            }
        }
    } else if level >= GRID_VEL_LEVELS {
        0
    } else {
        velocity_byte(level)
    }
}

/// Nearest GRID velocity level (1..=8) for a pattern cell. Missing or
/// non-set-volume volume columns mean full velocity (8).
pub fn cell_velocity_level(cell: &Cell) -> u8 {
    if (0x10..=0x50).contains(&cell.volume) {
        let vol = (cell.volume - 0x10) as u16;
        (((vol * 8 + 31) / 64).clamp(1, 8)) as u8
    } else {
        GRID_VEL_LEVELS
    }
}

fn step_cell_mut(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
) -> Option<(&mut Cell, u8, u8)> {
    let (ins, root, ch) = {
        let grid = module.grids.get(grid_idx)?;
        let ins = *grid.columns.get(column)?;
        (ins, grid.root_note(column), grid.channel_for_column(column))
    };
    let channels = module.channels;
    if ch >= channels {
        return None;
    }
    let r = step_row(page, step);
    let pat = module.patterns.get_mut(pat_idx)?;
    if r >= pat.rows {
        return None;
    }
    let cell = pat.get_mut(r, ch, channels)?;
    Some((cell, ins, root))
}

/// Any note event (including key-off) in a GRID channel cell counts as a cell,
/// so GRID shows notes written in the Pattern editor too (not only
/// column-default hits).
fn cell_is_grid_hit(cell: &Cell) -> bool {
    cell.note != 0
}

/// Resolve a paint/step instrument: valid slots pass through, otherwise the
/// destination column's default instrument is used.
fn resolve_step_instrument(instrument: u8, column_default: u8) -> u8 {
    if (1..=MAX_INSTRUMENTS as u8).contains(&instrument) {
        instrument
    } else {
        column_default
    }
}

/// Apply a GRID step value to a pattern cell. Returns true when the cell
/// changed. On-steps use `data.instrument` when set (falling back to the
/// column default), carry `data.effect`/`param` when non-zero (otherwise keep
/// an existing effect command); off-steps clear real notes in the channel cell
/// and can also write an effect-only command.
fn apply_grid_data(cell: &mut Cell, ins: u8, root: u8, data: GridStepData, is_acid: bool) -> bool {
    if data.on {
        let (old_fx, old_param) = (cell.effect, cell.param);
        let (fx, param) = if data.effect != 0 || data.param != 0 {
            (data.effect, data.param)
        } else if cell.has_effect() {
            (old_fx, old_param)
        } else {
            (0, 0)
        };
        let note = if (1..=96).contains(&data.note) || data.note == NOTE_OFF {
            data.note
        } else {
            root
        };
        let level = data.level.clamp(1, GRID_VEL_LEVELS);
        let (instrument, volume) = if note == NOTE_OFF {
            (0, 0)
        } else {
            let instrument = if data.instrument == 0 {
                ins
            } else {
                resolve_step_instrument(data.instrument, ins)
            };
            let volume = if level >= GRID_VEL_LEVELS {
                0
            } else {
                let v = velocity_byte(level);
                if is_acid && v >= 0x48 {
                    0x47
                } else {
                    v
                }
            };
            (instrument, volume)
        };
        let new = Cell {
            note,
            instrument,
            volume,
            effect: fx,
            param,
            ..Cell::default()
        };
        if *cell == new {
            false
        } else {
            *cell = new;
            true
        }
    } else {
        let fx_data = data.effect != 0 || data.param != 0;
        let desired = if fx_data {
            Cell {
                effect: data.effect,
                param: data.param,
                ..Cell::default()
            }
        } else {
            Cell::default()
        };
        if *cell == desired {
            false
        } else {
            *cell = desired;
            true
        }
    }
}

fn read_cell_grid_data(cell: &Cell) -> GridStepData {
    if cell_is_grid_hit(cell) {
        GridStepData {
            on: true,
            note: cell.note,
            level: cell_velocity_level(cell),
            instrument: cell.instrument,
            effect: cell.effect,
            param: cell.param,
        }
    } else if cell.has_effect() {
        GridStepData {
            on: false,
            effect: cell.effect,
            param: cell.param,
            ..GridStepData::default()
        }
    } else {
        GridStepData::default()
    }
}

/// Read on/off, note and velocity level for one GRID step.
pub fn read_step_data(
    module: &Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
) -> GridStepData {
    let Some(grid) = module.grids.get(grid_idx) else {
        return GridStepData::default();
    };
    if column >= grid.columns.len() {
        return GridStepData::default();
    }
    let ch = grid.channel_for_column(column);
    if ch >= module.channels {
        return GridStepData::default();
    }
    let Some(pat) = module.patterns.get(pat_idx) else {
        return GridStepData::default();
    };
    let r = step_row(page, step);
    if r >= pat.rows {
        return GridStepData::default();
    }
    read_cell_grid_data(&pat.get(r, ch, module.channels))
}

/// Write a full GRID step value (on/off, note, velocity, instrument, effect)
/// as an ordinary pattern cell. A note of 0 falls back to the column root
/// note; on-steps carry `data.effect`/`param` or keep an existing effect when
/// those are zero. Returns true when the pattern changed.
pub fn write_step_data(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    data: GridStepData,
) -> bool {
    let default_ins = module
        .grids
        .get(grid_idx)
        .and_then(|g| g.columns.get(column).copied())
        .unwrap_or(1);
    let is_acid = is_acid_instrument(
        module,
        resolve_step_instrument(data.instrument, default_ins),
    );
    let Some((cell, ins, root)) = step_cell_mut(module, grid_idx, pat_idx, column, page, step)
    else {
        return false;
    };
    let changed = apply_grid_data(cell, ins, root, data, is_acid);
    if changed {
        module.modified = true;
    }
    changed
}

/// Read the velocity level of a lit GRID step, or None when it is off.
pub fn read_step_velocity(
    module: &Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
) -> Option<u8> {
    let data = read_step_data(module, grid_idx, pat_idx, column, page, step);
    data.on.then_some(data.level)
}

/// Set the velocity level (1..=8) of a lit GRID step. Written to the XM
/// volume column; level 8 clears an explicit set-volume byte back to full.
pub fn set_step_velocity(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    level: u8,
) -> bool {
    let is_acid = module
        .grids
        .get(grid_idx)
        .and_then(|g| g.columns.get(column).copied())
        .is_some_and(|ins| is_acid_instrument(module, ins));
    let Some((cell, _ins, _root)) = step_cell_mut(module, grid_idx, pat_idx, column, page, step)
    else {
        return false;
    };
    if !cell_is_grid_hit(cell) {
        return false;
    }
    let level = level.clamp(1, GRID_VEL_LEVELS);
    let new_vol = if level >= GRID_VEL_LEVELS {
        if (0x10..=0x50).contains(&cell.volume) {
            0
        } else {
            cell.volume
        }
    } else {
        let v = velocity_byte(level);
        if is_acid && v >= 0x48 {
            0x47
        } else {
            v
        }
    };
    cell.volume = new_vol;
    module.modified = true;
    true
}

/// Adjust velocity levels by `delta` for every lit GRID step in the area.
/// Returns the number of steps whose velocity changed.
pub fn adjust_velocity_area(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
    delta: i32,
) -> usize {
    if col1 < col0 || step1 < step0 {
        return 0;
    }
    let mut changed = 0usize;
    for col in col0..=col1 {
        for step in step0..=step1 {
            let data = read_step_data(module, grid_idx, pat_idx, col, page, step);
            if !data.on {
                continue;
            }
            let next = (data.level as i32 + delta).clamp(1, GRID_VEL_LEVELS as i32) as u8;
            if next != data.level
                && set_step_velocity(module, grid_idx, pat_idx, col, page, step, next)
            {
                changed += 1;
            }
        }
    }
    changed
}

/// Set a real note on one GRID step (turning it on if needed) while keeping
/// any existing instrument, grid velocity and effect. New cells use the
/// column's default instrument.
pub fn set_step_note(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    note: u8,
) -> bool {
    set_step_note_with_instrument(module, grid_idx, pat_idx, column, page, step, note, 0)
}

/// Like [`set_step_note`], but new cells (or cells without an instrument) use
/// `instrument` when it is a valid slot instead of the column default. Existing
/// lit cells keep their instrument, so pitching a painted hit keeps its sound.
pub fn set_step_note_with_instrument(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    note: u8,
    instrument: u8,
) -> bool {
    set_step_note_with_instrument_vel(
        module,
        grid_idx,
        pat_idx,
        column,
        page,
        step,
        note,
        instrument,
        GRID_VEL_LEVELS,
    )
}

/// Like [`set_step_note_with_instrument`], but a newly lit cell gets velocity
/// level `velocity_level` (1..=8); existing lit cells keep their velocity.
#[allow(clippy::too_many_arguments)]
pub fn set_step_note_with_instrument_vel(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    note: u8,
    instrument: u8,
    velocity_level: u8,
) -> bool {
    if !(1..=96).contains(&note) {
        return false;
    }
    let col_is_acid = module
        .grids
        .get(grid_idx)
        .and_then(|g| g.columns.get(column).copied())
        .is_some_and(|ins| is_acid_instrument(module, ins));
    let Some((cell, ins, _root)) = step_cell_mut(module, grid_idx, pat_idx, column, page, step)
    else {
        return false;
    };
    let keep_fx = cell.has_effect();
    let (fx, param) = (cell.effect, cell.param);
    let had_note = cell_is_grid_hit(cell);
    let fallback_ins = resolve_step_instrument(instrument, ins);
    let keep_ins = if cell.instrument != 0 {
        cell.instrument
    } else {
        fallback_ins
    };
    let keep_vol = if had_note && (0x10..=0x50).contains(&cell.volume) {
        cell.volume
    } else if had_note {
        0
    } else if velocity_level >= GRID_VEL_LEVELS {
        0
    } else {
        let v = velocity_byte(velocity_level);
        if col_is_acid && v >= 0x48 {
            0x47
        } else {
            v
        }
    };
    *cell = Cell {
        note,
        instrument: keep_ins,
        volume: keep_vol,
        ..Cell::default()
    };
    if keep_fx {
        cell.effect = fx;
        cell.param = param;
    }
    module.modified = true;
    true
}

/// Change the default/root note written by clicks and generators for one
/// GRID column. Existing pattern hits keep their own notes.
pub fn set_column_root_note(
    module: &mut Module,
    grid_idx: usize,
    column: usize,
    note: u8,
) -> Result<(), String> {
    if !(1..=96).contains(&note) {
        return Err("GRID root note must be C-0..B-7".to_string());
    }
    let Some(grid) = module.grids.get_mut(grid_idx) else {
        return Err("No GRID instrument".to_string());
    };
    if column >= grid.columns.len() {
        return Err("GRID column out of range".to_string());
    }
    if grid.notes.len() != grid.columns.len() {
        grid.notes.resize(grid.columns.len(), DEFAULT_GRID_NOTE);
    }
    grid.notes[column] = note;
    module.modified = true;
    Ok(())
}

/// One valid GRID area in the current pattern: page-local step bounds and
/// column bounds clamped to the grid and pattern length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridArea {
    pub page: usize,
    pub col0: usize,
    pub col1: usize,
    pub step0: usize,
    pub step1: usize,
}

impl GridArea {
    pub fn cols(&self) -> usize {
        self.col1.saturating_sub(self.col0) + 1
    }

    pub fn steps(&self) -> usize {
        self.step1.saturating_sub(self.step0) + 1
    }
}

fn clamp_area(
    module: &Module,
    grid_idx: usize,
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
) -> Option<GridArea> {
    let grid = module.grids.get(grid_idx)?;
    let cols = grid.columns.len();
    let pat = module.patterns.get(pat_idx)?;
    let page_start = page * GRID_STEPS;
    if cols == 0 || page_start >= pat.rows || col0 > col1 || step0 > step1 {
        return None;
    }
    let valid_steps = (pat.rows - page_start).min(GRID_STEPS);
    let c0 = col0.min(cols - 1);
    let c1 = col1.min(cols - 1);
    let s0 = step0.min(valid_steps - 1);
    let s1 = step1.min(valid_steps - 1);
    if c0 > c1 || s0 > s1 {
        return None;
    }
    Some(GridArea {
        page,
        col0: c0,
        col1: c1,
        step0: s0,
        step1: s1,
    })
}

fn area_cells(
    module: &Module,
    grid_idx: usize,
    pat_idx: usize,
    area: GridArea,
) -> Option<Vec<Vec<GridStepData>>> {
    let grid = module.grids.get(grid_idx)?;
    let pat = module.patterns.get(pat_idx)?;
    let channels = module.channels;
    let mut out = Vec::with_capacity(area.cols());
    for col in area.col0..=area.col1 {
        if col >= grid.columns.len() {
            return None;
        }
        let ch = grid.channel_for_column(col);
        if ch >= channels {
            return None;
        }
        let mut steps = Vec::with_capacity(area.steps());
        for step in area.step0..=area.step1 {
            let r = step_row(area.page, step);
            if r >= pat.rows {
                return None;
            }
            steps.push(read_cell_grid_data(&pat.get(r, ch, channels)));
        }
        out.push(steps);
    }
    Some(out)
}

fn apply_area_data(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    area: GridArea,
    data: &[Vec<GridStepData>],
) -> usize {
    let cols: Vec<(usize, u8, u8, usize)> = {
        let Some(grid) = module.grids.get(grid_idx) else {
            return 0;
        };
        (area.col0..=area.col1)
            .filter_map(|col| {
                let &ins = grid.columns.get(col)?;
                let root = grid.root_note(col);
                let ch = grid.channel_for_column(col);
                Some((col, ins, root, ch))
            })
            .collect()
    };
    let channels = module.channels;
    let rows_per_page = GRID_STEPS;
    let instruments = &module.instruments;
    let Some(pat) = module.patterns.get_mut(pat_idx) else {
        return 0;
    };
    let mut changed = 0usize;
    for (ci, &(col, ins, root, ch)) in cols.iter().enumerate() {
        if ch >= channels || col < area.col0 || col > area.col1 {
            continue;
        }
        let Some(col_data) = data.get(ci) else {
            continue;
        };
        for (si, step) in (area.step0..=area.step1).enumerate() {
            let r = area.page * rows_per_page + step;
            if r >= pat.rows {
                break;
            }
            let Some(cell) = pat.get_mut(r, ch, channels) else {
                continue;
            };
            let Some(src) = col_data.get(si) else {
                continue;
            };
            let eff_ins = resolve_step_instrument(src.instrument, ins);
            let is_acid = eff_ins > 0
                && instruments
                    .get((eff_ins - 1) as usize)
                    .is_some_and(crate::acid::instrument_has_acid);
            if apply_grid_data(cell, ins, root, *src, is_acid) {
                changed += 1;
            }
        }
    }
    changed
}

/// Rotate the GRID steps in an area through time (vertically). Positive
/// `delta` moves hits down/later; negative moves them up/earlier. Cyclic
/// within the selected step range.
pub fn rotate_area(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
    delta: i32,
) -> usize {
    let Some(area) = clamp_area(module, grid_idx, pat_idx, page, col0, col1, step0, step1) else {
        return 0;
    };
    let Some(old) = area_cells(module, grid_idx, pat_idx, area) else {
        return 0;
    };
    let h = area.steps() as i32;
    if h <= 0 {
        return 0;
    }
    let shift = ((delta % h) + h) % h;
    let mut new = old.clone();
    for (ci, col) in old.iter().enumerate() {
        let mut rotated = vec![GridStepData::default(); area.steps()];
        for i in 0..area.steps() {
            let src = ((i as i32 - shift).rem_euclid(h)) as usize;
            rotated[i] = col[src];
        }
        new[ci] = rotated;
    }
    let changed = apply_area_data(module, grid_idx, pat_idx, area, &new);
    if changed > 0 {
        module.modified = true;
    }
    changed
}

/// Reverse the order of GRID steps vertically (time mirror) in an area.
pub fn flip_area(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
) -> usize {
    let Some(area) = clamp_area(module, grid_idx, pat_idx, page, col0, col1, step0, step1) else {
        return 0;
    };
    let Some(old) = area_cells(module, grid_idx, pat_idx, area) else {
        return 0;
    };
    let new: Vec<Vec<GridStepData>> = old
        .iter()
        .map(|col| {
            let mut rev = col.clone();
            rev.reverse();
            rev
        })
        .collect();
    let changed = apply_area_data(module, grid_idx, pat_idx, area, &new);
    if changed > 0 {
        module.modified = true;
    }
    changed
}

/// Reverse the column order (left/right mirror) within an area. Hits keep
/// their original instrument/sound as they move between columns.
pub fn mirror_columns_area(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
) -> usize {
    let Some(area) = clamp_area(module, grid_idx, pat_idx, page, col0, col1, step0, step1) else {
        return 0;
    };
    if area.cols() < 2 {
        return 0;
    }
    let Some(old) = area_cells(module, grid_idx, pat_idx, area) else {
        return 0;
    };
    let mut new = old.clone();
    for ci in 0..old.len() {
        new[old.len() - 1 - ci] = old[ci].clone();
    }
    let changed = apply_area_data(module, grid_idx, pat_idx, area, &new);
    if changed > 0 {
        module.modified = true;
    }
    changed
}

/// Toggle every GRID step in an area on/off. New hits use each column's root
/// note and full velocity.
pub fn invert_area(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
) -> usize {
    let Some(area) = clamp_area(module, grid_idx, pat_idx, page, col0, col1, step0, step1) else {
        return 0;
    };
    let Some(old) = area_cells(module, grid_idx, pat_idx, area) else {
        return 0;
    };
    let new: Vec<Vec<GridStepData>> = old
        .iter()
        .map(|col| {
            col.iter()
                .map(|d| GridStepData {
                    on: !d.on,
                    note: 0,
                    level: GRID_VEL_LEVELS,
                    instrument: 0,
                    effect: 0,
                    param: 0,
                })
                .collect()
        })
        .collect();
    let changed = apply_area_data(module, grid_idx, pat_idx, area, &new);
    if changed > 0 {
        module.modified = true;
    }
    changed
}

fn xorshift64(state: &mut u64) -> u64 {
    if *state == 0 {
        *state = 0x9E37_79B9_7F4A_7C15;
    }
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// Deterministic random fill of an area. `density` is in eighths (1..=8),
/// where 8 fills every step. Returns the number of cells changed.
pub fn random_area(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
    density: u8,
    seed: u64,
) -> usize {
    let Some(area) = clamp_area(module, grid_idx, pat_idx, page, col0, col1, step0, step1) else {
        return 0;
    };
    let density = density.clamp(1, GRID_VEL_LEVELS);
    let mut rng = seed;
    let new: Vec<Vec<GridStepData>> = (0..area.cols())
        .map(|_| {
            (0..area.steps())
                .map(|_| {
                    let hit = (xorshift64(&mut rng) % 8) < density as u64;
                    GridStepData {
                        on: hit,
                        note: 0,
                        level: GRID_VEL_LEVELS,
                        instrument: 0,
                        effect: 0,
                        param: 0,
                    }
                })
                .collect()
        })
        .collect();
    let changed = apply_area_data(module, grid_idx, pat_idx, area, &new);
    if changed > 0 {
        module.modified = true;
    }
    changed
}

/// Euclidean rhythm over `cycle` steps with `pulses` hits, rotated clockwise
/// by `rotate`. Uses the `(i * pulses) mod cycle < pulses` distribution.
pub fn euclid_pattern(pulses: usize, cycle: usize, rotate: usize) -> Vec<bool> {
    let n = cycle.max(1);
    let k = pulses.min(n);
    let r = rotate % n;
    (0..n)
        .map(|i| {
            let j = (i + n - r) % n;
            (j * k) % n < k
        })
        .collect()
}

/// Fill an area with a tiled Euclidean rhythm for every selected column.
pub fn euclid_area(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
    pulses: usize,
    cycle: usize,
    rotate: usize,
) -> usize {
    let Some(area) = clamp_area(module, grid_idx, pat_idx, page, col0, col1, step0, step1) else {
        return 0;
    };
    let pattern = euclid_pattern(pulses, cycle, rotate);
    let new: Vec<Vec<GridStepData>> = (0..area.cols())
        .map(|_| {
            (0..area.steps())
                .map(|i| {
                    let on = pattern.get(i % pattern.len()).copied().unwrap_or(false);
                    GridStepData {
                        on,
                        note: 0,
                        level: GRID_VEL_LEVELS,
                        instrument: 0,
                        effect: 0,
                        param: 0,
                    }
                })
                .collect()
        })
        .collect();
    let changed = apply_area_data(module, grid_idx, pat_idx, area, &new);
    if changed > 0 {
        module.modified = true;
    }
    changed
}

/// Copy a GRID area from `src_page` to `dst_page` (same columns and step
/// offsets), e.g. duplicating a selected block to the next page.
pub fn copy_area_to_page(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    src_page: usize,
    dst_page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
) -> usize {
    if src_page == dst_page {
        return 0;
    }
    let Some(src_area) = clamp_area(
        module, grid_idx, pat_idx, src_page, col0, col1, step0, step1,
    ) else {
        return 0;
    };
    let Some(dst_area) = clamp_area(
        module, grid_idx, pat_idx, dst_page, col0, col1, step0, step1,
    ) else {
        return 0;
    };
    let Some(data) = area_cells(module, grid_idx, pat_idx, src_area) else {
        return 0;
    };
    // Copy safely even when the page lengths differ: pad/truncate each column
    // to the destination area's step count.
    let data: Vec<Vec<GridStepData>> = data
        .into_iter()
        .map(|mut col| {
            col.resize(dst_area.steps(), GridStepData::default());
            col
        })
        .collect();
    let changed = apply_area_data(module, grid_idx, pat_idx, dst_area, &data);
    if changed > 0 {
        module.modified = true;
    }
    changed
}

// ---- LOOM3 acid bass sequencer helpers --------------------------------------

/// Default unaccented XM volume byte for Loom3 steps (safely below the `0x48`
/// accent threshold used by `engine/effects.rs`).
pub const ACID_VOL_NORMAL: u8 = 0x40;
/// XM volume byte marking an accented Loom3 step (`0x48..=0x50`).
pub const ACID_VOL_ACCENT: u8 = 0x50;
/// XM volume byte marking a slid Loom3 step (`0xF0..=0xFF`).
pub const ACID_VOL_SLIDE: u8 = 0xF1;
/// Default bass register root note (C-3) for newly created `LOOM3 ACID` GRIDs.
pub const ACID_DEFAULT_NOTE: u8 = 37;

/// Gate state of a single 303-style step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcidGate {
    /// Triggers a note (`1..=96`).
    Hit,
    /// Empty cell: sustains the previous note/tie (may still carry `Zxx`/`Yxx`).
    Tie,
    /// Key-off (`NOTE_OFF`): cuts the previous note for a staccato rest.
    Off,
}

/// Decoded 303-style step view over one ordinary tracker `Cell`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcidStep {
    pub gate: AcidGate,
    pub note: u8,
    pub accent: bool,
    pub slide: bool,
    /// Optional per-step cutoff lock (`Zxx`, 0..=100).
    pub lock_cutoff: Option<u8>,
    /// Optional per-step resonance lock (`Yxx`, 0..=100).
    pub lock_res: Option<u8>,
}

impl Default for AcidStep {
    fn default() -> Self {
        Self {
            gate: AcidGate::Tie,
            note: ACID_DEFAULT_NOTE,
            accent: false,
            slide: false,
            lock_cutoff: None,
            lock_res: None,
        }
    }
}

/// Whether 1-based instrument slot `ins` contains a Loom3 acid layer.
pub fn is_acid_instrument(module: &Module, ins: u8) -> bool {
    ins > 0
        && module
            .instrument(ins)
            .is_some_and(crate::acid::instrument_has_acid)
}

/// Whether a GRID device contains at least one Loom3 column.
pub fn grid_has_acid(module: &Module, grid: &GridDevice) -> bool {
    grid.columns
        .iter()
        .any(|&ins| is_acid_instrument(module, ins))
}

/// Whether a GRID device is a single-channel Loom3 line (eligible to open
/// straight into the horizontal 16-step `LOOM3 ACID` view).
pub fn grid_is_acid(module: &Module, grid: &GridDevice) -> bool {
    grid.columns.len() == 1 && is_acid_instrument(module, grid.columns[0])
}

/// Extract the active Loom3 `(sample_idx, AcidPatch)` from a 1-based instrument.
pub fn acid_instrument_patch(module: &Module, ins: u8) -> Option<(usize, AcidPatch)> {
    let inst = module.instrument(ins)?;
    inst.samples
        .iter()
        .enumerate()
        .find_map(|(si, smp)| crate::acid::sample_acid_patch(smp).map(|p| (si, p)))
}

/// Return `(accent, slide)` flags for an ordinary tracker cell using the exact
/// rules in `engine/effects.rs`.
pub fn cell_acid_flags(cell: &Cell) -> (bool, bool) {
    let accent =
        (cell.effect == FX_SET_VOLUME && cell.param >= 56) || (0x48..=0x50).contains(&cell.volume);
    let slide = cell.effect == FX_TONE_PORTA || (cell.volume & 0xF0) == 0xF0;
    (accent, slide)
}

/// Decode one tracker `Cell` into an [`AcidStep`].
pub fn decode_acid_cell(cell: &Cell, fallback_note: u8) -> AcidStep {
    let lock_cutoff =
        (cell.effect == FX_SID_CUTOFF && cell.param != 0xFF).then(|| cell.param.min(100));
    let lock_res = (cell.effect == FX_SID_PW && cell.param != 0xFF).then(|| cell.param.min(100));
    if cell.note == NOTE_OFF {
        AcidStep {
            gate: AcidGate::Off,
            note: fallback_note.clamp(1, 96),
            accent: false,
            slide: false,
            lock_cutoff,
            lock_res,
        }
    } else if (1..=96).contains(&cell.note) {
        let (accent, slide) = cell_acid_flags(cell);
        AcidStep {
            gate: AcidGate::Hit,
            note: cell.note,
            accent,
            slide,
            lock_cutoff,
            lock_res,
        }
    } else {
        AcidStep {
            gate: AcidGate::Tie,
            note: fallback_note.clamp(1, 96),
            accent: false,
            slide: false,
            lock_cutoff,
            lock_res,
        }
    }
}

/// Encode an [`AcidStep`] into an ordinary XM-compatible tracker `Cell`.
pub fn encode_acid_cell(step: AcidStep, instrument: u8) -> Cell {
    let lock_fx = if let Some(val) = step.lock_cutoff {
        Some((FX_SID_CUTOFF, val.min(100)))
    } else {
        step.lock_res.map(|val| (FX_SID_PW, val.min(100)))
    };
    match step.gate {
        AcidGate::Off => Cell {
            note: NOTE_OFF,
            ..Cell::default()
        },
        AcidGate::Tie => {
            let (effect, param) = lock_fx.unwrap_or((0, 0));
            Cell {
                effect,
                param,
                ..Cell::default()
            }
        }
        AcidGate::Hit => {
            let note = step.note.clamp(1, 96);
            let (volume, mut effect, mut param) = match (step.accent, step.slide) {
                (false, false) => (ACID_VOL_NORMAL, 0, 0),
                (true, false) => (ACID_VOL_ACCENT, 0, 0),
                (false, true) => (ACID_VOL_SLIDE, 0, 0),
                // Accent + slide occupies both volume and effect in pure XM cells.
                (true, true) => (ACID_VOL_ACCENT, FX_TONE_PORTA, 0),
            };
            if !(step.accent && step.slide) {
                if let Some((fx, p)) = lock_fx {
                    effect = fx;
                    param = p;
                }
            }
            Cell {
                note,
                instrument: instrument.clamp(1, MAX_INSTRUMENTS as u8),
                volume,
                effect,
                param,
                ..Cell::default()
            }
        }
    }
}

/// Read one step on column 0 (or `column`) of a GRID as an [`AcidStep`].
pub fn read_acid_step(
    module: &Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
) -> AcidStep {
    let Some(grid) = module.grids.get(grid_idx) else {
        return AcidStep::default();
    };
    if column >= grid.columns.len() {
        return AcidStep::default();
    }
    let ch = grid.channel_for_column(column);
    if ch >= module.channels {
        return AcidStep::default();
    }
    let Some(pat) = module.patterns.get(pat_idx) else {
        return AcidStep::default();
    };
    let r = step_row(page, step);
    if r >= pat.rows {
        return AcidStep::default();
    }
    decode_acid_cell(&pat.get(r, ch, module.channels), grid.root_note(column))
}

/// Write an [`AcidStep`] into the pattern cell for `(column, page, step)`.
pub fn write_acid_step(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    data: AcidStep,
) -> bool {
    let Some((cell, ins, _root)) = step_cell_mut(module, grid_idx, pat_idx, column, page, step)
    else {
        return false;
    };
    let desired = encode_acid_cell(data, ins);
    if *cell == desired {
        return false;
    }
    *cell = desired;
    module.modified = true;
    true
}

/// Toggle Loom3 accent on a lit cell (preserves slide and any `Zxx`/`Yxx` lock
/// when accent+slide are not both active).
pub fn toggle_cell_acid_accent(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
) -> Option<bool> {
    let cur = read_acid_step(module, grid_idx, pat_idx, column, page, step);
    if cur.gate != AcidGate::Hit {
        return None;
    }
    let mut next = cur;
    next.accent = !next.accent;
    write_acid_step(module, grid_idx, pat_idx, column, page, step, next);
    Some(next.accent)
}

/// Toggle Loom3 slide on a lit cell (preserves accent and any `Zxx`/`Yxx` lock
/// when accent+slide are not both active).
pub fn toggle_cell_acid_slide(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
) -> Option<bool> {
    let cur = read_acid_step(module, grid_idx, pat_idx, column, page, step);
    if cur.gate != AcidGate::Hit {
        return None;
    }
    let mut next = cur;
    next.slide = !next.slide;
    write_acid_step(module, grid_idx, pat_idx, column, page, step, next);
    Some(next.slide)
}

/// Create a fresh **Loom3 Classic** instrument in a free slot and attach a
/// 1-column `GridDevice` (default note `C-3`) non-destructively.
pub fn create_loom3_acid(
    module: &mut Module,
    base_channel: Option<usize>,
) -> Result<usize, String> {
    let total = module.instruments.len().min(MAX_INSTRUMENTS);
    let slot = (0..total)
        .find(|&i| {
            module.instruments[i].is_unused_slot()
                && !module
                    .instrument_groups
                    .iter()
                    .any(|g| group_overlaps_instrument(g, i, 1))
        })
        .ok_or_else(|| "No free instrument slot for Loom3 Acid".to_string())?;
    let name = unique_instrument_group_name(module, "LOOM3");
    let ins_num = (slot + 1) as u8;
    let layout = grid_layout(module, name.clone(), &[ins_num], base_channel)?;
    if let Some(other) = overlapping_grid(module, layout.base_channel, 1, None) {
        let existing = &module.grids[other];
        let (g_start, g_end) = grid_span(existing);
        return Err(format!(
            "GRID CH{:02} overlaps GRID '{}' (CH{:02}-CH{:02})",
            layout.base_channel + 1,
            existing.name,
            g_start + 1,
            g_end
        ));
    }
    let preset_idx = crate::synth::presets_for_model(crate::synth::SoundModel::Acid)
        .into_iter()
        .find(|&idx| crate::synth::preset_info(idx).name == "Loom3 Classic")
        .or_else(|| {
            crate::synth::presets_for_model(crate::synth::SoundModel::Acid)
                .into_iter()
                .next()
        })
        .ok_or_else(|| "No Loom3 preset found".to_string())?;
    let params = crate::synth::preset_params(preset_idx);
    let mut sample = crate::synth::generate_sound(&params, "Loom3 Classic");
    sample.generator = Some(Box::new(params));
    let mut ins = Instrument::default();
    ins.name = name.clone();
    ins.sample_map = [0; 96];
    ins.samples.push(sample);
    module.instruments[slot] = ins;
    let idx = install_grid(module, layout.name, layout.base_channel, layout.columns)?;
    let (song_root, song_scale) = (module.scale_root_pc(), module.scale_idx());
    let (target_root, target_scale, set_song) = if song_root != 0 || song_scale != 0 {
        (song_root, song_scale as u8, false)
    } else {
        // Default to minor scale (index 1 in JAM_SCALES when available, else chromatic).
        let minor = JAM_SCALES
            .iter()
            .position(|(n, _)| n.eq_ignore_ascii_case("Minor"))
            .unwrap_or(0) as u8;
        (0, minor, true)
    };
    if let Some(grid) = module.grids.get_mut(idx) {
        grid.notes = vec![ACID_DEFAULT_NOTE];
        grid.scale_root = target_root;
        grid.scale = target_scale;
    }
    if set_song {
        module.scale_root = target_root;
        module.scale = target_scale;
        module.scale_lock = true;
    }
    Ok(idx)
}

fn acid_rng_next(state: &mut u32) -> u32 {
    let mut x = *state;
    if x == 0 {
        x = 0x9E37_79B9;
    }
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}

fn acid_scale_palette(module: &Module, grid: &GridDevice) -> Vec<u8> {
    let root_oct = (grid.root_note(0).saturating_sub(1)) / 12;
    let base_oct = root_oct.saturating_sub(1).min(5);
    let mask = module.scale_mask_at(grid.scale_idx());
    let notes = scale_notes_in_two_octaves_mask(grid.scale_root_pc(), mask, base_oct);
    if notes.is_empty() {
        vec![37, 40, 44, 49, 47, 52]
    } else {
        notes
    }
}

/// Generate a classic 16-step acid bassline on `page` using the GRID's scale.
pub fn generate_acid_line(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    page: usize,
    seed: u32,
) -> usize {
    let Some(grid) = module.grids.get(grid_idx).cloned() else {
        return 0;
    };
    let Some(pat) = module.patterns.get(pat_idx) else {
        return 0;
    };
    let rows = pat.rows;
    let palette = acid_scale_palette(module, &grid);
    let root = palette.first().copied().unwrap_or(ACID_DEFAULT_NOTE);
    let mut rng = seed.wrapping_mul(0x27D4_EB2D).wrapping_add(0x1656_67B1);
    let mut changed = 0usize;
    let mut last_note = root;
    for step in 0..GRID_STEPS {
        if step_row(page, step) >= rows {
            break;
        }
        let r = acid_rng_next(&mut rng) % 100;
        let is_downbeat = step % 4 == 0;
        let hit_cutoff = if is_downbeat { 78 } else { 62 };
        let tie_cutoff = if is_downbeat { 92 } else { 84 };
        let data = if r < hit_cutoff {
            let pick = acid_rng_next(&mut rng) % 100;
            let note = if is_downbeat && pick < 55 {
                root
            } else if pick < 35 {
                root
            } else if pick < 52 {
                (root as i32 + 12).clamp(1, 96) as u8
            } else if pick < 68 {
                palette
                    .get((palette.len() / 2).min(palette.len() - 1))
                    .copied()
                    .unwrap_or(root)
            } else {
                palette[(acid_rng_next(&mut rng) as usize) % palette.len()]
            };
            last_note = note;
            let accent = (acid_rng_next(&mut rng) % 100) < if is_downbeat { 34 } else { 22 };
            let slide = step > 0 && (acid_rng_next(&mut rng) % 100) < 22;
            AcidStep {
                gate: AcidGate::Hit,
                note,
                accent,
                slide,
                lock_cutoff: None,
                lock_res: None,
            }
        } else if r < tie_cutoff {
            AcidStep {
                gate: AcidGate::Tie,
                note: last_note,
                ..AcidStep::default()
            }
        } else {
            AcidStep {
                gate: AcidGate::Off,
                note: last_note,
                ..AcidStep::default()
            }
        };
        if write_acid_step(module, grid_idx, pat_idx, 0, page, step, data) {
            changed += 1;
        }
    }
    changed
}

/// Lightly mutate 2–3 steps on the active 16-step acid page while preserving
/// the riff's groove.
pub fn mutate_acid_line(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    page: usize,
    seed: u32,
) -> usize {
    let Some(grid) = module.grids.get(grid_idx).cloned() else {
        return 0;
    };
    let palette = acid_scale_palette(module, &grid);
    let mut rng = seed.wrapping_mul(0x85EB_CA6B).wrapping_add(0xC2B2_AE35);
    let tweaks = 2 + (acid_rng_next(&mut rng) as usize % 2);
    let mut changed = 0usize;
    for _ in 0..tweaks {
        let step = (acid_rng_next(&mut rng) as usize) % GRID_STEPS;
        let mut cur = read_acid_step(module, grid_idx, pat_idx, 0, page, step);
        match acid_rng_next(&mut rng) % 4 {
            0 if cur.gate == AcidGate::Hit => cur.accent = !cur.accent,
            1 if cur.gate == AcidGate::Hit => cur.slide = !cur.slide,
            2 if cur.gate == AcidGate::Hit => {
                let oct_shift = if acid_rng_next(&mut rng) % 2 == 0 {
                    12
                } else {
                    -12
                };
                let next = cur.note as i32 + oct_shift;
                if (25..=72).contains(&next) {
                    cur.note = next as u8;
                }
            }
            _ => {
                if cur.gate == AcidGate::Hit {
                    cur.note = palette[(acid_rng_next(&mut rng) as usize) % palette.len()];
                } else {
                    cur.gate = AcidGate::Hit;
                    cur.note = palette[(acid_rng_next(&mut rng) as usize) % palette.len()];
                    cur.accent = false;
                    cur.slide = false;
                }
            }
        }
        if write_acid_step(module, grid_idx, pat_idx, 0, page, step, cur) {
            changed += 1;
        }
    }
    changed
}

/// Circularly shift the 16 cells of column 0 on `page` by `delta` steps.
pub fn rotate_acid_page(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    page: usize,
    delta: isize,
) -> usize {
    let Some(grid) = module.grids.get(grid_idx) else {
        return 0;
    };
    if grid.columns.is_empty() {
        return 0;
    }
    let ch = grid.channel_for_column(0);
    let channels = module.channels;
    if ch >= channels {
        return 0;
    }
    let Some(pat) = module.patterns.get_mut(pat_idx) else {
        return 0;
    };
    let rows = pat.rows;
    let count = (0..GRID_STEPS)
        .filter(|&s| step_row(page, s) < rows)
        .count();
    if count <= 1 {
        return 0;
    }
    let cells: Vec<Cell> = (0..count)
        .map(|s| pat.get(step_row(page, s), ch, channels))
        .collect();
    let mut changed = 0usize;
    for s in 0..count {
        let src = (s as isize - delta).rem_euclid(count as isize) as usize;
        let r = step_row(page, s);
        if let Some(cell) = pat.get_mut(r, ch, channels) {
            if *cell != cells[src] {
                *cell = cells[src];
                changed += 1;
            }
        }
    }
    if changed > 0 {
        module.modified = true;
    }
    changed
}

/// Transpose all lit notes on column 0 of `page` by `semis` semitones.
pub fn transpose_acid_page(
    module: &mut Module,
    grid_idx: usize,
    pat_idx: usize,
    page: usize,
    semis: i32,
) -> usize {
    if semis == 0 {
        return 0;
    }
    let Some(grid) = module.grids.get(grid_idx).cloned() else {
        return 0;
    };
    let mask = module.scale_mask_at(grid.scale_idx());
    if grid.columns.is_empty() {
        return 0;
    }
    let ch = grid.channel_for_column(0);
    let channels = module.channels;
    if ch >= channels {
        return 0;
    }
    let Some(pat) = module.patterns.get_mut(pat_idx) else {
        return 0;
    };
    let rows = pat.rows;
    let mut changed = 0usize;
    for s in 0..GRID_STEPS {
        let r = step_row(page, s);
        if r >= rows {
            break;
        }
        if let Some(cell) = pat.get_mut(r, ch, channels) {
            if (1..=96).contains(&cell.note) {
                let next = if grid.scale_snaps() && (mask & 0x0FFF) != 0x0FFF && semis.abs() != 12 {
                    let dir = semis.signum();
                    let base = cell.note;
                    let mut n = (base as i32 + dir).clamp(1, 96) as u8;
                    let mut guard = 0;
                    while guard < 12 {
                        let s = grid.snap_note_with_mask(mask, n);
                        if s != base {
                            n = s;
                            break;
                        }
                        let cand = n as i32 + dir;
                        if !(1..=96).contains(&cand) {
                            break;
                        }
                        n = cand as u8;
                        guard += 1;
                    }
                    n
                } else {
                    (cell.note as i32 + semis).clamp(1, 96) as u8
                };
                if next != cell.note {
                    cell.note = next;
                    changed += 1;
                }
            }
        }
    }
    if changed > 0 {
        module.modified = true;
    }
    changed
}

/// Clear all 16 steps of column 0 on `page`.
pub fn clear_acid_page(module: &mut Module, grid_idx: usize, pat_idx: usize, page: usize) -> usize {
    let mut changed = 0usize;
    for step in 0..GRID_STEPS {
        if clear_step(module, grid_idx, pat_idx, 0, page, step) {
            changed += 1;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_song;

    fn mark(note: u8, instrument: u8) -> Cell {
        Cell {
            note,
            instrument,
            ..Cell::default()
        }
    }

    #[test]
    fn grid_from_instrument_group_maps_columns_left_to_right() {
        let mut m = build_demo_song();
        let old_channels = m.channels;
        let idx = create_from_instrument_group(&mut m, 0, None).unwrap();
        assert_eq!(idx, 0);
        assert_eq!(m.grids.len(), 1);
        let grid = m.grids[0].clone();
        assert_eq!(grid.name, "DRUMS");
        assert_eq!(grid.base_channel, old_channels);
        assert_eq!(grid.columns, vec![1, 2, 3, 4]);
        assert_eq!(m.channels, old_channels + 4);
        // A collapsible Pattern-view channel group is created for the span.
        let group = m
            .channel_groups
            .iter()
            .find(|g| g.name == "DRUMS")
            .expect("matching channel group");
        assert_eq!((group.start, group.count), (old_channels, 4));
        // Kick (instrument 1) is the leftmost column, Open Hat (4) rightmost.
        assert_eq!(grid.columns.first().copied(), Some(1));
        assert_eq!(grid.columns.last().copied(), Some(4));
    }

    #[test]
    fn grid_kit_creates_ten_instruments_and_separate_channels() {
        let mut m = build_demo_song();
        let old_channels = m.channels;
        create_from_kit(&mut m, 0, None).unwrap();
        let grid = m.grids[0].clone();
        assert_eq!(grid.name, "BOOM");
        assert_eq!(grid.columns.len(), VOICE_COUNT);
        assert_eq!(m.channels, old_channels + VOICE_COUNT);
        let channel_group = m
            .channel_groups
            .iter()
            .find(|g| g.name == "BOOM")
            .expect("kit channel group");
        assert_eq!(
            (channel_group.start, channel_group.count),
            (old_channels, VOICE_COUNT)
        );
        let kit_group = m
            .instrument_groups
            .iter()
            .find(|g| g.name == "BOOM")
            .expect("kit instrument group");
        assert_eq!(kit_group.count, VOICE_COUNT);
        let kick_ins = grid.columns.first().copied().unwrap() as usize;
        let cymbal_ins = grid.columns.last().copied().unwrap() as usize;
        assert!(m.instruments[kick_ins - 1].name.ends_with("Kick"));
        assert!(m.instruments[cymbal_ins - 1].name.ends_with("Cymbal"));
        for voice in DrumVoice::ALL {
            let ins_num = kit_group.start + voice.index() + 1;
            assert!(grid.columns.contains(&(ins_num as u8)));
            let ins = &m.instruments[ins_num - 1];
            assert!(ins.has_samples());
        }
        // Every column maps to a distinct channel (no shared tom/hat lanes).
        let mut channels: Vec<usize> = (0..grid.columns.len())
            .map(|c| grid.channel_for_column(c))
            .collect();
        channels.sort_unstable();
        channels.dedup();
        assert_eq!(channels.len(), VOICE_COUNT);
    }

    #[test]
    fn grid_step_read_write_and_column_instrument_change() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let grid = m.grids[0].clone();
        let col = 0;
        assert!(!read_step(&m, 0, 0, col, 0, 0));
        assert!(write_step(&mut m, 0, 0, col, 0, 0, true));
        assert!(read_step(&m, 0, 0, col, 0, 0));
        let ch = grid.channel_for_column(col);
        let cell = m.patterns[0].get(0, ch, m.channels);
        assert_eq!(cell.note, GRID_NOTE);
        assert_eq!(cell.instrument, grid.columns[col]);
        assert!(write_step(&mut m, 0, 0, col, 1, 3, true));
        assert!(read_step(&m, 0, 0, col, 1, 3));
        // Change the column instrument: existing hits from the old default are
        // remapped; other notes stay untouched.
        set_column_instrument(&mut m, 0, col, 9).unwrap();
        assert!(read_step(&m, 0, 0, col, 0, 0));
        assert_eq!(m.patterns[0].get(0, ch, m.channels).instrument, 9);
        assert_eq!(m.grids[0].columns[col], 9);
        // Turning the step off clears that channel cell.
        assert!(write_step(&mut m, 0, 0, col, 0, 0, false));
        assert!(!read_step(&m, 0, 0, col, 0, 0));
        assert!(read_step(&m, 0, 0, col, 1, 3));
    }

    #[test]
    fn grid_append_attaches_channels_and_remove_detaches_without_deleting_data() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let base = m.channels;
        // Append past the module tail grows the channel list by one.
        let appended = append_column(&mut m, 0, 2).unwrap();
        assert_eq!(appended, 4);
        assert_eq!(m.channels, base + 1);
        assert_eq!(m.grids[0].columns.last().copied(), Some(2));
        // Extending onto an already-existing channel attaches it without
        // growing channels or clearing its notes.
        {
            let old = m.channels;
            let new_ch = old + 2;
            for pat in &mut m.patterns {
                pat.resize_channels(new_ch, old);
            }
            m.channels = new_ch;
            m.patterns[0].set(0, old, m.channels, mark(49, 9));
            m.patterns[0].set(0, old + 1, m.channels, mark(50, 9));
        }
        let existing_channel = m.channels - 2;
        append_column(&mut m, 0, 3).unwrap();
        append_column(&mut m, 0, 3).unwrap();
        assert_eq!(m.channels, base + 3);
        assert_eq!(m.grids[0].columns.len(), 7);
        assert_eq!(m.grids[0].columns[5], 3);
        assert_eq!(m.grids[0].columns[6], 3);
        assert_eq!(m.patterns[0].get(0, existing_channel, m.channels).note, 49);
        // Detach the last column: the channel and its data stay.
        let before_channels = m.channels;
        let detach_ch = m.grids[0].end_channel() - 1;
        m.patterns[0].set(0, detach_ch, m.channels, mark(60, 3));
        let (removed_col, ins) = remove_last_column(&mut m, 0).unwrap();
        assert_eq!(removed_col, 6);
        assert_eq!(ins, 3);
        assert_eq!(m.channels, before_channels);
        assert_eq!(m.grids[0].columns.len(), 6);
        assert_eq!(m.patterns[0].get(0, detach_ch, m.channels).note, 60);
        // Removing the final column removes the GRID instrument, not channels.
        while !m.grids.is_empty() {
            remove_last_column(&mut m, 0).unwrap();
        }
        assert!(m.grids.is_empty());
        assert_eq!(m.channels, before_channels);
        assert_eq!(m.patterns[0].get(0, existing_channel, m.channels).note, 49);
        assert!(remove_last_column(&mut m, 0).is_err());
        assert!(append_column(&mut m, 0, 1).is_err());
    }

    #[test]
    fn grid_attach_is_non_destructive_and_rejects_overlaps() {
        let mut m = build_demo_song();
        let old_channels = m.channels;
        let old_ins = m.instruments.len();
        m.channel_groups = vec![ChannelGroup {
            name: "OLD".into(),
            start: 0,
            count: 8,
            collapsed: false,
        }];
        let mut arr = Arranger::identity(m.orders.len(), m.channels);
        arr.slots[0][2] = LaneRef::Off;
        m.arranger = Some(arr);
        m.patterns[0].set(0, 2, m.channels, mark(50, 2));
        m.patterns[0].set(4, 5, m.channels, mark(52, 4));
        // Attach the 10-column kit over channels 2..=11 (0-based 2..=11).
        create_from_kit(&mut m, 0, Some(2)).unwrap();
        let grid = m.grids[0].clone();
        assert_eq!(grid.base_channel, 2);
        assert_eq!(grid.columns.len(), VOICE_COUNT);
        assert_eq!(m.channels, old_channels.max(2 + VOICE_COUNT));
        assert_eq!(m.instruments.len(), old_ins);
        // Existing pattern data is preserved, even inside the attached span.
        assert_eq!(m.patterns[0].get(0, 2, m.channels).note, 50);
        assert_eq!(m.patterns[0].get(4, 5, m.channels).note, 52);
        // Existing notes show up as GRID steps regardless of instrument.
        let col = 0; // channel 2
        assert!(read_step(&m, 0, 0, col, 0, 0));
        assert_eq!(read_step_data(&m, 0, 0, col, 0, 0).note, 50);
        // Channel groups and arranger lanes are untouched.
        assert_eq!(m.channel_groups.len(), 1);
        assert_eq!(m.channel_groups[0].name, "OLD");
        assert_eq!(
            (m.channel_groups[0].start, m.channel_groups[0].count),
            (0, 8)
        );
        assert_eq!(m.arranger.as_ref().unwrap().slots[0][2], LaneRef::Off);
        // Overlapping another GRID is rejected without modifying MODULE data.
        let before_grids = m.grids.clone();
        let before_notes = m.patterns[0].cells.clone();
        let err = create_from_instrument_group(&mut m, 0, Some(0)).unwrap_err();
        assert!(err.contains("overlaps"), "{err}");
        assert_eq!(m.grids, before_grids);
        assert_eq!(m.patterns[0].cells, before_notes);
        // Multiple non-overlapping GRID instruments are allowed.
        let idx = create_from_instrument_group(&mut m, 0, None).unwrap();
        assert_eq!(idx, 1);
        assert_eq!(m.grids.len(), 2);
        assert_eq!(m.grids[1].base_channel, m.channels - 4);
        // Requesting a range past CH32 is rejected before creating a device.
        let mut m2 = build_demo_song();
        let err = create_from_kit(&mut m2, 0, Some(MAX_CHANNELS - 4)).unwrap_err();
        assert!(err.contains("module limit"));
        assert!(m2.grids.is_empty());
    }

    #[test]
    fn grid_kit_skips_configured_slots_and_names_duplicate_kits() {
        let mut m = Module::new(4);
        m.instruments[0].vol_env.points = vec![(0, 64), (10, 0)];
        let (first_group, first_start, count) = create_instruments_from_kit(&mut m, 0).unwrap();
        assert_eq!(first_group, "BOOM");
        assert_eq!((first_start, count), (1, VOICE_COUNT));
        assert!(m.instruments[0].samples.is_empty());
        assert_eq!(m.instruments[0].vol_env.points.len(), 2);
        create_from_kit(&mut m, 0, None).unwrap();
        let grid = m.grids[0].clone();
        assert_eq!(grid.name, "BOOM 2");
        assert_eq!(grid.base_channel, 4);
        assert_eq!(grid.columns.len(), VOICE_COUNT);
        assert_eq!(grid.columns[0] as usize, first_start + VOICE_COUNT + 1);
        assert!(m
            .instrument_groups
            .iter()
            .any(|g| g.name == "BOOM 2" && g.start == first_start + VOICE_COUNT));
        assert!(m
            .channel_groups
            .iter()
            .any(|g| g.name == "BOOM 2" && g.start == 4 && g.count == VOICE_COUNT));
    }

    #[test]
    fn grid_existing_pattern_notes_are_visible_and_edits_preserve_them() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let ch = m.grids[0].channel_for_column(0);
        let default_ins = m.grids[0].columns[0];
        // A note written in the Pattern editor with another instrument shows
        // up as a lit step.
        let foreign = mark(64, 9);
        m.patterns[0].set(0, ch, m.channels, foreign);
        assert!(read_step(&m, 0, 0, 0, 0, 0));
        let data = read_step_data(&m, 0, 0, 0, 0, 0);
        assert!(data.on);
        assert_eq!(data.note, 64);
        // Velocity changes preserve the existing instrument and note.
        assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 0, 4));
        let cell = m.patterns[0].get(0, ch, m.channels);
        assert_eq!(cell.instrument, 9);
        assert_eq!(cell.volume, velocity_byte(4));
        // Note entry keeps the existing instrument and velocity.
        assert!(set_step_note(&mut m, 0, 0, 0, 0, 0, 55));
        let cell = m.patterns[0].get(0, ch, m.channels);
        assert_eq!(cell.note, 55);
        assert_eq!(cell.instrument, 9);
        assert_eq!(cell.volume, velocity_byte(4));
        // Toggling off clears the note in that channel cell.
        assert!(write_step(&mut m, 0, 0, 0, 0, 0, false));
        assert_eq!(m.patterns[0].get(0, ch, m.channels), Cell::default());
        // A new step uses the column default instrument and root note.
        assert!(write_step(&mut m, 0, 0, 0, 0, 1, true));
        let cell = m.patterns[0].get(1, ch, m.channels);
        assert_eq!(cell.note, GRID_NOTE);
        assert_eq!(cell.instrument, default_ins);
    }

    #[test]
    fn grid_velocity_levels_use_volume_column_and_adjust() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let grid = m.grids[0].clone();
        let ch = grid.channel_for_column(0);
        assert!(write_step(&mut m, 0, 0, 0, 0, 0, true));
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 0), Some(8));
        assert_eq!(m.patterns[0].get(0, ch, m.channels).volume, 0);
        assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 0, 4));
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 0), Some(4));
        assert_eq!(
            m.patterns[0].get(0, ch, m.channels).volume,
            velocity_byte(4)
        );
        assert_eq!(velocity_byte(4), 0x30);
        assert_eq!(
            cell_velocity_level(&m.patterns[0].get(0, ch, m.channels)),
            4
        );
        assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 0, 8));
        assert_eq!(m.patterns[0].get(0, ch, m.channels).volume, 0);
        assert!(!set_step_velocity(&mut m, 0, 0, 0, 0, 1, 3));
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 1), None);

        assert!(write_step(&mut m, 0, 0, 0, 0, 1, true));
        assert!(write_step(&mut m, 0, 0, 0, 0, 2, true));
        assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 0, 1, 2, -2), 2);
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 1), Some(6));
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 2), Some(6));
        assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 0, 1, 1, -20), 1);
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 1), Some(1));
        assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 0, 1, 1, -1), 0);
        assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 0, 1, 1, 20), 1);
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 1), Some(8));
        assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 0, 1, 1, 1), 0);
    }

    #[test]
    fn grid_note_entry_and_column_root_notes_persist() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let ch = m.grids[0].channel_for_column(0);
        let ins = m.grids[0].columns[0];
        assert!(write_step(&mut m, 0, 0, 0, 0, 0, true));
        assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 0, 5));
        assert!(set_step_note(&mut m, 0, 0, 0, 0, 0, 60));
        let cell = m.patterns[0].get(0, ch, m.channels);
        assert_eq!(cell.note, 60);
        assert_eq!(cell.instrument, ins);
        assert_eq!(cell.volume, velocity_byte(5));
        assert!(!set_step_note(&mut m, 0, 0, 0, 0, 0, 0));
        assert!(set_column_root_note(&mut m, 0, 0, 37).is_ok());
        assert_eq!(m.grids[0].root_note(0), 37);
        assert_eq!(m.patterns[0].get(0, ch, m.channels).note, 60);
        assert!(write_step(&mut m, 0, 0, 0, 0, 1, true));
        assert_eq!(m.patterns[0].get(1, ch, m.channels).note, 37);
        assert!(set_column_root_note(&mut m, 0, 0, 0).is_err());
        assert!(set_column_root_note(&mut m, 0, 99, 49).is_err());
        append_column(&mut m, 0, 2).unwrap();
        assert_eq!(m.grids[0].notes.len(), 5);
        assert_eq!(m.grids[0].root_note(4), DEFAULT_GRID_NOTE);
        remove_last_column(&mut m, 0).unwrap();
        assert_eq!(m.grids[0].notes.len(), 4);
        assert_eq!(m.grids[0].root_note(0), 37);
    }

    #[test]
    fn grid_step_data_roundtrips_and_transforms_cover_existing_notes() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let ch = m.grids[0].channel_for_column(0);
        let ins = m.grids[0].columns[0];
        let data = GridStepData {
            on: true,
            note: 55,
            level: 3,
            instrument: ins,
            effect: 0,
            param: 0,
        };
        assert!(write_step_data(&mut m, 0, 0, 0, 0, 0, data));
        assert_eq!(read_step_data(&m, 0, 0, 0, 0, 0), data);
        let cell = m.patterns[0].get(0, ch, m.channels);
        assert_eq!(cell.note, 55);
        assert_eq!(cell.instrument, ins);
        assert_eq!(cell.volume, velocity_byte(3));
        assert!(write_step_data(
            &mut m,
            0,
            0,
            0,
            0,
            0,
            GridStepData {
                on: false,
                note: 0,
                level: 8,
                instrument: 0,
                effect: 0,
                param: 0,
            }
        ));
        assert!(!read_step_data(&m, 0, 0, 0, 0, 0).on);
        assert_eq!(m.patterns[0].get(0, ch, m.channels), Cell::default());

        // Notes written outside GRID are part of the view and transforms act
        // on them (unlike the old device-owned filtering).
        m.patterns[0].set(5, ch, m.channels, mark(64, 9));
        assert!(read_step_data(&m, 0, 0, 0, 0, 5).on);
        assert_eq!(invert_area(&mut m, 0, 0, 0, 0, 0, 0, 5), 6);
        assert!(!read_step_data(&m, 0, 0, 0, 0, 5).on);
        assert!(read_step_data(&m, 0, 0, 0, 0, 0).on);
        assert_eq!(m.patterns[0].get(0, ch, m.channels).note, GRID_NOTE);
    }

    #[test]
    fn grid_area_transforms_rotate_flip_mirror_invert_copy() {
        let mut m = build_demo_song();
        assert!(m.patterns[0].rows >= 32);
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let ins0 = m.grids[0].columns[0];
        let ins1 = m.grids[0].columns[1];
        let ch0 = m.grids[0].channel_for_column(0);
        let ch1 = m.grids[0].channel_for_column(1);

        write_step_data(
            &mut m,
            0,
            0,
            0,
            0,
            0,
            GridStepData {
                on: true,
                note: 52,
                level: 4,
                instrument: ins0,
                effect: 0,
                param: 0,
            },
        );
        write_step_data(
            &mut m,
            0,
            0,
            1,
            0,
            2,
            GridStepData {
                on: true,
                note: GRID_NOTE,
                level: 7,
                instrument: ins1,
                effect: 0,
                param: 0,
            },
        );
        assert_eq!(rotate_area(&mut m, 0, 0, 0, 0, 1, 0, 3, 1), 4);
        let moved = read_step_data(&m, 0, 0, 0, 0, 1);
        assert_eq!(
            moved,
            GridStepData {
                on: true,
                note: 52,
                level: 4,
                instrument: ins0,
                effect: 0,
                param: 0,
            }
        );
        assert!(read_step_data(&m, 0, 0, 1, 0, 3).on);
        assert!(!read_step_data(&m, 0, 0, 0, 0, 0).on);
        assert_eq!(rotate_area(&mut m, 0, 0, 0, 0, 1, 0, 3, -1), 4);
        assert!(read_step_data(&m, 0, 0, 0, 0, 0).on);
        assert!(read_step_data(&m, 0, 0, 1, 0, 2).on);

        assert_eq!(flip_area(&mut m, 0, 0, 0, 0, 0, 0, 3), 2);
        assert!(!read_step_data(&m, 0, 0, 0, 0, 0).on);
        assert!(read_step_data(&m, 0, 0, 0, 0, 3).on);
        assert_eq!(flip_area(&mut m, 0, 0, 0, 0, 0, 0, 3), 2);
        assert!(read_step_data(&m, 0, 0, 0, 0, 0).on);

        assert_eq!(mirror_columns_area(&mut m, 0, 0, 0, 0, 1, 0, 3), 4);
        // Hits keep their original instrument/sound when mirrored across columns.
        let c0r2 = m.patterns[0].get(2, ch0, m.channels);
        assert_eq!(c0r2.note, GRID_NOTE);
        assert_eq!(c0r2.instrument, ins1);
        assert_eq!(c0r2.volume, velocity_byte(7));
        let c1r0 = m.patterns[0].get(0, ch1, m.channels);
        assert_eq!(c1r0.note, 52);
        assert_eq!(c1r0.instrument, ins0);
        assert_eq!(c1r0.volume, velocity_byte(4));
        assert_eq!(m.patterns[0].get(0, ch0, m.channels), Cell::default());
        assert_eq!(mirror_columns_area(&mut m, 0, 0, 0, 0, 1, 0, 3), 4);
        assert_eq!(m.patterns[0].get(0, ch0, m.channels).note, 52);

        assert_eq!(invert_area(&mut m, 0, 0, 0, 0, 0, 0, 3), 4);
        assert!(!read_step_data(&m, 0, 0, 0, 0, 0).on);
        assert!(read_step_data(&m, 0, 0, 0, 0, 1).on);
        assert_eq!(read_step_data(&m, 0, 0, 0, 0, 1).note, GRID_NOTE);

        let changed = copy_area_to_page(&mut m, 0, 0, 0, 1, 0, 1, 0, 3);
        assert!(changed > 0);
        assert_eq!(
            read_step_data(&m, 0, 0, 0, 1, 1).on,
            read_step_data(&m, 0, 0, 0, 0, 1).on
        );
        assert_eq!(
            read_step_data(&m, 0, 0, 0, 1, 1).note,
            read_step_data(&m, 0, 0, 0, 0, 1).note
        );
    }

    #[test]
    fn grid_euclid_random_and_neighbor_helpers_are_deterministic() {
        assert_eq!(
            euclid_pattern(4, 16, 0),
            vec![
                true, false, false, false, true, false, false, false, true, false, false, false,
                true, false, false, false
            ]
        );
        assert_eq!(
            euclid_pattern(3, 8, 0),
            vec![true, false, false, true, false, false, true, false]
        );
        assert_eq!(
            euclid_pattern(4, 16, 2),
            vec![
                false, false, true, false, false, false, true, false, false, false, true, false,
                false, false, true, false
            ]
        );

        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        assert_eq!(euclid_area(&mut m, 0, 0, 0, 0, 0, 0, 15, 4, 16, 0), 4);
        for step in [0usize, 4, 8, 12] {
            let d = read_step_data(&m, 0, 0, 0, 0, step);
            assert!(d.on);
            assert_eq!(d.note, GRID_NOTE);
            assert_eq!(d.level, 8);
        }
        assert!(!read_step_data(&m, 0, 0, 0, 0, 1).on);

        let mut m2 = build_demo_song();
        create_from_instrument_group(&mut m2, 0, None).unwrap();
        assert_eq!(random_area(&mut m2, 0, 0, 0, 0, 1, 0, 15, 8, 42), 32);
        for col in 0..2 {
            for step in 0..16 {
                assert!(read_step_data(&m2, 0, 0, col, 0, step).on);
            }
        }

        // Multiple GRID instruments navigate in channel order.
        let second = create_from_instrument_group(&mut m2, 1, None).unwrap();
        assert_eq!(m2.grids.len(), 2);
        assert_eq!(neighbor_grid(&m2, 0, 1), Some(second));
        assert_eq!(neighbor_grid(&m2, second, -1), Some(0));
        assert_eq!(neighbor_grid(&m2, second, 1), None);
        assert_eq!(
            overlapping_grid(&m2, m2.grids[0].base_channel, 1, None),
            Some(0)
        );
        // Sanitize drops overlapping devices and keeps sorted non-overlap.
        m2.grids[1].base_channel = m2.grids[0].base_channel;
        m2.sanitize_grids();
        assert_eq!(m2.grids.len(), 1);
    }

    #[test]
    fn grid_palette_and_paint_step_keep_per_cell_instruments() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let grid = m.grids[0].clone();
        let ch0 = grid.channel_for_column(0);
        let ch1 = grid.channel_for_column(1);
        assert_eq!(palette_instruments(&grid), vec![1, 2, 3, 4]);

        // Painting column 0 with instrument 2 (the SNARE sound) writes a
        // plain pattern cell carrying that instrument, not the column default.
        assert!(paint_step(&mut m, 0, 0, 0, 0, 0, 2));
        let cell = m.patterns[0].get(0, ch0, m.channels);
        assert_eq!(cell.note, GRID_NOTE);
        assert_eq!(cell.instrument, 2);
        let data = read_step_data(&m, 0, 0, 0, 0, 0);
        assert_eq!(data.instrument, 2);
        // Painting the same color again is a no-op for the drag path.
        assert!(!paint_step(&mut m, 0, 0, 0, 0, 0, 2));

        // Adding a second color to the same channel works; toggling with the
        // same color clears it, while toggling with another color repaints and
        // keeps the note and velocity.
        assert!(paint_step(&mut m, 0, 0, 0, 0, 1, 3));
        assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 1, 5));
        assert!(click_paint_step(&mut m, 0, 0, 0, 0, 0, 2));
        assert!(!read_step(&m, 0, 0, 0, 0, 0));
        assert!(click_paint_step(&mut m, 0, 0, 0, 0, 1, 4));
        let cell = m.patterns[0].get(1, ch0, m.channels);
        assert_eq!(cell.instrument, 4);
        assert_eq!(cell.note, GRID_NOTE);
        assert_eq!(cell.volume, velocity_byte(5));
        assert!(read_step(&m, 0, 0, 0, 0, 1));

        // Note entry pitches a step without changing its painted color; a new
        // cell uses the selected paint instrument when supplied.
        assert!(set_step_note_with_instrument(&mut m, 0, 0, 0, 0, 1, 60, 2));
        let cell = m.patterns[0].get(1, ch0, m.channels);
        assert_eq!(cell.note, 60);
        assert_eq!(cell.instrument, 4);
        assert!(set_step_note_with_instrument(&mut m, 0, 0, 0, 0, 2, 55, 2));
        assert_eq!(m.patterns[0].get(2, ch0, m.channels).instrument, 2);

        // Rotating/mirroring/copying a painted block carries the instruments.
        assert!(paint_step(&mut m, 0, 0, 1, 0, 0, 2));
        assert_eq!(rotate_area(&mut m, 0, 0, 0, 0, 1, 0, 3, 1), 5);
        assert_eq!(m.patterns[0].get(1, ch1, m.channels).instrument, 2);
    }

    #[test]
    fn grid_palette_instruments_dedupe_in_column_order() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        append_column(&mut m, 0, 2).unwrap();
        append_column(&mut m, 0, 9).unwrap();
        let palette = palette_instruments(&m.grids[0]);
        assert_eq!(palette, vec![1, 2, 3, 4, 9]);
    }

    #[test]
    fn grid_palette_tracks_source_instrument_group_members() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        create_from_instrument_group(&mut m, 2, None).unwrap(); // ACCENTS: I08-I09
        let accents = m.grids[1].clone();
        assert_eq!(grid_palette_instruments(&m, &accents), vec![8, 9]);
        assert_eq!(grid_palette_instruments(&m, &m.grids[0]), vec![1, 2, 3, 4]);

        // Adding a new instrument to the source group extends the palette
        // without touching existing GRID columns.
        m.instruments[9].name = "New Voice".into();
        m.instrument_groups[2].count = 3;
        assert_eq!(grid_palette_instruments(&m, &accents), vec![8, 9, 10]);
        assert_eq!(
            resolve_paint_instrument(&m, &accents, Some(10), 0),
            Some(10)
        );
        assert_eq!(grid_palette_instruments(&m, &m.grids[0]), vec![1, 2, 3, 4]);

        // Regrouping with a different name still links via overlapping slots.
        m.instrument_groups[2].name = "NEW GROUP".into();
        assert_eq!(grid_palette_instruments(&m, &accents), vec![8, 9, 10]);
        // Removing the group falls back to the GRID columns only.
        m.instrument_groups.remove(2);
        assert_eq!(grid_palette_instruments(&m, &accents), vec![8, 9]);
    }

    #[test]
    fn grid_paint_note_semantics_and_scale_helpers() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let ch0 = m.grids[0].channel_for_column(0);
        let ins = m.grids[0].columns[0];

        // Explicit pitch paints on an empty cell.
        assert!(paint_step_with_note(&mut m, 0, 0, 0, 0, 0, ins, Some(53)));
        let cell = m.patterns[0].get(0, ch0, m.channels);
        assert_eq!(cell.note, 53);
        assert_eq!(cell.instrument, ins);
        assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 0, 4));

        // Same instrument, different explicit note: repaint the pitch and keep
        // velocity/effect; clicking the exact same instrument+pitch clears.
        assert!(paint_step_with_note(&mut m, 0, 0, 0, 0, 0, ins, Some(56)));
        let cell = m.patterns[0].get(0, ch0, m.channels);
        assert_eq!(cell.note, 56);
        assert_eq!(cell.volume, velocity_byte(4));
        assert!(click_paint_step_with_note(
            &mut m,
            0,
            0,
            0,
            0,
            0,
            ins,
            Some(56)
        ));
        assert!(!read_step(&m, 0, 0, 0, 0, 0));

        // Clicking with a different explicit note rewrites the pitch instead of
        // clearing, while the legacy no-note click still clears by instrument.
        assert!(paint_step_with_note(&mut m, 0, 0, 0, 0, 0, ins, Some(56)));
        assert!(click_paint_step_with_note(
            &mut m,
            0,
            0,
            0,
            0,
            0,
            ins,
            Some(58)
        ));
        assert_eq!(m.patterns[0].get(0, ch0, m.channels).note, 58);
        assert!(click_paint_step(&mut m, 0, 0, 0, 0, 0, ins));
        assert!(!read_step(&m, 0, 0, 0, 0, 0));

        // Scale helpers: C minor of the two octaves from C-4.
        m.grids[0].scale_root = 0;
        m.grids[0].scale = 1;
        assert!(m.grids[0].scale_snaps());
        assert_eq!(m.grids[0].scale_short(), "MIN");
        assert_eq!(m.grids[0].snap_note(50), 49);
        assert_eq!(
            scale_notes_in_two_octaves(0, 1, 4),
            vec![49, 51, 52, 54, 56, 57, 59, 61, 63, 64, 66, 68, 69, 71]
        );
        // Chromatic never snaps.
        m.grids[0].scale = 0;
        assert!(!m.grids[0].scale_snaps());
        assert_eq!(m.grids[0].snap_note(50), 50);
    }

    #[test]
    fn grid_off_note_paints_renders_and_converts_back() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let ch0 = m.grids[0].channel_for_column(0);
        let ins = m.grids[0].columns[0];

        // OFF painted on an empty cell writes a key-off cell with no instrument
        // or volume, and counts as a GRID cell/step.
        assert!(paint_step_with_note(
            &mut m,
            0,
            0,
            0,
            0,
            0,
            ins,
            Some(NOTE_OFF)
        ));
        let cell = m.patterns[0].get(0, ch0, m.channels);
        assert_eq!(cell.note, NOTE_OFF);
        assert_eq!(cell.instrument, 0);
        assert_eq!(cell.volume, 0);
        assert!(read_step(&m, 0, 0, 0, 0, 0));
        let data = read_step_data(&m, 0, 0, 0, 0, 0);
        assert!(data.on);
        assert_eq!(data.note, NOTE_OFF);
        assert_eq!(data.instrument, 0);

        // Clicking OFF with OFF selected clears it.
        assert!(click_paint_step_with_note(
            &mut m,
            0,
            0,
            0,
            0,
            0,
            ins,
            Some(NOTE_OFF)
        ));
        assert!(!read_step(&m, 0, 0, 0, 0, 0));

        // OFF with an effect preserves the effect; painting a sound over OFF
        // replaces it with a real note and instrument.
        assert!(paint_step_with_note(
            &mut m,
            0,
            0,
            0,
            0,
            0,
            ins,
            Some(NOTE_OFF)
        ));
        {
            let cell = m.patterns[0].get_mut(0, ch0, m.channels).unwrap();
            cell.effect = 0x0C;
            cell.param = 0x20;
        }
        assert!(paint_step_with_note(&mut m, 0, 0, 0, 0, 0, ins, Some(53)));
        let cell = m.patterns[0].get(0, ch0, m.channels);
        assert_eq!(cell.note, 53);
        assert_eq!(cell.instrument, ins);
        assert_eq!((cell.effect, cell.param), (0x0C, 0x20));
        // Turning it back into OFF clears instrument/volume but keeps FX.
        assert!(paint_step_with_note(
            &mut m,
            0,
            0,
            0,
            0,
            0,
            ins,
            Some(NOTE_OFF)
        ));
        let cell = m.patterns[0].get(0, ch0, m.channels);
        assert_eq!(cell.note, NOTE_OFF);
        assert_eq!(cell.instrument, 0);
        assert_eq!((cell.effect, cell.param), (0x0C, 0x20));

        // Transform round-trip carries OFF cells and their FX.
        assert!(rotate_area(&mut m, 0, 0, 0, 0, 0, 0, 3, 1) > 0);
        let moved = read_step_data(&m, 0, 0, 0, 0, 1);
        assert!(moved.on);
        assert_eq!(moved.note, NOTE_OFF);
        assert_eq!((moved.effect, moved.param), (0x0C, 0x20));

        // clear_step removes the whole cell (including FX).
        assert!(clear_step(&mut m, 0, 0, 0, 0, 1));
        assert_eq!(m.patterns[0].get(1, ch0, m.channels), Cell::default());
    }

    #[test]
    fn grid_step_data_carries_fx_through_edits_and_transforms() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let ch0 = m.grids[0].channel_for_column(0);

        // On-hit with an effect (arpeggio has effect 0 + non-zero param).
        let data = GridStepData {
            on: true,
            note: 49,
            level: 8,
            instrument: 1,
            effect: 0,
            param: 0x37,
        };
        assert!(write_step_data(&mut m, 0, 0, 0, 0, 0, data));
        let cell = m.patterns[0].get(0, ch0, m.channels);
        assert_eq!(cell.effect, 0);
        assert_eq!(cell.param, 0x37);
        assert_eq!(read_step_data(&m, 0, 0, 0, 0, 0), data);

        // Effect-only off step.
        let fx_only = GridStepData {
            on: false,
            effect: 0x0C,
            param: 0x40,
            ..GridStepData::default()
        };
        assert!(write_step_data(&mut m, 0, 0, 0, 0, 2, fx_only));
        let cell = m.patterns[0].get(2, ch0, m.channels);
        assert_eq!(cell.note, 0);
        assert_eq!(cell.effect, 0x0C);
        assert_eq!(cell.param, 0x40);
        let read = read_step_data(&m, 0, 0, 0, 0, 2);
        assert!(!read.on);
        assert_eq!(read.effect, 0x0C);
        assert_eq!(read.param, 0x40);

        // Rotating carries both FX commands to the new positions and clears
        // the old cells completely.
        assert!(rotate_area(&mut m, 0, 0, 0, 0, 0, 0, 3, 1) > 0);
        assert_eq!(read_step_data(&m, 0, 0, 0, 0, 1).param, 0x37);
        assert_eq!(read_step_data(&m, 0, 0, 0, 0, 3).effect, 0x0C);
        assert_eq!(m.patterns[0].get(0, ch0, m.channels), Cell::default());
        assert_eq!(m.patterns[0].get(2, ch0, m.channels), Cell::default());

        // Copying the block to another page carries FX too.
        assert!(copy_area_to_page(&mut m, 0, 0, 0, 1, 0, 0, 0, 3) > 0);
        assert_eq!(read_step_data(&m, 0, 0, 0, 1, 1).param, 0x37);
        assert_eq!(read_step_data(&m, 0, 0, 0, 1, 3).effect, 0x0C);
    }

    #[test]
    fn acid_cell_codec_round_trips_all_states_and_preserves_locks() {
        // Normal hit uses unaccented 0x40 (< 0x48) and preserves Zxx lock.
        let normal = AcidStep {
            gate: AcidGate::Hit,
            note: 37,
            accent: false,
            slide: false,
            lock_cutoff: Some(42),
            lock_res: None,
        };
        let cell = encode_acid_cell(normal, 3);
        assert_eq!(cell.volume, ACID_VOL_NORMAL);
        assert_eq!(cell.effect, FX_SID_CUTOFF);
        assert_eq!(cell.param, 42);
        assert_eq!(decode_acid_cell(&cell, 37), normal);
        assert_eq!(cell_acid_flags(&cell), (false, false));

        // Accent only keeps FX free for Yxx lock.
        let acc = AcidStep {
            gate: AcidGate::Hit,
            note: 49,
            accent: true,
            slide: false,
            lock_cutoff: None,
            lock_res: Some(80),
        };
        let cell = encode_acid_cell(acc, 3);
        assert_eq!(cell.volume, ACID_VOL_ACCENT);
        assert_eq!(cell.effect, FX_SID_PW);
        assert_eq!(cell.param, 80);
        assert_eq!(decode_acid_cell(&cell, 37), acc);
        assert_eq!(cell_acid_flags(&cell), (true, false));

        // Slide only uses volume 0xF1 so Zxx remains free.
        let sld = AcidStep {
            gate: AcidGate::Hit,
            note: 44,
            accent: false,
            slide: true,
            lock_cutoff: Some(15),
            lock_res: None,
        };
        let cell = encode_acid_cell(sld, 3);
        assert_eq!(cell.volume, ACID_VOL_SLIDE);
        assert_eq!(cell.effect, FX_SID_CUTOFF);
        assert_eq!(cell.param, 15);
        assert_eq!(decode_acid_cell(&cell, 37), sld);
        assert_eq!(cell_acid_flags(&cell), (false, true));

        // Accent + slide occupies both volume (0x50) and effect (300).
        let both = AcidStep {
            gate: AcidGate::Hit,
            note: 52,
            accent: true,
            slide: true,
            lock_cutoff: Some(90),
            lock_res: None,
        };
        let cell = encode_acid_cell(both, 3);
        assert_eq!(cell.volume, ACID_VOL_ACCENT);
        assert_eq!(cell.effect, FX_TONE_PORTA);
        assert_eq!(cell.param, 0);
        let decoded = decode_acid_cell(&cell, 37);
        assert!(decoded.accent && decoded.slide);
        assert_eq!(decoded.lock_cutoff, None);

        // Tie keeps lock; Off clears to NOTE_OFF.
        let tie = AcidStep {
            gate: AcidGate::Tie,
            note: 37,
            lock_cutoff: Some(33),
            ..AcidStep::default()
        };
        let tie_cell = encode_acid_cell(tie, 3);
        assert_eq!(tie_cell.note, 0);
        assert_eq!(tie_cell.effect, FX_SID_CUTOFF);
        assert_eq!(decode_acid_cell(&tie_cell, 37).gate, AcidGate::Tie);
        assert_eq!(decode_acid_cell(&tie_cell, 37).lock_cutoff, Some(33));

        let off_cell = encode_acid_cell(
            AcidStep {
                gate: AcidGate::Off,
                ..AcidStep::default()
            },
            3,
        );
        assert_eq!(off_cell.note, NOTE_OFF);
        assert_eq!(decode_acid_cell(&off_cell, 37).gate, AcidGate::Off);
    }

    #[test]
    fn create_loom3_acid_and_generators_work_non_destructively() {
        let mut m = Module::new(4);
        let before_ch = m.channels;
        let gi = create_loom3_acid(&mut m, None).unwrap();
        assert_eq!(m.channels, before_ch + 1);
        assert!(
            m.channel_groups.is_empty(),
            "single-channel LOOM3 ACID should not create a Pattern group"
        );
        assert!(grid_is_acid(&m, &m.grids[gi]));
        assert_eq!(m.grids[gi].root_note(0), ACID_DEFAULT_NOTE);

        // Normal write_step on a Loom3 column writes 0x40 (never accidental 0x50 accent).
        assert!(write_step(&mut m, gi, 0, 0, 0, 0, true));
        let ch = m.grids[gi].channel_for_column(0);
        let c0 = m.patterns[0].get(0, ch, m.channels);
        assert_eq!(c0.volume, ACID_VOL_NORMAL);
        assert_eq!(cell_acid_flags(&c0), (false, false));

        // Toggling accent and slide updates flags cleanly.
        assert_eq!(toggle_cell_acid_accent(&mut m, gi, 0, 0, 0, 0), Some(true));
        assert_eq!(toggle_cell_acid_slide(&mut m, gi, 0, 0, 0, 0), Some(true));
        let c0 = m.patterns[0].get(0, ch, m.channels);
        assert_eq!(cell_acid_flags(&c0), (true, true));

        // Velocity level 7 on a Loom3 column stays below 0x48 (never triggers accent).
        assert!(write_step(&mut m, gi, 0, 0, 0, 1, true));
        assert!(set_step_velocity(&mut m, gi, 0, 0, 0, 1, 7));
        let c1 = m.patterns[0].get(1, ch, m.channels);
        assert_eq!(c1.volume, 0x47);
        assert_eq!(cell_acid_flags(&c1), (false, false));
        assert_eq!(read_step_velocity(&m, gi, 0, 0, 0, 1), Some(7));

        // Generate, rotate, transpose, mutate, and clear all succeed.
        assert!(generate_acid_line(&mut m, gi, 0, 0, 1) > 0);
        let hits: usize = (0..GRID_STEPS)
            .filter(|&s| read_acid_step(&m, gi, 0, 0, 0, s).gate == AcidGate::Hit)
            .count();
        assert!(hits >= 4, "expected acid generator to emit multiple hits");

        let s0_before = read_acid_step(&m, gi, 0, 0, 0, 0);
        rotate_acid_page(&mut m, gi, 0, 0, 1);
        assert_eq!(read_acid_step(&m, gi, 0, 0, 0, 1), s0_before);

        let hit_step = (0..GRID_STEPS)
            .find(|&s| read_acid_step(&m, gi, 0, 0, 0, s).gate == AcidGate::Hit)
            .unwrap();
        let note_before = read_acid_step(&m, gi, 0, 0, 0, hit_step).note;
        transpose_acid_page(&mut m, gi, 0, 0, 12);
        assert_eq!(
            read_acid_step(&m, gi, 0, 0, 0, hit_step).note,
            (note_before as i32 + 12).clamp(1, 96) as u8
        );

        let _ = mutate_acid_line(&mut m, gi, 0, 0, 9);
        clear_acid_page(&mut m, gi, 0, 0);
        assert!((0..GRID_STEPS).all(|s| read_acid_step(&m, gi, 0, 0, 0, s).gate == AcidGate::Tie));
    }

    #[test]
    fn transpose_acid_page_snaps_to_scale_when_non_chromatic() {
        let mut m = Module::new(4);
        let gi = create_loom3_acid(&mut m, None).unwrap(); // C Minor
        let minor = m.grids[gi].scale_idx();
        let ch = m.grids[gi].channel_for_column(0);
        // Set step 0 to C-3 (37) and step 1 to D#-3 (40).
        assert!(write_acid_step(
            &mut m,
            gi,
            0,
            0,
            0,
            0,
            AcidStep {
                gate: AcidGate::Hit,
                note: 37,
                ..AcidStep::default()
            }
        ));
        assert!(write_acid_step(
            &mut m,
            gi,
            0,
            0,
            0,
            1,
            AcidStep {
                gate: AcidGate::Hit,
                note: 40,
                ..AcidStep::default()
            }
        ));
        // +1 scale step: C-3 -> D-3 (39), D#-3 -> F-3 (42).
        transpose_acid_page(&mut m, gi, 0, 0, 1);
        assert_eq!(m.patterns[0].get(0, ch, m.channels).note, 39);
        assert_eq!(m.patterns[0].get(1, ch, m.channels).note, 42);
        assert!(note_in_scale(39, 0, minor));
        assert!(note_in_scale(42, 0, minor));
        // -1 scale step returns to C-3 (37), D#-3 (40).
        transpose_acid_page(&mut m, gi, 0, 0, -1);
        assert_eq!(m.patterns[0].get(0, ch, m.channels).note, 37);
        assert_eq!(m.patterns[0].get(1, ch, m.channels).note, 40);
    }
}
