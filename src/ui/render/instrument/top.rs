//! Instrument editor top bar.

use super::*;

pub(super) fn draw_instrument_top_bar(
    f: &mut Frame,
    ins_num: u8,
    ins: &Instrument,
    spots: &mut Vec<Hotspot>,
) {
    f.fill(INST_BAR_X, INST_BAR_Y, INST_BAR_W, INST_BAR_H, 0x060E22);
    f.rect(INST_BAR_X, INST_BAR_Y, INST_BAR_W, INST_BAR_H, PANEL_LINE);
    f.text(8, 150, &format!("INS {:02X}/80", ins_num), YELLOW);
    f.button(84, 147, 16, 14, "<", LGRAY, 0x000066, false);
    spot(spots, 84, 147, 16, 14, Action::InstrPrev);
    let iname = if ins.name.is_empty() {
        "(unnamed)"
    } else {
        &ins.name
    };
    f.text_lim(
        104,
        150,
        iname,
        if ins.name.is_empty() { DGRAY } else { WHITE },
        23,
    );
    f.button(296, 147, 16, 14, ">", LGRAY, 0x000066, false);
    spot(spots, 296, 147, 16, 14, Action::InstrNext);
    f.button(318, 147, 88, 14, "Rename INS", LGRAY, 0x000066, false);
    spot(spots, 318, 147, 88, 14, Action::RenameInstrument);
    f.vline(420, 149, 10, PANEL_LINE_DIM);
    f.button(430, 147, 68, 14, "New INS", LGRAY, 0x000066, false);
    spot(spots, 430, 147, 68, 14, Action::NewInstrument);
    f.button(502, 147, 68, 14, "Dup INS", LGRAY, 0x000066, false);
    spot(spots, 502, 147, 68, 14, Action::DuplicateInstrument);
    f.button(574, 147, 104, 14, "Starter Kit", LGRAY, 0x000066, false);
    spot(spots, 574, 147, 104, 14, Action::OpenStarterLayerPicker);
}
