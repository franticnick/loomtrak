//! Live Jam clip & stem launcher (Tier 1–3).
//!
//! - Color-coded clip tiles with live progress bar, `IN Xr` quantize countdown,
//!   override badge (`*`), and active-channel dots.
//! - Top control strip: `CLIPS`/`STEMS` view toggle, Launch Quantize
//!   (`PAT`/`16r`/`32r`/`NOW`), `LOOP`/`SEQ` auto-chain, and Capture Performance
//!   (`CAP` + `APPLY`/`CLR`).
//! - `STEMS` mode: scene × channel live mute/launch matrix with VU indicators.
//! - Right `JAM` panel: transport, paging, scale lock, and clickable 2×4 pad
//!   strip in the active scale.

use super::*;

pub(super) fn draw_jam(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    let total = module.orders.len();
    let playing_jam = eng.playing && eng.mode == PlayMode::Jam;
    let queued = if playing_jam {
        eng.queued_jam_order
    } else {
        None
    };
    let playing_pat = if playing_jam {
        module.pattern_for_order(eng.song_pos)
    } else {
        0
    };
    let playing_rows = if playing_jam {
        module.pattern_at(playing_pat).map(|p| p.rows).unwrap_or(64)
    } else {
        64
    };
    let rows_left = if playing_jam && queued.is_some() {
        Some(app.jam_quantize.rows_until_switch(eng.row, playing_rows))
    } else {
        None
    };

    // ---- Top performance toolbar (y = 146..162) -------------------------
    let ty = 147;
    let th = 14;
    let mut tx = 6;
    let view_lbl = if app.jam_stems_mode { "STEMS" } else { "CLIPS" };
    f.button(
        tx,
        ty,
        52,
        th,
        view_lbl,
        LCYAN,
        0x001C30,
        app.jam_stems_mode,
    );
    spot(spots, tx, ty, 52, th, Action::JamViewToggle);
    tx += 56;

    let q_lbl = format!("Q:{}", app.jam_quantize.label());
    f.button(
        tx,
        ty,
        52,
        th,
        &q_lbl,
        YELLOW,
        0x161E34,
        app.jam_quantize != crate::engine::JamQuantize::Pattern,
    );
    spot(spots, tx, ty, 52, th, Action::JamQuantizeCycle);
    tx += 56;

    let chain_lbl = if app.jam_auto_chain { "SEQ" } else { "LOOP" };
    f.button(
        tx,
        ty,
        44,
        th,
        chain_lbl,
        if app.jam_auto_chain { LGREEN } else { LGRAY },
        if app.jam_auto_chain {
            0x082A14
        } else {
            0x000044
        },
        app.jam_auto_chain,
    );
    spot(spots, tx, ty, 44, th, Action::JamAutoChainToggle);
    tx += 48;

    let cap_lbl = if app.jam_capture {
        format!("CAP {}", app.jam_captured.len())
    } else if !app.jam_captured.is_empty() {
        format!("REC({})", app.jam_captured.len())
    } else {
        "CAP".to_string()
    };
    let cap_w = (cap_lbl.chars().count() as i32 * 8 + 10).max(40);
    f.button(
        tx,
        ty,
        cap_w,
        th,
        &cap_lbl,
        if app.jam_capture { LRED } else { LGRAY },
        if app.jam_capture { 0x440000 } else { 0x000044 },
        app.jam_capture,
    );
    spot(spots, tx, ty, cap_w, th, Action::JamCaptureToggle);
    tx += cap_w + 4;

    if !app.jam_captured.is_empty() {
        f.button(tx, ty, 52, th, "APPLY", LGREEN, 0x0A2E14, true);
        spot(spots, tx, ty, 52, th, Action::JamCaptureCommit);
        tx += 56;
        f.button(tx, ty, 36, th, "CLR", LGRAY, 0x000044, false);
        spot(spots, tx, ty, 36, th, Action::JamCaptureClear);
        tx += 40;
    }

    if app.jam_stems_mode && tx + 52 < JAM_PANEL_X - 4 {
        f.button(tx, ty, 52, th, "ALL ON", LCYAN, 0x001830, false);
        spot(spots, tx, ty, 52, th, Action::JamUnmuteAll);
    }

    // ---- Main area: CLIPS grid or STEMS matrix --------------------------
    if app.jam_stems_mode {
        draw_jam_stems(f, app, eng, module, playing_jam, queued, rows_left, spots);
    } else {
        draw_jam_clips(
            f,
            app,
            eng,
            module,
            playing_jam,
            queued,
            playing_rows,
            rows_left,
            spots,
        );
    }

    // ---- Footer hint ----------------------------------------------------
    if app.jam_stems_mode {
        f.text_lim(
            8,
            498,
            "STEMS: scene=queue, Shift=now; cell=mute stem; Tab=CLIPS",
            0x6688AA,
            68,
        );
    } else {
        f.text_lim(
            8,
            498,
            "Ctrl+1-0 clip (+Shift now)  +Q quant  +C seq  +R cap  Tab=STEMS",
            0x6688AA,
            68,
        );
    }
    f.text_lim(
        8,
        509,
        "Piano keys & pads preview notes in the locked scale.",
        0x557799,
        68,
    );

    // ---- Right control panel --------------------------------------------
    let pages = app.jam_page_count(total.max(1));
    let page = app.jam_page.min(pages - 1);
    let px = JAM_PANEL_X;
    let py = JAM_PANEL_Y;
    let pw = JAM_PANEL_W;
    let ph = JAM_PANEL_H;
    f.panel(px, py, pw, ph, "JAM", YELLOW);
    let ix = px + 6;
    let iw = pw - 12;

    let (state_txt, state_col) = if playing_jam {
        ("PLAY", YELLOW)
    } else if eng.playing {
        ("OTHER", LGRAY)
    } else {
        ("STOP", LGRAY)
    };
    draw_parts_owned(
        f,
        ix,
        py + 12,
        &[("STATE ".into(), DGRAY), (state_txt.into(), state_col)],
    );
    let focus = if playing_jam {
        eng.song_pos
    } else {
        app.selected_order
    };
    let focus = focus.min(total.saturating_sub(1));
    let focus_pat = module.pattern_for_order(focus);
    draw_parts_owned(
        f,
        ix,
        py + 23,
        &[
            ("CLIP ".into(), DGRAY),
            (format!("{:02X} P{:02X}", focus, focus_pat), LCYAN),
        ],
    );
    let next_txt = match (queued, rows_left) {
        (Some(o), Some(left)) => format!("{:02X} ({}r)", o, left),
        (Some(o), None) => format!("{:02X}", o),
        (None, _) => "--".to_string(),
    };
    draw_parts_owned(
        f,
        ix,
        py + 34,
        &[
            ("NEXT ".into(), DGRAY),
            (next_txt, if queued.is_some() { YELLOW } else { DGRAY }),
        ],
    );

    f.button(ix, py + 48, 50, 16, "PLAY", WHITE, 0x000066, playing_jam);
    spot(spots, ix, py + 48, 50, 16, Action::JamPlaySelected);
    f.button(
        ix + 54,
        py + 48,
        iw - 54,
        16,
        "STOP",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, ix + 54, py + 48, iw - 54, 16, Action::Stop);

    f.text(ix, py + 72, &format!("PAGE {}/{}", page + 1, pages), DGRAY);
    f.button(ix, py + 82, 50, 16, "<<", WHITE, 0x000066, false);
    spot(spots, ix, py + 82, 50, 16, Action::JamPagePrev);
    f.button(ix + 54, py + 82, iw - 54, 16, ">>", WHITE, 0x000066, false);
    spot(spots, ix + 54, py + 82, iw - 54, 16, Action::JamPageNext);

    let scale_idx = module.scale_idx();
    let root_pc = module.scale_root_pc();
    let scale_lock = module.scale_lock;
    let scale_snaps = module.scale_snaps();
    f.text(ix, py + 108, "SCALE LOCK", LBLUE);
    f.button(ix, py + 118, 50, 14, "LOCK", LGRAY, 0x000066, scale_lock);
    spot(spots, ix, py + 118, 50, 14, Action::JamScaleLockToggle);
    let root_name = JAM_ROOT_NAMES[root_pc as usize];
    f.button(ix + 54, py + 118, 14, 14, "<", LGRAY, 0x000066, false);
    spot(spots, ix + 54, py + 118, 14, 14, Action::JamRootStep(-1));
    f.fill(ix + 69, py + 118, 26, 14, 0x000008);
    f.rect(ix + 69, py + 118, 26, 14, PANEL_LINE_DIM);
    f.text_center(ix + 82, py + 121, root_name, YELLOW);
    spot(spots, ix + 69, py + 118, 26, 14, Action::JamRootCycle);
    f.button(ix + 96, py + 118, 14, 14, ">", LGRAY, 0x000066, false);
    spot(spots, ix + 96, py + 118, 14, 14, Action::JamRootStep(1));

    let scale_name = module.scale_name();
    let scale_label = format!(
        "{} {}",
        take_chars(&scale_name, 10),
        if app.jam_scale_menu_open && app.scale_menu_anchor == Some(ScaleMenuAnchor::Jam) {
            "^"
        } else {
            "v"
        }
    );
    f.button(ix, py + 138, iw, 14, &scale_label, WHITE, 0x000066, true);
    spot(
        spots,
        ix,
        py + 138,
        iw,
        14,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Jam),
    );

    let (note_txt, note_col) = match app.jam_last_note {
        Some(n) if n > 0 && n < NOTE_OFF => (note_to_string(n), YELLOW),
        _ => ("---".to_string(), DGRAY),
    };
    draw_parts_owned(
        f,
        ix,
        py + 162,
        &[("NOTE ".into(), DGRAY), (note_txt, note_col)],
    );

    let intervals = if scale_snaps {
        module.scale_intervals_at(scale_idx)
    } else {
        JAM_SCALES[0].1.to_vec()
    };
    let pad_count = intervals.len().max(1);
    // Clickable 2-column pad strip showing the exact notes of the active scale
    // (or all 12 chromatic notes when unlocked / Chromatic).
    f.hline(ix, py + 178, iw, PANEL_LINE_DIM);
    f.text(
        ix,
        py + 184,
        &if scale_snaps {
            format!("SCALE PADS {pad_count}")
        } else {
            format!("FREE PADS {pad_count}")
        },
        if scale_snaps { LBLUE } else { DGRAY },
    );
    let max_offset = intervals.iter().copied().max().unwrap_or(0);
    let mut base_note = 1 + (app.octave.clamp(1, 6) as i32) * 12 + root_pc as i32;
    while base_note + max_offset > 96 && base_note > 12 {
        base_note -= 12;
    }
    let rows = pad_count.div_ceil(2) as i32;
    let gap = if rows <= 4 { 4 } else { 3 };
    let avail_h = (ph - 18) - 198;
    let pad_w = (iw - 4) / 2;
    let pad_h = ((avail_h - (rows - 1) * gap) / rows).clamp(16, 26);
    for (pi, &semi) in intervals.iter().enumerate() {
        let note = (base_note + semi).clamp(1, 96) as u8;
        let col = (pi % 2) as i32;
        let row = (pi / 2) as i32;
        let bx = ix + col * (pad_w + 4);
        let by = py + 198 + row * (pad_h + gap);
        let active = app.jam_last_note == Some(note);
        let bg = if active {
            0x2A3810
        } else if pi == 0 {
            0x0E2438
        } else {
            0x0A1424
        };
        let border = if active {
            YELLOW
        } else if pi == 0 {
            if scale_snaps {
                LCYAN
            } else {
                PANEL_LINE_DIM
            }
        } else {
            PANEL_LINE_DIM
        };
        f.fill(bx, by, pad_w, pad_h, bg);
        f.rect(bx, by, pad_w, pad_h, border);
        f.text_center(
            bx + pad_w / 2,
            by + (pad_h - 8) / 2,
            &note_to_string(note),
            if active { YELLOW } else { WHITE },
        );
        spot(spots, bx, by, pad_w, pad_h, Action::JamPadNote(note));
    }

    if !app.jam_captured.is_empty() {
        let mut seq_txt = String::new();
        for (i, &s) in app.jam_captured.iter().rev().take(4).rev().enumerate() {
            if i > 0 {
                seq_txt.push('>');
            }
            seq_txt.push_str(&format!("{:02X}", s));
        }
        f.text_lim(ix, py + ph - 14, &seq_txt, LGREEN, 13);
    }

    if app.jam_scale_menu_open && app.scale_menu_anchor == Some(ScaleMenuAnchor::Jam) {
        draw_scale_menu(f, app, module, ScaleMenuAnchor::Jam, None, spots);
    }
}

fn slot_has_override(module: &Module, slot: usize) -> bool {
    (0..module.channels.max(1)).any(|ch| !matches!(module.lane_ref(slot, ch), LaneRef::Primary))
}

fn channel_has_notes_in_slot(module: &Module, slot: usize, ch: usize) -> bool {
    let pat_idx = match module.lane_ref(slot, ch) {
        LaneRef::Primary => module.pattern_for_order(slot),
        LaneRef::Pattern(p) => p as usize,
        LaneRef::Off => return false,
    };
    let Some(pat) = module.pattern_at(pat_idx) else {
        return false;
    };
    (0..pat.rows).any(|r| {
        let c = pat.get(r, ch, module.channels);
        c.note > 0 && c.note < NOTE_OFF
    })
}

fn draw_jam_clips(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    module: &Module,
    playing_jam: bool,
    queued: Option<usize>,
    playing_rows: usize,
    rows_left: Option<usize>,
    spots: &mut Vec<Hotspot>,
) {
    let total = module.orders.len();
    let pages = app.jam_page_count(total.max(1));
    let page = app.jam_page.min(pages - 1);
    let ch_count = module.channels.max(1).min(12);

    for idx in 0..JAM_PER_PAGE {
        let oi = page * JAM_PER_PAGE + idx;
        if oi >= total {
            break;
        }
        let col = idx % JAM_COLS;
        let row = idx / JAM_COLS;
        let x = JAM_GRID_X + col as i32 * (JAM_CELL_W + JAM_GAP_X);
        let y = JAM_GRID_Y + row as i32 * (JAM_CELL_H + JAM_GAP_Y);
        let pat_idx = module.pattern_for_order(oi);
        let pat_col = pattern_color(pat_idx);
        let rows = module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(0);
        let events = module.slot_event_count(oi);
        let has_ovr = slot_has_override(module, oi);
        let is_playing = playing_jam && eng.song_pos == oi;
        let is_queued = queued == Some(oi);
        let is_selected = app.selected_order == oi;
        let bg = if is_playing {
            PLAY_BG
        } else if is_queued {
            0x243C00
        } else if is_selected {
            CURSOR_BG
        } else {
            mix_rgb(DIM_BG, pat_col, 0.08)
        };
        f.fill(x, y, JAM_CELL_W, JAM_CELL_H, bg);
        let border = if is_playing {
            LRED
        } else if is_queued {
            YELLOW
        } else if is_selected {
            WHITE
        } else {
            mix_rgb(PANEL_LINE_DIM, pat_col, 0.55)
        };
        f.rect(x, y, JAM_CELL_W, JAM_CELL_H, border);
        // Color-coded left accent bar matching the pattern color.
        f.fill(x, y, 3, JAM_CELL_H, if is_playing { LRED } else { pat_col });
        let c1 = if is_playing {
            WHITE
        } else if is_queued || is_selected {
            YELLOW
        } else {
            pat_col
        };
        let ovr_mark = if has_ovr { "*" } else { " " };
        f.text(
            x + 6,
            y + 3,
            &format!("{:02X} P{:02X}{}", oi, pat_idx, ovr_mark),
            c1,
        );
        // Active-channel dot strip (top-right inside tile).
        let dot_x0 = x + JAM_CELL_W - 4 - ch_count as i32 * 4;
        for ch in 0..ch_count {
            let active = channel_has_notes_in_slot(module, oi, ch);
            let col_dot = if active {
                if is_playing && !eng.mute.get(ch).copied().unwrap_or(false) {
                    LGREEN
                } else {
                    mix_rgb(pat_col, WHITE, 0.25)
                }
            } else {
                0x1A2230
            };
            f.fill(dot_x0 + ch as i32 * 4, y + 5, 3, 4, col_dot);
        }
        let (line2, c2) = if is_playing {
            (format!("PLAY {:02X}/{:02X}", eng.row, playing_rows), YELLOW)
        } else if is_queued {
            match rows_left {
                Some(left) => (format!("NEXT IN {}r", left), YELLOW),
                None => ("QUEUED".to_string(), YELLOW),
            }
        } else {
            (format!("{}r {}ev", rows, events), LGRAY)
        };
        f.text_lim(x + 6, y + 14, &line2, c2, 15);
        // Live horizontal progress bar along bottom edge of playing clip.
        if is_playing && playing_rows > 0 {
            let inner_w = JAM_CELL_W - 4;
            let frac = (eng.row as f32 / playing_rows as f32).clamp(0.0, 1.0);
            let fill_w = (frac * inner_w as f32).round() as i32;
            f.fill(x + 3, y + JAM_CELL_H - 4, inner_w, 3, 0x0A0814);
            if fill_w > 0 {
                f.fill(x + 3, y + JAM_CELL_H - 4, fill_w, 3, YELLOW);
            }
        }
        spot(spots, x, y, JAM_CELL_W, JAM_CELL_H, Action::JamClip(oi));
    }
}

fn draw_jam_stems(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    module: &Module,
    playing_jam: bool,
    queued: Option<usize>,
    rows_left: Option<usize>,
    spots: &mut Vec<Hotspot>,
) {
    let total = module.orders.len();
    let channels = module.channels.max(1);
    let visible_ch = JAM_STEMS_COLS.min(channels);
    let ch_scroll = app.scroll_channel.min(channels.saturating_sub(visible_ch));
    let scroll = visible_scroll_offset(
        app.jam_stems_scroll,
        app.selected_order,
        total.max(1),
        JAM_STEMS_VISIBLE_ROWS,
    );
    let x0 = JAM_GRID_X;

    // Channel header row with clickable mute toggles & VU LED strip.
    f.fill(
        x0,
        JAM_STEMS_HEADER_Y,
        JAM_STEMS_GUTTER_W - 2,
        JAM_STEMS_HEADER_H,
        0x0A1424,
    );
    f.text(x0 + 6, JAM_STEMS_HEADER_Y + 5, "SCENE", LBLUE);
    for vc in 0..visible_ch {
        let ch = ch_scroll + vc;
        let cx = x0 + JAM_STEMS_GUTTER_W + vc as i32 * JAM_STEMS_COL_W;
        let muted = eng.mute.get(ch).copied().unwrap_or(false);
        let bg = if muted { 0x2A0A0A } else { 0x0E1E36 };
        let border = if muted { LRED } else { PANEL_LINE_DIM };
        f.fill(
            cx,
            JAM_STEMS_HEADER_Y,
            JAM_STEMS_COL_W - 2,
            JAM_STEMS_HEADER_H,
            bg,
        );
        f.rect(
            cx,
            JAM_STEMS_HEADER_Y,
            JAM_STEMS_COL_W - 2,
            JAM_STEMS_HEADER_H,
            border,
        );
        f.text(
            cx + 4,
            JAM_STEMS_HEADER_Y + 3,
            &format!("CH{:02}", ch + 1),
            if muted { LRED } else { LCYAN },
        );
        if muted {
            f.text(cx + 38, JAM_STEMS_HEADER_Y + 3, "M", LRED);
        } else if eng.playing {
            let lvl = eng.vu_l[ch].max(eng.vu_r[ch]).clamp(0.0, 1.0);
            let bar_w = (lvl * (JAM_STEMS_COL_W - 10) as f32).round() as i32;
            f.fill(
                cx + 4,
                JAM_STEMS_HEADER_Y + 13,
                JAM_STEMS_COL_W - 10,
                3,
                0x060C18,
            );
            if bar_w > 0 {
                f.fill(cx + 4, JAM_STEMS_HEADER_Y + 13, bar_w, 3, LGREEN);
            }
        }
        spot(
            spots,
            cx,
            JAM_STEMS_HEADER_Y,
            JAM_STEMS_COL_W - 2,
            JAM_STEMS_HEADER_H,
            Action::JamStemToggleMute(ch),
        );
    }

    // Scene × Channel matrix rows.
    for vr in 0..JAM_STEMS_VISIBLE_ROWS {
        let oi = scroll + vr;
        if oi >= total {
            break;
        }
        let ry = JAM_STEMS_ROWS_Y + vr as i32 * JAM_STEMS_ROW_H;
        let pat_idx = module.pattern_for_order(oi);
        let pat_col = pattern_color(pat_idx);
        let is_playing = playing_jam && eng.song_pos == oi;
        let is_queued = queued == Some(oi);
        let is_selected = app.selected_order == oi;
        let rows = module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64);

        // Scene launch gutter button.
        let gbg = if is_playing {
            PLAY_BG
        } else if is_queued {
            0x243C00
        } else if is_selected {
            CURSOR_BG
        } else {
            0x0A1424
        };
        f.fill(x0, ry, JAM_STEMS_GUTTER_W - 2, JAM_STEMS_ROW_H - 2, gbg);
        f.rect(
            x0,
            ry,
            JAM_STEMS_GUTTER_W - 2,
            JAM_STEMS_ROW_H - 2,
            if is_playing {
                LRED
            } else if is_queued {
                YELLOW
            } else {
                pat_col
            },
        );
        f.text(
            x0 + 4,
            ry + 3,
            &format!("{:02X} P{:02X}", oi, pat_idx),
            if is_playing || is_queued {
                YELLOW
            } else {
                pat_col
            },
        );
        let sub = if is_playing {
            format!("{:02X}/{:02X}", eng.row, rows)
        } else if is_queued {
            rows_left
                .map(|l| format!("IN {}r", l))
                .unwrap_or_else(|| "NEXT".into())
        } else {
            "PLAY".to_string()
        };
        f.text(
            x0 + 4,
            ry + 13,
            &sub,
            if is_playing || is_queued {
                YELLOW
            } else {
                DGRAY
            },
        );
        if is_playing && rows > 0 {
            let fill_w = ((eng.row as f32 / rows as f32).clamp(0.0, 1.0)
                * (JAM_STEMS_GUTTER_W - 4) as f32)
                .round() as i32;
            if fill_w > 0 {
                f.fill(x0 + 1, ry + JAM_STEMS_ROW_H - 5, fill_w, 2, YELLOW);
            }
        }
        spot(
            spots,
            x0,
            ry,
            JAM_STEMS_GUTTER_W - 2,
            JAM_STEMS_ROW_H - 2,
            Action::JamClip(oi),
        );

        // Stem cells.
        for vc in 0..visible_ch {
            let ch = ch_scroll + vc;
            let cx = x0 + JAM_STEMS_GUTTER_W + vc as i32 * JAM_STEMS_COL_W;
            let cw = JAM_STEMS_COL_W - 2;
            let ch_h = JAM_STEMS_ROW_H - 2;
            let lane_off = matches!(module.lane_ref(oi, ch), LaneRef::Off);
            let has_notes = !lane_off && channel_has_notes_in_slot(module, oi, ch);
            let muted = eng.mute.get(ch).copied().unwrap_or(false);
            let bg = if lane_off {
                0x0A0808
            } else if !has_notes {
                0x080E18
            } else if muted {
                0x1A1014
            } else if is_playing {
                mix_rgb(0x102218, pat_col, 0.35)
            } else {
                mix_rgb(0x0C1A28, pat_col, 0.20)
            };
            let border = if is_playing && has_notes && !muted {
                LGREEN
            } else if is_queued && has_notes {
                YELLOW
            } else if muted && has_notes {
                0x662222
            } else {
                PANEL_LINE_DIM
            };
            f.fill(cx, ry, cw, ch_h, bg);
            f.rect(cx, ry, cw, ch_h, border);
            if lane_off {
                f.text_center(cx + cw / 2, ry + 8, "OFF", 0x553333);
            } else if has_notes {
                let bar_col = if muted {
                    0x553333
                } else if is_playing {
                    LGREEN
                } else {
                    pat_col
                };
                f.fill(cx + 6, ry + 8, cw - 12, 8, bar_col);
                if muted {
                    f.text_center(cx + cw / 2, ry + 8, "MUTE", LRED);
                }
            }
            spot(spots, cx, ry, cw, ch_h, Action::JamStemLaunch(oi, ch));
        }
    }
}
