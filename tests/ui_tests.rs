//! Integration tests for the tracker UI logic, editing operations and dialogs.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use loomtrak::demo::build_demo_song;
use loomtrak::engine::{
    render_module, Engine, DEFAULT_CHANNEL_PAN, LIMITER_CEILING_PRESETS, MAX_CHANNEL_PAN,
    MAX_CHANNEL_VOLUME, MAX_MASTER_VOLUME,
};
use loomtrak::midi::{MidiEvent, MidiInputEvent, MidiPortKind};
use loomtrak::model::*;
use loomtrak::ui::app::*;
use loomtrak::ui::context_help::{self, ContextHelpState, HelpTarget};
use loomtrak::ui::fb::{LGREEN, LRED, SCREEN_H, SCREEN_W, WHITE, YELLOW};
use loomtrak::ui::fx_assist;
use loomtrak::ui::layout::{
    arr_pan_slider_rect, routing_knob_cx, routing_knob_cy, ScaleMenuAnchor, ARR_CELL_W, ARR_GUTTER,
    ARR_PAN_STEP, ARR_ROWS_Y, ARR_ROW_H, DECK_ORDER_SCROLL_H, DECK_ORDER_SCROLL_X,
    DECK_ORDER_SCROLL_Y, DECK_ORDER_VISIBLE, FILE_SCROLL_H, FILE_SCROLL_X, FILE_SCROLL_Y,
    LANE_PICKER_SCROLL_H, LANE_PICKER_SCROLL_X, LANE_PICKER_SCROLL_Y, LANE_PICKER_VISIBLE,
    ORDERS_SCROLL_H, ORDERS_SCROLL_X, ORDERS_SCROLL_Y, ORDERS_VISIBLE, PATTERN_ROWS_SCROLL_H,
    PATTERN_ROWS_SCROLL_X, PAT_CELL_W, PAT_CH_ARROW_L_X, PAT_CH_ARROW_R_X, PAT_CH_TRACK_W,
    PAT_CH_TRACK_X, PAT_GROUP_H, PAT_GROUP_Y, PAT_GUTTER, PAT_HEADER_Y, PAT_ROWS_Y, PAT_ROW_H,
    PAT_SCROLL_Y, PAT_VISIBLE_CHANNELS, PAT_VISIBLE_ROWS, SIDEBAR_INSTRUMENTS_SCROLL_H,
    SIDEBAR_INSTRUMENTS_SCROLL_X, SIDEBAR_INSTRUMENTS_SCROLL_Y, SIDEBAR_INSTRUMENTS_VISIBLE,
    SIDEBAR_MASTER_BAR_W, SIDEBAR_MASTER_BAR_X, SIDEBAR_MASTER_Y, SIDEBAR_MIX_ROW_H,
    SIDEBAR_MIX_VOL_BAR_W, SIDEBAR_MIX_VOL_BAR_X, SIDEBAR_MIX_Y, SOUND_LAB_SCROLL_H,
    SOUND_LAB_SCROLL_W, SOUND_LAB_SCROLL_X, SOUND_LAB_SCROLL_Y,
};
use loomtrak::ui::render;
use loomtrak::ui::theme::{self, Theme};
use loomtrak::ui::tutorial;
use minifb::Key;

fn make_app(module: Module) -> App {
    let engine = Arc::new(Mutex::new(Engine::new(module, 44100)));
    App::new(engine, false, "test".into(), None)
}

fn temp_dir(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("loomtrak_test_{}_{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn click_spot(app: &mut App, action: Action) -> bool {
    // Render once to obtain fresh hotspots, then click the matching hotspot.
    let (_, spots) = {
        let eng = app.lock();
        render::render(app, &eng)
    };
    app.hotspots = spots;
    if let Some(h) = app.hotspots.iter().find(|h| h.action == action) {
        let (x, y) = (h.x + h.w / 2, h.y + h.h / 2);
        app.handle_mouse(x, y, true, false, None);
        app.handle_mouse(x, y, false, false, None);
        return true;
    }
    false
}

fn action_rect(app: &mut App, action: Action) -> (i32, i32, i32, i32) {
    let (_, spots) = {
        let eng = app.lock();
        render::render(app, &eng)
    };
    app.hotspots = spots;
    let h = app
        .hotspots
        .iter()
        .find(|h| h.action == action)
        .unwrap_or_else(|| panic!("missing hotspot {action:?}"));
    (h.x, h.y, h.w, h.h)
}

fn grid_cell_center(app: &App, col: usize, row: usize) -> (i32, i32) {
    let (_, spots) = {
        let eng = app.lock();
        render::render(app, &eng)
    };
    let h = spots
        .iter()
        .find(|h| h.action == Action::GridStep(col, row))
        .expect("visible GRID step hotspot");
    (h.x + h.w / 2, h.y + h.h / 2)
}

/// Deterministically double-click one GRID cell (clears it under the new
/// click-to-select / double-click-to-remove semantics).
fn double_click_grid_cell(app: &mut App, col: usize, row: usize) {
    app.grid_last_click = None;
    let (x, y) = grid_cell_center(app, col, row);
    for _ in 0..2 {
        app.handle_mouse(x, y, true, false, None);
        app.handle_mouse(x, y, false, false, None);
    }
}

/// Right-click the GRID to open the palette popup, hover the requested swatch
/// (which auditions it), then click to select it and close the popup.
fn pick_grid_palette(app: &mut App, ins: u8) -> bool {
    let (cx, cy) = grid_cell_center(app, 0, 0);
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    if app.grid_palette_popup.is_none() {
        return false;
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(app, &eng)
    };
    let Some(h) = spots.iter().find(|h| h.action == Action::GridPalette(ins)) else {
        return false;
    };
    let (x, y) = (h.x + h.w / 2, h.y + h.h / 2);
    app.handle_mouse(x, y, false, false, None);
    app.handle_mouse(x, y, true, false, None);
    app.handle_mouse(x, y, false, false, None);
    app.grid_palette_popup.is_none() && app.grid_paint == Some(ins)
}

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
fn space_plays_like_f5_and_ctrl_space_toggles_edit_mode() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;
    assert!(!app.edit_mode);

    // Plain Space starts playback without enabling EDIT; while playing it
    // pauses in place and the next press resumes from the same position.
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
    }
    assert!(!app.edit_mode, "Space must not toggle edit mode");
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.paused, "second Space pauses playback");
    }
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(
            eng.playing && !eng.paused,
            "third Space resumes from the same position"
        );
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
    }
    app.execute_action(Action::Stop);

    // Ctrl+Space toggles EDIT on and off.
    app.handle_keys(&[Key::Space], false, true);
    assert!(app.edit_mode);
    app.handle_keys(&[Key::Space], false, true);
    assert!(!app.edit_mode);

    // Space follows F5's selection-loop path when Loop? is armed.
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 1,
        ch: 0,
    });
    app.pattern_sel_loop = true;
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.preview_channels, Some((0, 1)));
        assert_eq!(eng.loop_rows, Some((0, 2)));
    }
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.paused, "Space pauses the selection loop");
    }
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(
            eng.playing && !eng.paused,
            "next Space resumes the selection loop"
        );
    }
    app.execute_action(Action::Stop);

    // F5 remains an alias for the same transport action.
    app.handle_keys(&[Key::F5], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
    }
    app.execute_action(Action::Stop);
}

#[test]
fn shift_space_restarts_pattern_selection_loop_and_grid_from_start() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;

    // Start the song, move away from the start and pause mid-song.
    app.handle_keys(&[Key::Space], false, false);
    {
        let mut eng = app.lock();
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        eng.row = 12;
        eng.paused = true;
    }
    // Shift+Space restarts the *current pattern* from row 0 (Pattern mode,
    // not paused, not EDIT).
    app.handle_keys(&[Key::Space], true, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.row, 0);
        assert_eq!(eng.pattern_index, app.current_pattern_index(&eng.module));
    }
    assert!(!app.edit_mode, "Shift+Space must not toggle EDIT");
    // Restarting while already playing mid-pattern also returns to row 0.
    app.lock().row = 7;
    app.handle_keys(&[Key::Space], true, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.row, 0);
    }
    app.execute_action(Action::Stop);

    // With Loop? armed, Shift+Space restarts the selection loop at its first row.
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 4,
        anchor_ch: 1,
        row: 6,
        ch: 2,
    });
    app.pattern_sel_loop = true;
    app.handle_keys(&[Key::Space], true, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.row, 4);
        assert_eq!(eng.preview_channels, Some((1, 3)));
        assert_eq!(eng.loop_rows, Some((4, 7)));
    }
    app.lock().row = 6;
    app.handle_keys(&[Key::Space], true, false);
    assert_eq!(app.lock().row, 4);
    app.execute_action(Action::Stop);
    app.pattern_sel = None;
    app.pattern_sel_loop = false;

    // On GRID, Shift+Space restarts the current page preview from step 0.
    app.execute_action(Action::Tab(Screen::Grid));
    app.create_grid_from_kit(0);
    app.grid_page = 0;
    app.handle_keys(&[Key::Space], true, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert!(eng.preview_grid_only);
        assert_eq!(eng.row, 0);
    }
    {
        let mut eng = app.lock();
        eng.row = 5;
        eng.paused = true;
    }
    app.handle_keys(&[Key::Space], true, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert!(eng.preview_grid_only);
        assert_eq!(eng.row, 0);
    }
    app.execute_action(Action::Stop);
}

#[test]
fn transport_hotspots_and_tabs() {
    let mut app = make_app(build_demo_song());
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let tab_x = |scr: Screen| {
        spots
            .iter()
            .find(|h| h.action == Action::Tab(scr))
            .map(|h| h.x)
            .expect("tab hotspot")
    };
    // F4 SAMPLE is now a child view inside F3 Instrument (no top-level tab).
    assert!(!spots
        .iter()
        .any(|h| h.action == Action::Tab(Screen::Sample)));
    assert!(tab_x(Screen::Instrument) < tab_x(Screen::Grid));
    assert!(tab_x(Screen::Grid) < tab_x(Screen::Orders));
    // Click the instrument tab via rendered hotspots.
    assert!(click_spot(&mut app, Action::Tab(Screen::Instrument)));
    assert_eq!(app.screen, Screen::Instrument);
    // Click top bar PLAY.
    assert!(click_spot(&mut app, Action::PlaySong));
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
    }
    // Click top bar STOP.
    assert!(click_spot(&mut app, Action::Stop));
    {
        let eng = app.lock();
        assert!(!eng.playing);
    }
    // Channel mute via clicking the sidebar mixer M button.
    assert!(click_spot(&mut app, Action::MixerMute(2)));
    assert!(app.lock().mute[2]);
    assert!(click_spot(&mut app, Action::MixerMute(2)));
    assert!(!app.lock().mute[2]);
    // Play pattern mode.
    assert!(click_spot(&mut app, Action::PlayPattern));
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
    }
    app.execute_action(Action::Stop);
}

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
fn save_open_overwrite_and_export_wav() {
    let dir = temp_dir("files");
    let mut app = make_app(Module::new(4));
    app.edit_mode = true;
    app.lock().module.name = "Tiny Test".into();
    app.last_dir = dir.clone();

    // F10 opens Save As with "Tiny_Test.xm" prefilled and filename focused.
    app.handle_keys(&[Key::F10], false, false);
    assert!(matches!(app.dialog, Some(Dialog::File(_))));
    app.handle_keys(&[Key::Enter], false, false);
    let xm_path = dir.join("Tiny_Test.xm");
    assert!(xm_path.exists(), "expected {} to exist", xm_path.display());
    assert!(!app.lock().module.modified);
    assert_eq!(app.lock().module.path.as_deref(), Some(xm_path.as_path()));

    // Modify and overwrite via F10 + Enter + ConfirmYes.
    app.handle_keys(&[Key::F2], false, false);
    app.cursor_row = 0;
    app.cursor_pos = 0;
    app.handle_keys(&[Key::Z], false, false);
    app.handle_keys(&[Key::F10], false, false);
    app.handle_keys(&[Key::Enter], false, false);
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert!(!app.lock().module.modified);
    let loaded = loomtrak::load_module(&xm_path).unwrap();
    assert_eq!(loaded.name, "Tiny Test");
    assert_eq!(loaded.patterns[0].get(0, 0, 4).note, 49);

    // Open through the browser after changing the in-memory module.
    app.lock().set_module(Module::new(4));
    app.handle_keys(&[Key::F9], false, false);
    let file_idx = match &app.dialog {
        Some(Dialog::File(st)) => st
            .entries
            .iter()
            .position(|e| e.name == "Tiny_Test.xm")
            .expect("file listed"),
        _ => panic!("expected file dialog"),
    };
    app.file_click_entry(file_idx);
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.name, "Tiny Test");

    // Export a very short song to WAV via F11 + Enter.
    app.execute_action(Action::Tab(Screen::Orders));
    app.execute_action(Action::BpmInc);
    app.last_dir = dir.clone();
    // Make song short: 1 order, 2 rows, 1 tick/row, max BPM 255.
    {
        let mut eng = app.lock();
        eng.module.orders = vec![0];
        let ch = eng.module.channels;
        eng.module.patterns[0].resize_rows(2, ch);
        eng.module.speed = 1;
        eng.module.bpm = 255;
        eng.module.name = "Short".into();
    }
    app.handle_keys(&[Key::F11], false, false);
    assert!(matches!(app.dialog, Some(Dialog::File(_))));
    app.handle_keys(&[Key::Enter], false, false);
    // Export now runs on a background thread with a progress dialog.
    assert!(matches!(app.dialog, Some(Dialog::WavExport)));
    assert!(app.wav_export.is_some());
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
    assert!(spots.iter().any(|h| h.action == Action::WavExportCancel));
    let wav_path = dir.join("Short.wav");
    let start = Instant::now();
    while app.wav_export.is_some() {
        app.poll_wav_export();
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "WAV export did not finish"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    app.poll_wav_export();
    assert!(app.dialog.is_none());
    assert!(wav_path.exists(), "expected {}", wav_path.display());
    let wav = loomtrak::wav::load_wav_file(&wav_path).unwrap();
    assert!(wav.samples.len() > 100);
    assert_eq!(wav.channels, 2);
}

#[test]
fn wav_export_progress_dialog_cancel_keeps_existing_file() {
    let dir = temp_dir("wavcancel");
    let target = dir.join("long.wav");
    std::fs::write(&target, b"old wav bytes").unwrap();

    // Long, empty 16-channel song that keeps the background renderer busy.
    let mut m = Module::new(16);
    m.orders = vec![0; 128];
    m.patterns = vec![Pattern::new(64, 16)];
    let mut app = make_app(m);
    app.perform_save(target.clone(), FileMode::ExportWav);
    assert!(matches!(app.dialog, Some(Dialog::WavExport)));
    assert!(app.wav_export.is_some());

    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::WavExportCancel));
    let snap = app.wav_export.as_ref().unwrap().snapshot();
    assert!(snap.progress >= 0.0 && snap.progress <= 1.0);
    assert!(snap.est_seconds > 0.0);

    // Click Cancel; the dialog stays until the worker confirms cleanup.
    assert!(click_spot(&mut app, Action::WavExportCancel));
    assert!(matches!(app.dialog, Some(Dialog::WavExport)));
    let start = Instant::now();
    while app.wav_export.is_some() {
        app.poll_wav_export();
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "cancelled export did not stop"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    app.poll_wav_export();
    assert!(app.dialog.is_none());
    assert_eq!(std::fs::read(&target).unwrap(), b"old wav bytes");
    let part_left = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.file_name().to_string_lossy().contains(".part"));
    assert!(!part_left, "partial export file was left behind");
    assert!(app.status_message().unwrap_or("").contains("cancelled"));
}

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

    // Crop keeps L/R frame pairing.
    app.wave_sel = Some((1, 3));
    assert!(click_spot(&mut app, Action::SampleCrop));
    for (got, want) in raw(&app).iter().zip(&stereo[2..6]) {
        assert!((got - want).abs() < 1e-6, "{got} vs {want}");
    }
    undo(&mut app);

    // Mono downmix converts to mono frames; later stereo-only ops are no-ops.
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
fn numeric_field_typing_and_prompt_rename() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Sample;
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
fn jam_screen_clip_launcher_queue_launch_and_scale_lock() {
    let mut app = make_app(build_demo_song());
    // Ctrl+J opens the Jam screen.
    app.handle_keys(&[Key::J], false, true);
    assert_eq!(app.screen, Screen::Jam);
    // Click clip 1 while stopped: launches Jam immediately on order 1.
    assert!(click_spot(&mut app, Action::JamClip(1)));
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Jam);
        assert_eq!(eng.song_pos, 1);
        assert_eq!(eng.queued_jam_order, None);
    }
    // Clicking clip 2 while Jam is playing queues it for the next boundary.
    assert!(click_spot(&mut app, Action::JamClip(2)));
    assert_eq!(app.lock().queued_jam_order, Some(2));
    assert_eq!(
        app.lock().song_pos,
        1,
        "queued clip must not interrupt the playing clip immediately"
    );
    // Shift+click launches immediately.
    app.hotspots = {
        let (_, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        spots
    };
    if let Some(h) = app
        .hotspots
        .iter()
        .find(|h| h.action == Action::JamClip(0))
        .cloned()
    {
        let (x, y) = (h.x + h.w / 2, h.y + h.h / 2);
        app.handle_mouse(x, y, true, true, None);
        app.handle_mouse(x, y, false, true, None);
        assert_eq!(app.lock().song_pos, 0);
        assert_eq!(app.lock().queued_jam_order, None);
    } else {
        panic!("clip 0 hotspot missing on Jam page");
    }
    // Scale snapping helpers.
    use loomtrak::ui::app::{snap_note_to_scale, JAM_SCALES};
    let minor = JAM_SCALES.iter().position(|s| s.0 == "MINOR").unwrap();
    assert_eq!(
        snap_note_to_scale(50, 0, minor),
        49,
        "C# snaps down to C in C minor"
    );
    assert_eq!(snap_note_to_scale(49, 0, minor), 49);
    // F# (55) is one semitone from both F and G; ties prefer the lower note, F.
    assert_eq!(snap_note_to_scale(55, 0, minor), 54);
    // Jam preview with scale lock: upper-octave C# key snaps to C-5.
    app.lock().module.set_song_scale(0, minor, true);
    app.octave = 4;
    app.handle_keys(&[Key::Key2], false, false);
    assert_eq!(app.jam_last_note, Some(61));
    assert!(app.preview_active);
    // Scale lock off previews the raw key.
    app.lock().module.scale_lock = false;
    app.handle_keys(&[Key::Key2], false, false);
    assert_eq!(app.jam_last_note, Some(62));
    app.execute_action(Action::Stop);
}

#[test]
fn jam_scale_button_opens_dropdown_and_selects_scale() {
    let mut app = make_app(build_demo_song());
    app.execute_action(Action::Tab(Screen::Jam));
    let scales = loomtrak::model::JAM_SCALES;
    let minor = scales.iter().position(|s| s.0 == "MINOR").unwrap();
    app.lock().module.set_song_scale(0, minor, true);
    assert_eq!(app.lock().module.scale_idx(), minor);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::ScaleMenuToggle(ScaleMenuAnchor::Jam)));
    assert!(!spots
        .iter()
        .any(|h| matches!(h.action, Action::JamScaleSelect(_))));

    // Clicking the scale button opens the unified scrollable popup.
    assert!(click_spot(
        &mut app,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Jam)
    ));
    assert!(app.jam_scale_menu_open);
    assert_eq!(app.scale_menu_anchor, Some(ScaleMenuAnchor::Jam));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let visible = loomtrak::ui::layout::SCALE_MENU_VISIBLE.min(scales.len());
    for idx in 0..visible {
        assert!(
            spots
                .iter()
                .any(|h| h.action == Action::JamScaleSelect(idx)),
            "Jam scale row {idx} missing"
        );
    }
    assert!(spots.iter().any(|h| h.action == Action::OpenScaleEditor));

    // Hovering a row tracks it; clicking MAJOR selects and closes the menu.
    let row = spots
        .iter()
        .find(|h| h.action == Action::JamScaleSelect(2))
        .cloned()
        .expect("MAJOR row");
    app.handle_mouse(row.x + row.w / 2, row.y + row.h / 2, false, false, None);
    assert_eq!(app.jam_scale_menu_hover, Some(2));
    let major = scales.iter().position(|s| s.0 == "MAJOR").unwrap();
    assert!(click_spot(&mut app, Action::JamScaleSelect(major)));
    assert_eq!(app.lock().module.scale_idx(), major);
    assert!(!app.jam_scale_menu_open);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Scale: C MAJOR"));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(!spots
        .iter()
        .any(|h| matches!(h.action, Action::JamScaleSelect(_))));

    // Keyboard navigation: Down moves highlight, Enter chooses, Esc closes.
    assert!(click_spot(
        &mut app,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Jam)
    ));
    let start = app.lock().module.scale_idx();
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.jam_scale_menu_hover, Some((start + 1) % scales.len()));
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.scale_idx(), (start + 1) % scales.len());
    assert!(!app.jam_scale_menu_open);
    assert!(click_spot(
        &mut app,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Jam)
    ));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(!app.jam_scale_menu_open);
    assert_eq!(app.screen, Screen::Jam);

    // Clicking outside the dropdown closes it without launching a clip.
    assert!(click_spot(
        &mut app,
        Action::ScaleMenuToggle(ScaleMenuAnchor::Jam)
    ));
    let clip = {
        let (_, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        spots
            .iter()
            .find(|h| h.action == Action::JamClip(0))
            .cloned()
            .expect("clip 0")
    };
    let before = app.lock().song_pos;
    app.handle_mouse(clip.x + clip.w / 2, clip.y + clip.h / 2, true, false, None);
    assert!(!app.jam_scale_menu_open);
    assert_eq!(app.lock().song_pos, before);
    assert!(!app.lock().playing);
}

#[test]
fn jam_pages_navigation_with_many_orders() {
    let mut m = build_demo_song();
    m.orders = (0..70).map(|i| (i % m.patterns.len()) as u16).collect();
    let mut app = make_app(m);
    app.execute_action(Action::Tab(Screen::Jam));
    assert_eq!(app.jam_page, 0);
    assert_eq!(app.jam_page_count(70), 2);
    app.execute_action(Action::JamPageNext);
    assert_eq!(app.jam_page, 1);
    // The second page exposes clips 40..69.
    assert!(click_spot(&mut app, Action::JamClip(65)));
    assert_eq!(app.lock().song_pos, 65);
    app.execute_action(Action::JamPagePrev);
    assert_eq!(app.jam_page, 0);
    app.execute_action(Action::Stop);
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
fn pause_button_and_keys_freeze_and_resume_transport() {
    let mut app = make_app(build_demo_song());
    app.execute_action(Action::PlaySong);
    assert!(app.lock().playing && !app.lock().paused);

    // Top-bar PAUSE button pauses and turns into RESUME.
    assert!(click_spot(&mut app, Action::PauseResume));
    assert!(app.lock().paused);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("press Space to resume"));
    assert!(click_spot(&mut app, Action::PauseResume));
    assert!(!app.lock().paused);

    // P and Pause keys toggle pause while preserving the playing transport.
    app.handle_keys(&[Key::P], false, false);
    assert!(app.lock().paused && app.lock().playing);
    app.handle_keys(&[Key::P], false, false);
    assert!(!app.lock().paused);
    app.handle_keys(&[Key::Pause], false, false);
    assert!(app.lock().paused);

    // Restarting playback clears pause; stopping also clears it.
    app.execute_action(Action::PlaySong);
    assert!(!app.lock().paused && app.lock().playing);
    app.handle_keys(&[Key::P], false, false);
    assert!(app.lock().paused);
    app.execute_action(Action::Stop);
    assert!(!app.lock().paused && !app.lock().playing);

    // Pausing while stopped is a no-op with a helpful status message.
    app.handle_keys(&[Key::P], false, false);
    assert!(!app.lock().paused);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Nothing is playing"));
}

#[test]
fn song_info_dialog_shows_metadata_and_edits_author_tracker() {
    let mut m = Module::new(4);
    m.name = "Info Song".into();
    m.tracker = "Author One".into();
    let mut app = make_app(m);

    // I opens Song Info; the top-bar song name hotspot does too.
    app.handle_keys(&[Key::I], false, false);
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(frame.px.len(), SCREEN_W * SCREEN_H);
    assert!(frame.px.iter().any(|&p| p != 0));
    assert!(spots.iter().any(|h| h.action == Action::SongInfoName));
    assert!(spots.iter().any(|h| h.action == Action::SongInfoTracker));
    assert!(spots.iter().any(|h| h.action == Action::SongInfoClose));

    // Edit Author/Tracker through the prompt.
    assert!(click_spot(&mut app, Action::SongInfoTracker));
    match &app.dialog {
        Some(Dialog::Prompt { value, max_len, .. }) => {
            assert_eq!(value, "Author One");
            assert_eq!(*max_len, 20);
        }
        other => panic!("expected prompt, got {other:?}"),
    }
    for _ in 0..10 {
        app.handle_keys(&[Key::Backspace], false, false);
    }
    app.handle_keys(&[Key::L, Key::O, Key::O, Key::P], false, false);
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.tracker, "loop");
    assert!(app.lock().module.modified);
    assert!(app.status_message().unwrap_or("").contains("Renamed"));

    // Rename Name opens the existing name prompt and Esc cancels cleanly.
    app.handle_keys(&[Key::I], false, false);
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));
    assert!(click_spot(&mut app, Action::SongInfoName));
    assert!(matches!(
        &app.dialog,
        Some(Dialog::Prompt { value, .. }) if value == "Info Song"
    ));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.name, "Info Song");

    // Top-bar title click opens the song/folder dialog even without a path.
    assert!(click_spot(&mut app, Action::SongList));
    assert!(matches!(app.dialog, Some(Dialog::SongList(_))));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(click_spot(&mut app, Action::SongList));
    assert!(click_spot(&mut app, Action::SongListInfo));
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));
    assert!(click_spot(&mut app, Action::SongInfoClose));
    assert!(app.dialog.is_none());
}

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

fn drag_scrollbar_down_up(app: &mut App, x: i32, y_start: i32, y_end: i32) {
    app.handle_mouse(x, y_start, true, false, None);
    app.handle_mouse(x, y_end, true, false, None);
    app.handle_mouse(x, y_end, false, false, None);
}

#[test]
fn save_dialog_arrow_keys_move_filename_cursor() {
    let dir = temp_dir("save_cursor");
    let mut app = make_app(build_demo_song());
    app.last_dir = dir;
    app.lock().module.name = "Tiny Test".into();
    app.handle_keys(&[Key::F10], false, false);
    let (name, cursor) = match &app.dialog {
        Some(Dialog::File(st)) => {
            assert!(st.filename_focus);
            (st.filename.clone(), st.filename_cursor)
        }
        other => panic!("expected save dialog, got {other:?}"),
    };
    assert_eq!(name, "Tiny_Test.xm");
    assert_eq!(cursor, name.chars().count());

    // Left arrows move the cursor back; typing inserts at the cursor.
    app.handle_keys(&[Key::Left], false, false);
    app.handle_keys(&[Key::Left], false, false);
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("save dialog closed");
        };
        assert_eq!(st.filename_cursor, 10);
    }
    app.handle_keys(&[Key::Key9], false, false);
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("save dialog closed");
        };
        assert_eq!(st.filename, "Tiny_Test.9xm");
        assert_eq!(st.filename_cursor, 11);
    }

    // Home/End jump; Delete removes at cursor, Backspace removes before.
    app.handle_keys(&[Key::Home], false, false);
    app.handle_keys(&[Key::Delete], false, false);
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("save dialog closed");
        };
        assert_eq!(st.filename, "iny_Test.9xm");
        assert_eq!(st.filename_cursor, 0);
    }
    app.handle_keys(&[Key::End], false, false);
    app.handle_keys(&[Key::Backspace], false, false);
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("save dialog closed");
        };
        assert_eq!(st.filename, "iny_Test.9x");
        assert_eq!(st.filename_cursor, st.filename.chars().count());
    }
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(
        match &app.dialog {
            Some(Dialog::File(st)) => st.filename_cursor,
            _ => panic!("save dialog closed"),
        },
        10
    );
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(
        match &app.dialog {
            Some(Dialog::File(st)) => st.filename_cursor,
            _ => panic!("save dialog closed"),
        },
        11
    );

    // Long names keep the cursor visible while rendering at any position.
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.set_filename(format!("{}.xm", "a".repeat(60)));
        st.filename_cursor_home();
    }
    for _ in 0..60 {
        app.handle_keys(&[Key::Right], false, false);
    }
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn scrollbars_click_drag_for_files_orders_pattern_and_lane_picker() {
    // ---- File dialog list scrollbar ------------------------------------
    let mut app = make_app(Module::new(4));
    let entries: Vec<FileEntry> = (0..60)
        .map(|i| FileEntry {
            name: format!("file_{i:02}.xm"),
            path: PathBuf::from(format!("/tmp/file_{i:02}.xm")),
            is_dir: false,
        })
        .collect();
    app.dialog = Some(Dialog::File(FileState {
        mode: FileMode::OpenModule,
        dir: PathBuf::from("/tmp"),
        entries,
        selected: 0,
        scroll: 0,
        filename: String::new(),
        filename_cursor: 0,
        filename_focus: false,
        location: "/tmp".into(),
        location_cursor: 4,
        location_focus: false,
        error: None,
        marked: Vec::new(),
        anchor: 0,
        group_import: false,
        import_as_new: false,
    }));
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let fx = FILE_SCROLL_X + 3;
    let f_bottom = FILE_SCROLL_Y + FILE_SCROLL_H - 8;
    app.handle_mouse(fx, f_bottom, true, false, None);
    app.handle_mouse(fx, f_bottom, false, false, None);
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("file dialog closed");
        };
        assert!(
            st.scroll > 10,
            "clicking file track should scroll: {}",
            st.scroll
        );
        assert!(st.selected >= st.scroll);
        assert!(st.selected < st.scroll + 20);
    }
    // Drag the thumb to the top of the track.
    let (thumb_top, _) = loomtrak::ui::layout::vscroll_thumb(
        FILE_SCROLL_Y,
        FILE_SCROLL_H,
        60,
        20,
        match &app.dialog {
            Some(Dialog::File(st)) => st.scroll,
            _ => 0,
        },
    );
    drag_scrollbar_down_up(&mut app, fx, thumb_top + 3, FILE_SCROLL_Y + 2);
    if let Some(Dialog::File(st)) = app.dialog.as_ref() {
        assert_eq!(st.scroll, 0, "drag to top should return to first page");
        assert!(st.selected < 20);
    }
    app.dialog = None;

    // ---- Sidebar instrument list + order lists (deck, Orders screen) ---
    let mut m = Module::new(4);
    m.orders = vec![0; 70];
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    // Sidebar instrument scrollbar track jump near bottom.
    let sx = SIDEBAR_INSTRUMENTS_SCROLL_X + 3;
    app.handle_mouse(
        sx,
        SIDEBAR_INSTRUMENTS_SCROLL_Y + SIDEBAR_INSTRUMENTS_SCROLL_H - 8,
        true,
        false,
        None,
    );
    app.handle_mouse(
        sx,
        SIDEBAR_INSTRUMENTS_SCROLL_Y + SIDEBAR_INSTRUMENTS_SCROLL_H - 8,
        false,
        false,
        None,
    );
    assert!(app.side_instr_scroll > 0);
    let sel_idx = app.selected_instrument as usize - 1;
    assert!(sel_idx >= app.side_instr_scroll);
    assert!(sel_idx < app.side_instr_scroll + SIDEBAR_INSTRUMENTS_VISIBLE);

    // Deck order scrollbar.
    let dx = DECK_ORDER_SCROLL_X + 3;
    app.handle_mouse(
        dx,
        DECK_ORDER_SCROLL_Y + DECK_ORDER_SCROLL_H - 6,
        true,
        false,
        None,
    );
    app.handle_mouse(
        dx,
        DECK_ORDER_SCROLL_Y + DECK_ORDER_SCROLL_H - 6,
        false,
        false,
        None,
    );
    assert!(app.deck_order_scroll > 0);
    assert!(app.selected_order < app.deck_order_scroll + DECK_ORDER_VISIBLE);

    // Wheel over the deck order list steps selection on any screen.
    app.selected_order = 0;
    app.select_order(0);
    app.screen = Screen::Instrument;
    app.handle_mouse(470, 60, false, false, Some((0.0, -1.0)));
    assert_eq!(app.selected_order, 1);

    // F12 SONG pattern-usage vertical scrollbar, track jump + thumb drag back up.
    {
        let mut eng = app.lock();
        while eng.module.patterns.len() < 70 {
            eng.module.patterns.push(Pattern::new(64, 4));
        }
    }
    app.screen = Screen::Orders;
    let ox = ORDERS_SCROLL_X + 3;
    app.handle_mouse(
        ox,
        ORDERS_SCROLL_Y + ORDERS_SCROLL_H - 10,
        true,
        false,
        None,
    );
    app.handle_mouse(
        ox,
        ORDERS_SCROLL_Y + ORDERS_SCROLL_H - 10,
        false,
        false,
        None,
    );
    assert!(app.order_scroll > 0);
    let (thumb_top, _) = loomtrak::ui::layout::vscroll_thumb(
        ORDERS_SCROLL_Y,
        ORDERS_SCROLL_H,
        70,
        ORDERS_VISIBLE,
        app.order_scroll,
    );
    drag_scrollbar_down_up(&mut app, ox, thumb_top + 3, ORDERS_SCROLL_Y + 2);
    assert_eq!(app.order_scroll, 0);

    // ---- Pattern rows vertical scrollbar --------------------------------
    let mut m = Module::new(4);
    m.patterns[0].resize_rows(64, 4);
    let mut app = make_app(m);
    app.screen = Screen::Pattern;
    app.cursor_row = 5;
    app.scroll_row = 0;
    let px = PATTERN_ROWS_SCROLL_X + 3;
    let p_bottom = PAT_ROWS_Y + PATTERN_ROWS_SCROLL_H - 8;
    app.handle_mouse(px, p_bottom, true, false, None);
    app.handle_mouse(px, p_bottom, false, false, None);
    assert!(app.scroll_row > 0);
    assert!(app.cursor_row >= app.scroll_row);
    assert!(app.cursor_row < app.scroll_row + PAT_VISIBLE_ROWS);
    let (thumb_top, _) = loomtrak::ui::layout::vscroll_thumb(
        PAT_ROWS_Y,
        PATTERN_ROWS_SCROLL_H,
        64,
        PAT_VISIBLE_ROWS,
        app.scroll_row,
    );
    drag_scrollbar_down_up(&mut app, px, thumb_top + 3, PAT_ROWS_Y + 2);
    assert_eq!(app.scroll_row, 0);
    assert!(app.cursor_row < PAT_VISIBLE_ROWS);

    // ---- Lane picker modal scrollbar ------------------------------------
    let mut m = Module::new(4);
    for _ in 0..30 {
        m.patterns.push(Pattern::new(16, 4));
    }
    let mut app = make_app(m);
    app.screen = Screen::Arranger;
    app.execute_action(Action::ArrangerPickLane);
    assert!(matches!(app.dialog, Some(Dialog::LanePicker(_))));
    let _ = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let lx = LANE_PICKER_SCROLL_X + 3;
    let l_bottom = LANE_PICKER_SCROLL_Y + LANE_PICKER_SCROLL_H - 10;
    app.handle_mouse(lx, l_bottom, true, false, None);
    app.handle_mouse(lx, l_bottom, false, false, None);
    match &app.dialog {
        Some(Dialog::LanePicker(st)) => {
            assert!(st.scroll > 0);
            assert!(st.selected >= st.scroll);
            assert!(st.selected < st.scroll + LANE_PICKER_VISIBLE);
        }
        other => panic!("expected lane picker, got {other:?}"),
    }
    let total = 2 + 30;
    let (thumb_top, _) = loomtrak::ui::layout::vscroll_thumb(
        LANE_PICKER_SCROLL_Y,
        LANE_PICKER_SCROLL_H,
        total,
        LANE_PICKER_VISIBLE,
        match &app.dialog {
            Some(Dialog::LanePicker(st)) => st.scroll,
            _ => 0,
        },
    );
    drag_scrollbar_down_up(&mut app, lx, thumb_top + 3, LANE_PICKER_SCROLL_Y + 2);
    match &app.dialog {
        Some(Dialog::LanePicker(st)) => assert_eq!(st.scroll, 0),
        other => panic!("expected lane picker, got {other:?}"),
    }
}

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
fn gui_mod_export_dialog_and_roundtrip() {
    let dir = temp_dir("modexport");
    // A simple 4-channel module converts without warnings.
    let mut m = Module::new(4);
    m.name = "Simple Mod".into();
    m.orders = vec![0, 0];
    let mut ins = Instrument::default();
    ins.name = "Wave".into();
    ins.samples.push(Sample {
        name: "Wave".into(),
        data: (0..200).map(|i| ((i as f32) * 0.1).sin() * 0.5).collect(),
        volume: 60,
        finetune: 0,
        panning: 128,
        rel_note: 0,
        loop_start: 0,
        loop_length: 0,
        loop_type: LoopType::None,
        bits: 16,
        generator: None,
    });
    ins.sample_map = [0; 96];
    m.instruments[0] = ins;
    m.patterns[0].set(
        0,
        0,
        4,
        Cell {
            note: 49,
            instrument: 1,
            volume: 0x30,
            effect: 0,
            param: 0,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        4,
        1,
        4,
        Cell {
            note: 55,
            instrument: 1,
            volume: 0,
            effect: FX_VOLUME_SLIDE,
            param: 0x02,
            ..Cell::default()
        },
    );
    let mut app = make_app(m);
    app.last_dir = dir.clone();
    app.execute_action(Action::ExportMod);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::ExportMod);
            assert_eq!(st.filename, "Simple_Mod.mod");
        }
        _ => panic!("expected export dialog"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert!(
        app.dialog.is_none(),
        "clean export should not show warnings: {:?}",
        app.dialog
    );
    let path = dir.join("Simple_Mod.mod");
    assert!(path.exists());
    let loaded = ft4_load_mod(&path);
    assert_eq!(loaded.name, "Simple Mod");
    assert_eq!(loaded.orders, vec![0, 0]);
    assert_eq!(loaded.channels, 4);
    let c0 = loaded.patterns[0].get(0, 0, 4);
    assert_eq!(c0.note, 49);
    assert_eq!(c0.instrument, 1);
    assert_eq!(c0.effect, FX_SET_VOLUME);
    assert_eq!(c0.param, 0x20);
    let c1 = loaded.patterns[0].get(4, 1, 4);
    assert_eq!(c1.note, 55);
    assert_eq!(c1.effect, FX_VOLUME_SLIDE);
    let smp = &loaded.instruments[0].samples[0];
    assert_eq!(smp.data.frames(), 200);
    assert_eq!(smp.volume, 60);
    assert_eq!(smp.bits, 8);

    // Exporting the 8-channel demo produces warnings in a message dialog.
    let mut app = make_app(build_demo_song());
    app.last_dir = dir.clone();
    app.execute_action(Action::ExportMod);
    app.handle_keys(&[Key::Enter], false, false);
    assert!(
        matches!(app.dialog, Some(Dialog::Message { .. })),
        "expected warning dialog"
    );
    let demo_mod = dir.join("Neon_Circuit.mod");
    assert!(demo_mod.exists());
    let loaded_demo = ft4_load_mod(&demo_mod);
    assert_eq!(loaded_demo.channels, 4);
    assert_eq!(loaded_demo.orders.len(), 6);
    // Enter closes the warning dialog.
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
}

fn ft4_load_mod(path: &std::path::Path) -> Module {
    loomtrak::modfile::load_mod(path).unwrap()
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
fn close_request_prompts_unsaved_and_cancel_discard_work() {
    let mut app = make_app(build_demo_song());
    assert!(!app.module_modified());
    // A clean song closes immediately without a prompt.
    assert!(!app.handle_window_close_request());
    assert!(app.quit);
    assert!(app.dialog.is_none());

    app.quit = false;
    app.lock().module.modified = true;
    assert!(app.handle_window_close_request());
    assert!(matches!(app.dialog, Some(Dialog::CloseConfirm { .. })));
    assert!(!app.quit);
    // Repeated close requests keep the prompt alive rather than exiting.
    assert!(app.handle_window_close_request());
    assert!(matches!(app.dialog, Some(Dialog::CloseConfirm { .. })));
    assert!(!app.quit);

    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for action in [Action::CloseSave, Action::CloseDiscard, Action::CloseCancel] {
        assert!(
            spots.iter().any(|h| h.action == action),
            "missing close prompt button {action:?}"
        );
    }

    // Esc cancels the close and keeps the song open.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(!app.quit);
    assert!(app.module_modified());

    // Cancelling the close prompt restores a dialog that was open before.
    app.dialog = Some(Dialog::Message {
        title: "Existing dialog".into(),
        lines: vec!["Keep me".into()],
        error: false,
    });
    assert!(app.handle_window_close_request());
    assert!(matches!(app.dialog, Some(Dialog::CloseConfirm { .. })));
    assert!(click_spot(&mut app, Action::CloseCancel));
    assert!(
        matches!(app.dialog, Some(Dialog::Message { ref title, .. }) if title == "Existing dialog")
    );
    app.dialog = None;
    assert!(!app.quit);
    assert!(app.module_modified());

    // Clicking Cancel does the same.
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseCancel));
    assert!(app.dialog.is_none());
    assert!(!app.quit);

    // Clicking Don't Save exits and drops the edits.
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseDiscard));
    assert!(app.dialog.is_none());
    assert!(app.quit);
}

#[test]
fn close_save_saves_native_songs_and_waits_for_untitled_save_dialog() {
    let dir = temp_dir("close_save");
    let project = dir.join("close_project.loomtrak");
    let mut m = build_demo_song();
    m.path = Some(project.clone());
    m.modified = true;
    let mut app = make_app(m);
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseSave));
    assert!(app.quit);
    assert!(!app.module_modified());
    assert!(project.exists());
    assert!(app.dialog.is_none());

    // Existing XM songs save in place too. The demo song carries Sound Lab
    // recipes, which only .loomtrak projects keep: the XM is written, the
    // song stays "unsaved" for that project-only data, and closing continues
    // with the lossless project save instead of exiting silently.
    let xm = dir.join("close_song.xm");
    let mut m = build_demo_song();
    m.path = Some(xm.clone());
    m.modified = true;
    let mut app = make_app(m);
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseSave));
    assert!(xm.exists());
    assert!(!app.quit);
    assert!(app.pending_quit_after_save);
    assert!(app.module_modified());
    assert!(
        matches!(app.dialog, Some(Dialog::File(ref st)) if st.mode == FileMode::SaveProject),
        "lossy close-save must offer a .loomtrak project save"
    );
    assert!(app
        .status_message()
        .is_some_and(|s| s.contains("Ctrl+Shift+S") || s.contains(".loomtrak projects")));
    // Esc keeps LoomTrak open with the XM saved and nothing marked pending.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(!app.pending_quit_after_save);
    assert!(!app.quit);
    assert!(app.module_modified());
    // Completing the project save exits with everything stored.
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseSave));
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.dir = dir.clone();
        st.filename = "close_song.loomtrak".into();
        st.filename_cursor = st.filename.chars().count();
    } else {
        panic!("expected save project file dialog");
    }
    assert!(click_spot(&mut app, Action::FileConfirm));
    assert!(app.quit);
    assert!(!app.pending_quit_after_save);
    assert!(!app.module_modified());
    assert!(dir.join("close_song.loomtrak").exists());

    // A plain XM song without project-only data still closes on one save.
    let plain_xm = dir.join("close_plain.xm");
    let mut m = Module::new(4);
    m.instruments[0].name = "PLAIN".into();
    m.instruments[0].add_sample(Sample {
        name: "tone".into(),
        data: vec![0.5; 64].into(),
        ..Sample::default()
    });
    m.path = Some(plain_xm.clone());
    m.modified = true;
    let mut app = make_app(m);
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseSave));
    assert!(app.quit);
    assert!(!app.module_modified());
    assert!(plain_xm.exists());
    assert!(app.dialog.is_none());

    // Saving such a song as XM by hand clears the unsaved flag...
    let lossy_xm = dir.join("lossy.xm");
    let mut m = build_demo_song();
    m.modified = true;
    let mut app = make_app(m);
    app.perform_save(lossy_xm.clone(), FileMode::SaveModule);
    assert!(lossy_xm.exists());
    assert!(
        app.module_modified(),
        "project-only data must stay unsaved after a lossy XM save"
    );
    assert!(app.dialog.is_none());
    // ...and the window-close prompt still protects it.
    assert!(app.handle_window_close_request());
    assert!(matches!(app.dialog, Some(Dialog::CloseConfirm { .. })));

    // Untitled songs open the Save dialog and wait; cancelling clears the
    // pending exit so a later normal save cannot quit unexpectedly.
    let mut app = make_app(build_demo_song());
    app.lock().module.modified = true;
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseSave));
    assert!(!app.quit);
    assert!(app.pending_quit_after_save);
    assert!(matches!(app.dialog, Some(Dialog::File(ref st)) if st.mode == FileMode::SaveModule));
    // Closing again while the save dialog is open keeps it alive.
    assert!(app.handle_window_close_request());
    assert!(app.pending_quit_after_save);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(!app.pending_quit_after_save);
    assert!(!app.quit);
    assert!(app.module_modified());

    // Save through the file dialog commits and then exits. The untitled demo
    // song is lossy as XM, so the project save follows; cancelling it keeps
    // the app open, completing it exits.
    assert!(app.handle_window_close_request());
    assert!(click_spot(&mut app, Action::CloseSave));
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.dir = dir.clone();
        st.filename = "quit_untitled.xm".into();
        st.filename_cursor = st.filename.chars().count();
    } else {
        panic!("expected save file dialog");
    }
    assert!(click_spot(&mut app, Action::FileConfirm));
    assert!(dir.join("quit_untitled.xm").exists());
    assert!(!app.quit);
    assert!(app.pending_quit_after_save);
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        assert_eq!(st.mode, FileMode::SaveProject);
        st.dir = dir.clone();
        st.filename = "quit_untitled.loomtrak".into();
        st.filename_cursor = st.filename.chars().count();
    } else {
        panic!("expected save project file dialog after the lossy XM save");
    }
    assert!(click_spot(&mut app, Action::FileConfirm));
    assert!(app.quit);
    assert!(!app.pending_quit_after_save);
    assert!(!app.module_modified());
    assert!(dir.join("quit_untitled.loomtrak").exists());
}

#[test]
fn new_module_and_folder_navigation_reset_popups_and_skip_unreadable_songs() {
    let dir = temp_dir("nav_reset");
    // Three songs in name order; the middle one is not a loadable module.
    loomtrak::save_module(&dir.join("a_song.xm"), &build_demo_song()).unwrap();
    std::fs::write(dir.join("b_broken.xm"), b"not a module at all").unwrap();
    loomtrak::save_module(&dir.join("c_song.xm"), &build_demo_song()).unwrap();

    // Ctrl+N on a song with an open GRID palette popup and pattern menu.
    let mut app = make_app(build_demo_song());
    app.grid_palette_popup = Some(GridPalettePopup {
        x: 10,
        y: 10,
        hover: None,
    });
    app.pattern_menu_open = true;
    app.pattern_menu_marks.push(0);
    app.num_edit = None;
    app.selected_field = Some(NumField::SmpVolume);
    app.push_module_undo("edit");
    assert!(app.can_undo());
    app.new_module();
    assert!(
        app.grid_palette_popup.is_none(),
        "Ctrl+N must close the GRID palette popup"
    );
    assert!(app.grid_note_picker.is_none());
    assert!(!app.pattern_menu_open, "Ctrl+N must close the pattern menu");
    assert!(app.pattern_menu_marks.is_empty());
    assert!(app.selected_field.is_none());
    assert!(!app.can_undo());
    assert!(app.dialog.is_none());

    // Folder navigation must step past a song that fails to load.
    let mut m = build_demo_song();
    m.path = Some(dir.join("a_song.xm"));
    let mut app = make_app(m);
    app.refresh_song_folder_nav();
    assert_eq!(app.song_folder_nav, Some((0, 3)));
    app.song_step(1);
    // a_song is unmodified, so b_broken is opened directly and fails.
    assert!(
        matches!(app.dialog, Some(Dialog::Message { ref title, .. }) if title == "Load failed")
    );
    assert_eq!(
        app.lock().module.path.as_deref(),
        Some(dir.join("a_song.xm").as_path())
    );
    app.dialog = None;
    // Without the fix this would retry b_broken forever.
    app.song_step(1);
    assert!(
        app.dialog.is_none(),
        "third song must load after skipping the broken one"
    );
    assert_eq!(
        app.lock().module.path.as_deref(),
        Some(dir.join("c_song.xm").as_path())
    );
    assert!(
        app.folder_nav_anchor.is_none(),
        "a successful load clears the navigation anchor"
    );
    // Wraps around from the last song to the first.
    app.song_step(1);
    assert_eq!(
        app.lock().module.path.as_deref(),
        Some(dir.join("a_song.xm").as_path())
    );
    // Backwards navigation skips it as well.
    app.song_step(-1);
    assert_eq!(
        app.lock().module.path.as_deref(),
        Some(dir.join("c_song.xm").as_path())
    );
    app.song_step(-1);
    assert!(
        matches!(app.dialog, Some(Dialog::Message { ref title, .. }) if title == "Load failed")
    );
    app.dialog = None;
    app.song_step(-1);
    assert_eq!(
        app.lock().module.path.as_deref(),
        Some(dir.join("a_song.xm").as_path())
    );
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
fn midi_keyboard_preview_recording_and_sustain() {
    let mut app = make_app(build_demo_song());
    // F3 preview without touching the pattern.
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    assert!(app.preview_active);
    assert_eq!(app.preview_note, Some(49)); // middle C = C-4
    let mut buf = vec![0.0f32; 256];
    app.lock().render(&mut buf);
    assert!(buf.iter().any(|v| v.abs() > 0.0));
    app.update_preview_hold(&[]); // MIDI note still held: must not stop preview
    assert!(app.preview_active);
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 60,
    });
    assert!(!app.preview_active);

    // Out-of-range MIDI notes are ignored.
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 5,
        velocity: 90,
    });
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 120,
        velocity: 90,
    });
    assert!(!app.preview_active);

    // Sustain pedal holds released notes until pedal up.
    app.handle_midi_event(MidiEvent::ControlChange {
        channel: 0,
        controller: 64,
        value: 127,
    });
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 60,
    });
    assert!(app.preview_active, "sustain pedal keeps the note sounding");
    app.handle_midi_event(MidiEvent::ControlChange {
        channel: 0,
        controller: 64,
        value: 0,
    });
    assert!(!app.preview_active);

    // Pattern EDIT + note column records incoming MIDI notes and advances.
    app.screen = Screen::Pattern;
    app.edit_mode = true;
    app.cursor_row = 0;
    app.cursor_channel = 0;
    app.cursor_pos = 0;
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 62,
        velocity: 100,
    });
    assert_eq!(app.lock().module.patterns[0].get(0, 0, 4).note, 51); // D-4
    assert_eq!(app.cursor_row, 1);
    assert!(app.preview_active);
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 62,
    });
    assert!(!app.preview_active);

    // Dialogs swallow MIDI events.
    app.dialog = Some(Dialog::Message {
        title: "test".into(),
        lines: vec!["busy".into()],
        error: false,
    });
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    assert!(!app.preview_active);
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
fn live_record_button_midi_and_keyboard_while_playing() {
    // 50000 Hz, 250 BPM, speed 1 => exactly 500 frames per row.
    let mut m = Module::new(2);
    m.channels = 2;
    m.speed = 1;
    m.bpm = 250;
    m.patterns[0].resize_rows(64, 2);
    let engine = Arc::new(Mutex::new(Engine::new(m, 50000)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.screen = Screen::Pattern;
    app.cursor_channel = 1;
    app.cursor_row = 10;
    app.cursor_pos = 3; // live record works outside the note column

    // The top-bar REC button arms live recording.
    assert!(click_spot(&mut app, Action::ToggleRecord));
    assert!(app.live_record);

    app.execute_action(Action::PlayPattern);
    assert_eq!(app.lock().row, 0);
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, 1, 2);
        assert_eq!(cell.note, 49); // C-4
        assert_eq!(cell.instrument, 1);
    }
    assert_eq!(
        app.cursor_row, 10,
        "live record must not move the edit cursor"
    );
    assert!(app.preview_active);

    // Advance two rows and release: note-off lands at the release row.
    {
        let mut buf = vec![0.0f32; 2 * (2 * 500 + 1)];
        app.lock().render(&mut buf);
    }
    assert_eq!(app.lock().row, 2);
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 60,
    });
    {
        let eng = app.lock();
        assert_eq!(eng.module.patterns[0].get(0, 1, 2).note, 49);
        assert_eq!(eng.module.patterns[0].get(2, 1, 2).note, NOTE_OFF);
        assert_eq!(eng.module.patterns[0].get(2, 1, 2).instrument, 0);
    }
    assert!(!app.preview_active);

    // Computer-keyboard piano keys live-record too (even with cursor in FX).
    app.cursor_channel = 0;
    app.handle_keys(&[Key::Z], false, false);
    assert_eq!(app.lock().module.patterns[0].get(2, 0, 2).note, 49);
    assert!(app.preview_active);
    assert_eq!(app.cursor_row, 10);
    {
        let mut buf = vec![0.0f32; 2 * (2 * 500 + 1)];
        app.lock().render(&mut buf);
    }
    assert_eq!(app.lock().row, 4);
    app.update_preview_hold(&[]);
    assert_eq!(app.lock().module.patterns[0].get(4, 0, 2).note, NOTE_OFF);
    assert!(!app.preview_active);

    // Disarming REC turns live recording off again.
    app.execute_action(Action::ToggleRecord);
    assert!(!app.live_record);
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 64,
        velocity: 100,
    });
    assert_eq!(app.lock().module.patterns[0].get(4, 0, 2).note, NOTE_OFF);
    assert_eq!(app.lock().module.patterns[0].get(5, 0, 2).note, 0);
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 64,
    });
    app.execute_action(Action::Stop);
}

#[test]
fn live_record_targets_playing_pattern_and_waits_for_sustain_release() {
    let mut m = Module::new(1);
    m.channels = 1;
    m.speed = 1;
    m.bpm = 250;
    m.patterns[0].resize_rows(64, 1);
    m.patterns.push(Pattern::new(64, 1));
    m.orders = vec![0, 1];
    let engine = Arc::new(Mutex::new(Engine::new(m, 50000)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.screen = Screen::Pattern;
    app.selected_order = 0; // view deliberately left on pattern 0
    app.cursor_channel = 0;
    app.cursor_row = 12;
    app.cursor_pos = 0;

    app.execute_action(Action::ToggleRecord);
    app.execute_action(Action::PlaySong);
    {
        let mut buf = vec![0.0f32; 2 * (65 * 500 + 1)];
        app.lock().render(&mut buf);
    }
    let (song_pos, row) = {
        let eng = app.lock();
        (eng.song_pos, eng.row)
    };
    assert_eq!(song_pos, 1);
    assert_eq!(row, 1);

    app.handle_midi_event(MidiEvent::ControlChange {
        channel: 0,
        controller: 64,
        value: 127,
    });
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 67,
        velocity: 100,
    });
    // Written into the *playing* pattern (pattern 1), not the viewed one.
    assert_eq!(app.lock().module.patterns[1].get(1, 0, 1).note, 56); // G-4
    assert_eq!(app.lock().module.patterns[0].get(1, 0, 1).note, 0);

    // Releasing under sustain waits; pedal-up writes OFF at the release row.
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 67,
    });
    assert_eq!(app.lock().module.patterns[1].get(2, 0, 1).note, 0);
    {
        let mut buf = vec![0.0f32; 2 * (2 * 500 + 1)];
        app.lock().render(&mut buf);
    }
    assert_eq!(app.lock().row, 3);
    app.handle_midi_event(MidiEvent::ControlChange {
        channel: 0,
        controller: 64,
        value: 0,
    });
    assert_eq!(app.lock().module.patterns[1].get(1, 0, 1).note, 56);
    assert_eq!(app.lock().module.patterns[1].get(3, 0, 1).note, NOTE_OFF);

    // Stopping clears held live-record state and releases the preview.
    app.execute_action(Action::Stop);
    assert!(app.live_recorded.is_empty());
    assert!(app.live_record, "REC stays armed until toggled off");
    app.execute_action(Action::ToggleRecord);
    assert!(!app.live_record);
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

fn launchkey_cc(controller: u8, value: u8) -> MidiInputEvent {
    MidiInputEvent {
        event: MidiEvent::ControlChange {
            channel: 15,
            controller,
            value,
        },
        port: MidiPortKind::LaunchkeyDaw,
    }
}

fn launchkey_note(channel: u8, note: u8, velocity: u8) -> MidiInputEvent {
    MidiInputEvent {
        event: MidiEvent::NoteOn {
            channel,
            note,
            velocity,
        },
        port: MidiPortKind::LaunchkeyDaw,
    }
}

#[test]
fn launchkey_transport_navigation_and_knobs() {
    let mut m = Module::new(4);
    m.channels = 4;
    m.orders = vec![0, 0];
    m.patterns[0].resize_rows(64, 4);
    let engine = Arc::new(Mutex::new(Engine::new(m, 44100)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.screen = Screen::Pattern;
    app.cursor_row = 0;
    app.cursor_channel = 0;

    // Play toggles transport (Play from cursor; second press stops).
    app.handle_midi_input_event(launchkey_cc(115, 127));
    assert!(app.lock().playing);
    assert_eq!(app.lock().mode, loomtrak::engine::PlayMode::Song);
    app.handle_midi_input_event(launchkey_cc(115, 127));
    assert!(!app.lock().playing);

    // Shift+Play loops the current pattern.
    app.handle_midi_input_event(launchkey_cc(108, 127));
    assert!(app.launchkey_shift);
    app.handle_midi_input_event(launchkey_cc(115, 127));
    assert!(app.lock().playing);
    assert_eq!(app.lock().mode, loomtrak::engine::PlayMode::Pattern);
    app.execute_action(Action::Stop);
    app.handle_midi_input_event(launchkey_cc(108, 0));
    assert!(!app.launchkey_shift);

    // Record arms live recording and starts a pattern loop when stopped.
    app.handle_midi_input_event(launchkey_cc(117, 127));
    assert!(app.live_record);
    assert!(app.lock().playing);
    assert_eq!(app.lock().mode, loomtrak::engine::PlayMode::Pattern);
    app.handle_midi_input_event(launchkey_cc(117, 127));
    assert!(!app.live_record);
    assert!(app.lock().playing, "record disarm leaves playback running");
    app.execute_action(Action::Stop);

    // Scene Launch (>) starts pattern playback.
    app.handle_midi_input_event(launchkey_cc(104, 127));
    assert!(app.lock().playing);
    assert_eq!(app.lock().mode, loomtrak::engine::PlayMode::Pattern);
    app.execute_action(Action::Stop);

    // Shift + Arp/Fixed Chord (CC103/102) steps channels; plain press ignores.
    app.cursor_channel = 0;
    app.handle_midi_input_event(launchkey_cc(103, 127));
    assert_eq!(app.cursor_channel, 0);
    app.handle_midi_input_event(launchkey_cc(108, 127));
    app.handle_midi_input_event(launchkey_cc(103, 127));
    assert_eq!(app.cursor_channel, 3);
    app.handle_midi_input_event(launchkey_cc(102, 127));
    assert_eq!(app.cursor_channel, 0);
    app.handle_midi_input_event(launchkey_cc(108, 0));

    // Knob 1: Tempo 40..240.
    app.handle_midi_input_event(launchkey_cc(21, 127));
    assert_eq!(app.lock().module.bpm, 240);
    assert_eq!(app.lock().bpm, 240);
    app.handle_midi_input_event(launchkey_cc(21, 0));
    assert_eq!(app.lock().module.bpm, 40);

    // Knob 2: Swing 20..80 (50 = straight).
    app.handle_midi_input_event(launchkey_cc(22, 127));
    assert_eq!(app.lock().swing, 80);
    app.handle_midi_input_event(launchkey_cc(22, 64));
    assert_eq!(app.lock().swing, 50);
    app.handle_midi_input_event(launchkey_cc(22, 0));
    assert_eq!(app.lock().swing, 20);

    // Knob 3: Speed 1..31.
    app.handle_midi_input_event(launchkey_cc(23, 127));
    assert_eq!(app.lock().module.speed, 31);
    assert_eq!(app.lock().speed, 31);
    app.handle_midi_input_event(launchkey_cc(23, 0));
    assert_eq!(app.lock().module.speed, 1);

    // Knob 4: Global volume 0..64.
    app.handle_midi_input_event(launchkey_cc(24, 0));
    assert_eq!(app.lock().global_volume, 0);
    app.handle_midi_input_event(launchkey_cc(24, 127));
    assert_eq!(app.lock().global_volume, 64);

    // Knob 5: Edit step 0..64.
    app.handle_midi_input_event(launchkey_cc(25, 127));
    assert_eq!(app.edit_step, MAX_EDIT_STEP);
    app.handle_midi_input_event(launchkey_cc(25, 0));
    assert_eq!(app.edit_step, 0);

    // Knob 6: Instrument 1..128.
    app.handle_midi_input_event(launchkey_cc(26, 127));
    assert_eq!(app.selected_instrument, MAX_INSTRUMENTS as u8);
    app.handle_midi_input_event(launchkey_cc(26, 0));
    assert_eq!(app.selected_instrument, 1);

    // Knob 7: selected channel.
    app.handle_midi_input_event(launchkey_cc(27, 127));
    assert_eq!(app.cursor_channel, 3);
    app.handle_midi_input_event(launchkey_cc(27, 0));
    assert_eq!(app.cursor_channel, 0);

    // Shift + knob 4 controls master volume; Shift + knob 7 controls the
    // selected channel's mixer fader without moving the cursor channel.
    app.handle_midi_input_event(launchkey_cc(108, 127));
    app.handle_midi_input_event(launchkey_cc(24, 64));
    assert_eq!(app.lock().master_volume, 101);
    assert_eq!(app.lock().global_volume, 64);
    app.cursor_channel = 2;
    app.handle_midi_input_event(launchkey_cc(27, 127));
    assert_eq!(app.lock().channel_volume[2], MAX_CHANNEL_VOLUME);
    assert_eq!(app.cursor_channel, 2);
    app.handle_midi_input_event(launchkey_cc(108, 0));
    assert!(!app.launchkey_shift);
    // Plain knob 4 still changes only XM global volume.
    app.handle_midi_input_event(launchkey_cc(24, 0));
    assert_eq!(app.lock().global_volume, 0);
    assert_eq!(app.lock().master_volume, 101);

    // Knob 8: selected order.
    app.handle_midi_input_event(launchkey_cc(28, 127));
    assert_eq!(app.selected_order, 1);
    app.handle_midi_input_event(launchkey_cc(28, 0));
    assert_eq!(app.selected_order, 0);

    // MIDI real-time Start/Stop from standalone Play button firmware.
    app.handle_midi_event(MidiEvent::RealTime { status: 0xFA });
    assert!(app.lock().playing);
    app.handle_midi_event(MidiEvent::RealTime { status: 0xFC });
    assert!(!app.lock().playing);
}

#[test]
fn launchkey_session_pads_ssm_modes_and_drum_pads() {
    let mut m = Module::new(4);
    m.channels = 4;
    m.orders = vec![0, 0];
    m.patterns[0].resize_rows(64, 4);
    let engine = Arc::new(Mutex::new(Engine::new(m, 44100)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.screen = Screen::Pattern;

    // Default Session layout: top row pads mute channels 1..8 and are not notes.
    assert_eq!(app.launchkey_pad_mode, 2);
    app.handle_midi_input_event(launchkey_note(0, 96, 100));
    assert!(app.lock().mute[0]);
    assert!(!app.preview_active);
    app.handle_midi_input_event(launchkey_note(0, 97, 100));
    assert!(app.lock().mute[1]);
    app.handle_midi_input_event(launchkey_note(0, 96, 0));
    assert!(app.lock().mute[0], "pad release must not toggle again");

    // Stop/Solo/Mute cycles pad modes: CLIPS -> STOP -> SOLO -> MUTE -> CLIPS.
    // Clips mode launches Jam clips from bottom row.
    app.execute_action(Action::Stop);
    app.handle_midi_input_event(launchkey_note(0, 112, 100));
    assert!(app.lock().playing);
    assert_eq!(app.lock().mode, loomtrak::engine::PlayMode::Jam);
    app.execute_action(Action::Stop);

    // STOP mode: bottom pad silences the channel.
    app.handle_midi_input_event(launchkey_cc(105, 127));
    assert_eq!(app.launchkey_ssm_mode, 1);
    app.handle_midi_input_event(launchkey_note(0, 112, 100));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Stopped channel 1"));

    // SOLO mode: bottom pad toggles solo on the channel.
    app.handle_midi_input_event(launchkey_cc(105, 127));
    assert_eq!(app.launchkey_ssm_mode, 2);
    app.handle_midi_input_event(launchkey_note(0, 112, 100));
    assert!(app.lock().solo[0]);

    // MUTE mode: bottom pad toggles mute on the channel.
    app.handle_midi_input_event(launchkey_cc(105, 127));
    assert_eq!(app.launchkey_ssm_mode, 3);
    app.lock().mute[0] = false;
    app.handle_midi_input_event(launchkey_note(0, 112, 100));
    assert!(app.lock().mute[0]);

    // Cycle back to Clips.
    app.handle_midi_input_event(launchkey_cc(105, 127));
    assert_eq!(app.launchkey_ssm_mode, 0);

    // Switching the Launchkey to Drum layout makes pads playable/recordable notes.
    app.handle_midi_input_event(launchkey_cc(3, 1));
    assert_eq!(app.launchkey_pad_mode, 1);
    app.handle_midi_input_event(MidiInputEvent {
        event: MidiEvent::NoteOn {
            channel: 9,
            note: 36,
            velocity: 110,
        },
        port: MidiPortKind::LaunchkeyDaw,
    });
    assert!(app.preview_active);
    assert_eq!(app.preview_note, Some(25)); // MIDI 36 -> XM C-2
    app.handle_midi_input_event(MidiInputEvent {
        event: MidiEvent::NoteOff {
            channel: 9,
            note: 36,
        },
        port: MidiPortKind::LaunchkeyDaw,
    });
    assert!(!app.preview_active);

    // Session layout report comes back from CC3.
    app.handle_midi_input_event(launchkey_cc(3, 2));
    assert_eq!(app.launchkey_pad_mode, 2);
}

#[test]
fn edit_vs_record_modes_are_distinct_and_playback_gates_step_entry() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Pattern;
    app.cursor_row = 0;
    app.cursor_channel = 0;
    app.cursor_pos = 0;

    // Default: EDIT off / REC off -> MIDI and piano keys audition only.
    assert!(!app.edit_mode);
    assert!(!app.live_record);
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    assert!(app.preview_active);
    assert_eq!(app.lock().module.patterns[0].get(0, 0, 4).note, 0);
    assert_eq!(app.cursor_row, 0);
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 60,
    });
    app.handle_keys(&[Key::Z], false, false);
    assert!(app.preview_active);
    assert_eq!(app.lock().module.patterns[0].get(0, 0, 4).note, 0);
    app.update_preview_hold(&[]);

    // EDIT ON while stopped: step entry at the cursor works.
    assert!(click_spot(&mut app, Action::ToggleEditMode));
    assert!(app.edit_mode);
    app.handle_keys(&[Key::Z], false, false);
    assert_eq!(app.lock().module.patterns[0].get(0, 0, 4).note, 49);
    assert_eq!(app.cursor_row, 1);
    app.update_preview_hold(&[]);

    // Render shows the amber EDIT border when EDIT is on and REC is off.
    {
        let (frame, _) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        assert!(
            frame.px.contains(&0xCC8800),
            "amber edit-mode border expected"
        );
    }

    // During playback with REC off, EDIT must not step-write at the cursor.
    app.cursor_row = 2;
    app.cursor_pos = 0;
    app.execute_action(Action::PlayPattern);
    assert!(app.lock().playing);
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 64,
        velocity: 100,
    });
    assert!(
        app.preview_active,
        "MIDI keys still audition during playback"
    );
    assert_eq!(app.lock().module.patterns[0].get(2, 0, 4).note, 0);
    assert_eq!(
        app.cursor_row, 2,
        "step cursor must not advance while playing"
    );
    assert!(app.status_message().unwrap_or("").contains("press REC"));
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 64,
    });
    app.handle_keys(&[Key::X], false, false);
    assert_eq!(app.lock().module.patterns[0].get(2, 0, 4).note, 0);
    app.update_preview_hold(&[]);

    // Arm REC while still playing: notes now live-record at the playing row.
    app.execute_action(Action::ToggleRecord);
    assert!(app.live_record);
    let playing_row = app.lock().row;
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 64,
        velocity: 100,
    });
    assert_eq!(
        app.lock().module.patterns[0].get(playing_row, 0, 4).note,
        53
    );
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 64,
    });
    app.execute_action(Action::Stop);
    app.execute_action(Action::ToggleRecord);
    assert!(!app.live_record);
}

#[test]
fn launchkey_pad_leds_reflect_mixer_clips_and_drum_state() {
    let mut m = Module::new(4);
    m.channels = 4;
    m.orders = vec![0, 0];
    m.patterns[0].resize_rows(64, 4);
    let engine = Arc::new(Mutex::new(Engine::new(m, 44100)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.launchkey_pad_mode = 2; // Session layout

    // First sync sends all 16 pads.
    let msgs = app.launchkey_led_updates();
    assert_eq!(msgs.len(), 16);
    // Top row: channels 1-4 blue (unmuted), 5-8 off.
    assert!(msgs.contains(&[0x90, 96, 45]));
    assert!(msgs.contains(&[0x90, 99, 45]));
    assert!(msgs.contains(&[0x90, 100, 0]));
    // Bottom row: selected order orange, existing order cyan, absent off.
    assert!(msgs.contains(&[0x90, 112, 9]));
    assert!(msgs.contains(&[0x90, 113, 37]));
    assert!(msgs.contains(&[0x90, 114, 0]));
    // No repeats when nothing changed.
    assert!(app.launchkey_led_updates().is_empty());

    // Muting channel 1 turns its pad yellow.
    app.execute_action(Action::ChannelMute(0));
    let msgs = app.launchkey_led_updates();
    assert_eq!(msgs, vec![[0x90, 96, 13]]);

    // STOP pad mode lights existing channels red.
    app.launchkey_ssm_mode = 1;
    let msgs = app.launchkey_led_updates();
    assert_eq!(msgs.len(), 4);
    for (i, msg) in msgs.iter().enumerate() {
        assert_eq!(*msg, [0x90, 112 + i as u8, 5]);
    }

    // SOLO mode: only soloed channels are blue.
    app.launchkey_ssm_mode = 2;
    let msgs = app.launchkey_led_updates();
    assert!(msgs.iter().all(|m| m[2] == 0));
    app.execute_action(Action::ChannelSolo(1));
    let msgs = app.launchkey_led_updates();
    assert_eq!(msgs, vec![[0x90, 113, 45]]);

    // Switching to Drum layout resets and colors all 16 drum pads blue.
    app.launchkey_pad_mode = 1;
    let msgs = app.launchkey_led_updates();
    assert_eq!(msgs.len(), 16);
    assert!(msgs.iter().all(|m| m[0] == 0x99 && m[2] == 45));
    assert!(msgs.contains(&[0x99, 40, 45])); // top-left drum pad
    assert!(msgs.contains(&[0x99, 36, 45])); // bottom-left drum pad

    // Holding a drum pad lights it green; release returns to blue.
    app.handle_midi_input_event(MidiInputEvent {
        event: MidiEvent::NoteOn {
            channel: 9,
            note: 36,
            velocity: 100,
        },
        port: MidiPortKind::LaunchkeyDaw,
    });
    assert_eq!(app.launchkey_led_updates(), vec![[0x99, 36, 19]]);
    app.handle_midi_input_event(MidiInputEvent {
        event: MidiEvent::NoteOff {
            channel: 9,
            note: 36,
        },
        port: MidiPortKind::LaunchkeyDaw,
    });
    assert_eq!(app.launchkey_led_updates(), vec![[0x99, 36, 45]]);

    // Custom layout leaves device LEDs alone.
    app.launchkey_pad_mode = 5;
    assert!(app.launchkey_led_updates().is_empty());
}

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
    assert!(click_spot(&mut app2, Action::StarterLayerAdd(2))); // Snare
    assert_eq!(app2.lock().module.instruments[0].samples[0].name, "Snare");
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
fn sidebar_instrument_double_click_renames_from_any_screen() {
    let mut m = Module::new(8);
    m.instruments[0].name = "Kick".into();
    m.instruments[0].samples.push(Sample {
        name: "K".into(),
        data: vec![0.1; 64].into(),
        ..Sample::default()
    });
    let mut app = make_app(m);
    app.screen = Screen::Pattern;

    // Single click selects and previews; double-click opens the rename prompt.
    assert!(click_spot(&mut app, Action::InstrumentSelect(0)));
    assert_eq!(app.selected_instrument, 1);
    assert!(app.sample_preview_active);
    assert!(app.dialog.is_none());
    assert!(click_spot(&mut app, Action::InstrumentSelect(0)));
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
        panic!("expected rename prompt from instrument double-click");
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

    // Double-click works on other screens too, targeting the clicked row.
    app.screen = Screen::Instrument;
    app.select_instrument(1);
    assert!(click_spot(&mut app, Action::InstrumentSelect(1)));
    assert!(click_spot(&mut app, Action::InstrumentSelect(1)));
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
    assert_eq!(app.lock().module.instruments[1].name, "");

    // Clicking another row between clicks clears the double-click state.
    app.screen = Screen::Pattern;
    assert!(click_spot(&mut app, Action::InstrumentSelect(0)));
    assert!(click_spot(&mut app, Action::InstrumentSelect(1)));
    assert!(click_spot(&mut app, Action::InstrumentSelect(0)));
    assert!(app.dialog.is_none());
}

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
fn numeric_field_edit_is_one_undo_step() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Sample;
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
fn tab_switch_keeps_song_and_selection_loop_playing() {
    // Full song playback continues across a VIS tab click without restarting.
    let mut app = make_app(build_demo_song());
    app.execute_action(Action::PlaySong);
    let mut buf = vec![0.0f32; 2 * 1024];
    for _ in 0..30 {
        app.lock().render(&mut buf);
    }
    let before = {
        let eng = app.lock();
        (
            eng.playing,
            eng.mode,
            eng.song_pos,
            eng.row,
            eng.elapsed_seconds,
            eng.total_ticks,
        )
    };
    assert!(click_spot(&mut app, Action::Tab(Screen::Visualizer)));
    assert_eq!(app.screen, Screen::Visualizer);
    let after = {
        let eng = app.lock();
        (
            eng.playing,
            eng.mode,
            eng.song_pos,
            eng.row,
            eng.elapsed_seconds,
            eng.total_ticks,
        )
    };
    assert_eq!(after, before, "choosing VIS must not restart the song");
    for _ in 0..10 {
        app.lock().render(&mut buf);
    }
    let later = {
        let eng = app.lock();
        (eng.playing, eng.total_ticks, eng.elapsed_seconds)
    };
    assert!(later.0);
    assert!(later.1 > before.5);
    assert!(later.2 > before.4);
    app.execute_action(Action::Stop);

    // A selection-block preview loop also keeps playing across tab switches.
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 2,
        ch: 2,
    });
    app.pattern_sel_loop = true;
    app.handle_keys(&[Key::F5], false, false);
    let sel_before = app.pattern_sel;
    {
        let mut eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.preview_channels, Some((0, 3)));
        assert_eq!(eng.loop_rows, Some((0, 3)));
        eng.render(&mut buf);
    }
    assert!(click_spot(&mut app, Action::Tab(Screen::Visualizer)));
    {
        let mut eng = app.lock();
        assert!(eng.playing, "VIS tab must not stop the selection loop");
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.preview_channels, Some((0, 3)));
        assert_eq!(eng.loop_rows, Some((0, 3)));
        eng.render(&mut buf);
    }
    assert_eq!(app.pattern_sel, sel_before);
    assert!(app.pattern_sel_loop);
    app.execute_action(Action::Stop);
}

#[test]
fn sample_map_paint_map_all_and_auto_mapping() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Instrument;
    app.select_instrument(1);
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
fn smooth_playback_follow_scrolls_grid_between_rows() {
    use loomtrak::ui::fb::PLAY_ROW_BG;
    use loomtrak::ui::layout::{MAIN_W, PAT_CELL_W, PAT_CENTER_ROW, PAT_ROW_H};
    let mut m = Module::new(2);
    m.channels = 2;
    m.speed = 1;
    m.bpm = 250;
    m.patterns[0].resize_rows(64, 2);
    m.patterns[0].set(
        7,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    // An unplayed row to verify inactive note text is dimmed 20%.
    m.patterns[0].set(
        10,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.orders = vec![0];
    let engine = Arc::new(Mutex::new(Engine::new(m, 50000)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.screen = Screen::Pattern;
    app.execute_action(Action::PlaySong);
    // Advance one frame at a time to row 7, then half a row (~250 frames).
    while app.lock().row < 7 {
        let mut b = [0.0f32; 2];
        app.lock().render(&mut b);
    }
    let mut b = vec![0.0f32; 2 * 250];
    app.lock().render(&mut b);
    app.update_playback_follow();
    assert_eq!(app.lock().row, 7);
    let progress = app.lock().row_progress();
    assert!((0.4..0.7).contains(&progress), "progress={progress}");
    assert_eq!(app.scroll_row, 0);
    assert_eq!(app.pattern_view_top, -10);
    assert_eq!(app.pattern_scroll_offset_px, 5);
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    // The playhead tint stays at the centered slot across the whole row while
    // the grid is shifted by 5 px, so a cell gap shows the tint mid-band.
    let band_mid = PAT_ROWS_Y + PAT_CENTER_ROW * PAT_ROW_H + 5;
    let x = PAT_GUTTER + PAT_CELL_W + 80;
    assert_eq!(
        frame.px[band_mid as usize * SCREEN_W + x as usize],
        PLAY_ROW_BG
    );
    // Smooth illumination: at half overlap the row number blends from dark
    // gray toward yellow, the white note and yellow instrument digits light
    // up, while an unplayed row's note/instrument text is dimmed 20%.
    // Row-number highlight is 35% softer during active playback.
    assert!(frame.px.contains(&0xA3A355));
    assert!(frame.px.contains(&0xF8EFCB));
    assert!(frame.px.contains(&0xF8EF92));
    assert!(frame.px.contains(&0xCCCCCC));
    assert!(frame.px.contains(&0xCCCC44));
    const { assert!(0 < MAIN_W) };
    // Advancing another 100 frames increases the smooth pixel offset smoothly.
    let mut b = vec![0.0f32; 2 * 100];
    app.lock().render(&mut b);
    app.update_playback_follow();
    assert!(app.pattern_scroll_offset_px > 5);
}

#[test]
fn pause_and_stop_snap_follow_to_row_line_and_highlight_selected_row_number() {
    use loomtrak::ui::fb::{PLAY_ROW_BG, YELLOW};
    use loomtrak::ui::layout::{PAT_CELL_W, PAT_ROW_H};
    let mut m = Module::new(2);
    m.channels = 2;
    m.speed = 1;
    m.bpm = 250;
    m.patterns[0].resize_rows(64, 2);
    m.orders = vec![0];
    let engine = Arc::new(Mutex::new(Engine::new(m, 50000)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.screen = Screen::Pattern;
    app.execute_action(Action::PlaySong);
    while app.lock().row < 7 {
        let mut b = [0.0f32; 2];
        app.lock().render(&mut b);
    }
    let mut b = vec![0.0f32; 2 * 250];
    app.lock().render(&mut b);
    app.update_playback_follow();
    assert!(app.pattern_scroll_offset_px > 0);

    // Pause: snap to row 7's grid line, keep the playhead band on that row,
    // and highlight its row number in the first column.
    app.execute_action(Action::PauseResume);
    app.update_playback_follow();
    assert!(app.lock().paused);
    assert_eq!(app.pattern_scroll_offset_px, 0);
    assert_eq!(app.scroll_row, 0);
    assert_eq!(app.pattern_view_top, -10);
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let row7_y = PAT_ROWS_Y + (7 - app.pattern_view_top) * PAT_ROW_H;
    let gap_x = PAT_GUTTER + PAT_CELL_W + 80;
    assert_eq!(
        frame.px[((row7_y + 5) as usize) * SCREEN_W + gap_x as usize],
        PLAY_ROW_BG
    );
    // Row 6 just above should not be tinted while paused.
    let row6_y = row7_y - PAT_ROW_H;
    assert_ne!(
        frame.px[((row6_y + 5) as usize) * SCREEN_W + gap_x as usize],
        PLAY_ROW_BG
    );
    assert!((0..24).any(|x| {
        (row7_y..row7_y + PAT_ROW_H).any(|y| frame.px[y as usize * SCREEN_W + x as usize] == YELLOW)
    }));

    // Stop: grid stays aligned on rows; the cursor's row number is highlighted
    // in the first column so the selected editing line stays clear.
    app.execute_action(Action::Stop);
    app.update_playback_follow();
    app.cursor_row = 5;
    let (frame, _) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(app.pattern_scroll_offset_px, 0);
    let row5_y = PAT_ROWS_Y + (5 - app.scroll_row as i32) * PAT_ROW_H;
    assert!((0..24).any(|x| {
        (row5_y..row5_y + PAT_ROW_H).any(|y| frame.px[y as usize * SCREEN_W + x as usize] == YELLOW)
    }));
}

#[test]
fn midi_release_clears_preview_playhead_and_stale_key_state() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Instrument;
    app.select_instrument(1);

    // Normal MIDI note-on starts a long (low-pitched) one-shot preview; release
    // must stop both the sound and sample preview playhead.
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 12,
        velocity: 100,
    });
    let mut buf = vec![0.0f32; 2 * 1000];
    app.lock().render(&mut buf);
    assert!(app.lock().preview_sample_pos(1, 0).is_some());
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 12,
    });
    assert!(
        app.lock().preview_sample_pos(1, 0).is_none(),
        "MIDI release must clear the preview playhead"
    );
    assert!(!app.preview_active);
    assert!(!app.midi_preview_owned);

    // Even if the UI preview flag got out of sync, releasing the last MIDI key
    // still clears the engine preview voice via the MIDI-owned marker.
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 12,
        velocity: 100,
    });
    app.preview_active = false;
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 12,
    });
    assert!(app.lock().preview_sample_pos(1, 0).is_none());

    // A release whose note no longer matches the active note still stops the
    // preview once no keys remain held (stale active-note desync).
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 12,
        velocity: 100,
    });
    app.midi_active_note = Some(64);
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 12,
    });
    assert!(app.lock().preview_sample_pos(1, 0).is_none());

    // Keys released while contextual help is open are not left as ghosts.
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 100,
    });
    assert!(app.preview_active);
    app.open_context_help();
    assert!(!app.preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_none());
    app.close_context_help();
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 60,
    });
    assert!(app.midi_keys_down.is_empty());
    // A subsequent note preview plays and releases normally.
    app.handle_midi_event(MidiEvent::NoteOn {
        channel: 0,
        note: 62,
        velocity: 100,
    });
    assert!(app.preview_active);
    app.handle_midi_event(MidiEvent::NoteOff {
        channel: 0,
        note: 62,
    });
    assert!(!app.preview_active);
    assert!(app.lock().preview_sample_pos(1, 0).is_none());
}

#[test]
fn ctrl_k_opens_visualizer_and_deck_scope_toggles() {
    let mut app = make_app(build_demo_song());
    assert_eq!(app.screen, Screen::Pattern);
    assert!(!app.deck_spectrum);

    // Ctrl+K opens the VIS screen from any editor; the VIS tab hotspot exists.
    app.handle_keys(&[Key::K], false, true);
    assert_eq!(app.screen, Screen::Visualizer);
    assert_eq!(
        HelpTarget::for_screen(Screen::Visualizer),
        HelpTarget::Visualizer
    );
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::Tab(Screen::Visualizer)));
    assert!(click_spot(&mut app, Action::DeckScopeToggle));
    assert!(app.deck_spectrum);
    assert!(click_spot(&mut app, Action::DeckScopeToggle));
    assert!(!app.deck_spectrum);
}

#[test]
fn visualizer_scopes_mute_and_spectrum_reacts_to_playback() {
    let mut app = make_app(build_demo_song());
    app.execute_action(Action::Tab(Screen::Visualizer));
    app.execute_action(Action::PlaySong);
    {
        let mut eng = app.lock();
        let mut buf = vec![0.0f32; 1024];
        for _ in 0..40 {
            eng.render(&mut buf);
        }
    }
    for _ in 0..3 {
        app.update_visuals();
    }
    assert!(
        app.vis.bars.iter().any(|&b| b > 0.2),
        "spectrum shows energy while playing"
    );
    // Every channel has a scope hotspot that toggles mute.
    let channels = app.lock().module.channels;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for ch in 0..channels {
        assert!(spots.iter().any(|h| h.action == Action::ChannelMute(ch)));
    }
    assert!(click_spot(&mut app, Action::ChannelMute(2)));
    assert!(app.lock().mute[2]);
    assert!(click_spot(&mut app, Action::ChannelMute(2)));
    assert!(!app.lock().mute[2]);
}

/// A minimal hand-assembled S3M: one 32-frame unsigned sample, one pattern
/// with a C-4 on channel 1 (left), a dropped Z00 effect and orders [0, end].
fn tiny_s3m() -> Vec<u8> {
    let mut d = vec![0u8; 0x110];
    d[..4].copy_from_slice(b"Tiny");
    d[0x1C] = 0x1A;
    d[0x1D] = 16;
    d[0x20] = 2; // orders
    d[0x22] = 1; // instruments
    d[0x24] = 1; // patterns
    d[0x2A] = 2; // unsigned samples
    d[0x2C..0x30].copy_from_slice(b"SCRM");
    d[0x30] = 64;
    d[0x31] = 6;
    d[0x32] = 125;
    d[0x33] = 0xB0;
    d[0x40..0x60].fill(255);
    d[0x40] = 0;
    d[0x41] = 8;
    d[0x60] = 0;
    d[0x61] = 255;
    d[0x62] = 0x07; // instrument at 0x70
    d[0x64] = 0x0C; // pattern at 0xC0
    let h = 0x70;
    d[h] = 1;
    d[h + 0x0E] = 0x11; // sample data at 0x110
    d[h + 0x10] = 32;
    d[h + 0x1C] = 64;
    d[h + 0x20..h + 0x22].copy_from_slice(&8363u16.to_le_bytes());
    d[h + 0x30..h + 0x34].copy_from_slice(b"Saw!");
    d[h + 0x4C..h + 0x50].copy_from_slice(b"SCRS");
    // Channel 0, row 0: note 0x40 (C-4), instrument 1, Z00 (dropped -> note).
    let mut pat = vec![0xA0, 0x40, 0x01, 26, 0x00, 0x00];
    pat.extend(std::iter::repeat_n(0u8, 63));
    d[0xC0..0xC2].copy_from_slice(&((pat.len() + 2) as u16).to_le_bytes());
    d[0xC2..0xC2 + pat.len()].copy_from_slice(&pat);
    d.extend((0..32u8).map(|i| i * 8));
    d
}

#[test]
fn open_dialog_lists_and_loads_s3m_and_it() {
    let dir = temp_dir("s3m_it_open");
    std::fs::write(dir.join("tiny.s3m"), tiny_s3m()).unwrap();
    std::fs::write(dir.join("other.IT"), b"IMPM").unwrap();
    std::fs::write(dir.join("notes.txt"), b"x").unwrap();
    let mut app = make_app(build_demo_song());
    app.last_dir = dir.clone();
    app.open_file_browser(FileMode::OpenModule);
    let names: Vec<String> = match &app.dialog {
        Some(Dialog::File(st)) => st.entries.iter().map(|e| e.name.clone()).collect(),
        _ => panic!("expected open dialog"),
    };
    assert!(names.contains(&"tiny.s3m".to_string()), "{names:?}");
    assert!(names.contains(&"other.IT".to_string()), "{names:?}");
    assert!(!names.contains(&"notes.txt".to_string()), "{names:?}");
    app.dialog = None;

    let path = dir.join("tiny.s3m");
    app.load_module_from(&path);
    assert!(app.dialog.is_none(), "load failed: {:?}", app.dialog);
    {
        let eng = app.engine.lock().unwrap();
        assert_eq!(eng.module.name, "Tiny");
        assert_eq!(eng.module.tracker, "S3M import");
        assert_eq!(eng.module.channels, 2);
        assert_eq!(eng.module.patterns[0].get(0, 0, 2).note, 49);
        assert_eq!(eng.module.instruments[0].samples[0].data.frames(), 32);
        assert_eq!(eng.module.path.as_deref(), Some(path.as_path()));
    }
    // Song Info shows the source format.
    assert!(render::source_format_label(&app.engine.lock().unwrap().module).contains("S3M"));

    // A corrupt IT shows an error dialog instead of loading.
    app.load_module_from(&dir.join("other.IT"));
    assert!(matches!(
        app.dialog,
        Some(Dialog::Message { error: true, .. })
    ));
    app.dialog = None;

    // Quick save must not overwrite the .s3m with XM data: it opens Save XM
    // with <stem>.xm in the source folder instead.
    let before = std::fs::read(&path).unwrap();
    app.quick_save();
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::SaveModule);
            assert_eq!(st.filename, "tiny.xm");
            assert_eq!(st.dir, dir);
        }
        other => panic!("expected save dialog, got {other:?}"),
    }
    assert_eq!(std::fs::read(&path).unwrap(), before);
    app.handle_keys(&[Key::Enter], false, false);
    let xm_path = dir.join("tiny.xm");
    assert!(xm_path.exists());
    let back = loomtrak::xm::load_xm(&xm_path).unwrap();
    assert_eq!(back.name, "Tiny");
    assert_eq!(back.patterns[0].get(0, 0, 2).note, 49);
    // Now the song lives in an XM file, so quick save writes in place.
    assert_eq!(
        app.engine.lock().unwrap().module.path.as_deref(),
        Some(xm_path.as_path())
    );
    app.quick_save();
    assert!(app.dialog.is_none());
}

fn write_test_xm(path: &std::path::Path, name: &str) {
    let mut m = build_demo_song();
    m.name = name.to_string();
    loomtrak::save_module(path, &m).unwrap();
}

#[test]
fn song_folder_navigation_cycles_wraps_and_prompts() {
    let dir = temp_dir("folder_nav");
    write_test_xm(&dir.join("b.xm"), "Song B");
    write_test_xm(&dir.join("a.xm"), "Song A");
    write_test_xm(&dir.join("c.xm"), "Song C");
    std::fs::write(dir.join("notes.txt"), b"ignore").unwrap();
    std::fs::create_dir(dir.join("sub")).unwrap();
    write_test_xm(&dir.join("sub").join("d.xm"), "Song D");

    let mut app = make_app(build_demo_song());
    app.load_module_from(&dir.join("b.xm"));
    assert_eq!(app.lock().module.name, "Song B");
    assert_eq!(app.song_folder_nav, Some((1, 3)));
    assert!(app.status_message().unwrap_or("").contains("2/3 in folder"));

    // Wrap around: next -> C, next -> A, prev -> C.
    app.execute_action(Action::SongNext);
    assert_eq!(app.lock().module.name, "Song C");
    assert_eq!(app.song_folder_nav, Some((2, 3)));
    app.execute_action(Action::SongNext);
    assert_eq!(app.lock().module.name, "Song A");
    assert_eq!(app.song_folder_nav, Some((0, 3)));
    app.execute_action(Action::SongPrev);
    assert_eq!(app.lock().module.name, "Song C");

    // Keyboard shortcuts work globally (Ctrl+PageUp/PageDown).
    app.handle_keys(&[Key::PageDown], false, true);
    assert_eq!(app.lock().module.name, "Song A");
    app.handle_keys(&[Key::PageUp], false, true);
    assert_eq!(app.lock().module.name, "Song C");

    // Top-bar arrows exist with multiple songs and browse the folder.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::SongPrev));
    assert!(spots.iter().any(|h| h.action == Action::SongNext));
    assert!(click_spot(&mut app, Action::SongNext));
    assert_eq!(app.lock().module.name, "Song A");
    assert!(click_spot(&mut app, Action::SongPrev));
    assert_eq!(app.lock().module.name, "Song C");

    // Unsaved changes prompt before switching; Enter confirms and loads next.
    {
        let mut eng = app.lock();
        eng.module.modified = true;
    }
    app.execute_action(Action::SongNext);
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.name, "Song A");
    assert!(app.dialog.is_none());

    // A folder with one module has no arrows and reports no siblings.
    let single = temp_dir("folder_nav_single");
    write_test_xm(&single.join("only.xm"), "Only Song");
    app.load_module_from(&single.join("only.xm"));
    assert_eq!(app.song_folder_nav, Some((0, 1)));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(!spots.iter().any(|h| h.action == Action::SongPrev));
    assert!(!spots.iter().any(|h| h.action == Action::SongNext));
    app.execute_action(Action::SongNext);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("No other songs"));
    assert_eq!(app.lock().module.name, "Only Song");
}

#[test]
fn song_info_folder_row_and_prev_next_buttons() {
    let dir = temp_dir("folder_nav_info");
    write_test_xm(&dir.join("one.xm"), "First");
    write_test_xm(&dir.join("two.xm"), "Second");
    let mut app = make_app(build_demo_song());

    // Without a loaded file, browsing is a friendly no-op.
    app.execute_action(Action::SongNext);
    assert!(app.status_message().unwrap_or("").contains("No song file"));

    app.load_module_from(&dir.join("one.xm"));
    app.execute_action(Action::SongInfo);
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::SongPrev));
    assert!(spots.iter().any(|h| h.action == Action::SongNext));
    assert!(click_spot(&mut app, Action::SongNext));
    assert_eq!(app.lock().module.name, "Second");
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));

    // Ctrl+PgUp/PgDn also work while Song Info is open.
    app.handle_keys(&[Key::PageDown], false, true);
    assert_eq!(app.lock().module.name, "First");
    app.handle_keys(&[Key::PageUp], false, true);
    assert_eq!(app.lock().module.name, "Second");
}

#[test]
fn song_folder_navigation_autoplays_while_playing() {
    let dir = temp_dir("folder_nav_play");
    write_test_xm(&dir.join("a.xm"), "Player A");
    write_test_xm(&dir.join("b.xm"), "Player B");
    let mut app = make_app(build_demo_song());
    app.load_module_from(&dir.join("a.xm"));

    // Stopped -> next loads stopped.
    app.execute_action(Action::SongNext);
    assert_eq!(app.lock().module.name, "Player B");
    assert!(!app.lock().playing);

    // Playing a song -> next loads and plays the new song from order 0.
    app.execute_action(Action::PlaySong);
    assert!(app.lock().playing);
    app.execute_action(Action::SongNext); // wraps to A
    assert_eq!(app.lock().module.name, "Player A");
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert_eq!(eng.song_pos, 0);
        assert_eq!(eng.row, 0);
    }

    // Pattern-loop mode is preserved, and the unsaved prompt still works.
    app.execute_action(Action::PlayPattern);
    assert_eq!(app.lock().mode, loomtrak::engine::PlayMode::Pattern);
    {
        let mut eng = app.lock();
        eng.module.modified = true;
    }
    app.execute_action(Action::SongNext); // confirm first
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.name, "Player B");
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
    }

    // Paused playback does not auto-play the next song.
    app.execute_action(Action::PauseResume);
    assert!(app.lock().paused);
    app.execute_action(Action::SongNext); // wraps to A
    assert_eq!(app.lock().module.name, "Player A");
    assert!(!app.lock().playing);
}

#[test]
fn song_title_opens_folder_song_list_and_loads_on_click() {
    let dir = temp_dir("song_list");
    write_test_xm(&dir.join("b.xm"), "List B");
    write_test_xm(&dir.join("a.xm"), "List A");
    write_test_xm(&dir.join("c.xm"), "List C");
    std::fs::write(dir.join("readme.txt"), b"ignore").unwrap();
    let mut app = make_app(build_demo_song());
    app.load_module_from(&dir.join("a.xm"));

    // Top-bar title hotspot opens the folder picker with the current song selected.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::SongList));
    assert!(click_spot(&mut app, Action::SongList));
    match &app.dialog {
        Some(Dialog::SongList(st)) => {
            assert_eq!(st.entries.len(), 3);
            assert_eq!(
                st.names,
                vec!["a.xm".to_string(), "b.xm".to_string(), "c.xm".to_string()]
            );
            assert_eq!(st.current, Some(0));
            assert_eq!(st.selected, 0);
        }
        other => panic!("expected song list, got {other:?}"),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::SongListOpen(0)));
    assert!(spots.iter().any(|h| h.action == Action::SongListOpen(1)));
    assert!(spots.iter().any(|h| h.action == Action::SongListOpen(2)));
    assert!(spots.iter().any(|h| h.action == Action::SongListInfo));
    assert!(spots.iter().any(|h| h.action == Action::SongListClose));
    for action in [
        Action::SongListOpenFile,
        Action::SongListImportSid,
        Action::SongListNew,
        Action::SongListSave,
        Action::SongListSaveAs,
        Action::SongListSaveProject,
        Action::SongListExportWav,
        Action::SongListExportMod,
        Action::SongListExportPatternWav,
    ] {
        assert!(
            spots.iter().any(|h| h.action == action),
            "missing title/dialog action {action:?}"
        );
    }

    // Click a row to load it immediately (dialog closes).
    assert!(click_spot(&mut app, Action::SongListOpen(2)));
    assert_eq!(app.lock().module.name, "List C");
    assert!(app.dialog.is_none());
    assert_eq!(app.song_folder_nav, Some((2, 3)));

    // Keyboard: Up then Enter loads the previous row.
    app.execute_action(Action::SongList);
    app.handle_keys(&[Key::Up], false, false);
    match &app.dialog {
        Some(Dialog::SongList(st)) => assert_eq!((st.selected, st.current), (1, Some(2))),
        other => panic!("expected song list, got {other:?}"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.name, "List B");
    assert!(app.dialog.is_none());

    // Picker browsing keeps playing if music was playing.
    app.execute_action(Action::PlaySong);
    assert!(app.lock().playing);
    app.execute_action(Action::SongList);
    assert!(click_spot(&mut app, Action::SongListOpen(0)));
    assert_eq!(app.lock().module.name, "List A");
    assert!(app.lock().playing);
    assert_eq!(app.lock().mode, loomtrak::engine::PlayMode::Song);

    // Unsaved changes prompt before opening another-row selection.
    {
        let mut eng = app.lock();
        eng.module.modified = true;
    }
    app.execute_action(Action::SongList);
    assert!(click_spot(&mut app, Action::SongListOpen(1)));
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.name, "List B");
    assert!(app.lock().playing);

    // Clicking the loaded row just closes the picker (no reload, no prompt).
    {
        let mut eng = app.lock();
        eng.module.modified = true;
    }
    app.execute_action(Action::SongList);
    assert!(click_spot(&mut app, Action::SongListOpen(1)));
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.name, "List B");
    assert!(app.lock().module.modified);

    // Song Info stays available from the picker (INFO button or I key).
    app.execute_action(Action::SongList);
    assert!(click_spot(&mut app, Action::SongListInfo));
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));
    app.dialog = None;
    app.execute_action(Action::SongList);
    app.handle_keys(&[Key::I], false, false);
    assert!(matches!(app.dialog, Some(Dialog::SongInfo)));
    app.dialog = None;

    // Esc closes the dialog.
    app.execute_action(Action::SongList);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // OPEN... browses for any supported module/project.
    assert!(click_spot(&mut app, Action::SongList));
    assert!(click_spot(&mut app, Action::SongListOpenFile));
    assert!(matches!(
        &app.dialog,
        Some(Dialog::File(st)) if st.mode == FileMode::OpenModule
    ));
    app.handle_keys(&[Key::Escape], false, false);

    // Song actions: SAVE quick-saves the current path and closes the dialog.
    app.lock().module.modified = true;
    assert!(click_spot(&mut app, Action::SongList));
    assert!(click_spot(&mut app, Action::SongListSave));
    assert!(app.dialog.is_none());
    assert!(!app.lock().module.modified);
    assert!(app.status_message().unwrap_or("").contains("Saved"));

    // SAVE AS XM and SAVE PROJECT open their file browsers.
    assert!(click_spot(&mut app, Action::SongList));
    assert!(click_spot(&mut app, Action::SongListSaveAs));
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::SaveModule);
            assert!(st.filename.ends_with(".xm"));
        }
        other => panic!("expected Save XM dialog, got {other:?}"),
    }
    // Save/Export dialogs can switch to loading in the same dialog (button/F9).
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::FileSwitchLoad));
    assert!(click_spot(&mut app, Action::FileSwitchLoad));
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::OpenModule);
            assert!(st.filename.is_empty());
            assert!(!st.filename_focus);
            assert!(st.entries.iter().any(|e| e.name == "a.xm" && !e.is_dir));
        }
        other => panic!("expected switched Open dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(click_spot(&mut app, Action::SongList));
    assert!(click_spot(&mut app, Action::SongListSaveProject));
    assert!(matches!(
        &app.dialog,
        Some(Dialog::File(st)) if st.mode == FileMode::SaveProject
    ));
    app.handle_keys(&[Key::F9], false, false);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::File(st)) if st.mode == FileMode::OpenModule
    ));
    app.handle_keys(&[Key::Escape], false, false);

    // Export shortcuts open the matching file browsers.
    for (key, mode) in [
        (Key::W, FileMode::ExportWav),
        (Key::M, FileMode::ExportMod),
        (Key::T, FileMode::ExportPatternWav),
    ] {
        app.execute_action(Action::SongList);
        app.handle_keys(&[key], false, false);
        match &app.dialog {
            Some(Dialog::File(st)) => assert_eq!(st.mode, mode),
            other => panic!("expected export dialog for {mode:?}, got {other:?}"),
        }
        app.handle_keys(&[Key::Escape], false, false);
    }

    // NEW SONG asks before discarding modified work, then starts fresh.
    app.lock().module.modified = true;
    app.execute_action(Action::SongList);
    assert!(click_spot(&mut app, Action::SongListNew));
    match &app.dialog {
        Some(Dialog::Confirm {
            action: ConfirmAction::NewModule,
            ..
        }) => {}
        other => panic!("expected New module confirmation, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert_eq!(app.lock().module.name, "List B");

    // Unsaved modules keep loading options: the last folder's song list plus
    // OPEN... for browsing any module/project.
    let mut unsaved = make_app(Module::new(4));
    unsaved.last_dir = dir.clone();
    assert!(click_spot(&mut unsaved, Action::SongList));
    match &unsaved.dialog {
        Some(Dialog::SongList(st)) => {
            assert_eq!(st.entries.len(), 3);
            assert!(st.current.is_none());
        }
        other => panic!("expected song dialog for unsaved module, got {other:?}"),
    }
    let (_, spots) = {
        let eng = unsaved.lock();
        render::render(&unsaved, &eng)
    };
    for action in [
        Action::SongListOpen(0),
        Action::SongListOpenFile,
        Action::SongListNew,
        Action::SongListSave,
        Action::SongListSaveAs,
        Action::SongListSaveProject,
        Action::SongListExportWav,
        Action::SongListExportMod,
        Action::SongListExportPatternWav,
    ] {
        assert!(spots.iter().any(|h| h.action == action));
    }
    assert!(click_spot(&mut unsaved, Action::SongListOpenFile));
    assert!(matches!(
        &unsaved.dialog,
        Some(Dialog::File(st)) if st.mode == FileMode::OpenModule
    ));
    unsaved.handle_keys(&[Key::Escape], false, false);
    // SAVE on an unsaved module opens the Save XM browser with a default name.
    assert!(click_spot(&mut unsaved, Action::SongList));
    assert!(click_spot(&mut unsaved, Action::SongListSave));
    match &unsaved.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::SaveModule);
            assert!(st.filename.ends_with(".xm"));
        }
        other => panic!("expected Save XM dialog, got {other:?}"),
    }
    unsaved.handle_keys(&[Key::Escape], false, false);
    // NEW SONG on an unmodified module starts a fresh 4-channel module.
    assert!(click_spot(&mut unsaved, Action::SongList));
    assert!(click_spot(&mut unsaved, Action::SongListNew));
    assert!(unsaved.dialog.is_none());
    assert_eq!(unsaved.lock().module.channels, 4);
    assert!(unsaved.status_message().unwrap_or("").contains("New empty"));
}

#[test]
fn order_double_click_jumps_playback_while_playing() {
    let mut app = make_app(build_demo_song());
    let orders = app.lock().module.orders.len();
    assert!(orders >= 3);

    // Stopped: double-click only selects (no playback starts).
    app.execute_action(Action::OrderSelect(2));
    app.execute_action(Action::OrderSelect(2));
    assert_eq!(app.selected_order, 2);
    assert!(!app.lock().playing);

    // Song mode: single click selects + pauses follow; second click jumps.
    // Use real hotspot clicks here to exercise the mouse path.
    app.execute_action(Action::PlaySong);
    assert!(app.lock().playing);
    assert!(click_spot(&mut app, Action::OrderSelect(2)));
    assert_eq!(app.selected_order, 2);
    assert!(!app.follow_playback);
    assert!(app.status_message().unwrap_or("").contains("dbl-click"));
    assert_eq!(app.lock().song_pos, 0);
    assert!(click_spot(&mut app, Action::OrderSelect(2)));
    assert!(app.follow_playback);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert_eq!(eng.song_pos, 2);
        assert_eq!(eng.row, 0);
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Jumped to order 02"));

    // Pattern loop mode: double-click switches the looped pattern.
    app.execute_action(Action::PlayPattern);
    assert_eq!(app.lock().mode, loomtrak::engine::PlayMode::Pattern);
    let want_pat = app.lock().module.pattern_for_order(1);
    app.execute_action(Action::OrderSelect(1));
    app.execute_action(Action::OrderSelect(1));
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.pattern_index, want_pat);
        assert_eq!(eng.row, 0);
    }
    assert_eq!(app.selected_order, 1);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Looping pattern"));

    // Jam mode: double-click launches that slot.
    {
        let arc = std::sync::Arc::clone(&app.engine);
        let mut eng = arc.lock().unwrap();
        eng.play_jam(0);
    }
    app.execute_action(Action::OrderSelect(2));
    app.execute_action(Action::OrderSelect(2));
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Jam);
        assert_eq!(eng.song_pos, 2);
    }

    // Paused playback: double-click selects but does not jump.
    app.execute_action(Action::PlaySong);
    app.execute_action(Action::PauseResume);
    assert!(app.lock().paused);
    app.execute_action(Action::OrderSelect(1));
    app.execute_action(Action::OrderSelect(1));
    assert!(app.lock().paused);
    assert_eq!(app.lock().song_pos, 0);
    assert_eq!(app.selected_order, 1);
}

#[test]
fn song_info_import_notes_dialog_shows_s3m_conversion_notes() {
    let dir = temp_dir("import_notes");
    std::fs::write(dir.join("tiny.s3m"), tiny_s3m()).unwrap();
    let mut app = make_app(build_demo_song());
    app.load_module_from(&dir.join("tiny.s3m"));
    assert!(
        !app.import_notes.is_empty(),
        "S3M import should keep conversion notes"
    );
    assert!(app.status_message().unwrap_or("").contains("import note"));
    assert!(render::source_format_label(&app.lock().module).contains("S3M"));

    // Use a long wrapped note so the dialog has something to scroll.
    app.import_notes = vec![
        "Adlib instrument kept as a named placeholder".to_string(),
        format!("Long conversion note: {}.", "detail ".repeat(1000).trim()),
    ];

    app.execute_action(Action::SongInfo);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::SongInfoNotes));
    assert!(click_spot(&mut app, Action::SongInfoNotes));
    match &app.dialog {
        Some(Dialog::ImportNotes(st)) => {
            assert_eq!(st.notes.len(), 2);
            assert_eq!(st.scroll, 0);
        }
        other => panic!("expected import notes dialog, got {other:?}"),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::ImportNotesClose));
    assert!(spots.iter().any(|h| h.action == Action::OpenContextHelp));

    // Keyboard scrolling, Home clamp, mouse wheel and Esc close.
    app.handle_keys(&[Key::PageDown], false, false);
    let after_page = match &app.dialog {
        Some(Dialog::ImportNotes(st)) => st.scroll,
        _ => panic!("expected import notes dialog"),
    };
    assert!(after_page > 0);
    app.handle_keys(&[Key::Down], false, false);
    match &app.dialog {
        Some(Dialog::ImportNotes(st)) => assert_eq!(st.scroll, after_page + 1),
        _ => panic!("expected import notes dialog"),
    }
    app.handle_keys(&[Key::Home], false, false);
    match &app.dialog {
        Some(Dialog::ImportNotes(st)) => assert_eq!(st.scroll, 0),
        _ => panic!("expected import notes dialog"),
    }
    app.handle_mouse(480, 270, false, false, Some((0.0, -1.0)));
    match &app.dialog {
        Some(Dialog::ImportNotes(st)) => assert!(st.scroll > 0),
        _ => panic!("expected import notes dialog"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // Native files without conversion notes show no NOTES button in Song Info.
    app.import_notes.clear();
    app.execute_action(Action::SongInfo);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(!spots.iter().any(|h| h.action == Action::SongInfoNotes));
}

fn fnv1a_frame(px: &[u32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &p in px {
        for b in p.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

fn stable_frame_hash(app: &mut App) -> u64 {
    let (first, _) = {
        let eng = app.lock();
        render::render(app, &eng)
    };
    let (second, _) = {
        let eng = app.lock();
        render::render(app, &eng)
    };
    assert_eq!(
        first.px, second.px,
        "UI render must be deterministic for a fixed state"
    );
    fnv1a_frame(&first.px)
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

    // Slice by transient: leading silence before the first hit is dropped, so
    // the three bursts become three stereo slices in a new instrument.
    assert!(click_spot(&mut app, Action::SampleSliceTransient));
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
    app.handle_keys(&[Key::Z], false, true);
    {
        let eng = app.lock();
        assert!(eng.module.instruments[1].samples.is_empty());
        assert_eq!(eng.module.instruments[0].samples[0].frames(), frames);
    }

    // A selection limits slicing to that region.
    app.selected_instrument = 1;
    app.selected_sample = 0;
    app.wave_sel = Some((1800, 3800));
    assert!(click_spot(&mut app, Action::SampleSliceTransient));
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[1];
        assert_eq!(ins.samples.len(), 2);
        assert_eq!(ins.samples[0].frames(), 1500);
        assert_eq!(ins.samples[1].frames(), 300);
    }
    app.handle_keys(&[Key::Z], false, true);

    // A continuous tone has no attacks: Slice refuses and leaves the module be.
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
    assert!(click_spot(&mut flat_app, Action::SampleSliceTransient));
    assert!(flat_app
        .status
        .as_ref()
        .is_some_and(|(msg, _)| msg.contains("No transients")));
    assert!(flat_app.lock().module.instruments[1].samples.is_empty());
    assert_eq!(flat_app.undo.len(), 0);
}

fn bounce_test_module(orders: Vec<u16>) -> Module {
    let mut m = Module::new(6);
    m.channels = 2;
    m.speed = 1;
    m.bpm = 125;
    m.orders = orders;
    m.patterns[0] = Pattern::new(4, 2);
    for (ch, amp) in [(0usize, 0.2f32), (1usize, 0.3f32)] {
        m.instruments[ch] = Instrument {
            name: format!("Tone{}", ch + 1),
            sample_map: [0; 96],
            samples: vec![Sample {
                name: format!("tone{}", ch + 1),
                data: vec![amp; 400].into(),
                volume: 64,
                loop_start: 0,
                loop_length: 400,
                loop_type: LoopType::Forward,
                ..Sample::default()
            }],
            ..Instrument::default()
        };
        m.patterns[0].set(
            0,
            ch,
            2,
            Cell {
                note: 49,
                instrument: (ch + 1) as u8,
                ..Cell::default()
            },
        );
    }
    m
}

fn stereo_peaks(sample: &Sample) -> (f32, f32) {
    let mut left = 0.0f32;
    let mut right = 0.0f32;
    for pair in sample.data.raw().chunks_exact(2) {
        left = left.max(pair[0].abs());
        right = right.max(pair[1].abs());
    }
    (left, right)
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

#[test]
fn audio_record_dialog_controls_devices_and_context_help() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Sample;

    // Open through the Sample header Record hotspot (headless session has no
    // capture device, so the dialog explains that instead of opening a stream).
    assert!(click_spot(&mut app, Action::OpenAudioRecord));
    assert!(app.recorder.is_none());
    match app.dialog.as_ref() {
        Some(Dialog::AudioRecord(st)) => {
            assert!(!st.recording);
            assert!(st.target_new);
            assert!(st.devices.is_empty());
            assert!(st.message.contains("interactive audio session"));
        }
        other => panic!("expected AudioRecord dialog, got {other:?}"),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    for action in [
        Action::RecorderDeviceSelect(0),
        Action::RecorderRescan,
        Action::RecorderSetTarget(true),
        Action::RecorderSetTarget(false),
        Action::RecorderToggle,
        Action::AudioRecordClose,
    ] {
        assert!(
            app.hotspots.iter().any(|h| h.action == action),
            "missing record hotspot {action:?}"
        );
    }
    assert!(click_spot(&mut app, Action::RecorderSetTarget(false)));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::AudioRecord(st)) if !st.target_new
    ));
    app.handle_keys(&[Key::T], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::AudioRecord(st)) if st.target_new
    ));

    // Without an input stream Enter/click reports why and keeps the dialog.
    app.handle_keys(&[Key::Enter], false, false);
    match app.dialog.as_ref() {
        Some(Dialog::AudioRecord(st)) => {
            assert!(!st.recording);
            assert!(st.message.contains("No input device"), "{}", st.message);
        }
        other => panic!("record dialog should stay open, got {other:?}"),
    }
    assert!(click_spot(&mut app, Action::RecorderToggle));
    assert!(matches!(app.dialog, Some(Dialog::AudioRecord(_))));

    // F1 opens the record topic and Esc backs out to the dialog.
    app.handle_keys(&[Key::F1], false, false);
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::AudioRecord)
    );
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.context_help.is_none());
    assert!(matches!(app.dialog, Some(Dialog::AudioRecord(_))));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(app
        .status
        .as_ref()
        .is_some_and(|(msg, _)| msg.contains("Audio record closed")));

    // Device list with more rows than fit scrolls with End/Up and clicks.
    app.dialog = Some(Dialog::AudioRecord(AudioRecordState {
        devices: (0..9)
            .map(|i| loomtrak::recorder::InputDevice {
                name: format!("Input {}", i + 1),
                is_default: false,
            })
            .collect(),
        device_row: 0,
        scroll: 0,
        target_new: true,
        recording: false,
        message: "Ready".into(),
    }));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(
        app.hotspots
            .iter()
            .any(|h| h.action == Action::RecorderDeviceSelect(1)),
        "first named input row should be clickable"
    );
    assert!(click_spot(&mut app, Action::RecorderDeviceSelect(1)));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::AudioRecord(st)) if st.device_row == 1
    ));
    app.handle_keys(&[Key::End], false, false);
    match app.dialog.as_ref() {
        Some(Dialog::AudioRecord(st)) => {
            assert_eq!(st.device_row, 9);
            assert_eq!(st.scroll, 3, "scrolls 10 rows to keep row 9 visible");
        }
        other => panic!("expected record dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::Up], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::AudioRecord(st)) if st.device_row == 8
    ));
    assert!(click_spot(&mut app, Action::AudioRecordClose));
    assert!(app.dialog.is_none());

    // F1 on the render dialog maps to its own topic, and the dialog exposes ?.
    app.open_sample_render();
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::OpenContextHelp));
    assert!(click_spot(&mut app, Action::OpenContextHelp));
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::SampleRender)
    );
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
        .find(|h| h.action == Action::OpenSelectedLayerEditor)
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

fn instrument_row_click(app: &mut App, idx: usize, shift: bool, ctrl: bool) {
    let (_, spots) = {
        let eng = app.lock();
        render::render(app, &eng)
    };
    app.hotspots = spots;
    let h = app
        .hotspots
        .iter()
        .find(|h| h.action == Action::InstrumentSelect(idx))
        .cloned()
        .unwrap_or_else(|| panic!("sidebar instrument hotspot {idx} missing"));
    let (x, y) = (h.x + h.w / 2, h.y + h.h / 2);
    app.mouse_ctrl = ctrl;
    app.handle_mouse(x, y, true, shift, None);
    app.handle_mouse(x, y, false, shift, None);
    app.mouse_ctrl = false;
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
        ("instrument", 0x4274a668b8e04c55),
        ("sample", 0xb130f339339f7d1d),
        ("orders", 0x68631465a9060320),
        ("arranger", 0x0dd17e87003982a0),
        ("jam", 0x62a9d56ce65516dd),
        ("help", 0x03ee248ced59c1d3),
        ("tutorial", 0x5ac559bb2f2bd757),
        ("visualizer", 0x0882ba1191b11238),
        ("dialog_song_info", 0xa4f4f8234f54241b),
        ("dialog_import_notes", 0xcedf8e2e1b3765c6),
        ("dialog_record", 0x8aa2341882c990af),
        ("dialog_render", 0x5f51730ea73d4632),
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

/// Light offline-audio smoke check: deterministic render plus a tolerant
/// RMS/peak signature that catches gross DSP regressions across platforms.
#[test]
fn audio_render_regression_smoke() {
    let demo = build_demo_song();
    let first = render_module(&demo, 44100, 2.0);
    let second = render_module(&demo, 44100, 2.0);
    assert_eq!(first, second, "offline audio render must be deterministic");
    assert_eq!(first.len() % 2, 0, "render must contain stereo pairs");
    let frames = first.len() / 2;
    assert!(
        frames > 44100,
        "expected more than one second of audio, got {frames} frames"
    );
    let mut sum_sq = 0.0f64;
    let mut peak = 0.0f32;
    let mut nonzero = 0usize;
    let mut stereo_diff = 0.0f64;
    for pair in first.chunks_exact(2) {
        for &s in pair {
            assert!(s.is_finite(), "render produced a non-finite sample");
            let a = s.abs();
            if a > 1e-6 {
                nonzero += 1;
            }
            peak = peak.max(a);
            sum_sq += (s as f64) * (s as f64);
        }
        let d = (pair[0] - pair[1]) as f64;
        stereo_diff += d * d;
    }
    let rms = (sum_sq / first.len() as f64).sqrt();
    assert!(
        nonzero > first.len() / 4,
        "render is mostly silent ({nonzero} non-zero samples)"
    );
    assert!(
        (0.2..=1.0).contains(&peak),
        "demo audio peak out of range: {peak}"
    );
    assert!(
        (0.02..=0.5).contains(&rms),
        "demo audio RMS out of range: {rms}"
    );
    assert!(stereo_diff > 0.0, "demo render should have stereo content");
    const GOLDEN_RMS: f64 = 0.2346;
    const GOLDEN_PEAK: f32 = 0.9800;
    assert!(
        (rms - GOLDEN_RMS).abs() < 0.005,
        "demo audio RMS drifted: {rms:.4} (expected ~{GOLDEN_RMS})"
    );
    assert!(
        (peak - GOLDEN_PEAK).abs() < 0.005,
        "demo audio peak drifted: {peak:.4} (expected ~{GOLDEN_PEAK})"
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
fn dropped_wavs_add_instruments_and_save_inside_loomtrak() {
    let dir = temp_dir("drop_wavs");
    let kick = dir.join("My Kick.wav");
    let snare = dir.join("Snare.wav");
    let kick_data: Vec<f32> = (0..441).map(|i| ((i as f32) * 0.05).sin() * 0.5).collect();
    let snare_data: Vec<f32> = (0..220).map(|i| ((i as f32) * 0.2).sin() * 0.3).collect();
    loomtrak::wav::write_wav_mono(&kick, 44100, &kick_data).unwrap();
    loomtrak::wav::write_wav_mono(&snare, 44100, &snare_data).unwrap();

    let mut app = make_app(Module::new(4));
    app.handle_dropped_files(vec![kick.clone(), snare.clone()]);
    // Multi-file drop asks grouped vs separate before importing.
    assert!(matches!(app.dialog, Some(Dialog::DropImport { .. })));
    app.handle_keys(&[Key::S], false, false);
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.instruments[0].name, "My Kick");
        assert_eq!(m.instruments[0].samples.len(), 1);
        assert_eq!(m.instruments[0].samples[0].name, "My Kick");
        assert_eq!(m.instruments[0].samples[0].data.frames(), 441);
        assert!(m.instruments[0].sample_map.iter().all(|&v| v == 0));
        assert_eq!(m.instruments[1].name, "Snare");
        assert_eq!(m.instruments[1].samples[0].data.frames(), 220);
        assert!(m.modified);
    }
    assert_eq!(app.selected_instrument, 2);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Imported 2 audio files as instruments 01-02"));

    // A multi-file drop is a single undo step.
    app.do_undo();
    {
        let eng = app.lock();
        assert!(eng.module.instruments[0].is_unused_slot());
        assert!(eng.module.instruments[1].is_unused_slot());
    }
    app.do_redo();
    assert_eq!(app.lock().module.instruments[1].name, "Snare");

    // Saving a .loomtrak project embeds the dropped sample data, so deleting
    // the original WAVs afterwards does not break the project.
    let project = dir.join("dropped.loomtrak");
    app.perform_save(project.clone(), FileMode::SaveProject);
    assert!(project.exists());
    std::fs::remove_file(&kick).unwrap();
    std::fs::remove_file(&snare).unwrap();
    let loaded = loomtrak::load_module(&project).unwrap();
    assert_eq!(loaded.instruments[0].name, "My Kick");
    assert_eq!(loaded.instruments[0].samples.len(), 1);
    assert_eq!(loaded.instruments[0].samples[0].data.frames(), 441);
    assert_eq!(loaded.instruments[1].name, "Snare");
    assert_eq!(loaded.instruments[1].samples[0].data.frames(), 220);
    let orig_peak = kick_data.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    let loaded_peak = loaded.instruments[0].samples[0]
        .data
        .raw()
        .iter()
        .fold(0.0f32, |a, b| a.max(b.abs()));
    assert!((orig_peak - loaded_peak).abs() < 0.001);

    // Unsupported dropped files report a clear error dialog.
    let txt = dir.join("notes.txt");
    std::fs::write(&txt, b"not audio").unwrap();
    app.handle_dropped_files(vec![txt]);
    match &app.dialog {
        Some(Dialog::Message { title, error, .. }) => {
            assert_eq!(title, "Drop import failed");
            assert!(*error);
        }
        other => panic!("expected drop error dialog, got {other:?}"),
    }
}

#[test]
fn dropped_mp3_and_flac_decode_and_embed_in_loomtrak() {
    // Fixtures are tiny self-generated mono MP3 (with ID3v2 tag) and stereo FLAC.
    let dir = temp_dir("drop_mp3_flac");
    let mp3 = dir.join("Lead.mp3");
    let flac = dir.join("Pad.FLAC");
    std::fs::write(&mp3, include_bytes!("fixtures/tone_mono.mp3")).unwrap();
    std::fs::write(&flac, include_bytes!("fixtures/tone_stereo.flac")).unwrap();

    let mut app = make_app(Module::new(4));
    app.handle_dropped_files(vec![mp3.clone(), flac.clone()]);
    assert!(matches!(app.dialog, Some(Dialog::DropImport { .. })));
    app.handle_keys(&[Key::S], false, false);
    assert!(app.dialog.is_none());
    let (mp3_len, flac_len) = {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.instruments[0].name, "Lead");
        assert_eq!(m.instruments[0].samples.len(), 1);
        assert_eq!(m.instruments[0].samples[0].name, "Lead");
        let mp3_samples = &m.instruments[0].samples[0].data;
        assert!(
            (2000..=2700).contains(&mp3_samples.frames()),
            "unexpected mp3 frames {}",
            mp3_samples.frames()
        );
        let mp3_peak = mp3_samples.raw().iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(mp3_peak > 0.05, "mp3 peak too low: {mp3_peak}");
        assert!(m.instruments[0].sample_map.iter().all(|&v| v == 0));
        assert_eq!(m.instruments[1].name, "Pad");
        assert_eq!(m.instruments[1].samples.len(), 1);
        assert_eq!(m.instruments[1].samples[0].name, "Pad");
        let flac_samples = &m.instruments[1].samples[0].data;
        assert_eq!(flac_samples.frames(), 2205);
        assert!(flac_samples.is_stereo());
        let flac_peak = flac_samples
            .raw()
            .iter()
            .fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(flac_peak > 0.05, "flac peak too low: {flac_peak}");
        assert!(m.modified);
        (mp3_samples.frames(), flac_samples.frames())
    };
    assert_eq!(app.selected_instrument, 2);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Imported 2 audio files as instruments 01-02"));

    // A folder drop finds MP3 and FLAC files and ignores unrelated files.
    let folder = dir.join("mix");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("A.mp3"),
        include_bytes!("fixtures/tone_mono.mp3"),
    )
    .unwrap();
    std::fs::write(
        folder.join("B.flac"),
        include_bytes!("fixtures/tone_stereo.flac"),
    )
    .unwrap();
    std::fs::write(folder.join("skip.txt"), b"not audio").unwrap();
    let mut folder_app = make_app(Module::new(4));
    folder_app.handle_dropped_files(vec![folder.clone()]);
    assert!(matches!(folder_app.dialog, Some(Dialog::DropImport { .. })));
    folder_app.handle_keys(&[Key::S], false, false);
    assert!(folder_app.dialog.is_none());
    {
        let eng = folder_app.lock();
        assert_eq!(eng.module.instruments[0].name, "A");
        assert_eq!(eng.module.instruments[1].name, "B");
        assert_eq!(eng.module.instruments[1].samples[0].data.frames(), 2205);
    }

    // A corrupt file with a supported extension reports a decoder error.
    let bad = dir.join("broken.mp3");
    std::fs::write(&bad, b"not really mp3 data").unwrap();
    let mut bad_app = make_app(Module::new(4));
    bad_app.handle_dropped_files(vec![bad]);
    match &bad_app.dialog {
        Some(Dialog::Message {
            title,
            lines,
            error,
        }) => {
            assert_eq!(title, "Import failed");
            assert!(*error);
            assert!(
                lines.iter().any(|l| l.contains("MP3")),
                "expected MP3 error in {lines:?}"
            );
        }
        other => panic!("expected drop error dialog, got {other:?}"),
    }

    // Saving a .loomtrak project embeds the decoded audio, so deleting the
    // original MP3/FLAC files does not break the project.
    let project = dir.join("audio.loomtrak");
    app.perform_save(project.clone(), FileMode::SaveProject);
    assert!(project.exists());
    std::fs::remove_file(&mp3).unwrap();
    std::fs::remove_file(&flac).unwrap();
    let loaded = loomtrak::load_module(&project).unwrap();
    assert_eq!(loaded.instruments[0].name, "Lead");
    assert_eq!(loaded.instruments[0].samples[0].data.frames(), mp3_len);
    assert_eq!(loaded.instruments[1].name, "Pad");
    assert_eq!(loaded.instruments[1].samples[0].data.frames(), flac_len);
}

#[test]
fn multiple_dropped_files_prompt_grouped_separately_or_cancel() {
    let dir = temp_dir("drop_prompt");
    let folder = dir.join("Drop Group");
    std::fs::create_dir_all(&folder).unwrap();
    let one = folder.join("One.wav");
    let two = folder.join("Two.wav");
    let one_data: Vec<f32> = (0..64).map(|i| (i as f32 * 0.1).sin() * 0.4).collect();
    let two_data: Vec<f32> = (0..48).map(|i| (i as f32 * 0.2).sin() * 0.3).collect();
    loomtrak::wav::write_wav_mono(&one, 8363, &one_data).unwrap();
    loomtrak::wav::write_wav_mono(&two, 8363, &two_data).unwrap();

    // Cancel leaves the module untouched.
    let mut app = make_app(Module::new(4));
    app.handle_dropped_files(vec![one.clone(), two.clone()]);
    assert!(matches!(app.dialog, Some(Dialog::DropImport { .. })));
    {
        let (_, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        for action in [
            Action::DropImportGrouped,
            Action::DropImportSeparate,
            Action::DropImportCancel,
        ] {
            assert!(
                spots.iter().any(|h| h.action == action),
                "drop prompt missing {action:?}"
            );
        }
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        assert!(!eng.module.modified);
        assert!(eng.module.instruments[0].is_unused_slot());
        assert!(eng.module.instrument_groups.is_empty());
    }

    // Grouped choice creates one sidebar group around the new instruments.
    app.handle_dropped_files(vec![one.clone(), two.clone()]);
    assert!(matches!(app.dialog, Some(Dialog::DropImport { .. })));
    app.handle_keys(&[Key::G], false, false);
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.instruments[0].name, "One");
        assert_eq!(m.instruments[1].name, "Two");
        assert_eq!(m.instruments[0].samples[0].data.frames(), 64);
        assert_eq!(m.instruments[1].samples[0].data.frames(), 48);
        assert_eq!(m.instrument_groups.len(), 1);
        let g = &m.instrument_groups[0];
        assert_eq!(
            (g.name.as_str(), g.start, g.count, g.collapsed),
            ("Drop Group", 0, 2, false)
        );
    }
    assert_eq!(app.selected_instrument_group, Some(0));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Imported 2 audio files as instruments 01-02 in group 'Drop Group'"));
    // One undo removes both instruments and the group.
    app.do_undo();
    {
        let eng = app.lock();
        assert!(eng.module.instrument_groups.is_empty());
        assert!(eng.module.instruments[0].is_unused_slot());
        assert!(eng.module.instruments[1].is_unused_slot());
    }

    // Clicking SEPARATELY imports without creating a group.
    app.select_instrument(1);
    app.handle_dropped_files(vec![one.clone(), two.clone()]);
    assert!(click_spot(&mut app, Action::DropImportSeparate));
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        assert_eq!(eng.module.instruments[0].name, "One");
        assert_eq!(eng.module.instruments[1].name, "Two");
        assert!(eng.module.instrument_groups.is_empty());
    }

    // A single dropped file imports immediately without prompting.
    let mut single = make_app(Module::new(4));
    single.handle_dropped_files(vec![one.clone()]);
    assert!(single.dialog.is_none());
    assert_eq!(single.lock().module.instruments[0].name, "One");

    // A folder drop with multiple files prompts too; CANCEL hotspot cancels.
    let mut folder_app = make_app(Module::new(4));
    folder_app.handle_dropped_files(vec![folder.clone()]);
    assert!(matches!(folder_app.dialog, Some(Dialog::DropImport { .. })));
    assert!(click_spot(&mut folder_app, Action::DropImportCancel));
    assert!(folder_app.dialog.is_none());
    assert!(!folder_app.lock().module.modified);

    // Validation errors gathered alongside valid files survive the prompt.
    let txt = dir.join("readme.txt");
    std::fs::write(&txt, b"not audio").unwrap();
    let mut mixed = make_app(Module::new(4));
    mixed.handle_dropped_files(vec![one.clone(), two.clone(), txt]);
    assert!(matches!(mixed.dialog, Some(Dialog::DropImport { .. })));
    mixed.handle_keys(&[Key::S], false, false);
    {
        let eng = mixed.lock();
        assert_eq!(eng.module.instruments[0].name, "One");
        assert_eq!(eng.module.instruments[1].name, "Two");
    }
    match &mixed.dialog {
        Some(Dialog::Message {
            title,
            lines,
            error,
        }) => {
            assert_eq!(title, "Some files skipped");
            assert!(!error);
            assert!(lines.join(" ").contains("not a supported audio file"));
        }
        other => panic!("expected skipped-file dialog, got {other:?}"),
    }
}

#[test]
fn import_audio_browser_lists_and_imports_mp3_flac() {
    let dir = temp_dir("import_mp3_flac");
    std::fs::write(
        dir.join("tone_mono.mp3"),
        include_bytes!("fixtures/tone_mono.mp3"),
    )
    .unwrap();
    std::fs::write(
        dir.join("tone_stereo.flac"),
        include_bytes!("fixtures/tone_stereo.flac"),
    )
    .unwrap();
    std::fs::write(dir.join("notes.txt"), b"not audio").unwrap();

    let mut app = make_app(Module::new(4));
    app.last_dir = dir.clone();
    app.select_instrument(2);
    app.execute_action(Action::SampleImport);
    let idx = match &app.dialog {
        Some(Dialog::File(st)) => {
            assert!(
                st.entries.iter().any(|e| e.name == "tone_mono.mp3"),
                "mp3 listed in import browser"
            );
            assert!(
                st.entries.iter().any(|e| e.name == "tone_stereo.flac"),
                "flac listed in import browser"
            );
            assert!(
                !st.entries.iter().any(|e| e.name == "notes.txt"),
                "unrelated files stay filtered out"
            );
            st.entries
                .iter()
                .position(|e| e.name == "tone_mono.mp3")
                .unwrap()
        }
        other => panic!("expected audio file dialog, got {other:?}"),
    };
    app.file_click_entry(idx);
    assert!(matches!(app.dialog, Some(Dialog::File(_))));
    app.file_confirm();
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[1];
        assert_eq!(ins.samples.len(), 1);
        assert_eq!(ins.samples[0].name, "tone_mono");
        assert!((2000..=2700).contains(&ins.samples[0].data.frames()));
        assert_eq!(ins.name, "tone_mono");
    }

    app.execute_action(Action::SampleImport);
    let idx = match &app.dialog {
        Some(Dialog::File(st)) => st
            .entries
            .iter()
            .position(|e| e.name == "tone_stereo.flac")
            .expect("flac listed in import browser"),
        other => panic!("expected audio file dialog, got {other:?}"),
    };
    app.file_click_entry(idx);
    assert!(matches!(app.dialog, Some(Dialog::File(_))));
    app.file_confirm();
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let ins = &eng.module.instruments[1];
        assert_eq!(ins.samples.len(), 2);
        assert_eq!(ins.samples[1].name, "tone_stereo");
        assert_eq!(ins.samples[1].data.frames(), 2205);
        assert!(ins.sample_map.iter().all(|&v| v == 0));
    }
}

#[test]
fn import_browser_multi_select_and_group_instruments() {
    let dir = temp_dir("multi_import");
    let folder = dir.join("Drum Folder");
    std::fs::create_dir_all(&folder).unwrap();
    for (name, frames) in [("Kick.wav", 100usize), ("Snare.wav", 120), ("Hat.wav", 80)] {
        let data: Vec<f32> = (0..frames)
            .map(|i| ((i as f32) * 0.15).sin() * 0.4)
            .collect();
        loomtrak::wav::write_wav_mono(&folder.join(name), 8363, &data).unwrap();
    }

    // Add Instrument -> Import Audio as New Instrument opens a multi-select
    // browser with the GROUP IMPORTED toggle.
    let mut app = make_app(Module::new(4));
    app.last_dir = folder.clone();
    app.open_import_new_instrument();
    {
        let (_, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        assert!(
            spots.iter().any(|h| h.action == Action::FileToggleGroup),
            "group toggle should be rendered in new-instrument import"
        );
    }
    let (kick_idx, snare_idx, hat_idx) = match app.dialog.as_ref() {
        Some(Dialog::File(st)) => {
            assert_eq!(st.mode, FileMode::ImportSample);
            assert!(st.import_as_new);
            assert!(!st.group_import);
            let pos = |name: &str| {
                st.entries
                    .iter()
                    .position(|e| e.name == name)
                    .unwrap_or_else(|| panic!("{name} listed"))
            };
            (pos("Kick.wav"), pos("Snare.wav"), pos("Hat.wav"))
        }
        other => panic!("expected import browser, got {other:?}"),
    };

    // Plain click selects, Shift-click extends a range.
    assert!(click_spot(&mut app, Action::FileEntry(kick_idx)));
    assert!(matches!(app.dialog, Some(Dialog::File(_))));
    let (snare_row, hat_row) = {
        let (_, spots) = {
            let eng = app.lock();
            render::render(&app, &eng)
        };
        let find = |idx: usize| {
            spots
                .iter()
                .find(|h| h.action == Action::FileEntry(idx))
                .cloned()
                .unwrap_or_else(|| panic!("row {idx} missing"))
        };
        (find(snare_idx), find(hat_idx))
    };
    app.handle_mouse(snare_row.x + 20, snare_row.y + 5, true, true, None);
    app.handle_mouse(snare_row.x + 20, snare_row.y + 5, false, true, None);
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("import browser closed");
        };
        assert_eq!(st.import_selection_count(), 2);
        assert!(st.marked[kick_idx] && st.marked[snare_idx]);
        assert!(!st.marked[hat_idx]);
    }
    // Ctrl-click Hat adds it; Ctrl-click Snare toggles it off and back on.
    app.mouse_ctrl = true;
    app.handle_mouse(hat_row.x + 20, hat_row.y + 5, true, false, None);
    app.handle_mouse(hat_row.x + 20, hat_row.y + 5, false, false, None);
    app.handle_mouse(snare_row.x + 20, snare_row.y + 5, true, false, None);
    app.handle_mouse(snare_row.x + 20, snare_row.y + 5, false, false, None);
    app.mouse_ctrl = false;
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("import browser closed");
        };
        assert_eq!(st.import_selection_count(), 2);
        assert!(st.marked[kick_idx] && st.marked[hat_idx]);
        assert!(!st.marked[snare_idx]);
    }
    app.mouse_ctrl = true;
    app.handle_mouse(snare_row.x + 20, snare_row.y + 5, true, false, None);
    app.handle_mouse(snare_row.x + 20, snare_row.y + 5, false, false, None);
    app.mouse_ctrl = false;
    {
        let Some(Dialog::File(st)) = app.dialog.as_ref() else {
            panic!("import browser closed");
        };
        assert_eq!(st.import_selection_count(), 3);
    }
    // Space toggles the current (Snare) row off and back on.
    app.handle_keys(&[Key::Space], false, false);
    assert_eq!(
        app.dialog.as_ref().map(|d| match d {
            Dialog::File(st) => st.import_selection_count(),
            _ => 0,
        }),
        Some(2)
    );
    app.handle_keys(&[Key::Space], false, false);
    assert_eq!(
        app.dialog.as_ref().map(|d| match d {
            Dialog::File(st) => st.import_selection_count(),
            _ => 0,
        }),
        Some(3)
    );

    // Click the GROUP IMPORTED toggle through its rendered hotspot.
    assert!(click_spot(&mut app, Action::FileToggleGroup));
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::File(st)) if st.group_import
    ));
    app.file_confirm();
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.instruments[0].name, "Hat");
        assert_eq!(m.instruments[1].name, "Kick");
        assert_eq!(m.instruments[2].name, "Snare");
        assert_eq!(m.instruments[0].samples[0].data.frames(), 80);
        assert_eq!(m.instruments[1].samples[0].data.frames(), 100);
        assert_eq!(m.instruments[2].samples[0].data.frames(), 120);
        assert!(m.instruments[0..3]
            .iter()
            .all(|ins| ins.sample_map.iter().all(|&v| v == 0)));
        assert_eq!(m.instrument_groups.len(), 1);
        let g = &m.instrument_groups[0];
        assert_eq!(
            (g.name.as_str(), g.start, g.count, g.collapsed),
            ("Drum Folder", 0, 3, false)
        );
    }
    assert_eq!(app.selected_instrument, 3);
    assert_eq!(app.selected_instrument_group, Some(0));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Imported 3 audio files as instruments 01-03 in group 'Drum Folder'"));

    // One undo removes both the imported instruments and the group.
    app.do_undo();
    {
        let eng = app.lock();
        assert!(eng.module.instrument_groups.is_empty());
        assert!(eng.module.instruments[0].is_unused_slot());
        assert!(eng.module.instruments[2].is_unused_slot());
    }
    app.do_redo();
    assert_eq!(app.lock().module.instrument_groups.len(), 1);

    // Ctrl+I / Sample Import uses Ctrl+A multi-select to add several samples
    // to the current instrument instead of creating new instruments.
    let mut samples_app = make_app(Module::new(4));
    samples_app.last_dir = folder.clone();
    samples_app.select_instrument(2);
    samples_app.execute_action(Action::SampleImport);
    samples_app.handle_keys(&[Key::A], false, true);
    {
        let Some(Dialog::File(st)) = samples_app.dialog.as_ref() else {
            panic!("sample import browser closed");
        };
        assert!(!st.import_as_new);
        assert_eq!(st.import_selection_count(), 3);
        let (_, spots) = {
            let eng = samples_app.lock();
            render::render(&samples_app, &eng)
        };
        assert!(
            !spots.iter().any(|h| h.action == Action::FileToggleGroup),
            "group toggle is only for new-instrument import"
        );
    }
    samples_app.file_confirm();
    assert!(samples_app.dialog.is_none());
    {
        let eng = samples_app.lock();
        let ins = &eng.module.instruments[1];
        assert_eq!(ins.samples.len(), 3);
        assert_eq!(ins.samples[0].name, "Hat");
        assert_eq!(ins.samples[1].name, "Kick");
        assert_eq!(ins.samples[2].name, "Snare");
        assert!(eng.module.instrument_groups.is_empty());
    }
    assert!(samples_app
        .status_message()
        .unwrap_or("")
        .contains("Imported 3 audio file(s)"));

    // Without a contiguous free run, grouping is skipped with a notice while
    // the files are still imported into free slots.
    let mut fragmented = Module::new(4);
    for (i, ins) in fragmented.instruments.iter_mut().enumerate() {
        if i != 0 && i != 2 {
            ins.name = format!("Filled {i}");
            ins.samples.push(loomtrak::model::Sample {
                name: "x".into(),
                data: vec![0.0; 4].into(),
                ..Default::default()
            });
        }
    }
    let mut frag_app = make_app(fragmented);
    frag_app.last_dir = folder.clone();
    frag_app.select_instrument(1);
    frag_app.open_import_new_instrument();
    match frag_app.dialog.as_mut() {
        Some(Dialog::File(st)) => {
            st.group_import = true;
            st.marked = vec![false; st.entries.len()];
            for (i, e) in st.entries.iter().enumerate() {
                if e.name == "Kick.wav" || e.name == "Snare.wav" {
                    st.marked[i] = true;
                }
            }
        }
        _ => panic!("expected fragmented import browser"),
    }
    frag_app.file_confirm();
    {
        let eng = frag_app.lock();
        assert_eq!(eng.module.instruments[0].name, "Kick");
        assert_eq!(eng.module.instruments[2].name, "Snare");
        assert!(eng.module.instrument_groups.is_empty());
    }
    match &frag_app.dialog {
        Some(Dialog::Message {
            title,
            lines,
            error,
        }) => {
            assert_eq!(title, "Import notes");
            assert!(!error);
            assert!(lines.iter().any(|l| l.contains("no contiguous free")));
        }
        other => panic!("expected import notes dialog, got {other:?}"),
    }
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
fn grid_creates_from_instrument_group_edits_steps_rows_pages_and_instruments() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;
    app.handle_keys(&[Key::B], true, true);
    assert_eq!(app.screen, Screen::Grid);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridCreateGroup(0)));
    assert!(spots.iter().any(|h| h.action == Action::GridCreateKit(0)));

    // Create from the DRUMS instrument group (indices 0..4 in demo).
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().expect("grid created");
        assert_eq!(grid.name, "DRUMS");
        assert_eq!(grid.base_channel, 8);
        assert_eq!(grid.columns, vec![1, 2, 3, 4]);
        assert_eq!(eng.module.channels, 12);
        let cg = eng
            .module
            .channel_groups
            .iter()
            .find(|g| g.name == "DRUMS")
            .expect("collapsible GRID channel group");
        assert_eq!((cg.start, cg.count, cg.collapsed), (8, 4, false));
    }
    assert!(app.lock().module.channels > 8);
    // Dashboard exposes the editor controls.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridColumnAdd));
    assert!(spots.iter().any(|h| h.action == Action::GridColumnRemove));
    assert!(spots.iter().any(|h| h.action == Action::GridStep(0, 0)));

    // Step 1 of the Kick column toggles a note on CH09 at row 0.
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, 8, 12);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(cell.instrument, 1);
    }
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert_eq!(app.lock().module.patterns[0].get(0, 8, 12).note, 0);

    // Page 2 maps step row 3 to pattern row 18.
    assert!(click_spot(&mut app, Action::GridPageNext));
    assert_eq!(app.grid_page, 1);
    assert!(click_spot(&mut app, Action::GridStep(3, 2)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(18, 11, 12);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(cell.instrument, 4);
    }
    app.do_undo();
    assert_eq!(app.lock().module.patterns[0].get(18, 11, 12).note, 0);
    assert!(click_spot(&mut app, Action::GridPagePrev));
    assert_eq!(app.grid_page, 0);

    // Extend and detach a column: extending grows channels, detaching keeps
    // the channel and its data (no channel groups are rewritten).
    assert!(click_spot(&mut app, Action::GridColumnAdd));
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        assert_eq!(grid.columns.len(), 5);
        assert_eq!(grid.columns.last().copied(), Some(1));
        assert_eq!(eng.module.channels, 13);
        let cg = eng
            .module
            .channel_groups
            .iter()
            .find(|g| g.name == "DRUMS")
            .expect("GRID-owned channel group");
        assert_eq!((cg.start, cg.count), (8, 5));
    }
    assert!(click_spot(&mut app, Action::GridColumnRemove));
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        assert_eq!(grid.columns.len(), 4);
        assert_eq!(eng.module.channels, 13);
        let cg = eng
            .module
            .channel_groups
            .iter()
            .find(|g| g.name == "DRUMS")
            .expect("GRID-owned channel group");
        assert_eq!((cg.start, cg.count), (8, 4));
    }

    // Column header opens the picker; picking remaps existing hits in that column.
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(click_spot(&mut app, Action::GridColumnPick(0)));
    assert!(matches!(app.dialog, Some(Dialog::GridInstrument(_))));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridPickColumn(4)));
    assert!(spots.iter().any(|h| h.action == Action::GridPickCancel));
    assert!(click_spot(&mut app, Action::GridPickColumn(4)));
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        assert_eq!(grid.columns[0], 5);
        let cell = eng.module.patterns[0].get(0, 8, 13);
        assert_eq!(cell.instrument, 5);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
    }

    // Keyboard navigation/step toggle and picker cancel.
    app.grid_row = 0;
    app.grid_col = 0;
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(app.grid_col, 1);
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.grid_row, 1);
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(1, 9, 13);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(cell.instrument, 2);
    }
    app.handle_keys(&[Key::I], false, false);
    assert!(matches!(app.dialog, Some(Dialog::GridInstrument(_))));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // Wider grids keep the selected column scrolling into a 10-column window.
    for _ in 0..8 {
        app.grid_append_column();
    }
    assert_eq!(app.lock().module.grids.first().unwrap().columns.len(), 12);
    assert_eq!(app.grid_col, 11);
    assert_eq!(app.grid_col_scroll, 2);
    app.grid_scroll_columns(-1);
    assert_eq!(app.grid_col_scroll, 1);
    assert_eq!(app.grid_col, 10);
}

#[test]
fn space_on_grid_plays_and_pauses_page_preview_without_painting() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    app.grid_col = 0;
    app.grid_row = 0;
    let before = app.lock().module.patterns[0].cells.clone();

    // Space starts the GRID page preview (like F5) and never toggles the step.
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert!(eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((0, 16)));
    }
    assert_eq!(app.lock().module.patterns[0].cells, before);
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(
            eng.playing && eng.paused,
            "second Space pauses the GRID preview"
        );
    }
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(
            eng.playing && !eng.paused && eng.preview_grid_only,
            "third Space resumes the GRID preview"
        );
    }
    app.execute_action(Action::Stop);
    assert_eq!(app.lock().module.patterns[0].cells, before);

    // Enter still paints/clears the cursor step.
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let m = &eng.module;
        let ch = m.grids[0].channel_for_column(0);
        let cell = m.patterns[0].get(0, ch, m.channels);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.patterns[0].cells, before);
}

#[test]
fn paging_grid_while_previewing_retargets_the_loop_to_the_new_page() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));

    // Space previews the visible page (page 1, rows 0..16).
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((0, 16)));
        assert_eq!(eng.row, 0);
    }

    // Paging to page 2 while the preview runs moves the loop with the view.
    assert!(click_spot(&mut app, Action::GridPageNext));
    assert_eq!(app.grid_page, 1);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((16, 32)));
        assert_eq!(eng.row, 16);
    }

    // Jump to page 4 (rows 48..64): Space now pauses/resumes page 4, not page 1.
    assert!(click_spot(&mut app, Action::GridPageNext));
    assert!(click_spot(&mut app, Action::GridPageNext));
    assert_eq!(app.grid_page, 3);
    {
        let eng = app.lock();
        assert_eq!(eng.loop_rows, Some((48, 64)));
        assert_eq!(eng.row, 48);
    }
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().paused);
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((48, 64)));
    }

    // Paging while paused retargets and plays the newly shown page.
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().paused);
    assert!(click_spot(&mut app, Action::GridPagePrev));
    assert_eq!(app.grid_page, 2);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((32, 48)));
        assert_eq!(eng.row, 32);
    }

    // With no preview active, paging only changes the visible page.
    app.execute_action(Action::Stop);
    assert!(click_spot(&mut app, Action::GridPagePrev));
    assert_eq!(app.grid_page, 1);
    {
        let eng = app.lock();
        assert!(!eng.playing);
        assert_eq!(eng.loop_rows, None);
    }
}

#[test]
fn paging_loom3_acid_grid_while_previewing_retargets_the_loop() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateLoom3Acid));
    let acid_view = {
        let eng = app.lock();
        app.grid_acid_view_active(&eng.module)
    };
    assert!(acid_view, "Loom3 GRID opens in the horizontal ACID view");

    app.handle_keys(&[Key::Space], false, false);
    assert_eq!(app.lock().loop_rows, Some((0, 16)));

    // The acid view's < 3/4 > page buttons retarget the running preview.
    assert!(click_spot(&mut app, Action::GridPageNext));
    assert!(click_spot(&mut app, Action::GridPageNext));
    assert_eq!(app.grid_page, 2);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((32, 48)));
        assert_eq!(eng.row, 32);
    }

    // Space pauses/resumes the page-3 loop rather than looping page 1.
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().paused);
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((32, 48)));
    }
    app.execute_action(Action::Stop);
}

#[test]
fn space_on_grid_after_pausing_pattern_song_starts_grid_preview() {
    let mut app = make_app(build_demo_song());
    // Set up a GRID instrument first.
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    // Switch to Pattern, play song, then pause it.
    app.execute_action(Action::Tab(Screen::Pattern));
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().playing && !app.lock().paused && !app.lock().preview_grid_only);
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().playing && app.lock().paused && !app.lock().preview_grid_only);

    // Switch back to GRID and press Space: must start GRID preview, not resume the song.
    app.execute_action(Action::Tab(Screen::Grid));
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert!(
            eng.preview_grid_only,
            "Space on GRID after pausing the song should start GRID preview"
        );
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.loop_rows, Some((0, 16)));
    }
}

#[test]
fn leaving_grid_preview_returns_pattern_f5_to_whole_song() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    app.handle_keys(&[Key::F5], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((0, 16)));
    }

    // Suppress the page preview with Space (pause), then switch to Pattern:
    // switching away from GRID must end the grid-only page loop.
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().paused);
    app.handle_keys(&[Key::F2], false, false);
    assert_eq!(app.screen, Screen::Pattern);
    {
        let eng = app.lock();
        assert!(!eng.playing, "leaving GRID stops its page preview");
        assert!(!eng.paused);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.loop_rows, None);
        assert_eq!(eng.preview_grid_channels, None);
    }

    // Pattern Space/F5 now starts whole-song playback, not a page loop.
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.loop_rows, None);
        assert_eq!(eng.preview_channels, None);
    }
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().paused);
    app.handle_keys(&[Key::F8], false, false);
    app.handle_keys(&[Key::F5], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert_eq!(eng.loop_rows, None);
        assert!(!eng.preview_grid_only);
    }
    app.execute_action(Action::Stop);

    // Clicking the Pattern tab (Action::Tab) also stops an active GRID
    // preview instead of carrying the page loop into Pattern.
    app.screen = Screen::Grid;
    app.handle_keys(&[Key::F5], false, false);
    assert!(app.lock().preview_grid_only);
    app.execute_action(Action::Tab(Screen::Pattern));
    {
        let eng = app.lock();
        assert!(!eng.playing);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.loop_rows, None);
    }
}

#[test]
fn space_after_creating_second_grid_previews_the_new_grid() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    assert_eq!(app.grid_index, 0);

    // Start then pause the first GRID's page preview with Space.
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.preview_grid_only);
        assert_eq!(eng.preview_grid_channels, Some((8, 12)));
    }
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.paused);
        assert_eq!(eng.preview_grid_channels, Some((8, 12)));
    }

    // Open setup and create a second GRID from SYNTH (appends CH13-15).
    assert!(click_spot(&mut app, Action::GridSetupOpen));
    assert!(click_spot(&mut app, Action::GridCreateGroup(1)));
    assert!(!app.grid_setup_mode);
    assert_eq!(app.grid_index, 1);
    {
        let eng = app.lock();
        assert_eq!(eng.module.grids.len(), 2);
        assert_eq!(eng.module.grids[1].name, "SYNTH");
        assert_eq!(eng.module.grids[1].base_channel, 12);
        assert!(
            !eng.playing && !eng.paused,
            "creating a new GRID stops the old GRID page preview"
        );
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.preview_grid_channels, None);
        assert_eq!(eng.loop_rows, None);
    }

    // Space now previews the new GRID, not the previous one.
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert!(eng.preview_grid_only);
        assert_eq!(eng.preview_grid_channels, Some((12, 15)));
        assert_eq!(eng.loop_rows, Some((0, 16)));
    }

    // Switching active GRID also ends the old GRID's preview.
    app.handle_keys(&[Key::Tab], true, false);
    assert_eq!(app.grid_index, 0);
    {
        let eng = app.lock();
        assert!(!eng.playing);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.preview_grid_channels, None);
    }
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
fn grid_right_click_palette_includes_new_member_of_source_group() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(2))); // ACCENTS I08-I09
    assert_eq!(app.lock().module.grids[0].columns, vec![8, 9]);

    // Add a new instrument (slot I0A) and include it in the ACCENTS group.
    app.new_instrument();
    assert_eq!(app.selected_instrument, 10);
    app.lock().module.instruments[9].name = "New Accent".into();
    app.lock().module.instrument_groups[2].count = 3;

    // It must appear in the right-click SOUND PALETTE popup.
    let (cx, cy) = grid_cell_center(&app, 0, 0);
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    assert!(app.grid_palette_popup.is_some());
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridPalette(8)));
    assert!(spots.iter().any(|h| h.action == Action::GridPalette(9)));
    assert!(
        spots.iter().any(|h| h.action == Action::GridPalette(10)),
        "new group instrument must be selectable from the SOUND PALETTE"
    );
    assert!(click_spot(&mut app, Action::GridPalette(10)));
    assert!(app.grid_palette_popup.is_none());
    assert_eq!(app.grid_paint, Some(10));

    // Painting with the new palette color uses instrument 10.
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let m = &eng.module;
        let ch = m.grids[0].channel_for_column(0);
        assert_eq!(m.patterns[0].get(0, ch, m.channels).instrument, 10);
    }
}

#[test]
fn grid_column_add_clears_stale_selection_and_uses_paint_color() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    let ins1 = app.lock().module.grids[0].columns[1];
    assert!(pick_grid_palette(&mut app, ins1));

    // Select-all + copy leaves selection and clipboard active; adding a column
    // must clear that structural state so clicks edit instead of pasting.
    app.handle_keys(&[Key::A], false, true);
    app.handle_keys(&[Key::C], false, true);
    assert!(app.grid_sel.is_some());
    assert!(app.grid_clip.is_some());
    assert!(click_spot(&mut app, Action::GridColumnAdd));
    assert!(app.grid_sel.is_none());
    assert!(app.grid_clip.is_none());
    {
        let eng = app.lock();
        let grid = &eng.module.grids[0];
        assert_eq!(grid.columns.last().copied(), Some(ins1));
    }
    // A plain click on an empty cell paints instead of pasting an old block.
    let (cx, cy) = grid_cell_center(&app, 4, 2);
    app.grid_last_click = None;
    app.handle_mouse(cx, cy, true, false, None);
    app.handle_mouse(cx, cy, false, false, None);
    {
        let eng = app.lock();
        let m = &eng.module;
        let ch = m.grids[0].channel_for_column(4);
        let cell = m.patterns[0].get(2, ch, m.channels);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(cell.instrument, ins1);
    }
}

#[test]
fn grid_shift_drag_selects_copies_and_click_pastes_blocks() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));

    // Seed a kick/snare beat plus one destination hit that the copied block's
    // off-cell must clear when pasted.
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(click_spot(&mut app, Action::GridStep(0, 2)));
    assert!(click_spot(&mut app, Action::GridStep(1, 2)));
    assert!(click_spot(&mut app, Action::GridStep(0, 4)));
    assert!(click_spot(&mut app, Action::GridStep(2, 5)));
    let before_drag = app.lock().module.patterns[0].cells.clone();

    // Shift+drag selects columns 0-1 x steps 0-2 without toggling any step.
    let (x0, y0) = grid_cell_center(&app, 0, 0);
    let (x1, y1) = grid_cell_center(&app, 1, 2);
    app.handle_mouse(x0, y0, true, true, None);
    app.handle_mouse(x1, y1, true, true, None);
    app.handle_mouse(x1, y1, false, true, None);
    assert_eq!(app.grid_sel.unwrap().bounds(), (0, 1, 0, 2));
    assert_eq!(app.lock().module.patterns[0].cells, before_drag);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Selected 2 cols x 3 steps GRID block"));

    // Ctrl+C copies the 3-row x 2-column on/off pattern.
    app.handle_keys(&[Key::C], false, true);
    {
        let clip = app.grid_clip.as_ref().expect("copied GRID block");
        assert_eq!((clip.rows, clip.cols), (3, 2));
        let on_grid: Vec<Vec<bool>> = clip
            .cells
            .iter()
            .map(|row| row.iter().map(|c| c.on).collect())
            .collect();
        assert_eq!(
            on_grid,
            vec![vec![true, false], vec![false, false], vec![true, true],]
        );
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Copied 2 cols x 3 steps GRID block (3 on steps"));

    // Plain left click on another cell pastes the block anchored there.
    let (px, py) = grid_cell_center(&app, 2, 4);
    app.handle_mouse(px, py, true, false, None);
    app.handle_mouse(px, py, false, false, None);
    {
        let eng = app.lock();
        let m = &eng.module;
        // On cells carry the copied block's notes and instruments (paint colors
        // travel with the block), even into other columns.
        assert!(loomtrak::grid::read_step(m, 0, 0, 2, 0, 4));
        assert!(loomtrak::grid::read_step(m, 0, 0, 2, 0, 6));
        assert!(loomtrak::grid::read_step(m, 0, 0, 3, 0, 6));
        // Off cells clear matching destination steps inside the block.
        assert!(!loomtrak::grid::read_step(m, 0, 0, 2, 0, 5));
        assert!(!loomtrak::grid::read_step(m, 0, 0, 3, 0, 4));
        assert!(!loomtrak::grid::read_step(m, 0, 0, 3, 0, 5));
        // Source and unrelated steps stay intact.
        assert!(loomtrak::grid::read_step(m, 0, 0, 0, 0, 0));
        assert!(loomtrak::grid::read_step(m, 0, 0, 0, 0, 4));
        let kick = m.patterns[0].get(4, 10, m.channels);
        assert_eq!(kick.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(kick.instrument, 1);
        let snare = m.patterns[0].get(6, 11, m.channels);
        assert_eq!(snare.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(snare.instrument, 2);
    }
    assert_eq!(app.grid_sel.unwrap().bounds(), (2, 3, 4, 6));

    // The paste is one undoable step.
    app.do_undo();
    {
        let eng = app.lock();
        let m = &eng.module;
        assert!(!loomtrak::grid::read_step(m, 0, 0, 2, 0, 4));
        assert!(loomtrak::grid::read_step(m, 0, 0, 2, 0, 5));
        assert!(!loomtrak::grid::read_step(m, 0, 0, 3, 0, 6));
    }
    app.do_redo();
    {
        let eng = app.lock();
        assert!(loomtrak::grid::read_step(&eng.module, 0, 0, 2, 0, 4));
        assert!(!loomtrak::grid::read_step(&eng.module, 0, 0, 2, 0, 5));
    }

    // Selection stays on the pasted block, so another click stamps it again.
    let (qx, qy) = grid_cell_center(&app, 0, 8);
    app.handle_mouse(qx, qy, true, false, None);
    app.handle_mouse(qx, qy, false, false, None);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert!(loomtrak::grid::read_step(m, 0, 0, 0, 0, 8));
        assert!(loomtrak::grid::read_step(m, 0, 0, 0, 0, 10));
        assert!(loomtrak::grid::read_step(m, 0, 0, 1, 0, 10));
        assert!(!loomtrak::grid::read_step(m, 0, 0, 1, 0, 8));
    }
    assert_eq!(app.grid_sel.unwrap().bounds(), (0, 1, 8, 10));

    // Esc clears the selection (staying on GRID). A single click now selects
    // and keeps the lit cell; a double-click removes it.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.grid_sel.is_none());
    assert_eq!(app.screen, Screen::Grid);
    app.handle_mouse(qx, qy, true, false, None);
    app.handle_mouse(qx, qy, false, false, None);
    assert!(loomtrak::grid::read_step(&app.lock().module, 0, 0, 0, 0, 8));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("double-click clears"));
    app.handle_mouse(qx, qy, true, false, None);
    app.handle_mouse(qx, qy, false, false, None);
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        8
    ));
    assert!(app.grid_sel.is_none());
    assert!(
        app.grid_clip.is_some(),
        "clipboard survives clearing selection"
    );
}

#[test]
fn grid_palette_popup_hover_preview_paints_colors_and_drag_undo() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    let (ch0, ins0, ins1) = {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        (grid.channel_for_column(0), grid.columns[0], grid.columns[1])
    };

    // The GRID sidebar is back to the normal instrument list: the palette is
    // now a right-click popup near the pointer instead of a far-away panel.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| matches!(h.action, Action::InstrumentSelect(_))));
    assert!(!spots
        .iter()
        .any(|h| matches!(h.action, Action::GridPalette(_))));

    // Right-click on the grid opens the floating palette popup.
    let (cx, cy) = grid_cell_center(&app, 0, 0);
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    let popup = app
        .grid_palette_popup
        .expect("right-click opens the palette popup");
    assert!(popup.hover.is_none());
    assert!(app.status_message().unwrap_or("").contains("GRID palette"));

    // The popup renders one swatch per palette instrument.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for ins in [1u8, 2, 3, 4] {
        assert!(
            spots.iter().any(|h| h.action == Action::GridPalette(ins)),
            "popup swatch for I{ins:02X}"
        );
    }
    let swatch = |ins: u8| -> (i32, i32) {
        let h = spots
            .iter()
            .find(|h| h.action == Action::GridPalette(ins))
            .expect("popup swatch hotspot");
        (h.x + h.w / 2, h.y + h.h / 2)
    };
    let (sx0, sy0) = swatch(ins0);
    let (sx1, sy1) = swatch(ins1);

    // Hovering a swatch previews its instrument and highlights it.
    app.handle_mouse(sx1, sy1, false, false, None);
    assert_eq!(app.grid_palette_popup.unwrap().hover, Some(ins1));
    assert!(app.sample_preview_active);
    assert!(app.status_message().unwrap_or("").contains("preview"));
    {
        let eng = app.lock();
        assert!(
            eng.preview_sample_pos(ins1, 0).is_some(),
            "hover starts an audible preview"
        );
    }

    // Moving to another swatch previews that one; leaving the popup stops.
    app.handle_mouse(sx0, sy0, false, false, None);
    assert_eq!(app.grid_palette_popup.unwrap().hover, Some(ins0));
    assert!(app.lock().preview_sample_pos(ins0, 0).is_some());
    app.handle_mouse(cx, cy, false, false, None);
    assert!(app.grid_palette_popup.unwrap().hover.is_none());
    assert!(!app.sample_preview_active);

    // Esc closes the popup without selecting a color.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.grid_palette_popup.is_none());
    assert_eq!(app.screen, Screen::Grid);
    assert_eq!(app.grid_paint, None);

    // Clicking outside the popup closes it and consumes the click (no paint).
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    assert!(app.grid_palette_popup.is_some());
    app.handle_mouse(cx, cy, true, false, None);
    app.handle_mouse(cx, cy, false, false, None);
    assert!(app.grid_palette_popup.is_none());
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        0
    ));

    // Right-click toggles the popup closed again.
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    assert!(app.grid_palette_popup.is_some());
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    assert!(app.grid_palette_popup.is_none());

    // Hover + click a swatch selects the paint color and closes the popup;
    // the hover audition stops instead of looping forever.
    assert!(pick_grid_palette(&mut app, ins1));
    assert_eq!(app.grid_paint, Some(ins1));
    assert_eq!(app.selected_instrument, ins1);
    assert!(!app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(ins1, 0).is_none());

    // Painting a cell with the SNARE color in the Kick column writes that
    // instrument into the ordinary pattern cell.
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(cell.instrument, ins1);
        assert_eq!(
            loomtrak::grid::read_step_data(&eng.module, 0, 0, 0, 0, 0).instrument,
            ins1
        );
    }
    assert!(app.status_message().unwrap_or("").contains("painted"));

    // Give the step velocity 6 and a pitched note; switching to the KICK color
    // and clicking repaints it while keeping note, velocity and effect.
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Minus, Key::Minus], false, false);
    app.handle_keys(&[Key::Q], false, false); // C-5
    assert!(pick_grid_palette(&mut app, ins0));
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.instrument, ins0);
        assert_eq!(cell.note, 61);
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
    }
    assert!(app.status_message().unwrap_or("").contains("repainted"));
    // Single-clicking the same cell with the same selected color selects and
    // keeps it (so it can be edited without deleting it); double-click clears.
    app.grid_last_click = None; // simulate a separate click, not a double-click
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(loomtrak::grid::read_step(&app.lock().module, 0, 0, 0, 0, 0));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("double-click clears"));
    double_click_grid_cell(&mut app, 0, 0);
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        0
    ));
    assert!(app.status_message().unwrap_or("").contains("cleared"));

    // Drag painting traces a stroke with the selected instrument, and the whole
    // stroke undoes as one step.
    assert!(pick_grid_palette(&mut app, ins1));
    let (x0, y0) = grid_cell_center(&app, 0, 0);
    let (_, y1) = grid_cell_center(&app, 0, 1);
    let (_, y2) = grid_cell_center(&app, 0, 2);
    app.handle_mouse(x0, y0, true, false, None);
    app.handle_mouse(x0, y1, true, false, None);
    app.handle_mouse(x0, y2, true, false, None);
    app.handle_mouse(x0, y2, false, false, None);
    {
        let eng = app.lock();
        for row in 0..=2 {
            let cell = eng.module.patterns[0].get(row, ch0, eng.module.channels);
            assert_eq!(cell.instrument, ins1, "row {row}");
            assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
            assert!(!cell.has_effect());
        }
    }
    app.do_undo();
    {
        let eng = app.lock();
        for row in 0..=2 {
            assert!(
                !loomtrak::grid::read_step(&eng.module, 0, 0, 0, 0, row),
                "undo clears stroke row {row}"
            );
        }
    }
    app.do_redo();

    // A piano key on an empty cell paints the selected palette color there too.
    app.grid_col = 0;
    app.grid_row = 5;
    app.handle_keys(&[Key::Z], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(5, ch0, eng.module.channels);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(cell.instrument, ins1);
    }

    // Lit cells render in distinct instrument colors instead of flat green.
    assert!(pick_grid_palette(&mut app, ins0));
    assert!(click_spot(&mut app, Action::GridStep(1, 0)));
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let pixel_at = |col: usize, row: usize| -> u32 {
        let h = spots
            .iter()
            .find(|h| h.action == Action::GridStep(col, row))
            .expect("visible GRID step hotspot");
        frame.px[(h.y + h.h / 2) as usize * SCREEN_W + (h.x + h.w / 2) as usize]
    };
    let snare_px = pixel_at(0, 0);
    let kick_px = pixel_at(1, 0);
    assert_ne!(snare_px, LGREEN, "GRID cell uses instrument color");
    assert_ne!(kick_px, LGREEN, "GRID cell uses instrument color");
    assert_ne!(
        snare_px, kick_px,
        "different instruments render differently"
    );
}

#[test]
fn grid_note_picker_selects_scale_snaps_and_paints_pitches() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    let (ch0, ins0) = {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        (grid.channel_for_column(0), grid.columns[0])
    };

    // NOTE button opens the picker; controls + note tiles are hotspots.
    assert!(click_spot(&mut app, Action::GridNotePickerOpen));
    assert!(app.grid_note_picker.is_some());
    assert!(app.grid_note_picker.unwrap().hover.is_none());
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::GridNoteRootStep(-1)));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::GridNoteScaleStep(1)));
    assert!(spots.iter().any(|h| h.action == Action::GridNoteOctStep(1)));
    assert!(spots.iter().any(|h| h.action == Action::GridNoteAuto));
    assert!(spots.iter().any(|h| h.action == Action::GridNoteSelect(49)));

    // Hovering a note auditions the active paint sound at that pitch.
    let (nx, ny) = {
        let h = spots
            .iter()
            .find(|h| h.action == Action::GridNoteSelect(53))
            .expect("E-4 swatch");
        (h.x + h.w / 2, h.y + h.h / 2)
    };
    app.handle_mouse(nx, ny, false, false, None);
    assert_eq!(app.grid_note_picker.unwrap().hover, Some(53));
    assert!(app.sample_preview_active);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("GRID note: preview"));
    assert!(app.lock().preview_sample_pos(ins0, 0).is_some());
    // Leaving the swatch stops the audition.
    app.handle_mouse(0, 0, false, false, None);
    assert!(app.grid_note_picker.unwrap().hover.is_none());
    assert!(!app.sample_preview_active);

    // Scale/root/octave steppers keep the picker open; C Chromatic -> C Minor
    // filters the note tiles to the scale notes.
    assert!(click_spot(&mut app, Action::GridNoteScaleStep(1)));
    assert!(app.grid_note_picker.is_some());
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        assert_eq!((grid.scale_root, grid.scale), (0, 1));
        assert!(eng.module.modified);
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridNoteSelect(52)));
    assert!(!spots.iter().any(|h| h.action == Action::GridNoteSelect(50)));
    assert!(click_spot(&mut app, Action::GridNoteRootStep(1)));
    assert_eq!(app.lock().module.grids[0].scale_root, 1);
    assert!(click_spot(&mut app, Action::GridNoteRootStep(-1)));
    assert_eq!(app.lock().module.grids[0].scale_root, 0);
    let before = app.grid_note_picker.unwrap().octave;
    assert!(click_spot(&mut app, Action::GridNoteOctStep(1)));
    assert_eq!(app.grid_note_picker.unwrap().octave, before + 1);
    assert!(click_spot(&mut app, Action::GridNoteOctStep(-1)));
    assert_eq!(app.grid_note_picker.unwrap().octave, before);

    // Selecting a tile sets the pencil pitch, closes the popup and stops the
    // hover audition. C Minor tile G-4 (56) is selectable.
    assert!(click_spot(&mut app, Action::GridNoteSelect(56)));
    assert!(app.grid_note_picker.is_none());
    assert_eq!(app.grid_paint_note, Some(56));
    assert!(!app.sample_preview_active);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("GRID note: G-4"));

    // Paint that pitch with the Kick color; velocity 6; then select F-4 (54)
    // and click the same cell: the pitch changes while velocity and color stay.
    assert!(pick_grid_palette(&mut app, ins0));
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.note, 56);
        assert_eq!(cell.instrument, ins0);
    }
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Minus, Key::Minus], false, false);
    assert!(click_spot(&mut app, Action::GridNotePickerOpen));
    assert!(click_spot(&mut app, Action::GridNoteSelect(54)));
    assert_eq!(app.grid_paint_note, Some(54));
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.note, 54);
        assert_eq!(cell.instrument, ins0);
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
    }
    // The exact same pitch+color is kept on a single click; double-click clears.
    app.grid_last_click = None; // simulate a separate click, not a double-click
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(loomtrak::grid::read_step(&app.lock().module, 0, 0, 0, 0, 0));
    double_click_grid_cell(&mut app, 0, 0);
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        0
    ));

    // OFF in the note picker paints a key-off cell (red OFF label), is kept
    // by a single click, and can be cleared with a double-click.
    assert!(click_spot(&mut app, Action::GridNotePickerOpen));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridNoteSelect(97)));
    assert!(click_spot(&mut app, Action::GridNoteSelect(97)));
    assert_eq!(app.grid_paint_note, Some(97));
    app.grid_col = 0;
    app.grid_row = 3;
    assert!(click_spot(&mut app, Action::GridStep(0, 3)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(3, ch0, eng.module.channels);
        assert_eq!(cell.note, 97);
        assert_eq!(cell.instrument, 0);
        assert!(loomtrak::grid::read_step(&eng.module, 0, 0, 0, 0, 3));
    }
    app.grid_last_click = None;
    assert!(click_spot(&mut app, Action::GridStep(0, 3)));
    assert!(loomtrak::grid::read_step(&app.lock().module, 0, 0, 0, 0, 3));
    double_click_grid_cell(&mut app, 0, 3);
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        3
    ));

    // AUTO returns to following the column root note.
    assert!(click_spot(&mut app, Action::GridNotePickerOpen));
    assert!(click_spot(&mut app, Action::GridNoteAuto));
    assert_eq!(app.grid_paint_note, None);
    assert!(app.grid_note_picker.is_none());
    assert!(click_spot(&mut app, Action::GridStep(0, 1)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(1, ch0, eng.module.channels);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
    }

    // Piano keys snap to the active scale: in C Minor, S (C#4 raw 50) snaps
    // to C-4 (49).
    app.grid_col = 0;
    app.grid_row = 2;
    app.handle_keys(&[Key::S], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(2, ch0, eng.module.channels);
        assert_eq!(cell.note, 49);
        assert_eq!(cell.instrument, ins0);
    }
}

#[test]
fn grid_note_picker_scale_dropdown_selects_scale() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    assert!(click_spot(&mut app, Action::GridNotePickerOpen));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridNoteScaleMenu));
    assert!(!spots
        .iter()
        .any(|h| matches!(h.action, Action::GridNoteScaleSelect(_))));

    // Clicking the SCALE value opens the unified scrollable scale dropdown.
    assert!(click_spot(&mut app, Action::GridNoteScaleMenu));
    assert!(app.jam_scale_menu_open);
    assert_eq!(app.scale_menu_anchor, Some(ScaleMenuAnchor::Grid));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let visible = loomtrak::ui::layout::SCALE_MENU_VISIBLE.min(loomtrak::model::JAM_SCALES.len());
    for idx in 0..visible {
        assert!(
            spots
                .iter()
                .any(|h| h.action == Action::JamScaleSelect(idx)),
            "scale dropdown row {idx} missing"
        );
    }

    // Hovering a dropdown row highlights it without auditioning notes.
    let row = spots
        .iter()
        .find(|h| h.action == Action::JamScaleSelect(4))
        .cloned()
        .expect("penta min row");
    app.handle_mouse(row.x + row.w / 2, row.y + row.h / 2, false, false, None);
    assert_eq!(app.jam_scale_menu_hover, Some(4));
    assert!(!app.sample_preview_active);

    // Clicking MAJOR selects it, closes the dropdown, keeps the picker open,
    // and filters the note tiles to C Major notes.
    let major = loomtrak::model::JAM_SCALES
        .iter()
        .position(|s| s.0 == "MAJOR")
        .unwrap();
    assert!(click_spot(&mut app, Action::JamScaleSelect(major)));
    {
        let eng = app.lock();
        let grid = &eng.module.grids[0];
        assert_eq!(grid.scale_idx(), major);
        assert_eq!(grid.scale_name(), "MAJOR");
    }
    assert!(app.grid_note_picker.is_some());
    assert!(!app.jam_scale_menu_open);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridNoteSelect(49)));
    assert!(!spots.iter().any(|h| h.action == Action::GridNoteSelect(50)));

    // Clicking the value again toggles the dropdown closed again.
    assert!(click_spot(&mut app, Action::GridNoteScaleMenu));
    assert!(app.jam_scale_menu_open);
    assert!(click_spot(&mut app, Action::GridNoteScaleMenu));
    assert!(!app.jam_scale_menu_open);
}

#[test]
fn grid_fx_assist_edits_apply_next_preserves_and_clears() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    let (ch0, _ins0) = {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        (grid.channel_for_column(0), grid.columns[0])
    };

    // FX button opens FX Assist for the selected GRID cell in grid context.
    app.grid_col = 0;
    app.grid_row = 0;
    assert!(click_spot(&mut app, Action::GridFxOpen));
    match &app.dialog {
        Some(Dialog::FxAssist(st)) => {
            assert_eq!((st.target_row, st.target_ch), (0, ch0));
            let ctx = st.grid.expect("GRID FX context");
            assert_eq!((ctx.grid, ctx.page, ctx.col, ctx.step), (0, 0, 0, 0));
        }
        other => panic!("expected GRID FxAssist dialog, got {other:?}"),
    }
    let vib = fx_assist::def_index("4").expect("Vibrato");
    assert!(click_spot(&mut app, Action::FxAssistSelect(vib)));
    // Changing the effect auto-starts a non-destructive preview loop of the
    // target GRID cell/channel (empty cell synthesized from column defaults).
    {
        let mut eng = app.lock();
        assert!(eng.fx_preview_active());
        assert!(eng.playing);
        assert_eq!(eng.preview_channels, Some((ch0, ch0 + 1)));
        assert_eq!(eng.loop_rows, Some((0, 1)));
        let mut buf = vec![0.0f32; 2048 * 2];
        eng.render(&mut buf);
        assert!(
            eng.vu_l[ch0] > 0.001,
            "FX preview should be audible on the target channel"
        );
        assert_eq!(eng.vu_l[ch0 + 1], 0.0, "other channels must stay silent");
    }
    assert_eq!(
        app.lock().module.patterns[0].get(0, ch0, 12),
        Cell::default(),
        "preview must not modify the pattern cell"
    );
    // The short auto-preview stops itself at its deadline.
    app.fx_assist_preview_deadline = Some(Instant::now());
    app.update_fx_preview();
    assert!(!app.lock().fx_preview_active());
    assert!(!app.fx_assist_preview_active);

    // TEST / Space toggles a continuous preview loop.
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().fx_preview_active());
    assert!(app.fx_assist_preview_active && app.fx_assist_preview_loop);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("FX preview playing"));
    app.handle_keys(&[Key::Space], false, false);
    assert!(!app.lock().fx_preview_active());
    assert!(!app.fx_assist_preview_active);

    // Apply Next writes step 0 (stopping preview) and advances the GRID
    // cursor/dialog to step 1.
    assert!(click_spot(&mut app, Action::FxAssistApplyNext));
    assert!(!app.lock().fx_preview_active());
    assert!(!app.lock().playing);
    assert_eq!(app.grid_col, 0);
    assert_eq!(app.grid_row, 1);
    match &app.dialog {
        Some(Dialog::FxAssist(st)) => {
            assert_eq!(st.target_row, 1);
            let ctx = st.grid.expect("GRID FX context");
            assert_eq!((ctx.page, ctx.col, ctx.step), (0, 0, 1));
        }
        other => panic!("expected GRID FxAssist dialog, got {other:?}"),
    }
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.effect, 0x04);
        assert_eq!(cell.param, 0x44);
        let data = loomtrak::grid::read_step_data(&eng.module, 0, 0, 0, 0, 0);
        assert!(!data.on, "FX-only cell has no note yet");
        assert_eq!((data.effect, data.param), (0x04, 0x44));
    }
    // Second Apply Next writes step 1 and moves to step 2.
    assert!(click_spot(&mut app, Action::FxAssistApplyNext));
    assert_eq!(app.grid_row, 2);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(1, ch0, eng.module.channels);
        assert_eq!((cell.effect, cell.param), (0x04, 0x44));
    }
    app.execute_action(Action::FxAssistCancel);
    assert!(app.dialog.is_none());

    // Re-open on step 0 with Shift+Enter: existing FX loads into the dialog;
    // Clear removes it from the pattern cell.
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Enter], true, false);
    assert!(matches!(app.dialog, Some(Dialog::FxAssist(_))));
    if let Some(Dialog::FxAssist(st)) = &app.dialog {
        assert_eq!(st.def().code, "4");
        assert_eq!(st.param, 0x44);
    }
    assert!(click_spot(&mut app, Action::FxAssistClear));
    assert!(app.dialog.is_none());
    assert_eq!(
        app.lock().module.patterns[0].get(0, ch0, 12),
        Cell::default()
    );

    // An effect-only cell at step 1 renders and accepts a painted note while
    // preserving its effect/param (read_step_data exposes the off-step FX).
    {
        let eng = app.lock();
        let data = loomtrak::grid::read_step_data(&eng.module, 0, 0, 0, 0, 1);
        assert!(!data.on);
        assert_eq!((data.effect, data.param), (0x04, 0x44));
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridFxOpen));
    app.grid_col = 0;
    app.grid_row = 1;
    assert!(click_spot(&mut app, Action::GridStep(0, 1)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(1, ch0, eng.module.channels);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!((cell.effect, cell.param), (0x04, 0x44));
    }
}

#[test]
fn grid_keyboard_selection_cut_paste_and_page_clipping() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));

    // Shift+arrows extend a keyboard block selection from the cursor.
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(click_spot(&mut app, Action::GridStep(1, 1)));
    app.grid_sel = None;
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Right], true, false);
    app.handle_keys(&[Key::Down], true, false);
    assert_eq!(app.grid_sel.unwrap().bounds(), (0, 1, 0, 1));

    // Ctrl+X copies and clears the selected steps.
    app.handle_keys(&[Key::X], false, true);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert!(!loomtrak::grid::read_step(m, 0, 0, 0, 0, 0));
        assert!(!loomtrak::grid::read_step(m, 0, 0, 1, 0, 1));
    }
    {
        let clip = app.grid_clip.as_ref().expect("cut GRID block");
        assert_eq!((clip.rows, clip.cols), (2, 2));
        let on_grid: Vec<Vec<bool>> = clip
            .cells
            .iter()
            .map(|row| row.iter().map(|c| c.on).collect())
            .collect();
        assert_eq!(on_grid, vec![vec![true, false], vec![false, true]]);
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Cut 2 cols x 2 steps"));

    // Ctrl+V pastes at the GRID cursor.
    app.grid_col = 2;
    app.grid_row = 0;
    app.handle_keys(&[Key::V], false, true);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert!(loomtrak::grid::read_step(m, 0, 0, 2, 0, 0));
        assert!(loomtrak::grid::read_step(m, 0, 0, 3, 0, 1));
        assert!(!loomtrak::grid::read_step(m, 0, 0, 3, 0, 0));
    }
    assert_eq!(app.grid_sel.unwrap().bounds(), (2, 3, 0, 1));

    // Pasting at the page bottom clips to the 16-step page.
    app.grid_col = 0;
    app.grid_row = 15;
    app.handle_keys(&[Key::V], false, true);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert!(loomtrak::grid::read_step(m, 0, 0, 0, 0, 15));
        assert_eq!(
            m.patterns[0].get(16, m.grids.first().unwrap().base_channel, m.channels),
            Cell::default()
        );
    }
    assert_eq!(app.grid_sel.unwrap().bounds(), (0, 1, 15, 15));

    // Ctrl+A selects the visible/whole page; page change clears the selection.
    app.handle_keys(&[Key::A], false, true);
    let (_, _, r0, r1) = app.grid_sel.unwrap().bounds();
    assert_eq!((r0, r1), (0, 15));
    app.handle_keys(&[Key::PageDown], false, false);
    assert_eq!(app.grid_page, 1);
    assert!(app.grid_sel.is_none());

    // Escape clears a selection before it navigates back to Pattern.
    let (cx, cy) = grid_cell_center(&app, 0, 0);
    app.handle_mouse(cx, cy, true, true, None);
    let (dx, dy) = grid_cell_center(&app, 1, 1);
    app.handle_mouse(dx, dy, true, true, None);
    app.handle_mouse(dx, dy, false, true, None);
    assert!(app.grid_sel.is_some());
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.grid_sel.is_none());
    assert_eq!(app.screen, Screen::Grid);
}

#[test]
fn grid_default_kit_order_separate_channels_and_new_pattern() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateKit(0)));
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().expect("kit grid");
        assert_eq!(grid.name, "BOOM");
        assert_eq!(grid.columns.len(), 10);
        assert_eq!(eng.module.channels, 18);
        let kick_ins = grid.columns[0] as usize;
        let cymbal_ins = grid.columns[9] as usize;
        assert!(eng.module.instruments[kick_ins - 1].name.ends_with("Kick"));
        assert!(eng.module.instruments[cymbal_ins - 1]
            .name
            .ends_with("Cymbal"));
        let cg = eng
            .module
            .channel_groups
            .iter()
            .find(|g| g.name == "BOOM")
            .expect("BOOM channel group");
        assert_eq!((cg.start, cg.count), (8, 10));
        let ig = eng
            .module
            .instrument_groups
            .iter()
            .find(|g| g.name == "BOOM")
            .unwrap();
        assert_eq!(ig.count, 10);
        let mut lanes: Vec<usize> = (0..grid.columns.len())
            .map(|c| grid.channel_for_column(c))
            .collect();
        lanes.sort_unstable();
        lanes.dedup();
        assert_eq!(lanes.len(), 10, "each column owns its own channel");
    }
    // Toggling the BOOM channel group in Pattern view keeps its header and
    // newly expanded member lanes in the viewport, with the cursor visible.
    let gi = app
        .lock()
        .module
        .channel_groups
        .iter()
        .position(|g| g.name == "BOOM")
        .unwrap();
    app.screen = Screen::Pattern;
    app.set_pattern_channel_scroll(1);
    app.toggle_channel_group(gi);
    assert!(app.lock().module.channel_groups[gi].collapsed);
    {
        let eng = app.lock();
        let lanes = eng.module.pattern_lanes();
        let h = lanes
            .iter()
            .position(|l| *l == PatternLane::Group(gi))
            .unwrap();
        assert!(h >= app.scroll_channel && h < app.scroll_channel + PAT_VISIBLE_CHANNELS);
        let visible = eng
            .module
            .visible_channels_in_lane_window(app.scroll_channel, PAT_VISIBLE_CHANNELS);
        assert!(visible.contains(&app.cursor_channel));
    }
    app.toggle_channel_group(gi);
    assert!(!app.lock().module.channel_groups[gi].collapsed);
    {
        let eng = app.lock();
        let lanes = eng.module.pattern_lanes();
        // Expanded groups own no lane: keep the first member column visible.
        assert!(!lanes.contains(&PatternLane::Group(gi)));
        let h = lanes
            .iter()
            .position(|l| matches!(l, PatternLane::Channel(c) if *c == 8))
            .expect("first BOOM member lane");
        assert!(
            h >= app.scroll_channel && h < app.scroll_channel + PAT_VISIBLE_CHANNELS,
            "first member column should be visible (h={h}, scroll={}, lanes={})",
            app.scroll_channel,
            lanes.len()
        );
        let visible = eng
            .module
            .visible_channels_in_lane_window(app.scroll_channel, PAT_VISIBLE_CHANNELS);
        assert!(visible.contains(&app.cursor_channel));
    }
    // Same check when collapsing from a viewport deep inside the group.
    app.set_pattern_channel_scroll(8);
    app.toggle_channel_group(gi);
    assert!(app.lock().module.channel_groups[gi].collapsed);
    app.toggle_channel_group(gi);
    assert!(!app.lock().module.channel_groups[gi].collapsed);
    {
        let eng = app.lock();
        let lanes = eng.module.pattern_lanes();
        let h = lanes
            .iter()
            .position(|l| matches!(l, PatternLane::Channel(c) if *c == 8))
            .expect("first BOOM member lane");
        assert!(h >= app.scroll_channel && h < app.scroll_channel + PAT_VISIBLE_CHANNELS);
        let visible = eng
            .module
            .visible_channels_in_lane_window(app.scroll_channel, PAT_VISIBLE_CHANNELS);
        assert!(visible.contains(&app.cursor_channel));
    }
    app.screen = Screen::Grid;
    let before_patterns = app.lock().module.patterns.len();
    assert!(click_spot(&mut app, Action::NewPattern));
    assert_eq!(app.lock().module.patterns.len(), before_patterns + 1);
    assert_eq!(app.selected_order, 1);
    assert_eq!(app.screen, Screen::Grid);
}

#[test]
fn grid_multiple_instruments_attach_navigate_and_preview_independently() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    // First GRID instrument from the DRUMS group appends on CH09-CH12.
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    {
        let eng = app.lock();
        assert_eq!(eng.module.grids.len(), 1);
        assert_eq!(
            (
                eng.module.grids[0].base_channel,
                eng.module.grids[0].columns.len()
            ),
            (8, 4)
        );
        assert_eq!(eng.module.channels, 12);
    }
    // Seed a pattern note in an existing channel before attaching a second
    // non-destructive GRID over it.
    {
        let mut eng = app.lock();
        let chs = eng.module.channels;
        eng.module.patterns[0].set(
            5,
            1,
            chs,
            Cell {
                note: 55,
                instrument: 2,
                ..Cell::default()
            },
        );
        eng.module.patterns[0].set(
            0,
            2,
            chs,
            Cell {
                note: 56,
                instrument: 3,
                ..Cell::default()
            },
        );
    }
    let before_channels = app.lock().module.channels;
    // Open setup from the editor and add a second GRID instrument from SYNTH
    // attached to existing channels 1..4 (overlapping demo data).
    assert!(click_spot(&mut app, Action::GridSetupOpen));
    assert!(app.grid_setup_mode);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridSetupClose));
    assert!(spots.iter().any(|h| h.action == Action::GridSelect(0)));
    app.grid_target_channel = Some(1);
    assert!(click_spot(&mut app, Action::GridCreateGroup(1)));
    assert!(!app.grid_setup_mode);
    assert_eq!(app.grid_index, 1);
    assert_eq!(app.lock().module.channels, before_channels);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.grids.len(), 2);
        assert_eq!(m.grids[1].name, "SYNTH");
        assert_eq!(m.grids[1].base_channel, 1);
        assert_eq!(m.grids[1].columns, vec![5, 6, 7]);
        // Existing notes survive non-destructive attach and show as steps.
        assert_eq!(m.patterns[0].get(5, 1, m.channels).note, 55);
        assert_eq!(m.patterns[0].get(0, 2, m.channels).note, 56);
        assert!(loomtrak::grid::read_step(m, 1, 0, 0, 0, 5));
        assert_eq!(loomtrak::grid::read_step_data(m, 1, 0, 0, 0, 5).note, 55);
        assert!(loomtrak::grid::read_step(m, 1, 0, 1, 0, 0));
        // Each GRID instrument owns a collapsible channel group for its span.
        assert_eq!(m.channel_groups.len(), 2);
        assert!(m
            .channel_groups
            .iter()
            .any(|g| g.name == "DRUMS" && g.start == 8 && g.count == 4));
        assert!(m
            .channel_groups
            .iter()
            .any(|g| g.name == "SYNTH" && g.start == 1 && g.count == 3));
    }
    // Left/Right cross between GRID instruments in channel order at edges
    // (SYNTH CH02-04 -> DRUMS CH09-12), and Tab steps through them.
    // Sorted by channel: SYNTH (base 1) is before DRUMS (base 8).
    app.grid_index = 0; // DRUMS (last in channel order)
    app.grid_col = 3; // last DRUMS column
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(app.grid_index, 0, "DRUMS is last in channel order");
    assert_eq!(app.grid_col, 3);
    app.grid_col = 0;
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(app.grid_index, 1);
    assert_eq!(app.grid_col, 2);
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(app.grid_index, 0);
    assert_eq!(app.grid_col, 0);
    app.handle_keys(&[Key::Tab], false, false);
    assert_eq!(app.grid_index, 0, "DRUMS is the last GRID in channel order");
    app.handle_keys(&[Key::Tab], true, false);
    assert_eq!(app.grid_index, 1);
    app.handle_keys(&[Key::Tab], false, false);
    assert_eq!(app.grid_index, 0);

    // GRID page preview filters only the active GRID instrument's channels.
    app.grid_index = 0;
    assert!(click_spot(&mut app, Action::PlaySong));
    {
        let eng = app.lock();
        assert!(eng.preview_grid_only);
        assert_eq!(eng.preview_grid_channels, Some((8, 12)));
    }
    app.execute_action(Action::Stop);
    app.grid_index = 1;
    assert!(click_spot(&mut app, Action::PlaySong));
    {
        let eng = app.lock();
        assert!(eng.preview_grid_only);
        assert_eq!(eng.preview_grid_channels, Some((1, 4)));
    }
    app.execute_action(Action::Stop);

    // Rendering exposes prev/next/setup controls and the active grid's cells.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridPrev));
    assert!(spots.iter().any(|h| h.action == Action::GridNext));
    assert!(spots.iter().any(|h| h.action == Action::GridSetupOpen));
    assert!(spots.iter().any(|h| h.action == Action::GridStep(0, 0)));

    // Detaching all columns of one GRID removes only that instrument; both
    // its channel data and the other GRID remain.
    app.grid_index = 1;
    for _ in 0..3 {
        assert!(click_spot(&mut app, Action::GridColumnRemove));
    }
    {
        let eng = app.lock();
        assert_eq!(eng.module.grids.len(), 1);
        assert_eq!(eng.module.grids[0].name, "DRUMS");
        assert_eq!(eng.module.channels, before_channels);
        assert_eq!(
            eng.module.patterns[0].get(5, 1, eng.module.channels).note,
            55
        );
        // Detaching the removed GRID instrument also drops its owned group;
        // the remaining GRID's group stays.
        assert_eq!(eng.module.channel_groups.len(), 1);
        assert_eq!(eng.module.channel_groups[0].name, "DRUMS");
    }
}

#[test]
fn grid_delete_key_clears_step_or_selected_block_not_column() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    let cols_before = app.lock().module.grids[0].columns.len();
    let ch0 = app.lock().module.grids[0].channel_for_column(0);

    // Enter/click adds a note, Delete clears the cursor step and keeps columns.
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        assert_eq!(
            eng.module.patterns[0].get(0, ch0, eng.module.channels).note,
            49
        );
    }
    app.grid_col = 0;
    app.grid_row = 0;
    app.grid_sel = None;
    app.handle_keys(&[Key::Delete], false, false);
    {
        let eng = app.lock();
        assert_eq!(
            eng.module.patterns[0].get(0, ch0, eng.module.channels).note,
            0
        );
        assert_eq!(eng.module.grids[0].columns.len(), cols_before);
    }
    assert!(app.status_message().unwrap_or("").contains("cleared"));
    // Undo brings the step back.
    app.do_undo();
    {
        let eng = app.lock();
        assert_eq!(
            eng.module.patterns[0].get(0, ch0, eng.module.channels).note,
            49
        );
    }

    // Backspace clears every lit step inside a selected block as one undo.
    assert!(click_spot(&mut app, Action::GridStep(0, 2)));
    assert!(click_spot(&mut app, Action::GridStep(1, 2)));
    app.grid_col = 0;
    app.grid_row = 2;
    app.grid_sel = Some(GridSelection {
        anchor_col: 0,
        anchor_row: 2,
        col: 1,
        row: 2,
    });
    app.handle_keys(&[Key::Backspace], false, false);
    {
        let eng = app.lock();
        // Row 0 is outside the selected block and stays lit.
        assert_eq!(
            eng.module.patterns[0].get(0, ch0, eng.module.channels).note,
            49
        );
        assert_eq!(
            eng.module.patterns[0].get(2, ch0, eng.module.channels).note,
            0
        );
        let ch1 = eng.module.grids[0].channel_for_column(1);
        assert_eq!(
            eng.module.patterns[0].get(2, ch1, eng.module.channels).note,
            0
        );
        assert_eq!(eng.module.grids[0].columns.len(), cols_before);
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Cleared 2 GRID steps in selection"));
    app.do_undo();
    {
        let eng = app.lock();
        assert_eq!(
            eng.module.patterns[0].get(0, ch0, eng.module.channels).note,
            49
        );
        assert_eq!(
            eng.module.patterns[0].get(2, ch0, eng.module.channels).note,
            49
        );
    }
}

#[test]
fn grid_paint_velocity_stepper_and_ctrl_wheel() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    assert_eq!(app.grid_paint_velocity, 8);
    let ch0 = app.lock().module.grids[0].channel_for_column(0);
    let ch1 = app.lock().module.grids[0].channel_for_column(1);

    // On an empty step the stepper adjusts paint velocity for new notes and
    // clamps to 1..=8.
    for _ in 0..10 {
        app.execute_action(Action::GridPaintVelocityStep(-1));
    }
    assert_eq!(app.grid_paint_velocity, 1);
    for _ in 0..10 {
        app.execute_action(Action::GridPaintVelocityStep(1));
    }
    assert_eq!(app.grid_paint_velocity, 8);
    app.execute_action(Action::GridPaintVelocityStep(-1));
    app.execute_action(Action::GridPaintVelocityStep(-1));
    assert_eq!(app.grid_paint_velocity, 6);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("paint velocity 6/8"));
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
        assert_eq!(
            loomtrak::grid::read_step_velocity(&eng.module, 0, 0, 0, 0, 0),
            Some(6)
        );
    }

    // New notes from piano keys and other columns also use the paint velocity.
    app.grid_col = 0;
    app.grid_row = 1;
    app.grid_sel = None;
    app.handle_keys(&[Key::Z], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(1, ch0, eng.module.channels);
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
    }
    assert!(click_spot(&mut app, Action::GridStep(1, 2)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(2, ch1, eng.module.channels);
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
    }

    // Ctrl+wheel over a GRID cell nudges that step's velocity up/down.
    let (x, y) = grid_cell_center(&app, 0, 0);
    app.mouse_ctrl = true;
    app.handle_mouse(x, y, false, false, Some((0.0, 1.0)));
    assert_eq!(
        loomtrak::grid::read_step_velocity(&app.lock().module, 0, 0, 0, 0, 0),
        Some(7)
    );
    app.handle_mouse(x, y, false, false, Some((0.0, -1.0)));
    assert_eq!(
        loomtrak::grid::read_step_velocity(&app.lock().module, 0, 0, 0, 0, 0),
        Some(6)
    );
    app.mouse_ctrl = false;

    // With the cursor on the lit step, the same V stepper changes that note's
    // velocity and leaves the paint velocity untouched.
    app.execute_action(Action::GridPaintVelocityStep(1));
    assert_eq!(
        loomtrak::grid::read_step_velocity(&app.lock().module, 0, 0, 0, 0, 0),
        Some(7)
    );
    assert_eq!(app.grid_paint_velocity, 6);
    app.execute_action(Action::GridPaintVelocityStep(-1));
    assert_eq!(
        loomtrak::grid::read_step_velocity(&app.lock().module, 0, 0, 0, 0, 0),
        Some(6)
    );

    // Moving to an empty step: stepping back to 8 restores full velocity
    // (implicit, no volume column) for newly placed notes.
    app.grid_col = 0;
    app.grid_row = 3;
    app.grid_sel = None;
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        3
    ));
    app.execute_action(Action::GridPaintVelocityStep(1));
    app.execute_action(Action::GridPaintVelocityStep(1));
    assert_eq!(app.grid_paint_velocity, 8);
    assert!(click_spot(&mut app, Action::GridStep(0, 3)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(3, ch0, eng.module.channels);
        assert!(!cell.is_empty());
        assert_eq!(cell.volume, 0);
    }
}

#[test]
fn grid_play_previews_only_grid_channels_and_loops_the_current_page() {
    let mut m = Module::new(4);
    for (idx, name, value) in [(0usize, "A", 0.4f32), (1, "B", 0.6)] {
        let mut smp = Sample::default();
        smp.name = name.into();
        smp.data = vec![value; 4410].into();
        smp.volume = 64;
        m.instruments[idx].name = name.into();
        m.instruments[idx].samples.push(smp);
        m.instruments[idx].sample_map = [0; 96];
    }
    m.instrument_groups = vec![InstrumentGroup {
        name: "KIT".into(),
        start: 0,
        count: 2,
        collapsed: false,
    }];
    // A non-grid channel note that normal song/pattern playback would sound.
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
    let mut app = make_app(m);
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    // Step 1 of the Kick column plays instrument 1 on appended channel 5 (idx 4).
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(click_spot(&mut app, Action::PlaySong));
    {
        let mut eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert!(eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((0, 16)));
        assert_eq!(eng.pattern_index, 0);
        let mut buf = vec![0.0f32; 2048 * 2];
        eng.render(&mut buf);
        assert!(
            eng.vu_l[4] > 0.01,
            "grid channel should be audible: {}",
            eng.vu_l[4]
        );
        assert_eq!(
            eng.vu_l[0], 0.0,
            "non-grid channel must be silent in GRID preview"
        );
        // After more than one page's worth of frames the loop stays within 0..16.
        let mut long = vec![0.0f32; 100_000 * 2];
        eng.render(&mut long);
        assert!(eng.playing);
        assert!(
            eng.row < 16,
            "GRID preview escaped page loop: row {}",
            eng.row
        );
        assert!(eng.preview_grid_only);
    }
    app.execute_action(Action::Stop);
    {
        let eng = app.lock();
        assert!(!eng.playing);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.loop_rows, None);
    }

    // Page 2 preview loops rows 16..31.
    app.grid_page = 1;
    app.execute_action(Action::PlaySong);
    {
        let eng = app.lock();
        assert_eq!(eng.loop_rows, Some((16, 32)));
        assert_eq!(eng.row, 16);
        assert!(eng.preview_grid_only);
    }
    app.execute_action(Action::Stop);
    // F6/PTN (and the GRID PLAY PAT button) plays the whole pattern with all
    // channels including GRID (no channel filter, no row loop).
    app.execute_action(Action::PlayPattern);
    {
        let mut eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.preview_channels, None);
        assert_eq!(eng.loop_rows, None);
        assert_eq!(eng.pattern_index, 0);
        let mut buf = vec![0.0f32; 2048 * 2];
        eng.render(&mut buf);
        assert!(
            eng.vu_l[0] > 0.01,
            "full pattern preview should include non-GRID channels: {}",
            eng.vu_l[0]
        );
    }
    let (_, grid_spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(grid_spots.iter().any(|h| h.action == Action::PlayPattern));
    // Normal playback from Pattern is unfiltered song mode again.
    app.execute_action(Action::Tab(Screen::Pattern));
    app.execute_action(Action::PlaySong);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.loop_rows, None);
    }
    app.execute_action(Action::Stop);

    // Pattern selection preview: rows 0..=1, CH01 only, looped; right-click in
    // the pattern grid plays the current block.
    {
        let mut eng = app.lock();
        let chs = eng.module.channels;
        eng.module.patterns[0].set(
            0,
            1,
            chs,
            Cell {
                note: 49,
                instrument: 2,
                ..Cell::default()
            },
        );
        eng.module.patterns[0].set(
            1,
            0,
            chs,
            Cell {
                note: 49,
                instrument: 1,
                ..Cell::default()
            },
        );
    }
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 1,
        ch: 0,
    });
    let rx = PAT_GUTTER + 5;
    let ry = PAT_ROWS_Y + 5;
    app.handle_mouse_right(rx, ry, true);
    app.handle_mouse_right(rx, ry, false);
    assert!(
        app.pattern_sel_loop,
        "right-click selection preview must auto-arm the Loop? checkbox"
    );
    {
        let mut eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.preview_channels, Some((0, 1)));
        assert_eq!(eng.loop_rows, Some((0, 2)));
        assert_eq!(eng.pattern_index, 0);
        assert_eq!(eng.row, 0);
        let mut buf = vec![0.0f32; 2048 * 2];
        eng.render(&mut buf);
        assert!(
            eng.vu_l[0] > 0.01,
            "selected channel should be audible: {}",
            eng.vu_l[0]
        );
        assert_eq!(
            eng.vu_l[1], 0.0,
            "unselected channel must be silent in selection preview"
        );
        let mut long = vec![0.0f32; 100_000 * 2];
        eng.render(&mut long);
        assert!(eng.playing);
        assert!(
            eng.row < 2,
            "selection preview escaped row loop: row {}",
            eng.row
        );
    }
    app.execute_action(Action::Stop);
    assert!(
        app.pattern_sel_loop,
        "Loop? stays armed after stopping the selection preview"
    );
    {
        let eng = app.lock();
        assert!(!eng.playing);
        assert_eq!(eng.preview_channels, None);
        assert_eq!(eng.loop_rows, None);
    }
    // Toolbar PLAY SEL button restarts the same selection preview (and keeps
    // Loop? armed even if it was unchecked).
    app.pattern_sel_loop = false;
    assert!(click_spot(&mut app, Action::PlaySelection));
    assert!(app.pattern_sel_loop);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.preview_channels, Some((0, 1)));
        assert_eq!(eng.loop_rows, Some((0, 2)));
    }
    app.execute_action(Action::Stop);
    // Right-click with no selection gives a hint instead of playing.
    app.pattern_sel = None;
    app.handle_mouse_right(rx, ry, true);
    app.handle_mouse_right(rx, ry, false);
    assert!(!app.lock().playing);
    assert!(!app.pattern_sel_loop);
    assert!(app.status_message().unwrap_or("").contains("Drag-select"));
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
fn grid_setup_target_channel_overwrite_and_selectors() {
    let mut m = build_demo_song();
    m.channel_groups = vec![ChannelGroup {
        name: "OLD".into(),
        start: 0,
        count: 8,
        collapsed: false,
    }];
    let mut arr = Arranger::identity(m.orders.len(), m.channels);
    arr.slots[0][2] = LaneRef::Off;
    m.arranger = Some(arr);
    let mark = |note, ins| Cell {
        note,
        instrument: ins,
        ..Cell::default()
    };
    m.patterns[0].set(5, 0, m.channels, mark(49, 1));
    m.patterns[0].set(0, 2, m.channels, mark(50, 2));
    m.patterns[0].set(7, 3, m.channels, mark(51, 3));
    let mut app = make_app(m);
    app.screen = Screen::Grid;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridTargetPrev));
    assert!(spots.iter().any(|h| h.action == Action::GridTargetNext));
    assert!(spots.iter().any(|h| h.action == Action::GridTargetAuto));

    // Keyboard Left/Right adjust the target start channel on setup; Home
    // resets it to auto-append.
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(app.grid_target_channel, Some(7));
    app.handle_keys(&[Key::Home], false, false);
    assert_eq!(app.grid_target_channel, None);
    assert!(click_spot(&mut app, Action::GridTargetNext));
    assert_eq!(app.grid_target_channel, Some(9));
    app.grid_target_channel = Some(3);
    assert!(click_spot(&mut app, Action::GridTargetAuto));
    assert_eq!(app.grid_target_channel, None);

    // Choose CH03 (0-based 2) by stepping back from auto append at CH09.
    for _ in 0..6 {
        assert!(click_spot(&mut app, Action::GridTargetPrev));
    }
    assert_eq!(app.grid_target_channel, Some(2));
    assert!(app.status_message().unwrap_or("").contains("CH03"));

    assert!(click_spot(&mut app, Action::GridCreateKit(0)));
    assert!(app.grid_target_channel.is_none());
    assert!(app.status_message().unwrap_or("").contains("attached"));
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().expect("kit grid");
        assert_eq!(grid.name, "BOOM");
        assert_eq!(grid.base_channel, 2);
        assert_eq!(grid.columns.len(), 10);
        assert_eq!(eng.module.channels, 12);
        // Non-destructive attach: existing notes inside and outside the span
        // stay in place across every pattern.
        assert_eq!(
            eng.module.patterns[0].get(5, 0, eng.module.channels).note,
            49
        );
        assert_eq!(
            eng.module.patterns[0].get(0, 2, eng.module.channels).note,
            50
        );
        assert_eq!(
            eng.module.patterns[0].get(7, 3, eng.module.channels).note,
            51
        );
        // Existing channel groups and arranger lane overrides are untouched;
        // no BOOM channel group is invented.
        assert_eq!(eng.module.channel_groups.len(), 1);
        assert_eq!(eng.module.channel_groups[0].name, "OLD");
        assert_eq!(
            (
                eng.module.channel_groups[0].start,
                eng.module.channel_groups[0].count
            ),
            (0, 8)
        );
        assert_eq!(
            eng.module.arranger.as_ref().unwrap().slots[0][2],
            LaneRef::Off
        );
    }
    // Creation is undoable as one module snapshot.
    app.do_undo();
    {
        let eng = app.lock();
        assert!(eng.module.grids.is_empty());
        assert_eq!(eng.module.channels, 8);
        assert_eq!(eng.module.patterns[0].get(0, 2, 8).note, 50);
        assert_eq!(eng.module.channel_groups.len(), 1);
        assert_eq!(eng.module.channel_groups[0].name, "OLD");
    }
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

#[test]
fn grid_velocity_note_root_latch_and_clipboard_expression() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    let (ch0, ins0) = {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        (grid.channel_for_column(0), grid.columns[0])
    };
    // Velocity: toggle step on then lower its level with '-' (2 -> 6/8).
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    app.handle_keys(&[Key::Minus, Key::Minus], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(
            loomtrak::grid::read_step_velocity(&eng.module, 0, 0, 0, 0, 0),
            Some(6)
        );
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
        assert_eq!(cell.instrument, ins0);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
    }
    assert!(app.status_message().unwrap_or("").contains("velocity 6/8"));
    // A further press at no change / off cell gives helpful status.
    app.grid_col = 2;
    app.grid_row = 3;
    app.handle_keys(&[Key::Minus], false, false);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Turn a step on first"));

    // Piano note entry writes a real note into the cursor step while keeping
    // the step's velocity; Q at octave 4 is C-5 (note 61).
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Q], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.note, 61);
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
        assert_eq!(cell.instrument, ins0);
    }
    assert!(app.status_message().unwrap_or("").contains("C-5"));
    // '['/' ]' change the note-entry octave.
    app.handle_keys(&[Key::LeftBracket], false, false);
    assert_eq!(app.octave, 3);
    app.handle_keys(&[Key::RightBracket], false, false);
    assert_eq!(app.octave, 4);

    // ROOT latch: click ROOT, lower octave, press Z -> C-3 (note 37) becomes
    // column 1's root; existing hits keep their note and new clicks use it.
    assert!(click_spot(&mut app, Action::GridColumnRoot));
    assert!(app.grid_note_latch);
    app.handle_keys(&[Key::LeftBracket, Key::Z], false, false);
    assert!(!app.grid_note_latch);
    assert_eq!(app.octave, 3);
    {
        let eng = app.lock();
        assert_eq!(eng.module.grids.first().unwrap().root_note(0), 37);
        assert_eq!(
            eng.module.patterns[0].get(0, ch0, eng.module.channels).note,
            61
        );
    }
    app.handle_keys(&[Key::RightBracket], false, false);
    assert_eq!(app.octave, 4);
    assert!(click_spot(&mut app, Action::GridStep(0, 1)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(1, ch0, eng.module.channels);
        assert_eq!(cell.note, 37);
        assert_eq!(eng.module.grids.first().unwrap().root_note(0), 37);
    }

    // Copy the 1-col x 2-step block and paste it into column 2: source note,
    // instrument (paint color) and velocity travel with the beat.
    app.grid_sel = Some(GridSelection {
        anchor_col: 0,
        anchor_row: 0,
        col: 0,
        row: 1,
    });
    app.handle_keys(&[Key::C], false, true);
    app.grid_col = 1;
    app.grid_row = 0;
    app.handle_keys(&[Key::V], false, true);
    {
        let eng = app.lock();
        let m = &eng.module;
        let c0 = m.patterns[0].get(0, ch0 + 1, m.channels);
        assert_eq!(c0.note, 61);
        assert_eq!(c0.instrument, ins0);
        assert_eq!(c0.volume, loomtrak::grid::velocity_byte(6));
        let c1 = m.patterns[0].get(1, ch0 + 1, m.channels);
        assert_eq!(c1.note, 37);
        assert_eq!(c1.instrument, ins0);
        assert_eq!(
            loomtrak::grid::read_step_velocity(m, 0, 0, 1, 0, 1),
            Some(8)
        );
    }
    // Selection now spans the pasted block: '-' lowers both lit steps at once.
    app.handle_keys(&[Key::Minus], false, false);
    {
        let eng = app.lock();
        assert_eq!(
            loomtrak::grid::read_step_velocity(&eng.module, 0, 0, 1, 0, 0),
            Some(5)
        );
        assert_eq!(
            loomtrak::grid::read_step_velocity(&eng.module, 0, 0, 1, 0, 1),
            Some(7)
        );
    }
    // One undo restores both velocity bytes from the bulk adjustment.
    app.do_undo();
    {
        let eng = app.lock();
        assert_eq!(
            loomtrak::grid::read_step_velocity(&eng.module, 0, 0, 1, 0, 0),
            Some(6)
        );
        assert_eq!(
            loomtrak::grid::read_step_velocity(&eng.module, 0, 0, 1, 0, 1),
            Some(8)
        );
    }
}

#[test]
fn grid_generator_dialog_euclid_and_random_tools() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    // Select the whole page (4 columns x 16 steps) and open the generator.
    app.handle_keys(&[Key::A], false, true);
    app.handle_keys(&[Key::E], false, true);
    match app.dialog.as_ref() {
        Some(Dialog::GridGen(st)) => {
            assert_eq!((st.col0, st.col1, st.step0, st.step1), (0, 3, 0, 15));
            assert_eq!(st.mode, GridGenMode::Euclid);
            assert_eq!((st.pulses, st.cycle, st.rotate), (4, 16, 0));
        }
        other => panic!("expected GRID generator dialog, got {other:?}"),
    }
    // Modal renders clickable field arrows, Apply and Cancel.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::GridGenAdjust(0, 1)));
    assert!(spots.iter().any(|h| h.action == Action::GridGenApply));
    assert!(spots.iter().any(|h| h.action == Action::GridGenCancel));

    // Move to ROTATE, shift it +1, then apply: hits land at 1,5,9,13.
    app.handle_keys(&[Key::Down, Key::Down, Key::Down, Key::Right], false, false);
    match app.dialog.as_ref() {
        Some(Dialog::GridGen(st)) => assert_eq!(st.rotate, 1),
        _ => panic!("generator dialog closed unexpectedly"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    for col in 0..4 {
        for step in 0..16 {
            let on = loomtrak::grid::read_step_data(&app.lock().module, 0, 0, col, 0, step).on;
            assert_eq!(on, matches!(step, 1 | 5 | 9 | 13), "col {col} step {step}");
        }
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Euclidean 4 pulses / 16 steps"));
    // Undo removes the generated Euclidean pattern in one step.
    app.do_undo();
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        1
    ));

    // Open again, switch MODE to RANDOM, set DENSITY 8/8, apply -> all on.
    app.handle_keys(&[Key::E], false, true);
    app.handle_keys(&[Key::Right], false, false); // toggle MODE
    match app.dialog.as_ref() {
        Some(Dialog::GridGen(st)) => assert_eq!(st.mode, GridGenMode::Random),
        _ => panic!("generator dialog closed unexpectedly"),
    }
    // Active field indices for Random: 0 MODE, 1 DENSITY.
    app.handle_keys(&[Key::Down], false, false);
    for _ in 0..4 {
        app.handle_keys(&[Key::Right], false, false);
    }
    match app.dialog.as_ref() {
        Some(Dialog::GridGen(st)) => {
            assert_eq!(st.density, 8);
            assert_eq!(
                st.visible_fields(),
                vec![GridGenField::Mode, GridGenField::Density]
            );
        }
        _ => panic!("generator dialog closed unexpectedly"),
    }
    // Click the APPLY button hotspot while the modal is up.
    app.handle_keys(&[Key::Down, Key::Up], false, false);
    assert!(click_spot(&mut app, Action::GridGenApply));
    assert!(app.dialog.is_none());
    for col in 0..4 {
        for step in 0..16 {
            let data = loomtrak::grid::read_step_data(&app.lock().module, 0, 0, col, 0, step);
            assert!(data.on, "random 8/8 should light col {col} step {step}");
            assert_eq!(data.note, loomtrak::grid::GRID_NOTE);
            assert_eq!(data.level, 8);
        }
    }
    // Esc cancels without editing.
    app.handle_keys(&[Key::E], false, true);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn grid_rhythm_transform_shortcuts_duplicate_and_undo() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(click_spot(&mut app, Action::GridStep(1, 2)));
    app.grid_sel = Some(GridSelection {
        anchor_col: 0,
        anchor_row: 0,
        col: 1,
        row: 3,
    });
    let hits = |app: &App, page: usize| -> Vec<(usize, usize)> {
        let eng = app.lock();
        let mut out = Vec::new();
        for col in 0..2 {
            for step in 0..4 {
                if loomtrak::grid::read_step(&eng.module, 0, 0, col, page, step) {
                    out.push((col, step));
                }
            }
        }
        out
    };
    assert_eq!(hits(&app, 0), vec![(0, 0), (1, 2)]);

    // Ctrl+Down rotates later (down) by one step; Ctrl+Up reverses it.
    app.handle_keys(&[Key::Down], false, true);
    assert_eq!(hits(&app, 0), vec![(0, 1), (1, 3)]);
    app.handle_keys(&[Key::Up], false, true);
    assert_eq!(hits(&app, 0), vec![(0, 0), (1, 2)]);

    // F flips the block vertically (time mirror).
    app.handle_keys(&[Key::F], false, false);
    assert_eq!(hits(&app, 0), vec![(0, 3), (1, 1)]);
    // O inverts the 2x4 block: the 6 off steps become on, 2 on become off.
    app.handle_keys(&[Key::O], false, false);
    assert_eq!(
        hits(&app, 0),
        vec![(0, 0), (0, 1), (0, 2), (1, 0), (1, 2), (1, 3)]
    );
    // Ctrl+Right mirrors columns inside the block.
    app.handle_keys(&[Key::Right], false, true);
    assert_eq!(
        hits(&app, 0),
        vec![(0, 0), (0, 2), (0, 3), (1, 0), (1, 1), (1, 2)]
    );
    // Ctrl+D duplicates the block to page 2, switches page, selects the copy.
    app.handle_keys(&[Key::D], false, true);
    assert_eq!(app.grid_page, 1);
    assert_eq!(app.grid_sel.unwrap().bounds(), (0, 1, 0, 3));
    assert_eq!(hits(&app, 1), hits(&app, 0));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Duplicated GRID block to page 2"));
    // Undo removes the duplicated page block in one step.
    app.do_undo();
    assert!(hits(&app, 1).is_empty());
    assert!(!hits(&app, 0).is_empty());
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

#[test]
fn audio_device_picker_opens_from_the_monitor_and_reports_a_muted_switch() {
    let mut app = make_app(build_demo_song());
    app.open_audio_monitor();
    assert!(
        click_spot(&mut app, Action::OpenAudioDevices),
        "DEVICE [D] button"
    );
    let Dialog::AudioDevices(state) = app.dialog.as_ref().expect("device picker") else {
        panic!("wrong dialog");
    };
    // Muted runs (tests, screenshots, --mute-audio) follow the system default.
    assert_eq!(state.selected, 0);
    assert!(state.devices.is_empty());
    assert_eq!(state.message, "audio output is muted");
    assert_eq!(app.audio_label, "muted");
    assert!(!app.audio_ok);
    assert_eq!(
        HelpTarget::for_dialog(app.dialog.as_ref().unwrap()),
        HelpTarget::AudioDevices
    );

    // Choosing cannot work while muted: the reason is shown, nothing changes.
    app.handle_keys(&[Key::Enter], false, false);
    let Dialog::AudioDevices(state) = app.dialog.as_ref().expect("still open") else {
        panic!("picker must stay open after a failed switch");
    };
    assert!(
        state
            .message
            .starts_with("Could not open the system default: audio output is muted"),
        "{}",
        state.message
    );
    assert_eq!(state.selected, 0);

    // Rows past the list are ignored instead of wrapping around.
    app.audio_devices_use(3);
    assert!(matches!(app.dialog, Some(Dialog::AudioDevices(_))));

    // Escape returns to the Audio Monitor, D comes back to the picker.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(matches!(app.dialog, Some(Dialog::AudioMonitor)));
    app.handle_keys(&[Key::D], false, false);
    assert!(matches!(app.dialog, Some(Dialog::AudioDevices(_))));

    // With devices present the highlight walks the list and End lands on the
    // last row (rows = system default + devices).
    if let Some(Dialog::AudioDevices(state)) = app.dialog.as_mut() {
        state.devices = vec![
            loomtrak::audio::OutputDevice {
                name: "Interface A".into(),
                is_default: false,
            },
            loomtrak::audio::OutputDevice {
                name: "Interface B".into(),
                is_default: false,
            },
        ];
    }
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(
        app.dialog.as_ref().map(|d| match d {
            Dialog::AudioDevices(state) => state.selected,
            _ => usize::MAX,
        }),
        Some(1)
    );
    app.handle_keys(&[Key::End], false, false);
    let Dialog::AudioDevices(state) = app.dialog.as_ref().unwrap() else {
        panic!("picker");
    };
    assert_eq!(state.selected, 2);
    // Clicking that row asks for exactly that device (and reports the mute).
    app.handle_keys(&[Key::Enter], false, false);
    let Dialog::AudioDevices(state) = app.dialog.as_ref().unwrap() else {
        panic!("picker");
    };
    assert!(
        state.message.starts_with("Could not open Interface B"),
        "{}",
        state.message
    );

    // RESCAN and CLOSE hotspots exist; CLOSE goes back to the monitor.
    assert!(click_spot(&mut app, Action::AudioDeviceRescan));
    assert!(matches!(app.dialog, Some(Dialog::AudioDevices(_))));
    assert!(click_spot(&mut app, Action::AudioDevicesClose));
    assert!(matches!(app.dialog, Some(Dialog::AudioMonitor)));
    assert_eq!(
        HelpTarget::for_dialog(app.dialog.as_ref().unwrap()),
        HelpTarget::AudioMonitor
    );
}

#[test]
fn midi_live_record_uses_the_arrival_time_and_the_record_offset() {
    // 125 BPM at speed 6: one row is 120 ms, one tick 1000 frames at 50 kHz.
    let mut m = Module::new(2);
    m.channels = 2;
    m.speed = 6;
    m.bpm = 125;
    let engine = Arc::new(Mutex::new(Engine::new(m, 50000)));
    let mut app = App::new(engine, false, "test".into(), None);
    app.settings_path = Some(temp_dir("recoffset").join("settings"));
    app.screen = Screen::Pattern;
    app.cursor_channel = 0;
    app.cursor_pos = 0;
    app.execute_action(Action::ToggleRecord);
    app.execute_action(Action::PlayPattern);
    // Let the playhead reach row 12 (exactly on a row boundary; a tick
    // ends one frame after its last full frame).
    let render_rows = |app: &App, rows: usize| {
        let mut buf = vec![0.0f32; 2 * 6000];
        for _ in 0..rows {
            app.lock().render(&mut buf);
        }
        let mut one = vec![0.0f32; 2];
        app.lock().render(&mut one);
    };
    render_rows(&app, 12);
    assert_eq!(
        {
            let eng = app.lock();
            (eng.pattern_index, eng.row)
        },
        (0, 12)
    );
    let note = |event| MidiInputEvent {
        event,
        port: MidiPortKind::Generic,
    };
    let ago = |ms: u64| Some(Instant::now() - Duration::from_millis(ms));

    // A note that reached the UI 250 ms after it was pressed (a stalled
    // frame) is written two rows back, where it was played.
    app.handle_midi_input_event_at(
        note(MidiEvent::NoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        }),
        ago(250),
    );
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(9, 0, 2).note, 49, "0.25 s before row 12 is row 9");
        assert_eq!(pat.get(10, 0, 2).note, 0);
        assert_eq!(pat.get(12, 0, 2).note, 0);
    }
    // Without audio (tests, screenshots) no output latency is added.
    assert_eq!(app.midi_record_lead(), 0.0);
    assert_eq!(app.midi_record_offset_label(), "0 ms  (+0 ms auto)");

    // The record offset moves notes by whole rows and is remembered.
    app.execute_action(Action::AudioRecordOffset(240));
    assert_eq!(app.midi_record_offset_ms, 240);
    assert_eq!(app.midi_record_offset_label(), "+240 ms  (+0 ms auto)");
    app.handle_midi_input_event_at(
        note(MidiEvent::NoteOn {
            channel: 0,
            note: 62,
            velocity: 100,
        }),
        None,
    );
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(10, 0, 2).note, 51, "240 ms earlier = row 10");
    }
    let saved = loomtrak::ui::settings::Settings::load(app.settings_path.as_ref().unwrap());
    assert_eq!(
        saved.as_ref().and_then(|s| s.midi_latency_ms),
        Some(240),
        "offset is written to the settings file"
    );

    // Releasing two rows later writes the note-off two rows after its note.
    render_rows(&app, 2);
    app.handle_midi_input_event_at(
        note(MidiEvent::NoteOff {
            channel: 0,
            note: 62,
        }),
        None,
    );
    {
        let eng = app.lock();
        let pat = &eng.module.patterns[0];
        assert_eq!(pat.get(12, 0, 2).note, NOTE_OFF);
    }

    // Clamped, and reset clears the saved value.
    app.execute_action(Action::AudioRecordOffset(5000));
    assert_eq!(app.midi_record_offset_ms, App::MIDI_RECORD_OFFSET_LIMIT);
    app.execute_action(Action::AudioRecordOffsetReset);
    assert_eq!(app.midi_record_offset_ms, 0);
    let saved = loomtrak::ui::settings::Settings::load(app.settings_path.as_ref().unwrap());
    assert_eq!(saved.and_then(|s| s.midi_latency_ms), Some(0));
    app.execute_action(Action::Stop);
}

#[test]
fn dropped_song_files_open_like_file_open() {
    let dir = temp_dir("dropsong");
    loomtrak::save_module(&dir.join("a_song.xm"), &build_demo_song()).unwrap();
    let mut other = Module::new(8);
    other.name = "b_song".into();
    loomtrak::save_module(&dir.join("b_song.mod"), &other).unwrap();
    let wav_path = dir.join("tone.wav");
    let tone: Vec<f32> = (0..2205).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
    loomtrak::wav::write_wav_mono(&wav_path, 22050, &tone).unwrap();

    let mut app = make_app(Module::new(8));
    // One dropped song opens it, like File > Open.
    app.handle_dropped_files(vec![dir.join("a_song.xm")]);
    let (name, modified, path) = {
        let eng = app.lock();
        (
            eng.module.name.clone(),
            eng.module.modified,
            eng.module.path.clone(),
        )
    };
    assert_eq!(name, build_demo_song().name);
    assert!(!modified);
    assert_eq!(path, Some(dir.join("a_song.xm")));
    assert_eq!(app.last_dir, dir);
    assert!(app.dialog.is_none(), "{:?}", app.dialog.is_some());

    // Unsaved changes prompt first, exactly like File > Open.
    app.lock().module.modified = true;
    app.handle_dropped_files(vec![dir.join("b_song.mod")]);
    assert!(
        matches!(app.dialog, Some(Dialog::Confirm { .. })),
        "unsaved changes must prompt before a dropped song replaces them"
    );
    assert!(app.pending_drop_audio.is_none());
    app.dialog = None;
    app.lock().module.modified = false;

    // Audio dropped together with a song goes into the new song.
    assert!(!other
        .instruments
        .iter()
        .any(|ins| ins.samples.iter().any(|s| s.data.frames() == 2205)));
    app.handle_dropped_files(vec![dir.join("b_song.mod"), wav_path.clone()]);
    assert!(app.dialog.is_none(), "{:?}", app.dialog.is_some());
    let has_tone = |app: &App| {
        app.lock()
            .module
            .instruments
            .iter()
            .any(|ins| ins.samples.iter().any(|s| s.data.frames() == 2205))
    };
    assert_eq!(
        app.lock().module.name,
        "b_song",
        "the dropped song is loaded"
    );
    assert!(
        has_tone(&app),
        "the dropped audio is imported into the new song"
    );
    assert!(app.pending_drop_audio.is_none());

    // Only audio: unchanged behaviour (one file = one new instrument, no prompt).
    let before = app.lock().module.instruments.len();
    app.handle_dropped_files(vec![wav_path]);
    assert!(app.dialog.is_none());
    let after = app.lock().module.instruments.len();
    assert!(after == before + 1 || after == 128, "{before} -> {after}");
    assert!(has_tone(&app));

    // Several songs at once: the first opens, the others are reported.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn interactive_async_io_loads_songs_and_imports_audio_off_the_ui_thread() {
    let dir = temp_dir("asyncio");
    let mut song = build_demo_song();
    song.name = "async song".into();
    loomtrak::save_module(&dir.join("song.xm"), &song).unwrap();
    let wav_path = dir.join("tone.wav");
    let tone: Vec<f32> = (0..2205).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
    loomtrak::wav::write_wav_mono(&wav_path, 22050, &tone).unwrap();

    let poll_until = |app: &mut App, what: &str| {
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.background_io_pending() {
            app.poll_background_io();
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    };

    let mut app = make_app(Module::new(8));
    app.async_io = true;
    // Opening a song returns immediately and applies the module when ready.
    app.handle_dropped_files(vec![dir.join("song.xm")]);
    assert!(
        app.background_io_pending(),
        "the load must run on a worker thread"
    );
    poll_until(&mut app, "module load");
    assert_eq!(app.lock().module.name, "async song");
    assert!(app.lock().module.path.is_some());

    // A dropped audio file is decoded in the background too.
    let before = app.lock().module.instruments.len();
    app.handle_dropped_files(vec![wav_path.clone()]);
    assert!(
        app.background_io_pending(),
        "the audio decode must run on a worker thread"
    );
    poll_until(&mut app, "audio import");
    let after = app.lock().module.instruments.len();
    assert!(after > before || after == 128, "{before} -> {after}");
    assert!(app
        .lock()
        .module
        .instruments
        .iter()
        .any(|ins| ins.samples.iter().any(|s| s.data.frames() == 2205)));

    // Failing loads report the error after the worker finishes.
    app.lock().module.modified = false;
    app.dialog = None;
    std::fs::write(dir.join("broken.xm"), b"not a mod").unwrap();
    app.handle_dropped_files(vec![dir.join("broken.xm")]);
    assert!(app.background_io_pending());
    poll_until(&mut app, "failed load");
    assert!(matches!(
        app.dialog,
        Some(Dialog::Message { error: true, .. })
    ));
}

#[test]
fn file_browser_typed_path_and_bookmarks() {
    let dir = temp_dir("filepath");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let song = sub.join("target.xm");
    let mut demo = build_demo_song();
    demo.name = "path song".into();
    loomtrak::save_module(&song, &demo).unwrap();
    let mut app = make_app(Module::new(8));
    app.last_dir = dir.clone();
    app.settings_path = Some(dir.join("settings"));
    app.open_file_browser(FileMode::OpenModule);

    // The DIR line is clickable and Ctrl+L starts editing the typed path.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    app.hotspots = spots;
    assert!(app
        .hotspots
        .iter()
        .any(|h| h.action == Action::FileFocusLocation));
    assert!(click_spot(&mut app, Action::FileFocusLocation));
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert!(st.location_focus);
            assert!(!st.filename_focus);
            assert_eq!(st.location, dir.display().to_string());
        }
        other => panic!("expected file dialog, got {other:?}"),
    }
    // Editing keys work on the path field; Escape cancels without closing.
    app.handle_keys(&[Key::Left, Key::Backspace], false, false);
    app.handle_keys(&[Key::Escape], false, false);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert!(!st.location_focus);
            assert_eq!(
                st.location,
                dir.display().to_string(),
                "cancel restores the folder"
            );
            assert_eq!(st.dir, dir);
        }
        other => panic!("dialog must stay open, got {other:?}"),
    }

    // A relative folder path navigates; a file path selects and opens it.
    app.handle_keys(&[Key::L], false, true);
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.location_set("sub".into());
    }
    app.handle_keys(&[Key::Enter], false, false);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.dir, sub);
            assert!(!st.location_focus);
            assert!(st.entries.iter().any(|e| e.name == "target.xm"));
        }
        other => panic!("expected file dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::L], false, true);
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.location_set(song.display().to_string());
    }
    app.handle_keys(&[Key::Enter], false, false);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            let idx = st.selected;
            assert_eq!(st.entries[idx].name, "target.xm");
            assert!(!st.location_focus);
        }
        other => panic!("expected file dialog, got {other:?}"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.name, "path song");

    // A missing path reports an error and stays in the editor.
    app.open_file_browser(FileMode::OpenModule);
    app.handle_keys(&[Key::L], false, true);
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.location_set(dir.join("missing").display().to_string());
    }
    app.handle_keys(&[Key::Enter], false, false);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert!(st.location_focus);
            assert!(st.error.as_deref().unwrap_or("").contains("Not found"));
        }
        other => panic!("expected file dialog, got {other:?}"),
    }
    app.execute_action(Action::FileCancel);

    // Save dialog: a typed new file name in an existing folder fills the name.
    app.open_file_browser(FileMode::SaveModule);
    app.handle_keys(&[Key::L], false, true);
    let target = dir.join("typed_save.xm");
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.location_set(target.display().to_string());
    }
    app.handle_keys(&[Key::Enter], false, false);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.dir, dir);
            assert_eq!(st.filename, "typed_save.xm");
            assert!(!st.location_focus);
            assert!(st.filename_focus);
        }
        other => panic!("expected file dialog, got {other:?}"),
    }
    app.execute_action(Action::FileCancel);

    // Bookmarks: B toggles the current folder and persists it.
    app.last_dir = sub.clone();
    app.open_file_browser(FileMode::OpenModule);
    app.handle_keys(&[Key::B], false, false);
    assert_eq!(app.bookmarks, vec![sub.clone()]);
    let saved =
        loomtrak::ui::settings::Settings::load(app.settings_path.as_ref().unwrap()).unwrap();
    assert_eq!(saved.bookmarks, vec![sub.clone()]);
    // Navigating away and clicking the bookmark returns; the x removes it.
    app.file_enter_dir(dir.clone());
    assert!(click_spot(&mut app, Action::FileBookmarkGo(0)));
    match &app.dialog {
        Some(Dialog::File(st)) => assert_eq!(st.dir, sub),
        other => panic!("expected file dialog, got {other:?}"),
    }
    assert!(click_spot(&mut app, Action::FileBookmarkRemove(0)));
    assert!(app.bookmarks.is_empty());
    let saved = loomtrak::ui::settings::Settings::load(app.settings_path.as_ref().unwrap());
    assert!(saved.map(|s| s.bookmarks.is_empty()).unwrap_or(true));
    // Toggling again removes an existing bookmark.
    app.handle_keys(&[Key::B], false, false);
    app.handle_keys(&[Key::B], false, false);
    assert!(app.bookmarks.is_empty());
    app.execute_action(Action::FileCancel);
}

#[test]
fn file_browser_parent_navigation_from_relative_dir() {
    let mut app = make_app(Module::new(8));
    // Launching with a relative song path (or an old relative last_dir) must
    // not make ".." resolve to an empty path and blank the list.
    app.last_dir = std::path::PathBuf::from(".");
    app.open_file_browser(FileMode::OpenModule);
    let (dir, up_idx) = match &app.dialog {
        Some(Dialog::File(st)) => {
            assert!(
                st.dir.is_absolute(),
                "file browser must resolve relative dirs, got {:?}",
                st.dir
            );
            let idx = st
                .entries
                .iter()
                .position(|e| e.name == "..")
                .expect("parent entry");
            assert!(st.entries[idx].path.is_absolute());
            (st.dir.clone(), idx)
        }
        other => panic!("expected file dialog, got {other:?}"),
    };
    let parent = dir.parent().expect("cwd parent").to_path_buf();
    app.file_click_entry(up_idx);
    match &app.dialog {
        Some(Dialog::File(st)) => {
            assert_eq!(st.dir, parent);
            assert!(st.entries.iter().any(|e| e.name == ".."));
            assert!(!st.entries.is_empty());
        }
        other => panic!("expected file dialog, got {other:?}"),
    }
    // The Up button uses the same absolute parent resolution.
    if let Some(grandparent) = parent.parent() {
        app.execute_action(Action::FileUp);
        match &app.dialog {
            Some(Dialog::File(st)) => {
                assert_eq!(st.dir, grandparent);
                assert!(!st.entries.is_empty());
            }
            other => panic!("expected file dialog, got {other:?}"),
        }
    }
    app.execute_action(Action::FileCancel);
}

#[test]
fn audio_monitor_offers_buffer_size_buttons_and_b_cycles() {
    let mut app = make_app(build_demo_song());
    app.settings_path = Some(temp_dir("audiobuf").join("settings"));
    app.open_audio_monitor();
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for frames in [0u32, 512, 1024, 2048, 4096] {
        assert!(
            spots
                .iter()
                .any(|h| h.action == Action::AudioSetBuffer(frames)),
            "missing buffer button for {frames}"
        );
    }
    app.hotspots = spots;
    // Muted runs (tests/--mute-audio) report why the change cannot apply.
    app.handle_keys(&[Key::B], false, false);
    assert!(
        app.status_message()
            .is_some_and(|s| s.contains("Audio buffer: audio output is muted")),
        "status: {:?}",
        app.status_message()
    );
    assert_eq!(app.audio.buffer_preference(), None);
    // Note the key cycling order used when audio is live.
    let options = loomtrak::audio::BUFFER_OPTIONS;
    assert_eq!(
        options,
        [None, Some(512), Some(1024), Some(2048), Some(4096)]
    );
    // The chosen buffer is stored in the settings file by audio_set_buffer;
    // with no live stream only a successful change writes it.
    let saved = loomtrak::ui::settings::Settings::load(app.settings_path.as_ref().unwrap());
    assert!(saved.and_then(|s| s.audio_buffer).is_none());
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
fn arranger_slot_double_click_plays_and_vertical_scrollbar_scrolls() {
    let mut m = build_demo_song();
    // Extend past ARR_VISIBLE (17) so vertical scrolling engages.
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
fn jam_tiers_quantize_chain_capture_stems_and_pads() {
    use loomtrak::engine::JamQuantize;

    let mut app = make_app(build_demo_song());
    app.screen = Screen::Jam;

    // 1. Top toolbar hotspots + clickable 2x4 scale pads are rendered.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for act in [
        Action::JamViewToggle,
        Action::JamQuantizeCycle,
        Action::JamAutoChainToggle,
        Action::JamCaptureToggle,
    ] {
        assert!(spots.iter().any(|h| h.action == act), "missing {:?}", act);
    }
    let pad_count = spots
        .iter()
        .filter(|h| matches!(h.action, Action::JamPadNote(_)))
        .count();
    assert_eq!(pad_count, 12);

    // Clicking a pad plays a scale-locked note preview.
    let pad_action = spots
        .iter()
        .find_map(|h| match h.action {
            Action::JamPadNote(n) => Some(Action::JamPadNote(n)),
            _ => None,
        })
        .unwrap();
    app.execute_action(pad_action);
    assert!(app.jam_last_note.is_some());

    // 2. Launch Quantize cycle + rows_until_switch math.
    assert_eq!(app.jam_quantize, JamQuantize::Pattern);
    assert_eq!(JamQuantize::Bar16.rows_until_switch(5, 64), 11);
    assert_eq!(JamQuantize::Bar32.rows_until_switch(10, 64), 22);
    assert_eq!(JamQuantize::Immediate.rows_until_switch(10, 64), 1);
    app.handle_keys(&[Key::Q], true, false);
    assert_eq!(app.jam_quantize, JamQuantize::Bar16);
    assert_eq!(app.lock().jam_quantize, JamQuantize::Bar16);

    // 3. Auto-chain toggle (LOOP -> SEQ) via Shift+C.
    assert!(!app.jam_auto_chain);
    app.handle_keys(&[Key::C], true, false);
    assert!(app.jam_auto_chain);
    assert!(app.lock().jam_auto_chain);

    // 4. Capture Performance: arm CAP, launch clips via 1-0 hotkeys, commit to orders, undo.
    let orig_orders = app.lock().module.orders.clone();
    app.handle_keys(&[Key::R], true, false);
    assert!(app.jam_capture);
    app.handle_keys(&[Key::Key3], true, true); // immediate clip 02
    app.handle_keys(&[Key::Key1], true, true); // immediate clip 00
    app.handle_keys(&[Key::Key2], true, true); // immediate clip 01
    assert_eq!(app.jam_captured, vec![2, 0, 1]);
    app.handle_keys(&[Key::A], true, false); // commit captured sequence
    assert!(!app.jam_capture);
    assert!(app.jam_captured.is_empty());
    assert_eq!(
        app.lock().module.orders,
        vec![orig_orders[2], orig_orders[0], orig_orders[1]]
    );
    app.do_undo();
    assert_eq!(app.lock().module.orders, orig_orders);

    // 5. STEMS mode: Tab switches to scene x channel mute matrix; clicking cell on playing
    //    scene toggles mute live, and ALL ON clears mutes.
    app.handle_keys(&[Key::Tab], false, false);
    assert!(app.jam_stems_mode);
    app.jam_clip(0, true);
    let (_, stem_spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(stem_spots.iter().any(|h| h.action == Action::JamUnmuteAll));
    assert!(stem_spots
        .iter()
        .any(|h| h.action == Action::JamStemLaunch(0, 0)));
    app.execute_action(Action::JamStemLaunch(0, 0));
    assert!(app.lock().mute[0]);
    app.execute_action(Action::JamUnmuteAll);
    assert!(!app.lock().mute[0]);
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

#[test]
fn midi_export_dialog_scopes_and_file_flow() {
    let dir = temp_dir("midi_export_ui");
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Orders;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::OpenMidiExport));
    assert!(spots.iter().any(|h| h.action == Action::OpenMixAnalysis));
    assert!(click_spot(&mut app, Action::OpenMidiExport));
    match &app.dialog {
        Some(Dialog::MidiExport(st)) => {
            assert_eq!(st.scope, MidiExportScopeUi::Song);
            assert!(!st.current_channel_only);
        }
        other => panic!("expected MIDI export dialog, got {other:?}"),
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for act in [
        Action::MidiExportScope(0),
        Action::MidiExportScope(1),
        Action::MidiExportScope(2),
        Action::MidiExportToggleChannel,
        Action::MidiExportConfirm,
        Action::MidiExportCancel,
        Action::OpenContextHelp,
    ] {
        assert!(spots.iter().any(|h| h.action == act), "missing {act:?}");
    }
    // F1 opens the dedicated MIDI export topic and preserves the dialog.
    app.handle_keys(&[Key::F1], false, false);
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::MidiExport)
    );
    app.handle_keys(&[Key::Escape], false, false);
    assert!(matches!(app.dialog, Some(Dialog::MidiExport(_))));

    // Key shortcuts select scopes and toggle the channel filter.
    app.handle_keys(&[Key::P], false, false);
    match &app.dialog {
        Some(Dialog::MidiExport(st)) => assert_eq!(st.scope, MidiExportScopeUi::Pattern),
        _ => panic!("MIDI dialog expected"),
    }
    app.handle_keys(&[Key::C], false, false);
    match &app.dialog {
        Some(Dialog::MidiExport(st)) => assert!(st.current_channel_only),
        _ => panic!("MIDI dialog expected"),
    }
    app.handle_keys(&[Key::L], false, false);
    // Selection without a block selection is rejected inside the dialog.
    app.handle_keys(&[Key::Enter], false, false);
    match &app.dialog {
        Some(Dialog::MidiExport(st)) => {
            assert_eq!(st.scope, MidiExportScopeUi::Selection);
            assert!(
                st.message.contains("No Pattern block selection"),
                "{}",
                st.message
            );
        }
        _ => panic!("MIDI dialog should stay open without a selection"),
    }

    // Select a block and export it. The destination opens in ExportMidi mode
    // with a _SEL.mid default name.
    app.current_pattern_index(&app.lock().module);
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 16,
        anchor_ch: 0,
        row: 23,
        ch: 1,
    });
    app.handle_keys(&[Key::Enter], false, false);
    let (mode, mut filename) = match &app.dialog {
        Some(Dialog::File(st)) => (st.mode, st.filename.clone()),
        other => panic!("expected file dialog after MIDI confirm, got {other:?}"),
    };
    assert_eq!(mode, FileMode::ExportMidi);
    assert!(filename.ends_with("_SEL.mid"), "{filename}");
    filename = "selection_block.mid".into();
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.dir = dir.clone();
        st.filename = filename;
        st.filename_cursor = st.filename.chars().count();
    }
    assert!(click_spot(&mut app, Action::FileConfirm));
    let sel_path = dir.join("selection_block.mid");
    let sel_bytes = std::fs::read(&sel_path).expect("selection MIDI file");
    assert_eq!(&sel_bytes[0..4], b"MThd");
    let expected = {
        let m = app.lock().module.clone();
        let pat = app.current_pattern_index(&m);
        loomtrak::midi_export::export_midi(
            &m,
            &loomtrak::midi_export::MidiExportOptions {
                channels: None,
                bpm: None,
                scope: loomtrak::midi_export::MidiExportScope::Selection {
                    pattern: pat,
                    row_start: 16,
                    row_end: 24,
                    channels: vec![0, 1],
                },
            },
        )
        .unwrap()
        .bytes
    };
    assert_eq!(sel_bytes, expected);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Exported MIDI (selection"));

    // Pattern scope + current channel only compares byte-for-byte with the
    // shared exporter and defaults to _Pxx.mid.
    app.execute_action(Action::OpenMidiExport);
    app.midi_export_set_scope(1);
    if let Some(Dialog::MidiExport(st)) = app.dialog.as_mut() {
        st.current_channel_only = true;
    }
    app.handle_keys(&[Key::Enter], false, false);
    let (mode, filename) = match &app.dialog {
        Some(Dialog::File(st)) => (st.mode, st.filename.clone()),
        other => panic!("expected file dialog, got {other:?}"),
    };
    assert_eq!(mode, FileMode::ExportMidi);
    assert!(filename.ends_with("_P00.mid"), "{filename}");
    let pat_path = dir.join("pattern_ch0.mid");
    if let Some(Dialog::File(st)) = app.dialog.as_mut() {
        st.dir = dir.clone();
        st.filename = "pattern_ch0.mid".into();
        st.filename_cursor = st.filename.chars().count();
    }
    app.perform_save(pat_path.clone(), FileMode::ExportMidi);
    let pat_bytes = std::fs::read(&pat_path).unwrap();
    let expected_pat = {
        let m = app.lock().module.clone();
        let pat = app.current_pattern_index(&m);
        loomtrak::midi_export::export_midi(
            &m,
            &loomtrak::midi_export::MidiExportOptions {
                channels: Some(vec![app.cursor_channel.min(m.channels - 1)]),
                bpm: None,
                scope: loomtrak::midi_export::MidiExportScope::Pattern { pattern: pat },
            },
        )
        .unwrap()
        .bytes
    };
    assert_eq!(pat_bytes, expected_pat);

    // Song export uses the default options and the full order list.
    let song_path = dir.join("song.mid");
    app.midi_export = MidiExportState::default();
    app.perform_save(song_path.clone(), FileMode::ExportMidi);
    let song_bytes = std::fs::read(&song_path).unwrap();
    let expected_song = {
        let m = app.lock().module.clone();
        loomtrak::midi_export::export_midi(&m, &loomtrak::midi_export::MidiExportOptions::default())
            .unwrap()
            .bytes
    };
    assert_eq!(song_bytes, expected_song);

    // Cancel closes the options dialog without opening the browser.
    app.execute_action(Action::OpenMidiExport);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // File dialog maps to its help topic too.
    app.open_file_browser(FileMode::ExportMidi);
    app.handle_keys(&[Key::F1], false, false);
    assert_eq!(
        app.context_help.as_ref().map(|h| h.target),
        Some(HelpTarget::FileExportMidi)
    );
    let _ = std::fs::remove_dir_all(&dir);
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

fn send_cc(app: &mut App, channel: u8, controller: u8, value: u8, port: MidiPortKind) {
    app.handle_midi_input_event(MidiInputEvent {
        event: MidiEvent::ControlChange {
            channel,
            controller,
            value,
        },
        port,
    });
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
