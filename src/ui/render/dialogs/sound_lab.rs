//! Sound Lab modal renderer.

use super::*;

pub(in crate::ui::render) fn draw_sound_lab_modal(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    state: &crate::ui::sound_lab::SoundLabState,
    spots: &mut Vec<Hotspot>,
) {
    use crate::synth::SoundModel;
    use crate::ui::sound_lab::SoundLabTarget;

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
        // swaps the bank and resets the scroll position. Custom presets follow
        // the built-in bank for each model.
        let entries = state.browser_entries();
        let count = entries.len();
        let max_scroll = count.saturating_sub(visible_rows);
        let scroll = state.scroll.min(max_scroll);
        let row_w = lw - 14;
        let model_col = match state.model_tab {
            SoundModel::Synth => LCYAN,
            SoundModel::Drum => YELLOW,
            SoundModel::Fx => LMAGENTA,
            SoundModel::Sid => LGREEN,
            SoundModel::Acid => 0xFF8833,
        };
        for row in 0..visible_rows {
            let i = scroll + row;
            if i >= count {
                break;
            }
            let pi = entries[i];
            let custom = state.is_custom_preset(pi);
            let name = state.preset_label(pi);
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
            f.text_lim(
                lx + 6,
                ry + 5,
                &format!(
                    "{:02}{} {}",
                    i + 1,
                    if custom { "*" } else { " " },
                    take_chars(&name, 17)
                ),
                if selected {
                    YELLOW
                } else if custom {
                    LGREEN
                } else {
                    model_col
                },
                20,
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
        let wy = ry + 14;
        let ww = rw - 20;
        let wh = 84;
        f.text(
            wx,
            ry + 3,
            &format!(
                "{} FR  AUDIO SAMPLE{}",
                preview.frames(),
                if preview.is_stereo() { " (STEREO)" } else { "" }
            ),
            0x6688AA,
        );
        f.fill(wx, wy, ww, wh, SCOPE_BG);
        f.rect(wx, wy, ww, wh, PANEL_LINE);
        draw_waveform_pcm(
            f,
            wx + 1,
            wy + 1,
            ww - 2,
            wh - 2,
            &preview.data,
            None,
            None,
            LCYAN,
            true,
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
            "NEW INSTRUMENT: Synth, Drum, FX, SID or Loom3.",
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
            SoundModel::Acid,
        ];
        for (i, model) in models.iter().enumerate() {
            let bx = rx + 6 + i as i32 * 50;
            f.button(
                bx,
                ry + 4,
                48,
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
                48,
                14,
                Action::SoundLabSelectModel(model.as_u8() as usize),
            );
        }
        // Save the current draft as a reusable user preset (inline name prompt).
        let save_preset_x = rx + 262;
        let save_preset_active = state.preset_save_prompt.is_some();
        f.button(
            save_preset_x,
            ry + 4,
            100,
            14,
            "SAVE PRESET",
            if save_preset_active { YELLOW } else { LCYAN },
            0x001830,
            save_preset_active,
        );
        spot(
            spots,
            save_preset_x,
            ry + 4,
            100,
            14,
            Action::SoundLabSavePreset,
        );
        let can_switch = state.can_switch_model();
        let init_col = if can_switch { LGRAY } else { DGRAY };
        let has_reseed = !matches!(state.model(), SoundModel::Sid | SoundModel::Acid);
        let init_x = if has_reseed {
            rx + rw - 6 - 86 - 4 - 70
        } else {
            rx + rw - 6 - 70
        };
        f.button(
            init_x,
            ry + 4,
            70,
            14,
            "INIT [I]",
            init_col,
            0x000066,
            false,
        );
        spot(spots, init_x, ry + 4, 70, 14, Action::SoundLabInit);
        if has_reseed {
            let reseed_x = rx + rw - 6 - 86;
            f.button(reseed_x, ry + 4, 86, 14, "RESEED", LGRAY, 0x000066, false);
            spot(spots, reseed_x, ry + 4, 86, 14, Action::SoundLabReseed);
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
            SoundModel::Acid => 0xFF8833,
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
        let preview = state.preview_sample();
        let loop_txt = if state.model() == SoundModel::Sid {
            "SID LIVE"
        } else if state.model() == SoundModel::Acid {
            "LOOM3 LIVE"
        } else if preview.loop_type == LoopType::None {
            "ONE-SHOT"
        } else {
            "LOOP"
        };
        let meta = format!("{} FR  {}", preview.frames(), loop_txt);
        let meta_w = meta.chars().count() as i32 * 8;
        let meta_x = rx + rw - 10 - meta_w;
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
            ((meta_x - (rx + 16)) / 8).max(16) as usize,
        );
        f.text(meta_x, ry + 32, &meta, 0x6688AA);

        // Waveform preview (kept clear of overlaid text).
        let wx = rx + 10;
        let wy = ry + 44;
        let ww = rw - 20;
        let wh = 46;
        f.fill(wx, wy, ww, wh, SCOPE_BG);
        f.rect(wx, wy, ww, wh, PANEL_LINE);
        draw_waveform_pcm(
            f,
            wx + 1,
            wy + 1,
            ww - 2,
            wh - 2,
            &preview.data,
            None,
            None,
            model_col,
            true,
        );

        // Every Sound Lab engine gets a dedicated retro faceplate with rotary
        // knobs and tailored toggle strips.
        draw_sound_lab_faceplate(f, state, rx, ry, rw, rh, model_col, spots);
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
        "Enter=Sample editor  N=New instrument  A=Add layer  Z-M/Q-U or Space=preview  Esc=close"
    } else {
        let reseed_ok = !matches!(state.model(), SoundModel::Sid | SoundModel::Acid);
        match (target, reseed_ok) {
            (SoundLabTarget::EditSample { .. }, _) => {
                "Up/Dn  Tab  L/R  Enter=apply  Shift+Enter=new  Ctrl+Enter=layer  Z-M/Q-U/Space=play"
            }
            (SoundLabTarget::EditSid { .. }, _) => {
                "Up/Dn  Tab  L/R  Enter=apply  Shift+Enter=new  I=init  Z-M/Q-U/Space=play"
            }
            (_, true) => {
                "Up/Dn  Tab  L/R  Enter=create  Shift+Enter=new  I=init  Shift+R=reseed  Z-M/Q-U/Space=play"
            }
            (_, false) => {
                "Up/Dn  Tab  L/R  Enter=create  Shift+Enter=new  I=init  Z-M/Q-U/Space=play"
            }
        }
    };
    f.text_lim(x + 12, y + h - 12, hint, 0x88AACC, 92);

    // Inline custom-preset naming prompt layered over the Sound Lab modal.
    if let Some(name) = &state.preset_save_prompt {
        let pw = 380;
        let ph = 104;
        let px = (SCREEN_W as i32 - pw) / 2;
        let py = (SCREEN_H as i32 - ph) / 2;
        f.fill(px + 3, py + 3, pw, ph, 0x000000);
        f.fill(px, py, pw, ph, 0x000020);
        f.rect(px, py, pw, ph, LCYAN);
        f.fill(px + 1, py + 1, pw - 2, 15, PANEL_HEAD);
        f.text(px + 8, py + 4, "SAVE CUSTOM PRESET", WHITE);
        f.text(px + 14, py + 26, "PRESET NAME", LBLUE);
        f.fill(px + 14, py + 38, pw - 28, 18, BLACK);
        f.rect(px + 14, py + 38, pw - 28, 18, YELLOW);
        f.text_lim(px + 18, py + 43, name, YELLOW, 22);
        if let Some(err) = &state.preset_save_error {
            f.text_lim(px + 14, py + 62, err, LRED, 43);
        } else {
            f.text_lim(
                px + 14,
                py + 62,
                &format!(
                    "Enter=save  Esc=cancel  (max {} chars, same name replaces)",
                    crate::preset_store::MAX_PRESET_NAME
                ),
                0x6688AA,
                43,
            );
        }
        let btn_y = py + 80;
        f.button(
            px + 14,
            btn_y,
            116,
            16,
            "SAVE [Enter]",
            WHITE,
            0x000066,
            true,
        );
        spot(
            spots,
            px + 14,
            btn_y,
            116,
            16,
            Action::SoundLabSavePresetConfirm,
        );
        f.button(
            px + 138,
            btn_y,
            116,
            16,
            "CANCEL [Esc]",
            LGRAY,
            0x000066,
            false,
        );
        spot(
            spots,
            px + 138,
            btn_y,
            116,
            16,
            Action::SoundLabSavePresetCancel,
        );
    }
}

/// Draw a dedicated retro hardware faceplate (top toggle/selector strip +
/// color-coded pixel-art rotary knob deck) for any Sound Lab engine.
fn draw_sound_lab_faceplate(
    f: &mut Frame,
    state: &crate::ui::sound_lab::SoundLabState,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    accent: u32,
    spots: &mut Vec<Hotspot>,
) {
    use crate::synth::{SoundModel, SoundParam};
    use crate::ui::sound_lab::sound_lab_knob_layout;

    let model = state.model();
    let controls = state.controls();
    let strip_y = ry + 96;
    f.fill(rx + 8, strip_y, rw - 16, 26, 0x000818);
    f.rect(rx + 8, strip_y, rw - 16, 26, PANEL_LINE_DIM);

    let deck_title = match model {
        SoundModel::Synth => {
            let wave_val = state.params.get_param(SoundParam::Waveform);
            let wave_active = state.active_control == 0;
            f.text(
                rx + 16,
                strip_y + 9,
                "WAVE",
                if wave_active { YELLOW } else { LBLUE },
            );
            for (idx, label) in ["SIN", "TRI", "SAW", "SQR", "PLS"].iter().enumerate() {
                let bx = rx + 56 + idx as i32 * 44;
                let is_on = wave_val == idx as i32;
                f.button(
                    bx,
                    strip_y + 5,
                    40,
                    16,
                    label,
                    if is_on { YELLOW } else { LGRAY },
                    0x000044,
                    is_on,
                );
                spot(
                    spots,
                    bx,
                    strip_y + 5,
                    40,
                    16,
                    Action::SoundLabStep(SoundParam::Waveform.index(), idx as i32 - wave_val),
                );
            }
            let looped = state.params.looped;
            let loop_x = rx + rw - 122;
            let loop_active = state.active_control == 1;
            f.text(
                loop_x,
                strip_y + 9,
                "LOOP",
                if loop_active { YELLOW } else { LBLUE },
            );
            f.button(
                loop_x + 40,
                strip_y + 5,
                64,
                16,
                if looped { "ON" } else { "OFF" },
                if looped { YELLOW } else { LGRAY },
                0x000044,
                looped,
            );
            spot(
                spots,
                loop_x + 40,
                strip_y + 5,
                64,
                16,
                Action::SoundLabStep(SoundParam::Loop.index(), if looped { -1 } else { 1 }),
            );
            if looped {
                "OSCILLATOR (LOOPED)"
            } else {
                "OSCILLATOR, PITCH & ENVELOPE"
            }
        }
        SoundModel::Drum => {
            f.text(rx + 16, strip_y + 9, "DRUM SYNTH", accent);
            draw_strip_stepper(
                f,
                spots,
                rx + rw - 186,
                strip_y,
                "SEED",
                SoundParam::Seed,
                state.params.get_param(SoundParam::Seed),
                state.active_control == 9,
            );
            "PITCH, BODY & NOISE"
        }
        SoundModel::Fx => {
            f.text(rx + 16, strip_y + 9, "FX GENERATOR", accent);
            draw_strip_stepper(
                f,
                spots,
                rx + rw - 186,
                strip_y,
                "SEED",
                SoundParam::Seed,
                state.params.get_param(SoundParam::Seed),
                state.active_control == 5,
            );
            "SWEEP, TONE & FILTER"
        }
        SoundModel::Sid => {
            // Compact SID selectors: WAVE, FILTER, CHIP, RING, SYNC.
            let wave_val = state.params.get_param(SoundParam::SidWaveform);
            draw_strip_cycler(
                f,
                spots,
                rx + 12,
                strip_y,
                "WV",
                &crate::sid::SID_WAVEFORMS[wave_val.clamp(0, 7) as usize][..3],
                SoundParam::SidWaveform,
                state.active_control == 0,
                62,
            );
            let filt_val = state.params.get_param(SoundParam::SidFilterMode);
            draw_strip_cycler(
                f,
                spots,
                rx + 104,
                strip_y,
                "FL",
                crate::sid::SID_FILTER_MODES[filt_val.clamp(0, 4) as usize],
                SoundParam::SidFilterMode,
                state.active_control == 8,
                72,
            );
            let chip_val = state.params.get_param(SoundParam::SidChip);
            let chip_short = match chip_val & 3 {
                0 => "6581P",
                1 => "8580P",
                2 => "6581N",
                _ => "8580N",
            };
            draw_strip_cycler(
                f,
                spots,
                rx + 206,
                strip_y,
                "CH",
                chip_short,
                SoundParam::SidChip,
                state.active_control == 16,
                76,
            );
            let ring_on = state.params.get_param(SoundParam::SidRingMod) != 0;
            f.button(
                rx + 318,
                strip_y + 5,
                64,
                16,
                "RING",
                if ring_on { YELLOW } else { LGRAY },
                0x000044,
                ring_on,
            );
            spot(
                spots,
                rx + 318,
                strip_y + 5,
                64,
                16,
                Action::SoundLabStep(SoundParam::SidRingMod.index(), if ring_on { -1 } else { 1 }),
            );
            let sync_on = state.params.get_param(SoundParam::SidSync) != 0;
            f.button(
                rx + 390,
                strip_y + 5,
                64,
                16,
                "SYNC",
                if sync_on { YELLOW } else { LGRAY },
                0x000044,
                sync_on,
            );
            spot(
                spots,
                rx + 390,
                strip_y + 5,
                64,
                16,
                Action::SoundLabStep(SoundParam::SidSync.index(), if sync_on { -1 } else { 1 }),
            );
            "ADSR, FILTER & MODULATION"
        }
        SoundModel::Acid => {
            let wave_val = state.params.get_param(SoundParam::AcidWave);
            let wave_active = state.active_control == 0;
            f.text(
                rx + 16,
                strip_y + 9,
                "WAVE",
                if wave_active { YELLOW } else { LBLUE },
            );
            for (idx, label) in ["SAW", "SQUARE"].iter().enumerate() {
                let bx = rx + 58 + idx as i32 * 64;
                let is_on = wave_val == idx as i32;
                f.button(
                    bx,
                    strip_y + 5,
                    60,
                    16,
                    label,
                    if is_on { YELLOW } else { LGRAY },
                    0x000044,
                    is_on,
                );
                spot(
                    spots,
                    bx,
                    strip_y + 5,
                    60,
                    16,
                    Action::SoundLabStep(SoundParam::AcidWave.index(), idx as i32 - wave_val),
                );
            }
            draw_strip_stepper(
                f,
                spots,
                rx + rw - 186,
                strip_y,
                "TUNE",
                SoundParam::AcidTuning,
                state.params.get_param(SoundParam::AcidTuning),
                state.active_control == 1,
            );
            "FILTER, ENVELOPE & SHAPE"
        }
    };

    // Rotary knob deck panel.
    let deck_y = strip_y + 32;
    let deck_h = (ry + rh - 22) - deck_y;
    f.fill(rx + 8, deck_y, rw - 16, deck_h, 0x040814);
    f.rect(rx + 8, deck_y, rw - 16, deck_h, PANEL_LINE_DIM);
    f.text(rx + 16, deck_y + 5, deck_title, 0x6688AA);

    for slot in sound_lab_knob_layout(model, state.params.looped) {
        let Some(ctrl) = controls.get(slot.ctrl_idx) else {
            continue;
        };
        let val = state.params.get_param(ctrl.param);
        let frac = ((val - ctrl.min) as f32 / (ctrl.max - ctrl.min).max(1) as f32).clamp(0.0, 1.0);
        let active = state.active_control == slot.ctrl_idx;
        let val_txt = knob_value_text(ctrl.param, val);
        let label = knob_short_label(ctrl.param, ctrl.label);
        draw_rotary_knob(
            f,
            slot.cx,
            slot.cy,
            slot.radius,
            frac,
            label,
            &val_txt,
            if active { YELLOW } else { accent },
            active,
        );
    }

    let hint = if model == SoundModel::Acid {
        "Drag knob up/down   Wheel = fine step   Space/keys = live audition"
    } else {
        "Drag knob up/down   Wheel = step   Space/keys = audition"
    };
    f.text_center(rx + rw / 2, deck_y + deck_h - 12, hint, 0x557799);
}

#[allow(clippy::too_many_arguments)]
fn draw_strip_stepper(
    f: &mut Frame,
    spots: &mut Vec<Hotspot>,
    x: i32,
    strip_y: i32,
    label: &str,
    param: crate::synth::SoundParam,
    val: i32,
    active: bool,
) {
    f.text(x, strip_y + 9, label, if active { YELLOW } else { LBLUE });
    let minus_x = x + 42;
    let val_x = minus_x + 16;
    let plus_x = val_x + 92;
    f.button(minus_x, strip_y + 6, 14, 14, "-", WHITE, 0x000066, false);
    spot(
        spots,
        minus_x,
        strip_y + 6,
        14,
        14,
        Action::SoundLabStep(param.index(), -1),
    );
    f.fill(val_x, strip_y + 6, 90, 14, BLACK);
    f.rect(
        val_x,
        strip_y + 6,
        90,
        14,
        if active { YELLOW } else { PANEL_LINE_DIM },
    );
    let txt = crate::synth::format_param(param, val);
    f.text_center(
        val_x + 45,
        strip_y + 9,
        &txt,
        if active { YELLOW } else { WHITE },
    );
    f.button(plus_x, strip_y + 6, 14, 14, "+", WHITE, 0x000066, false);
    spot(
        spots,
        plus_x,
        strip_y + 6,
        14,
        14,
        Action::SoundLabStep(param.index(), 1),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_strip_cycler(
    f: &mut Frame,
    spots: &mut Vec<Hotspot>,
    x: i32,
    strip_y: i32,
    label: &str,
    value_text: &str,
    param: crate::synth::SoundParam,
    active: bool,
    box_w: i32,
) {
    f.text(x, strip_y + 9, label, if active { YELLOW } else { LBLUE });
    let bx = x + 20;
    f.fill(bx, strip_y + 5, box_w, 16, BLACK);
    f.rect(
        bx,
        strip_y + 5,
        box_w,
        16,
        if active { YELLOW } else { PANEL_LINE_DIM },
    );
    f.text_center(
        bx + box_w / 2,
        strip_y + 9,
        value_text,
        if active { YELLOW } else { WHITE },
    );
    spot(
        spots,
        bx,
        strip_y + 5,
        box_w,
        16,
        Action::SoundLabStep(param.index(), 1),
    );
}

fn knob_short_label(param: crate::synth::SoundParam, fallback: &'static str) -> &'static str {
    use crate::synth::SoundParam::*;
    match param {
        Brightness => "BRIGHT",
        PulseWidth => "PULSE W",
        SubMix => "SUB MIX",
        PitchStart => "PITCH ST",
        PitchEnd => "PITCH END",
        PitchTime => "P.TIME",
        Attack => "ATTACK",
        Decay => "DECAY",
        SynthLength => "LENGTH",
        DrumPitchStart => "P.START",
        DrumPitchEnd => "P.END",
        DrumPitchDecay => "P.DECAY",
        DrumLength => "LENGTH",
        BodyDecay => "BODY DEC",
        NoiseMix => "NOISE",
        NoiseDecay => "N.DECAY",
        NoiseTone => "N.TONE",
        Click => "CLICK",
        FxDuration => "DURATION",
        FxStart => "START HZ",
        FxEnd => "END HZ",
        FxToneMix => "TONE MIX",
        FxFilter => "FILTER",
        SidPulseWidth => "PULSE W",
        SidAttack => "ATTACK",
        SidDecay => "DECAY",
        SidSustain => "SUSTAIN",
        SidRelease => "RELEASE",
        SidCutoff => "CUTOFF",
        SidResonance => "RESON.",
        SidFilterEnvAmount => "ENV AMT",
        SidFilterEnvDecay => "ENV DEC",
        SidPwmRate => "PWM RT",
        SidPwmDepth => "PWM DP",
        SidModPitch => "MOD ST",
        _ => fallback,
    }
}

fn knob_value_text(param: crate::synth::SoundParam, val: i32) -> String {
    use crate::synth::SoundParam::*;
    match param {
        SidAttack => format!("{}ms", crate::sid::attack_ms(val.clamp(0, 15) as u8)),
        SidDecay => format!("{}ms", crate::sid::decay_ms(val.clamp(0, 15) as u8)),
        SidRelease => format!("{}ms", crate::sid::release_ms(val.clamp(0, 15) as u8)),
        SidSustain | SidResonance => format!("{:X}/15", val),
        SidFilterEnvDecay => format!("{} fr", val),
        _ => crate::synth::format_param(param, val),
    }
}

/// Crisp pixel-art rotary knob with a 270-degree swept value arc, tick marks,
/// metallic dial cap, indicator needle, label above, and value readout below.
pub(in crate::ui::render) fn draw_rotary_knob(
    f: &mut Frame,
    cx: i32,
    cy: i32,
    radius: i32,
    frac: f32,
    label: &str,
    value_text: &str,
    arc_color: u32,
    active: bool,
) {
    let start_ang: f32 = std::f32::consts::FRAC_PI_4 * 3.0; // 135 deg (bottom-left)
    let sweep: f32 = std::f32::consts::PI * 1.5; // 270 deg clockwise
    let r_body = radius - 4;
    let r_arc = radius + 2;

    // Label centered above knob.
    f.text_center(
        cx,
        cy - radius - 14,
        label,
        if active { YELLOW } else { LBLUE },
    );

    // 11 subtle perimeter ticks around the 270-degree sweep.
    for i in 0..=10 {
        let a = start_ang + sweep * (i as f32 / 10.0);
        let (sa, ca) = a.sin_cos();
        let x0 = cx + (ca * (r_arc + 2) as f32).round() as i32;
        let y0 = cy + (sa * (r_arc + 2) as f32).round() as i32;
        let x1 = cx + (ca * (r_arc + if i % 5 == 0 { 5 } else { 3 }) as f32).round() as i32;
        let y1 = cy + (sa * (r_arc + if i % 5 == 0 { 5 } else { 3 }) as f32).round() as i32;
        let tcol = if i as f32 / 10.0 <= frac + 0.01 {
            arc_color
        } else {
            0x334466
        };
        f.line(x0, y0, x1, y1, tcol);
    }

    // Swept track arc + illuminated value arc.
    let steps = 54;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start_ang + sweep * t;
        let (sa, ca) = a.sin_cos();
        let col = if t <= frac { arc_color } else { 0x1A263C };
        for dr in 0..=1 {
            let px = cx + (ca * (r_arc - dr) as f32).round() as i32;
            let py = cy + (sa * (r_arc - dr) as f32).round() as i32;
            f.pixel(px, py, col);
        }
    }

    // Shaded circular metallic dial body.
    let r2 = r_body * r_body;
    let r_inner2 = (r_body - 2) * (r_body - 2);
    for dy in -r_body..=r_body {
        for dx in -r_body..=r_body {
            let d2 = dx * dx + dy * dy;
            if d2 <= r2 {
                let col = if d2 >= r_inner2 {
                    if active {
                        YELLOW
                    } else if dx + dy < 0 {
                        0x506080
                    } else {
                        0x141C2C
                    }
                } else if dx + dy < -6 {
                    0x2A354C
                } else if dx + dy > 8 {
                    0x101624
                } else {
                    0x1C2438
                };
                f.pixel(cx + dx, cy + dy, col);
            }
        }
    }

    // Bright indicator needle pointing from center to current value angle.
    let ang = start_ang + sweep * frac.clamp(0.0, 1.0);
    let (sa, ca) = ang.sin_cos();
    let nx0 = cx + (ca * 4.0).round() as i32;
    let ny0 = cy + (sa * 4.0).round() as i32;
    let nx1 = cx + (ca * (r_body - 2) as f32).round() as i32;
    let ny1 = cy + (sa * (r_body - 2) as f32).round() as i32;
    let needle_col = if active { WHITE } else { arc_color };
    f.line(nx0, ny0, nx1, ny1, needle_col);
    f.line(nx0 + 1, ny0, nx1 + 1, ny1, needle_col);
    f.line(nx0, ny0 + 1, nx1, ny1 + 1, needle_col);
    // Tiny center cap dot.
    f.fill(cx - 2, cy - 2, 5, 5, 0x334466);
    f.fill(cx - 1, cy - 1, 3, 3, if active { YELLOW } else { 0x607294 });

    // Value readout pill centered below knob.
    let pill_w = 56;
    let pill_x = cx - pill_w / 2;
    let pill_y = cy + radius + 5;
    f.fill(pill_x, pill_y, pill_w, 13, BLACK);
    f.rect(
        pill_x,
        pill_y,
        pill_w,
        13,
        if active { YELLOW } else { PANEL_LINE_DIM },
    );
    f.text_center(
        cx,
        pill_y + 3,
        value_text,
        if active { YELLOW } else { WHITE },
    );
}
