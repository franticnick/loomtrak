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
        FileMode::ExportMod => "EXPORT AS PROTRACKER MOD",
        FileMode::ExportMidi => "EXPORT MIDI FILE",
        FileMode::ImportSample => "IMPORT AUDIO SAMPLE",
    }
}

pub(in crate::ui::render) fn draw_file_modal(
    f: &mut Frame,
    app: &App,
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
            | FileMode::ExportMidi
    );
    let modal_title = if state.mode == FileMode::ImportSample && state.import_as_new {
        "IMPORT AUDIO AS NEW INSTRUMENTS"
    } else {
        file_mode_title(state.mode)
    };
    modal_frame(f, spots, x, y, w, h, modal_title);
    let import_mode = state.mode == FileMode::ImportSample;

    // Current directory line (show the tail if too long), or the typed path
    // editor when active (Ctrl+L / click the DIR line).
    if state.location_focus {
        f.text(x + 10, y + 22, "PATH", YELLOW);
        let fx = x + 44;
        let fw = w - 54;
        let fy = y + 18;
        f.fill(fx, fy, fw, 16, BLACK);
        f.rect(fx, fy, fw, 16, YELLOW);
        let chars: Vec<char> = state.location.chars().collect();
        let cursor = state.location_cursor.min(chars.len());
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
        let cursor_x = fx + 4 + (cursor.saturating_sub(start)) as i32 * 8;
        f.fill(cursor_x, fy + 4, 6, 9, YELLOW);
        spot(spots, fx, fy, fw, 16, Action::FileFocusLocation);
    } else {
        let dir_str = state.dir.display().to_string();
        let max_dir = (((w - 50) / 8).max(1)) as usize;
        let dir_tail: String = {
            let chars: Vec<char> = dir_str.chars().collect();
            if chars.len() > max_dir {
                let mut s = String::from("..");
                s.extend(chars[chars.len() - (max_dir - 2)..].iter());
                s
            } else {
                dir_str
            }
        };
        f.text(x + 10, y + 22, "DIR", DGRAY);
        f.text_lim(x + 36, y + 22, &dir_tail, LCYAN, max_dir);
        spot(spots, x + 10, y + 18, w - 20, 16, Action::FileFocusLocation);
    }

    // List area (narrowed to leave room for the bookmarks panel).
    let lx = x + 10;
    let ly = y + 36;
    let lw = w - 32 - 180;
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
    // Bookmarks panel: click a folder to go there, x removes it, B (or the
    // header button) adds/removes the current folder.
    let bx = FILE_BOOKMARK_X;
    let bw = FILE_BOOKMARK_W;
    f.fill(bx, ly, bw, lh, 0x000008);
    f.rect(bx, ly, bw, lh, PANEL_LINE_DIM);
    let here_bookmarked = app.bookmarks.iter().any(|p| p == &state.dir);
    f.button(
        bx + 2,
        ly + 2,
        bw - 4,
        15,
        if here_bookmarked {
            "REMOVE BOOKMARK [B]"
        } else {
            "BOOKMARK DIR [B]"
        },
        if here_bookmarked { YELLOW } else { LGRAY },
        0x000044,
        here_bookmarked,
    );
    spot(
        spots,
        bx + 2,
        ly + 2,
        bw - 4,
        15,
        Action::FileBookmarkToggle,
    );
    if app.bookmarks.is_empty() {
        f.text(bx + 6, ly + 22, "No bookmarks", DGRAY);
    }
    for (i, bookmark) in app.bookmarks.iter().take(FILE_BOOKMARK_ROWS).enumerate() {
        let ry = ly + 20 + i as i32 * 14;
        if ry + 13 > ly + lh {
            break;
        }
        let current = bookmark == &state.dir;
        let hover_name = bookmark
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| bookmark.display().to_string());
        if current {
            f.fill(bx + 1, ry, bw - 2, 13, 0x1B2A55);
        }
        f.text(bx + 4, ry + 3, "*", if current { YELLOW } else { DGRAY });
        f.text_lim(
            bx + 13,
            ry + 3,
            &hover_name,
            if current { YELLOW } else { LGRAY },
            ((bw - 32) / 8) as usize,
        );
        spot(spots, bx + 1, ry, bw - 16, 13, Action::FileBookmarkGo(i));
        f.text(bx + bw - 13, ry + 3, "x", 0x6688AA);
        spot(
            spots,
            bx + bw - 15,
            ry,
            13,
            13,
            Action::FileBookmarkRemove(i),
        );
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
        f.text_lim(lx, next_y + 2, err, LRED, ((w - 30) / 8) as usize);
    } else if state.location_focus {
        f.text_lim(
            lx,
            next_y + 2,
            "Enter: go to path   Esc: cancel   Tab: next field",
            0x6688AA,
            ((w - 30) / 8) as usize,
        );
    } else {
        let hint = match state.mode {
            FileMode::OpenModule => {
                "Enter/click: open  Backspace: parent  Ctrl+L: path  B: bookmark  Esc: cancel".to_string()
            }
            FileMode::ImportSid => {
                "Enter/click: import SID  Backspace: parent  Ctrl+L: path  B: bookmark  Esc: cancel".to_string()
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
                    "Click/Ctrl/Shift: select  Space: mark  Ctrl+A: all  G: group  Ctrl+L: path  B: bookmark"
                        .to_string()
                } else {
                    "Click/Ctrl/Shift: select  Space: mark  Ctrl+A: all  Ctrl+L: path  B: bookmark".to_string()
                }
            }
            _ => "Enter: save   click file: use name   Tab: focus   F9: load   Ctrl+L: path   B: bookmark".to_string(),
        };
        f.text_lim(lx, next_y + 2, &hint, 0x6688AA, ((w - 30) / 8) as usize);
    }

    // Buttons.
    let by = y + h - 26;
    let confirm_label = match state.mode {
        FileMode::OpenModule => "Open",
        FileMode::ImportSid => "Import SID",
        FileMode::ImportSample => "Import",
        FileMode::SaveModule | FileMode::SaveProject => "Save",
        FileMode::ExportWav
        | FileMode::ExportPatternWav
        | FileMode::ExportMod
        | FileMode::ExportMidi => "Export",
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
