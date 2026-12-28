//! Instrument editor layer list workspace.

use super::*;

pub(super) fn draw_instrument_layers(
    f: &mut Frame,
    app: &App,
    ins: &Instrument,
    spots: &mut Vec<Hotspot>,
) {
    let legacy_sid = ins.sid.is_some();
    let layer_count = if legacy_sid { 1 } else { ins.samples.len() };
    f.fill(INS_RIGHT_X, INST_BODY_Y, INS_RIGHT_W, INST_BODY_H, PANEL_BG);
    f.rect(
        INS_RIGHT_X,
        INST_BODY_Y,
        INS_RIGHT_W,
        INST_BODY_H,
        PANEL_LINE,
    );
    f.text(264, 169, &format!("LAYERS ({}/16)", layer_count), LBLUE);
    f.text(522, 169, "double-click = edit", 0x446688);

    let cell_h = 10;
    for slot in 0..INS_LIST_ROWS {
        let x = INS_LIST_X;
        let y = INS_LIST_Y + slot as i32 * INS_LIST_ROW_H;
        if legacy_sid && slot == 0 {
            f.fill(x, y, INS_LIST_W, cell_h, CURSOR_BG);
            f.rect(x, y, INS_LIST_W, cell_h, YELLOW);
            f.text(x + 4, y + 1, "00", YELLOW);
            let nm = if ins.name.is_empty() {
                "SID Patch"
            } else {
                ins.name.as_str()
            };
            f.text_lim(x + 24, y + 1, nm, YELLOW, 16);
            f.text(x + INS_LIST_W - 20, y + 1, "SID", LGREEN);
            spot(spots, x, y, INS_LIST_W, cell_h, Action::SampleSelect(0));
        } else if slot < ins.samples.len().min(MAX_SAMPLES_PER_INSTRUMENT) {
            let s = &ins.samples[slot];
            let selected = slot == app.selected_sample;
            let (tag, tag_color) = sample_badge(s);
            let bg = if selected { CURSOR_BG } else { DIM_BG };
            f.fill(x, y, INS_LIST_W, cell_h, bg);
            f.rect(
                x,
                y,
                INS_LIST_W,
                cell_h,
                if selected { YELLOW } else { PANEL_LINE_DIM },
            );
            let nm = if s.name.is_empty() {
                "(unnamed)"
            } else {
                s.name.as_str()
            };
            let name_col = if selected { YELLOW } else { tag_color };
            f.text(
                x + 4,
                y + 1,
                &format!("{:02X}", slot),
                if selected { YELLOW } else { LBLUE },
            );
            f.text_lim(x + 24, y + 1, nm, name_col, 16);
            f.text(
                x + INS_LIST_W - 20,
                y + 1,
                tag,
                if selected { YELLOW } else { tag_color },
            );
            spot(spots, x, y, INS_LIST_W, cell_h, Action::SampleSelect(slot));
        } else {
            // Show all 16 slots as a quiet rack so sparse instruments still
            // read as a structured layer workspace.
            f.fill(x, y, INS_LIST_W, cell_h, 0x070C16);
            f.rect(x, y, INS_LIST_W, cell_h, 0x121A2A);
            f.text(x + 4, y + 1, &format!("{:02X}", slot), 0x27324A);
        }
    }
}
