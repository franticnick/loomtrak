//! Startup Welcome dialog, project templates, recent projects, and background
//! GitHub release update checking/installation.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use super::*;
use crate::model::{Instrument, Module, JAM_SCALES};
use crate::updater::{self, InstallOutcome, ReleaseInfo};

pub const MAX_RECENT_PROJECTS: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading(String),
    Installed(String),
    Error(String),
}

pub enum UpdateEvent {
    Checked(Result<ReleaseInfo, String>),
    Finished(Result<InstallOutcome, String>),
}

pub const PROJECT_TEMPLATES: [(&str, &str); 4] = [
    ("Empty (4 ch)", "Blank classic tracker module"),
    ("Acid / Techno", "126 BPM, C Minor, LOOM3 + kit"),
    ("Chiptune / SID", "150 BPM, 4ch chip/SID setup"),
    ("Beat + Synth", "120 BPM, BOOM kit + starter"),
];

pub fn demo_song_path(idx: u8) -> Option<PathBuf> {
    let fname = match idx {
        0 => "midnight_acid.loomtrak",
        1 => "neon_circuit.loomtrak",
        _ => "firebreather.loomtrak",
    };
    let mut candidates = vec![PathBuf::from("demos").join(fname)];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("demos").join(fname));
            candidates.push(dir.join("../share/loomtrak/demos").join(fname));
            candidates.push(dir.join("../../demos").join(fname));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub fn build_template_module(idx: u8) -> Module {
    match idx {
        1 => {
            // Acid / Techno: BOOM kit + LOOM3 ACID, C Minor locked, 126 BPM.
            let mut m = Module::new(4);
            m.name = "Acid Sketch".into();
            m.bpm = 126;
            m.speed = 6;
            let minor = JAM_SCALES
                .iter()
                .position(|(n, _)| n == &"MINOR")
                .unwrap_or(1);
            m.set_song_scale(0, minor, true);
            let _ = crate::grid::create_from_kit(&mut m, 0, Some(0));
            let _ = crate::grid::create_loom3_acid(&mut m, None);
            if let Some(acid_idx) = m
                .grids
                .iter()
                .position(|g| crate::grid::grid_is_acid(&m, g))
            {
                let _ = crate::grid::generate_acid_line(&mut m, acid_idx, 0, 0, 42);
            }
            m.modified = false;
            m
        }
        2 => {
            // Chiptune / SID: 4ch, 150 BPM, 1 SID lead + 3 clean chip voices.
            let mut m = Module::new(4);
            m.name = "Chip Sketch".into();
            m.bpm = 150;
            m.speed = 6;
            let presets = ["Pulse Lead", "Square Bass", "Chip Lead"];
            for (slot, preset_name) in presets.iter().enumerate() {
                if let Some(pi) = (0..crate::synth::preset_count()).find(|&i| {
                    crate::synth::preset_info(i)
                        .name
                        .eq_ignore_ascii_case(preset_name)
                }) {
                    let params = crate::synth::preset_params(pi);
                    let mut smp = crate::synth::generate_sound(&params, preset_name);
                    smp.generator = Some(Box::new(params));
                    let mut ins = Instrument::default();
                    ins.name = (*preset_name).into();
                    ins.sample_map = [0; 96];
                    ins.samples.push(smp);
                    m.instruments[slot] = ins;
                }
            }
            let mut sid_ins = Instrument::default();
            sid_ins.name = "SID Lead".into();
            sid_ins.sid = Some(crate::model::SidPatch::default());
            m.instruments[3] = sid_ins;
            m.modified = false;
            m
        }
        3 => {
            // Beat + Synth: BOOM kit GRID + bass/lead/pad ready, 120 BPM.
            let mut m = Module::new(8);
            m.name = "Beat Sketch".into();
            m.bpm = 120;
            m.speed = 6;
            let _ = crate::grid::create_from_kit(&mut m, 0, Some(0));
            let base = m.grids.first().map(|g| g.columns.len()).unwrap_or(0);
            for (offset, preset_name) in ["Saw Bass", "Pulse Lead", "Warm Pad"].iter().enumerate() {
                let slot = (base + offset).min(MAX_INSTRUMENTS - 1);
                if m.instruments[slot].has_samples() {
                    continue;
                }
                if let Some(pi) = (0..crate::synth::preset_count()).find(|&i| {
                    crate::synth::preset_info(i)
                        .name
                        .eq_ignore_ascii_case(preset_name)
                }) {
                    let params = crate::synth::preset_params(pi);
                    let mut smp = crate::synth::generate_sound(&params, preset_name);
                    smp.generator = Some(Box::new(params));
                    let mut ins = Instrument::default();
                    ins.name = (*preset_name).into();
                    ins.sample_map = [0; 96];
                    ins.samples.push(smp);
                    m.instruments[slot] = ins;
                }
            }
            m.modified = false;
            m
        }
        _ => {
            let mut m = Module::new(4);
            m.name = "New Song".into();
            m.modified = false;
            m
        }
    }
}

impl App {
    pub fn open_welcome(&mut self) {
        self.dialog = Some(Dialog::Welcome);
        self.set_status(format!(
            "Welcome to LoomTrak v{} - Esc to close",
            updater::CURRENT_VERSION
        ));
    }

    pub fn welcome_toggle_show(&mut self) {
        self.show_welcome = !self.show_welcome;
        self.persist_settings();
        self.set_status(if self.show_welcome {
            "Welcome dialog will show on startup"
        } else {
            "Welcome dialog hidden on startup (click LoomTrak logo or Ctrl+Shift+W to open)"
        });
    }

    pub fn welcome_toggle_updates(&mut self) {
        self.check_updates_enabled = !self.check_updates_enabled;
        self.persist_settings();
        self.set_status(if self.check_updates_enabled {
            "Automatic startup update checks ON"
        } else {
            "Automatic startup update checks OFF"
        });
    }

    pub(crate) fn record_recent_project(&mut self, path: &Path) {
        if !path.is_file() {
            return;
        }
        let p = path.to_path_buf();
        self.recent_projects.retain(|x| x != &p);
        self.recent_projects.insert(0, p);
        self.recent_projects.truncate(MAX_RECENT_PROJECTS);
        self.persist_settings();
    }

    pub fn welcome_open_recent(&mut self, idx: usize) {
        let Some(path) = self.recent_projects.get(idx).cloned() else {
            return;
        };
        if !path.is_file() {
            self.recent_projects.retain(|p| p != &path);
            self.persist_settings();
            self.set_status(format!("File no longer exists: {}", path.display()));
            return;
        }
        self.dialog = None;
        self.load_module_from_opts(&path, false);
    }

    pub fn welcome_new_template(&mut self, idx: u8) {
        let module = build_template_module(idx);
        let label = PROJECT_TEMPLATES
            .get(idx as usize)
            .map(|(n, _)| *n)
            .unwrap_or("Template");
        {
            let mut eng = self.lock();
            eng.stop();
            eng.set_module(module);
        }
        self.reset_song_edit_state();
        self.clamp_all();
        self.screen = Screen::Pattern;
        self.song_folder_nav = None;
        self.title_scroll_epoch = Instant::now();
        self.import_notes.clear();
        self.autosave_clear();
        self.dialog = None;
        self.set_status(format!("Created project from template: {label}"));
    }

    pub fn welcome_open_demo(&mut self, idx: u8) {
        self.dialog = None;
        if let Some(path) = demo_song_path(idx) {
            self.load_module_from_opts(&path, false);
            return;
        }
        self.welcome_open_embedded_demo(idx);
    }

    /// Load a Welcome demo from the bytes embedded in the binary. Release
    /// packages and AppImages do not ship the repository `demos/` folder, so
    /// this is the path every downloaded build takes.
    pub fn welcome_open_embedded_demo(&mut self, idx: u8) {
        self.dialog = None;
        let (label, bytes) = match idx {
            0 => ("Midnight Acid", crate::demo::EMBEDDED_MIDNIGHT_ACID),
            1 => ("Neon Circuit", crate::demo::EMBEDDED_NEON_CIRCUIT),
            _ => ("Firebreather", crate::demo::EMBEDDED_FIREBREATHER),
        };
        match crate::project::parse_project(bytes) {
            Ok(module) => {
                let name = module.name.clone();
                self.stop_preview_if_active();
                self.clear_live_record_state();
                {
                    let mut eng = self.lock();
                    eng.stop();
                    eng.set_module(module);
                }
                self.reset_song_edit_state();
                self.clamp_all();
                self.refresh_song_folder_nav();
                self.title_scroll_epoch = Instant::now();
                self.import_notes.clear();
                self.screen = Screen::Pattern;
                self.autosave_clear();
                let shown = if name.is_empty() { label } else { &name };
                self.set_status(format!("Loaded demo '{shown}'"));
            }
            Err(e) => self.set_status(format!("Could not load built-in demo '{label}': {e}")),
        }
    }

    pub fn welcome_recover_autosave(&mut self) {
        self.dialog = None;
        self.recover_autosave();
    }

    pub fn welcome_discard_autosave(&mut self) {
        self.autosave_clear();
        self.set_status("Discarded previous unsaved session");
    }

    /// Start an automatic startup check only if the 24-hour cooldown expired.
    pub fn maybe_auto_update_check(&mut self) {
        let now = updater::now_unix_secs();
        if !updater::should_auto_check(self.last_update_check, now) {
            if let Some(tag) = self.last_update_tag.clone() {
                if updater::is_newer_version(&tag, updater::CURRENT_VERSION) {
                    self.update_status = UpdateStatus::Available(ReleaseInfo {
                        tag,
                        html_url: updater::RELEASES_PAGE_URL.to_string(),
                        asset: None,
                        sha256_url: None,
                    });
                } else {
                    self.update_status = UpdateStatus::UpToDate;
                }
            }
            return;
        }
        self.start_update_check();
    }

    /// Start a non-blocking GitHub release check.
    pub fn start_update_check(&mut self) {
        if matches!(
            self.update_status,
            UpdateStatus::Checking | UpdateStatus::Downloading(_)
        ) {
            return;
        }
        let (tx, rx): (mpsc::Sender<UpdateEvent>, Receiver<UpdateEvent>) = mpsc::channel();
        self.update_rx = Some(rx);
        self.update_status = UpdateStatus::Checking;
        thread::spawn(move || {
            let res = updater::check_latest_release();
            let _ = tx.send(UpdateEvent::Checked(res));
        });
    }

    /// Start downloading (and verifying/installing) the available update.
    pub fn start_update_install(&mut self) {
        let info = match &self.update_status {
            UpdateStatus::Available(info) => info.clone(),
            _ => return,
        };
        let (tx, rx) = mpsc::channel();
        let tag = info.tag.clone();
        self.update_rx = Some(rx);
        self.update_status = UpdateStatus::Downloading(tag);
        self.set_status("Downloading LoomTrak update...");
        thread::spawn(move || {
            let dir = updater::update_download_dir();
            let res = (|| {
                // Cached notices from the 24h cooldown don't store asset URLs;
                // resolve `latest.json` now before downloading.
                let resolved = if info.asset.is_none() {
                    updater::check_latest_release()?
                } else {
                    info
                };
                let dl = updater::download_and_verify(&resolved, &dir)?;
                updater::install_or_open(&dl)
            })();
            let _ = tx.send(UpdateEvent::Finished(res));
        });
    }

    pub fn open_update_release_page(&self) {
        let url = match &self.update_status {
            UpdateStatus::Available(info) => info.html_url.as_str(),
            _ => updater::RELEASES_PAGE_URL,
        };
        updater::open_url(url);
    }

    /// Poll background update check/download thread. Returns `true` when state changed.
    pub fn poll_update_events(&mut self) -> bool {
        let Some(rx) = self.update_rx.as_ref() else {
            return false;
        };
        let Ok(event) = rx.try_recv() else {
            return false;
        };
        self.update_rx = None;
        match event {
            UpdateEvent::Checked(Ok(info)) => {
                self.last_update_check = Some(updater::now_unix_secs());
                self.last_update_tag = Some(info.tag.clone());
                self.persist_settings();
                if updater::is_newer_version(&info.tag, updater::CURRENT_VERSION) {
                    let msg = format!(
                        "Update available: {} (current v{})",
                        info.tag,
                        updater::CURRENT_VERSION
                    );
                    self.update_status = UpdateStatus::Available(info);
                    self.set_status(msg);
                } else {
                    self.update_status = UpdateStatus::UpToDate;
                }
            }
            UpdateEvent::Checked(Err(e)) => {
                // Record attempt time even on failure so offline/shared-IP
                // machines don't retry on every single restart.
                self.last_update_check = Some(updater::now_unix_secs());
                self.persist_settings();
                self.update_status = UpdateStatus::Error(e);
            }
            UpdateEvent::Finished(Ok(outcome)) => match outcome {
                InstallOutcome::ReplacedRestartNeeded { path } => {
                    let msg = format!(
                        "Updated {} - restart LoomTrak to use the new version",
                        path.display()
                    );
                    self.update_status = UpdateStatus::Installed("Restart to finish".into());
                    self.set_status(msg.clone());
                    self.dialog = Some(Dialog::Message {
                        title: "Update installed".into(),
                        lines: wrap_text(&msg, 56),
                        error: false,
                    });
                }
                InstallOutcome::InstallerLaunched { path } => {
                    let msg = format!("Launched installer: {}", path.display());
                    self.update_status = UpdateStatus::Installed("Installer launched".into());
                    self.set_status(msg);
                }
                InstallOutcome::OpenedPackage { path } => {
                    let msg = format!("Opened package: {}", path.display());
                    self.update_status = UpdateStatus::Installed("Package opened".into());
                    self.set_status(msg);
                }
                InstallOutcome::ReadyManual { path, hint } => {
                    let msg = format!("Downloaded {}. Install with: {}", path.display(), hint);
                    self.update_status = UpdateStatus::Installed("Downloaded".into());
                    self.set_status("Update downloaded - see dialog for install command");
                    self.dialog = Some(Dialog::Message {
                        title: "Update ready to install".into(),
                        lines: wrap_text(&msg, 56),
                        error: false,
                    });
                }
            },
            UpdateEvent::Finished(Err(e)) => {
                self.update_status = UpdateStatus::Error(e.clone());
                self.set_status(format!("Update failed: {e}"));
                self.dialog = Some(Dialog::Message {
                    title: "Update failed".into(),
                    lines: wrap_text(&e, 56),
                    error: true,
                });
            }
        }
        true
    }
}
