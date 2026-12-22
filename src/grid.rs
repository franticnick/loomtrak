//! GRID device: a generic step grid that maps one row to one pattern channel
//! in a channel group named after its instrument group. Steps are ordinary
//! C-4 notes / instruments in the current pattern, so playback, WAV rendering
//! and XM/MOD export work without any engine special-casing.

use crate::drumsynth::{self, DrumVoice, KITS, VOICE_COUNT};
use crate::model::*;

/// Steps shown per GRID page (one 16-row bar).
pub const GRID_STEPS: usize = 16;
/// Note written for every GRID step (C-4).
pub const GRID_NOTE: u8 = 49;
/// Maximum rows shown on the GRID screen at once.
pub const GRID_ROWS_VISIBLE: usize = 20;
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

fn instrument_slot_is_empty(ins: &Instrument) -> bool {
    !ins.has_samples()
        && ins.name.trim().is_empty()
        && ins.samples.iter().all(|s| s.name.trim().is_empty())
}

fn group_overlaps_instrument(group: &InstrumentGroup, start: usize, count: usize) -> bool {
    let end = start + count;
    let g_end = group.start.saturating_add(group.count);
    start < g_end && end > group.start
}

fn grid_layout(module: &Module, name: String, instruments: &[u8]) -> Result<GridDevice, String> {
    let rows: Vec<u8> = instruments.iter().rev().copied().collect();
    let n = rows.len();
    if n == 0 {
        return Err("Choose a non-empty instrument group for GRID".to_string());
    }
    if n > MAX_CHANNELS {
        return Err(format!(
            "GRID needs {n} channels, but the module limit is {MAX_CHANNELS}"
        ));
    }
    let base = module.channels;
    if base + n > MAX_CHANNELS {
        return Err(format!(
            "GRID needs {n} new channels (only {} of {} channels free)",
            MAX_CHANNELS - base,
            MAX_CHANNELS
        ));
    }
    Ok(GridDevice {
        name,
        base_channel: base,
        rows,
    })
}

fn install_grid(
    module: &mut Module,
    name: String,
    base_channel: usize,
    rows: Vec<u8>,
) -> Result<(), String> {
    let need = base_channel + rows.len();
    grow_channels(module, need)?;
    module.channel_groups.push(ChannelGroup {
        name: name.clone(),
        start: base_channel,
        count: rows.len(),
        collapsed: false,
    });
    module.sanitize_channel_groups();
    module.grid = Some(GridDevice {
        name,
        base_channel,
        rows,
    });
    module.modified = true;
    Ok(())
}

/// Create a GRID device from a sidebar instrument group. All members become
/// rows (the lowest slot is the bottom row, the highest slot the top row) and
/// own freshly appended, contiguous channels in a matching channel group.
pub fn create_from_instrument_group(module: &mut Module, group_idx: usize) -> Result<(), String> {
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
    let layout = grid_layout(module, group.name.clone(), &instruments)?;
    install_grid(module, layout.name, layout.base_channel, layout.rows)?;
    Ok(())
}

/// Create a built-in drum kit (samples rendered procedurally by
/// [`crate::drumsynth`]) in free instrument slots, plus an instrument group,
/// matching channel group and GRID device.
pub fn create_from_kit(module: &mut Module, kit_idx: usize) -> Result<(), String> {
    if module.grid.is_some() {
        return Err("A GRID device already exists".to_string());
    }
    let kit = &KITS[kit_idx % KITS.len()];
    let total = module.instruments.len().min(MAX_INSTRUMENTS);
    let mut slot = None;
    for start in 0..=total.saturating_sub(VOICE_COUNT) {
        let empty = (start..start + VOICE_COUNT).all(|i| {
            instrument_slot_is_empty(&module.instruments[i])
                && !module
                    .instrument_groups
                    .iter()
                    .any(|g| group_overlaps_instrument(g, i, 1))
        });
        if empty {
            slot = Some(start);
            break;
        }
    }
    let start = slot.ok_or_else(|| {
        format!(
            "No {} free consecutive instrument slots for the {} kit",
            VOICE_COUNT, kit.name
        )
    })?;
    let instruments: Vec<u8> = (0..VOICE_COUNT).map(|i| (start + i + 1) as u8).collect();
    let layout = grid_layout(module, kit.name.to_string(), &instruments)?;

    for voice in DrumVoice::ALL {
        let idx = start + voice.index();
        let sample = drumsynth::make_sample(voice, &kit.voices[voice.index()], kit.grit);
        let mut ins = Instrument::default();
        ins.name = format!("{} {}", kit.name, voice_display_name(voice));
        ins.sample_map = [0; 96];
        ins.samples.push(sample);
        module.instruments[idx] = ins;
    }
    module.instrument_groups.push(InstrumentGroup {
        name: kit.name.to_string(),
        start,
        count: VOICE_COUNT,
        collapsed: false,
    });
    module.sanitize_instrument_groups();
    install_grid(module, layout.name, layout.base_channel, layout.rows)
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
    (grid.base_channel, grid.base_channel + grid.rows.len())
}

/// Append one row at the end (bottom) of the GRID. Only allowed when the GRID
/// channel block is still at the end of the module's channel list so channel
/// indices never shift.
pub fn append_row(module: &mut Module, instrument: u8) -> Result<usize, String> {
    let grid = module
        .grid
        .clone()
        .ok_or_else(|| "Create a GRID device first".to_string())?;
    let old_len = grid.rows.len();
    let base = grid.base_channel;
    if old_len >= MAX_CHANNELS - base {
        return Err(format!(
            "GRID channel limit reached ({} rows / {} channels)",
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
    grid.rows.push(instrument.clamp(1, MAX_INSTRUMENTS as u8));
    module.modified = true;
    Ok(old_len)
}

/// Remove the last (bottom) row and its trailing channel. Refuses to remove
/// the final remaining row or when the GRID block is no longer at the end.
pub fn remove_last_row(module: &mut Module) -> Result<(usize, u8), String> {
    let grid = module
        .grid
        .clone()
        .ok_or_else(|| "No GRID device".to_string())?;
    let old_len = grid.rows.len();
    if old_len <= 1 {
        return Err("GRID must keep at least one row".to_string());
    }
    let base = grid.base_channel;
    if base + old_len != module.channels {
        return Err("GRID channels are not at the end of the channel list".to_string());
    }
    let removed_row = old_len - 1;
    let removed_ins = grid.rows[removed_row];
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
        grid.rows.pop();
    }
    module.modified = true;
    Ok((removed_row, removed_ins))
}

/// Change the instrument assigned to one GRID row. Existing note hits on that
/// row's channel are remapped to the new instrument so the whole row plays the
/// chosen sound immediately.
pub fn set_row_instrument(module: &mut Module, row: usize, instrument: u8) -> Result<(), String> {
    let grid = module
        .grid
        .clone()
        .ok_or_else(|| "No GRID device".to_string())?;
    if row >= grid.rows.len() {
        return Err("GRID row out of range".to_string());
    }
    let new_ins = instrument.clamp(1, MAX_INSTRUMENTS as u8);
    let old_ins = grid.rows[row];
    if old_ins == new_ins {
        return Ok(());
    }
    let ch = grid.channel_for_row(row);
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
        grid.rows[row] = new_ins;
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

/// Read whether the grid step is lit and/or accented. Accents use a high
/// volume-column value above the sample's normal volume.
pub fn read_step(module: &Module, pat_idx: usize, row: usize, page: usize, step: usize) -> bool {
    let Some(grid) = module.grid.as_ref() else {
        return false;
    };
    let Some(&ins) = grid.rows.get(row) else {
        return false;
    };
    let ch = grid.channel_for_row(row);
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
/// clears it only when it belongs to that row's instrument, leaving unrelated
/// user events alone.
pub fn write_step(
    module: &mut Module,
    pat_idx: usize,
    row: usize,
    page: usize,
    step: usize,
    on: bool,
) -> bool {
    let Some(grid) = module.grid.as_ref() else {
        return false;
    };
    if row >= grid.rows.len() {
        return false;
    }
    let ins = grid.rows[row];
    let ch = grid.channel_for_row(row);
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
    fn grid_from_instrument_group_allocates_channels_and_reverses_rows() {
        let mut m = build_demo_song();
        let old_channels = m.channels;
        create_from_instrument_group(&mut m, 0).unwrap();
        let grid = m.grid.clone().unwrap();
        assert_eq!(grid.name, "DRUMS");
        assert_eq!(grid.base_channel, old_channels);
        assert_eq!(grid.rows, vec![4, 3, 2, 1]);
        assert_eq!(m.channels, old_channels + 4);
        let group = m
            .channel_groups
            .iter()
            .find(|g| g.name == "DRUMS")
            .expect("matching channel group");
        assert_eq!((group.start, group.count), (old_channels, 4));
        // Kick (instrument 1) is the bottom row, Open Hat (4) the top row.
        assert_eq!(grid.rows.last().copied(), Some(1));
        assert_eq!(grid.rows.first().copied(), Some(4));
    }

    #[test]
    fn grid_kit_creates_ten_instruments_and_separate_channels() {
        let mut m = build_demo_song();
        let old_channels = m.channels;
        create_from_kit(&mut m, 0).unwrap();
        let grid = m.grid.clone().unwrap();
        assert_eq!(grid.name, "BOOM");
        assert_eq!(grid.rows.len(), VOICE_COUNT);
        assert_eq!(m.channels, old_channels + VOICE_COUNT);
        let kit_group = m
            .instrument_groups
            .iter()
            .find(|g| g.name == "BOOM")
            .expect("kit instrument group");
        assert_eq!(kit_group.count, VOICE_COUNT);
        let kick_ins = grid.rows.last().copied().unwrap() as usize;
        let cymbal_ins = grid.rows.first().copied().unwrap() as usize;
        assert!(m.instruments[kick_ins - 1].name.ends_with("Kick"));
        assert!(m.instruments[cymbal_ins - 1].name.ends_with("Cymbal"));
        for voice in DrumVoice::ALL {
            let ins_num = kit_group.start + voice.index() + 1;
            assert!(grid.rows.contains(&(ins_num as u8)));
            let ins = &m.instruments[ins_num - 1];
            assert!(ins.has_samples());
        }
        // Every row owns a distinct channel (no shared tom/hat lanes).
        let mut channels: Vec<usize> = (0..grid.rows.len())
            .map(|r| grid.channel_for_row(r))
            .collect();
        channels.sort_unstable();
        channels.dedup();
        assert_eq!(channels.len(), VOICE_COUNT);
    }

    #[test]
    fn grid_step_read_write_and_row_instrument_change() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0).unwrap();
        let grid = m.grid.clone().unwrap();
        let row = grid.rows.len() - 1; // kick bottom row
        assert!(!read_step(&m, 0, row, 0, 0));
        assert!(write_step(&mut m, 0, row, 0, 0, true));
        assert!(read_step(&m, 0, row, 0, 0));
        let ch = grid.channel_for_row(row);
        let cell = m.patterns[0].get(0, ch, m.channels);
        assert_eq!(cell.note, GRID_NOTE);
        assert_eq!(cell.instrument, grid.rows[row]);
        assert!(write_step(&mut m, 0, row, 1, 3, true));
        assert!(read_step(&m, 0, row, 1, 3));
        // Change the row instrument: existing hits are remapped.
        set_row_instrument(&mut m, row, 9).unwrap();
        assert!(read_step(&m, 0, row, 0, 0));
        assert_eq!(m.patterns[0].get(0, ch, m.channels).instrument, 9);
        assert_eq!(m.grid.as_ref().unwrap().rows[row], 9);
        // Turning the step off clears only that row's hit.
        assert!(write_step(&mut m, 0, row, 0, 0, false));
        assert!(!read_step(&m, 0, row, 0, 0));
        assert!(read_step(&m, 0, row, 1, 3));
    }

    #[test]
    fn grid_rows_only_append_and_remove_at_the_end() {
        let mut m = build_demo_song();
        create_from_instrument_group(&mut m, 0).unwrap();
        let base = m.channels;
        let appended = append_row(&mut m, 2).unwrap();
        assert_eq!(appended, 4);
        assert_eq!(m.channels, base + 1);
        assert_eq!(m.grid.as_ref().unwrap().rows.last().copied(), Some(2));
        let (removed_row, ins) = remove_last_row(&mut m).unwrap();
        assert_eq!(removed_row, 4);
        assert_eq!(ins, 2);
        assert_eq!(m.channels, base);
        assert_eq!(m.grid.as_ref().unwrap().rows.len(), 4);
        // Refuses to remove the last remaining row.
        for _ in 0..3 {
            remove_last_row(&mut m).unwrap();
        }
        assert_eq!(m.grid.as_ref().unwrap().rows.len(), 1);
        assert!(remove_last_row(&mut m).is_err());
        // Refuses append when the GRID channel block is not at the channel tail.
        let old = m.channels;
        m.channels += 1;
        for pat in &mut m.patterns {
            pat.resize_channels(m.channels, old);
        }
        assert!(append_row(&mut m, 1).is_err());
    }
}
