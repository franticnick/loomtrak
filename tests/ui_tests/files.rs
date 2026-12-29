//! Save/open/export, close prompts, file browser and song folders.

use super::*;

#[test]
fn save_open_overwrite_and_export_wav() {
    let dir = temp_dir("files");
    let mut app = make_app(Module::new(4));
    app.edit_mode = true;
    app.lock().module.name = "Tiny Test".into();
    app.last_dir = dir.clone();

    // F10 opens Save As with "Tiny_Test.xm" prefilled and filename focused.
    app.handle_keys(&[Key::F10], false, false);
    assert!(matches!(app.dialog, Some(Dialog::File(_))));
    app.handle_keys(&[Key::Enter], false, false);
    let xm_path = dir.join("Tiny_Test.xm");
    assert!(xm_path.exists(), "expected {} to exist", xm_path.display());
    assert!(!app.lock().module.modified);
    assert_eq!(app.lock().module.path.as_deref(), Some(xm_path.as_path()));

    // Modify and overwrite via F10 + Enter + ConfirmYes.
    app.handle_keys(&[Key::F2], false, false);
    app.cursor_row = 0;
    app.cursor_pos = 0;
    app.handle_keys(&[Key::Z], false, false);
    app.handle_keys(&[Key::F10], false, false);
    app.handle_keys(&[Key::Enter], false, false);
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert!(!app.lock().module.modified);
    let loaded = loomtrak::load_module(&xm_path).unwrap();
    assert_eq!(loaded.name, "Tiny Test");
    assert_eq!(loaded.patterns[0].get(0, 0, 4).note, 49);

    // Open through the browser after changing the in-memory module.
    app.lock().set_module(Module::new(4));
    app.handle_keys(&[Key::F9], false, false);
    let file_idx = match &app.dialog {
        Some(Dialog::File(st)) => st
            .entries
            .iter()
            .position(|e| e.name == "Tiny_Test.xm")
            .expect("file listed"),
        _ => panic!("expected file dialog"),
    };
    app.file_click_entry(file_idx);
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.name, "Tiny Test");

    // Export a very short song to WAV via F11 + Enter.
    app.execute_action(Action::Tab(Screen::Orders));
    app.execute_action(Action::BpmInc);
    app.last_dir = dir.clone();
    // Make song short: 1 order, 2 rows, 1 tick/row, max BPM 255.
    {
        let mut eng = app.lock();
        eng.module.orders = vec![0];
        let ch = eng.module.channels;
        eng.module.patterns[0].resize_rows(2, ch);
        eng.module.speed = 1;
        eng.module.bpm = 255;
        eng.module.name = "Short".into();
    }
    app.handle_keys(&[Key::F11], false, false);
    assert!(matches!(app.dialog, Some(Dialog::File(_))));
    app.handle_keys(&[Key::Enter], false, false);
    // Export now runs on a background thread with a progress dialog.
    assert!(matches!(app.dialog, Some(Dialog::WavExport)));
    assert!(app.wav_export.is_some());
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
    assert!(spots.iter().any(|h| h.action == Action::WavExportCancel));
    let wav_path = dir.join("Short.wav");
    let start = Instant::now();
    while app.wav_export.is_some() {
        app.poll_wav_export();
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "WAV export did not finish"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    app.poll_wav_export();
    assert!(app.dialog.is_none());
    assert!(wav_path.exists(), "expected {}", wav_path.display());
    let wav = loomtrak::wav::load_wav_file(&wav_path).unwrap();
    assert!(wav.samples.len() > 100);
    assert_eq!(wav.channels, 2);
}

#[test]
fn wav_export_progress_dialog_cancel_keeps_existing_file() {
    let dir = temp_dir("wavcancel");
    let target = dir.join("long.wav");
    std::fs::write(&target, b"old wav bytes").unwrap();

    // Long, empty 16-channel song that keeps the background renderer busy.
    let mut m = Module::new(16);
    m.orders = vec![0; 128];
    m.patterns = vec![Pattern::new(64, 16)];
    let mut app = make_app(m);
    app.perform_save(target.clone(), FileMode::ExportWav);
    assert!(matches!(app.dialog, Some(Dialog::WavExport)));
    assert!(app.wav_export.is_some());

    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::WavExportCancel));
    let snap = app.wav_export.as_ref().unwrap().snapshot();
    assert!(snap.progress >= 0.0 && snap.progress <= 1.0);
    assert!(snap.est_seconds > 0.0);

    // Click Cancel; the dialog stays until the worker confirms cleanup.
    assert!(click_spot(&mut app, Action::WavExportCancel));
    assert!(matches!(app.dialog, Some(Dialog::WavExport)));
    let start = Instant::now();
    while app.wav_export.is_some() {
        app.poll_wav_export();
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "cancelled export did not stop"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    app.poll_wav_export();
    assert!(app.dialog.is_none());
    assert_eq!(std::fs::read(&target).unwrap(), b"old wav bytes");
    let part_left = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.file_name().to_string_lossy().contains(".part"));
    assert!(!part_left, "partial export file was left behind");
    assert!(app.status_message().unwrap_or("").contains("cancelled"));
}

#[test]
fn song_info_dialog_shows_metadata_and_edits_author_tracker() {
    let mut m = Module::new(4);
    m.name = "Info Song".into();
    m.tracker = "Author One".into();
    let mut app = make_app(m);

    // I opens Song Info; the top-bar song name hotspot does too.
    app.handle_keys(&[Key::I], false, false);
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
    assert!(frame.px.iter().any(|&p| p != 0));
    assert!(spots.iter().any(|h| h.action == Action::SongInfoName));
    assert!(spots.iter().any(|h| h.action == Action::SongInfoTracker));
    assert!(spots.iter().any(|h| h.action == Action::SongInfoClose));

    // Edit Author/Tracker through the prompt.
    assert!(click_spot(&mut app, Action::SongInfoTracker));
    match &app.dialog {
        Some(Dialog::Prompt { value, max_len, .. }) => {
            assert_eq!(value, "Author One");
            assert_eq!(*max_len, 20);
        }
        other => panic!("expected prompt, got {other:?}"),
    }
    for _ in 0..10 {
        app.handle_keys(&[Key::Backspace], false, false);
    }
    app.handle_keys(&[Key::L, Key::O, Key::O, Key::P], false, false);
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.tracker, "loop");
    assert!(app.lock().module.modified);
    assert!(app.status_message().unwrap_or("").contains("Renamed"));

    // Rename Name opens the existing name prompt and Esc cancels cleanly.
    app.handle_keys(&[Key::I], false, false);
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));
    assert!(click_spot(&mut app, Action::SongInfoName));
    assert!(matches!(
        &app.dialog,
        Some(Dialog::Prompt { value, .. }) if value == "Info Song"
    ));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.name, "Info Song");

    // Top-bar title click opens the song/folder dialog even without a path.
    assert!(click_spot(&mut app, Action::SongList));
    assert!(matches!(app.dialog, Some(Dialog::SongList(_))));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(click_spot(&mut app, Action::SongList));
    assert!(click_spot(&mut app, Action::SongListInfo));
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));
    assert!(click_spot(&mut app, Action::SongInfoClose));
    assert!(app.dialog.is_none());
}

#[test]
fn save_dialog_arrow_keys_move_filename_cursor() {
    let dir = temp_dir("save_cursor");
    let mut app = make_app(build_demo_song());
    app.last_dir = dir;
    app.lock().module.name = "Tiny Test".into();
    app.handle_keys(&[Key::F10], false, false);
    let (name, cursor) = match &app.dialog {
        Some(Dialog::File(st)) => {
            assert!(st.filename_focus);
            (st.filename.clone(), st.filename_cursor)
        }
        other => panic!("expected save dialog, got {other:?}"),
    };
    assert_eq!(name, "Tiny_Test.xm");
    assert_eq!(cursor, name.chars().count());

    // Left arrows move the cursor back; typing inserts at the cursor.
    app.handle_keys(&[Key::Left], false, false);
    app.handle_keys(&[Key::Left], false, false);
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("save dialog closed");
        };
        assert_eq!(st.filename_cursor, 10);
    }
    app.handle_keys(&[Key::Key9], false, false);
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("save dialog closed");
        };
        assert_eq!(st.filename, "Tiny_Test.9xm");
        assert_eq!(st.filename_cursor, 11);
    }

    // Home/End jump; Delete removes at cursor, Backspace removes before.
    app.handle_keys(&[Key::Home], false, false);
    app.handle_keys(&[Key::Delete], false, false);
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("save dialog closed");
        };
        assert_eq!(st.filename, "iny_Test.9xm");
        assert_eq!(st.filename_cursor, 0);
    }
    app.handle_keys(&[Key::End], false, false);
    app.handle_keys(&[Key::Backspace], false, false);
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("save dialog closed");
        };
        assert_eq!(st.filename, "iny_Test.9x");
        assert_eq!(st.filename_cursor, st.filename.chars().count());
    }
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(
        match &app.dialog {
            Some(Dialog::File(st)) => st.filename_cursor,
            _ => panic!("save dialog closed"),
        },
        10
    );
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(
        match &app.dialog {
            Some(Dialog::File(st)) => st.filename_cursor,
            _ => panic!("save dialog closed"),
        },
        11
    );

    // Long names keep the cursor visible while rendering at any position.
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.set_filename(format!("{}.xm", "a".repeat(60)));
        st.filename_cursor_home();
    }
    for _ in 0..60 {
        app.handle_keys(&[Key::Right], false, false);
    }
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn scrollbars_click_drag_for_files_orders_pattern_and_lane_picker() {
    // ---- File dialog list scrollbar ------------------------------------
    let mut app = make_app(Module::new(4));
    let entries: Vec<FileEntry> = (0..60)
        .map(|i| FileEntry {
            name: format!("file_{i:02}.xm"),
            path: PathBuf::from(format!("/tmp/file_{i:02}.xm")),
            is_dir: false,
        })
        .collect();
    app.dialog = Some(Dialog::File(FileState {
        mode: FileMode::OpenModule,
        dir: PathBuf::from("/tmp"),
        entries,
        selected: 0,
        scroll: 0,
        filename: String::new(),
        filename_cursor: 0,
        filename_focus: false,
        location: "/tmp".into(),
        location_cursor: 4,
        location_focus: false,
        error: None,
        marked: Vec::new(),
        anchor: 0,
        group_import: false,
        import_as_new: false,
    }));
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let fx = FILE_SCROLL_X + 3;
    let f_bottom = FILE_SCROLL_Y + FILE_SCROLL_H - 8;
    app.handle_mouse(fx, f_bottom, true, false, None);
    app.handle_mouse(fx, f_bottom, false, false, None);
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("file dialog closed");
        };
        assert!(
            st.scroll > 10,
            "clicking file track should scroll: {}",
            st.scroll
        );
        assert!(st.selected >= st.scroll);
        assert!(st.selected < st.scroll + 20);
    }
    // Drag the thumb to the top of the track.
    let (thumb_top, _) = loomtrak::ui::layout::vscroll_thumb(
        FILE_SCROLL_Y,
        FILE_SCROLL_H,
        60,
        20,
        match &app.dialog {
            Some(Dialog::File(st)) => st.scroll,
            _ => 0,
        },
    );
    drag_scrollbar_down_up(&mut app, fx, thumb_top + 3, FILE_SCROLL_Y + 2);
    if let Some(Dialog::File(st)) = app.dialog.as_ref() {
        assert_eq!(st.scroll, 0, "drag to top should return to first page");
        assert!(st.selected < 20);
    }
    app.dialog = None;

    // ---- Sidebar instrument list + order lists (deck, Orders screen) ---
    let mut m = Module::new(4);
    m.orders = vec![0; 70];
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    // Sidebar instrument scrollbar track jump near bottom.
    let sx = SIDEBAR_INSTRUMENTS_SCROLL_X + 3;
    app.handle_mouse(
        sx,
        SIDEBAR_INSTRUMENTS_SCROLL_Y + SIDEBAR_INSTRUMENTS_SCROLL_H - 8,
        true,
        false,
        None,
    );
    app.handle_mouse(
        sx,
        SIDEBAR_INSTRUMENTS_SCROLL_Y + SIDEBAR_INSTRUMENTS_SCROLL_H - 8,
        false,
        false,
        None,
    );
    assert!(app.side_instr_scroll > 0);
    let sel_idx = app.selected_instrument as usize - 1;
    assert!(sel_idx >= app.side_instr_scroll);
    assert!(sel_idx < app.side_instr_scroll + SIDEBAR_INSTRUMENTS_VISIBLE);

    // Deck order scrollbar.
    let dx = DECK_ORDER_SCROLL_X + 3;
    app.handle_mouse(
        dx,
        DECK_ORDER_SCROLL_Y + DECK_ORDER_SCROLL_H - 6,
        true,
        false,
        None,
    );
    app.handle_mouse(
        dx,
        DECK_ORDER_SCROLL_Y + DECK_ORDER_SCROLL_H - 6,
        false,
        false,
        None,
    );
    assert!(app.deck_order_scroll > 0);
    assert!(app.selected_order < app.deck_order_scroll + DECK_ORDER_VISIBLE);

    // Wheel over the deck order list steps selection on any screen.
    app.selected_order = 0;
    app.select_order(0);
    app.screen = Screen::Instrument;
    app.handle_mouse(470, 60, false, false, Some((0.0, -1.0)));
    assert_eq!(app.selected_order, 1);

    // F12 SONG pattern-usage vertical scrollbar, track jump + thumb drag back up.
    {
        let mut eng = app.lock();
        while eng.module.patterns.len() < 70 {
            eng.module.patterns.push(Pattern::new(64, 4));
        }
    }
    app.screen = Screen::Orders;
    let ox = ORDERS_SCROLL_X + 3;
    app.handle_mouse(
        ox,
        ORDERS_SCROLL_Y + ORDERS_SCROLL_H - 10,
        true,
        false,
        None,
    );
    app.handle_mouse(
        ox,
        ORDERS_SCROLL_Y + ORDERS_SCROLL_H - 10,
        false,
        false,
        None,
    );
    assert!(app.order_scroll > 0);
    let (thumb_top, _) = loomtrak::ui::layout::vscroll_thumb(
        ORDERS_SCROLL_Y,
        ORDERS_SCROLL_H,
        70,
        ORDERS_VISIBLE,
        app.order_scroll,
    );
    drag_scrollbar_down_up(&mut app, ox, thumb_top + 3, ORDERS_SCROLL_Y + 2);
    assert_eq!(app.order_scroll, 0);

    // ---- Pattern rows vertical scrollbar --------------------------------
    let mut m = Module::new(4);
    m.patterns[0].resize_rows(64, 4);
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    app.cursor_row = 5;
    app.scroll_row = 0;
    let px = PATTERN_ROWS_SCROLL_X + 3;
    let p_bottom = PAT_ROWS_Y + PATTERN_ROWS_SCROLL_H - 8;
    app.handle_mouse(px, p_bottom, true, false, None);
    app.handle_mouse(px, p_bottom, false, false, None);
    assert!(app.scroll_row > 0);
    assert!(app.cursor_row >= app.scroll_row);
    assert!(app.cursor_row < app.scroll_row + PAT_VISIBLE_ROWS);
    let (thumb_top, _) = loomtrak::ui::layout::vscroll_thumb(
        PAT_ROWS_Y,
        PATTERN_ROWS_SCROLL_H,
        64,
        PAT_VISIBLE_ROWS,
        app.scroll_row,
    );
    drag_scrollbar_down_up(&mut app, px, thumb_top + 3, PAT_ROWS_Y + 2);
    assert_eq!(app.scroll_row, 0);
    assert!(app.cursor_row < PAT_VISIBLE_ROWS);

    // ---- Lane picker modal scrollbar ------------------------------------
    let mut m = Module::new(4);
    for _ in 0..30 {
        m.patterns.push(Pattern::new(16, 4));
    }
    let mut app = make_app(m);
    app.screen = Screen::Arranger;
    app.execute_action(Action::ArrangerPickLane);
    assert!(matches!(app.dialog, Some(Dialog::LanePicker(_))));
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let lx = LANE_PICKER_SCROLL_X + 3;
    let l_bottom = LANE_PICKER_SCROLL_Y + LANE_PICKER_SCROLL_H - 10;
    app.handle_mouse(lx, l_bottom, true, false, None);
    app.handle_mouse(lx, l_bottom, false, false, None);
    match &app.dialog {
        Some(Dialog::LanePicker(st)) => {
            assert!(st.scroll > 0);
            assert!(st.selected >= st.scroll);
            assert!(st.selected < st.scroll + LANE_PICKER_VISIBLE);
        }
        other => panic!("expected lane picker, got {other:?}"),
    }
    let total = 2 + 30;
    let (thumb_top, _) = loomtrak::ui::layout::vscroll_thumb(
        LANE_PICKER_SCROLL_Y,
        LANE_PICKER_SCROLL_H,
        total,
        LANE_PICKER_VISIBLE,
        match &app.dialog {
            Some(Dialog::LanePicker(st)) => st.scroll,
            _ => 0,
        },
    );
    drag_scrollbar_down_up(&mut app, lx, thumb_top + 3, LANE_PICKER_SCROLL_Y + 2);
    match &app.dialog {
        Some(Dialog::LanePicker(st)) => assert_eq!(st.scroll, 0),
        other => panic!("expected lane picker, got {other:?}"),
    }
}

#[test]
fn gui_mod_export_dialog_and_roundtrip() {
    let dir = temp_dir("modexport");
    // A simple 4-channel module converts without warnings.
    let mut m = Module::new(4);
    m.name = "Simple Mod".into();
    m.orders = vec![0, 0];
    let mut ins = Instrument::default();
    ins.name = "Wave".into();
    ins.samples.push(Sample {
        name: "Wave".into(),
        data: (0..200).map(|i| ((i as f32) * 0.1).sin() * 0.5).collect(),
        volume: 60,
        finetune: 0,
        panning: 128,
        rel_note: 0,
        loop_start: 0,
        loop_length: 0,
        loop_type: LoopType::None,
        bits: 16,
        generator: None,
    });
    ins.sample_map = [0; 96];
    m.instruments[0] = ins;
    m.patterns[0].set(
        0,
        0,
        4,
        Cell {
            note: 49,
            instrument: 1,
            volume: 0x30,
            effect: 0,
            param: 0,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        4,
        1,
        4,
        Cell {
            note: 55,
            instrument: 1,
            volume: 0,
            effect: FX_VOLUME_SLIDE,
            param: 0x02,
            ..Cell::default()
        },
    );
    let mut app = make_app(m);
    app.last_dir = dir.clone();
    app.execute_action(Action::ExportMod);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::ExportMod);
            assert_eq!(st.filename, "Simple_Mod.mod");
        }
        _ => panic!("expected export dialog"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert!(
        app.dialog.is_none(),
        "clean export should not show warnings: {:?}",
        app.dialog
    );
    let path = dir.join("Simple_Mod.mod");
    assert!(path.exists());
    let loaded = ft4_load_mod(&path);
    assert_eq!(loaded.name, "Simple Mod");
    assert_eq!(loaded.orders, vec![0, 0]);
    assert_eq!(loaded.channels, 4);
    let c0 = loaded.patterns[0].get(0, 0, 4);
    assert_eq!(c0.note, 49);
    assert_eq!(c0.instrument, 1);
    assert_eq!(c0.effect, FX_SET_VOLUME);
    assert_eq!(c0.param, 0x20);
    let c1 = loaded.patterns[0].get(4, 1, 4);
    assert_eq!(c1.note, 55);
    assert_eq!(c1.effect, FX_VOLUME_SLIDE);
    let smp = &loaded.instruments[0].samples[0];
    assert_eq!(smp.data.frames(), 200);
    assert_eq!(smp.volume, 60);
    assert_eq!(smp.bits, 8);

    // Exporting the 8-channel demo produces warnings in a message dialog.
    let mut app = make_app(build_demo_song());
    app.last_dir = dir.clone();
    app.execute_action(Action::ExportMod);
    app.handle_keys(&[Key::Enter], false, false);
    assert!(
        matches!(app.dialog, Some(Dialog::Message { .. })),
        "expected warning dialog"
    );
    let demo_mod = dir.join("Neon_Circuit.mod");
    assert!(demo_mod.exists());
    let loaded_demo = ft4_load_mod(&demo_mod);
    assert_eq!(loaded_demo.channels, 4);
    assert_eq!(loaded_demo.orders.len(), 6);
    // Enter closes the warning dialog.
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn close_request_prompts_unsaved_and_cancel_discard_work() {
    let mut app = make_app(build_demo_song());
    assert!(!app.module_modified());
    // A clean song closes immediately without a prompt.
    assert!(!app.handle_window_close_request());
    assert!(app.quit);
    assert!(app.dialog.is_none());

    app.quit = false;
    app.lock().module.modified = true;
    assert!(app.handle_window_close_request());
    assert!(matches!(app.dialog, Some(Dialog::CloseConfirm { .. })));
    assert!(!app.quit);
    // Repeated close requests keep the prompt alive rather than exiting.
    assert!(app.handle_window_close_request());
    assert!(matches!(app.dialog, Some(Dialog::CloseConfirm { .. })));
    assert!(!app.quit);

    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for action in [Action::CloseSave, Action::CloseDiscard, Action::CloseCancel] {
        assert!(
            spots.iter().any(|h| h.action == action),
            "missing close prompt button {action:?}"
        );
    }

    // Esc cancels the close and keeps the song open.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(!app.quit);
    assert!(app.module_modified());

    // Cancelling the close prompt restores a dialog that was open before.
    app.dialog = Some(Dialog::Message {
        title: "Existing dialog".into(),
        lines: vec!["Keep me".into()],
        error: false,
    });
    assert!(app.handle_window_close_request());
    assert!(matches!(app.dialog, Some(Dialog::CloseConfirm { .. })));
    assert!(click_spot(&mut app, Action::CloseCancel));
    assert!(
        matches!(app.dialog, Some(Dialog::Message { ref title, .. }) if title == "Existing dialog")
    );
    app.dialog = None;
    assert!(!app.quit);
    assert!(app.module_modified());

    // Clicking Cancel does the same.
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseCancel));
    assert!(app.dialog.is_none());
    assert!(!app.quit);

    // Clicking Don't Save exits and drops the edits.
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseDiscard));
    assert!(app.dialog.is_none());
    assert!(app.quit);
}

#[test]
fn close_save_saves_native_songs_and_waits_for_untitled_save_dialog() {
    let dir = temp_dir("close_save");
    let project = dir.join("close_project.loomtrak");
    let mut m = build_demo_song();
    m.path = Some(project.clone());
    m.modified = true;
    let mut app = make_app(m);
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseSave));
    assert!(app.quit);
    assert!(!app.module_modified());
    assert!(project.exists());
    assert!(app.dialog.is_none());

    // Existing XM songs save in place too. The demo song carries Sound Lab
    // recipes, which only .loomtrak projects keep: the XM is written, the
    // song stays "unsaved" for that project-only data, and closing continues
    // with the lossless project save instead of exiting silently.
    let xm = dir.join("close_song.xm");
    let mut m = build_demo_song();
    m.path = Some(xm.clone());
    m.modified = true;
    let mut app = make_app(m);
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseSave));
    assert!(xm.exists());
    assert!(!app.quit);
    assert!(app.pending_quit_after_save);
    assert!(app.module_modified());
    assert!(
        matches!(app.dialog, Some(Dialog::File(ref st)) if st.mode == FileMode::SaveProject),
        "lossy close-save must offer a .loomtrak project save"
    );
    assert!(app
        .status_message()
        .is_some_and(|s| s.contains("Ctrl+Shift+S") || s.contains(".loomtrak projects")));
    // Esc keeps LoomTrak open with the XM saved and nothing marked pending.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(!app.pending_quit_after_save);
    assert!(!app.quit);
    assert!(app.module_modified());
    // Completing the project save exits with everything stored.
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseSave));
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.dir = dir.clone();
        st.filename = "close_song.loomtrak".into();
        st.filename_cursor = st.filename.chars().count();
    } else {
        panic!("expected save project file dialog");
    }
    assert!(click_spot(&mut app, Action::FileConfirm));
    assert!(app.quit);
    assert!(!app.pending_quit_after_save);
    assert!(!app.module_modified());
    assert!(dir.join("close_song.loomtrak").exists());

    // A plain XM song without project-only data still closes on one save.
    let plain_xm = dir.join("close_plain.xm");
    let mut m = Module::new(4);
    m.instruments[0].name = "PLAIN".into();
    m.instruments[0].add_sample(Sample {
        name: "tone".into(),
        data: vec![0.5; 64].into(),
        ..Sample::default()
    });
    m.path = Some(plain_xm.clone());
    m.modified = true;
    let mut app = make_app(m);
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseSave));
    assert!(app.quit);
    assert!(!app.module_modified());
    assert!(plain_xm.exists());
    assert!(app.dialog.is_none());

    // Saving such a song as XM by hand clears the unsaved flag...
    let lossy_xm = dir.join("lossy.xm");
    let mut m = build_demo_song();
    m.modified = true;
    let mut app = make_app(m);
    app.perform_save(lossy_xm.clone(), FileMode::SaveModule);
    assert!(lossy_xm.exists());
    assert!(
        app.module_modified(),
        "project-only data must stay unsaved after a lossy XM save"
    );
    assert!(app.dialog.is_none());
    // ...and the window-close prompt still protects it.
    assert!(app.handle_window_close_request());
    assert!(matches!(app.dialog, Some(Dialog::CloseConfirm { .. })));

    // Untitled songs open the Save dialog and wait; cancelling clears the
    // pending exit so a later normal save cannot quit unexpectedly.
    let mut app = make_app(build_demo_song());
    app.lock().module.modified = true;
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseSave));
    assert!(!app.quit);
    assert!(app.pending_quit_after_save);
    assert!(matches!(app.dialog, Some(Dialog::File(ref st)) if st.mode == FileMode::SaveModule));
    // Closing again while the save dialog is open keeps it alive.
    assert!(app.handle_window_close_request());
    assert!(app.pending_quit_after_save);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(!app.pending_quit_after_save);
    assert!(!app.quit);
    assert!(app.module_modified());

    // Save through the file dialog commits and then exits. The untitled demo
    // song is lossy as XM, so the project save follows; cancelling it keeps
    // the app open, completing it exits.
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseSave));
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.dir = dir.clone();
        st.filename = "quit_untitled.xm".into();
        st.filename_cursor = st.filename.chars().count();
    } else {
        panic!("expected save file dialog");
    }
    assert!(click_spot(&mut app, Action::FileConfirm));
    assert!(dir.join("quit_untitled.xm").exists());
    assert!(!app.quit);
    assert!(app.pending_quit_after_save);
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        assert_eq!(st.mode, FileMode::SaveProject);
        st.dir = dir.clone();
        st.filename = "quit_untitled.loomtrak".into();
        st.filename_cursor = st.filename.chars().count();
    } else {
        panic!("expected save project file dialog after the lossy XM save");
    }
    assert!(click_spot(&mut app, Action::FileConfirm));
    assert!(app.quit);
    assert!(!app.pending_quit_after_save);
    assert!(!app.module_modified());
    assert!(dir.join("quit_untitled.loomtrak").exists());
}

#[test]
fn new_module_and_folder_navigation_reset_popups_and_skip_unreadable_songs() {
    let dir = temp_dir("nav_reset");
    // Three songs in name order; the middle one is not a loadable module.
    loomtrak::save_module(&dir.join("a_song.xm"), &build_demo_song()).unwrap();
    std::fs::write(dir.join("b_broken.xm"), b"not a module at all").unwrap();
    loomtrak::save_module(&dir.join("c_song.xm"), &build_demo_song()).unwrap();

    // Ctrl+N on a song with an open GRID palette popup and pattern menu.
    let mut app = make_app(build_demo_song());
    app.grid_palette_popup = Some(GridPalettePopup {
        x: 10,
        y: 10,
        hover: None,
    });
    app.pattern_menu_open = true;
    app.pattern_menu_marks.push(0);
    app.num_edit = None;
    app.selected_field = Some(NumField::SmpVolume);
    app.push_module_undo("edit");
    assert!(app.can_undo());
    app.new_module();
    assert!(
        app.grid_palette_popup.is_none(),
        "Ctrl+N must close the GRID palette popup"
    );
    assert!(app.grid_note_picker.is_none());
    assert!(!app.pattern_menu_open, "Ctrl+N must close the pattern menu");
    assert!(app.pattern_menu_marks.is_empty());
    assert!(app.selected_field.is_none());
    assert!(!app.can_undo());
    assert!(app.dialog.is_none());

    // Folder navigation must step past a song that fails to load.
    let mut m = build_demo_song();
    m.path = Some(dir.join("a_song.xm"));
    let mut app = make_app(m);
    app.refresh_song_folder_nav();
    assert_eq!(app.song_folder_nav, Some((0, 3)));
    app.song_step(1);
    // a_song is unmodified, so b_broken is opened directly and fails.
    assert!(
        matches!(app.dialog, Some(Dialog::Message { ref title, .. }) if title == "Load failed")
    );
    assert_eq!(
        app.lock().module.path.as_deref(),
        Some(dir.join("a_song.xm").as_path())
    );
    app.dialog = None;
    // Without the fix this would retry b_broken forever.
    app.song_step(1);
    assert!(
        app.dialog.is_none(),
        "third song must load after skipping the broken one"
    );
    assert_eq!(
        app.lock().module.path.as_deref(),
        Some(dir.join("c_song.xm").as_path())
    );
    assert!(
        app.folder_nav_anchor.is_none(),
        "a successful load clears the navigation anchor"
    );
    // Wraps around from the last song to the first.
    app.song_step(1);
    assert_eq!(
        app.lock().module.path.as_deref(),
        Some(dir.join("a_song.xm").as_path())
    );
    // Backwards navigation skips it as well.
    app.song_step(-1);
    assert_eq!(
        app.lock().module.path.as_deref(),
        Some(dir.join("c_song.xm").as_path())
    );
    app.song_step(-1);
    assert!(
        matches!(app.dialog, Some(Dialog::Message { ref title, .. }) if title == "Load failed")
    );
    app.dialog = None;
    app.song_step(-1);
    assert_eq!(
        app.lock().module.path.as_deref(),
        Some(dir.join("a_song.xm").as_path())
    );
}

#[test]
fn open_dialog_lists_and_loads_s3m_and_it() {
    let dir = temp_dir("s3m_it_open");
    std::fs::write(dir.join("tiny.s3m"), tiny_s3m()).unwrap();
    std::fs::write(dir.join("other.IT"), b"IMPM").unwrap();
    std::fs::write(dir.join("notes.txt"), b"x").unwrap();
    let mut app = make_app(build_demo_song());
    app.last_dir = dir.clone();
    app.open_file_browser(FileMode::OpenModule);
    let names: Vec<String> = match &app.dialog {
        Some(Dialog::File(st)) => st.entries.iter().map(|e| e.name.clone()).collect(),
        _ => panic!("expected open dialog"),
    };
    assert!(names.contains(&"tiny.s3m".to_string()), "{names:?}");
    assert!(names.contains(&"other.IT".to_string()), "{names:?}");
    assert!(!names.contains(&"notes.txt".to_string()), "{names:?}");
    app.dialog = None;

    let path = dir.join("tiny.s3m");
    app.load_module_from(&path);
    assert!(app.dialog.is_none(), "load failed: {:?}", app.dialog);
    {
        let eng = app.engine.lock().unwrap();
        assert_eq!(eng.module.name, "Tiny");
        assert_eq!(eng.module.tracker, "S3M import");
        assert_eq!(eng.module.channels, 2);
        assert_eq!(eng.module.patterns[0].get(0, 0, 2).note, 49);
        assert_eq!(eng.module.instruments[0].samples[0].data.frames(), 32);
        assert_eq!(eng.module.path.as_deref(), Some(path.as_path()));
    }
    // Song Info shows the source format.
    assert!(render::source_format_label(&app.engine.lock().unwrap().module).contains("S3M"));

    // A corrupt IT shows an error dialog instead of loading.
    app.load_module_from(&dir.join("other.IT"));
    assert!(matches!(
        app.dialog,
        Some(Dialog::Message { error: true, .. })
    ));
    app.dialog = None;

    // Quick save must not overwrite the .s3m with XM data: it opens Save XM
    // with <stem>.xm in the source folder instead.
    let before = std::fs::read(&path).unwrap();
    app.quick_save();
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::SaveModule);
            assert_eq!(st.filename, "tiny.xm");
            assert_eq!(st.dir, dir);
        }
        other => panic!("expected save dialog, got {other:?}"),
    }
    assert_eq!(std::fs::read(&path).unwrap(), before);
    app.handle_keys(&[Key::Enter], false, false);
    let xm_path = dir.join("tiny.xm");
    assert!(xm_path.exists());
    let back = loomtrak::xm::load_xm(&xm_path).unwrap();
    assert_eq!(back.name, "Tiny");
    assert_eq!(back.patterns[0].get(0, 0, 2).note, 49);
    // Now the song lives in an XM file, so quick save writes in place.
    assert_eq!(
        app.engine.lock().unwrap().module.path.as_deref(),
        Some(xm_path.as_path())
    );
    app.quick_save();
    assert!(app.dialog.is_none());
}

#[test]
fn song_folder_navigation_cycles_wraps_and_prompts() {
    let dir = temp_dir("folder_nav");
    write_test_xm(&dir.join("b.xm"), "Song B");
    write_test_xm(&dir.join("a.xm"), "Song A");
    write_test_xm(&dir.join("c.xm"), "Song C");
    std::fs::write(dir.join("notes.txt"), b"ignore").unwrap();
    std::fs::create_dir(dir.join("sub")).unwrap();
    write_test_xm(&dir.join("sub").join("d.xm"), "Song D");

    let mut app = make_app(build_demo_song());
    app.load_module_from(&dir.join("b.xm"));
    assert_eq!(app.lock().module.name, "Song B");
    assert_eq!(app.song_folder_nav, Some((1, 3)));
    assert!(app.status_message().unwrap_or("").contains("2/3 in folder"));

    // Wrap around: next -> C, next -> A, prev -> C.
    app.execute_action(Action::SongNext);
    assert_eq!(app.lock().module.name, "Song C");
    assert_eq!(app.song_folder_nav, Some((2, 3)));
    app.execute_action(Action::SongNext);
    assert_eq!(app.lock().module.name, "Song A");
    assert_eq!(app.song_folder_nav, Some((0, 3)));
    app.execute_action(Action::SongPrev);
    assert_eq!(app.lock().module.name, "Song C");

    // Keyboard shortcuts work globally (Ctrl+PageUp/PageDown).
    app.handle_keys(&[Key::PageDown], false, true);
    assert_eq!(app.lock().module.name, "Song A");
    app.handle_keys(&[Key::PageUp], false, true);
    assert_eq!(app.lock().module.name, "Song C");

    // Top-bar arrows exist with multiple songs and browse the folder.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::SongPrev));
    assert!(spots.iter().any(|h| h.action == Action::SongNext));
    assert!(click_spot(&mut app, Action::SongNext));
    assert_eq!(app.lock().module.name, "Song A");
    assert!(click_spot(&mut app, Action::SongPrev));
    assert_eq!(app.lock().module.name, "Song C");

    // Unsaved changes prompt before switching; Enter confirms and loads next.
    {
        let mut eng = app.lock();
        eng.module.modified = true;
    }
    app.execute_action(Action::SongNext);
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.name, "Song A");
    assert!(app.dialog.is_none());

    // A folder with one module has no arrows and reports no siblings.
    let single = temp_dir("folder_nav_single");
    write_test_xm(&single.join("only.xm"), "Only Song");
    app.load_module_from(&single.join("only.xm"));
    assert_eq!(app.song_folder_nav, Some((0, 1)));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(!spots.iter().any(|h| h.action == Action::SongPrev));
    assert!(!spots.iter().any(|h| h.action == Action::SongNext));
    app.execute_action(Action::SongNext);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("No other songs"));
    assert_eq!(app.lock().module.name, "Only Song");
}

#[test]
fn song_info_folder_row_and_prev_next_buttons() {
    let dir = temp_dir("folder_nav_info");
    write_test_xm(&dir.join("one.xm"), "First");
    write_test_xm(&dir.join("two.xm"), "Second");
    let mut app = make_app(build_demo_song());

    // Without a loaded file, browsing is a friendly no-op.
    app.execute_action(Action::SongNext);
    assert!(app.status_message().unwrap_or("").contains("No song file"));

    app.load_module_from(&dir.join("one.xm"));
    app.execute_action(Action::SongInfo);
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::SongPrev));
    assert!(spots.iter().any(|h| h.action == Action::SongNext));
    assert!(click_spot(&mut app, Action::SongNext));
    assert_eq!(app.lock().module.name, "Second");
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));

    // Ctrl+PgUp/PgDn also work while Song Info is open.
    app.handle_keys(&[Key::PageDown], false, true);
    assert_eq!(app.lock().module.name, "First");
    app.handle_keys(&[Key::PageUp], false, true);
    assert_eq!(app.lock().module.name, "Second");
}

#[test]
fn song_folder_navigation_autoplays_while_playing() {
    let dir = temp_dir("folder_nav_play");
    write_test_xm(&dir.join("a.xm"), "Player A");
    write_test_xm(&dir.join("b.xm"), "Player B");
    let mut app = make_app(build_demo_song());
    app.load_module_from(&dir.join("a.xm"));

    // Stopped -> next loads stopped.
    app.execute_action(Action::SongNext);
    assert_eq!(app.lock().module.name, "Player B");
    assert!(!app.lock().playing);

    // Playing a song -> next loads and plays the new song from order 0.
    app.execute_action(Action::PlaySong);
    assert!(app.lock().playing);
    app.execute_action(Action::SongNext); // wraps to A
    assert_eq!(app.lock().module.name, "Player A");
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert_eq!(eng.song_pos, 0);
        assert_eq!(eng.row, 0);
    }

    // Pattern-loop mode is preserved, and the unsaved prompt still works.
    app.execute_action(Action::PlayPattern);
    assert_eq!(app.lock().mode, loomtrak::engine::PlayMode::Pattern);
    {
        let mut eng = app.lock();
        eng.module.modified = true;
    }
    app.execute_action(Action::SongNext); // confirm first
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.name, "Player B");
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
    }

    // Paused playback does not auto-play the next song.
    app.execute_action(Action::PauseResume);
    assert!(app.lock().paused);
    app.execute_action(Action::SongNext); // wraps to A
    assert_eq!(app.lock().module.name, "Player A");
    assert!(!app.lock().playing);
}

#[test]
fn song_title_opens_folder_song_list_and_loads_on_click() {
    let dir = temp_dir("song_list");
    write_test_xm(&dir.join("b.xm"), "List B");
    write_test_xm(&dir.join("a.xm"), "List A");
    write_test_xm(&dir.join("c.xm"), "List C");
    std::fs::write(dir.join("readme.txt"), b"ignore").unwrap();
    let mut app = make_app(build_demo_song());
    app.load_module_from(&dir.join("a.xm"));

    // Top-bar title hotspot opens the folder picker with the current song selected.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::SongList));
    assert!(click_spot(&mut app, Action::SongList));
    match &app.dialog {
        Some(Dialog::SongList(st)) => {
            assert_eq!(st.entries.len(), 3);
            assert_eq!(
                st.names,
                vec!["a.xm".to_string(), "b.xm".to_string(), "c.xm".to_string()]
            );
            assert_eq!(st.current, Some(0));
            assert_eq!(st.selected, 0);
        }
        other => panic!("expected song list, got {other:?}"),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::SongListOpen(0)));
    assert!(spots.iter().any(|h| h.action == Action::SongListOpen(1)));
    assert!(spots.iter().any(|h| h.action == Action::SongListOpen(2)));
    assert!(spots.iter().any(|h| h.action == Action::SongListInfo));
    assert!(spots.iter().any(|h| h.action == Action::SongListClose));
    for action in [
        Action::SongListOpenFile,
        Action::SongListImportSid,
        Action::SongListNew,
        Action::SongListSave,
        Action::SongListSaveAs,
        Action::SongListSaveProject,
        Action::SongListExportWav,
        Action::SongListExportMod,
        Action::SongListExportPatternWav,
    ] {
        assert!(
            spots.iter().any(|h| h.action == action),
            "missing title/dialog action {action:?}"
        );
    }

    // Click a row to load it immediately (dialog closes).
    assert!(click_spot(&mut app, Action::SongListOpen(2)));
    assert_eq!(app.lock().module.name, "List C");
    assert!(app.dialog.is_none());
    assert_eq!(app.song_folder_nav, Some((2, 3)));

    // Keyboard: Up then Enter loads the previous row.
    app.execute_action(Action::SongList);
    app.handle_keys(&[Key::Up], false, false);
    match &app.dialog {
        Some(Dialog::SongList(st)) => assert_eq!((st.selected, st.current), (1, Some(2))),
        other => panic!("expected song list, got {other:?}"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.name, "List B");
    assert!(app.dialog.is_none());

    // Picker browsing keeps playing if music was playing.
    app.execute_action(Action::PlaySong);
    assert!(app.lock().playing);
    app.execute_action(Action::SongList);
    assert!(click_spot(&mut app, Action::SongListOpen(0)));
    assert_eq!(app.lock().module.name, "List A");
    assert!(app.lock().playing);
    assert_eq!(app.lock().mode, loomtrak::engine::PlayMode::Song);

    // Unsaved changes prompt before opening another-row selection.
    {
        let mut eng = app.lock();
        eng.module.modified = true;
    }
    app.execute_action(Action::SongList);
    assert!(click_spot(&mut app, Action::SongListOpen(1)));
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.name, "List B");
    assert!(app.lock().playing);

    // Clicking the loaded row just closes the picker (no reload, no prompt).
    {
        let mut eng = app.lock();
        eng.module.modified = true;
    }
    app.execute_action(Action::SongList);
    assert!(click_spot(&mut app, Action::SongListOpen(1)));
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.name, "List B");
    assert!(app.lock().module.modified);

    // Song Info stays available from the picker (INFO button or I key).
    app.execute_action(Action::SongList);
    assert!(click_spot(&mut app, Action::SongListInfo));
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));
    app.dialog = None;
    app.execute_action(Action::SongList);
    app.handle_keys(&[Key::I], false, false);
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));
    app.dialog = None;

    // Esc closes the dialog.
    app.execute_action(Action::SongList);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // OPEN... browses for any supported module/project.
    assert!(click_spot(&mut app, Action::SongList));
    assert!(click_spot(&mut app, Action::SongListOpenFile));
    assert!(matches!(
        &app.dialog,
        Some(Dialog::File(st)) if st.mode == FileMode::OpenModule
    ));
    app.handle_keys(&[Key::Escape], false, false);

    // Song actions: SAVE quick-saves the current path and closes the dialog.
    app.lock().module.modified = true;
    assert!(click_spot(&mut app, Action::SongList));
    assert!(click_spot(&mut app, Action::SongListSave));
    assert!(app.dialog.is_none());
    assert!(!app.lock().module.modified);
    assert!(app.status_message().unwrap_or("").contains("Saved"));

    // SAVE AS XM and SAVE PROJECT open their file browsers.
    assert!(click_spot(&mut app, Action::SongList));
    assert!(click_spot(&mut app, Action::SongListSaveAs));
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::SaveModule);
            assert!(st.filename.ends_with(".xm"));
        }
        other => panic!("expected Save XM dialog, got {other:?}"),
    }
    // Save/Export dialogs can switch to loading in the same dialog (button/F9).
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::FileSwitchLoad));
    assert!(click_spot(&mut app, Action::FileSwitchLoad));
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::OpenModule);
            assert!(st.filename.is_empty());
            assert!(!st.filename_focus);
            assert!(st.entries.iter().any(|e| e.name == "a.xm" && !e.is_dir));
        }
        other => panic!("expected switched Open dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(click_spot(&mut app, Action::SongList));
    assert!(click_spot(&mut app, Action::SongListSaveProject));
    assert!(matches!(
        &app.dialog,
        Some(Dialog::File(st)) if st.mode == FileMode::SaveProject
    ));
    app.handle_keys(&[Key::F9], false, false);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::File(st)) if st.mode == FileMode::OpenModule
    ));
    app.handle_keys(&[Key::Escape], false, false);

    // Export shortcuts open the matching file browsers.
    for (key, mode) in [
        (Key::W, FileMode::ExportWav),
        (Key::M, FileMode::ExportMod),
        (Key::T, FileMode::ExportPatternWav),
    ] {
        app.execute_action(Action::SongList);
        app.handle_keys(&[key], false, false);
        match &app.dialog {
            Some(Dialog::File(st)) => assert_eq!(st.mode, mode),
            other => panic!("expected export dialog for {mode:?}, got {other:?}"),
        }
        app.handle_keys(&[Key::Escape], false, false);
    }

    // NEW SONG asks before discarding modified work, then starts fresh.
    app.lock().module.modified = true;
    app.execute_action(Action::SongList);
    assert!(click_spot(&mut app, Action::SongListNew));
    match &app.dialog {
        Some(Dialog::Confirm {
            action: ConfirmAction::NewModule,
            ..
        }) => {}
        other => panic!("expected New module confirmation, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert_eq!(app.lock().module.name, "List B");

    // Unsaved modules keep loading options: the last folder's song list plus
    // OPEN... for browsing any module/project.
    let mut unsaved = make_app(Module::new(4));
    unsaved.last_dir = dir.clone();
    assert!(click_spot(&mut unsaved, Action::SongList));
    match &unsaved.dialog {
        Some(Dialog::SongList(st)) => {
            assert_eq!(st.entries.len(), 3);
            assert!(st.current.is_none());
        }
        other => panic!("expected song dialog for unsaved module, got {other:?}"),
    }
    let (_, spots) = {
        let eng = unsaved.lock();
        render::render(&unsaved, &eng)
    };
    for action in [
        Action::SongListOpen(0),
        Action::SongListOpenFile,
        Action::SongListNew,
        Action::SongListSave,
        Action::SongListSaveAs,
        Action::SongListSaveProject,
        Action::SongListExportWav,
        Action::SongListExportMod,
        Action::SongListExportPatternWav,
    ] {
        assert!(spots.iter().any(|h| h.action == action));
    }
    assert!(click_spot(&mut unsaved, Action::SongListOpenFile));
    assert!(matches!(
        &unsaved.dialog,
        Some(Dialog::File(st)) if st.mode == FileMode::OpenModule
    ));
    unsaved.handle_keys(&[Key::Escape], false, false);
    // SAVE on an unsaved module opens the Save XM browser with a default name.
    assert!(click_spot(&mut unsaved, Action::SongList));
    assert!(click_spot(&mut unsaved, Action::SongListSave));
    match &unsaved.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::SaveModule);
            assert!(st.filename.ends_with(".xm"));
        }
        other => panic!("expected Save XM dialog, got {other:?}"),
    }
    unsaved.handle_keys(&[Key::Escape], false, false);
    // NEW SONG on an unmodified module starts a fresh 4-channel module.
    assert!(click_spot(&mut unsaved, Action::SongList));
    assert!(click_spot(&mut unsaved, Action::SongListNew));
    assert!(unsaved.dialog.is_none());
    assert_eq!(unsaved.lock().module.channels, 4);
    assert!(unsaved.status_message().unwrap_or("").contains("New empty"));
}

#[test]
fn song_list_scrollbar_drags_and_jumps_after_opening_deep_file() {
    let dir = temp_dir("song_list_scrollbar");
    let total = 40usize;
    for i in 0..total {
        let path = dir.join(format!("song_{i:02}.xm"));
        if i == 30 {
            write_test_xm(&path, "Deep Song");
        } else {
            std::fs::write(&path, b"placeholder").unwrap();
        }
    }
    let mut app = make_app(Module::new(4));
    app.load_module_from(&dir.join("song_30.xm"));
    app.execute_action(Action::SongList);
    match &app.dialog {
        Some(Dialog::SongList(st)) => {
            assert_eq!(st.entries.len(), total);
            assert_eq!(st.current, Some(30));
            assert_eq!((st.selected, st.scroll), (30, 19));
        }
        other => panic!("expected song list, got {other:?}"),
    }

    // The wheel moves the selection and the viewport together.
    app.handle_mouse(480, 270, false, false, Some((0.0, -1.0)));
    match &app.dialog {
        Some(Dialog::SongList(st)) => assert_eq!((st.selected, st.scroll), (31, 20)),
        other => panic!("expected song list, got {other:?}"),
    }

    // The scrollbar track responds to clicks (jump near the bottom).
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let (sx, sy, sw, sh) = loomtrak::ui::layout::song_list_scrollbar_rect();
    let visible = loomtrak::ui::layout::SONG_LIST_VISIBLE;
    let x = sx + sw / 2;
    app.handle_mouse(x, sy + sh - 3, true, false, None);
    app.handle_mouse(x, sy + sh - 3, false, false, None);
    match &app.dialog {
        Some(Dialog::SongList(st)) => {
            assert_eq!(st.scroll, total - visible);
            assert!(
                st.selected >= st.scroll && st.selected < total,
                "selection stays inside the scrolled viewport: {} (scroll {})",
                st.selected,
                st.scroll
            );
        }
        other => panic!("expected song list, got {other:?}"),
    }

    // Dragging the thumb back to the top scrolls to the first page.
    let (thumb_top, _) = loomtrak::ui::layout::vscroll_thumb(
        sy,
        sh,
        total,
        visible,
        match &app.dialog {
            Some(Dialog::SongList(st)) => st.scroll,
            _ => 0,
        },
    );
    drag_scrollbar_down_up(&mut app, x, thumb_top + 2, sy + 2);
    match &app.dialog {
        Some(Dialog::SongList(st)) => {
            assert_eq!(st.scroll, 0);
            assert!(st.selected < visible);
        }
        other => panic!("expected song list, got {other:?}"),
    }
    assert_eq!(app.lock().module.name, "Deep Song");
}

#[test]
fn song_info_import_notes_dialog_shows_s3m_conversion_notes() {
    let dir = temp_dir("import_notes");
    std::fs::write(dir.join("tiny.s3m"), tiny_s3m()).unwrap();
    let mut app = make_app(build_demo_song());
    app.load_module_from(&dir.join("tiny.s3m"));
    assert!(
        !app.import_notes.is_empty(),
        "S3M import should keep conversion notes"
    );
    assert!(app.status_message().unwrap_or("").contains("import note"));
    assert!(render::source_format_label(&app.lock().module).contains("S3M"));

    // Use a long wrapped note so the dialog has something to scroll.
    app.import_notes = vec![
        "Adlib instrument kept as a named placeholder".to_string(),
        format!("Long conversion note: {}.", "detail ".repeat(1000).trim()),
    ];

    app.execute_action(Action::SongInfo);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::SongInfoNotes));
    assert!(click_spot(&mut app, Action::SongInfoNotes));
    match &app.dialog {
        Some(Dialog::ImportNotes(st)) => {
            assert_eq!(st.notes.len(), 2);
            assert_eq!(st.scroll, 0);
        }
        other => panic!("expected import notes dialog, got {other:?}"),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::ImportNotesClose));
    assert!(spots.iter().any(|h| h.action == Action::OpenContextHelp));

    // Keyboard scrolling, Home clamp, mouse wheel and Esc close.
    app.handle_keys(&[Key::PageDown], false, false);
    let after_page = match &app.dialog {
        Some(Dialog::ImportNotes(st)) => st.scroll,
        _ => panic!("expected import notes dialog"),
    };
    assert!(after_page > 0);
    app.handle_keys(&[Key::Down], false, false);
    match &app.dialog {
        Some(Dialog::ImportNotes(st)) => assert_eq!(st.scroll, after_page + 1),
        _ => panic!("expected import notes dialog"),
    }
    app.handle_keys(&[Key::Home], false, false);
    match &app.dialog {
        Some(Dialog::ImportNotes(st)) => assert_eq!(st.scroll, 0),
        _ => panic!("expected import notes dialog"),
    }
    app.handle_mouse(480, 270, false, false, Some((0.0, -1.0)));
    match &app.dialog {
        Some(Dialog::ImportNotes(st)) => assert!(st.scroll > 0),
        _ => panic!("expected import notes dialog"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // Native files without conversion notes show no NOTES button in Song Info.
    app.import_notes.clear();
    app.execute_action(Action::SongInfo);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(!spots.iter().any(|h| h.action == Action::SongInfoNotes));
}

#[test]
fn file_browser_typed_path_and_bookmarks() {
    let dir = temp_dir("filepath");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let song = sub.join("target.xm");
    let mut demo = build_demo_song();
    demo.name = "path song".into();
    loomtrak::save_module(&song, &demo).unwrap();
    let mut app = make_app(Module::new(8));
    app.last_dir = dir.clone();
    app.settings_path = Some(dir.join("settings"));
    app.open_file_browser(FileMode::OpenModule);

    // The DIR line is clickable and Ctrl+L starts editing the typed path.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::FileFocusLocation));
    assert!(click_spot(&mut app, Action::FileFocusLocation));
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert!(st.location_focus);
            assert!(!st.filename_focus);
            assert_eq!(st.location, dir.display().to_string());
        }
        other => panic!("expected file dialog, got {other:?}"),
    }
    // Editing keys work on the path field; Escape cancels without closing.
    app.handle_keys(&[Key::Left, Key::Backspace], false, false);
    app.handle_keys(&[Key::Escape], false, false);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert!(!st.location_focus);
            assert_eq!(
                st.location,
                dir.display().to_string(),
                "cancel restores the folder"
            );
            assert_eq!(st.dir, dir);
        }
        other => panic!("dialog must stay open, got {other:?}"),
    }

    // A relative folder path navigates; a file path selects and opens it.
    app.handle_keys(&[Key::L], false, true);
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.location_set("sub".into());
    }
    app.handle_keys(&[Key::Enter], false, false);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.dir, sub);
            assert!(!st.location_focus);
            assert!(st.entries.iter().any(|e| e.name == "target.xm"));
        }
        other => panic!("expected file dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::L], false, true);
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.location_set(song.display().to_string());
    }
    app.handle_keys(&[Key::Enter], false, false);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            let idx = st.selected;
            assert_eq!(st.entries[idx].name, "target.xm");
            assert!(!st.location_focus);
        }
        other => panic!("expected file dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.name, "path song");

    // A missing path reports an error and stays in the editor.
    app.open_file_browser(FileMode::OpenModule);
    app.handle_keys(&[Key::L], false, true);
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.location_set(dir.join("missing").display().to_string());
    }
    app.handle_keys(&[Key::Enter], false, false);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert!(st.location_focus);
            assert!(st.error.as_deref().unwrap_or("").contains("Not found"));
        }
        other => panic!("expected file dialog, got {other:?}"),
    }
    app.execute_action(Action::FileCancel);

    // Save dialog: a typed new file name in an existing folder fills the name.
    app.open_file_browser(FileMode::SaveModule);
    app.handle_keys(&[Key::L], false, true);
    let target = dir.join("typed_save.xm");
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.location_set(target.display().to_string());
    }
    app.handle_keys(&[Key::Enter], false, false);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.dir, dir);
            assert_eq!(st.filename, "typed_save.xm");
            assert!(!st.location_focus);
            assert!(st.filename_focus);
        }
        other => panic!("expected file dialog, got {other:?}"),
    }
    app.execute_action(Action::FileCancel);

    // Bookmarks: B toggles the current folder and persists it.
    app.last_dir = sub.clone();
    app.open_file_browser(FileMode::OpenModule);
    app.handle_keys(&[Key::B], false, false);
    assert_eq!(app.bookmarks, vec![sub.clone()]);
    let saved =
        loomtrak::ui::settings::Settings::load(app.settings_path.as_ref().unwrap()).unwrap();
    assert_eq!(saved.bookmarks, vec![sub.clone()]);
    // Navigating away and clicking the bookmark returns; the x removes it.
    app.file_enter_dir(dir.clone());
    assert!(click_spot(&mut app, Action::FileBookmarkGo(0)));
    match &app.dialog {
        Some(Dialog::File(st)) => assert_eq!(st.dir, sub),
        other => panic!("expected file dialog, got {other:?}"),
    }
    assert!(click_spot(&mut app, Action::FileBookmarkRemove(0)));
    assert!(app.bookmarks.is_empty());
    let saved = loomtrak::ui::settings::Settings::load(app.settings_path.as_ref().unwrap());
    assert!(saved.map(|s| s.bookmarks.is_empty()).unwrap_or(true));
    // Toggling again removes an existing bookmark.
    app.handle_keys(&[Key::B], false, false);
    app.handle_keys(&[Key::B], false, false);
    assert!(app.bookmarks.is_empty());
    app.execute_action(Action::FileCancel);
}

#[test]
fn file_browser_parent_navigation_from_relative_dir() {
    let mut app = make_app(Module::new(8));
    // Launching with a relative song path (or an old relative last_dir) must
    // not make ".." resolve to an empty path and blank the list.
    app.last_dir = std::path::PathBuf::from(".");
    app.open_file_browser(FileMode::OpenModule);
    let (dir, up_idx) = match &app.dialog {
        Some(Dialog::File(st)) => {
            assert!(
                st.dir.is_absolute(),
                "file browser must resolve relative dirs, got {:?}",
                st.dir
            );
            let idx = st
                .entries
                .iter()
                .position(|e| e.name == "..")
                .expect("parent entry");
            assert!(st.entries[idx].path.is_absolute());
            (st.dir.clone(), idx)
        }
        other => panic!("expected file dialog, got {other:?}"),
    };
    let parent = dir.parent().expect("cwd parent").to_path_buf();
    app.file_click_entry(up_idx);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.dir, parent);
            assert!(st.entries.iter().any(|e| e.name == ".."));
            assert!(!st.entries.is_empty());
        }
        other => panic!("expected file dialog, got {other:?}"),
    }
    // The Up button uses the same absolute parent resolution.
    if let Some(grandparent) = parent.parent() {
        app.execute_action(Action::FileUp);
        match &app.dialog {
            Some(Dialog::File(st)) => {
                assert_eq!(st.dir, grandparent);
                assert!(!st.entries.is_empty());
            }
            other => panic!("expected file dialog, got {other:?}"),
        }
    }
    app.execute_action(Action::FileCancel);
}
