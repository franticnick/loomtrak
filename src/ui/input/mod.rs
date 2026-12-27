//! Keyboard and mouse handling for the tracker interface.

use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use minifb::Key;

use crate::engine::{
    PlayMode, MAX_CHANNEL_PAN, MAX_CHANNEL_VOLUME, MAX_CHANNEL_WIDTH, MAX_MASTER_VOLUME,
};
use crate::midi::{MidiEvent, MidiInputEvent, MidiPortKind, StampedMidiEvent};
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
    /// Route layout-aware Unicode text committed by `minifb::InputCallback`
    /// into active text-entry dialogs (`Prompt` and `File` filename box).
    /// Non-dialog key handling stays strictly on physical `Key` events so
    /// piano entry and shortcuts are unaffected by keyboard layout.
    pub fn handle_text_chars(&mut self, chars: &[char]) {
        for &c in chars {
            if c.is_control() {
                continue;
            }
            match self.dialog.as_mut() {
                Some(Dialog::Prompt { value, max_len, .. }) => {
                    if value.chars().count() < *max_len {
                        value.push(c);
                    }
                }
                Some(Dialog::File(state)) if state.location_focus => {
                    if state.location.chars().count() < 256 {
                        state.location_insert(c);
                        state.error = None;
                    }
                }
                Some(Dialog::File(state))
                    if state.filename_focus && state.filename.chars().count() < 64 =>
                {
                    state.filename_insert(c);
                    state.error = None;
                }
                Some(Dialog::AiAssist) => {
                    self.ai_text_push(c);
                }
                _ => {}
            }
        }
    }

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
        self.preview_cursor = None;
        self.preview_scrub_active = false;
        self.preview_note = None;
        self.midi_preview_owned = false;
        self.midi_active_note = None;
    }

    /// Drain pending MIDI input events; call once per UI frame. Returns `true`
    /// when at least one event was processed.
    pub fn poll_midi(&mut self, rx: &Receiver<StampedMidiEvent>) -> bool {
        let mut any = false;
        while let Ok(stamped) = rx.try_recv() {
            any = true;
            self.handle_midi_input_event_at(stamped.input, Some(stamped.received));
        }
        any
    }

    /// Apply a MIDI input event that arrived just now.
    pub fn handle_midi_input_event(&mut self, input: MidiInputEvent) {
        self.handle_midi_input_event_at(input, None);
    }

    /// Apply a real MIDI input event with its source port classification.
    /// `received` is when the input thread saw it; recording moves the note
    /// back by the time since then.
    pub fn handle_midi_input_event_at(&mut self, input: MidiInputEvent, received: Option<Instant>) {
        if self.context_help.is_some() {
            self.drop_midi_key_if_released(input.event);
            return;
        }
        if matches!(self.dialog, Some(Dialog::SoundLab(_))) {
            self.handle_sound_lab_midi_event(input.event);
            return;
        }
        if self.handle_midi_mapping(input.event) {
            return;
        }
        if self.dialog.is_some() {
            self.drop_midi_key_if_released(input.event);
            return;
        }
        if input.port != MidiPortKind::Generic && self.handle_launchkey_event(input.event) {
            return;
        }
        self.handle_midi_event_at(input.event, received);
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

    /// Apply one MIDI input event that arrived just now (note preview,
    /// pattern entry, sustain pedal).
    pub fn handle_midi_event(&mut self, event: MidiEvent) {
        self.handle_midi_event_at(event, None);
    }

    /// Apply one MIDI input event, delivered at `received` for recording.
    pub fn handle_midi_event_at(&mut self, event: MidiEvent, received: Option<Instant>) {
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
                    self.midi_note_off_at(note, received);
                } else {
                    self.midi_note_on_at(note, received);
                }
            }
            MidiEvent::NoteOff { channel: _, note } => self.midi_note_off_at(note, received),
            MidiEvent::ControlChange {
                channel: _,
                controller,
                value,
            } => match controller {
                64 => self.midi_set_sustain_at(value >= 64, received),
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
                0xFC if self.lock().playing => {
                    self.execute_action(Action::Stop);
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
                self.launchkey_pad_mode == 9
                    && channel == 0
                    && ((64..=71).contains(&note) || (80..=87).contains(&note))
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
            } if matches!(controller, 120 | 123) && value > 0 => {
                self.midi_keys_down.clear();
                self.midi_active_note = None;
                self.sound_lab_stop_preview();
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
}

mod dialog_keys;
mod global_keys;
mod grid_mouse;
mod instrument_mouse;
mod midi_preview;
mod mouse;
mod pattern_keys;
mod pattern_mouse;
mod screen_keys;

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
    let row_i = view_top + (rel_y / PAT_ROW_H);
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
