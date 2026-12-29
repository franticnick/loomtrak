//! GRID step editing, palettes, note picker, SID kits and page preview.

use super::*;

#[test]
fn grid_creates_from_instrument_group_edits_steps_rows_pages_and_instruments() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Pattern;
    app.handle_keys(&[Key::B], true, true);
    assert_eq!(app.screen, Screen::Grid);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridCreateGroup(0)));
    assert!(spots.iter().any(|h| h.action == Action::GridCreateKit(0)));

    // Create from the DRUMS instrument group (indices 0..4 in demo).
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().expect("grid created");
        assert_eq!(grid.name, "DRUMS");
        assert_eq!(grid.base_channel, 8);
        assert_eq!(grid.columns, vec![1, 2, 3, 4]);
        assert_eq!(eng.module.channels, 12);
        let cg = eng
            .module
            .channel_groups
            .iter()
            .find(|g| g.name == "DRUMS")
            .expect("collapsible GRID channel group");
        assert_eq!((cg.start, cg.count, cg.collapsed), (8, 4, false));
    }
    assert!(app.lock().module.channels > 8);
    // Dashboard exposes the editor controls.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridColumnAdd));
    assert!(spots.iter().any(|h| h.action == Action::GridColumnRemove));
    assert!(spots.iter().any(|h| h.action == Action::GridStep(0, 0)));

    // Step 1 of the Kick column toggles a note on CH09 at row 0.
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, 8, 12);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(cell.instrument, 1);
    }
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert_eq!(app.lock().module.patterns[0].get(0, 8, 12).note, 0);

    // Page 2 maps step row 3 to pattern row 18.
    assert!(click_spot(&mut app, Action::GridPageNext));
    assert_eq!(app.grid_page, 1);
    assert!(click_spot(&mut app, Action::GridStep(3, 2)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(18, 11, 12);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(cell.instrument, 4);
    }
    app.do_undo();
    assert_eq!(app.lock().module.patterns[0].get(18, 11, 12).note, 0);
    assert!(click_spot(&mut app, Action::GridPagePrev));
    assert_eq!(app.grid_page, 0);

    // Extend and detach a column: extending grows channels, detaching keeps
    // the channel and its data (no channel groups are rewritten).
    assert!(click_spot(&mut app, Action::GridColumnAdd));
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        assert_eq!(grid.columns.len(), 5);
        assert_eq!(grid.columns.last().copied(), Some(1));
        assert_eq!(eng.module.channels, 13);
        let cg = eng
            .module
            .channel_groups
            .iter()
            .find(|g| g.name == "DRUMS")
            .expect("GRID-owned channel group");
        assert_eq!((cg.start, cg.count), (8, 5));
    }
    assert!(click_spot(&mut app, Action::GridColumnRemove));
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        assert_eq!(grid.columns.len(), 4);
        assert_eq!(eng.module.channels, 13);
        let cg = eng
            .module
            .channel_groups
            .iter()
            .find(|g| g.name == "DRUMS")
            .expect("GRID-owned channel group");
        assert_eq!((cg.start, cg.count), (8, 4));
    }

    // Column header opens the picker; picking remaps existing hits in that column.
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(click_spot(&mut app, Action::GridColumnPick(0)));
    assert!(matches!(app.dialog, Some(Dialog::GridInstrument(_))));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridPickColumn(4)));
    assert!(spots.iter().any(|h| h.action == Action::GridPickCancel));
    assert!(click_spot(&mut app, Action::GridPickColumn(4)));
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        assert_eq!(grid.columns[0], 5);
        let cell = eng.module.patterns[0].get(0, 8, 13);
        assert_eq!(cell.instrument, 5);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
    }

    // Keyboard navigation/step toggle and picker cancel.
    app.grid_row = 0;
    app.grid_col = 0;
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(app.grid_col, 1);
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!(app.grid_row, 1);
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(1, 9, 13);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(cell.instrument, 2);
    }
    app.handle_keys(&[Key::I], false, false);
    assert!(matches!(app.dialog, Some(Dialog::GridInstrument(_))));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // Wider grids keep the selected column scrolling into a 10-column window.
    for _ in 0..8 {
        app.grid_append_column();
    }
    assert_eq!(app.lock().module.grids.first().unwrap().columns.len(), 12);
    assert_eq!(app.grid_col, 11);
    assert_eq!(app.grid_col_scroll, 2);
    app.grid_scroll_columns(-1);
    assert_eq!(app.grid_col_scroll, 1);
    assert_eq!(app.grid_col, 10);
}

#[test]
fn space_on_grid_plays_and_pauses_page_preview_without_painting() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    app.grid_col = 0;
    app.grid_row = 0;
    let before = app.lock().module.patterns[0].cells.clone();

    // Space starts the GRID page preview (like F5) and never toggles the step.
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert!(eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((0, 16)));
    }
    assert_eq!(app.lock().module.patterns[0].cells, before);
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(
            eng.playing && eng.paused,
            "second Space pauses the GRID preview"
        );
    }
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(
            eng.playing && !eng.paused && eng.preview_grid_only,
            "third Space resumes the GRID preview"
        );
    }
    app.execute_action(Action::Stop);
    assert_eq!(app.lock().module.patterns[0].cells, before);

    // Enter still paints/clears the cursor step.
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let m = &eng.module;
        let ch = m.grids[0].channel_for_column(0);
        let cell = m.patterns[0].get(0, ch, m.channels);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert_eq!(app.lock().module.patterns[0].cells, before);
}

#[test]
fn paging_grid_while_previewing_retargets_the_loop_to_the_new_page() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));

    // Space previews the visible page (page 1, rows 0..16).
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((0, 16)));
        assert_eq!(eng.row, 0);
    }

    // Paging to page 2 while the preview runs moves the loop with the view.
    assert!(click_spot(&mut app, Action::GridPageNext));
    assert_eq!(app.grid_page, 1);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((16, 32)));
        assert_eq!(eng.row, 16);
    }

    // Jump to page 4 (rows 48..64): Space now pauses/resumes page 4, not page 1.
    assert!(click_spot(&mut app, Action::GridPageNext));
    assert!(click_spot(&mut app, Action::GridPageNext));
    assert_eq!(app.grid_page, 3);
    {
        let eng = app.lock();
        assert_eq!(eng.loop_rows, Some((48, 64)));
        assert_eq!(eng.row, 48);
    }
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().paused);
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((48, 64)));
    }

    // Paging while paused retargets and plays the newly shown page.
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().paused);
    assert!(click_spot(&mut app, Action::GridPagePrev));
    assert_eq!(app.grid_page, 2);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((32, 48)));
        assert_eq!(eng.row, 32);
    }

    // With no preview active, paging only changes the visible page.
    app.execute_action(Action::Stop);
    assert!(click_spot(&mut app, Action::GridPagePrev));
    assert_eq!(app.grid_page, 1);
    {
        let eng = app.lock();
        assert!(!eng.playing);
        assert_eq!(eng.loop_rows, None);
    }
}

#[test]
fn paging_loom3_acid_grid_while_previewing_retargets_the_loop() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateLoom3Acid));
    let acid_view = {
        let eng = app.lock();
        app.grid_acid_view_active(&eng.module)
    };
    assert!(acid_view, "Loom3 GRID opens in the horizontal ACID view");

    app.handle_keys(&[Key::Space], false, false);
    assert_eq!(app.lock().loop_rows, Some((0, 16)));

    // The acid view's < 3/4 > page buttons retarget the running preview.
    assert!(click_spot(&mut app, Action::GridPageNext));
    assert!(click_spot(&mut app, Action::GridPageNext));
    assert_eq!(app.grid_page, 2);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((32, 48)));
        assert_eq!(eng.row, 32);
    }

    // Space pauses/resumes the page-3 loop rather than looping page 1.
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().paused);
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((32, 48)));
    }
    app.execute_action(Action::Stop);
}

#[test]
fn space_on_grid_after_pausing_pattern_song_starts_grid_preview() {
    let mut app = make_app(build_demo_song());
    // Set up a GRID instrument first.
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    // Switch to Pattern, play song, then pause it.
    app.execute_action(Action::Tab(Screen::Pattern));
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().playing && !app.lock().paused && !app.lock().preview_grid_only);
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().playing && app.lock().paused && !app.lock().preview_grid_only);

    // Switch back to GRID and press Space: must start GRID preview, not resume the song.
    app.execute_action(Action::Tab(Screen::Grid));
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert!(
            eng.preview_grid_only,
            "Space on GRID after pausing the song should start GRID preview"
        );
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert_eq!(eng.loop_rows, Some((0, 16)));
    }
}

#[test]
fn leaving_grid_preview_returns_pattern_f5_to_whole_song() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    app.handle_keys(&[Key::F5], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((0, 16)));
    }

    // Suppress the page preview with Space (pause), then switch to Pattern:
    // switching away from GRID must end the grid-only page loop.
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().paused);
    app.handle_keys(&[Key::F2], false, false);
    assert_eq!(app.screen, Screen::Pattern);
    {
        let eng = app.lock();
        assert!(!eng.playing, "leaving GRID stops its page preview");
        assert!(!eng.paused);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.loop_rows, None);
        assert_eq!(eng.preview_grid_channels, None);
    }

    // Pattern Space/F5 now starts whole-song playback, not a page loop.
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.loop_rows, None);
        assert_eq!(eng.preview_channels, None);
    }
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().paused);
    app.handle_keys(&[Key::F8], false, false);
    app.handle_keys(&[Key::F5], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert_eq!(eng.loop_rows, None);
        assert!(!eng.preview_grid_only);
    }
    app.execute_action(Action::Stop);

    // Clicking the Pattern tab (Action::Tab) also stops an active GRID
    // preview instead of carrying the page loop into Pattern.
    app.screen = Screen::Grid;
    app.handle_keys(&[Key::F5], false, false);
    assert!(app.lock().preview_grid_only);
    app.execute_action(Action::Tab(Screen::Pattern));
    {
        let eng = app.lock();
        assert!(!eng.playing);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.loop_rows, None);
    }
}

#[test]
fn space_after_creating_second_grid_previews_the_new_grid() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    assert_eq!(app.grid_index, 0);

    // Start then pause the first GRID's page preview with Space.
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.preview_grid_only);
        assert_eq!(eng.preview_grid_channels, Some((8, 12)));
    }
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.paused);
        assert_eq!(eng.preview_grid_channels, Some((8, 12)));
    }

    // Open setup and create a second GRID from SYNTH (appends CH13-15).
    assert!(click_spot(&mut app, Action::GridSetupOpen));
    assert!(click_spot(&mut app, Action::GridCreateGroup(1)));
    assert!(!app.grid_setup_mode);
    assert_eq!(app.grid_index, 1);
    {
        let eng = app.lock();
        assert_eq!(eng.module.grids.len(), 2);
        assert_eq!(eng.module.grids[1].name, "SYNTH");
        assert_eq!(eng.module.grids[1].base_channel, 12);
        assert!(
            !eng.playing && !eng.paused,
            "creating a new GRID stops the old GRID page preview"
        );
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.preview_grid_channels, None);
        assert_eq!(eng.loop_rows, None);
    }

    // Space now previews the new GRID, not the previous one.
    app.handle_keys(&[Key::Space], false, false);
    {
        let eng = app.lock();
        assert!(eng.playing && !eng.paused);
        assert!(eng.preview_grid_only);
        assert_eq!(eng.preview_grid_channels, Some((12, 15)));
        assert_eq!(eng.loop_rows, Some((0, 16)));
    }

    // Switching active GRID also ends the old GRID's preview.
    app.handle_keys(&[Key::Tab], true, false);
    assert_eq!(app.grid_index, 0);
    {
        let eng = app.lock();
        assert!(!eng.playing);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.preview_grid_channels, None);
    }
}

#[test]
fn grid_right_click_palette_includes_new_member_of_source_group() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(2))); // ACCENTS I08-I09
    assert_eq!(app.lock().module.grids[0].columns, vec![8, 9]);

    // Add a new instrument (slot I0A) and include it in the ACCENTS group.
    app.new_instrument();
    assert_eq!(app.selected_instrument, 10);
    app.lock().module.instruments[9].name = "New Accent".into();
    app.lock().module.instrument_groups[2].count = 3;

    // It must appear in the right-click SOUND PALETTE popup.
    let (cx, cy) = grid_cell_center(&app, 0, 0);
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    assert!(app.grid_palette_popup.is_some());
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridPalette(8)));
    assert!(spots.iter().any(|h| h.action == Action::GridPalette(9)));
    assert!(
        spots.iter().any(|h| h.action == Action::GridPalette(10)),
        "new group instrument must be selectable from the SOUND PALETTE"
    );
    assert!(click_spot(&mut app, Action::GridPalette(10)));
    assert!(app.grid_palette_popup.is_none());
    assert_eq!(app.grid_paint, Some(10));

    // Painting with the new palette color uses instrument 10.
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let m = &eng.module;
        let ch = m.grids[0].channel_for_column(0);
        assert_eq!(m.patterns[0].get(0, ch, m.channels).instrument, 10);
    }
}

#[test]
fn grid_column_add_clears_stale_selection_and_uses_paint_color() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    let ins1 = app.lock().module.grids[0].columns[1];
    assert!(pick_grid_palette(&mut app, ins1));

    // Select-all + copy leaves selection and clipboard active; adding a column
    // must clear that structural state so clicks edit instead of pasting.
    app.handle_keys(&[Key::A], false, true);
    app.handle_keys(&[Key::C], false, true);
    assert!(app.grid_sel.is_some());
    assert!(app.grid_clip.is_some());
    assert!(click_spot(&mut app, Action::GridColumnAdd));
    assert!(app.grid_sel.is_none());
    assert!(app.grid_clip.is_none());
    {
        let eng = app.lock();
        let grid = &eng.module.grids[0];
        assert_eq!(grid.columns.last().copied(), Some(ins1));
    }
    // A plain click on an empty cell paints instead of pasting an old block.
    let (cx, cy) = grid_cell_center(&app, 4, 2);
    app.grid_last_click = None;
    app.handle_mouse(cx, cy, true, false, None);
    app.handle_mouse(cx, cy, false, false, None);
    {
        let eng = app.lock();
        let m = &eng.module;
        let ch = m.grids[0].channel_for_column(4);
        let cell = m.patterns[0].get(2, ch, m.channels);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(cell.instrument, ins1);
    }
}

#[test]
fn grid_shift_drag_selects_copies_and_click_pastes_blocks() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));

    // Seed a kick/snare beat plus one destination hit that the copied block's
    // off-cell must clear when pasted.
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(click_spot(&mut app, Action::GridStep(0, 2)));
    assert!(click_spot(&mut app, Action::GridStep(1, 2)));
    assert!(click_spot(&mut app, Action::GridStep(0, 4)));
    assert!(click_spot(&mut app, Action::GridStep(2, 5)));
    let before_drag = app.lock().module.patterns[0].cells.clone();

    // Shift+drag selects columns 0-1 x steps 0-2 without toggling any step.
    let (x0, y0) = grid_cell_center(&app, 0, 0);
    let (x1, y1) = grid_cell_center(&app, 1, 2);
    app.handle_mouse(x0, y0, true, true, None);
    app.handle_mouse(x1, y1, true, true, None);
    app.handle_mouse(x1, y1, false, true, None);
    assert_eq!(app.grid_sel.unwrap().bounds(), (0, 1, 0, 2));
    assert_eq!(app.lock().module.patterns[0].cells, before_drag);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Selected 2 cols x 3 steps GRID block"));

    // Ctrl+C copies the 3-row x 2-column on/off pattern.
    app.handle_keys(&[Key::C], false, true);
    {
        let clip = app.grid_clip.as_ref().expect("copied GRID block");
        assert_eq!((clip.rows, clip.cols), (3, 2));
        let on_grid: Vec<Vec<bool>> = clip
            .cells
            .iter()
            .map(|row| row.iter().map(|c| c.on).collect())
            .collect();
        assert_eq!(
            on_grid,
            vec![vec![true, false], vec![false, false], vec![true, true],]
        );
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Copied 2 cols x 3 steps GRID block (3 on steps"));

    // Plain left click on another cell pastes the block anchored there.
    let (px, py) = grid_cell_center(&app, 2, 4);
    app.handle_mouse(px, py, true, false, None);
    app.handle_mouse(px, py, false, false, None);
    {
        let eng = app.lock();
        let m = &eng.module;
        // On cells carry the copied block's notes and instruments (paint colors
        // travel with the block), even into other columns.
        assert!(loomtrak::grid::read_step(m, 0, 0, 2, 0, 4));
        assert!(loomtrak::grid::read_step(m, 0, 0, 2, 0, 6));
        assert!(loomtrak::grid::read_step(m, 0, 0, 3, 0, 6));
        // Off cells clear matching destination steps inside the block.
        assert!(!loomtrak::grid::read_step(m, 0, 0, 2, 0, 5));
        assert!(!loomtrak::grid::read_step(m, 0, 0, 3, 0, 4));
        assert!(!loomtrak::grid::read_step(m, 0, 0, 3, 0, 5));
        // Source and unrelated steps stay intact.
        assert!(loomtrak::grid::read_step(m, 0, 0, 0, 0, 0));
        assert!(loomtrak::grid::read_step(m, 0, 0, 0, 0, 4));
        let kick = m.patterns[0].get(4, 10, m.channels);
        assert_eq!(kick.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(kick.instrument, 1);
        let snare = m.patterns[0].get(6, 11, m.channels);
        assert_eq!(snare.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(snare.instrument, 2);
    }
    assert_eq!(app.grid_sel.unwrap().bounds(), (2, 3, 4, 6));

    // The paste is one undoable step.
    app.do_undo();
    {
        let eng = app.lock();
        let m = &eng.module;
        assert!(!loomtrak::grid::read_step(m, 0, 0, 2, 0, 4));
        assert!(loomtrak::grid::read_step(m, 0, 0, 2, 0, 5));
        assert!(!loomtrak::grid::read_step(m, 0, 0, 3, 0, 6));
    }
    app.do_redo();
    {
        let eng = app.lock();
        assert!(loomtrak::grid::read_step(&eng.module, 0, 0, 2, 0, 4));
        assert!(!loomtrak::grid::read_step(&eng.module, 0, 0, 2, 0, 5));
    }

    // Selection stays on the pasted block, so another click stamps it again.
    let (qx, qy) = grid_cell_center(&app, 0, 8);
    app.handle_mouse(qx, qy, true, false, None);
    app.handle_mouse(qx, qy, false, false, None);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert!(loomtrak::grid::read_step(m, 0, 0, 0, 0, 8));
        assert!(loomtrak::grid::read_step(m, 0, 0, 0, 0, 10));
        assert!(loomtrak::grid::read_step(m, 0, 0, 1, 0, 10));
        assert!(!loomtrak::grid::read_step(m, 0, 0, 1, 0, 8));
    }
    assert_eq!(app.grid_sel.unwrap().bounds(), (0, 1, 8, 10));

    // Esc clears the selection (staying on GRID). A single click now selects
    // and keeps the lit cell; a double-click removes it.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.grid_sel.is_none());
    assert_eq!(app.screen, Screen::Grid);
    app.handle_mouse(qx, qy, true, false, None);
    app.handle_mouse(qx, qy, false, false, None);
    assert!(loomtrak::grid::read_step(&app.lock().module, 0, 0, 0, 0, 8));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("double-click clears"));
    app.handle_mouse(qx, qy, true, false, None);
    app.handle_mouse(qx, qy, false, false, None);
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        8
    ));
    assert!(app.grid_sel.is_none());
    assert!(
        app.grid_clip.is_some(),
        "clipboard survives clearing selection"
    );
}

#[test]
fn grid_palette_popup_hover_preview_paints_colors_and_drag_undo() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    let (ch0, ins0, ins1) = {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        (grid.channel_for_column(0), grid.columns[0], grid.columns[1])
    };

    // The GRID sidebar is back to the normal instrument list: the palette is
    // now a right-click popup near the pointer instead of a far-away panel.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| matches!(h.action, Action::InstrumentSelect(_))));
    assert!(!spots
        .iter()
        .any(|h| matches!(h.action, Action::GridPalette(_))));

    // Right-click on the grid opens the floating palette popup.
    let (cx, cy) = grid_cell_center(&app, 0, 0);
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    let popup = app
        .grid_palette_popup
        .expect("right-click opens the palette popup");
    assert!(popup.hover.is_none());
    assert!(app.status_message().unwrap_or("").contains("GRID palette"));

    // The popup renders one swatch per palette instrument.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for ins in [1u8, 2, 3, 4] {
        assert!(
            spots.iter().any(|h| h.action == Action::GridPalette(ins)),
            "popup swatch for I{ins:02X}"
        );
    }
    let swatch = |ins: u8| -> (i32, i32) {
        let h = spots
            .iter()
            .find(|h| h.action == Action::GridPalette(ins))
            .expect("popup swatch hotspot");
        (h.x + h.w / 2, h.y + h.h / 2)
    };
    let (sx0, sy0) = swatch(ins0);
    let (sx1, sy1) = swatch(ins1);

    // Hovering a swatch previews its instrument and highlights it.
    app.handle_mouse(sx1, sy1, false, false, None);
    assert_eq!(app.grid_palette_popup.unwrap().hover, Some(ins1));
    assert!(app.sample_preview_active);
    assert!(app.status_message().unwrap_or("").contains("preview"));
    {
        let eng = app.lock();
        assert!(
            eng.preview_sample_pos(ins1, 0).is_some(),
            "hover starts an audible preview"
        );
    }

    // Moving to another swatch previews that one; leaving the popup stops.
    app.handle_mouse(sx0, sy0, false, false, None);
    assert_eq!(app.grid_palette_popup.unwrap().hover, Some(ins0));
    assert!(app.lock().preview_sample_pos(ins0, 0).is_some());
    app.handle_mouse(cx, cy, false, false, None);
    assert!(app.grid_palette_popup.unwrap().hover.is_none());
    assert!(!app.sample_preview_active);

    // Esc closes the popup without selecting a color.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.grid_palette_popup.is_none());
    assert_eq!(app.screen, Screen::Grid);
    assert_eq!(app.grid_paint, None);

    // Clicking outside the popup closes it and consumes the click (no paint).
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    assert!(app.grid_palette_popup.is_some());
    app.handle_mouse(cx, cy, true, false, None);
    app.handle_mouse(cx, cy, false, false, None);
    assert!(app.grid_palette_popup.is_none());
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        0
    ));

    // Right-click toggles the popup closed again.
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    assert!(app.grid_palette_popup.is_some());
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    assert!(app.grid_palette_popup.is_none());

    // Hover + click a swatch selects the paint color and closes the popup;
    // the hover audition stops instead of looping forever.
    assert!(pick_grid_palette(&mut app, ins1));
    assert_eq!(app.grid_paint, Some(ins1));
    assert_eq!(app.selected_instrument, ins1);
    assert!(!app.sample_preview_active);
    assert!(app.lock().preview_sample_pos(ins1, 0).is_none());

    // Painting a cell with the SNARE color in the Kick column writes that
    // instrument into the ordinary pattern cell.
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(cell.instrument, ins1);
        assert_eq!(
            loomtrak::grid::read_step_data(&eng.module, 0, 0, 0, 0, 0).instrument,
            ins1
        );
    }
    assert!(app.status_message().unwrap_or("").contains("painted"));

    // Give the step velocity 6 and a pitched note; switching to the KICK color
    // and clicking repaints it while keeping note, velocity and effect.
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Minus, Key::Minus], false, false);
    app.handle_keys(&[Key::Q], false, false); // C-5
    assert!(pick_grid_palette(&mut app, ins0));
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.instrument, ins0);
        assert_eq!(cell.note, 61);
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
    }
    assert!(app.status_message().unwrap_or("").contains("repainted"));
    // Single-clicking the same cell with the same selected color selects and
    // keeps it (so it can be edited without deleting it); double-click clears.
    app.grid_last_click = None; // simulate a separate click, not a double-click
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(loomtrak::grid::read_step(&app.lock().module, 0, 0, 0, 0, 0));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("double-click clears"));
    double_click_grid_cell(&mut app, 0, 0);
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        0
    ));
    assert!(app.status_message().unwrap_or("").contains("cleared"));

    // Drag painting traces a stroke with the selected instrument, and the whole
    // stroke undoes as one step.
    assert!(pick_grid_palette(&mut app, ins1));
    let (x0, y0) = grid_cell_center(&app, 0, 0);
    let (_, y1) = grid_cell_center(&app, 0, 1);
    let (_, y2) = grid_cell_center(&app, 0, 2);
    app.handle_mouse(x0, y0, true, false, None);
    app.handle_mouse(x0, y1, true, false, None);
    app.handle_mouse(x0, y2, true, false, None);
    app.handle_mouse(x0, y2, false, false, None);
    {
        let eng = app.lock();
        for row in 0..=2 {
            let cell = eng.module.patterns[0].get(row, ch0, eng.module.channels);
            assert_eq!(cell.instrument, ins1, "row {row}");
            assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
            assert!(!cell.has_effect());
        }
    }
    app.do_undo();
    {
        let eng = app.lock();
        for row in 0..=2 {
            assert!(
                !loomtrak::grid::read_step(&eng.module, 0, 0, 0, 0, row),
                "undo clears stroke row {row}"
            );
        }
    }
    app.do_redo();

    // A piano key on an empty cell paints the selected palette color there too.
    app.grid_col = 0;
    app.grid_row = 5;
    app.handle_keys(&[Key::Z], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(5, ch0, eng.module.channels);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!(cell.instrument, ins1);
    }

    // Lit cells render in distinct instrument colors instead of flat green.
    assert!(pick_grid_palette(&mut app, ins0));
    assert!(click_spot(&mut app, Action::GridStep(1, 0)));
    let (frame, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let pixel_at = |col: usize, row: usize| -> u32 {
        let h = spots
            .iter()
            .find(|h| h.action == Action::GridStep(col, row))
            .expect("visible GRID step hotspot");
        frame.px[(h.y + h.h / 2) as usize * SCREEN_W + (h.x + h.w / 2) as usize]
    };
    let snare_px = pixel_at(0, 0);
    let kick_px = pixel_at(1, 0);
    assert_ne!(snare_px, LGREEN, "GRID cell uses instrument color");
    assert_ne!(kick_px, LGREEN, "GRID cell uses instrument color");
    assert_ne!(
        snare_px, kick_px,
        "different instruments render differently"
    );
}

#[test]
fn grid_note_picker_selects_scale_snaps_and_paints_pitches() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    let (ch0, ins0) = {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        (grid.channel_for_column(0), grid.columns[0])
    };

    // NOTE button opens the picker; controls + note tiles are hotspots.
    assert!(click_spot(&mut app, Action::GridNotePickerOpen));
    assert!(app.grid_note_picker.is_some());
    assert!(app.grid_note_picker.unwrap().hover.is_none());
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::GridNoteRootStep(-1)));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::GridNoteScaleStep(1)));
    assert!(spots.iter().any(|h| h.action == Action::GridNoteOctStep(1)));
    assert!(spots.iter().any(|h| h.action == Action::GridNoteAuto));
    assert!(spots.iter().any(|h| h.action == Action::GridNoteSelect(49)));

    // Hovering a note auditions the active paint sound at that pitch.
    let (nx, ny) = {
        let h = spots
            .iter()
            .find(|h| h.action == Action::GridNoteSelect(53))
            .expect("E-4 swatch");
        (h.x + h.w / 2, h.y + h.h / 2)
    };
    app.handle_mouse(nx, ny, false, false, None);
    assert_eq!(app.grid_note_picker.unwrap().hover, Some(53));
    assert!(app.sample_preview_active);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("GRID note: preview"));
    assert!(app.lock().preview_sample_pos(ins0, 0).is_some());
    // Leaving the swatch stops the audition.
    app.handle_mouse(0, 0, false, false, None);
    assert!(app.grid_note_picker.unwrap().hover.is_none());
    assert!(!app.sample_preview_active);

    // Scale/root/octave steppers keep the picker open; C Chromatic -> C Minor
    // filters the note tiles to the scale notes.
    assert!(click_spot(&mut app, Action::GridNoteScaleStep(1)));
    assert!(app.grid_note_picker.is_some());
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        assert_eq!((grid.scale_root, grid.scale), (0, 1));
        assert!(eng.module.modified);
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridNoteSelect(52)));
    assert!(!spots.iter().any(|h| h.action == Action::GridNoteSelect(50)));
    assert!(click_spot(&mut app, Action::GridNoteRootStep(1)));
    assert_eq!(app.lock().module.grids[0].scale_root, 1);
    assert!(click_spot(&mut app, Action::GridNoteRootStep(-1)));
    assert_eq!(app.lock().module.grids[0].scale_root, 0);
    let before = app.grid_note_picker.unwrap().octave;
    assert!(click_spot(&mut app, Action::GridNoteOctStep(1)));
    assert_eq!(app.grid_note_picker.unwrap().octave, before + 1);
    assert!(click_spot(&mut app, Action::GridNoteOctStep(-1)));
    assert_eq!(app.grid_note_picker.unwrap().octave, before);

    // Selecting a tile sets the pencil pitch, closes the popup and stops the
    // hover audition. C Minor tile G-4 (56) is selectable.
    assert!(click_spot(&mut app, Action::GridNoteSelect(56)));
    assert!(app.grid_note_picker.is_none());
    assert_eq!(app.grid_paint_note, Some(56));
    assert!(!app.sample_preview_active);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("GRID note: G-4"));

    // Paint that pitch with the Kick color; velocity 6; then select F-4 (54)
    // and click the same cell: the pitch changes while velocity and color stay.
    assert!(pick_grid_palette(&mut app, ins0));
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.note, 56);
        assert_eq!(cell.instrument, ins0);
    }
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Minus, Key::Minus], false, false);
    assert!(click_spot(&mut app, Action::GridNotePickerOpen));
    assert!(click_spot(&mut app, Action::GridNoteSelect(54)));
    assert_eq!(app.grid_paint_note, Some(54));
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.note, 54);
        assert_eq!(cell.instrument, ins0);
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
    }
    // The exact same pitch+color is kept on a single click; double-click clears.
    app.grid_last_click = None; // simulate a separate click, not a double-click
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(loomtrak::grid::read_step(&app.lock().module, 0, 0, 0, 0, 0));
    double_click_grid_cell(&mut app, 0, 0);
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        0
    ));

    // OFF in the note picker paints a key-off cell (red OFF label), is kept
    // by a single click, and can be cleared with a double-click.
    assert!(click_spot(&mut app, Action::GridNotePickerOpen));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridNoteSelect(97)));
    assert!(click_spot(&mut app, Action::GridNoteSelect(97)));
    assert_eq!(app.grid_paint_note, Some(97));
    app.grid_col = 0;
    app.grid_row = 3;
    assert!(click_spot(&mut app, Action::GridStep(0, 3)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(3, ch0, eng.module.channels);
        assert_eq!(cell.note, 97);
        assert_eq!(cell.instrument, 0);
        assert!(loomtrak::grid::read_step(&eng.module, 0, 0, 0, 0, 3));
    }
    app.grid_last_click = None;
    assert!(click_spot(&mut app, Action::GridStep(0, 3)));
    assert!(loomtrak::grid::read_step(&app.lock().module, 0, 0, 0, 0, 3));
    double_click_grid_cell(&mut app, 0, 3);
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        3
    ));

    // AUTO returns to following the column root note.
    assert!(click_spot(&mut app, Action::GridNotePickerOpen));
    assert!(click_spot(&mut app, Action::GridNoteAuto));
    assert_eq!(app.grid_paint_note, None);
    assert!(app.grid_note_picker.is_none());
    assert!(click_spot(&mut app, Action::GridStep(0, 1)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(1, ch0, eng.module.channels);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
    }

    // Piano keys snap to the active scale: in C Minor, S (C#4 raw 50) snaps
    // to C-4 (49).
    app.grid_col = 0;
    app.grid_row = 2;
    app.handle_keys(&[Key::S], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(2, ch0, eng.module.channels);
        assert_eq!(cell.note, 49);
        assert_eq!(cell.instrument, ins0);
    }
}

#[test]
fn grid_note_picker_scale_dropdown_selects_scale() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    assert!(click_spot(&mut app, Action::GridNotePickerOpen));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridNoteScaleMenu));
    assert!(!spots
        .iter()
        .any(|h| matches!(h.action, Action::GridNoteScaleSelect(_))));

    // Clicking the SCALE value opens the unified scrollable scale dropdown.
    assert!(click_spot(&mut app, Action::GridNoteScaleMenu));
    assert!(app.jam_scale_menu_open);
    assert_eq!(app.scale_menu_anchor, Some(ScaleMenuAnchor::Grid));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let visible = loomtrak::ui::layout::SCALE_MENU_VISIBLE.min(loomtrak::model::JAM_SCALES.len());
    for idx in 0..visible {
        assert!(
            spots
                .iter()
                .any(|h| h.action == Action::JamScaleSelect(idx)),
            "scale dropdown row {idx} missing"
        );
    }

    // Hovering a dropdown row highlights it without auditioning notes.
    let row = spots
        .iter()
        .find(|h| h.action == Action::JamScaleSelect(4))
        .cloned()
        .expect("penta min row");
    app.handle_mouse(row.x + row.w / 2, row.y + row.h / 2, false, false, None);
    assert_eq!(app.jam_scale_menu_hover, Some(4));
    assert!(!app.sample_preview_active);

    // Clicking MAJOR selects it, closes the dropdown, keeps the picker open,
    // and filters the note tiles to C Major notes.
    let major = loomtrak::model::JAM_SCALES
        .iter()
        .position(|s| s.0 == "MAJOR")
        .unwrap();
    assert!(click_spot(&mut app, Action::JamScaleSelect(major)));
    {
        let eng = app.lock();
        let grid = &eng.module.grids[0];
        assert_eq!(grid.scale_idx(), major);
        assert_eq!(grid.scale_name(), "MAJOR");
    }
    assert!(app.grid_note_picker.is_some());
    assert!(!app.jam_scale_menu_open);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridNoteSelect(49)));
    assert!(!spots.iter().any(|h| h.action == Action::GridNoteSelect(50)));

    // Clicking the value again toggles the dropdown closed again.
    assert!(click_spot(&mut app, Action::GridNoteScaleMenu));
    assert!(app.jam_scale_menu_open);
    assert!(click_spot(&mut app, Action::GridNoteScaleMenu));
    assert!(!app.jam_scale_menu_open);
}

#[test]
fn grid_fx_assist_edits_apply_next_preserves_and_clears() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    let (ch0, _ins0) = {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        (grid.channel_for_column(0), grid.columns[0])
    };

    // FX button opens FX Assist for the selected GRID cell in grid context.
    app.grid_col = 0;
    app.grid_row = 0;
    assert!(click_spot(&mut app, Action::GridFxOpen));
    match &app.dialog {
        Some(Dialog::FxAssist(st)) => {
            assert_eq!((st.target_row, st.target_ch), (0, ch0));
            let ctx = st.grid.expect("GRID FX context");
            assert_eq!((ctx.grid, ctx.page, ctx.col, ctx.step), (0, 0, 0, 0));
        }
        other => panic!("expected GRID FxAssist dialog, got {other:?}"),
    }
    let vib = fx_assist::def_index("4").expect("Vibrato");
    assert!(click_spot(&mut app, Action::FxAssistSelect(vib)));
    // Changing the effect auto-starts a non-destructive preview loop of the
    // target GRID cell/channel (empty cell synthesized from column defaults).
    {
        let mut eng = app.lock();
        assert!(eng.fx_preview_active());
        assert!(eng.playing);
        assert_eq!(eng.preview_channels, Some((ch0, ch0 + 1)));
        assert_eq!(eng.loop_rows, Some((0, 1)));
        let mut buf = vec![0.0f32; 2048 * 2];
        eng.render(&mut buf);
        assert!(
            eng.vu_l[ch0] > 0.001,
            "FX preview should be audible on the target channel"
        );
        assert_eq!(eng.vu_l[ch0 + 1], 0.0, "other channels must stay silent");
    }
    assert_eq!(
        app.lock().module.patterns[0].get(0, ch0, 12),
        Cell::default(),
        "preview must not modify the pattern cell"
    );
    // The short auto-preview stops itself at its deadline.
    app.fx_assist_preview_deadline = Some(Instant::now());
    app.update_fx_preview();
    assert!(!app.lock().fx_preview_active());
    assert!(!app.fx_assist_preview_active);

    // TEST / Space toggles a continuous preview loop.
    app.handle_keys(&[Key::Space], false, false);
    assert!(app.lock().fx_preview_active());
    assert!(app.fx_assist_preview_active && app.fx_assist_preview_loop);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("FX preview playing"));
    app.handle_keys(&[Key::Space], false, false);
    assert!(!app.lock().fx_preview_active());
    assert!(!app.fx_assist_preview_active);

    // Apply Next writes step 0 (stopping preview) and advances the GRID
    // cursor/dialog to step 1.
    assert!(click_spot(&mut app, Action::FxAssistApplyNext));
    assert!(!app.lock().fx_preview_active());
    assert!(!app.lock().playing);
    assert_eq!(app.grid_col, 0);
    assert_eq!(app.grid_row, 1);
    match &app.dialog {
        Some(Dialog::FxAssist(st)) => {
            assert_eq!(st.target_row, 1);
            let ctx = st.grid.expect("GRID FX context");
            assert_eq!((ctx.page, ctx.col, ctx.step), (0, 0, 1));
        }
        other => panic!("expected GRID FxAssist dialog, got {other:?}"),
    }
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.effect, 0x04);
        assert_eq!(cell.param, 0x44);
        let data = loomtrak::grid::read_step_data(&eng.module, 0, 0, 0, 0, 0);
        assert!(!data.on, "FX-only cell has no note yet");
        assert_eq!((data.effect, data.param), (0x04, 0x44));
    }
    // Second Apply Next writes step 1 and moves to step 2.
    assert!(click_spot(&mut app, Action::FxAssistApplyNext));
    assert_eq!(app.grid_row, 2);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(1, ch0, eng.module.channels);
        assert_eq!((cell.effect, cell.param), (0x04, 0x44));
    }
    app.execute_action(Action::FxAssistCancel);
    assert!(app.dialog.is_none());

    // Re-open on step 0 with Shift+Enter: existing FX loads into the dialog;
    // Clear removes it from the pattern cell.
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Enter], true, false);
    assert!(matches!(app.dialog, Some(Dialog::FxAssist(_))));
    if let Some(Dialog::FxAssist(st)) = &app.dialog {
        assert_eq!(st.def().code, "4");
        assert_eq!(st.param, 0x44);
    }
    assert!(click_spot(&mut app, Action::FxAssistClear));
    assert!(app.dialog.is_none());
    assert_eq!(
        app.lock().module.patterns[0].get(0, ch0, 12),
        Cell::default()
    );

    // An effect-only cell at step 1 renders and accepts a painted note while
    // preserving its effect/param (read_step_data exposes the off-step FX).
    {
        let eng = app.lock();
        let data = loomtrak::grid::read_step_data(&eng.module, 0, 0, 0, 0, 1);
        assert!(!data.on);
        assert_eq!((data.effect, data.param), (0x04, 0x44));
    }
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridFxOpen));
    app.grid_col = 0;
    app.grid_row = 1;
    assert!(click_spot(&mut app, Action::GridStep(0, 1)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(1, ch0, eng.module.channels);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
        assert_eq!((cell.effect, cell.param), (0x04, 0x44));
    }
}

#[test]
fn grid_keyboard_selection_cut_paste_and_page_clipping() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));

    // Shift+arrows extend a keyboard block selection from the cursor.
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(click_spot(&mut app, Action::GridStep(1, 1)));
    app.grid_sel = None;
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Right], true, false);
    app.handle_keys(&[Key::Down], true, false);
    assert_eq!(app.grid_sel.unwrap().bounds(), (0, 1, 0, 1));

    // Ctrl+X copies and clears the selected steps.
    app.handle_keys(&[Key::X], false, true);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert!(!loomtrak::grid::read_step(m, 0, 0, 0, 0, 0));
        assert!(!loomtrak::grid::read_step(m, 0, 0, 1, 0, 1));
    }
    {
        let clip = app.grid_clip.as_ref().expect("cut GRID block");
        assert_eq!((clip.rows, clip.cols), (2, 2));
        let on_grid: Vec<Vec<bool>> = clip
            .cells
            .iter()
            .map(|row| row.iter().map(|c| c.on).collect())
            .collect();
        assert_eq!(on_grid, vec![vec![true, false], vec![false, true]]);
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Cut 2 cols x 2 steps"));

    // Ctrl+V pastes at the GRID cursor.
    app.grid_col = 2;
    app.grid_row = 0;
    app.handle_keys(&[Key::V], false, true);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert!(loomtrak::grid::read_step(m, 0, 0, 2, 0, 0));
        assert!(loomtrak::grid::read_step(m, 0, 0, 3, 0, 1));
        assert!(!loomtrak::grid::read_step(m, 0, 0, 3, 0, 0));
    }
    assert_eq!(app.grid_sel.unwrap().bounds(), (2, 3, 0, 1));

    // Pasting at the page bottom clips to the 16-step page.
    app.grid_col = 0;
    app.grid_row = 15;
    app.handle_keys(&[Key::V], false, true);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert!(loomtrak::grid::read_step(m, 0, 0, 0, 0, 15));
        assert_eq!(
            m.patterns[0].get(16, m.grids.first().unwrap().base_channel, m.channels),
            Cell::default()
        );
    }
    assert_eq!(app.grid_sel.unwrap().bounds(), (0, 1, 15, 15));

    // Ctrl+A selects the visible/whole page; page change clears the selection.
    app.handle_keys(&[Key::A], false, true);
    let (_, _, r0, r1) = app.grid_sel.unwrap().bounds();
    assert_eq!((r0, r1), (0, 15));
    app.handle_keys(&[Key::PageDown], false, false);
    assert_eq!(app.grid_page, 1);
    assert!(app.grid_sel.is_none());

    // Escape clears a selection before it navigates back to Pattern.
    let (cx, cy) = grid_cell_center(&app, 0, 0);
    app.handle_mouse(cx, cy, true, true, None);
    let (dx, dy) = grid_cell_center(&app, 1, 1);
    app.handle_mouse(dx, dy, true, true, None);
    app.handle_mouse(dx, dy, false, true, None);
    assert!(app.grid_sel.is_some());
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.grid_sel.is_none());
    assert_eq!(app.screen, Screen::Grid);
}

#[test]
fn grid_default_kit_order_separate_channels_and_new_pattern() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateKit(0)));
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().expect("kit grid");
        assert_eq!(grid.name, "BOOM");
        assert_eq!(grid.columns.len(), 10);
        assert_eq!(eng.module.channels, 18);
        let kick_ins = grid.columns[0] as usize;
        let cymbal_ins = grid.columns[9] as usize;
        assert!(eng.module.instruments[kick_ins - 1].name.ends_with("Kick"));
        assert!(eng.module.instruments[cymbal_ins - 1]
            .name
            .ends_with("Cymbal"));
        let cg = eng
            .module
            .channel_groups
            .iter()
            .find(|g| g.name == "BOOM")
            .expect("BOOM channel group");
        assert_eq!((cg.start, cg.count), (8, 10));
        let ig = eng
            .module
            .instrument_groups
            .iter()
            .find(|g| g.name == "BOOM")
            .unwrap();
        assert_eq!(ig.count, 10);
        let mut lanes: Vec<usize> = (0..grid.columns.len())
            .map(|c| grid.channel_for_column(c))
            .collect();
        lanes.sort_unstable();
        lanes.dedup();
        assert_eq!(lanes.len(), 10, "each column owns its own channel");
    }
    // Toggling the BOOM channel group in Pattern view keeps its header and
    // newly expanded member lanes in the viewport, with the cursor visible.
    let gi = app
        .lock()
        .module
        .channel_groups
        .iter()
        .position(|g| g.name == "BOOM")
        .unwrap();
    app.screen = Screen::Pattern;
    app.set_pattern_channel_scroll(1);
    app.toggle_channel_group(gi);
    assert!(app.lock().module.channel_groups[gi].collapsed);
    {
        let eng = app.lock();
        let lanes = eng.module.pattern_lanes();
        let h = lanes
            .iter()
            .position(|l| *l == PatternLane::Group(gi))
            .unwrap();
        assert!(h >= app.scroll_channel && h < app.scroll_channel + PAT_VISIBLE_CHANNELS);
        let visible = eng
            .module
            .visible_channels_in_lane_window(app.scroll_channel, PAT_VISIBLE_CHANNELS);
        assert!(visible.contains(&app.cursor_channel));
    }
    app.toggle_channel_group(gi);
    assert!(!app.lock().module.channel_groups[gi].collapsed);
    {
        let eng = app.lock();
        let lanes = eng.module.pattern_lanes();
        // Expanded groups own no lane: keep the first member column visible.
        assert!(!lanes.contains(&PatternLane::Group(gi)));
        let h = lanes
            .iter()
            .position(|l| matches!(l, PatternLane::Channel(c) if *c == 8))
            .expect("first BOOM member lane");
        assert!(
            h >= app.scroll_channel && h < app.scroll_channel + PAT_VISIBLE_CHANNELS,
            "first member column should be visible (h={h}, scroll={}, lanes={})",
            app.scroll_channel,
            lanes.len()
        );
        let visible = eng
            .module
            .visible_channels_in_lane_window(app.scroll_channel, PAT_VISIBLE_CHANNELS);
        assert!(visible.contains(&app.cursor_channel));
    }
    // Same check when collapsing from a viewport deep inside the group.
    app.set_pattern_channel_scroll(8);
    app.toggle_channel_group(gi);
    assert!(app.lock().module.channel_groups[gi].collapsed);
    app.toggle_channel_group(gi);
    assert!(!app.lock().module.channel_groups[gi].collapsed);
    {
        let eng = app.lock();
        let lanes = eng.module.pattern_lanes();
        let h = lanes
            .iter()
            .position(|l| matches!(l, PatternLane::Channel(c) if *c == 8))
            .expect("first BOOM member lane");
        assert!(h >= app.scroll_channel && h < app.scroll_channel + PAT_VISIBLE_CHANNELS);
        let visible = eng
            .module
            .visible_channels_in_lane_window(app.scroll_channel, PAT_VISIBLE_CHANNELS);
        assert!(visible.contains(&app.cursor_channel));
    }
    app.screen = Screen::Grid;
    let before_patterns = app.lock().module.patterns.len();
    assert!(click_spot(&mut app, Action::NewPattern));
    assert_eq!(app.lock().module.patterns.len(), before_patterns + 1);
    assert_eq!(app.selected_order, 1);
    assert_eq!(app.screen, Screen::Grid);
}

#[test]
fn grid_multiple_instruments_attach_navigate_and_preview_independently() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    // First GRID instrument from the DRUMS group appends on CH09-CH12.
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    {
        let eng = app.lock();
        assert_eq!(eng.module.grids.len(), 1);
        assert_eq!(
            (
                eng.module.grids[0].base_channel,
                eng.module.grids[0].columns.len()
            ),
            (8, 4)
        );
        assert_eq!(eng.module.channels, 12);
    }
    // Seed a pattern note in an existing channel before attaching a second
    // non-destructive GRID over it.
    {
        let mut eng = app.lock();
        let chs = eng.module.channels;
        eng.module.patterns[0].set(
            5,
            1,
            chs,
            Cell {
                note: 55,
                instrument: 2,
                ..Cell::default()
            },
        );
        eng.module.patterns[0].set(
            0,
            2,
            chs,
            Cell {
                note: 56,
                instrument: 3,
                ..Cell::default()
            },
        );
    }
    let before_channels = app.lock().module.channels;
    // Open setup from the editor and add a second GRID instrument from SYNTH
    // attached to existing channels 1..4 (overlapping demo data).
    assert!(click_spot(&mut app, Action::GridSetupOpen));
    assert!(app.grid_setup_mode);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridSetupClose));
    assert!(spots.iter().any(|h| h.action == Action::GridSelect(0)));
    app.grid_target_channel = Some(1);
    assert!(click_spot(&mut app, Action::GridCreateGroup(1)));
    assert!(!app.grid_setup_mode);
    assert_eq!(app.grid_index, 1);
    assert_eq!(app.lock().module.channels, before_channels);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.grids.len(), 2);
        assert_eq!(m.grids[1].name, "SYNTH");
        assert_eq!(m.grids[1].base_channel, 1);
        assert_eq!(m.grids[1].columns, vec![5, 6, 7]);
        // Existing notes survive non-destructive attach and show as steps.
        assert_eq!(m.patterns[0].get(5, 1, m.channels).note, 55);
        assert_eq!(m.patterns[0].get(0, 2, m.channels).note, 56);
        assert!(loomtrak::grid::read_step(m, 1, 0, 0, 0, 5));
        assert_eq!(loomtrak::grid::read_step_data(m, 1, 0, 0, 0, 5).note, 55);
        assert!(loomtrak::grid::read_step(m, 1, 0, 1, 0, 0));
        // Each GRID instrument owns a collapsible channel group for its span.
        assert_eq!(m.channel_groups.len(), 2);
        assert!(m
            .channel_groups
            .iter()
            .any(|g| g.name == "DRUMS" && g.start == 8 && g.count == 4));
        assert!(m
            .channel_groups
            .iter()
            .any(|g| g.name == "SYNTH" && g.start == 1 && g.count == 3));
    }
    // Left/Right cross between GRID instruments in channel order at edges
    // (SYNTH CH02-04 -> DRUMS CH09-12), and Tab steps through them.
    // Sorted by channel: SYNTH (base 1) is before DRUMS (base 8).
    app.grid_index = 0; // DRUMS (last in channel order)
    app.grid_col = 3; // last DRUMS column
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(app.grid_index, 0, "DRUMS is last in channel order");
    assert_eq!(app.grid_col, 3);
    app.grid_col = 0;
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(app.grid_index, 1);
    assert_eq!(app.grid_col, 2);
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(app.grid_index, 0);
    assert_eq!(app.grid_col, 0);
    app.handle_keys(&[Key::Tab], false, false);
    assert_eq!(app.grid_index, 0, "DRUMS is the last GRID in channel order");
    app.handle_keys(&[Key::Tab], true, false);
    assert_eq!(app.grid_index, 1);
    app.handle_keys(&[Key::Tab], false, false);
    assert_eq!(app.grid_index, 0);

    // GRID page preview filters only the active GRID instrument's channels.
    app.grid_index = 0;
    assert!(click_spot(&mut app, Action::PlaySong));
    {
        let eng = app.lock();
        assert!(eng.preview_grid_only);
        assert_eq!(eng.preview_grid_channels, Some((8, 12)));
    }
    app.execute_action(Action::Stop);
    app.grid_index = 1;
    assert!(click_spot(&mut app, Action::PlaySong));
    {
        let eng = app.lock();
        assert!(eng.preview_grid_only);
        assert_eq!(eng.preview_grid_channels, Some((1, 4)));
    }
    app.execute_action(Action::Stop);

    // Rendering exposes prev/next/setup controls and the active grid's cells.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridPrev));
    assert!(spots.iter().any(|h| h.action == Action::GridNext));
    assert!(spots.iter().any(|h| h.action == Action::GridSetupOpen));
    assert!(spots.iter().any(|h| h.action == Action::GridStep(0, 0)));

    // Detaching all columns of one GRID removes only that instrument; both
    // its channel data and the other GRID remain.
    app.grid_index = 1;
    for _ in 0..3 {
        assert!(click_spot(&mut app, Action::GridColumnRemove));
    }
    {
        let eng = app.lock();
        assert_eq!(eng.module.grids.len(), 1);
        assert_eq!(eng.module.grids[0].name, "DRUMS");
        assert_eq!(eng.module.channels, before_channels);
        assert_eq!(
            eng.module.patterns[0].get(5, 1, eng.module.channels).note,
            55
        );
        // Detaching the removed GRID instrument also drops its owned group;
        // the remaining GRID's group stays.
        assert_eq!(eng.module.channel_groups.len(), 1);
        assert_eq!(eng.module.channel_groups[0].name, "DRUMS");
    }
}

#[test]
fn grid_delete_key_clears_step_or_selected_block_not_column() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    let cols_before = app.lock().module.grids[0].columns.len();
    let ch0 = app.lock().module.grids[0].channel_for_column(0);

    // Enter/click adds a note, Delete clears the cursor step and keeps columns.
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        assert_eq!(
            eng.module.patterns[0].get(0, ch0, eng.module.channels).note,
            49
        );
    }
    app.grid_col = 0;
    app.grid_row = 0;
    app.grid_sel = None;
    app.handle_keys(&[Key::Delete], false, false);
    {
        let eng = app.lock();
        assert_eq!(
            eng.module.patterns[0].get(0, ch0, eng.module.channels).note,
            0
        );
        assert_eq!(eng.module.grids[0].columns.len(), cols_before);
    }
    assert!(app.status_message().unwrap_or("").contains("cleared"));
    // Undo brings the step back.
    app.do_undo();
    {
        let eng = app.lock();
        assert_eq!(
            eng.module.patterns[0].get(0, ch0, eng.module.channels).note,
            49
        );
    }

    // Backspace clears every lit step inside a selected block as one undo.
    assert!(click_spot(&mut app, Action::GridStep(0, 2)));
    assert!(click_spot(&mut app, Action::GridStep(1, 2)));
    app.grid_col = 0;
    app.grid_row = 2;
    app.grid_sel = Some(GridSelection {
        anchor_col: 0,
        anchor_row: 2,
        col: 1,
        row: 2,
    });
    app.handle_keys(&[Key::Backspace], false, false);
    {
        let eng = app.lock();
        // Row 0 is outside the selected block and stays lit.
        assert_eq!(
            eng.module.patterns[0].get(0, ch0, eng.module.channels).note,
            49
        );
        assert_eq!(
            eng.module.patterns[0].get(2, ch0, eng.module.channels).note,
            0
        );
        let ch1 = eng.module.grids[0].channel_for_column(1);
        assert_eq!(
            eng.module.patterns[0].get(2, ch1, eng.module.channels).note,
            0
        );
        assert_eq!(eng.module.grids[0].columns.len(), cols_before);
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Cleared 2 GRID steps in selection"));
    app.do_undo();
    {
        let eng = app.lock();
        assert_eq!(
            eng.module.patterns[0].get(0, ch0, eng.module.channels).note,
            49
        );
        assert_eq!(
            eng.module.patterns[0].get(2, ch0, eng.module.channels).note,
            49
        );
    }
}

#[test]
fn grid_paint_velocity_stepper_and_ctrl_wheel() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    assert_eq!(app.grid_paint_velocity, 8);
    let ch0 = app.lock().module.grids[0].channel_for_column(0);
    let ch1 = app.lock().module.grids[0].channel_for_column(1);

    // On an empty step the stepper adjusts paint velocity for new notes and
    // clamps to 1..=8.
    for _ in 0..10 {
        app.execute_action(Action::GridPaintVelocityStep(-1));
    }
    assert_eq!(app.grid_paint_velocity, 1);
    for _ in 0..10 {
        app.execute_action(Action::GridPaintVelocityStep(1));
    }
    assert_eq!(app.grid_paint_velocity, 8);
    app.execute_action(Action::GridPaintVelocityStep(-1));
    app.execute_action(Action::GridPaintVelocityStep(-1));
    assert_eq!(app.grid_paint_velocity, 6);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("paint velocity 6/8"));
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
        assert_eq!(
            loomtrak::grid::read_step_velocity(&eng.module, 0, 0, 0, 0, 0),
            Some(6)
        );
    }

    // New notes from piano keys and other columns also use the paint velocity.
    app.grid_col = 0;
    app.grid_row = 1;
    app.grid_sel = None;
    app.handle_keys(&[Key::Z], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(1, ch0, eng.module.channels);
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
    }
    assert!(click_spot(&mut app, Action::GridStep(1, 2)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(2, ch1, eng.module.channels);
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
    }

    // Ctrl+wheel over a GRID cell nudges that step's velocity up/down.
    let (x, y) = grid_cell_center(&app, 0, 0);
    app.mouse_ctrl = true;
    app.handle_mouse(x, y, false, false, Some((0.0, 1.0)));
    assert_eq!(
        loomtrak::grid::read_step_velocity(&app.lock().module, 0, 0, 0, 0, 0),
        Some(7)
    );
    app.handle_mouse(x, y, false, false, Some((0.0, -1.0)));
    assert_eq!(
        loomtrak::grid::read_step_velocity(&app.lock().module, 0, 0, 0, 0, 0),
        Some(6)
    );
    app.mouse_ctrl = false;

    // With the cursor on the lit step, the same V stepper changes that note's
    // velocity and leaves the paint velocity untouched.
    app.execute_action(Action::GridPaintVelocityStep(1));
    assert_eq!(
        loomtrak::grid::read_step_velocity(&app.lock().module, 0, 0, 0, 0, 0),
        Some(7)
    );
    assert_eq!(app.grid_paint_velocity, 6);
    app.execute_action(Action::GridPaintVelocityStep(-1));
    assert_eq!(
        loomtrak::grid::read_step_velocity(&app.lock().module, 0, 0, 0, 0, 0),
        Some(6)
    );

    // Moving to an empty step: stepping back to 8 restores full velocity
    // (implicit, no volume column) for newly placed notes.
    app.grid_col = 0;
    app.grid_row = 3;
    app.grid_sel = None;
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        3
    ));
    app.execute_action(Action::GridPaintVelocityStep(1));
    app.execute_action(Action::GridPaintVelocityStep(1));
    assert_eq!(app.grid_paint_velocity, 8);
    assert!(click_spot(&mut app, Action::GridStep(0, 3)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(3, ch0, eng.module.channels);
        assert!(!cell.is_empty());
        assert_eq!(cell.volume, 0);
    }
}

#[test]
fn grid_play_previews_only_grid_channels_and_loops_the_current_page() {
    let mut m = Module::new(4);
    for (idx, name, value) in [(0usize, "A", 0.4f32), (1, "B", 0.6)] {
        let mut smp = Sample::default();
        smp.name = name.into();
        smp.data = vec![value; 4410].into();
        smp.volume = 64;
        m.instruments[idx].name = name.into();
        m.instruments[idx].samples.push(smp);
        m.instruments[idx].sample_map = [0; 96];
    }
    m.instrument_groups = vec![InstrumentGroup {
        name: "KIT".into(),
        start: 0,
        count: 2,
        collapsed: false,
    }];
    // A non-grid channel note that normal song/pattern playback would sound.
    m.patterns[0].set(
        0,
        0,
        4,
        Cell {
            note: 49,
            instrument: 1,
            ..Cell::default()
        },
    );
    let mut app = make_app(m);
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    // Step 1 of the Kick column plays instrument 1 on appended channel 5 (idx 4).
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(click_spot(&mut app, Action::PlaySong));
    {
        let mut eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert!(eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((0, 16)));
        assert_eq!(eng.pattern_index, 0);
        let mut buf = vec![0.0f32; 2048 * 2];
        eng.render(&mut buf);
        assert!(
            eng.vu_l[4] > 0.01,
            "grid channel should be audible: {}",
            eng.vu_l[4]
        );
        assert_eq!(
            eng.vu_l[0], 0.0,
            "non-grid channel must be silent in GRID preview"
        );
        // After more than one page's worth of frames the loop stays within 0..16.
        let mut long = vec![0.0f32; 100_000 * 2];
        eng.render(&mut long);
        assert!(eng.playing);
        assert!(
            eng.row < 16,
            "GRID preview escaped page loop: row {}",
            eng.row
        );
        assert!(eng.preview_grid_only);
    }
    app.execute_action(Action::Stop);
    {
        let eng = app.lock();
        assert!(!eng.playing);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.loop_rows, None);
    }

    // Page 2 preview loops rows 16..31.
    app.grid_page = 1;
    app.execute_action(Action::PlaySong);
    {
        let eng = app.lock();
        assert_eq!(eng.loop_rows, Some((16, 32)));
        assert_eq!(eng.row, 16);
        assert!(eng.preview_grid_only);
    }
    app.execute_action(Action::Stop);
    // F6/PTN (and the GRID PLAY PAT button) plays the whole pattern with all
    // channels including GRID (no channel filter, no row loop).
    app.execute_action(Action::PlayPattern);
    {
        let mut eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.preview_channels, None);
        assert_eq!(eng.loop_rows, None);
        assert_eq!(eng.pattern_index, 0);
        let mut buf = vec![0.0f32; 2048 * 2];
        eng.render(&mut buf);
        assert!(
            eng.vu_l[0] > 0.01,
            "full pattern preview should include non-GRID channels: {}",
            eng.vu_l[0]
        );
    }
    let (_, grid_spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(grid_spots.iter().any(|h| h.action == Action::PlayPattern));
    // Normal playback from Pattern is unfiltered song mode again.
    app.execute_action(Action::Tab(Screen::Pattern));
    app.execute_action(Action::PlaySong);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Song);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.loop_rows, None);
    }
    app.execute_action(Action::Stop);

    // Pattern selection preview: rows 0..=1, CH01 only, looped; right-click in
    // the pattern grid plays the current block.
    {
        let mut eng = app.lock();
        let chs = eng.module.channels;
        eng.module.patterns[0].set(
            0,
            1,
            chs,
            Cell {
                note: 49,
                instrument: 2,
                ..Cell::default()
            },
        );
        eng.module.patterns[0].set(
            1,
            0,
            chs,
            Cell {
                note: 49,
                instrument: 1,
                ..Cell::default()
            },
        );
    }
    app.pattern_sel = Some(PatternSelection {
        anchor_row: 0,
        anchor_ch: 0,
        row: 1,
        ch: 0,
    });
    let rx = PAT_GUTTER + 5;
    let ry = PAT_ROWS_Y + 5;
    app.handle_mouse_right(rx, ry, true);
    app.handle_mouse_right(rx, ry, false);
    assert!(
        app.pattern_sel_loop,
        "right-click selection preview must auto-arm the Loop? checkbox"
    );
    {
        let mut eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.mode, loomtrak::engine::PlayMode::Pattern);
        assert!(!eng.preview_grid_only);
        assert_eq!(eng.preview_channels, Some((0, 1)));
        assert_eq!(eng.loop_rows, Some((0, 2)));
        assert_eq!(eng.pattern_index, 0);
        assert_eq!(eng.row, 0);
        let mut buf = vec![0.0f32; 2048 * 2];
        eng.render(&mut buf);
        assert!(
            eng.vu_l[0] > 0.01,
            "selected channel should be audible: {}",
            eng.vu_l[0]
        );
        assert_eq!(
            eng.vu_l[1], 0.0,
            "unselected channel must be silent in selection preview"
        );
        let mut long = vec![0.0f32; 100_000 * 2];
        eng.render(&mut long);
        assert!(eng.playing);
        assert!(
            eng.row < 2,
            "selection preview escaped row loop: row {}",
            eng.row
        );
    }
    app.execute_action(Action::Stop);
    assert!(
        app.pattern_sel_loop,
        "Loop? stays armed after stopping the selection preview"
    );
    {
        let eng = app.lock();
        assert!(!eng.playing);
        assert_eq!(eng.preview_channels, None);
        assert_eq!(eng.loop_rows, None);
    }
    // Toolbar PLAY SEL button restarts the same selection preview (and keeps
    // Loop? armed even if it was unchecked).
    app.pattern_sel_loop = false;
    assert!(click_spot(&mut app, Action::PlaySelection));
    assert!(app.pattern_sel_loop);
    {
        let eng = app.lock();
        assert!(eng.playing);
        assert_eq!(eng.preview_channels, Some((0, 1)));
        assert_eq!(eng.loop_rows, Some((0, 2)));
    }
    app.execute_action(Action::Stop);
    // Right-click with no selection gives a hint instead of playing.
    app.pattern_sel = None;
    app.handle_mouse_right(rx, ry, true);
    app.handle_mouse_right(rx, ry, false);
    assert!(!app.lock().playing);
    assert!(!app.pattern_sel_loop);
    assert!(app.status_message().unwrap_or("").contains("Drag-select"));
}

#[test]
fn grid_setup_audio_cards_hotkeys_and_slice_selected_build_grid() {
    let mut m = Module::new(4);
    m.channels = 2;
    m.orders = vec![0];
    m.patterns[0] = Pattern::new(64, 2);
    m.instruments[0].name = "Recording".into();
    m.instruments[0].sample_map = [0; 96];
    let mut data = vec![0.0f32; 6000];
    for start in [500usize, 2000, 3500] {
        for i in start..start + 220 {
            data[i] = 0.5;
        }
    }
    m.instruments[0].samples.push(Sample {
        name: "Recording".into(),
        data: data.into(),
        volume: 64,
        bits: 16,
        ..Sample::default()
    });
    m.instrument_groups.push(InstrumentGroup {
        name: "Recording SLC".into(),
        start: 1,
        count: 2,
        collapsed: false,
    });
    let mut app = make_app(m);
    app.screen = Screen::Grid;
    app.grid_setup_mode = true;
    app.selected_instrument = 1;
    app.selected_sample = 0;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for action in [
        Action::GridRecordAudio,
        Action::GridSliceSelected,
        Action::GridCreateGroup(0),
        Action::GridCreateKit(0),
        Action::GridCreateLoom3Acid,
        Action::GridTargetPrev,
        Action::GridTargetNext,
        Action::GridTargetAuto,
    ] {
        assert!(
            spots.iter().any(|h| h.action == action),
            "missing GRID setup action {action:?}"
        );
    }

    // Clicking SLICE SAMPLE -> GRID opens the Slice planner over setup with
    // the chosen target channel and Group + GRID defaults.
    app.grid_target_channel = Some(3);
    assert!(click_spot(&mut app, Action::GridSliceSelected));
    assert_eq!(app.screen, Screen::Grid);
    assert!(app.grid_setup_mode);
    match app.dialog.as_ref() {
        Some(Dialog::SampleSlice(st)) => {
            assert_eq!((st.slot, st.sample), (0, 0));
            assert_eq!(st.destination, SliceDestinationUi::InstrumentGroup);
            assert!(st.create_grid);
            assert_eq!(st.grid_base_channel, Some(3));
            assert!(st.valid, "{}", st.message);
            assert!(st.message.contains("CH04-CH06"), "{}", st.message);
        }
        other => panic!("expected Slice dialog, got {other:?}"),
    }
    // Esc cancels Slice and returns to GRID setup.
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.screen, Screen::Grid);
    assert!(app.grid_setup_mode);
    assert!(app.lock().module.grids.is_empty());

    // S hotkey reopens with auto append; Enter applies and lands in the new
    // GRID editor with three columns (three detected pulses).
    app.grid_target_channel = None;
    app.handle_keys(&[Key::S], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::SampleSlice(st))
            if st.destination == SliceDestinationUi::InstrumentGroup
                && st.create_grid
                && st.grid_base_channel.is_none()
                && st.valid
    ));
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.screen, Screen::Grid);
    assert!(!app.grid_setup_mode);
    {
        let eng = app.lock();
        assert_eq!(eng.module.grids.len(), 1);
        let grid = &eng.module.grids[0];
        assert_eq!(grid.name, "Recording SLC 2");
        assert_eq!(grid.base_channel, 2);
        assert_eq!(grid.columns.len(), 3);
    }

    // R hotkey opens Record Audio in GRID mode (locked new-instrument + Slice
    // After); Esc clears the intent.
    app.execute_action(Action::GridSetupOpen);
    assert!(app.grid_setup_mode);
    app.handle_keys(&[Key::R], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::AudioRecord(st)) if st.target_new && st.slice_after
    ));
    assert!(app.grid_record_intent);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert!(!app.grid_record_intent);

    // S with no audio sample selected gives guidance instead of opening.
    app.execute_action(Action::GridSetupOpen);
    app.selected_instrument = 100;
    app.selected_sample = 0;
    app.handle_keys(&[Key::S], false, false);
    assert!(app.dialog.is_none());
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Select an audio sample"));

    // A hotkey creates the Loom3 acid GRID from setup.
    app.handle_keys(&[Key::A], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.screen, Screen::Grid);
    assert!(!app.grid_setup_mode);
    {
        let eng = app.lock();
        assert_eq!(eng.module.grids.len(), 2);
        let acid = &eng.module.grids[1];
        assert_eq!(acid.columns.len(), 1);
        assert!(acid.name.to_ascii_uppercase().contains("LOOM3"));
    }
}

#[test]
fn grid_setup_sid_kit_cards_create_live_sid_grids() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Grid;
    app.grid_setup_mode = true;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for ki in 0..loomtrak::grid::SID_KITS.len() {
        assert!(
            spots
                .iter()
                .any(|h| h.action == Action::GridCreateSidKit(ki)),
            "missing SID kit card {ki}"
        );
    }
    assert!(spots.iter().any(|h| h.action == Action::GridSidCustom));

    // Clicking CHIP CLASSIC creates live SID instruments, a sidebar group and
    // a GRID with per-column root notes + default C MINOR scale lock.
    assert!(click_spot(&mut app, Action::GridCreateSidKit(0)));
    assert!(!app.grid_setup_mode);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.grids.len(), 1);
        let grid = &m.grids[0];
        assert_eq!(grid.name, "CHIP CLASSIC");
        assert_eq!((grid.base_channel, grid.columns.len()), (4, 5));
        assert_eq!(grid.columns, vec![1, 2, 3, 4, 5]);
        assert_eq!(m.channels, 9);
        assert_eq!(m.scale_name(), "MINOR");
        assert!(m.scale_lock);
        assert_eq!((grid.scale_root_pc(), grid.scale_idx()), (0, 1));
        let roots: Vec<u8> = (0..5).map(|c| grid.root_note(c)).collect();
        assert_eq!(roots, vec![37, 49, 61, 61, 61]);
        let names: Vec<String> = m.instruments[0..5].iter().map(|i| i.name.clone()).collect();
        assert_eq!(
            names,
            ["SID Bass", "SID Lead", "SID Arp", "SID Snare", "SID Hi-Hat"]
        );
        let group = &m.instrument_groups[0];
        assert_eq!(
            (group.name.as_str(), group.start, group.count),
            ("CHIP CLASSIC", 0, 5)
        );
        for ins in &m.instruments[0..5] {
            let sample = &ins.samples[0];
            assert!(!sample.data.is_empty(), "preview sample for live SID patch");
            let generator = sample.generator.as_deref().expect("SID generator recipe");
            assert_eq!(generator.model, loomtrak::synth::SoundModel::Sid);
        }
    }
    // One undo restores the pre-kit module (instruments, group, grid, scale).
    app.handle_keys(&[Key::Z], false, true);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert!(m.grids.is_empty());
        assert!(m.instrument_groups.is_empty());
        assert_eq!(m.channels, 4);
        assert_eq!(m.scale_name(), "CHROMATIC");
        assert!(!m.scale_lock);
    }

    // CHIP MELODIC creates 6 columns with its own root notes.
    assert!(click_spot(&mut app, Action::GridCreateSidKit(2)));
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.grids.len(), 1);
        let grid = &m.grids[0];
        assert_eq!(grid.name, "CHIP MELODIC");
        assert_eq!(grid.columns.len(), 6);
        assert_eq!(m.channels, 10);
        let roots: Vec<u8> = (0..6).map(|c| grid.root_note(c)).collect();
        assert_eq!(roots, vec![37, 61, 49, 61, 49, 61]);
        let names: Vec<String> = m.instruments[0..6].iter().map(|i| i.name.clone()).collect();
        assert_eq!(
            names,
            [
                "SID Pulse Bass",
                "SID Pluck",
                "SID Lead",
                "SID Bell",
                "SID Pad",
                "SID Chip Hit"
            ]
        );
    }
}

#[test]
fn grid_setup_loom3_preset_cards_and_picker_create_grids() {
    use loomtrak::preset_store::{self, UserPreset};
    use loomtrak::synth::{preset_params, presets_for_model, SoundModel};
    let mut app = make_app(Module::new(4));
    app.acid_presets.clear();
    app.screen = Screen::Grid;
    app.grid_setup_mode = true;
    let entries = presets_for_model(SoundModel::Acid);
    assert_eq!(entries.len(), 10);

    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    // Every built-in LOOM3 preset is directly clickable on the setup screen,
    // alongside the drums/SID kits and the full preset-list button.
    for &idx in &entries {
        assert!(
            spots
                .iter()
                .any(|h| h.action == Action::GridCreateLoom3Preset(idx)),
            "missing LOOM3 preset card {idx}"
        );
    }
    assert!(spots.iter().any(|h| h.action == Action::GridLoom3Presets));
    assert!(spots
        .iter()
        .any(|h| h.action == Action::GridCreateLoom3Acid));
    assert!(spots.iter().any(|h| h.action == Action::GridSidCustom));
    for ki in 0..loomtrak::grid::SID_KITS.len() {
        assert!(spots
            .iter()
            .any(|h| h.action == Action::GridCreateSidKit(ki)));
    }
    for ki in 0..loomtrak::drumsynth::KITS.len() {
        assert!(spots.iter().any(|h| h.action == Action::GridCreateKit(ki)));
    }
    let scream_idx = entries
        .iter()
        .copied()
        .find(|&i| loomtrak::synth::preset_info(i).name == "Loom3 Scream")
        .unwrap();
    assert!(app
        .hotspot_hint(&Action::GridCreateLoom3Preset(scream_idx))
        .unwrap_or_default()
        .contains("Loom3 Scream - screaming"));

    // Clicking a preset card creates a 1-channel LOOM3 GRID named after the
    // preset, selects it, opens the horizontal ACID view and is one undo step.
    assert!(click_spot(
        &mut app,
        Action::GridCreateLoom3Preset(scream_idx)
    ));
    assert!(!app.grid_setup_mode);
    let gi = app.grid_index;
    {
        let eng = app.lock();
        let grid = &eng.module.grids[gi];
        assert_eq!(grid.name, "LOOM3 SCREAM");
        assert_eq!(grid.columns.len(), 1);
        assert!(loomtrak::grid::grid_is_acid(&eng.module, grid));
        let ins = grid.columns[0];
        let (_, patch) = loomtrak::grid::acid_instrument_patch(&eng.module, ins).unwrap();
        assert_eq!(patch, preset_params(scream_idx).acid);
        let inst = eng.module.instrument(ins).unwrap();
        assert_eq!(inst.samples[0].name, "Loom3 Scream");
        assert_eq!(eng.module.channels, 5);
    }
    assert!(app.grid_acid_view_active(&app.lock().module));
    assert!(app.status_message().unwrap_or("").contains("Loom3 Scream"));
    app.do_undo();
    assert!(app.lock().module.grids.is_empty());
    assert!(app.lock().module.instruments[0].samples.is_empty());

    // ALL PRESETS [L] opens the full picker (built-in + custom user presets)
    // in NewGrid mode; choosing a custom preset creates its GRID.
    let mut custom_params = loomtrak::synth::SoundParams::defaults(SoundModel::Acid);
    custom_params.acid.cutoff = 13;
    custom_params.acid.resonance = 81;
    app.acid_presets = vec![UserPreset {
        name: "My Acid".into(),
        params: custom_params.clone(),
    }];
    app.execute_action(Action::GridSetupOpen);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridLoom3Presets));
    assert!(click_spot(&mut app, Action::GridLoom3Presets));
    match &app.dialog {
        Some(Dialog::GridAcidPreset(st)) => {
            assert_eq!(st.target, loomtrak::ui::app::AcidPresetTarget::NewGrid);
            assert_eq!(st.entries.len(), entries.len() + 1);
        }
        other => panic!("expected LOOM3 new-grid picker, got {other:?}"),
    }
    let custom_id = preset_store::CUSTOM_PRESET_BASE;
    assert!(click_spot(&mut app, Action::GridAcidPresetApply(custom_id)));
    assert!(app.dialog.is_none());
    assert!(!app.grid_setup_mode);
    {
        let eng = app.lock();
        let grid = eng.module.grids.last().expect("custom preset grid");
        assert_eq!(grid.name, "LOOM3 MY ACID");
        let ins = grid.columns[0];
        let (_, patch) = loomtrak::grid::acid_instrument_patch(&eng.module, ins).unwrap();
        assert_eq!(patch, custom_params.acid);
    }
    assert!(app.status_message().unwrap_or("").contains("My Acid"));
    app.do_undo();
    assert!(app.lock().module.grids.is_empty());

    // The L hotkey opens the preset picker from setup and Enter applies the
    // highlighted built-in preset.
    app.execute_action(Action::GridSetupOpen);
    app.handle_keys(&[Key::L], false, false);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::GridAcidPreset(st))
            if st.target == loomtrak::ui::app::AcidPresetTarget::NewGrid
    ));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    app.handle_keys(&[Key::L], false, false);
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.lock().module.grids.len(), 1);
    assert_eq!(app.lock().module.grids[0].name, "LOOM3 CLASSIC");
}

#[test]
fn grid_sid_custom_picker_marks_preview_limits_and_builds() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Grid;
    app.grid_setup_mode = true;
    let list = loomtrak::grid::sid_preset_indices();
    assert_eq!(list.len(), 24);
    // C opens the custom picker with CHIP CLASSIC presets marked and previews
    // the highlighted preset.
    app.handle_keys(&[Key::C], false, false);
    match app.dialog.as_ref() {
        Some(Dialog::GridSidPicker(st)) => {
            assert_eq!(st.selected, 0);
            let marked: Vec<String> = list
                .iter()
                .filter(|pi| st.marked.contains(pi))
                .map(|pi| loomtrak::synth::preset_info(*pi).name.to_string())
                .collect();
            assert_eq!(
                marked,
                ["SID Bass", "SID Lead", "SID Arp", "SID Snare", "SID Hi-Hat"]
            );
        }
        other => panic!("expected SID picker, got {other:?}"),
    }
    assert!(app.lock().sid_preview_active());
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert_eq!(
        spots
            .iter()
            .filter(|h| matches!(h.action, Action::GridSidToggle(_)))
            .count(),
        24
    );
    for action in [
        Action::GridSidClear,
        Action::GridSidDefault,
        Action::GridSidConfirm,
        Action::GridSidCancel,
    ] {
        assert!(
            spots.iter().any(|h| h.action == action),
            "missing picker action {action:?}"
        );
    }

    // Left/Right jump between the two preset columns; Down moves the
    // selection and previews; Space unmarks the selected preset.
    app.handle_keys(&[Key::Right], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::GridSidPicker(st)) if st.selected == 12
    ));
    app.handle_keys(&[Key::Left], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::GridSidPicker(st)) if st.selected == 0
    ));
    app.handle_keys(&[Key::Down], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::GridSidPicker(st)) if st.selected == 1
    ));
    app.handle_keys(&[Key::Space], false, false);
    match app.dialog.as_ref() {
        Some(Dialog::GridSidPicker(st)) => {
            assert_eq!(st.marked.len(), 4);
            assert!(!st.marked.contains(&list[1]));
        }
        other => panic!("expected SID picker, got {other:?}"),
    }
    // Clicking a row marks it, selects it and previews it.
    let bell = list
        .iter()
        .copied()
        .find(|&pi| loomtrak::synth::preset_info(pi).name == "SID Bell")
        .unwrap();
    assert!(click_spot(&mut app, Action::GridSidToggle(bell)));
    let bell_pos = list.iter().position(|&pi| pi == bell).unwrap();
    match app.dialog.as_ref() {
        Some(Dialog::GridSidPicker(st)) => {
            assert!(st.marked.contains(&bell));
            assert_eq!(st.selected, bell_pos);
        }
        other => panic!("expected SID picker, got {other:?}"),
    }
    assert!(app.lock().sid_preview_active());

    // Clear + Enter refuses fewer than 2 marks without closing the dialog.
    app.handle_keys(&[Key::C], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::GridSidPicker(st)) if st.marked.is_empty()
    ));
    app.handle_keys(&[Key::Enter], false, false);
    match app.dialog.as_ref() {
        Some(Dialog::GridSidPicker(st)) => {
            assert!(st.message.contains("Mark at least 2"), "{}", st.message);
            assert!(st.marked.is_empty());
        }
        other => panic!("expected SID picker, got {other:?}"),
    }

    // The 16-column ceiling is enforced while marking.
    for &pi in list.iter().take(16) {
        app.execute_action(Action::GridSidToggle(pi));
    }
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::GridSidPicker(st)) if st.marked.len() == 16
    ));
    app.execute_action(Action::GridSidToggle(list[16]));
    match app.dialog.as_ref() {
        Some(Dialog::GridSidPicker(st)) => {
            assert_eq!(st.marked.len(), 16);
            assert!(st.message.contains("maximum"), "{}", st.message);
        }
        other => panic!("expected SID picker, got {other:?}"),
    }

    // Default restores CHIP CLASSIC; unmark SID Bass and build 4 live SID
    // columns into a Group + GRID named SID KIT.
    app.handle_keys(&[Key::D], false, false);
    app.handle_keys(&[Key::Home], false, false);
    app.handle_keys(&[Key::Space], false, false);
    assert!(matches!(
        app.dialog.as_ref(),
        Some(Dialog::GridSidPicker(st)) if st.marked.len() == 4 && !st.marked.contains(&list[0])
    ));
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert!(!app.grid_setup_mode);
    {
        let eng = app.lock();
        let m = &eng.module;
        assert_eq!(m.grids.len(), 1);
        let grid = &m.grids[0];
        assert_eq!(grid.name, "SID KIT");
        assert_eq!((grid.base_channel, grid.columns.len()), (4, 4));
        assert_eq!(m.channels, 8);
        let names: Vec<String> = m.instruments[0..4].iter().map(|i| i.name.clone()).collect();
        assert_eq!(names, ["SID Lead", "SID Arp", "SID Snare", "SID Hi-Hat"]);
        let roots: Vec<u8> = (0..4).map(|c| grid.root_note(c)).collect();
        assert_eq!(roots, vec![49, 61, 61, 61]);
        assert_eq!(m.instrument_groups[0].name, "SID KIT");
        assert_eq!(m.scale_name(), "MINOR");
        assert!(m.scale_lock);
        assert!(!eng.sid_preview_active(), "preview stops on confirm");
    }
    // One undo removes the custom SID kit.
    app.handle_keys(&[Key::Z], false, true);
    assert!(app.lock().module.grids.is_empty());
}

#[test]
fn sid_grid_palette_hover_preview_stops_and_sample_preview_toggle_works() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Grid;
    app.create_grid_from_sid_kit(0); // CHIP CLASSIC: column 3 is SID Arp (I03)
    assert!(!app.grid_setup_visible(&app.lock().module));
    // SID layer sample preview must be tracked and stoppable from Space/toggle.
    app.selected_instrument = 3;
    app.selected_sample = 0;
    app.start_sample_preview();
    {
        let eng = app.lock();
        assert!(
            eng.sid_preview_active(),
            "SID layer starts live SID preview"
        );
        assert!(eng.preview_voice_active());
    }
    assert!(
        app.sample_preview_active,
        "SID sample preview flag is tracked"
    );
    app.toggle_sample_preview();
    assert!(!app.sample_preview_active);
    assert!(!app.lock().sid_preview_active());
    assert!(!app.lock().preview_voice_active());

    // Right-click opens the GRID palette; hovering the SID Arp swatch starts a
    // live SID preview, and leaving the popup must stop it.
    let (cx, cy) = grid_cell_center(&app, 0, 0);
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    assert!(app.grid_palette_popup.is_some());
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let arp_ins = 3u8;
    let swatch = spots
        .iter()
        .find(|h| h.action == Action::GridPalette(arp_ins))
        .expect("SID Arp palette swatch");
    let (sx, sy) = (swatch.x + swatch.w / 2, swatch.y + swatch.h / 2);
    app.handle_mouse(sx, sy, false, false, None);
    assert_eq!(app.grid_palette_popup.unwrap().hover, Some(arp_ins));
    assert!(app.sample_preview_active, "SID hover preview is tracked");
    {
        let eng = app.lock();
        assert!(eng.sid_preview_active(), "hover starts the live SID voice");
        assert!(eng.preview_sample_pos(arp_ins, 0).is_none());
    }
    // Per-frame preview housekeeping must keep the SID hover preview alive.
    app.update_preview_hold(&[]);
    assert!(app.sample_preview_active);
    assert!(app.lock().sid_preview_active());

    app.handle_mouse(cx, cy, false, false, None);
    assert!(app.grid_palette_popup.unwrap().hover.is_none());
    assert!(!app.sample_preview_active);
    {
        let eng = app.lock();
        assert!(!eng.sid_preview_active(), "leaving popup stops SID preview");
        assert!(!eng.preview_voice_active());
    }

    // Hover again and close with Esc: the SID preview must stop too.
    app.handle_mouse(sx, sy, false, false, None);
    assert!(app.lock().sid_preview_active());
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.grid_palette_popup.is_none());
    assert!(!app.sample_preview_active);
    assert!(!app.lock().sid_preview_active());
    assert!(!app.lock().preview_voice_active());
}

#[test]
fn grid_palette_off_tile_paints_key_off_for_sid_notes() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Grid;
    app.create_grid_from_sid_kit(0); // CHIP CLASSIC; col0 root C-3 (37), col1 C-4 (49)
                                     // Start with a normal SID step on column 0 row 0.
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let grid = &eng.module.grids[0];
        let ch = grid.channel_for_column(0);
        let cell = eng.module.patterns[0].get(0, ch, eng.module.channels);
        assert_eq!(cell.note, 37);
        assert_eq!(cell.instrument, 1);
    }

    // Right-click opens the palette; it now includes an OFF key-off tile.
    let (cx, cy) = grid_cell_center(&app, 0, 0);
    app.handle_mouse_right(cx, cy, true);
    app.handle_mouse_right(cx, cy, false);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    let off = spots
        .iter()
        .find(|h| h.action == Action::GridPaletteOff)
        .expect("OFF key-off tile in SOUND PALETTE");
    let (ox, oy) = (off.x + off.w / 2, off.y + off.h / 2);
    // Hovering OFF does not audition a sound and explains the mode.
    app.handle_mouse(ox, oy, false, false, None);
    assert_eq!(app.grid_palette_popup.unwrap().hover, Some(0));
    assert!(!app.sample_preview_active);
    assert!(!app.lock().preview_voice_active());
    assert!(app.status_message().unwrap_or("").contains("OFF"));

    // Clicking OFF selects key-off painting and closes the popup.
    app.handle_mouse(ox, oy, true, false, None);
    app.handle_mouse(ox, oy, false, false, None);
    assert!(app.grid_palette_popup.is_none());
    assert_eq!(app.grid_paint_note, Some(NOTE_OFF));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("GRID paint OFF"));

    // Clicking the existing SID step converts it to a key-off cell.
    app.grid_last_click = None;
    app.handle_mouse(cx, cy, true, false, None);
    app.handle_mouse(cx, cy, false, false, None);
    {
        let eng = app.lock();
        let grid = &eng.module.grids[0];
        let ch = grid.channel_for_column(0);
        let cell = eng.module.patterns[0].get(0, ch, eng.module.channels);
        assert_eq!(cell.note, NOTE_OFF);
        assert_eq!(cell.instrument, 0);
        assert_eq!(cell.volume, 0);
        let data = loomtrak::grid::read_step_data(&eng.module, 0, 0, 0, 0, 0);
        assert!(data.on);
        assert_eq!(data.note, NOTE_OFF);
    }
    // Keyboard Enter paints OFF too (cursor on another step).
    app.grid_col = 2;
    app.grid_row = 1;
    app.handle_keys(&[Key::Enter], false, false);
    {
        let eng = app.lock();
        let grid = &eng.module.grids[0];
        let ch = grid.channel_for_column(2);
        let cell = eng.module.patterns[0].get(1, ch, eng.module.channels);
        assert_eq!(cell.note, NOTE_OFF);
        assert_eq!(cell.instrument, 0);
    }

    // Choosing a sound from the right-click palette leaves OFF mode again.
    assert!(pick_grid_palette(&mut app, 2));
    assert_eq!(app.grid_paint, Some(2));
    assert_eq!(app.grid_paint_note, None);
    app.grid_col = 1;
    app.grid_row = 0;
    app.grid_last_click = None;
    let (n1x, n1y) = grid_cell_center(&app, 1, 0);
    app.handle_mouse(n1x, n1y, true, false, None);
    app.handle_mouse(n1x, n1y, false, false, None);
    {
        let eng = app.lock();
        let grid = &eng.module.grids[0];
        let ch = grid.channel_for_column(1);
        let cell = eng.module.patterns[0].get(0, ch, eng.module.channels);
        assert_ne!(cell.note, NOTE_OFF);
        assert_eq!(cell.note, 49);
        assert_eq!(cell.instrument, 2);
    }
}

#[test]
fn grid_setup_target_channel_overwrite_and_selectors() {
    let mut m = build_demo_song();
    m.channel_groups = vec![ChannelGroup {
        name: "OLD".into(),
        start: 0,
        count: 8,
        collapsed: false,
    }];
    let mut arr = Arranger::identity(m.orders.len(), m.channels);
    arr.slots[0][2] = LaneRef::Off;
    m.arranger = Some(arr);
    let mark = |note, ins| Cell {
        note,
        instrument: ins,
        ..Cell::default()
    };
    m.patterns[0].set(5, 0, m.channels, mark(49, 1));
    m.patterns[0].set(0, 2, m.channels, mark(50, 2));
    m.patterns[0].set(7, 3, m.channels, mark(51, 3));
    let mut app = make_app(m);
    app.screen = Screen::Grid;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridTargetPrev));
    assert!(spots.iter().any(|h| h.action == Action::GridTargetNext));
    assert!(spots.iter().any(|h| h.action == Action::GridTargetAuto));

    // Keyboard Left/Right adjust the target start channel on setup; Home
    // resets it to auto-append.
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(app.grid_target_channel, Some(7));
    app.handle_keys(&[Key::Home], false, false);
    assert_eq!(app.grid_target_channel, None);
    assert!(click_spot(&mut app, Action::GridTargetNext));
    assert_eq!(app.grid_target_channel, Some(9));
    app.grid_target_channel = Some(3);
    assert!(click_spot(&mut app, Action::GridTargetAuto));
    assert_eq!(app.grid_target_channel, None);

    // Choose CH03 (0-based 2) by stepping back from auto append at CH09.
    for _ in 0..6 {
        assert!(click_spot(&mut app, Action::GridTargetPrev));
    }
    assert_eq!(app.grid_target_channel, Some(2));
    assert!(app.status_message().unwrap_or("").contains("CH03"));

    assert!(click_spot(&mut app, Action::GridCreateKit(0)));
    assert!(app.grid_target_channel.is_none());
    assert!(app.status_message().unwrap_or("").contains("attached"));
    {
        let eng = app.lock();
        let grid = eng.module.grids.first().expect("kit grid");
        assert_eq!(grid.name, "BOOM");
        assert_eq!(grid.base_channel, 2);
        assert_eq!(grid.columns.len(), 10);
        assert_eq!(eng.module.channels, 12);
        // Non-destructive attach: existing notes inside and outside the span
        // stay in place across every pattern.
        assert_eq!(
            eng.module.patterns[0].get(5, 0, eng.module.channels).note,
            49
        );
        assert_eq!(
            eng.module.patterns[0].get(0, 2, eng.module.channels).note,
            50
        );
        assert_eq!(
            eng.module.patterns[0].get(7, 3, eng.module.channels).note,
            51
        );
        // Existing channel groups and arranger lane overrides are untouched;
        // no BOOM channel group is invented.
        assert_eq!(eng.module.channel_groups.len(), 1);
        assert_eq!(eng.module.channel_groups[0].name, "OLD");
        assert_eq!(
            (
                eng.module.channel_groups[0].start,
                eng.module.channel_groups[0].count
            ),
            (0, 8)
        );
        assert_eq!(
            eng.module.arranger.as_ref().unwrap().slots[0][2],
            LaneRef::Off
        );
    }
    // Creation is undoable as one module snapshot.
    app.do_undo();
    {
        let eng = app.lock();
        assert!(eng.module.grids.is_empty());
        assert_eq!(eng.module.channels, 8);
        assert_eq!(eng.module.patterns[0].get(0, 2, 8).note, 50);
        assert_eq!(eng.module.channel_groups.len(), 1);
        assert_eq!(eng.module.channel_groups[0].name, "OLD");
    }
}

#[test]
fn grid_velocity_note_root_latch_and_clipboard_expression() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    let (ch0, ins0) = {
        let eng = app.lock();
        let grid = eng.module.grids.first().unwrap();
        (grid.channel_for_column(0), grid.columns[0])
    };
    // Velocity: toggle step on then lower its level with '-' (2 -> 6/8).
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    app.handle_keys(&[Key::Minus, Key::Minus], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(
            loomtrak::grid::read_step_velocity(&eng.module, 0, 0, 0, 0, 0),
            Some(6)
        );
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
        assert_eq!(cell.instrument, ins0);
        assert_eq!(cell.note, loomtrak::grid::GRID_NOTE);
    }
    assert!(app.status_message().unwrap_or("").contains("velocity 6/8"));
    // A further press at no change / off cell gives helpful status.
    app.grid_col = 2;
    app.grid_row = 3;
    app.handle_keys(&[Key::Minus], false, false);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Turn a step on first"));

    // Piano note entry writes a real note into the cursor step while keeping
    // the step's velocity; Q at octave 4 is C-5 (note 61).
    app.grid_col = 0;
    app.grid_row = 0;
    app.handle_keys(&[Key::Q], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(0, ch0, eng.module.channels);
        assert_eq!(cell.note, 61);
        assert_eq!(cell.volume, loomtrak::grid::velocity_byte(6));
        assert_eq!(cell.instrument, ins0);
    }
    assert!(app.status_message().unwrap_or("").contains("C-5"));
    // '['/' ]' change the note-entry octave.
    app.handle_keys(&[Key::LeftBracket], false, false);
    assert_eq!(app.octave, 3);
    app.handle_keys(&[Key::RightBracket], false, false);
    assert_eq!(app.octave, 4);

    // ROOT latch: click ROOT, lower octave, press Z -> C-3 (note 37) becomes
    // column 1's root; existing hits keep their note and new clicks use it.
    assert!(click_spot(&mut app, Action::GridColumnRoot));
    assert!(app.grid_note_latch);
    app.handle_keys(&[Key::LeftBracket, Key::Z], false, false);
    assert!(!app.grid_note_latch);
    assert_eq!(app.octave, 3);
    {
        let eng = app.lock();
        assert_eq!(eng.module.grids.first().unwrap().root_note(0), 37);
        assert_eq!(
            eng.module.patterns[0].get(0, ch0, eng.module.channels).note,
            61
        );
    }
    app.handle_keys(&[Key::RightBracket], false, false);
    assert_eq!(app.octave, 4);
    assert!(click_spot(&mut app, Action::GridStep(0, 1)));
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(1, ch0, eng.module.channels);
        assert_eq!(cell.note, 37);
        assert_eq!(eng.module.grids.first().unwrap().root_note(0), 37);
    }

    // Copy the 1-col x 2-step block and paste it into column 2: source note,
    // instrument (paint color) and velocity travel with the beat.
    app.grid_sel = Some(GridSelection {
        anchor_col: 0,
        anchor_row: 0,
        col: 0,
        row: 1,
    });
    app.handle_keys(&[Key::C], false, true);
    app.grid_col = 1;
    app.grid_row = 0;
    app.handle_keys(&[Key::V], false, true);
    {
        let eng = app.lock();
        let m = &eng.module;
        let c0 = m.patterns[0].get(0, ch0 + 1, m.channels);
        assert_eq!(c0.note, 61);
        assert_eq!(c0.instrument, ins0);
        assert_eq!(c0.volume, loomtrak::grid::velocity_byte(6));
        let c1 = m.patterns[0].get(1, ch0 + 1, m.channels);
        assert_eq!(c1.note, 37);
        assert_eq!(c1.instrument, ins0);
        assert_eq!(
            loomtrak::grid::read_step_velocity(m, 0, 0, 1, 0, 1),
            Some(8)
        );
    }
    // Selection now spans the pasted block: '-' lowers both lit steps at once.
    app.handle_keys(&[Key::Minus], false, false);
    {
        let eng = app.lock();
        assert_eq!(
            loomtrak::grid::read_step_velocity(&eng.module, 0, 0, 1, 0, 0),
            Some(5)
        );
        assert_eq!(
            loomtrak::grid::read_step_velocity(&eng.module, 0, 0, 1, 0, 1),
            Some(7)
        );
    }
    // One undo restores both velocity bytes from the bulk adjustment.
    app.do_undo();
    {
        let eng = app.lock();
        assert_eq!(
            loomtrak::grid::read_step_velocity(&eng.module, 0, 0, 1, 0, 0),
            Some(6)
        );
        assert_eq!(
            loomtrak::grid::read_step_velocity(&eng.module, 0, 0, 1, 0, 1),
            Some(8)
        );
    }
}

#[test]
fn grid_generator_dialog_euclid_and_random_tools() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    // Select the whole page (4 columns x 16 steps) and open the generator.
    app.handle_keys(&[Key::A], false, true);
    app.handle_keys(&[Key::E], false, true);
    match app.dialog.as_ref() {
        Some(Dialog::GridGen(st)) => {
            assert_eq!((st.col0, st.col1, st.step0, st.step1), (0, 3, 0, 15));
            assert_eq!(st.mode, GridGenMode::Euclid);
            assert_eq!((st.pulses, st.cycle, st.rotate), (4, 16, 0));
        }
        other => panic!("expected GRID generator dialog, got {other:?}"),
    }
    // Modal renders clickable field arrows, Apply and Cancel.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::GridGenAdjust(0, 1)));
    assert!(spots.iter().any(|h| h.action == Action::GridGenApply));
    assert!(spots.iter().any(|h| h.action == Action::GridGenCancel));

    // Move to ROTATE, shift it +1, then apply: hits land at 1,5,9,13.
    app.handle_keys(&[Key::Down, Key::Down, Key::Down, Key::Right], false, false);
    match app.dialog.as_ref() {
        Some(Dialog::GridGen(st)) => assert_eq!(st.rotate, 1),
        _ => panic!("generator dialog closed unexpectedly"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    for col in 0..4 {
        for step in 0..16 {
            let on = loomtrak::grid::read_step_data(&app.lock().module, 0, 0, col, 0, step).on;
            assert_eq!(on, matches!(step, 1 | 5 | 9 | 13), "col {col} step {step}");
        }
    }
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Euclidean 4 pulses / 16 steps"));
    // Undo removes the generated Euclidean pattern in one step.
    app.do_undo();
    assert!(!loomtrak::grid::read_step(
        &app.lock().module,
        0,
        0,
        0,
        0,
        1
    ));

    // Open again, switch MODE to RANDOM, set DENSITY 8/8, apply -> all on.
    app.handle_keys(&[Key::E], false, true);
    app.handle_keys(&[Key::Right], false, false); // toggle MODE
    match app.dialog.as_ref() {
        Some(Dialog::GridGen(st)) => assert_eq!(st.mode, GridGenMode::Random),
        _ => panic!("generator dialog closed unexpectedly"),
    }
    // Active field indices for Random: 0 MODE, 1 DENSITY.
    app.handle_keys(&[Key::Down], false, false);
    for _ in 0..4 {
        app.handle_keys(&[Key::Right], false, false);
    }
    match app.dialog.as_ref() {
        Some(Dialog::GridGen(st)) => {
            assert_eq!(st.density, 8);
            assert_eq!(
                st.visible_fields(),
                vec![GridGenField::Mode, GridGenField::Density]
            );
        }
        _ => panic!("generator dialog closed unexpectedly"),
    }
    // Click the APPLY button hotspot while the modal is up.
    app.handle_keys(&[Key::Down, Key::Up], false, false);
    assert!(click_spot(&mut app, Action::GridGenApply));
    assert!(app.dialog.is_none());
    for col in 0..4 {
        for step in 0..16 {
            let data = loomtrak::grid::read_step_data(&app.lock().module, 0, 0, col, 0, step);
            assert!(data.on, "random 8/8 should light col {col} step {step}");
            assert_eq!(data.note, loomtrak::grid::GRID_NOTE);
            assert_eq!(data.level, 8);
        }
    }
    // Esc cancels without editing.
    app.handle_keys(&[Key::E], false, true);
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn grid_rhythm_transform_shortcuts_duplicate_and_undo() {
    let mut app = make_app(build_demo_song());
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateGroup(0)));
    assert!(click_spot(&mut app, Action::GridStep(0, 0)));
    assert!(click_spot(&mut app, Action::GridStep(1, 2)));
    app.grid_sel = Some(GridSelection {
        anchor_col: 0,
        anchor_row: 0,
        col: 1,
        row: 3,
    });
    let hits = |app: &App, page: usize| -> Vec<(usize, usize)> {
        let eng = app.lock();
        let mut out = Vec::new();
        for col in 0..2 {
            for step in 0..4 {
                if loomtrak::grid::read_step(&eng.module, 0, 0, col, page, step) {
                    out.push((col, step));
                }
            }
        }
        out
    };
    assert_eq!(hits(&app, 0), vec![(0, 0), (1, 2)]);

    // Ctrl+Down rotates later (down) by one step; Ctrl+Up reverses it.
    app.handle_keys(&[Key::Down], false, true);
    assert_eq!(hits(&app, 0), vec![(0, 1), (1, 3)]);
    app.handle_keys(&[Key::Up], false, true);
    assert_eq!(hits(&app, 0), vec![(0, 0), (1, 2)]);

    // F flips the block vertically (time mirror).
    app.handle_keys(&[Key::F], false, false);
    assert_eq!(hits(&app, 0), vec![(0, 3), (1, 1)]);
    // O inverts the 2x4 block: the 6 off steps become on, 2 on become off.
    app.handle_keys(&[Key::O], false, false);
    assert_eq!(
        hits(&app, 0),
        vec![(0, 0), (0, 1), (0, 2), (1, 0), (1, 2), (1, 3)]
    );
    // Ctrl+Right mirrors columns inside the block.
    app.handle_keys(&[Key::Right], false, true);
    assert_eq!(
        hits(&app, 0),
        vec![(0, 0), (0, 2), (0, 3), (1, 0), (1, 1), (1, 2)]
    );
    // Ctrl+D duplicates the block to page 2, switches page, selects the copy.
    app.handle_keys(&[Key::D], false, true);
    assert_eq!(app.grid_page, 1);
    assert_eq!(app.grid_sel.unwrap().bounds(), (0, 1, 0, 3));
    assert_eq!(hits(&app, 1), hits(&app, 0));
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("Duplicated GRID block to page 2"));
    // Undo removes the duplicated page block in one step.
    app.do_undo();
    assert!(hits(&app, 1).is_empty());
    assert!(!hits(&app, 0).is_empty());
}

#[test]
fn loom3_step_multipage_overview_edits_navigates_and_plays_all_pages() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Grid;
    app.execute_action(Action::GridCreateLoom3Acid);
    let gi = app.grid_index;
    // STEP view (not the horizontal ACID view) shows all four pages at once.
    app.grid_acid_view_override = Some((gi, false));
    app.grid_page = 0;
    app.grid_row = 0;
    app.grid_col = 0;
    {
        let mut eng = app.lock();
        let m = &mut *eng;
        let ins = m.module.grids[gi].columns[0];
        let ch = m.module.grids[gi].channel_for_column(0);
        let channels = m.module.channels;
        for page in 0..4usize {
            let row = page * 16 + page;
            let mut cell = Cell::default();
            cell.note = 49 + page as u8;
            cell.instrument = ins;
            cell.volume = 0x40;
            m.module.patterns[0].set(row, ch, channels, cell);
        }
    }

    // The overview renders a page column and clickable header for every page.
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    for page in 0..4usize {
        assert!(spots
            .iter()
            .any(|h| h.action == Action::GridPageSelect(page)));
        let step = if page == 3 { 15 } else { page };
        let action = Action::GridStepPage(page, 0, step);
        assert!(
            spots.iter().any(|h| h.action == action),
            "missing multi-page step {action:?}"
        );
    }

    // Clicking a cell in page 3 edits that page's pattern row and makes it active.
    assert!(click_spot(&mut app, Action::GridStepPage(2, 0, 5)));
    assert_eq!(app.grid_page, 2);
    {
        let eng = app.lock();
        let ch = eng.module.grids[gi].channel_for_column(0);
        assert!(loomtrak::grid::read_step(&eng.module, gi, 0, 0, 2, 5));
        let root = eng.module.grids[gi].root_note(0);
        assert_eq!(
            eng.module.patterns[0].get(37, ch, eng.module.channels).note,
            root
        );
        assert_eq!(
            eng.module.patterns[0].get(34, ch, eng.module.channels).note,
            49 + 2
        );
    }

    // Page headers select the active page and preview just that page.
    assert!(click_spot(&mut app, Action::GridPageSelect(3)));
    assert_eq!(app.grid_page, 3);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((48, 64)));
    }
    assert!(click_spot(&mut app, Action::GridPageSelect(0)));
    assert_eq!(app.grid_page, 0);
    {
        let eng = app.lock();
        assert_eq!(eng.loop_rows, Some((0, 16)));
    }
    app.execute_action(Action::Stop);

    // Plain arrows flow across page boundaries; Shift+selection stays on-page.
    app.grid_sel = None;
    app.grid_page = 0;
    app.grid_row = 15;
    app.handle_keys(&[Key::Down], false, false);
    assert_eq!((app.grid_page, app.grid_row), (1, 0));
    app.handle_keys(&[Key::Right], false, false);
    assert_eq!(app.grid_page, 2);
    app.handle_keys(&[Key::Left], false, false);
    assert_eq!(app.grid_page, 1);
    app.handle_keys(&[Key::Up], false, false);
    assert_eq!((app.grid_page, app.grid_row), (0, 15));
    app.handle_keys(&[Key::Down], true, false);
    assert_eq!(app.grid_page, 0, "block selection is page-local");
    app.handle_keys(&[Key::Escape], false, false);
    app.grid_sel = None;

    // Drag-painting across two page columns paints both pages in one stroke.
    let center = |app: &App, action: Action| -> (i32, i32) {
        let (_, spots) = {
            let eng = app.lock();
            render::render(app, &eng)
        };
        let h = spots
            .iter()
            .find(|h| h.action == action)
            .expect("multi-page cell hotspot");
        (h.x + h.w / 2, h.y + h.h / 2)
    };
    let (x0, y0) = center(&app, Action::GridStepPage(0, 0, 7));
    let (x1, y1) = center(&app, Action::GridStepPage(1, 0, 7));
    app.grid_last_click = None;
    app.handle_mouse(x0, y0, true, false, None);
    app.handle_mouse(x1, y1, true, false, None);
    app.handle_mouse(x1, y1, false, false, None);
    {
        let eng = app.lock();
        assert!(loomtrak::grid::read_step(&eng.module, gi, 0, 0, 0, 7));
        assert!(
            loomtrak::grid::read_step(&eng.module, gi, 0, 0, 1, 7),
            "paint stroke should continue into the next page column"
        );
    }
    assert_eq!(app.grid_page, 1);

    // A copied block from one page can be pasted by clicking a cell in another
    // page column (the click both targets that page and pastes there).
    app.grid_page = 0;
    app.grid_sel = Some(GridSelection {
        anchor_col: 0,
        anchor_row: 0,
        col: 0,
        row: 0,
    });
    app.handle_keys(&[Key::C], false, true);
    assert!(app.grid_clip.is_some());
    let (px, py) = center(&app, Action::GridStepPage(3, 0, 13));
    app.grid_last_click = None;
    app.handle_mouse(px, py, true, false, None);
    app.handle_mouse(px, py, false, false, None);
    assert_eq!(app.grid_page, 3);
    {
        let eng = app.lock();
        assert!(loomtrak::grid::read_step(&eng.module, gi, 0, 0, 3, 13));
        let ch = eng.module.grids[gi].channel_for_column(0);
        assert_eq!(
            eng.module.patterns[0]
                .get(3 * 16 + 13, ch, eng.module.channels)
                .note,
            49
        );
    }
    app.grid_sel = None;
    app.grid_clip = None;

    // GRID preview in the multi-page STEP view plays all pages one after another.
    app.execute_action(Action::GridPreviewToggle);
    {
        let mut eng = app.lock();
        assert!(eng.playing && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((0, 64)));
        let mut long = vec![0.0f32; 100_000 * 2];
        eng.render(&mut long);
        assert!(eng.row >= 16 && eng.row < 64, "row {}", eng.row);
    }
    assert!(app.status_message().unwrap_or("").contains("all 4 pages"));

    // Clicking a page header while the all-pages preview is running narrows
    // the loop to just that selected page.
    assert!(click_spot(&mut app, Action::GridPageSelect(1)));
    assert_eq!(app.grid_page, 1);
    {
        let eng = app.lock();
        assert!(eng.playing && eng.preview_grid_only);
        assert_eq!(eng.loop_rows, Some((16, 32)));
    }
    assert!(app.status_message().unwrap_or("").contains("page 2/4"));
    app.execute_action(Action::Stop);
}

#[test]
fn grid_header_name_opens_existing_grid_list_in_both_views() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Grid;
    app.execute_action(Action::GridCreateLoom3Acid);
    app.execute_action(Action::GridCreateLoom3Acid);
    let (names, total_cols) = {
        let eng = app.lock();
        assert_eq!(eng.module.grids.len(), 2, "need two GRID instruments");
        (
            eng.module
                .grids
                .iter()
                .map(|g| g.name.clone())
                .collect::<Vec<_>>(),
            eng.module.grids[0].columns.len(),
        )
    };
    assert!(total_cols >= 1);

    // Vertical STEP view: the GRID title is clickable and opens the list with
    // the active GRID selected.
    app.grid_index = 0;
    app.grid_acid_view_override = Some((0, false));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridSelectOpen));
    assert!(click_spot(&mut app, Action::GridSelectOpen));
    match &app.dialog {
        Some(Dialog::GridSelect(st)) => assert_eq!(st.selected, 0),
        other => panic!("expected GRID list, got {other:?}"),
    }
    // Keyboard selects the second GRID and closes the list.
    app.handle_keys(&[Key::Down], false, false);
    match &app.dialog {
        Some(Dialog::GridSelect(st)) => assert_eq!(st.selected, 1),
        other => panic!("expected GRID list, got {other:?}"),
    }
    app.handle_keys(&[Key::Enter], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.grid_index, 1);
    assert!(app.status_message().unwrap_or("").contains(&names[1]));

    // Horizontal LOOM3 ACID view: the same clickable title opens the list and
    // clicking a row switches back to the first GRID.
    app.grid_acid_view_override = Some((0, false));
    app.grid_acid_view_override = Some((1, true));
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridSelectOpen));
    assert!(click_spot(&mut app, Action::GridSelectOpen));
    match &app.dialog {
        Some(Dialog::GridSelect(st)) => assert_eq!(st.selected, 1),
        other => panic!("expected GRID list, got {other:?}"),
    }
    assert!(click_spot(&mut app, Action::GridSelect(0)));
    assert!(app.dialog.is_none());
    assert_eq!(app.grid_index, 0);

    // Esc cancels without switching.
    assert!(click_spot(&mut app, Action::GridSelectOpen));
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
    assert_eq!(app.grid_index, 0);
}

#[test]
fn grid_loom3_acid_header_preset_selector_cycles_and_opens_current() {
    use loomtrak::preset_store::UserPreset;
    use loomtrak::synth::{preset_info, preset_params, presets_for_model, SoundModel};
    let mut app = make_app(Module::new(4));
    app.acid_presets.clear(); // deterministic: built-ins only for the cycle checks
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateLoom3Acid));
    let gi = app.grid_index;
    let entries = presets_for_model(SoundModel::Acid);
    let current_patch = |app: &App| {
        let eng = app.lock();
        let ins = eng.module.grids[gi].columns[0];
        loomtrak::grid::acid_instrument_patch(&eng.module, ins)
            .unwrap()
            .1
    };

    // Initial GRID instrument is the first preset (Loom3 Classic).
    assert_eq!(current_patch(&app), preset_params(entries[0]).acid);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridAcidPresetPrev));
    assert!(spots.iter().any(|h| h.action == Action::GridAcidPresetNext));
    assert!(spots.iter().any(|h| h.action == Action::GridAcidPresetOpen));

    // Clicking the preset name opens the list with the current preset selected.
    assert!(click_spot(&mut app, Action::GridAcidPresetOpen));
    match &app.dialog {
        Some(Dialog::GridAcidPreset(st)) => assert_eq!(st.selected, 0),
        other => panic!("expected LOOM3 preset picker, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());

    // The header arrows apply the previous/next preset immediately, wrap
    // around, and keep the layer name in sync for the edited-patch fallback.
    assert!(click_spot(&mut app, Action::GridAcidPresetNext));
    assert!(app.dialog.is_none());
    assert_eq!(current_patch(&app), preset_params(entries[1]).acid);
    let next_name = preset_info(entries[1]).name;
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains(&format!("LOOM3 preset: {next_name}")));
    {
        let eng = app.lock();
        let ins = eng.module.grids[gi].columns[0];
        let (smp_idx, _) = loomtrak::grid::acid_instrument_patch(&eng.module, ins).unwrap();
        assert_eq!(
            eng.module.instruments[(ins - 1) as usize].samples[smp_idx].name,
            next_name
        );
    }

    // Reopening the list starts on the newly applied preset (position 1).
    assert!(click_spot(&mut app, Action::GridAcidPresetOpen));
    match &app.dialog {
        Some(Dialog::GridAcidPreset(st)) => assert_eq!(st.selected, 1),
        other => panic!("expected LOOM3 preset picker, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);

    // Previous returns to Loom3 Classic; one more wraps to the last custom
    // preset when user presets are present.
    assert!(click_spot(&mut app, Action::GridAcidPresetPrev));
    assert_eq!(current_patch(&app), preset_params(entries[0]).acid);

    let mut custom_params = preset_params(entries[0]);
    custom_params.acid.cutoff = 7;
    custom_params.acid.resonance = 88;
    app.acid_presets = vec![UserPreset {
        name: "Header Custom".into(),
        params: custom_params.clone(),
    }];
    assert!(click_spot(&mut app, Action::GridAcidPresetPrev));
    assert_eq!(current_patch(&app), custom_params.acid);
    assert!(app
        .status_message()
        .unwrap_or("")
        .contains("LOOM3 preset: Header Custom"));

    // Next wraps from the custom preset back to the first built-in.
    assert!(click_spot(&mut app, Action::GridAcidPresetNext));
    assert_eq!(current_patch(&app), preset_params(entries[0]).acid);
}

#[test]
fn grid_loom3_acid_preset_picker_applies_builtin_and_custom_presets() {
    use loomtrak::preset_store::{self, UserPreset};
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Grid;
    assert!(click_spot(&mut app, Action::GridCreateLoom3Acid));
    let gi = app.grid_index;
    let initial = {
        let eng = app.lock();
        let ins = eng.module.grids[gi].columns[0];
        let (_, patch) = loomtrak::grid::acid_instrument_patch(&eng.module, ins).unwrap();
        patch
    };
    assert_eq!(initial.waveform, 0);
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots.iter().any(|h| h.action == Action::GridAcidPresetOpen));
    assert!(spots.iter().any(|h| h.action == Action::GridAcidPresetPrev));
    assert!(spots.iter().any(|h| h.action == Action::GridAcidPresetNext));

    // I opens the preset picker in the horizontal Loom3 view.
    app.handle_keys(&[Key::I], false, false);
    let scream_idx = loomtrak::synth::presets_for_model(loomtrak::synth::SoundModel::Acid)
        .into_iter()
        .find(|&i| loomtrak::synth::preset_info(i).name == "Loom3 Scream")
        .unwrap();
    match &app.dialog {
        Some(Dialog::GridAcidPreset(st)) => {
            assert_eq!(st.entries.len(), 10);
            assert_eq!(st.selected, 0);
            assert!(st.entries.contains(&scream_idx));
        }
        other => panic!("expected LOOM3 preset picker, got {other:?}"),
    }

    // Clicking a built-in preset applies it to the GRID's Loom3 instrument,
    // closes the picker and is undoable in one step.
    assert!(click_spot(
        &mut app,
        Action::GridAcidPresetApply(scream_idx)
    ));
    assert!(app.dialog.is_none());
    {
        let eng = app.lock();
        let ins = eng.module.grids[gi].columns[0];
        let (_, patch) = loomtrak::grid::acid_instrument_patch(&eng.module, ins).unwrap();
        assert_eq!(patch.resonance, 92);
        assert_eq!(patch.cutoff, 38);
    }
    assert!(app.status_message().unwrap_or("").contains("Loom3 Scream"));
    app.do_undo();
    {
        let eng = app.lock();
        let ins = eng.module.grids[gi].columns[0];
        let (_, patch) = loomtrak::grid::acid_instrument_patch(&eng.module, ins).unwrap();
        assert_eq!(patch, initial);
    }
    app.do_redo();

    // Custom LOOM3 presets appear in the picker (scrollable) and can be applied.
    let mut custom_params =
        loomtrak::synth::SoundParams::defaults(loomtrak::synth::SoundModel::Acid);
    custom_params.acid.cutoff = 11;
    custom_params.acid.sub_level = 70;
    custom_params.acid.pre_drive = 60;
    app.handle_keys(&[Key::I], false, false);
    if let Some(Dialog::GridAcidPreset(st)) = app.dialog.as_mut() {
        st.user_presets = vec![UserPreset {
            name: "Custom GRID Acid".into(),
            params: custom_params.clone(),
        }];
        st.entries = preset_store::preset_entries_for_model(
            loomtrak::synth::SoundModel::Acid,
            &st.user_presets,
        );
        st.move_selection(-1, loomtrak::ui::layout::GRID_ACID_PRESET_VISIBLE);
    }
    let custom_id = preset_store::CUSTOM_PRESET_BASE;
    let (_, spots) = {
        let eng = app.lock();
        render::render(&app, &eng)
    };
    assert!(spots
        .iter()
        .any(|h| h.action == Action::GridAcidPresetApply(custom_id)));
    assert!(click_spot(&mut app, Action::GridAcidPresetApply(custom_id)));
    {
        let eng = app.lock();
        let ins = eng.module.grids[gi].columns[0];
        let (_, patch) = loomtrak::grid::acid_instrument_patch(&eng.module, ins).unwrap();
        assert_eq!(patch.cutoff, 11);
        assert_eq!(patch.sub_level, 70);
        assert_eq!(patch.pre_drive, 60);
    }

    // More than one page of custom presets scrolls with PgDn/wheel keys.
    app.handle_keys(&[Key::I], false, false);
    if let Some(Dialog::GridAcidPreset(st)) = app.dialog.as_mut() {
        for i in 0..15 {
            let mut p = custom_params.clone();
            p.acid.cutoff = (i as u8).min(100);
            st.user_presets.push(UserPreset {
                name: format!("Extra {}", i + 1),
                params: p,
            });
        }
        st.entries = preset_store::preset_entries_for_model(
            loomtrak::synth::SoundModel::Acid,
            &st.user_presets,
        );
        st.scroll = 0;
        st.selected = 0;
    }
    app.handle_keys(&[Key::PageDown], false, false);
    match &app.dialog {
        Some(Dialog::GridAcidPreset(st)) => {
            assert!(st.selected >= loomtrak::ui::layout::GRID_ACID_PRESET_VISIBLE);
            assert!(st.scroll > 0);
        }
        other => panic!("expected preset picker, got {other:?}"),
    }
    app.handle_keys(&[Key::Escape], false, false);
    assert!(app.dialog.is_none());
}

#[test]
fn grid_piano_keys_audition_and_key_jam_previews_without_editing() {
    let mut app = make_app(Module::new(4));
    app.screen = Screen::Grid;
    app.execute_action(Action::GridCreateLoom3Acid);
    let gi = app.grid_index;
    let (ch, ins) = {
        let eng = app.lock();
        let grid = &eng.module.grids[gi];
        (grid.channel_for_column(0), grid.columns[0])
    };
    assert!(app.grid_acid_view_active(&app.lock().module));
    app.grid_row = 2;
    app.octave = 4;

    // ACID view: a piano key writes the snapped note into the cursor step AND
    // auditions it with the live Loom3 acid voice while the key is held.
    app.handle_keys(&[Key::Z], false, false); // C-4
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(2, ch, eng.module.channels);
        assert_eq!(cell.note, 49);
        assert_eq!(cell.instrument, ins);
        assert!(eng.preview_voice_active());
        assert!(eng.acid_preview_active());
    }
    assert_eq!(app.preview_note, Some(49));
    assert!(app.preview_active);
    assert!(!app.sample_preview_active);
    assert!(app.status_message().unwrap_or("").contains("C-4"));
    let mut buf = vec![0.0f32; 2 * 512];
    {
        let mut eng = app.lock();
        eng.render(&mut buf);
    }
    assert!(
        buf.iter().any(|v| v.abs() > 1e-3),
        "Loom3 keyboard preview should be audible"
    );
    // Releasing the piano key stops the audition.
    app.update_preview_hold(&[]);
    assert!(!app.preview_active);
    assert!(!app.lock().preview_voice_active());

    // K toggles KEY JAM: piano keys audition the snapped pitch but leave the
    // pattern untouched (E-5 is snapped into C Minor).
    app.handle_keys(&[Key::K], false, false);
    assert!(app.grid_key_jam);
    assert!(app.status_message().unwrap_or("").contains("KEY JAM ON"));
    app.handle_keys(&[Key::E], false, false); // raw E-5 (65) -> D#-5 (64)
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(2, ch, eng.module.channels);
        assert_eq!(cell.note, 49, "KEY JAM must not edit the step");
        assert!(eng.preview_voice_active());
        assert!(eng.acid_preview_active());
    }
    assert_eq!(app.preview_note, Some(64));
    assert!(app.preview_active);
    assert!(app.status_message().unwrap_or("").contains("KEY JAM"));
    assert!(app.status_message().unwrap_or("").contains("D#5"));
    app.update_preview_hold(&[]);
    assert!(!app.lock().preview_voice_active());

    // Toggling KEY JAM off restores write + audition.
    app.handle_keys(&[Key::K], false, false);
    assert!(!app.grid_key_jam);
    assert!(app.status_message().unwrap_or("").contains("write + play"));
    app.grid_row = 3;
    app.handle_keys(&[Key::X], false, false); // D-4
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(3, ch, eng.module.channels);
        assert_eq!(cell.note, 51);
        assert!(eng.acid_preview_active());
    }
    app.update_preview_hold(&[]);

    // Transposing a step with Up/Down also gives a short Loom3 pitch blip.
    app.grid_row = 3;
    app.handle_keys(&[Key::Up], false, false);
    {
        let eng = app.lock();
        assert!(eng.acid_preview_active());
        assert!(!app.preview_active, "transpose uses a timed one-shot");
    }

    // STEP view: piano keys write + audition the Loom3 column too, and KEY JAM
    // previews without writing.
    app.grid_toggle_acid_view();
    assert!(!app.grid_acid_view_active(&app.lock().module));
    app.grid_col = 0;
    app.grid_row = 4;
    app.handle_keys(&[Key::Z], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(4, ch, eng.module.channels);
        assert_eq!(cell.note, 49);
        assert!(eng.acid_preview_active());
    }
    assert!(app.preview_active);
    app.update_preview_hold(&[]);
    app.handle_keys(&[Key::K], false, false);
    app.grid_row = 5;
    app.handle_keys(&[Key::E], false, false);
    {
        let eng = app.lock();
        let cell = eng.module.patterns[0].get(5, ch, eng.module.channels);
        assert_eq!(cell.note, 0, "STEP KEY JAM must not write a note");
        assert!(eng.acid_preview_active());
    }
    assert_eq!(app.preview_note, Some(64));
    app.update_preview_hold(&[]);
    app.handle_keys(&[Key::K], false, false);
}
