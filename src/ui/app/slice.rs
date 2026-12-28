//! Sample slicing dialog: planning, preview state, and applying slices into a
//! merged instrument or a GRID-ready instrument group.

use super::*;

use minifb::Key;

/// Beat-grid divisions: label + length in beats (1/16 note .. 1 bar).
pub const SLICE_GRID_DIVS: [(&str, f32); 5] = [
    ("1/16", 0.25),
    ("1/8", 0.5),
    ("1/4", 1.0),
    ("1/2", 2.0),
    ("1 BAR", 4.0),
];

enum SliceOutcome {
    Merged {
        slot: usize,
        count: usize,
    },
    Group {
        group_idx: usize,
        start: usize,
        count: usize,
        group_name: String,
        grid: Option<(usize, String, usize, usize)>,
    },
    Layers {
        slot: usize,
        first: usize,
        count: usize,
    },
}

impl App {
    fn slice_source_snapshot(&self, slot: usize, sample: usize) -> Option<(Sample, String, u32)> {
        let eng = self.lock();
        let ins = eng.module.instruments.get(slot)?;
        let smp = ins.samples.get(sample)?.clone();
        Some((smp, ins.name.clone(), u32::from(eng.module.bpm.max(1))))
    }

    fn slice_source_len(&self, slot: usize, sample: usize) -> Option<usize> {
        let eng = self.lock();
        eng.module
            .instruments
            .get(slot)
            .and_then(|ins| ins.samples.get(sample))
            .map(|s| s.frames())
    }

    fn slice_base_short(source: &Sample, ins_name: &str) -> String {
        let base = if !source.name.trim().is_empty() {
            source.name.trim()
        } else if !ins_name.trim().is_empty() {
            ins_name.trim()
        } else {
            "Sample"
        };
        base.chars().take(16).collect()
    }

    fn slice_group_name(module: &Module, base_short: &str) -> String {
        let taken = |name: &str| {
            module
                .instrument_groups
                .iter()
                .any(|g| g.name.eq_ignore_ascii_case(name))
                || module
                    .channel_groups
                    .iter()
                    .any(|g| g.name.eq_ignore_ascii_case(name))
        };
        let base: String = format!("{base_short} SLC")
            .chars()
            .take(MAX_GROUP_NAME_CHARS)
            .collect();
        if !taken(&base) {
            return base;
        }
        for n in 2usize.. {
            let suffix = format!(" {n}");
            let stem_len = MAX_GROUP_NAME_CHARS.saturating_sub(suffix.chars().count());
            let stem: String = base.chars().take(stem_len).collect();
            let candidate = format!("{stem}{suffix}");
            if !taken(&candidate) {
                return candidate;
            }
        }
        unreachable!()
    }

    /// First free contiguous instrument-slot range of `count` slots that does
    /// not touch the source slot or an existing instrument group.
    fn slice_group_slots(module: &Module, source_slot: usize, count: usize) -> Option<usize> {
        let total = module.instruments.len().min(MAX_INSTRUMENTS);
        if count == 0 || count > total {
            return None;
        }
        let covered = |slot: usize| {
            module.instrument_groups.iter().any(|g| {
                let end = g.start.saturating_add(g.count);
                slot >= g.start && slot < end
            })
        };
        for start in 0..=total - count {
            let ok = (start..start + count).all(|slot| {
                slot != source_slot && module.instruments[slot].is_unused_slot() && !covered(slot)
            });
            if ok {
                return Some(start);
            }
        }
        None
    }

    pub fn open_sample_slice(&mut self) {
        self.open_sample_slice_with_destination(SliceDestinationUi::InstrumentGroup);
    }

    /// Open the Slice dialog after recording a new layer in the current
    /// instrument; default to splitting it into layers in that instrument.
    pub fn open_sample_slice_for_layer(&mut self) {
        self.open_sample_slice_with_destination(SliceDestinationUi::LayersInInstrument);
    }

    /// Open the Slice dialog from GRID setup for the selected audio sample,
    /// defaulting to a new Instrument Group + GRID (honoring the setup target
    /// start channel). Applying lands in the new GRID; Esc returns to setup.
    pub fn open_sample_slice_for_grid(&mut self) {
        self.open_sample_slice();
        if !matches!(self.dialog, Some(Dialog::SampleSlice(_))) {
            return;
        }
        let target = self.grid_target_channel;
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            st.destination = SliceDestinationUi::InstrumentGroup;
            st.create_grid = true;
            st.grid_base_channel = target;
        }
        self.recompute_sample_slice();
        self.set_status(
            "Slice to GRID: click a slice to select/audition, Del removes it; Enter builds Group + GRID",
        );
    }

    fn open_sample_slice_with_destination(&mut self, destination: SliceDestinationUi) {
        let slot = (self.selected_instrument.max(1) - 1) as usize;
        let sample = self.selected_sample;
        let Some(len) = self.slice_source_len(slot, sample) else {
            self.set_status("No sample selected");
            return;
        };
        if len < crate::sample_edit::MIN_SLICE_FRAMES {
            self.set_status("Sample is too short to slice");
            return;
        }
        let selection = self
            .wave_sel
            .filter(|(a, b)| *a < *b && *b <= len && b - a >= crate::sample_edit::MIN_SLICE_FRAMES);
        let use_selection = selection.is_some();
        let (region_start, region_end) = selection.unwrap_or((0, len));
        {
            let mut eng = self.lock();
            eng.stop_preview();
        }
        self.slice_preview = None;
        self.dialog = Some(Dialog::SampleSlice(SampleSliceState {
            slot,
            sample,
            selection,
            use_selection,
            region_start,
            region_end,
            mode: SliceModeUi::Transient,
            sensitivity: 5.0,
            max_slices: crate::sample_edit::MAX_SLICE_COUNT,
            grid_div: 4,
            equal_parts: 4,
            normalize: false,
            zero_snap: true,
            edge_fade: true,
            destination,
            create_grid: true,
            manual_markers: Vec::new(),
            bounds: Vec::new(),
            slices: Vec::new(),
            slices_customized: false,
            selected_slice: None,
            grid_base_channel: None,
            valid: false,
            message: String::new(),
        }));
        self.slice_sensitivity_drag = None;
        self.recompute_sample_slice();
        self.set_status(
            "Slice: 1-4/Tab mode  Left/Right value  R region  N normalize  Z zero-snap  F fade  D destination  G grid  Del remove slice  Enter slice  Esc cancel",
        );
    }

    /// Recompute slice boundaries, destination feasibility, and the summary
    /// message for the open Slice dialog.
    pub(super) fn recompute_sample_slice(&mut self) {
        let Some(Dialog::SampleSlice(st)) = self.dialog.as_ref() else {
            return;
        };
        let mut st = st.clone();
        let old_bounds = st.bounds.clone();
        let old_slices = st.slices.clone();
        let Some((source, ins_name, bpm)) = self.slice_source_snapshot(st.slot, st.sample) else {
            st.bounds.clear();
            st.slices.clear();
            st.slices_customized = false;
            st.selected_slice = None;
            st.valid = false;
            st.message = "Sample is no longer available.".into();
            self.dialog = Some(Dialog::SampleSlice(st));
            self.slice_preview_reconcile(&old_bounds, &old_slices);
            return;
        };
        let len = source.frames();
        let (rs, re) = if st.use_selection {
            st.selection.unwrap_or((0, len))
        } else {
            (0, len)
        };
        let rs = rs.min(len);
        let re = re.min(len).max(rs);
        st.region_start = rs;
        st.region_end = re;
        let region_frames = re - rs;
        if region_frames < 2 {
            st.bounds = vec![rs, re];
            st.slices = vec![(rs, re)];
            st.slices_customized = false;
            st.selected_slice = None;
            st.valid = false;
            st.message = "Region is too short to slice.".into();
            self.dialog = Some(Dialog::SampleSlice(st));
            self.slice_preview_reconcile(&old_bounds, &old_slices);
            return;
        }
        let mut pcm = source.data.clone();
        pcm.crop(rs, re);
        let native_rate = crate::sample_edit::sample_native_rate(source.rel_note, source.finetune);
        let mut rel_bounds: Vec<usize> = match st.mode {
            SliceModeUi::Transient => crate::sample_edit::transient_slice_bounds(
                &pcm,
                native_rate,
                st.sensitivity,
                st.max_slices,
            ),
            SliceModeUi::Grid => {
                let idx = st.grid_div.min(SLICE_GRID_DIVS.len() - 1);
                let beat_frames = 60.0 / bpm.max(1) as f32 * native_rate;
                let step = ((beat_frames * SLICE_GRID_DIVS[idx].1).round() as usize).max(1);
                crate::sample_edit::grid_slice_bounds(region_frames, step)
            }
            SliceModeUi::Equal => {
                crate::sample_edit::equal_slice_bounds(region_frames, st.equal_parts)
            }
            SliceModeUi::Manual => {
                // Keep manually placed markers inside the region and separated
                // by at least MIN_SLICE_FRAMES.
                let mut markers: Vec<usize> = st
                    .manual_markers
                    .iter()
                    .copied()
                    .filter(|m| *m > rs && *m < re)
                    .collect();
                markers.sort_unstable();
                markers.dedup();
                let mut filtered = Vec::with_capacity(markers.len());
                let mut prev = rs;
                for m in markers {
                    if m >= prev + crate::sample_edit::MIN_SLICE_FRAMES
                        && re >= m + crate::sample_edit::MIN_SLICE_FRAMES
                    {
                        filtered.push(m);
                        prev = m;
                    }
                }
                st.manual_markers = filtered.clone();
                let mut bounds = Vec::with_capacity(filtered.len() + 2);
                bounds.push(0usize);
                bounds.extend(filtered.into_iter().map(|m| m - rs));
                bounds.push(region_frames);
                bounds
            }
        };
        if st.zero_snap {
            let radius = ((native_rate * 0.002).round() as usize).clamp(16, 512);
            rel_bounds =
                crate::sample_edit::snap_bounds_to_zero_crossings(&pcm, &rel_bounds, radius);
        }
        st.bounds = rel_bounds.into_iter().map(|b| b + rs).collect();
        if st.mode == SliceModeUi::Manual {
            st.manual_markers = st
                .bounds
                .iter()
                .skip(1)
                .take(st.bounds.len().saturating_sub(2))
                .copied()
                .collect();
        }

        // Keep a manually edited slice list (after Delete) while the
        // detected bounds are unchanged; a new partition rebuilds it.
        let bounds_changed = st.bounds != old_bounds;
        if !st.slices_customized || bounds_changed {
            st.slices = st.bounds.windows(2).map(|w| (w[0], w[1])).collect();
            st.slices_customized = false;
            if bounds_changed {
                st.selected_slice = None;
            }
        }
        if st.slices.iter().any(|&(a, b)| a >= b || a < rs || b > re) {
            st.slices = st.bounds.windows(2).map(|w| (w[0], w[1])).collect();
            st.slices_customized = false;
            st.selected_slice = None;
        }
        st.selected_slice = st.selected_slice.filter(|&i| i < st.slices.len());

        let slice_count = st.slices.len();
        let base_short = Self::slice_base_short(&source, &ins_name);
        let mut valid = true;
        let message;
        if slice_count < 2 {
            valid = false;
            message = match st.mode {
                SliceModeUi::Transient => {
                    "No transients detected - turn SENSITIVITY up or try BEAT GRID / EQUAL PARTS.".into()
                }
                SliceModeUi::Grid => {
                    "Region is shorter than one grid step - pick a smaller step or widen the region.".into()
                }
                SliceModeUi::Equal => "Region is too short for equal slices.".into(),
                SliceModeUi::Manual => {
                    "Need at least 2 slices - click the waveform to add a marker.".into()
                }
            };
        } else if slice_count > crate::sample_edit::MAX_SLICE_COUNT {
            valid = false;
            message = format!(
                "{slice_count} slices exceeds the {}-slice limit - use a larger step, fewer parts, or a narrower region.",
                crate::sample_edit::MAX_SLICE_COUNT
            );
        } else {
            let module = self.lock().module.clone();
            match st.destination {
                SliceDestinationUi::MergedInstrument => {
                    if Self::first_empty_instrument_except(&module, Some(st.slot)).is_none() {
                        valid = false;
                        message =
                            "All 128 instrument slots are in use - clear a slot first.".into();
                    } else {
                        let name: String = format!("{base_short} SLC").chars().take(22).collect();
                        message = format!(
                            "{slice_count} slice(s) -> instrument '{name}' mapped from C-4"
                        );
                    }
                }
                SliceDestinationUi::LayersInInstrument => {
                    let existing = module
                        .instruments
                        .get(st.slot)
                        .map(|i| i.samples.len())
                        .unwrap_or(0);
                    if existing == 0 || st.sample >= existing {
                        valid = false;
                        message =
                            "Source layer is no longer available - close and reopen Slice.".into();
                    } else {
                        let capacity = MAX_SAMPLES_PER_INSTRUMENT.saturating_sub(existing - 1);
                        if slice_count > capacity {
                            valid = false;
                            message = format!(
                                "Instrument I{:02X} has room for {capacity} slice layer(s) after replacing this layer - need {slice_count}; delete layers or use MERGED INSTRUMENT.",
                                st.slot + 1
                            );
                        } else {
                            message = format!(
                                "{slice_count} slice(s) -> {slice_count} layer(s) in I{:02X} (replaces source, mapped from C-4)",
                                st.slot + 1
                            );
                        }
                    }
                }
                SliceDestinationUi::InstrumentGroup => {
                    if module.instrument_groups.len() >= MAX_INSTRUMENT_GROUPS {
                        valid = false;
                        message = format!(
                            "Instrument group limit reached ({MAX_INSTRUMENT_GROUPS}) - ungroup or choose MERGED INSTRUMENT."
                        );
                    } else if let Some(start) =
                        Self::slice_group_slots(&module, st.slot, slice_count)
                    {
                        let group_name = Self::slice_group_name(&module, &base_short);
                        if st.create_grid {
                            let base_ch = st.grid_base_channel.unwrap_or(module.channels.max(1));
                            if base_ch + slice_count > MAX_CHANNELS {
                                valid = false;
                                message = format!(
                                    "GRID needs {slice_count} channels starting at CH{:02} (limit CH{:02}) - choose MERGED INSTRUMENT or fewer slices.",
                                    base_ch + 1,
                                    MAX_CHANNELS
                                );
                            } else {
                                message = format!(
                                    "{slice_count} slice(s) -> group '{group_name}' (I{:02X}-I{:02X}) + GRID CH{:02}-CH{:02}",
                                    start + 1,
                                    start + slice_count,
                                    base_ch + 1,
                                    base_ch + slice_count
                                );
                            }
                        } else {
                            message = format!(
                                "{slice_count} slice(s) -> group '{group_name}' (I{:02X}-I{:02X})",
                                start + 1,
                                start + slice_count
                            );
                        }
                    } else {
                        valid = false;
                        message = format!(
                            "Need {slice_count} free consecutive instrument slots for a group - choose MERGED INSTRUMENT or free slots."
                        );
                    }
                }
            }
        }
        st.valid = valid;
        st.message = message;
        self.dialog = Some(Dialog::SampleSlice(st));
        self.slice_preview_reconcile(&old_bounds, &old_slices);
    }

    pub fn slice_set_mode(&mut self, idx: usize) {
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            let next = SliceModeUi::from_index(idx);
            if next != st.mode {
                if next == SliceModeUi::Manual
                    && st.manual_markers.is_empty()
                    && st.bounds.len() >= 3
                {
                    st.manual_markers = st.bounds[1..st.bounds.len() - 1].to_vec();
                }
                st.mode = next;
                st.slices_customized = false;
            }
        }
        self.recompute_sample_slice();
    }

    /// Adjust the continuous transient sensitivity by `delta` (clamped to
    /// 1.0..=9.0 and quantized to 0.1).
    pub fn slice_adjust_sensitivity(&mut self, delta: f32) {
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            if st.mode != SliceModeUi::Transient {
                return;
            }
            st.sensitivity =
                crate::sample_edit::quantize_transient_sensitivity(st.sensitivity + delta);
            st.slices_customized = false;
        }
        self.recompute_sample_slice();
    }

    /// Set the continuous transient sensitivity directly (from a knob drag).
    pub fn slice_set_sensitivity(&mut self, value: f32) {
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            if st.mode != SliceModeUi::Transient {
                return;
            }
            st.sensitivity = crate::sample_edit::quantize_transient_sensitivity(value);
            st.slices_customized = false;
        }
        self.recompute_sample_slice();
    }

    pub fn slice_step_max_slices(&mut self, delta: i32) {
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            if st.mode != SliceModeUi::Transient {
                return;
            }
            st.max_slices = (st.max_slices as i32 + delta)
                .clamp(2, crate::sample_edit::MAX_SLICE_COUNT as i32)
                as usize;
            st.slices_customized = false;
        }
        self.recompute_sample_slice();
    }

    pub fn slice_step_grid_div(&mut self, delta: i32) {
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            if st.mode != SliceModeUi::Grid {
                return;
            }
            st.grid_div =
                (st.grid_div as i32 + delta).clamp(0, SLICE_GRID_DIVS.len() as i32 - 1) as usize;
            st.slices_customized = false;
        }
        self.recompute_sample_slice();
    }

    pub fn slice_step_equal_parts(&mut self, delta: i32) {
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            if st.mode != SliceModeUi::Equal {
                return;
            }
            st.equal_parts = (st.equal_parts as i32 + delta)
                .clamp(2, crate::sample_edit::MAX_SLICE_COUNT as i32)
                as usize;
            st.slices_customized = false;
        }
        self.recompute_sample_slice();
    }

    pub fn slice_toggle_region(&mut self) {
        let (slot, sample, selection, use_selection) = match self.dialog.as_ref() {
            Some(Dialog::SampleSlice(st)) if st.selection.is_some() => {
                (st.slot, st.sample, st.selection, !st.use_selection)
            }
            _ => return,
        };
        let len = self.slice_source_len(slot, sample).unwrap_or(0);
        let (rs, re) = if use_selection {
            selection.unwrap_or((0, len))
        } else {
            (0, len)
        };
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            st.use_selection = use_selection;
            st.region_start = rs;
            st.region_end = re;
            st.manual_markers.retain(|m| *m > rs && *m < re);
            st.slices_customized = false;
            st.selected_slice = None;
        }
        self.recompute_sample_slice();
    }

    pub fn slice_toggle_normalize(&mut self) {
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            st.normalize = !st.normalize;
        }
        self.recompute_sample_slice();
    }

    pub fn slice_toggle_zero_snap(&mut self) {
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            st.zero_snap = !st.zero_snap;
            st.slices_customized = false;
        }
        self.recompute_sample_slice();
    }

    /// Select a slice by index for removal (clicked slice-bar segment/waveform
    /// slice or programmatic selection).
    pub fn slice_select(&mut self, idx: usize) {
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            if idx < st.slices.len() {
                st.selected_slice = Some(idx);
            }
        }
    }

    /// Remove the selected slice from the plan. Its time span is dropped
    /// (skipped in the output) and the remaining slices keep their original
    /// audio and are renumbered. At least 2 slices must remain.
    pub fn slice_remove_selected(&mut self) {
        let Some(Dialog::SampleSlice(st)) = self.dialog.as_ref() else {
            return;
        };
        let count = st.slices.len();
        let Some(idx) = st.selected_slice else {
            self.set_status("Click a slice to select it, then Delete removes it");
            return;
        };
        if idx >= count {
            return;
        }
        if count <= 2 {
            self.set_status("At least 2 slices are required - cannot remove more");
            return;
        }
        self.stop_slice_preview_internal();
        let removed_no = idx + 1;
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            if idx < st.slices.len() {
                st.slices.remove(idx);
            }
            st.slices_customized = true;
            let remaining = st.slices.len();
            st.selected_slice = (remaining > 0).then_some(idx.min(remaining - 1));
        }
        self.recompute_sample_slice();
        let remaining = match self.dialog.as_ref() {
            Some(Dialog::SampleSlice(st)) => st.slices.len(),
            _ => 0,
        };
        self.set_status(format!(
            "Removed slice {removed_no} - {remaining} slice(s) left"
        ));
    }

    pub fn slice_toggle_edge_fade(&mut self) {
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            st.edge_fade = !st.edge_fade;
        }
        self.recompute_sample_slice();
    }

    pub fn slice_set_destination(&mut self, destination: usize) {
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            st.destination = SliceDestinationUi::from_index(destination);
        }
        self.recompute_sample_slice();
    }

    pub fn slice_toggle_create_grid(&mut self) {
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            if st.destination != SliceDestinationUi::InstrumentGroup {
                return;
            }
            st.create_grid = !st.create_grid;
        }
        self.recompute_sample_slice();
    }

    pub fn slice_cancel(&mut self) {
        self.slice_preview_stop();
        self.dialog = None;
        self.slice_sensitivity_drag = None;
        self.set_status("Slice cancelled");
    }

    /// Apply the current slice plan: slices become either one multi-sample
    /// instrument or one instrument per slice in a sidebar group, optionally
    /// followed by a GRID built from that group. All mutations share one undo
    /// snapshot.
    pub fn slice_confirm(&mut self) {
        self.slice_preview_stop();
        self.recompute_sample_slice();
        let Some(Dialog::SampleSlice(st)) = self.dialog.as_ref() else {
            return;
        };
        let st = st.clone();
        if !st.valid || st.slices.len() < 2 {
            return;
        }
        let Some((source, ins_name, _)) = self.slice_source_snapshot(st.slot, st.sample) else {
            return;
        };
        let len = source.frames();
        let spans: Vec<(usize, usize)> = st.slices.clone();
        if spans.len() < 2 || spans.iter().any(|&(a, b)| a >= b || b > len) {
            if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
                st.message = "Slice plan is out of date - reopen the Slice dialog.".into();
                st.valid = false;
            }
            return;
        }
        let slice_count = spans.len();
        let base_short = Self::slice_base_short(&source, &ins_name);
        let native_rate = crate::sample_edit::sample_native_rate(source.rel_note, source.finetune);
        let fade_frames = ((native_rate * 0.0015).round() as usize).max(1);
        let mut samples: Vec<Sample> = Vec::with_capacity(slice_count);
        for (i, &(a, b)) in spans.iter().enumerate() {
            let mut data = source.data.clone();
            data.crop(a, b);
            if st.edge_fade {
                let frames = data.frames();
                let n = fade_frames.min(frames / 2);
                if n > 0 {
                    data.fade_range(0, n, true);
                    data.fade_range(frames - n, frames, false);
                }
            }
            if st.normalize {
                let peak = data.peak();
                if peak > 1e-6 {
                    let gain = 0.95 / peak;
                    for sample in data.raw_mut() {
                        *sample = (*sample * gain).clamp(-1.0, 1.0);
                    }
                }
            }
            let name: String = format!("{base_short} {:02}", i + 1)
                .chars()
                .take(22)
                .collect();
            let rel_note = match st.destination {
                SliceDestinationUi::MergedInstrument | SliceDestinationUi::LayersInInstrument => {
                    source.rel_note.saturating_sub(i as i8)
                }
                SliceDestinationUi::InstrumentGroup => source.rel_note,
            };
            samples.push(Sample {
                name,
                data,
                volume: source.volume,
                finetune: source.finetune,
                panning: source.panning,
                rel_note,
                loop_start: 0,
                loop_length: 0,
                loop_type: LoopType::None,
                bits: source.bits,
                generator: None,
            });
        }

        let mut samples_slot = Some(samples);
        let (before, before_channels, result): (Module, usize, Result<SliceOutcome, String>) = {
            let mut eng = self.lock();
            let before = eng.module.clone();
            let before_channels = eng.module.channels;
            let result: Result<SliceOutcome, String> = (|| {
                let module = &mut eng.module;
                match st.destination {
                    SliceDestinationUi::MergedInstrument => {
                        let slices = samples_slot.take().unwrap_or_default();
                        let slot = Self::first_empty_instrument_except(module, Some(st.slot))
                            .ok_or_else(|| "All 128 instrument slots are in use".to_string())?;
                        let start_note = 48usize.min(96usize.saturating_sub(slices.len()));
                        let ins = &mut module.instruments[slot];
                        *ins = Instrument::default();
                        let mut added = 0usize;
                        for sample in slices {
                            if ins.add_sample(sample).is_none() {
                                break;
                            }
                            added += 1;
                        }
                        ins.sample_map = [0; 96];
                        for i in 0..added {
                            ins.sample_map[start_note + i] = i as u8;
                        }
                        ins.name = format!("{base_short} SLC").chars().take(22).collect();
                        module.modified = true;
                        Ok(SliceOutcome::Merged { slot, count: added })
                    }
                    SliceDestinationUi::LayersInInstrument => {
                        let slices = samples_slot.take().unwrap_or_default();
                        let slot = st.slot;
                        let ins = module.instruments.get_mut(slot).ok_or_else(|| {
                            "Source instrument is no longer available".to_string()
                        })?;
                        let existing = ins.samples.len();
                        if existing == 0 || st.sample >= existing {
                            return Err("Source layer is no longer available".into());
                        }
                        let count = slices.len();
                        if existing - 1 + count > MAX_SAMPLES_PER_INSTRUMENT {
                            return Err(format!(
                                "Instrument I{:02X} has room for {} slice layer(s) after replacing this layer - need {count}",
                                slot + 1,
                                MAX_SAMPLES_PER_INSTRUMENT.saturating_sub(existing - 1)
                            ));
                        }
                        let src_idx = st.sample;
                        let old_map = ins.sample_map;
                        let mut new_samples = Vec::with_capacity(existing - 1 + count);
                        let mut slices_opt = Some(slices);
                        for (i, smp) in ins.samples.iter().enumerate() {
                            if i == src_idx {
                                new_samples.extend(slices_opt.take().unwrap_or_default());
                            } else {
                                new_samples.push(smp.clone());
                            }
                        }
                        let mut new_map = [0u8; 96];
                        for (note, &old) in old_map.iter().enumerate() {
                            let old = old as usize;
                            let mapped = if old < src_idx {
                                old
                            } else if old == src_idx {
                                src_idx
                            } else {
                                old + count - 1
                            };
                            new_map[note] = mapped.min(new_samples.len().saturating_sub(1)) as u8;
                        }
                        let start_note = 48usize.min(96usize.saturating_sub(count));
                        for i in 0..count {
                            new_map[start_note + i] = (src_idx + i) as u8;
                        }
                        ins.samples = new_samples;
                        ins.sample_map = new_map;
                        module.modified = true;
                        Ok(SliceOutcome::Layers {
                            slot,
                            first: src_idx,
                            count,
                        })
                    }
                    SliceDestinationUi::InstrumentGroup => {
                        if module.instrument_groups.len() >= MAX_INSTRUMENT_GROUPS {
                            return Err(format!(
                                "Instrument group limit reached ({MAX_INSTRUMENT_GROUPS})"
                            ));
                        }
                        let start = Self::slice_group_slots(module, st.slot, slice_count)
                            .ok_or_else(|| {
                                format!(
                                    "Need {slice_count} free consecutive instrument slots for a group"
                                )
                            })?;
                        let group_name = Self::slice_group_name(module, &base_short);
                        let slices = samples_slot.take().unwrap_or_default();
                        for (i, sample) in slices.into_iter().enumerate() {
                            let name: String = format!("{base_short} {:02}", i + 1)
                                .chars()
                                .take(22)
                                .collect();
                            let ins = &mut module.instruments[start + i];
                            *ins = Instrument::default();
                            ins.name = name;
                            let _ = ins.add_sample(sample);
                            ins.sample_map = [0; 96];
                        }
                        module.instrument_groups.push(InstrumentGroup {
                            name: group_name.clone(),
                            start,
                            count: slice_count,
                            collapsed: false,
                        });
                        module.sanitize_instrument_groups();
                        let group_idx = module
                            .instrument_groups
                            .iter()
                            .position(|g| {
                                g.start == start && g.count == slice_count && g.name == group_name
                            })
                            .ok_or_else(|| "Could not create instrument group".to_string())?;
                        let grid = if st.create_grid {
                            let grid_idx = crate::grid::create_from_instrument_group(
                                module,
                                group_idx,
                                st.grid_base_channel,
                            )?;
                            let g = &module.grids[grid_idx];
                            Some((grid_idx, g.name.clone(), g.base_channel, g.columns.len()))
                        } else {
                            None
                        };
                        module.modified = true;
                        Ok(SliceOutcome::Group {
                            group_idx,
                            start,
                            count: slice_count,
                            group_name,
                            grid,
                        })
                    }
                }
            })();
            if result.is_err() {
                eng.module = before.clone().into();
            }
            (before, before_channels, result)
        };
        let outcome = match result {
            Ok(outcome) => outcome,
            Err(err) => {
                if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
                    st.message = err;
                    st.valid = false;
                }
                return;
            }
        };
        let undo_label = match &outcome {
            SliceOutcome::Merged { .. } => "slice sample",
            SliceOutcome::Group { grid: Some(_), .. } => "slice sample to group + GRID",
            SliceOutcome::Group { grid: None, .. } => "slice sample to group",
            SliceOutcome::Layers { .. } => "slice layer into layers",
        };
        self.record_module_undo_labeled(before, undo_label);
        self.dialog = None;
        self.slice_sensitivity_drag = None;
        self.wave_sel = None;
        self.env_point_sel = None;
        self.selected_field = None;
        self.num_edit = None;
        self.preview_cursor = None;
        self.preview_scrub_active = false;
        match outcome {
            SliceOutcome::Merged { slot, count } => {
                self.selected_instrument_group = None;
                self.instrument_sel = None;
                self.instrument_multi.clear();
                self.selected_group = None;
                self.apply_instrument_selection((slot + 1) as u8);
                self.selected_sample = 0;
                self.ensure_instrument_scroll();
                self.set_status(format!(
                    "Sliced into {count} samples in instrument {:02X} (mapped from C-4)",
                    slot + 1
                ));
            }
            SliceOutcome::Layers { slot, first, count } => {
                self.selected_instrument_group = None;
                self.instrument_sel = None;
                self.instrument_multi.clear();
                self.selected_group = None;
                self.apply_instrument_selection((slot + 1) as u8);
                self.selected_sample = first;
                self.reset_sample_view();
                self.ensure_instrument_scroll();
                self.screen = Screen::Instrument;
                self.set_status(format!(
                    "Sliced layer into {count} layers in I{:02X} (mapped from C-4)",
                    slot + 1
                ));
            }
            SliceOutcome::Group {
                group_idx,
                start,
                count,
                group_name,
                grid,
            } => {
                self.selected_instrument_group = None;
                self.instrument_sel = None;
                self.instrument_multi.clear();
                self.selected_group = None;
                self.apply_instrument_selection((start + 1) as u8);
                self.selected_instrument_group = Some(group_idx);
                self.selected_sample = 0;
                self.ensure_instrument_scroll();
                if let Some((grid_idx, gname, base, cols)) = grid {
                    self.stop_grid_preview_if_active();
                    self.grid_index = grid_idx;
                    self.grid_setup_mode = false;
                    self.grid_row = 0;
                    self.grid_col = 0;
                    self.grid_page = 0;
                    self.grid_col_scroll = 0;
                    self.grid_target_channel = None;
                    self.grid_sel = None;
                    self.grid_clip = None;
                    self.grid_drag_active = false;
                    self.grid_drag_moved = false;
                    self.grid_note_latch = false;
                    self.grid_paint = None;
                    self.grid_paint_note = None;
                    self.grid_palette_popup = None;
                    self.grid_note_picker = None;
                    self.grid_last_click = None;
                    self.grid_paint_drag = false;
                    self.grid_paint_last = None;
                    self.grid_paint_before = None;
                    self.grid_acid_view_override = None;
                    self.grid_acid_knob_drag = None;
                    self.grid_acid_note_drag = None;
                    self.grid_acid_lock_before = None;
                    self.screen = Screen::Grid;
                    let grid_msg =
                        Self::grid_create_status(before_channels, &gname, base, cols, false);
                    self.set_status(format!(
                        "Sliced into {count} instruments in group '{group_name}'; {grid_msg}"
                    ));
                } else {
                    self.set_status(format!(
                        "Sliced into {count} instruments in group '{group_name}' (I{:02X}-I{:02X})",
                        start + 1,
                        start + count
                    ));
                }
            }
        }
    }

    /// Start auditioning slice `idx` (0-based) through the engine's range
    /// preview. `sequence` auto-advances through the remaining slices.
    fn slice_preview_start(&mut self, idx: usize, sequence: bool) {
        let Some(Dialog::SampleSlice(st)) = self.dialog.as_ref() else {
            return;
        };
        let spans = st.slices.clone();
        let count = spans.len();
        if count == 0 {
            self.set_status("No slices to preview yet");
            return;
        }
        let idx = idx.min(count - 1);
        let (start, end) = spans[idx];
        if end <= start {
            return;
        }
        let ins = (st.slot + 1) as u8;
        let sample = st.sample;
        let started = {
            let mut eng = self.lock();
            eng.preview_sample_range(ins, sample, 49, start, end)
        };
        if started {
            self.slice_preview = Some(SlicePreviewState {
                slice: idx,
                sequence,
            });
            self.preview_active = false;
            self.sample_preview_active = false;
            self.pattern_preview_active = false;
            self.preview_note = None;
            self.midi_preview_owned = false;
            self.midi_active_note = None;
            self.preview_cursor = None;
            self.preview_scrub_active = false;
            if sequence {
                self.set_status(format!("Slice preview {}/{} - Space stops", idx + 1, count));
            } else {
                self.set_status(format!(
                    "Slice preview {}/{} - click slices or Space plays all",
                    idx + 1,
                    count
                ));
            }
        }
    }

    fn stop_slice_preview_internal(&mut self) -> bool {
        let had = self.slice_preview.take().is_some();
        if had {
            let mut eng = self.lock();
            eng.stop_preview();
        }
        had
    }

    /// Stop any Slice dialog audition and clear the waveform playhead.
    pub fn slice_preview_stop(&mut self) {
        if self.stop_slice_preview_internal()
            && self
                .status_message()
                .is_some_and(|s| s.starts_with("Slice preview"))
        {
            self.set_status("Slice preview stopped");
        }
    }

    /// Space / PLAY SLICES: toggle a sequential audition of every slice.
    pub fn slice_preview_toggle(&mut self) {
        if self.slice_preview.is_some() {
            self.slice_preview_stop();
        } else {
            self.slice_preview_start(0, true);
        }
    }

    /// Click a slice bar cell or waveform slice to audition just that slice.
    pub fn slice_preview_slice(&mut self, idx: usize) {
        self.slice_preview_start(idx, false);
    }

    fn slice_preview_reconcile(&mut self, old_bounds: &[usize], old_slices: &[(usize, usize)]) {
        let changed = match self.dialog.as_ref() {
            Some(Dialog::SampleSlice(st)) => st.bounds != old_bounds || st.slices != old_slices,
            _ => true,
        };
        if changed && self.slice_preview.is_some() {
            self.slice_preview_stop();
        }
    }

    /// Per-frame progression for sequential slice audition: when the engine
    /// finishes one slice, start the next, or clear the state after the last.
    pub fn update_slice_preview(&mut self) {
        let Some(preview) = self.slice_preview else {
            return;
        };
        let Some(Dialog::SampleSlice(st)) = self.dialog.as_ref() else {
            self.stop_slice_preview_internal();
            return;
        };
        let ins = (st.slot + 1) as u8;
        let sample = st.sample;
        let playing = {
            let eng = self.lock();
            eng.preview_sample_pos(ins, sample).is_some()
        };
        if playing {
            return;
        }
        if preview.sequence {
            let next = preview.slice + 1;
            let count = st.slices.len();
            if next < count {
                self.slice_preview_start(next, true);
            } else {
                self.slice_preview = None;
            }
        } else {
            self.slice_preview = None;
        }
    }

    /// Slice index whose active span contains pixel `x` in the Slice waveform.
    fn slice_index_at_x(&self, x: i32) -> Option<usize> {
        let Some(Dialog::SampleSlice(st)) = self.dialog.as_ref() else {
            return None;
        };
        if st.slices.is_empty() {
            return None;
        }
        let len = self.slice_source_len(st.slot, st.sample)?;
        if len == 0 {
            return None;
        }
        let (wx, _, ww, _) = slice_wave_rect();
        let frame = px_to_sample(x, wx, ww, len);
        st.slices
            .iter()
            .position(|&(start, end)| frame >= start && frame < end)
    }

    pub(crate) fn handle_sample_slice_key(&mut self, key: Key) {
        let mode = match self.dialog.as_ref() {
            Some(Dialog::SampleSlice(st)) => st.mode,
            _ => return,
        };
        match key {
            Key::Escape => self.slice_cancel(),
            Key::Enter => self.slice_confirm(),
            Key::Space => self.slice_preview_toggle(),
            Key::Left => match mode {
                SliceModeUi::Transient => {
                    self.slice_adjust_sensitivity(-crate::sample_edit::TRANSIENT_SENSITIVITY_STEP)
                }
                SliceModeUi::Grid => self.slice_step_grid_div(-1),
                SliceModeUi::Equal => self.slice_step_equal_parts(-1),
                SliceModeUi::Manual => {}
            },
            Key::Right => match mode {
                SliceModeUi::Transient => {
                    self.slice_adjust_sensitivity(crate::sample_edit::TRANSIENT_SENSITIVITY_STEP)
                }
                SliceModeUi::Grid => self.slice_step_grid_div(1),
                SliceModeUi::Equal => self.slice_step_equal_parts(1),
                SliceModeUi::Manual => {}
            },
            Key::Up => self.slice_step_max_slices(-1),
            Key::Down => self.slice_step_max_slices(1),
            Key::Tab => self.slice_set_mode((mode.index() + 1) % SliceModeUi::ALL.len()),
            Key::Key1 | Key::NumPad1 => self.slice_set_mode(0),
            Key::Key2 | Key::NumPad2 => self.slice_set_mode(1),
            Key::Key3 | Key::NumPad3 => self.slice_set_mode(2),
            Key::Key4 | Key::NumPad4 => self.slice_set_mode(3),
            Key::R => self.slice_toggle_region(),
            Key::N => self.slice_toggle_normalize(),
            Key::Z => self.slice_toggle_zero_snap(),
            Key::F => self.slice_toggle_edge_fade(),
            Key::D => {
                let next = match self.dialog.as_ref() {
                    Some(Dialog::SampleSlice(st)) => {
                        (st.destination.index() + 1) % SliceDestinationUi::ALL.len()
                    }
                    _ => return,
                };
                self.slice_set_destination(next);
            }
            Key::G => self.slice_toggle_create_grid(),
            Key::Delete | Key::Backspace => self.slice_remove_selected(),
            _ => {}
        }
    }

    /// Slice modal pointer handling: vertical drag on the transient sensitivity
    /// knob, plus manual-mode waveform clicks to add/remove markers. Returns
    /// true when the event was consumed.
    pub(crate) fn handle_slice_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) -> bool {
        if !matches!(self.dialog, Some(Dialog::SampleSlice(_))) {
            return false;
        }
        if released && self.slice_sensitivity_drag.take().is_some() {
            return true;
        }
        if down {
            if let Some((start_y, start_val)) = self.slice_sensitivity_drag {
                let span = crate::sample_edit::TRANSIENT_SENSITIVITY_MAX
                    - crate::sample_edit::TRANSIENT_SENSITIVITY_MIN;
                let delta = (start_y - y) as f32 * (span / 120.0);
                self.slice_set_sensitivity(start_val + delta);
                return true;
            }
        }
        if !clicked || !down {
            return false;
        }
        let Some(Dialog::SampleSlice(st)) = self.dialog.as_ref() else {
            return false;
        };
        if st.mode == SliceModeUi::Transient && slice_sensitivity_knob_at(x, y) {
            let start_val = st.sensitivity;
            self.slice_sensitivity_drag = Some((y, start_val));
            return true;
        }
        let (wx, wy, ww, wh) = slice_wave_rect();
        let in_wave = (wx..wx + ww).contains(&x) && (wy..wy + wh).contains(&y);
        if in_wave {
            let in_strip = y < wy + crate::ui::layout::SLICE_AUDITION_STRIP_H;
            if st.mode != SliceModeUi::Manual || in_strip {
                if let Some(idx) = self.slice_index_at_x(x) {
                    self.slice_select(idx);
                    self.slice_preview_slice(idx);
                } else {
                    self.slice_preview_stop();
                    if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
                        st.selected_slice = None;
                    }
                }
                return true;
            }
        }
        if st.mode != SliceModeUi::Manual {
            return false;
        }
        let (wx, wy, ww, wh) = slice_wave_rect();
        if !(wx..wx + ww).contains(&x) || !(wy..wy + wh).contains(&y) {
            return false;
        }
        let slot = st.slot;
        let sample = st.sample;
        let region = (st.region_start, st.region_end);
        let mut markers = st.manual_markers.clone();
        let Some(len) = self.slice_source_len(slot, sample) else {
            return true;
        };
        if len == 0 || ww <= 0 {
            return true;
        }
        let frame = px_to_sample(x, wx, ww, len);
        let hit = markers
            .iter()
            .enumerate()
            .map(|(i, &m)| (i, (sample_to_px(m, len, wx, ww) - x).abs()))
            .min_by_key(|&(_, dist)| dist)
            .filter(|&(_, dist)| dist <= 5)
            .map(|(i, _)| i);
        if let Some(i) = hit {
            markers.remove(i);
        } else if frame >= region.0 + crate::sample_edit::MIN_SLICE_FRAMES
            && frame + crate::sample_edit::MIN_SLICE_FRAMES <= region.1
            && markers
                .iter()
                .all(|m| m.abs_diff(frame) >= crate::sample_edit::MIN_SLICE_FRAMES)
        {
            markers.push(frame);
            markers.sort_unstable();
        }
        if let Some(Dialog::SampleSlice(st)) = self.dialog.as_mut() {
            st.manual_markers = markers;
            st.slices_customized = false;
            st.selected_slice = None;
        }
        self.recompute_sample_slice();
        true
    }
}
