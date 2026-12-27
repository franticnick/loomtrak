//! Application state, editing operations, file workflows and action dispatch.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::audiofile;
use crate::demo::build_demo_song;
use crate::engine::{
    Engine, PlayMode, DEFAULT_CHANNEL_PAN, DEFAULT_CHANNEL_VOLUME, DEFAULT_CHANNEL_WIDTH,
    DEFAULT_MASTER_VOLUME, MAX_CHANNEL_PAN, MAX_CHANNEL_VOLUME, MAX_CHANNEL_WIDTH,
    MAX_MASTER_VOLUME,
};
use crate::model::*;
use crate::save_module;
use crate::starter;
use crate::synth;
use crate::wavexport::{self, WavExportHandle, WavExportOutcome};

use super::context_help::{ContextHelpState, HelpTarget};
use super::fx_assist::{self, FxAssistState};
use super::layout::*;
use super::pattern_tools::{ParamKind, PatternToolsState, ToolKind};
use super::sound_lab::SoundLabState;
use super::theme::Theme;
use super::tutorial;
use super::visualizer::VisState;

mod actions;
mod ai_assist_ops;
mod analysis_ops;
pub use ai_assist_ops::{
    ai_chat_lines, AiAssistState, AiChatEntry, AiField, AiPendingWrite, AiTab, AiWorkerEvent,
    AI_CHAT_LOG_H, AI_FIELD_MAX_VIS, AI_LOG_VISIBLE, AI_MODAL_H, AI_MODAL_W, AI_PROMPT_MAX_VIS,
    AI_PROVIDER_PRESETS, AI_STARTER_PROMPTS,
};
pub(crate) use analysis_ops::{analysis_visible_lines, MIX_ANALYSIS_TABS};
mod arranger;
mod autosave;
mod background;
mod editing;
mod files;
mod fx_assist_ops;
pub(super) mod grid_ops;
mod groups;
mod instrument_groups;
mod layers;
mod pattern_tools_ops;
mod playback;
mod record_render;
mod routing_ops;
mod samples;
mod scale_editor;
mod welcome;
pub use welcome::{UpdateEvent, UpdateStatus, MAX_RECENT_PROJECTS, PROJECT_TEMPLATES};
mod sound_lab_ops;
mod undo;

/// Upper bound for the Renoise-style edit step (rows skipped after entering
/// a note or note-off). `0` keeps the cursor on the current row.
pub const MAX_EDIT_STEP: usize = 64;

/// Status-bar reminder shown when browsing detaches playback follow.
pub const FOLLOW_PAUSED_HINT: &str = "Follow paused - dbl-click order jumps, Ctrl+F resumes";

/// Which mixer parameter the sidebar channel strips edit/drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixerMode {
    Volume,
    Pan,
    Width,
}

/// Anchored per-channel PAN popup on the Arranger channel header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrPanPopup {
    pub channel: usize,
    /// Left x of the channel header's PAN button (anchors/clamps the popup).
    pub anchor_x: i32,
}

/// Which mixer fader is currently being dragged with the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixerTarget {
    Master,
    Channel(usize),
    ChannelPan(usize),
    ChannelWidth(usize),
}

/// Visual drop target while dragging an instrument row in the sidebar list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstrumentDropTarget {
    /// Insertion boundary in the pre-move slot order (0..=slots).
    pub insert_before: usize,
    /// Target instrument group to join; `None` = ungrouped.
    pub group: Option<usize>,
    /// Absolute lane row under the pointer (for highlighting).
    pub lane: usize,
    /// Screen y of the insertion line indicator.
    pub line_y: i32,
}

/// Sidebar instrument drag state (press row, move past threshold, drop).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstrumentDrag {
    pub from: usize,
    pub start_x: i32,
    pub start_y: i32,
    pub active: bool,
    pub target: Option<InstrumentDropTarget>,
}

/// Where a live-recorded note came from, so key releases can write note-offs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveNoteSource {
    Midi(u8),
    Keyboard,
}

/// One note currently held down while live recording, anchored to the pattern
/// position where it was recorded. `channel_end` covers chord-spread notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveRecordedNote {
    pub source: LiveNoteSource,
    pub pattern_idx: usize,
    pub channel: usize,
    pub channel_end: usize,
    pub row: usize,
}

/// Chord intervals (semitones above the root) for tracker-native chord spread.
pub static CHORD_TYPES: [(&str, &[i32]); 8] = [
    ("MAJOR", &[0, 4, 7]),
    ("MINOR", &[0, 3, 7]),
    ("DIM", &[0, 3, 6]),
    ("SUS4", &[0, 5, 7]),
    ("SUS2", &[0, 2, 7]),
    ("MIN7", &[0, 3, 7, 10]),
    ("MAJ7", &[0, 4, 7, 11]),
    ("OCTAVE", &[0, 12]),
];

pub use crate::model::{snap_note_to_scale, JAM_ROOT_NAMES, JAM_SCALES, JAM_SCALE_SHORT};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Pattern,
    Instrument,
    Sample,
    Orders,
    Arranger,
    Grid,
    Jam,
    Help,
    Tutorial,
    Visualizer,
}

impl Screen {
    pub fn title(&self) -> &'static str {
        match self {
            Screen::Pattern => "PATTERN",
            Screen::Instrument => "INSTRUMENT",
            Screen::Sample => "SAMPLE",
            Screen::Orders => "ORDERS",
            Screen::Arranger => "ARRANGER",
            Screen::Grid => "GRID",
            Screen::Jam => "JAM",
            Screen::Help => "HELP",
            Screen::Tutorial => "TUTORIAL",
            Screen::Visualizer => "VISUALIZER",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EnvKind {
    Vol,
    Pan,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NumField {
    VolSustain,
    VolLoopStart,
    VolLoopEnd,
    PanSustain,
    PanLoopStart,
    PanLoopEnd,
    Fadeout,
    VibType,
    VibSweep,
    VibDepth,
    VibRate,
    SmpVolume,
    SmpFinetune,
    SmpPanning,
    SmpRelNote,
    SmpLoopStart,
    SmpLoopLength,
}

impl NumField {
    pub fn is_signed_decimal(self) -> bool {
        matches!(self, NumField::SmpRelNote)
    }
    pub fn is_decimal(self) -> bool {
        matches!(
            self,
            NumField::VolSustain
                | NumField::VolLoopStart
                | NumField::VolLoopEnd
                | NumField::PanSustain
                | NumField::PanLoopStart
                | NumField::PanLoopEnd
                | NumField::SmpVolume
                | NumField::SmpPanning
                | NumField::SmpLoopStart
                | NumField::SmpLoopLength
        )
    }
    pub fn max_digits(self) -> usize {
        match self {
            NumField::SmpLoopStart | NumField::SmpLoopLength => 6,
            NumField::Fadeout => 3,
            NumField::SmpVolume | NumField::SmpPanning => 3,
            NumField::SmpFinetune => 2,
            NumField::SmpRelNote => 4,
            _ => 2,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            NumField::VolSustain => "sustain point",
            NumField::VolLoopStart | NumField::PanLoopStart => "loop start",
            NumField::VolLoopEnd | NumField::PanLoopEnd => "loop end",
            NumField::PanSustain => "sustain point",
            NumField::Fadeout => "fadeout",
            NumField::VibType | NumField::VibSweep | NumField::VibDepth | NumField::VibRate => {
                "vibrato"
            }
            NumField::SmpVolume => "sample volume",
            NumField::SmpFinetune => "sample finetune",
            NumField::SmpPanning => "sample panning",
            NumField::SmpRelNote => "sample relative note",
            NumField::SmpLoopStart => "sample loop start",
            NumField::SmpLoopLength => "sample loop length",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Tab(Screen),
    /// Toggle the deck's master SCOPE between waveform and spectrum.
    DeckScopeToggle,
    /// Cycle to the next built-in colour theme preset (Ctrl+Shift+T).
    ThemeCycle,
    /// Open/close the top-bar theme dropdown.
    ThemeMenu,
    /// Choose theme index `idx` (into `theme::ALL_THEMES`).
    ThemeSelect(usize),
    /// Create a channel group from the selected channel range (or cursor channel).
    GroupCreate,
    /// Select a channel-group header in the Pattern editor.
    GroupSelect(usize),
    /// Shift+click a channel-group title: toggle mute for every member channel.
    GroupMute(usize),
    /// Collapse/expand a channel group.
    GroupToggle(usize),
    /// Collapse/expand the selected group / group under the cursor.
    GroupToggleSelected,
    /// Remove the selected group (channels remain).
    GroupRemoveSelected,
    /// Rename the selected group via prompt.
    GroupRenameSelected,
    /// Extend the sidebar instrument selection range to this instrument slot.
    InstrumentExtend(usize),
    /// Ctrl+click an instrument row: toggle it in a cherry-picked multi-selection.
    InstrumentTogglePick(usize),
    /// Create an instrument group from the selected range (or selected instrument).
    InstrumentGroupCreate,
    /// Select an instrument-group header in the INSTRUMENTS sidebar.
    InstrumentGroupSelect(usize),
    /// Collapse/expand an instrument group.
    InstrumentGroupToggle(usize),
    /// Collapse/expand the selected instrument group / group at selection.
    InstrumentGroupToggleSelected,
    /// Remove the selected instrument group (instruments remain).
    InstrumentGroupRemoveSelected,
    /// Rename the selected instrument group via prompt.
    InstrumentGroupRenameSelected,
    /// Create a GRID instrument from instrument group `idx`.
    GridCreateGroup(usize),
    /// Create a built-in kit + GRID instrument from `drumsynth::KITS[idx]`.
    GridCreateKit(usize),
    /// Create a fresh Loom3 Classic instrument + 1-channel acid GRID.
    GridCreateLoom3Acid,
    /// Toggle between horizontal `ACID` and vertical `STEP` views.
    GridToggleAcidView,
    /// Play/stop preview of only the active GRID page.
    GridPreviewToggle,
    /// Toggle Loom3 waveform (`SAW`/`SQUARE`) in acid GRID mode.
    GridAcidWaveToggle,
    /// Step Loom3 tuning offset by `delta` semitones in acid GRID mode.
    GridAcidTuneStep(i32),
    /// Generate a scale-aware 16-step acid bassline on the active page.
    GridAcidRand,
    /// Lightly mutate the active 16-step acid page.
    GridAcidMutate,
    /// Rotate the active 16-step acid page left/right by `delta`.
    GridAcidRotate(isize),
    /// Transpose lit notes on the active 16-step acid page by `semis`.
    GridAcidTranspose(i32),
    /// Clear all 16 steps on the active acid page.
    GridAcidClearPage,
    /// Toggle the acid lock lane between `CUT` (`Zxx`) and `RES` (`Yxx`).
    GridAcidLockModeToggle,
    /// Toggle accent on acid step `step` (or selected vertical GRID cell).
    GridAcidToggleAccent(usize),
    /// Toggle slide on acid step `step` (or selected vertical GRID cell).
    GridAcidToggleSlide(usize),
    /// Cycle octave (`-1 / 0 / +1`) on acid step `step`.
    GridAcidCycleOctave(usize),
    /// Cycle gate (`HIT / TIE / OFF`) on acid step `step`.
    GridAcidCycleGate(usize),
    /// Toggle accent on the selected cell of the vertical GRID view.
    GridStepToggleAccent,
    /// Toggle slide on the selected cell of the vertical GRID view.
    GridStepToggleSlide,
    /// Switch the active GRID instrument to index `idx`.
    GridSelect(usize),
    /// Jump from Pattern view to `F4 GRID` with GRID instrument `idx` active.
    GridOpenAt(usize),
    /// Switch to the previous GRID instrument in channel order.
    GridPrev,
    /// Switch to the next GRID instrument in channel order.
    GridNext,
    /// Open the GRID setup chooser (to add another GRID instrument).
    GridSetupOpen,
    /// Close the GRID setup chooser and return to the editor.
    GridSetupClose,
    /// Step the GRID setup target start channel backward.
    GridTargetPrev,
    /// Step the GRID setup target start channel forward.
    GridTargetNext,
    /// Reset the GRID setup target start channel to append at the end.
    GridTargetAuto,
    /// Toggle one step cell (column, step row) on the current GRID page.
    GridStep(usize, usize),
    /// Raise/lower the velocity level written by new GRID paint hits.
    GridPaintVelocityStep(i32),
    /// Extend the active GRID by one channel/column without clearing data.
    GridColumnAdd,
    /// Detach the last GRID column; channel data is kept.
    GridColumnRemove,
    /// Open the instrument picker for GRID column `idx`.
    GridColumnPick(usize),
    /// Assign instrument slot `idx` to the picker's GRID column.
    GridPickColumn(usize),
    /// Close the GRID instrument picker.
    GridPickCancel,
    /// Select GRID paint instrument `ins` (1-based) and audition it.
    GridPalette(u8),
    /// Open the GRID note & scale picker popup.
    GridNotePickerOpen,
    /// Pick an explicit GRID paint pitch and close the note picker.
    GridNoteSelect(u8),
    /// Follow the selected column root note again (clear paint pitch).
    GridNoteAuto,
    /// Cycle the active GRID's scale root (setup/picker).
    GridNoteRootStep(i32),
    /// Cycle the active GRID's scale.
    GridNoteScaleStep(i32),
    /// Open/close the GRID note picker's scale dropdown.
    GridNoteScaleMenu,
    /// Choose scale index `idx` (into `JAM_SCALES`) from the GRID dropdown.
    GridNoteScaleSelect(usize),
    /// Page the note picker's displayed octaves.
    GridNoteOctStep(i32),
    /// Open FX Assist for the selected GRID cell.
    GridFxOpen,
    /// Toggle the FX Assist draft preview loop (TEST / Space).
    FxAssistPreview,
    /// Toggle automatic FX Assist preview on effect/parameter changes.
    FxAssistAutoPreview,
    /// Arm the root-note latch for the selected GRID column.
    GridColumnRoot,
    GridPagePrev,
    GridPageNext,
    /// Apply the GRID generator dialog.
    GridGenApply,
    /// Close the GRID generator dialog.
    GridGenCancel,
    /// Adjust visible generator field `idx` by `delta`.
    GridGenAdjust(usize, i32),
    PlaySong,
    PlayPattern,
    PlayFromCursor,
    PlaySelection,
    /// Toggle the Loop? checkbox on the pattern selection frame (arms F5 to
    /// loop-preview the selected rows/channels only).
    ToggleSelectionLoop,
    /// Transpose the selected pattern block by `delta`: one scale step when
    /// scale LOCK is on (non-chromatic), otherwise semitones. Used by the
    /// selection frame's ▼/▲ buttons.
    SelectionTranspose(i32),
    Stop,
    PauseResume,
    ToggleRecord,
    Undo,
    Redo,
    ToggleSamplePreview,
    /// Preview-waveform scrub hotspot (hover hint only; clicks are handled
    /// directly by coordinates in `handle_preview_scrub_mouse`).
    PreviewScrub,
    ToggleEditMode,
    EditStepDec,
    EditStepInc,
    TogglePatternWrap,
    CycleCopyScope,
    ToggleChordMode,
    CycleChordType,
    /// Open/close the header pattern selector drop-down menu.
    PatternMenu,
    /// Choose pattern index `idx` from the pattern selector menu.
    PatternSelect(usize),
    /// Add a new pattern from the selector menu.
    PatternMenuNew,
    /// Delete the marked/highlighted patterns from the selector menu.
    PatternMenuDelete,
    /// Open/close the Pattern chord-type drop-up menu.
    ChordTypeMenu,
    /// Choose chord type index `idx` (into `CHORD_TYPES`) from the drop-up menu.
    ChordTypeSelect(usize),
    OpenPatternTools,
    OpenSoundLab,
    OpenAudioMonitor,
    AudioToggleLimiter,
    AudioSetCeiling(usize),
    AudioResetCounters,
    /// Open the output device picker from the Audio Monitor (D).
    OpenAudioDevices,
    /// Open the audio input record dialog from the Sample editor.
    OpenAudioRecord,
    /// Select an input device row (0 = system default) in the record dialog.
    RecorderDeviceSelect(usize),
    /// Enumerate input devices again in the record dialog.
    RecorderRescan,
    /// Choose NEW INSTRUMENT / CURRENT INSTRUMENT in the record dialog.
    RecorderSetTarget(bool),
    /// Arm / stop recording in the record dialog.
    RecorderToggle,
    /// Close the record dialog (discarding any take in progress).
    AudioRecordClose,
    /// Open the offline render-to-sample dialog from the Sample editor.
    OpenSampleRender,
    /// Choose Pattern (0), Channel (1) or Song (2) in the render dialog.
    SampleRenderScope(usize),
    /// Step the render channel selection by delta.
    SampleRenderChannel(i32),
    /// Choose NEW INSTRUMENT / CURRENT INSTRUMENT in the render dialog.
    SampleRenderSetTarget(bool),
    /// Toggle normalize on the rendered sample.
    SampleRenderToggleNormalize,
    /// Render and insert the bounced sample.
    SampleRenderConfirm,
    /// Close the render dialog without rendering.
    SampleRenderCancel,
    /// Open the MIDI export scope dialog (song / pattern / selection).
    OpenMidiExport,
    /// Choose MIDI export scope index (0 song, 1 pattern, 2 selection).
    MidiExportScope(usize),
    /// Toggle "current channel only" for MIDI export.
    MidiExportToggleChannel,
    /// Confirm MIDI export options and open the destination file browser.
    MidiExportConfirm,
    /// Cancel the MIDI export options dialog.
    MidiExportCancel,
    /// Open the deterministic mix / spectrum / masking / clipping / stems /
    /// arrangement analysis report dialog.
    OpenMixAnalysis,
    /// Select one analysis tab (0..=5).
    MixAnalysisTab(usize),
    /// Recompute the current analysis tab.
    MixAnalysisRefresh,
    /// Close the analysis report dialog.
    MixAnalysisClose,
    /// Open the Routing / buses / automation / macros modal.
    OpenRouting,
    /// Close the Routing modal.
    RoutingClose,
    /// Select Routing tab (0 channels, 1 buses, 2 automation, 3 macros).
    RoutingTab(usize),
    /// Select a channel in the Routing modal.
    RoutingSelectChannel(usize),
    /// Select an editable channel field (sends/filter/duck).
    RoutingSelectField(usize),
    /// Step one channel routing field: (channel, field, units).
    RoutingStepChannel(usize, usize, i32),
    /// Select one of the two send buses in the Routing modal.
    RoutingSelectBus(usize),
    /// Select an editable bus field.
    RoutingSelectBusField(usize),
    /// Step one bus field: (bus, field, units).
    RoutingStepBus(usize, usize, i32),
    /// Select an automation lane.
    RoutingSelectLane(usize),
    /// Select an editable automation lane field.
    RoutingSelectLaneField(usize),
    /// Step the selected lane field: (field, units) (Shift handled by key handler).
    RoutingStepLane(usize, i32),
    /// Add a new automation lane targeting the selected channel.
    RoutingNewLane,
    /// Delete the selected automation lane.
    RoutingDeleteLane,
    /// Add an automation point at the edit row.
    RoutingAddPoint,
    /// Delete the selected automation point.
    RoutingDeletePoint,
    /// Select a macro control row.
    RoutingSelectMacro(usize),
    /// Step a macro field: (macro row, 0 value / 1 target kind / 2 target index, delta).
    RoutingStepMacro(usize, usize, i32),
    /// Select a Master FX knob in the Master FX modal (for MIDI learn).
    MasterFxSelectKnob(usize),
    /// Arm MIDI learn for the selected Master FX knob (L).
    MasterFxLearnMidi,
    /// Clear MIDI mappings for the selected Master FX knob (U).
    MasterFxClearMidi,
    /// Open the retro rotary-knob Master FX Rack modal.
    OpenMasterFx,
    /// Close the Master FX Rack modal.
    MasterFxClose,
    /// Toggle master FX bus enabled/bypassed.
    MasterFxToggle,
    /// Toggle one Master FX stage (0=Drive, 1=Delay, 2=Reverb).
    MasterFxStageToggle(usize),
    /// Toggle tempo-sync vs free ms on Ping-Pong Delay.
    MasterFxDelaySyncToggle,
    /// Apply a built-in Master FX preset by index.
    MasterFxPreset(usize),
    /// Switch audio output to a picker row (0 = system default).
    AudioDeviceSelect(usize),
    AudioDeviceRescan,
    AudioDevicesClose,
    /// Change the MIDI record offset by a number of milliseconds.
    AudioRecordOffset(i32),
    AudioRecordOffsetReset,
    /// Set the output buffer size in frames (0 = automatic).
    AudioSetBuffer(u32),
    AudioLowerMaster,
    AudioClose,
    SoundLabSelectPreset(usize),
    SoundLabSelectModel(usize),
    SoundLabInit,
    SoundLabStep(usize, i32),
    SoundLabPreview,
    SoundLabReseed,
    SoundLabAdd,
    SoundLabApply,
    SoundLabReplace,
    SoundLabSaveAsNew,
    SoundLabAddLayer,
    SoundLabResetToNew,
    SoundLabStartAddSample,
    SoundLabOpenSampleEditor,
    SoundLabCancel,
    PatternToolSelect(usize),
    PatternToolStep(usize, i32),
    PatternToolApply,
    PatternToolCancel,
    OpenContextHelp,
    ContextHelpPrev,
    ContextHelpNext,
    ContextHelpClose,
    ContextHelpFull,
    ContextHelpTour,
    /// Open the deeper help detail page for legend/map item `idx`.
    ContextHelpItem(usize),
    /// Leave a help detail page and return to the topic overview.
    ContextHelpBack,
    /// Switch from a dialog topic to the underlying tab's help topic.
    ContextHelpOrigin,
    InstrPrev,
    InstrNext,
    SamplePrev,
    SampleNext,
    OrderSelect(usize),
    InstrumentSelect(usize),
    ChannelMute(usize),
    ChannelSolo(usize),
    /// Dedicated sidebar mixer buttons: never remapped by Shift.
    MixerMute(usize),
    MixerSolo(usize),
    /// Step the master output gain (percent) and reset it to 100%.
    MixerMasterStep(i32),
    MixerMasterReset,
    /// Reset one channel's current mixer parameter (volume/pan/width) to default.
    MixerVolumeReset(usize),
    /// Switch sidebar mixer strips between volume, pan/balance and stereo width.
    MixerMode(MixerMode),
    OrderAdd,
    OrderRemove,
    OrderMoveUp,
    OrderMoveDown,
    OrderPatternDec,
    OrderPatternInc,
    NewPattern,
    ChanDec,
    ChanInc,
    SpeedDec,
    SpeedInc,
    BpmDec,
    BpmInc,
    RestartDec,
    RestartInc,
    RowsDec,
    RowsInc,
    ToggleLinear,
    RenameModule,
    RenameInstrument,
    RenameSample,
    LoadStarterKit,
    EnvSelect(EnvKind),
    EnvToggle(EnvKind, u8),
    NumFieldSelect(NumField),
    VibTypeCycle,
    SampleSelect(usize),
    SampleImport,
    SampleNew,
    /// Open the selected layer's editor (audio -> Sample editor, generator -> Sound Lab).
    OpenSelectedLayerEditor,
    SampleDelete,
    SampleDuplicate,
    SampleMapAll,
    NewInstrument,
    OpenAddInstrument,
    InstrumentAddNew,
    InstrumentAddSoundLab,
    InstrumentAddWav,
    InstrumentAddStarter,
    InstrumentAddKit(usize),
    InstrumentAddCancel,
    RemoveInstrument,
    DuplicateInstrument,
    MoveSampleNewInstrument,
    /// Choose a source type for the New Layer dialog (0 Synth, 1 Drum, 2 FX, 3 SID).
    NewLayerTypeChoose(usize),
    /// Open the Starter Kit sound picker to add a kit sound as a layer.
    OpenStarterLayerPicker,
    /// Add Starter Kit sound index `idx` as a layer to the current instrument.
    StarterLayerAdd(usize),
    StarterLayerCancel,
    SampleLoopCycle,
    SampleBitsCycle,
    SampleNormalize,
    SampleReverse,
    SampleCrop,
    SampleSilence,
    SampleFadeIn,
    SampleFadeOut,
    SampleAmpUp,
    SampleAmpDown,
    SampleLoopSel,
    SampleLoopOff,
    SampleClearSel,
    /// Stereo sample tools: downmix, swap, mid/side encode/decode, width.
    SampleStereoMono,
    SampleSwapChannels,
    SampleMsEncode,
    SampleMsDecode,
    SampleNarrow,
    SampleWiden,
    SampleTrim,
    SampleSliceTransient,
    ExportMod,
    ExportWav,
    ExportPatternWav,
    RescanMidi,
    JamClip(usize),
    JamLaunch(usize),
    JamPlaySelected,
    JamPagePrev,
    JamPageNext,
    /// Open/close the Live Jam scale dropdown.
    JamScaleMenu,
    /// Open/close the unified scale popup menu anchored to a screen.
    ScaleMenuToggle(ScaleMenuAnchor),
    /// Choose scale index `idx` (built-in or custom) from the scale popup.
    JamScaleSelect(usize),
    JamRootCycle,
    JamRootStep(i32),
    SongScaleStep(i32),
    JamScaleLockToggle,
    /// Open the Custom Scale Editor dialog (from SONG or any scale popup).
    OpenScaleEditor,
    ScaleEditorSelect(usize),
    ScaleEditorNew,
    ScaleEditorDuplicate,
    ScaleEditorDelete,
    ScaleEditorRenameToggle,
    ScaleEditorToggleSemi(u8),
    ScaleEditorPresetStep(i32),
    ScaleEditorCopyPreset,
    ScaleEditorAll,
    ScaleEditorClear,
    ScaleEditorInvert,
    ScaleEditorUse,
    ScaleEditorPreview,
    ScaleEditorClose,
    /// Welcome dialog, templates, recent projects, and update checker actions.
    OpenWelcome,
    WelcomeClose,
    WelcomeRecoverAutosave,
    WelcomeDiscardAutosave,
    WelcomeOpenRecent(usize),
    WelcomeOpenFile,
    WelcomeNewTemplate(u8),
    WelcomeOpenDemo(u8),
    WelcomeToggleShow,
    WelcomeToggleUpdates,
    UpdateCheck,
    UpdateInstall,
    UpdateOpenReleasePage,
    /// In-app VGA AI Assist dialog actions.
    OpenAiAssist,
    AiClose,
    AiTab(AiTab),
    AiFocus(AiField),
    AiSend,
    AiClear,
    AiUseStarter(usize),
    AiPreset(usize),
    AiSaveConfig,
    AiScanLocal,
    AiSelectDiscovered(usize),
    /// Approve / deny the pending AI Assist file-write confirmation.
    AiWriteAllow,
    AiWriteDeny,
    JamViewToggle,
    JamQuantizeCycle,
    JamAutoChainToggle,
    JamCaptureToggle,
    JamCaptureCommit,
    JamCaptureClear,
    JamPadNote(u8),
    JamStemLaunch(usize, usize),
    JamStemToggleMute(usize),
    JamUnmuteAll,
    FileEntry(usize),
    FileUp,
    FileConfirm,
    FileToggleGroup,
    FileCancel,
    FileFocusFilename,
    FileFocusList,
    /// Edit the typed path in the file browser (Ctrl+L or click DIR).
    FileFocusLocation,
    /// Add/remove the current directory in the file browser bookmarks.
    FileBookmarkToggle,
    /// Go to a bookmark directory.
    FileBookmarkGo(usize),
    /// Remove one bookmark.
    FileBookmarkRemove(usize),
    /// Switch a Save/Export file dialog to loading a module/project in place.
    FileSwitchLoad,
    FxAssistSelect(usize),
    FxAssistSetControl(usize, u8),
    FxAssistStep(usize, i32),
    FxAssistSetParam(u8),
    FxAssistApply,
    FxAssistApplyNext,
    FxAssistClear,
    FxAssistCancel,
    ArrangerPickLane,
    ArrangerClearLane,
    ArrangerOffLane,
    ArrangerMaterializeSlot,
    ArrangerInsertNewSlot,
    ArrangerCopySlot,
    ArrangerCutSlot,
    ArrangerPasteSlot,
    ArrangerPasteInsertSlot,
    ArrangerPlaySlot(usize),
    ArrangerSlotMenuAction(usize),
    /// Open the Routing modal focused on this channel from the Arranger header.
    ArrangerRouteChannel(usize),
    /// Toggle the anchored PAN popup for this channel.
    ArrangerPanChannel(usize),
    /// Set the popup channel's pan to one of the L/C/R presets.
    ArrangerPanPreset(usize, u8),
    /// Step the popup channel's pan by a signed delta.
    ArrangerPanStep(usize, i32),
    LanePickChoose(usize),
    LanePickCancel,
    SongInfo,
    SongInfoName,
    SongInfoTracker,
    SongInfoClose,
    SongInfoNotes,
    ImportNotesClose,
    SongPrev,
    SongNext,
    /// Open the folder song picker from the top-bar title.
    SongList,
    /// Open a song from the picker by row index.
    SongListOpen(usize),
    SongListInfo,
    SongListClose,
    /// Browse for any supported module/project from the song/title dialog.
    SongListOpenFile,
    /// Start a new empty module from the song/title dialog.
    SongListNew,
    /// Quick-save the current module/path from the song/title dialog.
    SongListSave,
    /// Browse for a C64 SID file to import from the song/title dialog.
    SongListImportSid,
    /// Open Save As (XM) from the song/title dialog.
    SongListSaveAs,
    /// Open Save Project (.loomtrak) from the song/title dialog.
    SongListSaveProject,
    /// Open song WAV export from the song/title dialog.
    SongListExportWav,
    /// Open song MOD export from the song/title dialog.
    SongListExportMod,
    /// Open current-pattern WAV export from the song/title dialog.
    SongListExportPatternWav,
    OpenTutorial,
    TutorialPrev,
    TutorialNext,
    TutorialOpenTarget,
    TutorialExit,
    SaveProject,
    WavExportCancel,
    ConfirmYes,
    ConfirmNo,
    /// Unsaved-close prompt: save, then exit.
    CloseSave,
    /// Unsaved-close prompt: discard changes and exit.
    CloseDiscard,
    /// Unsaved-close prompt: keep the app open.
    CloseCancel,
    DropImportGrouped,
    DropImportSeparate,
    DropImportCancel,
    PromptOk,
    PromptCancel,
    DialogOk,
}

#[derive(Clone, Debug)]
pub struct Hotspot {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub action: Action,
}

impl Hotspot {
    pub fn hit(&self, x: i32, y: i32) -> bool {
        rect_contains(self.x, self.y, self.w, self.h, x, y)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileMode {
    OpenModule,
    ImportSid,
    SaveModule,
    SaveProject,
    ExportWav,
    ExportPatternWav,
    ExportMod,
    ExportMidi,
    ImportSample,
}

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
}

#[derive(Clone, Debug)]
pub struct FileState {
    pub mode: FileMode,
    pub dir: PathBuf,
    pub entries: Vec<FileEntry>,
    pub selected: usize,
    pub scroll: usize,
    pub filename: String,
    /// Character index (not byte offset) of the text cursor in `filename`.
    pub filename_cursor: usize,
    pub filename_focus: bool,
    /// Typed path (`Ctrl+L` or clicking the DIR line) being edited.
    pub location: String,
    pub location_cursor: usize,
    pub location_focus: bool,
    pub error: Option<String>,
    /// Import-sample multi-selection flags parallel to `entries`.
    pub marked: Vec<bool>,
    /// Anchor row for Shift-range multi-selection.
    pub anchor: usize,
    /// Create a sidebar instrument group for a multi-file new-instrument import.
    pub group_import: bool,
    /// True when the Add Instrument chooser opened this import (one new
    /// instrument per selected file instead of adding samples to one).
    pub import_as_new: bool,
}

impl FileState {
    pub fn filename_char_len(&self) -> usize {
        self.filename.chars().count()
    }

    /// Replace the filename and place the cursor at the end.
    pub fn set_filename(&mut self, value: String) {
        self.filename = value;
        self.filename_cursor = self.filename_char_len();
    }

    pub fn clamp_filename_cursor(&mut self) {
        self.filename_cursor = self.filename_cursor.min(self.filename_char_len());
    }

    pub fn filename_move_cursor(&mut self, delta: i32) {
        let len = self.filename_char_len();
        let cur = self.filename_cursor.min(len) as i32;
        self.filename_cursor = (cur + delta).clamp(0, len as i32) as usize;
    }

    pub fn filename_cursor_home(&mut self) {
        self.filename_cursor = 0;
    }

    pub fn filename_cursor_end(&mut self) {
        self.filename_cursor = self.filename_char_len();
    }

    pub fn filename_insert(&mut self, c: char) {
        let mut chars: Vec<char> = self.filename.chars().collect();
        let cur = self.filename_cursor.min(chars.len());
        chars.insert(cur, c);
        self.filename = chars.into_iter().collect();
        self.filename_cursor = cur + 1;
    }

    pub fn location_char_len(&self) -> usize {
        self.location.chars().count()
    }

    pub fn location_set(&mut self, value: String) {
        self.location = value;
        self.location_cursor = self.location_char_len();
    }

    pub fn location_move_cursor(&mut self, delta: i32) {
        let len = self.location_char_len();
        let cur = self.location_cursor.min(len) as i32;
        self.location_cursor = (cur + delta).clamp(0, len as i32) as usize;
    }

    pub fn location_insert(&mut self, c: char) {
        let mut chars: Vec<char> = self.location.chars().collect();
        let cur = self.location_cursor.min(chars.len());
        chars.insert(cur, c);
        self.location = chars.into_iter().collect();
        self.location_cursor = cur + 1;
    }

    pub fn location_backspace(&mut self) {
        let mut chars: Vec<char> = self.location.chars().collect();
        let cur = self.location_cursor.min(chars.len());
        if cur > 0 {
            chars.remove(cur - 1);
            self.location = chars.into_iter().collect();
            self.location_cursor = cur - 1;
        }
    }

    pub fn location_delete(&mut self) {
        let mut chars: Vec<char> = self.location.chars().collect();
        let cur = self.location_cursor.min(chars.len());
        if cur < chars.len() {
            chars.remove(cur);
            self.location = chars.into_iter().collect();
        }
    }

    pub fn filename_backspace(&mut self) {
        let mut chars: Vec<char> = self.filename.chars().collect();
        let cur = self.filename_cursor.min(chars.len());
        if cur > 0 {
            chars.remove(cur - 1);
            self.filename = chars.into_iter().collect();
            self.filename_cursor = cur - 1;
        }
    }

    pub fn filename_delete(&mut self) {
        let mut chars: Vec<char> = self.filename.chars().collect();
        let cur = self.filename_cursor.min(chars.len());
        if cur < chars.len() {
            chars.remove(cur);
            self.filename = chars.into_iter().collect();
        }
    }

    /// Number of marked audio-file rows in the import browser.
    pub fn import_selection_count(&self) -> usize {
        self.entries
            .iter()
            .enumerate()
            .filter(|(i, e)| !e.is_dir && self.marked.get(*i).copied().unwrap_or(false))
            .count()
    }
}

/// A module load running on a worker thread.
pub struct PendingModuleLoad {
    pub path: PathBuf,
    pub autoplay: bool,
    pub rx: Receiver<Result<(Module, Vec<String>), String>>,
}

/// Multi/single audio file import being decoded on a worker thread.
pub struct PendingAudioImport {
    pub paths: Vec<PathBuf>,
    pub group: bool,
    pub extra_errors: Vec<String>,
    pub rx: Receiver<(Vec<(PathBuf, String, Sample)>, Vec<String>)>,
}

#[derive(Clone, Debug)]
pub enum ConfirmAction {
    /// Open another module; `autoplay` keeps playback going (folder browsing).
    OpenPath(PathBuf, bool),
    NewModule,
    DeleteSample,
    RemoveInstrument,
    LoadStarterKit,
    SaveOverwrite {
        path: PathBuf,
        mode: FileMode,
    },
    /// Restore the autosave left by a session that did not end cleanly.
    RecoverAutosave,
}

#[derive(Clone, Debug)]
pub enum PromptAction {
    RenameModule,
    RenameTracker,
    RenameInstrument(u8),
    RenameSample(u8, usize),
    RenameGroup(usize),
    RenameInstrumentGroup(usize),
}

#[derive(Clone, Debug)]
pub enum Dialog {
    File(FileState),
    Confirm {
        title: String,
        message: String,
        action: ConfirmAction,
    },
    /// Window-close prompt when the module has unsaved edits: Save & Close,
    /// Don't Save, or Cancel. Cancel restores the dialog that was open when
    /// the close was requested.
    CloseConfirm {
        previous: Option<Box<Dialog>>,
    },
    /// Multi-file drop prompt: import each file separately or group the new
    /// instruments together. `errors` carries path/validation errors gathered
    /// before the prompt so they are reported after the choice.
    DropImport {
        paths: Vec<PathBuf>,
        errors: Vec<String>,
    },
    Message {
        title: String,
        lines: Vec<String>,
        error: bool,
    },
    Prompt {
        title: String,
        value: String,
        action: PromptAction,
        max_len: usize,
        help: String,
    },
    FxAssist(FxAssistState),
    /// Selection batch tools (fill, reverse, fade, echo, log interpolate).
    PatternTools(PatternToolsState),
    /// Offline sample designer (Synth / Drum / FX).
    SoundLab(SoundLabState),
    /// Background WAV export in progress; progress lives in `App::wav_export`.
    WavExport,
    /// Picker for changing one Song Arranger channel-lane source.
    LanePicker(LanePickerState),
    /// Folder song picker opened by clicking the top-bar song title.
    SongList(SongListState),
    /// Instrument chooser for one GRID row.
    GridInstrument(GridPickerState),
    /// GRID rhythm generator (Euclidean / random fill).
    GridGen(GridGenState),
    /// Add-instrument chooser opened from the sidebar INSTRUMENTS **+** button.
    AddInstrument,
    /// F3 New Layer type chooser (Synth / Drum / FX / SID).
    NewLayerType,
    /// F3 Starter Kit sound picker: adds one built-in kit sound as a layer.
    StarterLayerPicker(StarterLayerState),
    /// Read-only song metadata overview with rename actions.
    SongInfo,
    /// S3M/IT/SID conversion notes recorded while importing the loaded module.
    ImportNotes(ImportNotesState),
    /// Live audio diagnostics (DSP load, peak, limiter/clip counters) and
    /// anti-clipping protection settings.
    AudioMonitor,
    /// Output device picker opened from the Audio Monitor.
    AudioDevices(AudioDevicesState),
    /// Audio input capture dialog (microphone / line-in / wave to a sample).
    AudioRecord(AudioRecordState),
    /// Offline pattern / channel / song bounce into a sample.
    SampleRender(SampleRenderState),
    /// MIDI export scope chooser (Song / Pattern / Selection).
    MidiExport(MidiExportState),
    /// Deterministic offline mix & arrangement analysis report.
    MixAnalysis(MixAnalysisState),
    /// Retro rotary-knob Master FX Rack modal (Drive/Crush + Delay + Reverb).
    MasterFx,
    /// Channel routing (sends/filter/ducking), send buses, automation & macros.
    Routing(RoutingState),
    /// Custom Scale Editor dialog (create/edit/delete user scales + 12-note pad strip).
    ScaleEditor(ScaleEditorState),
    /// Startup Welcome dialog (logo, version, recovery, recents, templates, updates).
    Welcome,
    /// In-app retro VGA AI Assist modal (`CHAT` + `SETTINGS` + local discovery).
    AiAssist,
}

/// Interactive state for the Custom Scale Editor modal dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScaleEditorState {
    pub selected: Option<usize>,
    pub scroll: usize,
    pub preset_idx: usize,
    pub editing_name: bool,
    pub last_semi: Option<u8>,
}

impl Default for ScaleEditorState {
    fn default() -> Self {
        Self {
            selected: None,
            scroll: 0,
            preset_idx: 1, // MINOR
            editing_name: false,
            last_semi: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StarterLayerState {
    pub selected: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanePickerState {
    pub slot: usize,
    pub ch: usize,
    pub selected: usize,
    pub scroll: usize,
}

/// Output device picker (Audio Monitor, `D`). Row 0 of the list is always the
/// system default; the following rows are the host's other devices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioDevicesState {
    pub devices: Vec<crate::audio::OutputDevice>,
    pub selected: usize,
    pub scroll: usize,
    /// Outcome of the last switch attempt, shown under the list.
    pub message: String,
}

/// Audio input record dialog state. The open input stream lives on
/// `App::recorder` so rendering stays read-only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioRecordState {
    pub devices: Vec<crate::recorder::InputDevice>,
    /// 0 = system default, 1.. = `devices[row - 1]`.
    pub device_row: usize,
    pub scroll: usize,
    /// True = create a new instrument, false = add to the current instrument.
    pub target_new: bool,
    pub recording: bool,
    pub message: String,
}

/// Which part of the song the render-to-sample dialog bounces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleRenderScope {
    Pattern,
    Channel,
    Song,
}

impl SampleRenderScope {
    pub fn index(self) -> usize {
        match self {
            SampleRenderScope::Pattern => 0,
            SampleRenderScope::Channel => 1,
            SampleRenderScope::Song => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SampleRenderScope::Pattern => "PATTERN",
            SampleRenderScope::Channel => "CHANNEL",
            SampleRenderScope::Song => "SONG",
        }
    }
}

/// Offline render-to-sample dialog state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SampleRenderState {
    pub scope: SampleRenderScope,
    /// 0-based channel used by `Channel` scope.
    pub channel: usize,
    pub target_new: bool,
    pub normalize: bool,
    pub message: String,
}

/// Which part of the song the UI MIDI exporter writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MidiExportScopeUi {
    #[default]
    Song,
    Pattern,
    Selection,
}

impl MidiExportScopeUi {
    pub fn index(self) -> usize {
        match self {
            MidiExportScopeUi::Song => 0,
            MidiExportScopeUi::Pattern => 1,
            MidiExportScopeUi::Selection => 2,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => MidiExportScopeUi::Pattern,
            2 => MidiExportScopeUi::Selection,
            _ => MidiExportScopeUi::Song,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            MidiExportScopeUi::Song => "SONG",
            MidiExportScopeUi::Pattern => "PATTERN",
            MidiExportScopeUi::Selection => "SELECTION",
        }
    }
}

/// MIDI export scope dialog state (also remembers the last choice).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiExportState {
    pub scope: MidiExportScopeUi,
    /// For Song/Pattern: export only the pattern cursor channel.
    pub current_channel_only: bool,
    pub message: String,
}

impl Default for MidiExportState {
    fn default() -> Self {
        Self {
            scope: MidiExportScopeUi::Song,
            current_channel_only: false,
            message: String::new(),
        }
    }
}

/// Tabs of the Routing / automation / macros modal.
pub const ROUTING_TABS: [&str; 4] = ["CHANNELS", "BUSES", "AUTOMATION", "MACROS"];
/// Editable field counts per tab (selection only; values live in the module).
pub const ROUTING_CH_FIELDS: usize = 6;
pub const ROUTING_BUS_DELAY_FIELDS: usize = 7;
pub const ROUTING_BUS_REVERB_FIELDS: usize = 5;
pub const ROUTING_LANE_FIELDS: usize = 5;

/// Selection / cursor state of the Routing modal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoutingState {
    pub tab: usize,
    pub channel: usize,
    /// Scroll offset (first visible row) of the CHANNELS overview list.
    pub ch_scroll: usize,
    pub ch_field: usize,
    pub bus: usize,
    pub bus_field: usize,
    pub lane: usize,
    pub lane_field: usize,
    pub point: usize,
    pub macro_idx: usize,
    /// Absolute song row used when adding a new automation point.
    pub edit_row: u32,
}

/// In-app mix/arrangement analysis report dialog state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixAnalysisState {
    pub tab: usize,
    pub scroll: usize,
    pub title: String,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct SongListState {
    /// Sorted supported module/project files in the current song's folder.
    pub entries: Vec<PathBuf>,
    /// Display names (file names) matching `entries`.
    pub names: Vec<String>,
    /// Index of the loaded song in `entries`, when it is still there.
    pub current: Option<usize>,
    pub selected: usize,
    pub scroll: usize,
    /// Folder shown in the picker header.
    pub dir: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridPickerState {
    pub grid: usize,
    pub column: usize,
    pub selected: usize,
    pub scroll: usize,
}

/// Floating GRID sound palette opened by right-clicking the GRID editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridPalettePopup {
    /// Top-left position in logical screen pixels, clamped near the pointer.
    pub x: i32,
    pub y: i32,
    /// Instrument slot currently under the pointer (auditioned on hover).
    pub hover: Option<u8>,
}

/// Floating GRID note & scale picker opened from the NOTE button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridNotePicker {
    pub x: i32,
    pub y: i32,
    /// Base octave shown (two octaves: C-`octave` .. B-`octave+1`).
    pub octave: u8,
    /// Note byte currently under the pointer (auditioned on hover).
    pub hover: Option<u8>,
    /// Scale dropdown open beneath the SCALE value box.
    pub scale_menu_open: bool,
    /// Hovered scale index in the dropdown.
    pub scale_hover: Option<usize>,
}

/// Mode of the GRID rhythm generator dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridGenMode {
    Euclid,
    Random,
}

/// One adjustable line in the GRID generator dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridGenField {
    Mode,
    Pulses,
    Cycle,
    Rotate,
    Density,
}

/// State of the GRID generator modal. Bounds are page-local steps and columns
/// captured when the dialog opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridGenState {
    pub grid: usize,
    pub pat_idx: usize,
    pub page: usize,
    pub col0: usize,
    pub col1: usize,
    pub step0: usize,
    pub step1: usize,
    pub mode: GridGenMode,
    pub pulses: usize,
    pub cycle: usize,
    pub rotate: usize,
    pub density: usize,
    pub active: usize,
    pub message: String,
}

impl GridGenState {
    pub fn visible_fields(&self) -> Vec<GridGenField> {
        match self.mode {
            GridGenMode::Euclid => vec![
                GridGenField::Mode,
                GridGenField::Pulses,
                GridGenField::Cycle,
                GridGenField::Rotate,
            ],
            GridGenMode::Random => vec![GridGenField::Mode, GridGenField::Density],
        }
    }

    pub fn active_field(&self) -> GridGenField {
        let fields = self.visible_fields();
        fields
            .get(self.active.min(fields.len().saturating_sub(1)))
            .copied()
            .unwrap_or(GridGenField::Mode)
    }

    pub fn cycle_active_field(&mut self, delta: i32) {
        let n = self.visible_fields().len().max(1) as i32;
        self.active = ((self.active as i32 + delta).rem_euclid(n)) as usize;
        self.message.clear();
    }

    pub fn adjust_field(&mut self, field: GridGenField, delta: i32) {
        match field {
            GridGenField::Mode => {
                self.mode = match self.mode {
                    GridGenMode::Euclid => GridGenMode::Random,
                    GridGenMode::Random => GridGenMode::Euclid,
                };
                self.active = self
                    .active
                    .min(self.visible_fields().len().saturating_sub(1));
            }
            GridGenField::Pulses => {
                let max = self.cycle.max(1) as i32;
                self.pulses = (self.pulses as i32 + delta).clamp(1, max) as usize;
            }
            GridGenField::Cycle => {
                let n =
                    (self.cycle as i32 + delta).clamp(1, crate::grid::GRID_STEPS as i32) as usize;
                self.cycle = n;
                self.pulses = self.pulses.clamp(1, n);
                self.rotate %= n;
            }
            GridGenField::Rotate => {
                let n = self.cycle.max(1) as i32;
                self.rotate = (self.rotate as i32 + delta).rem_euclid(n) as usize;
            }
            GridGenField::Density => {
                self.density = (self.density as i32 + delta)
                    .clamp(1, crate::grid::GRID_VEL_LEVELS as i32)
                    as usize;
            }
        }
        self.message.clear();
    }

    pub fn field_label(field: GridGenField) -> &'static str {
        match field {
            GridGenField::Mode => "MODE",
            GridGenField::Pulses => "PULSES",
            GridGenField::Cycle => "CYCLE STEPS",
            GridGenField::Rotate => "ROTATE",
            GridGenField::Density => "DENSITY",
        }
    }

    pub fn field_value(&self, field: GridGenField) -> String {
        match field {
            GridGenField::Mode => match self.mode {
                GridGenMode::Euclid => "EUCLIDEAN".to_string(),
                GridGenMode::Random => "RANDOM FILL".to_string(),
            },
            GridGenField::Pulses => format!("{}", self.pulses),
            GridGenField::Cycle => format!("{}", self.cycle),
            GridGenField::Rotate => format!("{}", self.rotate),
            GridGenField::Density => format!("{}/8 ({}%)", self.density, self.density * 100 / 8),
        }
    }

    pub fn bounds_summary(&self) -> String {
        format!(
            "COLS {:02}-{:02}  STEPS {:02X}-{:02X}",
            self.col0 + 1,
            self.col1 + 1,
            self.step0,
            self.step1
        )
    }
}

#[derive(Clone, Debug)]
pub struct ImportNotesState {
    pub notes: Vec<String>,
    pub scroll: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub struct NumEditState {
    pub field: NumField,
    pub buffer: [char; 8],
    pub len: usize,
}

impl NumEditState {
    pub fn as_string(&self) -> String {
        self.buffer[..self.len].iter().collect()
    }
    fn push(&mut self, c: char) -> bool {
        if self.len >= 7 {
            return false;
        }
        self.buffer[self.len] = c;
        self.len += 1;
        true
    }
    fn pop(&mut self) -> bool {
        if self.len == 0 {
            return false;
        }
        self.len -= 1;
        true
    }
}

#[derive(Clone)]
pub struct PatternSnapshot {
    pub pattern_idx: usize,
    pub pattern: Pattern,
}

/// Approximate private heap footprint of a full-module undo snapshot:
/// everything except sample PCM, which snapshots share with each other and
/// with the live module (see `App::trim_undo_history`). Used only to bound
/// undo memory for large modules; exact accounting is not needed.
pub(crate) fn module_memory_cost(module: &Module) -> usize {
    let mut bytes = std::mem::size_of::<Module>() * 2;
    bytes += module.name.len() + module.tracker.len();
    bytes += module.orders.len() * std::mem::size_of::<u16>();
    if let Some(arr) = &module.arranger {
        bytes += arr
            .slots
            .iter()
            .map(|s| 24 + s.capacity() * std::mem::size_of::<LaneRef>())
            .sum::<usize>();
    }
    for pat in &module.patterns {
        bytes +=
            std::mem::size_of::<Pattern>() + pat.cells.capacity() * std::mem::size_of::<Cell>();
    }
    bytes += module.channel_groups.capacity() * std::mem::size_of::<ChannelGroup>();
    bytes += module.instrument_groups.capacity() * std::mem::size_of::<InstrumentGroup>();
    for g in &module.grids {
        bytes += std::mem::size_of::<GridDevice>()
            + g.name.len()
            + g.columns.capacity()
            + g.notes.capacity();
    }
    for ins in &module.instruments {
        bytes += std::mem::size_of::<Instrument>() + ins.name.len();
        bytes += (ins.vol_env.points.capacity() + ins.pan_env.points.capacity())
            * std::mem::size_of::<(u16, u16)>();
        bytes += ins.samples.len() * std::mem::size_of::<Sample>();
        bytes += ins.samples.iter().map(|smp| smp.name.len()).sum::<usize>();
    }
    bytes
}

/// Full-module snapshot used for edits outside the pattern data (samples,
/// instruments, sample map, envelopes, orders, arranger, song settings).
pub struct ModuleSnapshot {
    pub module: Box<Module>,
    pub bytes: usize,
}

impl ModuleSnapshot {
    pub fn new(module: Module) -> Self {
        let bytes = module_memory_cost(&module);
        Self {
            module: Box::new(module),
            bytes,
        }
    }

    /// Visit every non-empty sample buffer of the snapshot.
    fn for_each_pcm(&self, mut f: impl FnMut(&Pcm)) {
        for ins in &self.module.instruments {
            for smp in &ins.samples {
                if !smp.data.is_empty() {
                    f(&smp.data);
                }
            }
        }
    }
}

/// One undo/redo history entry. Pattern edits keep a cheap per-pattern
/// snapshot; every other module edit stores a full module snapshot so undo
/// works uniformly across all editors.
pub enum UndoKind {
    Pattern(PatternSnapshot),
    Module(ModuleSnapshot),
}

/// One history entry with a short user-facing label ("Undo: reverse sample").
pub struct UndoEntry {
    pub label: &'static str,
    pub kind: UndoKind,
}

impl UndoEntry {
    fn memory_cost(&self) -> usize {
        match &self.kind {
            UndoKind::Pattern(snap) => {
                std::mem::size_of::<PatternSnapshot>()
                    + snap.pattern.cells.len() * std::mem::size_of::<Cell>()
            }
            UndoKind::Module(snap) => snap.bytes,
        }
    }
}

/// Rectangular block selection in the pattern editor. All coordinates are
/// inclusive and stored as (anchor, active end) so the block can be extended in
/// any direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternSelection {
    pub anchor_row: usize,
    pub anchor_ch: usize,
    pub row: usize,
    pub ch: usize,
}

impl PatternSelection {
    pub fn bounds(&self) -> (usize, usize, usize, usize) {
        (
            self.anchor_row.min(self.row),
            self.anchor_row.max(self.row),
            self.anchor_ch.min(self.ch),
            self.anchor_ch.max(self.ch),
        )
    }

    /// A block spans more than one cell (used to show the Loop? frame and
    /// enable block loop preview; a single clicked cell is just an audition).
    pub fn is_single_cell(&self) -> bool {
        self.anchor_row == self.row && self.anchor_ch == self.ch
    }
}

/// Rectangular block selection in the GRID editor, in page-local coordinates:
/// inclusive column and top-to-bottom step-row indices, stored as (anchor,
/// active end) so the block can be dragged in any direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridSelection {
    pub anchor_col: usize,
    pub anchor_row: usize,
    pub col: usize,
    pub row: usize,
}

impl GridSelection {
    /// Normalized inclusive bounds as `(col0, col1, row0, row1)`.
    pub fn bounds(&self) -> (usize, usize, usize, usize) {
        (
            self.anchor_col.min(self.col),
            self.anchor_col.max(self.col),
            self.anchor_row.min(self.row),
            self.anchor_row.max(self.row),
        )
    }

    pub fn contains(&self, col: usize, row: usize) -> bool {
        let (c0, c1, r0, r1) = self.bounds();
        col >= c0 && col <= c1 && row >= r0 && row <= r1
    }
}

/// Visible screen-space geometry of the pattern selection frame and its
/// bottom-right button bar (`Loop? ☐`, `▼`, `▲`), shared by rendering and
/// mouse hit-testing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternSelectionFrame {
    /// Frame rectangle `(x, y, w, h)` clipped to the visible pattern grid.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Loop? toggle box `(x, y, w, h)` anchored inside the frame.
    pub toggle: (i32, i32, i32, i32),
    /// Transpose-down button (previous scale note / -1 semitone).
    pub transpose_down: (i32, i32, i32, i32),
    /// Transpose-up button (next scale note / +1 semitone).
    pub transpose_up: (i32, i32, i32, i32),
}

impl PatternSelectionFrame {
    /// If `(px, py)` is over one of the floating selection buttons, return
    /// the action it triggers. `octave` is true when Shift is held: the
    /// ▲/▼ transpose buttons then move by ±12 semitones instead of ±1.
    /// Shared by click hit-testing so the buttons never fall through to a
    /// pattern cell underneath.
    pub fn button_at(&self, px: i32, py: i32, octave: bool) -> Option<Action> {
        let inside =
            |r: (i32, i32, i32, i32)| px >= r.0 && px < r.0 + r.2 && py >= r.1 && py < r.1 + r.3;
        let step = if octave { 12 } else { 1 };
        if inside(self.toggle) {
            Some(Action::ToggleSelectionLoop)
        } else if inside(self.transpose_down) {
            Some(Action::SelectionTranspose(-step))
        } else if inside(self.transpose_up) {
            Some(Action::SelectionTranspose(step))
        } else {
            None
        }
    }
}

/// Copied GRID beat block: step data (on/off, note, velocity) stored
/// row-major (`cells[step][col]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridClip {
    pub rows: usize,
    pub cols: usize,
    pub cells: Vec<Vec<crate::grid::GridStepData>>,
}

/// Which cell fields a clipboard operation copies/cuts/pastes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyScope {
    /// Note, instrument, volume and effect columns.
    All,
    /// Note and instrument columns only (target volume/fx are preserved).
    NoteIns,
    /// Note column only (target instrument/volume/fx are preserved).
    NoteOnly,
}

impl CopyScope {
    pub fn label(self) -> &'static str {
        match self {
            CopyScope::All => "ALL",
            CopyScope::NoteIns => "NOTE+INS",
            CopyScope::NoteOnly => "NOTE",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            CopyScope::All => "ALL",
            CopyScope::NoteIns => "N+I",
            CopyScope::NoteOnly => "NOTE",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            CopyScope::All => "ALL (note, instrument, volume, fx)",
            CopyScope::NoteIns => "NOTE+INS (keep target volume/fx)",
            CopyScope::NoteOnly => "NOTE only (keep target instrument/volume/fx)",
        }
    }

    pub fn next(self) -> Self {
        match self {
            CopyScope::All => CopyScope::NoteIns,
            CopyScope::NoteIns => CopyScope::NoteOnly,
            CopyScope::NoteOnly => CopyScope::All,
        }
    }
}

fn scope_has_content(cell: Cell, scope: CopyScope) -> bool {
    match scope {
        CopyScope::All => !cell.is_empty(),
        CopyScope::NoteIns => cell.note != 0 || cell.instrument != 0,
        CopyScope::NoteOnly => cell.note != 0,
    }
}

fn merge_scoped_cell(dst: &mut Cell, src: Cell, scope: CopyScope) {
    match scope {
        CopyScope::All => *dst = src,
        CopyScope::NoteIns => {
            dst.note = src.note;
            dst.instrument = src.instrument;
        }
        CopyScope::NoteOnly => {
            dst.note = src.note;
        }
    }
}

fn clear_scoped_cell(cell: &mut Cell, scope: CopyScope) {
    match scope {
        CopyScope::All => cell.clear(),
        CopyScope::NoteIns => {
            cell.note = 0;
            cell.instrument = 0;
        }
        CopyScope::NoteOnly => {
            cell.note = 0;
        }
    }
}

/// Copied pattern block: row-major cells with their dimensions and copy scope.
#[derive(Clone, Debug)]
pub struct PatternClip {
    pub rows: usize,
    pub cols: usize,
    pub cells: Vec<Vec<Cell>>,
    pub scope: CopyScope,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragState {
    None,
    EnvPoint { env: EnvKind, idx: usize },
    WaveSelect { anchor: usize },
    WaveLoop { anchor: usize },
}

/// Persistent playhead position for the Instrument-screen SAMPLE PREVIEW
/// while paused or after scrubbing. Bound to one instrument/sample so changing
/// the selection never revives a stale position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewCursor {
    pub instrument: u8,
    pub sample: usize,
    pub frame: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrangerSlotClip {
    pub primary: u16,
    pub lanes: Vec<LaneRef>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollTarget {
    PatternRows,
    FileList,
    OrdersMain,
    ArrangerRows,
    SidebarInstruments,
    DeckOrders,
    LanePicker,
    SoundLabPresets,
    RoutingChannels,
}

#[derive(Clone, Copy, Debug)]
pub struct ScrollDrag {
    pub target: ScrollTarget,
    /// Pointer offset from the thumb's top edge when the drag began.
    pub grab: i32,
}

pub struct App {
    pub engine: Arc<Mutex<Engine>>,
    pub screen: Screen,
    pub dialog: Option<Dialog>,
    pub hotspots: Vec<Hotspot>,
    pub quit: bool,
    /// Set while a close-save flow is waiting on the Save/Overwrite dialog.
    pub pending_quit_after_save: bool,
    /// Ctrl modifier sampled for the current mouse event (multi-select clicks).
    pub mouse_ctrl: bool,
    /// True when the most recent click focused the sidebar INSTRUMENTS list.
    pub instrument_list_focus: bool,
    /// Colour palette preset remapped over the rendered frame.
    pub theme: Theme,
    /// When set, theme changes are saved to this per-user preference file.
    pub theme_config_path: Option<PathBuf>,
    /// Per-user settings file (audio device, window size, last folder...).
    pub settings_path: Option<PathBuf>,
    /// Top-bar theme dropdown state.
    pub theme_menu_open: bool,
    pub theme_menu_hover: Option<usize>,

    // Pattern editor
    pub cursor_row: usize,
    pub cursor_channel: usize,
    /// Column position inside a pattern cell (0..=7):
    /// 0=note, 1..=2=instrument, 3..=4=volume, 5..=7=effect command/param hi/lo.
    pub cursor_pos: usize,
    pub scroll_row: usize,
    /// Sub-row pixel offset (0..PAT_ROW_H-1) for smooth follow scrolling.
    pub pattern_scroll_offset_px: i32,
    /// True while the pattern view is centered on the playing row (smooth
    /// follow with neighbouring pattern context).
    pub pattern_centered_follow: bool,
    /// Signed top row index of the centered follow viewport (may be negative
    /// to show the tail of the previous order/pattern above row 0).
    pub pattern_view_top: i32,
    pub scroll_channel: usize,
    pub edit_mode: bool,
    /// Rows to advance after step-entering a note or note-off (0 = stay).
    pub edit_step: usize,
    /// When stepping past the last row, continue into the next order/pattern.
    pub pattern_wrap_next: bool,
    /// Spread entered notes into chords across the current and following channels.
    pub chord_mode: bool,
    /// Index into `CHORD_TYPES`.
    pub chord_type: usize,
    /// Pattern chord-type drop-up menu state.
    pub chord_type_menu_open: bool,
    pub chord_type_menu_hover: Option<usize>,
    /// Direct pattern-editing target when chosen in the header pattern picker
    /// and not referenced by any order (None = selected order's pattern).
    pub pattern_edit: Option<usize>,
    /// Header Pattern selector drop-down state.
    pub pattern_menu_open: bool,
    pub pattern_menu_hover: Option<usize>,
    pub pattern_menu_scroll: usize,
    /// Pattern indices marked for batch deletion in the picker menu.
    pub pattern_menu_marks: Vec<usize>,
    /// Remember the last Pattern Tools selection.
    pub last_pattern_tool: usize,
    /// Remember the last Sound Lab preset selection.
    pub last_sound_lab_preset: usize,
    /// Arm live recording of MIDI/computer-keyboard notes during playback.
    pub live_record: bool,
    pub octave: u8,
    pub selected_order: usize,
    pub order_scroll: usize,
    pub deck_order_scroll: usize,
    /// First channel shown in the deck ORDER lane matrix (horizontal scroll).
    pub deck_ch_scroll: usize,
    /// Independent viewport offset for the persistent sidebar Instruments list.
    pub side_instr_scroll: usize,
    /// When true the pattern editor follows the playing order and row.
    pub follow_playback: bool,
    /// Pattern block selection and clipboard.
    pub pattern_sel: Option<PatternSelection>,
    /// Loop? checkbox on the selection frame: when checked, F5 loop-previews
    /// the selected rows/channels (unselected channels stay silent).
    pub pattern_sel_loop: bool,
    pub pattern_clip: Option<PatternClip>,
    /// Selected channel-group header in the Pattern editor, if any.
    pub selected_group: Option<usize>,
    /// Selected instrument-group header in the INSTRUMENTS sidebar, if any.
    pub selected_instrument_group: Option<usize>,
    /// Sidebar instrument range selection as (anchor, end) 0-based slots.
    pub instrument_sel: Option<(usize, usize)>,
    /// Non-contiguous cherry-picked sidebar instruments (Ctrl+click), sorted
    /// 0-based slots. Contiguous selections live in `instrument_sel`.
    pub instrument_multi: Vec<usize>,
    /// Active drag-and-drop of an instrument row in the sidebar list.
    pub instrument_drag: Option<InstrumentDrag>,
    /// Field filter used by block and whole-track copy/cut/paste.
    pub copy_scope: CopyScope,
    /// Live Jam clip launcher state.
    pub jam_page: usize,
    pub jam_quantize: crate::engine::JamQuantize,
    pub jam_auto_chain: bool,
    pub jam_stems_mode: bool,
    pub jam_stems_scroll: usize,
    pub jam_capture: bool,
    pub jam_captured: Vec<usize>,
    pub jam_last_launch_seq: u32,
    pub jam_last_note: Option<u8>,
    /// Unified scale popup dropdown state (shared by Pattern, Jam, Song, Grid).
    pub scale_menu_anchor: Option<ScaleMenuAnchor>,
    pub jam_scale_menu_open: bool,
    pub jam_scale_menu_hover: Option<usize>,
    pub scale_menu_scroll: usize,
    pub selected_instrument: u8,
    pub selected_sample: usize,
    pub inst_list_scroll: usize,
    /// GRID screen interaction state (view-only; GRID instruments live in Module).
    /// `grid_index` selects the active GRID instrument; `grid_row` is the
    /// selected time-row within the page; `grid_col` is the selected column
    /// within the active GRID instrument.
    pub grid_index: usize,
    pub grid_row: usize,
    pub grid_col: usize,
    pub grid_page: usize,
    pub grid_col_scroll: usize,
    /// True while the GRID setup chooser is shown even though GRID devices exist.
    pub grid_setup_mode: bool,
    /// GRID setup target start channel (0-based); `None` appends at the end.
    /// Choosing existing channels overwrites them when the GRID is created.
    pub grid_target_channel: Option<usize>,
    /// GRID beat-block selection and clipboard (page-local columns/steps).
    pub grid_sel: Option<GridSelection>,
    pub grid_clip: Option<GridClip>,
    pub grid_drag_active: bool,
    pub grid_drag_moved: bool,
    /// True while the GRID column root-note latch waits for a piano key.
    pub grid_note_latch: bool,
    /// Selected GRID paint color (instrument slot, 1-based). `None` falls back
    /// to the selected column's default instrument.
    pub grid_paint: Option<u8>,
    /// Explicit GRID pencil pitch selected from the note picker; `None` uses the
    /// selected column's root note.
    pub grid_paint_note: Option<u8>,
    /// Velocity level (1..=8) written into newly painted GRID steps.
    pub grid_paint_velocity: u8,
    /// Right-click GRID sound palette popup (floating over the grid).
    pub grid_palette_popup: Option<GridPalettePopup>,
    /// Floating GRID note & scale picker popup.
    pub grid_note_picker: Option<GridNotePicker>,
    /// Timestamp/position of the last plain GRID cell click, used to detect a
    /// double-click that clears the cell (a single click only selects/paints).
    pub grid_last_click: Option<(usize, usize, Instant)>,
    /// Active GRID paint stroke (plain left drag) state and its pre-stroke
    /// pattern snapshot for one-step undo.
    pub grid_paint_drag: bool,
    pub grid_paint_last: Option<(usize, usize)>,
    pub grid_paint_before: Option<(usize, Pattern)>,
    /// Optional per-grid override forcing horizontal `ACID` (`true`) or
    /// vertical `STEP` (`false`) view.
    pub grid_acid_view_override: Option<(usize, bool)>,
    /// Acid lock lane mode: `false` = cutoff (`Zxx`), `true` = resonance (`Yxx`).
    pub grid_acid_lock_mode: bool,
    /// Active vertical drag on an inline `LOOM3 ACID` rotary knob:
    /// `(param_idx, start_y, start_val, undo_before)`.
    pub grid_acid_knob_drag: Option<(usize, i32, i32, Option<Module>)>,
    /// Active vertical drag on a `LOOM3 ACID` note cell:
    /// `(step, start_y, start_note, undo_before)`.
    pub grid_acid_note_drag: Option<(usize, i32, u8, Option<Pattern>)>,
    /// Active drag across the 16 `CUT`/`RES` lock bars with pre-drag undo snapshot.
    pub grid_acid_lock_before: Option<(usize, Pattern)>,
    /// Rolling seed for `RAND` / `MUT` acid line generators.
    pub grid_acid_seed: u32,
    /// First channel shown in the sidebar mixer panel (page of 10).
    pub ch_page: usize,
    /// Sidebar mixer strip mode: volume, pan/balance, or stereo width.
    pub mixer_mode: MixerMode,

    // Instrument editor
    pub env_edit: EnvKind,
    pub env_point_sel: Option<usize>,
    pub selected_field: Option<NumField>,
    pub num_edit: Option<NumEditState>,

    // Sample editor
    pub wave_sel: Option<(usize, usize)>,
    pub drag: DragState,

    // Sidebar mixer fader drag (master or a channel), scrollbars and channel bar
    pub mixer_drag: Option<MixerTarget>,
    pub scroll_drag: Option<ScrollDrag>,
    pub pat_ch_drag: Option<i32>,
    /// Active horizontal thumb drag in the deck ORDER lane matrix.
    pub deck_ch_drag: Option<i32>,
    pub fx_assist_last_def: Option<usize>,
    pub fx_drag: Option<usize>,
    /// Active vertical drag on a Loom3 rotary knob: `(control_idx, start_y, start_val)`.
    pub acid_knob_drag: Option<(usize, i32, i32)>,
    /// Active vertical drag on a Master FX Rack knob: `(knob_idx, start_y, start_val, undo_before)`.
    pub master_fx_knob_drag: Option<(usize, i32, i32, Option<Module>)>,
    /// Active vertical drag on a Routing CHANNELS knob:
    /// `(channel, field, start_y, start_value, undo_before)`.
    pub routing_knob_drag: Option<(usize, usize, i32, i32, Module)>,
    /// Currently selected Master FX knob (Left/Right, click, scroll) for MIDI learn.
    pub master_fx_selected: usize,
    /// Armed MIDI-learn target, captured by the next incoming CC.
    pub midi_learn: Option<MidiTarget>,
    /// FX Assist audition: auto-preview on changes, active loop state and the
    /// auto-stop deadline for short previews.
    pub fx_assist_auto_preview: bool,
    pub fx_assist_preview_active: bool,
    pub fx_assist_preview_loop: bool,
    pub fx_assist_preview_deadline: Option<Instant>,

    // Background WAV export job (while Dialog::WavExport is open)
    pub wav_export: Option<WavExportHandle>,
    /// Last MIDI export options chosen in the scope dialog.
    pub midi_export: MidiExportState,

    // Song Arranger viewport (vertical slot scroll; channels reuse scroll_channel)
    pub arr_scroll: usize,
    pub arranger_clip: Option<ArrangerSlotClip>,
    pub arr_slot_menu: Option<(usize, i32, i32)>,
    pub arr_slot_menu_hover: Option<usize>,
    pub arr_pan_popup: Option<ArrPanPopup>,
    pub arr_pan_drag: bool,
    /// Last guided-tutorial lesson index (persists across Ctrl+T toggles).
    pub tutorial_step: usize,

    // Undo / redo (global module history; pattern edits use cheap snapshots)
    pub undo: Vec<UndoEntry>,
    pub redo: Vec<UndoEntry>,
    /// One module snapshot per numeric-field editing session.
    pub num_edit_undo_pushed: bool,
    /// One module snapshot per envelope/sample-loop mouse drag.
    pub drag_undo_pushed: bool,

    // Input state
    pub mouse_prev_down: bool,
    pub mouse_prev_right_down: bool,
    /// Active left-button drag selecting a rectangular pattern block.
    pub pattern_drag_active: bool,
    pub pattern_drag_moved: bool,
    /// True while the drag started on the row-number gutter and selects whole
    /// lines across every channel.
    pub pattern_row_drag: bool,
    /// SAMPLE MAP mouse gesture (click cycles one cell; drag paints selected sample).
    pub map_drag_active: bool,
    pub map_drag_start: usize,
    pub map_drag_last: usize,
    pub map_drag_moved: bool,
    pub map_drag_changed: bool,
    pub map_drag_before: Option<Module>,
    /// Set by Action::RescanMidi; the UI loop owns the MIDI handles.
    pub midi_rescan_requested: bool,
    pub preview_active: bool,
    pub sample_preview_active: bool,
    /// Sample-preview playhead shown while paused; LMB on the preview
    /// waveform moves it, Space toggles play/pause from it.
    pub preview_cursor: Option<PreviewCursor>,
    /// True while the left button is dragging the preview playhead.
    pub preview_scrub_active: bool,
    /// Pattern-cell click audition currently sounding through the engine.
    pub pattern_preview_active: bool,
    pub preview_note: Option<u8>,
    /// True when the active engine preview was started by a MIDI note-on, so
    /// release always clears it even if another UI flag changed meanwhile.
    pub midi_preview_owned: bool,

    // MIDI keyboard input state
    pub midi_keys_down: Vec<u8>,
    pub midi_sustained: Vec<u8>,
    pub midi_sustain: bool,
    pub midi_active_note: Option<u8>,
    /// Notes recorded live and still held (for note-off insertion on release).
    pub live_recorded: Vec<LiveRecordedNote>,

    // Novation Launchkey Mini integration state
    pub launchkey_connected: bool,
    pub launchkey_shift: bool,
    /// Last pad layout reported by the Launchkey (1 Drum, 2 Session, ...).
    pub launchkey_pad_mode: u8,
    /// Stop/Solo/Mute pad-row mode: 0 Clips, 1 Stop, 2 Solo, 3 Mute.
    pub launchkey_ssm_mode: u8,
    pub launchkey_knob_last: [u8; 8],
    /// Last pad LED color sent per physical pad slot (0..16) and pad mode.
    pub launchkey_led_cache: [u8; 16],
    pub launchkey_led_mode: u8,

    // Status / environment
    pub status: Option<(String, Instant)>,
    pub last_dir: PathBuf,
    pub audio_ok: bool,
    pub audio_label: String,
    /// Owns the output stream; polled every frame to notice a lost device.
    pub audio: crate::audio::Audio,
    /// Input stream owned by the audio record dialog while it is open.
    pub recorder: Option<crate::recorder::Recorder>,
    /// Signed extra shift applied to live-recorded MIDI notes in
    /// milliseconds: positive moves them earlier, negative later. The
    /// output latency is compensated on top of it.
    pub midi_record_offset_ms: i32,
    /// Audio files dropped together with a song; imported once it has loaded.
    pub pending_drop_audio: Option<Vec<PathBuf>>,
    /// File-browser bookmarks (persisted in the settings file).
    pub bookmarks: Vec<PathBuf>,
    /// Decode module loads and audio imports on worker threads (interactive
    /// runs). Off in tests and headless runs, where results are synchronous.
    pub async_io: bool,
    pending_load: Option<PendingModuleLoad>,
    pending_audio_import: Option<PendingAudioImport>,
    /// Autosave of unsaved work for crash recovery (`None` in screenshots
    /// and tests until one is set).
    pub autosave_path: Option<PathBuf>,
    /// Orphaned autosave file discovered at startup (may be a legacy
    /// `autosave.loomtrak` or a crashed `autosave-<pid>.loomtrak`).
    pub autosave_recovery_path: Option<PathBuf>,
    /// Welcome dialog & update checker state.
    pub show_welcome: bool,
    pub check_updates_enabled: bool,
    pub last_update_check: Option<u64>,
    pub last_update_tag: Option<String>,
    pub recent_projects: Vec<PathBuf>,
    pub update_status: UpdateStatus,
    update_rx: Option<std::sync::mpsc::Receiver<UpdateEvent>>,
    /// Live MCP loopback bridge handle (interactive sessions only).
    pub mcp_bridge: Option<crate::mcp_bridge::McpBridgeHandle>,
    /// In-app AI Assist panel state & worker channel.
    pub ai_state: AiAssistState,
    ai_rx: Option<std::sync::mpsc::Receiver<AiWorkerEvent>>,
    /// Edit serial of the module as last successfully autosaved; module edits bump it.
    autosave_serial: u64,
    /// Edit serial of the in-flight background autosave, committed only on `Ok(())`.
    autosave_pending_serial: Option<u64>,
    autosave_due: Instant,
    autosave_write: Option<std::thread::JoinHandle<Result<(), String>>>,
    autosave_clear_when_done: bool,

    /// Contextual help overlay (F1 / dialog `?`); sits above dialog and screen.
    pub context_help: Option<ContextHelpState>,

    // Screenshot mode
    pub screenshot_path: Option<PathBuf>,

    /// Spectrum analyzer / correlation state for the VIS screen and deck.
    pub vis: VisState,
    /// Deck master view shows the spectrum instead of the waveform.
    pub deck_spectrum: bool,

    /// Position of the loaded song among supported modules in its folder
    /// (0-based index, total count) for prev/next folder navigation.
    pub song_folder_nav: Option<(usize, usize)>,
    /// File most recently targeted by folder navigation (Ctrl+PgUp/PgDn).
    /// Stays set when that file fails to load so the next step moves on from
    /// it instead of retrying the same unreadable song forever.
    pub folder_nav_anchor: Option<PathBuf>,

    /// Start time of the top-bar title marquee animation (reset when a new
    /// module is loaded so long titles start scrolling from the beginning).
    pub title_scroll_epoch: Instant,
    /// When true, present the 960x540 framebuffer using crisp nearest-neighbor
    /// integer scaling inside themed letterbox borders instead of stretching.
    pub integer_scale: bool,
    /// When true, suppress non-essential decorative animations (e.g. scrolling
    /// song-title marquee).
    pub reduced_motion: bool,
    /// Set by `run_gui` when `minifb::InputCallback::add_char` supplies
    /// layout-aware Unicode text characters for dialogs.
    pub text_callback_active: bool,
    /// Currently held repeatable text-editing key in the AI Assist dialog
    /// (Backspace/Delete/Left/Right) and when it should fire next.
    pub(in crate::ui) key_repeat_key: Option<minifb::Key>,
    pub(in crate::ui) key_repeat_next: Option<Instant>,
    /// Short contextual hint for the hotspot currently under the mouse cursor,
    /// displayed in the status bar when no fresh status message is showing.
    pub hover_hint: Option<String>,

    /// Last order-row click (order index, timestamp) for double-click jumps.
    last_order_click: Option<(usize, Instant)>,
    pub(in crate::ui) last_arr_slot_click: Option<(usize, Instant)>,
    pub(in crate::ui) last_pattern_list_click: Option<(usize, Instant)>,

    /// Last instrument-group header click (group index, timestamp) for
    /// double-click renaming directly from the sidebar INSTRUMENTS list.
    pub(super) last_instrument_group_click: Option<(usize, Instant)>,

    /// Last sidebar instrument-row click (slot index, timestamp) for
    /// double-click renaming directly from the INSTRUMENTS list.
    pub(super) last_instrument_click: Option<(usize, Instant)>,
    /// Last F3 layer-row click for double-click-to-edit detection.
    pub(super) last_layer_click: Option<(usize, Instant)>,

    /// Lossy conversion notes recorded while importing the loaded S3M/IT/SID
    /// module (readable from Song Info -> NOTES).
    pub import_notes: Vec<String>,
}

impl App {
    pub fn new(
        engine: Arc<Mutex<Engine>>,
        audio_ok: bool,
        audio_label: String,
        module_path: Option<&Path>,
    ) -> Self {
        let last_dir = module_path
            .and_then(|p| p.parent().map(|x| x.to_path_buf()))
            .filter(|p| !p.as_os_str().is_empty())
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        let mut app = App {
            audio: crate::audio::Audio::muted(Arc::clone(&engine)),
            recorder: None,
            engine,
            screen: Screen::Pattern,
            dialog: None,
            hotspots: Vec::new(),
            quit: false,
            pending_quit_after_save: false,
            mouse_ctrl: false,
            instrument_list_focus: false,
            theme: Theme::ClassicVga,
            theme_config_path: None,
            settings_path: None,
            theme_menu_open: false,
            theme_menu_hover: None,
            cursor_row: 0,
            cursor_channel: 0,
            cursor_pos: 0,
            scroll_row: 0,
            pattern_scroll_offset_px: 0,
            pattern_centered_follow: false,
            pattern_view_top: 0,
            scroll_channel: 0,
            edit_mode: false,
            edit_step: 1,
            pattern_wrap_next: false,
            chord_mode: false,
            chord_type: 0,
            chord_type_menu_open: false,
            chord_type_menu_hover: None,
            pattern_edit: None,
            pattern_menu_open: false,
            pattern_menu_hover: None,
            pattern_menu_scroll: 0,
            pattern_menu_marks: Vec::new(),
            last_pattern_tool: 0,
            last_sound_lab_preset: 0,
            live_record: false,
            octave: 4,
            selected_order: 0,
            order_scroll: 0,
            deck_order_scroll: 0,
            deck_ch_scroll: 0,
            side_instr_scroll: 0,
            follow_playback: true,
            pattern_sel: None,
            pattern_sel_loop: false,
            pattern_clip: None,
            selected_group: None,
            selected_instrument_group: None,
            instrument_sel: None,
            instrument_multi: Vec::new(),
            instrument_drag: None,
            copy_scope: CopyScope::All,
            jam_page: 0,
            jam_quantize: crate::engine::JamQuantize::Pattern,
            jam_auto_chain: false,
            jam_stems_mode: false,
            jam_stems_scroll: 0,
            jam_capture: false,
            jam_captured: Vec::new(),
            jam_last_launch_seq: 0,
            jam_last_note: None,
            scale_menu_anchor: None,
            jam_scale_menu_open: false,
            jam_scale_menu_hover: None,
            scale_menu_scroll: 0,
            selected_instrument: 1,
            selected_sample: 0,
            inst_list_scroll: 0,
            grid_index: 0,
            grid_row: 0,
            grid_col: 0,
            grid_page: 0,
            grid_col_scroll: 0,
            grid_setup_mode: false,
            grid_target_channel: None,
            grid_sel: None,
            grid_clip: None,
            grid_drag_active: false,
            grid_drag_moved: false,
            grid_note_latch: false,
            grid_paint: None,
            grid_paint_note: None,
            grid_paint_velocity: 8,
            grid_palette_popup: None,
            grid_note_picker: None,
            grid_last_click: None,
            grid_paint_drag: false,
            grid_paint_last: None,
            grid_paint_before: None,
            grid_acid_view_override: None,
            grid_acid_lock_mode: false,
            grid_acid_knob_drag: None,
            grid_acid_note_drag: None,
            grid_acid_lock_before: None,
            grid_acid_seed: 1,
            ch_page: 0,
            mixer_mode: MixerMode::Volume,
            env_edit: EnvKind::Vol,
            env_point_sel: None,
            selected_field: None,
            num_edit: None,
            wave_sel: None,
            drag: DragState::None,
            mixer_drag: None,
            scroll_drag: None,
            pat_ch_drag: None,
            deck_ch_drag: None,
            fx_assist_last_def: None,
            fx_drag: None,
            acid_knob_drag: None,
            master_fx_knob_drag: None,
            routing_knob_drag: None,
            master_fx_selected: 0,
            midi_learn: None,
            fx_assist_auto_preview: true,
            fx_assist_preview_active: false,
            fx_assist_preview_loop: false,
            fx_assist_preview_deadline: None,
            wav_export: None,
            midi_export: MidiExportState::default(),
            arr_scroll: 0,
            arranger_clip: None,
            arr_slot_menu: None,
            arr_slot_menu_hover: None,
            arr_pan_popup: None,
            arr_pan_drag: false,
            tutorial_step: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            num_edit_undo_pushed: false,
            drag_undo_pushed: false,
            mouse_prev_down: false,
            mouse_prev_right_down: false,
            pattern_drag_active: false,
            pattern_drag_moved: false,
            pattern_row_drag: false,
            map_drag_active: false,
            map_drag_start: 0,
            map_drag_last: 0,
            map_drag_moved: false,
            map_drag_changed: false,
            map_drag_before: None,
            midi_rescan_requested: false,
            preview_active: false,
            sample_preview_active: false,
            preview_cursor: None,
            preview_scrub_active: false,
            pattern_preview_active: false,
            preview_note: None,
            midi_preview_owned: false,
            midi_keys_down: Vec::new(),
            midi_sustained: Vec::new(),
            midi_sustain: false,
            midi_active_note: None,
            live_recorded: Vec::new(),
            launchkey_connected: false,
            launchkey_shift: false,
            launchkey_pad_mode: 2,
            launchkey_ssm_mode: 0,
            launchkey_knob_last: [0xFF; 8],
            launchkey_led_cache: [0xFF; 16],
            launchkey_led_mode: 0xFF,
            context_help: None,
            status: None,
            last_dir,
            audio_ok,
            audio_label,
            midi_record_offset_ms: 0,
            pending_drop_audio: None,
            bookmarks: Vec::new(),
            async_io: false,
            pending_load: None,
            pending_audio_import: None,
            autosave_path: None,
            autosave_recovery_path: None,
            show_welcome: true,
            check_updates_enabled: true,
            last_update_check: None,
            last_update_tag: None,
            recent_projects: Vec::new(),
            update_status: UpdateStatus::Idle,
            update_rx: None,
            mcp_bridge: None,
            ai_state: AiAssistState::default(),
            ai_rx: None,
            autosave_serial: 0,
            autosave_pending_serial: None,
            autosave_due: Instant::now(),
            autosave_write: None,
            autosave_clear_when_done: false,
            screenshot_path: None,
            vis: VisState::new(),
            deck_spectrum: false,
            song_folder_nav: None,
            folder_nav_anchor: None,
            title_scroll_epoch: Instant::now(),
            integer_scale: false,
            reduced_motion: false,
            text_callback_active: false,
            key_repeat_key: None,
            key_repeat_next: None,
            hover_hint: None,
            last_order_click: None,
            last_arr_slot_click: None,
            last_pattern_list_click: None,
            last_instrument_group_click: None,
            last_instrument_click: None,
            last_layer_click: None,
            import_notes: Vec::new(),
        };
        app.clamp_all();
        app.refresh_song_folder_nav();
        app
    }

    pub fn lock(&self) -> std::sync::MutexGuard<'_, Engine> {
        self.engine.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), Instant::now()));
    }

    /// Persist welcome/update/recent-project preferences when a settings path is set.
    pub(super) fn persist_settings(&self) {
        let Some(path) = self.settings_path.as_ref() else {
            return;
        };
        let show_welcome = self.show_welcome;
        let check_updates = self.check_updates_enabled;
        let last_check = self.last_update_check;
        let last_tag = self.last_update_tag.clone();
        let recents = self.recent_projects.clone();
        crate::ui::settings::update(path, |s| {
            s.show_welcome = Some(show_welcome);
            s.check_updates = Some(check_updates);
            s.last_update_check = last_check;
            s.last_update_tag = last_tag;
            s.recent_projects = recents;
        });
    }

    pub fn undo_label(&self) -> Option<&'static str> {
        self.undo.last().map(|e| e.label)
    }

    pub fn redo_label(&self) -> Option<&'static str> {
        self.redo.last().map(|e| e.label)
    }

    /// Concise status-bar hint for a UI hotspot under the pointer.
    pub fn hotspot_hint(&self, action: &Action) -> Option<String> {
        let s = match action {
            Action::PlaySong => {
                if self.screen == Screen::Grid {
                    "Play GRID page preview (F5/Space); Shift+Space restarts the page"
                } else if self.screen == Screen::Pattern && self.pattern_sel_loop {
                    "Loop selected pattern block (F5/Space); Shift+Space restarts it"
                } else {
                    "Play song from start (F5); Space toggles, Shift+Space restarts pattern"
                }
            }
            Action::PlayPattern => {
                if self.screen == Screen::Grid {
                    "Play full current pattern incl. GRID (F6)"
                } else {
                    "Loop current pattern from row 0 (F6); Shift+Space restarts it"
                }
            }
            Action::ToggleSelectionLoop => {
                "Toggle Loop? for the selected block (F5/Space loops it)"
            }
            Action::SelectionTranspose(d) if *d > 0 => {
                "Transpose selected notes up: +1 scale step/note (Shift+click = +1 octave)"
            }
            Action::SelectionTranspose(_) => {
                "Transpose selected notes down: -1 scale step/note (Shift+click = -1 octave)"
            }
            Action::GroupSelect(_) => {
                "Select channel group (Shift+click mutes all; Enter fold, R rename, Del ungroup)"
            }
            Action::GroupMute(_) => "Mute or unmute all channels in this group",
            Action::GroupToggle(_) => "Collapse or expand this channel group",
            Action::MixerMode(MixerMode::Volume) => "Mixer strips: channel volume (0-200%)",
            Action::MixerMode(MixerMode::Pan) => {
                "Mixer strips: channel pan/balance (0-255, 128 = center)"
            }
            Action::MixerMode(MixerMode::Width) => {
                "Mixer strips: stereo width (0 = mono, 100 = normal, 200 = wide)"
            }
            Action::MixerVolumeReset(_) => {
                "Reset channel volume / pan / width to default (click value)"
            }
            Action::Stop => "Stop playback (F8); Shift+F8 = Panic / All Notes Off",
            Action::PauseResume => "Pause or resume playback (P)",
            Action::ToggleRecord => "Arm live note recording while playing (Ctrl+R)",
            Action::ToggleLinear => "Toggle XM linear vs Amiga period pitch engine",
            Action::SongList => "Open song actions & folder song list",
            Action::SongPrev => "Previous song in folder (Ctrl+PgUp)",
            Action::SongNext => "Next song in folder (Ctrl+PgDn)",
            Action::SongInfo => "Song info, duration & import notes (I)",
            Action::ThemeMenu => "Choose colour theme (Ctrl+Shift+T cycles)",
            Action::OpenContextHelp => "Contextual help for this screen (F1)",
            Action::Undo => {
                return Some(match self.undo_label() {
                    Some(lbl) => format!("Undo: {lbl} (Ctrl+Z)"),
                    None => "Nothing to undo (Ctrl+Z)".to_string(),
                });
            }
            Action::Redo => {
                return Some(match self.redo_label() {
                    Some(lbl) => format!("Redo: {lbl} (Ctrl+Y)"),
                    None => "Nothing to redo (Ctrl+Y)".to_string(),
                });
            }
            Action::PatternMenu => "Pick pattern (detached), New, or Delete",
            Action::ToggleEditMode => "Toggle pattern edit mode (Ctrl+Space)",
            Action::TogglePatternWrap => "Toggle cursor wrap to next channel at end",
            Action::CycleCopyScope => "Cycle copy/paste field scope (Ctrl+Shift+F)",
            Action::ToggleChordMode => "Toggle chord entry mode (Ctrl+H)",
            Action::ChordTypeMenu => "Select chord type (Ctrl+Shift+H cycles)",
            Action::OpenPatternTools => "Pattern transform tools (Ctrl+P)",
            Action::OpenSoundLab => "Sound Lab generator / SID editor (Ctrl+Shift+D)",
            Action::OpenSelectedLayerEditor => {
                "Open selected layer editor (audio: Sample editor; generated/SID: Sound Lab)"
            }
            Action::PreviewScrub => {
                "Preview waveform: click/drag to move playhead; Space plays/pauses"
            }
            Action::OpenMidiExport => "Export MIDI: song, current pattern or selected block",
            Action::MidiExportScope(0) => "MIDI: whole song order list",
            Action::MidiExportScope(1) => "MIDI: current pattern from row 0",
            Action::MidiExportScope(2) => "MIDI: selected pattern block (rows/channels)",
            Action::MidiExportToggleChannel => "MIDI: export only the pattern cursor channel",
            Action::MidiExportConfirm => "Choose MIDI filename and write the .mid file (Enter)",
            Action::MidiExportCancel => "Cancel MIDI export (Esc)",
            Action::OpenMixAnalysis => {
                "Analyze mix, spectrum, masking, clipping, stems & arrangement"
            }
            Action::MixAnalysisTab(idx) => match idx {
                0 => "Mix report: levels, loudness, stereo, clipping & feedback",
                1 => "Spectrum: 10 bands, third-octave bands, peaks",
                2 => "Masking: per-channel stems & pairwise overlap/conflict",
                3 => "Clipping: clip events, limiter hits, bypass overload",
                4 => "Stems: master vs stem sum vs pre-master render",
                _ => "Arrangement: per-order energy, activity & structure",
            },
            Action::MixAnalysisRefresh => "Recompute the current analysis report (R)",
            Action::MixAnalysisClose => "Close the mix analysis report (Esc)",
            Action::OpenRouting => {
                "Channel sends, filter, ducking, send buses, automation & macros"
            }
            Action::RoutingClose => "Close routing (Esc)",
            Action::RoutingTab(_) => "Switch routing tab (1-4 / Tab)",
            Action::RoutingSelectChannel(_) => "Select this channel for routing edits",
            Action::RoutingSelectField(_) => {
                "Select routing knob (Up/Down); drag knob, wheel, or Left/Right adjusts"
            }
            Action::RoutingStepChannel(_, _, _) => "Adjust channel routing value",
            Action::RoutingSelectBus(_) => "Select send bus (Delay A / Reverb B)",
            Action::RoutingSelectBusField(_) => "Select bus parameter (Up/Down)",
            Action::RoutingStepBus(_, _, _) => "Adjust send bus parameter",
            Action::RoutingSelectLane(_) => "Select automation lane",
            Action::RoutingSelectLaneField(_) => "Select lane field (Up/Down)",
            Action::RoutingStepLane(_, _) => "Adjust lane channel/param/point/row/value",
            Action::RoutingNewLane => "Add a new automation lane (N)",
            Action::RoutingDeleteLane => "Delete selected automation lane (X)",
            Action::RoutingAddPoint => "Add automation point at edit row (Ins)",
            Action::RoutingDeletePoint => "Delete selected automation point (Del)",
            Action::RoutingSelectMacro(_) => "Select macro control",
            Action::RoutingStepMacro(_, _, _) => "Adjust macro value, target kind or target index",
            Action::MasterFxSelectKnob(_) => "Select Master FX knob for MIDI learn",
            Action::MasterFxLearnMidi => "Arm MIDI learn for the selected knob (move a CC)",
            Action::MasterFxClearMidi => "Clear MIDI mappings for the selected knob",
            Action::OpenAudioMonitor => "Audio monitor, limiter & DSP load",
            Action::OpenAudioDevices => "Choose the audio output device (D)",
            Action::OpenAudioRecord => {
                "Record mic / line-in / wave into a new sample or instrument"
            }
            Action::RecorderDeviceSelect(_) => "Use this audio input device",
            Action::RecorderRescan => "Look for audio input devices again (R)",
            Action::RecorderSetTarget(true) => "Recording target: create a new instrument",
            Action::RecorderSetTarget(false) => "Recording target: add to the current instrument",
            Action::RecorderToggle => "Start or stop recording (Enter/Space)",
            Action::AudioRecordClose => "Close the record dialog (Esc discards the take)",
            Action::OpenSampleRender => {
                "Resample current pattern, one channel or the whole song to a sample"
            }
            Action::SampleRenderScope(0) => "Render the current pattern through the mixer",
            Action::SampleRenderScope(1) => "Render only one channel of the current pattern",
            Action::SampleRenderScope(2) => "Render the whole song (2:00 cap)",
            Action::SampleRenderChannel(_) => "Previous / next channel to render",
            Action::SampleRenderSetTarget(true) => "Rendered sample goes to a new instrument",
            Action::SampleRenderSetTarget(false) => {
                "Rendered sample is added to the current instrument"
            }
            Action::SampleRenderToggleNormalize => "Normalize rendered sample to 0.95 peak",
            Action::SampleRenderConfirm => "Render and add the sample (Enter)",
            Action::SampleRenderCancel => "Cancel rendering (Esc)",
            Action::SampleTrim => "Auto-trim leading and trailing silence",
            Action::SampleSliceTransient => {
                "Slice by transient into a new instrument (one sample per hit)"
            }
            Action::OpenMasterFx => "Open Master FX Rack (Drive/Crush, Delay, Reverb)",
            Action::MasterFxToggle => "Enable or bypass the Master FX bus",
            Action::MasterFxStageToggle(_) => "Toggle this FX stage on or off",
            Action::MasterFxDelaySyncToggle => "Toggle tempo-synced vs free ms delay time",
            Action::MasterFxPreset(_) => "Load this Master FX preset",
            Action::AudioDeviceSelect(_) => "Use this audio output device",
            Action::AudioDeviceRescan => "Look for audio devices again (R)",
            Action::AudioDevicesClose => "Close the device picker (Esc)",
            Action::AudioRecordOffset(_) => "MIDI record offset (- / +, 0 resets)",
            Action::AudioRecordOffsetReset => "Reset the MIDI record offset (0)",
            Action::AudioSetBuffer(_) => "Set audio buffer size (AUTO/512/1024/2048/4096)",
            Action::GridColumnAdd => "Append a channel column to GRID (Ins)",
            Action::GridColumnRemove => {
                "Remove last GRID column (- LAST); Ctrl+Del removes selected"
            }
            Action::GridColumnPick(_) => "Change instrument for selected GRID column (I)",
            Action::GridNotePickerOpen => "Pick paint note & scale/key",
            Action::GridFxOpen => "Open FX Assist for selected GRID step",
            Action::GridColumnRoot => "Latch root-note editing for selected column",
            Action::GridPaintVelocityStep(_) => {
                "Adjust selected GRID step velocity (empty step: paint velocity for new steps)"
            }
            Action::GridStep(_, _) => {
                "Click/drag paints; double-click clears; Del clears step/selection"
            }
            Action::GridSetupOpen => "Add another GRID instrument from group or kit",
            Action::GridOpenAt(_) => "Click to open this channel in GRID editor (F4)",
            Action::GridCreateLoom3Acid => "Create a Loom3 Classic bassline + 16-step acid GRID",
            Action::GridToggleAcidView => "Switch between horizontal ACID and vertical STEP views",
            Action::GridPreviewToggle => "Play/stop just this GRID page (Space / F5)",
            Action::GridAcidRand => "Generate a scale-aware 16-step acid line",
            Action::GridAcidMutate => "Mutate a few steps while keeping the groove",
            Action::GridAcidRotate(_) => "Rotate all 16 steps left or right",
            Action::GridAcidTranspose(_) => "Transpose lit acid notes",
            Action::GridAcidClearPage => "Clear all 16 steps on this page",
            Action::GridAcidLockModeToggle => {
                "Switch lock bar lane between CUT (Zxx) and RES (Yxx)"
            }
            Action::GridStepToggleAccent => "Toggle Loom3 accent on selected step (Shift+A)",
            Action::GridStepToggleSlide => "Toggle Loom3 slide on selected step (Shift+S)",
            Action::InstrumentAddNew => "Add instrument, import WAV/FLAC/MP3, or drum kit",
            Action::RemoveInstrument => "Remove/clear selected instrument (undoable)",
            Action::InstrumentSelect(_) => {
                "Click=preview  Shift=range  Ctrl=cherry-pick  Del=remove  Drag=reorder  2x=rename"
            }
            Action::Tab(Screen::Pattern) => "Pattern editor (F2)",
            Action::Tab(Screen::Instrument) => "Instrument & layers editor (F3)",
            Action::Tab(Screen::Grid) => "GRID step sequencer (F4 / Ctrl+Shift+B)",
            Action::Tab(Screen::Orders) => "Order list (F12)",
            Action::Tab(Screen::Arranger) => "Song Arranger lane matrix (Ctrl+Shift+M)",
            Action::ArrangerInsertNewSlot => "Insert a new empty pattern slot below",
            Action::ArrangerCopySlot => "Copy selected slot and lane overrides (Ctrl+C)",
            Action::ArrangerCutSlot => "Cut selected slot and lane overrides (Ctrl+X)",
            Action::ArrangerPasteSlot => "Paste copied slot over selected slot (Ctrl+V)",
            Action::ArrangerPasteInsertSlot => "Insert copied slot below cursor (Ctrl+Shift+V)",
            Action::ArrangerPlaySlot(_) => "Play from this slot",
            Action::ArrangerSlotMenuAction(_) => "Run slot action",
            Action::ArrangerRouteChannel(_) => {
                "Open Routing for this channel: sends, filter, ducking (CHANNELS tab)"
            }
            Action::ArrangerPanChannel(_) => "Open the quick PAN popup for this channel",
            Action::ArrangerPanPreset(_, 0) => "Pan hard left (0)",
            Action::ArrangerPanPreset(_, 128) => "Center pan (128)",
            Action::ArrangerPanPreset(_, 255) => "Pan hard right (255)",
            Action::ArrangerPanPreset(_, _) => "Set channel pan",
            Action::ArrangerPanStep(_, d) if *d < 0 => "Pan left",
            Action::ArrangerPanStep(_, _) => "Pan right",
            Action::Tab(Screen::Jam) => "Live Jam clip & stem launcher (Ctrl+J)",
            Action::JamViewToggle => "Switch between CLIPS launcher and STEMS matrix (Tab)",
            Action::JamQuantizeCycle => {
                "Cycle clip launch quantize: PAT / 16r / 32r / NOW (Shift+Q)"
            }
            Action::JamAutoChainToggle => "Toggle LOOP current clip vs SEQ auto-chain (Shift+C)",
            Action::JamCaptureToggle => "Record live clip launches to capture a song (Shift+R)",
            Action::JamCaptureCommit => "Apply captured Jam sequence to song orders (Shift+A)",
            Action::JamCaptureClear => "Clear captured Jam sequence",
            Action::JamPadNote(_) => "Play this scale-locked pad note",
            Action::JamStemLaunch(_, _) => "Queue scene or toggle stem mute when playing",
            Action::JamStemToggleMute(_) => "Mute or unmute this channel stem",
            Action::JamUnmuteAll => "Unmute all channels",
            Action::Tab(Screen::Visualizer) => "Scopes & spectrum analyzer (Ctrl+K)",
            Action::Tab(Screen::Help) => "Full manual & shortcut reference",
            Action::Tab(Screen::Tutorial) => "Guided tutorial (Ctrl+T)",
            Action::DeckScopeToggle => "Toggle deck oscilloscope / spectrum view",
            _ => return None,
        };
        Some(s.to_string())
    }

    /// Apply a built-in theme preset and persist it when configured.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
        if let Some(path) = &self.theme_config_path {
            let _ = super::theme::save_to_path(path, self.theme);
        }
        self.set_status(format!("Theme: {}", self.theme.name()));
    }

    /// Advance to the next built-in colour theme preset.
    pub fn cycle_theme(&mut self) {
        let next = self.theme.next();
        self.set_theme(next);
    }

    /// Open/close the top-bar theme dropdown.
    pub fn theme_menu_toggle(&mut self) {
        self.theme_menu_open = !self.theme_menu_open;
        self.theme_menu_hover = if self.theme_menu_open {
            Some(self.theme.index())
        } else {
            None
        };
    }

    /// Pick a theme from the dropdown by index and close it.
    pub fn theme_select(&mut self, idx: usize) {
        if let Some(&theme) = Theme::all().get(idx) {
            self.set_theme(theme);
        }
        self.theme_menu_open = false;
        self.theme_menu_hover = None;
    }

    /// Advance the spectrum analyzer once per UI frame.
    pub fn update_visuals(&mut self) {
        let engine = Arc::clone(&self.engine);
        let eng = engine.lock().unwrap_or_else(|p| p.into_inner());
        self.vis.update(&eng);
    }

    /// Advance the spectrum analyzer from a lock-free shadow [`Engine`].
    pub fn update_visuals_from(&mut self, eng: &Engine) {
        self.vis.update(eng);
    }

    /// Topic for F1 / `?` based on the active dialog, or the active screen.
    pub fn current_help_target(&self) -> HelpTarget {
        if let Some(dialog) = &self.dialog {
            HelpTarget::for_dialog(dialog)
        } else {
            HelpTarget::for_screen(self.screen)
        }
    }

    /// Open the contextual visual help overlay for the current screen/dialog.
    pub fn open_context_help(&mut self) {
        if self.context_help.is_some() {
            return;
        }
        let target = self.current_help_target();
        self.lock().stop_preview();
        self.preview_active = false;
        self.sample_preview_active = false;
        self.pattern_preview_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
        self.midi_active_note = None;
        self.midi_keys_down.clear();
        self.midi_sustained.clear();
        self.midi_sustain = false;
        self.mixer_drag = None;
        self.fx_drag = None;
        self.scale_menu_anchor = None;
        self.jam_scale_menu_open = false;
        self.jam_scale_menu_hover = None;
        self.chord_type_menu_open = false;
        self.chord_type_menu_hover = None;
        self.theme_menu_open = false;
        self.theme_menu_hover = None;
        self.arr_pan_popup = None;
        self.arr_pan_drag = false;
        // Always remember the active tab, even when a dialog supplies the
        // initial help topic. That keeps F1 aware of the currently open tab.
        let mut state = ContextHelpState::new(target);
        state.origin_topic = HelpTarget::for_screen(self.screen);
        self.context_help = Some(state);
    }

    pub fn close_context_help(&mut self) {
        self.context_help = None;
    }

    pub fn cycle_context_help(&mut self, delta: i32) {
        if let Some(state) = self.context_help.as_mut() {
            state.step(delta);
        }
    }

    pub fn open_context_help_item(&mut self, idx: usize) {
        if let Some(state) = self.context_help.as_mut() {
            state.open_item(idx);
        }
    }

    pub fn context_help_back(&mut self) {
        if let Some(state) = self.context_help.as_mut() {
            if !state.back() {
                self.context_help = None;
            }
        }
    }

    pub fn context_help_step_item(&mut self, delta: i32) {
        if let Some(state) = self.context_help.as_mut() {
            state.step_item(delta);
        }
    }

    pub fn context_help_jump_to_origin(&mut self) {
        if let Some(state) = self.context_help.as_mut() {
            state.jump_to_origin();
        }
    }

    pub fn status_message(&self) -> Option<&str> {
        match &self.status {
            Some((s, t)) if t.elapsed() < Duration::from_secs(4) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn current_instrument_number(&self) -> u8 {
        self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8)
    }

    pub fn clamp_selection(&mut self) {
        let __engine_arc = Arc::clone(&self.engine);
        let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let ch = eng.module.channels.max(1);
        if let Some(idx) = self.pattern_edit {
            if idx >= eng.module.patterns.len() {
                self.pattern_edit = None;
            }
        }
        if let Some(idx) = self.selected_group {
            if idx >= eng.module.channel_groups.len() {
                self.selected_group = None;
            }
        }
        if let Some(idx) = self.selected_instrument_group {
            if idx >= eng.module.instrument_groups.len() {
                self.selected_instrument_group = None;
            }
        }
        if let Some((a, b)) = self.instrument_sel {
            let max = eng.module.instruments.len().saturating_sub(1);
            if a > max || b > max {
                self.instrument_sel = None;
            }
        }
        if !self.instrument_multi.is_empty() {
            let max = eng.module.instruments.len().min(MAX_INSTRUMENTS);
            self.instrument_multi.retain(|&i| i < max);
            self.instrument_multi.sort_unstable();
            self.instrument_multi.dedup();
        }
        if self.cursor_channel >= ch {
            self.cursor_channel = ch - 1;
        }
        let pat_idx = self.current_pattern_index(&eng.module);
        let rows = eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64);
        if self.cursor_row >= rows {
            self.cursor_row = rows.saturating_sub(1);
        }
        if eng.module.grids.is_empty() {
            self.grid_index = 0;
            self.grid_row = 0;
            self.grid_col = 0;
            self.grid_page = 0;
            self.grid_col_scroll = 0;
            self.grid_sel = None;
            self.grid_drag_active = false;
            self.grid_drag_moved = false;
            self.grid_note_latch = false;
            self.grid_paint = None;
            self.grid_paint_note = None;
            self.grid_palette_popup = None;
            self.grid_note_picker = None;
            self.grid_last_click = None;
            self.grid_paint_drag = false;
            self.grid_paint_last = None;
            self.grid_paint_before = None;
        } else {
            if self.grid_index >= eng.module.grids.len() {
                self.grid_index = eng.module.grids.len() - 1;
            }
            let cols = eng.module.grids[self.grid_index].columns.len();
            if self.grid_col >= cols {
                self.grid_col = cols.saturating_sub(1);
            }
            let pages = crate::grid::page_count(rows);
            if self.grid_page >= pages {
                self.grid_page = pages.saturating_sub(1);
            }
            self.grid_row = self.grid_row.min(crate::grid::GRID_STEPS.saturating_sub(1));
            if self.grid_col < self.grid_col_scroll {
                self.grid_col_scroll = self.grid_col;
            } else if self.grid_col >= self.grid_col_scroll + crate::grid::GRID_VISIBLE_COLS {
                self.grid_col_scroll = self.grid_col + 1 - crate::grid::GRID_VISIBLE_COLS;
            }
            let max_scroll = cols.saturating_sub(crate::grid::GRID_VISIBLE_COLS);
            self.grid_col_scroll = self.grid_col_scroll.min(max_scroll);
            if let Some(sel) = self.grid_sel {
                let steps = crate::grid::GRID_STEPS;
                if cols == 0
                    || sel.anchor_col >= cols
                    || sel.col >= cols
                    || sel.anchor_row >= steps
                    || sel.row >= steps
                {
                    self.grid_sel = None;
                }
            }
        }
        if self.screen == Screen::Pattern {
            let lanes = eng.module.pattern_lanes();
            let max_scroll = lanes.len().saturating_sub(PAT_VISIBLE_CHANNELS);
            if self.scroll_channel > max_scroll {
                self.scroll_channel = max_scroll;
            }
            let visible: Vec<(usize, usize)> = lanes
                .iter()
                .enumerate()
                .filter_map(|(li, lane)| match lane {
                    PatternLane::Channel(ch) => Some((li, *ch)),
                    PatternLane::Group(_) => None,
                })
                .collect();
            if !visible.is_empty() {
                let chosen = visible
                    .iter()
                    .find(|(_, c)| *c == self.cursor_channel)
                    .copied()
                    .or_else(|| {
                        visible
                            .iter()
                            .find(|(_, c)| *c >= self.cursor_channel)
                            .copied()
                    })
                    .unwrap_or_else(|| *visible.last().unwrap());
                self.cursor_channel = chosen.1;
                if chosen.0 < self.scroll_channel {
                    self.scroll_channel = chosen.0;
                } else if chosen.0 >= self.scroll_channel + PAT_VISIBLE_CHANNELS {
                    self.scroll_channel = chosen.0 + 1 - PAT_VISIBLE_CHANNELS;
                }
            }
        } else {
            let max_scroll_ch = ch.saturating_sub(PAT_VISIBLE_CHANNELS);
            if self.scroll_channel > max_scroll_ch {
                self.scroll_channel = max_scroll_ch;
            }
            if self.cursor_channel < self.scroll_channel {
                self.scroll_channel = self.cursor_channel;
            } else if self.cursor_channel >= self.scroll_channel + PAT_VISIBLE_CHANNELS {
                self.scroll_channel = self.cursor_channel + 1 - PAT_VISIBLE_CHANNELS;
            }
        }
        if self.cursor_row < self.scroll_row {
            self.scroll_row = self.cursor_row;
        } else if self.cursor_row >= self.scroll_row + PAT_VISIBLE_ROWS {
            self.scroll_row = self.cursor_row + 1 - PAT_VISIBLE_ROWS;
        }
        if self.selected_order >= eng.module.orders.len() {
            self.selected_order = eng.module.orders.len().saturating_sub(1);
        }
        let ins = eng
            .module
            .instruments
            .get((self.selected_instrument.max(1) - 1) as usize);
        let n_samples = ins.map(|i| i.samples.len()).unwrap_or(0);
        if n_samples == 0 {
            self.selected_sample = 0;
        } else if self.selected_sample >= n_samples {
            self.selected_sample = n_samples - 1;
        }
        self.selected_instrument = self.selected_instrument.clamp(1, MAX_INSTRUMENTS as u8);
        let pages = ch.div_ceil(SIDEBAR_MIX_CHANNELS).max(1);
        if self.ch_page >= pages {
            self.ch_page = pages - 1;
        }
        let deck_visible = DECK_ORDER_VISIBLE_CHANNELS;
        self.deck_ch_scroll = self.deck_ch_scroll.min(ch.saturating_sub(deck_visible));
    }

    pub fn clamp_all(&mut self) {
        self.clamp_selection();
    }

    // ---- Pattern block operations ------------------------------------------

    // ---- Sound Lab (offline sample designer) ------------------------------

    // ---- Pattern Tools (selection batch operations) ------------------------

    // ---- FX Assist ---------------------------------------------------------

    /// Active sub-row pixel offset for the pattern grid (zero when follow is
    /// off or the pattern screen is not showing).
    pub fn pattern_scroll_offset(&self) -> i32 {
        if self.follow_playback && self.screen == Screen::Pattern {
            self.pattern_scroll_offset_px
        } else {
            0
        }
    }

    /// Signed top row index of the pattern grid currently drawn on screen.
    pub fn pattern_view_top_row(&self) -> i32 {
        if self.follow_playback && self.screen == Screen::Pattern && self.pattern_centered_follow {
            self.pattern_view_top
        } else {
            self.scroll_row as i32
        }
    }

    pub fn current_pattern_index(&self, module: &Module) -> usize {
        if let Some(idx) = self.pattern_edit {
            if idx < module.patterns.len() {
                return idx;
            }
        }
        module.pattern_for_order(
            self.selected_order
                .min(module.orders.len().saturating_sub(1)),
        )
    }

    pub fn visible_channels(&self) -> usize {
        PAT_VISIBLE_CHANNELS
    }

    // ---- Selection helpers -------------------------------------------------

    /// Visible screen-space frame rect and Loop? toggle for the current
    /// pattern block selection, clipped to the shown rows/channels. Returns
    /// `None` when there is no selection or it is scrolled out of view.
    pub fn pattern_selection_frame(&self, module: &Module) -> Option<PatternSelectionFrame> {
        self.pattern_selection_frame_at(
            module,
            self.pattern_view_top_row(),
            self.pattern_scroll_offset(),
        )
    }

    /// Like [`pattern_selection_frame`](Self::pattern_selection_frame), using
    /// an explicit `(view_top, row_px)` origin so rendering stays exact with
    /// the rows drawn in the same frame during smooth follow playback.
    pub fn pattern_selection_frame_at(
        &self,
        module: &Module,
        view_top: i32,
        row_px: i32,
    ) -> Option<PatternSelectionFrame> {
        if self.screen != Screen::Pattern {
            return None;
        }
        let sel = self.pattern_sel?;
        let pat_idx = self.current_pattern_index(module);
        let rows = module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(0);
        if rows == 0 {
            return None;
        }
        let (r0, mut r1, c0, c1) = sel.bounds();
        if r0 >= rows {
            return None;
        }
        // A single clicked cell is a note audition, not a block selection:
        // only multi-cell selections show the outline and Loop? checkbox.
        if r0 == r1 && c0 == c1 {
            return None;
        }
        r1 = r1.min(rows - 1);
        let lanes = module.pattern_lanes();
        let mut slot_min: Option<usize> = None;
        let mut slot_max: Option<usize> = None;
        for slot in 0..PAT_VISIBLE_CHANNELS {
            let Some(lane) = lanes.get(self.scroll_channel + slot).copied() else {
                break;
            };
            if let PatternLane::Channel(ch) = lane {
                if ch >= c0 && ch <= c1 {
                    slot_min.get_or_insert(slot);
                    slot_max = Some(slot);
                }
            }
        }
        let (slot_min, slot_max) = (slot_min?, slot_max?);
        let grid_top = PAT_ROWS_Y;
        let grid_bottom = PAT_ROWS_Y + PAT_VISIBLE_ROWS as i32 * PAT_ROW_H;
        let raw_y0 = PAT_ROWS_Y + (r0 as i32 - view_top) * PAT_ROW_H - row_px;
        let raw_y1 = PAT_ROWS_Y + (r1 as i32 + 1 - view_top) * PAT_ROW_H - row_px;
        let y0 = raw_y0.max(grid_top);
        let y1 = raw_y1.min(grid_bottom);
        if y1 <= y0 {
            return None;
        }
        let x = PAT_GUTTER + slot_min as i32 * PAT_CELL_W - 1;
        let w = (slot_max - slot_min + 1) as i32 * PAT_CELL_W;
        let h = y1 - y0;
        // Button bar anchored inside the frame's bottom-right corner:
        // [Loop? x] [▼] [▲]
        const LOOP_W: i32 = 52;
        const BTN_W: i32 = 12;
        const BOX_H: i32 = 12;
        const GAP: i32 = 2;
        const BAR_W: i32 = LOOP_W + GAP + BTN_W + GAP + BTN_W;
        let bx = (x + w - BAR_W - 2).max(x + 1);
        let by = (y0 + h - BOX_H - 2)
            .max(y0)
            .min(grid_bottom - BOX_H)
            .max(grid_top);
        let down_x = bx + LOOP_W + GAP;
        let up_x = down_x + BTN_W + GAP;
        Some(PatternSelectionFrame {
            x,
            y: y0,
            w,
            h,
            toggle: (bx, by, LOOP_W, BOX_H),
            transpose_down: (down_x, by, BTN_W, BOX_H),
            transpose_up: (up_x, by, BTN_W, BOX_H),
        })
    }

    // ---- Pattern editing ---------------------------------------------------

    pub const UNDO_MAX_ENTRIES: usize = 100;
    /// Approximate memory budget for the undo/redo history (64 MiB). Sample
    /// PCM shared with the live module or other snapshots is not counted.
    pub const UNDO_MAX_BYTES: usize = 64 * 1024 * 1024;

    // ---- Edit step, live record and line operations ------------------------

    // ---- Launchkey pad LED feedback ---------------------------------------

    const LK_OFF: u8 = 0;
    const LK_RED: u8 = 5;
    const LK_ORANGE: u8 = 9;
    const LK_YELLOW: u8 = 13;
    const LK_GREEN: u8 = 19;
    const LK_CYAN: u8 = 37;
    const LK_BLUE: u8 = 45;

    // ---- Numeric field helpers --------------------------------------------

    // ---- Instrument screen actions ----------------------------------------

    // ---- Sample operations -------------------------------------------------

    // ---- File workflows ----------------------------------------------------

    // ---- File workflows ----------------------------------------------------

    // ---- Song Arranger -----------------------------------------------------

    pub fn module_modified(&self) -> bool {
        self.lock().module.modified
    }

    // ---- Order / song settings ---------------------------------------------

    // ---- Prompts ------------------------------------------------------------

    // ---- Live Jam clip launcher -------------------------------------------

    // ---- Action dispatch ----------------------------------------------------
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SampleOp {
    Normalize,
    Reverse,
    Crop,
    Silence,
    FadeIn,
    FadeOut,
    AmpUp,
    AmpDown,
    LoopSel,
    LoopOff,
    ClearSel,
    StereoMono,
    SwapChannels,
    MsEncode,
    MsDecode,
    Narrow,
    Widen,
    Trim,
}

/// Wrap text into lines of at most `width` characters for dialogs.
/// Wrap import notes into display lines with a leading "- " (continuation
/// lines get two spaces). Shared by the notes dialog renderer and scroller.
pub fn import_notes_lines(notes: &[String], width: usize) -> Vec<String> {
    let mut out = Vec::new();
    let wrap = width.saturating_sub(2).max(8);
    for note in notes {
        for (i, line) in wrap_text(note, wrap).into_iter().enumerate() {
            if i == 0 {
                out.push(format!("- {line}"));
            } else {
                out.push(format!("  {line}"));
            }
        }
    }
    out
}

pub fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut line = String::new();
        for word in raw.split_whitespace() {
            if line.is_empty() {
                if word.chars().count() > width {
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        chunk.push(ch);
                        if chunk.chars().count() >= width {
                            lines.push(std::mem::take(&mut chunk));
                        }
                    }
                    line = chunk;
                } else {
                    line.push_str(word);
                }
            } else if line.chars().count() + 1 + word.chars().count() <= width {
                line.push(' ');
                line.push_str(word);
            } else {
                lines.push(std::mem::take(&mut line));
                if word.chars().count() > width {
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        chunk.push(ch);
                        if chunk.chars().count() >= width {
                            lines.push(std::mem::take(&mut chunk));
                        }
                    }
                    line = chunk;
                } else {
                    line.push_str(word);
                }
            }
        }
        lines.push(line);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Create the default startup module ("Midnight Acid").
pub fn startup_module() -> Module {
    crate::project::parse_project(crate::demo::EMBEDDED_MIDNIGHT_ACID)
        .unwrap_or_else(|_| build_demo_song())
}

/// Filename extensions LoomTrak can open (also used for folder navigation).
pub fn is_module_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".xm")
        || lower.ends_with(".mod")
        || lower.ends_with(".s3m")
        || lower.ends_with(".it")
        || lower.ends_with(".sid")
        || lower.ends_with(".loomtrak")
}

/// Sorted supported module/project files next to `path` (same folder, using
/// the same case-insensitive filename order as the file browser).
fn module_files_in_dir(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(is_module_filename)
        })
        .collect();
    files.sort_by(|a, b| {
        let an = a
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let bn = b
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        an.cmp(&bn).then_with(|| a.cmp(b))
    });
    files
}

fn sibling_module_files(path: &Path) -> Vec<PathBuf> {
    let Some(dir) = path.parent() else {
        return Vec::new();
    };
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    module_files_in_dir(dir)
}

/// Index of `path` in a folder listing from [`sibling_module_files`].
fn sibling_module_position(files: &[PathBuf], path: &Path) -> Option<usize> {
    let name = path.file_name()?;
    files.iter().position(|p| p.file_name() == Some(name))
}
