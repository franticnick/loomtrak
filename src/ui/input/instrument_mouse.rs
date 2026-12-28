//! Instrument/envelope/sample-map and sample editor mouse handlers.

use super::*;

impl App {
    pub(super) fn handle_instrument_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
        let ins_idx = (self.selected_instrument - 1) as usize;
        let map_active = self.instrument_tab == InstrumentTab::Map;
        let map_cell = |px: i32, py: i32| -> Option<usize> {
            if !map_active
                || !click_in(
                    px,
                    py,
                    INS_MAP_X,
                    INS_MAP_Y,
                    INS_MAP_COLS * INS_MAP_CW,
                    INS_MAP_ROWS * INS_MAP_CH,
                )
            {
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
        let in_graph = self.instrument_tab == InstrumentTab::Envelope
            && click_in(x, y, INS_GRAPH_X, INS_GRAPH_Y, INS_GRAPH_W, INS_GRAPH_H);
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

        if down && self.instrument_tab == InstrumentTab::Envelope {
            if let DragState::EnvPoint { env: kind, idx } = self.drag {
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
        }
        if released {
            self.drag = DragState::None;
            self.drag_undo_pushed = false;
        }
    }

    /// LMB click/drag on the Instrument-screen SAMPLE PREVIEW waveform moves
    /// the preview playhead. Playback continues if already running; otherwise
    /// the paused cursor moves for the next Space/PLAY.
    pub(super) fn handle_preview_scrub_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) -> bool {
        let inside = click_in(
            x,
            y,
            PREVIEW_WAVE_X,
            PREVIEW_WAVE_Y,
            PREVIEW_WAVE_W,
            PREVIEW_WAVE_H,
        );
        if !self.preview_scrub_active && !(clicked && inside) {
            return false;
        }
        let ins_idx = (self.selected_instrument.max(1) - 1) as usize;
        let smp_idx = self.selected_sample;
        let len = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            eng.module
                .instruments
                .get(ins_idx)
                .and_then(|i| i.samples.get(smp_idx))
                .map(|s| s.frames())
                .unwrap_or(0)
        };
        if len == 0 {
            self.preview_scrub_active = false;
            return inside;
        }
        if down {
            if clicked && inside {
                self.preview_scrub_active = true;
            }
            if self.preview_scrub_active {
                let inner_x = PREVIEW_WAVE_X + 1;
                let inner_w = PREVIEW_WAVE_W - 2;
                let frame = px_to_sample(x, inner_x, inner_w, len).min(len - 1);
                self.scrub_preview_to_frame(frame);
            }
        }
        if released {
            self.preview_scrub_active = false;
        }
        true
    }

    pub(super) fn handle_sample_mouse(
        &mut self,
        x: i32,
        y: i32,
        down: bool,
        clicked: bool,
        released: bool,
    ) {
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
                .map(|s| s.frames())
                .unwrap_or(0)
        };
        if len == 0 {
            if released {
                self.drag = DragState::None;
            }
            return;
        }
        let in_loop_lane = (WAVE_LOOP_LANE_Y..WAVE_LOOP_LANE_Y + WAVE_LOOP_LANE_H).contains(&y);
        let in_body = (WAVE_BODY_Y..WAVE_Y + WAVE_H).contains(&y);
        let (view_start, view_end) = self.sample_view_range(len);
        let view_span = view_end.saturating_sub(view_start).max(1);
        let frame_at =
            |px: i32| -> usize { px_to_view_frame(px, view_start, view_span, WAVE_X, WAVE_W) };

        if clicked && in_wave {
            let idx = frame_at(x);
            if in_loop_lane {
                self.drag = DragState::WaveLoop {
                    anchor: idx.min(len),
                };
                self.drag_undo_pushed = false;
            } else if in_body {
                let idx = idx.min(len - 1);
                self.drag = DragState::WaveSelect { anchor: idx };
                self.wave_sel = Some((idx, idx + 1));
            }
            return;
        }
        if down {
            let cur = frame_at(x);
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
