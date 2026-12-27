//! Deterministic Standard MIDI File (SMF type 1) writer.
//!
//! Tracker timing is mapped exactly: one pattern row lasts `speed` tracker
//! ticks and a MIDI quarter note is 24 tracker ticks (classic XM/MOD tick
//! timing `2.5 / BPM` seconds), so with 96 PPQ each tracker tick is 4 MIDI
//! ticks and each row is `speed * 4` MIDI ticks. The order list (including
//! arranger lane overrides, flattened exactly like XM/Mod export) becomes the
//! timeline. Each active tracker channel is written to its own SMF track with
//! note on/off, note-delay (`EDx`) timing, volume-column CC7, panning-effect
//! (`8xx`) CC10, a starting Program Change from the first instrument used and
//! markers at every order boundary.

use crate::json::Json;
use crate::model::{Cell, Module, Pattern, FX_EXTENDED, MAX_CHANNELS, NOTE_OFF};

/// MIDI ticks per quarter note. Keeps every tracker tick integral (24 / 6).
pub const MIDI_PPQ: u16 = 96;
/// MIDI clocks per tracker tick: PPQ / 24 ticks-per-quarter.
const TICKS_PER_TRACKER_TICK: u32 = MIDI_PPQ as u32 / 24;
/// MIDI channels available in the format.
const MIDI_CHANNELS: usize = 16;

/// Which part of the song to render to MIDI.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum MidiExportScope {
    /// The full song order list with Arranger lanes flattened.
    #[default]
    Song,
    /// One pattern, starting at row 0.
    Pattern { pattern: usize },
    /// A row/channel block of one pattern, compacted to start at row 0.
    Selection {
        pattern: usize,
        row_start: usize,
        row_end: usize,
        channels: Vec<usize>,
    },
}

#[derive(Clone, Debug, Default)]
pub struct MidiExportOptions {
    /// Optional 0-based tracker channel filter (order preserved, duplicates
    /// removed). Omit to export every channel that has notes. Ignored for
    /// Selection, whose channels come from the block.
    pub channels: Option<Vec<usize>>,
    /// Optional tempo override in BPM (defaults to the module BPM).
    pub bpm: Option<u16>,
    /// Song, current pattern, or selected pattern block.
    pub scope: MidiExportScope,
}

#[derive(Clone, Debug)]
pub struct MidiTrackInfo {
    pub tracker_ch: usize,
    pub midi_ch: u8,
    pub name: String,
    pub notes: usize,
}

#[derive(Clone, Debug)]
pub struct MidiExportResult {
    pub bytes: Vec<u8>,
    pub tracks: Vec<MidiTrackInfo>,
    pub notes: usize,
    pub duration_ticks: u32,
    pub duration_s: f64,
    pub bpm: u16,
    pub scope_label: String,
    pub omitted_channels: Vec<usize>,
    pub warnings: Vec<String>,
}

fn vlq(mut value: u32, out: &mut Vec<u8>) {
    value &= 0x0FFF_FFFF;
    let mut stack = [0u8; 4];
    let mut n = 0usize;
    stack[n] = (value & 0x7F) as u8;
    n += 1;
    value >>= 7;
    while value > 0 {
        stack[n] = ((value & 0x7F) as u8) | 0x80;
        n += 1;
        value >>= 7;
    }
    for i in (0..n).rev() {
        out.push(stack[i]);
    }
}

fn push_event(track: &mut Vec<u8>, last_tick: &mut u32, tick: u32, data: &[u8]) {
    let t = tick.max(*last_tick);
    vlq(t - *last_tick, track);
    track.extend_from_slice(data);
    *last_tick = t;
}

#[derive(Clone, Debug)]
enum EvKind {
    Meta(Vec<u8>),
    Program(u8, u8),
    Control(u8, u8, u8),
    NoteOff(u8, u8),
    NoteOn(u8, u8, u8),
}

#[derive(Clone, Debug)]
struct TimedEvent {
    tick: u32,
    /// Ordering at equal ticks: meta/program/CC first, then note-offs, then
    /// note-ons. (CC before note-on for a new row's volume.)
    priority: u8,
    kind: EvKind,
}

fn sort_events(events: &mut [TimedEvent]) {
    events.sort_by(|a, b| a.tick.cmp(&b.tick).then(a.priority.cmp(&b.priority)));
}

fn write_track(events: &[TimedEvent], end_tick: u32) -> Vec<u8> {
    let mut data = Vec::new();
    let mut last = 0u32;
    for ev in events {
        match &ev.kind {
            EvKind::Meta(bytes) => push_event(&mut data, &mut last, ev.tick, bytes),
            EvKind::Program(ch, prog) => {
                push_event(&mut data, &mut last, ev.tick, &[0xC0 | (ch & 0x0F), *prog]);
            }
            EvKind::Control(ch, cc, val) => {
                push_event(
                    &mut data,
                    &mut last,
                    ev.tick,
                    &[0xB0 | (ch & 0x0F), *cc, *val],
                );
            }
            EvKind::NoteOff(ch, note) => {
                push_event(
                    &mut data,
                    &mut last,
                    ev.tick,
                    &[0x80 | (ch & 0x0F), *note, 0],
                );
            }
            EvKind::NoteOn(ch, note, vel) => {
                push_event(
                    &mut data,
                    &mut last,
                    ev.tick,
                    &[0x90 | (ch & 0x0F), *note, *vel],
                );
            }
        }
    }
    // End of track meta event.
    let final_tick = end_tick.max(last);
    push_event(&mut data, &mut last, final_tick, &[0xFF, 0x2F, 0x00]);
    let mut chunk = Vec::with_capacity(data.len() + 8);
    chunk.extend_from_slice(b"MTrk");
    chunk.extend_from_slice(&(data.len() as u32).to_be_bytes());
    chunk.extend_from_slice(&data);
    chunk
}

fn meta_text(kind: u8, text: &str, out: &mut Vec<u8>) {
    let bytes: Vec<u8> = text
        .chars()
        .map(|c| if c.is_ascii() { c as u8 } else { b'?' })
        .collect();
    out.push(0xFF);
    out.push(kind);
    vlq(bytes.len() as u32, out);
    out.extend_from_slice(&bytes);
}

fn note_delay_ticks(cell: &Cell) -> u32 {
    if cell.effect == FX_EXTENDED && (cell.param & 0xF0) == 0xD0 {
        (cell.param & 0x0F) as u32
    } else {
        0
    }
}

fn channel_has_notes(flat: &Module, ch: usize) -> bool {
    let channels = flat.channels;
    for &order_pat in &flat.orders {
        let Some(pat) = flat.patterns.get(order_pat as usize) else {
            continue;
        };
        for row in 0..pat.rows {
            let cell = pat.get(row, ch, channels);
            if (1..=96).contains(&cell.note) {
                return true;
            }
        }
    }
    false
}

fn channel_first_instrument(flat: &Module, ch: usize) -> u8 {
    let channels = flat.channels;
    for &order_pat in &flat.orders {
        let Some(pat) = flat.patterns.get(order_pat as usize) else {
            continue;
        };
        for row in 0..pat.rows {
            let cell = pat.get(row, ch, channels);
            if cell.instrument != 0 {
                return cell.instrument;
            }
        }
    }
    0
}

/// Build a Standard MIDI File (format 1) for `module`.
pub fn export_midi(module: &Module, opts: &MidiExportOptions) -> Result<MidiExportResult, String> {
    let ch_count = module.channels.min(MAX_CHANNELS);
    let (working, scope_channels, scope_label) = match &opts.scope {
        MidiExportScope::Song => (module.clone(), opts.channels.clone(), "song".to_string()),
        MidiExportScope::Pattern { pattern } => {
            if *pattern >= module.patterns.len() {
                return Err(format!(
                    "pattern {pattern} not found (song has {} patterns)",
                    module.patterns.len()
                ));
            }
            let mut m = module.clone();
            m.orders = vec![*pattern as u16];
            m.restart_pos = 0;
            m.arranger = None;
            (m, opts.channels.clone(), format!("pattern {pattern}"))
        }
        MidiExportScope::Selection {
            pattern,
            row_start,
            row_end,
            channels,
        } => {
            let Some(pat) = module.patterns.get(*pattern) else {
                return Err(format!(
                    "pattern {pattern} not found (song has {} patterns)",
                    module.patterns.len()
                ));
            };
            if row_start >= row_end || *row_end > pat.rows {
                return Err(format!(
                    "selection rows [{row_start},{row_end}) are invalid for pattern {pattern} ({} rows)",
                    pat.rows
                ));
            }
            let mut sel_channels = Vec::new();
            for &ch in channels {
                if ch >= ch_count {
                    return Err(format!("channel {ch} out of range"));
                }
                if !sel_channels.contains(&ch) {
                    sel_channels.push(ch);
                }
            }
            if sel_channels.is_empty() {
                return Err("selection MIDI export needs at least one channel".into());
            }
            let height = row_end - row_start;
            let mut new_pat = Pattern::new(height, module.channels);
            for r in 0..height {
                for &ch in &sel_channels {
                    new_pat.set(
                        r,
                        ch,
                        module.channels,
                        pat.get(row_start + r, ch, module.channels),
                    );
                }
            }
            let mut m = module.clone();
            let new_idx = m.patterns.len();
            m.patterns.push(new_pat);
            m.orders = vec![new_idx as u16];
            m.restart_pos = 0;
            m.arranger = None;
            let label = format!(
                "selection pattern {pattern} rows {}-{} channels {}",
                row_start,
                row_end.saturating_sub(1),
                sel_channels
                    .iter()
                    .map(|c| format!("{:02X}", c + 1))
                    .collect::<Vec<_>>()
                    .join(",")
            );
            (m, Some(sel_channels), label)
        }
    };
    let flat = working
        .flatten_arrangement()
        .map_err(|e| format!("cannot flatten arrangement for MIDI export: {e}"))?;
    let ch_count = flat.channels.min(MAX_CHANNELS);
    let bpm = opts.bpm.unwrap_or(flat.bpm).clamp(32, 255);
    let speed = flat.speed.clamp(1, 31) as u32;
    let tick_ticks = speed * TICKS_PER_TRACKER_TICK;
    let row_seconds = speed as f64 * 2.5 / bpm as f64;
    let total_orders = flat.orders.len();

    // Selected tracker channels (only channels that actually have notes).
    let mut selected: Vec<usize> = match &scope_channels {
        Some(list) => {
            let mut out = Vec::new();
            for &ch in list {
                if ch >= ch_count {
                    return Err(format!(
                        "channel {ch} out of range (module has {} channels)",
                        ch_count
                    ));
                }
                if !out.contains(&ch) && channel_has_notes(&flat, ch) {
                    out.push(ch);
                }
            }
            out
        }
        None => (0..ch_count)
            .filter(|&ch| channel_has_notes(&flat, ch))
            .collect(),
    };
    if selected.is_empty() {
        if scope_channels.is_some() {
            return Err("the selected channels contain no notes".into());
        }
        return Err("song has no notes to export as MIDI".into());
    }
    let mut omitted = Vec::new();
    if selected.len() > MIDI_CHANNELS {
        omitted = selected.split_off(MIDI_CHANNELS);
    }
    let mut warnings = Vec::new();
    if !omitted.is_empty() {
        warnings.push(format!(
            "only {MIDI_CHANNELS} MIDI channels are available; omitted tracker channel(s) {:?}",
            omitted.iter().map(|c| c + 1).collect::<Vec<_>>()
        ));
    }

    // Order start ticks for markers and channel tracks.
    let mut order_starts = Vec::with_capacity(total_orders);
    let mut cursor = 0u32;
    for &pat_idx in &flat.orders {
        let rows = flat
            .patterns
            .get(pat_idx as usize)
            .map(|p| p.rows)
            .unwrap_or(0) as u32;
        order_starts.push((cursor, pat_idx as usize, rows));
        cursor = cursor.saturating_add(rows.saturating_mul(tick_ticks));
    }
    let end_tick = cursor;
    let duration_s = order_starts
        .iter()
        .map(|&(_, _, rows)| rows as f64 * row_seconds)
        .sum::<f64>();

    // Track 0: conductor track (name, tempo, time signature, order markers).
    let mut conductor: Vec<TimedEvent> = Vec::new();
    conductor.push(TimedEvent {
        tick: 0,
        priority: 0,
        kind: EvKind::Meta({
            let mut m = Vec::new();
            meta_text(
                0x03,
                if flat.name.trim().is_empty() {
                    "LoomTrak Song"
                } else {
                    flat.name.trim()
                },
                &mut m,
            );
            m
        }),
    });
    let mpqn = (60_000_000u32 / bpm.max(1) as u32).clamp(1, 0x00FF_FFFF);
    conductor.push(TimedEvent {
        tick: 0,
        priority: 0,
        kind: EvKind::Meta(vec![
            0xFF,
            0x51,
            0x03,
            ((mpqn >> 16) & 0xFF) as u8,
            ((mpqn >> 8) & 0xFF) as u8,
            (mpqn & 0xFF) as u8,
        ]),
    });
    // 4/4 time signature, 24 MIDI clocks per metronome click, 8 32nds per quarter.
    conductor.push(TimedEvent {
        tick: 0,
        priority: 0,
        kind: EvKind::Meta(vec![0xFF, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08]),
    });
    for (slot, &(tick, pat, rows)) in order_starts.iter().enumerate() {
        let marker = format!("ORD {:02} PAT {:02} ({} rows)", slot, pat, rows);
        let mut m = Vec::new();
        meta_text(0x06, &marker, &mut m);
        conductor.push(TimedEvent {
            tick,
            priority: 0,
            kind: EvKind::Meta(m),
        });
    }
    sort_events(&mut conductor);
    let mut all_tracks: Vec<Vec<u8>> = vec![write_track(&conductor, end_tick)];

    let mut track_infos = Vec::new();
    let mut total_notes = 0usize;
    for (ti, &tracker_ch) in selected.iter().enumerate() {
        let midi_ch = ti as u8;
        let mut events: Vec<TimedEvent> = Vec::new();
        let first_ins = channel_first_instrument(&flat, tracker_ch);
        let mut name = if (1..=128).contains(&first_ins) {
            flat.instruments
                .get(first_ins as usize - 1)
                .map(|ins| ins.name.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("Channel {:02X}", tracker_ch + 1))
        } else {
            format!("Channel {:02X}", tracker_ch + 1)
        };
        name = name.chars().take(48).collect();
        events.push(TimedEvent {
            tick: 0,
            priority: 0,
            kind: EvKind::Meta({
                let mut m = Vec::new();
                meta_text(0x03, &name, &mut m);
                m
            }),
        });
        if first_ins >= 1 {
            events.push(TimedEvent {
                tick: 0,
                priority: 1,
                kind: EvKind::Program(midi_ch, (first_ins - 1).min(127)),
            });
        }
        // Default channel volume/mute-safe setup: CC7 100, CC10 center.
        events.push(TimedEvent {
            tick: 0,
            priority: 1,
            kind: EvKind::Control(midi_ch, 7, 100),
        });
        events.push(TimedEvent {
            tick: 0,
            priority: 1,
            kind: EvKind::Control(midi_ch, 10, 64),
        });

        // Active note for the monophonic tracker channel.
        let mut active: Option<u8> = None;
        let mut track_notes = 0usize;
        for &(order_tick, pat_idx, rows) in &order_starts {
            let Some(pat) = flat.patterns.get(pat_idx) else {
                continue;
            };
            for row in 0..rows as usize {
                let cell = pat.get(row, tracker_ch, ch_count);
                let row_start = order_tick + row as u32 * tick_ticks;
                if cell.note == NOTE_OFF {
                    if let Some(note) = active.take() {
                        events.push(TimedEvent {
                            tick: row_start,
                            priority: 2,
                            kind: EvKind::NoteOff(midi_ch, note),
                        });
                    }
                } else if (1..=96).contains(&cell.note) {
                    let delay = note_delay_ticks(&cell).min(speed.saturating_sub(1));
                    let at = row_start + delay * TICKS_PER_TRACKER_TICK;
                    // Close any previous note at this onset (retrigger cleanly).
                    if let Some(prev) = active.take() {
                        events.push(TimedEvent {
                            tick: at,
                            priority: 2,
                            kind: EvKind::NoteOff(midi_ch, prev),
                        });
                    }
                    if cell.volume >= 0x10 && cell.volume <= 0x50 {
                        let vol = (cell.volume - 0x10) as u32;
                        let cc = ((vol * 127 + 32) / 64).min(127) as u8;
                        events.push(TimedEvent {
                            tick: at,
                            priority: 1,
                            kind: EvKind::Control(midi_ch, 7, cc),
                        });
                    }
                    if cell.effect == 0x08 {
                        events.push(TimedEvent {
                            tick: at,
                            priority: 1,
                            kind: EvKind::Control(midi_ch, 10, cell.param >> 1),
                        });
                    }
                    let midi_note = ((cell.note as i32) + 11).clamp(0, 127) as u8;
                    events.push(TimedEvent {
                        tick: at,
                        priority: 3,
                        kind: EvKind::NoteOn(midi_ch, midi_note, 100),
                    });
                    active = Some(midi_note);
                    track_notes += 1;
                } else if cell.effect == 0x08 {
                    events.push(TimedEvent {
                        tick: row_start,
                        priority: 1,
                        kind: EvKind::Control(midi_ch, 10, cell.param >> 1),
                    });
                }
            }
        }
        if let Some(note) = active.take() {
            events.push(TimedEvent {
                tick: end_tick,
                priority: 2,
                kind: EvKind::NoteOff(midi_ch, note),
            });
        }
        sort_events(&mut events);
        all_tracks.push(write_track(&events, end_tick));
        total_notes += track_notes;
        track_infos.push(MidiTrackInfo {
            tracker_ch,
            midi_ch,
            name,
            notes: track_notes,
        });
    }

    if total_notes == 0 {
        return Err("song has no notes to export as MIDI".into());
    }

    // Assemble SMF header + track chunks.
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"MThd");
    bytes.extend_from_slice(&6u32.to_be_bytes());
    bytes.extend_from_slice(&1u16.to_be_bytes()); // format 1
    bytes.extend_from_slice(&(all_tracks.len() as u16).to_be_bytes());
    bytes.extend_from_slice(&MIDI_PPQ.to_be_bytes());
    for t in all_tracks {
        bytes.extend_from_slice(&t);
    }

    Ok(MidiExportResult {
        bytes,
        tracks: track_infos,
        notes: total_notes,
        duration_ticks: end_tick,
        duration_s,
        bpm,
        scope_label,
        omitted_channels: omitted,
        warnings,
    })
}

/// JSON summary of an export (without the raw bytes).
pub fn export_to_json(res: &MidiExportResult) -> Json {
    let tracks: Vec<Json> = res
        .tracks
        .iter()
        .map(|t| {
            Json::obj(vec![
                ("tracker_ch", Json::int(t.tracker_ch as i64)),
                ("midi_ch", Json::int(t.midi_ch as i64)),
                ("name", Json::str(&t.name)),
                ("notes", Json::int(t.notes as i64)),
            ])
        })
        .collect();
    Json::obj(vec![
        ("format", Json::str("midi")),
        ("scope", Json::str(&res.scope_label)),
        ("type", Json::int(1)),
        ("ppq", Json::int(MIDI_PPQ as i64)),
        ("bpm", Json::int(res.bpm as i64)),
        ("bytes", Json::int(res.bytes.len() as i64)),
        ("notes", Json::int(res.notes as i64)),
        ("duration_ticks", Json::int(res.duration_ticks as i64)),
        (
            "duration_s",
            Json::Number((res.duration_s * 100.0).round() / 100.0),
        ),
        ("tracks", Json::Array(tracks)),
        (
            "omitted_channels",
            Json::Array(
                res.omitted_channels
                    .iter()
                    .map(|&c| Json::int(c as i64))
                    .collect(),
            ),
        ),
        (
            "warnings",
            Json::Array(res.warnings.iter().map(|w| Json::str(w.clone())).collect()),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Cell, LoopType, Pattern, Sample};

    fn midi_module() -> Module {
        let mut m = Module::new(2);
        m.name = "Midi Test".into();
        m.channels = 2;
        m.bpm = 120;
        m.speed = 6;
        m.orders = vec![0, 1];
        m.patterns[0] = Pattern::new(4, 2);
        m.patterns.push(Pattern::new(4, 2));
        m.instruments[0].name = "Bass".into();
        m.instruments[0].samples.push(Sample {
            data: vec![0.1f32; 100].into(),
            loop_type: LoopType::Forward,
            loop_length: 100,
            ..Sample::default()
        });
        m.instruments[1].name = "Lead".into();
        m.instruments[1].samples.push(Sample {
            data: vec![0.1f32; 100].into(),
            loop_type: LoopType::Forward,
            loop_length: 100,
            ..Sample::default()
        });
        m.patterns[0].set(
            0,
            0,
            2,
            Cell {
                note: 49, // C-4 -> MIDI 60
                instrument: 1,
                volume: 0x10 + 64,
                ..Cell::default()
            },
        );
        m.patterns[0].set(
            1,
            0,
            2,
            Cell {
                note: 49,
                instrument: 1,
                effect: FX_EXTENDED,
                param: 0xD3, // ED3: 3 ticks late
                ..Cell::default()
            },
        );
        m.patterns[0].set(
            2,
            1,
            2,
            Cell {
                note: 61, // C-5 -> MIDI 72
                instrument: 2,
                effect: 0x08,
                param: 0xFF,
                ..Cell::default()
            },
        );
        m.patterns[0].set(
            3,
            1,
            2,
            Cell {
                note: NOTE_OFF,
                ..Cell::default()
            },
        );
        m.patterns[1].set(
            0,
            0,
            2,
            Cell {
                note: 50,
                instrument: 1,
                ..Cell::default()
            },
        );
        m
    }

    fn has_subslice(hay: &[u8], needle: &[u8]) -> bool {
        hay.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn smf_header_tracks_tempo_and_markers() {
        let m = midi_module();
        let res = export_midi(&m, &MidiExportOptions::default()).unwrap();
        assert_eq!(&res.bytes[0..4], b"MThd");
        assert_eq!(&res.bytes[4..8], &6u32.to_be_bytes());
        assert_eq!(&res.bytes[8..10], &1u16.to_be_bytes()); // format 1
        assert_eq!(&res.bytes[10..12], &3u16.to_be_bytes()); // conductor + 2 ch
        assert_eq!(&res.bytes[12..14], &MIDI_PPQ.to_be_bytes());
        assert_eq!(res.notes, 4);
        assert_eq!(res.tracks.len(), 2);
        assert_eq!(res.tracks[0].tracker_ch, 0);
        assert_eq!(res.tracks[0].midi_ch, 0);
        assert_eq!(res.tracks[0].name, "Bass");
        assert_eq!(res.tracks[1].midi_ch, 1);
        // Tempo 120 BPM = 500000 us/quarter.
        assert!(has_subslice(
            &res.bytes,
            &[0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20]
        ));
        // Order marker for slot 1 (text appears in the file).
        assert!(has_subslice(&res.bytes, b"ORD 00 PAT 00 (4 rows)"));
        assert!(has_subslice(&res.bytes, b"ORD 01 PAT 01 (4 rows)"));
        // 2 orders * 4 rows * (speed 6 * 4 midi ticks) = 192 ticks.
        assert_eq!(res.duration_ticks, 192);
        // Tick timing: 120 BPM, 8 rows * 6 ticks * 2.5/120s = 1.0s.
        assert!((res.duration_s - 1.0).abs() < 1e-9);
    }

    #[test]
    fn note_events_have_midi_numbers_delays_programs_and_cc() {
        let m = midi_module();
        let res = export_midi(&m, &MidiExportOptions::default()).unwrap();
        // Track 0 (conductor) ends at 192 ticks; find each track chunk.
        let chunks: Vec<usize> = res.bytes[14..]
            .windows(4)
            .enumerate()
            .filter(|(_, w)| *w == b"MTrk")
            .map(|(i, _)| i + 14)
            .collect();
        assert_eq!(chunks.len(), 3);
        let track1 = &res.bytes[chunks[1]..chunks[2]];
        // Channel 0: program 0 (Bass -> instrument 1), CC7 127, note on C-4 (60)
        // at tick 0, note off at tick 0, delayed note on at row 1 (24) + 3*4=36.
        assert!(has_subslice(track1, &[0xC0, 0x00]));
        assert!(has_subslice(track1, &[0xB0, 0x07, 0x7F]));
        assert_eq!(
            track1.windows(3).filter(|w| *w == [0x90, 60, 100]).count(),
            2
        );
        assert!(has_subslice(track1, &[0x80, 60, 0]));
        // Row 1 starts at tick 24; ED3 delays the retrigger 3 ticks (12 MIDI
        // ticks) to tick 36: delta 0x24, note-off of the previous note first.
        assert!(has_subslice(track1, &[0x24, 0x80, 60, 0]));
        assert!(has_subslice(track1, &[0x00, 0x90, 60, 100]));
        // Channel 1: program 1 (Lead), pan CC10 = 0xFF >> 1 = 0x7F, note 72.
        let track2 = &res.bytes[chunks[2]..];
        assert!(has_subslice(track2, &[0xC1, 0x01]));
        assert!(has_subslice(track2, &[0xB1, 0x0A, 0x7F]));
        assert!(has_subslice(track2, &[0x91, 72, 100]));
        assert!(has_subslice(track2, &[0x81, 72, 0]));
    }

    #[test]
    fn pattern_and_selection_scopes_export_compacted_blocks() {
        let m = midi_module();
        let pat = export_midi(
            &m,
            &MidiExportOptions {
                scope: MidiExportScope::Pattern { pattern: 1 },
                ..MidiExportOptions::default()
            },
        )
        .unwrap();
        assert_eq!(pat.notes, 1);
        assert_eq!(pat.tracks.len(), 1);
        assert_eq!(pat.duration_ticks, 96);
        assert_eq!(pat.scope_label, "pattern 1");

        let sel = export_midi(
            &m,
            &MidiExportOptions {
                scope: MidiExportScope::Selection {
                    pattern: 0,
                    row_start: 0,
                    row_end: 2,
                    channels: vec![0],
                },
                ..MidiExportOptions::default()
            },
        )
        .unwrap();
        assert_eq!(sel.notes, 2);
        assert_eq!(sel.tracks.len(), 1);
        assert_eq!(sel.tracks[0].tracker_ch, 0);
        assert_eq!(sel.duration_ticks, 48);
        assert!(sel.scope_label.starts_with("selection pattern 0"));
        // The delayed second note is now at row 1 relative to the selection.
        assert!(has_subslice(&sel.bytes, &[0x24, 0x80, 60, 0]));

        let sel_ch1 = export_midi(
            &m,
            &MidiExportOptions {
                scope: MidiExportScope::Selection {
                    pattern: 0,
                    row_start: 2,
                    row_end: 4,
                    channels: vec![1],
                },
                ..MidiExportOptions::default()
            },
        )
        .unwrap();
        assert_eq!(sel_ch1.notes, 1);
        assert_eq!(sel_ch1.tracks.len(), 1);
        assert_eq!(sel_ch1.tracks[0].tracker_ch, 1);
        assert_eq!(sel_ch1.tracks[0].midi_ch, 0);
        assert_eq!(sel_ch1.duration_ticks, 48);

        assert!(export_midi(
            &m,
            &MidiExportOptions {
                scope: MidiExportScope::Pattern { pattern: 99 },
                ..MidiExportOptions::default()
            }
        )
        .is_err());
        assert!(export_midi(
            &m,
            &MidiExportOptions {
                scope: MidiExportScope::Selection {
                    pattern: 0,
                    row_start: 3,
                    row_end: 3,
                    channels: vec![0],
                },
                ..MidiExportOptions::default()
            }
        )
        .is_err());
    }

    #[test]
    fn channel_filter_order_overrides_arranger_and_determinism() {
        let m = midi_module();
        // Override channel 1 on order 1 to borrow pattern 0 (non-destructive).
        let mut base = midi_module();
        base.arranger = Some(crate::model::Arranger::identity(2, 2));
        base.arranger.as_mut().unwrap().slots[1][1] = crate::model::LaneRef::Pattern(0);
        let res = export_midi(&base, &MidiExportOptions::default()).unwrap();
        // Pattern 0 has 2 notes on ch0 and 1 note on ch1; order 1 adds one ch0
        // note from pattern 1 and one ch1 note borrowed from pattern 0.
        assert_eq!(res.notes, 5);
        assert_eq!(res.tracks.len(), 2);
        // Pattern 1 still exists as a flattened copy for order 1 (different ch1
        // lane), so duration is unchanged.
        assert_eq!(res.duration_ticks, 192);

        // Filter one channel.
        let only = export_midi(
            &m,
            &MidiExportOptions {
                channels: Some(vec![1]),
                bpm: None,
                ..MidiExportOptions::default()
            },
        )
        .unwrap();
        assert_eq!(only.tracks.len(), 1);
        assert_eq!(only.tracks[0].tracker_ch, 1);
        assert_eq!(only.notes, 1);
        assert!(export_midi(
            &m,
            &MidiExportOptions {
                channels: Some(vec![9]),
                bpm: None,
                ..MidiExportOptions::default()
            }
        )
        .is_err());

        // Deterministic bytes.
        let a = export_midi(&m, &MidiExportOptions::default()).unwrap();
        let b = export_midi(&m, &MidiExportOptions::default()).unwrap();
        assert_eq!(a.bytes, b.bytes);
    }
}
