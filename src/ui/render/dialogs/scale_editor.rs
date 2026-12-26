//! Custom Scale Editor modal dialog rendering.

use super::*;
use crate::model::{JAM_ROOT_NAMES, JAM_SCALES, MAX_CUSTOM_SCALES};

const SE_W: i32 = 596;
const SE_H: i32 = 278;

pub(super) fn draw_scale_editor_modal(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    state: &ScaleEditorState,
    spots: &mut Vec<Hotspot>,
) {
    let module = &eng.module;
    let x = (SCREEN_W as i32 - SE_W) / 2;
    let y = (SCREEN_H as i32 - SE_H) / 2;
    modal_frame(f, spots, x, y, SE_W, SE_H, "CUSTOM SCALE EDITOR");

    // ---- Left column: custom scale list ----
    let lx = x + 10;
    let ly = y + 26;
    let lw = 196;
    let lh = 208;
    f.fill(lx, ly, lw, lh, 0x000816);
    f.rect(lx, ly, lw, lh, PANEL_LINE);
    f.text(
        lx + 6,
        ly + 4,
        &format!(
            "CUSTOM ({}/{})",
            module.custom_scales.len(),
            MAX_CUSTOM_SCALES
        ),
        LBLUE,
    );

    let list_y = ly + 18;
    let row_h = 15;
    let vis = 10usize;
    let scroll = state
        .scroll
        .min(module.custom_scales.len().saturating_sub(vis));
    if module.custom_scales.is_empty() {
        f.text(lx + 10, list_y + 20, "No custom scales yet.", DGRAY);
        f.text(lx + 10, list_y + 34, "Click + NEW below to", DGRAY);
        f.text(lx + 10, list_y + 46, "build your first one!", DGRAY);
    } else {
        for i in 0..vis {
            let idx = scroll + i;
            let Some(cs) = module.custom_scales.get(idx) else {
                break;
            };
            let ry = list_y + i as i32 * row_h;
            let selected = state.selected == Some(idx);
            let is_active = module.scale_idx() == JAM_SCALES.len() + idx;
            let bg = if selected {
                0x1B3260
            } else if i % 2 == 0 {
                0x0A1628
            } else {
                0x060E1C
            };
            f.fill(lx + 2, ry, lw - 4, row_h - 1, bg);
            if selected {
                f.rect(lx + 2, ry, lw - 4, row_h - 1, YELLOW);
            }
            let mark = if is_active { "*" } else { " " };
            let label = format!("{}{:<12} {:>2}n", mark, cs.name, cs.note_count());
            f.text_lim(
                lx + 5,
                ry + 2,
                &label,
                if selected {
                    YELLOW
                } else if is_active {
                    LCYAN
                } else {
                    LGRAY
                },
                22,
            );
            spot(
                spots,
                lx + 2,
                ry,
                lw - 4,
                row_h,
                Action::ScaleEditorSelect(idx),
            );
        }
    }

    // List action buttons.
    let by = ly + lh - 22;
    f.button(lx + 4, by, 58, 16, "+ NEW", LGREEN, 0x0A2A14, false);
    spot(spots, lx + 4, by, 58, 16, Action::ScaleEditorNew);
    f.button(lx + 68, by, 58, 16, "DUP", LGRAY, 0x000066, false);
    spot(spots, lx + 68, by, 58, 16, Action::ScaleEditorDuplicate);
    f.button(lx + 132, by, 58, 16, "DEL", LRED, 0x280A0A, false);
    spot(spots, lx + 132, by, 58, 16, Action::ScaleEditorDelete);

    // ---- Right column: editor & interactive 12-note keyboard ----
    let rx = lx + lw + 12;
    let rw = SE_W - (rx - x) - 10;
    let ry = ly;
    f.fill(rx, ry, rw, lh, 0x000816);
    f.rect(rx, ry, rw, lh, PANEL_LINE);

    let root_pc = module.scale_root_pc();
    let root_name = JAM_ROOT_NAMES[root_pc as usize];
    let selected_cs = state.selected.and_then(|idx| module.custom_scales.get(idx));

    // Name row.
    f.text(rx + 8, ry + 10, "NAME", LBLUE);
    let name_bg = if state.editing_name { 0x102850 } else { BLACK };
    let name_border = if state.editing_name {
        YELLOW
    } else {
        PANEL_LINE_DIM
    };
    f.fill(rx + 48, ry + 6, 174, 16, name_bg);
    f.rect(rx + 48, ry + 6, 174, 16, name_border);
    let display_name = match selected_cs {
        Some(cs) if state.editing_name => format!("{}_", cs.name),
        Some(cs) => cs.name.clone(),
        None => "(select or click + NEW)".to_string(),
    };
    f.text_lim(
        rx + 54,
        ry + 10,
        &display_name,
        if selected_cs.is_some() { WHITE } else { DGRAY },
        20,
    );
    spot(
        spots,
        rx + 48,
        ry + 6,
        174,
        16,
        Action::ScaleEditorRenameToggle,
    );
    f.button(
        rx + 228,
        ry + 6,
        62,
        16,
        "RENAME",
        LGRAY,
        0x000066,
        state.editing_name,
    );
    spot(
        spots,
        rx + 228,
        ry + 6,
        62,
        16,
        Action::ScaleEditorRenameToggle,
    );
    f.button(
        rx + 296,
        ry + 6,
        64,
        16,
        "USE",
        LCYAN,
        0x002038,
        selected_cs.is_some(),
    );
    spot(spots, rx + 296, ry + 6, 64, 16, Action::ScaleEditorUse);

    // Preset copy row.
    let py = ry + 30;
    f.text(rx + 8, py + 4, "COPY", LBLUE);
    f.button(rx + 48, py, 16, 16, "<", LGRAY, 0x000066, false);
    spot(
        spots,
        rx + 48,
        py,
        16,
        16,
        Action::ScaleEditorPresetStep(-1),
    );
    let p_name = JAM_SCALES[state.preset_idx % JAM_SCALES.len()].0;
    f.fill(rx + 66, py, 134, 16, BLACK);
    f.rect(rx + 66, py, 134, 16, PANEL_LINE_DIM);
    f.text_center(rx + 133, py + 4, p_name, YELLOW);
    f.button(rx + 202, py, 16, 16, ">", LGRAY, 0x000066, false);
    spot(
        spots,
        rx + 202,
        py,
        16,
        16,
        Action::ScaleEditorPresetStep(1),
    );
    f.button(rx + 224, py, 60, 16, "LOAD", LGRAY, 0x000066, false);
    spot(spots, rx + 224, py, 60, 16, Action::ScaleEditorCopyPreset);
    f.button(rx + 296, py, 64, 16, "HEAR", LGRAY, 0x000066, false);
    spot(spots, rx + 296, py, 64, 16, Action::ScaleEditorPreview);

    // Interactive 12-note scale pad grid (1 octave starting at active song root).
    let mask = selected_cs
        .map(|cs| (cs.mask & 0x0FFF) | 1)
        .unwrap_or_else(|| module.scale_mask());
    f.text(
        rx + 8,
        ry + 56,
        &format!("NOTES FROM {root_name} (click to toggle & audition)"),
        LBLUE,
    );
    let pad_w = 27;
    let pad_h = 56;
    let gap = 2;
    let kx0 = rx + 10;
    let ky0 = ry + 70;
    let interval_labels = [
        "R", "b2", "2", "b3", "3", "4", "b5", "5", "b6", "6", "b7", "7",
    ];
    for semi in 0..12u8 {
        let px = kx0 + semi as i32 * (pad_w + gap);
        let note_pc = (root_pc as usize + semi as usize) % 12;
        let note_lbl = JAM_ROOT_NAMES[note_pc];
        let is_black_like = matches!(note_pc, 1 | 3 | 6 | 8 | 10);
        let active = (mask & (1u16 << semi)) != 0;
        let is_root = semi == 0;
        let bg = if is_root {
            0x0E3A4E
        } else if active {
            0x2E4A16
        } else if is_black_like {
            0x0A0E16
        } else {
            0x141C28
        };
        let border = if is_root {
            LCYAN
        } else if active {
            YELLOW
        } else if state.last_semi == Some(semi) {
            WHITE
        } else {
            PANEL_LINE_DIM
        };
        f.fill(px, ky0, pad_w, pad_h, bg);
        f.rect(px, ky0, pad_w, pad_h, border);
        f.text_center(
            px + pad_w / 2,
            ky0 + 8,
            note_lbl,
            if is_root {
                LCYAN
            } else if active {
                YELLOW
            } else {
                DGRAY
            },
        );
        f.text_center(
            px + pad_w / 2,
            ky0 + 26,
            interval_labels[semi as usize],
            if active { WHITE } else { 0x445566 },
        );
        f.text_center(
            px + pad_w / 2,
            ky0 + 42,
            if is_root {
                "R"
            } else if active {
                "ON"
            } else {
                "--"
            },
            if is_root {
                LCYAN
            } else if active {
                LGREEN
            } else {
                0x334455
            },
        );
        spot(
            spots,
            px,
            ky0,
            pad_w,
            pad_h,
            Action::ScaleEditorToggleSemi(semi),
        );
    }

    // Active intervals summary & batch buttons.
    let active_names: Vec<&str> = (0..12u8)
        .filter(|&s| (mask & (1u16 << s)) != 0)
        .map(|s| JAM_ROOT_NAMES[(root_pc as usize + s as usize) % 12])
        .collect();
    f.text_lim(
        rx + 10,
        ry + 136,
        &format!(
            "ACTIVE ({}): {}",
            active_names.len(),
            active_names.join(" ")
        ),
        LCYAN,
        42,
    );

    let ty = ry + 154;
    f.button(rx + 10, ty, 52, 16, "ALL", LGRAY, 0x000066, false);
    spot(spots, rx + 10, ty, 52, 16, Action::ScaleEditorAll);
    f.button(rx + 66, ty, 52, 16, "CLR", LGRAY, 0x000066, false);
    spot(spots, rx + 66, ty, 52, 16, Action::ScaleEditorClear);
    f.button(rx + 122, ty, 64, 16, "INVERT", LGRAY, 0x000066, false);
    spot(spots, rx + 122, ty, 64, 16, Action::ScaleEditorInvert);

    let hint = if state.editing_name {
        "Typing name (Enter/Esc stops editing)"
    } else {
        "Saved in .loomtrak. Syncs with SONG/PAT/JAM/GRID."
    };
    f.text_lim(rx + 10, ry + 184, hint, 0x6688AA, 44);
    let _ = app;

    // ---- Modal footer: song root + lock + DONE ----
    let fy = y + SE_H - 28;
    f.text(x + 12, fy + 4, "SONG KEY", LBLUE);
    f.button(x + 84, fy, 16, 16, "<", LGRAY, 0x000066, false);
    spot(spots, x + 84, fy, 16, 16, Action::JamRootStep(-1));
    f.fill(x + 102, fy, 30, 16, BLACK);
    f.rect(x + 102, fy, 30, 16, PANEL_LINE_DIM);
    f.text_center(x + 117, fy + 4, root_name, YELLOW);
    f.button(x + 134, fy, 16, 16, ">", LGRAY, 0x000066, false);
    spot(spots, x + 134, fy, 16, 16, Action::JamRootStep(1));
    f.button(
        x + 158,
        fy,
        56,
        16,
        "LOCK",
        LGRAY,
        0x000066,
        module.scale_lock,
    );
    spot(spots, x + 158, fy, 56, 16, Action::JamScaleLockToggle);

    f.button(x + SE_W - 88, fy, 78, 16, "DONE", WHITE, 0x000066, true);
    spot(spots, x + SE_W - 88, fy, 78, 16, Action::ScaleEditorClose);
}
