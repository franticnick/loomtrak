//! Rendering helpers extracted from the monolithic render module.

use super::*;

pub(super) fn title_scroll_offset(text_w: i32, avail: i32, elapsed: f32) -> i32 {
    if text_w <= avail {
        return 0;
    }
    const SPEED: f32 = 22.0;
    const HOLD: f32 = 1.4;
    const GAP: f32 = 24.0;
    let scroll_secs = (text_w as f32 + GAP) / SPEED;
    let cycle = HOLD + scroll_secs;
    let t = elapsed.rem_euclid(cycle);
    if t < HOLD {
        0
    } else {
        ((t - HOLD) * SPEED).min(text_w as f32 + GAP) as i32
    }
}

const TOP_PREV_X: i32 = 348;

const TOP_NEXT_X: i32 = 368;

const TOP_NAV_W: i32 = 18;

const TOP_TITLE_X: i32 = 140;

const TOP_TITLE_Y: i32 = 2;

const TOP_TITLE_W: i32 = 206;

const TOP_TITLE_H: i32 = 12;

const TOP_TITLE_BG: u32 = 0x000018;

pub(super) fn draw_top_bar(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    f.fill(0, 0, SCREEN_W as i32, TOP_H, PANEL_HEAD);
    f.hline(0, TOP_H - 1, SCREEN_W as i32, BLACK);
    f.text(6, 4, "Loom", LCYAN);
    f.text(6 + 4 * 8, 4, "Trak", YELLOW);
    spot(spots, 2, 0, 72, TOP_H, Action::OpenWelcome);
    // Engine badge (XM linear vs ProTracker/Amiga periods). Click to toggle.
    let badge = if eng.module.linear() {
        "XM-LIN"
    } else {
        "PT-AMI"
    };
    let badge_bg = if eng.module.linear() {
        0x000066
    } else {
        0x223300
    };
    f.fill(78, 2, 56, 12, badge_bg);
    f.rect(
        78,
        2,
        56,
        12,
        if eng.module.linear() { LCYAN } else { LGREEN },
    );
    f.text(
        86,
        4,
        badge,
        if eng.module.linear() { LCYAN } else { LGREEN },
    );
    spots.push(Hotspot {
        x: 78,
        y: 2,
        w: 56,
        h: 12,
        action: Action::ToggleLinear,
    });

    let module = &eng.module;
    let name = if !module.name.is_empty() {
        module.name.clone()
    } else if let Some(p) = &module.path {
        p.file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "untitled".into())
    } else {
        "untitled".to_string()
    };
    // Carved inset well: dark recessed field (bevel dark top/left, light
    // bottom/right) with a glowing title. Long titles scroll as a marquee
    // instead of being cut off.
    f.fill(
        TOP_TITLE_X,
        TOP_TITLE_Y,
        TOP_TITLE_W,
        TOP_TITLE_H,
        TOP_TITLE_BG,
    );
    f.hline(TOP_TITLE_X, TOP_TITLE_Y, TOP_TITLE_W, BLACK);
    f.vline(TOP_TITLE_X, TOP_TITLE_Y, TOP_TITLE_H, BLACK);
    f.hline(
        TOP_TITLE_X,
        TOP_TITLE_Y + TOP_TITLE_H - 1,
        TOP_TITLE_W,
        LBLUE,
    );
    f.vline(
        TOP_TITLE_X + TOP_TITLE_W - 1,
        TOP_TITLE_Y,
        TOP_TITLE_H,
        LBLUE,
    );
    f.set_clip(142, TOP_TITLE_Y + 1, TOP_TITLE_W - 18, TOP_TITLE_H - 2);
    let name_w = name.chars().count() as i32 * 8;
    let star_w = if module.modified { 8 } else { 0 };
    let off = if app.reduced_motion {
        0
    } else {
        title_scroll_offset(
            name_w + star_w,
            186,
            app.title_scroll_epoch.elapsed().as_secs_f32(),
        )
    };
    let tx = 144 - off;
    // Crisp yellow title matches the "Trak" logotype and yellow panel
    // headings; the unsaved * is red so it still stands out.
    f.text(tx, 4, &name, YELLOW);
    if module.modified {
        f.text(tx + name_w, 4, "*", LRED);
    }
    f.reset_clip();
    // Subtle chevron signals that the song title opens the file/folder menu.
    f.text(TOP_TITLE_X + TOP_TITLE_W - 12, 4, "v", LCYAN);
    spot(
        spots,
        TOP_TITLE_X,
        TOP_TITLE_Y,
        TOP_TITLE_W,
        TOP_TITLE_H,
        Action::SongList,
    );
    if matches!(app.song_folder_nav, Some((_, total)) if total > 1) {
        f.button(TOP_PREV_X, 2, TOP_NAV_W, 12, "<", LGRAY, 0x000066, false);
        spot(spots, TOP_PREV_X, 2, TOP_NAV_W, 12, Action::SongPrev);
        f.button(TOP_NEXT_X, 2, TOP_NAV_W, 12, ">", LGRAY, 0x000066, false);
        spot(spots, TOP_NEXT_X, 2, TOP_NAV_W, 12, Action::SongNext);
    }

    let transport_playing = eng.transport_playing();
    let song_active = transport_playing && eng.mode == PlayMode::Song && !eng.paused;
    let pat_active = transport_playing && eng.mode == PlayMode::Pattern && !eng.paused;
    let (play_label, play_fg) = if app.screen == Screen::Grid {
        ("PLAY", LCYAN)
    } else if app.screen == Screen::Pattern && app.pattern_sel_loop {
        ("PLAY", YELLOW)
    } else {
        ("PLAY", LGRAY)
    };
    f.button(392, 2, 60, 12, play_label, play_fg, 0x000066, song_active);
    spot(spots, 392, 2, 60, 12, Action::PlaySong);
    f.button(456, 2, 48, 12, "PTN", LGRAY, 0x000066, pat_active);
    spot(spots, 456, 2, 48, 12, Action::PlayPattern);
    f.button(508, 2, 58, 12, "STOP", LGRAY, 0x000066, false);
    spot(spots, 508, 2, 58, 12, Action::Stop);
    let paused = transport_playing && eng.paused;
    f.button(
        570,
        2,
        56,
        12,
        if paused { "RESUME" } else { "PAUSE" },
        LGRAY,
        0x000066,
        paused,
    );
    spot(spots, 570, 2, 56, 12, Action::PauseResume);
    // Record arm (live note recording while playing).
    let rec_on = app.live_record;
    f.fill(632, 2, 44, 12, if rec_on { 0x660000 } else { 0x000044 });
    f.rect(632, 2, 44, 12, if rec_on { LRED } else { PANEL_LINE_DIM });
    f.text(642, 4, "REC", if rec_on { LRED } else { LGRAY });
    spot(spots, 632, 2, 44, 12, Action::ToggleRecord);
    let (state, col) = if eng.row_preview_active() {
        ("PREVIEW", LCYAN)
    } else if eng.transport_playing() {
        if eng.paused {
            ("PAUSED", YELLOW)
        } else {
            match eng.mode {
                PlayMode::Song => ("SONG", YELLOW),
                PlayMode::Pattern => ("PTN", YELLOW),
                PlayMode::Jam => ("JAM", LCYAN),
            }
        }
    } else {
        ("STOPPED", LGRAY)
    };
    f.text(682, 4, state, col);
    f.button(740, 2, 54, 12, "RESCAN", LGRAY, 0x000044, false);
    spot(spots, 740, 2, 54, 12, Action::RescanMidi);
    f.button(798, 2, 60, 12, "PAT WAV", LGRAY, 0x000044, false);
    spot(spots, 798, 2, 60, 12, Action::ExportPatternWav);
    f.button(
        860,
        2,
        44,
        12,
        "THEME",
        LGRAY,
        0x000044,
        app.theme_menu_open,
    );
    spot(spots, 860, 2, 44, 12, Action::ThemeMenu);
    f.button(908, 2, 44, 12, "? F1", LGRAY, 0x000044, false);
    spot(spots, 908, 2, 44, 12, Action::OpenContextHelp);
}

pub(super) fn draw_theme_menu(f: &mut Frame, app: &App, spots: &mut Vec<Hotspot>) {
    let (x, y, w, h) = theme_menu_rect();
    f.fill(x + 2, y + 2, w, h, 0x000004);
    f.fill(x, y, w, h, 0x00081A);
    f.rect(x, y, w, h, WHITE);
    f.fill(x + 1, y + 1, w - 2, THEME_MENU_HEADER_H - 1, PANEL_HEAD);
    f.text(x + 6, y + 4, "SELECT THEME", YELLOW);
    for (idx, theme) in crate::ui::theme::ALL_THEMES.iter().enumerate() {
        let (rx, ry, rw, rh) = theme_menu_item_rect(idx);
        let hovered = app.theme_menu_hover == Some(idx);
        let selected = *theme == app.theme;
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
        f.text_lim(rx + 14, ry + 3, theme.name(), fg, ((rw - 18) / 8) as usize);
        spot(spots, rx, ry, rw, rh, Action::ThemeSelect(idx));
    }
}

pub(super) fn draw_deck(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    let ins_num = app.current_instrument_number();
    let ins = &module.instruments[(ins_num - 1) as usize];

    // ---- Panel A: instrument -------------------------------------------
    f.panel(0, DECK_Y, 224, DECK_H, "INSTRUMENT", YELLOW);
    let y = DECK_Y + 12;
    f.text(6, y, "INS", DGRAY);
    f.button(30, y - 2, 14, 12, "<", WHITE, 0x000066, false);
    spot(spots, 30, y - 2, 14, 12, Action::InstrPrev);
    f.fill(46, y - 2, 24, 12, BLACK);
    f.rect(46, y - 2, 24, 12, PANEL_LINE_DIM);
    f.text(50, y, &hex(ins_num as u32, 2), YELLOW);
    f.button(72, y - 2, 14, 12, ">", WHITE, 0x000066, false);
    spot(spots, 72, y - 2, 14, 12, Action::InstrNext);
    let iname = if ins.name.is_empty() {
        "(unnamed)"
    } else {
        &ins.name
    };
    f.text_lim(
        92,
        y,
        iname,
        if ins.name.is_empty() { DGRAY } else { WHITE },
        16,
    );

    let y2 = y + 12;
    f.text(6, y2, "SMP", DGRAY);
    let nsmp = ins.samples.len();
    f.button(
        30,
        y2 - 2,
        14,
        12,
        "<",
        if nsmp > 0 { WHITE } else { DGRAY },
        0x000066,
        false,
    );
    spot(spots, 30, y2 - 2, 14, 12, Action::SamplePrev);
    f.fill(46, y2 - 2, 24, 12, BLACK);
    f.rect(46, y2 - 2, 24, 12, PANEL_LINE_DIM);
    f.text(
        48,
        y2,
        &format!(
            "{}/{}",
            if nsmp == 0 {
                0
            } else {
                app.selected_sample + 1
            },
            nsmp
        ),
        if nsmp > 0 { YELLOW } else { DGRAY },
    );
    f.button(
        72,
        y2 - 2,
        14,
        12,
        ">",
        if nsmp > 0 { WHITE } else { DGRAY },
        0x000066,
        false,
    );
    spot(spots, 72, y2 - 2, 14, 12, Action::SampleNext);
    let sname = ins
        .samples
        .get(app.selected_sample)
        .map(|s| s.name.as_str())
        .unwrap_or("(no sample)");
    f.text_lim(
        92,
        y2,
        if sname.is_empty() { "(unnamed)" } else { sname },
        if nsmp > 0 { LCYAN } else { DGRAY },
        16,
    );

    let smp = ins.samples.get(app.selected_sample);
    let y3 = y + 24;
    if let Some(s) = smp {
        let parts: [(String, u32); 4] = [
            (format!("VOL{}", s.volume), LGRAY),
            (format!(" FIN{:02X}h", s.finetune as u8), LGRAY),
            (format!(" PAN{}", s.panning), LGRAY),
            (format!(" REL{}", s.rel_note), LGRAY),
        ];
        draw_parts_owned(f, 6, y3, &parts);
        let loop_txt = match s.loop_type {
            LoopType::None => "OFF".to_string(),
            LoopType::Forward => format!("F{:04X}+{:04X}", s.loop_start, s.loop_length),
            LoopType::PingPong => format!("P{:04X}+{:04X}", s.loop_start, s.loop_length),
        };
        let line4 = format!("LEN {:5}  LOOP {}", s.frames(), loop_txt);
        f.text_lim(6, y3 + 10, &line4, LGRAY, 27);
    } else {
        f.text(6, y3, "No sample in slot", DGRAY);
    }

    // Mini envelope graph + waveform preview.
    let gy = 74;
    let gh = 48;
    let gx1 = 6;
    let gw = 104;
    let gx2 = 114;
    for (gx, _) in [(gx1, 0), (gx2, 1)] {
        f.fill(gx, gy, gw, gh, SCOPE_BG);
        f.rect(gx, gy, gw, gh, PANEL_LINE_DIM);
    }
    // Envelope preview
    let max_tick = env_graph_ticks(ins);
    let draw_mini_env = |f: &mut Frame, env: &Envelope, color: u32| {
        if env.points.is_empty() {
            return;
        }
        let c = if env.enabled() { color } else { DGRAY };
        let mut prev: Option<(i32, i32)> = None;
        for &(tx, val) in &env.points {
            let (px, py) = env_point_px(max_tick, gx1, gy, gw, gh, tx as i32, val as i32);
            if let Some((ox, oy)) = prev {
                f.line(ox, oy, px, py, c);
            }
            f.fill(px - 1, py - 1, 3, 3, c);
            prev = Some((px, py));
        }
    };
    draw_mini_env(f, &ins.vol_env, LGREEN);
    // Pan env needs its own coordinate closure; redo inline.
    if !ins.pan_env.points.is_empty() {
        let c = if ins.pan_env.enabled() { YELLOW } else { DGRAY };
        let mut prev: Option<(i32, i32)> = None;
        for &(tx, val) in &ins.pan_env.points {
            let (px, py) = env_point_px(max_tick, gx1, gy, gw, gh, tx as i32, val as i32);
            if let Some((ox, oy)) = prev {
                f.line(ox, oy, px, py, c);
            }
            f.fill(px - 1, py - 1, 3, 3, c);
            prev = Some((px, py));
        }
    }
    // Waveform preview
    if let Some(s) = smp {
        if !s.data.is_empty() {
            draw_waveform_pcm(
                f,
                gx2 + 2,
                gy + 2,
                gw - 4,
                gh - 4,
                &s.data,
                None,
                None,
                LCYAN,
                false,
            );
        } else {
            f.text_center(gx2 + gw / 2, gy + gh / 2 - 4, "NO SAMPLE", DGRAY);
        }
    }

    // ---- Panel B: module + scope ---------------------------------------
    f.panel(224, DECK_Y, 208, DECK_H, "MODULE", YELLOW);
    let playing_song = eng.playing && matches!(eng.mode, PlayMode::Song | PlayMode::Jam);
    let disp_order = if playing_song {
        eng.song_pos
    } else {
        app.selected_order
            .min(module.orders.len().saturating_sub(1))
    };
    let disp_pat = if eng.playing {
        eng.pattern_index
    } else if app.screen == Screen::Pattern {
        app.current_pattern_index(module)
    } else {
        module.pattern_for_order(disp_order)
    };
    let disp_rows = module.pattern_at(disp_pat).map(|p| p.rows).unwrap_or(64);
    let disp_row = if eng.playing { eng.row } else { app.cursor_row };
    let speed = if eng.playing {
        eng.speed
    } else {
        module.speed as u32
    };
    let bpm = if eng.playing {
        eng.bpm
    } else {
        module.bpm as u32
    };
    let gvol = if eng.playing { eng.global_volume } else { 64 };
    let my = DECK_Y + 12;
    draw_parts_owned(
        f,
        228,
        my,
        &[
            ("ORD ".into(), DGRAY),
            (hex(disp_order as u32, 2), YELLOW),
            ("/".into(), DGRAY),
            (hex(module.orders.len() as u32, 2), LGRAY),
            ("  PAT ".into(), DGRAY),
            (hex(disp_pat as u32, 2), YELLOW),
        ],
    );
    draw_parts_owned(
        f,
        228,
        my + 11,
        &[
            ("ROW ".into(), DGRAY),
            (hex(disp_row as u32, 2), WHITE),
            ("/".into(), DGRAY),
            (hex(disp_rows as u32, 2), LGRAY),
            (" SPD ".into(), DGRAY),
            (hex(speed, 2), YELLOW),
            (" BPM ".into(), DGRAY),
            (format!("{:03}", bpm), YELLOW),
        ],
    );
    draw_parts_owned(
        f,
        228,
        my + 22,
        &[
            ("CH ".into(), DGRAY),
            (hex(module.channels as u32, 2), WHITE),
            (" GVOL ".into(), DGRAY),
            (hex(gvol as u32, 2), YELLOW),
            ("  ".into(), DGRAY),
            (
                if module.linear() {
                    "LINEAR".into()
                } else {
                    "AMIGA".into()
                },
                LCYAN,
            ),
        ],
    );
    let secs = if eng.playing {
        eng.elapsed_seconds
    } else {
        0.0
    };
    let mm = (secs / 60.0) as u32;
    let ss = (secs % 60.0) as u32;
    draw_parts_owned(
        f,
        228,
        my + 33,
        &[
            ("TIME ".into(), DGRAY),
            (format!("{:02}:{:02}", mm, ss), WHITE),
            ("  MFX ".into(), DGRAY),
            (
                if module.master_fx.enabled {
                    "ON".into()
                } else {
                    "OFF".into()
                },
                if module.master_fx.enabled {
                    0xFF8833
                } else {
                    DGRAY
                },
            ),
            (
                if app.live_record {
                    " REC".into()
                } else if app.edit_mode {
                    " EDIT".into()
                } else {
                    "".into()
                },
                if app.live_record { LRED } else { YELLOW },
            ),
        ],
    );
    spot(spots, 320, my + 31, 62, 12, Action::OpenMasterFx);
    // Master scope
    let sx = 228;
    let sy = 72;
    let sw = 200;
    let sh = 46;
    spot(spots, sx, sy, sw, sh, Action::DeckScopeToggle);
    if app.deck_spectrum {
        visualizer::draw_spectrum(f, &app.vis, sx + 1, sy + 1, sw - 2, sh - 2, false);
        f.rect(sx, sy, sw, sh, PANEL_LINE_DIM);
        f.text(sx + 3, sy + 2, "SPECTRUM", DGRAY);
    } else {
        f.fill(sx, sy, sw, sh, SCOPE_BG);
        f.rect(sx, sy, sw, sh, PANEL_LINE_DIM);
        f.hline(sx + 1, sy + sh / 2, sw - 2, 0x14243C);
        for k in 1..4 {
            f.vline(sx + k * sw / 4, sy + 1, sh - 2, 0x101A2C);
        }
        if eng.playing {
            let mut prev: Option<(i32, i32)> = None;
            for i in 0..sw - 2 {
                // Show the most recent sw-2 samples from the ring buffer.
                let back = (sw - 3 - i) as usize;
                let idx = (eng.scope_pos + SCOPE_LEN * 2 - back) % SCOPE_LEN;
                let v = eng.scope[idx].clamp(-1.0, 1.0);
                let py = sy + sh / 2 - (v * (sh as f32 / 2.0 - 2.0)) as i32;
                let px = sx + 1 + i;
                if let Some((ox, oy)) = prev {
                    f.line(ox, oy, px, py, LGREEN);
                }
                prev = Some((px, py));
            }
        } else {
            f.hline(sx + 1, sy + sh / 2, sw - 2, DGRAY);
        }
        f.text(sx + 3, sy + 2, "SCOPE", DGRAY);
    }

    // ---- Panel C: expanded deck ORDER lane matrix -----------------------
    let ox = DECK_ORDER_X;
    let ow = DECK_ORDER_W;
    f.panel(ox, DECK_Y, ow, DECK_H, "ORDER", YELLOW);
    let total = module.orders.len();
    let visible = DECK_ORDER_VISIBLE;
    let playing_order = if playing_song {
        Some(eng.song_pos)
    } else {
        None
    };
    let scroll = deck_order_scroll_offset(
        app.deck_order_scroll,
        app.selected_order,
        playing_order,
        app.follow_playback,
        total,
    );
    let row_x = DECK_ORDER_ROW_X;
    let row_w = DECK_ORDER_ROW_W;
    let total_ch = module.channels.max(1);
    let visible_ch = DECK_ORDER_VISIBLE_CHANNELS;
    let ch_scroll = app.deck_ch_scroll.min(total_ch.saturating_sub(visible_ch));
    let cell_pitch = DECK_ORDER_CELL_W + DECK_ORDER_CELL_GAP;
    // Channel header row aligned over the lane cells (so horizontal scrolling
    // visibly shows which channel columns are on screen).
    f.fill(
        DECK_ORDER_ROW_X,
        DECK_ORDER_HEADER_Y,
        DECK_ORDER_ROW_W,
        DECK_ORDER_ROW_H,
        0x0A1424,
    );
    for vis_ch in 0..visible_ch {
        let ch = ch_scroll + vis_ch;
        if ch >= total_ch {
            break;
        }
        let cx = DECK_ORDER_CELL_X + vis_ch as i32 * cell_pitch;
        let label = format!("CH{:02}", ch + 1);
        f.text_lim(cx, DECK_ORDER_HEADER_Y, &label, LBLUE, 4);
    }
    for i in 0..visible {
        let oi = scroll + i;
        if oi >= total {
            break;
        }
        let ry = DECK_ORDER_Y + i as i32 * DECK_ORDER_ROW_H;
        let sel = oi == app.selected_order;
        let play = playing_order == Some(oi);
        let bg = if play {
            PLAY_BG
        } else if sel {
            CURSOR_BG
        } else if i % 2 == 0 {
            0x0A1628
        } else {
            0x07101E
        };
        f.fill(row_x, ry, row_w, DECK_ORDER_ROW_H, bg);
        if play {
            f.fill(row_x, ry, 2, DECK_ORDER_ROW_H, LRED);
        } else if sel {
            f.fill(row_x, ry, 2, DECK_ORDER_ROW_H, YELLOW);
        }
        f.text(
            row_x + 6,
            ry,
            &format!("{:02X}", oi),
            if play || sel { YELLOW } else { LGRAY },
        );
        let pat = module.orders[oi];
        let primary_col = pattern_color(pat as usize);
        for vis_ch in 0..visible_ch {
            let ch = ch_scroll + vis_ch;
            if ch >= total_ch {
                break;
            }
            let cx = DECK_ORDER_CELL_X + vis_ch as i32 * cell_pitch;
            let lane = module.lane_ref(oi, ch);
            let (label, fg, tint, strength) = match lane {
                LaneRef::Primary => (format!("P{:02X}", pat), primary_col, primary_col, 0.22),
                LaneRef::Pattern(p) => {
                    let pc = pattern_color(p as usize);
                    (format!("*P{:02X}", p), pc, pc, 0.32)
                }
                LaneRef::Off => ("OFF".to_string(), LRED, LRED, 0.18),
            };
            f.fill(
                cx,
                ry,
                DECK_ORDER_CELL_W,
                DECK_ORDER_ROW_H,
                mix_rgb(bg, tint, strength),
            );
            let text_w = label.chars().count() as i32 * 8;
            let tx = cx + (DECK_ORDER_CELL_W - text_w) / 2;
            f.text(tx, ry, &label, fg);
        }
        spot(
            spots,
            row_x,
            ry,
            DECK_ORDER_GUTTER_W,
            DECK_ORDER_ROW_H,
            Action::OrderSelect(oi),
        );
    }
    f.scrollbar_v(
        DECK_ORDER_SCROLL_X,
        DECK_ORDER_SCROLL_Y,
        DECK_ORDER_SCROLL_W,
        DECK_ORDER_SCROLL_H,
        total,
        visible,
        scroll,
    );
    if total_ch > visible_ch {
        f.scrollbar_h(
            DECK_ORDER_HSCROLL_X,
            DECK_ORDER_HSCROLL_Y,
            DECK_ORDER_HSCROLL_W,
            DECK_ORDER_HSCROLL_H,
            total_ch,
            visible_ch,
            ch_scroll,
        );
    }
    // Compact quick controls in the free strip under the order rows.
    let ctrl_y = DECK_ORDER_CTRL_Y;
    let ctrl_h = DECK_ORDER_CTRL_H;
    let mut bx = ox + 2;
    for (w, label, action) in [
        (16, "+", Action::OrderAdd),
        (16, "-", Action::OrderRemove),
        (16, "N", Action::NewPattern),
        (20, "P-", Action::OrderPatternDec),
        (20, "P+", Action::OrderPatternInc),
    ] {
        f.button(bx, ctrl_y, w, ctrl_h, label, LGRAY, 0x000066, false);
        spot(spots, bx, ctrl_y, w, ctrl_h, action);
        bx += w + 3;
    }
    let edit_hint = "click = edit";
    let ehx = ox + ow - 4 - edit_hint.chars().count() as i32 * 8;
    if ehx > bx + 4 {
        f.text(ehx, ctrl_y + 1, edit_hint, 0x4C6C8C);
    }
}

pub(super) fn draw_tabs(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    f.fill(0, TABS_Y, MAIN_W, TABS_H, 0x000010);
    f.hline(0, TABS_Y + TABS_H - 1, MAIN_W, PANEL_LINE_DIM);
    let tabs: [(Screen, &str); 7] = [
        (Screen::Pattern, "F2 PATTERN"),
        (Screen::Instrument, "F3 INST"),
        (Screen::Grid, "F4 GRID"),
        (Screen::Orders, "F12 SONG"),
        (Screen::Arranger, "ARRANGER"),
        (Screen::Jam, "JAM"),
        (Screen::Visualizer, "VIS"),
    ];
    let mut x = 2;
    for (scr, label) in tabs {
        let w = label.chars().count() as i32 * 8 + 2;
        let y = TABS_Y + 1;
        let h = TABS_H - 2;
        let active =
            app.screen == scr || (scr == Screen::Instrument && app.screen == Screen::Sample);
        f.fill(x, y, w, h, if active { CURSOR_BG } else { 0x000028 });
        let hi = if active { WHITE } else { LBLUE };
        let lo = if active { LBLUE } else { BLUE };
        f.hline(x, y, w, hi);
        f.vline(x, y, h, hi);
        f.hline(x, y + h - 1, w, lo);
        f.vline(x + w - 1, y, h, lo);
        f.text(
            x + 1,
            TABS_Y + 4,
            label,
            if active { YELLOW } else { LGRAY },
        );
        spot(spots, x, y, w, h, Action::Tab(scr));
        x += w + 1;
        if scr == Screen::Visualizer {
            let ai_open = matches!(app.dialog, Some(Dialog::AiAssist));
            let ax = x + 3;
            let ay = TABS_Y + 1;
            let aw = 30;
            let ah = TABS_H - 2;
            f.button(
                ax,
                ay,
                aw,
                ah,
                "AI",
                LCYAN,
                if ai_open { 0x0A3048 } else { 0x001828 },
                ai_open,
            );
            spot(spots, ax, ay, aw, ah, Action::OpenAiAssist);
        }
        if scr == Screen::Pattern {
            if app.screen == Screen::Pattern {
                let pat_idx = app.current_pattern_index(&eng.module);
                let detached = app.pattern_edit.is_some();
                let label = if detached {
                    format!("PAT {:02X}*", pat_idx)
                } else {
                    format!("PAT {:02X} v", pat_idx)
                };
                f.button(
                    PATTERN_MENU_BTN_X,
                    PATTERN_MENU_BTN_Y,
                    PATTERN_MENU_BTN_W,
                    PATTERN_MENU_BTN_H,
                    &label,
                    if app.pattern_menu_open {
                        YELLOW
                    } else if detached {
                        0xFFAA44
                    } else {
                        LGRAY
                    },
                    if detached { 0x442200 } else { 0x000066 },
                    app.pattern_menu_open || detached,
                );
                spot(
                    spots,
                    PATTERN_MENU_BTN_X,
                    PATTERN_MENU_BTN_Y,
                    PATTERN_MENU_BTN_W,
                    PATTERN_MENU_BTN_H,
                    Action::PatternMenu,
                );
            }
            // Keep the remaining tabs in a fixed position whether or not the
            // Pattern screen's PAT selector is drawn.
            x = PATTERN_MENU_BTN_X + PATTERN_MENU_BTN_W + 2;
        }
    }
    let module = &eng.module;
    let info = match app.screen {
        Screen::Pattern => {
            let pat_idx = app.current_pattern_index(module);
            let rows = module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64);
            format!(
                "P{:02X} R{:02X} C{} O{} {}",
                pat_idx,
                app.cursor_row.min(rows.saturating_sub(1)),
                app.cursor_channel + 1,
                app.octave,
                if app.edit_mode { "EDIT" } else { "JAZZ" }
            )
        }
        Screen::Instrument => {
            let n = module
                .instruments
                .get((app.selected_instrument - 1) as usize)
                .map(|i| i.samples.len())
                .unwrap_or(0);
            format!(
                "INS {:02X} S{}/{} {}",
                app.selected_instrument,
                if n == 0 { 0 } else { app.selected_sample + 1 },
                n,
                match app.env_edit {
                    EnvKind::Vol => "VOL",
                    EnvKind::Pan => "PAN",
                }
            )
        }
        Screen::Sample => {
            let s = module
                .instruments
                .get((app.selected_instrument - 1) as usize)
                .and_then(|i| i.samples.get(app.selected_sample));
            let n = module
                .instruments
                .get((app.selected_instrument - 1) as usize)
                .map(|i| i.samples.len())
                .unwrap_or(0);
            match s {
                Some(s) => format!(
                    "I{:02X} S{}/{} {}FR",
                    app.selected_instrument,
                    app.selected_sample + 1,
                    n,
                    s.frames()
                ),
                None => format!("I{:02X} S0/{}", app.selected_instrument, n),
            }
        }
        Screen::Orders => format!(
            "SNG {:02X} ORD {:02X} PAT",
            module.orders.len(),
            module.patterns.len()
        ),
        Screen::Arranger => format!(
            "SLOT {:02X}/{:02X} OVR {:02X}",
            app.selected_order
                .min(module.orders.len().saturating_sub(1)),
            module.orders.len(),
            module.arranger_override_count()
        ),
        Screen::Jam => {
            let total = module.orders.len().max(1);
            let pages = app.jam_page_count(total);
            format!(
                "JAM PG {}/{} CLIPS {}",
                app.jam_page.min(pages - 1) + 1,
                pages,
                total
            )
        }
        Screen::Grid => {
            if app.grid_setup_visible(module) {
                "GRD SETUP".to_string()
            } else {
                let grid = &module.grids[app.grid_index.min(module.grids.len() - 1)];
                let pat_idx = app.current_pattern_index(module);
                let rows = module
                    .pattern_at(pat_idx)
                    .map(|p| p.rows)
                    .unwrap_or(DEFAULT_ROWS);
                let pages = crate::grid::page_count(rows);
                format!(
                    "GRD {}/{} {:02}C PG{}/{}",
                    app.grid_index.min(module.grids.len() - 1) + 1,
                    module.grids.len(),
                    grid.columns.len(),
                    app.grid_page.min(pages - 1) + 1,
                    pages
                )
            }
        }
        Screen::Help => format!("LoomTrak {}", env!("CARGO_PKG_VERSION")),
        Screen::Visualizer => format!("VIS COR {:+.2}", app.vis.correlation),
        Screen::Tutorial => {
            let total = tutorial::step_count();
            format!(
                "GUIDE {:02}/{:02}",
                app.tutorial_step.min(total.saturating_sub(1)) + 1,
                total
            )
        }
    };
    let info = take_chars(&info, 18);
    let ix = MAIN_W - 4 - info.chars().count() as i32 * 8;
    f.text(ix, TABS_Y + 4, &info, LGRAY);
}

pub(super) fn draw_status(f: &mut Frame, app: &App, eng: &Engine) {
    f.fill(0, STATUS_Y, SCREEN_W as i32, STATUS_H, 0x000044);
    f.hline(0, STATUS_Y, SCREEN_W as i32, PANEL_LINE);
    let default_hint = match app.screen {
        Screen::Pattern => "Space Play  Ctrl+Space Edit  Ctrl+1-9 Step  Ctrl+R Rec",
        Screen::Instrument => "Click layer=preview  2x click=edit  New=choose type  F4=GRID",
        Screen::Sample => {
            "Space/PLAY previews. Drag wave=select; top lane=loop. F3/Back returns to layers."
        }
        Screen::Orders => "Up/Dn order  L/R pattern  Ins/Del add/rm  dbl-click play",
        Screen::Arranger => "Enter pick  Del prim  O off  Ins +slot  U new pat  Ctrl+Del -slot",
        Screen::Jam => "Space play/stop  Enter launch  Click=queue  Shift+click=now",
        Screen::Grid => "Space play  Enter paint  F6 pat  I pick  Ins +col  Del -last  Pg page",
        Screen::Help => "F2/F3 editors  F12 Orders  F9 Open  F10 Save  F11 Export",
        Screen::Tutorial => "Left/Right lessons  Enter next  Esc exit  Ctrl+T tour",
        Screen::Visualizer => "Click scope=mute  Deck SCOPE=spectrum  Ctrl+K VIS",
    };
    let (msg, msg_col) = if let Some(m) = app.status_message() {
        (take_chars(m, 58), YELLOW)
    } else if let Some(h) = app.hover_hint.as_deref() {
        (take_chars(h, 58), LCYAN)
    } else {
        (default_hint.to_string(), LGRAY)
    };
    f.text(6, STATUS_Y + 4, &msg, msg_col);

    let right = match app.screen {
        Screen::Pattern => {
            let scope = match app.copy_scope {
                CopyScope::All => String::new(),
                s => format!(" CP:{}", s.label()),
            };
            format!(
                "OCT{} CH{:02} INS{:02X} STEP{} {}{}{}",
                app.octave,
                app.cursor_channel + 1,
                app.selected_instrument,
                app.edit_step,
                if app.edit_mode { "EDIT" } else { "JAZZ" },
                if app.live_record { " REC" } else { "" },
                scope
            )
        }
        Screen::Instrument | Screen::Sample => {
            let n = eng
                .module
                .instruments
                .get((app.selected_instrument - 1) as usize)
                .map(|i| i.samples.len())
                .unwrap_or(0);
            format!(
                "INS{:02X} SMP{}/{}",
                app.selected_instrument,
                if n == 0 { 0 } else { app.selected_sample + 1 },
                n
            )
        }
        Screen::Orders => format!(
            "ORD {:02X}/{:02X}",
            app.selected_order,
            eng.module.orders.len()
        ),
        Screen::Arranger => format!(
            "SLOT {:02X}/{:02X} CH{:02X}",
            app.selected_order
                .min(eng.module.orders.len().saturating_sub(1)),
            eng.module.orders.len(),
            app.cursor_channel + 1
        ),
        Screen::Jam => {
            let total = eng.module.orders.len().max(1);
            let pages = app.jam_page_count(total);
            format!(
                "JAM {:02X}/{:02X} PG {}/{}",
                app.selected_order.min(total - 1),
                total,
                app.jam_page.min(pages - 1) + 1,
                pages
            )
        }
        Screen::Grid => {
            if app.grid_setup_visible(&eng.module) {
                "GRD setup".to_string()
            } else {
                let grid = &eng.module.grids[app.grid_index.min(eng.module.grids.len() - 1)];
                let pat_idx = app.current_pattern_index(&eng.module);
                let rows = eng
                    .module
                    .pattern_at(pat_idx)
                    .map(|p| p.rows)
                    .unwrap_or(DEFAULT_ROWS);
                let pages = crate::grid::page_count(rows);
                let page = app.grid_page.min(pages.saturating_sub(1));
                let row =
                    (page * crate::grid::GRID_STEPS + app.grid_row).min(rows.saturating_sub(1));
                format!(
                    "GRD {}/{} C{:02} R{:02X}",
                    app.grid_index.min(eng.module.grids.len() - 1) + 1,
                    eng.module.grids.len(),
                    app.grid_col.min(grid.columns.len().saturating_sub(1)) + 1,
                    row
                )
            }
        }
        Screen::Help => "Ctrl+T guided tour".to_string(),
        Screen::Visualizer => format!("VIS COR {:+.2}", app.vis.correlation),
        Screen::Tutorial => {
            let total = tutorial::step_count();
            format!(
                "TOUR {:02}/{:02}",
                app.tutorial_step.min(total.saturating_sub(1)) + 1,
                total
            )
        }
    };
    let right = take_chars(&right, 48);
    let rx = SCREEN_W as i32 - 6 - right.chars().count() as i32 * 8;
    f.text(rx, STATUS_Y + 4, &right, LCYAN);
}

#[cfg(test)]
mod title_marquee_tests {
    use super::title_scroll_offset;

    #[test]
    fn marquee_holds_then_scrolls_full_title() {
        // Titles that fit stay still at any elapsed time.
        assert_eq!(title_scroll_offset(160, 200, 0.0), 0);
        assert_eq!(title_scroll_offset(200, 200, 50.0), 0);
        // Longer titles hold on the start, then scroll smoothly.
        let w = 240; // 30 chars: wider than the 200 px title area
        assert_eq!(title_scroll_offset(w, 200, 0.0), 0);
        assert_eq!(title_scroll_offset(w, 200, 1.0), 0);
        let off = title_scroll_offset(w, 200, 2.4); // 1 s into the scroll
        assert!((20..=24).contains(&off), "offset {off}");
        // The whole title eventually passes the left edge, then loops back.
        let scroll_secs = (w as f32 + 24.0) / 22.0;
        let end = title_scroll_offset(w, 200, 1.4 + scroll_secs - 0.01);
        assert!(end >= w, "title scrolls fully past the left edge: {end}");
        assert_eq!(title_scroll_offset(w, 200, 1.4 + scroll_secs), 0);
    }
}
