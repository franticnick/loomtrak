//! `impl App` methods extracted from the monolithic app module.

use super::*;

use crate::json::Json;

impl App {
    pub fn open_pattern_tools(&mut self) {
        let (rows, selection_height) = {
            let __engine_arc = Arc::clone(&self.engine);
            let eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
            let pat_idx = self.current_pattern_index(&eng.module);
            let rows = eng.module.pattern_at(pat_idx).map(|p| p.rows).unwrap_or(64);
            let sel_h = self
                .pattern_sel
                .map(|s| {
                    let (r0, r1, _, _) = s.bounds();
                    r1.saturating_sub(r0) + 1
                })
                .unwrap_or(1);
            (rows, sel_h)
        };
        let echo_offset = selection_height.max(1).min(rows.saturating_sub(1).max(1));
        let mut state = PatternToolsState::new(rows, echo_offset, self.last_pattern_tool);
        state.echo_offset = echo_offset;
        self.dialog = Some(Dialog::PatternTools(state));
        self.set_status("Pattern Tools: Up/Down tool  Tab control  Left/Right adjust  Enter apply");
    }

    pub fn pattern_tools_select(&mut self, idx: usize) {
        if let Some(Dialog::PatternTools(st)) = self.dialog.as_mut() {
            st.select_tool(idx);
        }
        if let Some(Dialog::PatternTools(st)) = self.dialog.as_ref() {
            self.last_pattern_tool = st.tool_index;
        }
    }

    pub fn pattern_tools_step(&mut self, param_idx: usize, delta: i32) {
        if let Some(Dialog::PatternTools(st)) = self.dialog.as_mut() {
            let param = ParamKind::from_index(param_idx);
            st.step_param(param, delta);
        }
    }

    pub fn pattern_tools_step_active(&mut self, delta: i32) {
        if let Some(Dialog::PatternTools(st)) = self.dialog.as_mut() {
            st.step_active(delta);
        }
    }

    pub fn pattern_tools_cycle_control(&mut self, dir: i32) {
        if let Some(Dialog::PatternTools(st)) = self.dialog.as_mut() {
            st.cycle_control(dir);
        }
    }

    pub fn pattern_tools_apply(&mut self) {
        let Some(st) = self.dialog.as_ref().and_then(|d| match d {
            Dialog::PatternTools(st) => Some(st.clone()),
            _ => None,
        }) else {
            return;
        };
        match self.apply_pattern_tool(&st) {
            Ok(msg) => {
                self.dialog = None;
                self.set_status(msg);
            }
            Err(msg) => {
                if let Some(Dialog::PatternTools(st)) = self.dialog.as_mut() {
                    st.message = msg;
                }
            }
        }
    }

    pub(super) fn apply_pattern_tool(&mut self, st: &PatternToolsState) -> Result<String, String> {
        let kind = st.tool().kind;
        let fill_end_row = st.fill_end_row;
        let echo_offset = st.echo_offset;
        let echo_copies = st.echo_copies;
        let echo_decay = st.echo_decay;
        if kind == ToolKind::LogInterpolate {
            return self.interpolate_selection_result(true);
        }
        let Some(sel) = self.pattern_sel else {
            return Err("Select a block first (Shift+Arrows), then apply".into());
        };
        let (r0, r1, c0, c1) = sel.bounds();
        let __engine_arc = Arc::clone(&self.engine);
        let mut eng = __engine_arc.lock().unwrap_or_else(|p| p.into_inner());
        let pat_idx = self.current_pattern_index(&eng.module);
        let Some(pat) = eng.module.patterns.get(pat_idx).cloned() else {
            return Err("No pattern to edit".into());
        };
        let channels = eng.module.channels.max(1);
        if r0 >= pat.rows || c0 >= channels {
            return Err("Selection is outside the pattern".into());
        }
        let r1 = r1.min(pat.rows - 1);
        let c1 = c1.min(channels - 1);
        match kind {
            ToolKind::FillDown => {
                let tile_h = r1 - r0 + 1;
                let end_row = fill_end_row.min(pat.rows - 1);
                if end_row <= r1 {
                    return Err(format!(
                        "End row {:02X} must be below selection end {:02X}",
                        end_row, r1
                    ));
                }
                let mut updates = Vec::new();
                for dest in r1 + 1..=end_row {
                    let src_row = r0 + ((dest - r0) % tile_h);
                    for c in c0..=c1 {
                        updates.push((dest, c, pat.get(src_row, c, channels)));
                    }
                }
                self.push_undo_labeled(pat_idx, &pat, "pattern tool");
                if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
                    for (r, c, cell) in &updates {
                        p.set(*r, *c, channels, *cell);
                    }
                }
                eng.module.modified = true;
                Ok(format!(
                    "Filled rows {:02X}-{:02X} from {:02X}-{:02X} ({} cells)",
                    r1 + 1,
                    end_row,
                    r0,
                    r1,
                    updates.len()
                ))
            }
            ToolKind::Reverse => {
                if r1 <= r0 {
                    return Err("Select at least two rows to reverse".into());
                }
                let height = r1 - r0 + 1;
                let mut updates = Vec::new();
                for c in c0..=c1 {
                    for i in 0..height / 2 {
                        let a = r0 + i;
                        let b = r1 - i;
                        let ca = pat.get(a, c, channels);
                        let cb = pat.get(b, c, channels);
                        updates.push((a, c, cb));
                        updates.push((b, c, ca));
                    }
                }
                self.push_undo_labeled(pat_idx, &pat, "pattern tool");
                if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
                    for (r, c, cell) in &updates {
                        p.set(*r, *c, channels, *cell);
                    }
                }
                eng.module.modified = true;
                Ok(format!(
                    "Reversed rows {:02X}-{:02X} in {} channel(s)",
                    r0,
                    r1,
                    c1 - c0 + 1
                ))
            }
            ToolKind::FadeOut | ToolKind::FadeIn => {
                if r1 <= r0 {
                    return Err("Select at least two rows to fade".into());
                }
                let span = (r1 - r0) as f32;
                let mut updates = Vec::new();
                for c in c0..=c1 {
                    let edge = if kind == ToolKind::FadeOut {
                        pat.get(r0, c, channels)
                    } else {
                        pat.get(r1, c, channels)
                    };
                    let base = if (0x10..=0x50).contains(&edge.volume) {
                        edge.volume - 0x10
                    } else {
                        64
                    };
                    for r in r0..=r1 {
                        let t = (r - r0) as f32 / span;
                        let f = if kind == ToolKind::FadeOut {
                            1.0 - t
                        } else {
                            t
                        };
                        let vol = ((base as f32 * f).round() as i32).clamp(0, 64) as u8;
                        let mut cell = pat.get(r, c, channels);
                        cell.volume = 0x10 + vol;
                        updates.push((r, c, cell));
                    }
                }
                self.push_undo_labeled(pat_idx, &pat, "pattern tool");
                if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
                    for (r, c, cell) in &updates {
                        p.set(*r, *c, channels, *cell);
                    }
                }
                eng.module.modified = true;
                Ok(format!(
                    "Faded volume {} across rows {:02X}-{:02X} in {} channel(s)",
                    if kind == ToolKind::FadeOut {
                        "OUT"
                    } else {
                        "IN"
                    },
                    r0,
                    r1,
                    c1 - c0 + 1
                ))
            }
            ToolKind::Echo => {
                let offset = echo_offset.max(1);
                let copies = echo_copies.clamp(1, 16);
                let decay = echo_decay.clamp(5, 100) as f32 / 100.0;
                let mut updates = Vec::new();
                for n in 1..=copies {
                    let factor = decay.powi(n as i32);
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            let src = pat.get(r, c, channels);
                            if src.is_empty() {
                                continue;
                            }
                            let dest = r + n * offset;
                            if dest >= pat.rows {
                                continue;
                            }
                            let base = if (0x10..=0x50).contains(&src.volume) {
                                src.volume - 0x10
                            } else {
                                64
                            };
                            let vol = ((base as f32 * factor).round() as i32).clamp(0, 64) as u8;
                            let mut cell = src;
                            cell.volume = 0x10 + vol;
                            updates.push((dest, c, cell));
                        }
                    }
                }
                if updates.is_empty() {
                    return Err(
                        "No cells echoed (selection empty or offset past pattern end)".into(),
                    );
                }
                self.push_undo_labeled(pat_idx, &pat, "pattern tool");
                if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
                    for (r, c, cell) in &updates {
                        p.set(*r, *c, channels, *cell);
                    }
                }
                eng.module.modified = true;
                Ok(format!(
                    "Echoed {} cell(s): {} copies, offset {}, decay {}%",
                    updates.len(),
                    copies,
                    offset,
                    echo_decay
                ))
            }
            ToolKind::Humanize | ToolKind::Groove => {
                let channels: Vec<Json> = (c0..=c1).map(|c| Json::int(c as i64)).collect();
                let args = if kind == ToolKind::Humanize {
                    Json::obj(vec![
                        ("pattern", Json::int(pat_idx as i64)),
                        ("op", Json::str("humanize")),
                        ("row_start", Json::int(r0 as i64)),
                        ("row_end", Json::int((r1 + 1) as i64)),
                        ("channels", Json::Array(channels)),
                        ("amount", Json::int(st.hum_amount as i64)),
                        ("timing", Json::int(st.hum_timing as i64)),
                        ("pan_jitter", Json::int(st.hum_pan as i64)),
                        ("seed", Json::int(st.hum_seed as i64)),
                    ])
                } else {
                    Json::obj(vec![
                        ("pattern", Json::int(pat_idx as i64)),
                        ("op", Json::str("groove")),
                        ("row_start", Json::int(r0 as i64)),
                        ("row_end", Json::int((r1 + 1) as i64)),
                        ("channels", Json::Array(channels)),
                        ("swing_ticks", Json::int(st.groove_swing as i64)),
                        ("accent_every", Json::int(st.groove_accent_every as i64)),
                        ("accent_offset", Json::int(0)),
                        ("accent", Json::int(st.groove_accent as i64)),
                        ("ghost_every", Json::int(st.groove_ghost_every as i64)),
                        ("ghost_offset", Json::int(st.groove_ghost_offset as i64)),
                        ("ghost_vel", Json::int(st.groove_ghost_vel as i64)),
                    ])
                };
                let mut session = crate::agent_api::AgentSession::new(eng.module.clone());
                let res = session
                    .call_tool("transform_pattern", &args)
                    .map_err(|e| format!("Pattern tool failed: {e}"))?;
                let Some(new_pat) = session.module.patterns.get(pat_idx).cloned() else {
                    return Err("Pattern tool failed: pattern missing".into());
                };
                self.push_undo_labeled(pat_idx, &pat, "pattern tool");
                if let Some(p) = eng.module.patterns.get_mut(pat_idx) {
                    *p = new_pat;
                }
                eng.module.modified = true;
                let affected = res.get("affected").and_then(Json::as_i64).unwrap_or(0);
                let delayed = res.get("delayed").and_then(Json::as_i64).unwrap_or(0);
                let accented = res.get("accented").and_then(Json::as_i64).unwrap_or(0);
                let ghosted = res.get("ghosted").and_then(Json::as_i64).unwrap_or(0);
                let pan = res.get("pan_applied").and_then(Json::as_i64).unwrap_or(0);
                if kind == ToolKind::Humanize {
                    Ok(format!(
                        "Humanized {affected} cell(s): +-{} vel, {delayed} delayed, {pan} panned (seed {})",
                        st.hum_amount, st.hum_seed
                    ))
                } else {
                    Ok(format!(
                        "Grooved {affected} cell(s): swing {} ticks, {accented} accented, {ghosted} ghosted, {delayed} delayed",
                        st.groove_swing
                    ))
                }
            }
            ToolKind::LogInterpolate => unreachable!(),
        }
    }
}
