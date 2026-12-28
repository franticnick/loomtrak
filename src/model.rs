//! Core tracker data model: modules, patterns, cells, instruments and samples.
//!
//! The representation mirrors the XM file format closely so that loading and
//! saving is lossless for the features FastTracker II supports. Sample data is
//! held as mono or interleaved stereo `f32` in the range [-1.0, 1.0].

mod cell;
mod instrument;
mod mixer;
mod module;
mod patch;
mod sample;
mod scale;

pub use cell::*;
pub use instrument::*;
pub use mixer::*;
pub use module::*;
pub use patch::*;
pub use sample::*;
pub use scale::*;

pub const MAX_CHANNELS: usize = 32;
pub const MAX_PATTERNS: usize = 256;
pub const MAX_ORDERS: usize = 256;
pub const MAX_INSTRUMENTS: usize = 128;
pub const MAX_CHANNEL_GROUPS: usize = 32;
pub const MAX_INSTRUMENT_GROUPS: usize = 32;
pub const MAX_GROUP_NAME_CHARS: usize = 20;
/// Fixed number of shared FX send buses (0 = Delay, 1 = Reverb).
pub const MAX_SEND_BUSES: usize = 2;
/// Fixed number of assignable macro controls.
pub const MAX_MACROS: usize = 8;
/// Automatable per-channel parameters.
pub const MAX_AUTOMATION_LANES: usize = 64;
pub const MAX_AUTOMATION_POINTS: usize = 256;
/// Maximum stored MIDI CC -> parameter mappings per song.
pub const MAX_MIDI_MAPPINGS: usize = 64;
/// `ChannelDucking::source` value meaning "no sidechain source".
pub const DUCK_OFF: u8 = 0xFF;
/// Default channel low-pass filter cutoff (100 = fully open / bypass).
pub const DEFAULT_CHANNEL_FILTER: u8 = 100;
/// Default sidechain release time in milliseconds.
pub const DEFAULT_DUCK_RELEASE_MS: u16 = 150;
pub const MAX_ENVELOPE_POINTS: usize = 12;
pub const MAX_SAMPLES_PER_INSTRUMENT: usize = 16;
pub const DEFAULT_ROWS: usize = 64;
pub const MAX_ROWS: usize = 1024;
pub const MIN_BPM: u16 = 32;
pub const MAX_BPM: u16 = 255;
pub const MAX_SPEED: u16 = 31;

/// XM pattern note value for "note off" / key off.
pub const NOTE_OFF: u8 = 97;
/// Default note written by GRID steps (C-4).
pub const DEFAULT_GRID_NOTE: u8 = 49;
/// Maximum sample frames written by XM/MOD exports (FT2's 16-bit sample
/// limit). LoomTrak's internal samples and `.loomtrak` projects are not
/// limited; only these legacy formats truncate on export.
pub const EXPORT_MAX_SAMPLE_FRAMES: usize = 65535 * 2;

#[cfg(test)]
mod tests;
