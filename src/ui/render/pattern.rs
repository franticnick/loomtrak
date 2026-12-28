//! Pattern editor rendering: header/group banners, row grid, toolbar and menus.

use super::*;

mod controls;
mod header;
mod rows;

pub(crate) use controls::*;
pub(crate) use header::*;
use rows::draw_pattern_rows;

pub(super) fn draw_pattern(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    let group_levels = group_activity_levels(eng, module);
    let lanes = draw_pattern_header(f, app, eng, module, &group_levels, spots);
    let pat_idx = app.current_pattern_index(module);
    let Some(pat) = module.pattern_at(pat_idx) else {
        f.text_center(MAIN_W / 2, 240, "Empty pattern", DGRAY);
        draw_pattern_toolbar(f, app, module, spots);
        draw_pattern_channel_bar(f, app, module);
        return;
    };
    let (view_top, row_px) =
        draw_pattern_rows(f, app, eng, module, pat_idx, pat, &lanes, &group_levels);
    draw_pattern_selection_frame(f, app, module, view_top, row_px, spots);
    draw_pattern_toolbar(f, app, module, spots);
    draw_pattern_channel_bar(f, app, module);
}
