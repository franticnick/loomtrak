//! Sample storage (shared PCM buffers, loop types, rate mapping) and Sample.

use std::sync::Arc;

/// Sample rate XM's C-4 plays at with relative note 0 and finetune 0.
pub const BASE_SAMPLE_RATE: u32 = 8363;

/// Convert a sample's playback rate for the middle C (S3M C2Spd, IT C5Speed,
/// an imported audio file's sample rate) into an XM relative note and finetune
/// (128 finetune units per semitone), so the sample keeps its original pitch.
pub fn rate_to_relnote(hz: u32) -> (i8, i8) {
    let hz = if hz == 0 { BASE_SAMPLE_RATE } else { hz };
    let semis = 12.0 * (hz as f64 / BASE_SAMPLE_RATE as f64).log2();
    let rel = semis.round();
    let fine = ((semis - rel) * 128.0).round().clamp(-128.0, 127.0);
    (rel.clamp(-96.0, 95.0) as i8, fine as i8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LoopType {
    #[default]
    None,
    Forward,
    PingPong,
}

impl LoopType {
    pub fn label(&self) -> &'static str {
        match self {
            LoopType::None => "OFF",
            LoopType::Forward => "FWD",
            LoopType::PingPong => "PING",
        }
    }
}

/// Backing storage for sample PCM.
///
/// [`Storage::InterleavedStereo`] holds frames as `[L, R, L, R, ...]`.
#[derive(Clone, Debug)]
pub enum Storage {
    /// Mono frames in [-1.0, 1.0].
    Mono(Arc<[f32]>),
    /// Interleaved stereo frames `[L, R, ...]` in [-1.0, 1.0].
    InterleavedStereo(Arc<[f32]>),
}

/// Sample PCM shared between module snapshots (undo history, the UI's render
/// shadow, offline renders) so cloning a [`Module`] never copies audio data.
/// Mutating a buffer that is still shared elsewhere copies it first
/// (copy-on-write), so a snapshot always keeps the audio it was taken with.
#[derive(Clone, Debug)]
pub struct Pcm(Storage);

impl Default for Pcm {
    fn default() -> Self {
        Pcm(Storage::Mono(Arc::from(Vec::new().into_boxed_slice())))
    }
}

impl Pcm {
    pub fn from_vec(data: Vec<f32>) -> Self {
        Pcm(Storage::Mono(Arc::from(data)))
    }

    /// Build interleaved stereo PCM; an odd trailing float is dropped.
    pub fn from_interleaved_stereo(mut data: Vec<f32>) -> Self {
        if data.len() % 2 != 0 {
            data.pop();
        }
        Pcm(Storage::InterleavedStereo(Arc::from(data)))
    }

    #[inline]
    pub fn storage(&self) -> &Storage {
        &self.0
    }

    #[inline]
    pub fn is_stereo(&self) -> bool {
        matches!(self.0, Storage::InterleavedStereo(_))
    }

    #[inline]
    pub fn is_mono(&self) -> bool {
        !self.is_stereo()
    }

    #[inline]
    pub fn channels(&self) -> usize {
        if self.is_stereo() {
            2
        } else {
            1
        }
    }

    /// Number of sample frames (stereo frames hold two floats).
    #[inline]
    pub fn frames(&self) -> usize {
        match &self.0 {
            Storage::Mono(a) => a.len(),
            Storage::InterleavedStereo(a) => a.len() / 2,
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.frames() == 0
    }

    #[inline]
    fn arc(&self) -> &Arc<[f32]> {
        match &self.0 {
            Storage::Mono(a) | Storage::InterleavedStereo(a) => a,
        }
    }

    #[inline]
    fn arc_mut(&mut self) -> &mut Arc<[f32]> {
        match &mut self.0 {
            Storage::Mono(a) | Storage::InterleavedStereo(a) => a,
        }
    }

    /// Raw backing floats: mono frames, or interleaved stereo `[L, R, ...]`.
    #[inline]
    pub fn raw(&self) -> &[f32] {
        self.arc()
    }

    /// Copy-on-write mutable raw backing floats.
    #[inline]
    pub fn raw_mut(&mut self) -> &mut [f32] {
        Arc::make_mut(self.arc_mut())
    }

    #[inline]
    pub fn mono_slice(&self) -> Option<&[f32]> {
        match &self.0 {
            Storage::Mono(a) => Some(a),
            Storage::InterleavedStereo(_) => None,
        }
    }

    #[inline]
    pub fn stereo_slice(&self) -> Option<&[f32]> {
        match &self.0 {
            Storage::InterleavedStereo(a) => Some(a),
            Storage::Mono(_) => None,
        }
    }

    /// Average a stereo buffer down to mono frames (mono buffers clone).
    pub fn to_mono_vec(&self) -> Vec<f32> {
        match &self.0 {
            Storage::Mono(a) => a.to_vec(),
            Storage::InterleavedStereo(a) => {
                a.chunks_exact(2).map(|f| (f[0] + f[1]) * 0.5).collect()
            }
        }
    }

    /// Interleaved stereo frames; mono buffers duplicate each frame to L/R.
    pub fn to_interleaved_stereo_vec(&self) -> Vec<f32> {
        match &self.0 {
            Storage::InterleavedStereo(a) => a.to_vec(),
            Storage::Mono(a) => {
                let mut out = Vec::with_capacity(a.len() * 2);
                for &v in a.iter() {
                    out.push(v);
                    out.push(v);
                }
                out
            }
        }
    }

    /// Permanently downmix stereo PCM to mono. Returns false for mono PCM.
    pub fn downmix_to_mono(&mut self) -> bool {
        if !self.is_stereo() {
            return false;
        }
        *self = Pcm::from_vec(self.to_mono_vec());
        true
    }

    /// Swap L/R channels in place. Returns false for mono PCM.
    pub fn swap_channels(&mut self) -> bool {
        if !self.is_stereo() {
            return false;
        }
        for frame in self.raw_mut().chunks_exact_mut(2) {
            frame.swap(0, 1);
        }
        true
    }

    /// Encode stereo L/R into Mid/Side stored as `L=Mid, R=Side`.
    pub fn ms_encode(&mut self) -> bool {
        if !self.is_stereo() {
            return false;
        }
        for frame in self.raw_mut().chunks_exact_mut(2) {
            let (l, r) = (frame[0], frame[1]);
            frame[0] = (l + r) * 0.5;
            frame[1] = (l - r) * 0.5;
        }
        true
    }

    /// Decode Mid/Side stored as `L=Mid, R=Side` back to L/R.
    pub fn ms_decode(&mut self) -> bool {
        if !self.is_stereo() {
            return false;
        }
        for frame in self.raw_mut().chunks_exact_mut(2) {
            let (m, s) = (frame[0], frame[1]);
            frame[0] = (m + s).clamp(-1.0, 1.0);
            frame[1] = (m - s).clamp(-1.0, 1.0);
        }
        true
    }

    /// Decode to L/R, scale the side signal by `factor`, and re-encode.
    pub fn scale_side(&mut self, factor: f32) -> bool {
        if !self.is_stereo() {
            return false;
        }
        for frame in self.raw_mut().chunks_exact_mut(2) {
            let (l, r) = (frame[0], frame[1]);
            let mid = (l + r) * 0.5;
            let side = (l - r) * 0.5 * factor;
            frame[0] = (mid + side).clamp(-1.0, 1.0);
            frame[1] = (mid - side).clamp(-1.0, 1.0);
        }
        true
    }

    /// Return a scaled copy preserving mono/stereo storage.
    pub fn scaled(&self, gain: f32) -> Pcm {
        let data: Vec<f32> = self.raw().iter().map(|v| v * gain).collect();
        match &self.0 {
            Storage::Mono(_) => Pcm::from_vec(data),
            Storage::InterleavedStereo(_) => Pcm::from_interleaved_stereo(data),
        }
    }

    /// Largest absolute sample across all channels.
    pub fn peak(&self) -> f32 {
        self.raw().iter().fold(0.0f32, |a, b| a.max(b.abs()))
    }

    /// Per-channel peak as `(left, right)`; mono returns the same value twice.
    pub fn peak_lr(&self) -> (f32, f32) {
        match &self.0 {
            Storage::Mono(a) => {
                let p = a.iter().fold(0.0f32, |acc, b| acc.max(b.abs()));
                (p, p)
            }
            Storage::InterleavedStereo(a) => {
                let (mut l, mut r) = (0.0f32, 0.0f32);
                for f in a.chunks_exact(2) {
                    l = l.max(f[0].abs());
                    r = r.max(f[1].abs());
                }
                (l, r)
            }
        }
    }

    /// Replace non-finite floats with silence (only copies on write if needed).
    pub fn sanitize_finite(&mut self) {
        if self.raw().iter().any(|v| !v.is_finite()) {
            for v in self.raw_mut() {
                if !v.is_finite() {
                    *v = 0.0;
                }
            }
        }
    }

    /// Heap bytes held by this buffer.
    pub fn heap_bytes(&self) -> usize {
        self.arc().len() * std::mem::size_of::<f32>()
    }

    /// True when another module snapshot still shares this buffer.
    #[inline]
    pub fn is_shared(&self) -> bool {
        Arc::strong_count(self.arc()) > 1
    }

    #[inline]
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(self.arc())
    }

    /// Identity of the underlying allocation (for shared-memory accounting).
    #[inline]
    pub fn ptr_id(&self) -> usize {
        Arc::as_ptr(self.arc()) as *const u8 as usize
    }

    #[inline]
    pub fn ptr_eq(&self, other: &Pcm) -> bool {
        match (&self.0, &other.0) {
            (Storage::Mono(a), Storage::Mono(b))
            | (Storage::InterleavedStereo(a), Storage::InterleavedStereo(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Keep the first `frames` frames. Rebuilds the buffer, so only use this
    /// for one-off edits (loading, crop), never per rendered frame.
    pub fn truncate(&mut self, frames: usize) {
        let cur = self.frames();
        if frames >= cur {
            return;
        }
        *self = match &self.0 {
            Storage::Mono(a) => Pcm::from_vec(a[..frames].to_vec()),
            Storage::InterleavedStereo(a) => Pcm::from_interleaved_stereo(a[..frames * 2].to_vec()),
        };
    }

    /// Reverse frames in place, keeping each stereo frame's L/R pairing.
    pub fn reverse(&mut self) {
        let frames = self.frames();
        if frames <= 1 {
            return;
        }
        match &mut self.0 {
            Storage::Mono(a) => Arc::make_mut(a).reverse(),
            Storage::InterleavedStereo(a) => {
                let data = Arc::make_mut(a);
                for i in 0..frames / 2 {
                    let j = frames - 1 - i;
                    data.swap(i * 2, j * 2);
                    data.swap(i * 2 + 1, j * 2 + 1);
                }
            }
        }
    }

    /// Keep the half-open frame range `start..end` (clamped).
    pub fn crop(&mut self, start: usize, end: usize) {
        let frames = self.frames();
        let start = start.min(frames);
        let end = end.clamp(start, frames);
        if start == 0 && end == frames {
            return;
        }
        *self = match &self.0 {
            Storage::Mono(a) => Pcm::from_vec(a[start..end].to_vec()),
            Storage::InterleavedStereo(a) => {
                Pcm::from_interleaved_stereo(a[start * 2..end * 2].to_vec())
            }
        };
    }

    /// Zero the half-open frame range `start..end`.
    pub fn zero_range(&mut self, start: usize, end: usize) {
        let frames = self.frames();
        let start = start.min(frames);
        let end = end.clamp(start, frames);
        if start >= end {
            return;
        }
        let ch = self.channels();
        self.raw_mut()[start * ch..end * ch].fill(0.0);
    }

    /// Apply a linear fade to the half-open frame range `start..end`.
    pub fn fade_range(&mut self, start: usize, end: usize, fade_in: bool) {
        let frames = self.frames();
        let start = start.min(frames);
        let end = end.clamp(start, frames);
        let n = end - start;
        if n == 0 {
            return;
        }
        let ch = self.channels();
        let raw = self.raw_mut();
        for i in 0..n {
            let g = i as f32 / n as f32;
            let g = if fade_in { g } else { 1.0 - g };
            for c in 0..ch {
                raw[(start + i) * ch + c] *= g;
            }
        }
    }
}

impl From<Vec<f32>> for Pcm {
    fn from(data: Vec<f32>) -> Self {
        Pcm::from_vec(data)
    }
}

impl FromIterator<f32> for Pcm {
    fn from_iter<I: IntoIterator<Item = f32>>(iter: I) -> Self {
        Pcm::from_vec(iter.into_iter().collect())
    }
}

impl PartialEq for Pcm {
    fn eq(&self, other: &Self) -> bool {
        // Snapshots of the same buffer are equal without a sample compare.
        match (&self.0, &other.0) {
            (Storage::Mono(a), Storage::Mono(b))
            | (Storage::InterleavedStereo(a), Storage::InterleavedStereo(b)) => {
                Arc::ptr_eq(a, b) || **a == **b
            }
            _ => false,
        }
    }
}

impl Eq for Pcm {}

#[derive(Clone, Debug)]
pub struct Sample {
    pub name: String,
    /// Mono or interleaved stereo PCM in [-1.0, 1.0], shared with module
    /// snapshots (see [`Pcm`]).
    pub data: Pcm,
    /// Default volume 0..=64.
    pub volume: u8,
    /// Finetune -128..=127 (16 units = 1/8 semitone).
    pub finetune: i8,
    /// Panning 0..=255 (128 = center).
    pub panning: u8,
    /// Relative note in semitones.
    pub rel_note: i8,
    /// Loop start in frames.
    pub loop_start: u32,
    /// Loop length in frames.
    pub loop_length: u32,
    pub loop_type: LoopType,
    /// Preferred storage bit depth when saving XM (8 or 16).
    pub bits: u8,
    /// Sound Lab generator recipe for Synth/Drum/FX samples (`.loomtrak`
    /// only). XM/MOD exports bake plain PCM and lose this metadata; old
    /// projects and imported/audio samples leave it `None`.
    pub generator: Option<Box<crate::synth::SoundParams>>,
}

impl Default for Sample {
    fn default() -> Self {
        Sample {
            name: String::new(),
            data: Pcm::default(),
            volume: 64,
            finetune: 0,
            panning: 128,
            rel_note: 0,
            loop_start: 0,
            loop_length: 0,
            loop_type: LoopType::None,
            bits: 16,
            generator: None,
        }
    }
}

impl Sample {
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Number of sample frames.
    pub fn frames(&self) -> usize {
        self.data.frames()
    }

    #[inline]
    pub fn is_stereo(&self) -> bool {
        self.data.is_stereo()
    }

    #[inline]
    pub fn channels(&self) -> usize {
        self.data.channels()
    }

    /// Loop end in frames (clamped).
    pub fn loop_end(&self) -> usize {
        let start = self.loop_start as usize;
        let len = self.loop_length as usize;
        match self.loop_type {
            LoopType::None => 0,
            _ => start.saturating_add(len).min(self.frames()),
        }
    }

    /// True when loop parameters describe a usable loop.
    pub fn has_valid_loop(&self) -> bool {
        let frames = self.frames();
        self.loop_type != LoopType::None
            && self.loop_length >= 2
            && (self.loop_start as usize) < frames
            && (self.loop_start as usize + self.loop_length as usize) <= frames
    }

    /// Default panning as a normalized 0..1 value.
    pub fn pan_norm(&self) -> f32 {
        self.panning as f32 / 255.0
    }
}
