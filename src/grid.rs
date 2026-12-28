//! GRID instruments: non-destructive vertical step-sequencer views over
//! ordinary pattern channels. Each GRID instrument covers a contiguous channel
//! span; one column maps to one channel. Time runs top-to-bottom like the
//! Pattern editor; steps are ordinary pattern cells, so playback, WAV rendering
//! and XM/MOD export work without any engine special-casing. Multiple GRID
//! instruments may coexist over non-overlapping spans, and attaching never
//! clears pattern data or rewrites channel groups/arranger lanes.

use crate::drumsynth::{self, DrumVoice, KITS, VOICE_COUNT};
use crate::model::*;

mod acid;
mod area;
mod kit;
mod steps;

pub use acid::*;
pub use area::*;
pub use kit::*;
pub(crate) use kit::{
    grid_layout, group_overlaps_instrument, install_grid, unique_instrument_group_name,
};
pub use steps::*;
pub(crate) use steps::{
    apply_grid_data, read_cell_grid_data, resolve_step_instrument, step_cell_mut,
};

#[cfg(test)]
mod tests;
