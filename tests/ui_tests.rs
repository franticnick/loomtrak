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

fn drag_scrollbar_down_up(app: &mut App, x: i32, y_start: i32, y_end: i32) {
    app.handle_mouse(x, y_start, true, false, None);
    app.handle_mouse(x, y_end, true, false, None);
    app.handle_mouse(x, y_end, false, false, None);
}

fn ft4_load_mod(path: &std::path::Path) -> Module {
    loomtrak::modfile::load_mod(path).unwrap()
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

fn write_test_xm(path: &std::path::Path, name: &str) {
    let mut m = build_demo_song();
    m.name = name.to_string();
    loomtrak::save_module(path, &m).unwrap();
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

#[path = "ui_tests/ai.rs"]
mod ai;
#[path = "ui_tests/arranger_groups.rs"]
mod arranger_groups;
#[path = "ui_tests/audio_io.rs"]
mod audio_io;
#[path = "ui_tests/files.rs"]
mod files;
#[path = "ui_tests/grid.rs"]
mod grid;
#[path = "ui_tests/instrument.rs"]
mod instrument;
#[path = "ui_tests/midi.rs"]
mod midi;
#[path = "ui_tests/mixer_routing.rs"]
mod mixer_routing;
#[path = "ui_tests/pattern.rs"]
mod pattern;
#[path = "ui_tests/playback.rs"]
mod playback;
#[path = "ui_tests/sample.rs"]
mod sample;
#[path = "ui_tests/sound_lab.rs"]
mod sound_lab;
#[path = "ui_tests/ui_shell.rs"]
mod ui_shell;
#[path = "ui_tests/undo.rs"]
mod undo;
