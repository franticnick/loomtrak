//! LOOM3 ACID bass sequencer helpers and page operations.

use super::*;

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

/// Short display name + one-line character blurb for the built-in LOOM3
/// presets, in `presets_for_model(SoundModel::Acid)` order. Shown on the
/// GRID setup preset cards and in hover hints.
pub static LOOM3_PRESET_CARDS: [(&str, &str); 10] = [
    ("Classic", "303 squelch"),
    ("Deep Sub", "sub rumble"),
    ("Square", "square acid"),
    ("Scream", "screaming"),
    ("Hard Acid", "overdriven"),
    ("Liquid", "smooth glide"),
    ("Sub Drive", "sub + drive"),
    ("Slow Sweep", "slow sweep"),
    ("Rubber Glide", "bouncy glide"),
    ("Bright Pluck", "bright pluck"),
];

/// Global Sound Lab preset indices for the built-in LOOM3 acid bank.
pub fn loom3_preset_indices() -> Vec<usize> {
    crate::synth::presets_for_model(crate::synth::SoundModel::Acid)
}

/// Hover description for a built-in LOOM3 preset index.
pub fn loom3_preset_hint(preset_idx: usize) -> String {
    let info = crate::synth::preset_info(preset_idx);
    let blurb = loom3_preset_indices()
        .iter()
        .position(|&idx| idx == preset_idx)
        .and_then(|pos| LOOM3_PRESET_CARDS.get(pos))
        .map(|&(_, blurb)| blurb)
        .unwrap_or("LOOM3 acid preset");
    format!("{} - {}", info.name, blurb)
}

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

/// Unique GRID/display name among existing GRIDs, instrument groups and
/// channel groups (appends " 2", " 3", ... like the group helpers).
fn unique_grid_name(module: &Module, base: &str) -> String {
    let taken = |name: &str| {
        module
            .grids
            .iter()
            .any(|g| g.name.eq_ignore_ascii_case(name))
            || module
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

fn create_loom3_grid(
    module: &mut Module,
    base_channel: Option<usize>,
    base_name: &str,
    preset_name: &str,
    params: &crate::synth::SoundParams,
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
    let name = unique_grid_name(module, base_name);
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
    let mut sample = crate::synth::generate_sound(params, preset_name);
    sample.generator = Some(Box::new(params.clone()));
    let mut ins = Instrument::default();
    ins.name = name.clone();
    ins.sample_map = [0; 96];
    ins.samples.push(sample);
    // Install the GRID first so any failure leaves the module untouched.
    let idx = install_grid(module, layout.name, layout.base_channel, layout.columns)?;
    module.instruments[slot] = ins;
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

/// Create a fresh **Loom3 Classic** instrument in a free slot and attach a
/// 1-column `GridDevice` (default note `C-3`) non-destructively.
pub fn create_loom3_acid(
    module: &mut Module,
    base_channel: Option<usize>,
) -> Result<usize, String> {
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
    create_loom3_grid(module, base_channel, "LOOM3", "Loom3 Classic", &params)
}

/// Create a 1-column LOOM3 ACID GRID from a named LOOM3 preset (built-in or
/// custom user preset resolved by the caller). The GRID is named after the
/// preset (e.g. `LOOM3 SCREAM`) and keeps the same root-note and scale
/// defaults as [`create_loom3_acid`].
pub fn create_loom3_acid_from_preset(
    module: &mut Module,
    base_channel: Option<usize>,
    preset_name: &str,
    params: &crate::synth::SoundParams,
) -> Result<usize, String> {
    if params.model != crate::synth::SoundModel::Acid {
        return Err(format!("'{preset_name}' is not a LOOM3 preset"));
    }
    let trimmed = preset_name.trim();
    let short = trimmed
        .strip_prefix("Loom3 ")
        .or_else(|| trimmed.strip_prefix("loom3 "))
        .or_else(|| trimmed.strip_prefix("LOOM3 "))
        .unwrap_or(trimmed)
        .trim();
    let short = if short.is_empty() { "Acid" } else { short };
    let base = format!("LOOM3 {}", short.to_uppercase());
    create_loom3_grid(module, base_channel, &base, preset_name, params)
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
