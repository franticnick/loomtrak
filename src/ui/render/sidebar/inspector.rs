//! Sidebar adaptive inspector and undo/redo footer.

use super::*;

pub(crate) fn draw_sidebar_inspector(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    spots: &mut Vec<Hotspot>,
    ox: i32,
    ow: i32,
) {
    let module = &eng.module;
    let iy = SIDEBAR_INSPECTOR_Y;
    let ih = SIDEBAR_INSPECTOR_H;
    f.panel(ox, iy, ow, ih, "INSPECTOR", YELLOW);
    let ix = SIDEBAR_X + 8;
    let state_line = if eng.row_preview_active() {
        "PREVIEW"
    } else if eng.transport_playing() {
        if eng.paused {
            match eng.mode {
                PlayMode::Song => "PAUSED SONG",
                PlayMode::Pattern => "PAUSED PTN",
                PlayMode::Jam => "PAUSED JAM",
            }
        } else {
            match eng.mode {
                PlayMode::Song => "PLAY SONG",
                PlayMode::Pattern => "PLAY PTN",
                PlayMode::Jam => "PLAY JAM",
            }
        }
    } else {
        "STOPPED"
    };
    let engine_line = format!(
        "{}  {}",
        if module.linear() {
            "XM-LINEAR"
        } else {
            "PT-AMIGA"
        },
        state_line
    );
    f.text_lim(ix, iy + 14, &engine_line, LGRAY, 38);

    let mut info: Vec<String> = Vec::new();
    let tips: &[&str] = match app.screen {
        Screen::Pattern => {
            let pat_idx = app.current_pattern_index(module);
            let pat = module.pattern_at(pat_idx);
            let rows = pat.map(|p| p.rows).unwrap_or(64);
            let row = app.cursor_row.min(rows.saturating_sub(1));
            let ch = app.cursor_channel.min(module.channels.saturating_sub(1));
            let cell = pat
                .map(|p| p.get(row, ch, module.channels))
                .unwrap_or_default();
            let mut ctext = String::new();
            ctext.extend(note_label(cell.note));
            ctext.extend(cell.instrument_label());
            ctext.extend(cell.volume_label());
            ctext.extend(cell.effect_label());
            let sel_order = app
                .selected_order
                .min(module.orders.len().saturating_sub(1));
            info.push(format!(
                "ORD {:02X}  PAT {:02X}  ROW {:02X}  CH {:02X}",
                sel_order,
                pat_idx,
                row,
                ch + 1
            ));
            info.push(format!(
                "CELL {}  OCT {}  {}",
                ctext,
                app.octave,
                if app.edit_mode { "EDIT" } else { "JAZZ" }
            ));
            let sel_txt = match app.pattern_sel {
                Some(sel) => {
                    let (r0, r1, c0, c1) = sel.bounds();
                    format!("{}x{}", r1 - r0 + 1, c1 - c0 + 1)
                }
                None => "--".into(),
            };
            let clip_txt = match &app.pattern_clip {
                Some(clip) if clip.scope != CopyScope::All => {
                    format!("{}x{} {}", clip.rows, clip.cols, clip.scope.label())
                }
                Some(clip) => format!("{}x{}", clip.rows, clip.cols),
                None => "--".into(),
            };
            info.push(format!(
                "SEL {}  CLIP {}  UNDO {}",
                sel_txt,
                clip_txt,
                app.undo.len()
            ));
            info.push(format!(
                "FOLLOW {}  PAT {}  CP {}",
                if app.follow_playback { "ON" } else { "OFF" },
                rows,
                app.copy_scope.label()
            ));
            &[
                "Shift+Arrows select block",
                "Ctrl+C/X/V block  +Shift track",
                "Ctrl+Shift+F scope Ctrl+E interp",
                "Ctrl+P Tools  Enter FX Assist",
                "Ctrl+H chord  Ctrl+W wrap",
            ]
        }
        Screen::Instrument => {
            let ins_num = app.current_instrument_number();
            let ins = module.instruments.get((ins_num - 1) as usize);
            let n = ins.map(|i| i.samples.len()).unwrap_or(0);
            info.push(format!(
                "INS {:02X}  SAMPLES {}/16  ENV {}",
                ins_num,
                n,
                match app.env_edit {
                    EnvKind::Vol => "VOL",
                    EnvKind::Pan => "PAN",
                }
            ));
            if let Some(i) = ins {
                let env = app.active_env(i);
                info.push(format!(
                    "ENV PTS {}/12  FLAGS {:X}",
                    env.points.len(),
                    env.flags
                ));
                if let Some(s) = i.samples.get(app.selected_sample) {
                    info.push(format!(
                        "SMP {:02X}  {} fr  {} bit  VOL {}",
                        app.selected_sample,
                        s.frames(),
                        s.bits,
                        s.volume
                    ));
                    info.push(format!(
                        "LOOP {:?}  START {}  LEN {}",
                        s.loop_type, s.loop_start, s.loop_length
                    ));
                } else {
                    info.push("No sample selected".into());
                }
            }
            &[
                "Piano keys Z-M / Q-U preview",
                "Click graph: add/drag points",
                "Drag sample map cells",
                "Shift+V/P/E/S/L envelope keys",
                "Ctrl+I or drop audio files",
            ]
        }
        Screen::Sample => {
            let ins_num = app.current_instrument_number();
            let ins = module.instruments.get((ins_num - 1) as usize);
            let n = ins.map(|i| i.samples.len()).unwrap_or(0);
            info.push(format!(
                "INS {:02X}  SMP {}/{}",
                ins_num,
                if n == 0 { 0 } else { app.selected_sample + 1 },
                n
            ));
            if let Some(s) = ins.and_then(|i| i.samples.get(app.selected_sample)) {
                let end = s.loop_start.saturating_add(s.loop_length);
                info.push(format!(
                    "LEN {} fr  {} bit{}",
                    s.frames(),
                    s.bits,
                    if s.is_stereo() { "  STEREO" } else { "" }
                ));
                info.push(format!("LOOP {:?}  {}..{}", s.loop_type, s.loop_start, end));
                match app.wave_sel {
                    Some((a, b)) if b > a => info.push(format!("SEL {}..{} ({} fr)", a, b, b - a)),
                    _ => info.push("SEL none (drag waveform)".into()),
                }
            } else {
                info.push("No sample selected".into());
            }
            &[
                "Piano keys preview sample",
                "Drag waveform to select",
                "Drag top lane to set loop",
                "LoopSel uses selection",
                "Delete clears selection",
            ]
        }
        Screen::Orders => {
            info.push(format!(
                "SPEED {}  BPM {}  GVOL {}",
                module.speed, module.bpm, eng.global_volume
            ));
            info.push(format!(
                "CH {}  PAT {}  ORD {}",
                module.channels,
                module.patterns.len(),
                module.orders.len()
            ));
            let cur_order = app
                .selected_order
                .min(module.orders.len().saturating_sub(1));
            let cur_pat = module.orders.get(cur_order).copied().unwrap_or(0) as usize;
            info.push(format!(
                "SELECTED ORD {:02X} -> P{:02X}",
                cur_order, cur_pat
            ));
            info.push(format!(
                "RESTART ORD {:02X}  {}",
                module.restart_pos,
                if module.linear() { "XM" } else { "PT" }
            ));
            &[
                "Dbl-click pattern opens F2",
                "ARRANGER edits slots/lanes",
                "Ctrl+M exports ProTracker MOD",
                "F5/F6/F7 playback",
            ]
        }
        Screen::Arranger => {
            let total = module.orders.len().max(1);
            let slot = app.selected_order.min(total - 1);
            let ch = app.cursor_channel.min(module.channels.saturating_sub(1));
            let primary = module.pattern_for_order(slot);
            let lane = module.lane_ref(slot, ch);
            let lane_txt = match lane {
                LaneRef::Primary => format!("Primary P{:02X}", primary),
                LaneRef::Off => "OFF".to_string(),
                LaneRef::Pattern(p) => format!("Pattern P{:02X}", p),
            };
            info.push(format!(
                "SLOT {:02X}/{:02X}  PRIMARY P{:02X}",
                slot, total, primary
            ));
            info.push(format!("LANE CH{:02X} -> {}", ch + 1, lane_txt));
            let clip_txt = match &app.arranger_clip {
                Some(clip) => {
                    let ovr = clip
                        .lanes
                        .iter()
                        .filter(|l| !matches!(l, LaneRef::Primary))
                        .count();
                    format!("P{:02X}({}o)", clip.primary, ovr)
                }
                None => "--".to_string(),
            };
            info.push(format!(
                "OVR {}  CH {}  CLIP {}",
                module.arranger_override_count(),
                module.channels,
                clip_txt
            ));
            info.push(format!(
                "STORE: {}",
                if module
                    .path
                    .as_ref()
                    .and_then(|p| p.extension())
                    .map(|e| e.eq_ignore_ascii_case("loomtrak"))
                    .unwrap_or(false)
                {
                    "LOOMTRAK PROJECT"
                } else {
                    "XM/MOD (flatten save)"
                }
            ));
            &[
                "Dbl-click/RClick SLOT menu",
                "Ctrl+C/X/V slot  +Shift ins",
                "Ins dup  Ctrl+Del -slot",
                "Ctrl+Up/Dn move  U to pat",
                "Ctrl+Shift+S save project",
            ]
        }
        Screen::Jam => {
            let total = module.orders.len().max(1);
            let pages = app.jam_page_count(total);
            let page = app.jam_page.min(pages - 1);
            let scale_name = module.scale_name();
            let root_name = JAM_ROOT_NAMES[module.scale_root_pc() as usize];
            info.push(format!(
                "SCALE {} {}  LOCK {}",
                root_name,
                scale_name,
                if module.scale_lock { "ON" } else { "OFF" }
            ));
            info.push(format!(
                "PAGE {}/{}  CLIPS {}  NEXT {}",
                page + 1,
                pages,
                total,
                match eng.queued_jam_order {
                    Some(o) if eng.playing && eng.mode == PlayMode::Jam => format!("{:02X}", o),
                    _ => "--".to_string(),
                }
            ));
            info.push(format!(
                "SELECTED CLIP {:02X}  {:>4}",
                app.selected_order.min(total.saturating_sub(1)),
                if eng.playing && eng.mode == PlayMode::Jam {
                    format!("POS {:02X}", eng.song_pos)
                } else {
                    "IDLE".into()
                }
            ));
            info.push(format!(
                "PREVIEW {}",
                match app.jam_last_note {
                    Some(n) if n > 0 && n < NOTE_OFF => note_to_string(n),
                    _ => "---".to_string(),
                }
            ));
            &[
                "Click=queue Shift+click=launch",
                "Enter launches selected clip",
                "Piano keys preview in scale",
                "Left/Right change clip page",
            ]
        }
        Screen::Grid => {
            if app.grid_setup_visible(module) {
                info.push(format!(
                    "GRID setup  {} instrument{}",
                    module.grids.len(),
                    if module.grids.len() == 1 { "" } else { "s" }
                ));
            } else {
                let grid_idx = app.grid_index.min(module.grids.len() - 1);
                let grid = &module.grids[grid_idx];
                let pat_idx = app.current_pattern_index(module);
                let rows = module
                    .pattern_at(pat_idx)
                    .map(|p| p.rows)
                    .unwrap_or(DEFAULT_ROWS);
                let pages = crate::grid::page_count(rows);
                let page = app.grid_page.min(pages.saturating_sub(1));
                let row =
                    (page * crate::grid::GRID_STEPS + app.grid_row).min(rows.saturating_sub(1));
                info.push(format!(
                    "GRID {}/{} {}  COLS {:02}",
                    grid_idx + 1,
                    module.grids.len(),
                    take_chars(&grid.name, 12),
                    grid.columns.len()
                ));
                info.push(format!(
                    "CH{:02}-CH{:02}  ROW {:02X}",
                    grid.base_channel + 1,
                    grid.end_channel(),
                    row
                ));
            }
            &[
                "F5=grid page F6=full pattern",
                "NOTE=note+scale FX=effects",
                "Right-click=palette popup",
                "Click/drag cells to paint",
                "F1 opens contextual help",
            ]
        }
        Screen::Help => {
            info.push(format!("LoomTrak {}", env!("CARGO_PKG_VERSION")));
            info.push("Dual-engine retro tracker".into());
            info.push(format!("UI logical canvas {}x{}", SCREEN_W, SCREEN_H));
            info.push("Default window 1920x1080".into());
            &[
                "F2-f3 editor screens",
                "F9 open  F10 save XM",
                "F11 WAV  Ctrl+M MOD",
                "Window is resizable (16:9)",
            ]
        }
        Screen::Tutorial => {
            let total = tutorial::step_count();
            let step = app.tutorial_step.min(total.saturating_sub(1));
            let item = &tutorial::STEPS[step];
            info.push(format!("LESSON {:02}/{:02}", step + 1, total));
            info.push(format!("TOPIC {}", take_chars(item.title, 28)));
            if let Some(target) = item.target {
                info.push(format!("OPEN {}", target.title()));
            }
            info.push("Ctrl+T reopens at this step".into());
            &[
                "Left/Right change lesson",
                "Enter next  Esc exit",
                "Open button jumps to editor",
                "Ctrl+T returns to tour",
                "F1 opens contextual help",
            ]
        }
        Screen::Visualizer => {
            info.push(format!("STEREO COR {:+.2}", app.vis.correlation));
            info.push(format!("SPECTRUM {} BANDS", visualizer::SPECTRUM_BARS));
            &[
                "Click a scope to mute it",
                "Ctrl+K opens this screen",
                "Deck SCOPE click: spectrum",
                "F1 opens contextual help",
            ]
        }
    };
    let screen_name = match app.screen {
        Screen::Pattern => "PATTERN",
        Screen::Instrument => "INSTRUMENT",
        Screen::Sample => "SAMPLE",
        Screen::Orders => "SONG",
        Screen::Arranger => "ARRANGER",
        Screen::Grid => "GRID",
        Screen::Jam => "LIVE JAM",
        Screen::Help => "HELP",
        Screen::Tutorial => "TUTORIAL",
        Screen::Visualizer => "VISUALIZER",
    };
    info.insert(0, format!("SCREEN {}", screen_name));
    let text_chars = ((ow - 14) / 8).max(16) as usize;
    for (i, line) in info.iter().take(5).enumerate() {
        f.text_lim(ix, iy + 24 + i as i32 * 10, line, LCYAN, text_chars);
    }
    f.hline(ix, iy + 74, ow - 12, PANEL_LINE_DIM);
    for (i, line) in tips.iter().take(5).enumerate() {
        f.text_lim(ix, iy + 77 + i as i32 * 10, line, 0x446688, text_chars);
    }
    // Global Undo/Redo buttons always available at the bottom of the Inspector.
    let uy = iy + ih - 14;
    let undo_label = format!("UNDO {}  Ctrl+Z", app.undo.len());
    let redo_label = format!("REDO {}  Ctrl+Y", app.redo.len());
    let bw = (ow - 16 - 4) / 2;
    let bx1 = SIDEBAR_X + 8;
    let bx2 = bx1 + bw + 4;
    f.button(
        bx1,
        uy,
        bw,
        12,
        &undo_label,
        if app.can_undo() { LGRAY } else { DGRAY },
        0x000044,
        false,
    );
    spot(spots, bx1, uy, bw, 12, Action::Undo);
    f.button(
        bx2,
        uy,
        bw,
        12,
        &redo_label,
        if app.can_redo() { LGRAY } else { DGRAY },
        0x000044,
        false,
    );
    spot(spots, bx2, uy, bw, 12, Action::Redo);
}
