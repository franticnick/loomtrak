//! Native LoomTrak project container (`.loomtrak`).
//!
//! A project embeds a standard XM image (all patterns, samples and instruments)
//! plus non-destructive metadata that XM/MOD cannot store: the Song Arranger
//! lane matrix, Pattern editor channel groups (trailing `GRPS` chunk),
//! sidebar instrument groups (trailing `IGRP` chunk), the GRID step device
//! (trailing `GRID` chunk), legacy instrument-level ChipTune/SID patches
//! (trailing `SIDI` chunk), per-cell exact SID import automation (trailing
//! `SIDA`, `SIDM` and `SIDR` chunks for frequency/pulse, modulator and
//! ADSR/control automation), and Sound Lab generator recipes for generated
//! samples including layer-format SID voices (trailing `SNDG` chunk). Baked XM
//! multisamples stay in the embedded XM image for export and fallback playback.
//! Files remain self-contained.

use std::fs;
use std::path::Path;

use crate::error::{format_err, Result};
use crate::model::*;
use crate::xm;

const MAGIC: &[u8; 16] = b"LOOMTRAK-PROJECT";
const VERSION: u32 = 1;

pub fn is_project_data(data: &[u8]) -> bool {
    data.len() >= MAGIC.len() && &data[..MAGIC.len()] == MAGIC
}

fn push_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn read_u32(data: &[u8], pos: &mut usize) -> Result<u32> {
    if *pos + 4 > data.len() {
        return format_err("truncated LoomTrak project");
    }
    let v = u32::from_le_bytes(data[*pos..*pos + 4].try_into().unwrap());
    *pos += 4;
    Ok(v)
}

fn read_u16(data: &[u8], pos: &mut usize) -> Result<u16> {
    if *pos + 2 > data.len() {
        return format_err("truncated LoomTrak project");
    }
    let v = u16::from_le_bytes(data[*pos..*pos + 2].try_into().unwrap());
    *pos += 2;
    Ok(v)
}

pub fn encode_project(module: &Module) -> Result<Vec<u8>> {
    let xm_bytes = xm::write_xm(module)?;
    let mut out = Vec::with_capacity(64 + xm_bytes.len());
    out.extend_from_slice(MAGIC);
    push_u32(&mut out, VERSION);
    push_u32(&mut out, xm_bytes.len() as u32);
    match &module.arranger {
        Some(arr) if module.has_arranger_overrides() => {
            out.push(1);
            let slots = arr.slots.len().min(MAX_ORDERS);
            let channels = module.channels.clamp(1, MAX_CHANNELS);
            push_u32(&mut out, slots as u32);
            push_u32(&mut out, channels as u32);
            for slot in 0..slots {
                for ch in 0..channels {
                    let lane = arr
                        .slots
                        .get(slot)
                        .and_then(|l| l.get(ch))
                        .copied()
                        .unwrap_or(LaneRef::Primary);
                    match lane {
                        LaneRef::Primary => out.push(0),
                        LaneRef::Off => out.push(1),
                        LaneRef::Pattern(p) => {
                            out.push(2);
                            out.extend_from_slice(&p.to_le_bytes());
                        }
                    }
                }
            }
        }
        _ => out.push(0),
    }
    out.extend_from_slice(&xm_bytes);
    // Optional trailing metadata chunk; older readers ignore trailing bytes.
    if !module.channel_groups.is_empty() {
        out.extend_from_slice(b"GRPS");
        push_u32(&mut out, module.channel_groups.len() as u32);
        for g in &module.channel_groups {
            let name = g.name.as_bytes();
            push_u32(&mut out, name.len() as u32);
            out.extend_from_slice(name);
            push_u32(&mut out, g.start as u32);
            push_u32(&mut out, g.count as u32);
            out.push(u8::from(g.collapsed));
        }
    }
    if !module.instrument_groups.is_empty() {
        out.extend_from_slice(b"IGRP");
        push_u32(&mut out, module.instrument_groups.len() as u32);
        for g in &module.instrument_groups {
            let name = g.name.as_bytes();
            push_u32(&mut out, name.len() as u32);
            out.extend_from_slice(name);
            push_u32(&mut out, g.start as u32);
            push_u32(&mut out, g.count as u32);
            out.push(u8::from(g.collapsed));
        }
    }
    if module.grids.len() == 1 {
        // Keep the original single-GRID trailing chunk for compatibility.
        let grid = &module.grids[0];
        out.extend_from_slice(b"GRID");
        let name = grid.name.as_bytes();
        push_u32(&mut out, name.len() as u32);
        out.extend_from_slice(name);
        push_u32(&mut out, grid.base_channel as u32);
        push_u32(&mut out, grid.columns.len() as u32);
        out.extend_from_slice(&grid.columns);
        // Optional per-column root notes and scale/key (appended only when
        // non-default, so ordinary GRID projects keep the original chunk shape).
        let non_default_notes = grid.notes.len() == grid.columns.len()
            && grid.notes.iter().any(|&n| n != DEFAULT_GRID_NOTE);
        let non_default_scale = grid.scale_root_pc() != 0 || grid.scale_idx() != 0;
        if non_default_scale {
            for col in 0..grid.columns.len() {
                out.push(grid.root_note(col));
            }
            out.push(grid.scale_root_pc());
            out.push(grid.scale_idx() as u8);
        } else if non_default_notes {
            out.extend_from_slice(&grid.notes);
        }
    } else if !module.grids.is_empty() {
        // Multiple GRID instruments use a self-describing list chunk.
        out.extend_from_slice(b"GRDS");
        push_u32(&mut out, module.grids.len() as u32);
        for grid in &module.grids {
            let name = grid.name.as_bytes();
            push_u32(&mut out, name.len() as u32);
            out.extend_from_slice(name);
            push_u32(&mut out, grid.base_channel as u32);
            push_u32(&mut out, grid.columns.len() as u32);
            out.extend_from_slice(&grid.columns);
            for col in 0..grid.columns.len() {
                out.push(grid.root_note(col));
            }
        }
        // Optional trailing scale/key bytes (root pitch class + scale index)
        // for each grid when any GRID uses a non-default scale.
        if module
            .grids
            .iter()
            .any(|g| g.scale_root_pc() != 0 || g.scale_idx() != 0)
        {
            for grid in &module.grids {
                out.push(grid.scale_root_pc());
                out.push(grid.scale_idx() as u8);
            }
        }
    }
    if module.instruments.iter().any(|ins| ins.sid.is_some()) {
        out.extend_from_slice(b"SIDI");
        let count = module
            .instruments
            .iter()
            .filter(|ins| ins.sid.is_some())
            .count() as u32;
        push_u32(&mut out, count);
        for (idx, ins) in module.instruments.iter().enumerate() {
            if let Some(patch) = &ins.sid {
                push_u32(&mut out, idx as u32);
                crate::sid::encode_patch(patch, &mut out);
            }
        }
    }
    // Binary-stable XM payload cannot carry hidden per-cell SID automation;
    // append it as a sparse list of (pattern, cell index, freq, pulse) rows.
    let sid_cells: Vec<(u32, u32, u16, u16)> = module
        .patterns
        .iter()
        .enumerate()
        .flat_map(|(pi, pat)| {
            pat.cells
                .iter()
                .enumerate()
                .filter(|(_, c)| c.sid_freq != 0 || c.sid_pw != 0)
                .map(move |(ci, c)| (pi as u32, ci as u32, c.sid_freq, c.sid_pw))
        })
        .collect();
    if !sid_cells.is_empty() {
        out.extend_from_slice(b"SIDA");
        push_u32(&mut out, sid_cells.len() as u32);
        for (pi, ci, freq, pw) in sid_cells {
            push_u32(&mut out, pi);
            push_u32(&mut out, ci);
            out.extend_from_slice(&freq.to_le_bytes());
            out.extend_from_slice(&pw.to_le_bytes());
        }
    }
    // Hidden exact modulator-oscillator frequencies for imported ring/sync
    // automation, stored separately so older SIDA entries stay compatible.
    let sid_mod_cells: Vec<(u32, u32, u16)> = module
        .patterns
        .iter()
        .enumerate()
        .flat_map(|(pi, pat)| {
            pat.cells
                .iter()
                .enumerate()
                .filter(|(_, c)| c.sid_mod_freq != 0)
                .map(move |(ci, c)| (pi as u32, ci as u32, c.sid_mod_freq))
        })
        .collect();
    if !sid_mod_cells.is_empty() {
        out.extend_from_slice(b"SIDM");
        push_u32(&mut out, sid_mod_cells.len() as u32);
        for (pi, ci, freq) in sid_mod_cells {
            push_u32(&mut out, pi);
            push_u32(&mut out, ci);
            out.extend_from_slice(&freq.to_le_bytes());
        }
    }
    // Hidden captured ADSR + waveform/control register writes (supports
    // mid-note envelope/waveform changes and release-tail choking in imported
    // SID songs).
    let sid_adsr_cells: Vec<(u32, u32, u8, u8, u8)> = module
        .patterns
        .iter()
        .enumerate()
        .flat_map(|(pi, pat)| {
            pat.cells
                .iter()
                .enumerate()
                .filter(|(_, c)| c.sid_ad != 0 || c.sid_sr != 0 || c.sid_ctrl != 0)
                .map(move |(ci, c)| {
                    (
                        pi as u32,
                        ci as u32,
                        c.sid_ad.saturating_sub(1) as u8,
                        c.sid_sr.saturating_sub(1) as u8,
                        c.sid_ctrl.saturating_sub(1) as u8,
                    )
                })
        })
        .collect();
    if !sid_adsr_cells.is_empty() {
        out.extend_from_slice(b"SIDR");
        push_u32(&mut out, sid_adsr_cells.len() as u32);
        for (pi, ci, ad, sr, ctrl) in sid_adsr_cells {
            push_u32(&mut out, pi);
            push_u32(&mut out, ci);
            out.push(ad);
            out.push(sr);
            out.push(ctrl);
        }
    }
    // Sound Lab recipes let Synth/Drum/FX samples reopen with editable
    // parameters after saving. Stored by (instrument, sample) index.
    let recipes: Vec<(u32, u32, &crate::synth::SoundParams)> = module
        .instruments
        .iter()
        .enumerate()
        .flat_map(|(ii, ins)| {
            ins.samples.iter().enumerate().filter_map(move |(si, smp)| {
                smp.generator.as_deref().map(|p| (ii as u32, si as u32, p))
            })
        })
        .collect();
    if !recipes.is_empty() {
        out.extend_from_slice(b"SNDG");
        push_u32(&mut out, recipes.len() as u32);
        for (ii, si, params) in recipes {
            push_u32(&mut out, ii);
            push_u32(&mut out, si);
            crate::synth::encode_sound_params(params, &mut out);
        }
    }
    Ok(out)
}

fn read_group_records(
    data: &[u8],
    pos: &mut usize,
    max: usize,
    label: &str,
) -> Result<Vec<(String, usize, usize, bool)>> {
    let count = read_u32(data, pos)? as usize;
    if count > max {
        return format_err(format!(
            "LoomTrak project {label} group count exceeds limit"
        ));
    }
    let mut groups = Vec::with_capacity(count);
    for _ in 0..count {
        let name_len = read_u32(data, pos)? as usize;
        if name_len > 256 || *pos + name_len > data.len() {
            return format_err(format!("invalid LoomTrak project {label} group name"));
        }
        let name = String::from_utf8(data[*pos..*pos + name_len].to_vec())
            .map_err(|_| crate::error::Ft2Error::Format("invalid group name".into()))?;
        *pos += name_len;
        let start = read_u32(data, pos)? as usize;
        let count = read_u32(data, pos)? as usize;
        if *pos >= data.len() {
            return format_err(format!("truncated LoomTrak project {label} groups"));
        }
        let collapsed = match data[*pos] {
            0 => false,
            1 => true,
            other => {
                return format_err(format!(
                    "invalid LoomTrak project {label} group flag {other}"
                ))
            }
        };
        *pos += 1;
        groups.push((name, start, count, collapsed));
    }
    Ok(groups)
}

pub fn parse_project(data: &[u8]) -> Result<Module> {
    if !is_project_data(data) {
        return format_err("not a LoomTrak project file");
    }
    let mut pos = MAGIC.len();
    let version = read_u32(data, &mut pos)?;
    if version != VERSION {
        return format_err(format!(
            "unsupported LoomTrak project version {version} (expected {VERSION})"
        ));
    }
    let xm_len = read_u32(data, &mut pos)? as usize;
    if pos >= data.len() {
        return format_err("truncated LoomTrak project metadata");
    }
    let arranger_present = data[pos];
    pos += 1;
    let mut arranger: Option<Arranger> = None;
    if arranger_present != 0 {
        let slots = read_u32(data, &mut pos)? as usize;
        let channels = read_u32(data, &mut pos)? as usize;
        if slots > MAX_ORDERS || channels > MAX_CHANNELS {
            return format_err("LoomTrak project arranger exceeds tracker limits");
        }
        let mut lanes = Vec::with_capacity(slots);
        for _ in 0..slots {
            let mut row = Vec::with_capacity(channels);
            for _ in 0..channels {
                if pos >= data.len() {
                    return format_err("truncated LoomTrak project arranger lanes");
                }
                let tag = data[pos];
                pos += 1;
                let lane = match tag {
                    0 => LaneRef::Primary,
                    1 => LaneRef::Off,
                    2 => LaneRef::Pattern(read_u16(data, &mut pos)?),
                    _ => return format_err(format!("invalid arranger lane tag {tag}")),
                };
                row.push(lane);
            }
            lanes.push(row);
        }
        arranger = Some(Arranger { slots: lanes });
    }
    if pos + xm_len > data.len() {
        return format_err("truncated LoomTrak project module data");
    }
    let mut module = xm::parse_xm(&data[pos..pos + xm_len])?;
    module.arranger = arranger;
    pos += xm_len;
    let mut saw_grps = false;
    let mut saw_igrp = false;
    let mut saw_grid = false;
    let mut saw_grds = false;
    let mut saw_sidi = false;
    let mut saw_sida = false;
    let mut saw_sidm = false;
    let mut saw_sidr = false;
    let mut saw_sndg = false;
    while pos < data.len() {
        if pos + 4 > data.len() {
            return format_err("unexpected trailing bytes in LoomTrak project");
        }
        let tag = &data[pos..pos + 4];
        if tag == b"GRPS" && !saw_grps {
            pos += 4;
            let groups = read_group_records(data, &mut pos, MAX_CHANNEL_GROUPS, "channel")?;
            module.channel_groups = groups
                .into_iter()
                .map(|(name, start, count, collapsed)| ChannelGroup {
                    name,
                    start,
                    count,
                    collapsed,
                })
                .collect();
            saw_grps = true;
        } else if tag == b"IGRP" && !saw_igrp {
            pos += 4;
            let groups = read_group_records(data, &mut pos, MAX_INSTRUMENT_GROUPS, "instrument")?;
            module.instrument_groups = groups
                .into_iter()
                .map(|(name, start, count, collapsed)| InstrumentGroup {
                    name,
                    start,
                    count,
                    collapsed,
                })
                .collect();
            saw_igrp = true;
        } else if tag == b"GRID" && !saw_grid {
            pos += 4;
            let name_len = read_u32(data, &mut pos)? as usize;
            if name_len > 256 || pos + name_len > data.len() {
                return format_err("invalid LoomTrak project GRID name");
            }
            let name = String::from_utf8(data[pos..pos + name_len].to_vec())
                .map_err(|_| crate::error::Ft2Error::Format("invalid GRID name".into()))?;
            pos += name_len;
            let base_channel = read_u32(data, &mut pos)? as usize;
            let column_count = read_u32(data, &mut pos)? as usize;
            if base_channel >= MAX_CHANNELS
                || column_count == 0
                || column_count > MAX_CHANNELS
                || base_channel + column_count > MAX_CHANNELS
            {
                return format_err("invalid LoomTrak project GRID channels");
            }
            if pos + column_count > data.len() {
                return format_err("truncated LoomTrak project GRID columns");
            }
            let mut columns = Vec::with_capacity(column_count);
            for _ in 0..column_count {
                let ins = data[pos];
                pos += 1;
                if ins == 0 || ins as usize > MAX_INSTRUMENTS {
                    return format_err("invalid LoomTrak project GRID instrument");
                }
                columns.push(ins);
            }
            // Newer projects append one root note byte per column after the
            // columns; newer ones may also append two scale/key bytes (root
            // pitch class + scale index) after the notes.
            let remaining = data.len() - pos;
            let mut notes = vec![DEFAULT_GRID_NOTE; column_count];
            let mut scale_root = 0u8;
            let mut scale = 0u8;
            if remaining == column_count || remaining == column_count + 2 {
                for note in &mut notes {
                    let n = data[pos];
                    pos += 1;
                    if !(1..=96).contains(&n) {
                        return format_err("invalid LoomTrak project GRID note");
                    }
                    *note = n;
                }
                if remaining == column_count + 2 {
                    scale_root = data[pos];
                    scale = data[pos + 1];
                    pos += 2;
                    if scale_root >= 12 || scale as usize >= JAM_SCALES.len() {
                        return format_err("invalid LoomTrak project GRID scale");
                    }
                }
            }
            module.grids.push(GridDevice {
                name,
                base_channel,
                columns,
                notes,
                scale_root,
                scale,
            });
            saw_grid = true;
        } else if tag == b"GRDS" && !saw_grds {
            pos += 4;
            let count = read_u32(data, &mut pos)? as usize;
            if count == 0 || count > MAX_CHANNELS {
                return format_err("invalid LoomTrak project GRID count");
            }
            let mut grids = Vec::with_capacity(count);
            for _ in 0..count {
                let name_len = read_u32(data, &mut pos)? as usize;
                if name_len > 256 || pos + name_len > data.len() {
                    return format_err("invalid LoomTrak project GRID name");
                }
                let name = String::from_utf8(data[pos..pos + name_len].to_vec())
                    .map_err(|_| crate::error::Ft2Error::Format("invalid GRID name".into()))?;
                pos += name_len;
                let base_channel = read_u32(data, &mut pos)? as usize;
                let column_count = read_u32(data, &mut pos)? as usize;
                if base_channel >= MAX_CHANNELS
                    || column_count == 0
                    || column_count > MAX_CHANNELS
                    || base_channel + column_count > MAX_CHANNELS
                {
                    return format_err("invalid LoomTrak project GRID channels");
                }
                if pos + column_count > data.len() {
                    return format_err("truncated LoomTrak project GRID columns");
                }
                let mut columns = Vec::with_capacity(column_count);
                for _ in 0..column_count {
                    let ins = data[pos];
                    pos += 1;
                    if ins == 0 || ins as usize > MAX_INSTRUMENTS {
                        return format_err("invalid LoomTrak project GRID instrument");
                    }
                    columns.push(ins);
                }
                if pos + column_count > data.len() {
                    return format_err("truncated LoomTrak project GRID notes");
                }
                let mut notes = Vec::with_capacity(column_count);
                for _ in 0..column_count {
                    let n = data[pos];
                    pos += 1;
                    if !(1..=96).contains(&n) {
                        return format_err("invalid LoomTrak project GRID note");
                    }
                    notes.push(n);
                }
                grids.push(GridDevice {
                    name,
                    base_channel,
                    columns,
                    notes,
                    scale_root: 0,
                    scale: 0,
                });
            }
            if data.len() - pos == count * 2 {
                for grid in &mut grids {
                    let root = data[pos];
                    let scale = data[pos + 1];
                    pos += 2;
                    if root >= 12 || scale as usize >= JAM_SCALES.len() {
                        return format_err("invalid LoomTrak project GRID scale");
                    }
                    grid.scale_root = root;
                    grid.scale = scale;
                }
            }
            module.grids = grids;
            saw_grds = true;
        } else if tag == b"SIDI" && !saw_sidi {
            pos += 4;
            let count = read_u32(data, &mut pos)? as usize;
            if count > MAX_INSTRUMENTS {
                return format_err("LoomTrak project SID patch count exceeds limit");
            }
            for _ in 0..count {
                let idx = read_u32(data, &mut pos)? as usize;
                if idx >= MAX_INSTRUMENTS {
                    return format_err("invalid LoomTrak project SID instrument index");
                }
                let patch = crate::sid::decode_patch(data, &mut pos)?;
                if let Some(ins) = module.instruments.get_mut(idx) {
                    ins.sid = Some(patch);
                }
            }
            saw_sidi = true;
        } else if tag == b"SIDA" && !saw_sida {
            pos += 4;
            let count = read_u32(data, &mut pos)? as usize;
            if count > 8_000_000 || pos + count.saturating_mul(12) > data.len() {
                return format_err("invalid LoomTrak project SID cell automation count");
            }
            let mut entries = Vec::with_capacity(count);
            for _ in 0..count {
                let pi = read_u32(data, &mut pos)? as usize;
                let ci = read_u32(data, &mut pos)? as usize;
                let freq = read_u16(data, &mut pos)?;
                let pw = read_u16(data, &mut pos)?;
                let valid = module.patterns.get(pi).is_some_and(|p| ci < p.cells.len());
                if !valid {
                    return format_err("invalid LoomTrak project SID cell automation index");
                }
                entries.push((pi, ci, freq, pw));
            }
            for (pi, ci, freq, pw) in entries {
                if let Some(cell) = module.patterns[pi].cells.get_mut(ci) {
                    cell.sid_freq = freq;
                    cell.sid_pw = pw.min(0x0FFF);
                }
            }
            saw_sida = true;
        } else if tag == b"SIDM" && !saw_sidm {
            pos += 4;
            let count = read_u32(data, &mut pos)? as usize;
            if count > 8_000_000 || pos + count.saturating_mul(10) > data.len() {
                return format_err("invalid LoomTrak project SID modulator automation count");
            }
            let mut entries = Vec::with_capacity(count);
            for _ in 0..count {
                let pi = read_u32(data, &mut pos)? as usize;
                let ci = read_u32(data, &mut pos)? as usize;
                let freq = read_u16(data, &mut pos)?;
                let valid = module.patterns.get(pi).is_some_and(|p| ci < p.cells.len());
                if !valid {
                    return format_err("invalid LoomTrak project SID modulator automation index");
                }
                entries.push((pi, ci, freq));
            }
            for (pi, ci, freq) in entries {
                if let Some(cell) = module.patterns[pi].cells.get_mut(ci) {
                    cell.sid_mod_freq = freq;
                }
            }
            saw_sidm = true;
        } else if tag == b"SIDR" && !saw_sidr {
            pos += 4;
            let count = read_u32(data, &mut pos)? as usize;
            if count > 8_000_000 || pos + count.saturating_mul(11) > data.len() {
                return format_err("invalid LoomTrak project SID register automation count");
            }
            let mut entries = Vec::with_capacity(count);
            for _ in 0..count {
                let pi = read_u32(data, &mut pos)? as usize;
                let ci = read_u32(data, &mut pos)? as usize;
                let ad = data[pos];
                let sr = data[pos + 1];
                let ctrl = data[pos + 2];
                pos += 3;
                let valid = module.patterns.get(pi).is_some_and(|p| ci < p.cells.len());
                if !valid {
                    return format_err("invalid LoomTrak project SID register automation index");
                }
                entries.push((pi, ci, ad, sr, ctrl));
            }
            for (pi, ci, ad, sr, ctrl) in entries {
                if let Some(cell) = module.patterns[pi].cells.get_mut(ci) {
                    cell.sid_ad = ad as u16 + 1;
                    cell.sid_sr = sr as u16 + 1;
                    cell.sid_ctrl = ctrl as u16 + 1;
                }
            }
            saw_sidr = true;
        } else if tag == b"SNDG" && !saw_sndg {
            pos += 4;
            let count = read_u32(data, &mut pos)? as usize;
            if count > MAX_INSTRUMENTS * MAX_SAMPLES_PER_INSTRUMENT {
                return format_err("LoomTrak project sample recipe count exceeds limit");
            }
            for _ in 0..count {
                let ii = read_u32(data, &mut pos)? as usize;
                let si = read_u32(data, &mut pos)? as usize;
                let params = crate::synth::decode_sound_params(data, &mut pos)?;
                let Some(smp) = module
                    .instruments
                    .get_mut(ii)
                    .and_then(|ins| ins.samples.get_mut(si))
                else {
                    return format_err("invalid LoomTrak project sample recipe index");
                };
                smp.generator = Some(Box::new(params));
            }
            saw_sndg = true;
        } else {
            return format_err("unexpected trailing data in LoomTrak project");
        }
    }
    module.sanitize();
    Ok(module)
}

pub fn write_project(path: &Path, module: &Module) -> Result<()> {
    let bytes = encode_project(module)?;
    fs::write(path, bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Module, Pattern};

    #[test]
    fn project_roundtrip_preserves_arranger() {
        let mut m = Module::new(4);
        m.name = "Arranger Test".into();
        m.patterns.push(Pattern::new(64, 4));
        m.orders = vec![0, 1];
        m.set_lane_ref(0, 2, LaneRef::Pattern(1));
        m.set_lane_ref(1, 0, LaneRef::Off);
        assert_eq!(m.arranger_override_count(), 2);
        let bytes = encode_project(&m).unwrap();
        let loaded = parse_project(&bytes).unwrap();
        assert_eq!(loaded.name, "Arranger Test");
        assert_eq!(loaded.orders, vec![0, 1]);
        assert_eq!(loaded.lane_ref(0, 2), LaneRef::Pattern(1));
        assert_eq!(loaded.lane_ref(1, 0), LaneRef::Off);
        assert_eq!(loaded.lane_ref(0, 0), LaneRef::Primary);
        assert_eq!(loaded.arranger_override_count(), 2);
    }

    #[test]
    fn project_roundtrip_preserves_channel_groups() {
        let mut m = Module::new(8);
        m.channel_groups = vec![
            ChannelGroup {
                name: "DRUMS".into(),
                start: 2,
                count: 4,
                collapsed: true,
            },
            ChannelGroup {
                name: "SYNTH".into(),
                start: 6,
                count: 2,
                collapsed: false,
            },
        ];
        let bytes = encode_project(&m).unwrap();
        assert!(bytes.ends_with(b"GRPS") || bytes.len() > 64);
        let loaded = parse_project(&bytes).unwrap();
        assert_eq!(loaded.channel_groups, m.channel_groups);
        assert!(loaded.pattern_lanes().contains(&PatternLane::Group(0)));
        assert!(!loaded.pattern_lanes().contains(&PatternLane::Channel(2)));
        assert!(loaded.pattern_lanes().contains(&PatternLane::Channel(6)));
    }

    #[test]
    fn project_roundtrip_preserves_instrument_groups() {
        let mut m = Module::new(8);
        m.instrument_groups = vec![
            InstrumentGroup {
                name: "DRUMKIT".into(),
                start: 0,
                count: 4,
                collapsed: true,
            },
            InstrumentGroup {
                name: "LEADS".into(),
                start: 10,
                count: 3,
                collapsed: false,
            },
        ];
        let bytes = encode_project(&m).unwrap();
        assert!(bytes.windows(4).any(|w| w == b"IGRP"));
        let loaded = parse_project(&bytes).unwrap();
        assert_eq!(loaded.instrument_groups, m.instrument_groups);
        let lanes = loaded.instrument_lanes();
        assert!(lanes.contains(&InstrumentLane::Group(0)));
        assert!(!lanes.contains(&InstrumentLane::Instrument(0)));
        assert!(lanes.contains(&InstrumentLane::Instrument(10)));
    }

    #[test]
    fn project_roundtrip_preserves_both_group_chunks() {
        let mut m = Module::new(8);
        m.channel_groups = vec![ChannelGroup {
            name: "CHANNELS".into(),
            start: 0,
            count: 2,
            collapsed: false,
        }];
        m.instrument_groups = vec![InstrumentGroup {
            name: "KIT".into(),
            start: 2,
            count: 3,
            collapsed: false,
        }];
        let bytes = encode_project(&m).unwrap();
        let loaded = parse_project(&bytes).unwrap();
        assert_eq!(loaded.channel_groups, m.channel_groups);
        assert_eq!(loaded.instrument_groups, m.instrument_groups);
    }

    #[test]
    fn project_roundtrip_preserves_grid_device() {
        let mut m = Module::new(12);
        m.channel_groups = vec![ChannelGroup {
            name: "KIT".into(),
            start: 4,
            count: 3,
            collapsed: false,
        }];
        m.grids = vec![GridDevice {
            name: "KIT".into(),
            base_channel: 4,
            columns: vec![1, 2, 3],
            notes: vec![DEFAULT_GRID_NOTE, 37, DEFAULT_GRID_NOTE],
            scale_root: 0,
            scale: 0,
        }];
        let bytes = encode_project(&m).unwrap();
        assert!(bytes.windows(4).any(|w| w == b"GRID"));
        let loaded = parse_project(&bytes).unwrap();
        assert_eq!(loaded.grids, m.grids);
        assert_eq!(loaded.channel_groups, m.channel_groups);
    }

    #[test]
    fn project_roundtrip_preserves_multiple_grid_instruments() {
        let mut m = Module::new(16);
        m.grids = vec![
            GridDevice {
                name: "DRUMS".into(),
                base_channel: 0,
                columns: vec![1, 2, 3, 4],
                notes: vec![DEFAULT_GRID_NOTE, 37, 38, 39],
                scale_root: 0,
                scale: 0,
            },
            GridDevice {
                name: "SYNTH".into(),
                base_channel: 8,
                columns: vec![5, 6],
                notes: vec![40, 41],
                scale_root: 0,
                scale: 0,
            },
        ];
        let bytes = encode_project(&m).unwrap();
        assert!(bytes.windows(4).any(|w| w == b"GRDS"));
        let loaded = parse_project(&bytes).unwrap();
        assert_eq!(loaded.grids, m.grids);
    }

    #[test]
    fn project_roundtrip_preserves_grid_scale_single_and_multiple() {
        let mut m = Module::new(16);
        m.grids = vec![GridDevice {
            name: "SCALE".into(),
            base_channel: 4,
            columns: vec![1, 2],
            notes: vec![DEFAULT_GRID_NOTE, 52],
            scale_root: 2,
            scale: 1,
        }];
        let bytes = encode_project(&m).unwrap();
        assert!(bytes.windows(4).any(|w| w == b"GRID"));
        let loaded = parse_project(&bytes).unwrap();
        assert_eq!(loaded.grids, m.grids);

        let mut multi = Module::new(16);
        multi.grids = vec![
            GridDevice {
                name: "FREE".into(),
                base_channel: 0,
                columns: vec![1, 2],
                notes: vec![DEFAULT_GRID_NOTE, DEFAULT_GRID_NOTE],
                scale_root: 0,
                scale: 0,
            },
            GridDevice {
                name: "KEYED".into(),
                base_channel: 4,
                columns: vec![3, 4],
                notes: vec![DEFAULT_GRID_NOTE, 55],
                scale_root: 9,
                scale: 2,
            },
        ];
        let bytes = encode_project(&multi).unwrap();
        assert!(bytes.windows(4).any(|w| w == b"GRDS"));
        let loaded = parse_project(&bytes).unwrap();
        assert_eq!(loaded.grids, multi.grids);
    }

    #[test]
    fn project_legacy_grid_chunk_without_root_notes_defaults_to_c4() {
        let mut m = Module::new(12);
        m.grids = vec![GridDevice {
            name: "KIT".into(),
            base_channel: 4,
            columns: vec![1, 2, 3],
            notes: vec![DEFAULT_GRID_NOTE, 37, DEFAULT_GRID_NOTE],
            scale_root: 0,
            scale: 0,
        }];
        let bytes = encode_project(&m).unwrap();
        // Legacy GRID chunks end right after the column bytes; strip the three
        // appended root-note bytes to simulate one.
        let legacy = &bytes[..bytes.len() - 3];
        let loaded = parse_project(legacy).unwrap();
        assert_eq!(
            loaded.grids[0].notes,
            vec![DEFAULT_GRID_NOTE, DEFAULT_GRID_NOTE, DEFAULT_GRID_NOTE]
        );
    }

    #[test]
    fn project_without_groups_stays_legacy_compatible() {
        let mut m = Module::new(4);
        m.name = "No Groups".into();
        let bytes = encode_project(&m).unwrap();
        assert!(!bytes.windows(4).any(|w| w == b"GRPS"));
        assert!(!bytes.windows(4).any(|w| w == b"IGRP"));
        assert!(!bytes.windows(4).any(|w| w == b"GRID"));
        assert!(!bytes.windows(4).any(|w| w == b"GRDS"));
        let loaded = parse_project(&bytes).unwrap();
        assert!(loaded.channel_groups.is_empty());
        assert!(loaded.instrument_groups.is_empty());
        assert!(loaded.grids.is_empty());
    }

    #[test]
    fn project_roundtrip_preserves_sound_lab_recipes() {
        let mut m = Module::new(2);
        m.name = "Recipes".into();
        m.orders = vec![0];
        m.patterns.push(Pattern::new(16, 2));
        let synth_params = crate::synth::preset_params(1); // Saw Bass
        let synth_sample = crate::synth::generate_sound(&synth_params, "Saw Bass");
        m.instruments[0].name = "Saw Bass".into();
        m.instruments[0].sample_map = [0; 96];
        m.instruments[0].samples.push(synth_sample);
        let mut drum_params = crate::synth::preset_params(6); // Kick
        drum_params.seed = 99;
        let drum_sample = crate::synth::generate_sound(&drum_params, "Kick");
        m.instruments[1].name = "Kick".into();
        m.instruments[1].sample_map = [0; 96];
        m.instruments[1].samples.push(drum_sample);

        let bytes = encode_project(&m).unwrap();
        assert!(bytes.windows(4).any(|w| w == b"SNDG"));
        let loaded = parse_project(&bytes).unwrap();
        let r0 = loaded.instruments[0].samples[0]
            .generator
            .as_deref()
            .expect("synth recipe preserved");
        assert_eq!(*r0, synth_params);
        let r1 = loaded.instruments[1].samples[0]
            .generator
            .as_deref()
            .expect("drum recipe preserved");
        assert_eq!(*r1, drum_params);
        assert_eq!(r1.seed, 99);
        // Plain audio samples stay recipe-less.
        let mut plain = m.clone();
        plain.instruments[0].samples[0].generator = None;
        let bytes = encode_project(&plain).unwrap();
        let loaded = parse_project(&bytes).unwrap();
        assert!(loaded.instruments[0].samples[0].generator.is_none());
    }

    #[test]
    fn project_rejects_bad_magic_and_version() {
        assert!(parse_project(b"not a project").is_err());
        let mut m = Module::new(4);
        m.set_lane_ref(0, 1, LaneRef::Off);
        let mut bytes = encode_project(&m).unwrap();
        bytes[16] = 99; // corrupt version
        assert!(parse_project(&bytes).is_err());
    }
}
