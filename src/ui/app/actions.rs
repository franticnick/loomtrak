//! `impl App` methods extracted from the monolithic app module.

use super::*;

mod arranger_groups;
mod dialogs;
mod grid;
mod instrument;
mod jam;
mod mixer_routing;
mod navigation;
mod pattern;
mod sample_audio;
mod transport;

impl App {
    pub fn execute_action(&mut self, action: Action) {
        if !matches!(&action, Action::InstrumentGroupSelect(_)) {
            self.last_instrument_group_click = None;
        }
        if !matches!(&action, Action::InstrumentSelect(_)) {
            self.last_instrument_click = None;
        }
        if !matches!(
            &action,
            Action::SampleSelect(_)
                | Action::SamplePrev
                | Action::SampleNext
                | Action::SampleNew
                | Action::NewLayerTypeChoose(_)
        ) {
            self.last_layer_click = None;
        }
        let action = match self.handle_navigation_action(action) {
            Ok(()) => return,
            Err(action) => action,
        };
        let action = match self.handle_transport_action(action) {
            Ok(()) => return,
            Err(action) => action,
        };
        let action = match self.handle_pattern_action(action) {
            Ok(()) => return,
            Err(action) => action,
        };
        let action = match self.handle_grid_action(action) {
            Ok(()) => return,
            Err(action) => action,
        };
        let action = match self.handle_instrument_action(action) {
            Ok(()) => return,
            Err(action) => action,
        };
        let action = match self.handle_sample_audio_action(action) {
            Ok(()) => return,
            Err(action) => action,
        };
        let action = match self.handle_jam_action(action) {
            Ok(()) => return,
            Err(action) => action,
        };
        let action = match self.handle_arranger_groups_action(action) {
            Ok(()) => return,
            Err(action) => action,
        };
        let action = match self.handle_mixer_routing_action(action) {
            Ok(()) => return,
            Err(action) => action,
        };
        let action = match self.handle_dialogs_action(action) {
            Ok(()) => return,
            Err(action) => action,
        };
        let _ = action;
    }

    pub fn confirm_yes(&mut self) {
        let Some(Dialog::Confirm { action, .. }) = self.dialog.take() else {
            return;
        };
        match action {
            ConfirmAction::OpenPath(path, autoplay) => self.load_module_from_opts(&path, autoplay),
            ConfirmAction::NewModule => self.new_module(),
            ConfirmAction::DeleteSample => self.delete_selected_sample(),
            ConfirmAction::RemoveInstrument => self.remove_selected_instrument(),
            ConfirmAction::LoadStarterKit => self.load_starter_kit(),
            ConfirmAction::SaveOverwrite { path, mode } => self.perform_save(path, mode),
            ConfirmAction::RecoverAutosave => self.recover_autosave(),
        }
    }
}
