//! Instrument editor view state: left-panel tab and drag cleanup.

use super::*;

impl App {
    /// Switch the instrument-level left panel between ENVELOPE and MAP,
    /// cancelling any in-progress drag that belongs to the hidden tab.
    pub fn instrument_set_tab(&mut self, idx: usize) {
        let tab = InstrumentTab::from_index(idx);
        self.instrument_tab = tab;
        if tab != InstrumentTab::Envelope {
            self.env_point_sel = None;
            if matches!(self.drag, DragState::EnvPoint { .. }) {
                self.drag = DragState::None;
            }
            self.drag_undo_pushed = false;
        }
        if tab != InstrumentTab::Map {
            self.map_drag_active = false;
            self.map_drag_moved = false;
            self.map_drag_changed = false;
            self.map_drag_before = None;
        }
    }
}
