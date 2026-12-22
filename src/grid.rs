//! GRID device: a generic vertical step sequencer that maps one instrument
//! column to one pattern channel in a channel group named after its instrument
//! group. Time runs top-to-bottom like the Pattern editor; steps are ordinary
//! C-4 notes / instruments in the current pattern, so playback, WAV rendering
//! and XM/MOD export work without any engine special-casing.

use crate::drumsynth::{self, DrumVoice, KITS, VOICE_COUNT};
use crate::model::*;

/// Steps shown per GRID page (one 16-row bar).
pub const GRID_STEPS: usize = 16;
/// Note written for every GRID step (C-4).
pub const GRID_NOTE: u8 = 49;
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
    module.grid = Some(GridDevice {
        name,
        base_channel,
        columns,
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
    grid.columns
        .push(instrument.clamp(1, MAX_INSTRUMENTS as u8));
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
        grid.columns.pop();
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
        *cell = Cell {
            note: GRID_NOTE,
            instrument: ins,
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
}
