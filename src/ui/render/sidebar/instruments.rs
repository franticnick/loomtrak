//! Sidebar instrument list drawing.

use super::*;

pub(crate) fn draw_sidebar_instruments(
    f: &mut Frame,
    app: &App,
    module: &Module,
    spots: &mut Vec<Hotspot>,
) {
    let ox = SIDEBAR_X + 2;
    let oy = SIDEBAR_INSTRUMENTS_Y;
    let ow = SIDEBAR_W - 4;
    let oh = SIDEBAR_INSTRUMENTS_H;
    let total_instruments = module.instruments.len().min(MAX_INSTRUMENTS).max(1);
    let lanes = module.instrument_lanes();
    let has_groups = !module.instrument_groups.is_empty();
    let total_lanes = lanes.len().max(1);
    let visible = SIDEBAR_INSTRUMENTS_VISIBLE;
    let selected_idx =
        (app.selected_instrument.saturating_sub(1) as usize).min(total_instruments - 1);
    let scroll = if has_groups {
        let focus = app.sidebar_instrument_focus_lane(module);
        visible_scroll_offset(app.side_instr_scroll, focus, total_lanes, visible)
    } else {
        app.side_instr_scroll
            .min(total_instruments.saturating_sub(visible))
    };
    let title = if has_groups {
        let gcount = module.instrument_groups.len();
        format!("INSTRUMENTS {:02X} +{}G", total_instruments, gcount)
    } else {
        format!(
            "INSTRUMENTS {:02X}-{:02X}/{:02X}",
            scroll + 1,
            (scroll + visible).min(total_instruments),
            total_instruments
        )
    };
    f.panel(ox, oy, ow, oh, &title, YELLOW);
    let add_x = ox + ow - 40;
    let del_x = ox + ow - 24;
    let btn_y = oy + 1;
    f.button(add_x, btn_y, 14, 10, "+", LGRAY, 0x000066, false);
    spot(spots, add_x, btn_y, 14, 10, Action::OpenAddInstrument);
    f.button(del_x, btn_y, 14, 10, "-", LGRAY, 0x000066, false);
    spot(spots, del_x, btn_y, 14, 10, Action::RemoveInstrument);
    let ly = oy + 12;
    let rh = SIDEBAR_INSTRUMENTS_ROW_H;
    let row_x = ox + 2;
    let row_w = ow - 14;
    let selected_set = app.instrument_selection_within(total_instruments);
    let multi_selected = selected_set.len() > 1;
    for i in 0..visible {
        let lane_idx = scroll + i;
        let Some(lane) = lanes.get(lane_idx).copied() else {
            break;
        };
        let ry = ly + i as i32 * rh;
        match lane {
            InstrumentLane::Group(gi) => {
                let Some(group) = module.instrument_groups.get(gi) else {
                    continue;
                };
                let selected = app.selected_instrument_group == Some(gi);
                let accent = super::pattern::group_accent(gi);
                let bg = if selected {
                    0x1B2A55
                } else {
                    mix_rgb(0x0E1C33, accent, 0.16)
                };
                f.fill(row_x, ry, row_w, rh, bg);
                f.fill(
                    row_x,
                    ry,
                    2,
                    rh,
                    if selected {
                        YELLOW
                    } else {
                        mix_rgb(accent, BLACK, 0.25)
                    },
                );
                f.hline(
                    row_x,
                    ry + rh - 1,
                    row_w,
                    if selected {
                        YELLOW
                    } else {
                        mix_rgb(accent, BLACK, 0.45)
                    },
                );
                f.text(
                    row_x + 4,
                    ry,
                    if group.collapsed { ">" } else { "v" },
                    if selected { YELLOW } else { accent },
                );
                f.text_lim(
                    row_x + 15,
                    ry,
                    &group.name,
                    if selected { YELLOW } else { WHITE },
                    20,
                );
                let rng = format!("{:02X}-{:02X}", group.start + 1, group.start + group.count);
                f.text(
                    row_x + row_w - 44,
                    ry,
                    &rng,
                    if selected {
                        YELLOW
                    } else {
                        mix_rgb(accent, WHITE, 0.25)
                    },
                );
                spot(
                    spots,
                    row_x,
                    ry,
                    row_w,
                    rh,
                    Action::InstrumentGroupSelect(gi),
                );
                spot(spots, row_x, ry, 14, rh, Action::InstrumentGroupToggle(gi));
            }
            InstrumentLane::Instrument(idx) => {
                let ins = &module.instruments[idx];
                let sel = idx == selected_idx;
                let in_range = multi_selected && selected_set.contains(&idx);
                let member_group = module.instrument_group_at(idx).and_then(|gi| {
                    module
                        .instrument_groups
                        .get(gi)
                        .filter(|g| !g.collapsed)
                        .map(|_| gi)
                });
                let has_any = ins.has_samples()
                    || !ins.name.is_empty()
                    || ins.samples.iter().any(|s| !s.name.is_empty());
                let mut bg = if i % 2 == 0 { 0x000C1C } else { PANEL_BG };
                if let Some(gi) = member_group {
                    bg = mix_rgb(bg, super::pattern::group_accent(gi), 0.10);
                }
                if in_range {
                    bg = 0x0D2B55;
                }
                if sel {
                    bg = CURSOR_BG;
                }
                f.fill(row_x, ry, row_w, rh, bg);
                let stripe = if sel {
                    Some(YELLOW)
                } else if let Some(gi) = member_group {
                    Some(mix_rgb(super::pattern::group_accent(gi), BLACK, 0.25))
                } else if in_range {
                    Some(LBLUE)
                } else {
                    None
                };
                if let Some(col) = stripe {
                    f.fill(row_x, ry, 2, rh, col);
                }
                let marker = if sel { ">" } else { " " };
                let display_name = if !ins.name.is_empty() {
                    ins.name.as_str()
                } else if let Some(s) = ins.samples.iter().find(|s| !s.name.is_empty()) {
                    s.name.as_str()
                } else if ins.has_samples() {
                    "(unnamed)"
                } else {
                    "--"
                };
                let sc = if ins.has_samples() {
                    let n = ins.samples.iter().filter(|s| !s.data.is_empty()).count();
                    format!("{:>2}s", n)
                } else {
                    "   ".to_string()
                };
                let txt = format!(
                    "{} {:02X} {:<22} {}",
                    marker,
                    idx + 1,
                    take_chars(display_name, 22),
                    sc
                );
                let col = if sel {
                    YELLOW
                } else if in_range {
                    WHITE
                } else if has_any {
                    LGRAY
                } else {
                    DGRAY
                };
                f.text(ox + 5, ry, &txt, col);
                // Compact color dot marking live generator / SID instruments
                // (plain audio samples leave the gap blank).
                let badge_col = if ins.sid.is_some()
                    || ins.samples.iter().any(|s| {
                        s.generator
                            .as_deref()
                            .is_some_and(|p| p.model == crate::synth::SoundModel::Sid)
                    }) {
                    Some(LMAGENTA)
                } else if ins.samples.iter().any(|s| {
                    s.generator
                        .as_deref()
                        .is_some_and(|p| p.model == crate::synth::SoundModel::Acid)
                }) {
                    Some(LGREEN)
                } else if ins.samples.iter().any(|s| {
                    s.generator
                        .as_deref()
                        .is_some_and(|p| p.model == crate::synth::SoundModel::Synth)
                }) {
                    Some(LCYAN)
                } else if ins.samples.iter().any(|s| {
                    s.generator
                        .as_deref()
                        .is_some_and(|p| p.model == crate::synth::SoundModel::Drum)
                }) {
                    Some(0xFF8833)
                } else if ins.samples.iter().any(|s| {
                    s.generator
                        .as_deref()
                        .is_some_and(|p| p.model == crate::synth::SoundModel::Fx)
                }) {
                    Some(YELLOW)
                } else {
                    None
                };
                if let Some(bc) = badge_col {
                    f.fill(row_x + row_w - 28, ry + 2, 3, 4, bc);
                }
                spot(spots, row_x, ry, row_w, rh, Action::InstrumentSelect(idx));
            }
        }
    }
    if let Some(drag) = app.instrument_drag {
        if drag.active {
            if let Some(src_lane) = lanes
                .iter()
                .position(|lane| matches!(lane, InstrumentLane::Instrument(i) if *i == drag.from))
            {
                if src_lane >= scroll && src_lane < scroll + visible {
                    let sy = ly + (src_lane - scroll) as i32 * rh;
                    f.rect(row_x, sy, row_w, rh, LCYAN);
                }
            }
            if let Some(target) = drag.target {
                if target.lane >= scroll && target.lane < scroll + visible {
                    let ty = ly + (target.lane - scroll) as i32 * rh;
                    f.rect(row_x, ty, row_w, rh, YELLOW);
                }
                let list_top = ly;
                let list_bottom = ly + visible as i32 * rh;
                if target.line_y >= list_top && target.line_y <= list_bottom {
                    let yy = (target.line_y - 1).clamp(list_top, list_bottom - 2);
                    f.hline(row_x, yy, row_w, YELLOW);
                    f.hline(row_x, yy + 1, row_w, YELLOW);
                }
            }
        }
    }
    f.scrollbar_v(
        SIDEBAR_INSTRUMENTS_SCROLL_X,
        SIDEBAR_INSTRUMENTS_SCROLL_Y,
        SIDEBAR_INSTRUMENTS_SCROLL_W,
        SIDEBAR_INSTRUMENTS_SCROLL_H,
        if has_groups {
            total_lanes
        } else {
            total_instruments
        },
        visible,
        scroll,
    );
}
