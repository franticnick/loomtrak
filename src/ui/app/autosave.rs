//! Autosave of unsaved work so a crash, power loss or a killed process costs
//! at most a few seconds of editing.
//!
//! While a song has unsaved changes it is written to the autosave file every
//! [`AUTOSAVE_INTERVAL`], on a background thread (module data is cheap to
//! clone since sample PCM is shared). The file is removed when the work is
//! saved or discarded, so a file found at the next start means the previous
//! session did not end cleanly and its changes can be offered back.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::*;

/// Minimum time between two autosaves.
pub const AUTOSAVE_INTERVAL: Duration = Duration::from_secs(30);

impl App {
    /// Autosave unsaved work when due. Cheap enough to call every frame.
    pub fn autosave_tick(&mut self) {
        self.autosave_collect();
        if Instant::now() < self.autosave_due {
            return;
        }
        self.autosave_due = Instant::now() + AUTOSAVE_INTERVAL;
        self.autosave_now();
    }

    /// Autosave unsaved work right away (no-op when nothing needs saving or
    /// a write is still running).
    pub fn autosave_now(&mut self) {
        self.autosave_collect();
        let Some(path) = self.autosave_path.clone() else {
            return;
        };
        if self.autosave_write.is_some() {
            return;
        }
        let (modified, serial, module) = {
            let eng = self.lock();
            (
                eng.module.modified,
                eng.module.edit_serial(),
                eng.module.clone(),
            )
        };
        if !modified || serial == self.autosave_serial {
            return;
        }
        self.autosave_pending_serial = Some(serial);
        // The song file this work belongs to, so a recovery can save back
        // to it instead of asking for a new name.
        let original = module.path.clone();
        self.autosave_write = Some(std::thread::spawn(move || {
            let bytes = crate::project::encode_project(&module).map_err(|e| e.to_string())?;
            crate::write_file_atomic(&path, &bytes).map_err(|e| e.to_string())?;
            let sidecar = path.with_extension("path");
            match original {
                Some(original) => {
                    crate::write_file_atomic(&sidecar, original.to_string_lossy().as_bytes())
                }
                None => std::fs::remove_file(&sidecar).or_else(|e| {
                    if e.kind() == std::io::ErrorKind::NotFound {
                        Ok(())
                    } else {
                        Err(e)
                    }
                }),
            }
            .map_err(|e| e.to_string())
        }));
    }

    /// Take over the result of a finished background write.
    fn autosave_collect(&mut self) {
        let Some(handle) = self.autosave_write.as_ref() else {
            return;
        };
        if !handle.is_finished() {
            return;
        }
        self.autosave_join();
    }

    /// Join a running background write and report its result.
    fn autosave_join(&mut self) {
        let Some(handle) = self.autosave_write.take() else {
            return;
        };
        let pending_serial = self.autosave_pending_serial.take();
        let result: Result<(), String> = handle
            .join()
            .ok()
            .unwrap_or_else(|| Err("autosave thread panicked".into()));
        match result {
            Ok(()) => {
                if let Some(serial) = pending_serial {
                    self.autosave_serial = serial;
                }
            }
            Err(e) => self.set_status(format!("Autosave failed: {e}")),
        }
        if self.autosave_clear_when_done {
            self.autosave_remove_file();
        }
    }

    /// Wait for an in-flight autosave write to finish without removing the
    /// file (used by tests and before decisions that inspect the autosave).
    pub fn autosave_wait(&mut self) {
        self.autosave_join();
    }

    /// Remove the autosave because the work is saved or discarded. A write
    /// still running is allowed to finish and is then removed too.
    pub fn autosave_clear(&mut self) {
        self.autosave_clear_when_done = true;
        if self.autosave_write.is_none() {
            self.autosave_remove_file();
        }
    }

    fn autosave_remove_file(&mut self) {
        self.autosave_clear_when_done = false;
        if let Some(path) = &self.autosave_path {
            let _ = std::fs::remove_file(path);
            let _ = std::fs::remove_file(path.with_extension("path"));
        }
    }

    /// Wait for a running write, then remove the autosave (clean exit).
    pub fn autosave_finish(&mut self) {
        self.autosave_join();
        self.autosave_remove_file();
    }

    /// Offer to restore the autosave of a session that did not end cleanly.
    /// Returns whether a prompt is open. An unreadable autosave is removed.
    pub fn prompt_autosave_recovery(&mut self) -> bool {
        let Some(path) = self.autosave_path.clone() else {
            return false;
        };
        let data = match std::fs::read(&path) {
            Ok(data) => data,
            Err(_) => return false,
        };
        let saved = std::fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(format_time);
        if crate::project::parse_project(&data).is_err() {
            self.autosave_remove_file();
            return false;
        }
        let when = saved.unwrap_or_else(|| "unknown time".into());
        self.dialog = Some(Dialog::Confirm {
            title: "Crash recovery".into(),
            message: format!(
                "LoomTrak did not close properly last time.\nUnsaved changes from that session were kept\n(autosave of {when}).\nYes restores them, No discards them."
            ),
            action: ConfirmAction::RecoverAutosave,
        });
        true
    }

    /// Load the autosave as the current song, marked unsaved.
    pub fn recover_autosave(&mut self) {
        let Some(path) = self.autosave_path.clone() else {
            return;
        };
        let recovered = std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|data| crate::project::parse_project(&data).map_err(|e| e.to_string()));
        match recovered {
            Ok(mut module) => {
                module.path = std::fs::read_to_string(path.with_extension("path"))
                    .ok()
                    .map(PathBuf::from)
                    .filter(|p| p.is_file());
                module.modified = true;
                let folder = module
                    .path
                    .as_deref()
                    .and_then(|p| p.parent())
                    .map(Path::to_path_buf);
                {
                    let mut eng = self.lock();
                    eng.stop();
                    eng.set_module(module);
                }
                self.reset_song_edit_state();
                self.clamp_all();
                self.refresh_song_folder_nav();
                if let Some(folder) = folder {
                    self.last_dir = folder;
                }
                // Kept until the next autosave replaces it: a second crash
                // before that must not lose the recovered work.
                self.set_status("Recovered your unsaved changes - save the song to keep them");
            }
            Err(e) => {
                self.autosave_remove_file();
                self.dialog = Some(Dialog::Message {
                    title: "Recovery failed".into(),
                    lines: wrap_text(&format!("The autosave could not be restored: {e}"), 62),
                    error: true,
                });
            }
        }
    }
}

/// `YYYY-MM-DD HH:MM` in local time... the zone database is not linked, so
/// UTC is shown and labelled as such.
fn format_time(time: SystemTime) -> Option<String> {
    let secs = time.duration_since(UNIX_EPOCH).ok()?.as_secs();
    let (days, day_secs) = (secs / 86_400, secs % 86_400);
    let (hour, minute) = (day_secs / 3600, day_secs % 3600 / 60);
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02} UTC",
        if m <= 2 { y + 1 } else { y },
        m,
        d,
        hour,
        minute
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autosave_time_is_readable() {
        // 2026-12-25 15:04:05 UTC.
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_798_211_045);
        assert_eq!(format_time(t).as_deref(), Some("2026-12-25 15:04 UTC"));
        assert_eq!(
            format_time(SystemTime::UNIX_EPOCH).as_deref(),
            Some("1970-01-01 00:00 UTC")
        );
    }
}
