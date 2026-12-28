//! Deterministic offline mix/arrangement analysis for AI Assist and MCP.
//!
//! Everything here renders the song offline through the real engine with a
//! [`MixSnapshot`] and returns JSON-ready facts: loudness (BS.1770-style
//! K-weighted LUFS), true peak, stereo image, spectral balance, masking
//! between channel stems, clipping/limiter activity, arrangement energy and a
//! deterministic feedback rule set. No randomness, wall-clock time or live
//! device state is involved.

mod dsp;
mod feedback;
mod report;

pub(crate) use dsp::spectrum;
pub use dsp::{AnalysisOpts, BANDS};
pub use report::*;

#[cfg(test)]
mod tests;
