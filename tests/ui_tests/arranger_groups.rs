//! Arranger lanes, deck orders, channel groups and instrument groups.

use super::*;

#[test]
fn deck_order_panel_quick_controls_work_on_pattern_screen() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;
    let start_orders = app.lock().module.orders.len();
    let start_patterns = app.lock().module.patterns.len();
    assert_eq!(app.selected_order, 0);

    // + inserts a copy of the selected order right after it.
    assert!(click_spot(&mut app, Action::OrderAdd));
    assert_eq!(app.lock().module.orders.len(), start_orders + 1);
    assert_eq!(app.selected_order, 1);

    // P-/P+ reassign the selected order's pattern.
    let orig_pat = app.lock().module.orders[1];
    assert!(click_spot(&mut app, Action::OrderPatternInc));
    let inc_pat = app.lock().module.orders[1];
    assert_ne!(inc_pat, orig_pat);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains(&format!("Order 01 assigned pattern {:02X}", inc_pat)));
    assert!(click_spot(&mut app, Action::OrderPatternDec));
    assert_eq!(app.lock().module.orders[1], orig_pat);

    // N creates a new empty pattern and inserts an order pointing at it.
    assert!(click_spot(&mut app, Action::NewPattern));
    assert_eq!(app.lock().module.patterns.len(), start_patterns + 1);
    assert_eq!(app.lock().module.orders.len(), start_orders + 2);
    assert_eq!(app.selected_order, 2);
    assert_eq!(app.lock().module.orders[2] as usize, start_patterns);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Created pattern"));

    // - removes the selected order.
    assert!(click_spot(&mut app, Action::OrderRemove));
    assert_eq!(app.lock().module.orders.len(), start_orders + 1);
}

#[test]
fn orders_and_song_settings_actions() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Orders;
    let start_orders = app.lock().module.orders.len();
    app.execute_action(Action::OrderAdd);
    assert_eq!(app.lock().module.orders.len(), start_orders + 1);
    assert_eq!(app.selected_order, 1);
    let old_pat = app.lock().module.orders[1];
    app.execute_action(Action::OrderPatternInc);
    assert_ne!(app.lock().module.orders[1], old_pat);
    app.execute_action(Action::OrderPatternDec);
    assert_eq!(app.lock().module.orders[1], old_pat);
    app.execute_action(Action::OrderRemove);
    assert_eq!(app.lock().module.orders.len(), start_orders);
    // Move the selected order (index 1) up, then back down.
    let orders_before = app.lock().module.orders.clone();
    assert_eq!(app.selected_order, 1);
    app.execute_action(Action::OrderMoveUp);
    assert_eq!(app.selected_order, 0);
    assert_eq!(app.lock().module.orders[0], orders_before[1]);
    assert_eq!(app.lock().module.orders[1], orders_before[0]);
    app.execute_action(Action::OrderMoveDown);
    assert_eq!(app.selected_order, 1);
    assert_eq!(app.lock().module.orders, orders_before);

    let bpm = app.lock().module.bpm;
    app.execute_action(Action::BpmInc);
    assert_eq!(app.lock().module.bpm, bpm + 1);
    app.execute_action(Action::BpmDec);
    assert_eq!(app.lock().module.bpm, bpm);
    let speed = app.lock().module.speed;
    app.execute_action(Action::SpeedDec);
    assert_eq!(app.lock().module.speed, speed - 1);
    app.execute_action(Action::SpeedInc);

    // Add a new pattern; should append an order pointing to it.
    let pats = app.lock().module.patterns.len();
    let orders = app.lock().module.orders.len();
    app.execute_action(Action::NewPattern);
    assert_eq!(app.lock().module.patterns.len(), pats + 1);
    assert_eq!(app.lock().module.orders.len(), orders + 1);
    assert_eq!(app.lock().module.orders[app.selected_order] as usize, pats);

    // Rows stepper changes selected pattern's row count by 4.
    let before_rows = app.lock().module.patterns[pats].rows;
    app.execute_action(Action::RowsInc);
    assert_eq!(app.lock().module.patterns[pats].rows, before_rows + 4);
    app.execute_action(Action::RowsDec);
    assert_eq!(app.lock().module.patterns[pats].rows, before_rows);

    // Toggle frequency table.
    let lin = app.lock().module.linear();
    app.execute_action(Action::ToggleLinear);
    assert_eq!(app.lock().module.linear(), !lin);
    app.execute_action(Action::ToggleLinear);

    // Changing channels resizes all patterns.
    let channels_before = app.lock().module.channels;
    app.execute_action(Action::ChanInc);
    let eng = app.lock();
    assert_eq!(eng.module.channels, channels_before + 1);
    assert_eq!(
        eng.module.patterns[0].cells.len(),
        eng.module.patterns[0].rows * (channels_before + 1)
    );
}

#[test]
fn arranger_lane_picker_playback_materialize_and_project_roundtrip() {
    let mut m = Module::new(4);
    m.patterns[0].resize_rows(4, 4);
    m.patterns.push(Pattern::new(4, 4));
    m.orders = vec![0, 0];
    m.patterns[0].set(
        0,
        0,
        4,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        0,
        2,
        4,
        Cell {
            note: 40,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.patterns[1].set(
        0,
        2,
        4,
        Cell {
            note: 55,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.patterns[1].set(
        0,
        3,
        4,
        Cell {
            note: 60,
            instrument: 1,
            ..Cell::default()
        },
    );
    let mut app = make_app(m);
    app.screen = Screen::Arranger;
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
    assert!(frame.px.iter().any(|&p| p != 0));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::Tab(Screen::Arranger)));
    assert!(spots.iter().any(|h| h.action == Action::ArrangerPickLane));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::ArrangerMaterializeSlot));
    assert!(spots.iter().any(|h| h.action == Action::SaveProject));

    // Enter opens the lane picker; clicking pattern P01 assigns it to ch 3.
    app.select_arranger_cell(0, 2);
    app.handle_keys(&[Key::Enter], false, false);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::LanePicker(st)) if st.slot == 0 && st.ch == 2 && st.selected == 0
    ));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::LanePickChoose(3)));
    assert!(click_spot(&mut app, Action::LanePickChoose(3)));
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.lane_ref(0, 2), LaneRef::Pattern(1));

    // O toggles OFF; Delete restores Primary; O again leaves ch 4 silent.
    app.select_arranger_cell(0, 3);
    app.handle_keys(&[Key::O], false, false);
    assert_eq!(app.lock().module.lane_ref(0, 3), LaneRef::Off);
    app.handle_keys(&[Key::Delete], false, false);
    assert_eq!(app.lock().module.lane_ref(0, 3), LaneRef::Primary);
    app.handle_keys(&[Key::O], false, false);
    assert_eq!(app.lock().module.lane_ref(0, 3), LaneRef::Off);
    assert_eq!(app.lock().module.arranger_override_count(), 2);

    // Resolved playback uses the mixed lanes and mutes the OFF lane.
    app.execute_action(Action::PlaySong);
    {
        let eng = app.lock();
        assert_eq!(eng.channel_note(0), 49);
        assert_eq!(eng.channel_note(2), 55);
        assert_eq!(eng.channel_note(3), 0);
    }
    app.execute_action(Action::Stop);

    // Ctrl+Shift+S opens the project save dialog with a .loomtrak default.
    let dir = temp_dir("arranger");
    app.handle_keys(&[Key::S], true, true);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::SaveProject);
            assert!(st.filename.ends_with(".loomtrak"));
        }
        other => panic!("expected project save dialog, got {other:?}"),
    }
    app.dialog = None;
    // Ctrl+Shift+M jumps to the Arranger from another screen.
    app.screen = Screen::Pattern;
    app.handle_keys(&[Key::M], true, true);
    assert_eq!(app.screen, Screen::Arranger);

    // Native project save preserves the matrix non-destructively.
    let project_path = dir.join("mix.loomtrak");
    app.perform_save(project_path.clone(), FileMode::SaveProject);
    assert!(project_path.exists());
    // Quick save on a project path writes the native project again.
    app.set_arranger_lane(0, 1, LaneRef::Off);
    app.handle_keys(&[Key::S], false, true);
    let quick = loomtrak::load_module(&project_path).unwrap();
    assert_eq!(quick.lane_ref(0, 1), LaneRef::Off);
    app.set_arranger_lane(0, 1, LaneRef::Primary);
    app.perform_save(project_path.clone(), FileMode::SaveProject);
    let loaded = loomtrak::load_module(&project_path).unwrap();
    assert_eq!(loaded.lane_ref(0, 2), LaneRef::Pattern(1));
    assert_eq!(loaded.lane_ref(0, 3), LaneRef::Off);
    assert_eq!(loaded.lane_ref(0, 0), LaneRef::Primary);
    assert_eq!(loaded.orders, vec![0, 0]);

    // Save Project dialog appends .loomtrak and saves through file_confirm.
    app.last_dir = dir.clone();
    app.open_file_browser(FileMode::SaveProject);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::SaveProject);
            assert!(st.filename.ends_with(".loomtrak"));
        }
        other => panic!("expected project save dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    let ui_project = dir.join("untitled.loomtrak");
    assert!(ui_project.exists(), "missing {}", ui_project.display());
    assert_eq!(
        loomtrak::load_module(&ui_project).unwrap().lane_ref(0, 2),
        LaneRef::Pattern(1)
    );

    // Open dialog lists the project file.
    app.last_dir = dir.clone();
    app.open_file_browser(FileMode::OpenModule);
    match &app.dialog {
        Some(Dialog::File(st)) => assert!(st
            .entries
            .iter()
            .any(|e| e.name == "mix.loomtrak" && !e.is_dir)),
        other => panic!("expected file dialog, got {other:?}"),
    }
    app.dialog = None;

    // Materialize slot 0 into a new pattern: combines lanes into P02 and
    // clears that slot's overrides.
    app.select_arranger_cell(0, 0);
    app.execute_action(Action::ArrangerMaterializeSlot);
    {
        let eng = app.lock();
        assert_eq!(eng.module.orders[0], 2);
        assert_eq!(eng.module.patterns.len(), 3);
        assert_eq!(eng.module.lane_ref(0, 2), LaneRef::Primary);
        assert_eq!(eng.module.lane_ref(0, 3), LaneRef::Primary);
        assert!(!eng.module.has_arranger_overrides());
        let pat = &eng.module.patterns[2];
        assert_eq!(pat.get(0, 0, 4).note, 49);
        assert_eq!(pat.get(0, 2, 4).note, 55);
        assert_eq!(pat.get(0, 3, 4).note, 0);
    }

    // Saving XM flattens any active arranger overrides and reports it.
    app.set_arranger_lane(1, 3, LaneRef::Pattern(1));
    let xm_path = dir.join("flat.xm");
    app.perform_save(xm_path.clone(), FileMode::SaveModule);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("arranger flattened"));
    let flat = loomtrak::load_module(&xm_path).unwrap();
    assert!(flat.arranger.is_none());
    assert!(!flat.has_arranger_overrides());
    let slot1_pat = flat.pattern_for_order(1);
    let p = flat.pattern_at(slot1_pat).unwrap();
    assert_eq!(p.get(0, 0, 4).note, 49);
    assert_eq!(p.get(0, 3, 4).note, 60);

    // Slot add copies overrides after the current slot.
    app.set_arranger_lane(0, 1, LaneRef::Off);
    app.select_arranger_slot(0);
    app.execute_action(Action::OrderAdd);
    assert_eq!(app.lock().module.orders.len(), 3);
    assert_eq!(app.lock().module.lane_ref(1, 1), LaneRef::Off);
    assert_eq!(app.selected_order, 1);

    // Clicking an arranger cell selects it and opens the picker; Esc cancels.
    app.execute_action(Action::Tab(Screen::Arranger));
    app.scroll_channel = 0;
    app.selected_order = 0;
    app.cursor_channel = 0;
    let cx = ARR_GUTTER + ARR_CELL_W + 10;
    let cy = ARR_ROWS_Y + ARR_ROW_H + 5;
    app.handle_mouse(cx, cy, true, false, None);
    app.handle_mouse(cx, cy, false, false, None);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::LanePicker(st)) if st.slot == 1 && st.ch == 1
    ));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn engine_badge_and_expanded_deck_order_panel() {
    let mut m = build_demo_song();
    m.channels = 26;
    for pat in &mut m.patterns {
        pat.resize_channels(26, 7);
    }
    // Exercise the read-only MATRIX lane summary on order 0 (including token
    // packing/overflow when many channels have overrides).
    for ch in 0..m.channels {
        m.set_lane_ref(0, ch, LaneRef::Off);
    }
    let mut app = make_app(m);
    // Top-bar engine badge toggles XM linear <-> ProTracker Amiga.
    assert!(app.lock().module.linear());
    assert!(click_spot(&mut app, Action::ToggleLinear));
    assert!(!app.lock().module.linear());
    assert!(click_spot(&mut app, Action::ToggleLinear));
    assert!(app.lock().module.linear());

    // The deck CHANNELS panel is gone: the expanded ORDER panel stretches
    // across the freed space and exposes clickable order rows there instead.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(!app
        .hotspots
        .iter()
        .any(|h| matches!(h.action, Action::ChannelMute(_))));
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::OrderSelect(0) && h.x >= 432 && h.x < 682));
    // Wheel over the expanded ORDER area steps orders, not channel pages.
    app.selected_order = 0;
    app.select_order(0);
    app.handle_mouse(560, 60, false, false, Some((0.0, -1.0)));
    assert_eq!(app.ch_page, 0);
    assert_eq!(app.selected_order, 1);
}

#[test]
fn deck_order_lane_matrix_edits_patterns_and_scrolls_channels() {
    use loomtrak::ui::layout::{
        hscroll_thumb, DECK_ORDER_CELL_GAP, DECK_ORDER_CELL_W, DECK_ORDER_CELL_X,
        DECK_ORDER_HSCROLL_W, DECK_ORDER_HSCROLL_X, DECK_ORDER_HSCROLL_Y, DECK_ORDER_ROW_H,
        DECK_ORDER_VISIBLE_CHANNELS, DECK_ORDER_Y,
    };
    let mut m = build_demo_song();
    let old_ch = m.channels;
    m.channels = 12;
    for pat in &mut m.patterns {
        pat.resize_channels(12, old_ch);
    }
    let mut app = make_app(m);
    let cell_xy = |col: usize, row: usize| -> (i32, i32) {
        let pitch = DECK_ORDER_CELL_W + DECK_ORDER_CELL_GAP;
        (
            DECK_ORDER_CELL_X + col as i32 * pitch + DECK_ORDER_CELL_W / 2,
            DECK_ORDER_Y + row as i32 * DECK_ORDER_ROW_H + DECK_ORDER_ROW_H / 2,
        )
    };
    let left_click = |app: &mut App, x: i32, y: i32| {
        app.handle_mouse(x, y, true, false, None);
        app.handle_mouse(x, y, false, false, None);
    };
    let right_click = |app: &mut App, x: i32, y: i32| {
        app.handle_mouse_right(x, y, true);
        app.handle_mouse_right(x, y, false);
    };

    // Order 0 uses primary pattern P00. Left click increments to P01, right
    // click decrements back to the primary (canonical Primary), then wraps to
    // P03 backwards, and left click wraps forward to Primary again.
    let (x0, y0) = cell_xy(0, 0);
    left_click(&mut app, x0, y0);
    assert_eq!(app.lock().module.lane_ref(0, 0), LaneRef::Pattern(1));
    assert_eq!(app.selected_order, 0);
    assert_eq!(app.cursor_channel, 0);
    right_click(&mut app, x0, y0);
    assert_eq!(app.lock().module.lane_ref(0, 0), LaneRef::Primary);
    right_click(&mut app, x0, y0);
    assert_eq!(app.lock().module.lane_ref(0, 0), LaneRef::Pattern(3));
    left_click(&mut app, x0, y0);
    assert_eq!(app.lock().module.lane_ref(0, 0), LaneRef::Primary);

    // OFF enters the pattern cycle: left -> P00 (primary), right -> P03.
    app.set_arranger_lane(0, 1, LaneRef::Off);
    let (x1, y1) = cell_xy(1, 0);
    left_click(&mut app, x1, y1);
    assert_eq!(app.lock().module.lane_ref(0, 1), LaneRef::Primary);
    app.set_arranger_lane(0, 1, LaneRef::Off);
    right_click(&mut app, x1, y1);
    assert_eq!(app.lock().module.lane_ref(0, 1), LaneRef::Pattern(3));

    // Clicking a cell in another order selects that order and channel; order 1
    // primary is P01 -> left click gives P02 (override).
    let (x2, y2) = cell_xy(2, 1);
    left_click(&mut app, x2, y2);
    assert_eq!(app.selected_order, 1);
    assert_eq!(app.cursor_channel, 2);
    assert_eq!(app.lock().module.lane_ref(1, 2), LaneRef::Pattern(2));

    // Horizontal scrollbar: 12 channels > 6 visible. Click the track near its
    // right end to scroll; the leftmost visible cell now edits the scrolled
    // channel, not channel 0.
    assert_eq!(DECK_ORDER_VISIBLE_CHANNELS, 6);
    let vis = DECK_ORDER_VISIBLE_CHANNELS;
    let track_y = DECK_ORDER_HSCROLL_Y + 3;
    let right_end = DECK_ORDER_HSCROLL_X + DECK_ORDER_HSCROLL_W - 3;
    left_click(&mut app, right_end, track_y);
    assert!(app.deck_ch_scroll > 0);
    let scrolled = app.deck_ch_scroll;
    assert_eq!(scrolled, 12 - vis);
    app.select_order(0);
    let (x0, y0) = cell_xy(0, 0);
    left_click(&mut app, x0, y0);
    assert_eq!(app.lock().module.lane_ref(0, 0), LaneRef::Primary);
    assert_eq!(app.lock().module.lane_ref(0, scrolled), LaneRef::Pattern(1));

    // Drag the horizontal thumb back to the left end.
    let (tx, tw) = hscroll_thumb(
        DECK_ORDER_HSCROLL_X,
        DECK_ORDER_HSCROLL_W,
        12,
        vis,
        scrolled,
    );
    let thumb_y = DECK_ORDER_HSCROLL_Y + 2;
    app.handle_mouse(tx + tw / 2, thumb_y, true, false, None);
    app.handle_mouse(DECK_ORDER_HSCROLL_X + 1, thumb_y, true, false, None);
    app.handle_mouse(DECK_ORDER_HSCROLL_X + 1, thumb_y, false, false, None);
    assert_eq!(app.deck_ch_scroll, 0);

    // Lane edits are undoable like MATRIX lane changes.
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.lane_ref(0, scrolled), LaneRef::Primary);
}

#[test]
fn channel_groups_create_select_collapse_rename_remove_and_undo() {
    let mut m = Module::new(8);
    m.patterns[0] = Pattern::new(8, 8);
    m.patterns[0].set(
        0,
        2,
        8,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    app.cursor_channel = 1;
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 1,
        row: 3,
        ch: 3,
    });
    // Ctrl+G groups the selected contiguous channel range.
    app.handle_keys(&[Key::G], false, true);
    let (len, g) = {
        let eng = app.lock();
        (
            eng.module.channel_groups.len(),
            eng.module.channel_groups[0].clone(),
        )
    };
    assert_eq!(len, 1);
    assert_eq!(g.name, "GROUP 1");
    assert_eq!((g.start, g.count, g.collapsed), (1, 3, false));
    assert_eq!(app.selected_group, Some(0));
    assert!(app.pattern_sel.is_none());
    {
        let eng = app.lock();
        let lanes = eng.module.pattern_lanes();
        // Expanded groups own no lane column: the members sit next to each
        // other and the group name spans them in the banner above.
        assert_eq!(lanes[0], PatternLane::Channel(0));
        assert_eq!(lanes[1], PatternLane::Channel(1));
        assert_eq!(lanes[2], PatternLane::Channel(2));
        assert_eq!(lanes[3], PatternLane::Channel(3));
        assert_eq!(lanes[4], PatternLane::Channel(4));
        assert!(!lanes.contains(&PatternLane::Group(0)));
    }
    // Header exposes a select hotspot and an arrow toggle hotspot.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GroupSelect(0)));
    assert!(spots.iter().any(|h| h.action == Action::GroupToggle(0)));
    assert!(click_spot(&mut app, Action::GroupSelect(0)));
    assert_eq!(app.selected_group, Some(0));

    // Clicking the arrow collapses the group, moves the cursor out of the
    // hidden channels, and hides those channel lanes from clicks/navigation.
    assert!(click_spot(&mut app, Action::GroupToggle(0)));
    assert!(app.lock().module.channel_groups[0].collapsed);
    assert_eq!(app.cursor_channel, 4);
    {
        let eng = app.lock();
        let lanes = eng.module.pattern_lanes();
        assert!(lanes.contains(&PatternLane::Group(0)));
        assert!(!lanes.contains(&PatternLane::Channel(2)));
        assert!(!lanes.contains(&PatternLane::Channel(3)));
    }
    assert_eq!(
        app.lock().module.visible_pattern_channels(),
        vec![0, 4, 5, 6, 7]
    );
    // Clicking the group header lane rows does not edit or select a hidden channel.
    let group_slot = {
        let eng = app.lock();
        eng.module
            .pattern_lanes()
            .iter()
            .position(|l| *l == PatternLane::Group(0))
            .unwrap()
    };
    let gx = PAT_GUTTER + group_slot as i32 * PAT_CELL_W + PAT_CELL_W / 2;
    let gy = PAT_ROWS_Y + 5;
    app.handle_mouse(gx, gy, true, false, None);
    app.handle_mouse(gx, gy, false, false, None);
    assert_eq!(app.cursor_channel, 4);
    // Tab skips collapsed channels.
    app.handle_keys(&[Key::Tab], false, false);
    assert_eq!(app.cursor_channel, 5);

    // Selecting the header and pressing Enter expands the group again.
    assert!(click_spot(&mut app, Action::GroupSelect(0)));
    app.handle_keys(&[Key::Enter], false, false);
    assert!(!app.lock().module.channel_groups[0].collapsed);
    assert!(app
        .lock()
        .module
        .pattern_lanes()
        .contains(&PatternLane::Channel(2)));

    // R opens the rename prompt; committing updates the group name.
    assert!(click_spot(&mut app, Action::GroupSelect(0)));
    app.handle_keys(&[Key::R], false, false);
    match &app.dialog {
        Some(Dialog::Prompt {
            action: PromptAction::RenameGroup(0),
            ..
        }) => {}
        other => panic!("expected group rename prompt, got {other:?}"),
    }
    if let Some(Dialog::Prompt { value, .. }) = app.dialog.as_mut() {
        *value = "DRUMS".into();
    }
    app.commit_prompt();
    assert_eq!(app.lock().module.channel_groups[0].name, "DRUMS");
    assert_eq!(app.lock().module.patterns[0].get(0, 2, 8).note, 49);

    // Delete on the selected group header ungroups it without touching cells.
    app.selected_group = Some(0);
    app.handle_keys(&[Key::Delete], false, false);
    assert!(app.lock().module.channel_groups.is_empty());
    assert_eq!(app.lock().module.channels, 8);
    assert_eq!(app.lock().module.patterns[0].get(0, 2, 8).note, 49);
    assert!(app.selected_group.is_none());
    // Undo restores the removed group.
    app.handle_keys(&[Key::Z], false, true);
    assert_eq!(app.lock().module.channel_groups.len(), 1);
    assert_eq!(app.lock().module.channel_groups[0].name, "DRUMS");

    // Ctrl+Shift+G collapses the group under the cursor without selecting it.
    app.cursor_channel = 2;
    app.selected_group = None;
    app.handle_keys(&[Key::G], true, true);
    assert!(app.lock().module.channel_groups[0].collapsed);
    assert_eq!(app.cursor_channel, 4);

    // Reducing the channel count clamps stored channel-group ranges.
    app.adjust_song_param("channels", -5);
    {
        let eng = app.lock();
        assert_eq!(eng.module.channels, 3);
        assert_eq!(
            (
                eng.module.channel_groups[0].start,
                eng.module.channel_groups[0].count
            ),
            (1, 2)
        );
    }
}

#[test]
fn channel_groups_mark_expanded_members_and_show_banner_meter() {
    let mut m = Module::new(8);
    m.patterns[0] = Pattern::new(8, 8);
    m.channel_groups = vec![ChannelGroup {
        name: "DRUMS".into(),
        start: 1,
        count: 2,
        collapsed: false,
    }];
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    let px = |frame: &loomtrak::ui::fb::Frame, x: i32, y: i32| {
        frame.px[y as usize * SCREEN_W + x as usize]
    };
    let slot_x = |slot: i32| PAT_GUTTER + slot * PAT_CELL_W;

    // Stopped: expanded members have tinted channel headers and accent rails
    // bracketing the group, while ungrouped headers and inner gaps do not.
    let (stopped, stopped_spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let header_y = PAT_HEADER_Y + 2;
    let member_header = px(&stopped, slot_x(1) + 78, header_y);
    let ungrouped_header = px(&stopped, slot_x(3) + 78, header_y);
    assert_ne!(
        member_header, ungrouped_header,
        "grouped channel header should be visually marked"
    );
    let row_y = PAT_ROWS_Y + 21;
    let left_rail = px(&stopped, slot_x(1) - 2, row_y);
    let inner_gap = px(&stopped, slot_x(1) + PAT_CELL_W - 2, row_y);
    assert_ne!(
        left_rail, inner_gap,
        "group boundary rail should differ from an internal member gap"
    );
    // The expanded group exposes its select/fold hotspots on the spanning
    // banner (there is no group lane of its own) and owns no lane.
    assert!(stopped_spots
        .iter()
        .any(|h| h.action == Action::GroupSelect(0)));
    assert!(stopped_spots
        .iter()
        .any(|h| h.action == Action::GroupToggle(0)));
    {
        let eng = app.lock();
        let lanes = eng.module.pattern_lanes();
        assert!(!lanes.contains(&PatternLane::Group(0)));
        assert_eq!(lanes[1], PatternLane::Channel(1));
        assert_eq!(lanes[2], PatternLane::Channel(2));
    }
    let band_member = px(
        &stopped,
        slot_x(1) + 30,
        loomtrak::ui::layout::PAT_GROUP_Y + 5,
    );
    let band_ungrouped = px(
        &stopped,
        slot_x(0) + 30,
        loomtrak::ui::layout::PAT_GROUP_Y + 5,
    );
    assert_ne!(
        band_member, band_ungrouped,
        "group banner should span the member channels"
    );

    // Playing: aggregate group level lights the 5-segment meter in the banner.
    {
        let mut eng = app.lock();
        eng.playing = true;
        eng.vu_l[1] = 0.90;
        eng.vu_r[1] = 0.50;
    }
    let playing = {
        let eng = app.lock();
        render::render(&app, &eng).0
    };
    let count_color = |frame: &loomtrak::ui::fb::Frame, want: u32| -> usize {
        let mut n = 0;
        for y in PAT_GROUP_Y..PAT_GROUP_Y + PAT_GROUP_H {
            for x in slot_x(1)..slot_x(2) + PAT_CELL_W - 2 {
                if px(frame, x, y) == want {
                    n += 1;
                }
            }
        }
        n
    };
    assert_eq!(count_color(&stopped, LGREEN), 0);
    assert!(
        count_color(&playing, LGREEN) > 0,
        "meter should light green"
    );
    assert!(
        count_color(&playing, YELLOW) > 0,
        "meter should reach yellow"
    );
    assert!(
        count_color(&playing, LRED) > 0,
        "meter should reach red at 90%"
    );
}

#[test]
fn sidebar_instrument_drag_moves_between_groups_and_remaps_refs() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0))); // DRUMS I01-I04

    // New ungrouped instrument at slot I0A (index 9), referenced by a pattern
    // cell, to drag into the DRUMS group.
    app.new_instrument();
    assert_eq!(app.selected_instrument, 10);
    app.lock().module.instruments[9].name = "Lead".into();
    {
        let mut eng = app.lock();
        let chs = eng.module.channels;
        eng.module.patterns[0].set(
            0,
            0,
            chs,
            Cell {
                note: 49,
                instrument: 10,
                ..Cell::default()
            },
        );
    }
    assert_eq!(app.lock().module.grids[0].columns, vec![1, 2, 3, 4]);

    // Drag Lead onto the top half of I02 (index 1) -> insert before I02 in
    // DRUMS.
    let (sx, sy, sw, sh) = action_rect(&mut app, Action::InstrumentSelect(9));
    let (tx, ty, _, _) = action_rect(&mut app, Action::InstrumentSelect(1));
    app.handle_mouse(sx + sw / 2, sy + sh / 2, true, false, None);
    assert!(app.instrument_drag.is_some());
    app.handle_mouse(tx + 20, ty + 2, true, false, None);
    let drag = app.instrument_drag.expect("drag state");
    assert!(drag.active);
    let target = drag.target.expect("drop target");
    assert_eq!((target.insert_before, target.group), (1, Some(0)));
    app.handle_mouse(tx + 20, ty + 2, false, false, None);
    assert!(app.instrument_drag.is_none());
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.instruments[1].name, "Lead");
        assert_eq!(
            (
                m.instrument_groups[0].name.as_str(),
                m.instrument_groups[0].start,
                m.instrument_groups[0].count
            ),
            ("DRUMS", 0, 5)
        );
        assert_eq!(
            (m.instrument_groups[1].start, m.instrument_groups[1].count),
            (5, 3)
        );
        assert_eq!(m.patterns[0].get(0, 0, m.channels).instrument, 2);
        assert_eq!(m.grids[0].columns, vec![1, 3, 4, 5]);
    }
    assert_eq!(
        app.selected_instrument, 2,
        "selection follows the moved slot"
    );
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Moved I0A 'Lead' to I02 in group 'DRUMS'"));

    // Drag Lead from DRUMS onto the SYNTH group header (group 1).
    let (lx, ly, lw, lh) = action_rect(&mut app, Action::InstrumentSelect(1));
    let (gx, gy, gw, gh) = action_rect(&mut app, Action::InstrumentGroupSelect(1));
    app.handle_mouse(lx + lw / 2, ly + lh / 2, true, false, None);
    app.handle_mouse(gx + gw / 2, gy + gh / 2, true, false, None);
    let drag = app.instrument_drag.expect("drag state");
    assert!(drag.active);
    assert_eq!(drag.target.expect("target").group, Some(1));
    app.handle_mouse(gx + gw / 2, gy + gh / 2, false, false, None);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.instruments[7].name, "Lead");
        assert_eq!(
            (
                m.instrument_groups[0].start,
                m.instrument_groups[0].count,
                m.instrument_groups[1].start,
                m.instrument_groups[1].count
            ),
            (0, 4, 4, 4)
        );
        assert_eq!(m.patterns[0].get(0, 0, m.channels).instrument, 8);
        assert_eq!(m.grids[0].columns, vec![1, 2, 3, 4]);
    }
    assert_eq!(app.selected_instrument, 8);

    // Drag Lead out of SYNTH onto an ungrouped empty row (I0B index 10 top).
    let (lx, ly, lw, lh) = action_rect(&mut app, Action::InstrumentSelect(7));
    let (ux, uy, _, _) = action_rect(&mut app, Action::InstrumentSelect(10));
    app.handle_mouse(lx + lw / 2, ly + lh / 2, true, false, None);
    app.handle_mouse(ux + 20, uy + 2, true, false, None);
    app.handle_mouse(ux + 20, uy + 2, false, false, None);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.instruments[9].name, "Lead");
        assert_eq!(m.instrument_group_at(9), None);
        assert_eq!(
            (m.instrument_groups[0].count, m.instrument_groups[1].count),
            (4, 3)
        );
        assert_eq!(m.patterns[0].get(0, 0, m.channels).instrument, 10);
    }
    assert_eq!(app.selected_instrument, 10);

    // Undo/redo restore the full move (slots, groups, and references).
    app.handle_keys(&[Key::Z], false, true);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.instruments[7].name, "Lead");
        assert_eq!(m.instrument_groups[1].count, 4);
        assert_eq!(m.patterns[0].get(0, 0, m.channels).instrument, 8);
    }
    app.handle_keys(&[Key::Y], false, true);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.instruments[9].name, "Lead");
        assert_eq!(m.instrument_group_at(9), None);
        assert_eq!(m.patterns[0].get(0, 0, m.channels).instrument, 10);
    }
}

#[test]
fn instrument_groups_create_select_collapse_rename_remove_and_undo() {
    let mut app = make_app(Module::new(8));
    app.screen = Screen::Instrument;
    app.select_instrument(2);

    // Shift-click sidebar instrument 04 extends the range from anchor 02.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    let h = app
        .hotspots
        .iter()
        .find(|h| h.action == Action::InstrumentSelect(3))
        .cloned()
        .expect("sidebar slot 04 hotspot");
    let (x, y) = (h.x + h.w / 2, h.y + h.h / 2);
    app.handle_mouse(x, y, true, true, None);
    app.handle_mouse(x, y, false, true, None);
    assert_eq!(app.instrument_sel, Some((1, 3)));
    assert_eq!(app.selected_instrument, 4);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Instruments 02-04"));

    // Ctrl+G on the Instrument screen creates the group from the range.
    app.handle_keys(&[Key::G], false, true);
    let g = app.lock().module.instrument_groups[0].clone();
    assert_eq!(g.name, "GROUP 1");
    assert_eq!((g.start, g.count, g.collapsed), (1, 3, false));
    assert_eq!(app.selected_instrument_group, Some(0));
    assert!(app.instrument_sel.is_none());
    assert!(app.lock().module.modified);
    {
        let eng = app.lock();
        let lanes = eng.module.instrument_lanes();
        assert_eq!(lanes[0], InstrumentLane::Instrument(0));
        assert_eq!(lanes[1], InstrumentLane::Group(0));
        assert_eq!(lanes[2], InstrumentLane::Instrument(1));
        assert_eq!(lanes[4], InstrumentLane::Instrument(3));
        assert_eq!(lanes[5], InstrumentLane::Instrument(4));
    }

    // Sidebar exposes clickable select/toggle rows; collapse hides members.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::InstrumentGroupSelect(0)));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::InstrumentGroupToggle(0)));
    assert!(click_spot(&mut app, Action::InstrumentGroupToggle(0)));
    assert!(app.lock().module.instrument_groups[0].collapsed);
    {
        let eng = app.lock();
        let lanes = eng.module.instrument_lanes();
        assert!(lanes.contains(&InstrumentLane::Group(0)));
        assert!(!lanes.contains(&InstrumentLane::Instrument(1)));
        assert!(!lanes.contains(&InstrumentLane::Instrument(3)));
    }

    // Ctrl+Down/Up skip hidden group members when stepping instruments.
    app.select_instrument(1);
    app.handle_keys(&[Key::Down], false, true);
    assert_eq!(app.selected_instrument, 5);
    app.handle_keys(&[Key::Up], false, true);
    assert_eq!(app.selected_instrument, 1);

    // Ctrl+Shift+G toggles the group containing a hidden selected instrument.
    app.select_instrument(2);
    app.handle_keys(&[Key::G], true, true);
    assert!(!app.lock().module.instrument_groups[0].collapsed);

    // Select header, rename with R, toggle with Enter/Space, ungroup with Del.
    assert!(click_spot(&mut app, Action::InstrumentGroupSelect(0)));
    assert_eq!(app.selected_instrument_group, Some(0));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Group 'GROUP 1'"));
    app.handle_keys(&[Key::R], false, false);
    if let Some(Dialog::Prompt { value, action, .. }) = app.dialog.as_mut() {
        if let PromptAction::RenameInstrumentGroup(i) = action {
            assert_eq!(*i, 0);
        } else {
            panic!("expected rename prompt action");
        }
        *value = "DRUMS".into();
    } else {
        panic!("expected rename prompt");
    }
    app.commit_prompt();
    assert_eq!(app.lock().module.instrument_groups[0].name, "DRUMS");
    app.do_undo();
    assert_eq!(app.lock().module.instrument_groups[0].name, "GROUP 1");
    app.do_redo();
    assert_eq!(app.lock().module.instrument_groups[0].name, "DRUMS");

    assert!(click_spot(&mut app, Action::InstrumentGroupSelect(0)));
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.lock().module.instrument_groups[0].collapsed);
    app.handle_keys(&[Key::Space], false, false);
    assert!(!app.lock().module.instrument_groups[0].collapsed);
    app.handle_keys(&[Key::Delete], false, false);
    assert!(app.lock().module.instrument_groups.is_empty());
    assert_eq!(app.lock().module.instruments.len(), MAX_INSTRUMENTS);
    app.do_undo();
    assert_eq!(app.lock().module.instrument_groups.len(), 1);
    assert_eq!(app.lock().module.instrument_groups[0].name, "DRUMS");

    // Selecting an instrument clears a selected instrument-group header.
    assert!(click_spot(&mut app, Action::InstrumentGroupSelect(0)));
    app.select_instrument(6);
    assert!(app.selected_instrument_group.is_none());

    // A sidebar instrument range takes Ctrl+G priority even on Pattern screen.
    app.screen = Screen::Pattern;
    app.select_instrument(10);
    app.extend_instrument_selection(11);
    app.handle_keys(&[Key::G], false, true);
    {
        let eng = app.lock();
        assert!(eng.module.channel_groups.is_empty());
        assert_eq!(eng.module.instrument_groups.len(), 2);
        let g2 = &eng.module.instrument_groups[1];
        assert_eq!((g2.start, g2.count), (9, 3));
    }

    // A selected sidebar group header without list focus must not hijack
    // keys on other screens.
    app.screen = Screen::Pattern;
    app.instrument_list_focus = false;
    app.selected_group = None;
    app.selected_instrument_group = Some(0);
    app.edit_mode = false;
    app.handle_keys(&[Key::Space], false, true);
    assert!(app.edit_mode, "Ctrl+Space toggles Pattern edit mode");
    assert_eq!(app.lock().module.instrument_groups.len(), 2);
    {
        let mut eng = app.lock();
        let channels = eng.module.channels;
        eng.module.patterns[0].set(
            0,
            0,
            channels,
            Cell {
                note: 49,
                instrument: 1,
                ..Cell::default()
            },
        );
    }
    app.handle_keys(&[Key::Delete], false, false);
    assert_eq!(
        app.lock().module.instrument_groups.len(),
        2,
        "Delete must edit pattern data, not ungroup instruments"
    );
    app.screen = Screen::Sample;
    app.selected_instrument_group = Some(0);
    app.handle_keys(&[Key::R], false, false);
    assert!(app.dialog.is_none(), "R on Sample must not open rename");
    assert!(app.preview_active, "R is a piano key on Sample");
    assert_eq!(app.lock().module.instrument_groups.len(), 2);
    app.update_preview_hold(&[]);
}

#[test]
fn instrument_group_delete_works_from_sidebar_focus_and_minus_button() {
    let mut app = make_app(Module::new(8));
    app.text_callback_active = true;
    app.select_instrument(2);
    app.extend_instrument_selection(3);
    app.handle_keys(&[Key::G], false, true);
    assert_eq!(app.lock().module.instrument_groups.len(), 1);

    // Click the group header while on Pattern, then press Delete: the focused
    // instrument list removes the group instead of editing the pattern.
    app.screen = Screen::Pattern;
    app.edit_mode = false;
    assert!(click_spot(&mut app, Action::InstrumentGroupSelect(0)));
    assert!(app.instrument_list_focus);
    assert_eq!(app.selected_instrument_group, Some(0));
    app.handle_keys(&[Key::Delete], false, false);
    assert!(app.lock().module.instrument_groups.is_empty());
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Ungrouped 'GROUP 1'"));
    app.do_undo();
    assert_eq!(app.lock().module.instrument_groups.len(), 1);

    // Same on the GRID screen.
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::InstrumentGroupSelect(0)));
    app.handle_keys(&[Key::Delete], false, false);
    assert!(app.lock().module.instrument_groups.is_empty());
    app.do_undo();
    assert_eq!(app.lock().module.instrument_groups.len(), 1);

    // The sidebar '-' button removes the selected group too (no instrument
    // remove confirmation; instruments keep their slots).
    app.screen = Screen::Pattern;
    assert!(click_spot(&mut app, Action::InstrumentGroupSelect(0)));
    assert!(click_spot(&mut app, Action::RemoveInstrument));
    assert!(app.lock().module.instrument_groups.is_empty());
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.instruments.len(), MAX_INSTRUMENTS);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Ungrouped 'GROUP 1'"));
    app.do_undo();
    assert_eq!(app.lock().module.instrument_groups.len(), 1);
}

#[test]
fn instrument_group_header_double_click_renames_from_any_screen() {
    let mut app = make_app(Module::new(8));
    app.screen = Screen::Instrument;
    app.select_instrument(2);
    app.extend_instrument_selection(3);
    app.handle_keys(&[Key::G], false, true);
    assert_eq!(app.lock().module.instrument_groups.len(), 1);
    assert_eq!(app.lock().module.instrument_groups[0].name, "GROUP 1");

    // Double-click works directly from the sidebar on the Pattern screen,
    // without switching to F3 or using the R shortcut.
    app.screen = Screen::Pattern;
    app.dialog = None;
    assert!(click_spot(&mut app, Action::InstrumentGroupSelect(0)));
    assert_eq!(app.selected_instrument_group, Some(0));
    assert!(app.dialog.is_none());
    assert!(app.status_message().unwrap_or("").contains("dbl-click"));

    assert!(click_spot(&mut app, Action::InstrumentGroupSelect(0)));
    if let Some(Dialog::Prompt { value, action, .. }) = app.dialog.as_mut() {
        match action {
            PromptAction::RenameInstrumentGroup(i) => assert_eq!(*i, 0),
            _ => panic!("expected rename instrument group prompt"),
        }
        *value = "DRUMS".into();
    } else {
        panic!("expected rename prompt from header double-click");
    }
    app.commit_prompt();
    assert_eq!(app.lock().module.instrument_groups[0].name, "DRUMS");
    app.do_undo();
    assert_eq!(app.lock().module.instrument_groups[0].name, "GROUP 1");
    app.do_redo();
    assert_eq!(app.lock().module.instrument_groups[0].name, "DRUMS");

    // Double-clicking the collapse arrow only toggles; it never renames.
    let before = app.lock().module.instrument_groups[0].collapsed;
    assert!(click_spot(&mut app, Action::InstrumentGroupToggle(0)));
    assert_eq!(app.lock().module.instrument_groups[0].collapsed, !before);
    assert!(click_spot(&mut app, Action::InstrumentGroupToggle(0)));
    assert_eq!(app.lock().module.instrument_groups[0].collapsed, before);
    assert!(app.dialog.is_none());

    // Clicking another sidebar row clears the pending double-click state.
    assert!(click_spot(&mut app, Action::InstrumentGroupSelect(0)));
    assert!(click_spot(&mut app, Action::InstrumentSelect(5)));
    assert!(click_spot(&mut app, Action::InstrumentGroupSelect(0)));
    assert!(app.dialog.is_none());
}

#[test]
fn collapsed_all_channels_blocks_editing_and_groups_persist_in_projects() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Pattern;
    app.cursor_channel = 0;
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 0,
        ch: 3,
    });
    app.handle_keys(&[Key::G], false, true);
    assert_eq!(app.lock().module.channel_groups.len(), 1);
    assert!(click_spot(&mut app, Action::GroupToggle(0)));
    assert!(app.lock().module.visible_pattern_channels().is_empty());
    app.handle_keys(&[Key::Escape], false, false);
    app.edit_mode = true;
    let before = app.lock().module.patterns[0].get(0, 0, 4).note;
    app.handle_keys(&[Key::Z], false, false);
    assert_eq!(app.lock().module.patterns[0].get(0, 0, 4).note, before);
    assert!(app.status_message().unwrap_or("").contains("collapsed"));

    // .loomtrak keeps groups; XM save drops them.
    let dir = temp_dir("group_project");
    let mut m = Module::new(4);
    m.channel_groups = vec![ChannelGroup {
        name: "LEADS".into(),
        start: 1,
        count: 2,
        collapsed: true,
    }];
    let proj = dir.join("groups.loomtrak");
    loomtrak::project::write_project(&proj, &m).unwrap();
    let (loaded, _) = loomtrak::load_module_with_notes(&proj).unwrap();
    assert_eq!(loaded.channel_groups, m.channel_groups);
    let xm_path = dir.join("groups.xm");
    loomtrak::save_module(&xm_path, &m).unwrap();
    let (xm_loaded, _) = loomtrak::load_module_with_notes(&xm_path).unwrap();
    assert!(xm_loaded.channel_groups.is_empty());
}

#[test]
fn arranger_slot_double_click_plays_and_vertical_scrollbar_scrolls() {
    let mut m = build_demo_song();
    // Extend past ARR_VISIBLE (16) so vertical scrolling engages.
    while m.orders.len() < 24 {
        m.orders.push(0);
    }
    let mut app = make_app(m);
    app.screen = Screen::Arranger;

    let slot_x = 12;
    let row_y = |vis: i32| ARR_ROWS_Y + vis * ARR_ROW_H + ARR_ROW_H / 2;

    // Stopped double-click on SLOT 03 starts song playback from slot 03.
    app.handle_mouse(slot_x, row_y(3), true, false, None);
    app.handle_mouse(slot_x, row_y(3), false, false, None);
    assert!(!app.lock().playing);
    assert_eq!(app.selected_order, 3);
    app.handle_mouse(slot_x, row_y(3), true, false, None);
    app.handle_mouse(slot_x, row_y(3), false, false, None);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert_eq!(eng.song_pos, 3);
    }

    // Single click on SLOT 05 while playing selects and pauses follow.
    app.handle_mouse(slot_x, row_y(5), true, false, None);
    app.handle_mouse(slot_x, row_y(5), false, false, None);
    assert_eq!(app.selected_order, 5);
    assert!(!app.follow_playback);
    assert_eq!(app.lock().song_pos, 3);

    // Second click on SLOT 05 (double-click) jumps playback to slot 05.
    app.handle_mouse(slot_x, row_y(5), true, false, None);
    app.handle_mouse(slot_x, row_y(5), false, false, None);
    assert_eq!(app.lock().song_pos, 5);
    assert!(app.follow_playback);

    // Clicking the bottom of the vertical scrollbar scrolls past ARR_VISIBLE
    // without opening the lane picker dialog.
    let sb_x = loomtrak::ui::layout::ARR_SCROLL_X + 3;
    let sb_bottom_y = loomtrak::ui::layout::ARR_SCROLL_Y + loomtrak::ui::layout::ARR_SCROLL_H - 6;
    app.handle_mouse(sb_x, sb_bottom_y, true, false, None);
    app.handle_mouse(sb_x, sb_bottom_y, false, false, None);
    assert!(app.dialog.is_none());
    assert!(
        app.arr_scroll > 0,
        "expected arr_scroll > 0, got {}",
        app.arr_scroll
    );
    assert!(
        app.selected_order >= app.arr_scroll,
        "selected_order {} should be visible at arr_scroll {}",
        app.selected_order,
        app.arr_scroll
    );
    assert!(!app.follow_playback);
}

#[test]
fn arranger_insert_new_copy_cut_paste_and_slot_menu() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Arranger;
    let init_orders = app.lock().module.orders.len();
    let init_pats = app.lock().module.patterns.len();

    // Give slot 01 a distinct lane override (*P02 on ch 0, OFF on ch 1).
    {
        let mut eng = app.lock();
        eng.module.set_lane_ref(1, 0, LaneRef::Pattern(2));
        eng.module.set_lane_ref(1, 1, LaneRef::Off);
    }
    app.select_arranger_slot(1);

    // Ctrl+C copies primary pattern + overrides.
    app.handle_keys(&[Key::C], false, true);
    assert!(app.arranger_clip.is_some());

    // Ctrl+Shift+N inserts a brand-new EMPTY pattern slot at 02 (no overrides).
    app.handle_keys(&[Key::N], true, true);
    assert_eq!(app.selected_order, 2);
    assert_eq!(app.lock().module.orders.len(), init_orders + 1);
    assert_eq!(app.lock().module.patterns.len(), init_pats + 1);
    {
        let eng = app.lock();
        assert_eq!(eng.module.lane_ref(2, 0), LaneRef::Primary);
        assert_eq!(eng.module.lane_ref(2, 1), LaneRef::Primary);
        let p_idx = eng.module.pattern_for_order(2);
        assert!(eng.module.patterns[p_idx]
            .cells
            .iter()
            .all(|c| c.is_empty()));
    }

    // Ctrl+V pastes slot 01 (primary + overrides) over slot 02.
    app.handle_keys(&[Key::V], false, true);
    {
        let eng = app.lock();
        assert_eq!(
            eng.module.pattern_for_order(2),
            eng.module.pattern_for_order(1)
        );
        assert_eq!(eng.module.lane_ref(2, 0), LaneRef::Pattern(2));
        assert_eq!(eng.module.lane_ref(2, 1), LaneRef::Off);
    }

    // Ctrl+Shift+V paste-inserts below at slot 03.
    app.handle_keys(&[Key::V], true, true);
    assert_eq!(app.selected_order, 3);
    assert_eq!(app.lock().module.orders.len(), init_orders + 2);
    {
        let eng = app.lock();
        assert_eq!(eng.module.lane_ref(3, 0), LaneRef::Pattern(2));
        assert_eq!(eng.module.lane_ref(3, 1), LaneRef::Off);
    }

    // Ctrl+X cuts slot 03 (removes it and keeps clipboard).
    app.handle_keys(&[Key::X], false, true);
    assert_eq!(app.lock().module.orders.len(), init_orders + 1);
    assert!(app.arranger_clip.is_some());

    // Undo restores the cut slot.
    app.do_undo();
    assert_eq!(app.lock().module.orders.len(), init_orders + 2);

    // Ctrl+D duplicates current slot.
    app.handle_keys(&[Key::D], false, true);
    assert_eq!(app.lock().module.orders.len(), init_orders + 3);

    // Right-click on SLOT column opens context menu; Esc closes it.
    app.handle_mouse_right(12, ARR_ROWS_Y + 6, true);
    app.handle_mouse_right(12, ARR_ROWS_Y + 6, false);
    assert!(app.arr_slot_menu.is_some());
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.arr_slot_menu.is_none());

    // All new header toolbar actions are rendered as hotspots.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for act in [
        Action::ArrangerInsertNewSlot,
        Action::OrderAdd,
        Action::OrderRemove,
        Action::OrderMoveUp,
        Action::OrderMoveDown,
        Action::ArrangerCopySlot,
        Action::ArrangerCutSlot,
        Action::ArrangerPasteSlot,
        Action::ArrangerPickLane,
        Action::ArrangerMaterializeSlot,
    ] {
        assert!(spots.iter().any(|h| h.action == act), "missing {:?}", act);
    }
}

#[test]
fn arranger_channel_header_route_and_pan_controls() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Arranger;
    let channels = app.lock().module.channels.min(MAX_CHANNELS);
    assert!(channels >= 3);

    // Every visible channel header renders ROUTE and PAN buttons.
    let (base_frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for ch in 0..channels.min(8) {
        assert!(spots
            .iter()
            .any(|h| h.action == Action::ArrangerRouteChannel(ch)));
        assert!(spots
            .iter()
            .any(|h| h.action == Action::ArrangerPanChannel(ch)));
    }

    // ROUTE opens Routing & Automation on the CHANNELS tab focused on that channel.
    assert!(click_spot(&mut app, Action::ArrangerRouteChannel(1)));
    match &app.dialog {
        Some(Dialog::Routing(st)) => {
            assert_eq!(st.tab, 0);
            assert_eq!(st.channel, 1);
        }
        other => panic!("expected Routing dialog, got {other:?}"),
    }
    assert_eq!(app.cursor_channel, 1);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // Non-default routing/pan flags light up the header indicators and buttons.
    {
        let mut eng = app.lock();
        eng.module.channel_send_a[0] = 40;
        eng.module.channel_filter[1] = 50;
        eng.module.channel_duck[1] = ChannelDucking {
            source: 0,
            depth: 60,
            release_ms: 200,
        };
        eng.set_channel_pan(2, 20);
    }
    let (flags_frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_ne!(base_frame.px, flags_frame.px);

    // PAN opens the anchored popup; presets, steps, slider and keys edit live pan.
    assert!(click_spot(&mut app, Action::ArrangerPanChannel(2)));
    let popup = app.arr_pan_popup.expect("pan popup open");
    assert_eq!(popup.channel, 2);
    app.lock().module.modified = false;
    let (_, pop_spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for act in [
        Action::ArrangerPanPreset(2, 0),
        Action::ArrangerPanPreset(2, DEFAULT_CHANNEL_PAN),
        Action::ArrangerPanPreset(2, MAX_CHANNEL_PAN),
        Action::ArrangerPanStep(2, -ARR_PAN_STEP),
        Action::ArrangerPanStep(2, ARR_PAN_STEP),
    ] {
        assert!(
            pop_spots.iter().any(|h| h.action == act),
            "missing {:?}",
            act
        );
    }

    assert!(click_spot(&mut app, Action::ArrangerPanPreset(2, 0)));
    assert_eq!(app.lock().channel_pan[2], 0);
    assert!(app.lock().module.modified);
    assert!(click_spot(
        &mut app,
        Action::ArrangerPanPreset(2, DEFAULT_CHANNEL_PAN)
    ));
    assert_eq!(app.lock().channel_pan[2], DEFAULT_CHANNEL_PAN);
    assert!(click_spot(
        &mut app,
        Action::ArrangerPanStep(2, ARR_PAN_STEP)
    ));
    assert_eq!(
        app.lock().channel_pan[2],
        DEFAULT_CHANNEL_PAN + ARR_PAN_STEP as u8
    );
    assert!(click_spot(
        &mut app,
        Action::ArrangerPanStep(2, -ARR_PAN_STEP)
    ));
    assert_eq!(app.lock().channel_pan[2], DEFAULT_CHANNEL_PAN);

    // Slider drag maps the bar edges to hard left/right.
    let popup = app.arr_pan_popup.expect("popup stays open");
    let (sx, sy, sw, sh) = arr_pan_slider_rect(popup.anchor_x);
    let mid_y = sy + sh / 2;
    app.handle_mouse(sx + sw - 1, mid_y, true, false, None);
    assert_eq!(app.lock().channel_pan[2], MAX_CHANNEL_PAN);
    assert!(app.arr_pan_drag);
    app.handle_mouse(sx, mid_y, false, false, None);
    assert!(!app.arr_pan_drag);
    assert_eq!(app.lock().channel_pan[2], MAX_CHANNEL_PAN);
    app.handle_mouse(sx, mid_y, true, false, None);
    assert_eq!(app.lock().channel_pan[2], 0);
    app.handle_mouse(sx, mid_y, false, false, None);

    // Left/Right keys step the open popup; Esc closes it.
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(app.lock().channel_pan[2], ARR_PAN_STEP as u8);
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(app.lock().channel_pan[2], 0);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.arr_pan_popup.is_none());

    // Clicking outside the popup dismisses it.
    assert!(click_spot(&mut app, Action::ArrangerPanChannel(2)));
    assert!(app.arr_pan_popup.is_some());
    app.handle_mouse(400, 400, true, false, None);
    app.handle_mouse(400, 400, false, false, None);
    assert!(app.arr_pan_popup.is_none());
}

#[test]
fn song_screen_pattern_usage_counts_effective_lanes() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Orders;
    // Override every channel of slot 01 from P01 to *P02 so P01 is truly unused.
    {
        let mut eng = app.lock();
        let chs = eng.module.channels;
        for ch in 0..chs {
            eng.module.set_lane_ref(1, ch, LaneRef::Pattern(2));
        }
    }
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    // Compare against a clean render where P01 is still referenced: pixels differ
    // because P01 switches to dim "unused" and the header count drops by 1.
    let mut app_used = make_app(build_demo_song());
    app_used.screen = Screen::Orders;
    let (frame_used, _) = {
        let eng = app_used.lock();
        render::render(&app_used, &eng)
    };
    assert_ne!(frame.px, frame_used.px);

    // Single-click selects the pattern on F12 SONG; double-click opens F2 PATTERN.
    app_used.execute_action(Action::PatternSelect(2));
    assert_eq!(app_used.screen, Screen::Orders);
    assert_eq!(app_used.current_pattern_index(&app_used.lock().module), 2);
    app_used.execute_action(Action::PatternSelect(2));
    assert_eq!(app_used.screen, Screen::Pattern);
    assert_eq!(app_used.current_pattern_index(&app_used.lock().module), 2);
}

#[test]
fn unified_song_scale_syncs_pattern_grid_jam_and_midi() {
    let mut app = make_app(build_demo_song());
    // Create a GRID so we can verify GRID <-> JAM <-> PATTERN stay synced.
    app.execute_action(Action::Tab(Screen::Grid));
    app.create_grid_loom3_acid();
    let minor = loomtrak::model::JAM_SCALES
        .iter()
        .position(|s| s.0 == "MINOR")
        .unwrap();
    let major = loomtrak::model::JAM_SCALES
        .iter()
        .position(|s| s.0 == "MAJOR")
        .unwrap();
    // Creating LOOM3 ACID initialized the song scale to C Minor (locked).
    assert_eq!(app.lock().module.scale_root_pc(), 0);
    assert_eq!(app.lock().module.scale_idx(), minor);
    assert!(app.lock().module.scale_lock);

    // Changing scale in Jam updates both module and GRID.
    app.execute_action(Action::Tab(Screen::Jam));
    app.execute_action(Action::JamRootStep(2)); // D
    app.execute_action(Action::JamScaleSelect(major));
    assert_eq!(app.lock().module.scale_root_pc(), 2);
    assert_eq!(app.lock().module.scale_idx(), major);
    assert_eq!(app.lock().module.grids[0].scale_root_pc(), 2);
    assert_eq!(app.lock().module.grids[0].scale_idx(), major);

    // Octave [ / ] work in Jam.
    let oct0 = app.octave;
    app.handle_keys(&[Key::RightBracket], false, false);
    assert_eq!(app.octave, (oct0 + 1).min(7));
    app.handle_keys(&[Key::LeftBracket], false, false);
    assert_eq!(app.octave, oct0);

    // Pattern step entry & toolbar controls share the song scale.
    app.execute_action(Action::Tab(Screen::Pattern));
    app.lock().module.set_song_scale(0, minor, true);
    app.cursor_channel = 0;
    app.cursor_row = 0;
    app.cursor_pos = 0;
    app.edit_mode = true;
    app.octave = 4;
    // Key2 = C#-5 (62), which snaps to C-5 (61) in C Minor when locked.
    app.handle_keys(&[Key::Key2], false, false);
    let note = {
        let eng = app.lock();
        eng.module.patterns[0].get(0, 0, eng.module.channels).note
    };
    assert_eq!(note, 61);
    // Unlocking allows chromatic C#-5 (62).
    assert!(click_spot(&mut app, Action::JamScaleLockToggle));
    assert!(!app.lock().module.scale_lock);
    app.cursor_row = 1;
    app.handle_keys(&[Key::Key2], false, false);
    let note = {
        let eng = app.lock();
        eng.module.patterns[0].get(1, 0, eng.module.channels).note
    };
    assert_eq!(note, 62);
    // Re-lock and verify Pattern MIDI preview snaps too.
    assert!(click_spot(&mut app, Action::JamScaleLockToggle));
    app.handle_midi_event(loomtrak::midi::MidiEvent::NoteOn {
        channel: 0,
        note: 73, // C#5 -> XM 62 -> snaps to C-5 (61)
        velocity: 100,
    });
    assert_eq!(app.preview_note, Some(61));
    app.execute_action(Action::Stop);

    // Jam pads match the exact note count of the selected scale and stay unique.
    app.execute_action(Action::Tab(Screen::Jam));
    app.octave = 6;
    for (scale_name, expected_len) in [
        ("CHROMATIC", 12usize),
        ("MINOR", 7),
        ("BLUES", 6),
        ("PENTA MIN", 5),
        ("DIMINISHED", 8),
    ] {
        let sidx = loomtrak::model::JAM_SCALES
            .iter()
            .position(|s| s.0 == scale_name)
            .unwrap();
        app.lock().module.set_song_scale(11, sidx, sidx != 0);
        let (_, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        let pad_notes: Vec<u8> = spots
            .iter()
            .filter_map(|h| match h.action {
                Action::JamPadNote(n) => Some(n),
                _ => None,
            })
            .collect();
        assert_eq!(
            pad_notes.len(),
            expected_len,
            "{scale_name} should show {expected_len} pads, got {pad_notes:?}"
        );
        let mut uniq = pad_notes.clone();
        uniq.sort_unstable();
        uniq.dedup();
        assert_eq!(
            uniq.len(),
            expected_len,
            "JAM pads for {scale_name} must stay distinct: {pad_notes:?}"
        );
    }
}

#[test]
fn custom_scale_editor_and_unified_popups_work_everywhere() {
    let mut app = make_app(build_demo_song());
    assert!(loomtrak::model::JAM_SCALES.len() >= 16);

    // F12 SONG exposes SONG SCALE and opens the Custom Scale Editor.
    app.execute_action(Action::Tab(Screen::Orders));
    assert!(click_spot(&mut app, Action::OpenScaleEditor));
    assert!(matches!(app.dialog, Some(Dialog::ScaleEditor(_))));

    // Create a custom scale, clear it to root-only, then add semitone 6 (tritone).
    assert!(click_spot(&mut app, Action::ScaleEditorNew));
    assert_eq!(app.lock().module.custom_scales.len(), 1);
    let custom_idx = loomtrak::model::JAM_SCALES.len();
    assert_eq!(app.lock().module.scale_idx(), custom_idx);
    assert!(click_spot(&mut app, Action::ScaleEditorClear));
    assert!(click_spot(&mut app, Action::ScaleEditorToggleSemi(6)));
    // Rename via keyboard typing while editing_name is active.
    assert!(click_spot(&mut app, Action::ScaleEditorRenameToggle)); // off
    assert!(click_spot(&mut app, Action::ScaleEditorRenameToggle)); // on
    for _ in 0..12 {
        app.handle_keys(&[Key::Backspace], false, false);
    }
    app.handle_keys(&[Key::T, Key::R, Key::I], true, false);
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.custom_scales[0].name, "TRI");
    assert_eq!(app.lock().module.custom_scales[0].intervals(), vec![0, 6]);
    assert!(click_spot(&mut app, Action::ScaleEditorClose));
    assert!(app.dialog.is_none());

    // Pattern toolbar opens the unified Chord-Type-style scale popup.
    app.execute_action(Action::Tab(Screen::Pattern));
    assert!(click_spot(
        &mut app,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Pattern)
    ));
    assert!(app.jam_scale_menu_open);
    assert_eq!(app.scale_menu_anchor, Some(ScaleMenuAnchor::Pattern));
    // Verify Pattern snaps to the custom root+tritone scale: D-4 (51) snaps to C-4 (49).
    assert!(click_spot(
        &mut app,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Pattern)
    ));
    app.lock().module.set_song_scale(0, custom_idx, true);
    app.cursor_channel = 0;
    app.cursor_row = 0;
    app.cursor_pos = 0;
    app.edit_mode = true;
    app.octave = 4;
    // Verify Pattern snaps to the custom root+tritone scale:
    // Key::W is upper-octave D-5 (63) -> snaps to C-5 (61).
    app.handle_keys(&[Key::W], false, false);
    let note = {
        let eng = app.lock();
        eng.module.patterns[0].get(0, 0, eng.module.channels).note
    };
    assert_eq!(note, 61);
    // Key::T is upper-octave F#-5 (67) -> stays 67 because semitone 6 is enabled.
    app.cursor_row = 1;
    app.handle_keys(&[Key::T], false, false);
    let note = {
        let eng = app.lock();
        eng.module.patterns[0].get(1, 0, eng.module.channels).note
    };
    assert_eq!(note, 67);
}

#[test]
fn grouped_channel_header_click_selects_track_instead_of_opening_grid() {
    let mut app = make_app(build_demo_song());
    app.execute_action(Action::Tab(Screen::Grid));
    app.create_grid_from_kit(0);
    app.execute_action(Action::Tab(Screen::Pattern));

    // Find the first expanded member channel lane inside the kit's group.
    let (slot, ch) = {
        let eng = app.lock();
        let grid = &eng.module.grids[0];
        let target_ch = grid.base_channel;
        let lanes = eng.module.pattern_lanes();
        let slot = lanes
            .iter()
            .position(|l| matches!(l, PatternLane::Channel(c) if *c == target_ch))
            .expect("grouped channel visible");
        (slot, target_ch)
    };
    app.scroll_channel = slot;
    let click_x = PAT_GUTTER + 44;
    let click_y = PAT_HEADER_Y + loomtrak::ui::layout::PAT_HEADER_H / 2;
    app.handle_mouse(click_x, click_y, true, false, None);
    assert_eq!(
        app.screen,
        Screen::Pattern,
        "hidden GR badge zone must not open GRID"
    );
    assert_eq!(app.cursor_channel, ch);
    assert!(app.pattern_sel.is_some());
}

#[test]
fn clicking_channel_header_while_playing_exclusively_solos_channel() {
    let mut app = make_app(build_demo_song());
    app.execute_action(Action::Tab(Screen::Pattern));
    let click_ch = |app: &mut App, slot: usize| {
        let x = PAT_GUTTER + slot as i32 * PAT_CELL_W + 20;
        let y = PAT_HEADER_Y + loomtrak::ui::layout::PAT_HEADER_H / 2;
        app.handle_mouse(x, y, true, false, None);
        app.handle_mouse(x, y, false, false, None);
    };

    // When stopped, clicking CH02 selects without soloing.
    click_ch(&mut app, 1);
    assert_eq!(app.cursor_channel, 1);
    assert!(!app.lock().solo[1]);

    // While playing (even if CH02 was muted), clicking CH02 exclusively solos & unmutes CH02.
    {
        let mut eng = app.lock();
        eng.mute[1] = true;
        eng.play_pattern(0, 0);
    }
    click_ch(&mut app, 1);
    {
        let eng = app.lock();
        assert!(eng.solo[1]);
        assert!(!eng.mute[1]);
        assert!(!eng.solo[0]);
        assert!(eng.is_muted_by_user(0));
        assert!(!eng.is_muted_by_user(1));
    }

    // Clicking CH03 switches exclusive solo to CH03.
    click_ch(&mut app, 2);
    {
        let eng = app.lock();
        assert!(!eng.solo[1]);
        assert!(eng.solo[2]);
        assert!(eng.is_muted_by_user(1));
        assert!(!eng.is_muted_by_user(2));
    }

    // Clicking CH03 again un-solos back to all channels playing.
    click_ch(&mut app, 2);
    {
        let eng = app.lock();
        assert!(eng.solo.iter().take(eng.module.channels).all(|&s| !s));
        assert!(!eng.is_muted_by_user(0));
        assert!(!eng.is_muted_by_user(2));
    }
    app.execute_action(Action::Stop);
}

#[test]
fn shift_clicking_channel_group_title_toggles_mute_for_group() {
    let mut m = Module::new(8);
    m.patterns[0] = Pattern::new(8, 8);
    m.channel_groups = vec![ChannelGroup {
        name: "DRUMS".into(),
        start: 1,
        count: 3,
        collapsed: false,
    }];
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    let click_title = |app: &mut App, shift: bool| {
        let (x, y, w, h) = action_rect(app, Action::GroupSelect(0));
        let (cx, cy) = (x + w / 2, y + h / 2);
        app.handle_mouse(cx, cy, true, shift, None);
        app.handle_mouse(cx, cy, false, shift, None);
    };

    // Stopped: Shift+click title mutes every member without selecting/soloing.
    click_title(&mut app, true);
    {
        let eng = app.lock();
        for ch in 0..8 {
            assert_eq!(eng.mute[ch], (1..4).contains(&ch), "mute mismatch ch {ch}");
        }
        assert!(eng.solo.iter().all(|&s| !s));
    }
    assert!(app.selected_group.is_none());
    assert!(app.status_message().unwrap_or("").contains("muted"));

    // Second Shift+click unmutes the group again.
    click_title(&mut app, true);
    assert!(app.lock().mute.iter().all(|&m| !m));
    assert!(app.status_message().unwrap_or("").contains("unmuted"));

    // Partially muted group: Shift+click mutes all remaining members.
    app.lock().mute[3] = true;
    click_title(&mut app, true);
    {
        let eng = app.lock();
        for ch in 0..8 {
            assert_eq!(eng.mute[ch], (1..4).contains(&ch), "mute mismatch ch {ch}");
        }
    }

    // While playing, Shift+click still toggles group mute instead of soloing.
    {
        let mut eng = app.lock();
        eng.mute.fill(false);
        eng.play_pattern(0, 0);
    }
    click_title(&mut app, true);
    {
        let eng = app.lock();
        assert!(eng.solo.iter().all(|&s| !s));
        for ch in 0..8 {
            assert_eq!(eng.mute[ch], (1..4).contains(&ch), "mute mismatch ch {ch}");
        }
    }
    app.execute_action(Action::Stop);

    // Collapsed group header uses the same Shift+click mute toggle.
    app.toggle_channel_group(0);
    assert!(app.lock().module.channel_groups[0].collapsed);
    click_title(&mut app, true);
    assert!(app.lock().mute.iter().all(|&m| !m));
}

#[test]
fn clicking_channel_group_header_while_playing_exclusively_solos_group() {
    let mut app = make_app(build_demo_song());
    app.execute_action(Action::Tab(Screen::Grid));
    app.create_grid_from_kit(0);
    app.execute_action(Action::Tab(Screen::Pattern));

    let (start, end) = {
        let eng = app.lock();
        let g = &eng.module.channel_groups[0];
        (g.start, (g.start + g.count).min(eng.module.channels))
    };

    // Stopped: selecting group does not solo.
    app.execute_action(Action::GroupSelect(0));
    assert!(app.lock().solo.iter().all(|&s| !s));

    // Playing (even with a member muted): selecting group exclusively solos & unmutes group.
    {
        let mut eng = app.lock();
        eng.mute[start] = true;
        eng.play_pattern(0, 0);
    }
    app.execute_action(Action::GroupSelect(0));
    {
        let eng = app.lock();
        assert!(!eng.mute[start]);
        for ch in 0..eng.module.channels {
            let in_group = (start..end).contains(&ch);
            assert_eq!(eng.solo[ch], in_group, "solo mismatch on ch {ch}");
            assert_eq!(
                eng.is_muted_by_user(ch),
                !in_group,
                "mute state mismatch on ch {ch}"
            );
        }
    }

    // Clicking the same group again un-solos back to all channels playing.
    app.execute_action(Action::GroupSelect(0));
    {
        let eng = app.lock();
        assert!(eng.solo.iter().take(eng.module.channels).all(|&s| !s));
        assert!(!eng.is_muted_by_user(0));
        assert!(!eng.is_muted_by_user(start));
    }
    app.execute_action(Action::Stop);
}

#[test]
fn firebreather_demo_opens_with_acid_and_riff_stab_expanded() {
    let expected_channels = [
        ("DRUMS", true),
        ("ACID", false),
        ("RIFF+STAB", false),
        ("FX", true),
        ("PAD", true),
    ];
    let check_module = |m: &Module| {
        assert_eq!(m.name, "FIREBREATHER");
        let actual: Vec<(&str, bool)> = m
            .channel_groups
            .iter()
            .map(|g| (g.name.as_str(), g.collapsed))
            .collect();
        assert_eq!(actual, expected_channels);
        assert!(!m.instrument_groups.is_empty());
        assert!(
            m.instrument_groups.iter().all(|g| g.collapsed),
            "all Firebreather instrument groups should start collapsed"
        );
        assert_eq!(
            m.pattern_lanes(),
            vec![
                PatternLane::Group(0),
                PatternLane::Channel(10),
                PatternLane::Channel(11),
                PatternLane::Channel(12),
                PatternLane::Group(3),
                PatternLane::Group(4),
            ]
        );
        let group_count = m.instrument_groups.len();
        let lanes = m.instrument_lanes();
        assert!(lanes
            .iter()
            .take(group_count)
            .all(|lane| matches!(lane, InstrumentLane::Group(_))));
        assert!(!lanes
            .iter()
            .take(group_count)
            .any(|lane| matches!(lane, InstrumentLane::Instrument(_))));
    };

    let mut app = make_app(Module::new(4));
    app.dialog = Some(Dialog::Welcome);
    app.welcome_open_embedded_demo(2);
    check_module(&app.lock().module);

    // The shipped file and the embedded bytes agree, and clicking the Welcome
    // demo button keeps the same collapsed groups.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demos/firebreather.loomtrak");
    if path.is_file() {
        let m = loomtrak::load_module(&path).unwrap();
        check_module(&m);
    }
    app.dialog = Some(Dialog::Welcome);
    assert!(click_spot(&mut app, Action::WelcomeOpenDemo(2)));
    check_module(&app.lock().module);
}

#[test]
fn welcome_demo_buttons_load_the_right_song_without_a_demos_folder() {
    let mut app = make_app(Module::new(4));
    for (idx, expected) in [
        (0u8, "Midnight Acid"),
        (1, "Neon Circuit"),
        (2, "FIREBREATHER"),
    ] {
        // The released packages have no demos/ folder, so the embedded
        // fallback must map each Welcome button to its own song.
        app.dialog = Some(Dialog::Welcome);
        app.welcome_open_embedded_demo(idx);
        assert_eq!(app.lock().module.name, expected, "embedded demo {idx}");
        assert!(app.dialog.is_none());
        assert_eq!(app.screen, Screen::Pattern);

        // The rendered Welcome dialog's demo hotspots carry the matching index.
        app.dialog = Some(Dialog::Welcome);
        assert!(
            click_spot(&mut app, Action::WelcomeOpenDemo(idx)),
            "demo button {idx} hotspot"
        );
        assert_eq!(app.lock().module.name, expected, "clicked demo {idx}");
    }
}
