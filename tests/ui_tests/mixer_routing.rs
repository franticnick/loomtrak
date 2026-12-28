//! Mixer, Master FX, routing, FX Assist and mix analysis UI.

use super::*;

#[test]
fn sidebar_instruments_mixer_and_inspector_are_interactive() {
    let mut m = build_demo_song();
    m.channels = 26;
    let mut app = make_app(m);
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
    app.hotspots = spots;
    // Orders live in the deck order list + F12 screen; the sidebar is now the
    // instrument list (no duplicate order box in the sidebar).
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::OrderSelect(2) && h.x >= 432 && h.x < 682));
    assert!(!app
        .hotspots
        .iter()
        .any(|h| matches!(h.action, Action::OrderSelect(_)) && h.x >= 640));
    // The sidebar instrument list is clickable for every visible instrument.
    let ins_spot = app
        .hotspots
        .iter()
        .find(|h| h.action == Action::InstrumentSelect(2) && h.x >= 640)
        .cloned()
        .expect("sidebar instrument hotspot");
    app.handle_mouse(
        ins_spot.x + ins_spot.w / 2,
        ins_spot.y + ins_spot.h / 2,
        true,
        false,
        None,
    );
    app.handle_mouse(
        ins_spot.x + ins_spot.w / 2,
        ins_spot.y + ins_spot.h / 2,
        false,
        false,
        None,
    );
    assert_eq!(app.selected_instrument, 3);
    assert_eq!(app.selected_sample, 0);

    // Wheel over the sidebar instrument list steps selection.
    app.handle_mouse(700, 60, false, false, Some((0.0, -1.0)));
    assert_eq!(app.selected_instrument, 4);
    app.handle_mouse(700, 60, false, false, Some((0.0, 1.0)));
    assert_eq!(app.selected_instrument, 3);

    // Selecting a far instrument auto-scrolls the sidebar list to expose it.
    app.select_instrument(60);
    assert_eq!(app.selected_instrument, 60);
    assert!(app.side_instr_scroll > 0);
    let sel_idx = 59usize;
    assert!(sel_idx >= app.side_instr_scroll);
    assert!(sel_idx < app.side_instr_scroll + SIDEBAR_INSTRUMENTS_VISIBLE);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| matches!(h.action, Action::InstrumentSelect(idx) if idx == 59) && h.x >= 640));

    // Mixer sidebar pages channels with the wheel.
    assert_eq!(app.ch_page, 0);
    app.handle_mouse(700, 220, false, false, Some((0.0, -1.0)));
    assert_eq!(app.ch_page, 1);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    let mix_mute = app
        .hotspots
        .iter()
        .find(|h| h.action == Action::MixerMute(10) && h.x >= 640)
        .cloned()
        .expect("sidebar channel mute hotspot");
    assert!(mix_mute.x >= 640);
    let mix_solo = app
        .hotspots
        .iter()
        .find(|h| h.action == Action::MixerSolo(10) && h.x >= 640)
        .cloned()
        .expect("sidebar channel solo hotspot");
    assert!(mix_solo.x >= 640);
    // Dedicated M button mutes even if Shift is held (no silent solo remap).
    let mx = mix_mute.x + mix_mute.w / 2;
    let my = mix_mute.y + mix_mute.h / 2;
    app.handle_mouse(mx, my, true, true, None);
    app.handle_mouse(mx, my, false, true, None);
    assert!(app.lock().mute[10]);
    assert!(!app.lock().solo[10]);
    // Dedicated S button toggles solo for the same channel.
    let sx = mix_solo.x + mix_solo.w / 2;
    let sy = mix_solo.y + mix_solo.h / 2;
    app.handle_mouse(sx, sy, true, false, None);
    app.handle_mouse(sx, sy, false, false, None);
    assert!(app.lock().solo[10]);
    assert!(!app
        .hotspots
        .iter()
        .any(|h| h.action == Action::ChannelMute(0)));
}

#[test]
fn sidebar_mixer_master_and_channel_volume_controls() {
    let mut m = build_demo_song();
    m.channels = 4;
    let mut app = make_app(m);
    assert_eq!(app.lock().master_volume, 100);
    assert_eq!(app.lock().channel_volume[0], 100);

    // Master -/+ buttons and value reset hotspot.
    assert!(click_spot(&mut app, Action::MixerMasterStep(5)));
    assert_eq!(app.lock().master_volume, 105);
    assert!(click_spot(&mut app, Action::MixerMasterStep(-5)));
    assert_eq!(app.lock().master_volume, 100);
    assert!(click_spot(&mut app, Action::MixerMasterReset));

    // Drag the master fader: 75% of 200% = 150%, then drag beyond the right edge.
    let my = SIDEBAR_MASTER_Y + 6;
    let x75 = SIDEBAR_MASTER_BAR_X + ((SIDEBAR_MASTER_BAR_W - 1) as f32 * 0.75).round() as i32;
    app.handle_mouse(x75, my, true, false, None);
    assert!(app.mixer_drag.is_some());
    assert!(
        (145..=155).contains(&app.lock().master_volume),
        "master drag should land near 150%, got {}",
        app.lock().master_volume
    );
    app.handle_mouse(
        SIDEBAR_MASTER_BAR_X + SIDEBAR_MASTER_BAR_W + 20,
        my,
        true,
        false,
        None,
    );
    assert_eq!(app.lock().master_volume, MAX_MASTER_VOLUME);
    app.handle_mouse(
        SIDEBAR_MASTER_BAR_X + SIDEBAR_MASTER_BAR_W,
        my,
        false,
        false,
        None,
    );
    assert!(app.mixer_drag.is_none());
    assert!(click_spot(&mut app, Action::MixerMasterReset));
    assert_eq!(app.lock().master_volume, 100);

    // Drag channel 1's fader to max, to zero, and release.
    let cy = SIDEBAR_MIX_Y + SIDEBAR_MIX_ROW_H / 2;
    let c_mid = SIDEBAR_MIX_VOL_BAR_X + SIDEBAR_MIX_VOL_BAR_W / 2;
    app.handle_mouse(c_mid, cy, true, false, None);
    assert!(app.mixer_drag.is_some());
    assert!(
        (95..=105).contains(&app.lock().channel_volume[0]),
        "middle of channel fader should land near 100%, got {}",
        app.lock().channel_volume[0]
    );
    app.handle_mouse(
        SIDEBAR_MIX_VOL_BAR_X + SIDEBAR_MIX_VOL_BAR_W - 1,
        cy,
        true,
        false,
        None,
    );
    assert_eq!(app.lock().channel_volume[0], MAX_CHANNEL_VOLUME);
    app.handle_mouse(SIDEBAR_MIX_VOL_BAR_X - 10, cy, true, false, None);
    assert_eq!(app.lock().channel_volume[0], 0);
    app.handle_mouse(SIDEBAR_MIX_VOL_BAR_X, cy, false, false, None);
    assert!(app.mixer_drag.is_none());
    // Other channels were not touched.
    assert_eq!(app.lock().channel_volume[1], 100);

    // Clicking the numeric volume readout resets that channel to 100%.
    assert!(click_spot(&mut app, Action::MixerVolumeReset(0)));
    assert_eq!(app.lock().channel_volume[0], 100);
}

#[test]
fn mixer_strip_modes_edit_pan_and_stereo_width() {
    let mut app = make_app(build_demo_song());
    assert_eq!(app.mixer_mode, MixerMode::Volume);
    let cy = SIDEBAR_MIX_Y + SIDEBAR_MIX_ROW_H / 2;
    let bar_right = SIDEBAR_MIX_VOL_BAR_X + SIDEBAR_MIX_VOL_BAR_W - 1;

    // PAN mode: drag sets balance 0..255; reset restores center 128.
    assert!(click_spot(&mut app, Action::MixerMode(MixerMode::Pan)));
    assert_eq!(app.mixer_mode, MixerMode::Pan);
    assert!(click_spot(&mut app, Action::MixerVolumeReset(1))); // row 1
    app.handle_mouse(bar_right, cy, true, false, None);
    assert_eq!(app.lock().channel_pan[0], 255);
    app.handle_mouse(SIDEBAR_MIX_VOL_BAR_X, cy, true, false, None);
    assert_eq!(app.lock().channel_pan[0], 0);
    app.handle_mouse(SIDEBAR_MIX_VOL_BAR_X, cy, false, false, None);
    assert!(app.mixer_drag.is_none());
    assert_eq!(app.lock().channel_volume[0], 100, "volume mode untouched");
    assert!(click_spot(&mut app, Action::MixerVolumeReset(0)));
    assert_eq!(app.lock().channel_pan[0], 128);
    let cy1 = cy + SIDEBAR_MIX_ROW_H;
    app.handle_mouse(bar_right, cy1, true, false, None);
    app.handle_mouse(bar_right, cy1, false, false, None);
    assert_eq!(app.lock().channel_pan[1], 255);
    assert_eq!(app.lock().channel_pan[0], 128, "only channel 1 changed");

    // WIDTH mode: drag sets 0..200%; reset restores 100%.
    assert!(click_spot(&mut app, Action::MixerMode(MixerMode::Width)));
    assert_eq!(app.mixer_mode, MixerMode::Width);
    app.handle_mouse(bar_right, cy, true, false, None);
    assert_eq!(app.lock().channel_width[0], 200);
    app.handle_mouse(SIDEBAR_MIX_VOL_BAR_X, cy, true, false, None);
    assert_eq!(app.lock().channel_width[0], 0);
    app.handle_mouse(SIDEBAR_MIX_VOL_BAR_X, cy, false, false, None);
    assert!(click_spot(&mut app, Action::MixerVolumeReset(0)));
    assert_eq!(app.lock().channel_width[0], 100);
    assert_eq!(app.lock().channel_pan[0], 128, "PAN value untouched");

    // VOL mode restores volume drag/reset behavior.
    assert!(click_spot(&mut app, Action::MixerMode(MixerMode::Volume)));
    app.handle_mouse(bar_right, cy, true, false, None);
    assert_eq!(app.lock().channel_volume[0], MAX_CHANNEL_VOLUME);
    app.handle_mouse(SIDEBAR_MIX_VOL_BAR_X, cy, false, false, None);
    assert!(click_spot(&mut app, Action::MixerVolumeReset(0)));
    assert_eq!(app.lock().channel_volume[0], 100);
}

#[test]
fn fx_assist_picker_sliders_keyboard_and_apply_next() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Pattern;
    app.cursor_row = 5;
    app.cursor_channel = 1;
    app.cursor_pos = 7;

    // Enter opens FX Assist on an empty cell with the default Set Volume entry.
    app.handle_keys(&[Key::Enter], false, false);
    match &app.dialog {
        Some(Dialog::FxAssist(st)) => {
            assert_eq!(st.def().code, "C");
            assert_eq!((st.target_row, st.target_ch), (5, 1));
            assert_eq!(st.param, 0x20);
        }
        other => panic!("expected FxAssist dialog, got {other:?}"),
    }
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| matches!(h.action, Action::FxAssistApply)));
    assert!(app
        .hotspots
        .iter()
        .any(|h| matches!(h.action, Action::FxAssistSelect(_))));

    // Catalog navigation: select Vibrato by clicking its card hotspot.
    let vidx = fx_assist::def_index("4").unwrap();
    assert!(click_spot(&mut app, Action::FxAssistSelect(vidx)));
    match &app.dialog {
        Some(Dialog::FxAssist(st)) => {
            assert_eq!(st.def().code, "4");
            assert_eq!(st.param, 0x44);
        }
        other => panic!("expected FxAssist dialog, got {other:?}"),
    }
    // Up/Down wraps around the catalog.
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(
        match &app.dialog {
            Some(Dialog::FxAssist(st)) => st.def().code,
            _ => "",
        },
        "5"
    );
    app.handle_keys(&[Key::Up], false, false);
    assert_eq!(
        match &app.dialog {
            Some(Dialog::FxAssist(st)) => st.def().code,
            _ => "",
        },
        "4"
    );
    // Tab switches to Depth; Right adjusts the active control by its step.
    app.handle_keys(&[Key::Tab], false, false);
    app.handle_keys(&[Key::Right], false, false);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::FxAssist(st)) if st.param == 0x45 && st.active_control == 1
    ));
    // Clicking the Speed slider at 75% sets high nibble to round(0.75*15)=11.
    let (sx, sy, sw, _) = fx_assist::slider_rect(0);
    let click_x = sx + sw * 3 / 4;
    let click_y = sy + 4;
    app.handle_mouse(click_x, click_y, true, false, None);
    app.handle_mouse(click_x, click_y, false, false, None);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::FxAssist(st)) if st.param == 0xB5
    ));
    // Drag the slider toward 25% and release.
    let drag_x = sx + sw / 4;
    app.handle_mouse(sx + sw / 2, click_y, true, false, None);
    app.handle_mouse(drag_x, click_y + 40, true, false, None);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::FxAssist(st)) if (st.param >> 4) <= 4 && (st.param & 0x0F) == 5
    ));
    app.handle_mouse(drag_x, click_y + 40, false, false, None);
    // Mouse wheel over a slider adjusts its active control.
    let before = match &app.dialog {
        Some(Dialog::FxAssist(st)) => st.param,
        _ => 0,
    };
    app.handle_mouse(click_x, click_y, false, false, Some((0.0, 1.0)));
    let after = match &app.dialog {
        Some(Dialog::FxAssist(st)) => st.param,
        _ => 0,
    };
    assert_ne!(before, after);
    // Quick fraction key 3 sets the active (Speed) control to 50% of 15 = 8.
    app.handle_keys(&[Key::Key3], false, false);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::FxAssist(st)) if st.param >> 4 == 8
    ));
    // Enter applies and closes; the cell holds the chosen FX and undo restores it.
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(5, 1, 4);
        assert_eq!(cell.effect, FX_VIBRATO);
        assert_eq!(cell.param, 0x85);
        assert!(eng.module.modified);
    }
    app.do_undo();
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(5, 1, 4);
        assert_eq!(cell.effect, 0);
        assert_eq!(cell.param, 0);
    }

    // Empty cells remember the last effect used in this session (Vibrato).
    app.cursor_row = 5;
    app.cursor_channel = 1;
    app.handle_keys(&[Key::Enter], false, false);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::FxAssist(st)) if st.def().code == "4"
    ));
    // Pick Set Volume, set 75% (48 = 0x30) and use Apply+Next.
    assert!(click_spot(
        &mut app,
        Action::FxAssistSelect(fx_assist::def_index("C").unwrap())
    ));
    app.handle_keys(&[Key::Key4], false, false); // 75% of 64 = 48 (0x30)
    assert!(matches!(
        &app.dialog,
        Some(Dialog::FxAssist(st)) if st.param == 0x30
    ));
    app.handle_keys(&[Key::Enter], true, false); // Shift+Enter: apply + next row
    match &app.dialog {
        Some(Dialog::FxAssist(st)) => {
            assert_eq!((st.target_row, st.target_ch), (6, 1));
            assert_eq!(st.def().code, "C");
            assert_eq!(st.param, 0x30);
        }
        other => panic!("apply+next should keep dialog open, got {other:?}"),
    }
    assert_eq!(app.cursor_row, 6);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(5, 1, 4);
        assert_eq!(cell.effect, FX_SET_VOLUME);
        assert_eq!(cell.param, 0x30);
    }
    // Escape cancels and leaves row 6 untouched.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(6, 1, 4);
        assert_eq!(cell.effect, 0);
        assert_eq!(cell.param, 0);
    }

    // Pattern Break uses decimal rows but stores BCD (row 32 -> 0x32).
    app.cursor_row = 6;
    app.cursor_channel = 1;
    app.handle_keys(&[Key::Enter], false, false);
    assert!(click_spot(
        &mut app,
        Action::FxAssistSelect(fx_assist::def_index("D").unwrap())
    ));
    app.execute_action(Action::FxAssistSetControl(0, 32));
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(6, 1, 4);
        assert_eq!(cell.effect, FX_PATTERN_BREAK);
        assert_eq!(cell.param, 0x32);
        assert_eq!(cell.effect_label(), ['D', '3', '2']);
    }

    // Existing FX loads into its matching picker entry, and Clear removes it.
    app.handle_keys(&[Key::Enter], false, false);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::FxAssist(st)) if st.def().code == "D" && st.param == 0x32
    ));
    assert!(click_spot(&mut app, Action::FxAssistClear));
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(6, 1, 4);
        assert_eq!(cell.effect, 0);
        assert_eq!(cell.param, 0);
    }

    // FX presets apply raw parameter bytes (Set Volume Full = 0x40).
    app.handle_keys(&[Key::Enter], false, false);
    assert!(click_spot(
        &mut app,
        Action::FxAssistSelect(fx_assist::def_index("C").unwrap())
    ));
    assert!(click_spot(&mut app, Action::FxAssistSetParam(0x40)));
    assert!(matches!(
        &app.dialog,
        Some(Dialog::FxAssist(st)) if st.param == 0x40
    ));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(6, 1, 4);
        assert_eq!(cell.effect, 0);
    }
}

#[test]
fn audio_strip_monitor_dialog_and_limiter_controls() {
    let mut app = make_app(build_demo_song());
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    let strip = app
        .hotspots
        .iter()
        .find(|h| h.action == Action::OpenAudioMonitor)
        .expect("sidebar AUDIO strip hotspot");
    assert!(
        strip.x >= 680 && strip.w > 200 && strip.y >= 160 && strip.y < 190,
        "unexpected strip geometry: {:?}",
        (strip.x, strip.y, strip.w, strip.h)
    );
    let (sx, sy) = (strip.x + strip.w / 2, strip.y + strip.h / 2);
    app.handle_mouse(sx, sy, true, false, None);
    app.handle_mouse(sx, sy, false, false, None);
    assert!(matches!(app.dialog, Some(Dialog::AudioMonitor)));

    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    for action in [
        Action::AudioToggleLimiter,
        Action::AudioSetCeiling(0),
        Action::AudioSetCeiling(1),
        Action::AudioSetCeiling(2),
        Action::AudioSetCeiling(3),
        Action::AudioLowerMaster,
        Action::AudioResetCounters,
        Action::AudioClose,
        Action::OpenContextHelp,
    ] {
        assert!(
            app.hotspots.iter().any(|h| h.action == action),
            "missing audio monitor control: {action:?}"
        );
    }

    // Toggle limiter by click and by L.
    assert!(click_spot(&mut app, Action::AudioToggleLimiter));
    assert!(!app.lock().limiter_enabled());
    app.handle_keys(&[Key::L], false, false);
    assert!(app.lock().limiter_enabled());
    app.handle_keys(&[Key::L], false, false);
    assert!(!app.lock().limiter_enabled());
    app.handle_keys(&[Key::L], false, false);

    // Ceiling preset click plus Left/Right keyboard cycling.
    assert!(click_spot(&mut app, Action::AudioSetCeiling(2)));
    {
        let eng = app.lock();
        assert!((eng.limiter_ceiling() - LIMITER_CEILING_PRESETS[2]).abs() < 1e-6);
        assert_eq!(eng.limiter_ceiling_preset(), 2);
    }
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(app.lock().limiter_ceiling_preset(), 3);
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(app.lock().limiter_ceiling_preset(), 2);

    // Counter reset.
    {
        let mut eng = app.lock();
        eng.limiter_hits = 123;
        eng.hard_clip_frames = 45;
    }
    assert!(click_spot(&mut app, Action::AudioResetCounters));
    {
        let eng = app.lock();
        assert_eq!(eng.limiter_hits, 0);
        assert_eq!(eng.hard_clip_frames, 0);
    }

    // Manual master reduction by button and M key.
    let m0 = app.lock().master_volume;
    assert!(click_spot(&mut app, Action::AudioLowerMaster));
    let m1 = app.lock().master_volume;
    assert_eq!(m1, m0.saturating_sub(5));
    app.handle_keys(&[Key::M], false, false);
    assert_eq!(app.lock().master_volume, m1.saturating_sub(5));

    // Exercising the DSP meter and dialog render with a live value.
    app.lock().note_render_time(Duration::from_millis(5), 44100);
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };

    assert!(click_spot(&mut app, Action::AudioClose));
    assert!(app.dialog.is_none());
}

#[test]
fn rescan_midi_and_pattern_wav_export_actions() {
    let mut app = make_app(build_demo_song());

    // Top bar exposes both global actions.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::RescanMidi && h.y < 16));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::ExportPatternWav && h.y < 16));

    // Action + shortcut set the rescan request and status.
    app.execute_action(Action::RescanMidi);
    assert!(app.midi_rescan_requested);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Rescanning MIDI"));
    app.launchkey_connected = true;
    app.launchkey_led_cache = [1; 16];
    app.midi_keys_down.push(60);
    app.reset_midi_after_rescan();
    assert!(!app.launchkey_connected);
    assert_eq!(app.launchkey_led_cache, [0xFF; 16]);
    assert!(app.midi_keys_down.is_empty());
    app.midi_rescan_requested = false;
    app.handle_keys(&[Key::R], true, true);
    assert!(app.midi_rescan_requested);

    // Current-pattern export opens the WAV file dialog with a _Pxx.wav name.
    let pat = {
        let eng = app.lock();
        app.current_pattern_index(&eng.module)
    };
    app.execute_action(Action::ExportPatternWav);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::ExportPatternWav);
            assert!(
                st.filename.ends_with(&format!("_P{pat:02X}.wav")),
                "unexpected name {}",
                st.filename
            );
        }
        other => panic!("expected pattern export file dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // Ctrl+Shift+W opens the same dialog from any screen.
    app.handle_keys(&[Key::W], true, true);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::File(st)) if st.mode == FileMode::ExportPatternWav
    ));
    app.handle_keys(&[Key::Escape], false, false);
}

#[test]
fn master_fx_help_button_topic_and_keyboard_shortcuts() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;

    // Ctrl+Shift+E opens Master FX Rack from anywhere.
    app.handle_keys(&[Key::E], true, true);
    assert!(matches!(app.dialog, Some(Dialog::MasterFx)));

    // Header exposes '?' contextual help button targeting HelpTarget::MasterFx.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::OpenContextHelp));
    app.open_context_help();
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(loomtrak::ui::context_help::HelpTarget::MasterFx)
    );
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.context_help.is_none());
    assert!(matches!(app.dialog, Some(Dialog::MasterFx)));

    // B toggles master bypass, 1/2/3 toggle stages, S toggles delay sync,
    // and ] cycles presets.
    let was_enabled = app.lock().module.master_fx.enabled;
    app.handle_keys(&[Key::B], false, false);
    assert_eq!(app.lock().module.master_fx.enabled, !was_enabled);

    let was_drive = app.lock().module.master_fx.drive_on;
    app.handle_keys(&[Key::Key1], false, false);
    assert_eq!(app.lock().module.master_fx.drive_on, !was_drive);

    let was_delay = app.lock().module.master_fx.delay_on;
    app.handle_keys(&[Key::Key2], false, false);
    assert_eq!(app.lock().module.master_fx.delay_on, !was_delay);

    let was_reverb = app.lock().module.master_fx.reverb_on;
    app.handle_keys(&[Key::Key3], false, false);
    assert_eq!(app.lock().module.master_fx.reverb_on, !was_reverb);

    let was_sync = app.lock().module.master_fx.delay_sync;
    app.handle_keys(&[Key::S], false, false);
    assert_eq!(app.lock().module.master_fx.delay_sync, !was_sync);

    let before_fx = app.lock().module.master_fx.clone();
    app.handle_keys(&[Key::RightBracket], false, false);
    assert_ne!(app.lock().module.master_fx, before_fx);

    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn mix_analysis_dialog_tabs_feedback_and_read_only() {
    let mut app = make_app(build_demo_song());
    let before_modified = app.lock().module.modified;
    let undo_before = app.undo.len();
    app.handle_keys(&[Key::A], true, true);
    assert!(matches!(app.dialog, Some(Dialog::MixAnalysis(_))));
    match &app.dialog {
        Some(Dialog::MixAnalysis(st)) => {
            assert_eq!(st.tab, 0);
            assert!(st.title.contains("MIX"));
            let text = st.lines.join("\n");
            assert!(text.contains("LUFS integrated"), "{text}");
            assert!(text.contains("FEEDBACK"), "{text}");
        }
        _ => unreachable!(),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for i in 0..6 {
        assert!(spots.iter().any(|h| h.action == Action::MixAnalysisTab(i)));
    }
    for act in [
        Action::MixAnalysisRefresh,
        Action::MixAnalysisClose,
        Action::OpenContextHelp,
    ] {
        assert!(spots.iter().any(|h| h.action == act), "missing {act:?}");
    }
    // Tabs via key and click; each produces its own report section.
    for (key, needle) in [
        (Key::Key2, "10 MIX BANDS"),
        (Key::Key3, "ACTIVE CHANNEL STEMS"),
        (Key::Key4, "Raw (limiter bypassed)"),
        (Key::Key5, "MASTER / PRE-MASTER / SUM OF STEMS"),
        (Key::Key6, "ORDER ENERGY CURVE"),
    ] {
        app.handle_keys(&[key], false, false);
        match &app.dialog {
            Some(Dialog::MixAnalysis(st)) => {
                let text = st.lines.join("\n");
                assert!(text.contains(needle), "tab missing {needle}: {text}");
            }
            _ => panic!("analysis dialog expected"),
        }
    }
    assert!(click_spot(&mut app, Action::MixAnalysisTab(0)));
    match &app.dialog {
        Some(Dialog::MixAnalysis(st)) => assert_eq!(st.tab, 0),
        _ => panic!("analysis dialog expected"),
    }
    // Scroll clamps and refresh keeps the current tab.
    app.handle_keys(&[Key::End], false, false);
    app.handle_keys(&[Key::Home], false, false);
    app.handle_keys(&[Key::R], false, false);
    assert!(matches!(app.dialog, Some(Dialog::MixAnalysis(_))));
    // Analysis never edits the module or pushes undo.
    assert_eq!(app.lock().module.modified, before_modified);
    assert_eq!(app.undo.len(), undo_before);
    // F1 topic and restore; Esc closes.
    app.handle_keys(&[Key::F1], false, false);
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::MixAnalysis)
    );
    app.handle_keys(&[Key::Escape], false, false);
    assert!(matches!(app.dialog, Some(Dialog::MixAnalysis(_))));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn routing_modal_channels_buses_automation_macros_and_midi_learn() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Orders;
    app.cursor_channel = 1;
    app.cursor_row = 8;
    app.selected_order = 0;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(
        spots.iter().any(|h| h.action == Action::OpenRouting),
        "Orders needs a ROUTE button"
    );
    assert!(click_spot(&mut app, Action::OpenRouting));
    match &app.dialog {
        Some(Dialog::Routing(st)) => {
            assert_eq!(st.tab, 0);
            assert_eq!(st.channel, 1);
            assert_eq!(st.edit_row, 8);
        }
        other => panic!("expected routing dialog, got {other:?}"),
    }
    // Dialog exposes all four tabs, channel/bus steppers and close.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for i in 0..4 {
        assert!(spots.iter().any(|h| h.action == Action::RoutingTab(i)));
    }
    assert!(spots.iter().any(|h| h.action == Action::RoutingClose));
    for field in 0..ROUTING_CH_FIELDS {
        assert!(
            spots
                .iter()
                .any(|h| h.action == Action::RoutingSelectField(field)),
            "routing knob {field} missing"
        );
    }
    assert!(spots
        .iter()
        .any(|h| h.action == Action::RoutingSelectChannel(0)));

    // F1 opens the dedicated Routing topic; Esc closes help only.
    app.handle_keys(&[Key::F1], false, false);
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::Routing)
    );
    app.handle_keys(&[Key::Escape], false, false);
    assert!(matches!(app.dialog, Some(Dialog::Routing(_))));

    // ---- CHANNELS tab keyboard edits ------------------------------------
    app.handle_keys(&[Key::Right], false, false); // SEND A +5
    assert_eq!(app.lock().module.channel_send_a[1], 5);
    assert_eq!(app.undo_label(), Some("routing"));
    for _ in 0..3 {
        app.handle_keys(&[Key::Right], false, false);
    }
    assert_eq!(app.lock().module.channel_send_a[1], 20);
    app.handle_keys(&[Key::Down, Key::Right], false, false); // SEND B +5
    assert_eq!(app.lock().module.channel_send_b[1], 5);
    app.handle_keys(&[Key::Down, Key::Left], false, false); // FILTER -5
    assert_eq!(app.lock().module.channel_filter[1], 95);
    app.handle_keys(&[Key::Down, Key::Right], false, false); // DUCK SOURCE off -> CH00
    assert_eq!(app.lock().module.channel_duck[1].source, 0);
    app.handle_keys(
        &[Key::Down, Key::Right, Key::Right, Key::Right, Key::Right],
        false,
        false,
    );
    assert_eq!(app.lock().module.channel_duck[1].depth, 20);
    app.handle_keys(&[Key::Down, Key::Right], false, false); // RELEASE 150 -> 160
    assert_eq!(app.lock().module.channel_duck[1].release_ms, 160);
    // Mouse knob drag selects the knob/channel and changes its value with one
    // undo entry on release; wheel over a knob also steps it.
    let cx = routing_knob_cx(0);
    let cy = routing_knob_cy(0);
    app.handle_mouse(cx, cy, true, false, None);
    app.handle_mouse(cx, cy - 11, true, false, None);
    app.handle_mouse(cx, cy - 11, false, false, None);
    assert_eq!(app.lock().module.channel_send_a[1], 30);
    assert_eq!(app.undo_label(), Some("routing"));
    match &app.dialog {
        Some(Dialog::Routing(st)) => {
            assert_eq!(st.channel, 1);
            assert_eq!(st.ch_field, 0);
        }
        _ => panic!("routing dialog expected"),
    }
    let cx1 = routing_knob_cx(1);
    let cy1 = routing_knob_cy(1);
    app.handle_mouse(cx1, cy1, false, false, Some((0.0, 1.0)));
    assert_eq!(app.lock().module.channel_send_b[1], 10);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::Routing(st)) if st.ch_field == 1
    ));
    app.handle_keys(&[Key::PageDown], false, false);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::Routing(st)) if st.channel == 2
    ));

    // ---- BUSES tab ------------------------------------------------------
    app.handle_keys(&[Key::Key2], false, false);
    app.handle_keys(&[Key::Down, Key::Right], false, false); // SYNC -> FREE
    assert!(!app.lock().module.send_buses.delay.sync);
    app.handle_keys(&[Key::Down, Key::Right], false, false); // DIV 1 -> 2
    assert_eq!(app.lock().module.send_buses.delay.div, 2);
    app.handle_keys(&[Key::Down, Key::Right], false, false); // ms 320 -> 330
    assert_eq!(app.lock().module.send_buses.delay.ms, 330);
    app.handle_keys(&[Key::B], false, false); // switch to Reverb bus
    assert!(matches!(
        &app.dialog,
        Some(Dialog::Routing(st)) if st.bus == 1 && st.bus_field == 0
    ));
    app.handle_keys(&[Key::Down, Key::Right, Key::Right], false, false); // SIZE 64 -> 68
    assert_eq!(app.lock().module.send_buses.reverb.size, 68);
    assert!(click_spot(&mut app, Action::RoutingSelectBus(0)));
    assert!(click_spot(&mut app, Action::RoutingStepBus(0, 4, 1))); // FEEDBACK 42 -> 44
    assert_eq!(app.lock().module.send_buses.delay.feedback, 44);

    // ---- AUTOMATION tab -------------------------------------------------
    app.handle_keys(&[Key::Key3], false, false);
    app.handle_keys(&[Key::N], false, false); // new Volume lane on channel 2 at row 8
    {
        let eng = app.lock();
        assert_eq!(eng.module.automation.len(), 1);
        assert_eq!(eng.module.automation[0].channel, 2);
        assert_eq!(eng.module.automation[0].param, AutomationParam::Volume);
        assert_eq!(eng.module.automation[0].points.len(), 1);
        assert_eq!(eng.module.automation[0].points[0].row, 8);
        assert_eq!(eng.module.automation[0].points[0].value, 100);
    }
    match &app.dialog {
        Some(Dialog::Routing(st)) => {
            assert_eq!(st.tab, 2);
            assert_eq!(st.lane, 0);
            assert_eq!(st.lane_field, 4);
        }
        _ => panic!("routing dialog expected"),
    }
    // Up 3 times from VALUE -> PARAM; Right cycles Volume -> Pan.
    app.handle_keys(&[Key::Up, Key::Up, Key::Up, Key::Right], false, false);
    assert_eq!(app.lock().module.automation[0].param, AutomationParam::Pan);
    // Add a second point at row 64 and edit its value/row.
    if let Some(Dialog::Routing(st)) = app.dialog.as_mut() {
        st.edit_row = 64;
    }
    app.handle_keys(&[Key::Insert], false, false);
    {
        let eng = app.lock();
        assert_eq!(eng.module.automation[0].points.len(), 2);
        assert_eq!(eng.module.automation[0].points[1].row, 64);
    }
    // Point 2 is selected; its value field is current (lane_field=4 after add).
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(app.lock().module.automation[0].points[1].value, 99);
    // Move to ROW field and shift it +4 then back.
    app.handle_keys(&[Key::Up, Key::Right], false, false);
    assert_eq!(app.lock().module.automation[0].points[1].row, 68);
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(app.lock().module.automation[0].points[1].row, 64);
    // Delete the selected point, then delete the lane.
    app.handle_keys(&[Key::Delete], false, false);
    assert_eq!(app.lock().module.automation[0].points.len(), 1);
    app.handle_keys(&[Key::X], false, false);
    assert!(app.lock().module.automation.is_empty());
    // Pointer clicks work for lane creation/point/lane deletion too.
    app.handle_keys(&[Key::N], false, false);
    assert_eq!(app.lock().module.automation.len(), 1);
    assert!(click_spot(&mut app, Action::RoutingDeleteLane));
    assert!(app.lock().module.automation.is_empty());

    // ---- MACROS tab -----------------------------------------------------
    app.handle_keys(&[Key::Key4], false, false);
    app.handle_keys(&[Key::T], false, false); // kind None -> MasterFx
    app.handle_keys(&[Key::RightBracket], false, false); // knob 0 -> 1 (BITS)
    for _ in 0..10 {
        app.handle_keys(&[Key::Right], false, false); // +5% each -> 50%
    }
    {
        let eng = app.lock();
        assert_eq!(eng.module.macros[0].value, 50);
        assert_eq!(eng.module.macros[0].target.kind, MacroTargetKind::MasterFx);
        assert_eq!(eng.module.macros[0].target.index, 1);
        assert_eq!(eng.module.master_fx.bits, 10);
    }
    // MIDI learn for the selected macro: L arms, next CC binds and applies.
    app.handle_keys(&[Key::L], false, false);
    assert_eq!(app.midi_learn, Some(MidiTarget::Macro(0)));
    send_cc(&mut app, 2, 55, 127, MidiPortKind::Generic);
    assert!(app.midi_learn.is_none());
    {
        let eng = app.lock();
        assert_eq!(eng.module.midi_map.len(), 1);
        assert_eq!(eng.module.midi_map[0].channel, 2);
        assert_eq!(eng.module.midi_map[0].controller, 55);
        assert_eq!(eng.module.midi_map[0].target, MidiTarget::Macro(0));
        // Learning only binds; the learning CC itself does not move the macro.
        assert_eq!(eng.module.macros[0].value, 50);
        assert_eq!(eng.module.master_fx.bits, 10);
    }
    assert!(app.status_message().unwrap_or("").contains("MIDI learn"));
    // Learned CC works while the dialog is open and across dialogs.
    send_cc(&mut app, 2, 55, 127, MidiPortKind::Generic);
    assert_eq!(app.lock().module.macros[0].value, 100);
    assert_eq!(app.lock().module.master_fx.bits, 16);
    send_cc(&mut app, 2, 55, 0, MidiPortKind::Generic);
    assert_eq!(app.lock().module.macros[0].value, 0);
    assert_eq!(app.lock().module.master_fx.bits, 4);
    app.handle_keys(&[Key::U], false, false);
    assert!(app.lock().module.midi_map.is_empty());
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Cleared MIDI mapping"));

    // Esc closes routing.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn master_fx_midi_learn_covers_all_knobs_and_overrides_launchkey() {
    let mut app = make_app(Module::new(2));
    app.execute_action(Action::OpenMasterFx);
    assert!(matches!(app.dialog, Some(Dialog::MasterFx)));

    // Select knob 1 (BITS) with Right, arm learn, bind CH0 CC10.
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(app.master_fx_selected, 1);
    app.handle_keys(&[Key::L], false, false);
    assert_eq!(app.midi_learn, Some(MidiTarget::MasterFx(1)));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::OpenContextHelp));
    send_cc(&mut app, 0, 10, 64, MidiPortKind::Generic);
    assert!(app.midi_learn.is_none());
    {
        let eng = app.lock();
        assert_eq!(eng.module.midi_map.len(), 1);
        assert_eq!(eng.module.midi_map[0].target, MidiTarget::MasterFx(1));
        // Learning only binds; the knob does not jump on the learning CC.
        assert_eq!(eng.module.master_fx.bits, 16);
    }
    // Mapped CC drives the knob 0..127 -> 0..100% -> knob range 4..16.
    send_cc(&mut app, 0, 10, 0, MidiPortKind::Generic);
    assert_eq!(app.lock().module.master_fx.bits, 4);
    send_cc(&mut app, 0, 10, 127, MidiPortKind::Generic);
    assert_eq!(app.lock().module.master_fx.bits, 16);

    // Unmapped CC is swallowed by the modal (does not touch Launchkey).
    let bpm_before = app.lock().module.bpm;
    send_cc(&mut app, 0, 21, 127, MidiPortKind::LaunchkeyMain);
    assert_eq!(app.lock().module.bpm, bpm_before);

    // Learn knob 0 (DRIVE) to Launchkey CC21: the mapping wins over the
    // Launchkey tempo knob while the dialog is open.
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(app.master_fx_selected, 0);
    app.handle_keys(&[Key::L], false, false);
    send_cc(&mut app, 0, 21, 64, MidiPortKind::LaunchkeyMain);
    assert!(app.dialog.is_some(), "CC consumed by MIDI learn");
    send_cc(&mut app, 0, 21, 127, MidiPortKind::LaunchkeyMain);
    assert_eq!(app.lock().module.master_fx.drive, 100);
    assert_eq!(app.lock().module.bpm, bpm_before);

    // Esc cancels an armed learn first, then closes on the next press.
    app.handle_keys(&[Key::L], false, false);
    assert!(app.midi_learn.is_some());
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.midi_learn.is_none());
    assert!(matches!(app.dialog, Some(Dialog::MasterFx)));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // Learned mappings keep working with the dialog closed.
    send_cc(&mut app, 0, 10, 0, MidiPortKind::Generic);
    assert_eq!(app.lock().module.master_fx.bits, 4);
    send_cc(&mut app, 0, 21, 0, MidiPortKind::LaunchkeyMain);
    assert_eq!(app.lock().module.master_fx.drive, 0);

    // U clears the selected knob's mapping; reopening selects knob 0.
    app.execute_action(Action::OpenMasterFx);
    let before_clear = app.lock().module.midi_map.len();
    app.handle_keys(&[Key::U], false, false);
    assert_eq!(app.lock().module.midi_map.len(), before_clear - 1);
    assert!(app
        .lock()
        .module
        .midi_map
        .iter()
        .all(|m| m.target != MidiTarget::MasterFx(0)));
}

#[test]
fn mixer_and_limiter_state_persist_per_song_in_loomtrak() {
    let dir = temp_dir("mixer_song_state");
    let mut app = make_app(Module::new(4));
    app.edit_mode = true;
    app.cursor_row = 0;
    app.cursor_pos = 0;
    app.handle_keys(&[Key::Z], false, false); // one note + undo snapshot
    app.set_master_volume(73);
    app.set_channel_mix_volume(1, 140);
    app.set_channel_mix_pan(1, 20);
    app.set_channel_mix_width(1, 150);
    {
        let mut eng = app.lock();
        eng.set_channel_mute(2, true);
        eng.set_channel_solo(3, true);
        eng.set_limiter_enabled(false);
        eng.set_limiter_ceiling(LIMITER_CEILING_PRESETS[2]);
    }
    assert!(app.lock().module.modified);

    // Mixer/limiter changes are not undo steps, and undoing a musical edit
    // must not revert the live mix.
    app.do_undo();
    {
        let eng = app.lock();
        assert_eq!(eng.master_volume, 73);
        assert_eq!(eng.module.mixer.master_volume, 73);
        assert_eq!(eng.module.mixer.channel_volume[1], 140);
        assert!(eng.module.mixer.mute[2]);
        assert!(!eng.limiter_enabled());
    }

    let p1 = dir.join("mix_a.loomtrak");
    app.perform_save(p1.clone(), FileMode::SaveProject);
    assert!(!app.lock().module.modified);

    // New songs start from neutral mixer/limiter defaults.
    app.new_module();
    {
        let eng = app.lock();
        assert_eq!(eng.master_volume, 100);
        assert!(eng.channel_volume.iter().all(|&v| v == 100));
        assert!(eng.channel_pan.iter().all(|&v| v == 128));
        assert!(eng.channel_width.iter().all(|&v| v == 100));
        assert!(!eng.mute.iter().any(|&m| m));
        assert!(!eng.solo.iter().any(|&s| s));
        assert!(eng.limiter_enabled());
        assert_eq!(eng.limiter_ceiling_preset(), 0);
        assert_eq!(eng.module.mixer, MixerState::default());
    }

    // Loading project A restores its stored mixer and limiter.
    app.load_module_from(&p1);
    {
        let eng = app.lock();
        assert_eq!(eng.master_volume, 73);
        assert_eq!(eng.channel_volume[1], 140);
        assert_eq!(eng.channel_pan[1], 20);
        assert_eq!(eng.channel_width[1], 150);
        assert!(eng.mute[2]);
        assert!(eng.solo[3]);
        assert!(!eng.limiter_enabled());
        assert_eq!(eng.limiter_ceiling_preset(), 2);
        assert_eq!(eng.module.mixer.master_volume, 73);
    }

    // Project B has a different mixer; switching projects swaps the settings.
    app.set_master_volume(55);
    app.set_channel_mix_volume(1, 80);
    {
        let mut eng = app.lock();
        eng.set_channel_mute(2, false);
        eng.set_channel_solo(3, false);
        eng.set_limiter_enabled(true);
        eng.set_limiter_ceiling(LIMITER_CEILING_PRESETS[0]);
    }
    let p2 = dir.join("mix_b.loomtrak");
    app.perform_save(p2.clone(), FileMode::SaveProject);
    app.load_module_from(&p2);
    {
        let eng = app.lock();
        assert_eq!(eng.master_volume, 55);
        assert_eq!(eng.channel_volume[1], 80);
        assert_eq!(eng.channel_pan[1], 20);
        assert!(!eng.mute[2]);
        assert!(!eng.solo[3]);
        assert!(eng.limiter_enabled());
        assert_eq!(eng.limiter_ceiling_preset(), 0);
    }
    app.load_module_from(&p1);
    assert_eq!(app.lock().master_volume, 73);
    assert_eq!(app.lock().channel_volume[1], 140);
    assert!(!app.lock().limiter_enabled());

    // Switching to the Firebreather demo (which has no stored MIXS) resets the
    // previous song's mixer/limiter instead of carrying it over.
    app.load_module_from(std::path::Path::new("demos/firebreather.loomtrak"));
    {
        let eng = app.lock();
        assert_eq!(eng.module.name, "FIREBREATHER");
        assert_eq!(eng.master_volume, 100);
        assert!(eng.channel_volume.iter().all(|&v| v == 100));
        assert!(eng.channel_pan.iter().all(|&v| v == 128));
        assert!(eng.channel_width.iter().all(|&v| v == 100));
        assert!(!eng.mute.iter().any(|&m| m));
        assert!(!eng.solo.iter().any(|&s| s));
        assert!(eng.limiter_enabled());
        assert_eq!(eng.limiter_ceiling_preset(), 0);
        assert_eq!(eng.module.mixer, MixerState::default());
    }
    // The embedded Firebreather path behaves the same way.
    app.set_master_volume(33);
    app.welcome_open_embedded_demo(2);
    assert_eq!(app.lock().master_volume, 100);
    assert!(app.lock().limiter_enabled());
    assert_eq!(app.lock().module.mixer, MixerState::default());

    // A project with top-level mixer state is reported as project-only data
    // when saving XM (so the lossless .loomtrak save prompt is offered).
    app.load_module_from(&p1);
    let xm = dir.join("mix_a.xm");
    app.perform_save(xm.clone(), FileMode::SaveModule);
    assert!(app.module_modified());
    assert!(app.status_message().unwrap_or("").contains("mixer/limiter"));
    app.dialog = None;
}

#[test]
fn routing_channel_list_fits_columns_and_scrolls_by_wheel_and_scrollbar() {
    use loomtrak::ui::layout::{
        ROUTING_CH_SCROLL_H, ROUTING_CH_SCROLL_W, ROUTING_CH_SCROLL_X, ROUTING_CH_SCROLL_Y,
        ROUTING_LIST_X, ROUTING_LIST_Y, ROUTING_VISIBLE_CHANNELS,
    };
    let mut app = make_app(Module::new(16));
    app.screen = Screen::Orders;
    app.execute_action(Action::OpenRouting);
    match &app.dialog {
        Some(Dialog::Routing(st)) => {
            assert_eq!(st.tab, 0);
            assert_eq!(st.channel, 0);
            assert_eq!(st.ch_scroll, 0);
        }
        other => panic!("expected routing dialog, got {other:?}"),
    }
    // Column layout stays inside the left list panel: DUCK column is visible
    // and the header/data columns do not reach the scrollbar strip.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for ch in 0..ROUTING_VISIBLE_CHANNELS {
        assert!(
            spots
                .iter()
                .any(|h| h.action == Action::RoutingSelectChannel(ch)),
            "visible channel row {ch} missing"
        );
    }
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::RoutingSelectChannel(ROUTING_VISIBLE_CHANNELS)));

    // Wheel over the channel list scrolls the viewport without losing the
    // selected channel.
    let lx = ROUTING_LIST_X + 40;
    let ly = ROUTING_LIST_Y + 60;
    app.handle_mouse(lx, ly, false, false, Some((0.0, -1.0)));
    app.handle_mouse(lx, ly, false, false, Some((0.0, -1.0)));
    match &app.dialog {
        Some(Dialog::Routing(st)) => {
            assert_eq!(st.ch_scroll, 2);
            assert_eq!(st.channel, 0, "wheel scroll must not change selection");
        }
        _ => panic!("routing dialog expected"),
    }
    app.handle_mouse(lx, ly, false, false, Some((0.0, 1.0)));
    match &app.dialog {
        Some(Dialog::Routing(st)) => assert_eq!(st.ch_scroll, 1),
        _ => panic!("routing dialog expected"),
    }

    // Clicking near the bottom of the scrollbar track jumps to the last page.
    let sx = ROUTING_CH_SCROLL_X + ROUTING_CH_SCROLL_W / 2;
    let sy = ROUTING_CH_SCROLL_Y + ROUTING_CH_SCROLL_H - 12;
    app.handle_mouse(sx, sy, true, false, None);
    app.handle_mouse(sx, sy, false, false, None);
    let at_bottom = match &app.dialog {
        Some(Dialog::Routing(st)) => st.ch_scroll,
        _ => panic!("routing dialog expected"),
    };
    assert_eq!(at_bottom, 16 - ROUTING_VISIBLE_CHANNELS);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::RoutingSelectChannel(15)));
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::RoutingSelectChannel(0)));

    // Dragging the thumb to the top returns to the first page.
    let (thumb_top, _) = loomtrak::ui::layout::vscroll_thumb(
        ROUTING_CH_SCROLL_Y,
        ROUTING_CH_SCROLL_H,
        16,
        ROUTING_VISIBLE_CHANNELS,
        at_bottom,
    );
    drag_scrollbar_down_up(&mut app, sx, thumb_top + 2, ROUTING_CH_SCROLL_Y + 1);
    match &app.dialog {
        Some(Dialog::Routing(st)) => assert_eq!(st.ch_scroll, 0),
        _ => panic!("routing dialog expected"),
    }

    // Keyboard navigation keeps the selected channel in view, wrapping to
    // channel 16 and scrolling the list to the last page.
    app.handle_keys(&[Key::PageUp], false, false);
    match &app.dialog {
        Some(Dialog::Routing(st)) => {
            assert_eq!(st.channel, 15);
            assert_eq!(st.ch_scroll, 16 - ROUTING_VISIBLE_CHANNELS);
        }
        _ => panic!("routing dialog expected"),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::RoutingSelectChannel(15)));
    // Clicking the visible last row selects it.
    let h = spots
        .iter()
        .find(|h| h.action == Action::RoutingSelectChannel(15))
        .unwrap();
    let (cx, cy) = (h.x + h.w / 2, h.y + h.h / 2);
    app.handle_mouse(cx, cy, true, false, None);
    app.handle_mouse(cx, cy, false, false, None);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::Routing(st)) if st.channel == 15 && st.ch_scroll == 4
    ));
}

#[test]
fn routing_macro_row_buttons_step_the_clicked_row() {
    let mut app = make_app(Module::new(2));
    app.screen = Screen::Orders;
    app.execute_action(Action::OpenRouting);
    app.routing_tab(3);
    app.handle_keys(&[Key::Key4], false, false);
    assert!(click_spot(&mut app, Action::RoutingStepMacro(3, 0, 1)));
    {
        let eng = app.lock();
        assert_eq!(eng.module.macros[3].value, 5);
        assert_eq!(eng.module.macros[0].value, 0);
    }
    assert!(matches!(
        &app.dialog,
        Some(Dialog::Routing(st)) if st.macro_idx == 3
    ));
}

#[test]
fn mix_analysis_wheel_scrolls_report_and_modals_block_background_wheel() {
    let mut app = make_app(Module::new(4));
    app.dialog = Some(Dialog::MixAnalysis(MixAnalysisState {
        tab: 0,
        scroll: 0,
        title: "Test".into(),
        lines: (0..100).map(|i| format!("line {i}")).collect(),
    }));
    // Wheel down (negative sy) scrolls the report instead of selecting an
    // underlying order/instrument.
    app.selected_order = 0;
    app.handle_mouse(
        loomtrak::ui::layout::DECK_ORDER_X + 10,
        loomtrak::ui::layout::DECK_ORDER_Y + 10,
        false,
        false,
        Some((0.0, -1.0)),
    );
    match &app.dialog {
        Some(Dialog::MixAnalysis(st)) => assert_eq!(st.scroll, 3),
        other => panic!("expected mix analysis, got {other:?}"),
    }
    app.handle_mouse(10, 10, false, false, Some((0.0, 1.0)));
    match &app.dialog {
        Some(Dialog::MixAnalysis(st)) => assert_eq!(st.scroll, 0),
        other => panic!("expected mix analysis, got {other:?}"),
    }
    assert_eq!(app.selected_order, 0);

    // An unrelated modal must not let wheel events mutate the deck/sidebar
    // selection behind it.
    app.selected_instrument = 1;
    app.dialog = Some(Dialog::Message {
        title: "Blocking".into(),
        lines: vec!["modal".into()],
        error: false,
    });
    app.handle_mouse(
        loomtrak::ui::layout::DECK_ORDER_X + 10,
        loomtrak::ui::layout::DECK_ORDER_Y + 10,
        false,
        false,
        Some((0.0, -1.0)),
    );
    assert_eq!(app.selected_order, 0);
    app.handle_mouse(
        loomtrak::ui::layout::SIDEBAR_X + 10,
        loomtrak::ui::layout::SIDEBAR_INSTRUMENTS_Y + 10,
        false,
        false,
        Some((0.0, -1.0)),
    );
    assert_eq!(app.selected_instrument, 1);
}
