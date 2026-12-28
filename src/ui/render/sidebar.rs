//! Sidebar rendering: instrument list, audio strip, mixer and inspector.

use super::*;

mod audio;
mod inspector;
mod instruments;
mod mixer;

pub(crate) use audio::*;
pub(crate) use inspector::*;
pub(crate) use instruments::*;
pub(crate) use mixer::*;

pub(super) fn draw_sidebar(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    f.fill(SIDEBAR_X, SIDEBAR_Y, SIDEBAR_W, SIDEBAR_H, 0x00000C);
    f.vline(SIDEBAR_X, SIDEBAR_Y, SIDEBAR_H, PANEL_LINE);

    let ox = SIDEBAR_X + 2;
    let ow = SIDEBAR_W - 4;
    draw_sidebar_instruments(f, app, module, spots);
    draw_audio_strip(f, eng, spots);
    draw_sidebar_mixer(f, app, eng, spots, ox, ow);
    draw_sidebar_inspector(f, app, eng, spots, ox, ow);
}
