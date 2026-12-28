//! Screen rendering for the tracker UI, written into a 960x540 logical framebuffer.

use crate::engine::{
    Engine, PlayMode, DEFAULT_CHANNEL_PAN, DEFAULT_CHANNEL_WIDTH, MAX_CHANNEL_PAN,
    MAX_CHANNEL_VOLUME, MAX_CHANNEL_WIDTH, MAX_MASTER_VOLUME, SCOPE_LEN,
};
use crate::model::*;

use super::app::*;
use super::context_help;
use super::fb::*;
use super::fx_assist;
use super::input::FILE_VISIBLE_ROWS;
use super::layout::*;
use super::pattern_tools;
use super::tutorial;
use super::visualizer;

mod arranger;
mod dialogs;
pub(in crate::ui) use dialogs::{
    master_fx_knob_at, master_fx_knob_value, routing_knob_range, routing_knob_value,
    set_master_fx_knob_value, set_routing_knob_value, MASTER_FX_KNOBS,
};
mod grid;
pub mod help;
mod instrument;
mod jam;
mod orders;
mod pattern;
pub(in crate::ui) use pattern::pattern_channel_grid_badge;
mod sample;
mod sidebar;
mod top;

use arranger::*;
use dialogs::*;
use grid::*;
use help::*;
use instrument::*;
use jam::*;
use orders::*;
use pattern::*;
use sample::*;
use sidebar::*;
use top::*;

pub fn render(app: &App, eng: &Engine) -> (Frame, Vec<Hotspot>) {
    let mut f = Frame::new();
    let mut spots: Vec<Hotspot> = Vec::new();
    render_into(app, eng, &mut f, &mut spots);
    (f, spots)
}

/// Render all widgets into caller-owned buffers **without** running the full-frame
/// theme LUT pass, so callers can drop the `Engine` mutex before remapping
/// all 518,400 pixels.
pub fn render_scene_into(app: &App, eng: &Engine, f: &mut Frame, spots: &mut Vec<Hotspot>) {
    f.reset_clip();
    f.clear(BLACK);
    spots.clear();
    draw_top_bar(f, app, eng, spots);
    draw_deck(f, app, eng, spots);
    draw_tabs(f, app, eng, spots);
    match app.screen {
        Screen::Pattern => draw_pattern(f, app, eng, spots),
        Screen::Instrument => {
            draw_instrument(f, app, eng, spots);
            draw_instrument_bottom(f, app, eng, spots);
        }
        Screen::Sample => {
            draw_sample(f, app, eng, spots);
            draw_sample_inspector(f, app, eng, spots);
        }
        Screen::Orders => draw_orders(f, app, eng, spots),
        Screen::Arranger => draw_arranger(f, app, eng, spots),
        Screen::Grid => draw_grid(f, app, eng, spots),
        Screen::Jam => draw_jam(f, app, eng, spots),
        Screen::Help => draw_help(f),
        Screen::Tutorial => draw_tutorial(f, app, spots),
        Screen::Visualizer => visualizer::draw(f, app, eng, spots),
    }
    draw_sidebar(f, app, eng, spots);
    draw_status(f, app, eng);
    if app.theme_menu_open && app.dialog.is_none() && app.context_help.is_none() {
        draw_theme_menu(f, app, spots);
    }
    if app.pattern_menu_open && app.dialog.is_none() && app.context_help.is_none() {
        draw_pattern_menu(f, app, &eng.module, spots);
    }
    if let Some(dialog) = &app.dialog {
        spots.clear();
        draw_modal(f, app, eng, dialog, spots);
    }
    if let Some(help) = &app.context_help {
        spots.clear();
        context_help::draw(f, app, help, spots);
    }
}

/// Render into caller-owned buffers so the main loop avoids allocating a fresh
/// 960x540 framebuffer and hotspot vector on every frame.
pub fn render_into(app: &App, eng: &Engine, f: &mut Frame, spots: &mut Vec<Hotspot>) {
    render_scene_into(app, eng, f, spots);
    app.theme.apply_frame(&mut f.px);
}

fn hex(v: u32, digits: usize) -> String {
    format!("{:0width$X}", v, width = digits)
}

fn spot(spots: &mut Vec<Hotspot>, x: i32, y: i32, w: i32, h: i32, action: Action) {
    spots.push(Hotspot { x, y, w, h, action });
}

fn draw_parts_owned(f: &mut Frame, x: i32, y: i32, parts: &[(String, u32)]) -> i32 {
    let mut cx = x;
    for (s, c) in parts {
        cx = f.text(cx, y, s, *c);
    }
    cx
}

fn draw_waveform_view(
    f: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    data: &[f32],
    view_start: usize,
    view_end: usize,
    selection: Option<(usize, usize)>,
    color: u32,
    highlight_selection: bool,
) {
    if data.is_empty() || w <= 0 || h <= 0 {
        return;
    }
    let len = data.len();
    let view_start = view_start.min(len);
    let view_end = view_end.clamp(view_start, len);
    let span = view_end.saturating_sub(view_start);
    if span == 0 {
        return;
    }
    let cy = y + h / 2;
    let amp = (h as f32 / 2.0 - 1.0).max(1.0);
    let sel = selection.filter(|(a, b)| b > a && *b <= len);
    for px in 0..w {
        let start = view_start + (px as usize * span) / w as usize;
        let mut end = view_start + ((px as usize + 1) * span) / w as usize;
        if end <= start {
            end = (start + 1).min(view_end);
        }
        if start >= view_end {
            break;
        }
        let mut mn = f32::INFINITY;
        let mut mx = f32::NEG_INFINITY;
        for &v in &data[start..end.min(view_end)] {
            if v < mn {
                mn = v;
            }
            if v > mx {
                mx = v;
            }
        }
        if !mn.is_finite() {
            continue;
        }
        let y0 = cy - (mx.clamp(-1.0, 1.0) * amp).round() as i32;
        let y1 = cy - (mn.clamp(-1.0, 1.0) * amp).round() as i32;
        let mut c = color;
        if highlight_selection {
            if let Some((a, b)) = sel {
                if start < b && end > a {
                    c = YELLOW;
                }
            }
        }
        let (ya, yb) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        f.vline(x + px, ya, yb - ya + 1, c);
    }
}

/// Draw mono or stereo PCM into a rectangle. Mono keeps the single-lane
/// waveform; stereo renders separate stacked L/R lanes. `view` optionally
/// restricts rendering to an absolute frame range (`None` = whole sample).
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_waveform_pcm(
    f: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    pcm: &Pcm,
    view: Option<(usize, usize)>,
    selection: Option<(usize, usize)>,
    color: u32,
    highlight_selection: bool,
) {
    if pcm.is_mono() {
        if let Some(data) = pcm.mono_slice() {
            let len = data.len();
            let (vs, ve) = view
                .map(|(a, b)| (a.min(len), b.clamp(a.min(len), len)))
                .unwrap_or((0, len));
            draw_waveform_view(
                f,
                x,
                y,
                w,
                h,
                data,
                vs,
                ve,
                selection,
                color,
                highlight_selection,
            );
        }
        return;
    }
    let Some(data) = pcm.stereo_slice() else {
        return;
    };
    let frames = data.len() / 2;
    if frames == 0 || w <= 0 || h <= 0 {
        return;
    }
    let (vs, ve) = view
        .map(|(a, b)| (a.min(frames), b.clamp(a.min(frames), frames)))
        .unwrap_or((0, frames));
    let top_h = (h / 2).max(1);
    let bot_y = y + top_h;
    let bot_h = (h - top_h).max(1);
    draw_stereo_lane(
        f,
        x,
        y,
        w,
        top_h,
        data,
        0,
        frames,
        vs,
        ve,
        selection,
        color,
        highlight_selection,
    );
    let right_color = if color == LCYAN { LGREEN } else { color };
    draw_stereo_lane(
        f,
        x,
        bot_y,
        w,
        bot_h,
        data,
        1,
        frames,
        vs,
        ve,
        selection,
        right_color,
        highlight_selection,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_stereo_lane(
    f: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    interleaved: &[f32],
    channel: usize,
    frames: usize,
    view_start: usize,
    view_end: usize,
    selection: Option<(usize, usize)>,
    color: u32,
    highlight_selection: bool,
) {
    let span = view_end.saturating_sub(view_start);
    if span == 0 {
        return;
    }
    let cy = y + h / 2;
    let amp = (h as f32 / 2.0 - 1.0).max(1.0);
    let sel = selection.filter(|(a, b)| b > a && *b <= frames);
    for px in 0..w {
        let start = view_start + (px as usize * span) / w as usize;
        let mut end = view_start + ((px as usize + 1) * span) / w as usize;
        if end <= start {
            end = (start + 1).min(view_end);
        }
        if start >= view_end {
            break;
        }
        let mut mn = f32::INFINITY;
        let mut mx = f32::NEG_INFINITY;
        for i in start..end.min(view_end) {
            let v = interleaved[i * 2 + channel];
            if v < mn {
                mn = v;
            }
            if v > mx {
                mx = v;
            }
        }
        if !mn.is_finite() {
            continue;
        }
        let y0 = cy - (mx.clamp(-1.0, 1.0) * amp).round() as i32;
        let y1 = cy - (mn.clamp(-1.0, 1.0) * amp).round() as i32;
        let mut c = color;
        if highlight_selection {
            if let Some((a, b)) = sel {
                if start < b && end > a {
                    c = YELLOW;
                }
            }
        }
        let (ya, yb) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        f.vline(x + px, ya, yb - ya + 1, c);
    }
}

fn draw_env_curve(
    f: &mut Frame,
    gx: i32,
    gy: i32,
    gw: i32,
    gh: i32,
    ticks: i32,
    env: &Envelope,
    kind: EnvKind,
    active: bool,
    sel_point: Option<usize>,
) {
    if env.points.is_empty() {
        return;
    }
    let base = match kind {
        EnvKind::Vol => {
            if env.enabled() {
                LGREEN
            } else {
                DGRAY
            }
        }
        EnvKind::Pan => {
            if env.enabled() {
                YELLOW
            } else {
                BROWN
            }
        }
    };
    let c = if active {
        base
    } else if env.enabled() {
        base
    } else {
        DGRAY
    };
    // Loop bracket.
    if env.loop_enabled()
        && (env.loop_start as usize) < env.points.len()
        && (env.loop_end as usize) < env.points.len()
    {
        let a = env.points[env.loop_start as usize];
        let b = env.points[env.loop_end as usize];
        let (ax, _) = env_point_px(ticks, gx, gy, gw, gh, a.0 as i32, a.1 as i32);
        let (bx, _) = env_point_px(ticks, gx, gy, gw, gh, b.0 as i32, b.1 as i32);
        let by = gy + gh - 4;
        f.hline(
            ax,
            by,
            (bx - ax).max(1),
            if active { LCYAN } else { 0x226677 },
        );
        f.vline(ax, by - 3, 4, if active { LCYAN } else { 0x226677 });
        f.vline(bx, by - 3, 4, if active { LCYAN } else { 0x226677 });
    }
    // Sustain marker.
    if env.sustain_enabled() && (env.sustain as usize) < env.points.len() {
        let p = env.points[env.sustain as usize];
        let (px, _) = env_point_px(ticks, gx, gy, gw, gh, p.0 as i32, p.1 as i32);
        f.text(px - 3, gy + 1, "S", if active { LBLUE } else { 0x336688 });
    }
    // Curve segments.
    let mut prev: Option<(i32, i32)> = None;
    for &(tx, val) in &env.points {
        let (px, py) = env_point_px(ticks, gx, gy, gw, gh, tx as i32, val as i32);
        if let Some((ox, oy)) = prev {
            f.line(ox, oy, px, py, c);
        }
        prev = Some((px, py));
    }
    for (i, &(tx, val)) in env.points.iter().enumerate() {
        let (px, py) = env_point_px(ticks, gx, gy, gw, gh, tx as i32, val as i32);
        let is_sel = active && sel_point == Some(i);
        f.fill(px - 2, py - 2, 5, 5, c);
        if is_sel {
            f.rect(px - 4, py - 4, 9, 9, WHITE);
            f.fill(px - 1, py - 1, 3, 3, YELLOW);
        } else {
            f.fill(px - 1, py - 1, 3, 3, BLACK);
        }
    }
}

fn num_value_string(app: &App, eng: &Engine, field: NumField, digits: usize) -> String {
    let v = app.num_field_value(eng, field);
    if field.is_signed_decimal() {
        format!("{}", v)
    } else if field.is_decimal() {
        format!("{}", v.max(0))
    } else if field == NumField::SmpFinetune {
        hex(v as u8 as u32, 2)
    } else {
        hex(v.max(0) as u32, digits)
    }
}

fn draw_edit_field(
    f: &mut Frame,
    spots: &mut Vec<Hotspot>,
    app: &App,
    eng: &Engine,
    lx: i32,
    ly: i32,
    label: &str,
    bx: i32,
    by: i32,
    bw: i32,
    field: NumField,
    digits: usize,
) {
    f.text(lx, ly, label, DGRAY);
    let active = app.selected_field == Some(field);
    let bg = if active { CURSOR_BG } else { BLACK };
    f.fill(bx, by, bw, 10, bg);
    f.rect(bx, by, bw, 10, if active { YELLOW } else { PANEL_LINE_DIM });
    let max_chars = ((bw - 3) / 8).max(1) as usize;
    let txt = if active
        && app
            .num_edit
            .as_ref()
            .map(|e| e.field == field && e.len > 0)
            .unwrap_or(false)
    {
        app.num_edit.as_ref().unwrap().as_string()
    } else {
        num_value_string(app, eng, field, digits)
    };
    f.text_lim(
        bx + 2,
        by + 1,
        &txt,
        if active { YELLOW } else { WHITE },
        max_chars,
    );
    let hx0 = lx.min(bx);
    let hx1 = bx + bw;
    spot(
        spots,
        hx0 - 1,
        by - 2,
        hx1 - hx0 + 2,
        14,
        Action::NumFieldSelect(field),
    );
}

fn draw_pattern_channel_bar(f: &mut Frame, app: &App, module: &Module) {
    let y = PAT_SCROLL_Y;
    f.fill(0, y, MAIN_W, PAT_SCROLL_H, 0x000014);
    f.hline(0, y, MAIN_W, PANEL_LINE_DIM);
    let grouped = app.screen == Screen::Pattern && !module.channel_groups.is_empty();
    let total = if app.screen == Screen::Pattern {
        module.pattern_lanes().len().max(1)
    } else {
        module.channels.max(1)
    };
    let max_scroll = total.saturating_sub(PAT_VISIBLE_CHANNELS);
    let enabled = max_scroll > 0;
    let shown = PAT_VISIBLE_CHANNELS.min(total);
    let scroll = app.scroll_channel.min(max_scroll);
    let first = scroll + 1;
    let last = (first + shown - 1).min(total);

    if enabled {
        f.fill(
            PAT_CH_ARROW_L_X,
            y + 1,
            PAT_CH_ARROW_W,
            PAT_SCROLL_H - 2,
            0x000044,
        );
        f.fill(
            PAT_CH_ARROW_R_X,
            y + 1,
            PAT_CH_ARROW_W,
            PAT_SCROLL_H - 2,
            0x000044,
        );
    }
    let left_col = if enabled && scroll > 0 { WHITE } else { DGRAY };
    let right_col = if enabled && scroll < max_scroll {
        WHITE
    } else {
        DGRAY
    };
    f.text(PAT_CH_ARROW_L_X + 3, y + 1, "<", left_col);
    f.text(PAT_CH_ARROW_R_X + 3, y + 1, ">", right_col);
    let label = if grouped {
        format!("LN {:02}-{:02}/{:02}", first, last, total)
    } else {
        format!("CH {:02}-{:02}/{:02}", first, last, total)
    };
    f.text(
        PAT_CH_LABEL_X,
        y + 1,
        &label,
        if enabled { LBLUE } else { DGRAY },
    );

    let ty = y + 2;
    let th = PAT_SCROLL_H - 4;
    f.fill(PAT_CH_TRACK_X, ty, PAT_CH_TRACK_W, th, 0x060A14);
    f.rect(PAT_CH_TRACK_X, ty, PAT_CH_TRACK_W, th, PANEL_LINE_DIM);
    let (tx, tw) = pat_channel_thumb(scroll, total);
    if enabled {
        let col = if app.pat_ch_drag.is_some() {
            WHITE
        } else {
            0x3A78C2
        };
        f.fill(tx, ty + 1, tw, th - 2, col);
        if tw > 3 {
            f.vline(tx, ty + 1, th - 2, LBLUE);
            f.vline(tx + tw - 1, ty + 1, th - 2, 0x1A3A66);
        }
    } else {
        f.fill(tx, ty + 1, tw, th - 2, 0x1A2A44);
    }
}

fn pattern_color(idx: usize) -> u32 {
    const PALETTE: [u32; 8] = [
        LCYAN, LGREEN, LBLUE, YELLOW, LMAGENTA, WHITE, 0x66CCFF, 0xCCAA66,
    ];
    PALETTE[idx % PALETTE.len()]
}

pub fn source_format_label(module: &Module) -> &'static str {
    let path_ext = module
        .path
        .as_ref()
        .and_then(|p| p.extension())
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match path_ext.as_str() {
        "loomtrak" => "LoomTrak project (XM data + arranger matrix)",
        "xm" => "FastTracker II XM 1.04 module",
        "mod" => "ProTracker 31-sample MOD (loaded as LoomTrak module)",
        "s3m" => "Scream Tracker 3 S3M (converted; saves as XM)",
        "it" => "Impulse Tracker IT (converted; saves as XM)",
        "sid" => "Commodore 64 SID/PSID (imported; saves as XM)",
        _ if module.path.is_some() && module.tracker == "S3M import" => {
            "Scream Tracker 3 S3M (converted; saves as XM)"
        }
        _ if module.path.is_some() && module.tracker == "IT import" => {
            "Impulse Tracker IT (converted; saves as XM)"
        }
        _ => "New / unsaved LoomTrak module",
    }
}
