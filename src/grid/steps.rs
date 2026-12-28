//! GRID step reading/writing, painting and velocity helpers.

use super::*;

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

pub(crate) fn step_cell_mut(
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
pub(crate) fn resolve_step_instrument(instrument: u8, column_default: u8) -> u8 {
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
pub(crate) fn apply_grid_data(
    cell: &mut Cell,
    ins: u8,
    root: u8,
    data: GridStepData,
    is_acid: bool,
) -> bool {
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

pub(crate) fn read_cell_grid_data(cell: &Cell) -> GridStepData {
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
