//! Scales, custom scales, note spelling and scale-snapping helpers.

use super::*;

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
