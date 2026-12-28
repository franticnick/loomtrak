//! Sample editor, import, trim and slice dialog workflows.

use super::*;

#[test]
fn import_wav_and_sample_operations() {
    let dir = temp_dir("wav");
    let wav_path = dir.join("tone.wav");
    let samples: Vec<f32> = (0..2000)
        .flat_map(|i| {
            let v = ((i as f32) * 0.1).sin() * 0.25;
            [v, v]
        })
        .collect();
    loomtrak::wav::write_wav(&wav_path, 44100, &samples).unwrap();

    let mut app = make_app(Module::new(4));
    app.last_dir = dir.clone();
    app.select_instrument(2);
    app.execute_action(Action::SampleImport);
    assert_eq!(app.screen, Screen::Instrument);
    let idx = match &app.dialog {
        Some(Dialog::File(st)) => st
            .entries
            .iter()
            .position(|e| e.name == "tone.wav")
            .expect("wav listed"),
        _ => panic!("expected file dialog"),
    };
    app.file_click_entry(idx);
    assert!(matches!(app.dialog, Some(Dialog::File(_))));
    app.file_confirm();
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[1];
        assert_eq!(ins.samples.len(), 1);
        assert_eq!(ins.samples[0].data.frames(), 2000);
        assert_eq!(ins.samples[0].name, "tone");
        assert_eq!(ins.name, "tone");
        assert_eq!(app.selected_sample, 0);
    }

    // Selection operations: normalize, crop, reverse, loop set/off.
    app.wave_sel = Some((0, 1000));
    app.execute_action(Action::SampleNormalize);
    {
        let eng = app.lock();
        let peak = eng.module.instruments[1].samples[0]
            .data
            .raw()
            .iter()
            .fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(
            (peak - 0.95).abs() < 1e-3,
            "peak after normalize was {peak}"
        );
    }
    app.execute_action(Action::SampleCrop);
    assert_eq!(
        app.lock().module.instruments[1].samples[0].data.frames(),
        1000
    );
    assert!(app.wave_sel.is_none());
    app.execute_action(Action::SampleReverse);
    app.wave_sel = Some((100, 500));
    app.execute_action(Action::SampleLoopSel);
    {
        let s = &app.lock().module.instruments[1].samples[0];
        assert_eq!(s.loop_type, LoopType::Forward);
        assert_eq!(s.loop_start, 100);
        assert_eq!(s.loop_length, 400);
    }
    app.execute_action(Action::SampleLoopOff);
    {
        let s = &app.lock().module.instruments[1].samples[0];
        assert_eq!(s.loop_type, LoopType::None);
        assert_eq!(s.loop_length, 0);
    }
    // Loop type cycling: None -> Forward -> PingPong -> None.
    app.execute_action(Action::SampleLoopCycle);
    assert_eq!(
        app.lock().module.instruments[1].samples[0].loop_type,
        LoopType::Forward
    );
    app.execute_action(Action::SampleLoopCycle);
    assert_eq!(
        app.lock().module.instruments[1].samples[0].loop_type,
        LoopType::PingPong
    );
    app.execute_action(Action::SampleLoopCycle);
    assert_eq!(
        app.lock().module.instruments[1].samples[0].loop_type,
        LoopType::None
    );
}

#[test]
fn stereo_sample_editor_waveform_and_mid_side_tools() {
    let stereo = vec![0.8f32, -0.2, 0.6, -0.4, 0.4, -0.6, 0.2, -0.8];
    let mut m = Module::new(4);
    m.instruments[0] = Instrument {
        name: "Stereo".into(),
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "st".into(),
            data: Pcm::from_interleaved_stereo(stereo.clone()),
            volume: 64,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    let mut app = make_app(m);
    app.screen = Screen::Sample;
    app.selected_instrument = 1;
    app.selected_sample = 0;

    // Waveform body draws separate L (cyan) and R (green) lanes.
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    for action in [
        Action::SampleTab(0),
        Action::SampleTab(1),
        Action::SampleTab(2),
        Action::SampleTab(3),
    ] {
        assert!(
            app.hotspots.iter().any(|h| h.action == action),
            "missing {action:?}"
        );
    }
    // Stereo tools live in the LOOP / FX inspector tab.
    assert!(click_spot(&mut app, Action::SampleTab(1)));
    assert_eq!(app.sample_tab, SampleTab::LoopFx);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    for action in [
        Action::SampleStereoMono,
        Action::SampleSwapChannels,
        Action::SampleMsEncode,
        Action::SampleMsDecode,
        Action::SampleNarrow,
        Action::SampleWiden,
    ] {
        assert!(
            app.hotspots.iter().any(|h| h.action == action),
            "missing {action:?}"
        );
    }
    let wx = loomtrak::ui::layout::WAVE_X + 1;
    let ww = loomtrak::ui::layout::WAVE_W - 2;
    let by = loomtrak::ui::layout::WAVE_BODY_Y;
    let bh = loomtrak::ui::layout::WAVE_BODY_H - 1;
    let cy_top = by + bh / 4;
    let has_col = |y0: i32, y1: i32, want: u32| {
        (y0..y1)
            .any(|y| (wx..wx + ww).any(|x| frame.px[y as usize * SCREEN_W + x as usize] == want))
    };
    assert!(
        has_col(by, cy_top + bh / 4, loomtrak::ui::fb::LCYAN),
        "stereo left lane should draw in cyan"
    );
    assert!(
        has_col(by + bh / 2, by + bh, LGREEN),
        "stereo right lane should draw in green"
    );

    let raw = |app: &App| {
        app.lock().module.instruments[0].samples[0]
            .data
            .stereo_slice()
            .unwrap()
            .to_vec()
    };
    let undo = |app: &mut App| app.handle_keys(&[Key::Z], false, true);
    let assert_orig = |got: &[f32]| {
        for (g, w) in got.iter().zip(&stereo) {
            assert!((g - w).abs() < 1e-6, "{g} vs {w}");
        }
    };

    // Swap L/R, then undo.
    assert!(click_spot(&mut app, Action::SampleSwapChannels));
    assert_eq!(raw(&app), vec![-0.2, 0.8, -0.4, 0.6, -0.6, 0.4, -0.8, 0.2]);
    undo(&mut app);
    assert_eq!(raw(&app), stereo);

    // To M/S encodes L=Mid, R=Side; To L/R decodes back exactly.
    assert!(click_spot(&mut app, Action::SampleMsEncode));
    let ms = raw(&app);
    let expect_ms = [0.3, 0.5, 0.1, 0.5, -0.1, 0.5, -0.3, 0.5];
    for (got, want) in ms.iter().zip(expect_ms) {
        assert!((got - want).abs() < 1e-6, "{got} vs {want}");
    }
    assert!(click_spot(&mut app, Action::SampleMsDecode));
    for (got, want) in raw(&app).iter().zip(&stereo) {
        assert!((got - want).abs() < 1e-6, "{got} vs {want}");
    }

    // Narrow / Widen scale the side signal by 0.75 / 1.25.
    assert!(click_spot(&mut app, Action::SampleNarrow));
    let narrow = raw(&app);
    let expect_narrow = [0.675, -0.075, 0.475, -0.275, 0.275, -0.475, 0.075, -0.675];
    for (got, want) in narrow.iter().zip(expect_narrow) {
        assert!((got - want).abs() < 1e-6, "{got} vs {want}");
    }
    undo(&mut app);
    assert_orig(&raw(&app));
    assert!(click_spot(&mut app, Action::SampleWiden));
    let wide = raw(&app);
    let expect_wide = [0.925, -0.325, 0.725, -0.525, 0.525, -0.725, 0.325, -0.925];
    for (got, want) in wide.iter().zip(expect_wide) {
        assert!((got - want).abs() < 1e-6, "{got} vs {want}");
    }
    undo(&mut app);
    assert_orig(&raw(&app));

    // Crop keeps L/R frame pairing (back in the EDIT tab).
    assert!(click_spot(&mut app, Action::SampleTab(0)));
    app.wave_sel = Some((1, 3));
    assert!(click_spot(&mut app, Action::SampleCrop));
    for (got, want) in raw(&app).iter().zip(&stereo[2..6]) {
        assert!((got - want).abs() < 1e-6, "{got} vs {want}");
    }
    undo(&mut app);

    // Mono downmix converts to mono frames; later stereo-only ops are no-ops.
    assert!(click_spot(&mut app, Action::SampleTab(1)));
    assert!(click_spot(&mut app, Action::SampleStereoMono));
    {
        let eng = app.lock();
        let s = &eng.module.instruments[0].samples[0];
        assert!(s.data.is_mono());
        let mono = s.data.mono_slice().unwrap();
        for (got, want) in mono.iter().zip([0.3f32, 0.1, -0.1, -0.3]) {
            assert!((got - want).abs() < 1e-6, "{got} vs {want}");
        }
    }
    undo(&mut app);
    assert_orig(&raw(&app));

    // Selection ops preserve both channels (normalize, fade, silence).
    assert!(click_spot(&mut app, Action::SampleTab(0)));
    app.wave_sel = Some((0, 4));
    assert!(click_spot(&mut app, Action::SampleFadeIn));
    {
        let s = &app.lock().module.instruments[0].samples[0].data;
        assert!(s.is_stereo());
        assert_eq!(s.frames(), 4);
        assert!(s.raw()[0].abs() < 1e-6 && s.raw()[1].abs() < 1e-6);
        assert!(s.raw()[7].abs() > 1e-3, "last R frame kept audible");
    }
}

#[test]
fn sample_editor_zoom_scroll_tabs_and_waveform_mapping() {
    let mut m = Module::new(4);
    m.instruments[0] = Instrument {
        name: "Zoom".into(),
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "Zoom".into(),
            data: (0..4000)
                .map(|i| ((i as f32) * 0.05).sin() * 0.5)
                .collect::<Vec<_>>()
                .into(),
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    let mut app = make_app(m);
    app.screen = Screen::Sample;
    app.selected_instrument = 1;
    app.selected_sample = 0;
    assert_eq!(app.sample_view_range(4000), (0, 4000));

    // Zoom keeps the centre of the visible window.
    app.handle_keys(&[Key::Equal], false, false);
    assert_eq!(app.sample_zoom, 2);
    assert_eq!(app.sample_view_range(4000), (1000, 3000));
    app.handle_keys(&[Key::Equal], false, false);
    assert_eq!(app.sample_zoom, 4);
    assert_eq!(app.sample_view_range(4000), (1500, 2500));

    // Scroll by quarter-view steps.
    app.execute_action(Action::SampleScroll(1));
    assert_eq!(app.sample_view_range(4000), (1750, 2750));
    app.execute_action(Action::SampleScroll(-1));
    assert_eq!(app.sample_view_range(4000), (1500, 2500));

    // Wheel over the waveform scrolls; Shift+Wheel zooms at the view centre.
    let mid_x = loomtrak::ui::layout::WAVE_X + loomtrak::ui::layout::WAVE_W / 2;
    let wave_y = loomtrak::ui::layout::WAVE_BODY_Y + 20;
    app.handle_mouse(mid_x, wave_y, false, false, Some((0.0, -1.0)));
    assert_eq!(app.sample_view_range(4000), (1750, 2750));
    app.handle_mouse(mid_x, wave_y, false, true, Some((0.0, 1.0)));
    assert_eq!(app.sample_zoom, 8);
    assert_eq!(app.sample_view_range(4000), (2000, 2500));

    // Selection and loop drags use the zoomed frame mapping.
    let (vs, ve) = app.sample_view_range(4000);
    let span = ve - vs;
    let x25 = loomtrak::ui::layout::WAVE_X + loomtrak::ui::layout::WAVE_W / 4;
    let x75 = loomtrak::ui::layout::WAVE_X + (loomtrak::ui::layout::WAVE_W * 3) / 4;
    let expect_a = loomtrak::ui::layout::px_to_view_frame(
        x25,
        vs,
        span,
        loomtrak::ui::layout::WAVE_X,
        loomtrak::ui::layout::WAVE_W,
    )
    .min(3999);
    let expect_b = loomtrak::ui::layout::px_to_view_frame(
        x75,
        vs,
        span,
        loomtrak::ui::layout::WAVE_X,
        loomtrak::ui::layout::WAVE_W,
    )
    .min(3999);
    app.handle_mouse(x25, wave_y, true, false, None);
    app.handle_mouse(x75, wave_y, true, false, None);
    app.handle_mouse(x75, wave_y, false, false, None);
    assert_eq!(app.wave_sel, Some((expect_a, expect_b + 1)));

    let loop_y = loomtrak::ui::layout::WAVE_LOOP_LANE_Y + 5;
    app.handle_mouse(x25, loop_y, true, false, None);
    app.handle_mouse(x75, loop_y, true, false, None);
    app.handle_mouse(x75, loop_y, false, false, None);
    {
        let s = &app.lock().module.instruments[0].samples[0];
        assert_eq!(s.loop_type, LoopType::Forward);
        assert_eq!(s.loop_start as usize, expect_a);
        assert_eq!(s.loop_length as usize, expect_b - expect_a);
    }

    // Fit restores the whole sample; keyboard/click zoom actions exist.
    app.handle_keys(&[Key::Key0], false, false);
    assert_eq!(app.sample_zoom, 1);
    assert_eq!(app.sample_view_range(4000), (0, 4000));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    for action in [
        Action::SampleZoom(-1),
        Action::SampleZoom(1),
        Action::SampleZoomFit,
        Action::SampleScroll(-1),
        Action::SampleScroll(1),
        Action::SampleTab(0),
        Action::SampleTab(1),
        Action::SampleTab(2),
        Action::SampleTab(3),
    ] {
        assert!(
            app.hotspots.iter().any(|h| h.action == action),
            "missing {action:?}"
        );
    }

    // Inspector tabs swap the visible operation set.
    app.handle_keys(&[Key::PageDown], false, false);
    assert_eq!(app.sample_tab, SampleTab::LoopFx);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::SampleSwapChannels));
    assert!(!app
        .hotspots
        .iter()
        .any(|h| h.action == Action::SampleNormalize));
    app.handle_keys(&[Key::PageDown], false, false);
    assert_eq!(app.sample_tab, SampleTab::Params);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::NumFieldSelect(NumField::SmpVolume)));
    app.handle_keys(&[Key::PageUp], false, false);
    assert_eq!(app.sample_tab, SampleTab::LoopFx);
    app.execute_action(Action::SampleTab(3));
    assert_eq!(app.sample_tab, SampleTab::Info);

    // Switching samples resets the zoom view.
    app.handle_keys(&[Key::Equal], false, false);
    assert_eq!(app.sample_zoom, 2);
    app.select_sample(0);
    assert_eq!(app.sample_zoom, 1);
    app.sample_scroll_view(1);
    assert_eq!(app.sample_view_range(4000), (0, 4000));
}

/// Golden pixel hashes for stable screens/dialogs. When a UI change is
/// intentional, update the expected table after visually checking the diff.
#[test]
fn sample_trim_auto_silence_and_slice_by_transient_keep_stereo() {
    let frames = 6000usize;
    let bursts = [500usize, 2000, 3500];
    let mut interleaved = vec![0.0f32; frames * 2];
    for &start in &bursts {
        for i in start..start + 220 {
            interleaved[i * 2] = 0.6;
            interleaved[i * 2 + 1] = -0.3;
        }
    }
    let pcm = Pcm::from_interleaved_stereo(interleaved);
    let mut m = Module::new(4);
    m.instruments[0] = Instrument {
        name: "Drums".into(),
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "Loop".into(),
            data: pcm,
            volume: 64,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    let mut app = make_app(m);
    app.screen = Screen::Sample;
    app.selected_instrument = 1;
    app.selected_sample = 0;

    // Trim strips 500 leading and 2280 trailing silent frames, keeping L/R.
    assert!(click_spot(&mut app, Action::SampleTrim));
    {
        let eng = app.lock();
        let s = &eng.module.instruments[0].samples[0];
        assert_eq!(s.frames(), 3220);
        assert!(s.data.is_stereo());
        assert_eq!(s.data.raw()[0], 0.6);
        assert_eq!(s.data.raw()[1], -0.3);
        let n = s.data.raw().len();
        assert_eq!(s.data.raw()[n - 2], 0.6);
        assert_eq!(s.data.raw()[n - 1], -0.3);
    }
    // A second trim finds nothing left and does not push another edit.
    let undo_before = app.undo.len();
    assert!(click_spot(&mut app, Action::SampleTrim));
    assert_eq!(app.undo.len(), undo_before);
    assert!(app
        .status
        .as_ref()
        .is_some_and(|(msg, _)| msg.contains("no silence to trim")));
    // Undo restores the original full sample.
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.instruments[0].samples[0].frames(), frames);

    // Slice opens a planner dialog. Switching to the merged instrument
    // destination and disabling snap/fade makes the old deterministic check.
    assert!(click_spot(&mut app, Action::OpenSampleSlice));
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.mode, SliceModeUi::Transient);
            assert_eq!(st.destination, SliceDestinationUi::InstrumentGroup);
            assert!(st.create_grid);
            assert!(st.valid, "{}", st.message);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    app.execute_action(Action::SliceDestination(0));
    app.handle_keys(&[Key::Z], false, false); // zero-snap off
    app.handle_keys(&[Key::F], false, false); // edge fade off
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(
                st.bounds,
                vec![500, 2000, 3500, 6000],
                "transient boundaries"
            );
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.selected_instrument, 2);
    assert_eq!(app.selected_sample, 0);
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[1];
        assert_eq!(ins.name, "Loop SLC");
        assert_eq!(ins.samples.len(), 3);
        let lens: Vec<usize> = ins.samples.iter().map(|s| s.frames()).collect();
        assert_eq!(lens, vec![1500, 1500, 2500]);
        for (i, slice) in ins.samples.iter().enumerate() {
            assert!(slice.data.is_stereo(), "slice {i} lost stereo");
            assert_eq!(slice.data.raw()[0], 0.6);
            assert_eq!(slice.data.raw()[1], -0.3);
            assert_eq!(slice.name, format!("Loop {:02}", i + 1));
            assert_eq!(slice.rel_note, -(i as i8));
            assert_eq!(slice.loop_type, LoopType::None);
            assert_eq!(ins.sample_map[48 + i], i as u8);
        }
    }
    // One undo removes the whole slice instrument and keeps the source intact.
    // Selection returns to the source recording instead of staying on the now
    // empty slice slot (which made the recording look like it had vanished).
    app.handle_keys(&[Key::Z], false, true);
    {
        let eng = app.lock();
        assert!(eng.module.instruments[1].samples.is_empty());
        assert_eq!(eng.module.instruments[0].samples[0].frames(), frames);
    }
    assert_eq!(app.selected_instrument, 1);
    assert_eq!(app.selected_sample, 0);
    // Redo brings back the slice instrument and selects it.
    app.handle_keys(&[Key::Y], false, true);
    assert_eq!(app.selected_instrument, 2);
    assert_eq!(app.selected_sample, 0);
    assert_eq!(app.lock().module.instruments[1].samples.len(), 3);
    // Undo again before the next region-slice case so slots 1.. are free.
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.selected_instrument, 1);
    assert!(app.lock().module.instruments[1].samples.is_empty());

    // A selection limits slicing to that region.
    app.selected_instrument = 1;
    app.selected_sample = 0;
    app.wave_sel = Some((1800, 3800));
    assert!(click_spot(&mut app, Action::OpenSampleSlice));
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.selection, Some((1800, 3800)));
            assert!(st.use_selection);
            assert_eq!((st.region_start, st.region_end), (1800, 3800));
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    app.execute_action(Action::SliceDestination(0));
    app.handle_keys(&[Key::Z], false, false);
    app.handle_keys(&[Key::F], false, false);
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[1];
        assert_eq!(ins.samples.len(), 2);
        assert_eq!(ins.samples[0].frames(), 1500);
        assert_eq!(ins.samples[1].frames(), 300);
    }
    app.handle_keys(&[Key::Z], false, true);

    // A continuous tone has no attacks: the dialog explains why and Apply
    // cannot run, leaving the module and undo history untouched.
    let mut flat = Module::new(4);
    flat.instruments[0].name = "Flat".into();
    flat.instruments[0].sample_map = [0; 96];
    flat.instruments[0].samples.push(Sample {
        name: "Steady".into(),
        data: vec![0.4; 4000].into(),
        ..Sample::default()
    });
    let mut flat_app = make_app(flat);
    flat_app.screen = Screen::Sample;
    flat_app.selected_instrument = 1;
    flat_app.selected_sample = 0;
    assert!(click_spot(&mut flat_app, Action::OpenSampleSlice));
    match flat_app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert!(!st.valid);
            assert!(st.message.contains("No transients"), "{}", st.message);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    flat_app.handle_keys(&[Key::Enter], false, false);
    assert!(matches!(flat_app.dialog, Some(Dialog::SampleSlice(_))));
    assert!(flat_app.lock().module.instruments[1].samples.is_empty());
    assert_eq!(flat_app.undo.len(), 0);
}

#[test]
fn slice_dialog_modes_group_and_grid_are_one_undo_step() {
    let frames = 6000usize;
    let bursts = [500usize, 2000, 3500];
    let mut interleaved = vec![0.0f32; frames * 2];
    for &start in &bursts {
        for i in start..start + 220 {
            interleaved[i * 2] = 0.6;
            interleaved[i * 2 + 1] = -0.3;
        }
    }
    let mut m = Module::new(4);
    m.instruments[0] = Instrument {
        name: "Drums".into(),
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "Loop".into(),
            data: Pcm::from_interleaved_stereo(interleaved),
            volume: 64,
            bits: 16,
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    let mut app = make_app(m);
    app.screen = Screen::Sample;
    app.selected_instrument = 1;
    app.selected_sample = 0;
    assert!(click_spot(&mut app, Action::OpenSampleSlice));

    // The new dialog exposes every control as a clickable hotspot.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    for action in [
        Action::SliceMode(0),
        Action::SliceMode(1),
        Action::SliceMode(2),
        Action::SliceMode(3),
        Action::SliceSensitivityKnob,
        Action::SliceMaxSlices(-1),
        Action::SliceMaxSlices(1),
        Action::SliceToggleRegion,
        Action::SliceToggleNormalize,
        Action::SliceToggleZeroSnap,
        Action::SliceToggleEdgeFade,
        Action::SliceDestination(0),
        Action::SliceDestination(1),
        Action::SliceDestination(2),
        Action::SlicePreviewToggle,
        Action::SliceToggleCreateGrid,
        Action::SliceConfirm,
        Action::SliceCancel,
    ] {
        assert!(
            app.hotspots.iter().any(|h| h.action == action),
            "missing Slice hotspot {action:?}"
        );
    }

    // Toggle options and destinations with the keyboard.
    app.handle_keys(&[Key::N], false, false); // normalize on
    app.handle_keys(&[Key::F], false, false); // edge fade off
    app.handle_keys(&[Key::Z], false, false); // zero snap off
    app.handle_keys(&[Key::D], false, false); // group -> split into layers
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if st.destination == SliceDestinationUi::LayersInInstrument && st.valid
    ));
    app.handle_keys(&[Key::D], false, false); // -> merged
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if st.destination == SliceDestinationUi::MergedInstrument && st.valid
    ));
    app.handle_keys(&[Key::D], false, false); // -> group
    app.handle_keys(&[Key::G], false, false); // create grid off
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if st.destination == SliceDestinationUi::InstrumentGroup && !st.create_grid && st.valid
    ));
    app.handle_keys(&[Key::G], false, false); // create grid on

    // Equal mode and part stepping.
    app.handle_keys(&[Key::Key3], false, false);
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.mode, SliceModeUi::Equal);
            assert_eq!(st.equal_parts, 4);
            assert_eq!(st.bounds, vec![0, 1500, 3000, 4500, 6000]);
            assert!(st.valid);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::Right], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st)) if st.equal_parts == 5
    ));
    app.handle_keys(&[Key::Left], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st)) if st.equal_parts == 4
    ));

    // Beat-grid mode: 1 BAR / 1/2 at 125 BPM are too long for 0.7 s; 1/4
    // splits the sample into two slices and 1/8 into three.
    app.handle_keys(&[Key::Key2], false, false);
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.mode, SliceModeUi::Grid);
            assert_eq!(st.grid_div, 4);
            assert!(!st.valid);
            assert!(
                st.message.contains("shorter than one grid step"),
                "{}",
                st.message
            );
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::Left], false, false); // 1/2
    app.handle_keys(&[Key::Left], false, false); // 1/4
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.grid_div, 2);
            assert!(st.valid, "{}", st.message);
            assert_eq!(st.bounds, vec![0, 4014, 6000]);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::Left], false, false); // 1/8
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.bounds, vec![0, 2007, 4014, 6000]);
            assert!(st.valid);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }

    // Transient mode sensitivity / max-slices controls.
    app.handle_keys(&[Key::Key1], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if st.mode == SliceModeUi::Transient
                && (st.sensitivity - 5.0).abs() < 1e-4
                && st.max_slices == 16
                && st.bounds == vec![500, 2000, 3500, 6000]
    ));
    app.handle_keys(&[Key::Left], false, false);
    app.handle_keys(&[Key::Up], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if (st.sensitivity - 4.9).abs() < 1e-4 && st.max_slices == 15
    ));
    app.handle_keys(&[Key::Right], false, false);
    app.handle_keys(&[Key::Down], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if (st.sensitivity - 5.0).abs() < 1e-4 && st.max_slices == 16
    ));

    // The sensitivity control is a continuous rotary knob: vertical drag
    // changes it smoothly in 0.1 steps and wheel nudges it.
    let (kcx, kcy) = loomtrak::ui::layout::slice_sensitivity_knob_center();
    app.handle_mouse(kcx, kcy, true, false, None);
    app.handle_mouse(kcx, kcy - 12, true, false, None);
    app.handle_mouse(kcx, kcy - 12, false, false, None);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st)) if (st.sensitivity - 5.8).abs() < 1e-4
    ));
    app.handle_mouse(kcx, kcy, false, false, Some((0.0, 1.0)));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st)) if (st.sensitivity - 5.9).abs() < 1e-4
    ));
    app.handle_mouse(kcx, kcy, false, false, Some((0.0, -1.0)));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st)) if (st.sensitivity - 5.8).abs() < 1e-4
    ));
    for _ in 0..8 {
        app.handle_keys(&[Key::Left], false, false);
    }
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st)) if (st.sensitivity - 5.0).abs() < 1e-4
    ));
    // Max slices clamps at 2; restore 16 for the three-slice group pass.
    app.execute_action(Action::SliceMaxSlices(-14));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st)) if st.max_slices == 2
    ));
    app.execute_action(Action::SliceMaxSlices(14));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if st.max_slices == 16 && st.bounds == vec![500, 2000, 3500, 6000]
    ));

    // Apply to an Instrument Group + GRID (with normalize on).
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.screen, Screen::Grid);
    let group_idx = {
        let eng = app.lock();
        let module = &eng.module;
        assert_eq!(module.instruments[0].samples.len(), 1, "source intact");
        assert_eq!(module.instrument_groups.len(), 1);
        let group = &module.instrument_groups[0];
        assert_eq!(group.name, "Loop SLC");
        assert_eq!((group.start, group.count, group.collapsed), (1, 3, false));
        for i in 0..3 {
            let ins = &module.instruments[1 + i];
            assert_eq!(ins.name, format!("Loop {:02}", i + 1));
            assert_eq!(ins.samples.len(), 1);
            let slice = &ins.samples[0];
            assert_eq!(slice.name, format!("Loop {:02}", i + 1));
            assert!(slice.data.is_stereo(), "slice {i} lost stereo");
            assert_eq!(slice.rel_note, 0, "group slices keep native pitch at C-4");
            assert!((slice.data.peak() - 0.95).abs() < 0.01, "normalized slice");
            assert!(ins.sample_map.iter().all(|&v| v == 0));
        }
        assert_eq!(module.grids.len(), 1);
        let grid = &module.grids[0];
        assert_eq!(grid.name, "Loop SLC");
        assert_eq!(grid.base_channel, 4);
        assert_eq!(grid.columns, vec![2, 3, 4]);
        assert_eq!(module.channels, 7);
        assert!(module
            .channel_groups
            .iter()
            .any(|g| g.name == "Loop SLC" && g.start == 4 && g.count == 3));
        0usize
    };
    assert_eq!(app.grid_index, 0);
    assert_eq!(app.selected_instrument, 2);
    assert_eq!(app.selected_sample, 0);
    assert_eq!(app.selected_instrument_group, Some(group_idx));

    // One undo removes instruments, group, GRID, channels and leaves source.
    app.handle_keys(&[Key::Z], false, true);
    {
        let eng = app.lock();
        let module = &eng.module;
        assert!(module.instruments[1..4].iter().all(|i| i.is_unused_slot()));
        assert!(module.instrument_groups.is_empty());
        assert!(module.grids.is_empty());
        assert!(module.channel_groups.is_empty());
        assert_eq!(module.channels, 4);
        assert_eq!(module.instruments[0].samples[0].frames(), frames);
    }
    assert_eq!(app.selected_instrument, 1);
    assert_eq!(app.selected_sample, 0);
}

#[test]
fn slice_dialog_preview_audition_and_layers_destination() {
    let mut m = Module::new(4);
    m.instruments[0].name = "Kit".into();
    m.instruments[0].sample_map = [0; 96];
    m.instruments[0].samples.push(Sample {
        name: "Keep".into(),
        data: vec![0.1; 4000].into(),
        ..Sample::default()
    });
    let frames = 6000usize;
    let mut interleaved = vec![0.0f32; frames * 2];
    for start in [500usize, 2000, 3500] {
        for i in start..start + 220 {
            interleaved[i * 2] = 0.6;
            interleaved[i * 2 + 1] = -0.3;
        }
    }
    m.instruments[0].samples.push(Sample {
        name: "Loop".into(),
        data: Pcm::from_interleaved_stereo(interleaved),
        volume: 64,
        bits: 16,
        ..Sample::default()
    });
    let mut app = make_app(m);
    app.screen = Screen::Sample;
    app.selected_instrument = 1;
    app.selected_sample = 1;
    assert!(click_spot(&mut app, Action::OpenSampleSlice));
    app.handle_keys(&[Key::Z], false, false); // zero-snap off for exact equal cuts
    app.handle_keys(&[Key::Key3], false, false); // Equal mode: 4 equal slices
    app.handle_keys(&[Key::Left], false, false); // 3 parts -> 2000-frame slices
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.equal_parts, 3);
            assert_eq!(st.bounds, vec![0, 2000, 4000, 6000]);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }

    // Space starts a sequential audition through the planned slices.
    app.handle_keys(&[Key::Space], false, false);
    assert_eq!(
        app.slice_preview,
        Some(loomtrak::ui::app::SlicePreviewState {
            slice: 0,
            sequence: true
        })
    );
    assert!(app.lock().preview_sample_pos(1, 1).is_some());
    // Simulate each slice finishing: update advances through the plan and
    // clears the audition after the last slice.
    for expected_slice in 1..3 {
        app.lock().stop_preview();
        app.update_slice_preview();
        assert_eq!(
            app.slice_preview,
            Some(loomtrak::ui::app::SlicePreviewState {
                slice: expected_slice,
                sequence: true
            })
        );
        assert!(app.lock().preview_sample_pos(1, 1).is_some());
    }
    app.lock().stop_preview();
    app.update_slice_preview();
    assert!(app.slice_preview.is_none());

    // Clicking the slice bar strip auditions one slice, and a body click in
    // non-Manual modes does the same.
    let (wx, wy, ww, wh) = loomtrak::ui::layout::slice_wave_rect();
    let strip_y = wy + 4;
    app.handle_mouse(wx + ww / 2, strip_y, true, false, None);
    app.handle_mouse(wx + ww / 2, strip_y, false, false, None);
    assert_eq!(
        app.slice_preview,
        Some(loomtrak::ui::app::SlicePreviewState {
            slice: 1,
            sequence: false
        })
    );
    assert!(app.lock().preview_sample_pos(1, 1).is_some());
    app.handle_mouse(wx + ww / 2, wy + wh / 2, true, false, None);
    app.handle_mouse(wx + ww / 2, wy + wh / 2, false, false, None);
    assert_eq!(
        app.slice_preview,
        Some(loomtrak::ui::app::SlicePreviewState {
            slice: 1,
            sequence: false
        })
    );
    // Changing the plan stops a stale audition.
    app.handle_keys(&[Key::Left], false, false); // parts 3 -> 2, bounds change
    assert!(app.slice_preview.is_none());
    assert!(app.lock().preview_sample_pos(1, 1).is_none());
    app.handle_keys(&[Key::Right], false, false); // back to 3 parts

    // Split the selected layer into 3 layers inside the same instrument.
    app.execute_action(Action::SliceDestination(2));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if st.destination == SliceDestinationUi::LayersInInstrument && st.valid
    ));
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.screen, Screen::Instrument);
    assert_eq!(app.selected_instrument, 1);
    assert_eq!(app.selected_sample, 1);
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.samples.len(), 4, "Keep + 3 slice layers");
        assert_eq!(ins.samples[0].name, "Keep");
        for i in 0..3 {
            assert_eq!(ins.samples[1 + i].name, format!("Loop {:02}", i + 1));
            assert!(ins.samples[1 + i].data.is_stereo());
            assert_eq!(ins.samples[1 + i].rel_note, -(i as i8));
            assert_eq!(ins.sample_map[48 + i], (1 + i) as u8);
        }
        assert_eq!(ins.sample_map[47], 0, "unmapped notes keep old mapping");
    }
    // One undo restores the original two layers and map.
    app.handle_keys(&[Key::Z], false, true);
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.samples.len(), 2);
        assert_eq!(ins.samples[1].name, "Loop");
        assert_eq!(ins.samples[1].frames(), frames);
        assert!(ins.sample_map.iter().all(|&v| v == 0));
    }
    assert_eq!(app.selected_sample, 1);
}

#[test]
fn slice_dialog_remove_slice_skips_region_and_renumbers() {
    let mut m = Module::new(4);
    m.instruments[0].name = "Ramp".into();
    m.instruments[0].sample_map = [0; 96];
    m.instruments[0].samples.push(Sample {
        name: "Ramp".into(),
        data: (0..4000)
            .map(|i| (i as f32 + 1.0) / 5000.0)
            .collect::<Vec<f32>>()
            .into(),
        volume: 64,
        bits: 16,
        ..Sample::default()
    });
    let mut app = make_app(m);
    app.screen = Screen::Sample;
    app.selected_instrument = 1;
    app.selected_sample = 0;
    assert!(click_spot(&mut app, Action::OpenSampleSlice));
    app.handle_keys(&[Key::Z], false, false); // zero-snap off for exact quarters
    app.handle_keys(&[Key::Key3], false, false); // Equal: 4 x 1000 frames
    app.handle_keys(&[Key::F], false, false); // edge fade off

    let (wx, wy, ww, _wh) = loomtrak::ui::layout::slice_wave_rect();
    let strip_y = wy + 4;
    let x_slice = |i: usize| wx + (((i * 2 + 1) * ww as usize) / 8) as i32;
    let click_slice = |app: &mut App, i: usize| {
        app.handle_mouse(x_slice(i), strip_y, true, false, None);
        app.handle_mouse(x_slice(i), strip_y, false, false, None);
    };

    // Clicking a slice selects it and auditions it.
    click_slice(&mut app, 2);
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.selected_slice, Some(2));
            assert_eq!(st.slices.len(), 4);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    assert_eq!(
        app.slice_preview,
        Some(loomtrak::ui::app::SlicePreviewState {
            slice: 2,
            sequence: false
        })
    );

    // Delete removes the selected slice (slice 3: 2000..3000 skipped) and
    // stops its audition; the remaining slices keep their original audio.
    app.handle_keys(&[Key::Delete], false, false);
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.bounds, vec![0, 1000, 2000, 3000, 4000]);
            assert_eq!(st.slices, vec![(0, 1000), (1000, 2000), (3000, 4000)]);
            assert_eq!(st.selected_slice, Some(2));
            assert!(st.slices_customized);
            assert!(st.valid, "{}", st.message);
            assert!(st.message.contains("3 slice(s)"), "{}", st.message);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    assert!(app.slice_preview.is_none());
    assert!(app.lock().preview_sample_pos(1, 0).is_none());
    assert!(app
        .status
        .as_ref()
        .is_some_and(|(msg, _)| msg.contains("Removed slice 3")));

    // Clicking the removed gap clears selection instead of auditioning.
    click_slice(&mut app, 2);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st)) if st.selected_slice.is_none()
    ));
    assert!(app.slice_preview.is_none());
    // Clicking the old slice 4 now auditions renumbered slice 3 (index 2).
    click_slice(&mut app, 3);
    assert_eq!(
        app.slice_preview,
        Some(loomtrak::ui::app::SlicePreviewState {
            slice: 2,
            sequence: false
        })
    );

    // Option toggles that don't change boundaries keep the removal.
    app.handle_keys(&[Key::N], false, false);
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert!(st.normalize);
            assert_eq!(st.slices, vec![(0, 1000), (1000, 2000), (3000, 4000)]);
            assert_eq!(st.selected_slice, Some(2));
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::N], false, false); // normalize off

    // Apply to a merged instrument: three samples with the original frames.
    app.execute_action(Action::SliceDestination(0));
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    let eng = app.lock();
    let ins = &eng.module.instruments[1];
    assert_eq!(ins.name, "Ramp SLC");
    assert_eq!(ins.samples.len(), 3);
    let lens: Vec<usize> = ins.samples.iter().map(|s| s.frames()).collect();
    assert_eq!(lens, vec![1000, 1000, 1000]);
    assert_eq!(ins.samples[0].name, "Ramp 01");
    assert_eq!(ins.samples[1].name, "Ramp 02");
    assert_eq!(ins.samples[2].name, "Ramp 03");
    let starts: Vec<f32> = ins.samples.iter().map(|s| s.data.raw()[0]).collect();
    assert!((starts[0] - 1.0 / 5000.0).abs() < 1e-6);
    assert!((starts[1] - 1001.0 / 5000.0).abs() < 1e-6);
    assert!((starts[2] - 3001.0 / 5000.0).abs() < 1e-6);
    assert_eq!(ins.sample_map[48], 0);
    assert_eq!(ins.sample_map[49], 1);
    assert_eq!(ins.sample_map[50], 2);
    assert_eq!(ins.sample_map[51], 0);
}

#[test]
fn slice_dialog_remove_button_minimum_and_regeneration() {
    let mut m = Module::new(4);
    m.instruments[0].sample_map = [0; 96];
    m.instruments[0].samples.push(Sample {
        name: "Tone".into(),
        data: vec![0.4; 4000].into(),
        ..Sample::default()
    });
    let mut app = make_app(m);
    app.screen = Screen::Sample;
    app.selected_instrument = 1;
    app.selected_sample = 0;
    assert!(click_spot(&mut app, Action::OpenSampleSlice));
    app.handle_keys(&[Key::Z], false, false);
    app.handle_keys(&[Key::Key3], false, false);
    let (wx, wy, ww, _) = loomtrak::ui::layout::slice_wave_rect();
    let strip_y = wy + 4;
    let x_slice = |i: usize| wx + (((i * 2 + 1) * ww as usize) / 8) as i32;
    // Select slice 2 and remove it with the dialog's Remove Slice button.
    app.handle_mouse(x_slice(1), strip_y, true, false, None);
    app.handle_mouse(x_slice(1), strip_y, false, false, None);
    assert!(click_spot(&mut app, Action::SliceRemove));
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.slices, vec![(0, 1000), (2000, 3000), (3000, 4000)]);
            assert_eq!(st.selected_slice, Some(1));
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    // Remove the now-selected slice 2 (old slice 3) via button again.
    assert!(click_spot(&mut app, Action::SliceRemove));
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.slices, vec![(0, 1000), (3000, 4000)]);
            assert_eq!(st.selected_slice, Some(1));
            assert!(st.valid);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    // The two-slice minimum is enforced (Delete/button both refuse).
    app.handle_keys(&[Key::Delete], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st)) if st.slices.len() == 2
    ));
    assert!(app
        .status
        .as_ref()
        .is_some_and(|(msg, _)| msg.contains("At least 2 slices")));
    assert!(click_spot(&mut app, Action::SliceRemove));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st)) if st.slices.len() == 2
    ));

    // Changing a slicing parameter regenerates a fresh contiguous plan.
    app.handle_keys(&[Key::Left], false, false); // equal parts 4 -> 3
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.equal_parts, 3);
            assert_eq!(st.slices.len(), 3);
            assert_eq!(st.slices.first().map(|s| s.0), Some(0));
            assert_eq!(st.slices.last().map(|s| s.1), Some(4000));
            assert!(!st.slices_customized);
            assert_eq!(st.selected_slice, None);
            for w in st.slices.windows(2) {
                assert_eq!(w[0].1, w[1].0, "regenerated slices are contiguous");
            }
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
}

#[test]
fn slice_dialog_manual_markers_grid_equal_and_region_controls() {
    let mut m = Module::new(4);
    m.instruments[0].name = "Flat".into();
    m.instruments[0].sample_map = [0; 96];
    m.instruments[0].samples.push(Sample {
        name: "Steady".into(),
        data: vec![0.4; 8000].into(),
        ..Sample::default()
    });
    let mut app = make_app(m);
    app.screen = Screen::Sample;
    app.selected_instrument = 1;
    app.selected_sample = 0;
    assert!(click_spot(&mut app, Action::OpenSampleSlice));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st)) if !st.valid && st.message.contains("No transients")
    ));

    // Manual mode: click waveform to add markers, click marker to remove.
    app.handle_keys(&[Key::Key4], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if st.mode == SliceModeUi::Manual && !st.valid && st.bounds == vec![0, 8000]
    ));
    let (wx, wy, ww, wh) = loomtrak::ui::layout::slice_wave_rect();
    let click_frame = |app: &mut App, frame: usize| {
        let x = wx + ((frame * ww as usize) / 8000) as i32;
        let y = wy + wh / 2;
        app.handle_mouse(x, y, true, false, None);
        app.handle_mouse(x, y, false, false, None);
    };
    click_frame(&mut app, 2000);
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.manual_markers.len(), 1);
            assert!(st.valid, "{}", st.message);
            assert_eq!(st.bounds.len(), 3);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    click_frame(&mut app, 4000);
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.manual_markers.len(), 2);
            assert_eq!(st.bounds.len(), 4);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    // Clicking near the first marker removes it.
    click_frame(&mut app, 2000);
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!(st.manual_markers.len(), 1);
            assert!(st.bounds.len() == 3);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }

    // Grid + equal modes on the same flat sample.
    app.handle_keys(&[Key::Key2], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if st.mode == SliceModeUi::Grid && !st.valid && st.grid_div == 4
    ));
    app.handle_keys(&[Key::Left], false, false); // 1/2
    app.handle_keys(&[Key::Left], false, false); // 1/4
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if st.mode == SliceModeUi::Grid
                && st.grid_div == 2
                && st.bounds == vec![0, 4014, 8000]
                && st.valid
    ));
    app.handle_keys(&[Key::Right], false, false); // 1/2 -> one slice
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st)) if !st.valid
    ));
    app.handle_keys(&[Key::Left], false, false);
    app.handle_keys(&[Key::Key3], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if st.mode == SliceModeUi::Equal
                && st.bounds == vec![0, 2000, 4000, 6000, 8000]
                && st.valid
    ));

    // Region toggling with a waveform selection.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    app.wave_sel = Some((1000, 5000));
    assert!(click_spot(&mut app, Action::OpenSampleSlice));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if st.selection == Some((1000, 5000))
                && st.use_selection
                && (st.region_start, st.region_end) == (1000, 5000)
    ));
    app.handle_keys(&[Key::R], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if !st.use_selection && (st.region_start, st.region_end) == (0, 8000)
    ));
    app.handle_keys(&[Key::R], false, false);
    app.handle_keys(&[Key::Key3], false, false);
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert!(st.use_selection);
            assert_eq!(st.bounds, vec![1000, 2000, 3000, 4000, 5000]);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(app
        .status
        .as_ref()
        .is_some_and(|(msg, _)| msg.contains("Slice cancelled")));
    assert_eq!(app.undo.len(), 0);
}

#[test]
fn render_to_sample_dialog_bounces_pattern_channel_and_song() {
    let mut app = make_app(bounce_test_module(vec![0, 0]));
    app.screen = Screen::Sample;
    app.selected_instrument = 1;
    app.selected_sample = 0;
    app.cursor_channel = 0;
    {
        let mut eng = app.lock();
        eng.channel_pan[0] = 0; // hard left
        eng.channel_pan[1] = 255; // hard right
    }

    // Open through the Sample header Render hotspot.
    assert!(click_spot(&mut app, Action::OpenSampleRender));
    match app.dialog.as_ref() {
        Some(Dialog::SampleRender(st)) => {
            assert_eq!(st.scope, SampleRenderScope::Pattern);
            assert_eq!(st.channel, 0);
            assert!(st.target_new);
            assert!(!st.normalize);
        }
        other => panic!("expected SampleRender dialog, got {other:?}"),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    for action in [
        Action::SampleRenderScope(0),
        Action::SampleRenderScope(1),
        Action::SampleRenderScope(2),
        Action::SampleRenderChannel(-1),
        Action::SampleRenderChannel(1),
        Action::SampleRenderSetTarget(true),
        Action::SampleRenderSetTarget(false),
        Action::SampleRenderToggleNormalize,
        Action::SampleRenderConfirm,
        Action::SampleRenderCancel,
    ] {
        assert!(
            app.hotspots.iter().any(|h| h.action == action),
            "missing render hotspot {action:?}"
        );
    }

    // Scope/channel/normalize/target keyboard controls.
    app.handle_keys(&[Key::Right], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleRender(st)) if st.scope == SampleRenderScope::Channel
    ));
    app.handle_keys(&[Key::Down], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleRender(st)) if st.channel == 1
    ));
    app.handle_keys(&[Key::Up], false, false);
    app.handle_keys(&[Key::N], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleRender(st)) if st.normalize && st.channel == 0
    ));
    app.handle_keys(&[Key::T], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleRender(st)) if !st.target_new
    ));
    app.handle_keys(&[Key::T], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleRender(st)) if st.target_new
    ));

    // CHANNEL render (channel 1 soloed, normalized): new stereo sample in the
    // first empty instrument, containing only the hard-left channel.
    assert!(click_spot(&mut app, Action::SampleRenderConfirm));
    assert!(app.dialog.is_none());
    assert_eq!(app.selected_instrument, 3);
    assert_eq!(app.selected_sample, 0);
    let channel_sample = app.lock().module.instruments[2].samples[0].clone();
    assert_eq!(app.lock().module.instruments[2].samples[0].name, "P00 ch01");
    assert!(channel_sample.is_stereo());
    assert!(
        channel_sample.frames() > 3000,
        "{} frames",
        channel_sample.frames()
    );
    assert!((channel_sample.data.peak() - 0.95).abs() < 0.01);
    let (left, right) = stereo_peaks(&channel_sample);
    assert!(left > 0.1, "left should carry channel 0: {left}");
    assert!(right < 0.002, "right should be silent: {right}");
    let (rel, fine) = rate_to_relnote(44_100);
    assert_eq!(channel_sample.rel_note, rel);
    assert_eq!(channel_sample.finetune, fine);
    assert!(app.undo_label().is_some_and(|l| l.contains("render")));
    app.handle_keys(&[Key::Z], false, true);
    assert!(app.lock().module.instruments[2].samples.is_empty());

    // PATTERN render into the CURRENT instrument keeps both channels (left
    // and right now both audible) and adds a second sample.
    app.selected_instrument = 1;
    app.selected_sample = 0;
    assert!(click_spot(&mut app, Action::OpenSampleRender));
    app.handle_keys(&[Key::T], false, false);
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.selected_instrument, 1);
    assert_eq!(app.selected_sample, 1);
    let pattern_sample = app.lock().module.instruments[0].samples[1].clone();
    assert_eq!(pattern_sample.name, "P00 mix");
    assert_eq!(app.lock().module.instruments[0].samples.len(), 2);
    let (left, right) = stereo_peaks(&pattern_sample);
    assert!(
        left > 0.1 && right > 0.1,
        "pattern mix should be stereo: {left} {right}"
    );
    let pattern_frames = pattern_sample.frames();
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.instruments[0].samples.len(), 1);

    // SONG render runs both orders and is longer than one pattern.
    app.selected_instrument = 1;
    app.selected_sample = 0;
    assert!(click_spot(&mut app, Action::OpenSampleRender));
    assert!(click_spot(&mut app, Action::SampleRenderScope(2)));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleRender(st)) if st.scope == SampleRenderScope::Song
    ));
    assert!(click_spot(&mut app, Action::SampleRenderConfirm));
    assert!(app.dialog.is_none());
    let song_sample = app.lock().module.instruments[2].samples[0].clone();
    assert!(
        song_sample.frames() > pattern_frames + 1000,
        "song {} vs pattern {pattern_frames}",
        song_sample.frames()
    );
    app.handle_keys(&[Key::Z], false, true);

    // Cancelling leaves the module untouched.
    assert!(click_spot(&mut app, Action::OpenSampleRender));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(app
        .status
        .as_ref()
        .is_some_and(|(msg, _)| msg.contains("cancelled")));

    // A silent/empty pattern reports an error in the dialog and stays open.
    let mut empty = make_app(Module::new(4));
    empty.screen = Screen::Sample;
    empty.open_sample_render();
    empty.handle_keys(&[Key::Enter], false, false);
    match empty.dialog.as_ref() {
        Some(Dialog::SampleRender(st)) => {
            assert!(
                st.message.contains("Nothing audible"),
                "unexpected message: {}",
                st.message
            );
        }
        other => panic!("expected render error dialog to stay open, got {other:?}"),
    }
}
