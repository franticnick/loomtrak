//! FastTracker II-style replayer and software mixer.
//!
//! The engine processes rows at tick resolution using FT2's 2.5/BPM timing,
//! XM effect semantics and instrument envelopes, and mixes all channels with
//! cubic interpolation into stereo float audio.

use std::collections::VecDeque;
use std::f32::consts::FRAC_PI_2;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use crate::acid::{self, AcidVoice};
use crate::model::*;
use crate::sid::{self, SidVoice};

/// Source of never-reused serials for [`TrackedModule`].
static MODULE_EDIT_SERIAL: AtomicU64 = AtomicU64::new(1);

/// The engine's song data behind an edit counter. Every mutable access
/// (`DerefMut`) stamps a fresh serial that no other module state ever shares,
/// so the UI's render shadow can tell with one integer compare whether the
/// module changed since its last sync. That keeps the shadow from re-cloning
/// the module (and holding `Mutex<Engine>`) on every frame that has input.
#[derive(Debug)]
pub struct TrackedModule {
    module: Module,
    edit_serial: AtomicU64,
}

impl From<Module> for TrackedModule {
    fn from(module: Module) -> Self {
        TrackedModule {
            module,
            edit_serial: AtomicU64::new(MODULE_EDIT_SERIAL.fetch_add(1, Ordering::Relaxed)),
        }
    }
}

impl Deref for TrackedModule {
    type Target = Module;

    #[inline]
    fn deref(&self) -> &Module {
        &self.module
    }
}

impl DerefMut for TrackedModule {
    #[inline]
    fn deref_mut(&mut self) -> &mut Module {
        self.edit_serial.store(
            MODULE_EDIT_SERIAL.fetch_add(1, Ordering::Relaxed),
            Ordering::Relaxed,
        );
        &mut self.module
    }
}

impl TrackedModule {
    /// Serial identifying the current contents: equal serials mean equal
    /// module state (reads never change it, writes always do).
    #[inline]
    pub fn edit_serial(&self) -> u64 {
        self.edit_serial.load(Ordering::Relaxed)
    }

    pub fn into_inner(self) -> Module {
        self.module
    }
}

pub const SCOPE_LEN: usize = 512;
/// Length of the per-channel and stereo visualizer ring buffers (power of two
/// so the spectrum analyzer can run a radix-2 FFT over the full window).
pub const VIS_LEN: usize = 2048;
const INTERNAL_CHANNELS: usize = MAX_CHANNELS;
/// Default master output gain (percent). 100 = unity gain.
pub const DEFAULT_MASTER_VOLUME: u8 = 100;
/// Highest master output gain (percent).
pub const MAX_MASTER_VOLUME: u8 = 200;
/// Default per-channel mixer fader gain (percent). 100 = unity gain.
pub const DEFAULT_CHANNEL_VOLUME: u8 = 100;
/// Highest per-channel mixer fader gain (percent).
pub const MAX_CHANNEL_VOLUME: u8 = 200;
/// Default per-channel mixer pan/balance (0..=255; 128 = center).
pub const DEFAULT_CHANNEL_PAN: u8 = 128;
/// Highest per-channel mixer pan/balance value.
pub const MAX_CHANNEL_PAN: u8 = 255;
/// Default per-channel stereo width (percent; 100 = unchanged, 0 = mono).
pub const DEFAULT_CHANNEL_WIDTH: u8 = 100;
/// Highest per-channel stereo width (percent).
pub const MAX_CHANNEL_WIDTH: u8 = 200;
/// Default output ceiling of the lookahead limiter, leaving a tiny margin for
/// integer device conversion without waveshaping below the ceiling.
pub const LIMITER_CEILING: f32 = 0.98;
/// Preset limiter ceilings (linear gain) matching the UI labels
/// `-0.2 dB`, `-1 dB`, `-3 dB`, `-6 dB`. The first value keeps the historic
/// default ceiling of 0.98.
pub const LIMITER_CEILING_PRESETS: [f32; 4] =
    [LIMITER_CEILING, 0.891_250_9, 0.707_945_8, 0.501_187_2];
/// Lookahead window of the output limiter in seconds. Two milliseconds is
/// short enough to feel instantaneous while giving gain reduction time to
/// ramp smoothly for every over-ceiling peak.
const LIMITER_LOOKAHEAD_SECS: f32 = 0.002;
/// Time constant for the limiter to recover after a transient (seconds).
const LIMITER_RELEASE_SECS: f32 = 0.08;
/// Lifetime of a pattern-cell click preview before it releases the transport
/// (seconds). Matches FX Assist's short auto-preview.
pub const ROW_PREVIEW_SECONDS: f64 = 1.3;
/// Length of the fade that follows a hard cut of all voices (stop, end of
/// song, stopped audition): a few times the limiter's lookahead.
pub const STOP_FADE_SECS: f32 = 0.006;

/// The fade that takes the last mixed sample to silence after a hard cut.
#[derive(Clone, Copy)]
struct StopTail {
    from: (f32, f32),
    left: u32,
    total: u32,
}

mod effects;
mod limiter;
mod mixer;
mod tables;
pub mod telemetry;
mod vis;

use crate::master_fx::MasterFxDsp;
use limiter::LookaheadLimiter;
use tables::*;
pub use telemetry::TelemetryConsumer;
use telemetry::{AudioSnapshot, TelemetryProducer};
pub use vis::VisTap;

/// Snapshot of the user mixer state, used to make background WAV exports
/// match the live mix (fader levels, master volume, pan/width, mute and solo).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MixSnapshot {
    pub master_volume: u8,
    pub channel_volume: [u8; MAX_CHANNELS],
    pub channel_pan: [u8; MAX_CHANNELS],
    pub channel_width: [u8; MAX_CHANNELS],
    pub mute: [bool; MAX_CHANNELS],
    pub solo: [bool; MAX_CHANNELS],
}

impl Default for MixSnapshot {
    fn default() -> Self {
        Self {
            master_volume: DEFAULT_MASTER_VOLUME,
            channel_volume: [DEFAULT_CHANNEL_VOLUME; MAX_CHANNELS],
            channel_pan: [DEFAULT_CHANNEL_PAN; MAX_CHANNELS],
            channel_width: [DEFAULT_CHANNEL_WIDTH; MAX_CHANNELS],
            mute: [false; MAX_CHANNELS],
            solo: [false; MAX_CHANNELS],
        }
    }
}

impl MixSnapshot {
    /// Mixer fields of a song's stored mixer state.
    pub fn from_mixer_state(state: &MixerState) -> Self {
        let state = state.sanitized();
        Self {
            master_volume: state.master_volume,
            channel_volume: state.channel_volume,
            channel_pan: state.channel_pan,
            channel_width: state.channel_width,
            mute: state.mute,
            solo: state.solo,
        }
    }
}

/// Combine a mixer snapshot with limiter settings into a song [`MixerState`].
pub fn mixer_state_from_snapshot(
    mix: &MixSnapshot,
    limiter_enabled: bool,
    limiter_ceiling: f32,
) -> MixerState {
    MixerState {
        master_volume: mix.master_volume.min(MAX_MASTER_VOLUME),
        channel_volume: mix.channel_volume.map(|v| v.min(MAX_CHANNEL_VOLUME)),
        channel_pan: mix.channel_pan,
        channel_width: mix.channel_width.map(|v| v.min(MAX_CHANNEL_WIDTH)),
        mute: mix.mute,
        solo: mix.solo,
        limiter_enabled,
        limiter_ceiling,
    }
    .sanitized()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayMode {
    Song,
    Pattern,
    /// Live clip launcher: loops the current order and switches to a queued
    /// order at the next pattern boundary.
    Jam,
}

#[derive(Clone, Copy)]
struct Channel {
    active: bool,
    instrument: u8,
    sample_idx: usize,
    note: u8,  // raw XM note 1..=96 (C-0..B-7)
    pos: f64,  // sample position in frames
    step: f64, // frames per output frame
    real_period: i32,
    out_period: i32,
    final_period: i32,
    porta_target_period: i32,
    porta_direction: i8, // 0 none, 1 slide down / reached, 2 slide up
    porta_speed: i32,
    semitone_porta: bool,
    finetune: i8,
    relative_note: i8,
    old_vol: i32,
    old_pan: i32,
    real_vol: i32,
    out_vol: i32,
    out_pan: i32,
    final_pan: i32,
    final_vol: f32,
    key_off: bool,
    vol_env_tick: i32,
    vol_env_pos: usize,
    pan_env_tick: i32,
    pan_env_pos: usize,
    fadeout_vol: i32,
    fadeout_speed: i32,
    vib_pos: u8,
    vib_speed: u8,
    vib_depth: u8,
    trem_pos: u8,
    trem_speed: u8,
    trem_depth: u8,
    /// Low nibble = vibrato control/waveform, high nibble = tremolo control.
    vib_ctrl: u8,
    auto_vib_pos: u8,
    auto_vib_amp: u16,
    auto_vib_sweep: u16,
    effect: u8,
    param: u8,
    vol_col: u8,
    pitch_slide_up_speed: u8,
    pitch_slide_down_speed: u8,
    fine_up_speed: u8,
    fine_down_speed: u8,
    fine_vol_up_speed: u8,
    fine_vol_down_speed: u8,
    extra_fine_up_speed: u8,
    extra_fine_down_speed: u8,
    vol_slide_speed: u8,
    global_vol_slide_speed: u8,
    panning_slide_speed: u8,
    retrig_speed: u8,
    retrig_vol: u8,
    retrig_counter: u8,
    tremor_pos: u8,
    tremor_param: u8,
    /// First row of an E6x pattern loop (patterns hold up to 1024 rows).
    pattern_loop_start: u16,
    pattern_loop_count: u8,
    sample_offset_mem: u8,
    row_note: u8,
    row_instrument: u8,
    row_vol_col: u8,
    /// Increments on every note-on so the live SID voice retriggers.
    sid_retrig: u32,
    /// Increments on every note-on for sidechain ducking trigger detection.
    note_serial: u32,
    /// Pattern SID automation overrides (Yxx pulse width %, Zxx cutoff).
    sid_pwm: Option<u8>,
    sid_cutoff: Option<u16>,
    /// Exact per-row SID automation imported from PSID frames.
    sid_freq: Option<u16>,
    sid_pulse: Option<u16>,
    sid_mod_freq: Option<u16>,
    /// Exact captured ADSR register bytes (None = use the patch).
    sid_ad: Option<u8>,
    sid_sr: Option<u8>,
    /// Exact captured CONTROL bits (gate excluded; None = use the patch).
    sid_ctrl: Option<u8>,
    /// Increments on every note-on for a live Loom3 acid voice.
    acid_retrig: u32,
    acid_accent: bool,
    acid_slide: bool,
    /// Pattern Loom3 automation overrides (Yxx resonance %, Zxx cutoff %).
    acid_res: Option<u8>,
    acid_cutoff: Option<u8>,
}

impl Channel {
    fn silent() -> Self {
        Channel {
            active: false,
            instrument: 0,
            sample_idx: 0,
            note: 0,
            pos: 0.0,
            step: 0.0,
            real_period: 0,
            out_period: 0,
            final_period: 0,
            porta_target_period: 0,
            porta_direction: 0,
            porta_speed: 0,
            semitone_porta: false,
            finetune: 0,
            relative_note: 0,
            old_vol: 0,
            old_pan: 128,
            real_vol: 0,
            out_vol: 0,
            out_pan: 128,
            final_pan: 128,
            final_vol: 0.0,
            key_off: false,
            vol_env_tick: -1,
            vol_env_pos: 0,
            pan_env_tick: -1,
            pan_env_pos: 0,
            fadeout_vol: 32768,
            fadeout_speed: 0,
            vib_pos: 0,
            vib_speed: 0,
            vib_depth: 0,
            trem_pos: 0,
            trem_speed: 0,
            trem_depth: 0,
            vib_ctrl: 0,
            auto_vib_pos: 0,
            auto_vib_amp: 0,
            auto_vib_sweep: 0,
            effect: 0,
            param: 0,
            vol_col: 0,
            pitch_slide_up_speed: 0,
            pitch_slide_down_speed: 0,
            fine_up_speed: 0,
            fine_down_speed: 0,
            fine_vol_up_speed: 0,
            fine_vol_down_speed: 0,
            extra_fine_up_speed: 0,
            extra_fine_down_speed: 0,
            vol_slide_speed: 0,
            global_vol_slide_speed: 0,
            panning_slide_speed: 0,
            retrig_speed: 0,
            retrig_vol: 0,
            retrig_counter: 0,
            tremor_pos: 0,
            tremor_param: 0,
            pattern_loop_start: 0,
            pattern_loop_count: 0,
            sample_offset_mem: 0,
            row_note: 0,
            row_instrument: 0,
            row_vol_col: 0,
            sid_retrig: 0,
            note_serial: 0,
            sid_pwm: None,
            sid_cutoff: None,
            sid_freq: None,
            sid_pulse: None,
            sid_mod_freq: None,
            sid_ad: None,
            sid_sr: None,
            sid_ctrl: None,
            acid_retrig: 0,
            acid_accent: false,
            acid_slide: false,
            acid_res: None,
            acid_cutoff: None,
        }
    }
}

#[derive(Clone, Copy)]
struct PreviewState {
    instrument: u8,
    sample_idx: usize,
    pos: f64,
    step: f64,
    base_period: i32,
    tick_frames: f64,
    env_acc: f64,
    env_vol: f32,
    env_pan: f32,
    vol_env_tick: i32,
    vol_env_pos: usize,
    pan_env_tick: i32,
    pan_env_pos: usize,
    auto_vib_pos: u8,
    auto_vib_amp: u16,
    auto_vib_sweep: u16,
    volume: f32,
    pan: f32,
    /// When set, this is a one-shot region preview restricted to
    /// `[pos_start, end_frame)` and sample loops are ignored (Slice dialog).
    end_frame: Option<f64>,
}

#[derive(Clone)]
struct RawPreview {
    sample: Sample,
    pos: f64,
    step: f64,
    volume: f32,
    pan: f32,
}

/// Return the live SID patch attached to a sample layer (Sample.generator
/// with model SID), if this layer is a ChipTune/SID source.
fn sample_sid_patch(sample: &Sample) -> Option<SidPatch> {
    sample
        .generator
        .as_deref()
        .filter(|p| p.model == crate::synth::SoundModel::Sid)
        .map(|p| p.sid)
}

/// Return the live Loom3 patch attached to a sample layer, if present.
fn sample_acid_patch(sample: &Sample) -> Option<AcidPatch> {
    acid::sample_acid_patch(sample)
}

struct ChannelAcid {
    voice: AcidVoice,
    retrig: u32,
    last_period: i32,
    last_linear: bool,
}

struct AcidPreview {
    voice: AcidVoice,
    volume: f32,
    pan: f32,
    frames_left: Option<f64>,
}

struct ChannelSid {
    voice: SidVoice,
    retrig: u32,
    /// Last tracker period / linear flag / explicit frequency register pushed
    /// to `voice`, avoiding per-sample `2f64.powf()` when pitch is unchanged.
    last_period: i32,
    last_linear: bool,
    last_sid_freq: Option<u16>,
}

struct SidPreview {
    voice: SidVoice,
    volume: f32,
    pan: f32,
    frames_left: Option<f64>,
}

/// Non-destructive draft cell used by FX Assist preview: the target pattern
/// row/channel plays this cell instead of the stored one, looping one row with
/// only that channel audible.
#[derive(Clone, Copy, Debug)]
struct FxPreview {
    pattern: usize,
    row: usize,
    ch: usize,
    cell: Cell,
}

/// Pattern-editor click audition: plays one clicked row's channel cell with
/// its volume column, effect/param and instrument envelopes/auto-vibrato.
/// The row is held (its timing/ticks continue, but the note is not
/// retriggered and the pattern does not advance) until the short preview
/// timer expires. Only the clicked channel is audible.
#[derive(Clone, Copy, Debug)]
struct RowPreview {
    ch: usize,
    frames_left: f64,
}

/// Transport state saved when a paused song/pattern/GRID preview is
/// temporarily replaced by a pattern-cell click audition. The moved-out
/// channel and live voice state is restored when the audition ends or is
/// dismissed, so pausing to inspect/copy/paste pattern blocks never loses the
/// paused playback position.
struct PausedTransport {
    mode: PlayMode,
    queued_jam_order: Option<usize>,
    preview_grid_only: bool,
    preview_grid_channels: Option<(usize, usize)>,
    preview_channels: Option<(usize, usize)>,
    loop_rows: Option<(usize, usize)>,
    finished: bool,
    song_pos: usize,
    pattern_index: usize,
    row: usize,
    tick: u32,
    speed: u32,
    bpm: u32,
    global_volume: u8,
    channels: [Channel; INTERNAL_CHANNELS],
    pos_jump_flag: bool,
    jump_order: Option<usize>,
    break_row: Option<usize>,
    pattern_loop_jump: Option<usize>,
    pattern_delay_pending: u32,
    pattern_delay_repeat: u32,
    frames_left: f64,
    elapsed_seconds: f64,
    total_ticks: u64,
    sid_voices: Vec<Option<ChannelSid>>,
    acid_voices: Vec<Option<ChannelAcid>>,
    fx_preview: Option<FxPreview>,
    bus_send_l: [f32; MAX_SEND_BUSES],
    bus_send_r: [f32; MAX_SEND_BUSES],
    duck_env: [f32; MAX_CHANNELS],
    duck_seen: [u32; MAX_CHANNELS],
    duck_seen_src: [u8; MAX_CHANNELS],
    chan_filter: [ChannelFilterState; MAX_CHANNELS],
    auto_base_row: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JamQuantize {
    Pattern,
    Bar16,
    Bar32,
    Immediate,
}

impl JamQuantize {
    pub fn next(self) -> Self {
        match self {
            JamQuantize::Pattern => JamQuantize::Bar16,
            JamQuantize::Bar16 => JamQuantize::Bar32,
            JamQuantize::Bar32 => JamQuantize::Immediate,
            JamQuantize::Immediate => JamQuantize::Pattern,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            JamQuantize::Pattern => "PAT",
            JamQuantize::Bar16 => "16r",
            JamQuantize::Bar32 => "32r",
            JamQuantize::Immediate => "NOW",
        }
    }

    /// Number of rows until the next launch boundary from `row` inside a
    /// pattern of length `rows`.
    pub fn rows_until_switch(self, row: usize, rows: usize) -> usize {
        let rows = rows.max(1);
        let row = row.min(rows.saturating_sub(1));
        match self {
            JamQuantize::Immediate => 1,
            JamQuantize::Bar16 => {
                let next = ((row / 16) + 1) * 16;
                next.min(rows).saturating_sub(row)
            }
            JamQuantize::Bar32 => {
                let next = ((row / 32) + 1) * 32;
                next.min(rows).saturating_sub(row)
            }
            JamQuantize::Pattern => rows.saturating_sub(row),
        }
    }
}

/// Stereo TPT state-variable low-pass state for one channel's automation /
/// base filter.
#[derive(Clone, Copy, Default)]
pub(super) struct ChannelFilterState {
    pub ic1_l: f32,
    pub ic2_l: f32,
    pub ic1_r: f32,
    pub ic2_r: f32,
}

pub struct Engine {
    pub module: TrackedModule,
    pub mix_rate: u32,
    pub playing: bool,
    /// Transport is active but frozen in place (see `toggle_pause`).
    pub paused: bool,
    pub mode: PlayMode,
    /// Order queued in Jam mode to start at the next launch boundary.
    pub queued_jam_order: Option<usize>,
    /// Launch quantization grid for queued Jam clips.
    pub jam_quantize: JamQuantize,
    /// When true in Jam mode, finished clips advance to the next order
    /// automatically instead of looping in place.
    pub jam_auto_chain: bool,
    /// Monotonic counter incremented whenever Jam switches to a new clip.
    pub jam_launch_seq: u32,
    /// When true, song playback stops when it would leave the last order.
    pub stop_at_end: bool,
    /// GRID preview: only channels covered by the active GRID instrument are audible.
    pub preview_grid_only: bool,
    /// Channel range `(start, end)` filtered by GRID page preview.
    pub preview_grid_channels: Option<(usize, usize)>,
    /// Selection preview: only channels in this half-open range are audible.
    pub preview_channels: Option<(usize, usize)>,
    /// Optional inclusive-start / exclusive-end row loop range for previews.
    pub loop_rows: Option<(usize, usize)>,
    pub finished: bool,
    pub song_pos: usize,
    pub pattern_index: usize,
    pub row: usize,
    /// Current tick index within the row (0 = first tick of the row).
    pub tick: u32,
    pub speed: u32,
    pub bpm: u32,
    pub global_volume: u8,
    /// Row-pair swing percentage (20..80; 50 = straight). Even rows are
    /// stretched to 2*s and odd rows shortened to 2*(1-s) of the base tick.
    pub swing: u8,
    /// User master output gain in percent (0..=200; 100 = unity).
    pub master_volume: u8,
    /// User per-channel mixer fader gains in percent (0..=200; 100 = unity).
    pub channel_volume: [u8; MAX_CHANNELS],
    /// User per-channel mixer pan/balance (0..=255; 128 = center).
    pub channel_pan: [u8; MAX_CHANNELS],
    /// User per-channel stereo width in percent (0 = mono, 100 = normal,
    /// 200 = extra wide). Stereo samples only; mono samples ignore width.
    pub channel_width: [u8; MAX_CHANNELS],
    channels: [Channel; INTERNAL_CHANNELS],
    pub mute: [bool; MAX_CHANNELS],
    pub solo: [bool; MAX_CHANNELS],
    pos_jump_flag: bool,
    jump_order: Option<usize>,
    break_row: Option<usize>,
    pattern_loop_jump: Option<usize>,
    pattern_delay_pending: u32,
    pattern_delay_repeat: u32,
    frames_left: f64,
    pub elapsed_seconds: f64,
    pub total_ticks: u64,
    preview: Option<PreviewState>,
    /// Direct preview of an in-memory sample (Sound Lab before committing).
    raw_preview: Option<RawPreview>,
    /// Live SID voice instances for channels playing a ChipTune/SID patch.
    sid_voices: Vec<Option<ChannelSid>>,
    /// Live Sound Lab / keyboard audition of a SID patch.
    sid_preview: Option<SidPreview>,
    /// Live Loom3 voice instances for channels playing a Loom3 layer.
    acid_voices: Vec<Option<ChannelAcid>>,
    /// Live Sound Lab / keyboard audition of a Loom3 patch.
    acid_preview: Option<AcidPreview>,
    /// FX Assist draft-cell override (non-destructive preview loop).
    fx_preview: Option<FxPreview>,
    /// Click-audition of one pattern cell; holds the row and auto-stops.
    row_preview: Option<RowPreview>,
    /// Paused song/pattern transport held aside while a click audition plays.
    paused_transport: Option<Box<PausedTransport>>,
    // Metering / UI data
    pub vu_l: [f32; MAX_CHANNELS],
    pub vu_r: [f32; MAX_CHANNELS],
    peak_l: [f32; MAX_CHANNELS],
    peak_r: [f32; MAX_CHANNELS],
    pub scope: [f32; SCOPE_LEN],
    pub scope_pos: usize,
    /// Visualizer taps: per-channel post-volume mono signal plus the final
    /// stereo output, written once per mixed frame while playing.
    pub vis: VisTap,
    limiter: LookaheadLimiter,
    master_fx: MasterFxDsp,
    /// Shared send buses: Delay (A) and Reverb (B) wet processors.
    delay_bus: MasterFxDsp,
    reverb_bus: MasterFxDsp,
    /// Per-frame send sums accumulated by `mix_frame` and consumed by
    /// `process_output` (post channel fader/filter/duck, pre-master gain).
    bus_send_l: [f32; MAX_SEND_BUSES],
    bus_send_r: [f32; MAX_SEND_BUSES],
    /// Sidechain ducking envelopes (1.0 = full level) and last seen source
    /// trigger serials per target channel.
    duck_env: [f32; MAX_CHANNELS],
    duck_seen: [u32; MAX_CHANNELS],
    duck_seen_src: [u8; MAX_CHANNELS],
    /// Per-channel low-pass filter states.
    chan_filter: [ChannelFilterState; MAX_CHANNELS],
    /// Absolute song row where the current order/pattern starts (automation).
    auto_base_row: u64,
    /// Last sample pair fed to the output stage, and the fade running after
    /// voices were cut, so playback does not end with a click.
    last_bus: (f32, f32),
    stop_tail: Option<StopTail>,
    /// Set from telemetry snapshots on the UI's shadow engine so activity
    /// the snapshot carries (a raw preview) drives idle-frame skipping.
    activity_hint: bool,
    // Audio diagnostics / protection metrics
    /// Smoothed engine render load (render time / audio buffer duration).
    pub dsp_load: f32,
    /// Slow-release hold envelope of the stereo peak measured before the
    /// limiter/hard clamp (linear).
    meter_peak: f32,
    /// Throttled dBFS snapshot of `meter_peak` for calm UI readouts.
    peak_display_db: f32,
    /// Cumulative stereo frames that exceeded the limiter ceiling while the
    /// limiter was enabled.
    pub limiter_hits: u64,
    /// Cumulative stereo frames above 0 dBFS that were hard-clamped because
    /// the limiter was bypassed.
    pub hard_clip_frames: u64,
    /// Throttled counter snapshots for UI readouts (avoid spinning digits).
    limiter_hits_display: u64,
    hard_clip_frames_display: u64,
    /// Frames accumulated toward the next 8 Hz display refresh.
    audio_display_frames: u64,
    /// Wait-free triple-buffer publisher feeding the UI render shadow engine
    /// (`None` on shadow/offline engines).
    telemetry: Option<TelemetryProducer>,
}

impl Engine {
    pub fn new(module: Module, mix_rate: u32) -> Self {
        let mut eng = Self::new_inner(module, mix_rate);
        eng.telemetry = Some(TelemetryProducer::new(&eng));
        eng
    }

    /// Build a UI-owned shadow engine sharing no lock with the audio thread.
    /// Live transport, meter, scope, limiter, and visualizer fields are updated
    /// wait-free via [`TelemetryConsumer::apply_to`].
    pub fn make_render_shadow(&self) -> Self {
        let mut shadow = Self::new_inner(self.module.clone(), self.mix_rate);
        let snap = AudioSnapshot::from_engine(self);
        shadow.apply_snapshot(&snap);
        shadow.vis.copy_from(&self.vis);
        shadow
    }

    /// Take the single consumer handle for this engine's wait-free telemetry
    /// triple buffer. Returns `None` if already taken or on a shadow engine.
    pub fn take_telemetry_consumer(&self) -> Option<TelemetryConsumer> {
        self.telemetry.as_ref().and_then(|t| t.take_consumer())
    }

    /// Whether the visualizer ring buffers are being watched. Engines
    /// without telemetry (tests and offline renders) always record them.
    #[inline]
    pub(super) fn vis_active(&self) -> bool {
        match &self.telemetry {
            Some(producer) => producer.vis_wanted(),
            None => true,
        }
    }

    /// Whether anything can change on screen without user input: an active
    /// transport, a sounding preview/audition, or the fade after a cut. Used
    /// by the UI to skip rendering idle frames.
    pub fn is_animating(&self) -> bool {
        self.activity_hint
            || (self.playing && !self.paused)
            || self.preview.is_some()
            || self.raw_preview.is_some()
            || self.sid_preview.is_some()
            || self.acid_preview.is_some()
            || self.fx_preview.is_some()
            || self.row_preview.is_some()
            || self.stop_tail.is_some()
    }

    /// Publish current live state into the wait-free telemetry buffer.
    #[inline]
    pub fn publish_telemetry(&mut self) {
        if let Some(mut tx) = self.telemetry.take() {
            tx.publish(self);
            self.telemetry = Some(tx);
        }
    }

    pub(in crate::engine) fn apply_snapshot(&mut self, s: &AudioSnapshot) {
        self.mix_rate = s.mix_rate;
        self.playing = s.playing;
        self.paused = s.paused;
        self.mode = s.mode;
        self.queued_jam_order = s.queued_jam_order;
        self.jam_launch_seq = s.jam_launch_seq;
        self.preview_grid_only = s.preview_grid_only;
        self.preview_grid_channels = s.preview_grid_channels;
        self.preview_channels = s.preview_channels;
        self.loop_rows = s.loop_rows;
        self.finished = s.finished;
        self.song_pos = s.song_pos;
        self.pattern_index = s.pattern_index;
        self.row = s.row;
        self.tick = s.tick;
        self.speed = s.speed;
        self.bpm = s.bpm;
        self.global_volume = s.global_volume;
        self.swing = s.swing;
        self.master_volume = s.master_volume;
        self.channel_volume = s.channel_volume;
        self.channel_pan = s.channel_pan;
        self.channel_width = s.channel_width;
        self.mute = s.mute;
        self.solo = s.solo;
        self.frames_left = s.frames_left;
        self.elapsed_seconds = s.elapsed_seconds;
        self.total_ticks = s.total_ticks;
        self.activity_hint = s.playing
            || s.preview.is_some()
            || s.fx_preview_active
            || s.row_preview_active
            || s.sid_preview_active
            || s.acid_preview_active
            || s.raw_preview_active;
        self.preview = s.preview;
        self.fx_preview = if s.fx_preview_active {
            Some(FxPreview {
                pattern: 0,
                row: 0,
                ch: 0,
                cell: Cell::default(),
            })
        } else {
            None
        };
        self.row_preview = if s.row_preview_active {
            Some(RowPreview {
                ch: 0,
                frames_left: 0.0,
            })
        } else {
            None
        };
        self.paused_transport = None;
        if s.sid_preview_active {
            if self.sid_preview.is_none() {
                self.sid_preview = Some(SidPreview {
                    voice: SidVoice::new(SidPatch::default(), 49, s.mix_rate),
                    volume: 0.0,
                    pan: 128.0,
                    frames_left: None,
                });
            }
        } else {
            self.sid_preview = None;
        }
        if s.acid_preview_active {
            if self.acid_preview.is_none() {
                self.acid_preview = Some(AcidPreview {
                    voice: AcidVoice::new(AcidPatch::default(), 37, s.mix_rate, true),
                    volume: 0.0,
                    pan: 128.0,
                    frames_left: None,
                });
            }
        } else {
            self.acid_preview = None;
        }
        for i in 0..MAX_CHANNELS {
            self.channels[i].active = s.ch_active[i];
            self.channels[i].note = s.ch_note[i];
            self.channels[i].instrument = s.ch_instrument[i];
        }
        self.vu_l = s.vu_l;
        self.vu_r = s.vu_r;
        self.scope = s.scope;
        self.scope_pos = s.scope_pos;
        self.dsp_load = s.dsp_load;
        self.meter_peak = s.meter_peak;
        self.peak_display_db = s.peak_display_db;
        self.limiter.enabled = s.limiter_enabled;
        self.limiter.ceiling = s.limiter_ceiling;
        self.limiter.gain = s.limiter_gain;
        self.limiter_hits = s.limiter_hits;
        self.hard_clip_frames = s.hard_clip_frames;
        self.limiter_hits_display = s.limiter_hits_display;
        self.hard_clip_frames_display = s.hard_clip_frames_display;
    }

    fn new_inner(mut module: Module, mix_rate: u32) -> Self {
        module.mixer = module.mixer.sanitized();
        let speed = module.speed.max(1) as u32;
        let bpm = module.bpm.clamp(MIN_BPM, MAX_BPM) as u32;
        let mix_rate = mix_rate.max(8000);
        let mix = module.mixer;
        let mut limiter = LookaheadLimiter::new(mix_rate);
        limiter.enabled = mix.limiter_enabled;
        limiter.ceiling = mix.limiter_ceiling;
        Engine {
            module: module.into(),
            mix_rate,
            playing: false,
            paused: false,
            mode: PlayMode::Song,
            queued_jam_order: None,
            jam_quantize: JamQuantize::Pattern,
            jam_auto_chain: false,
            jam_launch_seq: 0,
            stop_at_end: false,
            preview_grid_only: false,
            preview_grid_channels: None,
            preview_channels: None,
            loop_rows: None,
            finished: false,
            song_pos: 0,
            pattern_index: 0,
            row: 0,
            tick: 0,
            speed,
            bpm,
            global_volume: 64,
            swing: 50,
            master_volume: mix.master_volume,
            channel_volume: mix.channel_volume,
            channel_pan: mix.channel_pan,
            channel_width: mix.channel_width,
            channels: [Channel::silent(); INTERNAL_CHANNELS],
            mute: mix.mute,
            solo: mix.solo,
            pos_jump_flag: false,
            jump_order: None,
            break_row: None,
            pattern_loop_jump: None,
            pattern_delay_pending: 0,
            pattern_delay_repeat: 0,
            frames_left: 0.0,
            elapsed_seconds: 0.0,
            total_ticks: 0,
            preview: None,
            raw_preview: None,
            sid_voices: std::iter::repeat_with(|| None)
                .take(INTERNAL_CHANNELS)
                .collect(),
            sid_preview: None,
            acid_voices: std::iter::repeat_with(|| None)
                .take(INTERNAL_CHANNELS)
                .collect(),
            acid_preview: None,
            fx_preview: None,
            row_preview: None,
            paused_transport: None,
            vu_l: [0.0; MAX_CHANNELS],
            vu_r: [0.0; MAX_CHANNELS],
            peak_l: [0.0; MAX_CHANNELS],
            peak_r: [0.0; MAX_CHANNELS],
            scope: [0.0; SCOPE_LEN],
            scope_pos: 0,
            vis: VisTap::new(),
            limiter,
            master_fx: MasterFxDsp::new(mix_rate),
            delay_bus: MasterFxDsp::new(mix_rate),
            reverb_bus: MasterFxDsp::new(mix_rate),
            bus_send_l: [0.0; MAX_SEND_BUSES],
            bus_send_r: [0.0; MAX_SEND_BUSES],
            duck_env: [1.0; MAX_CHANNELS],
            duck_seen: [0; MAX_CHANNELS],
            duck_seen_src: [DUCK_OFF; MAX_CHANNELS],
            chan_filter: [ChannelFilterState::default(); MAX_CHANNELS],
            auto_base_row: 0,
            last_bus: (0.0, 0.0),
            stop_tail: None,
            activity_hint: false,
            dsp_load: 0.0,
            meter_peak: 0.0,
            peak_display_db: -120.0,
            limiter_hits: 0,
            hard_clip_frames: 0,
            limiter_hits_display: 0,
            hard_clip_frames_display: 0,
            audio_display_frames: 0,
            telemetry: None,
        }
    }

    pub fn set_mix_rate(&mut self, rate: u32) {
        self.mix_rate = rate.max(8000);
        self.limiter.configure(self.mix_rate);
        self.master_fx.configure(self.mix_rate);
        self.delay_bus.configure(self.mix_rate);
        self.reverb_bus.configure(self.mix_rate);
        for v in self.sid_voices.iter_mut() {
            *v = None;
        }
        self.sid_preview = None;
        for v in self.acid_voices.iter_mut() {
            *v = None;
        }
        self.acid_preview = None;
        for i in 0..self.module.channels {
            self.update_channel(i);
        }
    }

    /// Record how long the last engine render took relative to its audio
    /// buffer duration. Called by the audio callback and silent-clock loop.
    pub fn note_render_time(&mut self, elapsed: Duration, frames: usize) {
        if frames == 0 || self.mix_rate == 0 {
            return;
        }
        let budget = frames as f64 / self.mix_rate as f64;
        let ratio = (elapsed.as_secs_f64() / budget.max(1e-9)) as f32;
        if !ratio.is_finite() {
            return;
        }
        let sample = ratio.clamp(0.0, 9.99);
        // Exponential smoothing keeps the gauge readable across uneven
        // callback sizes without hiding sustained load.
        self.dsp_load = self.dsp_load * 0.9 + sample * 0.1;
        self.publish_telemetry();
    }

    /// Whether the lookahead limiter is currently active.
    pub fn limiter_enabled(&self) -> bool {
        self.limiter.enabled
    }

    /// Configured limiter ceiling (linear gain, 0..=1).
    pub fn limiter_ceiling(&self) -> f32 {
        self.limiter.ceiling
    }

    /// Configured limiter ceiling in dBFS (always <= 0).
    pub fn limiter_ceiling_db(&self) -> f32 {
        20.0 * self.limiter.ceiling.max(1e-6).log10()
    }

    /// Nearest matching ceiling preset index for UI highlighting.
    pub fn limiter_ceiling_preset(&self) -> usize {
        LIMITER_CEILING_PRESETS
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                (self.limiter.ceiling - **a)
                    .abs()
                    .total_cmp(&(self.limiter.ceiling - **b).abs())
            })
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    /// Live limiter gain reduction in positive dB (0.0 = no reduction).
    pub fn limiter_reduction_db(&self) -> f32 {
        if !self.limiter.enabled {
            return 0.0;
        }
        (-20.0 * self.limiter.gain.clamp(1e-6, 1.0).log10()).max(0.0)
    }

    /// Slow-release stereo peak measured before the limiter (linear).
    pub fn meter_peak(&self) -> f32 {
        self.meter_peak
    }

    /// Throttled/slow-release pre-limiter peak in dBFS for UI display
    /// (-120.0 means silence / "-inf"). Refreshed at 8 Hz.
    pub fn meter_peak_db(&self) -> f32 {
        self.peak_display_db
    }

    /// Throttled limiter-hit counter for calm UI readouts.
    pub fn limiter_hits_display(&self) -> u64 {
        self.limiter_hits_display
    }

    /// Throttled hard-clip counter for calm UI readouts.
    pub fn hard_clip_frames_display(&self) -> u64 {
        self.hard_clip_frames_display
    }

    /// Enable or bypass the lookahead limiter. Bypassed output is hard-clamped
    /// at 0 dBFS and any over-range frames are counted in `hard_clip_frames`.
    pub fn set_limiter_enabled(&mut self, enabled: bool) {
        if self.limiter.enabled != enabled {
            self.limiter.enabled = enabled;
            self.limiter.reset();
        }
        self.sync_mixer_to_module();
    }

    /// Set the limiter ceiling (linear gain, clamped to 0.05..=1.0).
    pub fn set_limiter_ceiling(&mut self, ceiling: f32) {
        let ceiling = ceiling.clamp(0.05, 1.0);
        if (self.limiter.ceiling - ceiling).abs() > 1e-6 {
            self.limiter.ceiling = ceiling;
            self.limiter.reset();
        }
        self.sync_mixer_to_module();
    }

    /// Clear cumulative limiter-hit and hard-clip counters.
    pub fn reset_audio_counters(&mut self) {
        self.limiter_hits = 0;
        self.hard_clip_frames = 0;
        self.limiter_hits_display = 0;
        self.hard_clip_frames_display = 0;
    }

    /// Process one stereo frame through the limiter/clamp while updating
    /// peak and counter diagnostics.
    #[inline]
    fn process_output(&mut self, l: f32, r: f32, block_peak: &mut f32) -> (f32, f32) {
        let bpm = self.module.bpm.max(32);
        let buses = self.module.send_buses;
        let send_l = self.bus_send_l;
        let send_r = self.bus_send_r;
        self.bus_send_l = [0.0; MAX_SEND_BUSES];
        self.bus_send_r = [0.0; MAX_SEND_BUSES];
        let mut l = l;
        let mut r = r;
        let any_send = send_l.iter().any(|&v| v != 0.0) || send_r.iter().any(|&v| v != 0.0);
        if any_send || self.bus_has_tail() {
            let master = self.master_gain();
            if buses.delay.enabled {
                let cfg = crate::master_fx::delay_bus_config(&buses.delay);
                if send_l[0] != 0.0 || send_r[0] != 0.0 || self.delay_bus.has_tail() {
                    let (wl, wr) = self.delay_bus.process_wet(send_l[0], send_r[0], &cfg, bpm);
                    let gain = master * buses.delay.return_level.min(100) as f32 / 100.0;
                    l += wl * gain;
                    r += wr * gain;
                }
            } else if self.delay_bus.has_tail() {
                self.delay_bus.reset();
            }
            if buses.reverb.enabled {
                let cfg = crate::master_fx::reverb_bus_config(&buses.reverb);
                if send_l[1] != 0.0 || send_r[1] != 0.0 || self.reverb_bus.has_tail() {
                    let (wl, wr) = self.reverb_bus.process_wet(send_l[1], send_r[1], &cfg, bpm);
                    let gain = master * buses.reverb.return_level.min(100) as f32 / 100.0;
                    l += wl * gain;
                    r += wr * gain;
                }
            } else if self.reverb_bus.has_tail() {
                self.reverb_bus.reset();
            }
        }
        let (l, r) = self.master_fx.process(l, r, &self.module.master_fx, bpm);
        let peak = l.abs().max(r.abs());
        if peak > *block_peak {
            *block_peak = peak;
        }
        if self.limiter.enabled {
            if peak > self.limiter.ceiling {
                self.limiter_hits = self.limiter_hits.saturating_add(1);
            }
        } else if peak > 1.0 {
            self.hard_clip_frames = self.hard_clip_frames.saturating_add(1);
        }
        self.limiter.process(l, r)
    }

    /// Advance throttled display snapshots. The peak readout and counters are
    /// refreshed at 8 Hz so digits stay calm instead of flickering at the
    /// audio callback rate while still feeling responsive.
    fn advance_audio_display(&mut self, frames: usize) {
        if frames == 0 || self.mix_rate == 0 {
            return;
        }
        self.audio_display_frames = self.audio_display_frames.saturating_add(frames as u64);
        let interval = (self.mix_rate as u64 / 8).max(1);
        if self.audio_display_frames >= interval {
            self.audio_display_frames %= interval;
            self.peak_display_db = if self.meter_peak > 1e-5 {
                20.0 * self.meter_peak.log10()
            } else {
                -120.0
            };
            self.limiter_hits_display = self.limiter_hits;
            self.hard_clip_frames_display = self.hard_clip_frames;
        }
    }

    fn finish_audio_block(&mut self, block_peak: f32, frames: usize) {
        // Peak-hold with a moderate slow release while music is sounding;
        // fall quickly once the output is truly silent.
        let decay = if block_peak <= 1e-6 { 0.88 } else { 0.99 };
        self.meter_peak = block_peak.max(self.meter_peak * decay);
        self.advance_audio_display(frames);
    }

    /// Replace the module and stop playback. User mixer state (mute/solo,
    /// master and channel volumes) is preserved.
    pub fn set_module(&mut self, mut module: Module) {
        self.stop();
        module.mixer = module.mixer.sanitized();
        self.module = module.into();
        self.speed = self.module.speed.max(1) as u32;
        self.bpm = self.module.bpm.clamp(MIN_BPM, MAX_BPM) as u32;
        self.global_volume = 64;
        self.swing = 50;
        // Songs carry their own mixer and limiter settings (`.loomtrak` MIXS).
        let mix = self.module.mixer;
        self.master_volume = mix.master_volume;
        self.channel_volume = mix.channel_volume;
        self.channel_pan = mix.channel_pan;
        self.channel_width = mix.channel_width;
        self.mute = mix.mute;
        self.solo = mix.solo;
        let limiter_changed = self.limiter.enabled != mix.limiter_enabled
            || (self.limiter.ceiling - mix.limiter_ceiling).abs() > 1e-6;
        self.limiter.enabled = mix.limiter_enabled;
        self.limiter.ceiling = mix.limiter_ceiling;
        if limiter_changed {
            self.limiter.reset();
        }
        self.song_pos = 0;
        self.pattern_index = self.module.pattern_for_order(0);
        self.row = 0;
        self.elapsed_seconds = 0.0;
        self.total_ticks = 0;
        self.clear_channels();
        self.reset_routing_state();
        self.auto_base_row = 0;
        self.vu_l = [0.0; MAX_CHANNELS];
        self.vu_r = [0.0; MAX_CHANNELS];
        self.scope = [0.0; SCOPE_LEN];
        self.vis.clear();
    }

    pub fn clear_channels(&mut self) {
        for ch in self.channels.iter_mut() {
            *ch = Channel::silent();
        }
    }

    fn reset_song_state(&mut self) {
        self.clear_channels();
        self.pos_jump_flag = false;
        self.jump_order = None;
        self.break_row = None;
        self.pattern_loop_jump = None;
        self.pattern_delay_pending = 0;
        self.pattern_delay_repeat = 0;
        self.speed = self.module.speed.clamp(1, MAX_SPEED) as u32;
        self.bpm = self.module.bpm.clamp(MIN_BPM, MAX_BPM) as u32;
        self.global_volume = 64;
        self.tick = 0;
        self.elapsed_seconds = 0.0;
        self.total_ticks = 0;
        self.finished = false;
        self.paused = false;
        self.queued_jam_order = None;
        self.preview_grid_only = false;
        self.preview_grid_channels = None;
        self.preview_channels = None;
        self.loop_rows = None;
        self.fx_preview = None;
        self.row_preview = None;
        self.paused_transport = None;
        for v in self.sid_voices.iter_mut() {
            *v = None;
        }
        self.sid_preview = None;
        for v in self.acid_voices.iter_mut() {
            *v = None;
        }
        self.acid_preview = None;
        self.vu_l = [0.0; MAX_CHANNELS];
        self.vu_r = [0.0; MAX_CHANNELS];
        self.scope = [0.0; SCOPE_LEN];
        self.scope_pos = 0;
        self.vis.clear();
        self.limiter.reset();
        self.master_fx.reset();
        self.reset_routing_state();
        self.auto_base_row = 0;
        self.meter_peak = 0.0;
        self.peak_display_db = -120.0;
        self.audio_display_frames = 0;
    }

    fn reset_routing_state(&mut self) {
        self.delay_bus.reset();
        self.reverb_bus.reset();
        self.bus_send_l = [0.0; MAX_SEND_BUSES];
        self.bus_send_r = [0.0; MAX_SEND_BUSES];
        self.duck_env = [1.0; MAX_CHANNELS];
        self.duck_seen = [0; MAX_CHANNELS];
        self.duck_seen_src = [DUCK_OFF; MAX_CHANNELS];
        self.chan_filter = [ChannelFilterState::default(); MAX_CHANNELS];
    }

    fn bus_has_tail(&self) -> bool {
        self.delay_bus.has_tail() || self.reverb_bus.has_tail()
    }

    fn current_rows(&self) -> usize {
        self.module
            .pattern_at(self.pattern_index)
            .map(|p| p.rows)
            .unwrap_or(64)
    }

    /// Loop a slice of one pattern with only the active GRID instrument's
    /// channel range audible.
    pub fn play_grid_preview(
        &mut self,
        pattern: usize,
        row_start: usize,
        row_end: usize,
        channel_start: usize,
        channel_end: usize,
    ) {
        self.play_pattern(pattern, row_start);
        self.preview_grid_only = true;
        self.preview_grid_channels = Some((
            channel_start,
            channel_end.max(channel_start.saturating_add(1)),
        ));
        self.preview_channels = None;
        self.loop_rows = Some((row_start, row_end.max(row_start.saturating_add(1))));
    }

    /// Loop a selected row/channel block of one pattern; only channels in
    /// `channel_start..channel_end` are audible.
    pub fn play_selection_preview(
        &mut self,
        pattern: usize,
        row_start: usize,
        row_end: usize,
        channel_start: usize,
        channel_end: usize,
    ) {
        self.play_pattern(pattern, row_start);
        self.preview_grid_only = false;
        self.preview_grid_channels = None;
        self.preview_channels = Some((
            channel_start,
            channel_end.max(channel_start.saturating_add(1)),
        ));
        self.loop_rows = Some((row_start, row_end.max(row_start.saturating_add(1))));
    }

    /// Start a one-row non-destructive FX preview loop for a draft pattern
    /// cell. Only `ch` is audible; the stored pattern data is untouched.
    pub fn play_fx_preview(&mut self, pattern: usize, row: usize, ch: usize, cell: Cell) {
        self.reset_song_state();
        self.mode = PlayMode::Pattern;
        self.pattern_index = pattern.min(self.module.patterns.len().saturating_sub(1));
        let rows = self.current_rows();
        self.row = row.min(rows.saturating_sub(1));
        let ch = ch.min(
            self.module
                .channels
                .saturating_sub(1)
                .min(INTERNAL_CHANNELS - 1),
        );
        self.fx_preview = Some(FxPreview {
            pattern: self.pattern_index,
            row: self.row,
            ch,
            cell,
        });
        self.preview_channels = Some((ch, ch.saturating_add(1)));
        self.loop_rows = Some((self.row, self.row.saturating_add(1)));
        self.playing = true;
        self.tick = 0;
        self.preview = None;
        self.raw_preview = None;
        self.run_tick_zero(true);
        self.frames_left = self.tick_duration_frames();
    }

    /// True while an FX Assist draft-preview loop is playing.
    pub fn fx_preview_active(&self) -> bool {
        self.playing && self.fx_preview.is_some()
    }

    /// Replace the draft cell of the active FX preview without restarting the
    /// loop; the new effect/param is heard on the next loop pass.
    pub fn update_fx_preview_cell(&mut self, cell: Cell) {
        if let Some(fp) = self.fx_preview.as_mut() {
            fp.cell = cell;
        }
    }

    /// True while a pattern-cell click audition owns the transport.
    pub fn row_preview_active(&self) -> bool {
        self.playing && self.row_preview.is_some()
    }

    /// True while real song/pattern/Jam transport is advancing (false when
    /// stopped or while a transient pattern-cell click preview is sounding).
    pub fn transport_playing(&self) -> bool {
        self.playing && self.row_preview.is_none()
    }

    /// Audition one pattern cell in place through the normal channel pipeline:
    /// note, effective instrument, volume column, effect/param, envelopes and
    /// auto-vibrato all apply. The clicked row is held (ticks keep running so
    /// effects evolve, but the note is not retriggered and the pattern does
    /// not advance) for [`ROW_PREVIEW_SECONDS`], and only `ch` is audible.
    /// Missing instrument numbers inherit the channel's last instrument above
    /// the row, falling back to `fallback_instrument`. Tone portamento cells
    /// glide from the previous note in the channel (or from the clicked note
    /// when none exists) so they are still audible in isolation. Returns the
    /// effective cell that was played, or `None` when there is no playable
    /// note/sample.
    pub fn play_row_preview(
        &mut self,
        pattern: usize,
        row: usize,
        ch: usize,
        fallback_instrument: u8,
    ) -> Option<Cell> {
        let channels = self.module.channels.max(1);
        let ch = ch.min(channels - 1).min(INTERNAL_CHANNELS - 1);
        let (cell, seed_note) = {
            let pat = self.module.patterns.get(pattern)?;
            if row >= pat.rows || ch >= channels {
                return None;
            }
            let mut cell = pat.get(row, ch, channels);
            if cell.note == 0 || cell.note >= NOTE_OFF {
                return None;
            }
            let mut prior_instrument = 0u8;
            let mut prev_note = None;
            for r in (0..row).rev() {
                let prev = pat.get(r, ch, channels);
                if prior_instrument == 0
                    && prev.instrument > 0
                    && prev.instrument as usize <= MAX_INSTRUMENTS
                {
                    prior_instrument = prev.instrument;
                }
                if prev_note.is_none() && prev.note > 0 && prev.note < NOTE_OFF {
                    prev_note = Some(prev.note);
                }
                if prior_instrument != 0 && prev_note.is_some() {
                    break;
                }
            }
            if cell.instrument == 0 || cell.instrument as usize > MAX_INSTRUMENTS {
                cell.instrument = if prior_instrument != 0 {
                    prior_instrument
                } else {
                    fallback_instrument.clamp(1, MAX_INSTRUMENTS as u8)
                };
            }
            let playable = self.module.instrument(cell.instrument).is_some_and(|ins| {
                // Live CHIPTUNE/SID instruments and SID layers use the SID
                // engine; ordinary layers need PCM data.
                if ins.sid.is_some() {
                    return true;
                }
                ins.sample_for_note(cell.note)
                    .and_then(|idx| ins.samples.get(idx))
                    .is_some_and(|smp| !smp.data.is_empty() || sample_sid_patch(smp).is_some())
            });
            if !playable {
                return None;
            }
            let tone_porta = cell.effect == FX_TONE_PORTA
                || cell.effect == FX_TONE_PORTA_VOL_SLIDE
                || (cell.volume & 0xF0) == 0xF0;
            let seed_note = tone_porta.then(|| prev_note.unwrap_or(cell.note));
            (cell, seed_note)
        };
        let paused_snapshot = if let Some(existing) = self.paused_transport.take() {
            Some(existing)
        } else if self.playing && self.paused && self.row_preview.is_none() {
            Some(Box::new(self.capture_paused_transport()))
        } else {
            None
        };
        self.reset_song_state();
        self.paused_transport = paused_snapshot;
        self.mode = PlayMode::Pattern;
        self.pattern_index = pattern;
        self.auto_base_row = self.module.first_song_row_of_pattern(pattern);
        self.row = row;
        self.playing = true;
        self.tick = 0;
        self.preview_channels = Some((ch, ch + 1));
        self.preview = None;
        self.raw_preview = None;
        self.row_preview = Some(RowPreview {
            ch,
            frames_left: ROW_PREVIEW_SECONDS * self.mix_rate.max(8000) as f64,
        });
        if let Some(seed) = seed_note {
            let mut st = Channel::silent();
            st.instrument = cell.instrument;
            self.trigger_note(&mut st, seed, 0, 0);
            Self::reset_volumes(&mut st);
            self.trigger_instrument(&mut st);
            self.channels[ch] = st;
            self.update_channel(ch);
        }
        self.run_tick_zero(true);
        self.frames_left = self.tick_duration_frames();
        Some(cell)
    }

    /// Start playing the song from an order index and row.
    pub fn play_song(&mut self, order: usize, row: usize) {
        self.reset_song_state();
        self.mode = PlayMode::Song;
        let len = self.module.orders.len().max(1);
        self.song_pos = order.min(len - 1);
        self.pattern_index = self.module.pattern_for_order(self.song_pos);
        self.auto_base_row = self.module.rows_before_order(self.song_pos);
        let rows = self.current_rows();
        self.row = row.min(rows.saturating_sub(1));
        self.playing = true;
        self.tick = 0;
        self.preview = None;
        self.raw_preview = None;
        self.run_tick_zero(true);
        self.frames_left = self.tick_duration_frames();
    }

    /// Play a single pattern in a loop, starting at a row.
    pub fn play_pattern(&mut self, pattern: usize, row: usize) {
        self.reset_song_state();
        self.mode = PlayMode::Pattern;
        self.pattern_index = pattern.min(self.module.patterns.len().saturating_sub(1));
        self.auto_base_row = self.module.first_song_row_of_pattern(self.pattern_index);
        let rows = self.current_rows();
        self.row = row.min(rows.saturating_sub(1));
        self.playing = true;
        self.tick = 0;
        self.preview = None;
        self.raw_preview = None;
        self.run_tick_zero(true);
        self.frames_left = self.tick_duration_frames();
    }

    /// Start the Live Jam clip launcher on an order. The order loops on itself
    /// until another order is queued with [`Engine::queue_jam_order`].
    pub fn play_jam(&mut self, order: usize) {
        self.reset_song_state();
        self.mode = PlayMode::Jam;
        let len = self.module.orders.len().max(1);
        self.song_pos = order.min(len - 1);
        self.pattern_index = self.module.pattern_for_order(self.song_pos);
        self.auto_base_row = self.module.rows_before_order(self.song_pos);
        self.row = 0;
        self.playing = true;
        self.tick = 0;
        self.preview = None;
        self.queued_jam_order = None;
        self.jam_launch_seq = self.jam_launch_seq.wrapping_add(1);
        self.run_tick_zero(true);
        self.frames_left = self.tick_duration_frames();
    }

    /// Queue an order to switch to at the next pattern boundary in Jam mode.
    pub fn queue_jam_order(&mut self, order: usize) {
        if self.mode == PlayMode::Jam && self.playing {
            let len = self.module.orders.len().max(1);
            self.queued_jam_order = Some(order.min(len - 1));
        }
    }

    /// Toggle pause for active playback. Returns `None` when nothing is
    /// playing, otherwise `Some(paused)` with the new state. Pausing freezes
    /// the replayer (row/tick/frame timing, envelopes, sample positions and
    /// effect memories) and outputs silence until resumed.
    pub fn toggle_pause(&mut self) -> Option<bool> {
        if self.row_preview.is_some() {
            let snapshot = self.paused_transport.take()?;
            // Space/PAUSE pressed during a click audition: dismiss the
            // audition and continue the paused transport from where it was.
            self.begin_stop_tail();
            self.restore_paused_transport(*snapshot);
            self.paused = false;
            self.limiter.reset();
            return Some(false);
        }
        if !self.playing {
            return None;
        }
        self.paused = !self.paused;
        if !self.paused || !self.begin_stop_tail() {
            // Resuming, or nothing was audible: start the output stage clean.
            self.limiter.reset();
        }
        Some(self.paused)
    }

    /// Whether a click audition is currently borrowing a paused transport
    /// that Space / PAUSE/RESUME can bring back.
    pub fn paused_preview_resumable(&self) -> bool {
        self.row_preview.is_some() && self.paused_transport.is_some()
    }

    /// Move a paused transport to another row of the currently playing
    /// pattern so the next resume starts there. The target row's tick zero
    /// runs right away (while still silent and paused) so its notes and
    /// initial effects sound when playback resumes. Returns false when the
    /// transport is not paused, the target is another pattern, or it is a
    /// GRID/FX preview.
    pub fn seek_paused_row(&mut self, pattern: usize, row: usize) -> bool {
        if !self.playing
            || !self.paused
            || self.row_preview.is_some()
            || self.preview_grid_only
            || self.fx_preview.is_some()
        {
            return false;
        }
        if pattern != self.pattern_index || row >= self.current_rows() {
            return false;
        }
        self.row = row;
        self.tick = 0;
        // Drop control-flow state queued by the row that was left behind.
        self.pos_jump_flag = false;
        self.jump_order = None;
        self.break_row = None;
        self.pattern_loop_jump = None;
        self.pattern_delay_pending = 0;
        self.pattern_delay_repeat = 0;
        self.run_tick_zero(true);
        self.frames_left = self.tick_duration_frames();
        true
    }

    /// Finish a paused click audition (if one is sounding) and move the
    /// paused transport to `row` of `pattern`, so the next Space/PAUSE
    /// resumes there. A preview started from stopped transport is left alone.
    pub fn retarget_paused_row(&mut self, pattern: usize, row: usize) -> bool {
        if self.row_preview.is_some() {
            let Some(snapshot) = self.paused_transport.take() else {
                return false;
            };
            self.begin_stop_tail();
            self.restore_paused_transport(*snapshot);
        }
        self.seek_paused_row(pattern, row)
    }

    fn capture_paused_transport(&mut self) -> PausedTransport {
        let channels =
            std::mem::replace(&mut self.channels, [Channel::silent(); INTERNAL_CHANNELS]);
        let sid_len = self.sid_voices.len();
        let sid_voices = std::mem::replace(
            &mut self.sid_voices,
            std::iter::repeat_with(|| None).take(sid_len).collect(),
        );
        let acid_len = self.acid_voices.len();
        let acid_voices = std::mem::replace(
            &mut self.acid_voices,
            std::iter::repeat_with(|| None).take(acid_len).collect(),
        );
        PausedTransport {
            mode: self.mode,
            queued_jam_order: self.queued_jam_order,
            preview_grid_only: self.preview_grid_only,
            preview_grid_channels: self.preview_grid_channels,
            preview_channels: self.preview_channels,
            loop_rows: self.loop_rows,
            finished: self.finished,
            song_pos: self.song_pos,
            pattern_index: self.pattern_index,
            row: self.row,
            tick: self.tick,
            speed: self.speed,
            bpm: self.bpm,
            global_volume: self.global_volume,
            channels,
            pos_jump_flag: self.pos_jump_flag,
            jump_order: self.jump_order,
            break_row: self.break_row,
            pattern_loop_jump: self.pattern_loop_jump,
            pattern_delay_pending: self.pattern_delay_pending,
            pattern_delay_repeat: self.pattern_delay_repeat,
            frames_left: self.frames_left,
            elapsed_seconds: self.elapsed_seconds,
            total_ticks: self.total_ticks,
            sid_voices,
            acid_voices,
            fx_preview: self.fx_preview,
            bus_send_l: self.bus_send_l,
            bus_send_r: self.bus_send_r,
            duck_env: self.duck_env,
            duck_seen: self.duck_seen,
            duck_seen_src: self.duck_seen_src,
            chan_filter: self.chan_filter,
            auto_base_row: self.auto_base_row,
        }
    }

    fn restore_paused_transport(&mut self, snap: PausedTransport) {
        self.channels = snap.channels;
        self.sid_voices = snap.sid_voices;
        self.acid_voices = snap.acid_voices;
        self.mode = snap.mode;
        self.queued_jam_order = snap.queued_jam_order;
        self.preview_grid_only = snap.preview_grid_only;
        self.preview_grid_channels = snap.preview_grid_channels;
        self.preview_channels = snap.preview_channels;
        self.loop_rows = snap.loop_rows;
        self.finished = snap.finished;
        self.song_pos = snap.song_pos;
        self.pattern_index = snap.pattern_index;
        self.row = snap.row;
        self.tick = snap.tick;
        self.speed = snap.speed;
        self.bpm = snap.bpm;
        self.global_volume = snap.global_volume;
        self.pos_jump_flag = snap.pos_jump_flag;
        self.jump_order = snap.jump_order;
        self.break_row = snap.break_row;
        self.pattern_loop_jump = snap.pattern_loop_jump;
        self.pattern_delay_pending = snap.pattern_delay_pending;
        self.pattern_delay_repeat = snap.pattern_delay_repeat;
        self.frames_left = snap.frames_left;
        self.elapsed_seconds = snap.elapsed_seconds;
        self.total_ticks = snap.total_ticks;
        self.fx_preview = snap.fx_preview;
        self.bus_send_l = snap.bus_send_l;
        self.bus_send_r = snap.bus_send_r;
        self.duck_env = snap.duck_env;
        self.duck_seen = snap.duck_seen;
        self.duck_seen_src = snap.duck_seen_src;
        self.chan_filter = snap.chan_filter;
        self.auto_base_row = snap.auto_base_row;
        self.preview = None;
        self.raw_preview = None;
        self.sid_preview = None;
        self.acid_preview = None;
        self.row_preview = None;
        self.playing = true;
        self.paused = true;
    }

    /// Finish a click audition. If it temporarily replaced a paused song or
    /// pattern transport, restore that paused position (with a short fade of
    /// the audition); otherwise stop as before.
    fn end_row_preview(&mut self) {
        if self.row_preview.is_none() {
            return;
        }
        if let Some(snapshot) = self.paused_transport.take() {
            self.begin_stop_tail();
            self.restore_paused_transport(*snapshot);
        } else {
            self.stop();
        }
    }

    /// Start the short fade from the last audible output sample. Returns
    /// whether a fade is running (nothing to fade from silence).
    fn begin_stop_tail(&mut self) -> bool {
        let (l, r) = self.last_bus;
        if l.abs() + r.abs() < 1e-4 {
            self.stop_tail = None;
            return false;
        }
        let frames = ((self.mix_rate.max(8000) as f32 * STOP_FADE_SECS).round() as u32).max(64);
        self.stop_tail = Some(StopTail {
            from: (l, r),
            left: frames,
            total: frames,
        });
        true
    }

    /// Next sample of the fade: the cut sample gliding linearly to zero.
    #[inline]
    fn stop_tail_sample(&mut self) -> (f32, f32) {
        let Some(tail) = self.stop_tail else {
            return (0.0, 0.0);
        };
        if tail.left <= 1 {
            self.stop_tail = None;
            // The fade carried the limiter's delay line over the cut; with
            // nothing sounding any more, start it clean for the next sound.
            if !self.playing
                && self.preview.is_none()
                && self.raw_preview.is_none()
                && self.sid_preview.is_none()
                && self.acid_preview.is_none()
            {
                self.limiter.reset();
            }
            return (0.0, 0.0);
        }
        let gain = tail.left as f32 / tail.total as f32;
        self.stop_tail = Some(StopTail {
            left: tail.left - 1,
            ..tail
        });
        (tail.from.0 * gain, tail.from.1 * gain)
    }

    /// Whether the fade after a cut is still running.
    pub fn stop_fade_active(&self) -> bool {
        self.stop_tail.is_some()
    }

    pub fn stop(&mut self) {
        self.playing = false;
        self.finished = false;
        self.paused = false;
        // Let the sound that is playing fade instead of being cut off; the
        // limiter keeps its delay line until the fade is over.
        if !self.begin_stop_tail() {
            self.limiter.reset();
        }
        self.queued_jam_order = None;
        self.preview_grid_only = false;
        self.preview_grid_channels = None;
        self.preview_channels = None;
        self.loop_rows = None;
        self.preview = None;
        self.raw_preview = None;
        self.sid_preview = None;
        for v in self.sid_voices.iter_mut() {
            *v = None;
        }
        self.fx_preview = None;
        self.row_preview = None;
        self.paused_transport = None;
        for ch in self.channels.iter_mut() {
            ch.active = false;
            ch.final_vol = 0.0;
            ch.final_period = 0;
        }
        self.vu_l = [0.0; MAX_CHANNELS];
        self.vu_r = [0.0; MAX_CHANNELS];
    }

    /// Stop preview voices (and a pattern-cell click audition). Real song or
    /// pattern transport is untouched; if a click audition owns the transport
    /// it is stopped cleanly.
    pub fn stop_preview(&mut self) {
        self.preview = None;
        self.raw_preview = None;
        self.sid_preview = None;
        self.acid_preview = None;
        if self.row_preview.is_some() {
            self.end_row_preview();
        } else if !self.playing && !self.begin_stop_tail() {
            self.limiter.reset();
        }
    }

    /// Effective frame position of a playing sample preview, for drawing a
    /// live playhead in the sample preview/editor. Returns `None` when that
    /// instrument/sample is not currently previewing or a one-shot ended.
    pub fn preview_sample_pos(&self, instrument: u8, sample_idx: usize) -> Option<f64> {
        let pv = self.preview.as_ref()?;
        if pv.instrument != instrument || pv.sample_idx != sample_idx {
            return None;
        }
        let smp = self
            .module
            .instrument(instrument)?
            .samples
            .get(sample_idx)?;
        let len = smp.frames() as f64;
        if len <= 0.0 || pv.pos < 0.0 {
            return None;
        }
        if pv.end_frame.is_some() {
            if pv.pos >= len {
                return None;
            }
            return Some(pv.pos.clamp(0.0, (len - 1.0).max(0.0)));
        }
        let mut pos = pv.pos;
        if smp.has_valid_loop() {
            let ls = smp.loop_start as f64;
            let ll = smp.loop_length as f64;
            match smp.loop_type {
                LoopType::Forward => {
                    if pos >= ls + ll {
                        pos = ls + (pos - ls).rem_euclid(ll);
                    }
                }
                LoopType::PingPong => {
                    let period = 2.0 * ll;
                    if pos >= ls + period {
                        pos = ls + (pos - ls).rem_euclid(period);
                    }
                    if pos >= ls {
                        let u = pos - ls;
                        if u >= ll {
                            pos = ls + period - 1.0 - u;
                        }
                    }
                }
                LoopType::None => {}
            }
        } else if pos >= len {
            return None;
        }
        Some(pos.clamp(0.0, (len - 1.0).max(0.0)))
    }

    /// Preview an in-memory sample directly (Sound Lab preview) without
    /// modifying the module instrument/sample list.
    pub fn preview_raw_sample(&mut self, sample: Sample, note: u8) {
        self.preview = None;
        self.sid_preview = None;
        self.acid_preview = None;
        if sample.data.is_empty() || note == 0 || note >= NOTE_OFF {
            self.raw_preview = None;
            return;
        }
        let actual = note as i32 + sample.rel_note as i32;
        if !(1..=121).contains(&actual) {
            self.raw_preview = None;
            return;
        }
        let period = note_period(self.module.linear(), actual, sample.finetune);
        let step = period_to_step(period, self.module.linear(), self.mix_rate);
        let volume = 0.62 * (sample.volume as f32 / 64.0).clamp(0.25, 1.0);
        let pan = sample.panning as f32;
        self.raw_preview = Some(RawPreview {
            sample,
            pos: 0.0,
            step,
            volume,
            pan,
        });
    }

    /// Whether an in-memory raw sample preview (Starter Kit picker / Sound Lab)
    /// is currently sounding.
    pub fn raw_preview_active(&self) -> bool {
        self.raw_preview.is_some()
    }

    pub fn stop_raw_preview(&mut self) {
        self.raw_preview = None;
        self.sid_preview = None;
        self.acid_preview = None;
        if !self.playing {
            self.limiter.reset();
        }
    }

    /// Preview a live Loom3 patch (Sound Lab / instrument audition).
    pub fn preview_acid_patch(&mut self, patch: AcidPatch, note: u8, seconds: Option<f64>) -> bool {
        self.preview = None;
        self.raw_preview = None;
        self.sid_preview = None;
        if note == 0 || note >= NOTE_OFF {
            self.acid_preview = None;
            return false;
        }
        self.acid_preview = Some(AcidPreview {
            voice: AcidVoice::new(patch, note, self.mix_rate, true),
            volume: 0.72,
            pan: 128.0,
            frames_left: seconds.map(|s| s.max(0.05) * self.mix_rate as f64),
        });
        true
    }

    pub fn acid_preview_active(&self) -> bool {
        self.acid_preview.is_some()
    }

    /// Update the live Loom3 preview voice's parameters without cutting it off.
    pub fn update_acid_preview_patch(&mut self, patch: AcidPatch) {
        if let Some(preview) = self.acid_preview.as_mut() {
            preview.voice.set_patch_live(patch);
        }
    }

    pub fn stop_acid_preview(&mut self) {
        self.acid_preview = None;
        if !self.playing {
            self.limiter.reset();
        }
    }

    /// Preview a live SID patch (Sound Lab / instrument audition). A
    /// `seconds` timeout is used for one-shot click previews; `None` holds the
    /// note until stopped or replaced.
    pub fn preview_sid_patch(&mut self, patch: SidPatch, note: u8, seconds: Option<f64>) -> bool {
        self.preview = None;
        self.raw_preview = None;
        self.acid_preview = None;
        if note == 0 || note >= NOTE_OFF {
            self.sid_preview = None;
            return false;
        }
        self.sid_preview = Some(SidPreview {
            voice: SidVoice::new(patch, note, self.mix_rate),
            volume: 0.62,
            pan: 128.0,
            frames_left: seconds.map(|s| s.max(0.05) * self.mix_rate as f64),
        });
        true
    }

    pub fn sid_preview_active(&self) -> bool {
        self.sid_preview.is_some()
    }

    /// True while any preview voice started by `preview_note_on` /
    /// `preview_sample_on` is sounding: PCM sample loop/one-shot, live SID
    /// patch, or Loom3 acid voice. UI hover/key previews use this to track
    /// sustained SID/acid previews that have no `PreviewState` position.
    pub fn preview_voice_active(&self) -> bool {
        self.preview.is_some() || self.sid_preview.is_some() || self.acid_preview.is_some()
    }

    pub fn stop_sid_preview(&mut self) {
        self.sid_preview = None;
        if !self.playing {
            self.limiter.reset();
        }
    }

    pub fn is_muted_by_user(&self, ch: usize) -> bool {
        let any_solo = self.solo.iter().take(self.module.channels).any(|&s| s);
        self.mute.get(ch).copied().unwrap_or(false)
            || (any_solo && !self.solo.get(ch).copied().unwrap_or(false))
    }

    pub fn channel_final_volume(&self, ch: usize) -> f32 {
        self.channels.get(ch).map(|c| c.final_vol).unwrap_or(0.0) * self.channel_gain(ch)
    }

    /// Master output gain as a linear multiplier (100% = 1.0).
    pub fn master_gain(&self) -> f32 {
        self.master_volume as f32 / 100.0
    }

    /// Per-channel mixer fader gain as a linear multiplier (100% = 1.0).
    pub fn channel_gain(&self, ch: usize) -> f32 {
        self.channel_volume
            .get(ch)
            .copied()
            .unwrap_or(DEFAULT_CHANNEL_VOLUME) as f32
            / 100.0
    }

    /// Capture the current user mixer state for offline mixdown.
    pub fn mix_snapshot(&self) -> MixSnapshot {
        MixSnapshot {
            master_volume: self.master_volume,
            channel_volume: self.channel_volume,
            channel_pan: self.channel_pan,
            channel_width: self.channel_width,
            mute: self.mute,
            solo: self.solo,
        }
    }

    /// Current mixer + limiter state as stored on the song module.
    pub fn mixer_state(&self) -> MixerState {
        MixerState {
            master_volume: self.master_volume.min(MAX_MASTER_VOLUME),
            channel_volume: self.channel_volume,
            channel_pan: self.channel_pan,
            channel_width: self.channel_width,
            mute: self.mute,
            solo: self.solo,
            limiter_enabled: self.limiter.enabled,
            limiter_ceiling: self.limiter.ceiling,
        }
        .sanitized()
    }

    /// Mirror the live mixer and limiter state into the song module so
    /// `.loomtrak` saves/autosave capture it. Marks the song modified only when
    /// something actually changed.
    pub fn sync_mixer_to_module(&mut self) {
        let next = self.mixer_state();
        if self.module.mixer != next {
            self.module.mixer = next;
            self.module.modified = true;
        }
    }

    /// Apply a mixer snapshot (used by background WAV export and offline
    /// renders).
    pub fn apply_mix_snapshot(&mut self, mix: &MixSnapshot) {
        self.master_volume = mix.master_volume.min(MAX_MASTER_VOLUME);
        for (dst, &src) in self
            .channel_volume
            .iter_mut()
            .zip(mix.channel_volume.iter())
        {
            *dst = src.min(MAX_CHANNEL_VOLUME);
        }
        for (dst, &src) in self.channel_pan.iter_mut().zip(mix.channel_pan.iter()) {
            *dst = src;
        }
        for (dst, &src) in self.channel_width.iter_mut().zip(mix.channel_width.iter()) {
            *dst = src.min(MAX_CHANNEL_WIDTH);
        }
        self.mute = mix.mute;
        self.solo = mix.solo;
        self.sync_mixer_to_module();
    }

    pub fn channel_is_active(&self, ch: usize) -> bool {
        self.channels.get(ch).map(|c| c.active).unwrap_or(false)
    }

    pub fn channel_note(&self, ch: usize) -> u8 {
        self.channels.get(ch).map(|c| c.note).unwrap_or(0)
    }

    pub fn channel_instrument(&self, ch: usize) -> u8 {
        self.channels.get(ch).map(|c| c.instrument).unwrap_or(0)
    }

    /// Fraction of the current pattern row elapsed (0.0 at the row start,
    /// approaching 1.0 at the next row). Used by the UI for smooth scrolling
    /// of the pattern view; the musical/event timing stays row-quantized.
    pub fn row_progress(&self) -> f32 {
        if !self.playing {
            return 0.0;
        }
        let speed = self.speed.max(1);
        let tick_dur = self.tick_duration_frames().max(1.0);
        let tick_frac = (1.0 - self.frames_left / tick_dur).clamp(0.0, 1.0);
        let tick = self.tick.min(speed - 1) as f64;
        ((tick + tick_frac) / speed as f64).clamp(0.0, 1.0) as f32
    }

    /// Pattern position that was playing `seconds_ago` before the latest
    /// rendered frame: the current row moved back by that much time at the
    /// current tempo, continuing into the previous order's pattern. Used to
    /// place live-recorded notes where they were actually played.
    pub fn row_seconds_ago(&self, seconds_ago: f64) -> Option<(usize, usize)> {
        if !self.transport_playing() || self.paused {
            return None;
        }
        if seconds_ago.is_nan() || seconds_ago <= 0.0 {
            return Some((self.pattern_index, self.row));
        }
        // A tick lasts 2.5 / bpm seconds and a row is `speed` ticks (swing
        // only moves time between even and odd rows).
        let rows_per_second = self.bpm as f64 * 0.4 / self.speed.max(1) as f64;
        let position =
            self.row as f64 + f64::from(self.row_progress()) - seconds_ago * rows_per_second;
        if position >= 0.0 {
            return Some((self.pattern_index, position.floor() as usize));
        }
        // Before the start of this pattern: the end of the previous order's,
        // or the very first row when the song has just started.
        let Some(prev_order) = self.song_pos.checked_sub(1) else {
            return Some((self.pattern_index, 0));
        };
        let prev_pattern = self.module.pattern_for_order(prev_order);
        let Some(rows) = self
            .module
            .patterns
            .get(prev_pattern)
            .map(|p| p.rows.max(1))
        else {
            return Some((self.pattern_index, 0));
        };
        let row = (position + rows as f64)
            .floor()
            .clamp(0.0, rows as f64 - 1.0);
        Some((prev_pattern, row as usize))
    }

    fn tick_duration_frames(&self) -> f64 {
        let base = self.mix_rate as f64 * 2.5 / self.bpm.max(1) as f64;
        let s = self.swing.clamp(20, 80) as f64 / 100.0;
        let factor = if (s - 0.5).abs() < 0.005 {
            1.0
        } else if self.row % 2 == 0 {
            2.0 * s
        } else {
            2.0 * (1.0 - s)
        };
        base * factor
    }

    /// Update the live tempo and keep the song header in sync.
    pub fn set_bpm(&mut self, bpm: u32) {
        let bpm = bpm.clamp(MIN_BPM as u32, MAX_BPM as u32);
        self.bpm = bpm;
        self.module.bpm = bpm as u16;
    }

    /// Update the live ticks/row speed and keep the song header in sync.
    pub fn set_speed(&mut self, speed: u32) {
        let speed = speed.clamp(1, MAX_SPEED as u32);
        self.speed = speed;
        self.module.speed = speed as u16;
    }

    pub fn set_swing(&mut self, swing: u8) {
        self.swing = swing.clamp(20, 80);
    }

    /// Set the user master output gain in percent (0..=200).
    pub fn set_master_volume(&mut self, volume: u8) {
        self.master_volume = volume.min(MAX_MASTER_VOLUME);
        self.sync_mixer_to_module();
    }

    /// Adjust the master output gain by a signed percentage delta.
    pub fn adjust_master_volume(&mut self, delta: i32) {
        let next = (self.master_volume as i32 + delta).clamp(0, MAX_MASTER_VOLUME as i32) as u8;
        self.set_master_volume(next);
    }

    /// Set one channel's mixer fader gain in percent (0..=200).
    pub fn set_channel_volume(&mut self, ch: usize, volume: u8) {
        if let Some(slot) = self.channel_volume.get_mut(ch) {
            *slot = volume.min(MAX_CHANNEL_VOLUME);
            self.sync_mixer_to_module();
        }
    }

    /// Adjust one channel's mixer fader gain by a signed percentage delta.
    pub fn adjust_channel_volume(&mut self, ch: usize, delta: i32) {
        if let Some(slot) = self.channel_volume.get_mut(ch) {
            *slot = (*slot as i32 + delta).clamp(0, MAX_CHANNEL_VOLUME as i32) as u8;
            self.sync_mixer_to_module();
        }
    }

    /// Set one channel's mixer pan/balance (0..=255; 128 = center).
    pub fn set_channel_pan(&mut self, ch: usize, pan: u8) {
        if let Some(slot) = self.channel_pan.get_mut(ch) {
            *slot = pan;
            self.sync_mixer_to_module();
        }
    }

    /// Adjust one channel's mixer pan/balance by a signed delta.
    pub fn adjust_channel_pan(&mut self, ch: usize, delta: i32) {
        if let Some(slot) = self.channel_pan.get_mut(ch) {
            *slot = (*slot as i32 + delta).clamp(0, MAX_CHANNEL_PAN as i32) as u8;
            self.sync_mixer_to_module();
        }
    }

    /// Set one channel's stereo width in percent (0..=200; 100 = unchanged).
    pub fn set_channel_width(&mut self, ch: usize, width: u8) {
        if let Some(slot) = self.channel_width.get_mut(ch) {
            *slot = width.min(MAX_CHANNEL_WIDTH);
            self.sync_mixer_to_module();
        }
    }

    /// Adjust one channel's stereo width by a signed percentage delta.
    pub fn adjust_channel_width(&mut self, ch: usize, delta: i32) {
        if let Some(slot) = self.channel_width.get_mut(ch) {
            *slot = (*slot as i32 + delta).clamp(0, MAX_CHANNEL_WIDTH as i32) as u8;
            self.sync_mixer_to_module();
        }
    }

    /// Mute/unmute one channel, keeping the song mixer state in sync.
    pub fn set_channel_mute(&mut self, ch: usize, muted: bool) {
        if let Some(slot) = self.mute.get_mut(ch) {
            if *slot != muted {
                *slot = muted;
                self.sync_mixer_to_module();
            }
        }
    }

    /// Solo/unsolo one channel, keeping the song mixer state in sync.
    pub fn set_channel_solo(&mut self, ch: usize, solo: bool) {
        if let Some(slot) = self.solo.get_mut(ch) {
            if *slot != solo {
                *slot = solo;
                self.sync_mixer_to_module();
            }
        }
    }

    /// Clear every solo flag, keeping the song mixer state in sync.
    pub fn clear_solo(&mut self) {
        if self.solo.iter().any(|&s| s) {
            self.solo = [false; MAX_CHANNELS];
            self.sync_mixer_to_module();
        }
    }

    /// Update the live global volume and refresh active channel gains.
    pub fn set_global_volume(&mut self, volume: u8) {
        self.global_volume = volume.min(64);
        let n = self.module.channels.min(INTERNAL_CHANNELS);
        for ch in 0..n {
            self.update_channel(ch);
        }
    }

    /// Immediately silence one mixer channel (Launchkey Stop pad).
    pub fn stop_channel(&mut self, ch: usize) {
        if let Some(c) = self.channels.get_mut(ch) {
            c.active = false;
            c.final_vol = 0.0;
            c.final_period = 0;
            c.acid_cutoff = None;
            c.acid_res = None;
        }
        if let Some(v) = self.sid_voices.get_mut(ch) {
            *v = None;
        }
        if let Some(v) = self.acid_voices.get_mut(ch) {
            *v = None;
        }
    }

    /// Immediately silence all active channel, live SID/Loom3, and preview voices
    /// without altering the song order or pattern data (All Notes Off / Panic).
    pub fn panic_all_notes_off(&mut self) {
        self.stop_preview();
        self.stop_raw_preview();
        self.stop_sid_preview();
        self.stop_acid_preview();
        self.master_fx.reset();
        for ch in 0..INTERNAL_CHANNELS {
            self.stop_channel(ch);
            self.peak_l[ch] = 0.0;
            self.peak_r[ch] = 0.0;
        }
        self.publish_telemetry();
    }

    // ---- Instrument helpers ------------------------------------------------
}

impl Engine {
    pub fn preview_note_on(&mut self, instrument: u8, note: u8) {
        if self.row_preview.is_some() {
            self.end_row_preview();
        }
        self.raw_preview = None;
        self.sid_preview = None;
        self.acid_preview = None;
        if note == 0 || note >= NOTE_OFF {
            self.preview = None;
            return;
        }
        let Some(ins) = self.module.instrument(instrument) else {
            self.preview = None;
            return;
        };
        let mapped_sid = if ins.sid.is_none() {
            ins.sample_for_note(note)
                .and_then(|idx| ins.samples.get(idx))
                .and_then(sample_sid_patch)
        } else {
            None
        };
        if let Some(patch) = ins.sid.or(mapped_sid) {
            self.preview = None;
            self.sid_preview = Some(SidPreview {
                voice: SidVoice::new(patch, note, self.mix_rate),
                volume: 0.62,
                pan: 128.0,
                frames_left: None,
            });
            return;
        }
        if let Some(patch) = ins
            .sample_for_note(note)
            .and_then(|idx| ins.samples.get(idx))
            .and_then(sample_acid_patch)
        {
            self.preview = None;
            self.acid_preview = Some(AcidPreview {
                voice: AcidVoice::new(patch, note, self.mix_rate, true),
                volume: 0.72,
                pan: 128.0,
                frames_left: None,
            });
            return;
        }
        let Some(smp_idx) = ins.sample_for_note(note) else {
            self.preview = None;
            return;
        };
        self.arm_preview(instrument, smp_idx, note, 0.0);
    }

    /// Preview one specific sample of an instrument from its start (used by
    /// the sample editor and layer list).
    pub fn preview_sample_on(&mut self, instrument: u8, sample_idx: usize, note: u8) {
        self.preview_sample_on_at(instrument, sample_idx, note, 0.0);
    }

    /// Preview one specific sample starting at `start_frame` (used by the
    /// scrubbable preview strip).
    pub fn preview_sample_on_at(
        &mut self,
        instrument: u8,
        sample_idx: usize,
        note: u8,
        start_frame: f64,
    ) {
        if self.row_preview.is_some() {
            self.end_row_preview();
        }
        self.raw_preview = None;
        self.sid_preview = None;
        self.acid_preview = None;
        if note == 0 || note >= NOTE_OFF {
            self.preview = None;
            return;
        }
        let patch = self.module.instrument(instrument).and_then(|ins| {
            ins.sid
                .or_else(|| ins.samples.get(sample_idx).and_then(sample_sid_patch))
        });
        if let Some(patch) = patch {
            self.preview = None;
            self.sid_preview = Some(SidPreview {
                voice: SidVoice::new(patch, note, self.mix_rate),
                volume: 0.62,
                pan: 128.0,
                frames_left: None,
            });
            return;
        }
        if let Some(patch) = self
            .module
            .instrument(instrument)
            .and_then(|ins| ins.samples.get(sample_idx))
            .and_then(sample_acid_patch)
        {
            self.preview = None;
            self.acid_preview = Some(AcidPreview {
                voice: AcidVoice::new(patch, note, self.mix_rate, true),
                volume: 0.72,
                pan: 128.0,
                frames_left: None,
            });
            return;
        }
        self.arm_preview(instrument, sample_idx, note, start_frame);
    }

    /// Move a running sample preview to `frame` (clamped to the sample).
    /// Returns `false` when that instrument/sample is not previewing.
    pub fn seek_preview_frame(&mut self, instrument: u8, sample_idx: usize, frame: f64) -> bool {
        let len = self
            .module
            .instrument(instrument)
            .and_then(|ins| ins.samples.get(sample_idx))
            .map(|s| s.frames())
            .unwrap_or(0);
        if len == 0 {
            return false;
        }
        let Some(pv) = self.preview.as_mut() else {
            return false;
        };
        if pv.instrument != instrument || pv.sample_idx != sample_idx {
            return false;
        }
        pv.pos = frame.clamp(0.0, (len - 1) as f64);
        true
    }

    fn arm_preview(&mut self, instrument: u8, sample_idx: usize, note: u8, start_frame: f64) {
        let Some(ins) = self.module.instrument(instrument) else {
            self.preview = None;
            return;
        };
        let Some(smp) = ins.samples.get(sample_idx) else {
            self.preview = None;
            return;
        };
        if smp.data.is_empty() {
            self.preview = None;
            return;
        }
        let actual = note as i32 + smp.rel_note as i32;
        if !(1..=121).contains(&actual) {
            self.preview = None;
            return;
        }
        let period = note_period(self.module.linear(), actual, smp.finetune);
        let step = period_to_step(period, self.module.linear(), self.mix_rate);
        let tick_frames = self.mix_rate as f64 * 2.5 / self.bpm.max(1) as f64;
        let depth = ins.vibrato.depth as u16;
        let (auto_vib_amp, auto_vib_sweep) = if depth > 0 {
            if ins.vibrato.sweep > 0 {
                (0, (depth << 8) / ins.vibrato.sweep as u16)
            } else {
                (depth << 8, 0)
            }
        } else {
            (0, 0)
        };
        let start_frame = if start_frame.is_finite() {
            start_frame.clamp(0.0, smp.frames().saturating_sub(1) as f64)
        } else {
            0.0
        };
        self.preview = Some(PreviewState {
            instrument,
            sample_idx,
            pos: start_frame,
            step,
            base_period: period,
            tick_frames,
            env_acc: tick_frames,
            env_vol: 1.0,
            env_pan: 128.0,
            vol_env_tick: -1,
            vol_env_pos: 0,
            pan_env_tick: -1,
            pan_env_pos: 0,
            auto_vib_pos: 0,
            auto_vib_amp,
            auto_vib_sweep,
            volume: 0.62,
            pan: 128.0,
            end_frame: None,
        });
    }

    /// Preview a frame range of one audio sample once (used by Slice dialog
    /// slice audition). Sample loops are ignored and playback stops at `end`.
    pub fn preview_sample_range(
        &mut self,
        instrument: u8,
        sample_idx: usize,
        note: u8,
        start_frame: usize,
        end_frame: usize,
    ) -> bool {
        if self.row_preview.is_some() {
            self.end_row_preview();
        }
        let len = self
            .module
            .instrument(instrument)
            .and_then(|ins| ins.samples.get(sample_idx))
            .map(|s| s.frames())
            .unwrap_or(0);
        if len == 0 || note == 0 || note >= NOTE_OFF {
            self.preview = None;
            return false;
        }
        let start = start_frame.min(len.saturating_sub(1));
        let end = end_frame.min(len);
        if end <= start {
            self.preview = None;
            return false;
        }
        self.raw_preview = None;
        self.sid_preview = None;
        self.acid_preview = None;
        self.arm_preview(instrument, sample_idx, note, start as f64);
        if let Some(pv) = self.preview.as_mut() {
            pv.end_frame = Some(end as f64);
            true
        } else {
            false
        }
    }

    // ---- Mixing ------------------------------------------------------------
}

/// Render a module offline to interleaved stereo float samples.
///
/// Stops when playback would leave the last order (or after `max_seconds` for
/// songs that loop via position jumps). A short fade-out avoids end clicks.
pub fn render_module(module: &Module, sample_rate: u32, max_seconds: f64) -> Vec<f32> {
    let mut e = Engine::new(module.clone(), sample_rate);
    e.stop_at_end = true;
    e.play_song(0, 0);
    let max_frames = ((max_seconds.max(0.1)) * sample_rate as f64) as usize;
    let mut out: Vec<f32> = Vec::new();
    let mut buf = [0.0f32; 2 * 1024];
    while e.playing && out.len() / 2 < max_frames {
        e.render(&mut buf);
        let remaining = max_frames - out.len() / 2;
        let take = remaining.min(1024) * 2;
        out.extend_from_slice(&buf[..take]);
    }
    // Retain only stereo pairs.
    let mut frames = out.len() / 2;
    if frames == 0 {
        return vec![0.0; 2];
    }
    let fade_frames = (sample_rate as usize / 200).min(frames);
    for i in 0..fade_frames {
        let idx = frames - 1 - i;
        let g = i as f32 / fade_frames as f32;
        out[idx * 2] *= g;
        out[idx * 2 + 1] *= g;
    }
    let _ = &mut frames;
    out
}

#[cfg(test)]
mod tests;
