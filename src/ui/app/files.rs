//! `impl App` methods extracted from the monolithic app module.

use super::*;
use crate::ui::input::file_scroll_into_view;

/// Short summary of the song data that only `.loomtrak` projects store and an
/// XM/MOD export drops (arranger lanes, GRID instruments, groups, Sound
/// Lab/SID recipes), or `None` when an XM save would keep everything.
pub(super) fn project_only_data_note(module: &Module) -> Option<String> {
    let mut notes: Vec<&'static str> = Vec::new();
    if module.has_arranger_overrides() {
        notes.push("arranger flattened");
    }
    if !module.grids.is_empty() {
        notes.push("GRID defs");
    }
    if !module.channel_groups.is_empty() || !module.instrument_groups.is_empty() {
        notes.push("groups");
    }
    let has_recipes = module
        .instruments
        .iter()
        .any(|i| i.sid.is_some() || i.samples.iter().any(|s| s.generator.is_some()));
    if has_recipes {
        notes.push("Sound Lab/SID baked");
    }
    if module
        .instruments
        .iter()
        .any(|i| i.samples.iter().any(|s| s.data.is_stereo()))
    {
        notes.push("stereo samples downmixed");
    }
    if module.instruments.iter().any(|i| {
        i.samples
            .iter()
            .any(|s| s.frames() > crate::model::EXPORT_MAX_SAMPLE_FRAMES)
    }) {
        notes.push("long samples truncated");
    }
    if !module.mixer.is_default() {
        notes.push("mixer/limiter");
    }
    if module.master_fx != MasterFx::default() {
        notes.push("Master FX");
    }
    if !crate::routing::routing_is_default(module) {
        notes.push("routing/automation");
    }
    if module.scale_root_pc() != 0
        || module.scale_idx() != 0
        || module.scale_lock
        || !module.custom_scales.is_empty()
    {
        notes.push("scale");
    }
    (!notes.is_empty()).then(|| notes.join(", "))
}

/// Resolve a file-browser directory to an absolute path. Relative paths can
/// come from a relative song path at launch, a typed relative location, or an
/// old bookmark; leaving them relative makes `..` resolve to an empty parent.
fn absolute_dir(dir: &Path) -> PathBuf {
    if dir.is_absolute() {
        dir.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(dir)
    } else if dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        dir.to_path_buf()
    }
}

impl App {
    pub fn module_display_name(&self) -> String {
        let __engine_arc = Arc::clone(&self.engine);
        let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        if eng.module.name.is_empty() {
            "untitled".to_string()
        } else {
            eng.module.name.clone()
        }
    }

    pub fn sanitize_filename(s: &str, default: &str, ext: &str) -> String {
        let mut out: String = s
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        out = out.trim().replace(' ', "_");
        if out.is_empty() {
            out = default.to_string();
        }
        if !out.to_lowercase().ends_with(ext) {
            out.push_str(ext);
        }
        out
    }

    pub fn default_save_name(&self) -> String {
        let name = self.module_display_name();
        Self::sanitize_filename(&name, "untitled", ".xm")
    }

    pub fn default_save_project_name(&self) -> String {
        let name = self.module_display_name();
        Self::sanitize_filename(&name, "untitled", ".loomtrak")
    }

    pub fn default_export_name(&self) -> String {
        let name = self.module_display_name();
        Self::sanitize_filename(&name, "song", ".wav")
    }

    pub fn default_export_pattern_name(&self) -> String {
        let name = self.module_display_name();
        let full = Self::sanitize_filename(&name, "song", ".wav");
        let stem = full.strip_suffix(".wav").unwrap_or("song");
        let pat = {
            let eng = self.lock();
            self.current_pattern_index(&eng.module)
        };
        format!("{stem}_P{pat:02X}.wav")
    }

    pub fn default_export_mod_name(&self) -> String {
        let name = self.module_display_name();
        Self::sanitize_filename(&name, "song", ".mod")
    }

    pub fn open_file_browser(&mut self, mode: FileMode) {
        let raw_dir = if self.last_dir.is_dir() {
            self.last_dir.clone()
        } else {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        };
        let dir = absolute_dir(&raw_dir);
        let filename = match mode {
            FileMode::SaveModule => self.default_save_name(),
            FileMode::SaveProject => self.default_save_project_name(),
            FileMode::ExportWav => self.default_export_name(),
            FileMode::ExportPatternWav => self.default_export_pattern_name(),
            FileMode::ExportMod => self.default_export_mod_name(),
            FileMode::ExportMidi => self.default_midi_export_name(),
            _ => String::new(),
        };
        let mut state = FileState {
            mode,
            dir: dir.clone(),
            entries: Vec::new(),
            selected: 0,
            scroll: 0,
            filename_cursor: filename.chars().count(),
            filename,
            filename_focus: matches!(
                mode,
                FileMode::SaveModule
                    | FileMode::SaveProject
                    | FileMode::ExportWav
                    | FileMode::ExportPatternWav
                    | FileMode::ExportMod
                    | FileMode::ExportMidi
            ),
            location: dir.display().to_string(),
            location_cursor: 0,
            location_focus: false,
            error: None,
            marked: Vec::new(),
            anchor: 0,
            group_import: false,
            import_as_new: false,
        };
        state.location_cursor = state.location_char_len();
        Self::refresh_file_entries(&mut state);
        self.dialog = Some(Dialog::File(state));
    }

    pub fn file_matches_mode(mode: FileMode, name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        match mode {
            FileMode::OpenModule => is_module_filename(name),
            FileMode::ImportSid => lower.ends_with(".sid"),
            FileMode::SaveModule => lower.ends_with(".xm"),
            FileMode::SaveProject => lower.ends_with(".loomtrak"),
            FileMode::ExportWav | FileMode::ExportPatternWav => lower.ends_with(".wav"),
            FileMode::ImportSample => {
                audiofile::is_supported_audio_path(std::path::Path::new(name))
            }
            FileMode::ExportMod => lower.ends_with(".mod"),
            FileMode::ExportMidi => lower.ends_with(".mid") || lower.ends_with(".midi"),
        }
    }

    pub fn refresh_file_entries(state: &mut FileState) {
        state.dir = absolute_dir(&state.dir);
        let mut entries = Vec::new();
        if let Some(parent) = state.dir.parent().filter(|p| !p.as_os_str().is_empty()) {
            entries.push(FileEntry {
                name: "..".into(),
                path: parent.to_path_buf(),
                is_dir: true,
            });
        }
        let mut dirs: Vec<FileEntry> = Vec::new();
        let mut files: Vec<FileEntry> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&state.dir) {
            for e in rd.flatten() {
                let path = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let is_dir = path.is_dir();
                if is_dir {
                    dirs.push(FileEntry {
                        name,
                        path,
                        is_dir: true,
                    });
                } else if Self::file_matches_mode(state.mode, &name)
                    || state.mode == FileMode::SaveModule
                        && name.to_ascii_lowercase().ends_with(".xm")
                {
                    files.push(FileEntry {
                        name,
                        path,
                        is_dir: false,
                    });
                }
            }
        }
        dirs.sort_by(|a, b| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        });
        files.sort_by(|a, b| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        });
        entries.extend(dirs);
        entries.extend(files);
        state.entries = entries;
        state.selected = state.selected.min(state.entries.len().saturating_sub(1));
        state.marked = vec![false; state.entries.len()];
        state.anchor = state.selected;
        state.error = None;
    }

    pub fn file_cancel(&mut self) {
        self.dialog = None;
        self.pending_quit_after_save = false;
        self.set_status("Cancelled");
    }

    pub fn file_confirm(&mut self) {
        let import_mode = matches!(
            self.dialog.as_ref(),
            Some(Dialog::File(state)) if state.mode == FileMode::ImportSample
        );
        if import_mode {
            let (selected_entry, marked_paths, import_as_new, group_import) =
                match self.dialog.as_ref() {
                    Some(Dialog::File(state)) => (
                        state.entries.get(state.selected).cloned(),
                        state
                            .entries
                            .iter()
                            .enumerate()
                            .filter(|(i, e)| {
                                !e.is_dir && state.marked.get(*i).copied().unwrap_or(false)
                            })
                            .map(|(_, e)| e.path.clone())
                            .collect::<Vec<_>>(),
                        state.import_as_new,
                        state.group_import,
                    ),
                    _ => unreachable!(),
                };
            if marked_paths.is_empty() {
                if let Some(entry) = selected_entry {
                    if entry.is_dir {
                        self.file_enter_dir(entry.path);
                    } else {
                        self.dialog = None;
                        if import_as_new {
                            self.import_audio_as_new_instruments(vec![entry.path], false);
                        } else {
                            self.import_sample_from(entry.path);
                        }
                    }
                }
            } else {
                self.dialog = None;
                if import_as_new {
                    self.import_audio_as_new_instruments(marked_paths, group_import);
                } else if marked_paths.len() == 1 {
                    if let Some(path) = marked_paths.into_iter().next() {
                        self.import_sample_from(path);
                    }
                } else {
                    self.import_samples_into_current(marked_paths);
                }
            }
            return;
        }
        let Some(Dialog::File(state)) = self.dialog.as_mut() else {
            return;
        };
        match state.mode {
            FileMode::SaveModule
            | FileMode::SaveProject
            | FileMode::ExportWav
            | FileMode::ExportPatternWav
            | FileMode::ExportMod
            | FileMode::ExportMidi => {
                let fname = state.filename.trim().to_string();
                if fname.is_empty() {
                    state.error = Some("Enter a file name".into());
                    return;
                }
                if fname.contains('/') || fname.contains('\\') || fname == "." || fname == ".." {
                    state.error = Some("File name must not contain path separators".into());
                    return;
                }
                let ext = match state.mode {
                    FileMode::SaveModule => ".xm",
                    FileMode::SaveProject => ".loomtrak",
                    FileMode::ExportMod => ".mod",
                    FileMode::ExportMidi => ".mid",
                    _ => ".wav",
                };
                let mut fname = fname;
                if !fname.to_ascii_lowercase().ends_with(ext) {
                    fname.push_str(ext);
                }
                let path = state.dir.join(&fname);
                let mode = state.mode;
                if path.exists() {
                    self.dialog = Some(Dialog::Confirm {
                        title: "Confirm overwrite".into(),
                        message: format!("{} already exists.\nOverwrite it?", path.display()),
                        action: ConfirmAction::SaveOverwrite { path, mode },
                    });
                } else {
                    self.dialog = None;
                    self.perform_save(path, mode);
                }
            }
            FileMode::OpenModule | FileMode::ImportSid => {
                if let Some(entry) = state.entries.get(state.selected).cloned() {
                    if entry.is_dir {
                        self.file_enter_dir(entry.path);
                    } else {
                        self.dialog = None;
                        self.confirm_or_open_module(entry.path);
                    }
                }
            }
            FileMode::ImportSample => {}
        }
    }

    pub fn file_enter_dir(&mut self, dir: PathBuf) {
        if let Some(Dialog::File(state)) = self.dialog.as_mut() {
            state.dir = absolute_dir(&dir);
            state.selected = 0;
            state.scroll = 0;
            state.anchor = 0;
            Self::refresh_file_entries(state);
        }
    }

    /// Start editing the typed path (Ctrl+L or clicking the DIR line).
    pub fn file_focus_location(&mut self) {
        if let Some(Dialog::File(state)) = self.dialog.as_mut() {
            let dir = state.dir.display().to_string();
            state.location_set(dir);
            state.location_focus = true;
            state.filename_focus = false;
            state.error = None;
        }
    }

    /// Go to the typed path: a directory becomes the current folder; a file
    /// is selected (Open/Import) or pre-fills the file name (Save/Export).
    pub fn file_submit_location(&mut self) {
        let Some(Dialog::File(state)) = self.dialog.as_ref() else {
            return;
        };
        let raw = state.location.trim().to_string();
        let base = state.dir.clone();
        let mode = state.mode;
        let filename_mode = matches!(
            mode,
            FileMode::SaveModule
                | FileMode::SaveProject
                | FileMode::ExportWav
                | FileMode::ExportPatternWav
                | FileMode::ExportMod
        );
        if raw.is_empty() {
            if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                state.location_focus = false;
            }
            return;
        }
        let expanded = if let Some(rest) = raw.strip_prefix("~/") {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join(rest))
                .unwrap_or_else(|| PathBuf::from(&raw))
        } else if raw == "~" {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(&raw))
        } else {
            PathBuf::from(&raw)
        };
        let path = if expanded.is_absolute() {
            expanded
        } else {
            base.join(expanded)
        };
        if path.is_dir() {
            self.file_enter_dir(path);
            if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                state.location_focus = false;
                state.location_set(state.dir.display().to_string());
                state.error = None;
            }
            return;
        }
        if path.is_file() {
            let parent = path.parent().map(Path::to_path_buf).unwrap_or(base);
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.file_enter_dir(parent);
            if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                state.location_focus = false;
                state.error = None;
                let idx = state
                    .entries
                    .iter()
                    .position(|e| !e.is_dir && e.name == name)
                    .unwrap_or(0);
                state.selected = idx;
                state.location_set(state.dir.display().to_string());
                if filename_mode || !state.entries.iter().any(|e| !e.is_dir && e.name == name) {
                    state.set_filename(name);
                    state.filename_focus = filename_mode;
                }
                state.filename_focus = filename_mode && state.filename_focus;
                file_scroll_into_view(state);
            }
            return;
        }
        // A file name in an existing folder: Save/Export can use it.
        let parent = path.parent().map(Path::to_path_buf);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if filename_mode && !name.is_empty() && parent.as_ref().is_some_and(|p| p.is_dir()) {
            self.file_enter_dir(parent.unwrap());
            if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                state.location_focus = false;
                state.set_filename(name);
                state.filename_focus = true;
                state.error = None;
                state.location_set(state.dir.display().to_string());
            }
            return;
        }
        if let Some(Dialog::File(state)) = self.dialog.as_mut() {
            state.error = Some(format!("Not found: {}", path.display()));
        }
    }

    /// Keyboard/mouse path editing controls for the location field.
    pub fn file_location_move(&mut self, delta: i32) {
        if let Some(Dialog::File(state)) = self.dialog.as_mut() {
            state.location_move_cursor(delta);
        }
    }

    pub fn file_location_home(&mut self) {
        if let Some(Dialog::File(state)) = self.dialog.as_mut() {
            state.location_cursor = 0;
        }
    }

    pub fn file_location_end(&mut self) {
        if let Some(Dialog::File(state)) = self.dialog.as_mut() {
            state.location_cursor = state.location_char_len();
        }
    }

    pub fn file_location_backspace(&mut self) {
        if let Some(Dialog::File(state)) = self.dialog.as_mut() {
            state.location_backspace();
            state.error = None;
        }
    }

    pub fn file_location_delete(&mut self) {
        if let Some(Dialog::File(state)) = self.dialog.as_mut() {
            state.location_delete();
            state.error = None;
        }
    }

    pub fn file_location_cancel(&mut self) {
        if let Some(Dialog::File(state)) = self.dialog.as_mut() {
            state.location_focus = false;
            state.error = None;
            let dir = state.dir.display().to_string();
            state.location_set(dir);
        }
    }

    /// Add the current directory to the bookmarks, or remove it when it is
    /// already bookmarked (`B` or the panel button).
    pub fn file_bookmark_toggle(&mut self) {
        let dir = match self.dialog.as_ref() {
            Some(Dialog::File(state)) => state.dir.clone(),
            _ => return,
        };
        if let Some(pos) = self.bookmarks.iter().position(|p| p == &dir) {
            self.bookmarks.remove(pos);
            self.set_status(format!("Bookmark removed: {}", dir.display()));
        } else {
            self.bookmarks.insert(0, dir.clone());
            self.bookmarks.truncate(FILE_BOOKMARK_ROWS);
            self.set_status(format!("Bookmarked: {}", dir.display()));
        }
        self.save_bookmarks();
    }

    pub fn file_bookmark_go(&mut self, idx: usize) {
        let Some(dir) = self.bookmarks.get(idx).cloned() else {
            return;
        };
        if dir.is_dir() {
            self.file_enter_dir(dir);
            if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                state.location_focus = false;
                state.location_set(state.dir.display().to_string());
                state.error = None;
            }
        } else if let Some(Dialog::File(state)) = self.dialog.as_mut() {
            state.error = Some(format!("Bookmark folder not found: {}", dir.display()));
        }
    }

    pub fn file_bookmark_remove(&mut self, idx: usize) {
        if idx < self.bookmarks.len() {
            let dir = self.bookmarks.remove(idx);
            self.set_status(format!("Bookmark removed: {}", dir.display()));
            self.save_bookmarks();
        }
    }

    fn save_bookmarks(&self) {
        if let Some(path) = &self.settings_path {
            let bookmarks = self.bookmarks.clone();
            crate::ui::settings::update(path, |s| {
                s.bookmarks = bookmarks;
            });
        }
    }

    pub fn file_go_parent(&mut self) {
        let parent = match self.dialog.as_ref() {
            Some(Dialog::File(state)) => {
                let dir = absolute_dir(&state.dir);
                dir.parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(Path::to_path_buf)
            }
            _ => None,
        };
        if let Some(p) = parent {
            self.file_enter_dir(p);
        }
    }

    /// Turn a Save/Export file dialog into the Open module/project dialog in
    /// place (same folder and dialog).
    pub fn file_switch_to_load(&mut self) {
        let switched = if let Some(Dialog::File(state)) = self.dialog.as_mut() {
            if state.mode == FileMode::OpenModule {
                false
            } else {
                state.mode = FileMode::OpenModule;
                state.filename.clear();
                state.filename_cursor = 0;
                state.filename_focus = false;
                state.location_focus = false;
                state.selected = 0;
                state.scroll = 0;
                state.error = None;
                state.group_import = false;
                state.import_as_new = false;
                Self::refresh_file_entries(state);
                true
            }
        } else {
            false
        };
        if switched {
            self.pending_quit_after_save = false;
            self.set_status("File dialog: choose a module or project to load");
        }
    }

    pub fn file_click_entry(&mut self, idx: usize) {
        self.file_click_entry_modified(idx, false, false);
    }

    /// Click a file-list row. In the audio import dialog plain click selects,
    /// Ctrl-click toggles a row, and Shift-click selects a range; other modes
    /// keep their original single-click open/save-name behavior.
    pub fn file_click_entry_modified(&mut self, idx: usize, shift: bool, ctrl: bool) {
        let Some(Dialog::File(state)) = self.dialog.as_ref() else {
            return;
        };
        let mode = state.mode;
        let Some(entry) = state.entries.get(idx).cloned() else {
            return;
        };
        if mode == FileMode::ImportSample && !entry.is_dir {
            let total = state.entries.len();
            let is_file: Vec<bool> = state.entries.iter().map(|e| !e.is_dir).collect();
            let anchor = state.anchor.min(total.saturating_sub(1));
            let Some(Dialog::File(state)) = self.dialog.as_mut() else {
                return;
            };
            if shift {
                let (lo, hi) = if anchor <= idx {
                    (anchor, idx)
                } else {
                    (idx, anchor)
                };
                for (i, mark) in state.marked.iter_mut().enumerate() {
                    *mark = i >= lo && i <= hi && is_file.get(i).copied().unwrap_or(false);
                }
                state.selected = idx;
            } else if ctrl {
                let mark = !state.marked.get(idx).copied().unwrap_or(false);
                if let Some(m) = state.marked.get_mut(idx) {
                    *m = mark;
                }
                state.selected = idx;
                state.anchor = idx;
            } else {
                for mark in state.marked.iter_mut() {
                    *mark = false;
                }
                if let Some(m) = state.marked.get_mut(idx) {
                    *m = true;
                }
                state.selected = idx;
                state.anchor = idx;
            }
            state.filename_focus = false;
            state.error = None;
            file_scroll_into_view(state);
            return;
        }
        let Some(Dialog::File(state)) = self.dialog.as_mut() else {
            return;
        };
        state.selected = idx;
        match state.mode {
            FileMode::OpenModule | FileMode::ImportSid => {
                if entry.is_dir {
                    self.file_enter_dir(entry.path);
                } else {
                    self.dialog = None;
                    self.confirm_or_open_module(entry.path);
                }
            }
            FileMode::ImportSample => {
                if entry.is_dir {
                    self.file_enter_dir(entry.path);
                }
            }
            FileMode::SaveModule
            | FileMode::SaveProject
            | FileMode::ExportWav
            | FileMode::ExportPatternWav
            | FileMode::ExportMod
            | FileMode::ExportMidi => {
                if entry.is_dir {
                    self.file_enter_dir(entry.path);
                } else {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.set_filename(entry.name.clone());
                        state.filename_focus = true;
                        state.error = None;
                    }
                }
            }
        }
    }

    /// Move the file-dialog cursor; in audio import mode Shift extends the
    /// marked range, otherwise the cursor file becomes the only selection.
    pub fn file_select_move(&mut self, new_selected: usize, shift: bool) {
        let Some(Dialog::File(state)) = self.dialog.as_mut() else {
            return;
        };
        let total = state.entries.len();
        let new = new_selected.min(total.saturating_sub(1));
        state.selected = new;
        state.filename_focus = false;
        if state.mode == FileMode::ImportSample && total > 0 {
            let is_file: Vec<bool> = state.entries.iter().map(|e| !e.is_dir).collect();
            if shift {
                let anchor = state.anchor.min(total - 1);
                let (lo, hi) = if anchor <= new {
                    (anchor, new)
                } else {
                    (new, anchor)
                };
                for (i, mark) in state.marked.iter_mut().enumerate() {
                    *mark = i >= lo && i <= hi && is_file.get(i).copied().unwrap_or(false);
                }
            } else {
                state.anchor = new;
                for mark in state.marked.iter_mut() {
                    *mark = false;
                }
                if is_file.get(new).copied().unwrap_or(false) {
                    if let Some(m) = state.marked.get_mut(new) {
                        *m = true;
                    }
                }
            }
            state.error = None;
        }
        file_scroll_into_view(state);
    }

    /// Toggle the current file row's mark in audio import mode (Space).
    pub fn file_toggle_mark_current(&mut self) {
        let Some(Dialog::File(state)) = self.dialog.as_mut() else {
            return;
        };
        if state.mode != FileMode::ImportSample {
            return;
        }
        let Some(entry) = state.entries.get(state.selected) else {
            return;
        };
        if entry.is_dir {
            return;
        }
        let idx = state.selected;
        if let Some(mark) = state.marked.get_mut(idx) {
            *mark = !*mark;
        }
        state.anchor = idx;
        state.error = None;
    }

    /// Mark every audio file in the current folder (Ctrl+A).
    pub fn file_select_all_audio(&mut self) {
        let Some(Dialog::File(state)) = self.dialog.as_mut() else {
            return;
        };
        if state.mode != FileMode::ImportSample {
            return;
        }
        for (i, mark) in state.marked.iter_mut().enumerate() {
            *mark = state.entries.get(i).is_some_and(|entry| !entry.is_dir);
        }
        state.anchor = 0;
        state.error = None;
    }

    /// Toggle grouping imported instruments in the Add Instrument import flow.
    pub fn file_toggle_group_import(&mut self) {
        if let Some(Dialog::File(state)) = self.dialog.as_mut() {
            if state.mode == FileMode::ImportSample && state.import_as_new {
                state.group_import = !state.group_import;
                state.error = None;
            }
        }
    }

    pub fn confirm_or_open_module(&mut self, path: PathBuf) {
        self.confirm_or_open_module_opts(path, false);
    }

    pub(super) fn confirm_or_open_module_opts(&mut self, path: PathBuf, autoplay: bool) {
        let modified = self.lock().module.modified;
        if modified {
            self.dialog = Some(Dialog::Confirm {
                title: "Unsaved changes".into(),
                message: "The current module has unsaved changes.\nDiscard them and open the selected file?".into(),
                action: ConfirmAction::OpenPath(path, autoplay),
            });
        } else {
            self.load_module_from_opts(&path, autoplay);
        }
    }

    /// Rescan the current song's folder and remember its position among the
    /// supported module files there (None when the module has no path).
    pub fn refresh_song_folder_nav(&mut self) {
        let path = self.lock().module.path.clone();
        self.song_folder_nav = path.and_then(|p| {
            let files = sibling_module_files(&p);
            let idx = sibling_module_position(&files, &p)?;
            Some((idx, files.len()))
        });
    }

    /// Load the previous/next supported module in the current song's folder
    /// (wraps around; asks before discarding unsaved changes).
    ///
    /// Navigation continues from the last file that was *attempted*, not the
    /// last one that loaded: a corrupt or unreadable song is skipped on the
    /// next step instead of being retried forever.
    pub fn song_step(&mut self, delta: i32) {
        let current = self.lock().module.path.clone();
        let Some(base) = self
            .folder_nav_anchor
            .clone()
            .filter(|p| p.is_file())
            .or(current)
        else {
            self.set_status("No song file loaded - open a module to browse its folder");
            return;
        };
        let files = sibling_module_files(&base);
        let Some(pos) = sibling_module_position(&files, &base) else {
            self.folder_nav_anchor = None;
            self.set_status("Current song file is not in its folder");
            return;
        };
        if files.len() <= 1 {
            self.set_status("No other songs in this folder");
            return;
        }
        let n = files.len() as i32;
        let next = (pos as i32 + delta).rem_euclid(n) as usize;
        self.folder_nav_anchor = Some(files[next].clone());
        let autoplay = {
            let eng = self.lock();
            eng.transport_playing() && !eng.paused
        };
        self.confirm_or_open_module_opts(files[next].clone(), autoplay);
    }

    pub fn load_module_from(&mut self, path: &Path) {
        self.load_module_from_opts(path, false);
    }

    pub(super) fn load_module_from_opts(&mut self, path: &Path, autoplay: bool) {
        if self.async_io {
            self.start_background_module_load(path.to_path_buf(), autoplay);
            return;
        }
        let result = crate::load_module_with_notes(path).map_err(|e| e.to_string());
        self.apply_module_load(path.to_path_buf(), autoplay, result);
    }

    /// Install a loaded module (directly, or once a background load finishes).
    pub(super) fn apply_module_load(
        &mut self,
        path: PathBuf,
        autoplay: bool,
        result: Result<(Module, Vec<String>), String>,
    ) {
        let path = path.as_path();
        match result {
            Ok((module, import_notes)) => {
                let name = module.name.clone();
                let mut resumed = false;
                {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    // Folder browsing keeps the music going: if the previous
                    // song was actively playing, start the new one in the same
                    // playback mode. Paused/stopped songs stay silent.
                    let play_mode = if autoplay && eng.transport_playing() && !eng.paused {
                        Some(eng.mode)
                    } else {
                        None
                    };
                    eng.stop();
                    eng.set_module(module);
                    if let Some(mode) = play_mode {
                        match mode {
                            PlayMode::Song => eng.play_song(0, 0),
                            PlayMode::Pattern => {
                                let pat = eng.module.pattern_for_order(0);
                                eng.play_pattern(pat, 0);
                            }
                            PlayMode::Jam => eng.play_jam(0),
                        }
                        resumed = true;
                    }
                }
                if let Some(parent) = path.parent() {
                    if !parent.as_os_str().is_empty() {
                        self.last_dir = parent.to_path_buf();
                    }
                }
                self.reset_song_edit_state();
                self.clamp_all();
                self.refresh_song_folder_nav();
                self.title_scroll_epoch = Instant::now();
                // The autosave belonged to the song just left (its unsaved
                // changes were confirmed away).
                self.autosave_clear();
                self.record_recent_project(path);
                // Audio files dropped together with this song go into it.
                let dropped_audio = self.pending_drop_audio.take();
                if resumed {
                    self.clear_live_record_state();
                    self.follow_playback = true;
                }
                let note_count = import_notes.len();
                self.import_notes = import_notes;
                let folder_suffix = match self.song_folder_nav {
                    Some((idx, total)) if total > 1 => {
                        format!(" ({}/{} in folder)", idx + 1, total)
                    }
                    _ => String::new(),
                };
                let shown = if name.is_empty() {
                    path.display().to_string()
                } else {
                    name
                };
                if note_count == 0 {
                    self.set_status(format!("Loaded '{}'{}", shown, folder_suffix));
                } else {
                    self.set_status(format!(
                        "Loaded '{}' (converted; {} import note(s) - Song Info NOTES){}",
                        shown, note_count, folder_suffix
                    ));
                }
                if let Some(paths) = dropped_audio {
                    self.handle_dropped_files(paths);
                }
            }
            Err(e) => {
                self.pending_drop_audio = None;
                let mut lines = wrap_text(&e.to_string(), 62);
                if self.folder_nav_anchor.is_some() {
                    lines.push(String::new());
                    lines.push(
                        "Ctrl+PgUp/PgDn continue with the previous/next song in the folder.".into(),
                    );
                }
                self.dialog = Some(Dialog::Message {
                    title: "Load failed".into(),
                    lines,
                    error: true,
                });
            }
        }
    }

    /// Reset every editor state that belongs to the previously loaded song's
    /// content (cursors, popups, selections, clipboard, undo history). Shared
    /// by loading a module and starting a new one so the two cannot drift.
    pub(super) fn reset_song_edit_state(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.clear_pattern_block();
        self.pattern_clip = None;
        self.pattern_edit = None;
        self.pattern_menu_open = false;
        self.pattern_menu_hover = None;
        self.pattern_menu_scroll = 0;
        self.pattern_menu_marks.clear();
        self.chord_type_menu_open = false;
        self.chord_type_menu_hover = None;
        self.selected_group = None;
        self.selected_instrument_group = None;
        self.instrument_sel = None;
        self.instrument_multi.clear();
        self.instrument_drag = None;
        self.grid_index = 0;
        self.grid_row = 0;
        self.grid_col = 0;
        self.grid_page = 0;
        self.grid_col_scroll = 0;
        self.grid_setup_mode = false;
        self.grid_target_channel = None;
        self.grid_note_latch = false;
        self.grid_sel = None;
        self.grid_clip = None;
        self.grid_palette_popup = None;
        self.grid_note_picker = None;
        self.grid_paint = None;
        self.grid_paint_note = None;
        self.grid_paint_velocity = 8;
        self.grid_paint_drag = false;
        self.grid_paint_last = None;
        self.grid_paint_before = None;
        self.drag = DragState::None;
        self.drag_undo_pushed = false;
        self.num_edit_undo_pushed = false;
        self.map_drag_active = false;
        self.map_drag_before = None;
        self.mixer_drag = None;
        self.scroll_drag = None;
        self.pat_ch_drag = None;
        self.fx_drag = None;
        self.selected_order = 0;
        self.order_scroll = 0;
        self.deck_order_scroll = 0;
        self.deck_ch_scroll = 0;
        self.deck_ch_drag = None;
        self.side_instr_scroll = 0;
        self.cursor_row = 0;
        self.cursor_channel = 0;
        self.cursor_pos = 0;
        self.scroll_row = 0;
        self.scroll_channel = 0;
        self.arr_scroll = 0;
        self.selected_instrument = 1;
        self.selected_sample = 0;
        self.wave_sel = None;
        self.env_point_sel = None;
        self.selected_field = None;
        self.num_edit = None;
        self.folder_nav_anchor = None;
    }

    pub fn perform_save(&mut self, path: PathBuf, mode: FileMode) {
        match mode {
            FileMode::SaveProject => {
                let module = { self.lock().module.clone() };
                let result = crate::project::write_project(&path, &module);
                if result.is_ok() {
                    let mut eng = self.lock();
                    eng.module.path = Some(path.clone());
                    eng.module.modified = false;
                }
                match result {
                    Ok(()) => {
                        if let Some(parent) = path.parent() {
                            if !parent.as_os_str().is_empty() {
                                self.last_dir = parent.to_path_buf();
                            }
                        }
                        self.refresh_song_folder_nav();
                        self.set_status(format!("Saved project {}", path.display()));
                        self.finish_close_after_save(false);
                    }
                    Err(e) => {
                        self.pending_quit_after_save = false;
                        self.dialog = Some(Dialog::Message {
                            title: "Project save failed".into(),
                            lines: wrap_text(&format!("{e}"), 62),
                            error: true,
                        });
                    }
                }
            }
            FileMode::SaveModule => {
                let (module, lossy_note) = {
                    let eng = self.lock();
                    (eng.module.clone(), project_only_data_note(&eng.module))
                };
                let result = save_module(&path, &module);
                if result.is_ok() {
                    let mut eng = self.lock();
                    eng.module.path = Some(path.clone());
                    // GRID, groups, arranger lanes and Sound Lab/SID recipes
                    // exist only in .loomtrak projects: after a lossy XM save
                    // the song still has content that no file holds.
                    eng.module.modified = lossy_note.is_some();
                }
                match result {
                    Ok(()) => {
                        if let Some(parent) = path.parent() {
                            if !parent.as_os_str().is_empty() {
                                self.last_dir = parent.to_path_buf();
                            }
                        }
                        self.refresh_song_folder_nav();
                        // Saved in full: no autosave needed any more. A lossy
                        // XM save leaves project-only data unsaved, so its
                        // autosave stays until a project save.
                        if lossy_note.is_none() {
                            self.autosave_clear();
                        }
                        self.record_recent_project(&path);
                        if let Some(note) = lossy_note.as_deref() {
                            self.set_status(format!(
                                "Saved {} ({note}; Ctrl+Shift+S for lossless .loomtrak)",
                                path.display()
                            ));
                        } else {
                            self.set_status(format!("Saved {}", path.display()));
                        }
                        self.finish_close_after_save(lossy_note.is_some());
                    }
                    Err(e) => {
                        self.pending_quit_after_save = false;
                        self.dialog = Some(Dialog::Message {
                            title: "Save failed".into(),
                            lines: wrap_text(&format!("{e}"), 62),
                            error: true,
                        });
                    }
                }
            }
            FileMode::ExportWav => self.start_wav_export(path),
            FileMode::ExportPatternWav => self.start_pattern_wav_export(path),
            FileMode::ExportMod => {
                let module = { self.lock().module.clone() };
                match crate::modfile::save_mod(&path, &module) {
                    Ok(report) => {
                        if let Some(parent) = path.parent() {
                            if !parent.as_os_str().is_empty() {
                                self.last_dir = parent.to_path_buf();
                            }
                        }
                        let summary = format!(
                            "Exported ProTracker MOD: {} ({} ch, {} patterns, {} samples, {} orders)",
                            path.display(),
                            report.channels_used,
                            report.patterns_written,
                            report.sample_slots,
                            report.orders_written
                        );
                        if report.warnings.is_empty() {
                            self.set_status(summary);
                        } else {
                            let mut lines = vec![summary, String::new()];
                            for w in &report.warnings {
                                lines.extend(wrap_text(&format!("- {w}"), 60));
                            }
                            self.dialog = Some(Dialog::Message {
                                title: "MOD exported with changes".into(),
                                lines,
                                error: false,
                            });
                        }
                    }
                    Err(e) => {
                        self.dialog = Some(Dialog::Message {
                            title: "MOD export failed".into(),
                            lines: wrap_text(&format!("{e}"), 62),
                            error: true,
                        });
                    }
                }
            }
            FileMode::ExportMidi => {
                if let Err(e) = self.perform_midi_export(path) {
                    self.dialog = Some(Dialog::Message {
                        title: "MIDI export failed".into(),
                        lines: wrap_text(&e, 62),
                        error: true,
                    });
                }
            }
            _ => {}
        }
    }

    pub fn quick_save(&mut self) {
        let path = self.lock().module.path.clone();
        if let Some(path) = path
            .as_ref()
            .filter(|p| !crate::path_is_native_save_format(p))
        {
            // Imported MOD/S3M/IT/SID: never write XM data under the original
            // file name and extension. Offer "Save XM" with <stem>.xm instead.
            self.open_file_browser(FileMode::SaveModule);
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                if let Some(parent) = path.parent().filter(|p| p.is_dir()) {
                    state.dir = parent.to_path_buf();
                    Self::refresh_file_entries(state);
                }
                let fname = Self::sanitize_filename(&stem, "untitled", ".xm");
                state.set_filename(fname);
            }
            self.set_status("Imported module: choose a file name to save it as XM");
            return;
        }
        if let Some(path) = path {
            let mode = if path
                .extension()
                .map(|e| e.eq_ignore_ascii_case("loomtrak"))
                .unwrap_or(false)
            {
                FileMode::SaveProject
            } else {
                FileMode::SaveModule
            };
            self.perform_save(path, mode);
        } else {
            self.open_file_browser(FileMode::SaveModule);
        }
    }

    /// After a save requested by the unsaved-close prompt: exit once the song
    /// is fully stored. A lossy XM save leaves `.loomtrak`-only song data
    /// unsaved, so offer the lossless project save instead of exiting silently
    /// (Esc in that dialog keeps LoomTrak open).
    fn finish_close_after_save(&mut self, lossy: bool) {
        if !self.pending_quit_after_save {
            return;
        }
        if !lossy {
            self.pending_quit_after_save = false;
            self.quit = true;
            return;
        }
        self.open_file_browser(FileMode::SaveProject);
        let note = {
            let eng = self.lock();
            project_only_data_note(&eng.module).unwrap_or_else(|| "some song data".to_string())
        };
        self.set_status(format!(
            "XM saved; {note} exist only in .loomtrak projects - save the project to keep them (Esc keeps LoomTrak open)"
        ));
    }

    /// Handle the OS window close button. Returns `true` when the window must
    /// stay alive (the unsaved-changes prompt or a pending save dialog is
    /// active); returns `false` when the app is allowed to exit.
    pub fn handle_window_close_request(&mut self) -> bool {
        if self.pending_quit_after_save
            && matches!(
                self.dialog,
                Some(Dialog::File(_) | Dialog::Confirm { .. } | Dialog::CloseConfirm { .. })
            )
        {
            return true;
        }
        if matches!(self.dialog, Some(Dialog::CloseConfirm { .. })) {
            return true;
        }
        if !self.module_modified() {
            self.quit = true;
            return false;
        }
        self.pending_quit_after_save = false;
        let previous = self.dialog.take().map(Box::new);
        self.dialog = Some(Dialog::CloseConfirm { previous });
        self.set_status("Unsaved changes - save before closing? (S save, D discard, Esc cancel)");
        true
    }

    /// Close-prompt Save: save in place when the song already has a native
    /// path, otherwise open the Save dialog and remember to exit when it
    /// succeeds. Cancelling or failing the save keeps the app open.
    pub fn close_save_and_quit(&mut self) {
        self.dialog = None;
        self.pending_quit_after_save = true;
        self.quick_save();
        if let Some(Dialog::File(state)) = self.dialog.as_ref() {
            // A follow-up project save (after a lossy XM) explains itself.
            if state.mode != FileMode::SaveProject {
                self.set_status("Choose a file name to save and close");
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::Message { .. })) {
            self.pending_quit_after_save = false;
            return;
        }
        if !self.module_modified() {
            self.pending_quit_after_save = false;
            self.quit = true;
        } else {
            // quick_save wrote a lossy XM: the remaining unsaved content is
            // project-only data, which needs a .loomtrak project.
            self.finish_close_after_save(true);
        }
    }

    /// Close-prompt Don't Save: discard edits and exit.
    pub fn close_discard_and_quit(&mut self) {
        self.dialog = None;
        self.pending_quit_after_save = false;
        self.quit = true;
    }

    /// Close-prompt Cancel: keep the song and any dialog that was open when
    /// the close was requested.
    pub fn close_cancel(&mut self) {
        let previous = match self.dialog.take() {
            Some(Dialog::CloseConfirm { previous }) => previous,
            other => {
                self.dialog = other;
                None
            }
        };
        self.dialog = previous.map(|d| *d);
        self.pending_quit_after_save = false;
        self.set_status("Close cancelled");
    }

    /// Create a new empty song, asking first when the current module has
    /// unsaved edits. Used by Ctrl+N and the song/title dialog.
    pub fn request_new_module(&mut self) {
        self.dialog = None;
        if self.module_modified() {
            self.dialog = Some(Dialog::Confirm {
                title: "New module".into(),
                message: "Discard unsaved changes and start a new module?".into(),
                action: ConfirmAction::NewModule,
            });
        } else {
            self.new_module();
        }
    }

    pub fn new_module(&mut self) {
        let module = Module::new(4);
        {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.stop();
            eng.set_module(module);
        }
        self.reset_song_edit_state();
        self.screen = Screen::Pattern;
        self.song_folder_nav = None;
        self.title_scroll_epoch = Instant::now();
        self.import_notes.clear();
        self.autosave_clear();
        self.set_status("New empty 4-channel module");
    }

    pub fn open_rename_module(&mut self) {
        let value = self.lock().module.name.clone();
        self.dialog = Some(Dialog::Prompt {
            title: "Module name".into(),
            value,
            action: PromptAction::RenameModule,
            max_len: 20,
            help: "Enter = accept   Esc = cancel".into(),
        });
    }

    pub fn open_rename_tracker(&mut self) {
        let value = self.lock().module.tracker.clone();
        self.dialog = Some(Dialog::Prompt {
            title: "Author / Tracker (XM tracker field)".into(),
            value,
            action: PromptAction::RenameTracker,
            max_len: 20,
            help: "20 chars - stored in XM tracker field / projects   Enter=OK  Esc=cancel".into(),
        });
    }

    pub fn open_song_info(&mut self) {
        self.refresh_song_folder_nav();
        self.dialog = Some(Dialog::SongInfo);
    }

    /// Open the S3M/IT/SID conversion-notes dialog (Song Info -> NOTES).
    pub fn open_import_notes(&mut self) {
        if self.import_notes.is_empty() {
            self.set_status("No S3M/IT/SID import notes for this module");
            return;
        }
        self.dialog = Some(Dialog::ImportNotes(ImportNotesState {
            notes: self.import_notes.clone(),
            scroll: 0,
        }));
    }

    /// Open the song/folder dialog (clicking the top-bar song title): song
    /// actions plus the folder picker when the module has a saved path.
    pub fn open_song_list(&mut self) {
        let path = self.lock().module.path.clone();
        let (files, current, selected, scroll, dir) = if let Some(path) = &path {
            let files = sibling_module_files(path);
            let pos = sibling_module_position(&files, path);
            let selected = pos.unwrap_or(0);
            let scroll = visible_scroll_offset(0, selected, files.len(), SONG_LIST_VISIBLE);
            let dir = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf();
            (files, pos, selected, scroll, dir)
        } else {
            let dir = if self.last_dir.is_dir() {
                self.last_dir.clone()
            } else {
                std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
            };
            // Unsaved songs can still load other songs from the last folder.
            let files = module_files_in_dir(&dir);
            let selected = 0;
            let scroll = visible_scroll_offset(0, selected, files.len(), SONG_LIST_VISIBLE);
            (files, None, selected, scroll, dir)
        };
        let names = files
            .iter()
            .map(|p| {
                p.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| p.display().to_string())
            })
            .collect();
        self.dialog = Some(Dialog::SongList(SongListState {
            entries: files,
            names,
            current,
            selected,
            scroll,
            dir,
        }));
    }

    /// Move the song list highlight; keeps the selected row visible.
    pub fn song_list_move(&mut self, delta: i32) {
        if let Some(Dialog::SongList(st)) = self.dialog.as_mut() {
            let last = st.entries.len().saturating_sub(1) as i32;
            st.selected = (st.selected as i32 + delta).clamp(0, last.max(0)) as usize;
            st.scroll =
                visible_scroll_offset(st.scroll, st.selected, st.entries.len(), SONG_LIST_VISIBLE);
        }
    }

    /// Open a row from the folder song picker (keeps playing if music was
    /// playing; asks before discarding unsaved changes).
    pub fn open_song_list_entry(&mut self, idx: usize) {
        let Some(Dialog::SongList(st)) = self.dialog.as_ref() else {
            return;
        };
        let Some(path) = st.entries.get(idx).cloned() else {
            return;
        };
        let is_current = st.current == Some(idx);
        self.dialog = None;
        if is_current {
            self.set_status("That song is already loaded");
            return;
        }
        let autoplay = {
            let eng = self.lock();
            eng.transport_playing() && !eng.paused
        };
        self.confirm_or_open_module_opts(path, autoplay);
    }

    pub fn open_rename_instrument(&mut self) {
        let n = self.selected_instrument;
        let value = self
            .lock()
            .module
            .instruments
            .get((n - 1) as usize)
            .map(|i| i.name.clone())
            .unwrap_or_default();
        self.dialog = Some(Dialog::Prompt {
            title: format!("Instrument {:02X} name", n),
            value,
            action: PromptAction::RenameInstrument(n),
            max_len: 22,
            help: "Enter = accept   Esc = cancel".into(),
        });
    }

    pub fn open_rename_sample(&mut self) {
        let n = self.selected_instrument;
        let si = self.selected_sample;
        let value = self
            .lock()
            .module
            .instruments
            .get((n - 1) as usize)
            .and_then(|i| i.samples.get(si))
            .map(|s| s.name.clone())
            .unwrap_or_default();
        self.dialog = Some(Dialog::Prompt {
            title: format!("Sample name (instrument {:02X}, sample {})", n, si + 1),
            value,
            action: PromptAction::RenameSample(n, si),
            max_len: 22,
            help: "Enter = accept   Esc = cancel".into(),
        });
    }

    pub fn commit_prompt(&mut self) {
        let Some(Dialog::Prompt { value, action, .. }) = self.dialog.take() else {
            return;
        };
        let trimmed = value.trim().to_string();
        let undo_label = match &action {
            PromptAction::RenameModule => "rename module",
            PromptAction::RenameTracker => "rename author",
            PromptAction::RenameInstrument(_) => "rename instrument",
            PromptAction::RenameSample(..) => "rename sample",
            PromptAction::RenameGroup(_) => "rename group",
            PromptAction::RenameInstrumentGroup(_) => "rename instrument group",
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let before = eng.module.clone();
        let mut changed = false;
        match action {
            PromptAction::RenameModule => {
                let new_name: String = trimmed.chars().take(20).collect();
                if eng.module.name != new_name {
                    eng.module.name = new_name;
                    changed = true;
                }
            }
            PromptAction::RenameTracker => {
                let new_tracker = if trimmed.is_empty() {
                    format!("LoomTrak {}", env!("CARGO_PKG_VERSION"))
                } else {
                    trimmed.chars().take(20).collect()
                };
                if eng.module.tracker != new_tracker {
                    eng.module.tracker = new_tracker;
                    changed = true;
                }
            }
            PromptAction::RenameInstrument(n) => {
                if let Some(ins) = eng.module.instruments.get_mut((n - 1) as usize) {
                    let new_name: String = trimmed.chars().take(22).collect();
                    if ins.name != new_name {
                        ins.name = new_name;
                        changed = true;
                    }
                }
            }
            PromptAction::RenameSample(n, si) => {
                if let Some(ins) = eng.module.instruments.get_mut((n - 1) as usize) {
                    if let Some(s) = ins.samples.get_mut(si) {
                        let new_name: String = trimmed.chars().take(22).collect();
                        if s.name != new_name {
                            s.name = new_name;
                            changed = true;
                        }
                    }
                }
            }
            PromptAction::RenameGroup(idx) => {
                if let Some(g) = eng.module.channel_groups.get_mut(idx) {
                    if !trimmed.is_empty() {
                        let new_name: String = trimmed.chars().take(MAX_GROUP_NAME_CHARS).collect();
                        if g.name != new_name {
                            g.name = new_name;
                            changed = true;
                        }
                    }
                }
            }
            PromptAction::RenameInstrumentGroup(idx) => {
                if let Some(g) = eng.module.instrument_groups.get_mut(idx) {
                    if !trimmed.is_empty() {
                        let new_name: String = trimmed.chars().take(MAX_GROUP_NAME_CHARS).collect();
                        if g.name != new_name {
                            g.name = new_name;
                            changed = true;
                        }
                    }
                }
            }
        }
        if changed {
            eng.module.modified = true;
        }
        drop(eng);
        if changed {
            self.record_module_undo_labeled(before, undo_label);
        }
        self.set_status("Renamed");
    }
}
