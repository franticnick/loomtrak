//! Core tracker data model: modules, patterns, cells, instruments and samples.
//!
//! The representation mirrors the XM file format closely so that loading and
//! saving is lossless for the features FastTracker II supports. Sample data is
//! held as mono or interleaved stereo `f32` in the range [-1.0, 1.0].

use std::path::PathBuf;
use std::sync::Arc;

pub const MAX_CHANNELS: usize = 32;
pub const MAX_PATTERNS: usize = 256;
pub const MAX_ORDERS: usize = 256;
pub const MAX_INSTRUMENTS: usize = 128;
pub const MAX_CHANNEL_GROUPS: usize = 32;
pub const MAX_INSTRUMENT_GROUPS: usize = 32;
pub const MAX_GROUP_NAME_CHARS: usize = 20;
/// Fixed number of shared FX send buses (0 = Delay, 1 = Reverb).
pub const MAX_SEND_BUSES: usize = 2;
/// Fixed number of assignable macro controls.
pub const MAX_MACROS: usize = 8;
/// Automatable per-channel parameters.
pub const MAX_AUTOMATION_LANES: usize = 64;
pub const MAX_AUTOMATION_POINTS: usize = 256;
/// Maximum stored MIDI CC -> parameter mappings per song.
pub const MAX_MIDI_MAPPINGS: usize = 64;
/// `ChannelDucking::source` value meaning "no sidechain source".
pub const DUCK_OFF: u8 = 0xFF;
/// Default channel low-pass filter cutoff (100 = fully open / bypass).
pub const DEFAULT_CHANNEL_FILTER: u8 = 100;
/// Default sidechain release time in milliseconds.
pub const DEFAULT_DUCK_RELEASE_MS: u16 = 150;
pub const MAX_ENVELOPE_POINTS: usize = 12;
pub const MAX_SAMPLES_PER_INSTRUMENT: usize = 16;
pub const DEFAULT_ROWS: usize = 64;
pub const MAX_ROWS: usize = 1024;
pub const MIN_BPM: u16 = 32;
pub const MAX_BPM: u16 = 255;
pub const MAX_SPEED: u16 = 31;

/// XM pattern note value for "note off" / key off.
pub const NOTE_OFF: u8 = 97;
/// Default note written by GRID steps (C-4).
pub const DEFAULT_GRID_NOTE: u8 = 49;
/// Maximum sample frames written by XM/MOD exports (FT2's 16-bit sample
/// limit). LoomTrak's internal samples and `.loomtrak` projects are not
/// limited; only these legacy formats truncate on export.
pub const EXPORT_MAX_SAMPLE_FRAMES: usize = 65535 * 2;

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

/// Scale intervals (semitones above the root) offered by Jam, Pattern, Song,
/// and the GRID note/scale picker. Indices `0..=5` are preserved for backward
/// compatibility with existing `.loomtrak` projects.
pub const JAM_SCALES: [(&str, &[i32]); 16] = [
    ("CHROMATIC", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
    ("MINOR", &[0, 2, 3, 5, 7, 8, 10]),
    ("MAJOR", &[0, 2, 4, 5, 7, 9, 11]),
    ("DORIAN", &[0, 2, 3, 5, 7, 9, 10]),
    ("PENTA MIN", &[0, 3, 5, 7, 10]),
    ("PENTA MAJ", &[0, 2, 4, 7, 9]),
    ("PHRYGIAN", &[0, 1, 3, 5, 7, 8, 10]),
    ("LYDIAN", &[0, 2, 4, 6, 7, 9, 11]),
    ("MIXOLYDIAN", &[0, 2, 4, 5, 7, 9, 10]),
    ("LOCRIAN", &[0, 1, 3, 5, 6, 8, 10]),
    ("HARM MIN", &[0, 2, 3, 5, 7, 8, 11]),
    ("MEL MIN", &[0, 2, 3, 5, 7, 9, 11]),
    ("BLUES", &[0, 3, 5, 6, 7, 10]),
    ("HIRAJOSHI", &[0, 2, 3, 7, 8]),
    ("WHOLE TONE", &[0, 2, 4, 6, 8, 10]),
    ("DIMINISHED", &[0, 2, 3, 5, 6, 8, 9, 11]),
];
pub const JAM_ROOT_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
/// Compact scale labels for tight UI buttons.
pub const JAM_SCALE_SHORT: [&str; 16] = [
    "CHR", "MIN", "MAJ", "DOR", "P-MIN", "P-MAJ", "PHR", "LYD", "MIX", "LOC", "H-MIN", "M-MIN",
    "BLUES", "HIRA", "WHOLE", "DIM",
];

pub const MAX_CUSTOM_SCALES: usize = 16;
pub const MAX_SCALE_NAME_CHARS: usize = 12;

/// User-defined musical scale stored in `.loomtrak` projects (`CSCL` chunk).
/// `mask` bit `i` (0..=11) enables semitone `i` above the root; bit 0 (root) is
/// always kept set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomScale {
    pub name: String,
    pub mask: u16,
}

impl CustomScale {
    pub fn from_intervals(name: impl Into<String>, intervals: &[i32]) -> Self {
        Self {
            name: name.into(),
            mask: mask_from_intervals(intervals),
        }
        .sanitized()
    }

    pub fn sanitized(mut self) -> Self {
        self.name = self
            .name
            .trim()
            .chars()
            .take(MAX_SCALE_NAME_CHARS)
            .collect::<String>();
        if self.name.is_empty() {
            self.name = "CUSTOM".to_string();
        }
        self.mask = (self.mask & 0x0FFF) | 1;
        self
    }

    pub fn has_semitone(&self, semi: u8) -> bool {
        semi < 12 && (self.mask & (1u16 << semi)) != 0
    }

    pub fn toggle_semitone(&mut self, semi: u8) {
        if semi == 0 || semi >= 12 {
            self.mask |= 1;
            return;
        }
        self.mask ^= 1u16 << semi;
        self.mask = (self.mask & 0x0FFF) | 1;
    }

    pub fn note_count(&self) -> usize {
        (self.mask & 0x0FFF).count_ones() as usize
    }

    pub fn intervals(&self) -> Vec<i32> {
        mask_to_intervals(self.mask)
    }

    pub fn short_name(&self) -> String {
        let s: String = self
            .name
            .chars()
            .filter(|c| !c.is_whitespace())
            .take(5)
            .collect();
        if s.is_empty() {
            "CUST".to_string()
        } else {
            s.to_ascii_uppercase()
        }
    }
}

pub fn mask_from_intervals(intervals: &[i32]) -> u16 {
    let mut mask = 1u16;
    for &iv in intervals {
        let pc = iv.rem_euclid(12) as u8;
        mask |= 1u16 << pc;
    }
    mask
}

pub fn mask_to_intervals(mask: u16) -> Vec<i32> {
    let m = (mask & 0x0FFF) | 1;
    (0..12).filter(|&i| (m & (1u16 << i)) != 0).collect()
}

/// Snap an XM note byte (1..=96) to the nearest note of a scale described by
/// semitone bitmask `mask` rooted at `root` (0 = C). Ties prefer the lower note.
pub fn snap_note_to_mask(note: u8, root: u8, mask: u16) -> u8 {
    if note == 0 || note >= NOTE_OFF {
        return note;
    }
    let m = (mask & 0x0FFF) | 1;
    if m == 0x0FFF {
        return note;
    }
    let pc = (note as i32 - 1).rem_euclid(12);
    let root = (root % 12) as i32;
    for d in 0..=6 {
        let deltas: &[i32] = if d == 0 { &[0] } else { &[-d, d] };
        for &delta in deltas {
            let npc = (pc + delta).rem_euclid(12);
            let rel = (npc - root).rem_euclid(12) as u8;
            if (m & (1u16 << rel)) != 0 {
                let new_note = note as i32 + delta;
                if (1..=96).contains(&new_note) {
                    return new_note as u8;
                }
            }
        }
    }
    note
}

/// Notes (1..=96) of a semitone-mask scale in the two octaves starting at C-`octave`.
pub fn scale_notes_in_two_octaves_mask(root: u8, mask: u16, octave: u8) -> Vec<u8> {
    let octave = octave.min(6);
    let start = 1 + octave as i32 * 12;
    let end = (start + 24).min(97);
    let m = (mask & 0x0FFF) | 1;
    let root = (root % 12) as i32;
    (start..end)
        .filter_map(|n| {
            let pc = (n - 1).rem_euclid(12);
            let rel = (pc - root).rem_euclid(12) as u8;
            ((m & (1u16 << rel)) != 0).then_some(n as u8)
        })
        .collect()
}

/// Check whether a note byte belongs to a semitone-mask scale rooted at `root`.
pub fn note_in_scale_mask(note: u8, root: u8, mask: u16) -> bool {
    if note == 0 || note >= NOTE_OFF {
        return false;
    }
    let m = (mask & 0x0FFF) | 1;
    let pc = (note as i32 - 1).rem_euclid(12);
    let root = (root % 12) as i32;
    let rel = (pc - root).rem_euclid(12) as u8;
    (m & (1u16 << rel)) != 0
}

/// Move an XM note byte (1..=96) by `steps` scale degrees in the direction of
/// the sign: positive steps up to the next scale note, negative down to the
/// previous one. A note already outside the scale snaps to the first scale note
/// in that direction. Returns `None` when the move would leave 1..=96.
pub fn transpose_note_in_scale_mask(note: u8, steps: i32, root: u8, mask: u16) -> Option<u8> {
    if !(1..=96).contains(&note) {
        return None;
    }
    if steps == 0 {
        return Some(note);
    }
    let dir = steps.signum();
    let mut cur = note as i32;
    for _ in 0..steps.abs() {
        let mut next = cur + dir;
        loop {
            if !(1..=96).contains(&next) {
                return None;
            }
            if note_in_scale_mask(next as u8, root, mask) {
                break;
            }
            next += dir;
        }
        cur = next;
    }
    Some(cur as u8)
}

/// Snap an XM note byte (1..=96) to the nearest note of a built-in scale rooted at
/// `root` (0 = C). Ties prefer the lower note; out-of-range notes are skipped.
pub fn snap_note_to_scale(note: u8, root: u8, scale_idx: usize) -> u8 {
    let (_, intervals) = JAM_SCALES[scale_idx % JAM_SCALES.len()];
    snap_note_to_mask(note, root, mask_from_intervals(intervals))
}

/// Notes (1..=96) of a built-in scale in the two octaves starting at C-`octave`.
/// The octave is clamped so the range stays inside the XM note range.
pub fn scale_notes_in_two_octaves(root: u8, scale_idx: usize, octave: u8) -> Vec<u8> {
    let (_, intervals) = JAM_SCALES[scale_idx % JAM_SCALES.len()];
    scale_notes_in_two_octaves_mask(root, mask_from_intervals(intervals), octave)
}

/// Check whether a note byte belongs to a built-in scale rooted at `root`.
pub fn note_in_scale(note: u8, root: u8, scale_idx: usize) -> bool {
    let (_, intervals) = JAM_SCALES[scale_idx % JAM_SCALES.len()];
    note_in_scale_mask(note, root, mask_from_intervals(intervals))
}

/// Render a pattern note byte (`0` = empty, `1..=96` = C-0..B-7, `97` = off).
pub fn note_to_string(note: u8) -> String {
    match note {
        0 => "...".to_string(),
        NOTE_OFF => "OFF".to_string(),
        1..=96 => {
            let n = note - 1;
            let names = ['C', 'C', 'D', 'D', 'E', 'F', 'F', 'G', 'G', 'A', 'A', 'B'];
            let sharps = [
                false, true, false, true, false, false, true, false, true, false, true, false,
            ];
            let semi = (n % 12) as usize;
            let octave = n / 12;
            if sharps[semi] {
                format!("{}-{}", names[semi], octave).replace('-', "#")
            } else {
                format!("{}-{}", names[semi], octave)
            }
        }
        _ => "???".to_string(),
    }
}

/// Text label for the note column, always exactly three characters.
pub fn note_label(note: u8) -> [char; 3] {
    let s = note_to_string(note);
    let mut out = [' '; 3];
    for (i, c) in s.chars().take(3).enumerate() {
        out[i] = c;
    }
    out
}

/// Convert an internal XM note (0 = C-0 ... 95 = B-7) to its MIDI-style and
/// frequency information; returns the semitone index relative to C-4 (=0).
pub fn note_semitone_offset(note: u8) -> i32 {
    if note == 0 || note > 96 {
        0
    } else {
        note as i32 - 1 - 48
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

/// Sample rate XM's C-4 plays at with relative note 0 and finetune 0.
pub const BASE_SAMPLE_RATE: u32 = 8363;

/// Convert a sample's playback rate for the middle C (S3M C2Spd, IT C5Speed,
/// an imported audio file's sample rate) into an XM relative note and finetune
/// (128 finetune units per semitone), so the sample keeps its original pitch.
pub fn rate_to_relnote(hz: u32) -> (i8, i8) {
    let hz = if hz == 0 { BASE_SAMPLE_RATE } else { hz };
    let semis = 12.0 * (hz as f64 / BASE_SAMPLE_RATE as f64).log2();
    let rel = semis.round();
    let fine = ((semis - rel) * 128.0).round().clamp(-128.0, 127.0);
    (rel.clamp(-96.0, 95.0) as i8, fine as i8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LoopType {
    #[default]
    None,
    Forward,
    PingPong,
}

impl LoopType {
    pub fn label(&self) -> &'static str {
        match self {
            LoopType::None => "OFF",
            LoopType::Forward => "FWD",
            LoopType::PingPong => "PING",
        }
    }
}

/// Backing storage for sample PCM.
///
/// [`Storage::InterleavedStereo`] holds frames as `[L, R, L, R, ...]`.
#[derive(Clone, Debug)]
pub enum Storage {
    /// Mono frames in [-1.0, 1.0].
    Mono(Arc<[f32]>),
    /// Interleaved stereo frames `[L, R, ...]` in [-1.0, 1.0].
    InterleavedStereo(Arc<[f32]>),
}

/// Sample PCM shared between module snapshots (undo history, the UI's render
/// shadow, offline renders) so cloning a [`Module`] never copies audio data.
/// Mutating a buffer that is still shared elsewhere copies it first
/// (copy-on-write), so a snapshot always keeps the audio it was taken with.
#[derive(Clone, Debug)]
pub struct Pcm(Storage);

impl Default for Pcm {
    fn default() -> Self {
        Pcm(Storage::Mono(Arc::from(Vec::new().into_boxed_slice())))
    }
}

impl Pcm {
    pub fn from_vec(data: Vec<f32>) -> Self {
        Pcm(Storage::Mono(Arc::from(data)))
    }

    /// Build interleaved stereo PCM; an odd trailing float is dropped.
    pub fn from_interleaved_stereo(mut data: Vec<f32>) -> Self {
        if data.len() % 2 != 0 {
            data.pop();
        }
        Pcm(Storage::InterleavedStereo(Arc::from(data)))
    }

    #[inline]
    pub fn storage(&self) -> &Storage {
        &self.0
    }

    #[inline]
    pub fn is_stereo(&self) -> bool {
        matches!(self.0, Storage::InterleavedStereo(_))
    }

    #[inline]
    pub fn is_mono(&self) -> bool {
        !self.is_stereo()
    }

    #[inline]
    pub fn channels(&self) -> usize {
        if self.is_stereo() {
            2
        } else {
            1
        }
    }

    /// Number of sample frames (stereo frames hold two floats).
    #[inline]
    pub fn frames(&self) -> usize {
        match &self.0 {
            Storage::Mono(a) => a.len(),
            Storage::InterleavedStereo(a) => a.len() / 2,
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.frames() == 0
    }

    #[inline]
    fn arc(&self) -> &Arc<[f32]> {
        match &self.0 {
            Storage::Mono(a) | Storage::InterleavedStereo(a) => a,
        }
    }

    #[inline]
    fn arc_mut(&mut self) -> &mut Arc<[f32]> {
        match &mut self.0 {
            Storage::Mono(a) | Storage::InterleavedStereo(a) => a,
        }
    }

    /// Raw backing floats: mono frames, or interleaved stereo `[L, R, ...]`.
    #[inline]
    pub fn raw(&self) -> &[f32] {
        self.arc()
    }

    /// Copy-on-write mutable raw backing floats.
    #[inline]
    pub fn raw_mut(&mut self) -> &mut [f32] {
        Arc::make_mut(self.arc_mut())
    }

    #[inline]
    pub fn mono_slice(&self) -> Option<&[f32]> {
        match &self.0 {
            Storage::Mono(a) => Some(a),
            Storage::InterleavedStereo(_) => None,
        }
    }

    #[inline]
    pub fn stereo_slice(&self) -> Option<&[f32]> {
        match &self.0 {
            Storage::InterleavedStereo(a) => Some(a),
            Storage::Mono(_) => None,
        }
    }

    /// Average a stereo buffer down to mono frames (mono buffers clone).
    pub fn to_mono_vec(&self) -> Vec<f32> {
        match &self.0 {
            Storage::Mono(a) => a.to_vec(),
            Storage::InterleavedStereo(a) => {
                a.chunks_exact(2).map(|f| (f[0] + f[1]) * 0.5).collect()
            }
        }
    }

    /// Interleaved stereo frames; mono buffers duplicate each frame to L/R.
    pub fn to_interleaved_stereo_vec(&self) -> Vec<f32> {
        match &self.0 {
            Storage::InterleavedStereo(a) => a.to_vec(),
            Storage::Mono(a) => {
                let mut out = Vec::with_capacity(a.len() * 2);
                for &v in a.iter() {
                    out.push(v);
                    out.push(v);
                }
                out
            }
        }
    }

    /// Permanently downmix stereo PCM to mono. Returns false for mono PCM.
    pub fn downmix_to_mono(&mut self) -> bool {
        if !self.is_stereo() {
            return false;
        }
        *self = Pcm::from_vec(self.to_mono_vec());
        true
    }

    /// Swap L/R channels in place. Returns false for mono PCM.
    pub fn swap_channels(&mut self) -> bool {
        if !self.is_stereo() {
            return false;
        }
        for frame in self.raw_mut().chunks_exact_mut(2) {
            frame.swap(0, 1);
        }
        true
    }

    /// Encode stereo L/R into Mid/Side stored as `L=Mid, R=Side`.
    pub fn ms_encode(&mut self) -> bool {
        if !self.is_stereo() {
            return false;
        }
        for frame in self.raw_mut().chunks_exact_mut(2) {
            let (l, r) = (frame[0], frame[1]);
            frame[0] = (l + r) * 0.5;
            frame[1] = (l - r) * 0.5;
        }
        true
    }

    /// Decode Mid/Side stored as `L=Mid, R=Side` back to L/R.
    pub fn ms_decode(&mut self) -> bool {
        if !self.is_stereo() {
            return false;
        }
        for frame in self.raw_mut().chunks_exact_mut(2) {
            let (m, s) = (frame[0], frame[1]);
            frame[0] = (m + s).clamp(-1.0, 1.0);
            frame[1] = (m - s).clamp(-1.0, 1.0);
        }
        true
    }

    /// Decode to L/R, scale the side signal by `factor`, and re-encode.
    pub fn scale_side(&mut self, factor: f32) -> bool {
        if !self.is_stereo() {
            return false;
        }
        for frame in self.raw_mut().chunks_exact_mut(2) {
            let (l, r) = (frame[0], frame[1]);
            let mid = (l + r) * 0.5;
            let side = (l - r) * 0.5 * factor;
            frame[0] = (mid + side).clamp(-1.0, 1.0);
            frame[1] = (mid - side).clamp(-1.0, 1.0);
        }
        true
    }

    /// Return a scaled copy preserving mono/stereo storage.
    pub fn scaled(&self, gain: f32) -> Pcm {
        let data: Vec<f32> = self.raw().iter().map(|v| v * gain).collect();
        match &self.0 {
            Storage::Mono(_) => Pcm::from_vec(data),
            Storage::InterleavedStereo(_) => Pcm::from_interleaved_stereo(data),
        }
    }

    /// Largest absolute sample across all channels.
    pub fn peak(&self) -> f32 {
        self.raw().iter().fold(0.0f32, |a, b| a.max(b.abs()))
    }

    /// Per-channel peak as `(left, right)`; mono returns the same value twice.
    pub fn peak_lr(&self) -> (f32, f32) {
        match &self.0 {
            Storage::Mono(a) => {
                let p = a.iter().fold(0.0f32, |acc, b| acc.max(b.abs()));
                (p, p)
            }
            Storage::InterleavedStereo(a) => {
                let (mut l, mut r) = (0.0f32, 0.0f32);
                for f in a.chunks_exact(2) {
                    l = l.max(f[0].abs());
                    r = r.max(f[1].abs());
                }
                (l, r)
            }
        }
    }

    /// Replace non-finite floats with silence (only copies on write if needed).
    pub fn sanitize_finite(&mut self) {
        if self.raw().iter().any(|v| !v.is_finite()) {
            for v in self.raw_mut() {
                if !v.is_finite() {
                    *v = 0.0;
                }
            }
        }
    }

    /// Heap bytes held by this buffer.
    pub fn heap_bytes(&self) -> usize {
        self.arc().len() * std::mem::size_of::<f32>()
    }

    /// True when another module snapshot still shares this buffer.
    #[inline]
    pub fn is_shared(&self) -> bool {
        Arc::strong_count(self.arc()) > 1
    }

    #[inline]
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(self.arc())
    }

    /// Identity of the underlying allocation (for shared-memory accounting).
    #[inline]
    pub fn ptr_id(&self) -> usize {
        Arc::as_ptr(self.arc()) as *const u8 as usize
    }

    #[inline]
    pub fn ptr_eq(&self, other: &Pcm) -> bool {
        match (&self.0, &other.0) {
            (Storage::Mono(a), Storage::Mono(b))
            | (Storage::InterleavedStereo(a), Storage::InterleavedStereo(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Keep the first `frames` frames. Rebuilds the buffer, so only use this
    /// for one-off edits (loading, crop), never per rendered frame.
    pub fn truncate(&mut self, frames: usize) {
        let cur = self.frames();
        if frames >= cur {
            return;
        }
        *self = match &self.0 {
            Storage::Mono(a) => Pcm::from_vec(a[..frames].to_vec()),
            Storage::InterleavedStereo(a) => Pcm::from_interleaved_stereo(a[..frames * 2].to_vec()),
        };
    }

    /// Reverse frames in place, keeping each stereo frame's L/R pairing.
    pub fn reverse(&mut self) {
        let frames = self.frames();
        if frames <= 1 {
            return;
        }
        match &mut self.0 {
            Storage::Mono(a) => Arc::make_mut(a).reverse(),
            Storage::InterleavedStereo(a) => {
                let data = Arc::make_mut(a);
                for i in 0..frames / 2 {
                    let j = frames - 1 - i;
                    data.swap(i * 2, j * 2);
                    data.swap(i * 2 + 1, j * 2 + 1);
                }
            }
        }
    }

    /// Keep the half-open frame range `start..end` (clamped).
    pub fn crop(&mut self, start: usize, end: usize) {
        let frames = self.frames();
        let start = start.min(frames);
        let end = end.clamp(start, frames);
        if start == 0 && end == frames {
            return;
        }
        *self = match &self.0 {
            Storage::Mono(a) => Pcm::from_vec(a[start..end].to_vec()),
            Storage::InterleavedStereo(a) => {
                Pcm::from_interleaved_stereo(a[start * 2..end * 2].to_vec())
            }
        };
    }

    /// Zero the half-open frame range `start..end`.
    pub fn zero_range(&mut self, start: usize, end: usize) {
        let frames = self.frames();
        let start = start.min(frames);
        let end = end.clamp(start, frames);
        if start >= end {
            return;
        }
        let ch = self.channels();
        self.raw_mut()[start * ch..end * ch].fill(0.0);
    }

    /// Apply a linear fade to the half-open frame range `start..end`.
    pub fn fade_range(&mut self, start: usize, end: usize, fade_in: bool) {
        let frames = self.frames();
        let start = start.min(frames);
        let end = end.clamp(start, frames);
        let n = end - start;
        if n == 0 {
            return;
        }
        let ch = self.channels();
        let raw = self.raw_mut();
        for i in 0..n {
            let g = i as f32 / n as f32;
            let g = if fade_in { g } else { 1.0 - g };
            for c in 0..ch {
                raw[(start + i) * ch + c] *= g;
            }
        }
    }
}

impl From<Vec<f32>> for Pcm {
    fn from(data: Vec<f32>) -> Self {
        Pcm::from_vec(data)
    }
}

impl FromIterator<f32> for Pcm {
    fn from_iter<I: IntoIterator<Item = f32>>(iter: I) -> Self {
        Pcm::from_vec(iter.into_iter().collect())
    }
}

impl PartialEq for Pcm {
    fn eq(&self, other: &Self) -> bool {
        // Snapshots of the same buffer are equal without a sample compare.
        match (&self.0, &other.0) {
            (Storage::Mono(a), Storage::Mono(b))
            | (Storage::InterleavedStereo(a), Storage::InterleavedStereo(b)) => {
                Arc::ptr_eq(a, b) || **a == **b
            }
            _ => false,
        }
    }
}

impl Eq for Pcm {}

#[derive(Clone, Debug)]
pub struct Sample {
    pub name: String,
    /// Mono or interleaved stereo PCM in [-1.0, 1.0], shared with module
    /// snapshots (see [`Pcm`]).
    pub data: Pcm,
    /// Default volume 0..=64.
    pub volume: u8,
    /// Finetune -128..=127 (16 units = 1/8 semitone).
    pub finetune: i8,
    /// Panning 0..=255 (128 = center).
    pub panning: u8,
    /// Relative note in semitones.
    pub rel_note: i8,
    /// Loop start in frames.
    pub loop_start: u32,
    /// Loop length in frames.
    pub loop_length: u32,
    pub loop_type: LoopType,
    /// Preferred storage bit depth when saving XM (8 or 16).
    pub bits: u8,
    /// Sound Lab generator recipe for Synth/Drum/FX samples (`.loomtrak`
    /// only). XM/MOD exports bake plain PCM and lose this metadata; old
    /// projects and imported/audio samples leave it `None`.
    pub generator: Option<Box<crate::synth::SoundParams>>,
}

impl Default for Sample {
    fn default() -> Self {
        Sample {
            name: String::new(),
            data: Pcm::default(),
            volume: 64,
            finetune: 0,
            panning: 128,
            rel_note: 0,
            loop_start: 0,
            loop_length: 0,
            loop_type: LoopType::None,
            bits: 16,
            generator: None,
        }
    }
}

impl Sample {
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Number of sample frames.
    pub fn frames(&self) -> usize {
        self.data.frames()
    }

    #[inline]
    pub fn is_stereo(&self) -> bool {
        self.data.is_stereo()
    }

    #[inline]
    pub fn channels(&self) -> usize {
        self.data.channels()
    }

    /// Loop end in frames (clamped).
    pub fn loop_end(&self) -> usize {
        let start = self.loop_start as usize;
        let len = self.loop_length as usize;
        match self.loop_type {
            LoopType::None => 0,
            _ => start.saturating_add(len).min(self.frames()),
        }
    }

    /// True when loop parameters describe a usable loop.
    pub fn has_valid_loop(&self) -> bool {
        let frames = self.frames();
        self.loop_type != LoopType::None
            && self.loop_length >= 2
            && (self.loop_start as usize) < frames
            && (self.loop_start as usize + self.loop_length as usize) <= frames
    }

    /// Default panning as a normalized 0..1 value.
    pub fn pan_norm(&self) -> f32 {
        self.panning as f32 / 255.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeFlag {
    On = 1,
    Sustain = 2,
    Loop = 4,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Envelope {
    /// Up to 12 points: (tick, value). Values are 0..=64.
    pub points: Vec<(u16, u16)>,
    pub sustain: u8,
    pub loop_start: u8,
    pub loop_end: u8,
    pub flags: u8,
}

impl Envelope {
    pub fn enabled(&self) -> bool {
        self.flags & EnvelopeFlag::On as u8 != 0 && !self.points.is_empty()
    }

    pub fn sustain_enabled(&self) -> bool {
        self.enabled() && self.flags & EnvelopeFlag::Sustain as u8 != 0
    }

    pub fn loop_enabled(&self) -> bool {
        self.enabled() && self.flags & EnvelopeFlag::Loop as u8 != 0
    }

    pub fn point_count(&self) -> usize {
        self.points.len().min(MAX_ENVELOPE_POINTS)
    }

    /// Ensure an envelope is always in a valid, editable state for the UI.
    pub fn normalized(&self) -> Envelope {
        let mut e = self.clone();
        e.points.truncate(MAX_ENVELOPE_POINTS);
        if e.points.is_empty() {
            e.points = vec![(0, 64), (63, 48)];
        }
        let last = e.points.len() as u8 - 1;
        e.sustain = e.sustain.min(last);
        e.loop_start = e.loop_start.min(last);
        e.loop_end = e.loop_end.min(last);
        if e.loop_end < e.loop_start {
            e.loop_end = e.loop_start;
        }
        e
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Vibrato {
    /// 0 = sine, 1 = square, 2 = ramp up, 3 = ramp down.
    pub kind: u8,
    pub sweep: u8,
    pub depth: u8,
    pub rate: u8,
}

/// Voice-level **Loom3** diode-ladder acid bass patch (`.loomtrak` only).
/// Stored as a `SoundModel::Acid` layer recipe in `Sample::generator`; XM/MOD
/// exports fall back to the rendered sample PCM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcidPatch {
    /// 0 = Sawtooth, 1 = Hollow Square.
    pub waveform: u8,
    /// Semitone tuning offset (-24..=24).
    pub tuning: i8,
    /// Base filter cutoff (0..=100).
    pub cutoff: u8,
    /// Diode-ladder filter resonance (0..=100).
    pub resonance: u8,
    /// Filter envelope modulation depth (0..=100).
    pub env_mod: u8,
    /// Filter envelope decay time (0..=100).
    pub decay: u8,
    /// Non-linear accent depth (0..=100).
    pub accent: u8,
    /// Soft asymmetric overdrive amount (0..=100).
    pub drive: u8,
}

impl Default for AcidPatch {
    fn default() -> Self {
        Self {
            waveform: 0,
            tuning: 0,
            cutoff: 32,
            resonance: 68,
            env_mod: 65,
            decay: 38,
            accent: 65,
            drive: 25,
        }
    }
}

impl AcidPatch {
    pub fn clamped(self) -> Self {
        Self {
            waveform: self.waveform.min(1),
            tuning: self.tuning.clamp(-24, 24),
            cutoff: self.cutoff.min(100),
            resonance: self.resonance.min(100),
            env_mod: self.env_mod.min(100),
            decay: self.decay.min(100),
            accent: self.accent.min(100),
            drive: self.drive.min(100),
        }
    }
}

/// Voice-level ChipTune/SID patch (`.loomtrak` only). An instrument with this
/// set plays through the live MOS 6581/8580 voice engine; `samples` carries
/// baked multisamples for XM/MOD export and fallback playback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidPatch {
    /// 0 = MOS 6581, 1 = MOS 8580.
    pub model: u8,
    /// 0 = PAL (985248 Hz), 1 = NTSC (1022727 Hz).
    pub clock: u8,
    /// 0..=7: TRI, SAW, SAW+TRI, PULSE, PULSE+TRI, PULSE+SAW, ALL, NOISE.
    pub waveform: u8,
    /// Pulse width percentage (1..=99).
    pub pulse_width: u8,
    /// ADSR nibbles (0..=15).
    pub attack: u8,
    pub decay: u8,
    pub sustain: u8,
    pub release: u8,
    /// 11-bit filter cutoff register value.
    pub cutoff: u16,
    /// Filter resonance nibble (0..=15).
    pub resonance: u8,
    /// 0=off, 1=low-pass, 2=band-pass, 3=high-pass, 4=notch.
    pub filter_mode: u8,
    /// Per-note filter cutoff sweep in percent of full range (-100..=100).
    pub filter_env_amount: i16,
    /// Filter envelope decay in SID frames (0..=255; 50/60 Hz).
    pub filter_env_decay: u8,
    /// Pulse-width LFO speed (0..=255; 0 = off).
    pub pwm_rate: u8,
    /// Pulse-width LFO depth in percent (0..=100).
    pub pwm_depth: u8,
    /// When true (SID file import), pitch changes on an already-gated voice
    /// update the frequency legato-style without restarting ADSR/oscillator
    /// phase, matching how a SID player changes frequency on a held gate.
    pub legato: bool,
    /// Enable SID ring modulation (triangle waveform only).
    pub ring_mod: bool,
    /// Enable hard oscillator sync from the internal modulator oscillator.
    pub sync: bool,
    /// Modulator oscillator pitch relative to the played note, in semitones
    /// (-48..=48). Hardware ring/sync use the modulator accumulator, so tuning
    /// is the only modulator parameter that affects the target voice.
    pub mod_pitch: i8,
}

impl Default for SidPatch {
    fn default() -> Self {
        SidPatch {
            model: 0,
            clock: 0,
            waveform: 3,
            pulse_width: 50,
            attack: 0,
            decay: 8,
            sustain: 12,
            release: 8,
            cutoff: 1024,
            resonance: 0,
            filter_mode: 0,
            filter_env_amount: 0,
            filter_env_decay: 0,
            pwm_rate: 0,
            pwm_depth: 0,
            legato: false,
            ring_mod: false,
            sync: false,
            mod_pitch: 12,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Instrument {
    pub name: String,
    /// Note-to-sample map for 96 notes; values are 0-based indices into `samples`.
    pub sample_map: [u8; 96],
    pub samples: Vec<Sample>,
    pub vol_env: Envelope,
    pub pan_env: Envelope,
    pub vibrato: Vibrato,
    /// Volume fadeout after key-off (0..=4095 in XM, 0..=32768 internal).
    pub fadeout: u16,
    /// Live ChipTune/SID patch (`.loomtrak` only; None for sample instruments).
    pub sid: Option<SidPatch>,
}

impl Default for Instrument {
    fn default() -> Self {
        Instrument {
            name: String::new(),
            sample_map: [0; 96],
            samples: Vec::new(),
            vol_env: Envelope::default(),
            pan_env: Envelope::default(),
            vibrato: Vibrato::default(),
            fadeout: 0,
            sid: None,
        }
    }
}

impl Instrument {
    pub fn is_empty(&self) -> bool {
        self.sid.is_none() && self.samples.iter().all(|s| s.is_empty())
    }

    pub fn has_samples(&self) -> bool {
        !self.samples.is_empty() && self.samples.iter().any(|s| !s.is_empty())
    }

    /// True when the slot has never been configured (no samples, name, map,
    /// envelopes or vibrato). Used when choosing free instrument slots for
    /// new instruments or drum kits.
    pub fn is_unused_slot(&self) -> bool {
        self.samples.is_empty()
            && self.sid.is_none()
            && self.name.is_empty()
            && self.sample_map.iter().all(|&v| v == 0)
            && self.vol_env.points.is_empty()
            && self.pan_env.points.is_empty()
            && self.vol_env.flags == 0
            && self.pan_env.flags == 0
            && self.fadeout == 0
            && self.vibrato.kind == 0
            && self.vibrato.sweep == 0
            && self.vibrato.depth == 0
            && self.vibrato.rate == 0
    }

    /// Sample index selected for a given XM note byte (1..=96).
    pub fn sample_for_note(&self, note: u8) -> Option<usize> {
        if note == 0 || note > 96 || self.samples.is_empty() {
            return None;
        }
        let idx = self.sample_map[(note - 1) as usize] as usize;
        if idx < self.samples.len() {
            Some(idx)
        } else {
            None
        }
    }

    /// Add a sample and return its index; up to 16 samples per instrument.
    pub fn add_sample(&mut self, sample: Sample) -> Option<usize> {
        if self.samples.len() >= MAX_SAMPLES_PER_INSTRUMENT {
            return None;
        }
        self.samples.push(sample);
        Some(self.samples.len() - 1)
    }

    /// Remap any notes pointing at `idx` to sample 0 after removal.
    pub fn remove_sample(&mut self, idx: usize) {
        if idx >= self.samples.len() {
            return;
        }
        self.samples.remove(idx);
        for v in self.sample_map.iter_mut() {
            if *v as usize == idx {
                *v = 0;
            } else if *v as usize > idx {
                *v -= 1;
            }
        }
        if self.samples.is_empty() {
            self.sample_map = [0; 96];
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    pub rows: usize,
    /// Flattened row-major cells for `channels` channels. Length is rows * channels.
    pub cells: Vec<Cell>,
}

impl Pattern {
    pub fn new(rows: usize, channels: usize) -> Self {
        let rows = rows.clamp(1, MAX_ROWS);
        let channels = channels.clamp(1, MAX_CHANNELS);
        Pattern {
            rows,
            cells: vec![Cell::default(); rows * channels],
        }
    }

    pub fn get(&self, row: usize, channel: usize, channels: usize) -> Cell {
        if row >= self.rows || channel >= channels {
            return Cell::default();
        }
        self.cells
            .get(row * channels + channel)
            .copied()
            .unwrap_or_default()
    }

    pub fn set(&mut self, row: usize, channel: usize, channels: usize, cell: Cell) {
        if row < self.rows && channel < channels {
            let idx = row * channels + channel;
            if idx < self.cells.len() {
                self.cells[idx] = cell;
            }
        }
    }

    pub fn get_mut(&mut self, row: usize, channel: usize, channels: usize) -> Option<&mut Cell> {
        if row < self.rows && channel < channels {
            let idx = row * channels + channel;
            if idx < self.cells.len() {
                return Some(&mut self.cells[idx]);
            }
        }
        None
    }

    /// Change the row count, preserving existing cell content.
    pub fn resize_rows(&mut self, new_rows: usize, channels: usize) {
        let new_rows = new_rows.clamp(1, MAX_ROWS);
        let channels = channels.clamp(1, MAX_CHANNELS);
        let old_rows = self.rows;
        let mut cells = vec![Cell::default(); new_rows * channels];
        let copy_rows = old_rows.min(new_rows);
        for r in 0..copy_rows {
            for c in 0..channels {
                let src = r * channels + c;
                if src < self.cells.len() {
                    cells[src] = self.cells[src];
                }
            }
        }
        self.rows = new_rows;
        self.cells = cells;
    }

    /// Resize the channel count, preserving cell data by row/channel index.
    pub fn resize_channels(&mut self, new_channels: usize, old_channels: usize) {
        let new_channels = new_channels.clamp(1, MAX_CHANNELS);
        let mut cells = vec![Cell::default(); self.rows * new_channels];
        for r in 0..self.rows {
            for c in 0..new_channels.min(old_channels) {
                let src = r * old_channels + c;
                if src < self.cells.len() {
                    cells[r * new_channels + c] = self.cells[src];
                }
            }
        }
        self.cells = cells;
    }
}

/// Per-channel source of a slot lane in the Song Arranger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneRef {
    /// Use the slot's primary pattern (`orders[slot]`) for this channel.
    Primary,
    /// Silence this channel in this slot (play an empty lane).
    Off,
    /// Borrow this channel column from another source pattern.
    Pattern(u16),
}

/// Non-destructive Song Arranger matrix layered over the classic order list.
/// Slots correspond 1:1 to orders; each slot has one lane per channel. The
/// primary pattern (orders[slot]) remains editable in the Pattern screen and
/// lanes can override individual channels from other source patterns or mute
/// them with `Off`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arranger {
    pub slots: Vec<Vec<LaneRef>>,
}

impl Arranger {
    pub fn identity(slot_count: usize, channels: usize) -> Self {
        let channels = channels.max(1);
        Arranger {
            slots: vec![vec![LaneRef::Primary; channels]; slot_count],
        }
    }

    /// Resize the matrix to the current order/channel counts, padding with
    /// Primary lanes and truncating removed slots/channels.
    pub fn sync(&mut self, slot_count: usize, channels: usize) {
        let channels = channels.max(1);
        self.slots
            .resize_with(slot_count, || vec![LaneRef::Primary; channels]);
        for lanes in &mut self.slots {
            lanes.resize(channels, LaneRef::Primary);
        }
    }
}

/// Non-destructive display grouping of contiguous channels in the Pattern
/// editor. Stored in `.loomtrak` projects; XM/MOD exports ignore it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelGroup {
    pub name: String,
    /// First channel (0-based).
    pub start: usize,
    /// Number of contiguous channels covered.
    pub count: usize,
    /// Whether the member channel lanes are hidden in the Pattern editor.
    pub collapsed: bool,
}

/// One lane in the Pattern editor layout: a real channel cell column, or the
/// placeholder column of a collapsed group header (expanded groups have no
/// lane of their own; their name spans the member channels in the banner).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternLane {
    Group(usize),
    Channel(usize),
}

/// Non-destructive display grouping of contiguous instrument slots in the
/// INSTRUMENTS sidebar. Stored in `.loomtrak` projects; XM/MOD exports ignore it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstrumentGroup {
    pub name: String,
    /// First instrument slot (0-based, displayed as 1-based hex).
    pub start: usize,
    /// Number of contiguous instrument slots covered.
    pub count: usize,
    /// Whether the member instrument rows are hidden in the sidebar.
    pub collapsed: bool,
}

/// One lane in the INSTRUMENTS sidebar: a group header or an instrument slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstrumentLane {
    Group(usize),
    Instrument(usize),
}

/// Step-grid instrument over ordinary pattern channels. A GRID device is a
/// non-destructive view over a contiguous channel span starting at
/// `base_channel`: it never clears pattern data, rewrites channel groups or
/// resets arranger lanes. Each column maps to one channel and has a default
/// instrument/root note for newly written steps; existing notes in those
/// channels are shown as steps. Multiple GRID instruments may coexist over
/// non-overlapping channel spans. Stored in `.loomtrak` projects; XM/MOD
/// export keeps the ordinary pattern notes/channels and ignores the view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridDevice {
    pub name: String,
    /// First channel (0-based) covered by the GRID instrument.
    pub base_channel: usize,
    /// Default instrument number (1-based) per column, displayed left-to-right.
    /// Column `i` maps to channel `base_channel + i`; the last column is the
    /// rightmost (detachable/appended) column.
    pub columns: Vec<u8>,
    /// Default note (1..=96) written by clicks/new steps per column, parallel
    /// to `columns`. `DEFAULT_GRID_NOTE` (C-4) when unset.
    pub notes: Vec<u8>,
    /// Scale/key selected for the note picker and piano-key snapping: root
    /// pitch class (0=C .. 11=B) and index into `JAM_SCALES`. Defaults to
    /// C chromatic (free notes, no snapping), preserving pre-scale behavior.
    pub scale_root: u8,
    pub scale: u8,
}

/// Result of deleting one or more patterns and cleaning up song references.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternDelete {
    /// Old pattern indices removed, sorted.
    pub deleted: Vec<usize>,
    /// Old pattern index -> new index (`None` = deleted).
    pub pattern_map: Vec<Option<usize>>,
    /// Old order slot -> new order slot (`None` = slot removed because its
    /// primary pattern was deleted).
    pub order_map: Vec<Option<usize>>,
    /// Old order slots removed because their primary pattern was deleted.
    pub removed_orders: Vec<usize>,
}

/// Result of moving one instrument slot (sidebar drag-and-drop).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstrumentMove {
    /// New 0-based slot of the moved instrument.
    pub new_slot: usize,
    /// 1-based old slot -> new slot mapping (index 0 stays 0).
    pub slot_map: Vec<u8>,
    /// False when the drop target was already the instrument's position/group.
    pub changed: bool,
}

impl GridDevice {
    pub fn channel_for_column(&self, col: usize) -> usize {
        self.base_channel + col
    }

    pub fn column_count(&self) -> usize {
        self.columns.len()
    }

    pub fn end_channel(&self) -> usize {
        self.base_channel + self.columns.len()
    }

    pub fn contains_channel(&self, channel: usize) -> bool {
        channel >= self.base_channel && channel < self.end_channel()
    }

    pub fn column_for_channel(&self, channel: usize) -> Option<usize> {
        self.contains_channel(channel)
            .then(|| channel - self.base_channel)
    }

    /// Default note (1..=96) for column `col`; C-4 when missing/invalid.
    pub fn root_note(&self, col: usize) -> u8 {
        self.notes
            .get(col)
            .copied()
            .filter(|n| (1..=96).contains(n))
            .unwrap_or(DEFAULT_GRID_NOTE)
    }

    pub fn scale_root_pc(&self) -> u8 {
        self.scale_root % 12
    }

    pub fn scale_idx(&self) -> usize {
        (self.scale as usize).min(JAM_SCALES.len() + MAX_CUSTOM_SCALES - 1)
    }

    pub fn scale_name(&self) -> &'static str {
        let idx = self.scale_idx();
        if idx < JAM_SCALES.len() {
            JAM_SCALES[idx].0
        } else {
            "CUSTOM"
        }
    }

    pub fn scale_short(&self) -> &'static str {
        let idx = self.scale_idx();
        if idx < JAM_SCALE_SHORT.len() {
            JAM_SCALE_SHORT[idx]
        } else {
            "CUST"
        }
    }

    /// True when a non-chromatic scale is active (piano keys snap to it).
    pub fn scale_snaps(&self) -> bool {
        self.scale_idx() != 0
    }

    /// Snap a note byte using an explicit semitone mask (supports custom scales).
    pub fn snap_note_with_mask(&self, mask: u16, note: u8) -> u8 {
        if self.scale_snaps() && (mask & 0x0FFF) != 0x0FFF {
            snap_note_to_mask(note, self.scale_root_pc(), mask)
        } else {
            note
        }
    }

    /// Snap a note byte to this GRID's selected built-in scale. Chromatic leaves it as-is.
    pub fn snap_note(&self, note: u8) -> u8 {
        if self.scale_snaps() && self.scale_idx() < JAM_SCALES.len() {
            snap_note_to_scale(note, self.scale_root_pc(), self.scale_idx())
        } else {
            note
        }
    }
}

/// Retro Send/Master FX bus settings stored in `.loomtrak` projects (`MFX1`).
///
/// Runs right before the master lookahead limiter so live playback, previews,
/// and offline WAV export sound identical. Disabled by default so existing
/// modules remain bit-exact.
/// Per-channel sidechain ducking configuration: when the source channel
/// receives a note-on, this channel is attenuated by `depth` percent and
/// recovers exponentially over `release_ms`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelDucking {
    /// Source channel index (0..MAX_CHANNELS) or `DUCK_OFF` (255).
    pub source: u8,
    /// Instant attenuation at trigger, 0..=100 (percent).
    pub depth: u8,
    /// Exponential recovery time in milliseconds (10..=2000).
    pub release_ms: u16,
}

impl Default for ChannelDucking {
    fn default() -> Self {
        Self {
            source: DUCK_OFF,
            depth: 0,
            release_ms: DEFAULT_DUCK_RELEASE_MS,
        }
    }
}

impl ChannelDucking {
    pub fn sanitized(self) -> Self {
        let source = if (self.source as usize) < MAX_CHANNELS {
            self.source
        } else {
            DUCK_OFF
        };
        Self {
            source,
            depth: self.depth.min(100),
            release_ms: self.release_ms.clamp(10, 2000),
        }
    }

    pub fn source_channel(&self, channels: usize) -> Option<usize> {
        let src = self.source as usize;
        (src < channels.min(MAX_CHANNELS)).then_some(src)
    }

    pub fn is_active(&self) -> bool {
        self.source != DUCK_OFF && self.depth > 0
    }
}

/// Shared tempo-synced stereo delay send bus (wet-only return).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayBus {
    pub enabled: bool,
    /// Sync delay time to module BPM when true.
    pub sync: bool,
    /// Beat division index when synced: 0=1/16, 1=1/8D, 2=1/8, 3=1/4, 4=3/8, 5=1/2.
    pub div: u8,
    /// Free delay time in milliseconds (40..=1500) when not synced.
    pub ms: u16,
    /// Ping-pong feedback (0..=92%).
    pub feedback: u8,
    /// Tape-style HF damping on the feedback loop (0..=100).
    pub tone: u8,
    /// Return level into the mix (0..=100%).
    pub return_level: u8,
}

impl Default for DelayBus {
    fn default() -> Self {
        Self {
            enabled: true,
            sync: true,
            div: 1, // 1/8D
            ms: 320,
            feedback: 42,
            tone: 62,
            return_level: 80,
        }
    }
}

impl DelayBus {
    pub fn sanitized(self) -> Self {
        Self {
            enabled: self.enabled,
            sync: self.sync,
            div: self.div.min(5),
            ms: self.ms.clamp(40, 1500),
            feedback: self.feedback.min(92),
            tone: self.tone.min(100),
            return_level: self.return_level.min(100),
        }
    }
}

/// Shared stereo reverb send bus (wet-only return).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReverbBus {
    pub enabled: bool,
    /// Room/hall decay size (0..=100%).
    pub size: u8,
    /// High-frequency absorption damping (0..=100%).
    pub damp: u8,
    /// Pre-delay in milliseconds (0..=80).
    pub predelay: u8,
    /// Return level into the mix (0..=100%).
    pub return_level: u8,
}

impl Default for ReverbBus {
    fn default() -> Self {
        Self {
            enabled: true,
            size: 64,
            damp: 48,
            predelay: 12,
            return_level: 72,
        }
    }
}

impl ReverbBus {
    pub fn sanitized(self) -> Self {
        Self {
            enabled: self.enabled,
            size: self.size.min(100),
            damp: self.damp.min(100),
            predelay: self.predelay.min(80),
            return_level: self.return_level.min(100),
        }
    }
}

/// The two shared send buses fed by per-channel send levels (`channel_send_a`
/// and `channel_send_b`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SendBuses {
    pub delay: DelayBus,
    pub reverb: ReverbBus,
}

impl SendBuses {
    pub fn sanitized(self) -> Self {
        Self {
            delay: self.delay.sanitized(),
            reverb: self.reverb.sanitized(),
        }
    }
}

/// Automatable channel parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutomationParam {
    Volume,
    Pan,
    Filter,
    Pwm,
}

impl AutomationParam {
    pub const ALL: [AutomationParam; 4] = [
        AutomationParam::Volume,
        AutomationParam::Pan,
        AutomationParam::Filter,
        AutomationParam::Pwm,
    ];

    pub fn index(self) -> usize {
        match self {
            AutomationParam::Volume => 0,
            AutomationParam::Pan => 1,
            AutomationParam::Filter => 2,
            AutomationParam::Pwm => 3,
        }
    }

    pub fn from_index(i: usize) -> Self {
        match i {
            1 => AutomationParam::Pan,
            2 => AutomationParam::Filter,
            3 => AutomationParam::Pwm,
            _ => AutomationParam::Volume,
        }
    }

    pub fn next(self) -> Self {
        Self::from_index((self.index() + 1) % Self::ALL.len())
    }

    pub fn prev(self) -> Self {
        Self::from_index((self.index() + Self::ALL.len() - 1) % Self::ALL.len())
    }

    pub fn label(self) -> &'static str {
        match self {
            AutomationParam::Volume => "VOLUME",
            AutomationParam::Pan => "PAN",
            AutomationParam::Filter => "FILTER",
            AutomationParam::Pwm => "PWM",
        }
    }

    /// Neutral/default value (percent 0..=100) for a fresh point.
    pub fn default_value(self) -> u8 {
        match self {
            AutomationParam::Volume => 100,
            AutomationParam::Pan => 50,
            AutomationParam::Filter => 100,
            AutomationParam::Pwm => 50,
        }
    }
}

/// One automation breakpoint at an absolute song row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutomationPoint {
    pub row: u32,
    /// Normalized 0..=100 percent (see [`AutomationParam`] for meaning).
    pub value: u8,
}

/// A song-timeline automation envelope for one channel parameter. Values
/// linearly interpolate between points and hold the first/last value outside
/// the point range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationLane {
    pub channel: u8,
    pub param: AutomationParam,
    pub points: Vec<AutomationPoint>,
}

impl AutomationLane {
    pub fn sanitized(mut self) -> Self {
        self.channel = self.channel.min((MAX_CHANNELS - 1) as u8);
        self.points.truncate(MAX_AUTOMATION_POINTS);
        for p in &mut self.points {
            p.value = p.value.min(100);
        }
        self.points.sort_by_key(|p| p.row);
        // Keep the last point written at a duplicate row.
        let mut dedup: Vec<AutomationPoint> = Vec::with_capacity(self.points.len());
        for p in self.points.drain(..) {
            if let Some(last) = dedup.last_mut() {
                if last.row == p.row {
                    *last = p;
                    continue;
                }
            }
            dedup.push(p);
        }
        self.points = dedup;
        self
    }

    /// Evaluate the envelope at a fractional song row.
    pub fn value_at(&self, row: f32) -> Option<f32> {
        let first = self.points.first()?;
        let last = self.points.last()?;
        if row <= first.row as f32 {
            return Some(first.value as f32);
        }
        if row >= last.row as f32 {
            return Some(last.value as f32);
        }
        for pair in self.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if row <= b.row as f32 {
                if b.row == a.row {
                    return Some(b.value as f32);
                }
                let t = (row - a.row as f32) / (b.row - a.row) as f32;
                return Some(a.value as f32 + (b.value as f32 - a.value as f32) * t);
            }
        }
        Some(last.value as f32)
    }
}

/// What a macro control writes when its value changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacroTargetKind {
    None,
    MasterFx,
    SendA,
    SendB,
    ChannelFilter,
    BusReturn,
    DuckDepth,
}

impl MacroTargetKind {
    pub const ALL: [MacroTargetKind; 7] = [
        MacroTargetKind::None,
        MacroTargetKind::MasterFx,
        MacroTargetKind::SendA,
        MacroTargetKind::SendB,
        MacroTargetKind::ChannelFilter,
        MacroTargetKind::BusReturn,
        MacroTargetKind::DuckDepth,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&k| k == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> Self {
        Self::ALL
            .get(i % Self::ALL.len())
            .copied()
            .unwrap_or(Self::None)
    }

    pub fn next(self) -> Self {
        Self::from_index(self.index() + 1)
    }

    pub fn prev(self) -> Self {
        Self::from_index((self.index() + Self::ALL.len() - 1) % Self::ALL.len())
    }

    pub fn label(self) -> &'static str {
        match self {
            MacroTargetKind::None => "NONE",
            MacroTargetKind::MasterFx => "MASTER FX",
            MacroTargetKind::SendA => "SEND A",
            MacroTargetKind::SendB => "SEND B",
            MacroTargetKind::ChannelFilter => "CH FILTER",
            MacroTargetKind::BusReturn => "BUS RETURN",
            MacroTargetKind::DuckDepth => "DUCK DEPTH",
        }
    }

    /// Number of distinct targets for this kind.
    pub fn target_count(self) -> usize {
        match self {
            MacroTargetKind::None => 1,
            MacroTargetKind::MasterFx => 12,
            MacroTargetKind::SendA
            | MacroTargetKind::SendB
            | MacroTargetKind::ChannelFilter
            | MacroTargetKind::DuckDepth => MAX_CHANNELS,
            MacroTargetKind::BusReturn => MAX_SEND_BUSES,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MacroTarget {
    pub kind: MacroTargetKind,
    pub index: u8,
}

impl Default for MacroTarget {
    fn default() -> Self {
        Self {
            kind: MacroTargetKind::None,
            index: 0,
        }
    }
}

impl MacroTarget {
    pub fn sanitized(self) -> Self {
        let count = self.kind.target_count();
        let index = if self.kind == MacroTargetKind::None {
            0
        } else {
            (self.index as usize).min(count.saturating_sub(1)) as u8
        };
        Self {
            kind: self.kind,
            index,
        }
    }

    /// Human-readable target including the target index.
    pub fn label(self) -> String {
        match self.kind {
            MacroTargetKind::None => "NONE".to_string(),
            MacroTargetKind::MasterFx => {
                let name = MASTER_FX_KNOB_NAMES
                    .get(self.index as usize)
                    .copied()
                    .unwrap_or("?");
                format!("MFX {}", name)
            }
            MacroTargetKind::SendA => format!("SEND A CH{:02}", self.index + 1),
            MacroTargetKind::SendB => format!("SEND B CH{:02}", self.index + 1),
            MacroTargetKind::ChannelFilter => format!("FILTER CH{:02}", self.index + 1),
            MacroTargetKind::BusReturn => {
                format!(
                    "RETURN {}",
                    if self.index == 0 { "DELAY" } else { "REVERB" }
                )
            }
            MacroTargetKind::DuckDepth => format!("DUCK CH{:02}", self.index + 1),
        }
    }
}

/// Fixed names for the 12 Master FX rack knobs (shared by macro labels).
pub const MASTER_FX_KNOB_NAMES: [&str; 12] = [
    "DRIVE",
    "BITS",
    "CRUSH",
    "DRIVE TONE",
    "DELAY TIME",
    "DELAY FEEDBACK",
    "DELAY TONE",
    "DELAY MIX",
    "REVERB SIZE",
    "REVERB DAMP",
    "REVERB PREDELAY",
    "REVERB MIX",
];

/// One assignable macro control (value 0..=100, writes its target absolutely).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Macro {
    pub value: u8,
    pub target: MacroTarget,
}

impl Macro {
    pub fn sanitized(self) -> Self {
        Self {
            value: self.value.min(100),
            target: self.target.sanitized(),
        }
    }
}

/// What a MIDI CC mapping drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiTarget {
    /// One of the 12 Master FX rack knobs (0..=11).
    MasterFx(u8),
    /// One of the 8 macro controls (0..=7).
    Macro(u8),
}

impl MidiTarget {
    pub fn sanitized(self) -> Self {
        match self {
            MidiTarget::MasterFx(k) => MidiTarget::MasterFx(k.min(11)),
            MidiTarget::Macro(m) => MidiTarget::Macro(m.min((MAX_MACROS - 1) as u8)),
        }
    }

    pub fn label(self) -> String {
        match self {
            MidiTarget::MasterFx(k) => format!(
                "MFX {}",
                MASTER_FX_KNOB_NAMES.get(k as usize).copied().unwrap_or("?")
            ),
            MidiTarget::Macro(m) => format!("MACRO {}", m + 1),
        }
    }
}

/// MIDI CC binding: an incoming (channel, controller) pair drives `target`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiMapping {
    /// MIDI channel 0..=15.
    pub channel: u8,
    /// MIDI continuous controller 0..=127.
    pub controller: u8,
    pub target: MidiTarget,
}

impl MidiMapping {
    pub fn sanitized(self) -> Self {
        Self {
            channel: self.channel.min(15),
            controller: self.controller.min(127),
            target: self.target.sanitized(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MasterFx {
    pub enabled: bool,
    // Drive / Bitcrush
    pub drive_on: bool,
    /// Asymmetric soft saturation drive (0..=100).
    pub drive: u8,
    /// Bit depth quantization (4..=16; 16 = clean).
    pub bits: u8,
    /// Sample-rate hold factor (1..=16; 1 = clean).
    pub crush: u8,
    /// Post-drive low-pass warmth (0..=100; 100 = bright/open).
    pub drive_tone: u8,
    // Stereo Ping-Pong Delay
    pub delay_on: bool,
    /// Tempo-sync delay time to module BPM when true.
    pub delay_sync: bool,
    /// Beat division index when synced: 0=1/16, 1=1/8D, 2=1/8, 3=1/4, 4=3/8, 5=1/2.
    pub delay_div: u8,
    /// Free delay time in milliseconds (40..=1500) when not synced.
    pub delay_ms: u16,
    /// Ping-pong feedback (0..=92%).
    pub delay_fb: u8,
    /// Tape-style HF damping on feedback loop (0..=100; 100 = bright).
    pub delay_tone: u8,
    /// Delay wet mix (0..=100%).
    pub delay_mix: u8,
    // Stereo Reverb
    pub reverb_on: bool,
    /// Room/hall decay size (0..=100%).
    pub reverb_size: u8,
    /// High-frequency absorption damping (0..=100%).
    pub reverb_damp: u8,
    /// Pre-delay in milliseconds (0..=80).
    pub reverb_predelay: u8,
    /// Reverb wet mix (0..=100%).
    pub reverb_mix: u8,
}

impl Default for MasterFx {
    fn default() -> Self {
        Self {
            enabled: false,
            drive_on: false,
            drive: 25,
            bits: 16,
            crush: 1,
            drive_tone: 82,
            delay_on: true,
            delay_sync: true,
            delay_div: 2, // 1/8
            delay_ms: 320,
            delay_fb: 38,
            delay_tone: 60,
            delay_mix: 22,
            reverb_on: true,
            reverb_size: 58,
            reverb_damp: 45,
            reverb_predelay: 14,
            reverb_mix: 24,
        }
    }
}

impl MasterFx {
    /// Return a copy with every field clamped to its safe DSP range.
    pub fn clamped(&self) -> Self {
        Self {
            enabled: self.enabled,
            drive_on: self.drive_on,
            drive: self.drive.min(100),
            bits: self.bits.clamp(4, 16),
            crush: self.crush.clamp(1, 16),
            drive_tone: self.drive_tone.min(100),
            delay_on: self.delay_on,
            delay_sync: self.delay_sync,
            delay_div: self.delay_div.min(5),
            delay_ms: self.delay_ms.clamp(40, 1500),
            delay_fb: self.delay_fb.min(92),
            delay_tone: self.delay_tone.min(100),
            delay_mix: self.delay_mix.min(100),
            reverb_on: self.reverb_on,
            reverb_size: self.reverb_size.min(100),
            reverb_damp: self.reverb_damp.min(100),
            reverb_predelay: self.reverb_predelay.min(80),
            reverb_mix: self.reverb_mix.min(100),
        }
    }
}

/// Per-song mixer and master-limiter state persisted in `.loomtrak` (`MIXS`
/// chunk). Volumes are percentages (100 = unity), pan is 0..=255 (128 =
/// center), width is 0..=200% (100 = normal), and the limiter ceiling is a
/// linear gain (0.98 default ≈ -0.2 dBFS).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MixerState {
    pub master_volume: u8,
    pub channel_volume: [u8; MAX_CHANNELS],
    pub channel_pan: [u8; MAX_CHANNELS],
    pub channel_width: [u8; MAX_CHANNELS],
    pub mute: [bool; MAX_CHANNELS],
    pub solo: [bool; MAX_CHANNELS],
    pub limiter_enabled: bool,
    pub limiter_ceiling: f32,
}

impl Default for MixerState {
    fn default() -> Self {
        Self {
            master_volume: crate::engine::DEFAULT_MASTER_VOLUME,
            channel_volume: [crate::engine::DEFAULT_CHANNEL_VOLUME; MAX_CHANNELS],
            channel_pan: [crate::engine::DEFAULT_CHANNEL_PAN; MAX_CHANNELS],
            channel_width: [crate::engine::DEFAULT_CHANNEL_WIDTH; MAX_CHANNELS],
            mute: [false; MAX_CHANNELS],
            solo: [false; MAX_CHANNELS],
            limiter_enabled: true,
            limiter_ceiling: crate::engine::LIMITER_CEILING,
        }
    }
}

impl MixerState {
    pub fn sanitized(mut self) -> Self {
        self.master_volume = self.master_volume.min(crate::engine::MAX_MASTER_VOLUME);
        for i in 0..MAX_CHANNELS {
            self.channel_volume[i] = self.channel_volume[i].min(crate::engine::MAX_CHANNEL_VOLUME);
            self.channel_width[i] = self.channel_width[i].min(crate::engine::MAX_CHANNEL_WIDTH);
        }
        self.limiter_ceiling = if self.limiter_ceiling.is_finite() {
            self.limiter_ceiling.clamp(0.05, 1.0)
        } else {
            crate::engine::LIMITER_CEILING
        };
        self
    }

    pub fn is_default(&self) -> bool {
        self.sanitized() == Self::default()
    }
}

#[derive(Clone, Debug)]
pub struct Module {
    pub name: String,
    pub tracker: String,
    pub version: u16,
    /// Song order list (values index into `patterns`).
    pub orders: Vec<u16>,
    pub restart_pos: u16,
    pub channels: usize,
    pub patterns: Vec<Pattern>,
    /// Fixed 128 instrument slots (FT2's instrument range).
    pub instruments: Vec<Instrument>,
    /// Bit 0 = linear frequency table.
    pub flags: u16,
    /// Initial ticks per row (1..=31).
    pub speed: u16,
    /// Initial beats per minute (32..=255).
    pub bpm: u16,
    /// Optional Song Arranger lanes. `None` is the classic XM/MOD identity
    /// layout (every channel uses its order's pattern).
    pub arranger: Option<Arranger>,
    /// Non-destructive Pattern editor channel groups (`.loomtrak` only).
    pub channel_groups: Vec<ChannelGroup>,
    /// Non-destructive INSTRUMENTS sidebar groups (`.loomtrak` only).
    pub instrument_groups: Vec<InstrumentGroup>,
    /// Non-destructive GRID step-sequencer instruments (`.loomtrak` only).
    pub grids: Vec<GridDevice>,
    /// Retro Send/Master FX bus (Drive/Crush + Ping-Pong Delay + Stereo Reverb).
    pub master_fx: MasterFx,
    /// Per-song mixer faders/pan/width/mute/solo and limiter state (`MIXS`).
    pub mixer: MixerState,
    /// Per-channel send levels into the shared Delay (A) and Reverb (B) buses (0..=100).
    pub channel_send_a: [u8; MAX_CHANNELS],
    pub channel_send_b: [u8; MAX_CHANNELS],
    /// Per-channel base low-pass filter cutoff (0..=100; 100 = open/bypass).
    pub channel_filter: [u8; MAX_CHANNELS],
    /// Per-channel sidechain ducking configuration.
    pub channel_duck: [ChannelDucking; MAX_CHANNELS],
    /// Shared send bus parameters.
    pub send_buses: SendBuses,
    /// Song-timeline automation envelopes (volume/pan/filter/PWM).
    pub automation: Vec<AutomationLane>,
    /// Assignable macro controls.
    pub macros: [Macro; MAX_MACROS],
    /// MIDI CC -> Master FX knob / macro bindings.
    pub midi_map: Vec<MidiMapping>,
    /// Song-level scale key (0=C .. 11=B), scale index into `JAM_SCALES` +
    /// `custom_scales`, and optional lock/snap toggle shared across windows.
    pub scale_root: u8,
    pub scale: u8,
    pub scale_lock: bool,
    /// User-defined scales stored in `.loomtrak` (`CSCL` chunk).
    pub custom_scales: Vec<CustomScale>,
    pub path: Option<PathBuf>,
    pub modified: bool,
}

impl Default for Module {
    fn default() -> Self {
        Module::new(4)
    }
}

impl Module {
    pub fn new(channels: usize) -> Self {
        let channels = channels.clamp(2, MAX_CHANNELS);
        let mut instruments = Vec::with_capacity(MAX_INSTRUMENTS);
        for _ in 0..MAX_INSTRUMENTS {
            instruments.push(Instrument::default());
        }
        Module {
            name: String::new(),
            tracker: format!("LoomTrak {}", env!("CARGO_PKG_VERSION")),
            version: 0x0104,
            orders: vec![0],
            restart_pos: 0,
            channels,
            patterns: vec![Pattern::new(DEFAULT_ROWS, channels)],
            instruments,
            flags: 1,
            speed: 6,
            bpm: 125,
            arranger: None,
            channel_groups: Vec::new(),
            instrument_groups: Vec::new(),
            grids: Vec::new(),
            master_fx: MasterFx::default(),
            mixer: MixerState::default(),
            channel_send_a: [0; MAX_CHANNELS],
            channel_send_b: [0; MAX_CHANNELS],
            channel_filter: [DEFAULT_CHANNEL_FILTER; MAX_CHANNELS],
            channel_duck: [ChannelDucking::default(); MAX_CHANNELS],
            send_buses: SendBuses::default(),
            automation: Vec::new(),
            macros: [Macro::default(); MAX_MACROS],
            midi_map: Vec::new(),
            scale_root: 0,
            scale: 0,
            scale_lock: false,
            custom_scales: Vec::new(),
            path: None,
            modified: false,
        }
    }

    pub fn linear(&self) -> bool {
        self.flags & 1 != 0
    }

    /// Apply macro `idx` by writing its current value (0..=100) absolutely to
    /// its target parameter.
    pub fn apply_macro(&mut self, idx: usize) {
        let Some(m) = self.macros.get(idx).copied() else {
            return;
        };
        let pct = m.value.min(100);
        let t = m.target.sanitized();
        match t.kind {
            MacroTargetKind::None => {}
            MacroTargetKind::MasterFx => {
                crate::master_fx::set_master_fx_knob_percent(
                    &mut self.master_fx,
                    t.index as usize,
                    pct,
                );
            }
            MacroTargetKind::SendA => {
                let ch = t.index as usize;
                if ch < MAX_CHANNELS {
                    self.channel_send_a[ch] = pct;
                }
            }
            MacroTargetKind::SendB => {
                let ch = t.index as usize;
                if ch < MAX_CHANNELS {
                    self.channel_send_b[ch] = pct;
                }
            }
            MacroTargetKind::ChannelFilter => {
                let ch = t.index as usize;
                if ch < MAX_CHANNELS {
                    self.channel_filter[ch] = pct;
                }
            }
            MacroTargetKind::BusReturn => match t.index {
                0 => self.send_buses.delay.return_level = pct,
                _ => self.send_buses.reverb.return_level = pct,
            },
            MacroTargetKind::DuckDepth => {
                let ch = t.index as usize;
                if ch < MAX_CHANNELS {
                    self.channel_duck[ch].depth = pct;
                }
            }
        }
    }

    /// Set macro `idx`'s value and write it to its target.
    pub fn set_macro_value(&mut self, idx: usize, value: u8) {
        if let Some(m) = self.macros.get_mut(idx) {
            m.value = value.min(100);
            self.apply_macro(idx);
        }
    }

    /// Set macro `idx`'s target (sanitized) and re-apply its value.
    pub fn set_macro_target(&mut self, idx: usize, target: MacroTarget) {
        if let Some(m) = self.macros.get_mut(idx) {
            m.target = target.sanitized();
            self.apply_macro(idx);
        }
    }

    /// Apply a MIDI CC value (0..=127) to a learned target.
    pub fn apply_midi_target(&mut self, target: MidiTarget, value: u8) {
        let value = value.min(127);
        let pct = ((value as u32 * 100 + 63) / 127) as u8;
        match target.sanitized() {
            MidiTarget::MasterFx(knob) => {
                crate::master_fx::set_master_fx_knob_percent(
                    &mut self.master_fx,
                    knob as usize,
                    pct,
                );
            }
            MidiTarget::Macro(idx) => self.set_macro_value(idx as usize, pct),
        }
    }

    /// Bind (or replace) a MIDI CC mapping. Returns true when a new mapping was
    /// added; a binding for the same channel/controller is replaced in place.
    pub fn set_midi_mapping(&mut self, mapping: MidiMapping) -> bool {
        let mapping = mapping.sanitized();
        if let Some(existing) = self
            .midi_map
            .iter_mut()
            .find(|m| m.channel == mapping.channel && m.controller == mapping.controller)
        {
            *existing = mapping;
            return false;
        }
        if self.midi_map.len() < MAX_MIDI_MAPPINGS {
            self.midi_map.push(mapping);
            return true;
        }
        false
    }

    /// Remove every mapping that drives `target`.
    pub fn clear_midi_target(&mut self, target: MidiTarget) -> usize {
        let target = target.sanitized();
        let before = self.midi_map.len();
        self.midi_map.retain(|m| m.target != target);
        before - self.midi_map.len()
    }

    /// Absolute song row at the start of an order slot, counting each order's
    /// primary pattern rows (the engine's slot length).
    pub fn rows_before_order(&self, order: usize) -> u64 {
        let mut rows = 0u64;
        for slot in 0..order.min(self.orders.len()) {
            let pat = self.pattern_for_order(slot);
            rows += self
                .pattern_at(pat)
                .map(|p| p.rows as u64)
                .unwrap_or(DEFAULT_ROWS as u64);
        }
        rows
    }

    /// First absolute song row where `pattern` appears as an order's primary
    /// pattern (0 when the pattern is not referenced by any order).
    pub fn first_song_row_of_pattern(&self, pattern: usize) -> u64 {
        for slot in 0..self.orders.len() {
            if self.pattern_for_order(slot) == pattern {
                return self.rows_before_order(slot);
            }
        }
        0
    }

    pub fn set_linear(&mut self, linear: bool) {
        if linear {
            self.flags |= 1;
        } else {
            self.flags &= !1;
        }
    }

    pub fn scale_root_pc(&self) -> u8 {
        self.scale_root % 12
    }

    pub fn scale_count(&self) -> usize {
        JAM_SCALES.len() + self.custom_scales.len()
    }

    pub fn is_custom_scale(&self, idx: usize) -> bool {
        idx >= JAM_SCALES.len() && idx < self.scale_count()
    }

    pub fn scale_idx(&self) -> usize {
        (self.scale as usize).min(self.scale_count().saturating_sub(1))
    }

    pub fn scale_name_at(&self, idx: usize) -> String {
        if idx < JAM_SCALES.len() {
            JAM_SCALES[idx].0.to_string()
        } else if let Some(c) = self.custom_scales.get(idx - JAM_SCALES.len()) {
            c.name.clone()
        } else {
            JAM_SCALES[0].0.to_string()
        }
    }

    pub fn scale_short_at(&self, idx: usize) -> String {
        if idx < JAM_SCALE_SHORT.len() {
            JAM_SCALE_SHORT[idx].to_string()
        } else if let Some(c) = self.custom_scales.get(idx - JAM_SCALES.len()) {
            c.short_name()
        } else {
            JAM_SCALE_SHORT[0].to_string()
        }
    }

    pub fn scale_mask_at(&self, idx: usize) -> u16 {
        if idx < JAM_SCALES.len() {
            mask_from_intervals(JAM_SCALES[idx].1)
        } else if let Some(c) = self.custom_scales.get(idx - JAM_SCALES.len()) {
            (c.mask & 0x0FFF) | 1
        } else {
            0x0FFF
        }
    }

    pub fn scale_intervals_at(&self, idx: usize) -> Vec<i32> {
        mask_to_intervals(self.scale_mask_at(idx))
    }

    pub fn scale_name(&self) -> String {
        self.scale_name_at(self.scale_idx())
    }

    pub fn scale_short(&self) -> String {
        self.scale_short_at(self.scale_idx())
    }

    pub fn scale_mask(&self) -> u16 {
        self.scale_mask_at(self.scale_idx())
    }

    /// True when song-level scale lock is armed and a non-chromatic scale is selected.
    pub fn scale_snaps(&self) -> bool {
        self.scale_lock && (self.scale_mask() & 0x0FFF) != 0x0FFF
    }

    /// Snap an XM note byte (1..=96) to the song-level scale when lock is active.
    pub fn snap_note(&self, note: u8) -> u8 {
        if self.scale_snaps() {
            snap_note_to_mask(note, self.scale_root_pc(), self.scale_mask())
        } else {
            note
        }
    }

    /// Snap an XM note byte to a GRID's scale (supports custom scales).
    pub fn grid_snap_note(&self, grid: &GridDevice, note: u8) -> u8 {
        let mask = self.scale_mask_at(grid.scale_idx());
        grid.snap_note_with_mask(mask, note)
    }

    /// Update the song-level scale and keep all GRID devices synchronized.
    pub fn set_song_scale(&mut self, root: u8, scale: usize, lock: bool) {
        let count = self.scale_count().max(1);
        self.scale_root = root % 12;
        self.scale = (scale % count) as u8;
        self.scale_lock = lock;
        for grid in &mut self.grids {
            grid.scale_root = self.scale_root;
            grid.scale = self.scale;
        }
        self.modified = true;
    }

    pub fn song_length(&self) -> usize {
        self.orders.len().max(1)
    }

    pub fn pattern_at(&self, idx: usize) -> Option<&Pattern> {
        self.patterns.get(idx)
    }

    pub fn pattern_at_mut(&mut self, idx: usize) -> Option<&mut Pattern> {
        self.patterns.get_mut(idx)
    }

    /// Delete one or more patterns, reindexing orders and arranger lane
    /// references. Order slots whose primary pattern is deleted are removed
    /// (if every slot is removed the song keeps a single order for the first
    /// remaining pattern), and arranger lane overrides that borrowed a deleted
    /// pattern fall back to Primary. At least one pattern must remain.
    pub fn delete_patterns(&mut self, indices: &[usize]) -> Result<PatternDelete, String> {
        let mut indices: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|&idx| idx < self.patterns.len())
            .collect();
        indices.sort_unstable();
        indices.dedup();
        if indices.is_empty() {
            return Err("No patterns selected to delete".to_string());
        }
        if indices.len() >= self.patterns.len() {
            return Err("At least one pattern must remain".to_string());
        }
        let old_len = self.patterns.len();
        let old_patterns = std::mem::take(&mut self.patterns);
        let mut pattern_map: Vec<Option<usize>> = vec![None; old_len];
        let mut keep = Vec::with_capacity(old_len - indices.len());
        let mut del_pos = 0usize;
        for (old_idx, pat) in old_patterns.into_iter().enumerate() {
            if del_pos < indices.len() && indices[del_pos] == old_idx {
                del_pos += 1;
            } else {
                pattern_map[old_idx] = Some(keep.len());
                keep.push(pat);
            }
        }
        self.patterns = keep;

        // Rebuild orders and arranger slots together so surviving slots stay
        // aligned with their lane overrides.
        let old_orders = std::mem::take(&mut self.orders);
        let old_slots = self.arranger.take().map(|arr| arr.slots);
        let channels = self.channels;
        let mut new_orders: Vec<u16> = Vec::with_capacity(old_orders.len());
        let mut new_slots: Vec<Vec<LaneRef>> = Vec::new();
        let mut order_map: Vec<Option<usize>> = vec![None; old_orders.len()];
        let mut removed_orders: Vec<usize> = Vec::new();
        for (old_slot, &old_pat) in old_orders.iter().enumerate() {
            let Some(new_pat) = pattern_map.get(old_pat as usize).copied().flatten() else {
                removed_orders.push(old_slot);
                continue;
            };
            order_map[old_slot] = Some(new_orders.len());
            new_orders.push(new_pat as u16);
            if let Some(slots) = old_slots.as_ref() {
                let mut lane = vec![LaneRef::Primary; channels];
                if let Some(old_lane) = slots.get(old_slot) {
                    for (ch, target) in lane.iter_mut().enumerate().take(old_lane.len()) {
                        *target = match old_lane[ch] {
                            LaneRef::Pattern(p) => pattern_map
                                .get(p as usize)
                                .copied()
                                .flatten()
                                .map(|new_p| LaneRef::Pattern(new_p as u16))
                                .unwrap_or(LaneRef::Primary),
                            other => other,
                        };
                    }
                }
                new_slots.push(lane);
            }
        }
        if new_orders.is_empty() {
            // Every order slot referenced a deleted pattern. Keep the song
            // playable with one order for the first remaining pattern.
            new_orders.push(0);
            if old_slots.is_some() {
                new_slots = vec![vec![LaneRef::Primary; channels]];
            }
        }
        self.orders = new_orders;
        if old_slots.is_some() {
            self.arranger = Some(Arranger { slots: new_slots });
        }
        if self.restart_pos as usize >= self.orders.len() {
            self.restart_pos = 0;
        }
        self.sanitize_arranger();
        self.modified = true;
        Ok(PatternDelete {
            deleted: indices,
            pattern_map,
            order_map,
            removed_orders,
        })
    }

    /// Current pattern number played at an order position.
    pub fn pattern_for_order(&self, order: usize) -> usize {
        self.orders
            .get(order)
            .copied()
            .unwrap_or(0)
            .min(self.patterns.len().saturating_sub(1) as u16) as usize
    }

    /// Get a cell at an absolute order position.
    pub fn cell_at_order(&self, order: usize, row: usize, channel: usize) -> Cell {
        let p = self.pattern_for_order(order);
        self.pattern_at(p)
            .map(|pat| pat.get(row, channel, self.channels))
            .unwrap_or_default()
    }

    /// Lane source for a slot/channel. Missing or identity entries report
    /// `Primary`.
    pub fn lane_ref(&self, slot: usize, channel: usize) -> LaneRef {
        let Some(arr) = self.arranger.as_ref() else {
            return LaneRef::Primary;
        };
        let Some(lane) = arr.slots.get(slot).and_then(|l| l.get(channel)).copied() else {
            return LaneRef::Primary;
        };
        match lane {
            LaneRef::Pattern(p) => {
                if (p as usize) < self.patterns.len() && p as usize != self.pattern_for_order(slot)
                {
                    LaneRef::Pattern(p)
                } else {
                    LaneRef::Primary
                }
            }
            other => other,
        }
    }

    /// Set a slot/channel lane and canonicalize: a reference to the slot's
    /// primary pattern becomes `Primary`, and an identity matrix drops back to
    /// `None` so normal songs stay XM-native. Returns true when effective state
    /// changed.
    pub fn set_lane_ref(&mut self, slot: usize, channel: usize, lane: LaneRef) -> bool {
        if slot >= self.orders.len() || channel >= self.channels {
            return false;
        }
        let primary = self.pattern_for_order(slot);
        let lane = match lane {
            LaneRef::Pattern(p) if (p as usize) >= self.patterns.len() || p as usize == primary => {
                LaneRef::Primary
            }
            other => other,
        };
        if self.lane_ref(slot, channel) == lane {
            return false;
        }
        let slots = self.orders.len();
        let channels = self.channels;
        let arr = self
            .arranger
            .get_or_insert_with(|| Arranger::identity(slots, channels));
        arr.sync(slots, channels);
        arr.slots[slot][channel] = lane;
        let any_override = arr
            .slots
            .iter()
            .flatten()
            .any(|l| !matches!(l, LaneRef::Primary));
        if !any_override {
            self.arranger = None;
        }
        true
    }

    pub fn arranger_override_count(&self) -> usize {
        let Some(arr) = self.arranger.as_ref() else {
            return 0;
        };
        let mut count = 0;
        for slot in 0..self.orders.len().min(arr.slots.len()) {
            for ch in 0..self.channels {
                if self.lane_ref(slot, ch) != LaneRef::Primary {
                    count += 1;
                }
            }
        }
        count
    }

    pub fn slot_has_overrides(&self, slot: usize) -> bool {
        (0..self.channels).any(|ch| self.lane_ref(slot, ch) != LaneRef::Primary)
    }

    pub fn has_arranger_overrides(&self) -> bool {
        self.arranger_override_count() > 0
    }

    /// Count non-empty cells in a slot after applying lane overrides (used by
    /// Jam cards and summaries).
    pub fn slot_event_count(&self, slot: usize) -> usize {
        if !self.slot_has_overrides(slot) {
            let pat = self.pattern_for_order(slot);
            return self
                .pattern_at(pat)
                .map(|p| p.cells.iter().filter(|c| !c.is_empty()).count())
                .unwrap_or(0);
        }
        let rows = self
            .pattern_at(self.pattern_for_order(slot))
            .map(|p| p.rows)
            .unwrap_or(0);
        let mut count = 0;
        for ch in 0..self.channels {
            for row in 0..rows {
                if !self.arranger_cell(slot, ch, row).is_empty() {
                    count += 1;
                }
            }
        }
        count
    }

    /// Resolve the pattern cell that plays for a slot/channel/row, honoring
    /// lane overrides. Slot length always follows the slot's primary pattern;
    /// shorter source lanes read as empty rows and longer ones are clipped.
    pub fn arranger_cell(&self, slot: usize, channel: usize, row: usize) -> Cell {
        match self.lane_ref(slot, channel) {
            LaneRef::Primary => self.cell_at_order(slot, row, channel),
            LaneRef::Off => Cell::default(),
            LaneRef::Pattern(p) => self
                .pattern_at(p as usize)
                .map(|pat| pat.get(row, channel, self.channels))
                .unwrap_or_default(),
        }
    }

    /// Keep arranger slot/lane dimensions matched to orders and channels.
    /// Does not canonicalize identity state; call `sanitize_arranger` for that.
    pub fn arranger_sync(&mut self) {
        if let Some(arr) = self.arranger.as_mut() {
            arr.sync(self.orders.len(), self.channels);
        }
    }

    /// Insert an arranger slot alongside an order edit. When `copy_from` is
    /// Some, that slot's lanes are duplicated; otherwise the new slot starts
    /// as Primary lanes. Does nothing if the module has no arranger yet.
    pub fn arranger_insert_slot(&mut self, insert_at: usize, copy_from: Option<usize>) {
        let slots = self.orders.len();
        let channels = self.channels;
        let Some(arr) = self.arranger.as_mut() else {
            return;
        };
        arr.sync(slots, channels);
        let lanes = copy_from
            .and_then(|i| arr.slots.get(i).cloned())
            .unwrap_or_else(|| vec![LaneRef::Primary; channels]);
        let at = insert_at.min(arr.slots.len());
        arr.slots.insert(at, lanes);
    }

    pub fn arranger_remove_slot(&mut self, idx: usize) {
        if let Some(arr) = self.arranger.as_mut() {
            if idx < arr.slots.len() {
                arr.slots.remove(idx);
            }
        }
    }

    pub fn arranger_swap_slots(&mut self, a: usize, b: usize) {
        if let Some(arr) = self.arranger.as_mut() {
            if a < arr.slots.len() && b < arr.slots.len() {
                arr.slots.swap(a, b);
            }
        }
    }

    /// Drop invalid/non-effective lanes and remove the arranger layer entirely
    /// when every lane is Primary.
    pub fn sanitize_arranger(&mut self) {
        let Some(mut arr) = self.arranger.take() else {
            return;
        };
        arr.sync(self.orders.len(), self.channels);
        let mut any = false;
        for slot in 0..arr.slots.len() {
            let primary = self.pattern_for_order(slot);
            for ch in 0..self.channels {
                let lane = arr.slots[slot][ch];
                let norm = match lane {
                    LaneRef::Pattern(p)
                        if (p as usize) >= self.patterns.len() || p as usize == primary =>
                    {
                        LaneRef::Primary
                    }
                    other => {
                        if matches!(other, LaneRef::Pattern(_) | LaneRef::Off) {
                            any = true;
                        }
                        other
                    }
                };
                arr.slots[slot][ch] = norm;
            }
        }
        if any {
            self.arranger = Some(arr);
        }
    }

    /// Produce a standard XM/MOD-compatible module by materializing each
    /// arranger slot into a full pattern and remapping orders. Source patterns
    /// are kept; identical resolved slots dedupe against existing patterns and
    /// each other. Fails with a clear message when the 256-pattern limit would
    /// be exceeded.
    pub fn flatten_arrangement(&self) -> std::result::Result<Module, String> {
        if self.arranger.is_none() || !self.has_arranger_overrides() {
            let mut out = self.clone();
            out.arranger = None;
            return Ok(out);
        }
        let mut out = self.clone();
        out.arranger = None;
        let mut patterns = self.patterns.clone();
        let mut orders: Vec<u16> = Vec::with_capacity(self.orders.len());
        for slot in 0..self.orders.len() {
            let primary = self.pattern_for_order(slot);
            if !self.slot_has_overrides(slot) {
                orders.push(primary as u16);
                continue;
            }
            let rows = self
                .pattern_at(primary)
                .map(|p| p.rows)
                .unwrap_or(DEFAULT_ROWS);
            let channels = self.channels.max(1);
            let mut resolved = Pattern::new(rows, channels);
            for ch in 0..channels {
                for row in 0..rows {
                    resolved.set(row, ch, channels, self.arranger_cell(slot, ch, row));
                }
            }
            if let Some(idx) = patterns
                .iter()
                .position(|p| p.rows == resolved.rows && p.cells == resolved.cells)
            {
                orders.push(idx as u16);
            } else {
                if patterns.len() >= MAX_PATTERNS {
                    return Err(format!(
                        "Arranger flattening needs more than {} patterns; remove overrides or save a .loomtrak project",
                        MAX_PATTERNS
                    ));
                }
                let idx = patterns.len();
                patterns.push(resolved);
                orders.push(idx as u16);
            }
        }
        out.patterns = patterns;
        out.orders = orders;
        out.sanitize();
        Ok(out)
    }

    /// Number of patterns that are non-empty or referenced.
    pub fn used_patterns(&self) -> usize {
        self.patterns.len()
    }

    pub fn instrument(&self, number: u8) -> Option<&Instrument> {
        if number == 0 {
            return None;
        }
        self.instruments.get((number - 1) as usize)
    }

    pub fn instrument_mut(&mut self, number: u8) -> Option<&mut Instrument> {
        if number == 0 {
            return None;
        }
        self.instruments.get_mut((number - 1) as usize)
    }

    /// Highest non-empty instrument slot (0-based index).
    pub fn highest_instrument_index(&self) -> Option<usize> {
        self.instruments
            .iter()
            .rposition(|i| !i.is_empty() || !i.name.is_empty())
    }

    /// Highest instrument referenced by any cell of any pattern (0-based).
    pub fn highest_used_instrument_in_patterns(&self) -> Option<usize> {
        let mut highest: Option<usize> = None;
        for pattern in &self.patterns {
            for cell in &pattern.cells {
                if cell.instrument > 0 {
                    let idx = (cell.instrument - 1) as usize;
                    if idx < MAX_INSTRUMENTS {
                        highest = Some(highest.map_or(idx, |h| h.max(idx)));
                    }
                }
            }
        }
        highest
    }

    /// Highest pattern index referenced by the order list.
    pub fn highest_order_pattern(&self) -> usize {
        self.orders.iter().copied().max().unwrap_or(0) as usize
    }

    /// Approximate song duration in seconds at the initial tempo (for display).
    pub fn rough_duration_secs(&self) -> f32 {
        let ticks_per_row = self.speed.max(1) as f32;
        let bpm = self.bpm.clamp(MIN_BPM, MAX_BPM) as f32;
        let sec_per_tick = 2.5 / bpm;
        let mut total_ticks = 0.0f32;
        for &p in &self.orders {
            let rows = self.pattern_at(p as usize).map(|x| x.rows).unwrap_or(0) as f32;
            total_ticks += rows * ticks_per_row;
        }
        total_ticks * sec_per_tick
    }

    /// Look up the sample to play for an instrument number and XM note byte.
    pub fn sample_for(&self, instrument: u8, note: u8) -> Option<(&Sample, usize, usize)> {
        let ins_idx = (instrument.checked_sub(1)?) as usize;
        let ins = self.instruments.get(ins_idx)?;
        let smp_idx = ins.sample_for_note(note)?;
        let smp = ins.samples.get(smp_idx)?;
        if smp.data.is_empty() {
            return None;
        }
        Some((smp, smp_idx, ins_idx))
    }

    /// Pattern editor lanes: every visible channel inline, plus one placeholder
    /// lane for a collapsed group (its fold header). An expanded group owns no
    /// lane of its own: its member channels sit next to each other and its
    /// name is drawn as a spanning banner above them.
    pub fn pattern_lanes(&self) -> Vec<PatternLane> {
        let total = self.channels.clamp(1, MAX_CHANNELS);
        let mut lanes = Vec::new();
        let mut ch = 0usize;
        let mut groups: Vec<(usize, &ChannelGroup)> = self
            .channel_groups
            .iter()
            .enumerate()
            .filter(|(_, g)| g.count > 0 && g.start < total)
            .collect();
        groups.sort_by_key(|(_, g)| g.start);
        for (gi, g) in groups {
            let start = g.start.min(total);
            let end = g.start.saturating_add(g.count).min(total);
            if start >= total || end <= ch || end <= start {
                continue;
            }
            while ch < start {
                lanes.push(PatternLane::Channel(ch));
                ch += 1;
            }
            if g.collapsed {
                lanes.push(PatternLane::Group(gi));
            } else {
                for c in ch..end {
                    lanes.push(PatternLane::Channel(c));
                }
            }
            ch = end;
        }
        while ch < total {
            lanes.push(PatternLane::Channel(ch));
            ch += 1;
        }
        lanes
    }

    /// Index of the group containing `channel`, if any.
    pub fn channel_group_at(&self, channel: usize) -> Option<usize> {
        self.channel_groups
            .iter()
            .position(|g| channel >= g.start && channel < g.start + g.count)
    }

    /// Visible channel numbers in Pattern editor order.
    pub fn visible_pattern_channels(&self) -> Vec<usize> {
        self.pattern_lanes()
            .into_iter()
            .filter_map(|lane| match lane {
                PatternLane::Channel(ch) => Some(ch),
                PatternLane::Group(_) => None,
            })
            .collect()
    }

    /// Visible channel numbers in a window of `PAT_VISIBLE_CHANNELS` lanes.
    pub fn visible_channels_in_lane_window(&self, start_lane: usize, lanes: usize) -> Vec<usize> {
        self.pattern_lanes()
            .into_iter()
            .skip(start_lane)
            .take(lanes)
            .filter_map(|lane| match lane {
                PatternLane::Channel(ch) => Some(ch),
                PatternLane::Group(_) => None,
            })
            .collect()
    }

    /// Canonicalize groups after channel resizes or loading: clamp ranges to
    /// the channel count, sort by start, drop empty/overlapping entries.
    pub fn sanitize_channel_groups(&mut self) {
        let total = self.channels.clamp(1, MAX_CHANNELS);
        let mut groups = std::mem::take(&mut self.channel_groups);
        for g in &mut groups {
            g.start = g.start.min(total);
            g.count = g.count.min(total.saturating_sub(g.start));
            g.name = g.name.trim().chars().take(MAX_GROUP_NAME_CHARS).collect();
        }
        groups.retain(|g| g.count > 0 && g.start < total);
        groups.sort_by_key(|g| g.start);
        let mut result: Vec<ChannelGroup> = Vec::new();
        let mut next_free = 0usize;
        for mut g in groups {
            if g.start < next_free {
                continue;
            }
            if g.name.is_empty() {
                g.name = format!("GROUP {}", result.len() + 1);
            }
            next_free = g.start + g.count;
            result.push(g);
            if result.len() >= MAX_CHANNEL_GROUPS {
                break;
            }
        }
        self.channel_groups = result;
    }

    /// INSTRUMENTS sidebar lanes: group headers plus member instrument rows
    /// when expanded (or only the header when collapsed), with ungrouped
    /// instruments inline.
    pub fn instrument_lanes(&self) -> Vec<InstrumentLane> {
        let total = self.instruments.len().min(MAX_INSTRUMENTS).max(1);
        let mut lanes = Vec::new();
        let mut idx = 0usize;
        let mut groups: Vec<(usize, &InstrumentGroup)> = self
            .instrument_groups
            .iter()
            .enumerate()
            .filter(|(_, g)| g.count > 0 && g.start < total)
            .collect();
        groups.sort_by_key(|(_, g)| g.start);
        for (gi, g) in groups {
            let start = g.start.min(total);
            let end = g.start.saturating_add(g.count).min(total);
            if start >= total || end <= idx || end <= start {
                continue;
            }
            while idx < start {
                lanes.push(InstrumentLane::Instrument(idx));
                idx += 1;
            }
            lanes.push(InstrumentLane::Group(gi));
            if !g.collapsed {
                for i in idx..end {
                    lanes.push(InstrumentLane::Instrument(i));
                }
            }
            idx = end;
        }
        while idx < total {
            lanes.push(InstrumentLane::Instrument(idx));
            idx += 1;
        }
        lanes
    }

    /// Index of the instrument group containing `instrument`, if any.
    pub fn instrument_group_at(&self, instrument: usize) -> Option<usize> {
        self.instrument_groups
            .iter()
            .position(|g| instrument >= g.start && instrument < g.start + g.count)
    }

    /// Move instrument slot `from` to the boundary `insert_before` (old slot
    /// order, 0..=slots) and optionally change its group membership to
    /// `target_group` (`None` = ungrouped). Reorders slots, keeps every
    /// instrument group contiguous, remaps pattern cells and GRID columns so
    /// playback/export stay identical, and returns the slot permutation used.
    pub fn move_instrument_slot(
        &mut self,
        from: usize,
        insert_before: usize,
        target_group: Option<usize>,
    ) -> Result<InstrumentMove, String> {
        let total = self.instruments.len().min(MAX_INSTRUMENTS);
        if total == 0 {
            return Err("No instruments to move".to_string());
        }
        if from >= total {
            return Err("Instrument slot out of range".to_string());
        }
        if let Some(gi) = target_group {
            if gi >= self.instrument_groups.len() {
                return Err("Instrument group not found".to_string());
            }
        }
        let before = insert_before.min(total);
        let old_groups = self.instrument_groups.clone();
        let old_group_of: Vec<Option<usize>> = (0..total)
            .map(|slot| self.instrument_group_at(slot))
            .collect();

        // New slot order: remove the dragged slot, then insert it at the old
        // boundary (adjusted for the removal).
        let mut new_order: Vec<usize> = (0..total).filter(|&i| i != from).collect();
        let insert_at = if from < before { before - 1 } else { before };
        new_order.insert(insert_at, from);

        // New group membership per old slot: only the dragged slot changes.
        let mut group_of = old_group_of.clone();
        group_of[from] = target_group;

        // Recompute contiguous ranges; reject if any group would split.
        let mut new_groups = Vec::with_capacity(old_groups.len());
        for (gi, old) in old_groups.iter().enumerate() {
            let mut start = None;
            let mut last = 0usize;
            let mut count = 0usize;
            for (new_pos, &old_id) in new_order.iter().enumerate() {
                if group_of[old_id] == Some(gi) {
                    if start.is_none() {
                        start = Some(new_pos);
                    }
                    last = new_pos;
                    count += 1;
                }
            }
            if let Some(start) = start {
                if last + 1 - start != count {
                    return Err("Instrument groups would become non-contiguous".to_string());
                }
                let mut group = old.clone();
                group.start = start;
                group.count = count;
                new_groups.push(group);
            }
        }

        let order_changed = new_order
            .iter()
            .enumerate()
            .any(|(new_pos, &old)| new_pos != old);
        let membership_changed = old_group_of[from] != target_group;
        let mut slot_map: Vec<u8> = (0..=MAX_INSTRUMENTS).map(|i| i as u8).collect();
        for (new_pos, &old_id) in new_order.iter().enumerate() {
            slot_map[old_id + 1] = (new_pos + 1) as u8;
        }
        let new_slot = new_order
            .iter()
            .position(|&old_id| old_id == from)
            .unwrap_or(from);
        if !order_changed && !membership_changed {
            return Ok(InstrumentMove {
                new_slot,
                slot_map,
                changed: false,
            });
        }

        // Move instrument data into the new slot order without cloning sample
        // payloads.
        let old_len = self.instruments.len();
        let mut old_slots: Vec<Option<Instrument>> = std::mem::take(&mut self.instruments)
            .into_iter()
            .map(Some)
            .collect();
        let mut new_instruments = Vec::with_capacity(old_len);
        for pos in 0..old_len {
            let take_pos = if pos < total { new_order[pos] } else { pos };
            new_instruments.push(
                old_slots[take_pos]
                    .take()
                    .expect("instrument slot permutation covers each slot once"),
            );
        }
        self.instruments = new_instruments;
        self.instrument_groups = new_groups;
        self.sanitize_instrument_groups();

        // Remap every stored instrument reference through the permutation.
        for pat in &mut self.patterns {
            for cell in &mut pat.cells {
                let ins = cell.instrument as usize;
                if ins > 0 && ins <= MAX_INSTRUMENTS {
                    cell.instrument = slot_map[ins];
                }
            }
        }
        for grid in &mut self.grids {
            for ins in &mut grid.columns {
                let n = *ins as usize;
                if n > 0 && n <= MAX_INSTRUMENTS {
                    *ins = slot_map[n];
                }
            }
        }
        self.modified = true;
        Ok(InstrumentMove {
            new_slot,
            slot_map,
            changed: true,
        })
    }

    /// Visible instrument slot indices in sidebar order.
    pub fn visible_instruments(&self) -> Vec<usize> {
        self.instrument_lanes()
            .into_iter()
            .filter_map(|lane| match lane {
                InstrumentLane::Instrument(i) => Some(i),
                InstrumentLane::Group(_) => None,
            })
            .collect()
    }

    /// Canonicalize instrument groups after loading: clamp ranges to the
    /// instrument slots, sort by start, drop empty/overlapping entries.
    pub fn sanitize_instrument_groups(&mut self) {
        let total = self.instruments.len().min(MAX_INSTRUMENTS).max(1);
        let mut groups = std::mem::take(&mut self.instrument_groups);
        for g in &mut groups {
            g.start = g.start.min(total);
            g.count = g.count.min(total.saturating_sub(g.start));
            g.name = g.name.trim().chars().take(MAX_GROUP_NAME_CHARS).collect();
        }
        groups.retain(|g| g.count > 0 && g.start < total);
        groups.sort_by_key(|g| g.start);
        let mut result: Vec<InstrumentGroup> = Vec::new();
        let mut next_free = 0usize;
        for mut g in groups {
            if g.start < next_free {
                continue;
            }
            if g.name.is_empty() {
                g.name = format!("GROUP {}", result.len() + 1);
            }
            next_free = g.start + g.count;
            result.push(g);
            if result.len() >= MAX_INSTRUMENT_GROUPS {
                break;
            }
        }
        self.instrument_groups = result;
    }

    /// Clamp/drop invalid GRID instruments and overlap after channel changes
    /// or loading. Grids are sorted by channel span; overlapping devices are
    /// dropped rather than merged so editing ownership stays unambiguous.
    pub fn sanitize_grids(&mut self) {
        let channels = self.channels.clamp(1, MAX_CHANNELS);
        let mut grids = std::mem::take(&mut self.grids);
        for grid in &mut grids {
            if grid.base_channel >= channels {
                grid.columns.clear();
                continue;
            }
            grid.columns.truncate(channels - grid.base_channel);
            if grid.columns.is_empty() {
                continue;
            }
            grid.name = grid
                .name
                .trim()
                .chars()
                .take(MAX_GROUP_NAME_CHARS)
                .collect();
            if grid.name.is_empty() {
                grid.name = "GRID".into();
            }
            for ins in &mut grid.columns {
                *ins = (*ins).clamp(1, MAX_INSTRUMENTS as u8);
            }
            grid.notes.resize(grid.columns.len(), DEFAULT_GRID_NOTE);
            for note in &mut grid.notes {
                if !(1..=96).contains(note) {
                    *note = DEFAULT_GRID_NOTE;
                }
            }
            grid.scale_root %= 12;
            if grid.scale as usize >= JAM_SCALES.len() + MAX_CUSTOM_SCALES {
                grid.scale = 0;
            }
        }
        grids.retain(|g| !g.columns.is_empty());
        grids.sort_by_key(|g| g.base_channel);
        let mut kept: Vec<GridDevice> = Vec::with_capacity(grids.len());
        for grid in grids {
            let g_start = grid.base_channel;
            let g_end = grid.end_channel();
            let overlaps = kept.iter().any(|k| {
                let k_start = k.base_channel;
                let k_end = k.end_channel();
                g_start < k_end && g_end > k_start
            });
            if !overlaps {
                kept.push(grid);
            }
        }
        self.grids = kept;
    }

    /// Normalize/repair invariants after loading untrusted files.
    pub fn sanitize(&mut self) {
        self.channels = self.channels.clamp(1, MAX_CHANNELS);
        if self.patterns.is_empty() {
            self.patterns
                .push(Pattern::new(DEFAULT_ROWS, self.channels));
        }
        if self.patterns.len() > MAX_PATTERNS {
            self.patterns.truncate(MAX_PATTERNS);
        }
        for pat in &mut self.patterns {
            pat.rows = pat.rows.clamp(1, MAX_ROWS);
            let needed = pat.rows * self.channels;
            if pat.cells.len() < needed {
                pat.cells.resize(needed, Cell::default());
            } else if pat.cells.len() > needed {
                pat.cells.truncate(needed);
            }
        }
        if self.instruments.len() < MAX_INSTRUMENTS {
            self.instruments
                .resize_with(MAX_INSTRUMENTS, Instrument::default);
        } else if self.instruments.len() > MAX_INSTRUMENTS {
            self.instruments.truncate(MAX_INSTRUMENTS);
        }
        if self.orders.is_empty() {
            self.orders.push(0);
        }
        if self.orders.len() > MAX_ORDERS {
            self.orders.truncate(MAX_ORDERS);
        }
        let max_pat = self.patterns.len() as u16 - 1;
        for o in &mut self.orders {
            if *o > max_pat {
                *o = 0;
            }
        }
        self.sanitize_arranger();
        self.sanitize_channel_groups();
        self.sanitize_instrument_groups();
        self.custom_scales.truncate(MAX_CUSTOM_SCALES);
        for cs in &mut self.custom_scales {
            *cs = cs.clone().sanitized();
        }
        self.sanitize_grids();
        let max_scales = self.scale_count();
        self.scale_root %= 12;
        if self.scale as usize >= max_scales {
            self.scale = 0;
        }
        for grid in &mut self.grids {
            if grid.scale as usize >= max_scales {
                grid.scale = 0;
            }
        }
        self.restart_pos = self
            .restart_pos
            .min(self.orders.len().saturating_sub(1) as u16);

        for i in 0..MAX_CHANNELS {
            self.channel_send_a[i] = self.channel_send_a[i].min(100);
            self.channel_send_b[i] = self.channel_send_b[i].min(100);
            self.channel_filter[i] = self.channel_filter[i].min(100);
            self.channel_duck[i] = self.channel_duck[i].sanitized();
        }
        self.send_buses = self.send_buses.sanitized();
        self.mixer = self.mixer.sanitized();
        self.automation.truncate(MAX_AUTOMATION_LANES);
        let channels = self.channels.max(1);
        self.automation = self
            .automation
            .drain(..)
            .map(|lane| {
                let mut lane = lane.sanitized();
                lane.channel = lane.channel.min((channels - 1).min(MAX_CHANNELS - 1) as u8);
                lane
            })
            .filter(|lane| !lane.points.is_empty())
            .collect();
        for m in &mut self.macros {
            *m = m.sanitized();
        }
        self.midi_map.truncate(MAX_MIDI_MAPPINGS);
        for m in &mut self.midi_map {
            *m = m.sanitized();
        }
        self.speed = self.speed.clamp(1, MAX_SPEED);
        self.bpm = self.bpm.clamp(MIN_BPM, MAX_BPM);
        for ins in &mut self.instruments {
            ins.samples.truncate(MAX_SAMPLES_PER_INSTRUMENT);
            for s in &mut ins.samples {
                s.volume = s.volume.min(64);
                // Only copy-on-write a freshly loaded buffer when it actually
                // contains a non-finite sample.
                s.data.sanitize_finite();
                if s.loop_type != LoopType::None {
                    let len = s.data.frames();
                    let ls = s.loop_start as usize;
                    if ls >= len {
                        s.loop_start = 0;
                        s.loop_length = 0;
                        s.loop_type = LoopType::None;
                    } else if ls.saturating_add(s.loop_length as usize) > len {
                        s.loop_length = (len - ls).min(u32::MAX as usize) as u32;
                    }
                    if s.loop_length < 2 {
                        s.loop_type = LoopType::None;
                    }
                }
            }
            for v in ins.sample_map.iter_mut() {
                if *v as usize >= ins.samples.len() {
                    *v = 0;
                }
            }
            ins.vol_env = sanitize_envelope(&ins.vol_env);
            ins.pan_env = sanitize_envelope(&ins.pan_env);
        }
    }
}

fn sanitize_envelope(env: &Envelope) -> Envelope {
    let mut e = env.clone();
    e.points.truncate(MAX_ENVELOPE_POINTS);
    let mut prev_tick = 0u16;
    for p in &mut e.points {
        p.0 = p.0.clamp(prev_tick, 0x7FFF);
        prev_tick = p.0;
        p.1 = p.1.min(64);
    }
    if e.points.is_empty() {
        e.sustain = 0;
        e.loop_start = 0;
        e.loop_end = 0;
    } else {
        let last = (e.points.len() - 1) as u8;
        e.sustain = e.sustain.min(last);
        e.loop_start = e.loop_start.min(last);
        e.loop_end = e.loop_end.clamp(e.loop_start, last);
    }
    e
}

/// A compact description of a module used by `loomtrak info`.
pub fn describe_module(m: &Module) -> String {
    let used_inst = m.highest_instrument_index().map(|i| i + 1).unwrap_or(0);
    format!(
        "{} | {} ch | {} patterns | {} orders | {} instruments | {} ticks/row {} BPM | {}",
        if m.name.is_empty() {
            "(untitled)"
        } else {
            &m.name
        },
        m.channels,
        m.patterns.len(),
        m.orders.len(),
        used_inst,
        m.speed,
        m.bpm,
        if m.linear() { "linear" } else { "Amiga" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_names() {
        assert_eq!(note_to_string(0), "...");
        assert_eq!(note_to_string(1), "C-0");
        assert_eq!(note_to_string(2), "C#0");
        assert_eq!(note_to_string(13), "C-1");
        assert_eq!(note_to_string(49), "C-4");
        assert_eq!(note_to_string(96), "B-7");
        assert_eq!(note_to_string(NOTE_OFF), "OFF");
    }

    #[test]
    fn effect_letters_round_trip() {
        for e in 0..=9u8 {
            assert_eq!(effect_from_char(effect_to_char(e)), Some(e));
        }
        for e in [
            0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x14, 0x15, 0x19, 0x1B, 0x1D, 0x21,
            0x22, 0x23,
        ] {
            assert_eq!(effect_from_char(effect_to_char(e)), Some(e));
        }
        assert_eq!(effect_from_char('&'), None);
    }

    #[test]
    fn volume_labels() {
        let mut c = Cell::default();
        assert_eq!(c.volume_label(), ['.', '.']);
        c.volume = 0x10;
        assert_eq!(c.volume_label(), ['0', '0']);
        c.volume = 0x50;
        assert_eq!(c.volume_label(), ['4', '0']);
        c.volume = 0x6F;
        assert_eq!(c.volume_label(), ['D', 'F']);
        c.volume = 0xF1;
        assert_eq!(c.volume_label(), ['T', '1']);
    }

    #[test]
    fn arranger_lanes_resolve_and_flatten_into_patterns() {
        let mut m = Module::new(2);
        m.patterns[0].resize_rows(4, 2);
        m.patterns.push(Pattern::new(4, 2));
        m.orders = vec![0];
        m.patterns[0].set(
            0,
            0,
            2,
            Cell {
                note: 49,
                instrument: 1,
                ..Cell::default()
            },
        );
        m.patterns[1].set(
            0,
            1,
            2,
            Cell {
                note: 55,
                ..Cell::default()
            },
        );
        assert!(!m.has_arranger_overrides());
        assert_eq!(m.arranger_cell(0, 1, 0).note, 0);
        // Override ch 1 from pattern 1 and mute ch 0.
        m.set_lane_ref(0, 1, LaneRef::Pattern(1));
        m.set_lane_ref(0, 0, LaneRef::Off);
        assert_eq!(m.arranger_override_count(), 2);
        assert_eq!(m.arranger_cell(0, 0, 0).note, 0);
        assert_eq!(m.arranger_cell(0, 1, 0).note, 55);
        // Explicitly pointing at the primary pattern canonicalizes to Primary.
        m.set_lane_ref(0, 0, LaneRef::Primary);
        m.set_lane_ref(0, 1, LaneRef::Pattern(0));
        assert!(!m.has_arranger_overrides());
        assert!(m.arranger.is_none());

        m.set_lane_ref(0, 1, LaneRef::Pattern(1));
        let flat = m.flatten_arrangement().unwrap();
        assert!(flat.arranger.is_none());
        assert_eq!(flat.orders.len(), 1);
        let resolved_idx = flat.orders[0] as usize;
        let pat = flat.pattern_at(resolved_idx).unwrap();
        assert_eq!(pat.get(0, 0, 2).note, 49);
        assert_eq!(pat.get(0, 1, 2).note, 55);
        // Second slot without overrides still uses the source pattern directly.
        m.orders.push(1);
        let flat2 = m.flatten_arrangement().unwrap();
        assert_eq!(flat2.orders.len(), 2);
        assert_eq!(flat2.pattern_for_order(1), 1);
        assert_eq!(
            flat2
                .pattern_at(flat2.pattern_for_order(0))
                .unwrap()
                .get(0, 1, 2)
                .note,
            55
        );
    }

    #[test]
    fn arranger_slot_sync_and_canonicalization() {
        let mut m = Module::new(3);
        m.patterns.push(Pattern::new(64, 3));
        m.orders = vec![0, 1];
        assert!(m.set_lane_ref(1, 2, LaneRef::Pattern(0)));
        assert_eq!(m.lane_ref(1, 2), LaneRef::Pattern(0));
        // Copy-insert duplicates lanes; a blank new-pattern slot starts Primary.
        m.arranger_insert_slot(2, Some(1));
        m.orders.insert(2, 1);
        assert_eq!(m.lane_ref(1, 2), LaneRef::Pattern(0));
        assert_eq!(m.lane_ref(2, 2), LaneRef::Pattern(0));
        m.arranger_insert_slot(1, None);
        m.orders.insert(1, 1);
        assert_eq!(m.lane_ref(1, 2), LaneRef::Primary);
        assert_eq!(m.lane_ref(2, 2), LaneRef::Pattern(0));
        assert_eq!(m.lane_ref(3, 2), LaneRef::Pattern(0));
        // Removing slots keeps the remaining lanes aligned.
        m.arranger_remove_slot(3);
        m.orders.remove(3);
        m.sanitize_arranger();
        assert_eq!(m.arranger_override_count(), 1);
        let _ = m.set_lane_ref(2, 2, LaneRef::Primary);
        assert!(m.arranger.is_none());
        // Growing channels pads lanes with Primary and shrinking truncates.
        m.set_lane_ref(0, 1, LaneRef::Off);
        m.channels = 4;
        m.patterns[0].resize_channels(4, 3);
        m.patterns[1].resize_channels(4, 3);
        m.arranger_sync();
        assert_eq!(m.lane_ref(0, 3), LaneRef::Primary);
        m.channels = 3;
        m.arranger_sync();
        m.sanitize_arranger();
        assert_eq!(m.arranger_override_count(), 1);
    }

    #[test]
    fn flatten_reports_pattern_limit() {
        let mut m = Module::new(2);
        m.patterns.clear();
        for i in 0..MAX_PATTERNS {
            let mut pat = Pattern::new(4, 2);
            pat.set(
                0,
                0,
                2,
                Cell {
                    effect: FX_SET_PANNING,
                    param: i as u8,
                    ..Cell::default()
                },
            );
            pat.set(
                0,
                1,
                2,
                Cell {
                    effect: FX_SET_PANNING,
                    param: 255u8.wrapping_sub(i as u8),
                    ..Cell::default()
                },
            );
            m.patterns.push(pat);
        }
        m.orders = vec![0];
        m.set_lane_ref(0, 1, LaneRef::Pattern(1));
        assert!(m.flatten_arrangement().is_err());
    }

    #[test]
    fn move_instrument_slot_remaps_refs_and_keeps_groups_contiguous() {
        let mut m = Module::new(4);
        for (i, name) in ["A", "B", "C", "D", "E", "F", "G"].iter().enumerate() {
            m.instruments[i].name = (*name).into();
        }
        m.instrument_groups = vec![
            InstrumentGroup {
                name: "FIRST".into(),
                start: 0,
                count: 3,
                collapsed: false,
            },
            InstrumentGroup {
                name: "SECOND".into(),
                start: 5,
                count: 2,
                collapsed: false,
            },
        ];
        m.grids.push(GridDevice {
            name: "FIRST".into(),
            base_channel: 0,
            columns: vec![1, 2, 3],
            notes: vec![DEFAULT_GRID_NOTE; 3],
            scale_root: 0,
            scale: 0,
        });
        m.patterns[0].set(
            0,
            0,
            4,
            Cell {
                note: 49,
                instrument: 4,
                ..Cell::default()
            },
        );
        m.patterns[0].set(
            1,
            0,
            4,
            Cell {
                note: 50,
                instrument: 2,
                ..Cell::default()
            },
        );
        m.patterns[0].set(
            2,
            0,
            4,
            Cell {
                note: 51,
                instrument: 6,
                ..Cell::default()
            },
        );

        // Move ungrouped slot 4 (I04 'D') into FIRST before I02.
        let mv = m.move_instrument_slot(3, 1, Some(0)).unwrap();
        assert!(mv.changed);
        assert_eq!(mv.new_slot, 1);
        let names: Vec<&str> = m.instruments[..7].iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["A", "D", "B", "C", "E", "F", "G"]);
        assert_eq!(
            (
                m.instrument_groups[0].name.as_str(),
                m.instrument_groups[0].start,
                m.instrument_groups[0].count
            ),
            ("FIRST", 0, 4)
        );
        assert_eq!(
            (
                m.instrument_groups[1].name.as_str(),
                m.instrument_groups[1].start,
                m.instrument_groups[1].count
            ),
            ("SECOND", 5, 2)
        );
        assert_eq!(m.patterns[0].get(0, 0, 4).instrument, 2);
        assert_eq!(m.patterns[0].get(1, 0, 4).instrument, 3);
        assert_eq!(m.patterns[0].get(2, 0, 4).instrument, 6);
        assert_eq!(m.grids[0].columns, vec![1, 3, 4]);

        // Move I02 (now 'D' at index 1) from FIRST into SECOND (append).
        let mv2 = m.move_instrument_slot(1, 7, Some(1)).unwrap();
        assert!(mv2.changed);
        assert_eq!(mv2.new_slot, 6);
        assert_eq!(m.instruments[6].name, "D");
        assert_eq!(
            (m.instrument_groups[0].start, m.instrument_groups[0].count),
            (0, 3)
        );
        assert_eq!(
            (m.instrument_groups[1].start, m.instrument_groups[1].count),
            (4, 3)
        );

        // Dropping in the same place/group is a no-op.
        let noop = m.move_instrument_slot(0, 1, Some(0)).unwrap();
        assert!(!noop.changed);
        assert_eq!(m.instruments[0].name, "A");
    }

    fn pcm_module() -> Module {
        let mut m = Module::new(1);
        m.instruments[0] = Instrument {
            sample_map: [0; 96],
            samples: vec![Sample {
                name: "tone".into(),
                data: vec![0.25; 1024].into(),
                ..Sample::default()
            }],
            ..Instrument::default()
        };
        m
    }

    #[test]
    fn pcm_is_shared_by_clones_and_copied_only_on_write() {
        let m = pcm_module();
        let mut copy = m.clone();
        let (a, b) = (
            &m.instruments[0].samples[0].data,
            &copy.instruments[0].samples[0].data,
        );
        assert!(a.ptr_eq(b), "module clones must share sample buffers");
        assert!(a.is_shared());
        assert_eq!(a, b);
        // Reads never copy.
        assert_eq!(copy.instruments[0].samples[0].data.peak(), 0.25);
        assert!(a.ptr_eq(&copy.instruments[0].samples[0].data));
        // The first write through one holder detaches only that holder.
        let sample = &mut copy.instruments[0].samples[0];
        sample.data.raw_mut()[0] = -1.0;
        sample.data.reverse();
        assert!(!a.ptr_eq(&copy.instruments[0].samples[0].data));
        assert!(!a.is_shared());
        assert_eq!(
            a.raw()[0],
            0.25,
            "the snapshot keeps the audio it was taken with"
        );
        assert_eq!(copy.instruments[0].samples[0].data.raw()[0], 0.25);
        assert_eq!(copy.instruments[0].samples[0].data.raw()[1023], -1.0);
        assert_ne!(a, &copy.instruments[0].samples[0].data);
        // Whole-buffer replacement and truncation also leave others untouched.
        copy.instruments[0].samples[0].data.truncate(10);
        assert_eq!(copy.instruments[0].samples[0].data.frames(), 10);
        assert_eq!(a.frames(), 1024);
        assert_eq!(a.heap_bytes(), 1024 * 4);
    }

    #[test]
    fn pcm_stereo_storage_roundtrips_and_edits_frames() {
        let mut pcm = Pcm::from_interleaved_stereo(vec![1.0, -1.0, 0.5, 0.0, -0.5, 0.25]);
        assert!(pcm.is_stereo());
        assert_eq!(pcm.channels(), 2);
        assert_eq!(pcm.frames(), 3);
        assert_eq!(pcm.peak_lr(), (1.0, 1.0));
        assert_eq!(pcm.to_mono_vec(), vec![0.0, 0.25, -0.125]);

        pcm.scale_side(0.0);
        assert_eq!(
            pcm.stereo_slice().unwrap(),
            &[0.0, 0.0, 0.25, 0.25, -0.125, -0.125]
        );
        let mut wide = Pcm::from_interleaved_stereo(vec![0.5, 0.0]);
        assert!(wide.scale_side(2.0));
        assert!((wide.stereo_slice().unwrap()[0] - 0.75).abs() < 1e-6);
        assert!((wide.stereo_slice().unwrap()[1] + 0.25).abs() < 1e-7);

        let mut ms = Pcm::from_interleaved_stereo(vec![0.8, 0.2, -0.4, 0.6]);
        assert!(ms.ms_encode());
        assert!((ms.stereo_slice().unwrap()[0] - 0.5).abs() < 1e-6);
        assert!((ms.stereo_slice().unwrap()[1] - 0.3).abs() < 1e-6);
        assert!(ms.ms_decode());
        for (got, want) in ms.stereo_slice().unwrap().iter().zip([0.8, 0.2, -0.4, 0.6]) {
            assert!((got - want).abs() < 1e-6, "{got} vs {want}");
        }

        let mut pcm = Pcm::from_interleaved_stereo(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        pcm.reverse();
        assert_eq!(pcm.stereo_slice().unwrap(), &[5.0, 6.0, 3.0, 4.0, 1.0, 2.0]);
        pcm.crop(1, 2);
        assert_eq!(pcm.stereo_slice().unwrap(), &[3.0, 4.0]);
        pcm.swap_channels();
        assert_eq!(pcm.stereo_slice().unwrap(), &[4.0, 3.0]);
        pcm.truncate(1);
        assert_eq!(pcm.frames(), 1);

        let mut mono = Pcm::from_vec(vec![0.1, 0.2]);
        assert!(!mono.swap_channels());
        assert!(!mono.ms_encode());
        assert!(!mono.downmix_to_mono());
        assert_eq!(mono.mono_slice().unwrap(), &[0.1, 0.2]);

        let mut down = Pcm::from_interleaved_stereo(vec![1.0, 0.0, -1.0, 1.0]);
        assert!(down.downmix_to_mono());
        assert!(down.is_mono());
        assert_eq!(down.mono_slice().unwrap(), &[0.5, 0.0]);
    }

    #[test]
    fn pattern_resizing_preserves_cells() {
        let mut p = Pattern::new(64, 4);
        let mut c = Cell::default();
        c.note = 49;
        p.set(10, 2, 4, c);
        p.resize_channels(8, 4);
        assert_eq!(p.get(10, 2, 8), c);
        assert!(p.get(10, 4, 8).is_empty());
        p.resize_rows(32, 8);
        assert_eq!(p.get(10, 2, 8), c);
        assert_eq!(p.cells.len(), 32 * 8);
    }

    #[test]
    fn transpose_note_in_scale_mask_steps_through_scale_degrees() {
        let minor = mask_from_intervals(&[0, 2, 3, 5, 7, 8, 10]);
        // C-4 (49) up one degree -> D-4 (51), up again -> Eb-4 (52).
        assert_eq!(transpose_note_in_scale_mask(49, 1, 0, minor), Some(51));
        assert_eq!(transpose_note_in_scale_mask(49, 2, 0, minor), Some(52));
        // D-4 down one degree -> C-4, down again -> Bb-3 (47).
        assert_eq!(transpose_note_in_scale_mask(51, -1, 0, minor), Some(49));
        assert_eq!(transpose_note_in_scale_mask(51, -2, 0, minor), Some(47));
        // An out-of-scale C#-4 (50) snaps to the first scale note in that direction.
        assert_eq!(transpose_note_in_scale_mask(50, 1, 0, minor), Some(51));
        assert_eq!(transpose_note_in_scale_mask(50, -1, 0, minor), Some(49));
        // Leaving 1..=96 yields None instead of wrapping.
        assert_eq!(transpose_note_in_scale_mask(1, -1, 0, minor), None);
        assert_eq!(transpose_note_in_scale_mask(96, 1, 0, minor), None);
        assert_eq!(transpose_note_in_scale_mask(0, 1, 0, minor), None);
    }
    #[test]
    fn delete_patterns_removes_referencing_orders_and_remaps_lanes() {
        let mut m = Module::new(2);
        m.patterns.clear();
        for _ in 0..4 {
            m.patterns.push(Pattern::new(16, m.channels));
        }
        m.patterns[3].set(
            0,
            0,
            2,
            Cell {
                note: 49,
                ..Cell::default()
            },
        );
        m.orders = vec![0, 1, 2, 0];
        m.arranger = Some(Arranger {
            slots: vec![vec![LaneRef::Primary; m.channels]; 4],
        });
        m.arranger.as_mut().unwrap().slots[2][0] = LaneRef::Pattern(3);
        m.restart_pos = 3;
        let res = m.delete_patterns(&[0]).unwrap();
        assert_eq!(res.deleted, vec![0]);
        assert_eq!(res.pattern_map, vec![None, Some(0), Some(1), Some(2)]);
        assert_eq!(res.removed_orders, vec![0, 3]);
        assert_eq!(res.order_map, vec![None, Some(0), Some(1), None]);
        assert_eq!(m.patterns.len(), 3);
        assert_eq!(m.orders, vec![0, 1]);
        assert_eq!(m.patterns[2].get(0, 0, 2).note, 49);
        // Old slot 2 is now slot 1; its lane borrowed old P03 -> new P02.
        assert_eq!(m.lane_ref(1, 0), LaneRef::Pattern(2));
        assert_eq!(m.restart_pos, 0);
    }

    #[test]
    fn delete_patterns_resets_lane_only_references() {
        let mut m = Module::new(2);
        m.patterns.clear();
        for _ in 0..3 {
            m.patterns.push(Pattern::new(16, m.channels));
        }
        m.orders = vec![0, 1];
        m.arranger = Some(Arranger {
            slots: vec![vec![LaneRef::Primary; m.channels]; 2],
        });
        m.arranger.as_mut().unwrap().slots[0][0] = LaneRef::Pattern(2);
        let res = m.delete_patterns(&[2]).unwrap();
        assert_eq!(res.removed_orders, Vec::<usize>::new());
        assert_eq!(res.order_map, vec![Some(0), Some(1)]);
        assert_eq!(m.patterns.len(), 2);
        assert_eq!(m.orders, vec![0, 1]);
        assert_eq!(m.lane_ref(0, 0), LaneRef::Primary);
    }

    #[test]
    fn delete_patterns_keeps_one_order_when_all_slots_are_removed() {
        let mut m = Module::new(2);
        m.patterns.clear();
        for _ in 0..2 {
            m.patterns.push(Pattern::new(16, m.channels));
        }
        m.orders = vec![0, 0, 0];
        let res = m.delete_patterns(&[0]).unwrap();
        assert_eq!(res.removed_orders, vec![0, 1, 2]);
        assert_eq!(res.order_map, vec![None, None, None]);
        assert_eq!(m.patterns.len(), 1);
        assert_eq!(m.orders, vec![0]);
    }

    #[test]
    fn delete_patterns_refuses_when_no_pattern_would_remain() {
        let mut m = Module::new(2);
        m.patterns.clear();
        m.patterns.push(Pattern::new(16, m.channels));
        m.orders = vec![0];
        let err = m.delete_patterns(&[0]).unwrap_err();
        assert!(err.contains("At least one pattern must remain"));
        assert_eq!(m.patterns.len(), 1);
        assert_eq!(m.orders, vec![0]);
    }
}
