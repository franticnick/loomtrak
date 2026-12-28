//! Sample editor screen: zoomable waveform workspace + tabbed inspector.

use super::*;

fn short_time(seconds: f32) -> String {
    if seconds < 10.0 {
        format!("{:.2}s", seconds.max(0.0))
    } else {
        format!("{:.1}s", seconds.max(0.0))
    }
}

pub(super) fn draw_sample(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    let ins_num = app.current_instrument_number();
    let ins = &module.instruments[(ins_num - 1) as usize];
    let n_samples = ins.samples.len();
    let smp = ins.samples.get(app.selected_sample);

    // ---- Header row -------------------------------------------------------
    f.text(8, 148, "SAMPLE EDITOR", YELLOW);
    f.text_lim(
        114,
        148,
        &format!(
            "INS {:02X} L{}/{}",
            ins_num,
            if n_samples == 0 {
                0
            } else {
                app.selected_sample + 1
            },
            n_samples
        ),
        LBLUE,
        14,
    );
    f.button(230, 145, 80, 14, "BACK [F3]", LGRAY, 0x000066, false);
    spot(spots, 230, 145, 80, 14, Action::Tab(Screen::Instrument));
    let previewing = eng
        .preview_sample_pos(ins_num, app.selected_sample)
        .is_some();
    f.button(
        314,
        145,
        102,
        14,
        if previewing {
            "PAUSE [Space]"
        } else {
            "PLAY [Space]"
        },
        LGRAY,
        0x000066,
        previewing,
    );
    spot(spots, 314, 145, 102, 14, Action::ToggleSamplePreview);
    f.button(420, 145, 58, 14, "Record", LGRAY, 0x000066, false);
    spot(spots, 420, 145, 58, 14, Action::OpenAudioRecord);
    f.button(482, 145, 58, 14, "Render", LGRAY, 0x000066, false);
    spot(spots, 482, 145, 58, 14, Action::OpenSampleRender);
    let starter_x = 544;
    f.button(
        starter_x,
        145,
        134,
        14,
        "Starter Kit",
        LGRAY,
        0x000066,
        false,
    );
    spot(
        spots,
        starter_x,
        145,
        134,
        14,
        Action::OpenStarterLayerPicker,
    );

    // ---- Sample identity row ---------------------------------------------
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
    f.button(218, 160, 84, 14, "Import...", LGRAY, 0x000066, false);
    spot(spots, 218, 160, 84, 14, Action::SampleImport);
    f.button(304, 160, 52, 14, "New", LGRAY, 0x000066, false);
    spot(spots, 304, 160, 52, 14, Action::SampleNew);
    f.button(358, 160, 62, 14, "Delete", LGRAY, 0x000066, false);
    spot(spots, 358, 160, 62, 14, Action::SampleDelete);
    if let Some(s) = smp {
        let fmt_tag = if s.is_stereo() { "ST" } else { "MO" };
        let info = if s.loop_type == LoopType::None {
            format!("LEN {} {} {}b LOOP OFF", s.frames(), fmt_tag, s.bits)
        } else {
            format!(
                "LEN {} {} {}b {} {}+{}",
                s.frames(),
                fmt_tag,
                s.bits,
                s.loop_type.label(),
                s.loop_start,
                s.loop_length
            )
        };
        f.text_lim(424, 163, &info, LGRAY, 31);
    } else {
        f.text(424, 163, "No sample selected", DGRAY);
    }

    // ---- Waveform workspace ----------------------------------------------
    let wx = WAVE_X;
    let wy = WAVE_Y;
    let ww = WAVE_W;
    let wh = WAVE_H;
    let toolbar_y = wy;
    let ruler_y = wy + WAVE_TOOLBAR_H;
    let loop_lane_y = WAVE_LOOP_LANE_Y;
    let sel_lane_y = WAVE_SEL_LANE_Y;
    let body_y = WAVE_BODY_Y;
    let body_h = WAVE_BODY_H;

    f.fill(wx, wy, ww, wh, SCOPE_BG);
    f.rect(wx, wy, ww, wh, PANEL_LINE);
    f.fill(wx + 1, toolbar_y + 1, ww - 2, WAVE_TOOLBAR_H - 1, 0x070E1C);
    f.hline(
        wx + 1,
        toolbar_y + WAVE_TOOLBAR_H - 1,
        ww - 2,
        PANEL_LINE_DIM,
    );
    f.text(wx + 6, toolbar_y + 3, "WAVEFORM", LBLUE);

    let sample_len = smp.map(|s| s.frames()).unwrap_or(0);
    let native_rate = smp
        .map(|s| crate::sample_edit::sample_native_rate(s.rel_note, s.finetune))
        .unwrap_or(8363.0)
        .max(1.0);
    let zoom = app.sample_zoom.max(1);
    let (view_start, view_end) = app.sample_view_range(sample_len);
    let view_span = view_end.saturating_sub(view_start).max(1);
    let zoom_idx = SAMPLE_ZOOM_STEPS
        .iter()
        .position(|&z| z == zoom)
        .unwrap_or(0);

    // Zoom / scroll toolbar controls.
    let zoom_enabled = sample_len > 0;
    let minus_col = if zoom_enabled && zoom_idx > 0 {
        WHITE
    } else {
        DGRAY
    };
    let plus_col = if zoom_enabled && zoom_idx + 1 < SAMPLE_ZOOM_STEPS.len() {
        WHITE
    } else {
        DGRAY
    };
    let fit_col = if zoom_enabled && zoom_idx > 0 {
        WHITE
    } else {
        DGRAY
    };
    let scroll_enabled = zoom_enabled && (view_start > 0 || view_end < sample_len);
    let scroll_col = if scroll_enabled { WHITE } else { DGRAY };
    let mut bx = wx + 78;
    f.button(bx, toolbar_y + 1, 18, 12, "-", minus_col, 0x000044, false);
    spot(spots, bx, toolbar_y + 1, 18, 12, Action::SampleZoom(-1));
    bx += 20;
    f.fill(bx, toolbar_y + 1, 32, 12, 0x000008);
    f.rect(bx, toolbar_y + 1, 32, 12, PANEL_LINE_DIM);
    let ztxt = format!("{zoom}x");
    f.text(
        bx + (32 - ztxt.chars().count() as i32 * 8) / 2,
        toolbar_y + 3,
        &ztxt,
        if zoom_enabled { YELLOW } else { DGRAY },
    );
    bx += 34;
    f.button(bx, toolbar_y + 1, 18, 12, "+", plus_col, 0x000044, false);
    spot(spots, bx, toolbar_y + 1, 18, 12, Action::SampleZoom(1));
    bx += 20;
    f.button(bx, toolbar_y + 1, 30, 12, "FIT", fit_col, 0x000044, false);
    spot(spots, bx, toolbar_y + 1, 30, 12, Action::SampleZoomFit);
    bx += 38;
    f.button(bx, toolbar_y + 1, 18, 12, "<", scroll_col, 0x000044, false);
    spot(spots, bx, toolbar_y + 1, 18, 12, Action::SampleScroll(-1));
    bx += 20;
    f.button(bx, toolbar_y + 1, 18, 12, ">", scroll_col, 0x000044, false);
    spot(spots, bx, toolbar_y + 1, 18, 12, Action::SampleScroll(1));
    let view_info = if sample_len > 0 {
        format!(
            "VIEW {}..{}  {}  ZOOM {}x",
            view_start,
            view_end,
            short_time(view_span as f32 / native_rate),
            zoom
        )
    } else {
        "NO SAMPLE".to_string()
    };
    f.text_lim(
        wx + 250,
        toolbar_y + 3,
        &view_info,
        if sample_len > 0 { 0x6688AA } else { DGRAY },
        ((ww - 258) / 8) as usize,
    );

    // Time ruler + grid lines.
    f.fill(wx + 1, ruler_y, ww - 2, WAVE_RULER_H - 1, 0x070A10);
    f.hline(wx + 1, ruler_y + WAVE_RULER_H - 1, ww - 2, PANEL_LINE_DIM);
    if sample_len > 0 {
        for i in 0..=4 {
            let frame = view_start + (view_span * i) / 4;
            let px = view_frame_to_px(frame, view_start, view_span, wx + 1, ww - 2);
            if i > 0 && i < 4 {
                f.vline(px, ruler_y, WAVE_RULER_H - 1, 0x2A3E58);
            }
            f.vline(px, ruler_y + 6, 4, 0x557799);
            if i > 0 && i < 4 {
                f.vline(px, body_y, body_h - 1, 0x0E1A2A);
            }
            let secs = frame as f32 / native_rate;
            let label = short_time(secs);
            let lx = if i == 4 {
                (px - label.chars().count() as i32 * 8 - 2).max(wx + 2)
            } else {
                px + 2
            };
            f.text(lx, ruler_y + 1, &label, 0x6688AA);
        }
    }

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

    if let Some(s) = smp {
        let len = s.frames();
        if len > 0 {
            let sel = app.wave_sel.filter(|(a, b)| *b <= len && b > a);
            let map_x = |frame: usize| {
                view_frame_to_px(frame.min(len), view_start, view_span, wx + 1, ww - 2)
            };
            // Loop lane.
            if s.has_valid_loop() {
                let x0 = map_x(s.loop_start as usize);
                let x1 = map_x(s.loop_end());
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
                    f.text(x0 + 6, loop_lane_y + 3, &label, WHITE);
                }
            } else {
                f.text(
                    wx + 5,
                    loop_lane_y + 3,
                    "LOOP LANE  (drag to set loop)",
                    0x446688,
                );
            }
            // Selection lane.
            if let Some((a, b)) = sel {
                let x0 = map_x(a);
                let x1 = map_x(b);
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
            // Waveform body (stacked L/R lanes for stereo samples).
            draw_waveform_pcm(
                f,
                wx + 1,
                body_y,
                ww - 2,
                body_h - 1,
                &s.data,
                Some((view_start, view_end)),
                sel,
                LCYAN,
                true,
            );
            if s.is_stereo() {
                f.text(wx + ww - 12, body_y + 1, "L", LCYAN);
                f.text(wx + ww - 12, body_y + body_h / 2 + 1, "R", LGREEN);
            }
            // Selection boundary lines in the body.
            if let Some((a, b)) = sel {
                let x0 = map_x(a);
                let x1 = map_x(b);
                f.vline(x0, body_y, body_h - 1, LGREEN);
                f.vline(x1, body_y, body_h - 1, LGREEN);
            }
            // Loop boundary lines in body when loop active.
            if s.has_valid_loop() {
                let x0 = map_x(s.loop_start as usize);
                let x1 = map_x(s.loop_end());
                for yy in (body_y..body_y + body_h - 1).step_by(4) {
                    f.pixel(x0, yy, LCYAN);
                    f.pixel(x1, yy, LCYAN);
                }
            }
            // Live playhead, or the paused preview cursor after Space.
            let play_pos = eng
                .preview_sample_pos(ins_num, app.selected_sample)
                .or_else(|| {
                    app.preview_cursor_frame(ins_num, app.selected_sample, len)
                        .map(|frame| frame as f64)
                });
            if let Some(pos) = play_pos {
                let frame = pos.round() as usize;
                if frame >= view_start && frame <= view_end {
                    let px =
                        sample_to_px(frame.saturating_sub(view_start), view_span, wx + 1, ww - 2);
                    f.vline(px, body_y, body_h - 1, YELLOW);
                    f.fill(px - 1, body_y, 3, 2, WHITE);
                } else if frame < view_start {
                    f.text(wx + 3, body_y + 3, "<", YELLOW);
                } else {
                    f.text(wx + ww - 10, body_y + 3, ">", YELLOW);
                }
            }
        } else {
            let cy = body_y + body_h / 2;
            f.text_center(wx + ww / 2, cy, "SAMPLE IS EMPTY", DGRAY);
        }
    } else {
        let cy = body_y + body_h / 2;
        f.text_center(wx + ww / 2, cy - 8, "NO SAMPLE SELECTED", DGRAY);
        f.text_center(
            wx + ww / 2,
            cy + 6,
            "Import audio or add a blank sample",
            0x446688,
        );
    }
}

pub(super) fn draw_sample_inspector(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    spots: &mut Vec<Hotspot>,
) {
    let module = &eng.module;
    let ins_num = app.current_instrument_number();
    let ins = &module.instruments[(ins_num - 1) as usize];
    let smp = ins.samples.get(app.selected_sample);

    let x = 4;
    let y = BOTTOM_PANEL_Y;
    let w = MAIN_W - 8;
    let h = BOTTOM_PANEL_H;
    f.fill(x, y, w, h, PANEL_BG);
    f.rect(x, y, w, h, PANEL_LINE);
    f.fill(x + 1, y + 1, w - 2, 16, 0x060E22);
    f.hline(x + 1, y + 17, w - 2, PANEL_LINE_DIM);
    for (i, tab) in SampleTab::ALL.iter().enumerate() {
        let bx = x + 4 + i as i32 * 98;
        let active = app.sample_tab == *tab;
        f.button(
            bx,
            y + 2,
            94,
            14,
            tab.label(),
            if active { YELLOW } else { LGRAY },
            0x000044,
            active,
        );
        spot(spots, bx, y + 2, 94, 14, Action::SampleTab(i));
    }
    f.text_lim(
        x + 430,
        y + 5,
        "SAMPLE INSPECTOR",
        0x446688,
        ((w - 436) / 8) as usize,
    );
    let cy = y + 24;
    let bx0 = x + 8;

    match app.sample_tab {
        SampleTab::Edit => {
            let row1: [(&str, i32, i32, Action, bool); 9] = [
                ("SLICE...", 0, 104, Action::OpenSampleSlice, true),
                ("Trim", 108, 56, Action::SampleTrim, false),
                ("Normalize", 168, 84, Action::SampleNormalize, false),
                ("Reverse", 256, 68, Action::SampleReverse, false),
                ("Crop", 328, 52, Action::SampleCrop, false),
                ("Silence", 384, 64, Action::SampleSilence, false),
                ("Fade In", 452, 64, Action::SampleFadeIn, false),
                ("Fade Out", 520, 72, Action::SampleFadeOut, false),
                ("ClrSel", 596, 58, Action::SampleClearSel, false),
            ];
            for (label, ox, bw, action, primary) in row1 {
                f.button(
                    bx0 + ox,
                    cy,
                    bw,
                    20,
                    label,
                    if primary { YELLOW } else { LGRAY },
                    0x000044,
                    primary,
                );
                spot(spots, bx0 + ox, cy, bw, 20, action);
            }
            for (label, ox, bw, action) in [
                ("Amp+", 0, 56, Action::SampleAmpUp),
                ("Amp-", 62, 56, Action::SampleAmpDown),
            ] {
                f.button(bx0 + ox, cy + 26, bw, 20, label, LGRAY, 0x000044, false);
                spot(spots, bx0 + ox, cy + 26, bw, 20, action);
            }
            f.text_lim(
                bx0 + 130,
                cy + 30,
                "Selection-aware edits; SLICE opens the planner dialog.",
                LGRAY,
                ((x + w - 8 - (bx0 + 130)) / 8) as usize,
            );
            f.text_lim(
                bx0 + 130,
                cy + 44,
                "Drag waveform to select; loop lane sets loop; Ctrl+Z undoes.",
                0x6688AA,
                ((x + w - 8 - (bx0 + 130)) / 8) as usize,
            );
            f.text_lim(
                bx0 + 130,
                cy + 58,
                "Wheel scroll / Shift+Wheel zoom / PgUp+Down tabs.",
                0x6688AA,
                ((x + w - 8 - (bx0 + 130)) / 8) as usize,
            );
        }
        SampleTab::LoopFx => {
            let loop_txt = smp.map(|s| s.loop_type.label()).unwrap_or("OFF");
            f.button(
                bx0,
                cy,
                128,
                20,
                &format!("Loop: {}", loop_txt),
                LGRAY,
                0x000044,
                smp.map(|s| s.loop_type != LoopType::None).unwrap_or(false),
            );
            spot(spots, bx0, cy, 128, 20, Action::SampleLoopCycle);
            for (label, ox, bw, action) in [
                ("LoopSel", 134, 68, Action::SampleLoopSel),
                ("LoopOff", 208, 68, Action::SampleLoopOff),
            ] {
                f.button(bx0 + ox, cy, bw, 20, label, LGRAY, 0x000044, false);
                spot(spots, bx0 + ox, cy, bw, 20, action);
            }
            let bits = smp.map(|s| s.bits).unwrap_or(16);
            f.button(
                bx0 + 282,
                cy,
                78,
                20,
                &format!("Bits: {}", bits),
                LGRAY,
                0x000044,
                false,
            );
            spot(spots, bx0 + 282, cy, 78, 20, Action::SampleBitsCycle);
            f.text_lim(
                bx0 + 372,
                cy + 6,
                "8/16-bit storage",
                0x6688AA,
                ((x + w - 8 - (bx0 + 372)) / 8) as usize,
            );

            let stereo_buttons: [(&str, i32, i32, Action); 6] = [
                ("Mono", 0, 54, Action::SampleStereoMono),
                ("Swap", 60, 54, Action::SampleSwapChannels),
                ("To M/S", 120, 68, Action::SampleMsEncode),
                ("To L/R", 194, 68, Action::SampleMsDecode),
                ("Narrow", 268, 64, Action::SampleNarrow),
                ("Widen", 338, 62, Action::SampleWiden),
            ];
            for (label, ox, bw, action) in stereo_buttons {
                f.button(bx0 + ox, cy + 26, bw, 20, label, LGRAY, 0x000044, false);
                spot(spots, bx0 + ox, cy + 26, bw, 20, action);
            }
            f.text_lim(
                bx0 + 410,
                cy + 32,
                "M/S: L=Mid R=Side",
                LGRAY,
                ((x + w - 8 - (bx0 + 410)) / 8) as usize,
            );
            f.text_lim(
                bx0,
                cy + 56,
                "Loop lane: drag to set start/end. Stereo tools act on the whole sample.",
                0x6688AA,
                ((w - 16) / 8) as usize,
            );
            f.text_lim(
                bx0,
                cy + 70,
                "To M/S encodes L=Mid / R=Side; To L/R decodes it back.",
                0x6688AA,
                ((w - 16) / 8) as usize,
            );
        }
        SampleTab::Params => {
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                bx0,
                cy + 2,
                "VOL",
                bx0 + 30,
                cy,
                40,
                NumField::SmpVolume,
                2,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                bx0 + 92,
                cy + 2,
                "FIN",
                bx0 + 122,
                cy,
                32,
                NumField::SmpFinetune,
                2,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                bx0 + 176,
                cy + 2,
                "PAN",
                bx0 + 206,
                cy,
                40,
                NumField::SmpPanning,
                3,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                bx0 + 270,
                cy + 2,
                "REL",
                bx0 + 300,
                cy,
                44,
                NumField::SmpRelNote,
                4,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                bx0 + 368,
                cy + 2,
                "LOOP START",
                bx0 + 458,
                cy,
                64,
                NumField::SmpLoopStart,
                6,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                bx0,
                cy + 2 + 28,
                "LOOP LENGTH",
                bx0 + 100,
                cy + 28,
                64,
                NumField::SmpLoopLength,
                6,
            );
            if let Some(s) = smp {
                let end = s.loop_start.saturating_add(s.loop_length);
                f.text(bx0 + 184, cy + 30, &format!("LOOP END {}", end), DGRAY);
            }
            f.text_lim(
                bx0 + 270,
                cy + 30,
                "Click field, type digits; Enter applies, Esc cancels.",
                0x6688AA,
                ((x + w - 8 - (bx0 + 270)) / 8) as usize,
            );
            f.text_lim(
                bx0,
                cy + 56,
                "Volume/finetune/panning/relative note and loop bounds; values clamp to tracker ranges.",
                0x6688AA,
                ((w - 16) / 8) as usize,
            );
        }
        SampleTab::Info => {
            let ix = bx0;
            let rx = bx0 + 332;
            let lw = ((rx - ix - 8) / 8) as usize;
            let rw = ((x + w - 8 - rx) / 8) as usize;
            match smp {
                Some(s) if !s.data.is_empty() => {
                    let len = s.frames();
                    let ch = s.channels();
                    let mut sum = [0.0f64; 2];
                    let mut sumsq = [0.0f64; 2];
                    let mut peak = 0.0f32;
                    let mut zc = [0usize; 2];
                    let mut prev_pos = [None::<bool>; 2];
                    let mut cross = 0.0f64;
                    for frame in s.data.raw().chunks_exact(ch) {
                        for (c, &v) in frame.iter().enumerate() {
                            let vf = v as f64;
                            sum[c] += vf;
                            sumsq[c] += vf * vf;
                            peak = peak.max(v.abs());
                            let pos = v >= 0.0;
                            if let Some(p) = prev_pos[c] {
                                if p != pos {
                                    zc[c] += 1;
                                }
                            }
                            prev_pos[c] = Some(pos);
                        }
                        if ch == 2 {
                            cross += frame[0] as f64 * frame[1] as f64;
                        }
                    }
                    let mean = [sum[0] / len as f64, sum[1] / len as f64];
                    let rms = [
                        (sumsq[0] / len as f64).sqrt(),
                        (sumsq[1] / len as f64).sqrt(),
                    ];
                    let native_rate =
                        crate::sample_edit::sample_native_rate(s.rel_note, s.finetune).max(1.0);
                    let secs = len as f32 / native_rate;
                    let sname: String = s.name.chars().take(15).collect();
                    f.text_lim(
                        ix,
                        cy,
                        &format!(
                            "SMP {:02X}  '{}'  INS {:02X}",
                            app.selected_sample, sname, ins_num
                        ),
                        YELLOW,
                        lw,
                    );
                    f.text_lim(
                        ix,
                        cy + 14,
                        &format!(
                            "FRAMES {}  {} @ C-4  {}",
                            len,
                            short_time(secs),
                            if ch == 2 { "STEREO" } else { "MONO" }
                        ),
                        LGRAY,
                        lw,
                    );
                    if ch == 2 {
                        let corr = if rms[0] > 1e-9 && rms[1] > 1e-9 {
                            cross / len as f64 / (rms[0] * rms[1])
                        } else {
                            0.0
                        };
                        f.text_lim(
                            ix,
                            cy + 28,
                            &format!("PEAK {:.2}  RMS L {:.3} R {:.3}", peak, rms[0], rms[1]),
                            LGRAY,
                            lw,
                        );
                        f.text_lim(
                            ix,
                            cy + 42,
                            &format!("DC {:+.3}/{:+.3}  CORR {:+.2}", mean[0], mean[1], corr),
                            LGRAY,
                            lw,
                        );
                    } else {
                        f.text_lim(
                            ix,
                            cy + 28,
                            &format!("PEAK {:.2}  RMS {:.3}  DC {:+.4}", peak, rms[0], mean[0]),
                            LGRAY,
                            lw,
                        );
                        f.text_lim(
                            ix,
                            cy + 42,
                            &format!("ZERO CROSSINGS {}  CH {}", zc[0], ch),
                            LGRAY,
                            lw,
                        );
                    }
                    f.text_lim(
                        ix,
                        cy + 56,
                        &format!(
                            "VOL {} FIN {:02X}h PAN {} REL {} BITS {}",
                            s.volume, s.finetune as u8, s.panning, s.rel_note, s.bits
                        ),
                        LGRAY,
                        lw,
                    );

                    let loop_line = if s.loop_type == LoopType::None {
                        "LOOP OFF".to_string()
                    } else {
                        let end = s.loop_start.saturating_add(s.loop_length);
                        format!(
                            "LOOP {}  {}+{} (end {})",
                            s.loop_type.label(),
                            s.loop_start,
                            s.loop_length,
                            end
                        )
                    };
                    f.text_lim(rx, cy, &loop_line, LCYAN, rw);
                    let sel_line = match app.wave_sel.filter(|(a, b)| b > a && *b <= len) {
                        Some((a, b)) => format!(
                            "SEL {}..{}  {} fr ({:.1}%)",
                            a,
                            b,
                            b - a,
                            (b - a) as f32 * 100.0 / len as f32
                        ),
                        None => "SELECTION none (drag waveform)".to_string(),
                    };
                    f.text_lim(rx, cy + 14, &sel_line, LGREEN, rw);
                    let (vs, ve) = app.sample_view_range(len);
                    f.text_lim(
                        rx,
                        cy + 28,
                        &format!("VIEW {}..{}  ZOOM {}x", vs, ve, app.sample_zoom.max(1)),
                        LGRAY,
                        rw,
                    );
                    f.text_lim(
                        rx,
                        cy + 42,
                        "Wheel scroll  Shift+Wheel zoom  +/- zoom",
                        0x6688AA,
                        rw,
                    );
                    f.text_lim(
                        rx,
                        cy + 56,
                        "0 fit  [ ] scroll  PgUp/PgDn tabs",
                        0x6688AA,
                        rw,
                    );
                }
                Some(_) => {
                    f.text(ix, cy, "Sample is empty. Use New or Import.", DGRAY);
                    f.text(
                        ix,
                        cy + 16,
                        "Record, Render or Import audio from the header.",
                        0x6688AA,
                    );
                }
                None => {
                    f.text(
                        ix,
                        cy,
                        "No sample selected. Use F3 Layers (Import or New) to create a layer.",
                        DGRAY,
                    );
                    f.text(
                        ix,
                        cy + 16,
                        "Record or Render from the header creates a new sample.",
                        0x6688AA,
                    );
                }
            }
        }
    }
}
