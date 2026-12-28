//! Instrument editor rendering: top bar, envelope/map panel, layer workspace,
//! adaptive layer inspector, preview strip and bottom panel.

use super::*;

mod inspector;
mod layers;
mod left;
mod top;

fn sample_badge(s: &Sample) -> (&'static str, u32) {
    match s.generator.as_deref().map(|g| g.model) {
        Some(crate::synth::SoundModel::Synth) => ("SY", LCYAN),
        Some(crate::synth::SoundModel::Drum) => ("DR", LCYAN),
        Some(crate::synth::SoundModel::Fx) => ("FX", LCYAN),
        Some(crate::synth::SoundModel::Sid) => ("SD", LGREEN),
        Some(crate::synth::SoundModel::Acid) => ("L3", 0xFF8833),
        None => ("AU", WHITE),
    }
}

fn generator_long_label(model: crate::synth::SoundModel) -> &'static str {
    match model {
        crate::synth::SoundModel::Synth => "SYNTH GENERATOR",
        crate::synth::SoundModel::Drum => "DRUM GENERATOR",
        crate::synth::SoundModel::Fx => "FX GENERATOR",
        crate::synth::SoundModel::Sid => "CHIPTUNE / SID",
        crate::synth::SoundModel::Acid => "LOOM3 ACID",
    }
}

fn generator_color(model: crate::synth::SoundModel) -> u32 {
    match model {
        crate::synth::SoundModel::Synth
        | crate::synth::SoundModel::Drum
        | crate::synth::SoundModel::Fx => LCYAN,
        crate::synth::SoundModel::Sid => LGREEN,
        crate::synth::SoundModel::Acid => 0xFF8833,
    }
}

pub(super) fn draw_instrument(f: &mut Frame, app: &App, eng: &Engine, spots: &mut Vec<Hotspot>) {
    let module = &eng.module;
    let ins_num = app.current_instrument_number();
    let ins = &module.instruments[(ins_num - 1) as usize];
    let legacy_sid = ins.sid.is_some();

    top::draw_instrument_top_bar(f, ins_num, ins, spots);
    left::draw_instrument_left_panel(f, app, eng, ins, spots);
    layers::draw_instrument_layers(f, app, ins, spots);
    inspector::draw_instrument_inspector(f, app, eng, ins, legacy_sid, spots);

    // Layer action toolbar.
    let ty = INS_TOOLBAR_Y;
    let toolbar: [(&str, i32, i32, Action); 7] = [
        ("New", 262, 34, Action::SampleNew),
        ("Import", 299, 52, Action::SampleImport),
        ("Record", 354, 52, Action::OpenAudioRecord),
        ("Name", 409, 48, Action::RenameSample),
        ("Dup Layer", 460, 76, Action::SampleDuplicate),
        ("Delete", 539, 52, Action::SampleDelete),
        ("To New INS", 594, 84, Action::MoveSampleNewInstrument),
    ];
    for (label, tx, tw, action) in toolbar {
        f.button(tx, ty, tw, 14, label, LGRAY, 0x000066, false);
        spot(spots, tx, ty, tw, 14, action);
    }
}

pub(super) fn draw_preview_waveform(
    f: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    smp: &Sample,
    selection: Option<(usize, usize)>,
    play_frame: Option<f64>,
) {
    if w <= 0 || h <= 0 || smp.data.is_empty() {
        return;
    }
    let len = smp.frames();
    f.fill(x, y, w, h, 0x000810);
    // Loop region background.
    if smp.has_valid_loop() {
        let x0 = sample_to_px(smp.loop_start as usize, len, x, w).clamp(x, x + w - 1);
        let x1 = sample_to_px(smp.loop_end(), len, x, w).clamp(x, x + w - 1);
        let (a, b) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        f.fill(a, y, (b - a).max(1), h, 0x0A2038);
    }
    // Selection background (normally empty on F3, kept in sync with F4).
    if let Some((a, b)) = selection {
        if b > a && b <= len {
            let x0 = sample_to_px(a, len, x, w).clamp(x, x + w - 1);
            let x1 = sample_to_px(b, len, x, w).clamp(x, x + w - 1);
            f.fill(x0.min(x1), y, (x1 - x0).abs().max(1), h, 0x272600);
        }
    }
    // Subtle grid + center/quarter lines.
    for k in 1..8 {
        f.vline(x + k * w / 8, y, h, 0x0E1E32);
    }
    let cy = y + h / 2;
    f.hline(x, cy, w, 0x183654);
    f.hline(x, y + h / 4, w, 0x0A182A);
    f.hline(x, y + 3 * h / 4, w, 0x0A182A);

    // Two-tone min/max waveform: muted teal body with bright cyan peak edges.
    let amp = (h as f32 / 2.0 - 2.0).max(1.0);
    for px in 0..w {
        let start = px as usize * len / w as usize;
        let mut end = (px as usize + 1) * len / w as usize;
        if end <= start {
            end = (start + 1).min(len);
        }
        if start >= len {
            break;
        }
        let mut mn = f32::INFINITY;
        let mut mx = f32::NEG_INFINITY;
        let ch = smp.channels();
        let raw = smp.data.raw();
        for i in start..end.min(len) {
            let v = if ch == 2 {
                (raw[i * 2] + raw[i * 2 + 1]) * 0.5
            } else {
                raw[i]
            };
            if v < mn {
                mn = v;
            }
            if v > mx {
                mx = v;
            }
        }
        if !mn.is_finite() {
            continue;
        }
        let y0 = cy - (mx.clamp(-1.0, 1.0) * amp).round() as i32;
        let y1 = cy - (mn.clamp(-1.0, 1.0) * amp).round() as i32;
        let (ya, yb) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        if yb - ya >= 2 {
            f.vline(x + px, ya + 1, yb - ya - 1, 0x187E8E);
            f.pixel(x + px, ya, LCYAN);
            f.pixel(x + px, yb, LCYAN);
        } else {
            f.vline(x + px, ya, yb - ya + 1, LCYAN);
        }
    }

    // Loop boundary markers (dashed) on top of waveform.
    if smp.has_valid_loop() {
        let x0 = sample_to_px(smp.loop_start as usize, len, x, w).clamp(x, x + w - 1);
        let x1 = sample_to_px(smp.loop_end(), len, x, w).clamp(x, x + w - 1);
        for yy in (y..y + h).step_by(3) {
            f.pixel(x0, yy, LBLUE);
            f.pixel(x1, yy, LBLUE);
        }
        f.fill(x0.saturating_sub(1).max(x), y, 3, 3, LBLUE);
        f.fill(x1.saturating_sub(1).max(x), y, 3, 3, LBLUE);
    }

    // Selection edges.
    if let Some((a, b)) = selection {
        if b > a && b <= len {
            let x0 = sample_to_px(a, len, x, w).clamp(x, x + w - 1);
            let x1 = sample_to_px(b, len, x, w).clamp(x, x + w - 1);
            f.vline(x0, y, h, YELLOW);
            f.vline(x1, y, h, YELLOW);
        }
    }

    // Animated playhead.
    if let Some(pos) = play_frame {
        let frac = (pos / len as f64).clamp(0.0, 0.999_999);
        let px = x + (frac * (w - 1) as f64).round() as i32;
        let px = px.clamp(x, x + w - 1);
        // Dark 1px shadow, then bright line and a top cap.
        if px + 1 < x + w {
            f.vline(px + 1, y, h, 0x4A3D00);
        }
        f.vline(px, y, h, YELLOW);
        f.fill((px - 2).max(x), y, 5.min(x + w - (px - 2).max(x)), 3, WHITE);
    }
}

pub(super) fn draw_instrument_bottom(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    spots: &mut Vec<Hotspot>,
) {
    let module = &eng.module;
    let ins_num = app.current_instrument_number();
    let ins = &module.instruments[(ins_num - 1) as usize];
    let x = 4;
    let y = BOTTOM_PANEL_Y;
    let w = MAIN_W - 8;
    let h = BOTTOM_PANEL_H;
    let smp = ins.samples.get(app.selected_sample);
    let title_name = smp
        .map(|s| {
            if s.name.is_empty() {
                "(unnamed)"
            } else {
                s.name.as_str()
            }
        })
        .unwrap_or("(no sample)");
    f.panel(
        x,
        y,
        w,
        h,
        &format!(
            "LAYER PREVIEW  SMP {:02X}  {}",
            app.selected_sample,
            take_chars(title_name, 22)
        ),
        YELLOW,
    );
    let wx = PREVIEW_WAVE_X;
    let ww = PREVIEW_WAVE_W;
    match smp {
        Some(s) if !s.data.is_empty() => {
            let len = s.frames();
            let sel = app.wave_sel.filter(|(a, b)| *b <= len && b > a);
            let play_pos = eng.preview_sample_pos(ins_num, app.selected_sample);
            let playing = play_pos.is_some();
            let cursor_frame = app.preview_cursor_frame(ins_num, app.selected_sample, len);
            let frame_no = if playing {
                play_pos.unwrap_or(0.0).round() as usize
            } else {
                cursor_frame.unwrap_or(0)
            };
            // Show a persistent needle while paused too (at the cursor, or at
            // frame 0 before any scrub/play).
            let shown_pos = play_pos.unwrap_or(frame_no as f64);
            let loop_txt = if s.has_valid_loop() {
                format!(
                    "LOOP {} {}+{}",
                    s.loop_type.label(),
                    s.loop_start,
                    s.loop_length
                )
            } else {
                "ONE-SHOT".to_string()
            };
            let pct = ((frame_no as f64 / len as f64) * 100.0).round() as i32;
            let info = format!(
                "{}  FRAME {:05}/{} ({:3}%)  {}",
                if playing { "PLAY" } else { "READY" },
                frame_no.min(len.saturating_sub(1)),
                len,
                pct,
                loop_txt
            );
            let bw = 100;
            let edit_w = 104;
            let edit_x = wx + ww - edit_w;
            let bx = edit_x - 6 - bw;
            let by = y + 12;
            f.text_lim(
                wx,
                y + 14,
                &info,
                if playing { YELLOW } else { LGRAY },
                ((bx - 8 - wx) / 8).max(8) as usize,
            );
            f.button(
                bx,
                by,
                bw,
                13,
                if playing {
                    "PAUSE [Space]"
                } else {
                    "PLAY [Space]"
                },
                WHITE,
                0x000066,
                playing,
            );
            spot(spots, bx, by, bw, 13, Action::ToggleSamplePreview);
            f.button(
                edit_x,
                by,
                edit_w,
                13,
                "EDIT [Enter]",
                WHITE,
                0x000066,
                false,
            );
            spot(
                spots,
                edit_x,
                by,
                edit_w,
                13,
                Action::OpenSelectedLayerEditor,
            );

            let wy = PREVIEW_WAVE_Y;
            let wh = PREVIEW_WAVE_H;
            f.fill(wx, wy, ww, wh, 0x000810);
            draw_preview_waveform(f, wx + 1, wy + 1, ww - 2, wh - 2, s, sel, Some(shown_pos));
            f.rect(wx, wy, ww, wh, PANEL_LINE_DIM);
            // LMB click/drag moves the playhead; Space plays/pauses.
            spot(spots, wx, wy, ww, wh, Action::PreviewScrub);
        }
        Some(_) => {
            let edit_w = 104;
            let edit_x = wx + ww - edit_w;
            f.button(
                edit_x,
                y + 12,
                edit_w,
                13,
                "EDIT [Enter]",
                WHITE,
                0x000066,
                false,
            );
            spot(
                spots,
                edit_x,
                y + 12,
                edit_w,
                13,
                Action::OpenSelectedLayerEditor,
            );
            let wy = PREVIEW_WAVE_Y;
            let wh = PREVIEW_WAVE_H;
            f.fill(wx, wy, ww, wh, 0x000810);
            f.rect(wx, wy, ww, wh, PANEL_LINE_DIM);
            f.text_center(wx + ww / 2, wy + wh / 2 - 4, "EMPTY SAMPLE", DGRAY);
        }
        None => {
            let wy = y + 14;
            let wh = h - 20;
            f.fill(wx, wy, ww, wh, 0x000810);
            f.rect(wx, wy, ww, wh, PANEL_LINE_DIM);
            f.text_center(wx + ww / 2, wy + wh / 2 - 8, "NO SAMPLE SELECTED", DGRAY);
            f.text_center(
                wx + ww / 2,
                wy + wh / 2 + 6,
                "Use the LAYERS list above, or Import audio",
                0x446688,
            );
        }
    }
}
