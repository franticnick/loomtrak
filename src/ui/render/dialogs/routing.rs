//! Routing modal: channel sends/filter/ducking, shared send buses, song
//! automation envelopes and macro controls.

use super::*;
use crate::master_fx::DELAY_DIV_LABELS;
use crate::model::{DUCK_OFF, MAX_AUTOMATION_LANES, MAX_MACROS};

const ROUTE_W: i32 = ROUTING_W;
const ROUTE_H: i32 = ROUTING_H;

const CH_FIELD_LABELS: [&str; ROUTING_CH_FIELDS] = [
    "SEND A (DELAY)",
    "SEND B (REVERB)",
    "FILTER LPF",
    "DUCK SOURCE",
    "DUCK DEPTH",
    "DUCK RELEASE",
];

const DELAY_FIELD_LABELS: [&str; ROUTING_BUS_DELAY_FIELDS] = [
    "ENABLED",
    "TIME MODE",
    "DIVISION",
    "FREE TIME",
    "FEEDBACK",
    "TONE",
    "RETURN LEVEL",
];

const REVERB_FIELD_LABELS: [&str; ROUTING_BUS_REVERB_FIELDS] =
    ["ENABLED", "SIZE", "DAMP", "PRE-DELAY", "RETURN LEVEL"];

const LANE_FIELD_LABELS: [&str; ROUTING_LANE_FIELDS] =
    ["CHANNEL", "PARAMETER", "POINT", "ROW", "VALUE"];

fn clamp_state(st: &RoutingState, module: &Module) -> RoutingState {
    let mut s = st.clone();
    let channels = module.channels.clamp(1, MAX_CHANNELS);
    s.channel = s.channel.min(channels - 1);
    s.tab = s.tab.min(ROUTING_TABS.len() - 1);
    s.ch_field = s.ch_field.min(ROUTING_CH_FIELDS - 1);
    s.bus = s.bus.min(1);
    let max_bus = if s.bus == 0 {
        ROUTING_BUS_DELAY_FIELDS
    } else {
        ROUTING_BUS_REVERB_FIELDS
    };
    s.bus_field = s.bus_field.min(max_bus - 1);
    s.lane_field = s.lane_field.min(ROUTING_LANE_FIELDS - 1);
    if module.automation.is_empty() {
        s.lane = 0;
        s.point = 0;
    } else {
        s.lane = s.lane.min(module.automation.len() - 1);
        let points = module.automation[s.lane].points.len();
        s.point = if points == 0 {
            0
        } else {
            s.point.min(points - 1)
        };
    }
    s.macro_idx = s.macro_idx.min(MAX_MACROS - 1);
    s
}

fn draw_field_row(
    f: &mut Frame,
    spots: &mut Vec<Hotspot>,
    x: i32,
    y: i32,
    w: i32,
    label: &str,
    value: &str,
    active: bool,
    select_action: Option<Action>,
    dec_action: Action,
    inc_action: Action,
    dim: bool,
) {
    let bg = if active { 0x1B2440 } else { 0x0A1020 };
    f.fill(x, y, w, 24, bg);
    f.rect(x, y, w, 24, if active { YELLOW } else { PANEL_LINE_DIM });
    f.text(x + 8, y + 8, label, if active { YELLOW } else { LBLUE });
    if let Some(act) = select_action {
        spot(spots, x, y, 200, 24, act);
    }
    let bx = x + w - 176;
    f.button(
        bx,
        y + 4,
        20,
        16,
        "-",
        if dim { DGRAY } else { WHITE },
        0x000066,
        false,
    );
    spot(spots, bx, y + 4, 20, 16, dec_action);
    f.fill(bx + 24, y + 4, 104, 16, 0x000008);
    f.rect(
        bx + 24,
        y + 4,
        104,
        16,
        if active { YELLOW } else { PANEL_LINE_DIM },
    );
    let vx = bx + 28 + ((104 - value.chars().count() as i32 * 8) / 2).max(0);
    f.text(
        vx.max(bx + 28),
        y + 8,
        value,
        if dim {
            DGRAY
        } else if active {
            YELLOW
        } else {
            WHITE
        },
    );
    f.button(
        bx + 132,
        y + 4,
        20,
        16,
        "+",
        if dim { DGRAY } else { WHITE },
        0x000066,
        false,
    );
    spot(spots, bx + 132, y + 4, 20, 16, inc_action);
}

fn duck_source_label(module: &Module, ch: usize) -> String {
    let src = module.channel_duck[ch].source;
    let channels = module.channels.clamp(1, MAX_CHANNELS);
    if src == DUCK_OFF || src as usize >= channels {
        "OFF".to_string()
    } else {
        format!("CH{:02}", src + 1)
    }
}

/// Current knob position for a CHANNELS routing field: 0..=100 for sends,
/// filter and duck depth; 0=OFF..=channels for duck source; milliseconds for
/// duck release.
pub fn routing_knob_value(module: &Module, channels: usize, ch: usize, field: usize) -> i32 {
    let channels = channels.clamp(1, MAX_CHANNELS);
    let ch = ch.min(channels - 1);
    match field {
        0 => module.channel_send_a[ch] as i32,
        1 => module.channel_send_b[ch] as i32,
        2 => module.channel_filter[ch] as i32,
        3 => {
            let src = module.channel_duck[ch].source;
            if src == DUCK_OFF || src as usize >= channels {
                0
            } else {
                src as i32 + 1
            }
        }
        4 => module.channel_duck[ch].depth as i32,
        5 => module.channel_duck[ch].release_ms as i32,
        _ => 0,
    }
}

/// Inclusive min/max knob positions for `field`.
pub fn routing_knob_range(channels: usize, field: usize) -> (i32, i32) {
    let channels = channels.clamp(1, MAX_CHANNELS) as i32;
    match field {
        3 => (0, channels),
        5 => (10, 2000),
        _ => (0, 100),
    }
}

/// Apply an absolute knob position; returns true when the module changed.
pub fn set_routing_knob_value(
    module: &mut Module,
    channels: usize,
    ch: usize,
    field: usize,
    value: i32,
) -> bool {
    let channels = channels.clamp(1, MAX_CHANNELS);
    let ch = ch.min(channels - 1);
    let (min, max) = routing_knob_range(channels, field);
    let v = value.clamp(min, max);
    let mut changed = false;
    match field {
        0 => {
            let new = v as u8;
            if module.channel_send_a[ch] != new {
                module.channel_send_a[ch] = new;
                changed = true;
            }
        }
        1 => {
            let new = v as u8;
            if module.channel_send_b[ch] != new {
                module.channel_send_b[ch] = new;
                changed = true;
            }
        }
        2 => {
            let new = v as u8;
            if module.channel_filter[ch] != new {
                module.channel_filter[ch] = new;
                changed = true;
            }
        }
        3 => {
            let new = if v == 0 { DUCK_OFF } else { (v - 1) as u8 };
            if module.channel_duck[ch].source != new {
                module.channel_duck[ch].source = new;
                changed = true;
            }
        }
        4 => {
            let new = v as u8;
            if module.channel_duck[ch].depth != new {
                module.channel_duck[ch].depth = new;
                changed = true;
            }
        }
        5 => {
            let new = v as u16;
            if module.channel_duck[ch].release_ms != new {
                module.channel_duck[ch].release_ms = new;
                changed = true;
            }
        }
        _ => {}
    }
    changed
}

fn routing_knob_readout(module: &Module, channels: usize, ch: usize, field: usize) -> String {
    let val = routing_knob_value(module, channels, ch, field);
    match field {
        2 if val >= 100 => "OPEN".to_string(),
        3 => duck_source_label(module, ch),
        5 => format!("{} ms", val),
        _ => format!("{}%", val),
    }
}

fn draw_channels_tab(
    f: &mut Frame,
    module: &Module,
    st: &RoutingState,
    spots: &mut Vec<Hotspot>,
    x: i32,
    y: i32,
) {
    let channels = module.channels.clamp(1, MAX_CHANNELS);
    let sel = st.channel.min(channels - 1);
    // ---- Channel overview list -----------------------------------------
    let lx = ROUTING_LIST_X;
    let ly = ROUTING_LIST_Y;
    let lw = ROUTING_LIST_W;
    let lh = ROUTING_LIST_H;
    f.fill(lx, ly, lw, lh, 0x000008);
    f.rect(lx, ly, lw, lh, PANEL_LINE);
    f.text(lx + 8, ly + 6, "CHANNEL ROUTING", LBLUE);
    // Fixed-width columns keep every value inside the panel (scrollbar at lx+234).
    f.text(lx + 8, ly + 20, "CH", 0x557799);
    f.text(lx + 48, ly + 20, "SND-A", 0x557799);
    f.text(lx + 96, ly + 20, "SND-B", 0x557799);
    f.text(lx + 152, ly + 20, "FLT", 0x557799);
    f.text(lx + 192, ly + 20, "DUCK", 0x557799);
    let visible = ROUTING_VISIBLE_CHANNELS;
    let max_scroll = channels.saturating_sub(visible);
    let scroll = st.ch_scroll.min(max_scroll);
    for row in 0..visible {
        let ch = scroll + row;
        if ch >= channels {
            break;
        }
        let ry = ly + 34 + row as i32 * ROUTING_CH_ROW_H;
        let active = ch == sel;
        let bg = if active {
            0x1B2440
        } else if row % 2 == 0 {
            0x000C1C
        } else {
            0x000008
        };
        f.fill(lx + 4, ry, lw - 8, 20, bg);
        if active {
            f.rect(lx + 4, ry, lw - 8, 20, YELLOW);
        }
        let d = &module.channel_duck[ch];
        let duck = if d.source == DUCK_OFF || d.source as usize >= channels || d.depth == 0 {
            "--".to_string()
        } else {
            format!("{:02}/{:02}", d.source + 1, d.depth)
        };
        let flt = if module.channel_filter[ch] >= 100 {
            "OPEN".to_string()
        } else {
            format!("{:3}%", module.channel_filter[ch])
        };
        let col = if active { YELLOW } else { LGRAY };
        f.text(lx + 8, ry + 6, &format!("CH{:02}", ch + 1), col);
        f.text(
            lx + 58,
            ry + 6,
            &format!("{:3}%", module.channel_send_a[ch]),
            col,
        );
        f.text(
            lx + 106,
            ry + 6,
            &format!("{:3}%", module.channel_send_b[ch]),
            col,
        );
        f.text(lx + 152, ry + 6, &flt, col);
        f.text(lx + 192, ry + 6, &format!("{:>5}", duck), col);
        spot(
            spots,
            lx + 4,
            ry,
            lw - 12,
            20,
            Action::RoutingSelectChannel(ch),
        );
    }
    if channels > visible {
        f.scrollbar_v(
            ROUTING_CH_SCROLL_X,
            ROUTING_CH_SCROLL_Y,
            ROUTING_CH_SCROLL_W,
            ROUTING_CH_SCROLL_H,
            channels,
            visible,
            scroll,
        );
        f.text(
            lx + 8,
            ly + 34 + visible as i32 * ROUTING_CH_ROW_H + 2,
            &format!("{} ch  PgUp/PgDn  wheel", channels),
            0x557799,
        );
    }

    // ---- Selected channel fields ---------------------------------------
    let rx = x + 274;
    let ry = y + 54;
    let rw = x + ROUTE_W - 16 - rx;
    f.fill(rx, ry, rw, 334, 0x0A1020);
    f.rect(rx, ry, rw, 334, PANEL_LINE);
    f.text(
        rx + 10,
        ry + 8,
        &format!("CHANNEL {:02} / {:02}", sel + 1, channels),
        YELLOW,
    );
    // Dark inset rotary knob rack (3x2, matches the GRID LOOM3 knob style).
    f.fill(rx + 8, ry + 26, rw - 16, 190, 0x0A0810);
    f.rect(rx + 8, ry + 26, rw - 16, 190, PANEL_LINE_DIM);
    let duck_off = module.channel_duck[sel].source == DUCK_OFF;
    for field in 0..ROUTING_CH_FIELDS {
        let val = routing_knob_value(module, channels, sel, field);
        let (min, max) = routing_knob_range(channels, field);
        let frac = if max > min {
            (val - min) as f32 / (max - min) as f32
        } else {
            0.0
        };
        let readout = routing_knob_readout(module, channels, sel, field);
        let active = st.ch_field == field;
        let dim = duck_off && (field == 4 || field == 5);
        let arc = if active {
            YELLOW
        } else if dim {
            0x445566
        } else {
            LCYAN
        };
        draw_rotary_knob(
            f,
            routing_knob_cx(field),
            routing_knob_cy(field),
            ROUTING_KNOB_R,
            frac,
            CH_FIELD_LABELS[field],
            &readout,
            arc,
            active,
        );
        let (kx, ky, kw, kh) = routing_knob_rect(field);
        spot(spots, kx, ky, kw, kh, Action::RoutingSelectField(field));
    }
    let note_x = rx + 10;
    let note_y = ry + 228;
    let note_max = ((rw - 20) / 8) as usize;
    let note_lines = [
        "SEND A/B tap post-fader into the shared send buses.",
        "DUCK attenuates while triggered by the source channel's",
        "note-ons, then recovers exponentially over RELEASE.",
        "FILTER is a low-pass (OPEN = bypass) swept by automation.",
        "Drag knobs vertically or scroll wheel.",
        "Up/Down selects a knob; Left/Right adjusts.",
    ];
    for (i, line) in note_lines.iter().enumerate() {
        f.text_lim(
            note_x,
            note_y + i as i32 * 14,
            line,
            if i >= 4 { 0x6688AA } else { LGRAY },
            note_max,
        );
    }
}

fn draw_buses_tab(
    f: &mut Frame,
    module: &Module,
    st: &RoutingState,
    spots: &mut Vec<Hotspot>,
    x: i32,
    y: i32,
) {
    let bus = st.bus.min(1);
    for (i, label) in [
        (0usize, "BUS A  DELAY SEND"),
        (1usize, "BUS B  REVERB SEND"),
    ] {
        let bx = x + 16 + i as i32 * 214;
        let active = bus == i;
        f.button(
            bx,
            y + 52,
            206,
            20,
            label,
            if active { YELLOW } else { WHITE },
            if active { 0x3A2400 } else { 0x000044 },
            active,
        );
        spot(spots, bx, y + 52, 206, 20, Action::RoutingSelectBus(i));
    }
    let rx = x + 16;
    let ry = y + 80;
    let rw = ROUTE_W - 32;
    f.fill(rx, ry, rw, 304, 0x0A1020);
    f.rect(rx, ry, rw, 304, PANEL_LINE);
    let bpm = module.bpm.max(32);
    let (title, field_count, values, dims): (String, usize, Vec<String>, Vec<bool>) = if bus == 0 {
        let b = &module.send_buses.delay;
        let eff_ms = if b.sync {
            format!(
                "{} ms",
                crate::master_fx::synced_delay_ms(b.div, bpm).round() as i32
            )
        } else {
            format!("{} ms", b.ms)
        };
        (
            format!("DELAY SEND BUS  (~{} at {} BPM)", eff_ms, bpm),
            ROUTING_BUS_DELAY_FIELDS,
            vec![
                if b.enabled { "ON" } else { "OFF" }.to_string(),
                if b.sync { "SYNC" } else { "FREE" }.to_string(),
                DELAY_DIV_LABELS[b.div.min(5) as usize].to_string(),
                format!("{} ms", b.ms),
                format!("{}%", b.feedback),
                format!("{}%", b.tone),
                format!("{}%", b.return_level),
            ],
            vec![false, false, !b.sync, b.sync, false, false, false],
        )
    } else {
        let b = &module.send_buses.reverb;
        (
            "REVERB SEND BUS".to_string(),
            ROUTING_BUS_REVERB_FIELDS,
            vec![
                if b.enabled { "ON" } else { "OFF" }.to_string(),
                format!("{}%", b.size),
                format!("{}%", b.damp),
                format!("{} ms", b.predelay),
                format!("{}%", b.return_level),
            ],
            vec![false, false, false, false, false],
        )
    };
    f.text(rx + 12, ry + 8, &title, YELLOW);
    let labels: &[&str] = if bus == 0 {
        &DELAY_FIELD_LABELS
    } else {
        &REVERB_FIELD_LABELS
    };
    for field in 0..field_count {
        let fy = ry + 26 + field as i32 * 34;
        draw_field_row(
            f,
            spots,
            rx + 12,
            fy,
            rw - 24,
            labels[field],
            &values[field],
            st.bus_field == field,
            Some(Action::RoutingSelectBusField(field)),
            Action::RoutingStepBus(bus, field, -1),
            Action::RoutingStepBus(bus, field, 1),
            dims[field],
        );
    }
    let note_x = rx + 12;
    let note_y = ry + 26 + ROUTING_BUS_DELAY_FIELDS as i32 * 34 + 6;
    let note_max = ((rw - 24) / 8) as usize;
    f.text_lim(
        note_x,
        note_y,
        "Channels tap post-fader into shared wet-only buses (SEND A -> DELAY, SEND B -> REVERB).",
        LGRAY,
        note_max,
    );
    f.text_lim(
        note_x,
        note_y + 14,
        "Returns join the master before Master FX and limiter. B switches bus.",
        LGRAY,
        note_max,
    );
    f.text_lim(
        note_x,
        note_y + 28,
        "SYNC uses tempo divisions; FREE uses milliseconds. Macros can also drive RETURN LEVEL.",
        0x6688AA,
        note_max,
    );
    let _ = field_count;
}

fn draw_automation_graph(
    f: &mut Frame,
    lane: &AutomationLane,
    selected: Option<usize>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    f.fill(x, y, w, h, 0x000008);
    f.rect(x, y, w, h, PANEL_LINE);
    if lane.points.is_empty() {
        f.text(
            x + 8,
            y + h / 2 - 4,
            "No points - press Ins to add at the edit row",
            DGRAY,
        );
        return;
    }
    let min_row = lane.points.first().map(|p| p.row).unwrap_or(0);
    let max_row = lane.points.last().map(|p| p.row).unwrap_or(0);
    let span = (max_row.saturating_sub(min_row)).max(8) as f32;
    let min_row = if max_row.saturating_sub(min_row) < 8 {
        min_row.saturating_sub((8 - (max_row - min_row)) / 2)
    } else {
        min_row
    };
    let map = |row: u32, val: u8| -> (i32, i32) {
        let tx = ((row.saturating_sub(min_row)) as f32 / span).clamp(0.0, 1.0);
        let px = x + 8 + (tx * (w - 16) as f32).round() as i32;
        let py = y + 8 + (((100 - val as i32) as f32 / 100.0) * (h - 16) as f32).round() as i32;
        (px, py)
    };
    // Grid lines at 0/50/100%.
    for (val, col) in [(0u8, 0x182238u32), (50, 0x223050), (100, 0x182238)] {
        let (_, gy) = map(min_row, val);
        f.hline(x + 4, gy, w - 8, col);
    }
    // Envelope polyline (hold before first / after last).
    let mut pts: Vec<(i32, i32)> = Vec::new();
    let (fx, fy) = map(lane.points[0].row, lane.points[0].value);
    pts.push((x + 8, fy));
    pts.push((fx, fy));
    for pair in lane.points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let steps = 24;
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let row = a.row as f32 + (b.row as f32 - a.row as f32) * t;
            let val = a.value as f32 + (b.value as f32 - a.value as f32) * t;
            let (px, py) = map(row.round() as u32, val.round().clamp(0.0, 100.0) as u8);
            pts.push((px, py));
        }
    }
    let (lx, ly) = map(
        lane.points.last().unwrap().row,
        lane.points.last().unwrap().value,
    );
    pts.push((lx, ly));
    pts.push((x + w - 8, ly));
    for pair in pts.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        f.line(x0, y0, x1, y1, LCYAN);
    }
    for (i, p) in lane.points.iter().enumerate() {
        let (px, py) = map(p.row, p.value);
        let col = if Some(i) == selected { YELLOW } else { LGREEN };
        let s = if Some(i) == selected { 4 } else { 3 };
        f.fill(px - s, py - s, s * 2, s * 2, col);
        f.rect(px - s, py - s, s * 2, s * 2, WHITE);
    }
    let range_txt = format!("rows {}-{}", min_row, max_row);
    f.text(x + 6, y + h - 10, &range_txt, 0x557799);
    let val_txt = "0-100%";
    f.text(
        x + w - 8 - val_txt.chars().count() as i32 * 8,
        y + h - 10,
        val_txt,
        0x557799,
    );
}

fn draw_automation_tab(
    f: &mut Frame,
    module: &Module,
    st: &RoutingState,
    spots: &mut Vec<Hotspot>,
    x: i32,
    y: i32,
    edit_row: u32,
) {
    // ---- Lane list ------------------------------------------------------
    let lx = x + 16;
    let ly = y + 54;
    let lw = 236;
    f.fill(lx, ly, lw, 334, 0x000008);
    f.rect(lx, ly, lw, 334, PANEL_LINE);
    f.text(
        lx + 8,
        ly + 6,
        &format!(
            "AUTOMATION LANES {}/{}",
            module.automation.len(),
            MAX_AUTOMATION_LANES
        ),
        LBLUE,
    );
    let visible = 10usize;
    let lane_count = module.automation.len();
    let sel_lane = if lane_count == 0 {
        0
    } else {
        st.lane.min(lane_count - 1)
    };
    let scroll = sel_lane
        .saturating_sub(visible / 2)
        .min(lane_count.saturating_sub(visible));
    if lane_count == 0 {
        f.text(lx + 8, ly + 30, "No lanes yet.", DGRAY);
        f.text(lx + 8, ly + 44, "Press N to create one", DGRAY);
    }
    for row in 0..visible {
        let li = scroll + row;
        if li >= lane_count {
            break;
        }
        let ry = ly + 24 + row as i32 * 21;
        let lane = &module.automation[li];
        let active = li == sel_lane;
        let bg = if active {
            0x1B2440
        } else if row % 2 == 0 {
            0x000C1C
        } else {
            0x000008
        };
        f.fill(lx + 4, ry, lw - 8, 19, bg);
        if active {
            f.rect(lx + 4, ry, lw - 8, 19, YELLOW);
        }
        let txt = format!(
            "{:02} CH{:02} {:<6} {}pt",
            li + 1,
            lane.channel + 1,
            lane.param.label(),
            lane.points.len()
        );
        f.text(lx + 8, ry + 5, &txt, if active { YELLOW } else { LGRAY });
        spot(spots, lx + 4, ry, lw - 8, 19, Action::RoutingSelectLane(li));
    }
    let by = ly + 334 - 44;
    f.button(lx + 8, by, 108, 16, "+ LANE [N]", WHITE, 0x000066, false);
    spot(spots, lx + 8, by, 108, 16, Action::RoutingNewLane);
    f.button(
        lx + 120,
        by,
        108,
        16,
        "DEL LANE [X]",
        LGRAY,
        0x000066,
        false,
    );
    spot(spots, lx + 120, by, 108, 16, Action::RoutingDeleteLane);
    f.text(
        lx + 8,
        by - 14,
        &format!("ADD ROW {:04X} (cursor)", edit_row),
        0x6688AA,
    );

    // ---- Selected lane editor ------------------------------------------
    let rx = x + 264;
    let ry = y + 54;
    let rw = x + ROUTE_W - 16 - rx;
    f.fill(rx, ry, rw, 334, 0x0A1020);
    f.rect(rx, ry, rw, 334, PANEL_LINE);
    let lane_opt = module.automation.get(sel_lane);
    if lane_opt.is_none() {
        f.text(rx + 12, ry + 12, "NO LANE SELECTED", YELLOW);
        let max = ((rw - 24) / 8) as usize;
        for (i, line) in [
            "Automation lanes follow absolute song rows",
            "(order primary pattern rows summed).",
            "Press N or + LANE to create a Volume lane on",
            "the selected channel, then set CHANNEL / PARAM",
            "and add points at the edit row with Ins.",
            "Volume multiplies gain; Pan overrides pan;",
            "Filter sweeps the low-pass; PWM sets SID PW%.",
        ]
        .iter()
        .enumerate()
        {
            f.text_lim(
                rx + 12,
                ry + 34 + i as i32 * 16,
                line,
                if i == 0 { LGRAY } else { 0x6688AA },
                max,
            );
        }
        return;
    }
    let lane = lane_opt.unwrap();
    let point_opt = lane.points.get(st.point);
    f.text(
        rx + 12,
        ry + 8,
        &format!(
            "LANE {:02}   CH{:02} {}   {} point(s)",
            sel_lane + 1,
            lane.channel + 1,
            lane.param.label(),
            lane.points.len()
        ),
        YELLOW,
    );
    let values = [
        format!("CH{:02}", lane.channel + 1),
        lane.param.label().to_string(),
        match (point_opt, lane.points.len()) {
            (Some(_), n) if n > 0 => format!("{}/{}", st.point + 1, n),
            _ => "-".to_string(),
        },
        point_opt
            .map(|p| format!("{}", p.row))
            .unwrap_or_else(|| "-".into()),
        point_opt
            .map(|p| format!("{}%", p.value))
            .unwrap_or_else(|| "-".into()),
    ];
    let dims = [
        false,
        false,
        lane.points.is_empty(),
        point_opt.is_none(),
        point_opt.is_none(),
    ];
    for field in 0..ROUTING_LANE_FIELDS {
        let fy = ry + 26 + field as i32 * 26;
        draw_field_row(
            f,
            spots,
            rx + 12,
            fy,
            rw - 24,
            LANE_FIELD_LABELS[field],
            &values[field],
            st.lane_field == field,
            Some(Action::RoutingSelectLaneField(field)),
            Action::RoutingStepLane(field, -1),
            Action::RoutingStepLane(field, 1),
            dims[field],
        );
    }
    let gx = rx + 12;
    let gy = ry + 26 + ROUTING_LANE_FIELDS as i32 * 26 + 4;
    let gw = rw - 24;
    let gh = 94;
    draw_automation_graph(f, lane, point_opt.map(|_| st.point), gx, gy, gw, gh);
    let by = gy + gh + 6;
    f.button(
        gx,
        by,
        170,
        16,
        &format!("+ POINT @ {:04X} [Ins]", edit_row),
        WHITE,
        0x000066,
        false,
    );
    spot(spots, gx, by, 170, 16, Action::RoutingAddPoint);
    f.button(
        gx + 176,
        by,
        110,
        16,
        "DEL POINT [Del]",
        LGRAY,
        0x000066,
        false,
    );
    spot(spots, gx + 176, by, 110, 16, Action::RoutingDeletePoint);
    f.text_lim(
        gx + 294,
        by + 4,
        "Points hold first/last values; linear between",
        0x557799,
        ((gw - 294) / 8) as usize,
    );
}

fn macro_mapping_label(module: &Module, idx: usize) -> String {
    let target = MidiTarget::Macro(idx as u8);
    let maps: Vec<String> = module
        .midi_map
        .iter()
        .filter(|m| m.target == target)
        .map(|m| format!("CH{} CC{}", m.channel + 1, m.controller))
        .collect();
    if maps.is_empty() {
        String::new()
    } else {
        format!("MIDI {}", maps.join(", "))
    }
}

fn draw_macros_tab(
    f: &mut Frame,
    app: &App,
    module: &Module,
    st: &RoutingState,
    spots: &mut Vec<Hotspot>,
    x: i32,
    y: i32,
) {
    let sel = st.macro_idx.min(MAX_MACROS - 1);
    let rx = x + 14;
    let ry = y + 52;
    let rw = ROUTE_W - 28;
    f.fill(rx, ry, rw, 292, 0x000008);
    f.rect(rx, ry, rw, 292, PANEL_LINE);
    f.text(rx + 10, ry + 6, "MACRO", LBLUE);
    f.text(rx + 108, ry + 6, "VALUE", LBLUE);
    f.text(rx + 188, ry + 6, "TARGET KIND", LBLUE);
    f.text(rx + 362, ry + 6, "TARGET", LBLUE);
    f.text(rx + 590, ry + 6, "MIDI LEARN", LBLUE);
    for i in 0..MAX_MACROS {
        let mac = module.macros[i];
        let active = i == sel;
        let row_y = ry + 20 + i as i32 * 33;
        let bg = if active {
            0x1B2440
        } else if i % 2 == 0 {
            0x000C1C
        } else {
            0x000008
        };
        f.fill(rx + 4, row_y, rw - 8, 30, bg);
        if active {
            f.rect(rx + 4, row_y, rw - 8, 30, YELLOW);
        }
        // Select label.
        f.button(
            rx + 9,
            row_y + 6,
            70,
            18,
            &format!("MACRO {}", i + 1),
            if active { YELLOW } else { LGRAY },
            if active { 0x3A2400 } else { 0x000044 },
            active,
        );
        spot(
            spots,
            rx + 9,
            row_y + 6,
            70,
            18,
            Action::RoutingSelectMacro(i),
        );
        // Value: - [bar] +
        let bx = rx + 86;
        f.button(bx, row_y + 6, 18, 18, "-", WHITE, 0x000066, false);
        spot(
            spots,
            bx,
            row_y + 6,
            18,
            18,
            Action::RoutingStepMacro(i, 0, -1),
        );
        let vx = bx + 22;
        f.fill(vx, row_y + 6, 46, 18, 0x001018);
        let bar_w = ((mac.value.min(100) as i32) * 44) / 100;
        f.fill(vx + 1, row_y + 7, bar_w, 16, 0x0B5A6E);
        f.rect(vx, row_y + 6, 46, 18, PANEL_LINE_DIM);
        f.text(vx + 4, row_y + 11, &format!("{:3}%", mac.value), WHITE);
        let bx = bx + 72;
        f.button(bx, row_y + 6, 18, 18, "+", WHITE, 0x000066, false);
        spot(
            spots,
            bx,
            row_y + 6,
            18,
            18,
            Action::RoutingStepMacro(i, 0, 1),
        );
        // Target kind selector.
        let kind_lbl = mac.target.kind.label();
        f.fill(rx + 188, row_y + 6, 122, 18, 0x000814);
        f.rect(rx + 188, row_y + 6, 122, 18, PANEL_LINE_DIM);
        f.text(rx + 194, row_y + 11, kind_lbl, WHITE);
        for (bi, (label, delta)) in [("<", -1i32), (">", 1)].iter().enumerate() {
            let bx = rx + 314 + bi as i32 * 22;
            f.button(bx, row_y + 6, 20, 18, label, WHITE, 0x000066, false);
            spot(
                spots,
                bx,
                row_y + 6,
                20,
                18,
                Action::RoutingStepMacro(i, 1, *delta),
            );
        }
        // Target index selector.
        let target_lbl = mac.target.label();
        f.fill(rx + 362, row_y + 6, 174, 18, 0x000814);
        f.rect(rx + 362, row_y + 6, 174, 18, PANEL_LINE_DIM);
        f.text_lim(rx + 368, row_y + 11, &target_lbl, LCYAN, 20);
        let index_enabled = mac.target.kind.target_count() > 1;
        for (bi, (label, delta)) in [("<", -1i32), (">", 1)].iter().enumerate() {
            let bx = rx + 540 + bi as i32 * 22;
            f.button(
                bx,
                row_y + 6,
                20,
                18,
                label,
                if index_enabled { WHITE } else { DGRAY },
                0x000066,
                false,
            );
            spot(
                spots,
                bx,
                row_y + 6,
                20,
                18,
                Action::RoutingStepMacro(i, 2, *delta),
            );
        }
        // MIDI mapping / learn state.
        let armed = app.midi_learn == Some(MidiTarget::Macro(i as u8));
        let map_txt = if armed {
            "LEARN: move CC".to_string()
        } else {
            macro_mapping_label(module, i)
        };
        f.text_lim(
            rx + 590,
            row_y + 11,
            &map_txt,
            if armed { YELLOW } else { 0x6688AA },
            ((rw - 590 - 8) / 8) as usize,
        );
    }
    let note_y = ry + 296;
    let note_max = ((rw - 20) / 8) as usize;
    f.text_lim(
        rx + 10,
        note_y,
        "Macros write targets absolutely (0-100% mapped onto each target's range);",
        LGRAY,
        note_max,
    );
    f.text_lim(
        rx + 10,
        note_y + 13,
        "changing KIND or TARGET applies the stored value at once. L learns MIDI,",
        LGRAY,
        note_max,
    );
    f.text_lim(
        rx + 10,
        note_y + 26,
        "U clears. Targets: 12 MFX knobs, sends, filter, return, duck; saved in MIXR.",
        LGRAY,
        note_max,
    );
    let _ = 0x6688AA;
}

pub(super) fn draw_routing_modal(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    state: &RoutingState,
    spots: &mut Vec<Hotspot>,
) {
    let x = ROUTING_X;
    let y = ROUTING_Y;
    modal_frame(f, spots, x, y, ROUTE_W, ROUTE_H, "ROUTING & AUTOMATION");
    let st = clamp_state(state, &eng.module);

    // ---- Tabs ------------------------------------------------------------
    let tab_w = 132;
    for (i, label) in ROUTING_TABS.iter().enumerate() {
        let tx = x + 12 + i as i32 * (tab_w + 4);
        let active = i == st.tab;
        f.button(
            tx,
            y + 22,
            tab_w,
            18,
            &format!("{} {}", i + 1, label),
            if active { YELLOW } else { LGRAY },
            if active { 0x3A2400 } else { 0x000044 },
            active,
        );
        spot(spots, tx, y + 22, tab_w, 18, Action::RoutingTab(i));
    }

    match st.tab {
        0 => draw_channels_tab(f, &eng.module, &st, spots, x, y),
        1 => draw_buses_tab(f, &eng.module, &st, spots, x, y),
        2 => {
            let edit_row = if eng.playing && !eng.paused {
                app.routing_edit_row_for(eng)
            } else {
                st.edit_row
            };
            draw_automation_tab(f, &eng.module, &st, spots, x, y, edit_row);
        }
        _ => draw_macros_tab(f, app, &eng.module, &st, spots, x, y),
    }

    // ---- Footer ----------------------------------------------------------
    let fy = y + ROUTE_H - 44;
    f.button(
        x + ROUTE_W - 118,
        fy,
        106,
        20,
        "CLOSE [Esc]",
        WHITE,
        0x000044,
        false,
    );
    spot(spots, x + ROUTE_W - 118, fy, 106, 20, Action::RoutingClose);
    let hint = match st.tab {
        0 => "Up/Down knob  Left/Right adjust  Shift=bigger  PgUp/PgDn channel",
        1 => "B switch bus  Up/Down field  Left/Right adjust  Shift=bigger",
        2 => "N/Ins/Del/X lane/point  PgUp/PgDn lane  Up/Down field  Left/Right adjust",
        _ => "Up/Down macro  Left/Right value  T kind  [ ] target  L learn  U clear",
    };
    f.text(x + 14, fy + 6, hint, 0x6688AA);
    if let Some(target) = app.midi_learn {
        f.text(
            x + 14,
            y + ROUTE_H - 16,
            &format!(
                "MIDI LEARN armed for {} - move a controller (Esc cancels)",
                target.label()
            ),
            YELLOW,
        );
    } else {
        f.text(
            x + 14,
            y + ROUTE_H - 16,
            "Saved in .loomtrak (MIXR) - live routing updates immediately - all edits undoable",
            0x557799,
        );
    }
}
