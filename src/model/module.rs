//! Top-level `Module` song state and its editing/sanitizing operations.

use std::path::PathBuf;

use super::*;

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
