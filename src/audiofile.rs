//! Decode WAV, MP3 (MPEG Layer III) and FLAC files into tracker samples.
//!
//! WAV uses the local RIFF parser; MP3 uses `sori-mp3-dec` and FLAC uses
//! `claxon`, both pure Rust and MIT/Apache-2.0 licensed.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::error::{format_err, Result};
use crate::model::{Sample, MAX_SAMPLE_FRAMES};
use crate::wav;

#[derive(Clone, Debug)]
pub struct AudioData {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    /// Mono, normalized to [-1.0, 1.0].
    pub samples: Vec<f32>,
}

/// True when `path` has a supported audio-file extension (WAV, MP3 or FLAC).
pub fn is_supported_audio_path(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        e.eq_ignore_ascii_case("wav")
            || e.eq_ignore_ascii_case("wave")
            || e.eq_ignore_ascii_case("mp3")
            || e.eq_ignore_ascii_case("flac")
    })
}

/// Decode a supported audio file (WAV, MP3 or FLAC) to mono normalized audio.
pub fn load_audio_file(path: &Path) -> Result<AudioData> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "wav" | "wave" => {
            let wav = wav::load_wav_file(path)?;
            Ok(AudioData {
                sample_rate: wav.sample_rate,
                channels: wav.channels,
                bits_per_sample: wav.bits_per_sample,
                samples: wav.samples,
            })
        }
        "mp3" => load_mp3_file(path),
        "flac" => load_flac_file(path),
        _ => format_err("unsupported audio file (expected WAV, MP3 or FLAC)"),
    }
}

/// Convert decoded audio into a tracker sample, truncated to the maximum
/// sample length. The sample keeps its original pitch: its sample rate is
/// folded into the relative note and finetune.
pub fn audio_to_sample(audio: &AudioData, name: &str) -> Sample {
    wav::sample_from_f32_rate(&audio.samples, name, Some(audio.sample_rate))
}

/// Length in bytes of an ID3v2 tag at the start of `data` (0 when absent).
pub fn id3v2_len(data: &[u8]) -> usize {
    if data.len() < 10 || !data.starts_with(b"ID3") {
        return 0;
    }
    // Validate major version (2..=4), revision != 0xFF, and synchsafe size MSBs.
    if !(2..=4).contains(&data[3]) || data[4] == 0xFF || data[6..10].iter().any(|&b| b & 0x80 != 0)
    {
        return 0;
    }
    let size = data[6..10]
        .iter()
        .fold(0usize, |v, &b| (v << 7) | usize::from(b));
    let footer = if data[5] & 0x10 != 0 { 10 } else { 0 };
    10usize.saturating_add(size).saturating_add(footer)
}

fn load_mp3_file(path: &Path) -> Result<AudioData> {
    use sori_mp3_dec::{Decoder, DecoderOptions, Event};

    let mut file = File::open(path)?;
    let mut decoder = Decoder::new(DecoderOptions::default());
    let mut out = Vec::new();
    let mut sample_rate = 0u32;
    let mut channels = 0u16;
    let mut buf = vec![0u8; 64 * 1024];
    let mut full = false;
    let mut finished = false;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            if finished {
                break;
            }
            decoder.finish();
            finished = true;
        } else if decoder.push(&buf[..n]).is_err() {
            return format_err("MP3 decoder rejected input");
        }
        while let Some(event) = decoder.next_event() {
            match event {
                Event::Format(fmt) => {
                    if !(1..=2).contains(&fmt.channels) {
                        return format_err(format!(
                            "unsupported MP3 channel count {} (mono/stereo only)",
                            fmt.channels
                        ));
                    }
                    sample_rate = fmt.sample_rate;
                    channels = u16::from(fmt.channels);
                }
                Event::Pcm(audio) => {
                    let ch = usize::from(audio.channels);
                    if ch == 0 || ch > 2 {
                        return format_err(format!(
                            "unsupported MP3 channel count {ch} (mono/stereo only)"
                        ));
                    }
                    if channels == 0 {
                        channels = audio.channels as u16;
                    } else if channels != audio.channels as u16 {
                        return format_err("MP3 channel count changed mid-stream");
                    }
                    for frame in audio.pcm.chunks_exact(ch) {
                        if out.len() >= MAX_SAMPLE_FRAMES {
                            full = true;
                            break;
                        }
                        let s = if ch == 2 {
                            (frame[0] + frame[1]) * 0.5
                        } else {
                            frame[0]
                        };
                        out.push(if s.is_finite() {
                            s.clamp(-1.0, 1.0)
                        } else {
                            0.0
                        });
                    }
                    if full {
                        break;
                    }
                }
                Event::Tag(_) | Event::End { .. } => {}
            }
        }
        if full || n == 0 {
            break;
        }
    }
    if out.is_empty() || sample_rate == 0 || channels == 0 {
        return format_err("MP3 contains no decodable Layer III audio");
    }
    Ok(AudioData {
        sample_rate,
        channels,
        bits_per_sample: 16,
        samples: out,
    })
}

/// Skip an optional ID3v2 tag before the FLAC stream and return the offset.
fn skip_flac_id3(file: &mut File) -> Result<u64> {
    let mut head = [0u8; 10];
    let mut got = 0usize;
    while got < head.len() {
        let n = file.read(&mut head[got..])?;
        if n == 0 {
            break;
        }
        got += n;
    }
    let skip = if got == head.len() && &head[..3] == b"ID3" {
        id3v2_len(&head) as u64
    } else {
        0
    };
    if skip > 0 {
        file.seek(SeekFrom::Start(skip))?;
    } else {
        file.seek(SeekFrom::Start(0))?;
    }
    Ok(skip)
}

fn flac_result<T>(result: std::result::Result<T, claxon::Error>) -> Result<T> {
    result.map_err(|e| crate::error::Ft2Error::Format(format!("FLAC decode error: {e}")))
}

fn load_flac_file(path: &Path) -> Result<AudioData> {
    let mut file = File::open(path)?;
    skip_flac_id3(&mut file)?;
    let mut reader = flac_result(claxon::FlacReader::new(file))?;
    let info = reader.streaminfo();
    let channels = info.channels;
    if channels == 0 || channels > 2 {
        return format_err(format!(
            "unsupported FLAC channel count {channels} (mono/stereo only)"
        ));
    }
    if info.sample_rate == 0 {
        return format_err("FLAC has zero sample rate");
    }
    if info.bits_per_sample == 0 || info.bits_per_sample > 32 {
        return format_err(format!(
            "unsupported FLAC bit depth {}",
            info.bits_per_sample
        ));
    }
    let bits = info.bits_per_sample as u16;
    let scale = 1.0f32 / (1u64 << (bits - 1)) as f32;
    let ch = channels as usize;
    let mut out = Vec::new();
    let mut sum = 0.0f32;
    let mut in_frame = 0usize;
    for sample in reader.samples() {
        let v = flac_result(sample)? as f32 * scale;
        sum += v;
        in_frame += 1;
        if in_frame == ch {
            out.push((sum / ch as f32).clamp(-1.0, 1.0));
            sum = 0.0;
            in_frame = 0;
            if out.len() >= MAX_SAMPLE_FRAMES {
                break;
            }
        }
    }
    if out.is_empty() {
        return format_err("FLAC contains no audio frames");
    }
    Ok(AudioData {
        sample_rate: info.sample_rate,
        channels: channels as u16,
        bits_per_sample: bits,
        samples: out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_audio_extensions_case_insensitively() {
        for name in ["a.wav", "a.WAVE", "loop.MP3", "take.FlaC"] {
            assert!(is_supported_audio_path(Path::new(name)), "{name}");
        }
        for name in ["a.txt", "a.ogg", "a.mp3.bak", "mp3"] {
            assert!(!is_supported_audio_path(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn id3v2_length_handles_flags_and_footer() {
        let mut tag = vec![b'I', b'D', b'3', 4, 0, 0];
        // Synchsafe size 0x0000007f = 127 bytes; total header+body = 137.
        tag.extend_from_slice(&[0, 0, 0, 0x7f]);
        assert_eq!(id3v2_len(&tag), 137);
        // Footer flag adds 10 bytes.
        tag[5] = 0x10;
        assert_eq!(id3v2_len(&tag), 147);
        assert_eq!(id3v2_len(b"\xFF\xFB\x90\x00"), 0);
    }

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    #[test]
    fn decodes_mp3_with_id3_and_flac_stereo_fixtures() {
        let mp3 = load_audio_file(&fixture("tone_mono.mp3")).unwrap();
        assert_eq!(mp3.sample_rate, 44100);
        assert_eq!(mp3.channels, 1);
        assert!(
            (2000..=2700).contains(&mp3.samples.len()),
            "unexpected mp3 frame count {}",
            mp3.samples.len()
        );
        let mp3_peak = mp3.samples.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(mp3_peak > 0.05, "mp3 peak too low: {mp3_peak}");
        assert!(mp3
            .samples
            .iter()
            .all(|s| s.is_finite() && (-1.0..=1.0).contains(s)));

        let flac = load_audio_file(&fixture("tone_stereo.flac")).unwrap();
        assert_eq!(flac.sample_rate, 44100);
        assert_eq!(flac.channels, 2);
        assert_eq!(flac.bits_per_sample, 16);
        assert_eq!(flac.samples.len(), 2205);
        let flac_peak = flac.samples.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(flac_peak > 0.05, "flac peak too low: {flac_peak}");
        assert!(flac
            .samples
            .iter()
            .all(|s| s.is_finite() && (-1.0..=1.0).contains(s)));
    }

    #[test]
    fn flac_with_leading_id3_tag_is_decoded() {
        let flac_bytes = std::fs::read(fixture("tone_stereo.flac")).unwrap();
        let mut tagged = Vec::new();
        tagged.extend_from_slice(b"ID3\x04\x00\x00\x00\x00\x00\x04");
        tagged.extend_from_slice(&[0, 0, 0, 0]);
        tagged.extend_from_slice(&flac_bytes);
        let path = std::env::temp_dir().join(format!(
            "loomtrak_tagged_{}_{}.flac",
            std::process::id(),
            "id3"
        ));
        std::fs::write(&path, tagged).unwrap();
        let decoded = load_audio_file(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(decoded.channels, 2);
        assert_eq!(decoded.samples.len(), 2205);
    }

    #[test]
    fn rejects_garbage_mp3_and_flac() {
        let dir = std::env::temp_dir().join(format!(
            "loomtrak_bad_audio_{}_{}",
            std::process::id(),
            "garbage"
        ));
        let _ = std::fs::create_dir_all(&dir);
        let mp3 = dir.join("bad.mp3");
        let flac = dir.join("bad.flac");
        std::fs::write(&mp3, b"not really an mp3").unwrap();
        std::fs::write(&flac, b"not really a flac").unwrap();
        let mp3_err = load_audio_file(&mp3).unwrap_err().to_string();
        let flac_err = load_audio_file(&flac).unwrap_err().to_string();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(mp3_err.contains("MP3"), "{mp3_err}");
        assert!(flac_err.contains("FLAC"), "{flac_err}");
    }
}
