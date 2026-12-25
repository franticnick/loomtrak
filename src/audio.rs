//! Real-time audio output using CPAL (ALSA on Linux, CoreAudio on macOS,
//! WASAPI on Windows).
//!
//! [`Audio`] owns the output stream for the whole run. Every sample format
//! CPAL can expose is accepted, and when a device rejects its default
//! configuration every other configuration it advertises is tried. A stream
//! that dies (device unplugged, backend error) is rebuilt automatically with
//! backoff; until it is back, the UI's silent clock keeps playback moving.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BackendSpecificError, BufferSize, SampleFormat, SampleRate, SizedSample, Stream, StreamConfig,
    StreamError, SupportedBufferSize, SupportedStreamConfig, SupportedStreamConfigRange,
};

use crate::engine::Engine;

/// Seconds to wait before rebuilding a failed stream; the last entry repeats.
const RETRY_DELAYS: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(15),
];

/// Sample rate preferred when a device offers a choice.
const PREFERRED_RATE: u32 = 48_000;

/// Buffer sizes offered in the Audio Monitor (`None` = automatic): the UI
/// cycles through these, and the setting is remembered across runs.
pub const BUFFER_OPTIONS: [Option<u32>; 5] = [None, Some(512), Some(1024), Some(2048), Some(4096)];

/// Fixed buffer sizes tried in order when no size is chosen explicitly:
/// low latency first, with 2048 as the safety net.
const AUTO_BUFFERS: [u32; 3] = [1024, 512, 2048];

/// One output device offered by the picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputDevice {
    pub name: String,
    /// The host opens this device when no other is chosen.
    pub is_default: bool,
}

/// What the running stream was opened with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamInfo {
    pub device_name: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub format: SampleFormat,
    /// Requested fixed buffer size, when the device granted one.
    pub buffer_frames: Option<u32>,
}

impl StreamInfo {
    pub fn label(&self) -> String {
        format!("{} @ {} Hz", self.device_name, self.sample_rate)
    }
}

/// Change reported by [`Audio::poll`] to the UI thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioEvent {
    /// The stream died; playback continues on the silent clock while it is
    /// rebuilt. Carries the backend's reason.
    Lost(String),
    /// A stream is running again on the described output.
    Recovered(String),
}

/// Liveness of one running stream, shared with its error callback. CPAL
/// calls the callback once from the audio thread and then stops feeding the
/// device, so the stream must be rebuilt rather than resumed.
#[derive(Clone, Default)]
struct StreamHealth(Arc<HealthInner>);

#[derive(Default)]
struct HealthInner {
    failed: AtomicBool,
    error: Mutex<Option<String>>,
}

impl StreamHealth {
    fn fail(&self, reason: &str) {
        if let Ok(mut error) = self.0.error.lock() {
            // The first report is the cause; later ones add nothing.
            error.get_or_insert_with(|| reason.to_string());
        }
        self.0.failed.store(true, Ordering::Release);
    }

    /// The error that ended the stream, once.
    fn take_error(&self) -> Option<String> {
        if !self.0.failed.load(Ordering::Acquire) {
            return None;
        }
        self.0.error.lock().ok().and_then(|mut error| error.take())
    }
}

/// Output stream owner: opens the device, watches for failures and rebuilds
/// the stream when needed or when another device is chosen.
pub struct Audio {
    engine: Arc<Mutex<Engine>>,
    /// Runs without an audio host (screenshots, `--mute-audio`, tests).
    muted: bool,
    stream: Option<Stream>,
    health: StreamHealth,
    /// Chosen output device by name; `None` follows the system default.
    device: Option<String>,
    info: Option<StreamInfo>,
    last_error: Option<String>,
    retries: u32,
    retry_at: Option<Instant>,
    /// Set while the UI has not yet been told about a change.
    event: Option<AudioEvent>,
    /// Chosen fixed buffer size in frames; `None` picks automatically.
    buffer_pref: Option<u32>,
    /// Device configurations already enumerated (keyed by device and buffer
    /// preference), so a failing combination is not re-probed on every retry.
    probed: Vec<String>,
}

/// Why an output stream could not be opened.
#[derive(Debug)]
enum OpenError {
    NoDevice,
    DeviceNotFound(String),
    /// The device exists but rejected every configuration.
    Config(String),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::NoDevice => f.write_str("no default audio output device"),
            OpenError::DeviceNotFound(name) => {
                write!(f, "audio output device '{name}' is not available")
            }
            OpenError::Config(reason) => write!(f, "no usable output configuration: {reason}"),
        }
    }
}

impl Audio {
    fn empty(engine: Arc<Mutex<Engine>>) -> Self {
        Self {
            engine,
            muted: false,
            stream: None,
            health: StreamHealth::default(),
            device: None,
            info: None,
            last_error: None,
            retries: 0,
            retry_at: None,
            event: None,
            buffer_pref: None,
            probed: Vec::new(),
        }
    }

    /// A run without audio output: playback advances on the UI's silent clock.
    pub fn muted(engine: Arc<Mutex<Engine>>) -> Self {
        Self {
            muted: true,
            ..Self::empty(engine)
        }
    }

    /// Open the system default (or the named) output device. A failure is
    /// kept in `last_error` and retried by [`Audio::poll`].
    pub fn start(engine: Arc<Mutex<Engine>>, device: Option<String>, buffer: Option<u32>) -> Self {
        let mut audio = Self::empty(engine);
        audio.device = device;
        audio.buffer_pref = buffer.filter(|&frames| frames > 0);
        if let Err(e) = audio.reopen() {
            audio.failed(e);
        }
        audio
    }

    /// Whether samples are reaching a device right now.
    pub fn is_live(&self) -> bool {
        self.stream.is_some()
    }

    /// Short description for the UI: `device @ rate`, or why it is silent.
    pub fn label(&self) -> String {
        if self.muted {
            return "muted".into();
        }
        match &self.info {
            Some(info) => info.label(),
            None => format!(
                "silent ({})",
                self.last_error.as_deref().unwrap_or("no audio output")
            ),
        }
    }

    pub fn info(&self) -> Option<&StreamInfo> {
        self.info.as_ref()
    }

    /// Chosen fixed buffer size (`None` = automatic).
    pub fn buffer_preference(&self) -> Option<u32> {
        self.buffer_pref
    }

    /// Buffer size the running stream actually uses, when fixed.
    pub fn effective_buffer(&self) -> Option<u32> {
        self.info.as_ref().and_then(|info| info.buffer_frames)
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Name of the chosen device; `None` follows the system default.
    pub fn device(&self) -> Option<&str> {
        self.device.as_deref()
    }

    /// Report stream failures and rebuild a dead stream when its retry is
    /// due. Call once per UI frame.
    pub fn poll(&mut self) -> Option<AudioEvent> {
        let pending = self.event.take();
        if self.muted {
            return pending;
        }
        if self.stream.is_some() {
            if let Some(reason) = self.health.take_error() {
                // Drop the dead stream and fall back to the silent clock.
                self.stream = None;
                self.info = None;
                self.retries = 0;
                self.retry_at = Some(Instant::now() + RETRY_DELAYS[0]);
                self.last_error = Some(reason.clone());
                return Some(AudioEvent::Lost(reason));
            }
            return pending;
        }
        if self.retry_at.is_some_and(|at| Instant::now() >= at) {
            match self.reopen() {
                Ok(info) => {
                    self.retries = 0;
                    self.retry_at = None;
                    self.last_error = None;
                    return Some(AudioEvent::Recovered(info.label()));
                }
                Err(e) => self.failed(e),
            }
        }
        pending
    }

    /// Output devices of the default host, newest first in no particular
    /// order, with the system default marked.
    pub fn devices(&self) -> Result<Vec<OutputDevice>, String> {
        if self.muted {
            return Err("audio output is muted".into());
        }
        list_output_devices()
    }

    /// Switch to a device by name (`None` = system default) right away,
    /// keeping playback running. The old stream stops only once the new one
    /// runs, so a rejected choice never interrupts audio.
    pub fn select_device(&mut self, device: Option<&str>) -> Result<String, String> {
        if self.muted {
            return Err("audio output is muted".into());
        }
        let device = device.map(str::to_string);
        let opened = Self::open(
            &self.engine,
            device.as_deref(),
            self.buffer_pref,
            &mut self.probed,
        );
        let (stream, health, info) = opened.map_err(|e| {
            let message = e.to_string();
            self.last_error = Some(message.clone());
            message
        })?;
        let label = info.label();
        self.stream = Some(stream);
        self.health = health;
        self.info = Some(info);
        self.device = device;
        self.last_error = None;
        self.retry_at = None;
        self.event = Some(AudioEvent::Recovered(label.clone()));
        Ok(label)
    }

    /// Change the output buffer size on the current device without
    /// interrupting playback: the old stream keeps running until the new one
    /// starts. A size the device rejects falls back to the automatic sizes;
    /// the returned message reports the buffer actually running.
    pub fn select_buffer(&mut self, frames: Option<u32>) -> Result<String, String> {
        if self.muted {
            return Err("audio output is muted".into());
        }
        let frames = frames.filter(|&frames| frames > 0);
        let (stream, health, info) = Self::open(
            &self.engine,
            self.device.as_deref(),
            frames,
            &mut self.probed,
        )
        .map_err(|e| e.to_string())?;
        let message = match info.buffer_frames {
            Some(actual) => format!("{} ({actual} frames)", info.label()),
            None => format!("{} (device default buffer)", info.label()),
        };
        self.stream = Some(stream);
        self.health = health;
        self.info = Some(info);
        self.buffer_pref = frames;
        self.last_error = None;
        self.retry_at = None;
        Ok(message)
    }

    /// Try the current device again now, ignoring the retry delay.
    pub fn retry_now(&mut self) -> Result<String, String> {
        if self.muted {
            return Err("audio output is muted".into());
        }
        match self.reopen() {
            Ok(info) => {
                self.retries = 0;
                self.retry_at = None;
                self.last_error = None;
                Ok(info.label())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    fn failed(&mut self, e: OpenError) {
        self.last_error = Some(e.to_string());
        let delay = RETRY_DELAYS[(self.retries as usize).min(RETRY_DELAYS.len() - 1)];
        self.retries = self.retries.saturating_add(1);
        self.retry_at = Some(Instant::now() + delay);
    }

    /// Open the chosen device; if it has disappeared (unplugged USB
    /// interface), follow the system default instead.
    fn reopen(&mut self) -> Result<StreamInfo, OpenError> {
        let opened = Self::open(
            &self.engine,
            self.device.as_deref(),
            self.buffer_pref,
            &mut self.probed,
        );
        let opened = match opened {
            Err(OpenError::DeviceNotFound(_)) if self.device.is_some() => {
                self.device = None;
                Self::open(&self.engine, None, self.buffer_pref, &mut self.probed)
            }
            other => other,
        };
        let (stream, health, info) = match opened {
            Ok(opened) => opened,
            Err(e) => {
                self.last_error = Some(e.to_string());
                return Err(e);
            }
        };
        self.stream = Some(stream);
        self.health = health;
        self.info = Some(info.clone());
        Ok(info)
    }

    fn open(
        engine: &Arc<Mutex<Engine>>,
        device_name: Option<&str>,
        buffer: Option<u32>,
        probed: &mut Vec<String>,
    ) -> Result<(Stream, StreamHealth, StreamInfo), OpenError> {
        let host = cpal::default_host();
        let device = match device_name {
            Some(want) => find_device(&host, want)?,
            None => host.default_output_device().ok_or(OpenError::NoDevice)?,
        };
        let device_name = device.name().unwrap_or_else(|_| "output".to_string());
        let mut failures: Vec<String> = Vec::new();

        let probe_key = format!("{device_name}|{buffer:?}");
        // The device's own default configuration first: it is what the
        // system picked for it and needs no enumeration.
        if let Ok(supported) = device.default_output_config() {
            if let Some(stream) = try_supported(&device, &supported, engine, buffer, &mut failures)
            {
                return Ok(stream);
            }
        }
        if probed.iter().any(|p| p == &probe_key) {
            return Err(OpenError::Config(failures.join("; ")));
        }
        probed.push(probe_key);

        // Every other configuration it advertises: float formats and two
        // channels first, then the rate nearest the preferred one.
        let mut ranges: Vec<SupportedStreamConfigRange> = device
            .supported_output_configs()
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
            let rate = SampleRate(choose_rate(&range));
            // Stereo unless the device has less; a device that insists on
            // more channels gets its own count as a second attempt.
            for channels in [channel_choice(&range), range.channels()] {
                let supported = SupportedStreamConfig::new(
                    channels,
                    rate,
                    *range.buffer_size(),
                    range.sample_format(),
                );
                if let Some(stream) =
                    try_supported(&device, &supported, engine, buffer, &mut failures)
                {
                    return Ok(stream);
                }
                if channels == channel_choice(&range) && range.channels() <= 2 {
                    break;
                }
            }
        }
        Err(OpenError::Config(failures.join("; ")))
    }
}

fn find_device(host: &cpal::Host, name: &str) -> Result<cpal::Device, OpenError> {
    host.output_devices()
        .map_err(|_| OpenError::DeviceNotFound(name.to_string()))?
        .find(|device| device.name().is_ok_and(|n| n == name))
        .ok_or_else(|| OpenError::DeviceNotFound(name.to_string()))
}

fn list_output_devices() -> Result<Vec<OutputDevice>, String> {
    let host = cpal::default_host();
    let default = host
        .default_output_device()
        .and_then(|device| device.name().ok());
    let devices = host
        .output_devices()
        .map_err(|e| format!("cannot list audio output devices: {e}"))?;
    let mut list: Vec<OutputDevice> = Vec::new();
    for device in devices {
        let name = device.name().unwrap_or_else(|_| "output".to_string());
        let is_default = default.as_deref() == Some(name.as_str());
        // The host's own default device is the "system default" entry.
        if is_default || list.iter().any(|d| d.name == name) {
            continue;
        }
        list.push(OutputDevice { name, is_default });
    }
    Ok(list)
}

/// Channels to request from a configuration range: stereo when it has at
/// least two, otherwise its only count.
fn channel_choice(range: &SupportedStreamConfigRange) -> u16 {
    range.channels().min(2)
}

/// Sample rate within a range that is nearest the preferred one.
fn choose_rate(range: &SupportedStreamConfigRange) -> u32 {
    PREFERRED_RATE.clamp(range.min_sample_rate().0, range.max_sample_rate().0)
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

/// Try every buffer size for one device configuration.
fn try_supported(
    device: &cpal::Device,
    supported: &SupportedStreamConfig,
    engine: &Arc<Mutex<Engine>>,
    buffer: Option<u32>,
    failures: &mut Vec<String>,
) -> Option<(Stream, StreamHealth, StreamInfo)> {
    let format = supported.sample_format();
    let sample_rate = supported.sample_rate().0;
    let channels = supported.channels();
    let configs = preferred_configs(supported, buffer);
    let health = StreamHealth::default();
    let mut last_err = None;
    for config in &configs {
        match build_stream(device, config, format, channels as usize, engine, &health) {
            Ok(stream) => {
                if let Err(e) = stream.play() {
                    last_err = Some(StreamError::BackendSpecific {
                        err: BackendSpecificError {
                            description: format!("failed to start audio stream: {e}"),
                        },
                    });
                    continue;
                }
                if let Ok(mut eng) = engine.lock() {
                    eng.set_mix_rate(sample_rate);
                }
                let buffer_frames = match config.buffer_size {
                    BufferSize::Fixed(frames) => Some(frames),
                    BufferSize::Default => None,
                };
                return Some((
                    stream,
                    health,
                    StreamInfo {
                        device_name: device.name().unwrap_or_else(|_| "output".to_string()),
                        sample_rate,
                        channels,
                        format,
                        buffer_frames,
                    },
                ));
            }
            Err(e) => last_err = Some(e),
        }
    }
    let reason = last_err
        .map(|e| e.to_string())
        .unwrap_or_else(|| "no buffer size accepted".to_string());
    failures.push(format!(
        "{format:?} {sample_rate} Hz {channels} ch: {reason}"
    ));
    None
}

/// Build one output stream for `config`, converting the engine's f32 stereo
/// mix into the sample type the device asked for.
fn build_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    format: SampleFormat,
    channels: usize,
    engine: &Arc<Mutex<Engine>>,
    health: &StreamHealth,
) -> Result<Stream, StreamError> {
    macro_rules! typed {
        ($t:ty) => {
            build_typed::<$t>(device, config, channels, engine, health)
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
        other => Err(StreamError::BackendSpecific {
            err: BackendSpecificError {
                description: format!("unsupported output sample format {other:?}"),
            },
        }),
    }
}

fn build_typed<T: OutputSample>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    engine: &Arc<Mutex<Engine>>,
    health: &StreamHealth,
) -> Result<Stream, StreamError> {
    let engine = Arc::clone(engine);
    let error_health = health.clone();
    let mut temp: Vec<f32> = Vec::with_capacity(16384);
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| fill_stream(data, channels, &engine, &mut temp),
            move |err| error_health.fail(&err.to_string()),
            None,
        )
        .map_err(|e| StreamError::BackendSpecific {
            err: BackendSpecificError {
                description: e.to_string(),
            },
        })
}

/// A sample type a device can ask for, with the conversion from the engine's
/// f32 mix. Integer formats round to the nearest step and stay symmetric
/// about silence, as a DAC expects.
trait OutputSample: SizedSample {
    fn from_engine(sample: f32) -> Self;
}

macro_rules! output_samples {
    ($s:ident: $($t:ty => { $($body:tt)* }),* $(,)?) => {
        $(
            impl OutputSample for $t {
                #[inline]
                fn from_engine($s: f32) -> Self {
                    $($body)*
                }
            }
        )*
    };
}

output_samples! { s:
    f32 => { s },
    f64 => { s as f64 },
    i8 => { (s * 127.0).round() as i8 },
    i16 => { (s * 32767.0).round() as i16 },
    i32 => { (s * 2147483647.0).round() as i32 },
    i64 => { (s as f64 * 9223372036854775807.0).round() as i64 },
    u8 => { ((s * 0.5 + 0.5) * 255.0).round() as u8 },
    u16 => { ((s * 0.5 + 0.5) * 65535.0).round() as u16 },
    u32 => { ((s as f64 * 0.5 + 0.5) * 4294967295.0).round() as u32 },
    u64 => { ((s as f64 * 0.5 + 0.5) * 18446744073709551615.0).round() as u64 },
}

fn render_stereo(engine: &Arc<Mutex<Engine>>, frames: usize, temp: &mut Vec<f32>) {
    let need = frames * 2;
    if temp.len() < need {
        temp.resize(need, 0.0);
    }
    let buf = &mut temp[..need];
    match engine.lock() {
        Ok(mut eng) => {
            let started = Instant::now();
            eng.render(buf);
            eng.note_render_time(started.elapsed(), frames);
        }
        Err(_) => buf.fill(0.0),
    }
}

/// One engine sample as the device's sample type: silent for non-finite
/// values, clamped to full scale otherwise.
#[inline]
fn convert<T: OutputSample>(sample: f32) -> T {
    if !sample.is_finite() {
        return T::from_engine(0.0);
    }
    T::from_engine(sample.clamp(-1.0, 1.0))
}

fn fill_stream<T: OutputSample>(
    data: &mut [T],
    channels: usize,
    engine: &Arc<Mutex<Engine>>,
    temp: &mut Vec<f32>,
) {
    if channels == 0 {
        return;
    }
    let frames = data.len() / channels;
    render_stereo(engine, frames, temp);
    for f in 0..frames {
        let l = temp[f * 2];
        let r = temp[f * 2 + 1];
        match channels {
            1 => data[f] = convert((l + r) * 0.5),
            2 => {
                data[f * 2] = convert(l);
                data[f * 2 + 1] = convert(r);
            }
            n => {
                data[f * n] = convert(l);
                data[f * n + 1] = convert(r);
                for c in 2..n {
                    data[f * n + c] = T::from_engine(0.0);
                }
            }
        }
    }
}

/// Build stream configs to try in order: a low-latency fixed buffer first
/// (1024 frames ≈ 23 ms, then 512 ≈ 11.6 ms, then 2048 ≈ 46 ms as a safety
/// net, clamped to the device's advertised range), falling back to the
/// platform default buffer.
///
/// CPAL's ALSA backend splits a fixed buffer into four periods, so 1024 gives
/// a 256-frame period (≈ 5.8 ms at 44.1 kHz). The engine's render path is
/// lock-light and no longer copies the module while the UI runs, so the lower
/// latency no longer trades against underruns during dense live playback; the
/// 2048 fallback stays for slow or heavily loaded machines.
fn preferred_configs(
    supported: &SupportedStreamConfig,
    preferred: Option<u32>,
) -> Vec<StreamConfig> {
    let base: StreamConfig = supported.config();
    let mut configs = Vec::new();
    let mut wants: Vec<u32> = Vec::new();
    if let Some(frames) = preferred.filter(|&frames| frames > 0) {
        wants.push(frames);
    }
    for frames in AUTO_BUFFERS {
        if !wants.contains(&frames) {
            wants.push(frames);
        }
    }
    if let SupportedBufferSize::Range { min, max } = *supported.buffer_size() {
        for want in wants {
            let frames = want.clamp(min, max);
            if frames == 0 {
                continue;
            }
            let mut config = base.clone();
            config.buffer_size = BufferSize::Fixed(frames);
            if !configs
                .iter()
                .any(|c: &StreamConfig| c.buffer_size == config.buffer_size)
            {
                configs.push(config);
            }
        }
    }
    let mut fallback = base;
    fallback.buffer_size = BufferSize::Default;
    configs.push(fallback);
    configs
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::{SampleRate, SupportedStreamConfig};

    fn fake_supported(buffer: SupportedBufferSize) -> SupportedStreamConfig {
        SupportedStreamConfig::new(2, SampleRate(48000), buffer, SampleFormat::F32)
    }

    fn fake_range(
        channels: u16,
        min: u32,
        max: u32,
        format: SampleFormat,
    ) -> SupportedStreamConfigRange {
        SupportedStreamConfigRange::new(
            channels,
            SampleRate(min),
            SampleRate(max),
            SupportedBufferSize::Unknown,
            format,
        )
    }

    #[test]
    fn preferred_configs_try_low_latency_then_default() {
        let wide = fake_supported(SupportedBufferSize::Range { min: 32, max: 4096 });
        let configs = preferred_configs(&wide, None);
        assert_eq!(configs.len(), 4);
        assert_eq!(configs[0].buffer_size, BufferSize::Fixed(1024));
        assert_eq!(configs[1].buffer_size, BufferSize::Fixed(512));
        assert_eq!(configs[2].buffer_size, BufferSize::Fixed(2048));
        assert_eq!(configs[3].buffer_size, BufferSize::Default);

        // An explicit size is tried first, then the automatic list; a size
        // that is already automatic is not duplicated.
        let configs = preferred_configs(&wide, Some(4096));
        assert_eq!(configs.len(), 5);
        assert_eq!(configs[0].buffer_size, BufferSize::Fixed(4096));
        assert_eq!(configs[1].buffer_size, BufferSize::Fixed(1024));
        assert_eq!(configs[4].buffer_size, BufferSize::Default);
        let configs = preferred_configs(&wide, Some(512));
        assert_eq!(configs.len(), 4);
        assert_eq!(configs[0].buffer_size, BufferSize::Fixed(512));
        assert_eq!(configs[1].buffer_size, BufferSize::Fixed(1024));
        // 0 is the UI's "auto" encoding and means no preference.
        assert_eq!(
            preferred_configs(&wide, Some(0)),
            preferred_configs(&wide, None)
        );

        // Clamp to the device range and avoid duplicate attempts.
        let configs = preferred_configs(
            &fake_supported(SupportedBufferSize::Range { min: 300, max: 400 }),
            None,
        );
        assert_eq!(configs.len(), 2);
        assert_eq!(configs[0].buffer_size, BufferSize::Fixed(400));
        assert_eq!(configs[1].buffer_size, BufferSize::Default);

        // Unknown range falls straight back to the backend default.
        let configs = preferred_configs(&fake_supported(SupportedBufferSize::Unknown), None);
        assert_eq!(configs.len(), 1);
        assert_eq!(configs[0].buffer_size, BufferSize::Default);
    }

    #[test]
    fn buffer_options_start_with_auto_and_are_unique() {
        assert_eq!(BUFFER_OPTIONS[0], None);
        let mut sizes: Vec<u32> = BUFFER_OPTIONS.iter().flatten().copied().collect();
        sizes.sort_unstable();
        sizes.dedup();
        assert_eq!(sizes.len(), BUFFER_OPTIONS.len() - 1);
        assert!(BUFFER_OPTIONS.iter().flatten().all(|&frames| frames >= 512));
    }

    #[test]
    fn every_sample_format_round_trips_full_scale() {
        // f32 output is passed through, clamped to full scale.
        assert_eq!(convert::<f32>(0.5), 0.5);
        assert_eq!(convert::<f32>(1.5), 1.0);
        assert_eq!(convert::<f32>(f32::NAN), 0.0);
        assert_eq!(convert::<f64>(-0.25), -0.25);
        // Signed formats keep the symmetric full scale, unsigned centre on
        // their equilibrium and silence is exactly representable in all.
        assert_eq!(convert::<i16>(1.0), i16::MAX);
        assert_eq!(convert::<i16>(0.0), 0);
        assert_eq!(convert::<u16>(0.0), 32768);
        assert_eq!(convert::<u16>(1.0), u16::MAX);
        assert_eq!(convert::<i8>(0.0), 0);
        assert_eq!(convert::<u8>(0.0), 128);
        assert_eq!(convert::<i32>(0.0), 0);
        assert_eq!(convert::<u32>(0.0), 1 << 31);
        assert_eq!(convert::<i64>(0.0), 0);
        assert_eq!(convert::<u64>(0.0), 1 << 63);
        assert_eq!(convert::<i32>(-2.0), i32::MIN);
        // Rounding, not truncation: half steps go to the nearest code.
        assert_eq!(convert::<i16>(0.5 / 32767.0), 1);
        assert_eq!(
            convert::<i16>(-0.5 / 32767.0),
            -1,
            "symmetric about silence"
        );
    }

    #[test]
    fn alternate_configurations_prefer_float_stereo_near_48khz() {
        let f32_range = fake_range(2, 44_100, 96_000, SampleFormat::F32);
        let i16_range = fake_range(1, 8_000, 48_000, SampleFormat::I16);
        assert_eq!(channel_choice(&f32_range), 2);
        assert_eq!(choose_rate(&f32_range), 48_000);
        assert_eq!(choose_rate(&i16_range), 48_000);
        // A range that does not contain the preferred rate takes its nearest end.
        let slow = fake_range(8, 8_000, 22_050, SampleFormat::I16);
        assert_eq!(choose_rate(&slow), 22_050);
        assert_eq!(channel_choice(&slow), 2);
        // A mono-only device is asked for its single channel.
        let quad = fake_range(4, 44_100, 44_100, SampleFormat::U8);
        let mono = fake_range(1, 44_100, 44_100, SampleFormat::U8);
        assert_eq!(channel_choice(&mono), 1);
        // More channels than stereo: stereo is tried first, the device's
        // own count after that.
        assert_eq!(channel_choice(&quad), 2);
        assert_eq!(quad.channels(), 4);
        assert!(format_rank(SampleFormat::F32) < format_rank(SampleFormat::I16));
        assert!(format_rank(SampleFormat::I16) < format_rank(SampleFormat::U64));
    }

    #[test]
    fn muted_audio_reports_silent_and_rejects_device_changes() {
        let engine = Arc::new(Mutex::new(Engine::new(crate::model::Module::new(8), 44100)));
        let mut audio = Audio::muted(Arc::clone(&engine));
        assert!(!audio.is_live());
        assert_eq!(audio.label(), "muted");
        assert_eq!(audio.poll(), None);
        assert!(audio.devices().is_err());
        assert!(audio.select_device(Some("any")).is_err());
        assert!(!audio.select_device(None).is_ok());
    }

    #[test]
    fn a_reported_failure_is_delivered_once() {
        let health = StreamHealth::default();
        assert_eq!(health.take_error(), None);
        health.fail("device unplugged");
        health.fail("second report");
        assert_eq!(health.take_error().as_deref(), Some("device unplugged"));
        assert_eq!(health.take_error(), None, "reported once");
    }

    #[test]
    fn a_device_that_cannot_open_is_retried_with_backoff() {
        let engine = Arc::new(Mutex::new(Engine::new(crate::model::Module::new(8), 44100)));
        let mut audio = Audio::empty(Arc::clone(&engine));
        // The host is real here; on a machine without any output the open
        // fails and must schedule a retry rather than give up.
        let first = audio.reopen();
        if first.is_ok() {
            return;
        }
        assert!(audio.last_error().is_some());
        let delays = [
            Duration::from_secs(1),
            Duration::from_secs(2),
            Duration::from_secs(4),
            Duration::from_secs(8),
            Duration::from_secs(15),
            Duration::from_secs(15),
        ];
        for delay in delays {
            audio.retry_at = Some(Instant::now());
            assert!(audio.poll().is_none(), "no event while still silent");
            assert!(!audio.is_live(), "still silent after a failed retry");
            assert!(
                audio
                    .retry_at
                    .is_some_and(|at| at > Instant::now() + delay - Duration::from_millis(50)),
                "retry delay should be about {delay:?}, last error: {:?}",
                audio.last_error()
            );
        }
    }
}
