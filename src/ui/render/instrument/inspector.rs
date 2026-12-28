//! Adaptive selected-layer inspector for the Instrument editor.

use super::*;

pub(super) fn draw_instrument_inspector(
    f: &mut Frame,
    app: &App,
    eng: &Engine,
    ins: &Instrument,
    legacy_sid: bool,
    spots: &mut Vec<Hotspot>,
) {
    // Adaptive selected-layer inspector.
    f.fill(
        INS_INSPECT_X,
        INS_INSPECT_Y,
        INS_INSPECT_W,
        INS_INSPECT_H,
        0x070D1A,
    );
    f.rect(
        INS_INSPECT_X,
        INS_INSPECT_Y,
        INS_INSPECT_W,
        INS_INSPECT_H,
        PANEL_LINE_DIM,
    );
    let ix = INS_INSPECT_X + 4;
    let iy = INS_INSPECT_Y + 4;
    let smp = if legacy_sid {
        None
    } else {
        ins.samples.get(app.selected_sample)
    };
    let edit_y = 338;
    let edit_w = INS_INSPECT_W - 8;
    let primary_button = |f: &mut Frame, spots: &mut Vec<Hotspot>, label: &str| {
        f.button(ix, edit_y, edit_w, 16, label, YELLOW, 0x000044, true);
        spot(
            spots,
            ix,
            edit_y,
            edit_w,
            16,
            Action::OpenSelectedLayerEditor,
        );
    };

    if legacy_sid {
        f.text_lim(ix, iy, "LAYER 00  SID PATCH", LGREEN, 26);
        f.hline(ix, iy + 11, edit_w, PANEL_LINE_DIM);
        f.text_lim(ix, 208, "Legacy SID patch instrument.", LGRAY, 26);
        f.text_lim(ix, 224, "Open Sound Lab to edit it.", 0x6688AA, 26);
        primary_button(f, spots, "EDIT PATCH [Enter]");
    } else if let Some(s) = smp {
        if let Some(gen) = s.generator.as_deref() {
            let model = gen.model;
            let gc = generator_color(model);
            f.text_lim(
                ix,
                iy,
                &format!(
                    "LAYER {:02X}  {}",
                    app.selected_sample,
                    generator_long_label(model)
                ),
                gc,
                26,
            );
            f.hline(ix, iy + 11, edit_w, PANEL_LINE_DIM);
            f.text_lim(ix, 208, &format!("MODEL  {}", model.label()), LGRAY, 26);
            let ctrls = gen.controls();
            for i in 0..3 {
                if let Some(c) = ctrls.get(i) {
                    let value = gen.get_param(c.param);
                    let txt = format!(
                        "{}: {}",
                        c.label,
                        crate::synth::format_param(c.param, value)
                    );
                    f.text_lim(ix, 224 + i as i32 * 14, &txt, 0x9DB8CC, 26);
                }
            }
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                ix,
                274,
                "VOL",
                ix + 26,
                272,
                28,
                NumField::SmpVolume,
                2,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                ix + 66,
                274,
                "FIN",
                ix + 92,
                272,
                28,
                NumField::SmpFinetune,
                2,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                ix,
                292,
                "PAN",
                ix + 26,
                290,
                36,
                NumField::SmpPanning,
                3,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                ix + 72,
                292,
                "REL",
                ix + 98,
                290,
                28,
                NumField::SmpRelNote,
                4,
            );
            f.text_lim(ix, 308, "Patch: edit in Sound Lab.", 0x6688AA, 26);
            f.text_lim(ix, 321, "Mix fields are per layer.", 0x6688AA, 26);
            primary_button(f, spots, "EDIT PATCH [Enter]");
        } else {
            f.text_lim(
                ix,
                iy,
                &format!("LAYER {:02X}  AUDIO SAMPLE", app.selected_sample),
                LBLUE,
                26,
            );
            f.hline(ix, iy + 11, edit_w, PANEL_LINE_DIM);
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                ix,
                208,
                "VOL",
                ix + 26,
                206,
                28,
                NumField::SmpVolume,
                2,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                ix + 62,
                208,
                "FIN",
                ix + 88,
                206,
                28,
                NumField::SmpFinetune,
                2,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                ix + 124,
                208,
                "PAN",
                ix + 150,
                206,
                36,
                NumField::SmpPanning,
                3,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                ix,
                226,
                "REL",
                ix + 26,
                224,
                28,
                NumField::SmpRelNote,
                4,
            );
            let loop_label = s.loop_type.label();
            f.text(ix + 62, 226, "LOOP", DGRAY);
            f.button(
                ix + 98,
                222,
                52,
                14,
                loop_label,
                LGRAY,
                0x000066,
                s.loop_type != LoopType::None,
            );
            spot(spots, ix + 98, 222, 52, 14, Action::SampleLoopCycle);

            f.text(ix, 244, "BITS", DGRAY);
            f.button(
                ix + 34,
                240,
                34,
                14,
                &format!("{}", s.bits),
                LGRAY,
                0x000066,
                false,
            );
            spot(spots, ix + 34, 240, 34, 14, Action::SampleBitsCycle);
            let frames_txt = format!(
                "FRAMES {}{}",
                s.frames(),
                if s.is_stereo() { " ST" } else { "" }
            );
            f.text_lim(ix + 74, 244, &frames_txt, LGRAY, 17);
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                ix,
                262,
                "START",
                ix + 42,
                260,
                58,
                NumField::SmpLoopStart,
                6,
            );
            draw_edit_field(
                f,
                spots,
                app,
                eng,
                ix + 108,
                262,
                "LEN",
                ix + 134,
                260,
                58,
                NumField::SmpLoopLength,
                6,
            );
            f.text_lim(ix, 282, "VOL/PAN/REL are per layer.", 0x6688AA, 26);
            f.text_lim(ix, 296, "Loop fields are per layer.", 0x6688AA, 26);
            primary_button(f, spots, "EDIT SAMPLE [Enter]");
        }
    } else {
        f.text_lim(ix, iy, "NO LAYER SELECTED", DGRAY, 26);
        f.hline(ix, iy + 11, edit_w, PANEL_LINE_DIM);
        f.text_lim(ix, 208, "Import audio or press New", LGRAY, 26);
        f.text_lim(ix, 222, "to add Synth, Drum, FX,", LGRAY, 26);
        f.text_lim(ix, 236, "SID or LOOM3.", LGRAY, 26);
        f.text_lim(ix, 254, "Starter Kit adds sounds.", 0x6688AA, 26);
        f.button(ix, edit_y, edit_w, 16, "NEW LAYER", YELLOW, 0x000044, true);
        spot(spots, ix, edit_y, edit_w, 16, Action::SampleNew);
    }
}
