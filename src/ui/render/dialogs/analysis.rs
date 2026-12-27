//! MIDI export scope dialog and mix/arrangement analysis report modal.

use super::*;
use crate::ui::app::{analysis_visible_lines, MIX_ANALYSIS_TABS};

pub(in crate::ui::render) fn draw_midi_export_modal(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    state: &MidiExportState,
    spots: &mut Vec<Hotspot>,
) {
    let w = 620;
    let h = 292;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, "EXPORT MIDI");

    f.text(
        x + 14,
        y + 24,
        "Standard MIDI File type 1  -  96 PPQ  -  deterministic channel tracks",
        LGRAY,
    );

    // ---- Scope buttons --------------------------------------------------
    f.text(x + 14, y + 42, "SCOPE", LBLUE);
    let scopes = [
        (MidiExportScopeUi::Song, 0, 104),
        (MidiExportScopeUi::Pattern, 1, 112),
        (MidiExportScopeUi::Selection, 2, 118),
    ];
    for (scope, idx, bw) in scopes {
        let active = state.scope == scope;
        let bx = x
            + 70
            + match idx {
                0 => 0,
                1 => 104 + 6,
                _ => 104 + 6 + 112 + 6,
            };
        f.button(
            bx,
            y + 38,
            bw,
            18,
            scope.label(),
            if active { YELLOW } else { WHITE },
            if active { 0x3A2400 } else { 0x000066 },
            active,
        );
        spot(spots, bx, y + 38, bw, 18, Action::MidiExportScope(idx));
    }
    f.text(x + 462, y + 43, "S/P/L", 0x557799);

    // ---- Scope details box ----------------------------------------------
    let pat_idx = app.current_pattern_index(&eng.module);
    let pat_rows = eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(0);
    let ch_count = eng.module.channels;
    let bx = x + 14;
    let by = y + 66;
    let bw = w - 28;
    let bh = 64;
    f.fill(bx, by, bw, bh, 0x000008);
    f.rect(bx, by, bw, bh, PANEL_LINE_DIM);
    let max_chars = ((bw - 12) / 8) as usize;
    let (line1, line2, line3, col3) = match state.scope {
        MidiExportScopeUi::Song => (
            format!(
                "Song order list: {} order slot(s), {} pattern(s)",
                eng.module.orders.len(),
                eng.module.patterns.len()
            ),
            "Arranger lane overrides are flattened; one track per active channel.".to_string(),
            "Markers label every order (ORD nn PAT nn).".to_string(),
            LCYAN,
        ),
        MidiExportScopeUi::Pattern => (
            format!(
                "Current pattern P{:02X}: {} rows, {} channels",
                pat_idx, pat_rows, ch_count
            ),
            "Exports the whole current pattern from row 0.".to_string(),
            "Use SELECTION scope to export only a selected block.".to_string(),
            LCYAN,
        ),
        MidiExportScopeUi::Selection => match app.pattern_sel {
            Some(sel) => {
                let (r0, r1, c0, c1) = sel.bounds();
                let valid = r1 < pat_rows && c1 < ch_count;
                (
                    format!(
                        "Block: rows {:02X}-{:02X} ({}), channels {:02X}-{:02X} ({})",
                        r0,
                        r1,
                        r1 - r0 + 1,
                        c0 + 1,
                        c1 + 1,
                        c1 - c0 + 1
                    ),
                    "Compacted to start at row 0; only selected channels become tracks."
                        .to_string(),
                    if valid {
                        "Selection bounds are inside the current pattern.".to_string()
                    } else {
                        "Selection is outside the current pattern.".to_string()
                    },
                    if valid { LGREEN } else { LRED },
                )
            }
            None => (
                "No Pattern block selection".to_string(),
                "Close this dialog, select rows/channels with Shift+Arrows in Pattern,".to_string(),
                "then reopen Export MIDI.".to_string(),
                LRED,
            ),
        },
    };
    f.text_lim(bx + 6, by + 6, &line1, WHITE, max_chars);
    f.text_lim(bx + 6, by + 19, &line2, LGRAY, max_chars);
    f.text_lim(bx + 6, by + 32, &line3, col3, max_chars);
    f.text_lim(
        bx + 6,
        by + 46,
        "MIDI track 1 is the tempo/marker track; channels follow in order.",
        0x557799,
        max_chars,
    );

    // ---- Channel filter + option summary --------------------------------
    let selection = state.scope == MidiExportScopeUi::Selection;
    let toggle_col = if selection {
        DGRAY
    } else if state.current_channel_only {
        YELLOW
    } else {
        WHITE
    };
    let label = format!(
        "CURRENT CHANNEL ONLY: {}",
        if selection {
            "N/A"
        } else if state.current_channel_only {
            "ON"
        } else {
            "OFF"
        }
    );
    f.button(
        x + 14,
        y + 140,
        268,
        18,
        &label,
        toggle_col,
        0x000044,
        state.current_channel_only && !selection,
    );
    spot(
        spots,
        x + 14,
        y + 140,
        268,
        18,
        Action::MidiExportToggleChannel,
    );
    let ch_note = if selection {
        if let Some(sel) = app.pattern_sel {
            let (_, _, c0, c1) = sel.bounds();
            format!("Selection channels CH{:02X}-CH{:02X}", c0 + 1, c1 + 1)
        } else {
            "Selection uses its selected channels".to_string()
        }
    } else {
        let cur_ch = app.cursor_channel.min(ch_count.saturating_sub(1));
        format!("Cursor CH{:02X}; C toggles all/current", cur_ch + 1)
    };
    f.text_lim(x + 292, y + 145, &ch_note, LGRAY, ((w - 306) / 8) as usize);

    f.text_lim(
        x + 14,
        y + 172,
        &format!(
            "Tempo from song: {} BPM  -  note delay EDx  -  volume CC7  -  pan 8xx -> CC10",
            eng.module.bpm
        ),
        LGRAY,
        ((w - 28) / 8) as usize,
    );
    f.text_lim(
        x + 14,
        y + 186,
        "Program change = instrument - 1; tempo/jump/volume-slide FX are not baked.",
        0x6688AA,
        ((w - 28) / 8) as usize,
    );
    if !state.message.is_empty() {
        f.text_lim(
            x + 14,
            y + 208,
            &state.message,
            LRED,
            ((w - 28) / 8) as usize,
        );
    } else {
        f.text_lim(
            x + 14,
            y + 208,
            "Enter opens the destination file browser (.mid).",
            0x6688AA,
            ((w - 28) / 8) as usize,
        );
    }

    // ---- Footer ----------------------------------------------------------
    let fy = y + h - 56;
    f.button(
        x + 14,
        fy,
        164,
        22,
        "EXPORT... [Enter]",
        WHITE,
        0x000066,
        true,
    );
    spot(spots, x + 14, fy, 164, 22, Action::MidiExportConfirm);
    f.button(
        x + w - 114,
        fy,
        100,
        22,
        "CANCEL [Esc]",
        WHITE,
        0x000044,
        false,
    );
    spot(spots, x + w - 114, fy, 100, 22, Action::MidiExportCancel);
    f.text(
        x + 14,
        y + h - 22,
        "S/P/L scope  Left/Right cycle  C channel  Enter export  Esc cancel",
        0x6688AA,
    );
}

fn analysis_line_color(line: &str) -> u32 {
    if line.starts_with("!!") || line.starts_with("Error") {
        LRED
    } else if line.starts_with(" !") || line.starts_with(" >") {
        YELLOW
    } else if line.starts_with("     ->") {
        LCYAN
    } else if line.starts_with("FEEDBACK")
        || line.starts_with("ACTIVE ")
        || line.starts_with("PAIRWISE")
        || line.starts_with("10 MIX")
        || line.starts_with("THIRD-OCTAVE")
        || line.starts_with("TOP PEAKS")
        || line.starts_with("MASTER /")
        || line.starts_with("STEMS")
        || line.starts_with("ORDER ENERGY")
    {
        YELLOW
    } else if line.contains("MATCH") || line.contains("healthy_mix") {
        LGREEN
    } else {
        LGRAY
    }
}

pub(in crate::ui::render) fn draw_mix_analysis_modal(
    f: &mut Frame,
    state: &MixAnalysisState,
    spots: &mut Vec<Hotspot>,
) {
    let w = 740;
    let h = 440;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    let title = if state.title.is_empty() {
        "MIX ANALYSIS".to_string()
    } else {
        format!("MIX ANALYSIS   {}", state.title)
    };
    modal_frame(f, spots, x, y, w, h, &title);

    // ---- Tabs ------------------------------------------------------------
    let tab_w = 112;
    for (i, label) in MIX_ANALYSIS_TABS.iter().enumerate() {
        let tx = x + 10 + i as i32 * (tab_w + 4);
        let active = i == state.tab;
        f.button(
            tx,
            y + 22,
            tab_w,
            18,
            label,
            if active { YELLOW } else { LGRAY },
            if active { 0x3A2400 } else { 0x000044 },
            active,
        );
        spot(spots, tx, y + 22, tab_w, 18, Action::MixAnalysisTab(i));
    }

    // ---- Report text -----------------------------------------------------
    let rx = x + 10;
    let ry = y + 48;
    let rw = w - 20;
    let rh = 340;
    f.fill(rx, ry, rw, rh, 0x000008);
    f.rect(rx, ry, rw, rh, PANEL_LINE);
    let visible = analysis_visible_lines();
    let total = state.lines.len();
    let max_scroll = total.saturating_sub(visible);
    let scroll = state.scroll.min(max_scroll);
    let max_chars = ((rw - 22) / 8) as usize;
    if total == 0 {
        f.text(rx + 8, ry + 8, "Computing analysis...", DGRAY);
    }
    for i in 0..visible {
        let idx = scroll + i;
        if idx >= total {
            break;
        }
        let line = &state.lines[idx];
        f.text_lim(
            rx + 6,
            ry + 6 + i as i32 * 10,
            line,
            analysis_line_color(line),
            max_chars,
        );
    }
    if total > visible {
        let track_h = (rh - 12).max(1);
        let thumb_h = ((track_h * visible as i32) / total as i32).max(8);
        let sy = ry + 6 + ((track_h - thumb_h) * scroll as i32) / max_scroll.max(1) as i32;
        f.fill(rx + rw - 7, sy, 4, thumb_h, PANEL_LINE);
    }

    // ---- Footer ----------------------------------------------------------
    let fy = y + h - 40;
    f.button(x + 10, fy, 112, 20, "REFRESH [R]", WHITE, 0x000066, false);
    spot(spots, x + 10, fy, 112, 20, Action::MixAnalysisRefresh);
    f.button(
        x + w - 102,
        fy,
        92,
        20,
        "CLOSE [Esc]",
        WHITE,
        0x000044,
        false,
    );
    spot(spots, x + w - 102, fy, 92, 20, Action::MixAnalysisClose);
    f.text_lim(
        x + 132,
        fy + 6,
        &format!(
            "Lines {}-{}/{}   1-6 / Left-Right tab   Up-Down scroll",
            if total == 0 { 0 } else { scroll + 1 },
            (scroll + visible).min(total),
            total
        ),
        0x6688AA,
        ((w - 132 - 110) / 8) as usize,
    );
    f.text(
        x + 10,
        y + h - 14,
        "Offline render with current mixer/limiter - read-only, deterministic",
        0x557799,
    );
}
