use super::*;

#[test]
fn note_names() {
    assert_eq!(note_to_string(0), "...");
    assert_eq!(note_to_string(1), "C-0");
    assert_eq!(note_to_string(2), "C#0");
    assert_eq!(note_to_string(13), "C-1");
    assert_eq!(note_to_string(49), "C-4");
    assert_eq!(note_to_string(96), "B-7");
    assert_eq!(note_to_string(NOTE_OFF), "OFF");
}

#[test]
fn effect_letters_round_trip() {
    for e in 0..=9u8 {
        assert_eq!(effect_from_char(effect_to_char(e)), Some(e));
    }
    for e in [
        0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x14, 0x15, 0x19, 0x1B, 0x1D, 0x21, 0x22,
        0x23,
    ] {
        assert_eq!(effect_from_char(effect_to_char(e)), Some(e));
    }
    assert_eq!(effect_from_char('&'), None);
}

#[test]
fn volume_labels() {
    let mut c = Cell::default();
    assert_eq!(c.volume_label(), ['.', '.']);
    c.volume = 0x10;
    assert_eq!(c.volume_label(), ['0', '0']);
    c.volume = 0x50;
    assert_eq!(c.volume_label(), ['4', '0']);
    c.volume = 0x6F;
    assert_eq!(c.volume_label(), ['D', 'F']);
    c.volume = 0xF1;
    assert_eq!(c.volume_label(), ['T', '1']);
}

#[test]
fn arranger_lanes_resolve_and_flatten_into_patterns() {
    let mut m = Module::new(2);
    m.patterns[0].resize_rows(4, 2);
    m.patterns.push(Pattern::new(4, 2));
    m.orders = vec![0];
    m.patterns[0].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    m.patterns[1].set(
        0,
        1,
        2,
        Cell {
            note: 55,
            ..Cell::default()
        },
    );
    assert!(!m.has_arranger_overrides());
    assert_eq!(m.arranger_cell(0, 1, 0).note, 0);
    // Override ch 1 from pattern 1 and mute ch 0.
    m.set_lane_ref(0, 1, LaneRef::Pattern(1));
    m.set_lane_ref(0, 0, LaneRef::Off);
    assert_eq!(m.arranger_override_count(), 2);
    assert_eq!(m.arranger_cell(0, 0, 0).note, 0);
    assert_eq!(m.arranger_cell(0, 1, 0).note, 55);
    // Explicitly pointing at the primary pattern canonicalizes to Primary.
    m.set_lane_ref(0, 0, LaneRef::Primary);
    m.set_lane_ref(0, 1, LaneRef::Pattern(0));
    assert!(!m.has_arranger_overrides());
    assert!(m.arranger.is_none());

    m.set_lane_ref(0, 1, LaneRef::Pattern(1));
    let flat = m.flatten_arrangement().unwrap();
    assert!(flat.arranger.is_none());
    assert_eq!(flat.orders.len(), 1);
    let resolved_idx = flat.orders[0] as usize;
    let pat = flat.pattern_at(resolved_idx).unwrap();
    assert_eq!(pat.get(0, 0, 2).note, 49);
    assert_eq!(pat.get(0, 1, 2).note, 55);
    // Second slot without overrides still uses the source pattern directly.
    m.orders.push(1);
    let flat2 = m.flatten_arrangement().unwrap();
    assert_eq!(flat2.orders.len(), 2);
    assert_eq!(flat2.pattern_for_order(1), 1);
    assert_eq!(
        flat2
            .pattern_at(flat2.pattern_for_order(0))
            .unwrap()
            .get(0, 1, 2)
            .note,
        55
    );
}

#[test]
fn arranger_slot_sync_and_canonicalization() {
    let mut m = Module::new(3);
    m.patterns.push(Pattern::new(64, 3));
    m.orders = vec![0, 1];
    assert!(m.set_lane_ref(1, 2, LaneRef::Pattern(0)));
    assert_eq!(m.lane_ref(1, 2), LaneRef::Pattern(0));
    // Copy-insert duplicates lanes; a blank new-pattern slot starts Primary.
    m.arranger_insert_slot(2, Some(1));
    m.orders.insert(2, 1);
    assert_eq!(m.lane_ref(1, 2), LaneRef::Pattern(0));
    assert_eq!(m.lane_ref(2, 2), LaneRef::Pattern(0));
    m.arranger_insert_slot(1, None);
    m.orders.insert(1, 1);
    assert_eq!(m.lane_ref(1, 2), LaneRef::Primary);
    assert_eq!(m.lane_ref(2, 2), LaneRef::Pattern(0));
    assert_eq!(m.lane_ref(3, 2), LaneRef::Pattern(0));
    // Removing slots keeps the remaining lanes aligned.
    m.arranger_remove_slot(3);
    m.orders.remove(3);
    m.sanitize_arranger();
    assert_eq!(m.arranger_override_count(), 1);
    let _ = m.set_lane_ref(2, 2, LaneRef::Primary);
    assert!(m.arranger.is_none());
    // Growing channels pads lanes with Primary and shrinking truncates.
    m.set_lane_ref(0, 1, LaneRef::Off);
    m.channels = 4;
    m.patterns[0].resize_channels(4, 3);
    m.patterns[1].resize_channels(4, 3);
    m.arranger_sync();
    assert_eq!(m.lane_ref(0, 3), LaneRef::Primary);
    m.channels = 3;
    m.arranger_sync();
    m.sanitize_arranger();
    assert_eq!(m.arranger_override_count(), 1);
}

#[test]
fn flatten_reports_pattern_limit() {
    let mut m = Module::new(2);
    m.patterns.clear();
    for i in 0..MAX_PATTERNS {
        let mut pat = Pattern::new(4, 2);
        pat.set(
            0,
            0,
            2,
            Cell {
                effect: FX_SET_PANNING,
                param: i as u8,
                ..Cell::default()
            },
        );
        pat.set(
            0,
            1,
            2,
            Cell {
                effect: FX_SET_PANNING,
                param: 255u8.wrapping_sub(i as u8),
                ..Cell::default()
            },
        );
        m.patterns.push(pat);
    }
    m.orders = vec![0];
    m.set_lane_ref(0, 1, LaneRef::Pattern(1));
    assert!(m.flatten_arrangement().is_err());
}

#[test]
fn move_instrument_slot_remaps_refs_and_keeps_groups_contiguous() {
    let mut m = Module::new(4);
    for (i, name) in ["A", "B", "C", "D", "E", "F", "G"].iter().enumerate() {
        m.instruments[i].name = (*name).into();
    }
    m.instrument_groups = vec![
        InstrumentGroup {
            name: "FIRST".into(),
            start: 0,
            count: 3,
            collapsed: false,
        },
        InstrumentGroup {
            name: "SECOND".into(),
            start: 5,
            count: 2,
            collapsed: false,
        },
    ];
    m.grids.push(GridDevice {
        name: "FIRST".into(),
        base_channel: 0,
        columns: vec![1, 2, 3],
        notes: vec![DEFAULT_GRID_NOTE; 3],
        scale_root: 0,
        scale: 0,
    });
    m.patterns[0].set(
        0,
        0,
        4,
        Cell {
            note: 49,
            instrument: 4,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        1,
        0,
        4,
        Cell {
            note: 50,
            instrument: 2,
            ..Cell::default()
        },
    );
    m.patterns[0].set(
        2,
        0,
        4,
        Cell {
            note: 51,
            instrument: 6,
            ..Cell::default()
        },
    );

    // Move ungrouped slot 4 (I04 'D') into FIRST before I02.
    let mv = m.move_instrument_slot(3, 1, Some(0)).unwrap();
    assert!(mv.changed);
    assert_eq!(mv.new_slot, 1);
    let names: Vec<&str> = m.instruments[..7].iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["A", "D", "B", "C", "E", "F", "G"]);
    assert_eq!(
        (
            m.instrument_groups[0].name.as_str(),
            m.instrument_groups[0].start,
            m.instrument_groups[0].count
        ),
        ("FIRST", 0, 4)
    );
    assert_eq!(
        (
            m.instrument_groups[1].name.as_str(),
            m.instrument_groups[1].start,
            m.instrument_groups[1].count
        ),
        ("SECOND", 5, 2)
    );
    assert_eq!(m.patterns[0].get(0, 0, 4).instrument, 2);
    assert_eq!(m.patterns[0].get(1, 0, 4).instrument, 3);
    assert_eq!(m.patterns[0].get(2, 0, 4).instrument, 6);
    assert_eq!(m.grids[0].columns, vec![1, 3, 4]);

    // Move I02 (now 'D' at index 1) from FIRST into SECOND (append).
    let mv2 = m.move_instrument_slot(1, 7, Some(1)).unwrap();
    assert!(mv2.changed);
    assert_eq!(mv2.new_slot, 6);
    assert_eq!(m.instruments[6].name, "D");
    assert_eq!(
        (m.instrument_groups[0].start, m.instrument_groups[0].count),
        (0, 3)
    );
    assert_eq!(
        (m.instrument_groups[1].start, m.instrument_groups[1].count),
        (4, 3)
    );

    // Dropping in the same place/group is a no-op.
    let noop = m.move_instrument_slot(0, 1, Some(0)).unwrap();
    assert!(!noop.changed);
    assert_eq!(m.instruments[0].name, "A");
}

fn pcm_module() -> Module {
    let mut m = Module::new(1);
    m.instruments[0] = Instrument {
        sample_map: [0; 96],
        samples: vec![Sample {
            name: "tone".into(),
            data: vec![0.25; 1024].into(),
            ..Sample::default()
        }],
        ..Instrument::default()
    };
    m
}

#[test]
fn pcm_is_shared_by_clones_and_copied_only_on_write() {
    let m = pcm_module();
    let mut copy = m.clone();
    let (a, b) = (
        &m.instruments[0].samples[0].data,
        &copy.instruments[0].samples[0].data,
    );
    assert!(a.ptr_eq(b), "module clones must share sample buffers");
    assert!(a.is_shared());
    assert_eq!(a, b);
    // Reads never copy.
    assert_eq!(copy.instruments[0].samples[0].data.peak(), 0.25);
    assert!(a.ptr_eq(&copy.instruments[0].samples[0].data));
    // The first write through one holder detaches only that holder.
    let sample = &mut copy.instruments[0].samples[0];
    sample.data.raw_mut()[0] = -1.0;
    sample.data.reverse();
    assert!(!a.ptr_eq(&copy.instruments[0].samples[0].data));
    assert!(!a.is_shared());
    assert_eq!(
        a.raw()[0],
        0.25,
        "the snapshot keeps the audio it was taken with"
    );
    assert_eq!(copy.instruments[0].samples[0].data.raw()[0], 0.25);
    assert_eq!(copy.instruments[0].samples[0].data.raw()[1023], -1.0);
    assert_ne!(a, &copy.instruments[0].samples[0].data);
    // Whole-buffer replacement and truncation also leave others untouched.
    copy.instruments[0].samples[0].data.truncate(10);
    assert_eq!(copy.instruments[0].samples[0].data.frames(), 10);
    assert_eq!(a.frames(), 1024);
    assert_eq!(a.heap_bytes(), 1024 * 4);
}

#[test]
fn pcm_stereo_storage_roundtrips_and_edits_frames() {
    let mut pcm = Pcm::from_interleaved_stereo(vec![1.0, -1.0, 0.5, 0.0, -0.5, 0.25]);
    assert!(pcm.is_stereo());
    assert_eq!(pcm.channels(), 2);
    assert_eq!(pcm.frames(), 3);
    assert_eq!(pcm.peak_lr(), (1.0, 1.0));
    assert_eq!(pcm.to_mono_vec(), vec![0.0, 0.25, -0.125]);

    pcm.scale_side(0.0);
    assert_eq!(
        pcm.stereo_slice().unwrap(),
        &[0.0, 0.0, 0.25, 0.25, -0.125, -0.125]
    );
    let mut wide = Pcm::from_interleaved_stereo(vec![0.5, 0.0]);
    assert!(wide.scale_side(2.0));
    assert!((wide.stereo_slice().unwrap()[0] - 0.75).abs() < 1e-6);
    assert!((wide.stereo_slice().unwrap()[1] + 0.25).abs() < 1e-7);

    let mut ms = Pcm::from_interleaved_stereo(vec![0.8, 0.2, -0.4, 0.6]);
    assert!(ms.ms_encode());
    assert!((ms.stereo_slice().unwrap()[0] - 0.5).abs() < 1e-6);
    assert!((ms.stereo_slice().unwrap()[1] - 0.3).abs() < 1e-6);
    assert!(ms.ms_decode());
    for (got, want) in ms.stereo_slice().unwrap().iter().zip([0.8, 0.2, -0.4, 0.6]) {
        assert!((got - want).abs() < 1e-6, "{got} vs {want}");
    }

    let mut pcm = Pcm::from_interleaved_stereo(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    pcm.reverse();
    assert_eq!(pcm.stereo_slice().unwrap(), &[5.0, 6.0, 3.0, 4.0, 1.0, 2.0]);
    pcm.crop(1, 2);
    assert_eq!(pcm.stereo_slice().unwrap(), &[3.0, 4.0]);
    pcm.swap_channels();
    assert_eq!(pcm.stereo_slice().unwrap(), &[4.0, 3.0]);
    pcm.truncate(1);
    assert_eq!(pcm.frames(), 1);

    let mut mono = Pcm::from_vec(vec![0.1, 0.2]);
    assert!(!mono.swap_channels());
    assert!(!mono.ms_encode());
    assert!(!mono.downmix_to_mono());
    assert_eq!(mono.mono_slice().unwrap(), &[0.1, 0.2]);

    let mut down = Pcm::from_interleaved_stereo(vec![1.0, 0.0, -1.0, 1.0]);
    assert!(down.downmix_to_mono());
    assert!(down.is_mono());
    assert_eq!(down.mono_slice().unwrap(), &[0.5, 0.0]);
}

#[test]
fn pattern_resizing_preserves_cells() {
    let mut p = Pattern::new(64, 4);
    let mut c = Cell::default();
    c.note = 49;
    p.set(10, 2, 4, c);
    p.resize_channels(8, 4);
    assert_eq!(p.get(10, 2, 8), c);
    assert!(p.get(10, 4, 8).is_empty());
    p.resize_rows(32, 8);
    assert_eq!(p.get(10, 2, 8), c);
    assert_eq!(p.cells.len(), 32 * 8);
}

#[test]
fn transpose_note_in_scale_mask_steps_through_scale_degrees() {
    let minor = mask_from_intervals(&[0, 2, 3, 5, 7, 8, 10]);
    // C-4 (49) up one degree -> D-4 (51), up again -> Eb-4 (52).
    assert_eq!(transpose_note_in_scale_mask(49, 1, 0, minor), Some(51));
    assert_eq!(transpose_note_in_scale_mask(49, 2, 0, minor), Some(52));
    // D-4 down one degree -> C-4, down again -> Bb-3 (47).
    assert_eq!(transpose_note_in_scale_mask(51, -1, 0, minor), Some(49));
    assert_eq!(transpose_note_in_scale_mask(51, -2, 0, minor), Some(47));
    // An out-of-scale C#-4 (50) snaps to the first scale note in that direction.
    assert_eq!(transpose_note_in_scale_mask(50, 1, 0, minor), Some(51));
    assert_eq!(transpose_note_in_scale_mask(50, -1, 0, minor), Some(49));
    // Leaving 1..=96 yields None instead of wrapping.
    assert_eq!(transpose_note_in_scale_mask(1, -1, 0, minor), None);
    assert_eq!(transpose_note_in_scale_mask(96, 1, 0, minor), None);
    assert_eq!(transpose_note_in_scale_mask(0, 1, 0, minor), None);
}
#[test]
fn delete_patterns_removes_referencing_orders_and_remaps_lanes() {
    let mut m = Module::new(2);
    m.patterns.clear();
    for _ in 0..4 {
        m.patterns.push(Pattern::new(16, m.channels));
    }
    m.patterns[3].set(
        0,
        0,
        2,
        Cell {
            note: 49,
            ..Cell::default()
        },
    );
    m.orders = vec![0, 1, 2, 0];
    m.arranger = Some(Arranger {
        slots: vec![vec![LaneRef::Primary; m.channels]; 4],
    });
    m.arranger.as_mut().unwrap().slots[2][0] = LaneRef::Pattern(3);
    m.restart_pos = 3;
    let res = m.delete_patterns(&[0]).unwrap();
    assert_eq!(res.deleted, vec![0]);
    assert_eq!(res.pattern_map, vec![None, Some(0), Some(1), Some(2)]);
    assert_eq!(res.removed_orders, vec![0, 3]);
    assert_eq!(res.order_map, vec![None, Some(0), Some(1), None]);
    assert_eq!(m.patterns.len(), 3);
    assert_eq!(m.orders, vec![0, 1]);
    assert_eq!(m.patterns[2].get(0, 0, 2).note, 49);
    // Old slot 2 is now slot 1; its lane borrowed old P03 -> new P02.
    assert_eq!(m.lane_ref(1, 0), LaneRef::Pattern(2));
    assert_eq!(m.restart_pos, 0);
}

#[test]
fn delete_patterns_resets_lane_only_references() {
    let mut m = Module::new(2);
    m.patterns.clear();
    for _ in 0..3 {
        m.patterns.push(Pattern::new(16, m.channels));
    }
    m.orders = vec![0, 1];
    m.arranger = Some(Arranger {
        slots: vec![vec![LaneRef::Primary; m.channels]; 2],
    });
    m.arranger.as_mut().unwrap().slots[0][0] = LaneRef::Pattern(2);
    let res = m.delete_patterns(&[2]).unwrap();
    assert_eq!(res.removed_orders, Vec::<usize>::new());
    assert_eq!(res.order_map, vec![Some(0), Some(1)]);
    assert_eq!(m.patterns.len(), 2);
    assert_eq!(m.orders, vec![0, 1]);
    assert_eq!(m.lane_ref(0, 0), LaneRef::Primary);
}

#[test]
fn delete_patterns_keeps_one_order_when_all_slots_are_removed() {
    let mut m = Module::new(2);
    m.patterns.clear();
    for _ in 0..2 {
        m.patterns.push(Pattern::new(16, m.channels));
    }
    m.orders = vec![0, 0, 0];
    let res = m.delete_patterns(&[0]).unwrap();
    assert_eq!(res.removed_orders, vec![0, 1, 2]);
    assert_eq!(res.order_map, vec![None, None, None]);
    assert_eq!(m.patterns.len(), 1);
    assert_eq!(m.orders, vec![0]);
}

#[test]
fn delete_patterns_refuses_when_no_pattern_would_remain() {
    let mut m = Module::new(2);
    m.patterns.clear();
    m.patterns.push(Pattern::new(16, m.channels));
    m.orders = vec![0];
    let err = m.delete_patterns(&[0]).unwrap_err();
    assert!(err.contains("At least one pattern must remain"));
    assert_eq!(m.patterns.len(), 1);
    assert_eq!(m.orders, vec![0]);
}
