//! Help, tutorial, themes, global rendering and visual regressions.

use super::*;

#[test]
fn tutorial_tour_navigation_targets_and_step_memory() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;

    // Ctrl+T opens the guided tour.
    app.handle_keys(&[Key::T], false, true);
    assert_eq!(app.screen, Screen::Tutorial);
    assert_eq!(app.tutorial_step, 0);
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
    assert!(frame.px.iter().any(|&p| p != 0));
    assert!(spots.iter().any(|h| h.action == Action::TutorialPrev));
    assert!(spots.iter().any(|h| h.action == Action::TutorialNext));
    assert!(spots.iter().any(|h| h.action == Action::TutorialOpenTarget));
    assert!(spots.iter().any(|h| h.action == Action::TutorialExit));

    // Every lesson renders and exposes its target button only when linked.
    for i in 0..tutorial::step_count() {
        app.tutorial_step = i;
        let (f, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        assert!(f.px.iter().any(|&p| p != 0), "lesson {i} rendered black");
        assert!(spots.iter().any(|h| h.action == Action::TutorialExit));
        assert_eq!(
            spots.iter().any(|h| h.action == Action::TutorialOpenTarget),
            tutorial::STEPS[i].target.is_some(),
            "target button mismatch on lesson {i}"
        );
    }

    // Keyboard and button navigation.
    app.tutorial_step = 0;
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(app.tutorial_step, 0);
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(app.tutorial_step, 1);
    assert!(click_spot(&mut app, Action::TutorialNext));
    assert_eq!(app.tutorial_step, 2);

    // Opening the linked editor keeps the lesson index for Ctrl+T.
    let target = tutorial::STEPS[2].target.unwrap();
    assert!(click_spot(&mut app, Action::TutorialOpenTarget));
    assert_eq!(app.screen, target);
    assert_eq!(app.tutorial_step, 2);
    app.handle_keys(&[Key::T], false, true);
    assert_eq!(app.screen, Screen::Tutorial);
    assert_eq!(app.tutorial_step, 2);

    // End jumps to the final lesson; Enter/Finish completes back to Pattern.
    let last = tutorial::step_count() - 1;
    app.handle_keys(&[Key::End], false, false);
    assert_eq!(app.tutorial_step, last);
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.screen, Screen::Pattern);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Tutorial complete"));

    // Reopen remembers the last lesson; Home goes to start; Esc exits.
    app.handle_keys(&[Key::T], false, true);
    assert_eq!(app.tutorial_step, last);
    app.handle_keys(&[Key::Home], false, false);
    assert_eq!(app.tutorial_step, 0);
    app.handle_keys(&[Key::Escape], false, false);
    assert_eq!(app.screen, Screen::Pattern);
    // Exit button works too.
    app.handle_keys(&[Key::T], false, true);
    assert!(click_spot(&mut app, Action::TutorialExit));
    assert_eq!(app.screen, Screen::Pattern);
}

#[test]
fn all_screens_and_dialogs_render_without_panicking() {
    let mut app = make_app(build_demo_song());
    for scr in [
        Screen::Pattern,
        Screen::Instrument,
        Screen::Sample,
        Screen::Orders,
        Screen::Arranger,
        Screen::Grid,
        Screen::Jam,
        Screen::Help,
    ] {
        app.screen = scr;
        let (frame, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
        assert!(
            frame.px.iter().any(|&p| p != 0),
            "screen {scr:?} rendered completely black"
        );
        assert!(
            !spots.is_empty(),
            "screen {scr:?} should expose clickable hotspots"
        );
    }
    // Dialogs.
    app.dialog = Some(Dialog::Message {
        title: "Test".into(),
        lines: vec!["Hello world".into()],
        error: false,
    });
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.dialog = Some(Dialog::Confirm {
        title: "Confirm".into(),
        message: "Are you sure?".into(),
        action: ConfirmAction::NewModule,
    });
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.dialog = Some(Dialog::Prompt {
        title: "Name".into(),
        value: "abc".into(),
        action: PromptAction::RenameModule,
        max_len: 20,
        help: "help".into(),
    });
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.dialog = None;
    app.open_file_browser(FileMode::OpenModule);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::FileCancel));
    assert!(spots.iter().any(|h| h.action == Action::FileConfirm));
}

#[test]
fn context_help_follows_screen_and_preserves_dialog() {
    let mut app = make_app(build_demo_song());
    // Every main screen maps F1 to its own contextual topic and stays put.
    let screens = [
        (Screen::Pattern, HelpTarget::Pattern),
        (Screen::Instrument, HelpTarget::Instrument),
        (Screen::Sample, HelpTarget::Sample),
        (Screen::Orders, HelpTarget::Orders),
        (Screen::Arranger, HelpTarget::Arranger),
        (Screen::Jam, HelpTarget::Jam),
        (Screen::Grid, HelpTarget::Grid),
        (Screen::Help, HelpTarget::HelpScreen),
        (Screen::Tutorial, HelpTarget::Tutorial),
        (Screen::Visualizer, HelpTarget::Visualizer),
    ];
    for (scr, target) in screens {
        app.screen = scr;
        app.dialog = None;
        app.context_help = None;
        app.handle_keys(&[Key::F1], false, false);
        assert_eq!(app.screen, scr);
        assert_eq!(app.context_help.as_ref().map(|h| h.target), Some(target));
        let (_, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        app.hotspots = spots;
        assert!(app
            .hotspots
            .iter()
            .any(|h| h.action == Action::ContextHelpClose));
        assert!(app
            .hotspots
            .iter()
            .any(|h| h.action == Action::ContextHelpNext));
        assert!(
            !app.hotspots
                .iter()
                .any(|h| h.action == Action::Tab(Screen::Pattern)),
            "underlying screen hotspots must be replaced by help controls"
        );
        app.handle_keys(&[Key::Escape], false, false);
        assert!(app.context_help.is_none());
    }

    // The top-bar ? F1 button opens contextual help too.
    app.screen = Screen::Pattern;
    app.dialog = None;
    app.context_help = None;
    assert!(click_spot(&mut app, Action::OpenContextHelp));
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::Pattern)
    );
    app.handle_keys(&[Key::Escape], false, false);

    // Arrow keys and the mouse wheel cycle help topics; F1 closes help.
    app.screen = Screen::Pattern;
    app.handle_keys(&[Key::F1], false, false);
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::Instrument)
    );
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::Pattern)
    );
    app.handle_mouse(0, 0, false, false, Some((0.0, -1.0)));
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::Instrument)
    );
    app.handle_mouse(0, 0, false, false, Some((0.0, 1.0)));
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::Pattern)
    );

    // Manual opens inside the F1 overlay without changing the active editor
    // screen; BACK/Esc returns to contextual help.
    app.execute_action(Action::ContextHelpFull);
    assert!(app.context_help.as_ref().is_some_and(|h| h.full_manual));
    assert_eq!(app.screen, Screen::Pattern);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::ContextHelpBack));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.context_help.as_ref().is_some_and(|h| !h.full_manual));
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::Pattern)
    );
    app.execute_action(Action::ContextHelpTour);
    assert!(app.context_help.is_none());
    assert_eq!(app.screen, Screen::Tutorial);

    // MIDI and Launchkey input are ignored while help is open.
    app.screen = Screen::Pattern;
    app.context_help = None;
    app.handle_keys(&[Key::F1], false, false);
    let before = app.lock().module.patterns[0].get(0, 0, 4);
    app.handle_midi_input_event(MidiInputEvent {
        event: MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        },
        port: MidiPortKind::LaunchkeyMain,
    });
    assert_eq!(app.lock().module.patterns[0].get(0, 0, 4), before);
    app.handle_keys(&[Key::Escape], false, false);

    // Help opened over a dialog preserves the dialog; its `?` button also
    // opens the dialog-specific topic.
    app.screen = Screen::Instrument;
    app.open_sound_lab();
    assert!(matches!(app.dialog, Some(Dialog::SoundLab(_))));
    assert!(click_spot(&mut app, Action::OpenContextHelp));
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::SoundLab)
    );
    assert!(matches!(app.dialog, Some(Dialog::SoundLab(_))));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::ContextHelpClose));
    assert!(
        !app.hotspots
            .iter()
            .any(|h| h.action == Action::ContextHelpFull),
        "manual/tour are hidden while a dialog is underneath"
    );
    assert!(
        !app.hotspots.iter().any(|h| h.action == Action::SoundLabAdd),
        "underlying dialog controls must not stay clickable"
    );
    app.handle_keys(&[Key::F1], false, false);
    assert!(app.context_help.is_none());
    assert!(matches!(app.dialog, Some(Dialog::SoundLab(_))));
}

#[test]
fn context_help_tracks_clicked_tabs_and_drills_into_details() {
    let mut app = make_app(build_demo_song());
    let tabs = [
        Screen::Pattern,
        Screen::Instrument,
        Screen::Grid,
        Screen::Orders,
        Screen::Arranger,
        Screen::Jam,
        Screen::Visualizer,
    ];
    for scr in tabs {
        app.screen = Screen::Pattern;
        app.dialog = None;
        app.context_help = None;
        assert!(click_spot(&mut app, Action::Tab(scr)), "tab {scr:?}");
        assert_eq!(app.screen, scr);
        app.handle_keys(&[Key::F1], false, false);
        assert_eq!(
            app.context_help.as_ref().map(|h| h.target),
            Some(HelpTarget::for_screen(scr)),
            "F1 must follow clicked tab {scr:?}"
        );
        assert_eq!(
            app.context_help.as_ref().map(|h| h.origin_topic),
            Some(HelpTarget::for_screen(scr))
        );
        let (_, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        assert!(
            spots.iter().any(|h| h.action == Action::ContextHelpItem(0)),
            "clickable map/legend details missing for {scr:?}"
        );
        assert!(click_spot(&mut app, Action::ContextHelpItem(0)));
        assert_eq!(
            app.context_help.as_ref().and_then(|h| h.detail_item),
            Some(0)
        );
        let (_, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        assert!(
            spots.iter().any(|h| h.action == Action::ContextHelpBack),
            "detail page missing BACK for {scr:?}"
        );
        assert!(spots.iter().any(|h| h.action == Action::ContextHelpItem(1)));
        assert!(click_spot(&mut app, Action::ContextHelpBack));
        assert_eq!(app.context_help.as_ref().and_then(|h| h.detail_item), None);
        app.handle_keys(&[Key::Escape], false, false);
        assert!(app.context_help.is_none());
    }

    // Number keys open legend details; arrows/wheel walk related entries;
    // Escape backs out to the overview, then closes the overlay.
    app.screen = Screen::Arranger;
    app.dialog = None;
    app.context_help = None;
    app.handle_keys(&[Key::F1], false, false);
    app.handle_keys(&[Key::Key2], false, false);
    assert_eq!(
        app.context_help.as_ref().and_then(|h| h.detail_item),
        Some(1)
    );
    let arr_body = context_help::details(HelpTarget::Arranger)[1].body;
    assert!(arr_body.contains("TO PAT"));
    assert!(arr_body.contains("new unique pattern"));
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(
        app.context_help.as_ref().and_then(|h| h.detail_item),
        Some(2)
    );
    app.handle_mouse(0, 0, false, false, Some((0.0, -1.0)));
    assert_eq!(
        app.context_help.as_ref().and_then(|h| h.detail_item),
        Some(3)
    );
    app.handle_keys(&[Key::Escape], false, false);
    assert_eq!(app.context_help.as_ref().and_then(|h| h.detail_item), None);
    assert!(app.context_help.is_some());
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.context_help.is_none());
    app.handle_keys(&[Key::F1], false, false);
    app.handle_keys(&[Key::Key2], false, false);
    app.handle_keys(&[Key::F1], false, false);
    assert!(app.context_help.is_none());

    // A dialog remembers the underlying tab and offers TAB HELP without
    // closing the dialog.
    app.screen = Screen::Arranger;
    app.dialog = None;
    app.context_help = None;
    app.open_rename_module();
    app.handle_keys(&[Key::F1], false, false);
    let state = app.context_help.as_ref().expect("dialog help open");
    assert_eq!(state.target, HelpTarget::Prompt);
    assert_eq!(state.origin_topic, HelpTarget::Arranger);
    assert!(click_spot(&mut app, Action::ContextHelpOrigin));
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::Arranger)
    );
    assert!(matches!(app.dialog, Some(Dialog::Prompt { .. })));
    assert!(click_spot(&mut app, Action::ContextHelpClose));
    assert!(matches!(app.dialog, Some(Dialog::Prompt { .. })));
}

#[test]
fn every_context_help_topic_renders_and_dialogs_expose_help_button() {
    let mut app = make_app(build_demo_song());
    for &target in HelpTarget::ALL {
        app.context_help = Some(ContextHelpState::new(target));
        let (frame, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
        assert!(frame.px.iter().any(|&p| p != 0));
        assert!(
            spots.iter().any(|h| h.action == Action::ContextHelpClose),
            "help overlay controls missing for {target:?}"
        );
        assert!(spots.iter().any(|h| h.action == Action::ContextHelpNext));
        assert!(
            spots.iter().any(|h| h.action == Action::ContextHelpItem(0)),
            "clickable details missing for {target:?}"
        );
        let item_count = context_help::topic(target).items.len();
        for idx in 0..item_count {
            let mut st = ContextHelpState::new(target);
            assert!(st.open_item(idx));
            app.context_help = Some(st);
            let (frame, spots) = {
                let eng = app.lock();
                render::render(&app, &eng)
            };
            assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
            assert!(
                spots.iter().any(|h| h.action == Action::ContextHelpBack),
                "detail page missing BACK for {target:?} item {idx}"
            );
            assert!(
                spots.iter().any(|h| h.action == Action::ContextHelpClose),
                "detail page missing CLOSE for {target:?} item {idx}"
            );
            assert!(
                spots
                    .iter()
                    .any(|h| h.action == Action::ContextHelpItem(idx)),
                "detail page missing current related entry for {target:?} item {idx}"
            );
        }
    }
    app.context_help = None;

    // Each dialog type has a working `?` button mapped to its own topic.
    let check = |app: &mut App, target: HelpTarget| {
        let (_, spots) = {
            let eng = app.lock();
            render::render(app, &eng)
        };
        assert!(
            spots.iter().any(|h| h.action == Action::OpenContextHelp),
            "missing ? button for {target:?}"
        );
        assert!(click_spot(app, Action::OpenContextHelp));
        assert_eq!(
            app.context_help.as_ref().map(|h| h.target),
            Some(target),
            "wrong help topic for {target:?}"
        );
        app.context_help = None;
        app.dialog = None;
    };

    app.dialog = Some(Dialog::Message {
        title: "Info".into(),
        lines: vec!["Hello".into()],
        error: false,
    });
    check(&mut app, HelpTarget::Message);

    app.dialog = Some(Dialog::Confirm {
        title: "Confirm".into(),
        message: "Are you sure?".into(),
        action: ConfirmAction::NewModule,
    });
    check(&mut app, HelpTarget::Confirm);

    app.screen = Screen::Instrument;
    app.open_rename_module();
    check(&mut app, HelpTarget::Prompt);

    app.screen = Screen::Pattern;
    app.open_fx_assist();
    check(&mut app, HelpTarget::FxAssist);

    app.screen = Screen::Pattern;
    app.open_pattern_tools();
    check(&mut app, HelpTarget::PatternTools);

    app.screen = Screen::Instrument;
    app.open_sound_lab();
    check(&mut app, HelpTarget::SoundLab);

    app.screen = Screen::Arranger;
    app.open_lane_picker();
    check(&mut app, HelpTarget::LanePicker);

    app.open_song_info();
    check(&mut app, HelpTarget::SongInfo);

    app.open_audio_monitor();
    check(&mut app, HelpTarget::AudioMonitor);

    app.open_audio_devices();
    check(&mut app, HelpTarget::AudioDevices);

    app.dialog = Some(Dialog::AudioRecord(AudioRecordState {
        devices: Vec::new(),
        device_row: 0,
        scroll: 0,
        target_new: true,
        slice_after: true,
        recording: false,
        message: String::new(),
    }));
    check(&mut app, HelpTarget::AudioRecord);

    app.dialog = Some(Dialog::SampleRender(SampleRenderState {
        scope: SampleRenderScope::Pattern,
        channel: 0,
        target_new: true,
        normalize: false,
        message: String::new(),
    }));
    check(&mut app, HelpTarget::SampleRender);

    for (mode, target) in [
        (FileMode::OpenModule, HelpTarget::FileOpen),
        (FileMode::SaveModule, HelpTarget::FileSave),
        (FileMode::SaveProject, HelpTarget::FileSaveProject),
        (FileMode::ExportWav, HelpTarget::FileExportWav),
        (FileMode::ExportMod, HelpTarget::FileExportMod),
        (FileMode::ImportSample, HelpTarget::FileImport),
    ] {
        app.open_file_browser(mode);
        check(&mut app, target);
    }

    app.dialog = Some(Dialog::WavExport);
    check(&mut app, HelpTarget::WavExport);
}

#[test]
fn visual_regression_golden_pixel_hashes() {
    let mut app = make_app(build_demo_song());
    let mut actual: Vec<(&str, u64)> = Vec::new();
    for (name, scr) in [
        ("pattern", Screen::Pattern),
        ("instrument", Screen::Instrument),
        ("sample", Screen::Sample),
        ("orders", Screen::Orders),
        ("arranger", Screen::Arranger),
        ("jam", Screen::Jam),
        ("help", Screen::Help),
        ("tutorial", Screen::Tutorial),
        ("visualizer", Screen::Visualizer),
    ] {
        app.screen = scr;
        app.dialog = None;
        app.context_help = None;
        actual.push((name, stable_frame_hash(&mut app)));
    }

    app.screen = Screen::Pattern;
    app.dialog = Some(Dialog::SongInfo);
    actual.push(("dialog_song_info", stable_frame_hash(&mut app)));

    app.import_notes = vec![
        "Adlib instrument kept as a named placeholder".to_string(),
        "pattern break to a row beyond 63 became a break to row 0".to_string(),
    ];
    app.execute_action(Action::SongInfoNotes);
    actual.push(("dialog_import_notes", stable_frame_hash(&mut app)));

    app.screen = Screen::Sample;
    app.dialog = Some(Dialog::AudioRecord(AudioRecordState {
        devices: vec![
            loomtrak::recorder::InputDevice {
                name: "Studio Mic".into(),
                is_default: false,
            },
            loomtrak::recorder::InputDevice {
                name: "Line In".into(),
                is_default: false,
            },
        ],
        device_row: 1,
        scroll: 0,
        target_new: true,
        slice_after: true,
        recording: false,
        message: "Studio Mic @ 48000 Hz  stereo ready to record".into(),
    }));
    actual.push(("dialog_record", stable_frame_hash(&mut app)));
    app.dialog = Some(Dialog::SampleRender(SampleRenderState {
        scope: SampleRenderScope::Channel,
        channel: 1,
        target_new: true,
        normalize: true,
        message: String::new(),
    }));
    actual.push(("dialog_render", stable_frame_hash(&mut app)));

    app.screen = Screen::Pattern;
    app.dialog = None;
    app.import_notes.clear();
    app.open_context_help();
    actual.push(("context_help_pattern", stable_frame_hash(&mut app)));

    let expected: &[(&str, u64)] = &[
        ("pattern", 0xd16111f8489a1d61),
        ("instrument", 0x9b64b7e0ece0c431),
        ("sample", 0x8cf703a04251d338),
        ("orders", 0x68631465a9060320),
        ("arranger", 0x1a4547e5dfb192e0),
        ("jam", 0x62a9d56ce65516dd),
        ("help", 0xba308c2be4ebe0ce),
        ("tutorial", 0x5ac559bb2f2bd757),
        ("visualizer", 0x0882ba1191b11238),
        ("dialog_song_info", 0x4f741a19e8ed242a),
        ("dialog_import_notes", 0xcedf8e2e1b3765c6),
        ("dialog_record", 0x80f8af317316c4b8),
        ("dialog_render", 0x629e0c98ec846d47),
        ("context_help_pattern", 0x8e652dab202ffdcc),
    ];
    assert_eq!(actual.len(), expected.len());
    let mut wrong = Vec::new();
    for ((name, got), (_, want)) in actual.iter().zip(expected.iter()) {
        if got != want {
            wrong.push(format!("        (\"{name}\", 0x{got:016x}),"));
        }
    }
    assert!(
        wrong.is_empty(),
        "visual golden pixel hashes changed (verify the UI diff, then update):\n{}",
        wrong.join("\n")
    );
}

#[test]
fn theme_presets_parse_cycle_and_map() {
    let all = Theme::all();
    assert_eq!(all.len(), 9);
    assert_eq!(all[0], Theme::ClassicVga);
    for (i, t) in all.iter().copied().enumerate() {
        assert_eq!(t.index(), i);
        assert_eq!(Theme::parse(t.slug()), Some(t));
        assert_eq!(t.next(), all[(i + 1) % all.len()]);
        assert_eq!(t.prev(), all[(i + all.len() - 1) % all.len()]);
        assert!(!t.name().is_empty());
        assert_eq!(t.is_default(), t == Theme::ClassicVga);
        if t != Theme::ClassicVga {
            let mapped = t.map_color(0x55AAAA);
            assert_ne!(mapped, 0x55AAAA, "{} should remap colours", t.slug());
            assert_eq!(mapped, t.map_color(0x55AAAA), "mapping must be stable");
            assert_ne!(mapped, 0, "{} mapped a colour to black", t.slug());
            assert_ne!(t.map_color(0x000044), 0x000044);
        }
    }
    for (alias, want) in [
        ("VGA", Theme::ClassicVga),
        ("classic", Theme::ClassicVga),
        ("green", Theme::GreenPhosphor),
        ("Amber Phosphor", Theme::AmberPhosphor),
        ("Cobalt", Theme::Cobalt),
        ("Royal Blue", Theme::RoyalBlue),
        ("Graphite Orange", Theme::GraphiteOrange),
        ("Steel Teal", Theme::SteelTeal),
        ("Lagoon", Theme::Lagoon),
    ] {
        assert_eq!(Theme::parse(alias), Some(want), "alias {alias}");
    }
    assert_eq!(Theme::parse("not-a-theme"), None);
    assert_eq!(Theme::ClassicVga.map_color(0x123456), 0x123456);
}

#[test]
fn theme_cycle_hotkey_manual_button_and_render() {
    let dir = temp_dir("theme_cfg");
    let cfg = dir.join("nested").join("theme");
    assert_eq!(theme::load_from_path(&cfg), None);
    let mut app = make_app(build_demo_song());
    app.theme_config_path = Some(cfg.clone());
    let plain = make_app(build_demo_song());
    assert_eq!(app.theme, Theme::ClassicVga);
    let (classic_frame, _) = {
        let eng = plain.lock();
        render::render(&plain, &eng)
    };

    app.execute_action(Action::ThemeCycle);
    assert_eq!(app.theme, Theme::GreenPhosphor);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Green Phosphor"));

    // Ctrl+Shift+T advances themes; plain Ctrl+T still opens the tutorial.
    app.handle_keys(&[Key::T], true, true);
    assert_eq!(app.theme, Theme::AmberPhosphor);
    app.handle_keys(&[Key::T], false, true);
    assert_eq!(app.theme, Theme::AmberPhosphor);
    assert_eq!(app.screen, Screen::Tutorial);

    // The top bar THEME button opens a dropdown instead of cycling blindly.
    app.screen = Screen::Pattern;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(app.hotspots.iter().any(|h| h.action == Action::ThemeMenu));
    assert!(click_spot(&mut app, Action::ThemeMenu));
    assert!(app.theme_menu_open);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for idx in 0..Theme::all().len() {
        assert!(
            spots.iter().any(|h| h.action == Action::ThemeSelect(idx)),
            "theme dropdown row {idx} missing"
        );
    }
    // Hovering tracks the highlighted row; clicking Cobalt selects and closes.
    let row = spots
        .iter()
        .find(|h| h.action == Action::ThemeSelect(3))
        .cloned()
        .expect("Cobalt row");
    app.handle_mouse(row.x + row.w / 2, row.y + row.h / 2, false, false, None);
    assert_eq!(app.theme_menu_hover, Some(3));
    assert!(click_spot(&mut app, Action::ThemeSelect(3)));
    assert_eq!(app.theme, Theme::Cobalt);
    assert!(!app.theme_menu_open);
    assert_eq!(
        theme::load_from_path(&cfg),
        Some(Theme::Cobalt),
        "interactive theme change should persist for the next launch"
    );

    // Up/Down + Enter choose a theme; Esc or clicking outside closes.
    assert!(click_spot(&mut app, Action::ThemeMenu));
    let start = app.theme.index();
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.theme_menu_hover, Some((start + 1) % Theme::all().len()));
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.theme, Theme::RoyalBlue);
    assert!(!app.theme_menu_open);
    assert!(click_spot(&mut app, Action::ThemeMenu));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(!app.theme_menu_open);
    let before = app.theme;
    assert!(click_spot(&mut app, Action::ThemeMenu));
    app.handle_mouse(100, 300, true, false, None);
    assert!(!app.theme_menu_open);
    assert_eq!(app.theme, before);

    // Config files tolerate surrounding whitespace and reject unknown slugs.
    std::fs::write(&cfg, "  lagoon\n").unwrap();
    assert_eq!(theme::load_from_path(&cfg), Some(Theme::Lagoon));
    std::fs::write(&cfg, "not-a-theme").unwrap();
    assert_eq!(theme::load_from_path(&cfg), None);
    assert!(theme::save_to_path(&cfg, Theme::SteelTeal).is_ok());
    assert_eq!(theme::load_from_path(&cfg), Some(Theme::SteelTeal));

    // Every preset renders deterministically and produces a distinct palette;
    // Classic VGA stays pixel-identical to the unthemed renderer.
    app.screen = Screen::Pattern;
    app.dialog = None;
    app.context_help = None;
    app.status = None;
    let mut seen = std::collections::HashSet::new();
    for t in Theme::all().iter().copied() {
        app.theme = t;
        let (a, _) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        let (b, _) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        assert_eq!(a.px, b.px, "theme {} render not deterministic", t.slug());
        assert!(a.px.iter().any(|&p| p != 0));
        assert!(
            seen.insert(fnv1a_frame(&a.px)),
            "theme {} is indistinguishable from another preset",
            t.slug()
        );
        if t == Theme::ClassicVga {
            assert_eq!(a.px, classic_frame.px);
        } else {
            assert_ne!(a.px, classic_frame.px);
        }
    }
}
