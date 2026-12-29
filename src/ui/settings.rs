//! Per-user preferences kept between runs: the audio output device, window
//! size, last folder, bookmarks, scaling and motion comfort, and the MIDI
//! record-latency offset.
//!
//! The file is one `key = value` line per setting next to the theme file.
//! Unknown keys and malformed lines are ignored, so a file written by a
//! newer or older build still loads.

use std::io;
use std::path::{Path, PathBuf};

/// Largest remembered window size, so a display change cannot leave a
/// window that is bigger than any screen.
const MAX_WINDOW: (u32, u32) = (7680, 4320);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Output device by name; `None` follows the system default.
    pub audio_device: Option<String>,
    /// Recording input device by name; `None` follows the system default.
    pub input_audio_device: Option<String>,
    /// Outer window size in screen pixels (points on macOS).
    pub window_size: Option<(u32, u32)>,
    /// Folder the file browsers open in when no song folder is known.
    pub last_folder: Option<PathBuf>,
    /// Whether the window scales only by integer factors.
    pub integer_scale: Option<bool>,
    /// Whether decorative animation is switched off.
    pub reduced_motion: Option<bool>,
    /// Signed correction applied to MIDI record timing, in milliseconds.
    pub midi_latency_ms: Option<i32>,
    /// Fixed audio output buffer in frames; `None` picks automatically.
    pub audio_buffer: Option<u32>,
    /// File-browser bookmarks, in the order shown.
    pub bookmarks: Vec<PathBuf>,
    /// Recently opened or saved songs (most recent first).
    pub recent_projects: Vec<PathBuf>,
    /// Whether to show the Welcome dialog on startup (default `true`).
    pub show_welcome: Option<bool>,
    /// Whether to check GitHub for newer releases on startup (default `true`).
    pub check_updates: Option<bool>,
    /// Unix timestamp (seconds) of the last automatic/manual update check.
    pub last_update_check: Option<u64>,
    /// Latest release tag seen during the last successful update check.
    pub last_update_tag: Option<String>,
}

impl Settings {
    /// Per-user settings file, next to the theme file (`None` when there is
    /// no user configuration directory).
    pub fn default_path() -> Option<PathBuf> {
        super::theme::config_path().map(|p| p.with_file_name("settings"))
    }

    /// Load the per-user settings, or the defaults when the file is absent
    /// or unreadable.
    pub fn load_default() -> Settings {
        Self::default_path()
            .and_then(|path| Self::load(&path))
            .unwrap_or_default()
    }

    pub fn load(path: &Path) -> Option<Settings> {
        Self::parse(&std::fs::read_to_string(path).ok()?)
    }

    pub fn save_default(&self) -> io::Result<()> {
        let path = Self::default_path().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "no user config directory is available",
            )
        })?;
        self.save(&path)
    }

    pub fn parse(text: &str) -> Option<Settings> {
        let mut settings = Settings::default();
        let mut seen = false;
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim());
            match key {
                "audio_device" if !value.is_empty() => {
                    settings.audio_device = Some(value.to_string())
                }
                "input_audio_device" if !value.is_empty() => {
                    settings.input_audio_device = Some(value.to_string())
                }
                // A malformed value is skipped like an unknown key; the
                // rest of the file still loads.
                "window" => {
                    if let Some((w, h)) = value.split_once('x') {
                        if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) {
                            settings.window_size = Some((w, h));
                        }
                    }
                }
                "last_folder" if !value.is_empty() => {
                    settings.last_folder = Some(PathBuf::from(value));
                    seen = true;
                }
                "integer_scale" if !value.is_empty() => {
                    settings.integer_scale = value.parse().ok();
                }
                "reduced_motion" if !value.is_empty() => {
                    settings.reduced_motion = value.parse().ok();
                }
                "midi_latency_ms" if !value.is_empty() => {
                    settings.midi_latency_ms = value.parse().ok();
                }
                "audio_buffer" if !value.is_empty() => {
                    settings.audio_buffer = value.parse::<u32>().ok().filter(|&n| n > 0);
                }
                "bookmark" if !value.is_empty() => {
                    settings.bookmarks.push(PathBuf::from(value));
                    seen = true;
                }
                "recent" if !value.is_empty() => {
                    settings.recent_projects.push(PathBuf::from(value));
                    seen = true;
                }
                "show_welcome" if !value.is_empty() => {
                    settings.show_welcome = value.parse().ok();
                }
                "check_updates" if !value.is_empty() => {
                    settings.check_updates = value.parse().ok();
                }
                "last_update_check" if !value.is_empty() => {
                    settings.last_update_check = value.parse().ok();
                }
                "last_update_tag" if !value.is_empty() => {
                    settings.last_update_tag = Some(value.to_string());
                }
                // Unknown keys belong to another build; skip them.
                _ => continue,
            }
            seen = seen
                || settings.audio_device.is_some()
                || settings.input_audio_device.is_some()
                || settings.window_size.is_some()
                || settings.integer_scale.is_some()
                || settings.reduced_motion.is_some()
                || settings.midi_latency_ms.is_some()
                || settings.audio_buffer.is_some()
                || settings.show_welcome.is_some()
                || settings.check_updates.is_some()
                || settings.last_update_check.is_some()
                || settings.last_update_tag.is_some();
        }
        seen.then_some(settings)
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        if let Some(device) = &self.audio_device {
            push(&mut out, "audio_device", device);
        }
        if let Some(device) = &self.input_audio_device {
            push(&mut out, "input_audio_device", device);
        }
        if let Some((w, h)) = self.window_size {
            push(&mut out, "window", &format!("{w}x{h}"));
        }
        if let Some(folder) = &self.last_folder {
            push(&mut out, "last_folder", &folder.to_string_lossy());
        }
        if let Some(flag) = self.integer_scale {
            push(&mut out, "integer_scale", &flag.to_string());
        }
        if let Some(flag) = self.reduced_motion {
            push(&mut out, "reduced_motion", &flag.to_string());
        }
        if let Some(ms) = self.midi_latency_ms {
            push(&mut out, "midi_latency_ms", &ms.to_string());
        }
        if let Some(frames) = self.audio_buffer {
            push(&mut out, "audio_buffer", &frames.to_string());
        }
        if let Some(flag) = self.show_welcome {
            push(&mut out, "show_welcome", &flag.to_string());
        }
        if let Some(flag) = self.check_updates {
            push(&mut out, "check_updates", &flag.to_string());
        }
        if let Some(ts) = self.last_update_check {
            push(&mut out, "last_update_check", &ts.to_string());
        }
        if let Some(tag) = &self.last_update_tag {
            push(&mut out, "last_update_tag", tag);
        }
        for bookmark in &self.bookmarks {
            push(&mut out, "bookmark", &bookmark.to_string_lossy());
        }
        for recent in &self.recent_projects {
            push(&mut out, "recent", &recent.to_string_lossy());
        }
        out
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        crate::write_file_atomic(path, self.to_text().as_bytes())
    }

    /// Window size to open with: the remembered one, or `fallback` when
    /// none is usable. Sizes below `minimum` or above the maximum supported
    /// display dimensions are ignored.
    pub fn window_size_or(&self, minimum: (u32, u32), fallback: (u32, u32)) -> (u32, u32) {
        match self.window_size {
            Some((w, h))
                if w >= minimum.0 && h >= minimum.1 && w <= MAX_WINDOW.0 && h <= MAX_WINDOW.1 =>
            {
                (w, h)
            }
            _ => fallback,
        }
    }

    /// Add a bookmark in front of the others, dropping duplicates and the
    /// oldest beyond `limit`.
    pub fn push_bookmark(&mut self, path: PathBuf, limit: usize) {
        self.bookmarks.retain(|p| p != &path);
        self.bookmarks.insert(0, path);
        if self.bookmarks.len() > limit {
            self.bookmarks.truncate(limit);
        }
    }

    /// Add a recent project in front of the others, dropping duplicates and
    /// entries beyond `limit`.
    pub fn push_recent(&mut self, path: PathBuf, limit: usize) {
        self.recent_projects.retain(|p| p != &path);
        self.recent_projects.insert(0, path);
        if self.recent_projects.len() > limit {
            self.recent_projects.truncate(limit);
        }
    }
}

fn push(out: &mut String, key: &str, value: &str) {
    // A line break cannot be stored on one line; such values are skipped.
    if value.contains('\n') || value.is_empty() {
        return;
    }
    out.push_str(key);
    out.push('=');
    out.push_str(value);
    out.push('\n');
}

/// Load the settings, let `change` edit them and write them back. Failures
/// (read-only home, missing config directory) are ignored: preferences are
/// best effort and must never interrupt the program.
pub fn update(path: &Path, change: impl FnOnce(&mut Settings)) {
    let mut settings = Settings::load(path).unwrap_or_default();
    change(&mut settings);
    let _ = settings.save(path);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Settings {
        Settings {
            audio_device: Some("STAR 8 (hw:2,0)".into()),
            input_audio_device: Some("USB Audio Device".into()),
            window_size: Some((1440, 900)),
            last_folder: Some(PathBuf::from("/home/me/tunes=live")),
            integer_scale: Some(true),
            reduced_motion: Some(false),
            midi_latency_ms: Some(-12),
            audio_buffer: Some(2048),
            bookmarks: vec![PathBuf::from("/a"), PathBuf::from("/b c")],
            recent_projects: vec![PathBuf::from("/songs/one.loomtrak")],
            show_welcome: Some(true),
            check_updates: Some(false),
            last_update_check: Some(1_798_000_000),
            last_update_tag: Some("v1.0.4".into()),
        }
    }

    #[test]
    fn settings_round_trip_through_text_and_file() {
        let text = sample().to_text();
        assert_eq!(Settings::parse(&text), Some(sample()));
        // Unknown keys and junk lines are ignored, known ones still load.
        let text = format!("# comment\nfuture_key = 1\n{text}window = oops\n");
        let loaded = Settings::parse(&text).unwrap();
        assert_eq!(loaded, sample());
        // A file with nothing recognizable yields the defaults.
        assert_eq!(Settings::parse(""), None);
        assert_eq!(Settings::parse("nothing here"), None);
        // A file containing only audio_buffer must still load.
        assert_eq!(
            Settings::parse("audio_buffer=2048\n").and_then(|s| s.audio_buffer),
            Some(2048)
        );
        // The remembered recording input device loads on its own too.
        assert_eq!(
            Settings::parse("input_audio_device=USB Audio Device\n")
                .and_then(|s| s.input_audio_device),
            Some("USB Audio Device".into())
        );

        let dir = std::env::temp_dir().join(format!("loomtrak_settings_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("nested").join("settings");
        assert_eq!(Settings::load(&path), None);
        sample().save(&path).unwrap();
        assert_eq!(Settings::load(&path), Some(sample()));
        update(&path, |s| {
            s.audio_device = None;
            s.midi_latency_ms = Some(5);
        });
        let mut expected = sample();
        expected.audio_device = None;
        expected.midi_latency_ms = Some(5);
        assert_eq!(Settings::load(&path), Some(expected));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn window_size_falls_back_when_unusable() {
        let mut settings = Settings::default();
        assert_eq!(settings.window_size_or((960, 540), (960, 540)), (960, 540));
        for (w, h) in [(959, 540), (960, 539), (0, 0), (99999, 600)] {
            settings.window_size = Some((w, h));
            assert_eq!(
                settings.window_size_or((960, 540), (960, 540)),
                (960, 540),
                "{w}x{h}"
            );
        }
        settings.window_size = Some((1440, 1000));
        assert_eq!(
            settings.window_size_or((960, 540), (960, 540)),
            (1440, 1000)
        );
    }

    #[test]
    fn bookmarks_keep_the_newest_first_without_duplicates() {
        let mut settings = Settings::default();
        for p in ["/a", "/b", "/c", "/a"] {
            settings.push_bookmark(PathBuf::from(p), 3);
        }
        let names: Vec<_> = settings
            .bookmarks
            .iter()
            .map(|p| p.to_str().unwrap())
            .collect();
        assert_eq!(names, ["/a", "/c", "/b"]);
    }

    #[test]
    fn values_with_line_breaks_are_dropped_instead_of_corrupting_the_file() {
        let mut settings = Settings::default();
        settings.audio_device = Some("two\nlines".into());
        assert_eq!(settings.to_text(), "");
    }
}
