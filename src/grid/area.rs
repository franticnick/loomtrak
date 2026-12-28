//! GRID rectangular area operations: rotate/flip/mirror/invert/random/Euclid.

use super::*;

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
