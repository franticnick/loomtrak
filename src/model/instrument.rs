//! Instruments/layers, patterns, arranger lanes, groups and GRID device model.

use super::*;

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
