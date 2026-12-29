//! Shared pixel geometry constants and small layout helpers.

/// Width of the main workspace (deck, tabs, pattern view). The rest of the
/// 960x540 logical screen is a persistent sidebar. Sized so the pattern grid
/// shows 8 channels with 2px gaps plus the row scrollbar.
pub const MAIN_W: i32 = 686;
pub const TOP_H: i32 = 16;
pub const DECK_Y: i32 = 16;
pub const DECK_H: i32 = 112;
pub const TABS_Y: i32 = 128;
pub const TABS_H: i32 = 16;
pub const CONTENT_Y: i32 = 144;
/// Bottom of the editor rows on the classic 640x400-size screens (Instrument,
/// Sample, Orders, Help). Pattern and Jam extend further down to STATUS_Y.
pub const CONTENT_BOTTOM: i32 = 384;
pub const STATUS_Y: i32 = 524;
pub const STATUS_H: i32 = 16;

// Persistent right sidebar (shown on every screen).
pub const SIDEBAR_X: i32 = 686;
pub const SIDEBAR_Y: i32 = 16;
pub const SIDEBAR_W: i32 = 274;
pub const SIDEBAR_H: i32 = 508;
pub const SIDEBAR_INSTRUMENTS_Y: i32 = 18;
pub const SIDEBAR_INSTRUMENTS_H: i32 = 150;
pub const SIDEBAR_INSTRUMENTS_VISIBLE: usize = 15;
/// Compact clickable DSP/peak/limiter strip between Instruments and Mixer.
pub const SIDEBAR_AUDIO_Y: i32 = 170;
pub const SIDEBAR_AUDIO_H: i32 = 16;
pub const SIDEBAR_MIXER_Y: i32 = 188;
pub const SIDEBAR_MIXER_H: i32 = 188;
pub const SIDEBAR_MIX_CHANNELS: usize = 10;
pub const SIDEBAR_MIX_ROW_H: i32 = 16;
pub const SIDEBAR_MIX_Y: i32 = 202;
/// Sidebar mixer inner x origin (matches the 2px panel inset).
pub const SIDEBAR_MIX_OX: i32 = SIDEBAR_X + 2;
pub const SIDEBAR_MIX_CH_X: i32 = SIDEBAR_MIX_OX + 4;
pub const SIDEBAR_MIX_NOTE_X: i32 = SIDEBAR_MIX_OX + 24;
pub const SIDEBAR_MIX_INS_X: i32 = SIDEBAR_MIX_OX + 48;
pub const SIDEBAR_MIX_VOL_TEXT_X: i32 = SIDEBAR_MIX_OX + 76;
pub const SIDEBAR_MIX_VOL_TEXT_W: i32 = 24;
pub const SIDEBAR_MIX_VOL_BAR_X: i32 = SIDEBAR_MIX_OX + 104;
pub const SIDEBAR_MIX_VOL_BAR_W: i32 = 46;
pub const SIDEBAR_MIX_VU_X: i32 = SIDEBAR_MIX_OX + 154;
pub const SIDEBAR_MIX_VU_W: i32 = 36;
pub const SIDEBAR_MIX_MUTE_X: i32 = SIDEBAR_MIX_OX + 194;
pub const SIDEBAR_MIX_SOLO_X: i32 = SIDEBAR_MIX_OX + 232;
pub const SIDEBAR_MIX_BTN_W: i32 = 34;
/// Master volume strip in the mixer panel footer.
pub const SIDEBAR_MASTER_Y: i32 = SIDEBAR_MIXER_Y + SIDEBAR_MIXER_H - 14;
pub const SIDEBAR_MASTER_H: i32 = 12;
pub const SIDEBAR_MASTER_DEC_X: i32 = SIDEBAR_MIX_OX + 38;
pub const SIDEBAR_MASTER_VAL_X: i32 = SIDEBAR_MIX_OX + 54;
pub const SIDEBAR_MASTER_VAL_W: i32 = 32;
pub const SIDEBAR_MASTER_INC_X: i32 = SIDEBAR_MIX_OX + 88;
pub const SIDEBAR_MASTER_STEP_W: i32 = 14;
pub const SIDEBAR_MASTER_BAR_X: i32 = SIDEBAR_MIX_OX + 106;
pub const SIDEBAR_MASTER_BAR_W: i32 = 132;
pub const SIDEBAR_MASTER_FX_X: i32 = SIDEBAR_MASTER_BAR_X + SIDEBAR_MASTER_BAR_W + 4;
pub const SIDEBAR_MASTER_FX_W: i32 = 24;
pub const SIDEBAR_INSPECTOR_Y: i32 = 380;
pub const SIDEBAR_INSPECTOR_H: i32 = 142;

// Bottom panels under the classic-height editors.
pub const BOTTOM_PANEL_Y: i32 = 386;
pub const BOTTOM_PANEL_H: i32 = 136;
/// Instrument-screen SAMPLE PREVIEW waveform box (outer bordered rectangle).
pub const PREVIEW_WAVE_X: i32 = 10;
pub const PREVIEW_WAVE_Y: i32 = BOTTOM_PANEL_Y + 28;
pub const PREVIEW_WAVE_W: i32 = MAIN_W - 20;
pub const PREVIEW_WAVE_H: i32 = BOTTOM_PANEL_H - 34;

// Pattern editor geometry.
pub const PAT_GUTTER: i32 = 24;
pub const PAT_CELL_W: i32 = 82;
pub const PAT_COLS: i32 = 10; // 3 note + 2 instrument + 2 volume + 3 effect/param
pub const PAT_VISIBLE_CHANNELS: usize = 8;
/// Spanning banner row above the channel headers: expanded channel groups
/// show their name/controls across their member channels here (so they need
/// no lane column of their own).
pub const PAT_GROUP_Y: i32 = CONTENT_Y;
pub const PAT_GROUP_H: i32 = 10;
pub const PAT_HEADER_Y: i32 = PAT_GROUP_Y + PAT_GROUP_H;
pub const PAT_HEADER_H: i32 = 10;
pub const PAT_ROWS_Y: i32 = PAT_HEADER_Y + PAT_HEADER_H;
pub const PAT_ROW_H: i32 = 10;
pub const PAT_VISIBLE_ROWS: usize = 34;
/// Row index (within the 34 visible rows) where the active playback row is
/// kept centered during smooth follow.
pub const PAT_CENTER_ROW: i32 = (PAT_VISIBLE_ROWS as i32) / 2;

/// Compute the signed top row index and sub-row pixel offset for a centered
/// follow viewport at `play_row + progress`.
pub fn centered_scroll_origin(play_row: usize, progress: f32) -> (i32, i32) {
    let top_f = play_row as f32 + progress.clamp(0.0, 1.0) - PAT_CENTER_ROW as f32;
    let mut top = top_f.floor() as i32;
    let mut offset = ((top_f - top as f32) * PAT_ROW_H as f32).round() as i32;
    if offset >= PAT_ROW_H {
        top += 1;
        offset = 0;
    }
    (top, offset.clamp(0, PAT_ROW_H - 1))
}
/// Clickable Pattern toolbar (tools, edit step, wrap, record, copy scope, chord).
pub const PAT_TOOLBAR_Y: i32 = PAT_ROWS_Y + PAT_VISIBLE_ROWS as i32 * PAT_ROW_H;
pub const PAT_TOOLBAR_H: i32 = 10;
/// Chord-type button in the Pattern toolbar (opens the drop-up menu).
pub const PAT_CHORD_TYPE_BTN_X: i32 = 284;
pub const PAT_CHORD_TYPE_BTN_W: i32 = 62;
/// Pattern selector button in the top tabs row (Pattern screen) and the
/// drop-down pattern list anchored beneath it.
pub const PATTERN_MENU_BTN_X: i32 = 86;
pub const PATTERN_MENU_BTN_Y: i32 = TABS_Y + 1;
pub const PATTERN_MENU_BTN_W: i32 = 68;
pub const PATTERN_MENU_BTN_H: i32 = TABS_H - 2;
pub const PATTERN_MENU_X: i32 = PATTERN_MENU_BTN_X;
pub const PATTERN_MENU_Y: i32 = CONTENT_Y;
pub const PATTERN_MENU_W: i32 = 260;
pub const PATTERN_MENU_HEADER_H: i32 = 14;
pub const PATTERN_MENU_ROW_H: i32 = 12;
pub const PATTERN_MENU_VISIBLE: usize = 18;
pub const PATTERN_MENU_FOOTER_H: i32 = 16;

pub fn pattern_menu_rect() -> (i32, i32, i32, i32) {
    let h = PATTERN_MENU_HEADER_H
        + PATTERN_MENU_VISIBLE as i32 * PATTERN_MENU_ROW_H
        + 2
        + PATTERN_MENU_FOOTER_H
        + 2;
    (PATTERN_MENU_X, PATTERN_MENU_Y, PATTERN_MENU_W, h)
}

pub fn pattern_menu_footer_y() -> i32 {
    PATTERN_MENU_Y + PATTERN_MENU_HEADER_H + PATTERN_MENU_VISIBLE as i32 * PATTERN_MENU_ROW_H + 2
}

pub fn pattern_menu_new_btn_rect() -> (i32, i32, i32, i32) {
    (
        PATTERN_MENU_X + 6,
        pattern_menu_footer_y(),
        56,
        PATTERN_MENU_FOOTER_H,
    )
}

pub fn pattern_menu_delete_btn_rect() -> (i32, i32, i32, i32) {
    (
        PATTERN_MENU_X + PATTERN_MENU_W - 6 - 78,
        pattern_menu_footer_y(),
        78,
        PATTERN_MENU_FOOTER_H,
    )
}

pub fn pattern_menu_item_rect(row_in_view: usize) -> (i32, i32, i32, i32) {
    let (x, y, w, _h) = pattern_menu_rect();
    (
        x + 1,
        y + PATTERN_MENU_HEADER_H + row_in_view as i32 * PATTERN_MENU_ROW_H,
        w - 2,
        PATTERN_MENU_ROW_H,
    )
}

/// Pattern index under screen point `(mx, my)` for the open pattern menu.
pub fn pattern_menu_hit(mx: i32, my: i32, total: usize, scroll: usize) -> Option<usize> {
    let (x, y, w, h) = pattern_menu_rect();
    if mx < x || mx >= x + w || my < y || my >= y + h {
        return None;
    }
    let rows_y = y + PATTERN_MENU_HEADER_H;
    if my < rows_y {
        return None;
    }
    let row = ((my - rows_y) / PATTERN_MENU_ROW_H) as usize;
    if row >= PATTERN_MENU_VISIBLE {
        return None;
    }
    let idx = scroll + row;
    (idx < total).then_some(idx)
}

// Pattern chord-type drop-up menu, anchored above the chord-type button.
pub const PAT_CHORD_MENU_W: i32 = 120;
pub const PAT_CHORD_MENU_HEADER_H: i32 = 14;
pub const PAT_CHORD_MENU_ROW_H: i32 = 14;

pub fn pat_chord_menu_rect() -> (i32, i32, i32, i32) {
    let rows = crate::ui::app::CHORD_TYPES.len() as i32;
    let x = PAT_CHORD_TYPE_BTN_X + (PAT_CHORD_TYPE_BTN_W - PAT_CHORD_MENU_W) / 2;
    let h = PAT_CHORD_MENU_HEADER_H + 1 + rows * PAT_CHORD_MENU_ROW_H + 1;
    let y = PAT_TOOLBAR_Y - h - 2;
    (x, y, PAT_CHORD_MENU_W, h)
}

pub fn pat_chord_menu_item_rect(index: usize) -> (i32, i32, i32, i32) {
    let (mx, my, mw, _mh) = pat_chord_menu_rect();
    (
        mx + 1,
        my + PAT_CHORD_MENU_HEADER_H + 1 + index as i32 * PAT_CHORD_MENU_ROW_H,
        mw - 2,
        PAT_CHORD_MENU_ROW_H,
    )
}

pub fn pat_chord_menu_hit(mx: i32, my: i32) -> Option<usize> {
    let (x, y, w, h) = pat_chord_menu_rect();
    if mx < x || mx >= x + w || my < y || my >= y + h {
        return None;
    }
    let rows_y = y + PAT_CHORD_MENU_HEADER_H + 1;
    if my < rows_y {
        return None;
    }
    let idx = ((my - rows_y) / PAT_CHORD_MENU_ROW_H) as usize;
    (idx < crate::ui::app::CHORD_TYPES.len()).then_some(idx)
}
/// Horizontal channel scrollbar strip directly under the pattern toolbar.
pub const PAT_SCROLL_Y: i32 = PAT_TOOLBAR_Y + PAT_TOOLBAR_H;
pub const PAT_SCROLL_H: i32 = 10;
pub const PAT_CH_ARROW_L_X: i32 = 2;
pub const PAT_CH_ARROW_W: i32 = 14;
pub const PAT_CH_LABEL_X: i32 = 20;
pub const PAT_CH_TRACK_X: i32 = 120;
pub const PAT_CH_TRACK_W: i32 = MAIN_W - PAT_CH_TRACK_X - 22;
pub const PAT_CH_ARROW_R_X: i32 = MAIN_W - 18;

/// Thumb `(x, width)` of the pattern channel scrollbar.
pub fn pat_channel_thumb(scroll_channel: usize, total_channels: usize) -> (i32, i32) {
    let max_scroll = total_channels.saturating_sub(PAT_VISIBLE_CHANNELS);
    if max_scroll == 0 {
        return (PAT_CH_TRACK_X, PAT_CH_TRACK_W);
    }
    let ratio = PAT_VISIBLE_CHANNELS as f32 / total_channels.max(1) as f32;
    let thumb_w = ((ratio * PAT_CH_TRACK_W as f32).round() as i32)
        .max(24)
        .min(PAT_CH_TRACK_W);
    let pos = ((scroll_channel.min(max_scroll) as f32 / max_scroll as f32)
        * (PAT_CH_TRACK_W - thumb_w) as f32)
        .round() as i32;
    (PAT_CH_TRACK_X + pos, thumb_w)
}

/// Top-deck ORDER vertical scroll offset (shared by renderer and hit-testing).
pub fn deck_order_scroll_offset(
    offset: usize,
    selected: usize,
    playing: Option<usize>,
    follow: bool,
    total: usize,
) -> usize {
    if total == 0 {
        return 0;
    }
    let visible = DECK_ORDER_VISIBLE;
    let max_scroll = total.saturating_sub(visible);
    let mut s = offset.min(max_scroll);
    if selected < s {
        s = selected;
    } else if selected >= s + visible {
        s = selected + 1 - visible;
    }
    if follow {
        if let Some(po) = playing {
            if po < s {
                s = po;
            } else if po >= s + visible {
                s = po + 1 - visible;
            }
        }
    }
    s.min(max_scroll)
}

/// Horizontal scrollbar thumb `(x, width)` matching `Frame::scrollbar_h`.
pub fn hscroll_thumb(x: i32, w: i32, total: usize, visible: usize, offset: usize) -> (i32, i32) {
    let track = (w - 2).max(1) as f32;
    let max_off = total.saturating_sub(visible);
    if total == 0 || max_off == 0 {
        return (x + 1, (w - 2).max(1));
    }
    let thumb_w = (((visible as f32 / total as f32) * track).max(8.0) as i32).min(w - 2);
    let pos = (offset.min(max_off) as f32 / max_off as f32) * (track - thumb_w as f32);
    (x + 1 + pos as i32, thumb_w)
}

/// Resolve a horizontal thumb left edge back into a scroll offset.
pub fn hscroll_offset_for_thumb(
    x: i32,
    w: i32,
    total: usize,
    visible: usize,
    thumb_x: i32,
) -> usize {
    let track = (w - 2).max(1) as f32;
    let max_off = total.saturating_sub(visible);
    if total == 0 || max_off == 0 {
        return 0;
    }
    let thumb_w = (((visible as f32 / total as f32) * track).max(8.0) as i32).min(w - 2);
    let span = (track - thumb_w as f32).max(1.0);
    let rel = (thumb_x - (x + 1)) as f32;
    ((rel.clamp(0.0, span) / span) * max_off as f32).round() as usize
}

/// Resolve a thumb left-edge x coordinate into a channel scroll offset.
pub fn pat_channel_from_thumb_x(thumb_x: i32, total_channels: usize) -> usize {
    let max_scroll = total_channels.saturating_sub(PAT_VISIBLE_CHANNELS);
    if max_scroll == 0 {
        return 0;
    }
    let (_, thumb_w) = pat_channel_thumb(0, total_channels);
    let span = (PAT_CH_TRACK_W - thumb_w).max(1);
    let rel = (thumb_x - PAT_CH_TRACK_X).clamp(0, span);
    ((rel as f32 / span as f32) * max_scroll as f32).round() as usize
}

// GRID screen geometry (shared by rendering and mouse hit-testing).
pub const GRID_COL_X: i32 = 54;
pub const GRID_COL_PITCH: i32 = 60;
pub const GRID_COL_W: i32 = 58;
pub const GRID_COL_HEADER_Y: i32 = 202;
pub const GRID_COL_HEADER_H: i32 = 14;
pub const GRID_ROWS_Y: i32 = 218;
pub const GRID_ROW_H: i32 = 16;
pub const GRID_CELL_H: i32 = 14;

// Multi-page STEP overview for single-column LOOM3 GRIDs: up to four page
// columns side by side across the GRID panel.
pub const GRID_MP_COL_W: i32 = 140;
pub const GRID_MP_COL_GAP: i32 = 12;
pub const GRID_MP_COL_PITCH: i32 = GRID_MP_COL_W + GRID_MP_COL_GAP;
pub const GRID_MP_VISIBLE_PAGES: usize = 4;

/// First page and number of page columns shown when `active_page` is the
/// active cursor page (window of up to four pages).
pub fn grid_mp_page_window(active_page: usize, pages: usize) -> (usize, usize) {
    let base = (active_page / GRID_MP_VISIBLE_PAGES) * GRID_MP_VISIBLE_PAGES;
    (base, pages.saturating_sub(base).min(GRID_MP_VISIBLE_PAGES))
}

// GRID editor tool-row buttons (NOTE/SCALE picker and FX Assist).
pub const GRID_NOTE_BTN_X: i32 = 430;
pub const GRID_NOTE_BTN_Y: i32 = 172;
pub const GRID_NOTE_BTN_W: i32 = 100;
pub const GRID_NOTE_BTN_H: i32 = 14;
pub const GRID_FX_BTN_X: i32 = 533;
pub const GRID_FX_BTN_Y: i32 = 172;
pub const GRID_FX_BTN_W: i32 = 24;
pub const GRID_FX_BTN_H: i32 = 14;

// Horizontal 16-step LOOM3 ACID GRID view geometry (inside GRID_PANEL 670x348).
pub const ACID_KNOB_COUNT: usize = 6;
pub const ACID_KNOB_X0: i32 = 76;
pub const ACID_KNOB_PITCH: i32 = 107;
pub const ACID_KNOB_Y: i32 = 228;
pub const ACID_KNOB_R: i32 = 16;

pub const ACID_LABEL_X: i32 = 16;
pub const ACID_STEP_X: i32 = 76;
pub const ACID_STEP_W: i32 = 35;
pub const ACID_STEP_PITCH: i32 = 37;

pub const ACID_HDR_Y: i32 = 278;
pub const ACID_HDR_H: i32 = 14;
pub const ACID_NOTE_Y: i32 = 295;
pub const ACID_NOTE_H: i32 = 28;
pub const ACID_OCT_Y: i32 = 326;
pub const ACID_OCT_H: i32 = 20;
pub const ACID_GATE_Y: i32 = 349;
pub const ACID_GATE_H: i32 = 22;
pub const ACID_ACC_Y: i32 = 374;
pub const ACID_ACC_H: i32 = 22;
pub const ACID_SLD_Y: i32 = 399;
pub const ACID_SLD_H: i32 = 22;
pub const ACID_LOCK_Y: i32 = 424;
pub const ACID_LOCK_H: i32 = 56;

/// Center X coordinate of inline LOOM3 ACID knob `idx` (0..6).
pub const fn acid_knob_cx(idx: usize) -> i32 {
    ACID_KNOB_X0 + idx as i32 * ACID_KNOB_PITCH
}

/// Hit-test inline LOOM3 ACID rotary knobs.
pub fn acid_grid_knob_at(mx: i32, my: i32) -> Option<usize> {
    let hit_r = ACID_KNOB_R + 10;
    for idx in 0..ACID_KNOB_COUNT {
        let cx = acid_knob_cx(idx);
        let dx = mx - cx;
        let dy = my - ACID_KNOB_Y;
        if dx * dx + dy * dy <= hit_r * hit_r {
            return Some(idx);
        }
    }
    None
}

/// Hit-test which of the 16 horizontal step columns contains `mx`.
pub fn acid_step_at_x(mx: i32) -> Option<usize> {
    if !(ACID_STEP_X..ACID_STEP_X + 16 * ACID_STEP_PITCH).contains(&mx) {
        return None;
    }
    let rel = mx - ACID_STEP_X;
    let step = (rel / ACID_STEP_PITCH) as usize;
    let within = rel % ACID_STEP_PITCH;
    (step < 16 && within < ACID_STEP_W).then_some(step)
}

// GRID note & scale picker popup geometry.
pub const GRID_NOTE_POPUP_W: i32 = 320;
pub const GRID_NOTE_POPUP_PAD: i32 = 8;
pub const GRID_NOTE_POPUP_TITLE_H: i32 = 14;
pub const GRID_NOTE_POPUP_ROW1_Y: i32 = 18;
pub const GRID_NOTE_POPUP_ROW2_Y: i32 = 34;
pub const GRID_NOTE_POPUP_GRID_Y: i32 = 52;
pub const GRID_NOTE_POPUP_COLS: usize = 4;
pub const GRID_NOTE_POPUP_TILE_H: i32 = 14;
pub const GRID_NOTE_POPUP_ROW_H: i32 = 16;
pub const GRID_NOTE_POPUP_GAP: i32 = 4;

/// Layout rectangles of the note picker's controls, in screen coordinates.
#[derive(Clone, Copy, Debug)]
pub struct GridNotePopupControls {
    pub root_prev: (i32, i32, i32, i32),
    pub root_val: (i32, i32, i32, i32),
    pub root_next: (i32, i32, i32, i32),
    pub scale_prev: (i32, i32, i32, i32),
    pub scale_val: (i32, i32, i32, i32),
    pub scale_next: (i32, i32, i32, i32),
    pub oct_prev: (i32, i32, i32, i32),
    pub oct_val: (i32, i32, i32, i32),
    pub oct_next: (i32, i32, i32, i32),
    pub auto_btn: (i32, i32, i32, i32),
}

pub fn grid_note_popup_controls(px: i32, py: i32) -> GridNotePopupControls {
    let y1 = py + GRID_NOTE_POPUP_ROW1_Y;
    let y2 = py + GRID_NOTE_POPUP_ROW2_Y;
    let x = px + GRID_NOTE_POPUP_PAD;
    GridNotePopupControls {
        root_prev: (x + 34, y1, 14, 12),
        root_val: (x + 48, y1, 22, 12),
        root_next: (x + 70, y1, 14, 12),
        scale_prev: (x + 136, y1, 14, 12),
        scale_val: (x + 150, y1, 96, 12),
        scale_next: (x + 248, y1, 14, 12),
        oct_prev: (x + 28, y2, 14, 12),
        oct_val: (x + 42, y2, 20, 12),
        oct_next: (x + 62, y2, 14, 12),
        auto_btn: (
            px + GRID_NOTE_POPUP_W - GRID_NOTE_POPUP_PAD - 46,
            y2,
            46,
            12,
        ),
    }
}

pub fn grid_note_popup_size(count: usize) -> (i32, i32) {
    let rows = count.max(1).div_ceil(GRID_NOTE_POPUP_COLS) as i32;
    let h = GRID_NOTE_POPUP_GRID_Y + rows * GRID_NOTE_POPUP_ROW_H + 12;
    (GRID_NOTE_POPUP_W, h)
}

pub fn grid_note_popup_note_rect(px: i32, py: i32, index: usize) -> (i32, i32, i32, i32) {
    let cols = GRID_NOTE_POPUP_COLS as i32;
    let tile_w =
        (GRID_NOTE_POPUP_W - GRID_NOTE_POPUP_PAD * 2 - GRID_NOTE_POPUP_GAP * (cols - 1)) / cols;
    let col = (index as i32) % cols;
    let row = (index as i32) / cols;
    let x = px + GRID_NOTE_POPUP_PAD + col * (tile_w + GRID_NOTE_POPUP_GAP);
    let y = py + GRID_NOTE_POPUP_GRID_Y + row * GRID_NOTE_POPUP_ROW_H;
    (x, y, tile_w, GRID_NOTE_POPUP_TILE_H)
}

pub fn grid_note_popup_hit(px: i32, py: i32, count: usize, mx: i32, my: i32) -> Option<usize> {
    (0..count).find(|&i| {
        let (x, y, w, h) = grid_note_popup_note_rect(px, py, i);
        mx >= x && mx < x + w && my >= y && my < y + h
    })
}

/// Anchor used by the unified Chord-Type-style scale popup menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScaleMenuAnchor {
    Pattern,
    Jam,
    Song,
    Grid,
}

pub const PAT_SCALE_BTN_X: i32 = 636;
pub const PAT_SCALE_BTN_W: i32 = 48;
pub const SONG_SCALE_BTN_X: i32 = 388;
pub const SONG_SCALE_BTN_Y: i32 = 414;
pub const SONG_SCALE_BTN_W: i32 = 128;
pub const SONG_SCALE_BTN_H: i32 = 14;

pub const SCALE_MENU_W: i32 = 140;
pub const SCALE_MENU_HEADER_H: i32 = 14;
pub const SCALE_MENU_ROW_H: i32 = 14;
pub const SCALE_MENU_VISIBLE: usize = 10;
pub const SCALE_MENU_FOOTER_H: i32 = 16;

pub fn scale_menu_rect(
    anchor: ScaleMenuAnchor,
    total: usize,
    grid_popup: Option<(i32, i32)>,
) -> (i32, i32, i32, i32) {
    let rows = total.clamp(1, SCALE_MENU_VISIBLE) as i32;
    let h = SCALE_MENU_HEADER_H + 1 + rows * SCALE_MENU_ROW_H + 1 + SCALE_MENU_FOOTER_H;
    let w = SCALE_MENU_W;
    let (x, y) = match anchor {
        ScaleMenuAnchor::Pattern => {
            let x = (PAT_SCALE_BTN_X + PAT_SCALE_BTN_W - w).clamp(2, MAIN_W - w - 2);
            let y = (PAT_TOOLBAR_Y - h - 2).clamp(TOP_H + 2, STATUS_Y - h - 2);
            (x, y)
        }
        ScaleMenuAnchor::Jam => {
            let x = (JAM_PANEL_X + JAM_PANEL_W - w - 4).clamp(2, MAIN_W - w - 2);
            let below = JAM_PANEL_Y + 138 + 14 + 2;
            let y = if below + h <= STATUS_Y - 2 {
                below
            } else {
                (JAM_PANEL_Y + 138 - h - 2).max(TOP_H + 2)
            };
            (x, y)
        }
        ScaleMenuAnchor::Song => {
            let x = SONG_SCALE_BTN_X.clamp(2, MAIN_W - w - 2);
            let y = (SONG_SCALE_BTN_Y - h - 2).clamp(TOP_H + 2, STATUS_Y - h - 2);
            (x, y)
        }
        ScaleMenuAnchor::Grid => {
            let (px, py) = grid_popup.unwrap_or((160, 180));
            let controls = grid_note_popup_controls(px, py);
            let (vx, vy, _vw, vh) = controls.scale_val;
            let x = vx.clamp(4, MAIN_W - w - 4);
            let below = vy + vh + 1;
            let y = if below + h <= STATUS_Y - 2 {
                below
            } else {
                (vy - h - 2).max(TOP_H + 2)
            };
            (x, y)
        }
    };
    (x, y, w, h)
}

pub fn scale_menu_item_rect(
    anchor: ScaleMenuAnchor,
    total: usize,
    vis_index: usize,
    grid_popup: Option<(i32, i32)>,
) -> (i32, i32, i32, i32) {
    let (mx, my, mw, _mh) = scale_menu_rect(anchor, total, grid_popup);
    let scrollbar_pad = if total > SCALE_MENU_VISIBLE { 8 } else { 0 };
    (
        mx + 1,
        my + SCALE_MENU_HEADER_H + 1 + vis_index as i32 * SCALE_MENU_ROW_H,
        mw - 2 - scrollbar_pad,
        SCALE_MENU_ROW_H,
    )
}

pub fn scale_menu_edit_rect(
    anchor: ScaleMenuAnchor,
    total: usize,
    grid_popup: Option<(i32, i32)>,
) -> (i32, i32, i32, i32) {
    let (mx, my, mw, mh) = scale_menu_rect(anchor, total, grid_popup);
    (
        mx + 2,
        my + mh - SCALE_MENU_FOOTER_H + 1,
        mw - 4,
        SCALE_MENU_FOOTER_H - 3,
    )
}

pub fn scale_menu_hit_row(
    anchor: ScaleMenuAnchor,
    total: usize,
    scroll: usize,
    grid_popup: Option<(i32, i32)>,
    mx: i32,
    my: i32,
) -> Option<usize> {
    let (x, y, w, h) = scale_menu_rect(anchor, total, grid_popup);
    if mx < x || mx >= x + w || my < y || my >= y + h {
        return None;
    }
    let rows = total.clamp(1, SCALE_MENU_VISIBLE) as i32;
    let rows_y = y + SCALE_MENU_HEADER_H + 1;
    let rows_end = rows_y + rows * SCALE_MENU_ROW_H;
    if my < rows_y || my >= rows_end {
        return None;
    }
    let vis = ((my - rows_y) / SCALE_MENU_ROW_H) as usize;
    let idx = scroll + vis;
    (idx < total).then_some(idx)
}

/// Scale dropdown inside the GRID note picker: uses the unified scrollable popup.
pub const GRID_NOTE_SCALE_MENU_ROW_H: i32 = SCALE_MENU_ROW_H;

pub fn grid_note_scale_menu_rect(px: i32, py: i32) -> (i32, i32, i32, i32) {
    scale_menu_rect(
        ScaleMenuAnchor::Grid,
        crate::model::JAM_SCALES.len(),
        Some((px, py)),
    )
}

pub fn grid_note_scale_menu_item_rect(px: i32, py: i32, index: usize) -> (i32, i32, i32, i32) {
    scale_menu_item_rect(
        ScaleMenuAnchor::Grid,
        crate::model::JAM_SCALES.len(),
        index,
        Some((px, py)),
    )
}

pub fn grid_note_scale_menu_hit(px: i32, py: i32, mx: i32, my: i32) -> Option<usize> {
    scale_menu_hit_row(
        ScaleMenuAnchor::Grid,
        crate::model::JAM_SCALES.len(),
        0,
        Some((px, py)),
        mx,
        my,
    )
}

// GRID sound palette popup (opened by right-clicking the GRID editor).
pub const GRID_PALETTE_POPUP_COLS: usize = 2;
pub const GRID_PALETTE_POPUP_TILE_W: i32 = 138;
pub const GRID_PALETTE_POPUP_TILE_H: i32 = 14;
pub const GRID_PALETTE_POPUP_ROW_H: i32 = 15;
pub const GRID_PALETTE_POPUP_PAD: i32 = 4;
pub const GRID_PALETTE_POPUP_GAP: i32 = 4;
pub const GRID_PALETTE_POPUP_TITLE_H: i32 = 14;

/// Outer `(width, height)` of the GRID palette popup for `count` entries.
pub fn grid_palette_popup_size(count: usize) -> (i32, i32) {
    let cols = GRID_PALETTE_POPUP_COLS as i32;
    let rows = count.max(1).div_ceil(GRID_PALETTE_POPUP_COLS) as i32;
    let w = GRID_PALETTE_POPUP_PAD * 2
        + GRID_PALETTE_POPUP_TILE_W * cols
        + GRID_PALETTE_POPUP_GAP * (cols - 1);
    let h =
        GRID_PALETTE_POPUP_TITLE_H + 2 + rows * GRID_PALETTE_POPUP_ROW_H + GRID_PALETTE_POPUP_PAD;
    (w, h)
}

/// Screen rectangle `(x, y, w, h)` of palette entry `index`.
pub fn grid_palette_popup_item_rect(px: i32, py: i32, index: usize) -> (i32, i32, i32, i32) {
    let cols = GRID_PALETTE_POPUP_COLS as i32;
    let col = (index as i32) % cols;
    let row = (index as i32) / cols;
    let x =
        px + GRID_PALETTE_POPUP_PAD + col * (GRID_PALETTE_POPUP_TILE_W + GRID_PALETTE_POPUP_GAP);
    let y = py + GRID_PALETTE_POPUP_TITLE_H + 2 + row * GRID_PALETTE_POPUP_ROW_H;
    (x, y, GRID_PALETTE_POPUP_TILE_W, GRID_PALETTE_POPUP_TILE_H)
}

/// Palette entry index under screen point `(mx, my)`, if any.
pub fn grid_palette_popup_hit(px: i32, py: i32, count: usize, mx: i32, my: i32) -> Option<usize> {
    (0..count).find(|&i| {
        let (x, y, w, h) = grid_palette_popup_item_rect(px, py, i);
        mx >= x && mx < x + w && my >= y && my < y + h
    })
}

// Instrument editor.
/// Full-width instrument identity bar at the top of the F3 workspace.
pub const INST_BAR_X: i32 = 4;
pub const INST_BAR_Y: i32 = 145;
pub const INST_BAR_W: i32 = MAIN_W - 8;
pub const INST_BAR_H: i32 = 18;
/// Content area beneath the bar, above the shared bottom preview panel.
pub const INST_BODY_Y: i32 = 165;
pub const INST_BODY_H: i32 = 221;
/// Left instrument-level panel (ENVELOPE / MAP tabs).
pub const INS_LEFT_X: i32 = 4;
pub const INS_LEFT_W: i32 = 250;
/// Right layer workspace (layer list, inspector and toolbar).
pub const INS_RIGHT_X: i32 = 258;
pub const INS_RIGHT_W: i32 = MAIN_W - 8 - INS_LEFT_W - 4;
pub const INS_TAB_Y: i32 = 168;
pub const INS_TAB_H: i32 = 14;
pub const INS_GRAPH_X: i32 = 8;
pub const INS_GRAPH_Y: i32 = 207;
pub const INS_GRAPH_W: i32 = 242;
pub const INS_GRAPH_H: i32 = 92;
pub const INS_FIELDS_Y: i32 = 305;
pub const INS_VIB_Y: i32 = 323;
pub const INS_MAP_X: i32 = 8;
pub const INS_MAP_Y: i32 = 207;
pub const INS_MAP_COLS: i32 = 12;
pub const INS_MAP_ROWS: i32 = 8;
/// Cell pitch: 18px framed cell (16px text + 1px padding each side) plus a
/// 2px gap to the next column so each sample-map code is distinct.
pub const INS_MAP_CW: i32 = 20;
pub const INS_MAP_CH: i32 = 12;
/// 16-slot vertical layer list.
pub const INS_LIST_X: i32 = 262;
pub const INS_LIST_Y: i32 = 184;
pub const INS_LIST_W: i32 = 190;
pub const INS_LIST_ROWS: usize = 16;
pub const INS_LIST_ROW_H: i32 = 11;
/// Adaptive selected-layer inspector to the right of the layer list.
pub const INS_INSPECT_X: i32 = 458;
pub const INS_INSPECT_Y: i32 = 184;
pub const INS_INSPECT_W: i32 = 220;
pub const INS_INSPECT_H: i32 = 176;
/// Layer action toolbar along the bottom of the right panel.
pub const INS_TOOLBAR_Y: i32 = 364;

// Sample editor.
pub const WAVE_X: i32 = 8;
pub const WAVE_Y: i32 = 180;
pub const WAVE_W: i32 = MAIN_W - 16;
pub const WAVE_H: i32 = 198;
pub const WAVE_TOOLBAR_H: i32 = 14;
pub const WAVE_RULER_H: i32 = 10;
pub const WAVE_LOOP_LANE_H: i32 = 14;
pub const WAVE_SEL_LANE_H: i32 = 12;
/// Y of the loop drag lane (below the toolbar and time ruler).
pub const WAVE_LOOP_LANE_Y: i32 = WAVE_Y + WAVE_TOOLBAR_H + WAVE_RULER_H;
/// Y of the selection lane.
pub const WAVE_SEL_LANE_Y: i32 = WAVE_LOOP_LANE_Y + WAVE_LOOP_LANE_H;
pub const WAVE_BODY_Y: i32 = WAVE_SEL_LANE_Y + WAVE_SEL_LANE_H;
pub const WAVE_BODY_H: i32 =
    WAVE_H - WAVE_TOOLBAR_H - WAVE_RULER_H - WAVE_LOOP_LANE_H - WAVE_SEL_LANE_H;
pub const WAVE_CTRL_Y: i32 = 298;

/// Sample waveform zoom presets, in order from fit-whole to maximum.
pub const SAMPLE_ZOOM_STEPS: [usize; 7] = [1, 2, 4, 8, 16, 32, 64];

/// Visible frame span for a zoom factor over `len` frames.
pub fn sample_zoom_span(len: usize, zoom: usize) -> usize {
    if len == 0 {
        return 0;
    }
    len.div_ceil(zoom.max(1)).max(1).min(len)
}

/// Map an absolute frame in a zoomed waveform view to a pixel column.
pub fn view_frame_to_px(frame: usize, view_start: usize, view_span: usize, x: i32, w: i32) -> i32 {
    let rel = frame.saturating_sub(view_start).min(view_span);
    sample_to_px(rel, view_span.max(1), x, w)
}

/// Map a pixel column in a zoomed waveform view to an absolute frame.
pub fn px_to_view_frame(px: i32, view_start: usize, view_span: usize, x: i32, w: i32) -> usize {
    view_start + px_to_sample(px, x, w, view_span.max(1))
}

// Top-deck order list (expanded across the old channels-panel space; its
// rows show a compact Song Arranger lane matrix over all channels).
pub const DECK_ORDER_X: i32 = 432;
pub const DECK_ORDER_HEADER_Y: i32 = 25;
pub const DECK_ORDER_Y: i32 = 34;
pub const DECK_ORDER_W: i32 = MAIN_W - DECK_ORDER_X - 4;
pub const DECK_ORDER_ROW_H: i32 = 8;
pub const DECK_ORDER_VISIBLE: usize = 9;
pub const DECK_ORDER_ROW_X: i32 = DECK_ORDER_X + 2;
pub const DECK_ORDER_GUTTER_W: i32 = 22;
pub const DECK_ORDER_CELL_X: i32 = DECK_ORDER_ROW_X + DECK_ORDER_GUTTER_W;
pub const DECK_ORDER_CELL_W: i32 = 32;
pub const DECK_ORDER_CELL_GAP: i32 = 2;
pub const DECK_ORDER_ROW_W: i32 = DECK_ORDER_SCROLL_X - 2 - DECK_ORDER_ROW_X;
pub const DECK_ORDER_GRID_W: i32 = DECK_ORDER_ROW_X + DECK_ORDER_ROW_W - 2 - DECK_ORDER_CELL_X;
pub const DECK_ORDER_VISIBLE_CHANNELS: usize = ((DECK_ORDER_GRID_W + DECK_ORDER_CELL_GAP)
    / (DECK_ORDER_CELL_W + DECK_ORDER_CELL_GAP))
    as usize;
pub const DECK_ORDER_HSCROLL_X: i32 = DECK_ORDER_CELL_X;
pub const DECK_ORDER_HSCROLL_Y: i32 =
    DECK_ORDER_Y + DECK_ORDER_VISIBLE as i32 * DECK_ORDER_ROW_H + 1;
pub const DECK_ORDER_HSCROLL_W: i32 = DECK_ORDER_GRID_W;
pub const DECK_ORDER_HSCROLL_H: i32 = 8;
pub const DECK_ORDER_CTRL_Y: i32 = DECK_ORDER_HSCROLL_Y + DECK_ORDER_HSCROLL_H + 1;
pub const DECK_ORDER_CTRL_H: i32 = 10;

// Orders screen list.
pub const ORDERS_LIST_X: i32 = 4;
pub const ORDERS_LIST_Y: i32 = 162;
pub const ORDERS_LIST_W: i32 = 242;
pub const ORDERS_ROW_H: i32 = 12;
pub const ORDERS_VISIBLE: usize = 29;

#[inline]
pub fn rect_contains(x: i32, y: i32, w: i32, h: i32, px: i32, py: i32) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

pub fn env_view_ticks(env: &crate::model::Envelope) -> i32 {
    let max_x = env.points.iter().map(|p| p.0).max().unwrap_or(63);
    max_x.max(63).min(1023) as i32
}

/// Shared tick range used by both envelopes in the instrument graph. Drawing
/// and mouse hit-testing must use the same range or clicks miss rendered points
/// whenever one envelope extends further than the active one.
pub fn env_graph_ticks(ins: &crate::model::Instrument) -> i32 {
    env_view_ticks(&ins.vol_env).max(env_view_ticks(&ins.pan_env))
}

/// Convert an envelope point to graph pixel coordinates.
pub fn env_point_px(ticks: i32, x: i32, y: i32, w: i32, h: i32, tx: i32, val: i32) -> (i32, i32) {
    let pad_x = 5;
    let pad_y = 5;
    let gw = (w - pad_x * 2).max(1);
    let gh = (h - pad_y * 2).max(1);
    let px =
        x + pad_x + (tx.clamp(0, ticks) as f32 / ticks.max(1) as f32 * gw as f32).round() as i32;
    let py = y + pad_y + ((64 - val.clamp(0, 64)) as f32 / 64.0 * gh as f32).round() as i32;
    (px, py)
}

/// Convert graph pixel coordinates to envelope tick/value.
pub fn env_px_to_point(ticks: i32, x: i32, y: i32, w: i32, h: i32, px: i32, py: i32) -> (i32, i32) {
    let pad_x = 5;
    let pad_y = 5;
    let gw = (w - pad_x * 2).max(1) as f32;
    let gh = (h - pad_y * 2).max(1) as f32;
    let tx = ((px - (x + pad_x)) as f32 / gw * ticks as f32).round() as i32;
    let val = (64.0 - ((py - (y + pad_y)) as f32 / gh * 64.0)).round() as i32;
    (tx.clamp(0, ticks), val.clamp(0, 64))
}

/// Convert sample index to x coordinate inside the waveform area.
pub fn sample_to_px(idx: usize, len: usize, x: i32, w: i32) -> i32 {
    if len == 0 {
        return x;
    }
    x + ((idx as f32 / len as f32) * w as f32).round() as i32
}

/// Convert an x coordinate inside the waveform area to a sample index (0..len).
pub fn px_to_sample(px: i32, x: i32, w: i32, len: usize) -> usize {
    if len == 0 || w <= 0 {
        return 0;
    }
    let rel = ((px - x) as f32 / w as f32).clamp(0.0, 1.0);
    ((rel * len as f32).floor() as usize).min(len)
}

// Top-bar Theme dropdown.
pub const THEME_MENU_W: i32 = 176;
pub const THEME_MENU_HEADER_H: i32 = 14;
pub const THEME_MENU_ROW_H: i32 = 14;

pub fn theme_menu_rect() -> (i32, i32, i32, i32) {
    let x = crate::ui::fb::SCREEN_W as i32 - 8 - THEME_MENU_W;
    let y = 15;
    let rows = crate::ui::theme::ALL_THEMES.len() as i32;
    (
        x,
        y,
        THEME_MENU_W,
        THEME_MENU_HEADER_H + 1 + rows * THEME_MENU_ROW_H + 1,
    )
}

pub fn theme_menu_item_rect(index: usize) -> (i32, i32, i32, i32) {
    let (mx, my, mw, _mh) = theme_menu_rect();
    (
        mx + 1,
        my + THEME_MENU_HEADER_H + 1 + index as i32 * THEME_MENU_ROW_H,
        mw - 2,
        THEME_MENU_ROW_H,
    )
}

pub fn theme_menu_hit(mx: i32, my: i32) -> Option<usize> {
    let (x, y, w, h) = theme_menu_rect();
    if mx < x || mx >= x + w || my < y || my >= y + h {
        return None;
    }
    let rows_y = y + THEME_MENU_HEADER_H + 1;
    if my < rows_y {
        return None;
    }
    let idx = ((my - rows_y) / THEME_MENU_ROW_H) as usize;
    (idx < crate::ui::theme::ALL_THEMES.len()).then_some(idx)
}

// Live Jam clip launcher.
pub const JAM_GRID_X: i32 = 6;
pub const JAM_GRID_Y: i32 = 166;
pub const JAM_COLS: usize = 4;
pub const JAM_ROWS: usize = 10;
pub const JAM_CELL_W: i32 = 132;
pub const JAM_CELL_H: i32 = 28;
pub const JAM_GAP_X: i32 = 6;
pub const JAM_GAP_Y: i32 = 4;
pub const JAM_PER_PAGE: usize = JAM_COLS * JAM_ROWS;
pub const JAM_PANEL_X: i32 = 558;
pub const JAM_PANEL_Y: i32 = 150;
pub const JAM_PANEL_W: i32 = 122;
pub const JAM_PANEL_H: i32 = 342;
pub const JAM_STEMS_VISIBLE_ROWS: usize = 11;
pub const JAM_STEMS_GUTTER_W: i32 = 66;
pub const JAM_STEMS_HEADER_Y: i32 = 166;
pub const JAM_STEMS_HEADER_H: i32 = 18;
pub const JAM_STEMS_ROWS_Y: i32 = 186;
pub const JAM_STEMS_ROW_H: i32 = 26;
pub const JAM_STEMS_COLS: usize = 8;
pub const JAM_STEMS_COL_W: i32 = 58;

/// Scale dropdown opened from the JAM panel's scale button.
pub const JAM_SCALE_MENU_ROW_H: i32 = SCALE_MENU_ROW_H;

pub fn jam_scale_menu_rect() -> (i32, i32, i32, i32) {
    scale_menu_rect(ScaleMenuAnchor::Jam, crate::model::JAM_SCALES.len(), None)
}

pub fn jam_scale_menu_item_rect(index: usize) -> (i32, i32, i32, i32) {
    scale_menu_item_rect(
        ScaleMenuAnchor::Jam,
        crate::model::JAM_SCALES.len(),
        index,
        None,
    )
}

pub fn jam_scale_menu_hit(mx: i32, my: i32) -> Option<usize> {
    scale_menu_hit_row(
        ScaleMenuAnchor::Jam,
        crate::model::JAM_SCALES.len(),
        0,
        None,
        mx,
        my,
    )
}

// Song Arranger screen.
pub const ARR_GUTTER: i32 = 38;
pub const ARR_CELL_W: i32 = 80;
pub const ARR_VIEW_CHANNELS: usize = 8;
pub const ARR_HEADER_Y: i32 = 144;
pub const ARR_COLHEAD_Y: i32 = 160;
/// Channel header (CHxx + status flags on top, tall ROUTE/PAN icon buttons
/// below); the 16 slot rows still fit above `STATUS_Y` (194 + 16*20 = 514).
pub const ARR_ROWS_Y: i32 = 194;
// Retro header button geometry inside each 80px channel column: a cyan ROUTE
// button with an 8x8 sliders glyph and a magenta PAN button with a knob glyph.
pub const ARR_HEADER_BTN_Y: i32 = 10;
pub const ARR_HEADER_BTN_H: i32 = 22;
pub const ARR_ROUTE_BTN_X: i32 = 1;
pub const ARR_ROUTE_BTN_W: i32 = 47;
pub const ARR_PAN_BTN_X: i32 = 49;
pub const ARR_PAN_BTN_W: i32 = 31;
pub const ARR_ROW_H: i32 = 20;
pub const ARR_VISIBLE: usize = 16;
pub const ARR_SCROLL_X: i32 = MAIN_W - 8;
pub const ARR_SCROLL_Y: i32 = ARR_ROWS_Y;
pub const ARR_SCROLL_W: i32 = 7;
pub const ARR_SCROLL_H: i32 = ARR_VISIBLE as i32 * ARR_ROW_H;
pub const ARR_SLOT_MENU_W: i32 = 160;
pub const ARR_SLOT_MENU_HEADER_H: i32 = 14;
pub const ARR_SLOT_MENU_ROW_H: i32 = 14;
pub const ARR_SLOT_MENU_COUNT: usize = 10;

// Anchored per-channel PAN popup on the Arranger channel header.
pub const ARR_PAN_POPUP_W: i32 = 184;
pub const ARR_PAN_POPUP_H: i32 = 50;
pub const ARR_PAN_STEP: i32 = 4;

/// Outer rect of the PAN popup anchored below the channel header. `anchor_x`
/// is the left edge of the clicked PAN button; the rect is clamped to the
/// main editor width.
pub fn arr_pan_popup_rect(anchor_x: i32) -> (i32, i32, i32, i32) {
    let x = anchor_x.clamp(2, (MAIN_W - ARR_PAN_POPUP_W - 2).max(2));
    let y = (ARR_ROWS_Y + 2).clamp(CONTENT_Y, (STATUS_Y - ARR_PAN_POPUP_H - 2).max(CONTENT_Y));
    (x, y, ARR_PAN_POPUP_W, ARR_PAN_POPUP_H)
}

/// Horizontal pan slider inside the PAN popup: `(x, y, w, h)`.
pub fn arr_pan_slider_rect(anchor_x: i32) -> (i32, i32, i32, i32) {
    let (x, y, w, _) = arr_pan_popup_rect(anchor_x);
    (x + 6, y + 19, w - 12, 10)
}

/// Button geometry inside the PAN popup (L, C, R, -, +), in popup-local order.
pub fn arr_pan_button_rect(anchor_x: i32, index: usize) -> (i32, i32, i32, i32) {
    let (x, y, _, _) = arr_pan_popup_rect(anchor_x);
    let widths = [36, 36, 36, 28, 28];
    let index = index.min(widths.len() - 1);
    let mut bx = x + 6;
    for &bw in &widths[..index] {
        bx += bw + 2;
    }
    (bx, y + 33, widths[index], 12)
}

/// Map a pointer x coordinate over the PAN slider to a 0..=255 pan value.
pub fn arr_pan_slider_value(anchor_x: i32, mx: i32) -> u8 {
    let (sx, _, sw, _) = arr_pan_slider_rect(anchor_x);
    let span = (sw - 1).max(1) as f32;
    let t = ((mx - sx).clamp(0, sw - 1)) as f32 / span;
    (t * 255.0).round().clamp(0.0, 255.0) as u8
}

pub fn arr_slot_menu_rect(x: i32, y: i32) -> (i32, i32, i32, i32) {
    let h = ARR_SLOT_MENU_HEADER_H + ARR_SLOT_MENU_COUNT as i32 * ARR_SLOT_MENU_ROW_H + 2;
    let cx = x.clamp(2, (MAIN_W - ARR_SLOT_MENU_W - 2).max(2));
    let cy = y.clamp(CONTENT_Y, (STATUS_Y - h - 2).max(CONTENT_Y));
    (cx, cy, ARR_SLOT_MENU_W, h)
}

pub fn arr_slot_menu_hit(px: i32, py: i32, mx: i32, my: i32) -> Option<usize> {
    let (x, y, w, h) = arr_slot_menu_rect(px, py);
    if mx < x || mx >= x + w || my < y + ARR_SLOT_MENU_HEADER_H || my >= y + h - 1 {
        return None;
    }
    let idx = ((my - (y + ARR_SLOT_MENU_HEADER_H)) / ARR_SLOT_MENU_ROW_H) as usize;
    (idx < ARR_SLOT_MENU_COUNT).then_some(idx)
}
pub const LANE_PICKER_VISIBLE: usize = 12;
pub const LANE_PICKER_ROW_H: i32 = 16;
/// Folder song picker (opened from the top-bar song title).
pub const SONG_LIST_VISIBLE: usize = 12;
/// Rows of the Audio Monitor's output device picker.
pub const AUDIO_DEVICES_VISIBLE: usize = 8;
/// Rows of the Record Audio dialog's input device list.
pub const RECORD_DEVICES_VISIBLE: usize = 7;
/// Height of one input-device row in the Record Audio dialog.
pub const RECORD_DEVICE_ROW_H: i32 = 15;

/// Record Audio modal geometry for a device list of `device_count` entries
/// (plus the "System default" row).
pub fn record_modal_rect(device_count: usize) -> (i32, i32, i32, i32) {
    let w = 640;
    let rows = device_count + 1;
    let visible_rows = rows.min(RECORD_DEVICES_VISIBLE);
    let h = 372 - (RECORD_DEVICES_VISIBLE - visible_rows) as i32 * RECORD_DEVICE_ROW_H;
    let x = (crate::ui::fb::SCREEN_W as i32 - w) / 2;
    let y = (crate::ui::fb::SCREEN_H as i32 - h) / 2;
    (x, y, w, h)
}

/// Input-device list rectangle inside the Record Audio modal.
pub fn record_device_list_rect(device_count: usize) -> (i32, i32, i32, i32) {
    let (x, y, w, _) = record_modal_rect(device_count);
    let rows = device_count + 1;
    let visible_rows = rows.min(RECORD_DEVICES_VISIBLE);
    (
        x + 14,
        y + 56,
        w - 28,
        visible_rows as i32 * RECORD_DEVICE_ROW_H,
    )
}

/// Vertical scrollbar track for the Record Audio device list, when it
/// overflows.
pub fn record_device_scrollbar_rect(device_count: usize) -> Option<(i32, i32, i32, i32)> {
    let rows = device_count + 1;
    if rows <= RECORD_DEVICES_VISIBLE {
        return None;
    }
    let (lx, ly, lw, lh) = record_device_list_rect(device_count);
    Some((lx + lw - 8, ly + 1, 7, lh - 2))
}

/// Sample Slice modal geometry.
pub const SLICE_MODAL_W: i32 = 760;
pub const SLICE_MODAL_H: i32 = 440;

pub fn slice_modal_rect() -> (i32, i32, i32, i32) {
    let w = SLICE_MODAL_W;
    let h = SLICE_MODAL_H;
    let x = (crate::ui::fb::SCREEN_W as i32 - w) / 2;
    let y = (crate::ui::fb::SCREEN_H as i32 - h) / 2;
    (x, y, w, h)
}

/// Waveform preview rectangle inside the Slice modal (shared by rendering
/// and manual marker hit-testing).
pub fn slice_wave_rect() -> (i32, i32, i32, i32) {
    let (x, y, w, _) = slice_modal_rect();
    (x + 14, y + 37, w - 28, 122)
}

/// Height of the clickable slice bar strip at the top of the Slice waveform.
pub const SLICE_AUDITION_STRIP_H: i32 = 12;

/// Radius and center of the Slice dialog's continuous sensitivity knob.
pub const SLICE_SENS_KNOB_R: i32 = 16;
pub fn slice_sensitivity_knob_center() -> (i32, i32) {
    let (x, y, _, _) = slice_modal_rect();
    (x + 68, y + 216)
}
/// Hit/capture rect around the sensitivity knob (dial + value pill).
pub fn slice_sensitivity_knob_rect() -> (i32, i32, i32, i32) {
    let (cx, cy) = slice_sensitivity_knob_center();
    (cx - 30, cy - 26, 60, 64)
}
pub fn slice_sensitivity_knob_at(mx: i32, my: i32) -> bool {
    let (x, y, w, h) = slice_sensitivity_knob_rect();
    mx >= x && mx < x + w && my >= y && my < y + h
}

// Custom SID kit picker modal (560x316 centered): two columns of 12 SID presets.
pub const GRID_SID_MODAL_W: i32 = 560;
pub const GRID_SID_MODAL_H: i32 = 316;
pub const GRID_SID_ROWS: usize = 12;
pub const GRID_SID_COLS: usize = 2;
pub const GRID_SID_ROW_H: i32 = 15;

pub fn grid_sid_modal_rect() -> (i32, i32, i32, i32) {
    let w = GRID_SID_MODAL_W;
    let h = GRID_SID_MODAL_H;
    let x = (crate::ui::fb::SCREEN_W as i32 - w) / 2;
    let y = (crate::ui::fb::SCREEN_H as i32 - h) / 2;
    (x, y, w, h)
}

pub fn grid_sid_list_rect() -> (i32, i32, i32, i32) {
    let (x, y, w, _) = grid_sid_modal_rect();
    (
        x + 14,
        y + 40,
        w - 28,
        GRID_SID_ROWS as i32 * GRID_SID_ROW_H,
    )
}

// GRID LOOM3 preset picker modal (340x256 centered): built-in + custom presets.
pub const GRID_ACID_PRESET_MODAL_W: i32 = 340;
pub const GRID_ACID_PRESET_MODAL_H: i32 = 256;
pub const GRID_ACID_PRESET_VISIBLE: usize = 12;
pub const GRID_ACID_PRESET_ROW_H: i32 = 15;

pub fn grid_acid_preset_modal_rect() -> (i32, i32, i32, i32) {
    let w = GRID_ACID_PRESET_MODAL_W;
    let h = GRID_ACID_PRESET_MODAL_H;
    let x = (crate::ui::fb::SCREEN_W as i32 - w) / 2;
    let y = (crate::ui::fb::SCREEN_H as i32 - h) / 2;
    (x, y, w, h)
}

// GRID instrument picker modal (380x256 centered): click a GRID name in the
// header to open, click a row to switch.
pub const GRID_SELECT_MODAL_W: i32 = 380;
pub const GRID_SELECT_MODAL_H: i32 = 256;
pub const GRID_SELECT_VISIBLE: usize = 12;
pub const GRID_SELECT_ROW_H: i32 = 15;

pub fn grid_select_modal_rect() -> (i32, i32, i32, i32) {
    let w = GRID_SELECT_MODAL_W;
    let h = GRID_SELECT_MODAL_H;
    let x = (crate::ui::fb::SCREEN_W as i32 - w) / 2;
    let y = (crate::ui::fb::SCREEN_H as i32 - h) / 2;
    (x, y, w, h)
}

// Starter Kit layer picker modal (560x378 centered): scrollable 20-row list.
pub const STARTER_LAYER_MODAL_W: i32 = 560;
pub const STARTER_LAYER_VISIBLE: usize = 20;
pub const STARTER_LAYER_ROW_H: i32 = 14;
pub const STARTER_LAYER_MODAL_H: i32 = 378;

pub fn starter_layer_modal_rect() -> (i32, i32, i32, i32) {
    let w = STARTER_LAYER_MODAL_W;
    let h = STARTER_LAYER_MODAL_H;
    let x = (crate::ui::fb::SCREEN_W as i32 - w) / 2;
    let y = (crate::ui::fb::SCREEN_H as i32 - h) / 2;
    (x, y, w, h)
}

pub fn starter_layer_list_rect() -> (i32, i32, i32, i32) {
    let (x, y, w, _) = starter_layer_modal_rect();
    (
        x + 14,
        y + 38,
        w - 28 - 10,
        STARTER_LAYER_VISIBLE as i32 * STARTER_LAYER_ROW_H,
    )
}

pub fn starter_layer_scrollbar_rect() -> (i32, i32, i32, i32) {
    let (x, y, w, _) = starter_layer_modal_rect();
    (
        x + w - 14 - 7,
        y + 39,
        7,
        STARTER_LAYER_VISIBLE as i32 * STARTER_LAYER_ROW_H - 2,
    )
}

pub const SONG_LIST_ROW_H: i32 = 18;

/// Folder song picker modal (520x350, centered).
pub fn song_list_modal_rect() -> (i32, i32, i32, i32) {
    let w = 520;
    let h = 350;
    (
        (crate::ui::fb::SCREEN_W as i32 - w) / 2,
        (crate::ui::fb::SCREEN_H as i32 - h) / 2,
        w,
        h,
    )
}

/// Vertical scrollbar track for the folder song picker when the list
/// overflows (shared by rendering and mouse hit-testing).
pub fn song_list_scrollbar_rect() -> (i32, i32, i32, i32) {
    let (x, y, w, _) = song_list_modal_rect();
    let lx = x + 10;
    let ly = y + 84;
    let lw = w - 20;
    let lh = SONG_LIST_VISIBLE as i32 * SONG_LIST_ROW_H;
    (lx + lw - 8, ly + 1, 7, lh - 2)
}
/// Import notes dialog (S3M/IT/SID conversion notes).
pub const IMPORT_NOTES_WRAP: usize = 74;
pub const IMPORT_NOTES_VISIBLE: usize = 22;

// Sound Lab modal (760x460 centered): left preset list matches the right
// panel's height exactly (20 rows x 19 px = 380 px).
pub const SOUND_LAB_PRESET_VISIBLE: usize = 20;
pub const SOUND_LAB_PRESET_ROW_H: i32 = 19;
pub const SOUND_LAB_PRESET_X: i32 = 110;
pub const SOUND_LAB_PRESET_Y: i32 = 64;
pub const SOUND_LAB_PRESET_W: i32 = 190;
pub const SOUND_LAB_PRESET_H: i32 = 380;
pub const SOUND_LAB_SCROLL_X: i32 = 289;
pub const SOUND_LAB_SCROLL_Y: i32 = 65;
pub const SOUND_LAB_SCROLL_W: i32 = 7;
pub const SOUND_LAB_SCROLL_H: i32 = 378;

/// Clamp a list viewport offset so `selected` stays visible.
pub fn visible_scroll_offset(
    offset: usize,
    selected: usize,
    total: usize,
    visible: usize,
) -> usize {
    let max_scroll = total.saturating_sub(visible);
    let mut s = offset.min(max_scroll);
    if total > 0 {
        if selected < s {
            s = selected;
        } else if selected >= s + visible {
            s = selected + 1 - visible;
        }
    }
    s.min(max_scroll)
}

// Scrollbar geometry (shared by rendering and mouse hit-testing) and helpers.
pub const SIDEBAR_INSTRUMENTS_ROW_H: i32 = 9;
pub const PATTERN_ROWS_SCROLL_X: i32 = MAIN_W - 8;
pub const PATTERN_ROWS_SCROLL_W: i32 = 8;
pub const PATTERN_ROWS_SCROLL_H: i32 = PAT_VISIBLE_ROWS as i32 * PAT_ROW_H;

pub const DECK_ORDER_SCROLL_X: i32 = DECK_ORDER_X + DECK_ORDER_W - 11;
pub const DECK_ORDER_SCROLL_Y: i32 = DECK_ORDER_Y;
pub const DECK_ORDER_SCROLL_W: i32 = 7;
pub const DECK_ORDER_SCROLL_H: i32 = DECK_ORDER_VISIBLE as i32 * DECK_ORDER_ROW_H;

pub const ORDERS_SCROLL_X: i32 = 238;
pub const ORDERS_SCROLL_Y: i32 = 162;
pub const ORDERS_SCROLL_W: i32 = 7;
pub const ORDERS_SCROLL_H: i32 = ORDERS_VISIBLE as i32 * ORDERS_ROW_H;

pub const SIDEBAR_INSTRUMENTS_SCROLL_X: i32 = SIDEBAR_X + 2 + (SIDEBAR_W - 4) - 10;
pub const SIDEBAR_INSTRUMENTS_SCROLL_Y: i32 = SIDEBAR_INSTRUMENTS_Y + 12;
pub const SIDEBAR_INSTRUMENTS_SCROLL_W: i32 = 7;
pub const SIDEBAR_INSTRUMENTS_SCROLL_H: i32 =
    SIDEBAR_INSTRUMENTS_VISIBLE as i32 * SIDEBAR_INSTRUMENTS_ROW_H;

// File browser modal (720x400 centered) inner list scrollbar.
/// File browser: list is narrowed to make room for the bookmarks panel.
pub const FILE_BOOKMARK_X: i32 = 660;
pub const FILE_BOOKMARK_W: i32 = 170;
pub const FILE_BOOKMARK_ROWS: usize = 12;
pub const FILE_SCROLL_X: i32 = 650;
pub const FILE_SCROLL_Y: i32 = 107;
pub const FILE_SCROLL_W: i32 = 7;
pub const FILE_SCROLL_H: i32 = 278;

// Routing & automation modal (780x440 centered): channel list and scrollbar.
pub const ROUTING_W: i32 = 780;
pub const ROUTING_H: i32 = 440;
pub const ROUTING_X: i32 = (crate::ui::fb::SCREEN_W as i32 - ROUTING_W) / 2;
pub const ROUTING_Y: i32 = (crate::ui::fb::SCREEN_H as i32 - ROUTING_H) / 2;
pub const ROUTING_LIST_X: i32 = ROUTING_X + 16;
pub const ROUTING_LIST_Y: i32 = ROUTING_Y + 54;
pub const ROUTING_LIST_W: i32 = 246;
pub const ROUTING_LIST_H: i32 = 334;
pub const ROUTING_VISIBLE_CHANNELS: usize = 12;
pub const ROUTING_CH_ROW_H: i32 = 22;
pub const ROUTING_CH_SCROLL_X: i32 = ROUTING_LIST_X + ROUTING_LIST_W - 12;
pub const ROUTING_CH_SCROLL_Y: i32 = ROUTING_LIST_Y + 34;
pub const ROUTING_CH_SCROLL_W: i32 = 8;
pub const ROUTING_CH_SCROLL_H: i32 = ROUTING_VISIBLE_CHANNELS as i32 * ROUTING_CH_ROW_H - 2;

// CHANNELS tab rotary knob rack (3 columns x 2 rows, GRID knob style).
pub const ROUTING_KNOB_R: i32 = 20;
pub const ROUTING_KNOB_X0: i32 = ROUTING_X + 274 + 82;
pub const ROUTING_KNOB_PITCH_X: i32 = 163;
pub const ROUTING_KNOB_CY: i32 = ROUTING_Y + 54 + 70;
pub const ROUTING_KNOB_PITCH_Y: i32 = 92;

/// Center X of routing channel knob `idx` (0..6).
pub fn routing_knob_cx(idx: usize) -> i32 {
    ROUTING_KNOB_X0 + (idx % 3) as i32 * ROUTING_KNOB_PITCH_X
}

/// Center Y of routing channel knob `idx` (0..6).
pub fn routing_knob_cy(idx: usize) -> i32 {
    ROUTING_KNOB_CY + (idx / 3) as i32 * ROUTING_KNOB_PITCH_Y
}

/// Hit/capture rect around a routing knob (label + dial + value pill).
pub fn routing_knob_rect(idx: usize) -> (i32, i32, i32, i32) {
    let cx = routing_knob_cx(idx);
    let cy = routing_knob_cy(idx);
    (
        cx - 36,
        cy - ROUTING_KNOB_R - 16,
        72,
        2 * ROUTING_KNOB_R + 52,
    )
}

/// Hit-test the six CHANNELS tab routing knobs.
pub fn routing_knob_at(mx: i32, my: i32) -> Option<usize> {
    (0..6).find(|&idx| {
        let (x, y, w, h) = routing_knob_rect(idx);
        mx >= x && mx < x + w && my >= y && my < y + h
    })
}

// Lane picker modal (480x300 centered) inner list scrollbar.
pub const LANE_PICKER_SCROLL_X: i32 = 699;
pub const LANE_PICKER_SCROLL_Y: i32 = 157;
pub const LANE_PICKER_SCROLL_W: i32 = 7;
pub const LANE_PICKER_SCROLL_H: i32 = 190;

/// Thumb `(absolute top, length)` matching `Frame::scrollbar_v` drawing math.
pub fn vscroll_thumb(y: i32, h: i32, total: usize, visible: usize, offset: usize) -> (i32, i32) {
    let track = (h - 2).max(1) as f32;
    let max_off = total.saturating_sub(visible);
    if total == 0 || max_off == 0 {
        return (y + 1, (h - 2).max(1));
    }
    let thumb_len = (((visible as f32 / total as f32) * track).max(8.0) as i32).min(h - 2);
    let pos = (offset.min(max_off) as f32 / max_off as f32) * (track - thumb_len as f32);
    (y + 1 + pos as i32, thumb_len)
}

/// Resolve a desired thumb top back into a scroll offset.
pub fn vscroll_offset_for_thumb(
    y: i32,
    h: i32,
    total: usize,
    visible: usize,
    thumb_top: i32,
) -> usize {
    let track = (h - 2).max(1) as f32;
    let max_off = total.saturating_sub(visible);
    if total == 0 || max_off == 0 {
        return 0;
    }
    let thumb_len = (((visible as f32 / total as f32) * track).max(8.0) as i32).min(h - 2);
    let span = (track - thumb_len as f32).max(1.0);
    let rel = (thumb_top - (y + 1)) as f32;
    ((rel.clamp(0.0, span) / span) * max_off as f32).round() as usize
}
