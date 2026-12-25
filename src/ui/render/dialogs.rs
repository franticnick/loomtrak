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
        Dialog::AudioMonitor => draw_audio_monitor_modal(f, eng, spots),
    }
}

pub(super) fn draw_audio_monitor_modal(f: &mut Frame, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let w = 600;
    let h = 300;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, "AUDIO MONITOR & LIMITER");

    // ---- Monitor --------------------------------------------------------
    f.text(x + 14, y + 24, "MONITOR", LBLUE);
    f.hline(x + 76, y + 28, w - 90, PANEL_LINE_DIM);

    let dsp = eng.dsp_load;
    f.text(x + 14, y + 38, "DSP LOAD", DGRAY);
    draw_audio_bar(f, x + 110, y + 38, 220, 10, dsp.min(1.0));
    let dsp_pct = (dsp * 100.0).min(999.0).round() as u32;
    let dsp_col = if dsp >= 0.85 {
        LRED
    } else if dsp >= 0.60 {
        YELLOW
    } else {
        LGREEN
    };
    f.text(x + 340, y + 39, &format!("{dsp_pct:>5}%"), dsp_col);
    f.text(x + 406, y + 39, "engine / buffer", 0x557799);

    let peak_db = eng.meter_peak_db();
    f.text(x + 14, y + 56, "PEAK dBFS", DGRAY);
    // Map -48..0 dBFS onto the meter width so quiet signals stay visible.
    let peak_frac = ((peak_db + 48.0) / 48.0).clamp(0.0, 1.0);
    draw_audio_bar(f, x + 110, y + 56, 220, 10, peak_frac);
    let peak_txt = if peak_db <= -99.0 {
        "  -inf".to_string()
    } else {
        format!("{peak_db:>6.1}")
    };
    f.text(
        x + 340,
        y + 57,
        &format!("{peak_txt} dBFS"),
        audio_peak_color(eng, peak_db),
    );
    f.text(x + 444, y + 57, "pre-limiter, held", 0x557799);

    // ---- Protection & counters -----------------------------------------
    f.text(x + 14, y + 80, "PROTECTION & COUNTERS", LBLUE);
    f.hline(x + 182, y + 84, w - 196, PANEL_LINE_DIM);

    let lim_on = eng.limiter_enabled();
    let reduction = eng.limiter_reduction_db();
    f.text(x + 14, y + 94, "LIMITER", DGRAY);
    f.text(
        x + 110,
        y + 94,
        if lim_on { "ON" } else { "OFF" },
        if lim_on { LGREEN } else { LRED },
    );
    f.text(x + 190, y + 94, "CEILING", DGRAY);
    f.text(
        x + 270,
        y + 94,
        &format!("{:.1} dBFS", eng.limiter_ceiling_db()),
        LGRAY,
    );
    f.text(x + 370, y + 94, "REDUCTION", DGRAY);
    f.text(
        x + 462,
        y + 94,
        &format!("{:.1} dB", reduction),
        if reduction >= 0.05 { YELLOW } else { DGRAY },
    );

    let lim_hits = eng.limiter_hits_display();
    let hard_clips = eng.hard_clip_frames_display();
    f.text(x + 14, y + 112, "LIMITER HITS", DGRAY);
    f.text_lim(
        x + 118,
        y + 112,
        &format!("{lim_hits} frames"),
        if lim_hits > 0 { YELLOW } else { LGRAY },
        26,
    );
    f.text(x + 344, y + 112, "HARD CLIPS", DGRAY);
    f.text_lim(
        x + 432,
        y + 112,
        &format!("{hard_clips} frames"),
        if hard_clips > 0 { LRED } else { LGRAY },
        19,
    );

    // ---- Settings -------------------------------------------------------
    f.text(x + 14, y + 130, "SETTINGS", LBLUE);
    f.hline(x + 84, y + 134, w - 98, PANEL_LINE_DIM);

    f.text(x + 14, y + 148, "LIMITER", DGRAY);
    f.button(
        x + 100,
        y + 144,
        54,
        16,
        if lim_on { "ON" } else { "OFF" },
        if lim_on { LGREEN } else { LRED },
        0x000044,
        lim_on,
    );
    spot(spots, x + 100, y + 144, 54, 16, Action::AudioToggleLimiter);
    f.text(
        x + 168,
        y + 148,
        "Transparent lookahead peak limiter",
        0x557799,
    );

    f.text(x + 14, y + 174, "CEILING", DGRAY);
    let labels = ["-0.2 dB", "-1 dB", "-3 dB", "-6 dB"];
    let active_preset = eng.limiter_ceiling_preset();
    for (i, label) in labels.iter().enumerate() {
        let bx = x + 100 + i as i32 * 82;
        f.button(
            bx,
            y + 170,
            78,
            16,
            label,
            WHITE,
            0x000044,
            i == active_preset,
        );
        spot(spots, bx, y + 170, 78, 16, Action::AudioSetCeiling(i));
    }
    f.text(x + 444, y + 174, "more headroom ->", 0x557799);

    f.text(
        x + 14,
        y + 200,
        &format!("MASTER {}%", eng.master_volume),
        if eng.master_volume > 100 {
            YELLOW
        } else {
            LGRAY
        },
    );
    f.button(x + 118, y + 196, 82, 16, "MSTR -5%", WHITE, 0x000044, false);
    spot(spots, x + 118, y + 196, 82, 16, Action::AudioLowerMaster);
    f.button(
        x + 208,
        y + 196,
        124,
        16,
        "RESET COUNTERS",
        WHITE,
        0x000044,
        false,
    );
    spot(spots, x + 208, y + 196, 124, 16, Action::AudioResetCounters);
    f.text(x + 342, y + 200, "explicit - no auto-gain", 0x557799);

    // ---- Advice + notes -------------------------------------------------
    let (warning, warn_col) = if eng.hard_clip_frames > 0 {
        (
            "HARD CLIPPING DETECTED - turn limiter ON or lower MSTR.",
            LRED,
        )
    } else if dsp >= 0.85 {
        (
            "HIGH DSP LOAD - audio may crackle; close apps or try --scale 1.",
            YELLOW,
        )
    } else if !lim_on {
        (
            "Limiter bypassed - output is hard-clamped at 0 dBFS.",
            YELLOW,
        )
    } else if eng.limiter_hits > 0 {
        (
            "Limiter is catching peaks - lower MSTR for more dynamics.",
            YELLOW,
        )
    } else {
        ("Headroom looks healthy - no clipping detected.", LGREEN)
    };
    f.text_lim(x + 14, y + 224, warning, warn_col, 71);

    f.text_lim(
        x + 14,
        y + 244,
        "DSP: engine render / buffer. PEAK: held pre-limiter, 8x/s refresh.",
        0x557799,
        71,
    );
    f.text_lim(
        x + 14,
        y + 254,
        "L: limiter-limited frames. C: hard-clipped frames when limiter is OFF.",
        0x557799,
        71,
    );

    f.text(
        x + 14,
        y + 276,
        "L toggle  Left/Right ceiling  M mstr -5%  R reset",
        0x446688,
    );
    f.button(
        x + w - 88,
        y + h - 26,
        74,
        16,
        "CLOSE",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, x + w - 88, y + h - 26, 74, 16, Action::AudioClose);
}

pub(super) fn draw_song_info_modal(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    spots: &mut Vec<Hotspot>,
) {
    let module = &eng.module;
    let w = 600;
    let h = 236;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, "SONG INFO");

    let label_x = x + 12;
    let val_x = x + 132;
    let val_chars = ((w - 144) / 8) as usize;
    let mut ly = y + 24;

    macro_rules! row {
        ($label:expr, $value:expr, $col:expr $(,)?) => {{
            f.text(label_x, ly, $label, DGRAY);
            f.text_lim(val_x, ly, $value, $col, val_chars);
            ly += 12;
        }};
    }

    let name = if module.name.is_empty() {
        "(untitled)".to_string()
    } else {
        module.name.clone()
    };
    row!("Name", &name, LCYAN);
    let tracker = if module.tracker.is_empty() {
        "(unspecified)"
    } else {
        module.tracker.as_str()
    };
    row!("Author/Tracker", tracker, WHITE);

    let format = source_format_label(module);
    row!("Format", format, LGRAY);
    if let Some(path) = &module.path {
        row!("Source", &path.display().to_string(), LCYAN);
        let size = std::fs::metadata(path)
            .map(|m| m.len())
            .map(|b| format!("{} bytes", b))
            .unwrap_or_else(|_| "(unavailable)".into());
        let state = if module.modified {
            "modified (unsaved changes)"
        } else {
            "saved"
        };
        row!("File", &format!("{}   -   {}", size, state), LGRAY);
    } else {
        row!("Source", "(not saved yet)", DGRAY);
        row!(
            "File",
            if module.modified {
                "unsaved changes"
            } else {
                "new module"
            },
            LGRAY,
        );
    }
    let folder_text = match (&module.path, app.song_folder_nav) {
        (Some(_), Some((idx, total))) if total > 1 => {
            format!("song {} of {}  (Ctrl+PgUp / Ctrl+PgDn)", idx + 1, total)
        }
        (Some(_), Some(_)) => "only song in this folder".to_string(),
        (Some(_), None) => "folder unavailable".to_string(),
        (None, _) => "(not saved yet)".to_string(),
    };
    row!("Folder", &folder_text, LGRAY);
    f.hline(label_x, ly + 2, w - 24, PANEL_LINE_DIM);
    ly += 10;

    let engine_col = if module.linear() { LCYAN } else { LGREEN };
    row!(
        "Engine",
        if module.linear() {
            "XM linear periods (XM-LIN)"
        } else {
            "ProTracker Amiga periods (PT-AMI)"
        },
        engine_col,
    );
    row!(
        "Timing",
        &format!(
            "{} channels  -  {} ticks/row  -  {} BPM",
            module.channels, module.speed, module.bpm
        ),
        LGRAY,
    );
    let mut used_pats: Vec<usize> = Vec::new();
    for &o in &module.orders {
        let p = o as usize;
        if p < module.patterns.len() && !used_pats.contains(&p) {
            used_pats.push(p);
        }
    }
    row!(
        "Structure",
        &format!(
            "{} patterns ({} used)  -  {} orders  -  restart {:02X}",
            module.patterns.len(),
            used_pats.len(),
            module.orders.len(),
            module.restart_pos
        ),
        LGRAY,
    );
    let used_inst = module
        .highest_instrument_index()
        .map(|i| i + 1)
        .unwrap_or(0);
    let total_samples: usize = module.instruments.iter().map(|i| i.samples.len()).sum();
    row!(
        "Content",
        &format!(
            "{} instruments used  -  {} samples  -  {} arranger overrides",
            used_inst,
            total_samples,
            module.arranger_override_count()
        ),
        LGRAY,
    );
    let secs = module.rough_duration_secs();
    let tenths = (secs * 10.0).round() as u32;
    let duration = format!("{}:{:04.1}", tenths / 600, (tenths % 600) as f32 / 10.0);
    row!(
        "Length",
        &format!("~{} (estimated at initial tempo)", duration),
        LGRAY,
    );
    f.text_lim(
        label_x,
        ly + 4,
        "XM/MOD store a 20-char name + tracker/author field. Projects keep both.",
        0x557799,
        val_chars + 14,
    );

    let by = y + h - 30;
    let can_nav = matches!(app.song_folder_nav, Some((_, total)) if total > 1);
    let (nav_fg, nav_bg) = if can_nav {
        (WHITE, 0x000066)
    } else {
        (DGRAY, 0x000022)
    };
    for (label, bx, bw, action) in [
        ("< PREV", x + 12, 58, Action::SongPrev),
        ("NEXT >", x + 74, 58, Action::SongNext),
    ] {
        f.button(bx, by, bw, 16, label, nav_fg, nav_bg, false);
        spot(spots, bx, by, bw, 16, action);
    }
    if !app.import_notes.is_empty() {
        let notes_label = format!("NOTES ({})", app.import_notes.len());
        f.button(x + 366, by, 88, 16, &notes_label, WHITE, 0x000066, false);
        spot(spots, x + 366, by, 88, 16, Action::SongInfoNotes);
    }
    let buttons: [(&str, i32, i32, Action); 3] = [
        ("Rename Name", x + 150, 104, Action::SongInfoName),
        ("Edit Author", x + 258, 100, Action::SongInfoTracker),
        ("Close", x + w - 76, 64, Action::SongInfoClose),
    ];
    for (label, bx, bw, action) in buttons {
        f.button(bx, by, bw, 16, label, WHITE, 0x000066, false);
        spot(spots, bx, by, bw, 16, action);
    }
}

pub(super) fn draw_import_notes_modal(
    f: &mut Frame,
    state: &ImportNotesState,
    spots: &mut Vec<Hotspot>,
) {
    let w = 640;
    let h = 340;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, "IMPORT NOTES");
    let lines = import_notes_lines(&state.notes, IMPORT_NOTES_WRAP);
    let total = lines.len();
    let visible = IMPORT_NOTES_VISIBLE;
    let scroll = state.scroll.min(total.saturating_sub(visible));
    let first = if total == 0 { 0 } else { scroll + 1 };
    let last = (scroll + visible).min(total);
    f.text_lim(
        x + 12,
        y + 22,
        &format!(
            "{} conversion note(s)  -  lines {}-{} of {}",
            state.notes.len(),
            first,
            last,
            total
        ),
        LGRAY,
        ((w - 24) / 8) as usize,
    );
    let lx = x + 10;
    let ly = y + 36;
    let lw = w - 20;
    let lh = visible as i32 * 10 + 6;
    f.fill(lx, ly, lw, lh, 0x000008);
    f.rect(lx, ly, lw, lh, PANEL_LINE_DIM);
    for i in 0..visible {
        let idx = scroll + i;
        if idx >= total {
            break;
        }
        let col = if lines[idx].starts_with("- ") {
            LCYAN
        } else {
            LGRAY
        };
        f.text_lim(
            lx + 5,
            ly + 4 + i as i32 * 10,
            &lines[idx],
            col,
            ((lw - 10) / 8) as usize,
        );
    }
    f.text(
        x + 10,
        y + h - 22,
        "Up/Down scroll  PgUp/PgDn page  Esc close",
        0x6688AA,
    );
    f.button(
        x + w - 92,
        y + h - 28,
        80,
        16,
        "CLOSE",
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
        Action::ImportNotesClose,
    );
}

pub(super) fn draw_song_list_modal(f: &mut Frame, state: &SongListState, spots: &mut Vec<Hotspot>) {
    let w = 520;
    let h = 350;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, "SONG / SONGS IN FOLDER");
    let total = state.entries.len();
    let visible = SONG_LIST_VISIBLE;
    let scroll = visible_scroll_offset(state.scroll, state.selected, total, visible);
    let first = if total == 0 { 0 } else { scroll + 1 };
    let last = (scroll + visible).min(total);
    let header = if total == 0 {
        format!(
            "{}   -   no songs in folder   (use OPEN... [O])",
            state.dir.display()
        )
    } else {
        format!(
            "{}   -   {}-{} of {}   (click a song or Enter)",
            state.dir.display(),
            first,
            last,
            total
        )
    };
    f.text_lim(x + 10, y + 22, &header, LGRAY, ((w - 20) / 8) as usize);

    // Song file actions, available even before the module has a saved path.
    let mut ax = x + 10;
    for (label, action) in [
        ("OPEN... [O]", Action::SongListOpenFile),
        ("NEW SONG [N]", Action::SongListNew),
        ("SAVE [S]", Action::SongListSave),
        ("SAVE AS XM [A]", Action::SongListSaveAs),
    ] {
        let bw = label.chars().count() as i32 * 8 + 8;
        f.button(ax, y + 38, bw, 16, label, WHITE, 0x000066, false);
        spot(spots, ax, y + 38, bw, 16, action);
        ax += bw + 6;
    }
    let mut ax = x + 10;
    for (label, action) in [
        ("SAVE PROJECT [P]", Action::SongListSaveProject),
        ("EXPORT WAV [W]", Action::SongListExportWav),
        ("EXPORT MOD [M]", Action::SongListExportMod),
        ("PAT WAV [T]", Action::SongListExportPatternWav),
    ] {
        let bw = label.chars().count() as i32 * 8 + 8;
        f.button(ax, y + 58, bw, 16, label, WHITE, 0x000066, false);
        spot(spots, ax, y + 58, bw, 16, action);
        ax += bw + 6;
    }

    let lx = x + 10;
    let ly = y + 84;
    let lw = w - 20;
    let lh = visible as i32 * SONG_LIST_ROW_H;
    f.fill(lx, ly, lw, lh, 0x000008);
    f.rect(lx, ly, lw, lh, PANEL_LINE_DIM);
    if total == 0 {
        f.text_lim(
            lx + 12,
            ly + lh / 2 - 4,
            "No songs in this folder - use OPEN... [O].",
            DGRAY,
            ((lw - 24) / 8) as usize,
        );
    }
    for i in 0..visible {
        let idx = scroll + i;
        if idx >= total {
            break;
        }
        let ry = ly + 1 + i as i32 * SONG_LIST_ROW_H;
        let selected = idx == state.selected;
        let current = state.current == Some(idx);
        let bg = if selected { CURSOR_BG } else { 0x000008 };
        f.fill(lx + 1, ry, lw - 2, SONG_LIST_ROW_H - 1, bg);
        if current {
            f.text(lx + 5, ry + 5, "*", if selected { YELLOW } else { LCYAN });
        }
        let col = if selected {
            YELLOW
        } else if current {
            LCYAN
        } else {
            LGRAY
        };
        f.text_lim(
            lx + 17,
            ry + 5,
            &state.names[idx],
            col,
            ((lw - 24) / 8) as usize,
        );
        spot(
            spots,
            lx,
            ry,
            lw - 2,
            SONG_LIST_ROW_H,
            Action::SongListOpen(idx),
        );
    }
    f.text(x + 10, y + h - 22, "Enter open  Up/Down  Esc", 0x6688AA);
    f.button(
        x + w - 292,
        y + h - 28,
        120,
        16,
        "IMPORT SID [D]",
        WHITE,
        0x000066,
        false,
    );
    spot(
        spots,
        x + w - 292,
        y + h - 28,
        120,
        16,
        Action::SongListImportSid,
    );
    f.button(
        x + w - 162,
        y + h - 28,
        64,
        16,
        "INFO",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, x + w - 162, y + h - 28, 64, 16, Action::SongListInfo);
    f.button(
        x + w - 92,
        y + h - 28,
        80,
        16,
        "CLOSE",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, x + w - 92, y + h - 28, 80, 16, Action::SongListClose);
}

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
        f.fill(lx + 1, ry, lw - 2, row_h - 1, bg);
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
        spot(spots, lx, ry, lw - 2, row_h, Action::GridPickColumn(idx));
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
    let h = 188;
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
    let options: [(&str, &str, Action); 4] = [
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
        "1 Synth  2 Drum  3 FX  4 SID    Esc cancel",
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
        cy += 24;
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

pub(super) fn draw_sound_lab_modal(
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

pub(super) fn draw_fx_assist_modal(
    f: &mut Frame,
    app: &App,
    state: &fx_assist::FxAssistState,
    spots: &mut Vec<Hotspot>,
) {
    let defs = fx_assist::defs();
    let def = state.def();
    let (mx, my) = fx_assist::modal_origin();
    let w = fx_assist::MODAL_W;
    let h = fx_assist::MODAL_H;
    let title = if let Some(ctx) = state.grid {
        format!(
            "FX ASSIST   GRID {}   COL {:02X}   PAGE {}  STEP {:02X}",
            ctx.grid + 1,
            ctx.col + 1,
            ctx.page + 1,
            ctx.step
        )
    } else {
        format!(
            "FX ASSIST   PATTERN {:02X}   ROW {:02X}   CH {:02X}",
            state.target_pat,
            state.target_row,
            state.target_ch + 1
        )
    };
    modal_frame(f, spots, mx, my, w, h, &title);

    // ---- Effect catalog (2 columns x 19 rows) ---------------------------
    f.fill(mx + 8, my + 22, 348, 356, PANEL_BG);
    f.rect(mx + 8, my + 22, 348, 356, PANEL_LINE);
    f.text(mx + 12, my + 24, "EFFECTS", LBLUE);
    for (idx, d) in defs.iter().enumerate() {
        let (ix, iy, iw, ih) = fx_assist::item_rect(idx);
        let selected = idx == state.def_index;
        let bg = if selected {
            CURSOR_BG
        } else if (idx / fx_assist::LIST_ROWS) % 2 == 0 {
            0x000C1C
        } else {
            PANEL_BG
        };
        let cat_col = fx_assist::category_color(d.category);
        f.fill(ix, iy, iw, ih, bg);
        f.rect(
            ix,
            iy,
            iw,
            ih,
            if selected { YELLOW } else { PANEL_LINE_DIM },
        );
        f.fill(ix + 1, iy + 2, 2, ih - 4, cat_col);
        let label = format!("{} {}", d.code, d.name);
        let col = if selected {
            YELLOW
        } else if d.fixed_hi.is_some() {
            cat_col
        } else {
            WHITE
        };
        f.text_lim(ix + 6, iy + 4, &label, col, 19);
        spot(spots, ix, iy, iw, ih, Action::FxAssistSelect(idx));
    }

    // ---- Right detail panel ---------------------------------------------
    let rx = mx + 362;
    let ry = my + 22;
    let rw = 510;
    let rh = 356;
    f.fill(rx, ry, rw, rh, PANEL_BG);
    f.rect(rx, ry, rw, rh, PANEL_LINE);

    let cat_col = fx_assist::category_color(def.category);
    f.fill(rx + 10, ry + 5, 30, 22, 0x000044);
    f.rect(rx + 10, ry + 5, 30, 22, cat_col);
    f.text_center(rx + 25, ry + 12, def.code, YELLOW);
    f.text_lim(rx + 48, ry + 7, def.name, YELLOW, 26);
    f.text_lim(rx + 48, ry + 18, def.category, cat_col, 16);

    let cell_code = if def.effect == 0 && state.param == 0 {
        "---".to_string()
    } else {
        format!("{}{:02X}", effect_to_char(def.effect), state.param)
    };
    let head_hex = format!("CELL {}", cell_code);
    let hx = rx + rw - 10 - head_hex.chars().count() as i32 * 8;
    f.text(hx, ry + 11, &head_hex, LCYAN);

    let desc = wrap_text(def.desc, 60);
    for (i, line) in desc.iter().take(2).enumerate() {
        f.text(rx + 10, ry + 34 + i as i32 * 10, line, LGRAY);
    }

    // Parameter controls.
    let nctl = state.step_count();
    let active = state.active_control.min(nctl.saturating_sub(1));
    for ci in 0..nctl {
        let ctrl = &def.controls[ci];
        let by = fx_assist::control_block_y(ci);
        let is_active = ci == active;
        let lx = rx + 10;
        let label = format!("{}{}", if is_active { "> " } else { "  " }, ctrl.label);
        f.text_lim(lx, by, &label, if is_active { YELLOW } else { LBLUE }, 27);
        let val = ctrl.field.get(state.param);
        let vtxt = fx_assist::format_control_value(def, ctrl, val);
        f.text_lim(
            rx + 238,
            by,
            &vtxt,
            if is_active { WHITE } else { LGRAY },
            32,
        );

        let minus_x = rx + 10;
        let plus_x = rx + 472;
        let btn_y = by + 10;
        let step = (ctrl.step.max(1)) as i32;
        f.button(minus_x, btn_y, 28, 16, "-", WHITE, 0x000066, false);
        spot(
            spots,
            minus_x,
            btn_y,
            28,
            16,
            Action::FxAssistStep(ci, -step),
        );
        f.button(plus_x, btn_y, 28, 16, "+", WHITE, 0x000066, false);
        spot(spots, plus_x, btn_y, 28, 16, Action::FxAssistStep(ci, step));

        let (sx, sy, sw, sh) = fx_assist::slider_rect(ci);
        f.fill(sx, sy, sw, sh, 0x000810);
        f.rect(sx, sy, sw, sh, PANEL_LINE_DIM);
        for k in 1..4 {
            let gx = sx + sw * k / 4;
            f.vline(gx, sy + sh - 2, 2, PANEL_LINE_DIM);
        }
        let max = ctrl.field.max().max(1) as f32;
        let frac = (val as f32 / max).clamp(0.0, 1.0);
        let filled = (frac * sw as f32).round() as i32;
        if filled > 1 {
            f.fill(
                sx + 1,
                sy + 1,
                filled - 1,
                sh - 2,
                if is_active { LCYAN } else { 0x225588 },
            );
        }
        let tx = (sx + filled - 2).clamp(sx, sx + sw - 5);
        f.fill(
            tx,
            sy - 1,
            5,
            sh + 2,
            if is_active { YELLOW } else { LBLUE },
        );

        // Quick fraction chips.
        let fracs = fx_assist::fraction_presets(ctrl.field.max());
        let mut cx = rx + 10;
        for v in &fracs {
            let label = fx_assist::fraction_chip_label(ctrl.field, *v, ctrl.field.max());
            let bw = 52;
            f.button(cx, by + 32, bw, 14, &label, LGRAY, 0x000066, *v == val);
            spot(
                spots,
                cx,
                by + 32,
                bw,
                14,
                Action::FxAssistSetControl(ci, *v),
            );
            cx += bw + 3;
        }
    }

    // Curated presets for popular effects.
    let presets = fx_assist::presets_for(state.def_index);
    if !presets.is_empty() {
        let py = my + 192;
        f.text(rx + 10, py, "QUICK PRESETS", LBLUE);
        let mut cx = rx + 10;
        for (value, label) in presets.iter().take(6) {
            let bw = (label.chars().count() as i32 * 8 + 12).max(44);
            if cx + bw > rx + rw - 8 {
                break;
            }
            f.button(
                cx,
                py + 12,
                bw,
                16,
                label,
                WHITE,
                0x000066,
                *value == state.param,
            );
            spot(spots, cx, py + 12, bw, 16, Action::FxAssistSetParam(*value));
            cx += bw + 4;
        }
    }

    // Live result summary.
    let box_y = my + 240;
    f.fill(rx + 8, box_y, rw - 16, 48, 0x000818);
    f.rect(rx + 8, box_y, rw - 16, 48, PANEL_LINE_DIM);
    let summary = fx_assist::effect_summary(def, state.param);
    f.text_lim(
        rx + 14,
        box_y + 7,
        &format!("RESULT  {}   {}", cell_code, summary),
        LCYAN,
        60,
    );
    let target = format!(
        "TARGET  Pattern {:02X}  Row {:02X}  Ch {:02X}",
        state.target_pat,
        state.target_row,
        state.target_ch + 1
    );
    f.text_lim(rx + 14, box_y + 22, &target, 0x88AACC, 60);
    f.text_lim(
        rx + 14,
        box_y + 34,
        "Sliders, +/-, chips and presets update the result live.",
        0x557799,
        60,
    );

    // Footer actions.
    let by = my + 390;
    f.button(mx + 12, by, 116, 18, "APPLY [Enter]", WHITE, 0x000066, true);
    spot(spots, mx + 12, by, 116, 18, Action::FxAssistApply);
    f.button(
        mx + 134,
        by,
        196,
        18,
        "APPLY+NEXT [Shift+Enter]",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, mx + 134, by, 196, 18, Action::FxAssistApplyNext);
    f.button(mx + 336, by, 86, 18, "CLEAR FX", WHITE, 0x000066, false);
    spot(spots, mx + 336, by, 86, 18, Action::FxAssistClear);
    f.button(mx + 428, by, 72, 18, "CLOSE", WHITE, 0x000066, false);
    spot(spots, mx + 428, by, 72, 18, Action::FxAssistCancel);
    f.button(
        mx + 520,
        by,
        112,
        18,
        "TEST [Space]",
        WHITE,
        0x000066,
        app.fx_assist_preview_active,
    );
    spot(spots, mx + 520, by, 112, 18, Action::FxAssistPreview);
    f.button(
        mx + 640,
        by,
        72,
        18,
        "AUTO [A]",
        WHITE,
        0x000066,
        app.fx_assist_auto_preview,
    );
    spot(spots, mx + 640, by, 72, 18, Action::FxAssistAutoPreview);

    f.text_lim(
        mx + 12,
        my + 418,
        "Up/Down effect  Tab field  Left/Right step  Wheel adjust  1-5 quick  Space test  A auto",
        0x88AACC,
        100,
    );
    f.text_lim(
        mx + 12,
        my + 430,
        "Enter applies and closes; Shift+Enter applies and advances one row; Esc cancels.",
        0x6688AA,
        100,
    );
}

pub(super) fn modal_frame(
    f: &mut Frame,
    spots: &mut Vec<Hotspot>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    title: &str,
) {
    f.fill(x + 3, y + 3, w, h, 0x000000);
    f.fill(x, y, w, h, PANEL_BG);
    f.rect(x, y, w, h, WHITE);
    f.fill(x + 1, y + 1, w - 2, 15, PANEL_HEAD);
    let title_chars = ((w - 40) / 8).max(1) as usize;
    f.text_lim(x + 8, y + 4, title, WHITE, title_chars);
    // Consistent `?` button in the top-right of every dialog.
    let hb_x = x + w - 19;
    let hb_y = y + 2;
    f.fill(hb_x, hb_y, 16, 12, 0x000044);
    f.rect(hb_x, hb_y, 16, 12, LBLUE);
    f.text(hb_x + 4, hb_y + 2, "?", YELLOW);
    spot(spots, hb_x, hb_y, 16, 12, Action::OpenContextHelp);
    f.hline(x + 1, y + 16, w - 2, PANEL_LINE);
}

pub(super) fn draw_message_modal(
    f: &mut Frame,
    title: &str,
    lines: &[String],
    error: bool,
    spots: &mut Vec<Hotspot>,
) {
    let w = 480;
    let line_count = lines.len().max(1) as i32;
    let h = 86 + line_count * 11;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, title);
    let mut ty = y + 26;
    for line in lines {
        f.text_lim(x + 14, ty, line, if error { LRED } else { WHITE }, 56);
        ty += 11;
    }
    f.button(
        x + w / 2 - 32,
        y + h - 24,
        64,
        16,
        "OK",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, x + w / 2 - 32, y + h - 24, 64, 16, Action::DialogOk);
}

pub(super) fn draw_confirm_modal(
    f: &mut Frame,
    title: &str,
    message: &str,
    spots: &mut Vec<Hotspot>,
) {
    let w = 420;
    let lines = wrap_text(message, 46);
    let h = 86 + lines.len() as i32 * 11;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, title);
    let mut ty = y + 26;
    for line in &lines {
        f.text(x + 14, ty, line, WHITE);
        ty += 11;
    }
    f.button(x + 92, y + h - 26, 96, 17, "Yes", WHITE, 0x000066, false);
    spot(spots, x + 92, y + h - 26, 96, 17, Action::ConfirmYes);
    f.button(
        x + w - 188,
        y + h - 26,
        96,
        17,
        "No",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, x + w - 188, y + h - 26, 96, 17, Action::ConfirmNo);
}

pub(super) fn draw_drop_import_modal(f: &mut Frame, count: usize, spots: &mut Vec<Hotspot>) {
    let w = 480;
    let h = 128;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, "IMPORT DROPPED AUDIO");
    f.text(
        x + 14,
        y + 26,
        &format!("{count} audio files were dropped."),
        WHITE,
    );
    f.text(
        x + 14,
        y + 40,
        "Import each file as a separate instrument, or group",
        LGRAY,
    );
    f.text(
        x + 14,
        y + 52,
        "them into a new sidebar instrument group?",
        LGRAY,
    );
    f.text(
        x + 14,
        y + 72,
        "S / Enter = separately   G = grouped   Esc = cancel",
        0x6688AA,
    );
    let by = y + h - 26;
    f.button(
        x + 59,
        by,
        144,
        17,
        "SEPARATELY (S)",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, x + 59, by, 144, 17, Action::DropImportSeparate);
    f.button(x + 215, by, 120, 17, "GROUPED (G)", WHITE, 0x000066, false);
    spot(spots, x + 215, by, 120, 17, Action::DropImportGrouped);
    f.button(x + 347, by, 74, 17, "CANCEL", WHITE, 0x000066, false);
    spot(spots, x + 347, by, 74, 17, Action::DropImportCancel);
}

pub(super) fn draw_prompt_modal(
    f: &mut Frame,
    title: &str,
    value: &str,
    max_len: usize,
    help: &str,
    spots: &mut Vec<Hotspot>,
) {
    let w = 440;
    let h = 108;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, title);
    f.fill(x + 14, y + 27, w - 28, 16, BLACK);
    f.rect(x + 14, y + 27, w - 28, 16, LBLUE);
    let shown = take_chars(value, max_len);
    let tx = f.text(x + 18, y + 31, &shown, WHITE);
    if shown.chars().count() < max_len {
        f.fill(tx, y + 31, 6, 9, YELLOW);
    }
    f.text(
        x + 14,
        y + 49,
        &format!("{}/{} chars  -  {help}", shown.chars().count(), max_len),
        DGRAY,
    );
    f.button(
        x + w - 188,
        y + h - 25,
        80,
        16,
        "OK",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, x + w - 188, y + h - 25, 80, 16, Action::PromptOk);
    f.button(
        x + w - 100,
        y + h - 25,
        84,
        16,
        "Cancel",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, x + w - 100, y + h - 25, 84, 16, Action::PromptCancel);
}

pub(super) fn file_mode_title(mode: FileMode) -> &'static str {
    match mode {
        FileMode::OpenModule => "OPEN MODULE / PROJECT",
        FileMode::ImportSid => "IMPORT C64 SID FILE",
        FileMode::SaveModule => "SAVE MODULE AS XM",
        FileMode::SaveProject => "SAVE LOOMTRAK PROJECT",
        FileMode::ExportWav => "EXPORT SONG TO WAV",
        FileMode::ExportPatternWav => "EXPORT CURRENT PATTERN TO WAV",
        FileMode::ExportMod => "EXPORT AS PROTRAKER MOD",
        FileMode::ImportSample => "IMPORT AUDIO SAMPLE",
    }
}

pub(super) fn draw_file_modal(
    f: &mut Frame,
    _app: &App,
    _eng: &Engine,
    state: &FileState,
    spots: &mut Vec<Hotspot>,
) {
    let x = (SCREEN_W as i32 - 720) / 2;
    let y = (SCREEN_H as i32 - 400) / 2;
    let w = 720;
    let h = 400;
    let filename_mode = matches!(
        state.mode,
        FileMode::SaveModule
            | FileMode::SaveProject
            | FileMode::ExportWav
            | FileMode::ExportPatternWav
            | FileMode::ExportMod
    );
    let modal_title = if state.mode == FileMode::ImportSample && state.import_as_new {
        "IMPORT AUDIO AS NEW INSTRUMENTS"
    } else {
        file_mode_title(state.mode)
    };
    modal_frame(f, spots, x, y, w, h, modal_title);
    let import_mode = state.mode == FileMode::ImportSample;

    // Current directory line (show the tail if too long).
    let dir_str = state.dir.display().to_string();
    let dir_tail: String = {
        let chars: Vec<char> = dir_str.chars().collect();
        if chars.len() > 66 {
            let mut s = String::from("..");
            s.extend(chars[chars.len() - 64..].iter());
            s
        } else {
            dir_str
        }
    };
    f.text(x + 10, y + 22, "DIR", DGRAY);
    f.text_lim(x + 36, y + 22, &dir_tail, LCYAN, 64);

    // List area.
    let lx = x + 10;
    let ly = y + 36;
    let lw = w - 32;
    let lh = FILE_VISIBLE_ROWS as i32 * 14;
    f.fill(lx, ly, lw + 10, lh, 0x000008);
    f.rect(lx, ly, lw + 10, lh, PANEL_LINE_DIM);
    let total = state.entries.len();
    let mut scroll = state.scroll;
    if state.selected < scroll {
        scroll = state.selected;
    } else if state.selected >= scroll + FILE_VISIBLE_ROWS {
        scroll = state.selected + 1 - FILE_VISIBLE_ROWS;
    }
    for i in 0..FILE_VISIBLE_ROWS {
        let ei = scroll + i;
        if ei >= total {
            break;
        }
        let row_y = ly + 2 + i as i32 * 14;
        let e = &state.entries[ei];
        let selected = ei == state.selected;
        let marked = import_mode && state.marked.get(ei).copied().unwrap_or(false);
        if selected {
            f.fill(
                lx + 1,
                row_y,
                lw + 7,
                13,
                if state.filename_focus && filename_mode {
                    CURSOR_BG2
                } else {
                    CURSOR_BG
                },
            );
        } else if marked {
            f.fill(lx + 1, row_y, lw + 7, 13, 0x102A4A);
        }
        if import_mode {
            let mark_label = if marked { "[x]" } else { "[ ]" };
            let mark_col = if marked {
                LCYAN
            } else if selected {
                LGRAY
            } else {
                DGRAY
            };
            f.text(lx + 5, row_y + 3, mark_label, mark_col);
        }
        let label = if e.is_dir {
            format!("[DIR] {}/", e.name)
        } else {
            e.name.clone()
        };
        let col = if selected {
            YELLOW
        } else if marked && !e.is_dir {
            WHITE
        } else if e.is_dir {
            LCYAN
        } else {
            LGRAY
        };
        let text_x = if import_mode { lx + 37 } else { lx + 5 };
        let max_chars = if import_mode {
            ((lw - 44) / 8) as usize
        } else {
            ((lw - 12) / 8) as usize
        };
        f.text_lim(text_x, row_y + 3, &label, col, max_chars);
        spot(spots, lx + 1, row_y, lw + 7, 14, Action::FileEntry(ei));
    }
    f.scrollbar_v(
        FILE_SCROLL_X,
        FILE_SCROLL_Y,
        FILE_SCROLL_W,
        FILE_SCROLL_H,
        total,
        FILE_VISIBLE_ROWS,
        scroll,
    );
    if total == 0 {
        f.text(lx + 8, ly + 6, "(empty directory)", DGRAY);
    }

    // Filename field for save/export.
    let mut next_y = ly + lh + 8;
    if filename_mode {
        f.text(lx, next_y + 4, "File", DGRAY);
        let fx = lx + 36;
        let fw = 360;
        let fy = next_y;
        f.fill(fx, fy, fw, 16, BLACK);
        f.rect(
            fx,
            fy,
            fw,
            16,
            if state.filename_focus {
                YELLOW
            } else {
                PANEL_LINE
            },
        );
        let chars: Vec<char> = state.filename.chars().collect();
        let cursor = state.filename_cursor.min(chars.len());
        let max_chars = (((fw - 16) / 8).max(1)) as usize;
        let start = if chars.len() <= max_chars {
            0
        } else {
            let centered = cursor.saturating_sub(max_chars / 2);
            centered.min(chars.len() - max_chars)
        };
        let end = (start + max_chars).min(chars.len());
        let shown: String = chars[start..end].iter().collect();
        f.text(fx + 4, fy + 4, &shown, WHITE);
        if state.filename_focus {
            let cursor_x = fx + 4 + (cursor.saturating_sub(start)) as i32 * 8;
            f.fill(cursor_x, fy + 4, 6, 9, YELLOW);
        }
        spot(spots, fx, fy, fw, 16, Action::FileFocusFilename);
        f.text(fx + fw + 10, fy + 4, "Tab: list/name", DGRAY);
        next_y += 20;
    }
    if state.mode == FileMode::ImportSample && state.import_as_new {
        let group_label = if state.group_import {
            "[x] GROUP IMPORTED"
        } else {
            "[ ] GROUP IMPORTED"
        };
        f.button(
            lx,
            next_y,
            194,
            16,
            group_label,
            LGRAY,
            0x000044,
            state.group_import,
        );
        spot(spots, lx, next_y, 194, 16, Action::FileToggleGroup);
        f.text_lim(
            lx + 204,
            next_y + 4,
            "G toggles: group imported instruments in the sidebar",
            0x6688AA,
            58,
        );
        next_y += 20;
    }
    let marked_count = if import_mode {
        state
            .entries
            .iter()
            .enumerate()
            .filter(|(i, e)| !e.is_dir && state.marked.get(*i).copied().unwrap_or(false))
            .count()
    } else {
        0
    };

    // Error or instructions.
    if let Some(err) = &state.error {
        f.text_lim(lx, next_y + 2, err, LRED, 66);
    } else {
        let hint = match state.mode {
            FileMode::OpenModule => {
                "Enter/click: open   Backspace: parent   Esc: cancel".to_string()
            }
            FileMode::ImportSid => {
                "Enter/click: import SID   Backspace: parent   Esc: cancel".to_string()
            }
            FileMode::ImportSample => {
                if marked_count > 1 {
                    if state.import_as_new {
                        format!(
                            "{marked_count} files selected - Enter/Import adds each as a new instrument"
                        )
                    } else {
                        format!("{marked_count} files selected - Enter/Import adds them as samples")
                    }
                } else if state.import_as_new {
                    "Click/Ctrl/Shift: select  Space: mark  Ctrl+A: all  G: group  Enter: import"
                        .to_string()
                } else {
                    "Click/Ctrl/Shift: select  Space: mark  Ctrl+A: all  Enter: import".to_string()
                }
            }
            _ => "Enter: save   click file: use name   Tab: focus   F9: load".to_string(),
        };
        f.text_lim(lx, next_y + 2, &hint, 0x6688AA, 86);
    }

    // Buttons.
    let by = y + h - 26;
    let confirm_label = match state.mode {
        FileMode::OpenModule => "Open",
        FileMode::ImportSid => "Import SID",
        FileMode::ImportSample => "Import",
        FileMode::SaveModule | FileMode::SaveProject => "Save",
        FileMode::ExportWav | FileMode::ExportPatternWav | FileMode::ExportMod => "Export",
    };
    f.button(lx, by, 56, 17, "Up", WHITE, 0x000066, false);
    spot(spots, lx, by, 56, 17, Action::FileUp);
    if filename_mode {
        f.button(lx + 64, by, 86, 17, "Load Song", WHITE, 0x000066, false);
        spot(spots, lx + 64, by, 86, 17, Action::FileSwitchLoad);
    }
    f.button(
        x + w - 190,
        by,
        86,
        17,
        confirm_label,
        WHITE,
        0x000066,
        true,
    );
    spot(spots, x + w - 190, by, 86, 17, Action::FileConfirm);
    f.button(x + w - 96, by, 84, 17, "Cancel", WHITE, 0x000066, false);
    spot(spots, x + w - 96, by, 84, 17, Action::FileCancel);
}
