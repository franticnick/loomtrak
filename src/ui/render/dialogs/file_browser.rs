//! File open/save/export/import modal renderer.

use super::*;

pub(in crate::ui::render) fn file_mode_title(mode: FileMode) -> &'static str {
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

pub(in crate::ui::render) fn draw_file_modal(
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
        if chars.len() > 64 {
            let mut s = String::from("..");
            s.extend(chars[chars.len() - 62..].iter());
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
