//! Keyboard and mouse handling for the tracker interface.

use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use minifb::Key;

use crate::engine::{PlayMode, MAX_CHANNEL_VOLUME, MAX_MASTER_VOLUME};
use crate::midi::{MidiEvent, MidiInputEvent, MidiPortKind};
use crate::model::*;

use super::app::*;
use super::fx_assist;
use super::layout::*;
use super::pattern_tools;
use super::theme::Theme;
use super::tutorial;

/// Map tracker piano keys to semitone offsets from the current octave.
/// Lower row: Z S X D C V G B H N J M; upper row: Q 2 W 3 E R 5 T 6 Y 7 U.
pub fn piano_key_semitone(key: Key) -> Option<i32> {
    Some(match key {
        Key::Z => 0,
        Key::S => 1,
        Key::X => 2,
        Key::D => 3,
        Key::C => 4,
        Key::V => 5,
        Key::G => 6,
        Key::B => 7,
        Key::H => 8,
        Key::N => 9,
        Key::J => 10,
        Key::M => 11,
        Key::Q => 12,
        Key::Key2 => 13,
        Key::W => 14,
        Key::Key3 => 15,
        Key::E => 16,
        Key::R => 17,
        Key::Key5 => 18,
        Key::T => 19,
        Key::Key6 => 20,
        Key::Y => 21,
        Key::Key7 => 22,
        Key::U => 23,
        _ => return None,
    })
}

fn key_hex_digit(key: Key) -> Option<u8> {
    Some(match key {
        Key::Key0 | Key::NumPad0 => 0,
        Key::Key1 | Key::NumPad1 => 1,
        Key::Key2 | Key::NumPad2 => 2,
        Key::Key3 | Key::NumPad3 => 3,
        Key::Key4 | Key::NumPad4 => 4,
        Key::Key5 | Key::NumPad5 => 5,
        Key::Key6 | Key::NumPad6 => 6,
        Key::Key7 | Key::NumPad7 => 7,
        Key::Key8 | Key::NumPad8 => 8,
        Key::Key9 | Key::NumPad9 => 9,
        Key::A => 10,
        Key::B => 11,
        Key::C => 12,
        Key::D => 13,
        Key::E => 14,
        Key::F => 15,
        _ => return None,
    })
}

fn number_key_value(key: Key) -> Option<usize> {
    Some(match key {
        Key::Key0 | Key::NumPad0 => 0,
        Key::Key1 | Key::NumPad1 => 1,
        Key::Key2 | Key::NumPad2 => 2,
        Key::Key3 | Key::NumPad3 => 3,
        Key::Key4 | Key::NumPad4 => 4,
        Key::Key5 | Key::NumPad5 => 5,
        Key::Key6 | Key::NumPad6 => 6,
        Key::Key7 | Key::NumPad7 => 7,
        Key::Key8 | Key::NumPad8 => 8,
        Key::Key9 | Key::NumPad9 => 9,
        _ => return None,
    })
}

fn key_letter(key: Key) -> Option<char> {
    Some(match key {
        Key::A => 'A',
        Key::B => 'B',
        Key::C => 'C',
        Key::D => 'D',
        Key::E => 'E',
        Key::F => 'F',
        Key::G => 'G',
        Key::H => 'H',
        Key::I => 'I',
        Key::J => 'J',
        Key::K => 'K',
        Key::L => 'L',
        Key::M => 'M',
        Key::N => 'N',
        Key::O => 'O',
        Key::P => 'P',
        Key::Q => 'Q',
        Key::R => 'R',
        Key::S => 'S',
        Key::T => 'T',
        Key::U => 'U',
        Key::V => 'V',
        Key::W => 'W',
        Key::X => 'X',
        Key::Y => 'Y',
        Key::Z => 'Z',
        _ => return None,
    })
}

pub fn key_to_char(key: Key, shift: bool) -> Option<char> {
    if let Some(d) = key_hex_digit(key) {
        if d < 10 {
            // Digits with Shift produce common US-layout symbols.
            if shift {
                return Some([')', '!', '@', '#', '$', '%', '^', '&', '*', '('][d as usize]);
            }
            return Some((b'0' + d) as char);
        }
    }
    if let Some(mut c) = key_letter(key) {
        if !shift {
            c = c.to_ascii_lowercase();
        }
        return Some(c);
    }
    Some(match key {
        Key::Space => ' ',
        Key::Period | Key::NumPadDot => '.',
        Key::Minus | Key::NumPadMinus => {
            if shift {
                '_'
            } else {
                '-'
            }
        }
        Key::Equal | Key::NumPadPlus => {
            if shift {
                '+'
            } else {
                '='
            }
        }
        Key::Comma => {
            if shift {
                '<'
            } else {
                ','
            }
        }
        Key::Slash | Key::NumPadSlash => '/',
        Key::Backslash => '\\',
        Key::LeftBracket => {
            if shift {
                '{'
            } else {
                '['
            }
        }
        Key::RightBracket => {
            if shift {
                '}'
            } else {
                ']'
            }
        }
        Key::Semicolon => {
            if shift {
                ':'
            } else {
                ';'
            }
        }
        Key::Apostrophe => {
            if shift {
                '"'
            } else {
                '\''
            }
        }
        Key::Backquote => {
            if shift {
                '~'
            } else {
                '`'
            }
        }
        Key::NumPadAsterisk => '*',
        _ => return None,
    })
}

impl App {
    pub fn handle_keys(&mut self, keys: &[Key], shift: bool, ctrl: bool) {
        if self.pattern_sel.is_none() {
            self.pattern_sel_loop = false;
            self.pattern_row_drag = false;
        }
        for &key in keys {
            if self.context_help.is_some() {
                self.handle_context_help_key(key);
            } else if self.dialog.is_some() {
                self.handle_dialog_key(key, shift, ctrl);
            } else {
                self.handle_global_key(key, shift, ctrl);
            }
        }
    }

    pub fn update_preview_hold(&mut self, held: &[Key]) {
        let still_keyboard = held.iter().any(|&k| piano_key_semitone(k).is_some());
        if !still_keyboard {
            self.release_live_recorded(LiveNoteSource::Keyboard);
        }
        if self.sample_preview_active {
            let still_active = {
                let eng = self.lock();
                eng.preview_sample_pos(self.selected_instrument, self.selected_sample)
                    .is_some()
                    || eng.sid_preview_active()
            };
            if !still_active {
                self.lock().stop_preview();
                self.sample_preview_active = false;
            }
        } else if (self.preview_active || self.midi_preview_owned)
            && self.midi_active_note.is_none()
            && !still_keyboard
        {
            self.lock().stop_preview();
            self.preview_active = false;
            self.preview_note = None;
            self.midi_preview_owned = false;
        }
    }

    pub(super) fn stop_preview_if_active(&mut self) {
        let row_preview = { self.lock().row_preview_active() };
        if row_preview || self.pattern_preview_active {
            let mut eng = self.lock();
            if eng.row_preview_active() {
                eng.stop();
            } else {
                eng.stop_preview();
            }
        } else if self.preview_active || self.sample_preview_active || self.midi_preview_owned {
            self.lock().stop_preview();
        }
        self.pattern_preview_active = false;
        self.preview_active = false;
        self.sample_preview_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
        self.midi_active_note = None;
    }

    /// Drain pending MIDI input events; call once per UI frame.
    pub fn poll_midi(&mut self, rx: &Receiver<MidiInputEvent>) {
        while let Ok(input) = rx.try_recv() {
            self.handle_midi_input_event(input);
        }
    }

    /// Apply a real MIDI input event with its source port classification.
    pub fn handle_midi_input_event(&mut self, input: MidiInputEvent) {
        if self.context_help.is_some() {
            self.drop_midi_key_if_released(input.event);
            return;
        }
        if matches!(self.dialog, Some(Dialog::SoundLab(_))) {
            self.handle_sound_lab_midi_event(input.event);
            return;
        }
        if self.dialog.is_some() {
            self.drop_midi_key_if_released(input.event);
            return;
        }
        if input.port != MidiPortKind::Generic && self.handle_launchkey_event(input.event) {
            return;
        }
        self.handle_midi_event(input.event);
    }

    /// Keep held-key bookkeeping correct when a dialog/help swallows MIDI
    /// input: a release received while the dialog is open still removes the
    /// key so it cannot become a ghost that restarts later.
    fn drop_midi_key_if_released(&mut self, event: MidiEvent) {
        match event {
            MidiEvent::NoteOff { note, .. }
            | MidiEvent::NoteOn {
                note, velocity: 0, ..
            } => {
                self.midi_keys_down.retain(|&n| n != note);
                self.midi_sustained.retain(|&n| n != note);
            }
            MidiEvent::ControlChange {
                controller: 120 | 123,
                value,
                ..
            } if value > 0 => {
                self.midi_keys_down.clear();
                self.midi_sustained.clear();
            }
            _ => {}
        }
    }

    /// Apply one MIDI input event (note preview, pattern entry, sustain pedal).
    pub fn handle_midi_event(&mut self, event: MidiEvent) {
        if self.context_help.is_some() {
            return;
        }
        if matches!(self.dialog, Some(Dialog::SoundLab(_))) {
            self.handle_sound_lab_midi_event(event);
            return;
        }
        if self.dialog.is_some() {
            return;
        }
        match event {
            MidiEvent::NoteOn {
                channel: _,
                note,
                velocity,
            } => {
                if velocity == 0 {
                    self.midi_note_off(note);
                } else {
                    self.midi_note_on(note);
                }
            }
            MidiEvent::NoteOff { channel: _, note } => self.midi_note_off(note),
            MidiEvent::ControlChange {
                channel: _,
                controller,
                value,
            } => match controller {
                64 => self.midi_set_sustain(value >= 64),
                120 | 123 => {
                    self.midi_keys_down.clear();
                    self.midi_sustained.clear();
                    self.midi_sustain = false;
                    self.clear_live_record_state();
                    self.stop_midi_preview();
                }
                _ => {}
            },
            MidiEvent::ProgramChange { .. } => {}
            MidiEvent::RealTime { status } => match status {
                0xFA => {
                    // MIDI Start (e.g. Launchkey Play in standalone firmware 1.2).
                    if !self.lock().transport_playing() {
                        self.execute_action(Action::PlayFromCursor);
                    }
                }
                0xFB => {
                    let paused = {
                        let eng = self.lock();
                        eng.playing && eng.paused
                    };
                    if paused {
                        self.execute_action(Action::PauseResume);
                    }
                }
                0xFC => {
                    if self.lock().playing {
                        self.execute_action(Action::Stop);
                    }
                }
                _ => {}
            },
        }
    }

    // ---- Novation Launchkey Mini integration -------------------------------

    /// Consume Launchkey control events. Returns true when the event was
    /// handled here so it is not also treated as a piano note.
    fn handle_launchkey_event(&mut self, event: MidiEvent) -> bool {
        match event {
            MidiEvent::NoteOn {
                channel,
                note,
                velocity,
            } => {
                if self.launchkey_pad_mode == 2 && channel == 0 && Self::is_session_pad_note(note) {
                    if velocity > 0 {
                        self.launchkey_session_pad(note);
                    }
                    return true;
                }
                // Device-select and navigation layouts send high channel-1
                // notes; consume them so they do not trigger piano notes.
                if self.launchkey_pad_mode == 9
                    && channel == 0
                    && ((64..=71).contains(&note) || (80..=87).contains(&note))
                {
                    return true;
                }
                false
            }
            MidiEvent::NoteOff { channel, note } => {
                (self.launchkey_pad_mode == 2 && channel == 0 && Self::is_session_pad_note(note))
                    || (self.launchkey_pad_mode == 9
                        && channel == 0
                        && ((64..=71).contains(&note) || (80..=87).contains(&note)))
            }
            MidiEvent::ControlChange {
                channel,
                controller,
                value,
            } => {
                match controller {
                    108 => {
                        self.launchkey_shift = value >= 64;
                        return true;
                    }
                    115 => {
                        if value > 0 {
                            self.launchkey_play_pressed();
                        }
                        return true;
                    }
                    117 => {
                        if value > 0 {
                            self.launchkey_record_pressed();
                        }
                        return true;
                    }
                    116 => {
                        if value > 0 {
                            self.execute_action(Action::Stop);
                        }
                        return true;
                    }
                    118 => {
                        if value > 0 {
                            self.execute_action(Action::PlayPattern);
                        }
                        return true;
                    }
                    105 => {
                        if value > 0 {
                            self.launchkey_cycle_ssm();
                        }
                        return true;
                    }
                    104 => {
                        if value > 0 {
                            self.launchkey_scene_launch();
                        }
                        return true;
                    }
                    103 => {
                        if value > 0 && self.launchkey_shift {
                            self.launchkey_step_channel(-1);
                        }
                        return true;
                    }
                    102 => {
                        if value > 0 && self.launchkey_shift {
                            self.launchkey_step_channel(1);
                        }
                        return true;
                    }
                    21..=28 => {
                        let idx = (controller - 21) as usize;
                        if value != self.launchkey_knob_last[idx] {
                            self.launchkey_knob_last[idx] = value;
                            self.launchkey_knob(idx, value);
                        }
                        return true;
                    }
                    3 if channel == 15 => {
                        self.launchkey_set_pad_mode(value);
                        return true;
                    }
                    9 if channel == 15 => {
                        return true;
                    }
                    _ => {}
                }
                false
            }
            _ => false,
        }
    }

    fn is_session_pad_note(note: u8) -> bool {
        (96..=103).contains(&note) || (112..=119).contains(&note)
    }

    fn launchkey_play_pressed(&mut self) {
        let (playing, paused) = {
            let eng = self.lock();
            (eng.transport_playing(), eng.paused)
        };
        if playing {
            if paused {
                self.execute_action(Action::PauseResume);
            } else {
                self.execute_action(Action::Stop);
            }
        } else if self.launchkey_shift {
            self.execute_action(Action::PlayPattern);
        } else {
            self.execute_action(Action::PlayFromCursor);
        }
    }

    fn launchkey_record_pressed(&mut self) {
        if !self.live_record {
            self.toggle_live_record();
            if !self.lock().transport_playing() {
                self.execute_action(Action::PlayPattern);
                self.set_status("Launchkey Record: live recording (pattern loop)");
            }
        } else {
            self.toggle_live_record();
        }
    }

    fn launchkey_scene_launch(&mut self) {
        if self.screen == Screen::Jam {
            self.execute_action(Action::JamPlaySelected);
        } else {
            self.execute_action(Action::PlayPattern);
        }
    }

    fn launchkey_cycle_ssm(&mut self) {
        self.launchkey_ssm_mode = (self.launchkey_ssm_mode + 1) % 4;
        let label = match self.launchkey_ssm_mode {
            0 => "CLIPS",
            1 => "STOP",
            2 => "SOLO",
            _ => "MUTE",
        };
        self.set_status(format!("Launchkey Stop/Solo/Mute pads: {}", label));
    }

    fn launchkey_set_pad_mode(&mut self, value: u8) {
        if self.launchkey_pad_mode == value {
            return;
        }
        self.launchkey_pad_mode = value;
        let label = match value {
            1 => "DRUM",
            2 => "SESSION",
            3 => "SCALE CHORDS",
            4 => "USER CHORDS",
            9 => "DEVICE SELECT",
            10 => "NAVIGATION",
            0 | 5 => "CUSTOM 0",
            6 => "CUSTOM 1",
            7 => "CUSTOM 2",
            8 => "CUSTOM 3",
            _ => "UNKNOWN",
        };
        self.set_status(format!("Launchkey pad layout: {}", label));
    }

    fn launchkey_session_pad(&mut self, note: u8) {
        if (96..=103).contains(&note) {
            let ch = (note - 96) as usize;
            self.execute_action(Action::ChannelMute(ch));
            return;
        }
        if (112..=119).contains(&note) {
            let ch = (note - 112) as usize;
            match self.launchkey_ssm_mode {
                0 => {
                    let len = self.lock().module.orders.len();
                    let order = self.jam_page * JAM_PER_PAGE + ch;
                    if order < len {
                        self.jam_clip(order, false);
                    } else {
                        self.set_status(format!("Launchkey clip {:02X}: no order", order));
                    }
                }
                1 => {
                    let channels = self.lock().module.channels;
                    if ch < channels {
                        {
                            let __engine_arc = Arc::clone(&self.engine);
                            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                            eng.stop_channel(ch);
                        }
                        self.set_status(format!("Stopped channel {}", ch + 1));
                    }
                }
                2 => self.execute_action(Action::ChannelSolo(ch)),
                _ => self.execute_action(Action::ChannelMute(ch)),
            }
        }
    }

    fn launchkey_step_channel(&mut self, delta: i32) {
        let channels = self.lock().module.channels.max(1);
        self.cursor_channel =
            (self.cursor_channel as i32 + delta).rem_euclid(channels as i32) as usize;
        self.ensure_cursor_visible();
        self.set_status(format!("Channel {:02}", self.cursor_channel + 1));
    }

    fn launchkey_knob(&mut self, idx: usize, value: u8) {
        if idx >= 8 {
            return;
        }
        let v = value as u32;
        match idx {
            0 => {
                let bpm = 40 + (v * 200 + 63) / 127;
                {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    eng.set_bpm(bpm);
                    eng.module.modified = true;
                }
                self.set_status(format!("Tempo {} BPM", bpm));
            }
            1 => {
                let swing = 20 + (v * 60 + 63) / 127;
                {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    eng.set_swing(swing as u8);
                }
                if swing == 50 {
                    self.set_status("Swing 50% (straight)");
                } else {
                    self.set_status(format!("Swing {}%", swing));
                }
            }
            2 => {
                let speed = 1 + (v * 30 + 63) / 127;
                {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    eng.set_speed(speed);
                    eng.module.modified = true;
                }
                self.set_status(format!("Speed {} ticks/row", speed));
            }
            3 => {
                if self.launchkey_shift {
                    // Shift + knob 4: master output gain (0..=200%).
                    let mv = ((v * MAX_MASTER_VOLUME as u32 + 63) / 127) as u8;
                    self.set_master_volume(mv);
                } else {
                    let gv = ((v * 64 + 63) / 127) as u8;
                    {
                        let __engine_arc = Arc::clone(&self.engine);
                        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                        eng.set_global_volume(gv);
                    }
                    self.set_status(format!("Global volume {}", gv));
                }
            }
            4 => {
                let step = ((v * MAX_EDIT_STEP as u32 + 63) / 127) as usize;
                self.set_edit_step(step);
            }
            5 => {
                let ins = 1 + (v * (MAX_INSTRUMENTS as u32 - 1) + 63) / 127;
                self.select_instrument(ins as u8);
                self.set_status(format!("Instrument {:02X}", ins));
            }
            6 => {
                if self.launchkey_shift {
                    // Shift + knob 7: selected channel's mixer fader (0..=200%).
                    let vol = ((v * MAX_CHANNEL_VOLUME as u32 + 63) / 127) as u8;
                    let channels = self.lock().module.channels.max(1);
                    let ch = self.cursor_channel.min(channels - 1);
                    self.ch_page = ch / SIDEBAR_MIX_CHANNELS;
                    self.set_channel_mix_volume(ch, vol);
                } else {
                    let channels = self.lock().module.channels.max(1);
                    let ch = ((v * channels as u32) / 128) as usize;
                    self.cursor_channel = ch.min(channels - 1);
                    self.ensure_cursor_visible();
                    self.set_status(format!("Channel {:02}", self.cursor_channel + 1));
                }
            }
            _ => {
                let len = self.lock().module.orders.len();
                if len > 0 {
                    let order = (((v * len as u32) / 128) as usize).min(len - 1);
                    self.select_order(order);
                    self.set_status(format!("Order {:02X}", order));
                }
            }
        }
    }

    /// Sound Lab modal: MIDI notes audition the generated sample directly.
    fn handle_sound_lab_midi_event(&mut self, event: MidiEvent) {
        match event {
            MidiEvent::NoteOn {
                channel: _,
                note,
                velocity,
            } => {
                if velocity == 0 {
                    self.sound_lab_midi_note_off(note);
                } else if midi_note_to_xm(note).is_some() {
                    self.midi_keys_down.retain(|&n| n != note);
                    self.midi_keys_down.push(note);
                    self.midi_active_note = Some(note);
                    self.sound_lab_preview_midi(note);
                }
            }
            MidiEvent::NoteOff { channel: _, note } => self.sound_lab_midi_note_off(note),
            MidiEvent::ControlChange {
                channel: _,
                controller,
                value,
            } => {
                if matches!(controller, 120 | 123) && value > 0 {
                    self.midi_keys_down.clear();
                    self.midi_active_note = None;
                    self.sound_lab_stop_preview();
                }
            }
            _ => {}
        }
    }

    fn sound_lab_preview_midi(&mut self, midi_note: u8) {
        if let Some(xm_note) = midi_note_to_xm(midi_note) {
            self.sound_lab_preview_note(xm_note);
        }
    }

    fn sound_lab_midi_note_off(&mut self, midi_note: u8) {
        self.midi_keys_down.retain(|&n| n != midi_note);
        if self.midi_keys_down.is_empty() {
            self.midi_active_note = None;
            self.sound_lab_stop_preview();
        } else if self.midi_active_note == Some(midi_note) {
            if let Some(&last) = self.midi_keys_down.last() {
                self.midi_active_note = Some(last);
                self.sound_lab_preview_midi(last);
            }
        }
    }

    fn midi_note_on(&mut self, midi_note: u8) {
        let Some(xm_note) = midi_note_to_xm(midi_note) else {
            return;
        };
        let was_down = self.midi_keys_down.contains(&midi_note);
        self.midi_keys_down.retain(|&n| n != midi_note);
        self.midi_keys_down.push(midi_note);
        self.midi_sustained.retain(|&n| n != midi_note);
        self.midi_active_note = Some(midi_note);
        self.start_midi_preview(midi_note);
        if !was_down {
            if self.live_recording_active() {
                self.record_live_note(xm_note, LiveNoteSource::Midi(midi_note));
            } else if self.screen == Screen::Pattern && self.edit_mode && self.cursor_pos == 0 {
                if self.step_entry_allowed() {
                    self.write_note_at_cursor(xm_note);
                } else if !self.live_record {
                    self.set_status("Playback: keys audition only - press REC to record live");
                }
            }
        }
    }

    fn midi_note_off(&mut self, midi_note: u8) {
        self.midi_keys_down.retain(|&n| n != midi_note);
        if self.midi_sustain {
            if midi_note_to_xm(midi_note).is_some() && !self.midi_sustained.contains(&midi_note) {
                self.midi_sustained.push(midi_note);
            }
            return;
        }
        self.midi_sustained.retain(|&n| n != midi_note);
        self.release_live_recorded(LiveNoteSource::Midi(midi_note));
        if self.midi_active_note == Some(midi_note)
            || (self.midi_keys_down.is_empty() && self.midi_sustained.is_empty())
        {
            self.midi_retrigger_from_held();
        }
    }

    fn midi_set_sustain(&mut self, on: bool) {
        if self.midi_sustain == on {
            return;
        }
        self.midi_sustain = on;
        if !on {
            let released: Vec<u8> = self.midi_sustained.drain(..).collect();
            for note in released {
                if !self.midi_keys_down.contains(&note) {
                    self.release_live_recorded(LiveNoteSource::Midi(note));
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

    fn midi_retrigger_from_held(&mut self) {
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

    fn start_midi_preview(&mut self, midi_note: u8) {
        let Some(xm_note) = midi_note_to_xm(midi_note) else {
            return;
        };
        let note = if self.screen == Screen::Jam {
            let snapped = if self.jam_scale_lock {
                snap_note_to_scale(xm_note, self.jam_root, self.jam_scale)
            } else {
                xm_note
            };
            self.jam_last_note = Some(snapped);
            snapped
        } else {
            xm_note
        };
        {
            let __engine_arc = Arc::clone(&self.engine);
            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            if self.screen == Screen::Sample {
                eng.preview_sample_on(self.selected_instrument, self.selected_sample, note);
            } else {
                eng.preview_note_on(self.selected_instrument, note);
            }
        }
        self.sample_preview_active = false;
        self.preview_active = true;
        self.preview_note = Some(note);
        self.midi_preview_owned = true;
    }

    fn stop_midi_preview(&mut self) {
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
    fn preview_piano_key(&mut self, key: Key) -> bool {
        self.preview_piano_key_inner(key, false)
    }

    /// Audition a piano key with the currently selected sample directly.
    fn preview_sample_piano_key(&mut self, key: Key) -> bool {
        self.preview_piano_key_inner(key, true)
    }

    fn preview_piano_key_inner(&mut self, key: Key, selected_sample: bool) -> bool {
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

    fn handle_global_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        if key == Key::Escape && self.instrument_drag.is_some() {
            self.instrument_drag = None;
            self.set_status("Instrument move cancelled");
            return;
        }
        // A floating dropdown captures navigation keys while open.
        if self.theme_menu_open {
            let count = Theme::all().len();
            match key {
                Key::Escape => {
                    self.theme_menu_open = false;
                    self.theme_menu_hover = None;
                    return;
                }
                Key::Up | Key::Down => {
                    let cur = self
                        .theme_menu_hover
                        .unwrap_or(self.theme.index())
                        .min(count.saturating_sub(1));
                    let next = if key == Key::Up {
                        (cur + count.saturating_sub(1)) % count.max(1)
                    } else {
                        (cur + 1) % count.max(1)
                    };
                    self.theme_menu_hover = Some(next);
                    return;
                }
                Key::Enter => {
                    if let Some(idx) = self.theme_menu_hover {
                        self.execute_action(Action::ThemeSelect(idx));
                    }
                    return;
                }
                _ => {
                    self.theme_menu_open = false;
                    self.theme_menu_hover = None;
                }
            }
        }
        if self.jam_scale_menu_open {
            let count = JAM_SCALES.len();
            match key {
                Key::Escape => {
                    self.jam_scale_menu_open = false;
                    self.jam_scale_menu_hover = None;
                    return;
                }
                Key::Up | Key::Down => {
                    let cur = self
                        .jam_scale_menu_hover
                        .unwrap_or(self.jam_scale.min(count.saturating_sub(1)));
                    let next = if key == Key::Up {
                        (cur + count.saturating_sub(1)) % count.max(1)
                    } else {
                        (cur + 1) % count.max(1)
                    };
                    self.jam_scale_menu_hover = Some(next);
                    return;
                }
                Key::Enter => {
                    if let Some(idx) = self.jam_scale_menu_hover {
                        self.execute_action(Action::JamScaleSelect(idx));
                    }
                    return;
                }
                _ => {
                    self.jam_scale_menu_open = false;
                    self.jam_scale_menu_hover = None;
                }
            }
        }
        if self.chord_type_menu_open {
            let count = CHORD_TYPES.len();
            match key {
                Key::Escape => {
                    self.chord_type_menu_open = false;
                    self.chord_type_menu_hover = None;
                    return;
                }
                Key::Up | Key::Down => {
                    let cur = self
                        .chord_type_menu_hover
                        .unwrap_or(self.chord_type.min(count.saturating_sub(1)));
                    let next = if key == Key::Up {
                        (cur + count.saturating_sub(1)) % count.max(1)
                    } else {
                        (cur + 1) % count.max(1)
                    };
                    self.chord_type_menu_hover = Some(next);
                    return;
                }
                Key::Enter => {
                    if let Some(idx) = self.chord_type_menu_hover {
                        self.execute_action(Action::ChordTypeSelect(idx));
                    }
                    return;
                }
                _ => {
                    self.chord_type_menu_open = false;
                    self.chord_type_menu_hover = None;
                }
            }
        }
        // Delete removes the selected instrument while the INSTRUMENTS list
        // has focus (equivalent to its '-' button).
        if key == Key::Delete
            && !shift
            && !ctrl
            && self.instrument_list_focus
            && self.selected_instrument_group.is_none()
            && self.selected_field.is_none()
        {
            self.request_remove_instrument();
            return;
        }
        // Function keys first.
        match key {
            Key::F1 => {
                self.open_context_help();
                return;
            }
            Key::F2 => {
                if self.screen == Screen::Grid {
                    self.stop_grid_preview_if_active();
                }
                self.screen = Screen::Pattern;
                self.grid_note_latch = false;
                self.grid_palette_popup = None;
                self.grid_note_picker = None;
                self.stop_preview_if_active();
                return;
            }
            Key::F3 => {
                if self.screen == Screen::Grid {
                    self.stop_grid_preview_if_active();
                }
                self.screen = Screen::Instrument;
                self.grid_note_latch = false;
                self.grid_palette_popup = None;
                self.grid_note_picker = None;
                self.stop_preview_if_active();
                return;
            }
            Key::F4 => {
                self.execute_action(Action::Tab(Screen::Grid));
                return;
            }
            Key::F12 => {
                if self.screen == Screen::Grid {
                    self.stop_grid_preview_if_active();
                }
                self.screen = Screen::Orders;
                self.grid_note_latch = false;
                self.grid_palette_popup = None;
                self.grid_note_picker = None;
                self.stop_preview_if_active();
                return;
            }
            Key::F5 => {
                self.execute_action(Action::PlaySong);
                return;
            }
            Key::F6 => {
                self.execute_action(Action::PlayPattern);
                return;
            }
            Key::F7 => {
                self.execute_action(Action::PlayFromCursor);
                return;
            }
            Key::F8 => {
                self.execute_action(Action::Stop);
                return;
            }
            Key::F9 => {
                self.stop_preview_if_active();
                self.open_file_browser(FileMode::OpenModule);
                return;
            }
            Key::F10 => {
                self.stop_preview_if_active();
                self.open_file_browser(FileMode::SaveModule);
                return;
            }
            Key::F11 => {
                self.stop_preview_if_active();
                self.open_file_browser(FileMode::ExportWav);
                return;
            }
            _ => {}
        }
        if !ctrl
            && key == Key::Space
            && matches!(
                self.screen,
                Screen::Pattern | Screen::Arranger | Screen::Visualizer | Screen::Grid
            )
        {
            // Space toggles play/pause in place: start when stopped, pause
            // when playing, resume from the same position on the next press.
            // On GRID, starting mirrors F5 (the grid page preview).
            // F5 remains the play-from-start shortcut.
            if self.lock().playing {
                self.execute_action(Action::PauseResume);
            } else {
                self.execute_action(Action::PlaySong);
            }
            return;
        }
        if ctrl && key == Key::Space {
            self.execute_action(Action::ToggleEditMode);
            return;
        }
        if !ctrl && matches!(key, Key::P | Key::Pause) {
            self.execute_action(Action::PauseResume);
            return;
        }
        if !ctrl && key == Key::I {
            if self.screen == Screen::Grid {
                self.grid_open_picker(self.grid_col);
            } else {
                self.execute_action(Action::SongInfo);
            }
            return;
        }
        if ctrl {
            if key == Key::PageUp {
                self.song_step(-1);
                return;
            }
            if key == Key::PageDown {
                self.song_step(1);
                return;
            }
            if shift && key == Key::S {
                self.stop_preview_if_active();
                self.open_file_browser(FileMode::SaveProject);
                return;
            }
            if shift && key == Key::B {
                self.execute_action(Action::Tab(Screen::Grid));
                return;
            }
            if shift && key == Key::M {
                self.execute_action(Action::Tab(Screen::Arranger));
                return;
            }
            if shift && key == Key::D {
                self.open_sound_lab();
                return;
            }
            if key == Key::J {
                self.execute_action(Action::Tab(Screen::Jam));
                return;
            }
            if key == Key::K {
                self.execute_action(Action::Tab(Screen::Visualizer));
                return;
            }
            if key == Key::T {
                if shift {
                    self.execute_action(Action::ThemeCycle);
                } else {
                    self.execute_action(Action::OpenTutorial);
                }
                return;
            }
            if shift && key == Key::W {
                self.execute_action(Action::ExportPatternWav);
                return;
            }
            if key == Key::R {
                if shift {
                    self.execute_action(Action::RescanMidi);
                } else {
                    self.toggle_live_record();
                }
                return;
            }
            if key == Key::H {
                if shift {
                    self.cycle_chord_type();
                } else {
                    self.toggle_chord_mode();
                }
                return;
            }
            if key == Key::G {
                let instr_range = self.instrument_sel.is_some();
                let instr_screen = self.screen == Screen::Instrument;
                if shift {
                    if self.selected_instrument_group.is_some() || instr_screen || instr_range {
                        self.execute_action(Action::InstrumentGroupToggleSelected);
                    } else {
                        self.execute_action(Action::GroupToggleSelected);
                    }
                } else if instr_range || instr_screen {
                    self.execute_action(Action::InstrumentGroupCreate);
                } else if self.screen == Screen::Pattern {
                    self.execute_action(Action::GroupCreate);
                } else {
                    self.set_status(
                        "Channel groups: Pattern F2; instrument groups: Instrument F3 or Shift-click instruments",
                    );
                }
                return;
            }
            if self.screen == Screen::Grid {
                match key {
                    Key::C => {
                        self.grid_copy_selection(false);
                        return;
                    }
                    Key::X => {
                        self.grid_copy_selection(true);
                        return;
                    }
                    Key::V => {
                        self.grid_paste();
                        return;
                    }
                    Key::A => {
                        self.grid_select_all();
                        return;
                    }
                    Key::E => {
                        self.grid_open_generator();
                        return;
                    }
                    Key::D if !shift => {
                        self.grid_duplicate_next_page();
                        return;
                    }
                    Key::Up => {
                        self.grid_rotate_selection(-1);
                        return;
                    }
                    Key::Down => {
                        self.grid_rotate_selection(1);
                        return;
                    }
                    Key::Left | Key::Right => {
                        self.grid_mirror_selection();
                        return;
                    }
                    _ => {}
                }
            }
            if self.screen == Screen::Pattern {
                if key == Key::P {
                    self.open_pattern_tools();
                    return;
                }
                if key == Key::W {
                    self.toggle_pattern_wrap();
                    return;
                }
                if !shift {
                    if let Some(d) = number_key_value(key) {
                        self.set_edit_step(d);
                        return;
                    }
                }
                if matches!(key, Key::Minus | Key::NumPadMinus) {
                    self.adjust_edit_step(-1);
                    return;
                }
                if matches!(key, Key::Equal | Key::NumPadPlus) {
                    self.adjust_edit_step(1);
                    return;
                }
                if shift {
                    let delta = match key {
                        Key::Up => Some(1),
                        Key::Down => Some(-1),
                        Key::PageUp => Some(12),
                        Key::PageDown => Some(-12),
                        _ => None,
                    };
                    if let Some(d) = delta {
                        self.pattern_transpose(d);
                        return;
                    }
                }
                match key {
                    Key::C if shift => {
                        self.pattern_copy_track(false);
                        return;
                    }
                    Key::X if shift => {
                        self.pattern_copy_track(true);
                        return;
                    }
                    Key::V if shift => {
                        self.pattern_paste_track();
                        return;
                    }
                    Key::F if shift => {
                        self.cycle_copy_scope();
                        return;
                    }
                    Key::C => {
                        self.pattern_copy(false);
                        return;
                    }
                    Key::X => {
                        self.pattern_copy(true);
                        return;
                    }
                    Key::V => {
                        self.pattern_paste();
                        return;
                    }
                    Key::A => {
                        self.pattern_select_all();
                        return;
                    }
                    Key::E => {
                        self.pattern_interpolate();
                        return;
                    }
                    _ => {}
                }
            }
            match key {
                Key::S => {
                    self.quick_save();
                    return;
                }
                Key::O => {
                    self.open_file_browser(FileMode::OpenModule);
                    return;
                }
                Key::N => {
                    self.request_new_module();
                    return;
                }
                Key::I => {
                    self.screen = Screen::Instrument;
                    self.grid_palette_popup = None;
                    self.grid_note_picker = None;
                    self.open_file_browser(FileMode::ImportSample);
                    return;
                }
                Key::F => {
                    self.toggle_follow_playback();
                    return;
                }
                Key::M => {
                    self.open_file_browser(FileMode::ExportMod);
                    return;
                }
                Key::Z => {
                    if shift {
                        self.do_redo();
                    } else {
                        self.do_undo();
                    }
                    self.clamp_all();
                    return;
                }
                Key::Y => {
                    self.do_redo();
                    self.clamp_all();
                    return;
                }
                Key::Up => {
                    if !matches!(self.screen, Screen::Orders | Screen::Arranger) {
                        self.execute_action(Action::InstrPrev);
                        return;
                    }
                }
                Key::Down => {
                    if !matches!(self.screen, Screen::Orders | Screen::Arranger) {
                        self.execute_action(Action::InstrNext);
                        return;
                    }
                }
                _ => {}
            }
        }
        if key == Key::Escape {
            if self.grid_note_picker.is_some() {
                self.grid_close_note_picker();
                return;
            }
            if self.grid_palette_popup.is_some() {
                self.grid_close_palette_popup();
                return;
            }
            if self.selected_instrument_group.is_some() {
                self.selected_instrument_group = None;
                self.set_status("Instrument group selection cleared");
                return;
            }
            if self.instrument_sel.is_some() {
                self.instrument_sel = None;
                self.set_status("Instrument selection cleared");
                return;
            }
            if self.selected_group.is_some() {
                self.selected_group = None;
                self.set_status("Group selection cleared");
                return;
            }
            if self.num_edit.is_some() || self.selected_field.is_some() {
                self.num_edit = None;
                self.selected_field = None;
                return;
            }
            if self.screen == Screen::Grid
                && self.grid_setup_mode
                && !self.lock().module.grids.is_empty()
            {
                self.grid_close_setup();
                return;
            }
            if self.screen == Screen::Grid && self.grid_note_latch {
                self.grid_note_latch = false;
                self.set_status("GRID root note edit cancelled");
                return;
            }
            if self.screen == Screen::Grid && (self.grid_sel.is_some() || self.grid_drag_active) {
                self.grid_sel = None;
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
                self.set_status("GRID selection cleared");
                return;
            }
            if self.pattern_sel.is_some() {
                self.clear_pattern_selection();
                return;
            }
            if self.lock().playing {
                self.execute_action(Action::Stop);
                return;
            }
            if self.screen != Screen::Pattern {
                self.screen = Screen::Pattern;
                return;
            }
            if self.edit_mode {
                self.edit_mode = false;
                self.set_status("EDIT OFF (JAZZ) - keys audition only; press REC to record");
            }
            return;
        }

        match self.screen {
            Screen::Pattern => self.handle_pattern_key(key, shift, ctrl),
            Screen::Instrument => self.handle_instrument_key(key, shift, ctrl),
            Screen::Sample => self.handle_sample_key(key, shift, ctrl),
            Screen::Orders => self.handle_orders_key(key, shift, ctrl),
            Screen::Arranger => self.handle_arranger_key(key, shift, ctrl),
            Screen::Grid => self.handle_grid_key(key, shift, ctrl),
            Screen::Jam => self.handle_jam_key(key, shift, ctrl),
            Screen::Help | Screen::Visualizer => {}
            Screen::Tutorial => self.handle_tutorial_key(key),
        }
    }

    // ---- Pattern editor keys ------------------------------------------------

    fn handle_pattern_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        if ctrl {
            return;
        }
        if let Some(_gi) = self.selected_group {
            match key {
                Key::Enter | Key::Space => {
                    self.execute_action(Action::GroupToggleSelected);
                    return;
                }
                Key::Delete | Key::Backspace => {
                    self.execute_action(Action::GroupRemoveSelected);
                    return;
                }
                Key::R => {
                    self.execute_action(Action::GroupRenameSelected);
                    return;
                }
                Key::Left
                | Key::Right
                | Key::Up
                | Key::Down
                | Key::PageUp
                | Key::PageDown
                | Key::Home
                | Key::End
                | Key::Tab => {
                    self.selected_group = None;
                }
                _ => return,
            }
        }
        let (rows, channels, lanes, visible_channels) = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            (
                eng.module
                    .pattern_at(self.current_pattern_index(&eng.module))
                    .map(|p| p.rows)
                    .unwrap_or(64),
                eng.module.channels.max(1),
                eng.module.pattern_lanes(),
                eng.module.visible_pattern_channels(),
            )
        };
        let cursor_visible = lanes
            .iter()
            .any(|lane| matches!(lane, PatternLane::Channel(ch) if *ch == self.cursor_channel));
        if !cursor_visible {
            self.set_status("All channels are collapsed - expand a group header to edit");
            return;
        }
        if key == Key::Enter {
            self.open_fx_assist();
            return;
        }
        // Live recording: while playing with REC armed, note keys write at the
        // playing row regardless of the cursor column and do not advance it.
        if self.live_recording_active() {
            if let Some(semi) = piano_key_semitone(key) {
                let raw = 1 + self.octave as i32 * 12 + semi;
                if raw > 96 {
                    return;
                }
                let note = raw as u8;
                {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    eng.preview_note_on(self.selected_instrument, note);
                }
                self.sample_preview_active = false;
                self.preview_active = true;
                self.preview_note = Some(note);
                self.midi_preview_owned = false;
                self.record_live_note(note, LiveNoteSource::Keyboard);
                return;
            }
            if matches!(key, Key::Key1 | Key::Backquote | Key::Backspace) {
                self.record_live_note_off_at_playhead();
                return;
            }
        }
        // Shift+Left/Right extends the block selection by whole visible channels.
        if shift && matches!(key, Key::Left | Key::Right) {
            self.begin_pattern_selection();
            let dir = if key == Key::Left { -1 } else { 1 };
            self.cursor_channel = step_visible_channel(&visible_channels, self.cursor_channel, dir);
            self.update_pattern_selection();
            self.ensure_cursor_visible();
            return;
        }
        match key {
            Key::Up => {
                if shift {
                    self.begin_pattern_selection();
                } else {
                    self.clear_pattern_block();
                }
                if self.cursor_row > 0 {
                    self.cursor_row -= 1;
                } else {
                    self.cursor_row = rows.saturating_sub(1);
                }
                if shift {
                    self.update_pattern_selection();
                }
                self.ensure_cursor_visible();
                if !shift {
                    self.preview_cursor_pattern_cell();
                }
                return;
            }
            Key::Down => {
                if shift {
                    self.begin_pattern_selection();
                } else {
                    self.clear_pattern_block();
                }
                self.cursor_row = (self.cursor_row + 1) % rows.max(1);
                if shift {
                    self.update_pattern_selection();
                }
                self.ensure_cursor_visible();
                if !shift {
                    self.preview_cursor_pattern_cell();
                }
                return;
            }
            Key::PageUp => {
                if shift {
                    self.begin_pattern_selection();
                } else {
                    self.clear_pattern_block();
                }
                let step = 16.min(rows);
                self.cursor_row = self.cursor_row.saturating_sub(step);
                if shift {
                    self.update_pattern_selection();
                }
                self.ensure_cursor_visible();
                if !shift {
                    self.preview_cursor_pattern_cell();
                }
                return;
            }
            Key::PageDown => {
                if shift {
                    self.begin_pattern_selection();
                } else {
                    self.clear_pattern_block();
                }
                let step = 16.min(rows);
                self.cursor_row = (self.cursor_row + step).min(rows.saturating_sub(1));
                if shift {
                    self.update_pattern_selection();
                }
                self.ensure_cursor_visible();
                if !shift {
                    self.preview_cursor_pattern_cell();
                }
                return;
            }
            Key::Home => {
                if shift {
                    self.begin_pattern_selection();
                } else {
                    self.clear_pattern_block();
                }
                self.cursor_row = 0;
                if shift {
                    self.update_pattern_selection();
                }
                self.ensure_cursor_visible();
                if !shift {
                    self.preview_cursor_pattern_cell();
                }
                return;
            }
            Key::End => {
                if shift {
                    self.begin_pattern_selection();
                } else {
                    self.clear_pattern_block();
                }
                self.cursor_row = rows.saturating_sub(1);
                if shift {
                    self.update_pattern_selection();
                }
                self.ensure_cursor_visible();
                if !shift {
                    self.preview_cursor_pattern_cell();
                }
                return;
            }
            Key::Tab => {
                self.clear_pattern_block();
                let dir = if shift { -1 } else { 1 };
                self.cursor_channel =
                    step_visible_channel(&visible_channels, self.cursor_channel, dir);
                self.ensure_cursor_visible();
                return;
            }
            Key::Left => {
                self.clear_pattern_block();
                if self.cursor_pos > 0 {
                    self.cursor_pos -= 1;
                } else {
                    self.cursor_channel =
                        step_visible_channel(&visible_channels, self.cursor_channel, -1);
                    self.cursor_pos = 7;
                }
                let _ = (channels, &lanes);
                self.ensure_cursor_visible();
                return;
            }
            Key::Right => {
                self.clear_pattern_block();
                if self.cursor_pos < 7 {
                    self.cursor_pos += 1;
                } else {
                    self.cursor_channel =
                        step_visible_channel(&visible_channels, self.cursor_channel, 1);
                    self.cursor_pos = 0;
                }
                let _ = (channels, &lanes);
                self.ensure_cursor_visible();
                return;
            }
            Key::LeftBracket | Key::Minus => {
                self.octave = self.octave.saturating_sub(1);
                self.set_status(format!("Octave {}", self.octave));
                return;
            }
            Key::RightBracket | Key::Equal => {
                self.octave = (self.octave + 1).min(7);
                self.set_status(format!("Octave {}", self.octave));
                return;
            }
            Key::Insert => {
                if self.edit_mode {
                    self.insert_pattern_row();
                }
                return;
            }
            Key::Delete => {
                if self.edit_mode {
                    if shift {
                        self.delete_pattern_row();
                    } else if self.pattern_sel.is_some() {
                        self.pattern_clear_selection();
                    } else {
                        self.clear_current_cell();
                    }
                }
                return;
            }
            _ => {}
        }

        // Cursor position 0: note column.
        if self.cursor_pos == 0 {
            if let Some(semi) = piano_key_semitone(key) {
                let raw = 1 + self.octave as i32 * 12 + semi;
                if raw > 96 {
                    return;
                }
                let note = raw as u8;
                // Audition the note.
                {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    eng.preview_note_on(self.selected_instrument, note);
                }
                self.sample_preview_active = false;
                self.preview_active = true;
                self.preview_note = Some(note);
                self.midi_preview_owned = false;
                if self.edit_mode {
                    if self.step_entry_allowed() {
                        self.write_note_at_cursor(note);
                    } else if !self.live_record {
                        self.set_status("Playback: keys audition only - press REC to record live");
                    }
                }
                return;
            }
            if key == Key::Key1 || key == Key::Backquote || key == Key::Backspace {
                if self.edit_mode {
                    if self.step_entry_allowed() {
                        self.write_note_off_at_cursor();
                    } else if !self.live_record {
                        self.set_status("Playback: keys audition only - press REC to record live");
                    }
                }
                return;
            }
            return;
        }

        // Instrument column positions 1..=2.
        if self.cursor_pos == 1 || self.cursor_pos == 2 {
            if let Some(d) = key_hex_digit(key) {
                if self.edit_mode {
                    self.edit_instrument_digit(self.cursor_pos, d);
                }
            }
            return;
        }

        // Volume column positions 3 (command/first char) and 4 (second char).
        if self.cursor_pos == 3 || self.cursor_pos == 4 {
            if self.edit_mode {
                if self.cursor_pos == 3 {
                    if let Some(d) = key_hex_digit(key) {
                        if d <= 4 {
                            self.edit_volume_digit(3, d);
                            self.cursor_pos = 4;
                            return;
                        }
                    }
                    if let Some(letter) = key_letter(key) {
                        self.edit_volume_command(letter);
                    }
                    return;
                } else if let Some(d) = key_hex_digit(key) {
                    self.edit_volume_digit(4, d);
                }
            }
            return;
        }

        // Effect command position 5.
        if self.cursor_pos == 5 {
            if let Some(ch) =
                key_letter(key).or_else(|| key_hex_digit(key).map(|d| (b'0' + d) as char))
            {
                if let Some(effect) = effect_from_char(ch) {
                    if self.edit_mode {
                        self.edit_effect_command(effect);
                    }
                }
            }
            return;
        }

        // Effect parameter positions 6..=7.
        if self.cursor_pos == 6 || self.cursor_pos == 7 {
            if let Some(d) = key_hex_digit(key) {
                if self.edit_mode {
                    self.edit_effect_param_digit(self.cursor_pos, d);
                }
            }
        }
    }

    fn clear_current_cell(&mut self) {
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(pat) = eng.module.patterns.get(pat_idx).cloned() {
            let cur = pat.get(self.cursor_row, self.cursor_channel, eng.module.channels);
            if cur.is_empty() && !cur.has_sid_automation() {
                return;
            }
            self.push_undo_labeled(pat_idx, &pat, "clear cell");
            let channels = eng.module.channels;
            if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
                if let Some(cell) = p.get_mut(self.cursor_row, self.cursor_channel, channels) {
                    cell.clear();
                }
            }
            eng.module.modified = true;
        }
    }

    fn write_note_at_cursor(&mut self, note: u8) {
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let notes: Vec<u8> = if self.chord_mode {
            self.chord_notes_for(note)
        } else {
            vec![note]
        };
        if notes.is_empty() {
            return;
        }
        let ins = self.selected_instrument;
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels.max(1);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        if self.cursor_row >= pat.rows {
            return;
        }
        let ch0 = self.cursor_channel.min(channels - 1);
        self.push_undo_labeled(pat_idx, &pat, "step entry");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            for (i, &n) in notes.iter().enumerate() {
                let ch = ch0 + i;
                if ch >= channels {
                    break;
                }
                if let Some(cell) = p.get_mut(self.cursor_row, ch, channels) {
                    cell.clear_sid_automation();
                    cell.note = n;
                    cell.instrument = ins;
                }
            }
        }
        eng.module.modified = true;
        let rows = eng
            .module
            .patterns
            .get(pat_idx)
            .map(|p| p.rows)
            .unwrap_or(64);
        drop(eng);
        self.advance_cursor_after_entry(rows);
    }

    fn write_note_off_at_cursor(&mut self) {
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let width = if self.chord_mode {
            self.chord_width()
        } else {
            1
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels.max(1);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        if self.cursor_row >= pat.rows {
            return;
        }
        let ch0 = self.cursor_channel.min(channels - 1);
        self.push_undo_labeled(pat_idx, &pat, "note off");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            for i in 0..width {
                let ch = ch0 + i;
                if ch >= channels {
                    break;
                }
                if let Some(cell) = p.get_mut(self.cursor_row, ch, channels) {
                    cell.clear_sid_automation();
                    cell.note = NOTE_OFF;
                    cell.instrument = 0;
                }
            }
        }
        eng.module.modified = true;
        let rows = eng
            .module
            .patterns
            .get(pat_idx)
            .map(|p| p.rows)
            .unwrap_or(64);
        drop(eng);
        self.advance_cursor_after_entry(rows);
    }

    fn edit_instrument_digit(&mut self, pos: usize, d: u8) {
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels;
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        self.push_undo_labeled(pat_idx, &pat, "edit instrument");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            if let Some(cell) = p.get_mut(self.cursor_row, self.cursor_channel, channels) {
                let old = cell.instrument;
                let mut new = if pos == 1 {
                    (d << 4) | (old & 0x0F)
                } else {
                    (old & 0xF0) | d
                };
                if new > MAX_INSTRUMENTS as u8 {
                    new = MAX_INSTRUMENTS as u8;
                }
                cell.clear_sid_automation();
                cell.instrument = new;
            }
        }
        eng.module.modified = true;
        drop(eng);
        if pos == 1 {
            self.cursor_pos = 2;
        }
    }

    fn edit_volume_command(&mut self, letter: char) {
        let base: Option<u8> = match letter {
            'V' => Some(0x10),
            'D' => Some(0x60),
            'U' => Some(0x70),
            'F' => Some(0x80),
            'G' => Some(0x90),
            'S' => Some(0xA0),
            'W' => Some(0xB0),
            'P' => Some(0xC0),
            'L' => Some(0xD0),
            'R' => Some(0xE0),
            'T' => Some(0xF0),
            _ => None,
        };
        let Some(base) = base else { return };
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels;
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        self.push_undo_labeled(pat_idx, &pat, "edit volume");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            if let Some(cell) = p.get_mut(self.cursor_row, self.cursor_channel, channels) {
                let low = cell.volume & 0x0F;
                cell.clear_sid_automation();
                cell.volume = base | low;
            }
        }
        eng.module.modified = true;
        drop(eng);
        self.cursor_pos = 4;
    }

    fn edit_volume_digit(&mut self, pos: usize, d: u8) {
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels;
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        self.push_undo_labeled(pat_idx, &pat, "edit volume");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            if let Some(cell) = p.get_mut(self.cursor_row, self.cursor_channel, channels) {
                cell.clear_sid_automation();
                let old = cell.volume;
                if old & 0xF0 == 0 {
                    // Empty volume column: hex input starts a set-volume command.
                    let vol = if pos == 3 {
                        (d << 4).min(0x40)
                    } else {
                        d.min(0x40)
                    };
                    cell.volume = 0x10 + vol;
                } else if (0x10..=0x50).contains(&old) {
                    let curv = old - 0x10;
                    let mut nv = if pos == 3 {
                        (d << 4) | (curv & 0x0F)
                    } else {
                        (curv & 0xF0) | d
                    };
                    if nv > 0x40 {
                        nv = 0x40;
                    }
                    cell.volume = 0x10 + nv;
                } else if pos == 4 {
                    cell.volume = (old & 0xF0) | (d & 0x0F);
                }
            }
        }
        eng.module.modified = true;
        drop(eng);
        if pos == 3 {
            self.cursor_pos = 4;
        }
    }

    fn edit_effect_command(&mut self, effect: u8) {
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels;
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        self.push_undo_labeled(pat_idx, &pat, "edit effect");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            if let Some(cell) = p.get_mut(self.cursor_row, self.cursor_channel, channels) {
                cell.clear_sid_automation();
                cell.effect = effect;
                if effect == 0 && cell.param == 0 {
                    // still empty; fine
                }
            }
        }
        eng.module.modified = true;
        drop(eng);
        self.cursor_pos = 6;
    }

    fn edit_effect_param_digit(&mut self, pos: usize, d: u8) {
        let pat_idx = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            self.current_pattern_index(&eng.module)
        };
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let channels = eng.module.channels;
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return;
        };
        self.push_undo_labeled(pat_idx, &pat, "edit effect");
        if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
            if let Some(cell) = p.get_mut(self.cursor_row, self.cursor_channel, channels) {
                cell.clear_sid_automation();
                let old = cell.param;
                cell.param = if pos == 6 {
                    (d << 4) | (old & 0x0F)
                } else {
                    (old & 0xF0) | (d & 0x0F)
                };
            }
        }
        eng.module.modified = true;
        drop(eng);
        if pos == 6 {
            self.cursor_pos = 7;
        }
    }

    // ---- Instrument editor keys --------------------------------------------

    fn handle_instrument_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        if ctrl {
            return;
        }
        // Sidebar group-header shortcuts are scoped to the Instrument screen so
        // selecting a group header cannot hijack Pattern/Sample/GRID keys.
        if let Some(_gi) = self.selected_instrument_group {
            match key {
                Key::Enter | Key::Space => {
                    self.execute_action(Action::InstrumentGroupToggleSelected);
                    return;
                }
                Key::Delete | Key::Backspace => {
                    self.execute_action(Action::InstrumentGroupRemoveSelected);
                    return;
                }
                Key::R if !shift => {
                    self.execute_action(Action::InstrumentGroupRenameSelected);
                    return;
                }
                Key::Up
                | Key::Down
                | Key::Left
                | Key::Right
                | Key::PageUp
                | Key::PageDown
                | Key::Home
                | Key::End
                | Key::Tab => {
                    self.selected_instrument_group = None;
                }
                _ => {}
            }
        }
        if self.selected_field.is_some() {
            match key {
                Key::Enter | Key::Escape => {
                    self.num_edit = None;
                    self.selected_field = None;
                }
                Key::Backspace => self.num_field_backspace(),
                Key::Tab => {
                    self.num_edit = None;
                    self.selected_field = None;
                    self.env_edit = match self.env_edit {
                        EnvKind::Vol => EnvKind::Pan,
                        EnvKind::Pan => EnvKind::Vol,
                    };
                    self.env_point_sel = None;
                }
                Key::Delete => {
                    self.delete_selected_env_point();
                }
                _ => {
                    if let Some(c) = key_to_char(key, false) {
                        if c.is_ascii_hexdigit() || c == '-' {
                            self.num_field_input(c.to_ascii_uppercase());
                        }
                    }
                }
            }
            return;
        }
        if key == Key::Space {
            self.toggle_sample_preview();
            return;
        }
        // Piano keys preview the selected instrument; envelope shortcuts use Shift
        // because plain S/V/E (and others) are musical keys.
        if shift {
            if let Some(c) = key_letter(key) {
                let handled = match c {
                    'V' => {
                        self.env_edit = EnvKind::Vol;
                        self.env_point_sel = None;
                        true
                    }
                    'P' => {
                        self.env_edit = EnvKind::Pan;
                        self.env_point_sel = None;
                        true
                    }
                    'E' => {
                        self.env_toggle_flag(self.env_edit, EnvelopeFlag::On as u8);
                        true
                    }
                    'S' => {
                        self.env_toggle_flag(self.env_edit, EnvelopeFlag::Sustain as u8);
                        true
                    }
                    'L' => {
                        self.env_toggle_flag(self.env_edit, EnvelopeFlag::Loop as u8);
                        true
                    }
                    _ => false,
                };
                if handled {
                    return;
                }
            }
        }
        if self.preview_piano_key(key) {
            return;
        }
        match key {
            Key::Tab => {
                self.env_edit = match self.env_edit {
                    EnvKind::Vol => EnvKind::Pan,
                    EnvKind::Pan => EnvKind::Vol,
                };
                self.env_point_sel = None;
            }
            Key::Delete => {
                if self.env_point_sel.is_some() {
                    self.delete_selected_env_point();
                } else {
                    self.request_remove_instrument();
                }
            }
            Key::Backspace => self.delete_selected_env_point(),
            _ => {}
        }
    }

    pub fn delete_selected_env_point(&mut self) {
        let Some(idx) = self.env_point_sel else {
            return;
        };
        let ins_idx = (self.selected_instrument - 1) as usize;
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let can_remove = eng
            .module
            .instruments
            .get(ins_idx)
            .map(|ins| {
                let env = match self.env_edit {
                    EnvKind::Vol => &ins.vol_env,
                    EnvKind::Pan => &ins.pan_env,
                };
                env.points.len() > 2 && idx < env.points.len()
            })
            .unwrap_or(false);
        let before = if can_remove {
            Some(eng.module.clone())
        } else {
            None
        };
        if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
            let env = match self.env_edit {
                EnvKind::Vol => &mut ins.vol_env,
                EnvKind::Pan => &mut ins.pan_env,
            };
            if can_remove {
                env.points.remove(idx);
                let last = env.points.len().saturating_sub(1) as u8;
                env.sustain = env.sustain.min(last);
                env.loop_start = env.loop_start.min(last);
                env.loop_end = env.loop_end.clamp(env.loop_start, last);
                eng.module.modified = true;
            }
        }
        drop(eng);
        if let Some(before) = before {
            self.record_module_undo_labeled(before, "delete envelope point");
        }
        self.env_point_sel = None;
    }

    // ---- Sample editor keys -------------------------------------------------

    fn handle_sample_key(&mut self, key: Key, _shift: bool, ctrl: bool) {
        if ctrl {
            return;
        }
        if self.selected_field.is_some() {
            match key {
                Key::Enter | Key::Escape => {
                    self.num_edit = None;
                    self.selected_field = None;
                }
                Key::Backspace => self.num_field_backspace(),
                Key::Tab => {
                    self.num_edit = None;
                    self.selected_field = None;
                    self.execute_action(Action::SampleNext);
                }
                _ => {
                    if let Some(c) = key_to_char(key, false) {
                        if c.is_ascii_hexdigit() || c == '-' {
                            self.num_field_input(c.to_ascii_uppercase());
                        }
                    }
                }
            }
            return;
        }
        if key == Key::Space {
            self.toggle_sample_preview();
            return;
        }
        if self.preview_sample_piano_key(key) {
            return;
        }
        match key {
            Key::Left => self.execute_action(Action::SamplePrev),
            Key::Right => self.execute_action(Action::SampleNext),
            Key::Tab => self.execute_action(Action::SampleNext),
            Key::Delete | Key::Backspace => self.wave_sel = None,
            _ => {}
        }
    }

    // ---- Orders screen keys -------------------------------------------------

    fn handle_orders_key(&mut self, key: Key, _shift: bool, ctrl: bool) {
        let order_len = self.lock().module.orders.len().max(1);
        match key {
            Key::Up => {
                if ctrl {
                    self.move_order(-1);
                } else if self.selected_order > 0 {
                    self.select_order(self.selected_order - 1);
                } else {
                    self.select_order(order_len - 1);
                }
            }
            Key::Down => {
                if ctrl {
                    self.move_order(1);
                } else {
                    self.select_order((self.selected_order + 1) % order_len);
                }
            }
            Key::PageUp => {
                self.select_order(self.selected_order.saturating_sub(ORDERS_VISIBLE));
            }
            Key::PageDown => {
                self.select_order((self.selected_order + ORDERS_VISIBLE).min(order_len - 1));
            }
            Key::Home => self.select_order(0),
            Key::End => self.select_order(order_len - 1),
            Key::Left => self.change_order_pattern(-1),
            Key::Right => self.change_order_pattern(1),
            Key::Insert => self.add_order(),
            Key::Delete => self.remove_order(),
            Key::Space => {
                if self.lock().playing {
                    self.execute_action(Action::Stop);
                } else {
                    self.execute_action(Action::PlaySong);
                }
            }
            _ => {}
        }
    }

    // ---- Live Jam keys ------------------------------------------------------

    fn handle_jam_key(&mut self, key: Key, _shift: bool, ctrl: bool) {
        if ctrl {
            return;
        }
        let order_len = self.lock().module.orders.len().max(1);
        match key {
            Key::Space => {
                let playing_jam = {
                    let a = Arc::clone(&self.engine);
                    let eng = a.lock().unwrap_or_else(|p| p.into_inner());
                    eng.playing && eng.mode == PlayMode::Jam
                };
                if playing_jam {
                    self.execute_action(Action::Stop);
                } else {
                    self.execute_action(Action::JamPlaySelected);
                }
                return;
            }
            Key::Enter => {
                let o = self.selected_order;
                self.execute_action(Action::JamLaunch(o));
                return;
            }
            Key::Up | Key::Down => {
                if self.lock().playing && self.follow_playback {
                    self.follow_playback = false;
                    self.set_status(FOLLOW_PAUSED_HINT);
                }
                let next = if key == Key::Up {
                    if self.selected_order > 0 {
                        self.selected_order - 1
                    } else {
                        order_len - 1
                    }
                } else {
                    (self.selected_order + 1) % order_len
                };
                self.select_order(next);
                let pages = self.jam_page_count(order_len);
                self.jam_page = (self.selected_order / JAM_PER_PAGE).min(pages - 1);
                return;
            }
            Key::Left => {
                self.execute_action(Action::JamPagePrev);
                return;
            }
            Key::Right => {
                self.execute_action(Action::JamPageNext);
                return;
            }
            _ => {}
        }
        if let Some(semi) = piano_key_semitone(key) {
            let raw = 1 + self.octave as i32 * 12 + semi;
            if raw <= 96 {
                self.jam_preview_note(raw as u8);
            }
        }
    }

    // ---- Dialog keys --------------------------------------------------------

    fn handle_context_help_key(&mut self, key: Key) {
        let in_detail = self
            .context_help
            .as_ref()
            .is_some_and(|s| s.detail_item.is_some());
        match key {
            Key::F1 => self.close_context_help(),
            Key::Backspace if in_detail => self.context_help_back(),
            Key::Escape => {
                if in_detail {
                    self.context_help_back();
                } else {
                    self.close_context_help();
                }
            }
            Key::Left | Key::Up | Key::PageUp => {
                if in_detail {
                    self.context_help_step_item(-1);
                } else {
                    self.cycle_context_help(-1);
                }
            }
            Key::Right | Key::Down | Key::PageDown => {
                if in_detail {
                    self.context_help_step_item(1);
                } else {
                    self.cycle_context_help(1);
                }
            }
            _ => {
                if let Some(n) = number_key_value(key) {
                    if (1..=9).contains(&n) {
                        self.open_context_help_item(n - 1);
                    }
                }
            }
        }
    }

    fn handle_dialog_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        let Some(dialog) = self.dialog.as_ref() else {
            return;
        };
        if key == Key::F1 {
            self.open_context_help();
            return;
        }
        match dialog {
            Dialog::Message { .. } => {
                if matches!(key, Key::Enter | Key::Escape | Key::Space) {
                    self.dialog = None;
                }
            }
            Dialog::Confirm { .. } => match key {
                Key::Enter | Key::Y => self.confirm_yes(),
                Key::Escape | Key::N | Key::Backspace => {
                    self.dialog = None;
                    self.set_status("Cancelled");
                }
                _ => {}
            },
            Dialog::DropImport { .. } => match key {
                Key::G => self.execute_action(Action::DropImportGrouped),
                Key::S | Key::Enter => self.execute_action(Action::DropImportSeparate),
                Key::Escape | Key::Backspace => self.execute_action(Action::DropImportCancel),
                _ => {}
            },
            Dialog::Prompt { .. } => match key {
                Key::Enter => self.commit_prompt(),
                Key::Escape => {
                    self.dialog = None;
                }
                Key::Backspace => {
                    if let Some(Dialog::Prompt { value, .. }) = self.dialog.as_mut() {
                        value.pop();
                    }
                }
                Key::Space => {
                    if let Some(Dialog::Prompt { value, max_len, .. }) = self.dialog.as_mut() {
                        if value.chars().count() < *max_len {
                            value.push(' ');
                        }
                    }
                }
                _ => {
                    if let Some(c) = key_to_char(key, shift) {
                        if let Some(Dialog::Prompt { value, max_len, .. }) = self.dialog.as_mut() {
                            if value.chars().count() < *max_len && !c.is_control() {
                                value.push(c);
                            }
                        }
                    }
                }
            },
            Dialog::File(_) => self.handle_file_dialog_key(key, shift, ctrl),
            Dialog::FxAssist(_) => self.handle_fx_assist_key(key, shift, ctrl),
            Dialog::PatternTools(_) => self.handle_pattern_tools_key(key, shift, ctrl),
            Dialog::SoundLab(_) => self.handle_sound_lab_key(key, shift, ctrl),
            Dialog::WavExport => {
                if matches!(key, Key::Escape) {
                    self.cancel_wav_export();
                }
            }
            Dialog::LanePicker(_) => self.handle_lane_picker_key(key),
            Dialog::SongList(_) => self.handle_song_list_key(key),
            Dialog::GridInstrument(_) => self.handle_grid_picker_key(key),
            Dialog::GridGen(_) => self.handle_grid_gen_key(key, shift),
            Dialog::StarterLayerPicker(st) => match key {
                Key::Escape => self.execute_action(Action::StarterLayerCancel),
                Key::Enter => self.execute_action(Action::StarterLayerAdd(st.selected)),
                Key::Up => {
                    let n = crate::starter::STARTER_KIT_COUNT.max(1);
                    if let Some(Dialog::StarterLayerPicker(st)) = self.dialog.as_mut() {
                        st.selected = (st.selected + n - 1) % n;
                    }
                }
                Key::Down => {
                    let n = crate::starter::STARTER_KIT_COUNT.max(1);
                    if let Some(Dialog::StarterLayerPicker(st)) = self.dialog.as_mut() {
                        st.selected = (st.selected + 1) % n;
                    }
                }
                Key::Home => {
                    if let Some(Dialog::StarterLayerPicker(st)) = self.dialog.as_mut() {
                        st.selected = 0;
                    }
                }
                Key::End => {
                    let n = crate::starter::STARTER_KIT_COUNT.max(1);
                    if let Some(Dialog::StarterLayerPicker(st)) = self.dialog.as_mut() {
                        st.selected = n - 1;
                    }
                }
                _ => {}
            },
            Dialog::NewLayerType => match key {
                Key::Escape => {
                    self.dialog = None;
                    self.set_status("New layer cancelled");
                }
                Key::Key1 | Key::S => self.execute_action(Action::NewLayerTypeChoose(0)),
                Key::Key2 | Key::D => self.execute_action(Action::NewLayerTypeChoose(1)),
                Key::Key3 | Key::F => self.execute_action(Action::NewLayerTypeChoose(2)),
                Key::Key4 | Key::I => self.execute_action(Action::NewLayerTypeChoose(3)),
                _ => {}
            },
            Dialog::AddInstrument => match key {
                Key::Escape => self.execute_action(Action::InstrumentAddCancel),
                Key::Enter | Key::L => self.execute_action(Action::InstrumentAddSoundLab),
                Key::N => self.execute_action(Action::InstrumentAddNew),
                Key::W => self.execute_action(Action::InstrumentAddWav),
                Key::S => self.execute_action(Action::InstrumentAddStarter),
                Key::Key1 => self.execute_action(Action::InstrumentAddKit(0)),
                Key::Key2 => self.execute_action(Action::InstrumentAddKit(1)),
                Key::Key3 => self.execute_action(Action::InstrumentAddKit(2)),
                Key::Key4 => self.execute_action(Action::InstrumentAddKit(3)),
                Key::Key5 => self.execute_action(Action::InstrumentAddKit(4)),
                _ => {}
            },
            Dialog::ImportNotes(_) => self.handle_import_notes_key(key),
            Dialog::SongInfo => {
                if ctrl && key == Key::PageUp {
                    self.song_step(-1);
                } else if ctrl && key == Key::PageDown {
                    self.song_step(1);
                } else if matches!(key, Key::Escape | Key::Enter | Key::Space) {
                    self.dialog = None;
                } else if key == Key::N {
                    self.open_rename_module();
                } else if key == Key::T {
                    self.open_rename_tracker();
                }
            }
            Dialog::AudioMonitor => match key {
                Key::Escape | Key::Enter => {
                    self.dialog = None;
                    self.set_status("Audio monitor closed");
                }
                Key::L => self.toggle_audio_limiter(),
                Key::Left => {
                    let idx = self.lock().limiter_ceiling_preset();
                    self.set_audio_limiter_ceiling(idx.saturating_sub(1));
                }
                Key::Right => {
                    let idx = self.lock().limiter_ceiling_preset();
                    let max = crate::engine::LIMITER_CEILING_PRESETS.len() - 1;
                    self.set_audio_limiter_ceiling((idx + 1).min(max));
                }
                Key::R => self.reset_audio_counters(),
                Key::M => self.lower_master_five(),
                _ => {}
            },
        }
    }

    fn handle_import_notes_key(&mut self, key: Key) {
        match key {
            Key::Escape | Key::Enter | Key::Space => {
                self.execute_action(Action::ImportNotesClose);
            }
            _ => {
                if let Some(Dialog::ImportNotes(st)) = self.dialog.as_mut() {
                    let total = import_notes_lines(&st.notes, IMPORT_NOTES_WRAP).len();
                    let max_scroll = total.saturating_sub(IMPORT_NOTES_VISIBLE);
                    match key {
                        Key::Up => st.scroll = st.scroll.saturating_sub(1),
                        Key::Down => st.scroll = (st.scroll + 1).min(max_scroll),
                        Key::PageUp => {
                            st.scroll = st.scroll.saturating_sub(IMPORT_NOTES_VISIBLE);
                        }
                        Key::PageDown => {
                            st.scroll = (st.scroll + IMPORT_NOTES_VISIBLE).min(max_scroll);
                        }
                        Key::Home => st.scroll = 0,
                        Key::End => st.scroll = max_scroll,
                        _ => {}
                    }
                }
            }
        }
    }

    fn handle_grid_picker_key(&mut self, key: Key) {
        match key {
            Key::Escape => self.execute_action(Action::GridPickCancel),
            Key::Enter | Key::Space => {
                let idx = match self.dialog.as_ref() {
                    Some(Dialog::GridInstrument(st)) => st.selected,
                    _ => return,
                };
                self.grid_apply_picker(idx);
            }
            Key::Up => self.grid_picker_move(-1),
            Key::Down => self.grid_picker_move(1),
            Key::PageUp => self.grid_picker_move(-(crate::grid::GRID_PICKER_VISIBLE as isize)),
            Key::PageDown => self.grid_picker_move(crate::grid::GRID_PICKER_VISIBLE as isize),
            Key::Home => {
                if let Some(Dialog::GridInstrument(st)) = self.dialog.as_mut() {
                    st.selected = 0;
                    st.scroll = 0;
                }
            }
            Key::End => {
                if let Some(Dialog::GridInstrument(st)) = self.dialog.as_mut() {
                    st.selected = MAX_INSTRUMENTS - 1;
                    st.scroll = st
                        .selected
                        .saturating_sub(crate::grid::GRID_PICKER_VISIBLE - 1);
                }
            }
            _ => {}
        }
    }

    fn handle_grid_gen_key(&mut self, key: Key, shift: bool) {
        if !matches!(self.dialog, Some(Dialog::GridGen(_))) {
            return;
        }
        match key {
            Key::Escape => {
                self.dialog = None;
                self.set_status("GRID generator closed");
            }
            Key::Enter => self.grid_generate_apply(),
            Key::Space => {
                if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
                    let f = st.active_field();
                    st.adjust_field(f, if shift { -1 } else { 1 });
                }
            }
            Key::Up | Key::PageUp => {
                if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
                    st.cycle_active_field(-1);
                }
            }
            Key::Down | Key::PageDown => {
                if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
                    st.cycle_active_field(1);
                }
            }
            Key::Tab => {
                if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
                    st.cycle_active_field(if shift { -1 } else { 1 });
                }
            }
            Key::Left | Key::Minus | Key::LeftBracket => {
                if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
                    let f = st.active_field();
                    st.adjust_field(f, -1);
                }
            }
            Key::Right | Key::Equal | Key::RightBracket => {
                if let Some(Dialog::GridGen(st)) = self.dialog.as_mut() {
                    let f = st.active_field();
                    st.adjust_field(f, 1);
                }
            }
            _ => {}
        }
    }

    fn handle_song_list_key(&mut self, key: Key) {
        match key {
            Key::Escape => self.execute_action(Action::SongListClose),
            Key::Enter | Key::Space => {
                let idx = match self.dialog.as_ref() {
                    Some(Dialog::SongList(st)) => st.selected,
                    _ => return,
                };
                self.open_song_list_entry(idx);
            }
            Key::I => self.open_song_info(),
            Key::O => self.execute_action(Action::SongListOpenFile),
            Key::D => self.execute_action(Action::SongListImportSid),
            Key::N => self.execute_action(Action::SongListNew),
            Key::S => self.execute_action(Action::SongListSave),
            Key::A => self.execute_action(Action::SongListSaveAs),
            Key::P => self.execute_action(Action::SongListSaveProject),
            Key::W => self.execute_action(Action::SongListExportWav),
            Key::M => self.execute_action(Action::SongListExportMod),
            Key::T => self.execute_action(Action::SongListExportPatternWav),
            Key::Up => self.song_list_move(-1),
            Key::Down => self.song_list_move(1),
            Key::PageUp => self.song_list_move(-(SONG_LIST_VISIBLE as i32)),
            Key::PageDown => self.song_list_move(SONG_LIST_VISIBLE as i32),
            Key::Home => {
                if let Some(Dialog::SongList(st)) = self.dialog.as_mut() {
                    st.selected = 0;
                    st.scroll = 0;
                }
            }
            Key::End => {
                if let Some(Dialog::SongList(st)) = self.dialog.as_mut() {
                    st.selected = st.entries.len().saturating_sub(1);
                    st.scroll = visible_scroll_offset(
                        st.scroll,
                        st.selected,
                        st.entries.len(),
                        SONG_LIST_VISIBLE,
                    );
                }
            }
            _ => {}
        }
    }

    fn handle_lane_picker_key(&mut self, key: Key) {
        match key {
            Key::Escape => {
                self.dialog = None;
                self.set_status("Lane picker closed");
            }
            Key::Enter => {
                if let Some(Dialog::LanePicker(st)) = self.dialog.as_ref() {
                    let choice = st.selected;
                    self.lane_picker_apply(choice);
                }
            }
            Key::Up => self.lane_picker_move(-1),
            Key::Down => self.lane_picker_move(1),
            Key::PageUp => self.lane_picker_move(-6),
            Key::PageDown => self.lane_picker_move(6),
            Key::Home => {
                if let Some(Dialog::LanePicker(st)) = self.dialog.as_mut() {
                    st.selected = 0;
                    st.scroll = 0;
                }
            }
            Key::End => {
                let total = 2 + self.lock().module.patterns.len();
                if let Some(Dialog::LanePicker(st)) = self.dialog.as_mut() {
                    st.selected = total.saturating_sub(1);
                    let visible = LANE_PICKER_VISIBLE;
                    st.scroll = st.selected.saturating_sub(visible - 1);
                }
            }
            _ => {}
        }
    }

    fn handle_sound_lab_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        if self.dialog.is_none() {
            return;
        }
        let audio = matches!(
            self.dialog.as_ref(),
            Some(Dialog::SoundLab(st)) if st.target.is_audio()
        );
        if audio {
            match key {
                Key::Escape => {
                    self.sound_lab_stop_preview();
                    self.dialog = None;
                    self.set_status("Sound Lab closed");
                }
                Key::Enter => self.sound_lab_open_sample_editor(),
                Key::N => self.sound_lab_reset_to_new(),
                Key::A => self.sound_lab_start_add_sample(),
                Key::Space => self.sound_lab_preview(),
                _ => {}
            }
            return;
        }
        match key {
            Key::Escape => {
                self.sound_lab_stop_preview();
                self.dialog = None;
                self.set_status("Sound Lab closed");
            }
            Key::Up | Key::PageUp => {
                self.sound_lab_select_relative_preset(-1);
            }
            Key::Down | Key::PageDown => {
                self.sound_lab_select_relative_preset(1);
            }
            Key::Home => {
                let list = match self.dialog.as_ref() {
                    Some(Dialog::SoundLab(st)) => crate::synth::presets_for_model(st.model_tab),
                    _ => return,
                };
                if let Some(&idx) = list.first() {
                    self.sound_lab_select_preset(idx);
                }
            }
            Key::End => {
                let list = match self.dialog.as_ref() {
                    Some(Dialog::SoundLab(st)) => crate::synth::presets_for_model(st.model_tab),
                    _ => return,
                };
                if let Some(&idx) = list.last() {
                    self.sound_lab_select_preset(idx);
                }
            }
            Key::Tab => self.sound_lab_cycle_control(if shift { -1 } else { 1 }),
            Key::Left | Key::Minus | Key::LeftBracket => {
                self.sound_lab_step_active(if shift { -5 } else { -1 });
            }
            Key::Right | Key::Equal | Key::RightBracket => {
                self.sound_lab_step_active(if shift { 5 } else { 1 });
            }
            Key::Enter => {
                if shift {
                    self.sound_lab_save_as_new();
                } else if ctrl {
                    self.sound_lab_add_layer();
                } else {
                    self.sound_lab_apply_primary();
                }
            }
            Key::Space => self.sound_lab_preview(),
            Key::R => self.sound_lab_reseed(),
            Key::I => self.sound_lab_init(),
            _ => {}
        }
    }

    fn handle_pattern_tools_key(&mut self, key: Key, shift: bool, _ctrl: bool) {
        if self.dialog.is_none() {
            return;
        }
        match key {
            Key::Escape => {
                self.dialog = None;
                self.set_status("Pattern Tools closed");
            }
            Key::Enter => self.pattern_tools_apply(),
            Key::Up => {
                let cur = match self.dialog.as_ref() {
                    Some(Dialog::PatternTools(st)) => st.tool_index,
                    _ => return,
                };
                let n = pattern_tools::tool_count().max(1);
                self.pattern_tools_select((cur + n - 1) % n);
            }
            Key::Down => {
                let cur = match self.dialog.as_ref() {
                    Some(Dialog::PatternTools(st)) => st.tool_index,
                    _ => return,
                };
                let n = pattern_tools::tool_count().max(1);
                self.pattern_tools_select((cur + 1) % n);
            }
            Key::PageUp => {
                let cur = match self.dialog.as_ref() {
                    Some(Dialog::PatternTools(st)) => st.tool_index,
                    _ => return,
                };
                let n = pattern_tools::tool_count().max(1);
                self.pattern_tools_select((cur + n - 1) % n);
            }
            Key::PageDown => {
                let cur = match self.dialog.as_ref() {
                    Some(Dialog::PatternTools(st)) => st.tool_index,
                    _ => return,
                };
                let n = pattern_tools::tool_count().max(1);
                self.pattern_tools_select((cur + 1) % n);
            }
            Key::Home => self.pattern_tools_select(0),
            Key::End => self.pattern_tools_select(pattern_tools::tool_count().saturating_sub(1)),
            Key::Tab => self.pattern_tools_cycle_control(if shift { -1 } else { 1 }),
            Key::Left | Key::Minus | Key::LeftBracket => self.pattern_tools_step_active(-1),
            Key::Right | Key::Equal | Key::RightBracket => self.pattern_tools_step_active(1),
            _ => {}
        }
    }

    fn handle_fx_assist_key(&mut self, key: Key, shift: bool, _ctrl: bool) {
        if self.dialog.is_none() {
            return;
        }
        match key {
            Key::Escape => {
                self.fx_assist_stop_preview();
                self.dialog = None;
                self.fx_drag = None;
                self.set_status("FX Assist closed");
            }
            Key::Enter => {
                if shift {
                    self.fx_assist_apply_next();
                } else {
                    self.fx_assist_apply();
                }
            }
            Key::Up => self.fx_assist_move_selection(-1),
            Key::Down => self.fx_assist_move_selection(1),
            Key::PageUp => self.fx_assist_move_selection(-6),
            Key::PageDown => self.fx_assist_move_selection(6),
            Key::Home => {
                self.execute_action(Action::FxAssistSelect(0));
            }
            Key::End => {
                let last = fx_assist::defs().len().saturating_sub(1);
                self.execute_action(Action::FxAssistSelect(last));
            }
            Key::Tab => self.fx_assist_cycle_control(if shift { -1 } else { 1 }),
            Key::Left | Key::Minus | Key::LeftBracket => self.fx_assist_adjust_active(-1),
            Key::Right | Key::Equal | Key::RightBracket => self.fx_assist_adjust_active(1),
            Key::Key1 => self.fx_assist_set_active_fraction(0),
            Key::Key2 => self.fx_assist_set_active_fraction(1),
            Key::Key3 => self.fx_assist_set_active_fraction(2),
            Key::Key4 => self.fx_assist_set_active_fraction(3),
            Key::Key5 => self.fx_assist_set_active_fraction(4),
            Key::Space => self.fx_assist_toggle_preview(),
            Key::A => self.fx_assist_toggle_auto_preview(),
            _ => {}
        }
    }

    fn handle_file_dialog_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        let Some(Dialog::File(state)) = self.dialog.as_ref() else {
            return;
        };
        let mode = state.mode;
        let filename_mode = matches!(
            mode,
            FileMode::SaveModule
                | FileMode::SaveProject
                | FileMode::ExportWav
                | FileMode::ExportPatternWav
                | FileMode::ExportMod
        );
        let focus_name = filename_mode && state.filename_focus;
        let import_mode = mode == FileMode::ImportSample;
        let import_as_new = state.import_as_new;
        let selected = state.selected;
        let total = state.entries.len();
        let last = total.saturating_sub(1);

        if key == Key::F9 && filename_mode {
            self.execute_action(Action::FileSwitchLoad);
            return;
        }
        if import_mode {
            if key == Key::Space {
                self.file_toggle_mark_current();
                return;
            }
            if key == Key::G && import_as_new && !ctrl && !shift {
                self.file_toggle_group_import();
                return;
            }
            if key == Key::A && ctrl {
                self.file_select_all_audio();
                return;
            }
        }
        match key {
            Key::Escape => {
                self.file_cancel();
                return;
            }
            Key::Tab => {
                if filename_mode {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.filename_focus = !state.filename_focus;
                        state.error = None;
                    }
                }
                return;
            }
            Key::Left if focus_name => {
                if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                    state.filename_move_cursor(-1);
                }
                return;
            }
            Key::Right if focus_name => {
                if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                    state.filename_move_cursor(1);
                }
                return;
            }
            Key::Delete if focus_name => {
                if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                    state.filename_delete();
                    state.error = None;
                }
                return;
            }
            Key::Up => {
                if focus_name {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.filename_focus = false;
                    }
                } else {
                    self.file_select_move(selected.saturating_sub(1), shift);
                }
                return;
            }
            Key::Down => {
                if focus_name {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.filename_focus = false;
                    }
                } else {
                    self.file_select_move((selected + 1).min(last), shift);
                }
                return;
            }
            Key::PageUp => {
                self.file_select_move(selected.saturating_sub(FILE_VISIBLE_ROWS), shift);
                return;
            }
            Key::PageDown => {
                self.file_select_move((selected + FILE_VISIBLE_ROWS).min(last), shift);
                return;
            }
            Key::Home => {
                if focus_name {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.filename_cursor_home();
                    }
                } else {
                    self.file_select_move(0, shift);
                }
                return;
            }
            Key::End => {
                if focus_name {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.filename_cursor_end();
                    }
                } else {
                    self.file_select_move(last, shift);
                }
                return;
            }
            Key::Enter => {
                self.file_confirm();
                return;
            }
            Key::Backspace => {
                if focus_name {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        state.filename_backspace();
                        state.error = None;
                    }
                } else {
                    self.file_go_parent();
                }
                return;
            }
            _ => {}
        }
        if focus_name {
            if ctrl {
                return;
            }
            if let Some(c) = key_to_char(key, shift) {
                if !c.is_control() {
                    if let Some(Dialog::File(state)) = self.dialog.as_mut() {
                        if state.filename.chars().count() < 64 {
                            state.filename_insert(c);
                            state.error = None;
                        }
                    }
                }
            }
        }
    }

    // ---- Mouse handling -----------------------------------------------------

    /// Handle the right mouse button. On the Instrument screen a right click
    /// on an envelope point deletes it (undoable), mirroring Delete without
    /// needing a prior selection. In the Pattern grid it plays the selected
    /// block (or hints how to select one).
    pub fn handle_mouse_right(&mut self, x: i32, y: i32, down: bool) {
        let clicked = down && !self.mouse_prev_right_down;
        self.mouse_prev_right_down = down;
        if !clicked || self.context_help.is_some() || self.dialog.is_some() {
            return;
        }
        if let Some((slot, ch)) = self.deck_order_cell_at(x, y) {
            self.step_deck_order_lane(slot, ch, -1);
            return;
        }
        match self.screen {
            Screen::Instrument => self.delete_env_point_at(x, y),
            Screen::Pattern => {
                if self.in_pattern_grid(x, y) {
                    if self.pattern_sel.is_some() {
                        self.play_selection_preview();
                    } else {
                        self.set_status(
                            "Drag-select a pattern block, then right-click to play selection",
                        );
                    }
                }
            }
            Screen::Grid => {
                if self.grid_note_picker.is_some() {
                    self.grid_close_note_picker();
                } else if self.grid_palette_popup.is_some() {
                    self.grid_close_palette_popup();
                } else {
                    self.grid_open_palette_popup(x, y);
                }
            }
            _ => {}
        }
    }

    fn delete_env_point_at(&mut self, x: i32, y: i32) {
        if !click_in(x, y, INS_GRAPH_X, INS_GRAPH_Y, INS_GRAPH_W, INS_GRAPH_H) {
            return;
        }
        let ins_idx = (self.selected_instrument - 1) as usize;
        let active = self.env_edit;
        let found = {
            let eng = self.lock();
            eng.module.instruments.get(ins_idx).and_then(|ins| {
                let ticks = env_graph_ticks(ins);
                let hit = nearest_env_point(ins, ticks, x, y, active)?;
                let count = match hit.0 {
                    EnvKind::Vol => ins.vol_env.points.len(),
                    EnvKind::Pan => ins.pan_env.points.len(),
                };
                Some((hit, count))
            })
        };
        let Some(((kind, idx, _), count)) = found else {
            return;
        };
        if count <= 2 {
            self.set_status("Envelope needs at least 2 points");
            return;
        }
        self.env_edit = kind;
        self.env_point_sel = Some(idx);
        self.delete_selected_env_point();
        self.set_status("Deleted envelope point");
    }

    pub fn handle_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        shift: bool,
        scroll: Option<(f32, f32)>,
    ) {
        let clicked = down && !self.mouse_prev_down;
        let released = !down && self.mouse_prev_down;
        if self.pattern_sel.is_none() {
            self.pattern_sel_loop = false;
            self.pattern_row_drag = false;
        }
        if clicked && self.dialog.is_none() && self.context_help.is_none() {
            self.instrument_list_focus = x >= SIDEBAR_X
                && x < SIDEBAR_X + SIDEBAR_W
                && y >= SIDEBAR_INSTRUMENTS_Y
                && y < SIDEBAR_INSTRUMENTS_Y + SIDEBAR_INSTRUMENTS_H;
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.instrument_drag.is_some()
            && self.handle_instrument_drag_mouse(x, y, down, clicked, released)
        {
            self.mouse_prev_down = down;
            return;
        }

        if let Some((sx, sy)) = scroll {
            self.handle_scroll(x, y, sx, sy, shift);
        }

        if self.context_help.is_some() {
            if clicked {
                if let Some(action) = self.hotspot_at(x, y) {
                    self.execute_action(action);
                }
            }
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none() && self.theme_menu_open {
            let hit = theme_menu_hit(x, y);
            if self.theme_menu_hover != hit {
                self.theme_menu_hover = hit;
            }
            if clicked {
                match self.hotspot_at(x, y) {
                    Some(action @ Action::ThemeMenu) | Some(action @ Action::ThemeSelect(_)) => {
                        self.execute_action(action);
                    }
                    _ => {
                        self.theme_menu_open = false;
                        self.theme_menu_hover = None;
                    }
                }
            }
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.screen == Screen::Pattern
            && self.chord_type_menu_open
        {
            let hit = pat_chord_menu_hit(x, y);
            if self.chord_type_menu_hover != hit {
                self.chord_type_menu_hover = hit;
            }
            if clicked {
                match self.hotspot_at(x, y) {
                    Some(action @ Action::ChordTypeMenu)
                    | Some(action @ Action::ChordTypeSelect(_)) => {
                        self.execute_action(action);
                    }
                    _ => {
                        self.chord_type_menu_open = false;
                        self.chord_type_menu_hover = None;
                    }
                }
            }
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.screen == Screen::Jam
            && self.jam_scale_menu_open
        {
            let hit = jam_scale_menu_hit(x, y);
            if self.jam_scale_menu_hover != hit {
                self.jam_scale_menu_hover = hit;
            }
            if clicked {
                let action = self.hotspot_at(x, y);
                match action {
                    Some(Action::JamScaleMenu) | Some(Action::JamScaleSelect(_)) => {
                        self.execute_action(action.unwrap());
                    }
                    _ => {
                        self.jam_scale_menu_open = false;
                        self.jam_scale_menu_hover = None;
                    }
                }
            }
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.grid_note_picker.is_some()
            && self.handle_grid_note_picker_mouse(x, y, clicked)
        {
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.grid_palette_popup.is_some()
            && self.handle_grid_palette_popup_mouse(x, y, clicked)
        {
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none()
            && self.context_help.is_none()
            && self.handle_deck_order_mouse(x, y, down, clicked, released)
        {
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_none() && self.screen == Screen::Grid {
            if self.handle_grid_mouse(x, y, down, clicked, released, shift) {
                self.mouse_prev_down = down;
                return;
            }
        }

        if self.handle_scrollbar_mouse(x, y, down, clicked, released) {
            self.mouse_prev_down = down;
            return;
        }

        if self.dialog.is_some() {
            self.mixer_drag = None;
            if matches!(self.dialog, Some(Dialog::FxAssist(_))) {
                self.handle_fx_assist_mouse(x, y, down, clicked, released);
                self.mouse_prev_down = down;
                return;
            }
            if clicked {
                if let Some(action) = self.hotspot_at(x, y) {
                    match action {
                        Action::FileEntry(i) => {
                            self.file_click_entry_modified(i, shift, self.mouse_ctrl);
                        }
                        other => self.execute_action(other),
                    }
                }
            }
            self.mouse_prev_down = down;
            return;
        }

        if self.handle_mixer_mouse(x, y, down, clicked, released) {
            self.mouse_prev_down = down;
            return;
        }

        // The Loop? checkbox overlays the pattern selection inside the grid;
        // hit-test it from live geometry so a click never falls through to a
        // pattern cell (even before the frame's hotspot is refreshed).
        if clicked && self.screen == Screen::Pattern {
            let hit_loop_toggle = {
                let eng = self.lock();
                self.pattern_selection_frame(&eng.module)
                    .is_some_and(|frame| {
                        let (tx, ty, tw, th) = frame.toggle;
                        rect_contains(tx, ty, tw, th, x, y)
                    })
            };
            if hit_loop_toggle {
                self.execute_action(Action::ToggleSelectionLoop);
                self.mouse_prev_down = down;
                return;
            }
        }

        if clicked {
            // Hotspots: top bar, deck, tabs, editor buttons.
            if let Some(action) = self.hotspot_at(x, y) {
                let action = match action {
                    Action::ChannelMute(ch) if shift => Action::ChannelSolo(ch),
                    Action::JamClip(order) if shift => Action::JamLaunch(order),
                    Action::InstrumentSelect(idx) if shift => Action::InstrumentExtend(idx),
                    other => other,
                };
                let drag_from = match &action {
                    Action::InstrumentSelect(idx) => Some(*idx),
                    _ => None,
                };
                let consumes_grid_click = matches!(&action, Action::ToggleSelectionLoop);
                self.execute_action(action);
                if let Some(idx) = drag_from {
                    if self.dialog.is_none() && self.context_help.is_none() {
                        self.begin_instrument_drag(idx, x, y);
                    }
                }
                // After a hotspot click, don't fall through to raw pattern clicks unless
                // the pointer is inside the pattern grid (the Loop? checkbox overlays
                // the selection inside the grid, so swallow that click explicitly).
                if consumes_grid_click || !self.in_pattern_grid(x, y) {
                    self.mouse_prev_down = down;
                    return;
                }
            } else {
                self.last_instrument_group_click = None;
                self.last_instrument_click = None;
            }
        }

        match self.screen {
            Screen::Pattern => self.handle_pattern_mouse(x, y, down, clicked, released, shift),
            Screen::Instrument => self.handle_instrument_mouse(x, y, down, clicked, released),
            Screen::Sample => self.handle_sample_mouse(x, y, down, clicked, released),
            Screen::Arranger => self.handle_arranger_mouse(x, y, down, clicked, released, shift),
            _ => {}
        }
        self.mouse_prev_down = down;
    }

    /// Resolve the deck ORDER lane-matrix cell `(order slot, channel)` under
    /// the pointer, if any.
    fn deck_order_cell_at(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        let visible = DECK_ORDER_VISIBLE;
        if y < DECK_ORDER_Y || y >= DECK_ORDER_Y + visible as i32 * DECK_ORDER_ROW_H {
            return None;
        }
        let row = ((y - DECK_ORDER_Y) / DECK_ORDER_ROW_H) as usize;
        if row >= visible {
            return None;
        }
        let visible_ch = DECK_ORDER_VISIBLE_CHANNELS;
        let pitch = DECK_ORDER_CELL_W + DECK_ORDER_CELL_GAP;
        let x_rel = x - DECK_ORDER_CELL_X;
        if x_rel < 0 || x_rel >= visible_ch as i32 * pitch - DECK_ORDER_CELL_GAP {
            return None;
        }
        let col = (x_rel / pitch) as usize;
        if col >= visible_ch || x_rel % pitch >= DECK_ORDER_CELL_W {
            return None;
        }
        let eng = self.lock();
        let module = &eng.module;
        let orders = module.orders.len();
        if orders == 0 {
            return None;
        }
        let playing_order = if eng.playing && matches!(eng.mode, PlayMode::Song | PlayMode::Jam) {
            Some(eng.song_pos)
        } else {
            None
        };
        let scroll = deck_order_scroll_offset(
            self.deck_order_scroll,
            self.selected_order,
            playing_order,
            self.follow_playback,
            orders,
        );
        let oi = scroll + row;
        if oi >= orders {
            return None;
        }
        let total_ch = module.channels.max(1);
        let ch_scroll = self.deck_ch_scroll.min(total_ch.saturating_sub(visible_ch));
        let ch = ch_scroll + col;
        (ch < total_ch).then_some((oi, ch))
    }

    /// Deck ORDER lane matrix interaction: horizontal scrollbar drag/click and
    /// left-click pattern-number increment on a channel cell.
    fn handle_deck_order_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) -> bool {
        let visible_ch = DECK_ORDER_VISIBLE_CHANNELS;
        let total_ch = self.lock().module.channels.max(1);
        let max_scroll = total_ch.saturating_sub(visible_ch);
        if down {
            if self.deck_ch_drag.is_none()
                && clicked
                && x >= DECK_ORDER_HSCROLL_X
                && x < DECK_ORDER_HSCROLL_X + DECK_ORDER_HSCROLL_W
                && y >= DECK_ORDER_HSCROLL_Y
                && y < DECK_ORDER_HSCROLL_Y + DECK_ORDER_HSCROLL_H
            {
                if max_scroll > 0 {
                    let offset = self.deck_ch_scroll.min(max_scroll);
                    let (tx, tw) = hscroll_thumb(
                        DECK_ORDER_HSCROLL_X,
                        DECK_ORDER_HSCROLL_W,
                        total_ch,
                        visible_ch,
                        offset,
                    );
                    if x >= tx && x < tx + tw {
                        self.deck_ch_drag = Some(x - tx);
                    } else {
                        let off = hscroll_offset_for_thumb(
                            DECK_ORDER_HSCROLL_X,
                            DECK_ORDER_HSCROLL_W,
                            total_ch,
                            visible_ch,
                            x - tw / 2,
                        )
                        .min(max_scroll);
                        self.deck_ch_scroll = off;
                        let (atx, _) = hscroll_thumb(
                            DECK_ORDER_HSCROLL_X,
                            DECK_ORDER_HSCROLL_W,
                            total_ch,
                            visible_ch,
                            off,
                        );
                        self.deck_ch_drag = Some((x - atx).clamp(0, (tw - 1).max(0)));
                    }
                }
                return true;
            }
            if let Some(grab) = self.deck_ch_drag {
                let off = hscroll_offset_for_thumb(
                    DECK_ORDER_HSCROLL_X,
                    DECK_ORDER_HSCROLL_W,
                    total_ch,
                    visible_ch,
                    x - grab,
                )
                .min(max_scroll);
                self.deck_ch_scroll = off;
                return true;
            }
            if clicked {
                if let Some((slot, ch)) = self.deck_order_cell_at(x, y) {
                    self.step_deck_order_lane(slot, ch, 1);
                    return true;
                }
            }
        } else if released && self.deck_ch_drag.take().is_some() {
            return true;
        }
        false
    }

    /// Sidebar mixer fader drag handling (master strip and channel bars).
    /// Returns true when the event was consumed by a fader drag or press.
    fn handle_mixer_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        _released: bool,
    ) -> bool {
        if let Some(target) = self.mixer_drag {
            if down {
                if clicked {
                    // Missed release edge: discard stale drag and start fresh below.
                    self.mixer_drag = None;
                } else {
                    self.apply_mixer_drag(target, x);
                    return true;
                }
            } else {
                self.mixer_drag = None;
                return true;
            }
        }
        if !clicked {
            return false;
        }
        if x < SIDEBAR_X || !(SIDEBAR_MIXER_Y..SIDEBAR_MIXER_Y + SIDEBAR_MIXER_H).contains(&y) {
            return false;
        }
        if (SIDEBAR_MASTER_Y..SIDEBAR_MASTER_Y + SIDEBAR_MASTER_H).contains(&y) {
            if (SIDEBAR_MASTER_BAR_X..SIDEBAR_MASTER_BAR_X + SIDEBAR_MASTER_BAR_W).contains(&x) {
                self.mixer_drag = Some(MixerTarget::Master);
                self.apply_mixer_drag(MixerTarget::Master, x);
                return true;
            }
            return false;
        }
        if (SIDEBAR_MIX_Y..SIDEBAR_MIX_Y + SIDEBAR_MIX_CHANNELS as i32 * SIDEBAR_MIX_ROW_H)
            .contains(&y)
            && (SIDEBAR_MIX_VOL_BAR_X..SIDEBAR_MIX_VOL_BAR_X + SIDEBAR_MIX_VOL_BAR_W).contains(&x)
        {
            let slot = ((y - SIDEBAR_MIX_Y) / SIDEBAR_MIX_ROW_H) as usize;
            let (channels, pages) = {
                let eng = self.lock();
                let channels = eng.module.channels.max(1);
                (channels, channels.div_ceil(SIDEBAR_MIX_CHANNELS).max(1))
            };
            let page = self.ch_page.min(pages - 1);
            let ch = page * SIDEBAR_MIX_CHANNELS + slot;
            if ch < channels {
                self.mixer_drag = Some(MixerTarget::Channel(ch));
                self.apply_mixer_drag(MixerTarget::Channel(ch), x);
                return true;
            }
        }
        false
    }

    fn apply_mixer_drag(&mut self, target: MixerTarget, x: i32) {
        match target {
            MixerTarget::Master => {
                let v = gain_from_bar_x(
                    x,
                    SIDEBAR_MASTER_BAR_X,
                    SIDEBAR_MASTER_BAR_W,
                    MAX_MASTER_VOLUME,
                );
                self.set_master_volume(v);
            }
            MixerTarget::Channel(ch) => {
                let v = gain_from_bar_x(
                    x,
                    SIDEBAR_MIX_VOL_BAR_X,
                    SIDEBAR_MIX_VOL_BAR_W,
                    MAX_CHANNEL_VOLUME,
                );
                self.set_channel_mix_volume(ch, v);
            }
        }
    }

    fn hotspot_at(&self, x: i32, y: i32) -> Option<Action> {
        self.hotspots
            .iter()
            .rev()
            .find(|h| h.hit(x, y))
            .map(|h| h.action.clone())
    }

    fn fx_assist_drag_to(&mut self, control: usize, x: i32) {
        let mut changed = false;
        if let Some(Dialog::FxAssist(st)) = self.dialog.as_mut() {
            if let Some(ctrl) = st.def().controls.get(control).copied() {
                let value = fx_assist::slider_value_at(control, x, ctrl.field);
                st.set_control(control, value);
                changed = true;
            }
        }
        if changed {
            self.fx_assist_refresh_preview();
        }
    }

    fn handle_fx_assist_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        let nctl = match self.dialog.as_ref() {
            Some(Dialog::FxAssist(st)) => st.step_count(),
            _ => return,
        };
        if clicked {
            if let Some(control) = fx_assist::slider_at(nctl, x, y) {
                self.fx_drag = Some(control);
                self.fx_assist_drag_to(control, x);
                return;
            }
            if let Some(action) = self.hotspot_at(x, y) {
                self.execute_action(action);
            }
            return;
        }
        if down {
            if let Some(control) = self.fx_drag {
                self.fx_assist_drag_to(control, x);
            }
        }
        if released {
            self.fx_drag = None;
        }
    }

    fn scrollbar_geometry(
        &self,
        target: ScrollTarget,
    ) -> Option<(i32, i32, i32, i32, usize, usize, usize)> {
        match target {
            ScrollTarget::FileList => {
                let Some(Dialog::File(st)) = self.dialog.as_ref() else {
                    return None;
                };
                let total = st.entries.len();
                let visible = FILE_VISIBLE_ROWS;
                let offset = visible_scroll_offset(st.scroll, st.selected, total, visible);
                Some((
                    FILE_SCROLL_X,
                    FILE_SCROLL_Y,
                    FILE_SCROLL_W,
                    FILE_SCROLL_H,
                    total,
                    visible,
                    offset,
                ))
            }
            ScrollTarget::LanePicker => {
                let Some(Dialog::LanePicker(st)) = self.dialog.as_ref() else {
                    return None;
                };
                let total = 2 + self.lock().module.patterns.len();
                let visible = LANE_PICKER_VISIBLE;
                let offset = visible_scroll_offset(st.scroll, st.selected, total, visible);
                Some((
                    LANE_PICKER_SCROLL_X,
                    LANE_PICKER_SCROLL_Y,
                    LANE_PICKER_SCROLL_W,
                    LANE_PICKER_SCROLL_H,
                    total,
                    visible,
                    offset,
                ))
            }
            ScrollTarget::SoundLabPresets => {
                let Some(Dialog::SoundLab(st)) = self.dialog.as_ref() else {
                    return None;
                };
                if st.target.is_audio() {
                    return None;
                }
                let total = crate::ui::sound_lab::browser_len(st.model_tab);
                let visible = crate::ui::layout::SOUND_LAB_PRESET_VISIBLE;
                let offset = st.scroll.min(total.saturating_sub(visible));
                Some((
                    crate::ui::layout::SOUND_LAB_SCROLL_X,
                    crate::ui::layout::SOUND_LAB_SCROLL_Y,
                    crate::ui::layout::SOUND_LAB_SCROLL_W,
                    crate::ui::layout::SOUND_LAB_SCROLL_H,
                    total,
                    visible,
                    offset,
                ))
            }
            _ => {
                if self.dialog.is_some() {
                    return None;
                }
                let (orders, rows, instrument_lanes, instrument_focus) = {
                    let a = Arc::clone(&self.engine);
                    let eng = a.lock().unwrap_or_else(|p| p.into_inner());
                    let pat_idx = self.current_pattern_index(&eng.module);
                    let lanes = eng.module.instrument_lanes();
                    let focus = self.sidebar_instrument_focus_lane(&eng.module);
                    (
                        eng.module.orders.len(),
                        eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64),
                        lanes.len().max(1),
                        focus,
                    )
                };
                match target {
                    ScrollTarget::PatternRows => {
                        if self.screen != Screen::Pattern {
                            return None;
                        }
                        let visible = PAT_VISIBLE_ROWS;
                        let offset = visible_scroll_offset(
                            self.scroll_row,
                            self.cursor_row.min(rows.saturating_sub(1)),
                            rows,
                            visible,
                        );
                        Some((
                            PATTERN_ROWS_SCROLL_X,
                            PAT_ROWS_Y,
                            PATTERN_ROWS_SCROLL_W,
                            PATTERN_ROWS_SCROLL_H,
                            rows,
                            visible,
                            offset,
                        ))
                    }
                    ScrollTarget::OrdersMain => {
                        if self.screen != Screen::Orders {
                            return None;
                        }
                        let visible = ORDERS_VISIBLE;
                        let offset = visible_scroll_offset(
                            self.order_scroll,
                            self.selected_order,
                            orders,
                            visible,
                        );
                        Some((
                            ORDERS_SCROLL_X,
                            ORDERS_SCROLL_Y,
                            ORDERS_SCROLL_W,
                            ORDERS_SCROLL_H,
                            orders,
                            visible,
                            offset,
                        ))
                    }
                    ScrollTarget::SidebarInstruments => {
                        let visible = SIDEBAR_INSTRUMENTS_VISIBLE;
                        let offset = visible_scroll_offset(
                            self.side_instr_scroll,
                            instrument_focus,
                            instrument_lanes,
                            visible,
                        );
                        Some((
                            SIDEBAR_INSTRUMENTS_SCROLL_X,
                            SIDEBAR_INSTRUMENTS_SCROLL_Y,
                            SIDEBAR_INSTRUMENTS_SCROLL_W,
                            SIDEBAR_INSTRUMENTS_SCROLL_H,
                            instrument_lanes,
                            visible,
                            offset,
                        ))
                    }
                    ScrollTarget::DeckOrders => {
                        let visible = DECK_ORDER_VISIBLE;
                        let offset = visible_scroll_offset(
                            self.deck_order_scroll,
                            self.selected_order,
                            orders,
                            visible,
                        );
                        Some((
                            DECK_ORDER_SCROLL_X,
                            DECK_ORDER_SCROLL_Y,
                            DECK_ORDER_SCROLL_W,
                            DECK_ORDER_SCROLL_H,
                            orders,
                            visible,
                            offset,
                        ))
                    }
                    ScrollTarget::FileList
                    | ScrollTarget::LanePicker
                    | ScrollTarget::SoundLabPresets => None,
                }
            }
        }
    }

    fn scrollbar_at(
        &self,
        x: i32,
        y: i32,
    ) -> Option<(ScrollTarget, i32, i32, i32, i32, usize, usize, usize)> {
        for target in [
            ScrollTarget::FileList,
            ScrollTarget::LanePicker,
            ScrollTarget::SoundLabPresets,
            ScrollTarget::PatternRows,
            ScrollTarget::OrdersMain,
            ScrollTarget::SidebarInstruments,
            ScrollTarget::DeckOrders,
        ] {
            if let Some((rx, ry, rw, rh, total, visible, offset)) = self.scrollbar_geometry(target)
            {
                if x >= rx && x < rx + rw && y >= ry && y < ry + rh {
                    return Some((target, rx, ry, rw, rh, total, visible, offset));
                }
            }
        }
        None
    }

    fn apply_scrollbar_offset(&mut self, target: ScrollTarget, offset: usize) {
        match target {
            ScrollTarget::PatternRows => {
                let rows = {
                    let a = Arc::clone(&self.engine);
                    let eng = a.lock().unwrap_or_else(|p| p.into_inner());
                    let pat_idx = self.current_pattern_index(&eng.module);
                    eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64)
                };
                self.set_pattern_rows_scroll_from_bar(offset, rows);
            }
            ScrollTarget::OrdersMain | ScrollTarget::DeckOrders => {
                self.apply_order_scroll(target, offset);
            }
            ScrollTarget::SidebarInstruments => {
                self.apply_instrument_scroll(offset);
            }
            ScrollTarget::FileList => {
                if let Some(Dialog::File(st)) = self.dialog.as_mut() {
                    let total = st.entries.len();
                    let visible = FILE_VISIBLE_ROWS;
                    let s = offset.min(total.saturating_sub(visible));
                    st.scroll = s;
                    if total > 0 {
                        let last = (s + visible - 1).min(total - 1);
                        let sel = st.selected.min(total - 1);
                        st.selected = if sel < s {
                            s
                        } else if sel > last {
                            last
                        } else {
                            sel
                        };
                    }
                }
            }
            ScrollTarget::LanePicker => {
                let total = 2 + self.lock().module.patterns.len();
                if let Some(Dialog::LanePicker(st)) = self.dialog.as_mut() {
                    let visible = LANE_PICKER_VISIBLE;
                    let s = offset.min(total.saturating_sub(visible));
                    st.scroll = s;
                    if total > 0 {
                        let last = (s + visible - 1).min(total - 1);
                        let sel = st.selected.min(total - 1);
                        st.selected = if sel < s {
                            s
                        } else if sel > last {
                            last
                        } else {
                            sel
                        };
                    }
                }
            }
            ScrollTarget::SoundLabPresets => {
                let visible = crate::ui::layout::SOUND_LAB_PRESET_VISIBLE;
                if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
                    if !st.target.is_audio() {
                        let total = crate::ui::sound_lab::browser_len(st.model_tab);
                        st.scroll = offset.min(total.saturating_sub(visible));
                    }
                }
            }
        }
    }

    fn handle_scrollbar_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) -> bool {
        if let Some(drag) = self.scroll_drag {
            if down {
                if let Some((_, ry, _, rh, total, visible, _)) =
                    self.scrollbar_geometry(drag.target)
                {
                    if total > visible && total > 0 {
                        let off = vscroll_offset_for_thumb(ry, rh, total, visible, y - drag.grab);
                        self.apply_scrollbar_offset(drag.target, off);
                    }
                }
                return true;
            }
            if released {
                self.scroll_drag = None;
                return true;
            }
        }
        if !clicked {
            return false;
        }
        if let Some((target, _rx, ry, _rw, rh, total, visible, offset)) = self.scrollbar_at(x, y) {
            if total > visible && total > 0 {
                let (thumb_top, thumb_h) = vscroll_thumb(ry, rh, total, visible, offset);
                if y >= thumb_top && y < thumb_top + thumb_h {
                    self.scroll_drag = Some(ScrollDrag {
                        target,
                        grab: y - thumb_top,
                    });
                } else {
                    let span = (rh - 2 - thumb_h).max(1);
                    let new_top = (y - thumb_h / 2).clamp(ry + 1, ry + 1 + span);
                    let off = vscroll_offset_for_thumb(ry, rh, total, visible, new_top);
                    self.apply_scrollbar_offset(target, off);
                    let (actual_top, actual_h) = vscroll_thumb(ry, rh, total, visible, off);
                    self.scroll_drag = Some(ScrollDrag {
                        target,
                        grab: (y - actual_top).clamp(0, (actual_h - 1).max(0)),
                    });
                }
            }
            return true;
        }
        false
    }

    /// Shared horizontal channel-scrollbar interaction for Pattern and Arranger.
    /// Returns true when the event was consumed by the scrollbar strip or an
    /// active thumb drag.
    fn handle_channel_bar_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
        channels: usize,
    ) -> bool {
        let total = if self.screen == Screen::Pattern {
            self.lock().module.pattern_lanes().len().max(1)
        } else {
            channels
        };
        if y >= PAT_SCROLL_Y && y < PAT_SCROLL_Y + PAT_SCROLL_H && x >= 0 && x < MAIN_W {
            if clicked {
                self.pat_ch_drag = None;
                if total > PAT_VISIBLE_CHANNELS {
                    if x >= PAT_CH_ARROW_L_X && x < PAT_CH_ARROW_L_X + PAT_CH_ARROW_W {
                        self.scroll_pattern_channels(-1);
                    } else if x >= PAT_CH_ARROW_R_X && x < PAT_CH_ARROW_R_X + PAT_CH_ARROW_W {
                        self.scroll_pattern_channels(1);
                    } else if x >= PAT_CH_TRACK_X && x < PAT_CH_TRACK_X + PAT_CH_TRACK_W {
                        let (tx, tw) = pat_channel_thumb(self.scroll_channel, total);
                        if x >= tx && x < tx + tw {
                            self.pat_ch_drag = Some(x - tx);
                        } else {
                            let scroll = pat_channel_from_thumb_x(x - tw / 2, total);
                            self.set_pattern_channel_scroll(scroll);
                            self.pat_ch_drag = Some(tw / 2);
                        }
                    }
                }
            } else if down {
                if let Some(grab) = self.pat_ch_drag {
                    let scroll = pat_channel_from_thumb_x(x - grab, total);
                    self.set_pattern_channel_scroll(scroll);
                }
            }
            if released {
                self.pat_ch_drag = None;
            }
            return true;
        }
        if down {
            if let Some(grab) = self.pat_ch_drag {
                let scroll = pat_channel_from_thumb_x(x - grab, total);
                self.set_pattern_channel_scroll(scroll);
                return true;
            }
        }
        if released {
            self.pat_ch_drag = None;
        }
        false
    }

    fn handle_tutorial_key(&mut self, key: Key) {
        let total = tutorial::step_count();
        if total == 0 {
            return;
        }
        match key {
            Key::Left | Key::Up | Key::PageUp => self.execute_action(Action::TutorialPrev),
            Key::Right | Key::Down | Key::PageDown | Key::Space | Key::Enter => {
                self.execute_action(Action::TutorialNext)
            }
            Key::Home => self.tutorial_step = 0,
            Key::End => self.tutorial_step = total - 1,
            _ => {}
        }
    }

    fn handle_arranger_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        let (len, channels) = {
            let eng = self.lock();
            (eng.module.orders.len().max(1), eng.module.channels.max(1))
        };
        if ctrl {
            match key {
                Key::Up => self.execute_action(Action::OrderMoveUp),
                Key::Down => self.execute_action(Action::OrderMoveDown),
                Key::Delete => self.execute_action(Action::OrderRemove),
                _ => {}
            }
            return;
        }
        match key {
            Key::Up => self.select_arranger_slot(self.selected_order.saturating_sub(1)),
            Key::Down => self.select_arranger_slot((self.selected_order + 1).min(len - 1)),
            Key::PageUp => {
                self.select_arranger_slot(self.selected_order.saturating_sub(ARR_VISIBLE))
            }
            Key::PageDown => {
                self.select_arranger_slot((self.selected_order + ARR_VISIBLE).min(len - 1))
            }
            Key::Home => self.select_arranger_slot(0),
            Key::End => self.select_arranger_slot(len - 1),
            Key::Left | Key::Tab if shift => {
                self.cursor_channel = if self.cursor_channel == 0 {
                    channels - 1
                } else {
                    self.cursor_channel - 1
                };
                self.ensure_cursor_visible();
            }
            Key::Right | Key::Tab => {
                self.cursor_channel = (self.cursor_channel + 1) % channels;
                self.ensure_cursor_visible();
            }
            Key::Enter => self.open_lane_picker(),
            Key::Delete | Key::Backspace => self.arranger_clear_lane(),
            Key::O => self.arranger_off_lane(),
            Key::U => self.arranger_materialize_slot(),
            Key::Insert => self.execute_action(Action::OrderAdd),
            _ => {}
        }
    }

    fn handle_grid_key(&mut self, key: Key, shift: bool, ctrl: bool) {
        if ctrl {
            return;
        }
        let show_setup = {
            let eng = self.lock();
            self.grid_setup_visible(&eng.module)
        };
        if show_setup {
            match key {
                Key::Left => self.grid_target_step(-1),
                Key::Right => self.grid_target_step(1),
                Key::Home => self.grid_target_auto(),
                _ => {}
            }
            return;
        }
        // Root-note latch: the next piano key sets the selected column's
        // default note; [ ] change the octave; Esc cancels globally.
        if self.grid_note_latch {
            if let Some(semi) = piano_key_semitone(key) {
                let raw = 1 + self.octave as i32 * 12 + semi;
                if raw <= 96 {
                    self.grid_apply_root_note(raw as u8);
                } else {
                    self.set_status("Note above B-7 - lower the octave with [ ]");
                }
                return;
            }
            match key {
                Key::LeftBracket => {
                    self.octave = self.octave.saturating_sub(1);
                    self.set_status(format!("GRID root note octave {}", self.octave));
                    return;
                }
                Key::RightBracket => {
                    self.octave = (self.octave + 1).min(7);
                    self.set_status(format!("GRID root note octave {}", self.octave));
                    return;
                }
                _ => {
                    self.grid_note_latch = false;
                }
            }
        }
        let delta = match key {
            Key::Up => Some((-1, 0)),
            Key::Down => Some((1, 0)),
            Key::Left => Some((0, -1)),
            Key::Right => Some((0, 1)),
            _ => None,
        };
        if let Some((dr, dc)) = delta {
            if shift {
                if self.grid_sel.is_none() {
                    let (col, row) = (self.grid_col, self.grid_row);
                    self.grid_sel = Some(GridSelection {
                        anchor_col: col,
                        anchor_row: row,
                        col,
                        row,
                    });
                }
                self.grid_move_selection(dr, dc);
                if let Some(sel) = self.grid_sel.as_mut() {
                    sel.col = self.grid_col;
                    sel.row = self.grid_row;
                }
            } else {
                self.grid_sel = None;
                self.grid_move_selection(dr, dc);
            }
            return;
        }
        // Piano keys write real notes into the cursor step.
        if let Some(semi) = piano_key_semitone(key) {
            let raw = 1 + self.octave as i32 * 12 + semi;
            if raw > 96 {
                self.set_status("Note above B-7 - lower the octave with [ ]");
                return;
            }
            self.grid_set_step_note(raw as u8);
            return;
        }
        match key {
            Key::Enter if shift => {
                self.open_grid_fx_assist();
            }
            Key::Enter => {
                let (col, row) = (self.grid_col, self.grid_row);
                self.grid_toggle_step(col, row);
            }
            Key::Minus | Key::NumPadMinus => self.grid_adjust_velocity(-1),
            Key::Equal | Key::NumPadPlus => self.grid_adjust_velocity(1),
            Key::LeftBracket => {
                self.octave = self.octave.saturating_sub(1);
                self.set_status(format!("GRID note octave {}", self.octave));
            }
            Key::RightBracket => {
                self.octave = (self.octave + 1).min(7);
                self.set_status(format!("GRID note octave {}", self.octave));
            }
            Key::F => self.grid_flip_selection(),
            Key::O => self.grid_invert_selection(),
            Key::I => self.grid_open_picker(self.grid_col),
            Key::Insert => self.grid_append_column(),
            Key::Delete | Key::Backspace => self.grid_remove_last_column(),
            Key::PageUp => self.grid_page_step(-1),
            Key::PageDown => self.grid_page_step(1),
            Key::Tab => self.grid_cycle_grid(if shift { -1 } else { 1 }),
            _ => {}
        }
    }

    /// Map a screen coordinate to a visible GRID `(column, step)` cell.
    fn grid_cell_at(&self, x: i32, y: i32) -> Option<(usize, usize)> {
        let eng = self.lock();
        let grid = eng.module.grids.get(
            self.grid_index
                .min(eng.module.grids.len().saturating_sub(1)),
        )?;
        let total_cols = grid.columns.len();
        if total_cols == 0 {
            return None;
        }
        let visible_cols = total_cols.min(crate::grid::GRID_VISIBLE_COLS);
        let rows_h = crate::grid::GRID_STEPS as i32 * GRID_ROW_H;
        if x < GRID_COL_X
            || x >= GRID_COL_X + visible_cols as i32 * GRID_COL_PITCH
            || y < GRID_ROWS_Y
            || y >= GRID_ROWS_Y + rows_h
        {
            return None;
        }
        let step = ((y - GRID_ROWS_Y) / GRID_ROW_H) as usize;
        let vis = ((x - GRID_COL_X) / GRID_COL_PITCH) as usize;
        let scroll = self
            .grid_col_scroll
            .min(total_cols.saturating_sub(crate::grid::GRID_VISIBLE_COLS));
        let col = (scroll + vis).min(total_cols - 1);
        Some((col, step))
    }

    /// Note/scale picker popup mouse handling: hover auditions notes, clicks
    /// inside dispatch the rendered popup hotspots, and a click outside closes
    /// the picker without touching the grid underneath.
    fn handle_grid_note_picker_mouse(&mut self, x: i32, y: i32, clicked: bool) -> bool {
        if self.grid_note_picker.is_none() {
            return false;
        }
        self.update_grid_note_picker_hover(x, y);
        let Some(popup) = self.grid_note_picker else {
            return true;
        };
        if clicked {
            let size = {
                let eng = self.lock();
                if self.screen != Screen::Grid || self.grid_setup_visible(&eng.module) {
                    None
                } else {
                    Self::active_grid_index(&eng.module, self.grid_index).map(|gi| {
                        let grid = &eng.module.grids[gi];
                        let notes = scale_notes_in_two_octaves(
                            grid.scale_root_pc(),
                            grid.scale_idx(),
                            popup.octave,
                        );
                        grid_note_popup_size(notes.len())
                    })
                }
            };
            let Some((w, h)) = size else {
                self.grid_close_note_picker();
                return true;
            };
            let inside = x >= popup.x && x < popup.x + w && y >= popup.y && y < popup.y + h;
            if inside {
                if let Some(action) = self.hotspot_at(x, y) {
                    self.execute_action(action);
                } else if popup.scale_menu_open {
                    self.grid_note_scale_menu_toggle();
                }
            } else {
                self.grid_close_note_picker();
            }
        }
        true
    }

    /// Palette popup mouse handling: hover audits swatches, a left click picks
    /// the hovered instrument and closes the popup, and a click outside closes
    /// it without painting the underlying grid. Returns true when consumed.
    fn handle_grid_palette_popup_mouse(&mut self, x: i32, y: i32, clicked: bool) -> bool {
        if self.grid_palette_popup.is_none() {
            return false;
        }
        self.update_grid_palette_popup_hover(x, y);
        let Some(popup) = self.grid_palette_popup else {
            return true;
        };
        if !clicked {
            return false;
        }
        let entries = {
            let eng = self.lock();
            Self::active_grid_index(&eng.module, self.grid_index)
                .map(|gi| crate::grid::grid_palette_instruments(&eng.module, &eng.module.grids[gi]))
                .unwrap_or_default()
        };
        let pick = grid_palette_popup_hit(popup.x, popup.y, entries.len(), x, y)
            .and_then(|i| entries.get(i).copied());
        if let Some(ins) = pick {
            // Close first so the hover audition stops; choosing a color should
            // not leave a looping synth preview playing until a cell is drawn.
            self.grid_close_palette_popup();
            self.grid_choose_palette(ins, false);
        } else {
            self.grid_close_palette_popup();
        }
        true
    }

    /// Shift+drag selects a GRID beat block; after Ctrl+C a plain left click on
    /// another cell pastes the copied block there. Returns true when the event
    /// was consumed by GRID selection/paste/step handling.
    fn handle_grid_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
        shift: bool,
    ) -> bool {
        if self.screen != Screen::Grid
            || self.grid_setup_mode
            || self.lock().module.grids.is_empty()
        {
            self.grid_drag_active = false;
            self.grid_drag_moved = false;
            return false;
        }
        if self.grid_drag_active {
            if down {
                if let Some((col, row)) = self.grid_cell_at(x, y) {
                    let mut moved = false;
                    if let Some(sel) = self.grid_sel.as_mut() {
                        if sel.col != col || sel.row != row {
                            sel.col = col;
                            sel.row = row;
                            moved = true;
                        }
                    }
                    self.grid_col = col;
                    self.grid_row = row;
                    let total_cols = {
                        let eng = self.lock();
                        eng.module
                            .grids
                            .get(
                                self.grid_index
                                    .min(eng.module.grids.len().saturating_sub(1)),
                            )
                            .map(|g| g.columns.len())
                            .unwrap_or(0)
                    };
                    self.grid_ensure_col_scroll(col, total_cols);
                    if moved {
                        self.grid_drag_moved = true;
                    }
                }
            }
            if released {
                if self.grid_drag_moved {
                    if let Some(sel) = self.grid_sel {
                        let (c0, c1, r0, r1) = sel.bounds();
                        self.set_status(format!(
                            "Selected {} cols x {} steps GRID block (Ctrl+C copy, Ctrl+X cut, click to paste)",
                            c1 - c0 + 1,
                            r1 - r0 + 1
                        ));
                    }
                } else {
                    self.grid_sel = None;
                }
                self.grid_drag_active = false;
                self.grid_drag_moved = false;
            }
            return true;
        }
        if self.grid_paint_drag {
            if down {
                if let Some((col, row)) = self.grid_cell_at(x, y) {
                    self.grid_drag_paint_to(col, row);
                }
                return true;
            }
            if released {
                self.grid_end_paint_drag();
            }
            return true;
        }
        if !clicked {
            return false;
        }
        let Some((col, row)) = self.grid_cell_at(x, y) else {
            return false;
        };
        self.grid_note_latch = false;
        let total_cols = {
            let eng = self.lock();
            eng.module
                .grids
                .get(
                    self.grid_index
                        .min(eng.module.grids.len().saturating_sub(1)),
                )
                .map(|g| g.columns.len())
                .unwrap_or(0)
        };
        if total_cols == 0 {
            return false;
        }
        if shift {
            let (anchor_col, anchor_row) = match self.grid_sel {
                Some(sel) => (sel.anchor_col, sel.anchor_row),
                None => (col, row),
            };
            self.grid_last_click = None;
            self.grid_sel = Some(GridSelection {
                anchor_col,
                anchor_row,
                col,
                row,
            });
            self.grid_drag_active = true;
            self.grid_drag_moved = anchor_col != col || anchor_row != row;
            self.grid_col = col;
            self.grid_row = row;
            self.grid_ensure_col_scroll(col, total_cols);
            return true;
        }
        if self.grid_sel.is_some() && self.grid_clip.is_some() {
            self.grid_last_click = None;
            self.grid_paste_at(col, row);
            return true;
        }
        if self.grid_sel.is_some() {
            self.grid_sel = None;
        }
        let now = Instant::now();
        let double = self.grid_last_click.is_some_and(|(c, r, t)| {
            c == col && r == row && now.duration_since(t) <= Duration::from_millis(400)
        });
        if double {
            self.grid_last_click = None;
            self.grid_clear_step_at(col, row);
        } else {
            self.grid_last_click = Some((col, row, now));
            self.grid_begin_paint_drag(col, row);
        }
        true
    }

    fn handle_arranger_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
        _shift: bool,
    ) {
        let (orders, channels) = {
            let eng = self.lock();
            (eng.module.orders.len(), eng.module.channels.max(1))
        };
        if self.handle_channel_bar_mouse(x, y, down, clicked, released, channels) {
            return;
        }
        if clicked
            && x >= 0
            && x < MAIN_W
            && y >= ARR_ROWS_Y
            && y < ARR_ROWS_Y + ARR_VISIBLE as i32 * ARR_ROW_H
        {
            let scroll = visible_scroll_offset(
                self.arr_scroll,
                self.selected_order,
                orders.max(1),
                ARR_VISIBLE,
            );
            let slot_row = scroll + ((y - ARR_ROWS_Y) / ARR_ROW_H) as usize;
            if slot_row < orders {
                if x < ARR_GUTTER {
                    self.select_arranger_slot(slot_row);
                } else {
                    let col = ((x - ARR_GUTTER) / ARR_CELL_W) as usize;
                    let ch = self.scroll_channel + col;
                    if col < ARR_VIEW_CHANNELS && ch < channels {
                        self.select_arranger_cell(slot_row, ch);
                        self.open_lane_picker();
                    }
                }
            }
        }
    }

    fn handle_scroll(&mut self, x: i32, y: i32, sx: f32, sy: f32, shift: bool) {
        if sx == 0.0 && sy == 0.0 {
            return;
        }
        if self.context_help.is_some() {
            if sy != 0.0 {
                let delta = if sy > 0.0 { -1 } else { 1 };
                let in_detail = self
                    .context_help
                    .as_ref()
                    .is_some_and(|s| s.detail_item.is_some());
                if in_detail {
                    self.context_help_step_item(delta);
                } else {
                    self.cycle_context_help(delta);
                }
            }
            return;
        }
        if self.dialog.is_none() && self.screen == Screen::Grid {
            if sx != 0.0 {
                let dir = if sx > 0.0 { 1 } else { -1 };
                self.grid_scroll_columns(dir);
                return;
            }
            if shift && sy != 0.0 {
                let dir = if sy > 0.0 { -1 } else { 1 };
                self.grid_scroll_columns(dir);
                return;
            }
        }
        let over_channel_grid = (self.screen == Screen::Pattern
            && x >= PAT_GUTTER
            && y >= PAT_ROWS_Y
            && y < PAT_ROWS_Y + PAT_ROW_H * PAT_VISIBLE_ROWS as i32)
            || (self.screen == Screen::Arranger
                && x >= ARR_GUTTER
                && y >= ARR_ROWS_Y
                && y < ARR_ROWS_Y + ARR_ROW_H * ARR_VISIBLE as i32);
        if self.dialog.is_none() && sx != 0.0 && over_channel_grid {
            let dir = if sx > 0.0 { 1 } else { -1 };
            self.scroll_pattern_channels(dir);
            return;
        }
        if self.dialog.is_none()
            && sx != 0.0
            && x >= DECK_ORDER_CELL_X
            && x < DECK_ORDER_CELL_X + DECK_ORDER_GRID_W
            && y >= DECK_ORDER_Y
            && y < DECK_ORDER_Y + DECK_ORDER_VISIBLE as i32 * DECK_ORDER_ROW_H
        {
            let channels = self.lock().module.channels.max(1);
            let visible = DECK_ORDER_VISIBLE_CHANNELS;
            let max_scroll = channels.saturating_sub(visible);
            let dir = if sx > 0.0 { 1 } else { -1 };
            let next = (self.deck_ch_scroll as i32 + dir).clamp(0, max_scroll as i32) as usize;
            if next != self.deck_ch_scroll {
                self.deck_ch_scroll = next;
                let last = (next + visible).min(channels);
                self.set_status(format!(
                    "Deck channels {}-{} of {}",
                    next + 1,
                    last,
                    channels
                ));
            }
            return;
        }
        if sy == 0.0 {
            return;
        }
        let dir = if sy > 0.0 { -1 } else { 1 };
        if matches!(self.dialog, Some(Dialog::WavExport | Dialog::AddInstrument)) {
            return;
        }
        if matches!(self.dialog, Some(Dialog::LanePicker(_))) {
            let delta = if sy > 0.0 { -1 } else { 1 };
            self.lane_picker_move(delta);
            return;
        }
        if matches!(self.dialog, Some(Dialog::SongList(_))) {
            let delta = if sy > 0.0 { -1 } else { 1 };
            self.song_list_move(delta);
            return;
        }
        if matches!(self.dialog, Some(Dialog::GridInstrument(_))) {
            let delta = if sy > 0.0 { -1 } else { 1 };
            self.grid_picker_move(delta);
            return;
        }
        if let Some(Dialog::ImportNotes(st)) = self.dialog.as_mut() {
            let total = import_notes_lines(&st.notes, IMPORT_NOTES_WRAP).len();
            let max_scroll = total.saturating_sub(IMPORT_NOTES_VISIBLE);
            let delta = if sy > 0.0 { -2 } else { 2 };
            st.scroll = (st.scroll as i32 + delta).clamp(0, max_scroll as i32) as usize;
            return;
        }
        if matches!(self.dialog, Some(Dialog::SoundLab(_))) {
            let delta = if sy > 0.0 { -1 } else { 1 };
            if let Some(Dialog::SoundLab(st)) = self.dialog.as_mut() {
                st.scroll_presets(delta);
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::FxAssist(_))) {
            if let Some(Dialog::FxAssist(st)) = self.dialog.as_mut() {
                let nctl = st.step_count();
                if nctl > 0 {
                    let target = fx_assist::slider_at(nctl, x, y)
                        .unwrap_or_else(|| st.active_control.min(nctl - 1));
                    let step = st.def().controls[target].step.max(1) as i32;
                    let delta = if sy > 0.0 { step } else { -step };
                    st.step_control(target, delta);
                }
            }
            self.fx_assist_refresh_preview();
            return;
        }
        if let Some(Dialog::File(state)) = self.dialog.as_ref() {
            let last = state.entries.len().saturating_sub(1);
            let cur = state.selected as i32 + dir * 3;
            let new = cur.clamp(0, last as i32) as usize;
            self.file_select_move(new, false);
            return;
        }
        // Wheel over the expanded deck order list steps the selected order on
        // every screen.
        if x >= DECK_ORDER_X
            && x < DECK_ORDER_X + DECK_ORDER_W
            && y >= DECK_Y
            && y < DECK_Y + DECK_H
        {
            let len = self.lock().module.orders.len();
            if len > 0 {
                if self.lock().transport_playing() && self.follow_playback {
                    self.follow_playback = false;
                    self.set_status(FOLLOW_PAUSED_HINT);
                }
                let n = (self.selected_order as i32 + dir).clamp(0, len as i32 - 1) as usize;
                self.select_order(n);
            }
            return;
        }
        // Persistent sidebar: orders list steps selection; mixer pages channels.
        if x >= SIDEBAR_X && y >= SIDEBAR_Y && y < SIDEBAR_Y + SIDEBAR_H {
            if y >= SIDEBAR_INSTRUMENTS_Y && y < SIDEBAR_INSTRUMENTS_Y + SIDEBAR_INSTRUMENTS_H {
                let visible = self.lock().module.visible_instruments();
                if !visible.is_empty() {
                    let cur = (self.selected_instrument.saturating_sub(1) as usize)
                        .min(MAX_INSTRUMENTS - 1);
                    let next = if let Some(pos) = visible.iter().position(|&i| i == cur) {
                        let ni = (pos as i32 + dir).clamp(0, visible.len() as i32 - 1);
                        visible[ni as usize]
                    } else if dir >= 0 {
                        visible
                            .iter()
                            .copied()
                            .find(|&i| i > cur)
                            .unwrap_or(*visible.last().unwrap())
                    } else {
                        visible
                            .iter()
                            .rev()
                            .copied()
                            .find(|&i| i < cur)
                            .unwrap_or(visible[0])
                    };
                    self.select_instrument((next + 1) as u8);
                } else {
                    self.set_status("All instruments are collapsed - expand a group header");
                }
            } else if y >= SIDEBAR_MIXER_Y && y < SIDEBAR_MIXER_Y + SIDEBAR_MIXER_H {
                let channels = self.lock().module.channels.max(1);
                let pages = channels.div_ceil(SIDEBAR_MIX_CHANNELS).max(1);
                let new_page = (self.ch_page as i32 + dir).clamp(0, pages as i32 - 1) as usize;
                if new_page != self.ch_page {
                    self.ch_page = new_page;
                    let first = self.ch_page * SIDEBAR_MIX_CHANNELS + 1;
                    let last = (first + SIDEBAR_MIX_CHANNELS - 1).min(channels);
                    self.set_status(format!("Mixer channels {}-{} of {}", first, last, channels));
                }
            }
            return;
        }
        if self.dialog.is_some() {
            return;
        }
        match self.screen {
            Screen::Pattern => {
                let (rows, channels) = {
                    let __engine_arc = Arc::clone(&self.engine);
                    let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    let pat = self.current_pattern_index(&eng.module);
                    (
                        eng.module.pattern_at(pat).map(|p| p.rows).unwrap_or(64),
                        eng.module.channels,
                    )
                };
                if y < PAT_ROWS_Y && x >= 24 && y >= DECK_Y && y < DECK_Y + DECK_H {
                    // Over the deck order list: scroll selected order.
                    let len = self.lock().module.orders.len();
                    if x >= 432 && x < 536 && len > 0 {
                        if dir > 0 {
                            self.select_order((self.selected_order + 1).min(len - 1));
                        } else {
                            self.select_order(self.selected_order.saturating_sub(1));
                        }
                    }
                    return;
                }
                if self.lock().transport_playing() && self.follow_playback {
                    self.follow_playback = false;
                    self.set_status(FOLLOW_PAUSED_HINT);
                }
                let step = 3 * dir;
                let max_scroll = rows.saturating_sub(PAT_VISIBLE_ROWS);
                self.scroll_row =
                    (self.scroll_row as i32 + step).clamp(0, max_scroll as i32) as usize;
                let _ = channels;
            }
            Screen::Orders => {
                let len = self.lock().module.orders.len();
                if len > 0 {
                    if self.lock().transport_playing() && self.follow_playback {
                        self.follow_playback = false;
                        self.set_status(FOLLOW_PAUSED_HINT);
                    }
                    let n =
                        (self.selected_order as i32 + 3 * dir).clamp(0, len as i32 - 1) as usize;
                    self.select_order(n);
                }
            }
            Screen::Arranger => {
                let len = self.lock().module.orders.len();
                if len > 0 {
                    let n =
                        (self.selected_order as i32 + 3 * dir).clamp(0, len as i32 - 1) as usize;
                    self.select_arranger_slot(n);
                }
            }
            Screen::Grid => {
                self.grid_page_step(if dir > 0 { 1 } else { -1 });
            }
            Screen::Jam => {
                self.execute_action(if dir > 0 {
                    Action::JamPageNext
                } else {
                    Action::JamPagePrev
                });
            }
            Screen::Instrument => {
                // Wheel over the sample list cycles the instrument; elsewhere cycle sample.
                if x >= 320 {
                    let count = self
                        .lock()
                        .module
                        .instruments
                        .get((self.selected_instrument - 1) as usize)
                        .map(|i| i.samples.len())
                        .unwrap_or(0);
                    if count > 0 {
                        let n =
                            (self.selected_sample as i32 + dir).rem_euclid(count as i32) as usize;
                        self.select_sample_previewing(n);
                    }
                }
            }
            _ => {}
        }
    }

    pub fn in_pattern_grid(&self, x: i32, y: i32) -> bool {
        self.screen == Screen::Pattern
            && self.dialog.is_none()
            && y >= PAT_ROWS_Y
            && y < PAT_ROWS_Y + PAT_ROW_H * PAT_VISIBLE_ROWS as i32
            && x >= PAT_GUTTER
            && x < PAT_GUTTER + PAT_CELL_W * PAT_VISIBLE_CHANNELS as i32
    }

    fn update_pattern_drag_selection(&mut self, row: usize, ch: usize) {
        if let Some(sel) = self.pattern_sel.as_mut() {
            if sel.row != row || sel.ch != ch {
                sel.row = row;
                sel.ch = ch;
            }
            if sel.row != sel.anchor_row || sel.ch != sel.anchor_ch {
                self.pattern_drag_moved = true;
            }
        }
        self.cursor_row = row;
        self.cursor_channel = ch;
        self.ensure_cursor_visible();
    }

    fn handle_pattern_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
        shift: bool,
    ) {
        let (rows, channels, pat_idx, lanes) = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            let pat_idx = self.current_pattern_index(&eng.module);
            (
                eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64),
                eng.module.channels,
                pat_idx,
                eng.module.pattern_lanes(),
            )
        };
        // While a block drag is active, pointer events belong to the drag
        // (including auto-scroll over the header/toolbar/channel strips).
        if !self.pattern_drag_active {
            // Channel header row.
            if click_in(
                x,
                y,
                PAT_GUTTER,
                PAT_HEADER_Y,
                PAT_CELL_W * PAT_VISIBLE_CHANNELS as i32,
                PAT_HEADER_H,
            ) {
                if clicked {
                    let slot = ((x - PAT_GUTTER) / PAT_CELL_W) as usize;
                    if let Some(PatternLane::Channel(ch)) =
                        lanes.get(self.scroll_channel + slot).copied()
                    {
                        if ch < channels {
                            self.selected_group = None;
                            self.cursor_channel = ch;
                            self.ensure_cursor_visible();
                            if shift {
                                self.execute_action(Action::ChannelMute(ch));
                            } else {
                                let last_row = rows.saturating_sub(1);
                                self.pattern_sel = Some(PatternSelection {
                                    anchor_row: 0,
                                    anchor_ch: ch,
                                    row: last_row,
                                    ch,
                                });
                                self.pattern_drag_active = false;
                                self.pattern_drag_moved = false;
                                self.pattern_row_drag = false;
                                self.set_status(format!(
                                    "Selected track CH{:02} ({} rows) - Ctrl+C copy",
                                    ch + 1,
                                    rows
                                ));
                            }
                        }
                    }
                }
                return;
            }
            if self.handle_channel_bar_mouse(x, y, down, clicked, released, channels) {
                return;
            }
        }

        if clicked {
            // Row-number gutter: click or drag the hexadecimal row labels to
            // select whole lines across every channel.
            let in_row_gutter = x >= 0
                && x < PAT_GUTTER
                && y >= PAT_ROWS_Y
                && y < PAT_ROWS_Y + PAT_ROW_H * PAT_VISIBLE_ROWS as i32;
            if in_row_gutter {
                if let Some(row) = pattern_grid_row_at(
                    self.pattern_view_top_row(),
                    self.pattern_scroll_offset(),
                    rows,
                    y,
                ) {
                    self.selected_group = None;
                    let anchor_row = if shift {
                        self.pattern_sel.map(|s| s.anchor_row).unwrap_or(row)
                    } else {
                        row
                    };
                    self.cursor_row = row;
                    self.pattern_sel = Some(PatternSelection {
                        anchor_row,
                        anchor_ch: 0,
                        row,
                        ch: channels.saturating_sub(1),
                    });
                    self.pattern_drag_active = true;
                    self.pattern_drag_moved = anchor_row != row;
                    self.pattern_row_drag = true;
                    self.ensure_cursor_visible();
                }
                let _ = pat_idx;
                return;
            }
            if let Some((row, ch, col)) = pattern_grid_cell(
                self.pattern_view_top_row(),
                self.pattern_scroll_offset(),
                &lanes,
                self.scroll_channel,
                rows,
                channels,
                x,
                y,
            ) {
                self.selected_group = None;
                let (anchor_row, anchor_ch, extend) = if shift {
                    if let Some(sel) = self.pattern_sel {
                        (sel.anchor_row, sel.anchor_ch, true)
                    } else {
                        (row, ch, false)
                    }
                } else {
                    (row, ch, false)
                };
                self.cursor_channel = ch;
                self.cursor_row = row;
                self.cursor_pos = match col {
                    0..=2 => 0,
                    3 => 1,
                    4 => 2,
                    5 => 3,
                    6 => 4,
                    7 => 5,
                    8 => 6,
                    _ => 7,
                };
                self.pattern_sel = Some(PatternSelection {
                    anchor_row,
                    anchor_ch,
                    row,
                    ch,
                });
                self.pattern_drag_active = true;
                self.pattern_drag_moved = extend && (anchor_row != row || anchor_ch != ch);
                self.pattern_row_drag = false;
                self.ensure_cursor_visible();
                // Plain clicks audition the clicked cell through the engine
                // pipeline (volume column, effects, envelopes/auto-vibrato).
                // Only when transport is stopped/paused; preview_pattern_cell
                // never interrupts active playback.
                if !shift {
                    self.preview_pattern_cell(pat_idx, row, ch);
                }
            } else if self.pattern_drag_active {
                self.pattern_drag_active = false;
                self.pattern_drag_moved = false;
                self.pattern_row_drag = false;
            }
            let _ = pat_idx;
            return;
        }

        if self.pattern_drag_active {
            if self.pattern_row_drag {
                if down && (0..MAIN_W).contains(&x) {
                    let grid_top = PAT_ROWS_Y;
                    let grid_bottom = PAT_ROWS_Y + PAT_ROW_H * PAT_VISIBLE_ROWS as i32;
                    let mut row = pattern_grid_row_at(
                        self.pattern_view_top_row(),
                        self.pattern_scroll_offset(),
                        rows,
                        y,
                    );
                    if row.is_none() {
                        // Dragging above/below the grid auto-scrolls and pins
                        // the selection to the visible edge row.
                        if y < grid_top {
                            if self.scroll_row > 0 {
                                self.scroll_row -= 1;
                            }
                            row = Some(self.scroll_row.min(rows.saturating_sub(1)));
                        } else if y >= grid_bottom {
                            let max_scroll = rows.saturating_sub(PAT_VISIBLE_ROWS);
                            if self.scroll_row < max_scroll {
                                self.scroll_row += 1;
                            }
                            row = Some(
                                (self.scroll_row + PAT_VISIBLE_ROWS - 1)
                                    .min(rows.saturating_sub(1)),
                            );
                        }
                    }
                    if let Some(row) = row {
                        let mut moved = false;
                        if let Some(sel) = self.pattern_sel.as_mut() {
                            if sel.row != row {
                                sel.row = row;
                                moved = true;
                            }
                            sel.anchor_ch = 0;
                            sel.ch = channels.saturating_sub(1);
                        }
                        if moved {
                            self.pattern_drag_moved = true;
                        }
                        self.cursor_row = row;
                        self.ensure_cursor_visible();
                    }
                }
                if released {
                    if let Some(sel) = self.pattern_sel {
                        let (r0, r1, _, _) = sel.bounds();
                        if r0 == r1 {
                            self.set_status(format!(
                                "Selected row {:02X} (all channels) - Loop? + F5 previews",
                                r0
                            ));
                        } else {
                            self.set_status(format!(
                                "Selected rows {:02X}-{:02X} ({} lines, all channels) - Loop? + F5 previews",
                                r0,
                                r1,
                                r1 - r0 + 1
                            ));
                        }
                    }
                    self.pattern_drag_active = false;
                    self.pattern_drag_moved = false;
                    self.pattern_row_drag = false;
                }
                return;
            }
            if down {
                if let Some((row, ch, _col)) = pattern_grid_cell(
                    self.pattern_view_top_row(),
                    self.pattern_scroll_offset(),
                    &lanes,
                    self.scroll_channel,
                    rows,
                    channels,
                    x,
                    y,
                ) {
                    self.update_pattern_drag_selection(row, ch);
                } else if (0..MAIN_W).contains(&x) {
                    // Dragging above/below the visible rows auto-scrolls the
                    // pattern and extends the selection to the edge row.
                    let grid_top = PAT_ROWS_Y;
                    let grid_bottom = PAT_ROWS_Y + PAT_ROW_H * PAT_VISIBLE_ROWS as i32;
                    let mut scrolled = false;
                    if y < grid_top && self.scroll_row > 0 {
                        self.scroll_row -= 1;
                        scrolled = true;
                    } else if y >= grid_bottom {
                        let max_scroll = rows.saturating_sub(PAT_VISIBLE_ROWS);
                        if self.scroll_row < max_scroll {
                            self.scroll_row += 1;
                            scrolled = true;
                        }
                    }
                    if scrolled || y < grid_top || y >= grid_bottom {
                        let row = if y < grid_top {
                            self.scroll_row.min(rows.saturating_sub(1))
                        } else if y >= grid_bottom {
                            (self.scroll_row + PAT_VISIBLE_ROWS - 1).min(rows.saturating_sub(1))
                        } else {
                            (self.scroll_row + ((y - grid_top) / PAT_ROW_H) as usize)
                                .min(rows.saturating_sub(1))
                        };
                        let rel_x =
                            (x - PAT_GUTTER).clamp(0, PAT_CELL_W * PAT_VISIBLE_CHANNELS as i32 - 1);
                        let slot = (rel_x / PAT_CELL_W) as usize;
                        if let Some(PatternLane::Channel(ch)) =
                            lanes.get(self.scroll_channel + slot).copied()
                        {
                            let ch = ch.min(channels.saturating_sub(1));
                            self.update_pattern_drag_selection(row, ch);
                        }
                    }
                }
            }
            if released {
                if self.pattern_drag_moved {
                    if let Some(sel) = self.pattern_sel {
                        let (r0, r1, c0, c1) = sel.bounds();
                        self.set_status(format!(
                            "Selected {}x{} block (Ctrl+C copy, Ctrl+X cut)",
                            r1 - r0 + 1,
                            c1 - c0 + 1
                        ));
                    }
                } else {
                    self.clear_pattern_block();
                }
                self.pattern_drag_active = false;
                self.pattern_drag_moved = false;
                self.pattern_row_drag = false;
            }
        }
    }

    fn handle_instrument_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        let ins_idx = (self.selected_instrument - 1) as usize;
        let map_cell = |px: i32, py: i32| -> Option<usize> {
            if !click_in(
                px,
                py,
                INS_MAP_X,
                INS_MAP_Y,
                INS_MAP_COLS * INS_MAP_CW,
                INS_MAP_ROWS * INS_MAP_CH,
            ) {
                return None;
            }
            let col = ((px - INS_MAP_X) / INS_MAP_CW) as usize;
            let row = ((py - INS_MAP_Y) / INS_MAP_CH) as usize;
            let note_idx = row * 12 + col;
            (note_idx < 96).then_some(note_idx)
        };

        // SAMPLE MAP: a single click cycles one cell; pressing and dragging
        // paints the currently selected sample across every visited cell.
        if clicked {
            if self.map_drag_active {
                self.map_drag_active = false;
                self.map_drag_moved = false;
                self.map_drag_changed = false;
                self.map_drag_before = None;
            }
            if let Some(note_idx) = map_cell(x, y) {
                let before = {
                    let __engine_arc = Arc::clone(&self.engine);
                    let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    let can_map = eng
                        .module
                        .instruments
                        .get(ins_idx)
                        .map(|ins| !ins.samples.is_empty())
                        .unwrap_or(false);
                    if !can_map {
                        None
                    } else {
                        Some(eng.module.clone())
                    }
                };
                if let Some(before) = before {
                    self.map_drag_active = true;
                    self.map_drag_start = note_idx;
                    self.map_drag_last = note_idx;
                    self.map_drag_moved = false;
                    self.map_drag_changed = false;
                    self.map_drag_before = Some(before);
                } else {
                    self.set_status("Add or import a sample before mapping notes");
                }
                return;
            }
        }
        if self.map_drag_active && down {
            if let Some(note_idx) = map_cell(x, y) {
                if note_idx != self.map_drag_last {
                    let selected = self.selected_sample;
                    let mut changed = false;
                    {
                        let __engine_arc = Arc::clone(&self.engine);
                        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                        let count = eng
                            .module
                            .instruments
                            .get(ins_idx)
                            .map(|i| i.samples.len())
                            .unwrap_or(0);
                        if selected < count {
                            if !self.map_drag_moved {
                                let start = self.map_drag_start;
                                if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                                    if ins.sample_map[start] != selected as u8 {
                                        ins.sample_map[start] = selected as u8;
                                        changed = true;
                                    }
                                    if start != note_idx
                                        && ins.sample_map[note_idx] != selected as u8
                                    {
                                        ins.sample_map[note_idx] = selected as u8;
                                        changed = true;
                                    }
                                }
                                self.map_drag_moved = true;
                            } else if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                                if ins.sample_map[note_idx] != selected as u8 {
                                    ins.sample_map[note_idx] = selected as u8;
                                    changed = true;
                                }
                            }
                            if changed {
                                eng.module.modified = true;
                                self.map_drag_changed = true;
                            }
                        }
                    }
                    self.map_drag_last = note_idx;
                }
            }
            return;
        }
        if self.map_drag_active && released {
            let dragged = self.map_drag_moved;
            let drag_changed = self.map_drag_changed;
            let before = self.map_drag_before.take();
            self.map_drag_active = false;
            self.map_drag_moved = false;
            self.map_drag_changed = false;
            if dragged {
                if drag_changed {
                    if let Some(before) = before {
                        self.record_module_undo_labeled(before, "paint sample map");
                    }
                    self.set_status(format!(
                        "Painted sample {:02X} across the SAMPLE MAP",
                        self.selected_sample
                    ));
                } else {
                    self.set_status(format!(
                        "Sample {:02X} was already mapped on those notes",
                        self.selected_sample
                    ));
                }
            } else {
                let mut mapped_to = None;
                {
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                        let count = ins.samples.len();
                        if count > 0 {
                            let cur = ins.sample_map[self.map_drag_start] as usize;
                            let next = ((cur + 1) % count) as u8;
                            ins.sample_map[self.map_drag_start] = next;
                            eng.module.modified = true;
                            mapped_to = Some(next);
                        }
                    }
                }
                if let Some(next) = mapped_to {
                    if let Some(before) = before {
                        self.record_module_undo_labeled(before, "sample map");
                    }
                    self.set_status(format!("Mapped note to sample {:02X}", next));
                }
            }
            return;
        }
        // Envelope graph.
        let in_graph = click_in(x, y, INS_GRAPH_X, INS_GRAPH_Y, INS_GRAPH_W, INS_GRAPH_H);
        if clicked && in_graph {
            let ticks = {
                let __engine_arc = Arc::clone(&self.engine);
                let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                eng.module
                    .instruments
                    .get(ins_idx)
                    .map(env_graph_ticks)
                    .unwrap_or(63)
            };
            let (mut tx, val) = env_px_to_point(
                ticks,
                INS_GRAPH_X,
                INS_GRAPH_Y,
                INS_GRAPH_W,
                INS_GRAPH_H,
                x,
                y,
            );
            // Find the nearest point in either envelope within 6 pixels.
            let active = self.env_edit;
            let best = {
                let __engine_arc = Arc::clone(&self.engine);
                let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                eng.module
                    .instruments
                    .get(ins_idx)
                    .and_then(|ins| nearest_env_point(ins, ticks, x, y, active))
            };
            if let Some((kind, i, _)) = best {
                self.env_edit = kind;
                self.env_point_sel = Some(i);
                self.drag = DragState::EnvPoint { env: kind, idx: i };
                self.drag_undo_pushed = false;
            } else {
                // Add a point to the selected envelope.
                let kind = self.env_edit;
                let __engine_arc = Arc::clone(&self.engine);
                let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                let can_add = eng
                    .module
                    .instruments
                    .get(ins_idx)
                    .map(|ins| {
                        let env = match kind {
                            EnvKind::Vol => &ins.vol_env,
                            EnvKind::Pan => &ins.pan_env,
                        };
                        env.points.is_empty() || env.points.len() < MAX_ENVELOPE_POINTS
                    })
                    .unwrap_or(false);
                let before = if can_add {
                    Some(eng.module.clone())
                } else {
                    None
                };
                let mut added = None;
                if can_add {
                    if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                        let env = match kind {
                            EnvKind::Vol => &mut ins.vol_env,
                            EnvKind::Pan => &mut ins.pan_env,
                        };
                        if env.points.is_empty() {
                            let center = match kind {
                                EnvKind::Vol => 64,
                                EnvKind::Pan => 32,
                            };
                            env.points = vec![(0, center), (63, center)];
                        }
                        if env.points.len() < MAX_ENVELOPE_POINTS {
                            tx = tx.clamp(0, ticks);
                            let pos = env
                                .points
                                .iter()
                                .position(|p| p.0 > tx as u16)
                                .unwrap_or(env.points.len());
                            env.points.insert(pos, (tx as u16, val.clamp(0, 64) as u16));
                            env.flags |= EnvelopeFlag::On as u8;
                            added = Some(pos);
                            if env.points.len() == 1 {
                                env.points.push((63, 64));
                            }
                            let last = env.points.len().saturating_sub(1) as u8;
                            env.sustain = env.sustain.min(last);
                            env.loop_start = env.loop_start.min(last);
                            env.loop_end = env.loop_end.clamp(env.loop_start, last);
                            eng.module.modified = true;
                        }
                    }
                }
                drop(eng);
                if added.is_some() {
                    if let Some(before) = before {
                        self.record_module_undo_labeled(before, "add envelope point");
                    }
                    self.drag_undo_pushed = true;
                }
                if let Some(idx) = added {
                    self.env_point_sel = Some(idx);
                    self.drag = DragState::EnvPoint { env: kind, idx };
                }
                let _ = (tx, val);
            }
            return;
        }

        if down {
            match self.drag {
                DragState::EnvPoint { env: kind, idx } => {
                    let ticks = {
                        let __engine_arc = Arc::clone(&self.engine);
                        let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                        eng.module
                            .instruments
                            .get(ins_idx)
                            .map(env_graph_ticks)
                            .unwrap_or(63)
                    };
                    let (tx, val) = env_px_to_point(
                        ticks,
                        INS_GRAPH_X,
                        INS_GRAPH_Y,
                        INS_GRAPH_W,
                        INS_GRAPH_H,
                        x,
                        y,
                    );
                    let __engine_arc = Arc::clone(&self.engine);
                    let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                    let new_point = eng.module.instruments.get(ins_idx).and_then(|ins| {
                        let active = match kind {
                            EnvKind::Vol => &ins.vol_env,
                            EnvKind::Pan => &ins.pan_env,
                        };
                        if idx < active.points.len() {
                            let lo = if idx == 0 {
                                0
                            } else {
                                active.points[idx - 1].0
                            };
                            let hi = if idx + 1 >= active.points.len() {
                                ticks as u16
                            } else {
                                active.points[idx + 1].0
                            };
                            let nx = (tx.clamp(0, ticks) as u16).clamp(lo, hi.max(lo));
                            let np = (nx, val.clamp(0, 64) as u16);
                            (active.points[idx] != np).then_some(np)
                        } else {
                            None
                        }
                    });
                    if let Some(np) = new_point {
                        let before = if !self.drag_undo_pushed {
                            Some(eng.module.clone())
                        } else {
                            None
                        };
                        if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                            let env = match kind {
                                EnvKind::Vol => &mut ins.vol_env,
                                EnvKind::Pan => &mut ins.pan_env,
                            };
                            if idx < env.points.len() {
                                env.points[idx] = np;
                                eng.module.modified = true;
                            }
                        }
                        drop(eng);
                        if let Some(before) = before {
                            self.record_module_undo_labeled(before, "drag envelope point");
                            self.drag_undo_pushed = true;
                        }
                    } else {
                        drop(eng);
                    }
                }
                _ => {}
            }
        }
        if released {
            self.drag = DragState::None;
            self.drag_undo_pushed = false;
        }
    }

    fn handle_sample_mouse(&mut self, x: i32, y: i32, down: bool, clicked: bool, released: bool) {
        let ins_idx = (self.selected_instrument - 1) as usize;
        let smp_idx = self.selected_sample;
        let in_wave = click_in(x, y, WAVE_X, WAVE_Y, WAVE_W, WAVE_H);
        let len = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.module
                .instruments
                .get(ins_idx)
                .and_then(|i| i.samples.get(smp_idx))
                .map(|s| s.data.len())
                .unwrap_or(0)
        };
        if len == 0 {
            if released {
                self.drag = DragState::None;
            }
            return;
        }
        let in_loop_lane = y >= WAVE_Y && y < WAVE_Y + WAVE_LOOP_LANE_H;
        let in_body = y >= WAVE_BODY_Y && y < WAVE_Y + WAVE_H;

        if clicked && in_wave {
            let idx = px_to_sample(x, WAVE_X, WAVE_W, len);
            if in_loop_lane {
                self.drag = DragState::WaveLoop { anchor: idx };
                self.drag_undo_pushed = false;
            } else if in_body {
                let idx = idx.min(len - 1);
                self.drag = DragState::WaveSelect { anchor: idx };
                self.wave_sel = Some((idx, idx + 1));
            }
            return;
        }
        if down {
            let cur = px_to_sample(x, WAVE_X, WAVE_W, len);
            match self.drag {
                DragState::WaveSelect { anchor } => {
                    let c = cur.min(len - 1);
                    let (a, b) = if anchor <= c {
                        (anchor, c + 1)
                    } else {
                        (c, anchor + 1)
                    };
                    self.wave_sel = Some((a.min(len), b.min(len)));
                }
                DragState::WaveLoop { anchor } => {
                    let c = cur.min(len);
                    let (a, b) = if anchor <= c {
                        (anchor, c)
                    } else {
                        (c, anchor)
                    };
                    if b > a {
                        let start = a.min(len);
                        let end = b.min(len);
                        if end >= start + 2 {
                            let __engine_arc = Arc::clone(&self.engine);
                            let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
                            let new_loop = (start as u32, (end - start) as u32);
                            let changed = eng
                                .module
                                .instruments
                                .get(ins_idx)
                                .and_then(|ins| ins.samples.get(smp_idx))
                                .map(|s| {
                                    s.loop_type != LoopType::Forward
                                        || (s.loop_start, s.loop_length) != new_loop
                                })
                                .unwrap_or(false);
                            if changed {
                                let before = if !self.drag_undo_pushed {
                                    Some(eng.module.clone())
                                } else {
                                    None
                                };
                                if let Some(ins) = eng.module.instruments.get_mut(ins_idx) {
                                    if let Some(s) = ins.samples.get_mut(smp_idx) {
                                        s.loop_start = new_loop.0;
                                        s.loop_length = new_loop.1;
                                        s.loop_type = LoopType::Forward;
                                        eng.module.modified = true;
                                    }
                                }
                                drop(eng);
                                if let Some(before) = before {
                                    self.record_module_undo_labeled(before, "drag sample loop");
                                    self.drag_undo_pushed = true;
                                }
                            } else {
                                drop(eng);
                            }
                        }
                    }
                }
                DragState::None | DragState::EnvPoint { .. } => {}
            }
        }
        if released {
            if let DragState::WaveSelect { .. } = self.drag {
                if let Some((a, b)) = self.wave_sel {
                    if b <= a + 1 {
                        self.wave_sel = None;
                    }
                }
            }
            self.drag = DragState::None;
            self.drag_undo_pushed = false;
        }
    }
}

pub const FILE_VISIBLE_ROWS: usize = 20;

pub fn file_scroll_into_view(state: &mut FileState) {
    if state.selected < state.scroll {
        state.scroll = state.selected;
    } else if state.selected >= state.scroll + FILE_VISIBLE_ROWS {
        state.scroll = state.selected + 1 - FILE_VISIBLE_ROWS;
    }
    let max_scroll = state.entries.len().saturating_sub(FILE_VISIBLE_ROWS);
    state.scroll = state.scroll.min(max_scroll);
}

/// Convert a MIDI note number (C-1 = 24? standard: middle C = 60 = C-4) to
/// LoomTrak's XM note byte (1 = C-0 .. 96 = B-7). MIDI 60 -> 49 (C-4).
fn midi_note_to_xm(note: u8) -> Option<u8> {
    if (12..=107).contains(&note) {
        Some(note - 11)
    } else {
        None
    }
}

pub fn click_in(x: i32, y: i32, rx: i32, ry: i32, rw: i32, rh: i32) -> bool {
    rect_contains(rx, ry, rw, rh, x, y)
}

/// Find the nearest envelope point in either envelope within 6 pixels using
/// the shared graph tick range. Active-envelope points win ties.
fn nearest_env_point(
    ins: &Instrument,
    ticks: i32,
    x: i32,
    y: i32,
    active: EnvKind,
) -> Option<(EnvKind, usize, i32)> {
    let mut best: Option<(EnvKind, usize, i32)> = None;
    for (kind, env) in [(EnvKind::Vol, &ins.vol_env), (EnvKind::Pan, &ins.pan_env)] {
        for (i, &(px_tick, pval)) in env.points.iter().enumerate() {
            let (px, py) = env_point_px(
                ticks,
                INS_GRAPH_X,
                INS_GRAPH_Y,
                INS_GRAPH_W,
                INS_GRAPH_H,
                px_tick as i32,
                pval as i32,
            );
            let dist = (px - x).abs().max((py - y).abs());
            if dist <= 6 {
                let score = dist + if kind == active { 0 } else { 2 };
                if best.map(|(_, _, b)| score < b).unwrap_or(true) {
                    best = Some((kind, i, score));
                }
            }
        }
    }
    best
}

fn pattern_grid_row_at(
    view_top: i32,
    scroll_offset_px: i32,
    rows: usize,
    py: i32,
) -> Option<usize> {
    if py < PAT_ROWS_Y || py >= PAT_ROWS_Y + PAT_ROW_H * PAT_VISIBLE_ROWS as i32 {
        return None;
    }
    let rel_y = (py - PAT_ROWS_Y) + scroll_offset_px.clamp(0, PAT_ROW_H - 1);
    let row_i = view_top + (rel_y / PAT_ROW_H) as i32;
    if row_i < 0 || row_i >= rows as i32 {
        return None;
    }
    Some(row_i as usize)
}

fn pattern_grid_cell(
    view_top: i32,
    scroll_offset_px: i32,
    lanes: &[PatternLane],
    scroll_lane: usize,
    rows: usize,
    channels: usize,
    px: i32,
    py: i32,
) -> Option<(usize, usize, i32)> {
    if px < PAT_GUTTER
        || py < PAT_ROWS_Y
        || px >= PAT_GUTTER + PAT_CELL_W * PAT_VISIBLE_CHANNELS as i32
        || py >= PAT_ROWS_Y + PAT_ROW_H * PAT_VISIBLE_ROWS as i32
    {
        return None;
    }
    let rel_x = px - PAT_GUTTER;
    let ch_off = (rel_x / PAT_CELL_W) as usize;
    let col = ((rel_x % PAT_CELL_W) / 8).clamp(0, PAT_COLS - 1);
    let ch = match lanes.get(scroll_lane + ch_off).copied()? {
        PatternLane::Channel(ch) if ch < channels => ch,
        _ => return None,
    };
    let row = pattern_grid_row_at(view_top, scroll_offset_px, rows, py)?;
    Some((row, ch, col))
}

fn step_visible_channel(visible: &[usize], cur: usize, dir: i32) -> usize {
    if visible.is_empty() {
        return cur;
    }
    if let Some(pos) = visible.iter().position(|&c| c == cur) {
        let n = visible.len() as i32;
        return visible[(pos as i32 + dir).rem_euclid(n) as usize];
    }
    if dir > 0 {
        visible
            .iter()
            .copied()
            .find(|&c| c > cur)
            .unwrap_or(visible[0])
    } else {
        visible
            .iter()
            .rev()
            .copied()
            .find(|&c| c < cur)
            .unwrap_or_else(|| *visible.last().unwrap())
    }
}

/// Convert a fader click x-coordinate into a 0..=max percentage value.
fn gain_from_bar_x(x: i32, bar_x: i32, bar_w: i32, max: u8) -> u8 {
    let span = (bar_w - 1).max(1) as f32;
    let rel = (x - bar_x).clamp(0, span as i32) as f32 / span;
    (rel * max as f32).round().clamp(0.0, max as f32) as u8
}
