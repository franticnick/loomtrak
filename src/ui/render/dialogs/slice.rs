//! Sample Slice modal: waveform marker preview, mode controls, destination
//! and GRID options.

use super::*;

fn stepper(
    f: &mut Frame,
    spots: &mut Vec<Hotspot>,
    x: i32,
    y: i32,
    label: &str,
    value: &str,
    value_w: i32,
    minus: Action,
    plus: Action,
) -> i32 {
    f.text(x, y + 5, label, LBLUE);
    let mx = x + label.chars().count() as i32 * 8 + 6;
    f.button(mx, y, 22, 18, "-", WHITE, 0x000044, false);
    spot(spots, mx, y, 22, 18, minus);
    let vx = mx + 24;
    f.fill(vx, y, value_w, 18, 0x000008);
    f.rect(vx, y, value_w, 18, YELLOW);
    let chars = value.chars().count() as i32;
    f.text(vx + (value_w - chars * 8) / 2, y + 5, value, YELLOW);
    let px = vx + value_w + 2;
    f.button(px, y, 22, 18, "+", WHITE, 0x000044, false);
    spot(spots, px, y, 22, 18, plus);
    px + 22
}

pub(in crate::ui::render) fn draw_sample_slice_modal(
    f: &mut Frame,
    eng: &Engine,
    app: &App,
    state: &SampleSliceState,
    spots: &mut Vec<Hotspot>,
) {
    let (x, y, w, h) = slice_modal_rect();
    modal_frame(f, spots, x, y, w, h, "SLICE SAMPLE");

    let smp = eng
        .module
        .instruments
        .get(state.slot)
        .and_then(|ins| ins.samples.get(state.sample));
    let frames = smp.map(|s| s.frames()).unwrap_or(0);
    let preview_pos = eng.preview_sample_pos((state.slot + 1) as u8, state.sample);
    let playing_slice = if preview_pos.is_some() {
        app.slice_preview.map(|p| p.slice)
    } else {
        None
    };
    let region_frames = state.region_end.saturating_sub(state.region_start);
    let native_rate = smp
        .map(|s| crate::sample_edit::sample_native_rate(s.rel_note, s.finetune))
        .unwrap_or(8363.0)
        .max(1.0);
    let secs = region_frames as f32 / native_rate;
    let src_info = match smp {
        Some(s) => {
            let name: String = s.name.chars().take(20).collect();
            format!(
                "SRC I{:02X}  '{}'  {} fr  |  REGION {}..{} ({:.2}s)",
                state.slot + 1,
                name,
                frames,
                state.region_start,
                state.region_end,
                secs
            )
        }
        None => "SOURCE SAMPLE UNAVAILABLE".to_string(),
    };
    f.text_lim(x + 14, y + 23, &src_info, LGRAY, ((w - 28) / 8) as usize);

    // ---- Waveform preview + slice audition bar + markers -------------------
    let (wx, wy, ww, wh) = slice_wave_rect();
    let strip_y = wy + 1;
    let strip_h = SLICE_AUDITION_STRIP_H - 1;
    let body_y = wy + SLICE_AUDITION_STRIP_H;
    let body_h = wh - SLICE_AUDITION_STRIP_H - 1;
    f.fill(wx, wy, ww, wh, 0x000810);
    f.rect(wx, wy, ww, wh, PANEL_LINE);
    if let Some(s) = smp {
        let len = s.frames();
        if len > 0 {
            let region = (state.region_start.min(len), state.region_end.min(len));
            draw_waveform_pcm(
                f,
                wx + 1,
                body_y,
                ww - 2,
                body_h,
                &s.data,
                None,
                Some(region),
                LCYAN,
                true,
            );
            let range_x = |frame: usize| -> i32 {
                sample_to_px(frame.min(len), len, wx + 1, ww - 2).clamp(wx + 1, wx + ww - 2)
            };
            // Regions skipped after removing slices are shaded so the
            // remaining (renumbered) slices are obvious.
            let mut gaps: Vec<(usize, usize)> = Vec::new();
            if state.slices_customized && state.slices.len() >= 2 {
                let mut cursor = region.0;
                for &(a, b) in &state.slices {
                    let a = a.clamp(region.0, region.1);
                    let b = b.clamp(region.0, region.1);
                    if a > cursor {
                        gaps.push((cursor, a));
                    }
                    cursor = cursor.max(b);
                }
                if cursor < region.1 {
                    gaps.push((cursor, region.1));
                }
            }
            for &(a, b) in &gaps {
                let x0 = range_x(a);
                let x1 = range_x(b);
                if x1 <= x0 {
                    continue;
                }
                let gw = x1 - x0;
                f.fill(x0, body_y, gw, body_h, 0x080A10);
                f.rect(x0, body_y, gw, body_h, 0x223344);
                if gw >= 60 {
                    f.text_center((x0 + x1) / 2, body_y + body_h / 2 - 4, "REMOVED", 0x6688AA);
                }
            }
            // Region edges.
            for edge in [region.0, region.1] {
                let px = range_x(edge);
                f.vline(px, body_y, body_h, LGREEN);
            }
            // Active slice boundaries (manual markers keep their yellow dots).
            let interior = state.bounds.len().saturating_sub(2);
            for &(a, b) in &state.slices {
                for edge in [a, b] {
                    if edge <= region.0 || edge >= region.1 {
                        continue;
                    }
                    let px = range_x(edge);
                    let marker_col = if state.mode == SliceModeUi::Manual {
                        WHITE
                    } else {
                        LCYAN
                    };
                    f.vline(px, body_y, body_h, marker_col);
                    if state.mode == SliceModeUi::Manual {
                        f.fill(px - 2, body_y, 5, 5, YELLOW);
                    }
                }
            }
            // Selected slice edges.
            if let Some(&(sa, sb)) = state.selected_slice.and_then(|i| state.slices.get(i)) {
                for edge in [sa, sb] {
                    let px = range_x(edge);
                    if px > wx && px < wx + ww - 1 {
                        f.vline(px, body_y, body_h, YELLOW);
                    }
                }
            }
            // Clickable slice bar strip: each active segment auditions its
            // slice; removed gaps stay dark and unnumbered.
            let count = state.slices.len();
            if count >= 2 {
                for &(a, b) in &gaps {
                    let x0 = range_x(a);
                    let x1 = range_x(b);
                    if x1 <= x0 {
                        continue;
                    }
                    let gw = (x1 - x0 - 1).max(1);
                    f.fill(x0, strip_y, gw, strip_h, 0x020306);
                    f.rect(x0, strip_y, gw, strip_h, 0x223344);
                    if gw >= 24 {
                        f.text_center((x0 + x1) / 2, strip_y + 2, "X", 0x6688AA);
                    }
                }
                for (i, &(a, b)) in state.slices.iter().enumerate() {
                    let x0 = range_x(a);
                    let x1 = range_x(b);
                    if x1 <= x0 {
                        continue;
                    }
                    let active = playing_slice == Some(i);
                    let selected = state.selected_slice == Some(i);
                    let (bg, border, fg) = if active {
                        (
                            0x1B4076,
                            if selected { WHITE } else { YELLOW },
                            if selected { WHITE } else { YELLOW },
                        )
                    } else if selected {
                        (0x24365C, WHITE, WHITE)
                    } else if i % 2 == 0 {
                        (0x0A182C, 0x25507A, LBLUE)
                    } else {
                        (0x081322, 0x1D3C5C, LBLUE)
                    };
                    let seg_w = (x1 - x0 - 1).max(1);
                    f.fill(x0, strip_y, seg_w, strip_h, bg);
                    f.rect(x0, strip_y, seg_w, strip_h, border);
                    let label = format!("{}", i + 1);
                    if seg_w >= label.len() as i32 * 8 + 4 {
                        f.text_center((x0 + x1) / 2, strip_y + 2, &label, fg);
                    }
                }
            }
            // Live slice preview playhead in the waveform body.
            if let Some(pos) = preview_pos {
                let frame = pos.max(0.0).round() as usize;
                let px = sample_to_px(frame.min(len.saturating_sub(1)), len, wx + 1, ww - 2);
                f.vline(px, body_y, body_h, YELLOW);
                f.vline(px + 1, body_y, body_h, 0xFFFF88);
            }
            if state.mode == SliceModeUi::Manual && interior == 0 {
                f.text(
                    wx + 6,
                    body_y + body_h - 12,
                    "CLICK WAVEFORM TO ADD A MARKER",
                    YELLOW,
                );
            }
        } else {
            f.text_center(wx + ww / 2, body_y + body_h / 2, "SAMPLE IS EMPTY", DGRAY);
        }
    } else {
        f.text_center(
            wx + ww / 2,
            body_y + body_h / 2,
            "SAMPLE UNAVAILABLE",
            DGRAY,
        );
    }

    // ---- Mode row ----------------------------------------------------------
    let my = y + 166;
    let gap = 6;
    let bw = (w - 28 - gap * 3) / 4;
    for (i, mode) in SliceModeUi::ALL.iter().enumerate() {
        let bx = x + 14 + i as i32 * (bw + gap);
        let active = state.mode == *mode;
        f.button(
            bx,
            my,
            bw,
            18,
            mode.label(),
            if active { YELLOW } else { LGRAY },
            0x000044,
            active,
        );
        spot(spots, bx, my, bw, 18, Action::SliceMode(i));
    }

    // ---- Mode parameters ---------------------------------------------------
    let py = y + 204;
    let hint = match state.mode {
        SliceModeUi::Transient => {
            let min = crate::sample_edit::TRANSIENT_SENSITIVITY_MIN;
            let max = crate::sample_edit::TRANSIENT_SENSITIVITY_MAX;
            let sens = state.sensitivity.clamp(min, max);
            let frac = (sens - min) / (max - min);
            let readout = format!("{:.1}", sens);
            let (kcx, kcy) = slice_sensitivity_knob_center();
            draw_rotary_knob(
                f,
                kcx,
                kcy,
                SLICE_SENS_KNOB_R,
                frac,
                "SENSITIVITY",
                &readout,
                YELLOW,
                true,
            );
            let (kx, ky, kw, kh) = slice_sensitivity_knob_rect();
            spot(spots, kx, ky, kw, kh, Action::SliceSensitivityKnob);

            let maxs = format!("{}", state.max_slices);
            let next = stepper(
                f,
                spots,
                x + 150,
                py,
                "MAX SLICES",
                &maxs,
                34,
                Action::SliceMaxSlices(-1),
                Action::SliceMaxSlices(1),
            );
            f.text(next + 18, py + 5, "2-16 slices", LGRAY);
            "Drag/wheel SENSITIVITY (1.0 strongest .. 9.0 quiet hits). MAX SLICES caps split (2-16)."
        }
        SliceModeUi::Grid => {
            let idx = state.grid_div.min(SLICE_GRID_DIVS.len() - 1);
            let val = SLICE_GRID_DIVS[idx].0;
            let next = stepper(
                f,
                spots,
                x + 14,
                py,
                "GRID STEP",
                val,
                64,
                Action::SliceGridDiv(-1),
                Action::SliceGridDiv(1),
            );
            f.text(
                next + 18,
                py + 5,
                &format!("at song BPM {}", eng.module.bpm.max(1)),
                LGRAY,
            );
            "Slices on the song's beat grid (1/16 .. 1 BAR); step uses the sample's native rate."
        }
        SliceModeUi::Equal => {
            let parts = format!("{}", state.equal_parts);
            let _ = stepper(
                f,
                spots,
                x + 14,
                py,
                "PARTS",
                &parts,
                34,
                Action::SliceEqualParts(-1),
                Action::SliceEqualParts(1),
            );
            f.text(
                x + 14 + 46 + 6 + 24 + 34 + 2 + 22 + 20,
                py + 5,
                "equal-length slices",
                LGRAY,
            );
            "Splits the region into equal-length slices (2-16)."
        }
        SliceModeUi::Manual => {
            let markers = state.bounds.len().saturating_sub(2);
            f.text(x + 14, py + 5, &format!("MARKERS  {markers}"), LBLUE);
            f.text(
                x + 150,
                py + 5,
                &format!("slices {}  (max 16)", state.slices.len()),
                LGRAY,
            );
            "Click waveform to add marker; click near a marker to remove it. Del removes selected slice."
        }
    };
    f.text_lim(x + 14, y + 254, hint, 0x6688AA, ((w - 28) / 8) as usize);

    // Slice audition button (all modes): Space toggles the full sequence;
    // clicking a slice segment/cell auditions that slice alone.
    let can_preview = state.slices.len() >= 2;
    let previewing = app.slice_preview.is_some();
    let preview_label = if previewing {
        "STOP PREVIEW [Space]"
    } else {
        "PLAY SLICES [Space]"
    };
    let pb_w = 190;
    let pb_x = x + w - 14 - pb_w;
    f.button(
        pb_x,
        py,
        pb_w,
        18,
        preview_label,
        if previewing {
            YELLOW
        } else if can_preview {
            WHITE
        } else {
            DGRAY
        },
        0x000044,
        previewing,
    );
    spot(spots, pb_x, py, pb_w, 18, Action::SlicePreviewToggle);

    // ---- Options row -------------------------------------------------------
    let oy = y + 272;
    let region_label = if state.selection.is_some() {
        if state.use_selection {
            "REGION: SELECTION"
        } else {
            "REGION: WHOLE SAMPLE"
        }
    } else {
        "REGION: WHOLE SAMPLE"
    };
    let region_on = state.selection.is_some() && state.use_selection;
    let region_col = if state.selection.is_some() {
        if region_on {
            YELLOW
        } else {
            LGRAY
        }
    } else {
        DGRAY
    };
    f.button(
        x + 14,
        oy,
        190,
        18,
        region_label,
        region_col,
        0x000044,
        region_on,
    );
    spot(spots, x + 14, oy, 190, 18, Action::SliceToggleRegion);

    for (i, (label, on, action)) in [
        ("NORMALIZE", state.normalize, Action::SliceToggleNormalize),
        ("ZERO-SNAP", state.zero_snap, Action::SliceToggleZeroSnap),
        ("EDGE FADE", state.edge_fade, Action::SliceToggleEdgeFade),
    ]
    .into_iter()
    .enumerate()
    {
        let bx = x + 210 + i as i32 * 126;
        f.button(
            bx,
            oy,
            120,
            18,
            label,
            if on { YELLOW } else { LGRAY },
            0x000044,
            on,
        );
        spot(spots, bx, oy, 120, 18, action);
    }
    let selected_valid = state.selected_slice.is_some_and(|i| i < state.slices.len());
    let can_remove = selected_valid && state.slices.len() > 2;
    let remove_x = x + 590;
    f.button(
        remove_x,
        oy,
        156,
        18,
        "REMOVE SLICE [Del]",
        if can_remove { WHITE } else { DGRAY },
        0x000044,
        false,
    );
    spot(spots, remove_x, oy, 156, 18, Action::SliceRemove);

    // ---- Destination -------------------------------------------------------
    f.text(x + 14, y + 300, "DESTINATION", LBLUE);
    f.hline(x + 106, y + 304, w - 120, PANEL_LINE_DIM);
    let dy = y + 312;
    let group = state.destination == SliceDestinationUi::InstrumentGroup;
    let dest_buttons: [(SliceDestinationUi, i32, i32); 3] = [
        (SliceDestinationUi::MergedInstrument, 14, 170),
        (SliceDestinationUi::InstrumentGroup, 190, 170),
        (SliceDestinationUi::LayersInInstrument, 366, 194),
    ];
    for (dest, bx, bw) in dest_buttons {
        let selected = state.destination == dest;
        f.button(
            x + bx,
            dy,
            bw,
            18,
            dest.label(),
            if selected { YELLOW } else { LGRAY },
            0x000044,
            selected,
        );
        spot(
            spots,
            x + bx,
            dy,
            bw,
            18,
            Action::SliceDestination(dest.index()),
        );
    }
    let grid_on = group && state.create_grid;
    let grid_col = if !group {
        DGRAY
    } else if grid_on {
        YELLOW
    } else {
        LGRAY
    };
    f.button(
        x + 566,
        dy,
        180,
        18,
        "CREATE GRID",
        grid_col,
        0x000044,
        grid_on,
    );
    spot(spots, x + 566, dy, 180, 18, Action::SliceToggleCreateGrid);

    // ---- Plan summary / error --------------------------------------------
    let msg_col = if state.valid { LGREEN } else { LRED };
    let lines = wrap_text(&state.message, ((w - 28) / 8) as usize);
    for (i, line) in lines.iter().take(2).enumerate() {
        f.text_lim(
            x + 14,
            y + 342 + i as i32 * 12,
            line,
            msg_col,
            ((w - 28) / 8) as usize,
        );
    }

    // ---- Keyboard hints ----------------------------------------------------
    f.text_lim(
        x + 14,
        y + 370,
        "1-4/Tab mode  Left/Right ±0.1  Up/Down max  R region  N normalize  Z zero-snap  F fade",
        0x6688AA,
        ((w - 28) / 8) as usize,
    );
    f.text_lim(
        x + 14,
        y + 382,
        "D destination  G create GRID  Del remove slice  Manual: markers  Enter slice  Esc cancel",
        0x6688AA,
        ((w - 28) / 8) as usize,
    );

    // ---- Actions -----------------------------------------------------------
    let by = y + h - 38;
    let apply_label = match (state.destination, state.create_grid) {
        (SliceDestinationUi::MergedInstrument, _) => "SLICE TO INSTRUMENT [Enter]",
        (SliceDestinationUi::InstrumentGroup, true) => "SLICE -> GROUP + GRID [Enter]",
        (SliceDestinationUi::InstrumentGroup, false) => "SLICE -> GROUP [Enter]",
        (SliceDestinationUi::LayersInInstrument, _) => "SLICE INTO LAYERS [Enter]",
    };
    let ax = x + w / 2 - 160;
    f.button(
        ax,
        by,
        320,
        22,
        apply_label,
        if state.valid { LGREEN } else { DGRAY },
        0x000044,
        state.valid,
    );
    spot(spots, ax, by, 320, 22, Action::SliceConfirm);
    f.button(
        x + w - 118,
        by,
        104,
        22,
        "CANCEL [Esc]",
        LGRAY,
        0x000044,
        false,
    );
    spot(spots, x + w - 118, by, 104, 22, Action::SliceCancel);
}
