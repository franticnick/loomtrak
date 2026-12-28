//! Context-help topic content (static map pins, guide items, keys and details).

use crate::ui::context_help::*;

pub(crate) static AUDIO_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.10,
        "AUDIO MONITOR HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.07, 1.00, 0.14, "DSP LOAD / OUT PEAK", Tone::Panel),
    b(
        0.00,
        0.24,
        1.00,
        0.13,
        "LIMITER STATUS / COUNTERS",
        Tone::Accent,
    ),
    b(
        0.00,
        0.39,
        1.00,
        0.25,
        "LIMITER / CEILING / MSTR / RESET",
        Tone::Panel,
    ),
    b(
        0.00,
        0.65,
        1.00,
        0.13,
        "OUTPUT DEVICE / BUFFER / REC OFFSET",
        Tone::Accent,
    ),
    b(0.00, 0.80, 1.00, 0.20, "ADVICE + CLOSE", Tone::Header),
];
pub(crate) static AUDIO_ITEMS: &[HelpItem] = &[
    i("Header", "AUDIO MONITOR & LIMITER opens from the right-sidebar AUDIO strip (or `--dialog audio`); `?` or F1 opens this help."),
    i("DSP & peak meters", "DSP: engine render time / audio buffer (green/yellow/red by load). PEAK: held pre-limiter peak, refreshed 8x/s; green while the limiter protects, yellow if bypassed, red on hard clips."),
    i("Protection & counters", "Limiter ON/OFF, ceiling, live gain reduction. L counts frames above the ceiling while limiting; C counts frames over 0 dBFS hard-clamped while bypassed."),
    i("Settings", "Toggle limiter (L), pick ceiling -0.2 / -1 / -3 / -6 dBFS, lower master by 5% manually (M), or reset counters (R)."),
    i("Output, buffer & offset", "DEVICE (D) picks the output; BUFFER picks AUTO/512/1024/2048/4096 frames live (B cycles, remembered). REC OFFSET shifts live-recorded MIDI notes (- / + / 0) over automatic latency compensation."),
    i("Advice + close", "Warnings flag hard clips, high DSP load or heavy limiting; Esc, Enter or CLOSE returns to the screen."),
];
pub(crate) static AUDIO_KEYS: &[HelpKey] = &[
    k("L", "Toggle limiter on / off"),
    k("Left / Right", "Cycle ceiling preset"),
    k("M", "Lower master volume 5%"),
    k("R", "Reset limiter/clip counters"),
    k("D / B", "Output device / cycle buffer"),
    k("- / + / 0", "Record offset -5/+5/reset"),
    k("Esc / Enter", "Close audio monitor"),
    k("F1 / ?", "Contextual help"),
];

pub(crate) static AUDIO_DEVICES_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.08,
        "AUDIO OUTPUT DEVICE HEADER + ?",
        Tone::Header,
    ),
    b(0.00, 0.08, 1.00, 0.08, "CURRENT OUTPUT", Tone::Accent),
    b(
        0.00,
        0.16,
        1.00,
        0.56,
        "DEVICE LIST (click = use)",
        Tone::Panel,
    ),
    b(
        0.00,
        0.74,
        1.00,
        0.26,
        "RESULT / RESCAN / CLOSE",
        Tone::Header,
    ),
];
pub(crate) static AUDIO_DEVICES_ITEMS: &[HelpItem] = &[
    i("Header", "AUDIO OUTPUT DEVICE picks where LoomTrak plays; opened from the Audio Monitor with D (or `--dialog devices`); `?` or F1 opens this help."),
    i("Current output", "Device, sample rate, channels, sample format and buffer of the running stream, or the reason audio is silent."),
    i("Device list", "Row 0 follows the system default; * marks the device in use. Click a row or press Enter to switch. Playback continues on the old stream until the new one runs, so a bad choice never interrupts audio."),
    i("Result + footer", "Outcome of the last switch above the footer. RESCAN (R) lists devices plugged in later; CLOSE or Esc returns to the Audio Monitor. The choice is remembered for the next start."),
];
pub(crate) static AUDIO_DEVICES_KEYS: &[HelpKey] = &[
    k("Up / Down", "Move highlight"),
    k("Enter / click", "Switch to highlighted device"),
    k("Home / End", "First / last row"),
    k("R", "Rescan devices"),
    k("Esc", "Back to audio monitor"),
    k("F1 / ?", "Contextual help"),
];

pub(crate) static RECORD_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.10,
        "RECORD AUDIO HEADER + ?",
        Tone::Header,
    ),
    b(
        0.00,
        0.12,
        1.00,
        0.30,
        "INPUT DEVICE LIST + RESCAN",
        Tone::Panel,
    ),
    b(
        0.00,
        0.44,
        1.00,
        0.16,
        "LIVE L/R METERS / TIME / MESSAGE",
        Tone::Accent,
    ),
    b(
        0.00,
        0.60,
        1.00,
        0.18,
        "DESTINATION: NEW / CURRENT INSTRUMENT",
        Tone::Panel,
    ),
    b(
        0.00,
        0.79,
        1.00,
        0.21,
        "START/STOP + CLOSE + HINTS",
        Tone::Header,
    ),
];
pub(crate) static RECORD_ITEMS: &[HelpItem] = &[
    i("Header", "Opened from the Sample editor Record button (`--dialog record` shows it too). The input line lists the open device, rate and mono/stereo layout, or why no stream is open; `?` or F1 opens this help."),
    i("Input device", "Row 0 follows the system default; the other rows list host inputs. Click or press Up/Down to switch (the stream reopens); RESCAN (R) refreshes the list for newly plugged devices."),
    i("Meters & message", "LIVE L/R peaks, elapsed time and frame count update while armed. The line above shows ready, recording or error messages; a backend input error stops the take and closes the stream."),
    i("Destination", "NEW INSTRUMENT creates a fresh instrument with the take; CURRENT INSTRUMENT appends it as a new sample on the selected instrument (up to 16 samples). SLICE AFTER (S, default ON) opens the Slice planner on the new sample after stopping; all one undo step."),
    i("Start / stop", "Enter, Space or the big button arms and stops. Stopping converts the take (stereo when the input has 2+ channels), folds the input sample rate into relative note/finetune, selects the new sample and closes — or opens the Slice planner when Slice After is ON. Esc/CLOSE discards a take in progress."),
];
pub(crate) static RECORD_KEYS: &[HelpKey] = &[
    k("Enter / Space", "Start / stop recording"),
    k("Up / Down", "Choose input device"),
    k("R", "Rescan input devices"),
    k("T", "Toggle New / Current instrument"),
    k("S", "Toggle Slice planner after stop"),
    k("Esc", "Close and discard"),
    k("F1 / ?", "Contextual help"),
];

pub(crate) static RENDER_BLOCKS: &[HelpBlock] = &[
    b(
        0.00,
        0.00,
        1.00,
        0.10,
        "RENDER TO SAMPLE HEADER + ?",
        Tone::Header,
    ),
    b(
        0.00,
        0.12,
        1.00,
        0.22,
        "SCOPE: PATTERN / CHANNEL / SONG",
        Tone::Accent,
    ),
    b(0.00, 0.36, 1.00, 0.14, "CHANNEL SELECTOR", Tone::Panel),
    b(
        0.00,
        0.52,
        1.00,
        0.24,
        "DESTINATION + NORMALIZE",
        Tone::Panel,
    ),
    b(
        0.00,
        0.79,
        1.00,
        0.21,
        "RENDER / CANCEL / RESULT MESSAGE",
        Tone::Header,
    ),
];
pub(crate) static RENDER_ITEMS: &[HelpItem] = &[
    i("Header", "Opened from the Sample editor Render button (`--dialog render` also shows it). Bounces offline at 44.1 kHz stereo into a normal sample; `?` or F1 opens this help."),
    i("Scope", "PATTERN renders the current pattern through the live mixer (master, faders, pan/width, mute/solo). CHANNEL renders only one soloed channel while keeping its fader/pan/width. SONG renders the order list once with arranger lanes, capped at 2:00."),
    i("Channel selector", "For CHANNEL scope, click < > or press Up/Down to choose the channel (shown 01..N). The selector dims while PATTERN or SONG is selected."),
    i("Destination & output", "NEW INSTRUMENT creates a fresh instrument; CURRENT INSTRUMENT adds the result as a sample on the selected instrument. NORMALIZE (N) scales the peak to 0.95 after the short end fade; off keeps the mix level."),
    i("Render & result", "Enter or RENDER bounces, inserts the resulting stereo sample (undoable), selects it and closes. Errors stay shown in the dialog; Esc or CANCEL closes without rendering. Long or looping songs report when the 2:00 cap stopped the render."),
];
pub(crate) static RENDER_KEYS: &[HelpKey] = &[
    k("Left / Right", "Cycle scope (Tab advances)"),
    k("Up / Down", "Change channel (CHANNEL)"),
    k("T", "Toggle New / Current instrument"),
    k("N", "Toggle normalize"),
    k("Enter", "Render and add sample"),
    k("Esc", "Cancel without rendering"),
    k("F1 / ?", "Contextual help"),
];

pub(crate) static SLICE_BLOCKS: &[HelpBlock] = &[
    b(0.00, 0.00, 1.00, 0.10, "SLICE HEADER + ?", Tone::Header),
    b(
        0.00,
        0.10,
        1.00,
        0.32,
        "WAVEFORM + SLICE PREVIEW",
        Tone::Panel,
    ),
    b(0.00, 0.40, 1.00, 0.22, "MODE + PARAMETERS", Tone::Accent),
    b(0.00, 0.60, 1.00, 0.14, "OPTIONS + REGION", Tone::Panel),
    b(
        0.00,
        0.72,
        1.00,
        0.16,
        "DESTINATION + CREATE GRID",
        Tone::Panel,
    ),
    b(
        0.00,
        0.84,
        1.00,
        0.16,
        "APPLY / CANCEL + SUMMARY",
        Tone::Header,
    ),
];
pub(crate) static SLICE_ITEMS: &[HelpItem] = &[
    i("Header", "Opened by the Sample editor Slice button (`--dialog slice` also shows it); `?` or F1 opens this help and returns to the planner afterwards."),
    i("Waveform & preview", "Click a numbered slice-bar segment (or a slice in auto modes) to select and audition it; Space plays all in order with a live playhead. Delete / REMOVE SLICE drops the selected slice and renumbers the rest. MANUAL: waveform clicks add/remove markers."),
    i("Modes", "TRANSIENT splits at detected attacks with a continuous sensitivity knob (1.0 strongest .. 9.0 quiet hits; drag or wheel) and max slices; BEAT GRID cuts every 1/16, 1/8, 1/4, 1/2 or 1 bar; EQUAL PARTS splits into N pieces; MANUAL uses markers."),
    i("Options", "REGION toggles between the waveform selection and the whole sample when a selection exists. NORMALIZE peaks each slice at 0.95; ZERO-SNAP nudges auto boundaries to quiet zero crossings; EDGE FADE adds short fade-in/out edges to prevent clicks."),
    i("Destination & GRID", "MERGED INSTRUMENT makes one new instrument with slices mapped from C-4; INSTRUMENT GROUP puts each slice in its own instrument in a group (CREATE GRID also builds a GRID); SPLIT INTO LAYERS replaces the source layer with one layer per slice here."),
    i("Apply / result", "The summary line shows slice count, destination, slot/channel range, or why the current plan cannot run. Enter or APPLY performs the whole pass as one undo step (slices, group and GRID together). Esc or CANCEL closes without changing the song."),
];
pub(crate) static SLICE_KEYS: &[HelpKey] = &[
    k("1-4 / Tab", "Pick slice mode"),
    k("Left / Right", "Sensitivity ±0.1 / mode value"),
    k("Up / Down", "Transient max slices"),
    k("R", "Selection vs whole sample"),
    k("N / Z / F", "Normalize / zero-snap / fade"),
    k("D / G", "Cycle destination / create GRID"),
    k("Space / Del", "Preview / remove selected"),
    k("Enter / Esc", "Apply slices / cancel"),
    k("F1 / ?", "Contextual help"),
];
