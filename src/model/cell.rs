//! Tracker cells, note/effect constants and effect-code helpers.

// XM effect numbers (stored in [`Cell::effect`]).
pub const FX_ARPEGGIO: u8 = 0x00;
pub const FX_PORTA_UP: u8 = 0x01;
pub const FX_PORTA_DOWN: u8 = 0x02;
pub const FX_TONE_PORTA: u8 = 0x03;
pub const FX_VIBRATO: u8 = 0x04;
pub const FX_TONE_PORTA_VOL_SLIDE: u8 = 0x05;
pub const FX_VIBRATO_VOL_SLIDE: u8 = 0x06;
pub const FX_TREMOLO: u8 = 0x07;
pub const FX_SET_PANNING: u8 = 0x08;
pub const FX_SAMPLE_OFFSET: u8 = 0x09;
pub const FX_VOLUME_SLIDE: u8 = 0x0A;
pub const FX_POSITION_JUMP: u8 = 0x0B;
pub const FX_SET_VOLUME: u8 = 0x0C;
pub const FX_PATTERN_BREAK: u8 = 0x0D;
pub const FX_EXTENDED: u8 = 0x0E;
pub const FX_SET_SPEED: u8 = 0x0F;
pub const FX_SET_GLOBAL_VOLUME: u8 = 0x10;
pub const FX_GLOBAL_VOLUME_SLIDE: u8 = 0x11;
pub const FX_KEY_OFF: u8 = 0x14;
pub const FX_SET_ENVELOPE_POS: u8 = 0x15;
pub const FX_PANNING_SLIDE: u8 = 0x19;
pub const FX_MULTI_RETRIG: u8 = 0x1B;
pub const FX_TREMOR: u8 = 0x1D;
pub const FX_EXTRA_FINE_PORTA: u8 = 0x21;
/// LoomTrak `.loomtrak`-only SID automation: set the live SID voice pulse
/// width to `param` percent (0xFF clears the override). Not an XM effect.
pub const FX_SID_PW: u8 = 0x22;
/// LoomTrak `.loomtrak`-only SID automation: set filter cutoff to `param * 8`
/// (0..=2032; 0xFF clears the override). Not an XM effect.
pub const FX_SID_CUTOFF: u8 = 0x23;

/// The effect letter FT2 shows for an XM effect number.
pub fn effect_to_char(effect: u8) -> char {
    match effect {
        0..=9 => (b'0' + effect) as char,
        0x0A => 'A',
        0x0B => 'B',
        0x0C => 'C',
        0x0D => 'D',
        0x0E => 'E',
        0x0F => 'F',
        0x10 => 'G',
        0x11 => 'H',
        0x12 => 'I',
        0x13 => 'J',
        0x14 => 'K',
        0x15 => 'L',
        0x16 => 'M',
        0x17 => 'N',
        0x18 => 'O',
        0x19 => 'P',
        0x1A => 'Q',
        0x1B => 'R',
        0x1C => 'S',
        0x1D => 'T',
        0x1E => 'U',
        0x1F => 'V',
        0x20 => 'W',
        0x21 => 'X',
        0x22 => 'Y',
        0x23 => 'Z',
        _ => '?',
    }
}

/// Parse the letter shown in the pattern effect column.
///
/// Note that FT2's XM effect numbers are not a plain hex run: I/J/M/N/O/Q/S/U/V/W
/// are unused in XM files, while K/L/P/R/T/X are the commands at 0x14/15/19/1B/1D/21.
pub fn effect_from_char(c: char) -> Option<u8> {
    let c = c.to_ascii_uppercase();
    match c {
        '0'..='9' => Some(c as u8 - b'0'),
        'A' => Some(0x0A),
        'B' => Some(0x0B),
        'C' => Some(0x0C),
        'D' => Some(0x0D),
        'E' => Some(0x0E),
        'F' => Some(0x0F),
        'G' => Some(0x10),
        'H' => Some(0x11),
        'K' => Some(0x14),
        'L' => Some(0x15),
        'P' => Some(0x19),
        'R' => Some(0x1B),
        'T' => Some(0x1D),
        'X' => Some(0x21),
        'Y' => Some(0x22),
        'Z' => Some(0x23),
        _ => None,
    }
}

/// A single pattern cell. Uses the XM field encodings directly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    /// 0 = empty, 1..=96 = C-0..B-7, 97 = key off.
    pub note: u8,
    /// 0 = empty, 1..=128 = instrument number.
    pub instrument: u8,
    /// XM volume-column byte (0x10..=0x50 set volume, 0x60.. groups, 0 = empty).
    pub volume: u8,
    /// XM effect number (0..=0x23, including LoomTrak SID 0x22/0x23).
    /// 0 with param 0 means no effect.
    pub effect: u8,
    /// Effect parameter byte.
    pub param: u8,
    /// Hidden SID-import automation: exact 16-bit SID oscillator frequency
    /// register for this row/voice (0 = follow the tracker note).
    pub sid_freq: u16,
    /// Hidden SID-import automation: exact 12-bit SID pulse-width register
    /// for this row/voice (0 = follow the instrument patch / Yxx effects).
    pub sid_pw: u16,
    /// Hidden SID-import automation: exact 16-bit modulator oscillator
    /// frequency register for ring-modulated/synced voices (0 = derive from
    /// the instrument patch's Mod Pitch).
    pub sid_mod_freq: u16,
    /// Hidden SID-import automation: captured attack/decay register byte
    /// (`None` = use the instrument patch). Preserves mid-note ADSR writes and
    /// the player's release-tail cutoff after gate-off.
    pub sid_ad: Option<u8>,
    /// Hidden SID-import automation: captured sustain/release register byte
    /// (`None` = use the instrument patch).
    pub sid_sr: Option<u8>,
    /// Hidden SID-import automation: captured CONTROL register bits with the
    /// gate bit cleared (waveform/sync/ring/test; `None` = use the patch).
    pub sid_ctrl: Option<u8>,
}

impl Cell {
    /// Visible tracker cell content (hidden SID-import automation does not
    /// make a cell count as non-empty in the editor/XM export).
    pub fn is_empty(&self) -> bool {
        self.note == 0
            && self.instrument == 0
            && self.volume == 0
            && self.effect == 0
            && self.param == 0
    }

    pub fn has_sid_automation(&self) -> bool {
        self.sid_freq != 0
            || self.sid_pw != 0
            || self.sid_mod_freq != 0
            || self.sid_ad.is_some()
            || self.sid_sr.is_some()
            || self.sid_ctrl.is_some()
    }

    /// Remove hidden SID-import automation (called when a cell is edited by
    /// hand so the visible edit takes full effect).
    pub fn clear_sid_automation(&mut self) {
        self.sid_freq = 0;
        self.sid_pw = 0;
        self.sid_mod_freq = 0;
        self.sid_ad = None;
        self.sid_sr = None;
        self.sid_ctrl = None;
    }

    pub fn clear(&mut self) {
        *self = Cell::default();
    }

    pub fn has_effect(&self) -> bool {
        self.effect != 0 || self.param != 0
    }

    /// Decoded text for the volume column (always 2 characters).
    ///
    /// * `0x10..=0x50` -> two hex digits of the physical volume (00..40)
    /// * `0x60..` groups -> command letter + hex nibble (e.g. `D1`, `P8`)
    pub fn volume_label(&self) -> [char; 2] {
        let v = self.volume;
        match v {
            0 => ['.', '.'],
            0x10..=0x50 => {
                let vol = v - 0x10;
                [hex_digit(vol >> 4), hex_digit(vol & 0xF)]
            }
            0x60..=0x6F => ['D', hex_digit(v & 0xF)],
            0x70..=0x7F => ['U', hex_digit(v & 0xF)],
            0x80..=0x8F => ['F', hex_digit(v & 0xF)],
            0x90..=0x9F => ['G', hex_digit(v & 0xF)],
            0xA0..=0xAF => ['S', hex_digit(v & 0xF)],
            0xB0..=0xBF => ['W', hex_digit(v & 0xF)],
            0xC0..=0xCF => ['P', hex_digit(v & 0xF)],
            0xD0..=0xDF => ['L', hex_digit(v & 0xF)],
            0xE0..=0xEF => ['R', hex_digit(v & 0xF)],
            0xF0..=0xFF => ['T', hex_digit(v & 0xF)],
            _ => ['?', '?'],
        }
    }

    /// Text for effect + parameter: effect letter followed by two hex digits.
    pub fn effect_label(&self) -> [char; 3] {
        if !self.has_effect() {
            [' ', '.', '.']
        } else {
            [
                effect_to_char(self.effect),
                hex_digit(self.param >> 4),
                hex_digit(self.param & 0xF),
            ]
        }
    }

    /// Instrument text: two hex digits, or `..` when empty.
    pub fn instrument_label(&self) -> [char; 2] {
        if self.instrument == 0 {
            ['.', '.']
        } else if self.instrument <= 0x7F {
            [
                hex_digit(self.instrument >> 4),
                hex_digit(self.instrument & 0xF),
            ]
        } else {
            ['8', '0']
        }
    }

    /// Volume-column command letter (upper case) for editing.
    pub fn volume_command(&self) -> Option<char> {
        match self.volume {
            0x10..=0x50 => Some('V'),
            0x60..=0x6F => Some('D'),
            0x70..=0x7F => Some('U'),
            0x80..=0x8F => Some('F'),
            0x90..=0x9F => Some('G'),
            0xA0..=0xAF => Some('S'),
            0xB0..=0xBF => Some('W'),
            0xC0..=0xCF => Some('P'),
            0xD0..=0xDF => Some('L'),
            0xE0..=0xEF => Some('R'),
            0xF0..=0xFF => Some('T'),
            _ => None,
        }
    }
}

pub fn hex_digit(v: u8) -> char {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    DIGITS[(v & 0xF) as usize] as char
}

pub fn parse_hex_digit(c: char) -> Option<u8> {
    match c {
        '0'..='9' => Some(c as u8 - b'0'),
        'a'..='f' => Some(c as u8 - b'a' + 10),
        'A'..='F' => Some(c as u8 - b'A' + 10),
        _ => None,
    }
}
