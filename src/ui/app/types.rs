//! Shared `App` state types, dialogs, actions and lightweight value helpers.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use crate::model::*;
use crate::ui::app::{AiField, AiTab};
use crate::ui::fx_assist::FxAssistState;
use crate::ui::layout::*;
use crate::ui::pattern_tools::PatternToolsState;
use crate::ui::sound_lab::SoundLabState;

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
    /// Create a curated ChipTune/SID kit + GRID from `grid::SID_KITS[idx]`.
    GridCreateSidKit(usize),
    /// Open the custom SID preset kit picker (choose presets for a Group + GRID).
    GridSidCustom,
    /// Toggle mark for one SID preset in the custom SID kit picker.
    GridSidToggle(usize),
    /// Clear all marks in the custom SID kit picker.
    GridSidClear,
    /// Restore the default CHIP CLASSIC marks in the custom SID kit picker.
    GridSidDefault,
    /// Build the marked SID presets into an Instrument Group + GRID.
    GridSidConfirm,
    /// Close the custom SID kit picker without creating anything.
    GridSidCancel,
    /// Create a fresh Loom3 Classic instrument + 1-channel acid GRID.
    GridCreateLoom3Acid,
    /// Create a LOOM3 ACID GRID from built-in Sound Lab preset `idx`.
    GridCreateLoom3Preset(usize),
    /// Open the built-in + custom LOOM3 preset picker to create a new GRID.
    GridLoom3Presets,
    /// Record audio and immediately slice it into a new GRID (new instrument).
    GridRecordAudio,
    /// Open the Slice planner for the selected audio sample as a new GRID.
    GridSliceSelected,
    /// Toggle between horizontal `ACID` and vertical `STEP` views.
    GridToggleAcidView,
    /// Play/stop preview of only the active GRID page.
    GridPreviewToggle,
    /// Toggle Loom3 waveform (`SAW`/`SQUARE`) in acid GRID mode.
    GridAcidWaveToggle,
    GridAcidPresetOpen,
    GridAcidPresetApply(usize),
    GridAcidPresetCancel,
    GridAcidPresetPrev,
    GridAcidPresetNext,
    /// Open the list of existing GRID instruments (click the GRID title).
    GridSelectOpen,
    /// Close the existing-GRID picker list.
    GridSelectClose,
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
    /// Toggle one step cell `(page, column, step row)` in the multi-page STEP view.
    GridStepPage(usize, usize, usize),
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
    /// Select the GRID palette OFF entry to paint key-off cells.
    GridPaletteOff,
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
    /// Select GRID page `idx` as the active page.
    GridPageSelect(usize),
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
    /// Toggle opening the Slice planner right after a recording stops.
    RecorderToggleSliceAfter,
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
    /// Open the Slice dialog from the Sample editor.
    OpenSampleSlice,
    /// Choose slicing mode (0 transient, 1 beat grid, 2 equal parts, 3 manual).
    SliceMode(usize),
    /// Hover/tooltip hotspot for the transient sensitivity rotary knob.
    SliceSensitivityKnob,
    /// Play/stop auditioning the current slice plan (Space in Slice dialog).
    SlicePreviewToggle,
    /// Step the transient slice cap down/up.
    SliceMaxSlices(i32),
    /// Step the beat-grid division left/right.
    SliceGridDiv(i32),
    /// Step the equal-parts count down/up.
    SliceEqualParts(i32),
    /// Toggle slicing the selection vs the whole sample.
    SliceToggleRegion,
    /// Toggle per-slice peak normalization.
    SliceToggleNormalize,
    /// Toggle snapping slice boundaries to zero crossings.
    SliceToggleZeroSnap,
    /// Toggle short fade-in/out edges on slices.
    SliceToggleEdgeFade,
    /// Remove the selected slice from the planned slice list.
    SliceRemove,
    /// Choose destination: 0 merged instrument, 1 instrument group.
    SliceDestination(usize),
    /// Toggle creating a GRID from the instrument group.
    SliceToggleCreateGrid,
    /// Apply the slice plan.
    SliceConfirm,
    /// Close the Slice dialog without changing the song.
    SliceCancel,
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
    SoundLabSavePreset,
    SoundLabSavePresetConfirm,
    SoundLabSavePresetCancel,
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
    /// Choose the instrument-level panel tab (0 ENVELOPE, 1 MAP).
    InstrumentTab(usize),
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
    InstrumentAddLoom3,
    InstrumentAddKit(usize),
    InstrumentAddCancel,
    RemoveInstrument,
    DuplicateInstrument,
    MoveSampleNewInstrument,
    /// Choose a source type for the New Layer dialog (0 Synth, 1 Drum, 2 FX, 3 SID).
    NewLayerTypeChoose(usize),
    /// New Layer dialog: open Record Audio targeted at the current instrument.
    NewLayerRecord,
    /// Open the Starter Kit sound picker to add a kit sound as a layer.
    OpenStarterLayerPicker,
    /// Add Starter Kit sound index `idx` as a layer to the current instrument.
    StarterLayerAdd(usize),
    /// Select and preview a Starter Kit sound without adding it.
    StarterLayerSelect(usize),
    /// Replay the preview of the selected Starter Kit sound (Space).
    StarterLayerPreview,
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
    /// Choose a Sample Editor inspector tab (0 EDIT, 1 LOOP/FX, 2 PARAMS, 3 INFO).
    SampleTab(usize),
    /// Zoom the sample waveform in/out (preserving the view centre).
    SampleZoom(i32),
    /// Fit the whole sample in the waveform view.
    SampleZoomFit,
    /// Scroll a zoomed waveform view left/right by quarter-view steps.
    SampleScroll(i32),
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
    /// Custom ChipTune/SID kit picker: mark presets and build a Group + GRID.
    GridSidPicker(GridSidPickerState),
    /// LOOM3 preset picker for the horizontal GRID ACID view (built-in + custom).
    GridAcidPreset(GridAcidPresetState),
    /// Existing GRID instrument picker opened by clicking the GRID header name.
    GridSelect(GridSelectState),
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
    /// Sample slicing planner (transient / beat grid / equal / manual markers).
    SampleSlice(SampleSliceState),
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

/// What a LOOM3 preset picker modal does when a preset is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AcidPresetTarget {
    /// Apply the preset to the active GRID's LOOM3 instrument.
    #[default]
    Grid,
    /// Create a new standalone LOOM3 instrument in `instrument` (0-based).
    NewInstrument { instrument: Option<usize> },
    /// Create a new 1-column LOOM3 ACID GRID from the chosen preset.
    NewGrid,
}

/// Interactive state for the GRID/Add-Instrument LOOM3 preset picker modal.
#[derive(Clone, Debug)]
pub struct GridAcidPresetState {
    pub user_presets: Vec<crate::preset_store::UserPreset>,
    pub entries: Vec<usize>,
    pub selected: usize,
    pub scroll: usize,
    pub message: String,
    pub target: AcidPresetTarget,
}

impl GridAcidPresetState {
    pub fn new() -> Self {
        Self::with_presets(crate::preset_store::load_presets())
    }

    pub fn with_presets(user_presets: Vec<crate::preset_store::UserPreset>) -> Self {
        let entries = crate::preset_store::preset_entries_for_model(
            crate::synth::SoundModel::Acid,
            &user_presets,
        );
        Self {
            user_presets,
            entries,
            selected: 0,
            scroll: 0,
            message: String::new(),
            target: AcidPresetTarget::Grid,
        }
    }

    pub fn for_new_instrument(
        user_presets: Vec<crate::preset_store::UserPreset>,
        instrument: Option<usize>,
    ) -> Self {
        let mut state = Self::with_presets(user_presets);
        state.target = AcidPresetTarget::NewInstrument { instrument };
        state
    }

    pub fn label(&self, idx: usize) -> String {
        crate::preset_store::resolve_preset(idx, &self.user_presets)
            .map(|(name, _)| name)
            .unwrap_or_else(|| "?".into())
    }

    pub fn move_selection(&mut self, delta: i32, visible: usize) {
        let n = self.entries.len();
        if n == 0 {
            self.selected = 0;
            self.scroll = 0;
            return;
        }
        let cur = self.selected.min(n - 1) as i32;
        self.selected = (cur + delta).rem_euclid(n as i32) as usize;
        self.ensure_visible(visible);
    }

    pub fn select(&mut self, idx: usize, visible: usize) {
        if idx < self.entries.len() {
            self.selected = idx;
            self.ensure_visible(visible);
        }
    }

    fn ensure_visible(&mut self, visible: usize) {
        self.scroll =
            visible_scroll_offset(self.scroll, self.selected, self.entries.len(), visible);
    }

    pub fn scroll_rows(&mut self, delta: i32, visible: usize) {
        let max_scroll = self.entries.len().saturating_sub(visible);
        self.scroll = (self.scroll as i32 + delta).clamp(0, max_scroll as i32) as usize;
    }
}

impl Default for GridAcidPresetState {
    fn default() -> Self {
        Self::new()
    }
}

/// Interactive state for the existing-GRID picker modal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridSelectState {
    pub selected: usize,
    pub scroll: usize,
}

impl GridSelectState {
    pub fn move_selection(&mut self, delta: i32, total: usize, visible: usize) {
        if total == 0 {
            self.selected = 0;
            self.scroll = 0;
            return;
        }
        let cur = self.selected.min(total - 1) as i32;
        self.selected = (cur + delta).rem_euclid(total as i32) as usize;
        self.ensure_visible(total, visible);
    }

    pub fn select(&mut self, idx: usize, total: usize, visible: usize) {
        if idx < total {
            self.selected = idx;
            self.ensure_visible(total, visible);
        }
    }

    fn ensure_visible(&mut self, total: usize, visible: usize) {
        self.scroll = visible_scroll_offset(self.scroll, self.selected, total, visible);
    }

    pub fn scroll_rows(&mut self, delta: i32, total: usize, visible: usize) {
        let max_scroll = total.saturating_sub(visible);
        self.scroll = (self.scroll as i32 + delta).clamp(0, max_scroll as i32) as usize;
    }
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
    /// First visible row in the scrollable 20-row picker list.
    pub scroll: usize,
}

/// Custom SID kit picker: all 24 SID presets are shown in a two-column list.
/// `marked` stores global Sound Lab preset indices in display order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridSidPickerState {
    /// Highlighted row (0-based index into `grid::sid_preset_indices()`).
    pub selected: usize,
    /// Marked global preset indices.
    pub marked: Vec<usize>,
    pub message: String,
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
    /// Open the Slice planner on the new sample after stopping the take.
    pub slice_after: bool,
    pub recording: bool,
    pub message: String,
}

/// In-flight background audio-input open (CPAL device open can block or hang
/// on a broken audio-server route, so it never runs on the UI thread).
pub struct RecorderOpenPending {
    pub rx: Receiver<Result<crate::recorder::Recorder, String>>,
    pub shown: String,
    pub is_default: bool,
    pub started: Instant,
}

/// In-flight background input-device enumeration.
pub struct RecorderListPending {
    pub rx: Receiver<Result<Vec<crate::recorder::InputDevice>, String>>,
    pub wanted: Option<String>,
    pub reopen: bool,
    pub started: Instant,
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

/// Slicing method in the Sample editor's Slice dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliceModeUi {
    Transient,
    Grid,
    Equal,
    Manual,
}

impl SliceModeUi {
    pub const ALL: [SliceModeUi; 4] = [
        SliceModeUi::Transient,
        SliceModeUi::Grid,
        SliceModeUi::Equal,
        SliceModeUi::Manual,
    ];

    pub fn index(self) -> usize {
        match self {
            SliceModeUi::Transient => 0,
            SliceModeUi::Grid => 1,
            SliceModeUi::Equal => 2,
            SliceModeUi::Manual => 3,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL
            .get(idx)
            .copied()
            .unwrap_or(SliceModeUi::Transient)
    }

    pub fn label(self) -> &'static str {
        match self {
            SliceModeUi::Transient => "TRANSIENT",
            SliceModeUi::Grid => "BEAT GRID",
            SliceModeUi::Equal => "EQUAL PARTS",
            SliceModeUi::Manual => "MANUAL",
        }
    }
}

/// Tabs in the Instrument editor's left instrument-level panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstrumentTab {
    Envelope,
    Map,
}

impl InstrumentTab {
    pub const ALL: [InstrumentTab; 2] = [InstrumentTab::Envelope, InstrumentTab::Map];

    pub fn index(self) -> usize {
        match self {
            InstrumentTab::Envelope => 0,
            InstrumentTab::Map => 1,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL
            .get(idx)
            .copied()
            .unwrap_or(InstrumentTab::Envelope)
    }

    pub fn label(self) -> &'static str {
        match self {
            InstrumentTab::Envelope => "ENVELOPE",
            InstrumentTab::Map => "MAP",
        }
    }
}

/// Tabs in the Sample editor's bottom inspector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleTab {
    Edit,
    LoopFx,
    Params,
    Info,
}

impl SampleTab {
    pub const ALL: [SampleTab; 4] = [
        SampleTab::Edit,
        SampleTab::LoopFx,
        SampleTab::Params,
        SampleTab::Info,
    ];

    pub fn index(self) -> usize {
        match self {
            SampleTab::Edit => 0,
            SampleTab::LoopFx => 1,
            SampleTab::Params => 2,
            SampleTab::Info => 3,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(SampleTab::Edit)
    }

    pub fn label(self) -> &'static str {
        match self {
            SampleTab::Edit => "EDIT",
            SampleTab::LoopFx => "LOOP / FX",
            SampleTab::Params => "PARAMS",
            SampleTab::Info => "INFO",
        }
    }
}

/// Output layout for a slice pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliceDestinationUi {
    MergedInstrument,
    InstrumentGroup,
    LayersInInstrument,
}

impl SliceDestinationUi {
    pub const ALL: [SliceDestinationUi; 3] = [
        SliceDestinationUi::MergedInstrument,
        SliceDestinationUi::InstrumentGroup,
        SliceDestinationUi::LayersInInstrument,
    ];

    pub fn index(self) -> usize {
        match self {
            SliceDestinationUi::MergedInstrument => 0,
            SliceDestinationUi::InstrumentGroup => 1,
            SliceDestinationUi::LayersInInstrument => 2,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL
            .get(idx)
            .copied()
            .unwrap_or(SliceDestinationUi::MergedInstrument)
    }

    pub fn label(self) -> &'static str {
        match self {
            SliceDestinationUi::MergedInstrument => "MERGED INSTRUMENT",
            SliceDestinationUi::InstrumentGroup => "INSTRUMENT GROUP",
            SliceDestinationUi::LayersInInstrument => "SPLIT INTO LAYERS",
        }
    }
}

/// Active Slice dialog audition: which slice is sounding and whether it is
/// auto-advancing through the whole plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlicePreviewState {
    pub slice: usize,
    pub sequence: bool,
}

/// Sample Slice dialog state. `bounds` are absolute source-frame boundaries
/// including the active region's start and end; `manual_markers` are absolute
/// interior marker positions used by Manual mode.
#[derive(Clone, Debug, PartialEq)]
pub struct SampleSliceState {
    /// 0-based source instrument slot.
    pub slot: usize,
    /// Sample index in that instrument.
    pub sample: usize,
    /// Selection captured from the waveform (`None` = whole sample).
    pub selection: Option<(usize, usize)>,
    pub use_selection: bool,
    /// Active region in absolute source frames.
    pub region_start: usize,
    pub region_end: usize,
    pub mode: SliceModeUi,
    /// Continuous transient sensitivity 1.0..=9.0 (5.0 = default).
    pub sensitivity: f32,
    /// Maximum transient slices 2..=16.
    pub max_slices: usize,
    /// Beat-grid division index (1/16 .. 1 BAR).
    pub grid_div: usize,
    /// Equal parts 2..=16.
    pub equal_parts: usize,
    pub normalize: bool,
    pub zero_snap: bool,
    pub edge_fade: bool,
    pub destination: SliceDestinationUi,
    pub create_grid: bool,
    pub manual_markers: Vec<usize>,
    /// Computed absolute slice boundaries (empty when unavailable). Kept as
    /// the full contiguous partition for waveform markers; `slices` is the
    /// active output plan and may omit removed slices.
    pub bounds: Vec<usize>,
    /// Active slices as absolute `(start_frame, end_frame)` spans. Removing a
    /// slice drops its span (leaving a skipped region) and renumbers the rest.
    pub slices: Vec<(usize, usize)>,
    /// True after any slices were removed manually; keeps `slices` across
    /// option/destination recomputes while the detected bounds are unchanged.
    pub slices_customized: bool,
    /// Selected slice index for removal (0-based into `slices`).
    pub selected_slice: Option<usize>,
    /// Optional GRID start channel chosen in GRID setup; `None` appends at
    /// the end of the module.
    pub grid_base_channel: Option<usize>,
    /// Whether Enter/Apply can slice with the current plan.
    pub valid: bool,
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
    /// Instrument slot currently under the pointer (auditioned on hover);
    /// `Some(0)` means the OFF key-off tile, `None` means no tile.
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
    pub(super) fn push(&mut self, c: char) -> bool {
        if self.len >= 7 {
            return false;
        }
        self.buffer[self.len] = c;
        self.len += 1;
        true
    }
    pub(super) fn pop(&mut self) -> bool {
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
    /// Instrument/sample selection that was active when this state was
    /// captured, so undo/redo returns to where the edit happened (for example
    /// undoing Slice selects the source recording, not the removed slice slot).
    pub selected_instrument: u8,
    pub selected_sample: usize,
}

impl ModuleSnapshot {
    pub fn new(module: Module) -> Self {
        Self::with_selection(module, 1, 0)
    }

    pub fn with_selection(module: Module, selected_instrument: u8, selected_sample: usize) -> Self {
        let bytes = module_memory_cost(&module);
        Self {
            module: Box::new(module),
            bytes,
            selected_instrument,
            selected_sample,
        }
    }

    /// Visit every non-empty sample buffer of the snapshot.
    pub(super) fn for_each_pcm(&self, mut f: impl FnMut(&Pcm)) {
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
    pub(super) fn memory_cost(&self) -> usize {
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

pub(crate) fn scope_has_content(cell: Cell, scope: CopyScope) -> bool {
    match scope {
        CopyScope::All => !cell.is_empty(),
        CopyScope::NoteIns => cell.note != 0 || cell.instrument != 0,
        CopyScope::NoteOnly => cell.note != 0,
    }
}

pub(crate) fn merge_scoped_cell(dst: &mut Cell, src: Cell, scope: CopyScope) {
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

pub(crate) fn clear_scoped_cell(cell: &mut Cell, scope: CopyScope) {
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
    SongList,
    OrdersMain,
    ArrangerRows,
    SidebarInstruments,
    DeckOrders,
    LanePicker,
    SoundLabPresets,
    RoutingChannels,
    RecordDevices,
    StarterLayer,
}

#[derive(Clone, Copy, Debug)]
pub struct ScrollDrag {
    pub target: ScrollTarget,
    /// Pointer offset from the thumb's top edge when the drag began.
    pub grab: i32,
}
