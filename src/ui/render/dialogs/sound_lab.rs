//! Sound Lab modal renderer.

use super::*;

pub(in crate::ui::render) fn draw_sound_lab_modal(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    state: &crate::ui::sound_lab::SoundLabState,
    spots: &mut Vec<Hotspot>,
) {
    use crate::synth::{self, SoundModel};
    use crate::ui::sound_lab::{browser_entries, SoundLabTarget};

    let w = 760;
    let h = 460;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    let ins_num = app.current_instrument_number();
    let target = state.target;
    let audio = target.is_audio();
    let ins = eng.module.instruments.get((ins_num - 1) as usize);
    let ins_name = ins
        .map(|i| i.name.as_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("unnamed");
    let title = match target {
        SoundLabTarget::New {
            instrument: Some(i),
        } => format!("SOUND LAB   NEW INSTRUMENT -> I{:02X}", i + 1),
        SoundLabTarget::New { instrument: None } => {
            "SOUND LAB   NEW INSTRUMENT (no free slot)".to_string()
        }
        SoundLabTarget::NewSample { instrument } => {
            format!("SOUND LAB   ADD LAYER -> I{:02X}", instrument + 1)
        }
        SoundLabTarget::EditSample { instrument, sample } => {
            format!(
                "SOUND LAB   EDIT I{:02X} / S{:02X}",
                instrument + 1,
                sample + 1
            )
        }
        SoundLabTarget::EditSid { instrument } => {
            format!("SOUND LAB   EDIT I{:02X} / SID", instrument + 1)
        }
        SoundLabTarget::Audio { instrument, sample } => {
            format!(
                "SOUND LAB   AUDIO SAMPLE I{:02X} / S{:02X}",
                instrument + 1,
                sample + 1
            )
        }
    };
    modal_frame(f, spots, x, y, w, h, &title);

    // Left browser / context panel: same top/bottom as the right panel.
    let lx = x + 10;
    let ly = y + 24;
    let lw = 190;
    let rh = 380;
    let row_h = crate::ui::layout::SOUND_LAB_PRESET_ROW_H;
    let visible_rows =
        crate::ui::layout::SOUND_LAB_PRESET_VISIBLE.min(rh as usize / row_h as usize);
    f.fill(lx, ly, lw, rh, 0x000008);
    f.rect(lx, ly, lw, rh, PANEL_LINE);
    if audio {
        f.text(lx + 8, ly + 10, "AUDIO SAMPLE", LBLUE);
        let lines = [
            ("Imported / recorded", LGRAY),
            ("PCM without Sound Lab", LGRAY),
            ("generator recipe.", LGRAY),
            ("", DGRAY),
            ("Edit waveform/loop in", DGRAY),
            ("Sample editor, or", DGRAY),
            ("start a new sound.", DGRAY),
        ];
        for (i, (line, col)) in lines.iter().enumerate() {
            if !line.is_empty() {
                f.text_lim(lx + 8, ly + 26 + i as i32 * 12, line, *col, 21);
            }
        }
    } else {
        // Only presets for the active engine tab are shown; switching tabs
        // swaps the bank and resets the scroll position.
        let entries = browser_entries(state.model_tab);
        let count = entries.len();
        let max_scroll = count.saturating_sub(visible_rows);
        let scroll = state.scroll.min(max_scroll);
        let row_w = lw - 14;
        let model_col = match state.model_tab {
            SoundModel::Synth => LCYAN,
            SoundModel::Drum => YELLOW,
            SoundModel::Fx => LMAGENTA,
            SoundModel::Sid => LGREEN,
        };
        for row in 0..visible_rows {
            let i = scroll + row;
            if i >= count {
                break;
            }
            let pi = entries[i];
            let info = synth::preset_info(pi);
            let selected = state.custom_name().is_none() && pi == state.preset_index;
            let ry = ly + 1 + row as i32 * row_h;
            f.fill(
                lx + 1,
                ry,
                row_w,
                row_h - 1,
                if selected {
                    CURSOR_BG
                } else if i % 2 == 0 {
                    0x000C1C
                } else {
                    PANEL_BG
                },
            );
            f.rect(
                lx + 1,
                ry,
                row_w,
                row_h - 1,
                if selected { YELLOW } else { PANEL_LINE_DIM },
            );
            f.text(
                lx + 6,
                ry + 5,
                &format!("{:02} {}", i + 1, info.name),
                if selected { YELLOW } else { model_col },
            );
            spot(
                spots,
                lx + 1,
                ry,
                row_w,
                row_h - 1,
                Action::SoundLabSelectPreset(pi),
            );
        }
        f.scrollbar_v(
            crate::ui::layout::SOUND_LAB_SCROLL_X,
            crate::ui::layout::SOUND_LAB_SCROLL_Y,
            crate::ui::layout::SOUND_LAB_SCROLL_W,
            crate::ui::layout::SOUND_LAB_SCROLL_H,
            count,
            visible_rows,
            scroll,
        );
    }

    // Right panel.
    let rx = x + 210;
    let ry = y + 24;
    let rw = w - 220;
    f.fill(rx, ry, rw, rh, PANEL_BG);
    f.rect(rx, ry, rw, rh, PANEL_LINE);

    if audio {
        let preview = state.preview_sample();
        let wx = rx + 10;
        let wy = ry + 12;
        let ww = rw - 20;
        let wh = 86;
        f.fill(wx, wy, ww, wh, SCOPE_BG);
        f.rect(wx, wy, ww, wh, PANEL_LINE);
        draw_waveform_view(
            f,
            wx + 1,
            wy + 1,
            ww - 2,
            wh - 2,
            &preview.data,
            None,
            LCYAN,
            true,
        );
        f.text(
            wx + 5,
            wy + 4,
            &format!("{} FR  AUDIO SAMPLE", preview.data.len()),
            0x6688AA,
        );
        f.text_lim(
            rx + 10,
            ry + 108,
            &format!(
                "I{:02X}/S{:02X} \"{}\" is imported/recorded PCM",
                ins_num,
                app.selected_sample + 1,
                state.preset_name()
            ),
            LGRAY,
            64,
        );
        f.text_lim(
            rx + 10,
            ry + 122,
            "No Sound Lab generator recipe is stored for this sample.",
            DGRAY,
            64,
        );
        f.text_lim(
            rx + 10,
            ry + 136,
            "SAMPLE EDITOR: waveform / loop / volume edits.",
            DGRAY,
            64,
        );
        f.text_lim(
            rx + 10,
            ry + 150,
            "NEW INSTRUMENT: start a Synth, Drum, FX or SID sound.",
            DGRAY,
            64,
        );
        f.text_lim(
            rx + 10,
            ry + 164,
            "ADD SAMPLE: append a generated layer to this instrument.",
            DGRAY,
            64,
        );
        if !state.message.is_empty() {
            f.text_lim(rx + 10, ry + rh - 14, &state.message, LRED, 64);
        }
    } else {
        // Engine tabs + INIT/RESEED.
        let models = [
            SoundModel::Synth,
            SoundModel::Drum,
            SoundModel::Fx,
            SoundModel::Sid,
        ];
        for (i, model) in models.iter().enumerate() {
            let bx = rx + 6 + i as i32 * 60;
            f.button(
                bx,
                ry + 4,
                56,
                14,
                model.tab_label(),
                WHITE,
                0x000066,
                state.model_tab == *model,
            );
            spot(
                spots,
                bx,
                ry + 4,
                56,
                14,
                Action::SoundLabSelectModel(model.as_u8() as usize),
            );
        }
        let can_switch = state.can_switch_model();
        let init_col = if can_switch { LGRAY } else { DGRAY };
        f.button(
            rx + 262,
            ry + 4,
            70,
            14,
            "INIT [I]",
            init_col,
            0x000066,
            false,
        );
        spot(spots, rx + 262, ry + 4, 70, 14, Action::SoundLabInit);
        if state.model() != SoundModel::Sid {
            f.button(
                rx + 338,
                ry + 4,
                86,
                14,
                "RESEED [R]",
                LGRAY,
                0x000066,
                false,
            );
            spot(spots, rx + 338, ry + 4, 86, 14, Action::SoundLabReseed);
        }

        let context_line = match target {
            SoundLabTarget::New { instrument } => match instrument {
                Some(i) => format!("NEW INSTRUMENT -> I{:02X}", i + 1),
                None => "NEW INSTRUMENT -> NO FREE SLOT".to_string(),
            },
            SoundLabTarget::NewSample { instrument } => {
                format!(
                    "ADD LAYER -> I{:02X} ({} layers used)",
                    instrument + 1,
                    eng.module
                        .instruments
                        .get(instrument)
                        .map(|i| i.samples.len())
                        .unwrap_or(0)
                )
            }
            SoundLabTarget::EditSample { instrument, sample } => {
                let smp_name = eng
                    .module
                    .instruments
                    .get(instrument)
                    .and_then(|i| i.samples.get(sample))
                    .map(|s| s.name.as_str())
                    .filter(|n| !n.is_empty())
                    .unwrap_or("unnamed");
                format!(
                    "EDIT I{:02X} / S{:02X} \"{}\" [recipe]",
                    instrument + 1,
                    sample + 1,
                    smp_name
                )
            }
            SoundLabTarget::EditSid { instrument } => {
                let name = eng
                    .module
                    .instruments
                    .get(instrument)
                    .map(|i| i.name.as_str())
                    .filter(|n| !n.is_empty())
                    .unwrap_or("unnamed");
                format!(
                    "EDIT I{:02X} \"{}\" [CHIPTUNE/SID{}]",
                    instrument + 1,
                    name,
                    if state.params.sid.legato {
                        " legato"
                    } else {
                        ""
                    }
                )
            }
            SoundLabTarget::Audio { .. } => String::new(),
        };
        f.text_lim(rx + 10, ry + 22, &context_line, LBLUE, 64);
        let model_col = match state.model() {
            SoundModel::Synth => LCYAN,
            SoundModel::Drum => YELLOW,
            SoundModel::Fx => LMAGENTA,
            SoundModel::Sid => LGREEN,
        };
        let draft_kind = if state.custom_name().is_some() {
            if target.is_edit() {
                "CURRENT"
            } else {
                "INIT"
            }
        } else {
            "PRESET"
        };
        f.text_lim(
            rx + 10,
            ry + 32,
            &format!(
                "{}: {}  [{}]",
                draft_kind,
                state.preset_name(),
                state.model().label()
            ),
            model_col,
            64,
        );

        // Waveform preview.
        let preview = state.preview_sample();
        let wx = rx + 10;
        let wy = ry + 44;
        let ww = rw - 20;
        let wh = 46;
        f.fill(wx, wy, ww, wh, SCOPE_BG);
        f.rect(wx, wy, ww, wh, PANEL_LINE);
        draw_waveform_view(
            f,
            wx + 1,
            wy + 1,
            ww - 2,
            wh - 2,
            &preview.data,
            None,
            model_col,
            true,
        );
        let loop_txt = if state.model() == SoundModel::Sid {
            "SID LIVE"
        } else if preview.loop_type == LoopType::None {
            "ONE-SHOT"
        } else {
            "LOOP"
        };
        f.text(
            wx + 5,
            wy + 4,
            &format!("{} FR  {}", preview.data.len(), loop_txt),
            0x6688AA,
        );

        // Grouped parameter controls (compact rows keep all 17 SID controls
        // inside the panel height).
        let controls = state.controls();
        let mut cy = ry + 96;
        let mut last_group = "";
        for (ci, ctrl) in controls.iter().enumerate() {
            let group = synth::control_group(ctrl.param);
            if group != last_group {
                f.text(rx + 8, cy, group, 0x6688AA);
                cy += 8;
                last_group = group;
            }
            let active = ci == state.active_control;
            let prefix = if active { "> " } else { "  " };
            f.text_lim(
                rx + 10,
                cy + 2,
                &format!("{}{}", prefix, ctrl.label),
                if active { YELLOW } else { LBLUE },
                24,
            );
            let val_txt = synth::format_param(ctrl.param, state.params.get_param(ctrl.param));
            let plus_x = rx + rw - 26;
            let val_x = plus_x - 2 - 92;
            let minus_x = val_x - 2 - 14;
            f.button(minus_x, cy, 12, 12, "-", WHITE, 0x000066, false);
            spot(
                spots,
                minus_x,
                cy,
                12,
                12,
                Action::SoundLabStep(ctrl.param.index(), -1),
            );
            f.fill(val_x, cy, 92, 12, BLACK);
            f.rect(
                val_x,
                cy,
                92,
                12,
                if active { YELLOW } else { PANEL_LINE_DIM },
            );
            let vw = val_txt.chars().count() as i32 * 8;
            f.text(
                val_x + ((92 - vw) / 2).max(2),
                cy + 2,
                &val_txt,
                if active { YELLOW } else { WHITE },
            );
            f.button(plus_x, cy, 12, 12, "+", WHITE, 0x000066, false);
            spot(
                spots,
                plus_x,
                cy,
                12,
                12,
                Action::SoundLabStep(ctrl.param.index(), 1),
            );
            cy += 13;
        }
        if !state.message.is_empty() {
            f.text_lim(rx + 10, ry + rh - 14, &state.message, LRED, 64);
        }
        let _ = ins_name;
    }

    // Footer buttons: explicit context-dependent actions. Widths include
    // padding so labels are never clipped by Frame::button.
    let by = y + h - 32;
    let bx = x + 146;
    f.button(
        x + 10,
        by,
        128,
        18,
        "PREVIEW [Space]",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, x + 10, by, 128, 18, Action::SoundLabPreview);
    match target {
        SoundLabTarget::New { instrument } => {
            let label = match instrument {
                Some(i) => format!("CREATE INSTRUMENT I{:02X} [Enter]", i + 1),
                None => "CREATE INSTRUMENT [Enter]".to_string(),
            };
            let bw = label.chars().count() as i32 * 8 + 12;
            f.button(bx, by, bw, 18, &label, WHITE, 0x000066, true);
            spot(spots, bx, by, bw, 18, Action::SoundLabApply);
        }
        SoundLabTarget::NewSample { instrument } => {
            let label = format!("ADD LAYER TO I{:02X} [Enter]", instrument + 1);
            let bw = label.chars().count() as i32 * 8 + 12;
            f.button(bx, by, bw, 18, &label, WHITE, 0x000066, true);
            spot(spots, bx, by, bw, 18, Action::SoundLabApply);
        }
        SoundLabTarget::EditSample { .. } => {
            f.button(bx, by, 116, 18, "APPLY [Enter]", WHITE, 0x000066, true);
            spot(spots, bx, by, 116, 18, Action::SoundLabApply);
            f.button(
                bx + 124,
                by,
                172,
                18,
                "SAVE NEW [Shift+Ent]",
                WHITE,
                0x000066,
                false,
            );
            spot(spots, bx + 124, by, 172, 18, Action::SoundLabSaveAsNew);
            f.button(
                bx + 304,
                by,
                172,
                18,
                "ADD LAYER [Ctrl+Ent]",
                WHITE,
                0x000066,
                false,
            );
            spot(spots, bx + 304, by, 172, 18, Action::SoundLabAddLayer);
        }
        SoundLabTarget::EditSid { .. } => {
            f.button(bx, by, 116, 18, "APPLY [Enter]", WHITE, 0x000066, true);
            spot(spots, bx, by, 116, 18, Action::SoundLabApply);
            f.button(
                bx + 124,
                by,
                172,
                18,
                "SAVE NEW [Shift+Ent]",
                WHITE,
                0x000066,
                false,
            );
            spot(spots, bx + 124, by, 172, 18, Action::SoundLabSaveAsNew);
        }
        SoundLabTarget::Audio { .. } => {
            f.button(
                bx,
                by,
                180,
                18,
                "SAMPLE EDITOR [Enter]",
                WHITE,
                0x000066,
                true,
            );
            spot(spots, bx, by, 180, 18, Action::SoundLabOpenSampleEditor);
            f.button(
                bx + 188,
                by,
                156,
                18,
                "NEW INSTRUMENT [N]",
                WHITE,
                0x000066,
                false,
            );
            spot(spots, bx + 188, by, 156, 18, Action::SoundLabResetToNew);
            f.button(
                bx + 352,
                by,
                124,
                18,
                "ADD SAMPLE [A]",
                WHITE,
                0x000066,
                false,
            );
            spot(spots, bx + 352, by, 124, 18, Action::SoundLabStartAddSample);
        }
    }
    let close_x = x + w - 122;
    f.button(close_x, by, 112, 18, "CLOSE [Esc]", WHITE, 0x000066, false);
    spot(spots, close_x, by, 112, 18, Action::SoundLabCancel);
    let hint = if audio {
        "Enter=Sample editor  N=New instrument  A=Add generated layer  Space=preview  Esc=close"
    } else {
        match target {
            SoundLabTarget::EditSample { .. } => {
                "Up/Dn preset  Tab  L/R adjust  Enter=apply  Shift+Enter=new  Ctrl+Enter=layer  Space=preview"
            }
            SoundLabTarget::EditSid { .. } => {
                "Up/Dn preset  Tab  L/R adjust  Enter=apply  Shift+Enter=new  I=init  Space=preview  R=reseed"
            }
            _ => {
                "Up/Dn preset  Tab  L/R adj  Enter=create  Shift+Enter=new  I=init  R=reseed  Space=preview"
            }
        }
    };
    f.text_lim(x + 12, y + h - 12, hint, 0x88AACC, 92);
}

