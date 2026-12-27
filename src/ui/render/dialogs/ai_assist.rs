//! In-app retro VGA AI Assist modal (`CHAT` + `SETTINGS` with local discovery).

use super::*;
use crate::ui::app::{
    AiField, AiTab, AI_LOG_VISIBLE, AI_MODAL_H, AI_MODAL_W, AI_PROVIDER_PRESETS, AI_STARTER_PROMPTS,
};

const AI_W: i32 = AI_MODAL_W;
const AI_H: i32 = AI_MODAL_H;

pub(super) fn draw_ai_assist_modal(f: &mut Frame, app: &App, spots: &mut Vec<Hotspot>) {
    let st = &app.ai_state;
    let (x, y, _, _) = st.modal_rect();
    let title = if st.configured {
        format!("AI ASSIST   [{}]", take_chars(&st.config.model, 24))
    } else {
        "AI ASSIST   [NOT CONFIGURED]".to_string()
    };
    modal_frame(f, spots, x, y, AI_W, AI_H, &title);

    // ---- Top tab bar ----
    let ty = y + 22;
    f.button(
        x + 10,
        ty,
        74,
        16,
        "CHAT",
        if st.tab == AiTab::Chat { YELLOW } else { LGRAY },
        if st.tab == AiTab::Chat {
            0x102850
        } else {
            0x000044
        },
        st.tab == AiTab::Chat,
    );
    spot(spots, x + 10, ty, 74, 16, Action::AiTab(AiTab::Chat));
    f.button(
        x + 90,
        ty,
        92,
        16,
        "SETTINGS",
        if st.tab == AiTab::Settings {
            YELLOW
        } else {
            LGRAY
        },
        if st.tab == AiTab::Settings {
            0x102850
        } else {
            0x000044
        },
        st.tab == AiTab::Settings,
    );
    spot(spots, x + 90, ty, 92, 16, Action::AiTab(AiTab::Settings));

    let mcp_txt = match &app.mcp_bridge {
        Some(b) => format!("MCP LIVE :{}", b.port),
        None => "MCP HEADLESS".to_string(),
    };
    f.text(
        x + AI_W - 14 - mcp_txt.chars().count() as i32 * 8,
        ty + 4,
        &mcp_txt,
        if app.mcp_bridge.is_some() {
            LGREEN
        } else {
            DGRAY
        },
    );

    if st.tab == AiTab::Settings {
        draw_ai_settings_tab(f, st, x, y + 46, spots);
    } else {
        draw_ai_chat_tab(f, st, x, y + 46, spots);
    }

    // ---- Footer ----
    let fy = y + AI_H - 26;
    f.text(
        x + 12,
        fy + 4,
        "Keys stored in ai_config (0600), never in .loomtrak.",
        0x557799,
    );
    f.button(x + AI_W - 86, fy, 76, 18, "CLOSE", WHITE, 0x000066, true);
    spot(spots, x + AI_W - 86, fy, 76, 18, Action::AiClose);

    draw_ai_write_confirm(f, st, x, y, spots);
}

/// Modal confirmation shown before AI Assist executes a file-writing tool.
fn draw_ai_write_confirm(
    f: &mut Frame,
    st: &crate::ui::app::AiAssistState,
    x: i32,
    y: i32,
    spots: &mut Vec<Hotspot>,
) {
    let Some(pending) = st.pending_write.as_ref() else {
        return;
    };
    let req = &pending.request;
    let ow = AI_W - 56;
    let oh = 174;
    let ox = x + 28;
    let oy = y + 120;
    f.fill(ox, oy, ow, oh, 0x1A1204);
    f.rect(ox, oy, ow, oh, YELLOW);
    f.rect(ox + 2, oy + 2, ow - 4, oh - 4, 0x5A4208);
    f.text(ox + 14, oy + 12, "CONFIRM FILE WRITE", YELLOW);
    f.text_lim(ox + 14, oy + 30, &req.action, WHITE, 72);
    f.text(ox + 14, oy + 48, "Destination:", LBLUE);
    let clean: String = req
        .path
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let path_lines = wrap_text(&clean, 74);
    for (i, line) in path_lines.iter().take(3).enumerate() {
        f.text_lim(ox + 14, oy + 62 + i as i32 * 13, line, LCYAN, 76);
    }
    if path_lines.len() > 3 {
        f.text(ox + 14, oy + 101, "...", LCYAN);
    }
    f.text_lim(
        ox + 14,
        oy + 118,
        "Enter = ALLOW   Esc = DENY   AI requested this file write",
        DGRAY,
        72,
    );
    let by = oy + 140;
    let allow_x = ox + ow - 202;
    f.button(allow_x, by, 90, 22, "ALLOW", WHITE, 0x105024, true);
    spot(spots, allow_x, by, 90, 22, Action::AiWriteAllow);
    let deny_x = ox + ow - 102;
    f.button(deny_x, by, 90, 22, "DENY", YELLOW, 0x3A1A06, true);
    spot(spots, deny_x, by, 90, 22, Action::AiWriteDeny);
}

fn draw_ai_chat_tab(
    f: &mut Frame,
    st: &crate::ui::app::AiAssistState,
    x: i32,
    y0: i32,
    spots: &mut Vec<Hotspot>,
) {
    let bx = x + 10;
    let bw = AI_W - 20;
    let log_h = 262;
    f.fill(bx, y0, bw, log_h, 0x000814);
    f.rect(bx, y0, bw, log_h, PANEL_LINE);

    // Flatten wrapped chat lines so scrolling & wrapping are crisp.
    let mut lines: Vec<(u32, String)> = Vec::new();
    for entry in &st.log {
        let (prefix, col) = match entry.role {
            "YOU" => ("YOU> ", YELLOW),
            "TOOL" => ("  ", LCYAN),
            "ERR" => ("ERR> ", LRED),
            _ => ("AI > ", LGREEN),
        };
        let wrapped = wrap_text(&entry.text, 74);
        for (i, line) in wrapped.into_iter().enumerate() {
            if i == 0 {
                lines.push((col, format!("{prefix}{line}")));
            } else {
                lines.push((col, format!("     {line}")));
            }
        }
    }
    if st.busy {
        let elapsed = st
            .started_at
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        let spin = ['|', '/', '-', '\\'][((elapsed * 8.0) as usize) % 4];
        if let Some(p) = &st.progress {
            if !p.stream_text.is_empty() {
                let wrapped = wrap_text(&p.stream_text, 74);
                for (i, line) in wrapped.into_iter().enumerate() {
                    if i == 0 {
                        lines.push((LGREEN, format!("AI > {line}")));
                    } else {
                        lines.push((LGREEN, format!("     {line}")));
                    }
                }
            } else {
                lines.push((
                    YELLOW,
                    format!(
                        "AI > [{spin}] R{}/{} {} ({:.1}s)",
                        p.round, p.max_rounds, p.phase, elapsed
                    ),
                ));
            }
        } else {
            lines.push((YELLOW, format!("AI > [{spin}] Working... ({elapsed:.1}s)")));
        }
    }
    let start = lines.len().saturating_sub(AI_LOG_VISIBLE);
    for (i, (col, text)) in lines.iter().skip(start).take(AI_LOG_VISIBLE).enumerate() {
        f.text_lim(bx + 8, y0 + 8 + i as i32 * 15, text, *col, 80);
    }

    // Live progress / tok/s / setup status strip.
    let sy = y0 + log_h + 4;
    let needs_setup = !st.busy && !st.configured && st.last_stats.is_none();
    f.fill(
        bx,
        sy,
        bw,
        18,
        if st.busy {
            0x0A1C36
        } else if needs_setup {
            0x2A1A04
        } else {
            0x040B16
        },
    );
    f.rect(
        bx,
        sy,
        bw,
        18,
        if st.busy {
            LCYAN
        } else if needs_setup {
            YELLOW
        } else {
            PANEL_LINE
        },
    );
    let (status_txt, status_col) = if st.busy {
        let elapsed = st
            .started_at
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        let spin = ['|', '/', '-', '\\'][((elapsed * 8.0) as usize) % 4];
        if let Some(p) = &st.progress {
            let speed = if p.tokens > 0 && p.tok_per_sec > 0.0 {
                format!("{}t {:.1} tok/s", p.tokens, p.tok_per_sec)
            } else if p.tokens > 0 {
                format!("{}t", p.tokens)
            } else {
                "waiting".to_string()
            };
            (
                format!(
                    "{spin} R{}/{} {:4.1}s | {:14} | {}",
                    p.round, p.max_rounds, elapsed, speed, p.phase
                ),
                YELLOW,
            )
        } else {
            (format!("{spin} Working... {:4.1}s", elapsed), YELLOW)
        }
    } else if let Some(stats) = &st.last_stats {
        (format!("Last turn: {stats}"), LCYAN)
    } else if needs_setup {
        (
            "Setup required: local AI or API key in SETTINGS".to_string(),
            YELLOW,
        )
    } else {
        ("Ready - streaming + live tok/s enabled".to_string(), DGRAY)
    };
    f.text_lim(
        bx + 6,
        sy + 5,
        &status_txt,
        status_col,
        if needs_setup { 65 } else { 82 },
    );
    if needs_setup {
        let btn_w = 112;
        let btn_x = bx + bw - btn_w - 2;
        f.button(
            btn_x,
            sy + 1,
            btn_w,
            16,
            "OPEN SETTINGS",
            YELLOW,
            0x3A2400,
            true,
        );
        spot(
            spots,
            btn_x,
            sy + 1,
            btn_w,
            16,
            Action::AiTab(AiTab::Settings),
        );
    }

    // Quick starter prompt chips.
    let cy = sy + 22;
    let chip_w = (bw - 8) / 3;
    for (idx, prompt) in AI_STARTER_PROMPTS.iter().enumerate() {
        let cx = bx + idx as i32 * (chip_w + 4);
        let short = match idx {
            0 => "Acid 126 BPM",
            1 => "Analyze mix",
            _ => "Arrange & fix",
        };
        let _ = prompt;
        f.button(cx, cy, chip_w, 16, short, LCYAN, 0x001A2C, false);
        spot(spots, cx, cy, chip_w, 16, Action::AiUseStarter(idx));
    }

    // Prompt input bar + SEND / UNDO / CLR.
    let iy = cy + 22;
    let iw = bw - 196;
    let focused = st.focus == AiField::Prompt;
    f.fill(bx, iy, iw, 22, if focused { 0x0E2244 } else { BLACK });
    f.rect(bx, iy, iw, 22, if focused { YELLOW } else { PANEL_LINE });
    if st.prompt.is_empty() {
        f.text_lim(
            bx + 6,
            iy + 7,
            "Type a request (Enter to send)...",
            DGRAY,
            56,
        );
        if focused {
            f.fill(bx + 6, iy + 5, 2, 12, YELLOW);
        }
    } else {
        let max_vis = 55usize;
        let (vis, caret_col) = cursor_window(&st.prompt, st.cursor, max_vis);
        f.text_lim(bx + 6, iy + 7, &vis, WHITE, max_vis);
        if focused {
            let cx = bx + 6 + caret_col as i32 * 8;
            f.fill(cx, iy + 5, 2, 12, YELLOW);
        }
    }
    spot(spots, bx, iy, iw, 22, Action::AiFocus(AiField::Prompt));

    let sx = bx + iw + 6;
    f.button(
        sx,
        iy,
        66,
        22,
        if st.busy { "..." } else { "SEND" },
        WHITE,
        if st.busy { 0x222233 } else { 0x105024 },
        !st.busy,
    );
    spot(spots, sx, iy, 66, 22, Action::AiSend);
    f.button(sx + 72, iy, 58, 22, "UNDO", YELLOW, 0x2A2006, false);
    spot(spots, sx + 72, iy, 58, 22, Action::Undo);
    f.button(sx + 136, iy, 54, 22, "CLR", LGRAY, 0x260A0A, false);
    spot(spots, sx + 136, iy, 54, 22, Action::AiClear);
}

fn draw_ai_settings_tab(
    f: &mut Frame,
    st: &crate::ui::app::AiAssistState,
    x: i32,
    y0: i32,
    spots: &mut Vec<Hotspot>,
) {
    let bx = x + 10;
    let bw = AI_W - 20;
    f.fill(bx, y0, bw, 352, 0x000814);
    f.rect(bx, y0, bw, 352, PANEL_LINE);

    // Quick provider presets.
    f.text(bx + 10, y0 + 10, "PRESETS", LBLUE);
    let mut px = bx + 84;
    for (idx, (name, _, _)) in AI_PROVIDER_PRESETS.iter().enumerate() {
        f.button(px, y0 + 6, 98, 16, name, LCYAN, 0x001E34, false);
        spot(spots, px, y0 + 6, 98, 16, Action::AiPreset(idx));
        px += 104;
    }

    // Editable fields.
    let draw_field = |f: &mut Frame,
                      spots: &mut Vec<Hotspot>,
                      fy: i32,
                      label: &str,
                      val: String,
                      field: AiField| {
        let active = st.focus == field;
        f.text(bx + 10, fy + 4, label, LBLUE);
        f.fill(
            bx + 94,
            fy,
            bw - 106,
            18,
            if active { 0x0E2244 } else { BLACK },
        );
        f.rect(
            bx + 94,
            fy,
            bw - 106,
            18,
            if active { YELLOW } else { PANEL_LINE_DIM },
        );
        if active {
            let (vis, caret_col) = cursor_window(&val, st.cursor, 65);
            f.text_lim(bx + 100, fy + 5, &vis, WHITE, 66);
            let cx = bx + 100 + caret_col as i32 * 8;
            f.fill(cx, fy + 3, 2, 12, YELLOW);
        } else {
            f.text_lim(bx + 100, fy + 5, &val, WHITE, 66);
        }
        spot(spots, bx + 94, fy, bw - 106, 18, Action::AiFocus(field));
    };

    draw_field(
        f,
        spots,
        y0 + 36,
        "BASE URL",
        st.config.base_url.clone(),
        AiField::BaseUrl,
    );
    draw_field(
        f,
        spots,
        y0 + 62,
        "MODEL",
        st.config.model.clone(),
        AiField::Model,
    );
    let masked = if st.config.api_key.is_empty() {
        "(empty - or set OPENAI_API_KEY)".to_string()
    } else if st.focus == AiField::ApiKey {
        "*".repeat(st.config.api_key.chars().count().min(32))
    } else {
        "******** (saved)".to_string()
    };
    draw_field(f, spots, y0 + 88, "API KEY", masked, AiField::ApiKey);

    let ay = y0 + 118;
    f.button(bx + 94, ay, 108, 18, "SAVE SETTINGS", WHITE, 0x105024, true);
    spot(spots, bx + 94, ay, 108, 18, Action::AiSaveConfig);
    f.button(
        bx + 210,
        ay,
        134,
        18,
        if st.scanning {
            "SCANNING..."
        } else {
            "SCAN LOCAL AI"
        },
        LCYAN,
        0x001E34,
        !st.scanning,
    );
    spot(spots, bx + 210, ay, 134, 18, Action::AiScanLocal);

    // Discovered local models list.
    let ly = y0 + 150;
    f.text(
        bx + 10,
        ly,
        "LOCAL MODELS (Ollama :11434, llama.cpp :8080, LM Studio :1234)",
        LBLUE,
    );
    f.fill(bx + 10, ly + 14, bw - 20, 174, BLACK);
    f.rect(bx + 10, ly + 14, bw - 20, 174, PANEL_LINE_DIM);
    if st.discovered.is_empty() {
        f.text(
            bx + 20,
            ly + 32,
            if st.scanning {
                "Probing local servers..."
            } else {
                "Click SCAN LOCAL AI to detect running Ollama / llama.cpp models."
            },
            DGRAY,
        );
    } else {
        for (idx, m) in st.discovered.iter().take(9).enumerate() {
            let ry = ly + 18 + idx as i32 * 18;
            let active = st.config.model == m.model && st.config.base_url == m.base_url;
            f.fill(
                bx + 14,
                ry,
                bw - 28,
                16,
                if active { 0x1B3260 } else { 0x0A1424 },
            );
            f.rect(
                bx + 14,
                ry,
                bw - 28,
                16,
                if active { YELLOW } else { PANEL_LINE_DIM },
            );
            let label = format!("{:<10}  {}   ({})", m.provider, m.model, m.base_url);
            f.text_lim(
                bx + 20,
                ry + 4,
                &label,
                if active { YELLOW } else { WHITE },
                76,
            );
            spot(
                spots,
                bx + 14,
                ry,
                bw - 28,
                16,
                Action::AiSelectDiscovered(idx),
            );
        }
    }
}

fn cursor_window(s: &str, cursor: usize, max_chars: usize) -> (String, usize) {
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len();
    let cur = cursor.min(len);
    if len <= max_chars {
        return (s.to_string(), cur);
    }
    let start = if cur >= max_chars {
        cur + 1 - max_chars
    } else {
        0
    };
    let end = (start + max_chars).min(len);
    let vis: String = chars[start..end].iter().collect();
    (vis, cur.saturating_sub(start))
}
