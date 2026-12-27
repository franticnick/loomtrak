//! Retro rotary-knob **Master FX Rack** modal (Drive/Crush + Ping-Pong Delay +
//! Stereo Reverb).

use super::*;
use crate::master_fx::{master_fx_presets, DELAY_DIV_LABELS};
use crate::model::{MasterFx, MidiTarget, MASTER_FX_KNOB_NAMES};

pub const MFX_W: i32 = 740;
pub const MFX_H: i32 = 380;
pub const MFX_X: i32 = (SCREEN_W as i32 - MFX_W) / 2; // 110
pub const MFX_Y: i32 = (SCREEN_H as i32 - MFX_H) / 2; // 80

pub const MFX_KNOB_R: i32 = 22;

const MOD_W: i32 = 232;
const MOD_H: i32 = 248;
const MOD_Y: i32 = MFX_Y + 72;
const MOD_GAP: i32 = 10;
const MOD_X0: i32 = MFX_X + 12;

/// Parameter descriptor for each of the 12 rotary knobs in the Master FX Rack.
#[derive(Clone, Copy, Debug)]
pub struct MasterFxKnobDef {
    pub label: &'static str,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub cx: i32,
    pub cy: i32,
    pub color: u32,
}

const fn knob_pos(mod_idx: usize, col: usize, row: usize) -> (i32, i32) {
    let mx = MOD_X0 + mod_idx as i32 * (MOD_W + MOD_GAP);
    let cx = mx + 60 + col as i32 * 112;
    let cy = MOD_Y + 94 + row as i32 * 102;
    (cx, cy)
}

pub const MASTER_FX_KNOBS: [MasterFxKnobDef; 12] = [
    // Drive / Crush (0..4)
    MasterFxKnobDef {
        label: "DRIVE",
        min: 0,
        max: 100,
        step: 2,
        cx: knob_pos(0, 0, 0).0,
        cy: knob_pos(0, 0, 0).1,
        color: 0xFF8833,
    },
    MasterFxKnobDef {
        label: "BITS",
        min: 4,
        max: 16,
        step: 1,
        cx: knob_pos(0, 1, 0).0,
        cy: knob_pos(0, 1, 0).1,
        color: 0xFF8833,
    },
    MasterFxKnobDef {
        label: "CRUSH",
        min: 1,
        max: 16,
        step: 1,
        cx: knob_pos(0, 0, 1).0,
        cy: knob_pos(0, 0, 1).1,
        color: 0xFF8833,
    },
    MasterFxKnobDef {
        label: "TONE",
        min: 0,
        max: 100,
        step: 2,
        cx: knob_pos(0, 1, 1).0,
        cy: knob_pos(0, 1, 1).1,
        color: 0xFF8833,
    },
    // Ping-Pong Delay (4..8)
    MasterFxKnobDef {
        label: "TIME",
        min: 40,
        max: 1500,
        step: 10,
        cx: knob_pos(1, 0, 0).0,
        cy: knob_pos(1, 0, 0).1,
        color: LCYAN,
    },
    MasterFxKnobDef {
        label: "FEEDBK",
        min: 0,
        max: 92,
        step: 2,
        cx: knob_pos(1, 1, 0).0,
        cy: knob_pos(1, 1, 0).1,
        color: LCYAN,
    },
    MasterFxKnobDef {
        label: "TONE",
        min: 0,
        max: 100,
        step: 2,
        cx: knob_pos(1, 0, 1).0,
        cy: knob_pos(1, 0, 1).1,
        color: LCYAN,
    },
    MasterFxKnobDef {
        label: "MIX",
        min: 0,
        max: 100,
        step: 2,
        cx: knob_pos(1, 1, 1).0,
        cy: knob_pos(1, 1, 1).1,
        color: LCYAN,
    },
    // Stereo Reverb (8..12)
    MasterFxKnobDef {
        label: "SIZE",
        min: 0,
        max: 100,
        step: 2,
        cx: knob_pos(2, 0, 0).0,
        cy: knob_pos(2, 0, 0).1,
        color: LMAGENTA,
    },
    MasterFxKnobDef {
        label: "DAMP",
        min: 0,
        max: 100,
        step: 2,
        cx: knob_pos(2, 1, 0).0,
        cy: knob_pos(2, 1, 0).1,
        color: LMAGENTA,
    },
    MasterFxKnobDef {
        label: "PREDLY",
        min: 0,
        max: 80,
        step: 2,
        cx: knob_pos(2, 0, 1).0,
        cy: knob_pos(2, 0, 1).1,
        color: LMAGENTA,
    },
    MasterFxKnobDef {
        label: "MIX",
        min: 0,
        max: 100,
        step: 2,
        cx: knob_pos(2, 1, 1).0,
        cy: knob_pos(2, 1, 1).1,
        color: LMAGENTA,
    },
];

pub fn master_fx_knob_at(mx: i32, my: i32) -> Option<usize> {
    let hit_r = MFX_KNOB_R + 10;
    for (idx, k) in MASTER_FX_KNOBS.iter().enumerate() {
        let dx = mx - k.cx;
        let dy = my - k.cy;
        if dx * dx + dy * dy <= hit_r * hit_r {
            return Some(idx);
        }
    }
    None
}

pub fn master_fx_knob_value(fx: &MasterFx, idx: usize) -> i32 {
    match idx {
        0 => fx.drive as i32,
        1 => fx.bits as i32,
        2 => fx.crush as i32,
        3 => fx.drive_tone as i32,
        4 => {
            if fx.delay_sync {
                fx.delay_div as i32
            } else {
                fx.delay_ms as i32
            }
        }
        5 => fx.delay_fb as i32,
        6 => fx.delay_tone as i32,
        7 => fx.delay_mix as i32,
        8 => fx.reverb_size as i32,
        9 => fx.reverb_damp as i32,
        10 => fx.reverb_predelay as i32,
        11 => fx.reverb_mix as i32,
        _ => 0,
    }
}

pub fn set_master_fx_knob_value(fx: &mut MasterFx, idx: usize, val: i32) {
    match idx {
        0 => fx.drive = val.clamp(0, 100) as u8,
        1 => fx.bits = val.clamp(4, 16) as u8,
        2 => fx.crush = val.clamp(1, 16) as u8,
        3 => fx.drive_tone = val.clamp(0, 100) as u8,
        4 => {
            if fx.delay_sync {
                fx.delay_div = val.clamp(0, 5) as u8;
            } else {
                fx.delay_ms = val.clamp(40, 1500) as u16;
            }
        }
        5 => fx.delay_fb = val.clamp(0, 92) as u8,
        6 => fx.delay_tone = val.clamp(0, 100) as u8,
        7 => fx.delay_mix = val.clamp(0, 100) as u8,
        8 => fx.reverb_size = val.clamp(0, 100) as u8,
        9 => fx.reverb_damp = val.clamp(0, 100) as u8,
        10 => fx.reverb_predelay = val.clamp(0, 80) as u8,
        11 => fx.reverb_mix = val.clamp(0, 100) as u8,
        _ => {}
    }
}

fn knob_readout(fx: &MasterFx, idx: usize) -> (f32, String) {
    let k = &MASTER_FX_KNOBS[idx];
    if idx == 4 && fx.delay_sync {
        let frac = fx.delay_div.min(5) as f32 / 5.0;
        return (
            frac,
            DELAY_DIV_LABELS[fx.delay_div.min(5) as usize].to_string(),
        );
    }
    let val = master_fx_knob_value(fx, idx);
    let frac = ((val - k.min) as f32 / (k.max - k.min).max(1) as f32).clamp(0.0, 1.0);
    let txt = match idx {
        1 => format!("{val} b"),
        2 => format!("{val}x"),
        4 => format!("{val}ms"),
        10 => format!("{val}ms"),
        _ => format!("{val}%"),
    };
    (frac, txt)
}

pub(super) fn draw_master_fx_modal(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    spots: &mut Vec<Hotspot>,
) {
    let fx = &eng.module.master_fx;
    f.fill(MFX_X + 4, MFX_Y + 4, MFX_W, MFX_H, 0x000004);
    f.fill(MFX_X, MFX_Y, MFX_W, MFX_H, 0x060914);
    f.rect(
        MFX_X,
        MFX_Y,
        MFX_W,
        MFX_H,
        if fx.enabled { 0xFF8833 } else { PANEL_LINE },
    );

    // Title bar.
    f.fill(MFX_X + 1, MFX_Y + 1, MFX_W - 2, 22, 0x0E1630);
    f.hline(MFX_X + 1, MFX_Y + 23, MFX_W - 2, PANEL_LINE_DIM);
    f.text(MFX_X + 12, MFX_Y + 8, "MASTER FX RACK", YELLOW);

    // Master ON/OFF toggle.
    let on_x = MFX_X + 152;
    f.button(
        on_x,
        MFX_Y + 5,
        82,
        14,
        if fx.enabled { "FX: ON" } else { "FX: OFF" },
        if fx.enabled { 0xFF8833 } else { LGRAY },
        if fx.enabled { 0x381600 } else { 0x000044 },
        fx.enabled,
    );
    spot(spots, on_x, MFX_Y + 5, 82, 14, Action::MasterFxToggle);

    let bpm_txt = format!("BPM {}", eng.module.bpm);
    f.text(on_x + 98, MFX_Y + 8, &bpm_txt, LCYAN);

    let close_w = 90;
    let q_x = MFX_X + MFX_W - 24;
    let close_x = q_x - 6 - close_w;
    f.button(
        close_x,
        MFX_Y + 5,
        close_w,
        14,
        "CLOSE [Esc]",
        LGRAY,
        0x000066,
        false,
    );
    spot(
        spots,
        close_x,
        MFX_Y + 5,
        close_w,
        14,
        Action::MasterFxClose,
    );
    f.button(q_x, MFX_Y + 5, 16, 14, "?", LGRAY, 0x000066, false);
    spot(spots, q_x, MFX_Y + 5, 16, 14, Action::OpenContextHelp);

    // Preset strip.
    let py = MFX_Y + 32;
    f.fill(MFX_X + 12, py, MFX_W - 24, 28, 0x080E1E);
    f.rect(MFX_X + 12, py, MFX_W - 24, 28, PANEL_LINE_DIM);
    f.text(MFX_X + 20, py + 10, "PRESETS", LBLUE);
    let presets = master_fx_presets();
    let mut px = MFX_X + 86;
    for (pi, (name, pfx)) in presets.iter().enumerate() {
        let bw = (name.chars().count() as i32 * 8 + 14).max(48);
        let active = fx == pfx;
        f.button(
            px,
            py + 6,
            bw,
            16,
            name,
            if active { YELLOW } else { LGRAY },
            if active { 0x261C06 } else { 0x000044 },
            active,
        );
        spot(spots, px, py + 6, bw, 16, Action::MasterFxPreset(pi));
        px += bw + 6;
    }

    // Three hardware FX modules side-by-side.
    let modules = [
        (0usize, "DRIVE / CRUSH", 0xFF8833u32, fx.drive_on, 0usize),
        (1usize, "PING-PONG DELAY", LCYAN, fx.delay_on, 1usize),
        (2usize, "STEREO REVERB", LMAGENTA, fx.reverb_on, 2usize),
    ];
    for (mi, title, accent, mod_on, toggle_idx) in modules {
        let mx = MOD_X0 + mi as i32 * (MOD_W + MOD_GAP);
        let border = if fx.enabled && mod_on {
            accent
        } else {
            PANEL_LINE_DIM
        };
        f.fill(mx, MOD_Y, MOD_W, MOD_H, 0x090D1B);
        f.rect(mx, MOD_Y, MOD_W, MOD_H, border);
        f.fill(
            mx + 1,
            MOD_Y + 1,
            MOD_W - 2,
            24,
            if fx.enabled && mod_on {
                mix_rgb(0x090D1B, accent, 0.22)
            } else {
                0x0C1224
            },
        );
        f.text(
            mx + 8,
            MOD_Y + 9,
            title,
            if mod_on { accent } else { DGRAY },
        );
        f.button(
            mx + MOD_W - 44,
            MOD_Y + 6,
            36,
            14,
            if mod_on { "ON" } else { "OFF" },
            if mod_on { accent } else { LGRAY },
            if mod_on {
                mix_rgb(0x000000, accent, 0.22)
            } else {
                0x000044
            },
            mod_on,
        );
        spot(
            spots,
            mx + MOD_W - 44,
            MOD_Y + 6,
            36,
            14,
            Action::MasterFxStageToggle(toggle_idx),
        );

        // SYNC toggle pill inside Delay module.
        if mi == 1 {
            f.button(
                mx + 10,
                MOD_Y + 32,
                56,
                14,
                if fx.delay_sync { "SYNC" } else { "FREE" },
                if fx.delay_sync { LCYAN } else { LGRAY },
                if fx.delay_sync { 0x062C38 } else { 0x000044 },
                fx.delay_sync,
            );
            spot(
                spots,
                mx + 10,
                MOD_Y + 32,
                56,
                14,
                Action::MasterFxDelaySyncToggle,
            );
            if fx.delay_sync {
                let txt = format!(
                    "~{} ms",
                    crate::master_fx::synced_delay_ms(fx.delay_div, eng.module.bpm).round() as i32
                );
                f.text(mx + 76, MOD_Y + 35, &txt, DGRAY);
            }
        }
    }

    // Draw all 12 rotary knobs using Sound Lab's crisp pixel-art renderer.
    let selected = app.master_fx_selected.min(11);
    for (idx, k) in MASTER_FX_KNOBS.iter().enumerate() {
        let stage_on = match idx / 4 {
            0 => fx.drive_on,
            1 => fx.delay_on,
            _ => fx.reverb_on,
        };
        let dragging = app
            .master_fx_knob_drag
            .as_ref()
            .is_some_and(|(di, _, _, _)| *di == idx);
        let active = dragging || idx == selected;
        let (frac, readout) = knob_readout(fx, idx);
        let col = if fx.enabled && stage_on {
            k.color
        } else {
            0x445068
        };
        draw_rotary_knob(
            f, k.cx, k.cy, MFX_KNOB_R, frac, k.label, &readout, col, active,
        );
        // Highlight the selected knob for MIDI learn / keyboard selection.
        if idx == selected {
            let ring = MFX_KNOB_R + 7;
            let cx = k.cx;
            let cy = k.cy;
            for (dx, dy) in [(-ring, -ring), (ring, -ring), (-ring, ring), (ring, ring)] {
                f.fill(cx + dx - 1, cy + dy - 1, 3, 3, YELLOW);
            }
        }
    }

    // Selected knob + MIDI learn status line (between modules and footer).
    let target = MidiTarget::MasterFx(selected as u8);
    let name = MASTER_FX_KNOB_NAMES[selected];
    let sel_line = if app.midi_learn == Some(target) {
        format!("{name}: move a MIDI controller to learn (Esc cancels)")
    } else if let Some(m) = eng.module.midi_map.iter().find(|m| m.target == target) {
        format!(
            "SEL {name}  MIDI: CH{} CC{}  [U] clear  [L] relearn",
            m.channel + 1,
            m.controller
        )
    } else {
        format!("SEL {name}  MIDI: unbound  [L] learn  [<- ->] select")
    };
    let sel_col = if app.midi_learn == Some(target) {
        YELLOW
    } else if eng.module.midi_map.iter().any(|m| m.target == target) {
        LGREEN
    } else {
        0x6688AA
    };
    f.text_center(MFX_X + MFX_W / 2, MOD_Y + MOD_H + 4, &sel_line, sel_col);

    // Footer hints.
    let fy = MFX_Y + MFX_H - 36;
    f.hline(MFX_X + 12, fy - 6, MFX_W - 24, PANEL_LINE_DIM);
    f.text_center(
        MFX_X + MFX_W / 2,
        fy + 2,
        "Drag/wheel knobs  B bypass  1-3 stages  S sync  [ ] preset  Space play  F1 help",
        LGRAY,
    );
    f.text_center(
        MFX_X + MFX_W / 2,
        fy + 16,
        "Left/Right select  L learn MIDI  U clear  Saved in .loomtrak (MFX1)  Ctrl+Shift+E",
        DGRAY,
    );
}
