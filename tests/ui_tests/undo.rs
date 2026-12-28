//! Undo/redo buttons, history and shared PCM memory.

use super::*;

#[test]
fn global_undo_redo_buttons_and_mixed_pattern_module_history() {
    let mut m = build_demo_song();
    let mut alt = m.instruments[0].samples[0].clone();
    alt.name = "Alt".into();
    m.instruments[0].samples.push(alt);
    let mut app = make_app(m);
    app.undo.clear();
    app.redo.clear();

    // Pattern edit -> pattern-level snapshot.
    app.screen = Screen::Pattern;
    app.edit_mode = true;
    app.cursor_row = 0;
    app.cursor_channel = 0;
    app.cursor_pos = 0;
    app.octave = 4;
    app.handle_keys(&[Key::Z], false, false);
    let channels = app.lock().module.channels;
    assert_eq!(app.lock().module.patterns[0].get(0, 0, channels).note, 49);
    assert_eq!(app.undo.len(), 1);

    // Sample-map click -> module-level snapshot.
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    app.execute_action(Action::InstrumentTab(1));
    assert_eq!(app.lock().module.instruments[0].sample_map[0], 0);
    let mx = loomtrak::ui::layout::INS_MAP_X + 4;
    let my = loomtrak::ui::layout::INS_MAP_Y + 4;
    app.handle_mouse(mx, my, true, false, None);
    app.handle_mouse(mx, my, false, false, None);
    assert_eq!(app.lock().module.instruments[0].sample_map[0], 1);
    assert_eq!(app.undo.len(), 2);

    // Sidebar Undo/Redo buttons are always visible on every screen.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let undo_spot = spots
        .iter()
        .find(|h| h.action == Action::Undo && h.x >= 640)
        .cloned()
        .expect("sidebar Undo button");
    assert!(spots.iter().any(|h| h.action == Action::Redo && h.x >= 640));
    app.hotspots = spots;
    let (ux, uy) = (undo_spot.x + undo_spot.w / 2, undo_spot.y + undo_spot.h / 2);
    app.handle_mouse(ux, uy, true, false, None);
    app.handle_mouse(ux, uy, false, false, None);
    assert_eq!(app.lock().module.instruments[0].sample_map[0], 0);
    assert_eq!(app.undo.len(), 1);

    // Ctrl+Z reaches the older pattern snapshot; Ctrl+Shift+Z redoes both.
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.patterns[0].get(0, 0, channels).note, 0);
    app.handle_keys(&[Key::Z], true, true);
    assert_eq!(app.lock().module.patterns[0].get(0, 0, channels).note, 49);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let redo_spot = spots
        .iter()
        .find(|h| h.action == Action::Redo && h.x >= 640)
        .cloned()
        .expect("sidebar Redo button after undo");
    app.hotspots = spots;
    let (rx, ry) = (redo_spot.x + redo_spot.w / 2, redo_spot.y + redo_spot.h / 2);
    app.handle_mouse(rx, ry, true, false, None);
    app.handle_mouse(rx, ry, false, false, None);
    assert_eq!(app.lock().module.instruments[0].sample_map[0], 1);

    // Undo/Redo remain accessible from the persistent Inspector on Pattern screen.
    app.screen = Screen::Pattern;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::Undo && h.x >= 686));
    assert!(spots.iter().any(|h| h.action == Action::Redo && h.x >= 686));

    // Destructive sample operation is undoable and redoable.
    app.screen = Screen::Sample;
    let before_data = app.lock().module.instruments[0].samples[0].data.clone();
    app.execute_action(Action::SampleReverse);
    assert_eq!(
        app.lock().module.instruments[0].samples[0].data.raw()[0],
        *before_data.raw().last().unwrap()
    );
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(
        app.lock().module.instruments[0].samples[0].data,
        before_data
    );
    // Envelope flag toggle undo.
    app.undo.clear();
    app.redo.clear();
    app.screen = Screen::Instrument;
    let flags_before = app.lock().module.instruments[0].vol_env.flags;
    app.execute_action(Action::EnvToggle(EnvKind::Vol, EnvelopeFlag::On as u8));
    assert_ne!(app.lock().module.instruments[0].vol_env.flags, flags_before);
    app.do_undo();
    assert_eq!(app.lock().module.instruments[0].vol_env.flags, flags_before);
}

#[test]
fn global_undo_covers_orders_arranger_song_params_and_renames() {
    let mut app = make_app(build_demo_song());
    app.undo.clear();
    app.redo.clear();

    // Order list structural edits.
    let orders_before = app.lock().module.orders.clone();
    app.execute_action(Action::OrderAdd);
    assert_eq!(app.lock().module.orders.len(), orders_before.len() + 1);
    app.do_undo();
    assert_eq!(app.lock().module.orders, orders_before);
    app.do_redo();
    assert_eq!(app.lock().module.orders.len(), orders_before.len() + 1);

    // Arranger lane override.
    app.execute_action(Action::Tab(Screen::Arranger));
    app.set_arranger_lane(0, 1, LaneRef::Off);
    assert_eq!(app.lock().module.lane_ref(0, 1), LaneRef::Off);
    app.do_undo();
    assert_eq!(app.lock().module.lane_ref(0, 1), LaneRef::Primary);

    // Song tempo / pattern rows.
    let bpm_before = app.lock().module.bpm;
    app.adjust_song_param("bpm", 5);
    assert_eq!(app.lock().module.bpm, bpm_before + 5);
    app.do_undo();
    assert_eq!(app.lock().module.bpm, bpm_before);
    let pat_idx = {
        let eng = app.lock();
        app.current_pattern_index(&eng.module)
    };
    let rows_before = app.lock().module.patterns[pat_idx].rows;
    app.adjust_song_param("rows", 4);
    assert_eq!(app.lock().module.patterns[pat_idx].rows, rows_before + 4);
    app.do_undo();
    assert_eq!(app.lock().module.patterns[pat_idx].rows, rows_before);

    // Prompt rename is undoable.
    let old_name = app.lock().module.name.clone();
    app.dialog = Some(Dialog::Prompt {
        title: "Module name".into(),
        value: "Undo Test".into(),
        action: PromptAction::RenameModule,
        max_len: 20,
        help: String::new(),
    });
    app.commit_prompt();
    assert_eq!(app.lock().module.name, "Undo Test");
    app.do_undo();
    assert_eq!(app.lock().module.name, old_name);

    // Starter Kit load restores the previous instrument bank on undo.
    app.undo.clear();
    app.redo.clear();
    let ins28_before = app.lock().module.instruments[27].name.clone();
    app.load_starter_kit();
    assert_eq!(app.lock().module.instruments[27].name, "Impact");
    app.do_undo();
    assert_eq!(app.lock().module.instruments[27].name, ins28_before);
}

#[test]
fn undo_history_shares_sample_pcm_and_counts_only_its_own_buffers() {
    // 35 MiB of PCM: two distinct buffers owned by the history exceed the
    // 64 MiB budget, a single one does not.
    let frames = 35 * 1024 * 1024 / 4;
    let mut m = Module::new(1);
    m.instruments[0] = Instrument {
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "big".into(),
            data: vec![0.1; frames].into(),
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    let mut app = make_app(m);

    // Edits that do not touch the sample share its buffer with the live
    // module: every step is kept (bounded by the entry cap only) instead of
    // the history collapsing to one or two steps for a large module.
    for i in 0..150 {
        app.lock().module.bpm = 100 + (i % 100) as u16;
        app.push_module_undo("tempo");
    }
    assert_eq!(app.undo.len(), App::UNDO_MAX_ENTRIES);
    {
        let eng = app.lock();
        let live = &eng.module.instruments[0].samples[0].data;
        assert!(live.is_shared());
        assert!(app.undo.iter().all(|entry| matches!(&entry.kind,
            UndoKind::Module(snap) if snap.module.instruments[0].samples[0].data.ptr_eq(live))));
    }

    // Sample edits copy-on-write, leaving the previous buffer to the history
    // alone: the byte budget applies again.
    // (Snapshots are taken before the edit they guard, as the editors do.)
    for step in 0..6u32 {
        app.push_module_undo("sample edit");
        let mut eng = app.lock();
        eng.module.instruments[0].samples[0].data.raw_mut()[0] = 0.2 + 0.1 * step as f32;
        eng.module.modified = true;
    }
    // The original buffer plus one per earlier sample edit are owned by the
    // history alone (6 x 35 MiB); trimming leaves the newest snapshot (its
    // buffer is still the live one, so it costs nothing) plus the single
    // previous buffer that fits the budget.
    assert_eq!(app.undo.len(), 2, "undo depth after budget trimming");
    let owned: usize = {
        let eng = app.lock();
        let live = &eng.module.instruments[0].samples[0].data;
        app.undo
            .iter()
            .filter_map(|entry| match &entry.kind {
                UndoKind::Module(snap) => Some(&snap.module.instruments[0].samples[0].data),
                UndoKind::Pattern(_) => None,
            })
            .filter(|pcm| !pcm.ptr_eq(live))
            .map(|pcm| pcm.heap_bytes())
            .sum()
    };
    // Trimming runs when a snapshot is pushed; the edit that follows can turn
    // one more shared buffer into a history-owned one before the next trim.
    let buffer = 35 * 1024 * 1024usize;
    assert!(
        owned <= App::UNDO_MAX_BYTES + buffer,
        "history owns {owned} bytes"
    );
    assert!(owned <= 2 * buffer, "history owns {owned} bytes");
    // Undo still restores the exact audio of each step.
    let before = app.lock().module.instruments[0].samples[0].data.raw()[0];
    app.do_undo();
    let after = app.lock().module.instruments[0].samples[0].data.raw()[0];
    assert!((before - 0.7).abs() < 1e-6, "live value {before}");
    assert!(
        (after - 0.6).abs() < 1e-6,
        "undo must restore the previous audio, got {after}"
    );
    assert_eq!(app.undo.len(), 1);
}
