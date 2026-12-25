//! FX Assist modal renderer.

use super::*;

pub(in crate::ui::render) fn draw_fx_assist_modal(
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

