//! Selection batch tools ("Advanced Edit"-lite) definitions and dialog state.

use crate::model::MAX_ROWS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    FillDown,
    Reverse,
    FadeOut,
    FadeIn,
    Echo,
    LogInterpolate,
    Humanize,
    Groove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    FillEndRow,
    EchoOffset,
    EchoCopies,
    EchoDecay,
    HumAmount,
    HumTiming,
    HumPan,
    HumSeed,
    GrooveSwing,
    GrooveAccentEvery,
    GrooveAccent,
    GrooveGhostEvery,
    GrooveGhostOffset,
    GrooveGhostVel,
}

impl ParamKind {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => ParamKind::FillEndRow,
            1 => ParamKind::EchoOffset,
            2 => ParamKind::EchoCopies,
            3 => ParamKind::EchoDecay,
            4 => ParamKind::HumAmount,
            5 => ParamKind::HumTiming,
            6 => ParamKind::HumPan,
            7 => ParamKind::HumSeed,
            8 => ParamKind::GrooveSwing,
            9 => ParamKind::GrooveAccentEvery,
            10 => ParamKind::GrooveAccent,
            11 => ParamKind::GrooveGhostEvery,
            12 => ParamKind::GrooveGhostOffset,
            _ => ParamKind::GrooveGhostVel,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ControlDef {
    pub param: ParamKind,
    pub label: &'static str,
    pub min: usize,
    pub max: usize,
    pub step: i32,
}

pub struct ToolDef {
    pub kind: ToolKind,
    pub name: &'static str,
    pub desc: &'static str,
    pub controls: &'static [ControlDef],
}

const FILL_CONTROLS: [ControlDef; 1] = [ControlDef {
    param: ParamKind::FillEndRow,
    label: "End row",
    min: 0,
    max: MAX_ROWS - 1,
    step: 1,
}];

const ECHO_CONTROLS: [ControlDef; 3] = [
    ControlDef {
        param: ParamKind::EchoOffset,
        label: "Offset",
        min: 1,
        max: MAX_ROWS - 1,
        step: 1,
    },
    ControlDef {
        param: ParamKind::EchoCopies,
        label: "Copies",
        min: 1,
        max: 16,
        step: 1,
    },
    ControlDef {
        param: ParamKind::EchoDecay,
        label: "Decay",
        min: 5,
        max: 100,
        step: 5,
    },
];

const HUMANIZE_CONTROLS: [ControlDef; 4] = [
    ControlDef {
        param: ParamKind::HumAmount,
        label: "Velocity jitter",
        min: 1,
        max: 32,
        step: 1,
    },
    ControlDef {
        param: ParamKind::HumTiming,
        label: "Timing delay",
        min: 0,
        max: 15,
        step: 1,
    },
    ControlDef {
        param: ParamKind::HumPan,
        label: "Pan jitter",
        min: 0,
        max: 64,
        step: 4,
    },
    ControlDef {
        param: ParamKind::HumSeed,
        label: "Seed",
        min: 0,
        max: 999,
        step: 1,
    },
];

const GROOVE_CONTROLS: [ControlDef; 6] = [
    ControlDef {
        param: ParamKind::GrooveSwing,
        label: "Swing delay",
        min: 0,
        max: 15,
        step: 1,
    },
    ControlDef {
        param: ParamKind::GrooveAccentEvery,
        label: "Accent every",
        min: 0,
        max: 16,
        step: 1,
    },
    ControlDef {
        param: ParamKind::GrooveAccent,
        label: "Accent boost",
        min: 0,
        max: 32,
        step: 1,
    },
    ControlDef {
        param: ParamKind::GrooveGhostEvery,
        label: "Ghost every",
        min: 0,
        max: 16,
        step: 1,
    },
    ControlDef {
        param: ParamKind::GrooveGhostOffset,
        label: "Ghost offset",
        min: 0,
        max: 16,
        step: 1,
    },
    ControlDef {
        param: ParamKind::GrooveGhostVel,
        label: "Ghost velocity",
        min: 0,
        max: 64,
        step: 1,
    },
];

pub static TOOLS: &[ToolDef] = &[
    ToolDef {
        kind: ToolKind::FillDown,
        name: "FILL DOWN",
        desc: "Repeat the selected rows downward through End row (row offsets are tiled).",
        controls: &FILL_CONTROLS,
    },
    ToolDef {
        kind: ToolKind::Reverse,
        name: "REVERSE",
        desc: "Reverse the selected rows vertically in each selected channel.",
        controls: &[],
    },
    ToolDef {
        kind: ToolKind::FadeOut,
        name: "FADE OUT",
        desc:
            "Write a linear volume fade-out across selected rows (starts at the top volume or 64).",
        controls: &[],
    },
    ToolDef {
        kind: ToolKind::FadeIn,
        name: "FADE IN",
        desc:
            "Write a linear volume fade-in across selected rows (ends at the bottom volume or 64).",
        controls: &[],
    },
    ToolDef {
        kind: ToolKind::Echo,
        name: "ECHO",
        desc: "Repeat selected non-empty cells after the selection with decreasing set-volume.",
        controls: &ECHO_CONTROLS,
    },
    ToolDef {
        kind: ToolKind::LogInterpolate,
        name: "LOG INTERP",
        desc: "Interpolate matching volume endpoints on a logarithmic curve (effects stay linear).",
        controls: &[],
    },
    ToolDef {
        kind: ToolKind::Humanize,
        name: "HUMANIZE",
        desc: "Seeded human feel: jitter velocity, delay notes with EDx timing and optionally spread pan with 8xx.",
        controls: &HUMANIZE_CONTROLS,
    },
    ToolDef {
        kind: ToolKind::Groove,
        name: "GROOVE",
        desc: "Rule-based groove: delay odd rows (swing), accent every N rows and lower ghost rows.",
        controls: &GROOVE_CONTROLS,
    },
];

pub fn tool_count() -> usize {
    TOOLS.len()
}

pub fn tool_at(index: usize) -> &'static ToolDef {
    &TOOLS[index % TOOLS.len()]
}

#[derive(Clone, Debug)]
pub struct PatternToolsState {
    pub tool_index: usize,
    pub active_control: usize,
    pub fill_end_row: usize,
    pub echo_offset: usize,
    pub echo_copies: usize,
    pub echo_decay: usize,
    pub hum_amount: usize,
    pub hum_timing: usize,
    pub hum_pan: usize,
    pub hum_seed: usize,
    pub groove_swing: usize,
    pub groove_accent_every: usize,
    pub groove_accent: usize,
    pub groove_ghost_every: usize,
    pub groove_ghost_offset: usize,
    pub groove_ghost_vel: usize,
    /// Inline validation/status message shown in the dialog.
    pub message: String,
}

impl PatternToolsState {
    pub fn new(rows: usize, selection_height: usize, tool_index: usize) -> Self {
        Self {
            tool_index: tool_index.min(TOOLS.len().saturating_sub(1)),
            active_control: 0,
            fill_end_row: rows.saturating_sub(1),
            echo_offset: selection_height.clamp(1, MAX_ROWS - 1),
            echo_copies: 3,
            echo_decay: 50,
            hum_amount: 8,
            hum_timing: 0,
            hum_pan: 0,
            hum_seed: 42,
            groove_swing: 0,
            groove_accent_every: 4,
            groove_accent: 8,
            groove_ghost_every: 0,
            groove_ghost_offset: 0,
            groove_ghost_vel: 32,
            message: String::new(),
        }
    }

    pub fn tool(&self) -> &'static ToolDef {
        tool_at(self.tool_index)
    }

    pub fn select_tool(&mut self, index: usize) {
        self.tool_index = index % TOOLS.len();
        self.active_control = 0;
        self.message.clear();
    }

    pub fn cycle_control(&mut self, dir: i32) {
        let n = self.tool().controls.len();
        if n == 0 {
            self.active_control = 0;
            return;
        }
        self.active_control = ((self.active_control as i32 + dir).rem_euclid(n as i32)) as usize;
    }

    pub fn active_control_def(&self) -> Option<&'static ControlDef> {
        self.tool().controls.get(self.active_control)
    }

    pub fn get_param(&self, param: ParamKind) -> usize {
        match param {
            ParamKind::FillEndRow => self.fill_end_row,
            ParamKind::EchoOffset => self.echo_offset,
            ParamKind::EchoCopies => self.echo_copies,
            ParamKind::EchoDecay => self.echo_decay,
            ParamKind::HumAmount => self.hum_amount,
            ParamKind::HumTiming => self.hum_timing,
            ParamKind::HumPan => self.hum_pan,
            ParamKind::HumSeed => self.hum_seed,
            ParamKind::GrooveSwing => self.groove_swing,
            ParamKind::GrooveAccentEvery => self.groove_accent_every,
            ParamKind::GrooveAccent => self.groove_accent,
            ParamKind::GrooveGhostEvery => self.groove_ghost_every,
            ParamKind::GrooveGhostOffset => self.groove_ghost_offset,
            ParamKind::GrooveGhostVel => self.groove_ghost_vel,
        }
    }

    pub fn set_param(&mut self, param: ParamKind, value: usize) {
        match param {
            ParamKind::FillEndRow => self.fill_end_row = value.min(MAX_ROWS - 1),
            ParamKind::EchoOffset => self.echo_offset = value.clamp(1, MAX_ROWS - 1),
            ParamKind::EchoCopies => self.echo_copies = value.clamp(1, 16),
            ParamKind::EchoDecay => self.echo_decay = value.clamp(5, 100),
            ParamKind::HumAmount => self.hum_amount = value.clamp(1, 32),
            ParamKind::HumTiming => self.hum_timing = value.min(15),
            ParamKind::HumPan => self.hum_pan = value.min(64),
            ParamKind::HumSeed => self.hum_seed = value.min(999),
            ParamKind::GrooveSwing => self.groove_swing = value.min(15),
            ParamKind::GrooveAccentEvery => self.groove_accent_every = value.min(16),
            ParamKind::GrooveAccent => self.groove_accent = value.min(32),
            ParamKind::GrooveGhostEvery => self.groove_ghost_every = value.min(16),
            ParamKind::GrooveGhostOffset => self.groove_ghost_offset = value.min(16),
            ParamKind::GrooveGhostVel => self.groove_ghost_vel = value.min(64),
        }
    }

    pub fn step_param(&mut self, param: ParamKind, delta: i32) {
        let step = self
            .tool()
            .controls
            .iter()
            .find(|c| c.param == param)
            .map(|c| c.step.max(1))
            .unwrap_or(1);
        let cur = self.get_param(param) as i32;
        let next = cur.saturating_add(delta.saturating_mul(step));
        // Let set_param clamp using the per-parameter ranges.
        let (min, max) = match param {
            ParamKind::FillEndRow => (0i32, (MAX_ROWS - 1) as i32),
            ParamKind::EchoOffset => (1, (MAX_ROWS - 1) as i32),
            ParamKind::EchoCopies => (1, 16),
            ParamKind::EchoDecay => (5, 100),
            ParamKind::HumAmount => (1, 32),
            ParamKind::HumTiming => (0, 15),
            ParamKind::HumPan => (0, 64),
            ParamKind::HumSeed => (0, 999),
            ParamKind::GrooveSwing => (0, 15),
            ParamKind::GrooveAccentEvery => (0, 16),
            ParamKind::GrooveAccent => (0, 32),
            ParamKind::GrooveGhostEvery => (0, 16),
            ParamKind::GrooveGhostOffset => (0, 16),
            ParamKind::GrooveGhostVel => (0, 64),
        };
        self.set_param(param, next.clamp(min, max) as usize);
    }

    pub fn step_active(&mut self, delta: i32) {
        if let Some(c) = self.active_control_def() {
            self.step_param(c.param, delta);
        }
    }

    pub fn format_param(param: ParamKind, value: usize) -> String {
        match param {
            ParamKind::FillEndRow | ParamKind::EchoOffset => format!("{:02X}", value),
            ParamKind::EchoCopies => format!("{}", value),
            ParamKind::EchoDecay => format!("{}%", value),
            ParamKind::HumAmount => format!("+-{}", value),
            ParamKind::HumTiming | ParamKind::GrooveSwing => format!("{} ticks", value),
            ParamKind::HumPan => format!("+-{}", value),
            ParamKind::HumSeed => format!("{}", value),
            ParamKind::GrooveAccentEvery | ParamKind::GrooveGhostEvery => {
                if value == 0 {
                    "OFF".into()
                } else {
                    format!("{} rows", value)
                }
            }
            ParamKind::GrooveGhostOffset => format!("{} rows", value),
            ParamKind::GrooveAccent => format!("+{}", value),
            ParamKind::GrooveGhostVel => format!("{}", value),
        }
    }
}
