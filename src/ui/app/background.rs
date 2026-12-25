//! Decoding work moved off the UI thread: opening a module (SID import and
//! large XM conversions can take seconds) and decoding dropped or selected
//! audio files. Worker threads hand finished results back through a channel;
//! `App::poll_background_io` applies them on the UI thread when ready.

use super::*;

impl App {
    pub(super) fn start_background_module_load(&mut self, path: PathBuf, autoplay: bool) {
        let (tx, rx) = std::sync::mpsc::channel();
        let worker_path = path.clone();
        std::thread::spawn(move || {
            let result = crate::load_module_with_notes(&worker_path).map_err(|e| e.to_string());
            let _ = tx.send(result);
        });
        self.pending_load = Some(PendingModuleLoad {
            path: path.clone(),
            autoplay,
            rx,
        });
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        self.set_status(format!("Loading '{name}'..."));
    }

    pub(super) fn start_background_audio_import(
        &mut self,
        paths: Vec<PathBuf>,
        group: bool,
        extra_errors: Vec<String>,
    ) {
        let (tx, rx) = std::sync::mpsc::channel();
        let worker_paths = paths.clone();
        std::thread::spawn(move || {
            let decoded = App::decode_audio_import_paths(&worker_paths);
            let _ = tx.send(decoded);
        });
        let count = paths.len();
        self.pending_audio_import = Some(PendingAudioImport {
            paths,
            group,
            extra_errors,
            rx,
        });
        self.set_status(format!("Importing {count} audio file(s)..."));
    }

    /// Take results that finished since the last frame and apply them.
    /// Returns whether anything changed on screen.
    pub fn poll_background_io(&mut self) -> bool {
        let mut changed = false;
        if let Some(pending) = &self.pending_load {
            match pending.rx.try_recv() {
                Ok(result) => {
                    if let Some(pending) = self.pending_load.take() {
                        self.apply_module_load(pending.path, pending.autoplay, result);
                        changed = true;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if let Some(pending) = self.pending_load.take() {
                        self.pending_drop_audio = None;
                        self.apply_module_load(
                            pending.path,
                            pending.autoplay,
                            Err("background loader stopped unexpectedly".into()),
                        );
                        changed = true;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(pending) = &self.pending_audio_import {
            match pending.rx.try_recv() {
                Ok((loaded, errors)) => {
                    if let Some(pending) = self.pending_audio_import.take() {
                        self.apply_audio_import(
                            pending.paths,
                            pending.group,
                            pending.extra_errors,
                            loaded,
                            errors,
                        );
                        changed = true;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if let Some(pending) = self.pending_audio_import.take() {
                        let mut errors = pending.extra_errors;
                        errors.push("background audio importer stopped unexpectedly".into());
                        self.apply_audio_import(
                            pending.paths,
                            pending.group,
                            errors,
                            vec![],
                            vec![],
                        );
                        changed = true;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        changed
    }

    /// Whether a background load or import is still running.
    pub fn background_io_pending(&self) -> bool {
        self.pending_load.is_some() || self.pending_audio_import.is_some()
    }
}
