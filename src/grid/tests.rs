use super::*;
use crate::demo::build_demo_song;

fn mark(note: u8, instrument: u8) -> Cell {
    Cell {
        note,
        instrument,
        ..Cell::default()
    }
}

#[test]
fn grid_from_instrument_group_maps_columns_left_to_right() {
    let mut m = build_demo_song();
    let old_channels = m.channels;
    let idx = create_from_instrument_group(&mut m, 0, None).unwrap();
    assert_eq!(idx, 0);
    assert_eq!(m.grids.len(), 1);
    let grid = m.grids[0].clone();
    assert_eq!(grid.name, "DRUMS");
    assert_eq!(grid.base_channel, old_channels);
    assert_eq!(grid.columns, vec![1, 2, 3, 4]);
    assert_eq!(m.channels, old_channels + 4);
    // A collapsible Pattern-view channel group is created for the span.
    let group = m
        .channel_groups
        .iter()
        .find(|g| g.name == "DRUMS")
        .expect("matching channel group");
    assert_eq!((group.start, group.count), (old_channels, 4));
    // Kick (instrument 1) is the leftmost column, Open Hat (4) rightmost.
    assert_eq!(grid.columns.first().copied(), Some(1));
    assert_eq!(grid.columns.last().copied(), Some(4));
}

#[test]
fn grid_kit_creates_ten_instruments_and_separate_channels() {
    let mut m = build_demo_song();
    let old_channels = m.channels;
    create_from_kit(&mut m, 0, None).unwrap();
    let grid = m.grids[0].clone();
    assert_eq!(grid.name, "BOOM");
    assert_eq!(grid.columns.len(), VOICE_COUNT);
    assert_eq!(m.channels, old_channels + VOICE_COUNT);
    let channel_group = m
        .channel_groups
        .iter()
        .find(|g| g.name == "BOOM")
        .expect("kit channel group");
    assert_eq!(
        (channel_group.start, channel_group.count),
        (old_channels, VOICE_COUNT)
    );
    let kit_group = m
        .instrument_groups
        .iter()
        .find(|g| g.name == "BOOM")
        .expect("kit instrument group");
    assert_eq!(kit_group.count, VOICE_COUNT);
    let kick_ins = grid.columns.first().copied().unwrap() as usize;
    let cymbal_ins = grid.columns.last().copied().unwrap() as usize;
    assert!(m.instruments[kick_ins - 1].name.ends_with("Kick"));
    assert!(m.instruments[cymbal_ins - 1].name.ends_with("Cymbal"));
    for voice in DrumVoice::ALL {
        let ins_num = kit_group.start + voice.index() + 1;
        assert!(grid.columns.contains(&(ins_num as u8)));
        let ins = &m.instruments[ins_num - 1];
        assert!(ins.has_samples());
    }
    // Every column maps to a distinct channel (no shared tom/hat lanes).
    let mut channels: Vec<usize> = (0..grid.columns.len())
        .map(|c| grid.channel_for_column(c))
        .collect();
    channels.sort_unstable();
    channels.dedup();
    assert_eq!(channels.len(), VOICE_COUNT);
}

#[test]
fn grid_step_read_write_and_column_instrument_change() {
    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    let grid = m.grids[0].clone();
    let col = 0;
    assert!(!read_step(&m, 0, 0, col, 0, 0));
    assert!(write_step(&mut m, 0, 0, col, 0, 0, true));
    assert!(read_step(&m, 0, 0, col, 0, 0));
    let ch = grid.channel_for_column(col);
    let cell = m.patterns[0].get(0, ch, m.channels);
    assert_eq!(cell.note, GRID_NOTE);
    assert_eq!(cell.instrument, grid.columns[col]);
    assert!(write_step(&mut m, 0, 0, col, 1, 3, true));
    assert!(read_step(&m, 0, 0, col, 1, 3));
    // Change the column instrument: existing hits from the old default are
    // remapped; other notes stay untouched.
    set_column_instrument(&mut m, 0, col, 9).unwrap();
    assert!(read_step(&m, 0, 0, col, 0, 0));
    assert_eq!(m.patterns[0].get(0, ch, m.channels).instrument, 9);
    assert_eq!(m.grids[0].columns[col], 9);
    // Turning the step off clears that channel cell.
    assert!(write_step(&mut m, 0, 0, col, 0, 0, false));
    assert!(!read_step(&m, 0, 0, col, 0, 0));
    assert!(read_step(&m, 0, 0, col, 1, 3));
}

#[test]
fn grid_append_attaches_channels_and_remove_detaches_without_deleting_data() {
    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    let base = m.channels;
    // Append past the module tail grows the channel list by one.
    let appended = append_column(&mut m, 0, 2).unwrap();
    assert_eq!(appended, 4);
    assert_eq!(m.channels, base + 1);
    assert_eq!(m.grids[0].columns.last().copied(), Some(2));
    // Extending onto an already-existing channel attaches it without
    // growing channels or clearing its notes.
    {
        let old = m.channels;
        let new_ch = old + 2;
        for pat in &mut m.patterns {
            pat.resize_channels(new_ch, old);
        }
        m.channels = new_ch;
        m.patterns[0].set(0, old, m.channels, mark(49, 9));
        m.patterns[0].set(0, old + 1, m.channels, mark(50, 9));
    }
    let existing_channel = m.channels - 2;
    append_column(&mut m, 0, 3).unwrap();
    append_column(&mut m, 0, 3).unwrap();
    assert_eq!(m.channels, base + 3);
    assert_eq!(m.grids[0].columns.len(), 7);
    assert_eq!(m.grids[0].columns[5], 3);
    assert_eq!(m.grids[0].columns[6], 3);
    assert_eq!(m.patterns[0].get(0, existing_channel, m.channels).note, 49);
    // Detach the last column: the channel and its data stay.
    let before_channels = m.channels;
    let detach_ch = m.grids[0].end_channel() - 1;
    m.patterns[0].set(0, detach_ch, m.channels, mark(60, 3));
    let (removed_col, ins) = remove_last_column(&mut m, 0).unwrap();
    assert_eq!(removed_col, 6);
    assert_eq!(ins, 3);
    assert_eq!(m.channels, before_channels);
    assert_eq!(m.grids[0].columns.len(), 6);
    assert_eq!(m.patterns[0].get(0, detach_ch, m.channels).note, 60);
    // Removing the final column removes the GRID instrument, not channels.
    while !m.grids.is_empty() {
        remove_last_column(&mut m, 0).unwrap();
    }
    assert!(m.grids.is_empty());
    assert_eq!(m.channels, before_channels);
    assert_eq!(m.patterns[0].get(0, existing_channel, m.channels).note, 49);
    assert!(remove_last_column(&mut m, 0).is_err());
    assert!(append_column(&mut m, 0, 1).is_err());
}

#[test]
fn grid_attach_is_non_destructive_and_rejects_overlaps() {
    let mut m = build_demo_song();
    let old_channels = m.channels;
    let old_ins = m.instruments.len();
    m.channel_groups = vec![ChannelGroup {
        name: "OLD".into(),
        start: 0,
        count: 8,
        collapsed: false,
    }];
    let mut arr = Arranger::identity(m.orders.len(), m.channels);
    arr.slots[0][2] = LaneRef::Off;
    m.arranger = Some(arr);
    m.patterns[0].set(0, 2, m.channels, mark(50, 2));
    m.patterns[0].set(4, 5, m.channels, mark(52, 4));
    // Attach the 10-column kit over channels 2..=11 (0-based 2..=11).
    create_from_kit(&mut m, 0, Some(2)).unwrap();
    let grid = m.grids[0].clone();
    assert_eq!(grid.base_channel, 2);
    assert_eq!(grid.columns.len(), VOICE_COUNT);
    assert_eq!(m.channels, old_channels.max(2 + VOICE_COUNT));
    assert_eq!(m.instruments.len(), old_ins);
    // Existing pattern data is preserved, even inside the attached span.
    assert_eq!(m.patterns[0].get(0, 2, m.channels).note, 50);
    assert_eq!(m.patterns[0].get(4, 5, m.channels).note, 52);
    // Existing notes show up as GRID steps regardless of instrument.
    let col = 0; // channel 2
    assert!(read_step(&m, 0, 0, col, 0, 0));
    assert_eq!(read_step_data(&m, 0, 0, col, 0, 0).note, 50);
    // Channel groups and arranger lanes are untouched.
    assert_eq!(m.channel_groups.len(), 1);
    assert_eq!(m.channel_groups[0].name, "OLD");
    assert_eq!(
        (m.channel_groups[0].start, m.channel_groups[0].count),
        (0, 8)
    );
    assert_eq!(m.arranger.as_ref().unwrap().slots[0][2], LaneRef::Off);
    // Overlapping another GRID is rejected without modifying MODULE data.
    let before_grids = m.grids.clone();
    let before_notes = m.patterns[0].cells.clone();
    let err = create_from_instrument_group(&mut m, 0, Some(0)).unwrap_err();
    assert!(err.contains("overlaps"), "{err}");
    assert_eq!(m.grids, before_grids);
    assert_eq!(m.patterns[0].cells, before_notes);
    // Multiple non-overlapping GRID instruments are allowed.
    let idx = create_from_instrument_group(&mut m, 0, None).unwrap();
    assert_eq!(idx, 1);
    assert_eq!(m.grids.len(), 2);
    assert_eq!(m.grids[1].base_channel, m.channels - 4);
    // Requesting a range past CH32 is rejected before creating a device.
    let mut m2 = build_demo_song();
    let err = create_from_kit(&mut m2, 0, Some(MAX_CHANNELS - 4)).unwrap_err();
    assert!(err.contains("module limit"));
    assert!(m2.grids.is_empty());
}

#[test]
fn grid_kit_skips_configured_slots_and_names_duplicate_kits() {
    let mut m = Module::new(4);
    m.instruments[0].vol_env.points = vec![(0, 64), (10, 0)];
    let (first_group, first_start, count) = create_instruments_from_kit(&mut m, 0).unwrap();
    assert_eq!(first_group, "BOOM");
    assert_eq!((first_start, count), (1, VOICE_COUNT));
    assert!(m.instruments[0].samples.is_empty());
    assert_eq!(m.instruments[0].vol_env.points.len(), 2);
    create_from_kit(&mut m, 0, None).unwrap();
    let grid = m.grids[0].clone();
    assert_eq!(grid.name, "BOOM 2");
    assert_eq!(grid.base_channel, 4);
    assert_eq!(grid.columns.len(), VOICE_COUNT);
    assert_eq!(grid.columns[0] as usize, first_start + VOICE_COUNT + 1);
    assert!(m
        .instrument_groups
        .iter()
        .any(|g| g.name == "BOOM 2" && g.start == first_start + VOICE_COUNT));
    assert!(m
        .channel_groups
        .iter()
        .any(|g| g.name == "BOOM 2" && g.start == 4 && g.count == VOICE_COUNT));
}

#[test]
fn grid_existing_pattern_notes_are_visible_and_edits_preserve_them() {
    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    let ch = m.grids[0].channel_for_column(0);
    let default_ins = m.grids[0].columns[0];
    // A note written in the Pattern editor with another instrument shows
    // up as a lit step.
    let foreign = mark(64, 9);
    m.patterns[0].set(0, ch, m.channels, foreign);
    assert!(read_step(&m, 0, 0, 0, 0, 0));
    let data = read_step_data(&m, 0, 0, 0, 0, 0);
    assert!(data.on);
    assert_eq!(data.note, 64);
    // Velocity changes preserve the existing instrument and note.
    assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 0, 4));
    let cell = m.patterns[0].get(0, ch, m.channels);
    assert_eq!(cell.instrument, 9);
    assert_eq!(cell.volume, velocity_byte(4));
    // Note entry keeps the existing instrument and velocity.
    assert!(set_step_note(&mut m, 0, 0, 0, 0, 0, 55));
    let cell = m.patterns[0].get(0, ch, m.channels);
    assert_eq!(cell.note, 55);
    assert_eq!(cell.instrument, 9);
    assert_eq!(cell.volume, velocity_byte(4));
    // Toggling off clears the note in that channel cell.
    assert!(write_step(&mut m, 0, 0, 0, 0, 0, false));
    assert_eq!(m.patterns[0].get(0, ch, m.channels), Cell::default());
    // A new step uses the column default instrument and root note.
    assert!(write_step(&mut m, 0, 0, 0, 0, 1, true));
    let cell = m.patterns[0].get(1, ch, m.channels);
    assert_eq!(cell.note, GRID_NOTE);
    assert_eq!(cell.instrument, default_ins);
}

#[test]
fn grid_velocity_levels_use_volume_column_and_adjust() {
    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    let grid = m.grids[0].clone();
    let ch = grid.channel_for_column(0);
    assert!(write_step(&mut m, 0, 0, 0, 0, 0, true));
    assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 0), Some(8));
    assert_eq!(m.patterns[0].get(0, ch, m.channels).volume, 0);
    assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 0, 4));
    assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 0), Some(4));
    assert_eq!(
        m.patterns[0].get(0, ch, m.channels).volume,
        velocity_byte(4)
    );
    assert_eq!(velocity_byte(4), 0x30);
    assert_eq!(
        cell_velocity_level(&m.patterns[0].get(0, ch, m.channels)),
        4
    );
    assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 0, 8));
    assert_eq!(m.patterns[0].get(0, ch, m.channels).volume, 0);
    assert!(!set_step_velocity(&mut m, 0, 0, 0, 0, 1, 3));
    assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 1), None);

    assert!(write_step(&mut m, 0, 0, 0, 0, 1, true));
    assert!(write_step(&mut m, 0, 0, 0, 0, 2, true));
    assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 0, 1, 2, -2), 2);
    assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 1), Some(6));
    assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 2), Some(6));
    assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 0, 1, 1, -20), 1);
    assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 1), Some(1));
    assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 0, 1, 1, -1), 0);
    assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 0, 1, 1, 20), 1);
    assert_eq!(read_step_velocity(&m, 0, 0, 0, 0, 1), Some(8));
    assert_eq!(adjust_velocity_area(&mut m, 0, 0, 0, 0, 0, 1, 1, 1), 0);
}

#[test]
fn grid_note_entry_and_column_root_notes_persist() {
    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    let ch = m.grids[0].channel_for_column(0);
    let ins = m.grids[0].columns[0];
    assert!(write_step(&mut m, 0, 0, 0, 0, 0, true));
    assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 0, 5));
    assert!(set_step_note(&mut m, 0, 0, 0, 0, 0, 60));
    let cell = m.patterns[0].get(0, ch, m.channels);
    assert_eq!(cell.note, 60);
    assert_eq!(cell.instrument, ins);
    assert_eq!(cell.volume, velocity_byte(5));
    assert!(!set_step_note(&mut m, 0, 0, 0, 0, 0, 0));
    assert!(set_column_root_note(&mut m, 0, 0, 37).is_ok());
    assert_eq!(m.grids[0].root_note(0), 37);
    assert_eq!(m.patterns[0].get(0, ch, m.channels).note, 60);
    assert!(write_step(&mut m, 0, 0, 0, 0, 1, true));
    assert_eq!(m.patterns[0].get(1, ch, m.channels).note, 37);
    assert!(set_column_root_note(&mut m, 0, 0, 0).is_err());
    assert!(set_column_root_note(&mut m, 0, 99, 49).is_err());
    append_column(&mut m, 0, 2).unwrap();
    assert_eq!(m.grids[0].notes.len(), 5);
    assert_eq!(m.grids[0].root_note(4), DEFAULT_GRID_NOTE);
    remove_last_column(&mut m, 0).unwrap();
    assert_eq!(m.grids[0].notes.len(), 4);
    assert_eq!(m.grids[0].root_note(0), 37);
}

#[test]
fn grid_step_data_roundtrips_and_transforms_cover_existing_notes() {
    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    let ch = m.grids[0].channel_for_column(0);
    let ins = m.grids[0].columns[0];
    let data = GridStepData {
        on: true,
        note: 55,
        level: 3,
        instrument: ins,
        effect: 0,
        param: 0,
    };
    assert!(write_step_data(&mut m, 0, 0, 0, 0, 0, data));
    assert_eq!(read_step_data(&m, 0, 0, 0, 0, 0), data);
    let cell = m.patterns[0].get(0, ch, m.channels);
    assert_eq!(cell.note, 55);
    assert_eq!(cell.instrument, ins);
    assert_eq!(cell.volume, velocity_byte(3));
    assert!(write_step_data(
        &mut m,
        0,
        0,
        0,
        0,
        0,
        GridStepData {
            on: false,
            note: 0,
            level: 8,
            instrument: 0,
            effect: 0,
            param: 0,
        }
    ));
    assert!(!read_step_data(&m, 0, 0, 0, 0, 0).on);
    assert_eq!(m.patterns[0].get(0, ch, m.channels), Cell::default());

    // Notes written outside GRID are part of the view and transforms act
    // on them (unlike the old device-owned filtering).
    m.patterns[0].set(5, ch, m.channels, mark(64, 9));
    assert!(read_step_data(&m, 0, 0, 0, 0, 5).on);
    assert_eq!(invert_area(&mut m, 0, 0, 0, 0, 0, 0, 5), 6);
    assert!(!read_step_data(&m, 0, 0, 0, 0, 5).on);
    assert!(read_step_data(&m, 0, 0, 0, 0, 0).on);
    assert_eq!(m.patterns[0].get(0, ch, m.channels).note, GRID_NOTE);
}

#[test]
fn grid_area_transforms_rotate_flip_mirror_invert_copy() {
    let mut m = build_demo_song();
    assert!(m.patterns[0].rows >= 32);
    create_from_instrument_group(&mut m, 0, None).unwrap();
    let ins0 = m.grids[0].columns[0];
    let ins1 = m.grids[0].columns[1];
    let ch0 = m.grids[0].channel_for_column(0);
    let ch1 = m.grids[0].channel_for_column(1);

    write_step_data(
        &mut m,
        0,
        0,
        0,
        0,
        0,
        GridStepData {
            on: true,
            note: 52,
            level: 4,
            instrument: ins0,
            effect: 0,
            param: 0,
        },
    );
    write_step_data(
        &mut m,
        0,
        0,
        1,
        0,
        2,
        GridStepData {
            on: true,
            note: GRID_NOTE,
            level: 7,
            instrument: ins1,
            effect: 0,
            param: 0,
        },
    );
    assert_eq!(rotate_area(&mut m, 0, 0, 0, 0, 1, 0, 3, 1), 4);
    let moved = read_step_data(&m, 0, 0, 0, 0, 1);
    assert_eq!(
        moved,
        GridStepData {
            on: true,
            note: 52,
            level: 4,
            instrument: ins0,
            effect: 0,
            param: 0,
        }
    );
    assert!(read_step_data(&m, 0, 0, 1, 0, 3).on);
    assert!(!read_step_data(&m, 0, 0, 0, 0, 0).on);
    assert_eq!(rotate_area(&mut m, 0, 0, 0, 0, 1, 0, 3, -1), 4);
    assert!(read_step_data(&m, 0, 0, 0, 0, 0).on);
    assert!(read_step_data(&m, 0, 0, 1, 0, 2).on);

    assert_eq!(flip_area(&mut m, 0, 0, 0, 0, 0, 0, 3), 2);
    assert!(!read_step_data(&m, 0, 0, 0, 0, 0).on);
    assert!(read_step_data(&m, 0, 0, 0, 0, 3).on);
    assert_eq!(flip_area(&mut m, 0, 0, 0, 0, 0, 0, 3), 2);
    assert!(read_step_data(&m, 0, 0, 0, 0, 0).on);

    assert_eq!(mirror_columns_area(&mut m, 0, 0, 0, 0, 1, 0, 3), 4);
    // Hits keep their original instrument/sound when mirrored across columns.
    let c0r2 = m.patterns[0].get(2, ch0, m.channels);
    assert_eq!(c0r2.note, GRID_NOTE);
    assert_eq!(c0r2.instrument, ins1);
    assert_eq!(c0r2.volume, velocity_byte(7));
    let c1r0 = m.patterns[0].get(0, ch1, m.channels);
    assert_eq!(c1r0.note, 52);
    assert_eq!(c1r0.instrument, ins0);
    assert_eq!(c1r0.volume, velocity_byte(4));
    assert_eq!(m.patterns[0].get(0, ch0, m.channels), Cell::default());
    assert_eq!(mirror_columns_area(&mut m, 0, 0, 0, 0, 1, 0, 3), 4);
    assert_eq!(m.patterns[0].get(0, ch0, m.channels).note, 52);

    assert_eq!(invert_area(&mut m, 0, 0, 0, 0, 0, 0, 3), 4);
    assert!(!read_step_data(&m, 0, 0, 0, 0, 0).on);
    assert!(read_step_data(&m, 0, 0, 0, 0, 1).on);
    assert_eq!(read_step_data(&m, 0, 0, 0, 0, 1).note, GRID_NOTE);

    let changed = copy_area_to_page(&mut m, 0, 0, 0, 1, 0, 1, 0, 3);
    assert!(changed > 0);
    assert_eq!(
        read_step_data(&m, 0, 0, 0, 1, 1).on,
        read_step_data(&m, 0, 0, 0, 0, 1).on
    );
    assert_eq!(
        read_step_data(&m, 0, 0, 0, 1, 1).note,
        read_step_data(&m, 0, 0, 0, 0, 1).note
    );
}

#[test]
fn grid_euclid_random_and_neighbor_helpers_are_deterministic() {
    assert_eq!(
        euclid_pattern(4, 16, 0),
        vec![
            true, false, false, false, true, false, false, false, true, false, false, false, true,
            false, false, false
        ]
    );
    assert_eq!(
        euclid_pattern(3, 8, 0),
        vec![true, false, false, true, false, false, true, false]
    );
    assert_eq!(
        euclid_pattern(4, 16, 2),
        vec![
            false, false, true, false, false, false, true, false, false, false, true, false, false,
            false, true, false
        ]
    );

    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    assert_eq!(euclid_area(&mut m, 0, 0, 0, 0, 0, 0, 15, 4, 16, 0), 4);
    for step in [0usize, 4, 8, 12] {
        let d = read_step_data(&m, 0, 0, 0, 0, step);
        assert!(d.on);
        assert_eq!(d.note, GRID_NOTE);
        assert_eq!(d.level, 8);
    }
    assert!(!read_step_data(&m, 0, 0, 0, 0, 1).on);

    let mut m2 = build_demo_song();
    create_from_instrument_group(&mut m2, 0, None).unwrap();
    assert_eq!(random_area(&mut m2, 0, 0, 0, 0, 1, 0, 15, 8, 42), 32);
    for col in 0..2 {
        for step in 0..16 {
            assert!(read_step_data(&m2, 0, 0, col, 0, step).on);
        }
    }

    // Multiple GRID instruments navigate in channel order.
    let second = create_from_instrument_group(&mut m2, 1, None).unwrap();
    assert_eq!(m2.grids.len(), 2);
    assert_eq!(neighbor_grid(&m2, 0, 1), Some(second));
    assert_eq!(neighbor_grid(&m2, second, -1), Some(0));
    assert_eq!(neighbor_grid(&m2, second, 1), None);
    assert_eq!(
        overlapping_grid(&m2, m2.grids[0].base_channel, 1, None),
        Some(0)
    );
    // Sanitize drops overlapping devices and keeps sorted non-overlap.
    m2.grids[1].base_channel = m2.grids[0].base_channel;
    m2.sanitize_grids();
    assert_eq!(m2.grids.len(), 1);
}

#[test]
fn grid_palette_and_paint_step_keep_per_cell_instruments() {
    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    let grid = m.grids[0].clone();
    let ch0 = grid.channel_for_column(0);
    let ch1 = grid.channel_for_column(1);
    assert_eq!(palette_instruments(&grid), vec![1, 2, 3, 4]);

    // Painting column 0 with instrument 2 (the SNARE sound) writes a
    // plain pattern cell carrying that instrument, not the column default.
    assert!(paint_step(&mut m, 0, 0, 0, 0, 0, 2));
    let cell = m.patterns[0].get(0, ch0, m.channels);
    assert_eq!(cell.note, GRID_NOTE);
    assert_eq!(cell.instrument, 2);
    let data = read_step_data(&m, 0, 0, 0, 0, 0);
    assert_eq!(data.instrument, 2);
    // Painting the same color again is a no-op for the drag path.
    assert!(!paint_step(&mut m, 0, 0, 0, 0, 0, 2));

    // Adding a second color to the same channel works; toggling with the
    // same color clears it, while toggling with another color repaints and
    // keeps the note and velocity.
    assert!(paint_step(&mut m, 0, 0, 0, 0, 1, 3));
    assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 1, 5));
    assert!(click_paint_step(&mut m, 0, 0, 0, 0, 0, 2));
    assert!(!read_step(&m, 0, 0, 0, 0, 0));
    assert!(click_paint_step(&mut m, 0, 0, 0, 0, 1, 4));
    let cell = m.patterns[0].get(1, ch0, m.channels);
    assert_eq!(cell.instrument, 4);
    assert_eq!(cell.note, GRID_NOTE);
    assert_eq!(cell.volume, velocity_byte(5));
    assert!(read_step(&m, 0, 0, 0, 0, 1));

    // Note entry pitches a step without changing its painted color; a new
    // cell uses the selected paint instrument when supplied.
    assert!(set_step_note_with_instrument(&mut m, 0, 0, 0, 0, 1, 60, 2));
    let cell = m.patterns[0].get(1, ch0, m.channels);
    assert_eq!(cell.note, 60);
    assert_eq!(cell.instrument, 4);
    assert!(set_step_note_with_instrument(&mut m, 0, 0, 0, 0, 2, 55, 2));
    assert_eq!(m.patterns[0].get(2, ch0, m.channels).instrument, 2);

    // Rotating/mirroring/copying a painted block carries the instruments.
    assert!(paint_step(&mut m, 0, 0, 1, 0, 0, 2));
    assert_eq!(rotate_area(&mut m, 0, 0, 0, 0, 1, 0, 3, 1), 5);
    assert_eq!(m.patterns[0].get(1, ch1, m.channels).instrument, 2);
}

#[test]
fn grid_palette_instruments_dedupe_in_column_order() {
    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    append_column(&mut m, 0, 2).unwrap();
    append_column(&mut m, 0, 9).unwrap();
    let palette = palette_instruments(&m.grids[0]);
    assert_eq!(palette, vec![1, 2, 3, 4, 9]);
}

#[test]
fn grid_palette_tracks_source_instrument_group_members() {
    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    create_from_instrument_group(&mut m, 2, None).unwrap(); // ACCENTS: I08-I09
    let accents = m.grids[1].clone();
    assert_eq!(grid_palette_instruments(&m, &accents), vec![8, 9]);
    assert_eq!(grid_palette_instruments(&m, &m.grids[0]), vec![1, 2, 3, 4]);

    // Adding a new instrument to the source group extends the palette
    // without touching existing GRID columns.
    m.instruments[9].name = "New Voice".into();
    m.instrument_groups[2].count = 3;
    assert_eq!(grid_palette_instruments(&m, &accents), vec![8, 9, 10]);
    assert_eq!(
        resolve_paint_instrument(&m, &accents, Some(10), 0),
        Some(10)
    );
    assert_eq!(grid_palette_instruments(&m, &m.grids[0]), vec![1, 2, 3, 4]);

    // Regrouping with a different name still links via overlapping slots.
    m.instrument_groups[2].name = "NEW GROUP".into();
    assert_eq!(grid_palette_instruments(&m, &accents), vec![8, 9, 10]);
    // Removing the group falls back to the GRID columns only.
    m.instrument_groups.remove(2);
    assert_eq!(grid_palette_instruments(&m, &accents), vec![8, 9]);
}

#[test]
fn grid_paint_note_semantics_and_scale_helpers() {
    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    let ch0 = m.grids[0].channel_for_column(0);
    let ins = m.grids[0].columns[0];

    // Explicit pitch paints on an empty cell.
    assert!(paint_step_with_note(&mut m, 0, 0, 0, 0, 0, ins, Some(53)));
    let cell = m.patterns[0].get(0, ch0, m.channels);
    assert_eq!(cell.note, 53);
    assert_eq!(cell.instrument, ins);
    assert!(set_step_velocity(&mut m, 0, 0, 0, 0, 0, 4));

    // Same instrument, different explicit note: repaint the pitch and keep
    // velocity/effect; clicking the exact same instrument+pitch clears.
    assert!(paint_step_with_note(&mut m, 0, 0, 0, 0, 0, ins, Some(56)));
    let cell = m.patterns[0].get(0, ch0, m.channels);
    assert_eq!(cell.note, 56);
    assert_eq!(cell.volume, velocity_byte(4));
    assert!(click_paint_step_with_note(
        &mut m,
        0,
        0,
        0,
        0,
        0,
        ins,
        Some(56)
    ));
    assert!(!read_step(&m, 0, 0, 0, 0, 0));

    // Clicking with a different explicit note rewrites the pitch instead of
    // clearing, while the legacy no-note click still clears by instrument.
    assert!(paint_step_with_note(&mut m, 0, 0, 0, 0, 0, ins, Some(56)));
    assert!(click_paint_step_with_note(
        &mut m,
        0,
        0,
        0,
        0,
        0,
        ins,
        Some(58)
    ));
    assert_eq!(m.patterns[0].get(0, ch0, m.channels).note, 58);
    assert!(click_paint_step(&mut m, 0, 0, 0, 0, 0, ins));
    assert!(!read_step(&m, 0, 0, 0, 0, 0));

    // Scale helpers: C minor of the two octaves from C-4.
    m.grids[0].scale_root = 0;
    m.grids[0].scale = 1;
    assert!(m.grids[0].scale_snaps());
    assert_eq!(m.grids[0].scale_short(), "MIN");
    assert_eq!(m.grids[0].snap_note(50), 49);
    assert_eq!(
        scale_notes_in_two_octaves(0, 1, 4),
        vec![49, 51, 52, 54, 56, 57, 59, 61, 63, 64, 66, 68, 69, 71]
    );
    // Chromatic never snaps.
    m.grids[0].scale = 0;
    assert!(!m.grids[0].scale_snaps());
    assert_eq!(m.grids[0].snap_note(50), 50);
}

#[test]
fn grid_off_note_paints_renders_and_converts_back() {
    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    let ch0 = m.grids[0].channel_for_column(0);
    let ins = m.grids[0].columns[0];

    // OFF painted on an empty cell writes a key-off cell with no instrument
    // or volume, and counts as a GRID cell/step.
    assert!(paint_step_with_note(
        &mut m,
        0,
        0,
        0,
        0,
        0,
        ins,
        Some(NOTE_OFF)
    ));
    let cell = m.patterns[0].get(0, ch0, m.channels);
    assert_eq!(cell.note, NOTE_OFF);
    assert_eq!(cell.instrument, 0);
    assert_eq!(cell.volume, 0);
    assert!(read_step(&m, 0, 0, 0, 0, 0));
    let data = read_step_data(&m, 0, 0, 0, 0, 0);
    assert!(data.on);
    assert_eq!(data.note, NOTE_OFF);
    assert_eq!(data.instrument, 0);

    // Clicking OFF with OFF selected clears it.
    assert!(click_paint_step_with_note(
        &mut m,
        0,
        0,
        0,
        0,
        0,
        ins,
        Some(NOTE_OFF)
    ));
    assert!(!read_step(&m, 0, 0, 0, 0, 0));

    // OFF with an effect preserves the effect; painting a sound over OFF
    // replaces it with a real note and instrument.
    assert!(paint_step_with_note(
        &mut m,
        0,
        0,
        0,
        0,
        0,
        ins,
        Some(NOTE_OFF)
    ));
    {
        let cell = m.patterns[0].get_mut(0, ch0, m.channels).unwrap();
        cell.effect = 0x0C;
        cell.param = 0x20;
    }
    assert!(paint_step_with_note(&mut m, 0, 0, 0, 0, 0, ins, Some(53)));
    let cell = m.patterns[0].get(0, ch0, m.channels);
    assert_eq!(cell.note, 53);
    assert_eq!(cell.instrument, ins);
    assert_eq!((cell.effect, cell.param), (0x0C, 0x20));
    // Turning it back into OFF clears instrument/volume but keeps FX.
    assert!(paint_step_with_note(
        &mut m,
        0,
        0,
        0,
        0,
        0,
        ins,
        Some(NOTE_OFF)
    ));
    let cell = m.patterns[0].get(0, ch0, m.channels);
    assert_eq!(cell.note, NOTE_OFF);
    assert_eq!(cell.instrument, 0);
    assert_eq!((cell.effect, cell.param), (0x0C, 0x20));

    // Transform round-trip carries OFF cells and their FX.
    assert!(rotate_area(&mut m, 0, 0, 0, 0, 0, 0, 3, 1) > 0);
    let moved = read_step_data(&m, 0, 0, 0, 0, 1);
    assert!(moved.on);
    assert_eq!(moved.note, NOTE_OFF);
    assert_eq!((moved.effect, moved.param), (0x0C, 0x20));

    // clear_step removes the whole cell (including FX).
    assert!(clear_step(&mut m, 0, 0, 0, 0, 1));
    assert_eq!(m.patterns[0].get(1, ch0, m.channels), Cell::default());
}

#[test]
fn grid_step_data_carries_fx_through_edits_and_transforms() {
    let mut m = build_demo_song();
    create_from_instrument_group(&mut m, 0, None).unwrap();
    let ch0 = m.grids[0].channel_for_column(0);

    // On-hit with an effect (arpeggio has effect 0 + non-zero param).
    let data = GridStepData {
        on: true,
        note: 49,
        level: 8,
        instrument: 1,
        effect: 0,
        param: 0x37,
    };
    assert!(write_step_data(&mut m, 0, 0, 0, 0, 0, data));
    let cell = m.patterns[0].get(0, ch0, m.channels);
    assert_eq!(cell.effect, 0);
    assert_eq!(cell.param, 0x37);
    assert_eq!(read_step_data(&m, 0, 0, 0, 0, 0), data);

    // Effect-only off step.
    let fx_only = GridStepData {
        on: false,
        effect: 0x0C,
        param: 0x40,
        ..GridStepData::default()
    };
    assert!(write_step_data(&mut m, 0, 0, 0, 0, 2, fx_only));
    let cell = m.patterns[0].get(2, ch0, m.channels);
    assert_eq!(cell.note, 0);
    assert_eq!(cell.effect, 0x0C);
    assert_eq!(cell.param, 0x40);
    let read = read_step_data(&m, 0, 0, 0, 0, 2);
    assert!(!read.on);
    assert_eq!(read.effect, 0x0C);
    assert_eq!(read.param, 0x40);

    // Rotating carries both FX commands to the new positions and clears
    // the old cells completely.
    assert!(rotate_area(&mut m, 0, 0, 0, 0, 0, 0, 3, 1) > 0);
    assert_eq!(read_step_data(&m, 0, 0, 0, 0, 1).param, 0x37);
    assert_eq!(read_step_data(&m, 0, 0, 0, 0, 3).effect, 0x0C);
    assert_eq!(m.patterns[0].get(0, ch0, m.channels), Cell::default());
    assert_eq!(m.patterns[0].get(2, ch0, m.channels), Cell::default());

    // Copying the block to another page carries FX too.
    assert!(copy_area_to_page(&mut m, 0, 0, 0, 1, 0, 0, 0, 3) > 0);
    assert_eq!(read_step_data(&m, 0, 0, 0, 1, 1).param, 0x37);
    assert_eq!(read_step_data(&m, 0, 0, 0, 1, 3).effect, 0x0C);
}

#[test]
fn acid_cell_codec_round_trips_all_states_and_preserves_locks() {
    // Normal hit uses unaccented 0x40 (< 0x48) and preserves Zxx lock.
    let normal = AcidStep {
        gate: AcidGate::Hit,
        note: 37,
        accent: false,
        slide: false,
        lock_cutoff: Some(42),
        lock_res: None,
    };
    let cell = encode_acid_cell(normal, 3);
    assert_eq!(cell.volume, ACID_VOL_NORMAL);
    assert_eq!(cell.effect, FX_SID_CUTOFF);
    assert_eq!(cell.param, 42);
    assert_eq!(decode_acid_cell(&cell, 37), normal);
    assert_eq!(cell_acid_flags(&cell), (false, false));

    // Accent only keeps FX free for Yxx lock.
    let acc = AcidStep {
        gate: AcidGate::Hit,
        note: 49,
        accent: true,
        slide: false,
        lock_cutoff: None,
        lock_res: Some(80),
    };
    let cell = encode_acid_cell(acc, 3);
    assert_eq!(cell.volume, ACID_VOL_ACCENT);
    assert_eq!(cell.effect, FX_SID_PW);
    assert_eq!(cell.param, 80);
    assert_eq!(decode_acid_cell(&cell, 37), acc);
    assert_eq!(cell_acid_flags(&cell), (true, false));

    // Slide only uses volume 0xF1 so Zxx remains free.
    let sld = AcidStep {
        gate: AcidGate::Hit,
        note: 44,
        accent: false,
        slide: true,
        lock_cutoff: Some(15),
        lock_res: None,
    };
    let cell = encode_acid_cell(sld, 3);
    assert_eq!(cell.volume, ACID_VOL_SLIDE);
    assert_eq!(cell.effect, FX_SID_CUTOFF);
    assert_eq!(cell.param, 15);
    assert_eq!(decode_acid_cell(&cell, 37), sld);
    assert_eq!(cell_acid_flags(&cell), (false, true));

    // Accent + slide occupies both volume (0x50) and effect (300).
    let both = AcidStep {
        gate: AcidGate::Hit,
        note: 52,
        accent: true,
        slide: true,
        lock_cutoff: Some(90),
        lock_res: None,
    };
    let cell = encode_acid_cell(both, 3);
    assert_eq!(cell.volume, ACID_VOL_ACCENT);
    assert_eq!(cell.effect, FX_TONE_PORTA);
    assert_eq!(cell.param, 0);
    let decoded = decode_acid_cell(&cell, 37);
    assert!(decoded.accent && decoded.slide);
    assert_eq!(decoded.lock_cutoff, None);

    // Tie keeps lock; Off clears to NOTE_OFF.
    let tie = AcidStep {
        gate: AcidGate::Tie,
        note: 37,
        lock_cutoff: Some(33),
        ..AcidStep::default()
    };
    let tie_cell = encode_acid_cell(tie, 3);
    assert_eq!(tie_cell.note, 0);
    assert_eq!(tie_cell.effect, FX_SID_CUTOFF);
    assert_eq!(decode_acid_cell(&tie_cell, 37).gate, AcidGate::Tie);
    assert_eq!(decode_acid_cell(&tie_cell, 37).lock_cutoff, Some(33));

    let off_cell = encode_acid_cell(
        AcidStep {
            gate: AcidGate::Off,
            ..AcidStep::default()
        },
        3,
    );
    assert_eq!(off_cell.note, NOTE_OFF);
    assert_eq!(decode_acid_cell(&off_cell, 37).gate, AcidGate::Off);
}

#[test]
fn create_loom3_acid_from_preset_names_and_matches_the_patch() {
    let mut m = Module::new(4);
    let acid_entries = loom3_preset_indices();
    assert_eq!(acid_entries.len(), LOOM3_PRESET_CARDS.len());
    // Card names stay aligned with the Sound Lab LOOM3 preset bank.
    for (&idx, &(short, _)) in acid_entries.iter().zip(LOOM3_PRESET_CARDS.iter()) {
        let info = crate::synth::preset_info(idx);
        assert_eq!(info.model, crate::synth::SoundModel::Acid);
        assert!(
            info.name.ends_with(short),
            "preset {} does not match card {short}",
            info.name
        );
    }
    let scream_idx = acid_entries
        .iter()
        .copied()
        .find(|&i| crate::synth::preset_info(i).name == "Loom3 Scream")
        .unwrap();
    let scream_params = crate::synth::preset_params(scream_idx);
    let before_ch = m.channels;
    let gi = create_loom3_acid_from_preset(&mut m, None, "Loom3 Scream", &scream_params).unwrap();
    assert_eq!(m.channels, before_ch + 1);
    assert_eq!(m.grids[gi].name, "LOOM3 SCREAM");
    assert!(grid_is_acid(&m, &m.grids[gi]));
    assert_eq!(m.grids[gi].root_note(0), ACID_DEFAULT_NOTE);
    let ins_num = m.grids[gi].columns[0];
    let (_, patch) = acid_instrument_patch(&m, ins_num).unwrap();
    assert_eq!(patch, scream_params.acid);
    assert_eq!(
        m.instrument(ins_num).unwrap().samples[0].name,
        "Loom3 Scream"
    );

    // A second GRID from the same preset gets a unique display name; custom
    // names keep their words and a non-LOOM3 preset is rejected.
    let gi2 = create_loom3_acid_from_preset(&mut m, None, "Loom3 Scream", &scream_params).unwrap();
    assert_eq!(m.grids[gi2].name, "LOOM3 SCREAM 2");
    let custom = crate::synth::SoundParams::defaults(crate::synth::SoundModel::Acid);
    let gi3 = create_loom3_acid_from_preset(&mut m, None, "My Acid", &custom).unwrap();
    assert_eq!(m.grids[gi3].name, "LOOM3 MY ACID");
    let synth = crate::synth::SoundParams::defaults(crate::synth::SoundModel::Synth);
    let err = create_loom3_acid_from_preset(&mut m, None, "Lead", &synth).unwrap_err();
    assert!(err.contains("not a LOOM3 preset"), "{err}");
}

#[test]
fn create_loom3_acid_and_generators_work_non_destructively() {
    let mut m = Module::new(4);
    let before_ch = m.channels;
    let gi = create_loom3_acid(&mut m, None).unwrap();
    assert_eq!(m.channels, before_ch + 1);
    assert!(
        m.channel_groups.is_empty(),
        "single-channel LOOM3 ACID should not create a Pattern group"
    );
    assert!(grid_is_acid(&m, &m.grids[gi]));
    assert_eq!(m.grids[gi].root_note(0), ACID_DEFAULT_NOTE);

    // Normal write_step on a Loom3 column writes 0x40 (never accidental 0x50 accent).
    assert!(write_step(&mut m, gi, 0, 0, 0, 0, true));
    let ch = m.grids[gi].channel_for_column(0);
    let c0 = m.patterns[0].get(0, ch, m.channels);
    assert_eq!(c0.volume, ACID_VOL_NORMAL);
    assert_eq!(cell_acid_flags(&c0), (false, false));

    // Toggling accent and slide updates flags cleanly.
    assert_eq!(toggle_cell_acid_accent(&mut m, gi, 0, 0, 0, 0), Some(true));
    assert_eq!(toggle_cell_acid_slide(&mut m, gi, 0, 0, 0, 0), Some(true));
    let c0 = m.patterns[0].get(0, ch, m.channels);
    assert_eq!(cell_acid_flags(&c0), (true, true));

    // Velocity level 7 on a Loom3 column stays below 0x48 (never triggers accent).
    assert!(write_step(&mut m, gi, 0, 0, 0, 1, true));
    assert!(set_step_velocity(&mut m, gi, 0, 0, 0, 1, 7));
    let c1 = m.patterns[0].get(1, ch, m.channels);
    assert_eq!(c1.volume, 0x47);
    assert_eq!(cell_acid_flags(&c1), (false, false));
    assert_eq!(read_step_velocity(&m, gi, 0, 0, 0, 1), Some(7));

    // Generate, rotate, transpose, mutate, and clear all succeed.
    assert!(generate_acid_line(&mut m, gi, 0, 0, 1) > 0);
    let hits: usize = (0..GRID_STEPS)
        .filter(|&s| read_acid_step(&m, gi, 0, 0, 0, s).gate == AcidGate::Hit)
        .count();
    assert!(hits >= 4, "expected acid generator to emit multiple hits");

    let s0_before = read_acid_step(&m, gi, 0, 0, 0, 0);
    rotate_acid_page(&mut m, gi, 0, 0, 1);
    assert_eq!(read_acid_step(&m, gi, 0, 0, 0, 1), s0_before);

    let hit_step = (0..GRID_STEPS)
        .find(|&s| read_acid_step(&m, gi, 0, 0, 0, s).gate == AcidGate::Hit)
        .unwrap();
    let note_before = read_acid_step(&m, gi, 0, 0, 0, hit_step).note;
    transpose_acid_page(&mut m, gi, 0, 0, 12);
    assert_eq!(
        read_acid_step(&m, gi, 0, 0, 0, hit_step).note,
        (note_before as i32 + 12).clamp(1, 96) as u8
    );

    let _ = mutate_acid_line(&mut m, gi, 0, 0, 9);
    clear_acid_page(&mut m, gi, 0, 0);
    assert!((0..GRID_STEPS).all(|s| read_acid_step(&m, gi, 0, 0, 0, s).gate == AcidGate::Tie));
}

#[test]
fn transpose_acid_page_snaps_to_scale_when_non_chromatic() {
    let mut m = Module::new(4);
    let gi = create_loom3_acid(&mut m, None).unwrap(); // C Minor
    let minor = m.grids[gi].scale_idx();
    let ch = m.grids[gi].channel_for_column(0);
    // Set step 0 to C-3 (37) and step 1 to D#-3 (40).
    assert!(write_acid_step(
        &mut m,
        gi,
        0,
        0,
        0,
        0,
        AcidStep {
            gate: AcidGate::Hit,
            note: 37,
            ..AcidStep::default()
        }
    ));
    assert!(write_acid_step(
        &mut m,
        gi,
        0,
        0,
        0,
        1,
        AcidStep {
            gate: AcidGate::Hit,
            note: 40,
            ..AcidStep::default()
        }
    ));
    // +1 scale step: C-3 -> D-3 (39), D#-3 -> F-3 (42).
    transpose_acid_page(&mut m, gi, 0, 0, 1);
    assert_eq!(m.patterns[0].get(0, ch, m.channels).note, 39);
    assert_eq!(m.patterns[0].get(1, ch, m.channels).note, 42);
    assert!(note_in_scale(39, 0, minor));
    assert!(note_in_scale(42, 0, minor));
    // -1 scale step returns to C-3 (37), D#-3 (40).
    transpose_acid_page(&mut m, gi, 0, 0, -1);
    assert_eq!(m.patterns[0].get(0, ch, m.channels).note, 37);
    assert_eq!(m.patterns[0].get(1, ch, m.channels).note, 40);
}
