//! Rendering helpers extracted from the monolithic render module.

use super::*;

const PLAY_GLOW_COLOR: u32 = 0xFFF0B8;

const PLAY_ROW_NUMBER_GLOW: f32 = 0.65;

pub(super) fn adjacent_color(ch: char, color: u32) -> u32 {
    if color == DGRAY {
        if ch == ' ' {
            BLACK
        } else {
            0x253446
        }
    } else {
        mix_rgb(mix_rgb(color, BLACK, 0.55), 0x3A4E64, 0.28)
    }
}

pub(super) fn mix_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| -> u32 {
        let ca = ((a >> shift) & 0xff) as f32;
        let cb = ((b >> shift) & 0xff) as f32;
        (ca + (cb - ca) * t).round() as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// Status badge replacing a channel header's VU meter: red `MUTE` for an
/// explicitly muted channel, yellow `SOLO` for a soloed one (compact `MT`/`SL`
/// when a GR/L3 grid badge shares the header). `None` draws the VU meter.
fn channel_header_badge(eng: &Engine, ch: usize, compact: bool) -> Option<(&'static str, u32)> {
    if eng.mute.get(ch).copied().unwrap_or(false) {
        Some((if compact { "MT" } else { "MUTE" }, RED))
    } else if eng.solo.get(ch).copied().unwrap_or(false) {
        Some((if compact { "SL" } else { "SOLO" }, YELLOW))
    } else {
        None
    }
}

const LANE_EVEN_TINT: u32 = 0x6A8CAE;

const LANE_EVEN_AMOUNT: f32 = 0.14;

/// Group accent mixed into a member channel's lane background (on top of the
/// alternating lane shade). Strong enough to mark the columns as belonging
/// to the group at a glance, but still a tint so notes, selection and
/// playback highlights stay readable on top of it.
const GROUP_MEMBER_TINT: f32 = 0.16;

const CURSOR_ROW_BG: u32 = 0x001A40;

const BEAT_ROW_BG: u32 = 0x0D1A24;

const BAR_ROW_BG: u32 = 0x152A38;

const ADJ_BEAT_ROW_BG: u32 = 0x08121A;

const ADJ_BAR_ROW_BG: u32 = 0x0E1D28;

pub(super) fn pattern_row_bg(adjacent: bool, row: usize, is_cursor_row: bool) -> u32 {
    if is_cursor_row {
        CURSOR_ROW_BG
    } else if adjacent {
        if row % 16 == 0 {
            ADJ_BAR_ROW_BG
        } else if row % 4 == 0 {
            ADJ_BEAT_ROW_BG
        } else {
            BLACK
        }
    } else if row % 16 == 0 {
        BAR_ROW_BG
    } else if row % 4 == 0 {
        BEAT_ROW_BG
    } else {
        BLACK
    }
}

pub(super) fn pattern_lane_bg(base: u32, ch: usize) -> u32 {
    if ch % 2 == 0 {
        base
    } else {
        mix_rgb(base, LANE_EVEN_TINT, LANE_EVEN_AMOUNT)
    }
}

const GROUP_ACCENTS: [u32; 4] = [LCYAN, LGREEN, LMAGENTA, 0xFFAA55];

pub(super) fn group_accent(gi: usize) -> u32 {
    GROUP_ACCENTS[gi % GROUP_ACCENTS.len()]
}

fn group_activity_levels(eng: &Engine, module: &Module) -> Vec<f32> {
    let mut levels = vec![0.0f32; module.channel_groups.len()];
    if !eng.playing {
        return levels;
    }
    for (gi, g) in module.channel_groups.iter().enumerate() {
        let end = g.start.saturating_add(g.count).min(module.channels);
        let mut level = 0.0f32;
        for ch in g.start..end {
            if eng.is_muted_by_user(ch) {
                continue;
            }
            level = level.max(eng.vu_l[ch].max(eng.vu_r[ch]));
        }
        levels[gi] = level.clamp(0.0, 1.0);
    }
    levels
}

pub(super) fn fill_pattern_lane_stripes(
    f: &mut Frame,
    lanes: &[PatternLane],
    scroll_lane: usize,
    y: i32,
    h: i32,
    base: u32,
    module: &Module,
    group_levels: &[f32],
) {
    if h <= 0 {
        return;
    }
    for slot in 0..PAT_VISIBLE_CHANNELS {
        let Some(lane) = lanes.get(scroll_lane + slot) else {
            break;
        };
        let col = match lane {
            PatternLane::Channel(ch) => {
                let mut col = pattern_lane_bg(base, *ch);
                if let Some(gi) = module.channel_group_at(*ch) {
                    if module.channel_groups.get(gi).is_some_and(|g| !g.collapsed) {
                        col = mix_rgb(col, group_accent(gi), GROUP_MEMBER_TINT);
                    }
                }
                col
            }
            PatternLane::Group(gi) => {
                let lvl = group_levels.get(*gi).copied().unwrap_or(0.0);
                let accent = group_accent(*gi);
                mix_rgb(base, accent, 0.12 + lvl * 0.14)
            }
        };
        if col != base {
            let x0 = PAT_GUTTER + slot as i32 * PAT_CELL_W;
            f.fill(x0, y, PAT_CELL_W - 2, h, col);
        }
    }
}

/// Draw the thin accent rails that bracket every expanded group's member
/// channels, so a grouped span stays visibly connected across rows.
fn draw_group_member_rails(
    f: &mut Frame,
    module: &Module,
    lanes: &[PatternLane],
    scroll_lane: usize,
    y: i32,
    h: i32,
) {
    if h <= 0 {
        return;
    }
    for slot in 0..PAT_VISIBLE_CHANNELS {
        let lane_idx = scroll_lane + slot;
        let Some(PatternLane::Channel(ch)) = lanes.get(lane_idx).copied() else {
            continue;
        };
        let Some(gi) = module.channel_group_at(ch) else {
            continue;
        };
        let Some(group) = module.channel_groups.get(gi) else {
            continue;
        };
        if group.collapsed {
            continue;
        }
        let x0 = PAT_GUTTER + slot as i32 * PAT_CELL_W;
        let rail = mix_rgb(group_accent(gi), BLACK, 0.35);
        if ch == group.start && slot > 0 {
            f.fill(x0 - 2, y, 2, h, rail);
        }
        let last_ch = group.start.saturating_add(group.count).saturating_sub(1);
        if ch == last_ch && slot + 1 < PAT_VISIBLE_CHANNELS && lanes.get(lane_idx + 1).is_some() {
            f.fill(x0 + PAT_CELL_W - 2, y, 2, h, rail);
        }
    }
}

/// Fixed LED ladder in each group lane showing the aggregate level of that
/// group's unmuted member channels. Unlit segments remain as a quiet tinted
/// track so the lane still reads as a meter when stopped.
fn draw_group_lane_meters(
    f: &mut Frame,
    module: &Module,
    lanes: &[PatternLane],
    scroll_lane: usize,
    group_levels: &[f32],
) {
    const SEG_H: i32 = 4;
    const SEG_PITCH: i32 = 6;
    let rows_h = PAT_VISIBLE_ROWS as i32 * PAT_ROW_H;
    let top = PAT_ROWS_Y + 4;
    let segs = ((rows_h - 8) / SEG_PITCH).max(1);
    for slot in 0..PAT_VISIBLE_CHANNELS {
        let Some(PatternLane::Group(gi)) = lanes.get(scroll_lane + slot).copied() else {
            continue;
        };
        let Some(_group) = module.channel_groups.get(gi) else {
            continue;
        };
        let accent = group_accent(gi);
        let level = group_levels.get(gi).copied().unwrap_or(0.0);
        let lit = (level * segs as f32).round() as i32;
        let x = PAT_GUTTER + slot as i32 * PAT_CELL_W + PAT_CELL_W - 14;
        for s in 0..segs {
            let y = top + (segs - 1 - s) * SEG_PITCH;
            let frac = s as f32 / segs as f32;
            let col = if s < lit {
                if frac > 0.80 {
                    LRED
                } else if frac > 0.55 {
                    YELLOW
                } else {
                    LGREEN
                }
            } else {
                mix_rgb(0x081420, accent, 0.10)
            };
            f.fill(x, y, 6, SEG_H, col);
        }
    }
}

/// Returns `(grid_idx, is_acid)` when channel `ch` should show an inline
/// `GR`/`L3` badge in its Pattern header (hidden when its expanded group
/// header already owns the GRID badge).
pub(in crate::ui) fn pattern_channel_grid_badge(
    module: &Module,
    ch: usize,
) -> Option<(usize, bool)> {
    let gidx = crate::grid::grid_index_at_channel(module, ch)?;
    let ch_group = module
        .channel_group_at(ch)
        .and_then(|gi| module.channel_groups.get(gi))
        .filter(|g| !g.collapsed);
    if ch_group.and_then(|g| crate::grid::overlapping_grid(module, g.start, g.count, None))
        == Some(gidx)
    {
        return None;
    }
    let is_acid = crate::grid::grid_is_acid(module, &module.grids[gidx]);
    Some((gidx, is_acid))
}

/// Draw the spanning group banner strip above the channel headers. An
/// expanded group owns no lane column: its fold arrow, name, grid badge and
/// aggregate meter are drawn across its visible member channels instead.
fn draw_group_band(
    f: &mut Frame,
    app: &App,
    module: &Module,
    lanes: &[PatternLane],
    group_levels: &[f32],
    spots: &mut Vec<Hotspot>,
) {
    let scroll = app.scroll_channel;
    for (gi, group) in module.channel_groups.iter().enumerate() {
        if group.collapsed || group.count == 0 {
            continue;
        }
        let start = group.start.min(module.channels);
        let end = group.start.saturating_add(group.count).min(module.channels);
        if start >= end {
            continue;
        }
        let mut first_slot: Option<usize> = None;
        let mut last_slot: Option<usize> = None;
        for slot in 0..PAT_VISIBLE_CHANNELS {
            if let Some(PatternLane::Channel(ch)) = lanes.get(scroll + slot).copied() {
                if (start..end).contains(&ch) {
                    first_slot.get_or_insert(slot);
                    last_slot = Some(slot);
                }
            }
        }
        let (Some(first), Some(last)) = (first_slot, last_slot) else {
            continue;
        };
        let x0 = PAT_GUTTER + first as i32 * PAT_CELL_W;
        let x1 = (PAT_GUTTER + (last as i32 + 1) * PAT_CELL_W - 2).min(MAIN_W);
        let w = x1 - x0;
        if w <= 0 {
            continue;
        }
        let selected = app.selected_group == Some(gi);
        let accent = group_accent(gi);
        let lvl = group_levels.get(gi).copied().unwrap_or(0.0);
        let base_bg = if selected { 0x1B2A55 } else { 0x0E1C33 };
        let bg = mix_rgb(base_bg, accent, 0.16 + lvl * 0.20);
        f.fill(x0, PAT_GROUP_Y, w, PAT_GROUP_H, bg);
        f.rect(
            x0,
            PAT_GROUP_Y,
            w,
            PAT_GROUP_H,
            if selected {
                YELLOW
            } else {
                mix_rgb(accent, BLACK, 0.40)
            },
        );
        let arrow_col = if selected { YELLOW } else { accent };
        f.text(x0 + 2, PAT_GROUP_Y + 1, "v", arrow_col);

        // Right-side widgets: optional GRID badge and a 5-segment meter.
        let group_grid =
            crate::grid::overlapping_grid(module, group.start, group.count, None).map(|gidx| {
                let is_acid = crate::grid::grid_is_acid(module, &module.grids[gidx]);
                (gidx, is_acid)
            });
        let mut right = x1 - 2;
        if let Some((gidx, is_acid)) = group_grid {
            let badge_accent = if is_acid { 0xFF8833 } else { LCYAN };
            let badge_bg = if is_acid { 0x331600 } else { 0x062834 };
            let tag = if is_acid { "L3" } else { "GR" };
            let bx = right - 18;
            if bx > x0 + 13 {
                f.fill(bx, PAT_GROUP_Y, 18, PAT_GROUP_H, badge_bg);
                f.rect(bx, PAT_GROUP_Y, 18, PAT_GROUP_H, badge_accent);
                f.text(bx + 1, PAT_GROUP_Y + 1, tag, badge_accent);
                spot(
                    spots,
                    bx,
                    PAT_GROUP_Y,
                    18,
                    PAT_GROUP_H,
                    Action::GridOpenAt(gidx),
                );
                right = bx - 4;
            }
        }
        const SEGMENTS: i32 = 5;
        const SEG_W: i32 = 4;
        const SEG_GAP: i32 = 1;
        let meter_w = SEGMENTS * (SEG_W + SEG_GAP) - SEG_GAP;
        let meter_x = right - meter_w;
        if meter_x > x0 + 13 {
            let lit = (lvl * SEGMENTS as f32).round() as i32;
            for s in 0..SEGMENTS {
                let frac = (s as f32 + 0.5) / SEGMENTS as f32;
                let col = if s < lit {
                    if frac > 0.80 {
                        LRED
                    } else if frac > 0.55 {
                        YELLOW
                    } else {
                        LGREEN
                    }
                } else {
                    mix_rgb(0x081420, accent, 0.12)
                };
                f.fill(
                    meter_x + s * (SEG_W + SEG_GAP),
                    PAT_GROUP_Y + 2,
                    SEG_W,
                    PAT_GROUP_H - 4,
                    col,
                );
            }
            right = meter_x - 4;
        }
        let name_x = x0 + 12;
        if right > name_x {
            let max_chars = ((right - name_x) / 8).max(0) as usize;
            if max_chars > 0 {
                f.text_lim(
                    name_x,
                    PAT_GROUP_Y + 1,
                    &group.name,
                    if selected { YELLOW } else { WHITE },
                    max_chars,
                );
            }
        }
        // Arrow first (added last = topmost for hit-testing), then the banner
        // body for selection.
        spot(
            spots,
            x0,
            PAT_GROUP_Y,
            w,
            PAT_GROUP_H,
            Action::GroupSelect(gi),
        );
        spot(
            spots,
            x0,
            PAT_GROUP_Y,
            12,
            PAT_GROUP_H,
            Action::GroupToggle(gi),
        );
    }
}

pub(super) fn draw_pattern(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    let group_levels = group_activity_levels(eng, module);
    // Group banner strip (above the channel headers).
    f.fill(0, PAT_GROUP_Y, MAIN_W, PAT_GROUP_H, 0x000014);
    f.hline(0, PAT_GROUP_Y + PAT_GROUP_H - 1, MAIN_W, PANEL_LINE_DIM);
    if !module.channel_groups.is_empty() {
        f.text(0, PAT_GROUP_Y + 1, "GRP", LBLUE);
    }
    // Header strip.
    f.fill(0, PAT_HEADER_Y, MAIN_W, PAT_HEADER_H, 0x00002A);
    f.hline(0, PAT_HEADER_Y + PAT_HEADER_H - 1, MAIN_W, PANEL_LINE);
    f.text(0, PAT_HEADER_Y + 1, "ROW", LBLUE);
    let lanes = module.pattern_lanes();
    let lane_count = lanes.len().min(PAT_VISIBLE_CHANNELS);
    for slot in 0..lane_count {
        let Some(lane) = lanes.get(app.scroll_channel + slot).copied() else {
            break;
        };
        let x = PAT_GUTTER + slot as i32 * PAT_CELL_W;
        match lane {
            PatternLane::Channel(ch) => {
                let show_ch_badge = pattern_channel_grid_badge(module, ch);
                if let Some(gi) = module.channel_group_at(ch) {
                    if module.channel_groups.get(gi).is_some_and(|g| !g.collapsed) {
                        let accent = group_accent(gi);
                        f.fill(
                            x,
                            PAT_HEADER_Y,
                            PAT_CELL_W - 2,
                            PAT_HEADER_H - 1,
                            mix_rgb(0x00002A, accent, 0.20),
                        );
                        f.fill(
                            x,
                            PAT_HEADER_Y,
                            2,
                            PAT_HEADER_H - 1,
                            mix_rgb(accent, BLACK, 0.25),
                        );
                    }
                } else if let Some((_gidx, is_acid)) = show_ch_badge {
                    let accent = if is_acid { 0xFF8833 } else { LCYAN };
                    f.fill(
                        x,
                        PAT_HEADER_Y,
                        PAT_CELL_W - 2,
                        PAT_HEADER_H - 1,
                        mix_rgb(0x00002A, accent, 0.22),
                    );
                    f.fill(x, PAT_HEADER_Y, 2, PAT_HEADER_H - 1, accent);
                }
                let active = ch == app.cursor_channel;
                f.text(
                    x + 3,
                    PAT_HEADER_Y + 1,
                    &format!("CH{:02}", ch + 1),
                    if active { YELLOW } else { LBLUE },
                );
                let header_slot = app
                    .selected_order
                    .min(module.orders.len().saturating_sub(1));
                let lane_ref = if app.pattern_edit.is_some() {
                    LaneRef::Primary
                } else {
                    module.lane_ref(header_slot, ch)
                };
                if let Some((gidx, is_acid)) = show_ch_badge {
                    let accent = if is_acid { 0xFF8833 } else { LCYAN };
                    let bg = if is_acid { 0x331600 } else { 0x062834 };
                    let tag = if is_acid { "L3" } else { "GR" };
                    let bx = x + 37;
                    f.fill(bx, PAT_HEADER_Y, 18, PAT_HEADER_H - 1, bg);
                    f.rect(bx, PAT_HEADER_Y, 18, PAT_HEADER_H - 1, accent);
                    f.text(bx + 1, PAT_HEADER_Y + 1, tag, accent);
                    spot(
                        spots,
                        bx,
                        PAT_HEADER_Y,
                        18,
                        PAT_HEADER_H - 1,
                        Action::GridOpenAt(gidx),
                    );
                }
                let compact_vu = show_ch_badge.is_some();
                if !matches!(lane_ref, LaneRef::Primary) {
                    let (label, col) = match lane_ref {
                        LaneRef::Off => ("OFF".to_string(), LRED),
                        LaneRef::Pattern(p) => (format!("P{:02X}", p), YELLOW),
                        LaneRef::Primary => (String::new(), LGRAY),
                    };
                    f.text(
                        x + if compact_vu { 56 } else { 44 },
                        PAT_HEADER_Y + 1,
                        &label,
                        col,
                    );
                } else if let Some((label, col)) = channel_header_badge(eng, ch, compact_vu) {
                    f.text(
                        x + if compact_vu { 57 } else { 44 },
                        PAT_HEADER_Y + 1,
                        label,
                        col,
                    );
                } else {
                    let level = if eng.playing {
                        eng.vu_l[ch].max(eng.vu_r[ch])
                    } else {
                        0.0
                    };
                    for j in 0..5 {
                        let on = level * 5.0 > j as f32 + 0.05;
                        let c = if on {
                            if j >= 4 {
                                LRED
                            } else if j >= 3 {
                                YELLOW
                            } else {
                                LGREEN
                            }
                        } else {
                            0x224466
                        };
                        if compact_vu {
                            f.fill(x + 58 + j * 4, PAT_HEADER_Y + 2, 3, PAT_HEADER_H - 4, c);
                        } else {
                            f.text(
                                x + 40 + j * 7,
                                PAT_HEADER_Y + 1,
                                if on { "█" } else { "░" },
                                c,
                            );
                        }
                    }
                }
            }
            PatternLane::Group(gi) => {
                let Some(group) = module.channel_groups.get(gi) else {
                    continue;
                };
                let selected = app.selected_group == Some(gi);
                let accent = group_accent(gi);
                let lvl = group_levels.get(gi).copied().unwrap_or(0.0);
                let base_bg = if selected {
                    0x1B2A55
                } else if group.collapsed {
                    0x0A1424
                } else {
                    0x0E1C33
                };
                let bg = mix_rgb(base_bg, accent, 0.10 + lvl * 0.20);
                f.fill(x, PAT_HEADER_Y, PAT_CELL_W - 2, PAT_HEADER_H, bg);
                f.rect(
                    x,
                    PAT_HEADER_Y,
                    PAT_CELL_W - 2,
                    PAT_HEADER_H,
                    if selected {
                        YELLOW
                    } else {
                        mix_rgb(accent, BLACK, 0.45)
                    },
                );
                let arrow_col = if selected {
                    YELLOW
                } else if group.collapsed {
                    mix_rgb(accent, BLACK, 0.30)
                } else {
                    accent
                };
                f.text(
                    x + 2,
                    PAT_HEADER_Y + 1,
                    if group.collapsed { ">" } else { "v" },
                    arrow_col,
                );
                let group_grid =
                    crate::grid::overlapping_grid(module, group.start, group.count, None).map(
                        |gidx| {
                            let is_acid = crate::grid::grid_is_acid(module, &module.grids[gidx]);
                            (gidx, is_acid)
                        },
                    );
                f.text_lim(
                    x + 12,
                    PAT_HEADER_Y + 1,
                    &group.name,
                    if selected { YELLOW } else { WHITE },
                    if group_grid.is_some() { 6 } else { 8 },
                );
                spot(
                    spots,
                    x,
                    PAT_HEADER_Y,
                    PAT_CELL_W - 2,
                    PAT_HEADER_H,
                    Action::GroupSelect(gi),
                );
                spot(
                    spots,
                    x,
                    PAT_HEADER_Y,
                    12,
                    PAT_HEADER_H,
                    Action::GroupToggle(gi),
                );
                if let Some((gidx, is_acid)) = group_grid {
                    let accent = if is_acid { 0xFF8833 } else { LCYAN };
                    let bg = if is_acid { 0x331600 } else { 0x062834 };
                    let tag = if is_acid { "L3" } else { "GR" };
                    let bx = x + PAT_CELL_W - 21;
                    f.fill(bx, PAT_HEADER_Y, 18, PAT_HEADER_H - 1, bg);
                    f.rect(bx, PAT_HEADER_Y, 18, PAT_HEADER_H - 1, accent);
                    f.text(bx + 1, PAT_HEADER_Y + 1, tag, accent);
                    spot(
                        spots,
                        bx,
                        PAT_HEADER_Y,
                        18,
                        PAT_HEADER_H - 1,
                        Action::GridOpenAt(gidx),
                    );
                }
            }
        }
    }
    draw_group_band(f, app, module, &lanes, &group_levels, spots);
    draw_group_member_rails(
        f,
        module,
        &lanes,
        app.scroll_channel,
        PAT_HEADER_Y,
        PAT_HEADER_H,
    );
    let pat_idx = app.current_pattern_index(module);
    let Some(pat) = module.pattern_at(pat_idx) else {
        f.text_center(MAIN_W / 2, 240, "Empty pattern", DGRAY);
        draw_pattern_toolbar(f, app, module, spots);
        draw_pattern_channel_bar(f, app, module);
        return;
    };
    let rows = pat.rows;
    let playing_here = eng.transport_playing() && eng.pattern_index == pat_idx;
    let sel_bounds = app.pattern_sel.map(|s| s.bounds());

    // Centered smooth follow: the active row stays centered while the pattern
    // stream (including neighboring orders/patterns, drawn dimmed) rotates
    // continuously through the playhead band.
    let centered_follow = playing_here && app.follow_playback;
    let progress = if eng.paused { 0.0 } else { eng.row_progress() };
    let (view_top, row_px) = if centered_follow {
        crate::ui::layout::centered_scroll_origin(eng.row, progress)
    } else {
        (app.scroll_row as i32, 0)
    };
    let play_band_y = if playing_here {
        let play_pos = eng.row as f32 + progress;
        let scroll_f = view_top as f32 + row_px as f32 / PAT_ROW_H as f32;
        Some(PAT_ROWS_Y + ((play_pos - scroll_f) * PAT_ROW_H as f32).round() as i32)
    } else {
        None
    };
    let (prev_pat_idx, next_pat_idx) = if centered_follow {
        match eng.mode {
            PlayMode::Pattern | PlayMode::Jam => (Some(pat_idx), Some(pat_idx)),
            PlayMode::Song => {
                let orders = &module.orders;
                if orders.is_empty() {
                    (None, None)
                } else {
                    let len = orders.len();
                    let pos = eng.song_pos.min(len - 1);
                    let restart = (module.restart_pos as usize).min(len - 1);
                    let prev_pos = if pos > 0 {
                        Some(pos - 1)
                    } else if restart == 0 {
                        Some(len - 1)
                    } else {
                        None
                    };
                    let next_pos = if pos + 1 < len {
                        Some(pos + 1)
                    } else {
                        Some(restart)
                    };
                    let resolve = |op: Option<usize>| {
                        op.and_then(|p| {
                            let pi = orders[p] as usize;
                            module.pattern_at(pi).filter(|p| p.rows > 0).map(|_| pi)
                        })
                    };
                    (resolve(prev_pos), resolve(next_pos))
                }
            }
        }
    } else {
        (None, None)
    };
    let band_active = play_band_y.is_some();
    let draw_rows = PAT_VISIBLE_ROWS + usize::from(row_px > 0);
    f.set_clip(0, PAT_ROWS_Y, MAIN_W, PAT_VISIBLE_ROWS as i32 * PAT_ROW_H);

    for vis in 0..draw_rows {
        let gidx = view_top + vis as i32;
        let (src_pat_idx, row, adjacent) = if gidx >= 0 && (gidx as usize) < rows {
            (pat_idx, gidx as usize, false)
        } else if gidx < 0 {
            let Some(pp_idx) = prev_pat_idx else {
                continue;
            };
            let Some(pp) = module.pattern_at(pp_idx) else {
                continue;
            };
            if pp.rows == 0 {
                continue;
            }
            (pp_idx, gidx.rem_euclid(pp.rows as i32) as usize, true)
        } else {
            let Some(np_idx) = next_pat_idx else {
                continue;
            };
            let Some(np) = module.pattern_at(np_idx) else {
                continue;
            };
            if np.rows == 0 {
                continue;
            }
            let rel = gidx - rows as i32;
            (np_idx, rel.rem_euclid(np.rows as i32) as usize, true)
        };
        let Some(src_pat) = module.pattern_at(src_pat_idx) else {
            continue;
        };
        let y = PAT_ROWS_Y + vis as i32 * PAT_ROW_H - row_px;
        let is_cursor_row = !adjacent && row == app.cursor_row;
        let row_bg = pattern_row_bg(adjacent, row, is_cursor_row);
        if is_cursor_row {
            f.fill(0, y, MAIN_W, PAT_ROW_H, row_bg);
            f.fill(0, y, PAT_GUTTER, PAT_ROW_H, BLACK);
        } else if row_bg != BLACK {
            f.fill(0, y, MAIN_W, PAT_ROW_H, row_bg);
        }
        fill_pattern_lane_stripes(
            f,
            &lanes,
            app.scroll_channel,
            y,
            PAT_ROW_H,
            row_bg,
            module,
            &group_levels,
        );
        let mut row_glow = 0.0f32;
        if let Some(band_y) = play_band_y {
            let oy0 = y.max(band_y);
            let oy1 = (y + PAT_ROW_H).min(band_y + PAT_ROW_H);
            if oy1 > oy0 {
                f.fill(0, oy0, MAIN_W, oy1 - oy0, PLAY_ROW_BG);
                fill_pattern_lane_stripes(
                    f,
                    &lanes,
                    app.scroll_channel,
                    oy0,
                    oy1 - oy0,
                    PLAY_ROW_BG,
                    module,
                    &group_levels,
                );
                // Smooth illumination: as a row passes through the playhead
                // band it brightens gradually instead of switching abruptly.
                row_glow = (oy1 - oy0) as f32 / PAT_ROW_H as f32;
            }
        }
        let base_col = if adjacent {
            if row == 0 || row % 16 == 0 {
                0x4E6278
            } else if row % 4 == 0 {
                0x3E5064
            } else {
                0x334253
            }
        } else if row == 0 || row % 16 == 0 {
            YELLOW
        } else if row % 4 == 0 {
            LGRAY
        } else {
            DGRAY
        };
        let paused_line = playing_here && eng.paused && !adjacent && row == eng.row;
        let stopped_selected = !eng.transport_playing() && !adjacent && row == app.cursor_row;
        let row_col = if paused_line || stopped_selected {
            YELLOW
        } else if row_glow > 0.0 {
            mix_rgb(base_col, YELLOW, row_glow.sqrt() * PLAY_ROW_NUMBER_GLOW)
        } else {
            base_col
        };
        f.text(0, y + 1, &format!("{:03X}", row), row_col);

        for slot in 0..PAT_VISIBLE_CHANNELS {
            let Some(lane) = lanes.get(app.scroll_channel + slot).copied() else {
                break;
            };
            let x0 = PAT_GUTTER + slot as i32 * PAT_CELL_W;
            let ch = match lane {
                PatternLane::Channel(ch) => ch,
                PatternLane::Group(gi) => {
                    let lvl = group_levels.get(gi).copied().unwrap_or(0.0);
                    let col = mix_rgb(group_accent(gi), BLACK, 0.58 - lvl * 0.25);
                    f.vline(x0, y, PAT_ROW_H, col);
                    continue;
                }
            };
            if ch >= module.channels {
                continue;
            }
            let cell = src_pat.get(row, ch, module.channels);
            if !adjacent {
                if let Some((r0, r1, c0, c1)) = sel_bounds {
                    if row >= r0 && row <= r1 && ch >= c0 && ch <= c1 {
                        f.fill(x0 - 1, y, 82, PAT_ROW_H, 0x0D2B55);
                    }
                }
            }
            let mut chars = [' '; 10];
            let mut colors = [DGRAY; 10];
            // Note (cols 0..3)
            let nl = note_label(cell.note);
            for i in 0..3 {
                chars[i] = nl[i];
            }
            let ncol = if cell.note == 0 {
                DGRAY
            } else if cell.note == NOTE_OFF {
                LRED
            } else {
                WHITE
            };
            for c in colors.iter_mut().take(3) {
                *c = ncol;
            }
            // Instrument (cols 3..5)
            let il = cell.instrument_label();
            chars[3] = il[0];
            chars[4] = il[1];
            let icol = if cell.instrument == 0 { DGRAY } else { YELLOW };
            colors[3] = icol;
            colors[4] = icol;
            // Volume (cols 5..7)
            let vl = cell.volume_label();
            chars[5] = vl[0];
            chars[6] = vl[1];
            let vcol = if cell.volume == 0 { DGRAY } else { LCYAN };
            colors[5] = vcol;
            colors[6] = vcol;
            // Effect + param (cols 7..10)
            if cell.has_effect() {
                let el = cell.effect_label();
                chars[7] = el[0];
                chars[8] = el[1];
                chars[9] = el[2];
                colors[7] = LMAGENTA;
                colors[8] = LGRAY;
                colors[9] = LGRAY;
            } else {
                chars[7] = '.';
                chars[8] = '.';
                chars[9] = '.';
                colors[7] = DGRAY;
                colors[8] = DGRAY;
                colors[9] = DGRAY;
            }

            let cursor_col = if !adjacent && row == app.cursor_row && ch == app.cursor_channel {
                Some(match app.cursor_pos {
                    0 => 0,
                    1 => 3,
                    2 => 4,
                    3 => 5,
                    4 => 6,
                    5 => 7,
                    6 => 8,
                    _ => 9,
                })
            } else {
                None
            };

            for c in 0..10 {
                let highlighted = match cursor_col {
                    Some(0) if app.cursor_pos == 0 => c < 3,
                    Some(cc) => c == cc,
                    None => false,
                };
                let content = chars[c] != ' ' && (colors[c] != DGRAY || highlighted);
                let mut fg = if highlighted {
                    if chars[c] == '.' {
                        LGRAY
                    } else {
                        YELLOW
                    }
                } else {
                    colors[c]
                };
                if adjacent {
                    fg = adjacent_color(chars[c], fg);
                    if band_active && content && row_glow > 0.0 {
                        let lit = row_glow.sqrt() * 0.8;
                        fg = mix_rgb(fg, PLAY_GLOW_COLOR, lit);
                    }
                } else if band_active && content {
                    // During playback, unplayed row text is dimmed 20% so the
                    // playhead-lit rows stand out more. As a row passes through
                    // the band it transitions smoothly from dimmed to warm-lit.
                    let lit = if row_glow > 0.0 {
                        row_glow.sqrt() * 0.9
                    } else {
                        0.0
                    };
                    if !highlighted {
                        fg = mix_rgb(fg, BLACK, 0.2 * (1.0 - lit));
                    }
                    if lit > 0.0 {
                        fg = mix_rgb(fg, PLAY_GLOW_COLOR, lit);
                    }
                }
                let bg = if highlighted { Some(CURSOR_BG) } else { None };
                f.glyph(x0 + c as i32 * 8, y + 1, chars[c], fg, bg, 1);
            }
        }
    }
    draw_group_lane_meters(f, module, &lanes, app.scroll_channel, &group_levels);
    draw_group_member_rails(
        f,
        module,
        &lanes,
        app.scroll_channel,
        PAT_ROWS_Y,
        PAT_VISIBLE_ROWS as i32 * PAT_ROW_H,
    );
    f.reset_clip();

    let border_col = if app.live_record {
        Some(LRED)
    } else if app.edit_mode {
        Some(0xCC8800)
    } else {
        None
    };
    if let Some(col) = border_col {
        f.rect(
            0,
            PAT_ROWS_Y - 1,
            MAIN_W,
            PAT_VISIBLE_ROWS as i32 * PAT_ROW_H + 2,
            col,
        );
    }

    // Row scrollbar on the right edge; click/drag is handled by input.
    f.scrollbar_v(
        PATTERN_ROWS_SCROLL_X,
        PAT_ROWS_Y,
        PATTERN_ROWS_SCROLL_W,
        PATTERN_ROWS_SCROLL_H,
        rows,
        PAT_VISIBLE_ROWS,
        app.scroll_row,
    );
    draw_pattern_selection_frame(f, app, module, view_top, row_px, spots);
    draw_pattern_toolbar(f, app, module, spots);
    draw_pattern_channel_bar(f, app, module);
}

/// Outline the selected pattern block and draw its bottom-right button bar:
/// the Loop? checkbox (arms F5/Space to loop the selected rows/channels) and
/// ▼/▲ transpose buttons (one scale step when LOCK is on, else ±1 semitone).
fn draw_pattern_selection_frame(
    f: &mut Frame,
    app: &App,
    module: &Module,
    view_top: i32,
    row_px: i32,
    spots: &mut Vec<Hotspot>,
) {
    let Some(frame) = app.pattern_selection_frame_at(module, view_top, row_px) else {
        return;
    };
    let armed = app.pattern_sel_loop;
    let col = if armed { YELLOW } else { WHITE };
    f.rect(frame.x, frame.y, frame.w, frame.h, col);

    let (bx, by, bw, bh) = frame.toggle;
    f.fill(bx, by, bw, bh, if armed { 0x1B2A55 } else { 0x000A1A });
    f.rect(bx, by, bw, bh, col);
    f.text(bx + 2, by + 2, "Loop?", if armed { YELLOW } else { WHITE });
    let cx = bx + 42;
    let cy = by + 2;
    f.rect(cx, cy, 8, 8, if armed { YELLOW } else { LGRAY });
    if armed {
        f.line(cx + 1, cy + 1, cx + 6, cy + 6, YELLOW);
        f.line(cx + 6, cy + 1, cx + 1, cy + 6, YELLOW);
    }
    spot(spots, bx, by, bw, bh, Action::ToggleSelectionLoop);

    draw_selection_arrow(
        f,
        spots,
        frame.transpose_down,
        false,
        col,
        Action::SelectionTranspose(-1),
    );
    draw_selection_arrow(
        f,
        spots,
        frame.transpose_up,
        true,
        col,
        Action::SelectionTranspose(1),
    );
}

/// One of the selection bar's triangle transpose buttons (▼ when `up` is
/// false, ▲ when true).
fn draw_selection_arrow(
    f: &mut Frame,
    spots: &mut Vec<Hotspot>,
    rect: (i32, i32, i32, i32),
    up: bool,
    col: u32,
    action: Action,
) {
    let (x, y, w, h) = rect;
    f.fill(x, y, w, h, 0x000A1A);
    f.rect(x, y, w, h, col);
    let cx = x + w / 2;
    let top = y + (h - 5) / 2;
    for row in 0..5 {
        let half = if up { row } else { 4 - row };
        f.fill(cx - half, top + row, half * 2 + 1, 1, WHITE);
    }
    spot(spots, x, y, w, h, action);
}

pub(super) fn pat_toolbar_button(
    f: &mut Frame,
    spots: &mut Vec<Hotspot>,
    x: i32,
    w: i32,
    label: &str,
    active: bool,
    tint: u8,
    action: Action,
) {
    let (bg, border, fg) = if active {
        match tint {
            1 => (0x660000, LRED, LRED),
            2 => (0x553300, 0xCC8800, YELLOW),
            _ => (CURSOR_BG, YELLOW, WHITE),
        }
    } else if tint == 3 {
        (0x000014, 0x182838, DGRAY)
    } else {
        (0x000044, PANEL_LINE_DIM, LGRAY)
    };
    let y = PAT_TOOLBAR_Y;
    f.fill(x, y, w, PAT_TOOLBAR_H, bg);
    f.rect(x, y, w, PAT_TOOLBAR_H, border);
    let tw = label.chars().count() as i32 * 8;
    if tw <= w - 2 {
        f.text(x + (w - tw) / 2, y + 1, label, fg);
    }
    spot(spots, x, y, w, PAT_TOOLBAR_H, action);
}

pub(super) fn draw_pattern_toolbar(
    f: &mut Frame,
    app: &App,
    module: &Module,
    spots: &mut Vec<Hotspot>,
) {
    let y = PAT_TOOLBAR_Y;
    f.fill(0, y, MAIN_W, PAT_TOOLBAR_H, 0x000014);
    f.hline(0, y, MAIN_W, PANEL_LINE_DIM);
    let mut x = 2;
    pat_toolbar_button(f, spots, x, 46, "TOOLS", false, 0, Action::OpenPatternTools);
    x += 48;
    f.text(x, y + 1, "STEP", LBLUE);
    x += 34;
    pat_toolbar_button(f, spots, x, 12, "-", false, 0, Action::EditStepDec);
    x += 13;
    f.fill(x, y + 1, 18, PAT_TOOLBAR_H - 2, BLACK);
    f.rect(x, y + 1, 18, PAT_TOOLBAR_H - 2, PANEL_LINE_DIM);
    let step_txt = format!("{:>2}", app.edit_step);
    f.text(x + 1, y + 1, &step_txt, YELLOW);
    x += 19;
    pat_toolbar_button(f, spots, x, 12, "+", false, 0, Action::EditStepInc);
    x += 14;
    pat_toolbar_button(
        f,
        spots,
        x,
        42,
        "WRAP",
        app.pattern_wrap_next,
        0,
        Action::TogglePatternWrap,
    );
    x += 44;
    let cp_label = format!("CP:{}", app.copy_scope.short_label());
    pat_toolbar_button(
        f,
        spots,
        x,
        62,
        &cp_label,
        app.copy_scope != CopyScope::All,
        0,
        Action::CycleCopyScope,
    );
    x += 64;
    pat_toolbar_button(
        f,
        spots,
        x,
        44,
        "CHORD",
        app.chord_mode,
        0,
        Action::ToggleChordMode,
    );
    pat_toolbar_button(
        f,
        spots,
        PAT_CHORD_TYPE_BTN_X,
        PAT_CHORD_TYPE_BTN_W,
        app.chord_name(),
        app.chord_mode || app.chord_type_menu_open,
        0,
        Action::ChordTypeMenu,
    );
    x = PAT_CHORD_TYPE_BTN_X + PAT_CHORD_TYPE_BTN_W + 6;
    let edit_label = if app.edit_mode { "EDIT ON" } else { "EDIT OFF" };
    pat_toolbar_button(
        f,
        spots,
        x,
        68,
        edit_label,
        app.edit_mode,
        2,
        Action::ToggleEditMode,
    );
    x += 74;
    let has_sel = app.pattern_sel.is_some_and(|sel| !sel.is_single_cell());
    pat_toolbar_button(
        f,
        spots,
        x,
        72,
        "PLAY SEL",
        false,
        if has_sel { 0 } else { 3 },
        Action::PlaySelection,
    );
    let sel_x = x + 80;
    let sel_txt = match app.pattern_sel {
        Some(sel) => {
            let (r0, r1, c0, c1) = sel.bounds();
            format!("SEL {}x{}", r1 - r0 + 1, c1 - c0 + 1)
        }
        None => "SEL --".to_string(),
    };
    let scale_lock_x = 572;
    let max_chars = ((scale_lock_x - sel_x - 2) / 8).max(1) as usize;
    f.text_lim(sel_x, y + 1, &sel_txt, DGRAY, max_chars);
    let lock_tint = if module.scale_snaps() { 2 } else { 0 };
    pat_toolbar_button(
        f,
        spots,
        scale_lock_x,
        38,
        "LOCK",
        module.scale_lock,
        lock_tint,
        Action::JamScaleLockToggle,
    );
    let root_label = JAM_ROOT_NAMES[module.scale_root_pc() as usize];
    pat_toolbar_button(
        f,
        spots,
        612,
        22,
        root_label,
        module.scale_snaps(),
        0,
        Action::JamRootCycle,
    );
    pat_toolbar_button(
        f,
        spots,
        PAT_SCALE_BTN_X,
        PAT_SCALE_BTN_W,
        &module.scale_short(),
        module.scale_snaps()
            || (app.jam_scale_menu_open && app.scale_menu_anchor == Some(ScaleMenuAnchor::Pattern)),
        0,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Pattern),
    );
    if app.chord_type_menu_open {
        draw_chord_type_menu(f, app, spots);
    }
    if app.jam_scale_menu_open && app.scale_menu_anchor == Some(ScaleMenuAnchor::Pattern) {
        draw_scale_menu(f, app, module, ScaleMenuAnchor::Pattern, None, spots);
    }
}

/// Shared Chord-Type-style scrollable scale selector popup used by Pattern,
/// Jam, Song, and Grid. Includes built-in scales, custom scales, and a pinned
/// button to open the Custom Scale Editor modal.
pub(super) fn draw_scale_menu(
    f: &mut Frame,
    app: &App,
    module: &Module,
    anchor: ScaleMenuAnchor,
    grid_popup: Option<(i32, i32)>,
    spots: &mut Vec<Hotspot>,
) {
    let total = module.scale_count();
    let visible = SCALE_MENU_VISIBLE.min(total.max(1));
    let scroll = app.scale_menu_scroll.min(total.saturating_sub(visible));
    let (x, y, w, h) = scale_menu_rect(anchor, total, grid_popup);
    f.fill(x + 2, y + 2, w, h, 0x000004);
    f.fill(x, y, w, h, 0x00081A);
    f.rect(x, y, w, h, WHITE);
    f.fill(x + 1, y + 1, w - 2, SCALE_MENU_HEADER_H - 1, PANEL_HEAD);
    f.text(x + 6, y + 3, "SCALE", YELLOW);
    let current = module.scale_idx();
    let counter = format!("{}/{}", current + 1, total);
    let cw = counter.chars().count() as i32 * 8;
    f.text(x + w - cw - 4, y + 3, &counter, LBLUE);
    for vis in 0..visible {
        let idx = scroll + vis;
        if idx >= total {
            break;
        }
        let (rx, ry, rw, rh) = scale_menu_item_rect(anchor, total, vis, grid_popup);
        let hovered = app.jam_scale_menu_hover == Some(idx);
        let selected = current == idx;
        let is_custom = module.is_custom_scale(idx);
        let bg = if hovered {
            0x1B4076
        } else if selected {
            0x1B2A55
        } else {
            0x000818
        };
        let border = if hovered {
            WHITE
        } else if selected {
            YELLOW
        } else {
            PANEL_LINE_DIM
        };
        let fg = if hovered {
            WHITE
        } else if selected {
            YELLOW
        } else if is_custom {
            LCYAN
        } else {
            LGRAY
        };
        f.fill(rx, ry, rw, rh - 1, bg);
        f.rect(rx, ry, rw, rh - 1, border);
        if selected {
            f.text(rx + 4, ry + 3, "*", YELLOW);
        } else if is_custom {
            f.text(rx + 4, ry + 3, "+", LCYAN);
        }
        let name = module.scale_name_at(idx);
        f.text_lim(rx + 14, ry + 3, &name, fg, ((rw - 18) / 8).max(1) as usize);
        spot(spots, rx, ry, rw, rh, Action::JamScaleSelect(idx));
    }
    if total > SCALE_MENU_VISIBLE {
        f.scrollbar_v(
            x + w - 8,
            y + SCALE_MENU_HEADER_H + 1,
            7,
            visible as i32 * SCALE_MENU_ROW_H,
            total,
            visible,
            scroll,
        );
    }
    let (ex, ey, ew, eh) = scale_menu_edit_rect(anchor, total, grid_popup);
    f.button(ex, ey, ew, eh, "EDIT SCALES...", LCYAN, 0x001E34, false);
    spot(spots, ex, ey, ew, eh, Action::OpenScaleEditor);
}

fn draw_chord_type_menu(f: &mut Frame, app: &App, spots: &mut Vec<Hotspot>) {
    let (x, y, w, h) = pat_chord_menu_rect();
    f.fill(x + 2, y + 2, w, h, 0x000004);
    f.fill(x, y, w, h, 0x00081A);
    f.rect(x, y, w, h, WHITE);
    f.fill(x + 1, y + 1, w - 2, PAT_CHORD_MENU_HEADER_H - 1, PANEL_HEAD);
    f.text(x + 6, y + 4, "CHORD TYPE", YELLOW);
    for (idx, (name, _)) in CHORD_TYPES.iter().enumerate() {
        let (rx, ry, rw, rh) = pat_chord_menu_item_rect(idx);
        let hovered = app.chord_type_menu_hover == Some(idx);
        let selected = app.chord_type % CHORD_TYPES.len() == idx;
        let bg = if hovered {
            0x1B4076
        } else if selected {
            0x1B2A55
        } else {
            0x000818
        };
        let border = if hovered {
            WHITE
        } else if selected {
            YELLOW
        } else {
            PANEL_LINE_DIM
        };
        let fg = if hovered {
            WHITE
        } else if selected {
            YELLOW
        } else {
            LGRAY
        };
        f.fill(rx, ry, rw, rh - 1, bg);
        f.rect(rx, ry, rw, rh - 1, border);
        if selected {
            f.text(rx + 4, ry + 3, "*", YELLOW);
        }
        f.text_lim(rx + 14, ry + 3, name, fg, ((rw - 18) / 8) as usize);
        spot(spots, rx, ry, rw, rh, Action::ChordTypeSelect(idx));
    }
}

/// Header pattern selector drop-down: lists every pattern in the module with
/// row/event counts and order usage. Selecting a referenced pattern switches
/// to an order using it; unreferenced patterns open for direct editing.
pub(super) fn draw_pattern_menu(
    f: &mut Frame,
    app: &App,
    module: &Module,
    spots: &mut Vec<Hotspot>,
) {
    if !app.pattern_menu_open {
        return;
    }
    let (x, y, w, h) = pattern_menu_rect();
    f.fill(x + 2, y + 2, w, h, 0x000004);
    f.fill(x, y, w, h, 0x00081A);
    f.rect(x, y, w, h, YELLOW);
    f.fill(x + 1, y + 1, w - 2, PATTERN_MENU_HEADER_H - 1, PANEL_HEAD);
    f.text(x + 6, y + 3, "PATTERNS", YELLOW);
    let total = module.patterns.len();
    let visible = PATTERN_MENU_VISIBLE;
    let scroll = app.pattern_menu_scroll.min(total.saturating_sub(visible));
    let current = app.current_pattern_index(module);
    let selected = app
        .pattern_menu_hover
        .unwrap_or(current)
        .min(total.saturating_sub(1));
    if total > 0 {
        let count = format!("{:02X}/{:02X}", selected, total);
        let cx = x + w - 6 - count.chars().count() as i32 * 8;
        f.text(cx, y + 3, &count, LBLUE);
    }
    for vis in 0..visible {
        let idx = scroll + vis;
        if idx >= total {
            break;
        }
        let (rx, ry, rw, rh) = pattern_menu_item_rect(vis);
        let hovered = app.pattern_menu_hover == Some(idx);
        let is_current = idx == current;
        let marked = app.pattern_menu_marks.contains(&idx);
        let bg = if hovered {
            0x1B4076
        } else if is_current {
            0x1B2A55
        } else if vis % 2 == 0 {
            0x0E1C33
        } else {
            0x0A1628
        };
        f.fill(rx, ry, rw, rh, bg);
        if hovered || is_current {
            f.rect(rx, ry, rw, rh, if hovered { WHITE } else { YELLOW });
        }
        f.text(
            rx + 3,
            ry + 2,
            if marked { "[x]" } else { "[ ]" },
            if marked { LCYAN } else { DGRAY },
        );
        let pc = pattern_color(idx);
        let (rows, events) = module
            .pattern_at(idx)
            .map(|p| (p.rows, p.cells.iter().filter(|c| !c.is_empty()).count()))
            .unwrap_or((0, 0));
        let used: Vec<usize> = module
            .orders
            .iter()
            .enumerate()
            .filter_map(|(oi, &p)| (p as usize == idx).then_some(oi))
            .collect();
        let mut lane_uses: Vec<(usize, usize)> = Vec::new();
        for slot in 0..module.orders.len() {
            for ch in 0..module.channels {
                if let LaneRef::Pattern(p) = module.lane_ref(slot, ch) {
                    if p as usize == idx && lane_uses.len() < 3 {
                        lane_uses.push((slot, ch));
                    }
                }
            }
        }
        let usage = if used.is_empty() && lane_uses.is_empty() {
            "unused".to_string()
        } else {
            let mut s = String::new();
            if !used.is_empty() {
                s.push_str("ORD ");
                for (i, &oi) in used.iter().take(3).enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    s.push_str(&format!("{:02X}", oi));
                }
                if used.len() > 3 {
                    s.push('+');
                }
            }
            if !lane_uses.is_empty() {
                if !s.is_empty() {
                    s.push(' ');
                }
                s.push_str("LANE ");
                for (i, &(slot, ch)) in lane_uses.iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    s.push_str(&format!("{:02X}:{}", slot, ch + 1));
                }
            }
            s
        };
        let marker = if is_current { "*" } else { " " };
        let label = format!(
            "{}P{:02X} {:>3}r {:>5}ev  {}",
            marker, idx, rows, events, usage
        );
        let fg = if hovered {
            YELLOW
        } else if is_current {
            WHITE
        } else if marked {
            LCYAN
        } else {
            pc
        };
        f.text_lim(rx + 30, ry + 2, &label, fg, ((rw - 34) / 8) as usize);
        spot(spots, rx, ry, rw, rh, Action::PatternSelect(idx));
    }
    if total > visible {
        f.scrollbar_v(
            x + w - 8,
            y + PATTERN_MENU_HEADER_H,
            7,
            visible as i32 * PATTERN_MENU_ROW_H,
            total,
            visible,
            scroll,
        );
    }
    let (nx, ny, nw, nh) = pattern_menu_new_btn_rect();
    f.button(nx, ny, nw, nh, "+ NEW", LGRAY, 0x000066, false);
    spot(spots, nx, ny, nw, nh, Action::PatternMenuNew);
    let (dx, dy, dw, dh) = pattern_menu_delete_btn_rect();
    let marked_count = app.pattern_menu_marks.len();
    let can_delete = marked_count > 0 || app.pattern_menu_hover.is_some();
    let del_label = if marked_count > 0 {
        format!("DELETE {}", marked_count)
    } else {
        "DELETE".to_string()
    };
    f.button(
        dx,
        dy,
        dw,
        dh,
        &del_label,
        if can_delete { LGRAY } else { DGRAY },
        0x000066,
        false,
    );
    spot(spots, dx, dy, dw, dh, Action::PatternMenuDelete);
    let hint = "Space=mark";
    let hx = nx + nw + 4;
    if hx + hint.chars().count() as i32 * 8 < dx - 2 {
        f.text(hx, ny + 4, hint, 0x4C6C8C);
    }
}
