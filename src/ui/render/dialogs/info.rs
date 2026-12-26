//! Audio monitor, song info, import notes, and song list modals.

use super::*;

pub(in crate::ui::render) fn draw_audio_monitor_modal(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    spots: &mut Vec<Hotspot>,
) {
    let w = 600;
    let h = 378;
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

    // ---- Output device --------------------------------------------------
    f.text(x + 14, y + 226, "OUTPUT", LBLUE);
    f.hline(x + 70, y + 230, w - 84, PANEL_LINE_DIM);
    f.text(x + 14, y + 240, "DEVICE", DGRAY);
    f.text_lim(
        x + 100,
        y + 240,
        &app.audio_label,
        if app.audio.is_live() { LGREEN } else { LRED },
        46,
    );
    f.button(
        x + w - 124,
        y + 234,
        110,
        16,
        "DEVICE [D]",
        WHITE,
        0x000044,
        false,
    );
    spot(
        spots,
        x + w - 124,
        y + 234,
        110,
        16,
        Action::OpenAudioDevices,
    );

    // ---- Output buffer --------------------------------------------------
    f.text(x + 14, y + 261, "BUFFER", DGRAY);
    let pref = app.audio.buffer_preference();
    for (i, opt) in crate::audio::BUFFER_OPTIONS.iter().enumerate() {
        let bx = x + 100 + i as i32 * 48;
        let label = match opt {
            Some(frames) => format!("{frames}"),
            None => "AUTO".to_string(),
        };
        f.button(bx, y + 256, 44, 16, &label, WHITE, 0x000044, pref == *opt);
        spot(
            spots,
            bx,
            y + 256,
            44,
            16,
            Action::AudioSetBuffer(opt.unwrap_or(0)),
        );
    }
    let running = match app.audio.effective_buffer() {
        Some(frames) => format!("now {frames} frames"),
        None if app.audio.is_live() => "now device default".to_string(),
        None => "no stream".to_string(),
    };
    f.text_lim(x + 348, y + 261, &running, DGRAY, 30);

    // Live-recorded MIDI notes are moved back by the output latency plus
    // this offset, so notes played by ear land where they were heard.
    f.text(x + 14, y + 281, "REC OFFSET", DGRAY);
    f.button(x + 100, y + 276, 40, 16, "-5", WHITE, 0x000044, false);
    spot(
        spots,
        x + 100,
        y + 276,
        40,
        16,
        Action::AudioRecordOffset(-5),
    );
    f.button(x + 144, y + 276, 40, 16, "+5", WHITE, 0x000044, false);
    spot(
        spots,
        x + 144,
        y + 276,
        40,
        16,
        Action::AudioRecordOffset(5),
    );
    f.button(x + 188, y + 276, 44, 16, "0", WHITE, 0x000044, false);
    spot(
        spots,
        x + 188,
        y + 276,
        44,
        16,
        Action::AudioRecordOffsetReset,
    );
    f.text_lim(
        x + 240,
        y + 281,
        &app.midi_record_offset_label(),
        if app.midi_record_offset_ms == 0 {
            DGRAY
        } else {
            LGRAY
        },
        44,
    );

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
    f.text_lim(x + 14, y + 302, warning, warn_col, 71);

    f.text_lim(
        x + 14,
        y + 320,
        "DSP: engine render / buffer. PEAK: held pre-limiter, 8x/s refresh.",
        0x557799,
        71,
    );
    f.text_lim(
        x + 14,
        y + 330,
        "L: limiter-limited frames. C: hard-clipped frames when limiter is OFF.",
        0x557799,
        71,
    );

    f.text_lim(
        x + 14,
        y + 354,
        "L lim  <> ceil  M mstr  R reset  D dev  B buf  -/+ offset",
        0x446688,
        ((w - 14 - 92) / 8) as usize,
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

pub(in crate::ui::render) fn draw_song_info_modal(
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

pub(in crate::ui::render) fn draw_import_notes_modal(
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

/// Rows of the output device picker.
const AUDIO_DEVICES_VISIBLE: usize = 8;
const AUDIO_DEVICE_ROW_H: i32 = 14;

pub(in crate::ui::render) fn draw_audio_devices_modal(
    f: &mut Frame,
    app: &App,
    state: &AudioDevicesState,
    spots: &mut Vec<Hotspot>,
) {
    let w = 540;
    let list_h = AUDIO_DEVICES_VISIBLE as i32 * AUDIO_DEVICE_ROW_H;
    let h = 42 + list_h + 64;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, "AUDIO OUTPUT DEVICE");

    // What is running now: device, rate, channels, format and buffer.
    let status = match app.audio.info() {
        Some(info) => {
            let buffer = info
                .buffer_frames
                .map_or_else(String::new, |frames| format!("  {frames} frames"));
            format!(
                "{} @ {} Hz  {} ch  {:?}{buffer}",
                info.device_name, info.sample_rate, info.channels, info.format
            )
        }
        None => app.audio_label.clone(),
    };
    f.text_lim(
        x + 14,
        y + 22,
        &status,
        if app.audio.is_live() { LGREEN } else { YELLOW },
        ((w - 28) / 8) as usize,
    );

    // Row 0 is the system default; the others are the host's devices.
    let rows = state.devices.len() + 1;
    let lx = x + 14;
    let ly = y + 40;
    let lw = w - 28;
    f.fill(lx, ly, lw, list_h, 0x000008);
    f.rect(lx, ly, lw, list_h, PANEL_LINE_DIM);
    let scroll = visible_scroll_offset(state.scroll, state.selected, rows, AUDIO_DEVICES_VISIBLE);
    let current = app.audio.device();
    for i in 0..AUDIO_DEVICES_VISIBLE {
        let idx = scroll + i;
        if idx >= rows {
            break;
        }
        let ry = ly + 1 + i as i32 * AUDIO_DEVICE_ROW_H;
        let name = if idx == 0 {
            "System default"
        } else {
            state.devices[idx - 1].name.as_str()
        };
        let active = match current {
            None => idx == 0,
            Some(name) => idx > 0 && state.devices[idx - 1].name == name,
        };
        let selected = state.selected == idx;
        f.fill(
            lx + 1,
            ry,
            lw - 2,
            AUDIO_DEVICE_ROW_H - 1,
            if selected { 0x1B4076 } else { 0x000818 },
        );
        if active {
            f.text(lx + 5, ry + 3, "*", YELLOW);
        }
        f.text_lim(
            lx + 17,
            ry + 3,
            name,
            if selected {
                YELLOW
            } else if active {
                LCYAN
            } else {
                LGRAY
            },
            ((lw - 24) / 8) as usize,
        );
        spot(
            spots,
            lx,
            ry,
            lw - 2,
            AUDIO_DEVICE_ROW_H,
            Action::AudioDeviceSelect(idx),
        );
    }
    if rows > AUDIO_DEVICES_VISIBLE {
        let track = list_h - 2;
        let thumb = ((track * AUDIO_DEVICES_VISIBLE as i32) / rows as i32).max(8);
        let max_scroll = (rows - AUDIO_DEVICES_VISIBLE) as i32;
        let thumb_y = ly + 1 + (track - thumb) * scroll as i32 / max_scroll;
        f.fill(lx + lw - 6, thumb_y, 4, thumb, PANEL_LINE);
    }

    let failed = state.message.starts_with("Could not");
    f.text_lim(
        x + 14,
        ly + list_h + 8,
        &state.message,
        if failed { LRED } else { LGRAY },
        ((w - 28) / 8) as usize,
    );

    f.text(
        x + 14,
        y + h - 22,
        "Enter use  Up/Down  R rescan  Esc back",
        0x6688AA,
    );
    f.button(
        x + w - 186,
        y + h - 28,
        88,
        16,
        "RESCAN",
        WHITE,
        0x000066,
        false,
    );
    spot(
        spots,
        x + w - 186,
        y + h - 28,
        88,
        16,
        Action::AudioDeviceRescan,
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
        Action::AudioDevicesClose,
    );
}

pub(in crate::ui::render) fn draw_song_list_modal(
    f: &mut Frame,
    state: &SongListState,
    spots: &mut Vec<Hotspot>,
) {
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
    let list_w = if total > visible { lw - 10 } else { lw };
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
        f.fill(lx + 1, ry, list_w - 2, SONG_LIST_ROW_H - 1, bg);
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
            ((list_w - 24) / 8) as usize,
        );
        spot(
            spots,
            lx,
            ry,
            list_w - 2,
            SONG_LIST_ROW_H,
            Action::SongListOpen(idx),
        );
    }
    if total > visible {
        f.scrollbar_v(lx + lw - 8, ly + 1, 7, lh - 2, total, visible, scroll);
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
