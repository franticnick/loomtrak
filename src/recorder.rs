//! Audio input capture (microphone / line-in / wave) using CPAL.
//!
//! [`Recorder`] owns one input stream for the audio-record dialog. The stream
//! always feeds live peak meters; samples are appended to an in-memory buffer
//! only while recording is armed. Capturing keeps the first two device
//! channels as interleaved stereo, or the single channel as mono.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::model::Sample;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, SampleFormat, SizedSample, Stream, StreamConfig, SupportedStreamConfig,
    SupportedStreamConfigRange,
};

/// Input sample rate preferred when a device offers a choice.
const PREFERRED_RATE: u32 = 48_000;

/// One input device offered by the record dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputDevice {
    pub name: String,
    /// The host opens this device when no other is chosen.
    pub is_default: bool,
}

/// What the open input stream was configured with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureInfo {
    pub device_name: String,
    pub sample_rate: u32,
    /// Channels configured on the device (may exceed the two we capture).
    pub channels: u16,
    /// Channels stored in the capture buffer: 1 (mono) or 2 (interleaved
    /// stereo, taking the device's first two channels).
    pub capture_channels: u16,
    pub format: SampleFormat,
}

impl CaptureInfo {
    pub fn channel_label(&self) -> &'static str {
        if self.capture_channels == 2 {
            "stereo"
        } else {
            "mono"
        }
    }

    pub fn label(&self) -> String {
        format!(
            "{} @ {} Hz  {}",
            self.device_name,
            self.sample_rate,
            self.channel_label()
        )
    }
}

/// PCM captured between [`Recorder::start`] and [`Recorder::stop`].
#[derive(Clone, Debug, PartialEq)]
pub struct CapturedAudio {
    /// Mono samples or interleaved `[L, R, ...]` stereo samples in `-1..=1`.
    pub samples: Vec<f32>,
    /// 1 for mono, 2 for interleaved stereo.
    pub channels: u16,
    pub sample_rate: u32,
}

impl CapturedAudio {
    pub fn frames(&self) -> usize {
        let ch = self.channels.max(1) as usize;
        self.samples.len() / ch
    }

    pub fn seconds(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.frames() as f64 / self.sample_rate as f64
        }
    }
}

/// State shared between the UI thread and the real-time capture callback.
struct Shared {
    active: AtomicBool,
    buffer: Mutex<Vec<f32>>,
    /// Frames appended to the current take (read lock-free by the UI timer).
    frames: AtomicU64,
    peak_l: AtomicU32,
    peak_r: AtomicU32,
    error: Mutex<Option<String>>,
}

impl Shared {
    fn new() -> Self {
        Self {
            active: AtomicBool::new(false),
            buffer: Mutex::new(Vec::new()),
            frames: AtomicU64::new(0),
            peak_l: AtomicU32::new(0),
            peak_r: AtomicU32::new(0),
            error: Mutex::new(None),
        }
    }

    fn set_error(&self, message: &str) {
        self.active.store(false, Ordering::Release);
        let mut error = self.error.lock().unwrap_or_else(|p| p.into_inner());
        error.get_or_insert_with(|| message.to_string());
    }

    fn peaks(&self) -> (f32, f32) {
        (
            f32::from_bits(self.peak_l.load(Ordering::Relaxed)),
            f32::from_bits(self.peak_r.load(Ordering::Relaxed)),
        )
    }
}

/// Open input stream with recording control and live metering.
pub struct Recorder {
    _stream: Stream,
    shared: Arc<Shared>,
    info: CaptureInfo,
}

impl Recorder {
    /// Open the system default input (`None`) or a named input device.
    pub fn open(device_name: Option<&str>) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = match device_name {
            Some(want) => find_input_device(&host, want).map_err(|e| e.to_string())?,
            None => host
                .default_input_device()
                .ok_or_else(|| "no default audio input device".to_string())?,
        };
        let name = input_device_name(&device);
        let shared = Arc::new(Shared::new());
        let mut failures: Vec<String> = Vec::new();

        // The device's own default configuration first.
        if let Ok(supported) = device.default_input_config() {
            if let Some((stream, info)) = try_supported(&device, &supported, &shared, &mut failures)
            {
                return Ok(Self {
                    _stream: stream,
                    shared,
                    info,
                });
            }
        }

        // Fall back to every advertised configuration, float and stereo first,
        // then the rate nearest 48 kHz.
        let mut ranges: Vec<SupportedStreamConfigRange> = device
            .supported_input_configs()
            .map(Iterator::collect)
            .unwrap_or_default();
        ranges.sort_by_key(|range| {
            let rate = choose_rate(range);
            (
                format_rank(range.sample_format()),
                channel_choice(range) != 2,
                rate.abs_diff(PREFERRED_RATE),
                channel_choice(range),
            )
        });
        for range in ranges {
            let rate = choose_rate(&range);
            for channels in [channel_choice(&range), range.channels()] {
                let supported = SupportedStreamConfig::new(
                    channels,
                    rate,
                    *range.buffer_size(),
                    range.sample_format(),
                );
                if let Some((stream, info)) =
                    try_supported(&device, &supported, &shared, &mut failures)
                {
                    return Ok(Self {
                        _stream: stream,
                        shared,
                        info,
                    });
                }
                if channels == channel_choice(&range) && range.channels() <= 2 {
                    break;
                }
            }
        }
        let detail = if failures.is_empty() {
            "no input configurations reported".to_string()
        } else {
            failures.join("; ")
        };
        Err(format!(
            "no usable input configuration for {name}: {detail}"
        ))
    }

    pub fn info(&self) -> &CaptureInfo {
        &self.info
    }

    pub fn is_recording(&self) -> bool {
        self.shared.active.load(Ordering::Acquire)
    }

    /// Arm recording: clears the previous take and starts appending samples.
    pub fn start(&self) -> Result<(), String> {
        if let Some(err) = self
            .shared
            .error
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
        {
            return Err(err);
        }
        self.shared.active.store(false, Ordering::Release);
        {
            let mut buf = self.shared.buffer.lock().unwrap_or_else(|p| p.into_inner());
            buf.clear();
            let want =
                self.info.sample_rate as usize * self.info.capture_channels.max(1) as usize * 4;
            if buf.capacity() < want {
                let missing = want - buf.len();
                buf.reserve(missing);
            }
        }
        self.shared.frames.store(0, Ordering::Relaxed);
        self.shared.peak_l.store(0, Ordering::Relaxed);
        self.shared.peak_r.store(0, Ordering::Relaxed);
        self.shared.active.store(true, Ordering::Release);
        Ok(())
    }

    /// Disarm and return the captured take, or `None` when nothing was
    /// recorded.
    pub fn stop(&self) -> Option<CapturedAudio> {
        self.shared.active.store(false, Ordering::Release);
        let mut buf = self.shared.buffer.lock().unwrap_or_else(|p| p.into_inner());
        let samples = std::mem::take(&mut *buf);
        if samples.is_empty() {
            return None;
        }
        Some(CapturedAudio {
            samples,
            channels: self.info.capture_channels,
            sample_rate: self.info.sample_rate,
        })
    }

    /// Stop recording and discard any captured audio.
    pub fn cancel(&self) {
        self.shared.active.store(false, Ordering::Release);
        let mut buf = self.shared.buffer.lock().unwrap_or_else(|p| p.into_inner());
        buf.clear();
        buf.shrink_to_fit();
    }

    /// Captured frames so far (0 when idle). Lock-free so the UI never blocks
    /// on the capture callback's buffer mutex.
    pub fn frames(&self) -> usize {
        self.shared.frames.load(Ordering::Relaxed) as usize
    }

    pub fn seconds(&self) -> f64 {
        if self.info.sample_rate == 0 {
            0.0
        } else {
            self.frames() as f64 / self.info.sample_rate as f64
        }
    }

    /// Instantaneous input peaks `(left, right)` across the last callback.
    pub fn peaks(&self) -> (f32, f32) {
        let (l, r) = self.shared.peaks();
        if self.info.capture_channels == 1 {
            (l, l)
        } else {
            (l, r)
        }
    }

    /// First stream error reported by the backend, once.
    pub fn take_error(&self) -> Option<String> {
        self.shared
            .error
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
    }
}

/// Convert a captured take into a normal tracker sample, folding the input
/// sample rate into relative note/finetune through the WAV import helpers so
/// it plays at the recorded speed and pitch at C-4.
pub fn captured_to_sample(audio: &CapturedAudio, name: &str) -> Sample {
    if audio.channels == 2 {
        crate::wav::sample_from_interleaved_stereo_rate(
            &audio.samples,
            name,
            Some(audio.sample_rate),
        )
    } else {
        crate::wav::sample_from_f32_rate(&audio.samples, name, Some(audio.sample_rate))
    }
}

/// Input devices of the default host (the system default is represented by
/// row 0 of the dialog and therefore omitted from this list).
pub fn list_input_devices() -> Result<Vec<InputDevice>, String> {
    let host = cpal::default_host();
    let default = host
        .default_input_device()
        .and_then(|device| device.description().ok().map(|d| d.name().to_string()));
    let devices = host
        .input_devices()
        .map_err(|e| format!("cannot list audio input devices: {e}"))?;
    let mut list: Vec<InputDevice> = Vec::new();
    let mut pcm_hardware: Vec<InputDevice> = Vec::new();
    for device in devices {
        let name = input_device_name(&device);
        let is_default = default.as_deref() == Some(name.as_str());
        if is_default || list.iter().any(|d| d.name == name) {
            continue;
        }
        let entry = InputDevice { name, is_default };
        if is_hardware_pcm_device(&device) {
            pcm_hardware.push(entry.clone());
        }
        list.push(entry);
    }
    // Prefer real ALSA PCM hardware devices (hw/plughw/sysdefault/front/
    // dsnoop): plugin pseudo-devices and the usbstream helper often enumerate
    // as inputs but cannot actually capture.
    if !pcm_hardware.is_empty() {
        return Ok(pcm_hardware);
    }
    // Fallback: drop known virtual/plugin names instead of returning junk.
    let hardware: Vec<InputDevice> = list
        .iter()
        .filter(|d| !is_alsa_virtual_device(&d.name))
        .cloned()
        .collect();
    if !hardware.is_empty() {
        return Ok(hardware);
    }
    Ok(list)
}

fn is_hardware_pcm_device(device: &cpal::Device) -> bool {
    device
        .id()
        .map(|id| is_hardware_pcm_id(&id.to_string()))
        .unwrap_or(false)
}

fn is_hardware_pcm_id(id: &str) -> bool {
    let pcm = id.strip_prefix("alsa:").unwrap_or(id);
    ["hw:", "plughw:", "sysdefault:", "front:", "dsnoop:"]
        .iter()
        .any(|prefix| pcm.starts_with(prefix))
}

/// ALSA plugin/helper names that are not physical capture hardware.
fn is_alsa_virtual_device(name: &str) -> bool {
    [
        "Discard all samples",
        "Rate Converter Plugin",
        "JACK Audio Connection Kit",
        "Open Sound System",
        "PipeWire Sound Server",
        "PulseAudio Sound Server",
        "Plugin using",
        "Plugin for",
        "Default ALSA Output",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
}

#[derive(Debug)]
enum InputOpenError {
    DeviceNotFound(String),
}

impl std::fmt::Display for InputOpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InputOpenError::DeviceNotFound(name) => {
                write!(f, "audio input device '{name}' is not available")
            }
        }
    }
}

fn input_device_name(device: &cpal::Device) -> String {
    device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "input".to_string())
}

fn find_input_device(host: &cpal::Host, name: &str) -> Result<cpal::Device, InputOpenError> {
    host.input_devices()
        .map_err(|_| InputOpenError::DeviceNotFound(name.to_string()))?
        .find(|device| device.description().is_ok_and(|d| d.name() == name))
        .ok_or_else(|| InputOpenError::DeviceNotFound(name.to_string()))
}

fn channel_choice(range: &SupportedStreamConfigRange) -> u16 {
    range.channels().min(2).max(1)
}

fn choose_rate(range: &SupportedStreamConfigRange) -> u32 {
    PREFERRED_RATE.clamp(range.min_sample_rate(), range.max_sample_rate())
}

fn format_rank(format: SampleFormat) -> u8 {
    match format {
        SampleFormat::F32 => 0,
        SampleFormat::I16 => 1,
        SampleFormat::U16 => 2,
        SampleFormat::I32 => 3,
        SampleFormat::U8 => 4,
        SampleFormat::I8 => 5,
        SampleFormat::F64 => 6,
        SampleFormat::U32 => 7,
        SampleFormat::I64 => 8,
        SampleFormat::U64 => 9,
        _ => 10,
    }
}

fn try_supported(
    device: &cpal::Device,
    supported: &SupportedStreamConfig,
    shared: &Arc<Shared>,
    failures: &mut Vec<String>,
) -> Option<(Stream, CaptureInfo)> {
    let format = supported.sample_format();
    let sample_rate = supported.sample_rate();
    let channels = supported.channels();
    if channels == 0 {
        failures.push("device reported 0 input channels".to_string());
        return None;
    }
    let mut config: StreamConfig = supported.config();
    // Input devices generally prefer the backend's own period sizing.
    config.buffer_size = BufferSize::Default;
    let capture_channels = channels.min(2);
    match build_stream(device, &config, format, channels as usize, shared) {
        Ok(stream) => {
            if let Err(e) = stream.play() {
                failures.push(format!("failed to start input stream: {e}"));
                return None;
            }
            let info = CaptureInfo {
                device_name: input_device_name(device),
                sample_rate,
                channels,
                capture_channels,
                format,
            };
            Some((stream, info))
        }
        Err(e) => {
            failures.push(format!("{format:?} {sample_rate} Hz {channels} ch: {e}"));
            None
        }
    }
}

fn build_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    format: SampleFormat,
    channels: usize,
    shared: &Arc<Shared>,
) -> Result<Stream, String> {
    macro_rules! typed {
        ($t:ty) => {
            build_typed::<$t>(device, config, channels, shared)
        };
    }
    match format {
        SampleFormat::I8 => typed!(i8),
        SampleFormat::I16 => typed!(i16),
        SampleFormat::I32 => typed!(i32),
        SampleFormat::I64 => typed!(i64),
        SampleFormat::U8 => typed!(u8),
        SampleFormat::U16 => typed!(u16),
        SampleFormat::U32 => typed!(u32),
        SampleFormat::U64 => typed!(u64),
        SampleFormat::F32 => typed!(f32),
        SampleFormat::F64 => typed!(f64),
        other => Err(format!("unsupported input sample format {other:?}")),
    }
}

fn build_typed<T: InputSample>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    shared: &Arc<Shared>,
) -> Result<Stream, String> {
    let data_shared = Arc::clone(shared);
    let error_shared = Arc::clone(shared);
    device
        .build_input_stream(
            *config,
            move |data: &[T], _| capture_input(data, channels, &data_shared),
            move |err| error_shared.set_error(&err.to_string()),
            None,
        )
        .map_err(|e| e.to_string())
}

/// Append one callback block to the capture buffer when armed and update the
/// live peak meters either way. Device channels beyond the first two are
/// ignored.
fn capture_input<T: InputSample>(data: &[T], channels: usize, shared: &Shared) {
    if channels == 0 || data.is_empty() {
        return;
    }
    let capture_stereo = channels >= 2;
    let mut peak_l = 0.0f32;
    let mut peak_r = 0.0f32;

    // Acquire the buffer (when armed) *before* the second active check so a
    // stop() that drains the buffer can never be followed by stale pushes.
    let mut buffer = if shared.active.load(Ordering::Acquire) {
        let guard = shared.buffer.lock().unwrap_or_else(|p| p.into_inner());
        if shared.active.load(Ordering::Acquire) {
            Some(guard)
        } else {
            None
        }
    } else {
        None
    };

    let mut pushed_frames = 0usize;
    for frame in data.chunks_exact(channels) {
        let l = input_to_f32(frame[0]);
        let r = if capture_stereo {
            input_to_f32(frame[1])
        } else {
            l
        };
        peak_l = peak_l.max(l.abs());
        peak_r = peak_r.max(r.abs());
        if let Some(buf) = buffer.as_mut() {
            if capture_stereo {
                buf.push(l);
                buf.push(r);
            } else {
                buf.push(l);
            }
            pushed_frames += 1;
        }
    }
    if pushed_frames > 0 {
        shared
            .frames
            .fetch_add(pushed_frames as u64, Ordering::Relaxed);
    }
    shared.peak_l.store(peak_l.to_bits(), Ordering::Relaxed);
    shared.peak_r.store(peak_r.to_bits(), Ordering::Relaxed);
}

#[inline]
fn input_to_f32<T: InputSample>(sample: T) -> f32 {
    let value = sample.to_f32();
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// Sample formats an input device can hand us, converted to f32 in `-1..=1`.
trait InputSample: SizedSample {
    fn to_f32(self) -> f32;
}

impl InputSample for f32 {
    #[inline]
    fn to_f32(self) -> f32 {
        self
    }
}

impl InputSample for f64 {
    #[inline]
    fn to_f32(self) -> f32 {
        self as f32
    }
}

impl InputSample for i8 {
    #[inline]
    fn to_f32(self) -> f32 {
        self as f32 / 128.0
    }
}

impl InputSample for i16 {
    #[inline]
    fn to_f32(self) -> f32 {
        self as f32 / 32768.0
    }
}

impl InputSample for i32 {
    #[inline]
    fn to_f32(self) -> f32 {
        (self as f64 / 2_147_483_648.0) as f32
    }
}

impl InputSample for i64 {
    #[inline]
    fn to_f32(self) -> f32 {
        (self as f64 / 9_223_372_036_854_775_808.0) as f32
    }
}

impl InputSample for u8 {
    #[inline]
    fn to_f32(self) -> f32 {
        (self as f32 - 128.0) / 128.0
    }
}

impl InputSample for u16 {
    #[inline]
    fn to_f32(self) -> f32 {
        (self as f32 - 32768.0) / 32768.0
    }
}

impl InputSample for u32 {
    #[inline]
    fn to_f32(self) -> f32 {
        (self as f64 / 2_147_483_648.0 - 1.0) as f32
    }
}

impl InputSample for u64 {
    #[inline]
    fn to_f32(self) -> f32 {
        (self as f64 / 9_223_372_036_854_775_808.0 - 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_accepts_common_formats_and_clamps() {
        let shared = Shared::new();
        shared.active.store(true, Ordering::Release);
        capture_input(&[0i16, 16384, -16384], 1, &shared);
        let taken = {
            let buf = shared.buffer.lock().unwrap();
            buf.clone()
        };
        assert_eq!(taken.len(), 3);
        assert_eq!(taken[0], 0.0);
        assert!((taken[1] - 0.5).abs() < 1e-4);
        assert!((taken[2] + 0.5).abs() < 1e-4);
        assert_eq!(input_to_f32(0i16), 0.0);
        assert!((input_to_f32(16384i16) - 0.5).abs() < 1e-4);
        assert!((input_to_f32(-16384i16) + 0.5).abs() < 1e-4);
        assert!((input_to_f32(128u8)).abs() < 1e-6);
        assert!((input_to_f32(255u8) - 127.0 / 128.0).abs() < 1e-6);
        assert!((input_to_f32(0u8) + 1.0).abs() < 1e-3);
        assert_eq!(input_to_f32(f32::NAN), 0.0);
        assert_eq!(input_to_f32(f32::INFINITY), 0.0);
        assert_eq!(input_to_f32(4.0f32), 1.0);
        assert_eq!(input_to_f32(-4.0f32), -1.0);
    }

    #[test]
    fn capture_block_pushes_stereo_only_when_armed() {
        let shared = Shared::new();
        let data = [0.1f32, -0.2, 0.3, -0.4, 0.5, 0.6];
        // Idle: meters update, no samples buffered.
        capture_input(&data, 2, &shared);
        let (pl, pr) = shared.peaks();
        assert!((pl - 0.5).abs() < 1e-5);
        assert!((pr - 0.6).abs() < 1e-5);
        assert!(shared.buffer.lock().unwrap().is_empty());

        shared.active.store(true, Ordering::Release);
        capture_input(&data, 2, &shared);
        assert_eq!(
            *shared.buffer.lock().unwrap(),
            vec![0.1, -0.2, 0.3, -0.4, 0.5, 0.6]
        );

        shared.active.store(false, Ordering::Release);
        capture_input(&data, 2, &shared);
        assert_eq!(shared.buffer.lock().unwrap().len(), 6);
    }

    #[test]
    fn capture_mono_takes_first_channel_and_multichannel_takes_first_two() {
        let shared = Shared::new();
        shared.active.store(true, Ordering::Release);
        capture_input(&[0.25f32, 0.5, -0.75], 1, &shared);
        assert_eq!(*shared.buffer.lock().unwrap(), vec![0.25, 0.5, -0.75]);
        assert_eq!(shared.peaks().1, 0.75);

        let shared = Shared::new();
        shared.active.store(true, Ordering::Release);
        // 4-channel device: only channels 0 and 1 are captured.
        capture_input(&[0.1f32, 0.2, 0.9, 0.9, -0.3, -0.4, 0.8, 0.8], 4, &shared);
        assert_eq!(*shared.buffer.lock().unwrap(), vec![0.1, 0.2, -0.3, -0.4]);
        assert_eq!(shared.peaks().0, 0.3);
        assert_eq!(shared.peaks().1, 0.4);
    }

    #[test]
    fn capture_frame_counter_and_virtual_device_filter() {
        let shared = Shared::new();
        shared.active.store(true, Ordering::Release);
        capture_input(&[0.1f32, -0.1, 0.2, -0.2, 0.3, -0.3], 2, &shared);
        assert_eq!(shared.frames.load(Ordering::Relaxed), 3);
        capture_input(&[0.1f32, -0.1], 2, &shared);
        assert_eq!(shared.frames.load(Ordering::Relaxed), 4);
        assert!(is_alsa_virtual_device(
            "Rate Converter Plugin Using Speex Resampler"
        ));
        assert!(is_alsa_virtual_device("PulseAudio Sound Server"));
        assert!(is_alsa_virtual_device(
            "Default ALSA Output (currently PipeWire Media Server)"
        ));
        assert!(!is_alsa_virtual_device("HD USB Audio Device, USB Audio"));
        assert!(!is_alsa_virtual_device("HD-Audio Generic, ALC1220 Analog"));
        assert!(is_hardware_pcm_id("alsa:hw:CARD=Device,DEV=0"));
        assert!(is_hardware_pcm_id("alsa:plughw:CARD=Device,DEV=0"));
        assert!(is_hardware_pcm_id("alsa:sysdefault:CARD=Device"));
        assert!(!is_hardware_pcm_id("alsa:usbstream:CARD=Device"));
        assert!(!is_hardware_pcm_id("alsa:usbstream:CARD=HDMI"));
        assert!(!is_hardware_pcm_id("alsa:pipewire"));
        assert!(!is_hardware_pcm_id("alsa:null"));
    }

    #[test]
    fn captured_audio_reports_frames_and_converts_to_stereo_or_mono_sample() {
        let stereo = CapturedAudio {
            samples: vec![0.1, -0.1, 0.2, -0.2],
            channels: 2,
            sample_rate: 48_000,
        };
        assert_eq!(stereo.frames(), 2);
        assert!((stereo.seconds() - 2.0 / 48_000.0).abs() < 1e-9);
        let sample = captured_to_sample(&stereo, "Take");
        assert!(sample.is_stereo());
        assert_eq!(sample.frames(), 2);
        assert_eq!(sample.data.raw(), &[0.1, -0.1, 0.2, -0.2]);
        let (rel, fine) = crate::model::rate_to_relnote(48_000);
        assert_eq!(sample.rel_note, rel);
        assert_eq!(sample.finetune, fine);

        let mono = CapturedAudio {
            samples: vec![0.25, -0.25],
            channels: 1,
            sample_rate: 44_100,
        };
        let sample = captured_to_sample(&mono, "Mono take");
        assert!(!sample.is_stereo());
        assert_eq!(sample.frames(), 2);
        assert_eq!(sample.data.raw(), &[0.25, -0.25]);
    }
}
