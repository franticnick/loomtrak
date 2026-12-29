//! GRID screen: setup from instrument groups or built-in kits, plus the
//! vertical 16-row page grid over ordinary pattern channels.

use super::*;
use crate::drumsynth::KITS;
use crate::grid as grid_dom;

const GRID_PANEL_X: i32 = 8;
const GRID_PANEL_Y: i32 = 146;
const GRID_PANEL_W: i32 = MAIN_W - 16;
const GRID_PANEL_H: i32 = 348;

/// Stable, vivid per-instrument color used by lit GRID cells and palette
/// swatches. A golden-angle hue rotation keeps neighboring instrument slots
/// distinct on the dark UI without storing any color state.
pub(super) fn grid_instrument_color(instrument: u8) -> u32 {
    if instrument == 0 {
        return 0x9AA8B8;
    }
    let idx = instrument as f32 - 1.0;
    let hue = (idx * 137.508) % 360.0;
    hsv_to_rgb(hue, 0.68, 0.96)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> u32 {
    let c = v * s;
    let h6 = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - ((h6 % 2.0) - 1.0).abs());
    let (r, g, b) = match h6 as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let to = |f: f32| ((f + m).clamp(0.0, 1.0) * 255.0).round() as u32;
    (to(r) << 16) | (to(g) << 8) | to(b)
}

fn grid_palette_name(module: &Module, grid: &GridDevice, instrument: u8) -> String {
    let full = module
        .instruments
        .get((instrument.saturating_sub(1)) as usize)
        .map(instrument_display_name)
        .unwrap_or("--");
    // Kit instruments repeat the kit name ("BOOM Closed Hat"); strip the GRID
    // name prefix in compact popup labels so the sound name fits.
    let prefix = format!("{} ", grid.name);
    if full.len() > prefix.len() && full.starts_with(&prefix) {
        full[prefix.len()..].to_string()
    } else {
        full.to_string()
    }
}

/// Compact 3-character effect badge for a GRID cell (effect letter + two
/// hex parameter digits, e.g. `R4F` for effect `0x1B`).
fn grid_fx_code(effect: u8, param: u8) -> String {
    format!("{}{:02X}", effect_to_char(effect), param)
}

pub(super) fn instrument_display_name(ins: &Instrument) -> &str {
    if !ins.name.is_empty() {
        ins.name.as_str()
    } else if let Some(s) = ins.samples.iter().find(|s| !s.name.is_empty()) {
        s.name.as_str()
    } else if ins.has_samples() {
        "(unnamed)"
    } else {
        "--"
    }
}

pub(super) fn draw_grid(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    f.panel(
        GRID_PANEL_X,
        GRID_PANEL_Y,
        GRID_PANEL_W,
        GRID_PANEL_H,
        "GRID",
        YELLOW,
    );
    if app.grid_setup_visible(module) {
        draw_grid_setup(f, app, module, spots);
    } else if app.grid_acid_view_active(module) {
        draw_grid_acid(f, app, eng, module, spots);
    } else {
        draw_grid_editor(f, app, eng, module, spots);
    }
}

fn draw_grid_setup(f: &mut Frame, app: &App, module: &Module, spots: &mut Vec<Hotspot>) {
    let x0 = GRID_PANEL_X + 8;
    let inner_right = GRID_PANEL_X + GRID_PANEL_W - 8;
    let inner_w = inner_right - x0;
    let title_y = GRID_PANEL_Y + 12;
    if !module.grids.is_empty() {
        let bx = inner_right - 88;
        f.button(
            bx,
            title_y - 2,
            88,
            12,
            "BACK TO GRID",
            LGRAY,
            0x000066,
            false,
        );
        spot(spots, bx, title_y - 2, 88, 12, Action::GridSetupClose);
    }
    f.text(
        x0,
        title_y,
        "GRID SETUP  -  CREATE A NEW GRID INSTRUMENT",
        LCYAN,
    );
    f.text_lim(
        x0,
        title_y + 12,
        "Record or pick a group/kit; existing notes, channel groups and lanes stay.",
        LGRAY,
        (inner_w / 8) as usize,
    );
    f.hline(x0, title_y + 24, inner_w, PANEL_LINE_DIM);
    let mut y = title_y + 30;

    // ---- Existing GRIDs ----------------------------------------------------
    f.text(x0, y, "EXISTING GRIDS", LBLUE);
    if module.grids.is_empty() {
        f.text(x0 + 128, y, "none yet - create one below", DGRAY);
        y += 12;
    } else {
        let max_shown = 6usize;
        if module.grids.len() > max_shown {
            let extra = module.grids.len() - max_shown;
            let msg = format!("+{extra} more - switch with < >");
            f.text(inner_right - msg.chars().count() as i32 * 8, y, &msg, DGRAY);
        }
        let chips_y = y + 11;
        let shown = module.grids.len().min(max_shown);
        for (gi, grid) in module.grids.iter().take(shown).enumerate() {
            let col = gi % 3;
            let row = gi / 3;
            let bx = x0 + col as i32 * 220;
            let by = chips_y + row as i32 * 14;
            let label = format!(
                "{}  CH{:02}-{:02}",
                take_chars(&grid.name, 15),
                grid.base_channel + 1,
                grid.end_channel()
            );
            f.button(bx, by, 214, 12, &label, LGRAY, 0x000066, false);
            spot(spots, bx, by, 214, 12, Action::GridSelect(gi));
        }
        let rows = shown.div_ceil(3) as i32;
        y = chips_y + rows * 14 + 1;
    }

    // ---- Target start channel ---------------------------------------------
    let target_y = y;
    f.text(x0, target_y + 3, "TARGET CHANNELS", LBLUE);
    let ctrl_x = x0 + 126;
    f.button(ctrl_x, target_y, 16, 14, "<", LGRAY, 0x000066, false);
    spot(spots, ctrl_x, target_y, 16, 14, Action::GridTargetPrev);
    let vx = ctrl_x + 18;
    f.fill(vx, target_y, 56, 14, 0x000008);
    f.rect(vx, target_y, 56, 14, PANEL_LINE_DIM);
    let target_base = app.grid_target_channel.unwrap_or(module.channels);
    let target_txt = if target_base < MAX_CHANNELS {
        format!("CH{:02}", target_base + 1)
    } else {
        "--".to_string()
    };
    f.text_center(vx + 28, target_y + 3, &target_txt, YELLOW);
    let next_x = vx + 58;
    f.button(next_x, target_y, 16, 14, ">", LGRAY, 0x000066, false);
    spot(spots, next_x, target_y, 16, 14, Action::GridTargetNext);
    let auto_x = next_x + 20;
    f.button(
        auto_x,
        target_y,
        38,
        14,
        "AUTO",
        LGRAY,
        0x000066,
        app.grid_target_channel.is_none(),
    );
    spot(spots, auto_x, target_y, 38, 14, Action::GridTargetAuto);
    let target_hint = match app.grid_target_channel {
        Some(base) if base < module.channels => "attaches (existing notes shown)",
        Some(base) if base == module.channels => "appends at end",
        Some(_) => "adds empty channels",
        None if module.channels < MAX_CHANNELS => "auto append",
        None => "full - choose a start",
    };
    f.text_lim(
        auto_x + 46,
        target_y + 3,
        target_hint,
        LGRAY,
        ((inner_right - (auto_x + 46)) / 8) as usize,
    );
    y = target_y + 18;

    // ---- Start from audio --------------------------------------------------
    f.text(x0, y, "START FROM AUDIO", LBLUE);
    y += 11;
    let selected_audio = module
        .instruments
        .get((app.selected_instrument.max(1) - 1) as usize)
        .and_then(|ins| {
            ins.samples.get(app.selected_sample).and_then(|smp| {
                (!smp.data.is_empty() && smp.frames() >= crate::sample_edit::MIN_SLICE_FRAMES).then(
                    || {
                        let base = if !smp.name.trim().is_empty() {
                            smp.name.trim()
                        } else if !ins.name.trim().is_empty() {
                            ins.name.trim()
                        } else {
                            "Sample"
                        };
                        format!(
                            "I{:02X} '{}'",
                            app.selected_instrument.max(1),
                            take_chars(base, 12)
                        )
                    },
                )
            })
        });
    let card_w = (inner_w - 12) / 2;
    let card_h = 46;
    let rec_x = x0;
    let rec_y = y;
    f.fill(rec_x, rec_y, card_w, card_h, 0x181008);
    f.rect(rec_x, rec_y, card_w, card_h, YELLOW);
    f.text(
        rec_x + 8,
        rec_y + 5,
        "RECORD AUDIO -> SLICE -> GRID  [R]",
        YELLOW,
    );
    f.text(
        rec_x + 8,
        rec_y + 17,
        "Mic take -> Slice -> Group + GRID",
        LGRAY,
    );
    f.text(
        rec_x + 8,
        rec_y + 29,
        "New instrument; Slice After on.",
        LGRAY,
    );
    spot(spots, rec_x, rec_y, card_w, card_h, Action::GridRecordAudio);

    let slice_x = x0 + card_w + 12;
    let slice_y = y;
    let slice_ready = selected_audio.is_some();
    let (slice_bg, slice_border, slice_title) = if slice_ready {
        (0x081624, LCYAN, LCYAN)
    } else {
        (0x080A10, PANEL_LINE_DIM, DGRAY)
    };
    f.fill(slice_x, slice_y, card_w, card_h, slice_bg);
    f.rect(slice_x, slice_y, card_w, card_h, slice_border);
    f.text(
        slice_x + 8,
        slice_y + 5,
        "SLICE SAMPLE -> GRID  [S]",
        slice_title,
    );
    if let Some(label) = selected_audio.as_deref() {
        f.text_lim(
            slice_x + 8,
            slice_y + 17,
            label,
            LGRAY,
            ((card_w - 16) / 8) as usize,
        );
        f.text(
            slice_x + 8,
            slice_y + 29,
            "Slice it into a Group + GRID.",
            LGRAY,
        );
    } else {
        f.text(slice_x + 8, slice_y + 17, "no audio sample selected", DGRAY);
        f.text(
            slice_x + 8,
            slice_y + 29,
            "Select a recording/sample first.",
            DGRAY,
        );
    }
    spot(
        spots,
        slice_x,
        slice_y,
        card_w,
        card_h,
        Action::GridSliceSelected,
    );
    y = rec_y + card_h + 8;

    // ---- Instrument groups (recordings, slice groups, kits) ----------------
    let groups = &module.instrument_groups;
    f.text(x0, y, "INSTRUMENT GROUPS", LBLUE);
    let groups_hint = "click a group -> new GRID";
    f.text(
        inner_right - groups_hint.chars().count() as i32 * 8,
        y,
        groups_hint,
        DGRAY,
    );
    y += 11;
    let list_y = y;
    let hint_y = GRID_PANEL_Y + GRID_PANEL_H - 20;
    // Bottom row: a wide LOOM3 ACID preset panel (two thirds) beside compact
    // drum-kit and ChipTune/SID-kit columns, all sharing a header + five
    // 14px rows.
    let lib_row_h = 14;
    let lib_row_gap = 2;
    let lib_rows = 5usize;
    let lib_cards_h = lib_rows as i32 * lib_row_h + (lib_rows as i32 - 1) * lib_row_gap;
    let lib_cards_y = hint_y - 8 - lib_cards_h;
    let lib_header_y = lib_cards_y - 16;
    let lib_gap = 10;
    let loom_w = 430.min(inner_w - 120);
    let kit_area_x = x0 + loom_w + lib_gap;
    let kit_area_w = (inner_w - loom_w - lib_gap).max(120);
    let kit_col_gap = 6;
    let kit_col_w = (kit_area_w - kit_col_gap) / 2;
    let drum_x = kit_area_x;
    let sid_x = kit_area_x + kit_col_w + kit_col_gap;
    let groups_rows = if groups.is_empty() {
        f.text(x0, list_y, "No instrument groups yet.", YELLOW);
        f.text(
            x0,
            list_y + 12,
            "Record + slice audio above, or Shift-click instruments on F3 and press Ctrl+G.",
            LGRAY,
        );
        2
    } else {
        let max_rows = ((lib_header_y - list_y - 1) / 14).max(1) as usize;
        let max_cells = max_rows * 3;
        let overflow = groups.len() > max_cells;
        let shown = if overflow {
            max_cells.saturating_sub(3).min(groups.len())
        } else {
            groups.len()
        };
        for (gi, g) in groups.iter().take(shown).enumerate() {
            let row = gi / 3;
            let col = gi % 3;
            let bx = x0 + col as i32 * 220;
            let by = list_y + row as i32 * 14;
            let label = format!(
                "+ {} I{:02X}-I{:02X}",
                take_chars(&g.name, 15),
                g.start + 1,
                g.start + g.count
            );
            f.button(bx, by, 214, 12, &label, LGRAY, 0x000066, false);
            spot(spots, bx, by, 214, 12, Action::GridCreateGroup(gi));
        }
        let mut rows = shown.div_ceil(3) as i32;
        if overflow {
            let left = groups.len() - shown;
            f.text(
                x0,
                list_y + rows * 14 + 2,
                &format!("+{left} more groups - ungroup some on F3"),
                DGRAY,
            );
            rows += 1;
        }
        rows
    };

    // Helpful flow reminder in the free space under short group lists.
    let tip_y = list_y + groups_rows * 14 + 8;
    if tip_y + 26 <= lib_header_y - 4 {
        f.fill(x0, tip_y, inner_w, 26, 0x08121E);
        f.rect(x0, tip_y, inner_w, 26, 0x224466);
        f.text(x0 + 8, tip_y + 4, "FROM RECORDING TO GRID", LBLUE);
        f.text(
            x0 + 8,
            tip_y + 14,
            "R records; Slice builds Group + GRID; click any group above for another GRID.",
            0x88AACC,
        );
    }

    // ---- LOOM3 ACID (featured: all built-in presets + full preset picker) --
    let loom_x = x0;
    f.text(loom_x, lib_header_y, "LOOM3 ACID", 0xFF8833);
    f.hline(loom_x, lib_header_y + 12, loom_w, 0x5A2A0C);
    let acid_w = 160;
    let acid_x = loom_x + loom_w - acid_w;
    f.button(
        acid_x,
        lib_header_y - 2,
        acid_w,
        12,
        "ACID SEQUENCER [A]",
        0xFFB066,
        0x1C1004,
        false,
    );
    spot(
        spots,
        acid_x,
        lib_header_y - 2,
        acid_w,
        12,
        Action::GridCreateLoom3Acid,
    );
    let presets_w = 136;
    let presets_x = acid_x - 4 - presets_w;
    f.button(
        presets_x,
        lib_header_y - 2,
        presets_w,
        12,
        "ALL PRESETS [L]",
        0xFFB066,
        0x1C1004,
        false,
    );
    spot(
        spots,
        presets_x,
        lib_header_y - 2,
        presets_w,
        12,
        Action::GridLoom3Presets,
    );
    let acid_presets = grid_dom::loom3_preset_indices();
    let acid_card_gap = 6;
    let acid_card_w = (loom_w - acid_card_gap) / 2;
    let acid_name_w = 12 * 8;
    for (i, &preset_idx) in acid_presets.iter().take(lib_rows * 2).enumerate() {
        let (label, blurb) = grid_dom::LOOM3_PRESET_CARDS
            .get(i)
            .copied()
            .unwrap_or(("LOOM3", "preset"));
        let cx = loom_x + (i % 2) as i32 * (acid_card_w + acid_card_gap);
        let cy = lib_cards_y + (i / 2) as i32 * (lib_row_h + lib_row_gap);
        f.fill(cx, cy, acid_card_w, lib_row_h, 0x1A0E05);
        f.rect(cx, cy, acid_card_w, lib_row_h, 0x7A3C10);
        f.text(cx + 4, cy + 3, label, 0xFFC080);
        f.text_lim(
            cx + 4 + acid_name_w + 6,
            cy + 3,
            blurb,
            0xB89478,
            ((acid_card_w - 4 - acid_name_w - 6 - 3) / 8).max(1) as usize,
        );
        spot(
            spots,
            cx,
            cy,
            acid_card_w,
            lib_row_h,
            Action::GridCreateLoom3Preset(preset_idx),
        );
    }

    // ---- Default drum kits --------------------------------------------------
    f.text(drum_x, lib_header_y, "DRUM KITS", LBLUE);
    f.hline(drum_x, lib_header_y + 12, kit_col_w, PANEL_LINE_DIM);
    for (ki, kit) in KITS.iter().enumerate().take(lib_rows) {
        let cy = lib_cards_y + ki as i32 * (lib_row_h + lib_row_gap);
        f.fill(drum_x, cy, kit_col_w, lib_row_h, 0x000C1C);
        f.rect(drum_x, cy, kit_col_w, lib_row_h, PANEL_LINE_DIM);
        f.text(drum_x + 4, cy + 3, kit.name, YELLOW);
        spot(
            spots,
            drum_x,
            cy,
            kit_col_w,
            lib_row_h,
            Action::GridCreateKit(ki),
        );
    }

    // ---- ChipTune / SID kits + custom SID builder --------------------------
    f.text(sid_x, lib_header_y, "SID KITS", LBLUE);
    f.hline(sid_x, lib_header_y + 12, kit_col_w, PANEL_LINE_DIM);
    for (ki, kit) in grid_dom::SID_KITS.iter().enumerate().take(lib_rows - 1) {
        let cy = lib_cards_y + ki as i32 * (lib_row_h + lib_row_gap);
        f.fill(sid_x, cy, kit_col_w, lib_row_h, 0x081422);
        f.rect(sid_x, cy, kit_col_w, lib_row_h, 0x1D4E66);
        f.text_lim(
            sid_x + 4,
            cy + 3,
            kit.name,
            YELLOW,
            ((kit_col_w - 8) / 8).max(1) as usize,
        );
        spot(
            spots,
            sid_x,
            cy,
            kit_col_w,
            lib_row_h,
            Action::GridCreateSidKit(ki),
        );
    }
    let custom_y = lib_cards_y + (lib_rows as i32 - 1) * (lib_row_h + lib_row_gap);
    f.fill(sid_x, custom_y, kit_col_w, lib_row_h, 0x081A24);
    f.rect(sid_x, custom_y, kit_col_w, lib_row_h, LCYAN);
    f.text(sid_x + 4, custom_y + 3, "CUSTOM [C]", LCYAN);
    spot(
        spots,
        sid_x,
        custom_y,
        kit_col_w,
        lib_row_h,
        Action::GridSidCustom,
    );

    f.text_lim(
        x0,
        hint_y,
        "R record S slice C custom SID A acid L Loom3 presets - click a group/kit/preset.",
        0x6688AA,
        (inner_w / 8) as usize,
    );
}

fn draw_grid_palette_popup(f: &mut Frame, app: &App, module: &Module, spots: &mut Vec<Hotspot>) {
    let Some(popup) = app.grid_palette_popup else {
        return;
    };
    let Some(grid) = module
        .grids
        .get(app.grid_index.min(module.grids.len().saturating_sub(1)))
    else {
        return;
    };
    let palette = grid_dom::grid_palette_instruments(module, grid);
    if palette.is_empty() {
        return;
    }
    let (w, h) = grid_palette_popup_size(palette.len() + 1);
    let (px, py) = (popup.x, popup.y);
    f.fill(px + 2, py + 2, w, h, 0x000004);
    f.fill(px, py, w, h, 0x00081A);
    f.rect(px, py, w, h, YELLOW);
    let sel_col = app.grid_col.min(grid.columns.len().saturating_sub(1));
    let active = grid_dom::resolve_paint_instrument(module, grid, app.grid_paint, sel_col)
        .unwrap_or(palette[0]);
    let off_selected = app.grid_paint_note == Some(NOTE_OFF);
    let title = if off_selected {
        "SOUND PALETTE  OFF KEY-OFF".to_string()
    } else {
        let active_name = grid_palette_name(module, grid, active);
        format!(
            "SOUND PALETTE  {:02X} {}",
            active,
            take_chars(&active_name, 10)
        )
    };
    f.fill(
        px + 1,
        py + 1,
        w - 2,
        GRID_PALETTE_POPUP_TITLE_H - 2,
        0x000044,
    );
    f.text(px + 5, py + 3, &title, YELLOW);
    for (i, &ins) in palette.iter().enumerate() {
        let (ix, iy, iw, ih) = grid_palette_popup_item_rect(px, py, i);
        let hovered = popup.hover == Some(ins);
        let is_active = !off_selected && ins == active;
        let row = i / GRID_PALETTE_POPUP_COLS;
        let col = i % GRID_PALETTE_POPUP_COLS;
        let bg = if hovered {
            0x1B4076
        } else if is_active {
            0x1B2A55
        } else if (row + col) % 2 == 0 {
            0x0E1C33
        } else {
            0x0A1628
        };
        f.fill(ix, iy, iw, ih, bg);
        f.rect(
            ix,
            iy,
            iw,
            ih,
            if hovered {
                WHITE
            } else if is_active {
                YELLOW
            } else {
                PANEL_LINE_DIM
            },
        );
        let color = grid_instrument_color(ins);
        f.fill(ix + 4, iy + 3, 8, 8, color);
        let name = grid_palette_name(module, grid, ins);
        let label = format!("{:02X} {}", ins, take_chars(&name, 11));
        let fg = if hovered {
            WHITE
        } else if is_active {
            YELLOW
        } else {
            LGRAY
        };
        f.text(ix + 16, iy + 3, &label, fg);
        spot(spots, ix, iy, iw, ih, Action::GridPalette(ins));
    }
    // OFF entry: a selectable key-off paint tile next to the sound swatches.
    let (ox, oy, ow, oh) = grid_palette_popup_item_rect(px, py, palette.len());
    let off_hovered = popup.hover == Some(0);
    let off_row = palette.len() / GRID_PALETTE_POPUP_COLS;
    let off_col = palette.len() % GRID_PALETTE_POPUP_COLS;
    let (bg, border, fg) = if off_hovered {
        (0x3A1818, WHITE, WHITE)
    } else if off_selected {
        (0x321414, YELLOW, LRED)
    } else if (off_row + off_col) % 2 == 0 {
        (0x221014, PANEL_LINE_DIM, LRED)
    } else {
        (0x1A0C10, PANEL_LINE_DIM, LRED)
    };
    f.fill(ox, oy, ow, oh, bg);
    f.rect(ox, oy, ow, oh, border);
    f.fill(ox + 4, oy + 3, 8, 8, LRED);
    f.text(ox + 16, oy + 3, "OFF key-off", fg);
    spot(spots, ox, oy, ow, oh, Action::GridPaletteOff);
}

fn draw_popup_stepper(
    f: &mut Frame,
    rect: (i32, i32, i32, i32),
    label: &str,
    spots: &mut Vec<Hotspot>,
    action: Action,
) {
    let (x, y, w, h) = rect;
    f.button(x, y, w, h, label, LGRAY, 0x000066, false);
    spot(spots, x, y, w, h, action);
}

fn draw_popup_value(f: &mut Frame, rect: (i32, i32, i32, i32), text: &str) {
    let (x, y, w, h) = rect;
    f.fill(x, y, w, h, 0x000008);
    f.rect(x, y, w, h, PANEL_LINE_DIM);
    f.text_center(x + w / 2, y + 2, text, YELLOW);
}

fn draw_popup_dropdown(f: &mut Frame, rect: (i32, i32, i32, i32), text: &str, open: bool) {
    let (x, y, w, h) = rect;
    f.fill(x, y, w, h, if open { 0x001030 } else { 0x000008 });
    f.rect(x, y, w, h, if open { YELLOW } else { PANEL_LINE_DIM });
    f.text_lim(x + 4, y + 2, text, YELLOW, ((w - 16) / 8) as usize);
    f.text(x + w - 10, y + 2, if open { "^" } else { "v" }, LCYAN);
}

fn draw_grid_note_picker_popup(
    f: &mut Frame,
    app: &App,
    module: &Module,
    spots: &mut Vec<Hotspot>,
) {
    let Some(popup) = app.grid_note_picker else {
        return;
    };
    let Some(grid) = module
        .grids
        .get(app.grid_index.min(module.grids.len().saturating_sub(1)))
    else {
        return;
    };
    let scale_mask = module.scale_mask_at(grid.scale_idx());
    let scale_name = module.scale_name_at(grid.scale_idx());
    let notes = scale_notes_in_two_octaves_mask(grid.scale_root_pc(), scale_mask, popup.octave);
    if notes.is_empty() {
        return;
    }
    let (w, h) = grid_note_popup_size(notes.len());
    let (px, py) = (popup.x, popup.y);
    let controls = grid_note_popup_controls(px, py);
    let sel_col = app.grid_col.min(grid.columns.len().saturating_sub(1));
    f.fill(px + 2, py + 2, w, h, 0x000004);
    f.fill(px, py, w, h, 0x00081A);
    f.rect(px, py, w, h, YELLOW);
    let root_name = JAM_ROOT_NAMES[grid.scale_root_pc() as usize];
    let title = format!("NOTE & SCALE  {} {}", root_name, scale_name);
    f.fill(px + 1, py + 1, w - 2, GRID_NOTE_POPUP_TITLE_H - 2, 0x000044);
    f.text(px + 5, py + 3, &title, YELLOW);
    let x = px + GRID_NOTE_POPUP_PAD;
    let y1 = py + GRID_NOTE_POPUP_ROW1_Y;
    let y2 = py + GRID_NOTE_POPUP_ROW2_Y;
    f.text(x, y1 + 2, "ROOT", LBLUE);
    draw_popup_stepper(
        f,
        controls.root_prev,
        "<",
        spots,
        Action::GridNoteRootStep(-1),
    );
    draw_popup_value(f, controls.root_val, root_name);
    draw_popup_stepper(
        f,
        controls.root_next,
        ">",
        spots,
        Action::GridNoteRootStep(1),
    );
    f.text(x + 88, y1 + 2, "SCALE", LBLUE);
    draw_popup_stepper(
        f,
        controls.scale_prev,
        "<",
        spots,
        Action::GridNoteScaleStep(-1),
    );
    draw_popup_dropdown(
        f,
        controls.scale_val,
        &scale_name,
        popup.scale_menu_open
            || (app.jam_scale_menu_open && app.scale_menu_anchor == Some(ScaleMenuAnchor::Grid)),
    );
    spot(
        spots,
        controls.scale_val.0,
        controls.scale_val.1,
        controls.scale_val.2,
        controls.scale_val.3,
        Action::GridNoteScaleMenu,
    );
    draw_popup_stepper(
        f,
        controls.scale_next,
        ">",
        spots,
        Action::GridNoteScaleStep(1),
    );
    f.text(x, y2 + 2, "OCT", LBLUE);
    draw_popup_stepper(
        f,
        controls.oct_prev,
        "<",
        spots,
        Action::GridNoteOctStep(-1),
    );
    draw_popup_value(f, controls.oct_val, &format!("{}", popup.octave));
    draw_popup_stepper(f, controls.oct_next, ">", spots, Action::GridNoteOctStep(1));
    let (ax, ay, aw, ah) = controls.auto_btn;
    f.button(
        ax,
        ay,
        aw,
        ah,
        "AUTO",
        LGRAY,
        0x000066,
        app.grid_paint_note.is_none(),
    );
    spot(spots, ax, ay, aw, ah, Action::GridNoteAuto);
    let off_x = ax - 50;
    f.button(
        off_x,
        ay,
        44,
        ah,
        "OFF",
        LRED,
        0x000066,
        app.grid_paint_note == Some(NOTE_OFF),
    );
    spot(spots, off_x, ay, 44, ah, Action::GridNoteSelect(NOTE_OFF));

    let selected_note = app
        .grid_paint_note
        .filter(|n| (1..=96).contains(n))
        .map(|n| module.grid_snap_note(grid, n));
    let follow_root = grid.root_note(sel_col);
    for (i, &note) in notes.iter().enumerate() {
        let (nx, ny, nw, nh) = grid_note_popup_note_rect(px, py, i);
        let hovered = popup.hover == Some(note);
        let selected = selected_note == Some(note);
        let is_root = app.grid_paint_note.is_none() && note == follow_root;
        let row = i / GRID_NOTE_POPUP_COLS;
        let col = i % GRID_NOTE_POPUP_COLS;
        let bg = if hovered {
            0x1B4076
        } else if selected {
            0x1B2A55
        } else if is_root {
            0x10283A
        } else if (row + col) % 2 == 0 {
            0x0E1C33
        } else {
            0x0A1628
        };
        let border = if hovered {
            WHITE
        } else if selected {
            YELLOW
        } else if is_root {
            LCYAN
        } else {
            PANEL_LINE_DIM
        };
        let fg = if hovered {
            WHITE
        } else if selected {
            YELLOW
        } else if is_root {
            LCYAN
        } else {
            LGRAY
        };
        f.fill(nx, ny, nw, nh, bg);
        f.rect(nx, ny, nw, nh, border);
        let label = note_to_string(note);
        f.text_center(nx + nw / 2, ny + 3, &label, fg);
        spot(spots, nx, ny, nw, nh, Action::GridNoteSelect(note));
    }
    f.text(
        px + GRID_NOTE_POPUP_PAD,
        py + h - 11,
        "Hover=hear  Click=pick  AUTO=root",
        DGRAY,
    );
    if popup.scale_menu_open
        || (app.jam_scale_menu_open && app.scale_menu_anchor == Some(ScaleMenuAnchor::Grid))
    {
        draw_scale_menu(f, app, module, ScaleMenuAnchor::Grid, Some((px, py)), spots);
    }
}

fn draw_grid_editor(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    module: &Module,
    spots: &mut Vec<Hotspot>,
) {
    if module.grids.is_empty() {
        return;
    }
    let total_grids = module.grids.len();
    let grid_idx = app.grid_index.min(total_grids - 1);
    let grid = &module.grids[grid_idx];
    let pat_idx = app.current_pattern_index(module);
    let rows = module
        .pattern_at(pat_idx)
        .map(|p| p.rows)
        .unwrap_or(DEFAULT_ROWS);
    let pages = grid_dom::page_count(rows);
    let page = app.grid_page.min(pages - 1);
    let x0 = GRID_PANEL_X + 8;
    let y0 = GRID_PANEL_Y + 14;
    let total_cols = grid.columns.len();
    let sel_col = app.grid_col.min(total_cols.saturating_sub(1));
    let sel_bounds = app.grid_sel.map(|s| s.bounds());

    // GRID instrument selector: each instrument group/kit is one unit;
    // Left/Right/Tab steps through GRID instruments in channel order.
    let nav_y = y0 - 2;
    f.button(x0, nav_y, 14, 12, "<", LGRAY, 0x000066, false);
    spot(spots, x0, nav_y, 14, 12, Action::GridPrev);
    let title = format!(
        "GRID: {} ({}/{})",
        take_chars(&grid.name, 14),
        grid_idx + 1,
        total_grids
    );
    let title_x = x0 + 18;
    f.text(title_x, y0, &title, YELLOW);
    let next_x = title_x + title.chars().count() as i32 * 8 + 6;
    let title_hit_x = title_x - 2;
    spot(
        spots,
        title_hit_x,
        nav_y,
        (next_x - 2 - title_hit_x).max(8),
        12,
        Action::GridSelectOpen,
    );
    f.button(next_x, nav_y, 14, 12, ">", LGRAY, 0x000066, false);
    spot(spots, next_x, nav_y, 14, 12, Action::GridNext);
    f.button(next_x + 18, nav_y, 54, 12, "+ GRID", LGRAY, 0x000066, false);
    spot(spots, next_x + 18, nav_y, 54, 12, Action::GridSetupOpen);
    if grid_dom::grid_has_acid(module, grid) {
        f.button(
            next_x + 76,
            nav_y,
            40,
            12,
            "ACID",
            0xFF8833,
            0x1C1004,
            false,
        );
        spot(
            spots,
            next_x + 76,
            nav_y,
            40,
            12,
            Action::GridToggleAcidView,
        );
    }
    let ch_end = grid.base_channel + total_cols;
    let counts = if total_cols > grid_dom::GRID_VISIBLE_COLS {
        let first = app
            .grid_col_scroll
            .min(total_cols.saturating_sub(grid_dom::GRID_VISIBLE_COLS))
            + 1;
        format!(
            "COLS {:02}-{:02}/{:02}",
            first,
            first + grid_dom::GRID_VISIBLE_COLS - 1,
            total_cols
        )
    } else {
        format!("COLS {:02}", total_cols)
    };
    let info = format!(
        "CH{:02}-CH{:02}  P{:02X}  PAGE {}/{}  {}",
        grid.base_channel + 1,
        ch_end,
        pat_idx,
        page + 1,
        pages,
        counts
    );
    let ix = GRID_PANEL_X + GRID_PANEL_W - 12 - info.chars().count() as i32 * 8;
    f.text(ix, y0, &info, LCYAN);

    // Control strip.
    let by = y0 + 12;
    f.button(x0, by, 46, 14, "+ COL", LGRAY, 0x000066, false);
    spot(spots, x0, by, 46, 14, Action::GridColumnAdd);
    f.button(x0 + 50, by, 52, 14, "- LAST", LGRAY, 0x000066, false);
    spot(spots, x0 + 50, by, 52, 14, Action::GridColumnRemove);
    f.button(x0 + 106, by, 42, 14, "PICK", LGRAY, 0x000066, false);
    spot(spots, x0 + 106, by, 42, 14, Action::GridColumnPick(sel_col));
    f.vline(x0 + 150, by + 2, 10, PANEL_LINE_DIM);
    f.button(x0 + 152, by, 54, 14, "< PAGE", LGRAY, 0x000066, false);
    spot(spots, x0 + 152, by, 54, 14, Action::GridPagePrev);
    f.text(x0 + 212, by + 3, &format!("{}/{}", page + 1, pages), YELLOW);
    f.button(x0 + 242, by, 54, 14, "PAGE >", LGRAY, 0x000066, false);
    spot(spots, x0 + 242, by, 54, 14, Action::GridPageNext);
    f.button(x0 + 300, by, 62, 14, "NEW PAT", LGRAY, 0x000066, false);
    spot(spots, x0 + 300, by, 62, 14, Action::NewPattern);
    f.vline(x0 + 364, by + 2, 10, PANEL_LINE_DIM);
    f.button(
        x0 + 366,
        by,
        44,
        14,
        "ROOT",
        LGRAY,
        0x000066,
        app.grid_note_latch,
    );
    spot(spots, x0 + 366, by, 44, 14, Action::GridColumnRoot);
    let cx = x0 + 414;
    let paint_note_val = app
        .grid_paint_note
        .filter(|n| (1..=96).contains(n) || *n == NOTE_OFF)
        .map(|n| {
            if n == NOTE_OFF {
                NOTE_OFF
            } else {
                module.grid_snap_note(grid, n)
            }
        })
        .unwrap_or_else(|| grid.root_note(sel_col));
    let note_label = if paint_note_val == NOTE_OFF {
        format!("NOTE OFF {}", module.scale_short_at(grid.scale_idx()))
    } else {
        format!(
            "NOTE {} {}",
            note_to_string(paint_note_val),
            module.scale_short_at(grid.scale_idx())
        )
    };
    f.button(
        GRID_NOTE_BTN_X,
        GRID_NOTE_BTN_Y,
        GRID_NOTE_BTN_W,
        GRID_NOTE_BTN_H,
        &note_label,
        LGRAY,
        0x000066,
        app.grid_note_picker.is_some(),
    );
    spot(
        spots,
        GRID_NOTE_BTN_X,
        GRID_NOTE_BTN_Y,
        GRID_NOTE_BTN_W,
        GRID_NOTE_BTN_H,
        Action::GridNotePickerOpen,
    );
    let sel_cell = grid_dom::read_step_data(
        module,
        grid_idx,
        pat_idx,
        sel_col,
        page,
        app.grid_row.min(grid_dom::GRID_STEPS - 1),
    );
    let sel_has_fx = sel_cell.effect != 0 || sel_cell.param != 0;
    f.button(
        GRID_FX_BTN_X,
        GRID_FX_BTN_Y,
        GRID_FX_BTN_W,
        GRID_FX_BTN_H,
        "FX",
        LGRAY,
        0x000066,
        sel_has_fx,
    );
    spot(
        spots,
        GRID_FX_BTN_X,
        GRID_FX_BTN_Y,
        GRID_FX_BTN_W,
        GRID_FX_BTN_H,
        Action::GridFxOpen,
    );
    let play_x = GRID_PANEL_X + GRID_PANEL_W - 8 - 68;
    let playing_grid = eng.playing && eng.preview_grid_only;
    let grd_play_x = GRID_FX_BTN_X + GRID_FX_BTN_W + 3;
    let grd_play_w = play_x - 3 - grd_play_x;
    f.button(
        grd_play_x,
        by,
        grd_play_w,
        14,
        if playing_grid { "STOP" } else { "PLAY" },
        LCYAN,
        if playing_grid { 0x063044 } else { 0x001828 },
        playing_grid,
    );
    spot(
        spots,
        grd_play_x,
        by,
        grd_play_w,
        14,
        Action::GridPreviewToggle,
    );
    let playing_pattern = eng.playing
        && eng.mode == PlayMode::Pattern
        && !eng.preview_grid_only
        && eng.preview_channels.is_none();
    f.button(
        play_x,
        by,
        68,
        14,
        "PLAY PAT",
        LGRAY,
        0x000066,
        playing_pattern,
    );
    spot(spots, play_x, by, 68, 14, Action::PlayPattern);

    // Selected column info strip plus the active palette paint color.
    let info_y = y0 + 30;
    let paint_ins =
        grid_dom::resolve_paint_instrument(module, grid, app.grid_paint, sel_col).unwrap_or(1);
    let paint_name = module
        .instruments
        .get((paint_ins.saturating_sub(1)) as usize)
        .map(|i| instrument_display_name(i).to_string())
        .unwrap_or_else(|| "--".to_string());
    let paint_label = format!("PAINT {:02X} {}", paint_ins, take_chars(&paint_name, 10));
    let paint_w = paint_label.chars().count() as i32 * 8;
    let paint_x = (cx - 8 - paint_w).max(x0 + 190);
    // Paint-velocity stepper for newly painted steps: [- V8 +].
    let vel_w = 44;
    let vel_x = (paint_x - 12 - 6 - vel_w).max(x0 + 120);
    f.button(vel_x, info_y - 2, 12, 12, "-", LGRAY, 0x000066, false);
    spot(
        spots,
        vel_x,
        info_y - 2,
        12,
        12,
        Action::GridPaintVelocityStep(-1),
    );
    let sel_cell_early = grid_dom::read_step_data(
        module,
        grid_idx,
        pat_idx,
        sel_col,
        page,
        app.grid_row.min(grid_dom::GRID_STEPS - 1),
    );
    let vel_shown = if sel_cell_early.on {
        sel_cell_early.level
    } else {
        app.grid_paint_velocity
    };
    f.text(vel_x + 14, info_y, &format!("V{}", vel_shown), YELLOW);
    f.button(vel_x + 32, info_y - 2, 12, 12, "+", LGRAY, 0x000066, false);
    spot(
        spots,
        vel_x + 32,
        info_y - 2,
        12,
        12,
        Action::GridPaintVelocityStep(1),
    );
    f.fill(
        paint_x - 12,
        info_y + 1,
        8,
        8,
        grid_instrument_color(paint_ins),
    );
    f.text(paint_x, info_y, &paint_label, YELLOW);
    if let (Some(&ins_num), Some(ins)) = (
        grid.columns.get(sel_col),
        module.instruments.get(
            grid.columns
                .get(sel_col)
                .map(|&i| i.saturating_sub(1) as usize)
                .unwrap_or(0),
        ),
    ) {
        let ch = grid.channel_for_column(sel_col);
        let name = instrument_display_name(ins);
        let root = note_to_string(grid.root_note(sel_col));
        let sel_txt = format!("CH{:02}-{:02X}  {}  ROOT {}", ch + 1, ins_num, name, root);
        let limit = ((vel_x - 14 - x0) / 8).max(8) as usize;
        f.text_lim(x0, info_y, &sel_txt, WHITE, limit);
    }
    let cell_note = if sel_cell.on {
        note_to_string(sel_cell.note)
    } else {
        "--".to_string()
    };
    let fx_txt = if sel_has_fx {
        let fx_name = fx_assist::find_def_for(sel_cell.effect, sel_cell.param)
            .map(|i| fx_assist::defs()[i].name)
            .unwrap_or("");
        format!(
            "FX {:X}{:02X} {}",
            sel_cell.effect,
            sel_cell.param,
            take_chars(fx_name, 10)
        )
    } else {
        "FX --".to_string()
    };
    let sel_is_acid = grid
        .columns
        .get(sel_col)
        .is_some_and(|&ins| grid_dom::is_acid_instrument(module, ins));
    let sel_acid_flags = if sel_is_acid {
        let a = grid_dom::read_acid_step(
            module,
            grid_idx,
            pat_idx,
            sel_col,
            page,
            app.grid_row.min(grid_dom::GRID_STEPS - 1),
        );
        Some((a.gate == grid_dom::AcidGate::Hit, a.accent, a.slide))
    } else {
        None
    };
    let cell_vel = if sel_cell.on {
        format!("{}/8", sel_cell.level)
    } else {
        "--".to_string()
    };
    let step_txt = format!("STEP {}  VEL {}  {}", cell_note, cell_vel, fx_txt);
    let acid_btns_w = if sel_acid_flags.is_some() { 70 } else { 0 };
    let step_limit = ((x0 + GRID_PANEL_W - 16 - acid_btns_w - (cx + 8)) / 8).max(8) as usize;
    f.text_lim(
        cx + 8,
        info_y,
        &step_txt,
        if sel_has_fx { LCYAN } else { LGRAY },
        step_limit,
    );
    if let Some((is_hit, is_acc, is_sld)) = sel_acid_flags {
        let bx = x0 + GRID_PANEL_W - 16 - 68;
        f.button(
            bx,
            info_y - 2,
            32,
            12,
            "ACC",
            if is_acc {
                0xFF8833
            } else if is_hit {
                LGRAY
            } else {
                DGRAY
            },
            if is_acc { 0x3A1A04 } else { 0x000044 },
            is_acc,
        );
        spot(spots, bx, info_y - 2, 32, 12, Action::GridStepToggleAccent);
        f.button(
            bx + 36,
            info_y - 2,
            32,
            12,
            "SLD",
            if is_sld {
                LCYAN
            } else if is_hit {
                LGRAY
            } else {
                DGRAY
            },
            if is_sld { 0x042A36 } else { 0x000044 },
            is_sld,
        );
        spot(
            spots,
            bx + 36,
            info_y - 2,
            32,
            12,
            Action::GridStepToggleSlide,
        );
    }

    let scroll = app
        .grid_col_scroll
        .min(total_cols.saturating_sub(grid_dom::GRID_VISIBLE_COLS));
    let visible_cols = total_cols.min(grid_dom::GRID_VISIBLE_COLS);
    let mp_mode = app.grid_multipage_step_active(module);
    let (mp_base, mp_count) = if mp_mode {
        crate::ui::layout::grid_mp_page_window(page, pages)
    } else {
        (0, 0)
    };

    // Visual columns: normal view maps each GRID channel column to one visual
    // column; multi-page Loom3 STEP view maps each page to one wide column.
    struct VisCol {
        page: usize,
        col: usize,
        x: i32,
        w: i32,
    }
    let vis_cols: Vec<VisCol> = if mp_mode {
        (0..mp_count)
            .map(|v| VisCol {
                page: mp_base + v,
                col: 0,
                x: GRID_COL_X + v as i32 * GRID_MP_COL_PITCH,
                w: GRID_MP_COL_W,
            })
            .collect()
    } else {
        (0..visible_cols)
            .map(|vis| VisCol {
                page,
                col: scroll + vis,
                x: GRID_COL_X + vis as i32 * GRID_COL_PITCH,
                w: GRID_COL_W,
            })
            .collect()
    };
    let playing_pattern = eng.playing && eng.pattern_index == pat_idx && rows > 0;
    let play_page = playing_pattern.then_some(eng.row / grid_dom::GRID_STEPS);
    let play_step = playing_pattern.then_some(eng.row % grid_dom::GRID_STEPS);

    // Column/page headers: compact CHxx-II (normal) or PAGE N CHxx-II labels.
    f.text(x0 + 2, GRID_COL_HEADER_Y + 3, "ROW", LBLUE);
    for vc in &vis_cols {
        let Some(&ins_num) = grid.columns.get(vc.col) else {
            continue;
        };
        let ch = grid.channel_for_column(vc.col);
        let selected_col = vc.col == sel_col;
        let active_page = !mp_mode || vc.page == page;
        let play_page_here = play_page == Some(vc.page);
        let label = if mp_mode {
            format!("PAGE {}  CH{:02}-{:02X}", vc.page + 1, ch + 1, ins_num)
        } else {
            format!("CH{:02}-{:02X}", ch + 1, ins_num)
        };
        let head_color = grid_instrument_color(ins_num);
        let bg = if selected_col && active_page {
            0x1B2A55
        } else if play_page_here {
            0x123448
        } else {
            mix_rgb(
                if vc.page % 2 == 0 { 0x0E1C33 } else { 0x0A1628 },
                head_color,
                0.22,
            )
        };
        f.fill(vc.x, GRID_COL_HEADER_Y, vc.w, GRID_COL_HEADER_H, bg);
        f.rect(
            vc.x,
            GRID_COL_HEADER_Y,
            vc.w,
            GRID_COL_HEADER_H,
            if selected_col && active_page {
                YELLOW
            } else if play_page_here {
                LCYAN
            } else {
                PANEL_LINE_DIM
            },
        );
        f.text_lim(
            vc.x + 3,
            GRID_COL_HEADER_Y + 3,
            &label,
            if selected_col && active_page {
                YELLOW
            } else if play_page_here {
                LCYAN
            } else {
                LCYAN
            },
            ((vc.w - 6) / 8).max(1) as usize,
        );
        let action = if mp_mode {
            Action::GridPageSelect(vc.page)
        } else {
            Action::GridColumnPick(vc.col)
        };
        spot(
            spots,
            vc.x,
            GRID_COL_HEADER_Y,
            vc.w,
            GRID_COL_HEADER_H,
            action,
        );
    }

    for row in 0..grid_dom::GRID_STEPS {
        let ry = GRID_ROWS_Y + row as i32 * GRID_ROW_H;
        let pattern_row = grid_dom::step_row(page, row);
        let selected_row = row == app.grid_row;
        let any_valid = if mp_mode {
            (mp_base..mp_base + mp_count).any(|p| grid_dom::step_row(p, row) < rows)
        } else {
            pattern_row < rows
        };
        let playing_row_visible = play_step == Some(row)
            && play_page.is_some_and(|p| {
                if mp_mode {
                    p >= mp_base && p < mp_base + mp_count
                } else {
                    p == page
                }
            });
        if !mp_mode {
            let grid_w = GRID_COL_X + visible_cols as i32 * GRID_COL_PITCH;
            if playing_row_visible {
                f.fill(x0, ry, grid_w - x0, GRID_ROW_H, 0x122A3E);
            } else if selected_row {
                f.fill(x0, ry, grid_w - x0, GRID_ROW_H, 0x0C1C2C);
            }
        }
        let row_col = if !any_valid {
            DGRAY
        } else if playing_row_visible {
            LCYAN
        } else if selected_row {
            YELLOW
        } else if row % 4 == 0 {
            LGRAY
        } else {
            DGRAY
        };
        let row_label = if mp_mode {
            format!("{:02X}", row)
        } else {
            format!("{:02X}", pattern_row)
        };
        f.text(x0 + 8, ry + 4, &row_label, row_col);

        for vc in &vis_cols {
            if vc.col >= total_cols {
                continue;
            }
            let sx = vc.x;
            let sy = ry + 1;
            let cell_w = vc.w;
            let cell_pattern_row = grid_dom::step_row(vc.page, row);
            let valid = cell_pattern_row < rows;
            let step_data =
                grid_dom::read_step_data(module, grid_idx, pat_idx, vc.col, vc.page, row);
            let on = step_data.on;
            let selected_cell = selected_row && vc.page == page && vc.col == sel_col;
            let in_sel = vc.page == page
                && sel_bounds.is_some_and(|(c0, c1, r0, r1)| {
                    vc.col >= c0 && vc.col <= c1 && row >= r0 && row <= r1
                });
            let playing = play_page == Some(vc.page) && play_step == Some(row);
            let base = if !valid {
                0x04080C
            } else if row % 4 == 0 {
                if vc.page % 2 == 0 {
                    0x122036
                } else {
                    0x16263C
                }
            } else if vc.page % 2 == 0 {
                0x08121E
            } else {
                0x0C1828
            };
            let on_color = grid_instrument_color(step_data.instrument);
            let is_off = on && step_data.note == NOTE_OFF;
            let bg = if on {
                if is_off {
                    mix_rgb(base, LRED, 0.16)
                } else {
                    mix_rgb(base, on_color, 0.26)
                }
            } else if in_sel {
                0x0D2B55
            } else if playing {
                0x16354A
            } else if selected_row && vc.page == page {
                0x102438
            } else {
                base
            };
            let has_fx = step_data.effect != 0 || step_data.param != 0;
            f.fill(sx, sy, cell_w, GRID_CELL_H, bg);
            if on {
                if is_off {
                    let label = "OFF";
                    let tw = 24;
                    let tx = if has_fx {
                        sx + ((cell_w - 28 - tw) / 2).max(2)
                    } else {
                        sx + (cell_w - tw) / 2
                    };
                    f.fill(tx - 1, sy + 3, tw + 2, GRID_CELL_H - 6, 0x180810);
                    f.text(tx, sy + 3, label, LRED);
                } else {
                    // Velocity level 1..=8 scales the inner bar width; the bar is
                    // colored by the step's instrument (the palette "color"), and
                    // pitched steps show their note name over the bar.
                    let inner_max = cell_w - 8;
                    let level = step_data.level.clamp(1, grid_dom::GRID_VEL_LEVELS) as i32;
                    let span = grid_dom::GRID_VEL_LEVELS as i32 - 1;
                    let bar_w = 6 + ((inner_max - 6) * (level - 1)) / span;
                    f.fill(sx + 4, sy + 3, bar_w, GRID_CELL_H - 6, on_color);
                    if step_data.note != grid_dom::GRID_NOTE {
                        let label = note_to_string(step_data.note);
                        let tw = label.chars().count() as i32 * 8;
                        let tx = if has_fx {
                            sx + ((cell_w - 28 - tw) / 2).max(2)
                        } else {
                            sx + (cell_w - tw) / 2
                        };
                        f.fill(tx - 1, sy + 3, tw + 2, GRID_CELL_H - 6, 0x04140C);
                        f.text(tx, sy + 3, &label, YELLOW);
                    }
                }
            }
            if has_fx {
                // Effect code badge (single effect letter + two param digits),
                // shown on lit and effect-only cells. Always 3 chars so it stays
                // inside the narrow GRID cell border.
                let code = grid_fx_code(step_data.effect, step_data.param);
                let fx_x = sx + cell_w - 28;
                f.fill(fx_x, sy + 3, 26, GRID_CELL_H - 6, 0x04140C);
                f.text(fx_x + 1, sy + 3, &code, LCYAN);
            }
            if on && !is_off {
                let col_is_acid = grid
                    .columns
                    .get(vc.col)
                    .is_some_and(|&ins| grid_dom::is_acid_instrument(module, ins));
                if col_is_acid {
                    let acid_s =
                        grid_dom::read_acid_step(module, grid_idx, pat_idx, vc.col, vc.page, row);
                    if acid_s.accent || acid_s.slide {
                        if has_fx {
                            // Keep FX and note text untouched: crisp edge bars
                            // (left = accent, bottom = slide).
                            if acid_s.accent {
                                f.fill(sx + 1, sy + 1, 2, GRID_CELL_H - 2, 0xFF8833);
                            }
                            if acid_s.slide {
                                f.fill(sx + 1, sy + GRID_CELL_H - 3, cell_w - 2, 2, LCYAN);
                            }
                        } else {
                            let mut bx = sx + cell_w - 3;
                            if acid_s.slide {
                                bx -= 9;
                                f.fill(bx, sy + 3, 9, GRID_CELL_H - 6, 0x042834);
                                f.text(bx + 1, sy + 3, "S", LCYAN);
                                bx -= 1;
                            }
                            if acid_s.accent {
                                bx -= 9;
                                f.fill(bx, sy + 3, 9, GRID_CELL_H - 6, 0x381600);
                                f.text(bx + 1, sy + 3, "A", 0xFF8833);
                            }
                        }
                    }
                }
            }
            let border = if selected_cell {
                YELLOW
            } else if in_sel {
                LCYAN
            } else if playing {
                LCYAN
            } else if on {
                if is_off {
                    LRED
                } else {
                    on_color
                }
            } else if !valid {
                0x10151C
            } else if has_fx {
                mix_rgb(0x1A2A3C, LCYAN, 0.55)
            } else if row % 4 == 0 {
                0x2A4466
            } else {
                0x1A2A3C
            };
            f.rect(sx, sy, cell_w, GRID_CELL_H, border);
            let action = if mp_mode {
                Action::GridStepPage(vc.page, vc.col, row)
            } else {
                Action::GridStep(vc.col, row)
            };
            spot(spots, sx, sy, cell_w, GRID_CELL_H, action);
        }
    }

    let hint_y = GRID_PANEL_Y + GRID_PANEL_H + 1;
    if app.grid_sel.is_some() && app.grid_clip.is_some() {
        f.text(
            x0,
            hint_y,
            "CLIPBOARD PASTE MODE - click places the copied block - Esc exits",
            YELLOW,
        );
    } else if app.grid_note_latch {
        f.text(
            x0,
            hint_y,
            "ROOT LATCH - press a piano key to set this column's root - Esc cancels",
            YELLOW,
        );
    } else if app.grid_key_jam {
        f.text(
            x0,
            hint_y,
            "KEY JAM - piano keys preview the GRID sound only (K toggles write + play)",
            YELLOW,
        );
    } else {
        f.text(
            x0,
            hint_y,
            "Click/Drag=paint  DblClick=clear  Del=clear  RClick=palette  Piano=play+write",
            DGRAY,
        );
    }
    f.text(
        x0,
        hint_y + 10,
        "Shift+Drag=select Ctrl+C/X/V -/= or V step/Ctrl+Wheel=vel Ctrl+E=gen",
        DGRAY,
    );
    f.text(
        x0,
        hint_y + 20,
        "Arrows=move Tab=grid PgUp/Dn I=pick Ins=+col [ ]=oct Shift+Enter=FX K=jam",
        DGRAY,
    );
    draw_grid_note_picker_popup(f, app, module, spots);
    draw_grid_palette_popup(f, app, module, spots);
}

/// Horizontal 16-step `LOOM3 ACID` sequencer view over a single Loom3 channel.
fn draw_grid_acid(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    module: &Module,
    spots: &mut Vec<Hotspot>,
) {
    let total_grids = module.grids.len();
    let Some(grid_idx) = App::active_grid_index(module, app.grid_index) else {
        return;
    };
    let grid = &module.grids[grid_idx];
    let Some(col_idx) = app.grid_acid_column(module) else {
        draw_grid_editor(f, app, eng, module, spots);
        return;
    };
    let ins_num = grid.columns[col_idx];
    let ch = grid.channel_for_column(col_idx);
    let pat_idx = app.current_pattern_index(module);
    let rows = module
        .pattern_at(pat_idx)
        .map(|p| p.rows)
        .unwrap_or(DEFAULT_ROWS);
    let pages = grid_dom::page_count(rows);
    let page = app.grid_page.min(pages - 1);
    let x0 = GRID_PANEL_X + 8;
    let y0 = GRID_PANEL_Y + 12;
    let acid_accent = 0xFF8833;
    let acid_info = grid_dom::acid_instrument_patch(module, ins_num);
    let acid_sample_idx = acid_info.map(|(smp_idx, _)| smp_idx);
    let patch = acid_info.map(|(_, p)| p).unwrap_or_default();
    let acid_layer_name = acid_sample_idx
        .and_then(|smp_idx| {
            module
                .instruments
                .get((ins_num.saturating_sub(1)) as usize)
                .and_then(|ins| ins.samples.get(smp_idx))
                .map(|s| s.name.as_str())
        })
        .unwrap_or("");
    let preset_lookup =
        crate::preset_store::acid_preset_lookup(&patch, acid_layer_name, &app.acid_presets);

    // Header row: GRID selector + preset selector + STEP toggle.
    let nav_y = y0;
    f.button(x0, nav_y, 14, 12, "<", LGRAY, 0x000066, false);
    spot(spots, x0, nav_y, 14, 12, Action::GridPrev);
    let title = format!(
        "LOOM3 ACID: {} ({}/{})",
        take_chars(&grid.name, 10),
        grid_idx + 1,
        total_grids
    );
    let tx = x0 + 18;
    f.text(tx, nav_y + 2, &title, acid_accent);
    let next_x = tx + title.chars().count() as i32 * 8 + 6;
    let title_hit_x = tx - 2;
    spot(
        spots,
        title_hit_x,
        nav_y,
        (next_x - 2 - title_hit_x).max(8),
        12,
        Action::GridSelectOpen,
    );
    f.button(next_x, nav_y, 14, 12, ">", LGRAY, 0x000066, false);
    spot(spots, next_x, nav_y, 14, 12, Action::GridNext);
    f.button(next_x + 18, nav_y, 54, 12, "+ GRID", LGRAY, 0x000066, false);
    spot(spots, next_x + 18, nav_y, 54, 12, Action::GridSetupOpen);
    f.button(next_x + 76, nav_y, 40, 12, "STEP", LCYAN, 0x001828, false);
    spot(
        spots,
        next_x + 76,
        nav_y,
        40,
        12,
        Action::GridToggleAcidView,
    );
    // Preset selector: < name (i/N) >, matching the GRID selector style.
    // Arrows step presets immediately; clicking the name/count opens the full
    // built-in + custom picker list.
    let preset_left = next_x + 122;
    let preset_right = GRID_PANEL_X + GRID_PANEL_W - 10;
    let total_presets = preset_lookup.entries.len();
    let count_txt = match preset_lookup.position {
        Some(pos) => format!(" ({}/{})", pos + 1, total_presets),
        None => format!(" (-/{})", total_presets),
    };
    let max_preset_chars = ((preset_right - preset_left - 38).max(8) / 8) as usize;
    let name_cap = max_preset_chars.saturating_sub(count_txt.chars().count());
    let preset_text = format!("{}{}", take_chars(&preset_lookup.name, name_cap), count_txt);
    let preset_col = if preset_lookup.custom {
        LGREEN
    } else {
        acid_accent
    };
    f.button(preset_left, nav_y, 14, 12, "<", LGRAY, 0x000066, false);
    spot(
        spots,
        preset_left,
        nav_y,
        14,
        12,
        Action::GridAcidPresetPrev,
    );
    let preset_name_x = preset_left + 18;
    f.text(preset_name_x, nav_y + 2, &preset_text, preset_col);
    let preset_next_x = preset_name_x + preset_text.chars().count() as i32 * 8 + 6;
    let preset_hit_x = preset_name_x - 2;
    spot(
        spots,
        preset_hit_x,
        nav_y,
        (preset_next_x - 2 - preset_hit_x).max(8),
        12,
        Action::GridAcidPresetOpen,
    );
    f.button(preset_next_x, nav_y, 14, 12, ">", LGRAY, 0x000066, false);
    spot(
        spots,
        preset_next_x,
        nav_y,
        14,
        12,
        Action::GridAcidPresetNext,
    );
    let info = format!(
        "CH{:02} I{:02X} P{:02X} PG {}/{}",
        ch + 1,
        ins_num,
        pat_idx,
        page + 1,
        pages
    );
    let ix = GRID_PANEL_X + GRID_PANEL_W - 10 - info.chars().count() as i32 * 8;

    // Compact action strip: WAVE, TUNE, SCALE, RAND, MUT, ROT, OCT, CLR, PAGE, PLAY.
    let by = y0 + 15;
    let wave_label = if patch.waveform == 0 { "SAW" } else { "SQR" };
    f.button(x0, by, 34, 14, wave_label, acid_accent, 0x261204, true);
    spot(spots, x0, by, 34, 14, Action::GridAcidWaveToggle);

    let tune_x = x0 + 38;
    f.button(tune_x, by, 14, 14, "-", LGRAY, 0x000066, false);
    spot(spots, tune_x, by, 14, 14, Action::GridAcidTuneStep(-1));
    f.fill(tune_x + 15, by, 28, 14, BLACK);
    f.rect(tune_x + 15, by, 28, 14, PANEL_LINE_DIM);
    f.text_center(tune_x + 29, by + 3, &format!("{:+}", patch.tuning), YELLOW);
    f.button(tune_x + 44, by, 14, 14, "+", LGRAY, 0x000066, false);
    spot(spots, tune_x + 44, by, 14, 14, Action::GridAcidTuneStep(1));

    let scale_x = tune_x + 62;
    let scale_lbl = format!(
        "{} {}",
        JAM_ROOT_NAMES[grid.scale_root_pc() as usize],
        module.scale_short_at(grid.scale_idx())
    );
    f.button(
        scale_x,
        by,
        58,
        14,
        &scale_lbl,
        LGRAY,
        0x000066,
        app.grid_note_picker.is_some(),
    );
    spot(spots, scale_x, by, 58, 14, Action::GridNotePickerOpen);

    let gen_x = scale_x + 64;
    f.button(gen_x, by, 40, 14, "RAND", acid_accent, 0x261204, false);
    spot(spots, gen_x, by, 40, 14, Action::GridAcidRand);
    f.button(gen_x + 43, by, 32, 14, "MUT", YELLOW, 0x1A1804, false);
    spot(spots, gen_x + 43, by, 32, 14, Action::GridAcidMutate);
    f.button(gen_x + 78, by, 16, 14, "<", LGRAY, 0x000066, false);
    spot(spots, gen_x + 78, by, 16, 14, Action::GridAcidRotate(-1));
    f.button(gen_x + 96, by, 16, 14, ">", LGRAY, 0x000066, false);
    spot(spots, gen_x + 96, by, 16, 14, Action::GridAcidRotate(1));
    f.button(gen_x + 116, by, 24, 14, "-1", LGRAY, 0x000066, false);
    spot(
        spots,
        gen_x + 116,
        by,
        24,
        14,
        Action::GridAcidTranspose(-1),
    );
    f.button(gen_x + 142, by, 24, 14, "+1", LGRAY, 0x000066, false);
    spot(spots, gen_x + 142, by, 24, 14, Action::GridAcidTranspose(1));
    f.button(gen_x + 169, by, 24, 14, "-O", LGRAY, 0x000066, false);
    spot(
        spots,
        gen_x + 169,
        by,
        24,
        14,
        Action::GridAcidTranspose(-12),
    );
    f.button(gen_x + 195, by, 24, 14, "+O", LGRAY, 0x000066, false);
    spot(
        spots,
        gen_x + 195,
        by,
        24,
        14,
        Action::GridAcidTranspose(12),
    );
    f.button(gen_x + 223, by, 30, 14, "CLR", LRED, 0x200808, false);
    spot(spots, gen_x + 223, by, 30, 14, Action::GridAcidClearPage);

    let pg_x = gen_x + 259;
    f.button(pg_x, by, 14, 14, "<", LGRAY, 0x000066, false);
    spot(spots, pg_x, by, 14, 14, Action::GridPagePrev);
    f.text(
        pg_x + 17,
        by + 3,
        &format!("{}/{}", page + 1, pages),
        YELLOW,
    );
    f.button(pg_x + 44, by, 14, 14, ">", LGRAY, 0x000066, false);
    spot(spots, pg_x + 44, by, 14, 14, Action::GridPageNext);

    let play_x = GRID_PANEL_X + GRID_PANEL_W - 8 - 70;
    let playing_grid = eng.playing && eng.preview_grid_only;
    let l3_play_x = play_x - 4 - 64;
    f.button(
        l3_play_x,
        by,
        64,
        14,
        if playing_grid { "STOP L3" } else { "PLAY L3" },
        acid_accent,
        if playing_grid { 0x3A1800 } else { 0x261204 },
        playing_grid,
    );
    spot(spots, l3_play_x, by, 64, 14, Action::GridPreviewToggle);
    let playing_pattern = eng.playing
        && eng.mode == PlayMode::Pattern
        && !eng.preview_grid_only
        && eng.preview_channels.is_none();
    f.button(
        play_x,
        by,
        70,
        14,
        "PLAY PAT",
        LGRAY,
        0x000066,
        playing_pattern,
    );
    spot(spots, play_x, by, 70, 14, Action::PlayPattern);

    // Inline live rotary knob rack (reuses Sound Lab's pixel-art knob renderer).
    f.fill(x0, 191, GRID_PANEL_W - 16, 80, 0x0A0810);
    f.rect(x0, 191, GRID_PANEL_W - 16, 80, PANEL_LINE_DIM);
    let knob_defs = [
        ("CUTOFF", patch.cutoff),
        ("RESON.", patch.resonance),
        ("ENV MOD", patch.env_mod),
        ("DECAY", patch.decay),
        ("ACCENT", patch.accent),
        ("DRIVE", patch.drive),
    ];
    for (idx, (label, val)) in knob_defs.iter().enumerate() {
        let cx = acid_knob_cx(idx);
        let active = app
            .grid_acid_knob_drag
            .as_ref()
            .is_some_and(|(drag_idx, _, _, _)| *drag_idx == idx);
        let frac = *val as f32 / 100.0;
        let readout = format!("{}%", val);
        dialogs::draw_rotary_knob(
            f,
            cx,
            ACID_KNOB_Y,
            ACID_KNOB_R,
            frac,
            label,
            &readout,
            acid_accent,
            active,
        );
    }

    // Left lane labels.
    let lbl_w = ACID_STEP_X - ACID_LABEL_X - 4;
    let lane_labels = [
        (ACID_HDR_Y, ACID_HDR_H, "STEP", LBLUE),
        (ACID_NOTE_Y, ACID_NOTE_H, "NOTE", YELLOW),
        (ACID_OCT_Y, ACID_OCT_H, "OCT", LCYAN),
        (ACID_GATE_Y, ACID_GATE_H, "GATE", LGRAY),
        (ACID_ACC_Y, ACID_ACC_H, "ACC", acid_accent),
        (ACID_SLD_Y, ACID_SLD_H, "SLD", LCYAN),
    ];
    for (ly, lh, text, col) in lane_labels {
        f.fill(ACID_LABEL_X, ly, lbl_w, lh, 0x08101C);
        f.rect(ACID_LABEL_X, ly, lbl_w, lh, PANEL_LINE_DIM);
        f.text_center(ACID_LABEL_X + lbl_w / 2, ly + (lh - 8) / 2, text, col);
    }
    let lock_is_res = app.grid_acid_lock_mode;
    f.fill(ACID_LABEL_X, ACID_LOCK_Y, lbl_w, ACID_LOCK_H, 0x08101C);
    f.rect(
        ACID_LABEL_X,
        ACID_LOCK_Y,
        lbl_w,
        ACID_LOCK_H,
        if lock_is_res { LCYAN } else { acid_accent },
    );
    f.text_center(
        ACID_LABEL_X + lbl_w / 2,
        ACID_LOCK_Y + 14,
        if lock_is_res { "RES" } else { "CUT" },
        if lock_is_res { LCYAN } else { acid_accent },
    );
    f.text_center(
        ACID_LABEL_X + lbl_w / 2,
        ACID_LOCK_Y + 26,
        if lock_is_res { "Yxx" } else { "Zxx" },
        LGRAY,
    );
    f.text_center(ACID_LABEL_X + lbl_w / 2, ACID_LOCK_Y + 40, "[flip]", DGRAY);
    spot(
        spots,
        ACID_LABEL_X,
        ACID_LOCK_Y,
        lbl_w,
        ACID_LOCK_H,
        Action::GridAcidLockModeToggle,
    );

    let play_step = if eng.playing && eng.pattern_index == pat_idx && rows > 0 {
        let bar = eng.row / grid_dom::GRID_STEPS;
        (bar == page).then_some(eng.row % grid_dom::GRID_STEPS)
    } else {
        None
    };
    let root_note = grid.root_note(col_idx) as i32;

    for step in 0..grid_dom::GRID_STEPS {
        let sx = ACID_STEP_X + step as i32 * ACID_STEP_PITCH;
        let pat_row = grid_dom::step_row(page, step);
        let valid = pat_row < rows;
        let is_cursor = step == app.grid_row;
        let is_play = valid && play_step == Some(step);
        let beat_group = (step / 4) % 2 == 0;
        let base_bg = if !valid {
            0x05070B
        } else if is_play {
            0x183448
        } else if beat_group {
            0x0C1626
        } else {
            0x09111E
        };
        let step_data = grid_dom::read_acid_step(module, grid_idx, pat_idx, col_idx, page, step);
        let is_hit = step_data.gate == grid_dom::AcidGate::Hit;
        let is_off = step_data.gate == grid_dom::AcidGate::Off;

        // STEP header cell.
        let hdr_col = if !valid {
            DGRAY
        } else if is_play {
            WHITE
        } else if is_cursor {
            YELLOW
        } else if step % 4 == 0 {
            acid_accent
        } else {
            LGRAY
        };
        f.fill(
            sx,
            ACID_HDR_Y,
            ACID_STEP_W,
            ACID_HDR_H,
            if is_play {
                0x28506A
            } else if is_cursor {
                0x2A2208
            } else {
                base_bg
            },
        );
        f.rect(
            sx,
            ACID_HDR_Y,
            ACID_STEP_W,
            ACID_HDR_H,
            if is_cursor { YELLOW } else { PANEL_LINE_DIM },
        );
        f.text_center(
            sx + ACID_STEP_W / 2,
            ACID_HDR_Y + 3,
            &format!("{:02}", step + 1),
            hdr_col,
        );

        // NOTE cell.
        let note_bg = if is_hit {
            0x1D2234
        } else if is_off {
            0x1B0C10
        } else {
            base_bg
        };
        f.fill(sx, ACID_NOTE_Y, ACID_STEP_W, ACID_NOTE_H, note_bg);
        f.rect(
            sx,
            ACID_NOTE_Y,
            ACID_STEP_W,
            ACID_NOTE_H,
            if is_cursor {
                YELLOW
            } else if is_hit {
                acid_accent
            } else {
                PANEL_LINE_DIM
            },
        );
        let note_lbl = if is_hit {
            note_to_string(step_data.note)
        } else if is_off {
            "OFF".to_string()
        } else {
            "---".to_string()
        };
        f.text_center(
            sx + ACID_STEP_W / 2,
            ACID_NOTE_Y + 10,
            &note_lbl,
            if is_hit {
                YELLOW
            } else if is_off {
                LRED
            } else {
                DGRAY
            },
        );

        // OCT cell (-1 / 0 / +1 relative to column root).
        let rel = step_data.note as i32 - root_note;
        let oct_txt = if !is_hit {
            "."
        } else if rel >= 6 {
            "+1"
        } else if rel <= -6 {
            "-1"
        } else {
            "0"
        };
        let oct_bg = if is_hit && rel.abs() >= 6 {
            0x12303C
        } else {
            base_bg
        };
        f.fill(sx, ACID_OCT_Y, ACID_STEP_W, ACID_OCT_H, oct_bg);
        f.rect(sx, ACID_OCT_Y, ACID_STEP_W, ACID_OCT_H, PANEL_LINE_DIM);
        f.text_center(
            sx + ACID_STEP_W / 2,
            ACID_OCT_Y + 6,
            oct_txt,
            if !is_hit {
                DGRAY
            } else if rel >= 6 {
                YELLOW
            } else if rel <= -6 {
                LCYAN
            } else {
                LGRAY
            },
        );
        spot(
            spots,
            sx,
            ACID_OCT_Y,
            ACID_STEP_W,
            ACID_OCT_H,
            Action::GridAcidCycleOctave(step),
        );

        // GATE cell (HIT / TIE / OFF).
        let (gate_lbl, gate_bg, gate_fg) = match step_data.gate {
            grid_dom::AcidGate::Hit => ("HIT", 0x163222, LGREEN),
            grid_dom::AcidGate::Tie => ("TIE", 0x142030, LCYAN),
            grid_dom::AcidGate::Off => ("OFF", 0x260E12, LRED),
        };
        f.fill(sx, ACID_GATE_Y, ACID_STEP_W, ACID_GATE_H, gate_bg);
        f.rect(
            sx,
            ACID_GATE_Y,
            ACID_STEP_W,
            ACID_GATE_H,
            if is_hit {
                LGREEN
            } else if is_off {
                LRED
            } else {
                PANEL_LINE_DIM
            },
        );
        f.text_center(sx + ACID_STEP_W / 2, ACID_GATE_Y + 7, gate_lbl, gate_fg);
        spot(
            spots,
            sx,
            ACID_GATE_Y,
            ACID_STEP_W,
            ACID_GATE_H,
            Action::GridAcidCycleGate(step),
        );

        // ACC LED toggle.
        let acc_on = is_hit && step_data.accent;
        f.fill(
            sx,
            ACID_ACC_Y,
            ACID_STEP_W,
            ACID_ACC_H,
            if acc_on { 0x3D1A00 } else { base_bg },
        );
        f.rect(
            sx,
            ACID_ACC_Y,
            ACID_STEP_W,
            ACID_ACC_H,
            if acc_on { acid_accent } else { PANEL_LINE_DIM },
        );
        f.fill(
            sx + ACID_STEP_W / 2 - 5,
            ACID_ACC_Y + 7,
            10,
            8,
            if acc_on { acid_accent } else { 0x222630 },
        );
        spot(
            spots,
            sx,
            ACID_ACC_Y,
            ACID_STEP_W,
            ACID_ACC_H,
            Action::GridAcidToggleAccent(step),
        );

        // SLD LED toggle.
        let sld_on = is_hit && step_data.slide;
        f.fill(
            sx,
            ACID_SLD_Y,
            ACID_STEP_W,
            ACID_SLD_H,
            if sld_on { 0x062C38 } else { base_bg },
        );
        f.rect(
            sx,
            ACID_SLD_Y,
            ACID_STEP_W,
            ACID_SLD_H,
            if sld_on { LCYAN } else { PANEL_LINE_DIM },
        );
        f.fill(
            sx + ACID_STEP_W / 2 - 5,
            ACID_SLD_Y + 7,
            10,
            8,
            if sld_on { LCYAN } else { 0x1E2630 },
        );
        spot(
            spots,
            sx,
            ACID_SLD_Y,
            ACID_STEP_W,
            ACID_SLD_H,
            Action::GridAcidToggleSlide(step),
        );

        // CUT (Zxx) / RES (Yxx) mini-bar lock cell.
        let lock_val = if lock_is_res {
            step_data.lock_res
        } else {
            step_data.lock_cutoff
        };
        let other_lock = if lock_is_res {
            step_data.lock_cutoff.is_some()
        } else {
            step_data.lock_res.is_some()
        };
        let lock_col = if lock_is_res { LCYAN } else { acid_accent };
        let other_col = if lock_is_res { acid_accent } else { LCYAN };
        let blocked = is_hit && step_data.accent && step_data.slide;
        f.fill(sx, ACID_LOCK_Y, ACID_STEP_W, ACID_LOCK_H, base_bg);
        f.rect(
            sx,
            ACID_LOCK_Y,
            ACID_STEP_W,
            ACID_LOCK_H,
            if lock_val.is_some() {
                lock_col
            } else {
                PANEL_LINE_DIM
            },
        );
        if blocked {
            f.text_center(sx + ACID_STEP_W / 2, ACID_LOCK_Y + 24, "300", DGRAY);
        } else if let Some(v) = lock_val {
            let inner_h = ACID_LOCK_H - 14;
            let bar_h = ((v as i32 * inner_h) / 100).clamp(2, inner_h);
            f.fill(
                sx + 5,
                ACID_LOCK_Y + ACID_LOCK_H - 3 - bar_h,
                ACID_STEP_W - 10,
                bar_h,
                lock_col,
            );
            f.text_center(
                sx + ACID_STEP_W / 2,
                ACID_LOCK_Y + 3,
                &format!("{:02}", v),
                WHITE,
            );
        } else {
            f.text_center(sx + ACID_STEP_W / 2, ACID_LOCK_Y + 24, "--", 0x334055);
        }
        // Corner indicator showing the hidden lane (RES when viewing CUT, or
        // CUT when viewing RES) also has a lock on this step.
        if !blocked && other_lock {
            f.fill(sx + ACID_STEP_W - 5, ACID_LOCK_Y + 2, 3, 3, other_col);
        }
    }

    let hint_y = GRID_PANEL_Y + GRID_PANEL_H + 1;
    if app.grid_key_jam {
        f.text(
            x0,
            hint_y,
            "KEY JAM - piano keys audition the Loom3 patch only (K toggles write + play)",
            YELLOW,
        );
    } else {
        f.text(
            x0,
            hint_y,
            "ACID VIEW (horizontal 16-step) - click STEP to return to the column GRID",
            acid_accent,
        );
    }
    f.text(
        x0,
        hint_y + 10,
        "Drag knobs=filter  Drag NOTE=pitch  Drag CUT/RES=Zxx/Yxx  RClick GATE=OFF",
        DGRAY,
    );
    f.text(
        x0,
        hint_y + 20,
        "Space=preview  Arrows=move  Enter=HIT/TIE  K=jam  Sh+A/S=ACC/SLD",
        DGRAY,
    );
    f.text(ix, hint_y + 20, &info, LCYAN);
    draw_grid_note_picker_popup(f, app, module, spots);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_fx_code_always_fits_the_cell_badge() {
        for effect in 0..=0x23u8 {
            let code = grid_fx_code(effect, 0x4F);
            assert_eq!(
                code.chars().count(),
                3,
                "effect {effect:#X} badge {code:?} must stay 3 chars wide"
            );
            assert_eq!(code.chars().next(), Some(effect_to_char(effect)));
            assert_eq!(&code[1..], "4F");
        }
        assert_eq!(grid_fx_code(0x1B, 0x4F), "R4F");
        assert_eq!(grid_fx_code(0x21, 0x11), "X11");
        assert_eq!(grid_fx_code(0x22, 0x7F), "Y7F");
        let cell_inner = GRID_COL_W - 31 - 1;
        assert!(
            3 * 8 <= cell_inner,
            "3-char FX badge overflows the GRID cell"
        );
    }
}
