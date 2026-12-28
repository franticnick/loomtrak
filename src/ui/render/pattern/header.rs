//! Pattern header, group banners, lane accents and channel-group row helpers.

use super::*;

pub(crate) const PLAY_GLOW_COLOR: u32 = 0xFFF0B8;

pub(crate) const PLAY_ROW_NUMBER_GLOW: f32 = 0.65;

pub(crate) fn adjacent_color(ch: char, color: u32) -> u32 {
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

pub(crate) fn mix_rgb(a: u32, b: u32, t: f32) -> u32 {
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
pub(crate) fn channel_header_badge(
    eng: &Engine,
    ch: usize,
    compact: bool,
) -> Option<(&'static str, u32)> {
    if eng.mute.get(ch).copied().unwrap_or(false) {
        Some((if compact { "MT" } else { "MUTE" }, RED))
    } else if eng.solo.get(ch).copied().unwrap_or(false) {
        Some((if compact { "SL" } else { "SOLO" }, YELLOW))
    } else {
        None
    }
}

pub(crate) const LANE_EVEN_TINT: u32 = 0x6A8CAE;

pub(crate) const LANE_EVEN_AMOUNT: f32 = 0.14;

/// Group accent mixed into a member channel's lane background (on top of the
/// alternating lane shade). Strong enough to mark the columns as belonging
/// to the group at a glance, but still a tint so notes, selection and
/// playback highlights stay readable on top of it.
pub(crate) const GROUP_MEMBER_TINT: f32 = 0.16;

pub(crate) const CURSOR_ROW_BG: u32 = 0x001A40;

pub(crate) const BEAT_ROW_BG: u32 = 0x0D1A24;

pub(crate) const BAR_ROW_BG: u32 = 0x152A38;

pub(crate) const ADJ_BEAT_ROW_BG: u32 = 0x08121A;

pub(crate) const ADJ_BAR_ROW_BG: u32 = 0x0E1D28;

pub(crate) fn pattern_row_bg(adjacent: bool, row: usize, is_cursor_row: bool) -> u32 {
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

pub(crate) fn pattern_lane_bg(base: u32, ch: usize) -> u32 {
    if ch % 2 == 0 {
        base
    } else {
        mix_rgb(base, LANE_EVEN_TINT, LANE_EVEN_AMOUNT)
    }
}

pub(crate) const GROUP_ACCENTS: [u32; 4] = [LCYAN, LGREEN, LMAGENTA, 0xFFAA55];

pub(crate) fn group_accent(gi: usize) -> u32 {
    GROUP_ACCENTS[gi % GROUP_ACCENTS.len()]
}

pub(crate) fn group_activity_levels(eng: &Engine, module: &Module) -> Vec<f32> {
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

pub(crate) fn fill_pattern_lane_stripes(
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
pub(crate) fn draw_group_member_rails(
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
pub(crate) fn draw_group_lane_meters(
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
pub(crate) fn pattern_channel_grid_badge(module: &Module, ch: usize) -> Option<(usize, bool)> {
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
pub(crate) fn draw_group_band(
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

pub(crate) fn draw_pattern_header(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    module: &Module,
    group_levels: &[f32],
    spots: &mut Vec<Hotspot>,
) -> Vec<PatternLane> {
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
    draw_group_band(f, app, module, &lanes, group_levels, spots);
    draw_group_member_rails(
        f,
        module,
        &lanes,
        app.scroll_channel,
        PAT_HEADER_Y,
        PAT_HEADER_H,
    );
    lanes
}
