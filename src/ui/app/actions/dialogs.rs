//! Dialog, file-browser, song-list, export, AI Assist, welcome and update actions.

use super::*;

impl App {
    pub(super) fn handle_dialogs_action(&mut self, action: Action) -> Result<(), Action> {
        match action {
            Action::OpenMidiExport => self.open_midi_export(),
            Action::MidiExportScope(idx) => self.midi_export_set_scope(idx),
            Action::MidiExportToggleChannel => self.midi_export_toggle_channel(),
            Action::MidiExportConfirm => self.midi_export_confirm(),
            Action::MidiExportCancel => self.midi_export_cancel(),
            Action::WavExportCancel => self.cancel_wav_export(),
            Action::SongInfo => self.open_song_info(),
            Action::SongInfoName => self.open_rename_module(),
            Action::SongInfoTracker => self.open_rename_tracker(),
            Action::SongInfoClose => {
                self.dialog = None;
                self.set_status("Song info closed");
            }
            Action::SongInfoNotes => self.open_import_notes(),
            Action::ImportNotesClose => {
                self.dialog = None;
                self.set_status("Import notes closed");
            }
            Action::SongPrev => self.song_step(-1),
            Action::SongNext => self.song_step(1),
            Action::SongList => self.open_song_list(),
            Action::SongListOpen(idx) => self.open_song_list_entry(idx),
            Action::SongListInfo => self.open_song_info(),
            Action::SongListClose => {
                self.dialog = None;
                self.set_status("Song list closed");
            }
            Action::SongListOpenFile => {
                self.dialog = None;
                self.open_file_browser(FileMode::OpenModule);
            }
            Action::SongListImportSid => {
                self.dialog = None;
                self.open_file_browser(FileMode::ImportSid);
            }
            Action::SongListNew => self.request_new_module(),
            Action::SongListSave => {
                self.dialog = None;
                self.quick_save();
            }
            Action::SongListSaveAs => {
                self.dialog = None;
                self.open_file_browser(FileMode::SaveModule);
            }
            Action::SongListSaveProject => {
                self.dialog = None;
                self.open_file_browser(FileMode::SaveProject);
            }
            Action::SongListExportWav => {
                self.dialog = None;
                self.open_file_browser(FileMode::ExportWav);
            }
            Action::SongListExportMod => {
                self.dialog = None;
                self.open_file_browser(FileMode::ExportMod);
            }
            Action::SongListExportPatternWav => {
                self.dialog = None;
                self.open_file_browser(FileMode::ExportPatternWav);
            }
            Action::SaveProject => self.open_file_browser(FileMode::SaveProject),
            Action::ExportMod => self.open_file_browser(FileMode::ExportMod),
            Action::ExportWav => self.open_file_browser(FileMode::ExportWav),
            Action::ExportPatternWav => self.open_file_browser(FileMode::ExportPatternWav),
            Action::OpenWelcome => self.open_welcome(),
            Action::WelcomeClose => {
                self.dialog = None;
            }
            Action::WelcomeRecoverAutosave => self.welcome_recover_autosave(),
            Action::WelcomeDiscardAutosave => self.welcome_discard_autosave(),
            Action::WelcomeOpenRecent(idx) => self.welcome_open_recent(idx),
            Action::WelcomeOpenFile => {
                self.dialog = None;
                self.open_file_browser(FileMode::OpenModule);
            }
            Action::WelcomeNewTemplate(idx) => self.welcome_new_template(idx),
            Action::WelcomeOpenDemo(idx) => self.welcome_open_demo(idx),
            Action::WelcomeToggleShow => self.welcome_toggle_show(),
            Action::WelcomeToggleUpdates => self.welcome_toggle_updates(),
            Action::UpdateCheck => self.start_update_check(),
            Action::UpdateInstall => self.start_update_install(),
            Action::UpdateOpenReleasePage => self.open_update_release_page(),
            Action::OpenAiAssist => self.open_ai_assist(),
            Action::AiClose => {
                self.ai_resolve_write(false);
                self.ai_state.drag = None;
                self.dialog = None;
            }
            Action::AiTab(tab) => self.ai_set_tab(tab),
            Action::AiFocus(field) => self.ai_focus_field(field),
            Action::AiSend => self.ai_send_prompt(),
            Action::AiClear => self.ai_clear_chat(),
            Action::AiUseStarter(idx) => self.ai_use_starter(idx),
            Action::AiPreset(idx) => self.ai_apply_preset(idx),
            Action::AiSaveConfig => self.ai_save_config(),
            Action::AiScanLocal => self.ai_scan_local(),
            Action::AiSelectDiscovered(idx) => self.ai_select_discovered(idx),
            Action::AiWriteAllow => self.ai_resolve_write(true),
            Action::AiWriteDeny => self.ai_resolve_write(false),
            Action::FileEntry(i) => self.file_click_entry(i),
            Action::FileUp => self.file_go_parent(),
            Action::FileConfirm => self.file_confirm(),
            Action::FileToggleGroup => self.file_toggle_group_import(),
            Action::FileCancel => self.file_cancel(),
            Action::FileFocusFilename => {
                if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                    state.filename_focus = true;
                    state.clamp_filename_cursor();
                    state.error = None;
                }
            }
            Action::FileFocusList => {
                if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                    state.filename_focus = false;
                }
            }
            Action::FileFocusLocation => self.file_focus_location(),
            Action::FileBookmarkToggle => self.file_bookmark_toggle(),
            Action::FileBookmarkGo(idx) => self.file_bookmark_go(idx),
            Action::FileBookmarkRemove(idx) => self.file_bookmark_remove(idx),
            Action::FileSwitchLoad => self.file_switch_to_load(),
            Action::ConfirmYes => self.confirm_yes(),
            Action::ConfirmNo => {
                let discard_autosave = matches!(
                    self.dialog,
                    Some(Dialog::Confirm {
                        action: ConfirmAction::RecoverAutosave,
                        ..
                    })
                );
                self.dialog = None;
                self.pending_quit_after_save = false;
                if discard_autosave {
                    self.autosave_clear();
                    self.set_status("Autosave discarded");
                } else {
                    self.set_status("Cancelled");
                }
            }
            Action::CloseSave => self.close_save_and_quit(),
            Action::CloseDiscard => self.close_discard_and_quit(),
            Action::CloseCancel => self.close_cancel(),
            Action::DropImportGrouped => self.resolve_drop_import(true),
            Action::DropImportSeparate => self.resolve_drop_import(false),
            Action::DropImportCancel => {
                self.dialog = None;
                self.set_status("Drop import cancelled");
            }
            Action::PromptOk => self.commit_prompt(),
            Action::PromptCancel => {
                self.dialog = None;
                self.num_edit = None;
            }
            Action::DialogOk => {
                self.dialog = None;
            }
            other => return Err(other),
        }
        Ok(())
    }
}
