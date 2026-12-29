//! Pattern editing, selection, clipboard, row tools and chord entry.

use super::*;

#[test]
fn pattern_note_entry_hex_editing_and_undo() {
    let mut app = make_app(Module::new(4));
    assert_eq!(app.octave, 4);
    assert!(!app.edit_mode, "JAZZ/audition is the safe default");
    app.handle_keys(&[Key::Space], false, true);
    assert!(app.edit_mode);
    // Z = C at the current octave -> C-4 (XM note byte 49).
    app.handle_keys(&[Key::Z], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, 0, 4);
        assert_eq!(cell.note, 49);
        assert_eq!(cell.instrument, 1);
        assert!(eng.module.modified);
    }
    assert_eq!(app.cursor_row, 1);
    // Q = upper-octave C -> C-5 (raw 61).
    app.handle_keys(&[Key::Q], false, false);
    {
        let eng = app.lock();
        assert_eq!(eng.module.patterns[0].get(1, 0, 4).note, 61);
    }
    assert_eq!(app.cursor_row, 2);
    // Undo twice, then redo once.
    app.handle_keys(&[Key::Z], false, true);
    app.handle_keys(&[Key::Z], false, true);
    {
        let eng = app.lock();
        assert_eq!(eng.module.patterns[0].get(0, 0, 4).note, 0);
        assert_eq!(eng.module.patterns[0].get(1, 0, 4).note, 0);
    }
    app.handle_keys(&[Key::Y], false, true);
    {
        let eng = app.lock();
        assert_eq!(eng.module.patterns[0].get(0, 0, 4).note, 49);
        assert_eq!(eng.module.patterns[0].get(1, 0, 4).note, 0);
    }

    // Move to row 0 and edit instrument / volume / effect columns.
    app.execute_action(Action::OrderSelect(0));
    app.cursor_row = 0;
    app.cursor_channel = 0;
    app.cursor_pos = 0;
    // Right -> instrument tens, type 0, then 5 -> instrument 5.
    app.handle_keys(&[Key::Right, Key::Key0, Key::Key5], false, false);
    // Right -> volume first char (cursor at low digit after typing? ensure exact).
    app.cursor_pos = 3;
    // Type '3' -> volume 0x30, then '7' -> 0x37 (55 decimal).
    app.handle_keys(&[Key::Key3, Key::Key7], false, false);
    app.cursor_pos = 5;
    // F 0 6 -> set speed 6.
    app.handle_keys(&[Key::F, Key::Key0, Key::Key6], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, 0, 4);
        assert_eq!(cell.instrument, 5);
        assert_eq!(cell.volume, 0x47);
        assert_eq!(cell.volume_label(), ['3', '7']);
        assert_eq!(cell.effect, FX_SET_SPEED);
        assert_eq!(cell.param, 0x06);
        assert_eq!(cell.effect_label(), ['F', '0', '6']);
    }
    // Volume command: move to first volume char and press D, then 2 => 0x62.
    app.cursor_pos = 3;
    app.handle_keys(&[Key::D, Key::NumPad2], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, 0, 4);
        assert_eq!(cell.volume, 0x62);
        assert_eq!(cell.volume_label(), ['D', '2']);
    }
    // Delete clears the cell.
    app.cursor_pos = 0;
    app.handle_keys(&[Key::Delete], false, false);
    {
        let eng = app.lock();
        assert!(eng.module.patterns[0].get(0, 0, 4).is_empty());
    }
}

#[test]
fn note_off_and_octave_and_edit_mode() {
    let mut app = make_app(Module::new(4));
    app.edit_mode = true;
    // Octave down to 3 then Z = C-3 (raw 37).
    app.handle_keys(&[Key::LeftBracket, Key::Z], false, false);
    {
        let eng = app.lock();
        assert_eq!(eng.module.patterns[0].get(0, 0, 4).note, 37);
    }
    // Note off writes NOTE_OFF and clears instrument.
    app.handle_keys(&[Key::Key1], false, false);
    {
        let eng = app.lock();
        let c = eng.module.patterns[0].get(1, 0, 4);
        assert_eq!(c.note, NOTE_OFF);
        assert_eq!(c.instrument, 0);
    }
    // Toggle edit mode off with Ctrl+Space; note keys must not write.
    app.handle_keys(&[Key::Space], false, true);
    assert!(!app.edit_mode);
    let before = app.lock().module.patterns[0].get(2, 0, 4);
    app.handle_keys(&[Key::Z], false, false);
    let after = app.lock().module.patterns[0].get(2, 0, 4);
    assert_eq!(before, after);
    assert_eq!(app.cursor_row, 2);
}

#[test]
fn copy_paste_block_while_paused_resumes_from_clicked_row() {
    fn copy_pause_module() -> Module {
        let mut m = Module::new(2);
        m.channels = 2;
        m.speed = 6;
        m.bpm = 250;
        m.orders = vec![0];
        m.patterns[0] = Pattern::new(16, 2);
        let mut ins = Instrument::default();
        ins.name = "DC".into();
        ins.sample_map = [0; 96];
        ins.samples.push(Sample {
            name: "dc".into(),
            data: vec![0.5; 64].into(),
            volume: 64,
            panning: 128,
            loop_start: 0,
            loop_length: 64,
            loop_type: LoopType::Forward,
            bits: 16,
            ..Sample::default()
        });
        m.instruments[0] = ins;
        for row in [0usize, 1, 4, 5] {
            m.patterns[0].set(
                row,
                0,
                2,
                Cell {
                    note: 49,
                    instrument: 1,
                    ..Cell::default()
                },
            );
        }
        m
    }
    let x_at = |ch: usize| PAT_GUTTER + ch as i32 * loomtrak::ui::layout::PAT_CELL_W + 10;
    let y_at = |row: usize| PAT_ROWS_Y + row as i32 * loomtrak::ui::layout::PAT_ROW_H + 4;
    let start_paused = |app: &mut App| {
        app.screen = Screen::Pattern;
        app.scroll_row = 0;
        app.scroll_channel = 0;
        app.handle_keys(&[Key::Space], false, false);
        let mut buf = vec![0.0f32; 2 * 1024];
        for _ in 0..6 {
            app.lock().render(&mut buf);
        }
        app.handle_keys(&[Key::Space], false, false);
        let eng = app.lock();
        assert!(eng.playing && eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert!(eng.row > 0, "playback should advance before pausing");
        (
            eng.mode,
            eng.song_pos,
            eng.pattern_index,
            eng.row,
            eng.tick,
            eng.total_ticks,
            eng.elapsed_seconds,
        )
    };
    let drag_copy_and_paste = |app: &mut App| {
        app.handle_mouse(x_at(0), y_at(0), true, false, None);
        app.handle_mouse(x_at(0), y_at(1), true, false, None);
        app.handle_mouse(x_at(0), y_at(1), false, false, None);
        assert!(app.lock().row_preview_active(), "click audition started");
        app.handle_keys(&[Key::C], false, true);
        assert!(app.pattern_clip.is_some());
        app.handle_mouse(x_at(0), y_at(4), true, false, None);
        app.handle_mouse(x_at(0), y_at(4), false, false, None);
        app.handle_keys(&[Key::V], false, true);
        assert_eq!(app.lock().module.patterns[0].get(4, 0, 2).note, 49);
        assert!(
            app.lock().row_preview_active(),
            "the destination click keeps auditioning"
        );
    };

    // Space pressed while the selection audition is still sounding: the
    // audition is dismissed and the paused transport resumes from the last
    // clicked row (row 4), not the row that was originally paused.
    let mut app = make_app(copy_pause_module());
    let saved = start_paused(&mut app);
    drag_copy_and_paste(&mut app);
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused, "Space resumes playback");
        assert!(!eng.row_preview_active());
        assert_eq!(eng.mode, saved.0);
        assert_eq!(eng.song_pos, saved.1);
        assert_eq!(eng.pattern_index, saved.2);
        assert_eq!(eng.row, 4);
        assert_eq!(eng.tick, 0);
        assert!(eng.total_ticks > saved.5, "tick zero ran for the seek row");
        assert_eq!(eng.elapsed_seconds, saved.6);
    }
    app.execute_action(Action::Stop);

    // Let the audition expire on its own: the paused transport is restored
    // at the clicked row, and the next Space resumes from there.
    let mut app = make_app(copy_pause_module());
    let saved = start_paused(&mut app);
    drag_copy_and_paste(&mut app);
    let mut buf = vec![0.0f32; 2 * 1024];
    let mut guard = 0;
    while app.lock().row_preview_active() {
        app.lock().render(&mut buf);
        guard += 1;
        assert!(guard < 200, "click audition should auto-expire");
    }
    app.update_pattern_preview();
    assert!(!app.pattern_preview_active);
    {
        let eng = app.lock();
        assert!(
            eng.playing && eng.paused,
            "paused state restored after audition"
        );
        assert_eq!(eng.mode, saved.0);
        assert_eq!(eng.song_pos, saved.1);
        assert_eq!(eng.pattern_index, saved.2);
        assert_eq!(eng.row, 4);
        assert_eq!(eng.tick, 0);
        assert!(eng.total_ticks > saved.5);
        assert_eq!(eng.elapsed_seconds, saved.6);
    }
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, saved.0);
        assert_eq!(eng.song_pos, saved.1);
        assert_eq!(eng.pattern_index, saved.2);
        assert_eq!(eng.row, 4);
        assert_eq!(eng.tick, 0);
        assert_eq!(eng.elapsed_seconds, saved.6);
    }
    app.execute_action(Action::Stop);
}

#[test]
fn paused_row_selection_moves_unpause_position() {
    fn pause_module() -> Module {
        let mut m = Module::new(2);
        m.channels = 2;
        m.speed = 1;
        m.bpm = 250;
        m.orders = vec![0];
        m.patterns[0] = Pattern::new(16, 2);
        let mut ins = Instrument::default();
        ins.name = "DC".into();
        ins.sample_map = [0; 96];
        ins.samples.push(Sample {
            name: "dc".into(),
            data: vec![0.5; 64].into(),
            volume: 64,
            panning: 128,
            loop_start: 0,
            loop_length: 64,
            loop_type: LoopType::Forward,
            bits: 16,
            ..Sample::default()
        });
        m.instruments[0] = ins;
        for row in [0usize, 2, 4, 8] {
            m.patterns[0].set(
                row,
                0,
                2,
                Cell {
                    note: 49,
                    instrument: 1,
                    ..Cell::default()
                },
            );
        }
        m
    }
    let x_at = |ch: usize| PAT_GUTTER + ch as i32 * loomtrak::ui::layout::PAT_CELL_W + 10;
    let y_at = |row: usize| PAT_ROWS_Y + row as i32 * loomtrak::ui::layout::PAT_ROW_H + 4;
    let start_paused = |app: &mut App| {
        app.screen = Screen::Pattern;
        app.scroll_row = 0;
        app.scroll_channel = 0;
        app.cursor_row = 0;
        app.cursor_channel = 0;
        app.handle_keys(&[Key::Space], false, false);
        // 1024 frames at speed 1 / 250 BPM lands inside row 2.
        let mut buf = vec![0.0f32; 2 * 1024];
        app.lock().render(&mut buf);
        app.handle_keys(&[Key::Space], false, false);
        let eng = app.lock();
        assert!(eng.playing && eng.paused);
        assert!(eng.row > 0);
        eng.elapsed_seconds
    };
    let click = |app: &mut App, ch: usize, row: usize| {
        app.handle_mouse(x_at(ch), y_at(row), true, false, None);
        app.handle_mouse(x_at(ch), y_at(row), false, false, None);
    };

    // Clicking a note row while paused: Space during the audition resumes at
    // that row from tick zero.
    let mut app = make_app(pause_module());
    let elapsed = start_paused(&mut app);
    click(&mut app, 0, 8);
    assert!(app.lock().row_preview_active());
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!((eng.row, eng.tick), (8, 0));
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert_eq!(eng.elapsed_seconds, elapsed);
    }
    app.execute_action(Action::Stop);

    // Clicking an empty row while paused moves the paused position too, and
    // clicking another row while a preview is playing replaces the resume row.
    let mut app = make_app(pause_module());
    start_paused(&mut app);
    click(&mut app, 0, 4);
    assert!(app.lock().row_preview_active());
    click(&mut app, 0, 12); // empty cell stops the audition but keeps the seek
    assert!(!app.pattern_preview_active);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.paused);
        assert_eq!((eng.row, eng.tick), (12, 0));
    }
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!((eng.row, eng.tick), (12, 0));
    }
    app.execute_action(Action::Stop);

    // Cursor movement with the keyboard follows the same rule.
    let mut app = make_app(pause_module());
    start_paused(&mut app);
    app.cursor_row = 0;
    app.handle_keys(&[Key::Down], false, false); // row 1 (empty)
    app.handle_keys(&[Key::Down], false, false); // row 2 (note)
    app.handle_keys(&[Key::Down], false, false); // row 3 (empty)
    {
        let eng = app.lock();
        assert!(eng.playing && eng.paused);
        assert_eq!((eng.row, eng.tick), (3, 0));
    }
    app.handle_keys(&[Key::Space], false, false);
    assert_eq!(app.lock().row, 3);
    app.execute_action(Action::Stop);

    // Clicking the row-number gutter also moves the paused position.
    let mut app = make_app(pause_module());
    start_paused(&mut app);
    let gutter_x = PAT_GUTTER / 2;
    app.handle_mouse(gutter_x, y_at(6), true, false, None);
    app.handle_mouse(gutter_x, y_at(6), false, false, None);
    assert_eq!(app.cursor_row, 6);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.paused);
        assert_eq!((eng.row, eng.tick), (6, 0));
    }
    app.handle_keys(&[Key::Space], false, false);
    assert_eq!(app.lock().row, 6);
    app.execute_action(Action::Stop);
}

#[test]
fn new_pattern_opens_in_pattern_editor() {
    let mut app = make_app(build_demo_song());
    app.selected_order = 0;

    // From Orders, New Pat switches to Pattern and shows the new pattern.
    app.screen = Screen::Orders;
    let new_idx = app.lock().module.patterns.len();
    app.execute_action(Action::NewPattern);
    assert_eq!(app.screen, Screen::Pattern);
    assert_eq!(app.selected_order, 1);
    assert_eq!(app.pattern_edit, None);
    assert_eq!(app.lock().module.orders[1] as usize, new_idx);
    {
        let eng = app.lock();
        assert_eq!(app.current_pattern_index(&eng.module), new_idx);
    }

    // From another editor screen too (e.g. Instrument with deck N).
    app.screen = Screen::Instrument;
    let new_idx = app.lock().module.patterns.len();
    app.execute_action(Action::NewPattern);
    assert_eq!(app.screen, Screen::Pattern);
    assert_eq!(app.pattern_edit, None);
    {
        let eng = app.lock();
        assert_eq!(app.current_pattern_index(&eng.module), new_idx);
    }

    // Creating one while a detached (unreferenced) pattern is open replaces
    // the detached target with the newly created pattern/order.
    app.pattern_edit = Some(0);
    let new_idx = app.lock().module.patterns.len();
    app.execute_action(Action::NewPattern);
    assert_eq!(app.pattern_edit, None);
    {
        let eng = app.lock();
        assert_eq!(app.current_pattern_index(&eng.module), new_idx);
    }

    // When the order list is full the pattern is detached but still opened.
    let mut m = Module::new(2);
    m.patterns.clear();
    m.patterns.push(Pattern::new(16, m.channels));
    m.orders = vec![0; MAX_ORDERS];
    let mut app = make_app(m);
    app.screen = Screen::Orders;
    app.selected_order = 0;
    app.execute_action(Action::NewPattern);
    assert_eq!(app.screen, Screen::Pattern);
    assert_eq!(app.lock().module.patterns.len(), 2);
    assert_eq!(app.lock().module.orders.len(), MAX_ORDERS);
    assert_eq!(app.pattern_edit, Some(1));
    {
        let eng = app.lock();
        assert_eq!(app.current_pattern_index(&eng.module), 1);
    }
}

#[test]
fn numeric_field_typing_and_prompt_rename() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Sample;
    // Sample numeric fields live in the PARAMS inspector tab.
    assert!(click_spot(&mut app, Action::SampleTab(2)));
    // Click the volume field hotspot via render lookup.
    assert!(click_spot(
        &mut app,
        Action::NumFieldSelect(NumField::SmpVolume)
    ));
    assert_eq!(app.selected_field, Some(NumField::SmpVolume));
    // Typing "48" sets volume 48.
    app.handle_keys(&[Key::Key4, Key::Key8], false, false);
    assert_eq!(app.lock().module.instruments[0].samples[0].volume, 48);
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.selected_field.is_none());
    // Rename via prompt.
    app.execute_action(Action::RenameSample);
    assert!(matches!(app.dialog, Some(Dialog::Prompt { .. })));
    app.handle_keys(
        &[
            Key::Backspace,
            Key::Backspace,
            Key::Backspace,
            Key::Backspace,
        ],
        false,
        false,
    );
    app.handle_keys(&[Key::B, Key::Key1, Key::Key2], false, false);
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.instruments[0].samples[0].name, "b12");
    // Prompt cancel leaves name unchanged.
    app.execute_action(Action::RenameInstrument);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.instruments[0].name, "Kick");
}

#[test]
fn pattern_view_follows_playing_order_and_row() {
    let mut m = Module::new(2);
    m.channels = 2;
    m.speed = 1;
    m.bpm = 250;
    m.patterns[0].resize_rows(64, 2);
    m.patterns.push(Pattern::new(64, 2));
    m.orders = vec![0, 1];
    // 50000 Hz at 250 BPM and speed 1 => exactly 500 frames per tick.
    let engine = Arc::new(Mutex::new(Engine::new(m, 50000)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.screen = Screen::Pattern;
    app.selected_order = 1;
    app.cursor_row = 10;
    app.scroll_row = 5;

    app.execute_action(Action::PlaySong);
    app.update_playback_follow();
    assert_eq!(
        app.selected_order, 0,
        "view should jump to the playing order"
    );
    assert_eq!(app.scroll_row, 0);
    assert_eq!(
        app.pattern_view_top, -17,
        "centered follow places row 0 at the center slot"
    );

    // Advance 25 ticks (row 25 of pattern 0) and follow.
    {
        let mut buf = vec![0.0f32; 2 * (25 * 500 + 1)];
        app.lock().render(&mut buf);
    }
    app.update_playback_follow();
    assert_eq!(app.selected_order, 0);
    assert_eq!(app.scroll_row, 8); // 25 - center row 17
    assert_eq!(app.pattern_view_top, 8);
    let play_row = app.lock().row;
    assert!(play_row >= app.scroll_row && play_row < app.scroll_row + PAT_VISIBLE_ROWS);

    // Advance 9 more ticks: 39 to finish pattern 0 and 2 rows into order 1.
    {
        let mut buf = vec![0.0f32; 2 * (41 * 500 + 1)];
        app.lock().render(&mut buf);
    }
    app.update_playback_follow();
    assert_eq!(app.lock().song_pos, 1);
    assert_eq!(
        app.selected_order, 1,
        "view should follow into the next order"
    );
    assert_eq!(app.lock().row, 2);
    assert_eq!(app.scroll_row, 0);
    assert_eq!(
        app.pattern_view_top, -15,
        "row 2 centered keeps the previous order rows above row 0"
    );

    // Ctrl+F toggles follow off; manual order selection then stays put.
    app.handle_keys(&[Key::F], false, true);
    assert!(!app.follow_playback);
    app.execute_action(Action::OrderSelect(0));
    assert_eq!(app.selected_order, 0);
    {
        let mut buf = vec![0.0f32; 2 * (3 * 500 + 1)];
        app.lock().render(&mut buf);
    }
    app.update_playback_follow();
    assert_eq!(
        app.selected_order, 0,
        "follow is off, so the view stays on order 0"
    );
    app.handle_keys(&[Key::F], false, true);
    assert!(app.follow_playback);
    app.update_playback_follow();
    assert_eq!(
        app.selected_order, 1,
        "re-enabling follow snaps the view back to playback"
    );
}

#[test]
fn pattern_selection_clipboard_transpose_and_interpolate() {
    let mut app = make_app(Module::new(4));
    app.edit_mode = true;
    {
        let mut eng = app.lock();
        let pat = &mut eng.module.patterns[0];
        pat.set(
            0,
            0,
            4,
            Cell {
                note: 49,
                instrument: 1,
                volume: 0,
                effect: FX_SET_SPEED,
                param: 6,
                ..Cell::default()
            },
        );
        pat.set(
            1,
            0,
            4,
            Cell {
                note: 55,
                instrument: 1,
                volume: 0,
                effect: 0,
                param: 0,
                ..Cell::default()
            },
        );
    }
    // Shift+Down twice, Shift+Right: rows 0..=2, channels 0..=1.
    app.cursor_row = 0;
    app.cursor_channel = 0;
    app.cursor_pos = 0;
    app.handle_keys(&[Key::Down], true, false);
    app.handle_keys(&[Key::Down], true, false);
    app.handle_keys(&[Key::Right], true, false);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (0, 2, 0, 1));

    // Copy, paste at row 4 channel 2.
    app.handle_keys(&[Key::C], false, true);
    assert!(app.pattern_clip.is_some());
    app.cursor_row = 4;
    app.cursor_channel = 2;
    app.cursor_pos = 0;
    app.pattern_sel = None;
    app.handle_keys(&[Key::V], false, true);
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(4, 2, 4).note, 49);
        assert_eq!(pat.get(4, 2, 4).effect, FX_SET_SPEED);
        assert_eq!(pat.get(4, 2, 4).param, 6);
        assert_eq!(pat.get(5, 2, 4).note, 55);
        assert!(pat.get(4, 3, 4).is_empty());
        assert_eq!(app.pattern_sel.unwrap().bounds(), (4, 6, 2, 3));
    }
    // Undo paste.
    app.handle_keys(&[Key::Z], false, true);
    assert!(app.lock().module.patterns[0].get(4, 2, 4).is_empty());

    // Cut rows 0..=1 channel 0, then paste at row 8 channel 1.
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 1,
        ch: 0,
    });
    app.handle_keys(&[Key::X], false, true);
    assert!(app.lock().module.patterns[0].get(0, 0, 4).is_empty());
    app.cursor_row = 8;
    app.cursor_channel = 1;
    app.pattern_sel = None;
    app.handle_keys(&[Key::V], false, true);
    {
        let eng = app.lock();
        assert_eq!(eng.module.patterns[0].get(8, 1, 4).note, 49);
        assert_eq!(eng.module.patterns[0].get(9, 1, 4).note, 55);
    }

    // Transpose the pasted block +1 then -1 semitone using Ctrl+Shift+Up/Down.
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 8,
        anchor_ch: 1,
        row: 9,
        ch: 1,
    });
    app.handle_keys(&[Key::Up], true, true);
    {
        let eng = app.lock();
        assert_eq!(eng.module.patterns[0].get(8, 1, 4).note, 50);
        assert_eq!(eng.module.patterns[0].get(9, 1, 4).note, 56);
    }
    app.handle_keys(&[Key::Down], true, true);
    {
        let eng = app.lock();
        assert_eq!(eng.module.patterns[0].get(8, 1, 4).note, 49);
        assert_eq!(eng.module.patterns[0].get(9, 1, 4).note, 55);
    }

    // Interpolate set-volume and effect parameter over selected rows 0..=4.
    {
        let mut eng = app.lock();
        let pat = &mut eng.module.patterns[0];
        for r in 0..5 {
            for c in 0..4 {
                pat.set(r, c, 4, Cell::default());
            }
        }
        pat.set(
            0,
            0,
            4,
            Cell {
                note: 0,
                instrument: 0,
                volume: 0x50,
                effect: FX_VOLUME_SLIDE,
                param: 8,
                ..Cell::default()
            },
        );
        pat.set(
            4,
            0,
            4,
            Cell {
                note: 0,
                instrument: 0,
                volume: 0x10,
                effect: FX_VOLUME_SLIDE,
                param: 0,
                ..Cell::default()
            },
        );
    }
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 4,
        ch: 0,
    });
    app.handle_keys(&[Key::E], false, true);
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(1, 0, 4).volume, 0x40);
        assert_eq!(pat.get(2, 0, 4).volume, 0x30);
        assert_eq!(pat.get(3, 0, 4).volume, 0x20);
        assert_eq!(pat.get(1, 0, 4).effect, FX_VOLUME_SLIDE);
        assert_eq!(pat.get(1, 0, 4).param, 6);
        assert_eq!(pat.get(2, 0, 4).param, 4);
        assert_eq!(pat.get(3, 0, 4).param, 2);
    }

    // Selection highlighting is visible in the rendered pattern area.
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 2,
        ch: 1,
    });
    {
        let (frame, _) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        // 0x0D2B55 is the block-selection background colour.
        assert!(frame.px.contains(&0x0D2B55));
    }
    // Select all and clear with Delete; undo restores.
    app.handle_keys(&[Key::A], false, true);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (0, 63, 0, 3));
    app.handle_keys(&[Key::Delete], false, false);
    assert!(app.lock().module.patterns[0].get(8, 1, 4).is_empty());
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.patterns[0].get(8, 1, 4).note, 49);
}

#[test]
fn pattern_channel_scrollbar_arrows_track_drag_and_shift_tab() {
    let mut m = Module::new(16);
    m.patterns[0].resize_rows(64, 16);
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    app.cursor_channel = 0;
    app.scroll_channel = 0;
    let y = PAT_SCROLL_Y + 5;

    // Right arrow steps one channel; left arrow steps back.
    app.handle_mouse(PAT_CH_ARROW_R_X + 5, y, true, false, None);
    app.handle_mouse(PAT_CH_ARROW_R_X + 5, y, false, false, None);
    assert_eq!(app.scroll_channel, 1);
    assert_eq!(app.cursor_channel, 1);
    app.handle_mouse(PAT_CH_ARROW_L_X + 5, y, true, false, None);
    app.handle_mouse(PAT_CH_ARROW_L_X + 5, y, false, false, None);
    assert_eq!(app.scroll_channel, 0);
    assert_eq!(app.cursor_channel, 1);

    // Clicking the right end of the track jumps to the last 8-channel window.
    let right_x = PAT_CH_TRACK_X + PAT_CH_TRACK_W - 4;
    app.handle_mouse(right_x, y, true, false, None);
    app.handle_mouse(right_x, y, false, false, None);
    assert_eq!(app.scroll_channel, 8);
    assert_eq!(app.cursor_channel, 8);

    // Drag the thumb back to the left edge.
    let (tx, _tw) = loomtrak::ui::layout::pat_channel_thumb(8, 16);
    app.handle_mouse(tx + 10, y, true, false, None);
    assert!(app.pat_ch_drag.is_some());
    app.handle_mouse(PAT_CH_TRACK_X + 10, y, true, false, None);
    assert_eq!(app.scroll_channel, 0);
    assert_eq!(app.cursor_channel, 7); // clamped to the rightmost visible channel
    app.handle_mouse(PAT_CH_TRACK_X + 10, y, false, false, None);
    assert!(app.pat_ch_drag.is_none());

    // Shift+Tab moves to the previous channel (wrapping to 16) and scrolls.
    app.cursor_channel = 0;
    app.scroll_channel = 0;
    app.handle_keys(&[Key::Tab], true, false);
    assert_eq!(app.cursor_channel, 15);
    assert_eq!(app.scroll_channel, 8);
    app.handle_keys(&[Key::Tab], false, false);
    assert_eq!(app.cursor_channel, 0);
    assert_eq!(app.scroll_channel, 0);

    // Horizontal wheel/trackpad over the pattern grid scrolls channels.
    app.cursor_channel = 0;
    app.scroll_channel = 0;
    app.handle_mouse(
        PAT_GUTTER + 100,
        PAT_ROWS_Y + 5,
        false,
        false,
        Some((1.0, 0.0)),
    );
    assert_eq!(app.scroll_channel, 1);
    assert_eq!(app.cursor_channel, 1);
    // No pattern cell was edited by scrollbar interaction.
    let eng = app.lock();
    assert!(eng.module.patterns[0].get(0, 0, 16).is_empty());
    assert!(eng.module.patterns[0].get(0, 15, 16).is_empty());
}

#[test]
fn pattern_header_menu_selects_referenced_and_unreferenced_patterns() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::PatternMenu));
    assert!(click_spot(&mut app, Action::PatternMenu));
    assert!(app.pattern_menu_open);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::PatternSelect(0)));
    assert!(spots.iter().any(|h| h.action == Action::PatternSelect(3)));
    // Pattern 2 is used by order 2; choosing it selects that order.
    assert!(click_spot(&mut app, Action::PatternSelect(2)));
    assert!(!app.pattern_menu_open);
    assert_eq!(app.selected_order, 2);
    assert_eq!(app.pattern_edit, None);
    {
        let eng = app.lock();
        assert_eq!(app.current_pattern_index(&eng.module), 2);
    }

    // Keyboard navigation: open menu (hover starts on current pattern), Down
    // moves to the next pattern, Enter selects it.
    app.select_order(0);
    assert!(click_spot(&mut app, Action::PatternMenu));
    assert_eq!(app.pattern_menu_hover, Some(0));
    app.handle_keys(&[Key::End], false, false);
    assert_eq!(app.pattern_menu_hover, Some(3));
    app.handle_keys(&[Key::Home], false, false);
    assert_eq!(app.pattern_menu_hover, Some(0));
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.pattern_menu_hover, Some(1));
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.selected_order, 1); // first order using P01
    assert!(!app.pattern_menu_open);
    {
        let eng = app.lock();
        assert_eq!(app.current_pattern_index(&eng.module), 1);
    }

    // Esc closes the menu without changing the editing target; clicking
    // outside also closes it.
    assert!(click_spot(&mut app, Action::PatternMenu));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(!app.pattern_menu_open);
    assert_eq!(app.selected_order, 1);
    assert!(click_spot(&mut app, Action::PatternMenu));
    app.handle_mouse(300, 300, true, false, None);
    app.handle_mouse(300, 300, false, false, None);
    assert!(!app.pattern_menu_open);
    assert_eq!(app.selected_order, 1);

    // Unreferenced patterns open directly for editing (`pattern_edit`) and F6
    // plays the chosen pattern.
    app.lock().module.orders = vec![0];
    app.select_order(0);
    app.clamp_all();
    assert!(click_spot(&mut app, Action::PatternMenu));
    assert!(click_spot(&mut app, Action::PatternSelect(3)));
    assert_eq!(app.selected_order, 0);
    assert_eq!(app.pattern_edit, Some(3));
    {
        let eng = app.lock();
        assert_eq!(app.current_pattern_index(&eng.module), 3);
    }
    app.handle_keys(&[Key::F6], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.pattern_index, 3);
    }
    app.execute_action(Action::Stop);
    // Leaving Pattern clears the direct-edit target.
    app.handle_keys(&[Key::F4], false, false);
    assert_eq!(app.screen, Screen::Grid);
    assert_eq!(app.pattern_edit, None);

    // Many patterns scroll inside the menu (End jumps to the last pattern).
    let mut m = loomtrak::model::Module::new(4);
    m.patterns.clear();
    for _ in 0..25 {
        m.patterns
            .push(loomtrak::model::Pattern::new(16, m.channels));
    }
    m.orders = vec![0];
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    assert!(click_spot(&mut app, Action::PatternMenu));
    app.handle_keys(&[Key::End], false, false);
    assert!(app.pattern_menu_scroll > 0);
    assert_eq!(app.pattern_menu_hover, Some(24));
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.pattern_edit, Some(24));
}

#[test]
fn pattern_menu_marks_new_and_deletes_patterns_with_cleanup() {
    let mut m = Module::new(4);
    m.patterns.clear();
    for _ in 0..5 {
        m.patterns.push(Pattern::new(16, m.channels));
    }
    m.orders = vec![0, 2];
    m.arranger = Some(Arranger {
        slots: vec![vec![LaneRef::Primary; m.channels]; 2],
    });
    m.arranger.as_mut().unwrap().slots[1][0] = LaneRef::Pattern(3);
    // Give one unreferenced pattern a distinctive note so reindexing is visible.
    m.patterns[4].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            ..Cell::default()
        },
    );
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    app.select_order(0);

    // Open the picker; Space marks the hovered row, Down moves and marks another.
    assert!(click_spot(&mut app, Action::PatternMenu));
    assert_eq!(app.pattern_menu_hover, Some(0));
    app.handle_keys(&[Key::Space], false, false);
    assert_eq!(app.pattern_menu_marks, vec![0]);
    app.handle_keys(&[Key::Down], false, false);
    app.handle_keys(&[Key::Space], false, false);
    assert_eq!(app.pattern_menu_marks, vec![0, 1]);

    // Deleting a marked pattern referenced by an order removes that order
    // slot, reindexes the rest and cleans arranger lane overrides too.
    app.handle_keys(&[Key::Delete], false, false);
    assert_eq!(app.lock().module.patterns.len(), 3);
    assert!(app.pattern_menu_open);
    assert!(app.pattern_menu_marks.is_empty());
    // Old P02/P03/P04 are now P00/P01/P02; the old P04 note survives at
    // its reindexed slot.
    {
        let eng = app.lock();
        let module = &eng.module;
        assert_eq!(module.orders, vec![0]); // old slot 0 (P00) removed; old P02 -> P00
        assert_eq!(module.lane_ref(0, 0), LaneRef::Pattern(1)); // old P03 lane
        assert_eq!(module.patterns[2].get(0, 0, 2).note, 49);
    }
    assert_eq!(app.selected_order, 0);
    assert_eq!(app.pattern_menu_hover, Some(0));
    assert!(
        app.status_message()
            .unwrap_or("")
            .contains("Deleted 2 patterns: P00, P01 (removed 1 order)"),
        "status: {:?}",
        app.status_message()
    );

    // Undo restores the deleted patterns, orders, lanes and indices.
    app.handle_keys(&[Key::Z], false, true);
    {
        let eng = app.lock();
        let module = &eng.module;
        assert_eq!(module.patterns.len(), 5);
        assert_eq!(module.orders, vec![0, 2]);
        assert_eq!(module.lane_ref(1, 0), LaneRef::Pattern(3));
        assert_eq!(module.patterns[4].get(0, 0, 2).note, 49);
    }

    // Shift-click marking still works; the footer DELETE button deletes with
    // no marks too. First delete an unused pattern with the keyboard.
    assert!(click_spot(&mut app, Action::PatternMenu));
    app.handle_keys(&[Key::Home], false, false);
    app.handle_keys(&[Key::Down], false, false);
    app.handle_keys(&[Key::Delete], false, false);
    {
        let eng = app.lock();
        let module = &eng.module;
        assert_eq!(module.patterns.len(), 4);
        assert_eq!(module.orders, vec![0, 1]); // old P02 -> P01
        assert_eq!(module.lane_ref(1, 0), LaneRef::Pattern(2)); // old P03 -> P02
    }
    assert!(
        app.status_message()
            .unwrap_or("")
            .contains("Deleted 1 pattern: P01"),
        "status: {:?}",
        app.status_message()
    );

    // With no marks the next Delete removes the highlighted pattern even when
    // an order uses it; that order slot is removed and everything is undoable.
    app.handle_keys(&[Key::Delete], false, false);
    {
        let eng = app.lock();
        let module = &eng.module;
        assert_eq!(module.patterns.len(), 3);
        assert_eq!(module.orders, vec![0]);
        assert_eq!(module.patterns[2].get(0, 0, 2).note, 49);
    }
    assert!(
        app.status_message()
            .unwrap_or("")
            .contains("Deleted 1 pattern: P00 (removed 1 order)"),
        "status: {:?}",
        app.status_message()
    );

    // Shift+click toggling on the reopened picker marks rows for the footer
    // DELETE button (which removes all marked patterns in one undo step).
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.patterns.len(), 4);
    assert!(click_spot(&mut app, Action::PatternMenu));
    let row0 = loomtrak::ui::layout::pattern_menu_item_rect(0);
    let row2 = loomtrak::ui::layout::pattern_menu_item_rect(2);
    let (x0, y0) = (row0.0 + 10, row0.1 + row0.3 / 2);
    app.handle_mouse(x0, y0, true, true, None);
    app.handle_mouse(x0, y0, false, true, None);
    assert_eq!(app.pattern_menu_marks, vec![0]);
    let (x2, y2) = (row2.0 + 10, row2.1 + row2.3 / 2);
    app.handle_mouse(x2, y2, true, true, None);
    app.handle_mouse(x2, y2, false, true, None);
    assert_eq!(app.pattern_menu_marks, vec![0, 2]);
    // Unmark P00 again so only the unreferenced P02 stays marked.
    app.handle_mouse(x0, y0, true, true, None);
    app.handle_mouse(x0, y0, false, true, None);
    assert_eq!(app.pattern_menu_marks, vec![2]);

    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    let del = app
        .hotspots
        .iter()
        .find(|h| h.action == Action::PatternMenuDelete)
        .cloned()
        .expect("delete button hotspot");
    app.handle_mouse(del.x + del.w / 2, del.y + del.h / 2, true, false, None);
    app.handle_mouse(del.x + del.w / 2, del.y + del.h / 2, false, false, None);
    assert_eq!(app.lock().module.patterns.len(), 3);
    assert!(app.pattern_menu_open);
    assert!(app.pattern_menu_marks.is_empty());
    assert!(
        app.status_message()
            .unwrap_or("")
            .contains("Deleted 1 pattern: P02"),
        "status: {:?}",
        app.status_message()
    );
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.patterns.len(), 4);

    // + NEW creates a pattern and selects its new order, closing the picker.
    assert!(click_spot(&mut app, Action::PatternMenu));
    let orders_before = app.lock().module.orders.len();
    assert!(click_spot(&mut app, Action::PatternMenuNew));
    assert!(!app.pattern_menu_open);
    let (len, orders_len, sel) = {
        let eng = app.lock();
        (
            eng.module.patterns.len(),
            eng.module.orders.len(),
            app.selected_order,
        )
    };
    assert_eq!(len, 5);
    assert_eq!(orders_len, orders_before + 1);
    assert_eq!(sel, 1); // inserted right after order 0
    {
        let eng = app.lock();
        assert_eq!(app.current_pattern_index(&eng.module), 4);
    }
    // The new pattern is undoable as a single step.
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.patterns.len(), 4);
}

#[test]
fn edit_step_shortcuts_and_note_entry_spacing() {
    let mut app = make_app(Module::new(4));
    app.edit_mode = true;
    app.screen = Screen::Pattern;
    app.cursor_row = 0;
    app.cursor_channel = 0;
    app.cursor_pos = 0;

    // Ctrl+4 sets an edit step of four rows.
    app.handle_keys(&[Key::Key4], false, true);
    assert_eq!(app.edit_step, 4);
    app.handle_keys(&[Key::Z], false, false);
    assert_eq!(app.lock().module.patterns[0].get(0, 0, 4).note, 49);
    assert_eq!(app.cursor_row, 4);
    app.handle_keys(&[Key::X], false, false);
    assert_eq!(app.lock().module.patterns[0].get(4, 0, 4).note, 51);
    assert_eq!(app.cursor_row, 8);

    // Note-off uses the same edit step.
    app.handle_keys(&[Key::Key1], false, false);
    assert_eq!(app.lock().module.patterns[0].get(8, 0, 4).note, NOTE_OFF);
    assert_eq!(app.cursor_row, 12);

    // Ctrl+0 stays on the current row for repeated overdubs.
    app.handle_keys(&[Key::Key0], false, true);
    assert_eq!(app.edit_step, 0);
    app.cursor_row = 0;
    app.handle_keys(&[Key::Z], false, false);
    app.handle_keys(&[Key::X], false, false);
    assert_eq!(app.cursor_row, 0);
    assert_eq!(app.lock().module.patterns[0].get(0, 0, 4).note, 51);

    // Ctrl+= / Ctrl+- step the edit step up and down, clamped to 0..=MAX.
    app.handle_keys(&[Key::Equal], false, true);
    assert_eq!(app.edit_step, 1);
    app.handle_keys(&[Key::Minus], false, true);
    app.handle_keys(&[Key::Minus], false, true);
    assert_eq!(app.edit_step, 0);
    app.handle_keys(&[Key::Equal], false, true);
    app.handle_keys(&[Key::Equal], false, true);
    assert_eq!(app.edit_step, 2);
    for _ in 0..200 {
        app.handle_keys(&[Key::Equal], false, true);
    }
    assert_eq!(app.edit_step, MAX_EDIT_STEP);

    // MIDI step entry advances by the same edit step from the cursor row.
    app.set_edit_step(4);
    app.cursor_row = 0;
    app.cursor_channel = 1;
    app.cursor_pos = 0;
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 64,
        velocity: 100,
    });
    assert_eq!(app.lock().module.patterns[0].get(0, 1, 4).note, 53); // E-4
    assert_eq!(app.cursor_row, 4);
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 64,
    });
}

#[test]
fn insert_and_delete_pattern_row_shortcuts() {
    let mut app = make_app(Module::new(4));
    app.edit_mode = true;
    {
        let mut eng = app.lock();
        let pat = &mut eng.module.patterns[0];
        for r in 0..4u8 {
            pat.set(
                r as usize,
                0,
                4,
                Cell {
                    note: 49 + r,
                    instrument: 1,
                    ..Cell::default()
                },
            );
        }
        pat.set(
            2,
            1,
            4,
            Cell {
                note: 60,
                instrument: 2,
                ..Cell::default()
            },
        );
    }
    app.cursor_row = 1;
    app.cursor_channel = 0;
    app.cursor_pos = 0;

    // Insert pushes rows down in the cursor channel only.
    app.handle_keys(&[Key::Insert], false, false);
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(0, 0, 4).note, 49);
        assert_eq!(pat.get(1, 0, 4).note, 0);
        assert_eq!(pat.get(2, 0, 4).note, 50);
        assert_eq!(pat.get(3, 0, 4).note, 51);
        assert_eq!(pat.get(4, 0, 4).note, 52);
        assert_eq!(pat.get(2, 1, 4).note, 60);
    }
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.patterns[0].get(1, 0, 4).note, 50);

    // Shift+Delete removes the row and pulls rows below up.
    app.cursor_row = 1;
    app.cursor_channel = 0;
    app.handle_keys(&[Key::Delete], true, false);
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(0, 0, 4).note, 49);
        assert_eq!(pat.get(1, 0, 4).note, 51);
        assert_eq!(pat.get(2, 0, 4).note, 52);
        assert_eq!(pat.get(3, 0, 4).note, 0);
        assert_eq!(pat.get(2, 1, 4).note, 60);
    }

    // Both line operations require EDIT mode.
    app.edit_mode = false;
    let before = app.lock().module.patterns[0].clone();
    app.handle_keys(&[Key::Insert], false, false);
    app.handle_keys(&[Key::Delete], true, false);
    assert_eq!(app.lock().module.patterns[0], before);
}

#[test]
fn track_copy_paste_and_copy_scopes() {
    let mut app = make_app(Module::new(4));
    {
        let mut eng = app.lock();
        let pat = &mut eng.module.patterns[0];
        pat.set(
            0,
            0,
            4,
            Cell {
                note: 49,
                instrument: 1,
                volume: 0x30,
                effect: FX_SET_SPEED,
                param: 6,
                ..Cell::default()
            },
        );
        pat.set(
            2,
            0,
            4,
            Cell {
                note: 55,
                instrument: 2,
                volume: 0x20,
                effect: FX_VIBRATO,
                param: 0x34,
                ..Cell::default()
            },
        );
        pat.set(
            63,
            0,
            4,
            Cell {
                note: 60,
                instrument: 3,
                ..Cell::default()
            },
        );
    }

    // Ctrl+Shift+C copies the whole current track, regardless of cursor row.
    app.cursor_channel = 0;
    app.cursor_row = 30;
    app.cursor_pos = 0;
    app.handle_keys(&[Key::C], true, true);
    {
        let clip = app.pattern_clip.as_ref().expect("track copied");
        assert_eq!(clip.rows, 64);
        assert_eq!(clip.cols, 1);
        assert_eq!(clip.scope, CopyScope::All);
    }

    // Whole-track paste anchors at row 0 of the destination channel.
    {
        let mut eng = app.lock();
        eng.module.patterns[0].set(
            10,
            1,
            4,
            Cell {
                note: 40,
                instrument: 4,
                volume: 0x40,
                effect: FX_TREMOLO,
                param: 0x12,
                ..Cell::default()
            },
        );
    }
    app.cursor_channel = 1;
    app.cursor_row = 20;
    app.handle_keys(&[Key::V], true, true);
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        let c0 = pat.get(0, 1, 4);
        assert_eq!(c0.note, 49);
        assert_eq!(c0.instrument, 1);
        assert_eq!(c0.volume, 0x30);
        assert_eq!(c0.effect, FX_SET_SPEED);
        assert_eq!(c0.param, 6);
        assert_eq!(pat.get(2, 1, 4).note, 55);
        assert_eq!(pat.get(2, 1, 4).effect, FX_VIBRATO);
        assert_eq!(pat.get(63, 1, 4).note, 60);
        assert!(pat.get(10, 1, 4).is_empty());
    }
    assert_eq!(app.cursor_row, 0);
    assert_eq!(app.cursor_channel, 1);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (0, 63, 1, 1));

    // Undo restores the destination track, including overwritten blank rows.
    app.handle_keys(&[Key::Z], false, true);
    {
        let eng = app.lock();
        assert_eq!(eng.module.patterns[0].get(0, 1, 4).note, 0);
        assert_eq!(eng.module.patterns[0].get(10, 1, 4).note, 40);
    }

    // Copy scope cycle: ALL -> NOTE+INS -> NOTE -> ALL.
    app.handle_keys(&[Key::F], true, true);
    assert_eq!(app.copy_scope, CopyScope::NoteIns);
    app.cursor_channel = 0;
    app.handle_keys(&[Key::C], true, true);
    assert_eq!(app.pattern_clip.as_ref().unwrap().scope, CopyScope::NoteIns);
    // The scope captured with the copy is used by a later paste even if the
    // current scope setting is cycled in between.
    app.handle_keys(&[Key::F], true, true);
    assert_eq!(app.copy_scope, CopyScope::NoteOnly);
    {
        let mut eng = app.lock();
        let pat = &mut eng.module.patterns[0];
        pat.set(
            0,
            2,
            4,
            Cell {
                note: 30,
                instrument: 9,
                volume: 0x25,
                effect: FX_VIBRATO,
                param: 0x33,
                ..Cell::default()
            },
        );
        pat.set(
            2,
            2,
            4,
            Cell {
                note: 31,
                instrument: 8,
                volume: 0x41,
                effect: 0,
                param: 0,
                ..Cell::default()
            },
        );
    }
    app.cursor_channel = 2;
    app.cursor_row = 0;
    app.handle_keys(&[Key::V], true, true);
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        let c0 = pat.get(0, 2, 4);
        assert_eq!(c0.note, 49);
        assert_eq!(c0.instrument, 1);
        assert_eq!(c0.volume, 0x25, "target volume preserved");
        assert_eq!(c0.effect, FX_VIBRATO, "target effect preserved");
        assert_eq!(c0.param, 0x33);
        let c2 = pat.get(2, 2, 4);
        assert_eq!(c2.note, 55);
        assert_eq!(c2.instrument, 2);
        assert_eq!(c2.volume, 0x41);
    }

    // Block copy in NOTE-only scope leaves target instrument/volume/fx alone.
    {
        let mut eng = app.lock();
        eng.module.patterns[0].set(
            0,
            3,
            4,
            Cell {
                note: 10,
                instrument: 7,
                volume: 0x22,
                effect: FX_TONE_PORTA,
                param: 0x15,
                ..Cell::default()
            },
        );
    }
    app.cursor_channel = 0;
    app.cursor_row = 0;
    app.cursor_pos = 0;
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 0,
        ch: 0,
    });
    app.handle_keys(&[Key::C], false, true);
    assert_eq!(
        app.pattern_clip.as_ref().unwrap().scope,
        CopyScope::NoteOnly
    );
    app.cursor_channel = 3;
    app.cursor_row = 0;
    app.pattern_sel = None;
    app.handle_keys(&[Key::V], false, true);
    {
        let eng = app.lock();
        let c = eng.module.patterns[0].get(0, 3, 4);
        assert_eq!(c.note, 49);
        assert_eq!(c.instrument, 7, "NOTE scope keeps target instrument");
        assert_eq!(c.volume, 0x22);
        assert_eq!(c.effect, FX_TONE_PORTA);
        assert_eq!(c.param, 0x15);
    }

    // Cut in NOTE-only scope clears only the note field.
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 3,
        row: 0,
        ch: 3,
    });
    app.handle_keys(&[Key::X], false, true);
    {
        let eng = app.lock();
        let c = eng.module.patterns[0].get(0, 3, 4);
        assert_eq!(c.note, 0);
        assert_eq!(c.instrument, 7);
        assert_eq!(c.volume, 0x22);
        assert_eq!(c.effect, FX_TONE_PORTA);
    }
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.patterns[0].get(0, 3, 4).note, 49);

    // Cycle back to ALL and verify whole-track cut clears the entire channel.
    app.handle_keys(&[Key::F], true, true);
    assert_eq!(app.copy_scope, CopyScope::All);
    app.cursor_channel = 3;
    app.handle_keys(&[Key::X], true, true);
    assert_eq!(app.pattern_clip.as_ref().unwrap().scope, CopyScope::All);
    assert!(app.lock().module.patterns[0].get(0, 3, 4).is_empty());
    app.handle_keys(&[Key::Z], false, true);
    {
        let eng = app.lock();
        let c = eng.module.patterns[0].get(0, 3, 4);
        assert_eq!(c.note, 49);
        assert_eq!(c.instrument, 7);
        assert_eq!(c.volume, 0x22);
        assert_eq!(c.effect, FX_TONE_PORTA);
    }
}

#[test]
fn pattern_tools_fill_reverse_fade_echo_and_log_interp() {
    let mut m = Module::new(4);
    m.channels = 4;
    m.patterns[0].resize_rows(16, 4);
    let engine = Arc::new(Mutex::new(Engine::new(m, 44100)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.screen = Screen::Pattern;
    {
        let mut eng = app.lock();
        let pat = &mut eng.module.patterns[0];
        pat.set(
            0,
            0,
            4,
            Cell {
                note: 49,
                instrument: 1,
                ..Cell::default()
            },
        );
    }

    // Fill Down tiles rows 0..=1 (note then rest) down to the pattern end.
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 1,
        ch: 0,
    });
    app.open_pattern_tools();
    assert!(matches!(app.dialog, Some(Dialog::PatternTools(_))));
    app.pattern_tools_apply();
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(0, 0, 4).note, 49);
        assert_eq!(pat.get(1, 0, 4).note, 0);
        assert_eq!(pat.get(2, 0, 4).note, 49);
        assert_eq!(pat.get(4, 0, 4).note, 49);
        assert_eq!(pat.get(14, 0, 4).note, 49);
        assert_eq!(pat.get(15, 0, 4).note, 0);
    }
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.patterns[0].get(2, 0, 4).note, 0);

    // Reverse selected rows in channel 0.
    {
        let mut eng = app.lock();
        let pat = &mut eng.module.patterns[0];
        for r in 0..4u8 {
            pat.set(
                r as usize,
                0,
                4,
                Cell {
                    note: 49 + r,
                    instrument: 1,
                    ..Cell::default()
                },
            );
        }
    }
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 3,
        ch: 0,
    });
    app.open_pattern_tools();
    app.pattern_tools_select(1); // REVERSE
    app.pattern_tools_apply();
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(0, 0, 4).note, 52);
        assert_eq!(pat.get(1, 0, 4).note, 51);
        assert_eq!(pat.get(2, 0, 4).note, 50);
        assert_eq!(pat.get(3, 0, 4).note, 49);
    }

    // Fade out channel 1, fade in channel 2 over rows 0..=3.
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 1,
        row: 3,
        ch: 1,
    });
    app.open_pattern_tools();
    app.pattern_tools_select(2); // FADE OUT
    app.pattern_tools_apply();
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 2,
        row: 3,
        ch: 2,
    });
    app.open_pattern_tools();
    app.pattern_tools_select(3); // FADE IN
    app.pattern_tools_apply();
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        let vols_out: Vec<u8> = (0..4).map(|r| pat.get(r, 1, 4).volume).collect();
        assert_eq!(vols_out, vec![0x50, 0x10 + 43, 0x10 + 21, 0x10]);
        let vols_in: Vec<u8> = (0..4).map(|r| pat.get(r, 2, 4).volume).collect();
        assert_eq!(vols_in, vec![0x10, 0x10 + 21, 0x10 + 43, 0x50]);
    }

    // Echo a one-row cell into channel 3: default offset 1, 3 copies, 50%.
    {
        let mut eng = app.lock();
        eng.module.patterns[0].set(
            0,
            3,
            4,
            Cell {
                note: 49,
                instrument: 1,
                volume: 0x50,
                effect: 0,
                param: 0,
                ..Cell::default()
            },
        );
    }
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 3,
        row: 0,
        ch: 3,
    });
    app.open_pattern_tools();
    app.pattern_tools_select(4); // ECHO
    app.pattern_tools_apply();
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        for (r, expected_vol) in [(1usize, 32u8), (2, 16), (3, 8)] {
            let c = pat.get(r, 3, 4);
            assert_eq!(c.note, 49);
            assert_eq!(c.volume, 0x10 + expected_vol);
        }
    }

    // Logarithmic interpolation: ch2 rows 0..=4 from 64 down to 16.
    {
        let mut eng = app.lock();
        let pat = &mut eng.module.patterns[0];
        for r in 0..5 {
            let mut cell = pat.get(r, 2, 4);
            cell.volume = 0;
            pat.set(r, 2, 4, cell);
        }
        let mut top = pat.get(0, 2, 4);
        top.volume = 0x50;
        pat.set(0, 2, 4, top);
        let mut bot = pat.get(4, 2, 4);
        bot.volume = 0x20; // volume 16
        pat.set(4, 2, 4, bot);
    }
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 2,
        row: 4,
        ch: 2,
    });
    app.open_pattern_tools();
    app.pattern_tools_select(5); // LOG INTERP
    app.pattern_tools_apply();
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(2, 2, 4).volume, 0x10 + 32);
        assert_eq!(pat.get(1, 2, 4).volume, 0x10 + 45);
        assert_eq!(pat.get(3, 2, 4).volume, 0x10 + 23);
    }

    // Apply without a selection reports an inline error and keeps the dialog.
    app.pattern_sel = None;
    app.open_pattern_tools();
    app.pattern_tools_apply();
    match &app.dialog {
        Some(Dialog::PatternTools(st)) => assert!(!st.message.is_empty()),
        _ => panic!("Pattern Tools should stay open on validation error"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn pattern_wrap_step_entry_crosses_into_next_order() {
    let mut m = Module::new(2);
    m.channels = 2;
    m.patterns[0].resize_rows(4, 2);
    m.patterns.push(Pattern::new(4, 2));
    m.orders = vec![0, 1];
    let engine = Arc::new(Mutex::new(Engine::new(m, 44100)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.edit_mode = true;
    app.screen = Screen::Pattern;
    app.cursor_row = 3;
    app.cursor_channel = 0;
    app.cursor_pos = 0;

    // Default: wraps within the current pattern.
    app.handle_keys(&[Key::Z], false, false);
    assert_eq!(app.lock().module.patterns[0].get(3, 0, 2).note, 49);
    assert_eq!(app.selected_order, 0);
    assert_eq!(app.cursor_row, 0);

    // Ctrl+W enables next-order wrap.
    app.handle_keys(&[Key::W], false, true);
    assert!(app.pattern_wrap_next);
    app.selected_order = 0;
    app.cursor_row = 3;
    app.cursor_pos = 0;
    app.handle_keys(&[Key::X], false, false); // D-4 at row 3, then next order row 0
    assert_eq!(app.lock().module.patterns[0].get(3, 0, 2).note, 51);
    assert_eq!(app.selected_order, 1);
    assert_eq!(app.cursor_row, 0);

    // Overshooting with edit step 2 lands one row into the next pattern.
    app.set_edit_step(2);
    app.selected_order = 0;
    app.cursor_row = 3;
    app.cursor_pos = 0;
    app.handle_keys(&[Key::E], false, false); // E-4
    assert_eq!(app.selected_order, 1);
    assert_eq!(app.cursor_row, 1);

    // At the last order there is nowhere next, so it wraps in place.
    app.set_edit_step(1);
    app.selected_order = 1;
    app.cursor_row = 3;
    app.cursor_pos = 0;
    app.handle_keys(&[Key::Z], false, false);
    assert_eq!(app.selected_order, 1);
    assert_eq!(app.cursor_row, 0);
}

#[test]
fn pattern_toolbar_buttons_toggle_editor_modes() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Pattern;

    assert!(click_spot(&mut app, Action::OpenPatternTools));
    assert!(matches!(app.dialog, Some(Dialog::PatternTools(_))));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    assert!(click_spot(&mut app, Action::EditStepInc));
    assert_eq!(app.edit_step, 2);
    assert!(click_spot(&mut app, Action::EditStepDec));
    assert_eq!(app.edit_step, 1);

    assert!(click_spot(&mut app, Action::TogglePatternWrap));
    assert!(app.pattern_wrap_next);
    assert!(click_spot(&mut app, Action::CycleCopyScope));
    assert_eq!(app.copy_scope, CopyScope::NoteIns);
    assert!(click_spot(&mut app, Action::ToggleChordMode));
    assert!(app.chord_mode);
    // The chord-type button opens a drop-up menu instead of cycling.
    assert!(!app.chord_type_menu_open);
    assert!(click_spot(&mut app, Action::ChordTypeMenu));
    assert!(app.chord_type_menu_open);
    let before = app.chord_type;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    for idx in 0..loomtrak::ui::app::CHORD_TYPES.len() {
        assert!(
            app.hotspots
                .iter()
                .any(|h| h.action == Action::ChordTypeSelect(idx)),
            "chord menu row {idx} missing"
        );
    }
    let target = (before + 2) % loomtrak::ui::app::CHORD_TYPES.len();
    let row = app
        .hotspots
        .iter()
        .find(|h| h.action == Action::ChordTypeSelect(target))
        .cloned()
        .expect("chord menu target row");
    app.handle_mouse(row.x + row.w / 2, row.y + row.h / 2, false, false, None);
    assert_eq!(app.chord_type_menu_hover, Some(target));
    assert!(click_spot(&mut app, Action::ChordTypeSelect(target)));
    assert_eq!(app.chord_type, target);
    assert!(!app.chord_type_menu_open);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains(loomtrak::ui::app::CHORD_TYPES[target].0));

    // Switching tools via the modal list works by clicking the rendered row.
    app.open_pattern_tools();
    assert!(click_spot(&mut app, Action::PatternToolSelect(4)));
    match &app.dialog {
        Some(Dialog::PatternTools(st)) => assert_eq!(st.tool_index, 4),
        _ => panic!("Pattern Tools dialog expected"),
    }
    app.execute_action(Action::PatternToolCancel);
    assert!(app.dialog.is_none());
}

#[test]
fn pattern_chord_type_menu_dropup_keyboard_and_outside_close() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Pattern;
    let count = loomtrak::ui::app::CHORD_TYPES.len();
    let (mx, my, mw, mh) = loomtrak::ui::layout::pat_chord_menu_rect();
    assert!(
        my + mh <= loomtrak::ui::layout::PAT_TOOLBAR_Y,
        "chord menu should drop up above the pattern toolbar"
    );
    assert!(mx >= 0 && mx + mw <= loomtrak::ui::layout::MAIN_W);

    // Clicking the chord-type button opens the menu without changing type.
    let start = app.chord_type;
    assert!(click_spot(&mut app, Action::ChordTypeMenu));
    assert!(app.chord_type_menu_open);
    assert_eq!(app.chord_type, start);
    assert!(
        app.chord_type_menu_hover.is_none() || app.chord_type_menu_hover == Some(start),
        "menu opens on the current type or awaits pointer hover"
    );

    // Down moves the highlight, Enter selects, status reports the choice.
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.chord_type_menu_hover, Some((start + 1) % count));
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.chord_type_menu_hover, Some((start + 2) % count));
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.chord_type, (start + 2) % count);
    assert!(!app.chord_type_menu_open);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains(loomtrak::ui::app::CHORD_TYPES[(start + 2) % count].0));

    // Esc closes without changing the chord type.
    assert!(click_spot(&mut app, Action::ChordTypeMenu));
    let before = app.chord_type;
    app.handle_keys(&[Key::Escape], false, false);
    assert!(!app.chord_type_menu_open);
    assert_eq!(app.chord_type, before);

    // Clicking outside closes without triggering anything under the menu.
    assert!(click_spot(&mut app, Action::ChordTypeMenu));
    let before = app.chord_type;
    app.handle_mouse(100, 300, true, false, None);
    app.handle_mouse(100, 300, false, false, None);
    assert!(!app.chord_type_menu_open);
    assert_eq!(app.chord_type, before);

    // Clicking the chord-type button again closes the menu.
    assert!(click_spot(&mut app, Action::ChordTypeMenu));
    assert!(click_spot(&mut app, Action::ChordTypeMenu));
    assert!(!app.chord_type_menu_open);

    // Ctrl+Shift+H still cycles and switching tabs closes the menu.
    let before = app.chord_type;
    app.handle_keys(&[Key::H], true, true);
    assert_eq!(app.chord_type, (before + 1) % count);
    assert!(click_spot(&mut app, Action::ChordTypeMenu));
    app.execute_action(Action::Tab(Screen::Orders));
    assert!(!app.chord_type_menu_open);
    assert_eq!(app.chord_type_menu_hover, None);
}

#[test]
fn chord_mode_spreads_notes_and_live_recording() {
    let mut app = make_app(Module::new(4));
    app.edit_mode = true;
    app.screen = Screen::Pattern;
    app.octave = 4;
    app.cursor_row = 0;
    app.cursor_channel = 0;
    app.cursor_pos = 0;

    // Ctrl+H enables chord mode (default MAJOR: root, +4, +7).
    app.handle_keys(&[Key::H], false, true);
    assert!(app.chord_mode);
    assert_eq!(app.chord_name(), "MAJOR");
    app.handle_keys(&[Key::Z], false, false); // C-4 -> C-4 E-4 G-4
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(0, 0, 4).note, 49);
        assert_eq!(pat.get(0, 1, 4).note, 53);
        assert_eq!(pat.get(0, 2, 4).note, 56);
        assert_eq!(pat.get(0, 3, 4).note, 0);
        assert_eq!(pat.get(0, 1, 4).instrument, 1);
    }
    // Note-off spreads across the same chord channels.
    app.handle_keys(&[Key::Key1], false, false);
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(1, 0, 4).note, NOTE_OFF);
        assert_eq!(pat.get(1, 1, 4).note, NOTE_OFF);
        assert_eq!(pat.get(1, 2, 4).note, NOTE_OFF);
        assert_eq!(pat.get(1, 3, 4).note, 0);
    }

    // Ctrl+Shift+H cycles chord type; starting on channel 1 uses 1..=3.
    app.handle_keys(&[Key::H], true, true);
    assert_eq!(app.chord_name(), "MINOR");
    app.cursor_row = 2;
    app.cursor_channel = 1;
    app.cursor_pos = 0;
    app.handle_keys(&[Key::Z], false, false);
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(2, 1, 4).note, 49);
        assert_eq!(pat.get(2, 2, 4).note, 52);
        assert_eq!(pat.get(2, 3, 4).note, 56);
    }

    // Live-recorded chord: written across channels and OFF'd on release.
    let mut m = Module::new(4);
    m.channels = 4;
    m.speed = 1;
    m.bpm = 250;
    let engine = Arc::new(Mutex::new(Engine::new(m, 50000)));
    let mut live = App::new(engine, false, "test".into(), None);
    live.screen = Screen::Pattern;
    live.cursor_channel = 1;
    live.cursor_pos = 0;
    live.chord_mode = true; // MAJOR
    live.execute_action(Action::ToggleRecord);
    live.execute_action(Action::PlayPattern);
    live.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    {
        let eng = live.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(0, 1, 4).note, 49);
        assert_eq!(pat.get(0, 2, 4).note, 53);
        assert_eq!(pat.get(0, 3, 4).note, 56);
    }
    {
        let mut buf = vec![0.0f32; 2 * (2 * 500 + 1)];
        live.lock().render(&mut buf);
    }
    live.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 60,
    });
    {
        let eng = live.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(2, 1, 4).note, NOTE_OFF);
        assert_eq!(pat.get(2, 2, 4).note, NOTE_OFF);
        assert_eq!(pat.get(2, 3, 4).note, NOTE_OFF);
    }
    live.execute_action(Action::Stop);
}

#[test]
fn numeric_field_edit_is_one_undo_step() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Sample;
    assert!(click_spot(&mut app, Action::SampleTab(2)));
    let orig = app.lock().module.instruments[0].samples[0].volume;
    app.undo.clear();
    app.redo.clear();
    assert!(click_spot(
        &mut app,
        Action::NumFieldSelect(NumField::SmpVolume)
    ));
    app.handle_keys(&[Key::Key4, Key::Key8], false, false);
    assert_eq!(app.lock().module.instruments[0].samples[0].volume, 48);
    assert_eq!(app.undo.len(), 1, "one field session = one undo step");
    app.handle_keys(&[Key::Enter], false, false);
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.instruments[0].samples[0].volume, orig);
    app.handle_keys(&[Key::Y], false, true);
    assert_eq!(app.lock().module.instruments[0].samples[0].volume, 48);
}

#[test]
fn pattern_mouse_drag_selects_block_for_copy() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Pattern;
    app.scroll_row = 0;
    app.scroll_channel = 0;
    {
        let mut eng = app.lock();
        let pat = &mut eng.module.patterns[0];
        pat.set(
            0,
            0,
            4,
            Cell {
                note: 49,
                instrument: 1,
                volume: 0x30,
                effect: FX_SET_SPEED,
                param: 6,
                ..Cell::default()
            },
        );
        pat.set(
            1,
            0,
            4,
            Cell {
                note: 50,
                instrument: 1,
                volume: 0,
                effect: 0,
                param: 0,
                ..Cell::default()
            },
        );
        pat.set(
            2,
            1,
            4,
            Cell {
                note: 51,
                instrument: 1,
                volume: 0,
                effect: 0,
                param: 0,
                ..Cell::default()
            },
        );
    }
    let x_at = |ch: usize| PAT_GUTTER + ch as i32 * loomtrak::ui::layout::PAT_CELL_W + 10;
    let y_at = |row: usize| PAT_ROWS_Y + row as i32 * loomtrak::ui::layout::PAT_ROW_H + 4;

    // Drag from row 0 ch 0 to row 2 ch 1.
    app.handle_mouse(x_at(0), y_at(0), true, false, None);
    app.handle_mouse(x_at(0), y_at(1), true, false, None);
    app.handle_mouse(x_at(1), y_at(2), true, false, None);
    app.handle_mouse(x_at(1), y_at(2), false, false, None);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (0, 2, 0, 1));
    assert_eq!((app.cursor_row, app.cursor_channel), (2, 1));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Selected 3x2 block"));

    // Ctrl+C copies the mouse-selected block; click destination to move cursor.
    app.handle_keys(&[Key::C], false, true);
    {
        let clip = app.pattern_clip.as_ref().expect("copied block");
        assert_eq!((clip.rows, clip.cols), (3, 2));
    }
    app.handle_mouse(x_at(2), y_at(6), true, false, None);
    app.handle_mouse(x_at(2), y_at(6), false, false, None);
    assert!(
        app.pattern_sel.is_none(),
        "single click leaves no selection"
    );
    assert_eq!((app.cursor_row, app.cursor_channel), (6, 2));
    app.handle_keys(&[Key::V], false, true);
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(6, 2, 4).note, 49);
        assert_eq!(pat.get(7, 2, 4).note, 50);
        assert_eq!(pat.get(8, 3, 4).note, 51);
    }

    // Dragging upward/left also produces the normalized bounds.
    app.pattern_sel = None;
    app.handle_mouse(x_at(1), y_at(2), true, false, None);
    app.handle_mouse(x_at(0), y_at(0), true, false, None);
    app.handle_mouse(x_at(0), y_at(0), false, false, None);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (0, 2, 0, 1));

    // Shift+click extends from the existing anchor.
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 0,
        ch: 0,
    });
    app.handle_mouse(x_at(1), y_at(1), true, true, None);
    app.handle_mouse(x_at(1), y_at(1), false, true, None);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (0, 1, 0, 1));

    // Releasing outside the grid still finishes the drag and keeps the block.
    app.pattern_sel = None;
    app.handle_mouse(x_at(0), y_at(0), true, false, None);
    app.handle_mouse(x_at(1), y_at(2), true, false, None);
    app.handle_mouse(100, 500, false, false, None);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (0, 2, 0, 1));
}

#[test]
fn pattern_click_previews_cell_with_fx_only_when_stopped_or_paused() {
    let mut m = Module::new(2);
    m.channels = 2;
    m.speed = 6;
    m.bpm = 250;
    m.orders = vec![0];
    m.patterns[0] = Pattern::new(4, 2);
    for (i, ins) in m.instruments.iter_mut().take(2).enumerate() {
        *ins = Instrument {
            name: format!("I{}", i + 1),
            sample_map: [0; 96],
            samples: vec![Sample {
                name: "dc".into(),
                data: vec![0.5; 64].into(),
                volume: 64,
                panning: 128,
                loop_start: 0,
                loop_length: 64,
                loop_type: LoopType::Forward,
                bits: 16,
                ..Sample::default()
            }],
            ..Instrument::default()
        };
    }
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            volume: 0x30,
            effect: FX_SET_PANNING,
            param: 0xFF,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        0,
        1,
        2,
        Cell {
            note: 49,
            instrument: 2,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        1,
        0,
        2,
        Cell {
            note: 61,
            instrument: 1,
            ..Cell::default()
        },
    );
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    app.scroll_row = 0;
    app.scroll_channel = 0;
    let x_at = |ch: usize| PAT_GUTTER + ch as i32 * PAT_CELL_W + 10;
    let y_at = |row: usize| PAT_ROWS_Y + row as i32 * loomtrak::ui::layout::PAT_ROW_H + 4;
    let click = |app: &mut App, ch: usize, row: usize| {
        app.handle_mouse(x_at(ch), y_at(row), true, false, None);
        app.handle_mouse(x_at(ch), y_at(row), false, false, None);
    };

    // Active song/pattern playback must never be interrupted by click preview.
    app.lock().play_pattern(0, 0);
    click(&mut app, 0, 0);
    {
        let eng = app.lock();
        assert!(eng.transport_playing());
        assert!(!eng.row_preview_active());
        assert_eq!(eng.row, 0);
        assert_eq!(eng.channel_note(0), 49);
    }
    assert!(!app.pattern_preview_active);

    // Stopped: clicking a cell auditions its note with volume/effect applied.
    // A single-cell click is an audition, not a block selection: no Loop?
    // frame or toggle appears while held or after release.
    app.lock().stop();
    app.handle_mouse(x_at(0), y_at(0), true, false, None);
    assert!(app.pattern_preview_active);
    {
        let eng = app.lock();
        assert!(
            app.pattern_selection_frame(&eng.module).is_none(),
            "single-cell click must not show the selection frame"
        );
    }
    {
        let (_, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        assert!(!spots
            .iter()
            .any(|h| h.action == Action::ToggleSelectionLoop));
    }
    app.handle_mouse(x_at(0), y_at(0), false, false, None);
    assert!(app.pattern_sel.is_none());
    assert!(app.pattern_preview_active);
    {
        let eng = app.lock();
        assert!(eng.row_preview_active());
        assert_eq!(eng.preview_channels, Some((0, 1)));
        assert_eq!(eng.row, 0);
    }
    let mut buf = vec![0.0f32; 2 * 512];
    app.lock().render(&mut buf);
    let left: f32 = buf.iter().step_by(2).map(|v| v.abs()).sum();
    let right: f32 = buf.iter().skip(1).step_by(2).map(|v| v.abs()).sum();
    assert!(
        right > left * 8.0,
        "click preview should carry the cell's panning FX: L={left} R={right}"
    );
    assert_eq!(app.lock().vu_l[1], 0.0, "other channels stay silent");
    assert!(app.status_message().unwrap_or("").contains("Preview C-4"));
    assert!(app.status_message().unwrap_or("").contains("FX 8FF"));

    // Clicking an empty cell stops the preview.
    click(&mut app, 0, 2);
    assert!(!app.pattern_preview_active);
    assert!(!app.lock().row_preview_active());

    // Paused transport is allowed: clicking a note replaces the pause with
    // the short audition, while clicking an empty cell leaves it paused.
    app.lock().play_pattern(0, 0);
    assert_eq!(app.lock().toggle_pause(), Some(true));
    click(&mut app, 0, 2);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.paused);
        assert!(!eng.row_preview_active());
    }
    click(&mut app, 0, 0);
    assert!(app.pattern_preview_active);
    {
        let eng = app.lock();
        assert!(eng.row_preview_active());
        assert!(eng.playing && !eng.paused);
    }

    // The UI flag clears when the engine's preview timer (or another action)
    // stops the audition.
    app.lock().stop();
    app.update_pattern_preview();
    assert!(!app.pattern_preview_active);

    // Switching tabs also stops a running click preview.
    click(&mut app, 0, 0);
    assert!(app.pattern_preview_active);
    app.execute_action(Action::Tab(Screen::Instrument));
    assert!(!app.pattern_preview_active);
    assert!(!app.lock().row_preview_active());
}

#[test]
fn pattern_arrow_cursor_movement_previews_cells() {
    let mut m = Module::new(2);
    m.orders = vec![0];
    m.patterns[0] = Pattern::new(4, 2);
    let mut ins = Instrument::default();
    ins.name = "Sine".into();
    ins.samples.push(Sample {
        name: "Wave".into(),
        data: (0..64).map(|i| (i as f32 * 0.2).sin() * 0.5).collect(),
        loop_type: LoopType::Forward,
        loop_length: 64,
        ..Sample::default()
    });
    ins.sample_map = [0; 96];
    m.instruments[0] = ins;
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        1,
        0,
        2,
        Cell {
            note: 61,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        2,
        0,
        2,
        Cell {
            note: 73,
            instrument: 1,
            ..Cell::default()
        },
    );
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    app.cursor_row = 0;
    app.cursor_channel = 0;

    // Down/Up move the cursor and audition the destination cell.
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.cursor_row, 1);
    assert!(app.pattern_preview_active);
    {
        let eng = app.lock();
        assert!(eng.row_preview_active());
        assert_eq!(eng.row, 1);
        assert_eq!(eng.channel_note(0), 61);
    }
    assert!(app.status_message().unwrap_or("").contains("Preview C-5"));
    app.handle_keys(&[Key::Up], false, false);
    assert_eq!(app.cursor_row, 0);
    {
        let eng = app.lock();
        assert!(eng.row_preview_active());
        assert_eq!(eng.row, 0);
        assert_eq!(eng.channel_note(0), 49);
    }
    assert!(app.status_message().unwrap_or("").contains("Preview C-4"));

    // Moving onto an empty cell stops the previous preview.
    app.cursor_row = 3;
    app.handle_keys(&[Key::Up], false, false);
    assert_eq!(app.cursor_row, 2);
    assert!(app.pattern_preview_active);
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.cursor_row, 3);
    assert!(!app.pattern_preview_active);
    assert!(!app.lock().row_preview_active());

    // Shift+Down extends selection and must not trigger audition.
    app.cursor_row = 0;
    app.handle_keys(&[Key::Down], true, false);
    assert_eq!(app.cursor_row, 1);
    assert!(!app.lock().row_preview_active());

    // Active playback: cursor moves but preview never interrupts playback.
    app.cursor_row = 0;
    app.lock().play_pattern(0, 0);
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.cursor_row, 1);
    {
        let eng = app.lock();
        assert!(eng.transport_playing());
        assert!(!eng.row_preview_active());
    }
    app.execute_action(Action::Stop);
}

#[test]
fn pattern_channel_header_selects_track_and_drag_autoscrolls() {
    let mut m = Module::new(16);
    m.patterns[0].resize_rows(96, 16);
    let mut app = make_app(m);
    app.screen = Screen::Pattern;

    // Clicking CH02 header selects all rows of channel 2.
    let hx = PAT_GUTTER + 2 * loomtrak::ui::layout::PAT_CELL_W + 20;
    let hy = loomtrak::ui::layout::PAT_HEADER_Y + 5;
    app.handle_mouse(hx, hy, true, false, None);
    app.handle_mouse(hx, hy, false, false, None);
    assert_eq!(app.cursor_channel, 2);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (0, 95, 2, 2));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Selected track CH03"));

    // CH08 is directly visible in the default 8-channel pattern viewport.
    let hx8 = PAT_GUTTER + 7 * loomtrak::ui::layout::PAT_CELL_W + 20;
    app.handle_mouse(hx8, hy, true, false, None);
    app.handle_mouse(hx8, hy, false, false, None);
    assert_eq!(app.cursor_channel, 7);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (0, 95, 7, 7));
    app.pattern_sel = None;
    app.cursor_channel = 0;

    // Shift+click header still toggles mute instead of selecting the track.
    app.pattern_sel = None;
    app.handle_mouse(hx, hy, true, true, None);
    app.handle_mouse(hx, hy, false, true, None);
    assert!(app.lock().mute[2]);
    assert!(app.pattern_sel.is_none());

    // Dragging just below the grid auto-scrolls down and extends the block.
    app.scroll_row = 0;
    app.cursor_row = 0;
    app.cursor_channel = 0;
    app.pattern_sel = None;
    let x = PAT_GUTTER + 10;
    let y0 = PAT_ROWS_Y + 4;
    let below = PAT_ROWS_Y + loomtrak::ui::layout::PAT_ROW_H * PAT_VISIBLE_ROWS as i32 + 12;
    app.handle_mouse(x, y0, true, false, None);
    for _ in 0..4 {
        app.handle_mouse(x, below, true, false, None);
    }
    assert_eq!(app.scroll_row, 4);
    let expected_last = 4 + PAT_VISIBLE_ROWS - 1;
    assert_eq!(app.cursor_row, expected_last);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (0, expected_last, 0, 0));

    // Dragging above the grid scrolls back up.
    let above = PAT_ROWS_Y - 4;
    app.handle_mouse(x, above, true, false, None);
    app.handle_mouse(x, above, true, false, None);
    assert_eq!(app.scroll_row, 2);
    app.handle_mouse(x, above, false, false, None);
    assert!(app.pattern_sel.is_some());
}

#[test]
fn pattern_play_row_has_soft_full_width_tint() {
    use loomtrak::ui::fb::PLAY_ROW_BG;
    use loomtrak::ui::layout::{PAT_CELL_W, PAT_CENTER_ROW, PAT_ROW_H};
    let mut app = make_app(Module::new(1));
    app.screen = Screen::Pattern;
    app.cursor_row = 4;
    app.execute_action(Action::PlaySong);
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let _ = app.lock().row;
    let row_y = PAT_ROWS_Y + PAT_CENTER_ROW * PAT_ROW_H;
    // Sample the gaps between cells across the grid (slots 0..5 stay clear of
    // the right-edge row scrollbar).
    let xs: Vec<i32> = (0..6)
        .map(|slot| PAT_GUTTER + slot * PAT_CELL_W + 80)
        .collect();
    for &x in &xs {
        let px = frame.px[((row_y + 5) as usize) * SCREEN_W + x as usize];
        assert_eq!(px, PLAY_ROW_BG, "play-row tint missing at x={x}");
    }
    // The tint stays under the cursor when the cursor sits on the playing row.
    let playing_row = app.lock().row;
    app.cursor_row = playing_row;
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for &x in &xs {
        let px = frame.px[((row_y + 5) as usize) * SCREEN_W + x as usize];
        assert_eq!(
            px, PLAY_ROW_BG,
            "play-row tint hidden by cursor row at x={x}"
        );
    }
}

#[test]
fn pattern_channel_lanes_have_alternating_backgrounds() {
    use loomtrak::ui::fb::BLACK;
    use loomtrak::ui::layout::{PAT_CELL_W, PAT_GUTTER, PAT_ROWS_Y, PAT_ROW_H};
    fn lane_background(frame: &loomtrak::ui::fb::Frame, slot: usize) -> u32 {
        let x0 = PAT_GUTTER + slot as i32 * PAT_CELL_W;
        let y0 = PAT_ROWS_Y + 2 * PAT_ROW_H;
        let mut counts = std::collections::HashMap::new();
        for y in y0..y0 + PAT_ROW_H {
            for x in x0..x0 + PAT_CELL_W - 2 {
                let px = frame.px[y as usize * SCREEN_W + x as usize];
                *counts.entry(px).or_insert(0usize) += 1;
            }
        }
        counts
            .into_iter()
            .max_by_key(|&(_, n)| n)
            .map(|(c, _)| c)
            .unwrap()
    }
    let luma = |c: u32| (((c >> 16) & 0xff) + ((c >> 8) & 0xff) + (c & 0xff)) as i32;

    let mut app = make_app(Module::new(8));
    app.screen = Screen::Pattern;
    app.cursor_row = 10; // test row 2 is a normal, non-cursor row
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let dark = lane_background(&frame, 0); // CH01 (odd channel number) = darker
    let light = lane_background(&frame, 1); // CH02 = subtle tint
    assert_eq!(dark, BLACK);
    assert_eq!(lane_background(&frame, 2), dark);
    assert_eq!(lane_background(&frame, 3), light);
    assert_ne!(dark, light);
    assert!(
        luma(light) > luma(dark) && luma(light) - luma(dark) <= 90,
        "lane shading should be subtle: dark={dark:06X} light={light:06X}"
    );

    // Shading follows the real channel number when scrolled: slot 0 is CH02
    // (lighter) and slot 1 is CH03 (darker).
    app.scroll_channel = 1;
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(lane_background(&frame, 0), light);
    assert_eq!(lane_background(&frame, 1), dark);
}

#[test]
fn pattern_beat_and_bar_rows_have_subtle_background_bands() {
    use loomtrak::ui::fb::BLACK;
    use loomtrak::ui::layout::{PAT_CELL_W, PAT_GUTTER, PAT_ROWS_Y, PAT_ROW_H};
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Pattern;
    app.cursor_row = 7; // keep sampled rows free of the stronger cursor row
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let bg = |row: usize| -> u32 {
        // The 2px gap between CH01 and CH02 is never covered by glyphs or
        // lane stripes, so it shows the pure row background.
        let x = PAT_GUTTER + PAT_CELL_W - 2;
        let y = PAT_ROWS_Y + row as i32 * PAT_ROW_H + PAT_ROW_H / 2;
        frame.px[y as usize * SCREEN_W + x as usize]
    };
    let luma = |c: u32| (((c >> 16) & 0xff) + ((c >> 8) & 0xff) + (c & 0xff)) as i32;
    assert_eq!(bg(1), BLACK);
    assert_eq!(bg(2), BLACK);
    assert_eq!(bg(5), BLACK);
    let beat = bg(4);
    let bar = bg(16);
    assert_eq!(beat, bg(8), "all ordinary beat rows share one tint");
    assert_eq!(bar, bg(0), "bar rows share the stronger tint");
    assert_ne!(beat, BLACK);
    assert!(
        luma(BLACK) < luma(beat) && luma(beat) < luma(bar) && luma(bar) <= 130,
        "row bands should stay readable but below selection: beat={beat:06X} bar={bar:06X}"
    );
    // Cursor-row highlight remains distinct and overrides the beat band.
    app.cursor_row = 4;
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let x = PAT_GUTTER + PAT_CELL_W - 2;
    let y = PAT_ROWS_Y + 4 * PAT_ROW_H + PAT_ROW_H / 2;
    assert_eq!(
        frame.px[y as usize * SCREEN_W + x as usize],
        0x001A40,
        "cursor row should stay distinct from the beat background"
    );
}

#[test]
fn pattern_selection_frame_loop_toggle_and_f5_preview() {
    let mut m = Module::new(4);
    m.channels = 4;
    for (i, ins) in m.instruments.iter_mut().take(4).enumerate() {
        *ins = Instrument {
            name: format!("I{}", i + 1),
            sample_map: [0; 96],
            samples: vec![Sample {
                name: "dc".into(),
                data: vec![0.5; 64].into(),
                volume: 64,
                panning: 128,
                loop_start: 0,
                loop_length: 64,
                loop_type: LoopType::Forward,
                bits: 16,
                ..Sample::default()
            }],
            ..Instrument::default()
        };
    }
    for ch in 0..4 {
        m.patterns[0].set(
            4,
            ch,
            4,
            Cell {
                note: 49,
                instrument: (ch + 1) as u8,
                ..Cell::default()
            },
        );
    }
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    // Two selected channels (CH02-CH03) over rows 04-06.
    let sel = PatternSelection {
        anchor_row: 4,
        anchor_ch: 1,
        row: 6,
        ch: 2,
    };
    app.pattern_sel = Some(sel);

    // The selection frame outlines the visible block and exposes a Loop?
    // checkbox hotspot inside its bottom-right corner.
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let geo = {
        let eng = app.lock();
        app.pattern_selection_frame(&eng.module)
            .expect("selection frame geometry")
    };
    assert_eq!(geo.x, PAT_GUTTER + PAT_CELL_W - 1);
    assert_eq!(geo.y, PAT_ROWS_Y + 4 * PAT_ROW_H);
    assert_eq!(geo.w, 2 * PAT_CELL_W);
    assert_eq!(geo.h, 3 * PAT_ROW_H);
    let px = |f: &loomtrak::ui::fb::Frame, x: i32, y: i32| -> u32 {
        f.px[(y as usize) * SCREEN_W + x as usize]
    };
    let frame_col = WHITE;
    assert_eq!(px(&frame, geo.x + 10, geo.y), frame_col);
    assert_eq!(px(&frame, geo.x + 10, geo.y + geo.h - 1), frame_col);
    assert_eq!(px(&frame, geo.x, geo.y + 10), frame_col);
    assert_eq!(px(&frame, geo.x + geo.w - 1, geo.y + 10), frame_col);
    let toggle = spots
        .iter()
        .find(|h| h.action == Action::ToggleSelectionLoop)
        .map(|h| (h.x, h.y, h.w, h.h))
        .expect("Loop? checkbox hotspot");
    assert_eq!(toggle, geo.toggle);
    app.hotspots = spots;

    // Clicking the checkbox toggles Loop? without disturbing the selection or
    // starting a cell click audition.
    let (bx, by, bw, bh) = toggle;
    let (cx, cy) = (bx + bw / 2, by + bh / 2);
    app.handle_mouse(cx, cy, true, false, None);
    app.handle_mouse(cx, cy, false, false, None);
    assert!(app.pattern_sel_loop);
    assert_eq!(app.pattern_sel, Some(sel));
    assert!(!app.lock().playing);

    // Armed frame turns yellow and keeps the Loop? checkbox hotspot.
    let (frame2, spots2) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(px(&frame2, geo.x + 10, geo.y), YELLOW);
    assert!(spots2
        .iter()
        .any(|h| h.action == Action::ToggleSelectionLoop));
    app.hotspots = spots2;

    // F5 plays only the selected rows in a loop with only selected channels
    // audible.
    app.handle_keys(&[Key::F5], false, false);
    {
        let mut eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.preview_channels, Some((1, 3)));
        assert_eq!(eng.loop_rows, Some((4, 7)));
        assert_eq!(eng.pattern_index, 0);
        assert_eq!(eng.row, 4);
        let mut buf = vec![0.0f32; 2048 * 2];
        eng.render(&mut buf);
        assert!(
            eng.vu_l[1] > 0.01 && eng.vu_l[2] > 0.01,
            "selected channels should be audible: ch1={} ch2={}",
            eng.vu_l[1],
            eng.vu_l[2]
        );
        assert_eq!(eng.vu_l[0], 0.0, "unselected CH01 must stay silent");
        assert_eq!(eng.vu_l[3], 0.0, "unselected CH04 must stay silent");
        let mut long = vec![0.0f32; 150_000 * 2];
        eng.render(&mut long);
        assert!(
            (4..7).contains(&eng.row),
            "F5 selection preview escaped the row loop: row {}",
            eng.row
        );
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Selection preview (loop)"));

    // Unchecking Loop? while the selection loop is sounding stops it
    // immediately; the box state and audio cannot disagree.
    assert!(click_spot(&mut app, Action::ToggleSelectionLoop));
    assert!(!app.pattern_sel_loop);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (4, 6, 1, 2));
    {
        let eng = app.lock();
        assert!(
            !eng.playing,
            "unchecking Loop? must stop the active selection loop"
        );
        assert_eq!(eng.preview_channels, None);
        assert_eq!(eng.loop_rows, None);
    }

    // Unchecking Loop? restores normal song playback on F5.
    app.handle_keys(&[Key::F5], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert_eq!(eng.preview_channels, None);
        assert_eq!(eng.loop_rows, None);
    }
    app.execute_action(Action::Stop);

    // Re-arm, then clear the block with Esc: Loop? resets and F5 plays song.
    assert!(click_spot(&mut app, Action::ToggleSelectionLoop));
    assert!(app.pattern_sel_loop);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.pattern_sel.is_none());
    assert!(!app.pattern_sel_loop);
    app.handle_keys(&[Key::F5], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
    }
    app.execute_action(Action::Stop);
}

#[test]
fn pattern_row_number_selection_previews_all_channels_for_selected_rows() {
    let mut m = Module::new(4);
    m.channels = 4;
    for (i, ins) in m.instruments.iter_mut().take(4).enumerate() {
        *ins = Instrument {
            name: format!("I{}", i + 1),
            sample_map: [0; 96],
            samples: vec![Sample {
                name: "dc".into(),
                data: vec![0.5; 64].into(),
                volume: 64,
                panning: 128,
                loop_start: 0,
                loop_length: 64,
                loop_type: LoopType::Forward,
                bits: 16,
                ..Sample::default()
            }],
            ..Instrument::default()
        };
    }
    for ch in 0..4 {
        m.patterns[0].set(
            4,
            ch,
            4,
            Cell {
                note: 49,
                instrument: (ch + 1) as u8,
                ..Cell::default()
            },
        );
    }
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    let gutter_x = 5;
    let row_y = |r: usize| PAT_ROWS_Y + r as i32 * PAT_ROW_H + 5;

    // A single click on a hexadecimal row number selects that whole line
    // across every channel and persists after release without cell audition.
    app.handle_mouse(gutter_x, row_y(2), true, false, None);
    app.handle_mouse(gutter_x, row_y(2), false, false, None);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (2, 2, 0, 3));
    assert_eq!(app.cursor_row, 2);
    assert!(!app.pattern_drag_active);
    assert!(!app.pattern_row_drag);
    assert!(
        !app.lock().playing,
        "row header click must not audition a cell"
    );

    // Dragging down the row-number gutter extends the whole-line selection.
    app.handle_mouse(gutter_x, row_y(4), true, false, None);
    app.handle_mouse(gutter_x, row_y(6), true, false, None);
    app.handle_mouse(gutter_x, row_y(6), false, false, None);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (4, 6, 0, 3));
    assert_eq!(app.cursor_row, 6);
    assert!(!app.pattern_drag_active);
    assert!(!app.pattern_row_drag);
    assert!(app.status_message().unwrap_or("").contains("rows 04-06"));

    // The shared selection frame wraps every channel column and exposes the
    // Loop? checkbox.
    let geo = {
        let eng = app.lock();
        app.pattern_selection_frame(&eng.module)
            .expect("row selection frame")
    };
    assert_eq!(geo.x, PAT_GUTTER - 1);
    assert_eq!(geo.w, 4 * PAT_CELL_W);
    assert_eq!(geo.y, PAT_ROWS_Y + 4 * PAT_ROW_H);
    assert_eq!(geo.h, 3 * PAT_ROW_H);
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::ToggleSelectionLoop));
    let px = |f: &loomtrak::ui::fb::Frame, x: i32, y: i32| -> u32 {
        f.px[(y as usize) * SCREEN_W + x as usize]
    };
    assert_eq!(px(&frame, geo.x + 10, geo.y), WHITE);
    assert_eq!(px(&frame, geo.x + geo.w - 1, geo.y + 10), WHITE);
    app.hotspots = spots;

    assert!(click_spot(&mut app, Action::ToggleSelectionLoop));
    assert!(app.pattern_sel_loop);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (4, 6, 0, 3));

    // F5 loops the selected rows with all channels audible.
    app.handle_keys(&[Key::F5], false, false);
    {
        let mut eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.preview_channels, Some((0, 4)));
        assert_eq!(eng.loop_rows, Some((4, 7)));
        assert_eq!(eng.row, 4);
        let mut buf = vec![0.0f32; 2048 * 2];
        eng.render(&mut buf);
        for ch in 0..4 {
            assert!(
                eng.vu_l[ch] > 0.01,
                "selected row-line preview should play CH{}: {}",
                ch + 1,
                eng.vu_l[ch]
            );
        }
        let mut long = vec![0.0f32; 150_000 * 2];
        eng.render(&mut long);
        assert!(
            (4..7).contains(&eng.row),
            "row selection preview escaped the row loop: row {}",
            eng.row
        );
    }
    // Clearing the line selection with Esc also stops its active loop.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.pattern_sel.is_none());
    assert!(!app.pattern_sel_loop);
    {
        let eng = app.lock();
        assert!(!eng.playing, "clearing the selection must stop its loop");
        assert_eq!(eng.preview_channels, None);
        assert_eq!(eng.loop_rows, None);
    }
}

#[test]
fn pattern_selection_frame_transpose_buttons_follow_scale_lock() {
    let mut m = Module::new(4);
    m.channels = 4;
    {
        let pat = &mut m.patterns[0];
        for (row, note) in [(2usize, 49u8), (3, 51)] {
            pat.set(
                row,
                0,
                4,
                Cell {
                    note,
                    instrument: 1,
                    ..Cell::default()
                },
            );
        }
    }
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    let minor = JAM_SCALES.iter().position(|s| s.0 == "MINOR").unwrap();
    app.lock().module.set_song_scale(0, minor, true);
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 2,
        anchor_ch: 0,
        row: 3,
        ch: 0,
    });
    app.cursor_row = 0;
    app.cursor_channel = 0;

    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let geo = {
        let eng = app.lock();
        app.pattern_selection_frame(&eng.module)
            .expect("selection frame")
    };
    // A single-channel selection (82 px) still fits the whole button bar.
    assert!(geo.transpose_up.0 + geo.transpose_up.2 <= geo.x + geo.w);
    assert_eq!(geo.transpose_down.2, 12);
    assert_eq!(geo.transpose_up.2, 12);
    assert!(geo.transpose_down.0 > geo.toggle.0 + geo.toggle.2);
    let spot_rect = |action: Action| {
        spots
            .iter()
            .find(|h| h.action == action)
            .map(|h| (h.x, h.y, h.w, h.h))
    };
    assert_eq!(spot_rect(Action::ToggleSelectionLoop), Some(geo.toggle));
    assert_eq!(
        spot_rect(Action::SelectionTranspose(1)),
        Some(geo.transpose_up)
    );
    assert_eq!(
        spot_rect(Action::SelectionTranspose(-1)),
        Some(geo.transpose_down)
    );
    let px = |f: &loomtrak::ui::fb::Frame, x: i32, y: i32| -> u32 {
        f.px[(y as usize) * SCREEN_W + x as usize]
    };
    let (ux, uy, uw, uh) = geo.transpose_up;
    assert_eq!(
        px(&frame, ux + uw / 2, uy + uh / 2),
        WHITE,
        "up arrow triangle should be drawn inside the button"
    );
    app.hotspots = spots;

    let note_at = |app: &App, row: usize| app.lock().module.patterns[0].get(row, 0, 4).note;

    // Scale LOCK on: C-4 -> D-4 (+2 semitones), D-4 -> Eb-4 (+1 semitone).
    assert!(click_spot(&mut app, Action::SelectionTranspose(1)));
    assert_eq!(note_at(&app, 2), 51);
    assert_eq!(note_at(&app, 3), 52);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (2, 3, 0, 0));
    assert_eq!(app.cursor_row, 0);
    assert!(
        !app.lock().playing,
        "transpose button must not audition a cell"
    );
    assert!(app.status_message().unwrap_or("").contains("scale step(s)"));

    // The drawn geometry itself is hit-tested before the pattern cell below:
    // clicking ▼ twice steps D-4 / Eb-4 back down to Bb-3 / C-4.
    for _ in 0..2 {
        let (dx, dy, dw, dh) = geo.transpose_down;
        let (cx, cy) = (dx + dw / 2, dy + dh / 2);
        app.handle_mouse(cx, cy, true, false, None);
        app.handle_mouse(cx, cy, false, false, None);
    }
    assert_eq!(note_at(&app, 2), 47);
    assert_eq!(note_at(&app, 3), 49);
    assert!(app.pattern_sel.is_some());
    assert_eq!(app.cursor_row, 0);
    assert_eq!(app.cursor_channel, 0);

    // Scale LOCK off: the same buttons transpose chromatically.
    app.lock().module.scale_lock = false;
    assert!(click_spot(&mut app, Action::SelectionTranspose(1)));
    assert_eq!(note_at(&app, 2), 48);
    assert_eq!(note_at(&app, 3), 50);
    assert!(app.status_message().unwrap_or("").contains("semitone(s)"));

    // The keyboard shortcut (Ctrl+Shift+Up) follows the same locked-scale rule.
    app.lock().module.scale_lock = true;
    app.lock().module.patterns[0].set(
        2,
        0,
        4,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    app.lock().module.patterns[0].set(
        3,
        0,
        4,
        Cell {
            note: 51,
            instrument: 1,
            ..Cell::default()
        },
    );
    app.handle_keys(&[Key::Up], true, true);
    assert_eq!(note_at(&app, 2), 51);
    assert_eq!(note_at(&app, 3), 52);
}

#[test]
fn pattern_channel_header_shows_solo_badge_like_mute() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Pattern;
    app.cursor_channel = 0;
    let header_x = |ch: usize| PAT_GUTTER + ch as i32 * PAT_CELL_W;
    // The non-compact badge ("SOLO" / "MUTE") starts at header x + 44.
    let badge_area_has = |frame: &loomtrak::ui::fb::Frame, ch: usize, want: u32| -> bool {
        let x0 = header_x(ch) + 44;
        let y0 = PAT_HEADER_Y + 1;
        (y0..y0 + 9)
            .any(|y| (x0..x0 + 32).any(|x| frame.px[(y as usize) * SCREEN_W + x as usize] == want))
    };
    let render_frame = |app: &App| {
        let eng = app.lock();
        render::render(app, &eng).0
    };

    // Idle header shows the VU meter, not a status badge.
    let frame = render_frame(&app);
    assert!(!badge_area_has(&frame, 1, YELLOW));
    assert!(!badge_area_has(&frame, 1, loomtrak::ui::fb::RED));

    // Soloed CH02 shows the yellow SOLO badge in place of its VU meter.
    app.lock().solo[1] = true;
    let frame = render_frame(&app);
    assert!(
        badge_area_has(&frame, 1, YELLOW),
        "soloed channel header should show the SOLO badge"
    );
    assert!(!badge_area_has(&frame, 2, YELLOW));

    // Explicit mute still renders MUTE (red) and takes precedence over solo.
    app.lock().mute[1] = true;
    let frame = render_frame(&app);
    assert!(!badge_area_has(&frame, 1, YELLOW));
    assert!(
        badge_area_has(&frame, 1, loomtrak::ui::fb::RED),
        "muted channel header should show red MUTE"
    );
}

#[test]
fn pattern_group_member_channels_get_accent_tinted_background() {
    let mut m = Module::new(8);
    m.channel_groups = vec![ChannelGroup {
        name: "RIFF+STA".into(),
        start: 0,
        count: 2,
        collapsed: false,
    }];
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    app.cursor_row = 0;
    let lanes = app.lock().module.pattern_lanes();
    let slot_of = |ch: usize| {
        lanes
            .iter()
            .position(|lane| matches!(lane, PatternLane::Channel(c) if *c == ch))
            .expect("channel lane")
    };
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    // Row 1 is a plain (non-beat, non-cursor) black row; its top pixel is
    // lane background with no glyph. The group starts at channel 0 (accent 0).
    let bg_px = |ch: usize| {
        let x = PAT_GUTTER + slot_of(ch) as i32 * PAT_CELL_W + 1;
        let y = PAT_ROWS_Y + PAT_ROW_H;
        frame.px[(y as usize) * SCREEN_W + x as usize]
    };
    // Grouped CH01 (even lane) carries a clearly present cyan-tinted background.
    let grouped = bg_px(0);
    assert_ne!(
        grouped, 0,
        "grouped member lane should be tinted, not black"
    );
    let (r, g, b) = (
        (grouped >> 16) & 0xFF,
        (grouped >> 8) & 0xFF,
        grouped & 0xFF,
    );
    assert!(
        g >= 30 && b >= 30 && g + b > 2 * r,
        "grouped lane should carry the group's cyan accent tint: {grouped:#08x}"
    );
    // The adjacent grouped lane (odd parity) is tinted too and still differs
    // slightly thanks to the alternating lane shade.
    let grouped_odd = bg_px(1);
    assert_ne!(grouped_odd, 0);
    assert_ne!(grouped_odd, grouped);
    let (_, g2, b2) = (
        (grouped_odd >> 16) & 0xFF,
        (grouped_odd >> 8) & 0xFF,
        grouped_odd & 0xFF,
    );
    assert!(
        g2 >= 25 && b2 >= 25,
        "odd grouped lane tint: {grouped_odd:#08x}"
    );
    // Channel 3 (even lane index) is outside the group: plain black background.
    assert_eq!(bg_px(2), 0);
}

#[test]
fn pattern_selection_frame_shift_transpose_moves_whole_octave() {
    let mut m = Module::new(4);
    m.channels = 4;
    {
        let pat = &mut m.patterns[0];
        for (row, note) in [(2usize, 49u8), (3, 51), (4, 50)] {
            pat.set(
                row,
                0,
                4,
                Cell {
                    note,
                    instrument: 1,
                    ..Cell::default()
                },
            );
        }
    }
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 2,
        anchor_ch: 0,
        row: 4,
        ch: 0,
    });
    let geo = {
        let eng = app.lock();
        app.pattern_selection_frame(&eng.module)
            .expect("selection frame")
    };
    let note_at = |app: &App, row: usize| app.lock().module.patterns[0].get(row, 0, 4).note;
    let shift_click = |app: &mut App, rect: (i32, i32, i32, i32)| {
        let (x, y, w, h) = rect;
        let (cx, cy) = (x + w / 2, y + h / 2);
        app.handle_mouse(cx, cy, true, true, None);
        app.handle_mouse(cx, cy, false, true, None);
    };

    // LOCK off: Shift+click on ▲/▼ transposes by ±12 semitones.
    shift_click(&mut app, geo.transpose_up);
    assert_eq!(note_at(&app, 2), 61);
    assert_eq!(note_at(&app, 3), 63);
    assert_eq!(note_at(&app, 4), 62);
    assert!(app.status_message().unwrap_or("").contains("+1 octave(s)"));
    shift_click(&mut app, geo.transpose_down);
    assert_eq!(note_at(&app, 2), 49);
    assert_eq!(note_at(&app, 3), 51);
    assert_eq!(note_at(&app, 4), 50);

    // LOCK on (C minor): in-scale notes move a clean octave; the out-of-scale
    // C#-4 (50) is snapped into the scale at C-5 (61).
    let minor = JAM_SCALES.iter().position(|s| s.0 == "MINOR").unwrap();
    app.lock().module.set_song_scale(0, minor, true);
    shift_click(&mut app, geo.transpose_up);
    assert_eq!(note_at(&app, 2), 61);
    assert_eq!(note_at(&app, 3), 63);
    assert_eq!(note_at(&app, 4), 61);
    let mask = app.lock().module.scale_mask();
    for row in 2..=4 {
        assert!(
            note_in_scale_mask(note_at(&app, row), 0, mask),
            "row {row} note {} should stay in scale",
            note_at(&app, row)
        );
    }
    shift_click(&mut app, geo.transpose_down);
    assert_eq!(note_at(&app, 2), 49);
    assert_eq!(note_at(&app, 3), 51);
    // C#-4 snapped to C-5 on the way up, so coming back down lands on C-4.
    assert_eq!(note_at(&app, 4), 49);
    assert_eq!(app.pattern_sel.unwrap().bounds(), (2, 4, 0, 0));
    assert!(!app.lock().playing);
}

#[test]
fn pattern_tools_humanize_and_groove_share_mcp_transform_semantics() {
    let mut m = Module::new(4);
    m.channels = 4;
    m.patterns[0].resize_rows(16, 4);
    for r in 0..4 {
        m.patterns[0].set(
            r,
            0,
            4,
            Cell {
                note: 49 + r as u8,
                instrument: 1,
                volume: 0x10 + 56,
                ..Cell::default()
            },
        );
    }
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 3,
        ch: 0,
    });

    // HUMANIZE: seed + timing delay + pan jitter share the MCP transform.
    app.open_pattern_tools();
    app.pattern_tools_select(6);
    if let Some(Dialog::PatternTools(st)) = app.dialog.as_mut() {
        st.hum_amount = 1;
        st.hum_timing = 15;
        st.hum_pan = 16;
        st.hum_seed = 7;
    }
    app.pattern_tools_apply();
    assert!(app.dialog.is_none());
    let pat_after_hum = app.lock().module.patterns[0].clone();
    let mut delayed = 0;
    let mut panned = 0;
    let mut vol_changed = false;
    for r in 0..4 {
        let cell = pat_after_hum.get(r, 0, 4);
        if cell.effect == FX_EXTENDED && (cell.param & 0xF0) == 0xD0 {
            delayed += 1;
        }
        if cell.effect == 0x08 {
            panned += 1;
        }
        if cell.volume != 0x10 + 56 {
            vol_changed = true;
        }
    }
    assert!(delayed > 0, "humanize timing should write EDx delays");
    assert!(vol_changed, "humanize velocity should jitter volumes");
    assert!(
        panned > 0 || delayed == 4,
        "free-effect rows may get 8xx pan"
    );
    assert!(app.undo_label().is_some());
    app.do_undo();
    app.clamp_all();
    assert_eq!(app.lock().module.patterns[0].get(0, 0, 4).volume, 0x10 + 56);
    assert_eq!(app.lock().module.patterns[0].get(1, 0, 4).effect, 0);

    // GROOVE: swing odd rows, accent every 4, ghost every 4 at offset 2.
    app.open_pattern_tools();
    app.pattern_tools_select(7);
    if let Some(Dialog::PatternTools(st)) = app.dialog.as_mut() {
        st.groove_swing = 2;
        st.groove_accent_every = 4;
        st.groove_accent = 8;
        st.groove_ghost_every = 4;
        st.groove_ghost_offset = 2;
        st.groove_ghost_vel = 20;
    }
    let undo_before = app.undo.len();
    app.pattern_tools_apply();
    assert!(app.dialog.is_none());
    assert_eq!(app.undo.len(), undo_before + 1);
    {
        let eng = app.lock();
        let p = &eng.module.patterns[0];
        assert_eq!(p.get(0, 0, 4).volume, 0x10 + 64);
        assert_eq!(p.get(1, 0, 4).effect, FX_EXTENDED);
        assert_eq!(p.get(1, 0, 4).param, 0xD2);
        assert_eq!(p.get(2, 0, 4).volume, 0x10 + 20);
    }
    // The rendered modal lists all 8 tools including HUMANIZE and GROOVE.
    app.open_pattern_tools();
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::PatternToolSelect(6)));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::PatternToolSelect(7)));
    app.execute_action(Action::PatternToolCancel);
}
