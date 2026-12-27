//! Wait-free triple-buffered telemetry shared from the audio thread to the UI.
//!
//! `render_scene_into` and `update_visuals` read live transport, meter, scope,
//! limiter, and visualizer state from a UI-owned shadow `Engine` updated via
//! [`TelemetryConsumer`], so the UI thread never holds `Mutex<Engine>` while
//! rasterizing frames or running the FFT spectrum analyzer.

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use crate::model::MAX_CHANNELS;

use super::{Engine, PlayMode, PreviewState, VisTap, SCOPE_LEN};

const DIRTY: u8 = 0x04;
const IDX_MASK: u8 = 0x03;

/// Single-producer, single-consumer wait-free triple buffer.
///
/// Ownership invariant: at every moment, `{producer_idx, consumer_idx,
/// state & IDX_MASK}` is a permutation of `{0, 1, 2}`. The producer only ever
/// accesses `slots[producer_idx]` and the consumer only ever accesses
/// `slots[consumer_idx]`; ownership of the middle slot transfers atomically
/// via `state.swap(..., AcqRel)`.
struct TripleBufferInner<T> {
    slots: [UnsafeCell<T>; 3],
    /// Bits `0..2`: middle slot index (`0..=2`). Bit `2`: dirty flag.
    state: AtomicU8,
}

// Safety: each slot index is exclusively owned by either the single producer
// or the single consumer (or parked idle in `state`), and swapping `state`
// with `AcqRel` establishes happens-before between writes and subsequent reads.
unsafe impl<T: Send> Send for TripleBufferInner<T> {}
unsafe impl<T: Send> Sync for TripleBufferInner<T> {}

pub(super) struct TbProducer<T> {
    inner: Arc<TripleBufferInner<T>>,
    back: u8,
}

pub(super) struct TbConsumer<T> {
    inner: Arc<TripleBufferInner<T>>,
    front: u8,
}

pub(super) fn triple_buffer<T: Clone + Send>(init: T) -> (TbProducer<T>, TbConsumer<T>) {
    let inner = Arc::new(TripleBufferInner {
        slots: [
            UnsafeCell::new(init.clone()),
            UnsafeCell::new(init.clone()),
            UnsafeCell::new(init),
        ],
        state: AtomicU8::new(1), // middle = 1, clean
    });
    (
        TbProducer {
            inner: Arc::clone(&inner),
            back: 0,
        },
        TbConsumer { inner, front: 2 },
    )
}

impl<T> TbProducer<T> {
    /// Write a new value into the exclusive back slot and publish it
    /// wait-free to the consumer.
    #[inline]
    pub(super) fn publish(&mut self, write: impl FnOnce(&mut T)) {
        // Safety: `self.back` is owned exclusively by this producer.
        unsafe {
            write(&mut *self.inner.slots[self.back as usize].get());
        }
        let prev = self.inner.state.swap(self.back | DIRTY, Ordering::AcqRel);
        self.back = prev & IDX_MASK;
    }
}

impl<T> TbConsumer<T> {
    /// Swap in the newest published value if one is available. Returns `true`
    /// when `self.get()` now points at a newly published snapshot.
    #[inline]
    pub(super) fn fetch(&mut self) -> bool {
        if self.inner.state.load(Ordering::Acquire) & DIRTY == 0 {
            return false;
        }
        let prev = self.inner.state.swap(self.front, Ordering::AcqRel);
        self.front = prev & IDX_MASK;
        true
    }

    #[inline]
    pub(super) fn get(&self) -> &T {
        // Safety: `self.front` is owned exclusively by this consumer.
        unsafe { &*self.inner.slots[self.front as usize].get() }
    }
}

/// Compact copy of live audio-thread state rendered by the UI.
#[derive(Clone)]
pub(super) struct AudioSnapshot {
    pub(super) mix_rate: u32,
    pub(super) playing: bool,
    pub(super) paused: bool,
    pub(super) mode: PlayMode,
    pub(super) queued_jam_order: Option<usize>,
    pub(super) jam_launch_seq: u32,
    pub(super) preview_grid_only: bool,
    pub(super) preview_grid_channels: Option<(usize, usize)>,
    pub(super) preview_channels: Option<(usize, usize)>,
    pub(super) loop_rows: Option<(usize, usize)>,
    pub(super) finished: bool,
    pub(super) song_pos: usize,
    pub(super) pattern_index: usize,
    pub(super) row: usize,
    pub(super) tick: u32,
    pub(super) speed: u32,
    pub(super) bpm: u32,
    pub(super) global_volume: u8,
    pub(super) swing: u8,
    pub(super) master_volume: u8,
    pub(super) channel_volume: [u8; MAX_CHANNELS],
    pub(super) channel_pan: [u8; MAX_CHANNELS],
    pub(super) channel_width: [u8; MAX_CHANNELS],
    pub(super) mute: [bool; MAX_CHANNELS],
    pub(super) solo: [bool; MAX_CHANNELS],
    pub(super) frames_left: f64,
    pub(super) elapsed_seconds: f64,
    pub(super) total_ticks: u64,
    pub(super) preview: Option<PreviewState>,
    pub(super) fx_preview_active: bool,
    pub(super) row_preview_active: bool,
    pub(super) sid_preview_active: bool,
    pub(super) acid_preview_active: bool,
    pub(super) raw_preview_active: bool,
    pub(super) ch_active: [bool; MAX_CHANNELS],
    pub(super) ch_note: [u8; MAX_CHANNELS],
    pub(super) ch_instrument: [u8; MAX_CHANNELS],
    pub(super) vu_l: [f32; MAX_CHANNELS],
    pub(super) vu_r: [f32; MAX_CHANNELS],
    pub(super) scope: [f32; SCOPE_LEN],
    pub(super) scope_pos: usize,
    pub(super) dsp_load: f32,
    pub(super) meter_peak: f32,
    pub(super) peak_display_db: f32,
    pub(super) limiter_enabled: bool,
    pub(super) limiter_ceiling: f32,
    pub(super) limiter_gain: f32,
    pub(super) limiter_hits: u64,
    pub(super) hard_clip_frames: u64,
    pub(super) limiter_hits_display: u64,
    pub(super) hard_clip_frames_display: u64,
}

impl AudioSnapshot {
    pub(super) fn from_engine(eng: &Engine) -> Self {
        let mut s = Self {
            mix_rate: eng.mix_rate,
            playing: eng.playing,
            paused: eng.paused,
            mode: eng.mode,
            queued_jam_order: eng.queued_jam_order,
            jam_launch_seq: eng.jam_launch_seq,
            preview_grid_only: eng.preview_grid_only,
            preview_grid_channels: eng.preview_grid_channels,
            preview_channels: eng.preview_channels,
            loop_rows: eng.loop_rows,
            finished: eng.finished,
            song_pos: eng.song_pos,
            pattern_index: eng.pattern_index,
            row: eng.row,
            tick: eng.tick,
            speed: eng.speed,
            bpm: eng.bpm,
            global_volume: eng.global_volume,
            swing: eng.swing,
            master_volume: eng.master_volume,
            channel_volume: eng.channel_volume,
            channel_pan: eng.channel_pan,
            channel_width: eng.channel_width,
            mute: eng.mute,
            solo: eng.solo,
            frames_left: eng.frames_left,
            elapsed_seconds: eng.elapsed_seconds,
            total_ticks: eng.total_ticks,
            preview: eng.preview,
            fx_preview_active: eng.fx_preview.is_some(),
            row_preview_active: eng.row_preview.is_some(),
            sid_preview_active: eng.sid_preview.is_some(),
            acid_preview_active: eng.acid_preview.is_some(),
            raw_preview_active: eng.raw_preview.is_some(),
            ch_active: [false; MAX_CHANNELS],
            ch_note: [0; MAX_CHANNELS],
            ch_instrument: [0; MAX_CHANNELS],
            vu_l: eng.vu_l,
            vu_r: eng.vu_r,
            scope: eng.scope,
            scope_pos: eng.scope_pos,
            dsp_load: eng.dsp_load,
            meter_peak: eng.meter_peak,
            peak_display_db: eng.peak_display_db,
            limiter_enabled: eng.limiter.enabled,
            limiter_ceiling: eng.limiter.ceiling,
            limiter_gain: eng.limiter.gain,
            limiter_hits: eng.limiter_hits,
            hard_clip_frames: eng.hard_clip_frames,
            limiter_hits_display: eng.limiter_hits_display,
            hard_clip_frames_display: eng.hard_clip_frames_display,
        };
        s.write_channels_from(eng);
        s
    }

    #[inline]
    pub(super) fn write_from(&mut self, eng: &Engine) {
        self.mix_rate = eng.mix_rate;
        self.playing = eng.playing;
        self.paused = eng.paused;
        self.mode = eng.mode;
        self.queued_jam_order = eng.queued_jam_order;
        self.jam_launch_seq = eng.jam_launch_seq;
        self.preview_grid_only = eng.preview_grid_only;
        self.preview_grid_channels = eng.preview_grid_channels;
        self.preview_channels = eng.preview_channels;
        self.loop_rows = eng.loop_rows;
        self.finished = eng.finished;
        self.song_pos = eng.song_pos;
        self.pattern_index = eng.pattern_index;
        self.row = eng.row;
        self.tick = eng.tick;
        self.speed = eng.speed;
        self.bpm = eng.bpm;
        self.global_volume = eng.global_volume;
        self.swing = eng.swing;
        self.master_volume = eng.master_volume;
        self.channel_volume = eng.channel_volume;
        self.channel_pan = eng.channel_pan;
        self.channel_width = eng.channel_width;
        self.mute = eng.mute;
        self.solo = eng.solo;
        self.frames_left = eng.frames_left;
        self.elapsed_seconds = eng.elapsed_seconds;
        self.total_ticks = eng.total_ticks;
        self.preview = eng.preview;
        self.fx_preview_active = eng.fx_preview.is_some();
        self.row_preview_active = eng.row_preview.is_some();
        self.sid_preview_active = eng.sid_preview.is_some();
        self.acid_preview_active = eng.acid_preview.is_some();
        self.write_channels_from(eng);
        self.vu_l = eng.vu_l;
        self.vu_r = eng.vu_r;
        self.scope = eng.scope;
        self.scope_pos = eng.scope_pos;
        self.dsp_load = eng.dsp_load;
        self.meter_peak = eng.meter_peak;
        self.peak_display_db = eng.peak_display_db;
        self.limiter_enabled = eng.limiter.enabled;
        self.limiter_ceiling = eng.limiter.ceiling;
        self.limiter_gain = eng.limiter.gain;
        self.limiter_hits = eng.limiter_hits;
        self.hard_clip_frames = eng.hard_clip_frames;
        self.limiter_hits_display = eng.limiter_hits_display;
        self.hard_clip_frames_display = eng.hard_clip_frames_display;
    }

    #[inline]
    fn write_channels_from(&mut self, eng: &Engine) {
        for i in 0..MAX_CHANNELS {
            let ch = &eng.channels[i];
            self.ch_active[i] = ch.active;
            self.ch_note[i] = ch.note;
            self.ch_instrument[i] = ch.instrument;
        }
    }
}

pub(super) struct TelemetryProducer {
    snap_tx: TbProducer<AudioSnapshot>,
    vis_tx: TbProducer<VisTap>,
    vis_wanted: Arc<AtomicBool>,
    consumer_slot: Mutex<Option<TelemetryConsumer>>,
}

/// UI-owned consumer handle for reading live audio state without locking
/// `Mutex<Engine>`.
pub struct TelemetryConsumer {
    snap_rx: TbConsumer<AudioSnapshot>,
    vis_rx: TbConsumer<VisTap>,
    vis_wanted: Arc<AtomicBool>,
}

impl TelemetryProducer {
    /// Whether the UI is showing the visualizer and wants the ring buffers.
    #[inline]
    pub(super) fn vis_wanted(&self) -> bool {
        self.vis_wanted.load(Ordering::Relaxed)
    }

    pub(super) fn new(eng: &Engine) -> Self {
        let init_snap = AudioSnapshot::from_engine(eng);
        let (snap_tx, snap_rx) = triple_buffer(init_snap);
        let (vis_tx, vis_rx) = triple_buffer(VisTap::new());
        // Visualizer rings start out recorded; the UI consumer turns this off
        // as soon as the visualizer and deck spectrum are both hidden.
        let vis_wanted = Arc::new(AtomicBool::new(true));
        let consumer = TelemetryConsumer {
            snap_rx,
            vis_rx,
            vis_wanted: Arc::clone(&vis_wanted),
        };
        Self {
            snap_tx,
            vis_tx,
            vis_wanted,
            consumer_slot: Mutex::new(Some(consumer)),
        }
    }

    pub(super) fn take_consumer(&self) -> Option<TelemetryConsumer> {
        self.consumer_slot
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
    }

    #[inline]
    pub(super) fn publish(&mut self, eng: &Engine) {
        self.snap_tx.publish(|s| s.write_from(eng));
        if self.vis_wanted.load(Ordering::Relaxed) {
            self.vis_tx.publish(|v| v.copy_from(&eng.vis));
        }
    }
}

impl TelemetryConsumer {
    /// Tell the audio thread whether to publish full 278 KB visualizer ring
    /// buffers (enabled only when the Visualizer tab or deck spectrum is shown).
    #[inline]
    pub fn set_vis_wanted(&self, wanted: bool) {
        self.vis_wanted.store(wanted, Ordering::Relaxed);
    }

    /// Pull the newest audio snapshot (and visualizer tap, if updated) into a
    /// UI-owned shadow [`Engine`] without acquiring `Mutex<Engine>`.
    pub fn apply_to(&mut self, shadow: &mut Engine) -> bool {
        let snap_updated = self.snap_rx.fetch();
        if snap_updated {
            shadow.apply_snapshot(self.snap_rx.get());
        }
        let vis_updated = self.vis_rx.fetch();
        if vis_updated {
            shadow.vis.copy_from(self.vis_rx.get());
        }
        snap_updated || vis_updated
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn triple_buffer_transfers_latest_values_across_threads() {
        let (mut tx, mut rx) = triple_buffer(0u64);
        assert!(!rx.fetch());
        assert_eq!(*rx.get(), 0);

        let producer = thread::spawn(move || {
            for i in 1..=10_000u64 {
                tx.publish(|v| *v = i);
            }
        });
        let mut last = 0u64;
        while last < 10_000 {
            if rx.fetch() {
                let v = *rx.get();
                assert!(v >= last, "values must be monotonic: {v} < {last}");
                last = v;
            }
        }
        producer.join().unwrap();
        assert_eq!(last, 10_000);
    }
}
