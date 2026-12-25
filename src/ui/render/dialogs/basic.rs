//! Shared modal frame, message, confirmation, drop-import, and prompt modals.

use super::*;

pub(in crate::ui::render) fn modal_frame(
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

pub(in crate::ui::render) fn draw_message_modal(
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

pub(in crate::ui::render) fn draw_confirm_modal(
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

pub(in crate::ui::render) fn draw_close_confirm_modal(f: &mut Frame, spots: &mut Vec<Hotspot>) {
    let w = 480;
    let h = 120;
    let x = (SCREEN_W as i32 - w) / 2;
    let y = (SCREEN_H as i32 - h) / 2;
    modal_frame(f, spots, x, y, w, h, "Unsaved changes");
    f.text(
        x + 14,
        y + 26,
        "The current song has unsaved changes.",
        WHITE,
    );
    f.text(
        x + 14,
        y + 38,
        "Save your changes before closing LoomTrak?",
        WHITE,
    );
    f.text(
        x + 14,
        y + 58,
        "S = Save & Close    D = Don't Save    Esc = Cancel",
        LBLUE,
    );
    let by = y + h - 30;
    f.button(x + 24, by, 136, 18, "SAVE & CLOSE", YELLOW, 0x000066, false);
    spot(spots, x + 24, by, 136, 18, Action::CloseSave);
    f.button(x + 172, by, 136, 18, "DON'T SAVE", WHITE, 0x000066, false);
    spot(spots, x + 172, by, 136, 18, Action::CloseDiscard);
    f.button(x + 320, by, 136, 18, "CANCEL", WHITE, 0x000066, false);
    spot(spots, x + 320, by, 136, 18, Action::CloseCancel);
}

pub(in crate::ui::render) fn draw_drop_import_modal(
    f: &mut Frame,
    count: usize,
    spots: &mut Vec<Hotspot>,
) {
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

pub(in crate::ui::render) fn draw_prompt_modal(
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
