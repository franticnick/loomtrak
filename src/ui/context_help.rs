//! Bitwig-style contextual help overlay.
//!
//! F1 (or the `?` button on any dialog) opens a visual guide for the screen
//! or dialog currently in front of the user: an annotated schematic with
//! numbered pins plus a plain-language legend and key shortcuts.

use super::app::{wrap_text, Action, App, Dialog, FileMode, Hotspot, Screen};
use super::fb::*;

/// Everything the contextual help knows how to explain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpTarget {
    Pattern,
    Instrument,
    Sample,
    Orders,
    Arranger,
    Jam,
    Grid,
    HelpScreen,
    Tutorial,
    Visualizer,
    FileOpen,
    FileSave,
    FileSaveProject,
    FileExportWav,
    FileExportPatternWav,
    FileExportMod,
    FileExportMidi,
    FileImport,
    FxAssist,
    PatternTools,
    SoundLab,
    WavExport,
    LanePicker,
    SongInfo,
    SongList,
    ImportNotes,
    AudioMonitor,
    /// Output device picker (Audio Monitor, D).
    AudioDevices,
    /// Audio input capture dialog (Sample editor Record).
    AudioRecord,
    /// Offline render-to-sample dialog (Sample editor Render).
    SampleRender,
    /// MIDI export options (song / pattern / selection).
    MidiExport,
    /// Mix & arrangement analysis report.
    MixAnalysis,
    /// Master FX Rack (Drive/Crush, Ping-Pong Delay, Stereo Reverb).
    MasterFx,
    /// Channel routing (sends/filter/ducking), send buses, automation & macros.
    Routing,
    Confirm,
    Prompt,
    Message,
}

impl HelpTarget {
    pub const SCREEN_TOPICS: &'static [HelpTarget] = &[
        HelpTarget::Pattern,
        HelpTarget::Instrument,
        HelpTarget::Sample,
        HelpTarget::Orders,
        HelpTarget::Arranger,
        HelpTarget::Jam,
        HelpTarget::Grid,
        HelpTarget::HelpScreen,
        HelpTarget::Tutorial,
        HelpTarget::Visualizer,
    ];

    pub const ALL: &'static [HelpTarget] = &[
        HelpTarget::Pattern,
        HelpTarget::Instrument,
        HelpTarget::Sample,
        HelpTarget::Orders,
        HelpTarget::Arranger,
        HelpTarget::Jam,
        HelpTarget::Grid,
        HelpTarget::HelpScreen,
        HelpTarget::Tutorial,
        HelpTarget::Visualizer,
        HelpTarget::FileOpen,
        HelpTarget::FileSave,
        HelpTarget::FileSaveProject,
        HelpTarget::FileExportWav,
        HelpTarget::FileExportPatternWav,
        HelpTarget::FileExportMod,
        HelpTarget::FileExportMidi,
        HelpTarget::FileImport,
        HelpTarget::FxAssist,
        HelpTarget::PatternTools,
        HelpTarget::SoundLab,
        HelpTarget::WavExport,
        HelpTarget::LanePicker,
        HelpTarget::SongInfo,
        HelpTarget::SongList,
        HelpTarget::ImportNotes,
        HelpTarget::AudioMonitor,
        HelpTarget::AudioDevices,
        HelpTarget::AudioRecord,
        HelpTarget::SampleRender,
        HelpTarget::MidiExport,
        HelpTarget::MixAnalysis,
        HelpTarget::MasterFx,
        HelpTarget::Routing,
        HelpTarget::Confirm,
        HelpTarget::Prompt,
        HelpTarget::Message,
    ];

    pub fn for_screen(screen: Screen) -> HelpTarget {
        match screen {
            Screen::Pattern => HelpTarget::Pattern,
            Screen::Instrument => HelpTarget::Instrument,
            Screen::Sample => HelpTarget::Sample,
            Screen::Orders => HelpTarget::Orders,
            Screen::Arranger => HelpTarget::Arranger,
            Screen::Jam => HelpTarget::Jam,
            Screen::Grid => HelpTarget::Grid,
            Screen::Help => HelpTarget::HelpScreen,
            Screen::Tutorial => HelpTarget::Tutorial,
            Screen::Visualizer => HelpTarget::Visualizer,
        }
    }

    pub fn for_dialog(dialog: &Dialog) -> HelpTarget {
        match dialog {
            Dialog::File(st) => match st.mode {
                FileMode::OpenModule | FileMode::ImportSid => HelpTarget::FileOpen,
                FileMode::SaveModule => HelpTarget::FileSave,
                FileMode::SaveProject => HelpTarget::FileSaveProject,
                FileMode::ExportWav => HelpTarget::FileExportWav,
                FileMode::ExportPatternWav => HelpTarget::FileExportPatternWav,
                FileMode::ExportMod => HelpTarget::FileExportMod,
                FileMode::ExportMidi => HelpTarget::FileExportMidi,
                FileMode::ImportSample => HelpTarget::FileImport,
            },
            Dialog::Confirm { .. } => HelpTarget::Confirm,
            Dialog::CloseConfirm { .. } => HelpTarget::Confirm,
            Dialog::DropImport { .. } => HelpTarget::Confirm,
            Dialog::Message { .. } => HelpTarget::Message,
            Dialog::Prompt { .. } => HelpTarget::Prompt,
            Dialog::FxAssist(_) => HelpTarget::FxAssist,
            Dialog::PatternTools(_) => HelpTarget::PatternTools,
            Dialog::SoundLab(_) => HelpTarget::SoundLab,
            Dialog::WavExport => HelpTarget::WavExport,
            Dialog::LanePicker(_) => HelpTarget::LanePicker,
            Dialog::SongList(_) => HelpTarget::SongList,
            Dialog::GridInstrument(_) | Dialog::GridGen(_) => HelpTarget::Grid,
            Dialog::AddInstrument | Dialog::NewLayerType | Dialog::StarterLayerPicker(_) => {
                HelpTarget::Instrument
            }
            Dialog::ImportNotes(_) => HelpTarget::ImportNotes,
            Dialog::SongInfo => HelpTarget::SongInfo,
            Dialog::AudioMonitor => HelpTarget::AudioMonitor,
            Dialog::AudioDevices(_) => HelpTarget::AudioDevices,
            Dialog::AudioRecord(_) => HelpTarget::AudioRecord,
            Dialog::SampleRender(_) => HelpTarget::SampleRender,
            Dialog::MidiExport(_) => HelpTarget::MidiExport,
            Dialog::MixAnalysis(_) => HelpTarget::MixAnalysis,
            Dialog::MasterFx => HelpTarget::MasterFx,
            Dialog::Routing(_) => HelpTarget::Routing,
            Dialog::ScaleEditor(_) => HelpTarget::Jam,
            Dialog::Welcome => HelpTarget::HelpScreen,
            Dialog::AiAssist => HelpTarget::HelpScreen,
        }
    }

    pub fn is_dialog(self) -> bool {
        !Self::SCREEN_TOPICS.contains(&self)
    }
}

/// State of the help overlay; the underlying screen/dialog stays untouched.
#[derive(Clone, Debug)]
pub struct ContextHelpState {
    pub target: HelpTarget,
    /// If help was opened over a dialog, keep that topic in the topic cycle.
    pub dialog_topic: Option<HelpTarget>,
    /// The top-level tab/screen underneath the help (even when a dialog opened
    /// it) so help can always show which tab the user came from.
    pub origin_topic: HelpTarget,
    /// When set, the overlay shows the deeper detail page for this item index
    /// of the current topic instead of the screen-map overview.
    pub detail_item: Option<usize>,
    /// When true, the overlay displays the full two-column cheat-sheet manual
    /// in place so Esc/BACK returns directly to the contextual help view.
    pub full_manual: bool,
}

impl ContextHelpState {
    pub fn new(target: HelpTarget) -> Self {
        Self {
            target,
            dialog_topic: if target.is_dialog() {
                Some(target)
            } else {
                None
            },
            origin_topic: target,
            detail_item: None,
            full_manual: false,
        }
    }

    pub fn nav_label(&self) -> String {
        if self.full_manual {
            return "FULL MANUAL".to_string();
        }
        if let Some(idx) = self.detail_item {
            let total = topic(self.target).items.len();
            return format!("DETAIL {:02}/{:02}", (idx + 1).min(total), total);
        }
        format!(
            "TOPIC {:02}/{:02}",
            self.position() + 1,
            self.total_topics()
        )
    }

    fn total_topics(&self) -> usize {
        HelpTarget::SCREEN_TOPICS.len() + usize::from(self.dialog_topic.is_some())
    }

    fn position(&self) -> usize {
        if self.dialog_topic == Some(self.target) {
            HelpTarget::SCREEN_TOPICS.len()
        } else {
            HelpTarget::SCREEN_TOPICS
                .iter()
                .position(|&t| t == self.target)
                .unwrap_or(0)
        }
    }

    /// Step forward/back through the screen topics (plus the dialog topic when
    /// help was opened over a dialog).
    pub fn step(&mut self, delta: i32) {
        let total = self.total_topics() as i32;
        let pos = (self.position() as i32 + delta).rem_euclid(total) as usize;
        self.target = if pos < HelpTarget::SCREEN_TOPICS.len() {
            HelpTarget::SCREEN_TOPICS[pos]
        } else {
            self.dialog_topic.unwrap_or(HelpTarget::Pattern)
        };
        self.detail_item = None;
        self.full_manual = false;
    }

    /// Open the deeper detail page for item `idx` of the current topic.
    pub fn open_item(&mut self, idx: usize) -> bool {
        let count = topic(self.target).items.len();
        if idx < count {
            self.detail_item = Some(idx);
            self.full_manual = false;
            true
        } else {
            false
        }
    }

    /// Return from the full manual or a detail page to the topic overview.
    /// Returns false when already on the overview.
    pub fn back(&mut self) -> bool {
        if self.full_manual {
            self.full_manual = false;
            return true;
        }
        self.detail_item.take().is_some()
    }

    /// Move between related items while on a detail page (wraps).
    pub fn step_item(&mut self, delta: i32) -> bool {
        let Some(idx) = self.detail_item else {
            return false;
        };
        let count = topic(self.target).items.len();
        if count == 0 {
            return false;
        }
        self.detail_item = Some((idx as i32 + delta).rem_euclid(count as i32) as usize);
        true
    }

    /// Return from a dialog/detail view to the active tab's topic.
    pub fn jump_to_origin(&mut self) {
        self.target = self.origin_topic;
        self.detail_item = None;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Header,
    Panel,
    Accent,
    Sidebar,
    Status,
    Danger,
    Good,
    Muted,
}

#[derive(Clone, Copy, Debug)]
pub struct HelpBlock {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub label: &'static str,
    pub tone: Tone,
}

#[derive(Clone, Copy, Debug)]
pub struct HelpItem {
    pub title: &'static str,
    pub text: &'static str,
}

/// Deeper explanation shown when a user clicks a map pin or legend entry.
#[derive(Clone, Copy, Debug)]
pub struct HelpDetail {
    /// Extra explanation beyond the short legend text.
    pub body: &'static str,
    /// Plain-language steps for using this area.
    pub steps: &'static [&'static str],
    /// Short reminder shown at the bottom of the detail page.
    pub tip: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct HelpKey {
    pub keys: &'static str,
    pub desc: &'static str,
}

#[derive(Clone, Copy)]
pub struct HelpTopic {
    pub title: &'static str,
    pub tagline: &'static str,
    pub summary: &'static str,
    pub blocks: &'static [HelpBlock],
    pub items: &'static [HelpItem],
    pub keys: &'static [HelpKey],
}

const fn b(x: f32, y: f32, w: f32, h: f32, label: &'static str, tone: Tone) -> HelpBlock {
    HelpBlock {
        x,
        y,
        w,
        h,
        label,
        tone,
    }
}

const fn i(title: &'static str, text: &'static str) -> HelpItem {
    HelpItem { title, text }
}

const fn k(keys: &'static str, desc: &'static str) -> HelpKey {
    HelpKey { keys, desc }
}

// ---------------------------------------------------------------------------
// Screen topics
// ---------------------------------------------------------------------------

static PATTERN_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.11, "TOP BAR / TRANSPORT", Tone::Header),
    b(0.00, 0.11, 0.715, 0.19, "DECK: INST + MODULE", Tone::Panel),
    b(
        0.00,
        0.30,
        0.715,
        0.08,
        "TABS: F2-F4 F12 ARRANGER JAM",
        Tone::Accent,
    ),
    b(
        0.00,
        0.38,
        0.715,
        0.42,
        "ROWS x CHANNELS x COLUMNS",
        Tone::Panel,
    ),
    b(
        0.00,
        0.80,
        0.715,
        0.10,
        "PATTERN TOOLBAR + CH BAR",
        Tone::Accent,
    ),
    b(0.715, 0.11, 0.285, 0.25, "INSTRUMENTS", Tone::Sidebar),
    b(0.715, 0.36, 0.285, 0.34, "MIXER + MSTR", Tone::Sidebar),
    b(0.715, 0.70, 0.285, 0.18, "INSPECTOR", Tone::Sidebar),
    b(0.00, 0.90, 0.715, 0.10, "STATUS BAR", Tone::Status),
];
static PATTERN_ITEMS: &[HelpItem] = &[
    i("Top bar / transport", "F5-F8, P pause, REC; RESCAN MIDI, PAT WAV; THEME dropdown; ? F1 help; title click = song actions + folder."),
    i("Deck", "Instrument/sample, waveform, order list (+ - N P- P+ buttons); pattern, speed, BPM, global volume, engine, scope. Double-click order to jump while playing."),
    i("Tabs / PAT picker", "Editors: F2 Pattern, F3 Inst, F4 GRID, F12 Orders, ARRANGER, JAM. PAT xx v picker: +NEW/DEL, Space marks."),
    i("Pattern grid", "Rows x channels (8 visible); follow band. Amber=EDIT, red=REC. Click or move cursor Up/Down for note+FX preview; drag cells/rows for a selection (Loop?+F5 loops; PLAY SEL/right-click loops and arms Loop?); header selects track."),
    i("Toolbar & channel bar", "TOOLS, STEP, WRAP, CP, CHORD, EDIT, PLAY SEL; bar scrolls channels (REC top bar, UNDO/REDO Inspector)."),
    i("Sidebar Instruments", "All 128 slots with names/sample counts; click/wheel selects; + adds (audio/kits), - removes (confirm)."),
    i("Sidebar Mixer", "VOL/PAN/WID strips (0-200 / pan 0-255 / width 0-200), VU, M mute, S solo; MSTR + FX. AUDIO: DSP/peak/limiter."),
    i("Inspector", "Live state, selection, clipboard, follow, tools and UNDO/REDO buttons with counts."),
    i("Status bar", "Hints/messages on the left; octave, channel, instrument, edit step, EDIT/REC and copy scope on the right."),
];
static PATTERN_KEYS: &[HelpKey] = &[
    k("Space/Shift+Spc", "Play-pause / restart; F5-F8"),
    k("Ctrl+Space/R", "EDIT toggle / live REC"),
    k("P / Esc", "Pause-resume / stop"),
    k("Ctrl+F", "Follow ON/OFF (scroll pauses)"),
    k("Arrows / Tab", "Move cell / channel"),
    k("Ctrl+1-9/0", "Edit step rows (0 = stay)"),
    k("Shift+Arrows", "Select block / drag mouse"),
    k("Enter", "FX Assist on current cell"),
    k("Ctrl+Z / Y", "Undo / redo (Shift+Z redo)"),
];

static PATTERN_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "The top bar is global: PLAY/PTN/STOP, EDIT/REC indicators, MIDI rescan, PAT WAV, colour THEME and ? F1 are available from every editor. Clicking the song title opens the song/folder actions dialog. F1 opens help for the active tab (or dialog), and closing help returns you to the same pattern position.",
        steps: &[
            "Space plays/pauses, Shift+Space restarts the pattern from row 0; F5-F8 play song/pattern/cursor/stop.",
            "Use P or Pause to pause/resume in place.",
            "Click THEME for the theme dropdown, or press Ctrl+Shift+T to cycle palettes.",
            "Click ? F1 or press F1 for help on the current tab.",
        ],
        tip: "The status bar right side shows octave, channel, instrument, edit step and EDIT/REC mode.",
    },
    HelpDetail {
        body: "The deck summarises the selected instrument/sample, current pattern and order, speed, BPM, global volume, period engine and oscilloscope. The expanded ORDER panel uses the full right side as a compact Arranger lane grid: each line shows the order number and per-channel cells (Pxx primary, *Pxx override, OFF) with a horizontal scrollbar for wide modules. Left-click a lane cell to increase its pattern number; right-click to decrease it (undoable). Order buttons (+ - N P- P+) edit the order list; wheel steps orders; double-clicking an order while playing jumps to it (Song mode).",
        steps: &[
            "Use the deck order buttons or F12 Orders to edit the sequence.",
            "Click the engine badge (XM-LIN / PT-AMI) to switch period behaviour.",
            "Click the SCOPE box to flip the deck waveform to a mini spectrum.",
        ],
        tip: "Deck order preview and transport reflect the active pattern; editing still happens in the tabs.",
    },
    HelpDetail {
        body: "Tabs choose the active editor; the highlighted tab is what F1 explains. Keyboard shortcuts: F2 Pattern, F3 Instrument, F4 GRID (also Ctrl+Shift+B), F12 Orders, Ctrl+Shift+M Arranger, Ctrl+J Jam, Ctrl+K Visualizer and F1 help. Switching screens stops transient click/sample audition previews while active song or selection-loop playback keeps running.",
        steps: &[
            "Click a tab or use its keyboard shortcut to switch editors.",
            "Press F1 to get help for the tab you just opened.",
            "Use PgUp/PgDn or the mouse wheel inside help to browse topics.",
        ],
        tip: "A dialog open over a tab takes F1 priority for its own help; TAB HELP returns to the tab guide.",
    },
    HelpDetail {
        body: "Rows are time, columns are channels (8 visible; scroll horizontally). Space toggles play/pause; Shift+Space restarts the current pattern from row 0; Ctrl+Space toggles EDIT for step entry; REC live-records while playing. Stopped/paused: click a cell or move Up/Down to preview note+FX (only that channel, row held, auto-stops). Drag cells to select a block (edges auto-scroll), or drag row numbers to select whole lines across channels: the selection is framed with a Loop? checkbox plus down/up transpose buttons (scale steps while LOCK is on, else semitones; Shift+click transposes whole octaves); tick Loop?, then F5 or Space loop-previews selected rows/channels (row lines play all channels). Click a channel header for its track; right-click or PLAY SEL loops the selection and automatically arms Loop?. Playback follows with centered smooth scrolling and dimmed neighbouring patterns.",
        steps: &[
            "Space play/pause; Shift+Space restarts pattern from row 0; F5 plays from start; Ctrl+Space toggles EDIT; arrows/Tab move and enter notes/hex.",
            "Click or move cursor Up/Down while stopped/paused to audition note+FX; playback never interrupts.",
            "Drag cells or row numbers (whole lines, all channels), or hold Shift+arrows, to select; Delete clears it.",
            "Tick Loop? on the frame and press F5 to hear selected rows/channels looped (all channels for row lines).",
            "Right-click / PLAY SEL loops the selection and arms Loop?; click a channel header to select that track.",
            "Press Enter on a cell to open FX Assist (or Shift+Enter for FX Assist next).",
        ],
        tip: "EDIT/STEP live in the toolbar; Ctrl+F pauses or resumes playback follow.",
    },
    HelpDetail {
        body: "The toolbar groups editing commands: TOOLS (Pattern Tools), STEP (edit-step rows), WRAP (auto-advance to next pattern), CP (copy scope), CHORD + chord type, EDIT/JAZZ (Ctrl+Space), PLAY SEL and the selection size readout. REC lives in the top bar; UNDO/REDO live in the Inspector footer. The channel bar below scrolls channels and selects them; the channel cursor is shared with Orders, Arranger and GRID. For ChipTune/SID voices, effect Yxx sets pulse width and Zxx sets filter cutoff (FX Assist SID category); they are live/.loomtrak automation and bake to the patch in XM/MOD exports.",
        steps: &[
            "Click PLAY SEL to loop the selected rows/channels (arms Loop? too).",
            "Tick Loop? on the selection frame, then press F5 to loop-preview that block with other channels filtered out.",
            "Use Ctrl+1-9/0 to change edit step without opening a menu.",
            "Click the chord type (e.g. MAJOR) for a drop-up menu; Ctrl+Shift+H cycles.",
            "Use UNDO/REDO or Ctrl+Z/Ctrl+Y for any pattern edit.",
        ],
        tip: "CP sets copy scope (all / note+instrument / note only) for track copy and paste operations.",
    },
    HelpDetail {
        body: "The INSTRUMENTS sidebar lists all 128 slots with names and sample counts. Click/wheel scrolls and selects; click a row to preview (or open its editor), double-click to rename, Shift-click a range, Ctrl-click to cherry-pick multiple rows, and press Del (with list focus) or - to remove all selected instruments after one confirmation. + adds blank/audio/Starter Kit/drum-kit instruments; collapsible groups organise slots (drag rows between groups or onto headers) and stay saved in .loomtrak projects.",
        steps: &[
            "Click an instrument row to select it; click again or use the Instrument tab to edit.",
            "Double-click a row or group to rename it.",
            "Press Ctrl+Up/Ctrl+Down to step instruments; use +/- to manage slots.",
            "Use Ctrl+G on a selected range to create collapsible instrument groups.",
        ],
        tip: "Sidebar instrument selection also sets which instrument new Pattern notes and GRID paint use.",
    },
    HelpDetail {
        body: "The MIXER sidebar shows per-channel faders (0-200%), VU meters, mute (M) and solo (S), plus the MSTR master strip (default 100%; boost up to 200%). The AUDIO strip shows DSP load, pre-limiter peak and limiter/clip counters and opens the Audio Monitor & Limiter dialog.",
        steps: &[
            "Drag a channel or MSTR bar to change volume, pan/balance or stereo width.",
            "Click M or S to mute or solo; click a value to reset the active strip parameter.",
            "Click VOL/PAN/WID in the header to switch what the channel rows edit.",
            "Click AUDIO for limiter status, ceiling presets and counters.",
        ],
        tip: "Mixer levels, pan and width apply to playback and GUI WAV exports.",
    },
    HelpDetail {
        body: "The INSPECTOR shows live state, pattern/channel/selection details, clipboard, playback follow, tool settings and UNDO/REDO buttons with stack counts. Short tips rotate below; it is the quickest place to verify what a shortcut or edit changed.",
        steps: &[
            "Click UNDO or REDO (or press Ctrl+Z/Ctrl+Y) and read the action label.",
            "Check the selection/clipboard lines before pasting or transforming.",
            "Use the Inspector's follow indicator to see when follow is paused.",
        ],
        tip: "Inspector state reflects the current screen and is read-only except for the undo/redo controls.",
    },
    HelpDetail {
        body: "The status bar explains context shortcuts on the left and shows active context on the right (octave, channel, instrument, edit step, EDIT/REC and copy scope). Recent action confirmations, hints and errors appear here; they fade after a few seconds.",
        steps: &[
            "Read the left hint for the current screen's mouse and key controls.",
            "Check the right side for the active octave/channel/instrument before entering notes.",
            "Watch messages after actions for errors or undo labels.",
        ],
        tip: "If a key does nothing, check that the right mode (EDIT vs REC, or dialog focus) is active in the status bar.",
    },
];

static INSTRUMENT_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.22,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.23, 0.42, 0.11, "INS HEADER+FLAGS", Tone::Accent),
    b(0.00, 0.35, 0.42, 0.23, "ENVELOPE GRAPH", Tone::Panel),
    b(0.00, 0.59, 0.42, 0.11, "ENV FIELDS + VIB", Tone::Panel),
    b(0.00, 0.71, 0.42, 0.14, "SAMPLE MAP 96", Tone::Panel),
    b(0.44, 0.23, 0.22, 0.40, "LAYERS", Tone::Panel),
    b(0.44, 0.64, 0.22, 0.21, "PROPS", Tone::Panel),
    b(0.00, 0.85, 0.715, 0.08, "SAMPLE PREVIEW", Tone::Accent),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
static INSTRUMENT_ITEMS: &[HelpItem] = &[
    i("Top bar / deck / tabs", "Tabs/deck/F1; F3 Layers; F4 GRID; double-click a layer to edit."),
    i("Instrument header", "INS xx/80 number, < > prev/next buttons, name + Rename; VOL/PAN edit envelope; ON/SUS/LOOP flags."),
    i("Envelope graph", "Click to add a point (max 12), drag to move, click to select; Delete or right-click deletes. S marks sustain."),
    i("Fields & vibrato", "SUS/LPS/LPE/fadeout numeric fields; VIB waveform, sweep, depth, rate. Click a field to type digits."),
    i("Sample map", "96-note map: click cycles, drag paints selected sample, MAP ALL assigns all. Yellow = selected sample."),
    i("Layer list & actions", "16 mixed layers (audio/Synth/Drum/FX/SID/LOOM3): click preview, double-click edit, New type chooser, Starter Kit adds a kit layer, Import/Delete/Name."),
    i("Layer properties", "Selected layer volume, finetune, panning, relative note, loop mode, start/length and 8/16-bit storage."),
    i("Sample preview", "Preview: LMB click/drag moves playhead; Space plays/pauses; EDIT/Enter edits layer."),
    i("Sidebar", "Instruments: click preview, Shift range, Ctrl cherry-pick, Del removes, Ctrl+G groups; +/-, drop audio."),
    i("Status bar", "Context hints and messages; right side shows instrument/sample counts and active envelope."),
];
static INSTRUMENT_KEYS: &[HelpKey] = &[
    k("F3 / F4", "Instrument / GRID"),
    k("Piano keys", "Preview selected instrument"),
    k("Click graph", "Add / drag envelope points"),
    k("Del / R-click", "Env point / remove instrument"),
    k("Shift+V / P", "Envelope Vol / Pan"),
    k("Shift+E/S/L", "Toggle ON / SUS / LOOP"),
    k("Ctrl+I", "Import audio"),
    k("Ctrl+Up/Down", "Prev / next instrument"),
    k("Space / Enter", "Play-pause / edit layer"),
];

static INSTRUMENT_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "Instrument shares the top bar, deck, tabs and sidebar with every editor. F1 explains the active tab or dialog; the deck shows the selected instrument/sample and transport, and the Instrument and Sample tabs flip between envelope/map editing and waveform editing.",
        steps: &[
            "Select an instrument in the sidebar or with Ctrl+Up/Ctrl+Down.",
            "Use F3 Layers for envelopes/maps; double-click an audio layer for waveform edits (F3 returns). F4 opens GRID.",
            "Press F1/Esc to close help and return to the same instrument state.",
        ],
        tip: "Clicking an instrument row previews it; F1 never modifies the instrument.",
    },
    HelpDetail {
        body: "The header shows the instrument number/name and a Rename button. VOL and PAN choose which envelope the graph edits, while ON, SUS and LOOP toggle envelope/loop flags. Instrument names persist in projects and export with XM/MOD as supported.",
        steps: &[
            "Click Rename or press the rename shortcut to edit the instrument name.",
            "Choose VOL or PAN before editing envelope points and flags.",
            "Use ON / SUS / LOOP to enable or disable envelope and loop behaviour.",
        ],
        tip: "Flags apply to the selected envelope where relevant; changes are undoable.",
    },
    HelpDetail {
        body: "The envelope graph plots the active volume or pan envelope over ticks. Click empty space to add a point (up to 12), drag a point to move it, and click a point to select it. Delete or right-click removes a point when the envelope has more than two points; the S marker identifies the sustain point.",
        steps: &[
            "Select VOL or PAN, then click the graph to add points.",
            "Drag points to shape time/level; click to select before deleting.",
            "Press Delete or right-click a point to remove it; Esc cancels dragging.",
        ],
        tip: "Envelope edits update the current instrument immediately and are undoable.",
    },
    HelpDetail {
        body: "The fields below the envelope set sustain, loop start/end and fadeout, while the vibrato row sets waveform, sweep, depth and rate. Click a numeric field and type digits; the active field is highlighted and edits clamp to valid ranges.",
        steps: &[
            "Click a SUS/LPS/LPE/fadeout field and type a value.",
            "Choose the vibrato waveform and tune sweep, depth and rate.",
            "Press Enter to confirm typing or Esc to cancel before switching fields.",
        ],
        tip: "Vibrato parameters affect note playback on instruments using the XM engine.",
    },
    HelpDetail {
        body: "The 96-note sample map assigns a sample to every note of the instrument. Click a cell to cycle its sample, drag to paint the selected sample across a range, or press MAP ALL to assign the current sample to all 96 notes. The yellow highlight marks the selected sample in the map.",
        steps: &[
            "Select a sample in the sample list first.",
            "Click or drag notes in the map to assign it; click cycles sample slots.",
            "Use MAP ALL to map the selected sample across all notes.",
        ],
        tip: "The map is saved in .loomtrak projects and converted to XM instrument note/sample mappings on export.",
    },
    HelpDetail {
        body: "The LAYERS list holds up to 16 mixed sound layers per instrument (audio samples, Synth/Drum/FX generators, live SID patches and live Loom3 acid bass). Click a row to select/preview; double-click to open its editor — generator/SID/Loom3 layers open Sound Lab, audio layers open the sample child editor (Back/F3 returns). New opens the layer type chooser (Synth/Drum/FX/SID/LOOM3); Import adds audio layers.",
        steps: &[
            "Click a sample row to select it; Space previews the selected sample.",
            "Use Import for audio, New for Synth/Drum/FX/SID, or Starter Kit to pick a kit sound as a layer; Delete removes it (confirmation).",
            "Duplicate instruments/layers or use Starter Kit to add a chosen kit sound as a new layer.",
        ],
        tip: "Deleting a layer asks for confirmation; adding a Starter Kit layer is undoable.",
    },
    HelpDetail {
        body: "Sample properties show the selected sample's volume, finetune, panning, relative note, loop mode, loop start/length and bit depth (8/16-bit). Click a numeric or cycle field to edit it; values clamp to tracker ranges and affect playback/export.",
        steps: &[
            "Select the sample you want to tune in the sample list.",
            "Click a property field and type digits or cycle loop mode/bit depth.",
            "Preview with piano keys or Space to hear the result.",
        ],
        tip: "Changing storage bits is destructive only when applied; edits remain undoable in the session.",
    },
    HelpDetail {
        body: "The sample preview strip draws the selected waveform, loop shade and yellow playhead. LMB click or drag moves the playhead (seeking live while playing, otherwise moving the paused needle). Space or PLAY toggles play/pause from the playhead; pausing leaves it in place and Space resumes there. EDIT [Enter] or double-clicking the layer opens its editor (audio -> Sample editor with Record/Render/Trim/Slice; generated/SID -> Sound Lab). Piano keys audition the sample.",
        steps: &[
            "Click or drag the waveform with LMB to move the playhead.",
            "Press Space or click PLAY/PAUSE to play or pause at the playhead.",
            "Click EDIT [Enter] or double-click the layer row to open its editor.",
            "Use piano keys to audition pitches; release to stop.",
        ],
        tip: "Preview audio uses the selected instrument/sample and mixer levels; switching tabs stops it.",
    },
    HelpDetail {
        body: "The sidebar remains live while Instrument is open: INSTRUMENTS switches/previews instruments and groups, MIXER adjusts channel/master levels with mute/solo, and INSPECTOR shows instrument state and undo/redo. Drop audio files from Finder/File Explorer onto the window to add them as new instruments. Shift-click selects a range; Ctrl-click cherry-picks rows; Ctrl+G groups a contiguous selection. Press Del with the list focused (or on F3 with no envelope point selected) or click - to remove all selected instruments after one confirmation (one undo step).",
        steps: &[
            "Click another instrument row to switch editing targets.",
            "Use +/- , Del (focused list) or Ctrl+G for instrument actions.",
            "Drop audio files/folders onto the window to create instruments.",
            "Adjust mixer levels or open AUDIO for limiter settings during editing.",
        ],
        tip: "Sidebar selection also determines which instrument receives new Pattern notes.",
    },
    HelpDetail {
        body: "The status bar shows keyboard/mouse hints and recent action messages; the right side reports instrument and sample counts and the active envelope. Confirmations such as sample edits or undo labels appear here.",
        steps: &[
            "Read the left hints for envelope and sample-map controls.",
            "Check the right side for the active instrument/sample and envelope.",
        ],
        tip: "The Inspector holds persistent state when the status message fades.",
    },
];

static SAMPLE_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.20,
        "SAMPLE HEADER (REC/RENDER)",
        Tone::Header,
    ),
    b(
        0.00,
        0.21,
        0.715,
        0.31,
        "WAVEFORM + LOOP/SEL LANES",
        Tone::Panel,
    ),
    b(
        0.00,
        0.53,
        0.715,
        0.12,
        "EDIT OPS (NORM/TRIM/SLICE/LOOP)",
        Tone::Accent,
    ),
    b(
        0.00,
        0.715,
        0.715,
        0.12,
        "PROPS: VOL/FINE/PAN/BITS",
        Tone::Panel,
    ),
    b(
        0.00,
        0.79,
        0.715,
        0.13,
        "STATS: LEN/PEAK/RMS/SEL",
        Tone::Panel,
    ),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
static SAMPLE_ITEMS: &[HelpItem] = &[
    i("Sample header", "BACK [F3], PLAY/PAUSE [Space], Record (mic/line-in), Render (bounce pattern/channel/song), Starter Kit; Name, < >, Import, New, Delete."),
    i("Waveform & lanes", "Top lane sets loop range by dragging; middle lane shows selection; drag waveform to select. Delete clears."),
    i("Edit operations", "Normalize, Reverse, Crop, Silence, Fade In/Out, Amp +/-, LoopSel/LoopOff, Trim (auto silence) and Slice (transients to a new instrument), plus stereo tools."),
    i("Sample parameters", "Name, Volume, Finetune, Panning, Relative Note, Loop mode and 8/16-bit Bits. Click a field and type digits."),
    i("Stats strip", "Frames, duration at C-4, peak/RMS/DC, zero crossings, loop details and selection percentage."),
    i("Sidebar", "Instruments, Mixer faders/M/S/MSTR and Inspector with Undo/Redo; help overlays without losing edits."),
    i("Status bar", "Live playhead on waveform; Space/PLAY previews selected sample; piano keys audition; loop/sel stats."),
];
static SAMPLE_KEYS: &[HelpKey] = &[
    k("Left / Right", "Previous / next sample"),
    k("Tab", "Next sample (or field)"),
    k("Delete", "Clear waveform selection"),
    k("Mouse drag", "Select range / drag loop lane"),
    k("Piano keys", "Preview selected sample"),
    k("Space", "Play / stop sample preview"),
    k("Ctrl+I", "Import audio"),
    k("F3 / F4", "Instrument / GRID"),
    k("Ctrl+Z / Y", "Undo / redo any edit"),
];

static SAMPLE_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "The sample child editor header exposes BACK [F3], PLAY/PAUSE (Space) preview, Record (capture mic/line-in), Render (bounce pattern/channel/song to a sample), Starter Kit (adds a kit sound as a layer), Rename, previous/next sample, Import, New and Delete. The layer number and waveform below update with the selection.",
        steps: &[
            "Choose a sample in the sample list or with Left/Right.",
            "Press Space or click PLAY/PAUSE to audition it; Space pauses at the playhead and resumes from it.",
            "Use Record/Render to capture or resample audio, or Import / F3 New for files and generators.",
        ],
        tip: "Select an instrument first in the sidebar/instrument tab; sample actions target that instrument.",
    },
    HelpDetail {
        body: "The top lane sets the loop range by dragging; the middle lane shows the current selection and the waveform is draggable to select a range. Delete clears the selection. Loop and selection markers update the stats and enable the edit operations below.",
        steps: &[
            "Drag across the waveform to select frames.",
            "Drag in the loop lane to set loop start/end.",
            "Press Delete to clear the selection; use LoopSel/LoopOff buttons for loop edits.",
        ],
        tip: "A selection restricts Normalize/Fade/Crop/Silence/Amp operations to the chosen range.",
    },
    HelpDetail {
        body: "Edit operations transform the selected sample (or the whole sample when no range is selected): Normalize, Reverse, Crop, Silence, Fade In/Out, Amp +/-, LoopSel/LoopOff, Trim (auto-remove leading/trailing silence) and Slice (split at detected transients into a new instrument mapped from C-4), plus stereo Mono/Swap/To M/S/To L/R/Narrow/Widen. Each is one undoable sample edit.",
        steps: &[
            "Select a range or leave none for the whole sample.",
            "Click an edit button (Normalize, Reverse, Crop, Silence, Fade, Amp, Trim, Slice).",
            "Slice reads the selection when present; each slice keeps the source speed via relative note.",
            "Use Undo/Ctrl+Z if the result is not what you wanted.",
        ],
        tip: "LoopSel sets the loop from the selection; LoopOff disables looping; Trim and Slice keep stereo channels intact.",
    },
    HelpDetail {
        body: "Sample parameters include Name, Volume, Finetune, Panning, Relative Note, Loop mode and 8/16-bit storage. Click a field and type digits or cycle choices; values apply to playback, preview and export and are clamped to valid tracker ranges.",
        steps: &[
            "Select the sample in the list.",
            "Click a numeric field and type a value; Enter confirms, Esc cancels.",
            "Toggle loop mode/bit depth with the field controls.",
        ],
        tip: "Relative note shifts playback pitch; Finetune fine-tunes it around C-4.",
    },
    HelpDetail {
        body: "The stats strip reports frame count, duration at C-4, peak/RMS/DC offset, zero crossings, loop details and selection percentage. It updates live as you edit, select or change loop properties.",
        steps: &[
            "Check duration and peak/RMS before exporting or normalizing.",
            "Select a range to see its percentage and verify the edit target.",
        ],
        tip: "Use the stats strip to spot silence, clipping or DC offset before pressing Normalize.",
    },
    HelpDetail {
        body: "The sidebar stays live on Sample: INSTRUMENTS switches/previews instruments, MIXER adjusts levels and mute/solo, and INSPECTOR shows sample context and undo/redo. F1 help sits above without losing waveform selection.",
        steps: &[
            "Switch instruments from the sidebar or with Ctrl+Up/Ctrl+Down.",
            "Adjust mixer levels while previewing with Space or piano keys.",
            "Use Ctrl+Z/Ctrl+Y or Inspector buttons to undo/redo sample edits.",
        ],
        tip: "Switching tabs stops any active preview sound.",
    },
    HelpDetail {
        body: "The status bar shows playhead/preview hints and recent edit messages. The waveform itself carries the moving playhead; the right side shows sample/loop/selection stats and active context.",
        steps: &[
            "Press Space to preview and watch the playhead on the waveform.",
            "Check the status line after edits for confirmation or errors.",
        ],
        tip: "Piano keys audition the current sample while the Sample tab is active.",
    },
];

static ORDERS_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.18,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.19, 0.32, 0.72, "PATTERN USAGE", Tone::Panel),
    b(0.34, 0.19, 0.32, 0.11, "NAME", Tone::Accent),
    b(0.34, 0.31, 0.32, 0.20, "TIMING/ENG", Tone::Panel),
    b(0.34, 0.52, 0.32, 0.12, "SONG ACTIONS", Tone::Accent),
    b(0.34, 0.65, 0.32, 0.15, "PAT + PLAY", Tone::Panel),
    b(0.34, 0.81, 0.32, 0.10, "EXPORT NOTES", Tone::Panel),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
static ORDERS_ITEMS: &[HelpItem] = &[
    i("Top bar / deck / tabs", "Transport, engine badge, tabs and deck ORDER mini-matrix; F12 opens this Song screen. Click the song title for song actions and the folder picker."),
    i("Pattern usage list", "Every pattern in the module with row/event counts and effective lane usage (xN or unused). Double-click to open in F2 PATTERN."),
    i("Name", "Song name and Rename Module button. XM/MOD store 20 chars; .loomtrak projects keep the full name."),
    i("Timing & engine", "Channels/Speed/BPM/Restart steppers; click the engine button (or top badge) to switch XM linear / PT Amiga."),
    i("Song actions", "Arranger edits lanes; New Pat adds a pattern; Info opens Song Info; MIDI, ANALYZE and ROUTE open MIDI export, Mix Analysis and Routing; Exp MOD/WAV/Pat WAV export."),
    i("Pattern + transport", "Order pattern assigns Pxx to the selected slot; Pattern rows changes by 4; Play Song/Pattern/From Cursor."),
    i("Engine & export notes", "Slot/order arranging lives in ARRANGER; MOD export: 4 ch, 31 smp, 64 rows, 8-bit; .loomtrak keeps lanes, FX & groups."),
    i("Sidebar", "Orders stay in the deck list and this F12 screen; sidebar shows Instruments, Mixer faders/M/S/MSTR and Inspector."),
    i("Status bar", "Hints and recent messages; right side shows selected order/pattern information."),
];
static ORDERS_KEYS: &[HelpKey] = &[
    k("Up / Down", "Select order (wraps)"),
    k("PgUp / PgDn", "Page orders"),
    k("Home / End", "First / last order"),
    k("Left / Right", "Previous / next pattern"),
    k("Insert/Delete", "Add / remove order"),
    k("Ctrl+Up/Down", "Move order earlier/later"),
    k("Space", "Play song / stop"),
    k("F5 / F6 / F7", "Song / pattern / from cursor"),
    k("Ctrl+M", "Export ProTracker MOD"),
];

static ORDERS_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "Orders shares the top bar, deck, tabs and sidebar with every screen. F12 opens this tab from anywhere; F1 explains whichever tab or dialog you are currently on. Clicking the song title opens song actions (new/open/save/project/export) and the folder picker.",
        steps: &[
            "Press F12 or click F12 ORDERS to return to this screen.",
            "Use the top tabs or keyboard shortcuts to jump to another editor.",
            "Press F1/Esc to close help and return to Orders untouched.",
        ],
        tip: "The status bar and Inspector show the selected order and pattern.",
    },
    HelpDetail {
        body: "The order list is the song sequence: each slot shows its order number, pattern number, row count and event count. * marks the selected slot and > the playing slot. Click or use arrows/PgUp/PgDn to select; double-click while playing jumps to the slot in Song mode (or loops/launches in Pattern/Jam mode).",
        steps: &[
            "Select a slot with arrows, PgUp/PgDn, Home/End or click.",
            "Double-click a slot while playing to jump to it.",
            "Press Insert to add a slot, Delete to remove, Ctrl+Up/Down to move it.",
        ],
        tip: "The order list is shared with the deck at the top of the screen and with Live Jam clips.",
    },
    HelpDetail {
        body: "The Name panel shows the song name and a Rename Module button. XM/MOD store up to 20 characters; native .loomtrak projects keep the full name. Use the module rename prompt or Song Info to edit metadata without touching the pattern data.",
        steps: &[
            "Click Rename Module (or use Song Info / the name field) to edit the song name.",
            "Press Enter to confirm or Esc to cancel the prompt.",
            "Use Song Info (I) for author/tracker and format details.",
        ],
        tip: "Renaming is undoable/recorded in status and does not alter the file until you save.",
    },
    HelpDetail {
        body: "Timing & engine controls the song header: Channels changes module channel count, Speed sets ticks per row, BPM sets tempo, Restart sets the loop-back order and Engine switches the period model (XM linear vs ProTracker Amiga). Changing channels can clamp or drop invalid GRID spans and arranger lanes; the engine choice affects playback/export timing.",
        steps: &[
            "Click the +/- steppers or press Left/Right on a selected field to adjust values.",
            "Click the engine button (or top badge) to toggle XM-LIN / PT-AMI.",
            "Check the status line for clamp warnings after changing channel count.",
        ],
        tip: "XM/MOD files load with the matching engine; switching is saved in .loomtrak projects.",
    },
    HelpDetail {
        body: "Order actions manage sequence length and export entry points: +Ord appends a slot, -Ord removes the selected slot, Up/Down reorder slots, New creates a pattern; MIDI exports song/pattern/selection; ANALYZE opens Mix Analysis; ROUTE opens channel sends, sidechain, buses, automation and macros; Exp MOD/WAV export. Each order edit is undoable; removing an order does not delete pattern data.",
        steps: &[
            "Press Insert / Ctrl+Delete for add/remove; Ctrl+Up/Down to move an order.",
            "Click New to create a fresh pattern for the selected slot.",
            "Use Exp MOD or Exp WAV for file export; use Song Info for summary details.",
        ],
        tip: "Removing orders leaves patterns in the module; you can reassign them with Order pattern.",
    },
    HelpDetail {
        body: "The pattern + transport panel assigns which Pxx pattern the selected order plays, adjusts pattern row count, and starts playback (Play Song, Play Pattern, Play From Cursor). Order pattern steppers wrap through existing patterns; Pattern rows changes the selected pattern's length in safe increments.",
        steps: &[
            "Select an order, then change Order pattern to point at another Pxx.",
            "Adjust Pattern rows to shorten/lengthen the pattern (GRID pages follow it).",
            "Use F5/F6/F7 or the transport buttons to play and stop.",
        ],
        tip: "Order pattern changes only the slot's primary pattern; Arranger lanes can override individual channels.",
    },
    HelpDetail {
        body: "Export notes explain the limits when writing ProTracker MOD or WAV: MOD uses 4 channels, 31 samples, 64-row patterns, 8-bit samples and reports unsupported effects/limits; WAV renders the live mixer to 44.1 kHz stereo. XM/MOD downmix stereo samples; XM keeps the full model.",
        steps: &[
            "Press Ctrl+M or click Exp MOD for a 4-channel MOD export.",
            "Press F11 or click Exp WAV for a WAV mixdown.",
            "Read the conversion notes/dialog warnings before confirming overwrite.",
        ],
        tip: "Arranger lane overrides are flattened on XM/MOD save; use .loomtrak projects to keep them editable.",
    },
    HelpDetail {
        body: "The sidebar stays live while Orders is open: INSTRUMENTS selects/previews sounds, MIXER adjusts per-channel and master levels with mute/solo, and INSPECTOR shows selected order/pattern context plus undo/redo. Playing audio continues while you inspect settings.",
        steps: &[
            "Click instrument rows to audition sounds or choose the editing slot.",
            "Adjust mixer faders/M/S, or click AUDIO for limiter diagnostics.",
            "Use the Inspector to confirm the selected order/pattern before edits.",
        ],
        tip: "Mixer and transport changes can be made during playback for auditioning arrangements.",
    },
    HelpDetail {
        body: "The status bar gives hints and recent messages; the right side shows selected order/pattern information. Confirmations from order edits, exports and timing changes appear here, and persistent details live in the Inspector.",
        steps: &[
            "Read status confirmations after adding/moving/removing orders.",
            "Check the right-side order readout before assigning patterns or exporting.",
        ],
        tip: "Status hints wrap to the current panel; the Inspector holds persistent order info.",
    },
];

static ARRANGER_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.19,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.20, 0.715, 0.10, "ARRANGER ACTIONS", Tone::Accent),
    b(
        0.00,
        0.31,
        0.715,
        0.55,
        "SLOTS x CHANNELS LANES",
        Tone::Panel,
    ),
    b(0.00, 0.87, 0.715, 0.06, "CH HEADER / BAR", Tone::Accent),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
static ARRANGER_ITEMS: &[HelpItem] = &[
    i("Top bar / deck / tabs", "Transport, song header, tabs and sidebar remain live while arranging; Ctrl+Shift+M opens the Arranger."),
    i("Arranger actions", "+New inserts a blank pattern slot; Dup clones the slot; Del removes; Up/Dn move; Copy/Cut/Paste copy full lanes; Pick edits a lane; To Pat bakes a slot; Save writes .loomtrak."),
    i("Arranger grid", "Row = song slot/order, column = channel. Pxx primary; *Pxx borrowed; OFF silenced. Double-click SLOT to play; right-click SLOT for menu; right scrollbar scrolls long songs."),
    i("Channel header/bar", "CHxx shows A/B/F/D route flags; ROUTE opens Routing for that channel, PAN opens the quick pan popup; < > arrows and thumb drag scroll channels."),
    i("Sidebar", "Instruments, Mixer faders/M/S/MSTR and Inspector stay available; F1 help sits above and preserves edits."),
    i("Status bar", "Hints and messages; inspector shows selected slot, primary pattern, current lane and store format."),
];
static ARRANGER_KEYS: &[HelpKey] = &[
    k("Up / Down", "Select slot"),
    k("Left / Right", "Select channel (Tab too)"),
    k("Enter / click", "Pick lane source"),
    k("Delete", "Reset cell to Primary"),
    k("O", "Silence lane (OFF)"),
    k("U", "Bake slot as new pattern"),
    k("Ins/Ctrl+Del", "Add / remove slot"),
    k("Ctrl+Up/Down", "Move slot"),
    k("Ctrl+Shift+S", "Save .loomtrak project"),
];

static ARRANGER_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "The top bar, deck, tabs and sidebar are shared by every editor and stay live while the Arranger is open. F1 opens help for the tab or dialog you are currently using; the overlay freezes editing until you close it and then returns you to the exact state underneath.",
        steps: &[
            "Use PLAY/PTN/STOP or F5/F6/F8 for transport while arranging.",
            "Switch editors with the top tabs or F2/F3/F4, F12, Ctrl+Shift+M and Ctrl+J; double-click a layer in F3 to edit it.",
            "Press F1 or Esc to close help without changing the song.",
        ],
        tip: "A dialog's ? button opens help for that dialog; TAB HELP jumps to the underlying tab's guide.",
    },
    HelpDetail {
        body: "+Slot inserts a new order slot after the selection (copying its lanes), -Slot removes it, Up/Down reorders slots, and Pick opens the Lane Source picker for the selected cell. TO PAT (U) is 'make unique': it combines the slot's primary pattern with every lane override and OFF lane into a new unique pattern, assigns that pattern to the slot and clears the slot's overrides. Save Proj writes the native .loomtrak project with the non-destructive matrix intact.",
        steps: &[
            "Select a lane and press Enter or click it to choose Primary, OFF or a borrowed pattern.",
            "To bake a slot: select it, check its lanes, then press U or click To Pat. The status line names the new Pxx pattern.",
            "To Pat is undoable with Ctrl+Z and needs a free pattern slot (limit 256).",
            "Use Save Proj / Ctrl+Shift+S instead when you want to keep the lane overrides editable later.",
        ],
        tip: "To Pat changes only the selected slot; with no overrides it still creates an independent copy of the primary pattern. XM/MOD export flattens lanes automatically, so To Pat is for editing the baked result in Pattern.",
    },
    HelpDetail {
        body: "Each row is a song slot (order) and each column is a channel lane. Pxx means the channel plays the slot's primary pattern (the pattern edited in Pattern and assigned to the slot's order); *Pxx borrows that channel column from another pattern; OFF silences the channel in this slot. The playing slot is highlighted red. Slot length follows the primary pattern: shorter sources read as empty rows and longer ones are clipped.",
        steps: &[
            "Choose a slot with Up/Down and a channel with Left/Right or Tab.",
            "Press Enter or click a cell to open the Lane Source picker for that cell.",
            "Press Delete to reset the lane to Primary, or O to toggle OFF/Primary.",
            "Edit the primary pattern in Pattern; use lane overrides only for per-slot changes.",
        ],
        tip: "Lanes reuse columns non-destructively: one drum pattern can back many slots while a single lead lane changes.",
    },
    HelpDetail {
        body: "The shared channel bar below the grid scrolls the visible channel window (8 channels at a time, up to 32). The < and > arrows page channels, clicking a track selects it and dragging the thumb scrolls continuously. Pattern and GRID use the same channel cursor, so moving here also changes the channel targeted by channel-wide Pattern/GRID actions.",
        steps: &[
            "Click the < or > buttons to page through channels.",
            "Click a channel track number or drag the scrollbar thumb.",
            "Use a horizontal wheel/trackpad gesture or Shift+wheel over the grid.",
        ],
        tip: "Moving the cursor past the visible edge channels also makes the channel bar follow the selection.",
    },
    HelpDetail {
        body: "The sidebar stays live in the Arranger: INSTRUMENTS previews and selects sounds, MIXER adjusts per-channel and master levels with mute/solo, and INSPECTOR reports the selected slot, primary pattern, active lane and undo/redo buttons. The sidebar is never frozen by the arranger itself; only the F1 help overlay sits above it while open.",
        steps: &[
            "Click an instrument row to select or preview it.",
            "Drag mixer faders or click M/S to mute or solo channels during playback.",
            "Use UNDO/REDO in the Inspector or Ctrl+Z/Ctrl+Y for slot and lane edits.",
        ],
        tip: "Mixer levels are playback/export settings; lane source overrides belong to the .loomtrak arranger matrix.",
    },
    HelpDetail {
        body: "The status bar shows short hints and the result of the last action (for example materializing a slot or saving a project). The Inspector repeats persistent context: selected slot, its primary pattern, the current lane source and the store format.",
        steps: &[
            "Read the status line after actions for confirmations or error messages.",
            "Use the Inspector for persistent slot/lane details once a status message fades.",
        ],
        tip: "F1 help never edits your song; closing it restores the same slot, cursor and lanes.",
    },
];

static JAM_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.20,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.21, 0.53, 0.72, "4x10 CLIP GRID", Tone::Panel),
    b(0.55, 0.21, 0.164, 0.36, "JAM", Tone::Accent),
    b(0.55, 0.59, 0.164, 0.30, "SCALE", Tone::Panel),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
static JAM_ITEMS: &[HelpItem] = &[
    i("Top bar / deck / tabs", "Transport, song header and tabs; Ctrl+J opens Jam from anywhere outside a dialog."),
    i("Clip grid", "40 clips/page = song orders/slots. Click queues the clip for the next pattern boundary; Shift+click launches now."),
    i("Jam panel", "STATE/CLIP/NEXT readout, PLAY/STOP, page << >> and current preview note; tips at the bottom."),
    i("Scale lock", "Shared song-level scale & LOCK toggle (persisted in .loomtrak); snaps JAM, PATTERN, GRID, and MIDI notes. Octave is shared ([ / ])."),
    i("Sidebar", "Instruments, Mixer faders/M/S/MSTR and Inspector stay live while Jam plays."),
    i("Status bar", "Hints and messages; selected clip/scale summary."),
];
static JAM_KEYS: &[HelpKey] = &[
    k("Space", "Play selected / stop Jam"),
    k("Enter", "Launch selected clip"),
    k("Left / Right", "Previous / next page"),
    k("Up / Down", "Select clip"),
    k("Click / Shift", "Queue / launch immediately"),
    k("Piano keys", "Preview in scale (LOCK)"),
    k("Ctrl+J", "Open Live Jam"),
];

static JAM_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "Live Jam shares the top bar, song header and tabs with every editor; Ctrl+J opens it from anywhere outside a dialog. F1 explains the active tab or dialog. The sidebar stays live for choosing instruments and adjusting mixer levels while clips play.",
        steps: &[
            "Press Ctrl+J or click JAM to enter Live Jam.",
            "Use Space to start/stop Jam and Enter to launch the selected clip.",
            "Switch tabs to edit patterns/instruments; playback continues where applicable.",
        ],
        tip: "F1 help freezes clip interactions until closed and preserves the selected clip/page.",
    },
    HelpDetail {
        body: "The clip grid shows 40 clips per page, one per song order/slot, with order, pattern, row and event information. Clicking queues a clip to start at the next pattern boundary; Shift+click launches it immediately. Highlighted cells show the playing and queued states so you can plan transitions.",
        steps: &[
            "Choose a clip with arrows or click.",
            "Click to queue it, or Shift+click to launch immediately.",
            "Use Left/Right or page buttons to move between clip pages.",
        ],
        tip: "Clips follow arranger slot resolution, so lane overrides are heard in Jam and exports.",
    },
    HelpDetail {
        body: "The Jam panel summarises STATE, CLIP and NEXT, with PLAY/STOP, page << / >> and the current preview note. Tips below explain mouse/queue behaviour and the selected clip's context; scale-lock controls sit beside it in the panel.",
        steps: &[
            "Use PLAY/STOP or Space to control Jam transport.",
            "Page through clips with << / >> or Left/Right.",
            "Read NEXT to see which queued clip starts at the next boundary.",
        ],
        tip: "Queueing another clip before the boundary replaces the pending NEXT clip.",
    },
    HelpDetail {
        body: "Scale lock is song-level (persisted in .loomtrak) and shared across JAM, PATTERN, GRID, and MIDI preview/live recording. Toggle LOCK on/off, use < / > (or click the root) for C..B, and click the scale button (v) for the dropdown (Chromatic, Minor, Major, Dorian, Penta Min/Maj). In LOCK mode the pads show scale notes; when unlocked or Chromatic they show free chromatic pads.",
        steps: &[
            "Enable LOCK and pick a root with < / >.",
            "Click the scale button (v) and click a scale; Up/Down + Enter and Esc also work.",
            "Use [ / ] to shift the shared octave.",
            "Play piano keys, MIDI, or pads to hear notes snapped to the song scale.",
        ],
        tip: "Scale lock affects live input/auditions and syncs with GRID and PATTERN; it never rewrites existing pattern notes.",
    },
    HelpDetail {
        body: "The sidebar stays live in Jam: INSTRUMENTS selects/previews sounds, MIXER adjusts per-channel and master levels with mute/solo, and INSPECTOR shows selected clip/scale context plus undo/redo.",
        steps: &[
            "Click an instrument row to select it for editing/preview.",
            "Adjust mixer faders or mute/solo channels while Jam plays.",
            "Use Inspector undo/redo for edits made while auditioning.",
        ],
        tip: "Mixer changes take effect immediately during Jam playback.",
    },
    HelpDetail {
        body: "The status bar reports hints and the selected clip/scale summary; queue, launch and edit confirmations appear here as short messages.",
        steps: &[
            "Read the status line after queueing/launching clips.",
            "Check the selected clip/scale readout before switching pages.",
        ],
        tip: "The Jam panel repeats the persistent STATE/CLIP/NEXT state.",
    },
];

static GRID_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.19,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.20, 0.715, 0.10, "GRID CONTROLS", Tone::Accent),
    b(0.00, 0.31, 0.715, 0.58, "16-STEP COLUMN GRID", Tone::Panel),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
static GRID_ITEMS: &[HelpItem] = &[
    i("Top bar / tabs", "Transport and deck stay live; F4, Ctrl+Shift+B or the GRID tab opens this screen."),
    i("GRID controls", "Setup: < >/AUTO, group/kit, or LOOM3 ACID. Editor: < >/Tab switch GRID; ACID/STEP toggle; +COL/-LAST, PICK, NOTE, ROOT, FX, pages, NEW PAT, PLAY PAT."),
    i("Column grid", "Columns map 1:1 to channels (CHxx-II); existing notes show as steps. Right-click SOUND PALETTE; click/drag paints, double-click clears. Loom3 columns show ACC/SLD indicators (Shift+A/S). 1-channel Loom3 GRIDs open horizontal LOOM3 ACID view with 6 live knobs, NOTE/OCT/GATE/ACC/SLD/CUT-RES lanes, RAND/MUT/ROT/OCT/CLR."),
    i("Sidebar", "Normal instrument list: INSTRUMENTS selects/previews and manages slots/groups, MIXER adjusts levels with mute/solo, INSPECTOR shows GRID state and undo/redo."),
    i("Status bar", "Hints and recent messages (painting, palette, FX, column edits); Inspector shows active GRID, page, cursor and paint/note/scale context."),
];
static GRID_KEYS: &[HelpKey] = &[
    k("Ctrl+Shift+B", "Open GRID (also F4)"),
    k("Space/Shift+Spc", "Play-pause/restart; F6 pattern"),
    k("Arrows/Tab", "Move/cross/select (Shift)"),
    k("Enter / Sh+A,S", "Paint/HIT-TIE; ACC/SLD"),
    k("Piano keys [ ]", "Write note; octave down/up"),
    k("- / =", "Velocity level 1..8"),
    k("Ctrl+E", "Euclid / random generator"),
    k("Ctrl+Up/Dn F O", "Rotate / flip / invert block"),
    k("Ctrl+C / X / V", "Copy/cut/paste; click places"),
];

static GRID_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "GRID shares the transport, song header and tabs with every editor. Open it with F4, Ctrl+Shift+B or the F4 GRID tab; F1 follows whichever tab is active. The sidebar returns to the normal instrument list while GRID is open; right-click inside the grid opens the floating SOUND PALETTE instead of a context menu.",
        steps: &[
            "Press F4 or click the F4 GRID tab.",
            "Create a GRID from a setup group, one of five kits, or LOOM3 ACID.",
            "Switch between GRIDs with < > / Tab, or click L3/GR badges in Pattern headers.",
        ],
        tip: "F1 help freezes GRID editing; close it with F1 or Esc to return to the same cursor and popup state.",
    },
    HelpDetail {
        body: "In setup, GRID CHANNELS < > / AUTO chooses the start channel; clicking a group, a default kit, or LOOM3 ACID attaches a non-destructive GRID without clearing existing pattern data. Multi-column GRIDs add a collapsible Pattern group; single-channel GRIDs (like LOOM3 ACID) stay standalone with clickable L3/GR Pattern header badges. In the editor, ACID/STEP toggles between the vertical column grid and the horizontal 16-step LOOM3 ACID view (6 live rotary knobs, NOTE/OCT/GATE/ACC/SLD/CUT-RES bar lanes, RAND, MUT, rotate, octave transpose, clear).",
        steps: &[
            "Use < / > or Left/Right in setup to choose CHxx; Home resets to AUTO append.",
            "Click PICK / a column header for its default instrument, or click NOTE's SCALE value (v) for the scale dropdown; OFF selects key-off.",
            "Press FX or Shift+Enter for effects with draft preview; Apply Next walks GRID steps.",
            "Use +COL / -LAST to grow or detach the rightmost column without deleting data.",
        ],
        tip: "+ COL uses the active palette paint color when set; key/scale and FX badges follow GRID data.",
    },
    HelpDetail {
        body: "Columns map 1:1 to consecutive channels and rows run top-to-bottom in 16-step pages (LOOM3 ACID shows the same 16 rows left-to-right). Any real note appears as a lit step colored by its instrument slot. Right-click opens SOUND PALETTE (or sets GATE=OFF / clears CUT-RES lock in ACID view). On Loom3 columns, unaccented steps use vol 0x40 (below the 0x48 accent threshold); Shift+A/Shift+S toggle accent/slide, and cells show orange/cyan badges or edge bars. Rhythm tools (Ctrl+E, Ctrl+Up/Dn, F, O, Ctrl+Left/Right, Ctrl+D) are undoable.",
        steps: &[
            "Right-click the grid, hover a swatch to preview, click to pick the paint color.",
            "Click/drag cells to paint; click a matching cell to keep; double-click clears.",
            "Shift+drag a block, then Ctrl+E generator or Ctrl+Up/Down, F, O, Ctrl+Left/Right.",
            "Press Ctrl+D to copy the block to the next page; horizontal wheel scrolls columns.",
        ],
        tip: "Existing notes in the channel span show as steps even if created in Pattern; every rhythm operation is undoable.",
    },
    HelpDetail {
        body: "The sidebar stays live on GRID with the normal instrument list: INSTRUMENTS selects/previews sounds and manages slots/groups, MIXER adjusts per-channel and master levels with mute/solo, and INSPECTOR shows GRID state plus undo/redo. The SOUND PALETTE is a floating popup over the grid, not the sidebar; right-click the grid to open it.",
        steps: &[
            "Click an instrument row to select it or audition it.",
            "+ / - add or remove instruments; Shift/Ctrl-click rows + Del removes; Ctrl+G groups.",
            "Adjust mixer levels or use Inspector undo/redo while editing.",
        ],
        tip: "Sidebar instrument selection is the fallback for + COL when no palette paint color is active.",
    },
    HelpDetail {
        body: "The status bar shows GRID hints and recent action messages (painting, palette choice, FX apply, column add/remove). The Inspector shows active GRID, page, cursor and paint/note/scale context, and the right-side status repeats current GRID/cursor info.",
        steps: &[
            "Read the left hints for current GRID setup/editor controls.",
            "Check the status line after painting, FX Apply or column edits.",
            "Use the Inspector for persistent GRID name, page and column details.",
        ],
        tip: "F1 help never edits GRID; closing returns to the same cursor, page and popups.",
    },
];

static VIS_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.20,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.21, 0.715, 0.34, "CHANNEL SCOPES", Tone::Panel),
    b(0.00, 0.56, 0.448, 0.37, "SPECTRUM", Tone::Good),
    b(0.450, 0.56, 0.265, 0.37, "STEREO", Tone::Accent),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
static VIS_ITEMS: &[HelpItem] = &[
    i("Top bar / deck / tabs", "Transport and song header. Click the deck SCOPE box to flip it to a mini spectrum; Ctrl+K opens this screen."),
    i("Channel scopes", "Triggered oscilloscope per channel (post volume, auto-gain). Click to mute/unmute; the cursor channel has a brighter frame."),
    i("Spectrum", "40 LED bars, 30 Hz-18 kHz (2048-point FFT, +3 dB/oct tilt) with falling white peak caps."),
    i("Stereo", "Mid/side vectorscope: mono is a vertical line, wide stereo spreads out. COR: +1 mono, 0 wide, -1 out of phase."),
    i("Sidebar", "Instruments, Mixer and Inspector stay live; the Inspector shows stereo correlation and channel count."),
    i("Status bar", "Hints and messages; stereo correlation is repeated on the right."),
];
static VIS_KEYS: &[HelpKey] = &[
    k("Ctrl+K", "Open the Visualizer"),
    k("Click scope", "Mute / unmute channel"),
    k("Click SCOPE", "Deck waveform / spectrum"),
    k("F5 / F8", "Play song / stop"),
];

static VIS_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "The Visualizer uses the shared top bar, song header, tabs and transport; Ctrl+K opens it from anywhere outside a dialog. Click the deck SCOPE box to flip the waveform to a mini spectrum. F1 help follows the active tab like everywhere else.",
        steps: &[
            "Press Ctrl+K or click VIS to open the Visualizer.",
            "Click the deck SCOPE box to switch waveform/spectrum.",
            "Switch tabs to edit while playback continues.",
        ],
        tip: "The visualizer is read-only diagnostics; F1 help pauses interaction until closed.",
    },
    HelpDetail {
        body: "Each channel has a triggered oscilloscope showing post-volume signal with auto-gain. Clicking a scope toggles mute/unmute for that channel; the cursor channel has a brighter frame so you can identify lanes across the screen.",
        steps: &[
            "Play the song so scopes trigger on notes.",
            "Click a channel scope to mute or unmute it.",
            "Move the channel cursor to highlight a lane's frame.",
        ],
        tip: "Mute state is shared with the mixer M buttons.",
    },
    HelpDetail {
        body: "The spectrum is a 40-band LED analyzer covering roughly 30 Hz to 18 kHz using a 2048-point FFT with +3 dB/octave tilt and falling white peak caps. It shows the full mix energy and decays smoothly after transients.",
        steps: &[
            "Watch low/mid/high bands while playing to balance a mix.",
            "Use peak caps to spot resonant or overly bright bands.",
        ],
        tip: "The deck mini spectrum uses the same analysis data in a compact strip.",
    },
    HelpDetail {
        body: "The stereo vectorscope draws mid/side stereo content: mono material forms a vertical line, wide stereo spreads out, and inverted phase leans horizontally. The COR meter reads +1 for mono, about 0 for wide stereo and -1 for out-of-phase content.",
        steps: &[
            "Check the COR readout and shape while playing.",
            "Investigate distortion or very wide shapes if COR drops near negative values.",
        ],
        tip: "A mostly vertical shape is normal for mono drum samples; wide pads spread the trace.",
    },
    HelpDetail {
        body: "The sidebar stays live on Visualizer: INSTRUMENTS selects/previews sounds, MIXER adjusts channel/master levels with mute/solo, and INSPECTOR shows stereo correlation and channel count plus undo/redo. Changes update the scopes immediately.",
        steps: &[
            "Drag mixer faders or press M/S to see scope/spectrum changes.",
            "Use the Inspector to read correlation and channel count.",
        ],
        tip: "Muting a channel removes it from the mix display as well as audio.",
    },
    HelpDetail {
        body: "The status bar shows visualizer hints and messages; stereo correlation is repeated on the right side along with active context. It updates live with playback.",
        steps: &[
            "Read the right-side COR value for a numeric phase check.",
            "Watch status messages when changing mixer/mute state.",
        ],
        tip: "Peak caps and meters settle over a few frames after stopping playback.",
    },
];

static HELP_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.19,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(0.00, 0.20, 0.32, 0.72, "GLOBAL KEYS", Tone::Panel),
    b(0.34, 0.20, 0.32, 0.72, "PATTERN KEYS", Tone::Panel),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
static HELP_ITEMS: &[HelpItem] = &[
    i("Top bar / tabs", "Click MANUAL inside F1 to open this full cheat sheet without leaving your editor."),
    i("Left columns", "Global keys, mouse/window tips, Mixer/MSTR, workflow shortcuts and engine/export notes."),
    i("Right columns", "Pattern editor keys, piano mapping, volume-column commands, effect letters, Live Jam and sample ops."),
    i("Sidebar", "Instruments, Mixer and Inspector stay accessible when the help overlay is closed."),
    i("Status bar", "Hints and messages. Press F1 or `? F1` on any screen/dialog for the visual contextual guide."),
];
static HELP_KEYS: &[HelpKey] = &[
    k("F1", "Contextual visual help"),
    k("Ctrl+T", "LoomTrak Academy tour"),
    k("F2/F3", "Pattern / Instrument"),
    k("F12", "Orders & song settings"),
    k("F9/F10/F11", "Open / Save XM / Export WAV"),
    k("Ctrl+Shift+S", "Save .loomtrak project"),
    k("Ctrl+M", "Export ProTracker MOD"),
    k("Esc", "Stop / close / back to Pattern"),
    k("Ctrl+Shift+W/R", "Pattern WAV / rescan MIDI"),
];

static HELP_SCREEN_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "The full cheat sheet opens directly inside the F1 overlay (via MANUAL) so your active editor tab and cursor stay untouched. Press Esc or BACK to return to contextual help, or F1 to close completely.",
        steps: &[
            "Use top tabs or function shortcuts to switch editors.",
            "Press F1 on any tab to open its contextual map and detail pages.",
            "Press BACK/Esc to return to contextual help, or F1 to close.",
        ],
        tip: "The active tab is always highlighted; F1 help starts with that tab's topic.",
    },
    HelpDetail {
        body: "The left manual columns cover global keys, mouse/window tips, sidebar mixer and MSTR controls, pattern block tips, and engine/export notes. Sections are ordered from global navigation to specialized pattern editing.",
        steps: &[
            "Scan GLOBAL KEYS for transport, file and clipboard shortcuts.",
            "Use WINDOW & SIDEBAR for mouse, mixer and MSTR behaviour.",
            "Check ENGINE & EXPORT before saving MOD/exporting WAV.",
        ],
        tip: "For task-specific help, press F1 rather than reading the whole manual.",
    },
    HelpDetail {
        body: "The right manual columns list Pattern editor shortcuts, low/high piano key mappings, volume-column commands and effect letters, plus Live Jam and sample-editor operations. Effect letters include the XM effect commands accepted in pattern cells.",
        steps: &[
            "Find piano mappings for entering notes by computer keyboard.",
            "Use VOLUME COLUMN COMMANDS for set-volume/slide/pan shortcuts.",
            "Look up effect letters and example bytes before entering hex effects.",
        ],
        tip: "FX Assist (Enter on a cell) lets you choose effects by name without memorizing hex.",
    },
    HelpDetail {
        body: "Contextual help overlays above the screen and preserves everything underneath. Click MANUAL inside F1 for the full keyboard, mouse, effect and engine reference without losing your place.",
        steps: &[
            "Click an instrument to select/preview it without leaving the manual.",
            "Use mixer controls or open AUDIO for limiter information.",
            "Press F1 for contextual help and close it to return to the manual.",
        ],
        tip: "Close F1 anytime to return to the exact screen, cursor and sidebar state underneath.",
    },
    HelpDetail {
        body: "The status bar shows hints and messages, including help shortcuts. Press F1 or click ? F1 on any screen/dialog for the visual contextual guide; inside the guided overlay click any map pin or legend row to open a deeper detail page.",
        steps: &[
            "Press F1 on any tab/dialog for its contextual map.",
            "Click pins/rows or press 1-9 to open detail pages.",
            "Use Esc to step back from detail to map; F1 closes help.",
        ],
        tip: "Help is read-only: closing it returns you to the same song state.",
    },
];

static TUTORIAL_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        0.715,
        0.19,
        "TOP BAR / DECK / TABS",
        Tone::Header,
    ),
    b(
        0.00,
        0.20,
        0.715,
        0.64,
        "LESSON / TRY IT / KEYS",
        Tone::Panel,
    ),
    b(
        0.00,
        0.85,
        0.715,
        0.08,
        "PREV / NEXT / OPEN / EXIT",
        Tone::Accent,
    ),
    b(0.715, 0.00, 0.285, 0.93, "SIDEBAR", Tone::Sidebar),
    b(0.00, 0.94, 0.715, 0.06, "STATUS BAR", Tone::Status),
];
static TUTORIAL_ITEMS: &[HelpItem] = &[
    i("Top bar / deck / tabs", "Transport and editors stay reachable; Ctrl+T returns to the tour at the same lesson."),
    i("Lesson card", "Title, explanation, TRY IT checklist and KEYS strip. OPEN jumps to the editor the lesson describes."),
    i("Footer controls", "PREV/NEXT move lessons, OPEN <screen> opens the linked editor, EXIT TOUR (Esc) returns to Pattern."),
    i("Sidebar", "Instruments, Mixer and Inspector remain live; F1 opens contextual help for this lesson."),
    i("Status bar", "Hints and lesson navigation reminders; tutorial progress is remembered while LoomTrak stays open."),
];
static TUTORIAL_KEYS: &[HelpKey] = &[
    k("Ctrl+T", "Open / return / close tour"),
    k("Left / Right", "Previous / next lesson"),
    k("Enter / Space", "Next lesson"),
    k("Home / End", "First / last lesson"),
    k("Esc", "Exit tour to Pattern"),
    k("F1", "Contextual help for this screen"),
];

static TUTORIAL_DETAILS: &[HelpDetail] = &[
    HelpDetail {
        body: "LoomTrak Academy keeps the transport, editors and sidebar reachable while you follow the tour. Ctrl+T opens the tour or returns to the same lesson; F1 explains the tutorial screen. The tour remembers progress while the app stays open.",
        steps: &[
            "Press Ctrl+T to open or resume the tour.",
            "Use OPEN targets to jump to the described editor.",
            "Press Esc to exit back to Pattern.",
        ],
        tip: "After jumping to an editor, Ctrl+T returns you to the remembered lesson.",
    },
    HelpDetail {
        body: "The lesson card shows the title, a plain-language explanation, a TRY IT checklist and a KEYS strip. OPEN <screen> jumps directly to the editor the lesson describes so you can practise immediately.",
        steps: &[
            "Read the lesson and try the TRY IT items.",
            "Press OPEN to jump to the suggested editor.",
            "Return with Ctrl+T to continue the tour.",
        ],
        tip: "Lessons are numbered and show progress across the top of the card.",
    },
    HelpDetail {
        body: "Footer controls move between lessons: PREV/NEXT or Left/Right (also Up/Down, PgUp/PgDn), Enter/Space advances, Home/End jump to first/last and EXIT TOUR or Esc returns to Pattern. OPEN opens the linked editor.",
        steps: &[
            "Use Left/Right or PREV/NEXT to step lessons.",
            "Press Home/End for first/last lesson.",
            "Click EXIT TOUR or press Esc to leave the tour.",
        ],
        tip: "Finishing the last lesson returns to Pattern with a completion status.",
    },
    HelpDetail {
        body: "The sidebar stays live during the tour: INSTRUMENTS previews/selects sounds, MIXER adjusts playback levels and INSPECTOR shows state plus undo/redo. Contextual help overlays above and does not interrupt lesson progress.",
        steps: &[
            "Try instrument previews or mixer changes during a lesson.",
            "Open F1 help on the lesson card for screen-specific context.",
        ],
        tip: "Tutorial progress is separate from undo history; sidebar actions work normally.",
    },
    HelpDetail {
        body: "The status bar shows hints and navigation reminders for the tour. Lesson progress is remembered while LoomTrak stays open, and completion/finish messages appear here.",
        steps: &[
            "Check the footer/status hints for lesson navigation keys.",
            "Use F1 if lesson controls are unclear.",
        ],
        tip: "Closing the app ends the current tutorial progress; reopen with Ctrl+T.",
    },
];

// ---------------------------------------------------------------------------
// Dialog topics
// ---------------------------------------------------------------------------

static FILE_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.12, "MODAL HEADER + ?", Tone::Header),
    b(0.00, 0.14, 1.00, 0.10, "CURRENT DIRECTORY", Tone::Accent),
    b(0.00, 0.26, 0.90, 0.40, "FILE LIST + SCROLLBAR", Tone::Panel),
    b(0.00, 0.68, 0.75, 0.11, "FILENAME FIELD", Tone::Panel),
    b(0.00, 0.81, 1.00, 0.08, "HINT / ERROR", Tone::Panel),
    b(
        0.00,
        0.90,
        1.00,
        0.10,
        "UP / CONFIRM / CANCEL",
        Tone::Accent,
    ),
];
static FILE_ITEMS: &[HelpItem] = &[
    i("Header", "Title tells you the mode (open, save, export, import). `?` or F1 opens this help; F1/Esc closes help only."),
    i("Current directory", "Shows the folder being browsed. Up button or Backspace moves to the parent directory."),
    i("File list", "Directories show [DIR]; xm/mod/s3m/it/sid/loomtrak or audio files by mode. Click or use arrows/PgUp/PgDn; scrollbar drags."),
    i("Filename field", "Save/export modes: press Tab to focus, type the filename; Tab returns to the list; existing files ask to overwrite."),
    i("Hint / error", "Contextual instructions or validation error. Check the target folder and filename extension."),
    i("Footer buttons", "Up goes to parent; Load Song (F9) switches a save/export dialog to Open mode in place; confirm button (Open/Import/Save/Export) or Enter executes; Cancel or Esc closes."),
];
static FILE_KEYS: &[HelpKey] = &[
    k("Enter", "Confirm selected file / name"),
    k("Esc", "Cancel dialog"),
    k("F9 / Load", "Switch to loading a song"),
    k("Up / Down", "Move selection / focus"),
    k("PgUp / PgDn", "Page file list"),
    k("Home / End", "First / last entry"),
    k("Backspace", "Parent folder / delete char"),
    k("Tab", "Switch list / filename"),
    k("Click / wheel", "Select / scroll files"),
];

static FX_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.11, "FX ASSIST HEADER + ?", Tone::Header),
    b(0.00, 0.13, 0.36, 0.67, "EFFECT CATALOG", Tone::Panel),
    b(0.38, 0.13, 0.62, 0.17, "EFFECT INFO + CELL", Tone::Panel),
    b(0.38, 0.31, 0.62, 0.33, "SLIDERS / -+ / CHIPS", Tone::Accent),
    b(0.38, 0.65, 0.62, 0.15, "PRESETS + RESULT", Tone::Panel),
    b(
        0.00,
        0.82,
        1.00,
        0.18,
        "APPLY / +NEXT / CLEAR / CLOSE",
        Tone::Header,
    ),
];
static FX_ITEMS: &[HelpItem] = &[
    i("Header", "Shows target pattern, row and channel; `?` or F1 opens this help without changing the cell."),
    i("Effect catalog", "All 40 effects (38 XM + SID Y/Z) by category. Selected item yellow; Up/Down/PgUp/PgDn/Home/End or click."),
    i("Effect info / cell", "Effect code, name, category, description and the exact hex byte that will be written to the cell."),
    i("Controls", "Tab selects a parameter; Left/Right, -/+, sliders, wheel and fraction chips (keys 1-5) set it; RESULT updates live."),
    i("Presets & result", "Quick presets for common effects. RESULT explains the parameter in plain language; TARGET confirms destination."),
    i("Footer actions", "Enter/APPLY writes and closes; Shift+Enter/APPLY+NEXT writes and advances one row; CLEAR FX empties; Esc cancels."),
];
static FX_KEYS: &[HelpKey] = &[
    k("Enter", "Apply and close"),
    k("Shift+Enter", "Apply and next row"),
    k("Up / Down", "Choose effect"),
    k("Tab", "Next parameter"),
    k("Left / Right", "Adjust parameter"),
    k("1-5", "Quick fraction values"),
    k("Wheel", "Adjust active control"),
    k("Esc", "Cancel without writing"),
];

static TOOLS_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.12,
        "PATTERN TOOLS HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.14, 0.32, 0.68, "TOOL LIST", Tone::Panel),
    b(0.34, 0.14, 0.66, 0.50, "TOOL INFO + PARAMS", Tone::Panel),
    b(0.34, 0.65, 0.66, 0.12, "SELECTION REQUIRED", Tone::Accent),
    b(0.00, 0.80, 1.00, 0.20, "APPLY / CLOSE", Tone::Header),
];
static TOOLS_ITEMS: &[HelpItem] = &[
    i("Header", "Shows the selected block size (rows x channels) or NO SELECTION; `?` or F1 opens this help."),
    i("Tool list", "Fill Down, Reverse, Fade, Echo, Log Interp, Humanize and Groove. Click or Up/Down/PgUp/PgDn/Home/End to choose."),
    i("Tool detail", "Description, selection bounds and parameters (end row, echo, humanize velocity/timing/pan/seed, groove swing/accent/ghost)."),
    i("Selection required", "Every tool operates on a Pattern block selection: close help, Esc, then Shift+Arrows in Pattern."),
    i("Footer actions", "APPLY/Enter runs on the selection (undo with Ctrl+Z); CLOSE/Esc cancels; Tab selects params, Left/Right adjusts."),
];
static TOOLS_KEYS: &[HelpKey] = &[
    k("Up / Down", "Choose tool"),
    k("Tab", "Next parameter"),
    k("Left / Right", "Adjust parameter"),
    k("Enter", "Apply to selection"),
    k("Esc", "Close without applying"),
];

static LAB_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.10,
        "SOUND LAB CONTEXT + ?",
        Tone::Header,
    ),
    b(
        0.00,
        0.12,
        0.26,
        0.72,
        "GROUPED PRESET BROWSER",
        Tone::Panel,
    ),
    b(
        0.28,
        0.12,
        0.72,
        0.22,
        "MODEL TABS + WAVEFORM/STATUS",
        Tone::Panel,
    ),
    b(
        0.28,
        0.35,
        0.72,
        0.07,
        "NEW / EDIT TARGET + MIDI PREVIEW",
        Tone::Accent,
    ),
    b(
        0.28,
        0.43,
        0.72,
        0.39,
        "GROUPED PARAMETER CONTROLS",
        Tone::Panel,
    ),
    b(
        0.00,
        0.83,
        1.00,
        0.11,
        "PREVIEW / CREATE / APPLY / SAVE AS NEW",
        Tone::Header,
    ),
];
static LAB_ITEMS: &[HelpItem] = &[
    i("Header", "Context title shows NEW INSTRUMENT -> Ixx, ADD LAYER, EDIT Ixx / Sxx, EDIT Ixx / SID or AUDIO LAYER; ?/F1 opens help."),
    i("Preset list", "Type-filtered browser: 70 presets (Synth 14, Drum 14, FX 12, SID 24, LOOM3 6). Click or Up/Down selects and previews; wheel/scrollbar scrolls; edits lock the engine."),
    i("Model tabs + preview", "SYNTH/DRUM/FX/SID/LOOM3 tabs start an INIT draft for new sounds; INIT [I] resets current engine, RESEED [R] rerolls noise. Preview shows waveform, length, LOOP/ONE-SHOT, SID LIVE or LOOM3 LIVE."),
    i("Target + MIDI preview", "Spells out NEW INSTRUMENT, ADD GENERATED LAYER, EDIT Ixx/Sxx, EDIT Ixx/SID, EDIT Ixx/LOOM3 or read-only AUDIO LAYER; Space/MIDI/Launchkey audition."),
    i("Parameters", "All 5 engines use rotary knob faceplates: drag vertically or scroll wheel on any knob; Tab/Left/Right/[-/+] also work (Shift = 5x). LOOM3 updates live preview while turning knobs."),
    i("Footer actions", "Enter=Create Instrument in new mode or Apply in edit mode; Shift+Enter=Save as New; Ctrl+Enter=Add Layer; audio view offers Sample Editor / New Instrument / Add Sample; Esc closes."),
];
static LAB_KEYS: &[HelpKey] = &[
    k("Up / Down", "Prev / next preset"),
    k("Tab", "Next parameter"),
    k("Left / Right", "Adjust (Shift = 5x)"),
    k("Space", "Preview sound"),
    k("Enter", "Create / Apply"),
    k("Shift+Enter", "Save as new"),
    k("Ctrl+Enter", "Add as layer"),
    k("I / R", "INIT / reseed"),
    k("Esc", "Close Sound Lab"),
];
static LAB_SUMMARY: &str = "Instrument designer: rotary-knob faceplates for Synth, Drum, FX, live ChipTune/SID and live Loom3 acid bass (70 presets). Create new instruments or edit existing recipes in place.";

static WAV_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.12,
        "EXPORT WAV HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.14, 1.00, 0.18, "FILE + STATUS", Tone::Panel),
    b(0.00, 0.34, 1.00, 0.18, "SEGMENTED PROGRESS", Tone::Accent),
    b(
        0.00,
        0.54,
        1.00,
        0.25,
        "DETAIL + MIXDOWN NOTES",
        Tone::Panel,
    ),
    b(0.00, 0.82, 1.00, 0.15, "CANCEL EXPORT / Esc", Tone::Header),
];
static WAV_ITEMS: &[HelpItem] = &[
    i("Header", "EXPORTING WAV title and `?` help; Esc also cancels the render when help is closed."),
    i("File + status", "Destination filename and phase: offline 44.1 kHz mixdown, extended/looped render, or Cancelling."),
    i("Progress bar", "36 segments fill as frames render; extended mode switches on if a looping song passes the estimate."),
    i("Detail + notes", "Percent, rendered vs estimated seconds (or 600 s safety cap). Export captures current master, faders, mute and solo."),
    i("Cancel", "CANCEL EXPORT/Esc stops safely: any existing destination file is untouched and temporary .part files are removed."),
];
static WAV_KEYS: &[HelpKey] = &[
    k("Esc", "Cancel export"),
    k("Click cancel", "Stop rendering safely"),
    k("F11", "Start another export later"),
];

static SONG_LIST_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.08,
        "SONG / FOLDER HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.07, 1.00, 0.07, "FOLDER + POSITION", Tone::Accent),
    b(0.00, 0.16, 1.00, 0.11, "SONG ACTIONS", Tone::Accent),
    b(
        0.00,
        0.29,
        1.00,
        0.60,
        "SONG LIST (click = open)",
        Tone::Panel,
    ),
    b(0.00, 0.90, 1.00, 0.08, "INFO / CLOSE", Tone::Header),
];
static SONG_LIST_ITEMS: &[HelpItem] = &[
    i("Header", "Song actions + folder picker; opened by clicking the top-bar title (or F1 here); ? opens this help."),
    i("Folder + position", "Current or last folder, row range and supported modules/projects; unsaved songs still list the last folder."),
    i("Song actions", "OPEN... (O) browses any song; IMPORT SID (D) imports a C64 .sid file; NEW SONG (N), SAVE (S), SAVE AS XM (A), SAVE PROJECT (P), EXPORT WAV / MOD / PAT WAV."),
    i("Song list", "Sorted like the file browser; * marks the loaded song. Click a row or Enter opens it; keeps playing if music was playing."),
    i("Footer actions", "INFO (I) opens Song Info for the loaded song; CLOSE (Esc) dismisses; arrows/PgUp/PgDn/Home/End move selection."),
];
static SONG_LIST_KEYS: &[HelpKey] = &[
    k("Up / Down", "Move selection"),
    k("PgUp / PgDn", "Page through songs"),
    k("Enter / click", "Open selected song"),
    k("O / D / N / S", "Open / Import SID / New / Save"),
    k("A / P", "Save As XM / Project"),
    k("W / M / T", "WAV / MOD / Pat WAV"),
    k("I", "Song Info of loaded song"),
    k("Esc", "Close list"),
];
static SONG_LIST_SUMMARY: &str = "Song actions (open, import SID, new, save, save as, project, export) plus a folder picker for switching songs. Opening a song asks before discarding unsaved changes and keeps playing if music is playing.";

static IMPORT_NOTES_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.12,
        "IMPORT NOTES HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.14, 1.00, 0.68, "CONVERSION NOTES LIST", Tone::Panel),
    b(0.00, 0.84, 1.00, 0.12, "SCROLL / CLOSE", Tone::Header),
];
static IMPORT_NOTES_ITEMS: &[HelpItem] = &[
    i("Header", "Why some S3M/IT/SID features were changed or dropped while converting the module to XM."),
    i("Notes list", "Each line is one lossy conversion recorded by the loader (effects, envelopes, panning, channels, samples). Up/Down/PgUp/PgDn/wheel scroll."),
    i("Footer", "Esc, Enter, Space or CLOSE dismisses. Notes also print via loomtrak info FILE."),
];
static IMPORT_NOTES_KEYS: &[HelpKey] = &[
    k("Up / Down", "Scroll one line"),
    k("PgUp / PgDn", "Scroll one page"),
    k("Home / End", "First / last page"),
    k("Esc / Enter", "Close notes"),
];
static IMPORT_NOTES_SUMMARY: &str = "Lists the lossy conversions recorded when the current S3M, IT or SID module was imported, so you know what changed before editing or saving as XM.";

static LANE_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.12,
        "LANE SOURCE HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.14, 1.00, 0.13, "CURRENT LANE", Tone::Accent),
    b(
        0.00,
        0.29,
        1.00,
        0.52,
        "PRIMARY / OFF / PATTERNS",
        Tone::Panel,
    ),
    b(
        0.00,
        0.83,
        1.00,
        0.11,
        "ENTER CHOOSE / ESC CANCEL",
        Tone::Header,
    ),
];
static LANE_ITEMS: &[HelpItem] = &[
    i("Header", "Shows which song slot and channel lane is being edited; `?` or F1 opens help."),
    i("Current lane", "Your current source for this cell: PRIMARY (slot's main pattern), OFF (silence), or a borrowed Pxx pattern."),
    i("Source list", "PRIMARY, OFF, then every pattern with row/event counts. Click or arrows/PgUp/PgDn/Home/End; scrollbar drags."),
    i("Footer", "Enter or click chooses the highlighted source and closes; Esc or CANCEL closes without changing. XM/MOD flatten lanes."),
];
static LANE_KEYS: &[HelpKey] = &[
    k("Up / Down", "Move selection"),
    k("PgUp / PgDn", "Page list"),
    k("Home / End", "First / last choice"),
    k("Enter / click", "Choose source"),
    k("Esc", "Cancel without change"),
];
static LANE_SUMMARY: &str = "Pick which pattern feeds one channel lane in a song slot. Overrides are stored in .loomtrak projects; XM/MOD saves flatten them.";

static INFO_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.11, "SONG INFO HEADER + ?", Tone::Header),
    b(
        0.00,
        0.13,
        1.00,
        0.28,
        "NAME / AUTHOR / FORMAT / SOURCE / FILE",
        Tone::Panel,
    ),
    b(
        0.00,
        0.42,
        1.00,
        0.40,
        "ENGINE / TIMING / STRUCTURE / CONTENT / LENGTH",
        Tone::Panel,
    ),
    b(
        0.00,
        0.84,
        1.00,
        0.16,
        "< PREV / NEXT > / NOTES / RENAME / EDIT AUTHOR / CLOSE",
        Tone::Header,
    ),
];
static INFO_ITEMS: &[HelpItem] = &[
    i("Header", "SONG INFO overview and `?` help; opens with I (clicking the top-bar song title opens song actions and the folder picker)."),
    i("Identity", "Name, Author/Tracker, Format, Source path, file size/state and Folder position. XM/MOD store 20-char name and tracker fields."),
    i("Music stats", "Engine, channels/ticks/BPM, patterns used/orders/restart, instruments/samples/overrides and estimated length."),
    i("Footer actions", "Prev/Next (top-bar < > buttons, Ctrl+PgUp/PgDn) browse songs in the folder; NOTES shows S3M/IT/SID import notes; Rename Name (N), Edit Author (T), Close (Esc/Enter/Space)."),
];
static INFO_KEYS: &[HelpKey] = &[
    k("N", "Rename module"),
    k("T", "Edit author/tracker"),
    k("Ctrl+PgUp/PgDn", "Prev / next song in folder"),
    k("Esc/Enter/Space", "Close Song Info"),
    k("I", "Open Song Info"),
];

static AUDIO_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.10,
        "AUDIO MONITOR HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.07, 1.00, 0.14, "DSP LOAD / OUT PEAK", Tone::Panel),
    b(
        0.00,
        0.24,
        1.00,
        0.13,
        "LIMITER STATUS / COUNTERS",
        Tone::Accent,
    ),
    b(
        0.00,
        0.39,
        1.00,
        0.25,
        "LIMITER / CEILING / MSTR / RESET",
        Tone::Panel,
    ),
    b(
        0.00,
        0.65,
        1.00,
        0.13,
        "OUTPUT DEVICE / BUFFER / REC OFFSET",
        Tone::Accent,
    ),
    b(0.00, 0.80, 1.00, 0.20, "ADVICE + CLOSE", Tone::Header),
];
static AUDIO_ITEMS: &[HelpItem] = &[
    i("Header", "AUDIO MONITOR & LIMITER opens from the right-sidebar AUDIO strip (or `--dialog audio`); `?` or F1 opens this help."),
    i("DSP & peak meters", "DSP: engine render time / audio buffer (green/yellow/red by load). PEAK: held pre-limiter peak, refreshed 8x/s; green while the limiter protects, yellow if bypassed, red on hard clips."),
    i("Protection & counters", "Limiter ON/OFF, ceiling, live gain reduction. L counts frames above the ceiling while limiting; C counts frames over 0 dBFS hard-clamped while bypassed."),
    i("Settings", "Toggle limiter (L), pick ceiling -0.2 / -1 / -3 / -6 dBFS, lower master by 5% manually (M), or reset counters (R)."),
    i("Output, buffer & offset", "DEVICE (D) picks the output; BUFFER picks AUTO/512/1024/2048/4096 frames live (B cycles, remembered). REC OFFSET shifts live-recorded MIDI notes (- / + / 0) over automatic latency compensation."),
    i("Advice + close", "Warnings flag hard clips, high DSP load or heavy limiting; Esc, Enter or CLOSE returns to the screen."),
];
static AUDIO_KEYS: &[HelpKey] = &[
    k("L", "Toggle limiter on / off"),
    k("Left / Right", "Cycle ceiling preset"),
    k("M", "Lower master volume 5%"),
    k("R", "Reset limiter/clip counters"),
    k("D / B", "Output device / cycle buffer"),
    k("- / + / 0", "Record offset -5/+5/reset"),
    k("Esc / Enter", "Close audio monitor"),
    k("F1 / ?", "Contextual help"),
];

static AUDIO_DEVICES_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.08,
        "AUDIO OUTPUT DEVICE HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.08, 1.00, 0.08, "CURRENT OUTPUT", Tone::Accent),
    b(
        0.00,
        0.16,
        1.00,
        0.56,
        "DEVICE LIST (click = use)",
        Tone::Panel,
    ),
    b(
        0.00,
        0.74,
        1.00,
        0.26,
        "RESULT / RESCAN / CLOSE",
        Tone::Header,
    ),
];
static AUDIO_DEVICES_ITEMS: &[HelpItem] = &[
    i("Header", "AUDIO OUTPUT DEVICE picks where LoomTrak plays; opened from the Audio Monitor with D (or `--dialog devices`); `?` or F1 opens this help."),
    i("Current output", "Device, sample rate, channels, sample format and buffer of the running stream, or the reason audio is silent."),
    i("Device list", "Row 0 follows the system default; * marks the device in use. Click a row or press Enter to switch. Playback continues on the old stream until the new one runs, so a bad choice never interrupts audio."),
    i("Result + footer", "Outcome of the last switch above the footer. RESCAN (R) lists devices plugged in later; CLOSE or Esc returns to the Audio Monitor. The choice is remembered for the next start."),
];
static AUDIO_DEVICES_KEYS: &[HelpKey] = &[
    k("Up / Down", "Move highlight"),
    k("Enter / click", "Switch to highlighted device"),
    k("Home / End", "First / last row"),
    k("R", "Rescan devices"),
    k("Esc", "Back to audio monitor"),
    k("F1 / ?", "Contextual help"),
];

static RECORD_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.10,
        "RECORD AUDIO HEADER + ?",
        Tone::Header,
    ),
    b(
        0.00,
        0.12,
        1.00,
        0.30,
        "INPUT DEVICE LIST + RESCAN",
        Tone::Panel,
    ),
    b(
        0.00,
        0.44,
        1.00,
        0.16,
        "LIVE L/R METERS / TIME / MESSAGE",
        Tone::Accent,
    ),
    b(
        0.00,
        0.60,
        1.00,
        0.18,
        "DESTINATION: NEW / CURRENT INSTRUMENT",
        Tone::Panel,
    ),
    b(
        0.00,
        0.79,
        1.00,
        0.21,
        "START/STOP + CLOSE + HINTS",
        Tone::Header,
    ),
];
static RECORD_ITEMS: &[HelpItem] = &[
    i("Header", "Opened from the Sample editor Record button (`--dialog record` shows it too). The input line lists the open device, rate and mono/stereo layout, or why no stream is open; `?` or F1 opens this help."),
    i("Input device", "Row 0 follows the system default; the other rows list host inputs. Click or press Up/Down to switch (the stream reopens); RESCAN (R) refreshes the list for newly plugged devices."),
    i("Meters & message", "LIVE L/R peaks, elapsed time and frame count update while armed. The line above shows ready, recording or error messages; a backend input error stops the take and closes the stream."),
    i("Destination", "NEW INSTRUMENT creates a fresh instrument with the take; CURRENT INSTRUMENT appends it as a new sample on the selected instrument (up to 16 samples). Both are one undo step."),
    i("Start / stop", "Enter, Space or the big button arms and stops. Stopping converts the take (stereo when the input has 2+ channels), folds the input sample rate into relative note/finetune, selects the new sample and closes. Esc/CLOSE discards a take in progress."),
];
static RECORD_KEYS: &[HelpKey] = &[
    k("Enter / Space", "Start / stop recording"),
    k("Up / Down", "Choose input device"),
    k("R", "Rescan input devices"),
    k("T", "Toggle New / Current instrument"),
    k("Esc", "Close and discard"),
    k("F1 / ?", "Contextual help"),
];

static RENDER_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.10,
        "RENDER TO SAMPLE HEADER + ?",
        Tone::Header,
    ),
    b(
        0.00,
        0.12,
        1.00,
        0.22,
        "SCOPE: PATTERN / CHANNEL / SONG",
        Tone::Accent,
    ),
    b(0.00, 0.36, 1.00, 0.14, "CHANNEL SELECTOR", Tone::Panel),
    b(
        0.00,
        0.52,
        1.00,
        0.24,
        "DESTINATION + NORMALIZE",
        Tone::Panel,
    ),
    b(
        0.00,
        0.79,
        1.00,
        0.21,
        "RENDER / CANCEL / RESULT MESSAGE",
        Tone::Header,
    ),
];
static RENDER_ITEMS: &[HelpItem] = &[
    i("Header", "Opened from the Sample editor Render button (`--dialog render` also shows it). Bounces offline at 44.1 kHz stereo into a normal sample; `?` or F1 opens this help."),
    i("Scope", "PATTERN renders the current pattern through the live mixer (master, faders, pan/width, mute/solo). CHANNEL renders only one soloed channel while keeping its fader/pan/width. SONG renders the order list once with arranger lanes, capped at 2:00."),
    i("Channel selector", "For CHANNEL scope, click < > or press Up/Down to choose the channel (shown 01..N). The selector dims while PATTERN or SONG is selected."),
    i("Destination & output", "NEW INSTRUMENT creates a fresh instrument; CURRENT INSTRUMENT adds the result as a sample on the selected instrument. NORMALIZE (N) scales the peak to 0.95 after the short end fade; off keeps the mix level."),
    i("Render & result", "Enter or RENDER bounces, inserts the resulting stereo sample (undoable), selects it and closes. Errors stay shown in the dialog; Esc or CANCEL closes without rendering. Long or looping songs report when the 2:00 cap stopped the render."),
];
static RENDER_KEYS: &[HelpKey] = &[
    k("Left / Right", "Cycle scope (Tab advances)"),
    k("Up / Down", "Change channel (CHANNEL)"),
    k("T", "Toggle New / Current instrument"),
    k("N", "Toggle normalize"),
    k("Enter", "Render and add sample"),
    k("Esc", "Cancel without rendering"),
    k("F1 / ?", "Contextual help"),
];

static CONFIRM_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.16, "CONFIRM HEADER + ?", Tone::Header),
    b(
        0.00,
        0.20,
        1.00,
        0.44,
        "QUESTION / CONSEQUENCE",
        Tone::Panel,
    ),
    b(
        0.00,
        0.70,
        1.00,
        0.20,
        "YES/NO OR SAVE/DISCARD/CANCEL",
        Tone::Accent,
    ),
];
static CONFIRM_ITEMS: &[HelpItem] = &[
    i("Header / `?`", "Title of the confirmation; `?` or F1 opens this help while keeping the question open underneath."),
    i("Message", "Read the consequence: discarding unsaved changes, overwriting a file, deleting a sample, or replacing instruments."),
    i("Buttons", "Yes/Enter/Y confirms; No/Esc/N/Backspace cancels. Unsaved-close prompt: S saves and closes, D discards and closes, Esc/Cancel stays."),
];
static CONFIRM_KEYS: &[HelpKey] = &[
    k("Enter / Y", "Confirm action"),
    k("Esc / N", "Cancel action"),
    k("S / D", "Close prompt: save / discard"),
    k("?", "Open this help"),
];

static PROMPT_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.16, "PROMPT HEADER + ?", Tone::Header),
    b(
        0.00,
        0.20,
        1.00,
        0.24,
        "TEXT INPUT FIELD + CURSOR",
        Tone::Accent,
    ),
    b(0.00, 0.48, 1.00, 0.16, "COUNT / MAX / HELP", Tone::Panel),
    b(
        0.00,
        0.70,
        1.00,
        0.20,
        "OK [Enter] / CANCEL [Esc]",
        Tone::Header,
    ),
];
static PROMPT_ITEMS: &[HelpItem] = &[
    i("Header", "Names what is being renamed (module, instrument, sample, author/tracker); `?` opens this help."),
    i("Input", "Type characters; Backspace deletes; Space inserts a space; yellow cursor marks the next position."),
    i("Counter / help", "Shows current length / maximum characters and what the field stores (XM 20 chars, .loomtrak full text)."),
    i("Buttons", "OK/Enter commits the new name and closes; Cancel/Esc discards and keeps the old value."),
];
static PROMPT_KEYS: &[HelpKey] = &[
    k("Type", "Enter new text"),
    k("Backspace", "Delete last character"),
    k("Enter", "Commit and close"),
    k("Esc", "Cancel without change"),
    k("?", "Open this help"),
];

static MASTER_FX_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.14,
        "MASTER FX HEADER / BYPASS / ?",
        Tone::Header,
    ),
    b(
        0.00,
        0.18,
        1.00,
        0.14,
        "PRESETS: OFF..ACID SPACE",
        Tone::Accent,
    ),
    b(0.00, 0.36, 0.32, 0.50, "1 DRIVE / CRUSH", Tone::Panel),
    b(0.34, 0.36, 0.32, 0.50, "2 PING-PONG DELAY", Tone::Panel),
    b(0.68, 0.36, 0.32, 0.50, "3 STEREO REVERB", Tone::Panel),
];
static MASTER_FX_ITEMS: &[HelpItem] = &[
    i("Master FX bypass", "Header FX ON/OFF (or B) bypasses the entire rack cleanly. Ctrl+Shift+E opens it anywhere. Left/Right selects any of the 12 knobs; L arms MIDI learn (the next CC binds), U clears its mapping; learned CCs also work with the dialog closed."),
    i("Presets", "Six one-click presets (OFF, TAPE WARM, DUB ECHO, DARK HALL, CRUNCH BUS, ACID SPACE). [ and ] cycle presets."),
    i("Drive / Crush (1)", "Asymmetric saturation, bit depth (4-16 b), sample-rate hold (1-16x), and post-drive tone filter."),
    i("Ping-Pong Delay (2)", "Tempo-synced (S toggles SYNC/FREE) stereo ping-pong delay with feedback, damping tone and wet/dry mix."),
    i("Stereo Reverb (3)", "Schroeder/Moorer stereo reverb with room size, damping, pre-delay and mix. Tails ring naturally on stop."),
];
static MASTER_FX_KEYS: &[HelpKey] = &[
    k("Ctrl+Shift+E", "Open Master FX anywhere"),
    k("B / M", "Toggle master bypass"),
    k("1 / 2 / 3", "Toggle Drive/Delay/Reverb"),
    k("S", "Toggle delay SYNC/FREE"),
    k("[ / ]", "Previous / next preset"),
    k("Space / Esc", "Play/pause / close"),
    k("Drag / Wheel", "Turn rotary knobs"),
    k("Left / Right", "Select knob"),
    k("L / U", "MIDI learn / clear mapping"),
];

static ROUTING_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.12,
        "ROUTING HEADER + TABS",
        Tone::Header,
    ),
    b(0.00, 0.14, 0.31, 0.70, "CHANNELS", Tone::Panel),
    b(0.33, 0.14, 0.31, 0.70, "BUSES", Tone::Panel),
    b(0.66, 0.14, 0.34, 0.70, "AUTOMATION / MACROS", Tone::Panel),
];
static ROUTING_ITEMS: &[HelpItem] = &[
    i("Header / tabs", "CHANNELS, BUSES, AUTOMATION and MACROS switch with 1-4, Tab or by clicking a tab; Esc closes (or cancels MIDI learn). All edits are live and undoable."),
    i("Channels", "Six rotary knobs per channel: SEND A (Delay bus), SEND B (Reverb bus) 0-100%, low-pass FILTER (OPEN = bypass), and sidechain DUCK source/depth/release. Drag vertically or wheel; Up/Down+Left/Right also edit."),
    i("Buses", "Shared wet-only Delay and Reverb sends: enable, SYNC/FREE time with division or ms, feedback, tone, reverb size/damp/pre-delay and return level. Returns join the master before Master FX and the limiter."),
    i("Automation / Macros", "Automation lanes (Volume, Pan, Filter, PWM) interpolate points over absolute song rows and hold first/last values. Eight macros write Master FX knobs, sends, filters, bus returns or duck depth; L learns a MIDI CC for the selected macro, U clears it."),
];
static ROUTING_KEYS: &[HelpKey] = &[
    k("1-4 / Tab", "Switch routing tab"),
    k("Up/Down", "Select knob / field / macro"),
    k("Left/Right", "Adjust value (Shift bigger)"),
    k("PgUp/PgDn", "Channel / lane; B swaps bus"),
    k("N / Ins / Del", "New lane / add / delete point"),
    k("T / [ ]", "Macro target kind / index"),
    k("L / U", "MIDI learn / clear mapping"),
    k("Esc", "Close routing"),
];

static MESSAGE_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.16, "MESSAGE HEADER + ?", Tone::Header),
    b(
        0.00,
        0.20,
        1.00,
        0.44,
        "MESSAGE / CONVERSION NOTES",
        Tone::Panel,
    ),
    b(0.00, 0.70, 1.00, 0.20, "OK [Enter/Space/Esc]", Tone::Accent),
];
static MESSAGE_ITEMS: &[HelpItem] = &[
    i("Header", "Title of the information or error message; `?` or F1 opens this help without dismissing it."),
    i("Message body", "Explains a result, save/export detail, conversion warning or error. Red text marks errors; wrapped lines read in order."),
    i("OK button", "Enter, Space or Esc closes the message; clicking OK works too. Read warnings before continuing."),
];
static MESSAGE_KEYS: &[HelpKey] = &[
    k("Enter/Space/Esc", "Close message"),
    k("?", "Open this help"),
];

// ---------------------------------------------------------------------------
// Topic lookup
// ---------------------------------------------------------------------------

static FILE_OPEN_SUMMARY: &str = "Pick an XM, MOD, S3M, IT, SID or .loomtrak file to load. S3M/IT/SID are converted on load and save as XM. Folders open with Enter or click; unsaved changes are confirmed first.";
static FILE_SAVE_SUMMARY: &str = "Save the song as standard FastTracker II XM 1.04. Enter a filename; saving over an existing file asks for confirmation.";
static FILE_PROJECT_SUMMARY: &str = "Save a native .loomtrak project containing the XM data plus the non-destructive Song Arranger matrix.";
static FILE_WAV_SUMMARY: &str = "Choose the destination filename for a 44.1 kHz 16-bit stereo WAV mixdown. Rendering runs on a background thread with progress.";
static FILE_PATTERN_WAV_SUMMARY: &str = "Export only the currently selected pattern/order slot as a 44.1 kHz stereo WAV once, using the live master, faders, mute and solo; other orders and arranger lanes are ignored.";
static FILE_MOD_SUMMARY: &str = "Choose the destination filename for a 4-channel ProTracker MOD export. Conversion limits and warnings are reported afterwards.";
static FILE_IMPORT_SUMMARY: &str = "Pick one or more WAV, MP3 or FLAC files to import into the selected instrument as new samples, or as new instruments from Add Instrument. Ctrl/Shift-click or Space marks files, Ctrl+A marks all, and GROUP IMPORTED (G) puts imported new instruments in a sidebar group. WAV supports 8/16/24/32-bit PCM and float; stereo files import as stereo.";

static FILE_MIDI_SUMMARY: &str = "Choose the destination .mid filename for a Standard MIDI File type 1 export. The scope (song, pattern or selection) was chosen in the Export MIDI dialog.";

static MIDI_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.10,
        "MIDI EXPORT HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.12, 1.00, 0.08, "SCOPE BUTTONS", Tone::Accent),
    b(
        0.00,
        0.23,
        1.00,
        0.25,
        "SCOPE DETAILS + CHANNEL FILTER",
        Tone::Panel,
    ),
    b(0.00, 0.51, 1.00, 0.19, "FORMAT NOTES", Tone::Panel),
    b(0.00, 0.78, 1.00, 0.20, "EXPORT / CANCEL", Tone::Header),
];
static MIDI_ITEMS: &[HelpItem] = &[
    i("Header", "Shows the MIDI export scope dialog; `?` or F1 opens this help."),
    i("Scope buttons", "SONG exports the full order list, PATTERN the current pattern, SELECTION the selected block. Click or press S/P/L; Left/Right cycles."),
    i("Scope details + channel filter", "Shows the chosen range and CURRENT CHANNEL ONLY (C). Selection scope uses only the selected channels and compacts rows to start at row 0."),
    i("Format notes", "SMF type 1, 96 PPQ, tempo from BPM, markers per order, note delay EDx, volume CC7, pan 8xx to CC10 and Program = instrument-1."),
    i("Footer actions", "EXPORT opens the destination file browser for a .mid filename; CANCEL or Esc closes without writing."),
];
static MIDI_KEYS: &[HelpKey] = &[
    k("S / P / L", "Pick song, pattern or block"),
    k("Left / Right", "Cycle scope"),
    k("C", "Toggle current channel only"),
    k("Enter", "Choose MIDI destination file"),
    k("Esc", "Cancel MIDI export"),
];

static ANALYSIS_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.10,
        "MIX ANALYSIS HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.11, 1.00, 0.08, "REPORT TABS", Tone::Accent),
    b(
        0.00,
        0.21,
        1.00,
        0.56,
        "METRICS + FEEDBACK REPORT",
        Tone::Panel,
    ),
    b(0.00, 0.80, 1.00, 0.08, "SCROLLBAR", Tone::Sidebar),
    b(
        0.00,
        0.88,
        1.00,
        0.10,
        "FOOTER / REFRESH / CLOSE",
        Tone::Header,
    ),
];
static ANALYSIS_ITEMS: &[HelpItem] = &[
    i("Header", "MIX ANALYSIS opens from the ORDERS screen ANALYZE button or Ctrl+Shift+A; `?` or F1 opens this help."),
    i("Report tabs", "MIX, SPECTRUM, MASKING, CLIPPING, STEMS and ARRANGE. Click a tab or use Left/Right, Tab, or 1-6."),
    i("Report pane", "Deterministic offline render using the current mixer and limiter snapshot; shows metrics, per-channel or per-order detail and feedback warnings with suggestions."),
    i("Scrollbar", "Long reports scroll with Up/Down, PgUp/PgDn, Home/End or the mouse wheel; the footer shows the visible line range."),
    i("Footer / refresh / close", "R recomputes the current tab after changing the song or mixer; CLOSE or Esc returns to the screen. Analysis never edits the song or undo history."),
];
static ANALYSIS_KEYS: &[HelpKey] = &[
    k("Left / Right", "Previous / next report tab"),
    k("1-6 / Tab", "Jump to analysis tab"),
    k("R", "Recompute current tab"),
    k("Up / Down", "Scroll one report line"),
    k("PgUp / PgDn", "Scroll one report page"),
    k("Home / End", "Top / bottom of report"),
    k("Esc / Enter", "Close mix analysis"),
];

pub fn topic(target: HelpTarget) -> HelpTopic {
    match target {
        HelpTarget::Pattern => HelpTopic {
            title: "PATTERN EDITOR",
            tagline: "Compose patterns by step or live recording",
            summary: "Write notes row by row or live-record while playing. EDIT (amber border) enters notes while stopped; REC (red border) captures MIDI/keyboard notes at the playhead.",
            blocks: PATTERN_BLOCKS,
            items: PATTERN_ITEMS,
            keys: PATTERN_KEYS,
        },
        HelpTarget::Instrument => HelpTopic {
            title: "INSTRUMENT EDITOR",
            tagline: "Shape volume/panning envelopes and sample maps",
            summary: "Define instrument behaviour: envelope points and flags, vibrato, a 96-note sample map and up to 16 mixed audio/Synth/Drum/FX/SID layers; double-click a layer to edit it, New picks a source type, and Starter Kit adds a kit sound as a layer.",
            blocks: INSTRUMENT_BLOCKS,
            items: INSTRUMENT_ITEMS,
            keys: INSTRUMENT_KEYS,
        },
        HelpTarget::Sample => HelpTopic {
            title: "SAMPLE EDITOR",
            tagline: "View, trim, loop and process audio samples",
            summary: "Inspect mono or stereo L/R waveforms, drag selection and loops, apply edits with undo (incl. stereo mid/side tools), and tune playback properties.",
            blocks: SAMPLE_BLOCKS,
            items: SAMPLE_ITEMS,
            keys: SAMPLE_KEYS,
        },
        HelpTarget::Orders => HelpTopic {
            title: "SONG SETTINGS & PATTERNS",
            tagline: "Tempo, engine, exports and pattern usage",
            summary: "Tune channels/speed/BPM/restart, switch the period engine, browse pattern usage and launch MIDI/WAV/MOD exports, Mix Analysis (ANALYZE, Ctrl+Shift+A) or Routing (ROUTE). Use the Arranger (Ctrl+Shift+M) to arrange slots and lanes.",
            blocks: ORDERS_BLOCKS,
            items: ORDERS_ITEMS,
            keys: ORDERS_KEYS,
        },
        HelpTarget::Arranger => HelpTopic {
            title: "SONG ARRANGER",
            tagline: "Layer patterns per channel without duplicating them",
            summary: "Every slot (song row) has one lane per channel: use the slot's primary pattern, borrow another pattern, or silence the lane. Lanes play in Song, Jam and WAV; .loomtrak keeps them.",
            blocks: ARRANGER_BLOCKS,
            items: ARRANGER_ITEMS,
            keys: ARRANGER_KEYS,
        },
        HelpTarget::Jam => HelpTopic {
            title: "LIVE JAM",
            tagline: "Color-coded clip & stem launcher with quantize",
            summary: "Launch clips on PAT/16r/32r/NOW boundaries, chain sequences (LOOP/SEQ), capture live sets into song orders (CAP -> APPLY), toggle STEMS mode for per-channel live muting, and jam on the clickable scale-locked pad strip.",
            blocks: JAM_BLOCKS,
            items: JAM_ITEMS,
            keys: JAM_KEYS,
        },
        HelpTarget::Grid => HelpTopic {
            title: "GRID STEP SEQUENCER",
            tagline: "Generic step grid over pattern channels",
            summary: "Create a GRID from an instrument group or built-in drum kit. Each column maps to one channel in a matching channel group while time runs top-to-bottom; steps write ordinary pattern notes with velocity and pitch into the current pattern, so playback and XM/MOD export need no special handling.",
            blocks: GRID_BLOCKS,
            items: GRID_ITEMS,
            keys: GRID_KEYS,
        },
        HelpTarget::HelpScreen => HelpTopic {
            title: "MANUAL / KEY REFERENCE",
            tagline: "Full-screen cheat sheet for LoomTrak",
            summary: "Click MANUAL inside the F1 help overlay to keep the complete keyboard, mouse, effect and engine reference on one page without leaving your editor.",
            blocks: HELP_BLOCKS,
            items: HELP_ITEMS,
            keys: HELP_KEYS,
        },
        HelpTarget::Tutorial => HelpTopic {
            title: "GUIDED TUTORIAL",
            tagline: "LoomTrak Academy in 10 short lessons",
            summary: "Interactive lessons cover transport, editing, blocks, FX Assist, instruments/samples, Orders/Arranger, Live Jam/mixer, files/export and the dual engine. OPEN buttons jump straight to each editor.",
            blocks: TUTORIAL_BLOCKS,
            items: TUTORIAL_ITEMS,
            keys: TUTORIAL_KEYS,
        },
        HelpTarget::Visualizer => HelpTopic {
            title: "VISUALIZER",
            tagline: "Watch every channel glow",
            summary: "Triggered oscilloscopes for every channel, an LED spectrum analyzer with peak hold, and a stereo vectorscope with phase correlation. Click a scope to mute its channel, or click the deck SCOPE box to switch it to a mini spectrum.",
            blocks: VIS_BLOCKS,
            items: VIS_ITEMS,
            keys: VIS_KEYS,
        },
        HelpTarget::FileOpen => HelpTopic {
            title: "OPEN MODULE / PROJECT",
            tagline: "Load XM, MOD, S3M, IT, SID or .loomtrak",
            summary: FILE_OPEN_SUMMARY,
            blocks: FILE_BLOCKS,
            items: FILE_ITEMS,
            keys: FILE_KEYS,
        },
        HelpTarget::FileSave => HelpTopic {
            title: "SAVE MODULE AS XM",
            tagline: "Write standard FastTracker II XM",
            summary: FILE_SAVE_SUMMARY,
            blocks: FILE_BLOCKS,
            items: FILE_ITEMS,
            keys: FILE_KEYS,
        },
        HelpTarget::FileSaveProject => HelpTopic {
            title: "SAVE LOOMTRAK PROJECT",
            tagline: "Keep arranger lanes natively",
            summary: FILE_PROJECT_SUMMARY,
            blocks: FILE_BLOCKS,
            items: FILE_ITEMS,
            keys: FILE_KEYS,
        },
        HelpTarget::FileExportWav => HelpTopic {
            title: "EXPORT SONG TO WAV",
            tagline: "Render a stereo mixdown",
            summary: FILE_WAV_SUMMARY,
            blocks: FILE_BLOCKS,
            items: FILE_ITEMS,
            keys: FILE_KEYS,
        },
        HelpTarget::FileExportPatternWav => HelpTopic {
            title: "EXPORT PATTERN TO WAV",
            tagline: "Render one pattern once",
            summary: FILE_PATTERN_WAV_SUMMARY,
            blocks: FILE_BLOCKS,
            items: FILE_ITEMS,
            keys: FILE_KEYS,
        },
        HelpTarget::FileExportMod => HelpTopic {
            title: "EXPORT AS PROTRACKER MOD",
            tagline: "Write a 4-channel 31-sample MOD",
            summary: FILE_MOD_SUMMARY,
            blocks: FILE_BLOCKS,
            items: FILE_ITEMS,
            keys: FILE_KEYS,
        },
        HelpTarget::FileExportMidi => HelpTopic {
            title: "EXPORT MIDI FILE",
            tagline: "Choose the destination .mid filename",
            summary: FILE_MIDI_SUMMARY,
            blocks: FILE_BLOCKS,
            items: FILE_ITEMS,
            keys: FILE_KEYS,
        },
        HelpTarget::FileImport => HelpTopic {
            title: "IMPORT AUDIO LAYER",
            tagline: "Turn an audio file into a tracker sample",
            summary: FILE_IMPORT_SUMMARY,
            blocks: FILE_BLOCKS,
            items: FILE_ITEMS,
            keys: FILE_KEYS,
        },
        HelpTarget::FxAssist => HelpTopic {
            title: "FX ASSIST",
            tagline: "Pick and tune XM effects without hex",
            summary: "Choose any of 40 effects (38 XM commands plus SID pulse-width and filter-cutoff automation) by name, adjust semantic parameters, and preview the exact effect byte before writing it.",
            blocks: FX_BLOCKS,
            items: FX_ITEMS,
            keys: FX_KEYS,
        },
        HelpTarget::PatternTools => HelpTopic {
            title: "PATTERN TOOLS",
            tagline: "Transform the selected block in one action",
            summary: "Fill Down, Reverse, Fade Out, Fade In, Echo, Log Interp, Humanize and Groove operate on the Pattern block selection. Adjust parameters, preview the bounds, then apply (undoable).",
            blocks: TOOLS_BLOCKS,
            items: TOOLS_ITEMS,
            keys: TOOLS_KEYS,
        },
        HelpTarget::SoundLab => HelpTopic {
            title: "SOUND LAB",
            tagline: "Design or edit instrument sources non-destructively",
            summary: LAB_SUMMARY,
            blocks: LAB_BLOCKS,
            items: LAB_ITEMS,
            keys: LAB_KEYS,
        },
        HelpTarget::WavExport => HelpTopic {
            title: "EXPORTING WAV",
            tagline: "Background mixdown with progress and safe cancel",
            summary: "The song is rendered on a worker thread with the mixer state captured when export starts. Progress, extended-loop mode and safe cancellation are shown while the UI stays responsive.",
            blocks: WAV_BLOCKS,
            items: WAV_ITEMS,
            keys: WAV_KEYS,
        },
        HelpTarget::LanePicker => HelpTopic {
            title: "LANE SOURCE PICKER",
            tagline: "Choose what plays in one Arranger cell",
            summary: LANE_SUMMARY,
            blocks: LANE_BLOCKS,
            items: LANE_ITEMS,
            keys: LANE_KEYS,
        },
        HelpTarget::ImportNotes => HelpTopic {
            title: "IMPORT NOTES",
            tagline: "What changed during S3M/IT/SID import",
            summary: IMPORT_NOTES_SUMMARY,
            blocks: IMPORT_NOTES_BLOCKS,
            items: IMPORT_NOTES_ITEMS,
            keys: IMPORT_NOTES_KEYS,
        },
        HelpTarget::SongList => HelpTopic {
            title: "SONG / SONGS IN FOLDER",
            tagline: "Song actions and folder picker",
            summary: SONG_LIST_SUMMARY,
            blocks: SONG_LIST_BLOCKS,
            items: SONG_LIST_ITEMS,
            keys: SONG_LIST_KEYS,
        },
        HelpTarget::SongInfo => HelpTopic {
            title: "SONG INFO",
            tagline: "Inspect metadata and song statistics",
            summary: "Read song identity and format details, engine/timing, structure, content and length; step through songs in the same folder; rename the module or edit the author/tracker field.",
            blocks: INFO_BLOCKS,
            items: INFO_ITEMS,
            keys: INFO_KEYS,
        },
        HelpTarget::AudioMonitor => HelpTopic {
            title: "AUDIO MONITOR & LIMITER",
            tagline: "Watch DSP load, peaks, clipping and protection",
            summary: "Live diagnostics for the audio engine: engine DSP load, pre-limiter peak, limiter gain reduction, limiter hits and hard-clip counters, plus controls to prevent clipping and the output device picker.",
            blocks: AUDIO_BLOCKS,
            items: AUDIO_ITEMS,
            keys: AUDIO_KEYS,
        },
        HelpTarget::AudioDevices => HelpTopic {
            title: "AUDIO OUTPUT DEVICE",
            tagline: "Choose where LoomTrak plays",
            summary: "Pick the audio output device. Switching keeps playback running, a device that disappears is rebuilt automatically, and the choice is remembered for the next start.",
            blocks: AUDIO_DEVICES_BLOCKS,
            items: AUDIO_DEVICES_ITEMS,
            keys: AUDIO_DEVICES_KEYS,
        },
        HelpTarget::AudioRecord => HelpTopic {
            title: "RECORD AUDIO",
            tagline: "Capture mic, line-in or wave into a sample",
            summary: "Choose an audio input, watch the live L/R meters and record straight into a new instrument or as a new sample on the current instrument. Stereo inputs stay stereo and the capture rate is folded into relative note/finetune.",
            blocks: RECORD_BLOCKS,
            items: RECORD_ITEMS,
            keys: RECORD_KEYS,
        },
        HelpTarget::SampleRender => HelpTopic {
            title: "RENDER TO SAMPLE",
            tagline: "Bounce a pattern, channel or song into a sample",
            summary: "Offline-render the current pattern, one soloed channel, or the whole song through the live mixer at stereo 44.1 kHz. The result becomes a new instrument or an extra sample, optionally normalized, with a 2:00 cap for songs.",
            blocks: RENDER_BLOCKS,
            items: RENDER_ITEMS,
            keys: RENDER_KEYS,
        },
        HelpTarget::MidiExport => HelpTopic {
            title: "EXPORT MIDI",
            tagline: "Write song, pattern or selection as SMF",
            summary: "Choose Song, Pattern or Selection and optionally Current Channel Only, then pick a .mid destination. Arrangement lanes are flattened for Song scope; Selection compacts the selected rows and channels to start at row 0.",
            blocks: MIDI_BLOCKS,
            items: MIDI_ITEMS,
            keys: MIDI_KEYS,
        },
        HelpTarget::MixAnalysis => HelpTopic {
            title: "MIX ANALYSIS",
            tagline: "Measure loudness, spectrum, masking and stems",
            summary: "Read-only offline analysis with MIX, SPECTRUM, MASKING, CLIPPING, STEMS and ARRANGE tabs. Each report computes through the real engine using the current mixer and limiter state and includes actionable feedback.",
            blocks: ANALYSIS_BLOCKS,
            items: ANALYSIS_ITEMS,
            keys: ANALYSIS_KEYS,
        },
        HelpTarget::MasterFx => HelpTopic {
            title: "MASTER FX RACK",
            tagline: "Stereo Drive/Crush, Ping-Pong Delay & Reverb",
            summary: "Master bus effects processed before the limiter so playback and WAV export match. Left/Right selects a knob, L arms MIDI learn for it, U clears the mapping. Stored in .loomtrak (MFX1).",
            blocks: MASTER_FX_BLOCKS,
            items: MASTER_FX_ITEMS,
            keys: MASTER_FX_KEYS,
        },
        HelpTarget::Routing => HelpTopic {
            title: "ROUTING & AUTOMATION",
            tagline: "Sends, sidechain, envelopes and macros",
            summary: "Route channels to shared Delay/Reverb buses, per-channel low-pass filters, sidechain ducking, song-row volume/pan/filter/PWM automation and 8 macros. Undoable; saved in .loomtrak (MIXR).",
            blocks: ROUTING_BLOCKS,
            items: ROUTING_ITEMS,
            keys: ROUTING_KEYS,
        },
        HelpTarget::Confirm => HelpTopic {
            title: "CONFIRM ACTION",
            tagline: "Approve or cancel a consequential action",
            summary: "A confirmation question appears before discarding changes, overwriting files, deleting samples, replacing the Starter Kit instruments or choosing how to import multiple dropped audio files (grouped or separately). `?` or F1 explains this dialog.",
            blocks: CONFIRM_BLOCKS,
            items: CONFIRM_ITEMS,
            keys: CONFIRM_KEYS,
        },
        HelpTarget::Prompt => HelpTopic {
            title: "TEXT PROMPT",
            tagline: "Rename a module, instrument, sample or author",
            summary: "Type a new string within the shown character limit. The dialog remembers the original value if you cancel with Esc or Cancel.",
            blocks: PROMPT_BLOCKS,
            items: PROMPT_ITEMS,
            keys: PROMPT_KEYS,
        },
        HelpTarget::Message => HelpTopic {
            title: "MESSAGE",
            tagline: "Information, export summary or error details",
            summary: "Displays info, save/export details, conversion warnings or an error. Read the lines, then close with OK (Enter, Space or Esc).",
            blocks: MESSAGE_BLOCKS,
            items: MESSAGE_ITEMS,
            keys: MESSAGE_KEYS,
        },
    }
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

const MODAL_W: i32 = 924;
const MODAL_H: i32 = 500;

fn spot(spots: &mut Vec<Hotspot>, x: i32, y: i32, w: i32, h: i32, action: Action) {
    spots.push(Hotspot { x, y, w, h, action });
}

fn darken(f: &mut Frame, factor: f32) {
    for p in f.px.iter_mut() {
        let r = ((*p >> 16) & 0xFF) as f32 * factor;
        let g = ((*p >> 8) & 0xFF) as f32 * factor;
        let b = (*p & 0xFF) as f32 * factor;
        *p = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
    }
}

fn tone_colors(tone: Tone) -> (u32, u32, u32) {
    match tone {
        Tone::Header => (0x001850, LBLUE, WHITE),
        Tone::Panel => (0x0A1430, 0x3A5A8A, LGRAY),
        Tone::Accent => (0x2A2400, YELLOW, YELLOW),
        Tone::Sidebar => (0x101828, 0x4A6A9A, LCYAN),
        Tone::Status => (0x000044, PANEL_LINE, LGRAY),
        Tone::Danger => (0x3A0A0A, LRED, LRED),
        Tone::Good => (0x0A2A14, LGREEN, LGREEN),
        Tone::Muted => (0x0A0A12, PANEL_LINE_DIM, DGRAY),
    }
}

/// Hand-written deeper help pages for the selected topics. Topics without an
/// entry fall back to a generated detail page with the legend text, screen
/// summary, shortcuts and related entries.
pub fn details(target: HelpTarget) -> &'static [HelpDetail] {
    match target {
        HelpTarget::Pattern => PATTERN_DETAILS,
        HelpTarget::Instrument => INSTRUMENT_DETAILS,
        HelpTarget::Sample => SAMPLE_DETAILS,
        HelpTarget::Orders => ORDERS_DETAILS,
        HelpTarget::Arranger => ARRANGER_DETAILS,
        HelpTarget::Jam => JAM_DETAILS,
        HelpTarget::Grid => GRID_DETAILS,
        HelpTarget::HelpScreen => HELP_SCREEN_DETAILS,
        HelpTarget::Tutorial => TUTORIAL_DETAILS,
        HelpTarget::Visualizer => VIS_DETAILS,
        _ => &[],
    }
}

fn detail_for(target: HelpTarget, item: usize) -> Option<&'static HelpDetail> {
    details(target).get(item)
}

fn draw_map_block(
    f: &mut Frame,
    map_x: i32,
    map_y: i32,
    map_w: i32,
    map_h: i32,
    block: &HelpBlock,
    num: usize,
    spots: &mut Vec<Hotspot>,
) {
    let bx = map_x + (block.x * map_w as f32).round() as i32;
    let by = map_y + (block.y * map_h as f32).round() as i32;
    let mut bw = (block.w * map_w as f32).round() as i32;
    let mut bh = (block.h * map_h as f32).round() as i32;
    if bw < 8 {
        bw = 8;
    }
    if bh < 8 {
        bh = 8;
    }
    if bx + bw > map_x + map_w - 1 {
        bw = (map_x + map_w - 1 - bx).max(8);
    }
    if by + bh > map_y + map_h - 1 {
        bh = (map_y + map_h - 1 - by).max(8);
    }
    let (fill, border, text_col) = tone_colors(block.tone);
    f.fill(bx, by, bw, bh, fill);
    f.rect(bx, by, bw, bh, border);

    // Numbered pin, always visible even in tiny blocks.
    let badge_w = 16;
    let badge_h = 11;
    let badge_x = bx + 2;
    let badge_y = by + ((bh - badge_h) / 2).clamp(0, (bh - badge_h).max(0));
    f.fill(badge_x, badge_y, badge_w, badge_h, YELLOW);
    f.rect(badge_x, badge_y, badge_w, badge_h, WHITE);
    let num_txt = num.to_string();
    let nx = badge_x + (badge_w - num_txt.chars().count() as i32 * 8).max(0) / 2;
    f.text(nx, badge_y + 1, &num_txt, BLACK);

    let tx = badge_x + badge_w + 3;
    let avail = ((bx + bw - tx - 2) / 8).max(0) as usize;
    if avail >= 3 {
        let ty = by + (bh - 8) / 2;
        f.text_lim(tx, ty, block.label, text_col, avail);
    }
    spot(
        spots,
        bx,
        by,
        bw,
        bh,
        Action::ContextHelpItem(num.saturating_sub(1)),
    );
}

fn draw_footer(
    f: &mut Frame,
    app: &App,
    state: &ContextHelpState,
    x: i32,
    fy: i32,
    spots: &mut Vec<Hotspot>,
    tip: &str,
    back: bool,
) {
    let mut left = x + 12;
    let back_w = 86;
    if back && (state.detail_item.is_some() || state.full_manual) {
        f.button(left, fy, back_w, 18, "BACK [Esc]", WHITE, 0x000066, true);
        spot(spots, left, fy, back_w, 18, Action::ContextHelpBack);
        left += back_w + 6;
    }
    f.button(left, fy, 68, 18, "< PREV", WHITE, 0x000066, false);
    spot(spots, left, fy, 68, 18, Action::ContextHelpPrev);
    left += 74;
    f.button(left, fy, 68, 18, "NEXT >", WHITE, 0x000066, false);
    spot(spots, left, fy, 68, 18, Action::ContextHelpNext);
    left += 74;

    let mut right = x + MODAL_W - 12;
    let close_w = 92;
    right -= close_w;
    f.button(right, fy, close_w, 18, "CLOSE [F1]", WHITE, 0x000066, false);
    spot(spots, right, fy, close_w, 18, Action::ContextHelpClose);

    if app.dialog.is_none() && !state.full_manual {
        let manual_w = 76;
        right -= 6 + manual_w;
        f.button(right, fy, manual_w, 18, "MANUAL", WHITE, 0x000066, false);
        spot(spots, right, fy, manual_w, 18, Action::ContextHelpFull);
        let tour_w = 62;
        right -= 6 + tour_w;
        f.button(right, fy, tour_w, 18, "TOUR", WHITE, 0x000066, false);
        spot(spots, right, fy, tour_w, 18, Action::ContextHelpTour);
    } else if state.origin_topic != state.target {
        let tab_w = 82;
        right -= 6 + tab_w;
        f.button(right, fy, tab_w, 18, "TAB HELP", WHITE, 0x000066, false);
        spot(spots, right, fy, tab_w, 18, Action::ContextHelpOrigin);
    }
    let tip_x = left + 6;
    let tip_chars = ((right - 8 - tip_x) / 8).max(8) as usize;
    f.text_lim(tip_x, fy + 5, tip, 0x6688AA, tip_chars);
}

fn draw_detail(
    f: &mut Frame,
    app: &App,
    state: &ContextHelpState,
    item_idx: usize,
    x: i32,
    y: i32,
    spots: &mut Vec<Hotspot>,
) {
    let page = topic(state.target);
    let Some(item) = page.items.get(item_idx) else {
        return;
    };
    let detail = detail_for(state.target, item_idx);

    // Header.
    f.fill(x + 3, y + 3, MODAL_W, MODAL_H, BLACK);
    f.fill(x, y, MODAL_W, MODAL_H, PANEL_BG);
    f.rect(x, y, MODAL_W, MODAL_H, WHITE);
    f.fill(x + 1, y + 1, MODAL_W - 2, 15, PANEL_HEAD);
    let head = format!("? HELP DETAIL  -  {}  >  {}", page.title, item.title);
    f.text_lim(x + 8, y + 4, &head, YELLOW, ((MODAL_W - 170) / 8) as usize);
    let nav = state.nav_label();
    f.text(
        x + MODAL_W - 10 - nav.chars().count() as i32 * 8,
        y + 4,
        &nav,
        LCYAN,
    );
    f.hline(x + 1, y + 16, MODAL_W - 2, PANEL_LINE);

    let lx = x + 12;
    let lw = 584;
    let rx = x + 12 + lw + 12;
    let rw = MODAL_W - 24 - lw - 12;
    let footer_y = y + MODAL_H - 34;
    let content_limit = footer_y - 6;

    // ---- Left column: article -------------------------------------------
    let mut cy = y + 24;
    let from_tab = if state.origin_topic == state.target {
        String::new()
    } else {
        format!("  |  TAB: {}", topic(state.origin_topic).title)
    };
    f.text_lim(
        lx,
        cy,
        &format!("{}  >  {}{}", page.title, item.title, from_tab),
        LBLUE,
        (lw / 8) as usize,
    );
    cy += 14;
    if item.title.chars().count() <= 34 {
        f.text_scaled(lx, cy, item.title, YELLOW, 2);
        cy += 22;
    } else {
        f.text(lx, cy, item.title, YELLOW);
        cy += 12;
    }
    f.hline(lx, cy, lw, PANEL_LINE_DIM);
    cy += 8;

    let max_chars = (lw / 8) as usize - 2;
    let line_h = 10;
    // Lead description (same short text as the overview legend).
    for line in wrap_text(item.text, max_chars) {
        if cy + line_h > content_limit {
            break;
        }
        f.text(lx, cy, &line, WHITE);
        cy += line_h;
    }
    cy += 5;

    if let Some(det) = detail {
        f.text(lx, cy, "DEEP DIVE", LBLUE);
        cy += 12;
        for line in wrap_text(det.body, max_chars) {
            if cy + line_h > content_limit {
                break;
            }
            f.text(lx, cy, &line, LGRAY);
            cy += line_h;
        }
        cy += 6;

        if !det.steps.is_empty() && cy + 12 < content_limit {
            f.text(lx, cy, "HOW TO USE", LBLUE);
            cy += 12;
            for (idx, step) in det.steps.iter().enumerate() {
                let prefix = format!("{}. ", idx + 1);
                let wrapped = wrap_text(step, max_chars - 3);
                for (line_idx, line) in wrapped.iter().enumerate() {
                    if cy + line_h > content_limit {
                        break;
                    }
                    if line_idx == 0 {
                        f.text(lx, cy, &prefix, YELLOW);
                    }
                    f.text(lx + 24, cy, line, LCYAN);
                    cy += line_h;
                }
                cy += 2;
            }
        }
        cy += 4;
        if !det.tip.is_empty() && cy + 12 < content_limit {
            f.text(lx, cy, "TIP", YELLOW);
            cy += 12;
            for line in wrap_text(det.tip, max_chars) {
                if cy + line_h > content_limit {
                    break;
                }
                f.text(lx, cy, &line, YELLOW);
                cy += line_h;
            }
        }
    } else {
        let about = if state.target.is_dialog() {
            "ABOUT THIS DIALOG"
        } else {
            "ABOUT THIS SCREEN"
        };
        f.text(lx, cy, about, LBLUE);
        cy += 12;
        for line in wrap_text(page.summary, max_chars) {
            if cy + line_h > content_limit {
                break;
            }
            f.text(lx, cy, &line, LGRAY);
            cy += line_h;
        }
        cy += 8;
        f.text_lim(
            lx,
            cy,
            "Use the related areas and shortcuts on the right to explore.",
            0x6688AA,
            max_chars,
        );
    }

    // ---- Right column: related entries + shortcuts ----------------------
    let mut ry = y + 24;
    f.text(rx, ry, "RELATED AREAS", LBLUE);
    ry += 13;
    for (idx, entry) in page.items.iter().enumerate() {
        let row_h = 16;
        if ry + row_h > content_limit {
            break;
        }
        let active = idx == item_idx;
        let bg = if active { 0x002B55 } else { 0x000018 };
        let border = if active { YELLOW } else { PANEL_LINE_DIM };
        let title_col = if active { YELLOW } else { LCYAN };
        f.fill(rx, ry, rw, row_h - 2, bg);
        f.rect(rx, ry, rw, row_h - 2, border);
        let ntxt = (idx + 1).to_string();
        f.fill(
            rx + 3,
            ry + 2,
            15,
            10,
            if active { YELLOW } else { 0x223355 },
        );
        f.rect(
            rx + 3,
            ry + 2,
            15,
            10,
            if active { WHITE } else { PANEL_LINE },
        );
        let nx = rx + 3 + (15 - ntxt.chars().count() as i32 * 8).max(0) / 2;
        f.text(nx, ry + 3, &ntxt, if active { BLACK } else { LGRAY });
        f.text_lim(
            rx + 23,
            ry + 3,
            entry.title,
            title_col,
            ((rw - 27) / 8) as usize,
        );
        spot(spots, rx, ry, rw, row_h, Action::ContextHelpItem(idx));
        ry += row_h;
    }
    ry += 6;
    if ry + 14 < content_limit {
        f.hline(rx, ry, rw, PANEL_LINE_DIM);
        ry += 6;
        f.text(rx, ry, "SHORTCUTS", LBLUE);
        ry += 13;
        for key in page.keys.iter().take(9) {
            if ry + 20 > content_limit {
                break;
            }
            f.text_lim(rx, ry, key.keys, YELLOW, (rw / 8) as usize);
            ry += 9;
            f.text_lim(rx + 4, ry, key.desc, LGRAY, ((rw - 4) / 8) as usize);
            ry += 11;
        }
    }

    draw_footer(
        f,
        app,
        state,
        x,
        footer_y,
        spots,
        "Click related area; Esc goes back.",
        true,
    );
}

/// Draw the complete contextual help overlay (darkens everything below it).
pub fn draw(f: &mut Frame, app: &App, state: &ContextHelpState, spots: &mut Vec<Hotspot>) {
    darken(f, 0.44);
    let x = (SCREEN_W as i32 - MODAL_W) / 2;
    let y = (SCREEN_H as i32 - MODAL_H) / 2;
    if state.full_manual {
        f.fill(x + 3, y + 3, MODAL_W, MODAL_H, BLACK);
        f.fill(x, y, MODAL_W, MODAL_H, PANEL_BG);
        f.rect(x, y, MODAL_W, MODAL_H, WHITE);
        f.fill(x + 1, y + 1, MODAL_W - 2, 15, PANEL_HEAD);
        f.text(
            x + 8,
            y + 4,
            "? FULL MANUAL - KEYS, MOUSE & REFERENCE",
            YELLOW,
        );
        let nav = state.nav_label();
        f.text(
            x + MODAL_W - 10 - nav.chars().count() as i32 * 8,
            y + 4,
            &nav,
            LCYAN,
        );
        f.hline(x + 1, y + 16, MODAL_W - 2, PANEL_LINE);
        // Two framed quick-reference panes with a mid divider so sections
        // are effortless to scan at a glance.
        let pane_y = y + 21;
        let pane_h = MODAL_H - 59;
        let left_w = 442;
        let right_x = x + 10 + left_w + 8;
        let right_w = MODAL_W - 10 - left_w - 18;
        f.fill(x + 10, pane_y, left_w, pane_h, 0x000818);
        f.rect(x + 10, pane_y, left_w, pane_h, PANEL_LINE_DIM);
        f.fill(right_x, pane_y, right_w, pane_h, 0x000818);
        f.rect(right_x, pane_y, right_w, pane_h, PANEL_LINE_DIM);
        let mid_y = y + 296;
        f.hline(x + 16, mid_y, left_w - 12, PANEL_LINE_DIM);
        f.hline(right_x + 6, mid_y, right_w - 12, PANEL_LINE_DIM);
        super::render::help::draw_help_columns(f, x + 18, y + 26, 450, 52, 9, 9, y + 301);
        let fy = y + MODAL_H - 28;
        f.hline(x + 1, fy - 6, MODAL_W - 2, PANEL_LINE_DIM);
        draw_footer(
            f,
            app,
            state,
            x,
            fy,
            spots,
            "Esc/BACK returns to topic help; F1 closes overlay",
            true,
        );
        return;
    }
    if let Some(item_idx) = state.detail_item {
        draw_detail(f, app, state, item_idx, x, y, spots);
        return;
    }
    let page = topic(state.target);

    // Window frame + header.
    f.fill(x + 3, y + 3, MODAL_W, MODAL_H, BLACK);
    f.fill(x, y, MODAL_W, MODAL_H, PANEL_BG);
    f.rect(x, y, MODAL_W, MODAL_H, WHITE);
    f.fill(x + 1, y + 1, MODAL_W - 2, 15, PANEL_HEAD);
    let head = if state.origin_topic != state.target {
        format!(
            "? CONTEXT HELP  -  {}  (opened from {})",
            page.title,
            topic(state.origin_topic).title
        )
    } else {
        format!("? CONTEXT HELP  -  {}", page.title)
    };
    f.text_lim(x + 8, y + 4, &head, YELLOW, ((MODAL_W - 170) / 8) as usize);
    let nav = state.nav_label();
    f.text(
        x + MODAL_W - 10 - nav.chars().count() as i32 * 8,
        y + 4,
        &nav,
        LCYAN,
    );
    f.hline(x + 1, y + 16, MODAL_W - 2, PANEL_LINE);

    // ---- Left column: annotated visual map + shortcuts ------------------
    let lx = x + 12;
    let lw = 386;
    let ly = y + 24;
    f.text(lx, ly, "SCREEN MAP", LBLUE);
    f.text_lim(
        lx + 104,
        ly,
        "- click pins/rows for detail ->",
        0x557799,
        34,
    );
    let map_x = lx;
    let map_y = y + 38;
    let map_w = lw;
    let map_h = 226;
    f.fill(map_x, map_y, map_w, map_h, 0x000008);
    f.rect(map_x, map_y, map_w, map_h, PANEL_LINE);
    for (idx, block) in page.blocks.iter().enumerate() {
        draw_map_block(f, map_x, map_y, map_w, map_h, block, idx + 1, spots);
    }

    let sy = map_y + map_h + 8;
    f.hline(lx, sy, lw, PANEL_LINE_DIM);
    f.text(lx, sy + 6, "KEY SHORTCUTS", LBLUE);
    for (idx, key) in page.keys.iter().take(9).enumerate() {
        let ry = sy + 20 + idx as i32 * 11;
        f.fill(lx, ry - 1, 124, 10, 0x000030);
        f.rect(lx, ry - 1, 124, 10, PANEL_LINE_DIM);
        f.text_lim(lx + 3, ry, key.keys, YELLOW, 15);
        f.text_lim(lx + 130, ry, key.desc, LGRAY, 31);
    }
    let nav_y = y + MODAL_H - 56;
    f.text_lim(
        lx,
        nav_y,
        "Left/Right or wheel: switch topics.",
        0x6688AA,
        46,
    );
    f.text_lim(
        lx,
        nav_y + 12,
        "Click a pin/row or press 1-9 for details.",
        0x6688AA,
        46,
    );

    // ---- Right column: tagline, summary, numbered legend ----------------
    let rx = x + 12 + lw + 12;
    let rw = MODAL_W - 24 - lw - 12;
    let mut cy = y + 24;
    f.text_lim(rx, cy, page.tagline, YELLOW, (rw / 8) as usize);
    cy += 12;
    for line in wrap_text(page.summary, 60).iter().take(3) {
        f.text_lim(rx, cy, line, WHITE, (rw / 8) as usize);
        cy += 10;
    }
    cy += 4;
    f.hline(rx, cy, rw, PANEL_LINE_DIM);
    cy += 8;

    let footer_y = y + MODAL_H - 34;
    let content_limit = footer_y - 6;
    for (idx, item) in page.items.iter().enumerate() {
        let num = idx + 1;
        let need = 12 + 10 + 5;
        if cy + need > content_limit {
            break;
        }
        let row_top = cy;
        // Numbered badge matching the map pin.
        let badge_w = 16;
        f.fill(rx, cy, badge_w, 11, YELLOW);
        f.rect(rx, cy, badge_w, 11, WHITE);
        let ntxt = num.to_string();
        let nx = rx + (badge_w - ntxt.chars().count() as i32 * 8).max(0) / 2;
        f.text(nx, cy + 1, &ntxt, BLACK);
        f.text_lim(rx + 20, cy + 1, item.title, LCYAN, ((rw - 20) / 8) as usize);
        f.text(rx + rw - 8, cy + 1, ">", LBLUE);
        cy += 12;
        let lines = wrap_text(item.text, 58);
        for line in lines {
            if cy + 10 > content_limit {
                break;
            }
            f.text_lim(rx + 20, cy, &line, LGRAY, ((rw - 20) / 8) as usize);
            cy += 10;
        }
        spot(
            spots,
            rx,
            row_top,
            rw,
            (cy - row_top).max(11),
            Action::ContextHelpItem(idx),
        );
        cy += 5;
    }

    let tip = if app.dialog.is_some() {
        "Close help to return to the dialog underneath."
    } else {
        "Click a pin/row to open details; F1/Esc closes."
    };
    draw_footer(f, app, state, x, footer_y, spots, tip, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_help_topic_is_complete_and_balanced() {
        for &target in HelpTarget::ALL {
            let t = topic(target);
            assert!(!t.title.is_empty(), "empty title for {target:?}");
            assert!(!t.tagline.is_empty(), "empty tagline for {target:?}");
            assert!(!t.summary.is_empty(), "empty summary for {target:?}");
            assert!(!t.items.is_empty(), "no items for {target:?}");
            assert!(!t.keys.is_empty(), "no keys for {target:?}");
            assert_eq!(
                t.blocks.len(),
                t.items.len(),
                "map pins/items mismatch for {target:?}"
            );
            assert!(
                t.blocks.len() <= 10,
                "too many legend items for {target:?}: {}",
                t.blocks.len()
            );
            for block in t.blocks {
                assert!(
                    block.x >= 0.0
                        && block.y >= 0.0
                        && block.w > 0.0
                        && block.h > 0.0
                        && block.x + block.w <= 1.001
                        && block.y + block.h <= 1.001,
                    "map block out of bounds in {target:?}: {}",
                    block.label
                );
            }
        }
    }

    #[test]
    fn every_help_topic_fits_its_columns() {
        // Mirror draw()'s layout estimate to catch text overflow in tests.
        for &target in HelpTarget::ALL {
            let t = topic(target);
            let summary_lines = wrap_text(t.summary, 60).len().min(3) as i32;
            let mut cy = 12 + summary_lines * 10 + 4 + 8;
            for item in t.items {
                let lines = wrap_text(item.text, 58).len() as i32;
                cy += 12 + lines * 10 + 5;
            }
            assert!(
                cy <= MODAL_H - 34 - 6 - 24,
                "help legend too tall for {target:?}: {cy} > {}",
                MODAL_H - 34 - 6 - 24
            );
            for key in t.keys {
                assert!(
                    key.keys.chars().count() <= 15,
                    "shortcut key too long for {target:?}: {}",
                    key.keys
                );
                assert!(
                    key.desc.chars().count() <= 31,
                    "shortcut description too long for {target:?}: {}",
                    key.desc
                );
            }
            assert!(t.keys.len() <= 9, "too many shortcuts for {target:?}");
        }
    }

    #[test]
    fn topic_cycle_visits_screens_and_dialog_topic() {
        let mut state = ContextHelpState::new(HelpTarget::Pattern);
        assert_eq!(state.target, HelpTarget::Pattern);
        state.step(1);
        assert_eq!(state.target, HelpTarget::Instrument);
        state.step(-1);
        assert_eq!(state.target, HelpTarget::Pattern);

        let mut over_dialog = ContextHelpState::new(HelpTarget::SoundLab);
        assert!(over_dialog.dialog_topic == Some(HelpTarget::SoundLab));
        assert_eq!(over_dialog.position(), HelpTarget::SCREEN_TOPICS.len());
        over_dialog.step(1);
        assert_eq!(over_dialog.target, HelpTarget::Pattern);
        over_dialog.step(-1);
        assert_eq!(over_dialog.target, HelpTarget::SoundLab);
    }

    #[test]
    fn help_details_match_items_and_fit_the_article_column() {
        for &target in HelpTarget::ALL {
            let ds = details(target);
            if ds.is_empty() {
                continue;
            }
            let t = topic(target);
            assert_eq!(
                ds.len(),
                t.items.len(),
                "detail/item mismatch for {target:?}"
            );
            for (idx, (det, item)) in ds.iter().zip(t.items.iter()).enumerate() {
                assert!(
                    !det.body.is_empty(),
                    "empty detail body for {target:?} item {idx}"
                );
                assert!(
                    !det.steps.is_empty(),
                    "no detail steps for {target:?} item {idx}"
                );
                assert!(
                    !det.tip.is_empty(),
                    "no detail tip for {target:?} item {idx}"
                );
                assert!(
                    !det.body.contains("**") && !det.body.contains('`'),
                    "markdown leaked into detail body for {target:?} item {idx}"
                );
                assert!(
                    !det.tip.contains("**") && !det.tip.contains('`'),
                    "markdown leaked into detail tip for {target:?} item {idx}"
                );
                // Rough column-fit estimate mirroring draw_detail().
                let lw = 584;
                let max_chars = (lw / 8) as usize - 2;
                let title_h = if item.title.chars().count() <= 34 {
                    22
                } else {
                    12
                };
                let mut used = 24 + 14 + title_h + 8;
                used += wrap_text(item.text, max_chars).len() as i32 * 10 + 5;
                used += 12;
                used += wrap_text(det.body, max_chars).len() as i32 * 10 + 6;
                used += 12;
                for step in det.steps {
                    used += wrap_text(step, max_chars - 3).len() as i32 * 10 + 2;
                }
                used += 4 + 12;
                used += wrap_text(det.tip, max_chars).len() as i32 * 10;
                let limit = MODAL_H - 34 - 6;
                assert!(
                    used <= limit,
                    "detail article overflows for {target:?} item {idx}: {used} > {limit}"
                );
            }
        }
    }

    #[test]
    fn map_pins_align_with_their_numbered_guide_items() {
        // Every map pin must open the guide item for the same region; clicking
        // a pin labelled STATUS BAR must not open e.g. Paint/note/FX.
        const PAIRS: &[(&str, &str)] = &[
            ("top bar", "top bar"),
            ("sidebar", "sidebar"),
            ("status bar", "status bar"),
            ("scale", "scale lock"),
            ("channel bar", "channel bar"),
            ("arranger actions", "arranger actions"),
            ("grid controls", "grid controls"),
            ("16-step column grid", "column grid"),
            ("sample map", "sample map"),
            ("envelope graph", "envelope graph"),
            ("clip grid", "clip grid"),
            ("channel scopes", "channel scopes"),
            ("spectrum", "spectrum"),
            ("stereo", "stereo"),
            ("order list", "order list"),
        ];
        for &target in HelpTarget::ALL {
            let t = topic(target);
            for (block, item) in t.blocks.iter().zip(t.items.iter()) {
                let label = block.label.to_ascii_lowercase();
                let title = item.title.to_ascii_lowercase();
                for &(pin_word, item_word) in PAIRS {
                    if label.contains(pin_word) {
                        assert!(
                            title.contains(item_word),
                            "map pin '{}' maps to unrelated guide item '{}' in {target:?}",
                            block.label,
                            item.title
                        );
                    }
                }
            }
        }
        let grid = topic(HelpTarget::Grid);
        assert_eq!(grid.items[3].title, "Sidebar");
        assert_eq!(grid.items[4].title, "Status bar");
        assert!(details(HelpTarget::Grid)[4]
            .body
            .to_ascii_lowercase()
            .contains("status bar"));

        let jam = topic(HelpTarget::Jam);
        assert_eq!(jam.blocks.len(), jam.items.len());
        assert_eq!(jam.items[2].title, "Jam panel");
        assert_eq!(jam.items[3].title, "Scale lock");
        assert_eq!(jam.items[4].title, "Sidebar");
        assert_eq!(jam.items[5].title, "Status bar");
    }

    #[test]
    fn detail_state_navigates_items_and_returns_to_overview() {
        let mut state = ContextHelpState::new(HelpTarget::Arranger);
        assert_eq!(state.origin_topic, HelpTarget::Arranger);
        assert!(!state.back());
        assert!(!state.step_item(1));
        assert!(state.open_item(1));
        assert_eq!(state.detail_item, Some(1));
        assert_eq!(state.nav_label(), "DETAIL 02/06");
        assert!(state.step_item(1));
        assert_eq!(state.detail_item, Some(2));
        assert!(state.step_item(-3));
        assert_eq!(state.detail_item, Some(5));
        assert!(state.step_item(1));
        assert_eq!(state.detail_item, Some(0));
        state.step(1);
        assert_eq!(state.target, HelpTarget::Jam);
        assert_eq!(state.detail_item, None);
        assert!(state.open_item(0));
        assert!(state.back());
        assert_eq!(state.detail_item, None);

        // A dialog-origin switch returns to the underlying tab topic.
        let mut over_dialog = ContextHelpState::new(HelpTarget::LanePicker);
        over_dialog.origin_topic = HelpTarget::Arranger;
        over_dialog.open_item(0);
        over_dialog.jump_to_origin();
        assert_eq!(over_dialog.target, HelpTarget::Arranger);
        assert_eq!(over_dialog.detail_item, None);
        assert_eq!(over_dialog.dialog_topic, Some(HelpTarget::LanePicker));
    }
}
