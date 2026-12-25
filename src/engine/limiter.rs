//! Lookahead peak limiter for the master output bus.

use super::*;


/// Transparent stereo-linked lookahead peak limiter.
///
/// The old waveshaping soft limiter started compressing every sample above
/// 0.8, which coloured ordinary multi-channel tracker sums. This limiter
/// leaves anything below its ceiling bit-exact and only lowers gain
/// smoothly (over the lookahead window) when a peak would exceed the ceiling,
/// then recovers with a short exponential release. Audio is delayed by the
/// lookahead window (about 2 ms), which is inaudible for tracker playback.
pub(super) struct LookaheadLimiter {
    pub(super) delay_l: Vec<f32>,
    pub(super) delay_r: Vec<f32>,
    /// Monotonic deque of `(sample_index, desired_gain)` for O(1) amortized
    /// sliding-window minimum over the upcoming lookahead window.
    pub(super) min_deque: VecDeque<(usize, f32)>,
    pub(super) sample_index: usize,
    pub(super) delay_pos: usize,
    pub(super) gain: f32,
    pub(super) attack_step: f32,
    pub(super) release_coeff: f32,
    pub(super) lookahead: usize,
    pub(super) enabled: bool,
    pub(super) ceiling: f32,
}

impl LookaheadLimiter {
    pub(super) fn new(sample_rate: u32) -> Self {
        let mut limiter = Self {
            delay_l: Vec::new(),
            delay_r: Vec::new(),
            min_deque: VecDeque::new(),
            sample_index: 0,
            delay_pos: 0,
            gain: 1.0,
            attack_step: 1.0,
            release_coeff: 0.0,
            lookahead: 1,
            enabled: true,
            ceiling: LIMITER_CEILING,
        };
        limiter.configure(sample_rate);
        limiter
    }

    pub(super) fn configure(&mut self, sample_rate: u32) {
        let rate = sample_rate.max(8000);
        let lookahead = ((rate as f32 * LIMITER_LOOKAHEAD_SECS).round() as usize).max(8);
        self.lookahead = lookahead;
        self.delay_l = vec![0.0; lookahead];
        self.delay_r = vec![0.0; lookahead];
        self.min_deque = VecDeque::with_capacity(lookahead + 2);
        self.attack_step = 1.0 / lookahead as f32;
        self.release_coeff = 1.0 - (-1.0 / (LIMITER_RELEASE_SECS * rate as f32)).exp();
        self.reset();
    }

    pub(super) fn reset(&mut self) {
        self.delay_l.fill(0.0);
        self.delay_r.fill(0.0);
        self.min_deque.clear();
        self.sample_index = 0;
        self.delay_pos = 0;
        self.gain = 1.0;
    }

    #[inline]
    pub(super) fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let l = if l.is_finite() { l } else { 0.0 };
        let r = if r.is_finite() { r } else { 0.0 };
        if !self.enabled {
            self.gain = 1.0;
            return (l.clamp(-1.0, 1.0), r.clamp(-1.0, 1.0));
        }
        let peak = l.abs().max(r.abs());
        let desired = if peak > self.ceiling {
            self.ceiling / peak
        } else {
            1.0
        };
        let window_len = self.lookahead + 1;
        let idx = self.sample_index;
        self.sample_index = self.sample_index.wrapping_add(1);
        // Handle the theoretical usize wrap safely.
        if self.sample_index == 0 {
            self.min_deque.clear();
        }
        while let Some(&(front_idx, _)) = self.min_deque.front() {
            if idx.wrapping_sub(front_idx) >= window_len {
                self.min_deque.pop_front();
            } else {
                break;
            }
        }
        if desired < 1.0 {
            while let Some(&(_, back_gain)) = self.min_deque.back() {
                if back_gain >= desired {
                    self.min_deque.pop_back();
                } else {
                    break;
                }
            }
            self.min_deque.push_back((idx, desired));
        }
        let min_gain = self.min_deque.front().map(|&(_, g)| g).unwrap_or(1.0);
        if min_gain < self.gain {
            self.gain = (self.gain - self.attack_step).max(min_gain);
        } else if min_gain > self.gain {
            self.gain += (min_gain - self.gain) * self.release_coeff;
            if self.gain > min_gain {
                self.gain = min_gain;
            }
        }
        let out_l = self.delay_l[self.delay_pos] * self.gain;
        let out_r = self.delay_r[self.delay_pos] * self.gain;
        self.delay_l[self.delay_pos] = l;
        self.delay_r[self.delay_pos] = r;
        self.delay_pos = (self.delay_pos + 1) % self.delay_l.len();
        (
            out_l.clamp(-self.ceiling, self.ceiling),
            out_r.clamp(-self.ceiling, self.ceiling),
        )
    }
}

