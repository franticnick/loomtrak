//! Arranger lane actions and channel/instrument group actions.

use super::*;

impl App {
    pub(super) fn handle_arranger_groups_action(&mut self, action: Action) -> Result<(), Action> {
        match action {
            Action::GroupCreate => self.create_channel_group(),
            Action::GroupSelect(idx) => self.select_channel_group(idx),
            Action::GroupMute(idx) => self.toggle_channel_group_mute(idx),
            Action::GroupToggle(idx) => self.toggle_channel_group(idx),
            Action::GroupToggleSelected => self.toggle_current_group(),
            Action::GroupRemoveSelected => self.remove_selected_group(),
            Action::GroupRenameSelected => self.open_rename_group(),
            Action::InstrumentGroupCreate => self.create_instrument_group(),
            Action::InstrumentGroupSelect(idx) => self.click_instrument_group_header(idx),
            Action::InstrumentGroupToggle(idx) => self.toggle_instrument_group(idx),
            Action::InstrumentGroupToggleSelected => self.toggle_current_instrument_group(),
            Action::InstrumentGroupRemoveSelected => self.remove_selected_instrument_group(),
            Action::InstrumentGroupRenameSelected => self.open_rename_instrument_group(),
            Action::DeckScopeToggle => {
                self.deck_spectrum = !self.deck_spectrum;
                self.set_status(if self.deck_spectrum {
                    "Deck view: SPECTRUM (click again for the waveform scope)"
                } else {
                    "Deck view: SCOPE waveform (click again for the spectrum)"
                });
            }
            Action::ArrangerPickLane => self.open_lane_picker(),
            Action::ArrangerClearLane => self.arranger_clear_lane(),
            Action::ArrangerOffLane => self.arranger_off_lane(),
            Action::ArrangerMaterializeSlot => self.arranger_materialize_slot(),
            Action::ArrangerInsertNewSlot => self.insert_new_arranger_slot(),
            Action::ArrangerCopySlot => self.copy_arranger_slot(),
            Action::ArrangerCutSlot => self.cut_arranger_slot(),
            Action::ArrangerPasteSlot => self.paste_arranger_slot(),
            Action::ArrangerPasteInsertSlot => self.paste_insert_arranger_slot(),
            Action::ArrangerPlaySlot(slot) => self.play_arranger_slot(slot),
            Action::ArrangerSlotMenuAction(idx) => self.run_arranger_slot_menu_action(idx),
            Action::ArrangerRouteChannel(ch) => self.open_routing_for_channel(ch),
            Action::ArrangerPanChannel(ch) => self.toggle_arranger_pan_popup(ch),
            Action::ArrangerPanPreset(ch, pan) => self.set_arranger_pan(ch, pan),
            Action::ArrangerPanStep(ch, delta) => self.step_arranger_pan(ch, delta),
            Action::LanePickChoose(choice) => self.lane_picker_apply(choice),
            Action::LanePickCancel => {
                self.dialog = None;
                self.set_status("Lane picker closed");
            }
            other => return Err(other),
        }
        Ok(())
    }
}
