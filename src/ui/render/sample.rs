//! Rendering helpers extracted from the monolithic render module.

use super::*;

pub(super) fn draw_sample(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    let ins_num = app.current_instrument_number();
    let ins = &module.instruments[(ins_num - 1) as usize];
    let n_samples = ins.samples.len();
    let smp = ins.samples.get(app.selected_sample);

    // Header row.
    f.text(8, 148, "SAMPLE EDITOR", YELLOW);
    f.text_lim(
        136,
        148,
        &format!(
            "INS {:02X}/80  SMP {}/{}",
            ins_num,
            if n_samples == 0 {
                0
            } else {
                app.selected_sample + 1
            },
            n_samples
        ),
        LBLUE,
        32,
    );
    let previewing = eng
        .preview_sample_pos(ins_num, app.selected_sample)
        .is_some();
    f.button(
        374,
        145,
        100,
        14,
        if previewing {
            "STOP [Space]"
        } else {
            "PLAY [Space]"
        },
        LGRAY,
        0x000066,
        previewing,
    );
    spot(spots, 374, 145, 100, 14, Action::ToggleSamplePreview);
    let starter_x = MAIN_W - 8 - 112;
    let sound_lab_x = starter_x - 6 - 76;
    f.button(
        sound_lab_x,
        145,
        76,
        14,
        "Sound Lab",
        LGRAY,
        0x000066,
        false,
    );
    spot(spots, sound_lab_x, 145, 76, 14, Action::OpenSoundLab);
    f.button(
        starter_x,
        145,
        112,
        14,
        "Starter Kit",
        LGRAY,
        0x000066,
        false,
    );
    spot(spots, starter_x, 145, 112, 14, Action::LoadStarterKit);
    let name = smp
        .map(|s| s.name.as_str())
        .filter(|n| !n.is_empty())
        .unwrap_or("(no sample)");
    f.button(
        8,
        160,
        160,
        14,
        &format!("Name: {}", take_chars(name, 13)),
        LGRAY,
        0x000066,
        false,
    );
    spot(spots, 8, 160, 160, 14, Action::RenameSample);
    f.button(170, 160, 20, 14, "<", LGRAY, 0x000066, false);
    spot(spots, 170, 160, 20, 14, Action::SamplePrev);
    f.button(192, 160, 20, 14, ">", LGRAY, 0x000066, false);
    spot(spots, 192, 160, 20, 14, Action::SampleNext);
    f.button(218, 160, 84, 14, "Import WAV", LGRAY, 0x000066, false);
    spot(spots, 218, 160, 84, 14, Action::SampleImport);
    f.button(304, 160, 52, 14, "New", LGRAY, 0x000066, false);
    spot(spots, 304, 160, 52, 14, Action::SampleNew);
    f.button(358, 160, 62, 14, "Delete", LGRAY, 0x000066, false);
    spot(spots, 358, 160, 62, 14, Action::SampleDelete);
    if let Some(s) = smp {
        let end = s.loop_start.saturating_add(s.loop_length);
        let info = if s.loop_type == LoopType::None {
            format!("LEN {}  LOOP OFF", s.data.len())
        } else {
            format!(
                "LEN {}  LOOP {} {}+{}",
                s.data.len(),
                s.loop_type.label(),
                s.loop_start,
                end
            )
        };
        f.text_lim(428, 163, &info, LGRAY, 26);
    } else {
        f.text(428, 163, "No sample selected", DGRAY);
    }

    // Waveform panel.
    let wx = WAVE_X;
    let wy = WAVE_Y;
    let ww = WAVE_W;
    let wh = WAVE_H;
    f.fill(wx, wy, ww, wh, SCOPE_BG);
    f.rect(wx, wy, ww, wh, PANEL_LINE);

    let loop_lane_y = wy;
    let sel_lane_y = wy + WAVE_LOOP_LANE_H;
    let body_y = WAVE_BODY_Y;
    let body_h = WAVE_BODY_H;

    // Lanes backgrounds.
    f.fill(
        wx + 1,
        loop_lane_y + 1,
        ww - 2,
        WAVE_LOOP_LANE_H - 2,
        0x060E22,
    );
    f.fill(
        wx + 1,
        sel_lane_y + 1,
        ww - 2,
        WAVE_SEL_LANE_H - 2,
        0x070A10,
    );
    f.fill(wx + 1, body_y, ww - 2, body_h - 1, 0x000810);
    f.hline(wx + 1, body_y + body_h / 2, ww - 2, 0x162840);
    for k in 1..8 {
        f.vline(wx + k * ww / 8, body_y, body_h - 1, 0x0E1A2A);
    }

    if let Some(s) = smp {
        let len = s.data.len();
        if len > 0 {
            let sel = app.wave_sel.filter(|(a, b)| *b <= len && b > a);
            // Loop lane.
            if s.has_valid_loop() {
                let x0 = sample_to_px(s.loop_start as usize, len, wx, ww);
                let x1 = sample_to_px(s.loop_end(), len, wx, ww);
                f.fill(
                    x0,
                    loop_lane_y + 1,
                    (x1 - x0).max(1),
                    WAVE_LOOP_LANE_H - 2,
                    0x0B3A66,
                );
                f.vline(x0, loop_lane_y + 1, WAVE_LOOP_LANE_H - 2, LCYAN);
                f.vline(x1, loop_lane_y + 1, WAVE_LOOP_LANE_H - 2, LCYAN);
                f.fill(x0, loop_lane_y + 2, 4, 4, LCYAN);
                f.fill(x1 - 3, loop_lane_y + 2, 4, 4, LCYAN);
                if x1 - x0 > 72 {
                    let label = format!(
                        "LOOP {} {}+{}",
                        s.loop_type.label(),
                        s.loop_start,
                        s.loop_length
                    );
                    f.text(x0 + 6, loop_lane_y + 4, &label, WHITE);
                }
            } else {
                f.text(
                    wx + 5,
                    loop_lane_y + 4,
                    "LOOP LANE  (drag to set loop)",
                    0x446688,
                );
            }
            // Selection lane.
            if let Some((a, b)) = sel {
                let x0 = sample_to_px(a, len, wx, ww);
                let x1 = sample_to_px(b, len, wx, ww);
                f.fill(
                    x0,
                    sel_lane_y + 1,
                    (x1 - x0).max(1),
                    WAVE_SEL_LANE_H - 2,
                    0x0C3A22,
                );
                f.vline(x0, sel_lane_y + 1, WAVE_SEL_LANE_H - 2, LGREEN);
                f.vline(x1, sel_lane_y + 1, WAVE_SEL_LANE_H - 2, LGREEN);
                let label = format!("SEL {}..{} ({} fr)", a, b, b - a);
                if x1 - x0 > label.chars().count() as i32 * 8 + 8 {
                    f.text(x0 + 4, sel_lane_y + 2, &label, LGREEN);
                } else {
                    f.text(wx + 5, sel_lane_y + 2, &label, LGREEN);
                }
            } else {
                f.text(
                    wx + 5,
                    sel_lane_y + 2,
                    "SELECTION  (drag in waveform)",
                    0x446688,
                );
            }
            // Waveform body.
            draw_waveform_view(
                f,
                wx + 1,
                body_y,
                ww - 2,
                body_h - 1,
                &s.data,
                sel,
                LCYAN,
                true,
            );
            // Selection boundary lines in the body.
            if let Some((a, b)) = sel {
                let x0 = sample_to_px(a, len, wx, ww);
                let x1 = sample_to_px(b, len, wx, ww);
                f.vline(x0, body_y, body_h - 1, LGREEN);
                f.vline(x1, body_y, body_h - 1, LGREEN);
            }
            // Loop boundary lines in body when loop active.
            if s.has_valid_loop() {
                let x0 = sample_to_px(s.loop_start as usize, len, wx, ww);
                let x1 = sample_to_px(s.loop_end(), len, wx, ww);
                for yy in (body_y..body_y + body_h - 1).step_by(4) {
                    f.pixel(x0, yy, LCYAN);
                    f.pixel(x1, yy, LCYAN);
                }
            }
            // Live playhead while this sample is previewing (piano keys/Space/PLAY).
            if let Some(pos) = eng.preview_sample_pos(ins_num, app.selected_sample) {
                let px = sample_to_px(pos.round() as usize, len, wx + 1, ww - 2);
                f.vline(px, body_y, body_h - 1, YELLOW);
                f.fill(px - 1, body_y, 3, 2, WHITE);
            }
        } else {
            f.text_center(wx + ww / 2, wy + wh / 2, "SAMPLE IS EMPTY", DGRAY);
        }
    } else {
        f.text_center(wx + ww / 2, wy + wh / 2 - 8, "NO SAMPLE SELECTED", DGRAY);
        f.text_center(
            wx + ww / 2,
            wy + wh / 2 + 6,
            "Import a WAV or add a blank sample",
            0x446688,
        );
    }

    // Operation buttons row A.
    let by = 294;
    let buttons: [(&str, i32, i32, Action); 10] = [
        ("Norm", 8, 48, Action::SampleNormalize),
        ("Reverse", 60, 68, Action::SampleReverse),
        ("Crop", 132, 44, Action::SampleCrop),
        ("Silence", 180, 64, Action::SampleSilence),
        ("FadeIn", 248, 56, Action::SampleFadeIn),
        ("FadeOut", 308, 64, Action::SampleFadeOut),
        ("Amp+", 376, 48, Action::SampleAmpUp),
        ("Amp-", 428, 48, Action::SampleAmpDown),
        ("LoopSel", 480, 64, Action::SampleLoopSel),
        ("LoopOff", 548, 64, Action::SampleLoopOff),
    ];
    for (label, x, w, action) in buttons {
        f.button(x, by, w, 14, label, LGRAY, 0x000066, false);
        spot(spots, x, by, w, 14, action);
    }

    // Row B: loop / bits / clear selection.
    let by2 = 312;
    let loop_txt = smp.map(|s| s.loop_type.label()).unwrap_or("OFF");
    f.button(
        8,
        by2,
        96,
        14,
        &format!("Loop: {}", loop_txt),
        LGRAY,
        0x000066,
        smp.map(|s| s.loop_type != LoopType::None).unwrap_or(false),
    );
    spot(spots, 8, by2, 96, 14, Action::SampleLoopCycle);
    let bits = smp.map(|s| s.bits).unwrap_or(16);
    f.button(
        108,
        by2,
        72,
        14,
        &format!("Bits: {}", bits),
        LGRAY,
        0x000066,
        false,
    );
    spot(spots, 108, by2, 72, 14, Action::SampleBitsCycle);
    f.button(184, by2, 64, 14, "ClrSel", LGRAY, 0x000066, false);
    spot(spots, 184, by2, 64, 14, Action::SampleClearSel);
    if let Some(s) = smp {
        f.text(
            260,
            by2 + 3,
            &format!(
                "{} frames  {} bit  peak {:.2}",
                s.data.len(),
                s.bits,
                s.data.iter().fold(0.0f32, |a, b| a.max(b.abs()))
            ),
            LGRAY,
        );
    }

    // Row C/D: sample parameter fields.
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        8,
        334,
        "VOL",
        36,
        332,
        40,
        NumField::SmpVolume,
        2,
    );
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        88,
        334,
        "FIN",
        116,
        332,
        28,
        NumField::SmpFinetune,
        2,
    );
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        154,
        334,
        "PAN",
        182,
        332,
        40,
        NumField::SmpPanning,
        3,
    );
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        232,
        334,
        "REL",
        260,
        332,
        44,
        NumField::SmpRelNote,
        4,
    );
    if let Some(s) = smp {
        let end = s.loop_start.saturating_add(s.loop_length);
        f.text(318, 334, &format!("LOOP END {}", end), DGRAY);
    }
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        8,
        352,
        "LOOP START",
        92,
        350,
        64,
        NumField::SmpLoopStart,
        6,
    );
    draw_edit_field(
        f,
        spots,
        app,
        eng,
        168,
        352,
        "LOOP LENGTH",
        260,
        350,
        64,
        NumField::SmpLoopLength,
        6,
    );

    f.text(
        8,
        366,
        "Drag in waveform to select; drag the top lane to set a loop.",
        0x557799,
    );
    f.text(
        8,
        375,
        "LoopSel uses the selection. Delete clears the selection.",
        0x557799,
    );
}

pub(super) fn draw_sample_stats(f: &mut Frame, app: &App, eng: &Engine) {
    let module = &eng.module;
    let ins_num = app.current_instrument_number();
    let ins = &module.instruments[(ins_num - 1) as usize];
    let x = 4;
    let y = BOTTOM_PANEL_Y;
    let w = MAIN_W - 8;
    let h = BOTTOM_PANEL_H;
    f.panel(
        x,
        y,
        w,
        h,
        &format!("SAMPLE STATS  SMP {:02X}", app.selected_sample),
        YELLOW,
    );
    let ix = 10;
    let iy = y + 14;
    match ins.samples.get(app.selected_sample) {
        Some(s) if !s.data.is_empty() => {
            let len = s.data.len();
            let mut sum = 0.0f64;
            let mut sumsq = 0.0f64;
            let mut peak = 0.0f32;
            let mut zc = 0usize;
            let mut prev_pos: Option<bool> = None;
            for &v in &s.data {
                let vf = v as f64;
                sum += vf;
                sumsq += vf * vf;
                if v.abs() > peak {
                    peak = v.abs();
                }
                let pos = v >= 0.0;
                if let Some(p) = prev_pos {
                    if p != pos {
                        zc += 1;
                    }
                }
                prev_pos = Some(pos);
            }
            let mean = sum / len as f64;
            let rms = (sumsq / len as f64).sqrt();
            let secs = len as f64 / 8363.0;
            f.text_lim(
                ix,
                iy,
                &format!("Frames {}  {:.2}s @ C-4  Peak {:.2}", len, secs, peak),
                LGRAY,
                60,
            );
            f.text_lim(
                ix,
                iy + 12,
                &format!("RMS {:.3}  DC {:+.4}  Zero crossings {}", rms, mean, zc),
                LGRAY,
                60,
            );
            let loop_line = if s.loop_type == LoopType::None {
                "Loop OFF".to_string()
            } else {
                let end = s.loop_start.saturating_add(s.loop_length);
                format!(
                    "Loop {}  start {}  len {}  end {}",
                    s.loop_type.label(),
                    s.loop_start,
                    s.loop_length,
                    end
                )
            };
            f.text_lim(ix, iy + 24, &loop_line, LCYAN, 60);
            let sel_line = match app.wave_sel.filter(|(a, b)| b > a && *b <= len) {
                Some((a, b)) => format!(
                    "Selection {}..{}  {} frames  {:.1}% of sample",
                    a,
                    b,
                    b - a,
                    (b - a) as f32 * 100.0 / len as f32
                ),
                None => "Selection: none (drag the waveform above)".to_string(),
            };
            f.text_lim(ix, iy + 36, &sel_line, LGRAY, 60);
            f.text_lim(
                ix,
                iy + 48,
                &format!(
                    "Volume {:02X}  Finetune {}  Panning {:02X}  Bits {}  RelNote {}",
                    s.volume, s.finetune, s.panning, s.bits, s.rel_note
                ),
                LGRAY,
                60,
            );
            f.text_lim(
                ix,
                iy + 66,
                "Ops use the selection; Undo restores edits.",
                0x446688,
                60,
            );
        }
        Some(_) => {
            f.text(ix, iy, "Sample is empty. Use New or Import WAV.", DGRAY);
        }
        None => {
            f.text(
                ix,
                iy,
                "No sample selected. Use F3 (Instrument) or F4 (Sample) to create or import one.",
                DGRAY,
            );
        }
    }
}
