//! Startup Welcome dialog: pixel-art logo, version pill, update checker
//! banner, inline crash recovery, recent projects, demos, and templates.

use super::*;
use crate::ui::icon;
use crate::updater;
use std::path::Path;

const WL_W: i32 = 656;
const WL_H: i32 = 416;

fn draw_logo_2x(f: &mut Frame, x: i32, y: i32) {
    let Ok(pixels) = icon::pixels_32() else {
        return;
    };
    for py in 0..32i32 {
        for px in 0..32i32 {
            let argb = pixels[(py as usize) * 32 + (px as usize)];
            if (argb >> 24) == 0 {
                continue;
            }
            let rgb = argb & 0x00FF_FFFF;
            f.fill(x + px * 2, y + py * 2, 2, 2, rgb);
        }
    }
}

pub(super) fn draw_welcome_modal(f: &mut Frame, app: &App, spots: &mut Vec<Hotspot>) {
    let x = (SCREEN_W as i32 - WL_W) / 2;
    let y = (SCREEN_H as i32 - WL_H) / 2;
    modal_frame(f, spots, x, y, WL_W, WL_H, "WELCOME TO LOOMTRAK");

    // ---- Header banner with 2× pixel-art logo & version pill ----
    let hy = y + 20;
    f.fill(x + 8, hy, WL_W - 16, 72, 0x040C1C);
    f.rect(x + 8, hy, WL_W - 16, 72, PANEL_LINE);
    draw_logo_2x(f, x + 16, hy + 4);
    let title_x = x + 92;
    let title_w = 8 * 8; // "LOOMTRAK" = 8 glyphs at the 8px advance
    f.text_scaled(title_x, hy + 10, "LOOM", LCYAN, 3);
    f.text_scaled(title_x + 4 * 8, hy + 10, "TRAK", YELLOW, 3);
    let ver = format!("v{}", updater::CURRENT_VERSION);
    let vx = title_x + title_w + 10;
    f.fill(vx, hy + 16, ver.len() as i32 * 8 + 12, 16, 0x0E2A40);
    f.rect(vx, hy + 16, ver.len() as i32 * 8 + 12, 16, LCYAN);
    f.text(vx + 6, hy + 20, &ver, WHITE);
    f.text(
        x + 92,
        hy + 44,
        "Dual-engine retro tracker (XM + MOD + SID + LOOM3)",
        LGRAY,
    );
    f.text(
        x + 92,
        hy + 56,
        "Continue a song, pick a template, or launch a demo.",
        0x6688AA,
    );

    // ---- Update status strip ----
    let mut cur_y = hy + 78;
    let ux = x + 8;
    let uw = WL_W - 16;
    let uh = 22;
    match &app.update_status {
        UpdateStatus::Available(info) => {
            f.fill(ux, cur_y, uw, uh, 0x0A2616);
            f.rect(ux, cur_y, uw, uh, LGREEN);
            let msg = format!(
                "Update available: {} (current v{})",
                info.tag,
                updater::CURRENT_VERSION
            );
            f.text_lim(ux + 8, cur_y + 7, &msg, LGREEN, 48);
            f.button(
                ux + uw - 186,
                cur_y + 3,
                108,
                16,
                "UPDATE & INST",
                WHITE,
                0x105024,
                true,
            );
            spot(
                spots,
                ux + uw - 186,
                cur_y + 3,
                108,
                16,
                Action::UpdateInstall,
            );
            f.button(
                ux + uw - 74,
                cur_y + 3,
                68,
                16,
                "NOTES",
                LGRAY,
                0x000066,
                false,
            );
            spot(
                spots,
                ux + uw - 74,
                cur_y + 3,
                68,
                16,
                Action::UpdateOpenReleasePage,
            );
        }
        UpdateStatus::Checking => {
            f.fill(ux, cur_y, uw, uh, 0x081424);
            f.rect(ux, cur_y, uw, uh, PANEL_LINE_DIM);
            f.text(ux + 8, cur_y + 7, "Checking GitHub for updates...", LCYAN);
        }
        UpdateStatus::Downloading(tag) => {
            f.fill(ux, cur_y, uw, uh, 0x081C2E);
            f.rect(ux, cur_y, uw, uh, YELLOW);
            f.text_lim(
                ux + 8,
                cur_y + 7,
                &format!("Downloading LoomTrak {tag} and verifying SHA-256..."),
                YELLOW,
                64,
            );
        }
        UpdateStatus::UpToDate => {
            f.fill(ux, cur_y, uw, uh, 0x081424);
            f.rect(ux, cur_y, uw, uh, PANEL_LINE_DIM);
            f.text(
                ux + 8,
                cur_y + 7,
                &format!("You are up to date (v{}).", updater::CURRENT_VERSION),
                LGREEN,
            );
            f.button(
                ux + uw - 84,
                cur_y + 3,
                78,
                16,
                "CHECK",
                LGRAY,
                0x000066,
                false,
            );
            spot(spots, ux + uw - 84, cur_y + 3, 78, 16, Action::UpdateCheck);
        }
        UpdateStatus::Installed(label) => {
            f.fill(ux, cur_y, uw, uh, 0x0A2616);
            f.rect(ux, cur_y, uw, uh, LGREEN);
            f.text_lim(ux + 8, cur_y + 7, &format!("Update: {label}"), LGREEN, 54);
            f.button(
                ux + uw - 84,
                cur_y + 3,
                78,
                16,
                "RELEASES",
                LGRAY,
                0x000066,
                false,
            );
            spot(
                spots,
                ux + uw - 84,
                cur_y + 3,
                78,
                16,
                Action::UpdateOpenReleasePage,
            );
        }
        UpdateStatus::Error(err) => {
            f.fill(ux, cur_y, uw, uh, 0x1A1014);
            f.rect(ux, cur_y, uw, uh, PANEL_LINE_DIM);
            f.text_lim(
                ux + 8,
                cur_y + 7,
                &format!("Update check: {err}"),
                DGRAY,
                62,
            );
            f.button(
                ux + uw - 84,
                cur_y + 3,
                78,
                16,
                "RETRY",
                LGRAY,
                0x000066,
                false,
            );
            spot(spots, ux + uw - 84, cur_y + 3, 78, 16, Action::UpdateCheck);
        }
        UpdateStatus::Idle => {
            f.fill(ux, cur_y, uw, uh, 0x081424);
            f.rect(ux, cur_y, uw, uh, PANEL_LINE_DIM);
            f.text(
                ux + 8,
                cur_y + 7,
                "Updates: ready to check GitHub releases",
                DGRAY,
            );
            f.button(
                ux + uw - 108,
                cur_y + 3,
                102,
                16,
                "CHECK UPDATES",
                LGRAY,
                0x000066,
                false,
            );
            spot(
                spots,
                ux + uw - 108,
                cur_y + 3,
                102,
                16,
                Action::UpdateCheck,
            );
        }
    }
    cur_y += uh + 6;

    // ---- Optional inline Crash Recovery banner ----
    let has_recovery = app
        .autosave_recovery_path
        .as_ref()
        .is_some_and(|p| p.is_file());
    if has_recovery {
        f.fill(ux, cur_y, uw, 24, 0x2A1A04);
        f.rect(ux, cur_y, uw, 24, YELLOW);
        let name_hint = app
            .autosave_recovery_path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p.with_extension("path")).ok())
            .and_then(|s| {
                Path::new(s.trim())
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
            })
            .unwrap_or_else(|| "previous unsaved session".to_string());
        f.text_lim(
            ux + 8,
            cur_y + 8,
            &format!("Recover unsaved changes: {name_hint}"),
            YELLOW,
            52,
        );
        f.button(
            ux + uw - 156,
            cur_y + 4,
            74,
            16,
            "RECOVER",
            WHITE,
            0x553300,
            true,
        );
        spot(
            spots,
            ux + uw - 156,
            cur_y + 4,
            74,
            16,
            Action::WelcomeRecoverAutosave,
        );
        f.button(
            ux + uw - 76,
            cur_y + 4,
            70,
            16,
            "DISCARD",
            LGRAY,
            0x2A0A0A,
            false,
        );
        spot(
            spots,
            ux + uw - 76,
            cur_y + 4,
            70,
            16,
            Action::WelcomeDiscardAutosave,
        );
        cur_y += 30;
    }

    // ---- Two-column body ----
    let col_h = (y + WL_H - 36) - cur_y;
    let lw = 314;
    let lx = x + 8;
    let rx = lx + lw + 12;
    let rw = WL_W - 16 - lw - 12;

    // Left column: Recent projects + Open + Demos.
    f.fill(lx, cur_y, lw, col_h, 0x000816);
    f.rect(lx, cur_y, lw, col_h, PANEL_LINE);
    f.text(lx + 8, cur_y + 6, "CONTINUE / RECENT PROJECTS", LBLUE);
    let mut ry = cur_y + 22;
    if app.recent_projects.is_empty() {
        f.text(lx + 10, ry + 10, "No recent projects yet.", DGRAY);
        f.text(
            lx + 10,
            ry + 24,
            "Saved/opened songs appear here.",
            0x445566,
        );
    } else {
        for (idx, path) in app
            .recent_projects
            .iter()
            .take(MAX_RECENT_PROJECTS)
            .enumerate()
        {
            let fname = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.to_string_lossy().to_string());
            let parent = path
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            f.fill(
                lx + 6,
                ry,
                lw - 12,
                24,
                if idx % 2 == 0 { 0x0A1628 } else { 0x060E1C },
            );
            f.rect(lx + 6, ry, lw - 12, 24, PANEL_LINE_DIM);
            f.text_lim(lx + 12, ry + 3, &fname, WHITE, 35);
            if !parent.is_empty() {
                f.text_lim(lx + 12, ry + 13, &parent, 0x557799, 35);
            }
            spot(
                spots,
                lx + 6,
                ry,
                lw - 12,
                24,
                Action::WelcomeOpenRecent(idx),
            );
            ry += 27;
        }
    }

    let open_y = cur_y + col_h - 88;
    f.button(
        lx + 6,
        open_y,
        lw - 12,
        18,
        "OPEN FILE... (Ctrl+O)",
        LCYAN,
        0x001E34,
        false,
    );
    spot(spots, lx + 6, open_y, lw - 12, 18, Action::WelcomeOpenFile);

    let demo_y = open_y + 26;
    f.text(lx + 8, demo_y - 4, "DEMOS", LBLUE);
    let bw = (lw - 18) / 2;
    f.button(
        lx + 6,
        demo_y + 8,
        bw,
        20,
        "Midnight Acid",
        YELLOW,
        0x1A1804,
        false,
    );
    spot(
        spots,
        lx + 6,
        demo_y + 8,
        bw,
        20,
        Action::WelcomeOpenDemo(0),
    );
    f.button(
        lx + 12 + bw,
        demo_y + 8,
        bw,
        20,
        "Neon Circuit",
        LCYAN,
        0x001A2C,
        false,
    );
    spot(
        spots,
        lx + 12 + bw,
        demo_y + 8,
        bw,
        20,
        Action::WelcomeOpenDemo(1),
    );
    f.button(
        lx + 6,
        demo_y + 30,
        lw - 12,
        20,
        "Firebreather",
        LRED,
        0x240A04,
        false,
    );
    spot(
        spots,
        lx + 6,
        demo_y + 30,
        lw - 12,
        20,
        Action::WelcomeOpenDemo(2),
    );

    // Right column: Project templates.
    f.fill(rx, cur_y, rw, col_h, 0x000816);
    f.rect(rx, cur_y, rw, col_h, PANEL_LINE);
    f.text(rx + 8, cur_y + 6, "START NEW FROM TEMPLATE", LBLUE);
    let mut ty = cur_y + 22;
    let card_h = ((col_h - 32) / 4 - 4).clamp(32, 48);
    for (idx, (title, desc)) in PROJECT_TEMPLATES.iter().enumerate() {
        let bg = if idx == 1 { 0x141808 } else { 0x0A1628 };
        let border = if idx == 1 { 0x886622 } else { PANEL_LINE_DIM };
        f.fill(rx + 6, ty, rw - 12, card_h, bg);
        f.rect(rx + 6, ty, rw - 12, card_h, border);
        f.text(
            rx + 12,
            ty + 6,
            title,
            if idx == 1 { YELLOW } else { WHITE },
        );
        f.text_lim(rx + 12, ty + 20, desc, 0x7799BB, 36);
        spot(
            spots,
            rx + 6,
            ty,
            rw - 12,
            card_h,
            Action::WelcomeNewTemplate(idx as u8),
        );
        ty += card_h + 5;
    }

    // ---- Footer ----
    let fy = y + WL_H - 28;
    let show_lbl = if app.show_welcome {
        "[x] Show on startup"
    } else {
        "[ ] Show on startup"
    };
    f.button(
        x + 8,
        fy,
        174,
        18,
        show_lbl,
        LGRAY,
        0x000044,
        app.show_welcome,
    );
    spot(spots, x + 8, fy, 174, 18, Action::WelcomeToggleShow);

    let upd_lbl = if app.check_updates_enabled {
        "[x] Check updates"
    } else {
        "[ ] Check updates"
    };
    f.button(
        x + 190,
        fy,
        162,
        18,
        upd_lbl,
        LGRAY,
        0x000044,
        app.check_updates_enabled,
    );
    spot(spots, x + 190, fy, 162, 18, Action::WelcomeToggleUpdates);

    f.button(x + WL_W - 88, fy, 80, 18, "CLOSE", WHITE, 0x000066, true);
    spot(spots, x + WL_W - 88, fy, 80, 18, Action::WelcomeClose);
}
