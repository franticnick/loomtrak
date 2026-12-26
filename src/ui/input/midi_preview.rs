//! MIDI note preview and piano-key preview handlers.

use super::*;

impl App {
    /// `received` is when the input thread delivered the note (for record
    /// timing); `None` means it arrived just now.
    pub(super) fn midi_note_on_at(&mut self, midi_note: u8, received: Option<Instant>) {
        let Some(raw_xm_note) = midi_note_to_xm(midi_note) else {
            return;
        };
        let xm_note = if matches!(self.screen, Screen::Jam | Screen::Pattern | Screen::Grid) {
            self.lock().module.snap_note(raw_xm_note)
        } else {
            raw_xm_note
        };
        let was_down = self.midi_keys_down.contains(&midi_note);
        self.midi_keys_down.retain(|&n| n != midi_note);
        self.midi_keys_down.push(midi_note);
        self.midi_sustained.retain(|&n| n != midi_note);
        self.midi_active_note = Some(midi_note);
        self.start_midi_preview(midi_note);
        if !was_down {
            if self.live_recording_active() {
                self.record_live_note_at(xm_note, LiveNoteSource::Midi(midi_note), received);
            } else if self.screen == Screen::Pattern && self.edit_mode && self.cursor_pos == 0 {
                if self.step_entry_allowed() {
                    self.write_note_at_cursor(xm_note);
                } else if !self.live_record {
                    self.set_status("Playback: keys audition only - press REC to record live");
                }
            }
        }
    }

    pub(super) fn midi_note_off_at(&mut self, midi_note: u8, received: Option<Instant>) {
        self.midi_keys_down.retain(|&n| n != midi_note);
        if self.midi_sustain {
            if midi_note_to_xm(midi_note).is_some() && !self.midi_sustained.contains(&midi_note) {
                self.midi_sustained.push(midi_note);
            }
            return;
        }
        self.midi_sustained.retain(|&n| n != midi_note);
        self.release_live_recorded_at(LiveNoteSource::Midi(midi_note), received);
        if self.midi_active_note == Some(midi_note)
            || (self.midi_keys_down.is_empty() && self.midi_sustained.is_empty())
        {
            self.midi_retrigger_from_held();
        }
    }

    pub(super) fn midi_set_sustain_at(&mut self, on: bool, received: Option<Instant>) {
        if self.midi_sustain == on {
            return;
        }
        self.midi_sustain = on;
        if !on {
            let released: Vec<u8> = std::mem::take(&mut self.midi_sustained);
            for note in released {
                if !self.midi_keys_down.contains(&note) {
                    self.release_live_recorded_at(LiveNoteSource::Midi(note), received);
                }
            }
            if self
                .midi_active_note
                .map(|n| self.midi_keys_down.contains(&n))
                .unwrap_or(false)
            {
                return;
            }
            self.midi_retrigger_from_held();
        }
    }

    pub(super) fn midi_retrigger_from_held(&mut self) {
        let next = self.midi_keys_down.last().copied().or_else(|| {
            if self.midi_sustain {
                self.midi_sustained.last().copied()
            } else {
                None
            }
        });
        match next {
            Some(note) => {
                self.midi_active_note = Some(note);
                self.start_midi_preview(note);
            }
            None => self.stop_midi_preview(),
        }
    }

    pub(super) fn start_midi_preview(&mut self, midi_note: u8) {
        let Some(xm_note) = midi_note_to_xm(midi_note) else {
            return;
        };
        let note = {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            let note = if matches!(self.screen, Screen::Jam | Screen::Pattern | Screen::Grid) {
                eng.module.snap_note(xm_note)
            } else {
                xm_note
            };
            if self.screen == Screen::Sample {
                eng.preview_sample_on(self.selected_instrument, self.selected_sample, note);
            } else {
                eng.preview_note_on(self.selected_instrument, note);
            }
            note
        };
        if self.screen == Screen::Jam {
            self.jam_last_note = Some(note);
        }
        self.sample_preview_active = false;
        self.preview_active = true;
        self.preview_note = Some(note);
        self.midi_preview_owned = true;
    }

    pub(super) fn stop_midi_preview(&mut self) {
        self.midi_active_note = None;
        let owned = self.midi_preview_owned;
        self.midi_preview_owned = false;
        if self.preview_active || owned {
            self.lock().stop_preview();
            self.preview_active = false;
            self.preview_note = None;
        }
    }

    /// Audition a piano key with the selected instrument's sample map.
    pub(super) fn preview_piano_key(&mut self, key: Key) -> bool {
        self.preview_piano_key_inner(key, false)
    }

    /// Audition a piano key with the currently selected sample directly.
    pub(super) fn preview_sample_piano_key(&mut self, key: Key) -> bool {
        self.preview_piano_key_inner(key, true)
    }

    pub(super) fn preview_piano_key_inner(&mut self, key: Key, selected_sample: bool) -> bool {
        let Some(semi) = piano_key_semitone(key) else {
            return false;
        };
        let raw = 1 + self.octave as i32 * 12 + semi;
        if raw > 96 {
            return false;
        }
        let note = raw as u8;
        {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            if selected_sample {
                eng.preview_sample_on(self.selected_instrument, self.selected_sample, note);
            } else {
                eng.preview_note_on(self.selected_instrument, note);
            }
        }
        self.sample_preview_active = false;
        self.preview_active = true;
        self.preview_note = Some(note);
        self.midi_preview_owned = false;
        true
    }
}
