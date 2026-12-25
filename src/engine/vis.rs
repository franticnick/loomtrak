//! Visualizer ring-buffer tap fed by the audio engine.

use super::*;

/// Ring buffers feeding the oscilloscopes, spectrum analyzer and vectorscope.
///
/// All buffers share one write cursor (`pos`): channel taps are written by
/// `mix_frame` and the cursor advances after the stereo output is stored, so a
/// given index holds the same instant across every buffer.
#[derive(Clone)]
pub struct VisTap {
    pub(super) channels: Box<[[f32; VIS_LEN]; MAX_CHANNELS]>,
    pub left: Box<[f32; VIS_LEN]>,
    pub right: Box<[f32; VIS_LEN]>,
    /// Next write index (the oldest sample in every ring).
    pub pos: usize,
}

impl VisTap {
    pub fn new() -> Self {
        VisTap {
            channels: Box::new([[0.0; VIS_LEN]; MAX_CHANNELS]),
            left: Box::new([0.0; VIS_LEN]),
            right: Box::new([0.0; VIS_LEN]),
            pos: 0,
        }
    }

    pub fn clear(&mut self) {
        for ch in self.channels.iter_mut() {
            ch.fill(0.0);
        }
        self.left.fill(0.0);
        self.right.fill(0.0);
        self.pos = 0;
    }

    /// Copy ring contents in place without allocating new heap buffers.
    pub(super) fn copy_from(&mut self, src: &VisTap) {
        *self.channels = *src.channels;
        *self.left = *src.left;
        *self.right = *src.right;
        self.pos = src.pos;
    }

    /// Ring buffer of one channel's post-volume mono signal.
    pub fn channel(&self, ch: usize) -> &[f32; VIS_LEN] {
        &self.channels[ch.min(MAX_CHANNELS - 1)]
    }

    #[inline]
    pub(super) fn set_channel(&mut self, ch: usize, v: f32) {
        self.channels[ch][self.pos] = v;
    }

    #[inline]
    pub(super) fn push_output(&mut self, l: f32, r: f32) {
        self.left[self.pos] = l;
        self.right[self.pos] = r;
        self.pos = (self.pos + 1) & (VIS_LEN - 1);
    }

    /// Copy the most recent `out.len()` samples of a ring (oldest first).
    pub fn latest(ring: &[f32; VIS_LEN], pos: usize, out: &mut [f32]) {
        let n = out.len().min(VIS_LEN);
        let start = (pos + VIS_LEN - n) & (VIS_LEN - 1);
        for (k, o) in out.iter_mut().take(n).enumerate() {
            *o = ring[(start + k) & (VIS_LEN - 1)];
        }
    }
}

impl Default for VisTap {
    fn default() -> Self {
        Self::new()
    }
}

