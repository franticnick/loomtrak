//! Sound Lab presets, SID patches and mixed-layer editing.

use super::*;

#[test]
fn starter_kit_button_adds_layers_from_picker() {
    // F3 Starter Kit opens a sound picker and adds the chosen kit sound as a
    // layer in the current instrument (not 28 new instruments).
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Instrument;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::OpenStarterLayerPicker));
    assert!(!spots.iter().any(|h| h.action == Action::LoadStarterKit));
    assert!(!spots.iter().any(|h| h.action == Action::OpenSoundLab));
    assert!(click_spot(&mut app, Action::OpenStarterLayerPicker));
    match &app.dialog {
        Some(Dialog::StarterLayerPicker(st)) => assert_eq!(st.selected, 0),
        other => panic!("expected Starter layer picker, got {other:?}"),
    }
    // Clicking a sound selects and previews it; it does NOT add a layer.
    assert!(click_spot(&mut app, Action::StarterLayerSelect(0)));
    assert!(matches!(app.dialog, Some(Dialog::StarterLayerPicker(ref st)) if st.selected == 0));
    assert!(app.lock().module.instruments[0].samples.is_empty());
    assert!(app.lock().raw_preview_active());
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Starter Kit preview: 01 Kick Tight"));
    // The dedicated ADD LAYER button / Enter adds the selected sound.
    assert!(click_spot(&mut app, Action::StarterLayerAdd(0))); // Kick Tight
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.name, "Kick Tight");
        assert_eq!(ins.samples.len(), 1);
        assert_eq!(ins.samples[0].name, "Kick Tight");
        assert!(ins.sample_map.iter().all(|&v| v == 0));
        assert!(ins.samples[0].generator.is_none());
        assert!(eng.module.instruments[1].is_empty());
        assert!(eng.module.instruments[27].is_empty());
        assert!(eng.module.modified);
        assert!(eng.module.patterns[0].cells.iter().all(|c| c.is_empty()));
    }
    assert_eq!(app.selected_instrument, 1);
    assert_eq!(app.selected_sample, 0);
    assert!(app.status_message().unwrap_or("").contains("Kick Tight"));

    // Adding a second Kit sound appends another layer to the same instrument.
    assert!(click_spot(&mut app, Action::OpenStarterLayerPicker));
    app.handle_keys(&[Key::Down], false, false); // select 02 Kick Deep
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.samples.len(), 2);
        assert_eq!(ins.samples[1].name, "Kick Deep");
        assert_eq!(ins.sample_map[0], 0, "existing map kept for layer 1");
        assert!(eng.module.instruments[1].is_empty());
    }
    assert_eq!(app.selected_sample, 1);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("SAMPLE MAP or MAP ALL"));

    // Sample child header also opens the layer picker on a fresh instrument.
    let mut app2 = make_app(Module::new(4));
    app2.screen = Screen::Sample;
    assert!(click_spot(&mut app2, Action::OpenStarterLayerPicker));
    assert!(click_spot(&mut app2, Action::StarterLayerSelect(2))); // preview Snare
    assert!(app2.lock().module.instruments[0].samples.is_empty());
    assert!(matches!(app2.dialog, Some(Dialog::StarterLayerPicker(ref st)) if st.selected == 2));
    assert!(click_spot(&mut app2, Action::StarterLayerAdd(2))); // Snare
    assert_eq!(app2.lock().module.instruments[0].samples[0].name, "Snare");
}

#[test]
fn starter_layer_picker_scrolls_wheels_and_previews() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    assert!(click_spot(&mut app, Action::OpenStarterLayerPicker));
    let (lx, ly, lw, _) = loomtrak::ui::layout::starter_layer_list_rect();
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::StarterLayerPreview));
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::StarterLayerAdd(0)));
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::StarterLayerSelect(0)));
    assert!(!app
        .hotspots
        .iter()
        .any(|h| h.action == Action::StarterLayerSelect(20)));

    // Wheel over the list moves the selection (and auditions it) up/down.
    app.handle_mouse(lx + lw / 2, ly + 30, false, false, Some((0.0, -1.0)));
    assert!(matches!(app.dialog, Some(Dialog::StarterLayerPicker(ref st)) if st.selected == 1));
    assert!(app.lock().raw_preview_active());
    app.handle_mouse(lx + lw / 2, ly + 30, false, false, Some((0.0, 1.0)));
    assert!(matches!(app.dialog, Some(Dialog::StarterLayerPicker(ref st)) if st.selected == 0));

    // End jumps to the last sound and scrolls the 20-row window to show it.
    app.handle_keys(&[Key::End], false, false);
    assert!(matches!(
        app.dialog,
        Some(Dialog::StarterLayerPicker(ref st)) if st.selected == 27 && st.scroll == 8
    ));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::StarterLayerSelect(27)));
    assert!(!app
        .hotspots
        .iter()
        .any(|h| h.action == Action::StarterLayerSelect(0)));
    app.handle_keys(&[Key::Home], false, false);
    assert!(matches!(
        app.dialog,
        Some(Dialog::StarterLayerPicker(ref st)) if st.selected == 0 && st.scroll == 0
    ));

    // The vertical scrollbar is clickable and drag-scrollable.
    let (sx, sy, sw, sh) = loomtrak::ui::layout::starter_layer_scrollbar_rect();
    app.handle_mouse(sx + sw / 2, sy + sh - 2, true, false, None);
    app.handle_mouse(sx + sw / 2, sy + sh - 2, false, false, None);
    assert!(matches!(
        app.dialog,
        Some(Dialog::StarterLayerPicker(ref st)) if st.scroll == 8 && st.selected >= 8
    ));

    // Space replays the preview; Escape closes and stops it.
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().raw_preview_active());
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(!app.lock().raw_preview_active());
    assert_eq!(app.lock().module.instruments[0].samples.len(), 0);
}

#[test]
fn starter_kit_bank_load_keeps_full_28_instrument_confirmation() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;
    let before_pattern = app.lock().module.patterns[0].clone();
    app.request_load_starter_kit();
    match &app.dialog {
        Some(Dialog::Confirm { action, .. }) => {
            assert!(matches!(action, ConfirmAction::LoadStarterKit));
        }
        other => panic!("expected Starter Kit confirmation, got {other:?}"),
    }
    app.confirm_yes();
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        assert_eq!(eng.module.instruments[0].name, "Kick Tight");
        assert_eq!(eng.module.instruments[27].name, "Impact");
        assert_eq!(eng.module.patterns[0], before_pattern);
        assert_eq!(eng.module.name, "Neon Circuit");
        assert!(eng.module.instrument_groups.is_empty());
    }
}

#[test]
fn starter_kit_clears_overlapping_instrument_groups() {
    let mut m = Module::new(4);
    m.instruments[0].name = "Old".into();
    m.instrument_groups = vec![
        InstrumentGroup {
            name: "INSIDE".into(),
            start: 0,
            count: 4,
            collapsed: false,
        },
        InstrumentGroup {
            name: "SPAN".into(),
            start: 10,
            count: 25,
            collapsed: true,
        },
        InstrumentGroup {
            name: "KEEP".into(),
            start: 40,
            count: 2,
            collapsed: false,
        },
    ];
    let mut app = make_app(m);
    app.load_starter_kit();
    let groups = app.lock().module.instrument_groups.clone();
    assert_eq!(groups.len(), 2);
    assert_eq!(
        (
            groups[0].name.as_str(),
            groups[0].start,
            groups[0].count,
            groups[0].collapsed
        ),
        ("SPAN", 28, 7, true)
    );
    assert_eq!(
        (groups[1].name.as_str(), groups[1].start, groups[1].count),
        ("KEEP", 40, 2)
    );
}

#[test]
fn starter_kit_cli_samplepack_exports_wavs_and_module() {
    let dir = temp_dir("samplepack");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_loomtrak"))
        .arg("samplepack")
        .arg(&dir)
        .status()
        .expect("run loomtrak samplepack");
    assert!(status.success());
    let mut wavs: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .collect();
    wavs.sort();
    let wav_count = wavs
        .iter()
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("wav"))
        .count();
    assert_eq!(wav_count, 28);
    let wav = loomtrak::wav::load_wav_file(&wavs[0]).unwrap();
    assert_eq!(wav.sample_rate, 8363);
    assert_eq!(wav.channels, 1);
    assert_eq!(wav.bits_per_sample, 16);
    assert!(!wav.samples.is_empty());
    let xm_path = dir.join("starter.xm");
    assert!(xm_path.exists());
    let module = loomtrak::load_module(&xm_path).unwrap();
    assert_eq!(module.name, "Starter Kit");
    assert_eq!(module.instruments[0].name, "Kick Tight");
    assert!(module.instruments[0].has_samples());
    assert_eq!(module.instruments.len(), 128);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sound_lab_creates_new_instrument_edits_recipe_and_adds_layer() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Instrument;

    // Sound Lab header button is gone; Ctrl+Shift+D/action still opens NEW
    // INSTRUMENT mode (default preset Sub Sine).
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(!spots.iter().any(|h| h.action == Action::OpenSoundLab));
    app.execute_action(Action::OpenSoundLab);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(
                st.target,
                loomtrak::ui::sound_lab::SoundLabTarget::New {
                    instrument: Some(0)
                }
            );
            assert_eq!(st.preset_index, 0);
            assert_eq!(st.preset_name(), "Sub Sine");
            assert_eq!(st.controls().len(), 5);
        }
        other => panic!("expected Sound Lab, got {other:?}"),
    }

    // Down selects next preset; Tab+Left disables Loop expanding controls.
    app.handle_keys(&[Key::Down], false, false);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => assert_eq!(st.preset_name(), "Saw Bass"),
        _ => panic!("Sound Lab closed unexpectedly"),
    }
    app.handle_keys(&[Key::Tab], false, false);
    app.handle_keys(&[Key::Left], false, false);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert!(!st.params.looped);
            assert_eq!(st.controls().len(), 11);
        }
        _ => panic!("Sound Lab closed unexpectedly"),
    }
    app.handle_keys(&[Key::Right], false, false);
    app.handle_keys(&[Key::Space], false, false);
    {
        let mut buf = vec![0.0f32; 2 * 1024];
        app.lock().render(&mut buf);
        assert!(
            buf.iter().any(|v| v.abs() > 1e-4),
            "Sound Lab preview audible"
        );
    }

    // Enter creates a brand-new instrument in the free slot with a recipe.
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    let first_data = {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.name, "Saw Bass");
        assert_eq!(ins.samples.len(), 1);
        assert_eq!(ins.samples[0].name, "Saw Bass");
        assert!(ins.samples[0].has_valid_loop());
        let recipe = ins.samples[0]
            .generator
            .as_deref()
            .expect("generator recipe stored");
        assert_eq!(recipe.model, loomtrak::synth::SoundModel::Synth);
        assert_eq!(recipe.waveform, 2); // Saw Bass
        assert!(eng.module.modified);
        assert_eq!(app.selected_instrument, 1);
        assert_eq!(app.selected_sample, 0);
        ins.samples[0].data.clone()
    };
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Created 'Saw Bass' in I01"));

    // Reopening on the generated sample edits its recipe in place.
    app.execute_action(Action::OpenSoundLab);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(
                st.target,
                loomtrak::ui::sound_lab::SoundLabTarget::EditSample {
                    instrument: 0,
                    sample: 0
                }
            );
            assert_eq!(st.preset_name(), "Saw Bass");
            assert_eq!(st.model(), loomtrak::synth::SoundModel::Synth);
            assert!(st.params.looped);
            assert_eq!(st.controls().len(), 5);
        }
        other => panic!("expected edit Sound Lab, got {other:?}"),
    }
    // Edit waveform via action; Apply regenerates PCM but preserves sample name.
    app.execute_action(Action::SoundLabStep(
        loomtrak::synth::SoundParam::Waveform.index(),
        1,
    ));
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let smp = &eng.module.instruments[0].samples[0];
        assert_eq!(smp.name, "Saw Bass");
        assert_ne!(smp.data, first_data, "recipe edit should regenerate PCM");
        assert_eq!(
            smp.generator.as_deref().unwrap().waveform,
            3,
            "recipe updated"
        );
    }
    // Undo restores the previous PCM + recipe in one step.
    app.do_undo();
    {
        let eng = app.lock();
        let smp = &eng.module.instruments[0].samples[0];
        assert_eq!(smp.data, first_data);
        assert_eq!(smp.generator.as_deref().unwrap().waveform, 2);
    }
    app.do_redo();

    // Ctrl+Enter adds the edited sound as a second layer in the same instrument.
    app.execute_action(Action::OpenSoundLab);
    assert!(click_spot(&mut app, Action::SoundLabAddLayer));
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.samples.len(), 2);
        assert_eq!(ins.samples[1].name, "Saw Bass");
        assert!(ins.samples[1].generator.is_some());
        assert_eq!(app.selected_instrument, 1);
        assert_eq!(app.selected_sample, 1);
    }

    // SAVE AS NEW creates another instrument from the draft without changing I01.
    app.select_sample(0);
    app.execute_action(Action::OpenSoundLab);
    assert!(click_spot(&mut app, Action::SoundLabSaveAsNew));
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        assert_eq!(eng.module.instruments[0].samples.len(), 2);
        assert_eq!(eng.module.instruments[1].name, "Saw Bass");
        assert_eq!(eng.module.instruments[1].samples.len(), 1);
        assert_eq!(app.selected_instrument, 2);
        assert_eq!(app.selected_sample, 0);
    }

    // INIT + model tab supports creating a Drum instrument from scratch.
    app.select_instrument(3); // slot I03 is still empty
    app.execute_action(Action::OpenSoundLab);
    app.execute_action(Action::SoundLabSelectModel(
        loomtrak::synth::SoundModel::Drum.as_u8() as usize,
    ));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.model(), loomtrak::synth::SoundModel::Drum);
            assert_eq!(st.preset_name(), "Init Drum");
            assert_eq!(st.controls().len(), 10);
        }
        other => panic!("expected Drum INIT draft, got {other:?}"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[2];
        assert_eq!(ins.name, "Init Drum");
        assert_eq!(ins.samples.len(), 1);
        assert_eq!(
            ins.samples[0].generator.as_deref().unwrap().model,
            loomtrak::synth::SoundModel::Drum
        );
    }

    // Escape closes and stops a raw preview.
    app.execute_action(Action::OpenSoundLab);
    app.execute_action(Action::SoundLabSelectPreset(1));
    app.handle_keys(&[Key::Space], false, false);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    // The preview fades out over a few milliseconds (no click) and is then
    // exactly silent.
    let mut buf = vec![0.0f32; 2 * 1024];
    app.lock().render(&mut buf);
    let mut buf = vec![0.0f32; 2 * 256];
    app.lock().render(&mut buf);
    assert!(
        buf.iter().all(|v| v.abs() < 1e-5),
        "closing Sound Lab must stop raw preview"
    );
}

#[test]
fn sound_lab_edits_existing_sid_patch_and_saves_as_new() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Instrument;
    app.execute_action(Action::OpenSoundLab);
    app.execute_action(Action::SoundLabSelectPreset(15)); // SID Bass
    app.handle_keys(&[Key::Enter], false, false); // creates I01 SID
    let initial = {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert!(ins.sid.is_some());
        assert_eq!(ins.name, "SID Bass");
        ins.sid.unwrap()
    };

    // Reopening a SID instrument loads its patch instead of the last preset.
    app.execute_action(Action::OpenSoundLab);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(
                st.target,
                loomtrak::ui::sound_lab::SoundLabTarget::EditSid { instrument: 0 }
            );
            assert_eq!(st.model(), loomtrak::synth::SoundModel::Sid);
            assert_eq!(st.preset_name(), "SID Bass");
            assert_eq!(st.params.sid, initial);
            assert_eq!(st.controls().len(), 17);
        }
        other => panic!("expected SID edit mode, got {other:?}"),
    }
    // Model switch is refused while editing an existing SID instrument.
    app.execute_action(Action::SoundLabSelectModel(
        loomtrak::synth::SoundModel::Synth.as_u8() as usize,
    ));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.model(), loomtrak::synth::SoundModel::Sid);
            assert!(st.message.contains("NEW INSTRUMENT"));
        }
        _ => panic!("Sound Lab closed unexpectedly"),
    }
    // Change pulse width, enable ring/sync and nudge Mod Pitch; Apply updates
    // the patch in place and preserves the name.
    app.execute_action(Action::SoundLabStep(
        loomtrak::synth::SoundParam::SidPulseWidth.index(),
        2,
    ));
    app.execute_action(Action::SoundLabStep(
        loomtrak::synth::SoundParam::SidRingMod.index(),
        1,
    ));
    app.execute_action(Action::SoundLabStep(
        loomtrak::synth::SoundParam::SidSync.index(),
        1,
    ));
    app.execute_action(Action::SoundLabStep(
        loomtrak::synth::SoundParam::SidModPitch.index(),
        1,
    ));
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.name, "SID Bass");
        let updated = ins.sid.unwrap();
        assert_ne!(updated, initial);
        assert_eq!(updated.pulse_width, initial.pulse_width.saturating_add(10));
        assert!(updated.ring_mod && updated.sync);
        assert_eq!(updated.mod_pitch, initial.mod_pitch + 1);
    }
    // Save as new from the edited SID creates I02 and leaves I01 intact.
    app.execute_action(Action::OpenSoundLab);
    assert!(click_spot(&mut app, Action::SoundLabSaveAsNew));
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        assert!(eng.module.instruments[0].sid.is_some());
        assert!(eng.module.instruments[1].sid.is_some());
        assert_eq!(app.selected_instrument, 2);
    }
}

#[test]
fn instrument_layers_mix_synth_drum_fx_sid_and_audio_editors() {
    use loomtrak::synth::SoundModel;
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Instrument;
    app.select_instrument(1);

    // New opens the layer-type chooser with Synth/Drum/FX/SID choices.
    app.execute_action(Action::SampleNew);
    assert!(matches!(app.dialog, Some(Dialog::NewLayerType)));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for idx in 0..4 {
        assert!(spots
            .iter()
            .any(|h| h.action == Action::NewLayerTypeChoose(idx)));
    }

    // Choosing SID opens the SID layer editor (INIT SID); Enter adds a SID
    // layer directly inside the instrument (no standalone SID requirement).
    app.execute_action(Action::NewLayerTypeChoose(3));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.model(), SoundModel::Sid);
            assert_eq!(st.preset_name(), "Init SID");
            assert_eq!(st.controls().len(), 17);
        }
        other => panic!("expected SID layer editor, got {other:?}"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert!(ins.sid.is_none(), "new SID is stored as a regular layer");
        assert_eq!(ins.samples.len(), 1);
        assert_eq!(
            ins.samples[0].generator.as_deref().unwrap().model,
            SoundModel::Sid
        );
        assert!(ins.sample_map.iter().all(|&v| v == 0));
    }
    assert!(app.status_message().unwrap_or("").contains("SID layer"));

    // Double-clicking the SID layer reopens its SID patch editor.
    assert!(click_spot(&mut app, Action::SampleSelect(0)));
    assert!(click_spot(&mut app, Action::SampleSelect(0)));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(
                st.target,
                loomtrak::ui::sound_lab::SoundLabTarget::EditSample {
                    instrument: 0,
                    sample: 0
                }
            );
            assert_eq!(st.model(), SoundModel::Sid);
            assert!(st.locked_model().is_some());
        }
        other => panic!("expected SID layer editor on double-click, got {other:?}"),
    }
    let before_pw = {
        app.lock().module.instruments[0].samples[0]
            .generator
            .as_deref()
            .unwrap()
            .sid
            .pulse_width
    };
    app.execute_action(Action::SoundLabStep(
        loomtrak::synth::SoundParam::SidPulseWidth.index(),
        1,
    ));
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let patch = eng.module.instruments[0].samples[0]
            .generator
            .as_deref()
            .unwrap()
            .sid;
        assert_ne!(patch.pulse_width, before_pw);
        assert!(eng.module.instruments[0].sid.is_none());
    }

    // A second layer of a different type can live in the same instrument.
    app.execute_action(Action::SampleNew);
    app.execute_action(Action::NewLayerTypeChoose(0)); // Synth
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.model(), SoundModel::Synth);
            assert_eq!(st.preset_name(), "Init Synth");
        }
        other => panic!("expected Synth layer editor, got {other:?}"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.samples.len(), 2);
        assert_eq!(
            ins.samples[0].generator.as_deref().unwrap().model,
            SoundModel::Sid
        );
        assert_eq!(
            ins.samples[1].generator.as_deref().unwrap().model,
            SoundModel::Synth
        );
    }

    // Double-click the Synth layer: opens the Synth generator editor.
    assert!(click_spot(&mut app, Action::SampleSelect(1)));
    assert!(click_spot(&mut app, Action::SampleSelect(1)));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.model(), SoundModel::Synth);
            assert_eq!(
                st.target,
                loomtrak::ui::sound_lab::SoundLabTarget::EditSample {
                    instrument: 0,
                    sample: 1
                }
            );
        }
        other => panic!("expected Synth editor, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);

    // Audio layer double-click opens the Sample child editor; Back returns F3.
    let mut audio_app = make_app(Module::new(4));
    {
        let mut eng = audio_app.lock();
        eng.module.instruments[0].samples.push(Sample {
            name: "Audio".into(),
            data: vec![0.1; 64].into(),
            ..Sample::default()
        });
        eng.module.instruments[0].sample_map = [0; 96];
    }
    audio_app.screen = Screen::Instrument;
    audio_app.select_instrument(1);
    assert!(click_spot(&mut audio_app, Action::SampleSelect(0)));
    assert!(click_spot(&mut audio_app, Action::SampleSelect(0)));
    assert_eq!(audio_app.screen, Screen::Sample);
    assert!(audio_app.dialog.is_none());
    assert!(click_spot(&mut audio_app, Action::Tab(Screen::Instrument)));
    assert_eq!(audio_app.screen, Screen::Instrument);
}

#[test]
fn sid_layer_plays_live_in_mixed_instrument_and_legacy_sid_converts() {
    use loomtrak::synth::SoundModel;
    use loomtrak::synth::SoundParams;
    let mut m = Module::new(1);
    m.orders = vec![0];
    m.patterns.push(Pattern::new(4, 1));
    // Layer 0: ordinary audio sample mapped to C-0..B-3; layer 1: SID layer
    // with no PCM data (must play through the live SID engine).
    let mut ins = Instrument::default();
    ins.name = "Mixed".into();
    ins.sample_map = [0; 96];
    for n in 48..96 {
        ins.sample_map[n] = 1;
    }
    ins.samples.push(Sample {
        name: "Audio".into(),
        data: vec![0.2; 64].into(),
        loop_type: LoopType::Forward,
        loop_length: 64,
        ..Sample::default()
    });
    let params = SoundParams::defaults(SoundModel::Sid);
    let sid_sample = loomtrak::synth::generate_sound(&params, "SID Layer");
    ins.samples.push(Sample {
        name: "SID Layer".into(),
        data: Vec::new().into(),
        generator: sid_sample.generator,
        ..Sample::default()
    });
    m.instruments[0] = ins;
    m.patterns[0].set(
        0,
        0,
        1,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    let mut eng = Engine::new(m, 44100);
    let played = eng
        .play_row_preview(0, 0, 0, 1)
        .expect("SID layer with no PCM should still be playable");
    assert_eq!(played.instrument, 1);
    let mut buf = vec![0.0f32; 2 * 4096];
    eng.render(&mut buf);
    let peak = buf.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
    assert!(
        peak > 0.001,
        "live SID layer should produce audio: peak={peak}"
    );

    // A SID layer can coexist with an ordinary sample layer.
    assert_eq!(
        eng.module.instruments[0].samples[1]
            .generator
            .as_deref()
            .map(|p| p.model),
        Some(SoundModel::Sid)
    );

    // Legacy instrument-level SID patch is shown as one virtual layer and
    // adding a Synth layer converts it into a normal SID layer.
    let mut legacy = Module::new(4);
    let mut ins = Instrument::default();
    loomtrak::sid::install_patch_live(&mut ins, SidPatch::default(), "Legacy SID");
    legacy.instruments[0] = ins;
    let mut app = make_app(legacy);
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::SampleSelect(0)));
    assert!(click_spot(&mut app, Action::SampleSelect(0)));
    assert!(click_spot(&mut app, Action::SampleSelect(0)));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(
                st.target,
                loomtrak::ui::sound_lab::SoundLabTarget::EditSid { instrument: 0 }
            );
            assert_eq!(st.model(), SoundModel::Sid);
        }
        other => panic!("expected EditSid on legacy SID layer, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    app.execute_action(Action::SampleNew);
    app.execute_action(Action::NewLayerTypeChoose(0)); // Synth
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert!(ins.sid.is_none(), "legacy SID converted to a layer");
        assert_eq!(ins.samples.len(), 2);
        assert_eq!(
            ins.samples[0].generator.as_deref().unwrap().model,
            SoundModel::Sid
        );
        assert_eq!(
            ins.samples[1].generator.as_deref().unwrap().model,
            SoundModel::Synth
        );
    }
}

#[test]
fn sound_lab_audio_sample_is_readonly_with_new_and_add_sample_paths() {
    let mut app = make_app(Module::new(4));
    {
        let mut eng = app.lock();
        eng.module.instruments[0].samples.push(Sample {
            name: "Imported".into(),
            data: vec![0.25; 128].into(),
            volume: 64,
            finetune: 0,
            panning: 128,
            rel_note: 0,
            loop_start: 0,
            loop_length: 0,
            loop_type: LoopType::None,
            bits: 16,
            generator: None,
        });
        eng.module.instruments[0].sample_map = [0; 96];
    }
    app.screen = Screen::Instrument;
    app.execute_action(Action::OpenSoundLab);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(
                st.target,
                loomtrak::ui::sound_lab::SoundLabTarget::Audio {
                    instrument: 0,
                    sample: 0
                }
            );
            assert!(st.target.is_audio());
            assert_eq!(st.controls().len(), 0);
            assert_eq!(st.preview_sample().data.frames(), 128);
        }
        other => panic!("expected audio sample view, got {other:?}"),
    }
    // Footer offers Sample editor, New instrument and Add generated sample.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::SoundLabOpenSampleEditor));
    assert!(spots.iter().any(|h| h.action == Action::SoundLabResetToNew));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::SoundLabStartAddSample));

    // Piano keys audition the imported sample; releasing stops it. N keeps
    // its NEW INSTRUMENT shortcut in the audio view.
    app.handle_keys(&[Key::Z], false, false);
    assert!(app.preview_active);
    assert_eq!(app.preview_note, Some(1 + app.octave * 12));
    assert!(app.lock().raw_preview_active());
    app.update_preview_hold(&[]);
    assert!(!app.preview_active);
    assert!(!app.lock().raw_preview_active());

    // A starts a draft that appends a generated layer to the same instrument.
    app.handle_keys(&[Key::A], false, false);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(
                st.target,
                loomtrak::ui::sound_lab::SoundLabTarget::NewSample { instrument: 0 }
            );
        }
        other => panic!("expected add-sample draft, got {other:?}"),
    }
    app.execute_action(Action::SoundLabSelectPreset(0)); // Sub Sine
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        assert_eq!(eng.module.instruments[0].samples.len(), 2);
        assert!(eng.module.instruments[0].samples[1].generator.is_some());
    }
    // From audio view, N opens a new-instrument draft in a free slot.
    app.select_sample(0); // select the imported audio layer again
    app.execute_action(Action::OpenSoundLab);
    app.handle_keys(&[Key::N], false, false);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert!(matches!(
                st.target,
                loomtrak::ui::sound_lab::SoundLabTarget::New {
                    instrument: Some(_)
                }
            ));
        }
        other => panic!("expected new instrument draft, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn sound_lab_preset_list_scrolls_and_matches_panel_height() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Instrument;
    app.execute_action(Action::OpenSoundLab);

    // Default Synth bank: only Synth presets are listed, and all 14 fit in
    // the 20-row viewport (no scrolling yet).
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.preset_index, 0);
            assert_eq!(st.scroll, 0);
            assert_eq!(st.model(), loomtrak::synth::SoundModel::Synth);
        }
        other => panic!("expected Sound Lab, got {other:?}"),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(0)));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(28)));
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(6)));
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(15)));

    // Switching to the SID tab swaps in only SID presets (24 rows, 20 visible).
    assert!(click_spot(
        &mut app,
        Action::SoundLabSelectModel(loomtrak::synth::SoundModel::Sid.as_u8() as usize)
    ));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.model(), loomtrak::synth::SoundModel::Sid);
            assert_eq!(st.preset_name(), "Init SID");
            assert_eq!(st.scroll, 0);
        }
        other => panic!("expected Sound Lab, got {other:?}"),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(15)));
    // Last visible SID preset at the bottom of the first viewport (row 19).
    assert!(spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(59)));
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(60)));
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(0)));

    // Mouse wheel scrolls the SID list viewport without changing selection.
    app.handle_mouse(200, 200, false, false, Some((0.0, -1.0)));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.scroll, 1);
            assert_eq!(st.preset_name(), "Init SID");
        }
        other => panic!("expected Sound Lab, got {other:?}"),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(15)));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(16)));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(60)));
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(61)));

    // Wheel up scrolls back; clicking the scrollbar track jumps to the end.
    app.handle_mouse(200, 200, false, false, Some((0.0, 1.0)));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => assert_eq!(st.scroll, 0),
        other => panic!("expected Sound Lab, got {other:?}"),
    }
    let sx = SOUND_LAB_SCROLL_X + SOUND_LAB_SCROLL_W / 2;
    let sy = SOUND_LAB_SCROLL_Y + SOUND_LAB_SCROLL_H - 4;
    app.handle_mouse(sx, sy, true, false, None);
    app.handle_mouse(sx, sy, false, false, None);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => assert_eq!(st.scroll, 4),
        other => panic!("expected Sound Lab, got {other:?}"),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(63)));
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(15)));

    // Clicking the last SID preset selects it; selecting the first preset
    // brings its row back into view.
    assert!(click_spot(&mut app, Action::SoundLabSelectPreset(63)));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.preset_index, 63);
            assert_eq!(st.preset_name(), "SID Chip Drum");
            assert_eq!(st.scroll, 4);
        }
        other => panic!("expected Sound Lab, got {other:?}"),
    }
    app.execute_action(Action::SoundLabSelectPreset(15));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.preset_index, 15);
            assert_eq!(st.preset_name(), "SID Bass");
            assert_eq!(st.scroll, 0);
        }
        other => panic!("expected Sound Lab, got {other:?}"),
    }

    // Closing on the last SID preset reopens on the SID tab scrolled to it.
    app.execute_action(Action::SoundLabSelectPreset(63));
    app.handle_keys(&[Key::Escape], false, false);
    app.execute_action(Action::OpenSoundLab);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.model(), loomtrak::synth::SoundModel::Sid);
            assert_eq!(st.preset_index, 63);
            assert_eq!(st.scroll, 4);
        }
        other => panic!("expected Sound Lab, got {other:?}"),
    }

    // The list frame's bottom border aligns with the right panel's bottom
    // border (both 380 px tall from y+24).
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let pixel = |x: i32, y: i32| frame.px[(y * SCREEN_W as i32 + x) as usize];
    assert_eq!(pixel(110, 443), pixel(500, 443));
    assert_ne!(pixel(110, 443), pixel(500, 444));
}

#[test]
fn sound_lab_click_preset_filters_by_type_and_previews() {
    use loomtrak::synth::SoundModel;
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Instrument;
    app.execute_action(Action::OpenSoundLab);

    // Synth tab lists only Synth presets.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(21)));
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(15)));

    // Pick SID: the browser swaps to SID-only presets.
    assert!(click_spot(
        &mut app,
        Action::SoundLabSelectModel(SoundModel::Sid.as_u8() as usize)
    ));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(15)));
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(63)));
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(21)));
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(6)));

    // Clicking a SID preset selects AND immediately previews it.
    assert!(click_spot(&mut app, Action::SoundLabSelectPreset(15)));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.model(), SoundModel::Sid);
            assert_eq!(st.preset_index, 15);
            assert_eq!(st.preset_name(), "SID Bass");
            assert!(st.custom_name().is_none());
        }
        other => panic!("expected Sound Lab, got {other:?}"),
    }
    {
        let mut eng = app.lock();
        assert!(eng.sid_preview_active(), "SID preset click should preview");
        let mut buf = vec![0.0f32; 2 * 2048];
        eng.render(&mut buf);
        let peak = buf.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
        assert!(peak > 0.002, "SID preset click preview silent: {peak}");
    }

    // Clicking another SID preset switches selection and preview.
    assert!(click_spot(&mut app, Action::SoundLabSelectPreset(59)));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.preset_index, 59);
            assert_eq!(st.preset_name(), "SID Ring Lead");
        }
        other => panic!("expected Sound Lab, got {other:?}"),
    }
    {
        let mut eng = app.lock();
        assert!(eng.sid_preview_active());
        let mut buf = vec![0.0f32; 2 * 2048];
        eng.render(&mut buf);
        let peak = buf.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
        assert!(peak > 0.002, "second SID preset preview silent: {peak}");
    }

    // A Synth preset click also selects and previews (raw sample preview).
    assert!(click_spot(
        &mut app,
        Action::SoundLabSelectModel(SoundModel::Synth.as_u8() as usize)
    ));
    assert!(click_spot(&mut app, Action::SoundLabSelectPreset(21)));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.model(), SoundModel::Synth);
            assert_eq!(st.preset_index, 21);
            assert_eq!(st.preset_name(), "Warm Pad");
        }
        other => panic!("expected Sound Lab, got {other:?}"),
    }
    {
        let mut eng = app.lock();
        let mut buf = vec![0.0f32; 2 * 2048];
        eng.render(&mut buf);
        let peak = buf.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
        assert!(peak > 0.002, "Synth preset click preview silent: {peak}");
    }

    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    let mut buf = vec![0.0f32; 2 * 256];
    app.lock().render(&mut buf);
    assert!(buf.iter().all(|v| v.abs() < 1e-5));
}

#[test]
fn chiptune_sid_sound_lab_live_playback_project_and_exports() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Instrument;

    // Open Sound Lab (Ctrl+Shift+D/action; header button removed), pick a
    // ChipTune/SID preset and verify the model.
    app.execute_action(Action::OpenSoundLab);
    app.execute_action(Action::SoundLabSelectPreset(15)); // SID Bass
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.model(), loomtrak::synth::SoundModel::Sid);
            assert_eq!(st.preset_name(), "SID Bass");
            assert_eq!(st.controls().len(), 17);
            assert!(!st.preview_sample().data.is_empty());
        }
        other => panic!("expected Sound Lab, got {other:?}"),
    }

    // Space auditions the live SID voice (not just a baked raw sample).
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.sid_preview_active());
    }
    {
        let mut buf = vec![0.0f32; 2 * 2048];
        app.lock().render(&mut buf);
        let peak = buf.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
        assert!(
            peak > 0.005,
            "SID Sound Lab preview should be audible: {peak}"
        );
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(!app.lock().sid_preview_active());

    // Install the SID patch into instrument 01: live patch + 16 baked samples.
    app.execute_action(Action::OpenSoundLab);
    app.execute_action(Action::SoundLabSelectPreset(15));
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    let expected_patch = loomtrak::synth::preset_params(15).sid;
    let mut module = {
        let eng = app.lock();
        let ins = &eng.module.instruments[0];
        assert_eq!(ins.sid, Some(expected_patch));
        assert_eq!(ins.samples.len(), 16);
        assert_eq!(ins.sample_map[0], 0);
        assert_eq!(ins.sample_map[95], 15);
        assert!(ins.samples.iter().all(|s| !s.data.is_empty()));
        assert!(ins.samples.iter().all(|s| s.loop_type == LoopType::None));
        eng.module.clone()
    };
    module.patterns[0].set(
        0,
        0,
        module.channels,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    assert!(app.status_message().unwrap_or("").contains("CHIPTUNE/SID"));

    // Live keyjazz preview on the SID instrument uses the SID engine.
    {
        let mut eng = app.lock();
        eng.preview_note_on(1, 49);
        let mut buf = vec![0.0f32; 2 * 2048];
        eng.render(&mut buf);
        let peak = buf.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
        assert!(
            peak > 0.005,
            "SID instrument key preview should sound: {peak}"
        );
        eng.stop_preview();
        assert!(!eng.sid_preview_active());
    }

    // Saving to .loomtrak keeps the live patch + baked samples.
    let dir = temp_dir("sid_project");
    let proj_path = dir.join("sid.loomtrak");
    loomtrak::project::write_project(&proj_path, &module).unwrap();
    let loaded = loomtrak::load_module(&proj_path).unwrap();
    assert_eq!(loaded.instruments[0].sid, Some(expected_patch));
    assert_eq!(loaded.instruments[0].samples.len(), 16);
    assert!(loaded.instruments[0]
        .samples
        .iter()
        .all(|s| !s.data.is_empty()));

    // XM export carries the baked 16-zone multisamples (no SID chunk needed).
    let xm_path = dir.join("sid.xm");
    loomtrak::save_module(&xm_path, &module).unwrap();
    let xm_loaded = loomtrak::load_module(&xm_path).unwrap();
    assert!(xm_loaded.instruments[0].sid.is_none());
    assert_eq!(xm_loaded.instruments[0].samples.len(), 16);
    assert!(xm_loaded.instruments[0]
        .samples
        .iter()
        .all(|s| !s.data.is_empty()));

    // MOD export bakes a single C-4 sample and reports the approximation.
    let (mod_bytes, report) = loomtrak::modfile::write_mod(&module).unwrap();
    assert!(report
        .warnings
        .iter()
        .any(|w| w.contains("SID instruments were baked")));
    let mod_loaded = loomtrak::modfile::parse_mod(&mod_bytes).unwrap();
    assert_eq!(mod_loaded.instruments[0].samples.len(), 1);
    assert!(!mod_loaded.instruments[0].samples[0].data.is_empty());

    // Live playback through a pattern applies the patch and SID automation
    // effects (Yxx pulse width / Zxx cutoff) and produces audio.
    let mut play_mod = loaded;
    play_mod.patterns[0].set(
        0,
        0,
        play_mod.channels,
        Cell {
            note: 49,
            instrument: 1,
            effect: FX_SID_PW,
            param: 25,
            ..Cell::default()
        },
    );
    play_mod.patterns[0].set(
        2,
        0,
        play_mod.channels,
        Cell {
            effect: FX_SID_CUTOFF,
            param: 200,
            ..Cell::default()
        },
    );
    play_mod.patterns[0].set(
        4,
        0,
        play_mod.channels,
        Cell {
            note: NOTE_OFF,
            ..Cell::default()
        },
    );
    let mut eng = Engine::new(play_mod, 44100);
    eng.play_pattern(0, 0);
    let mut buf = vec![0.0f32; 2 * 4096];
    eng.render(&mut buf);
    let peak = buf.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
    assert!(
        peak > 0.005,
        "SID pattern playback should be audible: {peak}"
    );
    // Render past the release tail; the channel should finish and go silent.
    let mut tail = vec![0.0f32; 2 * 44100 * 2];
    eng.render(&mut tail);
    assert!(
        !eng.channel_is_active(0),
        "SID voice should release and stop"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sound_lab_previews_from_midi_keyboard_and_launchkey() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Instrument;
    app.execute_action(Action::OpenSoundLab);
    assert!(matches!(app.dialog, Some(Dialog::SoundLab(_))));

    // Generic MIDI keyboard note-on previews the generated sample; note-off stops it.
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    {
        let mut buf = vec![0.0f32; 2 * 1024];
        app.lock().render(&mut buf);
        assert!(
            buf.iter().any(|v| v.abs() > 1e-4),
            "MIDI note-on should preview the Sound Lab sound"
        );
    }
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 60,
    });
    {
        let mut buf = vec![0.0f32; 2 * 512];
        app.lock().render(&mut buf);
        assert!(
            buf.iter().all(|v| v.abs() < 1e-5),
            "MIDI note-off should stop the Sound Lab preview"
        );
    }

    // Held-note fallback: releasing the newer key returns to the still-held one.
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 64,
        velocity: 100,
    });
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 64,
    });
    {
        let mut buf = vec![0.0f32; 2 * 512];
        app.lock().render(&mut buf);
        assert!(
            buf.iter().any(|v| v.abs() > 1e-4),
            "earlier held MIDI note should keep sounding"
        );
    }
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 60,
    });

    // Launchkey performing port notes preview the Sound Lab sound too.
    app.handle_midi_input_event(MidiInputEvent {
        event: MidiEvent::NoteOn {
            channel: 0,
            note: 62,
            velocity: 110,
        },
        port: MidiPortKind::LaunchkeyMain,
    });
    {
        let mut buf = vec![0.0f32; 2 * 512];
        app.lock().render(&mut buf);
        assert!(buf.iter().any(|v| v.abs() > 1e-4));
    }
    app.handle_midi_input_event(MidiInputEvent {
        event: MidiEvent::NoteOff {
            channel: 0,
            note: 62,
        },
        port: MidiPortKind::LaunchkeyMain,
    });
    {
        let mut buf = vec![0.0f32; 2 * 512];
        app.lock().render(&mut buf);
        assert!(buf.iter().all(|v| v.abs() < 1e-5));
    }

    // MIDI works even while a dry pattern cell is empty and the dialog stays open.
    assert!(matches!(app.dialog, Some(Dialog::SoundLab(_))));
    assert_eq!(app.lock().module.patterns[0].get(0, 0, 4).note, 0);
}

#[test]
fn loom3_sound_lab_exposes_extended_knobs_and_edits_patch() {
    use loomtrak::synth::{SoundModel, SoundParam};
    let mut app = make_app(Module::new(4));
    app.create_grid_loom3_acid();
    app.select_instrument(1);
    app.screen = Screen::Instrument;
    app.execute_action(Action::OpenSoundLab);
    let before_pcm = app.lock().module.instruments[0].samples[0].data.clone();
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.model(), SoundModel::Acid);
            assert_eq!(st.controls().len(), 17);
            assert_eq!(st.preset_name(), "Loom3 Classic");
        }
        other => panic!("expected LOOM3 Sound Lab, got {other:?}"),
    }
    // The 15-knob deck fits the dialog panel and includes every new control.
    let layout = loomtrak::ui::sound_lab::sound_lab_knob_layout(SoundModel::Acid, false);
    assert_eq!(layout.len(), 15);
    for param in [
        SoundParam::AcidPreDrive,
        SoundParam::AcidFilterAttack,
        SoundParam::AcidAmpDecay,
        SoundParam::AcidAmpRelease,
        SoundParam::AcidSlideTime,
        SoundParam::AcidKeyTrack,
        SoundParam::AcidPulseWidth,
        SoundParam::AcidSubLevel,
        SoundParam::AcidAccentDecay,
    ] {
        assert!(
            layout.iter().any(|slot| {
                app.dialog.as_ref().is_some_and(|d| match d {
                    Dialog::SoundLab(st) => st.controls()[slot.ctrl_idx].param == param,
                    _ => false,
                })
            }),
            "LOOM3 knob layout missing {param:?}"
        );
    }
    app.execute_action(Action::SoundLabStep(SoundParam::AcidSubLevel.index(), 25));
    app.execute_action(Action::SoundLabStep(SoundParam::AcidKeyTrack.index(), 20));
    app.execute_action(Action::SoundLabStep(SoundParam::AcidPreDrive.index(), 18));
    app.execute_action(Action::SoundLabStep(
        SoundParam::AcidFilterAttack.index(),
        15,
    ));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.params.get_param(SoundParam::AcidSubLevel), 50);
            assert_eq!(st.params.get_param(SoundParam::AcidKeyTrack), 40);
            assert_eq!(st.params.get_param(SoundParam::AcidPreDrive), 36);
            assert_eq!(st.params.get_param(SoundParam::AcidFilterAttack), 55);
        }
        _ => panic!("Sound Lab closed unexpectedly"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    let eng = app.lock();
    let smp = &eng.module.instruments[0].samples[0];
    let acid = smp.generator.as_deref().unwrap().acid;
    assert_eq!(acid.sub_level, 50);
    assert_eq!(acid.key_track, 40);
    assert_eq!(acid.pre_drive, 36);
    assert_eq!(acid.filter_attack, 55);
    assert_ne!(smp.data, before_pcm);
}

#[test]
fn sound_lab_piano_keys_audition_and_release_stops() {
    use loomtrak::synth::{presets_for_model, SoundModel};
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Instrument;
    app.octave = 4;
    app.execute_action(Action::OpenSoundLab);
    let seed_before = match &app.dialog {
        Some(Dialog::SoundLab(st)) => st.params.seed,
        other => panic!("expected Sound Lab, got {other:?}"),
    };

    // Z = C-4 in the current octave; the Synth draft previews as a raw sample.
    app.handle_keys(&[Key::Z], false, false);
    assert!(app.preview_active);
    assert_eq!(app.preview_note, Some(49));
    assert!(app.lock().raw_preview_active());
    {
        let mut buf = vec![0.0f32; 2 * 1024];
        app.lock().render(&mut buf);
        assert!(
            buf.iter().any(|v| v.abs() > 1e-4),
            "piano key should preview the Sound Lab draft"
        );
    }

    // R is a piano key (upper row, +17 semitones) and does not reseed.
    app.handle_keys(&[Key::R], false, false);
    assert_eq!(app.preview_note, Some(66));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => assert_eq!(st.params.seed, seed_before),
        _ => panic!("Sound Lab closed unexpectedly"),
    }

    // Releasing all piano keys stops the preview voice.
    app.update_preview_hold(&[]);
    assert!(!app.preview_active);
    assert_eq!(app.preview_note, None);
    assert!(!app.lock().raw_preview_active());
    {
        // The engine fades a cut preview for 6 ms; after that tail it is silent.
        let mut fade = vec![0.0f32; 2 * 512];
        app.lock().render(&mut fade);
        let mut buf = vec![0.0f32; 2 * 512];
        app.lock().render(&mut buf);
        assert!(
            buf.iter().all(|v| v.abs() < 1e-5),
            "releasing piano keys should silence the preview"
        );
    }

    // Shift+R still reseeds Synth/Drum/FX noise seeds without playing a note.
    app.handle_keys(&[Key::R], true, false);
    assert!(app.preview_note.is_none());
    assert!(!app.preview_active);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => assert_eq!(st.params.seed, (seed_before + 37) % 256),
        _ => panic!("Sound Lab closed unexpectedly"),
    }

    // Shift+Up/Down changes the preview octave; later keys use the new octave.
    app.handle_keys(&[Key::Down], true, false);
    assert_eq!(app.octave, 5);
    assert!(!app.preview_active);
    app.handle_keys(&[Key::Z], false, false);
    assert_eq!(app.preview_note, Some(61));
    assert!(app.lock().raw_preview_active());
    app.update_preview_hold(&[]);
    app.handle_keys(&[Key::Up], true, false);
    assert_eq!(app.octave, 4);

    // Live SID drafts use the SID preview voice.
    app.execute_action(Action::SoundLabSelectPreset(15)); // SID Bass
    app.handle_keys(&[Key::Q], false, false);
    assert!(app.preview_active);
    assert_eq!(app.preview_note, Some(61)); // upper row Q = C-5
    assert!(app.lock().sid_preview_active());
    app.update_preview_hold(&[]);
    assert!(!app.preview_active);
    assert!(!app.lock().sid_preview_active());

    // LOOM3 drafts use the live acid preview voice.
    let acid_idx = presets_for_model(SoundModel::Acid)[0];
    app.execute_action(Action::SoundLabSelectPreset(acid_idx));
    app.handle_keys(&[Key::S], false, false);
    assert_eq!(app.preview_note, Some(50)); // C#4
    assert!(app.lock().acid_preview_active());
    app.update_preview_hold(&[]);
    assert!(!app.preview_active);
    assert!(!app.lock().acid_preview_active());
}

#[test]
fn sound_lab_saves_custom_preset_to_user_list_and_reloads() {
    use loomtrak::preset_store;
    let dir = temp_dir("soundlab_custom_preset");
    let path = dir.join("presets");
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Instrument;
    app.execute_action(Action::OpenSoundLab);
    if let Some(Dialog::SoundLab(st)) = app.dialog.as_mut() {
        st.presets_path = Some(path.clone());
        st.user_presets.clear();
        st.scroll = 0;
    }
    // P opens the inline custom-preset name prompt; Esc cancels it and keeps
    // Sound Lab open.
    app.handle_keys(&[Key::P], false, false);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => assert!(st.preset_save_prompt.is_some()),
        other => panic!("expected prompt in Sound Lab, got {other:?}"),
    }
    let (_, prompt_spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(prompt_spots
        .iter()
        .any(|h| h.action == Action::SoundLabSavePresetConfirm));
    assert!(prompt_spots
        .iter()
        .any(|h| h.action == Action::SoundLabSavePresetCancel));
    // Clicking the underlying SAVE PRESET button while the prompt is open must
    // not refocus/reset the prompt; only the overlay buttons are active.
    if let Some(Dialog::SoundLab(st)) = app.dialog.as_mut() {
        st.preset_save_prompt = Some("Draft".into());
    }
    assert!(click_spot(&mut app, Action::SoundLabSavePreset));
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.preset_save_prompt.as_deref(), Some("Draft"));
        }
        other => panic!("expected prompt to stay open, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => assert!(st.preset_save_prompt.is_none()),
        other => panic!("expected Sound Lab after cancelling save, got {other:?}"),
    }

    // Tweak a parameter, name the preset, save with Enter, then create it.
    app.execute_action(Action::SoundLabStep(
        loomtrak::synth::SoundParam::Brightness.index(),
        1,
    ));
    app.execute_action(Action::SoundLabSavePreset);
    if let Some(Dialog::SoundLab(st)) = app.dialog.as_mut() {
        st.preset_save_prompt = Some(String::new());
    }
    app.handle_text_chars(&['M', 'y', ' ', 'S', 'u', 'b']);
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert_eq!(st.preset_save_prompt.as_deref(), Some("My Sub"));
        }
        other => panic!("expected Sound Lab name prompt, got {other:?}"),
    }
    app.handle_keys(&[Key::Backspace], false, false);
    app.handle_text_chars(&['b', ' ', 'P', 'a', 'd']);
    app.handle_keys(&[Key::Enter], false, false);
    let custom_id = preset_store::CUSTOM_PRESET_BASE;
    {
        let loaded = preset_store::load_presets_from(&path);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "My Sub Pad");
        assert_eq!(
            loaded[0]
                .params
                .get_param(loomtrak::synth::SoundParam::Brightness),
            2
        );
    }
    match &app.dialog {
        Some(Dialog::SoundLab(st)) => {
            assert!(st.preset_save_prompt.is_none());
            assert_eq!(st.preset_index, custom_id);
            assert_eq!(st.preset_name(), "My Sub Pad");
            assert_eq!(st.user_presets.len(), 1);
            assert!(st.is_custom_preset(custom_id));
            assert_eq!(*st.browser_entries().last().unwrap(), custom_id);
            assert!(st.message.contains("Saved custom preset"));
        }
        other => panic!("expected Sound Lab after save, got {other:?}"),
    }
    // The saved custom preset shows up in the rendered browser list.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::SoundLabSelectPreset(custom_id)));

    // Creating the instrument uses the custom preset name.
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.instruments[0].name, "My Sub Pad");
    assert_eq!(
        app.lock().module.instruments[0].samples[0]
            .generator
            .as_deref()
            .unwrap()
            .brightness,
        2
    );

    // Reopening Sound Lab with the presets file loads the custom entry and
    // selecting it while editing an existing synth is allowed/smooth.
    let mut app2 = make_app(Module::new(4));
    app2.screen = Screen::Instrument;
    app2.execute_action(Action::OpenSoundLab);
    if let Some(Dialog::SoundLab(st)) = app2.dialog.as_mut() {
        st.presets_path = Some(path.clone());
        st.user_presets = preset_store::load_presets_from(&path);
        st.ensure_preset_visible();
        assert_eq!(st.user_presets.len(), 1);
        st.select_preset(custom_id);
        assert_eq!(st.preset_name(), "My Sub Pad");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
