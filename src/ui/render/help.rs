//! Rendering helpers extracted from the monolithic render module.

use super::*;

pub(super) fn draw_help(f: &mut Frame) {
    draw_help_columns(f, 8, 148, 320, 39, 9, 8, 388);
}

/// Shared two-column cheat-sheet renderer used by both the `--screen help`
/// view and the full manual view inside the `? F1` contextual help overlay.
pub(crate) fn draw_help_columns(
    f: &mut Frame,
    ox: i32,
    oy: i32,
    col_gap: i32,
    max_chars: usize,
    left_row_h: i32,
    right_row_h: i32,
    more_y: i32,
) {
    let left: [(&str, u32); 26] = [
        ("GLOBAL KEYS", YELLOW),
        ("F1 Help  F2 Pattern  F3 Instr/Layers", LGRAY),
        ("Space Play/Pause  Shift+Space Restart", LGRAY),
        ("F5 Song  F6 Pattern  F7 Cursor  F8 Stop", LGRAY),
        ("Shift+F8 Panic  F9 Open  F10 Save", LGRAY),
        ("F11 WAV  F12 Orders  Ctrl+T Tour", LGRAY),
        ("Ctrl+Shift+T Theme  Ctrl+Shift+L Scale", LGRAY),
        ("Ctrl+O Open  Ctrl+S Save  Ctrl+N New", LGRAY),
        ("Ctrl+Shift+D Sound Lab  Ctrl+I Audio", LGRAY),
        ("Ctrl+Z/Y Undo/Redo  Ctrl+F Follow", LGRAY),
        ("Ctrl+PgUp/Dn Song  Ctrl+J Live Jam", LGRAY),
        ("I Info  P Pause/Resume  Esc Stop", LGRAY),
        ("", BLACK),
        ("MOUSE", YELLOW),
        ("Title click=song actions + folder.", LGRAY),
        ("Drag block: Loop?+F5, ^/v transpose.", LGRAY),
        ("Ch hdr: sel, Shift=mute, SOLO/MUTE tag.", LGRAY),
        ("Deck ORDER: lane matrix; left click +P,", LGRAY),
        ("right click -P; wheel selects orders.", LGRAY),
        ("Orders: click=sel, dbl-click=play/jump.", LGRAY),
        ("Jam: click=queue, Shift+click=launch.", LGRAY),
        ("", BLACK),
        ("ENGINE & EXPORT", YELLOW),
        ("Badge XM-LIN / PT-AMI or Orders>Engine:", LGRAY),
        ("switch XM linear / ProTracker periods.", LGRAY),
        ("Ctrl+M exports 4-ch 31-sample MOD.", LGRAY),
    ];
    let right: [(&str, u32); 30] = [
        ("PATTERN EDITOR", YELLOW),
        ("Space Play  Ctrl+Space EDIT/JAZZ", LGRAY),
        ("Arrows  Row/cursor; Shift=select block", LGRAY),
        ("Tab        Next channel", LGRAY),
        ("PgUp/Dn    16 rows; Home/End first/last", LGRAY),
        ("[ / ]      Octave down/up (or - /=)", LGRAY),
        ("Ctrl+1-9/0 Edit step  Ctrl+-/= step", LGRAY),
        ("Ctrl+R     Live record on/off", LGRAY),
        ("Ins insert row  Shift+Del delete row", LGRAY),
        ("Delete     Clear cell or selection", LGRAY),
        ("Ctrl+C/X/V block copy/cut/paste", LGRAY),
        ("Ctrl+Shift+C/X/V track copy/cut/paste", LGRAY),
        ("Ctrl+Shift+F scope all/note+ins/note", LGRAY),
        ("Ctrl+P     Pattern Tools + groove", LGRAY),
        ("Ctrl+W     Pattern wrap next on/off", LGRAY),
        ("Ctrl+H     Chord mode  +Shift = type", LGRAY),
        ("Ctrl+A     Select whole pattern", LGRAY),
        ("Ctrl+E     Interpolate volume/effect", LGRAY),
        ("Ctrl+Sh+Up/Dn transpose +-1 (LOCK=step)", LGRAY),
        ("Ctrl+Sh+PgUp/Dn transpose +-12 octave", LGRAY),
        ("Piano low  Z S X D C V G B H N J M", LGRAY),
        ("Piano high Q 2 W 3 E R 5 T 6 Y 7 U", LGRAY),
        ("1 or `     Note off (edit mode)", LGRAY),
        ("Hex digits edit inst/vol/effect", LGRAY),
        ("VOLUME COLUMN COMMANDS", YELLOW),
        ("V=set vol  D/U=slide  F/G=fine", LGRAY),
        ("S/W=vibrato speed/depth  P=pan", LGRAY),
        ("L/R=pan slide  T=tone portamento", LGRAY),
        ("EFFECT LETTERS (e.g. 047, 448, F06)", YELLOW),
        ("0-9 A-D F H K L P R T X  Y/Z=SID/L3", LGRAY),
    ];
    let mut y = oy;
    for (s, c) in left {
        if !s.is_empty() {
            f.text_lim(ox, y, s, c, max_chars);
        }
        y += left_row_h;
    }
    let mut y = oy;
    for (s, c) in right {
        if !s.is_empty() {
            f.text_lim(ox + col_gap, y, s, c, max_chars);
        }
        y += right_row_h;
    }

    let left_more: [(&str, u32); 15] = [
        ("WINDOW & SIDEBAR", YELLOW),
        ("Drag any edge/corner to resize; 16:9.", LGRAY),
        ("Default opens 1920x1080 (960x540 x2).", LGRAY),
        ("Instruments sidebar: click/wheel.", LGRAY),
        ("Mixer: drag vol bars, M/S, wheel page.", LGRAY),
        ("MSTR=master; FX=Master FX (L=learn).", LGRAY),
        ("ROUTE: sends/duck/automation/macros", LGRAY),
        ("PATTERN BLOCK TIPS", YELLOW),
        ("Ctrl+Shift+U clones current pattern.", LGRAY),
        ("Ctrl+Enter jumps to note's instrument.", LGRAY),
        ("GRID: L3/GR badges jump; Sh+A/S=AC/SL", LGRAY),
        ("LOOM3: 3xx/Fxx slide C38/48-50 accent", LGRAY),
        ("Sound Lab: drag/wheel rotary knobs.", LGRAY),
        ("Enter=FX Assist; Y/Z=SID/L3 PW/res/ct", LGRAY),
        ("", BLACK),
    ];
    let right_more: [(&str, u32); 16] = [
        ("LIVE JAM & SCALE LOCK", YELLOW),
        ("Clips are orders; each loops.", LGRAY),
        ("Click queues; switch at boundary.", LGRAY),
        ("Shift+click launches immediately.", LGRAY),
        ("Enter launches; Space play/stop.", LGRAY),
        ("Piano keys snap to scale (LOCK).", LGRAY),
        ("", BLACK),
        ("SAMPLE EDITOR OPS", YELLOW),
        ("Drag wave=select; loop lane=loop.", LGRAY),
        ("Norm Reverse Crop Silence Fade Amp.", LGRAY),
        ("Space=preview; LoopSel=sel LoopOff=off", LGRAY),
        ("", BLACK),
        ("FILES & CLI", YELLOW),
        ("Enter confirm; Backspace parent; Tab.", LGRAY),
        ("CLI: render/info/export-mod/demo.", LGRAY),
        ("Ctrl+Shift+M Arranger +S Save .loomtrak", LGRAY),
    ];
    let mut y = more_y;
    for (s, c) in left_more {
        if !s.is_empty() {
            f.text_lim(ox, y, s, c, max_chars);
        }
        y += left_row_h;
    }
    let mut y = more_y;
    for (s, c) in right_more {
        if !s.is_empty() {
            f.text_lim(ox + col_gap, y, s, c, max_chars);
        }
        y += right_row_h;
    }
}

pub(super) fn draw_tutorial(f: &mut Frame, app: &App, spots: &mut Vec<Hotspot>) {
    let total = tutorial::step_count().max(1);
    let step_idx = app.tutorial_step.min(total - 1);
    let step = &tutorial::STEPS[step_idx];

    // Header strip with title, lesson number and progress segments.
    f.fill(0, 144, MAIN_W, 16, 0x00002A);
    f.hline(0, 159, MAIN_W, PANEL_LINE);
    f.text(8, 147, "LOOMTRAK ACADEMY  GUIDED TOUR", YELLOW);
    let prog = format!("LESSON {:02}/{:02}", step_idx + 1, total);
    let px = MAIN_W - 8 - prog.chars().count() as i32 * 8;
    f.text(px, 147, &prog, LCYAN);
    let seg_x0 = 278;
    let seg_w = ((px - 10 - seg_x0).max(40) / total as i32 - 4).max(4);
    for i in 0..total {
        let sx = seg_x0 + i as i32 * (seg_w + 4);
        if sx + seg_w >= px - 4 {
            break;
        }
        let col = if i == step_idx {
            YELLOW
        } else if i < step_idx {
            LGREEN
        } else {
            0x224466
        };
        f.fill(sx, 149, seg_w, 6, col);
    }

    // Lesson card.
    let cx = 8;
    let cy = 164;
    let cw = MAIN_W - 16;
    let ch = 326;
    f.fill(cx, cy, cw, ch, PANEL_BG);
    f.rect(cx, cy, cw, ch, PANEL_LINE);
    let tx = cx + 12;
    let tw = cw - 24;
    f.text_scaled(tx, cy + 10, step.title, YELLOW, 2);
    let step_lbl = format!("STEP {:02}", step_idx + 1);
    f.text(
        cx + cw - 12 - step_lbl.chars().count() as i32 * 8,
        cy + 14,
        &step_lbl,
        LBLUE,
    );
    f.hline(tx, cy + 30, tw, PANEL_LINE_DIM);

    // Body paragraphs.
    let max_chars = (tw / 8) as usize;
    let mut y = cy + 38;
    for para in step.body {
        for line in wrap_text(para, max_chars) {
            f.text_lim(tx, y, &line, LGRAY, max_chars);
            y += 10;
        }
        y += 5;
    }

    // Try-it box.
    let box_y = cy + 164;
    let box_h = 80;
    f.fill(tx, box_y, tw, box_h, 0x000818);
    f.rect(tx, box_y, tw, box_h, PANEL_LINE_DIM);
    f.text(tx + 8, box_y + 5, "TRY THIS", YELLOW);
    let mut ty = box_y + 17;
    for item in step.try_it {
        for (i, line) in wrap_text(&format!("- {item}"), max_chars - 4)
            .iter()
            .enumerate()
        {
            let prefix = if i == 0 { "" } else { "  " };
            f.text_lim(tx + 8, ty, &format!("{prefix}{line}"), LCYAN, max_chars - 4);
            ty += 10;
        }
    }

    // Keys strip.
    let keys_y = cy + 250;
    f.fill(tx, keys_y, tw, 26, 0x0A0A18);
    f.rect(tx, keys_y, tw, 26, PANEL_LINE_DIM);
    f.text(tx + 8, keys_y + 9, "KEYS", DGRAY);
    let mut kx = tx + 48;
    for key in step.keys {
        let kw = key.chars().count() as i32 * 8 + 12;
        if kx + kw > tx + tw - 6 {
            break;
        }
        f.fill(kx, keys_y + 5, kw, 16, 0x000044);
        f.rect(kx, keys_y + 5, kw, 16, LBLUE);
        f.text(kx + 6, keys_y + 9, key, WHITE);
        kx += kw + 6;
    }
    f.text_lim(
        tx,
        cy + 286,
        "Use buttons or Left/Right. Ctrl+T returns to this lesson.",
        0x557799,
        max_chars,
    );

    // Footer controls.
    let fy = cy + ch + 6;
    f.button(8, fy, 76, 18, "< PREV", WHITE, 0x000066, false);
    spot(spots, 8, fy, 76, 18, Action::TutorialPrev);
    let next_label = if step_idx + 1 >= total {
        "FINISH"
    } else {
        "NEXT >"
    };
    f.button(88, fy, 84, 18, next_label, WHITE, 0x000066, true);
    spot(spots, 88, fy, 84, 18, Action::TutorialNext);
    if step.target.is_some() {
        let label = format!("OPEN {} >", step.target_label);
        let bw = label.chars().count() as i32 * 8 + 16;
        f.button(178, fy, bw, 18, &label, WHITE, 0x000066, false);
        spot(spots, 178, fy, bw, 18, Action::TutorialOpenTarget);
    }
    f.button(
        MAIN_W - 8 - 84,
        fy,
        84,
        18,
        "EXIT TOUR",
        WHITE,
        0x000066,
        false,
    );
    spot(spots, MAIN_W - 8 - 84, fy, 84, 18, Action::TutorialExit);
}
