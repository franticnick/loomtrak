//! Transport, song/pattern playback, follow, jam and visualizer.

use super::*;

#[test]
fn space_plays_like_f5_and_ctrl_space_toggles_edit_mode() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;
    assert!(!app.edit_mode);

    // Plain Space starts playback without enabling EDIT; while playing it
    // pauses in place and the next press resumes from the same position.
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
    }
    assert!(!app.edit_mode, "Space must not toggle edit mode");
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.paused, "second Space pauses playback");
    }
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(
            eng.playing && !eng.paused,
            "third Space resumes from the same position"
        );
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
    }
    app.execute_action(Action::Stop);

    // Ctrl+Space toggles EDIT on and off.
    app.handle_keys(&[Key::Space], false, true);
    assert!(app.edit_mode);
    app.handle_keys(&[Key::Space], false, true);
    assert!(!app.edit_mode);

    // Space follows F5's selection-loop path when Loop? is armed.
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 1,
        ch: 0,
    });
    app.pattern_sel_loop = true;
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.preview_channels, Some((0, 1)));
        assert_eq!(eng.loop_rows, Some((0, 2)));
    }
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.paused, "Space pauses the selection loop");
    }
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(
            eng.playing && !eng.paused,
            "next Space resumes the selection loop"
        );
    }
    app.execute_action(Action::Stop);

    // F5 remains an alias for the same transport action.
    app.execute_action(Action::PlaySong);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
    }
    app.execute_action(Action::Stop);
}

#[test]
fn shift_space_restarts_pattern_selection_loop_and_grid_from_start() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;

    // Start the song, move away from the start and pause mid-song.
    app.handle_keys(&[Key::Space], false, false);
    {
        let mut eng = app.lock();
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        eng.row = 12;
        eng.paused = true;
    }
    // Shift+Space restarts the *current pattern* from row 0 (Pattern mode,
    // not paused, not EDIT).
    app.handle_keys(&[Key::Space], true, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.row, 0);
        assert_eq!(eng.pattern_index, app.current_pattern_index(&eng.module));
    }
    assert!(!app.edit_mode, "Shift+Space must not toggle EDIT");
    // Restarting while already playing mid-pattern also returns to row 0.
    app.lock().row = 7;
    app.handle_keys(&[Key::Space], true, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.row, 0);
    }
    app.execute_action(Action::Stop);

    // With Loop? armed, Shift+Space restarts the selection loop at its first row.
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 4,
        anchor_ch: 1,
        row: 6,
        ch: 2,
    });
    app.pattern_sel_loop = true;
    app.handle_keys(&[Key::Space], true, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.row, 4);
        assert_eq!(eng.preview_channels, Some((1, 3)));
        assert_eq!(eng.loop_rows, Some((4, 7)));
    }
    app.lock().row = 6;
    app.handle_keys(&[Key::Space], true, false);
    assert_eq!(app.lock().row, 4);
    app.execute_action(Action::Stop);
    app.pattern_sel = None;
    app.pattern_sel_loop = false;

    // On GRID, Shift+Space restarts the current page preview from step 0.
    app.execute_action(Action::Tab(Screen::Grid));
    app.create_grid_from_kit(0);
    app.grid_page = 0;
    app.handle_keys(&[Key::Space], true, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert!(eng.preview_grid_only);
        assert_eq!(eng.row, 0);
    }
    {
        let mut eng = app.lock();
        eng.row = 5;
        eng.paused = true;
    }
    app.handle_keys(&[Key::Space], true, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert!(eng.preview_grid_only);
        assert_eq!(eng.row, 0);
    }
    app.execute_action(Action::Stop);
}

#[test]
fn transport_hotspots_and_tabs() {
    let mut app = make_app(build_demo_song());
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let tab_x = |scr: Screen| {
        spots
            .iter()
            .find(|h| h.action == Action::Tab(scr))
            .map(|h| h.x)
            .expect("tab hotspot")
    };
    // F4 SAMPLE is now a child view inside F3 Instrument (no top-level tab).
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::Tab(Screen::Sample)));
    assert!(tab_x(Screen::Instrument) < tab_x(Screen::Grid));
    assert!(tab_x(Screen::Grid) < tab_x(Screen::Orders));
    // Click the instrument tab via rendered hotspots.
    assert!(click_spot(&mut app, Action::Tab(Screen::Instrument)));
    assert_eq!(app.screen, Screen::Instrument);
    // Click top bar PLAY.
    assert!(click_spot(&mut app, Action::PlaySong));
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
    }
    // Click top bar STOP.
    assert!(click_spot(&mut app, Action::Stop));
    {
        let eng = app.lock();
        assert!(!eng.playing);
    }
    // Channel mute via clicking the sidebar mixer M button.
    assert!(click_spot(&mut app, Action::MixerMute(2)));
    assert!(app.lock().mute[2]);
    assert!(click_spot(&mut app, Action::MixerMute(2)));
    assert!(!app.lock().mute[2]);
    // Play pattern mode.
    assert!(click_spot(&mut app, Action::PlayPattern));
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
    }
    app.execute_action(Action::Stop);
}

#[test]
fn jam_screen_clip_launcher_queue_launch_and_scale_lock() {
    let mut app = make_app(build_demo_song());
    // Ctrl+J opens the Jam screen.
    app.handle_keys(&[Key::J], false, true);
    assert_eq!(app.screen, Screen::Jam);
    // Click clip 1 while stopped: launches Jam immediately on order 1.
    assert!(click_spot(&mut app, Action::JamClip(1)));
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Jam);
        assert_eq!(eng.song_pos, 1);
        assert_eq!(eng.queued_jam_order, None);
    }
    // Clicking clip 2 while Jam is playing queues it for the next boundary.
    assert!(click_spot(&mut app, Action::JamClip(2)));
    assert_eq!(app.lock().queued_jam_order, Some(2));
    assert_eq!(
        app.lock().song_pos,
        1,
        "queued clip must not interrupt the playing clip immediately"
    );
    // Shift+click launches immediately.
    app.hotspots = {
        let (_, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        spots
    };
    if let Some(h) = app
        .hotspots
        .iter()
        .find(|h| h.action == Action::JamClip(0))
        .cloned()
    {
        let (x, y) = (h.x + h.w / 2, h.y + h.h / 2);
        app.handle_mouse(x, y, true, true, None);
        app.handle_mouse(x, y, false, true, None);
        assert_eq!(app.lock().song_pos, 0);
        assert_eq!(app.lock().queued_jam_order, None);
    } else {
        panic!("clip 0 hotspot missing on Jam page");
    }
    // Scale snapping helpers.
    use loomtrak::ui::app::{snap_note_to_scale, JAM_SCALES};
    let minor = JAM_SCALES.iter().position(|s| s.0 == "MINOR").unwrap();
    assert_eq!(
        snap_note_to_scale(50, 0, minor),
        49,
        "C# snaps down to C in C minor"
    );
    assert_eq!(snap_note_to_scale(49, 0, minor), 49);
    // F# (55) is one semitone from both F and G; ties prefer the lower note, F.
    assert_eq!(snap_note_to_scale(55, 0, minor), 54);
    // Jam preview with scale lock: upper-octave C# key snaps to C-5.
    app.lock().module.set_song_scale(0, minor, true);
    app.octave = 4;
    app.handle_keys(&[Key::Key2], false, false);
    assert_eq!(app.jam_last_note, Some(61));
    assert!(app.preview_active);
    // Scale lock off previews the raw key.
    app.lock().module.scale_lock = false;
    app.handle_keys(&[Key::Key2], false, false);
    assert_eq!(app.jam_last_note, Some(62));
    app.execute_action(Action::Stop);
}

#[test]
fn jam_scale_button_opens_dropdown_and_selects_scale() {
    let mut app = make_app(build_demo_song());
    app.execute_action(Action::Tab(Screen::Jam));
    let scales = loomtrak::model::JAM_SCALES;
    let minor = scales.iter().position(|s| s.0 == "MINOR").unwrap();
    app.lock().module.set_song_scale(0, minor, true);
    assert_eq!(app.lock().module.scale_idx(), minor);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::ScaleMenuToggle(ScaleMenuAnchor::Jam)));
    assert!(!spots
        .iter()
        .any(|h| matches!(h.action, Action::JamScaleSelect(_))));

    // Clicking the scale button opens the unified scrollable popup.
    assert!(click_spot(
        &mut app,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Jam)
    ));
    assert!(app.jam_scale_menu_open);
    assert_eq!(app.scale_menu_anchor, Some(ScaleMenuAnchor::Jam));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let visible = loomtrak::ui::layout::SCALE_MENU_VISIBLE.min(scales.len());
    for idx in 0..visible {
        assert!(
            spots
                .iter()
                .any(|h| h.action == Action::JamScaleSelect(idx)),
            "Jam scale row {idx} missing"
        );
    }
    assert!(spots.iter().any(|h| h.action == Action::OpenScaleEditor));

    // Hovering a row tracks it; clicking MAJOR selects and closes the menu.
    let row = spots
        .iter()
        .find(|h| h.action == Action::JamScaleSelect(2))
        .cloned()
        .expect("MAJOR row");
    app.handle_mouse(row.x + row.w / 2, row.y + row.h / 2, false, false, None);
    assert_eq!(app.jam_scale_menu_hover, Some(2));
    let major = scales.iter().position(|s| s.0 == "MAJOR").unwrap();
    assert!(click_spot(&mut app, Action::JamScaleSelect(major)));
    assert_eq!(app.lock().module.scale_idx(), major);
    assert!(!app.jam_scale_menu_open);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Scale: C MAJOR"));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(!spots
        .iter()
        .any(|h| matches!(h.action, Action::JamScaleSelect(_))));

    // Keyboard navigation: Down moves highlight, Enter chooses, Esc closes.
    assert!(click_spot(
        &mut app,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Jam)
    ));
    let start = app.lock().module.scale_idx();
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.jam_scale_menu_hover, Some((start + 1) % scales.len()));
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.scale_idx(), (start + 1) % scales.len());
    assert!(!app.jam_scale_menu_open);
    assert!(click_spot(
        &mut app,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Jam)
    ));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(!app.jam_scale_menu_open);
    assert_eq!(app.screen, Screen::Jam);

    // Clicking outside the dropdown closes it without launching a clip.
    assert!(click_spot(
        &mut app,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Jam)
    ));
    let clip = {
        let (_, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        spots
            .iter()
            .find(|h| h.action == Action::JamClip(0))
            .cloned()
            .expect("clip 0")
    };
    let before = app.lock().song_pos;
    app.handle_mouse(clip.x + clip.w / 2, clip.y + clip.h / 2, true, false, None);
    assert!(!app.jam_scale_menu_open);
    assert_eq!(app.lock().song_pos, before);
    assert!(!app.lock().playing);
}

#[test]
fn jam_pages_navigation_with_many_orders() {
    let mut m = build_demo_song();
    m.orders = (0..70).map(|i| (i % m.patterns.len()) as u16).collect();
    let mut app = make_app(m);
    app.execute_action(Action::Tab(Screen::Jam));
    assert_eq!(app.jam_page, 0);
    assert_eq!(app.jam_page_count(70), 2);
    app.execute_action(Action::JamPageNext);
    assert_eq!(app.jam_page, 1);
    // The second page exposes clips 40..69.
    assert!(click_spot(&mut app, Action::JamClip(65)));
    assert_eq!(app.lock().song_pos, 65);
    app.execute_action(Action::JamPagePrev);
    assert_eq!(app.jam_page, 0);
    app.execute_action(Action::Stop);
}

#[test]
fn pause_button_and_keys_freeze_and_resume_transport() {
    let mut app = make_app(build_demo_song());
    app.execute_action(Action::PlaySong);
    assert!(app.lock().playing && !app.lock().paused);

    // Top-bar PAUSE button pauses and turns into RESUME.
    assert!(click_spot(&mut app, Action::PauseResume));
    assert!(app.lock().paused);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("press Space to resume"));
    assert!(click_spot(&mut app, Action::PauseResume));
    assert!(!app.lock().paused);

    // P and Pause keys toggle pause while preserving the playing transport.
    app.handle_keys(&[Key::P], false, false);
    assert!(app.lock().paused && app.lock().playing);
    app.handle_keys(&[Key::P], false, false);
    assert!(!app.lock().paused);
    app.handle_keys(&[Key::Pause], false, false);
    assert!(app.lock().paused);

    // Restarting playback clears pause; stopping also clears it.
    app.execute_action(Action::PlaySong);
    assert!(!app.lock().paused && app.lock().playing);
    app.handle_keys(&[Key::P], false, false);
    assert!(app.lock().paused);
    app.execute_action(Action::Stop);
    assert!(!app.lock().paused && !app.lock().playing);

    // Pausing while stopped is a no-op with a helpful status message.
    app.handle_keys(&[Key::P], false, false);
    assert!(!app.lock().paused);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Nothing is playing"));
}

#[test]
fn tab_switch_keeps_song_and_selection_loop_playing() {
    // Full song playback continues across a VIS tab click without restarting.
    let mut app = make_app(build_demo_song());
    app.execute_action(Action::PlaySong);
    let mut buf = vec![0.0f32; 2 * 1024];
    for _ in 0..30 {
        app.lock().render(&mut buf);
    }
    let before = {
        let eng = app.lock();
        (
            eng.playing,
            eng.mode,
            eng.song_pos,
            eng.row,
            eng.elapsed_seconds,
            eng.total_ticks,
        )
    };
    assert!(click_spot(&mut app, Action::Tab(Screen::Visualizer)));
    assert_eq!(app.screen, Screen::Visualizer);
    let after = {
        let eng = app.lock();
        (
            eng.playing,
            eng.mode,
            eng.song_pos,
            eng.row,
            eng.elapsed_seconds,
            eng.total_ticks,
        )
    };
    assert_eq!(after, before, "choosing VIS must not restart the song");
    for _ in 0..10 {
        app.lock().render(&mut buf);
    }
    let later = {
        let eng = app.lock();
        (eng.playing, eng.total_ticks, eng.elapsed_seconds)
    };
    assert!(later.0);
    assert!(later.1 > before.5);
    assert!(later.2 > before.4);
    app.execute_action(Action::Stop);

    // A selection-block preview loop also keeps playing across tab switches.
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 2,
        ch: 2,
    });
    app.pattern_sel_loop = true;
    app.handle_keys(&[Key::F5], false, false);
    let sel_before = app.pattern_sel;
    {
        let mut eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.preview_channels, Some((0, 3)));
        assert_eq!(eng.loop_rows, Some((0, 3)));
        eng.render(&mut buf);
    }
    assert!(click_spot(&mut app, Action::Tab(Screen::Visualizer)));
    {
        let mut eng = app.lock();
        assert!(eng.playing, "VIS tab must not stop the selection loop");
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.preview_channels, Some((0, 3)));
        assert_eq!(eng.loop_rows, Some((0, 3)));
        eng.render(&mut buf);
    }
    assert_eq!(app.pattern_sel, sel_before);
    assert!(app.pattern_sel_loop);
    app.execute_action(Action::Stop);
}

#[test]
fn smooth_playback_follow_scrolls_grid_between_rows() {
    use loomtrak::ui::fb::PLAY_ROW_BG;
    use loomtrak::ui::layout::{MAIN_W, PAT_CELL_W, PAT_CENTER_ROW, PAT_ROW_H};
    let mut m = Module::new(2);
    m.channels = 2;
    m.speed = 1;
    m.bpm = 250;
    m.patterns[0].resize_rows(64, 2);
    m.patterns[0].set(
        7,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    // An unplayed row to verify inactive note text is dimmed 20%.
    m.patterns[0].set(
        10,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.orders = vec![0];
    let engine = Arc::new(Mutex::new(Engine::new(m, 50000)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.screen = Screen::Pattern;
    app.execute_action(Action::PlaySong);
    // Advance one frame at a time to row 7, then half a row (~250 frames).
    while app.lock().row < 7 {
        let mut b = [0.0f32; 2];
        app.lock().render(&mut b);
    }
    let mut b = vec![0.0f32; 2 * 250];
    app.lock().render(&mut b);
    app.update_playback_follow();
    assert_eq!(app.lock().row, 7);
    let progress = app.lock().row_progress();
    assert!((0.4..0.7).contains(&progress), "progress={progress}");
    assert_eq!(app.scroll_row, 0);
    assert_eq!(app.pattern_view_top, -10);
    assert_eq!(app.pattern_scroll_offset_px, 5);
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    // The playhead tint stays at the centered slot across the whole row while
    // the grid is shifted by 5 px, so a cell gap shows the tint mid-band.
    let band_mid = PAT_ROWS_Y + PAT_CENTER_ROW * PAT_ROW_H + 5;
    let x = PAT_GUTTER + PAT_CELL_W + 80;
    assert_eq!(
        frame.px[band_mid as usize * SCREEN_W + x as usize],
        PLAY_ROW_BG
    );
    // Smooth illumination: at half overlap the row number blends from dark
    // gray toward yellow, the white note and yellow instrument digits light
    // up, while an unplayed row's note/instrument text is dimmed 20%.
    // Row-number highlight is 35% softer during active playback.
    assert!(frame.px.contains(&0xA3A355));
    assert!(frame.px.contains(&0xF8EFCB));
    assert!(frame.px.contains(&0xF8EF92));
    assert!(frame.px.contains(&0xCCCCCC));
    assert!(frame.px.contains(&0xCCCC44));
    const { assert!(0 < MAIN_W) };
    // Advancing another 100 frames increases the smooth pixel offset smoothly.
    let mut b = vec![0.0f32; 2 * 100];
    app.lock().render(&mut b);
    app.update_playback_follow();
    assert!(app.pattern_scroll_offset_px > 5);
}

#[test]
fn pause_and_stop_snap_follow_to_row_line_and_highlight_selected_row_number() {
    use loomtrak::ui::fb::{PLAY_ROW_BG, YELLOW};
    use loomtrak::ui::layout::{PAT_CELL_W, PAT_ROW_H};
    let mut m = Module::new(2);
    m.channels = 2;
    m.speed = 1;
    m.bpm = 250;
    m.patterns[0].resize_rows(64, 2);
    m.orders = vec![0];
    let engine = Arc::new(Mutex::new(Engine::new(m, 50000)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.screen = Screen::Pattern;
    app.execute_action(Action::PlaySong);
    while app.lock().row < 7 {
        let mut b = [0.0f32; 2];
        app.lock().render(&mut b);
    }
    let mut b = vec![0.0f32; 2 * 250];
    app.lock().render(&mut b);
    app.update_playback_follow();
    assert!(app.pattern_scroll_offset_px > 0);

    // Pause: snap to row 7's grid line, keep the playhead band on that row,
    // and highlight its row number in the first column.
    app.execute_action(Action::PauseResume);
    app.update_playback_follow();
    assert!(app.lock().paused);
    assert_eq!(app.pattern_scroll_offset_px, 0);
    assert_eq!(app.scroll_row, 0);
    assert_eq!(app.pattern_view_top, -10);
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let row7_y = PAT_ROWS_Y + (7 - app.pattern_view_top) * PAT_ROW_H;
    let gap_x = PAT_GUTTER + PAT_CELL_W + 80;
    assert_eq!(
        frame.px[((row7_y + 5) as usize) * SCREEN_W + gap_x as usize],
        PLAY_ROW_BG
    );
    // Row 6 just above should not be tinted while paused.
    let row6_y = row7_y - PAT_ROW_H;
    assert_ne!(
        frame.px[((row6_y + 5) as usize) * SCREEN_W + gap_x as usize],
        PLAY_ROW_BG
    );
    assert!((0..24).any(|x| {
        (row7_y..row7_y + PAT_ROW_H).any(|y| frame.px[y as usize * SCREEN_W + x as usize] == YELLOW)
    }));

    // Stop: grid stays aligned on rows; the cursor's row number is highlighted
    // in the first column so the selected editing line stays clear.
    app.execute_action(Action::Stop);
    app.update_playback_follow();
    app.cursor_row = 5;
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(app.pattern_scroll_offset_px, 0);
    let row5_y = PAT_ROWS_Y + (5 - app.scroll_row as i32) * PAT_ROW_H;
    assert!((0..24).any(|x| {
        (row5_y..row5_y + PAT_ROW_H).any(|y| frame.px[y as usize * SCREEN_W + x as usize] == YELLOW)
    }));
}

#[test]
fn ctrl_k_opens_visualizer_and_deck_scope_toggles() {
    let mut app = make_app(build_demo_song());
    assert_eq!(app.screen, Screen::Pattern);
    assert!(!app.deck_spectrum);

    // Ctrl+K opens the VIS screen from any editor; the VIS tab hotspot exists.
    app.handle_keys(&[Key::K], false, true);
    assert_eq!(app.screen, Screen::Visualizer);
    assert_eq!(
        HelpTarget::for_screen(Screen::Visualizer),
        HelpTarget::Visualizer
    );
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::Tab(Screen::Visualizer)));
    assert!(click_spot(&mut app, Action::DeckScopeToggle));
    assert!(app.deck_spectrum);
    assert!(click_spot(&mut app, Action::DeckScopeToggle));
    assert!(!app.deck_spectrum);
}

#[test]
fn visualizer_scopes_mute_and_spectrum_reacts_to_playback() {
    let mut app = make_app(build_demo_song());
    app.execute_action(Action::Tab(Screen::Visualizer));
    app.execute_action(Action::PlaySong);
    {
        let mut eng = app.lock();
        let mut buf = vec![0.0f32; 1024];
        for _ in 0..40 {
            eng.render(&mut buf);
        }
    }
    for _ in 0..3 {
        app.update_visuals();
    }
    assert!(
        app.vis.bars.iter().any(|&b| b > 0.2),
        "spectrum shows energy while playing"
    );
    // Every channel has a scope hotspot that toggles mute.
    let channels = app.lock().module.channels;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for ch in 0..channels {
        assert!(spots.iter().any(|h| h.action == Action::ChannelMute(ch)));
    }
    assert!(click_spot(&mut app, Action::ChannelMute(2)));
    assert!(app.lock().mute[2]);
    assert!(click_spot(&mut app, Action::ChannelMute(2)));
    assert!(!app.lock().mute[2]);
}

#[test]
fn order_double_click_jumps_playback_while_playing() {
    let mut app = make_app(build_demo_song());
    let orders = app.lock().module.orders.len();
    assert!(orders >= 3);

    // Stopped: double-click only selects (no playback starts).
    app.execute_action(Action::OrderSelect(2));
    app.execute_action(Action::OrderSelect(2));
    assert_eq!(app.selected_order, 2);
    assert!(!app.lock().playing);

    // Song mode: single click selects + pauses follow; second click jumps.
    // Use real hotspot clicks here to exercise the mouse path.
    app.execute_action(Action::PlaySong);
    assert!(app.lock().playing);
    assert!(click_spot(&mut app, Action::OrderSelect(2)));
    assert_eq!(app.selected_order, 2);
    assert!(!app.follow_playback);
    assert!(app.status_message().unwrap_or("").contains("dbl-click"));
    assert_eq!(app.lock().song_pos, 0);
    assert!(click_spot(&mut app, Action::OrderSelect(2)));
    assert!(app.follow_playback);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert_eq!(eng.song_pos, 2);
        assert_eq!(eng.row, 0);
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Jumped to order 02"));

    // Pattern loop mode: double-click switches the looped pattern.
    app.execute_action(Action::PlayPattern);
    assert_eq!(app.lock().mode, loomtrak::engine::PlayMode::Pattern);
    let want_pat = app.lock().module.pattern_for_order(1);
    app.execute_action(Action::OrderSelect(1));
    app.execute_action(Action::OrderSelect(1));
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.pattern_index, want_pat);
        assert_eq!(eng.row, 0);
    }
    assert_eq!(app.selected_order, 1);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Looping pattern"));

    // Jam mode: double-click launches that slot.
    {
        let arc = std::sync::Arc::clone(&app.engine);
        let mut eng = arc.lock().unwrap();
        eng.play_jam(0);
    }
    app.execute_action(Action::OrderSelect(2));
    app.execute_action(Action::OrderSelect(2));
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Jam);
        assert_eq!(eng.song_pos, 2);
    }

    // Paused playback: double-click selects but does not jump.
    app.execute_action(Action::PlaySong);
    app.execute_action(Action::PauseResume);
    assert!(app.lock().paused);
    app.execute_action(Action::OrderSelect(1));
    app.execute_action(Action::OrderSelect(1));
    assert!(app.lock().paused);
    assert_eq!(app.lock().song_pos, 0);
    assert_eq!(app.selected_order, 1);
}

#[test]
fn jam_tiers_quantize_chain_capture_stems_and_pads() {
    use loomtrak::engine::JamQuantize;

    let mut app = make_app(build_demo_song());
    app.screen = Screen::Jam;

    // 1. Top toolbar hotspots + clickable 2x4 scale pads are rendered.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for act in [
        Action::JamViewToggle,
        Action::JamQuantizeCycle,
        Action::JamAutoChainToggle,
        Action::JamCaptureToggle,
    ] {
        assert!(spots.iter().any(|h| h.action == act), "missing {:?}", act);
    }
    let pad_count = spots
        .iter()
        .filter(|h| matches!(h.action, Action::JamPadNote(_)))
        .count();
    assert_eq!(pad_count, 12);

    // Clicking a pad plays a scale-locked note preview.
    let pad_action = spots
        .iter()
        .find_map(|h| match h.action {
            Action::JamPadNote(n) => Some(Action::JamPadNote(n)),
            _ => None,
        })
        .unwrap();
    app.execute_action(pad_action);
    assert!(app.jam_last_note.is_some());

    // 2. Launch Quantize cycle + rows_until_switch math.
    assert_eq!(app.jam_quantize, JamQuantize::Pattern);
    assert_eq!(JamQuantize::Bar16.rows_until_switch(5, 64), 11);
    assert_eq!(JamQuantize::Bar32.rows_until_switch(10, 64), 22);
    assert_eq!(JamQuantize::Immediate.rows_until_switch(10, 64), 1);
    app.handle_keys(&[Key::Q], true, false);
    assert_eq!(app.jam_quantize, JamQuantize::Bar16);
    assert_eq!(app.lock().jam_quantize, JamQuantize::Bar16);

    // 3. Auto-chain toggle (LOOP -> SEQ) via Shift+C.
    assert!(!app.jam_auto_chain);
    app.handle_keys(&[Key::C], true, false);
    assert!(app.jam_auto_chain);
    assert!(app.lock().jam_auto_chain);

    // 4. Capture Performance: arm CAP, launch clips via 1-0 hotkeys, commit to orders, undo.
    let orig_orders = app.lock().module.orders.clone();
    app.handle_keys(&[Key::R], true, false);
    assert!(app.jam_capture);
    app.handle_keys(&[Key::Key3], true, true); // immediate clip 02
    app.handle_keys(&[Key::Key1], true, true); // immediate clip 00
    app.handle_keys(&[Key::Key2], true, true); // immediate clip 01
    assert_eq!(app.jam_captured, vec![2, 0, 1]);
    app.handle_keys(&[Key::A], true, false); // commit captured sequence
    assert!(!app.jam_capture);
    assert!(app.jam_captured.is_empty());
    assert_eq!(
        app.lock().module.orders,
        vec![orig_orders[2], orig_orders[0], orig_orders[1]]
    );
    app.do_undo();
    assert_eq!(app.lock().module.orders, orig_orders);

    // 5. STEMS mode: Tab switches to scene x channel mute matrix; clicking cell on playing
    //    scene toggles mute live, and ALL ON clears mutes.
    app.handle_keys(&[Key::Tab], false, false);
    assert!(app.jam_stems_mode);
    app.jam_clip(0, true);
    let (_, stem_spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(stem_spots.iter().any(|h| h.action == Action::JamUnmuteAll));
    assert!(stem_spots
        .iter()
        .any(|h| h.action == Action::JamStemLaunch(0, 0)));
    app.execute_action(Action::JamStemLaunch(0, 0));
    assert!(app.lock().mute[0]);
    app.execute_action(Action::JamUnmuteAll);
    assert!(!app.lock().mute[0]);
}
