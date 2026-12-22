//! GRID device: a generic vertical step sequencer that maps one instrument
//! column to one pattern channel in a channel group named after its instrument
//! group. Time runs top-to-bottom like the Pattern editor; steps are ordinary
//! C-4 notes / instruments in the current pattern, so playback, WAV rendering
//! and XM/MOD export work without any engine special-casing.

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
    })
}

fn install_grid(
    module: &mut Module,
    name: String,
    base_channel: usize,
    columns: Vec<u8>,
) -> Result<(), String> {
    let need = base_channel + columns.len();
    grow_channels(module, need)?;
    // Occupied target channels are overwritten: clear their pattern data and
    // reset any arranger lane overrides so the new GRID owns the range.
    for pat in &mut module.patterns {
        for ch in base_channel..need {
            pat.clear_channel(ch, module.channels);
        }
    }
    if let Some(arr) = module.arranger.as_mut() {
        for lanes in &mut arr.slots {
            for lane in lanes.iter_mut().take(need).skip(base_channel) {
                *lane = LaneRef::Primary;
            }
        }
    }
    // Trim or drop any existing channel groups overlapped by the new range,
    // then install the GRID's own channel group.
    let mut kept = Vec::new();
    for g in module.channel_groups.drain(..) {
        let g_start = g.start;
        let g_end = g.start.saturating_add(g.count);
        if g_end <= base_channel || g_start >= need {
            kept.push(g);
            continue;
        }
        if g_start < base_channel {
            let mut left = g.clone();
            left.count = base_channel - g_start;
            kept.push(left);
        }
        if g_end > need {
            let mut right = g;
            right.start = need;
            right.count = g_end - need;
            kept.push(right);
        }
    }
    module.channel_groups = kept;
    module.channel_groups.push(ChannelGroup {
        name: name.clone(),
        start: base_channel,
        count: columns.len(),
        collapsed: false,
    });
    module.sanitize_channel_groups();
    let note_count = columns.len();
    module.grid = Some(GridDevice {
        name,
        base_channel,
        columns,
        notes: vec![DEFAULT_GRID_NOTE; note_count],
    });
    module.modified = true;
    Ok(())
}

/// Create a GRID device from a sidebar instrument group. All members become
/// columns in ascending slot order (lowest slot leftmost) and occupy a
/// contiguous channel block starting at `base_channel` (or appended at the end
/// when `None`). Selecting occupied channels overwrites their pattern data and
/// overlapping channel groups.
pub fn create_from_instrument_group(
    module: &mut Module,
    group_idx: usize,
    base_channel: Option<usize>,
) -> Result<(), String> {
    if module.grid.is_some() {
        return Err("A GRID device already exists".to_string());
    }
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
/// [`crate::drumsynth`]) in free instrument slots, plus an instrument group,
/// matching channel group and GRID device. Kick is the leftmost column and
/// Cymbal the rightmost; every voice owns a separate channel. `base_channel`
/// selects the starting channel (or appends at the end when `None`); occupied
/// channels are overwritten.
pub fn create_from_kit(
    module: &mut Module,
    kit_idx: usize,
    base_channel: Option<usize>,
) -> Result<(), String> {
    if module.grid.is_some() {
        return Err("A GRID device already exists".to_string());
    }
    let kit = &KITS[kit_idx % KITS.len()];
    let start = kit_free_slot(module, kit.name)?;
    let instruments: Vec<u8> = (0..VOICE_COUNT).map(|i| (start + i + 1) as u8).collect();
    let group_name = unique_instrument_group_name(module, kit.name);
    let layout = grid_layout(module, group_name.clone(), &instruments, base_channel)?;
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

fn grid_channel_group_bounds(grid: &GridDevice) -> (usize, usize) {
    (grid.base_channel, grid.base_channel + grid.columns.len())
}

/// Append one column at the end (rightmost) of the GRID. Only allowed when the
/// GRID channel block is still at the end of the module's channel list so
/// channel indices never shift.
pub fn append_column(module: &mut Module, instrument: u8) -> Result<usize, String> {
    let grid = module
        .grid
        .clone()
        .ok_or_else(|| "Create a GRID device first".to_string())?;
    let old_len = grid.columns.len();
    let base = grid.base_channel;
    if old_len >= MAX_CHANNELS - base {
        return Err(format!(
            "GRID channel limit reached ({} columns / {} channels)",
            old_len, MAX_CHANNELS
        ));
    }
    if base + old_len != module.channels {
        return Err("GRID channels are not at the end of the channel list".to_string());
    }
    let new_channels = module.channels + 1;
    grow_channels(module, new_channels)?;
    let (g_start, g_end) = grid_channel_group_bounds(&grid);
    if let Some(cg) = module
        .channel_groups
        .iter_mut()
        .find(|g| g.start == g_start && g.start + g.count == g_end)
    {
        cg.count += 1;
    } else {
        module.channel_groups.push(ChannelGroup {
            name: grid.name.clone(),
            start: g_start,
            count: old_len + 1,
            collapsed: false,
        });
        module.sanitize_channel_groups();
    }
    let grid = module.grid.as_mut().expect("grid checked above");
    if grid.notes.len() != old_len {
        grid.notes.resize(old_len, DEFAULT_GRID_NOTE);
    }
    grid.columns
        .push(instrument.clamp(1, MAX_INSTRUMENTS as u8));
    grid.notes.push(DEFAULT_GRID_NOTE);
    module.modified = true;
    Ok(old_len)
}

/// Remove the last (rightmost) column and its trailing channel. Refuses to
/// remove the final remaining column or when the GRID block is no longer at
/// the end of the channel list.
pub fn remove_last_column(module: &mut Module) -> Result<(usize, u8), String> {
    let grid = module
        .grid
        .clone()
        .ok_or_else(|| "No GRID device".to_string())?;
    let old_len = grid.columns.len();
    if old_len <= 1 {
        return Err("GRID must keep at least one column".to_string());
    }
    let base = grid.base_channel;
    if base + old_len != module.channels {
        return Err("GRID channels are not at the end of the channel list".to_string());
    }
    let removed_col = old_len - 1;
    let removed_ins = grid.columns[removed_col];
    let new_channels = module.channels - 1;
    let old_channels = module.channels;
    for pat in &mut module.patterns {
        pat.resize_channels(new_channels, old_channels);
    }
    module.channels = new_channels;
    module.arranger_sync();
    let (g_start, g_end) = grid_channel_group_bounds(&grid);
    if let Some(cg) = module
        .channel_groups
        .iter_mut()
        .find(|g| g.start == g_start && g.start + g.count == g_end)
    {
        cg.count = cg.count.saturating_sub(1).max(1);
    }
    module.sanitize_channel_groups();
    if let Some(grid) = module.grid.as_mut() {
        if grid.notes.len() != old_len {
            grid.notes.resize(old_len, DEFAULT_GRID_NOTE);
        }
        grid.columns.pop();
        grid.notes.pop();
    }
    module.modified = true;
    Ok((removed_col, removed_ins))
}

/// Change the instrument assigned to one GRID column. Existing note hits on
/// that column's channel are remapped to the new instrument so the whole
/// column plays the chosen sound immediately.
pub fn set_column_instrument(
    module: &mut Module,
    column: usize,
    instrument: u8,
) -> Result<(), String> {
    let grid = module
        .grid
        .clone()
        .ok_or_else(|| "No GRID device".to_string())?;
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
    if let Some(grid) = module.grid.as_mut() {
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

/// Read whether the grid step is lit. `column` is the instrument column and
/// `step` is the row within `page` (top-to-bottom).
pub fn read_step(module: &Module, pat_idx: usize, column: usize, page: usize, step: usize) -> bool {
    let Some(grid) = module.grid.as_ref() else {
        return false;
    };
    let Some(&ins) = grid.columns.get(column) else {
        return false;
    };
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
    cell.note != 0 && cell.note != NOTE_OFF && cell.instrument == ins
}

/// Toggle/write one GRID step as an ordinary pattern cell. Turning a step off
/// clears it only when it belongs to that column's instrument, leaving
/// unrelated user events alone.
pub fn write_step(
    module: &mut Module,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    on: bool,
) -> bool {
    let Some(grid) = module.grid.as_ref() else {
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
        let keep_vol = if (0x10..=0x50).contains(&cell.volume) {
            cell.volume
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
    } else if cell.instrument == ins && cell.note != 0 {
        cell.clear();
    } else {
        return false;
    }
    module.modified = true;
    true
}

/// Snapshot of one GRID step's musical data (on/off, note and velocity level).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridStepData {
    pub on: bool,
    pub note: u8,
    pub level: u8,
}

impl Default for GridStepData {
    fn default() -> Self {
        Self {
            on: false,
            note: 0,
            level: GRID_VEL_LEVELS,
        }
    }
}

/// XM volume-column set-volume byte for a GRID velocity level (1..=8).
pub fn velocity_byte(level: u8) -> u8 {
    0x10 + level.clamp(1, GRID_VEL_LEVELS) * 8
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
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
) -> Option<(&mut Cell, u8, u8)> {
    let (ins, root) = {
        let grid = module.grid.as_ref()?;
        let ins = *grid.columns.get(column)?;
        (ins, grid.root_note(column))
    };
    let ch = {
        let grid = module.grid.as_ref()?;
        grid.channel_for_column(column)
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

fn cell_is_grid_hit(cell: &Cell, ins: u8) -> bool {
    cell.instrument == ins && cell.note != 0 && cell.note != NOTE_OFF
}

/// A cell holding some other (non-GRID) pattern event that transforms should
/// leave alone rather than overwrite.
fn cell_is_foreign(cell: &Cell, ins: u8) -> bool {
    !cell.is_empty() && cell.instrument != 0 && cell.instrument != ins && cell.note != 0
}

/// Apply a GRID step value to a pattern cell. Returns true when the cell
/// changed. On-steps keep any existing effect command; off-steps only clear a
/// hit owned by this GRID column.
fn apply_grid_data(cell: &mut Cell, ins: u8, root: u8, data: GridStepData) -> bool {
    if data.on {
        let keep_fx = cell.has_effect();
        let (fx, param) = (cell.effect, cell.param);
        let note = if (1..=96).contains(&data.note) {
            data.note
        } else {
            root
        };
        let level = data.level.clamp(1, GRID_VEL_LEVELS);
        let new = Cell {
            note,
            instrument: ins,
            volume: if level >= GRID_VEL_LEVELS {
                0
            } else {
                velocity_byte(level)
            },
            effect: if keep_fx { fx } else { 0 },
            param: if keep_fx { param } else { 0 },
        };
        if *cell == new {
            false
        } else {
            *cell = new;
            true
        }
    } else if cell.instrument == ins && cell.note != 0 {
        cell.clear();
        true
    } else {
        false
    }
}

fn read_cell_grid_data(cell: &Cell, ins: u8) -> GridStepData {
    if cell_is_grid_hit(cell, ins) {
        GridStepData {
            on: true,
            note: cell.note,
            level: cell_velocity_level(cell),
        }
    } else {
        GridStepData::default()
    }
}

/// Read on/off, note and velocity level for one GRID step.
pub fn read_step_data(
    module: &Module,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
) -> GridStepData {
    let Some(grid) = module.grid.as_ref() else {
        return GridStepData::default();
    };
    let Some(&ins) = grid.columns.get(column) else {
        return GridStepData::default();
    };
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
    read_cell_grid_data(&pat.get(r, ch, module.channels), ins)
}

/// Write a full GRID step value (on/off, note, velocity) as an ordinary
/// pattern cell. On-steps keep an existing effect; a note of 0 falls back to
/// the column root note. Returns true when the pattern changed.
pub fn write_step_data(
    module: &mut Module,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    data: GridStepData,
) -> bool {
    let Some((cell, ins, root)) = step_cell_mut(module, pat_idx, column, page, step) else {
        return false;
    };
    let changed = apply_grid_data(cell, ins, root, data);
    if changed {
        module.modified = true;
    }
    changed
}

/// Read the velocity level of a lit GRID step, or None when it is off.
pub fn read_step_velocity(
    module: &Module,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
) -> Option<u8> {
    let data = read_step_data(module, pat_idx, column, page, step);
    data.on.then_some(data.level)
}

/// Set the velocity level (1..=8) of a lit GRID step. Written to the XM
/// volume column; level 8 clears an explicit set-volume byte back to full.
pub fn set_step_velocity(
    module: &mut Module,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    level: u8,
) -> bool {
    let Some((cell, ins, _root)) = step_cell_mut(module, pat_idx, column, page, step) else {
        return false;
    };
    if !cell_is_grid_hit(cell, ins) {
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
        velocity_byte(level)
    };
    cell.volume = new_vol;
    module.modified = true;
    true
}

/// Adjust velocity levels by `delta` for every lit GRID step in the area.
/// Returns the number of steps whose velocity changed.
pub fn adjust_velocity_area(
    module: &mut Module,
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
            let data = read_step_data(module, pat_idx, col, page, step);
            if !data.on {
                continue;
            }
            let next = (data.level as i32 + delta).clamp(1, GRID_VEL_LEVELS as i32) as u8;
            if next != data.level && set_step_velocity(module, pat_idx, col, page, step, next) {
                changed += 1;
            }
        }
    }
    changed
}

/// Set a real note on one GRID step (turning it on if needed) while keeping
/// any existing grid velocity and effect.
pub fn set_step_note(
    module: &mut Module,
    pat_idx: usize,
    column: usize,
    page: usize,
    step: usize,
    note: u8,
) -> bool {
    if !(1..=96).contains(&note) {
        return false;
    }
    let Some((cell, ins, _root)) = step_cell_mut(module, pat_idx, column, page, step) else {
        return false;
    };
    let keep_fx = cell.has_effect();
    let (fx, param) = (cell.effect, cell.param);
    let keep_vol = if cell_is_grid_hit(cell, ins) && (0x10..=0x50).contains(&cell.volume) {
        cell.volume
    } else {
        0
    };
    *cell = Cell {
        note,
        instrument: ins,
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
pub fn set_column_root_note(module: &mut Module, column: usize, note: u8) -> Result<(), String> {
    if !(1..=96).contains(&note) {
        return Err("GRID root note must be C-0..B-7".to_string());
    }
    let Some(grid) = module.grid.as_mut() else {
        return Err("No GRID device".to_string());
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
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
) -> Option<GridArea> {
    let grid = module.grid.as_ref()?;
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

fn area_cells(module: &Module, pat_idx: usize, area: GridArea) -> Option<Vec<Vec<GridStepData>>> {
    let grid = module.grid.as_ref()?;
    let pat = module.patterns.get(pat_idx)?;
    let channels = module.channels;
    let mut out = Vec::with_capacity(area.cols());
    for col in area.col0..=area.col1 {
        let ins = *grid.columns.get(col)?;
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
            steps.push(read_cell_grid_data(&pat.get(r, ch, channels), ins));
        }
        out.push(steps);
    }
    Some(out)
}

fn apply_area_data(
    module: &mut Module,
    pat_idx: usize,
    area: GridArea,
    data: &[Vec<GridStepData>],
) -> usize {
    let cols: Vec<(usize, u8, u8, usize)> = {
        let Some(grid) = module.grid.as_ref() else {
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
            if cell_is_foreign(cell, ins) {
                continue;
            }
            let Some(src) = col_data.get(si) else {
                continue;
            };
            if apply_grid_data(cell, ins, root, *src) {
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
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
    delta: i32,
) -> usize {
    let Some(area) = clamp_area(module, pat_idx, page, col0, col1, step0, step1) else {
        return 0;
    };
    let Some(old) = area_cells(module, pat_idx, area) else {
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
    let changed = apply_area_data(module, pat_idx, area, &new);
    if changed > 0 {
        module.modified = true;
    }
    changed
}

/// Reverse the order of GRID steps vertically (time mirror) in an area.
pub fn flip_area(
    module: &mut Module,
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
) -> usize {
    let Some(area) = clamp_area(module, pat_idx, page, col0, col1, step0, step1) else {
        return 0;
    };
    let Some(old) = area_cells(module, pat_idx, area) else {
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
    let changed = apply_area_data(module, pat_idx, area, &new);
    if changed > 0 {
        module.modified = true;
    }
    changed
}

/// Reverse the column order (left/right mirror) within an area. Each hit is
/// rewritten with the destination column's instrument.
pub fn mirror_columns_area(
    module: &mut Module,
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
) -> usize {
    let Some(area) = clamp_area(module, pat_idx, page, col0, col1, step0, step1) else {
        return 0;
    };
    if area.cols() < 2 {
        return 0;
    }
    let Some(old) = area_cells(module, pat_idx, area) else {
        return 0;
    };
    let mut new = old.clone();
    for ci in 0..old.len() {
        new[old.len() - 1 - ci] = old[ci].clone();
    }
    let changed = apply_area_data(module, pat_idx, area, &new);
    if changed > 0 {
        module.modified = true;
    }
    changed
}

/// Toggle every GRID step in an area on/off. New hits use each column's root
/// note and full velocity.
pub fn invert_area(
    module: &mut Module,
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
) -> usize {
    let Some(area) = clamp_area(module, pat_idx, page, col0, col1, step0, step1) else {
        return 0;
    };
    let Some(old) = area_cells(module, pat_idx, area) else {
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
                })
                .collect()
        })
        .collect();
    let changed = apply_area_data(module, pat_idx, area, &new);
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
    pat_idx: usize,
    page: usize,
    col0: usize,
    col1: usize,
    step0: usize,
    step1: usize,
    density: u8,
    seed: u64,
) -> usize {
    let Some(area) = clamp_area(module, pat_idx, page, col0, col1, step0, step1) else {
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
                    }
                })
                .collect()
        })
        .collect();
    let changed = apply_area_data(module, pat_idx, area, &new);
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
    let Some(area) = clamp_area(module, pat_idx, page, col0, col1, step0, step1) else {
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
                    }
                })
                .collect()
        })
        .collect();
    let changed = apply_area_data(module, pat_idx, area, &new);
    if changed > 0 {
        module.modified = true;
    }
    changed
}

/// Copy a GRID area from `src_page` to `dst_page` (same columns and step
/// offsets), e.g. duplicating a selected block to the next page.
pub fn copy_area_to_page(
    module: &mut Module,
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
    let Some(src_area) = clamp_area(module, pat_idx, src_page, col0, col1, step0, step1) else {
        return 0;
    };
    let Some(dst_area) = clamp_area(module, pat_idx, dst_page, col0, col1, step0, step1) else {
        return 0;
    };
    let Some(data) = area_cells(module, pat_idx, src_area) else {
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
    let changed = apply_area_data(module, pat_idx, dst_area, &data);
    if changed > 0 {
        module.modified = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::build_demo_song;

    #[test]
    fn grid_from_instrument_group_maps_columns_left_to_right() {
        let mut m = build_demo_song();
        let old_channels = m.channels;
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let grid = m.grid.clone().unwrap();
        assert_eq!(grid.name, "DRUMS");
        assert_eq!(grid.base_channel, old_channels);
        assert_eq!(grid.columns, vec![1, 2, 3, 4]);
        assert_eq!(m.channels, old_channels + 4);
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
        let grid = m.grid.clone().unwrap();
        assert_eq!(grid.name, "BOOM");
        assert_eq!(grid.columns.len(), VOICE_COUNT);
        assert_eq!(m.channels, old_channels + VOICE_COUNT);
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
        // Every column owns a distinct channel (no shared tom/hat lanes).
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
        let grid = m.grid.clone().unwrap();
        let col = 0; // kick left column
        assert!(!read_step(&m, 0, col, 0, 0));
        assert!(write_step(&mut m, 0, col, 0, 0, true));
        assert!(read_step(&m, 0, col, 0, 0));
        let ch = grid.channel_for_column(col);
        let cell = m.patterns[0].get(0, ch, m.channels);
        assert_eq!(cell.note, GRID_NOTE);
        assert_eq!(cell.instrument, grid.columns[col]);
        assert!(write_step(&mut m, 0, col, 1, 3, true));
        assert!(read_step(&m, 0, col, 1, 3));
        // Change the column instrument: existing hits are remapped.
        set_column_instrument(&mut m, col, 9).unwrap();
        assert!(read_step(&m, 0, col, 0, 0));
        assert_eq!(m.patterns[0].get(0, ch, m.channels).instrument, 9);
        assert_eq!(m.grid.as_ref().unwrap().columns[col], 9);
        // Turning the step off clears only that column's hit.
        assert!(write_step(&mut m, 0, col, 0, 0, false));
        assert!(!read_step(&m, 0, col, 0, 0));
        assert!(read_step(&m, 0, col, 1, 3));
    }

    #[test]
    fn grid_columns_only_append_and_remove_at_the_end() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let base = m.channels;
        let appended = append_column(&mut m, 2).unwrap();
        assert_eq!(appended, 4);
        assert_eq!(m.channels, base + 1);
        assert_eq!(m.grid.as_ref().unwrap().columns.last().copied(), Some(2));
        // Put data across several rows so a channel-count resize keeps every
        // remaining cell aligned.
        let before_channels = m.channels;
        for r in 0..4 {
            for c in 0..before_channels - 1 {
                m.patterns[0].set(
                    r,
                    c,
                    before_channels,
                    Cell {
                        note: 16 + (r * 12 + c) as u8,
                        instrument: (c + 1) as u8,
                        ..Cell::default()
                    },
                );
            }
        }
        let before_cells: Vec<Vec<Cell>> = (0..4)
            .map(|r| {
                (0..before_channels - 1)
                    .map(|c| m.patterns[0].get(r, c, before_channels))
                    .collect()
            })
            .collect();
        let (removed_col, ins) = remove_last_column(&mut m).unwrap();
        assert_eq!(removed_col, 4);
        assert_eq!(ins, 2);
        assert_eq!(m.channels, base);
        assert_eq!(m.grid.as_ref().unwrap().columns.len(), 4);
        for r in 0..4 {
            for c in 0..before_channels - 1 {
                assert_eq!(
                    m.patterns[0].get(r, c, m.channels),
                    before_cells[r][c],
                    "cell shifted after removing last GRID column at row {r} ch {c}"
                );
            }
        }
        // Refuses to remove the last remaining column.
        for _ in 0..3 {
            remove_last_column(&mut m).unwrap();
        }
        assert_eq!(m.grid.as_ref().unwrap().columns.len(), 1);
        assert!(remove_last_column(&mut m).is_err());
        // Refuses append when the GRID channel block is not at the channel tail.
        let old = m.channels;
        m.channels += 1;
        for pat in &mut m.patterns {
            pat.resize_channels(m.channels, old);
        }
        assert!(append_column(&mut m, 1).is_err());
    }

    #[test]
    fn grid_target_channel_overwrites_occupied_channels_and_groups() {
        let mut m = build_demo_song();
        let old_channels = m.channels;
        let old_ins = m.instruments.len();
        m.channel_groups = vec![ChannelGroup {
            name: "OLD".into(),
            start: 0,
            count: 8,
            collapsed: false,
        }];
        let mark = |note, ins| Cell {
            note,
            instrument: ins,
            ..Cell::default()
        };
        m.patterns[0].set(0, 0, m.channels, mark(49, 1));
        m.patterns[0].set(0, 1, m.channels, mark(50, 2));
        m.patterns[0].set(0, 2, m.channels, mark(51, 3));
        m.patterns[0].set(4, 5, m.channels, mark(52, 4));
        // Overwrite channels 3..=12 (0-based 2..=11) with the 10-column kit.
        create_from_kit(&mut m, 0, Some(2)).unwrap();
        let grid = m.grid.clone().unwrap();
        assert_eq!(grid.base_channel, 2);
        assert_eq!(grid.columns.len(), VOICE_COUNT);
        assert_eq!(m.channels, old_channels.max(2 + VOICE_COUNT));
        assert_eq!(m.instruments.len(), old_ins);
        // Overwritten channel cells are cleared across all patterns.
        for pat in &m.patterns {
            for r in 0..pat.rows {
                for ch in 2..(2 + VOICE_COUNT) {
                    assert_eq!(pat.get(r, ch, m.channels), Cell::default());
                }
            }
        }
        // Earlier channels are untouched; overlapping OLD group is trimmed to
        // its non-overwritten left part, and the kit owns channels 3..=12.
        assert_eq!(m.patterns[0].get(0, 0, m.channels).note, 49);
        assert_eq!(m.patterns[0].get(0, 1, m.channels).note, 50);
        let old = m
            .channel_groups
            .iter()
            .find(|g| g.name == "OLD")
            .expect("trimmed old group");
        assert_eq!((old.start, old.count), (0, 2));
        let kit = m
            .channel_groups
            .iter()
            .find(|g| g.name == "BOOM")
            .expect("kit group");
        assert_eq!((kit.start, kit.count), (2, VOICE_COUNT));
        // Requesting a range past CH32 is rejected before creating the device.
        let mut m2 = build_demo_song();
        let err = create_from_kit(&mut m2, 0, Some(MAX_CHANNELS - 4)).unwrap_err();
        assert!(err.contains("module limit"));
        assert!(m2.grid.is_none());
    }

    #[test]
    fn grid_kit_skips_configured_slots_and_names_duplicate_kits() {
        let mut m = Module::new(4);
        // Slot 0 has envelope configuration but no samples: not a free slot.
        m.instruments[0].vol_env.points = vec![(0, 64), (10, 0)];
        let (first_group, first_start, count) = create_instruments_from_kit(&mut m, 0).unwrap();
        assert_eq!(first_group, "BOOM");
        assert_eq!((first_start, count), (1, VOICE_COUNT));
        assert!(m.instruments[0].samples.is_empty());
        assert_eq!(m.instruments[0].vol_env.points.len(), 2);

        // Creating a GRID from the same kit later picks fresh slots and uses a
        // distinct group/grid/channel-group name instead of colliding with the
        // sidebar group already named BOOM.
        create_from_kit(&mut m, 0, None).unwrap();
        let grid = m.grid.clone().unwrap();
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
    fn grid_velocity_levels_use_volume_column_and_adjust() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let grid = m.grid.clone().unwrap();
        let ch = grid.channel_for_column(0);
        assert!(write_step(&mut m, 0, 0, 0, 0, true));
        // Full velocity is implicit (no volume-column byte).
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 0), Some(8));
        assert_eq!(m.patterns[0].get(0, ch, m.channels).volume, 0);
        assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 4));
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 0), Some(4));
        assert_eq!(
            m.patterns[0].get(0, ch, m.channels).volume,
            velocity_byte(4)
        );
        assert_eq!(velocity_byte(4), 0x30);
        assert_eq!(
            cell_velocity_level(&m.patterns[0].get(0, ch, m.channels)),
            4
        );
        // Raising back to 8 clears the set-volume byte.
        assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 8));
        assert_eq!(m.patterns[0].get(0, ch, m.channels).volume, 0);
        // Off steps cannot be adjusted.
        assert!(!set_step_velocity(&mut m, 0, 0, 0, 1, 3));
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 1), None);

        assert!(write_step(&mut m, 0, 0, 0, 1, true));
        assert!(write_step(&mut m, 0, 0, 0, 2, true));
        assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 1, 2, -2), 2);
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 1), Some(6));
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 2), Some(6));
        // Clamps at 1/8 and 8/8.
        assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 1, 1, -20), 1);
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 1), Some(1));
        assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 1, 1, -1), 0);
        assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 1, 1, 20), 1);
        assert_eq!(read_step_velocity(&m, 0, 0, 0, 1), Some(8));
        assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 1, 1, 1), 0);
    }

    #[test]
    fn grid_note_entry_preserves_velocity_and_column_root_notes_persist() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let grid = m.grid.clone().unwrap();
        let ch = grid.channel_for_column(0);
        let ins = grid.columns[0];
        assert!(write_step(&mut m, 0, 0, 0, 0, true));
        assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 5));
        assert!(set_step_note(&mut m, 0, 0, 0, 0, 60));
        let cell = m.patterns[0].get(0, ch, m.channels);
        assert_eq!(cell.note, 60);
        assert_eq!(cell.instrument, ins);
        assert_eq!(cell.volume, velocity_byte(5));
        // Invalid notes are refused.
        assert!(!set_step_note(&mut m, 0, 0, 0, 0, 0));
        assert!(set_column_root_note(&mut m, 0, 37).is_ok());
        assert_eq!(m.grid.as_ref().unwrap().root_note(0), 37);
        // Existing hit keeps its note; a new click/step uses the column root.
        assert_eq!(m.patterns[0].get(0, ch, m.channels).note, 60);
        assert!(write_step(&mut m, 0, 0, 0, 1, true));
        assert_eq!(m.patterns[0].get(1, ch, m.channels).note, 37);
        assert!(set_column_root_note(&mut m, 0, 0).is_err());
        assert!(set_column_root_note(&mut m, 99, 49).is_err());
        // Appending/removing columns keeps parallel root notes aligned.
        append_column(&mut m, 2).unwrap();
        assert_eq!(m.grid.as_ref().unwrap().notes.len(), 5);
        assert_eq!(m.grid.as_ref().unwrap().root_note(4), DEFAULT_GRID_NOTE);
        remove_last_column(&mut m).unwrap();
        assert_eq!(m.grid.as_ref().unwrap().notes.len(), 4);
        assert_eq!(m.grid.as_ref().unwrap().root_note(0), 37);
    }

    #[test]
    fn grid_step_data_roundtrips_note_velocity_and_foreign_cells_survive() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let grid = m.grid.clone().unwrap();
        let ch = grid.channel_for_column(0);
        let ins = grid.columns[0];
        let data = GridStepData {
            on: true,
            note: 55,
            level: 3,
        };
        assert!(write_step_data(&mut m, 0, 0, 0, 0, data));
        assert_eq!(read_step_data(&m, 0, 0, 0, 0), data);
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
            GridStepData {
                on: false,
                note: 0,
                level: 8,
            }
        ));
        assert!(!read_step_data(&m, 0, 0, 0, 0).on);
        assert_eq!(m.patterns[0].get(0, ch, m.channels), Cell::default());

        // A manual event on the GRID channel is not clobbered by transforms.
        let foreign = Cell {
            note: 64,
            instrument: 9,
            ..Cell::default()
        };
        m.patterns[0].set(5, ch, m.channels, foreign);
        assert_eq!(invert_area(&mut m, 0, 0, 0, 0, 0, 5), 5);
        assert_eq!(m.patterns[0].get(5, ch, m.channels), foreign);
        assert!(!read_step_data(&m, 0, 0, 0, 5).on);
    }

    #[test]
    fn grid_area_transforms_rotate_flip_mirror_invert_copy() {
        let mut m = build_demo_song();
        assert!(m.patterns[0].rows >= 32);
        create_from_instrument_group(&mut m, 0, None).unwrap();
        let grid = m.grid.clone().unwrap();
        let ins0 = grid.columns[0];
        let ins1 = grid.columns[1];
        let ch0 = grid.channel_for_column(0);
        let ch1 = grid.channel_for_column(1);

        // Rotate: col0 hit at step 0 moves down to step 1 (with note/velocity),
        // col1 hit at step 2 moves down to step 3; wrap around the block.
        write_step_data(
            &mut m,
            0,
            0,
            0,
            0,
            GridStepData {
                on: true,
                note: 52,
                level: 4,
            },
        );
        write_step_data(
            &mut m,
            0,
            1,
            0,
            2,
            GridStepData {
                on: true,
                note: GRID_NOTE,
                level: 7,
            },
        );
        assert_eq!(rotate_area(&mut m, 0, 0, 0, 1, 0, 3, 1), 4);
        let moved = read_step_data(&m, 0, 0, 0, 1);
        assert_eq!(
            moved,
            GridStepData {
                on: true,
                note: 52,
                level: 4
            }
        );
        assert!(read_step_data(&m, 0, 1, 0, 3).on);
        assert!(!read_step_data(&m, 0, 0, 0, 0).on);
        assert_eq!(rotate_area(&mut m, 0, 0, 0, 1, 0, 3, -1), 4);
        assert!(read_step_data(&m, 0, 0, 0, 0).on);
        assert!(read_step_data(&m, 0, 1, 0, 2).on);

        // Flip reverses step order inside the area.
        assert_eq!(flip_area(&mut m, 0, 0, 0, 0, 0, 3), 2);
        assert!(!read_step_data(&m, 0, 0, 0, 0).on);
        assert!(read_step_data(&m, 0, 0, 0, 3).on);
        assert_eq!(flip_area(&mut m, 0, 0, 0, 0, 0, 3), 2);
        assert!(read_step_data(&m, 0, 0, 0, 0).on);

        // Mirror swaps column order and remaps the instrument.
        assert_eq!(mirror_columns_area(&mut m, 0, 0, 0, 1, 0, 3), 4);
        // col1's step-2 hit moved to col0 (same step) with col0's instrument.
        let c0r2 = m.patterns[0].get(2, ch0, m.channels);
        assert_eq!(c0r2.note, GRID_NOTE);
        assert_eq!(c0r2.instrument, ins0);
        assert_eq!(c0r2.volume, velocity_byte(7));
        // col0's step-0 pitched hit moved to col1 with col1's instrument.
        let c1r0 = m.patterns[0].get(0, ch1, m.channels);
        assert_eq!(c1r0.note, 52);
        assert_eq!(c1r0.instrument, ins1);
        assert_eq!(c1r0.volume, velocity_byte(4));
        assert_eq!(m.patterns[0].get(0, ch0, m.channels), Cell::default());
        // Mirror back restores the original arrangement.
        assert_eq!(mirror_columns_area(&mut m, 0, 0, 0, 1, 0, 3), 4);
        assert_eq!(m.patterns[0].get(0, ch0, m.channels).note, 52);

        // Invert toggles every cell in the area (and clears first).
        assert_eq!(invert_area(&mut m, 0, 0, 0, 0, 0, 3), 4);
        assert!(!read_step_data(&m, 0, 0, 0, 0).on);
        assert!(read_step_data(&m, 0, 0, 0, 1).on);
        assert_eq!(read_step_data(&m, 0, 0, 0, 1).note, GRID_NOTE);

        // Copy the 2x4 block to page 1 (rows +16).
        let changed = copy_area_to_page(&mut m, 0, 0, 1, 0, 1, 0, 3);
        assert!(changed > 0);
        assert_eq!(
            read_step_data(&m, 0, 0, 1, 1).on,
            read_step_data(&m, 0, 0, 0, 1).on
        );
        assert_eq!(
            read_step_data(&m, 0, 0, 1, 1).note,
            read_step_data(&m, 0, 0, 0, 1).note
        );
    }

    #[test]
    fn grid_euclid_random_and_velocity_generators_are_deterministic() {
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
        // Rotate 2 shifts hits later by two steps (4-on-16 -> 2,6,10,14).
        assert_eq!(
            euclid_pattern(4, 16, 2),
            vec![
                false, false, true, false, false, false, true, false, false, false, true, false,
                false, false, true, false
            ]
        );

        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0, None).unwrap();
        assert_eq!(euclid_area(&mut m, 0, 0, 0, 0, 0, 15, 4, 16, 0), 4);
        for step in [0usize, 4, 8, 12] {
            let d = read_step_data(&m, 0, 0, 0, step);
            assert!(d.on);
            assert_eq!(d.note, GRID_NOTE);
            assert_eq!(d.level, 8);
        }
        assert!(!read_step_data(&m, 0, 0, 0, 1).on);

        // Random density 8/8 lights every target step deterministically.
        let mut m2 = build_demo_song();
        create_from_instrument_group(&mut m2, 0, None).unwrap();
        assert_eq!(random_area(&mut m2, 0, 0, 0, 1, 0, 15, 8, 42), 32);
        for col in 0..2 {
            for step in 0..16 {
                assert!(read_step_data(&m2, 0, col, 0, step).on);
            }
        }
        // Partial random fill is deterministic for a fixed seed.
        let mut a = build_demo_song();
        create_from_instrument_group(&mut a, 0, None).unwrap();
        let mut b = a.clone();
        let ca = random_area(&mut a, 0, 0, 0, 0, 0, 15, 4, 123)
            + random_area(&mut a, 0, 0, 1, 1, 0, 15, 4, 123);
        let cb = random_area(&mut b, 0, 0, 0, 0, 0, 15, 4, 123)
            + random_area(&mut b, 0, 0, 1, 1, 0, 15, 4, 123);
        assert_eq!(ca, cb);
        assert!(ca > 0 && ca < 32);
        assert_eq!(a.patterns[0].cells, b.patterns[0].cells);
    }
}
