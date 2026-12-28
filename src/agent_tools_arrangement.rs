//! Arrangement editing and instrument cleanup tools for `AgentSession`:
//! `arrange_song`, `edit_arrangement` and `remove_instruments`.

use crate::agent_api::AgentSession;
use crate::json::Json;
use crate::model::{Arranger, Instrument, LaneRef, Module, MAX_INSTRUMENTS, MAX_ORDERS};

impl AgentSession {
    pub(crate) fn arrange_song(&mut self, args: &Json) -> Result<Json, String> {
        let sections = args
            .get("sections")
            .and_then(Json::as_array)
            .ok_or("missing 'sections' array ([{pattern, repeats?}, ...])")?;
        if sections.is_empty() {
            return Err("'sections' must contain at least one section".into());
        }
        let mut orders: Vec<u16> = Vec::new();
        let mut report_sections = Vec::new();
        for (i, item) in sections.iter().enumerate() {
            let (pat, repeats) = if let Some(p) = item.as_usize() {
                (p, 1usize)
            } else {
                let p = item
                    .get("pattern")
                    .and_then(Json::as_usize)
                    .ok_or_else(|| format!("sections[{i}] needs 'pattern'"))?;
                let r = item.get("repeats").and_then(Json::as_usize).unwrap_or(1);
                if r == 0 || r > 64 {
                    return Err(format!("sections[{i}].repeats must be in 1..=64 (got {r})"));
                }
                (p, r)
            };
            if pat >= self.module.patterns.len() {
                return Err(format!(
                    "sections[{i}] pattern {pat} out of range (song has {} patterns)",
                    self.module.patterns.len()
                ));
            }
            if orders.len() + repeats > MAX_ORDERS {
                return Err(format!(
                    "'sections' exceeds the maximum of {MAX_ORDERS} order slots"
                ));
            }
            for _ in 0..repeats {
                orders.push(pat as u16);
            }
            report_sections.push(Json::obj(vec![
                ("pattern", Json::int(pat as i64)),
                ("repeats", Json::int(repeats as i64)),
            ]));
        }
        let clear_overrides = args
            .get("clear_overrides")
            .and_then(Json::as_bool)
            .unwrap_or(true);
        let duration = nominal_orders_seconds(&self.module, &orders);
        self.push_undo("AI: arrange song");
        self.module.orders = orders.clone();
        if clear_overrides {
            self.module.arranger = None;
        } else {
            self.module.arranger_sync();
            self.module.sanitize_arranger();
        }
        if self.module.restart_pos as usize >= self.module.orders.len() {
            self.module.restart_pos = 0;
        }
        self.module.modified = true;
        let mut counts = vec![0i64; self.module.patterns.len()];
        for &p in &orders {
            if let Some(c) = counts.get_mut(p as usize) {
                *c += 1;
            }
        }
        Ok(Json::obj(vec![
            (
                "orders",
                Json::Array(orders.iter().map(|&p| Json::int(p as i64)).collect()),
            ),
            ("slots", Json::int(orders.len() as i64)),
            ("sections", Json::Array(report_sections)),
            (
                "pattern_counts",
                Json::Array(counts.into_iter().map(Json::int).collect()),
            ),
            (
                "nominal_duration_s",
                Json::Number((duration * 100.0).round() / 100.0),
            ),
            ("restart_pos", Json::int(self.module.restart_pos as i64)),
        ]))
    }

    pub(crate) fn edit_arrangement(&mut self, args: &Json) -> Result<Json, String> {
        let op = args
            .get("op")
            .and_then(Json::as_str)
            .ok_or("missing 'op' (repeat|copy|move|remove|reverse)")?
            .trim()
            .to_ascii_lowercase();
        if !matches!(
            op.as_str(),
            "repeat" | "copy" | "move" | "remove" | "reverse"
        ) {
            return Err(format!(
                "unknown arrangement op '{op}' (use repeat|copy|move|remove|reverse)"
            ));
        }
        let orders_len = self.module.orders.len();
        let start = args
            .get("start")
            .and_then(Json::as_usize)
            .ok_or("missing 0-based 'start' slot")?;
        let end = args
            .get("end")
            .and_then(Json::as_usize)
            .unwrap_or(start + 1);
        if start >= orders_len || end > orders_len || start >= end {
            return Err(format!(
                "range [{start},{end}) is invalid for {orders_len} order slot(s)"
            ));
        }
        let range_len = end - start;
        let mut orders = self.module.orders.clone();
        let mut lanes: Option<Vec<Vec<LaneRef>>> = self.module.arranger.as_ref().map(|a| {
            let mut synced = a.clone();
            synced.sync(orders_len, self.module.channels);
            synced.slots
        });
        let detail: String = match op.as_str() {
            "repeat" | "copy" => {
                let times = args.get("times").and_then(Json::as_usize).unwrap_or(1);
                if times == 0 || times > 16 {
                    return Err("'times' must be in 1..=16".into());
                }
                let insert_at = args
                    .get("insert_at")
                    .and_then(Json::as_usize)
                    .unwrap_or(end);
                if insert_at > orders_len {
                    return Err(format!(
                        "'insert_at' {insert_at} out of range (0..={orders_len})"
                    ));
                }
                let new_len = orders_len + times * range_len;
                if new_len > MAX_ORDERS {
                    return Err(format!(
                        "arrangement would have {new_len} slots, exceeding the maximum of {MAX_ORDERS}"
                    ));
                }
                let slice = orders[start..end].to_vec();
                let mut inserted = Vec::with_capacity(times * range_len);
                for _ in 0..times {
                    inserted.extend_from_slice(&slice);
                }
                orders.splice(insert_at..insert_at, inserted);
                if let Some(ls) = lanes.as_mut() {
                    let slice_l = ls[start..end].to_vec();
                    let mut inserted_l = Vec::with_capacity(times * range_len);
                    for _ in 0..times {
                        inserted_l.extend_from_slice(&slice_l);
                    }
                    ls.splice(insert_at..insert_at, inserted_l);
                }
                format!("inserted {times} x {range_len} slot(s) at slot {insert_at}")
            }
            "move" => {
                let to = args
                    .get("to")
                    .and_then(Json::as_usize)
                    .ok_or("missing 'to' destination slot for move")?;
                let remaining_len = orders_len - range_len;
                if to > remaining_len {
                    return Err(format!(
                        "'to' {to} out of range after removing the range (0..={remaining_len})"
                    ));
                }
                let removed_o: Vec<u16> = orders.drain(start..end).collect();
                orders.splice(to..to, removed_o);
                if let Some(ls) = lanes.as_mut() {
                    let removed_l: Vec<Vec<LaneRef>> = ls.drain(start..end).collect();
                    ls.splice(to..to, removed_l);
                }
                format!("moved slots [{start},{end}) to start at {to}")
            }
            "remove" => {
                if orders_len == range_len {
                    return Err("cannot remove every order slot (at least 1 is required)".into());
                }
                orders.drain(start..end);
                if let Some(ls) = lanes.as_mut() {
                    ls.drain(start..end);
                }
                format!("removed {range_len} slot(s) at {start}")
            }
            "reverse" => {
                orders[start..end].reverse();
                if let Some(ls) = lanes.as_mut() {
                    ls[start..end].reverse();
                }
                format!("reversed slots [{start},{end})")
            }
            _ => unreachable!(),
        };
        let new_len = orders.len();
        let duration = nominal_orders_seconds(&self.module, &orders);
        self.push_undo(format!("AI: arrangement {op}"));
        self.module.orders = orders.clone();
        self.module.arranger = lanes.map(|slots| Arranger { slots });
        self.module.sanitize_arranger();
        if self.module.restart_pos as usize >= self.module.orders.len() {
            self.module.restart_pos = self.module.orders.len().saturating_sub(1) as u16;
        }
        self.module.modified = true;
        Ok(Json::obj(vec![
            ("op", Json::str(op)),
            ("detail", Json::str(detail)),
            (
                "orders",
                Json::Array(orders.iter().map(|&p| Json::int(p as i64)).collect()),
            ),
            ("slots_before", Json::int(orders_len as i64)),
            ("slots", Json::int(new_len as i64)),
            (
                "nominal_duration_s",
                Json::Number((duration * 100.0).round() / 100.0),
            ),
            ("restart_pos", Json::int(self.module.restart_pos as i64)),
        ]))
    }

    pub(crate) fn remove_instruments(&mut self, args: &Json) -> Result<Json, String> {
        let slots_arr = args
            .get("slots")
            .and_then(Json::as_array)
            .ok_or("missing 'slots' array of 1-based instrument slots")?;
        if slots_arr.is_empty() {
            return Err("'slots' must contain at least one instrument slot".into());
        }
        let mut slots: Vec<usize> = Vec::new();
        for (i, item) in slots_arr.iter().enumerate() {
            let s = item
                .as_usize()
                .ok_or_else(|| format!("slots[{i}] must be a 1-based instrument number"))?;
            if s == 0 || s > MAX_INSTRUMENTS {
                return Err(format!("slot {s} must be 1..={MAX_INSTRUMENTS}"));
            }
            let idx = s - 1;
            if !slots.contains(&idx) {
                slots.push(idx);
            }
        }
        slots.sort_unstable();
        let targets: Vec<usize> = slots
            .iter()
            .copied()
            .filter(|&idx| !self.module.instruments[idx].is_unused_slot())
            .collect();
        if targets.is_empty() {
            return Err("all selected instruments are already empty".into());
        }
        let skipped: Vec<usize> = slots
            .iter()
            .copied()
            .filter(|idx| self.module.instruments[*idx].is_unused_slot())
            .collect();
        let names: Vec<String> = targets
            .iter()
            .map(|&idx| {
                let n = self.module.instruments[idx].name.trim();
                if n.is_empty() {
                    format!("{:02X}", idx + 1)
                } else {
                    format!("{:02X} '{}'", idx + 1, n)
                }
            })
            .collect();
        self.push_undo("AI: remove instruments");
        for &idx in &targets {
            self.module.instruments[idx] = Instrument::default();
        }
        self.module.modified = true;
        Ok(Json::obj(vec![
            (
                "removed",
                Json::Array(targets.iter().map(|&i| Json::int((i + 1) as i64)).collect()),
            ),
            (
                "removed_labels",
                Json::Array(names.into_iter().map(Json::str).collect()),
            ),
            (
                "skipped_empty",
                Json::Array(skipped.iter().map(|&i| Json::int((i + 1) as i64)).collect()),
            ),
            ("cleared", Json::int(targets.len() as i64)),
            (
                "note",
                Json::str("Samples, sample maps, envelopes and patches were cleared; pattern notes still reference these instrument numbers."),
            ),
        ]))
    }
}

fn nominal_orders_seconds(module: &Module, orders: &[u16]) -> f64 {
    let bpm = module.bpm.clamp(32, 255) as f64;
    let speed = module.speed.clamp(1, 31) as f64;
    let row_s = speed * 2.5 / bpm;
    orders
        .iter()
        .map(|&p| {
            module
                .pattern_at(p as usize)
                .map(|pat| pat.rows as f64 * row_s)
                .unwrap_or(0.0)
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use crate::agent_tools_test_support::demo_session;
    use crate::json::Json;
    use crate::model::{Cell, LaneRef, Pattern};

    #[test]
    fn groove_humanize_batch_and_arrangement_are_one_undo_each() {
        let mut s = demo_session();
        // Add a second pattern with notes on rows 0..8.
        s.call_tool(
            "create_pattern",
            &Json::parse(r#"{"add_to_order":false}"#).unwrap(),
        )
        .unwrap();
        s.call_tool(
            "set_pattern_notes",
            &Json::parse(
                r#"{"pattern":1,"events":[{"row":0,"ch":0,"note":"C-4","ins":1},{"row":1,"ch":0,"note":"C-4","ins":1},{"row":2,"ch":0,"note":"C-4","ins":1},{"row":3,"ch":0,"note":"C-4","ins":1}]}"#,
            )
            .unwrap(),
        )
        .unwrap();
        // Groove pattern 1: swing odd rows, accent every 4 rows, ghost rows 2 mod 4.
        let undo_before = s.undo_depth();
        let groove = s
            .call_tool(
                "transform_pattern",
                &Json::parse(
                    r#"{"pattern":1,"op":"groove","swing_ticks":2,"accent_every":4,"accent":8,"ghost_every":4,"ghost_offset":2,"ghost_vel":20}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(s.undo_depth(), undo_before + 1);
        assert_eq!(groove.get("delayed").and_then(Json::as_i64), Some(2));
        assert_eq!(groove.get("accented").and_then(Json::as_i64), Some(1));
        assert_eq!(groove.get("ghosted").and_then(Json::as_i64), Some(1));
        let p = &s.module.patterns[1];
        assert_eq!(p.get(1, 0, 4).effect, crate::model::FX_EXTENDED);
        assert_eq!(p.get(1, 0, 4).param, 0xD2);
        assert_eq!(p.get(0, 0, 4).volume, 0x10 + 64); // 56 + 8 clamped to 64
        assert_eq!(p.get(2, 0, 4).volume, 0x10 + 20);

        // Humanize timing uses EDx, and pan_jitter uses 8xx when free.
        let hum = s
            .call_tool(
                "transform_pattern",
                &Json::parse(r#"{"pattern":0,"op":"humanize","amount":1,"timing":15,"seed":7}"#)
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(hum.get("timing_skipped").and_then(Json::as_i64), Some(0));
        assert!(hum.get("delayed").and_then(Json::as_i64).unwrap() > 0);
        let pan = s
            .call_tool(
                "transform_pattern",
                &Json::parse(
                    r#"{"pattern":0,"op":"humanize","amount":1,"pan_jitter":32,"seed":7}"#,
                )
                .unwrap(),
            )
            .unwrap();
        // Row 0/1 cells already got EDx from the timing humanize, so panning
        // can only land on cells whose effect column is free.
        assert!(pan.get("pan_applied").and_then(Json::as_i64).is_some());

        // Batch transpose both patterns as a single undo step.
        let undo_mid = s.undo_depth();
        let batch = s
            .call_tool(
                "batch_transform",
                &Json::parse(
                    r#"{"patterns":[0,1],"op":"transpose","semitones":12,"snap_to_scale":false}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(batch.get("pattern_count").and_then(Json::as_i64), Some(2));
        assert_eq!(s.undo_depth(), undo_mid + 1);
        let n0: Vec<u8> = (0..4)
            .map(|r| s.module.patterns[0].get(r, 0, 4).note)
            .filter(|&n| (1..=96).contains(&n))
            .collect();
        let n1: Vec<u8> = (0..4)
            .map(|r| s.module.patterns[1].get(r, 0, 4).note)
            .filter(|&n| (1..=96).contains(&n))
            .collect();
        assert!(n0.iter().all(|&n| n == 25 + 12), "{n0:?}");
        assert!(n1.iter().all(|&n| n == 49 + 12), "{n1:?}");
        s.call_tool("undo", &Json::obj(vec![])).unwrap();
        assert_eq!(s.module.patterns[1].get(0, 0, 4).note, 49);
        assert_eq!(s.module.patterns[0].get(0, 0, 4).note, 25);

        // Arrangement build + lane-preserving repeat + move/reverse/remove.
        let arr = s
            .call_tool(
                "arrange_song",
                &Json::parse(r#"{"sections":[{"pattern":0,"repeats":2},{"pattern":1}]}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(arr.get("orders").and_then(Json::as_array).unwrap().len(), 3);
        assert_eq!(s.module.orders, vec![0, 0, 1]);
        s.call_tool(
            "set_matrix_slot",
            &Json::parse(r#"{"slot":0,"lanes":[{"ch":1,"ref":"off"}]}"#).unwrap(),
        )
        .unwrap();
        let rep = s
            .call_tool(
                "edit_arrangement",
                &Json::parse(r#"{"op":"repeat","start":0,"end":1,"insert_at":1}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(rep.get("slots").and_then(Json::as_i64), Some(4));
        assert_eq!(s.module.orders, vec![0, 0, 0, 1]);
        assert_eq!(s.module.lane_ref(1, 1), LaneRef::Off);
        let rev = s
            .call_tool(
                "edit_arrangement",
                &Json::parse(r#"{"op":"reverse","start":1,"end":4}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(rev.get("orders").unwrap().to_json_string(), "[0,1,0,0]");
        let mv = s
            .call_tool(
                "edit_arrangement",
                &Json::parse(r#"{"op":"move","start":0,"end":1,"to":3}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(mv.get("orders").unwrap().to_json_string(), "[1,0,0,0]");
        let rm = s
            .call_tool(
                "edit_arrangement",
                &Json::parse(r#"{"op":"remove","start":0,"end":2}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(rm.get("slots").and_then(Json::as_i64), Some(2));
        let undo = s.undo_depth();
        let err = s
            .call_tool(
                "edit_arrangement",
                &Json::parse(r#"{"op":"remove","start":0,"end":2}"#).unwrap(),
            )
            .unwrap_err();
        assert!(err.contains("every order slot"), "{err}");
        assert_eq!(s.undo_depth(), undo, "invalid edit must not push undo");
        let _ = Pattern::new(4, 4);
        let _ = Cell::default();
    }
}
