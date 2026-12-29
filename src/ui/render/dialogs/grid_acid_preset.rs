//! GRID LOOM3 preset picker modal (built-in + user-created presets).

use super::*;
use crate::preset_store::is_custom_index;

pub(super) fn draw_grid_acid_preset_modal(
    f: &mut Frame,
    state: &GridAcidPresetState,
    spots: &mut Vec<Hotspot>,
) {
    let (x, y, w, h) = grid_acid_preset_modal_rect();
    let (title, subtitle) = match state.target {
        crate::ui::app::AcidPresetTarget::Grid => {
            ("LOOM3 PRESETS", "LOOM3 preset for this instrument:")
        }
        crate::ui::app::AcidPresetTarget::NewInstrument { .. } => (
            "NEW LOOM3 INSTRUMENT",
            "LOOM3 preset for the new instrument:",
        ),
        crate::ui::app::AcidPresetTarget::NewGrid => {
            ("NEW LOOM3 GRID", "LOOM3 preset for the new 16-step GRID:")
        }
    };
    modal_frame(f, spots, x, y, w, h, title);
    f.text_lim(x + 14, y + 22, subtitle, LGRAY, ((w - 28) / 8) as usize);
    let lx = x + 12;
    let ly = y + 36;
    let lw = w - 24;
    let visible = crate::ui::layout::GRID_ACID_PRESET_VISIBLE;
    let row_h = crate::ui::layout::GRID_ACID_PRESET_ROW_H;
    let total = state.entries.len();
    let max_scroll = total.saturating_sub(visible);
    let scroll = state.scroll.min(max_scroll);
    for row in 0..visible {
        let i = scroll + row;
        if i >= total {
            break;
        }
        let idx = state.entries[i];
        let selected = i == state.selected.min(total.saturating_sub(1));
        let custom = is_custom_index(idx);
        let name = state.label(idx);
        let ry = ly + row as i32 * row_h;
        f.fill(
            lx,
            ry,
            lw - 10,
            row_h - 1,
            if selected {
                CURSOR_BG
            } else if row % 2 == 0 {
                0x000C1C
            } else {
                PANEL_BG
            },
        );
        f.rect(
            lx,
            ry,
            lw - 10,
            row_h - 1,
            if selected { YELLOW } else { PANEL_LINE_DIM },
        );
        f.text_lim(
            lx + 5,
            ry + 3,
            &format!(
                "{:02}{} {}",
                i + 1,
                if custom { "*" } else { " " },
                take_chars(&name, 18)
            ),
            if selected {
                YELLOW
            } else if custom {
                LGREEN
            } else {
                0xFF8833
            },
            27,
        );
        spot(
            spots,
            lx,
            ry,
            lw - 10,
            row_h - 1,
            Action::GridAcidPresetApply(idx),
        );
    }
    if total > visible {
        f.scrollbar_v(
            lx + lw - 8,
            ly,
            7,
            visible as i32 * row_h - 1,
            total,
            visible,
            scroll,
        );
    }
    if !state.message.is_empty() {
        f.text_lim(x + 12, y + h - 36, &state.message, LRED, 40);
    }
    f.text_lim(
        x + 12,
        y + h - 21,
        "Wheel/Up/Dn Enter/click Esc",
        0x6688AA,
        28,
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
        Action::GridAcidPresetCancel,
    );
}
