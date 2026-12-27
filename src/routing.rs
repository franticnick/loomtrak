//! Per-channel routing, send buses, sidechain ducking, automation lanes,
//! macros and MIDI mappings: `.loomtrak` `MIXR` chunk persistence and helpers.
//!
//! All routing state lives on [`Module`] (so it is part of undo snapshots and
//! shared with the live engine) and round-trips losslessly in the trailing
//! `MIXR` chunk. Older projects without the chunk decode to defaults: zero
//! sends, fully open channel filters, ducking off, no automation, neutral
//! macros and an empty MIDI map.

use crate::error::{format_err, Result};
use crate::model::{
    AutomationLane, AutomationParam, AutomationPoint, ChannelDucking, DelayBus, Macro, MacroTarget,
    MacroTargetKind, MidiMapping, MidiTarget, Module, ReverbBus, SendBuses, DEFAULT_CHANNEL_FILTER,
    MAX_AUTOMATION_LANES, MAX_AUTOMATION_POINTS, MAX_CHANNELS, MAX_MACROS, MAX_MIDI_MAPPINGS,
};

const MIXR_VERSION: u8 = 1;

/// True when every routing feature is at its neutral default, so the `MIXR`
/// chunk can be omitted from saved projects.
pub fn routing_is_default(m: &Module) -> bool {
    m.channel_send_a == [0; MAX_CHANNELS]
        && m.channel_send_b == [0; MAX_CHANNELS]
        && m.channel_filter == [DEFAULT_CHANNEL_FILTER; MAX_CHANNELS]
        && m.channel_duck == [ChannelDucking::default(); MAX_CHANNELS]
        && m.send_buses == SendBuses::default()
        && m.automation.is_empty()
        && m.macros == [Macro::default(); MAX_MACROS]
        && m.midi_map.is_empty()
}

fn put_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// Encode the routing payload for a trailing `MIXR` chunk.
pub fn encode_routing(m: &Module) -> Vec<u8> {
    let channels = m.channels.clamp(1, MAX_CHANNELS);
    let mut out = Vec::new();
    out.push(MIXR_VERSION);
    out.push(channels as u8);
    for i in 0..channels {
        out.push(m.channel_send_a[i].min(100));
        out.push(m.channel_send_b[i].min(100));
        out.push(m.channel_filter[i].min(100));
        let duck = m.channel_duck[i].sanitized();
        out.push(duck.source);
        out.push(duck.depth);
        put_u16(&mut out, duck.release_ms);
    }
    let delay = m.send_buses.delay.sanitized();
    let dflags = u8::from(delay.enabled) | (u8::from(delay.sync) << 1);
    out.push(dflags);
    out.push(delay.div);
    put_u16(&mut out, delay.ms);
    out.push(delay.feedback);
    out.push(delay.tone);
    out.push(delay.return_level);
    let reverb = m.send_buses.reverb.sanitized();
    out.push(u8::from(reverb.enabled));
    out.push(reverb.size);
    out.push(reverb.damp);
    out.push(reverb.predelay);
    out.push(reverb.return_level);
    for mac in &m.macros {
        let mac = mac.sanitized();
        out.push(mac.value);
        out.push(mac.target.kind.index() as u8);
        out.push(mac.target.index);
    }
    let lanes: Vec<AutomationLane> = m
        .automation
        .iter()
        .take(MAX_AUTOMATION_LANES)
        .cloned()
        .map(|l| l.sanitized())
        .filter(|l| !l.points.is_empty())
        .collect();
    put_u32(&mut out, lanes.len() as u32);
    for lane in &lanes {
        out.push(lane.channel);
        out.push(lane.param.index() as u8);
        put_u32(&mut out, lane.points.len() as u32);
        for p in &lane.points {
            put_u32(&mut out, p.row);
            out.push(p.value.min(100));
        }
    }
    let maps: Vec<MidiMapping> = m
        .midi_map
        .iter()
        .take(MAX_MIDI_MAPPINGS)
        .copied()
        .map(|x| x.sanitized())
        .collect();
    put_u32(&mut out, maps.len() as u32);
    for map in &maps {
        out.push(map.channel);
        out.push(map.controller);
        match map.target {
            MidiTarget::MasterFx(k) => {
                out.push(0);
                out.push(k);
            }
            MidiTarget::Macro(i) => {
                out.push(1);
                out.push(i);
            }
        }
    }
    out
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|&e| e <= self.data.len())
            .ok_or_else(|| {
                crate::error::Ft2Error::Format("truncated LoomTrak routing chunk".into())
            })?;
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

/// Decode a `MIXR` chunk into `module`'s routing fields.
pub fn decode_routing(data: &[u8], module: &mut Module) -> Result<()> {
    let mut r = Reader::new(data);
    let version = r.u8()?;
    if version != MIXR_VERSION {
        return format_err(format!(
            "unsupported LoomTrak routing MIXR version {version}"
        ));
    }
    let channels = r.u8()? as usize;
    if channels == 0 || channels > MAX_CHANNELS {
        return format_err("invalid LoomTrak routing channel count");
    }
    module.channel_send_a = [0; MAX_CHANNELS];
    module.channel_send_b = [0; MAX_CHANNELS];
    module.channel_filter = [DEFAULT_CHANNEL_FILTER; MAX_CHANNELS];
    module.channel_duck = [ChannelDucking::default(); MAX_CHANNELS];
    for i in 0..channels {
        let sa = r.u8()?;
        let sb = r.u8()?;
        let flt = r.u8()?;
        let source = r.u8()?;
        let depth = r.u8()?;
        let release = r.u16()?;
        module.channel_send_a[i] = sa.min(100);
        module.channel_send_b[i] = sb.min(100);
        module.channel_filter[i] = flt.min(100);
        module.channel_duck[i] = ChannelDucking {
            source,
            depth,
            release_ms: release,
        }
        .sanitized();
    }
    let dflags = r.u8()?;
    let delay = DelayBus {
        enabled: dflags & 1 != 0,
        sync: dflags & 2 != 0,
        div: r.u8()?,
        ms: r.u16()?,
        feedback: r.u8()?,
        tone: r.u8()?,
        return_level: r.u8()?,
    }
    .sanitized();
    let reverb = ReverbBus {
        enabled: r.u8()? != 0,
        size: r.u8()?,
        damp: r.u8()?,
        predelay: r.u8()?,
        return_level: r.u8()?,
    }
    .sanitized();
    module.send_buses = SendBuses { delay, reverb };
    let mut macros = [Macro::default(); MAX_MACROS];
    for mac in &mut macros {
        let value = r.u8()?;
        let kind = MacroTargetKind::from_index(r.u8()? as usize);
        let index = r.u8()?;
        *mac = Macro {
            value,
            target: MacroTarget { kind, index },
        }
        .sanitized();
    }
    module.macros = macros;
    let lane_count = r.u32()? as usize;
    if lane_count > MAX_AUTOMATION_LANES {
        return format_err("LoomTrak routing automation lane count exceeds limit");
    }
    let mut lanes = Vec::with_capacity(lane_count);
    for _ in 0..lane_count {
        let channel = r.u8()?;
        let param = AutomationParam::from_index(r.u8()? as usize);
        let point_count = r.u32()? as usize;
        if point_count > MAX_AUTOMATION_POINTS {
            return format_err("LoomTrak routing automation point count exceeds limit");
        }
        let mut points = Vec::with_capacity(point_count);
        for _ in 0..point_count {
            let row = r.u32()?;
            let value = r.u8()?.min(100);
            points.push(AutomationPoint { row, value });
        }
        let lane = AutomationLane {
            channel,
            param,
            points,
        }
        .sanitized();
        if !lane.points.is_empty() {
            lanes.push(lane);
        }
    }
    module.automation = lanes;
    let map_count = r.u32()? as usize;
    if map_count > MAX_MIDI_MAPPINGS {
        return format_err("LoomTrak routing MIDI mapping count exceeds limit");
    }
    let mut maps = Vec::with_capacity(map_count);
    for _ in 0..map_count {
        let channel = r.u8()?;
        let controller = r.u8()?;
        let kind = r.u8()?;
        let idx = r.u8()?;
        let target = match kind {
            0 => MidiTarget::MasterFx(idx),
            1 => MidiTarget::Macro(idx),
            other => {
                return format_err(format!("invalid LoomTrak routing MIDI target tag {other}"))
            }
        };
        maps.push(
            MidiMapping {
                channel,
                controller,
                target,
            }
            .sanitized(),
        );
    }
    module.midi_map = maps;
    if r.pos != data.len() {
        return format_err("LoomTrak routing chunk length mismatch");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MASTER_FX_KNOB_NAMES;

    #[test]
    fn default_module_has_default_routing() {
        let m = Module::new(8);
        assert!(routing_is_default(&m));
        assert_eq!(m.channel_filter[0], 100);
        assert_eq!(m.channel_duck[0], ChannelDucking::default());
        assert!(m.channel_duck[0].source_channel(8).is_none());
    }

    #[test]
    fn mixr_round_trips_full_routing_state() {
        let mut m = Module::new(6);
        m.channel_send_a[0] = 35;
        m.channel_send_b[1] = 70;
        m.channel_filter[2] = 42;
        m.channel_duck[2] = ChannelDucking {
            source: 0,
            depth: 85,
            release_ms: 220,
        };
        m.send_buses.delay.div = 3;
        m.send_buses.delay.feedback = 55;
        m.send_buses.reverb.size = 77;
        m.automation.push(AutomationLane {
            channel: 1,
            param: AutomationParam::Filter,
            points: vec![
                AutomationPoint { row: 64, value: 80 },
                AutomationPoint { row: 0, value: 20 },
            ],
        });
        m.macros[0] = Macro {
            value: 64,
            target: MacroTarget {
                kind: MacroTargetKind::MasterFx,
                index: 11,
            },
        };
        m.midi_map.push(MidiMapping {
            channel: 0,
            controller: 74,
            target: MidiTarget::MasterFx(0),
        });
        m.midi_map.push(MidiMapping {
            channel: 1,
            controller: 1,
            target: MidiTarget::Macro(1),
        });
        assert!(!routing_is_default(&m));
        let bytes = encode_routing(&m);
        let mut decoded = Module::new(6);
        decode_routing(&bytes, &mut decoded).unwrap();
        assert_eq!(decoded.channel_send_a[0], 35);
        assert_eq!(decoded.channel_send_b[1], 70);
        assert_eq!(decoded.channel_filter[2], 42);
        assert_eq!(decoded.channel_duck[2].source, 0);
        assert_eq!(decoded.channel_duck[2].depth, 85);
        assert_eq!(decoded.channel_duck[2].release_ms, 220);
        assert_eq!(decoded.send_buses.delay.div, 3);
        assert_eq!(decoded.send_buses.reverb.size, 77);
        assert_eq!(decoded.automation.len(), 1);
        assert_eq!(decoded.automation[0].points[0].row, 0);
        assert_eq!(decoded.automation[0].points[1].row, 64);
        assert_eq!(decoded.macros[0].value, 64);
        assert_eq!(decoded.macros[0].target.index, 11);
        assert_eq!(decoded.midi_map.len(), 2);
        assert_eq!(decoded.midi_map[0].target, MidiTarget::MasterFx(0));
        assert_eq!(decoded.midi_map[1].target, MidiTarget::Macro(1));
        // Encoding is deterministic.
        assert_eq!(bytes, encode_routing(&decoded));
    }

    #[test]
    fn malformed_mixr_chunks_are_rejected() {
        let mut m = Module::new(4);
        let bytes = encode_routing(&m);
        assert!(decode_routing(&bytes[..3], &mut m).is_err());
        let mut bad = bytes.clone();
        bad[0] = 9;
        assert!(decode_routing(&bad, &mut m).is_err());
        let mut trailing = bytes;
        trailing.push(0);
        assert!(decode_routing(&trailing, &mut m).is_err());
    }

    #[test]
    fn automation_value_at_interpolates_and_holds() {
        let lane = AutomationLane {
            channel: 0,
            param: AutomationParam::Volume,
            points: vec![
                AutomationPoint { row: 10, value: 0 },
                AutomationPoint {
                    row: 20,
                    value: 100,
                },
            ],
        };
        assert_eq!(lane.value_at(0.0), Some(0.0));
        assert_eq!(lane.value_at(10.0), Some(0.0));
        assert_eq!(lane.value_at(15.0), Some(50.0));
        assert_eq!(lane.value_at(20.0), Some(100.0));
        assert_eq!(lane.value_at(99.0), Some(100.0));
        let empty = AutomationLane {
            points: vec![],
            ..lane
        };
        assert_eq!(empty.value_at(0.0), None);
    }

    #[test]
    fn macros_write_absolute_targets_and_midi_targets_apply() {
        let mut m = Module::new(4);
        m.master_fx.delay_sync = false;
        m.set_macro_target(
            0,
            MacroTarget {
                kind: MacroTargetKind::MasterFx,
                index: 11,
            },
        );
        m.set_macro_value(0, 50);
        assert_eq!(m.master_fx.reverb_mix, 50);
        m.set_macro_target(
            1,
            MacroTarget {
                kind: MacroTargetKind::SendA,
                index: 2,
            },
        );
        m.set_macro_value(1, 77);
        assert_eq!(m.channel_send_a[2], 77);
        m.set_macro_target(
            2,
            MacroTarget {
                kind: MacroTargetKind::BusReturn,
                index: 0,
            },
        );
        m.set_macro_value(2, 33);
        assert_eq!(m.send_buses.delay.return_level, 33);
        m.set_macro_target(
            3,
            MacroTarget {
                kind: MacroTargetKind::DuckDepth,
                index: 1,
            },
        );
        m.set_macro_value(3, 90);
        assert_eq!(m.channel_duck[1].depth, 90);

        m.apply_midi_target(MidiTarget::MasterFx(4), 127);
        assert_eq!(m.master_fx.delay_ms, 1500);
        m.apply_midi_target(MidiTarget::MasterFx(4), 0);
        assert_eq!(m.master_fx.delay_ms, 40);
        m.apply_midi_target(MidiTarget::Macro(1), 127);
        assert_eq!(m.channel_send_a[2], 100);
        let added = m.set_midi_mapping(MidiMapping {
            channel: 2,
            controller: 20,
            target: MidiTarget::MasterFx(0),
        });
        assert!(added);
        let replaced = m.set_midi_mapping(MidiMapping {
            channel: 2,
            controller: 20,
            target: MidiTarget::MasterFx(3),
        });
        assert!(!replaced);
        assert_eq!(m.midi_map.len(), 1);
        assert_eq!(m.midi_map[0].target, MidiTarget::MasterFx(3));
        assert_eq!(m.clear_midi_target(MidiTarget::MasterFx(3)), 1);
        assert!(m.midi_map.is_empty());
        assert_eq!(MASTER_FX_KNOB_NAMES[11], "REVERB MIX");
    }

    #[test]
    fn project_mixr_chunk_roundtrips_routing_and_is_omitted_by_default() {
        let default_project = crate::project::encode_project(&Module::new(4)).unwrap();
        assert!(!default_project.windows(4).any(|w| w == b"MIXR"));

        let mut m = Module::new(4);
        m.channel_send_a[0] = 55;
        m.channel_send_b[2] = 25;
        m.channel_filter[1] = 40;
        m.channel_duck[2] = ChannelDucking {
            source: 0,
            depth: 90,
            release_ms: 180,
        };
        m.send_buses.delay.return_level = 65;
        m.send_buses.reverb.damp = 30;
        m.automation.push(AutomationLane {
            channel: 1,
            param: AutomationParam::Volume,
            points: vec![
                AutomationPoint { row: 0, value: 100 },
                AutomationPoint { row: 64, value: 30 },
            ],
        });
        m.macros[0] = Macro {
            value: 50,
            target: MacroTarget {
                kind: MacroTargetKind::MasterFx,
                index: 11,
            },
        };
        m.midi_map.push(MidiMapping {
            channel: 0,
            controller: 74,
            target: MidiTarget::MasterFx(0),
        });
        let bytes = crate::project::encode_project(&m).unwrap();
        assert!(bytes.windows(4).any(|w| w == b"MIXR"));
        let decoded = crate::project::parse_project(&bytes).unwrap();
        assert_eq!(decoded.channel_send_a[0], 55);
        assert_eq!(decoded.channel_send_b[2], 25);
        assert_eq!(decoded.channel_filter[1], 40);
        assert_eq!(decoded.channel_duck[2].source, 0);
        assert_eq!(decoded.channel_duck[2].depth, 90);
        assert_eq!(decoded.channel_duck[2].release_ms, 180);
        assert_eq!(decoded.send_buses.delay.return_level, 65);
        assert_eq!(decoded.send_buses.reverb.damp, 30);
        assert_eq!(decoded.automation.len(), 1);
        assert_eq!(decoded.automation[0].points[1].value, 30);
        assert_eq!(decoded.macros[0].value, 50);
        assert_eq!(decoded.macros[0].target.index, 11);
        assert_eq!(decoded.midi_map.len(), 1);
        assert_eq!(decoded.midi_map[0].target, MidiTarget::MasterFx(0));
    }

    #[test]
    fn song_row_offsets_follow_order_primary_pattern_rows() {
        let mut m = Module::new(4);
        m.patterns[0].rows = 32;
        m.patterns.push(crate::model::Pattern::new(64, 4));
        m.orders = vec![0, 1, 0];
        assert_eq!(m.rows_before_order(0), 0);
        assert_eq!(m.rows_before_order(1), 32);
        assert_eq!(m.rows_before_order(2), 96);
        assert_eq!(m.first_song_row_of_pattern(0), 0);
        assert_eq!(m.first_song_row_of_pattern(1), 32);
    }
}
