//! GUI entry point, argument parsing and the main event loop.

pub mod app;
pub mod context_help;
pub mod external_drop;
pub mod fb;
pub mod fx_assist;
pub mod icon;
pub mod input;
pub mod layout;
mod modifiers;
pub mod pattern_tools;
pub mod render;
pub mod settings;
pub mod sound_lab;
pub mod theme;
pub mod tutorial;
pub mod visualizer;

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use minifb::{
    InputCallback, Key, KeyRepeat, MouseButton, MouseMode, Scale, ScaleMode, Window, WindowOptions,
};

struct TextInputQueue(Arc<Mutex<Vec<char>>>);

impl InputCallback for TextInputQueue {
    fn add_char(&mut self, uni_char: u32) {
        if let Some(ch) = char::from_u32(uni_char) {
            if let Ok(mut q) = self.0.lock() {
                if q.len() < 256 {
                    q.push(ch);
                }
            }
        }
    }
}

use crate::audio;
use crate::engine::Engine;
use crate::midi;
use crate::model::Module;

use app::{App, ConfirmAction, Dialog, FileMode, Screen};
use fb::{Frame, SCREEN_H, SCREEN_W};

pub fn run_gui(args: Vec<String>) -> Result<(), String> {
    let mut screenshot: Option<PathBuf> = None;
    let mut screen_override: Option<Screen> = None;
    let mut mute_audio = false;
    let mut mute_midi = false;
    // Output device chosen on the command line; None follows the saved or
    // system default.
    let mut audio_device: Option<String> = None;
    let mut module_path: Option<PathBuf> = None;
    let mut dialog_override: Option<String> = None;
    let mut theme_override: Option<theme::Theme> = None;
    let mut integer_scale = false;
    let mut reduced_motion = false;
    // ARM64 Linux (e.g. Raspberry Pi OS) defaults to the 960x540 window to
    // reduce software-scaling load; pass --scale 2 on a FullHD display.
    // macOS sizes windows in points and applies the Retina backing scale
    // itself, so Scale::X1 already opens a crisp 960x540-point window
    // (1920x1080 pixels on Retina); Scale::X2 would ask for a 1920x1080
    // *point* window that macOS clamps to the screen.
    let mut initial_scale = if cfg!(any(
        target_os = "macos",
        all(target_os = "linux", target_arch = "aarch64")
    )) {
        Scale::X1
    } else {
        Scale::X2
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" => {
                i += 1;
                if i >= args.len() {
                    return Err("--screenshot needs a path argument".into());
                }
                screenshot = Some(PathBuf::from(&args[i]));
            }
            "--screen" => {
                i += 1;
                if i >= args.len() {
                    return Err(
                        "--screen needs a value (pattern|instrument|sample|orders|arranger|grid|jam|help|tutorial|vis)".into(),
                    );
                }
                screen_override = Some(parse_screen(&args[i])?);
            }
            "--mute-audio" => mute_audio = true,
            "--device" => {
                i += 1;
                if i >= args.len() {
                    return Err("--device needs an audio output device name".into());
                }
                audio_device = Some(args[i].clone());
            }
            "--no-midi" => mute_midi = true,
            "--integer-scale" => integer_scale = true,
            "--reduced-motion" => reduced_motion = true,
            "--scale" => {
                i += 1;
                if i >= args.len() {
                    return Err("--scale needs a value (1 or 2)".into());
                }
                initial_scale = match args[i].as_str() {
                    "1" | "x1" | "X1" => Scale::X1,
                    "2" | "x2" | "X2" => Scale::X2,
                    other => {
                        return Err(format!(
                            "unknown --scale value '{other}' (use 1 or 2; the window is freely resizable)"
                        ))
                    }
                };
            }
            "--dialog" => {
                i += 1;
                if i >= args.len() {
                    return Err(
                        "--dialog needs a value (open|save|project|export|import|message|confirm|prompt|fxassist|tools|soundlab|lanepicker|info|songlist|audio|notes|audiodevices|record|render|slice|sidkit|midi|analysis|route|routing|help|welcome|ai|aisettings)"
                            .into(),
                    );
                }
                dialog_override = Some(args[i].clone());
            }
            "--theme" => {
                i += 1;
                if i >= args.len() {
                    let names: Vec<&str> = theme::Theme::all().iter().map(|t| t.slug()).collect();
                    return Err(format!("--theme needs a value ({})", names.join(", ")));
                }
                theme_override = Some(theme::Theme::parse(&args[i]).ok_or_else(|| {
                    let names: Vec<&str> = theme::Theme::all().iter().map(|t| t.slug()).collect();
                    format!(
                        "unknown --theme value '{}' (use: {})",
                        args[i],
                        names.join(", ")
                    )
                })?);
            }
            "--help" | "-h" => {
                println!("usage: loomtrak [--screenshot FILE.ppm] [--screen NAME] [--dialog NAME] [--theme NAME] [--mute-audio] [--device NAME] [--no-midi] [--scale 1|2] [--integer-scale] [--reduced-motion] [FILE.xm|FILE.mod|FILE.s3m|FILE.it|FILE.sid|FILE.loomtrak]");
                return Ok(());
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown option {other} (try: loomtrak --help)"));
            }
            other => {
                if module_path.is_some() {
                    return Err("multiple module files given".into());
                }
                module_path = Some(PathBuf::from(other));
            }
        }
        i += 1;
    }

    let mut startup_message: Option<String> = None;
    let mut startup_import_notes: Vec<String> = Vec::new();
    let module: Module = if let Some(path) = &module_path {
        match crate::load_module_with_notes(path) {
            Ok((m, notes)) => {
                startup_import_notes = notes;
                m
            }
            Err(e) => {
                let msg = format!(
                    "Could not load {}: {e}. Loaded built-in demo instead.",
                    path.display()
                );
                eprintln!("loomtrak: {msg}");
                startup_message = Some(msg);
                app::startup_module()
            }
        }
    } else {
        app::startup_module()
    };

    let engine = Arc::new(Mutex::new(Engine::new(module, 44100)));

    let headless = screenshot.is_some();

    // Preferences from the previous run; explicit command-line options win.
    // Headless screenshots keep their deterministic defaults and never touch
    // the settings file.
    let settings = if headless {
        settings::Settings::default()
    } else {
        settings::Settings::load_default()
    };
    if !integer_scale {
        integer_scale = settings.integer_scale.unwrap_or(false);
    }
    if !reduced_motion {
        reduced_motion = settings.reduced_motion.unwrap_or(false);
    }
    if audio_device.is_none() {
        audio_device = settings.audio_device.clone();
    }
    // Interactive runs stream to the chosen (or default) output device and
    // rebuild the stream if it fails; screenshots and --mute-audio stay silent
    // and advance playback on the UI's silent clock.
    let audio = if mute_audio || headless {
        audio::Audio::muted(Arc::clone(&engine))
    } else {
        let audio = audio::Audio::start(Arc::clone(&engine), audio_device, settings.audio_buffer);
        if let Some(e) = audio.last_error() {
            eprintln!("loomtrak: audio output unavailable ({e}); running in silent clock mode");
        }
        audio
    };

    let mut app = App::new(
        Arc::clone(&engine),
        audio.is_live(),
        audio.label(),
        module_path.as_deref(),
    );
    app.audio = audio;
    app.import_notes = startup_import_notes;
    app.async_io = !headless;
    app.integer_scale = integer_scale;
    app.reduced_motion = reduced_motion;
    app.midi_record_offset_ms = settings.midi_latency_ms.unwrap_or(0).clamp(
        -app::App::MIDI_RECORD_OFFSET_LIMIT,
        app::App::MIDI_RECORD_OFFSET_LIMIT,
    );
    if !headless {
        app.settings_path = settings::Settings::default_path();
        app.input_audio_device = settings.input_audio_device.clone();
        app.show_welcome = settings.show_welcome.unwrap_or(true);
        app.check_updates_enabled = settings.check_updates.unwrap_or(true);
        app.last_update_check = settings.last_update_check;
        app.last_update_tag = settings.last_update_tag.clone();
        app.recent_projects = settings.recent_projects.clone();
        // Unsaved work from a session that did not end cleanly is offered back.
        // Per-PID filenames keep simultaneous instances from clobbering or
        // deleting each other's backups.
        app.autosave_path = crate::project::autosave_path_for_pid(std::process::id());
        let has_recovery = app.prompt_autosave_recovery();
        // On normal interactive launch (no song passed on CLI), integrate any
        // crash recovery banner straight into the Welcome dialog instead of
        // stacking two popups.
        if module_path.is_none() && (app.show_welcome || has_recovery) {
            app.dialog = Some(app::Dialog::Welcome);
        }
        if app.check_updates_enabled {
            app.maybe_auto_update_check();
        }
        // Start loopback-only live MCP bridge so `loomtrak mcp --live` can
        // drive this open GUI session with token authentication.
        if let Ok(bridge) = crate::mcp_bridge::start_bridge() {
            app.mcp_bridge = Some(bridge);
        }
        // Without a song on the command line, browsers open in the folder
        // used last time.
        if module_path.is_none() {
            if let Some(folder) = settings.last_folder.clone().filter(|p| p.is_dir()) {
                app.last_dir = folder;
            }
        }
    }
    if let Some(theme) = theme_override {
        app.theme = theme;
    }
    if screenshot.is_none() {
        // Interactive runs remember the last preset selected in the app.
        // Headless screenshots stay deterministic (Classic VGA unless
        // --theme is passed) and never touch the preference file.
        app.theme_config_path = theme::config_path();
        app.bookmarks = settings.bookmarks.clone();
        if theme_override.is_none() {
            if let Some(saved) = theme::load_saved() {
                app.theme = saved;
            }
        }
    }
    if let Some(scr) = screen_override {
        app.screen = scr;
    }
    if let Some(msg) = startup_message {
        app.set_status(msg);
    } else if let Some(path) = &module_path {
        let name = app.lock().module.name.clone();
        let folder = match app.song_folder_nav {
            Some((idx, total)) if total > 1 => format!(" ({}/{} in folder)", idx + 1, total),
            _ => String::new(),
        };
        let notes = if app.import_notes.is_empty() {
            String::new()
        } else {
            format!(
                " ({} import note(s) - Song Info NOTES)",
                app.import_notes.len()
            )
        };
        app.set_status(format!(
            "Loaded {}{}{}",
            if name.is_empty() {
                path.display().to_string()
            } else {
                name
            },
            notes,
            folder
        ));
    } else {
        app.set_status("Welcome to LoomTrak - press F1 for help, F5 to play");
    }
    app.screenshot_path = screenshot.clone();

    if let Some(dlg) = dialog_override {
        match dlg.as_str() {
            "open" => app.open_file_browser(FileMode::OpenModule),
            "save" => app.open_file_browser(FileMode::SaveModule),
            "project" => app.open_file_browser(FileMode::SaveProject),
            "export" => app.open_file_browser(FileMode::ExportWav),
            "import" => {
                app.screen = Screen::Instrument;
                app.open_file_browser(FileMode::ImportSample);
            }
            "message" => {
                app.dialog = Some(Dialog::Message {
                    title: "Example message".into(),
                    lines: vec![
                        "This is a modal message dialog.".into(),
                        "Press Enter, Space or click OK to close it.".into(),
                    ],
                    error: false,
                });
            }
            "confirm" => {
                app.dialog = Some(Dialog::Confirm {
                    title: "Confirm action".into(),
                    message: "Discard unsaved changes and continue?".into(),
                    action: ConfirmAction::NewModule,
                });
            }
            "prompt" => app.open_rename_module(),
            "info" | "songinfo" => app.open_song_info(),
            "songlist" | "songs" => app.open_song_list(),
            "audio" | "audiomonitor" | "monitor" => app.open_audio_monitor(),
            "audiodevices" | "devices" => app.open_audio_devices(),
            "record" | "audiorecord" | "recording" => {
                app.screen = Screen::Sample;
                app.open_audio_record();
            }
            "render" | "bounce" | "resample" => {
                app.screen = Screen::Sample;
                app.open_sample_render();
            }
            "slice" | "sampleslice" | "slice-sample" => {
                app.screen = Screen::Sample;
                app.open_sample_slice();
            }
            "sidkit" | "sid-kit" | "grid-sid" | "gridsid" => {
                app.screen = Screen::Grid;
                app.grid_setup_mode = true;
                app.open_grid_sid_picker();
            }
            "midi" | "midiexport" | "midi-export" => {
                app.screen = Screen::Orders;
                app.open_midi_export();
            }
            "route" | "routing" | "buses" | "automation" | "macros" => {
                app.open_routing();
                let tab = match dlg.as_str() {
                    "buses" => 1,
                    "automation" => 2,
                    "macros" => 3,
                    _ => 0,
                };
                if tab != 0 {
                    app.routing_tab(tab);
                }
            }
            "analysis" | "analyze" | "mixanalysis" | "mix-analysis" => {
                app.screen = Screen::Orders;
                app.open_mix_analysis();
            }
            "masterfx" | "master-fx" | "mfx" => app.execute_action(app::Action::OpenMasterFx),
            "notes" | "importnotes" => app.open_import_notes(),
            "tools" | "patterntools" => {
                app.screen = Screen::Pattern;
                app.open_pattern_tools();
            }
            "soundlab" | "sound-lab" | "sound" => {
                app.screen = Screen::Instrument;
                app.open_sound_lab();
            }
            "fxassist" | "fx" => {
                app.screen = Screen::Pattern;
                app.open_fx_assist();
                if let Some(Dialog::FxAssist(st)) = app.dialog.as_mut() {
                    if let Some(idx) = fx_assist::def_index("0") {
                        st.select_def(idx);
                    }
                }
            }
            "lanepicker" | "lane" => {
                app.screen = Screen::Arranger;
                app.open_lane_picker();
            }
            "help" | "contexthelp" | "context-help" => app.open_context_help(),
            "welcome" => app.open_welcome(),
            "ai" | "aiassist" | "ai-assist" => {
                if screenshot.is_some() {
                    app.ai_state.config = crate::ai_assist::AiConfig::default();
                    app.ai_state.configured = true;
                }
                app.ai_set_tab(app::AiTab::Chat);
                app.open_ai_assist();
            }
            "aisettings" | "ai-settings" => {
                if screenshot.is_some() {
                    app.ai_state.config = crate::ai_assist::AiConfig::default();
                    app.ai_state.configured = true;
                }
                app.ai_set_tab(app::AiTab::Settings);
                app.open_ai_assist();
            }
            other => return Err(format!("unknown --dialog value '{other}'")),
        }
    }

    if let Some(path) = screenshot {
        if app.screen == Screen::Visualizer || app.deck_spectrum {
            // Give the analyzer something to show: render a short burst of
            // the song so scopes, spectrum and vectorscope have signal.
            prime_visuals(&mut app);
        }
        let (frame, _spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        write_ppm(&path, &frame)?;
        println!(
            "Wrote screenshot {} ({}x{})",
            path.display(),
            SCREEN_W,
            SCREEN_H
        );
        return Ok(());
    }

    // minifb uses the initial window name as the Wayland app_id; use the
    // desktop-file basename there and set the full title immediately after.
    // The last window size is restored when it was saved.
    let default_scale = match initial_scale {
        Scale::X1 => 1,
        Scale::X2 => 2,
        _ => 1,
    };
    let default_window = (
        (SCREEN_W * default_scale) as u32,
        (SCREEN_H * default_scale) as u32,
    );
    let restored = settings.window_size_or((320, 180), default_window);
    let mut window = if restored != default_window {
        open_main_window(restored.0 as usize, restored.1 as usize, Scale::X1)?
    } else {
        open_main_window(SCREEN_W, SCREEN_H, initial_scale)?
    };
    let text_queue: Arc<Mutex<Vec<char>>> = Arc::new(Mutex::new(Vec::new()));
    window.set_input_callback(Box::new(TextInputQueue(Arc::clone(&text_queue))));
    app.text_callback_active = true;
    let mut external_drop = external_drop::ExternalDrop::new(&window);

    // MIDI keyboard input: connect all available input ports automatically.
    let startup_status = app.status_message().map(str::to_string);
    let (midi_tx, midi_rx) = std::sync::mpsc::channel();
    let mut midi_handle = if mute_midi {
        None
    } else {
        match midi::start_midi_input(midi_tx.clone()) {
            Ok(handle) => {
                if !handle.ports.is_empty() {
                    let names = handle.ports.join(", ");
                    eprintln!("loomtrak: MIDI input: {names}");
                    let mut msg = match startup_status {
                        Some(base) => format!("{base} | MIDI: {names}"),
                        None => format!("MIDI input: {names}"),
                    };
                    if !handle.launchkey_ports.is_empty() {
                        app.launchkey_connected = true;
                        msg.push_str(" | Launchkey ready");
                        eprintln!("loomtrak: Launchkey controls mapped");
                    }
                    app.set_status(msg);
                }
                Some(handle)
            }
            Err(e) => {
                eprintln!("loomtrak: MIDI input unavailable ({e})");
                None
            }
        }
    };

    let mut last_clock = Instant::now();
    let mut clock_carry = 0.0f64;
    let mut frame = Frame::new();
    let mut scaled_buf: Vec<u32> = Vec::new();
    let mut spots_buf: Vec<app::Hotspot> = Vec::with_capacity(256);
    let mut silent_buf: Vec<f32> = Vec::with_capacity(8192);
    // Dedicated UI-owned shadow engine: live audio telemetry arrives wait-free
    // via triple buffer so `update_visuals_from`, `render_scene_into`, and
    // `theme.apply_frame` never hold `Mutex<Engine>`.
    // `shadow_serial` is the edit serial of the module the shadow last copied;
    // the shadow is re-synced only when the engine's module really changed.
    let (mut render_eng, mut telemetry_rx, mut shadow_serial) = {
        let eng = app.lock();
        let serial = eng.module.edit_serial();
        (
            eng.make_render_shadow(),
            eng.take_telemetry_consumer(),
            serial,
        )
    };
    let mut prev_left_down = false;
    let mut prev_right_down = false;
    let mut midi_rescan_handled = false;
    // Idle-frame bookkeeping: the last presented size, mouse position and
    // whether the previous frame was animating (so the frame where playback
    // stops still gets drawn).
    let mut last_window_size = current_window_size(&window);
    let mut last_mouse = (-2, -2);
    let mut animating_last = true;

    let modifiers = modifiers::ModifierSampler::new();
    while !app.quit {
        // Watch the audio stream: a lost device is rebuilt with backoff while
        // playback continues on the silent clock.
        let mut audio_changed = false;
        app.autosave_tick();
        if let Some(event) = app.audio.poll() {
            audio_changed = true;
            match event {
                audio::AudioEvent::Lost(reason) => {
                    eprintln!("loomtrak: audio stream error ({reason}); rebuilding the stream");
                    app.set_status(format!(
                        "Audio output lost ({reason}) - retrying; playback continues silently"
                    ));
                }
                audio::AudioEvent::Recovered(label) => {
                    app.set_status(format!("Audio output: {label}"));
                }
            }
        }
        if audio_changed
            || app.audio_ok != app.audio.is_live()
            || matches!(
                app.dialog,
                Some(Dialog::AudioMonitor | Dialog::AudioDevices(_))
            )
        {
            app.sync_audio_state();
        }
        // minifb has no vetoable close callback, so a window-close request
        // flips `is_open()` to false. When the song has unsaved edits, handle
        // the request as a modal prompt and recreate the window so the prompt
        // is visible (the closed native window cannot be reused).
        if !window.is_open() {
            if !app.handle_window_close_request() {
                break;
            }
            let (px, py) = window.get_position();
            let (ww, wh) = current_window_size(&window);
            let mut new_window = if ww > 0 && wh > 0 {
                open_main_window(ww, wh, Scale::X1)?
            } else {
                open_main_window(SCREEN_W, SCREEN_H, initial_scale)?
            };
            new_window.set_position(px, py);
            new_window.set_input_callback(Box::new(TextInputQueue(Arc::clone(&text_queue))));
            let new_drop = external_drop::ExternalDrop::new(&new_window);
            external_drop = new_drop;
            window = new_window;
        }
        let dropped = external_drop.poll(&window);
        let had_drop = !dropped.is_empty();
        if had_drop {
            app.handle_dropped_files(dropped);
        }
        let mut keys = window.get_keys_pressed(KeyRepeat::No);
        let held = window.get_keys();
        keys.extend(app.poll_key_repeat(&held, Instant::now()));
        let (shift, ctrl) = modifiers.query(
            window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift),
            window.is_key_down(Key::LeftCtrl) || window.is_key_down(Key::RightCtrl),
        );
        let (ww, wh) = current_window_size(&window);
        let (raw_x, raw_y) = window
            .get_unscaled_mouse_pos(MouseMode::Pass)
            .unwrap_or((-1.0, -1.0));
        let (mx, my) = window_mouse_to_logical_mode(ww, wh, raw_x, raw_y, app.integer_scale);
        let down = window.get_mouse_down(MouseButton::Left);
        let right_down = window.get_mouse_down(MouseButton::Right);
        let scroll = window.get_scroll_wheel();
        let was_exporting = app.wav_export.is_some();

        let text_chars: Vec<char> = text_queue
            .lock()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default();
        let had_text = !text_chars.is_empty();
        if had_text && !ctrl {
            app.handle_text_chars(&text_chars);
        }
        app.handle_keys(&keys, shift, ctrl);
        let had_midi = app.poll_midi(&midi_rx);
        app.update_preview_hold(&held);
        app.update_fx_preview();
        app.update_pattern_preview();
        app.update_slice_preview();
        app.mouse_ctrl = ctrl;
        app.handle_mouse(mx, my, down, shift, scroll);
        app.handle_mouse_right(mx, my, right_down);
        app.update_playback_follow();
        app.poll_wav_export();
        let rec_changed = app.poll_recorder();
        let export_finished = was_exporting && app.wav_export.is_none();
        let io_changed = app.poll_background_io();
        let upd_changed = app.poll_update_events();
        let mcp_changed = app.poll_mcp_bridge();
        let ai_changed = app.poll_ai_assist();
        app.jam_poll_capture();
        let ui_mutated = audio_changed
            || io_changed
            || upd_changed
            || mcp_changed
            || ai_changed
            || app.ai_state.busy
            || app.ai_state.scanning
            || had_drop
            || had_midi
            || had_text
            || !keys.is_empty()
            || !held.is_empty()
            || down
            || prev_left_down
            || right_down
            || prev_right_down
            || scroll.is_some()
            || export_finished
            || rec_changed
            || midi_rescan_handled;
        prev_left_down = down;
        prev_right_down = right_down;
        midi_rescan_handled = false;
        if app.midi_rescan_requested {
            app.midi_rescan_requested = false;
            midi_rescan_handled = true;
            if mute_midi {
                app.set_status("MIDI is disabled (--no-midi)");
            } else {
                // Close old ports first (this also sends Launchkey DAW-off),
                // then connect all currently available MIDI inputs.
                midi_handle = None;
                while midi_rx.try_recv().is_ok() {}
                app.reset_midi_after_rescan();
                match midi::start_midi_input(midi_tx.clone()) {
                    Ok(handle) => {
                        if handle.ports.is_empty() {
                            eprintln!("loomtrak: MIDI rescan: no input devices found");
                            app.set_status("MIDI rescan: no input devices found");
                        } else {
                            let names = handle.ports.join(", ");
                            eprintln!("loomtrak: MIDI input: {names}");
                            let mut msg = format!("MIDI rescan: {names}");
                            if !handle.launchkey_ports.is_empty() {
                                app.launchkey_connected = true;
                                msg.push_str(" | Launchkey ready");
                                eprintln!("loomtrak: Launchkey controls mapped");
                            }
                            app.set_status(msg);
                        }
                        midi_handle = Some(handle);
                    }
                    Err(e) => {
                        eprintln!("loomtrak: MIDI rescan failed ({e})");
                        app.set_status(format!("MIDI rescan failed: {e}"));
                    }
                }
            }
        }
        if let Some(handle) = midi_handle.as_mut() {
            if handle.has_launchkey_output() {
                for message in app.launchkey_led_updates() {
                    handle.send_launchkey(&message);
                }
            }
        }

        // If no audio device is available, advance the engine with a wall-clock
        // driven silent render so playback, VU meters and scopes still work.
        if !app.audio_ok {
            let now = Instant::now();
            let dt = (now - last_clock).as_secs_f64().min(0.1);
            last_clock = now;
            let (rate, playing) = {
                let eng = app.lock();
                (eng.mix_rate, eng.playing)
            };
            if playing {
                clock_carry += dt * rate as f64;
                let frames = clock_carry.floor() as usize;
                clock_carry -= frames as f64;
                if frames > 0 {
                    let need = frames * 2;
                    if silent_buf.len() < need {
                        silent_buf.resize(need, 0.0);
                    }
                    let mut eng = app.lock();
                    let started = Instant::now();
                    eng.render(&mut silent_buf[..need]);
                    eng.note_render_time(started.elapsed(), frames);
                }
            } else {
                clock_carry = 0.0;
                // Keep the peak meter decaying when no audio callback is running.
                app.lock().idle_meter_tick();
            }
        }

        if ui_mutated {
            // Brief snapshot sync only on frames where UI input could have
            // altered `eng.module` or transport; released before rendering.
            // Sample PCM is shared (`Pcm`), and the module itself is copied
            // only when an edit actually happened since the last sync.
            let mut eng = app.lock();
            eng.publish_telemetry();
            let serial = eng.module.edit_serial();
            if serial != shadow_serial {
                render_eng.module = eng.module.clone().into();
                shadow_serial = serial;
            }
        }
        if let Some(rx) = telemetry_rx.as_mut() {
            rx.set_vis_wanted(app.screen == Screen::Visualizer || app.deck_spectrum);
            rx.apply_to(&mut render_eng);
        }
        // Skip rendering, the theme remap and the window upload on frames
        // where nothing on screen can change: an idle song, no previews and
        // no input. `window.update()` still drains events and rate-limits at
        // the display frame rate, so input is picked up immediately.
        let mouse_moved = (mx, my) != last_mouse;
        last_mouse = (mx, my);
        let animating = app.wav_export.is_some()
            || app.preview_active
            || app.sample_preview_active
            || app.pattern_preview_active
            || app.slice_preview.is_some()
            || app.fx_assist_preview_active
            || app.fx_assist_preview_deadline.is_some()
            || render_eng.is_animating()
            || app
                .status
                .as_ref()
                .is_some_and(|(_, t)| t.elapsed() < Duration::from_secs(4))
            || (!app.reduced_motion && title_marquee_active(&render_eng.module));
        let window_resized = (ww, wh) != last_window_size;
        last_window_size = (ww, wh);
        let redraw = ui_mutated || animating || animating_last || window_resized || mouse_moved;
        animating_last = animating;
        if !redraw {
            window.update();
            continue;
        }
        app.update_visuals_from(&render_eng);
        render::render_scene_into(&app, &render_eng, &mut frame, &mut spots_buf);
        // Apply the full-screen 518,400-pixel theme remap lock-free.
        app.theme.apply_frame(&mut frame.px);
        std::mem::swap(&mut app.hotspots, &mut spots_buf);

        if app.integer_scale && ww >= SCREEN_W && wh >= SCREEN_H {
            scale_frame_integer(&frame.px, &mut scaled_buf, ww, wh, app.theme.bg_color());
            window
                .update_with_buffer(&scaled_buf, ww, wh)
                .map_err(|e| format!("failed to present frame: {e}"))?;
        } else {
            window
                .update_with_buffer(&frame.px, SCREEN_W, SCREEN_H)
                .map_err(|e| format!("failed to present frame: {e}"))?;
        }
    }
    // Clean up live MCP discovery file and session autosave on exit.
    if let Some(mut bridge) = app.mcp_bridge.take() {
        bridge.shutdown();
    }
    app.autosave_finish();
    // Remember window size, the last used folder and display preferences.
    if !headless {
        if let Some(path) = settings::Settings::default_path() {
            let (ww, wh) = current_window_size(&window);
            settings::update(&path, |s| {
                if ww > 0 && wh > 0 {
                    s.window_size = Some((ww as u32, wh as u32));
                }
                s.last_folder = Some(app.last_dir.clone());
                s.integer_scale = Some(app.integer_scale);
                s.reduced_motion = Some(app.reduced_motion);
                s.show_welcome = Some(app.show_welcome);
                s.check_updates = Some(app.check_updates_enabled);
                s.last_update_check = app.last_update_check;
                s.last_update_tag = app.last_update_tag.clone();
                s.recent_projects = app.recent_projects.clone();
            });
        }
    }
    Ok(())
}

/// Whether the top-bar song title is wide enough to scroll as a marquee.
fn title_marquee_active(module: &Module) -> bool {
    let name: String = if !module.name.is_empty() {
        module.name.clone()
    } else if let Some(path) = &module.path {
        path.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "untitled".into())
    } else {
        "untitled".into()
    };
    let width = name.chars().count() as i32 * 8 + if module.modified { 8 } else { 0 };
    width > 200
}

/// Create the main window with LoomTrak's title, icon and frame rate. `width`
/// and `height` are the logical buffer size before `scale`; closing and
/// recreating a window passes the previous pixel size with `Scale::X1`.
fn open_main_window(width: usize, height: usize, scale: Scale) -> Result<Window, String> {
    let mut window = Window::new(
        "loomtrak",
        width,
        height,
        WindowOptions {
            resize: true,
            scale,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| format!("failed to open window: {e}"))?;
    window.set_title("LoomTrak - dual-engine retro tracker");
    #[cfg(target_os = "linux")]
    apply_x11_wm_class(&window);
    apply_window_icon(&mut window);
    window.set_target_fps(60);
    Ok(window)
}

/// Current size of the main window's content area in the coordinate space
/// minifb reports mouse positions in.
///
/// On macOS minifb caches the window size requested at creation and only
/// refreshes it when a live drag-resize ends (`viewDidEndLiveResize`).
/// AppKit clamps an oversized window to the screen at startup (zoom/full
/// screen resizes don't end a live resize either), so `Window::get_size()`
/// can stay stale while the visible content is a different size. Clicks are
/// mapped through that size, so they land away from the pointer until a
/// resize refreshes the cache. Querying AppKit's live content rect keeps the
/// mapping correct from the first frame.
fn current_window_size(window: &Window) -> (usize, usize) {
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn loomtrak_window_content_size(
                window: *mut std::ffi::c_void,
                width: *mut i32,
                height: *mut i32,
            );
        }
        let (mut w, mut h) = (0i32, 0i32);
        unsafe {
            loomtrak_window_content_size(window.get_window_handle(), &mut w, &mut h);
        }
        if w > 0 && h > 0 {
            return (w as usize, h as usize);
        }
    }
    window.get_size()
}

/// Set the X11 `WM_CLASS` property (instance `loomtrak`, class `LoomTrak`).
///
/// minifb leaves `WM_CLASS` empty on X11: desktop environments cannot match
/// the window to `loomtrak.desktop`/its icon, and tools such as `xdotool
/// --class` or `xwininfo` window listings see a window without a class. On
/// Wayland the initial window name (`loomtrak`) is used as the app_id instead,
/// so this only acts when the window really is an X11 window.
#[cfg(target_os = "linux")]
fn apply_x11_wm_class(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::CString;
    use x11_dl::xlib::{self, XClassHint, Xlib};

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let xid = match handle.as_raw() {
        RawWindowHandle::Xlib(h) => h.window,
        _ => return,
    };
    let Ok(lib) = Xlib::open() else {
        return;
    };
    unsafe {
        let display = (lib.XOpenDisplay)(std::ptr::null());
        if display.is_null() {
            return;
        }
        let instance = CString::new("loomtrak").unwrap();
        let class = CString::new("LoomTrak").unwrap();
        let mut hint = XClassHint {
            res_name: instance.as_ptr() as *mut _,
            res_class: class.as_ptr() as *mut _,
        };
        (lib.XSetClassHint)(display, xid, &mut hint);
        (lib.XSync)(display, xlib::False);
        (lib.XCloseDisplay)(display);
    }
}

/// Install the LoomTrak icon on the native window where the backend allows it.
///
/// minifb supports runtime icons on X11 only (`_NET_WM_ICON`). On Linux it
/// prefers its Wayland backend whenever a Wayland session is reachable, and
/// `set_icon` panics with `unimplemented!()` there; Wayland compositors take
/// the icon from the installed `loomtrak.desktop` + icon theme instead. The
/// window is created with app_id `loomtrak` for that lookup.
fn apply_window_icon(window: &mut Window) {
    #[cfg(target_os = "linux")]
    {
        if wayland_backend_reachable() {
            return;
        }
        match icon::x11_icon_buffer() {
            Ok(buffer) => match minifb::Icon::try_from(buffer.as_slice()) {
                Ok(icon) => window.set_icon(icon),
                Err(e) => eprintln!("loomtrak: warning: cannot build window icon: {e}"),
            },
            Err(e) => eprintln!("loomtrak: warning: cannot build window icon: {e}"),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
    }
}

#[cfg(target_os = "linux")]
fn wayland_backend_reachable() -> bool {
    if let Some(display) = std::env::var_os("WAYLAND_DISPLAY") {
        if !display.is_empty() {
            return true;
        }
    }
    // wayland-client's connect_to_env() defaults to `wayland-0` in
    // XDG_RUNTIME_DIR when WAYLAND_DISPLAY is unset.
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(|dir| PathBuf::from(dir).join("wayland-0").exists())
        .unwrap_or(false)
}

fn parse_screen(s: &str) -> Result<Screen, String> {
    match s.to_ascii_lowercase().as_str() {
        "pattern" | "pat" | "p" => Ok(Screen::Pattern),
        "instrument" | "inst" | "ins" | "i" => Ok(Screen::Instrument),
        "sample" | "smp" | "s" => Ok(Screen::Sample),
        "orders" | "order" | "ord" | "o" => Ok(Screen::Orders),
        "arranger" | "arrange" | "matrix" | "arr" | "m" => Ok(Screen::Arranger),
        "grid" | "g" | "beat" | "beatgrid" | "kitgrid" => Ok(Screen::Grid),
        "jam" | "j" => Ok(Screen::Jam),
        "help" | "h" => Ok(Screen::Help),
        "tutorial" | "guide" | "tour" | "t" => Ok(Screen::Tutorial),
        "vis" | "visualizer" | "visualiser" | "scopes" | "v" => Ok(Screen::Visualizer),
        other => Err(format!(
            "unknown screen '{other}' (pattern|instrument|sample|orders|arranger|grid|jam|help|tutorial|vis)"
        )),
    }
}

/// Play the first ~0.4 s of the song offline so screenshot captures of the
/// visualizer show live-looking scopes and a settled spectrum.
fn prime_visuals(app: &mut App) {
    {
        let mut eng = app.lock();
        eng.play_song(0, 0);
        let mut buf = vec![0.0f32; 512 * 2];
        let blocks = (eng.mix_rate as usize * 2 / 5) / 512;
        for _ in 0..blocks {
            eng.render(&mut buf);
        }
    }
    // Let bars rise and peak caps settle as they would on screen.
    for _ in 0..3 {
        app.update_visuals();
    }
}

fn write_ppm(path: &PathBuf, frame: &Frame) -> Result<(), String> {
    let mut file = std::fs::File::create(path)
        .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
    write!(file, "P6\n{} {}\n255\n", SCREEN_W, SCREEN_H).map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(SCREEN_W * SCREEN_H * 3);
    for &p in &frame.px {
        buf.push(((p >> 16) & 0xFF) as u8);
        buf.push(((p >> 8) & 0xFF) as u8);
        buf.push((p & 0xFF) as u8);
    }
    file.write_all(&buf).map_err(|e| e.to_string())?;
    Ok(())
}

/// Upscale the logical 960x540 framebuffer using crisp nearest-neighbor
/// integer magnification inside themed letterbox borders. Returns
/// `(scale, off_x, off_y)`.
pub fn scale_frame_integer(
    src: &[u32],
    dst: &mut Vec<u32>,
    win_w: usize,
    win_h: usize,
    bg: u32,
) -> (usize, usize, usize) {
    let k = (win_w / SCREEN_W).min(win_h / SCREEN_H).max(1);
    let content_w = SCREEN_W * k;
    let content_h = SCREEN_H * k;
    let off_x = (win_w.saturating_sub(content_w)) / 2;
    let off_y = (win_h.saturating_sub(content_h)) / 2;
    let total = win_w.saturating_mul(win_h);
    if dst.len() != total {
        dst.resize(total, bg);
    }
    dst.fill(bg);
    if k == 1 {
        for sy in 0..SCREEN_H.min(win_h.saturating_sub(off_y)) {
            let srow = sy * SCREEN_W;
            let drow = (off_y + sy) * win_w + off_x;
            let copy_w = SCREEN_W.min(win_w.saturating_sub(off_x));
            dst[drow..drow + copy_w].copy_from_slice(&src[srow..srow + copy_w]);
        }
        return (1, off_x, off_y);
    }
    for sy in 0..SCREEN_H {
        let srow = sy * SCREEN_W;
        let dy0 = off_y + sy * k;
        let first_dst = dy0 * win_w + off_x;
        for sx in 0..SCREEN_W {
            let px = src[srow + sx];
            let dx = first_dst + sx * k;
            dst[dx..dx + k].fill(px);
        }
        for r in 1..k {
            let dst_row = (dy0 + r) * win_w + off_x;
            dst.copy_within(first_dst..first_dst + content_w, dst_row);
        }
    }
    (k, off_x, off_y)
}

/// Map raw window pixel coordinates into the logical 960x540 canvas, matching
/// minifb's `ScaleMode::AspectRatioStretch` letterbox geometry.
pub fn window_mouse_to_logical(
    win_w: usize,
    win_h: usize,
    mouse_x: f32,
    mouse_y: f32,
) -> (i32, i32) {
    window_mouse_to_logical_mode(win_w, win_h, mouse_x, mouse_y, false)
}

/// Like [`window_mouse_to_logical`], optionally matching integer nearest-neighbor
/// letterboxing when `integer_scale` is enabled.
pub fn window_mouse_to_logical_mode(
    win_w: usize,
    win_h: usize,
    mouse_x: f32,
    mouse_y: f32,
    integer_scale: bool,
) -> (i32, i32) {
    if win_w == 0 || win_h == 0 || !mouse_x.is_finite() || !mouse_y.is_finite() {
        return (-1, -1);
    }
    let scale = if integer_scale && win_w >= SCREEN_W && win_h >= SCREEN_H {
        (win_w / SCREEN_W).min(win_h / SCREEN_H).max(1) as f32
    } else {
        (win_w as f32 / SCREEN_W as f32).min(win_h as f32 / SCREEN_H as f32)
    };
    if !scale.is_finite() || scale <= 0.0 {
        return (-1, -1);
    }
    let content_w = SCREEN_W as f32 * scale;
    let content_h = SCREEN_H as f32 * scale;
    let off_x = (win_w as f32 - content_w) / 2.0;
    let off_y = (win_h as f32 - content_h) / 2.0;
    let lx = (mouse_x - off_x) / scale;
    let ly = (mouse_y - off_y) / scale;
    if lx >= 0.0 && ly >= 0.0 && lx < SCREEN_W as f32 && ly < SCREEN_H as f32 {
        (lx.floor() as i32, ly.floor() as i32)
    } else {
        (-1, -1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_mapping_handles_default_and_letterboxed_windows() {
        // Default 2x window (1920x1080): logical coords are half of raw pixels.
        assert_eq!(window_mouse_to_logical(1920, 1080, 100.0, 60.0), (50, 30));
        assert_eq!(window_mouse_to_logical(1920, 1080, 0.0, 0.0), (0, 0));
        assert_eq!(
            window_mouse_to_logical(1920, 1080, 1919.0, 1079.0),
            (959, 539)
        );
        // Wider than 16:9 -> pillarboxed at left/right.
        assert_eq!(window_mouse_to_logical(2400, 1080, 240.0, 0.0), (0, 0));
        assert_eq!(window_mouse_to_logical(2400, 1080, 100.0, 100.0), (-1, -1));
        assert_eq!(
            window_mouse_to_logical(2400, 1080, 2159.0, 540.0),
            (959, 270)
        );
        assert_eq!(window_mouse_to_logical(2400, 1080, 2200.0, 540.0), (-1, -1));
        // Taller than 16:9 -> letterboxed at top/bottom.
        assert_eq!(window_mouse_to_logical(1920, 1200, 100.0, 59.0), (-1, -1));
        assert_eq!(window_mouse_to_logical(1920, 1200, 100.0, 60.0), (50, 0));
        assert_eq!(window_mouse_to_logical(1920, 1200, 100.0, 120.0), (50, 30));
        // 1x window.
        assert_eq!(window_mouse_to_logical(960, 540, 639.0, 539.0), (639, 539));
        // Degenerate size.
        assert_eq!(window_mouse_to_logical(0, 0, 1.0, 1.0), (-1, -1));
    }

    #[test]
    fn integer_scaling_centers_crisp_buffer_and_matches_mouse_mapping() {
        let mut src = vec![0x000011u32; SCREEN_W * SCREEN_H];
        src[0] = 0xFF00AA;
        src[SCREEN_W * SCREEN_H - 1] = 0x00FF55;
        let mut dst = Vec::new();
        // 2560x1440 -> integer 2x (1920x1080) centered at (320, 180).
        let (k, off_x, off_y) = scale_frame_integer(&src, &mut dst, 2560, 1440, 0x123456);
        assert_eq!((k, off_x, off_y), (2, 320, 180));
        assert_eq!(dst[0], 0x123456); // border uses themed bg
        assert_eq!(dst[180 * 2560 + 320], 0xFF00AA);
        assert_eq!(dst[181 * 2560 + 321], 0xFF00AA);
        assert_eq!(dst[(180 + 1079) * 2560 + (320 + 1919)], 0x00FF55);
        assert_eq!(
            window_mouse_to_logical_mode(2560, 1440, 319.0, 180.0, true),
            (-1, -1)
        );
        assert_eq!(
            window_mouse_to_logical_mode(2560, 1440, 320.0, 180.0, true),
            (0, 0)
        );
        assert_eq!(
            window_mouse_to_logical_mode(2560, 1440, 320.0 + 1919.0, 180.0 + 1079.0, true),
            (959, 539)
        );
    }
}
