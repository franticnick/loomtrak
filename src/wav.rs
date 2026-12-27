//! Minimal RIFF/WAVE reader and writer used for sample import and song export.

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

use crate::error::{format_err, Result};
use crate::model::{Pcm, Sample};

#[derive(Clone, Debug)]
pub struct WavData {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    /// Mono frames, or interleaved `[L, R, ...]` stereo frames for
    /// `channels == 2`, normalized to [-1.0, 1.0].
    pub samples: Vec<f32>,
}

fn le_u16(b: &[u8], off: usize) -> u16 {
    if off + 2 <= b.len() {
        u16::from_le_bytes([b[off], b[off + 1]])
    } else {
        0
    }
}

fn le_u32(b: &[u8], off: usize) -> u32 {
    if off + 4 <= b.len() {
        u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
    } else {
        0
    }
}

/// Parse mono/stereo PCM (8/16/24/32-bit) or IEEE-float WAV data.
pub fn parse_wav(data: &[u8]) -> Result<WavData> {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return format_err("not a RIFF/WAVE file");
    }
    let mut pos = 12usize;
    let mut fmt_tag = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits = 0u16;
    let mut block_align = 0u16;
    let mut data_start = None;
    let mut data_len = 0usize;
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = le_u32(data, pos + 4) as usize;
        let body = pos + 8;
        if id == b"fmt " {
            if size < 16 || body.saturating_add(16) > data.len() {
                return format_err("truncated WAV fmt chunk");
            }
            fmt_tag = le_u16(data, body);
            channels = le_u16(data, body + 2);
            sample_rate = le_u32(data, body + 4);
            block_align = le_u16(data, body + 12);
            bits = le_u16(data, body + 14);
            // WAVE_FORMAT_EXTENSIBLE: verify the trailing 14 GUID bytes match
            // KSDATAFORMAT_SUBTYPE_PCM/IEEE_FLOAT before trusting the tag.
            if fmt_tag == 0xFFFE && size >= 40 && body + 40 <= data.len() {
                const GUID_TAIL: [u8; 14] = [
                    0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B,
                    0x71,
                ];
                if data[body + 26..body + 40] == GUID_TAIL {
                    fmt_tag = le_u16(data, body + 24);
                }
            }
        } else if id == b"data" {
            data_start = Some(body);
            data_len = size.min(data.len().saturating_sub(body));
            // Data is normally the last chunk, but keep scanning for safety.
        }
        // Chunks are word-aligned.
        let advance = size.saturating_add(size & 1);
        pos = body.saturating_add(advance);
        if pos > data.len() {
            break;
        }
    }
    let data_start =
        data_start.ok_or_else(|| crate::error::Ft2Error::Format("WAV has no data chunk".into()))?;
    if channels == 0 || channels > 2 {
        return format_err(format!(
            "unsupported WAV channel count {channels} (mono/stereo only)"
        ));
    }
    if sample_rate == 0 {
        return format_err("WAV has zero sample rate");
    }
    if fmt_tag == 3 && bits == 64 {
        return format_err("64-bit float WAV is not supported");
    }
    if bits == 0 || bits > 32 || bits % 8 != 0 {
        return format_err(format!("unsupported WAV bit depth {bits}"));
    }
    if !matches!(
        (fmt_tag, bits),
        (1, 8) | (1, 16) | (1, 24) | (1, 32) | (3, 32)
    ) {
        return format_err(format!(
            "unsupported WAV encoding (format tag {fmt_tag}, {bits} bit); PCM 8/16/24/32 and float32 are supported"
        ));
    }
    let bytes_per_sample = (bits / 8) as usize;
    let frame_bytes = bytes_per_sample * channels as usize;
    let _ = block_align;
    let body = &data[data_start..data_start + data_len];
    // Internal samples have no frame cap; decode every complete frame in the
    // data chunk (XM/MOD exports truncate to their legacy limit separately).
    let frames = body.len() / frame_bytes;
    let mut frames_out = Vec::with_capacity(frames * channels as usize);
    for f in 0..frames {
        for c in 0..channels as usize {
            let off = f * frame_bytes + c * bytes_per_sample;
            let s = match (fmt_tag, bits) {
                (1, 8) => (body[off] as f32 - 128.0) / 128.0,
                (1, 16) => i16::from_le_bytes([body[off], body[off + 1]]) as f32 / 32768.0,
                (1, 24) => {
                    let v = (body[off] as i32)
                        | ((body[off + 1] as i32) << 8)
                        | ((body[off + 2] as i32) << 16);
                    // Sign-extend 24-bit.
                    let v = (v << 8) >> 8;
                    v as f32 / 8388608.0
                }
                (1, 32) => {
                    i32::from_le_bytes([body[off], body[off + 1], body[off + 2], body[off + 3]])
                        as f32
                        / 2147483648.0
                }
                (3, 32) => {
                    let v = f32::from_le_bytes([
                        body[off],
                        body[off + 1],
                        body[off + 2],
                        body[off + 3],
                    ]);
                    if v.is_finite() {
                        v
                    } else {
                        0.0
                    }
                }
                _ => unreachable!("validated above"),
            };
            frames_out.push(s.clamp(-1.0, 1.0));
        }
    }
    Ok(WavData {
        sample_rate,
        channels,
        bits_per_sample: bits,
        samples: frames_out,
    })
}

pub fn load_wav_file(path: &Path) -> Result<WavData> {
    let data = std::fs::read(path)?;
    parse_wav(&data)
}

/// Convert WAV data into a tracker sample that keeps its original pitch
/// (no loop, 16-bit storage preferred). Stereo WAV data stays interleaved
/// stereo PCM.
pub fn wav_to_sample(wav: &WavData, name: &str) -> Sample {
    if wav.channels == 2 {
        sample_from_interleaved_stereo_rate(&wav.samples, name, Some(wav.sample_rate))
    } else {
        sample_from_f32_rate(&wav.samples, name, Some(wav.sample_rate))
    }
}

/// Convert mono normalized samples into a tracker sample.
pub fn sample_from_f32(samples: &[f32], name: &str) -> Sample {
    sample_from_f32_rate(samples, name, None)
}

fn sample_shell(name: &str, sample_rate: Option<u32>, data: crate::model::Pcm) -> Sample {
    let (rel_note, finetune) = match sample_rate {
        Some(hz) => crate::model::rate_to_relnote(hz),
        None => (0, 0),
    };
    Sample {
        name: name.chars().take(22).collect(),
        data,
        volume: 64,
        finetune,
        panning: 128,
        rel_note,
        loop_start: 0,
        loop_length: 0,
        loop_type: crate::model::LoopType::None,
        bits: 16,
        generator: None,
    }
}

/// Like [`sample_from_f32`], with the source `sample_rate`. XM plays C-4 at
/// 8363 Hz, so audio recorded at another rate gets a relative note and
/// finetune that make it play at its original speed and pitch (as FT2 does on
/// WAV import); `None` assumes native rate.
pub fn sample_from_f32_rate(samples: &[f32], name: &str, sample_rate: Option<u32>) -> Sample {
    sample_shell(name, sample_rate, samples.to_vec().into())
}

/// Convert interleaved stereo samples into a stereo tracker sample.
pub fn sample_from_interleaved_stereo_rate(
    samples: &[f32],
    name: &str,
    sample_rate: Option<u32>,
) -> Sample {
    sample_shell(
        name,
        sample_rate,
        crate::model::Pcm::from_interleaved_stereo(samples.to_vec()),
    )
}

fn wav_header(sample_rate: u32, data_len: u32) -> Vec<u8> {
    wav_header_channels(sample_rate, 2, data_len)
}

fn wav_header_channels(sample_rate: u32, channels: u16, data_len: u32) -> Vec<u8> {
    let bits: u16 = 16;
    let mut out = Vec::with_capacity(44);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36u32.saturating_add(data_len)).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * channels as u32 * (bits / 8) as u32).to_le_bytes());
    out.extend_from_slice(&(channels * (bits / 8)).to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out
}

fn pcm16_bytes(samples: &[f32], out: &mut Vec<u8>) {
    out.clear();
    out.reserve(samples.len() * 2);
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// Encode interleaved stereo f32 samples as 16-bit PCM WAV bytes.
pub fn encode_wav(sample_rate: u32, interleaved_stereo: &[f32]) -> Vec<u8> {
    let data_len =
        (interleaved_stereo.len().saturating_mul(2)).min((u32::MAX - 36) as usize) as u32;
    let mut out = wav_header(sample_rate, data_len);
    out.reserve(data_len as usize);
    let mut scratch = Vec::new();
    pcm16_bytes(interleaved_stereo, &mut scratch);
    out.extend_from_slice(&scratch);
    out
}

/// Incremental 16-bit stereo WAV writer used by the background song exporter.
/// Writes a placeholder header, appends PCM chunks, then rewrites the header on
/// [`finish`](Self::finish).
pub struct WavStreamWriter {
    writer: BufWriter<File>,
    sample_rate: u32,
    data_bytes: u64,
    scratch: Vec<u8>,
}

impl WavStreamWriter {
    pub fn create(path: &Path, sample_rate: u32) -> Result<Self> {
        let file = File::create(path)?;
        Self::from_file(file, sample_rate)
    }

    /// Create a brand-new streaming WAV, refusing to follow or overwrite an
    /// existing path/symlink (used for background export temp files).
    pub fn create_new(path: &Path, sample_rate: u32) -> Result<Self> {
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        Self::from_file(file, sample_rate)
    }

    fn from_file(file: File, sample_rate: u32) -> Result<Self> {
        let mut writer = BufWriter::new(file);
        writer.write_all(&wav_header(sample_rate, 0))?;
        Ok(Self {
            writer,
            sample_rate,
            data_bytes: 0,
            scratch: Vec::new(),
        })
    }

    pub fn write_interleaved(&mut self, samples: &[f32]) -> Result<()> {
        pcm16_bytes(samples, &mut self.scratch);
        self.writer.write_all(&self.scratch)?;
        self.data_bytes += self.scratch.len() as u64;
        Ok(())
    }

    /// Rewrite the RIFF/data sizes at the start of the file and flush.
    pub fn finish(mut self) -> Result<u64> {
        if self.data_bytes > (u32::MAX as u64) - 36 {
            return format_err("WAV export exceeds the 4 GB RIFF size limit");
        }
        let frames = self.data_bytes / 4;
        self.writer.flush()?;
        let header = wav_header(self.sample_rate, self.data_bytes as u32);
        {
            let file = self.writer.get_mut();
            file.seek(SeekFrom::Start(0))?;
            file.write_all(&header)?;
            file.flush()?;
        }
        Ok(frames)
    }
}

pub fn write_wav(path: &Path, sample_rate: u32, interleaved_stereo: &[f32]) -> Result<()> {
    let bytes = encode_wav(sample_rate, interleaved_stereo);
    Ok(crate::write_file_atomic(path, &bytes)?)
}

/// Write a mono 16-bit PCM WAV. Used for exporting mono tracker samples.
pub fn write_wav_mono(path: &Path, sample_rate: u32, samples: &[f32]) -> Result<()> {
    let max_bytes = (u32::MAX as usize).saturating_sub(36);
    if samples.len().saturating_mul(2) > max_bytes {
        return format_err("WAV export exceeds the 4 GB RIFF size limit");
    }
    let data_len = (samples.len() * 2) as u32;
    let mut bytes = wav_header_channels(sample_rate, 1, data_len);
    let mut pcm = Vec::new();
    pcm16_bytes(samples, &mut pcm);
    bytes.extend_from_slice(&pcm);
    Ok(crate::write_file_atomic(path, &bytes)?)
}

/// Write a tracker sample's PCM as a 16-bit WAV, preserving its layout:
/// interleaved stereo samples become two-channel WAVs and mono samples become
/// single-channel WAVs. Used by `loomtrak samplepack`.
pub fn write_sample_wav(path: &Path, sample_rate: u32, pcm: &Pcm) -> Result<()> {
    if pcm.is_stereo() {
        write_wav(path, sample_rate, pcm.stereo_slice().unwrap_or(&[]))
    } else {
        write_wav_mono(path, sample_rate, pcm.mono_slice().unwrap_or(&[]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_writer_matches_encode_wav() {
        let dir = std::env::temp_dir().join(format!(
            "loomtrak_stream_{}_{}",
            std::process::id(),
            "wavwriter"
        ));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("stream.wav");
        let samples: Vec<f32> = (0..1000).map(|i| ((i as f32) * 0.03).sin() * 0.5).collect();
        let mut w = WavStreamWriter::create(&path, 44100).unwrap();
        w.write_interleaved(&samples[..500]).unwrap();
        w.write_interleaved(&samples[500..]).unwrap();
        assert_eq!(w.finish().unwrap(), 500);
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes, encode_wav(44100, &samples));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn imported_audio_is_pitch_compensated_for_its_sample_rate() {
        // A C-4 must replay a recording at the speed it was captured at,
        // whatever its sample rate, instead of the 8363 Hz module rate.
        for hz in [8000u32, 11025, 22050, 32000, 44100, 48000, 96000] {
            let smp = sample_from_f32_rate(&[0.0, 0.5, -0.5], "rate", Some(hz));
            let semis = f64::from(smp.rel_note) + f64::from(smp.finetune) / 128.0;
            let played = 8363.0 * 2f64.powf(semis / 12.0);
            assert!(
                (played / f64::from(hz) - 1.0).abs() < 0.004,
                "{hz} Hz plays at {played} Hz"
            );
        }
        let base = sample_from_f32_rate(&[0.0], "x", Some(8363));
        assert_eq!((base.rel_note, base.finetune), (0, 0));
        // Buffers with no known rate (synthesized) stay at the base rate.
        let plain = sample_from_f32_rate(&[0.0], "x", None);
        assert_eq!((plain.rel_note, plain.finetune), (0, 0));
    }

    #[test]
    fn wav_roundtrip() {
        let samples: Vec<f32> = vec![0.0, 0.5, -0.5, 1.0, -1.0, 0.25, -0.25, 0.0];
        let bytes = encode_wav(44100, &samples);
        let wav = parse_wav(&bytes).unwrap();
        assert_eq!(wav.sample_rate, 44100);
        assert_eq!(wav.channels, 2);
        // Stereo WAV stays interleaved stereo PCM.
        assert_eq!(wav.samples.len(), 8);
        for (got, want) in wav.samples.iter().zip(samples.iter()) {
            assert!((got - want).abs() < 0.001, "{got} vs {want}");
        }
        let smp = wav_to_sample(&wav, "stereo");
        assert!(smp.is_stereo());
        assert_eq!(smp.frames(), 4);
        assert_eq!(smp.channels(), 2);
        assert_eq!(smp.data.stereo_slice().unwrap().len(), 8);
    }

    #[test]
    fn wav_import_keeps_samples_longer_than_xm_export_limit() {
        let frames = crate::model::EXPORT_MAX_SAMPLE_FRAMES + 123;
        let total = frames * 2;
        let mut interleaved = vec![0.0f32; total];
        interleaved[0] = 0.5;
        interleaved[total - 1] = -0.5;
        let bytes = encode_wav(44100, &interleaved);
        let wav = parse_wav(&bytes).unwrap();
        assert_eq!(wav.samples.len(), frames * 2);
        let smp = wav_to_sample(&wav, "long");
        assert!(smp.is_stereo());
        assert_eq!(smp.frames(), frames);
        let mono = sample_from_f32_rate(&vec![0.0f32; frames], "long-mono", None);
        assert_eq!(mono.frames(), frames);
    }

    #[test]
    fn write_sample_wav_preserves_stereo_and_mono_layouts() {
        let dir = std::env::temp_dir().join(format!(
            "loomtrak_sample_wav_{}_{}",
            std::process::id(),
            "layout"
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let stereo_path = dir.join("stereo.wav");
        let stereo_pcm = Pcm::from_interleaved_stereo(vec![0.5, -0.5, 0.25, -0.25]);
        write_sample_wav(&stereo_path, 8363, &stereo_pcm).unwrap();
        let wav = parse_wav(&std::fs::read(&stereo_path).unwrap()).unwrap();
        assert_eq!(wav.sample_rate, 8363);
        assert_eq!(wav.channels, 2);
        assert_eq!(wav.samples.len(), 4);
        for (got, want) in wav.samples.iter().zip([0.5, -0.5, 0.25, -0.25]) {
            assert!((got - want).abs() < 1e-3, "{got} vs {want}");
        }

        let mono_path = dir.join("mono.wav");
        let mono_pcm = Pcm::from_vec(vec![0.5, -0.5]);
        write_sample_wav(&mono_path, 8363, &mono_pcm).unwrap();
        let wav = parse_wav(&std::fs::read(&mono_path).unwrap()).unwrap();
        assert_eq!(wav.channels, 1);
        assert_eq!(wav.samples.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_8bit_mono() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36u32 + 4).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&8000u32.to_le_bytes());
        bytes.extend_from_slice(&8000u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&8u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&4u32.to_le_bytes());
        bytes.extend_from_slice(&[128, 192, 64, 0]);
        let wav = parse_wav(&bytes).unwrap();
        assert_eq!(wav.samples.len(), 4);
        assert!((wav.samples[1] - 0.5).abs() < 1e-6);
        assert!((wav.samples[2] + 0.5).abs() < 1e-6);
        assert!((wav.samples[3] + 1.0).abs() < 1e-6);
    }
}
