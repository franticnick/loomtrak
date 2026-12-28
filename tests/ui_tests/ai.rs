//! AI Assist chat, settings and file-write confirmation UI.

use super::*;

#[test]
fn ai_assist_accepts_text_callback_input_in_chat_and_settings() {
    let mut app = make_app(build_demo_song());
    app.text_callback_active = true;
    app.open_ai_assist();

    let chars: Vec<char> = "Hi AI 126".chars().collect();
    app.handle_text_chars(&chars);
    assert_eq!(app.ai_state.prompt, "Hi AI 126");

    app.handle_keys(&[Key::Backspace], false, false);
    assert_eq!(app.ai_state.prompt, "Hi AI 12");

    // Settings tab fields (Base URL / Model / API Key) also receive text input.
    app.ai_set_tab(loomtrak::ui::app::AiTab::Settings);
    app.ai_state.config.base_url.clear();
    let url_chars: Vec<char> = "http://localhost:11434/v1".chars().collect();
    app.handle_text_chars(&url_chars);
    assert_eq!(app.ai_state.config.base_url, "http://localhost:11434/v1");
}

#[test]
fn ai_assist_dialog_is_draggable_and_clamped() {
    let mut app = make_app(build_demo_song());
    app.open_ai_assist();
    let (wx, wy, ww, wh) = app.ai_state.modal_rect();
    // Grab the title bar and drag toward the top-left corner.
    app.handle_mouse(wx + 40, wy + 8, true, false, None);
    assert!(app.ai_state.drag.is_some());
    app.handle_mouse(0, 0, true, false, None);
    let (nx, ny, _, _) = app.ai_state.modal_rect();
    assert_eq!((nx, ny), (0, 0));
    // Drag past bottom-right corner: stays clamped inside the viewport.
    app.handle_mouse(2000, 2000, true, false, None);
    let (cx, cy, _, _) = app.ai_state.modal_rect();
    assert_eq!((cx, cy), (960 - ww, 540 - wh));
    // Release stops dragging.
    app.handle_mouse(2000, 2000, false, false, None);
    assert!(app.ai_state.drag.is_none());
}

#[test]
fn ai_assist_supports_arrow_keys_home_end_delete_and_history() {
    let mut app = make_app(build_demo_song());
    app.text_callback_active = true;
    app.open_ai_assist();

    app.handle_text_chars(&"helo world".chars().collect::<Vec<_>>());
    // Move left to insert missing 'l' inside "helo".
    app.handle_keys(
        &[Key::Home, Key::Right, Key::Right, Key::Right],
        false,
        false,
    );
    app.handle_text_chars(&['l']);
    assert_eq!(app.ai_state.prompt, "hello world");

    // End + Left + Delete removes 'd', Backspace removes 'l'.
    app.handle_keys(
        &[Key::End, Key::Left, Key::Delete, Key::Backspace],
        false,
        false,
    );
    assert_eq!(app.ai_state.prompt, "hello wor");

    // Up/Down prompt history recall.
    app.ai_state.history.push("first prompt".into());
    app.ai_state.history.push("second prompt".into());
    app.handle_keys(&[Key::Up], false, false);
    assert_eq!(app.ai_state.prompt, "second prompt");
    app.handle_keys(&[Key::Up], false, false);
    assert_eq!(app.ai_state.prompt, "first prompt");
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.ai_state.prompt, "second prompt");
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.ai_state.prompt, "");
}

#[test]
fn ai_assist_prompt_and_settings_click_positions_caret() {
    let mut app = make_app(build_demo_song());
    app.text_callback_active = true;
    app.open_ai_assist();
    app.ai_state.prompt = "hello world".into();
    app.ai_state.cursor = 11;

    // Click between characters in the prompt input bar to place the caret.
    let (ix, iy, _, _) = app.ai_state.prompt_input_rect();
    let click_col = |app: &mut App, col: i32| {
        let x = ix + 6 + col * 8 + 4;
        let y = iy + 10;
        app.handle_mouse(x, y, true, false, None);
        app.handle_mouse(x, y, false, false, None);
    };
    click_col(&mut app, 5);
    assert_eq!(app.ai_state.focus, AiField::Prompt);
    assert_eq!(app.ai_state.cursor, 5);
    // Clicking past the end of the text clamps to the end.
    click_col(&mut app, 40);
    assert_eq!(app.ai_state.cursor, 11);

    // A long prompt can be clicked inside its visible window too.
    let long: String = (0..100)
        .map(|i| char::from(b'a' + (i % 26) as u8))
        .collect();
    app.ai_state.prompt = long.clone();
    app.ai_state.cursor = 100;
    app.ai_state.text_scroll = 46; // visible window is chars 46..100 (55 cells)
    click_col(&mut app, 0);
    assert_eq!(app.ai_state.cursor, 46);
    // The visible window stays anchored so the next click maps to 56.
    assert_eq!(app.ai_state.text_scroll, 46);
    click_col(&mut app, 10);
    assert_eq!(app.ai_state.cursor, 56);

    // Settings fields place the caret under the click too.
    app.ai_set_tab(AiTab::Settings);
    app.ai_state.config.base_url = "http://localhost:11434/v1".into();
    app.ai_state.config.model = "llama3".into();
    app.ai_state.cursor = app.ai_state.config.base_url.chars().count();
    let (fx, fy, _, _) = app.ai_state.settings_field_rect(AiField::BaseUrl).unwrap();
    let y = fy + 9;
    app.handle_mouse(fx + 6 + 7 * 8 + 4, y, true, false, None);
    app.handle_mouse(fx + 6 + 7 * 8 + 4, y, false, false, None);
    assert_eq!(app.ai_state.focus, AiField::BaseUrl);
    assert_eq!(app.ai_state.cursor, 7);
    let (mx, my, _, _) = app.ai_state.settings_field_rect(AiField::Model).unwrap();
    app.handle_mouse(mx + 6 + 3 * 8 + 4, my + 9, true, false, None);
    app.handle_mouse(mx + 6 + 3 * 8 + 4, my + 9, false, false, None);
    assert_eq!(app.ai_state.focus, AiField::Model);
    assert_eq!(app.ai_state.cursor, 3);
}

#[test]
fn ai_settings_fields_share_prompt_editing_behavior() {
    let mut app = make_app(build_demo_song());
    app.text_callback_active = true;
    app.open_ai_assist();
    // Click the real SETTINGS tab hotspot.
    assert!(click_spot(&mut app, Action::AiTab(AiTab::Settings)));
    assert_eq!(app.ai_state.tab, AiTab::Settings);
    assert_eq!(app.ai_state.focus, AiField::BaseUrl);

    // Click-to-caret + typing in Base URL.
    app.ai_state.config.base_url = "https://example.com/v1".into();
    app.ai_state.cursor = app.ai_state.config.base_url.chars().count();
    let (fx, fy, _, _) = app.ai_state.settings_field_rect(AiField::BaseUrl).unwrap();
    let cx = |col: i32| fx + 6 + col * 8 + 4;
    let cy = fy + 9;
    app.handle_mouse(cx(8), cy, true, false, None);
    app.handle_mouse(cx(8), cy, false, false, None);
    assert_eq!(app.ai_state.focus, AiField::BaseUrl);
    assert_eq!(app.ai_state.cursor, 8);
    app.handle_text_chars(&['X']);
    assert_eq!(app.ai_state.config.base_url, "https://Xexample.com/v1");
    assert_eq!(app.ai_state.cursor, 9);

    // Held Backspace repeats inside the Settings field just like the prompt.
    let t0 = Instant::now();
    assert!(app.poll_key_repeat(&[Key::Backspace], t0).is_empty());
    app.handle_keys(&[Key::Backspace], false, false);
    assert_eq!(app.ai_state.config.base_url, "https://example.com/v1");
    let rep = app.poll_key_repeat(&[Key::Backspace], t0 + Duration::from_millis(400));
    assert_eq!(rep, vec![Key::Backspace]);
    app.handle_keys(&rep, false, false);
    // The repeat deletes the character before the caret (the second slash).
    assert_eq!(app.ai_state.config.base_url, "https:/example.com/v1");
    assert!(app.poll_key_repeat(&[], t0).is_empty());

    // Model field: click, type, arrow/Home/End all edit the focused field.
    app.ai_state.config.model = "llama3".into();
    let (mx, my, _, _) = app.ai_state.settings_field_rect(AiField::Model).unwrap();
    app.handle_mouse(mx + 6 + 3 * 8 + 4, my + 9, true, false, None);
    app.handle_mouse(mx + 6 + 3 * 8 + 4, my + 9, false, false, None);
    assert_eq!(app.ai_state.focus, AiField::Model);
    assert_eq!(app.ai_state.cursor, 3);
    app.handle_text_chars(&['-']);
    assert_eq!(app.ai_state.config.model, "lla-ma3");
    app.handle_keys(&[Key::End], false, false);
    app.handle_text_chars(&['x']);
    assert_eq!(app.ai_state.config.model, "lla-ma3x");

    // API key field masks text and edits at the clicked caret too.
    app.ai_state.config.api_key.clear();
    let (kx, ky, _, _) = app.ai_state.settings_field_rect(AiField::ApiKey).unwrap();
    app.handle_mouse(kx + 6, ky + 9, true, false, None);
    app.handle_mouse(kx + 6, ky + 9, false, false, None);
    assert_eq!(app.ai_state.focus, AiField::ApiKey);
    app.handle_text_chars(&"secret".chars().collect::<Vec<_>>());
    assert_eq!(app.ai_state.config.api_key, "secret");
    app.handle_keys(&[Key::Home], false, false);
    app.handle_text_chars(&['X']);
    assert_eq!(app.ai_state.config.api_key, "Xsecret");
    let (vis, caret) = app.ai_state.text_window(AiField::ApiKey);
    assert_eq!(vis, "*******");
    assert_eq!(caret, 1);
}

#[test]
fn ai_assist_chat_log_scrolls_with_wheel_and_follows_bottom() {
    let mut app = make_app(build_demo_song());
    app.open_ai_assist();
    app.ai_state.log.clear();
    for i in 0..30 {
        app.ai_state.log.push(AiChatEntry {
            role: "YOU",
            text: format!("message {i}"),
        });
    }
    assert_eq!(ai_chat_lines(&app.ai_state).len(), 30);
    let visible = AI_LOG_VISIBLE;
    let max_scroll = 30 - visible;
    assert!(app.ai_state.log_follow);

    // Wheel up over the dialog scrolls the chat log away from the bottom.
    let (lx, ly, lw, lh) = app.ai_state.chat_log_rect();
    let wheel = |app: &mut App, sy: f32| {
        app.handle_mouse(lx + lw / 2, ly + lh / 2, false, false, Some((0.0, sy)));
    };
    wheel(&mut app, 1.0);
    assert!(!app.ai_state.log_follow);
    assert_eq!(app.ai_state.scroll, max_scroll.saturating_sub(3));
    wheel(&mut app, 1.0);
    assert_eq!(app.ai_state.scroll, max_scroll.saturating_sub(6));
    // New lines arriving while scrolled up do not move the viewport anchor.
    app.ai_state.log.push(AiChatEntry {
        role: "AI",
        text: "late reply".into(),
    });
    assert_eq!(app.ai_state.scroll, max_scroll.saturating_sub(6));
    assert!(!app.ai_state.log_follow);

    // Wheel down returns to the bottom and re-enables follow mode.
    for _ in 0..10 {
        wheel(&mut app, -1.0);
    }
    assert!(app.ai_state.log_follow);
    assert_eq!(app.ai_state.scroll, 31 - visible);
    // Scrolling up clamps at the oldest line.
    for _ in 0..20 {
        wheel(&mut app, 1.0);
    }
    assert_eq!(app.ai_state.scroll, 0);
    // The vertical scrollbar accepts click/drag jumps to track positions.
    let (sx, sy, sw, sh) = app.ai_state.chat_scrollbar_rect();
    let cx = sx + sw / 2;
    app.handle_mouse(cx, sy + 1, true, false, None);
    assert_eq!(app.ai_state.scroll, 0);
    assert!(!app.ai_state.log_follow);
    app.handle_mouse(cx, sy + sh - 1, true, false, None);
    assert!(app.ai_state.log_follow);
    assert_eq!(app.ai_state.scroll, 31 - visible);
    app.handle_mouse(cx, sy + sh - 1, false, false, None);
    assert!(!app.ai_state.log_scroll_drag);
    // Clearing the chat resets follow mode.
    app.ai_clear_chat();
    assert!(app.ai_state.log_follow);
    assert_eq!(app.ai_state.scroll, 0);
}

#[test]
fn ai_prompt_deletes_continuously_while_key_held() {
    let mut app = make_app(build_demo_song());
    app.text_callback_active = true;
    app.open_ai_assist();
    app.ai_state.prompt = "hello world".into();
    app.ai_state.cursor = 11;
    let t0 = Instant::now();

    // First press still comes from the normal key event; polling arms repeat.
    assert!(app.poll_key_repeat(&[Key::Backspace], t0).is_empty());
    app.handle_keys(&[Key::Backspace], false, false);
    assert_eq!(app.ai_state.prompt, "hello worl");
    // No repeat before the initial hold delay.
    assert!(app
        .poll_key_repeat(&[Key::Backspace], t0 + Duration::from_millis(399))
        .is_empty());
    // At 400ms the held key repeats and deletes another character.
    let rep = app.poll_key_repeat(&[Key::Backspace], t0 + Duration::from_millis(400));
    assert_eq!(rep, vec![Key::Backspace]);
    app.handle_keys(&rep, false, false);
    assert_eq!(app.ai_state.prompt, "hello wor");
    // Next repeat after the 45ms interval.
    assert!(app
        .poll_key_repeat(&[Key::Backspace], t0 + Duration::from_millis(440))
        .is_empty());
    let rep = app.poll_key_repeat(&[Key::Backspace], t0 + Duration::from_millis(445));
    assert_eq!(rep, vec![Key::Backspace]);
    app.handle_keys(&rep, false, false);
    assert_eq!(app.ai_state.prompt, "hello wo");

    // Releasing stops repeats and re-arms the initial delay on the next hold.
    assert!(app
        .poll_key_repeat(&[], t0 + Duration::from_millis(500))
        .is_empty());
    assert!(app
        .poll_key_repeat(&[Key::Backspace], t0 + Duration::from_millis(510))
        .is_empty());
    assert!(app
        .poll_key_repeat(&[Key::Backspace], t0 + Duration::from_millis(900))
        .is_empty());
    assert_eq!(
        app.poll_key_repeat(&[Key::Backspace], t0 + Duration::from_millis(910)),
        vec![Key::Backspace]
    );

    // Delete and cursor movement repeat as well.
    app.ai_state.prompt = "abcdef".into();
    app.ai_state.cursor = 1;
    assert!(app.poll_key_repeat(&[], t0).is_empty());
    assert!(app.poll_key_repeat(&[Key::Delete], t0).is_empty());
    assert_eq!(
        app.poll_key_repeat(&[Key::Delete], t0 + Duration::from_millis(400)),
        vec![Key::Delete]
    );
    app.handle_keys(&[Key::Delete], false, false);
    assert_eq!(app.ai_state.prompt, "acdef");
    assert!(app.poll_key_repeat(&[], t0).is_empty());
    assert!(app.poll_key_repeat(&[Key::Right], t0).is_empty());
    assert_eq!(
        app.poll_key_repeat(&[Key::Right], t0 + Duration::from_millis(400)),
        vec![Key::Right]
    );
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(app.ai_state.cursor, 2);

    // Repeats stop once the AI dialog is closed.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(app
        .poll_key_repeat(&[Key::Backspace], t0 + Duration::from_millis(2000))
        .is_empty());
}

#[test]
fn ai_file_write_confirmation_requires_explicit_allow_or_deny() {
    let mut app = make_app(build_demo_song());
    app.open_ai_assist();
    let request = loomtrak::ai_assist::AiFileWrite {
        tool: "export_wav".into(),
        action: "Export WAV".into(),
        path: "/tmp/ai-out.wav".into(),
    };
    let arm = |app: &mut App| {
        let (tx, rx) = std::sync::mpsc::channel();
        app.ai_state.pending_write = Some(AiPendingWrite {
            request: request.clone(),
            reply: tx,
        });
        rx
    };

    // Enter allows the pending write and resolves the worker channel.
    let rx = arm(&mut app);
    app.handle_keys(&[Key::Enter], false, false);
    assert!(rx.try_recv().unwrap());
    assert!(app.ai_state.pending_write.is_none());
    assert!(matches!(app.dialog, Some(Dialog::AiAssist)));

    // Esc denies the write instead of closing the dialog.
    let rx = arm(&mut app);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(!rx.try_recv().unwrap());
    assert!(app.ai_state.pending_write.is_none());
    assert!(matches!(app.dialog, Some(Dialog::AiAssist)));

    // Other keys are ignored while the prompt is open.
    let rx = arm(&mut app);
    app.handle_keys(&[Key::Tab, Key::X], false, false);
    assert_eq!(app.ai_state.prompt, "");
    assert!(app.ai_state.pending_write.is_some());
    assert!(click_spot(&mut app, Action::AiWriteDeny));
    assert!(!rx.try_recv().unwrap());
    assert!(app.ai_state.pending_write.is_none());

    // Clicks on underlying controls (e.g. CLOSE) are ignored until answered;
    // the overlay ALLOW button approves the write.
    let rx = arm(&mut app);
    assert!(click_spot(&mut app, Action::AiClose));
    assert!(app.ai_state.pending_write.is_some());
    assert!(matches!(app.dialog, Some(Dialog::AiAssist)));
    assert!(click_spot(&mut app, Action::AiWriteAllow));
    assert!(rx.try_recv().unwrap());
    assert!(app.ai_state.pending_write.is_none());

    // Without a pending write, Esc still closes the dialog normally.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}
