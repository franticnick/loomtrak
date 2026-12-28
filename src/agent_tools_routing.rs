//! Mixer state, channel routing, send buses, ducking, automation and macro
//! tools for `AgentSession`.

use crate::agent_api::AgentSession;
use crate::json::Json;
use crate::model::{
    AutomationLane, AutomationParam, AutomationPoint, MacroTarget, MacroTargetKind, DUCK_OFF,
    MAX_AUTOMATION_LANES, MAX_AUTOMATION_POINTS, MAX_CHANNELS, MAX_MACROS,
};

impl AgentSession {
    pub(crate) fn get_mixer_state(&self, _args: &Json) -> Result<Json, String> {
        let ch_count = self.module.channels.min(MAX_CHANNELS);
        let channels: Vec<Json> = (0..ch_count)
            .map(|ch| {
                Json::obj(vec![
                    ("ch", Json::int(ch as i64)),
                    ("volume", Json::int(self.mix.channel_volume[ch] as i64)),
                    ("pan", Json::int(self.mix.channel_pan[ch] as i64)),
                    ("width", Json::int(self.mix.channel_width[ch] as i64)),
                    ("mute", Json::Bool(self.mix.mute[ch])),
                    ("solo", Json::Bool(self.mix.solo[ch])),
                ])
            })
            .collect();
        Ok(Json::obj(vec![
            ("master_volume", Json::int(self.mix.master_volume as i64)),
            ("limiter_enabled", Json::Bool(self.limiter_enabled)),
            (
                "limiter_ceiling_db",
                Json::Number((self.limiter_ceiling_db * 100.0).round() / 100.0),
            ),
            ("channels", Json::Array(channels)),
            (
                "note",
                Json::str(
                    "volume 0..200 (100=unity), pan 0..255 (128=center), width 0..200 (100=normal). Stored per song in .loomtrak (MIXS); --live also reflects the GUI mixer/limiter and global_volume/swing.",
                ),
            ),
        ]))
    }

    pub(crate) fn routing_json(&self) -> Json {
        let m = &self.module;
        let ch_count = m.channels.clamp(1, MAX_CHANNELS);
        let channels: Vec<Json> = (0..ch_count)
            .map(|ch| {
                let d = m.channel_duck[ch].sanitized();
                let src = d.source_channel(ch_count);
                Json::obj(vec![
                    ("ch", Json::int(ch as i64)),
                    ("send_a", Json::int(m.channel_send_a[ch] as i64)),
                    ("send_b", Json::int(m.channel_send_b[ch] as i64)),
                    ("filter", Json::int(m.channel_filter[ch] as i64)),
                    (
                        "duck_source",
                        src.map(|s| Json::int(s as i64)).unwrap_or(Json::Null),
                    ),
                    ("duck_depth", Json::int(d.depth as i64)),
                    ("duck_release_ms", Json::int(d.release_ms as i64)),
                ])
            })
            .collect();
        let delay = m.send_buses.delay.sanitized();
        let reverb = m.send_buses.reverb.sanitized();
        let delay_eff_ms = if delay.sync {
            crate::master_fx::synced_delay_ms(delay.div, m.bpm).round()
        } else {
            delay.ms as f32
        };
        let buses = Json::obj(vec![
            (
                "delay",
                Json::obj(vec![
                    ("enabled", Json::Bool(delay.enabled)),
                    ("sync", Json::Bool(delay.sync)),
                    ("div", Json::int(delay.div as i64)),
                    ("ms", Json::int(delay.ms as i64)),
                    ("effective_ms", Json::int(delay_eff_ms.round() as i64)),
                    ("feedback", Json::int(delay.feedback as i64)),
                    ("tone", Json::int(delay.tone as i64)),
                    ("return_level", Json::int(delay.return_level as i64)),
                ]),
            ),
            (
                "reverb",
                Json::obj(vec![
                    ("enabled", Json::Bool(reverb.enabled)),
                    ("size", Json::int(reverb.size as i64)),
                    ("damp", Json::int(reverb.damp as i64)),
                    ("predelay", Json::int(reverb.predelay as i64)),
                    ("return_level", Json::int(reverb.return_level as i64)),
                ]),
            ),
        ]);
        let automation: Vec<Json> = m
            .automation
            .iter()
            .map(|lane| {
                Json::obj(vec![
                    ("ch", Json::int(lane.channel as i64)),
                    ("param", Json::str(automation_param_name(lane.param))),
                    (
                        "points",
                        Json::Array(
                            lane.points
                                .iter()
                                .map(|p| {
                                    Json::obj(vec![
                                        ("row", Json::int(p.row as i64)),
                                        ("value", Json::int(p.value as i64)),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect();
        let macros: Vec<Json> = m
            .macros
            .iter()
            .enumerate()
            .map(|(i, mac)| {
                let t = mac.target.sanitized();
                Json::obj(vec![
                    ("index", Json::int(i as i64)),
                    ("value", Json::int(mac.value.min(100) as i64)),
                    ("target", Json::str(macro_target_string(t))),
                    ("target_kind", Json::str(macro_kind_name(t.kind))),
                    ("target_index", Json::int(t.index as i64)),
                    ("target_label", Json::str(t.label())),
                ])
            })
            .collect();
        let midi_map: Vec<Json> = m
            .midi_map
            .iter()
            .map(|map| {
                let t = map.target.sanitized();
                let target = match t {
                    crate::model::MidiTarget::MasterFx(k) => format!("mfx:{k}"),
                    crate::model::MidiTarget::Macro(i) => format!("macro:{i}"),
                };
                Json::obj(vec![
                    ("channel", Json::int(map.channel as i64)),
                    ("controller", Json::int(map.controller as i64)),
                    ("target", Json::str(target)),
                ])
            })
            .collect();
        Json::obj(vec![
            ("channels", Json::Array(channels)),
            ("buses", buses),
            ("automation", Json::Array(automation)),
            ("macros", Json::Array(macros)),
            ("midi_map", Json::Array(midi_map)),
            (
                "note",
                Json::str(
                    "Channel indices are 0-based. send_a/send_b/filter/duck_depth are 0..100; filter 100 = open; duck_source null = off; release in ms. Automation points use absolute song rows and hold first/last values. Macro target strings: none, mfx:0..11, send_a:ch, send_b:ch, filter:ch, return:0|1, duck:ch.",
                ),
            ),
        ])
    }

    pub(crate) fn get_routing(&self, _args: &Json) -> Result<Json, String> {
        Ok(self.routing_json())
    }

    pub(crate) fn set_routing(&mut self, args: &Json) -> Result<Json, String> {
        let mut next = self.module.clone();
        let ch_count = next.channels.clamp(1, MAX_CHANNELS);
        let mut touched = false;

        if let Some(value) = args.get("channels") {
            let list = value
                .as_array()
                .ok_or("'channels' must be an array of channel objects")?;
            for item in list {
                let ch = item
                    .get("ch")
                    .and_then(Json::as_usize)
                    .ok_or("each channel entry needs 0-based 'ch'")?;
                if ch >= ch_count {
                    return Err(format!(
                        "channel {ch} out of range (song has {ch_count} channels)"
                    ));
                }
                if let Some(v) = item.get("send_a").and_then(Json::as_i64) {
                    next.channel_send_a[ch] = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = item.get("send_b").and_then(Json::as_i64) {
                    next.channel_send_b[ch] = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = item.get("filter").and_then(Json::as_i64) {
                    next.channel_filter[ch] = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = item.get("duck_source") {
                    let src = if v
                        .as_str()
                        .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "off" | "none"))
                    {
                        DUCK_OFF
                    } else if let Some(n) = v.as_i64() {
                        if n < 0 {
                            DUCK_OFF
                        } else if (n as usize) < ch_count {
                            n as u8
                        } else {
                            return Err(format!(
                                "duck_source {n} out of range (use -1/'off' or 0..{})",
                                ch_count - 1
                            ));
                        }
                    } else {
                        return Err("duck_source must be a channel number, -1 or 'off'".into());
                    };
                    next.channel_duck[ch].source = src;
                    touched = true;
                }
                if let Some(v) = item.get("duck_depth").and_then(Json::as_i64) {
                    next.channel_duck[ch].depth = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = item.get("duck_release").and_then(Json::as_i64) {
                    next.channel_duck[ch].release_ms = v.clamp(10, 2000) as u16;
                    touched = true;
                }
            }
        }

        if let Some(buses) = args.get("buses") {
            if let Some(delay) = buses.get("delay") {
                if let Some(v) = delay.get("enabled").and_then(Json::as_bool) {
                    next.send_buses.delay.enabled = v;
                    touched = true;
                }
                if let Some(v) = delay.get("sync").and_then(Json::as_bool) {
                    next.send_buses.delay.sync = v;
                    touched = true;
                }
                if let Some(v) = delay.get("div").and_then(Json::as_i64) {
                    next.send_buses.delay.div = v.clamp(0, 5) as u8;
                    touched = true;
                }
                if let Some(v) = delay.get("ms").and_then(Json::as_i64) {
                    next.send_buses.delay.ms = v.clamp(40, 1500) as u16;
                    touched = true;
                }
                if let Some(v) = delay.get("feedback").and_then(Json::as_i64) {
                    next.send_buses.delay.feedback = v.clamp(0, 92) as u8;
                    touched = true;
                }
                if let Some(v) = delay.get("tone").and_then(Json::as_i64) {
                    next.send_buses.delay.tone = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = delay.get("return_level").and_then(Json::as_i64) {
                    next.send_buses.delay.return_level = v.clamp(0, 100) as u8;
                    touched = true;
                }
            }
            if let Some(reverb) = buses.get("reverb") {
                if let Some(v) = reverb.get("enabled").and_then(Json::as_bool) {
                    next.send_buses.reverb.enabled = v;
                    touched = true;
                }
                if let Some(v) = reverb.get("size").and_then(Json::as_i64) {
                    next.send_buses.reverb.size = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = reverb.get("damp").and_then(Json::as_i64) {
                    next.send_buses.reverb.damp = v.clamp(0, 100) as u8;
                    touched = true;
                }
                if let Some(v) = reverb.get("predelay").and_then(Json::as_i64) {
                    next.send_buses.reverb.predelay = v.clamp(0, 80) as u8;
                    touched = true;
                }
                if let Some(v) = reverb.get("return_level").and_then(Json::as_i64) {
                    next.send_buses.reverb.return_level = v.clamp(0, 100) as u8;
                    touched = true;
                }
            }
        }

        if let Some(value) = args.get("macros") {
            let list = value
                .as_array()
                .ok_or("'macros' must be an array of macro objects")?;
            for item in list {
                let idx = item
                    .get("index")
                    .and_then(Json::as_usize)
                    .ok_or("each macro entry needs 0-based 'index'")?;
                if idx >= MAX_MACROS {
                    return Err(format!(
                        "macro index {idx} out of range (0..{})",
                        MAX_MACROS - 1
                    ));
                }
                let old = next.macros[idx];
                let mut new_target = old.target.sanitized();
                if let Some(t) = item.get("target") {
                    let s = t.as_str().ok_or("macro 'target' must be a string")?;
                    new_target = parse_macro_target(s)?;
                } else if let Some(k) = item.get("target_kind") {
                    let s = k.as_str().ok_or("macro 'target_kind' must be a string")?;
                    let kind = parse_macro_kind(s)?;
                    let index = item
                        .get("target_index")
                        .and_then(Json::as_usize)
                        .unwrap_or(0);
                    if index >= kind.target_count() {
                        return Err(format!(
                            "target_index {index} out of range for {} (0..{})",
                            kind.label(),
                            kind.target_count().saturating_sub(1)
                        ));
                    }
                    new_target = MacroTarget {
                        kind,
                        index: index as u8,
                    };
                }
                let new_value = item
                    .get("value")
                    .map(|v| {
                        v.as_i64()
                            .map(|n| n.clamp(0, 100) as u8)
                            .ok_or("macro 'value' must be a number".to_string())
                    })
                    .transpose()?;
                let mut updated = old;
                updated.target = new_target;
                if let Some(v) = new_value {
                    updated.value = v;
                }
                if updated != old {
                    next.macros[idx] = updated;
                    next.apply_macro(idx);
                    touched = true;
                }
            }
        }

        if !touched {
            return Err(
                "set_routing: provide at least one of 'channels', 'buses' or 'macros'".into(),
            );
        }
        next.sanitize();
        self.push_undo("AI: set routing");
        next.modified = true;
        self.module = next;
        Ok(self.routing_json())
    }

    pub(crate) fn set_automation(&mut self, args: &Json) -> Result<Json, String> {
        let mut next = self.module.clone();
        let ch_count = next.channels.clamp(1, MAX_CHANNELS);
        let clear = args.get("clear").and_then(Json::as_bool).unwrap_or(false);
        let replace = args.get("replace").and_then(Json::as_bool).unwrap_or(false);
        let mut touched = false;
        if clear || replace {
            next.automation.clear();
            touched = true;
        }
        if let Some(value) = args.get("lanes") {
            let list = value
                .as_array()
                .ok_or("'lanes' must be an array of automation lane objects")?;
            for item in list {
                let ch = item
                    .get("ch")
                    .and_then(Json::as_usize)
                    .ok_or("each lane needs 0-based 'ch'")?;
                if ch >= ch_count {
                    return Err(format!(
                        "lane channel {ch} out of range (song has {ch_count} channels)"
                    ));
                }
                let param_str = item
                    .get("param")
                    .and_then(Json::as_str)
                    .ok_or("each lane needs 'param' (volume|pan|filter|pwm)")?;
                let param = parse_automation_param(param_str)?;
                let pts = item
                    .get("points")
                    .and_then(Json::as_array)
                    .ok_or("each lane needs a 'points' array")?;
                if pts.len() > MAX_AUTOMATION_POINTS {
                    return Err(format!(
                        "too many automation points ({} > {MAX_AUTOMATION_POINTS})",
                        pts.len()
                    ));
                }
                let mut points = Vec::with_capacity(pts.len());
                for p in pts {
                    let (row_v, val_v) = if let Some(pair) = p.as_array() {
                        if pair.len() != 2 {
                            return Err("point arrays must be [row, value]".into());
                        }
                        (&pair[0], &pair[1])
                    } else {
                        if let Some(v) = p.get("row") {
                            let val = p.get("value").ok_or("point needs 'value'")?;
                            (v, val)
                        } else {
                            return Err("points must be [row, value] or {row, value}".into());
                        }
                    };
                    let row = row_v
                        .as_u64()
                        .filter(|&r| r <= u32::MAX as u64)
                        .ok_or("point row must be 0..4294967295")?;
                    let raw = val_v
                        .as_i64()
                        .ok_or("point value must be a number 0..100")?;
                    if !(0..=100).contains(&raw) {
                        return Err(format!("point value {raw} out of range 0..100"));
                    }
                    points.push(AutomationPoint {
                        row: row as u32,
                        value: raw as u8,
                    });
                }
                let lane = AutomationLane {
                    channel: ch as u8,
                    param,
                    points,
                }
                .sanitized();
                if let Some(existing) = next
                    .automation
                    .iter_mut()
                    .find(|l| l.channel == lane.channel && l.param == lane.param)
                {
                    *existing = lane;
                } else {
                    if next.automation.len() >= MAX_AUTOMATION_LANES {
                        return Err(format!(
                            "automation lane limit reached ({MAX_AUTOMATION_LANES})"
                        ));
                    }
                    next.automation.push(lane);
                }
                touched = true;
            }
        }
        if !touched {
            return Err("set_automation: provide 'lanes' and/or clear/replace".into());
        }
        next.sanitize();
        self.push_undo("AI: set automation");
        next.modified = true;
        self.module = next;
        Ok(self.routing_json())
    }
}

fn automation_param_name(p: AutomationParam) -> &'static str {
    match p {
        AutomationParam::Volume => "volume",
        AutomationParam::Pan => "pan",
        AutomationParam::Filter => "filter",
        AutomationParam::Pwm => "pwm",
    }
}

fn parse_automation_param(s: &str) -> Result<AutomationParam, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "volume" | "vol" => Ok(AutomationParam::Volume),
        "pan" | "panning" => Ok(AutomationParam::Pan),
        "filter" | "lpf" | "cutoff" => Ok(AutomationParam::Filter),
        "pwm" | "pulse" | "pulse_width" => Ok(AutomationParam::Pwm),
        other => Err(format!(
            "unknown automation param '{other}' (use volume|pan|filter|pwm)"
        )),
    }
}

fn macro_kind_name(kind: MacroTargetKind) -> &'static str {
    match kind {
        MacroTargetKind::None => "none",
        MacroTargetKind::MasterFx => "mfx",
        MacroTargetKind::SendA => "send_a",
        MacroTargetKind::SendB => "send_b",
        MacroTargetKind::ChannelFilter => "filter",
        MacroTargetKind::BusReturn => "return",
        MacroTargetKind::DuckDepth => "duck",
    }
}

fn parse_macro_kind(s: &str) -> Result<MacroTargetKind, String> {
    match s.trim().to_ascii_lowercase().replace('-', "_").as_str() {
        "none" => Ok(MacroTargetKind::None),
        "mfx" | "masterfx" | "master_fx" => Ok(MacroTargetKind::MasterFx),
        "send_a" | "senda" => Ok(MacroTargetKind::SendA),
        "send_b" | "sendb" => Ok(MacroTargetKind::SendB),
        "filter" | "channel_filter" | "chipfilter" | "ch_filter" => {
            Ok(MacroTargetKind::ChannelFilter)
        }
        "return" | "bus_return" | "busreturn" | "bus" => Ok(MacroTargetKind::BusReturn),
        "duck" | "duck_depth" | "duckdepth" => Ok(MacroTargetKind::DuckDepth),
        other => Err(format!(
            "unknown macro target kind '{other}' (use none|mfx|send_a|send_b|filter|return|duck)"
        )),
    }
}

fn macro_target_string(t: MacroTarget) -> String {
    let t = t.sanitized();
    match t.kind {
        MacroTargetKind::None => "none".to_string(),
        MacroTargetKind::MasterFx => format!("mfx:{}", t.index),
        MacroTargetKind::SendA => format!("send_a:{}", t.index),
        MacroTargetKind::SendB => format!("send_b:{}", t.index),
        MacroTargetKind::ChannelFilter => format!("filter:{}", t.index),
        MacroTargetKind::BusReturn => format!("return:{}", t.index),
        MacroTargetKind::DuckDepth => format!("duck:{}", t.index),
    }
}

fn parse_macro_target(s: &str) -> Result<MacroTarget, String> {
    let raw = s.trim().to_ascii_lowercase();
    if raw.is_empty() || raw == "none" {
        return Ok(MacroTarget::default());
    }
    let (kind_s, idx_s) = raw
        .split_once(':')
        .or_else(|| raw.split_once(' '))
        .ok_or_else(|| {
            format!("invalid macro target '{s}' (use e.g. mfx:11, send_a:0, return:1)")
        })?;
    let kind = parse_macro_kind(kind_s)?;
    let index = idx_s
        .trim()
        .parse::<usize>()
        .map_err(|_| format!("invalid target index in macro target '{s}'"))?;
    if kind == MacroTargetKind::None {
        return Ok(MacroTarget::default());
    }
    if index >= kind.target_count() {
        return Err(format!(
            "target index {index} out of range for {} (0..{})",
            kind.label(),
            kind.target_count().saturating_sub(1)
        ));
    }
    Ok(MacroTarget {
        kind,
        index: index as u8,
    })
}

#[cfg(test)]
mod tests {
    use crate::json::Json;

    #[test]
    fn routing_tools_validate_apply_in_one_undo_and_read_back() {
        let mut s = crate::agent_api::AgentSession::from_new_song(4);
        let before = s.undo_depth();
        let res = s
            .call_tool(
                "set_routing",
                &Json::parse(
                    r#"{"channels":[{"ch":1,"send_a":40,"send_b":25,"filter":60,"duck_source":0,"duck_depth":80,"duck_release":50}],"buses":{"delay":{"enabled":true,"sync":false,"ms":220,"feedback":50,"tone":70,"return_level":90},"reverb":{"size":75,"damp":40,"predelay":20,"return_level":60}},"macros":[{"index":0,"value":50,"target":"mfx:11"},{"index":1,"value":30,"target":"send_a:2"},{"index":2,"value":100,"target":"send_b:0"}]}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(s.undo_depth(), before + 1);
        assert_eq!(s.module.channel_send_a[1], 40);
        assert_eq!(s.module.channel_send_b[1], 25);
        assert_eq!(s.module.channel_filter[1], 60);
        assert_eq!(s.module.channel_duck[1].source, 0);
        assert_eq!(s.module.channel_duck[1].depth, 80);
        assert_eq!(s.module.channel_duck[1].release_ms, 50);
        assert!(!s.module.send_buses.delay.sync);
        assert_eq!(s.module.send_buses.delay.ms, 220);
        assert_eq!(s.module.send_buses.reverb.size, 75);
        assert_eq!(s.module.master_fx.reverb_mix, 50);
        assert_eq!(s.module.channel_send_a[2], 30, "send_a macro applies");
        assert_eq!(s.module.channel_send_b[0], 100, "send_b macro applies");
        let ch1 = res
            .get("channels")
            .and_then(Json::as_array)
            .unwrap()
            .get(1)
            .unwrap();
        assert_eq!(ch1.get("send_a").and_then(Json::as_i64), Some(40));
        assert_eq!(ch1.get("duck_source").and_then(Json::as_i64), Some(0));
        let m0 = res
            .get("macros")
            .and_then(Json::as_array)
            .unwrap()
            .first()
            .unwrap();
        assert_eq!(m0.get("target").and_then(Json::as_str), Some("mfx:11"));

        // Automation: replace the volume lane deterministically.
        let before_auto = s.undo_depth();
        s.call_tool(
            "set_automation",
            &Json::parse(
                r#"{"replace":true,"lanes":[{"ch":1,"param":"volume","points":[[64,100],[0,20]]},{"ch":1,"param":"filter","points":[{"row":0,"value":100},{"row":32,"value":30}]}]}"#,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(s.undo_depth(), before_auto + 1);
        assert_eq!(s.module.automation.len(), 2);
        assert_eq!(s.module.automation[0].points[0].row, 0);
        assert_eq!(s.module.automation[0].points[0].value, 20);
        assert_eq!(s.module.automation[0].points[1].row, 64);
        assert_eq!(
            s.module.automation[1].param,
            crate::model::AutomationParam::Filter
        );
        let routing = s.call_tool("get_routing", &Json::obj(vec![])).unwrap();
        assert_eq!(
            routing
                .get("automation")
                .and_then(Json::as_array)
                .map(|a| a.len()),
            Some(2)
        );

        // Validation failures must not push undo or mutate the module.
        let undo_now = s.undo_depth();
        assert!(s
            .call_tool(
                "set_routing",
                &Json::parse(r#"{"channels":[{"ch":9,"send_a":50}]}"#).unwrap()
            )
            .is_err());
        assert!(s
            .call_tool(
                "set_routing",
                &Json::parse(r#"{"macros":[{"index":0,"target":"mfx:99"}]}"#).unwrap()
            )
            .is_err());
        assert!(s
            .call_tool(
                "set_automation",
                &Json::parse(r#"{"lanes":[{"ch":0,"param":"bogus","points":[[0,50]]}]}"#).unwrap()
            )
            .is_err());
        assert_eq!(s.undo_depth(), undo_now);
        assert_eq!(s.module.automation.len(), 2);

        // One undo reverts the whole automation edit.
        s.call_tool("undo", &Json::obj(vec![])).unwrap();
        assert!(s.module.automation.is_empty());
    }

    #[test]
    fn headless_mixer_state_persists_in_projects_and_resets_on_other_songs() {
        let mut s = crate::agent_api::AgentSession::from_new_song(4);
        let before = s.undo_depth();
        let res = s
            .call_tool(
                "set_mixer",
                &Json::parse(
                    r#"{"master_volume":70,"limiter_enabled":false,"limiter_ceiling_db":-3.0,"channels":[{"ch":1,"volume":140,"pan":40,"width":160,"mute":true,"solo":false}]}"#,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(s.undo_depth(), before + 1);
        assert_eq!(res.get("master_volume").and_then(Json::as_i64), Some(70));
        assert_eq!(
            res.get("limiter_enabled").and_then(Json::as_bool),
            Some(false)
        );
        assert!(
            res.get("limiter_ceiling_db")
                .and_then(Json::as_f64)
                .unwrap()
                < -2.9
        );
        let ch1 = res.get("channels").and_then(Json::as_array).unwrap()[1].clone();
        assert_eq!(ch1.get("volume").and_then(Json::as_i64), Some(140));
        assert_eq!(ch1.get("pan").and_then(Json::as_i64), Some(40));
        assert_eq!(ch1.get("width").and_then(Json::as_i64), Some(160));
        assert_eq!(ch1.get("mute").and_then(Json::as_bool), Some(true));
        assert_eq!(s.module.mixer.master_volume, 70);
        assert_eq!(s.module.mixer.channel_volume[1], 140);
        assert!(s.module.mixer.mute[1]);
        assert!(!s.module.mixer.limiter_enabled);
        assert_eq!(s.mix.master_volume, 70);
        assert_eq!(s.mix.channel_volume[1], 140);
        assert!(!s.limiter_enabled);

        // Project saves the mixer/limiter; loading it fills a fresh session
        // (including the analysis mixer snapshot and limiter state).
        let dir = std::env::temp_dir();
        let project = dir.join(format!("loomtrak_mcp_mix_{}.loomtrak", std::process::id()));
        s.call_tool(
            "save_song",
            &Json::obj(vec![(
                "path",
                Json::str(project.to_string_lossy().to_string()),
            )]),
        )
        .unwrap();
        let mut t = crate::agent_api::AgentSession::from_new_song(2);
        t.call_tool(
            "load_song",
            &Json::obj(vec![(
                "path",
                Json::str(project.to_string_lossy().to_string()),
            )]),
        )
        .unwrap();
        assert_eq!(t.module.mixer.master_volume, 70);
        assert_eq!(t.module.mixer.channel_volume[1], 140);
        assert_eq!(t.module.mixer.channel_pan[1], 40);
        assert_eq!(t.module.mixer.channel_width[1], 160);
        assert!(t.module.mixer.mute[1]);
        assert!(!t.module.mixer.limiter_enabled);
        assert_eq!(
            t.mix,
            crate::engine::MixSnapshot::from_mixer_state(&t.module.mixer)
        );
        assert!(!t.limiter_enabled);
        let state = t.call_tool("get_mixer_state", &Json::obj(vec![])).unwrap();
        assert_eq!(state.get("master_volume").and_then(Json::as_i64), Some(70));
        assert_eq!(
            state.get("limiter_enabled").and_then(Json::as_bool),
            Some(false)
        );

        // Loading a plain XM (no MIXS) resets the session's mixer/limiter.
        let xm = dir.join(format!("loomtrak_mcp_mix_{}.xm", std::process::id()));
        crate::save_module(&xm, &crate::model::Module::new(4)).unwrap();
        t.call_tool(
            "load_song",
            &Json::obj(vec![("path", Json::str(xm.to_string_lossy().to_string()))]),
        )
        .unwrap();
        assert_eq!(t.module.mixer, crate::model::MixerState::default());
        assert_eq!(t.mix, crate::engine::MixSnapshot::default());
        assert!(t.limiter_enabled);
        let _ = std::fs::remove_file(&project);
        let _ = std::fs::remove_file(&xm);

        // Undo restores the previous stored mixer in a headless session.
        let mut u = crate::agent_api::AgentSession::from_new_song(2);
        u.call_tool(
            "set_mixer",
            &Json::parse(r#"{"master_volume":60}"#).unwrap(),
        )
        .unwrap();
        assert_eq!(u.module.mixer.master_volume, 60);
        u.call_tool("undo", &Json::obj(vec![])).unwrap();
        assert_eq!(u.module.mixer.master_volume, 100);
        assert_eq!(u.mix.master_volume, 100);

        // Invalid channels fail without pushing undo or changing the mixer, and
        // live-only controls are reported clearly in headless mode.
        let undo_now = u.undo_depth();
        assert!(u
            .call_tool(
                "set_mixer",
                &Json::parse(r#"{"channels":[{"ch":9,"volume":50}]}"#).unwrap()
            )
            .is_err());
        assert_eq!(u.undo_depth(), undo_now);
        assert!(u
            .call_tool("set_mixer", &Json::parse(r#"{"swing":60}"#).unwrap())
            .is_err());
        assert_eq!(u.module.mixer, crate::model::MixerState::default());
    }
}
