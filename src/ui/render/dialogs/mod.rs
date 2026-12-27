//! Rendering helpers extracted from the monolithic render module.

use super::*;

pub(super) fn darken(f: &mut Frame, factor: f32) {
    for p in f.px.iter_mut() {
        let r = ((*p >> 16) & 0xFF) as f32 * factor;
        let g = ((*p >> 8) & 0xFF) as f32 * factor;
        let b = (*p & 0xFF) as f32 * factor;
        *p = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
    }
}

pub(super) fn draw_modal(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    dialog: &Dialog,
    spots: &mut Vec<Hotspot>,
) {
    darken(f, 0.42);
    match dialog {
        Dialog::Message {
            title,
            lines,
            error,
        } => draw_message_modal(f, title, lines, *error, spots),
        Dialog::Confirm { title, message, .. } => draw_confirm_modal(f, title, message, spots),
        Dialog::CloseConfirm { .. } => draw_close_confirm_modal(f, spots),
        Dialog::DropImport { paths, .. } => draw_drop_import_modal(f, paths.len(), spots),
        Dialog::Prompt {
            title,
            value,
            max_len,
            help,
            ..
        } => draw_prompt_modal(f, title, value, *max_len, help, spots),
        Dialog::File(state) => draw_file_modal(f, app, eng, state, spots),
        Dialog::FxAssist(state) => draw_fx_assist_modal(f, app, state, spots),
        Dialog::PatternTools(state) => draw_pattern_tools_modal(f, app, state, spots),
        Dialog::SoundLab(state) => draw_sound_lab_modal(f, app, eng, state, spots),
        Dialog::WavExport => draw_wav_export_modal(f, app, spots),
        Dialog::LanePicker(state) => draw_lane_picker_modal(f, eng, state, spots),
        Dialog::SongList(state) => draw_song_list_modal(f, state, spots),
        Dialog::GridInstrument(state) => draw_grid_picker_modal(f, eng, state, spots),
        Dialog::GridGen(state) => draw_grid_gen_modal(f, state, spots),
        Dialog::AddInstrument => draw_add_instrument_modal(f, spots),
        Dialog::NewLayerType => draw_new_layer_type_modal(f, spots),
        Dialog::StarterLayerPicker(state) => draw_starter_layer_modal(f, app, eng, state, spots),
        Dialog::SongInfo => draw_song_info_modal(f, app, eng, spots),
        Dialog::ImportNotes(state) => draw_import_notes_modal(f, state, spots),
        Dialog::AudioMonitor => draw_audio_monitor_modal(f, app, eng, spots),
        Dialog::AudioDevices(state) => draw_audio_devices_modal(f, app, state, spots),
        Dialog::AudioRecord(state) => draw_audio_record_modal(f, app, state, spots),
        Dialog::SampleRender(state) => draw_sample_render_modal(f, eng, state, spots),
        Dialog::MidiExport(state) => draw_midi_export_modal(f, app, eng, state, spots),
        Dialog::MixAnalysis(state) => draw_mix_analysis_modal(f, state, spots),
        Dialog::MasterFx => master_fx::draw_master_fx_modal(f, app, eng, spots),
        Dialog::Routing(state) => routing::draw_routing_modal(f, app, eng, state, spots),
        Dialog::ScaleEditor(state) => {
            scale_editor::draw_scale_editor_modal(f, app, eng, state, spots)
        }
        Dialog::Welcome => welcome::draw_welcome_modal(f, app, spots),
        Dialog::AiAssist => ai_assist::draw_ai_assist_modal(f, app, spots),
    }
}

mod ai_assist;
mod analysis;
mod basic;
mod file_browser;
mod fx_assist_modal;
mod info;
mod master_fx;
mod record_render;
mod routing;
mod scale_editor;
mod sound_lab;
mod welcome;
pub(in crate::ui) use master_fx::{
    master_fx_knob_at, master_fx_knob_value, set_master_fx_knob_value, MASTER_FX_KNOBS,
};
pub(in crate::ui) use routing::{routing_knob_range, routing_knob_value, set_routing_knob_value};
pub(in crate::ui::render) use sound_lab::draw_rotary_knob;

use analysis::*;
use basic::*;
use file_browser::*;
use fx_assist_modal::*;
use info::*;
use record_render::*;
use sound_lab::*;

pub(super) fn draw_grid_gen_modal(f: &mut Frame, state: &GridGenState, spots: &mut Vec<Hotspot>) {
    let w = 560;
    let h = 236;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    let title = format!("GRID GENERATOR   {}", state.bounds_summary());
    modal_frame(f, spots, x, y, w, h, &title);
    let desc = match state.mode {
        GridGenMode::Euclid => {
            "Euclidean rhythm (tiled across the target steps). Rotate shifts hits later."
        }
        GridGenMode::Random => {
            "Random fill: each step is lit with the chosen density (8/8 = every step)."
        }
    };
    for (i, line) in wrap_text(desc, 64).iter().take(2).enumerate() {
        f.text(x + 12, y + 24 + i as i32 * 10, line, LGRAY);
    }
    let fields = state.visible_fields();
    let mut fy = y + 52;
    for (idx, field) in fields.iter().enumerate() {
        let active = idx == state.active;
        f.text(
            x + 14,
            fy,
            &format!(
                "{}{}",
                if active { "> " } else { "  " },
                GridGenState::field_label(*field)
            ),
            if active { YELLOW } else { LBLUE },
        );
        let val = state.field_value(*field);
        let minus_x = x + w - 152;
        let val_x = x + w - 132;
        let plus_x = x + w - 60;
        f.button(minus_x, fy - 3, 16, 14, "-", WHITE, 0x000066, false);
        spot(
            spots,
            minus_x,
            fy - 3,
            16,
            14,
            Action::GridGenAdjust(idx, -1),
        );
        f.fill(val_x, fy - 3, 66, 14, 0x000008);
        f.rect(
            val_x,
            fy - 3,
            66,
            14,
            if active { YELLOW } else { PANEL_LINE_DIM },
        );
        let vx = val_x + (66 - val.chars().count() as i32 * 8) / 2;
        f.text(
            vx.max(val_x + 2),
            fy,
            &val,
            if active { YELLOW } else { WHITE },
        );
        f.button(plus_x, fy - 3, 16, 14, "+", WHITE, 0x000066, false);
        spot(spots, plus_x, fy - 3, 16, 14, Action::GridGenAdjust(idx, 1));
        fy += 24;
    }
    f.text(
        x + 12,
        y + h - 46,
        "Up/Down field   Left/Right adjust   Enter apply   Esc cancel",
        0x6688AA,
    );
    if !state.message.is_empty() {
        f.text_lim(x + 12, y + h - 32, &state.message, LRED, 66);
    }
    let by = y + h - 26;
    f.button(x + 12, by, 120, 18, "APPLY [Enter]", WHITE, 0x000066, true);
    spot(spots, x + 12, by, 120, 18, Action::GridGenApply);
    f.button(
        x + w - 112,
        by,
        100,
        18,
        "CANCEL [Esc]",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, x + w - 112, by, 100, 18, Action::GridGenCancel);
}

pub(super) fn draw_grid_picker_modal(
    f: &mut Frame,
    eng: &Engine,
    state: &GridPickerState,
    spots: &mut Vec<Hotspot>,
) {
    let module = &eng.module;
    let w = 500;
    let h = 330;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    let title = format!("GRID COLUMN {} INSTRUMENT", state.column + 1);
    modal_frame(f, spots, x, y, w, h, &title);
    let total = MAX_INSTRUMENTS;
    let visible = crate::grid::GRID_PICKER_VISIBLE;
    let scroll = visible_scroll_offset(state.scroll, state.selected, total, visible);
    let first = scroll + 1;
    let last = (scroll + visible).min(total);
    let current = module
        .grids
        .get(state.grid)
        .and_then(|g| g.columns.get(state.column))
        .copied();
    let cur_txt = current
        .map(|i| format!("I{:02X}", i))
        .unwrap_or_else(|| "--".to_string());
    f.text_lim(
        x + 10,
        y + 22,
        &format!(
            "Current {}   slots {}-{}/{}   (click or Enter)",
            cur_txt, first, last, total
        ),
        LGRAY,
        59,
    );
    let lx = x + 10;
    let ly = y + 36;
    let lw = w - 20;
    let row_h = 14;
    let lh = visible as i32 * row_h;
    let list_w = if total > visible { lw - 10 } else { lw };
    f.fill(lx, ly, lw, lh, 0x000008);
    f.rect(lx, ly, lw, lh, PANEL_LINE_DIM);
    for i in 0..visible {
        let idx = scroll + i;
        if idx >= total {
            break;
        }
        let ry = ly + 1 + i as i32 * row_h;
        let selected = idx == state.selected;
        let is_current = current == Some((idx + 1) as u8);
        let bg = if selected { CURSOR_BG } else { 0x000008 };
        f.fill(lx + 1, ry, list_w - 2, row_h - 1, bg);
        if is_current {
            f.text(lx + 5, ry + 3, "*", if selected { YELLOW } else { LCYAN });
        }
        let ins = &module.instruments[idx];
        let name = if !ins.name.is_empty() {
            ins.name.clone()
        } else if let Some(s) = ins.samples.iter().find(|s| !s.name.is_empty()) {
            s.name.clone()
        } else if ins.has_samples() {
            "(unnamed)".to_string()
        } else {
            "--".to_string()
        };
        let samples = ins.samples.iter().filter(|s| !s.data.is_empty()).count();
        let text = format!(
            "{:02X}  {:<22} {:>2}s",
            idx + 1,
            take_chars(&name, 22),
            samples
        );
        let col = if selected {
            YELLOW
        } else if is_current {
            LCYAN
        } else if ins.has_samples() {
            LGRAY
        } else {
            DGRAY
        };
        f.text_lim(lx + 17, ry + 3, &text, col, 56);
        spot(
            spots,
            lx,
            ry,
            list_w - 2,
            row_h,
            Action::GridPickColumn(idx),
        );
    }
    if total > visible {
        f.scrollbar_v(lx + lw - 8, ly + 1, 7, lh - 2, total, visible, scroll);
    }
    f.text(
        x + 10,
        y + h - 22,
        "Enter assign  Up/Down  PgUp/PgDn  Esc cancel",
        0x6688AA,
    );
    f.button(
        x + w - 92,
        y + h - 28,
        80,
        16,
        "CANCEL",
        WHITE,
        0x000066,
        false,
    );
    spot(
        spots,
        x + w - 92,
        y + h - 28,
        80,
        16,
        Action::GridPickCancel,
    );
}

pub(super) fn draw_new_layer_type_modal(f: &mut Frame, spots: &mut Vec<Hotspot>) {
    let w = 420;
    let h = 212;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, "NEW LAYER - CHOOSE SOURCE TYPE");
    let ix = x + 14;
    let iw = w - 28;
    f.text(
        ix,
        y + 24,
        "Create a new sound layer inside the selected instrument:",
        LGRAY,
    );
    let options: [(&str, &str, Action); 5] = [
        (
            "SYNTH   - oscillator / pitch envelope / filter (1)",
            "1",
            Action::NewLayerTypeChoose(0),
        ),
        (
            "DRUM    - pitch/noise/body percussion layer (2)",
            "2",
            Action::NewLayerTypeChoose(1),
        ),
        (
            "FX      - riser/sweep/noise effect layer (3)",
            "3",
            Action::NewLayerTypeChoose(2),
        ),
        (
            "SID     - live MOS 6581/8580 ChipTune voice (4)",
            "4",
            Action::NewLayerTypeChoose(3),
        ),
        (
            "LOOM3   - live diode-ladder acid bass voice (5)",
            "5",
            Action::NewLayerTypeChoose(4),
        ),
    ];
    let mut by = y + 40;
    for (label, _key, action) in options {
        f.button(ix, by, iw, 20, label, LGRAY, 0x000066, false);
        spot(spots, ix, by, iw, 20, action);
        by += 24;
    }
    f.text(
        ix,
        y + h - 34,
        "The selected layer editor opens with parameters and live preview.",
        DGRAY,
    );
    f.text(
        ix,
        y + h - 20,
        "1 Synth  2 Drum  3 FX  4 SID  5 LOOM3  Esc cancel",
        0x88AACC,
    );
}

pub(super) fn draw_starter_layer_modal(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    state: &StarterLayerState,
    spots: &mut Vec<Hotspot>,
) {
    let kit = crate::starter::build_starter_instruments();
    let w = 430;
    let h = 452;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    let ins_num = app.current_instrument_number();
    let layers_used = eng
        .module
        .instruments
        .get((ins_num - 1) as usize)
        .map(|i| i.samples.len())
        .unwrap_or(0);
    modal_frame(
        f,
        spots,
        x,
        y,
        w,
        h,
        &format!("STARTER KIT - ADD LAYER TO I{:02X}", ins_num),
    );
    let ix = x + 10;
    let iw = w - 20;
    f.text_lim(
        ix,
        y + 22,
        &format!(
            "Choose a built-in sound to add as layer ({} / 16 used):",
            layers_used
        ),
        LGRAY,
        50,
    );
    let row_h = 13;
    let list_y = y + 34;
    for (i, ins) in kit.iter().enumerate() {
        let ry = list_y + i as i32 * row_h;
        let selected = i == state.selected;
        f.fill(
            ix,
            ry,
            iw,
            row_h - 1,
            if selected { CURSOR_BG } else { PANEL_BG },
        );
        f.rect(
            ix,
            ry,
            iw,
            row_h - 1,
            if selected { YELLOW } else { PANEL_LINE_DIM },
        );
        f.text(
            ix + 4,
            ry + 2,
            &format!("{:02} {}", i + 1, ins.name),
            if selected { YELLOW } else { LGRAY },
        );
        spot(spots, ix, ry, iw, row_h - 1, Action::StarterLayerAdd(i));
    }
    let by = y + h - 32;
    f.button(ix, by, 132, 18, "ADD LAYER [Enter]", WHITE, 0x000066, true);
    spot(
        spots,
        ix,
        by,
        132,
        18,
        Action::StarterLayerAdd(state.selected),
    );
    let close_x = x + w - 102;
    f.button(close_x, by, 92, 18, "CLOSE [Esc]", WHITE, 0x000066, false);
    spot(spots, close_x, by, 92, 18, Action::StarterLayerCancel);
    f.text(
        ix,
        y + h - 12,
        "Up/Down choose   Enter/click adds one audio layer   Esc cancel",
        0x88AACC,
    );
}

pub(super) fn draw_add_instrument_modal(f: &mut Frame, spots: &mut Vec<Hotspot>) {
    let w = 540;
    let h = 228;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, "ADD INSTRUMENT");
    let inner_x = x + 14;
    let inner_w = w - 28;
    f.text(
        inner_x,
        y + 24,
        "Choose how to create or fill an instrument slot:",
        LGRAY,
    );
    let mut by = y + 38;
    f.button(
        inner_x,
        by,
        inner_w,
        18,
        "NEW INSTRUMENT IN SOUND LAB...   (L)",
        YELLOW,
        0x000066,
        true,
    );
    spot(
        spots,
        inner_x,
        by,
        inner_w,
        18,
        Action::InstrumentAddSoundLab,
    );
    by += 22;
    f.button(
        inner_x,
        by,
        inner_w,
        18,
        "NEW BLANK INSTRUMENT   (N)",
        LGRAY,
        0x000066,
        false,
    );
    spot(spots, inner_x, by, inner_w, 18, Action::InstrumentAddNew);
    by += 22;
    f.button(
        inner_x,
        by,
        inner_w,
        18,
        "IMPORT AUDIO AS NEW INSTRUMENT...   (W)",
        LGRAY,
        0x000066,
        false,
    );
    spot(spots, inner_x, by, inner_w, 18, Action::InstrumentAddWav);
    by += 22;
    f.button(
        inner_x,
        by,
        inner_w,
        18,
        "STARTER KIT - 28 INSTRUMENTS   (S)",
        LGRAY,
        0x000066,
        false,
    );
    spot(
        spots,
        inner_x,
        by,
        inner_w,
        18,
        Action::InstrumentAddStarter,
    );
    by += 24;
    f.text(
        inner_x,
        by,
        "DEFAULT DRUM KITS - 10 INSTRUMENTS EACH",
        LBLUE,
    );
    by += 11;
    let kits = crate::drumsynth::KITS;
    let kit_w = (inner_w - (kits.len() as i32 - 1) * 6) / kits.len() as i32;
    for (i, kit) in kits.iter().enumerate() {
        let kx = inner_x + i as i32 * (kit_w + 6);
        f.button(kx, by, kit_w, 20, kit.name, LGRAY, 0x000066, false);
        spot(spots, kx, by, kit_w, 20, Action::InstrumentAddKit(i));
    }
    by += 26;
    f.text(
        inner_x,
        by,
        "Drum kits fill free slots + a sidebar group; map them in GRID.",
        DGRAY,
    );
    f.text(
        inner_x,
        y + h - 22,
        "L Sound Lab  N blank  W audio  S starter  1-5 kit  Esc cancel",
        0x6688AA,
    );
    f.button(
        x + w - 92,
        y + h - 28,
        80,
        16,
        "CANCEL",
        WHITE,
        0x000066,
        false,
    );
    spot(
        spots,
        x + w - 92,
        y + h - 28,
        80,
        16,
        Action::InstrumentAddCancel,
    );
}

pub(super) fn draw_lane_picker_modal(
    f: &mut Frame,
    eng: &Engine,
    state: &LanePickerState,
    spots: &mut Vec<Hotspot>,
) {
    let module = &eng.module;
    let w = 480;
    let h = 300;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    let title = format!(
        "LANE SOURCE   SLOT {:02X}   CH {:02X}",
        state.slot,
        state.ch + 1
    );
    modal_frame(f, spots, x, y, w, h, &title);
    let primary = module.pattern_for_order(state.slot);
    let cur_lane = module.lane_ref(state.slot, state.ch);
    let cur_txt = match cur_lane {
        LaneRef::Primary => format!("PRIMARY (P{:02X})", primary),
        LaneRef::Off => "OFF".to_string(),
        LaneRef::Pattern(p) => format!("P{:02X}", p),
    };
    f.text_lim(
        x + 10,
        y + 22,
        &format!("Current: {}   -   pick a source", cur_txt),
        LGRAY,
        56,
    );
    let total = 2 + module.patterns.len();
    let visible = LANE_PICKER_VISIBLE;
    let scroll = visible_scroll_offset(state.scroll, state.selected, total, visible);
    let lx = x + 10;
    let ly = y + 36;
    let lw = w - 20;
    f.fill(lx, ly, lw, visible as i32 * LANE_PICKER_ROW_H, 0x000008);
    f.rect(
        lx,
        ly,
        lw,
        visible as i32 * LANE_PICKER_ROW_H,
        PANEL_LINE_DIM,
    );
    for i in 0..visible {
        let idx = scroll + i;
        if idx >= total {
            break;
        }
        let ry = ly + 1 + i as i32 * LANE_PICKER_ROW_H;
        let selected = idx == state.selected;
        let bg = if selected { CURSOR_BG } else { 0x000008 };
        f.fill(lx + 1, ry, lw - 14, LANE_PICKER_ROW_H - 1, bg);
        let (text, col) = match idx {
            0 => (
                format!("PRIMARY   use this slot's main pattern (P{:02X})", primary),
                if selected { YELLOW } else { LCYAN },
            ),
            1 => (
                "OFF       silence this channel in this slot".to_string(),
                if selected { YELLOW } else { LRED },
            ),
            n => {
                let pidx = n - 2;
                let (rows, events) = module
                    .pattern_at(pidx)
                    .map(|p| (p.rows, p.cells.iter().filter(|c| !c.is_empty()).count()))
                    .unwrap_or((0, 0));
                (
                    format!("P{:02X}       {:3} rows   {:4} events", pidx, rows, events),
                    if selected {
                        YELLOW
                    } else {
                        pattern_color(pidx)
                    },
                )
            }
        };
        f.text_lim(lx + 5, ry + 4, &text, col, 54);
        spot(
            spots,
            lx,
            ry,
            lw - 12,
            LANE_PICKER_ROW_H,
            Action::LanePickChoose(idx),
        );
    }
    f.scrollbar_v(
        LANE_PICKER_SCROLL_X,
        LANE_PICKER_SCROLL_Y,
        LANE_PICKER_SCROLL_W,
        LANE_PICKER_SCROLL_H,
        total,
        visible,
        scroll,
    );
    f.text(
        x + 10,
        y + h - 22,
        "Enter choose   Up/Down move   Esc cancel",
        0x6688AA,
    );
    f.button(
        x + w - 92,
        y + h - 28,
        80,
        16,
        "CANCEL",
        WHITE,
        0x000066,
        false,
    );
    spot(
        spots,
        x + w - 92,
        y + h - 28,
        80,
        16,
        Action::LanePickCancel,
    );
}

pub(super) fn draw_wav_export_modal(f: &mut Frame, app: &App, spots: &mut Vec<Hotspot>) {
    let w = 580;
    let h = 156;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, "EXPORTING WAV");
    let Some(job) = app.wav_export.as_ref() else {
        return;
    };
    let snap = job.snapshot();
    let fname = snap
        .path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| snap.path.display().to_string());
    f.text(x + 12, y + 22, "File", DGRAY);
    f.text_lim(x + 52, y + 22, &fname, LCYAN, ((w - 64) / 8) as usize);

    let status = if snap.cancelling {
        "Cancelling..."
    } else if snap.extended {
        "Rendering extended/looped song..."
    } else {
        "Rendering offline mixdown at 44.1 kHz..."
    };
    f.text(
        x + 12,
        y + 36,
        status,
        if snap.cancelling { YELLOW } else { LGRAY },
    );

    // Segmented retro progress bar.
    let bx = x + 12;
    let by = y + 52;
    let bw = w - 24;
    let bh = 18;
    f.fill(bx, by, bw, bh, 0x000810);
    f.rect(bx, by, bw, bh, LBLUE);
    let segments = 36usize;
    let inner_w = (bw - 4).max(1);
    let progress = snap.progress.clamp(0.0, 1.0);
    let filled = (progress * segments as f32).round() as usize;
    for i in 0..segments {
        let sx0 = bx + 2 + (i as i32 * inner_w) / segments as i32;
        let sx1 = bx + 2 + ((i as i32 + 1) * inner_w) / segments as i32;
        let sw = (sx1 - sx0 - 1).max(1);
        let col = if i < filled {
            if snap.cancelling {
                YELLOW
            } else if i * 5 >= segments * 4 {
                LGREEN
            } else {
                LCYAN
            }
        } else {
            0x0A1624
        };
        f.fill(sx0, by + 2, sw, bh - 4, col);
    }

    let pct = (progress * 100.0).round() as i32;
    let detail = if snap.extended {
        format!(
            "{:3}%   {:.1} s rendered - extended render (cap {:.0} s)",
            pct,
            snap.done_seconds,
            wavexport_max_seconds()
        )
    } else {
        format!(
            "{:3}%   {:.1} s / ~{:.1} s estimated",
            pct,
            snap.done_seconds,
            snap.est_seconds.max(0.05)
        )
    };
    f.text_lim(x + 12, y + 76, &detail, LCYAN, ((w - 24) / 8) as usize);
    f.text_lim(
        x + 12,
        y + 91,
        "Background render: the interface stays responsive while rendering.",
        0x6688AA,
        ((w - 24) / 8) as usize,
    );
    f.text_lim(
        x + 12,
        y + 103,
        "Cancel is safe: an existing output file is left untouched.",
        0x6688AA,
        ((w - 24) / 8) as usize,
    );

    let bw2 = 128;
    let bx2 = x + w - bw2 - 12;
    let by2 = y + h - 30;
    let label = if snap.cancelling {
        "CANCELLING..."
    } else {
        "CANCEL EXPORT"
    };
    f.button(bx2, by2, bw2, 18, label, WHITE, 0x000066, snap.cancelling);
    spot(spots, bx2, by2, bw2, 18, Action::WavExportCancel);
}

pub(super) fn wavexport_max_seconds() -> f64 {
    crate::wavexport::EXPORT_MAX_SECONDS
}

pub(super) fn draw_pattern_tools_modal(
    f: &mut Frame,
    app: &App,
    state: &pattern_tools::PatternToolsState,
    spots: &mut Vec<Hotspot>,
) {
    let w = 620;
    let h = 340;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    let title = match app.pattern_sel {
        Some(sel) => {
            let (r0, r1, c0, c1) = sel.bounds();
            format!(
                "PATTERN TOOLS   SELECTION {} ROWS x {} CH",
                r1 - r0 + 1,
                c1 - c0 + 1
            )
        }
        None => "PATTERN TOOLS   NO SELECTION".into(),
    };
    modal_frame(f, spots, x, y, w, h, &title);

    // Tool list.
    let tools = pattern_tools::TOOLS;
    let lx = x + 10;
    let ly = y + 24;
    let lw = 200;
    let row_h = 24;
    f.fill(lx, ly, lw, tools.len() as i32 * row_h, 0x000008);
    f.rect(lx, ly, lw, tools.len() as i32 * row_h, PANEL_LINE);
    for (idx, def) in tools.iter().enumerate() {
        let ry = ly + idx as i32 * row_h;
        let selected = idx == state.tool_index;
        f.fill(
            lx + 1,
            ry,
            lw - 2,
            row_h - 1,
            if selected {
                CURSOR_BG
            } else if idx % 2 == 0 {
                0x000C1C
            } else {
                PANEL_BG
            },
        );
        f.rect(
            lx + 1,
            ry,
            lw - 2,
            row_h - 1,
            if selected { YELLOW } else { PANEL_LINE_DIM },
        );
        f.text(
            lx + 8,
            ry + 8,
            &format!("{} {}", idx + 1, def.name),
            if selected { YELLOW } else { WHITE },
        );
        spot(
            spots,
            lx + 1,
            ry,
            lw - 2,
            row_h - 1,
            Action::PatternToolSelect(idx),
        );
    }

    // Detail panel.
    let rx = x + 220;
    let ry = y + 24;
    let rw = w - 230;
    let rh = 250;
    f.fill(rx, ry, rw, rh, PANEL_BG);
    f.rect(rx, ry, rw, rh, PANEL_LINE);
    let def = state.tool();
    f.text(rx + 10, ry + 8, def.name, YELLOW);
    for (i, line) in wrap_text(def.desc, 44).iter().take(3).enumerate() {
        f.text(rx + 10, ry + 22 + i as i32 * 10, line, LGRAY);
    }
    let sel_line = match app.pattern_sel {
        Some(sel) => {
            let (r0, r1, c0, c1) = sel.bounds();
            format!(
                "Selection rows {:02X}-{:02X}, ch {:02X}-{:02X}",
                r0,
                r1,
                c0 + 1,
                c1 + 1
            )
        }
        None => "No block selection - Esc, then Shift+Arrows".into(),
    };
    f.text_lim(
        rx + 10,
        ry + 58,
        &sel_line,
        if app.pattern_sel.is_some() {
            LCYAN
        } else {
            LRED
        },
        44,
    );

    let mut cy = ry + 80;
    if def.controls.is_empty() {
        f.text(
            rx + 10,
            cy,
            "No parameters - Enter applies to the selection.",
            0x6688AA,
        );
    }
    for (ci, ctrl) in def.controls.iter().enumerate() {
        let active = ci == state.active_control;
        let prefix = if active { "> " } else { "  " };
        f.text_lim(
            rx + 10,
            cy,
            &format!("{}{}", prefix, ctrl.label),
            if active { YELLOW } else { LBLUE },
            20,
        );
        let val_txt =
            pattern_tools::PatternToolsState::format_param(ctrl.param, state.get_param(ctrl.param));
        let minus_x = rx + rw - 130;
        let val_x = rx + rw - 114;
        let plus_x = rx + rw - 52;
        f.button(minus_x, cy - 3, 14, 14, "-", WHITE, 0x000066, false);
        spot(
            spots,
            minus_x,
            cy - 3,
            14,
            14,
            Action::PatternToolStep(ctrl.param.index(), -1),
        );
        f.fill(val_x, cy - 3, 56, 14, BLACK);
        f.rect(
            val_x,
            cy - 3,
            56,
            14,
            if active { YELLOW } else { PANEL_LINE_DIM },
        );
        let vx = val_x + (56 - val_txt.chars().count() as i32 * 8) / 2;
        f.text(vx, cy, &val_txt, if active { YELLOW } else { WHITE });
        f.button(plus_x, cy - 3, 14, 14, "+", WHITE, 0x000066, false);
        spot(
            spots,
            plus_x,
            cy - 3,
            14,
            14,
            Action::PatternToolStep(ctrl.param.index(), 1),
        );
        cy += 22;
    }
    if !state.message.is_empty() {
        f.text_lim(rx + 10, ry + rh - 34, &state.message, LRED, 44);
    }
    f.text_lim(
        rx + 10,
        ry + rh - 18,
        "All pattern tools need a block selection.",
        0x557799,
        44,
    );

    // Footer.
    let by = y + h - 32;
    f.button(x + 12, by, 140, 18, "APPLY [Enter]", WHITE, 0x000066, true);
    spot(spots, x + 12, by, 140, 18, Action::PatternToolApply);
    f.button(
        x + w - 112,
        by,
        100,
        18,
        "CLOSE [Esc]",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, x + w - 112, by, 100, 18, Action::PatternToolCancel);
    f.text(
        x + 12,
        y + h - 12,
        "Up/Down tool  Tab control  Left/Right adjust  Enter apply  Esc close",
        0x88AACC,
    );
}
