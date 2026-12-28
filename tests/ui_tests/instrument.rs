//! Instrument editor, envelopes, layers, previews and sample maps.

use super::*;

#[test]
fn instrument_selector_and_keyboard_helpers() {
    let mut app = make_app(build_demo_song());
    // Ctrl+Down selects the next instrument (Kick -> Snare).
    app.handle_keys(&[Key::Down], false, true);
    assert_eq!(app.selected_instrument, 2);
    app.handle_keys(&[Key::Up], false, true);
    assert_eq!(app.selected_instrument, 1);
    // Top-deck instrument next hotspot.
    assert!(click_spot(&mut app, Action::InstrNext));
    assert_eq!(app.selected_instrument, 2);
    // F3 switches to instrument screen; header has < > prev/next buttons.
    app.handle_keys(&[Key::F3], false, false);
    assert_eq!(app.screen, Screen::Instrument);
    let (_, header_spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let prev = header_spots
        .iter()
        .find(|h| h.action == Action::InstrPrev && h.y >= 145)
        .expect("F3 header previous instrument button");
    let next = header_spots
        .iter()
        .find(|h| h.action == Action::InstrNext && h.y >= 145)
        .expect("F3 header next instrument button");
    assert!(prev.x < next.x, "arrows sit next to the instrument name");
    let (px, py) = (prev.x + prev.w / 2, prev.y + prev.h / 2);
    let (nx, ny) = (next.x + next.w / 2, next.y + next.h / 2);
    app.hotspots = header_spots;
    let before_ins = app.selected_instrument;
    app.handle_mouse(nx, ny, true, false, None);
    app.handle_mouse(nx, ny, false, false, None);
    assert_ne!(app.selected_instrument, before_ins);
    let after_next = app.selected_instrument;
    app.handle_mouse(px, py, true, false, None);
    app.handle_mouse(px, py, false, false, None);
    assert_eq!(app.selected_instrument, before_ins);
    assert_ne!(after_next, before_ins);
    app.handle_keys(&[Key::F4], false, false);
    assert_eq!(app.screen, Screen::Grid);
    assert!(!app.lock().playing);
    app.handle_keys(&[Key::F3], false, false);
    assert_eq!(app.screen, Screen::Instrument);
    // F12 orders; F1 opens contextual help without leaving the screen.
    app.handle_keys(&[Key::F12], false, false);
    assert_eq!(app.screen, Screen::Orders);
    app.handle_keys(&[Key::F1], false, false);
    assert_eq!(app.screen, Screen::Orders);
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::Orders)
    );
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.context_help.is_none());
    assert_eq!(app.screen, Screen::Orders);
    app.handle_keys(&[Key::F2], false, false);
    assert_eq!(app.screen, Screen::Pattern);
    // Shift+F5 no longer opens GRID; it acts like plain F5 playback.
    app.handle_keys(&[Key::F5], true, false);
    assert_eq!(app.screen, Screen::Pattern);
    assert!(app.lock().playing);
    app.execute_action(Action::Stop);
    app.handle_keys(&[Key::F4], false, false);
    assert_eq!(app.screen, Screen::Grid);
    app.handle_keys(&[Key::F2], false, false);
    app.handle_keys(&[Key::F5], false, false);
    assert!(app.lock().playing);
    app.execute_action(Action::Stop);
}

#[test]
fn instrument_editor_envelope_mouse_and_sample_map() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Instrument;
    app.select_instrument(1); // Kick: no envelope initially
    app.execute_action(Action::EnvToggle(EnvKind::Vol, EnvelopeFlag::On as u8));
    {
        let eng = app.lock();
        let env = &eng.module.instruments[0].vol_env;
        assert_eq!(env.flags & 1, 1);
        assert_eq!(env.points.len(), 2);
    }
    // Render so instrument layout state is consistent, then click inside the graph.
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let gx = loomtrak::ui::layout::INS_GRAPH_X + 160;
    let gy = loomtrak::ui::layout::INS_GRAPH_Y + 45;
    app.handle_mouse(gx, gy, true, false, None);
    // Drag a little and release.
    app.handle_mouse(gx + 8, gy - 4, true, false, None);
    app.handle_mouse(gx + 8, gy - 4, false, false, None);
    {
        let eng = app.lock();
        let env = &eng.module.instruments[0].vol_env;
        assert_eq!(
            env.points.len(),
            3,
            "clicking empty graph area adds a point"
        );
        assert!(env.points.windows(2).all(|w| w[0].0 <= w[1].0));
    }
    // Toggle sustain/loop flags.
    app.execute_action(Action::EnvToggle(EnvKind::Vol, EnvelopeFlag::Sustain as u8));
    app.execute_action(Action::EnvToggle(EnvKind::Vol, EnvelopeFlag::Loop as u8));
    assert_eq!(
        app.lock().module.instruments[0].vol_env.flags & 0b110,
        0b110
    );

    // Add a second layer (duplicate), then click sample-map cells to cycle mappings.
    app.execute_action(Action::SampleDuplicate);
    assert_eq!(app.lock().module.instruments[0].samples.len(), 2);
    assert_eq!(app.selected_sample, 1);
    app.execute_action(Action::InstrumentTab(1));
    let mcell_x = loomtrak::ui::layout::INS_MAP_X + loomtrak::ui::layout::INS_MAP_CW + 4; // col 1
    let mcell_y = loomtrak::ui::layout::INS_MAP_Y + 4; // row 0
    app.handle_mouse(mcell_x, mcell_y, true, false, None);
    app.handle_mouse(mcell_x, mcell_y, false, false, None);
    {
        let eng = app.lock();
        assert_eq!(eng.module.instruments[0].sample_map[1], 1);
    }
    app.handle_mouse(mcell_x, mcell_y, true, false, None);
    app.handle_mouse(mcell_x, mcell_y, false, false, None);
    assert_eq!(app.lock().module.instruments[0].sample_map[1], 0);
}

#[test]
fn instrument_tabbed_layout_adaptive_inspector_and_toolbar() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    for action in [
        Action::InstrumentTab(0),
        Action::InstrumentTab(1),
        Action::InstrPrev,
        Action::InstrNext,
        Action::RenameInstrument,
        Action::NewInstrument,
        Action::DuplicateInstrument,
        Action::OpenStarterLayerPicker,
        Action::SampleNew,
        Action::SampleImport,
        Action::OpenAudioRecord,
        Action::RenameSample,
        Action::SampleDuplicate,
        Action::SampleDelete,
        Action::MoveSampleNewInstrument,
        Action::SampleLoopCycle,
        Action::SampleBitsCycle,
        Action::NumFieldSelect(NumField::SmpVolume),
        Action::OpenSelectedLayerEditor,
    ] {
        assert!(
            app.hotspots.iter().any(|h| h.action == action),
            "missing instrument hotspot {action:?}"
        );
    }
    assert!(
        !app.hotspots
            .iter()
            .any(|h| h.action == Action::SampleMapAll),
        "sample-map controls stay hidden on the ENVELOPE tab"
    );

    // PgDown/PgUp switch the left instrument-level panel; the MAP tab swaps
    // envelope fields for MAP ALL and hides the audio-field hotspots.
    app.handle_keys(&[Key::PageDown], false, false);
    assert_eq!(app.instrument_tab, InstrumentTab::Map);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::SampleMapAll));
    app.handle_keys(&[Key::PageUp], false, false);
    assert_eq!(app.instrument_tab, InstrumentTab::Envelope);

    // Raw map clicks are ignored while the MAP tab is hidden (this point is
    // also below the envelope graph, so it must be a no-op there).
    assert!(click_spot(&mut app, Action::SampleDuplicate));
    assert_eq!(app.selected_sample, 1);
    let mx = loomtrak::ui::layout::INS_MAP_X + 4;
    let my = loomtrak::ui::layout::INS_MAP_Y
        + 7 * loomtrak::ui::layout::INS_MAP_CH
        + loomtrak::ui::layout::INS_MAP_CH
        - 2;
    app.handle_mouse(mx, my, true, false, None);
    app.handle_mouse(mx, my, false, false, None);
    assert_eq!(app.lock().module.instruments[0].sample_map[84], 0);
    assert!(click_spot(&mut app, Action::InstrumentTab(1)));
    assert_eq!(app.instrument_tab, InstrumentTab::Map);
    app.handle_mouse(mx, my, true, false, None);
    app.handle_mouse(mx, my, false, false, None);
    assert_eq!(app.lock().module.instruments[0].sample_map[84], 1);

    // Generated layers show the adaptive patch inspector and route EDIT to
    // Sound Lab rather than the Sample editor.
    let mut gen_mod = Module::new(4);
    let params = loomtrak::synth::SoundParams::defaults(loomtrak::synth::SoundModel::Synth);
    let sample = loomtrak::synth::generate_sound(&params, "Synth");
    gen_mod.instruments[0].sample_map = [0; 96];
    gen_mod.instruments[0].samples.push(sample);
    let mut gen = make_app(gen_mod);
    gen.screen = Screen::Instrument;
    gen.select_instrument(1);
    assert!(click_spot(&mut gen, Action::OpenSelectedLayerEditor));
    assert!(matches!(gen.dialog, Some(Dialog::SoundLab(_))));

    // An empty instrument exposes the inspector's NEW LAYER action.
    let mut empty = make_app(Module::new(4));
    empty.screen = Screen::Instrument;
    empty.select_instrument(1);
    let (_, spots) = {
        let eng = empty.lock();
        render::render(&empty, &eng)
    };
    empty.hotspots = spots;
    assert!(
        empty
            .hotspots
            .iter()
            .filter(|h| h.action == Action::SampleNew)
            .count()
            >= 2
    );
    assert!(click_spot(&mut empty, Action::SampleNew));
    assert!(matches!(empty.dialog, Some(Dialog::NewLayerType)));
}

#[test]
fn instrument_and_sample_screens_keyboard_preview() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    let before_flags = app.lock().module.instruments[0].vol_env.flags;
    // Plain piano keys must audition the instrument, not edit patterns or toggle flags.
    app.handle_keys(&[Key::S], false, false);
    assert!(app.preview_active);
    assert_eq!(app.preview_note, Some(50)); // D# in octave 4
    assert_eq!(
        app.lock().module.instruments[0].vol_env.flags,
        before_flags,
        "plain S is a piano key in F3, not a sustain toggle"
    );
    assert_eq!(app.lock().module.patterns[0].get(0, 0, 4).note, 0);
    let mut buf = vec![0.0f32; 256];
    app.lock().render(&mut buf);
    assert!(
        buf.iter().any(|v| v.abs() > 0.0),
        "instrument preview should produce audio"
    );
    app.update_preview_hold(&[]);
    assert!(!app.preview_active);

    // Shift+letter still toggles envelope flags.
    app.handle_keys(&[Key::S], true, false);
    assert_ne!(app.lock().module.instruments[0].vol_env.flags, before_flags);
    assert!(!app.preview_active);

    // F4 previews the selected sample directly with the same piano keys.
    app.screen = Screen::Sample;
    app.handle_keys(&[Key::Z], false, false);
    assert!(app.preview_active);
    assert_eq!(app.preview_note, Some(49)); // C in octave 4
    let mut buf = vec![0.0f32; 256];
    app.lock().render(&mut buf);
    assert!(
        buf.iter().any(|v| v.abs() > 0.0),
        "sample preview should produce audio"
    );
    app.update_preview_hold(&[]);
    assert!(!app.preview_active);
}

#[test]
fn instrument_sample_preview_toggle_playhead_and_space() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Instrument;
    // The F3 preview panel exposes the PLAY/STOP button + clickable waveform.
    assert!(click_spot(&mut app, Action::ToggleSamplePreview));
    assert!(app.sample_preview_active);
    let p0 = app
        .lock()
        .preview_sample_pos(1, 0)
        .expect("sample preview active");
    let mut buf = vec![0.0f32; 2 * 1000];
    app.lock().render(&mut buf);
    let p1 = app
        .lock()
        .preview_sample_pos(1, 0)
        .expect("sample preview still active");
    assert!(p1 > p0, "playhead should advance: {p0} -> {p1}");

    // Space stops and restarts the selected sample preview.
    app.handle_keys(&[Key::Space], false, false);
    assert!(!app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_none());
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_some());

    // Switching screens stops the looping sample audition.
    app.execute_action(Action::Tab(Screen::Sample));
    assert!(!app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_none());

    // Space works on the Sample screen too.
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.sample_preview_active);
    app.handle_keys(&[Key::Space], false, false);
    assert!(!app.sample_preview_active);

    // The F4 header PLAY [Space] button starts/stops preview, and an active
    // preview restarts after a destructive sample edit.
    assert!(click_spot(&mut app, Action::ToggleSamplePreview));
    assert!(app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_some());
    let before = app.lock().module.instruments[0].samples[0].data.clone();
    app.execute_action(Action::SampleReverse);
    {
        let eng = app.lock();
        let after = &eng.module.instruments[0].samples[0].data;
        assert_eq!(after.frames(), before.frames());
        assert_eq!(after.raw()[0], before.raw()[before.frames() - 1]);
        assert!(
            eng.preview_sample_pos(1, 0).is_some(),
            "active preview should restart after an edit"
        );
    }
    assert!(app.sample_preview_active);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Reversed sample"));
    assert!(click_spot(&mut app, Action::ToggleSamplePreview));
    assert!(!app.sample_preview_active);
}

#[test]
fn instrument_sample_list_click_previews_sample() {
    let mut m = Module::new(4);
    m.instruments[0].samples.push(Sample {
        name: "One".into(),
        data: vec![0.15; 128].into(),
        ..Sample::default()
    });
    m.instruments[0].samples.push(Sample {
        name: "Two".into(),
        data: vec![0.25; 128].into(),
        ..Sample::default()
    });
    let mut app = make_app(m);
    app.screen = Screen::Instrument;
    app.select_instrument(1);

    // A single click selects the sample cell and starts previewing it.
    assert!(click_spot(&mut app, Action::SampleSelect(0)));
    assert!(app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_some());
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Sample preview playing"));

    // Clicking another sample cell switches the preview to it.
    assert!(click_spot(&mut app, Action::SampleSelect(1)));
    assert!(app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 1).is_some());
    assert!(app.lock().preview_sample_pos(1, 0).is_none());

    // A second quick click on the same layer opens its editor (audio sample →
    // sample editor child). Returning to F3 continues layer browsing.
    assert!(click_spot(&mut app, Action::SampleSelect(1)));
    assert_eq!(app.screen, Screen::Sample);
    assert_eq!(app.selected_sample, 1);
    assert!(app.dialog.is_none());
    assert!(click_spot(&mut app, Action::Tab(Screen::Instrument)));
    assert_eq!(app.screen, Screen::Instrument);
    // A single selection action after returning restarts preview cleanly.
    app.execute_action(Action::SampleSelect(0));
    assert!(app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_some());
    app.execute_action(Action::SampleSelect(1));
    assert!(app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 1).is_some());

    // Prev/Next arrows keep auditioning the newly selected sample.
    app.execute_action(Action::SamplePrev);
    assert_eq!(app.selected_sample, 0);
    assert!(app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_some());
    assert!(app.lock().preview_sample_pos(1, 1).is_none());
    app.execute_action(Action::SampleNext);
    assert_eq!(app.selected_sample, 1);
    assert!(app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 1).is_some());

    // Deleting the previewed sample index stops a lingering preview voice even
    // when the selection clamps to the same index (old sample 0 -> new sample 0).
    app.select_sample(0);
    app.start_sample_preview();
    assert!(app.lock().preview_sample_pos(1, 0).is_some());
    app.delete_selected_sample();
    assert_eq!(app.lock().module.instruments[0].samples.len(), 1);
    assert!(!app.sample_preview_active);
    assert!(!app.preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_none());
}

#[test]
fn sidebar_instrument_click_previews_instrument_sample() {
    let mut m = Module::new(4);
    m.instruments[0].samples.push(Sample {
        name: "A".into(),
        data: vec![0.1; 128].into(),
        ..Sample::default()
    });
    m.instruments[0].samples.push(Sample {
        name: "B".into(),
        data: vec![0.2; 128].into(),
        ..Sample::default()
    });
    // Map C-4 (note 49) to the second sample; selection should audition it.
    m.instruments[0].sample_map[48] = 1;
    m.instruments[1].samples.push(Sample {
        name: "C".into(),
        data: vec![0.3; 128].into(),
        ..Sample::default()
    });
    let mut app = make_app(m);
    app.screen = Screen::Pattern;

    // Single click selects the instrument row and previews the C-4 sample.
    assert!(click_spot(&mut app, Action::InstrumentSelect(0)));
    assert_eq!(app.selected_instrument, 1);
    assert!(app.sample_preview_active);
    assert_eq!(app.selected_sample, 1);
    assert!(app.lock().preview_sample_pos(1, 1).is_some());

    // Clicking another sidebar instrument switches selection + preview.
    assert!(click_spot(&mut app, Action::InstrumentSelect(1)));
    assert_eq!(app.selected_instrument, 2);
    assert!(app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(2, 0).is_some());
    assert!(app.lock().preview_sample_pos(1, 1).is_none());
}

#[test]
fn sidebar_instrument_double_click_opens_sound_editor_and_right_click_renames() {
    let mut m = Module::new(8);
    m.instruments[0].name = "Kick".into();
    m.instruments[0].samples.push(Sample {
        name: "K".into(),
        data: vec![0.1; 64].into(),
        ..Sample::default()
    });
    // Slot 2: single generated layer -> Sound Lab.
    let synth_params = loomtrak::synth::SoundParams::defaults(loomtrak::synth::SoundModel::Synth);
    let mut synth_sample = Sample {
        name: "Saw".into(),
        generator: Some(Box::new(synth_params)),
        ..Sample::default()
    };
    synth_sample.data = vec![0.1; 64].into();
    m.instruments[1].samples.push(synth_sample);
    // Slot 3: multi-layer instrument -> F3 layer hub.
    m.instruments[2].samples.push(Sample {
        name: "A".into(),
        data: vec![0.1; 64].into(),
        ..Sample::default()
    });
    m.instruments[2].samples.push(Sample {
        name: "B".into(),
        data: vec![0.2; 64].into(),
        ..Sample::default()
    });
    // Slot 4 stays empty -> New Layer chooser.
    let mut app = make_app(m);
    app.screen = Screen::Pattern;

    // Single click selects and previews; double-click opens the Sample editor
    // directly for a single audio-layer instrument.
    assert!(click_spot(&mut app, Action::InstrumentSelect(0)));
    assert_eq!(app.selected_instrument, 1);
    assert!(app.sample_preview_active);
    assert!(app.dialog.is_none());
    assert!(click_spot(&mut app, Action::InstrumentSelect(0)));
    assert_eq!(app.selected_instrument, 1);
    assert_eq!(app.screen, Screen::Sample);
    assert_eq!(app.selected_sample, 0);
    assert!(app.dialog.is_none());
    assert!(!app.sample_preview_active);

    // Single generated layer: double-click switches to F3 and opens Sound Lab.
    app.screen = Screen::Pattern;
    assert!(click_spot(&mut app, Action::InstrumentSelect(1)));
    assert!(click_spot(&mut app, Action::InstrumentSelect(1)));
    assert_eq!(app.selected_instrument, 2);
    assert_eq!(app.screen, Screen::Instrument);
    assert!(matches!(app.dialog, Some(Dialog::SoundLab(_))));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // Multi-layer instrument: double-click opens the F3 layer hub.
    app.screen = Screen::Pattern;
    assert!(click_spot(&mut app, Action::InstrumentSelect(2)));
    assert!(click_spot(&mut app, Action::InstrumentSelect(2)));
    assert_eq!(app.selected_instrument, 3);
    assert_eq!(app.screen, Screen::Instrument);
    assert!(app.dialog.is_none());
    assert!(app.status_message().unwrap_or("").contains("layers"));

    // Empty slot: double-click opens the New Layer chooser in F3.
    app.screen = Screen::Pattern;
    assert!(click_spot(&mut app, Action::InstrumentSelect(3)));
    assert!(click_spot(&mut app, Action::InstrumentSelect(3)));
    assert_eq!(app.selected_instrument, 4);
    assert_eq!(app.screen, Screen::Instrument);
    assert!(matches!(app.dialog, Some(Dialog::NewLayerType)));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // Right-click an instrument row on any screen opens the rename prompt.
    app.screen = Screen::Pattern;
    let (x, y, w, h) = action_rect(&mut app, Action::InstrumentSelect(0));
    app.handle_mouse_right(x + w / 2, y + h / 2, true);
    app.handle_mouse_right(x + w / 2, y + h / 2, false);
    if let Some(Dialog::Prompt {
        title,
        value,
        action,
        ..
    }) = app.dialog.as_ref()
    {
        assert_eq!(title, "Instrument 01 name");
        assert_eq!(value.as_str(), "Kick");
        match action {
            PromptAction::RenameInstrument(n) => assert_eq!(*n, 1),
            _ => panic!("expected rename instrument prompt"),
        }
    } else {
        panic!("expected rename prompt from instrument right-click");
    }
    if let Some(Dialog::Prompt { value, .. }) = app.dialog.as_mut() {
        *value = "Kick Drum".into();
    }
    app.commit_prompt();
    assert_eq!(app.lock().module.instruments[0].name, "Kick Drum");
    app.do_undo();
    assert_eq!(app.lock().module.instruments[0].name, "Kick");
    app.do_redo();
    assert_eq!(app.lock().module.instruments[0].name, "Kick Drum");

    // Right-clicking another row targets that instrument, even on F3.
    app.screen = Screen::Instrument;
    let (x, y, w, h) = action_rect(&mut app, Action::InstrumentSelect(1));
    app.handle_mouse_right(x + w / 2, y + h / 2, true);
    app.handle_mouse_right(x + w / 2, y + h / 2, false);
    if let Some(Dialog::Prompt { action, .. }) = app.dialog.as_ref() {
        match action {
            PromptAction::RenameInstrument(n) => assert_eq!(*n, 2),
            _ => panic!("expected rename instrument prompt for slot 02"),
        }
    } else {
        panic!("expected rename prompt for instrument 02");
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // Clicking another row between clicks clears the double-click state.
    app.screen = Screen::Pattern;
    assert!(click_spot(&mut app, Action::InstrumentSelect(0)));
    assert!(click_spot(&mut app, Action::InstrumentSelect(1)));
    assert!(click_spot(&mut app, Action::InstrumentSelect(0)));
    assert_eq!(app.screen, Screen::Pattern);
    assert!(app.dialog.is_none());
}

#[test]
fn envelope_click_and_drag_use_shared_graph_ticks() {
    use loomtrak::ui::layout::{
        env_graph_ticks, env_point_px, INS_GRAPH_H, INS_GRAPH_W, INS_GRAPH_X, INS_GRAPH_Y,
    };
    let mut m = Module::new(1);
    // Active volume envelope ends at tick 63, while the pan envelope extends
    // to tick 70 and therefore widens the shared graph range. Clicks must use
    // that same 0..70 range as rendering.
    m.instruments[0].vol_env = Envelope {
        points: vec![(0, 64), (32, 40), (63, 16)],
        sustain: 1,
        flags: 1,
        ..Envelope::default()
    };
    m.instruments[0].pan_env = Envelope {
        points: vec![(0, 32), (70, 32)],
        flags: 1,
        ..Envelope::default()
    };
    let mut app = make_app(m);
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    app.env_edit = EnvKind::Vol;
    let ticks = env_graph_ticks(&app.lock().module.instruments[0]);
    assert_eq!(ticks, 70);
    let (px, py) = env_point_px(
        ticks,
        INS_GRAPH_X,
        INS_GRAPH_Y,
        INS_GRAPH_W,
        INS_GRAPH_H,
        63,
        16,
    );
    app.handle_mouse(px, py, true, false, None);
    assert_eq!(
        app.env_point_sel,
        Some(2),
        "clicking a rendered point should select it"
    );
    assert_eq!(
        app.lock().module.instruments[0].vol_env.points.len(),
        3,
        "selecting must not add a stray point"
    );
    app.handle_mouse(px, py, false, false, None);

    // Drag that point to tick 40 / value 48 using the same shared mapping.
    let (tx, ty) = env_point_px(
        ticks,
        INS_GRAPH_X,
        INS_GRAPH_Y,
        INS_GRAPH_W,
        INS_GRAPH_H,
        40,
        48,
    );
    app.handle_mouse(px, py, true, false, None);
    app.handle_mouse(tx, ty, true, false, None);
    app.handle_mouse(tx, ty, false, false, None);
    let eng = app.lock();
    assert_eq!(eng.module.instruments[0].vol_env.points[2], (40, 48));
    assert_eq!(eng.module.instruments[0].vol_env.points.len(), 3);
}

#[test]
fn envelope_right_click_deletes_point_under_cursor() {
    use loomtrak::ui::layout::{
        env_graph_ticks, env_point_px, INS_GRAPH_H, INS_GRAPH_W, INS_GRAPH_X, INS_GRAPH_Y,
    };
    let mut m = Module::new(1);
    m.instruments[0].vol_env = Envelope {
        points: vec![(0, 64), (20, 40), (40, 50), (63, 20)],
        sustain: 1,
        flags: 1,
        ..Envelope::default()
    };
    m.instruments[0].pan_env = Envelope {
        points: vec![(0, 32), (30, 48), (70, 32)],
        flags: 1,
        ..Envelope::default()
    };
    let mut app = make_app(m);
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    app.env_edit = EnvKind::Vol;
    app.undo.clear();
    app.redo.clear();
    let ticks = env_graph_ticks(&app.lock().module.instruments[0]);
    let point = |tx: i32, val: i32| {
        env_point_px(
            ticks,
            INS_GRAPH_X,
            INS_GRAPH_Y,
            INS_GRAPH_W,
            INS_GRAPH_H,
            tx,
            val,
        )
    };

    // Right-click deletes the hovered point directly (no prior selection).
    let (px, py) = point(20, 40);
    app.handle_mouse_right(px, py, true);
    app.handle_mouse_right(px, py, false);
    {
        let eng = app.lock();
        let pts = &eng.module.instruments[0].vol_env.points;
        assert_eq!(pts.len(), 3);
        assert_eq!(pts[0], (0, 64));
        assert_eq!(pts[1], (40, 50));
    }
    assert_eq!(app.undo.len(), 1, "right-click delete is undoable");

    // Right-click an inactive envelope point: switches envelope and deletes it.
    let (px, py) = point(30, 48);
    app.handle_mouse_right(px, py, true);
    app.handle_mouse_right(px, py, false);
    {
        let eng = app.lock();
        assert_eq!(eng.module.instruments[0].pan_env.points.len(), 2);
        assert_eq!(eng.module.instruments[0].vol_env.points.len(), 3);
    }
    assert_eq!(app.env_edit, EnvKind::Pan);

    // Right-click on empty graph space does nothing.
    let (ex, ey) = point(55, 64);
    app.handle_mouse_right(ex, ey, true);
    app.handle_mouse_right(ex, ey, false);
    assert_eq!(app.lock().module.instruments[0].vol_env.points.len(), 3);

    // Minimum of two points is enforced with a helpful status.
    let (px, py) = point(0, 32);
    app.handle_mouse_right(px, py, true);
    app.handle_mouse_right(px, py, false);
    assert_eq!(app.lock().module.instruments[0].pan_env.points.len(), 2);
    assert!(app
        .status_message()
        .map(|s| s.contains("at least 2 points"))
        .unwrap_or(false));
}

#[test]
fn envelope_drag_groups_into_one_undo_step() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    app.execute_action(Action::EnvToggle(EnvKind::Vol, EnvelopeFlag::On as u8));
    app.undo.clear();
    app.redo.clear();
    let gx = loomtrak::ui::layout::INS_GRAPH_X + 160;
    let gy = loomtrak::ui::layout::INS_GRAPH_Y + 45;
    app.handle_mouse(gx, gy, true, false, None);
    app.handle_mouse(gx + 8, gy - 4, true, false, None);
    app.handle_mouse(gx + 8, gy - 4, false, false, None);
    assert_eq!(app.lock().module.instruments[0].vol_env.points.len(), 3);
    assert_eq!(
        app.undo.len(),
        1,
        "add + drag in one gesture = one undo step"
    );
    app.do_undo();
    assert_eq!(app.lock().module.instruments[0].vol_env.points.len(), 2);
    app.do_redo();
    assert_eq!(app.lock().module.instruments[0].vol_env.points.len(), 3);
}

#[test]
fn sample_map_paint_map_all_and_auto_mapping() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    app.execute_action(Action::InstrumentTab(1));
    app.execute_action(Action::SampleDuplicate);
    assert_eq!(app.lock().module.instruments[0].samples.len(), 2);
    assert_eq!(app.selected_sample, 1);
    app.undo.clear();
    app.redo.clear();

    let map_x =
        |col: i32| loomtrak::ui::layout::INS_MAP_X + col * loomtrak::ui::layout::INS_MAP_CW + 4;
    let map_y =
        |row: i32| loomtrak::ui::layout::INS_MAP_Y + row * loomtrak::ui::layout::INS_MAP_CH + 4;

    // Press on note 0, drag to row 2 col 1 (note 25): both get selected sample 1.
    app.handle_mouse(map_x(0), map_y(0), true, false, None);
    app.handle_mouse(map_x(1), map_y(2), true, false, None);
    app.handle_mouse(map_x(1), map_y(2), false, false, None);
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.sample_map[0], 1);
        assert_eq!(ins.sample_map[25], 1);
        assert_eq!(ins.sample_map[1], 0, "unvisited cells stay unchanged");
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Painted sample 01"));
    app.do_undo();
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Undo: paint sample map"));
    assert_eq!(app.lock().module.instruments[0].sample_map[0], 0);
    assert_eq!(app.lock().module.instruments[0].sample_map[25], 0);
    app.do_redo();
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Redo: paint sample map"));
    assert_eq!(app.lock().module.instruments[0].sample_map[25], 1);

    // MAP ALL assigns every note to the selected sample in one undo step.
    app.execute_action(Action::SampleMapAll);
    assert!(app.lock().module.instruments[0]
        .sample_map
        .iter()
        .all(|&v| v == 1));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Mapped all 96 notes to sample 01"));
    app.do_undo();
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Undo: map all notes"));
    // Undo restores the painted state from before MAP ALL; an unpainted cell is 0.
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.sample_map[0], 1);
        assert_eq!(ins.sample_map[25], 1);
        assert_eq!(ins.sample_map[2], 0);
    }

    // A simple click still cycles a single cell and is labeled (note 2 is 0 -> 1).
    app.handle_mouse(map_x(2), map_y(0), true, false, None);
    app.handle_mouse(map_x(2), map_y(0), false, false, None);
    assert_eq!(app.lock().module.instruments[0].sample_map[2], 1);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Mapped note to sample 01"));
    app.do_undo();
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Undo: sample map"));
    assert_eq!(app.lock().module.instruments[0].sample_map[2], 0);

    // New opens the layer-type chooser. Choosing Synth opens the layer editor
    // (INIT Synth); Enter adds the first layer and maps all notes to it.
    let mut fresh = make_app(Module::new(4));
    fresh.screen = Screen::Instrument;
    fresh.execute_action(Action::NewInstrument);
    fresh.execute_action(Action::SampleNew);
    assert!(matches!(fresh.dialog, Some(Dialog::NewLayerType)));
    fresh.execute_action(Action::NewLayerTypeChoose(0)); // Synth
    match &fresh.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.model(), loomtrak::synth::SoundModel::Synth);
            assert_eq!(st.preset_name(), "Init Synth");
        }
        other => panic!("expected Synth layer editor, got {other:?}"),
    }
    fresh.handle_keys(&[Key::Enter], false, false);
    {
        let eng = fresh.lock();
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.samples.len(), 1);
        assert!(ins.sample_map.iter().all(|&v| v == 0));
        assert_eq!(
            ins.samples[0].generator.as_deref().unwrap().model,
            loomtrak::synth::SoundModel::Synth
        );
    }
    assert!(fresh
        .status_message()
        .unwrap_or("")
        .contains("mapped to all notes"));
    // Adding a second layer (Drum) keeps the map intact and reminds to map.
    fresh.execute_action(Action::SampleNew);
    fresh.execute_action(Action::NewLayerTypeChoose(1)); // Drum
    fresh.handle_keys(&[Key::Enter], false, false);
    assert_eq!(fresh.lock().module.instruments[0].samples.len(), 2);
    assert!(fresh
        .status_message()
        .unwrap_or("")
        .contains("LAYER MAP or MAP ALL"));
    assert!(fresh.lock().module.instruments[0]
        .sample_map
        .iter()
        .all(|&v| v == 0));
}

#[test]
fn instrument_and_sample_workflow_actions_with_undo_labels() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    app.undo.clear();
    app.redo.clear();

    let first_free = |app: &App, skip: Option<usize>| -> usize {
        let eng = app.lock();
        (0..MAX_INSTRUMENTS)
            .find(|&i| {
                Some(i) != skip
                    && eng.module.instruments[i].samples.is_empty()
                    && eng.module.instruments[i].name.is_empty()
            })
            .expect("free instrument slot")
    };

    // New Instrument selects the first unused slot.
    let free = first_free(&app, Some(0));
    app.execute_action(Action::NewInstrument);
    assert_eq!(app.selected_instrument as usize - 1, free);
    assert!(app.status_message().unwrap_or("").contains("ready"));

    // Duplicate Instrument copies samples, map and envelopes with " Copy" name.
    app.select_instrument(1);
    let target = first_free(&app, Some(0));
    app.execute_action(Action::DuplicateInstrument);
    assert_eq!(app.selected_instrument as usize - 1, target);
    {
        let eng = app.lock();
        assert_eq!(eng.module.instruments[target].name, "Kick Copy");
        assert_eq!(
            eng.module.instruments[target].samples.len(),
            eng.module.instruments[0].samples.len()
        );
        assert_eq!(
            eng.module.instruments[target].sample_map,
            eng.module.instruments[0].sample_map
        );
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Duplicated instrument"));
    app.do_undo();
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Undo: duplicate instrument"));
    assert!(app.lock().module.instruments[target].samples.is_empty());
    app.do_redo();
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Redo: duplicate instrument"));
    assert_eq!(app.lock().module.instruments[target].name, "Kick Copy");

    // Duplicate Sample appends a copy and keeps it selected.
    app.select_instrument(1);
    app.execute_action(Action::SampleDuplicate);
    assert_eq!(app.lock().module.instruments[0].samples.len(), 2);
    app.undo.clear();
    app.redo.clear();
    app.execute_action(Action::SampleDuplicate);
    assert_eq!(app.lock().module.instruments[0].samples.len(), 3);
    assert_eq!(app.selected_sample, 2);
    assert!(app.lock().module.instruments[0].samples[2]
        .name
        .ends_with("Copy"));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Duplicated sample"));
    app.do_undo();
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Undo: duplicate sample"));
    assert_eq!(app.lock().module.instruments[0].samples.len(), 2);

    // Move the second sample to a new instrument, mapped to all notes.
    app.selected_sample = 1;
    let move_target = first_free(&app, Some(0));
    app.execute_action(Action::MoveSampleNewInstrument);
    assert_eq!(app.selected_instrument as usize - 1, move_target);
    assert_eq!(app.selected_sample, 0);
    {
        let eng = app.lock();
        assert_eq!(eng.module.instruments[0].samples.len(), 1);
        assert_eq!(eng.module.instruments[move_target].samples.len(), 1);
        assert_eq!(eng.module.instruments[move_target].name, "Kick Copy");
        assert!(eng.module.instruments[move_target]
            .sample_map
            .iter()
            .all(|&v| v == 0));
    }
    assert!(app.status_message().unwrap_or("").contains("Moved sample"));
    app.do_undo();
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Undo: move sample to instrument"));
    {
        let eng = app.lock();
        assert_eq!(eng.module.instruments[0].samples.len(), 2);
        assert!(eng.module.instruments[move_target].samples.is_empty());
    }
}

#[test]
fn new_layer_chooser_offers_record_targeting_current_instrument() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    assert!(click_spot(&mut app, Action::SampleNew));
    assert!(matches!(app.dialog, Some(Dialog::NewLayerType)));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::NewLayerRecord));
    assert!(click_spot(&mut app, Action::NewLayerRecord));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::AudioRecord(st)) if !st.target_new && st.slice_after
    ));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn instrument_preview_edit_button_and_enter_open_layer_editor() {
    let mut m = Module::new(4);
    m.instruments[0] = Instrument {
        name: "Audio".into(),
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "Wave".into(),
            data: vec![0.2; 400].into(),
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    let mut app = make_app(m);
    app.screen = Screen::Instrument;
    app.selected_instrument = 1;
    app.selected_sample = 0;

    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    let edit = app
        .hotspots
        .iter()
        .find(|h| {
            h.action == Action::OpenSelectedLayerEditor
                && h.y >= loomtrak::ui::layout::BOTTOM_PANEL_Y
        })
        .expect("SAMPLE PREVIEW EDIT hotspot");
    assert!(
        edit.y >= loomtrak::ui::layout::BOTTOM_PANEL_Y,
        "EDIT button should sit on the preview strip: {edit:?}"
    );
    assert!(click_spot(&mut app, Action::OpenSelectedLayerEditor));
    assert_eq!(app.screen, Screen::Sample);

    // F3 back to Instrument, then Enter opens the audio layer's Sample editor.
    app.execute_action(Action::Tab(Screen::Instrument));
    assert_eq!(app.screen, Screen::Instrument);
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.screen, Screen::Sample);

    // Generated layers route the same EDIT action to Sound Lab.
    let mut gen = Module::new(4);
    let params = loomtrak::synth::SoundParams::defaults(loomtrak::synth::SoundModel::Synth);
    let sample = loomtrak::synth::generate_sound(&params, "Synth");
    gen.instruments[0].sample_map = [0; 96];
    gen.instruments[0].samples.push(sample);
    let mut gen_app = make_app(gen);
    gen_app.screen = Screen::Instrument;
    gen_app.selected_instrument = 1;
    gen_app.selected_sample = 0;
    assert!(click_spot(&mut gen_app, Action::OpenSelectedLayerEditor));
    assert!(matches!(gen_app.dialog, Some(Dialog::SoundLab(_))));
}

#[test]
fn instrument_preview_lmb_moves_playhead_and_space_plays_pauses() {
    let frames = 10_000usize;
    let mut m = Module::new(4);
    m.instruments[0] = Instrument {
        name: "Long".into(),
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "Long".into(),
            data: vec![0.25; frames].into(),
            volume: 64,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    let mut app = make_app(m);
    app.screen = Screen::Instrument;
    app.selected_instrument = 1;
    app.selected_sample = 0;

    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(
        app.hotspots
            .iter()
            .any(|h| h.action == Action::PreviewScrub),
        "preview waveform should expose the scrub hotspot"
    );
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::ToggleSamplePreview));
    assert!(app.preview_cursor.is_none());
    assert!(!app.sample_preview_active);

    let inner_x = loomtrak::ui::layout::PREVIEW_WAVE_X + 1;
    let inner_w = loomtrak::ui::layout::PREVIEW_WAVE_W - 2;
    let wave_y = loomtrak::ui::layout::PREVIEW_WAVE_Y + loomtrak::ui::layout::PREVIEW_WAVE_H / 2;
    let x_at = |frac: f32| inner_x + (inner_w as f32 * frac) as i32;
    let expected_at = |frac: f32| {
        loomtrak::ui::layout::px_to_sample(x_at(frac), inner_x, inner_w, frames).min(frames - 1)
    };
    let cursor_frame = |app: &App| app.preview_cursor.expect("preview cursor").frame;

    // LMB click moves the playhead while stopped — no sound starts.
    let x25 = x_at(0.25);
    app.handle_mouse(x25, wave_y, true, false, None);
    app.handle_mouse(x25, wave_y, false, false, None);
    assert!(!app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_none());
    let f25 = cursor_frame(&app);
    assert_eq!(f25, expected_at(0.25));

    // Space plays from the moved playhead, advances, pauses in place, and
    // resumes from the same frame.
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.sample_preview_active);
    let start = app
        .lock()
        .preview_sample_pos(1, 0)
        .expect("preview running from cursor");
    assert!(
        start >= f25 as f64 && start < f25 as f64 + 2.0,
        "should start at cursor {f25}, got {start}"
    );
    let mut buf = vec![0.0f32; 2 * 60];
    app.lock().render(&mut buf);
    app.handle_keys(&[Key::Space], false, false);
    assert!(!app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_none());
    let paused = cursor_frame(&app);
    assert!(paused > f25, "paused after advancing: {paused} vs {f25}");
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.sample_preview_active);
    let resumed = app
        .lock()
        .preview_sample_pos(1, 0)
        .expect("preview resumed at cursor");
    assert!(
        (resumed - paused as f64).abs() < 2.0,
        "resume should start at paused frame {paused}, got {resumed}"
    );

    // While playing, LMB click and drag seek live and keep playing.
    let x75 = x_at(0.75);
    app.handle_mouse(x75, wave_y, true, false, None);
    let f75 = cursor_frame(&app);
    assert_eq!(f75, expected_at(0.75));
    let live = app.lock().preview_sample_pos(1, 0).expect("still playing");
    assert!((live - f75 as f64).abs() < 2.0, "live seek {live} vs {f75}");
    assert!(app.sample_preview_active);
    let x50 = x_at(0.50);
    app.handle_mouse(x50, wave_y, true, false, None);
    let f50 = cursor_frame(&app);
    assert_eq!(f50, expected_at(0.50));
    let dragged = app.lock().preview_sample_pos(1, 0).expect("still playing");
    assert!(
        (dragged - f50 as f64).abs() < 2.0,
        "drag seek {dragged} vs {f50}"
    );
    app.handle_mouse(x50, wave_y, false, false, None);
    assert!(!app.preview_scrub_active);

    // Pause, then LMB while paused only moves the needle; Space starts there.
    app.handle_keys(&[Key::Space], false, false);
    assert!(!app.sample_preview_active);
    let x10 = x_at(0.10);
    app.handle_mouse(x10, wave_y, true, false, None);
    app.handle_mouse(x10, wave_y, false, false, None);
    let f10 = cursor_frame(&app);
    assert_eq!(f10, expected_at(0.10));
    assert!(!app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_none());
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.sample_preview_active);
    let from10 = app
        .lock()
        .preview_sample_pos(1, 0)
        .expect("playing from 10%");
    assert!(
        from10 >= f10 as f64 && from10 < f10 as f64 + 2.0,
        "should play from {f10}, got {from10}"
    );
}

#[test]
fn instrument_list_multi_select_shift_ctrl_and_delete() {
    let mut m = Module::new(8);
    for i in 0..7 {
        m.instruments[i] = Instrument {
            name: format!("Inst {:02X}", i + 1),
            sample_map: [0; 96],
            samples: vec![Sample {
                name: format!("S{}", i + 1),
                data: vec![0.1; 32].into(),
                ..Sample::default()
            }],
            ..Instrument::default()
        };
    }
    let mut app = make_app(m);
    app.screen = Screen::Pattern;

    // Plain click selects one row and starts a fresh selection.
    instrument_row_click(&mut app, 0, false, false);
    assert_eq!(app.selected_instrument, 1);
    assert!(app.instrument_sel.is_none());
    assert!(app.instrument_multi.is_empty());
    assert!(app.instrument_list_focus);
    assert_eq!(app.instrument_selection_within(8), vec![0]);

    // Shift+LMB extends a contiguous range from the selected anchor.
    instrument_row_click(&mut app, 2, true, false);
    assert_eq!(app.instrument_sel, Some((0, 2)));
    assert!(app.instrument_multi.is_empty());
    assert_eq!(app.selected_instrument, 3);
    assert_eq!(app.instrument_selection_within(8), vec![0, 1, 2]);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Instruments 01-03"));

    // Ctrl+LMB adds a cherry-picked row to the range -> non-contiguous set.
    instrument_row_click(&mut app, 4, false, true);
    assert!(app.instrument_sel.is_none());
    assert_eq!(app.instrument_multi, vec![0, 1, 2, 4]);
    assert_eq!(app.selected_instrument, 5);
    assert_eq!(app.instrument_selection_within(8), vec![0, 1, 2, 4]);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("4 instruments selected"));

    // Ctrl+LMB toggles a row off; remaining contiguous set collapses to a range.
    instrument_row_click(&mut app, 2, false, true);
    assert_eq!(app.instrument_multi, vec![0, 1, 4]);
    assert_eq!(
        app.selected_instrument, 2,
        "focus moves to nearest selected"
    );
    instrument_row_click(&mut app, 4, false, true);
    assert_eq!(app.instrument_sel, Some((0, 1)));
    assert!(app.instrument_multi.is_empty());
    assert_eq!(app.instrument_selection_within(8), vec![0, 1]);

    // Removing down to one row collapses to a single selected instrument.
    instrument_row_click(&mut app, 1, false, true);
    assert!(app.instrument_sel.is_none());
    assert!(app.instrument_multi.is_empty());
    assert_eq!(app.selected_instrument, 1);
    assert_eq!(app.instrument_selection_within(8), vec![0]);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Instrument 01 selected"));
    // Ctrl-clicking the sole selected row is a no-op.
    instrument_row_click(&mut app, 0, false, true);
    assert_eq!(app.selected_instrument, 1);
    assert!(app.instrument_sel.is_none());
    assert!(app.instrument_multi.is_empty());

    // Ctrl-click never opens the rename prompt; the rows stay selected for Del.
    assert!(app.dialog.is_none());

    // Build a range + cherry-pick selection and remove it with Del while the
    // INSTRUMENTS list has focus on another screen (Pattern).
    app.screen = Screen::Pattern;
    instrument_row_click(&mut app, 0, false, false);
    instrument_row_click(&mut app, 2, true, false);
    instrument_row_click(&mut app, 5, false, true);
    assert_eq!(app.instrument_selection_within(8), vec![0, 1, 2, 5]);
    assert_eq!(app.selected_instrument, 6);
    app.handle_keys(&[Key::Delete], false, false);
    match &app.dialog {
        Some(Dialog::Confirm {
            title,
            message,
            action: ConfirmAction::RemoveInstrument,
        }) => {
            assert_eq!(title, "Remove instruments");
            assert!(message.contains("Remove 4 instruments"));
            assert!(message.contains("01, 02, 03, 06"));
        }
        other => panic!("expected multi RemoveInstrument confirmation, got {other:?}"),
    }
    app.execute_action(Action::ConfirmNo);
    assert!(!app.lock().module.instruments[0].is_unused_slot());
    app.handle_keys(&[Key::Delete], false, false);
    app.confirm_yes();
    assert!(app.dialog.is_none());
    assert!(app.instrument_sel.is_none());
    assert!(app.instrument_multi.is_empty());
    {
        let eng = app.lock();
        for i in [0usize, 1, 2, 5] {
            assert!(
                eng.module.instruments[i].is_unused_slot(),
                "instrument {} should be cleared",
                i + 1
            );
        }
        for i in [3usize, 4, 6] {
            assert!(
                !eng.module.instruments[i].is_unused_slot(),
                "instrument {} should remain",
                i + 1
            );
        }
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Removed 4 instruments (01, 02, 03, 06)"));
    assert_eq!(app.undo_label(), Some("remove instruments"));
    assert_eq!(app.redo_label(), None);
    app.do_undo();
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Undo: remove instruments"));
    for i in 0..7 {
        assert_eq!(
            app.lock().module.instruments[i].name,
            format!("Inst {:02X}", i + 1)
        );
    }

    // On F3, Del removes Ctrl-cherry-picked rows (no list focus needed).
    app.screen = Screen::Instrument;
    app.instrument_list_focus = false;
    app.select_instrument(1);
    instrument_row_click(&mut app, 2, false, true);
    instrument_row_click(&mut app, 4, false, true);
    assert_eq!(app.instrument_selection_within(8), vec![0, 2, 4]);
    app.handle_keys(&[Key::Delete], false, false);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Confirm {
            action: ConfirmAction::RemoveInstrument,
            ..
        })
    ));
    app.confirm_yes();
    {
        let eng = app.lock();
        for i in [0usize, 2, 4] {
            assert!(eng.module.instruments[i].is_unused_slot());
        }
        for i in [1usize, 3, 5] {
            assert!(!eng.module.instruments[i].is_unused_slot());
        }
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Removed 3 instruments (01, 03, 05)"));
    app.do_undo();

    // A Ctrl-picked non-contiguous set cannot become one instrument group.
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    instrument_row_click(&mut app, 2, false, true);
    assert_eq!(app.instrument_multi, vec![0, 2]);
    let groups_before = app.lock().module.instrument_groups.len();
    app.handle_keys(&[Key::G], false, true);
    assert_eq!(app.lock().module.instrument_groups.len(), groups_before);
    assert!(app.status_message().unwrap_or("").contains("contiguous"));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.instrument_sel.is_none());
    assert!(app.instrument_multi.is_empty());

    // Sidebar focus wins over Grid Delete (removes selected instrument(s),
    // not a GRID column).
    app.screen = Screen::Grid;
    instrument_row_click(&mut app, 1, false, false);
    assert!(app.instrument_list_focus);
    app.handle_keys(&[Key::Delete], false, false);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Confirm {
            action: ConfirmAction::RemoveInstrument,
            ..
        })
    ));
    assert!(app
        .dialog
        .as_ref()
        .is_some_and(|d| matches!(d, Dialog::Confirm { message, .. } if message.contains("02"))));
}

#[test]
fn add_instrument_loom3_creates_from_preset_and_is_undoable() {
    use loomtrak::synth::{preset_params, presets_for_model, SoundModel};
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Pattern;

    // A opens the LOOM3 preset picker from the Add Instrument chooser.
    assert!(click_spot(&mut app, Action::OpenAddInstrument));
    app.handle_keys(&[Key::A], false, false);
    let acid_entries = presets_for_model(SoundModel::Acid);
    match &app.dialog {
        Some(Dialog::GridAcidPreset(st)) => {
            assert_eq!(
                st.target,
                loomtrak::ui::app::AcidPresetTarget::NewInstrument {
                    instrument: Some(0)
                }
            );
            assert_eq!(st.entries.len(), acid_entries.len());
            assert_eq!(st.selected, 0);
        }
        other => panic!("expected LOOM3 new-instrument picker, got {other:?}"),
    }

    // Choosing a preset creates a regular standalone Loom3 instrument (no
    // channels/GRID changes) and closes the list.
    let scream_idx = acid_entries
        .iter()
        .copied()
        .find(|&i| loomtrak::synth::preset_info(i).name == "Loom3 Scream")
        .unwrap();
    assert!(click_spot(
        &mut app,
        Action::GridAcidPresetApply(scream_idx)
    ));
    assert!(app.dialog.is_none());
    assert_eq!(app.selected_instrument, 1);
    {
        let eng = app.lock();
        assert_eq!(eng.module.channels, 4);
        assert!(eng.module.grids.is_empty());
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.name, "Loom3 Scream");
        assert_eq!(ins.samples.len(), 1);
        assert_eq!(ins.samples[0].name, "Loom3 Scream");
        assert_eq!(
            ins.samples[0].generator.as_ref().unwrap().acid,
            preset_params(scream_idx).acid
        );
        assert!(ins.sample_map.iter().all(|&v| v == 0));
        assert!(eng.module.modified);
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Created LOOM3 'Loom3 Scream' in I01"));

    // The new instrument is one undoable step.
    app.do_undo();
    {
        let eng = app.lock();
        assert!(eng.module.instruments[0].samples.is_empty());
    }

    // Clicking the add-dialog row works too and Esc cancels its picker.
    assert!(click_spot(&mut app, Action::OpenAddInstrument));
    assert!(click_spot(&mut app, Action::InstrumentAddLoom3));
    assert!(matches!(
        &app.dialog,
        Some(Dialog::GridAcidPreset(st))
            if matches!(st.target, loomtrak::ui::app::AcidPresetTarget::NewInstrument { .. })
    ));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn sidebar_instrument_buttons_add_and_remove_instruments() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::OpenAddInstrument && h.x >= 686));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::RemoveInstrument && h.x >= 686));

    // The sidebar + button opens the Add Instrument chooser with create/import
    // options; the default blank action selects the first unused slot.
    app.select_instrument(1);
    assert!(click_spot(&mut app, Action::OpenAddInstrument));
    assert!(matches!(app.dialog, Some(Dialog::AddInstrument)));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    for action in [
        Action::InstrumentAddSoundLab,
        Action::InstrumentAddNew,
        Action::InstrumentAddWav,
        Action::InstrumentAddStarter,
        Action::InstrumentAddLoom3,
        Action::InstrumentAddKit(0),
        Action::InstrumentAddKit(4),
        Action::InstrumentAddCancel,
    ] {
        assert!(app.hotspots.iter().any(|h| h.action == action));
    }
    // The highlighted Sound Lab option always opens a fresh new-instrument
    // draft in the first free slot, even when a filled sample is selected.
    app.handle_keys(&[Key::Escape], false, false);
    app.select_instrument(1);
    assert!(click_spot(&mut app, Action::OpenAddInstrument));
    assert!(click_spot(&mut app, Action::InstrumentAddSoundLab));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(
                st.target,
                loomtrak::ui::sound_lab::SoundLabTarget::New {
                    instrument: Some(9)
                }
            );
            assert!(st.preset_name() == "Sub Sine" || st.custom_name().is_some());
        }
        other => panic!("expected NEW Sound Lab draft, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    app.select_instrument(1);
    assert!(click_spot(&mut app, Action::OpenAddInstrument));
    assert!(click_spot(&mut app, Action::InstrumentAddNew));
    assert!(app.dialog.is_none());
    assert_eq!(app.selected_instrument, 10);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Instrument 0A ready"));

    // Import WAV chooses a new empty slot and opens the WAV browser.
    app.select_instrument(1);
    assert!(click_spot(&mut app, Action::OpenAddInstrument));
    assert!(click_spot(&mut app, Action::InstrumentAddWav));
    assert_eq!(app.selected_instrument, 10);
    match &app.dialog {
        Some(Dialog::File(state)) => assert_eq!(state.mode, FileMode::ImportSample),
        other => panic!("expected WAV file browser, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);

    // Starter Kit option routes to the existing kit confirmation.
    app.select_instrument(1);
    assert!(click_spot(&mut app, Action::OpenAddInstrument));
    assert!(click_spot(&mut app, Action::InstrumentAddStarter));
    match &app.dialog {
        Some(Dialog::Confirm {
            action: ConfirmAction::LoadStarterKit,
            ..
        }) => {}
        other => panic!("expected Starter Kit confirmation, got {other:?}"),
    }
    app.execute_action(Action::ConfirmNo);

    // Drum kit options create instruments + sidebar group only (no GRID or
    // channel changes) and can be undone.
    let mut kit_app = make_app(Module::new(4));
    kit_app.screen = Screen::Pattern;
    assert!(click_spot(&mut kit_app, Action::OpenAddInstrument));
    assert!(click_spot(&mut kit_app, Action::InstrumentAddKit(0)));
    {
        let eng = kit_app.lock();
        assert_eq!(eng.module.channels, 4);
        assert!(eng.module.grids.is_empty());
        assert!(eng.module.channel_groups.is_empty());
        assert_eq!(eng.module.instruments[0].name, "BOOM Kick");
        assert!(eng.module.instruments[0].has_samples());
        assert_eq!(eng.module.instruments[9].name, "BOOM Cymbal");
        assert_eq!(eng.module.instrument_groups.len(), 1);
        assert_eq!(
            (
                eng.module.instrument_groups[0].name.as_str(),
                eng.module.instrument_groups[0].start,
                eng.module.instrument_groups[0].count
            ),
            ("BOOM", 0, 10)
        );
    }
    kit_app.do_undo();
    assert!(kit_app.lock().module.instruments[0].samples.is_empty());
    assert!(kit_app.lock().module.instrument_groups.is_empty());
    // Second same-name kit gets a distinct sidebar group name.
    assert!(click_spot(&mut kit_app, Action::OpenAddInstrument));
    assert!(click_spot(&mut kit_app, Action::InstrumentAddKit(0)));
    assert!(click_spot(&mut kit_app, Action::OpenAddInstrument));
    assert!(click_spot(&mut kit_app, Action::InstrumentAddKit(0)));
    let names: Vec<String> = kit_app
        .lock()
        .module
        .instrument_groups
        .iter()
        .map(|g| g.name.clone())
        .collect();
    assert_eq!(names, vec!["BOOM".to_string(), "BOOM 2".to_string()]);

    // Removing an empty instrument only reports that it is empty.
    app.select_instrument(10);
    assert!(click_spot(&mut app, Action::RemoveInstrument));
    assert!(app.dialog.is_none());
    assert!(app.status_message().unwrap_or("").contains("already empty"));

    // Removing a non-empty instrument asks for confirmation; cancel keeps it.
    app.select_instrument(1);
    assert!(click_spot(&mut app, Action::RemoveInstrument));
    match &app.dialog {
        Some(Dialog::Confirm {
            action: ConfirmAction::RemoveInstrument,
            ..
        }) => {}
        other => panic!("expected RemoveInstrument confirmation, got {other:?}"),
    }
    app.execute_action(Action::ConfirmNo);
    assert!(app.lock().module.instruments[0].has_samples());

    // Confirmed removal clears slot data while pattern notes stay untouched.
    let pat_before = app.lock().module.patterns[0].clone();
    assert!(click_spot(&mut app, Action::RemoveInstrument));
    app.confirm_yes();
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert!(ins.samples.is_empty());
        assert!(ins.name.is_empty());
        assert_eq!(eng.module.patterns[0], pat_before);
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Removed instrument 01"));

    // Undo restores the removed instrument as one undo step.
    app.do_undo();
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Undo: remove instrument"));
    {
        let eng = app.lock();
        assert_eq!(eng.module.instruments[0].name, "Kick");
        assert!(eng.module.instruments[0].has_samples());
    }

    // On the Instrument screen, Del removes the selected instrument (same
    // confirmation as the sidebar '-' button) when no envelope point is selected.
    app.screen = Screen::Instrument;
    app.instrument_list_focus = false;
    app.env_point_sel = None;
    app.selected_instrument_group = None;
    app.select_instrument(1);
    app.handle_keys(&[Key::Delete], false, false);
    match &app.dialog {
        Some(Dialog::Confirm {
            action: ConfirmAction::RemoveInstrument,
            ..
        }) => {}
        other => panic!("expected RemoveInstrument confirmation, got {other:?}"),
    }
    app.execute_action(Action::ConfirmNo);
    assert!(app.lock().module.instruments[0].has_samples());

    // After clicking the sidebar INSTRUMENTS list, Del removes the selected
    // instrument from any screen; clicking elsewhere returns Delete to the editor.
    let mut focus_app = make_app(build_demo_song());
    focus_app.screen = Screen::Pattern;
    assert!(click_spot(&mut focus_app, Action::InstrumentSelect(0)));
    assert!(focus_app.instrument_list_focus);
    focus_app.handle_keys(&[Key::Delete], false, false);
    match &focus_app.dialog {
        Some(Dialog::Confirm {
            action: ConfirmAction::RemoveInstrument,
            ..
        }) => {}
        other => panic!("expected RemoveInstrument confirmation, got {other:?}"),
    }
    focus_app.execute_action(Action::ConfirmYes);
    assert!(focus_app.lock().module.instruments[0].is_unused_slot());
    focus_app.do_undo();
    assert!(focus_app.lock().module.instruments[0].has_samples());
    focus_app.handle_mouse(300, 200, true, false, None);
    focus_app.handle_mouse(300, 200, false, false, None);
    assert!(!focus_app.instrument_list_focus);
    focus_app.handle_keys(&[Key::Delete], false, false);
    assert!(focus_app.dialog.is_none());
    assert!(focus_app.lock().module.instruments[0].has_samples());

    // With an instrument-group header selected, minus removes the group
    // instead of opening an instrument-remove confirmation.
    let mut grp_app = make_app(Module::new(8));
    grp_app.screen = Screen::Pattern;
    grp_app.select_instrument(2);
    grp_app.extend_instrument_selection(3);
    grp_app.create_instrument_group();
    assert_eq!(grp_app.selected_instrument_group, Some(0));
    assert_eq!(grp_app.lock().module.instrument_groups.len(), 1);
    grp_app.execute_action(Action::RemoveInstrument);
    assert!(grp_app.dialog.is_none());
    assert!(grp_app.lock().module.instrument_groups.is_empty());
    assert!(grp_app
        .status_message()
        .unwrap_or("")
        .contains("Ungrouped 'GROUP 1'"));
}
