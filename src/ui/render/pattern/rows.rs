//! Pattern row grid, smooth-follow rendering and row scrollbar.

use super::*;

pub(crate) fn draw_pattern_rows(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    module: &Module,
    pat_idx: usize,
    pat: &Pattern,
    lanes: &[PatternLane],
    group_levels: &[f32],
) -> (i32, i32) {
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
            lanes,
            app.scroll_channel,
            y,
            PAT_ROW_H,
            row_bg,
            module,
            group_levels,
        );
        let mut row_glow = 0.0f32;
        if let Some(band_y) = play_band_y {
            let oy0 = y.max(band_y);
            let oy1 = (y + PAT_ROW_H).min(band_y + PAT_ROW_H);
            if oy1 > oy0 {
                f.fill(0, oy0, MAIN_W, oy1 - oy0, PLAY_ROW_BG);
                fill_pattern_lane_stripes(
                    f,
                    lanes,
                    app.scroll_channel,
                    oy0,
                    oy1 - oy0,
                    PLAY_ROW_BG,
                    module,
                    group_levels,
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
    draw_group_lane_meters(f, module, lanes, app.scroll_channel, group_levels);
    draw_group_member_rails(
        f,
        module,
        lanes,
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
    (view_top, row_px)
}
